//! A coluna dos materiais: os tipos numa trilha à esquerda (Moedas, Essências, Profanar...) e, ao lado, a pesquisa e
//! um material por linha, já aberto: o ícone, o nome, o preço, o que ele faz e, quando tem níveis (Normal, Maior,
//! Perfeito), um chip para cada nível. Quando não serve para o item agora, o motivo vai escrito. A pesquisa olha
//! todos os tipos e todos os níveis de uma vez.

use iced::border::Radius;
use iced::widget::{button, column, container, scrollable, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{self, Action, Forgemark, MatTier, Material, Omen, OmenAction, OMENS};
use gde_core::craft::bench::{self as craft_bench, Bench, MatGroup, MatTab};
use gde_core::maps::profiles::fold;
use gde_core::{Dictionary, GameView};

use super::{frame, mat_icon, mat_name, mod_lang, note, panel_title, shown, tier_chip, Message, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Touch};

/// A largura da trilha dos tipos, em pixels do desenho.
const RAIL: f32 = 80.0;
/// O recuo dos avisos que ficam embaixo de uma linha: alinha com o nome, depois do ícone.
const INDENT: f32 = 50.0;

/// O que as linhas precisam para se desenhar.
#[derive(Clone, Copy)]
struct Shelf<'s, 'v> {
    state: &'s State,
    bench: &'s Bench,
    theme: Theme,
    dict: Dictionary,
    view: GameView<'v>,
}

/// Por que este material não serve agora, já traduzido. `None` = serve.
fn blocked(bench: &Bench, dict: Dictionary, mat: &Material) -> Option<String> {
    craft::why_not(&bench.item, &bench.data, mat, &[]).map(|err| {
        let n = err.n.map(|n| n.to_string()).unwrap_or_default();
        dict.tp(err.key, &[("n", &n)])
    })
}

/// A chave do nome de um nível de material.
const fn tier_key(tier: MatTier) -> &'static str {
    match tier {
        MatTier::Lesser => "craft.tierName.lesser",
        MatTier::Normal | MatTier::Emotion => "craft.tierName.normal",
        MatTier::Greater => "craft.tierName.greater",
        MatTier::Perfect => "craft.tierName.perfect",
        MatTier::Corrupted | MatTier::Alloy => "craft.tierName.corrupted",
    }
}

/// O nome do tipo de um grupo (sem o nível), no idioma do jogo.
fn type_name(view: GameView<'_>, mat: &Material) -> String {
    match mat.action {
        Action::Desecrate => String::new(),
        // O nome sem Lesser/Greater/Perfect: vale para as essências, as runas e as moedas.
        _ => shown(view, &craft::essence_type(&mat.name)),
    }
}

/// O nome do nível de um material, no idioma do jogo ("Maior", "Perfeito"; "Normal" quando o nome não tem nível).
fn tier_label(view: GameView<'_>, dict: Dictionary, mat: &Material) -> String {
    let label = craft_bench::tier_label(&shown(view, &mat.name), &type_name(view, mat));
    if label.is_empty() { dict.t(tier_key(mat.tier)) } else { label }
}

