//! A bancada de craft da aba Ferramentas: o que a tela faz em cima das regras do [`crate::craft`].
//!
//! Porte das contas do `craft.component.ts`: materiais por aba e por nível, o item em construção com o
//! histórico (até 200 passos) e o desfazer, o gasto, a pool com a raridade e o lado que o material e o
//! presságio pedem, as listas de origem (profanados, essências, alloys, outros), o cartão do item pronto para
//! desenhar e o item em texto no formato do jogo. Tudo puro: o sorteio entra por parâmetro.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::craft::{
    self, alloy_materials, bloodvial_materials, bone_materials, emotion_materials, essence_materials, essence_type,
    forgemark_materials, max_sockets, socket_materials, Action,
    ApplyError, ApplyResult, CraftBase, CraftClassData, CraftItem, CraftMod, CraftRow, CraftSocket, Forgemark,
    MatTier, Material, ModLang, ModSource, Omen, PoolGroup, PoolOpts, Rarity, Side, TierMap, FLUXES, OMENS,
};
use super::odds::{self, Odds};
use super::paste::Pasted;
use crate::i18n::UiLang;

/// Quantos passos o desfazer guarda, como no app em Electron.
pub const MAX_HISTORY: usize = 200;
/// A classe que a bancada abre, como no app em Electron.
pub const DEFAULT_SLUG: &str = "Bows";
/// O nível de item com que a bancada abre.
pub const DEFAULT_ILVL: u32 = 82;

// ───────────────────────────── materiais ─────────────────────────────

/// As abas de material.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MatTab {
    #[default]
    Currencies,
    Essences,
    Desecrate,
    Alloys,
    /// As Liquid Emotions, nos jewels.
    Emotions,
    Fluxes,
    /// As moedas de Forgemark da liga da 1.0 do jogo (os Irons, as Hides, os Golds e as de subir tier).
    Forgemarks,
    /// Os Bloodvials da liga da 1.0 do jogo, nas classes que têm Bloodmarks.
    Bloodmarks,
    Sockets,
    Omens,
}

impl MatTab {
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Currencies => "craft.tab.currencies",
            Self::Essences => "craft.tab.essences",
            Self::Desecrate => "craft.tab.desecrate",
            Self::Alloys => "craft.tab.alloys",
            Self::Emotions => "craft.tab.emotions",
            Self::Fluxes => "craft.tab.fluxes",
            Self::Forgemarks => "craft.tab.forgemarks",
            Self::Bloodmarks => "craft.tab.bloodmarks",
            Self::Sockets => "craft.tab.sockets",
            Self::Omens => "craft.tab.omens",
        }
    }
}

/// A ordem dos níveis de um material, de baixo para cima (o `TIER_ORDER` do app em Electron).
pub const fn tier_rank(tier: MatTier) -> u8 {
    match tier {
        MatTier::Lesser => 0,
        MatTier::Normal => 1,
        MatTier::Greater => 2,
        MatTier::Perfect => 3,
        MatTier::Corrupted => 4,
        MatTier::Alloy => 5,
        MatTier::Emotion => 6,
    }
}

/// Um botão da grade: os níveis de um mesmo material (Lesser, Normal, Greater, Perfect...).
#[derive(Debug, Clone, PartialEq)]
pub struct MatGroup {
    pub key: String,
    pub list: Vec<Material>,
}

impl MatGroup {
    /// O material que o botão escolhe: o normal, se houver.
    pub fn main(&self) -> Option<&Material> {
        self.list.iter().find(|m| m.tier == MatTier::Normal).or_else(|| self.list.first())
    }
}

/// Junta pela chave, na ordem em que cada grupo aparece, com os níveis em ordem.
fn group_by(list: &[Material], key: impl Fn(&Material) -> String) -> Vec<MatGroup> {
    let mut out: Vec<MatGroup> = Vec::new();
    for material in list {
        let k = key(material);
        match out.iter_mut().find(|group| group.key == k) {
            Some(group) => group.list.push(material.clone()),
            None => out.push(MatGroup { key: k, list: vec![material.clone()] }),
        }
    }
    for group in &mut out {
        group.list.sort_by_key(|m| tier_rank(m.tier));
    }
    out
}

/// Os materiais de uma classe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Materials {
    pub essences: Vec<Material>,
    pub bones: Vec<Material>,
    pub alloys: Vec<Material>,
    /// As Liquid Emotions, só nos jewels ([`craft::emotion_materials`]).
    pub emotions: Vec<Material>,
    /// Os fluxos ([`FLUXES`]). Vazio nos jewels: nenhum modificador deles é uma resistência elementar para trocar.
    pub fluxes: Vec<Material>,
    /// As moedas de Forgemark que servem na classe ([`craft::forgemark_materials`]).
    pub forgemarks: Vec<Material>,
    /// Os Bloodvials que servem na classe ([`craft::bloodvial_materials`]).
    pub bloodvials: Vec<Material>,
    /// Os soquetáveis e o máximo de soquetes dependem da **base** (ver [`craft::max_sockets`]).
    pub sockets: Vec<Material>,
    pub socket_max: u32,
}

impl Materials {
    pub fn of(data: &CraftClassData, base: &CraftBase) -> Self {
        Self {
            essences: essence_materials(data),
            bones: bone_materials(data),
            alloys: alloy_materials(data),
            emotions: emotion_materials(data),
            fluxes: if data.group == craft::JEWEL_GROUP { Vec::new() } else { FLUXES.clone() },
            forgemarks: forgemark_materials(data),
            bloodvials: bloodvial_materials(data),
            sockets: socket_materials(data, base),
            socket_max: max_sockets(data, base),
        }
    }

    /// Troca de base: só os soquetes mudam.
    fn set_base(&mut self, data: &CraftClassData, base: &CraftBase) {
        self.sockets = socket_materials(data, base);
        self.socket_max = max_sockets(data, base);
    }

    /// Todos (para escurecer o que não serve e para dar nome ao gasto).
    pub fn all(&self) -> impl Iterator<Item = &Material> {
        craft::CURRENCIES
            .iter()
            .chain(&self.essences)
            .chain(&self.alloys)
            .chain(&self.emotions)
            .chain(&self.bones)
            .chain(&self.fluxes)
            .chain(&self.forgemarks)
            .chain(&self.bloodvials)
            .chain(&self.sockets)
    }

    pub fn find(&self, id: &str) -> Option<&Material> {
        self.all().find(|m| m.id == id)
    }

    /// As abas que existem para a classe (sem soquete, sem alloy...). O jewel não tem a de essências nem a de fluxos, e
    /// só ele tem a de emoções.
    pub fn tabs(&self) -> Vec<MatTab> {
        let mut tabs = vec![MatTab::Currencies];
        if !self.emotions.is_empty() {
            tabs.push(MatTab::Emotions);
        }
        if !self.essences.is_empty() {
            tabs.push(MatTab::Essences);
        }
        tabs.push(MatTab::Desecrate);
        if !self.alloys.is_empty() {
            tabs.push(MatTab::Alloys);
        }
        if !self.fluxes.is_empty() {
            tabs.push(MatTab::Fluxes);
        }
        if !self.forgemarks.is_empty() {
            tabs.push(MatTab::Forgemarks);
        }
        if !self.bloodvials.is_empty() {
            tabs.push(MatTab::Bloodmarks);
        }
        if self.socket_max > 0 && !self.sockets.is_empty() {
            tabs.push(MatTab::Sockets);
        }
        tabs.push(MatTab::Omens);
        tabs
    }

    /// Os botões de uma aba. Presságios não são materiais: a aba deles usa [`OMENS`].
    pub fn groups(&self, tab: MatTab) -> Vec<MatGroup> {
        match tab {
            MatTab::Currencies => group_by(&craft::CURRENCIES, |m| format!("{:?}", m.action)),
            MatTab::Essences => group_by(&self.essences, |m| essence_type(&m.name)),
            MatTab::Desecrate if self.bones.is_empty() => Vec::new(),
            MatTab::Desecrate => vec![MatGroup { key: "bones".into(), list: self.bones.clone() }],
            MatTab::Alloys => group_by(&self.alloys, |m| m.name.clone()),
            MatTab::Emotions => group_by(&self.emotions, |m| m.name.clone()),
            MatTab::Fluxes => self.fluxes.iter().map(|m| MatGroup { key: m.id.clone(), list: vec![m.clone()] }).collect(),
            // As três marcas numa linha (Normal, Greater, Perfect), e a de subir tier na dela.
            MatTab::Forgemarks => {
                group_by(&self.forgemarks, |m| if m.mark == Some(Forgemark::Upgrading) { m.id.clone() } else { "forgemark".into() })
            }
            MatTab::Bloodmarks => {
                self.bloodvials.iter().map(|m| MatGroup { key: m.id.clone(), list: vec![m.clone()] }).collect()
            }
            MatTab::Sockets => group_by(&self.sockets, |m| essence_type(&m.name)),
            MatTab::Omens => Vec::new(),
        }
    }

    /// O grupo de um material, na aba dele.
    pub fn group_of(&self, tab: MatTab, id: &str) -> Option<MatGroup> {
        self.groups(tab).into_iter().find(|group| group.list.iter().any(|m| m.id == id))
    }

    /// Os nomes que dão o ícone de cada aba, em ordem de preferência — os mesmos do `tabs` de `craft.component.ts`.
    pub fn tab_icon_names(&self, tab: MatTab) -> Vec<&str> {
        fn names(list: &[Material]) -> Vec<&str> {
            list.iter().map(|m| m.name.as_str()).collect()
        }
        match tab {
            MatTab::Currencies => vec!["Chaos Orb"],
            MatTab::Essences => [names(&self.essences), vec!["Essence of Abrasion"]].concat(),
            // O do meio (Preserved); o jewel só tem o dele.
            MatTab::Desecrate => {
                let osso = self.bones.get(1).or_else(|| self.bones.first());
                osso.map(|m| m.name.as_str()).into_iter().chain(["Preserved Rib"]).collect()
            }
            MatTab::Alloys => self.alloys.first().map(|m| m.name.as_str()).into_iter().collect(),
            MatTab::Emotions => names(&self.emotions),
            MatTab::Fluxes => vec!["Blazing Flux"],
            MatTab::Forgemarks => self.forgemarks.first().map(|m| m.name.as_str()).into_iter().collect(),
            MatTab::Bloodmarks => self.bloodvials.first().map(|m| m.name.as_str()).into_iter().collect(),
            MatTab::Sockets => [names(&self.sockets), vec!["Desert Rune"]].concat(),
            MatTab::Omens => vec!["Omen of Whittling"],
        }
    }
}

impl MatGroup {
    /// Os nomes que dão o ícone do botão do grupo: os níveis, o normal primeiro (o `groupIcon` do app em Electron — o
    /// poe.ninja nem sempre tem todos os níveis).
    pub fn icon_names(&self) -> Vec<&str> {
        let normal = self.list.iter().filter(|m| m.tier == MatTier::Normal);
        let others = self.list.iter().filter(|m| m.tier != MatTier::Normal);
        normal.chain(others).map(|m| m.name.as_str()).collect()
    }
}

/// Os nomes que dão o ícone de um material: o dele e o do tipo sem Lesser/Greater/Perfect, para o nível que não
/// tem imagem (o `matIcon` do app em Electron).
pub fn material_icon_names(name: &str) -> [String; 2] {
    [name.to_owned(), essence_type(name)]
}

/// O caminho do ícone no `icons.json` (nome em inglês, minúsculo → arquivo) para o primeiro nome da lista que tiver um
/// — porte do `iconOf`/`iconAny` de `craft-data.service.ts`. As ligas (`... Alloy`), que o poe.ninja não lista, caem
/// para o ícone da Sovereign Alloy. (Lá, sem ícone local, ainda havia a imagem no site do jogo; o porte não pede.)
pub fn icon_path<'i, 'n>(icons: &'i HashMap<String, String>, names: impl IntoIterator<Item = &'n str>) -> Option<&'i str> {
    names.into_iter().find_map(|name| {
        let own = icons.get(&name.to_lowercase());
        let alloy = || name.ends_with("Alloy").then(|| icons.get("sovereign alloy")).flatten();
        own.or_else(alloy).map(String::as_str)
    })
}

