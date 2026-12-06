//! Atalho global no Wayland, lendo o teclado pelo kernel (evdev).
//!
//! Faz o papel do `globalShortcut` do Electron (`registerHotkeys()` em `main.cjs`). No Wayland não
//! existe "registrar atalho": o compositor não oferece isso a um app comum, e o portal
//! `GlobalShortcuts` **não existe no COSMIC** (medido na prova de conceito). Sobra ler `/dev/input`.
//!
//! # As regras de privacidade do evdev (docs/SEGURANCA.md), aqui no código
//!
//! Ler `/dev/input` é ler o teclado inteiro do sistema. Isso tem forma de keylogger, e por isso:
//!
//! - **o filtro é no mesmo instante**: só as combinações configuradas chegam a ser comparadas, e
//!   só com o PoE 2 em foco (`only_with_game`, ligado por padrão);
//! - **nenhuma tecla vai para arquivo nenhum** — nem para o `debug.log`. O registro só diz quantos
//!   atalhos entraram e qual dispositivo foi aberto, nunca o que foi digitado;
//! - **nada é guardado** de uma tecla não configurada: o único efeito dela é mover um carimbo de
//!   tempo (que serve ao "pausar por inatividade" do cronômetro). Nem o número da tecla fica;
//! - **só são abertos os nós que têm alguma tecla configurada.** Um mouse "gamer" anuncia letras
//!   para os botões programáveis — a prova de conceito caiu nessa — então o filtro é pela própria tecla do
//!   atalho, que é também o mais restrito;
//! - **existe o modo sem leitura de teclado**: [`HotkeyMode::Compositor`], em que o jogador
//!   registra o atalho no próprio COSMIC e o compositor chama `guia-do-exilado --acao <id>`.
//!
//! # Duas diferenças do Windows que o jogador precisa saber
//!
//! 1. **A tecla não é consumida.** O `globalShortcut` do Windows segura o atalho para si; o evdev
//!    só escuta, então o jogo **também** recebe a tecla. Quem usa `Capslock` como omnikey vai ver o
//!    Capslock alternar. (Consumir exigiria `EVIOCGRAB`, que toma o teclado **inteiro** — nunca.)
//!    No modo do compositor a tecla é consumida, como no Windows.
//! 2. **Periférico sem fio troca de nó** ao reconectar, então os nós são reexaminados a cada 2 s,
//!    em vez de abertos uma vez e guardados — outra lição da prova de conceito.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use evdev::{Device, EventType, InputEvent, KeyCode};

use crate::keys::Chord;
use crate::linux::keymap;
use crate::log::DebugLog;
use crate::platform::{Binding, HotkeyFired, HotkeyMode, HotkeyReport, Phase, RejectReason, Rejected};

/// De quanto em quanto tempo os nós de `/dev/input` são reexaminados (hot-plug).
const RESCAN: Duration = Duration::from_secs(2);

/// Um atalho no ar.
#[derive(Debug, Clone)]
struct Watched {
    id: String,
    code: KeyCode,
    /// Bits dos modificadores exigidos. A comparação é exata, como no Electron: `D` não dispara
    /// quando o jogador aperta `Ctrl+D`.
    mods: u8,
    only_with_game: bool,
    watch_release: bool,
}

/// Estado que as linhas de leitura compartilham.
struct Shared {
    watched: Mutex<Vec<Watched>>,
    /// Só as teclas configuradas: é o filtro que roda primeiro, em cima de cada evento.
    codes: Mutex<Vec<KeyCode>>,
    /// Modificadores apertados agora (bits do `keymap`).
    mods: AtomicU8,
    /// O PoE 2 está em foco? Quem atualiza é a camada de foco, a cada volta do laço do app.
    game_focused: AtomicBool,
    /// Último instante com atividade de teclado, em ms desde `base` **mais 1** (o zero fica
    /// reservado para "nenhuma tecla vista ainda"). **Só o instante, nunca a tecla.**
    last_activity: AtomicU64,
    base: Instant,
    stop: AtomicBool,
    /// Nós abertos agora (para não abrir o mesmo duas vezes).
    open: Mutex<HashSet<PathBuf>>,
    /// Por onde o atalho sai. Vai num `Mutex` porque o `Sender` do Rust não é compartilhável
    /// entre linhas por si, e aqui cada nó de teclado tem a sua.
    fired: Mutex<Sender<HotkeyFired>>,
}

