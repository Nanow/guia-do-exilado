//! Guia da campanha: que passo mostrar, e quando avançar sozinho.
//!
//! Porte de `guide-engine.service.ts`. As regras escritas em
//! `docs/funcionalidades/guide-engine.md` viraram os testes do fim deste arquivo.
//!
//! Nada aqui olha o relógio: o instante entra como parâmetro (`now`, em milissegundos), que é o que
//! deixa "não avançar nos 2 segundos seguintes a um clique" testável sem esperar 2 segundos.

use crate::config;
use crate::data::{FlatStep, GameView, StepTag};
use crate::state::PersistedState;

/// Depois de um clique do jogador, o avanço automático fica quieto por este tempo — senão o log
/// desfaz o que a pessoa acabou de escolher.
const MANUAL_GRACE_MS: i64 = 2_000;
/// Quantos passos à frente o guia procura quando o jogador pulou etapas.
const SYNC_LOOKAHEAD: usize = 8;
/// Janela em que a próxima área ainda é considerada renascimento depois de uma morte.
const RESPAWN_WINDOW_MS: i64 = 5 * 60 * 1000;
/// Último ato do guia. Até a 0.5 eram sete (os interlúdios 1–3 contavam como 5–7); a 1.0 tem os Atos 1 a 6.
const LAST_ACT: u32 = 6;

/// As páginas do guia como estão agora. É só referências; monta-se à vontade.
#[derive(Debug, Clone)]
pub struct Pages<'a> {
    /// Passos que passam pelos filtros das configurações.
    pub visible: Vec<FlatStep<'a>>,
    /// Todos os passos, inclusive os escondidos: é como se acha o lugar de um passo filtrado.
    pub all: Vec<FlatStep<'a>>,
    /// Onde o jogador está. `None` só quando não há passo nenhum.
    pub index: Option<usize>,
}

impl<'a> Pages<'a> {
    /// O passo de agora.
    pub fn current(&self) -> Option<FlatStep<'a>> {
        self.index.and_then(|posicao| self.visible.get(posicao)).copied()
    }

    /// Ato do passo de agora (1 quando não há passo).
    pub fn current_act(&self) -> u32 {
        self.current().map_or(1, |passo| passo.act)
    }

    pub fn has_prev(&self) -> bool {
        self.index.is_some_and(|posicao| posicao > 0)
    }

    pub fn has_next(&self) -> bool {
        self.index
            .is_some_and(|posicao| posicao + 1 < self.visible.len())
    }

    /// Último passo do guia.
    ///
    /// Diferença consciente com o app em Electron: lá, guia vazio também conta como "último" (`-1 === -1`).
    /// Aqui não. O guia entra no binário e o teste `os_dados_embutidos_abrem` garante que ele tem
    /// passos, então a situação não acontece.
    pub fn is_last(&self) -> bool {
        self.index
            .is_some_and(|posicao| posicao + 1 == self.visible.len())
    }

    /// Passos visíveis do ato em que o jogador está.
    pub fn act_steps(&self) -> Vec<FlatStep<'a>> {
        self.steps_of_act(self.current_act())
    }

    /// Passos visíveis de um ato.
    pub fn steps_of_act(&self, act: u32) -> Vec<FlatStep<'a>> {
        self.visible
            .iter()
            .filter(|passo| passo.act == act)
            .copied()
            .collect()
    }

    /// Os atos que o guia cobre, em ordem. Vem de todos os passos, não só dos visíveis.
    pub fn acts(&self) -> Vec<u32> {
        let mut atos: Vec<u32> = self.all.iter().map(|passo| passo.act).collect();
        atos.sort_unstable();
        atos.dedup();
        atos
    }
}

/// O guia: onde o jogador está e o que o log já contou.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuideEngine {
    current_id: Option<String>,
    /// Quando o jogador mexeu à mão pela última vez.
    last_manual: i64,
    /// Deixa voltar para um ato anterior. Vale ao abrir o app e depois de um login.
    allow_backward: bool,
    /// Quando o personagem morreu; `0` quando não há morte pendente.
    respawn_pending: i64,
    /// Última área vista: o jogo regenera a mesma área no respawn e na recarga.
    last_area_id: Option<String>,
}

