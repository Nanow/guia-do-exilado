//! Os pesos que o PoE2DB ainda não tem, para o comando `craft`.
//!
//! O peso de um modificador (a chance de ele sair) não vem nos arquivos do jogo: o que eles dizem é só se o modificador
//! pode ou não sair em cada etiqueta de item. O PoE2DB publica os pesos de verdade dos modificadores que já conhece
//! (`"DropChance":"1000"`, em texto) e, para os que chegam num patch, só o "pode sair": `"DropChance":1`, em número.
//! Foi o que aconteceu na 1.0 do jogo (11/12/2026): o "more Spell Damage" da varinha, o nível de feitiço como prefixo, o
//! crítico "increased" das armas e as classes novas inteiras (espadas, adagas, armadilhas) vieram com peso 1, ao lado
//! de modificadores antigos com peso 1000. Gravado assim, o Craft diria que eles quase nunca saem.
//!
//! Duas regras, só para a linha de **peso provisório** (o `1` em número):
//!
//! 1. **A linha tem de ser da classe.** A página lista também o modificador que só "pode sair" pela etiqueta `default`:
//!    os três primeiros tiers de Flammability Magnitude, Freeze Buildup e chance to Shock, que são sufixos de varinha e
//!    de cajado (`["no_fire_spell_mods","wand","staff","default"]`), apareciam em bota, anel, arco e em todas as outras
//!    classes. A linha fica se alguma etiqueta dela (fora o `default`) é da classe; sem nenhuma, sai. Com uma etiqueta
//!    que este arquivo não conhece, fica: na dúvida, não se joga modificador fora.
//! 2. **O peso é estimado** pelo que os dados de antes dizem, nesta ordem: na mesma classe, o mesmo modificador (a
//!    família e o texto com os números trocados por `#`) no mesmo nível, ou no nível mais perto (o nível de feitiço da
//!    varinha, que mudou de lado e de nível); na mesma classe, a mesma família no mesmo nível (o modificador que foi
//!    trocado no lugar por outro texto, como o crítico das armas); em qualquer classe, o mesmo modificador ou a mesma
//!    família no mesmo nível (o que as espadas têm igual às maças); o nível mais perto da mesma família; e, para a
//!    família que não existia, o peso típico dos modificadores daquele nível. A linha estimada sai com `"est":true`.
//!
//! Quando o PoE2DB publicar o peso de verdade (em texto), a importação seguinte grava esse e a marca some. **A
//! estimativa não foi conferida com o jogo**: é a melhor aposta com o que há, e vale mais para comparar tiers entre
//! si do que como número exato.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

/// Quantos níveis para cima e para baixo contam como "do mesmo nível" no peso típico.
const VIZINHANCA: i64 = 8;
/// O peso de quando não há dado nenhum de antes (o mais comum no jogo).
const PESO_PADRAO: f64 = 1000.0;

/// A linha veio com o peso provisório: `"DropChance":1`, em número (o peso de verdade vem em texto).
pub fn provisorio(linha: &Value) -> bool {
    linha.get("DropChance").and_then(Value::as_f64).is_some_and(|peso| peso == 1.0)
        && linha.get("DropChance").is_some_and(Value::is_number)
}

/// As etiquetas de item que o jogo usa para dizer onde um modificador sai: as das classes (até as que ainda não
/// existem, como `axe`) e as gerais. Etiqueta fora desta lista conta como desconhecida.
const ETIQUETAS: [&str; 39] = [
    "ring",
    "amulet",
    "belt",
    "quiver",
    "focus",
    "sceptre",
    "wand",
    "staff",
    "warstaff",
    "talisman",
    "mace",
    "sword",
    "dagger",
    "spear",
    "bow",
    "crossbow",
    "trap",
    "axe",
    "claw",
    "flail",
    "helmet",
    "gloves",
    "boots",
    "body_armour",
    "shield",
    "buckler",
    "weapon",
    "ranged",
    "one_hand_weapon",
    "two_hand_weapon",
    "cannon",
    "armour",
    "str_armour",
    "dex_armour",
    "int_armour",
    "str_dex_armour",
    "str_int_armour",
    "dex_int_armour",
    "str_dex_int_armour",
];

