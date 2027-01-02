//! A receita por vaga do planejador de Craft (docs/PLANO_CORRECAO_CRAFT.md, seção 7).
//!
//! Cada alvo precisa de uma **fonte**: o passo que o põe no item. As fontes seguras são poucas, e cada uma serve a um
//! alvo só: uma do item mágico (Transmutation até sair; não saiu, Annulment), uma da vaga de criação (essência, Perfect
//! Essence ou Alloy; com o Omen of Sinistral ou Dextral Crystallisation, a troca tira só do lado dele), uma da profanação (osso, escolhe entre três; não veio, Omen of Light + Annulment) e uma de cada
//! lado que ainda não tem alvo (Exalted do lado; errou, desfaz sem arriscar). O resto é tentativa.
//!
//! A receita decide de onde vem cada alvo ([`SlotPolicy::split`]), segue a ordem que as regras do jogo impõem e, em
//! cada passo, só usa o que **não pode tirar um alvo que já está no item** ([`craft::removal_candidates`]) **nem travar
//! a família de um alvo que falta** ([`odds::lock_chance`]). Quando não há passo seguro, ela **para**
//! ([`Next::Stuck`]): não usa Annulment nem Chaos ao acaso. O [`Outline`] diz, para a tela, de onde vem cada alvo, o
//! roteiro do ramo mais provável, o que ficou sem fonte segura e qual material desmarcado destravaria.
//!
//! Ela não guarda nada de um passo para o outro: olha o item de agora e decide. Se a sorte muda o item (o Regal traz
//! um alvo de graça, o item mágico traz outro alvo que o esperado), a divisão é refeita sozinha.
//!
//! O Omen of Homogenising Exaltation não entra em nenhum passo: ele não cai desde a 0.4.0 e só existe no Standard.

use crate::craft::{self, CraftItem, CraftMod, CraftRow, Material, ModSource, Omen, Rarity, Side};

use super::odds;
use super::plan::{lord_omen, Next, Plan, Policy, Reveal, Step, ECHOES};

const SIDES: [Side; 2] = [Side::Prefix, Side::Suffix];

const fn ix(side: Side) -> usize {
    match side {
        Side::Prefix => 0,
        Side::Suffix => 1,
    }
}

/// O Crystallisation de um lado: a Perfect Essence ou o Alloy só tira modificador dali.
const fn crys_id(side: Side) -> &'static str {
    match side {
        Side::Prefix => "om-sin-crys",
        Side::Suffix => "om-dex-crys",
    }
}

/// Quanto a chance precisa subir para a moeda ir para a versão de cima (Greater, Perfect): sem a folga, ela subiria de
/// versão por um ponto de chance.
const VERSION_MARGIN: f64 = 0.05;
/// Quantos passos o roteiro percorre antes de desistir (o ramo mais provável tem bem menos).
const OUTLINE_MAX: usize = 40;
/// Uma tentativa sem volta entra no roteiro como "saiu" a partir desta chance (somando as tentativas que cabem).
const LIKELY: f64 = 0.5;

/// De onde vem um alvo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Já está no item.
    Have,
    /// Do item mágico: Transmutation até sair.
    Magic,
    /// Da essência (a vaga de criação).
    Essence,
    /// Da Perfect Essence ou do Alloy (a mesma vaga de criação).
    Perfect,
    /// Do laço do lado limpo: Exalted do lado; errou, desfaz.
    Loop,
    /// Da profanação.
    Desecration,
    /// De uma tentativa em vaga sobrando.
    Spare,
    /// De uma troca com Chaos em que só lixo pode sair.
    Swap,
    /// De uma tentativa sem volta: depende de sorte.
    Luck,
    /// Sem fonte segura.
    None,
}

impl Source {
    /// A chave do nome da fonte no dicionário.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Have => "plan.slot.src.have",
            Self::Magic => "plan.slot.src.magic",
            Self::Essence => "plan.slot.src.essence",
            Self::Perfect => "plan.slot.src.perfect",
            Self::Loop => "plan.slot.src.loop",
            Self::Desecration => "plan.slot.src.desecration",
            Self::Spare => "plan.slot.src.spare",
            Self::Swap => "plan.slot.src.swap",
            Self::Luck => "plan.slot.src.luck",
            Self::None => "plan.slot.src.none",
        }
    }

    /// O alvo chega sem depender de tentativa sem volta.
    pub const fn safe(self) -> bool {
        !matches!(self, Self::Luck | Self::None)
    }
}

/// O que um passo do roteiro é.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// Transmutation até sair um dos alvos aceitos.
    Fish,
    /// Transmutation, qualquer modificador serve (o item só precisa ficar mágico).
    AnyMod,
    Essence,
    Regal,
    Perfect,
    /// Encher o lado de lixo, para a Perfect Essence ou o Alloy tirar dali.
    Fill,
    /// Tirar um modificador que não serve, sem arriscar alvo.
    Clear,
    /// O laço do lado limpo.
    Loop,
    /// Tentativa em vaga sobrando.
    Spare,
    Desecrate,
    /// Troca com Chaos em que só lixo pode sair.
    Swap,
    /// Tentativa sem volta na vaga que sobrou.
    Last,
}

impl StepKind {
    /// A chave da explicação do passo no dicionário.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Fish => "plan.slot.step.fish",
            Self::AnyMod => "plan.slot.step.anyMod",
            Self::Essence => "plan.slot.step.essence",
            Self::Regal => "plan.slot.step.regal",
            Self::Perfect => "plan.slot.step.perfect",
            Self::Fill => "plan.slot.step.fill",
            Self::Clear => "plan.slot.step.clear",
            Self::Loop => "plan.slot.step.loop",
            Self::Spare => "plan.slot.step.spare",
            Self::Desecrate => "plan.slot.step.desecrate",
            Self::Swap => "plan.slot.step.swap",
            Self::Last => "plan.slot.step.last",
        }
    }
}

/// Um passo do roteiro.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineStep {
    pub kind: StepKind,
    /// O material e os presságios.
    pub step: Step,
    /// Os alvos que podem sair neste passo (os índices).
    pub targets: Vec<usize>,
    /// A chance de sair um deles numa tentativa (1 = certo).
    pub chance: f64,
    /// O que desfaz o erro, quando o passo se repete sem risco.
    pub undo: Option<Step>,
    /// A chance de uma tentativa travar a família de um alvo (só nas tentativas sem volta).
    pub lock: f64,
    /// Quantas tentativas cabem, quando o passo não se repete à vontade.
    pub tries: Option<u32>,
}

/// O roteiro da receita por vaga a partir de um item: o ramo mais provável.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// De onde vem cada alvo.
    pub sources: Vec<Source>,
    pub steps: Vec<OutlineStep>,
    /// Os alvos que ficaram sem fonte segura (os índices).
    pub uncovered: Vec<usize>,
    /// Os materiais desmarcados que dariam fonte segura a mais um alvo (o nome em inglês).
    pub unlocks: Vec<String>,
}

/// O que a conta pode usar: as essências e os ossos marcados e os presságios de cada passo.
#[derive(Debug, Clone)]
struct Kit {
    /// A essência de cada alvo (a marcada mais fraca que dá o tier pedido) e a Perfect Essence ou o Alloy.
    essence: Vec<Option<Material>>,
    perfect: Vec<Option<Material>>,
    bones: Vec<Material>,
    annul_side: [bool; 2],
    exalt_side: [bool; 2],
    erasure: [bool; 2],
    necro: [bool; 2],
    /// O Crystallisation de cada lado: a Perfect Essence ou o Alloy só tira modificador dali.
    crys: [bool; 2],
    whittling: bool,
    light: bool,
    echoes: bool,
}

