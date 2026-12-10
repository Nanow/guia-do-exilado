//! Área de transferência, a mesma no Linux e no Windows.
//!
//! No app em Electron isto é o módulo `clipboard` do Electron. Aqui é o `arboard`. No Wayland ele fala o
//! protocolo `data-control` — e a prova de conceito mediu o que era a última dúvida em aberto: **a seleção
//! publicada pelo XWayland aparece sim** por esse caminho, então o texto do item copiado pelo jogo
//! sob Proton chega ao app. No Windows é a área de transferência do sistema (`OpenClipboard`).
//!
//! # Quando o app lê
//!
//! Só com o PoE 2 em foco — a checagem é de quem chama (a plataforma de cada sistema), para a
//! regra ficar num lugar só. É o que amarra a leitura a uma ação do jogador dentro do jogo, em vez
//! de o app ficar olhando o que o jogador copia no navegador.
//!
//! # Por que numa linha própria
//!
//! Ler é pedir o texto **a quem copiou** e esperar a resposta, e no Wayland o `arboard` espera para sempre. Se esse
//! programa travar, quem chamou trava junto: aqui seria a interface do Guia. Por isso a leitura acontece
//! em outra linha e quem pede espera só [`READ_PATIENCE`]. (No Windows a espera é por quem estiver com a área aberta,
//! que costuma soltá-la logo; o prazo é o mesmo.)
//!
//! Escrever depende só do compositor, e ele pode demorar com a máquina ocupada (o jogo carregando). Desistir
//! cedo ali seria pior que esperar: o texto é aceito logo depois, e quem pediu já teria dito que não deu. Por
//! isso a espera é outra, [`WRITE_PATIENCE`].

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::log::DebugLog;

/// Quanto se espera por quem copiou. O jogo responde em poucos milissegundos.
const READ_PATIENCE: Duration = Duration::from_millis(250);

/// Quanto se espera para o compositor aceitar um texto. Folgado, e ainda menor que o prazo da vigia dos menus:
/// a escolha no menu de regex escreve com o menu à vista.
const WRITE_PATIENCE: Duration = Duration::from_millis(1500);

/// Um pedido à linha da área de transferência, e por onde a resposta volta.
enum Job {
    Read(Sender<Option<String>>),
    Write(String, Sender<bool>),
}

/// A área de transferência da sessão.
pub struct Clipboard {
    /// A linha que fala com o sistema. Nasce no primeiro uso: num app que nunca copia nada, nada é aberto.
    worker: Option<Sender<Job>>,
    /// Já avisei que não dá para usar? (Para não encher o `debug.log` a cada volta do laço.)
    avisou: bool,
    log: DebugLog,
}

impl Clipboard {
    pub fn new(log: DebugLog) -> Self {
        Self { worker: None, avisou: false, log }
    }

    /// Texto que está na área de transferência. `None` quando está vazia, não é texto ou ninguém respondeu.
    pub fn text(&mut self) -> Option<String> {
        self.ask(Job::Read, READ_PATIENCE, "ler").flatten()
    }

    /// Põe texto (o comando de chat que a macro vai colar com `Ctrl+V`).
    pub fn set_text(&mut self, text: &str) -> bool {
        let text = text.to_owned();
        self.ask(move |answer| Job::Write(text, answer), WRITE_PATIENCE, "escrever").unwrap_or(false)
    }

    /// Faz um pedido e espera a resposta, por pouco tempo. `what` é o que se tentou, para o registro: nunca o texto.
    fn ask<T>(
        &mut self,
        job: impl FnOnce(Sender<T>) -> Job,
        patience: Duration,
        what: &str,
    ) -> Option<T> {
        let worker = self.worker()?;
        let since = Instant::now();
        let (answer, reply) = mpsc::channel();
        if worker.send(job(answer)).is_err() {
            // A linha acabou (a ligação não abriu ou morreu): a próxima tentativa abre outra.
            self.worker = None;
            return None;
        }
        match reply.recv_timeout(patience) {
            Ok(found) => {
                // Respondeu: um próximo silêncio é outro episódio, e vale outra linha no registro.
                self.avisou = false;
                let spent = since.elapsed();
                if spent > READ_PATIENCE {
                    self.log.line(&format!("área de transferência: {what} demorou {} ms", spent.as_millis()));
                }
                Some(found)
            }
            Err(err) => {
                // Quem está do outro lado não respondeu. A linha presa fica para trás e termina sozinha
                // quando ele responder ou fechar; a próxima tentativa usa outra.
                let why = match err {
                    mpsc::RecvTimeoutError::Timeout => "ninguém respondeu a tempo",
                    mpsc::RecvTimeoutError::Disconnected => "a ligação caiu",
                };
                self.warn(&format!("ao {what}, {why}"));
                self.worker = None;
                None
            }
        }
    }

    fn warn(&mut self, why: &str) {
        if !self.avisou {
            self.log.line(&format!("área de transferência indisponível: {why}"));
            self.avisou = true;
        }
    }

    fn worker(&mut self) -> Option<Sender<Job>> {
        if self.worker.is_none() {
            let (sender, jobs) = mpsc::channel();
            let log = self.log.clone();
            let spawned = std::thread::Builder::new()
                .name("gde-copia".into())
                .spawn(move || serve(&jobs, &log));
            match spawned {
                Ok(_) => self.worker = Some(sender),
                Err(err) => self.warn(&err.to_string()),
            }
        }
        self.worker.clone()
    }
}