/// As etiquetas de uma classe do Craft, pelo `kind` e pelo atributo dela. O que se viu nas páginas da 1.0: a varinha, o
/// cajado, o cetro e a armadilha não têm a `weapon` (o crítico e a precisão das armas não aparecem neles).
fn da_classe(kind: &str, attr: &str) -> Vec<String> {
    let fixas: &[&str] = match kind {
        "bow" => &["bow", "weapon", "ranged", "two_hand_weapon"],
        "crossbow" => &["crossbow", "cannon", "weapon", "ranged", "two_hand_weapon"],
        "onemace" => &["mace", "weapon", "one_hand_weapon"],
        "twomace" => &["mace", "weapon", "two_hand_weapon"],
        "quarterstaff" => &["warstaff", "weapon", "two_hand_weapon"],
        "spear" => &["spear", "weapon", "one_hand_weapon"],
        "talisman" => &["talisman", "weapon", "two_hand_weapon"],
        "onesword" => &["sword", "weapon", "one_hand_weapon"],
        "twosword" => &["sword", "weapon", "two_hand_weapon"],
        "dagger" => &["dagger", "weapon", "one_hand_weapon"],
        "trap" => &["trap"],
        "wand" => &["wand"],
        "staff" => &["staff"],
        "sceptre" => &["sceptre"],
        "focus" => &["focus"],
        "quiver" => &["quiver"],
        "ring" => &["ring"],
        "amulet" => &["amulet"],
        "belt" => &["belt"],
        "body" => &["body_armour", "armour"],
        "helmet" => &["helmet", "armour"],
        "gloves" => &["gloves", "armour"],
        "boots" => &["boots", "armour"],
        "shield" => &["shield", "armour"],
        "buckler" => &["buckler", "shield", "armour"],
        _ => &[],
    };
    let mut etiquetas: Vec<String> = fixas.iter().map(|etiqueta| (*etiqueta).to_owned()).collect();
    if !attr.is_empty() && etiquetas.iter().any(|etiqueta| etiqueta == "armour") {
        etiquetas.push(format!("{attr}_armour"));
    }
    etiquetas
}

/// Etiqueta que não é de classe: as que barram o modificador (`no_fire_spell_mods`) e as do implícito da base.
fn de_regra(etiqueta: &str) -> bool {
    (etiqueta.starts_with("no_") && etiqueta.ends_with("_mods")) || etiqueta.ends_with("_implicit_skill")
}

/// A linha de peso provisório só está na página pela etiqueta `default`: nenhuma etiqueta dela é da classe, e todas
/// são conhecidas. É a regra 1 do módulo; a linha de peso de verdade nunca sai por aqui.
pub fn de_outra_classe(kind: &str, attr: &str, linha: &Value) -> bool {
    if !provisorio(linha) {
        return false;
    }
    let proprias = da_classe(kind, attr);
    if proprias.is_empty() {
        return false;
    }
    let etiquetas: Vec<&str> = linha
        .get("spawn_no")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|etiqueta| *etiqueta != "default")
        .collect();
    if etiquetas.iter().any(|etiqueta| proprias.iter().any(|propria| propria == etiqueta)) {
        return false;
    }
    etiquetas.iter().all(|etiqueta| ETIQUETAS.contains(etiqueta) || de_regra(etiqueta))
}

/// De onde saiu um peso estimado, para o resumo da importação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origem {
    /// A mesma família e o mesmo nível, na mesma classe.
    DaClasse,
    /// A mesma família e o mesmo nível, em outra classe.
    DeOutraClasse,
    /// O nível mais perto da mesma família.
    NivelPerto,
    /// O peso típico dos modificadores daquele nível.
    Tipico,
}

