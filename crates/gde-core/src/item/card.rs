//! O popup de item e de waystone: o que ele mostra, para onde cada botão leva e quando ele some.
//!
//! Porte de `item-info.component.ts` e da parte de item do `main.cjs` (`looksLikeItem`,
//! `detectGameLanguage`, `openCraftOfExile` e o fim do `clipboardTickInner`). O overlay recebe a
//! [`ItemCard`] pronta, como o HUD recebe o retrato dele: aqui está toda a regra, sem janela nenhuma.

use serde::{Deserialize, Serialize};

use crate::config::{AppConfig, GameNames, Ui};
use crate::data::{GameData, GameView, NameKind};
use crate::item::{modifiers_page, parse_item, ModKind, ParsedItem};
use crate::item::lang::{is_pt_item_text, translate_item_text, PtDicts, StatMap};
use crate::maps::{self, MapModHit, RANK_COUNT};
use crate::overlay::{Point, Rect};

/// Texto maior que isto não é um item.
const MAX_TEXT: usize = 20_000;

/// Até onde o mouse pode se afastar de onde estava, em pixels, antes de o popup sumir.
const REACH: f64 = 220.0;

/// Quanto o popup fica sem o mouse em cima dele.
const LIFE_MS: u64 = 30_000;

/// E quanto fica no máximo, mesmo com o mouse em cima. No Linux a posição do mouse vem do XWayland, que
/// para de ver o mouse quando ele sai do jogo: sem isto, o popup poderia achar que ele nunca saiu.
const MAX_LIFE_MS: u64 = 120_000;

/// O texto é de um item do jogo? Em inglês ou em português.
///
/// É a primeira conferência depois de ler a área de transferência: o que não passa por aqui é esquecido
/// na hora, sem ir para lugar nenhum.
pub fn looks_like_item(text: &str) -> bool {
    let has = |label: &str| text.lines().any(|line| line.starts_with(label));
    (has("Item Class: ") && has("Rarity: ")) || (has("Classe do Item: ") && has("Raridade: "))
}

/// O item copiado diz que o jogo está em português e o jogador ainda não escolheu o idioma do jogo à mão?
/// Só liga o português: quem prefere os nomes em inglês muda nas Configurações, e isso vale para sempre.
pub fn reveals_portuguese(text: &str, ui: &Ui) -> bool {
    is_pt_item_text(text) && ui.game_names_manual != Some(true) && ui.game_names != GameNames::Pt
}

// ───────────────────────── o item copiado ─────────────────────────

/// Um item lido da área de transferência.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedItem {
    /// O texto em inglês (traduzido, se o jogo está em português): é o que o Craft of Exile importa.
    text: String,
    item: ParsedItem,
    /// Veio de um cliente em português, e os modificadores ficaram em português: a lista que os traduz é do
    /// site de trade (pelo `gde-net`).
    portuguese: bool,
}

impl CopiedItem {
    /// Lê o texto copiado. `None` quando não é um item.
    pub fn read(raw: &str, data: &GameData) -> Option<Self> {
        if raw.len() > MAX_TEXT || !looks_like_item(raw) {
            return None;
        }
        let portuguese = is_pt_item_text(raw);
        let text = if portuguese {
            // Classe, raridade, base e propriedades saem dos nomes embutidos, sem rede.
            let dicts = PtDicts::new(&data.names_reverse, StatMap::default(), Default::default());
            translate_item_text(raw, &dicts)
        } else {
            raw.to_owned()
        };
        let item = parse_item(&text)?;
        Some(Self { text, item, portuguese })
    }

    /// É um waystone?
    pub fn is_waystone(&self) -> bool {
        maps::is_map(&self.item)
    }

    /// A classe do item, em inglês (`Helmets`, `Rings`), mesmo com o jogo em português.
    pub fn item_class(&self) -> &str {
        &self.item.item_class
    }

    /// É equipamento que a build veste (arma, armadura, joia, adorno)? É o que o comparador com o PoB2 compara: frasco,
    /// patuá (o charm), gema e moeda ficam de fora, como no PoB2 (que compara frascos e patuás pelo efeito, não pela troca).
    pub fn is_equipment(&self) -> bool {
        EQUIPMENT.contains(&self.item.item_class.as_str())
    }