/// O que o material faz: a frase e, para a essência, a liga e o que se encaixa, o modificador que ele garante (que a
/// linha mostra à parte, em azul).
pub(super) fn desc(dict: Dictionary, view: GameView<'_>, mat: &Material) -> (String, Option<String>) {
    let lang = mod_lang(view);
    let (phrase, fixed) = match mat.action {
        // A emoção de lado sorteado garante uma de duas linhas: as duas aparecem.
        Action::Essence if mat.alt.is_some() => {
            let lines: Vec<String> = mat.rows().map(|row| craft_bench::row_text(row, lang)).collect();
            let both = match lines.as_slice() {
                [a, b] => dict.tp("craft.desc.emotionOr", &[("a", a), ("b", b)]),
                _ => lines.join("\n"),
            };
            (dict.t("craft.desc.emotionTwo"), Some(both))
        }
        Action::Essence => {
            let key = match mat.tier {
                MatTier::Emotion => "craft.desc.emotion",
                MatTier::Alloy => "craft.desc.alloy",
                MatTier::Perfect | MatTier::Corrupted => "craft.desc.essencePerfect",
                _ => "craft.desc.essence",
            };
            (dict.t(key), mat.row.as_ref().map(|row| craft_bench::row_text(row, lang)))
        }
        Action::Desecrate => {
            let mut text = dict.t(if mat.altered { "craft.desc.altered" } else { "craft.desc.desecrate" });
            if let Some(max) = mat.max_ilvl {
                text = format!("{text} {}", dict.tp("craft.maxIlvl", &[("n", &max.to_string())]));
            }
            (text, None)
        }
        Action::Flux => (dict.t(&format!("craft.desc.{}", mat.id.replace(':', "."))), None),
        // O nível mínimo aqui é o do item, e a frase já diz: não é o "só rola modificadores de nível..." das moedas.
        Action::Bloodmark => return (dict.tp("craft.desc.bloodmark", &[("n", &mat.min_lvl.to_string())]), None),
        // O nível mínimo é o do modificador que a reforja põe; o máximo, o do item para a de subir tier.
        Action::Forgemark => {
            let phrase = match mat.mark {
                Some(Forgemark::Upgrading) => {
                    let max = mat.max_ilvl.unwrap_or(craft::UPGRADE_MAX_ILVL).to_string();
                    dict.tp("craft.desc.forgemarkUp", &[("n", &max)])
                }
                _ if mat.min_lvl > 0 => dict.tp("craft.desc.forgemarkMin", &[("n", &mat.min_lvl.to_string())]),
                _ => dict.t("craft.desc.forgemark"),
            };
            return (phrase, None);
        }
        Action::Socket => {
            let effect = mat.socket.as_ref().map(|s| if lang == craft::ModLang::Pt && !s.pt.is_empty() { s.pt.clone() } else { s.en.clone() });
            (dict.t("craft.desc.socket"), effect)
        }
        Action::Transmute => (dict.t("craft.desc.transmute"), None),
        Action::Augment => (dict.t("craft.desc.augment"), None),
        Action::Regal => (dict.t("craft.desc.regal"), None),
        Action::Alchemy => (dict.t("craft.desc.alchemy"), None),
        Action::Chaos => (dict.t("craft.desc.chaos"), None),
        Action::Exalt => (dict.t("craft.desc.exalt"), None),
        Action::Annul => (dict.t("craft.desc.annul"), None),
        Action::Divine => (dict.t("craft.desc.divine"), None),
        Action::Fracture => (dict.t("craft.desc.fracture"), None),
    };
    let fixed = fixed.filter(|text| !text.is_empty());
    // O nível mínimo (Greater, Perfect, o osso Ancient) vai na própria frase; a que termina em ":" espera o modificador.
    if mat.min_lvl > 0 && fixed.is_none() {
        return (format!("{phrase} {}", dict.tp("craft.minLvl", &[("n", &mat.min_lvl.to_string())])), None);
    }
    (phrase, fixed)
}

/// O que o presságio muda, com a moeda em que ele age na frente ("Exalted Orb: só prefixos"). O da revelação já diz
/// onde age.
pub(super) fn omen_effect(dict: Dictionary, view: GameView<'_>, omen: &Omen) -> String {
    let effect = dict.t(&format!("craft.omenFx.{}", format!("{:?}", omen.effect).to_lowercase()));
    let on = match omen.actions.first() {
        Some(OmenAction::On(Action::Desecrate)) => Some(dict.t(MatTab::Desecrate.label_key())),
        Some(OmenAction::On(action)) => {
            craft::CURRENCIES.iter().find(|m| m.action == *action && m.tier == MatTier::Normal).map(|m| shown(view, &m.name))
        }
        Some(OmenAction::Swap) => Some(dict.t("craft.omenOn.swap")),
        Some(OmenAction::Reveal) | None => None,
    };
    match on {
        Some(on) => dict.tp("craft.omenOn", &[("orb", &on), ("effect", &effect)]),
        None => effect,
    }
}