/// Os pesos dos dados de antes (os arquivos `assets/data/craft/*.json` como estavam), para estimar os que faltam.
#[derive(Debug, Default)]
pub struct Pesos {
    /// (classe, família, assinatura) → (nível, peso).
    tipos_da_classe: HashMap<(String, String, String), Vec<(i64, f64)>>,
    /// (classe, família) → (nível, peso).
    familias_da_classe: HashMap<(String, String), Vec<(i64, f64)>>,
    /// (família, assinatura) → (nível, peso), de todas as classes.
    tipos: HashMap<(String, String), Vec<(i64, f64)>>,
    /// família → (nível, peso), de todas as classes.
    familias: HashMap<String, Vec<(i64, f64)>>,
    /// (nível, peso) de todas as linhas.
    todas: Vec<(i64, f64)>,
}

/// O texto do modificador com os números trocados por `#`: `(20—23)% more Spell Damage` e `(52—57)% more Spell Damage`
/// são o mesmo modificador em tiers diferentes. Serve para separar os tipos de uma família (o nível de feitiço de
/// Fogo e o de todos os feitiços dividem a `IncreaseSocketedGemLevel`).
pub fn assinatura(texto: &str) -> String {
    static NUMERO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\(\d[\d.]*—\d[\d.]*\)|\d[\d.]*").expect("padrão fixo"));
    NUMERO.replace_all(texto, "#").into_owned()
}

impl Pesos {
    /// Lê os arquivos de classe de uma pasta (menos o `index.json`). Arquivo que não abre fica de fora: sem dados de
    /// antes, vale o peso típico.
    pub fn ler(pasta: &Path) -> Self {
        let mut pesos = Self::default();
        let Ok(arquivos) = fs::read_dir(pasta) else { return pesos };
        let mut caminhos: Vec<_> = arquivos
            .flatten()
            .map(|entrada| entrada.path())
            .filter(|caminho| caminho.extension().is_some_and(|extensao| extensao == "json"))
            .filter(|caminho| caminho.file_stem().is_some_and(|nome| nome != "index"))
            .collect();
        caminhos.sort();
        for caminho in caminhos {
            let Some(classe) = caminho.file_stem().and_then(|nome| nome.to_str()) else { continue };
            let Some(dados) = fs::read(&caminho).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            else {
                continue;
            };
            for linha in dados.get("mods").and_then(Value::as_array).into_iter().flatten() {
                let familia = linha.get("fam").and_then(Value::as_str).unwrap_or_default();
                let texto = linha.get("en").and_then(Value::as_str).unwrap_or_default();
                let (Some(nivel), Some(peso)) =
                    (linha.get("lvl").and_then(Value::as_i64), linha.get("w").and_then(Value::as_f64))
                else {
                    continue;
                };
                pesos.acrescentar(classe, familia, texto, nivel, peso);
            }
        }
        pesos
    }

    /// Uma linha dos dados de antes. A de peso 1 (um provisório que ficou gravado) ou menor não serve de referência.
    pub fn acrescentar(&mut self, classe: &str, familia: &str, texto: &str, nivel: i64, peso: f64) {
        if peso <= 1.0 || familia.is_empty() {
            return;
        }
        let (classe, familia, tipo) = (classe.to_owned(), familia.to_owned(), assinatura(texto));
        self.tipos_da_classe.entry((classe.clone(), familia.clone(), tipo.clone())).or_default().push((nivel, peso));
        self.familias_da_classe.entry((classe, familia.clone())).or_default().push((nivel, peso));
        self.tipos.entry((familia.clone(), tipo)).or_default().push((nivel, peso));
        self.familias.entry(familia).or_default().push((nivel, peso));
        self.todas.push((nivel, peso));
    }

