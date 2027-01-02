//! Desenha a bancada de craft (a aba Craft) em PNG, **sem abrir janela**, do tamanho que ela tem na janela do app
//! (a janela padrão sem o cabeçalho e a barra de estado), em alguns estados: o arco novo, um raro com o material
//! na mão e alvos marcados, a pool aberta, a revelação de um profanado, as essências, os presságios, as runas nos
//! soquetes e o histórico. A cena `estreita` usa a janela mínima (1200 × 680). A cena `varinha` mostra a pool de uma
//! varinha com os tipos da família `IncreaseSocketedGemLevel` (o nível dos feitiços, um por elemento) em linhas separadas
//! e o Cold aberto; até a 1.0 do jogo o exemplo era o dano por tipo, que a varinha não tem mais. As cenas
//! `bloodvial` e `bloodmark` mostram o amuleto com o Bloodvial na mão (cada sufixo é um botão) e depois da troca. As
//! cenas `forgemark`, `reforja` e `reforjado` mostram o amuleto com o Auric Gold na mão, a marca à espera com o botão
//! Reforjar e o fraturado que a reforja pôs. As cenas `colado` e `colado-recusado` mostram o Colar da bancada.
//!
//! ```bash
//! cargo run -p gde-ui --example craft -- /tmp/craft
//! ```

