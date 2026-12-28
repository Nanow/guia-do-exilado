//! Meus RegEx: as buscas que o jogador guardou, e o menu rápido que as mostra dentro do jogo.
//!
//! Porte da parte de "strings salvas" do `regex.component.ts` e do `regexItems()` do `main.cjs`. Tudo mexe
//! na seção `regex` da config, que o app em Electron também lê. O id de uma busca nova entra como parâmetro:
//! aqui ninguém sorteia.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::{QuickRegex, Regex, SavedString};
use crate::item::lang::strip_accents;
use crate::regex_tools::library::SearchIcon;

/// O menu mostra até 9: uma por tecla.
pub const MENU_ITEMS: usize = 9;

/// Limites de quem veio de fora (uma coleção colada) e do que vai para o menu.
const MAX_IMPORT: usize = 300;
const MAX_NAME: usize = 80;
const MAX_CATEGORY: usize = 40;
const MAX_VARIANTS: usize = 10;
const MAX_VARIANT: usize = 500;
const MAX_MENU_NAME: usize = 60;

/// Corta em letras, e não em bytes.
fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Quantos caracteres o campo do jogo conta neste texto.
pub fn search_len(text: &str) -> usize {
    text.encode_utf16().count()
}

impl SavedString {
    /// Está no acesso rápido? Favorita sem busca nenhuma não tem o que mostrar no menu.
    pub fn is_quick(&self) -> bool {
        self.fav == Some(true) && !self.variants.is_empty()
    }

    fn matches(&self, query: &str) -> bool {
        self.name.to_lowercase().contains(query)
            || self.category.to_lowercase().contains(query)
            || self.variants.iter().any(|variant| variant.to_lowercase().contains(query))
    }
}

/// O que aconteceu ao guardar uma busca ([`Regex::keep`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Entrou, no começo da lista.
    Added,
    /// Já estava guardada e ganhou o lugar no menu rápido.
    Promoted,
    /// Já estava guardada, com este nome, fora do menu rápido: nada mudou.
    Already(String),
    /// Já estava no menu rápido: nada mudou.
    AlreadyQuick,
}

impl Kept {
    /// A lista mudou?
    pub const fn changed(&self) -> bool {
        matches!(self, Self::Added | Self::Promoted)
    }
}

/// O que o jogador digitou e escolheu para filtrar a lista.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedFilter {
    pub query: String,
    /// Vazia = todas.
    pub category: String,
}

impl SavedFilter {
    fn query(&self) -> String {
        self.query.trim().to_lowercase()
    }

    fn category_is(&self, saved: &SavedString) -> bool {
        self.category.is_empty() || saved.category == self.category
    }
}

impl Regex {
    /// O acesso rápido: as favoritas na ordem do menu do jogo, com o número de cada uma (a partir do 1).
    /// O número é o da lista inteira: filtrar a tela não muda a tecla.
    pub fn quick_list(&self, filter: &SavedFilter) -> Vec<(usize, &SavedString)> {
        let query = filter.query();
        self.saved
            .iter()
            .filter(|saved| saved.is_quick())
            .enumerate()
            .map(|(i, saved)| (i + 1, saved))
            .filter(|(_, saved)| filter.category_is(saved))
            .filter(|(_, saved)| query.is_empty() || saved.name.to_lowercase().contains(&query))
            .collect()
    }

    /// As demais buscas.
    pub fn other_list(&self, filter: &SavedFilter) -> Vec<&SavedString> {
        let query = filter.query();
        self.saved
            .iter()
            .filter(|saved| !saved.is_quick())
            .filter(|saved| filter.category_is(saved))
            .filter(|saved| query.is_empty() || saved.matches(&query))
            .collect()
    }

    /// As categorias em uso, em ordem alfabética.
    pub fn categories(&self) -> Vec<String> {
        let mut found: Vec<String> = self
            .saved
            .iter()
            .map(|saved| saved.category.trim().to_owned())
            .filter(|category| !category.is_empty())
            .collect();
        found.sort_by_key(|category| strip_accents(category));
        found.dedup();
        found
    }

    pub fn find(&self, id: &str) -> Option<&SavedString> {
        self.saved.iter().find(|saved| saved.id == id)
    }

    /// Guarda uma busca nova, no começo da lista.
    pub fn add(&mut self, id: String, name: &str, category: &str, text: &str, fav: bool) {
        let saved = SavedString {
            id,
            name: cut(name, MAX_NAME),
            category: category.to_owned(),
            variants: vec![text.to_owned()],
            fav: Some(fav),
            ..SavedString::default()
        };
        self.saved.insert(0, saved);
    }