    /// O nome que vale para procurar o item: o do único, ou a base dos outros.
    fn main_name(&self) -> &str {
        if self.item.rarity == "Unique" || self.item.base.is_empty() {
            &self.item.name
        } else {
            &self.item.base
        }
    }

    /// O que o popup mostra. Waystone vira a análise (se o jogador não a desligou); o resto, os botões.
    pub fn card(&self, cfg: &AppConfig, view: GameView<'_>, expanded: bool) -> ItemCard {
        if cfg.map_info.enabled && self.is_waystone() {
            return ItemCard::Waystone(Box::new(self.waystone(cfg, view, expanded)));
        }
        ItemCard::Links(ItemLink::ALL.into_iter().filter(|link| self.address(*link).is_some()).collect())
    }

    /// O endereço que um botão abre. `None` = este item não tem essa página.
    pub fn address(&self, link: ItemLink) -> Option<String> {
        let page = |name: &str| format!("https://poe2db.tw/us/{}", encode(&name.replace(' ', "_")));
        let main = self.main_name();
        match link {
            ItemLink::Wiki => (!main.is_empty())
                .then(|| format!("https://www.poe2wiki.net/index.php?search={}", encode(main))),
            ItemLink::Db => (!main.is_empty()).then(|| page(main)),
            ItemLink::Mods => {
                let mods = modifiers_page(&self.item);
                (!mods.is_empty()).then(|| format!("{}#ModifiersCalc", page(&mods)))
            }
            ItemLink::Craft => Some(self.craft_address()),
        }
    }

    /// O Craft of Exile já com o item importado. O aviso de item que o personagem não pode usar sai: ele
    /// atrapalha a importação (igual ao Exile-UI).
    fn craft_address(&self) -> String {
        const BASE: &str = "https://www.craftofexile.com/?game=poe2";
        let text = self.text.replace("\r\n", "\n");
        let mut kept: Vec<&str> = Vec::new();
        for line in text.lines() {
            if line.starts_with("You cannot use this item") {
                // Vai junto o separador que abria a seção do aviso.
                if kept.last() == Some(&"--------") {
                    kept.pop();
                    continue;
                }
            }
            kept.push(line);
        }
        let clean = kept.join("\n");
        let clean = clean.trim();
        if !looks_like_item(clean) {
            return BASE.to_owned();
        }
        format!("{BASE}&eimport={}", encode(clean))
    }

    fn waystone(&self, cfg: &AppConfig, view: GameView<'_>, expanded: bool) -> Waystone {
        let info = maps::read_waystone(&self.item, &cfg.map_info, view);

        // Pontos de atenção: notas 3–4, ou 2 se não houver nada pior.
        let cut = if info.mods.iter().any(|hit| hit.rank >= 3) { 3 } else { 2 };
        let line = |hit: &MapModHit| WaystoneMod {
            id: hit.id.clone(),
            label: capitalized(&hit.label),
            value: hit.value.clone(),
            rank: hit.rank,
            stars: hit.interest.clamp(0, maps::STAR_COUNT),
        };
        let alerts: Vec<_> = info.mods.iter().filter(|hit| hit.rank >= cut).map(line).collect();
        let mut wanted: Vec<_> =
            info.mods.iter().filter(|hit| hit.interest > 0 && hit.rank < cut).map(line).collect();
        wanted.sort_by_key(|hit| std::cmp::Reverse(hit.stars));
        let hide_neutral = cfg.map_info.hide_neutral;
        let rest: Vec<_> = info
            .mods
            .iter()
            .filter(|hit| hit.rank < cut && hit.interest == 0 && !(hide_neutral && hit.rank == 0))
            .map(line)
            .collect();

        // Os três números que mais importam, nesta ordem.
        let stats = [
            ("Item Rarity", "stat.rarity"),
            ("Monster Rarity", "stat.rares"),
            ("Waystone Drop Chance", "stat.waystones"),
        ]
        .into_iter()
        .filter_map(|(prop, term)| {
            let found = info.summary.iter().find(|line| line.prop == prop)?;
            Some(WaystoneStat {
                label: view.term(term).to_owned(),
                value: found.value.clone(),
                short: misses(cfg, &found.prop) && !found.ok,
            })
        })
        .collect();

        let name = view.game_name("Waystone", Some(NameKind::Items));
        Waystone {
            risk: self.unread(view).map_or_else(|| Risk::of(info.danger), Risk::Unread),
            title: match info.tier {
                Some(tier) => format!("{name} Tier {tier}"),
                None => name,
            },
            corrupted: info.corrupted.then(|| view.term("corrupted").to_owned()),
            stats,
            farm: info.mods.iter().filter(|hit| hit.interest > 0).count(),
            foldable: !(wanted.is_empty() && rest.is_empty() && info.unknown.is_empty()),
            alerts,
            expanded,
            wanted,
            rest,
            unknown: info.unknown,
        }
    }

