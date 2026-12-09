//! Catálogo de builds de criadores (`builds.json`). Porte de `builds.service.ts`.
//!
//! O app não monta build: ele mostra o que o criador publicou e leva ao conteúdo dele.
//!
//! **Fora do porte, por decisão de 30/11/2026:** os links de perfil dos criadores (Twitch, YouTube,
//! Mobalytics, Maxroll). Cada criador fica só com `id` e `name`; os campos de endereço do arquivo
//! são simplesmente ignorados na leitura, então não entram no binário. Os links da *build* ficam:
//! são o guia dela, que continua.

use serde::Deserialize;

use crate::data::UiLang;

/// Para que a build serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    LeagueStart,
    Endgame,
}

/// Em que pé está a build nesta liga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Current,
    Waiting,
    Old,
}

/// Que tipo de conteúdo o link abre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Mobalytics,
    Maxroll,
    Video,
    Pob,
}

/// Um guia ou atalho do criador para a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildLink {
    pub kind: LinkKind,
    pub label: String,
    pub label_en: Option<String>,
    pub url: String,
}

/// Criador, só com o que o porte usa.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Creator {
    pub id: String,
    pub name: String,
}

/// Uma build do catálogo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Build {
    pub id: String,
    pub name: String,
    /// Classe e ascendência: nomes oficiais em inglês, como no jogo.
    pub class: String,
    pub ascendancy: String,
    pub skill: String,
    pub summary: String,
    pub summary_en: Option<String>,
    pub purposes: Vec<Purpose>,
    /// Idiomas dos guias do criador para esta build.
    pub languages: Vec<UiLang>,
    pub creator: String,
    /// Imagem de dentro do app (ex.: `builds/lich.webp`). Vazio = arte padrão.
    pub image: String,
    pub status: Option<Status>,
    pub league: Option<String>,
    pub playstyle: Option<String>,
    pub damage: Option<String>,
    pub investment: Option<String>,
    pub difficulty: Option<String>,
    pub difficulty_en: Option<String>,
    pub links: Vec<BuildLink>,
}

/// O catálogo inteiro, já conferido.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub creators: Vec<Creator>,
    pub builds: Vec<Build>,
}

const CATALOG: &str = include_str!("../../../assets/data/builds.json");

/// No máximo oito links por build, como no app em Electron.
const MAX_LINKS: usize = 8;

impl Catalog {
    /// Lê o catálogo embutido. Arquivo quebrado devolve catálogo vazio — é o que o app em Electron faz, e
    /// a aba Builds simplesmente fica sem nada em vez de derrubar o app.
    pub fn load() -> Self {
        serde_json::from_str::<RawCatalog>(CATALOG)
            .map(Self::from)
            .unwrap_or_default()
    }

    /// Criador de uma build.
    pub fn creator(&self, id: &str) -> Option<&Creator> {
        self.creators.iter().find(|criador| criador.id == id)
    }

    /// O catálogo no idioma da interface: resumo, dificuldade e rótulo dos links vêm dos campos
    /// `*En` quando existem.
    pub fn in_lang(&self, lang: UiLang) -> Vec<Build> {
        if lang != UiLang::En {
            return self.builds.clone();
        }
        self.builds
            .iter()
            .map(|build| {
                let mut out = build.clone();
                if let Some(resumo) = &build.summary_en {
                    out.summary = resumo.clone();
                }
                if build.difficulty_en.is_some() {
                    out.difficulty = build.difficulty_en.clone();
                }
                for link in &mut out.links {
                    if let Some(rotulo) = &link.label_en {
                        link.label = rotulo.clone();
                    }
                }
                out
            })
            .collect()
    }
}

// ─────────────────────────── leitura e conferência ───────────────────────────

