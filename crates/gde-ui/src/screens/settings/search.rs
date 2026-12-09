//! A busca das Configurações (Ctrl+F; a ideia veio do `upstream`, MIT, reescrita aqui).
//!
//! O app em Electron do `upstream` vasculha a página desenhada. No iced não há página para vasculhar, então a busca tem
//! um índice: cada linha com a seção, o grupo, o rótulo e a explicação, pelas chaves do dicionário. Procura no idioma da
//! interface, sem diferença de maiúscula e de acento, com todas as palavras. O resultado leva à seção da linha.
//!
//! **Linha nova numa seção entra aqui também**: um teste cobra que toda chave do índice existe nos dois idiomas, e
//! outro que toda seção tem o que achar.

use gde_core::hotkeys::{self as keys, Group};
use gde_core::maps::profiles::fold;
use gde_core::Dictionary;

use super::Section;

/// Uma linha das Configurações, pelas chaves do dicionário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Entry {
    pub section: Section,
    /// O título do grupo da linha. `None` = a linha está solta na seção.
    pub group: Option<&'static str>,
    pub label: &'static str,
    /// A explicação embaixo do rótulo.
    pub about: Option<&'static str>,
}

const fn linha(section: Section, group: Option<&'static str>, label: &'static str, about: Option<&'static str>) -> Entry {
    Entry { section, group, label, about }
}

use Section::{About, Campaign, Game, General, Hotkeys, Items, Overlays, Pob, Price, Regex, Tools};