    /// Guarda uma busca sem repetir: a que já está lá com o mesmo texto só ganha o lugar no menu rápido, se foi isso
    /// que o jogador pediu.
    pub fn keep(&mut self, id: String, name: &str, category: &str, text: &str, fav: bool) -> Kept {
        match self.saved.iter_mut().find(|saved| saved.variants.iter().any(|variant| variant == text)) {
            Some(saved) if saved.is_quick() => Kept::AlreadyQuick,
            Some(saved) if fav => {
                saved.fav = Some(true);
                Kept::Promoted
            }
            Some(saved) => Kept::Already(saved.name.clone()),
            None => {
                self.add(id, name, category, text, fav);
                Kept::Added
            }
        }
    }

    pub fn toggle_fav(&mut self, id: &str) {
        if let Some(saved) = self.saved.iter_mut().find(|saved| saved.id == id) {
            saved.fav = Some(saved.fav != Some(true));
        }
    }

    /// A estrela da biblioteca: a posição no menu da favorita que tem este texto, se houver uma.
    pub fn fav_place(&self, text: &str) -> Option<usize> {
        self.saved
            .iter()
            .filter(|saved| saved.is_quick())
            .position(|saved| saved.variants.iter().any(|variant| variant == text))
    }

    /// Tira das favoritas toda busca com este texto. A busca continua guardada.
    pub fn unfav_text(&mut self, text: &str) {
        for saved in &mut self.saved {
            if saved.variants.iter().any(|variant| variant == text) {
                saved.fav = Some(false);
            }
        }
    }

    /// Sobe ou desce uma favorita na ordem do menu. As outras buscas não saem do lugar.
    pub fn move_fav(&mut self, id: &str, down: bool) {
        let places: Vec<usize> =
            (0..self.saved.len()).filter(|place| self.saved[*place].is_quick()).collect();
        let Some(at) = places.iter().position(|place| self.saved[*place].id == id) else { return };
        let other = if down { at.checked_add(1) } else { at.checked_sub(1) };
        if let Some(other) = other.and_then(|other| places.get(other)) {
            self.saved.swap(places[at], *other);
        }
    }

    pub fn delete(&mut self, id: &str) {
        self.saved.retain(|saved| saved.id != id);
    }

    /// Grava a edição de uma busca: a que tem este id, ou uma nova no começo da lista. `false` = sem nome,
    /// nada mudou.
    pub fn commit(&mut self, id: String, name: &str, category: &str, lines: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let variants: Vec<String> =
            lines.lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect();
        match self.saved.iter_mut().find(|saved| saved.id == id) {
            // O que não está no formulário (a estrela, chaves que este app não conhece) fica como estava.
            Some(saved) => {
                saved.name = name.to_owned();
                saved.category = category.trim().to_owned();
                saved.variants = variants;
            }
            None => self.saved.insert(
                0,
                SavedString {
                    id,
                    name: name.to_owned(),
                    category: category.trim().to_owned(),
                    variants,
                    ..SavedString::default()
                },
            ),
        }
        true
    }

    /// A coleção inteira em texto, para compartilhar junto com um guia de build.
    pub fn export(&self) -> String {
        let items: Vec<Value> = self
            .saved
            .iter()
            .map(|saved| {
                json!({
                    "name": saved.name,
                    "category": saved.category,
                    "variants": saved.variants,
                    "fav": saved.fav == Some(true),
                })
            })
            .collect();
        json!({ "app": "guia-do-exilado", "kind": "regex-collection", "items": items }).to_string()
    }

    /// Traz uma coleção exportada, no começo da lista. Devolve quantas entraram; `None` = o texto não é uma.
    ///
    /// O texto vem de qualquer lugar: tudo é cortado no tamanho, e o que não tem a forma certa é ignorado.
    pub fn import(&mut self, text: &str, mut new_id: impl FnMut() -> String) -> Option<usize> {
        let parsed: Value = serde_json::from_str(text.trim()).ok()?;
        if parsed.get("kind")?.as_str()? != "regex-collection" {
            return None;
        }
        let items: Vec<SavedString> = parsed
            .get("items")?
            .as_array()?
            .iter()
            .filter_map(|item| {
                let name = item.get("name")?.as_str()?;
                let variants = item.get("variants")?.as_array()?;
                let category = item.get("category").and_then(Value::as_str).unwrap_or_default();
                Some((name, category, variants, item.get("fav").and_then(Value::as_bool).unwrap_or(false)))
            })
            .take(MAX_IMPORT)
            .map(|(name, category, variants, fav)| SavedString {
                id: new_id(),
                name: cut(name, MAX_NAME),
                category: cut(category, MAX_CATEGORY),
                variants: variants
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|variant| cut(variant, MAX_VARIANT))
                    .take(MAX_VARIANTS)
                    .collect(),
                fav: Some(fav),
                ..SavedString::default()
            })
            .collect();
        let count = items.len();
        if count == 0 {
            return None;
        }
        self.saved.splice(0..0, items);
        Some(count)
    }
}