/// O nível escrito do material, a partir do nome dele e do nome do tipo, os dois já no idioma do jogo:
/// `Greater Orb of Transmutation` − `Orb of Transmutation` = `Greater`; `Orbe da Transmutação Maior` −
/// `Orbe da Transmutação` = `Maior`. Vazio quando é o próprio tipo.
pub fn tier_label(shown: &str, shown_type: &str) -> String {
    if shown_type.is_empty() || !shown.contains(shown_type) {
        return String::new();
    }
    shown.replacen(shown_type, " ", 1).split_whitespace().collect::<Vec<_>>().join(" ")
}

// ───────────────────────────── sorteio ─────────────────────────────

/// Gerador de números da bancada (xorshift64*). A semente vem de quem chama: aqui não há relógio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    /// Um número em `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let out = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (out >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Default for Rng {
    fn default() -> Self {
        Self::new(0)
    }
}

// ───────────────────────────── a bancada ─────────────────────────────

/// Um passo do histórico: como o item e o gasto estavam antes.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub item: CraftItem,
    pub used: Vec<(String, u32)>,
    pub label: String,
}

/// O que um material fez no item.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub added: Vec<CraftMod>,
    pub removed: Vec<CraftMod>,
    pub rerolled: bool,
    /// Os presságios gastos (os que valem para o material), para a tela tirá-los da mão.
    pub omens: Vec<&'static str>,
}

/// O item em construção, com o que veio antes.
#[derive(Debug, Clone, PartialEq)]
pub struct Bench {
    pub data: CraftClassData,
    pub materials: Materials,
    pub tiers: TierMap,
    /// A base escolhida (nome em inglês).
    pub base: String,
    pub ilvl: u32,
    pub item: CraftItem,
    pub history: Vec<Step>,
    /// O que foi usado, na ordem do primeiro uso: id do material (ou do presságio) e quantas vezes.
    pub used: Vec<(String, u32)>,
    /// O item colado do jogo de que a bancada partiu: o [`Bench::reset`] volta a ele. `None` = partiu de uma base normal.
    pub start: Option<CraftItem>,
    /// O item colado é espelhado: o jogo não deixa mexer nele, como no corrompido (o `item.corrupted` também fica ligado).
    pub mirrored: bool,
}

impl Bench {
    /// A bancada de uma classe, com a base de nível mais alto. `None` quando a classe não existe.
    pub fn open(slug: &str, ilvl: u32) -> Option<Self> {
        let data = craft::class_data(slug)?;
        Some(Self::with(data, ilvl))
    }

    pub fn with(data: CraftClassData, ilvl: u32) -> Self {
        let base = sorted_bases(&data).first().map(|base| base.name.clone()).unwrap_or_default();
        let item = fresh(&data, &base, ilvl);
        let materials = Materials::of(&data, &item.base);
        let tiers = craft::tier_map(&data);
        Self {
            data,
            materials,
            tiers,
            base,
            ilvl: ilvl.clamp(1, 100),
            item,
            history: Vec::new(),
            used: Vec::new(),
            start: None,
            mirrored: false,
        }
    }

    /// A bancada com o item colado do jogo ([`craft::paste`]) como ponto de partida, sem histórico e sem gasto.
    pub fn from_pasted(pasted: Pasted) -> Self {
        let Pasted { data, item, mirrored, .. } = pasted;
        let mut bench = Self::with(data, item.ilvl);
        bench.pick_base(&item.base.name);
        bench.start = Some(item.clone());
        bench.item = item;
        bench.mirrored = mirrored;
        bench
    }

    /// As bases da classe, da de nível mais alto para a mais baixa.
    pub fn bases(&self) -> Vec<&CraftBase> {
        sorted_bases(&self.data)
    }

    /// Começa de novo, sem histórico e sem gasto: o item colado como ele veio ou, sem item colado, o normal da base. O
    /// nível é o de agora nos dois casos.
    pub fn reset(&mut self) {
        self.item = match &self.start {
            Some(start) => CraftItem { ilvl: self.ilvl, ..start.clone() },
            None => fresh(&self.data, &self.base, self.ilvl),
        };
        self.history.clear();
        self.used.clear();
    }

    /// Troca a base e começa do item normal dela: o item colado sai.
    pub fn pick_base(&mut self, name: &str) {
        if self.data.bases.iter().any(|base| base.name == name) {
            self.base = name.to_owned();
            self.start = None;
            self.mirrored = false;
            self.reset();
            self.materials.set_base(&self.data, &self.item.base);
        }
    }

    /// O nível do item (1 a 100). Vale para o item de agora, sem apagar o que já foi feito.
    pub fn set_ilvl(&mut self, ilvl: u32) {
        self.ilvl = ilvl.clamp(1, 100);
        self.item.ilvl = self.ilvl;
    }

    pub fn set_sockets(&mut self, sockets: u32) {
        let sockets = sockets.min(self.materials.socket_max);
        self.item.sockets = sockets;
        self.item.socketed.truncate(sockets as usize);
    }

    fn remember(&mut self, label: &str) {
        if self.history.len() >= MAX_HISTORY {
            self.history.remove(0);
        }
        self.history.push(Step { item: self.item.clone(), used: self.used.clone(), label: label.to_owned() });
    }

    fn spend(&mut self, id: &str) {
        match self.used.iter_mut().find(|(used, _)| used == id) {
            Some((_, n)) => *n += 1,
            None => self.used.push((id.to_owned(), 1)),
        }
    }

    /// Usa o material no item, com os presságios ativos. Só os que valem para o material agem e são gastos (entram no
    /// gasto, cada um uma vez); os outros continuam ativos, como no jogo. Combinação inválida recusa o uso (ver
    /// [`craft::apply`]).
    pub fn apply(&mut self, mat: &Material, omens: &[&Omen], rnd: &mut dyn FnMut() -> f64) -> Result<Applied, ApplyError> {
        self.apply_on(mat, omens, None, rnd)
    }

    /// Como [`Bench::apply`], no modificador que o jogador escolheu (`target`, o identificador dele): o sufixo que o
    /// Bloodvial troca ([`craft::apply_on`]).
    pub fn apply_on(
        &mut self,
        mat: &Material,
        omens: &[&Omen],
        target: Option<u64>,
        rnd: &mut dyn FnMut() -> f64,
    ) -> Result<Applied, ApplyError> {
        match craft::apply_on(&self.item, &self.data, mat, omens, target, rnd) {
            ApplyResult::Err(err) => Err(err),
            ApplyResult::Ok { item, added, removed, rerolled } => {
                self.remember(&mat.name);
                self.item = item;
                self.spend(&mat.id);
                let mut spent: Vec<&'static str> = Vec::new();
                for omen in craft::omens_for(omens, mat) {
                    if !spent.contains(&omen.id) {
                        self.spend(omen.id);
                        spent.push(omen.id);
                    }
                }
                Ok(Applied { added, removed, rerolled, omens: spent })
            }
        }
    }

    /// Põe no item o modificador escolhido na lista da Pool ([`craft::add_manual`]). Entra no histórico, como um passo
    /// (`manual`), e não no gasto: não sai moeda nenhuma.
    pub fn add_manual(&mut self, row: &CraftRow, rnd: &mut dyn FnMut() -> f64) -> Result<CraftMod, ApplyError> {
        match craft::add_manual(&self.item, row, rnd) {
            ApplyResult::Err(err) => Err(err),
            ApplyResult::Ok { item, added, .. } => {
                let novo = added.into_iter().next().ok_or(ApplyError { key: "craft.err.full", n: None })?;
                self.remember("manual");
                self.item = item;
                Ok(novo)
            }
        }
    }

