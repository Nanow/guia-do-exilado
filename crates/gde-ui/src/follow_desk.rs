//! A "Minha build" na janela principal: as builds guardadas (`<dados>/follow/<id>.json`), a seguida
//! (`follow.activeId` da config), o card do Alt+B, o nível do personagem e o aviso de etapa nova.
//!
//! Porte da parte de estado do `follow-window.cjs`, do `follow.service.ts` e do `pob-follow.cjs` do `upstream` (MIT).
//! As regras (etapas, o card, o aviso, o arquivo) são do `gde_core::follow`; aqui fica o que tem disco, relógio e
//! dados do jogo. A janela principal é dona disto mesmo com a aba fechada: o card e o aviso aparecem no jogo.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gde_core::config::AppConfig;
use gde_core::data::{GameData, GemAttr, GemKind};
use gde_core::follow::card::{self, BuildCard, BuildNotice, CardCommand, GemColor, GemLook};
use gde_core::follow::maxroll::GemNames;
use gde_core::follow::{self, stage, store, FollowBuild, NewBuild, PobLink, Source};
use gde_platform::follow_store::{self, FollowStore};
use gde_platform::DebugLog;

/// Quanto o aviso de etapa nova fica no ar (o `SHOW_MS` do `upstream`).
pub const NOTICE_TIME: Duration = Duration::from_secs(8);

/// Por que a importação não deu certo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    /// O XML não é de uma build do PoB2.
    Invalid,
    /// A build não tem nenhuma etapa (sem gemas, árvore nem itens).
    Empty,
    /// O disco recusou a gravação.
    Disk,
}

impl ImportError {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Invalid => "follow.err.invalid",
            Self::Empty => "follow.err.empty",
            Self::Disk => "follow.err.disk",
        }
    }
}

pub struct FollowDesk {
    store: FollowStore,
    /// As builds guardadas, da mais nova para a mais antiga.
    pub saved: Vec<FollowBuild>,
    /// O card do Alt+B está aberto.
    pub open: bool,
    /// A etapa à vista no card, entre as seguidas. `None`: a do nível do personagem.
    viewed: Option<usize>,
    /// Os grupos de gemas que o jogador abriu ou fechou ao contrário do padrão (o que muda na etapa abre sozinho), pela
    /// etapa (a posição entre as seguidas) e pela posição do grupo. Esquece quando o card abre de novo.
    flipped: HashSet<(usize, usize)>,
    /// As notas abertas no card. Valem enquanto o app estiver aberto.
    notes_open: bool,
    /// O último nível lido do `Client.txt`.
    last_level: Option<u32>,
    /// O aviso no ar e quando ele apareceu.
    notice: Option<(BuildNotice, Instant)>,
    serial: u64,
    /// O nível em que cada ato começa (para a etapa que só diz o ato).
    acts: BTreeMap<u32, u32>,
    /// A cor, o tipo e a figura de cada gema conhecida, pelo nome em minúsculas.
    looks: HashMap<String, GemLook>,
    /// O último retrato do card e do aviso mandado: só o que muda atravessa.
    pub sent: (Option<BuildCard>, Option<BuildNotice>),
    log: Option<DebugLog>,
}

impl FollowDesk {
    /// Abre com o que está na pasta. Não grava nada.
    pub fn open(data_dir: &Path, data: &GameData) -> Self {
        let store = FollowStore::new(data_dir);
        let saved = store.list().iter().filter_map(|id| store.load(id)).collect();
        let mut looks: HashMap<String, GemLook> = data
            .gems
            .iter()
            .map(|gem| {
                let color = match gem.attr {
                    GemAttr::Str => GemColor::Red,
                    GemAttr::Dex => GemColor::Green,
                    GemAttr::Int => GemColor::Blue,
                    GemAttr::None => GemColor::White,
                };
                let icon = crate::game_icons::path_by_name(&data.icons, &gem.name);
                (gem.name.clone(), GemLook { color, support: Some(gem.kind == GemKind::Support), icon })
            })
            .collect();
        // A gema que os dados ainda não listam (a Savage Fury, da 0.4) pode ter figura: a cor fica a branca e o tipo, o que
        // o PoB2 gravou.
        for (name, path) in &data.icons {
            if path.contains("gem") {
                if let Some(icon) = crate::game_icons::path_by_name(&data.icons, name) {
                    looks.entry(name.clone()).or_insert_with(|| GemLook { icon: Some(icon), ..GemLook::default() });
                }
            }
        }
        Self {
            store,
            saved,
            open: false,
            viewed: None,
            flipped: HashSet::new(),
            notes_open: false,
            last_level: None,
            notice: None,
            serial: 0,
            acts: stage::act_starts(data.areas.iter().map(|area| (area.act, area.level_min))),
            looks,
            sent: (None, None),
            log: None,
        }
    }

