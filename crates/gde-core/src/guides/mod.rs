//! A biblioteca de guias da aba Guias. Porte de `core/guides/*.ts` e das regras de `pages/guides`.
//!
//! **O conteúdo saiu do código:** cada guia é um par de arquivos em `assets/data/guias/` (`<id>.pt-BR.json` e
//! `<id>.en.json`, com a mesma estrutura), embutido no binário com `include_str!`. Guia novo: escreva os dois
//! arquivos e ponha o id em [`GUIDE_FILES`]; os testes conferem o resto.
//!
//! **Os nomes do jogo dentro do texto** seguem o idioma do jogo, não o da interface (regra do `CLAUDE.md`). O texto do
//! guia é do app e segue a interface; o nome do jogo vai marcado e é trocado na hora de mostrar ([`prepare`]):
//!
//! - `{name:Orb of Transmutation}` — nome oficial em inglês de moeda, base, único, área…, que sai pelo
//!   [`GameView::game_name`] (o português oficial do PoE2DB, de `names-pt.json`, com o jogo em português);
//! - `{game:waystones}` — termo do jogo da tabela `GAME_WORDS` (`i18n.rs`);
//! - `{mod:...}` — frase inteira de `textos-do-jogo.tsv`.
//!
//! Os modificadores dos cartões de item ([`ItemCard::mods`]) e da oficina são a frase oficial em inglês, com os
//! números, e saem no idioma do jogo por [`mod_line`], que acha o molde em `modificadores.tsv`.
//!
//! As frases em português foram escritas sem artigo antes do nome marcado: "a Orb" e "o Orbe" não podem depender do
//! idioma do jogo.

pub mod workshop;

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::config::GameNames;
use crate::data::GameView;
use crate::i18n::UiLang;
use crate::maps::profiles::fold;
use crate::regex_tools::game_mods;

// ─────────────────────────────── o modelo ───────────────────────────────

/// Assunto do guia (os filtros da biblioteca).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Campanha,
    Endgame,
    Farm,
    Crafting,
    Economia,
}

impl Category {
    pub const ALL: [Self; 5] = [Self::Campanha, Self::Endgame, Self::Farm, Self::Crafting, Self::Economia];

    /// A chave do nome no dicionário (`guides.cat.*`, as mesmas do app em Electron).
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Campanha => "guides.cat.campanha",
            Self::Endgame => "guides.cat.endgame",
            Self::Farm => "guides.cat.farm",
            Self::Crafting => "guides.cat.crafting",
            Self::Economia => "guides.cat.economia",
        }
    }
}

/// Para quem o guia foi escrito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Iniciante,
    Intermediario,
    Avancado,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Iniciante, Self::Intermediario, Self::Avancado];

    /// A chave do nome no dicionário (`guides.lvl.*`).
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Iniciante => "guides.lvl.iniciante",
            Self::Intermediario => "guides.lvl.intermediario",
            Self::Avancado => "guides.lvl.avancado",
        }
    }

    /// A explicação, que aparece ao passar o mouse.
    pub const fn about_key(self) -> &'static str {
        match self {
            Self::Iniciante => "guides.lvl.iniciante.d",
            Self::Intermediario => "guides.lvl.intermediario.d",
            Self::Avancado => "guides.lvl.avancado.d",
        }
    }

    /// Quantos dos três tracinhos acendem.
    pub const fn bars(self) -> usize {
        match self {
            Self::Iniciante => 1,
            Self::Intermediario => 2,
            Self::Avancado => 3,
        }
    }
}

/// Raridade de um item, só para o desenho (cor e nome no idioma do jogo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

impl Rarity {
    /// A chave do nome em [`GameView::term`], no idioma do jogo.
    pub const fn term_key(self) -> &'static str {
        match self {
            Self::Normal => "rarity.normal",
            Self::Magic => "rarity.magic",
            Self::Rare => "rarity.rare",
            Self::Unique => "rarity.unique",
        }
    }
}

/// Tom de um aviso no meio do texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CalloutKind {
    Good,
    Bad,
    Info,
    Warn,
}

/// Cartão de item ilustrativo: só texto e a cor da raridade, nunca arte do jogo.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ItemCard {
    /// Nome oficial da base, em inglês.
    pub name: String,
    pub rarity: Rarity,
    /// Frases oficiais em inglês, com os números (ver [`mod_line`]).
    pub mods: Vec<String>,
    /// O que aparece quando não há modificadores.
    #[serde(default)]
    pub empty: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RarityRow {
    pub cls: Rarity,
    pub desc: String,
}

