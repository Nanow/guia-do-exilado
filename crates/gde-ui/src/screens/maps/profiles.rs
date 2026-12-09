//! Perfis: os de risco (o que evitar) e os de farm (o que procurar), lado a lado.

use iced::widget::{button, column, container, row, Column, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::maps::profiles::{self as map_profiles, Kind, MAX_NAME};
use gde_core::maps::FARM_PRESETS;
use gde_core::Dictionary;

use super::{kind_head, page, profile_label, say, two, Action, Desk, Named, Scene};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, Icon, Touch};

/// O modelo que copia o perfil atual. Não é de fábrica: por isso não está em [`FARM_PRESETS`].
const COPY: &str = "copy";

/// O formulário aberto de um lado.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Form {
    New { name: String, preset: String },
    Import(String),
}

#[derive(Debug, Clone)]
pub enum Message {
    Use(Kind, String),
    New(Kind),
    Import(Kind),
    Typed(String),
    Preset(String),
    Submit,
    Cancel,
    Export(Kind),
    Manage(Kind),
    Rename(Kind, String),
    RenameTyped(String),
    RenameDone,
    AskDelete(Kind, String),
    Delete(Kind, String),
}

#[derive(Debug, Default)]
pub struct State {
    form: Option<(Kind, Form)>,
    manage: Option<Kind>,
    /// O perfil que está sendo renomeado e o nome que está sendo digitado.
    renaming: Option<(Kind, String, String)>,
    /// O perfil que o jogador pediu para apagar, à espera da confirmação.
    deleting: Option<(Kind, String)>,
}

impl State {
    pub fn demo(&mut self) {
        self.manage = Some(Kind::Risk);
        self.form = Some((Kind::Farm, Form::New { name: String::new(), preset: "currency".into() }));
    }

    /// Desarma a pergunta de apagar.
    pub(super) fn disarm(&mut self) {
        self.deleting = None;
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> (Action, Option<String>) {
        if !matches!(message, Message::AskDelete(..) | Message::Delete(..)) {
            self.disarm();
        }
        let saved = |changed: bool| if changed { Action::Save } else { Action::None };
        let cfg = &mut desk.config.map_info;
        let action = match message {
            Message::Use(kind, name) => saved(map_profiles::switch(cfg, kind, &name)),
            Message::New(kind) => {
                self.form = Some((kind, Form::New { name: String::new(), preset: "currency".into() }));
                Action::None
            }
            Message::Import(kind) => {
                self.form = Some((kind, Form::Import(String::new())));
                Action::None
            }
            Message::Typed(typed) => {
                match &mut self.form {
                    Some((_, Form::New { name, .. })) => *name = typed.chars().take(MAX_NAME).collect(),
                    Some((_, Form::Import(text))) => *text = typed,
                    None => {}
                }
                Action::None
            }
            Message::Preset(chosen) => {
                if let Some((_, Form::New { preset, .. })) = &mut self.form {
                    *preset = chosen;
                }
                Action::None
            }
            Message::Cancel => {
                self.form = None;
                Action::None
            }
            Message::Submit => return self.submit(desk),
            Message::Export(kind) => Action::Copy(map_profiles::export(cfg, kind)),
            Message::Manage(kind) => {
                self.manage = if self.manage == Some(kind) { None } else { Some(kind) };
                self.renaming = None;
                Action::None
            }
            Message::Rename(kind, name) => {
                self.renaming = Some((kind, name.clone(), name));
                Action::None
            }
            Message::RenameTyped(typed) => {
                if let Some((_, _, to)) = &mut self.renaming {
                    *to = typed.chars().take(MAX_NAME).collect();
                }
                Action::None
            }
            Message::RenameDone => match self.renaming.take() {
                Some((kind, from, to)) => saved(map_profiles::rename(cfg, kind, &from, &to)),
                None => Action::None,
            },
            Message::AskDelete(kind, name) => {
                self.deleting = Some((kind, name));
                Action::None
            }
            // Só apaga o que foi perguntado.
            Message::Delete(kind, name) => {
                let asked = self.deleting.take() == Some((kind, name.clone()));
                saved(asked && map_profiles::delete(cfg, kind, &name))
            }
        };
        (action, None)
    }

    fn submit(&mut self, desk: &mut Desk<'_>) -> (Action, Option<String>) {
        let cfg = &mut desk.config.map_info;
        match &self.form {
            Some((kind, Form::New { name, preset })) => {
                // Nome vazio ou repetido: o formulário continua aberto, para o jogador arrumar.
                if !map_profiles::create(cfg, *kind, name, preset) {
                    return (Action::None, None);
                }
                self.form = None;
                (Action::Save, None)
            }
            Some((kind, Form::Import(text))) => match map_profiles::import(cfg, *kind, text) {
                Some(name) => {
                    self.form = None;
                    (Action::Save, Some(desk.dict.tp("map.profile.imported", &[("name", &name)])))
                }
                None => (Action::None, Some(desk.dict.t("map.profile.importBad"))),
            },
            None => (Action::None, None),
        }
    }

    pub(super) fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let [risk, farm] = Kind::ALL.map(|kind| self.side(scene, kind));
        page(scene.theme, column![two(scene.theme, risk, farm)], 1180.0)
    }

