//! `gems.json`: as gemas que o Exile-UI ainda não lista (o comando `areas-e-gemas` refaz o arquivo dele; este só
//! **acrescenta**). O atributo e o tipo vêm das páginas de lista do poe2db; entra a gema que também está na lista
//! oficial do site de trade, o que deixa de fora as que o jogo não usa.
//!
//! Conferido em 16/12/2026: nas 680 gemas que o app e o poe2db têm em comum, o atributo é o mesmo em todas.

use std::collections::{BTreeMap, HashSet};

use regex::Regex;
use serde_json::{json, Value};

use crate::base::{decodificar, gravar_json, ler_json, pausa, Http, Pastas, Recuo, Resultado};
use crate::ordem::comparar;

const ARQUIVO: &str = "data/gems.json";
const LISTA_DO_TRADE: &str = "https://www.pathofexile.com/api/trade2/data/items";
const POE2DB: &str = "https://poe2db.tw/us/";

/// As páginas e o tipo das gemas de cada uma. A de espírito vem primeiro: as dela também aparecem na de habilidades.
const PAGINAS: [(&str, &str); 4] =
    [("Spirit_Gems", "spirit"), ("Skill_Gems", "skill"), ("Support_Gems", "support"), ("Lineage_Supports", "support")];

pub fn importar(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let mut dados = ler_json(&pastas.ler(ARQUIVO))?;
    let oficiais = do_trade(&http.json(LISTA_DO_TRADE)?);
    let mut achadas: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    for (pagina, tipo) in PAGINAS {
        let html = http.texto(&format!("{POE2DB}{pagina}"))?.ok_or_else(|| format!("a página {pagina} não existe"))?;
        let gemas = da_pagina(&html);
        println!("{pagina}: {} gemas", gemas.len());
        for (nome, atributo) in gemas {
            achadas.entry(nome).or_insert((tipo, atributo));
        }
        pausa(600);
    }
    let novas = acrescentar(&mut dados, &achadas, &oficiais)?;
    gravar_json(&pastas.gravar(ARQUIVO), &dados, Recuo::Um)?;
    println!("{novas} gemas novas");
    Ok(())
}

/// Os nomes das gemas na lista oficial do site de trade, em minúsculas como no arquivo.
fn do_trade(lista: &Value) -> HashSet<String> {
    let grupos = lista["result"].as_array().into_iter().flatten();
    grupos
        .filter(|grupo| grupo["id"] == "gem")
        .flat_map(|grupo| grupo["entries"].as_array().into_iter().flatten())
        .filter_map(|gema| gema["type"].as_str().map(str::to_lowercase))
        .collect()
}

/// O nome (em minúsculas) e o atributo de cada gema de uma página: o atributo é a cor do link.
fn da_pagina(html: &str) -> BTreeMap<String, &'static str> {
    let links = Regex::new(r##"<a class="gem_([a-z]+)"[^>]*href="/us/[^"#?]+"[^>]*>([^<]{2,80})</a>"##).expect("padrão fixo");
    links
        .captures_iter(html)
        .filter_map(|link| {
            let atributo = match &link[1] {
                "red" => "str",
                "green" => "dex",
                "blue" => "int",
                _ => return None,
            };
            Some((decodificar(&link[2]).trim().to_lowercase(), atributo))
        })
        .collect()
}

/// Acrescenta ao arquivo as gemas oficiais que ele não tem, na ordem do nome, e diz quantas. O `tier` fica 0, como nas
/// outras em que a fonte não o diz.
fn acrescentar(
    dados: &mut Value,
    achadas: &BTreeMap<String, (&str, &str)>,
    oficiais: &HashSet<String>,
) -> Resultado<usize> {
    let gemas = dados["gems"].as_array_mut().ok_or_else(|| format!("{ARQUIVO}: esperava a lista `gems`"))?;
    let conhecidas: HashSet<String> = gemas.iter().filter_map(|gema| gema["name"].as_str().map(str::to_owned)).collect();
    let antes = gemas.len();
    gemas.extend(
        achadas
            .iter()
            .filter(|(nome, _)| oficiais.contains(*nome) && !conhecidas.contains(*nome))
            .map(|(nome, (tipo, atributo))| json!({"name": nome, "type": tipo, "tier": 0, "attr": atributo})),
    );
    gemas.sort_by(|a, b| comparar(a["name"].as_str().unwrap_or_default(), b["name"].as_str().unwrap_or_default()));
    Ok(gemas.len() - antes)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_cor_do_link_e_o_atributo() {
        let html = r##"<a href="Ballistics"><img></a><a class="gem_green" data-hover="x" href="/us/Ballistics">Ballistics</a>
            <a class="gem_blue" href="/us/Atziris_Communion">Atziri&#39;s Communion</a><a class="gem_red" href="/us/X"><img></a>"##;
        assert_eq!(
            da_pagina(html),
            BTreeMap::from([("atziri's communion".to_owned(), "int"), ("ballistics".to_owned(), "dex")])
        );
    }

    #[test]
    fn so_entra_a_gema_oficial_que_falta() {
        let mut dados = json!({"_source": "x", "gems": [
            {"name": "arc", "type": "skill", "tier": 5, "attr": "int"},
            {"name": "zap", "type": "skill", "tier": 1, "attr": "int"}
        ]});
        let achadas = BTreeMap::from([
            ("arc".to_owned(), ("spirit", "str")),
            ("ballistics".to_owned(), ("support", "dex")),
            ("[dnt] viridi's fang".to_owned(), ("support", "dex")),
        ]);
        let lista = json!({"result": [
            {"id": "gem", "entries": [{"type": "Arc"}, {"type": "Ballistics"}]},
            {"id": "jewel", "entries": [{"type": "[DNT] Viridi's Fang"}]}
        ]});
        assert_eq!(acrescentar(&mut dados, &achadas, &do_trade(&lista)).unwrap(), 1);
        assert_eq!(
            dados["gems"],
            json!([
                {"name": "arc", "type": "skill", "tier": 5, "attr": "int"},
                {"name": "ballistics", "type": "support", "tier": 0, "attr": "dex"},
                {"name": "zap", "type": "skill", "tier": 1, "attr": "int"}
            ]),
            "a que já existe não muda"
        );
    }
}