// ───────────────────────── o menu rápido ─────────────────────────

/// Uma busca no menu do jogo, pronta para desenhar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickItem {
    pub id: String,
    pub name: String,
    pub icon: SearchIcon,
    /// Mais de uma abre um submenu.
    pub variants: Vec<String>,
}

/// As buscas do menu: as favoritas (ou todas, se não houver nenhuma ou o jogador preferir), até 9.
pub fn menu_items(regex: &Regex) -> Vec<QuickItem> {
    let usable = |saved: &&SavedString| saved.variants.iter().any(|variant| !variant.is_empty());
    let all: Vec<&SavedString> = regex.saved.iter().filter(usable).collect();
    let favs: Vec<&SavedString> = all.iter().copied().filter(|saved| saved.fav == Some(true)).collect();
    let list = if regex.quick.only_favorites && !favs.is_empty() { favs } else { all };
    list.into_iter()
        .take(MENU_ITEMS)
        .map(|saved| QuickItem {
            id: saved.id.clone(),
            name: cut(&saved.name, MAX_MENU_NAME),
            icon: SearchIcon::for_name(&saved.name),
            variants: saved
                .variants
                .iter()
                .filter(|variant| !variant.is_empty())
                .take(MAX_VARIANTS)
                .map(|variant| cut(variant, MAX_VARIANT))
                .collect(),
        })
        .collect()
}