/// O arquivo é do próprio app, mas a conferência protege contra erro de digitação: texto é cortado
/// no tamanho, endereço só `https`, imagem só caminho de dentro do app.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawCatalog {
    creators: Vec<RawCreator>,
    builds: Vec<RawBuild>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawCreator {
    id: String,
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawBuild {
    id: String,
    name: String,
    class: String,
    ascendancy: String,
    skill: String,
    summary: String,
    summary_en: String,
    purposes: Vec<String>,
    languages: Vec<String>,
    creator: String,
    image: String,
    status: String,
    league: String,
    playstyle: String,
    damage: String,
    investment: String,
    difficulty: String,
    difficulty_en: String,
    links: Vec<RawLink>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawLink {
    #[serde(rename = "type")]
    kind: String,
    label: String,
    label_en: String,
    url: String,
}

/// Texto limpo: sem caracteres de controle, sem espaço nas pontas, cortado no tamanho.
///
/// O corte conta letras, não bytes — o app em Electron conta unidades UTF-16. Dá no mesmo para texto
/// latino; a diferença só apareceria em emoji, que não existe neste arquivo.
fn text(value: &str, max: usize) -> String {
    let limpo: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    limpo.trim().chars().take(max).collect()
}

/// Vazio vira "não tem".
fn optional(value: &str, max: usize) -> Option<String> {
    let texto = text(value, max);
    (!texto.is_empty()).then_some(texto)
}

/// Só endereço `https` sem espaço: é o único que o app abre. Letra com acento vira `%C3%A7`, como o navegador
/// escreve, porque quem abre o link (`gde_platform::system::open_url`) só aceita ASCII; e o que ele recusa (aspas,
/// `<`, `>`, `{`, `}`, `|`, `\`, crase) é descartado já aqui, para a tela não mostrar link que não abre.
fn url(value: &str) -> String {
    let texto = text(value, 400);
    if !texto.starts_with("https://") || texto.len() <= 8 || texto.chars().any(char::is_whitespace) {
        return String::new();
    }
    let recusado = |c: char| c.is_ascii_control() || matches!(c, '"' | '\\' | '<' | '>' | '`' | '{' | '}' | '|');
    if texto.chars().any(recusado) {
        return String::new();
    }
    let mut saida = String::with_capacity(texto.len());
    for letra in texto.chars() {
        if letra.is_ascii() {
            saida.push(letra);
        } else {
            let mut bytes = [0; 4];
            for byte in letra.encode_utf8(&mut bytes).bytes() {
                saida.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    saida
}

/// Imagem só de dentro do app (caminho relativo), nunca de endereço externo.
fn image(value: &str) -> String {
    let texto = text(value, 120);
    let aceito = !texto.is_empty()
        && !texto.contains("..")
        && texto
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.' || c == '/');
    if aceito {
        texto
    } else {
        String::new()
    }
}

impl From<RawCatalog> for Catalog {
    fn from(raw: RawCatalog) -> Self {
        let creators = raw
            .creators
            .into_iter()
            .map(|criador| Creator {
                id: text(&criador.id, 40),
                name: text(&criador.name, 60),
            })
            .collect();

        let builds = raw
            .builds
            .into_iter()
            .map(|build| Build {
                id: text(&build.id, 60),
                name: text(&build.name, 80),
                class: text(&build.class, 40),
                ascendancy: text(&build.ascendancy, 60),
                skill: text(&build.skill, 80),
                summary: text(&build.summary, 240),
                summary_en: optional(&build.summary_en, 240),
                purposes: build
                    .purposes
                    .iter()
                    .filter_map(|item| match item.as_str() {
                        "league-start" => Some(Purpose::LeagueStart),
                        "endgame" => Some(Purpose::Endgame),
                        _ => None,
                    })
                    .collect(),
                languages: build
                    .languages
                    .iter()
                    .filter_map(|item| match item.as_str() {
                        "pt-BR" => Some(UiLang::PtBr),
                        "en" => Some(UiLang::En),
                        _ => None,
                    })
                    .collect(),
                creator: text(&build.creator, 40),
                image: image(&build.image),
                status: match build.status.as_str() {
                    "current" => Some(Status::Current),
                    "waiting" => Some(Status::Waiting),
                    "old" => Some(Status::Old),
                    _ => None,
                },
                league: optional(&build.league, 60),
                playstyle: optional(&build.playstyle, 60),
                damage: optional(&build.damage, 60),
                investment: optional(&build.investment, 60),
                difficulty: optional(&build.difficulty, 60),
                difficulty_en: optional(&build.difficulty_en, 60),
                links: build
                    .links
                    .iter()
                    .filter_map(|link| {
                        let kind = match link.kind.as_str() {
                            "mobalytics" => LinkKind::Mobalytics,
                            "maxroll" => LinkKind::Maxroll,
                            "video" => LinkKind::Video,
                            "pob" => LinkKind::Pob,
                            _ => return None,
                        };
                        let url = url(&link.url);
                        (!url.is_empty()).then(|| BuildLink {
                            kind,
                            label: text(&link.label, 60),
                            label_en: optional(&link.label_en, 60),
                            url,
                        })
                    })
                    .take(MAX_LINKS)
                    .collect(),
            })
            // Build sem id ou sem nome não entra.
            .filter(|build| !build.id.is_empty() && !build.name.is_empty())
            .collect();

        Self { creators, builds }
    }
}

// ─────────────────────────── os filtros da aba ───────────────────────────

impl Purpose {
    pub const ALL: [Self; 2] = [Self::LeagueStart, Self::Endgame];

    /// A chave do nome no dicionário (`builds.p.*`, as do app em Electron).
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::LeagueStart => "builds.p.league-start",
            Self::Endgame => "builds.p.endgame",
        }
    }
}

impl Status {
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Current => "builds.s.current",
            Self::Waiting => "builds.s.waiting",
            Self::Old => "builds.s.old",
        }
    }
}

impl LinkKind {
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Mobalytics => "builds.t.mobalytics",
            Self::Maxroll => "builds.t.maxroll",
            Self::Video => "builds.t.video",
            Self::Pob => "builds.t.pob",
        }
    }
}

