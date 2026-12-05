//! A oficina do guia "Craft básico": um item de treino para testar as moedas básicas sem gastar nada no jogo.
//! Porte de `pages/guides/workshop.component.ts`.
//!
//! As regras de espaço são as do jogo (1 prefixo e 1 sufixo no mágico, 3 e 3 no raro); os modificadores, os valores e
//! as chances são **ilustrativos**. Os modificadores são frases oficiais do PoE2DB (`modificadores.tsv`), que saem no
//! idioma do jogo, e as bases são luvas que existem no PoE 2 (o app em Electron tinha três bases que não existem nele).
//!
//! O sorteio vem de fora ([`Dice`]): os testes usam uma semente fixa e a tela, o relógio.

use crate::config::GameNames;

use super::{mod_line, Rarity};

/// Prefixo ou sufixo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Prefix,
    Suffix,
}

/// Um modificador possível: a frase oficial em inglês com `#` e a faixa de cada número.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolMod {
    pub key: &'static str,
    pub kind: Kind,
    pub mold: &'static str,
    pub ranges: &'static [(u32, u32)],
}

/// Os modificadores da oficina. Todos existem em luvas, como prefixo ou sufixo; as faixas não são as do jogo.
pub const POOL: &[PoolMod] = &[
    PoolMod { key: "life", kind: Kind::Prefix, mold: "+# to maximum Life", ranges: &[(20, 70)] },
    PoolMod { key: "armour", kind: Kind::Prefix, mold: "+# to Armour", ranges: &[(30, 120)] },
    PoolMod { key: "incarmour", kind: Kind::Prefix, mold: "#% increased Armour", ranges: &[(15, 60)] },
    PoolMod { key: "evasion", kind: Kind::Prefix, mold: "+# to Evasion Rating", ranges: &[(30, 120)] },
    PoolMod {
        key: "firedmg",
        kind: Kind::Prefix,
        mold: "Adds # to # Fire damage to Attacks",
        ranges: &[(3, 12), (14, 30)],
    },
    PoolMod { key: "fireres", kind: Kind::Suffix, mold: "+#% to Fire Resistance", ranges: &[(10, 40)] },
    PoolMod { key: "coldres", kind: Kind::Suffix, mold: "+#% to Cold Resistance", ranges: &[(10, 40)] },
    PoolMod { key: "lightres", kind: Kind::Suffix, mold: "+#% to Lightning Resistance", ranges: &[(10, 40)] },
    PoolMod { key: "str", kind: Kind::Suffix, mold: "+# to Strength", ranges: &[(8, 30)] },
    PoolMod { key: "speed", kind: Kind::Suffix, mold: "#% increased Attack Speed", ranges: &[(4, 14)] },
];

/// Bases de luva do PoE 2, nomes oficiais em inglês (o português sai de `names-pt.json`).
pub const BASES: &[&str] = &["Stocky Mitts", "Riveted Mitts", "Ringmail Gauntlets", "Plate Gauntlets"];

/// As moedas da oficina, na ordem dos botões.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orb {
    Transmute,
    Augment,
    Regal,
    Alchemy,
    Exalt,
    Chaos,
    Annul,
    Divine,
}

impl Orb {
    pub const ALL: [Self; 8] = [
        Self::Transmute,
        Self::Augment,
        Self::Regal,
        Self::Alchemy,
        Self::Exalt,
        Self::Chaos,
        Self::Annul,
        Self::Divine,
    ];

    /// Nome oficial em inglês (o português sai de `names-pt.json`, pelo idioma do jogo).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Transmute => "Orb of Transmutation",
            Self::Augment => "Orb of Augmentation",
            Self::Regal => "Regal Orb",
            Self::Alchemy => "Orb of Alchemy",
            Self::Exalt => "Exalted Orb",
            Self::Chaos => "Chaos Orb",
            Self::Annul => "Orb of Annulment",
            Self::Divine => "Divine Orb",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// Por que a moeda não pode ser usada agora. A chave do dicionário é a do app em Electron (`ws.why.*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Normal,
    Magic,
    MagicFull,
    NormalOrMagic,
    Rare,
    RareFull,
    NoMods,
}