// ───────────────────────────── a pesquisa ─────────────────────────────

/// As palavras da pesquisa, sem maiúscula nem acento. Vazio = sem pesquisa.
pub(super) fn words(query: &str) -> Vec<String> {
    fold(query).split_whitespace().map(str::to_owned).collect()
}

/// Todas as palavras aparecem nestes textos? Maiúscula e acento não contam.
fn has_all(words: &[String], texts: &[&str]) -> bool {
    let all = fold(&texts.join(" "));
    words.iter().all(|word| all.contains(word.as_str()))
}

/// As linhas de um tipo de material. Os ossos são uma linha cada (Gnawed, Preserved, Ancient...): no jogo são itens
/// diferentes, não níveis.
fn tab_groups(bench: &Bench, tab: MatTab) -> Vec<MatGroup> {
    if tab == MatTab::Desecrate {
        bench.materials.bones.iter().map(|bone| MatGroup { key: bone.id.clone(), list: vec![bone.clone()] }).collect()
    } else {
        bench.materials.groups(tab)
    }
}

/// O que a pesquisa achou num tipo: as linhas, cada uma com o nível que ela mostra (o normal, se ele foi achado; senão
/// o primeiro achado), e os presságios.
#[derive(Debug, Default)]
pub(super) struct Found {
    pub tab: MatTab,
    pub groups: Vec<(MatGroup, Material)>,
    pub omens: Vec<&'static Omen>,
}

impl Found {
    fn len(&self) -> usize {
        self.groups.len() + self.omens.len()
    }
}

/// A pesquisa: em todos os tipos da classe, na ordem da trilha, o que tem todas as palavras no nome do tipo, no nome
/// do material (o do jogo e o em inglês) ou no que ele faz. Só os tipos com algum achado.
pub(super) fn search(bench: &Bench, dict: Dictionary, view: GameView<'_>, words: &[String]) -> Vec<Found> {
    bench
        .materials
        .tabs()
        .into_iter()
        .map(|tab| {
            let label = dict.t(tab.label_key());
            if tab == MatTab::Omens {
                let hit = |omen: &&Omen| has_all(words, &[&label, omen.name, &shown(view, omen.name), &omen_effect(dict, view, omen)]);
                return Found { tab, omens: OMENS.iter().filter(hit).collect(), ..Found::default() };
            }
            let hit = |mat: &Material| {
                let (phrase, fixed) = desc(dict, view, mat);
                has_all(words, &[&label, &mat.name, &mat_name(view, mat), &phrase, fixed.as_deref().unwrap_or_default()])
            };
            let groups = tab_groups(bench, tab)
                .into_iter()
                .filter_map(|group| {
                    let hits: Vec<&Material> = group.list.iter().filter(|mat| hit(mat)).collect();
                    let pref = hits.iter().find(|mat| mat.tier == MatTier::Normal).or_else(|| hits.first()).map(|mat| (*mat).clone())?;
                    Some((group, pref))
                })
                .collect();
            Found { tab, groups, ..Found::default() }
        })
        .filter(|found| found.len() > 0)
        .collect()
}

// ───────────────────────────── a coluna ─────────────────────────────

