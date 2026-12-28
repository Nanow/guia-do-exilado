//! Criar Regex: tudo à vista em três colunas — o que buscar, os modificadores e o resumo com a busca pronta.
//!
//! O que buscar são os equipamentos do vendedor (este arquivo) ou as tábuas ([`super::tablets`]); as duas vistas
//! dividem o pé do resumo (a busca gerada, o nome, a estrela, copiar e salvar).

use std::time::{Duration, Instant};

use iced::widget::{column, container, row, scrollable, Column, Row, Space};
use iced::{Alignment, Color, Element, Length, Padding};

use gde_core::regex_tools::{
    build_vendor_regex, finds, groups_in_order, ModMode, VendorGroup, VendorOption, VendorSelection,
    VENDOR_CLASSES, VENDOR_GROUPS,
};
use gde_core::regex_tools::saved as regex_saved;
use gde_core::Dictionary;

use super::{count, gutter, label, new_id, say, side_panel, tablets, upright, Action, Desk, Scene};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quanto o botão mostra que fez o que foi pedido.
pub(super) const DONE: Duration = Duration::from_millis(1800);

/// As velocidades de movimento que o jogo dá às botas, com 0 para qualquer uma.
const MOVE: [i64; 7] = [0, 10, 15, 20, 25, 30, 35];

/// O nível mais alto que cabe nos campos.
const MAX_LEVEL: i64 = 99;

/// O nome mais comprido que se pode dar a uma busca.
pub(super) const MAX_NAME: usize = 80;

/// O que a busca procura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// Os equipamentos do vendedor.
    #[default]
    Gear,
    /// As tábuas do baú.
    Tablets,
}

#[derive(Debug, Clone)]
pub enum Message {
    Kind(Kind),
    Tablets(tablets::Message),
    Class(&'static str),
    /// Grupo e opção.
    Pick(&'static str, &'static str),
    /// Marca ou limpa o grupo inteiro.
    Group(&'static str),
    Mode(ModMode),
    Move(i64),
    MinLevel(String),
    MaxLevel(String),
    Query(String),
    Name(String),
    Clear,
    Copy,
    Save { fav: bool },
}

/// O botão que acabou de responder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Done {
    Copy,
    Save,
    Fav,
}

#[derive(Debug, Default)]
pub struct State {
    kind: Kind,
    tablets: tablets::State,
    sel: VendorSelection,
    query: String,
    name: String,
    done: Option<(Done, Instant)>,
}

/// Só os algarismos, até o limite.
fn number(text: &str) -> i64 {
    let digits: String = text.chars().filter(char::is_ascii_digit).take(4).collect();
    digits.parse().unwrap_or(0).min(MAX_LEVEL)
}

impl State {
    /// Uma seleção de exemplo, para a captura.
    pub fn demo(&mut self) {
        for id in ["boots", "gloves"] {
            self.sel.toggle_class(id);
        }
        for (group, id) in [("res", "fire"), ("res", "cold"), ("defmods", "life"), ("rarity", "rare")] {
            self.sel.toggle_option(group, id);
        }
        self.sel.move_speed = 20;
        self.sel.max_req_level = 33;
    }

    #[cfg(test)]
    pub fn selection(&self) -> &VendorSelection {
        &self.sel
    }

    /// Uma busca de tábuas de exemplo, para a captura.
    pub fn demo_tablets(&mut self) {
        self.kind = Kind::Tablets;
        self.tablets.demo();
    }

    /// A raiz mandou a busca de tábuas ao site de trade, e depois conta como foi.
    pub fn trade(&mut self) -> &mut crate::screens::site::Trade {
        self.tablets.trade()
    }

    /// Abre com os critérios de uma busca da biblioteca.
    pub fn load(&mut self, selection: VendorSelection) {
        self.kind = Kind::Gear;
        self.sel = VendorSelection { mod_mode: self.sel.mod_mode, ..selection };
        self.name.clear();
        self.query.clear();
    }

    pub fn tick(&mut self, now: Instant) {
        self.done.take_if(|(_, until)| now >= *until);
        self.tablets.tick(now);
    }

