//! Dados do jogo: os arquivos de `assets/data/` (refeitos pelo `gde-importar`; vieram do `public/data/` do app em
//! Electron) em structs do serde. Porte de `data.service.ts` e dos tipos de jogo de `models.ts`.
//!
//! Os arquivos entram no binário com `include_str!` — `gde-core` não abre arquivo. O JSON é lido
//! uma vez em [`GameData::load`]; o que depende do idioma fica em [`GameView`], que é só um punhado
//! de ponteiros e pode ser montado à vontade.
//!
//! O app em Electron recalcula o guia e os bônus em inglês a cada mudança de idioma (`computed`). Aqui as
//! duas versões nascem prontas no `load`, então trocar de idioma não reconstrói nada.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::config::GameNames;
pub use crate::i18n::UiLang;

// ─────────────────────────────── tipos do jogo ───────────────────────────────

/// Área da campanha (`areas.json`).
///
/// Os níveis são `f64` porque 15 áreas têm meio nível (`16.5`), como no app em Electron.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AreaInfo {
    pub id: String,
    pub act: u32,
    /// Nome oficial em inglês; o português vem de `names-pt.json`.
    pub name: String,
    pub town: bool,
    pub level_min: Option<f64>,
    pub level_max: Option<f64>,
}

/// Tipo da gema (`gems.json`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GemKind {
    #[default]
    Skill,
    Spirit,
    Support,
}

lenient_enum!(GemKind, [
    ("skill", GemKind::Skill),
    ("spirit", GemKind::Spirit),
    ("support", GemKind::Support),
]);

/// Atributo exigido pela gema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GemAttr {
    Str,
    Dex,
    Int,
    #[default]
    None,
}

lenient_enum!(GemAttr, [
    ("str", GemAttr::Str),
    ("dex", GemAttr::Dex),
    ("int", GemAttr::Int),
    ("none", GemAttr::None),
]);

/// Gema de habilidade ou de reforço (`gems.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GemInfo {
    /// Nome em minúsculas, como no arquivo.
    pub name: String,
    #[serde(rename = "type")]
    pub kind: GemKind,
    pub tier: u32,
    pub attr: GemAttr,
}

/// Missão e recompensa oficial (`quests.json`, do poe2db).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Quest {
    /// Como vem do poe2db: `"Act 1"`, `"Act 2"`…
    pub act: String,
    pub name: String,
    pub name_pt: String,
    pub optional: bool,
    pub reward: String,
}

/// Categoria do bônus permanente da campanha.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BonusCat {
    Resist,
    Spirit,
    Passive,
    Vitals,
    Choice,
    #[default]
    Other,
}

lenient_enum!(BonusCat, [
    ("resist", BonusCat::Resist),
    ("spirit", BonusCat::Spirit),
    ("passive", BonusCat::Passive),
    ("vitals", BonusCat::Vitals),
    ("choice", BonusCat::Choice),
    ("other", BonusCat::Other),
]);

/// Bônus permanente da campanha (`campaign-bonuses.json`).
///
/// `options` ausente e `options: []` ficam iguais aqui — nada no app distingue os dois.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CampaignBonus {
    pub act: u32,
    pub cat: BonusCat,
    pub title: String,
    /// `where` no arquivo: o lugar, em texto livre.
    pub r#where: String,
    /// Id da área, quando o bônus tem uma.
    pub area: Option<String>,
    pub how: String,
    pub value: Option<f64>,
    pub options: Vec<String>,
    pub warn: Option<String>,
    /// Só depois de concluir tudo (último passo do ato).
    pub at_end: bool,
}

/// Campos que o arquivo em inglês cobre; o que falta fica em português.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct BonusEn {
    title: Option<String>,
    how: Option<String>,
    warn: Option<String>,
    options: Option<Vec<String>>,
}

/// O que o passo pede.
///
/// Tipo desconhecido cai em `Travel`, que é o ícone neutro: um arquivo com erro de digitação não
/// pode derrubar o app. O teste `os_tipos_de_passo_sao_conhecidos` garante que o guia embutido não
/// usa nenhum tipo fora desta lista.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    Boss,
    Quest,
    #[default]
    Travel,
    Optional,
    Town,
}

lenient_enum!(StepKind, [
    ("boss", StepKind::Boss),
    ("quest", StepKind::Quest),
    ("travel", StepKind::Travel),
    ("optional", StepKind::Optional),
    ("town", StepKind::Town),
]);

/// Marcação do passo: opcional, só no começo de liga, só com personagem apadrinhado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepTag {
    #[default]
    Optional,
    LeagueStart,
    Twink,
}

/// As etiquetas de um passo. Maiúscula ou minúscula tanto faz (`leagueStart` vale), e a etiqueta desconhecida é
/// ignorada: antes ela virava `optional` e escondia o passo junto com os opcionais. Lista estranha vira lista vazia,
/// sem recusar o guia.
fn step_tags<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<StepTag>, D::Error> {
    let textos = Vec::<Value>::deserialize(d).unwrap_or_default();
    Ok(textos
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|texto| match texto.to_ascii_lowercase().as_str() {
            "optional" => Some(StepTag::Optional),
            "leaguestart" => Some(StepTag::LeagueStart),
            "twink" => Some(StepTag::Twink),
            _ => None,
        })
        .collect())
}

/// Recompensa de missão: itens em inglês como no jogo (`"100 Gold, Uncut Support Gem"`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuestReward {
    pub quest: String,
    pub items: String,
    pub from: Option<String>,
}

/// Conteúdo opcional mostrado embaixo do objetivo (não é um passo à parte).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuideOptional {
    pub text: String,
    /// Versão em inglês do texto.
    pub en: Option<String>,
    pub items: Option<String>,
    pub reward: Option<QuestReward>,
    /// Área própria: ao entrar nela, o HUD mostra este opcional no lugar do principal.
    pub area: Option<String>,
}

/// No arquivo o opcional pode ser só um texto ou o objeto completo, como em `models.ts`.
impl<'de> Deserialize<'de> for GuideOptional {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct Fields {
            text: String,
            en: Option<String>,
            items: Option<String>,
            reward: Option<QuestReward>,
            area: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Text(String),
            Fields(Fields),
        }

        Ok(match Raw::deserialize(d)? {
            Raw::Text(text) => Self {
                text,
                ..Self::default()
            },
            Raw::Fields(f) => Self {
                text: f.text,
                en: f.en,
                items: f.items,
                reward: f.reward,
                area: f.area,
            },
        })
    }
}

/// Um passo do guia da campanha.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideStep {
    pub id: String,
    /// Id da área onde o passo acontece.
    pub area: String,
    pub kind: StepKind,
    pub title: String,
    /// Área de destino, quando o passo leva a outra.
    pub target: Option<String>,
    pub notes: Vec<String>,
    pub optionals: Vec<GuideOptional>,
    /// Recompensas oficiais recebidas neste passo (dados do poe2db).
    pub rewards: Vec<QuestReward>,
    #[serde(deserialize_with = "step_tags")]
    pub tags: Vec<StepTag>,
}

/// Um ato do guia.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideAct {
    pub act: u32,
    /// Rascunho: a rota ainda não foi conferida.
    pub draft: bool,
    pub steps: Vec<GuideStep>,
}

/// Cabeçalho do arquivo do guia.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideMeta {
    pub name: String,
    pub version: String,
    pub note: Option<String>,
    pub license: Option<String>,
    pub authors: Vec<String>,
}

/// `guide.json` inteiro.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideFile {
    pub meta: GuideMeta,
    pub acts: Vec<GuideAct>,
}

/// Título e notas em inglês de um passo (`en/guide.json`, indexado pelo id).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StepEn {
    title: Option<String>,
    notes: Option<Vec<String>>,
}

/// Passo com o ato já junto, como o `FlatStep` do app em Electron — só que por referência, sem copiar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatStep<'a> {
    pub step: &'a GuideStep,
    pub act: u32,
    pub draft: bool,
}

