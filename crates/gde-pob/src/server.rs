//! O processo `--pob`: lê um pedido por linha do stdin, responde uma linha no stdout, um pedido por vez.
//!
//! O stdout é só da conversa: o que o PoB2 imprime vai para o stderr (o `print` e o `ConPrintf` do `hospede.lua`), que o
//! app guarda para explicar uma queda. O processo fecha com o pedido `shutdown` ou quando o app fecha o stdin.
//!
//! Com a conversa parada há [`QUIET`], o motor coleta o lixo do Lua se ele cresceu ([`Engine::tidy`]).

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde_json::Value;

use crate::engine::Engine;
use crate::protocol::{Call, Code, Failure, Reply, Request, Response};

/// O argumento que faz o executável do Guia ser o processo do motor. Interno: quem o passa é o app.
pub const ARGUMENT: &str = "--pob";

/// Quanto tempo sem pedido antes de coletar o lixo do Lua. O app manda os pedidos de uma comparação um atrás do outro
/// (abrir, conferir, carregar a build, comparar), com milissegundos entre eles: a coleta (0,3 a 0,4 s de processador)
/// espera a conversa parar, para não atrasar nenhum.
pub const QUIET: Duration = Duration::from_secs(1);

/// Este processo é o do motor?
pub fn is_child() -> bool {
    std::env::args().nth(1).as_deref() == Some(ARGUMENT)
}

/// Roda o processo do motor pelo stdin e pelo stdout e devolve o código de saída.
pub fn run_stdio() -> i32 {
    match serve(io::BufReader::new(io::stdin()), io::stdout().lock()) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("[pob] a conversa com o app caiu: {err}");
            1
        }
    }
}

