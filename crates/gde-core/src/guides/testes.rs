use super::*;

use crate::data::GameData;
use crate::regex_tools::SEARCH_LIMIT;

fn dados() -> GameData {
    GameData::load().expect("os dados embutidos abrem")
}

/// A estrutura de um guia, sem o texto: o que tem de ser igual nos dois idiomas.
fn forma(guide: &Guide) -> Vec<String> {
    let mut out = vec![format!("{} {:?} {:?} {} {:?}", guide.id, guide.category, guide.level, guide.read_min, guide.cover)];
    for chapter in &guide.chapters {
        out.push(format!("cap {} intro={}", chapter.id, chapter.intro.is_some()));
        for block in &chapter.blocks {
            out.push(match block {
                Block::P { .. } => "p".into(),
                Block::Rarity { items } => format!("rarity {:?}", items.iter().map(|i| i.cls).collect::<Vec<_>>()),
                Block::Cur { items } => format!("cur {:?}", items.iter().map(|i| &i.cur).collect::<Vec<_>>()),
                Block::Flow { before, cur, after, .. } => format!(
                    "flow {} {:?} {:?} {cur} {} {:?} {:?}",
                    before.name, before.rarity, before.mods, after.name, after.rarity, after.mods
                ),
                Block::Callout { kind, .. } => format!("callout {kind:?}"),
                Block::Table { head, rows } => {
                    format!("table {} {:?}", head.len(), rows.iter().map(Vec::len).collect::<Vec<_>>())
                }
                Block::Image { src, caption, .. } => format!("image {src} {}", caption.is_some()),
                Block::Code { pattern, note, .. } => format!("code {pattern} {}", note.is_some()),
                Block::Tree => "tree".into(),
                Block::Workshop => "workshop".into(),
                Block::Links { items } => format!("links {:?}", items.iter().map(|l| &l.url).collect::<Vec<_>>()),
                Block::Layers { items, .. } => format!("layers {}", items.len()),
                Block::Bars { items, .. } => format!("bars {items:?}"),
                Block::Stash { pattern, .. } => format!("stash {pattern}"),
            });
        }
    }
    out
}

/// Todo texto de um guia, de todos os campos que aparecem na tela.
fn textos(guide: &Guide) -> Vec<String> {
    let mut out = vec![guide.title.clone(), guide.desc.clone()];
    for chapter in &guide.chapters {
        out.push(chapter.title.clone());
        out.extend(chapter.intro.clone());
        for block in &chapter.blocks {
            out.extend(block_text(block).into_iter().map(str::to_owned));
            if let Block::Links { items } = block {
                out.extend(items.iter().map(|l| l.label.clone()));
            }
            if let Block::Bars { hot, cold, .. } = block {
                out.extend([hot.clone(), cold.clone()]);
            }
            if let Block::Flow { before, after, .. } = block {
                out.extend([before.empty.clone(), after.empty.clone()]);
            }
        }
    }
    out
}

#[test]
fn todos_os_guias_abrem_nos_dois_idiomas() {
    for (id, pt, en) in GUIDE_FILES {
        for (lang, source) in [("pt-BR", pt), ("en", en)] {
            let guide: Guide = serde_json::from_str(source).unwrap_or_else(|err| panic!("{id}.{lang}: {err}"));
            assert_eq!(&guide.id, id, "{lang}");
            assert!(!guide.chapters.is_empty(), "{id}.{lang}");
        }
    }
    assert_eq!(library(UiLang::PtBr).len(), GUIDE_FILES.len());
    assert_eq!(library(UiLang::En).len(), GUIDE_FILES.len());
}

#[test]
fn as_duas_versoes_tem_a_mesma_estrutura() {
    for (pt, en) in library(UiLang::PtBr).iter().zip(library(UiLang::En)) {
        assert_eq!(forma(pt), forma(en), "{}", pt.id);
    }
}