impl Kit {
    fn of(plan: &Plan, allows: &dyn Fn(&str) -> bool) -> Self {
        let omen_ok = |id: &str| craft::omen(id).is_some_and(|o| allows(o.name));
        let pick = |list: &[Material]| -> Option<Material> {
            list.iter()
                .filter(|mat| allows(&mat.name))
                .min_by_key(|mat| (mat.row.as_ref().map_or(0, |row| row.lvl), mat.name.clone()))
                .cloned()
        };
        let ilvl = plan.start.ilvl;
        Self {
            essence: plan.sources.iter().map(|fontes| pick(&fontes.essences)).collect(),
            perfect: plan.sources.iter().map(|fontes| pick(&fontes.perfect)).collect(),
            bones: craft::bone_materials(&plan.data)
                .into_iter()
                .filter(|mat| !mat.altered && mat.max_ilvl.is_none_or(|maximo| ilvl <= maximo) && allows(&mat.name))
                .collect(),
            annul_side: [omen_ok("om-sin-ann"), omen_ok("om-dex-ann")],
            exalt_side: [omen_ok("om-sin-exal"), omen_ok("om-dex-exal")],
            erasure: [omen_ok("om-sin-eras"), omen_ok("om-dex-eras")],
            necro: [omen_ok("om-sin-necro"), omen_ok("om-dex-necro")],
            crys: ["om-sin-crys", "om-dex-crys"].map(|id| plan.crystallises() && omen_ok(id)),
            whittling: omen_ok("om-whit"),
            light: omen_ok("om-light"),
            echoes: omen_ok(ECHOES),
        }
    }
}

/// O profanado do item (um por item).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dese {
    Free,
    /// É um modificador que não serve e pode sair com o Omen of Light.
    Junk,
    /// É um alvo, ou não sai mais (fraturado, por revelar).
    Taken,
}

/// O item, olhando os alvos.
#[derive(Debug, Clone)]
struct Look {
    /// Por alvo: já está no item, com o tier pedido.
    kept: Vec<bool>,
    /// Por alvo: a família está ocupada por um modificador que não serve (o alvo não entra enquanto ele estiver lá).
    locked: Vec<bool>,
    /// Por modificador do item: serve a um alvo.
    kept_mod: Vec<bool>,
    count: [usize; 2],
    junk: [usize; 2],
    kept_side: [usize; 2],
    /// Alvos no item que podem sair (não fraturados).
    kept_loose: usize,
    /// A vaga de criação está ocupada.
    creation: bool,
    dese: Dese,
    /// Quantos cabem de cada lado no item, já raro ([`craft::item_caps`]).
    caps: [usize; 2],
}

impl Look {
    fn empty(n: usize, caps: [usize; 2]) -> Self {
        Self {
            kept: vec![false; n],
            locked: vec![false; n],
            kept_mod: Vec::new(),
            count: [0; 2],
            junk: [0; 2],
            kept_side: [0; 2],
            kept_loose: 0,
            creation: false,
            dese: Dese::Free,
            caps,
        }
    }

    fn done(&self) -> bool {
        self.kept.iter().all(|&k| k)
    }
}

/// De onde vem cada alvo que falta, a partir de uma situação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Split {
    /// O alvo da vaga de criação e se ele vem da Perfect Essence ou do Alloy (e não da essência comum).
    creation: Option<(usize, bool)>,
    /// Os lados com laço.
    loops: [bool; 2],
    /// Quantos alvos ficam sem fonte segura (antes de contar o item mágico).
    uncovered: i32,
}

/// O que fazer agora.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Move {
    /// Transmutation: os alvos aceitos (vazio = qualquer modificador serve).
    Transmute(Vec<usize>),
    /// Annulment no item mágico que não tem o que se quer: nada a perder.
    BackToNormal,
    Essence(usize),
    Regal,
    /// Omen of Light + Annulment: sai o profanado que não serviu.
    Light,
    Perfect(usize),
    Fill(Side),
    /// A profanação do alvo; `true` quando ela se repete sem risco (com o Omen of Light).
    Desecrate(usize, bool),
    Clear(Side),
    LoopTry(Side),
    Spare(Side),
    /// A troca com Chaos; `true` quando é o laço do lado limpo.
    Swap(Side, bool),
    Last(Side),
    Stop,
}

/// A estratégia da receita por vaga.
#[derive(Debug, Clone)]
pub struct SlotPolicy<'p> {
    plan: &'p Plan,
    kit: Kit,
    /// O peso das linhas de cada alvo na pool: quanto menor, mais difícil pelas moedas.
    weight: Vec<f64>,
    /// A linha que representa cada alvo no roteiro (a de maior nível que serve).
    sample: Vec<Option<CraftRow>>,
    /// Os alvos que o item mágico aceita (vazio = não há o que buscar nele).
    fish: Vec<usize>,
}

impl<'p> SlotPolicy<'p> {
    pub fn new(plan: &'p Plan) -> Self {
        Self::with(plan, &|name| plan.allows(name))
    }

    fn with(plan: &'p Plan, allows: &dyn Fn(&str) -> bool) -> Self {
        let ilvl = plan.start.ilvl;
        let serves = |i: usize, row: &CraftRow| plan.targets[i].accepts(row, &plan.tiers);
        let weight = (0..plan.targets.len())
            .map(|i| plan.data.mods.iter().filter(|row| row.lvl <= ilvl && serves(i, row)).map(|row| row.w).sum())
            .collect();
        let sample = (0..plan.targets.len())
            .map(|i| {
                let rows = plan.data.mods.iter().filter(|row| row.w > 0.0).chain(&plan.data.essences);
                let rows = rows.chain(&plan.data.alloys).chain(&plan.data.emotions);
                rows.chain(&plan.data.desecrated).filter(|row| row.lvl <= ilvl && serves(i, row)).max_by_key(|row| row.lvl).cloned()
            })
            .collect();
        let mut policy = Self { plan, kit: Kit::of(plan, allows), weight, sample, fish: Vec::new() };
        policy.fish = policy.fishing();
        policy
    }

    fn n(&self) -> usize {
        self.plan.targets.len()
    }

    fn side(&self, i: usize) -> Side {
        self.plan.targets[i].side()
    }

    fn serves(&self, i: usize, row: &CraftRow) -> bool {
        let alvo = &self.plan.targets[i];
        alvo.fam() == row.fam && alvo.side() == row.gen && alvo.accepts(row, &self.plan.tiers)
    }

    fn look(&self, item: &CraftItem) -> Look {
        let n = self.n();
        let mut look = Look::empty(n, craft::item_caps(item, Rarity::Rare));
        look.kept_mod = vec![false; item.mods.len()];
        for (k, m) in item.mods.iter().enumerate() {
            let s = ix(m.row.gen);
            look.count[s] += 1;
            if m.src == ModSource::Essence {
                look.creation = true;
            }
            let alvo = if m.unrevealed { None } else { (0..n).find(|&i| self.serves(i, &m.row)) };
            match alvo {
                Some(i) => {
                    look.kept[i] = true;
                    look.kept_mod[k] = true;
                    look.kept_side[s] += 1;
                    if !m.fractured {
                        look.kept_loose += 1;
                    }
                }
                None => {
                    look.junk[s] += 1;
                    for i in 0..n {
                        if self.plan.targets[i].fam() == m.row.fam {
                            look.locked[i] = true;
                        }
                    }
                }
            }
            if m.src == ModSource::Desecrated {
                look.dese = if alvo.is_none() && !m.fractured && !m.unrevealed { Dese::Junk } else { Dese::Taken };
            }
        }
        // O alvo que já está no item não está travado (a própria linha dele ocupa a família).
        for i in 0..n {
            if look.kept[i] {
                look.locked[i] = false;
            }
        }
        look
    }

