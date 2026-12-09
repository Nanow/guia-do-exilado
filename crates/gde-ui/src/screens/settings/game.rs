//! Jogo: a liga em que o jogador joga, o `Client.txt` que o Guia lê, o personagem acompanhado e o título da janela do
//! jogo.
//!
//! A liga (`price.league`) morava no Preço até 09/12/2026; veio para cá porque vale também para a Economia, a busca de
//! waystones e a busca de upgrade. As ligas vêm do site de trade (`gde-net`), pedidas na primeira vez que a seção abre e
//! no botão de atualizar. Sem rede, a lista fica só com "Automática" e a liga já gravada — o ajuste nunca some por falta
//! de conexão.
//!
//! No app em Electron o arquivo se escolhe numa janela do sistema. Aqui a lista traz os `Client.txt` que o Guia achou
//! (bibliotecas Steam e prefixo Proton, como na detecção automática) e um campo aceita o caminho escrito ou colado:
//! o porte não tem diálogo de arquivo, e uma dependência nova só para isso não se paga.
//!
//! O campo aceita a pasta onde o jogo foi instalado, e não só o arquivo, e aparece sozinho quando a busca não acha
//! nada, mesmo com a detecção automática ligada: é onde o jogador diz onde o jogo está.

use std::path::Path;

use iced::widget::{column, row, Column};
use iced::{Alignment, Element, Length};

use gde_core::Dictionary;
use gde_platform::LogStatus;

use super::price::Choice;
use super::{LeagueList, Message, Scene, Section};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, DotState, Icon};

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

/// O texto embaixo do nome da liga: carregando, o erro da rede, ou para que ela serve.
fn league_note(dict: Dictionary, list: &LeagueList) -> String {
    match list {
        LeagueList::Loading => dict.t("set.price.league.loading"),
        LeagueList::Failed(Some(err)) => crate::net_text::error_text(dict, err),
        LeagueList::Failed(None) => dict.t("set.price.league.fail"),
        LeagueList::Idle | LeagueList::Ready(_) => dict.t("set.league.d"),
    }
}

/// O nome da liga gravada, para quem mostra sem a lista (o Preço): a gravada, ou "Automática".
pub(super) fn league_name(dict: Dictionary, saved: &str) -> String {
    if saved.is_empty() {
        dict.t("set.price.league.auto")
    } else {
        saved.to_owned()
    }
}

/// O fim do caminho, sem a pasta do jogador (como o `shortPath` do app em Electron): as três últimas partes.
pub(super) fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    if parts.len() > 3 {
        format!("…/{}", parts[parts.len() - 3..].join("/"))
    } else {
        path.to_owned()
    }
}

/// Um caminho escolhido na lista: mostra o fim, grava o caminho inteiro.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LogChoice {
    path: String,
}

