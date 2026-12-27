//! O PoB2 dentro do Rust: o código Lua da instalação do jogador num LuaJIT embutido (`mlua`, modo seguro: sem `debug`, sem
//! `ffi`, sem módulo em C), com as funções sem tela do `lua/hospede.lua` e a ponte do `lua/ponte.lua`.
//!
//! **A cerca** ([`Fence`]): tudo o que o Lua abre passa por ela. Só lê arquivos da pasta do PoB2 (e da pasta de cima, no
//! código-fonte, onde ficam o `manifest.xml` e o `runtime/lua/`); nunca a `userdata/` (as builds e o `Settings.xml`, que
//! guarda o login do jogador na GGG), nunca um `Settings.xml`, `poe_api_response.json` ou `first.run` em lugar nenhum, e
//! nunca grava, apaga ou renomeia. A build não é lida pelo Lua: o Rust a lê (conferindo o tamanho) e entrega o texto.
//! O motor não muda a pasta do processo: caminho relativo do PoB2 é resolvido contra a pasta dele.
//!
//! Medido na sonda da Fase C1 com o PoB2 0.23.1: subir leva 1,4 s, carregar uma build 0,6 s, comparar um item 0,01 s, e o
//! processo fica com uns 357 MB. Desde 05/12/2026 o lixo do Lua é coletado com a conversa parada ([`Engine::tidy`]):
//! medido no processo `--pob`, ele fica em 304 a 310 MB, contra 367 a 381 sem a coleta.
//!
//! A busca de upgrades ([`Engine::trade_query`], `lua/busca.lua`) pilota o gerador de busca do próprio PoB2
//! (`Classes/TradeQueryGenerator.lua`) sem tela e sem rede: devolve os pesos de cada modificador do site de trade num slot.

use std::cell::Cell;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use mlua::chunk::ChunkMode;
use mlua::{Function, Lua, Table, Value};

use gde_core::pob::{
    BuildSummary, Comparison, ItemInfo, SlotChange, Stats, MANIFEST_HEAD_BYTES, MAX_BUILD_BYTES, MINION_STATS, PLAYER_STATS,
};
use gde_core::pob::skills::SkillDps;
use gde_core::pob::trade::{ModWeight, SlotAttribute, StatWeight, TradeWeights, WeightOptions};
use gde_core::pob::verdict::Attr;

use crate::protocol::{Code, Failure, Status};

/// As funções sem tela e a cerca, do lado do Lua.
const HOST: &str = include_str!("lua/hospede.lua");
/// A carga da build e a comparação.
const BRIDGE: &str = include_str!("lua/ponte.lua");
/// O gerador de busca do PoB2 pilotado sem tela.
const SEARCH: &str = include_str!("lua/busca.lua");

/// O maior texto de item aceito. Um item copiado do jogo tem 1 a 3 KB.
pub const MAX_ITEM_BYTES: usize = 64 * 1024;

/// O maior nome de slot aceito (`Weapon 1 Swap Jewel Socket 6` tem 28).
const MAX_SLOT_BYTES: usize = 64;

/// Quanto de cada mensagem de erro do Lua vai adiante (o rastro inteiro fica no stderr).
const MAX_MESSAGE: usize = 600;

/// Quanto o Lua pode crescer desde a última coleta de lixo antes de [`Engine::tidy`] coletar de novo. Subir o PoB2,
/// carregar uma build e os pesos da busca passam disso; comparar um item deixa cerca de 1 MB, então a coleta vem a cada
/// dezena de comparações, não a cada uma (ela custa 0,3 a 0,4 s de processador).
const GC_GROWTH: usize = 16 * 1024 * 1024;

/// O PoB2 aberto.
pub struct Engine {
    lua: Lua,
    program: PathBuf,
    version: Option<String>,
    build: Option<Loaded>,
    fence: Rc<Fence>,
    /// Quanto o Lua ocupava depois da última coleta de lixo.
    collected: usize,
    /// A habilidade principal posta pelo Guia na build carregada (o grupo de gemas, a partir de 1); `None`, a que a build
    /// trouxe. Carregar a build volta a `None`.
    main: Option<u32>,
    /// O conjunto de armas aberto pelo Guia na build carregada; `None`, o que a build trouxe.
    weapon_set: Option<u32>,
}

/// A build carregada e o selo do arquivo quando foi lida (para recarregar se ele mudar).
struct Loaded {
    path: PathBuf,
    stamp: Stamp,
}

type Stamp = (Option<SystemTime>, u64);

impl Engine {
    /// Sobe o PoB2 da pasta (a da `Launch.lua`).
    pub fn open(program: &Path) -> Result<Self, Failure> {
        let program = std::path::absolute(program).unwrap_or_else(|_| program.to_path_buf());
        if !program.join("Launch.lua").is_file() {
            return Err(Failure::new(Code::PobPathInvalid, format!("sem a Launch.lua em {}", program.display())));
        }
        let fence = Rc::new(Fence::new(&program));
        let lua = Lua::new();
        install(&lua, &fence).map_err(|err| lua_failure(Code::PobBootFailed, &err))?;
        lua.load(HOST).set_name("@gde/hospede.lua").exec().map_err(|err| lua_failure(Code::PobBootFailed, &err))?;
        lua.load(BRIDGE).set_name("@gde/ponte.lua").exec().map_err(|err| lua_failure(Code::PobBootFailed, &err))?;
        lua.load(SEARCH).set_name("@gde/busca.lua").exec().map_err(|err| lua_failure(Code::PobBootFailed, &err))?;
        let version = fence.roots.iter().find_map(|root| read_version(&root.join("manifest.xml")));
        Ok(Self { lua, program, version, build: None, fence, collected: 0, main: None, weapon_set: None })
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn status(&self) -> Status {
        Status {
            program: Some(self.program.clone()),
            version: self.version.clone(),
            build: self.build.as_ref().map(|b| b.path.clone()),
        }
    }

    /// Coleta o lixo do Lua se ele cresceu mais de [`GC_GROWTH`] desde a última coleta, e diz se coletou. O servidor
    /// chama com a conversa parada ([`crate::server::QUIET`]), para nenhum pedido esperar por ela.
    ///
    /// Sem isso o LuaJIT só coleta quando o Lua dobra de tamanho, e o lixo de subir o PoB2, carregar a build e calcular os
    /// pesos fica na memória até o processo fechar (medido em 05/12/2026: 367 a 381 MB em vez de 304 a 310).
    pub fn tidy(&mut self) -> bool {
        if self.lua.used_memory() < self.collected.saturating_add(GC_GROWTH) {
            return false;
        }
        // Duas voltas, como o `mlua` recomenda: a primeira termina o ciclo que estava andando, a segunda leva o resto.
        for _ in 0..2 {
            if let Err(err) = self.lua.gc_collect() {
                eprintln!("[pob] a coleta de lixo falhou: {}", short(&err.to_string()));
                break;
            }
        }
        self.collected = self.lua.used_memory();
        true
    }

    /// Quantas aberturas de arquivo a cerca recusou desde que o PoB2 subiu (para o registro e os testes).
    pub fn denied(&self) -> usize {
        self.fence.denied.get()
    }

    /// Carrega a build `.xml` e devolve o resumo calculado agora pelo PoB2.
    pub fn load_build(&mut self, path: &Path) -> Result<BuildSummary, Failure> {
        self.build = None;
        self.main = None;
        self.weapon_set = None;
        let xml = read_build(path)?;
        // Antes do PoB2: recusa o que nem é build, com a mensagem do Guia.
        BuildSummary::parse(&xml).map_err(|err| Failure::new(Code::BuildParseFailed, format!("{err:?}")))?;
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let load: Function = self.global("gde_load_build")?;
        let (ok, message): (Option<bool>, Option<String>) =
            load.call((xml, name)).map_err(|err| lua_failure(Code::BuildParseFailed, &err))?;
        if ok != Some(true) {
            return Err(Failure::new(Code::BuildParseFailed, short(message.as_deref().unwrap_or("o PoB2 recusou a build"))));
        }
        self.build = Some(Loaded { path: path.to_path_buf(), stamp: stamp(path) });
        self.summary()
    }

    /// Garante a build carregada: carrega se for outra, se ainda não houver, ou se o arquivo mudou desde a carga (o
    /// jogador salvou no PoB2). Devolve o resumo quando recarregou.
    pub fn ensure_build(&mut self, path: &Path) -> Result<Option<BuildSummary>, Failure> {
        let fresh = self.build.as_ref().is_some_and(|b| b.path == path && b.stamp == stamp(path));
        if fresh { Ok(None) } else { self.load_build(path).map(Some) }
    }

    /// O resumo da build carregada.
    pub fn summary(&self) -> Result<BuildSummary, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        let read = || -> mlua::Result<BuildSummary> {
            let table: Table = self.lua.globals().get::<Function>("gde_summary")?.call(())?;
            let class = table.get::<Option<String>>("class")?.unwrap_or_default();
            let ascendancy = table.get::<Option<String>>("ascendancy")?.unwrap_or_default();
            let level = table.get::<Option<f64>>("level")?.unwrap_or(0.0).clamp(0.0, 100.0) as u32;
            let stats = read_stats(table.get::<Option<Table>>("stats")?)?;
            Ok(BuildSummary::from_stats(&class, &ascendancy, level, &stats))
        };
        read().map_err(|err| lua_failure(Code::CalcFailed, &err))
    }

    /// Compara um item copiado (em inglês) com a build carregada, em cada slot onde ele cabe.
    pub fn evaluate(&mut self, item: &str) -> Result<Comparison, Failure> {
        self.evaluate_in(item, None)
    }

