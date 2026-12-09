//! RegEx: a busca que separa vários waystones de uma vez no baú. São dois critérios independentes.
//!
//! **A tela só copia.** Quem cola no jogo é o jogador.

use iced::widget::{button, column, container, row, Column, Row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use gde_core::maps::profiles::{self as map_profiles, Entry, Kind};
use gde_core::maps::{self, mod_label, MapSearch, SearchOptions};
use gde_core::regex_tools::SEARCH_LIMIT;

use super::criteria::names;
use super::{fold_btn, kind_icon, page, profile_select, say, two, Action, Desk, Message as Root, Scene};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

#[derive(Debug, Clone)]
pub enum Message {
    Avoid(bool),
    AvoidSkulls(i64),
    Find(bool),
    MinStars(i64),
    All(bool),
    /// Mostra e esconde o texto da busca.
    Details,
    /// Copia a busca que está à vista.
    Copy(String),
}

#[derive(Debug, Default)]
pub struct State {
    details: bool,
}

/// A busca das opções de agora.
fn built(scene: Scene<'_>) -> MapSearch {
    let data = scene.view.data;
    maps::search_by(&data.map_mods, data.map_tokens(), &scene.config.map_info, scene.log.search())
}

impl State {
    pub fn demo(&mut self) {
        self.details = true;
    }

    pub(super) fn update(&mut self, message: Message, desk: &Desk<'_>) -> Action {
        let now = desk.search;
        Action::Search(match message {
            Message::Avoid(avoid) => SearchOptions { avoid, ..now },
            Message::AvoidSkulls(avoid_skulls) => SearchOptions { avoid_skulls, ..now },
            Message::Find(find) => SearchOptions { find, ..now },
            Message::MinStars(min_stars) => SearchOptions { min_stars, ..now },
            Message::All(all) => SearchOptions { all, ..now },
            Message::Details => {
                self.details = !self.details;
                return Action::None;
            }
            Message::Copy(text) => return Action::Copy(text),
        })
    }

    pub(super) fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Root> {
        let Scene { theme, config, view, .. } = scene;
        let found = built(scene);
        let catalog = map_profiles::catalog(view, &config.map_info, false);
        let profiles = row![profile_select(scene, Kind::Risk), profile_select(scene, Kind::Farm)]
            .spacing(theme.px(34.0))
            .wrap()
            .vertical_spacing(theme.px(12.0));
        let body = Column::new()
            .spacing(theme.px(28.0))
            .push(profiles)
            .push(two(theme, avoid(scene, &catalog), find(scene, &catalog)))
            .push(self.result(scene, &found));
        page(theme, body, 1180.0)
    }

    fn result<'a>(&'a self, scene: Scene<'a>, found: &MapSearch) -> Element<'a, Root> {
        let Scene { theme, dict, log, view, .. } = scene;
        let options = log.search();
        let line = |text: String| {
            row![
                widgets::glyph(theme, Icon::Check, theme.px(15.0), tk::OK),
                say(theme, text, Fs::Md, tk::TEXT),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center)
        };
        let mut card = Column::new()
            .spacing(theme.px(10.0))
            .width(Length::Fill)
            .push(widgets::eyebrow(theme, &dict.t("mp.q.result")));
        if !options.avoid && !options.find {
            card = card.push(say(theme, dict.t("mp.q.r.none"), Fs::Md, tk::MUTED));
        }
        if options.avoid {
            let n = options.avoid_skulls.to_string();
            card = card.push(line(dict.tp("mp.q.r.avoid", &[("n", &n)])));
        }
        if options.find {
            let n = options.min_stars.to_string();
            let key = if options.all { "mp.q.r.all" } else { "mp.q.r.any" };
            card = card.push(line(dict.tp(key, &[("n", &n)])));
        }

        // O que não coube ou não tem trecho único: o jogador precisa saber que a busca não o cobre.
        let left: Vec<String> =
            found.no_token.iter().chain(&found.cut).map(|id| mod_label(view, id)).collect();
        if !left.is_empty() && !found.text.is_empty() {
            let list = left.join(", ");
            card = card.push(say(theme, dict.tp("map.regex.skipped", &[("list", &list)]), Fs::Sm, tk::WARN));
        }

        let details =
            fold_btn(theme, Icon::Code, dict.t("mp.q.details"), self.details, Root::Search(Message::Details));
        card = card.push(details);
        if self.details {
            let text = Some(found.text.as_str()).filter(|text| !text.is_empty());
            let len = found.text.chars().count();
            let over = if len > SEARCH_LIMIT { tk::DANGER } else { tk::MUTED };
            card = card
                .push(widgets::code_box(theme, text, dict.t("map.regex.nothing")))
                .push(say(theme, format!("{len}/{SEARCH_LIMIT}"), Fs::Sm, over))
                .push(say(theme, dict.t("map.regex.hint"), Fs::Sm, tk::MUTED));
        }
        card = card.push(say(theme, dict.t("mp.q.englishOnly"), Fs::Sm, tk::MUTED));
        // Sem busca não há o que copiar, e o botão apaga.
        let copy = (!found.text.is_empty()).then(|| Root::Search(Message::Copy(found.text.clone())));
        let button = container(widgets::wide_btn(theme, Icon::Copy, dict.t("mp.q.copy"), copy, true))
            .max_width(theme.px(340.0));
        widgets::panel(card.push(Space::new().height(theme.px(4.0))).push(button)).width(Length::Fill).into()
    }
}

/// A cabeça de um critério: a chave, o símbolo e o que ele faz.
fn head<'a>(scene: Scene<'_>, kind: Kind, on: bool, title: &str, about: &str, flip: Message) -> Element<'a, Root> {
    let Scene { theme, dict, pace, .. } = scene;
    let (icon, tint) = kind_icon(kind);
    let words = column![
        say(theme, dict.t(title), Fs::Lg, if on { tk::TITLE } else { tk::MUTED }),
        say(theme, dict.t(about), Fs::Sm, tk::MUTED),
    ];
    let face = row![
        widgets::glyph(theme, icon, theme.px(22.0), if on { tint } else { tk::LINE_2 }),
        words.width(Length::Fill),
        crate::ornaments::toggle(theme, pace, on),
    ]
    .spacing(theme.px(14.0))
    .align_y(Alignment::Center);
    // A cabeça inteira liga e desliga: é o que funciona sem mira fina.
    button(face)
        .width(Length::Fill)
        .padding(0)
        .on_press(Root::Search(flip))
        .style(|_, _| button::Style { background: None, text_color: tk::TEXT, ..Default::default() })
        .into()
}

