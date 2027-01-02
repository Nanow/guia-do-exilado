//! Idioma da interface. Mesmas chaves do app em Electron (`src/app/core/i18n/*.ts`, no commit `5968c5e`), para o
//! porte ser mecânico.
//!
//! Os dicionários são arquivos `chave = valor` que nasceram de lá; hoje são a fonte, se editam à mão e entram no
//! binário com `include_str!` — nada de ler disco, e nada de texto fixo em português no código.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::config::GameNames;

/// Idioma da interface (Configurações → Idioma).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
pub enum UiLang {
    #[default]
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

/// Lê o idioma sem recusar o arquivo: qualquer coisa que não seja `en` é português, como no app
/// atual (lá o valor estranho simplesmente não acha dicionário e cai no pt-BR).
impl<'de> Deserialize<'de> for UiLang {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::from_tag(&String::deserialize(d).unwrap_or_default()))
    }
}

impl UiLang {
    /// Como o idioma é gravado na config (`ui.lang`).
    pub const fn tag(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::En => "en",
        }
    }

    /// Etiqueta de região para datas e números.
    pub const fn locale(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::En => "en-US",
        }
    }

    /// Lê a etiqueta gravada; qualquer coisa que não seja `en` cai em pt-BR, como no app em Electron.
    pub fn from_tag(tag: &str) -> Self {
        if tag.eq_ignore_ascii_case("en") {
            Self::En
        } else {
            Self::PtBr
        }
    }

    /// Idioma de um código do sistema (`LANG`, `navigator.language`): português se começar com `pt`.
    pub fn from_system_code(code: &str) -> Self {
        if code.to_ascii_lowercase().starts_with("pt") {
            Self::PtBr
        } else {
            Self::En
        }
    }

    pub const ALL: [Self; 2] = [Self::PtBr, Self::En];
}

/// Os dicionários principais, vindos do app em Electron.
const PT_BR_SOURCE: &str = include_str!("../../../assets/i18n/pt-BR.lang");
const EN_SOURCE: &str = include_str!("../../../assets/i18n/en.lang");

/// Chaves próprias do porte (bandeja, botões da janela): vencem as dos dicionários principais quando se repetem.
///
/// Um par de arquivos por área (02/12/2026): cada tela nova escreve as suas chaves no arquivo dela, e duas
/// telas feitas ao mesmo tempo não disputam o mesmo arquivo. Uma chave repetida em dois arquivos vale a do
/// último da lista; o teste `nenhuma_chave_do_porte_repetida` impede que isso aconteça sem querer.
const PT_BR_APP: &[&str] = &[
    include_str!("../../../assets/i18n/app/pt-BR.lang"),
    include_str!("../../../assets/i18n/app/guias.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/economia.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/ferramentas.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/config.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/rede.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/preco.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/pob.pt-BR.lang"),
    include_str!("../../../assets/i18n/app/build.pt-BR.lang"),
];
const EN_APP: &[&str] = &[
    include_str!("../../../assets/i18n/app/en.lang"),
    include_str!("../../../assets/i18n/app/guias.en.lang"),
    include_str!("../../../assets/i18n/app/economia.en.lang"),
    include_str!("../../../assets/i18n/app/ferramentas.en.lang"),
    include_str!("../../../assets/i18n/app/config.en.lang"),
    include_str!("../../../assets/i18n/app/rede.en.lang"),
    include_str!("../../../assets/i18n/app/preco.en.lang"),
    include_str!("../../../assets/i18n/app/pob.en.lang"),
    include_str!("../../../assets/i18n/app/build.en.lang"),
];

/// Uma linha `chave = valor`. `\n` escapado volta a ser quebra de linha; `#` no começo é comentário.
fn parse(source: &str) -> HashMap<&str, String> {
    let mut out = HashMap::with_capacity(1500);
    for line in source.lines() {
        let line = line.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(" = ") else {
            continue;
        };
        out.insert(key.trim(), unescape(value));
    }
    out
}

