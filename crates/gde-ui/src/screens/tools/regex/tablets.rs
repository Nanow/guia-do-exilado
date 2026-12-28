//! Criar Regex › Tábuas: o tipo, a raridade e as utilizações; os modificadores, com o que se quer e o que se evita; e o
//! resumo, com a busca do baú e a mesma escolha no site de trade.
//!
//! A busca sai no idioma em que o jogo está. As regras estão no `gde-core` (`regex_tools::tablets`). A vista mora
//! dentro da Criar Regex ([`super::create`]), e as mensagens dela sobem embrulhadas em [`Root::Tablets`].

use std::time::Instant;

use iced::widget::{column, container, row, tooltip, Column, Row, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::data::GameNames;
use gde_core::regex_tools::finds;
use gde_core::regex_tools::tablets::{self as rules, tablets, Mode, Rarity, Selection, StatLine, MAX_USES};
use gde_core::Dictionary;

use super::create::{
    body_of, column_of, generated, heading, kinds, picked, sides, Done, Keep, Kind, Message as Root, DONE, MAX_NAME,
};
use super::{gutter, label, new_id, say, side_panel, upright, Action, Desk, Scene};
use crate::screens::site::{self, Trade};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, Icon};

#[derive(Debug, Clone)]
pub enum Message {
    /// Marca ou desmarca um tipo, pelo nome em inglês.
    Base(&'static str),
    Rarity(Rarity),
    Uses(i64),
    /// Um passo no mínimo de utilizações: para cima (`true`) ou para baixo.
    StepUses(bool),
    Mode(Mode),
    Want(&'static str),
    Avoid(&'static str),
    /// O mínimo de um modificador pedido, como foi digitado.
    Min(&'static str, String),
    Query(String),
    Name(String),
    Clear,
    Copy,
    Save { fav: bool },
    /// Abre a mesma escolha no site de trade.
    Trade,
}

#[derive(Debug, Default)]
pub struct State {
    sel: Selection,
    query: String,
    name: String,
    done: Option<(Done, Instant)>,
    trade: Trade,
}


const fn mode_key(mode: Mode) -> &'static str {
    match mode {
        Mode::All => "regex.vendor.all",
        Mode::Any => "regex.vendor.any",
        Mode::AtLeast2 => "regex.tb.atLeast2",
    }
}

/// O nome que a busca ganha se o jogador não der outro: os tipos escolhidos, ou "Tábuas".
fn suggested(sel: &Selection, names: GameNames, dict: Dictionary) -> String {
    let bases: Vec<&str> =
        tablets().bases.iter().filter(|base| sel.has_base(&base.en)).map(|base| base.name(names)).collect();
    if bases.is_empty() { dict.t("regex.kind.tablets") } else { bases.join(", ") }
}

/// Um modificador com o mínimo pedido: "… · 5 ou mais".
fn with_min(dict: Dictionary, name: &str, min: i64) -> String {
    if min > 0 { format!("{name} · {}", dict.tp("regex.tb.orMore", &[("n", &min.to_string())])) } else { name.to_owned() }
}

impl State {
    /// Uma seleção de exemplo, para a captura.
    pub fn demo(&mut self) {
        self.sel.toggle_base("Ritual Tablet");
        self.sel.rarity = Rarity::Rare;
        self.sel.min_uses = 8;
        let wanted = [
            ("Monsters Sacrificed at Ritual Altars in Map grant #% increased Tribute", 20),
            ("#% increased Rarity of Items found in Map", 10),
            ("Map contains # additional Shrines", 0),
        ];
        for (key, min) in wanted {
            self.sel.toggle_want(key);
            self.sel.set_min(key, min);
        }
        self.sel.toggle_avoid("Rerolling Favours at Ritual Altars in Map costs #% reduced Tribute");
        self.sel.toggle_avoid("#% increased Gold found in Map");
    }

    pub(super) fn trade(&mut self) -> &mut Trade {
        &mut self.trade
    }

    pub(super) fn tick(&mut self, now: Instant) {
        self.done.take_if(|(_, until)| now >= *until);
        self.trade.tick(now);
    }

    pub(super) fn copied(&mut self, now: Instant) {
        self.done = Some((Done::Copy, now + DONE));
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> Action {
        match message {
            Message::Base(en) => self.sel.toggle_base(en),
            Message::Rarity(rarity) => self.sel.rarity = rarity,
            Message::Uses(uses) => self.sel.set_min_uses(uses),
            Message::StepUses(up) => self.sel.step_uses(up),
            Message::Mode(mode) => self.sel.mode = mode,
            Message::Want(key) => self.sel.toggle_want(key),
            Message::Avoid(key) => self.sel.toggle_avoid(key),
            // O limite de cada modificador é a regra que põe.
            Message::Min(key, text) => self.sel.set_min(key, widgets::digits(&text, 4)),
            Message::Query(text) => self.query = text,
            Message::Name(text) => self.name = text.chars().take(MAX_NAME).collect(),
            Message::Clear => self.sel.clear(),
            Message::Copy => {
                if let Some(text) = rules::search(&self.sel, desk.config.ui.game_names).usable() {
                    return Action::Copy(text.to_owned());
                }
            }
            Message::Save { fav } => return self.save(fav, desk),
            // Um pedido por vez: o botão já fica apagado, mas um clique duplo não manda dois.
            Message::Trade if self.trade.is_opening() => {}
            Message::Trade => {
                let trade = rules::trade(&self.sel, desk.config.price.listing);
                if !trade.is_empty() {
                    return Action::Trade(trade.query);
                }
            }
        }
        Action::None
    }

    /// Guarda a busca em Meus RegEx, com o nome digitado ou o sugerido. A seleção fica.
    fn save(&mut self, fav: bool, desk: &mut Desk<'_>) -> Action {
        let names = desk.config.ui.game_names;
        let found = rules::search(&self.sel, names);
        let Some(text) = found.usable() else { return Action::None };
        let typed = self.name.trim();
        let name = if typed.is_empty() { suggested(&self.sel, names, desk.dict) } else { typed.to_owned() };
        // Como nos equipamentos: aqui o jogador dá o nome, e cada nome guardado é uma entrada.
        desk.config.regex.add(new_id(), &name, &desk.dict.t("regex.kind.tablets"), text, fav);
        self.done = Some((if fav { Done::Fav } else { Done::Save }, desk.now + DONE));
        Action::Save
    }

    pub(super) fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Root> {
        let theme = scene.theme;
        let (left, right) = sides(theme);
        row![
            container(self.types(scene)).width(Length::Fixed(theme.px(left))),
            upright(),
            container(self.modifiers(scene)).width(Length::Fill),
            upright(),
            side_panel(theme, right, self.summary(scene)),
        ]
        .height(Length::Fill)
        .into()
    }

    // ───────────────── o tipo, a raridade e as utilizações ─────────────────

    fn types<'a>(&self, scene: Scene<'_>) -> Element<'a, Root> {
        let Scene { theme, dict, pace, .. } = scene;
        let names = scene.names();
        let block = |key: &str, body: Element<'a, Root>| -> Element<'a, Root> {
            column![say(theme, dict.t(key), Fs::Sm, tk::MUTED), body].spacing(theme.px(8.0)).into()
        };
        let picks = || Row::new().spacing(theme.px(8.0));
        // Debaixo do título "Tábuas", o botão diz só o que muda de um tipo para o outro.
        let bases = tablets().bases.iter().fold(picks(), |bases, base| {
            let on = self.sel.has_base(&base.en);
            bases.push(widgets::pick(theme, base.short(names).to_owned(), on, false, Root::Tablets(Message::Base(&base.en))))
        });
        let rarities = Rarity::ALL.iter().fold(picks(), |rarities, rarity| {
            let on = self.sel.rarity == *rarity;
            rarities.push(widgets::pick(theme, dict.t(site::rarity_key(*rarity)), on, false, Root::Tablets(Message::Rarity(*rarity))))
        });
        // Toda tábua tem pelo menos uma utilização: o mínimo começa em duas.
        let uses = self.sel.min_uses;
        let shown = if uses > 1 { uses.to_string() } else { "—".to_owned() };
        let down = (uses > 1).then_some(Root::Tablets(Message::StepUses(false)));
        let up = (uses < MAX_USES).then_some(Root::Tablets(Message::StepUses(true)));
        let lang = if names == GameNames::Pt { "mp.q.lang.pt" } else { "mp.q.lang.en" };
        let list = Column::new()
            .spacing(theme.px(18.0))
            .push(kinds(theme, dict, Kind::Tablets))
            .push(heading(theme, dict.t("regex.kind.tablets")))
            .push(block("regex.tb.type", bases.wrap().vertical_spacing(theme.px(8.0)).into()))
            .push(block("regex.tb.rarity", rarities.wrap().vertical_spacing(theme.px(8.0)).into()))
            .push(block("regex.tb.uses", widgets::plain_stepper(theme, pace, shown, down, up)))
            .push(say(theme, dict.t(lang), Fs::Sm, tk::MUTED));
        column_of(theme, list, Padding { left: gutter(theme), right: theme.px(18.0), ..Padding::ZERO })
    }

    // ───────────────── modificadores ─────────────────

    fn modifiers<'a>(&'a self, scene: Scene<'_>) -> Element<'a, Root> {
        let Scene { theme, dict, .. } = scene;
        let names = scene.names();
        let modes = [Mode::All, Mode::Any, Mode::AtLeast2].map(|mode| (dict.t(mode_key(mode)), mode)).into();
        let rule = row![
            say(theme, dict.t("regex.mode.before"), Fs::Md, tk::TEXT_2),
            widgets::select_value(theme, modes, self.sel.mode, |mode| Root::Tablets(Message::Mode(mode))),
            say(theme, dict.t("regex.mode.after"), Fs::Md, tk::TEXT_2),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(theme.px(6.0));
        let mut head = column![heading(theme, dict.t("regex.sec.mods")), rule].spacing(theme.px(8.0));
        if self.sel.mode == Mode::AtLeast2 {
            head = head.push(say(theme, dict.t("regex.tb.atLeast2.d"), Fs::Sm, tk::MUTED));
        }
        let search = widgets::search_field(theme, &dict.t("regex.search.mods"), &self.query, |text| {
            Root::Tablets(Message::Query(text))
        });
        let legend = |icon: Icon, color: iced::Color, key: &str| {
            row![widgets::glyph(theme, icon, theme.px(12.0), color), say(theme, dict.t(key), Fs::Xs, tk::MUTED)]
                .spacing(theme.px(6.0))
                .align_y(Alignment::Center)
        };
        let legend = row![
            legend(Icon::Check, tk::COPPER_2, "regex.tb.legend.want"),
            legend(Icon::Ban, tk::DANGER, "regex.tb.legend.avoid"),
        ]
        .spacing(theme.px(16.0));

        // Primeiro o que só o tipo escolhido tem, depois o que rola em qualquer tábua.
        let data = tablets();
        let possible = self.sel.possible();
        let found = |line: &StatLine| finds(&line.pt, &self.query) || finds(&line.key, &self.query);
        let mut list = Column::new().spacing(theme.px(20.0));
        let mut shown = 0;
        let mut group = |title: String, lines: Vec<&(&'static StatLine, i64)>| {
            if lines.is_empty() {
                return None;
            }
            shown += lines.len();
            let rows = lines.iter().fold(Column::new(), |rows, (line, _)| rows.push(self.line(scene, line)));
            Some(column![say(theme, title, Fs::Sm, tk::COPPER_2), widgets::hairline(tk::LINE), rows].spacing(theme.px(6.0)))
        };
        for base in data.bases.iter().filter(|base| self.sel.has_base(&base.en)) {
            let own = possible
                .iter()
                .filter(|(line, _)| !data.everywhere(line) && line.subs.contains(&base.sub) && found(line))
                .collect();
            list = list.push(group(base.name(names).to_owned(), own));
        }
        let common = possible.iter().filter(|(line, _)| data.everywhere(line) && found(line)).collect();
        list = list.push(group(dict.t("regex.tb.everywhere"), common));
        if shown == 0 {
            list = list.push(say(theme, dict.t("regex.noMatch"), Fs::Md, tk::MUTED));
        }
        if self.sel.bases.is_empty() {
            list = list.push(say(theme, dict.t("regex.tb.pickType"), Fs::Sm, tk::MUTED));
        }
        let inset = Padding::from([0.0, theme.px(28.0)]);
        column![
            container(column![head, search, legend].spacing(theme.px(12.0)))
                .padding(Padding { top: theme.px(22.0), bottom: theme.px(12.0), ..inset }),
            container(body_of(theme, list, inset)).height(Length::Fill),
        ]
        .into()
    }

    /// Uma linha da lista: o nome com a caixa de querer, o mínimo de quem foi pedido e, na ponta, o sinal de evitar.
    fn line<'a>(&self, scene: Scene<'_>, line: &'static StatLine) -> Element<'a, Root> {
        let Scene { theme, dict, .. } = scene;
        let key = line.key.as_str();
        let (want, avoid) = (self.sel.wants(key), self.sel.avoids(key));
        let (ink, sign) = if avoid { (tk::MUTED, tk::DANGER) } else { (tk::TEXT_2, tk::MUTED) };
        // Até quanto dá para pedir nos tipos escolhidos; zero, a linha não aceita mínimo aqui.
        let cap = self.sel.min_cap(line);
        let tail = if avoid {
            Some(dict.t("regex.tb.avoided"))
        } else {
            (cap > 0).then(|| dict.tp("regex.tb.upTo", &[("n", &cap.to_string())]))
        };
        let tail = tail.map(|words| {
            let tint = if avoid { tk::DANGER } else { tk::MUTED };
            say(theme, words, Fs::Sm, tint).wrapping(iced::widget::text::Wrapping::None).into()
        });
        let name = line.text(scene.names()).to_owned();
        let check = widgets::check_line(theme, None, name, tail, want, false, ink, Some(Root::Tablets(Message::Want(key))));
        let mut cells = Row::new().spacing(theme.px(6.0)).align_y(Alignment::Center).push(check);
        if want && cap > 0 {
            let min = self.sel.min_for(line);
            let shown = if min > 0 { min.to_string() } else { String::new() };
            let field = widgets::field(theme, &dict.t("regex.tb.min"), &shown, move |text| Root::Tablets(Message::Min(key, text)))
                .width(Length::Fixed(theme.px(64.0)))
                .align_x(iced::alignment::Horizontal::Center);
            cells = cells.push(field);
        }
        let side = iced::Size::new(theme.px(30.0), theme.px(30.0));
        let ban = widgets::ghost_btn(theme, Icon::Ban, theme.px(15.0), side, sign, Some(Root::Tablets(Message::Avoid(key))));
        let hint = dict.t(if avoid { "regex.tb.avoid.off" } else { "regex.tb.avoid.on" });
        cells.push(widgets::hint(theme, ban, hint, tooltip::Position::Left)).into()
    }

    // ───────────────── o resumo ─────────────────

    fn summary<'a>(&self, scene: Scene<'_>) -> Element<'a, Root> {
        let Scene { theme, dict, config, .. } = scene;
        let names = scene.names();
        let data = tablets();
        let result = rules::search(&self.sel, names);
        let ready = result.usable().is_some();

        let mut head = Row::new()
            .align_y(Alignment::Center)
            .push(container(heading(theme, dict.t("regex.summary"))).width(Length::Fill));
        if ready {
            head = head.push(widgets::link(theme, dict.t("regex.clear"), Root::Tablets(Message::Clear)));
        }
        let gap = || Space::new().height(theme.px(4.0));
        let none = |key: &str| say(theme, dict.t(key), Fs::Md, tk::MUTED);
        let name_of = |key: &str| data.line(key).map_or(key, |line| line.text(names)).to_owned();

        let mut list = Column::new().spacing(theme.px(10.0)).push(label(theme, &dict.t("regex.tb.type")));
        if self.sel.bases.is_empty() {
            list = list.push(none("regex.tb.anyType"));
        }
        for base in data.bases.iter().filter(|base| self.sel.has_base(&base.en)) {
            list = list.push(picked(theme, base.name(names).to_owned(), Root::Tablets(Message::Base(&base.en))));
        }

        let mut props: Vec<(String, Message)> = Vec::new();
        if self.sel.rarity != Rarity::Any {
            props.push((dict.t(site::rarity_key(self.sel.rarity)), Message::Rarity(Rarity::Any)));
        }
        if self.sel.min_uses > 1 {
            props.push((dict.tp("regex.tb.s.uses", &[("n", &self.sel.min_uses.to_string())]), Message::Uses(0)));
        }
        if !props.is_empty() {
            list = list.push(gap()).push(label(theme, &dict.t("regex.s.props")));
            for (name, remove) in props {
                list = list.push(picked(theme, name, Root::Tablets(remove)));
            }
        }

        let title = match self.sel.mode {
            Mode::All => "regex.s.modsAll",
            Mode::Any => "regex.s.modsAny",
            Mode::AtLeast2 => "regex.tb.s.atLeast2",
        };
        list = list.push(gap()).push(label(theme, &dict.t(title)));
        if self.sel.want.is_empty() {
            list = list.push(none("regex.s.noMods"));
        }
        for line in self.sel.want.iter().filter_map(|(key, _)| data.line(key)) {
            let name = with_min(dict, line.text(names), self.sel.min_for(line));
            list = list.push(picked(theme, name, Root::Tablets(Message::Want(&line.key))));
        }
        if !self.sel.avoid.is_empty() {
            list = list.push(gap()).push(label(theme, &dict.t("regex.tb.s.avoid")));
            for line in self.sel.avoid.iter().filter_map(|key| data.line(key)) {
                list = list.push(picked(theme, line.text(names).to_owned(), Root::Tablets(Message::Avoid(&line.key))));
            }
        }

        let mut rx = generated(theme, dict, &result.text);
        if !result.cut.is_empty() {
            let cut = result.cut.iter().map(|key| name_of(key)).collect::<Vec<_>>().join("; ");
            // Quantos ficaram de fora vem na frente: o aviso tem altura limite, e a lista pode continuar por baixo.
            let words = dict.tp("regex.tb.cut", &[("n", &result.cut.len().to_string()), ("list", &cut)]);
            rx = rx.push(site::long_flag(theme, Icon::Danger, tk::WARN, words));
        }
        let keep = Keep {
            name: &self.name,
            suggested: suggested(&self.sel, names, dict),
            done: self.done.map(|(done, _)| done),
            on_name: |text| Root::Tablets(Message::Name(text)),
            copy: Root::Tablets(Message::Copy),
            save: |fav| Root::Tablets(Message::Save { fav }),
        };

        // A mesma escolha no site. A liga e o tipo de anúncio são os da checagem de preço: a coluna é estreita, e a
        // frase que diz isso fica na dica do botão. Debaixo dele, só o que aconteceu com o pedido.
        let trade = rules::trade(&self.sel, config.price.listing);
        let (icon, words, open) = self.trade.face(dict, Instant::now(), !trade.is_empty());
        let open = widgets::wide_btn(theme, icon, words, open.then_some(Root::Tablets(Message::Trade)), false);
        let mut site = column![widgets::hint(theme, open, site::meta(config, dict), tooltip::Position::Top)]
            .spacing(theme.px(6.0));
        if !trade.skipped.is_empty() {
            let skipped = trade.skipped.iter().map(|key| name_of(key)).collect::<Vec<_>>().join("; ");
            site = site.push(site::long_flag(theme, Icon::Danger, tk::WARN, dict.tp("regex.tb.noFilter", &[("list", &skipped)])));
        }
        if self.trade != Trade::Idle {
            site = site.push(self.trade.line(theme, dict, String::new()));
        }

        column![
            head,
            container(body_of(theme, list, Padding { right: theme.px(8.0), ..Padding::ZERO })).height(Length::Fill),
            rx,
            keep.view(theme, dict, ready),
            site,
        ]
        .spacing(theme.px(12.0))
        .into()
    }
}

#[cfg(test)]
mod testes {
    use super::super::testes::{config, dict};
    use super::*;