use std::path::PathBuf;
use std::time::Instant;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::craft::bench::MatTab;
use gde_core::{Dictionary, GameData, GameView, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::craft;
use gde_ui::theme::{self as tk, Theme};

/// A chave do tipo de modificador (`craft::mod_type`) que a tela usa na estrela e ao abrir um tipo da pool: o da
/// primeira linha da família, naquele lado, cujo texto em inglês tem `texto`.
fn tipo(slug: &str, fam: &str, prefixo: bool, texto: &str) -> String {
    let data = gde_core::craft::class_data(slug).expect("a classe abre");
    let lado = if prefixo { gde_core::craft::Side::Prefix } else { gde_core::craft::Side::Suffix };
    let linha = data
        .mods
        .iter()
        .find(|linha| linha.fam == fam && linha.gen == lado && linha.en.contains(texto))
        .unwrap_or_else(|| panic!("{fam} ({texto}) em {slug}"));
    gde_core::craft::mod_type(linha).into_owned()
}

/// O id da linha de nível mais alto de uma família de sufixo da classe, para o "+" da pool pôr no item.
fn sufixo(slug: &str, fam: &str) -> String {
    let data = gde_core::craft::class_data(slug).expect("a classe abre");
    let linhas = data.mods.iter().filter(|linha| linha.fam == fam && linha.gen == gde_core::craft::Side::Suffix && linha.lvl <= 82);
    linhas.max_by_key(|linha| linha.lvl).unwrap_or_else(|| panic!("{fam} em {slug}")).id.clone()
}

/// Um arco copiado do jogo com o Ctrl+Alt+C. A última linha é inventada, para a cena mostrar a que não está nos dados.
const COLADO: &str = "Item Class: Bows\nRarity: Rare\nDoom Song\nHeavy Bow\n--------\nSockets: S \n--------\nItem Level: 82\n\
    --------\n{ Prefix Modifier \"Merciless\" (Tier: 1) — Damage, Physical, Attack }\n172(170-179)% increased Physical Damage\n\
    { Fractured Suffix Modifier \"of the Mongoose\" (Tier: 8) — Attribute }\n+7(5-8) to Dexterity\n\
    { Suffix Modifier \"of Nothing\" (Tier: 1) }\n+3 to Something Strange";

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("craft"), PathBuf::from);
    // Um segundo argumento guarda só as cenas de nome com esse começo (`-- <pasta> jewel`).
    let only = std::env::args().nth(2).unwrap_or_default();
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados embutidos");
    let scenes: [(&str, Vec<craft::Message>); 25] = [
        // O item colado do jogo, com um fraturado e uma linha que o leitor não reconhece, e o Annulment na mão.
        ("colado", vec![craft::Message::Pasted(craft::Sub::Bench, Some(COLADO.into())), craft::Message::Pick("annul".into())]),
        // O texto que não é de item: a bancada fica como estava, com o aviso embaixo do item.
        ("colado-recusado", vec![craft::Message::Pasted(craft::Sub::Bench, Some("qualquer coisa".into()))]),
        // O Auric Gold na mão, num amuleto com dois sufixos: cada modificador é um botão, e o clique marca aquele.
        (
            "forgemark",
            vec![
                craft::Message::Class("Amulets".into()),
                craft::Message::AddMod(sufixo("Amulets", "FireResistance")),
                craft::Message::AddMod(sufixo("Amulets", "ColdResistance")),
                craft::Message::Tab(MatTab::Forgemarks),
                craft::Message::Pick("forgemark:auric-gold".into()),
            ],
        ),
        // A marca à espera da reforja, com o botão Reforjar no fim do cartão.
        (
            "reforja",
            vec![
                craft::Message::Class("Amulets".into()),
                craft::Message::AddMod(sufixo("Amulets", "FireResistance")),
                craft::Message::Tab(MatTab::Forgemarks),
                craft::Message::Pick("forgemark:eternal-gold".into()),
                craft::Message::Apply,
            ],
        ),
        // Depois da reforja: a marca virou um fraturado, e o histórico tem o passo.
        (
            "reforjado",
            vec![
                craft::Message::Class("Amulets".into()),
                craft::Message::AddMod(sufixo("Amulets", "FireResistance")),
                craft::Message::Tab(MatTab::Forgemarks),
                craft::Message::Pick("forgemark:eternal-gold".into()),
                craft::Message::Apply,
                craft::Message::Reforge,
                craft::Message::Pane(craft::Pane::History),
            ],
        ),
        // O Bloodvial na mão, num amuleto com dois sufixos: cada sufixo é um botão, e o clique troca aquele.
        (
            "bloodvial",
            vec![
                craft::Message::Class("Amulets".into()),
                craft::Message::AddMod(sufixo("Amulets", "FireResistance")),
                craft::Message::AddMod(sufixo("Amulets", "ColdResistance")),
                craft::Message::Tab(MatTab::Bloodmarks),
                craft::Message::Pick("bloodvial:sevira".into()),
            ],
        ),
        // Depois da troca: com um sufixo só, o clique no item vale por ele, e o Bloodmark entra fraturado.
        (
            "bloodmark",
            vec![
                craft::Message::Class("Amulets".into()),
                craft::Message::AddMod(sufixo("Amulets", "FireResistance")),
                craft::Message::Tab(MatTab::Bloodmarks),
                craft::Message::Pick("bloodvial:rithva".into()),
                craft::Message::Apply,
            ],
        ),
        // O "+" de cada tier, que põe o modificador no item sem moeda.
        (
            "pool-mais",
            vec![
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Query("accuracy".into()),
                craft::Message::Toggle(tipo("Bows", "IncreasedAccuracy", true, "Accuracy")),
            ],
        ),
        (
            "chances",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("annul".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Target(tipo("Bows", "IncreasedAccuracy", true, "Accuracy")),
                craft::Message::Target(tipo("Bows", "LocalPhysicalDamagePercent", true, "Physical")),
            ],
        ),
        ("alquimia", vec![craft::Message::Pick("alchemy".into())]),
        ("classe", vec![craft::Message::Class("Body_Armours_str_dex".into())]),
        // Uma das classes da expansão de 02/12/2026, com a figura da base baixada do PoE2DB.
        ("classe-nova", vec![craft::Message::Class("One_Hand_Maces".into())]),
        ("inicio", vec![]),
        (
            "raro",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Toggle(tipo("Bows", "IncreasedAccuracy", true, "Accuracy")),
            ],
        ),
        (
            "varinha",
            vec![
                craft::Message::Class("Wands".into()),
                craft::Message::Pick("transmute".into()),
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Side(gde_core::craft::bench::SideFilter::Prefix),
                // A busca acha em inglês nos dois idiomas do jogo.
                craft::Message::Query("spell skills".into()),
                craft::Message::Toggle(tipo("Wands", "IncreaseSocketedGemLevel", true, "Cold Spell")),
                craft::Message::Target(tipo("Wands", "IncreaseSocketedGemLevel", true, "Fire Spell")),
            ],
        ),
        (
            "revelar",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("annul".into()),
                craft::Message::Apply,
                craft::Message::Pick("desecrate:Preserved Jawbone".into()),
                craft::Message::Apply,
                craft::Message::OpenReveal,
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Origin(craft::Origin::Desecrated),
            ],
        ),
        (
            "essencias",
            vec![
                craft::Message::Tab(MatTab::Essences),
                craft::Message::Pick("essence:Essence of Abrasion".into()),
                craft::Message::Origin(craft::Origin::Essence),
            ],
        ),
        ("pressagios", vec![craft::Message::Tab(MatTab::Omens), craft::Message::Omen("om-echoes")]),
        (
            "runas",
            vec![
                craft::Message::Tab(MatTab::Sockets),
                craft::Message::Pick("socket:0".into()),
                craft::Message::Apply,
                craft::Message::Pick("socket:1".into()),
                craft::Message::Apply,
                craft::Message::Pick("chaos".into()),
            ],
        ),
        (
            "historico",
            vec![
                craft::Message::Pick("transmute".into()),
                craft::Message::Apply,
                craft::Message::Pick("augment".into()),
                craft::Message::Apply,
                craft::Message::Pick("regal".into()),
                craft::Message::Apply,
                craft::Message::Pick("divine".into()),
                craft::Message::Apply,
                craft::Message::Pane(craft::Pane::History),
            ],
        ),
        (
            "ligas",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Tab(MatTab::Alloys),
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Origin(craft::Origin::Alloy),
            ],
        ),
        // Os jewels (02/01/2027): a aba das emoções com a de lado sorteado na mão, a pool sem pesos e o maior rótulo.
        (
            "jewel",
            vec![
                craft::Message::Class("Ruby".into()),
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Tab(MatTab::Emotions),
                craft::Message::Search("potent".into()),
                craft::Message::Pick("emotion:Potent Liquid Contempt".into()),
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Origin(craft::Origin::Emotion),
            ],
        ),
        // A joia rara copiada do jogo, no Planejador.
        (
            "jewel-planejador",
            vec![
                craft::Message::Sub(craft::Sub::Planner),
                craft::Message::Pasted(
                    craft::Sub::Planner,
                    Some(include_str!("../../gde-core/tests/itens/joia-rara-soul-bliss.txt").into()),
                ),
            ],
        ),
        (
            "jewel-antigo",
            vec![
                craft::Message::Class("Time-Lost_Sapphire".into()),
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("emotion:Ancient Potent Liquid Contempt".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Apply,
                craft::Message::Pick("chaos".into()),
                craft::Message::Pane(craft::Pane::Pool),
            ],
        ),
        (
            "estreita",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Target(tipo("Bows", "IncreasedAccuracy", true, "Accuracy")),
            ],
        ),
    ];
    for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = names;
        for (name, messages) in scenes.iter().filter(|(name, _)| name.starts_with(&only)) {
            let mut state = craft::State::default();
            let view = GameView { data: &data, lang, names };
            for message in messages {
                let _ = state.update(message.clone(), view, Instant::now());
            }
            // A janela padrão (ou a mínima), na escala de fábrica, sem o cabeçalho (65) e a barra de estado (35).
            let scale = config.app_scale() as f32;
            // As cenas do item colado e do Bloodvial usam uma janela mais alta, para os sufixos do cartão aparecerem sem rolar.
            let (width, height) = match *name {
                "estreita" => (1200.0, 680.0),
                "jewel" | "colado" | "bloodvial" | "bloodmark" | "forgemark" | "reforja" | "reforjado" => (1320.0, 1080.0),
                _ => (1320.0, 820.0),
            };
            let units = Size::new(width / scale, (height - 100.0) / scale);
            let theme = Theme::for_width(units.width).at(scale);
            let scene = craft::Scene { theme, dict: Dictionary::new(lang).with_game(names), pace: Pace::POSED, view };
            let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
            let file = dir.join(format!("{name}-{}.png", lang.tag()));
            image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
        }
    }
    println!("capturas em {}", dir.display());
}
