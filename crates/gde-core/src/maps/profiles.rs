//! As notas e os perfis de mapa — o que grava de `map-info.service.ts`.
//!
//! São dois jogos de perfis independentes: o de **risco** (as caveiras e o que fica escondido) e o de **farm** (as
//! estrelas e os mínimos). O ativo mora nos campos soltos do `mapInfo`; os outros, guardados ao lado. Trocar é
//! guardar um e soltar o outro, e o arquivo é o mesmo do app em Electron.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::config::{FarmProfile, MapInfo, MapProfile};
use crate::data::{GameView, MapModType};
use crate::maps::{self, rank_of_skulls, skulls_of, FARM_PRESETS, PROP_MODS, RANK_COUNT};

/// Qual dos dois jogos de perfis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Risk,
    Farm,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Risk, Self::Farm];

    /// O perfil que vale quando o arquivo não diz qual. É chave: na tela o de risco aparece traduzido.
    pub const fn fallback(self) -> &'static str {
        match self {
            Self::Risk => "Padrão",
            Self::Farm => "Currency",
        }
    }
}

/// Quantas letras cabem no nome de um perfil.
pub const MAX_NAME: usize = 40;

/// O maior mínimo de uma propriedade do waystone, em %.
const MAX_MIN: i64 = 199;

// ───────────────────────── catálogo ─────────────────────────

/// Um modificador no catálogo, com as notas do jogador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry<'a> {
    pub id: &'a str,
    pub kind: MapModType,
    /// O nome, no idioma do jogo.
    pub label: String,
    /// Como ele vem escrito no waystone, no idioma do jogo (o texto oficial).
    pub example: String,
    /// A propriedade do waystone, quando não é um modificador. Propriedade não tem perigo.
    pub prop: Option<&'a str>,
    pub skulls: i64,
    pub stars: i64,
    pub hidden: bool,
}

impl Entry<'_> {
    /// O texto procurado está no nome ou no exemplo? Maiúscula e acento não contam.
    pub fn matches(&self, query: &str) -> bool {
        let query = fold(query.trim());
        query.is_empty() || fold(&self.label).contains(&query) || fold(&self.example).contains(&query)
    }
}

/// Um texto para comparar e ordenar: em minúsculas e sem os acentos do português.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// O catálogo inteiro, em ordem alfabética. Os modificadores de versões antigas só entram se pedidos.
pub fn catalog<'a>(view: GameView<'a>, cfg: &MapInfo, legacy: bool) -> Vec<Entry<'a>> {
    let mut list: Vec<Entry<'a>> = view
        .data
        .map_mods
        .iter()
        .filter(|def| legacy || !def.legacy)
        .map(|def| Entry {
            id: &def.id,
            kind: def.kind,
            label: maps::mod_label(view, &def.id),
            // O texto oficial no idioma do jogo, embaixo do rótulo curto.
            example: maps::mod_text(view, &def.id),
            prop: def.prop.as_deref(),
            skulls: skulls_of(maps::rank(cfg, &def.id)),
            stars: maps::interest(cfg, &def.id),
            hidden: maps::is_hidden(cfg, &def.id),
        })
        .collect();
    list.sort_by_cached_key(|entry| (fold(&entry.label), entry.id));
    list
}

/// Os que o jogador quer evitar, do mais perigoso para o menos.
pub fn dangers<'a, 'c>(catalog: &'c [Entry<'a>]) -> Vec<&'c Entry<'a>> {
    let mut list: Vec<_> = catalog.iter().filter(|entry| entry.prop.is_none() && entry.skulls > 0).collect();
    list.sort_by_key(|entry| std::cmp::Reverse(entry.skulls));
    list
}

/// Os que o jogador procura, do mais desejado para o menos.
pub fn wanted<'a, 'c>(catalog: &'c [Entry<'a>]) -> Vec<&'c Entry<'a>> {
    let mut list: Vec<_> = catalog.iter().filter(|entry| entry.stars > 0).collect();
    list.sort_by_key(|entry| std::cmp::Reverse(entry.stars));
    list
}