    /// De onde vem cada alvo que falta: a vaga de criação que deixa menos alvos sem fonte segura (no empate, o alvo
    /// mais difícil pelas moedas), os lados que terão laço e quantos alvos sobram sem fonte, já contando a profanação.
    fn split(&self, look: &Look, rarity: Rarity) -> Split {
        let fontes = &self.plan.sources;
        let faltam: Vec<usize> = (0..self.n()).filter(|&i| !look.kept[i]).collect();
        let mut opcoes: Vec<Option<(usize, bool)>> = Vec::new();
        if !look.creation {
            for &i in faltam.iter().filter(|&&i| !look.locked[i]) {
                let s = ix(self.side(i));
                // A essência comum faz o mágico virar raro, e o modificador dela precisa caber no lado: na base comum
                // sempre cabe; na de 1 prefixo ou 1 sufixo, não quando o lado já tem um.
                if rarity != Rarity::Rare && self.kit.essence[i].is_some() && self.free(look)[s] > 0 {
                    opcoes.push(Some((i, false)));
                } else if self.kit.perfect[i].is_some()
                    && (rarity != Rarity::Rare || look.kept_loose == 0 || look.kept_side[s] == 0 || self.crys_from_other(look, self.side(i)))
                {
                    opcoes.push(Some((i, true)));
                }
            }
        }
        // O alvo que só vem da vaga de criação fica com ela.
        let so_criacao = |i: usize| !fontes[i].currency && !fontes[i].desecrated;
        if opcoes.iter().flatten().any(|&(i, _)| so_criacao(i)) {
            opcoes.retain(|o| o.is_some_and(|(i, _)| so_criacao(i)));
        } else {
            opcoes.push(None);
        }
        let tem_osso = self.kit.light && !self.kit.bones.is_empty() && look.dese == Dese::Free;
        let mut melhor: Option<(i32, f64, Split)> = None;
        for opcao in opcoes {
            let criado = opcao.map(|(i, _)| i);
            let mut loops = [false; 2];
            // Os que a profanação ou um laço ainda podem trazer, e os que só viriam da vaga de criação.
            let (mut falta, mut sem_fonte) = (0, 0);
            for lado in SIDES {
                let s = ix(lado);
                let do_lado = |i: usize| self.side(i) == lado && Some(i) != criado;
                let precisa = faltam.iter().filter(|&&i| do_lado(i) && !so_criacao(i)).count() as i32;
                sem_fonte += faltam.iter().filter(|&&i| do_lado(i) && so_criacao(i)).count() as i32;
                let de_moeda = faltam.iter().any(|&i| do_lado(i) && fontes[i].currency);
                let guardados = look.kept_side[s] + usize::from(criado.is_some_and(|i| self.side(i) == lado));
                loops[s] = precisa > 0 && de_moeda && guardados == 0 && self.kit.annul_side[s];
                falta += (precisa - i32::from(loops[s])).max(0);
            }
            if tem_osso && falta > 0 {
                falta -= 1;
            }
            let falta = falta + sem_fonte;
            let dificuldade = criado.map_or(f64::INFINITY, |i| self.weight[i]);
            if melhor.as_ref().is_none_or(|(f, d, _)| falta < *f || (falta == *f && dificuldade < *d)) {
                melhor = Some((falta, dificuldade, Split { creation: opcao, loops, uncovered: falta }));
            }
        }
        melhor.map_or(Split { creation: None, loops: [false; 2], uncovered: faltam.len() as i32 }, |(_, _, split)| split)
    }

    /// O que o item mágico aceita: os alvos de moeda cuja chegada **diminui** o que fica sem fonte segura. Vazio quando
    /// tudo já tem fonte. Com a vaga de criação numa Perfect Essence ou num Alloy, que tiram um modificador, só entra o
    /// alvo que deixa sem alvo um lado com o Crystallisation marcado: a troca tira dali, sem arriscar o que veio. Sem o
    /// presságio, nenhum.
    fn fishing(&self) -> Vec<usize> {
        let vazio = Look::empty(self.n(), craft::side_caps(&self.plan.start.base, Rarity::Rare));
        let base = self.split(&vazio, Rarity::Normal);
        let troca = base.creation.filter(|&(_, troca)| troca).map(|(i, _)| i);
        if base.uncovered <= 0 || (troca.is_some() && !self.kit.crys.contains(&true)) {
            return Vec::new();
        }
        let lado_livre = |f: usize| SIDES.iter().any(|&de| self.kit.crys[ix(de)] && de != self.side(f));
        (0..self.n())
            .filter(|&f| self.plan.sources[f].currency)
            .filter(|&f| troca.is_none_or(|i| f != i && lado_livre(f)))
            .filter(|&f| {
                let mut com = vazio.clone();
                let s = ix(self.side(f));
                com.kept[f] = true;
                com.kept_side[s] += 1;
                com.count[s] += 1;
                com.kept_loose += 1;
                self.split(&com, Rarity::Magic).uncovered < base.uncovered
            })
            .collect()
    }

    /// A chance de `mat` pôr um dos alvos `wanted`, pela conta fechada das Chances.
    fn hit(&self, item: &CraftItem, mat: &Material, omens: &[&'static Omen], wanted: &[usize]) -> f64 {
        odds::chance_of(item, &self.plan.data, mat, omens, &|row| wanted.iter().any(|&i| self.serves(i, row))).unwrap_or(0.0)
    }

    /// A versão da moeda: a normal com os alvos em "qualquer tier"; senão, a marcada de maior chance.
    fn version(&self, id: &str, item: &CraftItem, omens: &[&'static Omen], wanted: &[usize]) -> &'static Material {
        let normal = craft::currency(id).expect("moeda da lista fixa");
        if wanted.iter().all(|&i| self.plan.targets[i].min_tier.is_none()) {
            return normal;
        }
        let mut melhor = (normal, self.hit(item, normal, omens, wanted));
        for sufixo in ["greater", "perfect"] {
            let versao = craft::currency(&format!("{id}:{sufixo}")).filter(|mat| mat.min_lvl <= item.ilvl && self.plan.allows(&mat.name));
            if let Some(mat) = versao {
                let chance = self.hit(item, mat, omens, wanted);
                if chance > melhor.1 * (1.0 + VERSION_MARGIN) {
                    melhor = (mat, chance);
                }
            }
        }
        melhor.0
    }

    fn missing(&self, look: &Look, side: Side) -> Vec<usize> {
        (0..self.n()).filter(|&i| !look.kept[i] && self.side(i) == side).collect()
    }

    /// Os alvos de moeda que faltam no lado e não estão travados: os que um Exalted pode trazer.
    fn alive(&self, look: &Look, side: Side) -> Vec<usize> {
        self.missing(look, side).into_iter().filter(|&i| self.plan.sources[i].currency && !look.locked[i]).collect()
    }

    /// As vagas de cada lado no item raro ([`Look::caps`]).
    fn free(&self, look: &Look) -> [usize; 2] {
        [look.caps[0].saturating_sub(look.count[0]), look.caps[1].saturating_sub(look.count[1])]
    }

    /// O Exalted do lado cai mesmo naquele lado: o outro está cheio, o presságio de lado está marcado ou o outro lado
    /// não precisa de mais nada (um modificador a mais lá não tira a vaga de ninguém).
    fn can_aim(&self, look: &Look, side: Side) -> bool {
        let outro = side.other();
        self.free(look)[ix(outro)] == 0 || self.kit.exalt_side[ix(side)] || self.missing(look, outro).is_empty()
    }

    /// O lado tem laço: nenhum alvo nele, algum alvo de moeda para buscar e um jeito de desfazer o erro sem risco (o
    /// Annulment de lado marcado, ou o item sem alvo nenhum que possa sair).
    fn loop_side(&self, look: &Look, side: Side) -> bool {
        let s = ix(side);
        look.kept_side[s] == 0
            && (self.kit.annul_side[s] || look.kept_loose == 0)
            && self.missing(look, side).iter().any(|&i| self.plan.sources[i].currency)
    }

    /// Os presságios do Exalted do lado: o de lado, quando o outro lado tem vaga e ele está marcado.
    fn exalt_omens(&self, look: &Look, side: Side) -> Vec<&'static Omen> {
        let id = if side == Side::Prefix { "om-sin-exal" } else { "om-dex-exal" };
        if self.free(look)[ix(side.other())] > 0 && self.kit.exalt_side[ix(side)] { craft::omen(id).into_iter().collect() } else { Vec::new() }
    }

    /// Os presságios do Annulment que tira um modificador do lado sem arriscar alvo. `None` quando não há como.
    fn safe_annul(&self, item: &CraftItem, look: &Look, side: Side) -> Option<Vec<&'static Omen>> {
        let so_lixo = |lista: &[usize]| !lista.is_empty() && lista.iter().all(|&k| !look.kept_mod[k]);
        let do_lado = |lista: &[usize]| lista.iter().all(|&k| item.mods[k].row.gen == side);
        let todos = craft::removable(item, None, false, false);
        if so_lixo(&todos) && do_lado(&todos) {
            return Some(Vec::new());
        }
        if self.kit.annul_side[ix(side)] && so_lixo(&craft::removable(item, Some(side), false, false)) {
            let id = if side == Side::Prefix { "om-sin-ann" } else { "om-dex-ann" };
            return Some(craft::omen(id).into_iter().collect());
        }
        // Só lixo no item todo: pode sair o do outro lado, o que não tira nada de ninguém.
        (so_lixo(&todos) && look.junk[ix(side)] > 0).then(Vec::new)
    }

    /// O Crystallisation do outro lado serve à troca de um alvo do lado `side`: está marcado, o outro lado não tem alvo
    /// (só lixo pode sair dali) e o lado do alvo tem vaga para o modificador garantido.
    fn crys_from_other(&self, look: &Look, side: Side) -> bool {
        let outro = side.other();
        self.kit.crys[ix(outro)] && look.kept_side[ix(outro)] == 0 && self.free(look)[ix(side)] > 0
    }

    /// Os presságios com que a Perfect Essence ou o Alloy do alvo troca só lixo: nenhum, quando tudo o que pode sair não
    /// serve; senão, o Crystallisation marcado de um lado em que só lixo pode sair, com vaga para o modificador
    /// garantido. `None` quando não há como sem arriscar alvo.
    fn safe_perfect(&self, item: &CraftItem, look: &Look, target: usize) -> Option<Vec<&'static Omen>> {
        let mat = self.kit.perfect[target].as_ref()?;
        let so_lixo = |omens: &[&'static Omen]| {
            let saem = craft::removal_candidates(item, mat, omens);
            !saem.is_empty() && saem.iter().all(|&k| !look.kept_mod[k])
        };
        if so_lixo(&[]) {
            return Some(Vec::new());
        }
        let lado = self.side(target);
        // O lado do alvo primeiro: a troca abre ali mesmo a vaga dele.
        [lado, lado.other()].into_iter().find_map(|de| {
            let omen = craft::omen(crys_id(de)).filter(|_| self.kit.crys[ix(de)])?;
            ((de == lado || self.free(look)[ix(lado)] > 0) && so_lixo(&[omen])).then(|| vec![omen])
        })
    }