    pub fn copied(&mut self, now: Instant) {
        match self.kind {
            Kind::Gear => self.done = Some((Done::Copy, now + DONE)),
            Kind::Tablets => self.tablets.copied(now),
        }
    }

    #[cfg(test)]
    fn is_done(&self, which: Done) -> bool {
        self.done.is_some_and(|(done, _)| done == which)
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> Action {
        match message {
            Message::Kind(kind) => self.kind = kind,
            Message::Tablets(message) => return self.tablets.update(message, desk),
            Message::Class(id) => self.sel.toggle_class(id),
            Message::Pick(group, id) => self.sel.toggle_option(group, id),
            Message::Group(id) => {
                if let Some(group) = VENDOR_GROUPS.iter().find(|group| group.id == id) {
                    self.sel.toggle_group(group);
                }
            }
            Message::Mode(mode) => self.sel.mod_mode = mode,
            Message::Move(speed) => self.sel.pick_move(speed),
            Message::MinLevel(text) => self.sel.min_item_level = number(&text),
            Message::MaxLevel(text) => self.sel.max_req_level = number(&text),
            Message::Query(text) => self.query = text,
            Message::Name(text) => self.name = text.chars().take(MAX_NAME).collect(),
            Message::Clear => self.sel.clear(),
            Message::Copy => {
                let text = build_vendor_regex(&self.sel).text;
                if !text.is_empty() {
                    return Action::Copy(text);
                }
            }
            Message::Save { fav } => return self.save(fav, desk),
        }
        Action::None
    }

    /// Guarda a busca em Meus RegEx, com o nome digitado ou o sugerido. A seleção fica.
    fn save(&mut self, fav: bool, desk: &mut Desk<'_>) -> Action {
        let text = build_vendor_regex(&self.sel).text;
        let typed = self.name.trim();
        let name = if typed.is_empty() {
            self.sel.suggested_name(desk.config.ui.game_names, &desk.dict)
        } else {
            typed.to_owned()
        };
        if text.is_empty() || name.is_empty() {
            return Action::None;
        }
        desk.config.regex.add(new_id(), &name, &desk.dict.t("regex.vendor.category"), &text, fav);
        self.done = Some((if fav { Done::Fav } else { Done::Save }, desk.now + DONE));
        Action::Save
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        if self.kind == Kind::Tablets {
            return self.tablets.view(scene);
        }
        let theme = scene.theme;
        let (left, right) = sides(theme);
        row![
            container(self.equipment(scene)).width(Length::Fixed(theme.px(left))),
            upright(),
            container(self.modifiers(scene)).width(Length::Fill),
            upright(),
            side_panel(theme, right, self.summary(scene)),
        ]
        .height(Length::Fill)
        .into()
    }

    // ───────────────── equipamentos ─────────────────

    fn equipment<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let names = scene.names();
        let mut list = Column::new()
            .spacing(theme.px(18.0))
            .push(kinds(theme, dict, Kind::Gear))
            .push(heading(theme, dict.t("regex.sec.equip")));
        for group in VENDOR_CLASSES {
            let options = group.options.iter().fold(Row::new().spacing(theme.px(8.0)), |options, option| {
                let on = self.sel.has_class(option.id);
                let name = option.name(names).to_owned();
                options.push(widgets::pick(theme, name, on, false, Message::Class(option.id)))
            });
            list = list.push(
                column![
                    say(theme, group.name(names), Fs::Sm, tk::MUTED),
                    options.wrap().vertical_spacing(theme.px(8.0)),
                ]
                .spacing(theme.px(8.0)),
            );
        }
        list = list.push(say(theme, dict.t("regex.englishOnly"), Fs::Sm, tk::MUTED));
        column_of(theme, list, Padding { left: gutter(theme), right: theme.px(18.0), ..Padding::ZERO })
    }

    // ───────────────── modificadores ─────────────────