#[test]
fn ids_de_guia_e_de_capitulo_nao_se_repetem() {
    let mut ids: Vec<_> = library(UiLang::PtBr).iter().map(|g| &g.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), GUIDE_FILES.len());
    for guide in library(UiLang::PtBr) {
        assert!(repeated_chapters(guide).is_empty(), "{}", guide.id);
    }
}

/// Todo link abre no navegador, e o app só abre `https`.
#[test]
fn os_links_sao_https() {
    for lang in UiLang::ALL {
        for guide in library(lang) {
            for block in guide.chapters.iter().flat_map(|c| &c.blocks) {
                if let Block::Links { items } = block {
                    for link in items {
                        assert!(link.url.starts_with("https://") && !link.url.contains(' '), "{}", link.url);
                        assert!(!link.label.is_empty());
                    }
                }
            }
        }
    }
}

/// Todo nome marcado é nome oficial do jogo: tem a versão em português no `names-pt.json`.
#[test]
fn todo_nome_marcado_existe_no_jogo() {
    let dados = dados();
    for lang in UiLang::ALL {
        for guide in library(lang) {
            for text in textos(guide) {
                for name in marked_names(&text) {
                    assert!(dados.pt_name(name, None).is_some(), "{}: {name} sem nome oficial", guide.id);
                }
            }
            for block in guide.chapters.iter().flat_map(|c| &c.blocks) {
                let bases: Vec<&str> = match block {
                    Block::Flow { before, after, .. } => vec![&before.name, &after.name],
                    Block::Bars { items, .. } => items.iter().map(|bar| bar.base.as_str()).collect(),
                    _ => Vec::new(),
                };
                for base in bases {
                    assert!(dados.pt_name(base, Some(crate::data::NameKind::Bases)).is_some(), "base {base}");
                }
            }
        }
    }
}

/// Os modificadores dos cartões são frases oficiais: todas têm molde em `modificadores.tsv`.
#[test]
fn todo_modificador_dos_guias_tem_molde() {
    for lang in UiLang::ALL {
        for guide in library(lang) {
            for block in guide.chapters.iter().flat_map(|c| &c.blocks) {
                if let Block::Flow { before, after, .. } = block {
                    for line in before.mods.iter().chain(&after.mods) {
                        assert!(has_mold(line), "{}: {line}", guide.id);
                    }
                }
            }
        }
    }
}

/// Com o jogo em português nada sobra em inglês das marcas, e com o jogo em inglês os nomes ficam os oficiais.
#[test]
fn as_marcas_somem_nos_dois_idiomas_do_jogo() {
    let dados = dados();
    for lang in UiLang::ALL {
        for names in [GameNames::En, GameNames::Pt] {
            let view = dados.view(lang, names);
            for guide in library(lang) {
                for text in textos(guide) {
                    let pronto = prepare(&text, &view);
                    assert!(!pronto.contains('{') && !pronto.contains('}'), "{}: {pronto}", guide.id);
                }
            }
        }
    }
    let pt = dados.view(UiLang::PtBr, GameNames::Pt);
    let en = dados.view(UiLang::PtBr, GameNames::En);
    let texto = "{name:Orb of Transmutation}: transforma; {game:waystones}.";
    assert_eq!(prepare(texto, &pt), "Orbe da Transmutação: transforma; pedras-guia.");
    assert_eq!(prepare(texto, &en), "Orb of Transmutation: transforma; waystones.");
}

/// O português dos guias usa os nomes oficiais: frio, elétrico e evasão, e não gelo, raio e esquiva.
#[test]
fn o_portugues_dos_guias_usa_as_palavras_do_jogo() {
    let proibidas = ["gelo", "raio", "esquiva", "feitiço", "currency", "currencies"];
    for guide in library(UiLang::PtBr) {
        for text in textos(guide) {
            let dobrado = fold(&text);
            for palavra in proibidas {
                let achou = dobrado
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == palavra);
                assert!(!achou, "{}: {palavra:?} em {text:?}", guide.id);
            }
        }
    }
}