/// O idioma de um guia de build, pela chave do dicionário (`builds.l.*`).
pub const fn lang_key(lang: UiLang) -> &'static str {
    match lang {
        UiLang::PtBr => "builds.l.pt-BR",
        UiLang::En => "builds.l.en",
    }
}

/// Os filtros da aba Builds. Porte dos `signal` de `builds.component.ts`.
///
/// "Favoritas", "Todas" e cada classe formam uma escolha só: escolher uma desfaz a outra, como lá.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildFilter {
    pub query: String,
    pub class: Option<String>,
    pub ascendancy: Option<String>,
    pub purpose: Option<Purpose>,
    pub lang: Option<UiLang>,
    pub only_favs: bool,
}

impl BuildFilter {
    /// Há algum filtro ligado (o botão "Limpar filtros" aparece).
    pub fn any(&self) -> bool {
        !self.query.trim().is_empty()
            || self.class.is_some()
            || self.ascendancy.is_some()
            || self.purpose.is_some()
            || self.lang.is_some()
            || self.only_favs
    }

    /// Favoritas liga e desliga; a classe escolhida sai.
    pub fn toggle_favs(&mut self) {
        self.only_favs = !self.only_favs;
        self.class = None;
        self.ascendancy = None;
    }

    /// Uma classe (ou `None`, "Todas"); clicar de novo na mesma volta para todas. Favoritas sai.
    pub fn set_class(&mut self, class: Option<&str>) {
        self.only_favs = false;
        self.class = match class {
            Some(class) if self.class.as_deref() != Some(class) => Some(class.to_owned()),
            _ => None,
        };
        self.ascendancy = None;
    }

    pub fn toggle_ascendancy(&mut self, ascendancy: &str) {
        self.ascendancy = (self.ascendancy.as_deref() != Some(ascendancy)).then(|| ascendancy.to_owned());
    }

    pub fn toggle_purpose(&mut self, purpose: Purpose) {
        self.purpose = (self.purpose != Some(purpose)).then_some(purpose);
    }

    pub fn toggle_lang(&mut self, lang: UiLang) {
        self.lang = (self.lang != Some(lang)).then_some(lang);
    }
}

impl Catalog {
    /// As classes que existem no catálogo, em ordem (sem botão vazio).
    pub fn classes(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.builds.iter().map(|build| build.class.as_str()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// As ascendências da classe escolhida. Só aparecem quando há mais de uma, como no app em Electron.
    pub fn ascendancies(&self, class: Option<&str>) -> Vec<&str> {
        let Some(class) = class else { return Vec::new() };
        let mut out: Vec<&str> = self
            .builds
            .iter()
            .filter(|build| build.class == class && !build.ascendancy.is_empty())
            .map(|build| build.ascendancy.as_str())
            .collect();
        out.sort_unstable();
        out.dedup();
        if out.len() > 1 { out } else { Vec::new() }
    }
}

/// As builds que passam pelos filtros. A busca olha nome, classe, ascendência, habilidade, resumo e criador, sem
/// acento e sem caixa; cada palavra tem de aparecer.
pub fn filtered<'b>(catalog: &Catalog, builds: &'b [Build], favs: &[String], filter: &BuildFilter) -> Vec<&'b Build> {
    let query = crate::maps::profiles::fold(filter.query.trim());
    let words: Vec<&str> = query.split_whitespace().collect();
    builds
        .iter()
        .filter(|build| !filter.only_favs || favs.contains(&build.id))
        .filter(|build| filter.class.as_deref().is_none_or(|class| build.class == class))
        .filter(|build| filter.ascendancy.as_deref().is_none_or(|asc| build.ascendancy == asc))
        .filter(|build| filter.purpose.is_none_or(|purpose| build.purposes.contains(&purpose)))
        .filter(|build| filter.lang.is_none_or(|lang| build.languages.contains(&lang)))
        .filter(|build| {
            if words.is_empty() {
                return true;
            }
            let creator = catalog.creator(&build.creator).map_or("", |creator| creator.name.as_str());
            let text = crate::maps::profiles::fold(
                &[build.name.as_str(), &build.class, &build.ascendancy, &build.skill, &build.summary, creator].join(" "),
            );
            words.iter().all(|word| text.contains(word))
        })
        .collect()
}

