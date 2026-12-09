//! O veredito do comparador com o PoB2: do antes e depois que o motor calculou ([`Comparison`]) às quatro faixas que o
//! card mostra (Melhora, Troca, Quase igual, Piora), com o motivo e os alertas.
//!
//! Decidido na Fase C3 (`docs/PLANO_COMPARADOR_POB2.md`, seção 2.4, "Veredito"): uma regra própria e curta, no lugar
//! dos 23 níveis da PR do `upstream`. O motivo fala de **dano** (o DPS do PoB2) e de **defesa** (o EHP do PoB2), e dois
//! alertas passam por cima de tudo, porque o jogador perde algo que talvez não veja nos números: a resistência que sai
//! do máximo e o requisito de atributo que a build deixa de atender. Os limiares ficam numa tabela só, [`LIMITS`].
//!
//! Sem texto aqui: a tela escolhe as frases no dicionário.

use serde::{Deserialize, Serialize};

use crate::pob::{Comparison, SlotChange, Stats};

/// Os limiares da regra, numa tabela só.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Mudança de dano ou de defesa abaixo disto (em %) não conta: é "Quase igual".
    pub meaningful_pct: f64,
    /// Quanto o dano pesa na nota que escolhe o melhor slot.
    pub damage_weight: f64,
    /// Quanto a defesa pesa (a metade, como os pesos de fábrica da busca da PR: Full DPS 1, EHP 0,5).
    pub defence_weight: f64,
    /// Diferença menor que isto, num número sem porcentagem (vida, resistência), não aparece.
    pub min_delta: f64,
    /// Diferença menor que isto (em %), no dano e na defesa, não aparece.
    pub min_pct: f64,
}

pub const LIMITS: Limits =
    Limits { meaningful_pct: 1.0, damage_weight: 1.0, defence_weight: 0.5, min_delta: 0.5, min_pct: 0.05 };

/// A faixa do veredito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Band {
    /// A build ganha sem perder nada que importe.
    Better,
    /// Ganha numa coisa e perde em outra.
    Tradeoff,
    /// Diferença pequena demais para importar.
    Same,
    /// Perde, sai do máximo de resistência ou não atende o requisito.
    Worse,
}

impl Band {
    /// Para escolher o melhor slot: maior é melhor.
    pub const fn rank(self) -> u8 {
        match self {
            Self::Better => 3,
            Self::Tradeoff => 2,
            Self::Same => 1,
            Self::Worse => 0,
        }
    }
}

/// Um número que o card mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatKey {
    Dps,
    MinionDps,
    TotalEhp,
    Life,
    EnergyShield,
    Mana,
    Spirit,
    Armour,
    Evasion,
    FireRes,
    ColdRes,
    LightningRes,
    ChaosRes,
}

impl StatKey {
    /// Na ordem em que aparecem quando a mudança é parecida.
    pub const ALL: [Self; 13] = [
        Self::Dps,
        Self::MinionDps,
        Self::TotalEhp,
        Self::Life,
        Self::EnergyShield,
        Self::FireRes,
        Self::ColdRes,
        Self::LightningRes,
        Self::ChaosRes,
        Self::Mana,
        Self::Spirit,
        Self::Armour,
        Self::Evasion,
    ];

    /// A chave na saída do PoB2 e se é dos lacaios.
    pub const fn pob(self) -> (&'static str, bool) {
        match self {
            Self::Dps => ("CombinedDPS", false),
            Self::MinionDps => ("CombinedDPS", true),
            Self::TotalEhp => ("TotalEHP", false),
            Self::Life => ("Life", false),
            Self::EnergyShield => ("EnergyShield", false),
            Self::Mana => ("Mana", false),
            Self::Spirit => ("Spirit", false),
            Self::Armour => ("Armour", false),
            Self::Evasion => ("Evasion", false),
            Self::FireRes => ("FireResist", false),
            Self::ColdRes => ("ColdResist", false),
            Self::LightningRes => ("LightningResist", false),
            Self::ChaosRes => ("ChaosResist", false),
        }
    }