/// Onde o modificador de mapa age.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MapModType {
    /// Propriedade do waystone (raridade, pack size…), não um modificador rolado.
    Props,
    Player,
    Monsters,
    Bosses,
    #[default]
    Area,
    /// Modificador abissal (profanado): o site de trade o guarda no grupo `desecrated`, não no `explicit`.
    Abyss,
}

lenient_enum!(MapModType, [
    ("props", MapModType::Props),
    ("player", MapModType::Player),
    ("monsters", MapModType::Monsters),
    ("bosses", MapModType::Bosses),
    ("area", MapModType::Area),
    ("abyss", MapModType::Abyss),
]);

/// Definição de um modificador de mapa (`map-mods.json` + as propriedades do waystone).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MapModDef {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: MapModType,
    /// Cada padrão é um conjunto de linhas que precisam aparecer todas no modificador.
    pub patterns: Vec<Vec<String>>,
    /// O mesmo texto no jogo em português, para a busca do baú. Vazio: modificador antigo, sem tradução.
    pub pt_patterns: Vec<Vec<String>>,
    /// Propriedade do waystone (`rarity`, `pack`…) em vez de modificador.
    pub prop: Option<String>,
    /// Mod que não rola mais nos waystones atuais.
    pub legacy: bool,
}

/// Mapa do atlas e seu chefe (`atlas-maps.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AtlasMap {
    pub id: String,
    pub name: String,
    /// Vazio quando o mapa não tem chefe (no arquivo vem `null`).
    #[serde(deserialize_with = "null_default")]
    pub boss: String,
}

/// Campo que pode vir `null` no arquivo: `null` vira o padrão em vez de recusar o arquivo inteiro.
fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Nomes em português do poe2db, indexados pelo nome em inglês.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub classes: HashMap<String, String>,
    pub bases: HashMap<String, String>,
    pub uniques: HashMap<String, String>,
    pub areas: HashMap<String, String>,
    pub items: HashMap<String, String>,
    pub monsters: HashMap<String, String>,
}

/// Os mesmos nomes ao contrário (português → inglês), na ordem do arquivo.
///
/// É o que traduz item copiado de um cliente em português. Doze bases diferentes compartilham a
/// mesma tradução; nesses casos vence a última do arquivo, como no `new Map(...)` do app em Electron —
/// por isso a ordem importa e a volta é montada aqui, onde ela ainda existe.
#[derive(Debug, Clone, Default)]
pub struct ReverseNames {
    pub classes: HashMap<String, String>,
    pub bases: HashMap<String, String>,
    pub uniques: HashMap<String, String>,
    pub items: HashMap<String, String>,
}

/// Qual dicionário de nomes consultar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Classes,
    Bases,
    Uniques,
    Areas,
    Items,
    Monsters,
}

impl Names {
    /// Os seis dicionários na ordem em que o arquivo os traz.
    fn get(&self, kind: NameKind) -> &HashMap<String, String> {
        match kind {
            NameKind::Classes => &self.classes,
            NameKind::Bases => &self.bases,
            NameKind::Uniques => &self.uniques,
            NameKind::Areas => &self.areas,
            NameKind::Items => &self.items,
            NameKind::Monsters => &self.monsters,
        }
    }

    fn slot_mut(&mut self, key: &str) -> Option<&mut HashMap<String, String>> {
        Some(match key {
            "classes" => &mut self.classes,
            "bases" => &mut self.bases,
            "uniques" => &mut self.uniques,
            "areas" => &mut self.areas,
            "items" => &mut self.items,
            "monsters" => &mut self.monsters,
            _ => return None,
        })
    }
}

// ─────────────────────────────── termos do jogo ───────────────────────────────

/// Raridades, estados do item e categorias da economia: **não** são texto de interface, e sim termos
/// que seguem o idioma do JOGO (Configurações → Idioma do jogo). Porte de `game-terms.ts`.
/// `en` é como aparece no jogo e no poe2db; `pt` é como aparece no cliente em português.
const GAME_TERMS: &[(&str, &str, &str)] = &[
    ("rarity.normal", "Normal", "Normal"),
    ("rarity.magic", "Magic", "Mágico"),
    ("rarity.rare", "Rare", "Raro"),
    ("rarity.unique", "Unique", "Único"),
    ("stat.rarity", "Rarity", "Raridade"),
    ("stat.rares", "Rares", "Raros"),
    ("stat.waystones", "Waystones", "Pedras-guia"),
    ("corrupted", "Corrupted", "Corrompido"),
    ("unidentified", "Unidentified", "Não identificado"),
    ("mirrored", "Mirrored", "Espelhado"),
    ("kind.Currency", "Currency", "Moedas"),
    ("kind.Fragments", "Fragments", "Fragmentos"),
    ("kind.Runes", "Runes", "Runas"),
    ("kind.SoulCores", "Soul Cores", "Núcleos d'Alma"),
    ("kind.Essences", "Essences", "Essências"),
    ("kind.Idols", "Idols", "Ídolos"),
    ("kind.UncutGems", "Uncut Gems", "Gemas Brutas"),
    (
        "kind.LineageSupportGems",
        "Lineage Support Gems",
        "Gemas de Reforço de Linhagem",
    ),
    ("kind.Abyss", "Abyssal Bones", "Ossos Abissais"),
    ("kind.Ritual", "Ritual", "Ritual"),
    ("kind.Expedition", "Expedition", "Expedição"),
    ("kind.Delirium", "Delirium", "Delírio"),
    ("kind.Breach", "Breach", "Fenda"),
    ("kind.Verisium", "Verisium", "Verísio"),
    // No site de trade em português o grupo também se chama assim (13/12/2026).
    ("kind.Forgemarks", "Forgemarks & Bloodmarks", "Forgemarks & Bloodmarks"),
    // No poe.ninja, "Precursor Tablets"; no jogo a classe do item é só esta, nas duas línguas.
    ("kind.PrecursorTablets", "Tablets", "Tábuas"),
];

// ─────────────────────────────── arquivos embutidos ───────────────────────────────

const AREAS: &str = include_str!("../../../assets/data/areas.json");
const GEMS: &str = include_str!("../../../assets/data/gems.json");
const GUIDE: &str = include_str!("../../../assets/data/guide.json");
const GUIDE_EN: &str = include_str!("../../../assets/data/en/guide.json");
const MAP_MODS: &str = include_str!("../../../assets/data/map-mods.json");
const BONUSES: &str = include_str!("../../../assets/data/campaign-bonuses.json");
const BONUSES_EN: &str = include_str!("../../../assets/data/en/campaign-bonuses.json");
const NAMES_PT: &str = include_str!("../../../assets/data/names-pt.json");
const QUESTS: &str = include_str!("../../../assets/data/quests.json");
const GAME_TEXTS: &str = include_str!("../../../assets/data/textos-do-jogo.tsv");

/// Onde começa uma frase do jogo marcada no texto dos dados: `{mod:+10% to Cold Resistance}`.
const MOD_OPEN: &str = "{mod:";

/// As frases do jogo que o app mostra inteiras, inglês → português oficial (`textos-do-jogo.tsv`).
fn game_texts() -> &'static HashMap<&'static str, &'static str> {
    static TEXTS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TEXTS.get_or_init(|| {
        GAME_TEXTS
            .lines()
            .filter_map(|line| {
                let mut campos = line.split('\t');
                // Linha sem tabulação é comentário.
                Some((campos.next()?, campos.next()?))
            })
            .collect()
    })
}