    /// Por que os modificadores deste waystone não dão para julgar, se for o caso.
    ///
    /// Sem isto o popup diria **"Bom"** para um mapa que ele não leu. São três casos: sem identificar (os
    /// modificadores não estão no texto), copiado com Ctrl+C (uma linha sem número derruba a seção inteira,
    /// ver `no_texto_basico_a_linha_sem_numero_derruba_a_secao`) e o cliente em português.
    fn unread(&self, view: GameView<'_>) -> Option<Unread> {
        let rolls = self.item.rarity == "Magic" || self.item.rarity == "Rare";
        let explicit = self.item.mods.iter().any(|found| found.kind != ModKind::Implicit);
        if self.item.unidentified {
            return Some(Unread::Unidentified(view.term("unidentified").to_owned()));
        }
        if rolls && !explicit && !self.item.advanced {
            return Some(Unread::Basic);
        }
        (self.portuguese && explicit).then_some(Unread::Portuguese)
    }
}

/// O jogador pediu alguma coisa desta propriedade (estrela ou mínimo)? Só então faz sentido apagá-la por
/// não chegar lá.
fn misses(cfg: &AppConfig, prop: &str) -> bool {
    maps::PROP_SEARCH.iter().find(|search| search.label == prop).is_some_and(|search| {
        maps::interest(&cfg.map_info, &format!("p-{}", search.key)) > 0
            || cfg.map_info.mins.get(search.key).copied().unwrap_or(0) > 0
    })
}

/// A primeira letra em maiúscula: os rótulos da tabela são minúsculos.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// O `encodeURIComponent` do JavaScript: o endereço sai igual ao do app em Electron.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

// ───────────────────────── o que o popup mostra ─────────────────────────

/// Um botão do popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemLink {
    Wiki,
    Db,
    Mods,
    Craft,
}

impl ItemLink {
    pub const ALL: [Self; 4] = [Self::Wiki, Self::Db, Self::Mods, Self::Craft];
}

/// O popup, pronto para desenhar e já no idioma do jogo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ItemCard {
    /// Os botões que este item tem.
    Links(Vec<ItemLink>),
    Waystone(Box<Waystone>),
}

/// A categoria do waystone, pela pior nota entre os modificadores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Risk {
    Good,
    Low,
    Mid,
    High,
    /// Não dá para dizer.
    Unread(Unread),
}

impl Risk {
    const fn of(danger: i64) -> Self {
        match danger {
            4.. => Self::High,
            3 => Self::Mid,
            2 => Self::Low,
            _ => Self::Good,
        }
    }
}

/// Por que o waystone não foi julgado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unread {
    /// O termo do jogo, no idioma do jogo.
    Unidentified(String),
    /// Copiado com Ctrl+C, e os modificadores não deram para ler.
    Basic,
    /// Modificadores em português, sem a lista que os traduz.
    Portuguese,
}

/// Um modificador do waystone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaystoneMod {
    pub id: String,
    pub label: String,
    pub value: String,
    /// A nota que o jogador deu, de 0 a 4.
    pub rank: i64,
    /// Interesse para o farm, de 0 a 3.
    pub stars: i64,
}

/// Um dos números do alto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaystoneStat {
    pub label: String,
    pub value: String,
    /// Não chega ao mínimo que o jogador pediu.
    pub short: bool,
}

/// A análise do waystone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waystone {
    pub risk: Risk,
    pub title: String,
    /// "Corrompido", quando é.
    pub corrupted: Option<String>,
    pub stats: Vec<WaystoneStat>,
    /// Os modificadores que merecem atenção.
    pub alerts: Vec<WaystoneMod>,
    /// Quantos critérios de farm ele atende.
    pub farm: usize,
    /// Há o que abrir no "ver todos".
    pub foldable: bool,
    pub expanded: bool,
    pub wanted: Vec<WaystoneMod>,
    pub rest: Vec<WaystoneMod>,
    /// Linhas que o app não reconheceu.
    pub unknown: Vec<String>,
}