/// Uma moeda explicada.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CurrencyRow {
    /// Nome oficial em inglês, de onde sai o ícone. Vazio: sem ícone.
    pub cur: String,
    /// O que aparece como título: um nome marcado (`{name:...}`) ou um texto do guia.
    pub name: String,
    pub desc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// Uma das camadas do quadro "as três camadas" (era um SVG com o texto em português dentro).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Layer {
    pub title: String,
    pub text: String,
}

/// Uma barra do gráfico de dano por base (era um SVG com o texto em português dentro).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Bar {
    /// Nome oficial da base, em inglês.
    pub base: String,
    pub level: u32,
    pub value: u32,
    /// Vale a troca (barra acesa).
    #[serde(default)]
    pub hot: bool,
}

/// Um bloco de um capítulo.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Block {
    /// Parágrafo; `**assim**` é negrito.
    P { text: String },
    Rarity { items: Vec<RarityRow> },
    Cur { items: Vec<CurrencyRow> },
    /// Antes, a moeda e depois.
    Flow {
        before: ItemCard,
        /// Nome oficial em inglês da moeda usada.
        cur: String,
        after: ItemCard,
        note: String,
    },
    Callout { kind: CalloutKind, text: String },
    Table { head: Vec<String>, rows: Vec<Vec<String>> },
    /// Ilustração de dentro do app (`assets/guias/`).
    Image {
        src: String,
        alt: String,
        #[serde(default)]
        caption: Option<String>,
    },
    /// Uma busca para copiar.
    Code {
        label: String,
        pattern: String,
        #[serde(default)]
        note: Option<String>,
    },
    /// A árvore de decisão do craft básico.
    Tree,
    /// A oficina: o simulador de craft.
    Workshop,
    Links { items: Vec<Link> },
    /// As três camadas da sobrevivência.
    Layers { title: String, items: Vec<Layer>, foot: String },
    /// Gráfico de barras de dano por base.
    Bars {
        title: String,
        items: Vec<Bar>,
        /// Legenda da barra acesa e da apagada.
        hot: String,
        cold: String,
        caption: String,
    },
    /// O baú antes e depois de uma busca.
    Stash {
        title: String,
        before: String,
        after: String,
        pattern: String,
        caption: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub intro: Option<String>,
    pub blocks: Vec<Block>,
}

/// Um guia, num idioma da interface.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    pub id: String,
    pub title: String,
    pub category: Category,
    pub level: Level,
    pub desc: String,
    pub read_min: u32,
    /// Capa da biblioteca, caminho em `assets/` (ex.: `guias/craft-basico.webp`).
    #[serde(default)]
    pub cover: Option<String>,
    pub chapters: Vec<Chapter>,
}

// ─────────────────────────────── os arquivos ───────────────────────────────

/// Os guias da biblioteca, na ordem em que aparecem: `(id, português, inglês)`.
const GUIDE_FILES: &[GuideSource] = &[
    (
        "defesas-resistencias",
        include_str!("../../../../assets/data/guias/defesas-resistencias.pt-BR.json"),
        include_str!("../../../../assets/data/guias/defesas-resistencias.en.json"),
    ),
    (
        "equipamentos-campanha",
        include_str!("../../../../assets/data/guias/equipamentos-campanha.pt-BR.json"),
        include_str!("../../../../assets/data/guias/equipamentos-campanha.en.json"),
    ),
    (
        "regex-no-poe2",
        include_str!("../../../../assets/data/guias/regex-no-poe2.pt-BR.json"),
        include_str!("../../../../assets/data/guias/regex-no-poe2.en.json"),
    ),
    (
        "craft-basico",
        include_str!("../../../../assets/data/guias/craft-basico.pt-BR.json"),
        include_str!("../../../../assets/data/guias/craft-basico.en.json"),
    ),
];

/// Os guias no idioma da interface, lidos uma vez. Arquivo que não abre fica de fora, em vez de derrubar a aba —
/// e o teste `todos_os_guias_abrem_nos_dois_idiomas` não deixa isso chegar a ser publicado.
pub fn library(lang: UiLang) -> &'static [Guide] {
    static PT: OnceLock<Vec<Guide>> = OnceLock::new();
    static EN: OnceLock<Vec<Guide>> = OnceLock::new();
    match lang {
        UiLang::PtBr => PT.get_or_init(|| read_all(|file| file.1)),
        UiLang::En => EN.get_or_init(|| read_all(|file| file.2)),
    }
}