impl GuideEngine {
    /// Começa do progresso guardado.
    pub fn from_state(state: &PersistedState) -> Self {
        Self {
            current_id: state.guide.step_id.clone(),
            last_manual: 0,
            // Ao abrir o app, o personagem pode estar em qualquer ponto da campanha.
            allow_backward: true,
            respawn_pending: 0,
            last_area_id: None,
        }
    }

    /// Escreve o progresso no estado que vai para o arquivo.
    pub fn write_into(&self, state: &mut PersistedState) {
        state.guide.step_id = self.current_id.clone();
    }

    /// O arquivo mudou por fora (o app em Electron divide o `state.json`): passa a valer o passo que
    /// está lá. Só o passo: o que o log já contou nesta abertura continua valendo.
    pub fn adopt(&mut self, state: &PersistedState) {
        self.current_id = state.guide.step_id.clone();
    }

    /// Id do passo em que o jogador está, como está guardado.
    pub fn current_id(&self) -> Option<&str> {
        self.current_id.as_deref()
    }

    /// As páginas do guia com os filtros das configurações aplicados.
    pub fn pages<'a>(&self, view: GameView<'a>, cfg: &config::Guide) -> Pages<'a> {
        let all = view.all_steps();
        let visible: Vec<FlatStep<'a>> = all
            .iter()
            .filter(|passo| visible_with(passo, cfg))
            .copied()
            .collect();
        let index = self.index_in(&visible, &all);
        Pages {
            visible,
            all,
            index,
        }
    }

    /// Onde o passo guardado cai na lista visível.
    fn index_in(&self, visible: &[FlatStep<'_>], all: &[FlatStep<'_>]) -> Option<usize> {
        if visible.is_empty() {
            return None;
        }
        let Some(id) = &self.current_id else {
            return Some(0);
        };
        if let Some(posicao) = visible.iter().position(|passo| passo.step.id == *id) {
            return Some(posicao);
        }
        // O passo atual foi escondido por um filtro: usa o próximo visível na ordem original.
        // Passo que não existe mais (guia novo) cai no primeiro, como no app em Electron.
        let depois = all
            .iter()
            .position(|passo| passo.step.id == *id)
            .map_or(0, |posicao| posicao + 1);
        for passo in all.iter().skip(depois) {
            if let Some(posicao) = visible
                .iter()
                .position(|visivel| visivel.step.id == passo.step.id)
            {
                return Some(posicao);
            }
        }
        Some(visible.len() - 1)
    }

    /// Vai para o próximo passo. `manual` é o clique do jogador, que segura o avanço automático.
    pub fn next(&mut self, pages: &Pages<'_>, manual: bool, now: i64) -> bool {
        if !pages.has_next() {
            return false;
        }
        let destino = pages.index.unwrap_or(0) + 1;
        self.set_index(pages, destino, manual, now)
    }

    /// Volta um passo. Voltar é sempre coisa de quem está olhando a tela.
    pub fn prev(&mut self, pages: &Pages<'_>, now: i64) -> bool {
        if !pages.has_prev() {
            return false;
        }
        let destino = pages.index.unwrap_or(0) - 1;
        self.set_index(pages, destino, true, now)
    }

    /// Vai para um passo pelo id.
    pub fn go_to(&mut self, pages: &Pages<'_>, id: &str, now: i64) -> bool {
        let Some(posicao) = pages.visible.iter().position(|passo| passo.step.id == id) else {
            return false;
        };
        self.set_index(pages, posicao, true, now)
    }

    /// Vai para o primeiro passo visível de um ato.
    pub fn go_to_act(&mut self, pages: &Pages<'_>, act: u32, now: i64) -> bool {
        let Some(primeiro) = pages.visible.iter().find(|passo| passo.act == act) else {
            return false;
        };
        let id = primeiro.step.id.clone();
        self.go_to(pages, &id, now)
    }

    /// Volta ao começo do guia.
    pub fn reset(&mut self, pages: &Pages<'_>, now: i64) -> bool {
        self.set_index(pages, 0, true, now)
    }

    /// O jogador voltou à seleção de personagem: o próximo passo pode estar em qualquer ato.
    pub fn on_login(&mut self) {
        self.allow_backward = true;
        self.respawn_pending = 0;
        self.last_area_id = None;
    }

    /// O personagem morreu: a próxima área é o renascimento e não conta.
    pub fn on_death(&mut self, now: i64) {
        self.respawn_pending = now;
    }

    fn set_index(&mut self, pages: &Pages<'_>, posicao: usize, manual: bool, now: i64) -> bool {
        let Some(passo) = pages.visible.get(posicao) else {
            return false;
        };
        if manual {
            self.last_manual = now;
        }
        self.current_id = Some(passo.step.id.clone());
        true
    }

    /// O log disse que o personagem entrou numa área. Devolve `true` quando o passo mudou (o
    /// chamador grava o estado).
    ///
    /// `initial` são as áreas recuperadas do histórico do log ao abrir o app: elas acertam o lugar do
    /// jogador, mas não avançam o guia como se ele estivesse jogando agora.
    pub fn on_area(
        &mut self,
        area_id: &str,
        initial: bool,
        view: GameView<'_>,
        cfg: &config::Guide,
        now: i64,
    ) -> bool {
        let area_anterior = self.last_area_id.replace(area_id.to_string());

        // Renascimento depois de morrer: entrar na cidade ou no checkpoint não é chegar ao destino.
        if !initial && self.respawn_pending != 0 && now - self.respawn_pending < RESPAWN_WINDOW_MS {
            self.respawn_pending = 0;
            return false;
        }
        self.respawn_pending = 0;

        let backward = self.allow_backward || initial;
        self.allow_backward = false;

        // Mesma área de novo (respawn no checkpoint, recarga): o jogador não foi a lugar nenhum.
        if !initial && area_anterior.as_deref() == Some(area_id) {
            return false;
        }
        if !cfg.auto_advance {
            return false;
        }
        if !initial && now - self.last_manual < MANUAL_GRACE_MS {
            return false;
        }
        let pages = self.pages(view, cfg);
        let Some(atual) = pages.current() else {
            return false;
        };

        // Chegou no destino do passo: avança um.
        if !initial && atual.step.target.as_deref() == Some(area_id) {
            return self.next(&pages, false, now);
        }

        let ato = view.data.act_of(area_id);

        // Personagem em outro ato (logou num boneco que já está no Ato 3): pula para esse ato. Para
        // trás só ao abrir o app ou depois de um login, para não desfazer progresso quando o jogador
        // volta de waypoint a um ato anterior.
        if let Some(ato) = ato {
            if ato <= LAST_ACT && ato != atual.act && (ato > atual.act || backward) {
                let destino = pages
                    .visible
                    .iter()
                    .position(|passo| passo.act == ato && passo.step.area == area_id)
                    .or_else(|| pages.visible.iter().position(|passo| passo.act == ato));
                return match destino {
                    Some(destino) => self.set_index(&pages, destino, false, now),
                    // Ato sem passo visível: não há para onde ir, e não se procura mais nada.
                    None => false,
                };
            }
        }

        // Outro personagem no mesmo ato: se a área não tem relação com o passo atual, vai ao passo
        // dela.
        if let Some(ato) = ato {
            if ato == atual.act
                && backward
                && !view.data.is_town(area_id)
                && atual.step.area != area_id
                && atual.step.target.as_deref() != Some(area_id)
            {
                if let Some(destino) = pages
                    .visible
                    .iter()
                    .position(|passo| passo.act == ato && passo.step.area == area_id)
                {
                    return self.set_index(&pages, destino, false, now);
                }
            }
        }
        if initial {
            return false;
        }

        // O jogador pulou etapas: procura à frente um passo que acontece nesta área. Cidade e
        // hideout ficam de fora, porque o jogador volta a elas o tempo todo.
        if view.data.is_town(area_id) || atual.step.area == area_id {
            return false;
        }
        let comeco = pages.index.unwrap_or(0) + 1;
        let fim = pages.visible.len().min(comeco + SYNC_LOOKAHEAD);
        for destino in comeco..fim {
            if pages.visible[destino].step.area == area_id {
                return self.set_index(&pages, destino, false, now);
            }
        }
        false
    }
}