/// Em qual linha o menu abre: na última escolhida, se ela ainda está lá e o jogador pediu para lembrar.
pub fn first_row(items: &[QuickItem], quick: &QuickRegex) -> usize {
    quick
        .last_id
        .as_deref()
        .filter(|_| quick.remember)
        .and_then(|last| items.iter().position(|item| item.id == last))
        .unwrap_or(0)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn saved(id: &str, name: &str, category: &str, variants: &[&str], fav: Option<bool>) -> SavedString {
        SavedString {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            variants: variants.iter().map(|v| (*v).to_owned()).collect(),
            fav,
            ..SavedString::default()
        }
    }

    fn colecao() -> Regex {
        Regex {
            saved: vec![
                saved("a", "Botas", "Vendedor", &["\"boo\""], Some(true)),
                saved("b", "Rascunho", "", &["x"], None),
                saved("c", "Vida", "Vendedor", &["\"life\"", "\"mana\""], Some(true)),
                saved("d", "Vazia", "Ácido", &[], Some(true)),
                saved("e", "Arco", "Armas", &["\"bow\""], Some(true)),
            ],
            ..Regex::default()
        }
    }

    fn ids(regex: &Regex) -> String {
        regex.saved.iter().map(|saved| saved.id.as_str()).collect()
    }

    fn filtro(query: &str, category: &str) -> SavedFilter {
        SavedFilter { query: query.into(), category: category.into() }
    }

    /// Guardar sem repetir: a busca que já está lá não entra de novo; no máximo ganha o lugar no menu rápido.
    #[test]
    fn a_mesma_busca_nao_entra_duas_vezes() {
        let mut regex = colecao();
        assert_eq!(regex.keep("n".into(), "Nova", "Mapas", "\"novo\"", false), Kept::Added);
        assert_eq!(ids(&regex), "nabcde", "a nova entra no começo");
        assert!(Kept::Added.changed() && Kept::Promoted.changed());

        // De novo, sem pedir o menu: nada muda, e a resposta diz com que nome ela está guardada.
        let igual = regex.keep("x".into(), "Outro nome", "Mapas", "\"novo\"", false);
        assert_eq!(igual, Kept::Already("Nova".into()));
        assert!(!igual.changed());
        assert_eq!(ids(&regex), "nabcde");

        // Pedindo o menu, a que já estava ganha o lugar, com o nome que tinha.
        assert_eq!(regex.keep("y".into(), "Outro nome", "Mapas", "\"novo\"", true), Kept::Promoted);
        assert_eq!(ids(&regex), "nabcde");
        assert_eq!((regex.saved[0].name.as_str(), regex.saved[0].is_quick()), ("Nova", true));
        assert_eq!(regex.fav_place("\"novo\""), Some(0));

        // Já no menu: nada muda, peça o que pedir. Vale também para o texto que é uma das variantes da busca.
        for fav in [false, true] {
            let no_menu = regex.keep("z".into(), "Mais um", "Mapas", "\"mana\"", fav);
            assert_eq!(no_menu, Kept::AlreadyQuick);
            assert!(!no_menu.changed());
        }
        assert_eq!(ids(&regex), "nabcde");
    }

    #[test]
    fn o_acesso_rapido_e_as_demais_nao_se_misturam() {
        let regex = colecao();
        let rapido = regex.quick_list(&SavedFilter::default());
        assert_eq!(rapido.iter().map(|(n, s)| (*n, s.id.as_str())).collect::<Vec<_>>(), [(1, "a"), (2, "c"), (3, "e")]);
        let outras = regex.other_list(&SavedFilter::default());
        assert_eq!(outras.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["b", "d"]);
    }

    /// Filtrar a tela não pode mudar o número: ele é a tecla dentro do jogo.
    #[test]
    fn o_numero_nao_muda_com_o_filtro() {
        let regex = colecao();
        assert_eq!(regex.quick_list(&filtro("ARCO", ""))[0].0, 3);
        assert_eq!(regex.quick_list(&filtro("", "Armas"))[0].0, 3);
        assert!(regex.quick_list(&filtro("nada", "")).is_empty());
        // As demais também procuram no conteúdo e na categoria.
        assert_eq!(regex.other_list(&filtro(" X ", ""))[0].id, "b");
        assert_eq!(regex.other_list(&filtro("ácido", ""))[0].id, "d");
    }

    #[test]
    fn as_categorias_saem_em_ordem_e_sem_repetir() {
        assert_eq!(colecao().categories(), ["Ácido", "Armas", "Vendedor"], "acento não manda a palavra para o fim");
    }

    #[test]
    fn subir_e_descer_so_troca_entre_favoritas() {
        let mut regex = colecao();
        regex.move_fav("c", false);
        assert_eq!(ids(&regex), "cbade", "a busca do meio não sai do lugar");
        regex.move_fav("c", false);
        assert_eq!(ids(&regex), "cbade", "já é a primeira");
        regex.move_fav("a", true);
        assert_eq!(ids(&regex), "cbeda");
        regex.move_fav("a", true);
        regex.move_fav("nao-existe", true);
        regex.move_fav("b", true);
        assert_eq!(ids(&regex), "cbeda");
    }

    #[test]
    fn a_estrela_liga_e_desliga() {
        let mut regex = colecao();
        regex.toggle_fav("b");
        assert_eq!(regex.find("b").unwrap().fav, Some(true));
        regex.toggle_fav("b");
        assert_eq!(regex.find("b").unwrap().fav, Some(false));
    }

    /// A estrela da biblioteca se reconhece pelo texto da busca.
    #[test]
    fn a_estrela_da_biblioteca_acha_a_favorita_pelo_texto() {
        let mut regex = colecao();
        assert_eq!(regex.fav_place("\"mana\""), Some(1));
        assert_eq!(regex.fav_place("x"), None, "guardada, mas não favorita");
        regex.unfav_text("\"mana\"");
        assert_eq!(regex.fav_place("\"mana\""), None);
        assert!(regex.find("c").is_some(), "continua guardada");
    }

    #[test]
    fn editar_mantem_a_estrela_e_o_lugar() {
        let mut regex = colecao();
        assert!(regex.commit("c".into(), "  Vida nova ", " Cat ", " um \n\n  dois\r\n"));
        let c = regex.find("c").unwrap();
        assert_eq!((c.name.as_str(), c.category.as_str(), c.fav), ("Vida nova", "Cat", Some(true)));
        assert_eq!(c.variants, ["um", "dois"]);
        assert_eq!(ids(&regex), "abcde");
        assert!(regex.commit("z".into(), "Nova", "", "x"));
        assert_eq!(ids(&regex), "zabcde", "a nova entra no começo");
        assert!(!regex.commit("y".into(), "   ", "", "x"), "sem nome não grava");
        assert_eq!(ids(&regex), "zabcde");
    }

    #[test]
    fn o_que_e_exportado_volta_igual() {
        let mut regex = colecao();
        let texto = regex.export();
        assert!(texto.starts_with("{\"app\":\"guia-do-exilado\",\"kind\":\"regex-collection\""), "{texto}");
        let mut n = 0;
        let mut novo_id = || {
            n += 1;
            format!("novo-{n}")
        };
        assert_eq!(regex.import(&format!("  {texto}\n"), &mut novo_id), Some(5));
        assert_eq!(regex.saved.len(), 10);
        for i in 0..5 {
            let (veio, era) = (&regex.saved[i], &regex.saved[i + 5]);
            assert_eq!((&veio.name, &veio.category, &veio.variants), (&era.name, &era.category, &era.variants));
            assert_eq!(veio.fav == Some(true), era.fav == Some(true));
            assert_ne!(veio.id, era.id, "id novo, para não brigar com a que já existe");
        }
    }

    /// O texto vem de qualquer lugar: nada que não seja uma coleção entra, e o que entra é cortado.
    #[test]
    fn colecao_estranha_nao_entra_e_a_grande_e_cortada() {
        let mut regex = colecao();
        for ruim in [
            "", "{}", "[]", "null", "texto", "{\"kind\":\"map-profile\",\"items\":[]}",
            "{\"kind\":\"regex-collection\"}", "{\"kind\":\"regex-collection\",\"items\":[]}",
            "{\"kind\":\"regex-collection\",\"items\":[1,null,{\"name\":1,\"variants\":[]},{\"name\":\"x\"}]}",
        ] {
            assert_eq!(regex.import(ruim, String::new), None, "{ruim}");
        }
        assert_eq!(ids(&regex), "abcde", "nada mudou");

        // Só a primeira precisa ser grande: é a que o teste confere campo a campo; as outras só fazem a coleção passar do
        // limite de strings. Com as 400 grandes, eram 22 MB de texto e 80 MB de memória (medido no Windows em 10/12/2026).
        let variantes: Vec<String> = (0..30).map(|_| "ç".repeat(900)).collect();
        let mut itens = vec![json!({ "name": "p", "variants": ["v"] }); 400];
        itens[0] = json!({ "name": "n".repeat(200), "category": "c".repeat(200), "variants": variantes, "fav": 1 });
        let grande = json!({ "kind": "regex-collection", "items": itens }).to_string();
        assert_eq!(regex.import(&grande, || "i".into()), Some(MAX_IMPORT));
        let veio = &regex.saved[0];
        assert_eq!((veio.name.len(), veio.category.len()), (MAX_NAME, MAX_CATEGORY));
        assert_eq!((veio.variants.len(), veio.variants[0].chars().count()), (MAX_VARIANTS, MAX_VARIANT));
        assert_eq!(veio.fav, Some(false), "só `true` é favorita");
    }

    // ── o menu ──

    #[test]
    fn o_menu_mostra_as_favoritas_na_ordem() {
        let mut regex = colecao();
        let nomes = |regex: &Regex| menu_items(regex).into_iter().map(|item| item.name).collect::<Vec<_>>();
        assert_eq!(nomes(&regex), ["Botas", "Vida", "Arco"], "a vazia não aparece");
        regex.quick.only_favorites = false;
        assert_eq!(nomes(&regex), ["Botas", "Rascunho", "Vida", "Arco"]);
        // Sem favorita nenhuma, todas: um menu vazio não serve para nada.
        regex.quick.only_favorites = true;
        for item in &mut regex.saved {
            item.fav = None;
        }
        assert_eq!(nomes(&regex).len(), 4);
        assert!(menu_items(&Regex::default()).is_empty());
    }

    #[test]
    fn o_menu_corta_em_nove_e_limpa_as_variacoes() {
        let muitas = (0..15).map(|n| saved(&n.to_string(), &"x".repeat(100), "", &["", "a"], Some(true)));
        let regex = Regex { saved: muitas.collect(), ..Regex::default() };
        let itens = menu_items(&regex);
        assert_eq!(itens.len(), MENU_ITEMS);
        assert_eq!(itens[0].name.len(), MAX_MENU_NAME);
        assert_eq!(itens[0].variants, ["a"], "variação vazia não vira linha do submenu");
    }

    #[test]
    fn o_menu_abre_na_ultima_escolhida() {
        let mut regex = colecao();
        let itens = menu_items(&regex);
        assert_eq!(first_row(&itens, &regex.quick), 0);
        regex.quick.last_id = Some("e".into());
        assert_eq!(first_row(&itens, &regex.quick), 2);
        regex.quick.remember = false;
        assert_eq!(first_row(&itens, &regex.quick), 0);
        regex.quick = QuickRegex { last_id: Some("apagada".into()), ..QuickRegex::default() };
        assert_eq!(first_row(&itens, &regex.quick), 0);
    }

    #[test]
    fn o_tamanho_e_contado_como_o_campo_do_jogo_conta() {
        assert_eq!(search_len("\"s: boo\""), 8);
        assert_eq!(search_len("ção"), 3);
    }
}
