//! Ajuda — porte de `shared/help-dialog.component.ts`: os atalhos que o jogador **realmente** configurou, nunca
//! teclas escritas no código, com o que está desligado ou sem tecla, e a versão do app.
//!
//! Os atalhos ocupam a largura inteira. Da coluna "Precisa de ajuda?" do app em Electron só volta o GitHub atual do
//! projeto, abaixo dos atalhos (decisão do mantenedor de 07/12/2026). Discord, bugs, sugestões e documentação
//! continuam fora do escopo (docs/MIGRACAO_RUST.md, "Fora do escopo").
//!
//! No app em Electron é um diálogo aberto pelo "?" do cabeçalho; aqui é um painel por cima do conteúdo, com o mesmo
//! comportamento: fecha no X, com Esc ou clicando fora, e "Personalizar atalhos" leva às Configurações.

use iced::widget::{column, container, mouse_area, opaque, row, scrollable, text, Column, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::hotkeys;
use gde_core::Dictionary;
use gde_platform::hotkey_setup;

use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Como um atalho está.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyState {
    /// No ar, com esta combinação (já no formato da tela: `Caps Lock`).
    On(String),
    /// A função está desligada (checagem de preço, omnikey).
    Off,
    /// Sem tecla escolhida.
    Unset,
}

/// Uma linha da Ajuda: o nome da ação e como está o atalho dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label_key: &'static str,
    /// O `id` da ação (o mesmo do `--acao`), para o modo em que o atalho é do sistema.
    pub id: &'static str,
    pub state: KeyState,
}

/// Um grupo da Ajuda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub title_key: &'static str,
    pub rows: Vec<Row>,
}

/// Os atalhos lidos da config do jogador, agrupados por função — o `groups()` do app em Electron.
///
/// A linha "Abrir o Guia: segurar ESC" entra só quando as teclas são escolhidas no Guia ([`hotkey_setup`]): no atalho do
/// sistema do Linux o compositor não conta quando a tecla é solta, então segurar o ESC não tem como ser percebido.
pub fn groups(config: &AppConfig) -> Vec<Group> {
    let row = |id: &'static str, label_key: &'static str, enabled: bool| {
        let keys = hotkeys::value(&config.hotkeys, id).unwrap_or_default().trim();
        let state = if !enabled {
            KeyState::Off
        } else if keys.is_empty() {
            KeyState::Unset
        } else {
            KeyState::On(hotkeys::pretty(keys))
        };
        Row { label_key, id, state }
    };
    let mut out = Vec::new();
    if hotkey_setup::describe(config).keys_in_app() {
        let state = if config.window.esc_menu { KeyState::On(String::new()) } else { KeyState::Off };
        out.push(Group {
            title_key: "help.g.general",
            rows: vec![Row { label_key: "help.k.openGuide", id: hotkeys::ESC_MENU, state }],
        });
    }
    out.push(Group {
        title_key: "help.g.campaign",
        rows: vec![
            row("regexMenu", "help.k.regex", true),
            row("omnikey", "help.k.omnikey", config.item_info.enabled && config.item_info.omnikey),
            row("next", "help.k.next", true),
            row("prev", "help.k.prev", true),
            row("pause", "help.k.pause", true),
            row("toggleHud", "help.k.hud", true),
        ],
    });
    out.push(Group {
        title_key: "help.g.price",
        rows: vec![
            row("priceCheck", "help.k.priceAuto", config.price.enabled),
            row("priceLocked", "help.k.priceLocked", config.price.enabled),
        ],
    });
    out.push(Group {
        title_key: "help.g.chat",
        rows: vec![row("macroMenu", "help.k.macros", true), row("hideout", "help.k.hideout", true)],
    });
    out
}