impl Shared {
    /// Um evento de tecla chegou de um dos nós abertos.
    ///
    /// Esta função é o filtro de que fala a regra do evdev: ela decide em quatro linhas se o evento interessa, e
    /// descarta tudo o mais sem guardar nada.
    fn on_event(&self, event: InputEvent) {
        if event.event_type() != EventType::KEY {
            return;
        }
        // Atividade de teclado, para o "pausar por inatividade". Guarda o INSTANTE, não a tecla.
        self.last_activity.store(self.base.elapsed().as_millis() as u64 + 1, Ordering::Relaxed);

        let code = KeyCode::new(event.code());
        if let Some(bit) = keymap::modifier_bit(code) {
            let mut mods = self.mods.load(Ordering::Relaxed);
            if event.value() == 0 {
                mods &= !bit;
            } else {
                mods |= bit;
            }
            self.mods.store(mods, Ordering::Relaxed);
            return;
        }

        let phase = match event.value() {
            1 => Phase::Press,
            0 => Phase::Release,
            // 2 = repetição automática do kernel. Uma tecla do jogador = uma ação.
            _ => return,
        };
        let mods = self.mods.load(Ordering::Relaxed);
        let Ok(lista) = self.watched.lock() else { return };
        let Some(atalho) = lista.iter().find(|w| w.code == code && w.mods == mods) else {
            return; // tecla que não é atalho: acabou aqui, sem registro nenhum
        };
        if phase == Phase::Release && !atalho.watch_release {
            return;
        }
        // A regra do evdev: só com o PoE 2 em foco.
        if atalho.only_with_game && !self.game_focused.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(saida) = self.fired.lock() {
            let _ = saida.send(HotkeyFired { id: atalho.id.clone(), phase });
        }
    }

    /// Este nó ainda interessa? (As teclas configuradas podem ter mudado.)
    fn wants(&self, device: &Device) -> bool {
        if is_our_keyboard(device.name()) {
            return false;
        }
        let Ok(codes) = self.codes.lock() else { return false };
        if codes.is_empty() {
            return false;
        }
        device.supported_keys().is_some_and(|teclas| codes.iter().any(|c| teclas.contains(*c)))
    }
}

/// Ouve os atalhos do jogador.
pub struct Listener {
    shared: Arc<Shared>,
    mode: HotkeyMode,
    log: DebugLog,
}

impl Listener {
    /// Começa a ouvir. Nada é aberto antes de [`Listener::set_bindings`]: sem atalho configurado,
    /// o app não toca em `/dev/input`.
    pub fn start(log: DebugLog, mode: HotkeyMode) -> (Self, Receiver<HotkeyFired>) {
        let (fired, recebedor) = mpsc::channel();
        let shared = Arc::new(Shared {
            watched: Mutex::new(Vec::new()),
            codes: Mutex::new(Vec::new()),
            mods: AtomicU8::new(0),
            game_focused: AtomicBool::new(false),
            last_activity: AtomicU64::new(0),
            base: Instant::now(),
            stop: AtomicBool::new(false),
            open: Mutex::new(HashSet::new()),
            fired: Mutex::new(fired),
        });

        if mode == HotkeyMode::Evdev {
            let vigia = Arc::clone(&shared);
            let registro = log.clone();
            thread::Builder::new()
                .name("gde-atalhos".into())
                .spawn(move || supervisor(vigia, registro))
                .ok();
        }

        (Self { shared, mode, log }, recebedor)
    }

    pub fn mode(&self) -> HotkeyMode {
        self.mode
    }