/// As linhas de cada seção, na ordem da tela. Os atalhos vêm da lista do `gde-core` ([`entries`]); as teclas que as
/// seções de função mostram só para ver não entram (a busca leva aos Atalhos, onde elas mudam).
const FIXED: [Entry; 51] = [
    // Geral
    linha(General, Some("set.group.lang"), "set.uiLang", None),
    linha(General, Some("set.group.lang"), "set.gameLang", Some("set.gameLang.d")),
    linha(General, Some("set.group.screen"), "set.appScale", Some("set.appScale.d")),
    linha(General, Some("set.group.screen"), "set.motion", Some("set.motion.d")),
    linha(General, Some("set.group.window"), "set.tray", Some("set.tray.d")),
    linha(General, Some("set.group.window"), "set.esc", Some("set.esc.linux")),
    // Jogo
    linha(Game, Some("set.group.league"), "set.price.league", Some("set.league.d")),
    linha(Game, Some("set.group.log"), "set.log", None),
    linha(Game, Some("set.group.log"), "set.log.auto", Some("set.log.auto.d")),
    linha(Game, Some("set.group.log"), "set.log.where", Some("set.log.where.d")),
    linha(Game, Some("set.group.match"), "set.character", Some("set.character.d")),
    linha(Game, Some("set.group.match"), "set.gameTitle", Some("set.gameTitle.d")),
    // Atalhos (o modo; os campos vêm depois)
    linha(Hotkeys, Some("set.hk.mode"), "set.hk.mode.pick", None),
    // Por cima do jogo
    linha(Overlays, Some("set.group.ovAll"), "set.ovScale", Some("set.ovScale.d")),
    linha(Overlays, Some("set.group.ovList"), "set.ov.alarm", Some("set.ov.alarm.d")),
    // Campanha
    linha(Campaign, Some("settings.guide"), "settings.leagueStart", Some("fs.leagueStart.d")),
    linha(Campaign, Some("settings.guide"), "settings.showOptionals", Some("fs.showOptionals.d")),
    linha(Campaign, Some("settings.guide"), "settings.autoAdvance", Some("fs.autoAdvance.d")),
    linha(Campaign, Some("settings.timer"), "settings.timerEnabled", None),
    linha(Campaign, Some("settings.timer"), "settings.autoStart", Some("fs.autoStart.d")),
    linha(Campaign, Some("settings.timer"), "settings.pauseFocus", None),
    linha(Campaign, Some("settings.timer"), "settings.pauseAfk", None),
    linha(Campaign, Some("settings.timer"), "settings.afkSeconds", None),
    linha(Campaign, Some("settings.timer"), "settings.pauseHideout", None),
    linha(Campaign, Some("settings.hud"), "settings.hudEnabled", Some("fs.hud.d")),
    linha(Campaign, Some("settings.hud"), "settings.hudOnlyGame", None),
    linha(Campaign, Some("settings.hud"), "settings.hudCampaignOnly", Some("fs.hudCampaignOnly.d")),
    linha(Campaign, Some("settings.hud"), "settings.hudTimers", None),
    linha(Campaign, Some("settings.hud"), "settings.hudOpacity", Some("set.hudOpacity.d")),
    linha(Campaign, Some("settings.hud"), "fs.hudPos", Some("fs.hudPos.d")),
    // Regex
    linha(Regex, Some("settings.quick"), "settings.quickFavs", Some("fs.quickFavs.d")),
    linha(Regex, Some("settings.quick"), "settings.quickClose", None),
    linha(Regex, Some("settings.quick"), "settings.quickRemember", None),
    linha(Regex, Some("settings.quick"), "fs.quickPaste", Some("fs.quickPaste.d")),
    // Itens e waystones
    linha(Items, Some("set.ov.itemPopup"), "settings.itemInfoEnabled", Some("fs.itemInfo.d")),
    linha(Items, Some("set.ov.itemPopup"), "settings.omnikeyEnabled", Some("fs.omnikey.d")),
    linha(Items, Some("set.ov.wayPopup"), "map.enabled", Some("set.ov.map.d")),
    linha(Items, Some("set.ov.wayPopup"), "map.compact", Some("map.compact.d")),
    linha(Items, Some("set.ov.wayPopup"), "map.hideNeutral", None),
    linha(Items, Some("set.ov.wayPopup"), "map.reset", Some("map.reset.d")),
    // PoB2
    linha(Pob, Some("set.pob.group"), "pob.folder.title", Some("pob.folder.hint")),
    // Preço e trade
    linha(Price, Some("set.group.price"), "set.price.enable", Some("set.price.enable.d")),
    linha(Price, Some("set.group.price"), "set.price.listing", Some("set.price.listing.d")),
    linha(Price, Some("set.group.price"), "set.price.range", Some("set.price.range.d")),
    linha(Price, Some("set.group.price"), "set.price.core", Some("set.price.core.d")),
    linha(Price, Some("set.group.price"), "set.price.seller", Some("set.price.seller.d")),
    linha(Price, Some("set.group.league"), "set.price.league", Some("set.league.here")),
    // Ferramentas
    linha(Tools, Some("tools.tab.alarm"), "tools.sound", Some("set.tools.sound.d")),
    linha(Tools, Some("tools.tab.alarm"), "set.tools.volume", None),
    linha(Tools, Some("tools.tab.alarm"), "tools.overlay", Some("tools.overlayHint")),
    // Sobre
    linha(About, Some("set.updates"), "set.upd.auto", Some("set.upd.auto.d")),
];

/// O índice inteiro: cada seção (o nome e o subtítulo), as linhas fixas e um campo por atalho.
pub(super) fn entries() -> Vec<Entry> {
    let sections = Section::READY.iter().map(|section| linha(*section, None, section.label_key(), Some(section.sub_key())));
    let hotkeys = Group::ALL.into_iter().flat_map(|group| {
        keys::fields_of(group).map(move |field| linha(Hotkeys, Some(group.label_key()), field.label_key, None))
    });
    let mut all: Vec<Entry> = sections.chain(FIXED).chain(hotkeys).collect();
    // Na ordem das seções; dentro de cada uma, a da tela.
    all.sort_by_key(|entry| Section::READY.iter().position(|section| *section == entry.section));
    all
}
/// Um resultado, já em texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Hit {
    pub section: Section,
    /// "Seção › Grupo", o caminho até a linha. `None` = a linha é a própria seção.
    pub path: Option<String>,
    pub label: String,
    pub about: Option<String>,
}