impl Why {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Normal => "ws.why.normal",
            Self::Magic => "ws.why.magic",
            Self::MagicFull => "ws.why.magicFull",
            Self::NormalOrMagic => "ws.why.normalOrMagic",
            Self::Rare => "ws.why.rare",
            Self::RareFull => "ws.why.rareFull",
            Self::NoMods => "ws.why.noMods",
        }
    }
}

/// Um modificador que caiu no item: qual é e os números dele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolledMod {
    pub key: &'static str,
    pub kind: Kind,
    pub values: Vec<u32>,
}

impl RolledMod {
    fn pool(&self) -> Option<&'static PoolMod> {
        POOL.iter().find(|item| item.key == self.key)
    }

    /// A frase oficial em inglês, com os números.
    pub fn english(&self) -> String {
        let Some(pool) = self.pool() else { return String::new() };
        let mut values = self.values.iter();
        let mut parts = pool.mold.split('#');
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            match values.next() {
                Some(value) => out.push_str(&value.to_string()),
                None => out.push('#'),
            }
            out.push_str(part);
        }
        out
    }

    /// A frase no idioma do jogo.
    pub fn text(&self, names: GameNames) -> String {
        mod_line(&self.english(), names)
    }
}

/// O que aconteceu na última moeda, para a linha de baixo da oficina.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub orb: Orb,
    /// O modificador que a Orb of Annulment tirou.
    pub removed: Option<RolledMod>,
}

/// Um sorteio simples (xorshift), só para a oficina: não é seguro e não precisa ser.
#[derive(Debug, Clone)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    /// Um número de `0` a `n - 1`.
    pub fn below(&mut self, n: usize) -> usize {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        if n == 0 {
            0
        } else {
            (x % n as u64) as usize
        }
    }

    fn between(&mut self, (low, high): (u32, u32)) -> u32 {
        low + self.below((high - low + 1) as usize) as u32
    }
}

/// O item da oficina.
#[derive(Debug, Clone)]
pub struct Workshop {
    pub base: &'static str,
    pub rarity: Rarity,
    pub mods: Vec<RolledMod>,
    pub last: Option<Outcome>,
    used: [u32; 8],
    dice: Dice,
}

impl Workshop {
    pub fn new(seed: u64) -> Self {
        let mut dice = Dice::new(seed);
        let base = BASES[dice.below(BASES.len())];
        Self { base, rarity: Rarity::Normal, mods: Vec::new(), last: None, used: [0; 8], dice }
    }

    /// "Nova base": outra luva, normal, e a conta zerada.
    pub fn reset(&mut self) {
        self.base = BASES[self.dice.below(BASES.len())];
        self.rarity = Rarity::Normal;
        self.mods.clear();
        self.last = None;
        self.used = [0; 8];
    }

    /// Quantos prefixos e sufixos cabem na raridade de agora.
    pub fn cap(&self) -> (usize, usize) {
        cap_of(self.rarity)
    }

    pub fn count(&self, kind: Kind) -> usize {
        self.mods.iter().filter(|item| item.kind == kind).count()
    }

    pub fn used(&self, orb: Orb) -> u32 {
        self.used[orb.index()]
    }

    pub fn total(&self) -> u32 {
        self.used.iter().sum()
    }

    /// Por que a moeda não serve agora; `None` = serve.
    pub fn why(&self, orb: Orb) -> Option<Why> {
        let n = self.mods.len();
        let rarity = self.rarity;
        match orb {
            Orb::Transmute => (rarity != Rarity::Normal).then_some(Why::Normal),
            Orb::Augment if rarity != Rarity::Magic => Some(Why::Magic),
            Orb::Augment => (n >= 2).then_some(Why::MagicFull),
            Orb::Regal => (rarity != Rarity::Magic).then_some(Why::Magic),
            Orb::Alchemy => (rarity == Rarity::Rare).then_some(Why::NormalOrMagic),
            Orb::Exalt if rarity != Rarity::Rare => Some(Why::Rare),
            Orb::Exalt => (n >= 6).then_some(Why::RareFull),
            Orb::Chaos => (rarity != Rarity::Rare).then_some(Why::Rare),
            Orb::Annul => (rarity == Rarity::Normal || n == 0).then_some(Why::NoMods),
            Orb::Divine => (n == 0).then_some(Why::NoMods),
        }
    }