/// Um par de arquivos de guia: `(id, português, inglês)`.
type GuideSource = (&'static str, &'static str, &'static str);

fn read_all(pick: fn(&GuideSource) -> &'static str) -> Vec<Guide> {
    GUIDE_FILES.iter().filter_map(|file| serde_json::from_str(pick(file)).ok()).collect()
}

/// Um guia pelo id.
pub fn guide(lang: UiLang, id: &str) -> Option<&'static Guide> {
    library(lang).iter().find(|guide| guide.id == id)
}

// ─────────────────────────────── o texto ───────────────────────────────

const NAME_OPEN: &str = "{name:";

/// O texto de um guia pronto para a tela: os nomes marcados no idioma do jogo e as outras marcas trocadas.
pub fn prepare(text: &str, view: &GameView<'_>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(NAME_OPEN) {
        out.push_str(&rest[..start]);
        let after = &rest[start + NAME_OPEN.len()..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        out.push_str(&view.game_name(&after[..end], None));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    view.localize(&out)
}

/// Os nomes marcados com `{name:...}` num texto, para os testes.
pub fn marked_names(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(NAME_OPEN) {
        let after = &rest[start + NAME_OPEN.len()..];
        let Some(end) = after.find('}') else { break };
        out.push(&after[..end]);
        rest = &after[end + 1..];
    }
    out
}

/// Um pedaço de parágrafo: o texto e se é negrito.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub bold: bool,
}

/// Divide `texto **negrito** texto` em pedaços, como o app em Electron (sem HTML).
pub fn segments(text: &str) -> Vec<Segment> {
    text.split("**")
        .enumerate()
        .filter(|(_, part)| !part.is_empty())
        .map(|(i, part)| Segment { text: part.to_owned(), bold: i % 2 == 1 })
        .collect()
}

/// A frase oficial de um modificador no idioma do jogo, com os números de quem a escreveu.
///
/// A frase em inglês vira molde (`+35 to maximum Life` → `+# to maximum Life`), o molde é procurado em
/// `modificadores.tsv` e os números voltam, na mesma ordem, no molde em português. Frase que a tabela não tem sai
/// como está — o teste `todo_modificador_dos_guias_tem_molde` não deixa isso acontecer com os dados.
pub fn mod_line(en: &str, names: GameNames) -> String {
    if names == GameNames::En {
        return en.to_owned();
    }
    let (mold, numbers) = mold_of(en);
    match game_mods().iter().find(|line| line.en == mold) {
        Some(line) => fill(line.pt, &numbers),
        None => en.to_owned(),
    }
}

/// O molde da frase e os números tirados dela.
pub fn mold_of(en: &str) -> (String, Vec<String>) {
    let mut mold = String::with_capacity(en.len());
    let mut numbers = Vec::new();
    let mut chars = en.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut number = String::from(c);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_digit() || next == '.' {
                    number.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            numbers.push(number);
            mold.push('#');
        } else {
            mold.push(c);
        }
    }
    (mold, numbers)
}

/// Tem molde em `modificadores.tsv`?
pub fn has_mold(en: &str) -> bool {
    let (mold, _) = mold_of(en);
    game_mods().iter().any(|line| line.en == mold)
}

pub(crate) fn fill(mold: &str, numbers: &[String]) -> String {
    let mut out = String::with_capacity(mold.len() + 8);
    let mut numbers = numbers.iter();
    for c in mold.chars() {
        match (c, c == '#') {
            (_, true) => match numbers.next() {
                Some(number) => out.push_str(number),
                None => out.push('#'),
            },
            (c, false) => out.push(c),
        }
    }
    out
}

/// Todo o texto de um bloco, para a busca.
fn block_text(block: &Block) -> Vec<&str> {
    match block {
        Block::P { text } | Block::Callout { text, .. } => vec![text],
        Block::Rarity { items } => items.iter().map(|item| item.desc.as_str()).collect(),
        Block::Cur { items } => items.iter().flat_map(|item| [item.name.as_str(), &item.desc]).collect(),
        Block::Flow { before, cur, after, note } => vec![note, cur, &before.name, &after.name],
        Block::Table { head, rows } => {
            head.iter().chain(rows.iter().flatten()).map(String::as_str).collect()
        }
        Block::Code { label, pattern, note } => {
            vec![label, pattern, note.as_deref().unwrap_or_default()]
        }
        Block::Image { alt, caption, .. } => vec![alt, caption.as_deref().unwrap_or_default()],
        Block::Layers { title, items, foot } => std::iter::once(title.as_str())
            .chain(items.iter().flat_map(|item| [item.title.as_str(), &item.text]))
            .chain(std::iter::once(foot.as_str()))
            .collect(),
        Block::Bars { title, items, caption, .. } => std::iter::once(title.as_str())
            .chain(items.iter().map(|bar| bar.base.as_str()))
            .chain(std::iter::once(caption.as_str()))
            .collect(),
        Block::Stash { title, before, after, caption, .. } => vec![title, before, after, caption],
        Block::Tree | Block::Workshop | Block::Links { .. } => Vec::new(),
    }
}