    /// Volta um passo. `false` quando não há o que desfazer.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.history.pop() else { return false };
        self.item = step.item;
        self.used = step.used;
        true
    }

    /// Tira a runa do soquete `index`.
    pub fn unsocket(&mut self, index: usize) -> bool {
        if index >= self.item.socketed.len() {
            return false;
        }
        self.remember("unsocket");
        self.item.socketed.remove(index);
        true
    }

    /// Reforja o item na Forgemaster's Bench: as marcas de Forgemark viram o que prometem ([`craft::reforge`]). Entra no
    /// histórico (`reforge`) e não no gasto: o custo da reforja no jogo não foi conferido.
    pub fn reforge(&mut self, rnd: &mut dyn FnMut() -> f64) -> Result<Applied, ApplyError> {
        match craft::reforge(&self.item, &self.data, rnd) {
            ApplyResult::Err(err) => Err(err),
            ApplyResult::Ok { item, added, removed, rerolled } => {
                self.remember("reforge");
                self.item = item;
                Ok(Applied { added, removed, rerolled, omens: Vec::new() })
            }
        }
    }

    /// O item tem marca de Forgemark à espera da reforja.
    pub fn forgemarks(&self) -> bool {
        craft::has_forgemarks(&self.item)
    }

    /// O primeiro profanado por revelar, se houver.
    pub fn unrevealed(&self) -> bool {
        craft::first_unrevealed(&self.item).is_some()
    }

    /// As opções da revelação, sorteadas agora.
    pub fn reveal_options(&self, rnd: &mut dyn FnMut() -> f64) -> Vec<CraftRow> {
        craft::reveal_options(&self.item, &self.data, rnd).into_iter().cloned().collect()
    }

    /// Conta um presságio usado fora de uma moeda (Abyssal Echoes, ao rerrolar a revelação).
    pub fn spend_omen(&mut self, id: &str) {
        self.spend(id);
    }

    /// Revela com a opção escolhida.
    /// De onde vem uma opção da revelação, para o selo dela.
    pub fn reveal_origin(&self, row: &CraftRow) -> RevealOrigin {
        if let Some(lord) = row.lord.as_deref().filter(|lord| !lord.is_empty()) {
            return RevealOrigin::Lord(lord_name(lord));
        }
        let otherworldly = self
            .data
            .sources
            .iter()
            .filter(|source| source.id == "otherworldly")
            .any(|source| source.rows.iter().any(|other| other.id == row.id));
        if otherworldly {
            RevealOrigin::Otherworldly
        } else {
            RevealOrigin::Regular(craft::tier_of(&self.tiers, row))
        }
    }

    pub fn reveal(&mut self, row: &CraftRow, rnd: &mut dyn FnMut() -> f64) -> Option<CraftMod> {
        let (item, added) = craft::reveal(&self.item, row, rnd)?;
        self.remember("reveal");
        self.item = item;
        Some(added)
    }

    /// O gasto, do mais usado para o menos usado.
    pub fn used_list(&self) -> Vec<(String, u32)> {
        let mut list = self.used.clone();
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        list
    }

    pub fn used_count(&self) -> u32 {
        self.used.iter().map(|(_, n)| n).sum()
    }

    /// O nome em inglês de um material ou presságio do gasto.
    pub fn used_name(&self, id: &str) -> String {
        self.materials
            .find(id)
            .map(|m| m.name.clone())
            .or_else(|| craft::omen(id).map(|o| o.name.to_owned()))
            .unwrap_or_else(|| id.to_owned())
    }

    /// A pool para a próxima adição, com o material escolhido e os presságios ativos. Porte do `pool` computado do app
    /// em Electron.
    ///
    /// Com um material que põe um modificador só da pool, a chance de cada linha é a mesma da aba Chances
    /// ([`odds::row_chances`]): o Chaos conta a pool que sobra depois de tirar um, o lado do Exalted e o
    /// Homogenising valem. Sem essa conta (Alchemy, material que não serve agora, nenhum material), a pool da raridade
    /// que o material dá, com o lado do presságio. Até 08/12/2026 a Pool usava o item de antes do Chaos (num raro
    /// cheio, tudo saía com chance 0), tomava o lado do Erasure, que diz o que sai, pelo lado do que entra e ignorava o
    /// Homogenising.
    pub fn pool(&self, mat: Option<&Material>, omens: &[&Omen]) -> (Vec<PoolGroup>, f64) {
        if let Some(chances) = mat.and_then(|m| odds::row_chances(&self.item, &self.data, m, omens)) {
            return craft::pool_groups_with(&self.item, &self.data, &chances);
        }
        let action = mat.map(|m| m.action);
        let adds = action.is_none_or(|a| {
            matches!(a, Action::Transmute | Action::Augment | Action::Regal | Action::Alchemy | Action::Chaos | Action::Exalt)
        });
        // O Alchemy serve no normal e no mágico, e os modificadores do mágico não ficam (só o fraturado): a pool é a do
        // item sem eles, já raro.
        let alchemy = action == Some(Action::Alchemy) && self.item.rarity != Rarity::Rare;
        let rarity = match (self.item.rarity, action) {
            (Rarity::Normal | Rarity::Magic, Some(Action::Alchemy)) => Rarity::Rare,
            (Rarity::Normal, _) => Rarity::Magic,
            (Rarity::Magic, Some(Action::Regal)) => Rarity::Rare,
            (rarity, _) => rarity,
        };
        // O presságio de lado diz o que entra no Exalted e no Alchemy (o primeiro dos quatro); no Chaos, o Erasure diz
        // o que sai.
        let side = match action {
            Some(action) if adds && action != Action::Chaos => craft::side_of(&craft::omens_for_action(omens, action)),
            _ => None,
        };
        let min_lvl = if adds { mat.map_or(0, |m| m.min_lvl) } else { 0 };
        let limpo: CraftItem;
        let item = if alchemy {
            let mut copia = self.item.clone();
            copia.mods.retain(|m| m.fractured);
            limpo = copia;
            &limpo
        } else {
            &self.item
        };
        craft::pool_groups(item, &self.data, PoolOpts { min_lvl, side, rarity: Some(rarity) })
    }

    /// As chances do material escolhido (com os presságios ativos) no item de agora, e a de pelo menos um dos alvos
    /// sair. `None` quando o material não serve agora ou não sorteia modificador.
    pub fn odds(&self, mat: &Material, omens: &[&Omen], targets: &HashSet<String>) -> Option<(Odds, f64)> {
        odds::odds_for_targets(&self.item, &self.data, mat, omens, targets)
    }

    /// O item em texto, no formato que o jogo copia (para colar em outras ferramentas). Sempre em inglês.
    ///
    /// Como no Ctrl+C do jogo: o item normal e o mágico têm **uma** linha de nome (o mágico, com os afixos); o raro, o
    /// nome e a base (aqui o nome é a própria base: a bancada não sorteia nome). Depois do nível vêm as runas, os
    /// implícitos da base (`... (implicit)`), os modificadores e, no item corrompido, `Corrupted`. A bancada não rola o
    /// implícito: o que tem faixa sai com ela (`+(10-15) to Strength (implicit)`). Até 08/12/2026 o normal e o mágico
    /// repetiam a base numa segunda linha, e os implícitos e o `Corrupted` não saíam.
    pub fn copy_text(&self) -> String {
        let item = &self.item;
        let view = item_view(item, &self.tiers, ModLang::En);
        let rarity = match item.rarity {
            Rarity::Rare => "Rare",
            Rarity::Magic => "Magic",
            Rarity::Normal => "Normal",
        };
        let mut lines = vec![
            // O nome da classe no jogo (`Body Armours`), não o do arquivo de dados (`Body_Armours_str`).
            format!("Item Class: {}", craft::class_name_en(&self.data.slug)),
            format!("Rarity: {rarity}"),
            view.name,
        ];
        if item.rarity == Rarity::Rare {
            lines.push(item.base.name.clone());
        }
        lines.push("--------".to_owned());
        lines.push(format!("Item Level: {}", item.ilvl));
        if !item.socketed.is_empty() {
            lines.push("--------".to_owned());
            lines.extend(item.socketed.iter().map(|rune| format!("{} (rune)", rune.en)));
        }
        let implicits: Vec<String> = item
            .base
            .implicit
            .iter()
            .filter(|line| !line.to_lowercase().contains("hidden"))
            .map(|line| format!("{} (implicit)", RANGE_DASH.replace_all(line, "($1-$2)")))
            .collect();
        if !implicits.is_empty() {
            lines.push("--------".to_owned());
            lines.extend(implicits);
        }
        if !item.mods.is_empty() {
            lines.push("--------".to_owned());
            for m in &item.mods {
                lines.push(if m.unrevealed {
                    "(unrevealed desecrated modifier)".to_owned()
                } else if m.fractured {
                    format!("{} (fractured)", craft::mod_text(m, ModLang::En))
                } else {
                    craft::mod_text(m, ModLang::En)
                });
            }
        }
        if item.corrupted {
            lines.push("--------".to_owned());
            lines.push("Corrupted".to_owned());
        }
        lines.join("\n")
    }
}

fn sorted_bases(data: &CraftClassData) -> Vec<&CraftBase> {
    let mut bases: Vec<&CraftBase> = data.bases.iter().collect();
    bases.sort_by_key(|base| std::cmp::Reverse(base.lvl));
    bases
}

/// Os modificadores (pelo identificador) que o material pode tirar do item agora, com os presságios ativos: é o que o
/// jogo acende antes de o jogador gastar a moeda. Cada um sai com a mesma chance (com um só, ele sai com certeza).
/// Vazio quando o material não tira nada, ou não serve agora ([`craft::why_not`]).
pub fn at_risk(item: &CraftItem, data: &CraftClassData, mat: &Material, omens: &[&Omen]) -> Vec<u64> {
    if craft::why_not(item, data, mat, omens).is_some() {
        return Vec::new();
    }
    craft::removal_candidates(item, mat, omens).into_iter().map(|k| item.mods[k].uid).collect()
}

/// Os modificadores (pelo identificador) entre os quais o jogador escolhe ao usar o material: os sufixos que o Bloodvial
/// pode trocar e os modificadores que a moeda de Forgemark pode marcar. Vazio para o material que não pede escolha, ou
/// que não serve agora ([`craft::why_not`]).
pub fn pick_targets(item: &CraftItem, data: &CraftClassData, mat: &Material) -> Vec<u64> {
    if craft::why_not(item, data, mat, &[]).is_some() {
        return Vec::new();
    }
    let alvos = match (mat.action, mat.mark) {
        (Action::Bloodmark, _) => craft::bloodmark_targets(item),
        (Action::Forgemark, Some(mark)) => craft::forgemark_targets(item, data, mark),
        _ => return Vec::new(),
    };
    alvos.into_iter().map(|k| item.mods[k].uid).collect()
}

/// O item normal, sem modificadores, de uma base e um nível (a base que não existe cai na primeira da classe). É o
/// "base nova" do planejador.
pub fn fresh(data: &CraftClassData, base: &str, ilvl: u32) -> CraftItem {
    let base = data.bases.iter().find(|b| b.name == base).or_else(|| data.bases.first()).cloned().unwrap_or_default();
    CraftItem {
        slug: data.slug.clone(),
        sockets: max_sockets(data, &base),
        base,
        ilvl: ilvl.clamp(1, 100),
        rarity: Rarity::Normal,
        mods: Vec::new(),
        corrupted: false,
        socketed: Vec::new(),
    }
}

// ───────────────────────────── o cartão do item ─────────────────────────────

/// Uma linha de modificador no cartão.
#[derive(Debug, Clone, PartialEq)]
pub struct ModLine {
    pub uid: u64,
    pub text: String,
    pub tier: u32,
    /// O nome do afixo (para o nome do item mágico).
    pub name: String,
    pub fractured: bool,
    pub unrevealed: bool,
    pub origin: ModSource,
    pub lord: String,
    /// A marca de Forgemark à espera da reforja. Com a normal, a Greater e a Perfect, a linha é a própria marca
    /// ([`craft::is_mark_slot`]): o texto é o dela, e o tier não vale.
    pub forgemark: Option<Forgemark>,
}

/// O item como a tela desenha.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    pub name: String,
    pub base: String,
    /// A imagem da base, no caminho que os dados usam (`icons/bases/...webp`); vazio quando o PoE2DB não tinha.
    pub img: String,
    pub rarity: Rarity,
    pub props: Vec<String>,
    pub req: String,
    pub implicit: Vec<String>,
    pub pre: Vec<ModLine>,
    pub suf: Vec<ModLine>,
    pub free_pre: usize,
    pub free_suf: usize,
    /// Quantos cabem em cada lado (prefixos, sufixos) no item, nesta raridade ([`craft::item_caps`]).
    pub max: [usize; 2],
    pub ilvl: u32,
    pub corrupted: bool,
    /// Um por soquete: a runa, ou vazio.
    pub sockets: Vec<Option<CraftSocket>>,
}

/// Monta o cartão. `lang` é o idioma do jogo.
pub fn item_view(item: &CraftItem, tiers: &TierMap, lang: ModLang) -> ItemView {
    let pt = lang == ModLang::Pt;
    let line = |m: &CraftMod| ModLine {
        uid: m.uid,
        text: craft::mod_text(m, lang),
        tier: craft::tier_of(tiers, &m.row),
        name: m.row.name.as_ref().map(|name| if pt { name.pt.clone() } else { name.en.clone() }).unwrap_or_default(),
        fractured: m.fractured,
        unrevealed: m.unrevealed,
        origin: m.src,
        lord: m.row.lord.clone().unwrap_or_default(),
        forgemark: m.forgemark,
    };
    let pre: Vec<ModLine> = item.mods.iter().filter(|m| m.row.gen == Side::Prefix).map(line).collect();
    let suf: Vec<ModLine> = item.mods.iter().filter(|m| m.row.gen == Side::Suffix).map(line).collect();
    let max = craft::item_caps(item, item.rarity);
    let base = if pt && !item.base.pt.is_empty() { item.base.pt.clone() } else { item.base.name.clone() };
    let name = if item.rarity == Rarity::Magic {
        [pre.first().map(|m| m.name.as_str()), Some(base.as_str()), suf.first().map(|m| m.name.as_str())]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        base.clone()
    };
    let props = if pt && !item.base.pt_props.is_empty() { &item.base.pt_props } else { &item.base.props };
    let implicit = if pt && !item.base.pt_implicit.is_empty() { &item.base.pt_implicit } else { &item.base.implicit };
    ItemView {
        name,
        base,
        img: item.base.img.clone(),
        rarity: item.rarity,
        props: props.iter().filter(|p| !p.to_lowercase().contains("movement speed")).cloned().collect(),
        req: item.base.req.clone(),
        implicit: implicit.iter().filter(|l| !l.to_lowercase().contains("hidden")).map(|l| ranges(l)).collect(),
        free_pre: max[0].saturating_sub(pre.len()),
        free_suf: max[1].saturating_sub(suf.len()),
        pre,
        suf,
        max,
        ilvl: item.ilvl,
        corrupted: item.corrupted,
        sockets: (0..item.sockets as usize).map(|i| item.socketed.get(i).cloned()).collect(),
    }
}

// ───────────────────────────── a pool e as origens ─────────────────────────────

/// Filtro de lado da pool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SideFilter {
    #[default]
    All,
    Prefix,
    Suffix,
}

impl SideFilter {
    pub fn lets(self, side: Side) -> bool {
        match self {
            Self::All => true,
            Self::Prefix => side == Side::Prefix,
            Self::Suffix => side == Side::Suffix,
        }
    }
}

static RANGE_DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^)—]*)—([^)]*)\)").expect("padrão fixo"));

