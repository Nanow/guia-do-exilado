//! O lado do app da conversa com o processo `--pob`. **Bloqueante**, sem assíncrono: o app o usa numa thread própria, como
//! a rede (`net_task`), e cada chamada espera a resposta com prazo.
//!
//! - O processo abre na primeira chamada que precisa dele, não antes.
//! - Prazo estourado: o processo é fechado à força e a chamada volta [`Code::WorkerTimeout`]. Processo que fechou no meio:
//!   [`Code::WorkerDied`], com as últimas linhas do stderr dele na mensagem.
//! - Na chamada seguinte, um processo novo abre sozinho e recebe de novo a pasta do PoB2; a build vai junto em cada
//!   comparação, e o processo a carrega se ainda não a tiver. Quem chama não precisa refazer nada.
//! - [`Client::close_if_idle`] fecha o processo parado há um tempo: os ~350 MB do PoB2 voltam ao sistema.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gde_core::pob::skills::SkillDps;
use gde_core::pob::{BuildSummary, Comparison};
use gde_core::pob::trade::{StatWeight, TradeWeights, WeightOptions};

use crate::protocol::{Call, Code, Failure, Reply, Request, Response, Status};
use crate::server::ARGUMENT;

/// Quantas linhas do stderr do processo ficam guardadas.
const STDERR_LINES: usize = 50;
/// Quantas delas vão na mensagem de uma queda.
const STDERR_IN_MESSAGE: usize = 5;

/// Os prazos de cada chamada, contados a partir do envio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Subir o PoB2, carregar uma build (1,4 s e 0,6 s medidos aqui; folga para máquina lenta e disco frio) e calcular os
    /// pesos da busca de upgrades de um slot.
    pub heavy: Duration,
    /// Comparar um item (0,01 s medido; pode incluir recarregar a build que o jogador salvou).
    pub light: Duration,
    /// Esperar o processo fechar sozinho depois do `shutdown`, antes de fechá-lo à força.
    pub shutdown: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self { heavy: Duration::from_secs(120), light: Duration::from_secs(30), shutdown: Duration::from_secs(3) }
    }
}

type Spawner = Box<dyn Fn() -> Command + Send>;

pub struct Client {
    spawn: Spawner,
    timeouts: Timeouts,
    running: Option<Running>,
    next_id: u64,
    /// A pasta do PoB2 pedida (refeita num processo novo).
    program: Option<PathBuf>,
    /// A build pedida (vai junto em cada comparação).
    build: Option<PathBuf>,
    /// A habilidade principal escolhida no Guia (o grupo de gemas, a partir de 1), que vai junto com a build em cada pedido.
    main: Option<u32>,
    /// O conjunto de armas escolhido na busca de upgrades.
    weapon_set: Option<u32>,
    last_use: Instant,
    /// O fim do stderr, guardado entre um processo e outro.
    stderr: Arc<Mutex<VecDeque<String>>>,
}

struct Running {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    /// A pasta que este processo já abriu.
    opened: Option<PathBuf>,
}

impl Client {
    /// Um cliente que abre o processo com o comando dado (os testes passam o `gde-pob-motor`).
    pub fn new(spawn: impl Fn() -> Command + Send + 'static) -> Self {
        Self {
            spawn: Box::new(spawn),
            timeouts: Timeouts::default(),
            running: None,
            next_id: 0,
            program: None,
            build: None,
            main: None,
            weapon_set: None,
            last_use: Instant::now(),
            stderr: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    /// O cliente do app: o **mesmo executável**, com [`ARGUMENT`].
    pub fn for_app() -> Self {
        Self::new(|| {
            let mut command = Command::new(own_exe());
            command.arg(ARGUMENT);
            command
        })
    }

    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Abre o PoB2 da pasta. Trocar de pasta esquece a build.
    pub fn open(&mut self, program: &Path) -> Result<Status, Failure> {
        if self.program.as_deref() != Some(program) {
            self.build = None;
        }
        self.program = Some(program.to_path_buf());
        self.ensure()?;
        match self.call(Call::Ping, self.timeouts.light)? {
            Reply::Status(status) => Ok(status),
            other => Err(unexpected(&other)),
        }
    }

    /// Carrega a build e devolve o resumo calculado pelo PoB2.
    pub fn load_build(&mut self, path: &Path) -> Result<BuildSummary, Failure> {
        self.ensure()?;
        match self.call(Call::LoadBuild { path: path.to_path_buf(), main: self.main }, self.timeouts.heavy)? {
            Reply::Build(summary) => {
                self.build = Some(path.to_path_buf());
                Ok(summary)
            }
            other => Err(unexpected(&other)),
        }
    }

    /// Compara um item (o texto do Ctrl+C do jogo, em inglês) com a build carregada.
    pub fn evaluate(&mut self, item: &str) -> Result<Comparison, Failure> {
        self.evaluate_in(item, None)
    }

    /// Como [`Client::evaluate`], mas, com `slot` (`Ring 1`), só nesse slot: a busca de upgrades compara cada anúncio só
    /// no slot da busca (os anéis e as joias deixam de ser calculados duas ou mais vezes).
    pub fn evaluate_in(&mut self, item: &str, slot: Option<&str>) -> Result<Comparison, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        self.ensure()?;
        let call = Call::Evaluate {
            item: item.to_owned(),
            build: self.build.clone(),
            main: self.main,
            slot: slot.map(str::to_owned),
            weapon_set: self.weapon_set,
        };
        match self.call(call, self.timeouts.light)? {
            Reply::Comparison(comparison) => Ok(comparison),
            other => Err(unexpected(&other)),
        }
    }

    /// Os pesos da busca de upgrades para um slot da build carregada, pela conta do gerador de busca do PoB2. Com `item`
    /// (o texto do Ctrl+C do jogo, em inglês), o item fica no slot só durante a conta. `weights` vazio: os de fábrica.
    /// Usa o prazo longo: o PoB2 calcula a build uma vez para cada modificador do slot.
    pub fn trade_query(
        &mut self,
        slot: &str,
        item: Option<&str>,
        weights: &[StatWeight],
        options: WeightOptions,
    ) -> Result<TradeWeights, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        self.ensure()?;
        let call = Call::TradeQuery {
            slot: slot.to_owned(),
            item: item.map(str::to_owned),
            build: self.build.clone(),
            main: self.main,
            weights: weights.to_vec(),
            options,
            weapon_set: self.weapon_set,
        };
        match self.call(call, self.timeouts.heavy)? {
            Reply::TradeWeights(weights) => Ok(weights),
            other => Err(unexpected(&other)),
        }
    }