    fn modifiers<'a>(&'a self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        // A regra em uma frase, com a lista no meio: "Todos" sozinho, ao lado do título, podia ser lido como "mostrar
        // todos os modificadores". As propriedades (raridade, defesa, soquetes) são sempre exigidas.
        let modes = vec![(dict.t("regex.vendor.any"), ModMode::Any), (dict.t("regex.vendor.all"), ModMode::All)];
        let rule = row![
            say(theme, dict.t("regex.mode.before"), Fs::Md, tk::TEXT_2),
            widgets::select_value(theme, modes, self.sel.mod_mode, Message::Mode),
            say(theme, dict.t("regex.mode.after"), Fs::Md, tk::TEXT_2),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(theme.px(6.0));
        let head = column![heading(theme, dict.t("regex.sec.mods")), rule].spacing(theme.px(8.0));
        let search = widgets::search_field(theme, &dict.t("regex.search.mods"), &self.query, Message::Query);

        let mut list = Column::new().spacing(theme.px(20.0));
        let mut found = false;
        for group in groups_in_order() {
            let options = group.matching(&self.query);
            if options.is_empty() {
                continue;
            }
            found = true;
            list = list.push(self.group(scene, group, &options));
        }
        // Os níveis não são opção de grupo, mas quem pesquisa "nível" também os procura.
        let levels = ["regex.vendor.minIlvl", "regex.vendor.maxReq"];
        if levels.iter().any(|key| finds(&dict.t(key), &self.query)) {
            list = list.push(self.levels(theme, dict));
        } else if !found {
            list = list.push(say(theme, dict.t("regex.noMatch"), Fs::Md, tk::MUTED));
        }
        let inset = Padding::from([0.0, theme.px(28.0)]);
        column![
            container(column![head, search].spacing(theme.px(14.0)))
                .padding(Padding { top: theme.px(22.0), bottom: theme.px(12.0), ..inset }),
            container(body_of(theme, list, inset)).height(Length::Fill),
        ]
        .into()
    }