/// As buscas para colar no vendedor cabem na barra do jogo (o filtro de itens, de várias linhas, não é busca).
#[test]
fn as_buscas_cabem_na_barra_do_jogo() {
    for guide in library(UiLang::PtBr) {
        for block in guide.chapters.iter().flat_map(|c| &c.blocks) {
            if let Block::Code { pattern, .. } = block {
                if !pattern.contains('\n') {
                    assert!(pattern.chars().count() <= SEARCH_LIMIT, "{pattern}");
                }
            }
        }
    }
}

#[test]
fn o_modificador_sai_no_idioma_do_jogo() {
    assert_eq!(mod_line("+35 to maximum Life", GameNames::Pt), "+35 de vida máxima");
    assert_eq!(mod_line("+35 to maximum Life", GameNames::En), "+35 to maximum Life");
    assert_eq!(mod_line("22% increased Armour", GameNames::Pt), "Armadura aumentada em 22%");
    assert_eq!(mod_line("+18% to Fire Resistance", GameNames::Pt), "+18% à resistência a dano de fogo");
    assert_eq!(mod_line("frase que não existe 3", GameNames::Pt), "frase que não existe 3");
    assert_eq!(mold_of("Adds 3 to 14 Fire damage"), ("Adds # to # Fire damage".into(), vec!["3".into(), "14".into()]));
}

#[test]
fn negrito_por_asteriscos() {
    let partes = segments("a **b** c");
    assert_eq!(
        partes,
        [
            Segment { text: "a ".into(), bold: false },
            Segment { text: "b".into(), bold: true },
            Segment { text: " c".into(), bold: false },
        ]
    );
    assert_eq!(segments("**tudo**"), [Segment { text: "tudo".into(), bold: true }]);
    assert!(segments("").is_empty());
}

fn indice(view: &GameView<'_>) -> Vec<String> {
    library(view.lang).iter().map(|guide| search_text(guide, view)).collect()
}

fn ids<'g>(lista: &[&'g Guide]) -> Vec<&'g str> {
    lista.iter().map(|guide| guide.id.as_str()).collect()
}

#[test]
fn a_busca_acha_pelo_conteudo_sem_acento_e_nos_dois_idiomas_do_jogo() {
    let dados = dados();
    let view = dados.view(UiLang::PtBr, GameNames::Pt);
    let guias = library(UiLang::PtBr);
    let index = indice(&view);
    let estante = Shelf::default();
    let busca = |texto: &str| {
        let filtro = Filter { query: texto.into(), ..Filter::default() };
        ids(&filtro_aplicado(guias, &index, &estante, &filtro))
    };
    assert_eq!(busca(""), ["defesas-resistencias", "equipamentos-campanha", "regex-no-poe2", "craft-basico"]);
    assert!(busca("RESISTENCIA").contains(&"defesas-resistencias"), "sem acento e sem caixa");
    assert_eq!(busca("evasão bloqueio"), ["defesas-resistencias"], "todas as palavras");
    assert_eq!(busca("orbe transmutação"), ["equipamentos-campanha", "craft-basico"], "o nome em português");
    assert_eq!(busca("transmutation"), ["equipamentos-campanha", "craft-basico"], "e o oficial em inglês");
    assert_eq!(busca("artillery"), ["equipamentos-campanha"]);
    assert!(busca("nada disso existe").is_empty());
}

fn filtro_aplicado<'g>(guias: &'g [Guide], index: &[String], estante: &Shelf, filtro: &Filter) -> Vec<&'g Guide> {
    filtered(guias, index, estante, filtro)
}