/// As classes de equipamento, como o jogo as escreve em inglês (a linha `Item Class:`).
const EQUIPMENT: [&str; 33] = [
    "Body Armours",
    "Helmets",
    "Gloves",
    "Boots",
    "Shields",
    "Tower Shields",
    "Crest Shields",
    "Targes",
    "Bucklers",
    "Foci",
    "Quivers",
    "Amulets",
    "Rings",
    "Belts",
    "Jewels",
    "Claws",
    "Daggers",
    "Wands",
    "One Hand Swords",
    "One Hand Axes",
    "One Hand Maces",
    "Sceptres",
    "Spears",
    "Flails",
    "Bows",
    "Staves",
    "Two Hand Swords",
    "Two Hand Axes",
    "Two Hand Maces",
    "Quarterstaves",
    "Crossbows",
    "Traps",
    "Talismans",
];

// ───────────────────────── o que o jogador pede ─────────────────────────

/// O clique num pedaço do popup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemCommand {
    Open(ItemLink),
    /// Abrir ou recolher a lista de modificadores.
    Fold,
    /// Passar este modificador para a próxima nota (0 a 4, e volta).
    Rank(String),
    /// Comparar o item com a build no PoB2 (o card por cima do jogo).
    Compare,
    /// Buscar upgrade para o slot deste item no site de trade, pela janela do Guia.
    Upgrade,
}

/// Sobe a nota de um modificador em um, voltando ao zero depois da última.
pub fn cycle_rank(cfg: &mut AppConfig, id: &str) {
    let next = (maps::rank(&cfg.map_info, id) + 1).rem_euclid(RANK_COUNT);
    cfg.map_info.ranks.insert(id.to_owned(), next);
}

// ───────────────────────── quando ele some ─────────────────────────

/// O popup à vista, e o que decide se ele continua.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Linger {
    /// Onde o mouse estava quando ele abriu.
    pub anchor: Point,
    /// Onde ele está na tela. `None` enquanto o overlay não disse.
    pub rect: Option<Rect>,
    /// Há quanto tempo está à vista.
    pub age_ms: u64,
}