// ───────────────────────── notas ─────────────────────────

/// Clicar numa caveira define o perigo; clicar na que já está marcada zera.
pub fn click_skull(cfg: &mut MapInfo, id: &str, skull: i64) {
    let now = skulls_of(maps::rank(cfg, id));
    let next = if now == skull { 0 } else { skull };
    cfg.ranks.insert(id.to_owned(), rank_of_skulls(next));
}

/// Clicar numa estrela define o interesse; clicar na que já está marcada zera.
pub fn click_star(cfg: &mut MapInfo, id: &str, star: i64) {
    let next = if maps::interest(cfg, id) == star { 0 } else { star };
    cfg.interest.insert(id.to_owned(), next);
}

pub fn set_hidden(cfg: &mut MapInfo, id: &str, hidden: bool) {
    cfg.hidden.insert(id.to_owned(), hidden);
}

/// O mínimo de uma propriedade do waystone. Dar um mínimo já marca a primeira estrela: sem ela o valor não
/// entraria na busca.
pub fn set_min(cfg: &mut MapInfo, prop: &str, min: i64) {
    let min = min.clamp(0, MAX_MIN);
    cfg.mins.insert(prop.to_owned(), min);
    if min > 0 {
        if let Some((id, _)) = PROP_MODS.iter().find(|(_, key)| *key == prop) {
            if maps::interest(cfg, id) == 0 {
                cfg.interest.insert((*id).to_owned(), 1);
            }
        }
    }
}

/// Volta as notas de perigo e o que estava escondido ao padrão. As estrelas ficam.
pub fn reset_ranks(cfg: &mut MapInfo) {
    cfg.ranks.clear();
    cfg.hidden.clear();
}

// ───────────────────────── perfis ─────────────────────────

/// O nome do perfil ativo.
pub fn active(cfg: &MapInfo, kind: Kind) -> &str {
    let name = match kind {
        Kind::Risk => cfg.profile.as_str(),
        Kind::Farm => cfg.farm_profile.as_str(),
    };
    if name.is_empty() { kind.fallback() } else { name }
}

/// O nome de todos os perfis, em ordem alfabética. Nunca vem vazio: o ativo está sempre lá.
pub fn names(cfg: &MapInfo, kind: Kind) -> Vec<String> {
    let current = active(cfg, kind).to_owned();
    let mut names: Vec<String> = match kind {
        Kind::Risk => cfg.profiles.keys().filter(|name| **name != current).cloned().collect(),
        Kind::Farm => cfg.farm_profiles.keys().filter(|name| **name != current).cloned().collect(),
    };
    names.push(current);
    names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
    names
}

/// Guarda o que está valendo no perfil ativo.
fn stash(cfg: &mut MapInfo, kind: Kind) {
    let name = active(cfg, kind).to_owned();
    match kind {
        Kind::Risk => {
            let saved = MapProfile { ranks: cfg.ranks.clone(), hidden: cfg.hidden.clone(), ..MapProfile::default() };
            cfg.profiles.insert(name, saved);
        }
        Kind::Farm => {
            let saved = FarmProfile { interest: cfg.interest.clone(), mins: cfg.mins.clone(), ..FarmProfile::default() };
            cfg.farm_profiles.insert(name, saved);
        }
    }
}

/// Faz um perfil guardado valer. O nome que não existe começa vazio.
fn load(cfg: &mut MapInfo, kind: Kind, name: &str) {
    match kind {
        Kind::Risk => {
            let next = cfg.profiles.remove(name).unwrap_or_default();
            (cfg.profile, cfg.ranks, cfg.hidden) = (name.to_owned(), next.ranks, next.hidden);
        }
        Kind::Farm => {
            let next = cfg.farm_profiles.remove(name).unwrap_or_default();
            (cfg.farm_profile, cfg.interest, cfg.mins) = (name.to_owned(), next.interest, next.mins);
        }
    }
}

