//! Biblioteca de buscas prontas para o vendedor (campanha). Simples de propósito: um ponto de partida para
//! quem está começando.
//!
//! Porte de `regex-library.ts`. Os trechos são os mesmos do gerador ([`crate::regex_tools`]), e cada busca
//! guarda a seleção equivalente nele, para o botão "Personalizar". O nome e a descrição vêm nos dois idiomas
//! e seguem o idioma do **jogo**, como no app em Electron.

use serde::{Deserialize, Serialize};

use crate::data::GameNames;
use crate::regex_tools::{build_vendor_regex, VendorSelection};

/// O desenho de uma busca, na biblioteca e nos menus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchIcon {
    Steps,
    Shield,
    Heart,
    Drop,
    Gem,
    Spark,
    Sword,
    Flame,
    Bolt,
    #[default]
    Bookmark,
}

impl SearchIcon {
    /// O desenho pela palavra do nome da busca (botas, resistências, vida…), nos dois idiomas. A ordem
    /// importa: "dano de gema" é arma, mas "nível de gema" é gema, e quem decide é o primeiro que casar.
    pub fn for_name(name: &str) -> Self {
        let name = name.to_lowercase();
        let any = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if any(&["bota", "boot", "moviment", "movement", "speed"]) {
            Self::Steps
        } else if any(&["resist", "armor", "armour", "armadura", "escudo", "shield", "defes"]) {
            Self::Shield
        } else if any(&["vida", "life", "heart"]) {
            Self::Heart
        } else if any(&["mana", "spirit", "espirito", "espírito"]) {
            Self::Drop
        } else if any(&["gema", "gem", "nivel", "nível", "level", "skill", "habilidade"]) {
            Self::Spark
        } else if any(&[
            "arma", "weapon", "bow", "arco", "besta", "crossbow", "sword", "espada", "dano", "damage",
        ]) {
            Self::Sword
        } else {
            Self::Bookmark
        }
    }
}

/// Em que parte da biblioteca a busca está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// Essenciais da campanha.
    Essentials,
    /// Por classe de arma.
    Class,
}

/// Uma busca pronta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryEntry {
    pub id: &'static str,
    pub section: Section,
    pub icon: SearchIcon,
    /// Nome e descrição, em português e em inglês.
    pt: (&'static str, &'static str),
    en: (&'static str, &'static str),
    /// A seleção equivalente no gerador.
    classes: &'static [&'static str],
    /// `grupo:opção`, como no gerador.
    mods: &'static [&'static str],
    /// Pede velocidade de movimento, qualquer que seja.
    pub moves: bool,
    /// Texto escrito à mão; sem ele, sai do gerador.
    text: Option<&'static str>,
}

impl LibraryEntry {
    pub const fn name(&self, names: GameNames) -> &'static str {
        match names {
            GameNames::Pt => self.pt.0,
            GameNames::En => self.en.0,
        }
    }

    pub const fn about(&self, names: GameNames) -> &'static str {
        match names {
            GameNames::Pt => self.pt.1,
            GameNames::En => self.en.1,
        }
    }

    /// A seleção que o gerador abre em "Personalizar". Quem pede movimento começa em 10%.
    pub fn selection(&self) -> VendorSelection {
        VendorSelection {
            classes: self.classes.iter().map(|id| (*id).to_owned()).collect(),
            options: self.mods.iter().map(|id| (*id).to_owned()).collect(),
            move_speed: if self.moves { 10 } else { 0 },
            ..VendorSelection::default()
        }
    }

    /// O texto que vai para o jogo.
    pub fn text(&self) -> String {
        match self.text {
            Some(text) => text.to_owned(),
            None => build_vendor_regex(&VendorSelection {
                move_speed: i64::from(self.moves),
                ..self.selection()
            })
            .text,
        }
    }
}

