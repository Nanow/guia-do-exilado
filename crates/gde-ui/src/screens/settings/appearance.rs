//! Geral: o idioma da interface, o do jogo, o tamanho do texto e as animações — com a prévia ao lado — e a janela do
//! Guia (o ESC que abre o Guia por cima do jogo e o começo escondido na bandeja, que até 09/12/2026 eram a seção
//! Comportamento).
//!
//! O "Desenhar o app sem a placa de vídeo" do app em Electron não vem: o porte desenha sempre com a placa de vídeo
//! (decisão do autor, 01/12/2026), e a chave `window.disableGpu` continua no arquivo, intacta, para o app em Electron.

use iced::widget::{column, container, image, row, stack, text, Space};
use iced::{Element, Length};

use gde_core::config::{AppConfig, GameNames, Motion};
use gde_core::{Dictionary, GameData, GameView, UiLang};

use super::{Message, Scene, Section};
use crate::motion::{self, Pace};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets;

/// Abaixo desta folga a prévia vai para baixo dos ajustes.
const SIDE_BY_SIDE: f32 = 0.99;

/// Uma opção lado a lado: o valor, a chave do rótulo e a mensagem de escolher.
pub(super) fn choices<'a, T: Copy + PartialEq>(
    theme: Theme,
    pace: Pace,
    width: f32,
    options: Vec<(String, T)>,
    current: T,
    message: impl Fn(T) -> Message,
) -> Element<'a, Message> {
    let selected = options.iter().position(|(_, value)| *value == current);
    let options = options.into_iter().map(|(label, value)| (label, message(value))).collect();
    widgets::segmented(theme, pace, width, options, selected)
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, facts, state } = scene;
    let head = super::head(scene, Section::General);
    let shown = Shown { step: preview_step(facts.data, config), art: state.preview_art() };
    let language = column![
        widgets::group_head(theme, &dict.t("set.group.lang")),
        widgets::setting_row(
            theme,
            dict.t("set.uiLang"),
            None,
            choices(
                theme,
                pace,
                312.0,
                // Os nomes dos idiomas ficam cada um na sua própria língua, como no app em Electron.
                vec![("Português (Brasil)".to_owned(), UiLang::PtBr), ("English".to_owned(), UiLang::En)],
                config.ui.lang,
                Message::SetLang,
            ),
        ),
        widgets::hairline(tk::LINE),
        widgets::setting_row(
            theme,
            dict.t("set.gameLang"),
            Some(dict.t("set.gameLang.d")),
            choices(
                theme,
                pace,
                312.0,
                vec![(dict.t("set.gameLang.en"), GameNames::En), (dict.t("set.gameLang.pt"), GameNames::Pt)],
                config.ui.game_names,
                Message::SetGameNames,
            ),
        ),
    ];
    let screen = column![
        widgets::group_head(theme, &dict.t("set.group.screen")),
        widgets::setting_row(
            theme,
            dict.t("set.appScale"),
            Some(dict.t("set.appScale.d")),
            widgets::percent_stepper(
                theme,
                pace,
                0.9..=1.5,
                0.05,
                config.app_scale(),
                Message::SetAppScale,
                Message::SetAppScale(1.1),
            ),
        ),
        widgets::hairline(tk::LINE),
        widgets::setting_row(
            theme,
            dict.t("set.motion"),
            Some(dict.t("set.motion.d")),
            choices(
                theme,
                pace,
                312.0,
                vec![
                    (dict.t("set.motion.full"), Motion::Full),
                    (dict.t("set.motion.subtle"), Motion::Subtle),
                    (dict.t("set.motion.off"), Motion::Off),
                ],
                config.motion(),
                Message::SetMotion,
            ),
        ),
    ];

    let window = super::group(
        theme,
        dict.t("set.group.window"),
        vec![
            widgets::switch_row(
                theme,
                pace,
                dict.t("set.tray"),
                Some(dict.t("set.tray.d")),
                config.window.start_minimized,
                Message::SetStartMinimized,
            ),
            widgets::switch_row(
                theme,
                pace,
                dict.t("set.esc"),
                Some(dict.t("set.esc.linux")),
                config.window.esc_menu,
                Message::SetEscMenu,
            ),
        ],
    );

    let settings = column![head, language, screen, window].spacing(theme.px(36.0)).max_width(theme.px(620.0));
    // Sem lugar para os dois, a prévia desce: a coluna dos ajustes é a que não pode apertar.
    if theme.room() < SIDE_BY_SIDE {
        let below = container(preview(theme, dict, pace, shown.clone())).max_width(theme.px(620.0));
        return column![settings, below].spacing(theme.px(36.0)).into();
    }
    row![
        container(settings).width(Length::Fill),
        container(preview(theme, dict, pace, shown.clone())).width(Length::Fixed(theme.px(320.0))),
    ]
    .spacing(theme.px(48.0))
    .into()
}

/// O que a prévia mostra: a área e o destino do primeiro passo, e a arte.
#[derive(Clone)]
struct Shown {
    step: (String, String),
    art: Option<image::Handle>,
}