impl std::fmt::Display for LogChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&short_path(&self.path))
    }
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, facts, state } = scene;
    let say = |content: String, size: Fs, color| super::say(theme, content, size, color);

    // ── o arquivo em uso, com o estado da leitura ──
    let (dot, status) = match facts.log_status {
        LogStatus::Ok => (DotState::On, "set.log.ok"),
        _ => (DotState::Bad, "set.log.bad"),
    };
    let in_use = facts.log_file.map(Path::to_string_lossy);
    let file_line = match &in_use {
        Some(path) => short_path(path),
        None => dict.t("set.log.none"),
    };
    let current = widgets::setting_row(
        theme,
        dict.t("set.log"),
        Some(file_line),
        row![
            widgets::status_dot(theme, pace, dot),
            say(dict.t(status), Fs::Sm, tk::TEXT_2),
            widgets::tool(theme, widgets::Icon::Reset, tk::TEXT_2, dict.t("set.log.reload"), Some(Message::ReloadLog)),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center),
    );

    // ── automático ou fixo ──
    let auto = config.log.file.is_none() && !state.manual_log;
    let fixed_to = in_use
        .as_ref()
        .map(|path| path.to_string())
        .or_else(|| state.logs.as_ref().and_then(|logs| logs.first()).map(|log| log.file.to_string_lossy().into_owned()));
    let auto_switch = widgets::switch_row(
        theme,
        pace,
        dict.t("set.log.auto"),
        Some(dict.t("set.log.auto.d")),
        auto,
        move |on| match (on, fixed_to.clone()) {
            (true, _) => Message::SetLogFile(None),
            // Desligar fixa o arquivo em uso (ou o mais recente achado), como no app em Electron.
            (false, Some(path)) => Message::SetLogFile(Some(path)),
            (false, None) => Message::ManualLog,
        },
    );
    let mut log = vec![current, auto_switch];
    // Sem arquivo achado, o campo aparece mesmo no automático: é ali que se diz onde o jogo foi instalado.
    let lost = in_use.is_none();
    if !auto || lost {
        let chosen = config.log.file.clone().unwrap_or_default();
        let mut options: Vec<LogChoice> = state
            .logs
            .iter()
            .flatten()
            .map(|log| LogChoice { path: log.file.to_string_lossy().into_owned() })
            .collect();
        if !chosen.is_empty() && !options.iter().any(|option| option.path == chosen) {
            options.push(LogChoice { path: chosen.clone() });
        }
        let selected = options.iter().find(|option| option.path == chosen).cloned();
        let draft = state.log_path.clone().unwrap_or_else(|| chosen.clone());
        let changed = state.log_path.as_ref().is_some_and(|path| path.trim() != chosen && !path.trim().is_empty());
        let mut pick = Column::new().spacing(theme.px(8.0));
        if !options.is_empty() {
            pick = pick.push(widgets::select(theme, options, selected, |choice: LogChoice| Message::SetLogFile(Some(choice.path))));
        }
        // O exemplo do campo tem a cara do caminho de cada sistema.
        let placeholder = if cfg!(target_os = "windows") { "set.log.path.ph.win" } else { "set.log.path.ph" };
        pick = pick.push(
            row![
                widgets::field(theme, &dict.t(placeholder), &draft, Message::LogDraft)
                    .on_submit(Message::CommitLog)
                    .width(Length::Fill),
                widgets::small_btn_maybe(theme, dict.t("tools.save"), changed.then_some(Message::CommitLog), true),
            ]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center),
        );
        if state.log_missing {
            pick = pick.push(say(dict.t("set.log.path.missing"), Fs::Sm, tk::DANGER));
        }
        let (label, about) = if lost { ("set.log.where", "set.log.where.d") } else { ("set.log.file", "set.log.path.d") };
        log.push(widgets::setting_row(theme, dict.t(label), Some(dict.t(about)), pick.width(Length::Fixed(theme.px(380.0)))));
    }

    // ── personagem e título da janela ──
    let text_row = |label: &str, about: &str, placeholder: &str, saved: &str, draft: Option<&String>, on_input: fn(String) -> Message, commit: Message| {
        let value = draft.cloned().unwrap_or_else(|| saved.to_owned());
        let changed = draft.is_some_and(|text| text.trim() != saved);
        widgets::setting_row(
            theme,
            dict.t(label),
            Some(dict.t(about)),
            row![
                widgets::field(theme, &dict.t(placeholder), &value, on_input)
                    .on_submit(commit.clone())
                    .width(Length::Fixed(theme.px(240.0))),
                widgets::small_btn_maybe(theme, dict.t("tools.save"), changed.then_some(commit), true),
            ]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center),
        )
    };
    let character = text_row(
        "set.character",
        "set.character.d",
        "set.character.ph",
        &config.log.character,
        state.character.as_ref(),
        Message::CharacterDraft,
        Message::CommitCharacter,
    );
    let title = text_row(
        "set.gameTitle",
        "set.gameTitle.d",
        "set.gameTitle.ph",
        config.window.game_title.as_deref().unwrap_or_default(),
        state.title.as_ref(),
        Message::TitleDraft,
        Message::CommitTitle,
    );

    // ── a liga ──
    let saved = &config.price.league;
    let leagues = league_options(dict, &state.leagues, saved);
    let selected = leagues.iter().find(|option| &option.value == saved).cloned();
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
    let league = super::group(theme, dict.t("set.group.league"), vec![league]);

    let log = super::group(theme, dict.t("set.group.log"), log);
    let who = super::group(theme, dict.t("set.group.match"), vec![character, title]);
    let notes = super::note(theme, dict.t("set.game.note"), tk::MUTED);
    super::sheet(
        theme,
        vec![super::head(scene, Section::Game), league.into(), log.into(), who.into(), column![notes].into()],
    )
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::super::{Action, State};
    use super::*;
    use gde_core::{Dictionary, UiLang};

    #[test]
    fn o_caminho_mostra_so_o_fim() {
        assert_eq!(
            short_path("/home/alguem/.local/share/Steam/steamapps/common/Path of Exile 2/logs/Client.txt"),
            "…/Path of Exile 2/logs/Client.txt"
        );
        assert_eq!(short_path("logs/Client.txt"), "logs/Client.txt");
    }

    /// Personagem e título só vão para a config com Enter ou "Salvar": cada letra não regrava o arquivo.
    #[test]
    fn os_campos_de_texto_so_gravam_ao_confirmar() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::CharacterDraft("  Exilada ".into()), &mut config), Action::None);
        assert_eq!(config.log.character, "");
        assert_eq!(tela.update(Message::CommitCharacter, &mut config), Action::Log);
        assert_eq!(config.log.character, "Exilada");
        assert_eq!(tela.update(Message::CommitCharacter, &mut config), Action::None, "nada pendente");

        assert_eq!(tela.update(Message::TitleDraft("GeForce NOW".into()), &mut config), Action::None);
        assert_eq!(tela.update(Message::CommitTitle, &mut config), Action::GameTitle);
        assert_eq!(config.window.game_title.as_deref(), Some("GeForce NOW"));
        // Vazio volta a ser automático, sem a chave no arquivo.
        tela.update(Message::TitleDraft("   ".into()), &mut config);
        tela.update(Message::CommitTitle, &mut config);
        assert_eq!(config.window.game_title, None);
    }

    #[test]
    fn o_arquivo_do_log_fixa_e_volta_ao_automatico() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::SetLogFile(Some("/jogo/logs/Client.txt".into())), &mut config), Action::Log);
        assert_eq!(config.log.file.as_deref(), Some("/jogo/logs/Client.txt"));
        assert_eq!(tela.update(Message::SetLogFile(None), &mut config), Action::Log);
        assert_eq!(config.log.file, None);

        // Sem arquivo conhecido, desligar o automático só abre o campo.
        assert_eq!(tela.update(Message::ManualLog, &mut config), Action::None);
        assert!(tela.manual_log);
        assert_eq!(tela.update(Message::CommitLog, &mut config), Action::None, "campo vazio não grava");

        let pasta = std::env::temp_dir().join(format!("gde-teste-campo-log-{}", std::process::id()));
        let logs = pasta.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("Client.txt"), b"x").unwrap();
        tela.update(Message::LogDraft(format!(" {} ", logs.join("Client.txt").display())), &mut config);
        assert_eq!(tela.update(Message::CommitLog, &mut config), Action::Log);
        assert_eq!(config.log.file, Some(logs.join("Client.txt").to_string_lossy().into_owned()));
        assert!(!tela.manual_log);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Quando a busca não acha o jogo, o jogador diz a pasta da instalação (com as aspas do "Copiar como caminho" do
    /// Windows, se vierem), e a config grava o arquivo de dentro dela, que é o que a 0.6.0 lê no mesmo `log.file`.
    #[test]
    fn a_pasta_do_jogo_grava_o_client_txt_de_dentro() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let pasta = std::env::temp_dir().join(format!("gde-teste-pasta-jogo-{}", std::process::id()));
        let logs = pasta.join("Path of Exile 2").join("logs");
        std::fs::create_dir_all(&logs).unwrap();

        // A pasta existe, mas o jogo nunca abriu: nada é gravado e o aviso aparece, com o rascunho guardado.
        let escrito = format!("\"{}\"", pasta.join("Path of Exile 2").display());
        tela.update(Message::LogDraft(escrito.clone()), &mut config);
        assert_eq!(tela.update(Message::CommitLog, &mut config), Action::None);
        assert!(tela.log_missing);
        assert_eq!(tela.log_path.as_deref(), Some(escrito.as_str()), "o que foi escrito continua no campo");
        assert_eq!(config.log.file, None);
        // Mexer no campo tira o aviso.
        tela.update(Message::LogDraft(escrito.clone()), &mut config);
        assert!(!tela.log_missing);

        std::fs::write(logs.join("Client.txt"), b"x").unwrap();
        assert_eq!(tela.update(Message::CommitLog, &mut config), Action::Log);
        assert_eq!(config.log.file, Some(logs.join("Client.txt").to_string_lossy().into_owned()));
        assert_eq!(tela.log_path, None);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn o_aviso_da_barra_abre_a_integracao_com_o_jogo() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::ShowLog, &mut config), Action::Show);
        assert_eq!(tela.section(), Section::Game);
        assert_eq!(tela.needs(), Action::FindLogs, "a raiz pede o que a seção precisa depois de mostrar");
    }

    #[test]
    fn a_liga_grava_a_mesma_chave_de_sempre() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::SetLeague("Standard".into()), &mut config), Action::Save);
        assert_eq!(config.price.league, "Standard", "a chave da 0.6.0, `price.league`");
        let dict = Dictionary::new(UiLang::PtBr);
        assert_eq!(league_name(dict, "Standard"), "Standard");
        assert_eq!(league_name(dict, ""), dict.t("set.price.league.auto"));
    }

    #[test]
    fn as_ligas_vem_da_rede_e_a_gravada_nunca_some() {
        use gde_net::{League, Leagues, NetError, NetErrorKind};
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

    /// O erro da lista de ligas traz o número: a resposta fora do comum mostrava "({code})".
    #[test]
    fn o_erro_da_lista_de_ligas_mostra_o_codigo() {
        use gde_net::{NetError, NetErrorKind};
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let nota = league_note(dict, &LeagueList::Failed(Some(NetError::new(NetErrorKind::Status(502)))));
            assert!(nota.contains("502") && !nota.contains('{'), "{nota}");
            let espera = league_note(dict, &LeagueList::Failed(Some(NetError::retry_in(NetErrorKind::MustWait, 9))));
            assert!(espera.contains('9') && !espera.contains('{'), "{espera}");
        }
    }

    #[test]
    fn reconectar_procura_os_arquivos_de_novo() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        tela.set_logs(Vec::new());
        assert_eq!(tela.update(Message::ReloadLog, &mut config), Action::ReloadLog);
        assert_eq!(tela.update(Message::SetSection(Section::Game), &mut config), Action::FindLogs);
    }

    #[test]
    fn os_textos_da_integracao_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in [
                "set.log", "set.log.none", "set.log.ok", "set.log.bad", "set.log.reload", "set.log.auto",
                "set.log.auto.d", "set.log.file", "set.log.path.ph", "set.log.path.ph.win", "set.log.path.d",
                "set.log.path.missing", "set.log.where", "set.log.where.d", "set.character",
                "set.character.d", "set.character.ph", "set.gameTitle", "set.gameTitle.d", "set.gameTitle.ph",
                "tools.save", "set.group.log", "set.group.match", "set.game.note",
            ] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