impl Linger {
    /// Hora de sumir? O jogo perdeu o foco, o mouse foi para longe ou passou tempo demais.
    ///
    /// Com o mouse em cima ele fica, para dar tempo de clicar. Sem saber do mouse, só o tempo conta.
    pub fn over(&self, cursor: Option<Point>, game_focused: bool) -> bool {
        if !game_focused || self.age_ms > MAX_LIFE_MS {
            return true;
        }
        let Some(at) = cursor else { return self.age_ms > LIFE_MS };
        let inside = self.rect.is_some_and(|r| {
            at.x >= r.x && at.x <= r.right() && at.y >= r.y && at.y <= r.bottom()
        });
        if inside {
            return false;
        }
        let away = f64::from(at.x - self.anchor.x).hypot(f64::from(at.y - self.anchor.y));
        away > REACH || self.age_ms > LIFE_MS
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::i18n::UiLang;

    const T15: &str = include_str!("../../tests/itens/waystone-t15-barren-frontier.txt");
    const T13_BASICO: &str = include_str!("../../tests/itens/waystone-t13-putrid-navigation.txt");
    const ARMADURA: &str = include_str!("../../tests/itens/armadura-rara-pain-guardian.txt");
    const CINTO: &str = include_str!("../../tests/itens/cinto-unico-headhunter-corrompido.txt");
    const ALJAVA: &str = include_str!("../../tests/itens/aljava-normal-nao-utilizavel.txt");

    /// Montado com os rótulos oficiais do cliente em pt-BR (não é cópia de um cliente de verdade).
    const PT: &str = "Classe do Item: Pedras-guia\nRaridade: Raro\nRumo Estéril\nPedra-guia (Nível 15)\n\
        --------\nRaridade de Itens: +40% (augmented)\n--------\nNível do Item: 81\n--------\n\
        { Modificador Prefixo \"X\" (Nível: 1) }\n18(15-19)% de dano aumentado dos monstros\n";

    fn dados() -> GameData {
        GameData::load().unwrap()
    }

    fn config() -> AppConfig {
        crate::config::prepare(None, UiLang::PtBr).config
    }

    fn waystone(raw: &str, cfg: &AppConfig, names: GameNames) -> Waystone {
        let data = dados();
        let view = data.view(cfg.ui.lang, names);
        match CopiedItem::read(raw, &data).unwrap().card(cfg, view, false) {
            ItemCard::Waystone(card) => *card,
            outro => panic!("era para ser o waystone: {outro:?}"),
        }
    }

    #[test]
    fn so_texto_de_item_conta_como_item() {
        assert!(looks_like_item(ARMADURA));
        assert!(looks_like_item(PT));
        for nao in ["", "senha123", "Item Class: Boots", "Rarity: Rare", "x Item Class: a\nx Rarity: b"] {
            assert!(!looks_like_item(nao), "{nao}");
            assert!(CopiedItem::read(nao, &dados()).is_none(), "{nao}");
        }
        // Texto gigante não é item, por mais que comece como um.
        assert!(CopiedItem::read(&format!("{ARMADURA}{}", "x".repeat(MAX_TEXT)), &dados()).is_none());
    }

    #[test]
    fn o_portugues_so_e_detectado_se_o_jogador_nao_escolheu() {
        let mut ui = config().ui;
        ui.game_names = GameNames::En;
        ui.game_names_manual = None;
        assert!(reveals_portuguese(PT, &ui));
        assert!(!reveals_portuguese(T15, &ui), "item em inglês não desliga nada");
        ui.game_names_manual = Some(true);
        assert!(!reveals_portuguese(PT, &ui), "a escolha à mão vale para sempre");
        ui.game_names_manual = None;
        ui.game_names = GameNames::Pt;
        assert!(!reveals_portuguese(PT, &ui), "já está");
    }

    #[test]
    fn os_links_usam_a_base_e_o_unico_usa_o_nome() {
        let data = dados();
        let raro = CopiedItem::read(ARMADURA, &data).unwrap();
        let base = raro.item.base.clone();
        assert!(!base.is_empty());
        let wiki = raro.address(ItemLink::Wiki).unwrap();
        assert!(wiki.ends_with(&encode(&base)), "{wiki}");
        let db = raro.address(ItemLink::Db).unwrap();
        assert!(db.starts_with("https://poe2db.tw/us/") && !db.contains("%20"), "espaço vira _: {db}");
        assert!(raro.address(ItemLink::Mods).unwrap().ends_with("#ModifiersCalc"));

        let unico = CopiedItem::read(CINTO, &data).unwrap();
        assert!(unico.address(ItemLink::Wiki).unwrap().ends_with("Headhunter"));
    }

    /// Todo endereço aberto por aqui é https e de um dos três sites conhecidos.
    #[test]
    fn os_enderecos_sao_os_conhecidos() {
        let data = dados();
        for raw in [ARMADURA, CINTO, ALJAVA, T15, PT] {
            let item = CopiedItem::read(raw, &data).unwrap();
            for link in ItemLink::ALL {
                let Some(address) = item.address(link) else { continue };
                let known = [
                    "https://www.poe2wiki.net/index.php?search=",
                    "https://poe2db.tw/us/",
                    "https://www.craftofexile.com/?game=poe2",
                ];
                assert!(known.iter().any(|site| address.starts_with(site)), "{address}");
                assert!(address.is_ascii() && !address.contains([' ', '\n', '"', '\\']), "{address}");
            }
        }
    }

    #[test]
    fn o_endereco_codifica_como_o_javascript() {
        assert_eq!(encode("Vile Robe's (x)!*~-_."), "Vile%20Robe's%20(x)!*~-_.");
        assert_eq!(encode("a&b=c?d#e/f+g\nh"), "a%26b%3Dc%3Fd%23e%2Ff%2Bg%0Ah");
        assert_eq!(encode("ção"), "%C3%A7%C3%A3o");
    }

    /// O aviso de item inutilizável atrapalha a importação e sai, com o separador dele.
    #[test]
    fn o_craft_of_exile_recebe_o_item_sem_o_aviso() {
        assert!(ALJAVA.contains("You cannot use this item"));
        let address = CopiedItem::read(ALJAVA, &dados()).unwrap().address(ItemLink::Craft).unwrap();
        assert!(address.starts_with("https://www.craftofexile.com/?game=poe2&eimport=Item%20Class%3A"));
        let com_aviso = format!(
            "{}\n--------\nYou cannot use this item. Its stats will be ignored\n--------\nItem Level: 1",
            "Item Class: Boots\nRarity: Rare\nX\nY"
        );
        let address = CopiedItem::read(&com_aviso, &dados()).unwrap().address(ItemLink::Craft).unwrap();
        assert!(!address.contains("cannot"), "{address}");
        assert_eq!(address.matches("--------").count(), 1, "um separador foi junto com o aviso: {address}");
    }

    #[test]
    fn item_comum_mostra_os_botoes() {
        let (data, cfg) = (dados(), config());
        let view = data.view(UiLang::PtBr, GameNames::En);
        let card = CopiedItem::read(ARMADURA, &data).unwrap().card(&cfg, view, false);
        assert_eq!(card, ItemCard::Links(ItemLink::ALL.to_vec()));
    }

    #[test]
    fn waystone_com_a_analise_desligada_vira_item_comum() {
        let (data, mut cfg) = (dados(), config());
        cfg.map_info.enabled = false;
        let view = data.view(UiLang::PtBr, GameNames::En);
        let card = CopiedItem::read(T15, &data).unwrap().card(&cfg, view, false);
        assert!(matches!(card, ItemCard::Links(_)), "{card:?}");
    }

    #[test]
    fn o_waystone_de_verdade_sai_com_titulo_e_numeros() {
        let card = waystone(T15, &config(), GameNames::En);
        assert_eq!(card.title, "Waystone Tier 15");
        assert_eq!(card.corrupted.as_deref(), Some("Corrupted"));
        let stats: Vec<_> = card.stats.iter().map(|s| (s.label.as_str(), s.value.as_str())).collect();
        assert_eq!(stats, [("Rarity", "+40%"), ("Rares", "+103%"), ("Waystones", "+120%")]);
        assert!(card.unknown.is_empty(), "os oito modificadores são conhecidos: {:?}", card.unknown);
        // Raridade e monstros raros têm estrela de fábrica, e os dois batem.
        assert_eq!(card.farm, 2);
        assert!(card.foldable);

        // O idioma do jogo muda os termos, e só eles.
        let pt = waystone(T15, &config(), GameNames::Pt);
        assert_eq!(pt.corrupted.as_deref(), Some("Corrompido"));
        assert_eq!(pt.stats[0].label, "Raridade");
    }

    /// A pior nota entre os modificadores decide a categoria.
    #[test]
    fn a_nota_do_jogador_decide_o_risco() {
        let mut cfg = config();
        let id = waystone(T15, &cfg, GameNames::En).rest[0].id.clone();
        for (nota, risco) in
            [(0, Risk::Good), (1, Risk::Good), (2, Risk::Low), (3, Risk::Mid), (4, Risk::High)]
        {
            cfg.map_info.ranks.insert(id.clone(), nota);
            let card = waystone(T15, &cfg, GameNames::En);
            assert_eq!(card.risk, risco, "nota {nota}");
            assert_eq!(card.alerts.len(), usize::from(nota >= 2), "nota {nota}");
        }
    }

    /// Havendo um 3 ou 4, o 2 deixa de ser ponto de atenção e vai para a lista.
    #[test]
    fn so_o_pior_fica_a_vista() {
        let mut cfg = config();
        let mods = waystone(T15, &cfg, GameNames::En).rest;
        cfg.map_info.ranks.insert(mods[0].id.clone(), 2);
        cfg.map_info.ranks.insert(mods[1].id.clone(), 4);
        let card = waystone(T15, &cfg, GameNames::En);
        assert_eq!(card.alerts.iter().map(|m| &m.id).collect::<Vec<_>>(), [&mods[1].id]);
        assert!(card.rest.iter().any(|m| m.id == mods[0].id));
    }

    #[test]
    fn esconder_os_neutros_tira_os_de_nota_zero_da_lista() {
        let mut cfg = config();
        assert!(!waystone(T15, &cfg, GameNames::En).rest.is_empty());
        cfg.map_info.hide_neutral = true;
        assert!(waystone(T15, &cfg, GameNames::En).rest.is_empty());
    }

    /// O mapa que o app não leu **não** pode sair como "Bom".
    #[test]
    fn mapa_nao_lido_nao_vira_bom() {
        let cfg = config();
        // Ctrl+C: a linha sem número derruba a seção, e sobram zero modificadores.
        assert_eq!(waystone(T13_BASICO, &cfg, GameNames::En).risk, Risk::Unread(Unread::Basic));
        // Cliente em português: os modificadores não são reconhecidos.
        assert_eq!(waystone(PT, &cfg, GameNames::Pt).risk, Risk::Unread(Unread::Portuguese));
        // Sem identificar: eles nem estão no texto.
        let fechado = "Item Class: Waystones\nRarity: Rare\nWaystone (Tier 15)\n--------\nItem Level: 81\n\
            --------\nUnidentified\n";
        let card = waystone(fechado, &cfg, GameNames::Pt);
        assert_eq!(card.risk, Risk::Unread(Unread::Unidentified("Não identificado".into())));
        // O branco não tem modificador para ler: aí sim é "Bom".
        let branco = "Item Class: Waystones\nRarity: Normal\nWaystone (Tier 1)\n--------\nItem Level: 65\n";
        assert_eq!(waystone(branco, &cfg, GameNames::En).risk, Risk::Good);
    }

    /// O waystone em português é reconhecido sem rede nenhuma, pelos nomes embutidos.
    #[test]
    fn o_waystone_em_portugues_e_reconhecido_sem_rede() {
        let item = CopiedItem::read(PT, &dados()).unwrap();
        assert!(item.is_waystone(), "{:?}", item.item);
        let card = waystone(PT, &config(), GameNames::Pt);
        assert!(card.title.ends_with("Tier 15"), "{}", card.title);
    }

    #[test]
    fn a_nota_da_a_volta() {
        let mut cfg = config();
        let notas: Vec<i64> = (0..6)
            .map(|_| {
                cycle_rank(&mut cfg, "013");
                cfg.map_info.ranks["013"]
            })
            .collect();
        assert_eq!(notas, [1, 2, 3, 4, 0, 1]);
        // A partir da nota de fábrica, e não do zero.
        cycle_rank(&mut cfg, "048");
        assert_eq!(cfg.map_info.ranks["048"], 0, "de fábrica é 4");
        // Nota estranha no arquivo não derruba nada.
        cfg.map_info.ranks.insert("030".into(), -7);
        cycle_rank(&mut cfg, "030");
        assert!((0..RANK_COUNT).contains(&cfg.map_info.ranks["030"]));
    }

    #[test]
    fn o_popup_some_quando_o_mouse_vai_embora() {
        let anchor = Point { x: 500, y: 500 };
        let rect = Some(Rect { x: 528, y: 400, width: 378, height: 300 });
        let linger = |age_ms| Linger { anchor, rect, age_ms };
        let at = |x, y| Some(Point { x, y });

        assert!(!linger(0).over(at(500, 500), true), "parado");
        assert!(!linger(0).over(at(700, 500), true), "em cima dele");
        assert!(!linger(60_000).over(at(700, 500), true), "em cima dele, o tempo não conta");
        assert!(linger(0).over(at(500, 800), true), "longe");
        assert!(linger(31_000).over(at(500, 500), true), "tempo demais");
        // Sem saber onde o popup está, só a distância conta.
        let sem_lugar = Linger { rect: None, ..linger(0) };
        assert!(sem_lugar.over(at(880, 500), true));
    }

    /// Alt-tab com o mouse em cima do popup: ele some. O XWayland deixa de ver o mouse, e sem isto o popup
    /// ficaria na tela por cima do navegador.
    #[test]
    fn perder_o_foco_esconde_mesmo_com_o_mouse_em_cima() {
        let rect = Some(Rect { x: 0, y: 0, width: 100, height: 100 });
        let linger = Linger { anchor: Point::default(), rect, age_ms: 0 };
        assert!(linger.over(Some(Point { x: 50, y: 50 }), false));
        assert!(Linger { age_ms: MAX_LIFE_MS + 1, ..linger }.over(Some(Point { x: 50, y: 50 }), true));
        // Sem saber do mouse, o tempo decide.
        assert!(!linger.over(None, true));
        assert!(Linger { age_ms: LIFE_MS + 1, ..linger }.over(None, true));
    }
}