    /// O lado a encher de lixo para a troca garantida tirar dali: com o Crystallisation marcado, um lado sem alvo e sem
    /// lixo (um só basta: o presságio tira dele); sem o presságio, o lado do alvo, até encher.
    fn fill_side(&self, look: &Look, target: usize) -> Option<Side> {
        let free = self.free(look);
        let lado = self.side(target);
        let pode = |de: Side| look.kept_side[ix(de)] == 0 && free[ix(de)] > 0 && self.can_aim(look, de);
        let com_pressagio = |de: &Side| {
            let de = *de;
            self.kit.crys[ix(de)] && look.junk[ix(de)] == 0 && pode(de) && (de == lado || free[ix(lado)] > 0)
        };
        [lado, lado.other()].into_iter().find(com_pressagio).or_else(|| pode(lado).then_some(lado))
    }

    /// Os presságios do Chaos que troca um lixo do lado sem arriscar alvo: sozinho, com o Erasure do lado, com o
    /// Whittling ou com os dois. Só quando o modificador novo não pode tirar a vaga de um alvo do outro lado.
    fn safe_swap(&self, item: &CraftItem, look: &Look, side: Side) -> Option<Vec<&'static Omen>> {
        let outro = side.other();
        if self.free(look)[ix(outro)] > 0 && !self.missing(look, outro).is_empty() {
            return None;
        }
        let erasure = if side == Side::Prefix { "om-sin-eras" } else { "om-dex-eras" };
        let (com_lado, com_menor) = (self.kit.erasure[ix(side)], self.kit.whittling);
        let (so_lado, lado_e_menor, so_menor) = ([erasure], [erasure, "om-whit"], ["om-whit"]);
        let combos: [(&[&str], bool, Option<Side>, bool); 4] = [
            (&[], true, None, false),
            (&so_lado, com_lado, Some(side), false),
            (&lado_e_menor, com_lado && com_menor, Some(side), true),
            (&so_menor, com_menor, None, true),
        ];
        for (ids, marcado, lado, menor) in combos {
            if !marcado {
                continue;
            }
            let saem = craft::removable(item, lado, menor, false);
            if !saem.is_empty() && saem.iter().all(|&k| !look.kept_mod[k] && item.mods[k].row.gen == side) {
                return Some(ids.iter().filter_map(|id| craft::omen(id)).collect());
            }
        }
        None
    }

    /// A chance de o Exalted do lado travar a família de um alvo que falta.
    fn lock(&self, item: &CraftItem, look: &Look, side: Side) -> f64 {
        let alvos = self.alive(look, side);
        let omens = self.exalt_omens(look, side);
        let mat = self.version("exalt", item, &omens, &alvos);
        let faltam: Vec<usize> = (0..self.n()).filter(|&i| !look.kept[i]).collect();
        let familias: Vec<&str> = faltam.iter().map(|&i| self.plan.targets[i].fam()).collect();
        let serve = |row: &CraftRow| faltam.iter().any(|&i| self.serves(i, row));
        odds::lock_chance(item, &self.plan.data, mat, &omens, &familias, &serve).unwrap_or(1.0)
    }

    /// O osso da profanação de um alvo, entre os marcados: o de piso (Ancient) quando todas as linhas que servem estão
    /// acima dele; senão, o de teto de nível (Gnawed) antes do Preserved.
    fn bone(&self, target: usize) -> Option<&Material> {
        let dados = &self.plan.data;
        let piso = dados
            .mods
            .iter()
            .chain(&dados.desecrated)
            .filter(|row| row.lvl <= self.plan.start.ilvl && self.serves(target, row))
            .map(|row| row.lvl)
            .min()?;
        self.kit
            .bones
            .iter()
            .find(|mat| mat.min_lvl > 0 && mat.min_lvl <= piso)
            .or_else(|| self.kit.bones.iter().filter(|mat| mat.min_lvl == 0).min_by_key(|mat| mat.max_ilvl.is_none()))
    }

    /// O alvo da profanação: o que só ela dá; senão, o mais difícil pelas moedas entre os dos lados sem laço.
    fn bone_target(&self, look: &Look) -> Option<usize> {
        if look.dese != Dese::Free {
            return None;
        }
        let servem: Vec<usize> = (0..self.n()).filter(|&i| !look.kept[i] && !look.locked[i] && self.bone(i).is_some()).collect();
        let sem_laco: Vec<usize> = servem.iter().copied().filter(|&i| !self.loop_side(look, self.side(i))).collect();
        let lista = if sem_laco.is_empty() { &servem } else { &sem_laco };
        let chave = |i: usize| if self.plan.sources[i].desecrated { -1.0 } else { self.weight[i] };
        lista.iter().copied().min_by(|&a, &b| chave(a).total_cmp(&chave(b)).then(a.cmp(&b)))
    }

    /// Os presságios do osso: o Necromancy do lado (com vaga no outro lado), o do lorde do alvo e o Abyssal Echoes.
    fn bone_omens(&self, look: &Look, target: usize) -> Vec<&'static Omen> {
        let lado = self.side(target);
        let mut omens = Vec::new();
        if self.free(look)[ix(lado.other())] > 0 && self.kit.necro[ix(lado)] {
            omens.extend(craft::omen(if lado == Side::Prefix { "om-sin-necro" } else { "om-dex-necro" }));
        }
        if let Some(lorde) = self.plan.lord_of(target) {
            omens.extend(lord_omen(lorde).filter(|o| self.plan.allows(o.name)));
        }
        if self.kit.echoes {
            omens.extend(craft::omen(ECHOES));
        }
        omens
    }

    /// O passo da profanação de um alvo: o osso, quando o lado tem vaga; senão, abrir a vaga sem arriscar alvo.
    fn bone_move(&self, item: &CraftItem, look: &Look, target: usize, safe: bool) -> Option<Move> {
        let lado = self.side(target);
        if self.free(look)[ix(lado)] > 0 {
            return Some(Move::Desecrate(target, safe));
        }
        self.safe_annul(item, look, lado).map(|_| Move::Clear(lado))
    }

    /// O que fazer agora com o item.
    fn decide(&self, item: &CraftItem, look: &Look) -> Move {
        match item.rarity {
            Rarity::Normal => Move::Transmute(self.fish.clone()),
            Rarity::Magic => self.decide_magic(item, look),
            Rarity::Rare => self.decide_rare(item, look),
        }
    }

    fn decide_magic(&self, item: &CraftItem, look: &Look) -> Move {
        let guardados: Vec<usize> = (0..self.n()).filter(|&i| look.kept[i]).collect();
        let sai_algo = !craft::removable(item, None, false, false).is_empty();
        if guardados.is_empty() {
            // Nada a perder: o item volta a normal para buscar um alvo, ou para tirar o lixo que travaria um.
            if sai_algo && (!self.fish.is_empty() || look.locked.iter().any(|&travado| travado)) {
                return Move::BackToNormal;
            }
        } else if let ([unico], 1) = (guardados.as_slice(), item.mods.len()) {
            // O alvo que veio não é dos aceitos: deixá-lo tiraria a fonte segura de outro.
            if sai_algo && !self.fish.is_empty() && !self.fish.contains(unico) {
                return Move::BackToNormal;
            }
        }
        match self.split(look, Rarity::Magic).creation {
            Some((i, false)) => Move::Essence(i),
            _ => Move::Regal,
        }
    }

    fn decide_rare(&self, item: &CraftItem, look: &Look) -> Move {
        let free = self.free(look);
        // O profanado que não serviu sai com o Omen of Light: só ele pode sair.
        if look.dese == Dese::Junk && self.kit.light {
            return Move::Light;
        }
        // A Perfect Essence ou o Alloy: quando tudo o que pode sair é lixo (com o Crystallisation, o que pode sair do
        // lado dele); senão, põe lixo no lado de onde a troca vai tirar.
        if let Some((i, true)) = self.split(look, Rarity::Rare).creation {
            if self.kit.perfect[i].is_some() {
                if self.safe_perfect(item, look, i).is_some() {
                    return Move::Perfect(i);
                }
                if let Some(lado) = self.fill_side(look, i) {
                    return Move::Fill(lado);
                }
            }
        }
        let osso = self.bone_target(look);
        let repete = self.kit.light;
        // A profanação primeiro, quando é de um lado sem laço: enche aquele lado, e o laço do outro fica mais barato.
        if let Some(alvo) = osso.filter(|&i| repete && !self.loop_side(look, self.side(i))) {
            if let Some(passo) = self.bone_move(item, look, alvo, true) {
                return passo;
            }
        }
        // O laço do lado limpo: Exalted do lado; errou, desfaz sem arriscar alvo.
        for lado in SIDES {
            if !self.loop_side(look, lado) {
                continue;
            }
            let s = ix(lado);
            let alvos = self.alive(look, lado);
            let precisa = self.missing(look, lado);
            let travado = precisa.iter().any(|&i| look.locked[i]);
            // Com o outro lado cheio, o Chaos troca o lixo num passo só.
            if look.junk[s] > 0 && free[ix(lado.other())] == 0 && !alvos.is_empty() && self.safe_swap(item, look, lado).is_some() {
                return Move::Swap(lado, true);
            }
            if travado || free[s] == 0 || (look.junk[s] > 0 && precisa.len() > 1) {
                if self.safe_annul(item, look, lado).is_some() {
                    return Move::Clear(lado);
                }
                continue;
            }
            if !alvos.is_empty() && self.can_aim(look, lado) {
                return Move::LoopTry(lado);
            }
        }
        // Tentativa em vaga sobrando, só quando errar não trava a família de um alvo.
        for lado in SIDES {
            let sobra = free[ix(lado)] > self.missing(look, lado).len();
            if sobra && !self.alive(look, lado).is_empty() && self.can_aim(look, lado) && self.lock(item, look, lado) <= 0.0 {
                return Move::Spare(lado);
            }
        }
        // A profanação do lado com laço, depois dele.
        if let Some(alvo) = osso.filter(|_| repete) {
            if let Some(passo) = self.bone_move(item, look, alvo, true) {
                return passo;
            }
        }
        // A troca com Chaos em que só lixo pode sair.
        for lado in SIDES {
            if free[ix(lado)] == 0 && !self.alive(look, lado).is_empty() && self.safe_swap(item, look, lado).is_some() {
                return Move::Swap(lado, false);
            }
        }
        // A tentativa sem volta: não tira alvo, mas se errar o lado fecha.
        for lado in SIDES {
            if free[ix(lado)] > 0 && !self.alive(look, lado).is_empty() && self.can_aim(look, lado) {
                return Move::Last(lado);
            }
        }
        // A profanação sem o Omen of Light também é uma tentativa só.
        if let Some(alvo) = osso.filter(|&i| !repete && free[ix(self.side(i))] > 0) {
            return Move::Desecrate(alvo, false);
        }
        Move::Stop
    }

    /// O material e os presságios de um passo, para o item de agora.
    fn realize(&self, item: &CraftItem, look: &Look, passo: &Move) -> Next<'_> {
        let moeda = |id: &str| craft::currency(id).expect("moeda da lista fixa");
        let todos: Vec<usize> = (0..self.n()).filter(|&i| !look.kept[i] && self.plan.sources[i].currency).collect();
        match passo {
            Move::Transmute(aceitos) => {
                let alvos = if aceitos.is_empty() { &todos } else { aceitos };
                Next::Use(self.version("transmute", item, &[], alvos), Vec::new())
            }
            Move::BackToNormal => Next::Use(moeda("annul"), Vec::new()),
            Move::Essence(i) => self.kit.essence[*i].as_ref().map_or(Next::Stuck, |mat| Next::Use(mat, Vec::new())),
            Move::Regal => Next::Use(self.version("regal", item, &[], &todos), Vec::new()),
            Move::Light => Next::Use(moeda("annul"), craft::omen("om-light").into_iter().collect()),
            Move::Perfect(i) => match (&self.kit.perfect[*i], self.safe_perfect(item, look, *i)) {
                (Some(mat), Some(omens)) => Next::Use(mat, omens),
                _ => Next::Stuck,
            },
            Move::Fill(lado) | Move::LoopTry(lado) | Move::Spare(lado) | Move::Last(lado) => {
                let omens = self.exalt_omens(look, *lado);
                let mat = self.version("exalt", item, &omens, &self.alive(look, *lado));
                Next::Use(mat, omens)
            }
            Move::Desecrate(alvo, _) => match self.bone(*alvo) {
                Some(osso) => Next::Use(osso, self.bone_omens(look, *alvo)),
                None => Next::Stuck,
            },
            Move::Clear(lado) => match self.safe_annul(item, look, *lado) {
                Some(omens) => Next::Use(moeda("annul"), omens),
                None => Next::Stuck,
            },
            Move::Swap(lado, _) => match self.safe_swap(item, look, *lado) {
                Some(omens) => Next::Use(self.version("chaos", item, &omens, &self.alive(look, *lado)), omens),
                None => Next::Stuck,
            },
            Move::Stop => Next::Stuck,
        }
    }

    // ─────────────────────────────── o roteiro ───────────────────────────────

    /// O roteiro a partir de `start`: de onde vem cada alvo, os passos do ramo mais provável, o que ficou sem fonte
    /// segura e os materiais desmarcados que dariam fonte a mais um alvo (`candidates` são os nomes a testar: os que o
    /// jogador desmarcou).
    pub fn outline(&self, start: &CraftItem, candidates: &[String]) -> Outline {
        let mut outline = self.walk(start);
        if !outline.uncovered.is_empty() {
            for nome in candidates {
                // O presságio que só existe no Standard nunca é sugestão.
                if nome.eq_ignore_ascii_case("Omen of Homogenising Exaltation") {
                    continue;
                }
                let com = Self::with(self.plan, &|n| self.plan.allows(n) || n.eq_ignore_ascii_case(nome));
                if com.walk(start).uncovered.len() < outline.uncovered.len() {
                    outline.unlocks.push(nome.clone());
                }
            }
        }
        outline
    }

    /// O ramo mais provável, num item de mentira: cada alvo que chega entra com a linha que o representa, e o que não
    /// serve entra sem nome.
    fn walk(&self, start: &CraftItem) -> Outline {
        let n = self.n();
        let mut item = start.clone();
        let inicio = self.look(&item);
        let mut sources: Vec<Source> = inicio.kept.iter().map(|&tem| if tem { Source::Have } else { Source::None }).collect();
        let mut steps: Vec<OutlineStep> = Vec::new();
        if item.corrupted || item.mods.iter().any(|m| m.unrevealed || m.forgemark.is_some()) {
            let uncovered = (0..n).filter(|&i| !inicio.kept[i]).collect();
            return Outline { sources, steps, uncovered, unlocks: Vec::new() };
        }
        for _ in 0..OUTLINE_MAX {
            let look = self.look(&item);
            if look.done() {
                break;
            }
            let passo = self.decide(&item, &look);
            let Next::Use(mat, omens) = self.realize(&item, &look, &passo) else { break };
            let step = Step::Use { mat: mat.clone(), omens: omens.iter().map(|o| o.id).collect() };
            let free = self.free(&look);
            let sem_volta = matches!(passo, Move::Last(_));
            let novo = |kind: StepKind, targets: Vec<usize>, chance: f64| OutlineStep {
                kind,
                step: step.clone(),
                targets,
                chance,
                undo: None,
                lock: 0.0,
                tries: None,
            };
            let annul = |omens: Vec<&'static Omen>| Step::Use {
                mat: craft::currency("annul").expect("moeda da lista fixa").clone(),
                omens: omens.iter().map(|o| o.id).collect(),
            };
            match passo {
                Move::Transmute(aceitos) => {
                    let todos: Vec<usize> = (0..n).filter(|&i| !look.kept[i] && self.plan.sources[i].currency).collect();
                    item.rarity = Rarity::Magic;
                    if aceitos.is_empty() {
                        steps.push(novo(StepKind::AnyMod, todos.clone(), self.hit(&item_as(&item, Rarity::Normal), mat, &omens, &todos)));
                        let lado = self.heavier_side(&item);
                        push_junk(&mut item, lado, ModSource::Explicit);
                    } else {
                        let base = item_as(&item, Rarity::Normal);
                        let mut passo = novo(StepKind::Fish, aceitos.clone(), self.hit(&base, mat, &omens, &aceitos));
                        passo.undo = Some(annul(Vec::new()));
                        steps.push(passo);
                        if let Some(veio) = self.likeliest(&base, mat, &omens, &aceitos) {
                            self.push_target(&mut item, veio, ModSource::Explicit);
                            sources[veio] = Source::Magic;
                        }
                    }
                }
                Move::BackToNormal => {
                    steps.push(novo(StepKind::Clear, Vec::new(), 1.0));
                    item.mods.pop();
                    if item.mods.is_empty() {
                        item.rarity = Rarity::Normal;
                    }
                }
                Move::Essence(i) => {
                    steps.push(novo(StepKind::Essence, vec![i], 1.0));
                    item.rarity = Rarity::Rare;
                    self.push_target(&mut item, i, ModSource::Essence);
                    sources[i] = Source::Essence;
                }
                Move::Regal => {
                    let todos: Vec<usize> = (0..n).filter(|&i| !look.kept[i] && self.plan.sources[i].currency).collect();
                    steps.push(novo(StepKind::Regal, todos.clone(), self.hit(&item, mat, &omens, &todos)));
                    item.rarity = Rarity::Rare;
                    let lado = self.heavier_side(&item);
                    push_junk(&mut item, lado, ModSource::Explicit);
                }
                Move::Light => {
                    steps.push(novo(StepKind::Clear, Vec::new(), 1.0));
                    item.mods.retain(|m| m.src != ModSource::Desecrated);
                }
                Move::Perfect(i) => {
                    steps.push(novo(StepKind::Perfect, vec![i], 1.0));
                    if let Some(&sai) = craft::removal_candidates(&item, mat, &omens).first() {
                        item.mods.remove(sai);
                    }
                    self.push_target(&mut item, i, ModSource::Essence);
                    sources[i] = Source::Perfect;
                }
                Move::Fill(lado) => {
                    match steps.last_mut().filter(|ultimo| ultimo.kind == StepKind::Fill && ultimo.step == step) {
                        Some(ultimo) => ultimo.tries = Some(ultimo.tries.unwrap_or(1) + 1),
                        None => {
                            let mut passo = novo(StepKind::Fill, Vec::new(), 1.0);
                            passo.tries = Some(1);
                            steps.push(passo);
                        }
                    }
                    push_junk(&mut item, lado, ModSource::Explicit);
                }
                Move::Desecrate(alvo, repete) => {
                    let lado = self.side(alvo);
                    let aceitos: Vec<usize> = self.missing(&look, lado).into_iter().filter(|&i| !look.locked[i]).collect();
                    let piso = self.bone(alvo).map_or(0, |osso| osso.min_lvl);
                    let lorde = self.plan.lord_of(alvo).filter(|lorde| lord_omen(lorde).is_some_and(|dele| omens.iter().any(|o| o.id == dele.id)));
                    let pool = craft::reveal_pool(&item, &self.plan.data, lado, piso, lorde, false);
                    let de_novo = omens.iter().any(|o| o.id == ECHOES);
                    let chance = craft::reveal_chance(&pool, &|row| aceitos.iter().any(|&i| self.serves(i, row)), de_novo);
                    let mut passo = novo(StepKind::Desecrate, aceitos, chance);
                    if repete {
                        passo.undo = Some(annul(craft::omen("om-light").into_iter().collect()));
                        steps.push(passo);
                        self.push_target(&mut item, alvo, ModSource::Desecrated);
                        sources[alvo] = Source::Desecration;
                    } else {
                        passo.tries = Some(1);
                        steps.push(passo);
                        if chance >= LIKELY {
                            self.push_target(&mut item, alvo, ModSource::Desecrated);
                            sources[alvo] = Source::Luck;
                        } else {
                            // O profanado que não serviu fica: sem o Omen of Light, ele não sai sem risco.
                            push_junk(&mut item, lado, ModSource::Desecrated);
                            if let Some(ultimo) = item.mods.last_mut() {
                                ultimo.fractured = true;
                            }
                        }
                    }
                }
                Move::Clear(lado) => {
                    steps.push(novo(StepKind::Clear, Vec::new(), 1.0));
                    let sai = item.mods.iter().position(|m| m.row.gen == lado && !self.is_kept(m));
                    if let Some(sai) = sai.or_else(|| item.mods.iter().position(|m| !self.is_kept(m))) {
                        item.mods.remove(sai);
                    }
                }
                Move::LoopTry(lado) => {
                    let alvos = self.alive(&look, lado);
                    let mut passo = novo(StepKind::Loop, alvos.clone(), self.hit(&item, mat, &omens, &alvos));
                    // O que desfaz o erro: o Annulment que tira o lixo deste lado, num item com um lixo a mais.
                    let mut errado = item.clone();
                    push_junk(&mut errado, lado, ModSource::Explicit);
                    passo.undo = self.safe_annul(&errado, &self.look(&errado), lado).map(annul);
                    steps.push(passo);
                    if let Some(veio) = self.likeliest(&item, mat, &omens, &alvos) {
                        self.push_target(&mut item, veio, ModSource::Explicit);
                        sources[veio] = Source::Loop;
                    }
                }
                Move::Swap(lado, do_laco) => {
                    let alvos = self.alive(&look, lado);
                    steps.push(novo(StepKind::Swap, alvos.clone(), self.hit(&item, mat, &omens, &alvos)));
                    if let Some(veio) = self.likeliest(&item, mat, &omens, &alvos) {
                        if let Some(sai) = item.mods.iter().position(|m| m.row.gen == lado && !self.is_kept(m)) {
                            item.mods.remove(sai);
                        }
                        self.push_target(&mut item, veio, ModSource::Explicit);
                        sources[veio] = if do_laco { Source::Loop } else { Source::Swap };
                    }
                }
                Move::Spare(lado) | Move::Last(lado) => {
                    let alvos = self.alive(&look, lado);
                    let chance = self.hit(&item, mat, &omens, &alvos);
                    let cabem = if sem_volta { free[ix(lado)] } else { free[ix(lado)].saturating_sub(self.missing(&look, lado).len()) }.max(1);
                    let mut passo = novo(if sem_volta { StepKind::Last } else { StepKind::Spare }, alvos.clone(), chance);
                    passo.tries = Some(cabem as u32);
                    if sem_volta {
                        passo.lock = self.lock(&item, &look, lado);
                    }
                    steps.push(passo);
                    let em_todas = 1.0 - (1.0 - chance).powi(cabem as i32);
                    match self.likeliest(&item, mat, &omens, &alvos).filter(|_| em_todas >= LIKELY) {
                        Some(veio) => {
                            self.push_target(&mut item, veio, ModSource::Explicit);
                            sources[veio] = if sem_volta { Source::Luck } else { Source::Spare };
                        }
                        None => (0..cabem).for_each(|_| push_junk(&mut item, lado, ModSource::Explicit)),
                    }
                }
                Move::Stop => break,
            }
        }
        let fim = self.look(&item);
        let uncovered = (0..n).filter(|&i| !fim.kept[i]).collect();
        Outline { sources, steps, uncovered, unlocks: Vec::new() }
    }

    fn is_kept(&self, m: &CraftMod) -> bool {
        (0..self.n()).any(|i| self.serves(i, &m.row))
    }

    /// O alvo mais provável de sair num uso do material, entre os `wanted`.
    fn likeliest(&self, item: &CraftItem, mat: &Material, omens: &[&'static Omen], wanted: &[usize]) -> Option<usize> {
        wanted
            .iter()
            .map(|&i| (i, self.hit(item, mat, omens, &[i])))
            .filter(|(_, chance)| *chance > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(i, _)| i)
    }

    /// O lado em que um modificador ao acaso cai mais: o de maior peso na pool do item.
    fn heavier_side(&self, item: &CraftItem) -> Side {
        let peso = |lado: Side| -> f64 {
            let opts = craft::PoolOpts { min_lvl: 0, side: Some(lado), rarity: None };
            craft::eligible_rows(item, &self.plan.data, opts).iter().map(|row| row.w).sum()
        };
        if peso(Side::Suffix) > peso(Side::Prefix) { Side::Suffix } else { Side::Prefix }
    }

    /// Põe no item de mentira o modificador que representa um alvo.
    fn push_target(&self, item: &mut CraftItem, target: usize, src: ModSource) {
        if let Some(row) = &self.sample[target] {
            item.mods.push(ghost(row.clone(), src));
        }
    }
}