    /// Um grupo de opções, em duas colunas.
    fn group<'a>(
        &self,
        scene: Scene<'_>,
        group: &'static VendorGroup,
        options: &[&'static VendorOption],
    ) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let names = scene.names();
        let all = dict.t(if self.sel.has_all(group) { "regex.none" } else { "regex.all" });
        let head = row![
            container(say(theme, group.name(names), Fs::Sm, tk::COPPER_2)).width(Length::Fill),
            widgets::link(theme, all, Message::Group(group.id)),
        ]
        .align_y(Alignment::Center);
        let cell = |option: &&'static VendorOption| {
            let ink = match (group.id, option.id) {
                ("rarity", "magic") => tk::BLUE,
                ("rarity", "rare") => tk::EDGE,
                _ => tk::TEXT_2,
            };
            container(widgets::check(
                theme,
                option.name(names).to_owned(),
                self.sel.has(group.id, option.id),
                self.sel.suggests(option),
                ink,
                Message::Pick(group.id, option.id),
            ))
            .width(Length::FillPortion(1))
        };
        let grid = options.chunks(2).fold(Column::new(), |grid, pair| {
            let mut line = Row::new().spacing(theme.px(12.0)).push(cell(&pair[0]));
            line = match pair.get(1) {
                Some(option) => line.push(cell(option)),
                None => line.push(Space::new().width(Length::FillPortion(1))),
            };
            grid.push(line)
        });
        let mut block = column![head, widgets::hairline(tk::LINE), grid].spacing(theme.px(6.0));
        if (group.id, options.iter().any(|option| option.id == "move")) == ("speed", true) {
            block = block.push(self.moving(scene));
        }
        block.into()
    }

    /// O mínimo de velocidade de movimento. Escolher um já marca o modificador; escolher de novo o tira.
    fn moving<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let speeds = MOVE.iter().fold(Row::new().spacing(theme.px(8.0)), |speeds, speed| {
            let name = if *speed == 0 { dict.t("regex.any") } else { format!("{speed}%+") };
            let on = self.sel.moves() && self.sel.move_speed == *speed;
            speeds.push(widgets::pick(theme, name, on, false, Message::Move(*speed)))
        });
        column![say(theme, dict.t("regex.move.min"), Fs::Sm, tk::MUTED), speeds.wrap().vertical_spacing(theme.px(8.0))]
            .spacing(theme.px(8.0))
            .into()
    }

    fn levels<'a>(&self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let level = |key: &str, value: i64, message: fn(String) -> Message| {
            let shown = if value == 0 { String::new() } else { value.to_string() };
            row![
                say(theme, dict.t(key), Fs::Md, tk::TEXT_2).width(Length::Fill),
                widgets::field(theme, "—", &shown, message)
                    .width(Length::Fixed(theme.px(76.0)))
                    .align_x(iced::alignment::Horizontal::Center),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center)
            .width(Length::FillPortion(1))
        };
        row![
            level("regex.vendor.minIlvl", self.sel.min_item_level, Message::MinLevel),
            level("regex.vendor.maxReq", self.sel.max_req_level, Message::MaxLevel),
        ]
        .spacing(theme.px(28.0))
        .into()
    }

    // ───────────────── o resumo ─────────────────

    fn summary<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let names = scene.names();
        let result = build_vendor_regex(&self.sel);
        let ready = !result.text.is_empty();

        let mut head = Row::new()
            .align_y(Alignment::Center)
            .push(container(heading(theme, dict.t("regex.summary"))).width(Length::Fill));
        if ready {
            head = head.push(widgets::link(theme, dict.t("regex.clear"), Message::Clear));
        }

        let mut list = Column::new().spacing(theme.px(10.0)).push(label(theme, &dict.t("regex.s.equip")));
        let classes = self.sel.picked_classes();
        if classes.is_empty() {
            list = list.push(say(theme, dict.t("regex.anyEquip"), Fs::Md, tk::MUTED));
        }
        for option in classes {
            list = list.push(picked(theme, option.name(names).to_owned(), Message::Class(option.id)));
        }

        // Propriedade não é modificador: o "basta um" não vale para ela, então ela não pode estar na lista
        // que diz "pelo menos um".
        let n = |key: &str, value: i64| dict.tp(key, &[("n", &value.to_string())]);
        let mut props: Vec<(String, Message)> = Vec::new();
        let mut mods: Vec<(String, Message)> = Vec::new();
        if self.sel.move_speed > 0 {
            mods.push((n("regex.explain.move", self.sel.move_speed), Message::Move(self.sel.move_speed)));
        }
        for (group, option) in self.sel.picked_options() {
            let list = if group.is_property() { &mut props } else { &mut mods };
            list.push((option.name(names).to_owned(), Message::Pick(group.id, option.id)));
        }
        if self.sel.min_item_level > 0 {
            props.push((n("regex.explain.ilvl", self.sel.min_item_level), Message::MinLevel(String::new())));
        }
        if self.sel.max_req_level > 0 {
            props.push((n("regex.explain.req", self.sel.max_req_level), Message::MaxLevel(String::new())));
        }
        let gap = || Space::new().height(theme.px(4.0));
        if !props.is_empty() {
            list = list.push(gap()).push(label(theme, &dict.t("regex.s.props")));
            for (name, remove) in props {
                list = list.push(picked(theme, name, remove));
            }
        }
        let all = self.sel.mod_mode == ModMode::All;
        let title = dict.t(if all { "regex.s.modsAll" } else { "regex.s.modsAny" });
        list = list.push(gap()).push(label(theme, &title));
        if mods.is_empty() {
            list = list.push(say(theme, dict.t("regex.s.noMods"), Fs::Md, tk::MUTED));
        }
        for (name, remove) in mods {
            list = list.push(picked(theme, name, remove));
        }

        let mut rx = generated(theme, dict, &result.text);
        if result.over {
            rx = rx.push(say(theme, dict.t("regex.tooLong"), Fs::Sm, tk::EDGE));
        }
        let keep = Keep {
            name: &self.name,
            suggested: self.sel.suggested_name(names, &dict),
            done: self.done.map(|(done, _)| done),
            on_name: Message::Name,
            copy: Message::Copy,
            save: |fav| Message::Save { fav },
        };
        column![
            head,
            container(body_of(theme, list, Padding { right: theme.px(8.0), ..Padding::ZERO })).height(Length::Fill),
            rx,
            keep.view(theme, dict, ready),
        ]
        .spacing(theme.px(12.0))
        .into()
    }
}