/// O passo passa pelos filtros das configurações?
fn visible_with(passo: &FlatStep<'_>, cfg: &config::Guide) -> bool {
    let tags = &passo.step.tags;
    if tags.contains(&StepTag::Optional) && !cfg.show_optionals {
        return false;
    }
    if tags.contains(&StepTag::LeagueStart) && !cfg.league_start {
        return false;
    }
    // Apadrinhado: só faz sentido fora do começo de liga.
    if tags.contains(&StepTag::Twink) && cfg.league_start {
        return false;
    }
    true
}

// ─────────────────────────────── testes ───────────────────────────────
//
// São os cenários escritos em `docs/funcionalidades/guide-engine.md`, um por regra, usando o
// `guide.json` que entra no binário — os mesmos passos que o jogador vê.

#[cfg(test)]
mod testes {
    use super::*;
    use crate::data::{GameData, GameNames, GuideStep, StepKind, UiLang};

    /// Instante qualquer, longe de zero, para as contas de tempo não dependerem do relógio.
    const AGORA: i64 = 1_700_000_000_000;

    struct Cenario {
        dados: GameData,
        cfg: config::Guide,
    }

    impl Cenario {
        fn novo() -> Self {
            Self {
                dados: GameData::load().expect("dados embutidos"),
                cfg: config::Guide::default(),
            }
        }