/// De uma a três caveiras (ou estrelas), como três botões.
fn levels<'a>(theme: Theme, kind: Kind, value: i64, on_pick: impl Fn(i64) -> Message) -> Element<'a, Root> {
    let (icon, tint) = kind_icon(kind);
    (1..=3)
        .fold(Row::new().spacing(theme.px(10.0)), |row, level| {
            let on = value == level;
            let marks = (0..level).fold(Row::new().spacing(theme.px(4.0)), |marks, _| {
                marks.push(widgets::glyph(theme, icon, theme.px(18.0), if on { tint } else { tk::MUTED }))
            });
            row.push(
                button(container(marks).width(Length::Fill).align_x(iced::alignment::Horizontal::Center))
                    .width(Length::FillPortion(1))
                    .padding(Padding::from([theme.px(11.0), 0.0]))
                    .on_press(Root::Search(on_pick(level)))
                    .style(move |_, status| button::Style {
                        background: Some(if on {
                            tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
                        } else {
                            Background::Color(widgets::veil(Touch::of(status), 0.03))
                        }),
                        border: Border {
                            color: if on { tk::COPPER } else { tk::LINE_2 },
                            width: 1.0,
                            radius: tk::RADIUS_SM.into(),
                        },
                        ..Default::default()
                    }),
            )
        })
        .into()
}

fn card<'a>(body: Column<'a, Root>) -> Element<'a, Root> {
    widgets::panel(body.width(Length::Fill)).width(Length::Fill).into()
}