    use gde_core::config::AppConfig;
    use gde_core::UiLang;

    use crate::motion::Pace;
    use crate::theme::Theme;

    const GRUPO: &str = "#% increased Pack Size in Map";
    const OURO: &str = "#% increased Gold found in Map";
    const ALTARES: &str = "Map contains # additional Shrines";

    fn faz(tela: &mut State, cfg: &mut AppConfig, message: Message) -> Action {
        tela.update(message, &mut Desk { config: cfg, dict: dict(), now: Instant::now() })
    }

    fn em_ingles() -> AppConfig {
        let mut cfg = config();
        cfg.ui.game_names = GameNames::En;
        cfg
    }

    #[test]
    fn marcar_muda_a_busca_que_sai() {
        let (mut tela, mut cfg) = (State::default(), em_ingles());
        assert_eq!(faz(&mut tela, &mut cfg, Message::Copy), Action::None, "sem nada escolhido não há o que copiar");
        faz(&mut tela, &mut cfg, Message::Base("Ritual Tablet"));
        faz(&mut tela, &mut cfg, Message::Want(GRUPO));
        faz(&mut tela, &mut cfg, Message::Min(GRUPO, "5x".into()));
        faz(&mut tela, &mut cfg, Message::Avoid(OURO));
        faz(&mut tela, &mut cfg, Message::Rarity(Rarity::Rare));
        faz(&mut tela, &mut cfg, Message::Uses(8));
        let Action::Copy(texto) = faz(&mut tela, &mut cfg, Message::Copy) else { panic!("copia") };
        assert_eq!(texto, rules::search(&tela.sel, GameNames::En).text);
        assert!(texto.contains("\"y: r\"") && texto.contains("uses rem") && texto.contains("\"!"), "{texto}");
        assert_eq!(tela.sel.min_of(GRUPO), 5);
        // O mesmo, com o jogo em português.
        cfg.ui.game_names = GameNames::Pt;
        let Action::Copy(em_pt) = faz(&mut tela, &mut cfg, Message::Copy) else { panic!("copia") };
        assert!(em_pt.contains("ridade: r") && em_pt.contains("restam") && em_pt != texto, "{em_pt}");

        faz(&mut tela, &mut cfg, Message::Mode(Mode::Any));
        faz(&mut tela, &mut cfg, Message::Clear);
        assert_eq!(faz(&mut tela, &mut cfg, Message::Copy), Action::None);
        assert_eq!(tela.sel.mode, Mode::Any, "limpar não mexe na preferência");
    }

