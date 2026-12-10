//! Recompensas de missão e conteúdo opcional do guia, prontos para a tela.
//!
//! Porte de `rewards.service.ts`. O texto da recompensa vem do jogo (`"100 Gold, Uncut Support Gem
//! (Level 5)"`), então o nome do item segue o idioma do JOGO; o `nv.`/`lv.` é da interface e vem do
//! dicionário.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize};

use crate::data::{GameNames, GameView, GuideOptional, NameKind, QuestReward, UiLang};
use crate::i18n::Dictionary;

/// Ícone de cada tipo de item de recompensa. O primeiro padrão que casar ganha, como no app em Electron.
static ICONS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        ("(?i)support gem", "gem-support"),
        ("(?i)spirit gem", "gem-spirit"),
        ("(?i)skill gem|uncut", "gem-skill"),
        ("(?i)gold", "gold"),
        ("(?i)book|tome|scroll", "book"),
        ("(?i)passive", "passive"),
        // Bônus permanentes de chefe: resistência, vida/mana/espírito máximos, atributos.
        (
            "(?i)resistance|maximum (life|mana|spirit)|spirit$|attributes?$",
            "passive",
        ),
        ("(?i)charm", "charm"),
        ("(?i)rune", "rune"),
        ("(?i)^ring$|ring$", "ring"),
        ("(?i)amulet", "amulet"),
        ("(?i)orb", "orb"),
        ("(?i)waystone", "waystone"),
        // Frasco comum não é importante; só poção e tônico permanentes.
        ("(?i)flask", "flask"),
        ("(?i)potion|draught", "potion"),
        ("(?i)tattoo|lesson", "relic"),
        ("(?i)weapon", "tool"),
        ("(?i)spikes|verisium|charter|horn", "tool"),
    ]
    .into_iter()
    .map(|(padrao, icone)| (Regex::new(padrao).expect("padrão de ícone fixo"), icone))
    .collect()
});

/// O ícone de quem não casa com nenhum padrão.
const NO_ICON: &str = "relic";

/// O item como ele chega de outro processo (o retrato do HUD atravessa): o nome do ícone vem como texto.
#[derive(Deserialize)]
struct ReceivedItem {
    icon: String,
    label: String,
    title: String,
}

/// Escrito à mão porque o `derive` supõe que um `&'static str` é emprestado do texto lido.
impl<'de> Deserialize<'de> for RewardItem {
    /// O ícone volta a ser o da tabela; um que não esteja nela cai no neutro.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let item = ReceivedItem::deserialize(d)?;
        let known = ICONS.iter().map(|(_, icon)| *icon).find(|icon| *icon == item.icon);
        Ok(Self { icon: known.unwrap_or(NO_ICON), label: item.label, title: item.title })
    }
}

/// Recompensas que importam na campanha: gemas, pontos de passiva e bônus permanentes. O resto
/// (ouro, frasco comum) fica de fora quando a tela pede só o que importa.
const IMPORTANT: &[&str] = &[
    "gem-skill",
    "gem-support",
    "gem-spirit",
    "book",
    "passive",
    "potion",
    "relic",
];

static DESCARTAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\[(DNT|UNUSED)").expect("padrão fixo"));
static RESPEC: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)respec").expect("padrão fixo"));
static QTD_NA_FRENTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+)\s+").expect("padrão fixo"));
static QTD_COM_X: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bx(\d+)\b").expect("padrão fixo"));
static NIVEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)Level (\d+)").expect("padrão fixo"));
static TIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)Tier (\d+)").expect("padrão fixo"));
static ENFEITES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\(Level \d+\)|Level \d+|\(Tier \d+\)|\bx\d+\b").expect("padrão fixo")
});

/// Um item de recompensa pronto para desenhar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RewardItem {
    /// Nome do ícone (`gem-skill`, `gold`…).
    pub icon: &'static str,
    /// O que aparece na tela, já no idioma escolhido.
    pub label: String,
    /// O texto original do jogo, para a dica de ajuda.
    pub title: String,
}

/// Recompensa de uma missão, com quem entrega.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RewardGroup {
    pub from: Option<String>,
    pub items: Vec<RewardItem>,
}

/// Conteúdo opcional de um passo, no idioma escolhido.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionalText {
    pub text: String,
    pub reward: Vec<RewardItem>,
}