    fn side<'a>(&'a self, scene: Scene<'a>, kind: Kind) -> Element<'a, Message> {
        let Scene { theme, dict, config, .. } = scene;
        let (title, hint) = match kind {
            Kind::Risk => ("map.profile.builds", "map.profile.buildHint"),
            Kind::Farm => ("map.profile.farms", "map.profile.farmHint"),
        };
        let new = widgets::small_btn(theme, dict.t("map.profile.new"), Message::New(kind), false);
        let mut side = Column::new()
            .spacing(theme.px(14.0))
            .push(kind_head(theme, kind, dict.t(title), new))
            .push(say(theme, dict.t(hint), Fs::Md, tk::MUTED));
        if let Some((_, form)) = self.form.as_ref().filter(|(of, _)| *of == kind) {
            side = side.push(form_card(scene, kind, form));
        }
        let names = map_profiles::names(&config.map_info, kind);
        let alone = names.len() < 2;
        let rows = names.into_iter().fold(Column::new(), |rows, name| {
            rows.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9))).push(self.profile(scene, kind, name, alone))
        });
        let manage = self.manage == Some(kind);
        let foot = row![
            widgets::link(theme, dict.t("map.profile.import"), Message::Import(kind)),
            widgets::link(theme, dict.t("map.profile.export"), Message::Export(kind)),
            widgets::pick(theme, dict.t("map.profile.manage"), manage, false, Message::Manage(kind)),
        ]
        .spacing(theme.px(22.0))
        .align_y(Alignment::Center);
        side.push(rows).push(foot).into()
    }

    /// A linha de um perfil: clicar usa. No modo de gerenciar, renomear e apagar.
    fn profile<'a>(&'a self, scene: Scene<'a>, kind: Kind, name: String, alone: bool) -> Element<'a, Message> {
        let Scene { theme, dict, config, .. } = scene;
        let label = profile_label(dict, kind, &name);

        if self.deleting.as_ref().is_some_and(|(of, which)| *of == kind && *which == name) {
            let ask = dict.tp("map.profile.deleteConfirm", &[("name", &label)]);
            return row![
                say(theme, ask, Fs::Md, tk::TEXT).width(Length::Fill),
                widgets::small_btn(theme, dict.t("tools.cancel"), Message::Cancel, false),
                widgets::small_btn(theme, dict.t("map.profile.delete"), Message::Delete(kind, name), true),
            ]
            .spacing(theme.px(10.0))
            .padding(Padding::from([theme.px(8.0), theme.px(10.0)]))
            .align_y(Alignment::Center)
            .into();
        }
        if let Some((_, _, typed)) = self.renaming.as_ref().filter(|(of, from, _)| *of == kind && *from == name) {
            let field = widgets::field(theme, &dict.t("map.profile.namePh"), typed, Message::RenameTyped)
                .on_submit(Message::RenameDone);
            return row![
                container(field).width(Length::Fill),
                widgets::small_btn(theme, dict.t("common.ok"), Message::RenameDone, true),
            ]
            .spacing(theme.px(10.0))
            .padding(Padding::from([theme.px(6.0), 0.0]))
            .align_y(Alignment::Center)
            .into();
        }

        let on = map_profiles::active(&config.map_info, kind) == name;
        let mark: Element<'a, Message> = if on {
            widgets::glyph(theme, Icon::Check, theme.px(15.0), tk::COPPER_2)
        } else {
            Space::new().width(theme.px(15.0)).into()
        };
        let mut face = row![mark, say(theme, label, Fs::Md, if on { tk::TITLE } else { tk::TEXT_2 }).width(Length::Fill)]
            .spacing(theme.px(14.0))
            .align_y(Alignment::Center);
        if on {
            face = face.push(say(theme, dict.t("map.profile.active"), Fs::Sm, tk::COPPER_2));
        }
        let line = button(face)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(11.0), theme.px(10.0)]))
            .on_press(Message::Use(kind, name.clone()))
            .style(move |_, status| button::Style {
                background: if on {
                    Some(tk::here())
                } else {
                    Some(iced::Background::Color(widgets::veil(Touch::of(status), 0.03)))
                },
                border: iced::Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
                ..Default::default()
            });
        if self.manage != Some(kind) {
            return line.into();
        }
        let delete = (!alone).then(|| Message::AskDelete(kind, name.clone()));
        row![
            container(line).width(Length::Fill),
            widgets::tool(theme, Icon::Edit, tk::TEXT_2, dict.t("map.profile.rename"), Some(Message::Rename(kind, name))),
            widgets::tool(theme, Icon::Trash, tk::TEXT_2, dict.t("map.profile.delete"), delete),
        ]
        .spacing(theme.px(4.0))
        .align_y(Alignment::Center)
        .into()
    }
}