/// Atende os pedidos até ninguém mais poder fazê-los.
fn serve(jobs: &Receiver<Job>, log: &DebugLog) {
    let mut area: Option<arboard::Clipboard> = None;
    while let Ok(job) = jobs.recv() {
        if area.is_none() {
            area = match arboard::Clipboard::new() {
                Ok(area) => Some(area),
                Err(err) => {
                    log.line(&format!("área de transferência não abriu: {err}"));
                    return;
                }
            };
        }
        let Some(open) = &mut area else { return };
        match job {
            Job::Read(answer) => {
                let found = open.get_text();
                // Sem texto, ou quem copiou já fechou: comum e esperado. A ligação pode ter morrido junto.
                let broken = found.is_err();
                let _ = answer.send(found.ok().filter(|text| !text.is_empty()));
                if broken {
                    area = None;
                }
            }
            Job::Write(text, answer) => match open.set_text(text) {
                Ok(()) => {
                    let _ = answer.send(true);
                }
                Err(err) => {
                    log.line(&format!("não deu para escrever na área de transferência: {err}"));
                    let _ = answer.send(false);
                    area = None;
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::PastaDeTeste;

    /// A pasta vem primeiro para sair por último, depois de tudo o que escreve nela.
    fn area(name: &str) -> (PastaDeTeste, Clipboard) {
        let pasta = PastaDeTeste::nova(&format!("clip-{name}"));
        let area = Clipboard::new(pasta.log());
        (pasta, area)
    }

    /// **Nenhum teste lê nem escreve na área de transferência do jogador** — ela é dele. O que se confere é a
    /// espera, com uma linha de mentira no lugar da que fala com o sistema.
    #[test]
    fn quem_copiou_e_travou_nao_trava_o_app() {
        let (_pasta, mut area) = area("trava");
        let (sender, jobs) = mpsc::channel();
        area.worker = Some(sender);
        let since = std::time::Instant::now();
        assert_eq!(area.text(), None, "ninguém atende");
        let spent = since.elapsed();
        // O teto é folgado de propósito: ele inclui gravar a linha no registro, e com a máquina ocupada (a bateria
        // inteira e outras compilações ao lado) a conta já deu 1,85 s no Windows (10/12/2026), com o limite em 1 s.
        // Que ler usa o prazo curto, e não o de escrever, o `escrever_espera_o_compositor_ocupado` confere pela
        // resposta que chega tarde.
        assert!(spent >= READ_PATIENCE && spent < Duration::from_secs(10), "{spent:?}");
        assert!(area.worker.is_none(), "a linha presa fica para trás");
        drop(jobs);
    }

    /// Aconteceu com o jogo carregando (01/12/2026): o compositor demorou, o texto entrou logo depois, e a tela
    /// já tinha dito que não deu.
    #[test]
    fn escrever_espera_o_compositor_ocupado() {
        let (_pasta, mut area) = area("ocupado");
        let (sender, jobs) = mpsc::channel();
        area.worker = Some(sender);
        std::thread::spawn(move || {
            while let Ok(job) = jobs.recv() {
                std::thread::sleep(READ_PATIENCE + Duration::from_millis(100));
                match job {
                    Job::Read(answer) => drop(answer.send(Some("tarde demais".into()))),
                    Job::Write(_, answer) => answer.send(true).unwrap(),
                }
            }
        });
        assert!(area.set_text("/hideout"), "demorou, mas aceitou");
        assert!(area.worker.is_some(), "a linha segue servindo");
        assert_eq!(area.text(), None, "ler continua com o prazo curto");
    }

    /// Um silêncio por episódio no registro: depois de responder, o próximo silêncio é contado de novo.
    #[test]
    fn responder_de_novo_rearma_o_aviso() {
        let (_pasta, mut area) = area("rearma");
        let (sender, jobs) = mpsc::channel();
        area.worker = Some(sender);
        assert_eq!(area.text(), None);
        assert!(area.avisou);
        drop(jobs);
        let (sender, jobs) = mpsc::channel();
        area.worker = Some(sender);
        std::thread::spawn(move || {
            while let Ok(Job::Write(_, answer)) = jobs.recv() {
                answer.send(true).unwrap();
            }
        });
        assert!(area.set_text("x"));
        assert!(!area.avisou);
    }

    #[test]
    fn a_linha_morta_e_trocada_por_outra() {
        let (_pasta, mut area) = area("morta");
        let (sender, jobs) = mpsc::channel();
        area.worker = Some(sender);
        drop(jobs);
        assert_eq!(area.text(), None);
        assert!(area.worker.is_none());
    }

    #[test]
    fn a_resposta_volta_para_quem_pediu() {
        let (_pasta, mut area) = area("volta");
        let (sender, jobs) = mpsc::channel();
        area.worker = Some(sender);
        std::thread::spawn(move || {
            while let Ok(job) = jobs.recv() {
                match job {
                    Job::Read(answer) => answer.send(Some("texto".into())).unwrap(),
                    Job::Write(text, answer) => answer.send(text == "/hideout").unwrap(),
                }
            }
        });
        assert_eq!(area.text().as_deref(), Some("texto"));
        assert!(area.set_text("/hideout"));
        assert!(!area.set_text("outra"));
    }

    /// Nada é aberto enquanto ninguém pede.
    #[test]
    fn nasce_sem_abrir_nada() {
        assert!(area("nada").1.worker.is_none());
    }
}