/// Troca as frases marcadas (`{mod:...}`) pelo texto no idioma do jogo. Frase que a tabela não tem sai em inglês, que
/// é o texto oficial dela; um teste confere que todas as dos dados estão lá.
fn mod_texts(text: &str, names: GameNames) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(MOD_OPEN) {
        out.push_str(&rest[..start]);
        let after = &rest[start + MOD_OPEN.len()..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let en = &after[..end];
        let pt = (names == GameNames::Pt).then(|| game_texts().get(en)).flatten();
        out.push_str(pt.copied().unwrap_or(en));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}
const ATLAS_MAPS: &str = include_str!("../../../assets/data/atlas-maps.json");
const ICONS: &str = include_str!("../../../assets/data/icons.json");

/// Arquivo de dados com erro. Os arquivos são nossos e entram no binário, então isto só aparece se
/// alguém editar `assets/data/` à mão — o teste `os_dados_embutidos_abrem` pega antes de publicar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataError {
    pub file: &'static str,
    pub message: String,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for DataError {}

fn read<T: for<'de> Deserialize<'de>>(file: &'static str, source: &str) -> Result<T, DataError> {
    serde_json::from_str(source).map_err(|erro| DataError {
        file,
        message: erro.to_string(),
    })
}

/// `{ "_source": "…", "areas": [...] }` e companhia: só a lista interessa.
#[derive(Deserialize)]
struct Wrapped<T> {
    #[serde(alias = "areas", alias = "gems", alias = "mods", alias = "bonuses", alias = "quests", alias = "maps", alias = "names")]
    items: T,
}

/// O "ato" do endgame na lista de áreas.
pub const ENDGAME_ACT: u32 = 8;
/// O nível da primeira área de mapa.
const ENDGAME_LEVEL: i64 = 65;

// ─────────────────────────────── os dados ───────────────────────────────

/// Tudo de `assets/data/`, lido uma vez. Porte de `DataService`.
#[derive(Debug, Clone)]
pub struct GameData {
    pub areas: Vec<AreaInfo>,
    pub gems: Vec<GemInfo>,
    pub quests: Vec<Quest>,
    pub atlas_maps: Vec<AtlasMap>,
    pub map_mods: Vec<MapModDef>,
    /// Ícone de cada nome do jogo (minúsculas) → caminho em `assets/`.
    pub icons: HashMap<String, String>,
    pub names: Names,
    /// Português → inglês, para ler item copiado de um cliente em português.
    pub names_reverse: ReverseNames,
    guide_pt: GuideFile,
    guide_en: Option<GuideFile>,
    bonuses_pt: Vec<CampaignBonus>,
    bonuses_en: Option<Vec<CampaignBonus>>,
    areas_by_id: HashMap<String, usize>,
    /// Pares inglês → português do maior para o menor, para traduzir o texto livre do guia.
    pt_pairs: Vec<(String, String)>,
    /// Ver [`GameData::map_tokens`]: um por idioma do jogo.
    map_tokens: [OnceLock<HashMap<String, String>>; 2],
    /// Ver [`Localized`].
    localized: Localized,
}

impl GameData {
    /// Lê os arquivos embutidos. Só falha se `assets/data/` tiver sido editado à mão.
    pub fn load() -> Result<Self, DataError> {
        let areas: Wrapped<Vec<AreaInfo>> = read("areas.json", AREAS)?;
        let gems: Wrapped<Vec<GemInfo>> = read("gems.json", GEMS)?;
        let quests: Wrapped<Vec<Quest>> = read("quests.json", QUESTS)?;
        let atlas: Wrapped<Vec<AtlasMap>> = read("atlas-maps.json", ATLAS_MAPS)?;
        let mods: Wrapped<Vec<MapModDef>> = read("map-mods.json", MAP_MODS)?;
        let bonuses: Wrapped<Vec<CampaignBonus>> = read("campaign-bonuses.json", BONUSES)?;
        let icons: Wrapped<HashMap<String, String>> = read("icons.json", ICONS)?;
        let guide_pt: GuideFile = read("guide.json", GUIDE)?;
        let guide_en: HashMap<String, StepEn> = read("en/guide.json", GUIDE_EN)?;
        let bonuses_en: Vec<BonusEn> = read("en/campaign-bonuses.json", BONUSES_EN)?;
        let names_raw: Value = read("names-pt.json", NAMES_PT)?;

        let (names, pt_pairs, names_reverse) = read_names(&names_raw);
        let areas_by_id = areas
            .items
            .iter()
            .enumerate()
            .map(|(posicao, area)| (area.id.clone(), posicao))
            .collect();

        Ok(Self {
            guide_en: translate_guide(&guide_pt, &guide_en),
            bonuses_en: translate_bonuses(&bonuses.items, &bonuses_en),
            areas: areas.items,
            gems: gems.items,
            quests: quests.items,
            atlas_maps: atlas.items,
            map_mods: crate::maps::all_defs(mods.items),
            icons: icons.items,
            names,
            names_reverse,
            guide_pt,
            bonuses_pt: bonuses.items,
            areas_by_id,
            pt_pairs,
            map_tokens: [OnceLock::new(), OnceLock::new()],
            localized: Localized::default(),
        })
    }

    /// O trecho que identifica cada modificador de mapa na busca do jogo, no idioma em que o jogo está. Montado na
    /// primeira vez que alguém pede, e uma vez só por idioma: a tela o usa a cada desenho.
    pub fn map_tokens(&self, names: GameNames) -> &HashMap<String, String> {
        let slot = usize::from(names == GameNames::Pt);
        self.map_tokens[slot].get_or_init(|| crate::maps::build_map_tokens(&self.map_mods, names))
    }

    /// Os dados com um idioma escolhido.
    pub fn view(&self, lang: UiLang, names: GameNames) -> GameView<'_> {
        GameView {
            data: self,
            lang,
            names,
        }
    }

    /// Área pelo id do log (que pode vir com letra maiúscula).
    pub fn area(&self, id: &str) -> Option<&AreaInfo> {
        let id = id.to_lowercase();
        self.areas_by_id.get(&id).map(|&posicao| &self.areas[posicao])
    }

    /// Gema pelo nome (o arquivo guarda tudo em minúsculas).
    pub fn gem(&self, name: &str) -> Option<&GemInfo> {
        let name = name.to_lowercase();
        self.gems.iter().find(|gema| gema.name == name)
    }

    /// Ato (1..6) de uma área do log; 8 = endgame. `None` quando o id não diz nada.
    ///
    /// O id do log nem sempre está na lista de áreas (mapas, hideout), então o palpite vem do nome:
    /// `g3_…` é o Ato 3 e `g6_…`, o Ato 6. Até a 0.5 havia os Interlúdios (`p2_…`), que contavam como atos 5 a 7; a
    /// 1.0 os tirou e pôs os Atos 5 e 6 no lugar, e o jogo não escreve mais esses ids.
    pub fn act_of(&self, id: &str) -> Option<u32> {
        if id.is_empty() {
            return None;
        }
        if let Some(area) = self.area(id) {
            return Some(area.act);
        }
        act_digit(id)
    }

    /// Cidade ou hideout: onde não há o que matar.
    pub fn is_town(&self, id: &str) -> bool {
        !id.is_empty() && (id.ends_with("_town") || id.starts_with("hideout"))
    }

    /// Hideout. Aceita maiúscula, como no app em Electron (o `isTown` de lá não aceita; mantido igual).
    pub fn is_hideout(&self, id: &str) -> bool {
        !id.is_empty() && id.to_lowercase().starts_with("hideout")
    }

    /// A área fica depois da campanha? Só o que se sabe com certeza: o ato do endgame, um mapa, ou uma área que
    /// não é de ato nenhum e já tem nível de mapa (abismo, delírio, expedição, incursão…).
    ///
    /// Área sem ato e de nível baixo não é: as provas de ascendência são assim, e são campanha. Hideout também
    /// não, porque tem o próprio ajuste no cronômetro.
    pub fn is_endgame(&self, id: &str, level: Option<i64>) -> bool {
        if id.is_empty() || self.is_hideout(id) {
            return false;
        }
        match self.act_of(id) {
            Some(act) => act >= ENDGAME_ACT,
            None => {
                id.to_lowercase().starts_with("map") || level.is_some_and(|level| level >= ENDGAME_LEVEL)
            }
        }
    }

    /// Nome em português de um nome do jogo, se existir.
    ///
    /// Sem `kind`, procura na mesma ordem do app em Electron: únicos, itens, monstros, bases, classes,
    /// áreas — do mais específico para o mais genérico.
    pub fn pt_name(&self, en: &str, kind: Option<NameKind>) -> Option<&str> {
        if en.is_empty() {
            return None;
        }
        if let Some(kind) = kind {
            return self.names.get(kind).get(en).map(String::as_str);
        }
        [
            NameKind::Uniques,
            NameKind::Items,
            NameKind::Monsters,
            NameKind::Bases,
            NameKind::Classes,
            NameKind::Areas,
        ]
        .into_iter()
        .find_map(|kind| self.names.get(kind).get(en))
        .map(String::as_str)
    }
}