/// As favoritas do jogador, no arquivo `builds-favoritas.json` (no app em Electron, `localStorage`): uma lista de ids.
pub fn favs_from_json(value: &serde_json::Value) -> Vec<String> {
    value["favs"]
        .as_array()
        .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

/// Marca ou desmarca uma favorita.
pub fn toggle_fav(favs: &mut Vec<String>, id: &str) {
    if let Some(at) = favs.iter().position(|item| item == id) {
        favs.remove(at);
    } else {
        favs.push(id.to_owned());
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_catalogo_embutido_abre() {
        let catalogo = Catalog::load();
        assert!(!catalogo.builds.is_empty());
        assert!(!catalogo.creators.is_empty());
        let build = &catalogo.builds[0];
        assert!(!build.id.is_empty());
        assert!(!build.name.is_empty());
        assert!(build.links.len() <= MAX_LINKS);
    }

    /// A decisão de 30/11/2026: o criador fica só com id e nome.
    #[test]
    fn o_criador_nao_traz_link_de_perfil() {
        let catalogo = Catalog::load();
        // O arquivo tem twitch/youtube/mobalytics/maxroll no criador; nada disso pode aparecer aqui.
        let em_texto = format!("{:?}", catalogo.creators);
        assert!(!em_texto.contains("twitch"), "{em_texto}");
        assert!(!em_texto.contains("youtube"), "{em_texto}");
        assert!(!em_texto.contains("http"), "{em_texto}");
        assert!(catalogo.creator("deadrabb1t").is_some());
    }

    #[test]
    fn endereco_que_nao_e_https_e_descartado() {
        assert_eq!(url("https://exemplo.com/a"), "https://exemplo.com/a");
        assert_eq!(url("http://exemplo.com"), "");
        assert_eq!(url("javascript:alert(1)"), "");
        assert_eq!(url("https://"), "");
        assert_eq!(url("https://com espaço"), "");
        // Acento vira o escape do navegador, e o resultado é só ASCII (o que o sistema aceita abrir).
        assert_eq!(url("https://exemplo.com/guia-ação"), "https://exemplo.com/guia-a%C3%A7%C3%A3o");
        assert!(url("https://exemplo.com/çã").is_ascii());
        assert_eq!(url("https://exemplo.com/a\"b"), "");
        assert_eq!(url("https://exemplo.com/{x}"), "");
    }

    #[test]
    fn imagem_so_de_caminho_relativo() {
        assert_eq!(image("builds/deadeye.webp"), "builds/deadeye.webp");
        assert_eq!(image("../segredo.png"), "");
        assert_eq!(image("https://fora.com/a.png"), "");
        assert_eq!(image(""), "");
    }

    #[test]
    fn texto_e_cortado_e_limpo() {
        assert_eq!(text("  oi  ", 10), "oi");
        assert_eq!(text("oi\nvocê", 10), "oi você");
        assert_eq!(text("abcdef", 3), "abc");
    }

    #[test]
    fn em_ingles_o_resumo_vem_do_campo_en() {
        let catalogo = Catalog::load();
        let pt = &catalogo.in_lang(UiLang::PtBr)[0];
        let en = &catalogo.in_lang(UiLang::En)[0];
        assert_eq!(pt.summary, catalogo.builds[0].summary);
        if let Some(resumo) = &catalogo.builds[0].summary_en {
            assert_eq!(&en.summary, resumo);
        }
    }

    /// Todo link com rótulo tem a versão em inglês: sem ela, a interface em inglês mostrava "Video · por J_Macc".
    #[test]
    fn todo_rotulo_de_link_tem_o_ingles() {
        let catalogo = Catalog::load();
        for build in &catalogo.builds {
            for link in build.links.iter().filter(|link| !link.label.is_empty()) {
                assert!(link.label_en.is_some(), "{}: {}", build.id, link.label);
            }
        }
        let en = catalogo.in_lang(UiLang::En);
        assert!(en.iter().flat_map(|build| &build.links).all(|link| !link.label.starts_with("por ")));
    }

    #[test]
    fn build_sem_nome_nao_entra() {
        let raw: RawCatalog =
            serde_json::from_str(r#"{"builds":[{"id":"x"},{"id":"y","name":"Y"}]}"#).unwrap();
        let catalogo = Catalog::from(raw);
        assert_eq!(catalogo.builds.len(), 1);
        assert_eq!(catalogo.builds[0].id, "y");
    }

    fn ids<'b>(lista: &[&'b Build]) -> Vec<&'b str> {
        lista.iter().map(|build| build.id.as_str()).collect()
    }

    #[test]
    fn os_filtros_seguem_o_app_atual() {
        let catalogo = Catalog::load();
        let builds = catalogo.in_lang(UiLang::PtBr);
        let todas = builds.len();
        let lista = |filtro: &BuildFilter, favs: &[String]| ids(&filtered(&catalogo, &builds, favs, filtro));
        let mut filtro = BuildFilter::default();
        assert_eq!(lista(&filtro, &[]).len(), todas);
        assert!(!filtro.any());

        filtro.set_class(Some("Witch"));
        assert_eq!(lista(&filtro, &[]), ["chaos-dot-lich", "plants-abyssal-lich"]);
        assert_eq!(catalogo.ascendancies(Some("Witch")), ["Abyssal Lich", "Lich"]);
        filtro.toggle_ascendancy("Lich");
        assert_eq!(lista(&filtro, &[]), ["chaos-dot-lich"]);
        filtro.set_class(Some("Witch"));
        assert_eq!((filtro.class.as_deref(), filtro.ascendancy.as_deref()), (None, None), "o segundo clique volta para todas");

        // Uma ascendência só não vira botão.
        assert!(catalogo.ascendancies(Some("Ranger")).is_empty());

        let favs = vec!["grim-pillars".to_owned()];
        filtro.toggle_favs();
        assert_eq!(lista(&filtro, &favs), ["grim-pillars"]);
        filtro.set_class(Some("Monk"));
        assert!(!filtro.only_favs, "escolher classe tira as favoritas");

        let mut filtro = BuildFilter::default();
        filtro.toggle_lang(UiLang::En);
        assert_eq!(lista(&filtro, &[]).len(), todas, "todas as builds do catálogo são em inglês");
        filtro.toggle_lang(UiLang::PtBr);
        assert!(lista(&filtro, &[]).is_empty(), "e nenhuma em português");
        filtro.toggle_lang(UiLang::PtBr);
        filtro.toggle_purpose(Purpose::Endgame);
        assert!(!lista(&filtro, &[]).contains(&"twister-gemling"));
        assert!(filtro.any());
    }

    #[test]
    fn a_busca_olha_criador_e_habilidade_sem_acento() {
        let catalogo = Catalog::load();
        let builds = catalogo.in_lang(UiLang::PtBr);
        let busca = |texto: &str| {
            let filtro = BuildFilter { query: texto.into(), ..BuildFilter::default() };
            ids(&filtered(&catalogo, &builds, &[], &filtro))
        };
        assert_eq!(busca("GRIM pillars"), ["grim-pillars"]);
        assert_eq!(busca("deadrabb1t entangle"), ["plants-abyssal-lich"]);
        assert!(busca("lich").contains(&"plants-abyssal-lich"));
        assert!(busca("nada disso").is_empty());
    }

    #[test]
    fn as_favoritas_leem_com_folga_e_alternam() {
        let mut favs = favs_from_json(&serde_json::json!({ "favs": ["a", 1, "b"] }));
        assert_eq!(favs, ["a", "b"]);
        toggle_fav(&mut favs, "a");
        toggle_fav(&mut favs, "c");
        assert_eq!(favs, ["b", "c"]);
        assert!(favs_from_json(&serde_json::Value::Null).is_empty());
    }

    #[test]
    fn as_classes_saem_em_ordem_e_sem_repetir() {
        let catalogo = Catalog::load();
        let classes = catalogo.classes();
        let mut ordenadas = classes.clone();
        ordenadas.sort_unstable();
        ordenadas.dedup();
        assert_eq!(classes, ordenadas);
        assert!(classes.contains(&"Monk"));
    }
}
