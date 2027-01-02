//! A cotação do gasto da bancada de Craft — porte do `fetchPrices`/`info1` de `craft-data.service.ts` (02/12/2026).
//!
//! No app em Electron o gasto da bancada saía em Exalted e Divine, com os preços do poe.ninja; a bancada em Rust nasceu
//! sem a rede (as duas frentes foram feitas ao mesmo tempo) e mostrava "sem cotação". Aqui ficam só as contas: quem
//! pede ao poe.ninja é a raiz, pelo `gde-net`, e entrega as linhas já lidas.
//!
//! As oito categorias de lá (mais as da 1.0 do jogo: [`KINDS`]), e a mesma conta: o poe.ninja dá o preço em Divine e a taxa de cada categoria
//! (`rates.exalted` = quantos Exalted vale um Divine); o preço em Exalted é o produto. A procura é pelo nome em
//! inglês, sem diferença de maiúscula, como o `info1` de lá.

use std::collections::HashMap;

/// As categorias do poe.ninja que têm material de craft: moedas, essências, presságios (Ritual), ossos (Abyss),
/// Expedition, runas, núcleos d'alma, ídolos, as ligas (Verisium), os Bloodvials (Forgemarks & Bloodmarks) e, desde
/// 02/01/2027, as Liquid Emotions dos jewels (Delirium).
pub const KINDS: [&str; 11] = [
    "Currency", "Essences", "Ritual", "Abyss", "Expedition", "Runes", "SoulCores", "Idols", "Verisium", "Forgemarks",
    "Delirium",
];

/// O preço em Exalted de cada material que o poe.ninja cota.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CraftPrices {
    /// Pelo nome em inglês, em minúsculas.
    ex: HashMap<String, f64>,
    /// Quantos Exalted vale um Divine (a taxa da categoria Currency).
    ex_per_divine: Option<f64>,
}

/// O gasto somado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spent {
    /// Em Exalted, só do que tem cotação.
    pub ex: f64,
    /// O mesmo em Divine, quando a taxa é conhecida.
    pub divine: Option<f64>,
    /// Quantos usos ficaram sem cotação (o total não os conta).
    pub unpriced: u32,
}

impl CraftPrices {
    /// Acrescenta as linhas de uma categoria. `value` é o preço em Divine; sem a taxa de Exalted a categoria não entra
    /// (no app em Electron ela ficava sem preço, só com o ícone).
    pub fn add(&mut self, kind: &str, exalted_rate: Option<f64>, lines: impl IntoIterator<Item = (String, f64)>) {
        let Some(rate) = exalted_rate.filter(|rate| rate.is_finite() && *rate > 0.0) else { return };
        if kind == "Currency" {
            self.ex_per_divine = Some(rate);
        }
        for (name, value) in lines {
            if value.is_finite() && value >= 0.0 {
                self.ex.insert(name.to_lowercase(), value * rate);
            }
        }
    }

    /// Nenhum preço chegou (sem rede, ou o poe.ninja fora do ar).
    pub fn is_empty(&self) -> bool {
        self.ex.is_empty()
    }

    /// O preço em Exalted de um material, pelo nome em inglês.
    pub fn ex_of(&self, name: &str) -> Option<f64> {
        self.ex.get(&name.to_lowercase()).copied()
    }

    /// Quantos Exalted vale um Divine.
    pub fn ex_per_divine(&self) -> Option<f64> {
        self.ex_per_divine
    }

    /// Soma o gasto: cada item é (nome em inglês, quantas vezes foi usado).
    pub fn spent<'n>(&self, used: impl IntoIterator<Item = (&'n str, u32)>) -> Spent {
        let mut ex = 0.0;
        let mut unpriced = 0;
        for (name, n) in used {
            match self.ex_of(name) {
                Some(price) => ex += price * f64::from(n),
                None => unpriced += n,
            }
        }
        Spent { ex, divine: self.ex_per_divine.map(|rate| ex / rate), unpriced }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn precos() -> CraftPrices {
        let mut p = CraftPrices::default();
        // 1 Divine = 200 Exalted; o Chaos vale 0,05 Divine e o Divine, 1.
        p.add(
            "Currency",
            Some(200.0),
            [("Chaos Orb".to_owned(), 0.05), ("Divine Orb".to_owned(), 1.0), ("Greater Orb of Transmutation".to_owned(), 0.002)],
        );
        p.add("Ritual", Some(200.0), [("Omen of Whittling".to_owned(), 0.5)]);
        p
    }

    #[test]
    fn o_preco_em_exalted_e_o_divine_vezes_a_taxa() {
        let p = precos();
        assert_eq!(p.ex_of("Chaos Orb"), Some(10.0));
        assert_eq!(p.ex_of("chaos orb"), Some(10.0), "sem diferença de maiúscula, como o `info1`");
        assert_eq!(p.ex_of("Divine Orb"), Some(200.0));
        assert_eq!(p.ex_of("Omen of Whittling"), Some(100.0));
        assert_eq!(p.ex_of("Mirror of Kalandra"), None);
        assert_eq!(p.ex_per_divine(), Some(200.0));
    }

    #[test]
    fn o_gasto_soma_o_que_tem_preco_e_conta_o_que_nao_tem() {
        let p = precos();
        let gasto = p.spent([("Chaos Orb", 3), ("Omen of Whittling", 1), ("Perfect Essence of the Body", 2)]);
        assert!((gasto.ex - 130.0).abs() < 1e-9);
        assert!((gasto.divine.expect("a taxa do Currency chegou") - 0.65).abs() < 1e-9);
        assert_eq!(gasto.unpriced, 2);
    }

    #[test]
    fn sem_taxa_a_categoria_nao_entra() {
        let mut p = CraftPrices::default();
        p.add("Essences", None, [("Essence of the Body".to_owned(), 0.1)]);
        p.add("Runes", Some(0.0), [("Iron Rune".to_owned(), 0.1)]);
        assert!(p.is_empty());
        let gasto = p.spent([("Essence of the Body", 1)]);
        assert_eq!((gasto.ex, gasto.divine, gasto.unpriced), (0.0, None, 1));
    }
}
