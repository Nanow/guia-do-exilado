//! Como os atalhos chegam ao Guia nesta máquina, descrito para as telas.
//!
//! As Configurações → Atalhos, a Ajuda e os Ajustes das abas mostram o que o sistema oferece **sem saber qual sistema
//! é**: quais modos existem (e se há escolha), o quadro que acompanha cada um, os avisos de acesso com a correção, e as
//! dicas que só um sistema tem. Quem descreve é o [`crate::os`] — no Linux, `linux::setup`; aqui ficam os tipos e as
//! portas de entrada. Todo texto é chave do dicionário, nos dois idiomas.

use gde_core::config::AppConfig;

use crate::access::Access;
use crate::platform::HotkeyMode;

/// O tom de um quadro: muda o ícone e a cor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Explicação (ícone de informação, cor do tema).
    Info,
    /// O que o modo faz com o teclado do jogador (ícone de escudo, cor do tema).
    Privacy,
    /// Algo impede os atalhos de funcionar (ícone de perigo, cor de aviso).
    Problem,
}

/// Um quadro da tela: título e linhas, como chaves do dicionário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub tone: Tone,
    pub title: &'static str,
    pub lines: Vec<&'static str>,
}

/// O que fica fora dos campos de atalho: ações que só existem como atalho do sistema, e o comando que as cria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    /// O título do grupo e a linha antes do comando (chaves do dicionário).
    pub title: &'static str,
    pub before: &'static str,
    /// O comando, como o jogador o digita. Não é texto de interface: vai igual nos dois idiomas.
    pub command: &'static str,
    /// A linha depois do comando (chave do dicionário).
    pub after: &'static str,
}

/// Um modo de os atalhos chegarem ao Guia, como a tela o apresenta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub mode: HotkeyMode,
    /// O nome na escolha do modo e a explicação embaixo dela (chaves do dicionário).
    pub label: &'static str,
    pub about: &'static str,
    /// As teclas são escolhidas no Guia, e o Guia vê apertar e soltar (o ESC segurado existe). Sem isso, cada ação é um
    /// comando ([`action_command`]) que o jogador liga a uma tecla nos atalhos do próprio sistema.
    pub keys_in_app: bool,
    /// O quadro que acompanha o modo.
    pub notice: Option<Notice>,
    /// A linha da Ajuda que explica o modo (chave do dicionário).
    pub help_note: Option<&'static str>,
    /// O grupo de ações que fica fora dos campos.
    pub extra: Option<Extra>,
}

/// O que as telas mostram sobre os atalhos nesta máquina.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeySetup {
    /// Os modos que o sistema oferece. A tela só mostra a escolha quando há mais de um.
    pub routes: Vec<Route>,
    /// O modo escolhido na config. `None` = este sistema ainda não tem como receber atalho.
    pub chosen: Option<HotkeyMode>,
    /// O quadro de quando não há modo nenhum.
    pub unavailable: Option<Notice>,
    /// A linha do aviso de jogo não encontrado e a do aviso de atalhos na mesma combinação (chaves do dicionário).
    pub nogame_hint: &'static str,
    pub conflict_hint: &'static str,
    /// O (!) do cabeçalho quando há um aviso de acesso ([`access_warnings`]): no Linux, o teclado; no Windows, o jogo
    /// como administrador (chave do dicionário).
    pub access_alert: &'static str,
}

impl HotkeySetup {
    pub fn route(&self, mode: HotkeyMode) -> Option<&Route> {
        self.routes.iter().find(|route| route.mode == mode)
    }

    pub fn chosen_route(&self) -> Option<&Route> {
        self.chosen.and_then(|mode| self.route(mode))
    }

    /// Há escolha a fazer?
    pub fn can_choose(&self) -> bool {
        self.routes.len() > 1
    }

    /// O quadro do topo: o do modo escolhido, ou o de quando não há modo nenhum.
    pub fn notice(&self) -> Option<&Notice> {
        self.chosen_route().and_then(|route| route.notice.as_ref()).or(self.unavailable.as_ref())
    }