    /// Usa a moeda. Não faz nada (e devolve `false`) se ela não servir agora.
    pub fn apply(&mut self, orb: Orb) -> bool {
        if self.why(orb).is_some() {
            return false;
        }
        let mut removed = None;
        match orb {
            Orb::Transmute => {
                self.rarity = Rarity::Magic;
                self.mods.clear();
                self.add_one();
            }
            Orb::Augment | Orb::Exalt => {
                self.add_one();
            }
            Orb::Regal => {
                self.rarity = Rarity::Rare;
                self.add_one();
            }
            Orb::Alchemy => {
                self.rarity = Rarity::Rare;
                self.mods.clear();
                for _ in 0..4 {
                    self.add_one();
                }
            }
            Orb::Chaos => {
                let at = self.dice.below(self.mods.len());
                let out = self.mods.remove(at);
                // Sem lugar para outro (não acontece com esta lista), o que saiu volta.
                if !self.add_one() {
                    self.mods.push(out);
                }
            }
            Orb::Annul => {
                let at = self.dice.below(self.mods.len());
                removed = Some(self.mods.remove(at));
            }
            Orb::Divine => {
                for i in 0..self.mods.len() {
                    if let Some(pool) = self.mods[i].pool() {
                        self.mods[i].values = pool.ranges.iter().map(|range| self.dice.between(*range)).collect();
                    }
                }
            }
        }
        self.used[orb.index()] += 1;
        self.last = Some(Outcome { orb, removed });
        true
    }

    /// Acrescenta um modificador que caiba nos espaços livres e que o item ainda não tenha.
    fn add_one(&mut self) -> bool {
        let (prefixes, suffixes) = cap_of(self.rarity);
        let free = |kind: Kind| match kind {
            Kind::Prefix => self.count(Kind::Prefix) < prefixes,
            Kind::Suffix => self.count(Kind::Suffix) < suffixes,
        };
        let options: Vec<&PoolMod> = POOL
            .iter()
            .filter(|pool| free(pool.kind) && !self.mods.iter().any(|item| item.key == pool.key))
            .collect();
        if options.is_empty() {
            return false;
        }
        let pool = options[self.dice.below(options.len())];
        let values = pool.ranges.iter().map(|range| self.dice.between(*range)).collect();
        self.mods.push(RolledMod { key: pool.key, kind: pool.kind, values });
        true
    }
}