/// Troca de perfil: guarda o de agora e carrega o outro.
pub fn switch(cfg: &mut MapInfo, kind: Kind, name: &str) -> bool {
    if name == active(cfg, kind) {
        return false;
    }
    stash(cfg, kind);
    load(cfg, kind, name);
    true
}

fn clean_name(name: &str) -> String {
    name.trim().chars().take(MAX_NAME).collect()
}

/// Cria um perfil e passa para ele. O de risco começa como cópia do atual; o de farm, de um modelo (`currency`,
/// `sustain`…), ou cópia também quando o modelo não existe.
pub fn create(cfg: &mut MapInfo, kind: Kind, name: &str, preset: &str) -> bool {
    let name = clean_name(name);
    if name.is_empty() || names(cfg, kind).contains(&name) {
        return false;
    }
    stash(cfg, kind);
    match kind {
        Kind::Risk => cfg.profile = name,
        Kind::Farm => {
            cfg.farm_profile = name;
            if let Some(preset) = FARM_PRESETS.iter().find(|each| each.id == preset) {
                let owned = |pairs: &[(&str, i64)]| {
                    pairs.iter().map(|(id, value)| ((*id).to_owned(), *value)).collect()
                };
                cfg.interest = owned(preset.interest);
                cfg.mins = owned(preset.mins);
            }
        }
    }
    true
}

pub fn rename(cfg: &mut MapInfo, kind: Kind, from: &str, to: &str) -> bool {
    let to = clean_name(to);
    if to.is_empty() || to == from || names(cfg, kind).contains(&to) {
        return false;
    }
    let is_active = active(cfg, kind) == from;
    match kind {
        Kind::Risk if is_active => cfg.profile = to,
        Kind::Farm if is_active => cfg.farm_profile = to,
        Kind::Risk => match cfg.profiles.remove(from) {
            Some(profile) => drop(cfg.profiles.insert(to, profile)),
            None => return false,
        },
        Kind::Farm => match cfg.farm_profiles.remove(from) {
            Some(profile) => drop(cfg.farm_profiles.insert(to, profile)),
            None => return false,
        },
    }
    true
}

/// Apaga um perfil. Sempre sobra pelo menos um: apagar o ativo passa para o primeiro dos outros.
pub fn delete(cfg: &mut MapInfo, kind: Kind, name: &str) -> bool {
    let all = names(cfg, kind);
    if all.len() < 2 || !all.iter().any(|each| each == name) {
        return false;
    }
    if active(cfg, kind) == name {
        if let Some(next) = all.iter().find(|each| *each != name) {
            load(cfg, kind, next);
        }
        // O apagado pode estar guardado também, se o arquivo veio assim.
        match kind {
            Kind::Risk => drop(cfg.profiles.remove(name)),
            Kind::Farm => drop(cfg.farm_profiles.remove(name)),
        }
        return true;
    }
    match kind {
        Kind::Risk => cfg.profiles.remove(name).is_some(),
        Kind::Farm => cfg.farm_profiles.remove(name).is_some(),
    }
}

/// O perfil ativo em texto, para compartilhar. É o mesmo formato do app em Electron.
pub fn export(cfg: &MapInfo, kind: Kind) -> String {
    let name = active(cfg, kind);
    match kind {
        Kind::Risk => json!({
            "app": "guia-do-exilado", "kind": "map-profile", "name": name,
            "ranks": cfg.ranks, "hidden": cfg.hidden,
        }),
        Kind::Farm => json!({
            "app": "guia-do-exilado", "kind": "farm-profile", "v": 2, "name": name,
            "interest": cfg.interest, "mins": cfg.mins,
        }),
    }
    .to_string()
}

/// O id de um modificador: três dígitos.
fn is_mod_id(id: &str) -> bool {
    id.len() == 3 && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// O id de uma propriedade do waystone (`p-rarity`).
fn is_prop_id(id: &str) -> bool {
    id.strip_prefix("p-")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_alphabetic()))
}