    /// Como [`Engine::evaluate`], mas, com `slot` (`Ring 1`, `Weapon 1 Swap`), só nesse slot: a busca de upgrades compara
    /// cada anúncio só no slot da busca. Item que não cabe nele volta sem slots, como o que não cabe em nenhum.
    pub fn evaluate_in(&mut self, item: &str, slot: Option<&str>) -> Result<Comparison, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        if item.trim().is_empty() || item.len() > MAX_ITEM_BYTES {
            return Err(Failure::new(Code::InvalidInput, "texto de item vazio ou grande demais"));
        }
        let text = item.replace("\r\n", "\n");
        let evaluate: Function = self.global("gde_evaluate")?;
        let only = slot.map(str::trim).filter(|slot| !slot.is_empty());
        let (value, code, message): (Value, Option<String>, Option<String>) =
            evaluate.call((text, only)).map_err(|err| lua_failure(Code::CalcFailed, &err))?;
        let Value::Table(table) = value else {
            let code = match code.as_deref() {
                Some("ITEM_PARSE_FAILED") => Code::ItemParseFailed,
                Some("ITEM_UNSUPPORTED") => Code::ItemUnsupported,
                _ => Code::CalcFailed,
            };
            return Err(Failure::new(code, short(message.as_deref().unwrap_or("sem resposta da ponte"))));
        };
        read_comparison(&table).map_err(|err| lua_failure(Code::CalcFailed, &err))
    }

    /// Os pesos da busca de upgrades para um slot da build (`Helmet`, `Ring 1`, `Jewel 26725`), pela conta do gerador de
    /// busca do próprio PoB2. Com `item` (o texto do Ctrl+C do jogo, em inglês), o item fica no slot só durante a conta,
    /// na memória. Pesos vazios ou inválidos: os de fábrica ([`StatWeight::sanitize`]).
    ///
    /// Se a conta falhar com um item no slot, a build é esquecida, por garantia: o próximo pedido com a build a carrega
    /// de novo do disco.
    pub fn trade_query(
        &mut self,
        slot: &str,
        item: Option<&str>,
        weights: &[StatWeight],
        options: WeightOptions,
    ) -> Result<TradeWeights, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        let slot = slot.trim();
        if slot.is_empty() || slot.len() > MAX_SLOT_BYTES {
            return Err(Failure::new(Code::InvalidInput, "nome de slot vazio ou grande demais"));
        }
        let item = match item {
            Some(text) if text.len() > MAX_ITEM_BYTES => {
                return Err(Failure::new(Code::InvalidInput, "texto de item grande demais"));
            }
            Some(text) if !text.trim().is_empty() => Some(text.replace("\r\n", "\n")),
            _ => None,
        };
        let weights = StatWeight::sanitize(weights);
        let call = || -> mlua::Result<(Value, Option<String>, Option<String>)> {
            let list = self.lua.create_table()?;
            for (i, weight) in weights.iter().enumerate() {
                let entry = self.lua.create_table()?;
                entry.set("stat", weight.stat.as_str())?;
                entry.set("weight", weight.weight)?;
                list.set(i + 1, entry)?;
            }
            let opts = self.lua.create_table()?;
            opts.set("include_corrupted", options.include_corrupted)?;
            opts.set("include_runes", options.include_runes)?;
            self.lua.globals().get::<Function>("gde_trade_query")?.call((slot, item.as_deref(), list, opts))
        };
        let outcome = match call() {
            Ok((Value::Table(table), _, _)) => read_trade_weights(&table).map_err(|err| lua_failure(Code::CalcFailed, &err)),
            Ok((_, code, message)) => {
                let code = match code.as_deref() {
                    Some("SLOT_INVALID") => Code::SlotInvalid,
                    Some("SLOT_UNSUPPORTED") => Code::SlotUnsupported,
                    Some("SLOT_EMPTY") => Code::SlotEmpty,
                    Some("BASELINE_INVALID") => Code::BaselineInvalid,
                    Some("ITEM_PARSE_FAILED") => Code::ItemParseFailed,
                    Some("QUERY_MODS_MISSING") => Code::QueryModsMissing,
                    _ => Code::CalcFailed,
                };
                Err(Failure::new(code, short(message.as_deref().unwrap_or("sem resposta da busca"))))
            }
            Err(err) => Err(lua_failure(Code::CalcFailed, &err)),
        };
        if item.is_some() && outcome.as_ref().is_err_and(|f| f.code == Code::CalcFailed) {
            self.build = None;
        }
        outcome
    }

    /// Põe a habilidade principal escolhida no Guia (o grupo de gemas, a partir de 1) na build carregada, só na memória, e
    /// recalcula; `None` volta à que a build trouxe. Não faz nada se ela já está. Um grupo que a build não tem é ignorado.
    pub fn ensure_main(&mut self, group: Option<u32>) -> Result<(), Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        if self.main == group {
            return Ok(());
        }
        // A habilidade nova pode não usar o conjunto de armas aberto para a outra: o da build volta antes.
        self.ensure_weapon_set(None)?;
        let apply: Function = self.global("gde_main_skill")?;
        apply.call::<Value>(group).map_err(|err| lua_failure(Code::CalcFailed, &err))?;
        self.main = group;
        Ok(())
    }

    /// Abre o conjunto de armas pedido (1, 2 ou 3) na build carregada, só na memória, e recalcula; `None` volta ao que a
    /// build trouxe. Não faz nada se ele já está aberto. [`Code::WeaponSetUnused`] quando a habilidade principal não o usa:
    /// as contas continuariam no outro, e nada muda.
    pub fn ensure_weapon_set(&mut self, set: Option<u32>) -> Result<(), Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        if self.weapon_set == set {
            return Ok(());
        }
        if set.is_some_and(|set| !(1..=3).contains(&set)) {
            return Err(Failure::new(Code::InvalidInput, "conjunto de armas que não existe"));
        }
        let apply: Function = self.global("gde_use_weapon_set")?;
        let (done, code, message): (Option<bool>, Option<String>, Option<String>) =
            apply.call(set).map_err(|err| lua_failure(Code::CalcFailed, &err))?;
        if done == Some(true) {
            self.weapon_set = set;
            return Ok(());
        }
        // A ponte já voltou ao da build.
        self.weapon_set = None;
        let code = if code.as_deref() == Some("WEAPON_SET_UNUSED") { Code::WeaponSetUnused } else { Code::CalcFailed };
        Err(Failure::new(code, short(message.as_deref().unwrap_or("sem resposta da ponte"))))
    }

    /// As habilidades da build carregada, com o DPS de cada grupo de gemas como principal. O PoB2 recalcula a build uma
    /// vez por grupo e volta ao principal no fim.
    pub fn skills(&mut self) -> Result<Vec<SkillDps>, Failure> {
        if self.build.is_none() {
            return Err(Failure::new(Code::NoBuildLoaded, "nenhuma build carregada"));
        }
        let read = || -> mlua::Result<Vec<SkillDps>> {
            let list: Table = self.lua.globals().get::<Function>("gde_skills")?.call(())?;
            let mut out = Vec::new();
            for row in list.sequence_values::<Table>() {
                let row = row?;
                let (dps, minion) = match row.get::<Option<Table>>("stats")? {
                    Some(table) => {
                        let stats = read_stats(Some(table))?;
                        let player = stats.get("CombinedDPS", false).filter(|v| *v > 0.0);
                        let minion = stats.get("CombinedDPS", true).filter(|v| *v > 0.0);
                        match (player, minion) {
                            (Some(value), _) => (Some(value), false),
                            (None, Some(value)) => (Some(value), true),
                            (None, None) => (Some(0.0), false),
                        }
                    }
                    None => (None, false),
                };
                out.push(SkillDps {
                    index: row.get::<Option<u32>>("index")?.unwrap_or(0),
                    name: row.get::<Option<String>>("name")?.unwrap_or_default(),
                    dps,
                    minion,
                });
            }
            Ok(out)
        };
        read().map_err(|err| lua_failure(Code::CalcFailed, &err))
    }

    fn global(&self, name: &str) -> Result<Function, Failure> {
        self.lua.globals().get::<Function>(name).map_err(|err| lua_failure(Code::PobBootFailed, &err))
    }
}

/// Lê a build do disco conferindo o tamanho antes.
fn read_build(path: &Path) -> Result<String, Failure> {
    let missing = || Failure::new(Code::BuildNotFound, format!("não abriu {}", path.display()));
    let size = fs::metadata(path).map_err(|_| missing())?.len();
    if size > MAX_BUILD_BYTES {
        return Err(Failure::new(Code::BuildTooBig, format!("{size} bytes")));
    }
    fs::read_to_string(path).map_err(|_| missing())
}

fn stamp(path: &Path) -> Stamp {
    fs::metadata(path).map(|m| (m.modified().ok(), m.len())).unwrap_or((None, 0))
}

/// A versão do começo do `manifest.xml`.
fn read_version(path: &Path) -> Option<String> {
    let mut head = Vec::with_capacity(MANIFEST_HEAD_BYTES);
    fs::File::open(path).ok()?.take(MANIFEST_HEAD_BYTES as u64).read_to_end(&mut head).ok()?;
    gde_core::pob::manifest_version(&String::from_utf8_lossy(&head))
}

/// As funções que o Rust dá ao Lua antes do `hospede.lua`.
fn install(lua: &Lua, fence: &Rc<Fence>) -> mlua::Result<()> {
    let globals = lua.globals();

    let gate = fence.clone();
    globals.set(
        "gde_allow",
        lua.create_function(move |_, (path, mode): (String, Option<String>)| {
            let write = mode.as_deref().is_some_and(|m| m.contains(['w', 'a', '+']));
            Ok(match gate.check(&path, write) {
                Ok(real) => (Some(real.to_string_lossy().into_owned()), None),
                Err(why) => (None, Some(format!("{path}: {why}"))),
            })
        })?,
    )?;

    // O `loadfile` com a cerca e sem a linha "#@" do começo (mantendo a quebra, para os números de linha baterem). Só
    // texto: nada de bytecode.
    let gate = fence.clone();
    globals.set(
        "loadfile",
        lua.create_function(move |lua, path: String| {
            let real = match gate.check(&path, false) {
                Ok(real) => real,
                Err(why) => return Ok((None, Some(format!("{path}: {why}")))),
            };
            let mut source = match fs::read(&real) {
                Ok(bytes) => bytes,
                Err(err) => return Ok((None, Some(format!("{path}: {err}")))),
            };
            if source.first() == Some(&b'#') {
                let end = source.iter().position(|&b| b == b'\n').unwrap_or(source.len());
                source.drain(..end);
            }
            match lua.load(source).set_name(format!("@{path}")).set_mode(ChunkMode::Text).into_function() {
                Ok(function) => Ok((Some(function), None::<String>)),
                Err(err) => Ok((None, Some(err.to_string()))),
            }
        })?,
    )?;

    globals.set(
        "gde_log",
        lua.create_function(|_, text: String| {
            let mut err = std::io::stderr().lock();
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let _ = writeln!(err, "[pob] {line}");
            }
            Ok(())
        })?,
    )?;

    globals.set("GDE_PACKAGE_PATH", fence.package_path())?;
    let stats = lua.create_table()?;
    stats.set("player", lua.create_sequence_from(PLAYER_STATS)?)?;
    stats.set("minion", lua.create_sequence_from(MINION_STATS)?)?;
    globals.set("GDE_STATS", stats)?;
    Ok(())
}