    #[test]
    fn querer_e_evitar_nao_ficam_juntos_e_o_minimo_respeita_o_que_rola() {
        let (mut tela, mut cfg) = (State::default(), em_ingles());
        faz(&mut tela, &mut cfg, Message::Want(GRUPO));
        faz(&mut tela, &mut cfg, Message::Avoid(GRUPO));
        assert!(tela.sel.avoids(GRUPO) && !tela.sel.wants(GRUPO));
        faz(&mut tela, &mut cfg, Message::Want(GRUPO));
        assert!(tela.sel.wants(GRUPO) && !tela.sel.avoids(GRUPO));
        faz(&mut tela, &mut cfg, Message::Min(GRUPO, "9999".into()));
        let maximo = tela.sel.possible().into_iter().find(|(line, _)| line.key == GRUPO).unwrap().1;
        assert_eq!(tela.sel.min_of(GRUPO), maximo);
        faz(&mut tela, &mut cfg, Message::Min(GRUPO, String::new()));
        assert_eq!(tela.sel.min_of(GRUPO), 0, "campo vazio: qualquer valor");
        // As utilizações não passam do limite da tela.
        faz(&mut tela, &mut cfg, Message::Uses(999));
        assert_eq!(tela.sel.min_uses, MAX_USES);
    }