/// O texto de uma linha com as faixas `(a—b)` escritas `a–b`, no idioma do jogo.
pub fn row_text(row: &CraftRow, lang: ModLang) -> String {
    ranges(if lang == ModLang::Pt && !row.pt.is_empty() { &row.pt } else { &row.en })
}

/// As faixas `(a—b)` de um texto escritas `a–b`, como o jogo mostra.
pub fn ranges(text: &str) -> String {
    RANGE_DASH.replace_all(text, "$1–$2").into_owned()
}

/// Os tipos da pool que passam pelo filtro de lado e pela busca (no idioma do jogo ou em inglês). A busca olha todos
/// os tiers do tipo: em português o texto pode mudar de um tier para outro (singular e plural).
pub fn pool_shown<'g>(groups: &'g [PoolGroup], side: SideFilter, query: &str, lang: ModLang) -> Vec<&'g PoolGroup> {
    let query = query.trim().to_lowercase();
    groups
        .iter()
        .filter(|group| side.lets(group.gen))
        .filter(|group| {
            query.is_empty()
                || group.rows.iter().any(|(row, _)| {
                    craft::generic_text(row, lang).to_lowercase().contains(&query)
                        || craft::generic_text(row, ModLang::En).to_lowercase().contains(&query)
                        || craft::tag_matches(row, &query)
                })
        })
        .collect()
}

/// Um tipo de modificador ([`craft::mod_type`]) de uma lista de origem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginRow {
    pub key: String,
    pub gen: Side,
    pub text: String,
    pub lords: Vec<String>,
}

fn sort_origin(rows: &mut [OriginRow]) {
    rows.sort_by_key(|row| (row.gen != Side::Prefix, row.text.clone()));
}

/// "Profanados": os modificadores que só saem por profanação, um por tipo, com os lordes.
pub fn desecrated_list(data: &CraftClassData, side: SideFilter, query: &str, lang: ModLang) -> Vec<OriginRow> {
    let query = query.trim().to_lowercase();
    let mut out: Vec<OriginRow> = Vec::new();
    for row in &data.desecrated {
        let key = craft::mod_type(row).into_owned();
        let index = match out.iter().position(|o| o.key == key) {
            Some(index) => index,
            None => {
                out.push(OriginRow { key, gen: row.gen, text: craft::generic_text(row, lang), lords: Vec::new() });
                out.len() - 1
            }
        };
        if let Some(lord) = row.lord.as_ref().filter(|l| !l.is_empty()) {
            if !out[index].lords.contains(lord) {
                out[index].lords.push(lord.clone());
            }
        }
    }
    out.retain(|o| side.lets(o.gen) && (query.is_empty() || o.text.to_lowercase().contains(&query)));
    sort_origin(&mut out);
    out
}

/// Um tipo de essência (ou de alloy, ou de emoção) e o que cada nível dele garante nesta classe.
#[derive(Debug, Clone, PartialEq)]
pub struct OriginGroup {
    /// O tipo, em inglês (`Essence of Abrasion`).
    pub kind: String,
    /// O material de cada nível e a linha garantida; a emoção de lado sorteado vem duas vezes, uma por lado.
    pub rows: Vec<(Material, CraftRow)>,
}

/// "Essências", "Alloys" e "Emoções": o que cada material garante. `shown` dá o nome no idioma do jogo, para a busca.
pub fn origin_groups(mats: &[Material], side: SideFilter, query: &str, lang: ModLang, shown: &dyn Fn(&str) -> String) -> Vec<OriginGroup> {
    let query = query.trim().to_lowercase();
    group_by(mats, |m| essence_type(&m.name))
        .into_iter()
        .map(|group| OriginGroup {
            kind: group.key.clone(),
            rows: group.list.iter().flat_map(|m| m.rows().map(|row| (m.clone(), row.clone()))).collect(),
        })
        .filter(|group| {
            group.rows.iter().any(|(_, row)| side.lets(row.gen))
                && (query.is_empty()
                    || shown(&group.kind).to_lowercase().contains(&query)
                    || group.rows.iter().any(|(_, row)| row_text(row, lang).to_lowercase().contains(&query)))
        })
        .collect()
}

/// Uma fonte da aba "Outros" (influência, Árvore Gênese, Otherworldly, implícitos de Vaal...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherSource {
    pub id: String,
    pub title: String,
    pub rows: Vec<OriginRow>,
}

pub fn other_list(data: &CraftClassData, query: &str, lang: ModLang) -> Vec<OtherSource> {
    let query = query.trim().to_lowercase();
    data.sources
        .iter()
        .map(|source| {
            let mut rows: Vec<OriginRow> = Vec::new();
            for row in &source.rows {
                let key = craft::mod_type(row).into_owned();
                if !rows.iter().any(|o| o.key == key) {
                    rows.push(OriginRow { key, gen: row.gen, text: craft::generic_text(row, lang), lords: Vec::new() });
                }
            }
            rows.retain(|o| query.is_empty() || o.text.to_lowercase().contains(&query));
            sort_origin(&mut rows);
            let title = if lang == ModLang::Pt && !source.title.pt.is_empty() { &source.title.pt } else { &source.title.en };
            OtherSource { id: source.id.clone(), title: title.clone(), rows }
        })
        .filter(|source| !source.rows.is_empty())
        .collect()
}

// ───────────────────────────── números e nomes ─────────────────────────────

/// Uma chance de 0 a 1 em porcentagem com duas casas, na escrita do idioma da interface (`12,34%`).
pub fn pct(chance: f64, lang: UiLang) -> String {
    let text = format!("{:.2}%", chance * 100.0);
    match lang {
        UiLang::PtBr => text.replace('.', ","),
        UiLang::En => text,
    }
}

/// Um número com `decimals` casas, na escrita do idioma da interface (`12,5` ou `12.5`).
pub fn number(value: f64, decimals: usize, lang: UiLang) -> String {
    let text = format!("{value:.decimals$}");
    match lang {
        UiLang::PtBr => text.replace('.', ","),
        UiLang::En => text,
    }
}

/// Em quantos usos a tela mostra a chance de acertar.
pub const TRY_COUNTS: [u32; 3] = [5, 10, 20];

/// O que a tela diz sobre os alvos: a chance por uso, quantos usos em média e a chance em 5, 10 e 20 usos.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetOdds {
    pub each: f64,
    /// `None` quando nenhum alvo pode sair.
    pub tries: Option<f64>,
    pub within: Vec<(u32, f64)>,
}

/// A conta dos alvos a partir da chance de acertar pelo menos um em cada uso (repetindo do mesmo item).
pub fn target_odds(each: f64) -> TargetOdds {
    let each = if each.is_finite() { each.clamp(0.0, 1.0) } else { 0.0 };
    TargetOdds {
        each,
        tries: odds::expected_tries(each),
        within: TRY_COUNTS.iter().map(|n| (*n, odds::chance_in(each, *n))).collect(),
    }
}

/// O nome do lorde do Abismo com a primeira letra maiúscula.
/// A origem de uma opção da revelação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevealOrigin {
    /// Exclusivo de um lorde do Abismo; o nome já com a inicial maiúscula.
    Lord(String),
    /// Otherworldly, que só o Altered Collarbone traz.
    Otherworldly,
    /// Modificador comum da classe, com o tier (T1 = o mais alto).
    Regular(u32),
}

pub fn lord_name(lord: &str) -> String {
    let mut letters = lord.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Os presságios que servem para um material (ou todos, sem material).
pub fn omens_for(mat: Option<&Material>) -> Vec<&'static Omen> {
    OMENS.iter().filter(|omen| mat.is_none_or(|m| omen.applies_to_mat(m))).collect()
}

/// Os uids que piscam depois de um material: os novos, e todos quando os valores foram rolados de novo.
pub fn flashed(item: &CraftItem, applied: &Applied) -> HashSet<u64> {
    let mut ids: HashSet<u64> = applied.added.iter().map(|m| m.uid).collect();
    if applied.rerolled {
        ids.extend(item.mods.iter().map(|m| m.uid));
    }
    ids
}

#[cfg(test)]
mod testes {
    use super::*;

    fn arco() -> Bench {
        Bench::open("Bows", 82).expect("Bows.json abre")
    }

    /// A busca acha qualquer tipo da família, e as listas de origem também separam os tipos.
    #[test]
    fn a_busca_e_as_listas_de_origem_separam_os_tipos() {
        let bench = Bench::open("Wands", 82).expect("Wands.json abre");
        let (grupos, _) = bench.pool(None, &[]);
        // A família é a do nível de feitiço da varinha, com um tipo por elemento (até a 0.5 do jogo o exemplo era o dano
        // por tipo, que a 1.0 tirou da varinha).
        for (busca, esperado) in [("cold spell", "Cold"), ("chaos spell", "Chaos"), ("physical spell", "Physical")] {
            let achados = pool_shown(&grupos, SideFilter::Prefix, busca, ModLang::En);
            assert!(
                achados.iter().any(|grupo| craft::generic_text(&grupo.rows[0].0, ModLang::En).contains(esperado)),
                "a busca \"{busca}\" acha o {esperado}"
            );
        }

        // Profanados do amuleto: "+# to Strength and Dexterity" e "...and Intelligence" dividem a família.
        let amuleto = craft::class_data_once("Amulets").clone();
        let textos: Vec<String> = desecrated_list(&amuleto, SideFilter::Suffix, "to strength and", ModLang::En)
            .into_iter()
            .map(|linha| linha.text)
            .collect();
        assert_eq!(textos.len(), 2, "{textos:?}");
    }

    /// O modificador escolhido na lista entra no item e a raridade sobe só o que precisa; as travas do jogo valem.
    #[test]
    fn o_modificador_da_lista_entra_no_item_com_as_travas() {
        let mut bench = arco();
        let mut rnd = || 0.5;
        let linha = |bench: &Bench, lado: Side, fora: &[&str]| -> CraftRow {
            bench
                .data
                .mods
                .iter()
                .find(|row| row.gen == lado && row.w > 0.0 && row.lvl <= bench.ilvl && !fora.contains(&row.fam.as_str()))
                .cloned()
                .expect("a classe tem linhas dos dois lados")
        };

        let prefixo = linha(&bench, Side::Prefix, &[]);
        let posto = bench.add_manual(&prefixo, &mut rnd).expect("cabe no item normal");
        assert_eq!(posto.row.id, prefixo.id);
        assert_eq!(bench.item.rarity, Rarity::Magic, "o normal vira mágico");
        assert_eq!(bench.history.last().map(|step| step.label.as_str()), Some("manual"));
        assert!(bench.used.is_empty(), "não gasta moeda");

        let erro = bench.add_manual(&prefixo, &mut rnd).expect_err("a família já está no item");
        assert_eq!(erro.key, "craft.err.sameFamily");

        let sufixo = linha(&bench, Side::Suffix, &[]);
        bench.add_manual(&sufixo, &mut rnd).expect("o sufixo cabe no mágico");
        assert_eq!(bench.item.rarity, Rarity::Magic, "um de cada lado ainda é mágico");

        let outro = linha(&bench, Side::Prefix, &[prefixo.fam.as_str()]);
        bench.add_manual(&outro, &mut rnd).expect("o segundo prefixo pede raro");
        assert_eq!(bench.item.rarity, Rarity::Rare);

        // Nível de item abaixo do da linha.
        bench.reset();
        let alta = bench.data.mods.iter().filter(|row| row.w > 0.0).max_by_key(|row| row.lvl).cloned().expect("tem linhas");
        bench.set_ilvl(alta.lvl - 1);
        let erro = bench.add_manual(&alta, &mut rnd).expect_err("nível baixo");
        assert_eq!((erro.key, erro.n), ("craft.err.ilvlLow", Some(alta.lvl)));

        // Corrompido não aceita nada.
        bench.reset();
        bench.item.corrupted = true;
        assert_eq!(bench.add_manual(&prefixo, &mut rnd).expect_err("corrompido").key, "craft.err.corrupted");

        // Raro com os três prefixos: sem vaga.
        bench.reset();
        let mut fora: Vec<String> = Vec::new();
        for _ in 0..3 {
            let refs: Vec<&str> = fora.iter().map(String::as_str).collect();
            let row = linha(&bench, Side::Prefix, &refs);
            fora.push(row.fam.clone());
            bench.add_manual(&row, &mut rnd).expect("cabe até três");
        }
        let refs: Vec<&str> = fora.iter().map(String::as_str).collect();
        let quarto = linha(&bench, Side::Prefix, &refs);
        assert_eq!(bench.add_manual(&quarto, &mut rnd).expect_err("cheio").key, "craft.err.noPrefix");
    }

