//! `gde-importar`: refaz os dados do jogo em `assets/` a partir das fontes. É a ferramenta de quem mantém o app; não
//! entra no pacote (`cargo xtask pacotes` só compila o `guia-do-exilado`).
//!
//! Porte (02/12/2026) dos `scripts/import-*.mjs` do app em Electron, que gravavam em `public/`, a pasta do Angular.
//! Os dados do Craft entraram em 11/12/2026 (`cargo run -p gde-importar -- craft`, em `craft.rs`), porte do
//! `scripts/importar-craft-poe2db.py`, que saiu do repositório.
//!
//! ```text
//! cargo run -p gde-importar -- <comando> [argumentos] [--saida <pasta>]
//! ```

mod augments;
mod base;
mod craft;
mod exileui;
mod figuras;
mod frases;
mod gemas;
mod icone_do_app;
mod icones;
mod missoes;
mod nomes;
mod ordem;
mod pesos;

use std::path::PathBuf;
use std::process::ExitCode;

use base::{Http, Pastas, Resultado};

const AJUDA: &str = "\
gde-importar — refaz os dados do jogo em assets/ a partir das fontes

Uso: cargo run -p gde-importar -- <comando> [argumentos] [--saida <pasta>]

Comandos que leem uma cópia local de outro projeto:
  areas-e-gemas <pasta do Exile-UI>      data/areas.json e data/gems.json
  mods-de-mapa <pasta do Exile-UI>       data/map-mods.json
  augments <pasta do Exiled-Exchange-2>  data/augments.json (runas, núcleos d'alma e ídolos)
  textos-do-trade <pasta do Exiled-Exchange-2>
                          data/textos-do-trade.tsv (o que o jogo escreve diferente da lista do site de
                          trade, nos dois idiomas; pede também as duas listas ao site)

Comandos que pedem ao poe2db.tw (um pedido por vez, com pausa):
  missoes                 data/quests.json (nome em português pareado pelo endereço da missão)
  nomes                   data/names-pt.json: classes, bases, únicos e áreas que faltam
  chefes                  data/names-pt.json: os chefes do guia que faltam
  itens-de-recompensa     data/names-pt.json: os itens das recompensas de missão que faltam
  nomes-do-cambio         data/names-pt.json: as moedas e os itens do câmbio (da lista oficial do site de
                          trade nas duas línguas) e as gemas de linhagem que faltam
  craft [opções] [classes]
                          data/craft/<Classe>.json e index.json (os dados do simulador de Craft, em
                          inglês e português) e icons/bases/*.webp (as figuras das bases que faltam).
                          Sem classes, todas as da lista; uma classe que falha não para as outras.
                            --cache <pasta>  onde guardar as páginas baixadas (sem ela, uma pasta
                                             temporária do sistema); a que já está lá não é pedida
                            --sem-imagens    não baixa as figuras das bases
                            --so-indice      só refaz o index.json com os arquivos que já existem
                            --so-bases       só troca as bases no arquivo que já existe (os modificadores
                                             ficam): para a classe cuja calculadora o site não tem inteira
                            --pesos-de <pasta>  os arquivos de classe de antes, de onde sai o peso estimado do
                                             modificador que o site ainda lista sem peso (padrão: os de assets/)

Comando que pede ao poe.ninja:
  icones                  icons/ninja/*.webp, icons/misc/*.webp e data/icons.json

Comandos que pedem ao site de trade (a lista dos itens) e ao poe2db.tw:
  gemas-que-faltam        data/gems.json: as gemas que o Exile-UI ainda não lista (depois do areas-e-gemas)
  figuras                 icons/poe2db/*.webp e data/icons.json: únicos, frascos, charms, jewels,
                          waystones, gemas e o resto que o poe.ninja não lista; as bases do Craft
                          entram no mapa sem download

Comandos sem rede:
  nomes-extra             data/names-pt.json: os nomes de names-pt-extra.txt que faltam
  recompensas-no-guia     data/guide.json: as recompensas de quests.json em cada passo
  icone-do-app            icones/app/*.png e app.ico, desenhados de icones/app/app.svg e pequeno.svg

Os comandos de names-pt.json só acrescentam: nome que já existe não é trocado (o que o site escreve
diferente aparece no resumo), a não ser o que ainda estava em inglês. Ordem sugerida depois de uma liga
nova: missoes, recompensas-no-guia, nomes, chefes, itens-de-recompensa, nomes-do-cambio, nomes-extra,
icones, craft, figuras.

--saida <pasta>  grava numa pasta de teste no lugar de assets/ (lê de lá o que já tiver sido gravado,
                 e de assets/ o resto), para comparar antes de trocar os dados de verdade.";

fn main() -> ExitCode {
    match executar(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}

fn executar(argumentos: Vec<String>) -> Resultado<()> {
    let mut saida = None;
    let mut resto = Vec::new();
    let mut lista = argumentos.into_iter();
    while let Some(argumento) = lista.next() {
        match argumento.as_str() {
            "--saida" => saida = Some(PathBuf::from(lista.next().ok_or("--saida precisa de uma pasta")?)),
            "-h" | "--help" | "ajuda" => {
                println!("{AJUDA}");
                return Ok(());
            }
            _ => resto.push(argumento),
        }
    }
    let Some((comando, parametros)) = resto.split_first() else {
        println!("{AJUDA}");
        return Err("falta o comando".into());
    };
    let pastas = Pastas::achar(saida)?;
    let pasta = |o_que: &str| -> Resultado<PathBuf> {
        match parametros {
            [pasta] => Ok(PathBuf::from(pasta)),
            _ => Err(format!("{comando} precisa da {o_que}").into()),
        }
    };
    let sem_parametros = || -> Resultado<()> {
        if parametros.is_empty() {
            Ok(())
        } else {
            Err(format!("{comando} não recebe argumentos").into())
        }
    };
    match comando.as_str() {
        "areas-e-gemas" => exileui::areas_e_gemas(&pastas, &pasta("pasta do Exile-UI")?),
        "mods-de-mapa" => exileui::mods_de_mapa(&pastas, &pasta("pasta do Exile-UI")?),
        "augments" => augments::importar(&pastas, &pasta("pasta do Exiled-Exchange-2")?),
        "textos-do-trade" => frases::importar(&pastas, &Http::new(), &pasta("pasta do Exiled-Exchange-2")?),
        "missoes" => sem_parametros().and_then(|()| missoes::missoes(&pastas, &Http::new())),
        "nomes" => sem_parametros().and_then(|()| nomes::nomes(&pastas, &Http::new())),
        "chefes" => sem_parametros().and_then(|()| nomes::chefes(&pastas, &Http::new())),
        "itens-de-recompensa" => sem_parametros().and_then(|()| nomes::itens_de_recompensa(&pastas, &Http::new())),
        "nomes-do-cambio" => sem_parametros().and_then(|()| nomes::nomes_do_cambio(&pastas, &Http::new())),
        // As opções e as classes do `craft` são dele: chegam aqui como vieram, e ele as lê.
        "craft" => craft::importar(&pastas, &Http::new(), parametros),
        "icones" => sem_parametros().and_then(|()| icones::importar(&pastas, &Http::new())),
        "gemas-que-faltam" => sem_parametros().and_then(|()| gemas::importar(&pastas, &Http::new())),
        "figuras" => sem_parametros().and_then(|()| figuras::importar(&pastas, &Http::new())),
        "nomes-extra" => sem_parametros().and_then(|()| nomes::nomes_extra(&pastas)),
        "recompensas-no-guia" => sem_parametros().and_then(|()| missoes::recompensas_no_guia(&pastas)),
        "icone-do-app" => sem_parametros().and_then(|()| icone_do_app::gerar(&pastas)),
        outro => Err(format!("comando desconhecido: {outro} (veja --help)").into()),
    }
}