fn read_stats(table: Option<Table>) -> mlua::Result<Stats> {
    let mut stats = Stats::default();
    let Some(table) = table else { return Ok(stats) };
    for (side, map) in [("player", &mut stats.player), ("minion", &mut stats.minion)] {
        let Some(values) = table.get::<Option<Table>>(side)? else { continue };
        for pair in values.pairs::<String, f64>() {
            let (key, value) = pair?;
            if value.is_finite() {
                map.insert(key, value);
            }
        }
    }
    Ok(stats)
}

fn read_comparison(table: &Table) -> mlua::Result<Comparison> {
    let item = table.get::<Table>("item")?;
    let text = |t: &Table, key: &str| -> mlua::Result<String> { Ok(t.get::<Option<String>>(key)?.unwrap_or_default()) };
    let mut slots = Vec::new();
    for slot in table.get::<Table>("slots")?.sequence_values::<Table>() {
        let slot = slot?;
        slots.push(SlotChange {
            slot: text(&slot, "slot")?,
            replacing: slot.get::<Option<String>>("replacing")?,
            after: read_stats(slot.get::<Option<Table>>("after")?)?,
        });
    }
    Ok(Comparison {
        item: ItemInfo {
            name: text(&item, "name")?,
            base: text(&item, "base")?,
            rarity: text(&item, "rarity")?,
            unread: item.get::<Option<u32>>("unread")?.unwrap_or(0),
        },
        before: read_stats(table.get::<Option<Table>>("before")?)?,
        slots,
    })
}

fn read_trade_weights(table: &Table) -> mlua::Result<TradeWeights> {
    let text = |t: &Table, key: &str| -> mlua::Result<String> { Ok(t.get::<Option<String>>(key)?.unwrap_or_default()) };
    let item = match table.get::<Option<Table>>("item")? {
        Some(item) => Some(ItemInfo { name: text(&item, "name")?, base: text(&item, "base")?, rarity: text(&item, "rarity")?, ..Default::default() }),
        None => None,
    };
    let mut stats = Vec::new();
    for stat in table.get::<Table>("stats")?.sequence_values::<Table>() {
        let stat = stat?;
        stats.push(StatWeight::new(text(&stat, "stat")?, stat.get::<Option<f64>>("weight")?.unwrap_or(0.0)));
    }
    let mut mods = Vec::new();
    for entry in table.get::<Table>("mods")?.sequence_values::<Table>() {
        let entry = entry?;
        let id = text(&entry, "id")?;
        let (Some(weight), Some(gain)) = (entry.get::<Option<f64>>("weight")?, entry.get::<Option<f64>>("gain")?) else {
            continue;
        };
        if !id.is_empty() && weight.is_finite() && gain.is_finite() {
            mods.push(ModWeight { id, text: text(&entry, "text")?, weight, gain });
        }
    }
    // O JSON que o PoB2 montou (com o `dkjson` dele). Se não for JSON (um número infinito vira texto solto), fica sem.
    let query = table
        .get::<Option<String>>("query")?
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
    let min_weight = query
        .as_ref()
        .and_then(|q| q.pointer("/query/stats/0/value/min"))
        .and_then(serde_json::Value::as_f64)
        .filter(|min| min.is_finite())
        .unwrap_or(0.0)
        .max(0.0);
    Ok(TradeWeights {
        slot: text(table, "slot")?,
        category: text(table, "category")?,
        pob_category: text(table, "pob_category")?,
        item,
        temporary: table.get::<Option<bool>>("temporary")?.unwrap_or(false),
        stats,
        min_weight,
        mods,
        query,
        attributes: read_slot_attributes(table.get::<Option<Table>>("attributes")?)?,
    })
}

/// Os atributos com o item do slot e sem ele (`slotAttributes` da `busca.lua`). O que vier incompleto fica de fora.
fn read_slot_attributes(list: Option<Table>) -> mlua::Result<Vec<SlotAttribute>> {
    let mut out = Vec::new();
    let Some(list) = list else { return Ok(out) };
    for entry in list.sequence_values::<Table>() {
        let entry = entry?;
        let attr = match entry.get::<Option<String>>("attr")?.as_deref() {
            Some("Str") => Attr::Str,
            Some("Dex") => Attr::Dex,
            Some("Int") => Attr::Int,
            _ => continue,
        };
        let number = |key: &str| -> mlua::Result<Option<f64>> {
            Ok(entry.get::<Option<f64>>(key)?.filter(|value| value.is_finite()))
        };
        let (Some(have), Some(need), Some(have_without), Some(need_without)) =
            (number("have")?, number("need")?, number("have_without")?, number("need_without")?)
        else {
            continue;
        };
        out.push(SlotAttribute { attr, have, need, have_without, need_without });
    }
    Ok(out)
}

fn lua_failure(code: Code, err: &mlua::Error) -> Failure {
    let text = err.to_string();
    let _ = writeln!(std::io::stderr().lock(), "[pob] {text}");
    Failure::new(code, short(&text))
}

/// A mensagem cortada (no limite de caractere, não de byte).
fn short(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(MAX_MESSAGE) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_owned(),
    }
}

// ─────────────────────────────── a cerca ───────────────────────────────

/// O que o Lua pode abrir.
struct Fence {
    /// A pasta do PoB2 (a da `Launch.lua`): caminho relativo é dela.
    base: PathBuf,
    /// Onde o Lua pode ler: a pasta do PoB2 e, no código-fonte (`.../src`), a de cima.
    roots: Vec<PathBuf>,
    denied: Cell<usize>,
}

/// Arquivos que o Lua nunca abre, em pasta nenhuma: o login do jogador, a resposta da API da conta e o marcador de
/// instalação nova (que faria o PoB2 tentar se atualizar).
const RESERVED: [&str; 3] = ["settings.xml", "poe_api_response.json", "first.run"];

/// A pasta das coisas do jogador no Rusty PoB (as builds e o `Settings.xml`): o motor não precisa de nada dela.
const PRIVATE_DIR: &str = "userdata";

/// O que o Lua ouve quando a cerca recusa: o mesmo que ouviria de um arquivo que não existe (ou sem permissão, para
/// gravar), para o PoB2 seguir o caminho dele de "arquivo ausente".
const NOT_FOUND: &str = "No such file or directory";
const NO_WRITE: &str = "Permission denied";

impl Fence {
    fn new(program: &Path) -> Self {
        let mut roots = vec![program.to_path_buf()];
        if program.file_name().is_some_and(|name| name.eq_ignore_ascii_case("src")) {
            roots.extend(program.parent().map(Path::to_path_buf));
        }
        Self { base: program.to_path_buf(), roots, denied: Cell::new(0) }
    }

    /// O caminho de verdade que o Lua pode abrir, ou o motivo da recusa (contada em [`Fence::denied`]).
    fn check(&self, path: &str, write: bool) -> Result<PathBuf, &'static str> {
        let verdict = self.decide(path, write);
        if let Err(why) = verdict {
            self.denied.set(self.denied.get() + 1);
            // Só o caminho pedido pelo PoB2, nunca conteúdo: para saber o que ele tentou.
            let _ = writeln!(std::io::stderr().lock(), "[pob] cerca recusou {path:?} ({why})");
        }
        verdict
    }

    fn decide(&self, path: &str, write: bool) -> Result<PathBuf, &'static str> {
        if write {
            return Err(NO_WRITE);
        }
        if path.is_empty() || path.contains('\0') {
            return Err(NOT_FOUND);
        }
        let raw = Path::new(path);
        let full = normalize(&if raw.is_absolute() { raw.to_path_buf() } else { self.base.join(raw) });
        let Some(root) = self.roots.iter().find(|root| full.starts_with(root)) else { return Err(NOT_FOUND) };
        let inside = full.strip_prefix(root).unwrap_or(&full);
        let private =
            inside.components().any(|c| matches!(c, Component::Normal(name) if name.eq_ignore_ascii_case(PRIVATE_DIR)));
        let reserved = full.file_name().is_some_and(|name| RESERVED.iter().any(|r| name.eq_ignore_ascii_case(r)));
        if private || reserved {
            return Err(NOT_FOUND);
        }
        Ok(full)
    }

    /// Onde o `require` procura: as bibliotecas Lua do PoB2 (`lua/` na instalação, `runtime/lua/` no código-fonte).
    fn package_path(&self) -> String {
        let mut dirs = vec![self.base.join("lua"), self.base.clone()];
        if self.roots.len() > 1 {
            dirs.extend(self.roots[1..].iter().map(|root| root.join("runtime").join("lua")));
        }
        let mut parts = Vec::new();
        for dir in dirs {
            let dir = dir.to_string_lossy().into_owned();
            let sep = std::path::MAIN_SEPARATOR;
            parts.push(format!("{dir}{sep}?.lua"));
            parts.push(format!("{dir}{sep}?{sep}init.lua"));
        }
        parts.join(";")
    }
}