    fn icones() -> HashMap<String, String> {
        crate::data::GameData::load().expect("os dados embutidos abrem").icons
    }

    #[test]
    fn o_icone_e_o_primeiro_nome_que_tem_e_a_liga_cai_para_a_sovereign() {
        let icons = icones();
        assert_eq!(icon_path(&icons, ["Chaos Orb"]), Some("icons/ninja/currency-chaos.webp"));
        assert_eq!(icon_path(&icons, ["chaos orb"]), Some("icons/ninja/currency-chaos.webp"), "sem diferença de maiúscula");
        assert_eq!(icon_path(&icons, ["Mirror of Nowhere", "Chaos Orb"]), Some("icons/ninja/currency-chaos.webp"));
        assert_eq!(icon_path(&icons, ["Mirror of Nowhere"]), None);
        assert_eq!(icon_path(&icons, ["Sovereign Alloy"]), Some("icons/misc/Alloy1.webp"));
        assert_eq!(icon_path(&icons, ["Expansive Alloy"]), Some("icons/misc/StandardVerisium.webp"), "a liga com ícone próprio");
        assert_eq!(icon_path(&icons, ["Some Unknown Alloy"]), Some("icons/misc/Alloy1.webp"), "a liga sem ícone");
        let [own, kind] = material_icon_names("Greater Essence of Abrasion");
        assert_eq!((own.as_str(), kind.as_str()), ("Greater Essence of Abrasion", "Essence of Abrasion"));
    }

    #[test]
    fn o_grupo_tenta_o_nivel_normal_primeiro() {
        let bench = arco();
        let group = bench.materials.groups(MatTab::Currencies).into_iter().find(|g| g.list.len() > 1).expect("um grupo com níveis");
        let main = group.main().expect("o principal").name.clone();
        assert_eq!(group.icon_names()[0], main);
        assert_eq!(group.icon_names().len(), group.list.len());
    }

    /// Toda aba de toda classe tem ícone, e todas as moedas e fluxos também. Os soquetáveis novos (os "Legacy of",
    /// ídolos, runas recentes) e alguns presságios não estão no conjunto do poe.ninja: a tela mostra o desenho
    /// genérico, como o app em Electron.
    #[test]
    fn toda_aba_moeda_e_fluxo_tem_icone() {
        let icons = icones();
        let mut faltam: Vec<String> = Vec::new();
        for slug in craft::class_slugs() {
            let bench = Bench::with(craft::class_data_once(slug).clone(), 82);
            for tab in bench.materials.tabs() {
                if icon_path(&icons, bench.materials.tab_icon_names(tab)).is_none() {
                    faltam.push(format!("{slug}: aba {tab:?}"));
                }
            }
        }
        for mat in craft::CURRENCIES.iter().chain(FLUXES.iter()) {
            if icon_path(&icons, material_icon_names(&mat.name).iter().map(String::as_str)).is_none() {
                faltam.push(mat.name.clone());
            }
        }
        for (_, nome) in craft::BLOODVIALS {
            if icon_path(&icons, material_icon_names(nome).iter().map(String::as_str)).is_none() {
                faltam.push(nome.to_owned());
            }
        }
        assert!(faltam.is_empty(), "sem ícone: {faltam:?}");
    }

    fn dado() -> impl FnMut() -> f64 {
        let mut rng = Rng::new(12345);
        move || rng.next_f64()
    }