pub(super) fn view<'a>(state: &'a State, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let shelf = Shelf { state, bench, theme, dict, view };
    let words = words(&state.mat_query);
    let searching = !words.is_empty();
    let tabs = bench.materials.tabs();
    let rail = tabs.iter().fold(Column::new().spacing(theme.px(4.0)).width(Length::Fill), |rail, tab| {
        let icon = mat_icon(view, bench.materials.tab_icon_names(*tab), theme.px(30.0), false);
        // Na pesquisa a lista é de todos os tipos: nenhum fica marcado, e clicar num deles sai dela.
        rail.push(rail_btn(theme, icon, dict.t(tab.label_key()), !searching && state.tab == *tab, Message::Tab(*tab)))
    });
    let rail = container(
        scrollable(container(rail).padding(Padding::from([theme.px(8.0), theme.px(6.0)])))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill),
    )
    .width(Length::Fixed(theme.px(RAIL)))
    .height(Length::Fill)
    .style(|_| container::Style { background: Some(Background::Color(tk::BG_2)), ..Default::default() });

    let (list, usable, total) = if searching {
        found(&shelf, &words)
    } else if state.tab == MatTab::Omens {
        omens(&shelf)
    } else {
        tab_shelf(&shelf)
    };
    let mut head = Row::new().align_y(iced::Alignment::Center).push(container(panel_title(theme, dict.t("craft.materials"))).width(Length::Fill));
    // Sem nada achado, quem fala é a lista ("Nada encontrado para...").
    if total > 0 || !searching {
        head = head.push(note(theme, dict.tp("craft.usable", &[("n", &usable.to_string()), ("total", &total.to_string())]), tk::MUTED));
    }
    let search = widgets::search_field_clearable(theme, &dict.t("craft.matSearch"), &state.mat_query, Message::Search, Message::Search(String::new()));
    let side = column![
        container(search).padding(Padding::from([theme.px(8.0), theme.px(10.0)])),
        widgets::hairline(tk::LINE),
        container(list_scroll(theme, list)).height(Length::Fill),
    ]
    .width(Length::Fill);
    let body = Row::new().push(rail).push(vertical_line()).push(side).height(Length::Fill);
    frame(theme, head.into(), body.into(), None)
}

/// O motivo de uma linha inteira não servir (`None` = algum nível serve): o do nível normal.
fn group_reason(shelf: &Shelf<'_, '_>, group: &MatGroup) -> Option<String> {
    let main = group.main()?;
    if group.list.iter().any(|m| blocked(shelf.bench, shelf.dict, m).is_none()) { None } else { blocked(shelf.bench, shelf.dict, main) }
}

/// As linhas do tipo aberto. Devolve também quantas servem agora e quantas são.
fn tab_shelf<'a>(shelf: &Shelf<'_, '_>) -> (Element<'a, Message>, usize, usize) {
    let Shelf { state, bench, theme, dict, .. } = *shelf;
    let groups = tab_groups(bench, state.tab);
    let reasons: Vec<Option<String>> = groups.iter().map(|group| group_reason(shelf, group)).collect();
    let usable = reasons.iter().filter(|reason| reason.is_none()).count();
    // Nenhuma serve, e pelo mesmo motivo (os soquetes cheios, o item normal para as essências): o motivo vai uma vez
    // só, em cima da lista, em vez de repetido em cada linha.
    let common = match reasons.first() {
        Some(Some(first)) if usable == 0 && reasons.iter().all(|reason| reason.as_ref() == Some(first)) => Some(first.clone()),
        _ => None,
    };
    let mut list = Column::new().spacing(theme.px(4.0));
    if let Some(common) = &common {
        list = list.push(container(note(theme, dict.tp("craft.blocked", &[("why", common)]), tk::TEXT_2)).padding(Padding::from([theme.px(4.0), theme.px(8.0)])));
    }
    for (group, reason) in groups.iter().zip(reasons) {
        list = list.extend(entry(shelf, group, None, reason.is_some(), common.as_deref()));
    }
    if groups.is_empty() {
        list = list.push(note(theme, dict.t("craft.noMaterials"), tk::MUTED));
    }
    (list.into(), usable, groups.len())
}