    /// O peso estimado de uma linha de peso provisório, e de onde ele saiu (a regra 2 do módulo).
    pub fn estimar(&self, classe: &str, familia: &str, texto: &str, nivel: i64) -> (f64, Origem) {
        let tipo = assinatura(texto);
        let do_tipo = self.tipos_da_classe.get(&(classe.to_owned(), familia.to_owned(), tipo.clone()));
        let da_familia = self.familias_da_classe.get(&(classe.to_owned(), familia.to_owned()));
        let de_todas_do_tipo = self.tipos.get(&(familia.to_owned(), tipo));
        let de_todas = self.familias.get(familia);
        let no_nivel = |niveis: Option<&Vec<(i64, f64)>>| {
            let pesos: Vec<f64> =
                niveis.into_iter().flatten().filter(|(outro, _)| *outro == nivel).map(|(_, peso)| *peso).collect();
            mais_comum(&pesos)
        };
        let perto = |niveis: Option<&Vec<(i64, f64)>>| niveis.and_then(|niveis| mais_perto(niveis, nivel));
        if let Some(peso) = no_nivel(do_tipo) {
            return (peso, Origem::DaClasse);
        }
        if let Some(peso) = perto(do_tipo) {
            return (peso, Origem::NivelPerto);
        }
        if let Some(peso) = no_nivel(da_familia) {
            return (peso, Origem::DaClasse);
        }
        if let Some(peso) = no_nivel(de_todas_do_tipo).or_else(|| no_nivel(de_todas)) {
            return (peso, Origem::DeOutraClasse);
        }
        if let Some(peso) = perto(da_familia).or_else(|| perto(de_todas_do_tipo)).or_else(|| perto(de_todas)) {
            return (peso, Origem::NivelPerto);
        }
        (self.tipico(nivel), Origem::Tipico)
    }

    /// A mediana dos pesos dos modificadores de nível parecido; sem nenhum, a de todos; sem dado nenhum, 1000.
    fn tipico(&self, nivel: i64) -> f64 {
        let perto: Vec<f64> =
            self.todas.iter().filter(|(outro, _)| (outro - nivel).abs() <= VIZINHANCA).map(|(_, peso)| *peso).collect();
        mediana(perto)
            .or_else(|| mediana(self.todas.iter().map(|(_, peso)| *peso).collect()))
            .unwrap_or(PESO_PADRAO)
    }
}

/// O peso que mais aparece; no empate, o menor (o mais cauteloso).
fn mais_comum(pesos: &[f64]) -> Option<f64> {
    let mut contagem: Vec<(f64, usize)> = Vec::new();
    for peso in pesos {
        match contagem.iter_mut().find(|(visto, _)| visto == peso) {
            Some((_, vezes)) => *vezes += 1,
            None => contagem.push((*peso, 1)),
        }
    }
    contagem.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.total_cmp(&b.0)));
    contagem.first().map(|(peso, _)| *peso)
}

/// O peso do nível mais perto; no empate de distância, o do nível mais alto (o mais raro).
fn mais_perto(niveis: &[(i64, f64)], nivel: i64) -> Option<f64> {
    niveis
        .iter()
        .min_by(|a, b| (a.0 - nivel).abs().cmp(&(b.0 - nivel).abs()).then(b.0.cmp(&a.0)))
        .map(|(_, peso)| *peso)
}

