//! O que o jogador faz dentro do jogo: copiar um item, abrir um menu, mandar uma macro, procurar no vendedor.
//!
//! Porte do `clipboardTickInner()`, do `openMacroMenu()`, do `sendChatCommand()`, do `openRegexMenu()` e do
//! `pickRegex()` do `main.cjs`. Aqui é a
//! **sequência** — o que esperar, quanto, e em que ordem. O que aparece é regra do `gde-core`, quem aperta
//! tecla e lê a área de transferência é a camada de sistema, e quem desenha é o processo dos overlays.
//!
//! Nada aqui espera parado: o app chama [`InGame::tick`] de tempos em tempos, e cada espera é um instante
//! guardado. É o que deixa tudo isto testável, com um relógio e um sistema de mentira.
//!
//! # As regras que não podem se perder
//!
//! - **Uma tecla do jogador = uma ação.** Uma omnikey, um `Ctrl+Alt+C`; uma escolha, uma mensagem.
//! - **A área de transferência só é lida quando o jogador acabou de copiar algo com o jogo em foco.** O app
//!   sabe que houve uma cópia sem ler nada, e de que lado ela veio ([`Platform::copies`]); a que aconteceu
//!   fora do jogo é contada e nunca lida. A exceção é a macro, que guarda o que estava lá por meio segundo para devolver.
//! - **Nada do que é lido vai para o registro.**

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use gde_core::item::card::{self as item_card, CopiedItem, ItemCommand, ItemLink, Linger};
use gde_core::overlay::{Point, Rect, Screen};
use gde_core::macros;
use gde_core::regex_tools::saved as regex_saved;
use gde_core::{AppConfig, GameView};
use gde_platform::Platform;

use crate::overlays::{ItemFrame, MacroFrame, MenuFrame, RegexFrame, Spot};

/// Quanto a cópia leva para atravessar do jogo (X11) até o lado do Wayland. Lendo antes disso, viria o
/// texto anterior.
const CROSS: Duration = Duration::from_millis(60);

/// Se o texto lido é o mesmo de antes, pode ser que o novo ainda não tenha chegado: mais uma olhada.
const CROSS_AGAIN: Duration = Duration::from_millis(160);

/// Quanto tempo, depois da omnikey, o app fica atento à cópia.
const EXPECT: Duration = Duration::from_millis(1500);

/// O menu esquecido aberto fecha sozinho: enquanto ele está à vista, o teclado é dele.
const MENU_LIFE: Duration = Duration::from_secs(15);

/// Quanto o compositor tem para devolver o foco ao jogo depois de o menu fechar.
const RETURN: Duration = Duration::from_millis(900);

/// Quanto a seleção nova tem para chegar ao lado X11, que é onde o jogo a lê.
const REACH_GAME: Duration = Duration::from_millis(300);

/// Um respiro entre ela chegar e o `Ctrl+V`: o Wine ainda precisa notar.
const NOTICE: Duration = Duration::from_millis(40);

/// Quando o que estava na área de transferência volta para lá, como no app em Electron.
const RESTORE: Duration = Duration::from_millis(500);

/// Quanto o menu espera para voltar, para quem prefere que ele não feche ao escolher: o `Ctrl+F` e o `Ctrl+V`
/// têm de chegar ao jogo antes de ele tomar o teclado de novo.
const REOPEN: Duration = Duration::from_millis(220);

/// Enquanto a macro mexe na área de transferência, as trocas não são cópias do jogador.
const MUTE: Duration = Duration::from_secs(2);

/// O que o app empresta a cada chamada.
pub struct Scene<'a> {
    pub now: Instant,
    pub config: &'a AppConfig,
    pub view: GameView<'a>,
    /// O monitor do jogo, e o nome dele.
    pub screen: Screen,
    pub monitor: &'a str,
    /// O clique não chega aos overlays (`GamePlace::clicks_blocked`, que só o Linux liga): eles mandam usar as teclas.
    pub clicks_blocked: bool,
    /// O jogo está em foco (ou um menu nosso está por cima dele).
    pub focused: bool,
}

/// O que só o app pode fazer.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Abra este endereço no navegador.
    Open(String),
    /// O item copiado veio de um cliente em português.
    Portuguese,
    /// O jogador escolheu esta busca: o menu abre nela da próxima vez.
    LastRegex(String),
    /// Uma linha para o `debug.log`. Nunca o que foi copiado.
    Log(&'static str),
    /// O item que a checagem de preço pediu chegou: abra a janela de preço com ele, junto a este lugar.
    Price { text: String, locked: bool, spot: Spot, blocked: bool },
    /// O item que o comparador com o PoB2 pediu chegou: abra o card com ele, junto a este lugar.
    Pob { text: String, spot: Spot, blocked: bool },
    /// O "Buscar upgrade" do popup: abra a janela do Guia na busca de upgrades, com este item.
    Upgrade { text: String, class: String },
}

/// O popup à vista.
struct OpenItem {
    item: CopiedItem,
    /// O texto como o jogo copiou (no idioma do jogo): é o que o comparador recebe.
    raw: String,
    expanded: bool,
    since: Instant,
    /// Onde ele está, quando o overlay disser.
    rect: Option<Rect>,
    frame: ItemFrame,
}

struct OpenMenu {
    since: Instant,
    frame: MenuFrame,
}

/// Uma cópia por ler.
struct Reading {
    at: Instant,
    /// Já foi lida uma vez, e era o mesmo texto de antes.
    again: bool,
}

/// O que se está levando ao jogo.
enum Goal {
    /// Uma mensagem para o chat. O que estava na área de transferência volta depois.
    Chat { previous: Option<String> },
    /// Uma busca para o campo do vendedor. Ela **fica** na área de transferência, como no app em Electron: o jogador
    /// pode querer colar de novo. `again` = reabrir o menu no mesmo lugar depois.
    Search { again: Option<Spot> },
}

/// Em que ponto do caminho.
enum Stage {
    /// Esperando o foco voltar ao jogo. A mensagem só vai para a área de transferência depois disso; a busca
    /// já está lá, e `from` é a contagem de antes de ela entrar.
    Focus { text: Option<String>, from: Option<u64>, until: Instant },
    /// O texto está na área de transferência, a caminho do jogo.
    Crossing { from: Option<u64>, until: Instant },
    /// Chegou: falta o jogo notar.
    Settling { at: Instant },
    /// Enviada. Falta devolver o que estava na área de transferência.
    Restoring { at: Instant },
    /// Enviada. Falta o menu voltar.
    Reopening { at: Instant },
}

/// Uma coisa a caminho do jogo. Uma de cada vez.
struct Errand {
    goal: Goal,
    stage: Stage,
}

/// O que está acontecendo por cima do jogo.
#[derive(Default)]
pub struct InGame {
    /// A última cópia do lado do jogo. `None` = ainda não se sabe.
    seen: Option<u64>,
    reading: Option<Reading>,
    /// O resumo do último texto lido, para reconhecer o mesmo. Nunca o texto.
    last: Option<u64>,
    expecting: Option<Instant>,
    mute: Option<Instant>,
    item: Option<OpenItem>,
    menu: Option<OpenMenu>,
    /// O menu fechou, e o compositor está devolvendo o foco.
    returning: Option<Instant>,
    errand: Option<Errand>,
    serial: u64,
    effects: Vec<Effect>,
    /// A checagem de preço pediu a cópia: o próximo item lido vai para ela (`travada`, até quando).
    price: Option<(bool, Instant)>,
    /// O comparador com o PoB2 pediu a cópia: o próximo item lido vai para o card (até quando).
    pob: Option<Instant>,
}

/// O instante já chegou?
fn due(at: Instant, now: Instant) -> bool {
    now >= at
}

/// Todas as cópias, inclusive as que o próprio app faz.
fn all_copies(platform: &mut dyn Platform) -> Option<u64> {
    platform.copies().map(|copies| copies.all)
}