    /// Quanto falta para o máximo desta resistência, na saída do PoB2.
    pub const fn missing(self) -> Option<&'static str> {
        match self {
            Self::FireRes => Some("MissingFireResist"),
            Self::ColdRes => Some("MissingColdResist"),
            Self::LightningRes => Some("MissingLightningResist"),
            Self::ChaosRes => Some("MissingChaosResist"),
            _ => None,
        }
    }

    pub const fn is_resist(self) -> bool {
        self.missing().is_some()
    }

    /// A diferença se lê em porcentagem do valor de antes (o dano e a defesa); nos outros, o número em si.
    pub const fn relative(self) -> bool {
        matches!(self, Self::Dps | Self::MinionDps | Self::TotalEhp)
    }

    /// O valor deste número num conjunto da saída do PoB2.
    pub fn value(self, stats: &Stats) -> Option<f64> {
        let (key, minion) = self.pob();
        stats.get(key, minion)
    }

    fn capped(self, stats: &Stats) -> Option<bool> {
        Some(stats.get(self.missing()?, false)? <= 0.0)
    }
}

/// Um número que mudou.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub stat: StatKey,
    pub before: f64,
    pub after: f64,
    pub delta: f64,
    /// A mudança em % do valor de antes, quando ele passa de zero.
    pub pct: Option<f64>,
    /// Resistência no máximo antes e depois (`None` para o que não é resistência ou o PoB2 não disse).
    pub capped_before: Option<bool>,
    pub capped_after: Option<bool>,
}

impl Row {
    /// Resistência que estava no máximo e saiu dele.
    pub fn cap_lost(&self) -> bool {
        self.capped_before == Some(true) && self.capped_after == Some(false)
    }

    /// Resistência que mudou e continua no máximo (o próprio máximo mudou junto).
    pub fn cap_kept(&self) -> bool {
        self.capped_before == Some(true) && self.capped_after == Some(true)
    }

    /// O peso da mudança, para a ordem das linhas.
    fn weight(&self) -> f64 {
        match self.pct {
            Some(pct) => pct.abs(),
            None if self.before.abs() > 0.0 => (self.delta / self.before * 100.0).abs(),
            None => self.delta.abs(),
        }
    }
}

/// Um atributo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Attr {
    Str,
    Dex,
    Int,
}

impl Attr {
    pub const ALL: [Self; 3] = [Self::Str, Self::Dex, Self::Int];

    /// O atributo e o requisito, na saída do PoB2.
    pub const fn pob(self) -> (&'static str, &'static str) {
        match self {
            Self::Str => ("Str", "ReqStr"),
            Self::Dex => ("Dex", "ReqDex"),
            Self::Int => ("Int", "ReqInt"),
        }
    }
}

/// Um requisito que a build deixa de atender com o item.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Unmet {
    pub attr: Attr,
    pub need: f64,
    pub have: f64,
}

/// O motivo, numa frase (a tela escolhe as palavras).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    BothUp,
    DamageUp,
    DefenceUp,
    DamageForDefence,
    DefenceForDamage,
    DamageDown,
    DefenceDown,
    BothDown,
    Same,
    /// Mais dano, mas esta resistência sai do máximo.
    DamageButCap(StatKey),
    /// Esta resistência sai do máximo.
    Cap(StatKey),
    /// A build não atende o requisito deste atributo.
    Requirement(Attr),
}

/// O veredito do item num slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotVerdict {
    /// O nome do slot no PoB2 (`Helmet`, `Ring 1`).
    pub slot: String,
    pub replacing: Option<String>,
    pub band: Band,
    pub reason: Reason,
    /// A mudança do dano e da defesa, em %.
    pub damage_pct: Option<f64>,
    pub defence_pct: Option<f64>,
    /// A nota que escolhe o melhor slot dentro da mesma faixa.
    pub score: f64,
    /// Os números que mudaram, do mais importante para o menos: as resistências que saem do máximo, o dano, a defesa,
    /// e o resto pelo tamanho da mudança.
    pub rows: Vec<Row>,
    pub unmet: Vec<Unmet>,
}

impl SlotVerdict {
    pub fn caps_lost(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| row.cap_lost())
    }

    pub fn caps_kept(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| row.cap_kept())
    }
}

/// O veredito do item: um por slot onde ele cabe, e o recomendado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub slots: Vec<SlotVerdict>,
    /// O slot recomendado: a melhor faixa e, nela, a maior nota. `None` quando o item não cabe em slot nenhum.
    pub best: Option<usize>,
}

impl Verdict {
    pub fn best(&self) -> Option<&SlotVerdict> {
        self.slots.get(self.best?)
    }
}

/// O veredito de uma comparação.
pub fn judge(cmp: &Comparison) -> Verdict {
    let damage = damage_stat(&cmp.before);
    let slots: Vec<SlotVerdict> = cmp.slots.iter().map(|slot| judge_slot(cmp, slot, damage)).collect();
    let best = slots
        .iter()
        .enumerate()
        .max_by(|(ia, a), (ib, b)| {
            (a.band.rank(), a.score)
                .partial_cmp(&(b.band.rank(), b.score))
                .unwrap_or(std::cmp::Ordering::Equal)
                // No empate, o primeiro slot (Ring 1 antes de Ring 2).
                .then(ib.cmp(ia))
        })
        .map(|(index, _)| index);
    Verdict { slots, best }
}

