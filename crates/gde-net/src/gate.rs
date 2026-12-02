//! Os limites de uma família de pedidos (busca, anúncios, câmbio) — porte do `RateGate` de `trade.cjs`.
//!
//! Como no RateLimiter do Exiled Exchange 2 (MIT), **cada regra tem a própria lista de pedidos**: com uma lista só,
//! os pedidos que o servidor conta numa janela longa (6 h) pareciam pedidos "de agora" nas janelas curtas e
//! bloqueavam por minutos.
//!
//! Sem relógio próprio: toda função recebe o instante (`now`, em ms). Quem guarda o relógio é o cliente, e os
//! testes andam com ele à mão.

/// Uma regra: no máximo `max` pedidos em `period` segundos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub max: u32,
    pub period: u64,
    /// Quando cada pedido contado saiu (ms), em ordem.
    hits: Vec<u64>,
}

impl Rule {
    pub const fn new(max: u32, period: u64) -> Self {
        Self { max, period, hits: Vec::new() }
    }

    /// Quantos pedidos a regra está contando.
    pub fn count(&self) -> usize {
        self.hits.len()
    }

    fn window_ms(&self) -> u64 {
        self.period.saturating_mul(1000)
    }

    /// Esquece os pedidos que já saíram da janela.
    fn prune(&mut self, now: u64) {
        let window = self.window_ms();
        self.hits.retain(|&at| now.saturating_sub(at) < window);
    }
}

/// Os limites de uma família.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateGate {
    rules: Vec<Rule>,
    /// Bloqueado pelo servidor até este instante (ms): `restricted` do estado ou um 429.
    blocked_until: u64,
}

impl RateGate {
    /// Começa com os limites conhecidos; o servidor corrige a cada resposta ([`RateGate::sync`]).
    pub fn new(rules: &[(u32, u64)]) -> Self {
        Self { rules: rules.iter().map(|&(max, period)| Rule::new(max, period)).collect(), blocked_until: 0 }
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    pub const fn blocked_until(&self) -> u64 {
        self.blocked_until
    }

    /// Quantos ms faltam para poder mandar mais um pedido.
    pub fn wait_ms(&mut self, now: u64) -> u64 {
        let mut wait = self.blocked_until.saturating_sub(now);
        for rule in &mut self.rules {
            rule.prune(now);
            let max = rule.max as usize;
            if max > 0 && rule.hits.len() >= max {
                let oldest = rule.hits[rule.hits.len() - max];
                wait = wait.max((oldest + rule.window_ms()).saturating_sub(now));
            }
        }
        wait
    }

    /// Conta um pedido que sai em `at` (o instante de agora, ou o fim da espera curta que o cliente vai fazer).
    pub fn record(&mut self, at: u64) {
        for rule in &mut self.rules {
            let place = rule.hits.partition_point(|&hit| hit <= at);
            rule.hits.insert(place, at);
        }
    }

    /// Um 429: ninguém pede nada até `now + seconds`.
    pub fn block(&mut self, now: u64, seconds: u64) {
        self.blocked_until = now.saturating_add(seconds.saturating_mul(1000));
    }

    /// Ajusta limites e contagem ao que o servidor informou. `header` devolve o cabeçalho pelo nome em minúsculas.
    ///
    /// Exemplo: `x-rate-limit-rules: Ip`, `x-rate-limit-ip: 5:10:60,15:60:300` e
    /// `x-rate-limit-ip-state: 1:10:0,1:60:0`. Cada regra ganha **1 s de folga** na janela, pela diferença de relógio
    /// entre nós e o servidor; o servidor conta também os pedidos de outros programas na mesma rede, então a contagem
    /// sobe até a dele, regra por regra; e um `restricted` maior que zero bloqueia por aquele tanto de segundos.
    pub fn sync<'h>(&mut self, header: impl Fn(&str) -> Option<&'h str>, now: u64) {
        let names: Vec<String> = header("x-rate-limit-rules")
            .unwrap_or_default()
            .split(',')
            .map(|name| name.trim().to_ascii_lowercase())
            .filter(|name| !name.is_empty())
            .collect();
        if names.is_empty() {
            return;
        }
        let mut old = std::mem::take(&mut self.rules);
        let mut next: Vec<Rule> = Vec::new();
        for name in names {
            let limits = header(&format!("x-rate-limit-{name}")).unwrap_or_default();
            let states = header(&format!("x-rate-limit-{name}-state")).unwrap_or_default();
            let states: Vec<&str> = states.split(',').collect();
            for (index, part) in limits.split(',').enumerate() {
                let mut numbers = part.split(':').map(|n| n.trim().parse::<u64>().unwrap_or(0));
                let (max, period) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
                if max == 0 || period == 0 {
                    continue;
                }
                let max = u32::try_from(max).unwrap_or(u32::MAX);
                let period = period + 1;
                // A regra que já existia (mesmo limite) guarda os pedidos que contamos; uma nova começa vazia.
                let mut rule = match old.iter().position(|r| r.max == max && r.period == period) {
                    Some(at) => old.swap_remove(at),
                    None => match next.iter().position(|r| r.max == max && r.period == period) {
                        // A mesma regra citada duas vezes (por dois nomes) conta uma vez só.
                        Some(_) => continue,
                        None => Rule::new(max, period),
                    },
                };
                rule.prune(now);
                let mut state = states.get(index).copied().unwrap_or_default().split(':');
                let hits = state.next().and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0);
                let restricted = state.nth(1).and_then(|n| n.trim().parse::<u64>().ok()).unwrap_or(0);
                if rule.hits.len() < hits {
                    let missing = hits - rule.hits.len();
                    for _ in 0..missing {
                        rule.hits.push(now);
                    }
                    rule.hits.sort_unstable();
                }
                if restricted > 0 {
                    self.blocked_until = self.blocked_until.max(now.saturating_add(restricted.saturating_mul(1000)));
                }
                next.push(rule);
            }
        }
        // Cabeçalho sem nenhuma regra legível: ficam as que já estavam.
        self.rules = if next.is_empty() { old } else { next };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const T0: u64 = 1_764_547_200_000;

