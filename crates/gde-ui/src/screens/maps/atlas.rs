//! Histórico: os mapas do atlas, o chefe de cada um e as passadas do jogador — porte de `atlas.component.ts`.
//!
//! Sem leitura de tela: o tempo e as mortes saem do `Client.txt`. As imagens de layout do app em Electron são opcionais
//! e não existem na pasta dele; aqui não há onde pô-las.

use iced::widget::{button, column, container, row, scrollable, text, Column, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::data::AtlasMap;
use gde_core::maps::boss_label;
use gde_core::timer::format_seconds;
use gde_platform::local_time;

use super::{say, Action, Scene, LEFT};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, Icon, Touch};

/// Os níveis de área do filtro. Zero = todos.
const LEVELS: [i64; 5] = [0, 65, 70, 75, 80];
/// Quantas passadas recentes a tela lista.
const RECENT: usize = 8;

#[derive(Debug, Clone)]
pub enum Message {
    Query(String),
    Follow(bool),
    Pick(String),
    Level(i64),
    AskClear,
    CancelClear,
    Clear,
}

#[derive(Debug)]
pub struct State {
    query: String,
    /// Mostra sozinho o mapa em que o jogador está.
    follow: bool,
    picked: Option<String>,
    level: i64,
    clearing: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { query: String::new(), follow: true, picked: None, level: 0, clearing: false }
    }
}

impl State {
    /// Desarma a pergunta de apagar o histórico.
    pub(super) fn disarm(&mut self) {
        self.clearing = false;
    }

    pub(super) fn update(&mut self, message: Message) -> Action {
        let asked = std::mem::take(&mut self.clearing);
        match message {
            Message::Query(query) => self.query = query,
            Message::Follow(on) => self.follow = on,
            Message::Pick(id) => {
                self.picked = Some(id);
                // Escolheu um à mão: seguir o mapa de agora tiraria a escolha da tela.
                self.follow = false;
            }
            Message::Level(level) => self.level = level,
            Message::AskClear => self.clearing = true,
            Message::CancelClear => {}
            Message::Clear if asked => return Action::ClearRuns,
            Message::Clear => {}
        }
        Action::None
    }