fn digest(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Onde o overlay abre: no mouse, ou no meio da tela se não dá para saber dele.
fn spot(platform: &mut dyn Platform, scene: &Scene<'_>) -> Spot {
    let screen = scene.screen;
    let inside = |p: &Point| p.x >= screen.x && p.x < screen.right() && p.y >= screen.y && p.y < screen.bottom();
    let cursor = platform
        .cursor()
        .filter(inside)
        .unwrap_or(Point { x: screen.x + screen.width / 2, y: screen.y + screen.height / 2 });
    Spot { monitor: scene.monitor.to_owned(), screen, scale: scene.config.hud.scale, cursor }
}

impl InGame {
    /// O popup que deve estar à vista.
    pub fn item_frame(&self) -> Option<&ItemFrame> {
        self.item.as_ref().map(|open| &open.frame)
    }

    /// O menu que deve estar à vista.
    pub fn menu_frame(&self) -> Option<&MenuFrame> {
        self.menu.as_ref().map(|open| &open.frame)
    }

    /// O menu de macros, se é ele que deve estar à vista.
    pub fn macro_frame(&self) -> Option<&MacroFrame> {
        match &self.menu.as_ref()?.frame {
            MenuFrame::Macros(frame) => Some(frame),
            MenuFrame::Regex(_) => None,
        }
    }

    /// O menu de regex, se é ele que deve estar à vista.
    pub fn regex_frame(&self) -> Option<&RegexFrame> {
        match &self.menu.as_ref()?.frame {
            MenuFrame::Regex(frame) => Some(frame),
            MenuFrame::Macros(_) => None,
        }
    }

    /// Há algo em andamento que não pode esperar o pulso do app.
    pub fn busy(&self) -> bool {
        self.reading.is_some()
            || self.price.is_some()
            || self.pob.is_some()
            || self.expecting.is_some()
            || self.item.is_some()
            || self.menu.is_some()
            || self.returning.is_some()
            || self.errand.is_some()
    }

    /// O menu está com o teclado (ou acabou de soltá-lo): para o sistema o jogo não está em foco, mas é nele
    /// que o jogador está. Sem isto, o HUD sumiria e o cronômetro pausaria a cada menu.
    pub fn holds_focus(&self) -> bool {
        self.menu.is_some() || self.returning.is_some()
    }

    /// O que o app tem de fazer por causa da última chamada.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn log(&mut self, text: &'static str) {
        self.effects.push(Effect::Log(text));
    }

    /// Outra janela tomou a frente do jogo. Onde o menu pega o teclado, ele fecha: não fica com o teclado dela. Onde as
    /// teclas dele acompanham o foco sozinhas (`keeps_menu`, o Windows), elas já são do outro programa, e o menu
    /// continua à vista até a escolha, o atalho de novo ou os 15 s sem escolha (decisão do mantenedor, 06/12/2026).
    pub fn other_window(&mut self, keeps_menu: bool) {
        if !keeps_menu && self.menu.take().is_some() {
            self.log("menu fechado: outra janela tomou a frente");
        }
        self.returning = None;
    }

    /// O processo dos overlays caiu ou o compositor fechou algo: nada disto está mais à vista.
    pub fn lost(&mut self, now: Instant) {
        self.item = None;
        if self.menu.take().is_some() {
            self.returning = Some(now + RETURN);
        }
    }

    // ── o popup de item ──

    /// A omnikey: um `Ctrl+Alt+C` no jogo. O popup aparece quando a cópia chegar.
    pub fn omnikey(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        if !scene.config.item_info.omnikey {
            return;
        }
        // O que foi copiado até aqui não interessa: só o que a tecla copiar.
        self.look(platform, scene);
        if platform.copy_item() {
            self.expecting = Some(scene.now + EXPECT);
            // Sem como contar as cópias, só resta olhar depois de dar tempo.
            if self.seen.is_none() && scene.config.item_info.enabled {
                self.reading = Some(Reading { at: scene.now + CROSS + CROSS_AGAIN, again: true });
            }
        }
    }

    /// Houve cópia nova? Marca para ler, se o jogador a fez dentro do jogo.
    fn look(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        let count = platform.copies().map(|copies| copies.game_side);
        let before = std::mem::replace(&mut self.seen, count);
        let (Some(count), Some(before)) = (count, before) else { return };
        if count == before {
            return;
        }
        let muted = self.mute.is_some_and(|until| scene.now < until);
        if !muted && scene.focused && (scene.config.item_info.enabled || self.price.is_some() || self.pob.is_some()) {
            self.reading = Some(Reading { at: scene.now + CROSS, again: false });
        }
    }

    /// Lê a cópia marcada, se já deu tempo.
    fn read(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        let Some(reading) = self.reading.take_if(|reading| due(reading.at, scene.now)) else { return };
        if !scene.focused {
            return;
        }
        let Some(text) = platform.clipboard_text() else { return };
        // O mesmo texto de antes: ou o jogador copiou o mesmo item, ou o novo ainda está a caminho.
        let found = digest(&text);
        if self.last == Some(found) && !reading.again {
            self.reading = Some(Reading { at: scene.now + CROSS_AGAIN, again: true });
            return;
        }
        self.last = Some(found);
        // A checagem de preço pediu esta cópia: o item vai para a janela de preço, e não para o popup.
        if let Some((locked, _)) = self.price.take() {
            if item_card::looks_like_item(&text) {
                if item_card::reveals_portuguese(&text, &scene.config.ui) {
                    self.effects.push(Effect::Portuguese);
                }
                self.expecting = None;
                self.item = None;
                let spot = spot(platform, scene);
                self.effects.push(Effect::Price { text, locked, spot, blocked: scene.clicks_blocked });
            }
            // O jogo não copiou um item (mouse em lugar vazio): o pedido acaba aqui, e nada abre.
            return;
        }
        // O comparador com o PoB2 pediu: o item vai para o card, que mora na janela de preço.
        if self.pob.take().is_some() {
            if item_card::looks_like_item(&text) {
                if item_card::reveals_portuguese(&text, &scene.config.ui) {
                    self.effects.push(Effect::Portuguese);
                }
                self.expecting = None;
                self.item = None;
                let spot = spot(platform, scene);
                self.effects.push(Effect::Pob { text, spot, blocked: scene.clicks_blocked });
            }
            return;
        }
        if !scene.config.item_info.enabled {
            return;
        }
        let Some(item) = CopiedItem::read(&text, scene.view.data) else { return };
        if item_card::reveals_portuguese(&text, &scene.config.ui) {
            self.effects.push(Effect::Portuguese);
        }
        self.expecting = None;
        self.show_item(item, text, platform, scene);
    }

    fn show_item(&mut self, item: CopiedItem, raw: String, platform: &mut dyn Platform, scene: &Scene<'_>) {
        self.serial += 1;
        let expanded = !scene.config.map_info.compact;
        let build = (item.is_equipment() && !item.is_waystone())
            .then(|| crate::overlays::BuildTiles { key: scene.config.hotkeys.pob_compare.trim().to_owned() });
        let frame = ItemFrame {
            serial: self.serial,
            card: item.card(scene.config, scene.view, expanded),
            lang: scene.config.ui.lang,
            names: scene.config.ui.game_names,
            motion: scene.config.motion(),
            spot: spot(platform, scene),
            clicks_blocked: scene.clicks_blocked,
            build,
        };
        self.item = Some(OpenItem { item, raw, expanded, since: scene.now, rect: None, frame });
    }

    /// Um ajuste mudou (idioma, notas, ligar e desligar): o que está à vista acompanha.
    pub fn refresh(&mut self, scene: &Scene<'_>) {
        if !scene.config.item_info.enabled {
            self.item = None;
        }
        if let Some(open) = &mut self.item {
            open.frame.card = open.item.card(scene.config, scene.view, open.expanded);
            open.frame.lang = scene.config.ui.lang;
            open.frame.names = scene.config.ui.game_names;
            open.frame.motion = scene.config.motion();
            if let Some(build) = &mut open.frame.build {
                scene.config.hotkeys.pob_compare.trim().clone_into(&mut build.key);
            }
        }
        let (lang, motion) = (scene.config.ui.lang, scene.config.motion());
        match self.menu.as_mut().map(|menu| &mut menu.frame) {
            Some(MenuFrame::Macros(frame)) => (frame.lang, frame.motion) = (lang, motion),
            Some(MenuFrame::Regex(frame)) => (frame.lang, frame.motion) = (lang, motion),
            None => {}
        }
    }

    /// Onde o overlay pôs o popup.
    pub fn item_placed(&mut self, rect: Rect) {
        if let Some(open) = &mut self.item {
            open.rect = Some(rect);
        }
    }

    /// O jogador clicou num pedaço do popup. A nota do modificador é da config, e quem a muda é o app.
    pub fn item_command(&mut self, command: &ItemCommand, scene: &Scene<'_>) {
        match command {
            ItemCommand::Open(link) => self.open_link(*link),
            ItemCommand::Fold => {
                if let Some(open) = &mut self.item {
                    open.expanded = !open.expanded;
                }
                self.refresh(scene);
            }
            ItemCommand::Rank(_) => self.refresh(scene),
            // Os botões "Na sua build": o item já foi copiado, então não há nova cópia; o popup sai da frente.
            ItemCommand::Compare => {
                if let Some(open) = self.item.take() {
                    let spot = open.frame.spot.clone();
                    self.effects.push(Effect::Pob { text: open.raw, spot, blocked: open.frame.clicks_blocked });
                }
            }
            ItemCommand::Upgrade => {
                if let Some(open) = self.item.take() {
                    self.effects.push(Effect::Upgrade { class: open.item.item_class().to_owned(), text: open.raw });
                }
            }
        }
    }

    /// Abre a página do item e fecha o popup, como no app em Electron.
    pub fn open_link(&mut self, link: ItemLink) {
        let Some(address) = self.item.as_ref().and_then(|open| open.item.address(link)) else { return };
        self.effects.push(Effect::Open(address));
        self.item = None;
    }

    // ── a checagem de preço ──

    /// O atalho da checagem de preço: copia o item debaixo do mouse, soltando antes as teclas do atalho. A
    /// janela abre quando a cópia chegar. Porte do `startPriceCheck()`.
    pub fn price_check(&mut self, locked: bool, platform: &mut dyn Platform, scene: &Scene<'_>) {
        // A tecla segurada repete o atalho: enquanto a cópia não chega, os outros apertos não contam.
        if self.price.is_some() || self.errand.is_some() || self.menu.is_some() {
            return;
        }
        // O que foi copiado até aqui não interessa: só o que a tecla copiar.
        self.look(platform, scene);
        let hotkeys = &scene.config.hotkeys;
        let accel = if locked { &hotkeys.price_locked } else { &hotkeys.price_check };
        // No "fecha sozinho" o Ctrl que o jogador segura não é apertado de novo. Mas só se ele segura mesmo: no
        // modo atalho do sistema a tecla registrada no desktop pode ser outra (F11, por exemplo), ou o jogador já
        // soltou; aí o app aperta o Ctrl+Alt inteiro, senão o jogo receberia só Alt+C e não copiaria.
        let keep = !locked && platform.holding(accel);
        if platform.copy_item_for_price(accel, keep) {
            self.price = Some((locked, scene.now + EXPECT));
            // Como no app em Electron: o popup de item sai da frente.
            self.item = None;
            if self.seen.is_none() {
                self.reading = Some(Reading { at: scene.now + CROSS + CROSS_AGAIN, again: true });
            }
        }
    }

    /// O atalho do comparador com o PoB2: copia o item debaixo do mouse, como a checagem de preço que fecha sozinha.
    /// O card abre quando a cópia chegar (`Effect::Pob`). Uma tecla do jogador, uma cópia: é a única ação no jogo.
    pub fn pob_compare(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        if self.pob.is_some() || self.price.is_some() || self.errand.is_some() || self.menu.is_some() {
            return;
        }
        self.look(platform, scene);
        let accel = &scene.config.hotkeys.pob_compare;
        let keep = platform.holding(accel);
        if platform.copy_item_for_price(accel, keep) {
            self.pob = Some(scene.now + EXPECT);
            self.item = None;
            if self.seen.is_none() {
                self.reading = Some(Reading { at: scene.now + CROSS + CROSS_AGAIN, again: true });
            }
        }
    }

    // ── os menus ──

    /// Um menu pode abrir agora? O jogo tem de estar em foco, ou outro menu nosso por cima dele. Com algo a
    /// caminho, não: o menu tiraria o foco do jogo no meio.
    fn may_open(&self, platform: &mut dyn Platform) -> bool {
        self.errand.is_none() && (self.menu.is_some() || platform.foreground().poe_focused)
    }

    fn show_menu(&mut self, frame: MenuFrame, now: Instant) {
        self.menu = Some(OpenMenu { since: now, frame });
        self.returning = None;
    }

    /// O atalho do menu de macros: abre, ou fecha o que está aberto.
    pub fn toggle_macros(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        if self.macro_frame().is_some() {
            return self.close_menu(scene.now);
        }
        if !self.may_open(platform) {
            return;
        }
        let rows = macros::menu_rows(&scene.config.macros);
        if rows.is_empty() {
            return self.log("menu de macros: nenhuma macro para mostrar");
        }
        self.serial += 1;
        let frame = MacroFrame {
            serial: self.serial,
            rows,
            key: scene.config.hotkeys.macro_menu.clone(),
            lang: scene.config.ui.lang,
            motion: scene.config.motion(),
            spot: spot(platform, scene),
        };
        self.show_menu(MenuFrame::Macros(frame), scene.now);
    }

    /// O atalho do menu de regex. Abre mesmo sem busca nenhuma: ele explica como criar.
    pub fn toggle_regex(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        if self.regex_frame().is_some() {
            return self.close_menu(scene.now);
        }
        if self.may_open(platform) {
            let spot = spot(platform, scene);
            self.open_regex(spot, scene);
        }
    }

    fn open_regex(&mut self, spot: Spot, scene: &Scene<'_>) {
        let items = regex_saved::menu_items(&scene.config.regex);
        self.serial += 1;
        let frame = RegexFrame {
            serial: self.serial,
            first: regex_saved::first_row(&items, &scene.config.regex.quick),
            items,
            key: scene.config.hotkeys.regex_menu.clone(),
            lang: scene.config.ui.lang,
            motion: scene.config.motion(),
            spot,
        };
        // Como no app em Electron: o popup de item sai da frente.
        self.item = None;
        self.show_menu(MenuFrame::Regex(frame), scene.now);
    }

    pub fn close_menu(&mut self, now: Instant) {
        if self.menu.take().is_some() {
            self.returning = Some(now + RETURN);
        }
    }

    /// O jogador escolheu uma macro: o menu fecha, o foco volta ao jogo e a mensagem vai.
    pub fn choose(&mut self, row: usize, scene: &Scene<'_>) {
        let command = self.macro_frame().and_then(|frame| frame.rows.get(row)).map(|row| row.command.clone());
        self.close_menu(scene.now);
        let Some(text) = command.as_deref().and_then(macros::chat_line) else { return };
        if self.errand.is_none() {
            let until = scene.now + RETURN;
            self.errand = Some(Errand {
                goal: Goal::Chat { previous: None },
                stage: Stage::Focus { text: Some(text), from: None, until },
            });
        }
    }

    /// O jogador escolheu uma busca: ela vai para a área de transferência e, se ele quiser, para o campo do
    /// vendedor.
    pub fn choose_regex(
        &mut self,
        id: &str,
        variant: usize,
        platform: &mut dyn Platform,
        scene: &Scene<'_>,
    ) {
        let Some(frame) = self.regex_frame() else { return };
        let text = frame.items.iter().find(|item| item.id == id).and_then(|item| item.variants.get(variant));
        let (Some(text), spot) = (text.cloned(), frame.spot.clone()) else { return };
        if self.errand.is_some() {
            return;
        }
        let quick = &scene.config.regex.quick;
        let from = all_copies(platform);
        self.mute = Some(scene.now + MUTE);
        self.reading = None;
        if !platform.set_clipboard_text(&text) {
            self.close_menu(scene.now);
            return self.log("menu de regex: a área de transferência recusou a busca");
        }
        if quick.remember && quick.last_id.as_deref() != Some(id) {
            self.effects.push(Effect::LastRegex(id.to_owned()));
        }
        // Para colar o teclado tem de voltar ao jogo: quem prefere o menu aberto o vê sumir e voltar.
        if quick.auto_paste {
            self.close_menu(scene.now);
            let until = scene.now + RETURN;
            self.errand = Some(Errand {
                goal: Goal::Search { again: (!quick.close_after).then_some(spot) },
                stage: Stage::Focus { text: None, from, until },
            });
        } else if quick.close_after {
            self.close_menu(scene.now);
        }
    }

    // ── o que vai para o jogo ──

    /// Manda a macro desta posição, sem menu (o atalho direto dela).
    pub fn run_macro(&mut self, row: usize, platform: &mut dyn Platform, scene: &Scene<'_>) {
        let rows = macros::menu_rows(&scene.config.macros);
        if let Some(item) = rows.get(row) {
            self.say(&item.command, platform, scene);
        }
    }

    /// O atalho do hideout.
    pub fn hideout(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        self.say(macros::HIDEOUT, platform, scene);
    }

    /// Manda um comando para o chat. Só com o jogo em foco agora, e uma coisa de cada vez.
    fn say(&mut self, command: &str, platform: &mut dyn Platform, scene: &Scene<'_>) {
        let Some(text) = macros::chat_line(command) else { return };
        if self.errand.is_some() || self.menu.is_some() {
            return;
        }
        if !platform.foreground().poe_focused {
            return self.log("macro de chat recusada: o PoE 2 não está em foco");
        }
        self.errand = self.put(text, platform, scene.now);
    }

    /// Põe o comando na área de transferência, guardando o que estava lá.
    fn put(&mut self, text: String, platform: &mut dyn Platform, now: Instant) -> Option<Errand> {
        self.mute = Some(now + MUTE);
        self.reading = None;
        let from = all_copies(platform);
        let previous = platform.clipboard_text();
        if !platform.set_clipboard_text(&text) {
            self.log("macro de chat: a área de transferência recusou o comando");
            return None;
        }
        let stage = Stage::Crossing { from, until: now + REACH_GAME };
        Some(Errand { goal: Goal::Chat { previous }, stage })
    }

    fn advance(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        let now = scene.now;
        let Some(Errand { goal, stage }) = self.errand.take() else { return };
        self.errand = match stage {
            Stage::Focus { text, from, until } => {
                if platform.foreground().poe_focused {
                    // O foco voltou: daqui em diante quem responde por ele é o sistema.
                    self.returning = None;
                    match text {
                        Some(text) => self.put(text, platform, now),
                        None => Some(Errand { goal, stage: Stage::Crossing { from, until: now + REACH_GAME } }),
                    }
                } else if due(until, now) {
                    self.log("o foco não voltou ao jogo: nada foi enviado");
                    None
                } else {
                    Some(Errand { goal, stage: Stage::Focus { text, from, until } })
                }
            }
            Stage::Crossing { from, until } => {
                let arrived = from.is_some() && all_copies(platform) != from;
                let stage = if arrived || due(until, now) {
                    Stage::Settling { at: now + NOTICE }
                } else {
                    Stage::Crossing { from, until }
                };
                Some(Errand { goal, stage })
            }
            Stage::Settling { at } if due(at, now) => self.send(goal, platform, now),
            Stage::Restoring { at } if due(at, now) => {
                if let Goal::Chat { previous } = goal {
                    self.restore(platform, previous, now);
                }
                None
            }
            Stage::Reopening { at } if due(at, now) => {
                // O jogador saiu do jogo nesse meio-tempo: o menu não volta por cima de outra janela.
                if let Goal::Search { again: Some(spot) } = goal {
                    if platform.foreground().poe_focused {
                        self.open_regex(spot, scene);
                    }
                }
                None
            }
            waiting => Some(Errand { goal, stage: waiting }),
        };
    }

    /// Aperta as teclas. Recusada (o foco saiu no meio), não há o que esperar.
    fn send(&mut self, goal: Goal, platform: &mut dyn Platform, now: Instant) -> Option<Errand> {
        match &goal {
            Goal::Chat { .. } => {
                let sent = platform.chat_paste();
                if sent {
                    self.log("macro de chat enviada");
                }
                Some(Errand { goal, stage: Stage::Restoring { at: if sent { now + RESTORE } else { now } } })
            }
            Goal::Search { again } => {
                let sent = platform.search_paste();
                if sent {
                    self.log("busca enviada ao campo do vendedor");
                }
                let reopens = sent && again.is_some();
                reopens.then_some(Errand { goal, stage: Stage::Reopening { at: now + REOPEN } })
            }
        }
    }

    fn restore(&mut self, platform: &mut dyn Platform, previous: Option<String>, now: Instant) {
        if let Some(previous) = previous {
            platform.set_clipboard_text(&previous);
        }
        // A devolução também é uma troca, e não uma cópia do jogador.
        self.mute = Some(now + RESTORE);
    }

    // ── o relógio ──

    /// Uma volta. O app chama a cada pulso, e mais depressa enquanto [`busy`](Self::busy).
    pub fn tick(&mut self, platform: &mut dyn Platform, scene: &Scene<'_>) {
        let now = scene.now;
        self.expecting.take_if(|until| due(*until, now));
        self.price.take_if(|(_, until)| due(*until, now));
        self.pob.take_if(|until| due(*until, now));
        self.returning.take_if(|until| due(*until, now));

        self.look(platform, scene);
        self.mute.take_if(|until| due(*until, now));
        self.read(platform, scene);

        if let Some(open) = &self.item {
            let age_ms = now.saturating_duration_since(open.since).as_millis() as u64;
            let linger = Linger { anchor: open.frame.spot.cursor, rect: open.rect, age_ms };
            if linger.over(platform.cursor(), scene.focused) {
                self.item = None;
            }
        }
        if self.menu.as_ref().is_some_and(|menu| due(menu.since + MENU_LIFE, now)) {
            self.log("menu fechado: ninguém escolheu");
            self.close_menu(now);
        }
        self.advance(platform, scene);
    }

    /// O app está saindo: o que era do jogador volta para a área de transferência.
    pub fn finish(&mut self, platform: &mut dyn Platform) {
        let previous = match self.errand.take().map(|errand| errand.goal) {
            Some(Goal::Chat { previous }) => previous,
            Some(Goal::Search { .. }) | None => None,
        };
        if let Some(previous) = previous {
            platform.set_clipboard_text(&previous);
        }
        self.item = None;
        self.menu = None;
    }
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;

    use std::sync::{Arc, Mutex};

    use gde_core::{GameData, UiLang};
    use gde_platform::platform::{Binding, HotkeyReport};
    use gde_platform::{Copies, Foreground, GamePlace};

    const ARMADURA: &str = include_str!("../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");
    const T15: &str = include_str!("../../gde-core/tests/itens/waystone-t15-barren-frontier.txt");

    /// O sistema de mentira: guarda o que o app pediu, e responde o que o teste mandar.
    #[derive(Default)]
    pub(crate) struct Estado {
        pub focado: bool,
        pub cursor: Option<Point>,
        pub copias: Option<Copies>,
        pub area: Option<String>,
        /// O que o app fez, na ordem.
        pub feito: Vec<String>,
        /// Escrever na área de transferência falha.
        pub recusa: bool,
        /// O que o jogo copia quando recebe o `Ctrl+Alt+C`.
        pub debaixo_do_mouse: Option<String>,
        /// O jogador segura os modificadores do atalho (o `holding`).
        pub segura: bool,
        /// A classe da janela da frente, quando não é o jogo (vazia = o sistema não diz qual é).
        pub classe: String,
        /// A janela da frente é do Guia.
        pub nossa: bool,
        /// As teclas do menu estão registradas como atalhos (`set_menu_keys`, o caminho do Windows).
        pub teclas_do_menu: bool,
        /// As teclas do menu acompanham o foco sozinhas (`menu_keys_follow_focus`, o Windows).
        pub teclas_seguem_o_foco: bool,
    }

    #[derive(Clone, Default)]
    pub(crate) struct Mentira(pub Arc<Mutex<Estado>>);

    impl Mentira {
        pub(crate) fn com(&self, muda: impl FnOnce(&mut Estado)) {
            muda(&mut self.0.lock().unwrap());
        }

        pub(crate) fn feito(&self) -> Vec<String> {
            self.0.lock().unwrap().feito.clone()
        }

        /// O jogo copia um texto.
        pub(crate) fn copia(&self, texto: &str) {
            self.com(|e| {
                e.area = Some(texto.to_owned());
                e.copias = e.copias.map(|n| Copies { all: n.all + 1, game_side: n.game_side + 1 });
            });
        }

        /// Um programa do Wayland copia um texto (o navegador, o gerenciador de senhas).
        pub(crate) fn copia_de_fora(&self, texto: &str) {
            self.com(|e| {
                e.area = Some(texto.to_owned());
                e.copias = e.copias.map(|n| Copies { all: n.all + 1, ..n });
            });
        }
    }

    impl Platform for Mentira {
        fn name(&self) -> &'static str {
            "mentira"
        }

        fn foreground(&mut self) -> Foreground {
            let estado = self.0.lock().unwrap();
            Foreground {
                available: true,
                poe_focused: estado.focado,
                class: estado.classe.clone(),
                ours: estado.nossa,
                ..Default::default()
            }
        }

        fn game_window_exists(&mut self) -> Option<bool> {
            Some(true)
        }

        fn game_place(&mut self) -> Option<GamePlace> {
            None
        }

        fn cursor(&mut self) -> Option<Point> {
            self.0.lock().unwrap().cursor
        }

        fn copies(&mut self) -> Option<Copies> {
            self.0.lock().unwrap().copias
        }

        fn set_extra_title(&mut self, _: &str) {}

        fn set_hotkeys(&mut self, _: &[Binding]) -> HotkeyReport {
            HotkeyReport::default()
        }

        fn copy_item(&mut self) -> bool {
            let (focado, texto) = {
                let mut e = self.0.lock().unwrap();
                e.feito.push("ctrl+alt+c".into());
                (e.focado, e.debaixo_do_mouse.clone())
            };
            if let Some(texto) = texto.filter(|_| focado) {
                self.copia(&texto);
            }
            focado
        }

        fn holding(&mut self, _: &str) -> bool {
            self.0.lock().unwrap().segura
        }

        fn copy_item_for_price(&mut self, accel: &str, keep: bool) -> bool {
            let (focado, texto) = {
                let mut e = self.0.lock().unwrap();
                e.feito.push(format!("preço {accel} {}", if keep { "segurando" } else { "soltando" }));
                (e.focado, e.debaixo_do_mouse.clone())
            };
            if let Some(texto) = texto.filter(|_| focado) {
                self.copia(&texto);
            }
            focado
        }

        fn chat_paste(&mut self) -> bool {
            let mut e = self.0.lock().unwrap();
            if !e.focado {
                return false;
            }
            // Com as teclas do menu no registro, o Enter da macro cairia no próprio Guia.
            let registro = if e.teclas_do_menu { " com as teclas do menu no registro" } else { "" };
            let colado = format!("cola {}{registro}", e.area.clone().unwrap_or_default());
            e.feito.push(colado);
            true
        }

        fn set_menu_keys(&mut self, on: bool) {
            self.0.lock().unwrap().teclas_do_menu = on;
        }

        fn menu_keys_follow_focus(&self) -> bool {
            self.0.lock().unwrap().teclas_seguem_o_foco
        }

        fn search_paste(&mut self) -> bool {
            let mut e = self.0.lock().unwrap();
            if !e.focado {
                return false;
            }
            let colado = format!("procura {}", e.area.clone().unwrap_or_default());
            e.feito.push(colado);
            true
        }

        fn clipboard_text(&mut self) -> Option<String> {
            let mut e = self.0.lock().unwrap();
            if !e.focado {
                return None;
            }
            e.feito.push("leu".into());
            e.area.clone()
        }

        fn set_clipboard_text(&mut self, text: &str) -> bool {
            let mut e = self.0.lock().unwrap();
            if e.recusa {
                return false;
            }
            e.feito.push(format!("pôs {text}"));
            e.area = Some(text.to_owned());
            e.copias = e.copias.map(|n| Copies { all: n.all + 1, ..n });
            true
        }

        fn idle_seconds(&mut self) -> Option<f64> {
            None
        }
    }

    /// O jogo em foco, o mouse no meio da tela, e um relógio que anda quando o teste manda.
    struct Mesa {
        jogo: InGame,
        sistema: Mentira,
        config: AppConfig,
        dados: GameData,
        agora: Instant,
        sem_clique: bool,
    }

    impl Mesa {
        fn nova() -> Self {
            let sistema = Mentira::default();
            sistema.com(|e| {
                e.focado = true;
                e.copias = Some(Copies { all: 10, game_side: 4 });
                e.cursor = Some(Point { x: 900, y: 500 });
                e.area = Some("a senha do banco".into());
            });
            let mut mesa = Self {
                jogo: InGame::default(),
                sistema,
                config: gde_core::config::prepare(None, UiLang::PtBr).config,
                dados: crate::game_data_once().clone(),
                agora: Instant::now(),
                sem_clique: false,
            };
            mesa.volta();
            mesa
        }

        /// Faz alguma coisa com a cena de agora.
        fn cena<R>(&mut self, acao: impl FnOnce(&mut InGame, &mut dyn Platform, &Scene<'_>) -> R) -> R {
            let focado = self.sistema.0.lock().unwrap().focado || self.jogo.holds_focus();
            let cena = Scene {
                now: self.agora,
                config: &self.config,
                view: self.dados.view(self.config.ui.lang, self.config.ui.game_names),
                screen: Screen::new(1920, 1080),
                monitor: "DP-1",
                clicks_blocked: self.sem_clique,
                focused: focado,
            };
            acao(&mut self.jogo, &mut self.sistema, &cena)
        }

        fn volta(&mut self) {
            self.cena(|jogo, sistema, cena| jogo.tick(sistema, cena));
        }

        /// Anda no tempo como o app: uma volta a cada 40 ms.
        fn anda(&mut self, ms: u64) {
            let fim = self.agora + Duration::from_millis(ms);
            while self.agora < fim {
                self.agora += Duration::from_millis(40);
                self.volta();
            }
        }

        fn omnikey(&mut self) {
            self.cena(|jogo, sistema, cena| jogo.omnikey(sistema, cena));
        }

        fn menu(&mut self) {
            self.cena(|jogo, sistema, cena| jogo.toggle_macros(sistema, cena));
        }

        fn escolhe(&mut self, linha: usize) {
            self.cena(|jogo, _, cena| jogo.choose(linha, cena));
        }

        fn regex(&mut self) {
            self.cena(|jogo, sistema, cena| jogo.toggle_regex(sistema, cena));
        }

        fn escolhe_busca(&mut self, id: &str, variacao: usize) {
            self.cena(|jogo, sistema, cena| jogo.choose_regex(id, variacao, sistema, cena));
        }

        /// Duas favoritas, a segunda com duas variações.
        fn com_buscas(mut self) -> Self {
            let busca = |id: &str, variants: &[&str]| gde_core::config::SavedString {
                id: id.into(),
                name: id.into(),
                variants: variants.iter().map(|v| (*v).to_owned()).collect(),
                fav: Some(true),
                ..Default::default()
            };
            self.config.regex.saved = vec![busca("a", &["\"boo\""]), busca("b", &["\"v1\"", "\"v2\""])];
            self
        }

        fn procurados(&self) -> Vec<String> {
            self.sistema.feito().into_iter().filter(|f| f.starts_with("procura ")).collect()
        }

        fn focado(&mut self, focado: bool) {
            self.sistema.com(|e| e.focado = focado);
        }

        fn leituras(&self) -> usize {
            self.sistema.feito().iter().filter(|f| *f == "leu").count()
        }

        fn colados(&self) -> Vec<String> {
            self.sistema.feito().into_iter().filter(|f| f.starts_with("cola ")).collect()
        }

        fn area(&self) -> Option<String> {
            self.sistema.0.lock().unwrap().area.clone()
        }
    }

    // ── a área de transferência ──

    /// **O app nunca lê o que o jogador copiou fora do jogo**, nem depois de voltar para ele.
    #[test]
    fn o_que_foi_copiado_fora_do_jogo_nunca_e_lido() {
        let mut mesa = Mesa::nova();
        mesa.anda(2000);
        assert_eq!(mesa.leituras(), 0, "ao ligar não se lê o que já estava lá");

        mesa.focado(false);
        mesa.anda(500);
        mesa.sistema.copia("outra senha");
        mesa.anda(500);
        mesa.focado(true);
        mesa.anda(3000);
        assert_eq!(mesa.leituras(), 0, "voltou ao jogo: a cópia de fora continua sem ser lida");
    }

    /// Copiou no navegador e voltou ao jogo **antes de o app olhar**: a hora não diz que a cópia é de fora, mas
    /// o lado de onde ela veio diz.
    #[test]
    fn a_copia_de_fora_nao_e_lida_nem_voltando_depressa() {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia_de_fora("a senha do banco");
        mesa.anda(2000);
        assert_eq!(mesa.leituras(), 0);
        mesa.sistema.copia(ARMADURA);
        mesa.anda(200);
        assert!(mesa.jogo.item_frame().is_some(), "e a do jogo continua valendo");
    }

    /// Copiado no jogo e o jogador saiu antes de o app olhar: também não se lê.
    #[test]
    fn quem_sai_do_jogo_antes_da_leitura_nao_e_lido() {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia(ARMADURA);
        mesa.volta();
        mesa.focado(false);
        mesa.anda(500);
        assert_eq!(mesa.leituras(), 0);
        assert!(mesa.jogo.item_frame().is_none());
    }

    #[test]
    fn copiar_um_item_no_jogo_abre_o_popup_ao_lado_do_mouse() {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia(ARMADURA);
        mesa.anda(200);
        let frame = mesa.jogo.item_frame().expect("o popup abre");
        assert_eq!(frame.spot.cursor, Point { x: 900, y: 500 });
        assert_eq!(frame.spot.monitor, "DP-1");
        assert_eq!(mesa.leituras(), 1, "uma cópia, uma leitura");
        assert!(mesa.jogo.take_effects().is_empty());
    }

    /// Texto que não é item é esquecido na hora: nem popup, nem registro.
    #[test]
    fn texto_que_nao_e_item_nao_vira_nada() {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia("um texto qualquer do chat");
        mesa.anda(500);
        assert!(mesa.jogo.item_frame().is_none());
        assert!(mesa.jogo.take_effects().is_empty(), "e nada vai para o registro");
    }

    #[test]
    fn desligado_nas_configuracoes_nada_e_lido() {
        let mut mesa = Mesa::nova();
        mesa.config.item_info.enabled = false;
        mesa.sistema.copia(ARMADURA);
        mesa.anda(500);
        assert_eq!(mesa.leituras(), 0);
        assert!(mesa.jogo.item_frame().is_none());
    }

    // ── a omnikey ──

    #[test]
    fn a_omnikey_copia_uma_vez_e_o_popup_aparece() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.debaixo_do_mouse = Some(T15.into()));
        mesa.omnikey();
        assert!(mesa.jogo.busy(), "o app fica atento à cópia");
        mesa.anda(300);
        assert!(mesa.jogo.item_frame().is_some());
        assert_eq!(mesa.sistema.feito().iter().filter(|f| *f == "ctrl+alt+c").count(), 1);
    }

    /// O mouse não estava em cima de nada: o jogo não copia, e o item de antes não reaparece.
    #[test]
    fn a_omnikey_no_vazio_nao_mostra_o_item_de_antes() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.area = Some(ARMADURA.into()));
        mesa.omnikey();
        mesa.anda(3000);
        assert!(mesa.jogo.item_frame().is_none());
        assert_eq!(mesa.leituras(), 0);
        assert!(!mesa.jogo.busy(), "e o app volta a dormir");
    }

    #[test]
    fn a_omnikey_fora_do_jogo_nao_faz_nada() {
        let mut mesa = Mesa::nova();
        mesa.focado(false);
        mesa.sistema.com(|e| e.debaixo_do_mouse = Some(T15.into()));
        mesa.omnikey();
        mesa.anda(2000);
        assert!(mesa.jogo.item_frame().is_none());
        assert_eq!(mesa.leituras(), 0);
    }

    #[test]
    fn a_omnikey_desligada_nao_manda_tecla() {
        let mut mesa = Mesa::nova();
        mesa.config.item_info.omnikey = false;
        mesa.omnikey();
        assert!(mesa.sistema.feito().is_empty());
    }

    /// Sem como contar as cópias (sem X11), a omnikey ainda funciona: é a única leitura que sobra.
    #[test]
    fn sem_contar_as_copias_a_omnikey_ainda_le() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| {
            e.copias = None;
            e.debaixo_do_mouse = Some(T15.into());
        });
        mesa.volta();
        mesa.anda(1000);
        assert_eq!(mesa.leituras(), 0, "sem a tecla não se lê nada");
        mesa.omnikey();
        mesa.anda(500);
        assert!(mesa.jogo.item_frame().is_some());
    }

    /// O X caiu e voltou com outra contagem: isso não é uma cópia.
    #[test]
    fn a_contagem_que_recomeca_nao_e_uma_copia() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.copias = None);
        mesa.anda(200);
        mesa.sistema.com(|e| e.copias = Some(Copies::default()));
        mesa.anda(500);
        assert_eq!(mesa.leituras(), 0);
    }

    /// O texto novo ainda não tinha atravessado do jogo: o app olha de novo em vez de mostrar o item velho.
    #[test]
    fn o_texto_atrasado_nao_mostra_o_item_velho() {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia(ARMADURA);
        mesa.anda(200);
        let velho = mesa.jogo.item_frame().unwrap().serial;

        // A contagem muda antes do texto.
        mesa.sistema.com(|e| e.copias = Some(Copies { all: 50, game_side: 50 }));
        mesa.anda(120);
        assert_eq!(mesa.jogo.item_frame().unwrap().serial, velho, "o mesmo texto: espera mais um pouco");
        mesa.sistema.com(|e| e.area = Some(T15.into()));
        mesa.anda(300);
        let novo = mesa.jogo.item_frame().unwrap();
        assert_ne!(novo.serial, velho);
        assert!(matches!(novo.card, item_card::ItemCard::Waystone(_)));
    }

    /// Copiar o mesmo item de novo abre o popup de novo: o jogador pode tê-lo perdido de vista.
    #[test]
    fn copiar_o_mesmo_item_de_novo_reabre() {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia(ARMADURA);
        mesa.anda(200);
        let velho = mesa.jogo.item_frame().unwrap().serial;
        mesa.sistema.copia(ARMADURA);
        mesa.anda(500);
        assert_ne!(mesa.jogo.item_frame().unwrap().serial, velho);
    }

    // ── o popup à vista ──

    fn com_popup(raw: &str) -> Mesa {
        let mut mesa = Mesa::nova();
        mesa.sistema.copia(raw);
        mesa.anda(200);
        assert!(mesa.jogo.item_frame().is_some());
        mesa
    }

    #[test]
    fn o_popup_some_com_o_mouse_longe_ou_sem_o_foco() {
        let mut mesa = com_popup(ARMADURA);
        mesa.sistema.com(|e| e.cursor = Some(Point { x: 900, y: 800 }));
        mesa.anda(80);
        assert!(mesa.jogo.item_frame().is_none());

        let mut mesa = com_popup(ARMADURA);
        mesa.focado(false);
        mesa.anda(80);
        assert!(mesa.jogo.item_frame().is_none());
        assert!(!mesa.jogo.busy());
    }

    #[test]
    fn com_o_mouse_em_cima_o_popup_fica() {
        let mut mesa = com_popup(ARMADURA);
        mesa.jogo.item_placed(Rect { x: 928, y: 380, width: 378, height: 600 });
        mesa.sistema.com(|e| e.cursor = Some(Point { x: 1200, y: 900 }));
        mesa.anda(40_000);
        assert!(mesa.jogo.item_frame().is_some(), "passou dos 30 s, mas o mouse está nele");
    }

    #[test]
    fn o_botao_abre_a_pagina_e_fecha_o_popup() {
        let mut mesa = com_popup(ARMADURA);
        mesa.cena(|jogo, _, cena| jogo.item_command(&ItemCommand::Open(ItemLink::Db), cena));
        let efeitos = mesa.jogo.take_effects();
        assert!(
            matches!(efeitos.as_slice(), [Effect::Open(u)] if u.starts_with("https://poe2db.tw/us/")),
            "{efeitos:?}"
        );
        assert!(mesa.jogo.item_frame().is_none());
        // Sem popup, o atalho do botão não abre nada.
        mesa.jogo.open_link(ItemLink::Wiki);
        assert!(mesa.jogo.take_effects().is_empty());
    }

    #[test]
    fn abrir_a_lista_nao_troca_o_popup() {
        let mut mesa = com_popup(T15);
        let antes = mesa.jogo.item_frame().unwrap().clone();
        mesa.cena(|jogo, _, cena| jogo.item_command(&ItemCommand::Fold, cena));
        let depois = mesa.jogo.item_frame().unwrap();
        assert_eq!(depois.serial, antes.serial);
        assert_ne!(depois.card, antes.card);
        mesa.cena(|jogo, _, cena| jogo.item_command(&ItemCommand::Fold, cena));
        assert_eq!(mesa.jogo.item_frame().unwrap().card, antes.card);
    }

    /// Quem desligou o modo compacto vê a lista aberta desde o começo.
    #[test]
    fn sem_o_modo_compacto_a_lista_nasce_aberta() {
        let mut mesa = Mesa::nova();
        mesa.config.map_info.compact = false;
        mesa.sistema.copia(T15);
        mesa.anda(200);
        let item_card::ItemCard::Waystone(card) = &mesa.jogo.item_frame().unwrap().card else {
            panic!("waystone")
        };
        assert!(card.expanded);
    }

    #[test]
    fn a_nota_nova_aparece_no_popup_aberto() {
        let mut mesa = com_popup(T15);
        let item_card::ItemCard::Waystone(card) = mesa.jogo.item_frame().unwrap().card.clone() else {
            panic!("waystone")
        };
        let id = card.rest[0].id.clone();
        for _ in 0..4 {
            item_card::cycle_rank(&mut mesa.config, &id);
        }
        mesa.cena(|jogo, _, cena| jogo.item_command(&ItemCommand::Rank(id), cena));
        let item_card::ItemCard::Waystone(card) = &mesa.jogo.item_frame().unwrap().card else {
            panic!("waystone")
        };
        assert_eq!(card.risk, item_card::Risk::High);
    }

    #[test]
    fn desligar_com_o_popup_aberto_fecha() {
        let mut mesa = com_popup(ARMADURA);
        mesa.config.item_info.enabled = false;
        mesa.cena(|jogo, _, cena| jogo.refresh(cena));
        assert!(mesa.jogo.item_frame().is_none());
    }

    #[test]
    fn o_item_em_portugues_avisa_o_app() {
        let mut mesa = Mesa::nova();
        mesa.config.ui.game_names = gde_core::config::GameNames::En;
        mesa.config.ui.game_names_manual = None;
        mesa.sistema.copia("Classe do Item: Pedras-guia\nRaridade: Raro\nX\nPedra-guia (Nível 15)\n--------\n");
        mesa.anda(200);
        assert_eq!(mesa.jogo.take_effects(), [Effect::Portuguese]);
        assert!(mesa.jogo.item_frame().is_some());
    }

    /// O mouse fora do monitor do jogo (ou sem resposta) abre o popup no meio da tela.
    #[test]
    fn sem_saber_do_mouse_abre_no_meio_da_tela() {
        for cursor in [None, Some(Point { x: 5000, y: 10 })] {
            let mut mesa = Mesa::nova();
            mesa.sistema.com(|e| e.cursor = cursor);
            mesa.menu();
            assert_eq!(mesa.jogo.macro_frame().unwrap().spot.cursor, Point { x: 960, y: 540 });
        }
    }

    // ── o menu ──

    #[test]
    fn o_menu_abre_e_fecha_no_mesmo_atalho() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        let frame = mesa.jogo.macro_frame().expect("abre");
        assert_eq!(frame.rows.len(), 6);
        assert_eq!(frame.key, "F3");
        assert!(mesa.jogo.holds_focus());
        mesa.menu();
        assert!(mesa.jogo.macro_frame().is_none());
        assert!(mesa.jogo.holds_focus(), "o compositor ainda está devolvendo o foco");
        mesa.anda(1200);
        assert!(!mesa.jogo.holds_focus());
        assert!(mesa.sistema.feito().is_empty(), "abrir e fechar não manda nada");
    }

    #[test]
    fn o_menu_so_abre_com_o_jogo_em_foco_e_com_macro() {
        let mut mesa = Mesa::nova();
        mesa.focado(false);
        mesa.menu();
        assert!(mesa.jogo.macro_frame().is_none());
        mesa.focado(true);
        mesa.config.macros.items.clear();
        mesa.menu();
        assert!(mesa.jogo.macro_frame().is_none());
    }

    /// Enquanto o menu está à vista o teclado é dele: esquecido, ele solta sozinho.
    #[test]
    fn o_menu_esquecido_fecha_sozinho() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.focado(false);
        mesa.anda(14_000);
        assert!(mesa.jogo.macro_frame().is_some());
        mesa.anda(1500);
        assert!(mesa.jogo.macro_frame().is_none());
        assert!(mesa.sistema.feito().is_empty());
    }

    /// Escolher fecha o menu, espera o foco voltar ao jogo e manda **uma** mensagem.
    #[test]
    fn escolher_manda_uma_mensagem_depois_de_o_foco_voltar() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        // O menu está com o teclado: para o sistema, o jogo não está em foco.
        mesa.focado(false);
        mesa.anda(500);
        mesa.escolhe(1);
        assert!(mesa.jogo.macro_frame().is_none());
        mesa.anda(200);
        assert!(mesa.sistema.feito().is_empty(), "nada sai antes de o foco voltar");
        mesa.focado(true);
        mesa.anda(3000);
        assert_eq!(mesa.colados(), ["cola /exit"]);
        assert_eq!(mesa.area().as_deref(), Some("a senha do banco"), "o que era do jogador voltou");
        assert!(mesa.jogo.item_frame().is_none());
        assert!(!mesa.jogo.busy());
    }

    #[test]
    fn se_o_foco_nao_volta_nada_e_enviado() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.focado(false);
        mesa.escolhe(0);
        mesa.anda(5000);
        mesa.focado(true);
        mesa.anda(5000);
        assert!(mesa.sistema.feito().is_empty(), "a escolha velha não vale mais");
    }

    /// Segurar o número, ou clicar e teclar junto, não manda duas.
    #[test]
    fn escolher_duas_vezes_manda_uma_so() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.escolhe(0);
        mesa.escolhe(1);
        mesa.escolhe(0);
        mesa.anda(3000);
        assert_eq!(mesa.colados(), ["cola /hideout"]);
    }

    /// Onde o menu pega o teclado (fora do Windows).
    #[test]
    fn outra_janela_na_frente_fecha_o_menu() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.jogo.other_window(false);
        assert!(mesa.jogo.macro_frame().is_none());
        assert!(!mesa.jogo.holds_focus(), "o foco é da outra janela");
    }

    /// No Windows as teclas do menu acompanham o foco sozinhas: com outro programa na frente, o menu continua à vista
    /// até fechar sozinho, e nada vai para lugar nenhum.
    #[test]
    fn no_windows_outra_janela_na_frente_nao_fecha_o_menu() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.focado(false);
        mesa.jogo.other_window(true);
        assert!(mesa.jogo.macro_frame().is_some(), "o menu continua à vista");
        mesa.anda(14_000);
        assert!(mesa.jogo.macro_frame().is_some());
        mesa.anda(1_100);
        assert!(mesa.jogo.macro_frame().is_none(), "ninguém escolheu em 15 s");
        assert!(mesa.sistema.feito().is_empty());
    }

    /// A macro escolhida com outro programa na frente (pelo mouse, no Windows) não vai para ele: espera o jogo voltar.
    #[test]
    fn a_macro_escolhida_com_outro_programa_na_frente_nao_vai_para_ele() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.focado(false);
        mesa.jogo.other_window(true);
        mesa.escolhe(0);
        mesa.anda(3000);
        assert!(mesa.sistema.feito().is_empty(), "o foco não voltou ao jogo");
    }

    #[test]
    fn a_queda_do_processo_fecha_tudo() {
        let mut mesa = com_popup(ARMADURA);
        mesa.menu();
        let agora = mesa.agora;
        mesa.jogo.lost(agora);
        assert!(mesa.jogo.item_frame().is_none() && mesa.jogo.macro_frame().is_none());
    }

    /// O número que o menu não tem não manda nada, e o menu fecha.
    #[test]
    fn escolha_que_nao_existe_nao_manda_nada() {
        let mut mesa = Mesa::nova();
        mesa.menu();
        mesa.escolhe(99);
        mesa.anda(3000);
        assert!(mesa.sistema.feito().is_empty());
    }

    // ── o menu de regex ──

    #[test]
    fn o_menu_de_regex_abre_e_fecha_no_mesmo_atalho() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.regex();
        let frame = mesa.jogo.regex_frame().expect("abre");
        assert_eq!((frame.items.len(), frame.first, frame.key.as_str()), (2, 0, "F6"));
        assert!(mesa.jogo.macro_frame().is_none() && mesa.jogo.holds_focus());
        mesa.regex();
        assert!(mesa.jogo.regex_frame().is_none());
        assert!(mesa.sistema.feito().is_empty(), "abrir e fechar não manda nada");
    }

    /// Escolher põe a busca na área de transferência, espera o foco e cola **uma** vez. Nada é lido, e a busca
    /// fica lá: o jogador pode querer colar de novo.
    #[test]
    fn escolher_uma_busca_cola_no_vendedor_depois_de_o_foco_voltar() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.regex();
        mesa.focado(false);
        mesa.anda(400);
        mesa.escolhe_busca("b", 1);
        assert!(mesa.jogo.regex_frame().is_none());
        assert_eq!(mesa.jogo.take_effects(), [Effect::LastRegex("b".into())]);
        mesa.anda(200);
        assert_eq!(mesa.sistema.feito(), ["pôs \"v2\""], "a tecla só sai com o foco de volta");
        mesa.focado(true);
        mesa.anda(3000);
        assert_eq!(mesa.sistema.feito(), ["pôs \"v2\"", "procura \"v2\""]);
        assert_eq!(mesa.area().as_deref(), Some("\"v2\""));
        assert!(!mesa.jogo.busy());
    }

    #[test]
    fn sem_colar_a_busca_so_vai_para_a_area_de_transferencia() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.config.regex.quick.auto_paste = false;
        mesa.regex();
        mesa.escolhe_busca("a", 0);
        assert!(mesa.jogo.regex_frame().is_none());
        mesa.anda(3000);
        assert_eq!(mesa.sistema.feito(), ["pôs \"boo\""]);

        // E com o menu que não fecha, ele fica.
        mesa.config.regex.quick.close_after = false;
        mesa.regex();
        mesa.escolhe_busca("a", 0);
        assert!(mesa.jogo.regex_frame().is_some());
    }

    /// Quem prefere o menu aberto: para colar o teclado tem de ir ao jogo, então ele some e volta no lugar.
    #[test]
    fn o_menu_que_nao_fecha_volta_no_mesmo_lugar() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.config.regex.quick.close_after = false;
        mesa.regex();
        let antes = mesa.jogo.regex_frame().unwrap().clone();
        mesa.sistema.com(|e| e.cursor = Some(Point { x: 10, y: 10 }));
        mesa.escolhe_busca("a", 0);
        mesa.anda(120);
        assert!(mesa.jogo.regex_frame().is_none(), "a tecla é do jogo agora");
        mesa.anda(1000);
        assert_eq!(mesa.procurados().len(), 1);
        let depois = mesa.jogo.regex_frame().expect("voltou");
        assert_eq!(depois.spot, antes.spot, "onde estava, e não onde o mouse foi parar");
        assert_ne!(depois.serial, antes.serial);
        assert_eq!(depois.first, 0);
    }

    /// Saiu do jogo no meio: o menu não volta por cima de outra janela, e nada é colado nela.
    #[test]
    fn sair_do_jogo_no_meio_nao_cola_nem_reabre() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.config.regex.quick.close_after = false;
        mesa.regex();
        mesa.escolhe_busca("a", 0);
        mesa.focado(false);
        mesa.anda(3000);
        assert!(mesa.procurados().is_empty());
        assert!(mesa.jogo.regex_frame().is_none());
        assert!(!mesa.jogo.busy());
    }

    #[test]
    fn se_a_area_recusa_a_busca_nada_e_colado() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.sistema.com(|e| e.recusa = true);
        mesa.regex();
        mesa.escolhe_busca("a", 0);
        mesa.anda(3000);
        assert!(mesa.procurados().is_empty(), "colaria a senha no vendedor");
    }

    #[test]
    fn escolha_de_busca_que_nao_existe_nao_faz_nada() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.escolhe_busca("a", 0);
        mesa.regex();
        mesa.escolhe_busca("z", 0);
        mesa.escolhe_busca("b", 9);
        mesa.anda(500);
        assert!(mesa.sistema.feito().is_empty());
        assert!(mesa.jogo.regex_frame().is_some(), "o menu continua à espera");
    }

    #[test]
    fn a_ultima_escolhida_so_e_lembrada_se_o_jogador_quiser() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.config.regex.quick.remember = false;
        mesa.regex();
        mesa.escolhe_busca("b", 0);
        assert!(mesa.jogo.take_effects().is_empty());
        mesa.anda(3000);

        mesa.config.regex.quick.remember = true;
        mesa.config.regex.quick.last_id = Some("b".into());
        mesa.regex();
        assert_eq!(mesa.jogo.regex_frame().unwrap().first, 1);
        mesa.jogo.take_effects();
        mesa.escolhe_busca("b", 0);
        assert!(mesa.jogo.take_effects().is_empty(), "já era ela: não regrava o arquivo");
    }

    /// Um menu de cada vez: abrir um fecha o outro, e o de regex tira o popup de item da frente.
    #[test]
    fn so_ha_um_menu_por_vez() {
        let mut mesa = com_popup(ARMADURA).com_buscas();
        mesa.menu();
        // O menu de macros está com o teclado: para o sistema, o jogo não está em foco.
        mesa.focado(false);
        mesa.regex();
        assert!(mesa.jogo.macro_frame().is_none() && mesa.jogo.regex_frame().is_some());
        assert!(mesa.jogo.item_frame().is_none());
        mesa.menu();
        assert!(mesa.jogo.macro_frame().is_some() && mesa.jogo.regex_frame().is_none());
    }

    /// Com algo a caminho do jogo, um menu tiraria o foco dele no meio.
    #[test]
    fn com_algo_a_caminho_nenhum_menu_abre() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.regex();
        mesa.menu();
        assert!(mesa.jogo.regex_frame().is_none() && mesa.jogo.macro_frame().is_none());
        mesa.anda(3000);
        mesa.regex();
        assert!(mesa.jogo.regex_frame().is_some());
    }

    /// Sem busca nenhuma o menu abre e explica como criar; com outra coisa em foco, não abre.
    #[test]
    fn o_menu_de_regex_vazio_abre_e_fora_do_jogo_nao() {
        let mut mesa = Mesa::nova();
        mesa.config.regex.saved.clear();
        mesa.focado(false);
        mesa.regex();
        assert!(mesa.jogo.regex_frame().is_none());
        mesa.focado(true);
        mesa.regex();
        assert!(mesa.jogo.regex_frame().unwrap().items.is_empty());
    }

    /// A busca que o app põe na área de transferência não é um item copiado, nem mesmo se parecer com um.
    #[test]
    fn a_busca_posta_pelo_app_nao_abre_o_popup() {
        let mut mesa = Mesa::nova().com_buscas();
        mesa.config.regex.saved[0].variants = vec![ARMADURA.chars().take(400).collect()];
        mesa.regex();
        mesa.escolhe_busca("a", 0);
        mesa.anda(5000);
        assert!(mesa.jogo.item_frame().is_none());
        assert_eq!(mesa.leituras(), 0);
    }

    // ── a mensagem ──

    #[test]
    fn a_ordem_da_mensagem_e_guarda_poe_cola_devolve() {
        let mut mesa = Mesa::nova();
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.anda(3000);
        assert_eq!(
            mesa.sistema.feito(),
            ["leu", "pôs /hideout", "cola /hideout", "pôs a senha do banco"]
        );
        assert!(mesa.jogo.item_frame().is_none());
    }

    /// Guardar um item na área de transferência e mandar uma macro não abre o popup dele ao devolver.
    #[test]
    fn a_macro_nao_abre_o_popup_do_que_estava_copiado() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.area = Some(ARMADURA.into()));
        mesa.cena(|jogo, sistema, cena| jogo.run_macro(0, sistema, cena));
        mesa.anda(5000);
        assert_eq!(mesa.area().as_deref(), Some(ARMADURA));
        assert!(mesa.jogo.item_frame().is_none());
        // E depois disso a próxima cópia do jogador volta a valer.
        mesa.sistema.copia(T15);
        mesa.anda(500);
        assert!(mesa.jogo.item_frame().is_some());
    }

    #[test]
    fn macro_fora_do_jogo_e_recusada_sem_tocar_em_nada() {
        let mut mesa = Mesa::nova();
        mesa.focado(false);
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.anda(2000);
        assert!(mesa.sistema.feito().is_empty());
    }

    /// O jogador saiu do jogo no meio: a tecla é recusada e o que era dele volta já.
    #[test]
    fn sair_do_jogo_no_meio_devolve_sem_colar() {
        let mut mesa = Mesa::nova();
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.focado(false);
        mesa.anda(1000);
        assert!(mesa.colados().is_empty());
        assert_eq!(mesa.area().as_deref(), Some("a senha do banco"));
    }

    #[test]
    fn duas_macros_seguidas_mandam_uma_de_cada_vez() {
        let mut mesa = Mesa::nova();
        mesa.cena(|jogo, sistema, cena| jogo.run_macro(0, sistema, cena));
        mesa.cena(|jogo, sistema, cena| jogo.run_macro(1, sistema, cena));
        mesa.anda(3000);
        assert_eq!(mesa.colados(), ["cola /hideout"], "a segunda chegou no meio da primeira");
        assert_eq!(mesa.area().as_deref(), Some("a senha do banco"));
        mesa.cena(|jogo, sistema, cena| jogo.run_macro(1, sistema, cena));
        mesa.anda(3000);
        assert_eq!(mesa.colados().len(), 2);
    }

    #[test]
    fn a_area_que_recusa_nao_deixa_colar_outra_coisa() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.recusa = true);
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.anda(2000);
        assert!(mesa.colados().is_empty(), "colaria a senha no chat");
        assert!(!mesa.jogo.busy());
    }

    /// A seleção nunca chegou ao lado do jogo: cola depois do prazo, em vez de nunca.
    #[test]
    fn sem_aviso_de_chegada_a_mensagem_sai_no_prazo() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.copias = None);
        mesa.volta();
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.anda(200);
        assert!(mesa.colados().is_empty());
        mesa.anda(300);
        assert_eq!(mesa.colados(), ["cola /hideout"]);
    }

    /// Área de transferência vazia: não há o que devolver.
    #[test]
    fn sem_nada_para_devolver_nada_e_devolvido() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.area = None);
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.anda(3000);
        assert_eq!(mesa.sistema.feito(), ["leu", "pôs /hideout", "cola /hideout"]);
    }

    /// Sair do app no meio de uma macro não pode perder o que o jogador tinha copiado.
    #[test]
    fn sair_no_meio_devolve_o_que_era_do_jogador() {
        for ms in [0, 80, 200] {
            let mut mesa = Mesa::nova();
            mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
            mesa.anda(ms);
            mesa.cena(|jogo, sistema, _| jogo.finish(sistema));
            assert_eq!(mesa.area().as_deref(), Some("a senha do banco"), "saindo em {ms} ms");
        }
    }

    /// Nada do que foi lido vai para o registro: as linhas são fixas, escritas no código.
    #[test]
    fn o_registro_nunca_leva_o_que_foi_copiado() {
        let mut mesa = com_popup(ARMADURA);
        mesa.cena(|jogo, sistema, cena| jogo.hideout(sistema, cena));
        mesa.anda(3000);
        for efeito in mesa.jogo.take_effects() {
            let Effect::Log(linha) = efeito else { panic!("{efeito:?}") };
            assert!(!linha.contains("senha") && !linha.contains("Pain"), "{linha}");
        }
    }

    /// Parado, não há nada para o relógio rápido fazer: o app volta ao pulso.
    #[test]
    fn parado_o_app_dorme() {
        let mut mesa = Mesa::nova();
        assert!(!mesa.jogo.busy());
        mesa.anda(5000);
        assert!(!mesa.jogo.busy());
        assert!(mesa.sistema.feito().is_empty());
    }

    #[test]
    fn sem_clique_o_popup_avisa_que_o_clique_nao_chega() {
        let mut mesa = Mesa::nova();
        mesa.sem_clique = true;
        mesa.sistema.copia(ARMADURA);
        mesa.anda(200);
        assert!(mesa.jogo.item_frame().unwrap().clicks_blocked);
    }

    // ── a checagem de preço ──

    fn preco(mesa: &mut Mesa, travada: bool) {
        mesa.cena(|jogo, sistema, cena| jogo.price_check(travada, sistema, cena));
    }

    fn pedidos_de_preco(mesa: &mut Mesa) -> Vec<(String, bool)> {
        mesa.jogo
            .take_effects()
            .into_iter()
            .filter_map(|efeito| match efeito {
                Effect::Price { text, locked, .. } => Some((text, locked)),
                _ => None,
            })
            .collect()
    }

    /// O atalho copia o item soltando as teclas dele, e o item vai para a janela de preço, não para o popup.
    #[test]
    fn a_checagem_de_preco_copia_e_entrega_o_item() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| {
            e.debaixo_do_mouse = Some(ARMADURA.into());
            e.segura = true;
        });
        preco(&mut mesa, false);
        assert!(mesa.jogo.busy(), "o relógio rápido espera a cópia");
        mesa.anda(300);
        assert_eq!(pedidos_de_preco(&mut mesa), [(ARMADURA.to_owned(), false)]);
        assert!(mesa.jogo.item_frame().is_none(), "o popup de item não abre junto");
        let feito = mesa.sistema.feito();
        assert_eq!(feito.iter().filter(|f| f.starts_with("preço")).count(), 1, "uma tecla, uma cópia: {feito:?}");
        assert!(feito.contains(&"preço Ctrl+Alt+D segurando".to_owned()), "{feito:?}");
        // Travada: solta os modificadores.
        preco(&mut mesa, true);
        mesa.anda(300);
        assert_eq!(pedidos_de_preco(&mut mesa), [(ARMADURA.to_owned(), true)]);
        assert!(mesa.sistema.feito().contains(&"preço Ctrl+D soltando".to_owned()));
        // Depois disso, uma cópia do jogador volta a abrir o popup de item.
        mesa.sistema.copia(T15);
        mesa.anda(300);
        assert!(mesa.jogo.item_frame().is_some());
        assert!(pedidos_de_preco(&mut mesa).is_empty());
    }

    /// Modo atalho do sistema com outra tecla no desktop (ou os modificadores já soltos): o "fecha sozinho" não supõe o
    /// Ctrl segurado e manda o `Ctrl+Alt+C` inteiro. Antes, o jogo recebia só `Alt+C`.
    #[test]
    fn a_checagem_de_preco_sem_o_ctrl_segurado_aperta_tudo() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| e.debaixo_do_mouse = Some(ARMADURA.into()));
        preco(&mut mesa, false);
        mesa.anda(300);
        assert_eq!(pedidos_de_preco(&mut mesa), [(ARMADURA.to_owned(), false)]);
        assert!(mesa.sistema.feito().contains(&"preço Ctrl+Alt+D soltando".to_owned()), "{:?}", mesa.sistema.feito());
    }

    /// Mouse em lugar vazio: o jogo não copia item, e nada abre — nem o que estava na área de transferência.
    #[test]
    fn a_checagem_de_preco_no_vazio_nao_abre_nada() {
        let mut mesa = Mesa::nova();
        preco(&mut mesa, false);
        mesa.anda(2000);
        assert!(pedidos_de_preco(&mut mesa).is_empty());
        assert!(!mesa.jogo.busy(), "o pedido acaba sozinho");
        // O que o jogo copiar que não é item também não.
        mesa.sistema.com(|e| e.debaixo_do_mouse = Some("texto do chat".into()));
        preco(&mut mesa, false);
        mesa.anda(300);
        assert!(pedidos_de_preco(&mut mesa).is_empty());
        assert!(!mesa.jogo.busy());
    }

    #[test]
    fn a_checagem_de_preco_fora_do_jogo_nao_copia() {
        let mut mesa = Mesa::nova();
        mesa.sistema.com(|e| {
            e.focado = false;
            e.debaixo_do_mouse = Some(ARMADURA.into());
        });
        preco(&mut mesa, false);
        mesa.anda(300);
        assert!(pedidos_de_preco(&mut mesa).is_empty());
    }
}