#[test]
fn categoria_dificuldade_e_estante() {
    let dados = dados();
    let view = dados.view(UiLang::En, GameNames::En);
    let guias = library(UiLang::En);
    let index = indice(&view);
    let mut estante = Shelf::default();
    let lista = |estante: &Shelf, filtro: &Filter| ids(&filtered(guias, &index, estante, filtro));

    let mut filtro = Filter { category: Some(Category::Crafting), ..Filter::default() };
    assert_eq!(lista(&estante, &filtro), ["craft-basico"]);
    assert!(filtro.any());
    filtro.category = Some(Category::Endgame);
    assert!(lista(&estante, &filtro).is_empty());

    let mut filtro = Filter::default();
    filtro.toggle_level(Level::Iniciante);
    assert_eq!(lista(&estante, &filtro).len(), 4);
    filtro.toggle_level(Level::Iniciante);
    assert_eq!(filtro.level, None, "o segundo clique desliga");
    assert!(!filtro.any());

    estante.toggle(Mark::Fav, "regex-no-poe2");
    filtro.toggle_view(ShelfView::Fav);
    assert_eq!(lista(&estante, &filtro), ["regex-no-poe2"]);
    filtro.toggle_view(ShelfView::Fav);
    assert_eq!(filtro.view, ShelfView::All);

    // O histórico vem do mais recente para o mais antigo.
    estante.open(&guias[0]);
    estante.open(&guias[3]);
    filtro.view = ShelfView::Recent;
    assert_eq!(lista(&estante, &filtro), ["craft-basico", "defesas-resistencias"]);
}

#[test]
fn a_estante_guarda_o_capitulo_e_marca_lido_no_fim() {
    let guia = &library(UiLang::PtBr)[3];
    let ultimo = guia.chapters.len() - 1;
    let mut estante = Shelf::default();
    assert_eq!(estante.open(guia), 0);
    estante.go(guia, 2);
    assert!(estante.started(&guia.id));
    assert!(!estante.is_done(&guia.id));
    assert_eq!(estante.open(guia), 2, "volta onde parou");
    estante.go(guia, ultimo);
    assert!(estante.is_done(&guia.id));
    assert!(!estante.started(&guia.id), "lido não é \"continuar\"");
    estante.go(guia, ultimo);
    assert_eq!(estante.done.len(), 1, "não repete");

    // Capítulo guardado além do fim (o guia encolheu) fica no último.
    estante.progress.insert(guia.id.clone(), 99);
    assert_eq!(estante.chapter(guia), ultimo);
}

#[test]
fn o_historico_guarda_vinte_sem_repetir() {
    let guia = &library(UiLang::PtBr)[0];
    let mut estante = Shelf { recent: (0..25).map(|i| format!("g{i}")).collect(), ..Shelf::default() };
    estante.open(guia);
    assert_eq!(estante.recent.len(), RECENT_MAX);
    assert_eq!(estante.recent[0], guia.id);
    estante.open(guia);
    assert_eq!(estante.recent.iter().filter(|id| **id == guia.id).count(), 1);
}

/// O arquivo pode ter sido mexido à mão: o que não for lista de textos vira vazio, e nada derruba.
#[test]
fn a_estante_le_o_arquivo_com_folga() {
    let lido = Shelf::from_json(&serde_json::json!({
        "fav": ["a", 3, null, "b"],
        "later": "nao-e-lista",
        "recent": ["c"],
        "progress": { "a": 2, "b": -1, "c": "x" },
    }));
    assert_eq!(lido.fav, ["a", "b"]);
    assert!(lido.later.is_empty());
    assert_eq!(lido.recent, ["c"]);
    assert_eq!(lido.progress.get("a"), Some(&2));
    assert_eq!(lido.progress.len(), 1);
    assert_eq!(Shelf::from_json(&serde_json::Value::Null), Shelf::default());

    // E volta igual depois de gravado.
    let texto = serde_json::to_value(&lido).unwrap();
    assert_eq!(Shelf::from_json(&texto), lido);
}

#[test]
fn as_colunas_da_tabela_seguem_o_app_atual() {
    let linhas = |a: &str, b: &str| vec![vec![a.to_owned(), b.to_owned()]];
    assert_eq!(column_weights(3, &[]), [9, 20, 20]);
    assert_eq!(column_weights(2, &linhas("curto", "um texto bem mais comprido que o outro")), [10, 24]);
    assert_eq!(column_weights(2, &linhas("um texto comprido aqui", "curto")), [16, 10]);
    assert_eq!(column_weights(1, &[]), [1]);
}
