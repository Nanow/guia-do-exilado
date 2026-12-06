//! O lado do app: abre o processo dos overlays, vigia e abre de novo se ele cair.
//!
//! **O app nunca espera por ele.** Os recados saem por uma thread própria: um processo travado encheria o
//! cano e, sem ela, travaria o app junto. Uma queda vira [`Event::Lost`] e uma linha no `debug.log`; o
//! próximo retrato abre outro processo, até o limite de [`Restarts`].
//!
//! **Enquanto um menu está com o teclado, o processo é vigiado** ([`Watch`]): congelado com as teclas na mão,
//! ele deixaria o jogador sem teclado no sistema inteiro. Quem não responde em [`FROZEN`] é encerrado, e o
//! compositor devolve o foco.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use gde_platform::DebugLog;

use super::wire::{self, Reply, Request};
use super::{Engine, Event, HudFrame, ItemFrame, MenuFrame, Overlays, ARGUMENT};

/// Quanto a saída do app espera o processo terminar sozinho. Depois disto, ele é encerrado à força.
const GOODBYE: Duration = Duration::from_millis(900);

/// Quanto um processo que já fechou a saída tem para terminar de morrer.
const REAP: Duration = Duration::from_secs(1);

/// Quantas vezes o processo pode ser aberto em quanto tempo.
const MAX_STARTS: usize = 4;
const WINDOW: Duration = Duration::from_secs(60);

/// Quanto um processo com o teclado do jogador pode ficar sem responder. Ele espera pela placa de vídeo por até
/// um segundo quando ela não libera um quadro, e isso ainda não é estar congelado: cabem duas esperas.
const FROZEN: Duration = Duration::from_millis(2500);

/// Quem não deixa uma queda repetida virar um laço abrindo processo sem parar.
#[derive(Debug, Default)]
struct Restarts {
    starts: VecDeque<Instant>,
}

impl Restarts {
    /// Pode abrir agora? Se pode, conta esta abertura.
    fn allow(&mut self, now: Instant) -> bool {
        while self.starts.front().is_some_and(|at| now.saturating_duration_since(*at) >= WINDOW) {
            self.starts.pop_front();
        }
        let allowed = self.starts.len() < MAX_STARTS;
        if allowed {
            self.starts.push_back(now);
        }
        allowed
    }
}

/// A vigia de quem está com o teclado: pergunta, e confere se veio resposta.
#[derive(Debug, Default)]
struct Watch {
    /// Um menu está à vista.
    menu: bool,
    /// A última pergunta, e quando ela foi feita. `None` = respondida.
    asked: Option<(u64, Instant)>,
    /// Quantas perguntas já foram feitas a este processo.
    count: u64,
}

/// O que a vigia manda fazer.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Fine,
    /// Faça esta pergunta.
    Ask(u64),
    /// Não responde: encerre.
    Frozen,
}

impl Watch {
    /// O menu apareceu ou sumiu. Sumir também é conferido: congelado, o processo não o fecharia.
    fn set_menu(&mut self, menu: bool, now: Instant) -> Verdict {
        let touched = menu || self.menu;
        self.menu = menu;
        if touched && self.asked.is_none() { self.ask(now) } else { Verdict::Fine }
    }

    fn ask(&mut self, now: Instant) -> Verdict {
        self.count += 1;
        self.asked = Some((self.count, now));
        Verdict::Ask(self.count)
    }

    /// Uma volta da vigia. `answered` é a última pergunta respondida.
    fn turn(&mut self, answered: u64, now: Instant) -> Verdict {
        match self.asked {
            Some((number, _)) if answered >= number => {
                self.asked = None;
                // Com o menu à vista, a próxima pergunta vai já. Sem ele, acabou: o processo volta a dormir.
                if self.menu { self.ask(now) } else { Verdict::Fine }
            }
            Some((_, at)) if now.saturating_duration_since(at) >= FROZEN => Verdict::Frozen,
            Some(_) => Verdict::Fine,
            None => Verdict::Fine,
        }
    }
}