/// Arma de ataque: dano físico/elemental adicional, dano físico aumentado, velocidade e +nível.
const ATTACK: &[&str] = &["damage:flatphys", "damage:flatele", "damage:incphys", "speed:aspd", "skills:anyskill"];
const ATTACK_PT: &str = "Dano físico e elemental adicional, dano físico, vel. de ataque e +nível de habilidades.";
const ATTACK_EN: &str = "Added physical and elemental damage, physical damage, attack speed and +level of skills.";
/// Arma de magia: dano mágico, velocidade de conjuração e +nível.
const SPELL: &[&str] = &["damage:spelldmg", "speed:cspd", "skills:anyskill"];
const SPELL_PT: &str = "Dano mágico, vel. de conjuração e +nível de habilidades.";
const SPELL_EN: &str = "Spell damage, cast speed and +level of skills.";

const fn essential(
    id: &'static str,
    icon: SearchIcon,
    pt: (&'static str, &'static str),
    en: (&'static str, &'static str),
    mods: &'static [&'static str],
    text: Option<&'static str>,
) -> LibraryEntry {
    LibraryEntry { id, section: Section::Essentials, icon, pt, en, classes: &[], mods, moves: false, text }
}

const fn attack(
    id: &'static str,
    classes: &'static [&'static str],
    pt: &'static str,
    en: &'static str,
) -> LibraryEntry {
    LibraryEntry {
        id,
        section: Section::Class,
        icon: SearchIcon::Sword,
        pt: (pt, ATTACK_PT),
        en: (en, ATTACK_EN),
        classes,
        mods: ATTACK,
        moves: false,
        text: None,
    }
}

const fn spell(
    id: &'static str,
    classes: &'static [&'static str],
    pt: &'static str,
    en: &'static str,
) -> LibraryEntry {
    LibraryEntry {
        icon: SearchIcon::Spark,
        pt: (pt, SPELL_PT),
        en: (en, SPELL_EN),
        mods: SPELL,
        ..attack(id, classes, pt, en)
    }
}