impl GameData {
    /// A base conhecida mais longa dentro do nome de um item mágico copiado sem os nomes dos afixos (`Simmering Ultimate
    /// Life Flask of the Distiller` → `Ultimate Life Flask`), só entre palavras inteiras. Com a cópia avançada
    /// (`Ctrl+Alt+C`), o leitor do item já tira os afixos pelo nome e a base chega pronta.
    ///
    /// Procura cada trecho do nome entre espaços no mapa das bases (um nome de dez palavras tem 55 trechos), e não cada
    /// base no nome: até 10/12/2026 eram as ~1.000 bases, um `format!` cada, ~300 µs por chamada, e a janela de preço
    /// de um mágico pedia a figura a cada volta do relógio rápido. Empate no tamanho: a maior em ordem alfabética.
    pub fn base_in_name(&self, name: &str) -> Option<&str> {
        let bytes = name.as_bytes();
        let starts = std::iter::once(0).chain((0..bytes.len()).filter(|&i| bytes[i] == b' ').map(|i| i + 1));
        let mut best: Option<&str> = None;
        for start in starts {
            let ends = (start..bytes.len()).filter(|&i| bytes[i] == b' ').chain(std::iter::once(bytes.len()));
            for end in ends {
                let Some((base, _)) = self.names.bases.get_key_value(&name[start..end]) else { continue };
                let better = match best {
                    None => true,
                    Some(found) => (base.len(), base.as_str()) > (found.len(), found),
                };
                if !base.is_empty() && better {
                    best = Some(base.as_str());
                }
            }
        }
        best
    }
}

/// Primeiro dígito do ato no id da área: `g3_2`, `c_g1_1`, `cg2_4`.
fn act_digit(id: &str) -> Option<u32> {
    let resto = id.strip_prefix('c').unwrap_or(id);
    let resto = resto.strip_prefix('_').unwrap_or(resto);
    let resto = resto.strip_prefix('g')?;
    let mut chars = resto.chars();
    let digito = chars.next()?.to_digit(10)?;
    // O `_` depois do dígito faz parte do padrão: `g12x` não é ato nenhum.
    chars.next().filter(|&c| c == '_').map(|_| digito)
}

/// Monta os seis dicionários, a volta (pt → en) e, na ordem do arquivo, os pares para o
/// [`GameView::localize`].
fn read_names(raw: &Value) -> (Names, Vec<(String, String)>, ReverseNames) {
    let mut names = Names::default();
    let mut reverse = ReverseNames::default();
    let Some(campos) = raw.as_object() else {
        return (names, Vec::new(), reverse);
    };
    for (chave, valor) in campos {
        let (Some(slot), Some(pares)) = (names.slot_mut(chave), valor.as_object()) else {
            continue;
        };
        for (en, pt) in pares {
            if let Some(pt) = pt.as_str() {
                slot.insert(en.clone(), pt.to_string());
            }
        }
    }
    // A volta só precisa dos quatro dicionários que o tradutor de item usa.
    for (chave, valor) in campos {
        let destino = match chave.as_str() {
            "classes" => &mut reverse.classes,
            "bases" => &mut reverse.bases,
            "uniques" => &mut reverse.uniques,
            "items" => &mut reverse.items,
            _ => continue,
        };
        let Some(pares) = valor.as_object() else { continue };
        for (en, pt) in pares {
            if let Some(pt) = pt.as_str() {
                destino.insert(pt.to_string(), en.clone());
            }
        }
    }

    // Só o texto livre do guia usa isto, e só estes cinco dicionários: classes e bases aparecem em
    // campo próprio, onde a tradução já acontece pelo `game_name`. As missões só existem aqui.
    let mut pares = Vec::new();
    for chave in ["areas", "monsters", "items", "uniques", "quests", "objects"] {
        let Some(dicionario) = campos.get(chave).and_then(Value::as_object) else {
            continue;
        };
        for (en, pt) in dicionario {
            let Some(pt) = pt.as_str() else { continue };
            if en.chars().count() > 3 && !pt.is_empty() && pt != en {
                pares.push((en.clone(), pt.to_string()));
            }
        }
    }
    // Do maior para o menor, para "Clearfell Encampment" ganhar de "Clearfell". A ordenação é
    // estável, então nomes do mesmo tamanho mantêm a ordem do arquivo, como no app em Electron.
    pares.sort_by_key(|(en, _)| std::cmp::Reverse(en.chars().count()));
    (names, pares, reverse)
}

/// Guia com título e notas em inglês onde houver tradução. `None` quando não há nada traduzido.
fn translate_guide(guide: &GuideFile, en: &HashMap<String, StepEn>) -> Option<GuideFile> {
    if en.is_empty() {
        return None;
    }
    let mut out = guide.clone();
    for ato in &mut out.acts {
        for passo in &mut ato.steps {
            let Some(traducao) = en.get(&passo.id) else {
                continue;
            };
            if let Some(title) = &traducao.title {
                passo.title = title.clone();
            }
            if let Some(notes) = &traducao.notes {
                passo.notes = notes.clone();
            }
        }
    }
    Some(out)
}

/// Bônus em inglês. O arquivo é posicional: se o tamanho não casar, fica tudo em português.
fn translate_bonuses(pt: &[CampaignBonus], en: &[BonusEn]) -> Option<Vec<CampaignBonus>> {
    if en.len() != pt.len() {
        return None;
    }
    Some(
        pt.iter()
            .zip(en)
            .map(|(base, traducao)| {
                let mut bonus = base.clone();
                if let Some(title) = &traducao.title {
                    bonus.title = title.clone();
                }
                if let Some(how) = &traducao.how {
                    bonus.how = how.clone();
                }
                if traducao.warn.is_some() {
                    bonus.warn = traducao.warn.clone();
                }
                if let Some(options) = &traducao.options {
                    bonus.options = options.clone();
                }
                bonus
            })
            .collect(),
    )
}

// ─────────────────────────────── a visão com idioma ───────────────────────────────

/// Os dados vistos num idioma de interface e num idioma de jogo. Porte dos `computed` do
/// `DataService`: o guia, os bônus e os nomes mudam com o idioma, o resto não.
#[derive(Debug, Clone, Copy)]
pub struct GameView<'a> {
    pub data: &'a GameData,
    /// Idioma da interface (`ui.lang`): decide o texto do guia e dos bônus.
    pub lang: UiLang,
    /// Idioma do jogo (`ui.gameNames`): decide os nomes de áreas, itens e monstros.
    pub names: GameNames,
}