/// Um processo aberto.
struct Running {
    /// A última pergunta que ele respondeu.
    answered: Arc<AtomicU64>,
    watch: Watch,
    requests: mpsc::Sender<Request>,
    /// A saída padrão dele fechou: está morto ou morrendo.
    ended: Arc<AtomicBool>,
    /// O app está saindo: o fim do processo não é uma queda.
    leaving: Arc<AtomicBool>,
    child: Arc<Mutex<Child>>,
    /// Avisa quando ele terminou e já foi recolhido.
    done: mpsc::Receiver<()>,
}

type Tell = Arc<dyn Fn(Event) + Send + Sync>;

/// O processo dos overlays, visto do app. Só nasce quando há o que mostrar.
pub struct Process {
    log: DebugLog,
    tell: Tell,
    /// Por onde o processo abre as janelas.
    engine: Engine,
    running: Option<Running>,
    restarts: Restarts,
    /// A recusa já foi registrada: o app insiste a cada pulso, e o registro não precisa saber de todos.
    refused: bool,
}

impl Process {
    pub fn new(log: DebugLog, engine: Engine, tell: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self { log, tell: Arc::new(tell), engine, running: None, restarts: Restarts::default(), refused: false }
    }

    /// Garante um processo vivo. `false` = não há, nem dá para abrir agora.
    fn ensure(&mut self) -> bool {
        if self.running.as_ref().is_some_and(|running| !running.ended.load(Ordering::Acquire)) {
            return true;
        }
        self.running = None;
        if !self.restarts.allow(Instant::now()) {
            if !self.refused {
                self.log.line("overlays: caiu vezes demais em um minuto; nova tentativa daqui a pouco");
                self.refused = true;
            }
            return false;
        }
        self.refused = false;
        match spawn(&self.log, self.engine, &self.tell) {
            Ok(running) => {
                self.running = Some(running);
                true
            }
            Err(err) => {
                self.log.line(&format!("overlays: o processo não abriu ({err})"));
                false
            }
        }
    }
}

impl Process {
    /// Manda um recado, abrindo o processo se for preciso.
    ///
    /// `show` = é para mostrar alguma coisa. Esconder não abre processo nenhum: sem processo, já está
    /// escondido.
    fn send(&mut self, show: bool, request: Request) -> bool {
        if show && !self.ensure() {
            return false;
        }
        match &self.running {
            Some(running) => running.requests.send(request).is_ok(),
            None => true,
        }
    }

    /// Cumpre o que a vigia decidiu.
    fn obey(&mut self, verdict: Verdict) {
        let Some(running) = &self.running else { return };
        match verdict {
            Verdict::Fine => {}
            Verdict::Ask(number) => {
                let _ = running.requests.send(Request::Ping(number));
            }
            Verdict::Frozen => {
                self.log.line("overlays: o processo congelou com o teclado na mão; encerrado à força");
                if let Ok(mut child) = running.child.lock() {
                    let _ = child.kill();
                }
            }
        }
    }
}

impl Overlays for Process {
    fn hud(&mut self, frame: Option<HudFrame>) -> bool {
        self.send(frame.is_some(), Request::Hud(frame.map(Box::new)))
    }

    fn item(&mut self, frame: Option<ItemFrame>) -> bool {
        self.send(frame.is_some(), Request::Item(frame.map(Box::new)))
    }

    fn menu(&mut self, frame: Option<MenuFrame>) -> bool {
        let shown = frame.is_some();
        let sent = self.send(shown, Request::Menu(frame.map(Box::new)));
        if let Some(running) = self.running.as_mut().filter(|_| sent) {
            let verdict = running.watch.set_menu(shown, Instant::now());
            self.obey(verdict);
        }
        sent
    }

    fn menu_key(&mut self, key: super::menu::Key) -> bool {
        self.send(false, Request::MenuKey(key))
    }