/// O que a pesquisa achou, com um título por tipo. Devolve também quantos servem agora e quantos são.
fn found<'a>(shelf: &Shelf<'_, '_>, words: &[String]) -> (Element<'a, Message>, usize, usize) {
    let Shelf { state, bench, theme, dict, view } = *shelf;
    let hits = search(bench, dict, view, words);
    let (mut usable, mut total) = (0, 0);
    let mut list = Column::new().spacing(theme.px(4.0));
    for hit in &hits {
        let head = Row::new()
            .align_y(iced::Alignment::Center)
            .push(container(widgets::eyebrow(theme, &dict.t(hit.tab.label_key()))).width(Length::Fill))
            .push(note(theme, hit.len().to_string(), tk::MUTED));
        list = list.push(container(head).padding(Padding { top: theme.px(6.0), right: theme.px(8.0), bottom: 0.0, left: theme.px(8.0) }));
        for (group, pref) in &hit.groups {
            let reason = group_reason(shelf, group);
            usable += usize::from(reason.is_none());
            list = list.extend(entry(shelf, group, Some(pref), reason.is_some(), None));
        }
        for omen in &hit.omens {
            list = list.push(omen_row(shelf, omen));
        }
        usable += hit.omens.len();
        total += hit.len();
    }
    if total == 0 {
        let none = column![
            text(dict.tp("craft.matSearch.none", &[("q", state.mat_query.trim())])).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT),
            note(theme, dict.t("craft.matSearch.hint"), tk::MUTED),
        ]
        .spacing(theme.px(6.0));
        list = list.push(container(none).padding(Padding::from([theme.px(16.0), theme.px(8.0)])));
    }
    (list.into(), usable, total)
}

/// O corpo que rola da lista: mais justo que o das outras colunas, porque cada linha já tem a folga dela.
fn list_scroll<'a>(theme: Theme, content: Element<'a, Message>) -> Element<'a, Message> {
    scrollable(container(content).width(Length::Fill).padding(Padding {
        top: theme.px(8.0),
        right: theme.px(12.0),
        bottom: theme.px(10.0),
        left: theme.px(8.0),
    }))
    .direction(widgets::slim_bar())
    .style(widgets::slim_rail)
    .height(Length::Fill)
    .into()
}

/// A linha de um material, já aberta: a cara (o que ela mostra é o nível na mão; sem nenhum na mão, o `pref` da
/// pesquisa ou o normal), os chips dos níveis e, com o material na mão, os avisos dele. `dim` = nenhum nível serve
/// agora; `common` = o motivo que a lista já disse uma vez, em cima.
fn entry<'a>(shelf: &Shelf<'_, '_>, group: &MatGroup, pref: Option<&Material>, dim: bool, common: Option<&str>) -> Option<Element<'a, Message>> {
    let Shelf { state, bench, theme, dict, view } = *shelf;
    let held = group.list.iter().find(|m| state.selected.as_deref() == Some(m.id.as_str()));
    let on = held.is_some();
    let mat = held.or(pref).or_else(|| group.main())?;
    let why = blocked(bench, dict, mat).filter(|why| common != Some(why.as_str()));
    let (about, fixed) = desc(dict, view, mat);
    // O ícone do nível à vista (a essência Perfect tem o dela); sem ele, o do tipo.
    let names = std::iter::once(mat.name.as_str()).chain(group.icon_names());
    let face = row_face(
        theme,
        mat_icon(view, names, theme.px(32.0), dim),
        Face {
            name: mat_name(view, mat),
            price: state.price_text(&mat.name, 1, dict, view),
            about: Some(about),
            fixed,
            // Na mão, o motivo vira aviso: é o que o clique no item vai responder.
            why: why.map(|why| if on { (dict.tp("craft.blocked", &[("why", &why)]), tk::DANGER) } else { (why, tk::MUTED) }),
            dim,
            on,
        },
    );
    let mut entry = Column::new().push(row_btn(theme, face, on, dim, Message::Pick(mat.id.clone())));
    let under = Padding { top: 0.0, right: theme.px(8.0), bottom: theme.px(8.0), left: theme.px(INDENT) };
    if group.list.len() > 1 {
        let tiers = group.list.iter().fold(Row::new().spacing(theme.px(6.0)), |line, tier| {
            let off = blocked(bench, dict, tier).is_some();
            line.push(tier_chip(theme, tier_label(view, dict, tier), on && tier.id == mat.id, off, Message::Pick(tier.id.clone())))
        });
        // Os chips começam na beirada da linha, embaixo do ícone: assim os quatro níveis das essências cabem numa fileira.
        entry = entry.push(container(tiers.wrap().vertical_spacing(theme.px(6.0))).padding(Padding { left: theme.px(8.0), ..under }));
    }
    // Com o material na mão, o que a frase curta deixou de fora.
    let mut notes: Vec<Element<'a, Message>> = Vec::new();
    if on && mat.action == Action::Bloodmark {
        // O que a bancada simplifica: no jogo a marca e a reforja são dois passos, e os pesos não são públicos.
        notes.push(note(theme, dict.t("craft.bloodmark.more"), tk::MUTED));
    } else if on && mat.action == Action::Forgemark {
        // Como a marca espera a reforja, o que a bancada recusa enquanto isso e o que não foi conferido.
        notes.push(note(theme, dict.t("craft.forgemark.more"), tk::MUTED));
        if mat.mark == Some(Forgemark::Upgrading) {
            notes.push(note(theme, dict.t("craft.forgemark.moreUp"), tk::MUTED));
        } else if mat.min_lvl > 0 {
            notes.push(note(theme, dict.t("craft.minLvlMore"), tk::MUTED));
        }
    } else if on && mat.tier == MatTier::Emotion {
        // Uma por item, sem o presságio de lado; e o que a de lado sorteado tem de próprio.
        if mat.alt.is_some() {
            let opens = mat.row.as_ref().is_some_and(|row| row.fam == craft::EXTRA_MOD_FAMILY);
            notes.push(note(theme, dict.t(if opens { "craft.emotion.extra" } else { "craft.emotion.effect" }), tk::MUTED));
        }
        notes.push(note(theme, dict.t("craft.emotion.more"), tk::MUTED));
    } else if on && mat.min_lvl > 0 {
        notes.push(note(theme, dict.t("craft.minLvlMore"), tk::MUTED));
    }
    if on && mat.action == Action::Desecrate && bench.unrevealed() {
        notes.push(note(theme, dict.t("craft.revealHint"), tk::COPPER_2));
    }
    if !notes.is_empty() {
        entry = entry.push(container(Column::with_children(notes).spacing(theme.px(4.0))).padding(under));
    }
    Some(row_frame(entry, on))
}