impl<'a> GameView<'a> {
    /// Guia da campanha no idioma da interface.
    pub fn guide(&self) -> &'a GuideFile {
        match (self.lang, &self.data.guide_en) {
            (UiLang::En, Some(guide)) => guide,
            _ => &self.data.guide_pt,
        }
    }

    /// Bônus permanentes no idioma da interface.
    pub fn bonuses(&self) -> &'a [CampaignBonus] {
        match (self.lang, &self.data.bonuses_en) {
            (UiLang::En, Some(lista)) => lista,
            _ => &self.data.bonuses_pt,
        }
    }

    /// Todos os passos em ordem, com o ato de cada um.
    pub fn all_steps(&self) -> Vec<FlatStep<'a>> {
        self.guide()
            .acts
            .iter()
            .flat_map(|ato| {
                ato.steps.iter().map(move |passo| FlatStep {
                    step: passo,
                    act: ato.act,
                    draft: ato.draft,
                })
            })
            .collect()
    }

    /// Nome da área no idioma do jogo; o id quando a área é desconhecida.
    pub fn area_name(&self, id: &str) -> String {
        if id.is_empty() {
            return String::new();
        }
        let en = self.data.area(id).map_or(id, |area| area.name.as_str());
        self.game_name(en, Some(NameKind::Areas))
    }

    /// Nome do jogo no idioma escolhido para o jogo: ou o inglês oficial, ou o português do poe2db.
    pub fn game_name(&self, en: &str, kind: Option<NameKind>) -> String {
        if self.names == GameNames::En {
            return en.to_string();
        }
        self.data
            .pt_name(en, kind)
            .unwrap_or(en)
            .to_string()
    }

    /// Termo do jogo (raridade, estado do item, categoria) no idioma do jogo.
    pub fn term<'k>(&self, key: &'k str) -> &'k str {
        GAME_TERMS
            .iter()
            .find(|(chave, _, _)| *chave == key)
            .map_or(key, |(_, en, pt)| {
                if self.names == GameNames::Pt {
                    pt
                } else {
                    en
                }
            })
    }

    /// Prepara o texto livre do guia e dos bônus para a tela: tira as marcas (`{mod:...}` vira a frase oficial no
    /// idioma do jogo, `{game:...}` o termo do jogo) e, no modo português, troca os nomes do jogo citados.
    ///
    /// Só troca nome inteiro: `Clearfell` dentro de `Clearfellian` fica como está. A troca é
    /// sequencial, do nome mais longo para o mais curto, como no app em Electron.
    pub fn localize(&self, text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let slot = usize::from(self.names == GameNames::Pt);
        if let Some(done) = self.data.localized.get(slot, text) {
            return done;
        }
        let out = self.localize_now(text);
        self.data.localized.put(slot, text, &out);
        out
    }

    /// O [`GameView::localize`] sem a lembrança.
    fn localize_now(&self, text: &str) -> String {
        // As marcas saem nos dois idiomas: a frase do jogo (`{mod:...}`) e o termo do jogo (`{game:...}`).
        let mut out = text.to_string();
        if out.contains(MOD_OPEN) {
            out = mod_texts(&out, self.names);
        }
        out = crate::i18n::game_words(out, self.names);
        if self.names == GameNames::En {
            return out;
        }
        for (en, pt) in &self.data.pt_pairs {
            if !out.contains(en.as_str()) {
                continue;
            }
            out = replace_whole_words(&out, en, pt);
        }
        out
    }
}

/// Os textos que o [`GameView::localize`] já preparou, um mapa por idioma do jogo. A Campanha pede os mesmos títulos a
/// cada desenho (a cada quadro, com as animações), e em português cada título passava por todos os pares de nomes:
/// ~22 µs cada (medido em 10/12/2026, `docs/OTIMIZACAO.md`). Os dados não mudam depois de abertos, então o texto
/// preparado vale para sempre; passando de [`LOCALIZED_MAX`] textos, o mapa recomeça.
#[derive(Debug, Default)]
struct Localized(Mutex<[HashMap<String, String>; 2]>);

/// Quantos textos o [`Localized`] guarda por idioma, no máximo. O guia inteiro com os bônus tem menos de mil.
const LOCALIZED_MAX: usize = 4_096;

impl Localized {
    fn get(&self, slot: usize, text: &str) -> Option<String> {
        self.0.lock().ok()?[slot].get(text).cloned()
    }

    fn put(&self, slot: usize, text: &str, done: &str) {
        let Ok(mut maps) = self.0.lock() else { return };
        let map = &mut maps[slot];
        if map.len() >= LOCALIZED_MAX {
            map.clear();
        }
        map.insert(text.to_owned(), done.to_owned());
    }
}

/// Uma cópia dos dados começa sem lembrança: é só um atalho, refeito sob pedido.
impl Clone for Localized {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// Troca `de` por `para` só quando `de` não está encostado em letra dos dois lados.
///
/// É o que o app em Electron faz com `(^|[^\p{L}])nome(?![\p{L}])`. A pesquisa de regex em Rust não tem
/// olhar-adiante, então a conferência das bordas é feita à mão — e fica mais barata.
fn replace_whole_words(text: &str, de: &str, para: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut resto = text;
    while let Some(posicao) = resto.find(de) {
        let (antes, achado) = resto.split_at(posicao);
        let depois = &achado[de.len()..];
        let letra_antes = antes.chars().next_back().is_some_and(|c| c.is_alphabetic());
        let letra_depois = depois.chars().next().is_some_and(|c| c.is_alphabetic());
        out.push_str(antes);
        if letra_antes || letra_depois {
            // Encostado em letra: é outra palavra. Anda um nome para frente e segue procurando.
            out.push_str(de);
        } else {
            out.push_str(para);
        }
        resto = depois;
    }
    out.push_str(resto);
    out
}

// ─────────────────────────────── testes ───────────────────────────────

#[cfg(test)]
mod testes {
    use super::*;

    fn dados() -> GameData {
        GameData::load().expect("os dados embutidos precisam abrir")
    }

    #[test]
    fn a_base_dentro_do_nome_do_magico() {
        let dados = dados();
        assert_eq!(dados.base_in_name("Simmering Ultimate Life Flask of the Distiller"), Some("Ultimate Life Flask"));
        assert_eq!(dados.base_in_name("Revitalising Urn Relic of Flowing"), Some("Urn Relic"));
        assert_eq!(dados.base_in_name("Ultimate Life Flask"), Some("Ultimate Life Flask"));
        assert_eq!(dados.base_in_name("Gold Ringed Thing"), None, "só palavra inteira");
        assert_eq!(dados.base_in_name("Pain Guardian"), None);
        assert_eq!(dados.base_in_name(""), None);
        assert_eq!(dados.base_in_name(" "), None);
    }

    /// A procura pelos trechos do nome acha a mesma base que a de antes de 10/12/2026 (cada base no nome), em todas as
    /// bases com palavras antes e depois.
    #[test]
    fn a_base_dentro_do_nome_bate_com_a_procura_antiga() {
        let dados = dados();
        // Cada base já com os espaços em volta, montada uma vez: montando de novo a cada nome, eram milhões de textos.
        let cercadas: Vec<(&str, String)> =
            dados.names.bases.keys().filter(|base| !base.is_empty()).map(|base| (base.as_str(), format!(" {base} "))).collect();
        let antiga = |name: &str| {
            let name = format!(" {name} ");
            cercadas
                .iter()
                .filter(|(_, cercada)| name.contains(cercada.as_str()))
                .map(|(base, _)| *base)
                .max_by_key(|base| (base.len(), *base))
        };
        let mut nomes = vec!["Sacred Ultimate Life Flask of the Fox".to_owned(), "Of the Lynx".to_owned()];
        for base in dados.names.bases.keys().take(400) {
            nomes.push(base.clone());
            nomes.push(format!("Simmering {base}"));
            nomes.push(format!("{base} of the Distiller"));
            nomes.push(format!("Tempered {base} of Flowing"));
            nomes.push(format!("X{base} of Y"));
        }
        for nome in &nomes {
            assert_eq!(dados.base_in_name(nome), antiga(nome), "{nome}");
        }
    }