    fn price(&mut self, frame: Option<super::price::PriceFrame>) -> bool {
        self.send(frame.is_some(), Request::Price(frame.map(Box::new)))
    }

    fn widgets(&mut self, frame: Option<super::widget::WidgetsFrame>) -> bool {
        self.send(frame.is_some(), Request::Widgets(frame.map(Box::new)))
    }

    fn watch(&mut self) {
        let Some(running) = &mut self.running else { return };
        if running.ended.load(Ordering::Acquire) {
            return;
        }
        let answered = running.answered.load(Ordering::Acquire);
        let verdict = running.watch.turn(answered, Instant::now());
        self.obey(verdict);
    }

    fn rest(&mut self) {
        let Some(running) = self.running.take() else { return };
        self.log.line("overlays: o jogo está fechado; processo dispensado até ele voltar");
        running.dismiss();
        let log = self.log.clone();
        // Sem a thread ninguém espera: o cano fecha junto com o `running`, e para o processo é o mesmo recado.
        std::thread::Builder::new().name("gde-overlays-fim".into()).spawn(move || running.wait(&log)).ok();
    }

    fn close(&mut self) {
        let Some(running) = self.running.take() else { return };
        running.dismiss();
        running.wait(&self.log);
    }
}

impl Running {
    /// Pede para sair. Daqui em diante o fim dele não é uma queda.
    fn dismiss(&self) {
        self.leaving.store(true, Ordering::Release);
        let _ = self.requests.send(Request::Quit);
    }

    /// Espera ele sair, e o encerra à força se demorar.
    fn wait(&self, log: &DebugLog) {
        if self.done.recv_timeout(GOODBYE).is_err() {
            log.line("overlays: o processo não saiu a tempo; encerrado à força");
            if let Ok(mut child) = self.child.lock() {
                let _ = child.kill();
            }
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.close();
    }
}

/// Abre o processo: o **mesmo executável**, com o argumento dos overlays e o caminho das janelas.
fn spawn(log: &DebugLog, engine: Engine, tell: &Tell) -> std::io::Result<Running> {
    // O executável pode ter sido trocado com o app aberto (atualização, compilação). O caminho some, mas o
    // `/proc/self/exe` continua sendo este aqui.
    let path = std::env::current_exe()
        .ok()
        .filter(|path| path.exists())
        .unwrap_or_else(|| "/proc/self/exe".into());
    let mut command = Command::new(path);
    command.arg(ARGUMENT).arg(engine.arg()).stdin(Stdio::piped()).stdout(Stdio::piped());
    // A janela comum no Linux é a do X11: sem o endereço do Wayland, o iced abre pelo XWayland, onde o jogo roda.
    if cfg!(target_os = "linux") && engine == Engine::Window {
        command.env_remove("WAYLAND_DISPLAY");
    }
    let mut child = command.spawn()?;
    let pid = child.id();
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(std::io::Error::other("sem os canos do processo"));
    };
    log.line(&format!("overlays: processo {pid} aberto"));

    let (requests, outbox) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let ended = Arc::new(AtomicBool::new(false));
    let leaving = Arc::new(AtomicBool::new(false));
    let answered = Arc::new(AtomicU64::new(0));
    let child = Arc::new(Mutex::new(child));

    std::thread::Builder::new().name("gde-overlays-ida".into()).spawn(move || send_all(outbox, stdin))?;
    let reader = Reader {
        log: log.clone(),
        tell: tell.clone(),
        ended: ended.clone(),
        leaving: leaving.clone(),
        answered: answered.clone(),
        child: child.clone(),
        finished,
    };
    std::thread::Builder::new().name("gde-overlays-volta".into()).spawn(move || reader.run(stdout))?;
    Ok(Running { answered, watch: Watch::default(), requests, ended, leaving, child, done })
}

