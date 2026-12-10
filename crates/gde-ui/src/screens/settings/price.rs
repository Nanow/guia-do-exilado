//! Preço e trade: a checagem de preço no modelo do Exiled Exchange 2 — tipo de anúncio, folga dos filtros, moeda dos
//! preços baixos e vendedor — e as duas teclas, só para ver.
//!
//! A liga morava aqui até 09/12/2026; agora fica em Jogo, porque vale para mais funções. Esta seção mostra a liga em uso
//! e o caminho até lá.

use iced::widget::{image, Column};
use iced::{Element, Length};

use gde_core::config::{CoreCurrency, Listing, Price};
use gde_core::data::NameKind;
use gde_core::{GameData, GameView};

use super::{Message, Scene, Section};
use crate::theme::{self as tk};
use crate::widgets;

/// A folga dos filtros vai de 0 a 30%, como no app em Electron.
pub(super) const RANGE_MAX: u32 = 30;

/// Os tipos de anúncio, na ordem do app em Electron.
const LISTINGS: [Listing; 4] = [Listing::Securable, Listing::Available, Listing::Online, Listing::Any];

/// Uma opção da lista de escolha: o texto na tela e o valor gravado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice<T> {
    pub label: String,
    pub value: T,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// O nome oficial da moeda no idioma do jogo (`Exalted Orb` × `Orbe Exaltado`).