/// O painel por cima do conteúdo. Genérico na mensagem: quem chama diz o que é fechar, o que é personalizar e o que é
/// abrir o GitHub do projeto.
pub fn view<'a, M: Clone + 'a>(
    theme: Theme,
    dict: Dictionary,
    config: &AppConfig,
    version: &str,
    close: M,
    customize: M,
    project: M,
) -> Element<'a, M> {
    let setup = hotkey_setup::describe(config);
    // Cada ação é um comando ligado a uma tecla nos atalhos do sistema (o atalho do sistema do Linux).
    let compositor = !setup.keys_in_app();
    let say = |content: String, size: Fs, color| text(content).font(tk::body_font()).size(theme.fs(size)).color(color);

    let header = row![
        widgets::glyph(theme, Icon::Info, theme.px(24.0), tk::COPPER_2),
        text(dict.t("help.title")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE).width(Length::Fill),
        widgets::tool(theme, Icon::Hide, tk::TEXT_2, dict.t("help.close"), Some(close.clone())),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center);

    let mut list = Column::new().spacing(theme.px(6.0)).push(
        row![
            widgets::glyph(theme, Icon::Bolt, theme.px(18.0), tk::COPPER),
            say(dict.t("help.shortcuts"), Fs::Lg, tk::TEXT),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center),
    );
    if let Some(note) = setup.help_note() {
        list = list.push(say(dict.t(note), Fs::Sm, tk::MUTED).line_height(1.45));
    }
    for group in groups(config) {
        list = list.push(
            container(widgets::eyebrow(theme, &dict.t(group.title_key)))
                .padding(Padding { top: theme.px(12.0), bottom: theme.px(2.0), ..Padding::ZERO }),
        );
        for line in group.rows {
            let value: Element<'a, M> = match &line.state {
                KeyState::On(_) if line.id == hotkeys::ESC_MENU => kbd(theme, dict.t("help.holdEsc")),
                KeyState::On(keys) => kbd(theme, keys.clone()),
                KeyState::Off => say(dict.t("help.off"), Fs::Sm, tk::MUTED).into(),
                KeyState::Unset => say(dict.t("help.unset"), Fs::Sm, tk::MUTED).into(),
            };
            let name = say(dict.t(line.label_key), Fs::Md, tk::TEXT_2);
            let mut left = Column::new().push(name).width(Length::Fill);
            // Só o comando de uma ação que o app atende pelo `--acao`.
            if compositor && crate::app::Outside::from_action(line.id).is_some() {
                // Em letra de largura fixa: na fonte do texto, os dois hífens se juntam num traço só.
                left = left.push(say(format!("--acao {}", line.id), Fs::Xs, tk::MUTED).font(tk::code_font()));
            }
            list = list.push(
                row![left, value]
                    .spacing(theme.px(16.0))
                    .padding(Padding::from([theme.px(6.0), 0.0]))
                    .align_y(Alignment::Center),
            );
            list = list.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.6)));
        }
    }
    list = list.push(
        container(widgets::link(theme, dict.t("help.customize"), customize))
            .padding(Padding { top: theme.px(14.0), ..Padding::ZERO }),
    );

    // O suporte: só o GitHub atual do projeto, fora da rolagem, para ficar à vista mesmo com a lista longa. O
    // endereço é o das Releases, e o clique só o entrega ao navegador.
    let support = column![
        row![
            widgets::glyph(theme, Icon::Globe, theme.px(18.0), tk::COPPER),
            say(dict.t("help.need"), Fs::Md, tk::TEXT).width(Length::Fill),
            widgets::accent_link(theme, format!("{} ↗", dict.t("help.github")), project),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center),
        say(dict.t("help.project"), Fs::Sm, tk::MUTED).line_height(1.45),
    ]
    .spacing(theme.px(4.0));

    let footer = row![
        say(dict.tp("help.version", &[("v", version)]), Fs::Sm, tk::MUTED).width(Length::Fill),
        say(dict.t("help.esc"), Fs::Sm, tk::MUTED),
    ];

    let card = container(
        column![
            header,
            widgets::hairline(tk::LINE),
            // A folga da direita é da barra de rolagem, que fica por cima do conteúdo.
            scrollable(container(list).padding(Padding { right: theme.px(16.0), ..Padding::ZERO }))
                .height(Length::Fill)
                .direction(widgets::slim_bar())
                .style(widgets::slim_rail),
            widgets::hairline(tk::LINE),
            support,
            widgets::hairline(tk::LINE),
            footer,
        ]
        .spacing(theme.px(14.0)),
    )
    .max_width(theme.px(640.0))
    .max_height(theme.px(760.0))
    .padding(Padding::from([theme.px(18.0), theme.px(28.0)]))
    .style(|_| container::Style {
        background: Some(Background::Color(tk::PANEL)),
        border: Border { color: tk::COPPER_DIM, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS) },
        ..Default::default()
    });

    // O véu escurece o que está atrás e fecha ao ser clicado; o cartão é opaco, então o clique nele não chega ao véu.
    let veil = mouse_area(
        container(Space::new().width(Length::Fill).height(Length::Fill)).style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::BG, 0.78))),
            ..Default::default()
        }),
    )
    .on_press(close);
    let centered = container(opaque(card))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(theme.px(24.0))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);
    iced::widget::stack![veil, centered].into()
}