    fn headers(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn sync(gate: &mut RateGate, pairs: &[(&str, &str)], now: u64) {
        let map = headers(pairs);
        gate.sync(|name| map.get(name).map(String::as_str), now);
    }

    #[test]
    fn sem_pedidos_nao_espera() {
        let mut gate = RateGate::new(&[(5, 10), (15, 60)]);
        assert_eq!(gate.wait_ms(T0), 0);
    }

    #[test]
    fn a_regra_curta_cheia_espera_o_pedido_mais_antigo_sair() {
        let mut gate = RateGate::new(&[(3, 10)]);
        for k in 0..3 {
            gate.record(T0 + k * 1000);
        }
        // O mais antigo (T0) sai da janela em T0 + 10 s.
        assert_eq!(gate.wait_ms(T0 + 2500), 7500);
        assert_eq!(gate.wait_ms(T0 + 10_000), 0, "o mais antigo saiu: abre uma vaga");
    }

    #[test]
    fn cada_regra_tem_a_propria_lista() {
        // A longa (6 h) está cheia de pedidos antigos, mas a curta não: quem manda é a longa, só ela.
        let mut gate = RateGate::new(&[(5, 10), (3, 21_600)]);
        gate.record(T0);
        gate.record(T0 + 60_000);
        gate.record(T0 + 120_000);
        let now = T0 + 3_600_000;
        let wait = gate.wait_ms(now);
        assert_eq!(wait, T0 + 21_600_000 - now, "espera o primeiro da janela de 6 h");
        assert_eq!(gate.rules()[0].count(), 0, "na janela de 10 s não sobrou nenhum");
        assert_eq!(gate.rules()[1].count(), 3);
    }

    #[test]
    fn o_servidor_corrige_os_limites_com_folga_de_um_segundo() {
        let mut gate = RateGate::new(&[(5, 10), (15, 60)]);
        sync(
            &mut gate,
            &[
                ("x-rate-limit-rules", "Ip"),
                ("x-rate-limit-ip", "8:10:60,15:60:300,60:300:1800"),
                ("x-rate-limit-ip-state", "1:10:0,1:60:0,1:300:0"),
            ],
            T0,
        );
        let rules: Vec<(u32, u64, usize)> = gate.rules().iter().map(|r| (r.max, r.period, r.count())).collect();
        assert_eq!(rules, vec![(8, 11, 1), (15, 61, 1), (60, 301, 1)]);
    }

    #[test]
    fn a_contagem_sobe_ate_a_do_servidor_regra_por_regra() {
        let mut gate = RateGate::new(&[]);
        let pairs = [
            ("x-rate-limit-rules", "Ip"),
            ("x-rate-limit-ip", "5:10:60,15:60:300"),
            ("x-rate-limit-ip-state", "2:10:0,9:60:0"),
        ];
        sync(&mut gate, &pairs, T0);
        gate.record(T0 + 100);
        // Nossa regra curta tem 3 (2 do servidor + o nosso). O servidor diz 3 e 10: a curta fica, a longa sobe.
        let pairs2 = [
            ("x-rate-limit-rules", "Ip"),
            ("x-rate-limit-ip", "5:10:60,15:60:300"),
            ("x-rate-limit-ip-state", "3:10:0,10:60:0"),
        ];
        sync(&mut gate, &pairs2, T0 + 200);
        let counts: Vec<usize> = gate.rules().iter().map(Rule::count).collect();
        assert_eq!(counts, vec![3, 10]);
    }

    #[test]
    fn restricted_bloqueia_pelo_tempo_dito() {
        let mut gate = RateGate::new(&[(5, 10)]);
        sync(
            &mut gate,
            &[
                ("x-rate-limit-rules", "Account,Ip"),
                ("x-rate-limit-account", "3:5:60"),
                ("x-rate-limit-account-state", "4:5:60"),
                ("x-rate-limit-ip", "5:10:60"),
                ("x-rate-limit-ip-state", "1:10:0"),
            ],
            T0,
        );
        assert_eq!(gate.blocked_until(), T0 + 60_000);
        assert_eq!(gate.wait_ms(T0 + 1000), 59_000);
        assert_eq!(gate.rules().len(), 2, "as regras dos dois nomes valem juntas");
    }

    #[test]
    fn cabecalho_ausente_ou_ilegivel_nao_apaga_as_regras() {
        let mut gate = RateGate::new(&[(5, 10)]);
        gate.record(T0);
        sync(&mut gate, &[], T0);
        assert_eq!(gate.rules().len(), 1);
        sync(&mut gate, &[("x-rate-limit-rules", "Ip"), ("x-rate-limit-ip", "abc,0:10:0")], T0);
        assert_eq!(gate.rules().len(), 1);
        assert_eq!(gate.rules()[0].count(), 1, "a contagem ficou");
    }

    #[test]
    fn a_regra_que_ja_existia_guarda_os_pedidos() {
        let mut gate = RateGate::new(&[]);
        let pairs = [
            ("x-rate-limit-rules", "Ip"),
            ("x-rate-limit-ip", "5:10:60"),
            ("x-rate-limit-ip-state", "0:10:0"),
        ];
        sync(&mut gate, &pairs, T0);
        gate.record(T0);
        gate.record(T0 + 10);
        sync(&mut gate, &pairs, T0 + 20);
        assert_eq!(gate.rules()[0].count(), 2, "mesma regra: os pedidos contados seguem lá");
    }

    #[test]
    fn um_429_bloqueia_e_depois_libera() {
        let mut gate = RateGate::new(&[(5, 10)]);
        gate.block(T0, 12);
        assert_eq!(gate.wait_ms(T0), 12_000);
        assert_eq!(gate.wait_ms(T0 + 12_000), 0);
    }

    #[test]
    fn o_pedido_reservado_no_futuro_fica_em_ordem() {
        let mut gate = RateGate::new(&[(2, 10)]);
        gate.record(T0 + 1000);
        gate.record(T0);
        // O mais antigo é T0: com 2 de 2, espera até T0 + 10 s.
        assert_eq!(gate.wait_ms(T0 + 1500), 8500);
    }
}