/// O texto pesquisável de um guia: título, descrição, capítulos e conteúdo, em minúsculas e sem acento.
///
/// Leva os nomes do jogo nos dois idiomas: quem joga em português procura "Orbe", quem joga em inglês procura "Orb".
pub fn search_text(guide: &Guide, view: &GameView<'_>) -> String {
    let mut parts: Vec<&str> = vec![&guide.title, &guide.desc];
    for chapter in &guide.chapters {
        parts.push(&chapter.title);
        parts.push(chapter.intro.as_deref().unwrap_or_default());
        for block in &chapter.blocks {
            parts.extend(block_text(block));
        }
    }
    let raw = parts.join(" ");
    let english = raw.replace(NAME_OPEN, "");
    fold(&format!("{english} {}", prepare(&raw, view)))
}

// ─────────────────────────────── a estante do leitor ───────────────────────────────

/// O que o leitor guarda: favoritos, ler mais tarde, histórico, lidos e o capítulo em que parou.
///
/// No app em Electron isto mora no `localStorage` do navegador embutido (`gde.guides.v1` e `v2`), onde o porte não
/// alcança: aqui é o arquivo `guias.json`, ao lado do `config.json`. O formato é o mesmo dos dois registros de lá.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub fav: Vec<String>,
    pub later: Vec<String>,
    /// Do mais recente para o mais antigo, no máximo [`RECENT_MAX`].
    pub recent: Vec<String>,
    pub done: Vec<String>,
    /// Capítulo em que o jogador parou, por guia.
    pub progress: HashMap<String, usize>,
}

/// Quantos guias o histórico guarda, como no app em Electron.
pub const RECENT_MAX: usize = 20;

/// Uma das duas listas que o jogador marca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Fav,
    Later,
}

impl Shelf {
    /// Lê o arquivo sem recusar: o que não for lista de textos vira lista vazia.
    pub fn from_json(value: &serde_json::Value) -> Self {
        let list = |key: &str| -> Vec<String> {
            value[key]
                .as_array()
                .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect())
                .unwrap_or_default()
        };
        let progress = value["progress"]
            .as_object()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|(id, chapter)| Some((id.clone(), usize::try_from(chapter.as_u64()?).ok()?)))
                    .collect()
            })
            .unwrap_or_default();
        let mut recent = list("recent");
        recent.truncate(RECENT_MAX);
        Self { fav: list("fav"), later: list("later"), recent, done: list("done"), progress }
    }

    fn list(&self, mark: Mark) -> &Vec<String> {
        match mark {
            Mark::Fav => &self.fav,
            Mark::Later => &self.later,
        }
    }

    pub fn has(&self, mark: Mark, id: &str) -> bool {
        self.list(mark).iter().any(|item| item == id)
    }

    /// Marca ou desmarca.
    pub fn toggle(&mut self, mark: Mark, id: &str) {
        let list = match mark {
            Mark::Fav => &mut self.fav,
            Mark::Later => &mut self.later,
        };
        if let Some(at) = list.iter().position(|item| item == id) {
            list.remove(at);
        } else {
            list.push(id.to_owned());
        }
    }

    /// Abriu o guia: vai para o começo do histórico, e devolve o capítulo em que o jogador parou.
    pub fn open(&mut self, guide: &Guide) -> usize {
        self.recent.retain(|item| item != &guide.id);
        self.recent.insert(0, guide.id.clone());
        self.recent.truncate(RECENT_MAX);
        self.chapter(guide)
    }

    /// O capítulo guardado, preso ao tamanho do guia (um guia pode ter perdido capítulos).
    pub fn chapter(&self, guide: &Guide) -> usize {
        let last = guide.chapters.len().saturating_sub(1);
        self.progress.get(&guide.id).copied().unwrap_or(0).min(last)
    }

    /// Foi para um capítulo. Chegar ao último conta como lido.
    pub fn go(&mut self, guide: &Guide, chapter: usize) {
        self.progress.insert(guide.id.clone(), chapter);
        if chapter + 1 >= guide.chapters.len() && !self.is_done(&guide.id) {
            self.done.push(guide.id.clone());
        }
    }

    pub fn is_done(&self, id: &str) -> bool {
        self.done.iter().any(|item| item == id)
    }

    /// Há capítulo guardado além do primeiro e o guia não foi lido até o fim: o selo "Continuar".
    pub fn started(&self, id: &str) -> bool {
        self.progress.get(id).is_some_and(|chapter| *chapter > 0) && !self.is_done(id)
    }

    pub fn count(&self, view: ShelfView) -> usize {
        match view {
            ShelfView::All => 0,
            ShelfView::Fav => self.fav.len(),
            ShelfView::Later => self.later.len(),
            ShelfView::Recent => self.recent.len(),
        }
    }
}