pub(super) fn currency_name(data: Option<&GameData>, config: &gde_core::AppConfig, en: &str) -> String {
    match data {
        Some(data) => GameView { data, lang: config.ui.lang, names: config.ui.game_names }.game_name(en, Some(NameKind::Items)),
        None => en.to_owned(),
    }
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, facts, .. } = scene;
    let currency_name = |en: &str| currency_name(facts.data, config, en);
    let price = &config.price;
    let switch = |label: &str, about: &str, on: bool, message: fn(bool) -> Message| {
        widgets::switch_row(theme, pace, dict.t(label), Some(dict.t(about)), on, message)
    };
    let listings: Vec<Choice<Listing>> = LISTINGS
        .iter()
        .map(|listing| Choice { label: dict.t(&format!("price.listing.{}", listing.option())), value: *listing })
        .collect();
    let listing_now = listings.iter().find(|choice| choice.value == price.listing).cloned();
    let listing = widgets::setting_row(
        theme,
        dict.t("set.price.listing"),
        Some(dict.t("set.price.listing.d")),
        widgets::select(theme, listings, listing_now, |choice: Choice<Listing>| Message::SetListing(choice.value)),
    );

    let now = price.stat_range.min(RANGE_MAX);
    let to = |target: u32| (target != now).then_some(Message::SetStatRange(target));
    let range = widgets::setting_row(
        theme,
        dict.t("set.price.range"),
        Some(dict.t("set.price.range.d")),
        widgets::stepper(
            theme,
            pace,
            format!("{now}%"),
            to(now.saturating_sub(1)),
            to((now + 1).min(RANGE_MAX)),
            Message::SetStatRange(Price::default().stat_range),
        ),
    );

    // A moeda é escolha de duas, cada uma com o ícone do jogo antes do nome: as bolinhas.
    let coins = [CoreCurrency::Exalted, CoreCurrency::Chaos];
    let options = coins
        .iter()
        .map(|&coin| {
            let en = match coin {
                CoreCurrency::Exalted => "Exalted Orb",
                CoreCurrency::Chaos => "Chaos Orb",
            };
            let option = widgets::Radio::new(currency_name(en), Message::SetCoreCurrency(coin));
            match facts.data.and_then(|data| crate::game_icons::by_name(&data.icons, en)) {
                Some(icon) => option.figure(
                    image(icon)
                        .width(Length::Fixed(theme.px(22.0)))
                        .height(Length::Fixed(theme.px(22.0)))
                        .opacity(if coin == price.core_currency { 1.0 } else { tk::UNCHOSEN }),
                ),
                None => option,
            }
        })
        .collect();
    let core = widgets::setting_row(
        theme,
        dict.t("set.price.core"),
        // O "Divine" do texto do app em Electron é nome do jogo: aqui ele sai no idioma do jogo, com o nome oficial.
        Some(dict.tp("set.price.core.game", &[("divine", &currency_name("Divine Orb"))])),
        widgets::radios(theme, options, coins.iter().position(|&coin| coin == price.core_currency), false),
    );

    let settings = super::group(
        theme,
        dict.t("set.group.price"),
        vec![
            switch("set.price.enable", "set.price.enable.d", price.enabled, Message::SetPrice),
            listing,
            range,
            core,
            switch("set.price.seller", "set.price.seller.d", price.show_seller, Message::SetShowSeller),
        ],
    );
    // A liga mora em Jogo: aqui, a que está valendo e o caminho até lá.
    let league = super::group(
        theme,
        dict.t("set.group.league"),
        vec![
            super::note(theme, dict.t("set.league.here"), tk::MUTED),
            widgets::setting_row(
                theme,
                dict.t("set.price.league"),
                Some(super::game::league_name(dict, &price.league)),
                super::go_to(theme, dict, Section::Game),
            ),
        ],
    );
    let keys = super::keys_group(
        scene,
        vec![
            ("priceCheck", dict.t("set.price.key1"), Some(dict.t("set.price.key1.d"))),
            ("priceLocked", dict.t("set.price.key2"), Some(dict.t("set.price.key2.d"))),
        ],
    );
    super::sheet(
        theme,
        vec![
            super::head(scene, Section::Price),
            settings.into(),
            league.into(),
            Column::new().push(keys).width(Length::Fill).into(),
        ],
    )
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::super::{Action, State};
    use super::*;
    use gde_core::config::GameNames;
    use gde_core::{Dictionary, UiLang};

    #[test]
    fn cada_ajuste_de_preco_grava_o_seu() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::SetLeague("Standard".into()), &mut config), Action::Save);
        assert_eq!(tela.update(Message::SetListing(Listing::Online), &mut config), Action::Save);
        assert_eq!(tela.update(Message::SetCoreCurrency(CoreCurrency::Chaos), &mut config), Action::Save);
        assert_eq!(tela.update(Message::SetShowSeller(true), &mut config), Action::Save);
        assert_eq!(tela.update(Message::SetStatRange(99), &mut config), Action::Save);
        let p = &config.price;
        assert_eq!((p.league.as_str(), p.listing, p.core_currency, p.show_seller), ("Standard", Listing::Online, CoreCurrency::Chaos, true));
        assert_eq!(p.stat_range, RANGE_MAX, "a folga para em 30%");
        // Ligar e desligar a checagem mexe nos atalhos que estão no ar.
        assert_eq!(tela.update(Message::SetPrice(false), &mut config), Action::Hotkeys);
        assert!(!config.price.enabled);
    }

    /// A moeda é nome do jogo: segue o idioma do jogo, com o nome oficial do PoE2DB.
    #[test]
    fn a_moeda_usa_o_nome_oficial_no_idioma_do_jogo() {
        let mut config = config_de_teste();
        let dados = GameData::load().unwrap();
        let currency_name = |config: &gde_core::AppConfig, en: &str| currency_name(Some(&dados), config, en);
        config.ui.game_names = GameNames::En;
        assert_eq!(currency_name(&config, "Exalted Orb"), "Exalted Orb");
        assert_eq!(currency_name(&config, "Chaos Orb"), "Chaos Orb");
        config.ui.game_names = GameNames::Pt;
        assert_eq!(currency_name(&config, "Exalted Orb"), "Orbe Exaltado");
        assert_eq!(currency_name(&config, "Chaos Orb"), "Orbe do Caos");
        assert_eq!(currency_name(&config, "Divine Orb"), "Orbe Divino");
        let dict = Dictionary::new(UiLang::En);
        let texto = dict.tp("set.price.core.game", &[("divine", &currency_name(&config, "Divine Orb"))]);
        assert!(texto.contains("Orbe Divino"), "interface em inglês, jogo em português: {texto}");
    }

    #[test]
    fn os_textos_do_preco_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let mut chaves = vec![
                "set.price.enable", "set.price.enable.d", "set.price.league", "set.price.league.d",
                "set.price.league.auto", "set.league.here", "set.group.league", "set.go",
                "set.price.listing", "set.price.listing.d", "set.price.range", "set.price.range.d", "set.price.core",
                "set.price.core.game", "set.price.seller", "set.price.seller.d", "set.price.keys", "set.price.key1",
                "set.price.key1.d", "set.price.key2", "set.price.key2.d", "set.group.price",
            ];
            let listings: Vec<String> = LISTINGS.iter().map(|l| format!("price.listing.{}", l.option())).collect();
            chaves.extend(listings.iter().map(String::as_str));
            for chave in chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