/// Escreve os recados até o app largar o canal ou o processo morrer. Soltar o `stdin` no fim é, para o
/// processo, o mesmo que [`Request::Quit`].
fn send_all(outbox: mpsc::Receiver<Request>, mut stdin: ChildStdin) {
    while let Ok(request) = outbox.recv() {
        let last = request == Request::Quit;
        let Some(text) = wire::line(&request) else { continue };
        if stdin.write_all(text.as_bytes()).and_then(|()| stdin.flush()).is_err() || last {
            break;
        }
    }
}

/// A thread que escuta o processo até ele acabar.
struct Reader {
    log: DebugLog,
    tell: Tell,
    ended: Arc<AtomicBool>,
    leaving: Arc<AtomicBool>,
    answered: Arc<AtomicU64>,
    child: Arc<Mutex<Child>>,
    finished: mpsc::Sender<()>,
}

impl Reader {
    fn run(self, stdout: ChildStdout) {
        for line in BufReader::new(stdout).split(b'\n') {
            let Ok(line) = line else { break };
            match wire::parse::<Reply>(&String::from_utf8_lossy(&line)) {
                Some(Reply::Event(event)) => (self.tell)(event),
                Some(Reply::Pong(number)) => self.answered.store(number, Ordering::Release),
                Some(Reply::Log(text)) => self.log.line(&text),
                None => {}
            }
        }
        self.ended.store(true, Ordering::Release);
        let status = reap(&self.child);
        if self.leaving.load(Ordering::Acquire) {
            self.log.line("overlays: processo encerrado");
        } else {
            self.log.line(&format!("overlays: o processo caiu ({status}); o app segue"));
            (self.tell)(Event::Lost);
        }
        let _ = self.finished.send(());
    }
}