    #[test]
    fn os_dados_embutidos_abrem() {
        let dados = dados();
        assert_eq!(dados.areas.len(), 101);
        // As 898 do Exile-UI, as 161 da 1.0 do jogo que ele ainda não lista (PoE2DB, 16/12/2026) e as 2 de suporte da
        // 1.0.1 (Scattered Fragments e Toxic Residue; PoE2DB, 26/12/2026).
        assert_eq!(dados.gems.len(), 1061);
        assert!(dados.gem("Scattered Fragments").is_some() && dados.gem("Toxic Residue").is_some());
        let ballistics = dados.gem("Ballistics").expect("uma das novas");
        assert_eq!((ballistics.kind, ballistics.attr), (GemKind::Support, GemAttr::Dex));
        // As da 1.0 do jogo (11/12/2026): entraram as dos Atos 5 e 6 e as da liga, e saíram as dos Interlúdios. Em
        // 26/12/2026 o PoE2DB passou a listar a Gemling Orders, do Ato 5.
        assert_eq!(dados.quests.len(), 95);
        // A 1.0.0c do jogo renomeou a Crimson Copper (PoE2DB, 21/12/2026). O guia não mostra o prêmio destas duas.
        let premio = |missao: &str| dados.quests.iter().find(|q| q.name == missao).map(|q| q.reward.as_str());
        assert_eq!(premio("A Call to Arms"), Some("Sanguar Resin"));
        assert_eq!(premio("Forged in Blood"), Some("Sanguar Resin, Bone Wand"));
        // Os 114 de antes e os 9 que a 1.0.0c do jogo ligou (PoE2DB, 21/12/2026).
        assert_eq!(dados.atlas_maps.len(), 123);
        // Os 579 do poe.ninja e as 3 ligas, as 1.506 bases do Craft e os 1.581 do PoE2DB (comando `figuras`, 04/12/2026),
        // e os 304 da 1.0 do jogo (as bases novas do Craft e os itens novos do site de trade, 11/12/2026). Em
        // 14/12/2026, mais 3 do poe.ninja e 171 do comando `figuras`: os únicos e as gemas da 1.0 que o PoE2DB passou a
        // ter, e as bases novas dos três escudos. Em 16/12/2026, mais 5 do comando `figuras`. Em 21/12/2026, mais 3 do
        // poe.ninja: as três moedas da liga que a 1.0.0c renomeou (Sanguar Resin, Thread e Oil). Em 26/12/2026, mais 3
        // do poe.ninja (as duas essências e o Bat Idol da 1.0.1) e 32 do comando `figuras` (as bases, os únicos e as
        // gemas da 1.0.1).
        assert_eq!(dados.icons.len(), 4212);
        // 83 do arquivo (66 e, desde 28/12/2026, os 17 abissais) + as 6 propriedades do waystone.
        assert_eq!(dados.map_mods.len(), 89);
        assert_eq!(dados.bonuses_pt.len(), 30);
        // Em 21/12/2026, mais 7 que o PoE2DB passou a ter em português (seis gemas e uma runa), e em 22/12/2026, mais um
        // (a gema Reflection). Em 26/12/2026, mais 28 (as bases e as duas gemas da 1.0.1 do jogo) e uma a menos: a
        // "DNT-UNUSED Venerable Defender", que o jogo marca como fora de uso.
        assert_eq!(dados.names.bases.len(), 2382);
        // Cinco nomes que o PoE2DB e o site de trade em português passaram a escrever de outro jeito (26/12/2026).
        assert_eq!(dados.names.bases.get("Sanctuary Sword").map(String::as_str), Some("Espada do Santuário"));
        assert_eq!(dados.names.bases.get("Shield Throw").map(String::as_str), Some("Arremesso de Escudo"));
        // O script antigo guardava 253 bases com o link inteiro (`/pt/Herald of Blood`), e o app nunca as achava.
        assert!(dados.names.bases.keys().all(|nome| !nome.starts_with('/')));
        assert_eq!(dados.names.bases.get("Herald of Blood").map(String::as_str), Some("Arauto Sangrento"));
        // Os seis atos da 1.0 do jogo (até a 0.5 eram quatro atos e três interlúdios).
        assert_eq!(dados.guide_pt.acts.len(), 6);
        let view = dados.view(UiLang::PtBr, GameNames::Pt);
        assert_eq!(view.all_steps().len(), 108);
    }

    /// O que a aba Economia mostra tem o nome oficial em português: as moedas e os itens do câmbio em `items`, as
    /// tábuas em `bases`. Os Bloodvials ficam em inglês, por decisão de quem mantém o app (`docs/LIMITACOES.md`).
    #[test]
    fn os_itens_do_cambio_tem_nome_em_portugues() {
        let nomes = &dados().names;
        for (ingles, portugues) in [
            ("Breachstone", "Pedra de Fenda"),
            ("Kulemak's Invitation", "Convite de Kulemak"),
            ("Preserved Jawbone", "Mandíbula Conservada"),
            ("Perfect Flux", "Fluxo Perfeito"),
            ("The Runefather's Alloy", "A Liga do Pai das Runas"),
            ("Uncut Skill Gem (Level 19)", "Gema de Habilidade Bruta (Nível 19)"),
            ("Dialla's Desire", "Desejo de Dialla"),
        ] {
            assert_eq!(nomes.items.get(ingles).map(String::as_str), Some(portugues), "{ingles}");
        }
        assert_eq!(nomes.bases.get("Overseer Tablet").map(String::as_str), Some("Tábua do Supervisor"));
        assert!(!nomes.items.keys().any(|nome| nome.starts_with("Bloodvial")));
        // Título de divisão da lista do site não é item.
        assert!(!nomes.items.contains_key("Flux") && !nomes.items.contains_key("Reliquary Keys"));
    }

    #[test]
    fn quase_todo_mapa_tem_chefe() {
        let dados = dados();
        let sem_chefe: Vec<&str> =
            dados.atlas_maps.iter().filter(|mapa| mapa.boss.is_empty()).map(|mapa| mapa.name.as_str()).collect();
        assert_eq!(sem_chefe, ["Inferno", "Outlands", "The Monument", "Vaal Village"], "o PoE2DB não diz o deles");
        let academy = dados.atlas_maps.iter().find(|mapa| mapa.id == "academy").unwrap();
        assert_eq!(crate::maps::boss_label(&academy.boss), "Mortin, the Sworn Guardian");
        // Os que a 1.0.0c do jogo ligou (17/12/2026): o id é o da área no log, sem o "Map" (`MapCabaret`).
        let cabaret = crate::maps::map_key("MapCabaret").and_then(|id| dados.atlas_maps.iter().find(|mapa| mapa.id == id));
        assert_eq!(cabaret.map(|mapa| crate::maps::boss_label(&mapa.boss)).as_deref(), Some("Valentino, the Bohemian"));
        for novo in ["cloister", "domicile", "ghetto", "mausoleum", "mezzanine", "plaza", "septic", "wharf"] {
            let mapa = dados.atlas_maps.iter().find(|mapa| mapa.id == novo).unwrap_or_else(|| panic!("falta o {novo}"));
            assert!(!mapa.boss.is_empty(), "{novo}");
        }
        // A 1.0.1 do jogo (23/12/2026) tirou do Mausoleum a parte do Blighted Core: a luta é direto com o Ravaging
        // Blightfiend, e o PoE2DB passou a dizer isso (26/12/2026).
        let mausoleum = dados.atlas_maps.iter().find(|mapa| mapa.id == "mausoleum").unwrap();
        assert_eq!(crate::maps::boss_label(&mausoleum.boss), "Ravaging Blightfiend");
    }

    /// O tipo do passo é lido com folga (desconhecido vira `travel`), então a conferência de que o
    /// guia embutido não tem tipo errado tem de ser um teste.
    #[test]
    fn os_tipos_de_passo_sao_conhecidos() {
        let bruto: Value = serde_json::from_str(GUIDE).unwrap();
        let conhecidos = ["boss", "quest", "travel", "optional", "town"];
        for ato in bruto["acts"].as_array().unwrap() {
            for passo in ato["steps"].as_array().unwrap() {
                let tipo = passo["kind"].as_str().unwrap_or_default();
                assert!(
                    conhecidos.contains(&tipo),
                    "passo {} tem kind {tipo:?}",
                    passo["id"]
                );
            }
        }
    }

    #[test]
    fn o_ato_vem_da_lista_ou_do_id() {
        let dados = dados();
        // Da lista de áreas.
        assert_eq!(dados.act_of("g1_1"), Some(1));
        assert_eq!(dados.act_of("g3_town"), Some(3));
        assert_eq!(dados.act_of("g5_town"), Some(5));
        assert_eq!(dados.act_of("G6_6_2"), Some(6), "o log escreve com maiúscula");
        // Do nome, quando a área não está na lista.
        assert_eq!(dados.act_of("g2_zzz"), Some(2));
        assert_eq!(dados.act_of("c_g4_zzz"), Some(4));
        assert_eq!(dados.act_of("g6_zzz"), Some(6));
        // Nada a dizer.
        assert_eq!(dados.act_of(""), None);
        assert_eq!(dados.act_of("hideout_luxurious"), None);
        assert_eq!(dados.act_of("g2zzz"), None);
        assert_eq!(dados.act_of("c_p2_1"), None);
        // Os Interlúdios saíram na 1.0: o id deles não é mais ato nenhum.
        assert_eq!(dados.act_of("p1_town"), None);
        assert_eq!(dados.act_of("p3_zzz"), None);
    }