/// A linha de um presságio: o efeito embaixo do nome; os ativos ficam acesos e vão para a faixa "na mão".
fn omen_row<'a>(shelf: &Shelf<'_, '_>, omen: &'static Omen) -> Element<'a, Message> {
    let Shelf { state, theme, dict, view, .. } = *shelf;
    let on = state.omens.contains(&omen.id);
    let face = row_face(
        theme,
        mat_icon(view, [omen.name], theme.px(32.0), false),
        Face { name: shown(view, omen.name), price: None, about: Some(omen_effect(dict, view, omen)), fixed: None, why: None, dim: false, on },
    );
    row_frame(Column::new().push(row_btn(theme, face, on, false, Message::Omen(omen.id))), on)
}

/// As linhas dos presságios.
fn omens<'a>(shelf: &Shelf<'_, '_>) -> (Element<'a, Message>, usize, usize) {
    let list = OMENS.iter().fold(Column::new().spacing(shelf.theme.px(4.0)), |list, omen| list.push(omen_row(shelf, omen)));
    (list.into(), OMENS.len(), OMENS.len())
}

/// O que a cara de uma linha escreve.
struct Face {
    name: String,
    /// O preço, ao lado do nome.
    price: Option<String>,
    /// O que o material faz.
    about: Option<String>,
    /// O modificador que ele garante, em azul.
    fixed: Option<String>,
    /// Por que não serve agora, com a cor do aviso.
    why: Option<(String, Color)>,
    dim: bool,
    on: bool,
}