fn mediana(mut pesos: Vec<f64>) -> Option<f64> {
    if pesos.is_empty() {
        return None;
    }
    pesos.sort_by(f64::total_cmp);
    Some(pesos[pesos.len() / 2])
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    #[test]
    fn o_peso_provisorio_e_o_1_em_numero() {
        assert!(provisorio(&json!({"DropChance": 1})));
        assert!(!provisorio(&json!({"DropChance": "1"})), "em texto é peso de verdade");
        assert!(!provisorio(&json!({"DropChance": "1000"})));
        assert!(!provisorio(&json!({"DropChance": 0})));
        assert!(!provisorio(&json!({})));
    }

    /// Os casos vistos nas páginas da 1.0 do jogo, em 11/12/2026.
    #[test]
    fn a_linha_que_so_entrou_pelo_default_sai() {
        let de_varinha = json!({"DropChance": 1, "spawn_no": ["no_fire_spell_mods", "wand", "staff", "default"]});
        assert!(de_outra_classe("boots", "str", &de_varinha), "Flammability Magnitude não é de bota");
        assert!(de_outra_classe("ring", "", &de_varinha));
        assert!(de_outra_classe("bow", "", &de_varinha));
        assert!(!de_outra_classe("wand", "", &de_varinha));
        assert!(!de_outra_classe("staff", "", &de_varinha));
        // Com o peso de verdade, a linha nunca sai por esta regra.
        let de_verdade = json!({"DropChance": "1000", "spawn_no": ["no_fire_spell_mods", "wand", "staff", "default"]});
        assert!(!de_outra_classe("boots", "str", &de_verdade));

        let critico = json!({"DropChance": 1, "spawn_no": ["weapon", "default"]});
        assert!(!de_outra_classe("bow", "", &critico));
        assert!(!de_outra_classe("onesword", "", &critico));
        assert!(de_outra_classe("wand", "", &critico), "a varinha não tem a etiqueta weapon");
        assert!(de_outra_classe("trap", "", &critico));

        // A etiqueta da frente pode ser a que barra: a Rage das armas de uma mão vem com `two_hand_weapon` primeiro.
        let rage = json!({"DropChance": 1, "spawn_no": ["two_hand_weapon", "sword", "mace", "default"]});
        assert!(!de_outra_classe("onemace", "", &rage));
        assert!(de_outra_classe("ring", "", &rage));

        let escudo_de_energia =
            json!({"DropChance": 1, "spawn_no": ["str_int_armour", "dex_int_armour", "int_armour", "focus", "default"]});
        assert!(!de_outra_classe("body", "str_int", &escudo_de_energia));
        assert!(de_outra_classe("body", "str", &escudo_de_energia));
        assert!(!de_outra_classe("focus", "int", &escudo_de_energia));

        // Etiqueta desconhecida: na dúvida, fica. Classe que este arquivo não conhece: fica tudo.
        let nova = json!({"DropChance": 1, "spawn_no": ["etiqueta_nova", "default"]});
        assert!(!de_outra_classe("boots", "str", &nova));
        assert!(!de_outra_classe("classe_nova", "", &de_varinha));
        // Só o `default`: não há etiqueta de outra classe para dizer que é de outra.
        assert!(de_outra_classe("boots", "str", &json!({"DropChance": 1, "spawn_no": ["default"]})));
    }

    #[test]
    fn toda_etiqueta_de_classe_esta_na_lista() {
        for kind in [
            "bow", "crossbow", "onemace", "twomace", "quarterstaff", "spear", "talisman", "onesword", "twosword",
            "dagger", "trap", "wand", "staff", "sceptre", "focus", "quiver", "ring", "amulet", "belt", "body", "helmet",
            "gloves", "boots", "shield", "buckler",
        ] {
            let etiquetas = da_classe(kind, "str_int");
            assert!(!etiquetas.is_empty(), "{kind}");
            for etiqueta in etiquetas {
                assert!(ETIQUETAS.contains(&etiqueta.as_str()), "{kind}: {etiqueta}");
            }
        }
        assert!(da_classe("body", "dex_int").contains(&"dex_int_armour".to_owned()));
        assert!(!da_classe("bow", "dex").iter().any(|etiqueta| etiqueta.ends_with("_armour")), "arma não é armadura");
    }

    #[test]
    fn a_assinatura_troca_os_numeros() {
        assert_eq!(assinatura("(20—23)% more Spell Damage"), "#% more Spell Damage");
        assert_eq!(assinatura("+4 to Level of all Fire Spell Skills"), "+# to Level of all Fire Spell Skills");
        assert_eq!(assinatura("Adds 1 to (4—6) Lightning Damage"), "Adds # to # Lightning Damage");
        assert_eq!(assinatura("+(1.01—1.5)% to Critical Hit Chance"), "+#% to Critical Hit Chance");
        assert_eq!(assinatura("Flasks gain (0.3—0.35) charges per Second"), "Flasks gain # charges per Second");
    }

    #[test]
    fn o_peso_sai_dos_dados_de_antes() {
        let mut pesos = Pesos::default();
        // O crítico do arco na 0.5: os seis tiers, com o texto de antes.
        for (nivel, peso) in [(1, 1000.0), (20, 1000.0), (30, 1000.0), (44, 500.0), (59, 250.0), (73, 125.0)] {
            pesos.acrescentar("Bows", "CriticalStrikeChanceIncrease", "+(1—2)% to Critical Hit Chance", nivel, peso);
            pesos.acrescentar("One_Hand_Maces", "CriticalStrikeChanceIncrease", "+(1—2)% to Critical Hit Chance", nivel, peso);
        }
        pesos.acrescentar("Bows", "IncreasedLife", "+(10—19) to maximum Life", 60, 800.0);
        pesos.acrescentar("Bows", "Provisorio", "x", 60, 1.0);
        let novo = "(10—16)% increased Critical Hit Chance";
        // O modificador trocado no lugar por outro texto: a mesma família e o mesmo nível, na mesma classe.
        assert_eq!(pesos.estimar("Bows", "CriticalStrikeChanceIncrease", novo, 59), (250.0, Origem::DaClasse));
        // A classe nova: o que as outras têm para a mesma família e o mesmo nível.
        assert_eq!(pesos.estimar("One_Hand_Swords", "CriticalStrikeChanceIncrease", novo, 73), (125.0, Origem::DeOutraClasse));
        // Nível que mudou: o mais perto da família (no empate, o mais alto).
        assert_eq!(pesos.estimar("Bows", "CriticalStrikeChanceIncrease", novo, 70), (125.0, Origem::NivelPerto));
        assert_eq!(pesos.estimar("Bows", "CriticalStrikeChanceIncrease", novo, 25), (1000.0, Origem::NivelPerto));
        // Família que não existia: o típico do nível. O peso 1 que ficou gravado não é referência.
        assert_eq!(pesos.estimar("Bows", "Provisorio", "x", 60), (250.0, Origem::Tipico));
        assert_eq!(pesos.estimar("Bows", "FamiliaNova", "x", 2), (1000.0, Origem::Tipico));
        // Sem dado nenhum de antes, o peso mais comum do jogo.
        assert_eq!(Pesos::default().estimar("Bows", "FamiliaNova", "x", 2), (PESO_PADRAO, Origem::Tipico));
    }

    /// A família com vários tipos: o peso vem do mesmo tipo, mesmo que outro tipo tenha um tier no mesmo nível.
    #[test]
    fn o_peso_vem_do_mesmo_tipo_da_familia() {
        let mut pesos = Pesos::default();
        let (todos, fogo) = ("+2 to Level of all Spell Skills", "+2 to Level of all Fire Spell Skills");
        for (nivel, peso) in [(5, 500.0), (25, 250.0), (55, 100.0)] {
            pesos.acrescentar("Staves", "IncreaseSocketedGemLevel", todos, nivel, peso);
        }
        for (nivel, peso) in [(5, 1000.0), (33, 750.0)] {
            pesos.acrescentar("Staves", "IncreaseSocketedGemLevel", fogo, nivel, peso);
        }
        assert_eq!(pesos.estimar("Staves", "IncreaseSocketedGemLevel", "+1 to Level of all Spell Skills", 5), (500.0, Origem::DaClasse));
        // No nível 33 só o de Fogo tinha tier: o de todos os feitiços pega o nível mais perto dele mesmo.
        assert_eq!(pesos.estimar("Staves", "IncreaseSocketedGemLevel", todos, 33), (250.0, Origem::NivelPerto));
        assert_eq!(pesos.estimar("Staves", "IncreaseSocketedGemLevel", fogo, 33), (750.0, Origem::DaClasse));
        // Tipo novo na família (o de Armadilha): o da família no mesmo nível, o mais comum (no empate, o menor).
        let armadilha = "+1 to Level of all Trap Skills";
        assert_eq!(pesos.estimar("Staves", "IncreaseSocketedGemLevel", armadilha, 5), (500.0, Origem::DaClasse));
    }

    #[test]
    fn o_mais_comum_e_a_mediana() {
        assert_eq!(mais_comum(&[1000.0, 500.0, 1000.0]), Some(1000.0));
        assert_eq!(mais_comum(&[1000.0, 500.0]), Some(500.0), "no empate, o menor");
        assert_eq!(mais_comum(&[]), None);
        assert_eq!(mediana(vec![125.0, 1000.0, 500.0]), Some(500.0));
        assert_eq!(mediana(Vec::new()), None);
    }
}
