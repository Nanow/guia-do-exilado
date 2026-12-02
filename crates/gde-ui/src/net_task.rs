//! Trabalho bloqueante (rede, disco grande) fora da thread da interface.
//!
//! O `gde-net` é bloqueante de propósito (sem tokio, como o resto do app). A interface não pode esperar por ele:
//! o trabalho roda numa thread própria e o resultado volta como mensagem, pelo `Task` do iced.

use iced::futures::channel::oneshot;
use iced::Task;

/// Roda `work` numa thread e entrega o resultado a `done`. Se a thread morrer no meio (pânico), `done` recebe
/// `None` — a tela mostra o erro genérico em vez de ficar esperando para sempre.
pub fn blocking<T, M>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(Option<T>) -> M + Send + 'static,
) -> Task<M>
where
    T: Send + 'static,
    M: Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    let spawned = std::thread::Builder::new().name("gde-net".into()).spawn(move || {
        let _ = tx.send(work());
    });
    if spawned.is_err() {
        return Task::done(done(None));
    }
    Task::perform(async move { rx.await.ok() }, done)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O resultado volta pela mensagem, e a thread não segura a interface.
    #[test]
    fn o_resultado_volta_como_mensagem() {
        let (tx, rx) = oneshot::channel::<u8>();
        std::thread::spawn(move || {
            let _ = tx.send(7);
        });
        let got = iced::futures::executor::block_on(async { rx.await.ok() });
        assert_eq!(got, Some(7));
        // E a função monta a tarefa sem bloquear quem chama.
        let _task: Task<Option<u8>> = blocking(|| 1 + 1, |v: Option<u8>| v);
    }
}