fn avoid<'a>(scene: Scene<'_>, catalog: &[Entry<'_>]) -> Element<'a, Root> {
    let Scene { theme, dict, log, .. } = scene;
    let options = log.search();
    let mut body = Column::new().spacing(theme.px(14.0)).push(head(
        scene,
        Kind::Risk,
        options.avoid,
        "mp.q.avoid",
        "mp.q.avoid.d",
        Message::Avoid(!options.avoid),
    ));
    if options.avoid {
        let caught: Vec<&Entry<'_>> = map_profiles::dangers(catalog)
            .into_iter()
            .filter(|entry| entry.skulls >= options.avoid_skulls)
            .collect();
        body = body
            .push(say(theme, dict.t("mp.q.from"), Fs::Sm, tk::MUTED))
            .push(levels(theme, Kind::Risk, options.avoid_skulls, Message::AvoidSkulls))
            .push(say(theme, names(&caught, dict, "mp.q.none.avoid"), Fs::Sm, tk::TEXT_2));
    }
    card(body)
}

fn find<'a>(scene: Scene<'_>, catalog: &[Entry<'_>]) -> Element<'a, Root> {
    let Scene { theme, dict, log, .. } = scene;
    let options = log.search();
    let mut body = Column::new().spacing(theme.px(14.0)).push(head(
        scene,
        Kind::Farm,
        options.find,
        "mp.q.find",
        "mp.q.find.d",
        Message::Find(!options.find),
    ));
    if options.find {
        let caught: Vec<&Entry<'_>> = map_profiles::wanted(catalog)
            .into_iter()
            .filter(|entry| entry.stars >= options.min_stars)
            .collect();
        let choice = |key: &str, all: bool| {
            let on = options.all == all;
            widgets::check(theme, dict.t(key), on, false, tk::TEXT_2, Root::Search(Message::All(all)))
        };
        body = body
            .push(say(theme, dict.t("mp.q.min"), Fs::Sm, tk::MUTED))
            .push(levels(theme, Kind::Farm, options.min_stars, Message::MinStars))
            .push(column![choice("mp.q.any", false), choice("mp.q.all", true)])
            .push(say(theme, names(&caught, dict, "mp.q.none.want"), Fs::Sm, tk::TEXT_2));
    }
    card(body)
}

#[cfg(test)]
mod testes {
    use super::super::testes::Mesa;
    use super::super::State as Tela;
    use super::*;

    use gde_core::UiLang;

    fn manda(mesa: &mut Mesa, tela: &mut Tela, message: Message) -> Action {
        mesa.manda(tela, Root::Search(message))
    }

    #[test]
    fn cada_opcao_mexe_so_na_sua_e_fica_guardada() {
        let mut mesa = Mesa::nova("opcoes");
        let mut tela = Tela::default();
        for message in [
            Message::Avoid(false),
            Message::AvoidSkulls(1),
            Message::Find(false),
            Message::MinStars(2),
            Message::All(true),
        ] {
            assert!(matches!(manda(&mut mesa, &mut tela, message), Action::Search(_)));
        }
        let esperado =
            SearchOptions { avoid: false, avoid_skulls: 1, find: false, min_stars: 2, all: true };
        assert_eq!(mesa.log.search(), esperado);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Details), Action::None);
    }

    /// O botão copia a busca que está na tela; sem busca não há botão.
    #[test]
    fn copia_o_texto_que_esta_a_vista() {
        let mut mesa = Mesa::nova("copia");
        let mut tela = Tela::default();
        let texto = built(mesa.cena(UiLang::PtBr, 1200.0)).text;
        assert!(!texto.is_empty(), "de fábrica já há o que buscar");
        let pedido = Message::Copy(texto.clone());
        assert_eq!(manda(&mut mesa, &mut tela, pedido), Action::Copy(texto));
        manda(&mut mesa, &mut tela, Message::Avoid(false));
        manda(&mut mesa, &mut tela, Message::Find(false));
        assert!(built(mesa.cena(UiLang::PtBr, 1200.0)).text.is_empty());
    }

    /// A busca é a mesma nos dois idiomas: ela só funciona com o jogo em inglês.
    #[test]
    fn o_texto_nao_muda_com_o_idioma() {
        let mesa = Mesa::nova("idioma");
        let [pt, en] = UiLang::ALL.map(|lang| built(mesa.cena(lang, 1200.0)).text);
        assert_eq!(pt, en);
        assert!(pt.chars().count() <= SEARCH_LIMIT);
    }
}