/// O item com outra raridade, para a conta de um passo que a muda.
fn item_as(item: &CraftItem, rarity: Rarity) -> CraftItem {
    CraftItem { rarity, ..item.clone() }
}

/// Um modificador do item de mentira do roteiro.
fn ghost(row: CraftRow, src: ModSource) -> CraftMod {
    CraftMod { uid: craft::new_uid(), row, vals: Vec::new(), src, fractured: false, unrevealed: false, altered: false, lord: None, min_lvl: 0, forgemark: None }
}

/// Um modificador sem nome que não serve a alvo nenhum, no item de mentira. O nível dele é o mais alto possível: o
/// roteiro não conta com o Whittling, que depende do nível de um modificador que ainda não existe.
fn push_junk(item: &mut CraftItem, side: Side, src: ModSource) {
    let uid = craft::new_uid();
    let row = CraftRow { id: format!("outline-{uid}"), fam: format!("__outline_{uid}"), gen: side, lvl: u32::MAX, ..CraftRow::default() };
    item.mods.push(CraftMod { uid, ..ghost(row, src) });
}

impl Policy for SlotPolicy<'_> {
    fn next(&self, item: &CraftItem) -> Next<'_> {
        if item.corrupted {
            return Next::Stuck;
        }
        let look = self.look(item);
        if look.done() {
            return Next::Done;
        }
        self.realize(item, &look, &self.decide(item, &look))
    }

    fn reveal(&self, item: &CraftItem, options: &[&CraftRow], can_reroll: bool) -> Reveal {
        self.plan.reveal_choice(item, options, can_reroll)
    }
}

