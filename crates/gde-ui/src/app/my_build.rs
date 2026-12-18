//! Os pedidos da aba "Minha build": importar (da pasta do PoB2, colado, por link de site de código ou do Maxroll),
//! seguir, atualizar, apagar, o nível e o "pular" de cada etapa. A tela só pede; o disco, a rede e a config são daqui.

use gde_core::follow::import::{classify_input, xml_of_text, Input, InputError, PlannerLink};
use gde_core::follow::maxroll::{self, GemNames};
use gde_core::follow::{Source, SourceKind};

use crate::follow_desk::ImportError;
use crate::screens::mine;
use crate::screens::pob::compare::Basis;

use super::*;

/// A mensagem da tela que leva a resposta de volta.
fn to_mine(message: mine::Message) -> Message {
    Message::Mine(message)
}

/// Busca o planner do Maxroll: com o id, direto; de um guia, primeiro a página dele, para achar o planner que ela usa.
/// Dois pedidos no máximo, no clique do jogador (os termos do Maxroll não aceitam coleta automática). O erro é a chave do
/// texto para a faixa da tela.
fn fetch_planner(link: &PlannerLink) -> Result<String, String> {
    let id = match &link.id {
        Some(id) => id.clone(),
        None => {
            let page = gde_net::pob_code::fetch(&link.url).map_err(|_| "follow.err.net".to_owned())?;
            maxroll::planner_id_from_guide(&page).ok_or_else(|| "follow.err.notFound".to_owned())?
        }
    };
    let url = maxroll::planner_url(&id).ok_or_else(|| "follow.err.notFound".to_owned())?;
    gde_net::pob_code::fetch(&url).map_err(|_| "follow.err.net".to_owned())
}

impl App {
    /// A arte do cabeçalho da "Minha build": só a imagem da build seguida (uma das capas da aba Builds), aberta fora da
    /// interface se ainda não estiver. Até 10/12/2026 a aba abria as sete capas para usar uma (+77 MB).
    pub(super) fn my_build_art(&mut self) -> Task<Message> {
        match self.my_build.active(&self.config) {
            Some(build) => {
                let theme = self.drawn_theme();
                self.builds.load_art_for(&build.class_name, &build.ascendancy, theme).map(Message::Builds)
            }
            None => Task::none(),
        }
    }

    /// A aba Minha build abriu: a build seguida ligada a um arquivo do PoB2 é lida de novo se o jogador a salvou depois.
    pub(super) fn my_build_opened(&mut self) {
        let id = self.config.follow.active_id.clone();
        if self.my_build.refresh(&id) {
            self.log.line("minha build: o arquivo do PoB2 mudou, build lida de novo");
            self.sync_overlays();
        }
    }

    /// Segue esta build (vazio: nenhuma). O Alt+B só fica no ar com uma build seguida.
    fn follow_build(&mut self, id: String) {
        if self.config.follow.active_id == id {
            return;
        }
        self.config.follow.active_id = id;
        self.my_build.open = false;
        self.mine.build_changed();
        // Uma build só: a seguida do PoB2 é também a das contas, e a config guarda isso para quando nenhuma for seguida. A
        // do planner não serve para o PoB2: a escolhida para a build de antes sai, e o Comparar pede uma para esta.
        if let Some(build) = self.my_build.active(&self.config) {
            match &build.pob {
                Some(link) => self.config.pob.build_path.clone_from(&link.xml_path),
                None if self.my_build.pob_file(build).is_none() => self.config.pob.build_path.clear(),
                None => {}
            }
        }
        self.sync_basis();
        self.save();
        self.register_hotkeys();
        self.sync_overlays();
    }

    /// As contas do PoB2 são da build seguida, quando ela tem arquivo dele; senão, da que o jogador escolheu para elas.
    pub(super) fn sync_basis(&mut self) {
        let basis = match self.my_build.active(&self.config) {
            None => Basis::Any,
            Some(build) => match self.my_build.pob_file(build) {
                Some(path) => Basis::Own { path, name: build.name.clone() },
                None => Basis::Picked,
            },
        };
        self.pob.set_basis(basis, &self.config);
    }