    /// A habilidade principal escolhida no Guia (o grupo de gemas, a partir de 1); `None`, a que a build trouxe. Vai junto
    /// em cada pedido com a build, então vale também depois de o processo fechar e abrir de novo.
    pub fn set_main(&mut self, group: Option<u32>) {
        self.main = group.filter(|group| *group > 0);
    }

    pub fn main(&self) -> Option<u32> {
        self.main
    }

    /// O conjunto de armas (1, 2 ou 3) das comparações e dos pesos; `None`, o que a build trouxe. Como o [`Client::main`],
    /// vai junto em cada um desses pedidos. O resumo e a lista de habilidades são sempre da build como ela é.
    pub fn set_weapon_set(&mut self, set: Option<u32>) {
        self.weapon_set = set;
    }

    /// O resumo da build carregada com a habilidade principal em uso (o PoB2 recalcula se ela mudou).
    pub fn summary(&mut self) -> Result<BuildSummary, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        self.ensure()?;
        match self.call(Call::Summary { build: self.build.clone(), main: self.main }, self.timeouts.heavy)? {
            Reply::Build(summary) => Ok(summary),
            other => Err(unexpected(&other)),
        }
    }

    /// As habilidades da build carregada, com o DPS de cada grupo de gemas como principal. Usa o prazo longo: o PoB2
    /// calcula a build uma vez por grupo.
    pub fn skills(&mut self) -> Result<Vec<SkillDps>, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        self.ensure()?;
        match self.call(Call::Skills { build: self.build.clone(), main: self.main }, self.timeouts.heavy)? {
            Reply::Skills { skills } => Ok(skills),
            other => Err(unexpected(&other)),
        }
    }

    /// O processo está aberto?
    pub fn is_running(&mut self) -> bool {
        self.reap();
        self.running.is_some()
    }

    /// O número do processo aberto, para o registro.
    pub fn pid(&self) -> Option<u32> {
        self.running.as_ref().map(|r| r.child.id())
    }

    /// As últimas linhas que o processo escreveu no stderr.
    pub fn stderr_tail(&self) -> Vec<String> {
        self.stderr.lock().map(|lines| lines.iter().cloned().collect()).unwrap_or_default()
    }

    /// Fecha o processo se ele está parado há `after` ou mais. `true` se fechou.
    pub fn close_if_idle(&mut self, after: Duration) -> bool {
        if self.running.is_some() && self.last_use.elapsed() >= after {
            self.close();
            return true;
        }
        false
    }

    /// Fecha o processo: pede o `shutdown`, espera um pouco e fecha à força se ele não sair.
    pub fn close(&mut self) {
        if self.running.is_none() {
            return;
        }
        let _ = self.call(Call::Shutdown, self.timeouts.shutdown);
        if let Some(mut running) = self.running.take() {
            drop(running.stdin);
            let deadline = Instant::now() + self.timeouts.shutdown;
            while Instant::now() < deadline {
                if matches!(running.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }

    /// Esquece o processo que já fechou sozinho.
    fn reap(&mut self) {
        if let Some(running) = &mut self.running {
            if !matches!(running.child.try_wait(), Ok(None)) {
                self.running = None;
            }
        }
    }

    /// O processo aberto e com a pasta do PoB2 aberta.
    fn ensure(&mut self) -> Result<(), Failure> {
        let program = self.program.clone().ok_or_else(|| Failure::new(Code::NotOpen, "nenhuma pasta do PoB2"))?;
        self.reap();
        if self.running.is_none() {
            self.running = Some(self.spawn_process()?);
        }
        if self.running.as_ref().and_then(|r| r.opened.as_ref()) != Some(&program) {
            match self.call(Call::Open { program: program.clone() }, self.timeouts.heavy)? {
                Reply::Status(_) => {}
                other => return Err(unexpected(&other)),
            }
            if let Some(running) = &mut self.running {
                running.opened = Some(program);
            }
        }
        Ok(())
    }

    fn spawn_process(&self) -> Result<Running, Failure> {
        let mut command = (self.spawn)();
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        hide_console(&mut command);
        let failed = |err: std::io::Error| Failure::new(Code::WorkerDied, format!("o motor do PoB2 não abriu: {err}"));
        let mut child = command.spawn().map_err(failed)?;
        let (Some(stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::new(Code::WorkerDied, "o motor do PoB2 abriu sem os canos"));
        };
        let (send, lines) = mpsc::channel();
        std::thread::Builder::new()
            .name("gde-pob-volta".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if send.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(failed)?;
        let tail = self.stderr.clone();
        std::thread::Builder::new()
            .name("gde-pob-erros".into())
            .spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    let Ok(line) = line else { break };
                    if let Ok(mut lines) = tail.lock() {
                        if lines.len() == STDERR_LINES {
                            lines.pop_front();
                        }
                        lines.push_back(line);
                    }
                }
            })
            .map_err(failed)?;
        Ok(Running { child, stdin, lines, opened: None })
    }

    /// Manda um pedido ao processo aberto e espera a resposta dele.
    fn call(&mut self, call: Call, timeout: Duration) -> Result<Reply, Failure> {
        let method = call.method();
        let Some(running) = self.running.as_mut() else {
            return Err(Failure::new(Code::WorkerDied, "o motor do PoB2 não está aberto"));
        };
        self.next_id += 1;
        let id = self.next_id;
        let mut line = serde_json::to_string(&Request { id, call })
            .map_err(|err| Failure::new(Code::InvalidInput, err.to_string()))?;
        line.push('\n');
        if running.stdin.write_all(line.as_bytes()).and_then(|()| running.stdin.flush()).is_err() {
            return Err(self.lost(method));
        }
        let deadline = Instant::now() + timeout;
        let outcome = loop {
            match running.lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                // Linha que não é desta resposta (de um pedido que estourou o prazo antes, ou que não é JSON) fica para trás.
                Ok(text) => match serde_json::from_str::<Response>(&text) {
                    Ok(response) if response.id == id => break Ok(response),
                    _ => continue,
                },
                Err(RecvTimeoutError::Timeout) => break Err(true),
                Err(RecvTimeoutError::Disconnected) => break Err(false),
            }
        };
        self.last_use = Instant::now();
        match outcome {
            Ok(response) => response.into_result(),
            Err(true) => {
                self.kill();
                Err(Failure::new(
                    Code::WorkerTimeout,
                    format!("o motor do PoB2 não respondeu a '{method}' em {} s", timeout.as_secs_f32()),
                ))
            }
            Err(false) => Err(self.lost(method)),
        }
    }

    /// O processo fechou no meio: a falha com o código de saída e o fim do stderr.
    fn lost(&mut self, method: &str) -> Failure {
        let code = self.running.take().and_then(|mut running| {
            let deadline = Instant::now() + Duration::from_secs(1);
            loop {
                match running.child.try_wait() {
                    Ok(Some(status)) => return Some(status.to_string()),
                    Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                    _ => {
                        let _ = running.child.kill();
                        let _ = running.child.wait();
                        return None;
                    }
                }
            }
        });
        let tail = self.stderr_tail();
        let tail = tail[tail.len().saturating_sub(STDERR_IN_MESSAGE)..].join(" | ");
        Failure::new(
            Code::WorkerDied,
            format!("o motor do PoB2 fechou no meio de '{method}' ({}): {tail}", code.as_deref().unwrap_or("sem código")),
        )
    }

    fn kill(&mut self) {
        if let Some(mut running) = self.running.take() {
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.close();
    }
}

fn unexpected(reply: &Reply) -> Failure {
    Failure::new(Code::WorkerFailed, format!("resposta fora do lugar: {reply:?}"))
}

/// Este executável. Ele pode ter sido trocado com o app aberto (atualização, compilação): o caminho some, mas no Linux o
/// `/proc/self/exe` continua sendo este aqui (o mesmo cuidado do processo dos overlays).
fn own_exe() -> PathBuf {
    let current = std::env::current_exe().ok().filter(|path| path.exists());
    if cfg!(target_os = "linux") {
        current.unwrap_or_else(|| "/proc/self/exe".into())
    } else {
        current.or_else(|| std::env::current_exe().ok()).unwrap_or_else(|| "guia-do-exilado".into())
    }
}

/// No Windows, o processo do motor abre sem janela de console (o de depuração do Guia é de console).
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}