/// A tecla, numa caixinha (o `<kbd>` do app em Electron).
fn kbd<'a, M: 'a>(theme: Theme, label: String) -> Element<'a, M> {
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::COPPER_2))
        .padding(Padding::from([theme.px(3.0), theme.px(10.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::BG, 0.6))),
            border: Border { color: tk::LINE_2, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;
    use gde_core::UiLang;

    fn config() -> AppConfig {
        gde_core::config::prepare(None, UiLang::PtBr).config
    }

    fn estado(config: &AppConfig, id: &str) -> KeyState {
        groups(config).into_iter().flat_map(|group| group.rows).find(|row| row.id == id).map(|row| row.state).unwrap()
    }

    /// As teclas saem da config, nunca do código.
    #[test]
    fn a_ajuda_mostra_os_atalhos_do_jogador() {
        let mut c = config();
        assert_eq!(estado(&c, "omnikey"), KeyState::On("Caps Lock".into()));
        assert_eq!(estado(&c, "regexMenu"), KeyState::On("F6".into()));
        assert_eq!(estado(&c, "next"), KeyState::Unset, "de fábrica, sem tecla");
        c.hotkeys.next = "Ctrl+Right".into();
        assert_eq!(estado(&c, "next"), KeyState::On("Ctrl+Right".into()));
        c.price.enabled = false;
        assert_eq!(estado(&c, "priceCheck"), KeyState::Off);
        c.item_info.omnikey = false;
        assert_eq!(estado(&c, "omnikey"), KeyState::Off);
    }

    /// Segurar o ESC só existe no modo que lê o teclado (o atalho do sistema do Linux não vê a soltura).
    #[cfg(target_os = "linux")]
    #[test]
    fn o_esc_so_aparece_no_modo_que_le_o_teclado() {
        let mut c = config();
        assert!(groups(&c).iter().all(|group| group.title_key != "help.g.general"));
        hotkey_setup::store_mode(&mut c, gde_platform::HotkeyMode::Evdev);
        assert_eq!(groups(&c)[0].title_key, "help.g.general");
        c.window.esc_menu = false;
        assert_eq!(estado(&c, hotkeys::ESC_MENU), KeyState::Off);
    }

    /// Da coluna "Precisa de ajuda?" só volta o GitHub do projeto (decisão de 07/12/2026). As chaves do Discord, dos
    /// bugs, das sugestões e da documentação continuam sem uso aqui, e nenhum texto da Ajuda traz endereço: o único
    /// endereço é o `PROJECT_PAGE`, que o app entrega ao navegador.
    #[test]
    fn do_suporte_so_volta_o_github_do_projeto() {
        let fonte = include_str!("help.rs");
        let fora = ["help.discord", "help.bug", "help.idea", "help.docs", "help.supportNote"];
        let (codigo, _) = fonte.split_once("#[cfg(test)]").unwrap();
        for chave in fora {
            assert!(!codigo.contains(&format!("\"{chave}")), "{chave}");
        }
        assert!(!codigo.contains("http"), "o endereço não fica nesta tela");
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["help.need", "help.project", "help.github"] {
                let texto = dict.t(chave).to_lowercase();
                let limpo = !texto.contains("http") && !texto.contains("discord") && !texto.contains('#');
                assert!(limpo, "{chave}: {texto}");
            }
        }
    }

    #[test]
    fn os_textos_da_ajuda_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let mut chaves = vec![
                "help.title", "help.close", "help.shortcuts", "help.off", "help.unset", "help.customize",
                "help.version", "help.esc", "help.holdEsc", "help.compositor", "help.btn", "help.need",
                "help.project", "help.github",
            ];
            let mut c = config();
            hotkey_setup::store_mode(&mut c, gde_platform::HotkeyMode::Evdev);
            for group in groups(&c) {
                chaves.push(group.title_key);
                chaves.extend(group.rows.iter().map(|row| row.label_key));
            }
            for chave in chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    #[test]
    fn o_painel_monta_nos_dois_modos() {
        let mut c = config();
        let _: Element<'_, ()> = view(Theme::default(), Dictionary::new(UiLang::PtBr), &c, "0.6.0", (), (), ());
        for route in hotkey_setup::describe(&c).routes {
            hotkey_setup::store_mode(&mut c, route.mode);
            for lang in UiLang::ALL {
                let _: Element<'_, ()> = view(Theme::default(), Dictionary::new(lang), &c, "0.6.0", (), (), ());
            }
        }
    }
}