// ─────────────────────────────── os filtros ───────────────────────────────

/// Que parte da estante a biblioteca mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShelfView {
    #[default]
    All,
    Fav,
    Later,
    Recent,
}

impl ShelfView {
    pub const MINE: [Self; 3] = [Self::Fav, Self::Later, Self::Recent];

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::All => "guides.cat.all",
            Self::Fav => "guides.view.fav",
            Self::Later => "guides.view.later",
            Self::Recent => "guides.view.recent",
        }
    }
}

/// Os filtros da biblioteca.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub query: String,
    pub category: Option<Category>,
    pub level: Option<Level>,
    pub view: ShelfView,
}

impl Filter {
    /// Há algum filtro ligado (o botão "Limpar filtros" aparece).
    pub fn any(&self) -> bool {
        !self.query.trim().is_empty() || self.category.is_some() || self.level.is_some() || self.view != ShelfView::All
    }

    /// Clicar de novo na mesma dificuldade desliga.
    pub fn toggle_level(&mut self, level: Level) {
        self.level = (self.level != Some(level)).then_some(level);
    }

    /// Clicar de novo na mesma parte da estante volta para todos.
    pub fn toggle_view(&mut self, view: ShelfView) {
        self.view = if self.view == view { ShelfView::All } else { view };
    }
}

/// Os guias que passam pelos filtros. `index` é o texto pesquisável de cada um ([`search_text`]), na mesma ordem.
///
/// Cada palavra da busca tem de aparecer em algum lugar do guia. No histórico, a ordem é a do mais recente.
pub fn filtered<'g>(guides: &'g [Guide], index: &[String], shelf: &Shelf, filter: &Filter) -> Vec<&'g Guide> {
    let query = fold(filter.query.trim());
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut list: Vec<&Guide> = guides
        .iter()
        .enumerate()
        .filter(|(_, guide)| filter.category.is_none_or(|category| guide.category == category))
        .filter(|(_, guide)| filter.level.is_none_or(|level| guide.level == level))
        .filter(|(_, guide)| match filter.view {
            ShelfView::All => true,
            ShelfView::Fav => shelf.has(Mark::Fav, &guide.id),
            ShelfView::Later => shelf.has(Mark::Later, &guide.id),
            ShelfView::Recent => shelf.recent.contains(&guide.id),
        })
        .filter(|(i, _)| {
            let text = index.get(*i).map_or("", String::as_str);
            words.iter().all(|word| text.contains(word))
        })
        .map(|(_, guide)| guide)
        .collect();
    if filter.view == ShelfView::Recent {
        list.sort_by_key(|guide| shelf.recent.iter().position(|id| id == &guide.id));
    }
    list
}

/// Quanto cada coluna de uma tabela ocupa, em partes. Porte do `cols()` do app em Electron: com mais de duas colunas a
/// primeira é estreita (o nível, por exemplo); com duas, a proporção segue o tamanho do texto.
pub fn column_weights(head: usize, rows: &[Vec<String>]) -> Vec<u16> {
    if head > 2 {
        return std::iter::once(9).chain(std::iter::repeat_n(20, head - 1)).collect();
    }
    if head < 2 {
        return vec![1; head];
    }
    let average = |column: usize| {
        let total: usize = rows.iter().map(|row| row.get(column).map_or(0, |cell| cell.chars().count())).sum();
        total.max(1) as f32 / rows.len().max(1) as f32
    };
    if average(1) > average(0) * 2.0 {
        vec![10, 24]
    } else {
        vec![16, 10]
    }
}

/// Os ids dos capítulos repetidos num guia (para os testes).
pub fn repeated_chapters(guide: &Guide) -> Vec<&str> {
    let mut seen = HashSet::new();
    guide.chapters.iter().map(|chapter| chapter.id.as_str()).filter(|id| !seen.insert(*id)).collect()
}

#[cfg(test)]
mod testes;