    /// A build importada entra e passa a ser a seguida.
    fn imported(&mut self, result: Result<String, ImportError>) {
        match result {
            Ok(id) => {
                self.follow_build(id);
                self.mine.done("follow.ok", true);
            }
            Err(err) => {
                self.log.line(&format!("minha build: importação recusada ({err:?})"));
                self.mine.done(err.key(), false);
            }
        }
    }

    fn import_xml(&mut self, xml: &str, source: Source) {
        let result = self.my_build.import(xml, source, None, now_ms() as f64);
        self.imported(result);
    }

    /// Busca o planner do Maxroll fora da thread da interface (`refresh`: é o "Atualizar" da build seguida). Na mesma
    /// thread saem os nomes das gemas, do `Data/Gems.lua` do PoB2 que a aba PoB2 achou: até 10/12/2026 o arquivo era
    /// lido e interpretado na interface quando o planner chegava. Sem PoB2, a tabela vazia: o planner traz só os ids, e o
    /// nome sai do próprio id (`gde_core::follow::maxroll::humanize_game_id`).
    fn ask_planner(&mut self, link: PlannerLink, refresh: bool) -> Task<Message> {
        self.log.line(if refresh { "minha build: buscando de novo a build no Maxroll" } else { "minha build: buscando a build no Maxroll" });
        self.mine.waiting(refresh);
        let url = link.url.clone();
        let program = self.pob.compare.program().map(std::path::Path::to_path_buf);
        crate::net_task::blocking(
            move || -> Result<(String, GemNames), String> {
                let json = fetch_planner(&link)?;
                let names = program
                    .as_deref()
                    .and_then(gde_platform::pob_paths::read_gem_table)
                    .map(|lua| GemNames::from_pob_lua(&lua))
                    .unwrap_or_default();
                Ok((json, names))
            },
            move |result| {
                let result = result.unwrap_or_else(|| Err("follow.err.net".to_owned()));
                to_mine(mine::Message::Planner(url, refresh, result))
            },
        )
    }

    /// O planner chegou: importa (ou atualiza a seguida, guardando o nível e o "pular" de cada etapa).
    fn planner_arrived(&mut self, url: String, refresh: bool, result: Result<(String, GemNames), String>) {
        let (json, names) = match result {
            Ok(arrived) => arrived,
            Err(key) => {
                self.log.line("minha build: o Maxroll não devolveu a build");
                self.mine.done(&key, false);
                return;
            }
        };
        if !refresh {
            let result = self.my_build.import_planner(&json, url, &names, now_ms() as f64);
            self.imported(result);
            return;
        }
        let id = self.config.follow.active_id.clone();
        match self.my_build.refresh_planner(&id, &json, &names) {
            Ok(true) => {
                self.log.line("minha build: build do Maxroll atualizada");
                self.sync_overlays();
                self.mine.done("follow.refresh.ok", true);
            }
            Ok(false) => self.mine.done("follow.refresh.same", true),
            Err(err) => {
                self.log.line(&format!("minha build: atualização recusada ({err:?})"));
                self.mine.done(err.key(), false);
            }
        }
    }

    /// O "Seguir" de uma build do catálogo (aba Builds): vai para a Minha build e importa pelo link, a não ser que ela já
    /// seja a seguida.
    pub(super) fn follow_from_catalog(&mut self, url: String) -> Task<Message> {
        let go = update(self, Message::Go(Tab::MyBuild));
        let already = self.my_build.active(&self.config).is_some_and(|build| build.source.url == url);
        // Um pedido de cada vez: com um a caminho, o clique só leva à aba.
        if already || self.mine.is_busy() {
            return go;
        }
        Task::batch([go, self.mine_action(mine::Action::Import(url))])
    }