/// As buscas, na ordem do app em Electron.
pub const REGEX_LIBRARY: &[LibraryEntry] = &[
    LibraryEntry {
        id: "lib-ms",
        section: Section::Essentials,
        icon: SearchIcon::Steps,
        pt: ("Botas com velocidade de movimento", "Botas com movement speed."),
        en: ("Boots with movement speed", "Boots with movement speed."),
        classes: &["boots"],
        mods: &[],
        moves: true,
        text: Some("\"s: boo\" \"movement speed\""),
    },
    essential(
        "lib-res",
        SearchIcon::Shield,
        ("Resistências elementais", "Resistência a dano de fogo, de frio, elétrico ou a todas as elementais."),
        ("Elemental resistances", "Fire, cold, lightning or all resistances."),
        &["res:fire", "res:cold", "res:light", "res:allres"],
        Some("\"(fire|cold|lightning) res|all elemental res\""),
    ),
    essential(
        "lib-chaosres",
        SearchIcon::Shield,
        ("Resistência a caos", "Equipamentos com resistência a caos."),
        ("Chaos resistance", "Gear with chaos resistance."),
        &["res:chaos"],
        None,
    ),
    essential(
        "lib-life",
        SearchIcon::Heart,
        ("Vida máxima", "Equipamentos com vida máxima."),
        ("Maximum life", "Gear with maximum life."),
        &["defmods:life"],
        Some("\"to maximum life\""),
    ),
    essential(
        "lib-adds",
        SearchIcon::Flame,
        (
            "Dano físico e elemental adicional",
            "Adds Physical Damage ou Adds Elemental Damage (armas, anéis, luvas).",
        ),
        (
            "Adds physical and elemental damage",
            "Adds Physical Damage or Adds Elemental Damage (weapons, rings, gloves).",
        ),
        &["damage:flatphys", "damage:flatele"],
        None,
    ),
    essential(
        "lib-aspd",
        SearchIcon::Bolt,
        ("Velocidade de ataque", "Equipamentos com velocidade de ataque."),
        ("Attack speed", "Gear with attack speed."),
        &["speed:aspd"],
        None,
    ),
    essential(
        "lib-cspd",
        SearchIcon::Bolt,
        ("Velocidade de conjuração", "Equipamentos com velocidade de conjuração."),
        ("Cast speed", "Gear with cast speed."),
        &["speed:cspd"],
        None,
    ),
    essential(
        "lib-gems",
        SearchIcon::Gem,
        ("+ nível de habilidades", "Qualquer \"+# to Level of all ... Skills\"."),
        ("+ level of skills", "Any \"+# to Level of all ... Skills\"."),
        &["skills:anyskill"],
        None,
    ),
    essential(
        "lib-spellskills",
        SearchIcon::Spark,
        ("+ nível de habilidades de magia", "\"+# to Level of all Spell Skills\" e das habilidades de magia por elemento."),
        ("+ level of spell skills", "\"+# to Level of all Spell Skills\" and per-element spell skills."),
        &["skills:spell", "skills:fire", "skills:cold", "skills:light", "skills:chaos", "skills:phys"],
        None,
    ),
    attack("lib-bow", &["bows"], "Arco (Bow)", "Bow"),
    attack("lib-crossbow", &["crossbows"], "Besta (Crossbow)", "Crossbow"),
    attack("lib-dagger", &["daggers"], "Adaga (Dagger)", "Dagger"),
    attack("lib-sword1", &["swords1"], "Espada de uma mão (Sword)", "One Hand Sword"),
    attack("lib-sword2", &["swords2"], "Espada de duas mãos (Two Hand Sword)", "Two Hand Sword"),
    attack("lib-axe1", &["axes1"], "Machado de uma mão (Axe)", "One Hand Axe"),
    attack("lib-axe2", &["axes2"], "Machado de duas mãos (Two Hand Axe)", "Two Hand Axe"),
    attack("lib-mace", &["maces1"], "Maça (Mace)", "One Hand Mace"),
    attack("lib-mace2", &["maces2"], "Maça de duas mãos (Two Hand Mace)", "Two Hand Mace"),
    attack("lib-qstaff", &["qstaves"], "Bastão (Quarterstaff)", "Quarterstaff"),
    attack("lib-spear", &["spears"], "Lança (Spear)", "Spear"),
    attack("lib-claw", &["claws"], "Garra (Claw)", "Claw"),
    attack("lib-flail", &["flails"], "Mangual (Flail)", "Flail"),
    attack("lib-talisman", &["talismans"], "Talismã (Talisman)", "Talisman"),
    attack("lib-trap", &["traps"], "Armadilha (Trap)", "Trap"),
    spell("lib-wand", &["wands"], "Varinha (Wand)", "Wand"),
    spell("lib-staff", &["staves"], "Cajado (Staff)", "Staff"),
    LibraryEntry {
        pt: ("Cetro (Sceptre)", "Spirit, bônus de lacaios e +nível de habilidades."),
        en: ("Sceptre", "Spirit, minion bonuses and +level of skills."),
        mods: &["defmods:spirit", "skills:minion", "skills:anyskill"],
        ..spell("lib-sceptre", &["sceptres"], "", "")
    },
    LibraryEntry {
        icon: SearchIcon::Shield,
        pt: ("Foco (Focus)", "Escudo de energia, dano mágico, vel. de conjuração e +nível de habilidades."),
        en: ("Focus", "Energy shield, spell damage, cast speed and +level of skills."),
        mods: &["defmods:esmod", "damage:spelldmg", "speed:cspd", "skills:anyskill"],
        ..spell("lib-focus", &["foci"], "", "")
    },
];