/// `"100 Gold, Uncut Skill Gem (Level 5)"` → itens com ícone e nome no idioma escolhido.
///
/// Com `only_important`, devolve só o que vale olhar na campanha.
pub fn parse(
    view: GameView<'_>,
    dict: &Dictionary,
    items: &str,
    only_important: bool,
) -> Vec<RewardItem> {
    items
        .split(',')
        .map(str::trim)
        // `[DNT]`/`[UNUSED]` são marcas do próprio jogo para texto que não entra; respec não é item.
        .filter(|parte| !parte.is_empty() && !DESCARTAR.is_match(parte) && !RESPEC.is_match(parte))
        .map(|parte| {
            let quantidade = primeiro_grupo(&QTD_NA_FRENTE, parte)
                .or_else(|| primeiro_grupo(&QTD_COM_X, parte));
            let nivel = primeiro_grupo(&NIVEL, parte);
            let tier = primeiro_grupo(&TIER, parte);

            let nome = ENFEITES.replace_all(parte, "");
            let nome = QTD_NA_FRENTE.replace(&nome, "");
            let nome = nome.trim();

            let icon = ICONS
                .iter()
                .find(|(padrao, _)| padrao.is_match(nome))
                .map_or(NO_ICON, |(_, icone)| *icone);

            let mut label = view.game_name(nome, Some(NameKind::Items));
            if let Some(nivel) = &nivel {
                label.push_str(" · ");
                label.push_str(&dict.tp("reward.level", &[("n", nivel)]));
            }
            if let Some(tier) = &tier {
                label.push_str(" · ");
                label.push_str(&dict.tp("reward.tier", &[("n", tier)]));
            }
            if let Some(quantidade) = &quantidade {
                label = format!("{quantidade} {label}");
            }
            RewardItem {
                icon,
                label,
                title: parte.to_string(),
            }
        })
        .filter(|item| !only_important || IMPORTANT.contains(&item.icon))
        .collect()
}

/// Recompensa de missão: só os itens que importam (a lista fica vazia quando não sobra nenhum).
pub fn for_reward(view: GameView<'_>, dict: &Dictionary, reward: &QuestReward) -> RewardGroup {
    RewardGroup {
        from: reward.from.clone(),
        items: parse(view, dict, &reward.items, true),
    }
}

/// Opcional no idioma escolhido, com os itens que ele dá.
///
/// O texto em inglês vem do campo `en` do arquivo; em português, os nomes do jogo citados no meio da
/// frase são trocados pelo [`GameView::localize`].
///
/// Diferença consciente com o app em Electron: lá um opcional escrito como texto solto (sem o objeto) é
/// sempre passado pelo `localize`, mesmo com a interface em inglês. Aqui ele é tratado como
/// `{ text }` sem `en`, que é o mesmo resultado em todos os casos menos um (interface em inglês com
/// nomes de jogo em português). O `guide.json` de hoje não tem nenhum opcional em texto solto.
pub fn optional(view: GameView<'_>, dict: &Dictionary, optional: &GuideOptional) -> OptionalText {
    let text = if view.names == GameNames::En || view.lang == UiLang::En {
        optional.en.clone().unwrap_or_else(|| optional.text.clone())
    } else {
        view.localize(&optional.text)
    };
    let mut reward = Vec::new();
    if let Some(items) = &optional.items {
        reward.extend(parse(view, dict, items, true));
    }
    if let Some(premio) = &optional.reward {
        reward.extend(parse(view, dict, &premio.items, true));
    }
    OptionalText { text, reward }
}

