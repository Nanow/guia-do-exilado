//! Preço: a checagem de preço no modelo do Exiled Exchange 2 — liga, tipo de anúncio, folga dos filtros, moeda dos
//! preços baixos, vendedor e os dois atalhos.
//!
//! As ligas vêm do site de trade (`gde-net`), pedidas na primeira vez que a seção abre e no botão de atualizar. Sem
//! rede, a lista fica só com "Automática" e a liga já gravada — o ajuste nunca some por falta de conexão.

use iced::widget::{row, Column};
use iced::{Alignment, Element, Length};

use gde_core::config::{CoreCurrency, Listing, Price};
use gde_core::data::NameKind;
use gde_core::{Dictionary, GameData, GameView};

use super::{appearance::choices, hotkeys, LeagueList, Message, Scene, Section};
use crate::theme::{self as tk};
use crate::widgets::{self, Icon};

/// A folga dos filtros vai de 0 a 30%, como no app em Electron.
pub(super) const RANGE_MAX: u32 = 30;

/// Os tipos de anúncio, na ordem do app em Electron.
const LISTINGS: [Listing; 4] = [Listing::Securable, Listing::Available, Listing::Online, Listing::Any];

/// Uma opção da lista de escolha: o texto na tela e o valor gravado.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice<T> {
    label: String,
    value: T,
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

/// As ligas que a lista mostra: "Automática", as do site e a gravada (mesmo sem rede).
fn league_options(dict: Dictionary, list: &LeagueList, saved: &str) -> Vec<Choice<String>> {
    let mut options = vec![Choice { label: dict.t("set.price.league.auto"), value: String::new() }];
    if let LeagueList::Ready(leagues) = list {
        options.extend(leagues.list.iter().map(|league| Choice { label: league.text.clone(), value: league.id.clone() }));
    }
    if !saved.is_empty() && !options.iter().any(|option| option.value == saved) {
        options.push(Choice { label: saved.to_owned(), value: saved.to_owned() });
    }
    options
}

/// O texto embaixo do nome da liga: carregando, o erro da rede, ou a explicação.
fn league_note(dict: Dictionary, list: &LeagueList) -> String {
    match list {
        LeagueList::Loading => dict.t("set.price.league.loading"),
        LeagueList::Failed(Some(err)) => crate::net_text::error_text(dict, err),
        LeagueList::Failed(None) => dict.t("set.price.league.fail"),
        LeagueList::Idle | LeagueList::Ready(_) => dict.t("set.price.league.d"),
    }
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, state, facts } = scene;
    let currency_name = |en: &str| currency_name(facts.data, config, en);
    let price = &config.price;
    let switch = |label: &str, about: &str, on: bool, message: fn(bool) -> Message| {
        widgets::switch_row(theme, pace, dict.t(label), Some(dict.t(about)), on, message)
    };

    let leagues = league_options(dict, &state.leagues, &price.league);
    let selected = leagues.iter().find(|option| option.value == price.league).cloned();
    let league = widgets::setting_row(
        theme,
        dict.t("set.price.league"),
        Some(league_note(dict, &state.leagues)),
        row![
            widgets::select(theme, leagues, selected, |choice: Choice<String>| Message::SetLeague(choice.value)),
            widgets::tool(
                theme,
                Icon::Reset,
                tk::TEXT_2,
                dict.t("set.price.league.reload"),
                (state.leagues != LeagueList::Loading).then_some(Message::LoadLeagues),
            ),
        ]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center),
    );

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

    let core = widgets::setting_row(
        theme,
        dict.t("set.price.core"),
        // O "Divine" do texto do app em Electron é nome do jogo: aqui ele sai no idioma do jogo, com o nome oficial.
        Some(dict.tp("set.price.core.game", &[("divine", &currency_name("Divine Orb"))])),
        choices(
            theme,
            pace,
            340.0,
            vec![
                (currency_name("Exalted Orb"), CoreCurrency::Exalted),
                (currency_name("Chaos Orb"), CoreCurrency::Chaos),
            ],
            price.core_currency,
            Message::SetCoreCurrency,
        ),
    );

    let settings = super::group(
        theme,
        dict.t("set.group.price"),
        vec![
            switch("set.price.enable", "set.price.enable.d", price.enabled, Message::SetPrice),
            league,
            listing,
            range,
            core,
            switch("set.price.seller", "set.price.seller.d", price.show_seller, Message::SetShowSeller),
        ],
    );
    let keys = super::group(
        theme,
        dict.t("set.price.keys"),
        vec![
            hotkeys::key_row(scene, "priceCheck", dict.t("set.price.key1")),
            super::note(theme, dict.t("set.price.key1.d"), tk::MUTED),
            hotkeys::key_row(scene, "priceLocked", dict.t("set.price.key2")),
            super::note(theme, dict.t("set.price.key2.d"), tk::MUTED),
        ],
    );
    super::sheet(
        theme,
        vec![super::head(scene, Section::Price), settings.into(), Column::new().push(keys).width(Length::Fill).into()],
    )
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::super::{Action, State};
    use super::*;
    use gde_core::config::GameNames;
    use gde_core::UiLang;
    use gde_net::{League, Leagues, NetError, NetErrorKind};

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

    #[test]
    fn as_ligas_vem_da_rede_e_a_gravada_nunca_some() {
        let dict = Dictionary::new(UiLang::PtBr);
        let sem_rede = league_options(dict, &LeagueList::Failed(None), "Rise of the Abyssal");
        assert_eq!(sem_rede.iter().map(|o| o.value.as_str()).collect::<Vec<_>>(), vec!["", "Rise of the Abyssal"]);

        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::LoadLeagues, &mut config), Action::LoadLeagues);
        assert_eq!(tela.update(Message::LoadLeagues, &mut config), Action::None, "um pedido de cada vez");
        let ligas = Leagues {
            list: vec![League { id: "Standard".into(), text: "Standard".into() }, League { id: "Dawn".into(), text: "Dawn".into() }],
            suggested: "Dawn".into(),
        };
        tela.update(Message::Leagues(Some(Ok(ligas))), &mut config);
        let com_rede = league_options(dict, &tela.leagues, "");
        assert_eq!(com_rede.len(), 3);

        tela.update(Message::Leagues(Some(Err(NetError::retry_in(NetErrorKind::RateLimited, 7)))), &mut config);
        assert!(matches!(tela.leagues, LeagueList::Failed(Some(_))));
        // Depois de um erro dá para pedir de novo.
        assert_eq!(tela.update(Message::LoadLeagues, &mut config), Action::LoadLeagues);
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
                "set.price.league.auto", "set.price.league.loading", "set.price.league.fail", "set.price.league.reload",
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

    /// O erro da lista de ligas traz o número: a resposta fora do comum mostrava "({code})".
    #[test]
    fn o_erro_da_lista_de_ligas_mostra_o_codigo() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let nota = league_note(dict, &LeagueList::Failed(Some(NetError::new(NetErrorKind::Status(502)))));
            assert!(nota.contains("502") && !nota.contains('{'), "{nota}");
            let espera = league_note(dict, &LeagueList::Failed(Some(NetError::retry_in(NetErrorKind::MustWait, 9))));
            assert!(espera.contains('9') && !espera.contains('{'), "{espera}");
        }
    }
}