    #[test]
    fn o_gerador_fica_entre_zero_e_um_e_repete_com_a_mesma_semente() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..10_000 {
            let x = a.next_f64();
            assert!((0.0..1.0).contains(&x));
            assert_eq!(x, b.next_f64());
        }
        assert_ne!(Rng::new(0).next_f64(), 0.0, "semente zero não trava em zero");
    }

    #[test]
    fn as_abas_e_os_grupos_seguem_a_classe() {
        let bench = arco();
        let tabs = bench.materials.tabs();
        assert_eq!(tabs.first(), Some(&MatTab::Currencies));
        assert_eq!(tabs.last(), Some(&MatTab::Omens));
        assert!(tabs.contains(&MatTab::Sockets), "arco tem soquete");
        let anel = Bench::open("Rings", 82).unwrap();
        assert!(!anel.materials.tabs().contains(&MatTab::Sockets), "anel não tem soquete");
        let moedas = bench.materials.groups(MatTab::Currencies);
        assert_eq!(moedas.len(), 9, "nove moedas, cada uma com os seus níveis");
        let transmute = &moedas[0];
        let niveis: Vec<MatTier> = transmute.list.iter().map(|m| m.tier).collect();
        assert_eq!(niveis, vec![MatTier::Normal, MatTier::Greater, MatTier::Perfect]);
        assert_eq!(transmute.main().unwrap().id, "transmute");
        let essencias = bench.materials.groups(MatTab::Essences);
        assert!(essencias.iter().all(|g| g.list.windows(2).all(|w| tier_rank(w[0].tier) <= tier_rank(w[1].tier))));
        let ossos = bench.materials.groups(MatTab::Desecrate);
        assert_eq!(ossos.len(), 1);
        assert!(ossos[0].list[0].name.contains("Jawbone"), "arma usa Jawbone");
        assert_eq!(bench.materials.group_of(MatTab::Currencies, "exalt:greater").unwrap().key, "Exalt");
    }

    #[test]
    fn o_nivel_do_material_sai_do_nome_no_idioma_do_jogo() {
        assert_eq!(tier_label("Greater Orb of Transmutation", "Orb of Transmutation"), "Greater");
        assert_eq!(tier_label("Orbe da Transmutação Maior", "Orbe da Transmutação"), "Maior");
        assert_eq!(tier_label("Orb of Transmutation", "Orb of Transmutation"), "");
        assert_eq!(tier_label("Outra coisa", "Orb"), "");
    }

    #[test]
    fn aplicar_guarda_o_historico_e_o_gasto_e_desfazer_volta() {
        let mut bench = arco();
        let mut rnd = dado();
        let transmute = craft::currency("transmute").unwrap().clone();
        let applied = bench.apply(&transmute, &[], &mut rnd).unwrap();
        assert_eq!(applied.added.len(), 1);
        assert_eq!(bench.item.rarity, Rarity::Magic);
        assert_eq!(bench.history.len(), 1);
        assert_eq!(bench.used, vec![("transmute".to_owned(), 1)]);
        let err = bench.apply(&transmute, &[], &mut rnd).unwrap_err();
        assert_eq!(err.key, "craft.err.needNormal");
        assert_eq!(bench.history.len(), 1, "o erro não entra no histórico");
        let regal = craft::currency("regal").unwrap().clone();
        let omen = craft::omen("om-sin-exal").unwrap();
        // O presságio do Exalted não age no Regal e não é gasto.
        assert!(bench.apply(&regal, &[omen], &mut rnd).unwrap().omens.is_empty());
        let exalt = craft::currency("exalt").unwrap().clone();
        assert_eq!(bench.apply(&exalt, &[omen], &mut rnd).unwrap().omens, ["om-sin-exal"]);
        assert_eq!(bench.used_count(), 4, "três moedas e o presságio");
        assert_eq!(bench.used_name("om-sin-exal"), "Omen of Sinistral Exaltation");
        assert_eq!(bench.used_name("exalt"), "Exalted Orb");
        assert!(bench.undo());
        assert_eq!(bench.item.rarity, Rarity::Rare);
        assert_eq!(bench.used_count(), 2, "desfazer devolve o gasto");
        assert!(bench.undo() && bench.undo());
        assert_eq!(bench.item.rarity, Rarity::Normal);
        assert!(!bench.undo());
    }

    #[test]
    fn varios_pressagios_sao_gastos_juntos() {
        let mut bench = arco();
        let mut rnd = dado();
        bench.apply(&craft::currency("alchemy").unwrap().clone(), &[], &mut rnd).unwrap();
        let exalt = craft::currency("exalt").unwrap().clone();
        let greater = craft::omen("om-gr-exal").unwrap();
        let whittling = craft::omen("om-whit").unwrap();
        // Combinação inválida recusa, e nada é gasto.
        let antes = bench.used_count();
        let sinistral = craft::omen("om-sin-exal").unwrap();
        let dextral = craft::omen("om-dex-exal").unwrap();
        assert_eq!(bench.apply(&exalt, &[sinistral, dextral], &mut rnd).unwrap_err().key, "craft.err.omenCombo");
        assert_eq!(bench.used_count(), antes);
        // Greater + Homogenising (o mesmo presságio repetido conta uma vez) são gastos com a moeda; o Whittling, que é
        // do Chaos, não.
        let homogenising = craft::omen("om-homo").unwrap();
        let applied = bench.apply(&exalt, &[greater, whittling, homogenising, greater], &mut rnd).unwrap();
        assert_eq!(applied.added.len(), 2);
        assert_eq!(applied.omens, ["om-gr-exal", "om-homo"]);
        assert_eq!(bench.used_count(), antes + 3, "a moeda e os dois presságios");
        assert!(bench.used.iter().any(|(id, n)| id == "om-gr-exal" && *n == 1));
        assert!(!bench.used.iter().any(|(id, _)| id == "om-whit"));
        // A pool segue o lado do presságio que vale para o material; o de outra moeda não muda nada.
        let (grupos, _) = bench.pool(Some(&exalt), &[greater, dextral]);
        assert!(grupos.iter().filter(|g| g.chance > 0.0).all(|g| g.gen == Side::Suffix));
        let erasure = craft::omen("om-sin-eras").unwrap();
        assert_eq!(bench.pool(Some(&exalt), &[erasure]), bench.pool(Some(&exalt), &[]));
    }

    #[test]
    fn o_historico_guarda_ate_duzentos_passos() {
        let mut bench = arco();
        let mut rnd = dado();
        let divine = craft::currency("divine").unwrap().clone();
        bench.apply(&craft::currency("alchemy").unwrap().clone(), &[], &mut rnd).unwrap();
        for _ in 0..MAX_HISTORY + 20 {
            bench.apply(&divine, &[], &mut rnd).unwrap();
        }
        assert_eq!(bench.history.len(), MAX_HISTORY);
        assert_eq!(bench.history[0].label, "Divine Orb", "o mais antigo saiu");
    }

    /// O item colado é o ponto de partida: entra como veio, o Reiniciar volta a ele depois das moedas, e trocar a base o
    /// larga.
    #[test]
    fn o_item_colado_e_o_ponto_de_partida() {
        let texto = "Item Class: Bows\nRarity: Magic\nHeavy Bow of the Mongoose\n--------\nSockets: S \n--------\n\
                     Item Level: 70\n--------\n+7 to Dexterity (fractured)";
        let colado = craft::paste::read(texto, &crate::data::ReverseNames::default()).expect("item");
        let item = colado.item.clone();
        let mut bench = Bench::from_pasted(colado);
        assert_eq!((bench.base.as_str(), bench.ilvl), ("Heavy Bow", 70));
        assert_eq!(bench.item, item);
        assert_eq!(bench.item.sockets, 1, "os soquetes são os do item, e não o máximo da base");
        assert_eq!(bench.materials, Bench::open("Bows", 70).map(|mut b| { b.pick_base("Heavy Bow"); b.materials }).unwrap());
        assert!(bench.history.is_empty() && bench.used.is_empty() && !bench.mirrored);

        let mut rnd = dado();
        bench.apply(&craft::currency("regal").unwrap().clone(), &[], &mut rnd).unwrap();
        bench.set_ilvl(82);
        assert_ne!(bench.item.mods, item.mods);
        bench.reset();
        assert_eq!(bench.item, CraftItem { ilvl: 82, ..item }, "volta ao colado, com o nível de agora");
        assert!(bench.history.is_empty() && bench.used.is_empty());

        bench.pick_base("Heavy Bow");
        assert!(bench.item.mods.is_empty() && bench.start.is_none());
        bench.reset();
        assert_eq!(bench.item.rarity, Rarity::Normal, "sem item colado, o Reiniciar é o da base");
    }

    /// O espelhado se distingue do corrompido, e nenhum dos dois aceita moeda.
    #[test]
    fn o_colado_espelhado_ou_corrompido_nao_aceita_moeda() {
        for (marca, espelhado) in [("Mirrored", true), ("Corrupted", false)] {
            let texto = format!("Item Class: Bows\nRarity: Magic\nHeavy Bow of the Mongoose\n--------\nItem Level: 82\n\
                                 --------\n+7 to Dexterity\n--------\n{marca}");
            let colado = craft::paste::read(&texto, &crate::data::ReverseNames::default()).expect("item");
            let mut bench = Bench::from_pasted(colado);
            assert_eq!(bench.mirrored, espelhado, "{marca}");
            let erro = bench.apply(&craft::currency("regal").unwrap().clone(), &[], &mut dado()).unwrap_err();
            assert_eq!(erro.key, "craft.err.corrupted", "{marca}");
        }
    }

    #[test]
    fn base_nivel_e_soquetes() {
        let mut bench = arco();
        let bases = bench.bases();
        assert!(bases.windows(2).all(|w| w[0].lvl >= w[1].lvl), "da mais alta para a mais baixa");
        assert_eq!(bench.base, bases[0].name);
        let outra = bases[3].name.clone();
        bench.apply(&craft::currency("alchemy").unwrap().clone(), &[], &mut dado()).unwrap();
        bench.pick_base(&outra);
        assert_eq!(bench.item.base.name, outra);
        assert!(bench.history.is_empty() && bench.item.mods.is_empty(), "trocar a base recomeça");
        bench.set_ilvl(500);
        assert_eq!(bench.item.ilvl, 100);
        bench.set_ilvl(0);
        assert_eq!(bench.item.ilvl, 1);
        assert_eq!(bench.item.sockets, 2, "arco nasce com os dois soquetes");
        let runa = bench.materials.sockets[0].clone();
        bench.apply(&runa, &[], &mut dado()).unwrap();
        bench.apply(&runa, &[], &mut dado()).unwrap();
        assert_eq!(bench.item.socketed.len(), 2);
        bench.set_sockets(1);
        assert_eq!(bench.item.socketed.len(), 1, "menos soquetes tiram a runa que sobrou");
        bench.set_sockets(9);
        assert_eq!(bench.item.sockets, 2, "não passa do máximo da classe");
        assert!(bench.unsocket(0));
        assert!(bench.item.socketed.is_empty());
        assert!(!bench.unsocket(0));
        assert!(bench.undo());
        assert_eq!(bench.item.socketed.len(), 1, "tirar a runa também se desfaz");
    }

    #[test]
    fn os_soquetes_trocam_com_a_base() {
        // Elmo comum: um soquete; a base com "Has 3 Sockets": três.
        let mut elmo = Bench::open("Helmets_str_int", DEFAULT_ILVL).expect("o elmo abre");
        let comum = elmo
            .bases()
            .iter()
            .find(|base| base.implicit.is_empty())
            .expect("base sem implícito")
            .name
            .clone();
        elmo.pick_base(&comum);
        assert_eq!((elmo.item.sockets, elmo.materials.socket_max), (1, 1));
        elmo.pick_base("Runemastered Spiritbone Crown");
        assert_eq!((elmo.item.sockets, elmo.materials.socket_max), (3, 3), "nasce com os três");
        let runa = elmo.materials.sockets[0].clone();
        for _ in 0..3 {
            elmo.apply(&runa, &[], &mut dado()).unwrap();
        }
        assert_eq!(elmo.item.socketed.len(), 3);

        // Amuleto: só o Corona Amulet tem soquete, e a aba dos soquetes vem e vai com ele.
        let mut amuleto = Bench::open("Amulets", DEFAULT_ILVL).expect("o amuleto abre");
        let comum = amuleto
            .bases()
            .iter()
            .find(|base| base.name != "Corona Amulet")
            .expect("outra base")
            .name
            .clone();
        amuleto.pick_base(&comum);
        assert!(!amuleto.materials.tabs().contains(&MatTab::Sockets));
        amuleto.pick_base("Corona Amulet");
        assert_eq!(amuleto.item.sockets, 1);
        assert!(amuleto.materials.tabs().contains(&MatTab::Sockets));
        let runa = amuleto.materials.sockets[0].clone();
        amuleto.apply(&runa, &[], &mut dado()).unwrap();
        assert_eq!(amuleto.item.socketed.len(), 1);
        amuleto.pick_base(&comum);
        assert_eq!(amuleto.item.sockets, 0);
        assert!(amuleto.materials.sockets.is_empty());
    }

    #[test]
    fn a_pool_segue_o_material_e_o_presságio() {
        let bench = arco();
        let (_, total) = bench.pool(None, &[]);
        assert!(total > 0.0);
        // Item normal: sem material, a pool é a de um mágico (dois lados com vaga).
        let (grupos, _) = bench.pool(None, &[]);
        assert!(grupos.iter().any(|g| g.gen == Side::Prefix && g.chance > 0.0));
        assert!(grupos.iter().any(|g| g.gen == Side::Suffix && g.chance > 0.0));
        // Alquimia com presságio sinistro: só prefixos.
        let alchemy = craft::currency("alchemy").unwrap();
        let sinistro = craft::omen("om-sin-alch").unwrap();
        let (grupos, _) = bench.pool(Some(alchemy), &[sinistro]);
        assert!(grupos.iter().filter(|g| g.chance > 0.0).all(|g| g.gen == Side::Prefix));
        // Moeda Perfect: só tiers a partir do nível dela; o tipo que não chega lá, só no tier mais alto do item.
        let perfeita = craft::currency("transmute:perfect").unwrap();
        let (grupos, _) = bench.pool(Some(perfeita), &[]);
        for grupo in &grupos {
            let topo = grupo.rows.iter().map(|(linha, _)| linha.lvl).filter(|&nivel| nivel <= bench.item.ilvl).max();
            for (linha, chance) in &grupo.rows {
                if *chance > 0.0 {
                    assert!(linha.lvl >= perfeita.min_lvl || Some(linha.lvl) == topo, "{}", grupo.key);
                }
            }
        }
        let soma: f64 = grupos.iter().map(|g| g.chance).sum();
        assert!((soma - 1.0).abs() < 1e-9, "as chances somam 100%: {soma}");
        let mostradas = pool_shown(&grupos, SideFilter::Suffix, "", ModLang::En);
        assert!(!mostradas.is_empty() && mostradas.iter().all(|g| g.gen == Side::Suffix));
        let busca = pool_shown(&grupos, SideFilter::All, "ACCURACY", ModLang::Pt);
        assert!(!busca.is_empty(), "a busca acha em inglês mesmo com o jogo em português");
        // E pelo nome da etiqueta, nos dois idiomas: "eletricidade" (o nome da etiqueta) acha o dano elétrico.
        let etiqueta = pool_shown(&grupos, SideFilter::All, "Eletricidade", ModLang::Pt);
        assert!(!etiqueta.is_empty());
        assert!(etiqueta.iter().all(|g| g.rows.iter().any(|(linha, _)| linha.tags.iter().any(|t| t == "lightning"))));
    }

    /// A aba Pool e a aba Chances dão o mesmo número, tipo por tipo. O defeito de 08/12/2026: com o Chaos num raro
    /// cheio a Pool dava 0 em tudo (contava o item antes de o Chaos tirar um), com o Erasure ela só deixava entrar o
    /// lado do presságio (que diz o que sai), e o Homogenising não mudava nada nela.
    #[test]
    fn a_pool_e_as_chances_dao_o_mesmo_numero() {
        fn por_tipo_na_pool(bench: &Bench, mat: &Material, omens: &[&Omen]) -> HashMap<String, f64> {
            let (grupos, total) = bench.pool(Some(mat), omens);
            assert!(total > 0.0, "{}: há o que sair", mat.name);
            grupos.into_iter().filter(|g| g.chance > 0.0).map(|g| (g.key, g.chance)).collect()
        }
        fn por_tipo_nas_chances(bench: &Bench, mat: &Material, omens: &[&Omen]) -> HashMap<String, f64> {
            let (odds, _) = bench.odds(mat, omens, &HashSet::new()).expect("o material serve");
            assert!(odds.exact);
            odds.families.into_iter().map(|f| (f.key, f.chance)).collect()
        }
        fn iguais(bench: &Bench, mat: &Material, omens: &[&Omen]) {
            let pool = por_tipo_na_pool(bench, mat, omens);
            let chances = por_tipo_nas_chances(bench, mat, omens);
            assert_eq!(pool.len(), chances.len(), "{}: os mesmos tipos", mat.name);
            for (tipo, chance) in &chances {
                let na_pool = pool.get(tipo).copied().unwrap_or_default();
                assert!((na_pool - chance).abs() < 1e-9, "{}: {tipo} {na_pool} ≠ {chance}", mat.name);
            }
            assert!((pool.values().sum::<f64>() - 1.0).abs() < 1e-9, "{}: somam 100%", mat.name);
        }

        let mut bench = arco();
        let mut rnd = dado();
        bench.apply(craft::currency("alchemy").unwrap(), &[], &mut rnd).unwrap();
        let exalt = craft::currency("exalt").unwrap();
        while bench.item.mods.len() < 6 {
            bench.apply(exalt, &[], &mut rnd).unwrap();
        }
        let chaos = craft::currency("chaos").unwrap();
        let erasure = craft::omen("om-sin-eras").unwrap();
        let whittling = craft::omen("om-whit").unwrap();
        // Raro cheio: o Chaos tira um e põe outro.
        iguais(&bench, chaos, &[]);
        iguais(&bench, chaos, &[erasure]);
        iguais(&bench, chaos, &[erasure, whittling]);
        // Com vaga dos dois lados: o Erasure tira um prefixo, e o que entra pode ser sufixo.
        bench.apply(craft::currency("annul").unwrap(), &[craft::omen("om-dex-ann").unwrap()], &mut rnd).unwrap();
        iguais(&bench, chaos, &[erasure]);
        let (grupos, _) = bench.pool(Some(chaos), &[erasure]);
        assert!(grupos.iter().any(|g| g.gen == Side::Suffix && g.chance > 0.0), "o Erasure não escolhe o que entra");
        // Homogenising: só o que divide etiqueta com o item.
        let homogenising = craft::omen("om-homo").unwrap();
        iguais(&bench, exalt, &[homogenising]);
        assert!(por_tipo_na_pool(&bench, exalt, &[homogenising]).len() < por_tipo_na_pool(&bench, exalt, &[]).len());
    }

    #[test]
    fn profanar_revelar_e_as_listas_de_origem() {
        let mut bench = arco();
        let mut rnd = dado();
        bench.apply(&craft::currency("alchemy").unwrap().clone(), &[], &mut rnd).unwrap();
        let osso = bench.materials.bones[1].clone();
        let mut profanou = bench.apply(&osso, &[], &mut rnd);
        if profanou.is_err() {
            // Item cheio: tira um e tenta de novo.
            bench.apply(&craft::currency("annul").unwrap().clone(), &[], &mut rnd).unwrap();
            profanou = bench.apply(&osso, &[], &mut rnd);
        }
        profanou.unwrap();
        assert!(bench.unrevealed());
        let opcoes = bench.reveal_options(&mut rnd);
        assert!(!opcoes.is_empty() && opcoes.len() <= 3);
        // O selo de cada opção: lorde pelo nome; comum, pelo tier.
        for opcao in &opcoes {
            match bench.reveal_origin(opcao) {
                RevealOrigin::Lord(nome) => assert_eq!(Some(nome.to_lowercase()), opcao.lord.clone()),
                RevealOrigin::Regular(tier) => {
                    assert!(opcao.lord.is_none() && tier >= 1);
                    assert!(bench.data.mods.iter().any(|linha| linha.id == opcao.id), "é modificador comum");
                }
                RevealOrigin::Otherworldly => panic!("sem Altered Collarbone não vem Otherworldly"),
            }
        }
        let antes = bench.history.len();
        let revelado = bench.reveal(&opcoes[0], &mut rnd).unwrap();
        assert_eq!(revelado.src, ModSource::Desecrated);
        assert!(!bench.unrevealed());
        assert_eq!(bench.history.len(), antes + 1);
        bench.spend_omen("om-echoes");
        assert!(bench.used.iter().any(|(id, _)| id == "om-echoes"));

        let profanados = desecrated_list(&bench.data, SideFilter::All, "", ModLang::En);
        assert!(!profanados.is_empty());
        assert!(profanados.iter().any(|o| !o.lords.is_empty()));
        assert!(profanados.windows(2).all(|w| !(w[0].gen == Side::Suffix && w[1].gen == Side::Prefix)), "prefixos antes");
        let essencias = origin_groups(&bench.materials.essences, SideFilter::All, "", ModLang::En, &|n| n.to_owned());
        assert!(!essencias.is_empty() && essencias.iter().all(|g| !g.rows.is_empty()));
        let achou = origin_groups(&bench.materials.essences, SideFilter::All, "abrasion", ModLang::En, &|n| n.to_owned());
        assert!(achou.iter().all(|g| g.kind.to_lowercase().contains("abrasion") || !g.rows.is_empty()));
        let outros = other_list(&bench.data, "", ModLang::En);
        assert!(outros.iter().all(|s| !s.rows.is_empty()));
        assert_eq!(other_list(&bench.data, "zzz nada", ModLang::En), Vec::new());
    }

    /// No mágico, o Alchemy troca os modificadores: a pool dele é a do item vazio, com as famílias que o mágico tem.
    #[test]
    fn a_pool_do_alchemy_no_magico_e_a_do_item_vazio() {
        let mut bench = arco();
        let mut rnd = dado();
        let alchemy = craft::currency("alchemy").unwrap();
        let vazio = bench.pool(Some(alchemy), &[]);
        bench.apply(&craft::currency("transmute").unwrap().clone(), &[], &mut rnd).unwrap();
        bench.apply(&craft::currency("augment").unwrap().clone(), &[], &mut rnd).unwrap();
        assert_eq!((bench.item.rarity, bench.item.mods.len()), (Rarity::Magic, 2));
        assert_eq!(bench.pool(Some(alchemy), &[]), vazio);
        // E ele serve: o item vira raro com quatro modificadores.
        bench.apply(&alchemy.clone(), &[], &mut rnd).unwrap();
        assert_eq!((bench.item.rarity, bench.item.mods.len()), (Rarity::Rare, 4));
    }

    /// O cartão mostra as vagas pelo limite da base: o Dusk Ring raro tem 4 prefixos e 2 sufixos.
    #[test]
    fn o_cartao_segue_o_limite_da_base() {
        let mut bench = Bench::open("Rings", 82).expect("Rings.json abre");
        bench.pick_base("Dusk Ring");
        let mut rnd = dado();
        bench.apply(&craft::currency("alchemy").unwrap().clone(), &[], &mut rnd).unwrap();
        let view = item_view(&bench.item, &bench.tiers, ModLang::En);
        assert_eq!(view.max, [4, 2]);
        assert_eq!((view.pre.len() + view.free_pre, view.suf.len() + view.free_suf), (4, 2));
        assert_eq!(view.pre.len() + view.suf.len(), 4);
    }

    #[test]
    fn o_cartao_do_item_e_o_texto_copiado() {
        let mut bench = arco();
        let mut rnd = dado();
        let view = item_view(&bench.item, &bench.tiers, ModLang::En);
        assert_eq!((view.max, view.free_pre, view.free_suf), ([0, 0], 0, 0));
        assert_eq!(view.sockets.len(), 2);
        bench.apply(&craft::currency("transmute").unwrap().clone(), &[], &mut rnd).unwrap();
        let view = item_view(&bench.item, &bench.tiers, ModLang::En);
        assert_eq!(view.max, [1, 1]);
        assert_eq!(view.pre.len() + view.suf.len(), 1);
        assert_eq!(view.free_pre + view.free_suf, 1);
        assert!(view.name.contains(&bench.item.base.name), "o mágico leva o nome do afixo e da base: {}", view.name);
        assert!(view.pre.iter().chain(&view.suf).all(|m| m.tier >= 1));
        let texto = bench.copy_text();
        let linhas: Vec<&str> = texto.lines().collect();
        assert_eq!(linhas[0], "Item Class: Bows");
        assert_eq!(linhas[1], "Rarity: Magic");
        assert_eq!(linhas[2], view.name, "o mágico tem uma linha de nome só, como no jogo");
        assert_eq!(linhas[3], "--------", "{texto}");
        assert!(linhas.contains(&"Item Level: 82"));
        let pt = item_view(&bench.item, &bench.tiers, ModLang::Pt);
        assert_eq!(pt.base, if bench.item.base.pt.is_empty() { bench.item.base.name.clone() } else { bench.item.base.pt.clone() });
    }

    /// O texto copiado segue o Ctrl+C do jogo: uma linha de nome no normal e no mágico, nome e base no raro, os
    /// implícitos da base (com a faixa, que a bancada não rola) e o `Corrupted`. Até 08/12/2026 o normal e o mágico
    /// repetiam a base, e os implícitos e o `Corrupted` não saíam.
    #[test]
    fn o_texto_copiado_segue_o_ctrl_c_do_jogo() {
        let mut amuleto = Bench::open("Amulets", 82).expect("o amuleto abre");
        amuleto.pick_base("Amber Amulet");
        let normal = amuleto.copy_text();
        let linhas: Vec<&str> = normal.lines().collect();
        assert_eq!(&linhas[1..4], ["Rarity: Normal", "Amber Amulet", "--------"], "{normal}");
        assert!(linhas.contains(&"+(10-15) to Strength (implicit)"), "o implícito com a faixa: {normal}");
        let lido = crate::item::parse_item(&normal).expect("o leitor do app lê");
        assert_eq!((lido.name.as_str(), lido.rarity.as_str()), ("Amber Amulet", "Normal"));
        assert!(lido.mods.iter().any(|m| m.kind == crate::item::ModKind::Implicit), "{:?}", lido.mods);

        let mut rnd = dado();
        amuleto.apply(craft::currency("alchemy").unwrap(), &[], &mut rnd).unwrap();
        let raro = amuleto.copy_text();
        let linhas: Vec<&str> = raro.lines().collect();
        assert_eq!(&linhas[1..5], ["Rarity: Rare", "Amber Amulet", "Amber Amulet", "--------"], "{raro}");
        assert!(!raro.contains("Corrupted"));
        amuleto.item.corrupted = true;
        assert!(amuleto.copy_text().ends_with("--------\nCorrupted"));
        assert!(crate::item::parse_item(&amuleto.copy_text()).expect("lê").corrupted);
    }

    /// O "Copiar item" escreve a classe como o jogo escreve, em todas as classes: sem o atributo e sem `_`. Os dados
    /// guardam o slug (`Body_Armours_str`) no título, e era ele que saía.
    #[test]
    fn o_texto_copiado_usa_o_nome_da_classe_do_jogo() {
        let esperado = [
            ("Body_Armours_str", "Body Armours"),
            ("Gloves_dex_int", "Gloves"),
            ("One_Hand_Maces", "One Hand Maces"),
            ("Bucklers", "Bucklers"),
        ];
        for (slug, classe) in esperado {
            let bench = Bench::open(slug, 82).expect(slug);
            assert_eq!(bench.copy_text().lines().next(), Some(format!("Item Class: {classe}").as_str()), "{slug}");
        }
        for info in &craft::index().classes {
            let bench = Bench::with(craft::class_data_once(&info.slug).clone(), 82);
            let texto = bench.copy_text();
            let classe = texto.lines().next().unwrap_or_default();
            assert!(!classe.contains('_'), "{}: {classe}", info.slug);
            // O leitor de itens do app aceita o texto de volta.
            let lido = crate::item::parse_item(&texto).expect(&info.slug);
            assert_eq!(lido.item_class, classe.trim_start_matches("Item Class: "), "{}", info.slug);
        }
    }

    #[test]
    fn a_conta_dos_alvos() {
        let alvo = target_odds(0.25);
        assert_eq!(alvo.tries, Some(4.0));
        assert_eq!(alvo.within.len(), 3);
        assert!((alvo.within[0].1 - (1.0 - 0.75_f64.powi(5))).abs() < 1e-12);
        assert!(alvo.within.windows(2).all(|w| w[0].1 < w[1].1), "mais usos, mais chance");
        let nunca = target_odds(0.0);
        assert_eq!(nunca.tries, None);
        assert!(nunca.within.iter().all(|(_, p)| *p == 0.0));
        assert_eq!(target_odds(f64::NAN).each, 0.0);
        assert_eq!(target_odds(3.0).tries, Some(1.0));
        assert_eq!(number(12.345, 1, UiLang::PtBr), "12,3");
        assert_eq!(number(12.345, 1, UiLang::En), "12.3");
    }

    #[test]
    fn as_chances_do_material_na_bancada() {
        let bench = arco();
        let transmute = craft::currency("transmute").unwrap();
        let (odds, nenhum) = bench.odds(transmute, &[], &HashSet::new()).unwrap();
        assert!(odds.exact && !odds.families.is_empty());
        assert_eq!(nenhum, 0.0, "sem alvo, nada a acertar");
        let alvo: HashSet<String> = [odds.families[0].key.clone()].into();
        let (_, um) = bench.odds(transmute, &[], &alvo).unwrap();
        assert!((um - odds.families[0].chance).abs() < 1e-9);
        assert!(bench.odds(craft::currency("divine").unwrap(), &[], &HashSet::new()).is_none(), "Divine não sorteia");
        let (sorteio, _) = bench.odds(craft::currency("alchemy").unwrap(), &[], &HashSet::new()).unwrap();
        assert!(!sorteio.exact, "a Alquimia põe quatro: estimativa");
    }

    #[test]
    fn numeros_nomes_e_presságios() {
        assert_eq!(pct(0.12345, UiLang::PtBr), "12,35%");
        assert_eq!(pct(0.5, UiLang::En), "50.00%");
        assert_eq!(lord_name("kurgal"), "Kurgal");
        assert_eq!(lord_name(""), "");
        let exalt = craft::currency("exalt").unwrap();
        assert!(omens_for(Some(exalt)).iter().all(|o| o.actions.contains(&craft::OmenAction::On(Action::Exalt))));
        assert_eq!(omens_for(None).len(), OMENS.len());
        let linha = CraftRow { en: "Adds (1—2) to (3—4) Fire Damage".into(), ..CraftRow::default() };
        assert_eq!(row_text(&linha, ModLang::Pt), "Adds 1–2 to 3–4 Fire Damage");
        assert_eq!(ranges("reduzido em (15—25)%"), "reduzido em 15–25%");
    }
    /// O que o material pode tirar: o Annulment, qualquer modificador; com o presságio de lado, só os daquele lado; o
    /// Chaos com o Whittling, só o de menor nível; o Exalted, nada; e o material que não serve agora, nada.
    #[test]
    fn o_que_o_material_pode_tirar() {
        let mut bench = Bench::open("Bows", 82).expect("arco");
        bench.pick_base("Heavy Bow");
        let mut rng = Rng::new(9);
        let moeda = |id: &str| craft::currency(id).expect("moeda");
        bench.apply(moeda("alchemy"), &[], &mut || rng.next_f64()).expect("alchemy");
        let item = &bench.item;
        let todos: Vec<u64> = item.mods.iter().map(|m| m.uid).collect();
        assert_eq!(at_risk(item, &bench.data, moeda("annul"), &[]), todos);
        let sinistral = craft::omen("om-sin-ann").expect("presságio");
        let prefixos: Vec<u64> = item.mods.iter().filter(|m| m.row.gen == Side::Prefix).map(|m| m.uid).collect();
        assert_eq!(at_risk(item, &bench.data, moeda("annul"), &[sinistral]), prefixos);
        let menor = item.mods.iter().map(|m| m.row.lvl).min().expect("um modificador");
        let os_de_menor_nivel: Vec<u64> = item.mods.iter().filter(|m| m.row.lvl == menor).map(|m| m.uid).collect();
        let whittling = craft::omen("om-whit").expect("presságio");
        assert_eq!(at_risk(item, &bench.data, moeda("chaos"), &[whittling]), os_de_menor_nivel);
        assert!(at_risk(item, &bench.data, moeda("exalt"), &[]).is_empty(), "o Exalted não tira nada");
        // O Omen of Light sem profanado no item: o Annulment não serve, e nada acende.
        let luz = craft::omen("om-light").expect("presságio");
        assert!(at_risk(item, &bench.data, moeda("annul"), &[luz]).is_empty());
    }

    /// A aba dos Bloodvials só existe na classe que tem Bloodmark, e o material se acha pelo id.
    #[test]
    fn a_aba_dos_bloodvials_so_onde_ha_bloodmark() {
        let amuleto = Bench::open("Amulets", 82).expect("Amulets.json abre");
        let abas = amuleto.materials.tabs();
        let posicao = |aba: MatTab| abas.iter().position(|a| *a == aba);
        assert!(posicao(MatTab::Fluxes) < posicao(MatTab::Bloodmarks) && posicao(MatTab::Bloodmarks) < posicao(MatTab::Omens));
        let grupos = amuleto.materials.groups(MatTab::Bloodmarks);
        let nomes: Vec<&str> = grupos.iter().filter_map(|grupo| grupo.main()).map(|m| m.name.as_str()).collect();
        assert_eq!(nomes, ["Bloodvial of Rithva", "Bloodvial of Sevira"]);
        assert!(amuleto.materials.find("bloodvial:sevira").is_some());
        assert!(amuleto.materials.find("bloodvial:komaki").is_none(), "o de arma não serve em amuleto");

        let aljava = Bench::open("Quivers", 82).expect("Quivers.json abre");
        assert!(!aljava.materials.tabs().contains(&MatTab::Bloodmarks));
        assert!(aljava.materials.groups(MatTab::Bloodmarks).is_empty());
    }

    /// Na bancada: com o Bloodvial na mão o jogador escolhe entre os sufixos; o uso entra no histórico com o nome do
    /// material, o Desfazer volta o item, e o texto copiado marca o modificador novo como fraturado.
    #[test]
    fn o_bloodvial_na_bancada_escolhe_o_sufixo() {
        let mut bench = Bench::open("Rings", 82).expect("Rings.json abre");
        let mut rnd = dado();
        let vial = bench.materials.find("bloodvial:rithva").cloned().expect("o anel tem o Bloodvial of Rithva");
        assert!(pick_targets(&bench.item, &bench.data, &vial).is_empty(), "item normal: não serve");

        let alchemy = bench.materials.find("alchemy").cloned().expect("alchemy");
        bench.apply(&alchemy, &[], &mut rnd).expect("a Alquimia serve no item normal");
        let sufixos: Vec<u64> = bench.item.mods.iter().filter(|m| m.row.gen == Side::Suffix).map(|m| m.uid).collect();
        assert!(!sufixos.is_empty(), "a Alquimia deste dado pôs sufixo");
        assert_eq!(pick_targets(&bench.item, &bench.data, &vial), sufixos);
        assert!(pick_targets(&bench.item, &bench.data, &alchemy).is_empty(), "as moedas não pedem escolha");
        assert!(at_risk(&bench.item, &bench.data, &vial, &[]).is_empty());

        let antes = bench.item.clone();
        let alvo = *sufixos.last().expect("há sufixo");
        let aplicado = bench.apply_on(&vial, &[], Some(alvo), &mut rnd).expect("o Bloodvial serve");
        assert_eq!(aplicado.removed[0].uid, alvo);
        assert_eq!(bench.history.last().map(|step| step.label.as_str()), Some("Bloodvial of Rithva"));
        assert!(bench.item.mods.iter().all(|m| m.uid != alvo));
        let novo = &aplicado.added[0];
        assert!(flashed(&bench.item, &aplicado).contains(&novo.uid));
        let cartao = item_view(&bench.item, &bench.tiers, ModLang::Pt);
        let linha = cartao.suf.iter().find(|linha| linha.uid == novo.uid).expect("o Bloodmark está entre os sufixos");
        assert!(linha.fractured && linha.origin == ModSource::Bloodforged && !linha.text.is_empty());
        assert!(bench.copy_text().lines().any(|linha| linha.ends_with("(fractured)")), "{}", bench.copy_text());
        // Com o fraturado no item, o Bloodvial não serve mais: nada para escolher.
        assert!(pick_targets(&bench.item, &bench.data, &vial).is_empty());

        assert!(bench.undo());
        assert_eq!(bench.item, antes);
    }

    /// Na bancada: a aba das moedas de Forgemark (as três marcas numa linha, a de subir tier na dela), a escolha entre os
    /// modificadores, a marca no cartão e no texto copiado, a reforja no histórico (sem gasto) e o Desfazer.
    #[test]
    fn os_forgemarks_na_bancada_marcam_e_reforjam() {
        let mut bench = Bench::open("Bows", 82).expect("Bows.json abre");
        let abas = bench.materials.tabs();
        let posicao = |aba: MatTab| abas.iter().position(|a| *a == aba);
        assert!(posicao(MatTab::Fluxes) < posicao(MatTab::Forgemarks) && posicao(MatTab::Forgemarks) < posicao(MatTab::Omens));
        let grupos = bench.materials.groups(MatTab::Forgemarks);
        let linhas: Vec<Vec<&str>> = grupos.iter().map(|g| g.list.iter().map(|m| m.name.as_str()).collect()).collect();
        assert_eq!(linhas, [vec!["Crimson Iron", "Sanguine Iron", "Sovereign Iron"], vec!["Sanguar Resin"]]);
        assert_eq!(bench.materials.tab_icon_names(MatTab::Forgemarks), ["Crimson Iron"]);

        let mut rnd = dado();
        let ferro = bench.materials.find("forgemark:sanguine-iron").cloned().expect("o arco tem o Sanguine Iron");
        assert!(pick_targets(&bench.item, &bench.data, &ferro).is_empty(), "item normal: não serve");
        let alchemy = bench.materials.find("alchemy").cloned().expect("alchemy");
        bench.apply(&alchemy, &[], &mut rnd).expect("a Alquimia serve no item normal");
        let todos: Vec<u64> = bench.item.mods.iter().map(|m| m.uid).collect();
        assert_eq!(pick_targets(&bench.item, &bench.data, &ferro), todos, "qualquer modificador, dos dois lados");

        let antes = bench.item.clone();
        let usado = bench.used.clone();
        let alvo = todos[0];
        let marcado = bench.apply_on(&ferro, &[], Some(alvo), &mut rnd).expect("o Sanguine Iron serve");
        assert_eq!(marcado.removed[0].uid, alvo);
        assert!(bench.forgemarks());
        let cartao = item_view(&bench.item, &bench.tiers, ModLang::Pt);
        let linha = cartao.pre.iter().chain(&cartao.suf).find(|l| l.uid == marcado.added[0].uid).expect("a marca está no cartão");
        assert_eq!((linha.text.as_str(), linha.forgemark), ("Marca da Forja Maior (Armas)", Some(Forgemark::Greater)));
        assert!(bench.copy_text().lines().any(|l| l == "Greater Forgemark (Weapons)"), "{}", bench.copy_text());
        // Com marca à espera, as outras moedas não servem e nada mais é alvo da Alquimia.
        assert!(craft::why_not(&bench.item, &bench.data, &alchemy, &[]).is_some());

        let reforjado = bench.reforge(&mut rnd).expect("a reforja serve no item marcado");
        assert_eq!(bench.history.last().map(|step| step.label.as_str()), Some("reforge"));
        assert!(!bench.forgemarks() && reforjado.added.len() == 1 && reforjado.added[0].fractured);
        assert_eq!(bench.used.len(), usado.len() + 1, "a reforja não entra no gasto, só o Sanguine Iron");
        assert!(bench.reforge(&mut rnd).is_err(), "sem marca, nada a reforjar");
        assert!(bench.undo() && bench.forgemarks());
        assert!(bench.undo());
        assert_eq!(bench.item, antes);

        // Na aljava, os Irons; no cinto, as Hides.
        let aljava = Bench::open("Quivers", 82).expect("Quivers.json abre");
        assert!(aljava.materials.find("forgemark:crimson-iron").is_some());
        let cinto = Bench::open("Belts", 82).expect("Belts.json abre");
        assert!(cinto.materials.find("forgemark:scarlet-hide").is_some() && cinto.materials.find("forgemark:vermilion-gold").is_none());
    }

    /// O jewel tem a aba das emoções no lugar das de essências e fluxos, e o limite do cartão segue o item: com a
    /// Contempt, 2 e 3 ou 3 e 2.
    #[test]
    fn a_bancada_do_jewel() {
        let mut bench = Bench::open("Ruby", 82).expect("rubi");
        assert_eq!(
            bench.materials.tabs(),
            [MatTab::Currencies, MatTab::Emotions, MatTab::Desecrate, MatTab::Forgemarks, MatTab::Omens]
        );
        assert_eq!(bench.materials.groups(MatTab::Emotions).len(), 13);
        assert_eq!(bench.materials.tab_icon_names(MatTab::Desecrate)[0], "Preserved Cranium");
        // Na lista de origem, a emoção de lado sorteado mostra as duas linhas.
        let grupos = origin_groups(&bench.materials.emotions, SideFilter::All, "", ModLang::En, &|nome| nome.to_owned());
        let linhas = |nome: &str| grupos.iter().find(|g| g.kind == nome).map(|g| g.rows.len());
        assert_eq!((linhas("Potent Liquid Contempt"), linhas("Diluted Liquid Ire")), (Some(2), Some(1)));

        let mut rng = Rng::new(3);
        bench.apply(craft::currency("alchemy").expect("moeda"), &[], &mut || rng.next_f64()).expect("alchemy");
        assert_eq!(item_view(&bench.item, &bench.tiers, ModLang::Pt).max, [2, 2]);
        let contempt = bench.materials.find("emotion:Potent Liquid Contempt").cloned().expect("a emoção");
        assert_eq!(at_risk(&bench.item, &bench.data, &contempt, &[]).len(), 4);
        bench.apply(&contempt, &[], &mut || rng.next_f64()).expect("contempt");
        let cartao = item_view(&bench.item, &bench.tiers, ModLang::Pt);
        assert_eq!((cartao.max.iter().sum::<usize>(), cartao.free_pre + cartao.free_suf), (5, 1));
        assert!(bench.copy_text().starts_with("Item Class: Jewels\nRarity: Rare\nRuby\nRuby\n"), "{}", bench.copy_text());
        // As outras classes continuam como estavam.
        let arco = Bench::open("Bows", 82).expect("arco");
        assert!(arco.materials.emotions.is_empty() && arco.materials.tabs().contains(&MatTab::Fluxes));
    }
}