fn unescape(value: &str) -> String {
    if !value.contains('\\') {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn table(lang: UiLang) -> &'static HashMap<&'static str, String> {
    static PT_BR: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    static EN: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    match lang {
        UiLang::PtBr => PT_BR.get_or_init(|| {
            let mut table = parse(PT_BR_SOURCE);
            for source in PT_BR_APP {
                table.extend(parse(source));
            }
            table
        }),
        UiLang::En => EN.get_or_init(|| {
            let mut table = parse(EN_SOURCE);
            for source in EN_APP {
                table.extend(parse(source));
            }
            table
        }),
    }
}

/// Os termos do jogo que aparecem no meio dos textos da interface, escritos `{game:waystones}` no dicionário.
///
/// Seguem o idioma **do jogo**, não o da interface: quem joga em inglês lê "waystone" na tela do jogo, e é isso
/// que procura. Nomes oficiais do PoE2DB: termo comum em minúsculas, nome próprio com as maiúsculas do jogo.
/// `{game:Waystones}` sai com a primeira letra maiúscula.
const GAME_WORDS: &[(&str, &str, &str)] = &[
    ("waystone", "waystone", "pedra-guia"),
    ("waystones", "waystones", "pedras-guia"),
    ("pack size", "pack size", "tamanho do grupo"),
    ("spirit", "spirit", "espírito"),
    ("life", "life", "vida"),
    ("mana", "mana", "mana"),
    ("omen", "omen", "presságio"),
    ("omens", "omens", "presságios"),
    ("rune", "rune", "runa"),
    // Onde a runa entra: "Sockets: S S" = "Encaixes: S S" no cliente em pt-BR (`item/lang.rs`), "Augment Sockets" =
    // "encaixes de aprimoramento" no PoE2DB. Até 07/12/2026 a interface dizia "soquete", que não é o nome do jogo.
    ("socket", "socket", "encaixe"),
    ("sockets", "sockets", "encaixes"),
    ("weapon set", "weapon set", "conjunto de armas"),
    ("charm", "charm", "patuá"),
    ("charms", "charms", "patuás"),
    ("flask", "flask", "frasco"),
    ("flasks", "flasks", "frascos"),
    ("potion", "potion", "poção"),
    ("tattoos", "tattoos", "tatuagens"),
    ("lesson", "lesson", "lição"),
    ("unique", "unique", "único"),
    ("book of specialisation", "Book of Specialisation", "Livro de Especialização"),
    // O "Stackable Currency"/"Moedas Empilháveis" do jogo, encurtado (`names-pt.json`, classes).
    ("currencies", "currencies", "moedas"),
    // As ligas do Templo (Sovereign Alloy = Liga Soberana, Protective Alloy = Liga Protetora: `names-pt.json`, itens).
    ("alloy", "alloy", "liga"),
    ("alloys", "alloys", "ligas"),
    // A liga da 1.0 do jogo: o Bloodvial põe um Bloodmark no lugar de um sufixo, e a reforja o troca por um modificador
    // "Bloodforged". O PoE2DB em português já diz "Marca de Sangue" e "forjado a sangue" (14/12/2026), mas os
    // modificadores e os Bloodvials ainda vêm só em inglês: por decisão do mantenedor (14/12/2026), os três termos
    // ficam em inglês também para quem joga em português, até os modificadores terem tradução.
    ("bloodvial", "Bloodvial", "Bloodvial"),
    ("bloodmark", "Bloodmark", "Bloodmark"),
    ("bloodmarks", "Bloodmarks", "Bloodmarks"),
    ("bloodforged", "Bloodforged", "Bloodforged"),
    // As moedas de Forgemark da mesma liga. Em português, "Marcas da Forja": o PoE2DB (/pt/Forgemarks) e o site de trade em
    // português ("Marca da Forja (Armas)"), 21/12/2026.
    ("forgemarks", "Forgemarks", "Marcas da Forja"),
    // As raridades, como o cliente em pt-BR escreve na linha "Raridade:" (`item/lang.rs`), e a essência (PoE2DB). O
    // planejador do Craft cita as três sozinhas ("Raro · 2 de 4 alvos"), sem frase que dependa do gênero.
    ("normal", "normal", "normal"),
    ("magic", "magic", "mágico"),
    ("rare", "rare", "raro"),
    ("essence", "essence", "essência"),
    ("essences", "essences", "essências"),
    // Os jewels ("Item Class: Jewels" = "Classe do Item: Joias") e as Liquid Emotions, que os craftam (Diluted Liquid Ire
    // = Ira Líquida Diluída; o título da página é "Emoções Líquidas"): PoE2DB, 02/01/2027.
    ("jewels", "jewels", "joias"),
    ("liquid emotion", "Liquid Emotion", "Emoção Líquida"),
    ("liquid emotions", "Liquid Emotions", "Emoções Líquidas"),
    ("emotion", "emotion", "emoção"),
    ("emotions", "emotions", "emoções"),
    // Moedas das receitas do planejador, encurtadas do nome oficial (Regal Orb = Orbe Régio, Orb of Alchemy = Orbe da
    // Alquimia: `names-pt.json`, itens).
    ("regal", "regal", "régio"),
    ("alchemy", "alchemy", "alquimia"),
    // As moedas do filtro de preço, encurtadas do nome oficial (Exalted Orb = Orbe Exaltado, Chaos Orb = Orbe do
    // Caos, Divine Orb = Orbe Divino: `names-pt.json`, itens).
    ("exalted", "exalted", "exaltado"),
    ("chaos", "chaos", "caos"),
    ("divine", "divine", "divino"),
    // As mesmas moedas pelo nome inteiro, como o site de trade escreve no filtro de preço (nome próprio: com as
    // maiúsculas do jogo).
    ("exalted orb", "Exalted Orb", "Orbe Exaltado"),
    ("chaos orb", "Chaos Orb", "Orbe do Caos"),
    ("divine orb", "Divine Orb", "Orbe Divino"),
    ("vaal orb", "Vaal Orb", "Orbe Vaal"),
    // Propriedades do waystone (tabela de textos do cliente em pt-BR, a mesma do `item/lang.rs`).
    ("item rarity", "item rarity", "raridade de itens"),
    ("monster rarity", "monster rarity", "raridade de monstros"),
    ("monster effectiveness", "monster effectiveness", "efetividade do monstro"),
    ("revives", "revives", "renascimentos"),
    // As tábuas (Ferramentas › Regex): a classe do item ("Item Class: Tablet" = "Classe do Item: Tábua") e a linha
    // "# uses remaining" = "Restam # utilizações", como o cliente escreve.
    ("tablet", "tablet", "tábua"),
    ("tablets", "tablets", "tábuas"),
    ("uses", "uses", "utilizações"),
    // O resumo da build do PoB2 (Ferramentas → PoB2 upgrades), encurtado dos modificadores oficiais
    // (`modificadores.tsv`): "+# to maximum Energy Shield" = "+# de escudo de energia máximo", "+#% to Fire Resistance" =
    // "+#% à resistência a dano de fogo" (frio, elétrico, caos), "Minions have ..." = "... dos lacaios ...".
    ("energy shield", "energy shield", "escudo de energia"),
    ("resistances", "resistances", "resistências"),
    ("fire", "fire", "fogo"),
    ("cold", "cold", "frio"),
    ("lightning", "lightning", "elétrico"),
    ("minions", "minions", "lacaios"),
    // O card do comparador (aba PoB2), encurtado dos modificadores oficiais (`modificadores.tsv`): "+#% to Fire
    // Resistance" = "+#% à resistência a dano de fogo" (frio, elétrico, caos), "+# to Strength" = "+# à Força" (Destreza,
    // Inteligência, com a maiúscula do jogo nos dois idiomas), "+# to Armour" = "+# de armadura", "+# to Evasion Rating" =
    // "+# de evasão".
    ("fire resistance", "fire resistance", "resistência a dano de fogo"),
    ("cold resistance", "cold resistance", "resistência a dano de frio"),
    ("lightning resistance", "lightning resistance", "resistência a dano elétrico"),
    ("chaos resistance", "chaos resistance", "resistência a dano de caos"),
    ("strength", "Strength", "Força"),
    ("dexterity", "Dexterity", "Destreza"),
    ("intelligence", "Intelligence", "Inteligência"),
    ("armour", "armour", "armadura"),
    ("evasion", "evasion", "evasão"),
    // A "Minha build" (a aba, o "Seguir" da aba Builds e o card do Alt+B): "Skill Gems" = "Gemas de Habilidade",
    // "Support Gems" = "Gemas de Reforço", "Passive Skill Points" = "pontos de habilidade passiva" (`names-pt.json`). O
    // resumo de cada etapa encurta com as palavras deles: "habilidades" e "reforços".
    ("gems", "gems", "gemas"),
    ("skill", "skill", "habilidade"),
    ("skills", "skills", "habilidades"),
    ("support", "support", "reforço"),
    ("supports", "supports", "reforços"),
    ("passive skill point", "passive skill point", "ponto de habilidade passiva"),
    ("passive skill points", "passive skill points", "pontos de habilidade passiva"),
];

/// Onde começa um termo do jogo no texto do dicionário.
const GAME_OPEN: &str = "{game:";

/// Troca os `{game:...}` do texto pelo termo no idioma do jogo. Termo desconhecido fica como está, para aparecer
/// na tela e ser corrigido (um teste confere que não há nenhum).
pub(crate) fn game_words(text: String, game: GameNames) -> String {
    if !text.contains(GAME_OPEN) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find(GAME_OPEN) {
        out.push_str(&rest[..start]);
        let after = &rest[start + GAME_OPEN.len()..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let token = &after[..end];
        match GAME_WORDS.iter().find(|(key, ..)| key.eq_ignore_ascii_case(token)) {
            Some((_, en, pt)) => {
                let word = if game == GameNames::Pt { *pt } else { *en };
                let mut letters = word.chars();
                match (token.starts_with(char::is_uppercase), letters.next()) {
                    (true, Some(first)) => out.extend(first.to_uppercase().chain(letters)),
                    _ => out.push_str(word),
                }
            }
            None => out.push_str(&rest[start..start + GAME_OPEN.len() + end + 1]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Todas as chaves de um idioma (para os testes que conferem os textos usados pelo porte).
pub fn keys(lang: UiLang) -> impl Iterator<Item = &'static str> {
    table(lang).keys().copied()
}

/// Dicionário de um idioma. Barato de criar e de clonar: as tabelas são carregadas uma vez por processo.
///
/// Sabe também o idioma do jogo, que decide os termos do jogo citados nos textos (`{game:...}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dictionary {
    lang: UiLang,
    game: GameNames,
}

impl Dictionary {
    /// O dicionário da interface, com os termos do jogo em inglês (o padrão da config).
    pub const fn new(lang: UiLang) -> Self {
        Self { lang, game: GameNames::En }
    }

    /// O mesmo dicionário, com os termos do jogo no idioma em que o jogador joga.
    pub const fn with_game(self, game: GameNames) -> Self {
        Self { lang: self.lang, game }
    }

    pub const fn game(self) -> GameNames {
        self.game
    }

    pub const fn lang(self) -> UiLang {
        self.lang
    }

    pub const fn locale(self) -> &'static str {
        self.lang.locale()
    }

    /// Texto da chave. Sem tradução, cai no português; sem a chave, devolve a própria chave
    /// (igual ao app em Electron: aparece na tela e denuncia o que falta traduzir).
    pub fn t(&self, key: &str) -> String {
        let text = table(self.lang).get(key).or_else(|| table(UiLang::PtBr).get(key));
        text.map_or_else(|| key.to_owned(), |text| game_words(text.clone(), self.game))
    }

    /// Texto da chave trocando `{nome}` pelos valores dados.
    pub fn tp(&self, key: &str, params: &[(&str, &str)]) -> String {
        let mut text = self.t(key);
        for (name, value) in params {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// Nome do ato: `Ato 3`. Até a 0.5 do jogo, 5, 6 e 7 eram os Interlúdios 1, 2 e 3; a 1.0 os trocou pelos Atos 5 e 6.
    pub fn act_label(&self, act: u8) -> String {
        self.tp("act.short", &[("n", &act.to_string())])
    }

    /// Existe tradução própria (não caiu no português nem na chave)?
    pub fn has(&self, key: &str) -> bool {
        table(self.lang).contains_key(key)
    }
}

impl Default for Dictionary {
    fn default() -> Self {
        Self::new(UiLang::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada área escreve as suas chaves no arquivo dela: a mesma chave em dois arquivos do porte seria um texto
    /// que some sem aviso (vale o do último da lista).
    #[test]
    fn nenhuma_chave_do_porte_repetida() {
        for sources in [PT_BR_APP, EN_APP] {
            let mut seen: HashMap<&str, usize> = HashMap::new();
            for (index, source) in sources.iter().enumerate() {
                for key in parse(source).into_keys() {
                    if let Some(first) = seen.insert(key, index) {
                        panic!("a chave `{key}` está nos arquivos {first} e {index} de assets/i18n/app");
                    }
                }
            }
        }
    }

    #[test]
    fn os_dois_dicionarios_tem_as_mesmas_chaves() {
        let pt = table(UiLang::PtBr);
        let en = table(UiLang::En);
        let faltam_em_en: Vec<_> = pt.keys().filter(|k| !en.contains_key(*k)).collect();
        let faltam_em_pt: Vec<_> = en.keys().filter(|k| !pt.contains_key(*k)).collect();
        assert!(faltam_em_en.is_empty(), "sem tradução em inglês: {faltam_em_en:?}");
        assert!(faltam_em_pt.is_empty(), "sem tradução em português: {faltam_em_pt:?}");
        assert!(pt.len() > 1400, "dicionário pequeno demais: {} chaves", pt.len());
    }

    /// Termo do jogo escrito no português da interface usa a palavra do jogo (PoE2DB): "frio", "elétrico", "magia".
    #[test]
    fn o_portugues_nao_usa_gelo_raio_nem_feitico() {
        let fora: Vec<String> = table(UiLang::PtBr)
            .iter()
            .filter(|(_, texto)| {
                let texto = texto.to_lowercase();
                texto.split(|c: char| !c.is_alphabetic()).any(|palavra| ["gelo", "raio", "feitiço", "feitiços"].contains(&palavra))
            })
            .map(|(chave, texto)| format!("{chave} = {texto}"))
            .collect();
        assert!(fora.is_empty(), "{}", fora.join("\n"));
    }

    #[test]
    fn o_termo_do_jogo_segue_o_idioma_do_jogo() {
        for lang in UiLang::ALL {
            let ingles = Dictionary::new(lang);
            let portugues = Dictionary::new(lang).with_game(GameNames::Pt);
            assert_eq!(ingles.t("map.sum.pack"), "pack size");
            assert_eq!(portugues.t("map.sum.pack"), "tamanho do grupo");
            assert_eq!(ingles.t("camp.cat.spirit"), "Spirit", "maiúscula no texto, maiúscula na tela");
            assert_eq!(portugues.t("camp.cat.spirit"), "Espírito");
        }
        assert_eq!(game_words("{game:Waystones} e {game:omen}".into(), GameNames::Pt), "Pedras-guia e presságio");
        assert_eq!(game_words("{game:unique}".into(), GameNames::Pt), "único");
        assert_eq!(game_words("{game:Exalted}".into(), GameNames::Pt), "Exaltado");
        assert_eq!(game_words("{game:Exalted}".into(), GameNames::En), "Exalted");
        assert_eq!(game_words("{game:Sockets}".into(), GameNames::Pt), "Encaixes");
        assert_eq!(game_words("{game:socket}".into(), GameNames::En), "socket");
        // Desconhecido ou sem fechar: fica como está, para aparecer.
        assert_eq!(game_words("a {game:nada} b".into(), GameNames::Pt), "a {game:nada} b");
        assert_eq!(game_words("a {game:waystone".into(), GameNames::Pt), "a {game:waystone");
        // Junto com os parâmetros.
        let dict = Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt);
        assert_eq!(dict.tp("camp.cat.spirit", &[("n", "1")]), "Espírito");
    }

    /// Todo `{game:...}` dos dois dicionários é um termo conhecido, e nenhum texto escreve um termo do jogo direto
    /// quando o outro idioma já o marca.
    #[test]
    fn todo_termo_do_jogo_no_dicionario_existe() {
        for lang in UiLang::ALL {
            for (chave, texto) in table(lang) {
                let resolvido = game_words(texto.clone(), GameNames::Pt);
                assert!(!resolvido.contains(GAME_OPEN), "{chave}: {texto}");
            }
        }
        for (chave, texto) in table(UiLang::PtBr) {
            let outro = &table(UiLang::En)[chave];
            assert_eq!(texto.contains(GAME_OPEN), outro.contains(GAME_OPEN), "{chave}: \"{texto}\" × \"{outro}\"");
        }
    }

    #[test]
    fn chaves_do_porte_entram_nos_dois_idiomas() {
        assert_eq!(Dictionary::new(UiLang::PtBr).t("tray.open"), "Abrir o Guia");
        assert_eq!(Dictionary::new(UiLang::En).t("tray.open"), "Open the Guide");
        assert!(Dictionary::new(UiLang::En).has("win.close"));
    }

    #[test]
    fn traduz_e_troca_parametro() {
        let pt = Dictionary::new(UiLang::PtBr);
        let en = Dictionary::new(UiLang::En);
        assert_eq!(pt.t("nav.campaign"), "Campanha");
        assert_eq!(en.t("nav.campaign"), "Campaign");
        assert_eq!(pt.tp("update.available", &[("v", "0.6.1")]), "Nova versão 0.6.1");
        assert_eq!(en.tp("update.available", &[("v", "0.6.1")]), "New version 0.6.1");
    }

    #[test]
    fn chave_que_nao_existe_volta_como_chave() {
        let pt = Dictionary::new(UiLang::PtBr);
        assert_eq!(pt.t("nao.existe.esta.chave"), "nao.existe.esta.chave");
    }

    #[test]
    fn os_atos_5_e_6_sao_atos() {
        let pt = Dictionary::new(UiLang::PtBr);
        assert_eq!(pt.act_label(3), pt.tp("act.short", &[("n", "3")]));
        // Até a 0.5 do jogo, o 6 era o Interlúdio 2.
        assert_eq!(pt.act_label(6), pt.tp("act.short", &[("n", "6")]));
    }

    #[test]
    fn idioma_do_sistema() {
        assert_eq!(UiLang::from_system_code("pt_BR.UTF-8"), UiLang::PtBr);
        assert_eq!(UiLang::from_system_code("en_US.UTF-8"), UiLang::En);
        assert_eq!(UiLang::from_system_code(""), UiLang::En);
        assert_eq!(UiLang::from_tag("en"), UiLang::En);
        assert_eq!(UiLang::from_tag("qualquer"), UiLang::PtBr);
    }
}