/// Os modelos de um perfil de farm, e a cópia do atual.
fn presets(dict: Dictionary) -> Vec<Named> {
    FARM_PRESETS
        .iter()
        .map(|preset| preset.id)
        .chain([COPY])
        .map(|id| Named { key: id.to_owned(), label: dict.t(&format!("map.preset.{id}")) })
        .collect()
}

fn form_card<'a>(scene: Scene<'a>, kind: Kind, form: &'a Form) -> Element<'a, Message> {
    let Scene { theme, dict, .. } = scene;
    let mut card = Column::new().spacing(theme.px(12.0)).width(Length::Fill);
    let confirm = match form {
        Form::New { name, preset } => {
            card = card.push(
                widgets::field(theme, &dict.t("map.profile.namePh"), name, Message::Typed).on_submit(Message::Submit),
            );
            if kind == Kind::Farm {
                let options = presets(dict);
                let selected = options.iter().find(|option| option.key == *preset).cloned();
                card = card
                    .push(widgets::select(theme, options, selected, |option: Named| Message::Preset(option.key)));
            }
            dict.t("common.ok")
        }
        Form::Import(text) => {
            card = card.push(
                widgets::field(theme, &dict.t("map.profile.importPh"), text, Message::Typed).on_submit(Message::Submit),
            );
            dict.t("map.profile.import")
        }
    };
    let buttons = row![
        widgets::small_btn(theme, confirm, Message::Submit, true),
        widgets::small_btn(theme, dict.t("tools.cancel"), Message::Cancel, false),
    ]
    .spacing(theme.px(10.0));
    widgets::panel(card.push(buttons)).width(Length::Fill).into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::Mesa;
    use super::super::{Message as Root, State as Tela};
    use super::*;

    use gde_core::UiLang;

    fn manda(mesa: &mut Mesa, tela: &mut Tela, message: Message) -> Action {
        mesa.manda(tela, Root::Profiles(message))
    }

    fn nomes(mesa: &Mesa, kind: Kind) -> Vec<String> {
        map_profiles::names(&mesa.config.map_info, kind)
    }

    #[test]
    fn criar_de_um_modelo_e_usar() {
        let mut mesa = Mesa::nova("criar");
        let mut tela = Tela::default();
        manda(&mut mesa, &mut tela, Message::New(Kind::Farm));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Submit), Action::None, "sem nome não cria");
        assert!(tela.profiles.form.is_some(), "e o formulário continua aberto");
        manda(&mut mesa, &mut tela, Message::Typed("Raros".into()));
        manda(&mut mesa, &mut tela, Message::Preset("rares".into()));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Submit), Action::Save);
        assert!(tela.profiles.form.is_none());
        assert_eq!(nomes(&mesa, Kind::Farm), ["Currency", "Raros"]);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Use(Kind::Farm, "Currency".into())), Action::Save);
    }

    /// Apagar só com o segundo clique, e só o que foi perguntado.
    #[test]
    fn apagar_pede_um_segundo_clique() {
        let mut mesa = Mesa::nova("apagar");
        let mut tela = Tela::default();
        for nome in ["B", "C"] {
            map_profiles::create(&mut mesa.config.map_info, Kind::Risk, nome, "");
        }
        assert_eq!(manda(&mut mesa, &mut tela, Message::Delete(Kind::Risk, "B".into())), Action::None);
        manda(&mut mesa, &mut tela, Message::AskDelete(Kind::Risk, "B".into()));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Delete(Kind::Risk, "C".into())), Action::None);
        manda(&mut mesa, &mut tela, Message::AskDelete(Kind::Risk, "B".into()));
        manda(&mut mesa, &mut tela, Message::Cancel);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Delete(Kind::Risk, "B".into())), Action::None);
        manda(&mut mesa, &mut tela, Message::AskDelete(Kind::Risk, "B".into()));
        mesa.manda(&mut tela, Root::Show(super::super::View::Atlas));
        assert!(tela.profiles.deleting.is_none(), "mudar de vista desarma");
        assert_eq!(nomes(&mesa, Kind::Risk).len(), 3);

        manda(&mut mesa, &mut tela, Message::AskDelete(Kind::Risk, "B".into()));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Delete(Kind::Risk, "B".into())), Action::Save);
        assert_eq!(nomes(&mesa, Kind::Risk), ["C", "Padrão"]);
    }

    #[test]
    fn renomear_e_exportar() {
        let mut mesa = Mesa::nova("renomear");
        let mut tela = Tela::default();
        manda(&mut mesa, &mut tela, Message::Rename(Kind::Risk, "Padrão".into()));
        manda(&mut mesa, &mut tela, Message::RenameTyped("Minha build".into()));
        assert_eq!(manda(&mut mesa, &mut tela, Message::RenameDone), Action::Save);
        assert_eq!(nomes(&mesa, Kind::Risk), ["Minha build"]);
        assert_eq!(manda(&mut mesa, &mut tela, Message::RenameDone), Action::None);
        let Action::Copy(texto) = manda(&mut mesa, &mut tela, Message::Export(Kind::Risk)) else { panic!() };
        assert!(texto.contains("Minha build"));
    }

    #[test]
    fn importar_avisa_o_que_aconteceu() {
        let mut mesa = Mesa::nova("importar");
        let mut tela = Tela::default();
        let dict = Dictionary::new(UiLang::PtBr);
        manda(&mut mesa, &mut tela, Message::Import(Kind::Farm));
        manda(&mut mesa, &mut tela, Message::Typed("isto não é um perfil".into()));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Submit), Action::None);
        assert_eq!(tela.notice.as_ref().unwrap().0, dict.t("map.profile.importBad"));
        assert!(tela.profiles.form.is_some(), "o texto fica para arrumar");

        let texto = map_profiles::export(&mesa.config.map_info, Kind::Farm);
        manda(&mut mesa, &mut tela, Message::Typed(texto));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Submit), Action::Save);
        assert!(tela.notice.as_ref().unwrap().0.contains("Currency (2)"));
    }

    #[test]
    fn todo_modelo_tem_nome() {
        for lang in UiLang::ALL {
            for modelo in presets(Dictionary::new(lang)) {
                assert_ne!(modelo.label, format!("map.preset.{}", modelo.key));
            }
        }
    }
}