    /// Registra os atalhos das Configurações. Pode ser chamada quantas vezes o jogador mexer: as
    /// linhas de leitura leem a lista nova no evento seguinte, sem reabrir nada.
    pub fn set_bindings(&self, bindings: &[Binding]) -> HotkeyReport {
        let mut report = HotkeyReport { mode: self.mode, ..HotkeyReport::default() };
        let mut vigiados: Vec<Watched> = Vec::new();

        for binding in bindings {
            if binding.accel.trim().is_empty() {
                report.rejected.push(recusa(binding, RejectReason::Empty));
                continue;
            }
            let Some(chord) = Chord::parse(&binding.accel) else {
                report.rejected.push(recusa(binding, RejectReason::Unsupported));
                continue;
            };
            let Some(code) = keymap::code_of_chord(&chord) else {
                report.rejected.push(recusa(binding, RejectReason::Unsupported));
                continue;
            };
            let mods = keymap::mod_bits(&chord);
            if vigiados.iter().any(|w| w.code == code && w.mods == mods) {
                // Dois atalhos na mesma combinação: só o primeiro vale, como hoje.
                report.rejected.push(recusa(binding, RejectReason::Duplicate));
                continue;
            }
            if self.mode == HotkeyMode::Compositor && binding.watch_release {
                // O compositor avisa o aperto, nunca a soltura.
                report.rejected.push(recusa(binding, RejectReason::CompositorMode));
                continue;
            }
            vigiados.push(Watched {
                id: binding.id.clone(),
                code,
                mods,
                only_with_game: binding.only_with_game,
                watch_release: binding.watch_release,
            });
        }

        if self.mode == HotkeyMode::Evdev && !vigiados.is_empty() {
            self.check_devices(&mut vigiados, &mut report);
        }

        report.accepted = vigiados.iter().map(|w| w.id.clone()).collect();
        if let Ok(mut lista) = self.shared.watched.lock() {
            *lista = vigiados.clone();
        }
        if let Ok(mut codes) = self.shared.codes.lock() {
            *codes = vigiados.iter().map(|w| w.code).collect();
        }

        self.log.line(&format!(
            "atalhos: {} no ar, {} recusado(s), modo {}",
            report.accepted.len(),
            report.rejected.len(),
            match self.mode {
                HotkeyMode::Evdev => "evdev",
                HotkeyMode::Compositor => "compositor",
                // O modo do Windows nunca chega aqui: o Linux só oferece os dois de cima.
                HotkeyMode::Registered => "registrado",
            }
        ));
        for recusado in &report.rejected {
            if recusado.reason != RejectReason::Empty {
                // Sai o nome do ajuste e o motivo. A tecla aparece porque **o jogador** a escolheu
                // nas Configurações: não é captura de teclado.
                self.log.line(&format!(
                    "atalho recusado: {} = {} ({:?})",
                    recusado.id, recusado.accel, recusado.reason
                ));
            }
        }
        report
    }

    /// Nenhum teclado legível tem a tecla? Então o atalho não entra, e o jogador precisa saber por quê.
    fn check_devices(&self, vigiados: &mut Vec<Watched>, report: &mut HotkeyReport) {
        let dispositivos: Vec<Device> = evdev::enumerate().map(|(_, device)| device).collect();
        let sem_permissao = dispositivos.is_empty() && event_nodes_exist();

        let mut fora = Vec::new();
        for (posicao, vigiado) in vigiados.iter().enumerate() {
            let tem = dispositivos
                .iter()
                .any(|d| d.supported_keys().is_some_and(|teclas| teclas.contains(vigiado.code)));
            if !tem {
                fora.push(posicao);
                report.rejected.push(Rejected {
                    id: vigiado.id.clone(),
                    accel: rotulo(vigiado),
                    reason: if sem_permissao { RejectReason::NoAccess } else { RejectReason::NoDevice },
                });
            }
        }
        for posicao in fora.into_iter().rev() {
            vigiados.remove(posicao);
        }
    }

    /// O foco mudou. Chamado a cada volta do laço do app, junto com a leitura do foco.
    pub fn set_game_focused(&self, focused: bool) {
        self.shared.game_focused.store(focused, Ordering::Relaxed);
    }