#[cfg(test)]
mod testes {
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use super::*;
    use crate::craft::bench::{self, Bench, Rng};
    use crate::craft::plan::{PriceBook, RecipeId, RecipeResult, RecipeSpec, SimOpts, Target, DEFAULT_OFF, TEST_THREADS};
    use crate::craft::MatTier;

    fn tipo(data: &craft::CraftClassData, fam: &str) -> String {
        let row = data.mods.iter().chain(&data.essences).find(|row| row.fam == fam).unwrap_or_else(|| panic!("família {fam}"));
        craft::mod_type(row).into_owned()
    }

    fn plano(slug: &str, base: &str, alvos: &[(&str, Option<u32>)], off: &[&str]) -> Plan {
        let data = craft::class_data_once(slug).clone();
        let item = bench::fresh(&data, base, 82);
        let targets = alvos.iter().map(|(fam, tier)| Target::new(tipo(&data, fam), *tier)).collect();
        Plan::new(data, item, targets, PriceBook::default()).with_off(off.iter().copied())
    }

    /// Os materiais de fábrica com o Omen of Light marcado (ele começa desmarcado, como os outros presságios caros).
    fn com_luz() -> Vec<&'static str> {
        DEFAULT_OFF.iter().copied().filter(|n| *n != "Omen of Light").collect()
    }

    fn rapido() -> SimOpts {
        SimOpts { min_runs: 40, max_runs: 120, rel_error: 0.1, budget: Duration::from_secs(30), threads: TEST_THREADS, ..SimOpts::default() }
    }

    fn mede(plan: &Plan) -> RecipeResult {
        let spec = RecipeSpec { id: RecipeId::Slots, restart: false, essence: None, homo: false };
        plan.simulate(&spec, &rapido(), &AtomicBool::new(false))
    }

    const ANEL: [(&str, Option<u32>); 3] = [("IncreasedLife", None), ("ColdResistance", None), ("LightningResistance", None)];
    const ARCO_DIFICIL: [(&str, Option<u32>); 4] = [
        ("LocalPhysicalDamagePercent", Some(3)),
        ("PhysicalDamage", Some(3)),
        ("LocalIncreasedPhysicalDamagePercentAndAccuracyRating", Some(3)),
        ("IncreasedAttackSpeed", Some(2)),
    ];

    /// O anel com vida e duas resistências, com os materiais de fábrica mais o Omen of Light: a receita fecha sempre,
    /// sem perder alvo, sem parar, e sem o presságio que só existe no Standard. O roteiro dá uma fonte segura a cada
    /// alvo.
    #[test]
    fn o_anel_fecha_sem_apostar() {
        let plan = plano("Rings", "Ruby Ring", &ANEL, &com_luz());
        let r = mede(&plan);
        assert!(r.complete(), "chegou em {}", r.success());
        assert_eq!((r.lost, r.stopped), (0.0, 0.0));
        assert!(r.moves.expect("passos") < 40.0, "{:?} passos", r.moves);
        for passo in &r.steps {
            if let Step::Use { mat, omens } = &passo.step {
                assert!(!omens.contains(&"om-homo"), "usou o Homogenising com {}", mat.name);
                assert_eq!(bench::DEFAULT_ILVL, 82);
            }
        }
        let roteiro = r.outline.expect("o roteiro");
        assert!(roteiro.uncovered.is_empty() && roteiro.unlocks.is_empty(), "{roteiro:?}");
        assert!(roteiro.sources.iter().all(|fonte| fonte.safe()), "{:?}", roteiro.sources);
        assert!(roteiro.sources.contains(&Source::Magic) && roteiro.sources.contains(&Source::Essence), "{:?}", roteiro.sources);
        assert!(roteiro.sources.contains(&Source::Desecration), "{:?}", roteiro.sources);
        // A profanação se repete com o Omen of Light, e o item mágico com o Annulment.
        let osso = roteiro.steps.iter().find(|s| s.kind == StepKind::Desecrate).expect("a profanação");
        assert!(matches!(&osso.undo, Some(Step::Use { omens, .. }) if omens.contains(&"om-light")), "{osso:?}");
        assert!(roteiro.steps.iter().any(|s| s.kind == StepKind::Fish && s.undo.is_some()), "{:?}", roteiro.steps);
    }

    /// O arco difícil, com os materiais de fábrica mais o Omen of Light: não há fonte segura para os quatro alvos. A
    /// receita para (não aposta), diz qual alvo sobrou e aponta o Omen of Dextral Annulment; com ele marcado, fecha
    /// sempre.
    #[test]
    fn o_arco_dificil_para_e_diz_o_que_destrava() {
        let plan = plano("Bows", "Heavy Bow", &ARCO_DIFICIL, &com_luz());
        let r = mede(&plan);
        assert!(!r.complete() && r.stopped > 0.5, "chegou em {}, parou em {}", r.success(), r.stopped);
        assert_eq!(r.lost, 0.0, "parar não é apostar");
        let roteiro = r.outline.expect("o roteiro");
        assert_eq!(roteiro.uncovered.len(), 1, "um dos quatro alvos fica sem fonte segura: {roteiro:?}");
        assert_eq!(roteiro.sources.iter().filter(|fonte| fonte.safe()).count(), 3, "{:?}", roteiro.sources);
        assert!(roteiro.unlocks.iter().any(|n| n == "Omen of Dextral Annulment"), "{:?}", roteiro.unlocks);
        assert!(roteiro.unlocks.iter().all(|n| n != "Omen of Homogenising Exaltation"), "{:?}", roteiro.unlocks);

        let off: Vec<&str> = com_luz().into_iter().filter(|n| *n != "Omen of Dextral Annulment").collect();
        let plan = plano("Bows", "Heavy Bow", &ARCO_DIFICIL, &off);
        let r = mede(&plan);
        assert!(r.complete(), "chegou em {}", r.success());
        assert_eq!((r.lost, r.stopped), (0.0, 0.0));
        let roteiro = r.outline.expect("o roteiro");
        assert!(roteiro.uncovered.is_empty(), "{roteiro:?}");
        assert_eq!(roteiro.sources[3], Source::Loop, "o Attack Speed vem do laço do lado limpo: {:?}", roteiro.sources);
    }

    /// Com tier mínimo, uma tentativa em vaga sobrando poderia trazer o tier fraco do alvo e travar a família para
    /// sempre: a receita não tenta, e o anel "T3 ou melhor" fecha em todos os crafts.
    #[test]
    fn com_tier_minimo_nenhuma_tentativa_trava_o_alvo() {
        let alvos = [("IncreasedLife", Some(3)), ("ColdResistance", Some(3)), ("LightningResistance", Some(3))];
        let r = mede(&plano("Rings", "Ruby Ring", &alvos, &com_luz()));
        assert!(r.complete(), "chegou em {}", r.success());
        assert_eq!((r.lost, r.stopped), (0.0, 0.0));
    }

    /// Cinco alvos passam das fontes seguras: o roteiro diz quantos ficam sem fonte antes de gastar qualquer material.
    #[test]
    fn cinco_alvos_dizem_o_que_sobra() {
        let alvos = [
            ("IncreasedLife", Some(3)),
            ("IncreasedMana", Some(4)),
            ("ColdResistance", Some(3)),
            ("LightningResistance", Some(3)),
            ("FireResistance", Some(3)),
        ];
        let plan = plano("Rings", "Ruby Ring", &alvos, &com_luz());
        let roteiro = SlotPolicy::new(&plan).outline(&plan.start, &[]);
        assert!(!roteiro.uncovered.is_empty(), "{roteiro:?}");
        let seguros = roteiro.sources.iter().filter(|fonte| fonte.safe()).count();
        assert_eq!(seguros, 3, "o item mágico, a essência e a profanação: {:?}", roteiro.sources);
    }

    /// Com os materiais de fábrica o Omen of Light fica de fora (é caro, como os outros presságios que tiram a sorte):
    /// a profanação é uma tentativa só e deixa de ser fonte segura. O anel para sem perder alvo, e o roteiro aponta o
    /// presságio como o que destrava.
    #[test]
    fn sem_o_omen_of_light_a_profanacao_nao_e_fonte_segura() {
        assert!(DEFAULT_OFF.contains(&"Omen of Light"));
        let plan = plano("Rings", "Ruby Ring", &ANEL, &DEFAULT_OFF);
        let roteiro = SlotPolicy::new(&plan).outline(&plan.start, &["Omen of Light".to_owned(), "Omen of Homogenising Exaltation".to_owned()]);
        assert_eq!(roteiro.uncovered.len(), 1, "{roteiro:?}");
        assert!(roteiro.sources.iter().all(|fonte| *fonte != Source::Desecration), "{:?}", roteiro.sources);
        assert_eq!(roteiro.unlocks, vec!["Omen of Light".to_owned()]);
        let r = mede(&plan);
        assert!(!r.complete() && r.stopped > 0.5, "chegou em {}, parou em {}", r.success(), r.stopped);
        assert_eq!(r.lost, 0.0, "parar não é apostar");
        let roteiro = r.outline.expect("o roteiro");
        assert!(roteiro.unlocks.iter().any(|n| n == "Omen of Light"), "{:?}", roteiro.unlocks);
    }

    /// O item colado já raro: a receita continua dele sem tirar o que já serve, e o que já está no item vem marcado.
    #[test]
    fn o_item_colado_continua_sem_perder_o_que_serve() {
        let data = craft::class_data_once("Rings").clone();
        let mut bench = Bench::with(data.clone(), 82);
        bench.pick_base("Ruby Ring");
        let mut rng = Rng::new(5);
        bench.apply(craft::currency("alchemy").expect("alchemy"), &[], &mut || rng.next_f64()).expect("alchemy");
        let tiers = craft::tier_map(&data);
        let do_item = Target::of_row(&bench.item.mods[0].row, &tiers);
        let falta = ["IncreasedLife", "ColdResistance", "LightningResistance", "FireResistance"]
            .into_iter()
            .find(|fam| bench.item.mods.iter().all(|m| m.row.fam != *fam))
            .expect("uma família que o item não tem");
        let alvos = vec![do_item, Target::new(tipo(&data, falta), None)];
        let plan = Plan::new(data, bench.item.clone(), alvos, PriceBook::default()).with_off(DEFAULT_OFF);
        let r = mede(&plan);
        assert_eq!(r.lost, 0.0);
        let roteiro = r.outline.clone().expect("o roteiro");
        assert_eq!(roteiro.sources[0], Source::Have);
        // O exemplo na bancada, quando chega, termina com o modificador que já servia.
        if r.finished > 0 {
            let exemplo = plan.example(&r, 2_000);
            assert!(exemplo.item.mods.iter().any(|m| plan.targets[0].accepts(&m.row, &plan.tiers)), "{:?}", exemplo.item.mods);
        }
    }

    /// O alvo que só vem da Perfect Essence fica com a vaga de criação, e ela só entra quando tudo o que pode sair é
    /// lixo: nenhum alvo se perde. O outro alvo vem depois, pela profanação (com o Omen of Light marcado).
    #[test]
    fn a_perfect_essence_so_troca_lixo() {
        let plan = plano("Rings", "Ruby Ring", &[("MaximumManaIncreasePercent", None), ("ColdResistance", None)], &com_luz());
        assert!(plan.sources[0].creation_only(), "{:?}", plan.sources[0]);
        let r = mede(&plan);
        assert_eq!(r.lost, 0.0);
        assert!(r.steps.iter().any(|s| matches!(&s.step, Step::Use { mat, .. } if mat.tier == MatTier::Perfect)), "{:?}", r.steps);
        assert!(r.success() > 0.9, "chegou em {}", r.success());
        assert_eq!(r.outline.expect("o roteiro").sources[0], Source::Perfect);
    }
    /// Com o Crystallisation (marcado de fábrica), a Perfect Essence tira só do lado dele: o item mágico pode trazer
    /// antes o outro alvo, que não corre risco na troca. Os dois alvos ganham fonte segura e a receita fecha sempre,
    /// só com os materiais de fábrica. Sem os dois presságios, o roteiro aponta um deles como o que destrava.
    #[test]
    fn o_crystallisation_deixa_a_perfect_essence_segura() {
        let alvos = [("MaximumManaIncreasePercent", None), ("ColdResistance", None)];
        assert!(!DEFAULT_OFF.iter().any(|n| n.contains("Crystallisation")));
        let plan = plano("Rings", "Ruby Ring", &alvos, &DEFAULT_OFF);
        assert!(plan.materials().iter().any(|m| m.name == "Omen of Sinistral Crystallisation"));
        let roteiro = SlotPolicy::new(&plan).outline(&plan.start, &[]);
        assert!(roteiro.uncovered.is_empty() && roteiro.unlocks.is_empty(), "{roteiro:?}");
        assert_eq!(roteiro.sources, [Source::Perfect, Source::Magic]);
        // O mana é prefixo e a resistência, sufixo: a troca vem com o presságio dos prefixos.
        let troca = roteiro.steps.iter().find(|s| s.kind == StepKind::Perfect).expect("a troca");
        assert!(matches!(&troca.step, Step::Use { omens, .. } if omens == &["om-sin-crys"]), "{troca:?}");
        let r = mede(&plan);
        assert!(r.complete(), "chegou em {}", r.success());
        assert_eq!((r.lost, r.stopped), (0.0, 0.0));
        assert!(r.steps.iter().any(|s| matches!(&s.step, Step::Use { omens, .. } if omens.contains(&"om-sin-crys"))), "{:?}", r.steps);

        let cristais = ["Omen of Sinistral Crystallisation", "Omen of Dextral Crystallisation"];
        let off: Vec<&str> = DEFAULT_OFF.iter().copied().chain(cristais).collect();
        let plan = plano("Rings", "Ruby Ring", &alvos, &off);
        let roteiro = SlotPolicy::new(&plan).outline(&plan.start, &cristais.map(str::to_owned));
        assert_eq!(roteiro.sources, [Source::Perfect, Source::None]);
        assert_eq!(roteiro.uncovered, [1]);
        assert_eq!(roteiro.unlocks, ["Omen of Sinistral Crystallisation"]);
        let r = mede(&plan);
        assert!(!r.complete() && r.stopped > 0.3, "chegou em {}, parou em {}", r.success(), r.stopped);
        assert_eq!(r.lost, 0.0, "parar não é apostar");
    }
}