/// A largura da coluna da esquerda e a do resumo. Com pouco lugar, quem aperta são as pontas: a coluna do meio é a
/// que tem mais o que ler.
pub(super) fn sides(theme: Theme) -> (f32, f32) {
    let t = ((theme.room() - 0.7) / 0.3).clamp(0.0, 1.0);
    (270.0 + 60.0 * t, 290.0 + 70.0 * t)
}

/// "Equipamentos" ou "Tábuas": o que a busca procura, no alto da primeira coluna.
pub(super) fn kinds<'a>(theme: Theme, dict: Dictionary, now: Kind) -> Element<'a, Message> {
    let all = [(Kind::Gear, "regex.kind.gear"), (Kind::Tablets, "regex.kind.tablets")];
    let options = all.iter().map(|(kind, key)| (dict.t(key), Message::Kind(*kind))).collect();
    widgets::filter_pills(theme, options, all.iter().position(|(kind, _)| *kind == now))
}

/// A busca gerada, com a conta dos caracteres. O quadro tem altura limite: uma busca enorme rola dentro dele, e os
/// botões ficam sempre à vista.
pub(super) fn generated<'a>(theme: Theme, dict: Dictionary, text: &str) -> Column<'a, Message> {
    let code = widgets::code_box(theme, (!text.is_empty()).then_some(text), dict.t("regex.rxPlaceholder"));
    column![
        row![
            container(label(theme, &dict.t("regex.genRegex"))).width(Length::Fill),
            count(theme, regex_saved::search_len(text)),
        ]
        .align_y(Alignment::Center),
        container(scrollable(code).direction(widgets::slim_bar()).style(widgets::slim_rail)).max_height(theme.px(112.0)),
    ]
    .spacing(theme.px(6.0))
}

/// O pé do resumo: o nome, a estrela, copiar e salvar.
pub(super) struct Keep<'s> {
    pub name: &'s str,
    /// O nome que vale se o jogador não escrever outro: aparece no campo vazio.
    pub suggested: String,
    /// O botão que acabou de responder.
    pub done: Option<Done>,
    pub on_name: fn(String) -> Message,
    pub copy: Message,
    pub save: fn(bool) -> Message,
}

impl Keep<'_> {
    pub(super) fn view<'a>(self, theme: Theme, dict: Dictionary, ready: bool) -> Element<'a, Message> {
        let face = |which: Done, icon: Icon, key: &str, done: &str| {
            if self.done == Some(which) { (Icon::Check, dict.t(done)) } else { (icon, dict.t(key)) }
        };
        let (icon, name) = face(Done::Copy, Icon::Copy, "regex.copy", "regex.copiedBtn");
        let copy = widgets::wide_btn(theme, icon, name, ready.then_some(self.copy), true);
        let (icon, name) = face(Done::Save, Icon::Bookmark, "regex.saved.save", "regex.savedBtn");
        let save = widgets::wide_btn(theme, icon, name, ready.then_some((self.save)(false)), false);

        let placeholder = if self.suggested.is_empty() { dict.t("regex.saved.name") } else { self.suggested };
        let field = widgets::field(theme, &placeholder, self.name, self.on_name).on_submit((self.save)(false));
        let (icon, tint) =
            if self.done == Some(Done::Fav) { (Icon::StarFull, tk::EDGE) } else { (Icon::Star, tk::TEXT_2) };
        let fav = widgets::tool(theme, icon, tint, dict.t("regex.saveFav"), ready.then_some((self.save)(true)));
        let half = |content| container(content).width(Length::FillPortion(1));
        column![
            row![container(field).width(Length::Fill), fav].spacing(theme.px(8.0)).align_y(Alignment::Center),
            row![half(copy), half(save)].spacing(theme.px(10.0)),
        ]
        .spacing(theme.px(10.0))
        .into()
    }
}

/// Título de coluna.
pub(super) fn heading<'a>(theme: Theme, title: String) -> Element<'a, Message> {
    iced::widget::text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE).into()
}