    pub(super) fn mine_action(&mut self, action: mine::Action) -> Task<Message> {
        match action {
            mine::Action::None => {}
            mine::Action::Import(text) => match classify_input(&text) {
                Ok(Input::PobXml(xml)) => self.import_xml(&xml, Source { kind: SourceKind::Pob, url: String::new() }),
                Ok(Input::PobCode(code)) => match xml_of_text(&code) {
                    Ok(xml) => self.import_xml(&xml, Source { kind: SourceKind::Paste, url: String::new() }),
                    Err(_) => self.mine.done("follow.err.code", false),
                },
                Ok(Input::Link(link)) => {
                    // Um pedido, no clique, ao site de código (lista fechada de hosts, `gde_net::pob_code`).
                    self.log.line(&format!("minha build: buscando o código em {}", link.host));
                    self.mine.waiting(false);
                    let (kind, url, raw) = (link.kind, link.url, link.raw_url);
                    return crate::net_task::blocking(
                        move || gde_net::pob_code::fetch(&raw),
                        move |result| {
                            let result = result.unwrap_or_else(|| Err(gde_net::NetError::new(gde_net::NetErrorKind::Offline)));
                            to_mine(mine::Message::Fetched(kind, url, result))
                        },
                    );
                }
                Ok(Input::Planner(link)) => return self.ask_planner(link, false),
                Err(InputError::Empty) => {}
                Err(InputError::Unsupported) => self.mine.done("follow.err.unsupported", false),
                Err(InputError::Invalid) => self.mine.done("follow.err.code", false),
            },
            mine::Action::Fetched(kind, url, result) => match result {
                Ok(text) => match xml_of_text(&text) {
                    Ok(xml) => self.import_xml(&xml, Source { kind, url }),
                    Err(_) => self.mine.done("follow.err.code", false),
                },
                Err(err) => {
                    self.log.line(&format!("minha build: o site não devolveu o código ({:?})", err.kind));
                    self.mine.done("follow.err.net", false);
                }
            },
            mine::Action::Planner(url, refresh, result) => self.planner_arrived(url, refresh, result),
            mine::Action::Refresh => {
                let url = self.my_build.active(&self.config).map(|build| build.source.url.clone()).unwrap_or_default();
                match classify_input(&url) {
                    Ok(Input::Planner(link)) => return self.ask_planner(link, true),
                    _ => self.mine.done("follow.refresh.cant", false),
                }
            }
            mine::Action::Paste => return iced::clipboard::read().map(|text| to_mine(mine::Message::Pasted(text))),
            mine::Action::ImportFile(path) => {
                // A que já está guardada volta a ser seguida, com o nível e o "pular" que o jogador pôs nas etapas dela.
                let known = self.my_build.of_file(&path).map(|build| build.id.clone());
                let result = match known {
                    Some(id) => {
                        self.my_build.refresh(&id);
                        Ok(id)
                    }
                    None => self.my_build.import_file(&path, now_ms() as f64),
                };
                self.imported(result);
            }
            mine::Action::Follow(id) => {
                self.follow_build(id);
                self.mine.close_popovers();
                // Parar de seguir, numa das subabas do PoB2, volta ao convite.
                if self.config.follow.active_id.is_empty() && self.tab == Tab::Pob {
                    return update(self, Message::Go(Tab::MyBuild));
                }
            }
            mine::Action::Sub(None) => return update(self, Message::Go(Tab::MyBuild)),
            mine::Action::Sub(Some(sub)) => {
                self.pob.show(sub);
                return update(self, Message::Go(Tab::Pob));
            }
            mine::Action::Upgrade(slot) => {
                self.pob.upgrade_slot(&slot);
                return update(self, Message::Go(Tab::Pob));
            }
            mine::Action::TestHere(slot) => {
                self.pob.test_slot(&slot);
                return update(self, Message::Go(Tab::Pob));
            }
            mine::Action::Remove(id) => {
                self.my_build.remove(&id);
                if self.config.follow.active_id == id {
                    self.follow_build(String::new());
                }
            }
            mine::Action::Level(stage, level) => {
                let id = self.config.follow.active_id.clone();
                if self.my_build.set_level(&id, &stage, level) {
                    self.sync_overlays();
                }
            }
            mine::Action::Skip(stage, skipped) => {
                let id = self.config.follow.active_id.clone();
                if self.my_build.skip(&id, &stage, skipped) {
                    self.sync_overlays();
                }
            }
            // O botão "Mostrar o card": o mesmo caminho do atalho (relê o arquivo do PoB2 ao abrir).
            mine::Action::ShowCard => return self.follow_key(),
            mine::Action::Settings => return self.open_settings(settings::Origin::MyBuild),
            mine::Action::Library => return update(self, Message::Go(Tab::Builds)),
            mine::Action::Open(url) => {
                // Só o link que a própria build guarda, e só https.
                if url.starts_with("https://") && self.my_build.saved.iter().any(|build| build.source.url == url) {
                    self.open_url(&url);
                }
            }
        }
        Task::none()
    }
}