    /// As áreas são as do `Client.txt` do autor, com o nível que o jogo escreveu nele.
    #[test]
    fn o_endgame_e_so_o_que_se_sabe_com_certeza() {
        let data = dados();
        for (id, level) in [
            ("MapAugury", 79),
            ("MapHideoutFelled", 65),
            ("G_Endgame_Town", 65),
            ("Abyss_Depths3", 73),
            ("Abyss_Pinnacle", 79),
            ("BreachDomain_01", 82),
            ("ChayulaLeague", 65),
            ("Delirium_HungerBoss", 79),
            ("ExpeditionLogBook_Peninsula", 78),
            ("IncursionHubEndgame", 65),
            ("IncursionTemple", 77),
            ("RitualLeagueBoss", 79),
        ] {
            assert!(data.is_endgame(id, Some(level)), "{id} de nível {level}");
        }
        for (id, level) in [
            ("", 79),
            ("HideoutCanal", 65),
            ("g1_1", 1),
            ("G4_town", 60),
            // O fim do Ato 6 é campanha, mesmo com o nível encostado no do primeiro mapa.
            ("G6_6_2", 64),
            ("G6_town", 64),
            // Encontros e provas do meio da campanha: sem ato, mas de nível baixo.
            ("Abyss_Hub", 22),
            ("Sanctum_1_Foyer", 22),
        ] {
            assert!(!data.is_endgame(id, Some(level)), "{id} de nível {level}");
        }
        assert!(!data.is_endgame("Abyss_Depths3", None), "sem nível não se sabe");
        assert!(data.is_endgame("mapaugury", None), "mapa é mapa");
    }

    #[test]
    fn id_de_area_aceita_maiuscula() {
        let dados = dados();
        assert_eq!(dados.area("G1_1").map(|a| a.act), Some(1));
        assert_eq!(dados.act_of("G1_1"), Some(1));
    }

    /// O app em Electron aceita maiúscula em `isHideout` e não aceita em `isTown`. Parece descuido, mas os
    /// dois leem o mesmo id do log (sempre minúsculo), então o porte mantém igual em vez de
    /// "consertar" e divergir.
    #[test]
    fn cidade_e_hideout() {
        let dados = dados();
        assert!(dados.is_town("g1_town"));
        assert!(dados.is_town("hideout_luxurious"));
        assert!(!dados.is_town("g1_1"));
        assert!(dados.is_hideout("hideout_luxurious"));
        assert!(dados.is_hideout("HideoutLuxurious"));
        assert!(!dados.is_town("HideoutLuxurious"));
        assert!(!dados.is_hideout(""));
    }

    #[test]
    fn o_guia_em_ingles_troca_titulo_e_notas() {
        let dados = dados();
        let pt = dados.view(UiLang::PtBr, GameNames::En);
        let en = dados.view(UiLang::En, GameNames::En);
        let primeiro = |view: GameView<'_>| view.all_steps()[0].step.clone();
        assert_eq!(primeiro(pt).title, "Derrote The Bloated Miller");
        assert_eq!(primeiro(en).title, "Defeat The Bloated Miller");
        // A quantidade de passos não muda com o idioma.
        assert_eq!(pt.all_steps().len(), en.all_steps().len());
    }

    #[test]
    fn os_bonus_seguem_o_idioma_da_interface() {
        let dados = dados();
        let pt = dados.view(UiLang::PtBr, GameNames::En).bonuses()[0].clone();
        let en = dados.view(UiLang::En, GameNames::En).bonuses()[0].clone();
        assert_ne!(pt.how, en.how, "o 'como fazer' tem de mudar de idioma");
        // O que o arquivo em inglês não cobre continua igual.
        assert_eq!(pt.act, en.act);
        assert_eq!(pt.area, en.area);
    }

    #[test]
    fn o_nome_do_jogo_segue_o_idioma_do_jogo() {
        let dados = dados();
        let em_ingles = dados.view(UiLang::PtBr, GameNames::En);
        let em_portugues = dados.view(UiLang::PtBr, GameNames::Pt);
        assert_eq!(em_ingles.area_name("g1_1"), "The Riverbank");
        assert_eq!(em_portugues.area_name("g1_1"), "Margem do Rio");
        // Área desconhecida: devolve o próprio id, nos dois idiomas.
        assert_eq!(em_portugues.area_name("g9_9"), "g9_9");
        assert_eq!(em_portugues.area_name(""), "");
    }

    #[test]
    fn localize_troca_nome_inteiro_e_so_em_portugues() {
        let dados = dados();
        let em_portugues = dados.view(UiLang::PtBr, GameNames::Pt);
        let em_ingles = dados.view(UiLang::PtBr, GameNames::En);
        assert_eq!(
            em_portugues.localize("Siga para The Riverbank agora"),
            "Siga para Margem do Rio agora"
        );
        // Encostado em letra: é outra palavra, fica como está.
        assert_eq!(
            em_portugues.localize("Siga para The Riverbanks"),
            "Siga para The Riverbanks"
        );
        // No idioma do jogo em inglês, não troca nada.
        assert_eq!(
            em_ingles.localize("Siga para The Riverbank"),
            "Siga para The Riverbank"
        );
    }

    /// Os nomes do jogo são os oficiais do poe2db, nos dois idiomas (conferidos em 01/12/2026).
    #[test]
    fn os_nomes_do_jogo_sao_os_oficiais() {
        let dados = dados();
        let missao = |en: &str| dados.quests.iter().find(|q| q.name == en).map(|q| q.name_pt.as_str());
        // O importador antigo juntava inglês e português pela posição, e cada missão levava o nome da vizinha.
        assert_eq!(missao("Treacherous Ground"), Some("Chão Perigoso"));
        assert_eq!(missao("Secrets in the Dark"), Some("Segredos nas Trevas"));
        assert_eq!(missao("The Mysterious Shade"), Some("A Penumbra Misteriosa"));
        // A área com o nome inteiro, como o jogo escreve.
        let em_ingles = dados.view(UiLang::PtBr, GameNames::En);
        let em_portugues = dados.view(UiLang::PtBr, GameNames::Pt);
        assert_eq!(em_ingles.area_name("g2_4_2"), "The Lost City");
        assert_eq!(em_portugues.area_name("g2_4_2"), "A Cidade Perdida");
        assert_eq!(em_ingles.area_name("g2_12"), "Dreadnought");
        assert_eq!(em_portugues.area_name("g2_12"), "Couraçado");
        assert_eq!(em_portugues.term("stat.waystones"), "Pedras-guia");
        // Toda área da campanha tem nome em português, e nenhum nome é o endereço de uma página ("Spirit_Gems").
        assert!(dados.areas.iter().all(|area| dados.pt_name(&area.name, Some(NameKind::Areas)).is_some()));
        let bruto: Value = serde_json::from_str(NAMES_PT).unwrap();
        for (secao, pares) in bruto.as_object().unwrap().iter().filter_map(|(k, v)| Some((k, v.as_object()?))) {
            for (en, pt) in pares {
                assert!(!pt.as_str().unwrap_or("").contains('_'), "{secao}: {en} → {pt}");
            }
        }
    }