/// Abre a arte da prévia (um recorte da ilustração do Ato 1). Quem guarda é o estado da tela, que a solta quando a
/// janela fecha.
pub(super) fn open_preview_art() -> Option<image::Handle> {
    const BYTES: &[u8] = include_bytes!("../../../../../assets/arte/previa.webp");
    crate::art::from_bytes(BYTES)
}

/// O primeiro passo da campanha, com os nomes no idioma do jogo: área e destino.
pub(super) fn preview_step(data: Option<&GameData>, config: &AppConfig) -> (String, String) {
    let Some(data) = data else {
        return Default::default();
    };
    let view = GameView { data, lang: config.ui.lang, names: config.ui.game_names };
    view.all_steps()
        .first()
        .map(|first| {
            let target = first.step.target.as_deref().unwrap_or_default();
            (view.area_name(&first.step.area), view.area_name(target))
        })
        .unwrap_or_default()
}

/// A prévia: um pedaço da Campanha com o idioma, os nomes do jogo, o tamanho e o movimento que estão valendo. É o
/// efeito do ajuste à vista, do lado do ajuste.
fn preview<'a>(theme: Theme, dict: Dictionary, pace: Pace, shown: Shown) -> Element<'a, Message> {
    let radius = iced::border::Radius::new(tk::RADIUS);
    let (area, target) = shown.step;
    let named = motion::key((&area, dict.t("camp.currentGoal")));

    let art: Element<'a, Message> = match shown.art {
        Some(handle) => image(handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced::ContentFit::Cover)
            .border_radius(radius)
            .opacity(0.7_f32)
            .into(),
        None => Space::new().width(Length::Fill).height(Length::Fill).into(),
    };
    let shade = container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style {
        background: Some(tk::ramp(
            180.0,
            &[
                (0.0, tk::with_alpha(tk::BG, 0.55)),
                (0.4, tk::with_alpha(tk::BG, 0.35)),
                (1.0, tk::with_alpha(tk::BG, 0.92)),
            ],
        )),
        border: iced::Border { color: tk::LINE, width: 1.0, radius },
        ..Default::default()
    });
    let words = column![
        widgets::eyebrow(theme, &dict.t("camp.currentGoal")),
        motion::reveal(pace, named, text(area).font(tk::title_font()).size(theme.fs(Fs::Xl)).line_height(1.2))
            .cool(tk::TITLE)
            .waits(),
        text(dict.t("campaign.nextDestination")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        motion::reveal(pace, named, text(target).font(tk::body_font()).size(theme.fs(Fs::Lg)))
            .cool(tk::COPPER_2)
            .waits(),
        Space::new().height(theme.px(4.0)),
        widgets::forge_face(theme, pace, dict.t("campaign.next")),
    ]
    .spacing(theme.px(6.0));
    let words = container(words).height(Length::Fill).align_y(iced::alignment::Vertical::Bottom).padding(theme.px(24.0));

    let frame = container(
        stack![art, shade, ornaments::embers(theme, pace, 9, 0.0, 190.0), words].width(Length::Fill).height(Length::Fill),
    )
    .clip(true)
    .width(Length::Fill)
    .height(Length::Fixed(theme.px(400.0)));

    column![widgets::eyebrow(theme, &dict.t("set.preview")), frame].spacing(theme.px(12.0)).into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::*;

    /// A prévia segue os dois idiomas separados: o do jogo muda os nomes, o da interface não.
    #[test]
    fn a_previa_usa_os_nomes_oficiais_no_idioma_do_jogo() {
        let mut config = config_de_teste();
        let dados = GameData::load().unwrap();
        config.ui.game_names = GameNames::En;
        assert_eq!(preview_step(Some(&dados), &config), ("The Riverbank".into(), "Clearfell Encampment".into()));
        config.ui.game_names = GameNames::Pt;
        assert_eq!(preview_step(Some(&dados), &config), ("Margem do Rio".into(), "Acampamento Clearfell".into()));
    }

    /// A arte abre no primeiro pedido e sai da memória quando a janela fecha.
    #[test]
    fn a_arte_da_previa_abre_e_e_solta() {
        assert!(open_preview_art().is_some(), "o WebP embutido tem de decodificar");
        let mut tela = super::super::State::default();
        assert!(tela.preview_art().is_some());
        assert!(tela.preview.get().is_some());
        tela.release_art();
        assert!(tela.preview.get().is_none());
    }

    #[test]
    fn os_textos_da_aparencia_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in [
                "set.group.lang", "set.group.screen", "set.motion", "set.motion.d", "set.motion.full",
                "set.motion.subtle", "set.motion.off", "set.preview", "camp.currentGoal", "campaign.nextDestination",
                "campaign.next", "set.uiLang", "set.gameLang", "set.gameLang.d", "set.appScale", "set.appScale.d",
                "set.group.window", "set.esc", "set.esc.linux", "set.tray", "set.tray.d",
            ] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