    /// O mapa à vista: o de agora, se é para seguir; senão o escolhido; senão o primeiro da lista.
    fn shown<'s>(&self, scene: Scene<'s>) -> Option<&'s AtlasMap> {
        let maps = &scene.view.data.atlas_maps;
        let find = |id: &str| maps.iter().find(|map| map.id == id);
        let now = scene.log.tracker().current.as_ref().and_then(|map| find(&map.id));
        match (self.follow, now) {
            (true, Some(now)) => Some(now),
            _ => self.picked.as_deref().and_then(find).or(now).or_else(|| maps.first()),
        }
    }

    pub(super) fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let line = container(Space::new().width(1).height(Length::Fill)).style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::LINE, 0.7))),
            ..Default::default()
        });
        row![self.list(scene), line, self.detail(scene)].height(Length::Fill).into()
    }

    fn list<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, log, view, .. } = scene;
        let shown = self.shown(scene).map(|map| map.id.as_str());
        let here = log.tracker().current.as_ref().map(|map| map.id.as_str());
        let query = gde_core::maps::profiles::fold(self.query.trim());
        let found = view.data.atlas_maps.iter().filter(|map| {
            query.is_empty()
                || gde_core::maps::profiles::fold(&map.name).contains(&query)
                || map.boss.to_lowercase().contains(&query)
        });
        let mut rows = Column::new();
        let mut empty = true;
        for map in found {
            empty = false;
            let on = shown == Some(map.id.as_str());
            let mut words = column![say(theme, map.name.clone(), Fs::Md, if on { tk::TITLE } else { tk::TEXT_2 })];
            let boss = boss_label(&map.boss);
            if here == Some(map.id.as_str()) {
                words = words.push(say(theme, dict.t("atlas.here"), Fs::Xs, tk::OK));
            } else if !boss.is_empty() {
                words = words.push(say(theme, boss, Fs::Xs, tk::MUTED));
            }
            rows = rows.push(
                button(words)
                    .width(Length::Fill)
                    .padding(Padding::from([theme.px(7.0), theme.px(12.0)]))
                    .on_press(Message::Pick(map.id.clone()))
                    .style(move |_, status| button::Style {
                        background: if on {
                            Some(tk::here())
                        } else {
                            Some(Background::Color(widgets::veil(Touch::of(status), 0.03)))
                        },
                        border: Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
                        ..Default::default()
                    }),
            );
        }
        if empty {
            rows = rows.push(say(theme, dict.t("atlas.none"), Fs::Md, tk::MUTED));
        }
        let list = scrollable(container(rows).padding(Padding { right: theme.px(12.0), ..Padding::ZERO }))
            .height(Length::Fill)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail);
        let follow = widgets::check(
            theme,
            dict.t("atlas.follow"),
            self.follow,
            false,
            tk::TEXT_2,
            Message::Follow(!self.follow),
        );
        let search = widgets::search_field(theme, &dict.t("atlas.search"), &self.query, Message::Query);
        container(column![search, follow, list].spacing(theme.px(10.0)))
            .width(Length::Fixed(theme.px(400.0)))
            .padding(Padding {
                top: theme.px(22.0),
                right: theme.px(16.0),
                bottom: theme.px(14.0),
                left: theme.px(LEFT),
            })
            .into()
    }

    fn detail<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, log, .. } = scene;
        let Some(map) = self.shown(scene) else { return Space::new().width(Length::Fill).into() };
        let boss = match boss_label(&map.boss) {
            boss if boss.is_empty() => dict.t("atlas.noBoss"),
            boss => boss,
        };
        let head = column![
            widgets::eyebrow(theme, &dict.t("atlas.map")),
            text(map.name.clone()).font(tk::title_font()).size(theme.fs(Fs::X2l)).line_height(1.2).color(tk::TITLE),
            row![
                widgets::glyph(theme, Icon::Skull, theme.px(17.0), tk::COPPER_2),
                say(theme, boss, Fs::Md, tk::TEXT_2),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center),
        ]
        .spacing(theme.px(6.0));

        let levels = LEVELS.into_iter().fold(
            iced::widget::Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center),
            |levels, level| {
                let label = if level == 0 { dict.t("atlas.all") } else { format!("{level}+") };
                levels.push(widgets::pick(theme, label, self.level == level, false, Message::Level(level)))
            },
        );
        let yours = column![
            widgets::group_head(theme, &dict.t("atlas.yours")),
            row![say(theme, dict.t("atlas.minLevel"), Fs::Sm, tk::MUTED), levels]
                .spacing(theme.px(16.0))
                .align_y(Alignment::Center),
        ]
        .spacing(theme.px(12.0));

        let mut body = Column::new()
            .spacing(theme.px(24.0))
            .push(head)
            .push(yours)
            .push(self.stats(scene, map));
        body = body.push(say(theme, dict.t("atlas.note"), Fs::Sm, tk::MUTED));
        if !log.tracker().runs.is_empty() {
            body = body.push(self.clear(scene));
        }
        let inner = container(body.max_width(theme.px(820.0))).width(Length::Fill).padding(theme.px(34.0));
        scrollable(inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .into()
    }

    fn stats<'a>(&self, scene: Scene<'a>, map: &AtlasMap) -> Element<'a, Message> {
        let Scene { theme, dict, log, config, .. } = scene;
        let stats = log.tracker().stats_of(&map.id, self.level);
        if stats.runs == 0 {
            return say(theme, dict.t("atlas.noRuns"), Fs::Md, tk::MUTED).into();
        }
        let clock = |secs: i64| format_seconds(secs as f64);
        let rate = (stats.death_runs as f64 / stats.runs as f64 * 100.0).round();
        let card = |value: String, label: &str, color: Color| {
            widgets::panel(
                column![
                    text(value).font(tk::title_font()).size(theme.fs(Fs::X2l)).line_height(1.15).color(color),
                    say(theme, dict.t(label), Fs::Sm, tk::MUTED),
                ]
                .spacing(theme.px(2.0)),
            )
            .width(Length::FillPortion(1))
        };
        let cards = row![
            card(stats.runs.to_string(), "atlas.runs", tk::TITLE),
            card(clock(stats.avg_secs), "atlas.avg", tk::TITLE),
            card(clock(stats.best_secs), "atlas.best", tk::COPPER_2),
            card(format!("{rate}%"), "atlas.deathRate", if rate > 0.0 { tk::DANGER } else { tk::OK }),
        ]
        .spacing(theme.px(14.0));

        // As mais recentes deste mapa, sejam de que nível forem: o filtro é das contas.
        let recent = log.tracker().runs.iter().rev().filter(|run| run.map_id == map.id && run.secs > 0).take(RECENT);
        let rows = recent.fold(Column::new(), |rows, run| {
            let date = local_time::local(run.at).short(config.ui.lang);
            let mut line = row![
                say(theme, date, Fs::Md, tk::MUTED).width(Length::Fixed(theme.px(70.0))),
                say(theme, format!("{} {}", dict.t("atlas.areaLevel"), run.level), Fs::Md, tk::TEXT_2)
                    .width(Length::Fixed(theme.px(120.0))),
                say(theme, clock(run.secs), Fs::Md, tk::TEXT).width(Length::Fill),
            ]
            .spacing(theme.px(16.0))
            .padding(Padding::from([theme.px(8.0), 0.0]))
            .align_y(Alignment::Center);
            if run.deaths > 0 {
                line = line
                    .push(widgets::glyph(theme, Icon::Skull, theme.px(15.0), tk::DANGER))
                    .push(say(theme, run.deaths.to_string(), Fs::Md, tk::DANGER));
            }
            rows.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9))).push(line)
        });
        column![cards, rows].spacing(theme.px(20.0)).into()
    }

    /// Apagar o histórico de todos os mapas: só com a segunda confirmação.
    fn clear<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        if !self.clearing {
            return widgets::link(theme, dict.t("atlas.clear"), Message::AskClear);
        }
        row![
            say(theme, dict.t("atlas.clearConfirm"), Fs::Md, tk::TEXT).width(Length::Fill),
            widgets::small_btn(theme, dict.t("tools.cancel"), Message::CancelClear, false),
            widgets::small_btn(theme, dict.t("map.profile.delete"), Message::Clear, true),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center)
        .into()
    }
}