/// As linhas que têm todas as palavras da busca (no caminho, no rótulo ou na explicação). As que acham no rótulo vêm
/// primeiro; dentro de cada parte, a ordem das seções.
pub(super) fn find(query: &str, dict: Dictionary) -> Vec<Hit> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let has_all = |text: &str| {
        let text = fold(text);
        words.iter().all(|word| text.contains(word.as_str()))
    };
    let mut hits: Vec<(bool, Hit)> = entries()
        .into_iter()
        .filter_map(|entry| {
            let section = dict.t(entry.section.label_key());
            let label = dict.t(entry.label);
            let about = entry.about.map(|key| dict.t(key));
            let path = match entry.group {
                _ if entry.label == entry.section.label_key() => None,
                Some(group) => Some(format!("{section} › {}", dict.t(group))),
                None => Some(section),
            };
            let all = format!("{} {label} {}", path.as_deref().unwrap_or_default(), about.as_deref().unwrap_or_default());
            has_all(&all).then(|| (has_all(&label), Hit { section: entry.section, path, label, about }))
        })
        .collect();
    hits.sort_by_key(|(in_label, _)| !in_label);
    hits.into_iter().map(|(_, hit)| hit).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use gde_core::UiLang;

    #[test]
    fn toda_chave_do_indice_existe_nos_dois_idiomas_e_toda_secao_tem_linhas() {
        for lang in [UiLang::PtBr, UiLang::En] {
            let dict = Dictionary::new(lang);
            for entry in entries() {
                for key in [Some(entry.label), entry.group, entry.about].into_iter().flatten() {
                    assert!(dict.has(key), "{key} ({lang:?})");
                }
            }
        }
        for section in Section::READY {
            assert!(entries().iter().any(|entry| entry.section == section), "{section:?}");
        }
        assert_eq!(entries().iter().filter(|entry| entry.section == Hotkeys).count(), 2 + keys::FIELDS.len());
    }

    #[test]
    fn acha_sem_acento_com_todas_as_palavras_e_nos_dois_idiomas() {
        let pt = Dictionary::new(UiLang::PtBr);
        let en = Dictionary::new(UiLang::En);
        assert!(find("", pt).is_empty());
        assert!(find("   ", pt).is_empty());
        assert!(find("palavra que nao existe", pt).is_empty());

        let bandeja = find("BANDEJA", pt);
        assert!(bandeja.iter().any(|hit| hit.section == General && hit.label == pt.t("set.tray")), "{bandeja:?}");
        // Sem acento acha o que tem acento.
        let idioma = find("idioma do aplicativo", pt);
        assert_eq!(idioma.first().map(|hit| hit.label.clone()), Some(pt.t("set.uiLang")));
        assert!(find("trade", pt).iter().any(|hit| hit.section == Price && hit.path.is_none()), "o nome da seção também conta");
        // A liga mora em Jogo, e o Preço diz onde ela está.
        let liga = find("liga", pt);
        assert!(liga.iter().any(|hit| hit.section == Game) && liga.iter().any(|hit| hit.section == Price), "{liga:?}");
        // O que era subaba das outras abas agora se acha aqui.
        assert!(find("omnikey", pt).iter().any(|hit| hit.section == Items));
        assert!(find("cronometro", pt).iter().any(|hit| hit.section == Campaign));
        assert!(find("favoritas", pt).iter().any(|hit| hit.section == Regex));
        assert!(find("volume", pt).iter().any(|hit| hit.section == Tools));

        // Todas as palavras: o atalho de preço está nos Atalhos e no Preço.
        let preco = find("atalho preço", pt);
        assert!(preco.iter().all(|hit| matches!(hit.section, Hotkeys | Price)), "{preco:?}");

        let tray = find("tray", en);
        assert!(tray.iter().any(|hit| hit.section == General), "{tray:?}");
        let character = find("character", en);
        assert_eq!(character.first().map(|hit| hit.section), Some(Game), "{character:?}");
    }

    #[test]
    fn o_rotulo_vem_antes_da_explicacao() {
        let pt = Dictionary::new(UiLang::PtBr);
        let hits = find("hud", pt);
        let first_about_only = hits.iter().position(|hit| !fold(&hit.label).contains("hud"));
        let last_label = hits.iter().rposition(|hit| fold(&hit.label).contains("hud"));
        if let (Some(about), Some(label)) = (first_about_only, last_label) {
            assert!(label < about, "{hits:?}");
        }
        assert!(hits.iter().any(|hit| hit.label == pt.t("settings.hudEnabled")));
    }
}