    /// Os bônus da campanha mostram a frase oficial do jogo no idioma do jogo, e nenhuma marca sobra na tela.
    #[test]
    fn os_bonus_usam_a_frase_oficial_no_idioma_do_jogo() {
        let dados = dados();
        let titulo = |lang, names| {
            let view = dados.view(lang, names);
            view.localize(&view.bonuses()[0].title)
        };
        assert_eq!(titulo(UiLang::PtBr, GameNames::En), "+10% to Cold Resistance");
        assert_eq!(titulo(UiLang::En, GameNames::Pt), "+10% de resistência a dano de frio");
        for lang in UiLang::ALL {
            for names in [GameNames::En, GameNames::Pt] {
                let view = dados.view(lang, names);
                for bonus in view.bonuses() {
                    let textos = [&bonus.title, &bonus.r#where, &bonus.how].into_iter().chain(&bonus.options);
                    for texto in textos {
                        let pronto = view.localize(texto);
                        assert!(!pronto.contains('{') && !pronto.contains('}'), "{lang:?} {names:?}: {texto} → {pronto}");
                        // Toda frase marcada tem a versão em português oficial.
                        let mut resto = texto.as_str();
                        while let Some(inicio) = resto.find(MOD_OPEN) {
                            let depois = &resto[inicio + MOD_OPEN.len()..];
                            let fim = depois.find('}').expect("marca fechada");
                            assert!(game_texts().contains_key(&depois[..fim]), "sem português oficial: {}", &depois[..fim]);
                            resto = &depois[fim..];
                        }
                    }
                }
            }
        }
        // Opção com várias frases marcadas: todas aparecem, na ordem.
        let view = dados.view(UiLang::PtBr, GameNames::Pt);
        let rakiata = view.bonuses().iter().flat_map(|b| &b.options).find(|o| o.starts_with("Rakiata")).expect("Rakiata");
        assert_eq!(rakiata.matches(MOD_OPEN).count(), 3);
        let pronto = view.localize(rakiata);
        assert!(!pronto.contains(MOD_OPEN) && pronto.matches(" e ").count() >= 1, "{pronto}");
    }

    /// O texto lembrado é o mesmo da conta, um por idioma do jogo, e o mapa recomeça quando enche.
    #[test]
    fn a_traducao_lembrada_e_a_mesma_da_conta() {
        let dados = dados();
        let pt = dados.view(UiLang::PtBr, GameNames::Pt);
        let en = dados.view(UiLang::PtBr, GameNames::En);
        let texto = "Volte para Clearfell Encampment e fale com {game:waystones}";
        for _ in 0..2 {
            assert_eq!(pt.localize(texto), pt.localize_now(texto));
            assert_eq!(en.localize(texto), en.localize_now(texto));
        }
        assert_ne!(pt.localize(texto), en.localize(texto), "um mapa por idioma do jogo");
        for i in 0..LOCALIZED_MAX + 3 {
            let _ = pt.localize(&format!("Clearfell {i}"));
        }
        assert!(dados.localized.0.lock().unwrap()[1].len() <= LOCALIZED_MAX);
        assert_eq!(pt.localize(texto), pt.localize_now(texto));
        assert_eq!(dados.clone().localized.0.lock().unwrap()[1].len(), 0, "a cópia começa sem lembrança");
    }

    /// A tabela de frases do jogo: três colunas, e o português é outro texto.
    #[test]
    fn a_tabela_de_frases_do_jogo_esta_inteira() {
        let linhas: Vec<&str> = GAME_TEXTS.lines().filter(|l| l.contains('\t')).collect();
        assert_eq!(linhas.len(), game_texts().len(), "frase repetida");
        for linha in linhas {
            let campos: Vec<&str> = linha.split('\t').collect();
            assert_eq!(campos.len(), 3, "{linha}");
            assert!(campos.iter().all(|c| !c.trim().is_empty()) && campos[0] != campos[1], "{linha}");
        }
    }

    /// No modo português, o guia troca chefe, missão e item de missão pelo nome oficial.
    #[test]
    fn o_guia_troca_chefes_missoes_e_itens() {
        let dados = dados();
        let view = dados.view(UiLang::PtBr, GameNames::Pt);
        for (en, pt) in [
            ("Derrote Rakkar, the Frozen Talon", "Derrote Rakkar, a Garra Congelada"),
            ("Atravesse The Lost City", "Atravesse A Cidade Perdida"),
            ("na quest Secrets in the Dark", "na quest Segredos nas Trevas"),
            ("pegue a Head of the Winter Wolf", "pegue a Cabeça do Lobo Invernal"),
            ("uma Lesser Adept Rune", "uma Runa do Perito Menor"),
        ] {
            assert_eq!(view.localize(en), pt);
        }
    }

    #[test]
    fn o_nome_mais_longo_ganha() {
        let dados = dados();
        let view = dados.view(UiLang::PtBr, GameNames::Pt);
        // "Clearfell Encampment" tem de ser trocado inteiro, não "Clearfell" + "Encampment".
        assert_eq!(
            view.localize("Volte para Clearfell Encampment"),
            "Volte para Acampamento Clearfell"
        );
    }

    #[test]
    fn o_termo_do_jogo_segue_o_idioma_do_jogo() {
        let dados = dados();
        assert_eq!(dados.view(UiLang::PtBr, GameNames::En).term("rarity.rare"), "Rare");
        assert_eq!(dados.view(UiLang::PtBr, GameNames::Pt).term("rarity.rare"), "Raro");
        // Termo que não existe: devolve a própria chave, como no app em Electron.
        assert_eq!(dados.view(UiLang::PtBr, GameNames::Pt).term("nao.existe"), "nao.existe");
    }

    #[test]
    fn as_propriedades_do_waystone_vem_antes_dos_mods() {
        let dados = dados();
        assert_eq!(dados.map_mods[0].id, "p-rarity");
        assert_eq!(dados.map_mods[0].kind, MapModType::Props);
        assert_eq!(dados.map_mods[0].prop.as_deref(), Some("rarity"));
        assert!(!dados.map_mods[0].legacy);
        // Mod de versão antiga fica marcado; o 000 ("desconhecidos") nunca é antigo.
        let por_id = |id: &str| dados.map_mods.iter().find(|m| m.id == id).unwrap().legacy;
        assert!(!por_id("000"));
        assert!(por_id("001"), "001 saiu dos waystones atuais");
        assert!(!por_id("048"), "048 (Temporal Chains) ainda rola");
        // Na 0.5 o poe2db ainda os lista, mas nenhuma pedra-guia anunciada no site de trade os tinha (06/12/2026).
        for id in ["013", "045", "046"] {
            assert!(por_id(id), "{id} saiu dos waystones da 0.5");
        }
    }

    #[test]
    fn o_opcional_aceita_texto_solto_e_objeto() {
        let solto: GuideOptional = serde_json::from_str("\"só um aviso\"").unwrap();
        assert_eq!(solto.text, "só um aviso");
        assert_eq!(solto.area, None);
        let completo: GuideOptional =
            serde_json::from_str(r#"{"text":"a","en":"b","area":"g1_3"}"#).unwrap();
        assert_eq!(completo.text, "a");
        assert_eq!(completo.en.as_deref(), Some("b"));
        assert_eq!(completo.area.as_deref(), Some("g1_3"));
    }

    /// Etiqueta escrita diferente vale; desconhecida some, em vez de virar `optional` e esconder o passo.
    #[test]
    fn a_etiqueta_desconhecida_do_passo_e_ignorada() {
        let passo: GuideStep = serde_json::from_str(
            r#"{"id":"x","area":"g1_1","title":"t","tags":["leagueStart","Twink","dancar",3,"optional"]}"#,
        )
        .unwrap();
        assert_eq!(passo.tags, [StepTag::LeagueStart, StepTag::Twink, StepTag::Optional]);
        let estranho: GuideStep = serde_json::from_str(r#"{"id":"x","tags":"optional"}"#).unwrap();
        assert!(estranho.tags.is_empty());
        let sem: GuideStep = serde_json::from_str(r#"{"id":"x"}"#).unwrap();
        assert!(sem.tags.is_empty());
    }

    #[test]
    fn valor_estranho_de_enum_cai_no_padrao_sem_derrubar_o_arquivo() {
        let passo: GuideStep =
            serde_json::from_str(r#"{"id":"x","area":"g1_1","kind":"dancar","title":"t"}"#).unwrap();
        assert_eq!(passo.kind, StepKind::Travel);
        assert_eq!(passo.title, "t", "o resto do passo tem de sobreviver");
    }
}
