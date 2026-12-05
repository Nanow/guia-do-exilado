//! Sobre e créditos: o nome, o autor público, a licença, a segurança, as fontes e os avisos de marca e de cópia.
//!
//! Tudo em texto, **sem link nenhum** (fora do escopo: docs/MIGRACAO_RUST.md): o botão "Open source · MIT" do app em
//! Electron abria o repositório e vira só a licença escrita; as fontes aparecem com o nome e o que cada uma deu ao
//! projeto. O aviso de copyright do Exile-UI fica, porque a licença MIT dele pede.

use iced::widget::{column, row, Column};
use iced::{Alignment, Element};

use super::{Message, Scene};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, Icon};

/// As fontes do projeto, na ordem do app em Electron: o nome (que é nome próprio, igual nos dois idiomas) e a chave do
/// que cada uma deu.
pub(super) const SOURCES: [(&str, &str); 5] = [
    ("Exile-UI", "about.src.exileui"),
    ("Path of Building", "about.src.pob"),
    ("PoE2DB", "about.src.poe2db"),
    ("Exiled Exchange 2", "about.src.ee2"),
    ("poe.ninja", "about.src.ninja"),
];

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, facts, .. } = scene;
    let say = |key: &str, size: Fs, color| super::say(theme, dict.t(key), size, color);
    let name = column![
        super::say(theme, dict.t("app.name"), Fs::Xl, tk::TITLE).font(tk::title_font()),
        say("set.about.by", Fs::Md, tk::TEXT_2),
        super::say(theme, dict.tp("help.version", &[("v", facts.version)]), Fs::Sm, tk::MUTED),
    ]
    .spacing(theme.px(4.0));
    let badges = row![
        widgets::glyph(theme, Icon::Code, theme.px(16.0), tk::COPPER_2),
        say("set.about.license", Fs::Sm, tk::TEXT_2),
        widgets::glyph(theme, Icon::Heart, theme.px(16.0), tk::COPPER_2),
        say("about.free", Fs::Sm, tk::TEXT_2),
    ]
    .spacing(theme.px(8.0))
    .align_y(Alignment::Center);
    let top = column![name, badges, super::note(theme, dict.t("about.inspired"), tk::MUTED)].spacing(theme.px(12.0));

    let safety = column![
        widgets::group_head(theme, &dict.t("about.safetyTitle")),
        super::note(theme, dict.t("about.safety1"), tk::TEXT_2),
        super::note(theme, dict.t("about.safety2"), tk::TEXT_2),
        super::note(theme, dict.t("set.about.safety.linux"), tk::TEXT_2),
    ];

    let sources = SOURCES.iter().fold(Column::new(), |list, (name, about)| {
        list.push(widgets::setting_row(theme, (*name).to_owned(), Some(dict.t(about)), column![]))
    });
    let credits = super::group(theme, dict.t("about.sources"), vec![sources.into()]);

    let legal = column![
        super::note(theme, dict.t("about.ggg"), tk::MUTED),
        super::note(theme, dict.t("set.about.exileui"), tk::MUTED),
    ];
    super::sheet(theme, vec![top.into(), safety.into(), credits.into(), legal.into()])
}

#[cfg(test)]
mod testes {
    use super::*;
    use gde_core::{Dictionary, UiLang};

    #[test]
    fn os_textos_do_sobre_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let mut chaves = vec![
                "app.name", "set.about.by", "set.about.license", "about.free", "about.inspired", "about.safetyTitle",
                "about.safety1", "about.safety2", "set.about.safety.linux", "about.sources", "about.ggg",
                "set.about.exileui", "help.version",
            ];
            chaves.extend(SOURCES.iter().map(|(_, key)| *key));
            for chave in chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    /// O aviso de copyright do Exile-UI é exigência da licença dele, e as três fontes que o projeto promete creditar
    /// estão na lista.
    #[test]
    fn os_creditos_e_o_aviso_de_copyright_estao_la() {
        for lang in UiLang::ALL {
            let aviso = Dictionary::new(lang).t("set.about.exileui");
            assert!(aviso.contains("Copyright (c) 2022 Lailloken") && aviso.contains("MIT"), "{aviso}");
            assert!(Dictionary::new(lang).t("set.about.license").contains("MIT"));
        }
        let nomes: Vec<&str> = SOURCES.iter().map(|(name, _)| *name).collect();
        for fonte in ["Path of Building", "PoE2DB", "poe.ninja", "Exile-UI"] {
            assert!(nomes.contains(&fonte), "{fonte}");
        }
    }

    /// A frase de não afiliação que a GGG pede aos apps públicos (`docs/POLITICAS_GGG.md`, seção 5), escrita igual
    /// à oficial, nos dois idiomas: em português ela vem traduzida e, entre parênteses, no original.
    #[test]
    fn a_frase_oficial_da_ggg_aparece_no_sobre() {
        for lang in UiLang::ALL {
            let aviso = Dictionary::new(lang).t("about.ggg");
            assert!(
                aviso.contains("This product isn't affiliated with or endorsed by Grinding Gear Games in any way"),
                "{aviso}"
            );
        }
    }

    /// Nada de endereço na tela Sobre (fora do escopo): nem nos textos que ela usa.
    #[test]
    fn o_sobre_nao_tem_endereco_nenhum() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["set.about.by", "set.about.license", "about.inspired", "set.about.exileui", "about.ggg"] {
                let texto = dict.t(chave);
                assert!(!texto.contains("http") && !texto.contains("github") && !texto.contains("discord"), "{chave}: {texto}");
            }
        }
    }
}