/// O caminho sem `.` e `..`, sem olhar o disco (o `..` além da raiz fica na raiz).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// O PoB2 de mentira (`tests/pob-falso`), copiado para uma pasta de teste: se a cerca falhar, o estrago fica lá.
    pub(crate) struct Falso {
        pub dir: PathBuf,
    }

    impl Falso {
        pub fn novo(nome: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-pob-falso-{nome}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            copiar(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pob-falso"), &dir.join("PoB2"));
            // Existe, para a recusa ser da cerca e não de arquivo ausente.
            fs::write(dir.join("fora.txt"), "fora da pasta do PoB2").unwrap();
            Self { dir }
        }

        pub fn programa(&self) -> PathBuf {
            self.dir.join("PoB2")
        }

        pub fn build(&self, xml: &str) -> PathBuf {
            let path = self.dir.join("builds").join("minha.xml");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, xml).unwrap();
            path
        }
    }

    impl Drop for Falso {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn copiar(de: &Path, para: &Path) {
        fs::create_dir_all(para).unwrap();
        for entrada in fs::read_dir(de).unwrap() {
            let entrada = entrada.unwrap();
            let destino = para.join(entrada.file_name());
            if entrada.file_type().unwrap().is_dir() {
                copiar(&entrada.path(), &destino);
            } else {
                fs::copy(entrada.path(), destino).unwrap();
            }
        }
    }

    pub(crate) const BUILD: &str = r#"<PathOfBuilding2><Build level="90" className="Witch" ascendClassName="Infernalist">
        <PlayerStat stat="Life" value="1000"/></Build></PathOfBuilding2>"#;

    pub(crate) const ELMO: &str = "Item Class: Helmets\nRarity: Rare\nTeste Elmo\nKnight Armet\n--------\n\
                                   Item Level: 80\n--------\n+120 to maximum Life\n";

    #[test]
    fn a_cerca_so_deixa_ler_a_pasta_do_pob2() {
        let fence = Fence::new(Path::new("/jogos/PoB2"));
        assert_eq!(fence.check("Modules/Main.lua", false), Ok(PathBuf::from("/jogos/PoB2/Modules/Main.lua")));
        assert_eq!(fence.check("./Data/../Data/Gems.lua", false), Ok(PathBuf::from("/jogos/PoB2/Data/Gems.lua")));
        assert_eq!(fence.check("/jogos/PoB2/lua/xml.lua", false), Ok(PathBuf::from("/jogos/PoB2/lua/xml.lua")));
        for fora in ["../outro/arquivo", "/etc/passwd", "/Settings.xml", "Data/../../PoB2-copia/x.lua", ""] {
            assert_eq!(fence.check(fora, false), Err(NOT_FOUND), "{fora}");
        }
        for privado in [
            "userdata/Path of Building (PoE2)/Settings.xml",
            "userdata/Path of Building (PoE2)/Builds/minha.xml",
            "UserData/qualquer.txt",
            "Settings.xml",
            "Data/SETTINGS.XML",
            "poe_api_response.json",
            "first.run",
        ] {
            assert_eq!(fence.check(privado, false), Err(NOT_FOUND), "{privado}");
        }
        assert_eq!(fence.check("Modules/Main.lua", true), Err(NO_WRITE), "nada de gravar, nem dentro da pasta");
        assert_eq!(fence.denied.get(), 13);
        // Uma pasta pessoal chamada "userdata" acima do PoB2 não tranca tudo: só a de dentro dele conta.
        let acima = Fence::new(Path::new("/home/userdata/PoB2"));
        assert!(acima.check("Launch.lua", false).is_ok());
    }

    #[test]
    fn no_codigo_fonte_le_a_pasta_de_cima() {
        let fence = Fence::new(Path::new("/git/PathOfBuilding-PoE2/src"));
        assert_eq!(fence.check("../manifest.xml", false), Ok(PathBuf::from("/git/PathOfBuilding-PoE2/manifest.xml")));
        assert!(fence.check("../runtime/lua/xml.lua", false).is_ok());
        assert_eq!(fence.check("../../fora.txt", false), Err(NOT_FOUND));
        // O `package.path` sai com a barra do sistema (`\` no Windows): aqui a conferência é só das pastas.
        let path = fence.package_path().replace('\\', "/");
        assert!(path.contains("/git/PathOfBuilding-PoE2/src/lua/?.lua"), "{path}");
        assert!(path.contains("/git/PathOfBuilding-PoE2/runtime/lua/?/init.lua"), "{path}");
    }

    #[test]
    fn sobe_o_pob2_falso_e_recusa_o_que_ele_tenta_fora_da_cerca() {
        let falso = Falso::novo("cerca");
        let engine = Engine::open(&falso.programa()).unwrap();
        assert_eq!(engine.status().version.as_deref(), Some("9.9.9"));
        // O falso tenta, ao subir: ler o Settings.xml da userdata, ler fora da pasta, gravar, apagar, renomear, abrir o
        // first.run e o `require` de um módulo da userdata, que conta uma vez em cada um dos 4 lugares onde procura (ver
        // `tests/pob-falso/Launch.lua`).
        assert_eq!(engine.denied(), 10);
        let lua_resultados: Table = engine.lua.globals().get("TENTATIVAS").unwrap();
        for chave in ["settings", "fora", "escrita", "apagar", "renomear", "primeira", "modulo_privado"] {
            assert_eq!(lua_resultados.get::<Value>(chave).unwrap(), Value::Nil, "{chave}");
        }
        assert_eq!(lua_resultados.get::<String>("dados").unwrap(), "lido de dentro da pasta\n", "dentro da pasta lê");
        assert!(lua_resultados.get::<bool>("require").unwrap(), "o require acha o lua/ do PoB2");
        assert!(!falso.programa().join("escrito.txt").exists(), "nada gravado");
        assert!(!Path::new("escrito.txt").exists(), "nem na pasta do processo");
        assert!(falso.programa().join("Launch.lua").exists(), "nada apagado");
    }

    #[test]
    fn carrega_a_build_e_compara_o_item_em_cada_slot() {
        let falso = Falso::novo("compara");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        assert_eq!(engine.evaluate(ELMO).unwrap_err().code, Code::NoBuildLoaded);
        let build = falso.build(BUILD);
        let resumo = engine.load_build(&build).unwrap();
        assert_eq!((resumo.class.as_str(), resumo.ascendancy.as_str(), resumo.level), ("Witch", "Infernalist", 90));
        assert_eq!(resumo.player("Life"), Some(1000.0));
        assert_eq!(resumo.player("FireResist"), Some(75.0));
        assert_eq!(resumo.player("Estranho"), None, "só as chaves pedidas");
        assert_eq!(resumo.minion("CombinedDPS"), Some(5000.0));

        let elmo = engine.evaluate(ELMO).unwrap();
        assert_eq!((elmo.item.name.as_str(), elmo.item.base.as_str(), elmo.item.rarity.as_str()), ("Teste Elmo", "Knight Armet", "RARE"));
        assert_eq!(elmo.slots.len(), 1);
        let slot = &elmo.slots[0];
        assert_eq!((slot.slot.as_str(), slot.replacing.as_deref()), ("Helmet", Some("Elmo Velho")));
        assert_eq!(elmo.delta(slot, "Life", false), Some(70.0), "+120 do novo, -50 do velho");
        assert_eq!(elmo.delta(slot, "CombinedDPS", true), Some(70.0));
        assert!(!elmo.before.player.contains_key("Armour"), "NaN fica de fora");
        assert!(!elmo.before.player.contains_key("Evasion"), "infinito fica de fora");

        let anel = "Item Class: Rings\r\nRarity: Magic\r\nAnel Teste\r\nGold Ring\r\n--------\r\n+30 to maximum Life\r\n";
        let texto_anel = anel;
        let anel = engine.evaluate(texto_anel).unwrap();
        let nomes: Vec<(&str, Option<&str>)> = anel.slots.iter().map(|s| (s.slot.as_str(), s.replacing.as_deref())).collect();
        assert_eq!(nomes, vec![("Ring 1", None), ("Ring 2", None)], "o slot escondido e o da outra arma ficam de fora");
        assert_eq!(anel.delta(&anel.slots[0], "Life", false), Some(30.0));

        // A busca de upgrades pede um slot só.
        let so_um = engine.evaluate_in(texto_anel, Some(" Ring 2 ")).unwrap();
        assert_eq!(so_um.slots.iter().map(|s| s.slot.as_str()).collect::<Vec<_>>(), ["Ring 2"]);
        assert_eq!(so_um.slots[0].after, anel.slots[1].after, "a mesma conta de quando vinha junto com o Ring 1");
        assert_eq!(so_um.before, anel.before);
        assert!(engine.evaluate_in(texto_anel, Some("Helmet")).unwrap().slots.is_empty(), "não cabe no slot pedido");
        assert!(engine.evaluate_in(texto_anel, Some("Ring 3")).unwrap().slots.is_empty(), "o slot escondido continua fora");
        assert_eq!(engine.evaluate_in(texto_anel, Some("")).unwrap().slots.len(), 2, "slot vazio é como nenhum");
    }

    #[test]
    fn os_erros_tem_o_codigo_certo() {
        let falso = Falso::novo("erros");
        assert_eq!(Engine::open(&falso.dir).err().map(|f| f.code), Some(Code::PobPathInvalid), "pasta sem a Launch.lua");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        assert_eq!(engine.load_build(&falso.dir.join("sumiu.xml")).unwrap_err().code, Code::BuildNotFound);
        let quebrada = falso.build("<PathOfBuilding2><Build className=\"Quebrada\"/></PathOfBuilding2>");
        let erro = engine.load_build(&quebrada).unwrap_err();
        assert_eq!(erro.code, Code::BuildParseFailed);
        assert!(erro.message.contains("build quebrada"), "a mensagem do PoB2: {}", erro.message);
        assert_eq!(engine.load_build(&falso.build("não é xml")).unwrap_err().code, Code::BuildParseFailed);
        assert_eq!(engine.evaluate(ELMO).unwrap_err().code, Code::NoBuildLoaded, "build que falhou não fica carregada");

        engine.load_build(&falso.build(BUILD)).unwrap();
        assert_eq!(engine.evaluate("qualquer coisa").unwrap_err().code, Code::ItemParseFailed);
        let frasco = "Item Class: Life Flasks\nRarity: Normal\nUltimate Life Flask\n";
        assert_eq!(engine.evaluate(frasco).unwrap_err().code, Code::ItemUnsupported);
        assert_eq!(engine.evaluate("  ").unwrap_err().code, Code::InvalidInput);
        assert_eq!(engine.evaluate(&"x".repeat(MAX_ITEM_BYTES + 1)).unwrap_err().code, Code::InvalidInput);
        let erro = engine.evaluate("Item Class: Helmets\nRarity: Rare\nERRO NA CONTA\nKnight Armet\n").unwrap_err();
        assert_eq!(erro.code, Code::CalcFailed, "{erro}");
        assert!(engine.evaluate(ELMO).is_ok(), "um erro numa conta não derruba o motor");
    }

    /// Com o PoB2 desta máquina: `GDE_POB_DIR=<pasta da Launch.lua> GDE_POB_BUILD=<build.xml> cargo test -p gde-pob
    /// de_verdade -- --ignored`. Confere que os números calculados agora batem com os que o PoB2 gravou na build e que
    /// um anel cabe em algum slot. Não grava nada na instalação (a cerca recusa).
    ///
    /// A build tem de ter sido salva nesta mesma versão do PoB2: cada versão muda dados do jogo, e a conta de agora
    /// deixa de bater com a gravada sem nada estar errado no Guia (a 0.26.0 lê 60 de vida na runa em que a 0.25.0 lia
    /// 45; com a 0.25.0, a mesma build bate).
    #[test]
    #[ignore = "precisa do PoB2 instalado (GDE_POB_DIR) e de uma build salva nele (GDE_POB_BUILD)"]
    fn com_o_pob2_de_verdade() {
        let programa = std::env::var_os("GDE_POB_DIR").expect("GDE_POB_DIR");
        let build = PathBuf::from(std::env::var_os("GDE_POB_BUILD").expect("GDE_POB_BUILD"));
        let mut engine = Engine::open(Path::new(&programa)).unwrap();
        let agora = engine.load_build(&build).unwrap();
        let gravado = BuildSummary::parse(&fs::read_to_string(&build).unwrap()).unwrap();
        for stat in ["Life", "EnergyShield", "Mana", "TotalEHP", "FireResist", "ChaosResist"] {
            if let (Some(a), Some(g)) = (agora.player(stat), gravado.player(stat)) {
                assert!((a - g).abs() < 1.0, "{stat}: calculado {a}, gravado {g} (a build foi salva nesta versão do PoB2?)");
            }
        }
        let anel = "Item Class: Rings\nRarity: Rare\nGuia Anel\nRuby Ring\n--------\nItem Level: 80\n--------\n\
                    +80 to maximum Life\n+30% to Fire Resistance\n";
        let comparacao = engine.evaluate(anel).unwrap();
        assert!(comparacao.slots.iter().any(|s| s.slot.starts_with("Ring")), "{comparacao:?}");
        // Num slot só (a busca de upgrades), a mesma conta de quando vinha junto com os outros.
        for slot in &comparacao.slots {
            let so_um = engine.evaluate_in(anel, Some(&slot.slot)).unwrap();
            assert_eq!(so_um.slots.len(), 1, "{}", slot.slot);
            assert_eq!(so_um.slots[0].after, slot.after, "{}", slot.slot);
            assert_eq!(so_um.before, comparacao.before);
        }
        println!("{} {} {} · cerca recusou {}", agora.class, agora.ascendancy, agora.level, engine.denied());
    }

    /// A lista de habilidades com o PoB2 de verdade: cada grupo com o nome e o DPS como principal, a principal de volta no
    /// fim, e a escolha de outra muda o DPS da build (e volta).
    ///
    /// O PoB2 monta sozinho, na conta, o grupo da habilidade que vem de um item, de uma passiva ou do ataque padrão da
    /// arma, e o põe no fim da lista. A build salva numa versão anterior não tem os que os dados novos trouxeram (na
    /// 0.26.0, o Into the Shadows do Assassin e o Dagger Stab das adagas): a lista do motor fica maior que a da build,
    /// com os grupos gravados nos mesmos números.
    ///
    /// Na 0.27.0 aconteceu o contrário (medido em 21/12/2026 com duas builds salvas na 0.26.0): o PoB2 deixou de montar
    /// alguns desses grupos (o Into the Shadows que vinha da árvore, o de um item) e os tira ao abrir a build, então a
    /// lista do motor fica menor que a gravada e os grupos automáticos que vêm depois mudam de número. Este teste e o
    /// dos conjuntos falham com essas builds, e passam com a build salva de novo na 0.27.0.
    #[test]
    #[ignore = "precisa de GDE_POB_DIR e GDE_POB_BUILD"]
    fn com_o_pob2_de_verdade_lista_as_habilidades() {
        let programa = std::env::var_os("GDE_POB_DIR").expect("GDE_POB_DIR");
        let build = PathBuf::from(std::env::var_os("GDE_POB_BUILD").expect("GDE_POB_BUILD"));
        let mut engine = Engine::open(Path::new(&programa)).unwrap();
        let antes = engine.load_build(&build).unwrap().player("CombinedDPS");
        let gravado = BuildSummary::parse(&fs::read_to_string(&build).unwrap()).unwrap().skills;
        let inicio = std::time::Instant::now();
        let lista = engine.skills().unwrap();
        println!("{} grupos em {:.2} s", lista.len(), inicio.elapsed().as_secs_f64());
        for skill in &lista {
            let lido = gravado.group(skill.index).map(|g| g.name()).unwrap_or_default();
            println!("  {} {:?} (xml: {lido:?}) dps {:?} lacaios {}", skill.index, skill.name, skill.dps, skill.minion);
        }
        assert!(lista.len() >= gravado.groups.len(), "um por grupo do conjunto em uso: {} de {}", lista.len(), gravado.groups.len());
        for group in &gravado.groups {
            assert!(lista.iter().any(|s| s.index == group.index), "o grupo {} da build não veio", group.index);
        }
        assert_eq!(engine.summary().unwrap().player("CombinedDPS"), antes, "a principal volta no fim");
        let Some(outra) = lista.iter().find(|s| s.index != gravado.main && s.dps.is_some_and(|d| d > 0.0)) else {
            println!("a build só tem uma habilidade com dano: a troca da principal ficou sem conferir");
            return;
        };
        engine.ensure_main(Some(outra.index)).unwrap();
        let depois = engine.summary().unwrap().player("CombinedDPS");
        println!("principal {} → {}: {antes:?} → {depois:?}", gravado.main, outra.index);
        assert_eq!(depois.map(|d| d.round()), outra.dps.map(|d| d.round()));
        engine.ensure_main(None).unwrap();
        assert_eq!(engine.summary().unwrap().player("CombinedDPS"), antes);
    }

    /// O conjunto de armas com o PoB2 de verdade: para cada habilidade da build e cada conjunto, o `gde-core` (pelo
    /// `.xml`) e o motor dizem o mesmo sobre quem usa o quê, a busca vai à mão do conjunto pedido, e a build volta ao que
    /// era. `GDE_POB_DIR=... GDE_POB_BUILD=... cargo test -p gde-pob conjuntos_de_verdade -- --ignored --nocapture`.
    #[test]
    #[ignore = "precisa de GDE_POB_DIR e GDE_POB_BUILD"]
    fn com_o_pob2_de_verdade_conjuntos_de_verdade() {
        let programa = std::env::var_os("GDE_POB_DIR").expect("GDE_POB_DIR");
        let caminho = PathBuf::from(std::env::var_os("GDE_POB_BUILD").expect("GDE_POB_BUILD"));
        let mut engine = Engine::open(Path::new(&programa)).unwrap();
        let antes = engine.load_build(&caminho).unwrap();
        let build = BuildSummary::parse(&fs::read_to_string(&caminho).unwrap()).unwrap();
        let padrao = WeightOptions::default();
        for group in build.skills.usable() {
            engine.ensure_weapon_set(None).unwrap();
            engine.ensure_main(Some(group.index)).unwrap();
            let sozinho = match engine.trade_query("Weapon 1", None, &[], padrao) {
                Ok(pesos) => gde_core::pob::weapon_set_of(&pesos.slot).1,
                Err(_) => continue,
            };
            assert_eq!(build.weapon_set(Some(group.index)), sozinho, "{}: o conjunto das contas", group.name());
            for set in build.weapon_sets() {
                let inicio = std::time::Instant::now();
                let outcome = engine.ensure_weapon_set(Some(set));
                let trocar = inicio.elapsed().as_secs_f64();
                assert_eq!(outcome.is_ok(), group.uses_set(set), "{} no {set}: {outcome:?}", group.name());
                if outcome.is_err() {
                    println!("{} no conjunto {set}: não usa ({trocar:.2} s)", group.name());
                    continue;
                }
                let slot = gde_core::pob::slot_in_set("Weapon 1", set);
                let inicio = std::time::Instant::now();
                let dps = engine.summary().unwrap().player("CombinedDPS");
                match engine.trade_query("Weapon 1", None, &[], padrao) {
                    Ok(pesos) => {
                        assert_eq!(pesos.slot, slot);
                        // O PoB2 junta a base ao nome ("Dusk Stinger, Phantom Kris").
                        let (item, gravado) = (pesos.item.as_ref().unwrap(), build.item(&slot).unwrap());
                        assert!(item.name.starts_with(&gravado.name), "{slot}: {} e {}", item.name, gravado.name);
                        println!(
                            "{} no conjunto {set}: {slot} ({}), {} modificadores, DPS {dps:?}, troca {trocar:.2} s, pesos {:.2} s",
                            group.name(),
                            pesos.category,
                            pesos.mods.len(),
                            inicio.elapsed().as_secs_f64()
                        );
                    }
                    Err(falha) => println!("{} no conjunto {set}: {:?}", group.name(), falha.code),
                }
            }
        }
        engine.ensure_weapon_set(None).unwrap();
        engine.ensure_main(None).unwrap();
        assert_eq!(engine.summary().unwrap(), antes, "a build volta ao que era");
    }

    /// Uma build com quatro grupos de gemas: o PoB2 gravou o segundo como principal.
    pub(crate) const BUILD_HABILIDADES: &str = r#"<PathOfBuilding2><Build level="96" className="Druid" ascendClassName="Oracle"
        mainSocketGroup="2"><PlayerStat stat="Life" value="1000"/></Build>
        <Skills activeSkillSet="1"><SkillSet id="1">
        <Skill enabled="true" dps="3000"><Gem nameSpec="Volcano"/></Skill>
        <Skill enabled="true" dps="1200"><Gem nameSpec="Tornado"/></Skill>
        <Skill enabled="false" dps="900"><Gem nameSpec="Wing Blast"/></Skill>
        <Skill enabled="true" lacaio="1"><Gem nameSpec="Summon Wolf"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Barkskin"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;

    #[test]
    fn a_habilidade_principal_troca_so_na_memoria() {
        let falso = Falso::novo("habilidade");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        assert_eq!(engine.skills().unwrap_err().code, Code::NoBuildLoaded);
        let build = falso.build(BUILD_HABILIDADES);
        let dps = |engine: &Engine| engine.summary().unwrap().player("CombinedDPS");
        let resumo = engine.load_build(&build).unwrap();
        assert_eq!(resumo.player("CombinedDPS"), Some(1200.0), "a do PoB2: o grupo 2");

        let lista = engine.skills().unwrap();
        let linhas: Vec<(u32, &str, Option<f64>, bool)> =
            lista.iter().map(|s| (s.index, s.name.as_str(), s.dps, s.minion)).collect();
        assert_eq!(
            linhas,
            vec![
                (1, "Volcano", Some(3000.0), false),
                (2, "Tornado", Some(1200.0), false),
                (3, "Wing Blast", None, false),
                (4, "Summon Wolf", Some(5000.0), true),
                (5, "Barkskin", Some(0.0), false),
            ],
            "o desligado fica sem número; o de lacaios, o dos lacaios; o sem dano, zero"
        );
        assert_eq!(dps(&engine), Some(1200.0), "a lista volta à principal no fim");

        engine.ensure_main(Some(1)).unwrap();
        assert_eq!(dps(&engine), Some(3000.0));
        let elmo = engine.evaluate(ELMO).unwrap();
        assert_eq!(elmo.before.player.get("CombinedDPS"), Some(&3000.0), "a comparação usa a escolhida");
        engine.ensure_main(Some(3)).unwrap();
        assert_eq!(dps(&engine), Some(1200.0), "o desligado não pode ser o principal: volta à do PoB2");
        engine.ensure_main(Some(9)).unwrap();
        assert_eq!(dps(&engine), Some(1200.0), "o grupo que não existe também");
        engine.ensure_main(Some(1)).unwrap();
        engine.ensure_main(None).unwrap();
        assert_eq!(dps(&engine), Some(1200.0), "volta à do PoB2");
        assert_eq!(fs::read_to_string(&build).unwrap(), BUILD_HABILIDADES, "a build no disco não muda");

        engine.ensure_main(Some(1)).unwrap();
        assert_eq!(engine.load_build(&build).unwrap().player("CombinedDPS"), Some(1200.0), "carregar de novo esquece");
    }

    #[test]
    fn recarrega_a_build_quando_o_arquivo_muda() {
        let falso = Falso::novo("recarrega");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        let build = falso.build(BUILD);
        assert!(engine.ensure_build(&build).unwrap().is_some(), "a primeira vez carrega");
        assert!(engine.ensure_build(&build).unwrap().is_none(), "sem mudança, não recarrega");
        fs::write(&build, BUILD.replace("1000", "25000")).unwrap();
        let resumo = engine.ensure_build(&build).unwrap().expect("o arquivo mudou de tamanho: recarrega");
        assert_eq!(resumo.player("Life"), Some(25000.0));
        assert_eq!(engine.status().build.as_deref(), Some(build.as_path()));
    }

    // ─────────────────────────── a busca de upgrades ───────────────────────────

    fn global_i64(engine: &Engine, nome: &str) -> i64 {
        engine.lua.globals().get::<Option<i64>>(nome).unwrap().unwrap_or(0)
    }

    /// Quantos avisos estão abertos no `main` do PoB2 e quantos itens a build tem.
    fn avisos_e_itens(engine: &Engine) -> (usize, usize, Option<i64>) {
        let globais = engine.lua.globals();
        let avisos = globais.get::<Table>("main").unwrap().get::<Table>("popups").unwrap().raw_len();
        let aba = globais.get::<Table>("build").unwrap().get::<Table>("itemsTab").unwrap();
        let itens = aba.get::<Table>("items").unwrap().pairs::<i64, Table>().count();
        let elmo = aba.get::<Table>("slots").unwrap().get::<Table>("Helmet").unwrap().get::<Option<i64>>("selItemId").unwrap();
        (avisos, itens, elmo)
    }

    #[test]
    fn os_pesos_da_busca_vem_do_gerador_do_pob2() {
        let falso = Falso::novo("busca");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        let padrao = WeightOptions::default();
        assert_eq!(engine.trade_query("Helmet", None, &[], padrao).unwrap_err().code, Code::NoBuildLoaded);
        assert_eq!(global_i64(&engine, "GERADORES"), 0, "o gerador só nasce na primeira busca");
        engine.load_build(&falso.build(BUILD)).unwrap();

        let elmo = engine.trade_query("Helmet", None, &[], padrao).unwrap();
        assert_eq!((elmo.slot.as_str(), elmo.category.as_str(), elmo.pob_category.as_str()), ("Helmet", "armour.helmet", "Helmet"));
        assert_eq!(elmo.item.as_ref().map(|i| (i.name.as_str(), i.base.as_str())), Some(("Elmo Velho", "Knight Armet")));
        assert!(!elmo.temporary);
        assert_eq!(elmo.stats, StatWeight::defaults(), "sem pesos, os de fábrica");
        let mods: Vec<(&str, &str, f64, f64)> =
            elmo.mods.iter().map(|m| (m.id.as_str(), m.text.as_str(), m.weight, m.gain)).collect();
        assert_eq!(
            mods,
            vec![
                ("explicit.stat_3299347043", "+# to maximum Life", 1.5, 30.0),
                ("enchant.stat_2901986750", "+#% to all Elemental Resistances", 1.5, 3.0),
            ],
            "do maior ganho para o menor; o de ganho negativo fica de fora"
        );
        assert_eq!(elmo.min_weight, 37.5, "metade do ganho do item do slot");
        // O falso é a 9.9.9: entrega a tabela da busca, como a 0.24.0, e a ponte a vira no mesmo JSON de antes.
        let query = elmo.query.as_ref().expect("o JSON que o PoB2 montou");
        assert_eq!(query.pointer("/query/filters/type_filters/filters/category/option").unwrap(), "armour.helmet");
        assert_eq!(query.pointer("/query/status/option").unwrap(), "securable");
        assert_eq!(query.pointer("/query/stats/0/filters/0/id").unwrap(), "explicit.stat_3299347043");
        assert_eq!(query.pointer("/query/stats/1/type").unwrap(), "and");
        let opcoes: Table = engine.lua.globals().get("ULTIMAS_OPCOES").unwrap();
        assert!(opcoes.get::<bool>("includeCorrupted").unwrap());
        assert!(!opcoes.get::<bool>("includeRunes").unwrap());
        assert!(opcoes.get::<bool>("includeMirrored").unwrap(), "sem o filtro de espelhados: a busca do site é do app");
        assert_eq!(opcoes.get::<Value>("jewelType").unwrap(), Value::Nil, "não é joia");
        assert_eq!(avisos_e_itens(&engine), (0, 1, Some(1)), "o aviso fechou e a build ficou como estava");
        // Os atributos com o elmo e com o slot vazio: o elmo dá 30 de Inteligência.
        let int = elmo.attributes.iter().find(|a| a.attr == Attr::Int).expect("a Inteligência");
        assert_eq!((int.have, int.need, int.have_without, int.need_without), (90.0, 80.0, 60.0, 80.0));
        assert_eq!(elmo.attributes.len(), 3);

        // Pesos pedidos: a conta que o PoB2 não tem (ou que ele não usa para item) fica de fora.
        let pedidos = [StatWeight::new("Life", 2.0), StatWeight::new("Inventada", 1.0), StatWeight::new("Ignorado", 1.0)];
        let so_vida =
            engine.trade_query("Helmet", None, &pedidos, WeightOptions { include_corrupted: false, include_runes: true }).unwrap();
        assert_eq!(so_vida.stats, vec![StatWeight::new("Life", 2.0)]);
        assert_eq!(so_vida.mods.iter().map(|m| (m.id.as_str(), m.gain)).collect::<Vec<_>>(), vec![("explicit.stat_3299347043", 40.0)]);
        assert!(engine.lua.globals().get::<Table>("ULTIMAS_OPCOES").unwrap().get::<bool>("includeRunes").unwrap());

        let anel = engine.trade_query(" Ring 2 ", None, &[], padrao).unwrap();
        assert_eq!((anel.slot.as_str(), anel.category.as_str(), anel.item.as_ref()), ("Ring 2", "accessory.ring", None));
        assert_eq!(anel.min_weight, 0.0, "slot vazio");
        let ganhos: Vec<f64> = anel.mods.iter().map(|m| m.gain).collect();
        assert_eq!(ganhos, vec![15.0, 12.0]);
        let int = anel.attributes.iter().find(|a| a.attr == Attr::Int).expect("a Inteligência");
        assert_eq!((int.have, int.have_without), (90.0, 90.0), "o slot vazio não muda nada");
        assert_eq!(global_i64(&engine, "GERADORES"), 1, "o mesmo gerador em todas as buscas");
        assert_eq!(global_i64(&engine, "RECALCULOS"), 0, "sem item copiado, a build não é recalculada");
    }

    #[test]
    fn a_arma_e_a_da_mao_do_conjunto_em_uso() {
        let falso = Falso::novo("busca-arma");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        engine.load_build(&falso.build(BUILD)).unwrap();
        let padrao = WeightOptions::default();
        let maca = "Item Class: One Hand Maces\nRarity: Rare\nMaça Teste\nWooden Club\n--------\n+10 to maximum Life\n";

        assert_eq!(engine.trade_query("Weapon 1", None, &[], padrao).unwrap_err().code, Code::SlotEmpty, "mão vazia");
        let pesos = engine.trade_query("Weapon 1", Some(maca), &[], padrao).unwrap();
        assert_eq!((pesos.slot.as_str(), pesos.category.as_str(), pesos.pob_category.as_str()), ("Weapon 1", "weapon.onemace", "1HMace"));
        assert!(pesos.temporary, "com o item copiado, a mão vazia tem busca");
        assert_eq!(pesos.mods.iter().map(|m| (m.id.as_str(), m.gain)).collect::<Vec<_>>(), vec![("explicit.stat_3299347043", 45.0)]);
        let elmo = "Item Class: Helmets\nRarity: Rare\nElmo\nKnight Armet\n";
        assert_eq!(engine.trade_query("Weapon 1", Some(elmo), &[], padrao).unwrap_err().code, Code::BaselineInvalid);

        // A mão do item copiado: o foco só cabe na segunda; a maça vai para a mão que já tem maça; com maça nas duas, fica
        // a pedida.
        engine.lua.load("local s = build.itemsTab.slots
            s['Weapon 2'] = setmetatable({ slotName = 'Weapon 2', selItemId = 0, weaponSet = 1, shown = s['Weapon 1'].shown }, getmetatable(s['Weapon 1']))
            build.itemsTab.items[2] = { id = 2, name = 'Maça Velha', baseName = 'Wooden Club', type = 'One Hand Maces', rarity = 'RARE', vida = 0 }
            table.insert(build.itemsTab.itemOrderList, 2)").exec().unwrap();
        let foco = "Item Class: Foci\nRarity: Rare\nFoco Teste\nTwig Focus\n";
        let pesos = engine.trade_query("Weapon 1", Some(foco), &[], padrao).unwrap();
        assert_eq!((pesos.slot.as_str(), pesos.category.as_str()), ("Weapon 2", "armour.focus"), "só cabe na segunda mão");
        // O Targe: a 0.28.0 e a 0.28.1 do PoB2 o mandam para a categoria dos focos; a resposta e o JSON da busca saem com
        // a categoria dele no site.
        let targe = "Item Class: Targes\nRarity: Rare\nTarge Teste\nHardwood Targe\n";
        let pesos = engine.trade_query("Weapon 2", Some(targe), &[], padrao).unwrap();
        assert_eq!((pesos.category.as_str(), pesos.pob_category.as_str()), ("armour.targe", "Targe"));
        let na_busca = pesos.query.as_ref().and_then(|q| q.pointer("/query/filters/type_filters/filters/category/option"));
        assert_eq!(na_busca.and_then(|v| v.as_str()), Some("armour.targe"), "a busca vai para os targes");
        assert_eq!(engine.trade_query("Weapon 1", Some(maca), &[], padrao).unwrap().slot, "Weapon 1", "cabe nas duas, nenhuma tem maça");
        engine.lua.load("build.itemsTab.slots['Weapon 2'].selItemId = 2").exec().unwrap();
        assert_eq!(engine.trade_query("Weapon 1", Some(maca), &[], padrao).unwrap().slot, "Weapon 2", "a mão que tem maça");
        engine.lua.load("build.itemsTab.slots['Weapon 1'].selItemId = 2").exec().unwrap();
        assert_eq!(engine.trade_query("Weapon 1", Some(maca), &[], padrao).unwrap().slot, "Weapon 1", "maça nas duas: fica a pedida");
        assert_eq!(engine.trade_query("Weapon 2", None, &[], padrao).unwrap().slot, "Weapon 2", "sem item copiado, a mão pedida");

        // O segundo conjunto em uso: a mesma "Weapon 1" do menu é a "Weapon 1 Swap" da build.
        engine.lua.load("build.itemsTab.activeItemSet.useSecondWeaponSet = true").exec().unwrap();
        assert_eq!(engine.trade_query("Weapon 1", None, &[], padrao).unwrap_err().code, Code::SlotEmpty);
        engine.lua.load("build.itemsTab.items[3] = { id = 3, name = 'Maça Velha', baseName = 'Wooden Club', rarity = 'RARE', vida = 0 }
            table.insert(build.itemsTab.itemOrderList, 3)
            build.itemsTab.slots['Weapon 1 Swap'].selItemId = 3").exec().unwrap();
        let swap = engine.trade_query("Weapon 1", None, &[], padrao).unwrap();
        assert_eq!(swap.slot, "Weapon 1 Swap");
        assert_eq!(swap.item.as_ref().map(|i| i.name.as_str()), Some("Maça Velha"), "a arma que está na mão");
        assert!(!swap.temporary);
        assert_eq!(engine.trade_query("Weapon 1", Some(maca), &[], padrao).unwrap().slot, "Weapon 1 Swap");
    }

    /// O conjunto de armas que o jogador escolhe na busca: o motor o abre como o botão da aba Items, busca na mão dele e, no
    /// pedido seguinte sem conjunto, volta ao da build.
    #[test]
    fn a_busca_vai_ao_conjunto_de_armas_escolhido() {
        let falso = Falso::novo("escolhido");
        let maca = "Item Class: One Hand Maces\nRarity: Rare\nMaça Teste\nWooden Club\n--------\n+10 to maximum Life\n";
        let mut engine = Engine::open(&falso.programa()).unwrap();
        engine.load_build(&falso.build(BUILD)).unwrap();
        let aberto = |engine: &Engine| engine.lua.load("return build.itemsTab.activeItemSet.useSecondWeaponSet").eval::<bool>().unwrap();
        let slot = |engine: &mut Engine| {
            engine.trade_query("Weapon 1", Some(maca), &[], WeightOptions::default()).unwrap().slot
        };
        assert_eq!(slot(&mut engine), "Weapon 1");
        engine.ensure_weapon_set(Some(2)).unwrap();
        assert!(aberto(&engine), "o segundo aberto, só na memória");
        assert_eq!(slot(&mut engine), "Weapon 1 Swap");
        engine.ensure_weapon_set(Some(1)).unwrap();
        assert_eq!(slot(&mut engine), "Weapon 1");
        engine.ensure_weapon_set(Some(2)).unwrap();
        engine.ensure_weapon_set(None).unwrap();
        assert!(!aberto(&engine), "sem conjunto no pedido, volta o da build");
        assert_eq!(engine.ensure_weapon_set(Some(4)).unwrap_err().code, Code::InvalidInput);

        // A 0.25.0 guarda o número, e não a marca do segundo.
        engine.lua.load("build.itemsTab.activeItemSet.weaponSet = 1").exec().unwrap();
        engine.ensure_weapon_set(Some(2)).unwrap();
        assert_eq!(engine.lua.load("return build.itemsTab.activeItemSet.weaponSet").eval::<u32>().unwrap(), 2);
        assert_eq!(slot(&mut engine), "Weapon 1 Swap");
        // Trocar a habilidade principal volta ao conjunto da build; o pedido abre o dele de novo.
        engine.ensure_main(Some(1)).unwrap();
        assert_eq!(engine.weapon_set, None);

        // A habilidade principal só usa o primeiro: o segundo não serve, e a build fica como estava.
        engine.lua.load("build.calcsTab.mainEnv = { weaponSet = 1 }").exec().unwrap();
        assert_eq!(engine.ensure_weapon_set(Some(2)).unwrap_err().code, Code::WeaponSetUnused);
        assert_eq!(engine.lua.load("return build.itemsTab.activeItemSet.weaponSet").eval::<u32>().unwrap(), 1);
        assert_eq!(slot(&mut engine), "Weapon 1");
        engine.load_build(&falso.build(BUILD)).unwrap();
        assert_eq!(engine.weapon_set, None, "a build carregada de novo não lembra do conjunto");
    }

    /// Da 0.24.0 em diante, o PoB2 calcula com o conjunto de armas da habilidade principal (`mainEnv.weaponSet`), que
    /// pode não ser o mostrado na aba Items: a comparação usa as mãos dele, como o tooltip do PoB2, e a busca também.
    #[test]
    fn o_conjunto_de_armas_e_o_da_habilidade_principal() {
        let falso = Falso::novo("conjunto");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        engine.load_build(&falso.build(BUILD)).unwrap();
        // Como na aba Items do PoB2: só a mão do conjunto mostrado aparece.
        engine
            .lua
            .load("local s, set = build.itemsTab.slots, build.itemsTab.activeItemSet
                s['Weapon 1'].shown = function() return not set.useSecondWeaponSet end
                s['Weapon 1 Swap'].shown = function() return set.useSecondWeaponSet end")
            .exec()
            .unwrap();
        let maca = "Item Class: One Hand Maces\nRarity: Rare\nMaça Teste\nWooden Club\n--------\n+10 to maximum Life\n";
        let maos = |engine: &mut Engine| engine.evaluate(maca).unwrap().slots.into_iter().map(|s| s.slot).collect::<Vec<_>>();
        assert_eq!(maos(&mut engine), vec!["Weapon 1"], "sem o conjunto das contas (a 0.23.1), o mostrado");
        engine.lua.load("build.calcsTab.mainEnv = { weaponSet = 2 }").exec().unwrap();
        assert_eq!(maos(&mut engine), vec!["Weapon 1 Swap"], "a habilidade principal no segundo conjunto, mesmo escondido");
        let pesos = engine.trade_query("Weapon 1", Some(maca), &[], WeightOptions::default()).unwrap();
        assert_eq!(pesos.slot, "Weapon 1 Swap", "a busca vai à mesma mão");

        // O terceiro conjunto de armas, da 0.25.0 do PoB2: a mão dele é a `Weapon 1 Set 3`.
        engine
            .lua
            .load("local s = build.itemsTab.slots
                s['Weapon 1 Set 3'] = setmetatable({ slotName = 'Weapon 1 Set 3', selItemId = 0, weaponSet = 3, shown = function() return false end }, getmetatable(s['Weapon 1']))
                build.calcsTab.mainEnv = { weaponSet = 3 }")
            .exec()
            .unwrap();
        assert_eq!(maos(&mut engine), vec!["Weapon 1 Set 3"], "a habilidade principal no terceiro conjunto");
        let pesos = engine.trade_query("Weapon 1", Some(maca), &[], WeightOptions::default()).unwrap();
        assert_eq!(pesos.slot, "Weapon 1 Set 3", "a busca vai à mesma mão");
        // Sem o conjunto das contas, vale o número que a 0.25.0 guarda no conjunto de itens.
        engine.lua.load("build.calcsTab.mainEnv = nil; build.itemsTab.activeItemSet.weaponSet = 3").exec().unwrap();
        assert_eq!(maos(&mut engine), vec!["Weapon 1 Set 3"]);
    }

    /// Até a 0.23.1, o `new` do PoB2 chamava o construtor com os argumentos (`new("Item", raw)`) e o gerador de busca
    /// entregava o JSON pronto. O falso imita isso com o `manifest.xml` da 0.23.1: a comparação e a busca dão o mesmo.
    #[test]
    fn com_o_jeito_da_0_23_1_da_o_mesmo() {
        let falso = Falso::novo("antigo");
        fs::write(falso.programa().join("manifest.xml"), "<PoBVersion><Version number=\"0.23.1\"/></PoBVersion>").unwrap();
        let mut engine = Engine::open(&falso.programa()).unwrap();
        assert_eq!(engine.status().version.as_deref(), Some("0.23.1"));
        assert!(engine.lua.globals().get::<bool>("ANTIGO").unwrap(), "o falso no jeito da 0.23.1");
        engine.load_build(&falso.build(BUILD)).unwrap();
        let elmo = engine.evaluate(ELMO).unwrap();
        assert_eq!(elmo.delta(&elmo.slots[0], "Life", false), Some(70.0));
        let pesos = engine.trade_query("Helmet", Some(ELMO), &[], WeightOptions::default()).unwrap();
        assert!(pesos.temporary);
        assert_eq!(pesos.min_weight, 90.0);
        assert_eq!(pesos.mods.first().map(|m| (m.id.as_str(), m.gain)), Some(("explicit.stat_3299347043", 30.0)));
        let query = pesos.query.as_ref().expect("o JSON que o PoB2 montou");
        assert_eq!(query.pointer("/query/filters/type_filters/filters/category/option").unwrap(), "armour.helmet");
        assert_eq!(query.pointer("/query/stats/0/filters/0/id").unwrap(), "explicit.stat_3299347043");
    }

    #[test]
    fn o_item_copiado_fica_no_slot_so_durante_a_busca() {
        let falso = Falso::novo("busca-item");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        let build = falso.build(BUILD);
        engine.load_build(&build).unwrap();
        let padrao = WeightOptions::default();

        let pesos = engine.trade_query("Helmet", Some(&ELMO.replace('\n', "\r\n")), &[], padrao).unwrap();
        assert!(pesos.temporary);
        assert_eq!(pesos.item.as_ref().map(|i| i.name.as_str()), Some("Teste Elmo"));
        assert_eq!(pesos.min_weight, 90.0, "o ganho do item copiado (+120), não o do equipado (+50)");
        assert_eq!(global_i64(&engine, "RECALCULOS"), 2, "com o item no slot e depois sem ele");
        assert_eq!(avisos_e_itens(&engine), (0, 1, Some(1)), "o item saiu e o slot voltou ao de antes");
        let lista: Table = engine.lua.globals().get::<Table>("build").unwrap().get::<Table>("itemsTab").unwrap().get("itemOrderList").unwrap();
        assert_eq!(lista.sequence_values::<i64>().map(Result::unwrap).collect::<Vec<_>>(), vec![1]);
        let comparacao = engine.evaluate(ELMO).unwrap();
        assert_eq!(comparacao.slots[0].replacing.as_deref(), Some("Elmo Velho"), "a comparação vê a build de antes");

        let anel = "Item Class: Rings\nRarity: Magic\nAnel Teste\nGold Ring\n--------\n+30 to maximum Life\n";
        assert_eq!(engine.trade_query("Helmet", Some(anel), &[], padrao).unwrap_err().code, Code::BaselineInvalid);
        assert_eq!(engine.trade_query("Helmet", Some("qualquer coisa"), &[], padrao).unwrap_err().code, Code::ItemParseFailed);
        assert_eq!(engine.trade_query("Weapon 1", None, &[], padrao).unwrap_err().code, Code::SlotEmpty);
        assert_eq!(engine.trade_query("Bolso", None, &[], padrao).unwrap_err().code, Code::SlotInvalid);
        assert_eq!(engine.trade_query("  ", None, &[], padrao).unwrap_err().code, Code::InvalidInput);
        assert_eq!(engine.trade_query(&"x".repeat(65), None, &[], padrao).unwrap_err().code, Code::InvalidInput);
        let enorme = "x".repeat(MAX_ITEM_BYTES + 1);
        assert_eq!(engine.trade_query("Helmet", Some(&enorme), &[], padrao).unwrap_err().code, Code::InvalidInput);
        assert!(engine.trade_query("Helmet", Some("  "), &[], padrao).is_ok_and(|p| !p.temporary), "texto vazio é sem item");
        assert_eq!(avisos_e_itens(&engine), (0, 1, Some(1)), "nenhum erro mexeu na build");
        assert_eq!(global_i64(&engine, "RECALCULOS"), 2, "os erros de antes da conta não recalculam");

        // A conta quebra no meio com o item no slot: tudo volta, o aviso fecha e a build é esquecida, por garantia.
        let quebrado = "Item Class: Helmets\nRarity: Rare\nERRO NA BUSCA\nKnight Armet\n";
        let erro = engine.trade_query("Helmet", Some(quebrado), &[], padrao).unwrap_err();
        assert_eq!(erro.code, Code::CalcFailed);
        assert!(erro.message.contains("busca quebrada"), "{erro}");
        assert_eq!(avisos_e_itens(&engine), (0, 1, Some(1)));
        assert_eq!(engine.status().build, None);
        assert_eq!(engine.trade_query("Helmet", None, &[], padrao).unwrap_err().code, Code::NoBuildLoaded);
        assert!(engine.ensure_build(&build).unwrap().is_some(), "volta do disco");
        assert!(engine.trade_query("Helmet", None, &[], padrao).is_ok());
    }

    #[test]
    fn coleta_o_lixo_so_quando_o_lua_cresceu() {
        let falso = Falso::novo("coleta");
        let mut engine = Engine::open(&falso.programa()).unwrap();
        engine.load_build(&falso.build(BUILD)).unwrap();
        engine.evaluate(ELMO).unwrap();
        assert!(!engine.tidy(), "o PoB2 de mentira é pequeno: subir, carregar e comparar não chegam ao limite");
        // Uns 30 MB de lixo: textos numa tabela que some quando o trecho acaba.
        engine.lua.load("local t = {} for i = 1, 200000 do t[i] = string.rep('x', 100) .. i end").exec().unwrap();
        let antes = engine.lua.used_memory();
        assert!(engine.tidy(), "com o Lua {} MB maior, coleta", (antes - engine.collected) >> 20);
        assert!(engine.lua.used_memory() + GC_GROWTH < antes, "o lixo saiu");
        assert!(!engine.tidy());
        assert!(engine.evaluate(ELMO).is_ok(), "a build continua carregada depois da coleta");
    }

    #[test]
    fn sem_a_lista_do_site_o_pob2_nao_baixa_nada() {
        let falso = Falso::novo("busca-sem-lista");
        fs::remove_file(falso.programa().join("Data/QueryMods.lua")).unwrap();
        let mut engine = Engine::open(&falso.programa()).unwrap();
        engine.load_build(&falso.build(BUILD)).unwrap();
        let antes = engine.denied();
        let erro = engine.trade_query("Helmet", None, &[], WeightOptions::default()).unwrap_err();
        assert_eq!(erro.code, Code::QueryModsMissing, "{erro}");
        assert_eq!(engine.denied(), antes, "arquivo que não existe não é recusa da cerca");
        assert_eq!(global_i64(&engine, "GERADORES"), 0, "o gerador nem nasce");
    }

    /// Com o PoB2 desta máquina: `GDE_POB_DIR=<pasta da Launch.lua> GDE_POB_BUILD=<build.xml> cargo test -p gde-pob
    /// busca_de_verdade -- --ignored --nocapture`. Os pesos de um capacete e de um anel (com o tempo de cada um), um
    /// capacete do site convertido pelo `gde-core` entrando no slot só durante a busca, e a build igual depois.
    #[test]
    #[ignore = "precisa do PoB2 instalado (GDE_POB_DIR) e de uma build salva nele (GDE_POB_BUILD)"]
    fn com_o_pob2_de_verdade_busca_de_verdade() {
        use std::time::Instant;

        let programa = std::env::var_os("GDE_POB_DIR").expect("GDE_POB_DIR");
        let build = PathBuf::from(std::env::var_os("GDE_POB_BUILD").expect("GDE_POB_BUILD"));
        let inicio = Instant::now();
        let mut engine = Engine::open(Path::new(&programa)).unwrap();
        let antes = engine.load_build(&build).unwrap();
        println!("subir + carregar: {:.2} s · {} {} {}", inicio.elapsed().as_secs_f64(), antes.class, antes.ascendancy, antes.level);

        let mostrar = |pesos: &TradeWeights, tempo: f64| {
            println!(
                "\n== {} ({} / {}) · item: {:?} · temporário: {} · {:.2} s · {} modificadores · peso mínimo {:.2}",
                pesos.slot,
                pesos.category,
                pesos.pob_category,
                pesos.item.as_ref().map(|i| i.name.as_str()),
                pesos.temporary,
                tempo,
                pesos.mods.len(),
                pesos.min_weight
            );
            for m in pesos.mods.iter().take(12) {
                println!("  {:<34} peso {:>9.4}  ganho {:>9.2}  {}", m.id, m.weight, m.gain, m.text);
            }
            let filtros = pesos.query.as_ref().and_then(|q| q.pointer("/query/stats/0/filters")).and_then(|f| f.as_array()).map(Vec::len);
            let minimo = pesos.query.as_ref().and_then(|q| q.pointer("/query/stats/0/value/min")).cloned();
            println!("  JSON do PoB2: {:?} filtros no grupo de pesos, mínimo {:?}", filtros, minimo);
        };
        for slot in ["Helmet", "Ring 1", "Weapon 1", "Weapon 2"] {
            let inicio = Instant::now();
            let pesos = match engine.trade_query(slot, None, &[], WeightOptions::default()) {
                // A mão sem arma na build (a segunda, com uma arma de duas mãos) não tem busca.
                Err(falha) if falha.code == Code::SlotEmpty && slot.starts_with("Weapon") => {
                    println!("\n== {slot}: mão vazia na build");
                    continue;
                }
                resultado => resultado.unwrap(),
            };
            mostrar(&pesos, inicio.elapsed().as_secs_f64());
            assert!(!pesos.mods.is_empty(), "{slot}: nenhum modificador com ganho");
            assert!(pesos.query.is_some(), "{slot}: o PoB2 não montou o JSON");
        }

        // Um capacete como o site manda, convertido pelo gde-core, no lugar do equipado só durante a busca.
        let anuncio = serde_json::json!({
            "id": "x",
            "listing": { "price": { "type": "~price", "amount": 1, "currency": "divine" }, "account": { "name": "A#1" } },
            "item": {
                "name": "Doom Visage", "typeLine": "Visored Helm", "baseType": "Visored Helm", "rarity": "Rare", "ilvl": 82,
                "properties": [{ "name": "[Quality]", "values": [["+20%", 1]], "displayMode": 0 }],
                "requirements": [{ "name": "[Level]", "values": [["65", 0]], "displayMode": 0 }],
                "explicitMods": ["+87 to maximum [Life]", "+38% to [Resistances|Fire Resistance]", "+29% to [Resistances|Cold Resistance]"]
            }
        });
        let texto = gde_core::pob::trade::listing_from_fetch(&anuncio, Some("armour.helmet")).unwrap().item_text;
        let comparacao = engine.evaluate(&texto).unwrap();
        assert_eq!((comparacao.item.base.as_str(), comparacao.item.rarity.as_str()), ("Visored Helm", "RARE"), "o PoB2 leu o texto");
        println!("\ncapacete do site no PoB2: {:?}, slots {:?}", comparacao.item, comparacao.slots.iter().map(|s| &s.slot).collect::<Vec<_>>());
        let inicio = Instant::now();
        let pesos = engine.trade_query("Helmet", Some(&texto), &[], WeightOptions::default()).unwrap();
        mostrar(&pesos, inicio.elapsed().as_secs_f64());
        assert!(pesos.temporary);
        let depois = engine.summary().unwrap();
        for stat in ["Life", "EnergyShield", "TotalEHP", "FireResist", "ColdResist"] {
            assert_eq!(depois.player(stat), antes.player(stat), "{stat}: a build mudou depois da busca");
        }
        assert_eq!(depois.dps(), antes.dps(), "o DPS mudou depois da busca");
        println!("\ncerca recusou {} aberturas", engine.denied());
    }
}