/// A busca da biblioteca com este id.
pub fn library_entry(id: &str) -> Option<&'static LibraryEntry> {
    REGEX_LIBRARY.iter().find(|entry| entry.id == id)
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::regex_tools::{SEARCH_LIMIT, VENDOR_CLASSES, VENDOR_GROUPS};

    #[test]
    fn sao_as_vinte_e_oito_do_app_atual_com_ids_proprios() {
        assert_eq!(REGEX_LIBRARY.len(), 28);
        let mut ids: Vec<_> = REGEX_LIBRARY.iter().map(|entry| entry.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 28);
        let essenciais = REGEX_LIBRARY.iter().filter(|e| e.section == Section::Essentials).count();
        assert_eq!(essenciais, 9);
    }

    /// Toda busca cabe no campo do jogo e não tem cara de vazia, nos dois idiomas.
    #[test]
    fn toda_busca_cabe_no_campo_e_tem_nome_nos_dois_idiomas() {
        for entry in REGEX_LIBRARY {
            let text = entry.text();
            assert!(text.len() <= SEARCH_LIMIT, "{}: {}", entry.id, text.len());
            assert!(text.starts_with('"') && text.ends_with('"'), "{}: {text}", entry.id);
            for names in [GameNames::Pt, GameNames::En] {
                assert!(!entry.name(names).is_empty() && !entry.about(names).is_empty(), "{}", entry.id);
            }
        }
    }

    /// "Personalizar" abre o gerador com opções que existem nele.
    #[test]
    fn toda_selecao_existe_no_gerador() {
        for entry in REGEX_LIBRARY {
            let sel = entry.selection();
            for class in &sel.classes {
                assert!(
                    VENDOR_CLASSES.iter().flat_map(|g| g.options).any(|o| o.id == class),
                    "{}: {class}",
                    entry.id
                );
            }
            for key in &sel.options {
                assert!(
                    VENDOR_GROUPS.iter().any(|g| g.options.iter().any(|o| format!("{}:{}", g.id, o.id) == *key)),
                    "{}: {key}",
                    entry.id
                );
            }
        }
    }

    /// As escritas à mão e as que saem do gerador, conferidas com o que o app em Electron produz.
    #[test]
    fn os_textos_sao_os_do_app_atual() {
        let text = |id| library_entry(id).unwrap().text();
        assert_eq!(text("lib-ms"), "\"s: boo\" \"movement speed\"");
        assert_eq!(text("lib-chaosres"), "\"os res\"");
        assert_eq!(text("lib-life"), "\"to maximum life\"");
        assert_eq!(text("lib-bow"), "\"s: bow\" \"adds.*phy|adds.*(fi|co|li)|d phy|ck sp|^\\+.*ills$\"");
        // Desde a 1.0 do jogo o dano mágico da varinha é "more Spell Damage": o padrão acha os dois (o app em Electron
        // escreve só o "d spell d", do "increased").
        assert_eq!(text("lib-wand"), "\"s: wa\" \"(d|e) spell d|st sp|^\\+.*ills$\"");
        assert_eq!(text("lib-sceptre"), "\"s: sc\" \"o spi|^\\+.*ills$|^\\+.*ion sk.*ls$\"");
        assert_eq!(library_entry("nao-existe"), None);
    }

    #[test]
    fn personalizar_a_das_botas_comeca_em_dez_por_cento() {
        let sel = library_entry("lib-ms").unwrap().selection();
        assert_eq!(sel.move_speed, 10);
        assert!(sel.classes.contains("boots"));
        assert_eq!(library_entry("lib-life").unwrap().selection().move_speed, 0);
    }

    #[test]
    fn o_desenho_sai_do_nome_nos_dois_idiomas() {
        for (nome, icone) in [
            ("Botas com velocidade de movimento", SearchIcon::Steps),
            ("Boots with movement speed", SearchIcon::Steps),
            ("Resistências elementais", SearchIcon::Shield),
            ("ARMOUR base", SearchIcon::Shield),
            ("Vida máxima", SearchIcon::Heart),
            ("Espírito", SearchIcon::Drop),
            ("+ nível de gemas", SearchIcon::Spark),
            ("Crossbow", SearchIcon::Sword),
            ("qualquer coisa", SearchIcon::Bookmark),
            ("", SearchIcon::Bookmark),
        ] {
            assert_eq!(SearchIcon::for_name(nome), icone, "{nome}");
        }
    }
}