/// Qual DPS conta como o dano da build: o do personagem, ou o dos lacaios quando o do personagem é zero (build de
/// lacaio, em que o PoB2 grava 0 para o personagem).
pub fn damage_stat(before: &Stats) -> StatKey {
    let player = StatKey::Dps.value(before).unwrap_or(0.0);
    let minion = StatKey::MinionDps.value(before).unwrap_or(0.0);
    if player <= 0.0 && minion > 0.0 {
        StatKey::MinionDps
    } else {
        StatKey::Dps
    }
}

fn pct(before: f64, after: f64) -> Option<f64> {
    (before > 0.0).then(|| (after - before) / before * 100.0)
}

fn judge_slot(cmp: &Comparison, slot: &SlotChange, damage: StatKey) -> SlotVerdict {
    let before = &cmp.before;
    let after = &slot.after;
    let mut rows: Vec<Row> = StatKey::ALL
        .iter()
        .filter_map(|&stat| {
            let (b, a) = (stat.value(before)?, stat.value(after)?);
            let row = Row {
                stat,
                before: b,
                after: a,
                delta: a - b,
                pct: if stat.relative() { pct(b, a) } else { None },
                capped_before: stat.capped(before),
                capped_after: stat.capped(after),
            };
            let shows = match row.pct {
                Some(p) => p.abs() >= LIMITS.min_pct,
                None => row.delta.abs() >= LIMITS.min_delta,
            };
            (shows || row.cap_lost()).then_some(row)
        })
        .collect();
    let order = |row: &Row| -> u8 {
        match row.stat {
            _ if row.cap_lost() => 0,
            s if s == damage => 1,
            StatKey::TotalEhp => 2,
            _ => 3,
        }
    };
    rows.sort_by(|a, b| {
        order(a).cmp(&order(b)).then(b.weight().partial_cmp(&a.weight()).unwrap_or(std::cmp::Ordering::Equal))
    });

    let damage_pct = pct(damage.value(before).unwrap_or(0.0), damage.value(after).unwrap_or(0.0));
    let defence_pct =
        pct(StatKey::TotalEhp.value(before).unwrap_or(0.0), StatKey::TotalEhp.value(after).unwrap_or(0.0));
    let unmet = unmet(before, after);
    let m = LIMITS.meaningful_pct;
    let up = |p: Option<f64>| p.is_some_and(|p| p >= m);
    let down = |p: Option<f64>| p.is_some_and(|p| p <= -m);
    let cap = rows.iter().find(|row| row.cap_lost()).map(|row| row.stat);

    let (band, reason) = if let Some(first) = unmet.first() {
        (Band::Worse, Reason::Requirement(first.attr))
    } else if let Some(stat) = cap {
        (Band::Worse, if up(damage_pct) { Reason::DamageButCap(stat) } else { Reason::Cap(stat) })
    } else {
        match (up(damage_pct), down(damage_pct), up(defence_pct), down(defence_pct)) {
            (true, _, true, _) => (Band::Better, Reason::BothUp),
            (true, _, _, true) => (Band::Tradeoff, Reason::DamageForDefence),
            (_, true, true, _) => (Band::Tradeoff, Reason::DefenceForDamage),
            (true, _, false, false) => (Band::Better, Reason::DamageUp),
            (false, false, true, _) => (Band::Better, Reason::DefenceUp),
            (_, true, _, true) => (Band::Worse, Reason::BothDown),
            (_, true, false, false) => (Band::Worse, Reason::DamageDown),
            (false, false, _, true) => (Band::Worse, Reason::DefenceDown),
            _ => (Band::Same, Reason::Same),
        }
    };
    let score =
        damage_pct.unwrap_or(0.0) * LIMITS.damage_weight + defence_pct.unwrap_or(0.0) * LIMITS.defence_weight;
    SlotVerdict {
        slot: slot.slot.clone(),
        replacing: slot.replacing.clone(),
        band,
        reason,
        damage_pct,
        defence_pct,
        score,
        rows,
        unmet,
    }
}