const fn cap_of(rarity: Rarity) -> (usize, usize) {
    match rarity {
        Rarity::Rare => (3, 3),
        Rarity::Magic => (1, 1),
        Rarity::Normal | Rarity::Unique => (0, 0),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::guides::has_mold;

    fn rodar(seed: u64, moedas: &[Orb]) -> Workshop {
        let mut oficina = Workshop::new(seed);
        for orb in moedas {
            oficina.apply(*orb);
        }
        oficina
    }

    #[test]
    fn todo_modificador_da_oficina_tem_molde_oficial() {
        for pool in POOL {
            assert!(has_mold(pool.mold), "{} não está em modificadores.tsv", pool.mold);
            assert_eq!(pool.mold.matches('#').count(), pool.ranges.len(), "{}", pool.key);
        }
    }

    #[test]
    fn o_caminho_comum_do_normal_ao_raro() {
        let mut oficina = Workshop::new(7);
        assert_eq!(oficina.rarity, Rarity::Normal);
        assert_eq!(oficina.why(Orb::Augment), Some(Why::Magic));
        assert!(oficina.apply(Orb::Transmute));
        assert_eq!((oficina.rarity, oficina.mods.len()), (Rarity::Magic, 1));
        assert!(oficina.apply(Orb::Augment));
        assert_eq!(oficina.mods.len(), 2);
        assert_eq!(oficina.why(Orb::Augment), Some(Why::MagicFull));
        let antes = oficina.mods.clone();
        assert!(oficina.apply(Orb::Regal));
        assert_eq!(oficina.rarity, Rarity::Rare);
        assert_eq!(&oficina.mods[..2], &antes[..], "a Regal mantém o que havia");
        assert_eq!(oficina.mods.len(), 3);
        assert_eq!(oficina.total(), 3);
        assert_eq!(oficina.used(Orb::Regal), 1);
    }

    #[test]
    fn moeda_que_nao_serve_nao_faz_nada() {
        let mut oficina = Workshop::new(3);
        assert!(!oficina.apply(Orb::Exalt));
        assert!(!oficina.apply(Orb::Divine));
        assert_eq!(oficina.total(), 0);
        assert!(oficina.last.is_none());
    }

    /// Em mil sorteios, nunca passa de 1+1 no mágico nem de 3+3 no raro, e nunca repete modificador.
    #[test]
    fn os_espacos_do_jogo_sao_respeitados() {
        for seed in 1..1000 {
            let mut oficina = Workshop::new(seed);
            for orb in Orb::ALL.iter().cycle().take(40) {
                oficina.apply(*orb);
                let (p, s) = oficina.cap();
                assert!(oficina.count(Kind::Prefix) <= p, "semente {seed}");
                assert!(oficina.count(Kind::Suffix) <= s, "semente {seed}");
                let mut chaves: Vec<_> = oficina.mods.iter().map(|m| m.key).collect();
                chaves.sort_unstable();
                chaves.dedup();
                assert_eq!(chaves.len(), oficina.mods.len(), "semente {seed}");
            }
        }
    }

    #[test]
    fn alquimia_faz_raro_com_quatro_e_exaltar_enche_ate_seis() {
        let mut oficina = rodar(11, &[Orb::Alchemy]);
        assert_eq!((oficina.rarity, oficina.mods.len()), (Rarity::Rare, 4));
        assert!(oficina.apply(Orb::Exalt));
        assert!(oficina.apply(Orb::Exalt));
        assert_eq!(oficina.mods.len(), 6);
        assert_eq!(oficina.why(Orb::Exalt), Some(Why::RareFull));
        assert_eq!(oficina.why(Orb::Alchemy), Some(Why::NormalOrMagic));
    }

    #[test]
    fn anular_conta_o_que_saiu_e_caos_troca_um() {
        let mut oficina = rodar(5, &[Orb::Alchemy]);
        let antes = oficina.mods.clone();
        assert!(oficina.apply(Orb::Annul));
        let saiu = oficina.last.as_ref().and_then(|last| last.removed.clone()).expect("o que saiu");
        assert!(antes.contains(&saiu));
        assert!(!oficina.mods.contains(&saiu));
        assert_eq!(oficina.mods.len(), 3);
        assert!(oficina.apply(Orb::Chaos));
        assert_eq!(oficina.mods.len(), 3, "o caos tira um e põe outro");
    }

    #[test]
    fn divino_muda_so_os_numeros() {
        let mut oficina = rodar(9, &[Orb::Alchemy]);
        let chaves: Vec<_> = oficina.mods.iter().map(|m| m.key).collect();
        assert!(oficina.apply(Orb::Divine));
        assert_eq!(chaves, oficina.mods.iter().map(|m| m.key).collect::<Vec<_>>());
    }

    #[test]
    fn nova_base_zera_tudo() {
        let mut oficina = rodar(2, &[Orb::Transmute, Orb::Augment]);
        oficina.reset();
        assert_eq!((oficina.rarity, oficina.mods.len(), oficina.total()), (Rarity::Normal, 0, 0));
        assert!(oficina.last.is_none());
        assert!(BASES.contains(&oficina.base));
    }

    #[test]
    fn a_frase_sai_no_idioma_do_jogo() {
        let vida = RolledMod { key: "life", kind: Kind::Prefix, values: vec![35] };
        assert_eq!(vida.english(), "+35 to maximum Life");
        assert_eq!(vida.text(GameNames::Pt), "+35 de vida máxima");
        let fogo = RolledMod { key: "firedmg", kind: Kind::Prefix, values: vec![4, 20] };
        assert_eq!(fogo.english(), "Adds 4 to 20 Fire damage to Attacks");
        assert_eq!(fogo.text(GameNames::Pt), "Adiciona de 4 a 20 de dano de fogo aos ataques");
    }
}