    /// Segundos sem atividade de teclado. `None` quando esta máquina não sabe dizer — nenhum nó
    /// aberto (sem atalho configurado, ou sem permissão em `/dev/input`).
    ///
    /// É o equivalente possível do `powerMonitor.getSystemIdleTime()` do Electron: conta só o
    /// teclado, e só os nós que o app já abriu para os atalhos. Mexer o mouse não conta.
    pub fn idle_seconds(&self) -> Option<f64> {
        let ultimo = self.shared.last_activity.load(Ordering::Relaxed);
        if ultimo == 0 {
            return None;
        }
        let agora = self.shared.base.elapsed().as_millis() as u64 + 1;
        Some(agora.saturating_sub(ultimo) as f64 / 1000.0)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

fn recusa(binding: &Binding, reason: RejectReason) -> Rejected {
    Rejected { id: binding.id.clone(), accel: binding.accel.clone(), reason }
}

fn rotulo(vigiado: &Watched) -> String {
    // Reconstrói o texto do atalho a partir do que está no ar (para o aviso das Configurações).
    Chord {
        ctrl: vigiado.mods & 1 != 0,
        alt: vigiado.mods & 2 != 0,
        shift: vigiado.mods & 4 != 0,
        meta: vigiado.mods & 8 != 0,
        key: keymap::table()
            .iter()
            .find(|(_, code)| *code == vigiado.code)
            .map(|(nome, _)| (*nome).to_string())
            .unwrap_or_default(),
    }
    .label()
}

/// Existe nó de teclado em `/dev/input`? Separa "não tem teclado com essa tecla" de "não tenho
/// permissão para ler" — a diferença que o jogador precisa ver nas Configurações.
fn event_nodes_exist() -> bool {
    std::fs::read_dir("/dev/input")
        .map(|entradas| {
            entradas.flatten().any(|e| e.file_name().to_string_lossy().starts_with("event"))
        })
        .unwrap_or(false)
}

/// O teclado virtual do próprio Guia (uinput) nunca é ouvido: as teclas que o app manda ao jogo (o `Ctrl+Alt+C` da
/// omnikey, o `Enter` e o `Ctrl+V` das macros) voltariam como se o jogador as tivesse apertado — e um atalho numa
/// dessas combinações dispararia a si mesmo. Achado de 02/12/2026, com o modo evdev ligado pela primeira vez pelas
/// Configurações: o registro mostrava "ouvindo /dev/input/event2 (Guia do Exilado (teclado virtual))".
fn is_our_keyboard(name: Option<&str>) -> bool {
    name == Some(crate::linux::keyboard::DEVICE_NAME)
}

/// Reexamina os nós de `/dev/input` e abre o que interessa. Periférico sem fio troca de nó ao
/// reconectar, então isto não é feito uma vez só.
fn supervisor(shared: Arc<Shared>, log: DebugLog) {
    let mut avisou_permissao = false;
    while !shared.stop.load(Ordering::Relaxed) {
        let precisa = shared.codes.lock().map(|c| !c.is_empty()).unwrap_or(false);
        if precisa {
            let mut abertos = 0;
            for (caminho, device) in evdev::enumerate() {
                if !shared.wants(&device) {
                    continue;
                }
                let Ok(mut lista) = shared.open.lock() else { continue };
                if lista.contains(&caminho) {
                    continue;
                }
                lista.insert(caminho.clone());
                drop(lista);
                abertos += 1;
                // Só o nome do dispositivo vai para o registro — nunca o que ele manda.
                log.line(&format!(
                    "atalhos: ouvindo {} ({})",
                    caminho.display(),
                    device.name().unwrap_or("sem nome")
                ));
                let leitor = Arc::clone(&shared);
                thread::Builder::new()
                    .name("gde-atalho-leitor".into())
                    .spawn(move || reader(leitor, caminho, device))
                    .ok();
            }
            if abertos == 0 && event_nodes_exist() && !avisou_permissao {
                let nenhum = shared.open.lock().map(|l| l.is_empty()).unwrap_or(true);
                if nenhum {
                    log.line("atalhos: nenhum teclado legível (o jogador está no grupo 'input'?)");
                    avisou_permissao = true;
                }
            }
        }
        thread::sleep(RESCAN);
    }
}

/// Lê um nó até ele deixar de interessar, desaparecer, ou o app fechar.
fn reader(shared: Arc<Shared>, caminho: PathBuf, mut device: Device) {
    loop {
        if shared.stop.load(Ordering::Relaxed) || !shared.wants(&device) {
            break;
        }
        // Leitura bloqueante: a linha dorme até o kernel ter evento, sem gastar processador. Como
        // a lista de atalhos é consultada a cada evento, mudar o atalho não exige reabrir o nó —
        // só deixar de interessar fecha, e isso acontece no evento seguinte.
        let Ok(eventos) = device.fetch_events() else { break };
        for evento in eventos {
            shared.on_event(evento);
        }
    }
    if let Ok(mut lista) = shared.open.lock() {
        lista.remove(&caminho);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::PastaDeTeste;

    #[test]
    fn o_teclado_virtual_do_guia_nunca_e_ouvido() {
        assert!(is_our_keyboard(Some("Guia do Exilado (teclado virtual)")));
        assert!(!is_our_keyboard(Some("Keychron Keychron K1")));
        assert!(!is_our_keyboard(None));
    }

    /// Um ouvinte sem supervisor: os testes mandam os eventos à mão, sem abrir `/dev/input`. A pasta vem primeiro para
    /// sair por último.
    fn ouvinte() -> (PastaDeTeste, Listener, Receiver<HotkeyFired>) {
        let pasta = PastaDeTeste::nova("hk");
        let (listener, recebidos) = Listener::start(pasta.log(), HotkeyMode::Compositor);
        (pasta, listener, recebidos)
    }

    fn tecla(code: KeyCode, valor: i32) -> InputEvent {
        InputEvent::new(EventType::KEY.0, code.code(), valor)
    }

    fn vigiar(listener: &Listener, bindings: &[Binding]) -> HotkeyReport {
        // No modo "compositor" o `set_bindings` não olha dispositivo nenhum, que é o que permite
        // testar o filtro sem teclado de verdade.
        listener.set_bindings(bindings)
    }

    #[test]
    fn so_a_combinacao_configurada_dispara() {
        let (_pasta, listener, recebidos) = ouvinte();
        vigiar(&listener, &[Binding::in_game("priceCheck", "Ctrl+D")]);
        listener.set_game_focused(true);

        // Tecla sem relação: nada acontece.
        listener.shared.on_event(tecla(KeyCode::KEY_A, 1));
        listener.shared.on_event(tecla(KeyCode::KEY_A, 0));
        assert!(recebidos.try_recv().is_err(), "tecla que não é atalho não pode virar ação");

        // D sem Ctrl também não: a comparação é exata.
        listener.shared.on_event(tecla(KeyCode::KEY_D, 1));
        listener.shared.on_event(tecla(KeyCode::KEY_D, 0));
        assert!(recebidos.try_recv().is_err(), "D sozinho não é Ctrl+D");

        // Agora com Ctrl.
        listener.shared.on_event(tecla(KeyCode::KEY_LEFTCTRL, 1));
        listener.shared.on_event(tecla(KeyCode::KEY_D, 1));
        assert_eq!(
            recebidos.try_recv().unwrap(),
            HotkeyFired { id: "priceCheck".into(), phase: Phase::Press }
        );
        // A soltura não foi pedida: não vira evento.
        listener.shared.on_event(tecla(KeyCode::KEY_D, 0));
        listener.shared.on_event(tecla(KeyCode::KEY_LEFTCTRL, 0));
        assert!(recebidos.try_recv().is_err());
    }

    #[test]
    fn modificador_sobrando_nao_dispara() {
        let (_pasta, listener, recebidos) = ouvinte();
        vigiar(&listener, &[Binding::in_game("regexMenu", "F6")]);
        listener.set_game_focused(true);

        listener.shared.on_event(tecla(KeyCode::KEY_LEFTSHIFT, 1));
        listener.shared.on_event(tecla(KeyCode::KEY_F6, 1));
        assert!(recebidos.try_recv().is_err(), "Shift+F6 não é F6");

        listener.shared.on_event(tecla(KeyCode::KEY_LEFTSHIFT, 0));
        listener.shared.on_event(tecla(KeyCode::KEY_F6, 1));
        assert!(recebidos.try_recv().is_ok());
    }

    #[test]
    fn o_ctrl_da_direita_vale_igual() {
        let (_pasta, listener, recebidos) = ouvinte();
        vigiar(&listener, &[Binding::in_game("priceLocked", "Ctrl+Alt+D")]);
        listener.set_game_focused(true);

        listener.shared.on_event(tecla(KeyCode::KEY_RIGHTCTRL, 1));
        listener.shared.on_event(tecla(KeyCode::KEY_RIGHTALT, 1));
        listener.shared.on_event(tecla(KeyCode::KEY_D, 1));
        assert_eq!(recebidos.try_recv().unwrap().id, "priceLocked");
    }

    #[test]
    fn sem_o_jogo_em_foco_o_atalho_do_jogo_nao_passa() {
        let (_pasta, listener, recebidos) = ouvinte();
        vigiar(
            &listener,
            &[Binding::in_game("omnikey", "Capslock"), Binding::anywhere("toggleHud", "F8")],
        );
        listener.set_game_focused(false);

        listener.shared.on_event(tecla(KeyCode::KEY_CAPSLOCK, 1));
        assert!(recebidos.try_recv().is_err(), "a regra do evdev: só com o PoE 2 em foco");

        // O que vale em qualquer lugar passa (mostrar/esconder o HUD).
        listener.shared.on_event(tecla(KeyCode::KEY_F8, 1));
        assert_eq!(recebidos.try_recv().unwrap().id, "toggleHud");

        listener.set_game_focused(true);
        listener.shared.on_event(tecla(KeyCode::KEY_CAPSLOCK, 1));
        assert_eq!(recebidos.try_recv().unwrap().id, "omnikey");
    }

    #[test]
    fn a_repeticao_do_kernel_nao_vira_segunda_acao() {
        let (_pasta, listener, recebidos) = ouvinte();
        vigiar(&listener, &[Binding::in_game("hideout", "F5")]);
        listener.set_game_focused(true);

        listener.shared.on_event(tecla(KeyCode::KEY_F5, 1));
        assert!(recebidos.try_recv().is_ok());
        // Valor 2 = repetição automática: uma tecla do jogador = uma ação.
        listener.shared.on_event(tecla(KeyCode::KEY_F5, 2));
        listener.shared.on_event(tecla(KeyCode::KEY_F5, 2));
        assert!(recebidos.try_recv().is_err());
    }

    #[test]
    fn quem_pede_a_soltura_recebe_as_duas_pontas() {
        let (_pasta, listener, recebidos) = ouvinte();
        // No modo do compositor a soltura é recusada; aqui o que se testa é o filtro em si.
        if let Ok(mut lista) = listener.shared.watched.lock() {
            *lista = vec![Watched {
                id: "escMenu".into(),
                code: KeyCode::KEY_ESC,
                mods: 0,
                only_with_game: true,
                watch_release: true,
            }];
        }
        if let Ok(mut codes) = listener.shared.codes.lock() {
            *codes = vec![KeyCode::KEY_ESC];
        }
        listener.set_game_focused(true);

        listener.shared.on_event(tecla(KeyCode::KEY_ESC, 1));
        assert_eq!(recebidos.try_recv().unwrap().phase, Phase::Press);
        listener.shared.on_event(tecla(KeyCode::KEY_ESC, 0));
        assert_eq!(recebidos.try_recv().unwrap().phase, Phase::Release);
    }

    #[test]
    fn evento_que_nao_e_tecla_e_ignorado() {
        let (_pasta, listener, recebidos) = ouvinte();
        vigiar(&listener, &[Binding::in_game("hideout", "F5")]);
        listener.set_game_focused(true);
        // Movimento de mouse (EV_REL) não interessa a ninguém aqui.
        listener.shared.on_event(InputEvent::new(EventType::RELATIVE.0, 0, 5));
        assert!(recebidos.try_recv().is_err());
    }

    #[test]
    fn atalho_vazio_nao_e_conflito_e_texto_ruim_e() {
        let (_pasta, listener, _) = ouvinte();
        let report = vigiar(
            &listener,
            &[
                Binding::in_game("prev", ""),
                Binding::in_game("next", "Ctrl+Mouse3"),
                Binding::in_game("pause", "F7"),
            ],
        );
        assert_eq!(report.accepted, vec!["pause"]);
        assert_eq!(report.conflicts(), vec!["Ctrl+Mouse3"], "o vazio não é conflito");
        assert_eq!(
            report.rejected.iter().map(|r| r.reason).collect::<Vec<_>>(),
            vec![RejectReason::Empty, RejectReason::Unsupported]
        );
    }

    #[test]
    fn dois_atalhos_na_mesma_tecla_so_o_primeiro_vale() {
        let (_pasta, listener, _) = ouvinte();
        let report = vigiar(
            &listener,
            &[
                Binding::in_game("priceLocked", "Ctrl+Alt+D"),
                Binding::in_game("priceCheck", "Alt+Ctrl+D"),
            ],
        );
        assert_eq!(report.accepted, vec!["priceLocked"]);
        assert_eq!(report.rejected[0].reason, RejectReason::Duplicate);
    }

    #[test]
    fn a_inatividade_so_conta_depois_da_primeira_tecla() {
        let (_pasta, listener, _) = ouvinte();
        assert_eq!(listener.idle_seconds(), None, "sem nenhuma tecla vista, o app não sabe dizer");
        listener.shared.on_event(tecla(KeyCode::KEY_A, 1));
        let parado = listener.idle_seconds().expect("depois de uma tecla, sabe");
        assert!(parado < 1.0, "acabou de acontecer: {parado}");
    }
}