    /// Trocar o tipo tira o modificador que só o outro tinha: escondido, ele ainda mudaria a busca.
    #[test]
    fn trocar_o_tipo_tira_o_que_ele_nao_tem() {
        let (mut tela, mut cfg) = (State::default(), em_ingles());
        faz(&mut tela, &mut cfg, Message::Base("Ritual Tablet"));
        let so_do_ritual = tela
            .sel
            .possible()
            .into_iter()
            .map(|(line, _)| line)
            .find(|line| !tablets().everywhere(line))
            .expect("a Ritual Tablet tem modificadores só dela");
        faz(&mut tela, &mut cfg, Message::Want(&so_do_ritual.key));
        faz(&mut tela, &mut cfg, Message::Want(GRUPO));
        faz(&mut tela, &mut cfg, Message::Base("Ritual Tablet"));
        assert!(!tela.sel.wants(&so_do_ritual.key) && tela.sel.wants(GRUPO));
    }

    #[test]
    fn guardar_entra_em_meus_regex_com_o_nome_do_tipo() {
        let (mut tela, mut cfg) = (State::default(), em_ingles());
        let antes = cfg.regex.saved.len();
        assert_eq!(faz(&mut tela, &mut cfg, Message::Save { fav: false }), Action::None, "sem busca não guarda");
        faz(&mut tela, &mut cfg, Message::Base("Ritual Tablet"));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Save { fav: false }), Action::Save);
        faz(&mut tela, &mut cfg, Message::Name("  minha  ".into()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Save { fav: true }), Action::Save);
        assert_eq!(cfg.regex.saved.len(), antes + 2);
        let (nova, outra) = (&cfg.regex.saved[0], &cfg.regex.saved[1]);
        assert_eq!((nova.name.as_str(), nova.fav), ("minha", Some(true)));
        assert_eq!((outra.name.as_str(), outra.fav), ("Ritual Tablet", Some(false)));
        assert_eq!(nova.variants, [rules::search(&tela.sel, GameNames::En).text]);
        assert!(!nova.category.is_empty() && nova.category == outra.category);
        assert!(tela.sel.has_base("Ritual Tablet"), "a seleção fica");
        faz(&mut tela, &mut cfg, Message::Name("ç".repeat(300)));
        assert_eq!(tela.name.chars().count(), MAX_NAME);
    }

    #[test]
    fn o_site_recebe_a_mesma_escolha_um_pedido_por_vez() {
        let (mut tela, mut cfg) = (State::default(), em_ingles());
        assert_eq!(faz(&mut tela, &mut cfg, Message::Trade), Action::None, "sem escolha não há busca");
        faz(&mut tela, &mut cfg, Message::Base("Ritual Tablet"));
        faz(&mut tela, &mut cfg, Message::Want(ALTARES));
        let Action::Trade(busca) = faz(&mut tela, &mut cfg, Message::Trade) else { panic!("manda ao site") };
        assert_eq!(busca, rules::trade(&tela.sel, cfg.price.listing).query);
        assert_eq!(busca["query"]["type"], "Ritual Tablet");
        tela.trade().sent();
        assert_eq!(faz(&mut tela, &mut cfg, Message::Trade), Action::None, "o pedido ainda não voltou");
        let agora = Instant::now();
        tela.trade().done(Err(("sem conexão".into(), None)), agora);
        assert!(matches!(faz(&mut tela, &mut cfg, Message::Trade), Action::Trade(_)));
        tela.trade().done(Ok(()), agora);
        tela.tick(agora + std::time::Duration::from_secs(10));
        assert_eq!(*tela.trade(), Trade::Idle);
    }

    /// A vista se monta em todo estado, nos dois idiomas e nas duas larguras.
    #[test]
    fn a_vista_se_desenha_em_todo_estado() {
        let mut cheia = State::default();
        cheia.demo();
        cheia.sel.mode = Mode::AtLeast2;
        cheia.query = "ritual".into();
        cheia.trade().done(Err(("espere".into(), Some(30))), Instant::now());
        let vazia = State::default();
        let sem_nada = State { query: "zzzz".into(), ..State::default() };
        for lang in UiLang::ALL {
            for names in [GameNames::En, GameNames::Pt] {
                let mut cfg = config();
                cfg.ui.game_names = names;
                for largura in [900.0, 1320.0] {
                    for tela in [&cheia, &vazia, &sem_nada] {
                        let scene = Scene {
                            theme: Theme::for_width(largura),
                            dict: Dictionary::new(lang).with_game(names),
                            pace: Pace::POSED,
                            config: &cfg,
                        };
                        let _ = tela.view(scene);
                    }
                }
            }
        }
    }
}