        fn view(&self) -> GameView<'_> {
            self.dados.view(UiLang::PtBr, GameNames::En)
        }

        fn pages(&self, engine: &GuideEngine) -> Pages<'_> {
            engine.pages(self.view(), &self.cfg)
        }

        /// Id do passo em que o jogador está.
        fn atual(&self, engine: &GuideEngine) -> String {
            self.pages(engine)
                .current()
                .map(|passo| passo.step.id.clone())
                .unwrap_or_default()
        }

        /// Entrou numa área agora, jogando.
        fn entrou(&self, engine: &mut GuideEngine, area: &str, quando: i64) -> bool {
            engine.on_area(area, false, self.view(), &self.cfg, quando)
        }

        /// Área recuperada do histórico do log ao abrir o app.
        fn ao_abrir(&self, engine: &mut GuideEngine, area: &str) -> bool {
            engine.on_area(area, true, self.view(), &self.cfg, AGORA)
        }
    }

    fn engine_no_comeco() -> GuideEngine {
        GuideEngine::from_state(&PersistedState::default())
    }

    #[test]
    fn sem_progresso_comeca_no_primeiro_passo() {
        let cenario = Cenario::novo();
        let engine = engine_no_comeco();
        assert_eq!(cenario.atual(&engine), "a1-01");
        let pages = cenario.pages(&engine);
        assert!(!pages.has_prev());
        assert!(pages.has_next());
        assert!(!pages.is_last());
        assert_eq!(pages.current_act(), 1);
        assert_eq!(pages.acts(), vec![1, 2, 3, 4, 5, 6]);
    }

    // ── Regra 1: avança só ao entrar na área de destino ──

    #[test]
    fn avanca_ao_chegar_no_destino() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // a1-01 acontece em g1_1 e manda para g1_town.
        assert!(cenario.entrou(&mut engine, "g1_town", AGORA));
        assert_eq!(cenario.atual(&engine), "a1-02");
    }

    #[test]
    fn entrar_na_mesma_area_de_novo_nunca_avanca() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        assert!(cenario.entrou(&mut engine, "g1_town", AGORA));
        assert_eq!(cenario.atual(&engine), "a1-02");
        // a1-02 manda para g1_2, mas o jogador recarregou em g1_town: nada muda.
        assert!(!cenario.entrou(&mut engine, "g1_town", AGORA + 10_000));
        assert_eq!(cenario.atual(&engine), "a1-02");
    }

    #[test]
    fn respawn_no_checkpoint_da_propria_area_nao_avanca() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // O passo acontece em g1_1; entrar em g1_1 não é chegar a lugar nenhum.
        assert!(!cenario.entrou(&mut engine, "g1_1", AGORA));
        assert!(!cenario.entrou(&mut engine, "g1_1", AGORA + 1_000));
        assert_eq!(cenario.atual(&engine), "a1-01");
    }

    #[test]
    fn com_avanco_automatico_desligado_nada_anda() {
        let mut cenario = Cenario::novo();
        cenario.cfg.auto_advance = false;
        let mut engine = engine_no_comeco();
        assert!(!cenario.entrou(&mut engine, "g1_town", AGORA));
        assert_eq!(cenario.atual(&engine), "a1-01");
    }

    #[test]
    fn logo_depois_de_um_clique_o_log_nao_desfaz() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // O jogador clicou "próximo" agora: por 2 segundos o log fica quieto.
        let pages = cenario.pages(&engine);
        engine.next(&pages, true, AGORA);
        assert_eq!(cenario.atual(&engine), "a1-02");
        assert!(!cenario.entrou(&mut engine, "g1_2", AGORA + 500));
        assert_eq!(cenario.atual(&engine), "a1-02");
        // Passados os 2 segundos, volta a valer — mas só vindo de outra área: entrar de novo na
        // mesma área nunca avança, e o app em Electron já guardou g1_2 como "última área" na tentativa
        // de cima, antes de olhar a graça.
        assert!(!cenario.entrou(&mut engine, "g1_town", AGORA + 2_500));
        assert!(cenario.entrou(&mut engine, "g1_2", AGORA + 3_000));
        assert_eq!(cenario.atual(&engine), "a1-05");
    }

    // ── Regra 2: morte, renascimento e login ──

    #[test]
    fn depois_da_morte_a_primeira_area_e_o_renascimento() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        engine.on_death(AGORA);
        // g1_town é o destino do passo, mas aqui é só o renascimento.
        assert!(!cenario.entrou(&mut engine, "g1_town", AGORA + 1_000));
        assert_eq!(cenario.atual(&engine), "a1-01");
        // O renascimento foi gasto: voltar ao mapa e chegar à cidade avança normalmente.
        assert!(!cenario.entrou(&mut engine, "g1_1", AGORA + 2_000));
        assert!(cenario.entrou(&mut engine, "g1_town", AGORA + 3_000));
        assert_eq!(cenario.atual(&engine), "a1-02");
    }

    #[test]
    fn morte_velha_nao_segura_mais_o_avanco() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        engine.on_death(AGORA);
        // Cinco minutos depois já não é renascimento: o jogador voltou a jogar.
        assert!(cenario.entrou(&mut engine, "g1_town", AGORA + RESPAWN_WINDOW_MS + 1));
        assert_eq!(cenario.atual(&engine), "a1-02");
    }

    #[test]
    fn o_login_zera_a_morte_pendente() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        engine.on_death(AGORA);
        engine.on_login();
        assert!(cenario.entrou(&mut engine, "g1_town", AGORA + 1_000));
        assert_eq!(cenario.atual(&engine), "a1-02");
    }

    // ── Regra 3: outro personagem, outro ato ──

    #[test]
    fn ao_abrir_o_app_o_guia_vai_para_o_ato_do_personagem() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        assert!(cenario.ao_abrir(&mut engine, "g3_1"));
        assert_eq!(cenario.atual(&engine), "a3-01");
    }

    #[test]
    fn para_a_frente_o_guia_pula_sozinho() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // Gasta a permissão de voltar.
        cenario.entrou(&mut engine, "g1_town", AGORA);
        // Ato 2 é para frente: pula mesmo sem login.
        assert!(cenario.entrou(&mut engine, "g2_1", AGORA + 10_000));
        assert_eq!(cenario.atual(&engine), "a2-01");
    }

    #[test]
    fn voltar_de_ato_so_depois_de_um_login() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // A permissão de voltar nasce ligada (o app acabou de abrir) e se gasta no primeiro evento.
        cenario.entrou(&mut engine, "g1_town", AGORA);
        let pages = cenario.pages(&engine);
        engine.go_to_act(&pages, 3, AGORA);
        assert_eq!(cenario.atual(&engine), "a3-01");

        // Voltar de waypoint ao Ato 1 não desfaz o progresso.
        assert!(!cenario.entrou(&mut engine, "g1_2", AGORA + 10_000));
        assert_eq!(cenario.atual(&engine), "a3-01");

        // Depois de trocar de personagem, sim.
        engine.on_login();
        assert!(cenario.entrou(&mut engine, "g1_2", AGORA + 20_000));
        assert_eq!(cenario.atual(&engine), "a1-05");
    }

    #[test]
    fn outro_personagem_no_mesmo_ato_vai_para_a_area_dele() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        // Jogador no meio do Ato 1, na cidade.
        engine.go_to(&pages, "a1-08", AGORA);
        assert_eq!(cenario.atual(&engine), "a1-08");
        engine.on_login();
        // O personagem novo está em g1_2, bem atrás: o guia acompanha.
        assert!(cenario.entrou(&mut engine, "g1_2", AGORA + 10_000));
        assert_eq!(cenario.atual(&engine), "a1-05");
    }

    #[test]
    fn sincroniza_poucas_etapas_a_frente() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // Gasta a permissão de voltar e deixa o jogador em a1-02.
        cenario.entrou(&mut engine, "g1_town", AGORA);
        assert_eq!(cenario.atual(&engine), "a1-02");
        // g1_5 é a área de a1-07, três passos à frente.
        assert!(cenario.entrou(&mut engine, "g1_5", AGORA + 10_000));
        assert_eq!(cenario.atual(&engine), "a1-07");
    }

    #[test]
    fn longe_demais_nao_sincroniza() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        cenario.entrou(&mut engine, "g1_town", AGORA);
        // g1_8 é a área de a1-15, mais de oito passos à frente: fica onde estava.
        assert!(!cenario.entrou(&mut engine, "g1_8", AGORA + 10_000));
        assert_eq!(cenario.atual(&engine), "a1-02");
    }

    #[test]
    fn cidade_nao_sincroniza() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        cenario.entrou(&mut engine, "g1_town", AGORA);
        cenario.entrou(&mut engine, "g1_2", AGORA + 10_000);
        assert_eq!(cenario.atual(&engine), "a1-05");
        // a1-08 acontece em g1_town, à frente — mas cidade nunca sincroniza.
        assert!(!cenario.entrou(&mut engine, "g1_town", AGORA + 20_000));
        assert_eq!(cenario.atual(&engine), "a1-05");
    }

    #[test]
    fn ao_abrir_o_app_o_guia_vai_para_o_passo_da_area() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        // g1_5 é a área de a1-07, no mesmo ato: abrir o app libera voltar, então o guia acompanha.
        assert!(cenario.ao_abrir(&mut engine, "g1_5"));
        assert_eq!(cenario.atual(&engine), "a1-07");
    }

    /// A diferença entre "abriu o app / trocou de personagem" e "está jogando": com a permissão de
    /// voltar, o guia vai para a **primeira** vez que a área aparece; jogando, procura só para a
    /// frente. `g1_4` aparece duas vezes no Ato 1 (a1-06 e a1-09), então dá para ver as duas.
    #[test]
    fn com_permissao_de_voltar_pega_a_primeira_vez_que_a_area_aparece() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        engine.go_to(&pages, "a1-07", AGORA);

        // Jogando (sem permissão de voltar): acha a próxima vez, a1-09.
        let mut jogando = engine.clone();
        cenario.entrou(&mut jogando, "g1_5", AGORA + 10_000);
        assert!(cenario.entrou(&mut jogando, "g1_4", AGORA + 20_000));
        assert_eq!(cenario.atual(&jogando), "a1-09");

        // Depois de um login: volta para a primeira, a1-06.
        let mut trocou = engine.clone();
        trocou.on_login();
        assert!(cenario.entrou(&mut trocou, "g1_4", AGORA + 20_000));
        assert_eq!(cenario.atual(&trocou), "a1-06");
    }

    // ── navegação à mão e progresso guardado ──

    #[test]
    fn andar_para_tras_e_para_frente() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        assert!(!engine.prev(&pages, AGORA), "no primeiro passo não há para onde voltar");
        assert!(engine.next(&pages, true, AGORA));
        let pages = cenario.pages(&engine);
        assert!(engine.prev(&pages, AGORA));
        assert_eq!(cenario.atual(&engine), "a1-01");
    }

    #[test]
    fn o_ultimo_passo_nao_tem_proximo() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        let ultimo = pages.visible.last().unwrap().step.id.clone();
        engine.go_to(&pages, &ultimo, AGORA);
        let pages = cenario.pages(&engine);
        assert!(pages.is_last());
        assert!(!pages.has_next());
        assert!(!engine.next(&pages, true, AGORA));
    }

    #[test]
    fn ir_para_um_passo_que_nao_existe_nao_faz_nada() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        assert!(!engine.go_to(&pages, "nao-existe", AGORA));
        assert!(!engine.go_to_act(&pages, 99, AGORA));
        assert_eq!(cenario.atual(&engine), "a1-01");
    }

    #[test]
    fn o_progresso_vai_e_volta_do_arquivo() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        engine.go_to(&pages, "a2-02", AGORA);

        let mut estado = PersistedState::default();
        engine.write_into(&mut estado);
        assert_eq!(estado.guide.step_id.as_deref(), Some("a2-02"));

        let voltou = GuideEngine::from_state(&estado);
        assert_eq!(cenario.atual(&voltou), "a2-02");
        assert_eq!(voltou.current_id(), Some("a2-02"));
    }

    #[test]
    fn passo_guardado_que_nao_existe_mais_cai_no_primeiro() {
        let cenario = Cenario::novo();
        let estado = PersistedState {
            guide: crate::state::GuideState {
                step_id: Some("passo-de-um-guia-antigo".into()),
            },
            ..PersistedState::default()
        };
        let engine = GuideEngine::from_state(&estado);
        assert_eq!(cenario.atual(&engine), "a1-01");
    }

    #[test]
    fn o_ato_do_passo_filtra_a_lista_lateral() {
        let cenario = Cenario::novo();
        let mut engine = engine_no_comeco();
        let pages = cenario.pages(&engine);
        engine.go_to_act(&pages, 2, AGORA);
        let pages = cenario.pages(&engine);
        assert_eq!(pages.current_act(), 2);
        assert!(!pages.act_steps().is_empty());
        assert!(pages.act_steps().iter().all(|passo| passo.act == 2));
        assert_eq!(pages.act_steps().len(), pages.steps_of_act(2).len());
    }

    // ── filtros das configurações ──
    //
    // O `guide.json` de hoje não usa marcação nenhuma, então estes testes montam os passos à mão.

    fn passo(id: &str, tags: Vec<StepTag>) -> GuideStep {
        GuideStep {
            id: id.into(),
            area: "g1_1".into(),
            kind: StepKind::Travel,
            title: id.into(),
            tags,
            ..GuideStep::default()
        }
    }

    #[test]
    fn a_marcacao_do_passo_decide_se_ele_aparece() {
        let opcional = passo("x", vec![StepTag::Optional]);
        let comeco_de_liga = passo("y", vec![StepTag::LeagueStart]);
        let apadrinhado = passo("z", vec![StepTag::Twink]);
        fn plano(passo: &GuideStep) -> FlatStep<'_> {
            FlatStep {
                step: passo,
                act: 1,
                draft: false,
            }
        }

        let padrao = config::Guide::default();
        assert!(visible_with(&plano(&opcional), &padrao));
        assert!(visible_with(&plano(&comeco_de_liga), &padrao));
        // No começo de liga, passo de apadrinhado não serve.
        assert!(!visible_with(&plano(&apadrinhado), &padrao));

        let sem_opcionais = config::Guide {
            show_optionals: false,
            ..config::Guide::default()
        };
        assert!(!visible_with(&plano(&opcional), &sem_opcionais));

        let fora_do_comeco = config::Guide {
            league_start: false,
            ..config::Guide::default()
        };
        assert!(!visible_with(&plano(&comeco_de_liga), &fora_do_comeco));
        assert!(visible_with(&plano(&apadrinhado), &fora_do_comeco));
    }

    #[test]
    fn passo_escondido_por_filtro_vai_para_o_proximo_visivel() {
        let passos = [passo("a", vec![]), passo("b", vec![StepTag::Optional]), passo("c", vec![])];
        let plano = |posicao: usize| FlatStep {
            step: &passos[posicao],
            act: 1,
            draft: false,
        };
        let todos = vec![plano(0), plano(1), plano(2)];
        let visiveis = vec![plano(0), plano(2)];

        // O jogador estava no passo "b", que acabou de ser filtrado: cai no "c".
        let engine = GuideEngine {
            current_id: Some("b".into()),
            ..GuideEngine::default()
        };
        assert_eq!(engine.index_in(&visiveis, &todos), Some(1));

        // Sem nenhum passo visível, não há índice.
        assert_eq!(engine.index_in(&[], &todos), None);

        // Passo visível: o índice é o dele mesmo.
        let no_c = GuideEngine {
            current_id: Some("c".into()),
            ..GuideEngine::default()
        };
        assert_eq!(no_c.index_in(&visiveis, &todos), Some(1));
    }

    #[test]
    fn ultimo_passo_filtrado_cai_no_ultimo_visivel() {
        let passos = [passo("a", vec![]), passo("b", vec![StepTag::Optional])];
        let plano = |posicao: usize| FlatStep {
            step: &passos[posicao],
            act: 1,
            draft: false,
        };
        let todos = vec![plano(0), plano(1)];
        let visiveis = vec![plano(0)];
        let engine = GuideEngine {
            current_id: Some("b".into()),
            ..GuideEngine::default()
        };
        assert_eq!(engine.index_in(&visiveis, &todos), Some(0));
    }
}