/// A cara de uma linha: o ícone (ou a primeira letra do nome), o nome com o preço ao lado e, embaixo, o que o
/// material faz e o motivo de não servir.
fn row_face<'a>(theme: Theme, icon: Option<Element<'a, Message>>, face: Face) -> Element<'a, Message> {
    let Face { name, price, about, fixed, why, dim, on } = face;
    let side = theme.px(32.0);
    let icon = icon.unwrap_or_else(|| {
        // Sem ícone no conjunto do poe.ninja: a primeira letra, num círculo.
        let letter = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        container(text(letter).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .center_x(Length::Fixed(side))
            .center_y(Length::Fixed(side))
            .style(|_| container::Style {
                border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
                ..Default::default()
            })
            .into()
    });
    let ink = if dim {
        tk::MUTED
    } else if on {
        tk::NAV_ACTIVE
    } else {
        tk::TEXT
    };
    let mut title = Row::new().spacing(theme.px(8.0)).push(text(name).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink).width(Length::Fill));
    if let Some(price) = price {
        title = title.push(note(theme, price, tk::MUTED));
    }
    let mut words = Column::new().spacing(theme.px(1.0)).width(Length::Fill).push(title);
    if let Some(about) = about {
        words = words.push(note(theme, about, tk::TEXT_2));
    }
    if let Some(fixed) = fixed {
        words = words.push(note(theme, fixed, tk::BLUE));
    }
    if let Some((why, color)) = why {
        words = words.push(note(theme, why, color));
    }
    Row::new().spacing(theme.px(10.0)).align_y(iced::Alignment::Start).push(icon).push(words).into()
}

/// O botão de uma linha. A que não serve continua clicável: pega o material, e o motivo fica escrito.
fn row_btn<'a>(theme: Theme, face: Element<'a, Message>, on: bool, dim: bool, message: Message) -> Element<'a, Message> {
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(5.0), theme.px(8.0)]))
        .on_press(message)
        .style(move |_, status| {
            let lit = Touch::of(status).lit() && !on;
            button::Style {
                background: lit.then(|| Background::Color(tk::with_alpha(tk::EMBER, if dim { 0.03 } else { 0.06 }))),
                text_color: tk::TEXT,
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

/// A moldura de uma linha: acesa (o "você está aqui" em cobre) quando é o material na mão.
fn row_frame<'a>(entry: Column<'a, Message>, on: bool) -> Element<'a, Message> {
    container(entry)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: on.then(|| tk::vertical(tk::with_alpha(tk::COPPER, 0.20), tk::with_alpha(tk::COPPER, 0.05))),
            border: Border { color: if on { tk::COPPER } else { Color::TRANSPARENT }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Um botão da trilha dos tipos: o ícone com o nome embaixo.
fn rail_btn<'a>(theme: Theme, icon: Option<Element<'a, Message>>, label: String, on: bool, message: Message) -> Element<'a, Message> {
    let icon = icon.unwrap_or_else(|| Space::new().width(theme.px(30.0)).height(theme.px(30.0)).into());
    let face = column![
        icon,
        text(label)
            .font(tk::body_font())
            .size(theme.fs(Fs::Xs))
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center),
    ]
    .spacing(theme.px(3.0))
    .width(Length::Fill)
    .align_x(iced::Alignment::Center);
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(7.0), theme.px(2.0)]))
        .on_press(message)
        .style(move |_, status| {
            let lit = Touch::of(status).lit();
            button::Style {
                background: if on {
                    Some(tk::vertical(tk::with_alpha(tk::COPPER, 0.28), tk::with_alpha(tk::COPPER, 0.08)))
                } else if lit {
                    Some(Background::Color(tk::with_alpha(tk::EMBER, 0.06)))
                } else {
                    None
                },
                text_color: if on {
                    tk::NAV_ACTIVE
                } else if lit {
                    tk::EMBER
                } else {
                    tk::TEXT_2
                },
                border: Border { color: if on { tk::COPPER_DIM } else { Color::TRANSPARENT }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

/// O fio entre a trilha e a lista.
fn vertical_line<'a>() -> Element<'a, Message> {
    container(Space::new().width(1).height(Length::Fill))
        .style(|_| container::Style { background: Some(Background::Color(tk::LINE)), ..Default::default() })
        .into()
}