    /// No modo escolhido, as teclas são escolhidas no Guia? Sem modo nenhum, a tela mostra as teclas da config.
    pub fn keys_in_app(&self) -> bool {
        self.chosen_route().is_none_or(|route| route.keys_in_app)
    }

    /// Neste modo, o Guia registra as teclas ele mesmo (e uma recusa dele é problema a mostrar)?
    pub fn registers_keys(&self, mode: HotkeyMode) -> bool {
        self.route(mode).is_some_and(|route| route.keys_in_app)
    }

    pub fn help_note(&self) -> Option<&'static str> {
        self.chosen_route().and_then(|route| route.help_note)
    }

    pub fn extra(&self) -> Option<&Extra> {
        self.chosen_route().and_then(|route| route.extra.as_ref())
    }
}

/// O que as telas mostram, com o modo escolhido na config.
pub fn describe(config: &AppConfig) -> HotkeySetup {
    crate::os::setup::describe(config)
}

/// O modo escolhido na config. `None` = este sistema ainda não tem como receber atalho.
pub fn chosen_mode(config: &AppConfig) -> Option<HotkeyMode> {
    crate::os::setup::chosen_mode(config)
}

/// Grava na config o modo que o jogador escolheu.
pub fn store_mode(config: &mut AppConfig, mode: HotkeyMode) {
    crate::os::setup::store_mode(config, mode);
}

/// Os avisos de acesso ao teclado, com o modo que vale (`None` = nenhum no ar) e a resposta do sistema
/// ([`crate::access::probe`]). Vazio = nada a corrigir.
pub fn access_warnings(mode: Option<HotkeyMode>, access: &Access) -> Vec<Notice> {
    crate::os::setup::access_warnings(mode, access)
}

/// O comando que liga uma ação a uma tecla nos atalhos do sistema (a segunda abertura com `--acao`).
pub fn action_command(id: &str) -> String {
    format!("guia-do-exilado --acao {id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::{Dictionary, UiLang};

    /// Toda chave que a descrição desta máquina usa existe nos dois idiomas, em todos os modos e com os avisos.
    #[test]
    fn os_textos_da_descricao_existem_nos_dois_idiomas() {
        let mut config = AppConfig::default();
        let mut chaves: Vec<&str> = Vec::new();
        let setup = describe(&config);
        let mut quadros: Vec<Notice> = setup.unavailable.iter().cloned().collect();
        chaves.extend([setup.nogame_hint, setup.conflict_hint]);
        for route in &setup.routes {
            store_mode(&mut config, route.mode);
            assert_eq!(chosen_mode(&config), Some(route.mode), "o modo gravado volta igual");
            chaves.extend([route.label, route.about]);
            chaves.extend(route.help_note);
            quadros.extend(route.notice.iter().cloned());
            if let Some(extra) = &route.extra {
                chaves.extend([extra.title, extra.before, extra.after]);
            }
            let fechado = crate::access::Access {
                input: crate::access::Door::Denied,
                uinput: crate::access::Door::Missing,
            };
            quadros.extend(access_warnings(Some(route.mode), &fechado));
        }
        for quadro in &quadros {
            chaves.push(quadro.title);
            chaves.extend(&quadro.lines);
        }
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in &chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    #[test]
    fn o_comando_da_acao_e_o_da_segunda_abertura() {
        assert_eq!(action_command("omnikey"), "guia-do-exilado --acao omnikey");
    }

    /// Com tudo aberto, nada a corrigir.
    #[test]
    fn com_o_acesso_aberto_nao_ha_aviso() {
        let aberto = Access { input: crate::access::Door::Open, uinput: crate::access::Door::Open };
        for route in describe(&AppConfig::default()).routes {
            assert!(access_warnings(Some(route.mode), &aberto).is_empty());
        }
        assert!(access_warnings(None, &Access::default()).is_empty());
    }
}