/// Um número inteiro do arquivo, mesmo escrito como `2.0`.
fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_f64().filter(|n| n.fract() == 0.0).map(|n| n as i64))
}

fn object<'v>(value: &'v Value, key: &str) -> Option<&'v Map<String, Value>> {
    value.get(key).and_then(Value::as_object)
}

/// Importa um perfil e passa para ele. Devolve o nome que ele ganhou, ou `None` se o texto não é um perfil.
/// O que não se entende dentro dele é descartado, item a item.
pub fn import(cfg: &mut MapInfo, kind: Kind, text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text.trim()).ok()?;
    let (marker, main) = match kind {
        Kind::Risk => ("map-profile", "ranks"),
        Kind::Farm => ("farm-profile", "interest"),
    };
    if value.get("kind").and_then(Value::as_str) != Some(marker) {
        return None;
    }
    let main = object(&value, main)?;

    let mut name = value
        .get("name")
        .and_then(Value::as_str)
        .map(clean_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Importado".to_owned());
    let taken = names(cfg, kind);
    while taken.contains(&name) {
        name.push_str(" (2)");
    }

    stash(cfg, kind);
    match kind {
        Kind::Risk => {
            cfg.ranks = main
                .iter()
                .filter(|(id, _)| is_mod_id(id))
                .filter_map(|(id, value)| Some((id.clone(), integer(value)?)))
                .filter(|(_, rank)| (0..RANK_COUNT).contains(rank))
                .collect();
            cfg.hidden = object(&value, "hidden")
                .into_iter()
                .flatten()
                .filter(|(id, _)| is_mod_id(id))
                .filter_map(|(id, value)| Some((id.clone(), value.as_bool()?)))
                .collect();
            cfg.profile.clone_from(&name);
        }
        Kind::Farm => {
            // Antes da escala de três estrelas (sem o "v") 1 era desejável e 2, prioritário.
            let old = value.get("v").and_then(integer) != Some(2);
            let stars = |stars: i64| if old && stars > 0 { (stars + 1).min(3) } else { stars };
            cfg.interest = main
                .iter()
                .filter(|(id, _)| is_mod_id(id) || is_prop_id(id))
                .filter_map(|(id, value)| Some((id.clone(), integer(value)?)))
                .filter(|(_, value)| (0..=3).contains(value))
                .map(|(id, value)| (id, stars(value)))
                .collect();
            cfg.mins = object(&value, "mins")
                .into_iter()
                .flatten()
                .filter(|(key, _)| PROP_MODS.iter().any(|(_, prop)| prop == key))
                .filter_map(|(key, value)| Some((key.clone(), integer(value)?)))
                .filter(|(_, min)| (0..=MAX_MIN).contains(min))
                .collect::<BTreeMap<_, _>>();
            cfg.farm_profile.clone_from(&name);
        }
    }
    Some(name)
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::config::GameNames;
    use crate::maps::{interest, rank};
    use crate::{GameData, UiLang};

    fn cfg() -> MapInfo {
        MapInfo::default()
    }

    fn ids<'a>(list: &[&Entry<'a>]) -> Vec<&'a str> {
        list.iter().map(|entry| entry.id).collect()
    }

    #[test]
    fn o_catalogo_vem_em_ordem_e_esconde_o_que_nao_rola_mais() {
        let data = GameData::load().unwrap();
        let view = data.view(UiLang::PtBr, GameNames::Pt);
        let novo = catalog(view, &cfg(), false);
        let tudo = catalog(view, &cfg(), true);
        assert!(novo.len() < tudo.len(), "há modificadores de versões antigas");
        assert_eq!(tudo.len(), data.map_mods.len());
        assert!(novo.windows(2).all(|pair| fold(&pair[0].label) <= fold(&pair[1].label)));
        assert!(novo.iter().all(|entry| !entry.label.is_empty()), "todos têm nome");
        // A "Item Quantity" é propriedade antiga: só aparece com as de versões antigas.
        assert_eq!(novo.iter().filter(|entry| entry.prop.is_some()).count(), PROP_MODS.len() - maps::LEGACY_PROPS.len());
        assert_eq!(tudo.iter().filter(|entry| entry.prop.is_some()).count(), PROP_MODS.len());
    }

    #[test]
    fn as_duas_listas_comecam_pelo_mais_forte() {
        let data = GameData::load().unwrap();
        let view = data.view(UiLang::PtBr, GameNames::Pt);
        let mut cfg = cfg();
        cfg.interest.clear();
        for (id, nota) in [("010", 1), ("011", 3), ("012", 2)] {
            click_skull(&mut cfg, id, nota);
            click_star(&mut cfg, id, nota);
        }
        let lista = catalog(view, &cfg, true);
        let perigos = dangers(&lista);
        assert!(perigos.windows(2).all(|pair| pair[0].skulls >= pair[1].skulls));
        assert!(["010", "011", "012"].iter().all(|id| ids(&perigos).contains(id)));
        assert_eq!(ids(&wanted(&lista)), ["011", "012", "010"]);
        // Propriedade do waystone não tem perigo, mesmo que o arquivo traga uma nota para ela.
        cfg.ranks.insert("p-rarity".into(), 4);
        assert!(!ids(&dangers(&catalog(view, &cfg, true))).contains(&"p-rarity"));
    }

    #[test]
    fn a_procura_ignora_maiuscula_e_acento() {
        let data = GameData::load().unwrap();
        let lista = catalog(data.view(UiLang::PtBr, GameNames::Pt), &cfg(), true);
        let com_acento = lista.iter().find(|entry| entry.label.contains('ã')).expect("há um com acento");
        assert!(com_acento.matches(&fold(&com_acento.label).to_uppercase()));
        assert!(lista.iter().all(|entry| entry.matches("  ")), "vazio mostra tudo");
        assert!(!lista.iter().any(|entry| entry.matches("zzzz")));
        // O texto em inglês do waystone também acha.
        let exemplo = lista.iter().find(|entry| !entry.example.is_empty()).unwrap();
        assert!(exemplo.matches(&exemplo.example));
    }

    #[test]
    fn clicar_na_caveira_marca_e_clicar_de_novo_zera() {
        let mut cfg = cfg();
        click_skull(&mut cfg, "010", 2);
        assert_eq!(skulls_of(rank(&cfg, "010")), 2);
        click_skull(&mut cfg, "010", 3);
        assert_eq!(skulls_of(rank(&cfg, "010")), 3);
        click_skull(&mut cfg, "010", 3);
        assert_eq!(rank(&cfg, "010"), 0);
        // O que já vem marcado de fábrica também zera, e zero não é o mesmo que "sem opinião".
        assert!(rank(&cfg, "048") > 0);
        let de_fabrica = skulls_of(rank(&cfg, "048"));
        click_skull(&mut cfg, "048", de_fabrica);
        assert_eq!(cfg.ranks["048"], 0);
        assert_eq!(rank(&cfg, "048"), 0);
    }

    #[test]
    fn clicar_na_estrela_marca_e_clicar_de_novo_zera() {
        let mut cfg = cfg();
        click_star(&mut cfg, "013", 3);
        assert_eq!(interest(&cfg, "013"), 3);
        click_star(&mut cfg, "013", 1);
        assert_eq!(interest(&cfg, "013"), 1);
        click_star(&mut cfg, "013", 1);
        assert_eq!(interest(&cfg, "013"), 0);
    }

    #[test]
    fn dar_um_minimo_marca_a_primeira_estrela() {
        let mut cfg = cfg();
        set_min(&mut cfg, "pack", 25);
        assert_eq!((cfg.mins["pack"], interest(&cfg, "p-pack")), (25, 1));
        // Quem já tem estrela não perde a dela, e o mínimo fica dentro da faixa.
        set_min(&mut cfg, "rarity", 900);
        assert_eq!((cfg.mins["rarity"], interest(&cfg, "p-rarity")), (199, 2));
        set_min(&mut cfg, "waystones", -5);
        assert_eq!((cfg.mins["waystones"], interest(&cfg, "p-waystones")), (0, 0));
    }

    #[test]
    fn trocar_de_perfil_guarda_um_e_solta_o_outro() {
        let mut cfg = cfg();
        click_skull(&mut cfg, "010", 3);
        assert!(create(&mut cfg, Kind::Risk, "  Minha build ", ""));
        assert_eq!(active(&cfg, Kind::Risk), "Minha build");
        assert_eq!(skulls_of(rank(&cfg, "010")), 3, "começa como cópia do atual");
        click_skull(&mut cfg, "010", 3);
        assert!(switch(&mut cfg, Kind::Risk, "Padrão"));
        assert_eq!(skulls_of(rank(&cfg, "010")), 3);
        assert!(switch(&mut cfg, Kind::Risk, "Minha build"));
        assert_eq!(rank(&cfg, "010"), 0);
        assert!(!switch(&mut cfg, Kind::Risk, "Minha build"), "já é ele");
        assert_eq!(names(&cfg, Kind::Risk), ["Minha build", "Padrão"]);
        // Os dois jogos de perfis não se misturam.
        assert_eq!(names(&cfg, Kind::Farm), ["Currency"]);
    }

    #[test]
    fn o_perfil_de_farm_nasce_de_um_modelo_ou_de_copia() {
        let mut cfg = cfg();
        assert!(create(&mut cfg, Kind::Farm, "Raros", "rares"));
        assert_eq!(interest(&cfg, "p-monsterRarity"), 3);
        assert_eq!(interest(&cfg, "p-quantity"), 0, "o modelo troca tudo");
        assert!(create(&mut cfg, Kind::Farm, "Cópia", "copy"));
        assert_eq!(interest(&cfg, "p-monsterRarity"), 3);
        assert!(create(&mut cfg, Kind::Farm, "Vazio", "custom"));
        assert!(cfg.interest.is_empty());
        assert!(switch(&mut cfg, Kind::Farm, "Currency"));
        assert_eq!(interest(&cfg, "p-quantity"), 3);
    }

    #[test]
    fn nome_vazio_ou_repetido_nao_cria_nem_renomeia() {
        let mut cfg = cfg();
        for nome in ["", "   ", "Padrão"] {
            assert!(!create(&mut cfg, Kind::Risk, nome, ""), "{nome:?}");
        }
        assert!(create(&mut cfg, Kind::Risk, &"x".repeat(90), ""));
        assert_eq!(active(&cfg, Kind::Risk).chars().count(), MAX_NAME);
        assert!(!rename(&mut cfg, Kind::Risk, "Padrão", " "));
        let atual = active(&cfg, Kind::Risk).to_owned();
        assert!(!rename(&mut cfg, Kind::Risk, "Padrão", &atual));
        assert!(!rename(&mut cfg, Kind::Risk, "não existe", "outro"));
    }

    #[test]
    fn renomear_vale_para_o_ativo_e_para_os_outros() {
        let mut cfg = cfg();
        create(&mut cfg, Kind::Risk, "B", "");
        assert!(rename(&mut cfg, Kind::Risk, "B", "C"));
        assert!(rename(&mut cfg, Kind::Risk, "Padrão", "A"));
        assert_eq!(names(&cfg, Kind::Risk), ["A", "C"]);
        assert_eq!(active(&cfg, Kind::Risk), "C");
    }

    #[test]
    fn apagar_sempre_deixa_pelo_menos_um() {
        for kind in Kind::ALL {
            let mut cfg = cfg();
            let fabrica = kind.fallback();
            assert!(!delete(&mut cfg, kind, fabrica), "o último não sai");
            create(&mut cfg, kind, "Outro", "currency");
            assert!(delete(&mut cfg, kind, "Outro"));
            assert_eq!(names(&cfg, kind), [fabrica]);
            create(&mut cfg, kind, "Outro", "currency");
            assert!(delete(&mut cfg, kind, fabrica), "o que não está ativo");
            assert_eq!(names(&cfg, kind), ["Outro"]);
            assert!(!delete(&mut cfg, kind, "não existe"));
        }
    }

    #[test]
    fn o_exportado_volta_igual() {
        let mut cfg = cfg();
        click_skull(&mut cfg, "010", 2);
        set_hidden(&mut cfg, "011", true);
        set_min(&mut cfg, "rarity", 40);
        for kind in Kind::ALL {
            let texto = export(&cfg, kind);
            let mut outro = MapInfo::default();
            let nome = import(&mut outro, kind, &format!("  {texto}\n")).expect("é um perfil");
            assert_eq!(nome, format!("{} (2)", kind.fallback()), "o nome repetido ganha número");
            assert_eq!(active(&outro, kind), nome);
            match kind {
                Kind::Risk => assert_eq!((&outro.ranks, &outro.hidden), (&cfg.ranks, &cfg.hidden)),
                Kind::Farm => assert_eq!((&outro.interest, &outro.mins), (&cfg.interest, &cfg.mins)),
            }
            // Um não entra no lugar do outro.
            let trocado = if kind == Kind::Risk { Kind::Farm } else { Kind::Risk };
            assert_eq!(import(&mut outro, trocado, &texto), None);
        }
    }

    #[test]
    fn o_que_nao_se_entende_e_descartado_item_a_item() {
        let mut cfg = cfg();
        let texto = r#"{"kind":"map-profile","name":"De fora","ranks":{"010":3,"011":9,"abc":1,"012":"x","013":2.0},
            "hidden":{"010":true,"011":"sim","zzz":true}}"#;
        assert_eq!(import(&mut cfg, Kind::Risk, texto).as_deref(), Some("De fora"));
        assert_eq!(cfg.ranks, BTreeMap::from([("010".to_owned(), 3), ("013".to_owned(), 2)]));
        assert_eq!(cfg.hidden, BTreeMap::from([("010".to_owned(), true)]));

        let texto = r#"{"kind":"farm-profile","v":2,"interest":{"p-rarity":3,"013":4,"p-":1,"x":2},
            "mins":{"rarity":30,"pack":200,"nada":5}}"#;
        assert_eq!(import(&mut cfg, Kind::Farm, texto).as_deref(), Some("Importado"));
        assert_eq!(cfg.interest, BTreeMap::from([("p-rarity".to_owned(), 3)]));
        assert_eq!(cfg.mins, BTreeMap::from([("rarity".to_owned(), 30)]));
    }

    #[test]
    fn o_perfil_de_farm_antigo_ganha_a_escala_nova() {
        let mut cfg = cfg();
        let texto = r#"{"kind":"farm-profile","name":"Velho","interest":{"p-rarity":2,"p-pack":1,"013":0}}"#;
        import(&mut cfg, Kind::Farm, texto).unwrap();
        assert_eq!((interest(&cfg, "p-rarity"), interest(&cfg, "p-pack"), interest(&cfg, "013")), (3, 2, 0));
    }

    #[test]
    fn texto_que_nao_e_perfil_nao_muda_nada() {
        for texto in ["", "oi", "[]", "{}", r#"{"kind":"map-profile"}"#, r#"{"kind":"map-profile","ranks":[]}"#] {
            for kind in Kind::ALL {
                let mut cfg = cfg();
                assert_eq!(import(&mut cfg, kind, texto), None, "{texto}");
                assert_eq!(cfg, MapInfo::default());
            }
        }
    }

    #[test]
    fn voltar_ao_padrao_solta_as_notas_e_deixa_as_estrelas() {
        let mut cfg = cfg();
        click_skull(&mut cfg, "010", 2);
        click_star(&mut cfg, "010", 2);
        set_hidden(&mut cfg, "010", true);
        reset_ranks(&mut cfg);
        assert!(cfg.ranks.is_empty() && cfg.hidden.is_empty());
        assert_eq!(interest(&cfg, "010"), 2);
    }
}