/// Os requisitos que a build deixa de atender com o item (ou que ficam mais longe de atender).
fn unmet(before: &Stats, after: &Stats) -> Vec<Unmet> {
    Attr::ALL
        .iter()
        .filter_map(|&attr| {
            let (have_key, need_key) = attr.pob();
            let need = after.get(need_key, false)?;
            let have = after.get(have_key, false).unwrap_or(0.0);
            if need <= have {
                return None;
            }
            // Já faltava antes, pelo menos o mesmo tanto: não é culpa do item.
            let need_before = before.get(need_key, false).unwrap_or(0.0);
            let have_before = before.get(have_key, false).unwrap_or(0.0);
            let gap_before = need_before - have_before;
            (gap_before <= 0.0 || need - have > gap_before).then_some(Unmet { attr, need, have })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::pob::{ItemInfo, SlotChange};

    fn stats(pairs: &[(&str, f64)]) -> Stats {
        let mut stats = Stats::default();
        for (key, value) in pairs {
            if let Some(key) = key.strip_prefix("Minion.") {
                stats.minion.insert(key.to_owned(), *value);
            } else {
                stats.player.insert((*key).to_owned(), *value);
            }
        }
        stats
    }

    /// Uma build de ataque, com as resistências elementais no máximo.
    fn antes() -> Stats {
        stats(&[
            ("CombinedDPS", 12480.0),
            ("TotalEHP", 9310.0),
            ("Life", 1204.0),
            ("EnergyShield", 312.0),
            ("Mana", 148.0),
            ("FireResist", 75.0),
            ("ColdResist", 75.0),
            ("LightningResist", 75.0),
            ("ChaosResist", -10.0),
            ("MissingFireResist", 0.0),
            ("MissingColdResist", 0.0),
            ("MissingLightningResist", 0.0),
            ("MissingChaosResist", 85.0),
            ("Str", 79.0),
            ("Dex", 140.0),
            ("Int", 60.0),
            ("ReqStr", 70.0),
            ("ReqDex", 120.0),
        ])
    }

    /// Os números de antes com estas trocas.
    fn com(trocas: &[(&str, f64)]) -> Stats {
        let mut depois = antes();
        for (key, value) in trocas {
            depois.player.insert((*key).to_owned(), *value);
        }
        depois
    }

    fn comparacao(slots: Vec<(&str, Stats)>) -> Comparison {
        Comparison {
            item: ItemInfo { name: "Rapture Shell".into(), base: "Sacramental Robe".into(), rarity: "RARE".into(), ..Default::default() },
            before: antes(),
            slots: slots
                .into_iter()
                .map(|(slot, after)| SlotChange { slot: slot.into(), replacing: Some("Vile Mantle".into()), after })
                .collect(),
        }
    }

    fn um(trocas: &[(&str, f64)]) -> SlotVerdict {
        let veredito = judge(&comparacao(vec![("Body Armour", com(trocas))]));
        assert_eq!(veredito.best, Some(0));
        veredito.slots.into_iter().next().unwrap()
    }

    #[test]
    fn mais_dano_e_mais_defesa_e_melhora() {
        let v = um(&[("CombinedDPS", 14776.0), ("TotalEHP", 9420.0), ("Life", 1288.0)]);
        assert_eq!((v.band, v.reason), (Band::Better, Reason::BothUp));
        assert!((v.damage_pct.unwrap() - 18.397).abs() < 0.01);
        assert_eq!(v.rows[0].stat, StatKey::Dps, "o dano primeiro");
        assert_eq!(v.rows[1].stat, StatKey::TotalEhp, "depois a defesa");
        assert_eq!(v.rows.len(), 3, "só o que mudou: {:?}", v.rows);
    }

    #[test]
    fn ganhar_numa_e_perder_na_outra_e_troca() {
        let v = um(&[("CombinedDPS", 13241.0), ("TotalEHP", 9000.0), ("Life", 1162.0)]);
        assert_eq!((v.band, v.reason), (Band::Tradeoff, Reason::DamageForDefence));
        let v = um(&[("CombinedDPS", 12000.0), ("TotalEHP", 9800.0)]);
        assert_eq!((v.band, v.reason), (Band::Tradeoff, Reason::DefenceForDamage));
    }

    #[test]
    fn menos_de_um_por_cento_e_quase_igual() {
        let v = um(&[("CombinedDPS", 12530.0), ("TotalEHP", 9300.0), ("Mana", 160.0)]);
        assert_eq!((v.band, v.reason), (Band::Same, Reason::Same));
        assert!(v.rows.iter().any(|row| row.stat == StatKey::Mana), "a mana mudou e aparece");
    }

    #[test]
    fn perder_dano_ou_defesa_e_piora() {
        assert_eq!(um(&[("CombinedDPS", 11000.0)]).reason, Reason::DamageDown);
        assert_eq!(um(&[("TotalEHP", 9000.0)]).reason, Reason::DefenceDown);
        let v = um(&[("CombinedDPS", 11000.0), ("TotalEHP", 9000.0)]);
        assert_eq!((v.band, v.reason), (Band::Worse, Reason::BothDown));
    }

    #[test]
    fn resistencia_que_sai_do_maximo_e_piora_mesmo_com_mais_dano() {
        let v = um(&[("CombinedDPS", 12879.0), ("FireResist", 68.0), ("MissingFireResist", 7.0), ("TotalEHP", 8702.0)]);
        assert_eq!((v.band, v.reason), (Band::Worse, Reason::DamageButCap(StatKey::FireRes)));
        assert_eq!(v.rows[0].stat, StatKey::FireRes, "o alerta vem antes de tudo");
        assert_eq!(v.caps_lost().count(), 1);
        let v = um(&[("FireResist", 68.0), ("MissingFireResist", 7.0)]);
        assert_eq!(v.reason, Reason::Cap(StatKey::FireRes));
    }

    #[test]
    fn resistencia_que_cai_com_o_maximo_continua_no_maximo() {
        // O item tirava +3% do máximo de resistência a fogo: 78 no máximo de 78 vira 75 no máximo de 75.
        let mut antes = antes();
        antes.player.insert("FireResist".into(), 78.0);
        let depois = com(&[("FireResist", 75.0), ("CombinedDPS", 14776.0), ("TotalEHP", 9402.0)]);
        let cmp = Comparison { before: antes, ..comparacao(vec![("Body Armour", depois)]) };
        let v = &judge(&cmp).slots[0];
        assert_eq!(v.band, Band::Better);
        assert_eq!(v.caps_kept().map(|row| row.stat).collect::<Vec<_>>(), vec![StatKey::FireRes]);
    }

    #[test]
    fn requisito_que_a_build_nao_atende_e_piora() {
        let v = um(&[("CombinedDPS", 13000.0), ("ReqDex", 186.0)]);
        assert_eq!((v.band, v.reason), (Band::Worse, Reason::Requirement(Attr::Dex)));
        assert_eq!(v.unmet, vec![Unmet { attr: Attr::Dex, need: 186.0, have: 140.0 }]);
    }

    #[test]
    fn requisito_que_ja_faltava_nao_e_culpa_do_item() {
        let mut antes = antes();
        antes.player.insert("ReqInt".into(), 90.0);
        let depois = {
            let mut d = com(&[("CombinedDPS", 13000.0)]);
            d.player.insert("ReqInt".into(), 90.0);
            d
        };
        let cmp = Comparison { before: antes, ..comparacao(vec![("Body Armour", depois)]) };
        let v = &judge(&cmp).slots[0];
        assert!(v.unmet.is_empty());
        assert_eq!(v.band, Band::Better);
    }

    #[test]
    fn build_de_lacaio_conta_o_dano_dos_lacaios() {
        let antes = stats(&[("CombinedDPS", 0.0), ("Minion.CombinedDPS", 19326.0), ("TotalEHP", 16371.0)]);
        let depois = stats(&[("CombinedDPS", 0.0), ("Minion.CombinedDPS", 21000.0), ("TotalEHP", 16371.0)]);
        let cmp = Comparison { before: antes, ..comparacao(vec![("Helmet", depois)]) };
        let v = &judge(&cmp).slots[0];
        assert_eq!((v.band, v.reason), (Band::Better, Reason::DamageUp));
        assert_eq!(v.rows[0].stat, StatKey::MinionDps);
    }

    #[test]
    fn o_recomendado_e_a_melhor_faixa_e_depois_a_maior_nota() {
        let cmp = comparacao(vec![
            ("Ring 1", com(&[("CombinedDPS", 12000.0), ("TotalEHP", 9000.0)])),
            ("Ring 2", com(&[("CombinedDPS", 13241.0), ("TotalEHP", 9000.0)])),
        ]);
        let v = judge(&cmp);
        assert_eq!(v.best().map(|slot| slot.slot.as_str()), Some("Ring 2"));
        assert_eq!(v.slots[0].band, Band::Worse);
        assert_eq!(v.slots[1].band, Band::Tradeoff);
        let iguais = comparacao(vec![("Ring 1", antes()), ("Ring 2", antes())]);
        assert_eq!(judge(&iguais).best, Some(0), "no empate, o primeiro");
        assert_eq!(judge(&comparacao(vec![])).best, None, "item sem slot");
    }
}