/// Recolhe o processo, encerrando à força o que não terminar. Sem isto sobraria um zumbi por queda.
fn reap(child: &Mutex<Child>) -> String {
    let deadline = Instant::now() + REAP;
    loop {
        // A trava é solta a cada volta: a saída do app pode precisar dela para encerrar o processo.
        let Ok(mut child) = child.lock() else { return "sem resposta".into() };
        match child.try_wait() {
            Ok(Some(status)) => return describe(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                return child.wait().map_or_else(|err| err.to_string(), describe);
            }
            Ok(None) => {}
            Err(err) => return err.to_string(),
        }
        drop(child);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn describe(status: ExitStatus) -> String {
    status.to_string()
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Queda em laço (driver quebrado, monitor sumindo) não pode abrir processo sem parar.
    #[test]
    fn quedas_seguidas_entram_de_castigo_e_depois_voltam() {
        let mut restarts = Restarts::default();
        let start = Instant::now();
        for second in 0..MAX_STARTS as u64 {
            assert!(restarts.allow(start + Duration::from_secs(second)), "abertura {second}");
        }
        assert!(!restarts.allow(start + Duration::from_secs(10)));
        assert!(!restarts.allow(start + Duration::from_secs(59)), "recusa não conta como abertura");
        assert!(restarts.allow(start + WINDOW), "a primeira saiu da janela");
        assert!(!restarts.allow(start + WINDOW), "e só ela");
    }

    /// Uma queda por hora não é laço: abre sempre.
    #[test]
    fn quedas_espacadas_abrem_sempre() {
        let mut restarts = Restarts::default();
        let start = Instant::now();
        assert!((0..50).all(|hour| restarts.allow(start + Duration::from_secs(hour * 3600))));
    }

    /// A pasta do registro de um teste: só dele, para um teste não ler a linha de outro, e apagada quando ele acaba,
    /// passe ou falhe. Sem isto, cada rodada da bateria deixava uma `gde-processo-*` no `/tmp`. (A `PastaDeTeste` do
    /// `gde-platform` faz o mesmo, mas só existe dentro dele.)
    struct Pasta(std::path::PathBuf);

    impl Pasta {
        fn nova() -> Self {
            static CONTA: AtomicU64 = AtomicU64::new(0);
            let conta = CONTA.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!("gde-processo-{}-{conta}", std::process::id())))
        }

        fn log(&self) -> DebugLog {
            DebugLog::new(&self.0)
        }

        /// O que foi gravado no registro até agora.
        #[cfg(unix)] // pelo `sh`
        fn registro(&self) -> String {
            std::fs::read_to_string(self.log().path()).unwrap_or_default()
        }
    }

    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)] // pelo `sh`
    /// Um processo de mentira no lugar dos overlays: o que importa aqui é o cano e a vigia.
    fn com(
        script: &str,
        pasta: &Pasta,
    ) -> (Reader, ChildStdout, ChildStdin, mpsc::Receiver<()>, mpsc::Receiver<Event>) {
        let mut child = Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (stdin, stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let (finished, done) = mpsc::channel();
        let (events, heard) = mpsc::channel();
        let events = Mutex::new(events);
        let reader = Reader {
            log: pasta.log(),
            tell: Arc::new(move |event| {
                let _ = events.lock().unwrap().send(event);
            }),
            ended: Arc::default(),
            leaving: Arc::default(),
            answered: Arc::default(),
            child: Arc::new(Mutex::new(child)),
            finished,
        };
        (reader, stdout, stdin, done, heard)
    }

    /// A queda é o fim da saída sem o app ter pedido: o sinal não importa. Com `SIGKILL`, e não `SIGSEGV`, o sistema
    /// não grava um core dump do `sh` nem chama o coletor de falhas (o apport) a cada rodada da bateria.
    #[cfg(unix)] // pelo `sh`
    #[test]
    fn a_queda_vira_aviso_e_o_processo_e_recolhido() {
        let pasta = Pasta::nova();
        let script = "echo '{\"Event\":\"Lost\"}' >/dev/null; kill -KILL $$";
        let (reader, stdout, _stdin, done, heard) = com(script, &pasta);
        let (ended, child) = (reader.ended.clone(), reader.child.clone());
        reader.run(stdout);
        assert!(ended.load(Ordering::Acquire));
        assert_eq!(heard.try_recv(), Ok(Event::Lost));
        assert!(done.try_recv().is_ok());
        assert!(child.lock().unwrap().try_wait().unwrap().is_some(), "nenhum zumbi");
    }

    #[cfg(unix)] // pelo `sh`
    #[test]
    fn os_recados_chegam_mesmo_com_lixo_no_meio() {
        let next = Event::Command(gde_core::hud::HudCommand::Next);
        let text = wire::line(&Reply::Event(next.clone())).unwrap();
        let script = format!("echo aviso de driver; printf '\\377\\n'; echo '{}'", text.trim());
        let pasta = Pasta::nova();
        let (reader, stdout, _stdin, _done, heard) = com(&script, &pasta);
        reader.run(stdout);
        assert_eq!(heard.try_recv(), Ok(next), "nem texto solto nem byte inválido atrapalham");
    }

    #[cfg(unix)] // pelo `sh`
    /// Saída pedida pelo app não é queda.
    #[test]
    fn a_saida_pedida_nao_conta_como_queda() {
        let pasta = Pasta::nova();
        let (reader, stdout, _stdin, done, heard) = com("exit 0", &pasta);
        reader.leaving.store(true, Ordering::Release);
        reader.run(stdout);
        assert!(heard.try_recv().is_err());
        assert!(done.try_recv().is_ok());
    }

    #[cfg(unix)] // pelo `sh`
    /// Fechou a saída mas não morre: é encerrado à força, e não fica para sempre.
    #[test]
    fn quem_nao_termina_e_encerrado_a_forca() {
        let pasta = Pasta::nova();
        let (reader, stdout, _stdin, _done, _heard) = com("exec 1>&-; exec sleep 60", &pasta);
        let child = reader.child.clone();
        let since = Instant::now();
        reader.run(stdout);
        assert!(since.elapsed() < Duration::from_secs(10));
        assert!(child.lock().unwrap().try_wait().unwrap().is_some());
    }

    #[cfg(unix)] // pelo `sh`
    /// Processo travado enche o cano. O app continua mandando sem esperar.
    #[test]
    fn processo_travado_nao_segura_o_app() {
        let pasta = Pasta::nova();
        let (reader, _stdout, stdin, _done, _heard) = com("exec sleep 60", &pasta);
        let (requests, outbox) = mpsc::channel();
        std::thread::spawn(move || send_all(outbox, stdin));
        let since = Instant::now();
        for _ in 0..20_000 {
            let _ = requests.send(Request::Hud(None));
        }
        assert!(since.elapsed() < Duration::from_secs(2), "mandar não pode esperar o processo ler");
        let _ = reader.child.lock().unwrap().kill();
        let _ = reader.child.lock().unwrap().wait();
    }

    /// Esconder sem processo não abre um.
    #[test]
    fn esconder_nao_abre_processo() {
        let pasta = Pasta::nova();
        let mut process = Process::new(pasta.log(), Engine::default(), |_| {});
        assert!(process.hud(None) && process.item(None) && process.menu(None));
        process.watch();
        assert!(process.running.is_none());
        process.close();
    }

    #[cfg(unix)] // pelo `sh`
    /// O lado do app com um processo de mentira já aberto, e por onde chegam os avisos dele.
    fn aberto(script: &str, pasta: &Pasta) -> (Process, Arc<Mutex<Child>>, mpsc::Receiver<Event>) {
        let (reader, stdout, stdin, done, heard) = com(script, pasta);
        let (requests, outbox) = mpsc::channel();
        let child = reader.child.clone();
        let mut process = Process::new(reader.log.clone(), Engine::default(), |_| {});
        process.running = Some(Running {
            answered: reader.answered.clone(),
            watch: Watch::default(),
            requests,
            ended: reader.ended.clone(),
            leaving: reader.leaving.clone(),
            child: child.clone(),
            done,
        });
        std::thread::spawn(move || send_all(outbox, stdin));
        std::thread::spawn(move || reader.run(stdout));
        (process, child, heard)
    }

    #[cfg(unix)] // pelo `sh`
    /// Espera o processo acabar, por até 5 s.
    fn acabou(child: &Mutex<Child>) -> bool {
        (0..250).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            child.lock().unwrap().try_wait().unwrap().is_some()
        })
    }

    #[cfg(unix)] // pelo `sh`
    /// Espera o leitor registrar o fim do processo, por até 5 s, e devolve o registro. A linha dele é a última que
    /// um processo dispensado grava: depois dela ninguém escreve mais na pasta, e o leitor já decidiu entre fim e
    /// queda.
    fn encerrado(pasta: &Pasta) -> String {
        for _ in 0..250 {
            let registro = pasta.registro();
            if registro.contains("overlays: processo encerrado") {
                return registro;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("o fim do processo não chegou ao registro: {}", pasta.registro());
    }

    #[cfg(unix)] // pelo `sh`
    /// O jogo fechou: o processo é dispensado, e o fim dele não é uma queda. (Que o app não espera, quem prova é o
    /// teste de baixo: este processo sai num instante, e esperar por ele não daria para ver.)
    #[test]
    fn dispensado_o_processo_sai_sozinho_e_nao_e_queda() {
        let pasta = Pasta::nova();
        let (mut process, child, heard) = aberto("read linha; exit 0", &pasta);
        process.rest();
        assert!(process.running.is_none(), "o próximo retrato abre outro");
        assert!(acabou(&child));
        let registro = encerrado(&pasta);
        assert!(!registro.contains("caiu") && heard.try_recv().is_err(), "nenhum aviso de queda: {registro}");
    }

    #[cfg(unix)] // pelo `sh`
    /// Dispensado que não sai é encerrado à força, também sem segurar o app. Sem cronômetro: o `rest()` grava uma linha
    /// no registro, e com o disco ocupado só isso já passava dos 200 ms que o teste dava. A prova é a ordem: o
    /// encerramento à força só vem depois de [`GOODBYE`], e se o app esperasse por ele, a linha já estaria no registro
    /// quando o `rest()` voltasse.
    #[test]
    fn dispensado_que_nao_sai_e_encerrado_a_forca() {
        let pasta = Pasta::nova();
        let (mut process, child, heard) = aberto("exec sleep 60", &pasta);
        process.rest();
        assert!(!pasta.registro().contains("não saiu a tempo"), "o app não espera");
        assert!(acabou(&child));
        let registro = encerrado(&pasta);
        assert!(registro.contains("não saiu a tempo; encerrado à força"), "{registro}");
        assert!(!registro.contains("caiu") && heard.try_recv().is_err(), "nenhum aviso de queda: {registro}");
    }

    #[test]
    fn dispensar_sem_processo_nao_faz_nada() {
        let pasta = Pasta::nova();
        let mut process = Process::new(pasta.log(), Engine::default(), |_| {});
        process.rest();
        assert!(process.running.is_none());
    }

    /// Sem menu, a vigia não pergunta nada: o HUD parado não acorda ninguém.
    #[test]
    fn sem_menu_a_vigia_dorme() {
        let mut watch = Watch::default();
        let now = Instant::now();
        assert_eq!(watch.set_menu(false, now), Verdict::Fine);
        assert_eq!(watch.turn(0, now + FROZEN * 9), Verdict::Fine);
    }

    /// Com o menu à vista, uma pergunta atrás da outra; quando ele fecha, mais uma e acabou.
    #[test]
    fn com_o_menu_a_vista_a_vigia_pergunta_sem_parar() {
        let mut watch = Watch::default();
        let now = Instant::now();
        assert_eq!(watch.set_menu(true, now), Verdict::Ask(1));
        assert_eq!(watch.turn(0, now), Verdict::Fine, "ainda não respondeu, mas há tempo");
        assert_eq!(watch.turn(1, now), Verdict::Ask(2));
        assert_eq!(watch.set_menu(false, now), Verdict::Fine, "já há uma pergunta no ar");
        assert_eq!(watch.turn(2, now), Verdict::Fine, "fechado e respondido: acabou");
        assert_eq!(watch.turn(2, now + FROZEN * 9), Verdict::Fine);
    }

    /// Fechar também é conferido: congelado, o processo não soltaria o teclado.
    #[test]
    fn fechar_o_menu_tambem_e_conferido() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.set_menu(true, now);
        watch.turn(1, now);
        watch.turn(2, now);
        let mut watch = Watch { menu: true, count: 2, ..Watch::default() };
        assert_eq!(watch.set_menu(false, now), Verdict::Ask(3));
        assert_eq!(watch.turn(2, now + FROZEN), Verdict::Frozen);
    }

    /// O processo congelado com o teclado na mão é encerrado, e o app fica sabendo.
    #[test]
    fn quem_congela_com_o_teclado_na_mao_e_encerrado() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.set_menu(true, now);
        assert_eq!(watch.turn(0, now + FROZEN - Duration::from_millis(1)), Verdict::Fine);
        assert_eq!(watch.turn(0, now + FROZEN), Verdict::Frozen);
    }

    /// A resposta chega pela saída do processo, como qualquer recado.
    #[cfg(unix)] // pelo `sh`
    #[test]
    fn a_resposta_da_vigia_e_lida() {
        let text = wire::line(&Reply::Pong(7)).unwrap();
        let pasta = Pasta::nova();
        let (reader, stdout, _stdin, _done, _heard) = com(&format!("echo '{}'", text.trim()), &pasta);
        let answered = reader.answered.clone();
        reader.run(stdout);
        assert_eq!(answered.load(Ordering::Acquire), 7);
    }
}