#[cfg(test)]
mod testes {
    use super::super::testes::Mesa;
    use super::super::{Message as Root, State as Tela, View};
    use super::*;

    use gde_core::UiLang;
    use gde_platform::Signal;

    fn manda(mesa: &mut Mesa, tela: &mut Tela, message: Message) -> Action {
        mesa.manda(tela, Root::Atlas(message))
    }

    fn visto(mesa: &Mesa, tela: &Tela) -> String {
        tela.atlas.shown(mesa.cena(UiLang::PtBr, 1200.0)).unwrap().id.clone()
    }

    /// Segue o mapa em que o jogador está, até ele escolher outro à mão.
    #[test]
    fn segue_o_mapa_de_agora_ate_o_jogador_escolher() {
        let mut mesa = Mesa::nova("segue");
        let mut tela = Tela::default();
        let mapas: Vec<String> =
            mesa.cena(UiLang::PtBr, 1200.0).view.data.atlas_maps.iter().map(|m| m.id.clone()).collect();
        assert_eq!(visto(&mesa, &tela), mapas[0], "sem mapa nenhum, o primeiro da lista");

        let sinal =
            Signal::Area { area_id: format!("Map{}", mapas[3]), area_level: 80, seed: Some("1".into()), initial: false };
        let todos = gde_core::GameData::load().unwrap().atlas_maps;
        mesa.log.signal(&sinal, &todos, 0);
        assert_eq!(visto(&mesa, &tela), mapas[3]);
        manda(&mut mesa, &mut tela, Message::Pick(mapas[5].clone()));
        assert_eq!(visto(&mesa, &tela), mapas[5]);
        manda(&mut mesa, &mut tela, Message::Follow(true));
        assert_eq!(visto(&mesa, &tela), mapas[3]);
    }

    /// Apagar o histórico só com o segundo clique, e qualquer outra coisa no meio desarma.
    #[test]
    fn apagar_o_historico_pede_um_segundo_clique() {
        let mut mesa = Mesa::nova("apagar-historico");
        let mut tela = Tela::default();
        assert_eq!(manda(&mut mesa, &mut tela, Message::Clear), Action::None);
        manda(&mut mesa, &mut tela, Message::AskClear);
        manda(&mut mesa, &mut tela, Message::Level(70));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Clear), Action::None);
        manda(&mut mesa, &mut tela, Message::AskClear);
        mesa.manda(&mut tela, Root::Show(View::Search));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Clear), Action::None, "mudar de vista desarma");
        manda(&mut mesa, &mut tela, Message::AskClear);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Clear), Action::ClearRuns);
    }
}