/// Uma coluna que rola, com folga em cima e embaixo.
pub(super) fn column_of<'a>(theme: Theme, content: Column<'a, Message>, inset: Padding) -> Element<'a, Message> {
    let padded = container(content)
        .width(Length::Fill)
        .padding(Padding { top: theme.px(22.0), bottom: theme.px(24.0), ..inset });
    scrolled(padded)
}

/// O mesmo, para quando já há um cabeçalho fixo em cima.
pub(super) fn body_of<'a>(theme: Theme, content: Column<'a, Message>, inset: Padding) -> Element<'a, Message> {
    scrolled(container(content).width(Length::Fill).padding(Padding { bottom: theme.px(24.0), ..inset }))
}

fn scrolled<'a>(content: container::Container<'a, Message>) -> Element<'a, Message> {
    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(widgets::slim_bar())
        .style(widgets::slim_rail)
        .into()
}

/// Uma escolha no resumo, com o X que a tira.
pub(super) fn picked<'a>(theme: Theme, name: String, remove: Message) -> Element<'a, Message> {
    let side = iced::Size::new(theme.px(28.0), theme.px(28.0));
    row![
        widgets::glyph(theme, Icon::Check, theme.px(14.0), tk::COPPER),
        say(theme, name, Fs::Md, tk::TEXT).width(Length::Fill),
        widgets::ghost_btn(theme, Icon::Hide, theme.px(12.0), side, Color { a: 0.8, ..tk::MUTED }, Some(remove)),
    ]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center)
    .into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::{config, dict};
    use super::*;

    use gde_core::config::AppConfig;

    fn faz(tela: &mut State, cfg: &mut AppConfig, message: Message) -> Action {
        tela.update(message, &mut Desk { config: cfg, dict: dict(), now: Instant::now() })
    }

    #[test]
    fn marcar_muda_a_busca_que_sai() {
        let (mut tela, mut cfg) = (State::default(), config());
        faz(&mut tela, &mut cfg, Message::Class("boots"));
        faz(&mut tela, &mut cfg, Message::Pick("res", "fire"));
        faz(&mut tela, &mut cfg, Message::Move(20));
        let acao = faz(&mut tela, &mut cfg, Message::Copy);
        assert_eq!(acao, Action::Copy("\"s: boo\" \"re res|(2\\d|[3-9]\\d)% i.*mov\"".into()));
        faz(&mut tela, &mut cfg, Message::Mode(ModMode::All));
        let Action::Copy(texto) = faz(&mut tela, &mut cfg, Message::Copy) else { panic!("copia") };
        assert!(texto.starts_with("\"s: boo\" \"re res\" "), "{texto}");
        faz(&mut tela, &mut cfg, Message::Clear);
        assert_eq!(faz(&mut tela, &mut cfg, Message::Copy), Action::None, "sem nada escolhido não há o que copiar");
        assert_eq!(tela.sel.mod_mode, ModMode::All, "limpar não mexe na preferência");
    }

    #[test]
    fn o_grupo_inteiro_marca_com_um_clique() {
        let (mut tela, mut cfg) = (State::default(), config());
        faz(&mut tela, &mut cfg, Message::Group("attr"));
        let atributos = VENDOR_GROUPS.iter().find(|group| group.id == "attr").unwrap().options.len();
        assert_eq!(tela.sel.options.len(), atributos);
        faz(&mut tela, &mut cfg, Message::Group("nao-existe"));
        faz(&mut tela, &mut cfg, Message::Group("attr"));
        assert!(tela.sel.options.is_empty());
    }

    /// Marcar "velocidade de movimento" na lista, pedir um mínimo, e tirar tudo pelo X do resumo.
    #[test]
    fn a_velocidade_de_movimento_marca_pela_lista_e_pelo_minimo() {
        let (mut tela, mut cfg) = (State::default(), config());
        faz(&mut tela, &mut cfg, Message::Class("boots"));
        faz(&mut tela, &mut cfg, Message::Pick("speed", "move"));
        let copia = faz(&mut tela, &mut cfg, Message::Copy);
        assert_eq!(copia, Action::Copy("\"s: boo\" \"sed mov\"".into()));
        for speed in MOVE.into_iter().filter(|speed| *speed > 0) {
            faz(&mut tela, &mut cfg, Message::Move(speed));
            assert!(tela.sel.moves() && tela.sel.move_speed == speed);
        }
        // O X do resumo manda o mínimo que está valendo.
        let valendo = tela.sel.move_speed;
        faz(&mut tela, &mut cfg, Message::Move(valendo));
        assert!(!tela.sel.moves());
        let copia = faz(&mut tela, &mut cfg, Message::Copy);
        assert_eq!(copia, Action::Copy("\"s: boo\"".into()));
    }

    /// O campo de nível só aceita número, e não passa do limite do jogo.
    #[test]
    fn o_nivel_so_aceita_numero() {
        for (texto, vale) in
            [("", 0), ("33", 33), ("33a", 33), ("-5", 5), ("100", 99), ("99999999999", 99), ("abc", 0), ("٣", 0)]
        {
            assert_eq!(number(texto), vale, "{texto}");
        }
        let (mut tela, mut cfg) = (State::default(), config());
        faz(&mut tela, &mut cfg, Message::MinLevel("60".into()));
        faz(&mut tela, &mut cfg, Message::MaxLevel("x".into()));
        assert_eq!((tela.sel.min_item_level, tela.sel.max_req_level), (60, 0));
    }

    /// Guardar usa o nome digitado ou o sugerido, entra no começo da lista e não limpa a seleção.
    #[test]
    fn guardar_entra_em_meus_regex() {
        let (mut tela, mut cfg) = (State::default(), config());
        let antes = cfg.regex.saved.len();
        assert_eq!(faz(&mut tela, &mut cfg, Message::Save { fav: false }), Action::None, "sem busca não guarda");
        faz(&mut tela, &mut cfg, Message::Class("boots"));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Save { fav: false }), Action::Save);
        faz(&mut tela, &mut cfg, Message::Name("  minha  ".into()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Save { fav: true }), Action::Save);
        assert_eq!(cfg.regex.saved.len(), antes + 2);
        let (nova, outra) = (&cfg.regex.saved[0], &cfg.regex.saved[1]);
        assert_eq!((nova.name.as_str(), nova.fav), ("minha", Some(true)));
        assert_eq!(nova.variants, ["\"s: boo\""]);
        assert_eq!(nova.category, "Vendedor");
        assert!(["Botas", "Boots"].contains(&outra.name.as_str()), "o sugerido: {}", outra.name);
        assert_eq!(outra.fav, Some(false));
        assert_ne!(nova.id, outra.id);
        assert!(tela.sel.has_class("boots"));
    }

    #[test]
    fn o_nome_e_cortado_no_limite() {
        let (mut tela, mut cfg) = (State::default(), config());
        faz(&mut tela, &mut cfg, Message::Name("ç".repeat(300)));
        assert_eq!(tela.name.chars().count(), MAX_NAME);
    }

    #[test]
    fn o_botao_responde_por_um_instante() {
        let mut tela = State::default();
        let agora = Instant::now();
        tela.copied(agora);
        assert!(tela.is_done(Done::Copy) && !tela.is_done(Done::Save));
        tela.tick(agora + DONE - Duration::from_millis(1));
        assert!(tela.is_done(Done::Copy));
        tela.tick(agora + DONE);
        assert!(!tela.is_done(Done::Copy));
    }

    #[test]
    fn personalizar_limpa_o_nome_e_a_pesquisa() {
        let (mut tela, mut cfg) = (State::default(), config());
        faz(&mut tela, &mut cfg, Message::Name("velho".into()));
        faz(&mut tela, &mut cfg, Message::Query("fogo".into()));
        faz(&mut tela, &mut cfg, Message::Mode(ModMode::All));
        tela.load(gde_core::regex_tools::library::library_entry("lib-ms").unwrap().selection());
        assert!(tela.name.is_empty() && tela.query.is_empty());
        assert_eq!((tela.sel.move_speed, tela.sel.mod_mode), (10, ModMode::All));
    }
}