/// Primeiro grupo capturado, se o padrão casar.
fn primeiro_grupo(padrao: &Regex, texto: &str) -> Option<String> {
    padrao
        .captures(texto)?
        .get(1)
        .map(|achado| achado.as_str().to_string())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::data::GameData;

    fn cenario() -> (GameData, Dictionary) {
        (
            GameData::load().expect("dados embutidos"),
            Dictionary::new(UiLang::PtBr),
        )
    }

    #[test]
    fn separa_itens_e_acha_o_icone() {
        let (dados, dict) = cenario();
        let view = dados.view(UiLang::PtBr, GameNames::En);
        let itens = parse(view, &dict, "100 Gold, Uncut Support Gem", false);
        assert_eq!(itens.len(), 2);
        assert_eq!(itens[0].icon, "gold");
        assert_eq!(itens[0].label, "100 Gold");
        assert_eq!(itens[0].title, "100 Gold");
        assert_eq!(itens[1].icon, "gem-support");
        assert_eq!(itens[1].label, "Uncut Support Gem");
    }

    #[test]
    fn so_o_que_importa_tira_o_ouro() {
        let (dados, dict) = cenario();
        let view = dados.view(UiLang::PtBr, GameNames::En);
        let itens = parse(view, &dict, "100 Gold, Uncut Support Gem", true);
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].icon, "gem-support");
    }

    #[test]
    fn o_nivel_e_o_tier_entram_no_rotulo_no_idioma_da_interface() {
        let (dados, _) = cenario();
        let view = dados.view(UiLang::PtBr, GameNames::En);
        let em_portugues = parse(
            view,
            &Dictionary::new(UiLang::PtBr),
            "Uncut Skill Gem (Level 5)",
            false,
        );
        assert_eq!(em_portugues[0].label, "Uncut Skill Gem · nv. 5");
        let em_ingles = parse(
            view,
            &Dictionary::new(UiLang::En),
            "Uncut Skill Gem (Level 5)",
            false,
        );
        assert_eq!(em_ingles[0].label, "Uncut Skill Gem · lv. 5");
        // O texto original fica guardado para a dica de ajuda.
        assert_eq!(em_ingles[0].title, "Uncut Skill Gem (Level 5)");
    }

    #[test]
    fn a_quantidade_vai_para_a_frente() {
        let (dados, dict) = cenario();
        let view = dados.view(UiLang::PtBr, GameNames::En);
        assert_eq!(
            parse(view, &dict, "Waystone (Tier 1) x3", false)[0].label,
            "3 Waystone · T1"
        );
    }

    #[test]
    fn texto_marcado_pelo_jogo_e_respec_ficam_de_fora() {
        let (dados, dict) = cenario();
        let view = dados.view(UiLang::PtBr, GameNames::En);
        assert!(parse(view, &dict, "[DNT] Teste", false).is_empty());
        assert!(parse(view, &dict, "[UNUSED] Outro", false).is_empty());
        assert!(parse(view, &dict, "Respec Points", false).is_empty());
        assert!(parse(view, &dict, " , , ", false).is_empty());
    }

    #[test]
    fn o_nome_do_item_segue_o_idioma_do_jogo() {
        let (dados, dict) = cenario();
        // Um nome que existe no dicionário de itens do poe2db, sempre o mesmo: o dicionário é um `HashMap`, e o
        // "primeiro" mudava a cada execução. Só letras e espaços, para o `parse` não mexer no nome (o "(Level 1)" de
        // "Uncut Skill Gem (Level 1)" vira "· nv. 1"; a vírgula separa itens).
        let (en, pt) = dados
            .names
            .items
            .iter()
            .filter(|(en, pt)| en != pt && en.trim() == en.as_str())
            .filter(|(en, _)| en.chars().all(|c| c.is_alphabetic() || c == ' ') && !RESPEC.is_match(en))
            .min_by(|a, b| a.0.cmp(b.0))
            .map(|(en, pt)| (en.clone(), pt.clone()))
            .expect("o dicionário de itens não pode estar vazio");
        let em_ingles = dados.view(UiLang::PtBr, GameNames::En);
        let em_portugues = dados.view(UiLang::PtBr, GameNames::Pt);
        assert_eq!(parse(em_ingles, &dict, &en, false)[0].label, en);
        assert_eq!(parse(em_portugues, &dict, &en, false)[0].label, pt);
    }

    #[test]
    fn o_opcional_em_ingles_usa_o_campo_en() {
        let (dados, dict) = cenario();
        let opcional = GuideOptional {
            text: "Mate o The Devourer".into(),
            en: Some("Kill The Devourer".into()),
            items: Some("Uncut Support Gem, 100 Gold".into()),
            ..GuideOptional::default()
        };
        let em_ingles = optional(dados.view(UiLang::En, GameNames::En), &dict, &opcional);
        assert_eq!(em_ingles.text, "Kill The Devourer");
        // Só o que importa: o ouro sai.
        assert_eq!(em_ingles.reward.len(), 1);

        // Com os nomes do jogo em português, o nome do chefe no meio da frase também é trocado.
        let em_portugues = optional(dados.view(UiLang::PtBr, GameNames::Pt), &dict, &opcional);
        assert_eq!(em_portugues.text, "Mate o O Devorador");
    }

    #[test]
    fn sem_campo_en_o_opcional_cai_no_texto_base() {
        let (dados, dict) = cenario();
        let opcional = GuideOptional {
            text: "Só um aviso".into(),
            ..GuideOptional::default()
        };
        let saida = optional(dados.view(UiLang::En, GameNames::En), &dict, &opcional);
        assert_eq!(saida.text, "Só um aviso");
        assert!(saida.reward.is_empty());
    }

    #[test]
    fn a_recompensa_da_missao_guarda_quem_entrega() {
        let (dados, dict) = cenario();
        let view = dados.view(UiLang::PtBr, GameNames::En);
        let premio = QuestReward {
            quest: "Reaching Clearfell".into(),
            items: "Uncut Skill Gem (Level 1)".into(),
            from: Some("Renly".into()),
        };
        let grupo = for_reward(view, &dict, &premio);
        assert_eq!(grupo.from.as_deref(), Some("Renly"));
        assert_eq!(grupo.items.len(), 1);
        assert_eq!(grupo.items[0].label, "Uncut Skill Gem · nv. 1");
    }
}