    pub fn with_log(mut self, log: DebugLog) -> Self {
        self.log = Some(log);
        self
    }

    fn note(&self, line: &str) {
        if let Some(log) = &self.log {
            log.line(line);
        }
    }

    pub fn look(&self, name: &str) -> GemLook {
        self.looks.get(&name.to_lowercase()).cloned().unwrap_or_default()
    }

    pub fn acts(&self) -> &BTreeMap<u32, u32> {
        &self.acts
    }

    /// A build seguida, se ela ainda estiver guardada.
    pub fn active<'a>(&'a self, config: &AppConfig) -> Option<&'a FollowBuild> {
        let id = config.follow.active_id.as_str();
        (!id.is_empty()).then(|| self.saved.iter().find(|build| build.id == id)).flatten()
    }

    pub fn get(&self, id: &str) -> Option<&FollowBuild> {
        self.saved.iter().find(|build| build.id == id)
    }

    /// O arquivo que o PoB2 abre para as contas desta build: o dela na pasta do PoB2, ou o XML guardado da colada. `None`
    /// na do Maxroll (o planner não é uma build do PoB2) e na colada antes de o Guia guardar o XML. O arquivo do PoB2 pode
    /// ter sumido desde então: quem usa confere.
    pub fn pob_file(&self, build: &FollowBuild) -> Option<PathBuf> {
        match &build.pob {
            Some(link) => Some(PathBuf::from(&link.xml_path)),
            None => self.store.xml(&build.id),
        }
    }

    /// A build guardada que acompanha este arquivo da pasta do PoB2.
    pub fn of_file(&self, path: &Path) -> Option<&FollowBuild> {
        self.saved.iter().find(|build| build.pob.as_ref().is_some_and(|link| Path::new(&link.xml_path) == path))
    }

    // ───────────────────────── o card e o aviso ─────────────────────────

    /// O card, se aberto e com a função ligada: os grupos abertos e fechados, as notas e a figura de cada item.
    pub fn card(&self, config: &AppConfig, level: Option<u32>, data: &GameData) -> Option<BuildCard> {
        if !self.open || !config.follow.enabled {
            return None;
        }
        let build = self.active(config)?;
        let mut card = card::card(build, self.viewed, level, &self.acts, &|name| self.look(name), &config.hotkeys.follow_build)?;
        let stage = card.index;
        card::fold(&mut card.groups, |group| self.flipped.contains(&(stage, group)));
        card.notes_open = self.notes_open;
        for item in &mut card.items {
            item.icon = crate::screens::pob::look::item_icon_path(data, &item.name, &item.base, &item.rarity);
        }
        Some(card)
    }

    /// O aviso no ar.
    pub fn notice(&self, config: &AppConfig) -> Option<BuildNotice> {
        self.notice.as_ref().filter(|_| config.follow.enabled && config.follow.notify).map(|(notice, _)| notice.clone())
    }

    /// O Alt+B: abre ou fecha o card. Sem build seguida, nada acontece (`false`).
    pub fn toggle(&mut self, config: &AppConfig) -> bool {
        if self.active(config).is_none() || !config.follow.enabled {
            self.open = false;
            return false;
        }
        self.open = !self.open;
        self.viewed = None;
        self.flipped.clear();
        true
    }

    /// Um clique no card ou no aviso. Devolve o texto a copiar, quando o clique pede.
    pub fn command(&mut self, command: CardCommand, config: &AppConfig, level: Option<u32>) -> Option<String> {
        let total = self.active(config).map_or(0, card::followed_count);
        let at = self.active(config).and_then(|build| card::level_stage(build, level, &self.acts)).unwrap_or(0);
        let shown = self.viewed.unwrap_or(at);
        match command {
            CardCommand::Prev => self.viewed = Some(shown.saturating_sub(1)),
            CardCommand::Next => self.viewed = Some((shown + 1).min(total.saturating_sub(1))),
            CardCommand::Here => self.viewed = None,
            CardCommand::Close => self.open = false,
            CardCommand::CloseNotice => self.notice = None,
            CardCommand::Copy(text) => return Some(text),
            CardCommand::Group(group) => {
                if !self.flipped.remove(&(shown, group)) {
                    self.flipped.insert((shown, group));
                }
            }
            CardCommand::Groups(open) => {
                let flips = self
                    .active(config)
                    .and_then(|build| card::card(build, Some(shown), level, &self.acts, &|name| self.look(name), ""))
                    .map(|card| card::flips_for(&card.groups, open))
                    .unwrap_or_default();
                self.flipped.retain(|(stage, _)| *stage != shown);
                self.flipped.extend(flips.into_iter().map(|group| (shown, group)));
            }
            CardCommand::Notes => self.notes_open = !self.notes_open,
        }
        // Voltar à etapa do nível pelas setas é o mesmo que "voltar ao meu nível": o card segue o nível de novo.
        if self.viewed.is_some() && self.viewed == Some(at) {
            self.viewed = None;
        }
        None
    }

    /// O nível do personagem mudou (ou foi lido pela primeira vez). Ao subir para outra etapa, o aviso aparece.
    /// `true` quando o nível mudou: o card aberto mostra o nível e o "você está aqui", e precisa ser redesenhado.
    pub fn level(&mut self, level: Option<u32>, config: &AppConfig, now: Instant) -> bool {
        let from = self.last_level;
        if level == from {
            return false;
        }
        self.last_level = level;
        let Some(to) = level else { return true };
        if !config.follow.enabled || !config.follow.notify {
            return true;
        }
        let Some(build) = self.active(config) else { return true };
        let Some(index) = stage::entered_stage(&build.stages, from, to, &self.acts) else { return true };
        let serial = self.serial.wrapping_add(1);
        let found = card::notice(build, index, to, &|name| self.look(name), &config.hotkeys.follow_build, serial);
        self.serial = serial;
        if let Some(notice) = found {
            self.note(&format!("minha build: nível {to}, etapa nova ({})", index + 1));
            self.notice = Some((notice, now));
        }
        true
    }

    /// O aviso sai do ar sozinho. `true` quando saiu agora.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.notice.as_ref().is_some_and(|(_, since)| now.duration_since(*since) >= NOTICE_TIME) {
            self.notice = None;
            return true;
        }
        false
    }

    // ───────────────────────── as builds guardadas ─────────────────────────

    /// Guarda uma build nova a partir do XML e a põe no topo. Devolve o id; quem chama a torna a seguida.
    pub fn import(&mut self, xml: &str, source: Source, pob: Option<PobLink>, now_ms: f64) -> Result<String, ImportError> {
        let id = self.store.new_id();
        // A build da pasta do PoB2 leva o nome do arquivo (o que o jogador deu no PoB2); a colada, o da ascensão.
        let name = pob.as_ref().map(|link| link.profile_id.clone()).unwrap_or_default();
        let new = NewBuild { id: id.clone(), name, source, imported_at: now_ms, pob };
        let build = follow::build_from_pob_xml(xml, new).map_err(|_| ImportError::Invalid)?;
        // A da pasta do PoB2 é lida de lá; a colada guarda o texto dela, para o PoB2 fazer as contas.
        let pasted = build.pob.is_none();
        let id = self.keep(build)?;
        if pasted && !self.store.save_xml(&id, xml) {
            self.note("minha build: não deu para guardar o XML da build colada (ela fica sem as contas do PoB2)");
        }
        Ok(id)
    }

    /// Guarda uma build nova do planner do Maxroll (o JSON dele) e a põe no topo. `url` é o link que fica na build (o
    /// do planner ou o do guia).
    pub fn import_planner(&mut self, json: &str, url: String, names: &GemNames, now_ms: f64) -> Result<String, ImportError> {
        let id = self.store.new_id();
        let source = Source { kind: follow::SourceKind::Maxroll, url };
        let new = NewBuild { id, name: String::new(), source, imported_at: now_ms, pob: None };
        let build = follow::maxroll::build_from_planner(json, new, names).ok_or(ImportError::Invalid)?;
        self.keep(build)
    }

    /// A build do Maxroll lida de novo (o "Atualizar"): o nível que o jogador mudou e as etapas puladas ficam. `Ok(false)`
    /// quando nada mudou no planner.
    pub fn refresh_planner(&mut self, id: &str, json: &str, names: &GemNames) -> Result<bool, ImportError> {
        let Some(old) = self.get(id).cloned() else { return Err(ImportError::Invalid) };
        let new = NewBuild { id: old.id.clone(), name: old.name.clone(), source: old.source.clone(), imported_at: old.imported_at, pob: None };
        let fresh = follow::maxroll::build_from_planner(json, new, names).ok_or(ImportError::Invalid)?;
        if fresh.stages.is_empty() {
            return Err(ImportError::Empty);
        }
        let fresh = follow::carry_over(&old, fresh);
        if fresh.stages == old.stages {
            return Ok(false);
        }
        if self.replace(fresh) {
            self.viewed = None;
            Ok(true)
        } else {
            Err(ImportError::Disk)
        }
    }

    /// Guarda a build montada e a põe no topo.
    fn keep(&mut self, build: FollowBuild) -> Result<String, ImportError> {
        let id = build.id.clone();
        if build.stages.is_empty() {
            return Err(ImportError::Empty);
        }
        if !self.store.save(&build) {
            return Err(ImportError::Disk);
        }
        self.note(&format!("minha build: importada, {} etapas", build.stages.len()));
        self.saved.retain(|old| old.id != id);
        self.saved.insert(0, build);
        // O disco guarda só as últimas: a lista acompanha.
        self.saved.truncate(store::BUILDS_KEPT);
        Ok(id)
    }

    /// Importa um arquivo da pasta do PoB2, ligado a ele: quando o jogador salva a build no PoB2, a seguida acompanha.
    pub fn import_file(&mut self, path: &Path, now_ms: f64) -> Result<String, ImportError> {
        let xml = gde_platform::pob_paths::read_build(path).map_err(|_| ImportError::Invalid)?;
        let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let link = PobLink { profile_id: name, xml_path: path.to_string_lossy().into_owned(), mtime_ms: follow_store::modified_ms(path) };
        let source = Source { kind: follow::SourceKind::Pob, url: String::new() };
        self.import(&xml, source, Some(link), now_ms)
    }

    /// A build ligada a um arquivo do PoB2 que mudou desde a última leitura é lida de novo (o nível que o jogador
    /// mudou e as etapas puladas ficam). `true` quando mudou.
    pub fn refresh(&mut self, id: &str) -> bool {
        let Some(position) = self.saved.iter().position(|build| build.id == id) else { return false };
        let Some(link) = self.saved[position].pob.clone() else { return false };
        let path = Path::new(&link.xml_path);
        let mtime = follow_store::modified_ms(path);
        if mtime == 0.0 || mtime == link.mtime_ms {
            return false;
        }
        let Ok(xml) = gde_platform::pob_paths::read_build(path) else { return false };
        let Ok(fresh) = follow::refresh_from_xml(&self.saved[position], &xml, mtime) else { return false };
        self.replace(fresh)
    }

    fn replace(&mut self, build: FollowBuild) -> bool {
        if !self.store.save(&build) {
            self.note("minha build: não deu para gravar a build");
            return false;
        }
        if let Some(old) = self.saved.iter_mut().find(|old| old.id == build.id) {
            *old = build;
        }
        // As etapas podem ter mudado: os grupos voltam ao padrão.
        self.flipped.clear();
        true
    }

    /// O nível em que o jogador quer que a etapa comece (`None`: o da build).
    pub fn set_level(&mut self, id: &str, stage_id: &str, level: Option<u32>) -> bool {
        let Some(changed) = self.get(id).and_then(|build| store::with_stage_level(build, stage_id, level)) else {
            return false;
        };
        self.replace(changed)
    }

    /// Pula a etapa (ou volta a segui-la).
    pub fn skip(&mut self, id: &str, stage_id: &str, skipped: bool) -> bool {
        let Some(changed) = self.get(id).and_then(|build| store::with_stage_skip(build, stage_id, skipped)) else {
            return false;
        };
        self.viewed = None;
        self.replace(changed)
    }

    /// Apaga uma build guardada.
    pub fn remove(&mut self, id: &str) {
        self.store.remove(id);
        self.saved.retain(|build| build.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
  <Build level="40" className="Witch" ascendClassName="Infernalist" targetVersion="0_4"/>
  <Skills activeSkillSet="1">
    <SkillSet id="1" title="Level 1">
      <Skill enabled="true" label=""><Gem nameSpec="Spark" level="1" enabled="true"/></Skill>
    </SkillSet>
    <SkillSet id="2" title="Level 20">
      <Skill enabled="true" label=""><Gem nameSpec="Spark" level="10" enabled="true"/><Gem nameSpec="Pierce I" skillId="SupportPierce" level="1" enabled="true"/></Skill>
      <Skill enabled="true" label=""><Gem nameSpec="Frost Bomb" level="5" enabled="true"/></Skill>
    </SkillSet>
  </Skills>
  <Tree activeSpec="1"/>
  <Items/>
  <Notes></Notes>
</PathOfBuilding2>"#;

    fn mesa(nome: &str) -> (FollowDesk, std::path::PathBuf, AppConfig) {
        let dir = std::env::temp_dir().join(format!("gde-follow-desk-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (FollowDesk::open(&dir, crate::game_data_once()), dir, AppConfig::default())
    }

    #[test]
    fn importa_segue_e_avisa_ao_subir_de_etapa() {
        let (mut desk, dir, mut config) = mesa("importa");
        let data = crate::game_data_once();
        let source = Source { kind: follow::SourceKind::Paste, url: String::new() };
        let id = desk.import(XML, source, None, 1.0).expect("a build entra");
        assert_eq!(desk.saved.len(), 1);
        assert!(!desk.toggle(&config), "sem build seguida, o Alt+B não abre nada");
        config.follow.active_id = id.clone();
        assert!(desk.toggle(&config));
        let card = desk.card(&config, Some(5), data).expect("o card abre");
        assert_eq!((card.index, card.total), (0, 2));
        let head = card.groups[0].head.as_ref().unwrap();
        assert_eq!((head.name.as_str(), head.color), ("Spark", GemColor::Blue), "a cor vem dos dados");
        assert!(head.icon.is_some(), "a figura da gema está embutida");

        let now = Instant::now();
        assert!(desk.level(Some(5), &config, now), "o primeiro nível lido");
        assert!(desk.notice(&config).is_none(), "o primeiro nível lido não avisa");
        desk.level(Some(20), &config, now);
        let notice = desk.notice(&config).expect("subiu para a etapa do nível 20");
        assert_eq!(notice.level, 20);
        assert_eq!(notice.lines[0].skill.name, "Frost Bomb");
        assert!(!desk.tick(now + Duration::from_secs(1)));
        assert!(desk.tick(now + NOTICE_TIME), "some sozinho");
        assert!(desk.notice(&config).is_none());

        // As setas, e voltar ao nível.
        assert_eq!(desk.card(&config, Some(20), data).unwrap().index, 1);
        desk.command(CardCommand::Prev, &config, Some(20));
        assert_eq!(desk.card(&config, Some(20), data).unwrap().index, 0);
        desk.command(CardCommand::Next, &config, Some(20));
        assert_eq!(desk.viewed, None, "de volta à etapa do nível, o card segue o nível");
        assert_eq!(desk.command(CardCommand::Copy("Spark".into()), &config, None).as_deref(), Some("Spark"));

        // Os grupos: o que muda abre sozinho, o clique troca, e o "Abrir todos" abre os da etapa à vista.
        let abertos = |desk: &FollowDesk| desk.card(&config, Some(20), data).unwrap().groups.iter().map(|g| g.open).collect::<Vec<_>>();
        assert_eq!(abertos(&desk), [true, true], "o Pierce I e o Frost Bomb entraram nesta etapa");
        desk.command(CardCommand::Group(1), &config, Some(20));
        assert_eq!(abertos(&desk), [true, false]);
        desk.command(CardCommand::Groups(false), &config, Some(20));
        assert_eq!(abertos(&desk), [false, false]);
        desk.command(CardCommand::Groups(true), &config, Some(20));
        assert_eq!(abertos(&desk), [true, true]);
        desk.command(CardCommand::Notes, &config, Some(20));
        assert!(desk.card(&config, Some(20), data).unwrap().notes_open);
        desk.command(CardCommand::Group(0), &config, Some(20));
        desk.toggle(&config);
        desk.toggle(&config);
        assert_eq!(abertos(&desk), [true, true], "o card aberto de novo volta ao padrão");
        desk.command(CardCommand::Close, &config, None);
        assert!(desk.card(&config, Some(20), data).is_none());

        // O nível escolhido pelo jogador e a etapa pulada ficam gravados.
        let stage = desk.saved[0].stages[1].id.clone();
        assert!(desk.set_level(&id, &stage, Some(30)));
        assert!(desk.skip(&id, &desk.saved[0].stages[0].id.clone(), true));
        let reaberta = FollowDesk::open(&dir, data);
        assert_eq!(reaberta.saved[0].stages[1].user_level, Some(30));
        assert!(reaberta.saved[0].stages[0].skipped);

        desk.remove(&id);
        assert!(desk.saved.is_empty() && desk.active(&config).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn xml_ruim_e_build_vazia_nao_entram() {
        let (mut desk, dir, _) = mesa("ruim");
        let source = || Source { kind: follow::SourceKind::Paste, url: String::new() };
        assert_eq!(desk.import("<nada/>", source(), None, 1.0), Err(ImportError::Invalid));
        let vazia = "<PathOfBuilding2><Build level=\"1\" className=\"Witch\"/></PathOfBuilding2>";
        assert_eq!(desk.import(vazia, source(), None, 1.0), Err(ImportError::Empty));
        assert!(desk.saved.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arquivo_do_pob2_acompanha_quando_muda() {
        let (mut desk, dir, _) = mesa("arquivo");
        let arquivo = dir.join("Minha.xml");
        std::fs::write(&arquivo, XML).unwrap();
        let id = desk.import_file(&arquivo, 1.0).unwrap();
        assert_eq!(desk.saved[0].pob.as_ref().map(|link| link.profile_id.as_str()), Some("Minha"));
        assert!(!desk.refresh(&id), "o arquivo não mudou");
        // Outra data no arquivo (o PoB2 salvou de novo).
        let mut link = desk.saved[0].pob.clone().unwrap();
        link.mtime_ms -= 5000.0;
        desk.saved[0].pob = Some(link);
        assert!(desk.refresh(&id));
        assert_eq!(desk.saved[0].stages.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn planner(gem: &str) -> String {
        let data = serde_json::json!({ "profiles": [{ "name": "Leveling", "ascendancy": "Druid1", "skills": { "steps": [
            { "name": "Act1", "skills": [{ "gems": [{ "id": "Metadata/Items/Gems/SkillGemSpark" }] }] },
            { "name": "Act2", "skills": [{ "gems": [{ "id": format!("Metadata/Items/Gems/SkillGem{gem}") }] }] }
        ]}}]});
        serde_json::json!({ "name": "Planner", "data": data.to_string() }).to_string()
    }

    #[test]
    fn o_planner_do_maxroll_entra_e_atualiza_guardando_o_ajuste() {
        let (mut desk, dir, _) = mesa("maxroll");
        let nomes = GemNames::default();
        let url = "https://maxroll.gg/poe2/planner/abc".to_owned();
        let id = desk.import_planner(&planner("Arc"), url.clone(), &nomes, 1.0).expect("entra");
        assert_eq!(desk.saved[0].source.url, url);
        assert_eq!(desk.saved[0].stages.len(), 2);
        assert_eq!(desk.import_planner("lixo", url, &nomes, 1.0), Err(ImportError::Invalid));
        assert!(desk.skip(&id, "1.2", true));
        assert_eq!(desk.refresh_planner(&id, &planner("Arc"), &nomes), Ok(false), "nada mudou");
        assert_eq!(desk.refresh_planner(&id, &planner("Fireball"), &nomes), Ok(true));
        let build = desk.get(&id).expect("guardada");
        assert_eq!(build.stages[1].groups[0].gems[0].name, "Fireball");
        assert!(build.stages[1].skipped, "a etapa pulada continua pulada");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A build colada guarda o texto dela, que o PoB2 abre nas contas; a da pasta do PoB2 é lida de lá, e a do Maxroll não
    /// tem arquivo.
    #[test]
    fn de_onde_sai_o_arquivo_das_contas() {
        let (mut desk, dir, _) = mesa("contas");
        let source = Source { kind: follow::SourceKind::Paste, url: String::new() };
        let colada = desk.import(XML, source, None, 1.0).unwrap();
        let arquivo = desk.pob_file(desk.get(&colada).unwrap()).expect("o XML colado ficou guardado");
        assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), XML);

        let do_pob = dir.join("Minha.xml");
        std::fs::write(&do_pob, XML).unwrap();
        let id = desk.import_file(&do_pob, 2.0).unwrap();
        assert_eq!(desk.pob_file(desk.get(&id).unwrap()).as_deref(), Some(do_pob.as_path()));
        assert_eq!(desk.of_file(&do_pob).map(|build| build.id.as_str()), Some(id.as_str()));
        assert!(desk.of_file(&arquivo).is_none());

        let url = "https://maxroll.gg/poe2/planner/abc".to_owned();
        let maxroll = desk.import_planner(&planner("Arc"), url, &GemNames::default(), 3.0).unwrap();
        assert_eq!(desk.pob_file(desk.get(&maxroll).unwrap()), None);

        desk.remove(&colada);
        assert!(!arquivo.exists(), "o XML sai com a build");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