/// O laço: até o `shutdown` ou o fim da entrada. As linhas chegam por uma thread à parte, para o laço saber quando a
/// conversa parou; o Lua fica nesta.
pub fn serve(input: impl BufRead + Send + 'static, mut output: impl Write) -> io::Result<()> {
    let (sender, lines) = mpsc::channel();
    // Sem `join`: depois do `shutdown` ela pode continuar presa lendo o stdin, e sai junto com o processo.
    std::thread::spawn(move || {
        for line in input.lines() {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut engine: Option<Engine> = None;
    let mut untidy = false;
    loop {
        let line = if untidy {
            match lines.recv_timeout(QUIET) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) => {
                    untidy = false;
                    if let Some(engine) = engine.as_mut() {
                        engine.tidy();
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match lines.recv() {
                Ok(line) => line,
                Err(_) => break,
            }
        };
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let (response, stop) = match read_request(&line) {
            Ok(request) => {
                let stop = request.call == Call::Shutdown;
                (Response::new(request.id, handle(&mut engine, request.call)), stop)
            }
            Err((id, failure)) => (Response::new(id, Err(failure)), false),
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
        if stop {
            break;
        }
        untidy = engine.is_some();
    }
    Ok(())
}

/// O pedido, ou o erro com o `id` que deu para ler (para o app saber de qual pedido é).
fn read_request(line: &str) -> Result<Request, (u64, Failure)> {
    let value: Value =
        serde_json::from_str(line).map_err(|err| (0, Failure::new(Code::InvalidInput, format!("pedido ilegível: {err}"))))?;
    let id = value.get("id").and_then(Value::as_u64).unwrap_or(0);
    serde_json::from_value(value).map_err(|err| {
        let code = if err.to_string().contains("unknown variant") { Code::UnknownMethod } else { Code::InvalidInput };
        (id, Failure::new(code, err.to_string()))
    })
}

fn handle(engine: &mut Option<Engine>, call: Call) -> Result<Reply, Failure> {
    match call {
        Call::Ping => Ok(Reply::Status(engine.as_ref().map(Engine::status).unwrap_or_default())),
        Call::Open { program } => {
            let same = engine.as_ref().is_some_and(|e| e.program() == std::path::absolute(&program).unwrap_or_default());
            if !same {
                // O antigo fecha antes: dois PoB2 abertos dobrariam a memória.
                *engine = None;
                *engine = Some(Engine::open(&program)?);
            }
            Ok(Reply::Status(engine.as_ref().map(Engine::status).unwrap_or_default()))
        }
        Call::LoadBuild { path, main } => {
            let engine = opened(engine)?;
            let summary = engine.load_build(&path)?;
            if main.is_none() {
                return Ok(Reply::Build(summary));
            }
            engine.ensure_main(main)?;
            engine.summary().map(Reply::Build)
        }
        Call::Evaluate { item, build, main, slot, weapon_set } => {
            prepared(engine, build.as_deref(), main, weapon_set)?.evaluate_in(&item, slot.as_deref()).map(Reply::Comparison)
        }
        Call::TradeQuery { slot, item, build, main, weights, options, weapon_set } => {
            let engine = prepared(engine, build.as_deref(), main, weapon_set)?;
            engine.trade_query(&slot, item.as_deref(), &weights, options).map(Reply::TradeWeights)
        }
        Call::Summary { build, main } => prepared(engine, build.as_deref(), main, None)?.summary().map(Reply::Build),
        Call::Skills { build, main } => {
            prepared(engine, build.as_deref(), main, None)?.skills().map(|skills| Reply::Skills { skills })
        }
        Call::Shutdown => Ok(Reply::Bye),
    }
}

/// O motor aberto, com a build (recarregada se o arquivo mudou), a habilidade principal e o conjunto de armas do pedido.
fn prepared<'a>(
    engine: &'a mut Option<Engine>,
    build: Option<&Path>,
    main: Option<u32>,
    weapon_set: Option<u32>,
) -> Result<&'a mut Engine, Failure> {
    let engine = opened(engine)?;
    if let Some(build) = build {
        engine.ensure_build(build)?;
    }
    engine.ensure_main(main)?;
    engine.ensure_weapon_set(weapon_set)?;
    Ok(engine)
}

fn opened(engine: &mut Option<Engine>) -> Result<&mut Engine, Failure> {
    engine.as_mut().ok_or_else(|| Failure::new(Code::NotOpen, "o PoB2 ainda não foi aberto"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::engine::tests::{Falso, BUILD, ELMO};
    use crate::protocol::Status;

    fn conversa(linhas: &[String]) -> Vec<Response> {
        let entrada = linhas.join("\n");
        let mut saida = Vec::new();
        serve(io::Cursor::new(entrada.into_bytes()), &mut saida).unwrap();
        String::from_utf8(saida).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn pedido(id: u64, call: Call) -> String {
        serde_json::to_string(&Request { id, call }).unwrap()
    }

    #[test]
    fn responde_cada_pedido_na_ordem_e_para_no_shutdown() {
        let falso = Falso::novo("servidor");
        let build = falso.build(BUILD);
        let respostas = conversa(&[
            pedido(1, Call::Ping),
            pedido(2, Call::Evaluate { item: ELMO.into(), build: None, main: None, slot: None, weapon_set: None }),
            pedido(3, Call::Open { program: falso.programa() }),
            pedido(4, Call::Open { program: falso.programa() }),
            pedido(5, Call::Evaluate { item: ELMO.into(), build: Some(build.clone()), main: None, slot: None, weapon_set: None }),
            "{ não é json".into(),
            r#"{"id":7,"method":"apagar_tudo"}"#.into(),
            r#"{"id":8,"method":"load_build","params":{}}"#.into(),
            String::new(),
            pedido(9, Call::Shutdown),
            pedido(10, Call::Ping),
        ]);
        let ids: Vec<u64> = respostas.iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5, 0, 7, 8, 9], "linha vazia não responde; depois do shutdown, nada");
        let mut respostas = respostas.into_iter().map(Response::into_result);
        assert_eq!(respostas.next().unwrap(), Ok(Reply::Status(Status::default())), "ping sem nada aberto");
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::NotOpen);
        let Ok(Reply::Status(aberto)) = respostas.next().unwrap() else { panic!("open") };
        assert_eq!(aberto.version.as_deref(), Some("9.9.9"));
        assert!(matches!(respostas.next().unwrap(), Ok(Reply::Status(_))), "a mesma pasta reaproveita");
        let Ok(Reply::Comparison(comparacao)) = respostas.next().unwrap() else { panic!("evaluate") };
        assert_eq!(comparacao.slots[0].slot, "Helmet", "com a build no pedido, carrega antes");
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::InvalidInput);
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::UnknownMethod);
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::InvalidInput, "sem o caminho da build");
        assert_eq!(respostas.next().unwrap(), Ok(Reply::Bye));
    }

    /// A entrada que entrega as linhas e depois fica esperando, como o stdin com o app ainda aberto.
    struct Aberta(io::Cursor<Vec<u8>>);

    impl io::Read for Aberta {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.read(buf)? {
                0 => loop {
                    std::thread::park();
                },
                n => Ok(n),
            }
        }
    }

    #[test]
    fn fecha_no_shutdown_com_o_stdin_ainda_aberto() {
        let entrada = [pedido(1, Call::Ping), pedido(2, Call::Shutdown)].join("\n") + "\n";
        let (fim, terminou) = mpsc::channel();
        std::thread::spawn(move || {
            let mut saida = Vec::new();
            let resultado = serve(io::BufReader::new(Aberta(io::Cursor::new(entrada.into_bytes()))), &mut saida);
            let _ = fim.send((resultado.is_ok(), String::from_utf8(saida).unwrap().lines().count()));
        });
        let (ok, respostas) = terminou.recv_timeout(Duration::from_secs(10)).expect("o laço esperou a thread que lê o stdin");
        assert!(ok);
        assert_eq!(respostas, 2);
    }

    #[test]
    fn a_busca_de_upgrades_passa_pela_conversa() {
        use gde_core::pob::trade::WeightOptions;

        let falso = Falso::novo("servidor-busca");
        let build = falso.build(BUILD);
        let busca = |slot: &str, item: Option<&str>| Call::TradeQuery {
            slot: slot.into(),
            item: item.map(str::to_owned),
            build: Some(build.clone()),
            main: None,
            weights: Vec::new(),
            options: WeightOptions::default(),
            weapon_set: None,
        };
        let respostas = conversa(&[
            pedido(1, busca("Helmet", None)),
            pedido(2, Call::Open { program: falso.programa() }),
            pedido(3, busca("Helmet", Some(ELMO))),
            pedido(4, busca("Bolso", None)),
            r#"{"id":5,"method":"trade_query","params":{}}"#.into(),
            r#"{"id":6,"method":"trade_query","params":{"slot":"Ring 1","weights":[{"stat":"Life","weight":3}]}}"#.into(),
        ]);
        let mut respostas = respostas.into_iter().map(Response::into_result);
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::NotOpen);
        assert!(matches!(respostas.next().unwrap(), Ok(Reply::Status(_))));
        let Ok(Reply::TradeWeights(pesos)) = respostas.next().unwrap() else { panic!("trade_query") };
        assert!(pesos.temporary, "com a build no pedido, carrega antes; o item copiado entra no slot");
        assert_eq!((pesos.category.as_str(), pesos.min_weight), ("armour.helmet", 90.0));
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::SlotInvalid);
        assert_eq!(respostas.next().unwrap().unwrap_err().code, Code::InvalidInput, "sem o slot");
        let Ok(Reply::TradeWeights(anel)) = respostas.next().unwrap() else { panic!("trade_query sem build no pedido") };
        assert_eq!(anel.mods[0].gain, 30.0, "+10 de vida × peso 3, com a build que já estava carregada");
    }
}
