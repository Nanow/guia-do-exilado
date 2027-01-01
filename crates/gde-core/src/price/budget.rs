//! O limite de complexidade do site de trade para a busca sem login.
//!
//! O site dá uma nota a cada busca e recusa a que passa do teto, com a frase "Query is too complex. Please reduce the
//! amount of filters used. Logging in will increase this limit.". O app busca sem login (sem cookie, sem conta), então
//! o teto que vale é o de visitante.
//!
//! A resposta de toda busca aceita traz a nota (`complexity`), e foi por ela que a conta saiu (medido em 31/12/2026,
//! com cerca de 50 buscas na liga corrente):
//!
//! - 20 de base;
//! - 5 pelo nome e 5 pela base (`query.name`, `query.type`);
//! - cada bloco de `query.filters` com algum filtro: 5, mais 5 por filtro. A moeda do preço sozinha
//!   (`trade_filters.price` sem mínimo nem máximo) não custa;
//! - cada grupo de `query.stats`, mesmo vazio: 5 no "e" e no "não", 10 no de contagem, mais 5 por filtro;
//! - o tipo de anúncio (`status`) e a ordem não custam, e o filtro só com mínimo custa o mesmo que o com mínimo e máximo.
//!
//! Nota 100 passa; 105 é recusada. Os grupos de peso não foram medidos: contam como o de contagem.
//!
//! Com a conta, o app faz a busca caber antes de mandar ([`PricePlan::fit`]) e avisa quando o jogador marca mais do
//! que cabe ([`PricePlan::excess`]), em vez de receber a recusa do site.

use std::cmp::Reverse;

use serde_json::Value;

use super::{
    affix_count, build_search_query, Corrupted, Listing, ModGroup, NumFilter, PriceMode, PricePlan, StatFilter,
    StatKind, PSEUDO_PREFIXES, PSEUDO_SUFFIXES,
};

/// O teto da nota para a busca sem login.
pub const CEILING: u32 = 100;
/// O que toda busca custa, antes de qualquer filtro.
const BASE: u32 = 20;
/// O que custa um filtro, um bloco de filtros ou um grupo "e".
pub(super) const STEP: u32 = 5;

/// A nota que o site dá ao corpo de uma busca (`POST /api/trade2/search`).
pub fn score(body: &Value) -> u32 {
    let query = &body["query"];
    let mut nota = BASE;
    for campo in ["name", "type"] {
        if query.get(campo).is_some_and(|valor| !valor.is_null()) {
            nota += STEP;
        }
    }
    if let Some(blocos) = query["filters"].as_object() {
        for (nome, bloco) in blocos {
            let Some(filtros) = bloco["filters"].as_object().filter(|filtros| !filtros.is_empty()) else {
                continue;
            };
            let pagos = filtros.iter().filter(|(chave, valor)| !free(nome, chave, valor)).count();
            nota += STEP + STEP * pagos as u32;
        }
    }
    if let Some(grupos) = query["stats"].as_array() {
        for grupo in grupos {
            let simples = matches!(grupo["type"].as_str(), None | Some("and" | "not"));
            let filtros = grupo["filters"].as_array().map_or(0, Vec::len);
            nota += if simples { STEP } else { 2 * STEP } + STEP * filtros as u32;
        }
    }
    nota
}

/// A moeda do preço sozinha não custa: o bloco dela custa 5 com ela dentro, e 10 com o "anunciado".
fn free(bloco: &str, chave: &str, valor: &Value) -> bool {
    bloco == "trade_filters" && chave == "price" && valor.get("min").is_none() && valor.get("max").is_none()
}

/// Quantos filtros o corpo tem a mais do que cabe (0 = a busca passa).
pub fn excess(body: &Value) -> usize {
    score(body).saturating_sub(CEILING).div_ceil(STEP) as usize
}

/// O site recusou a busca por ser complexa demais? A mensagem é dele, em inglês.
pub fn refused(message: &str) -> bool {
    let message = message.to_lowercase();
    ["complex", "too many", "exceeds"].iter().any(|word| message.contains(word))
}

/// Um filtro que o [`PricePlan::fit`] pode desligar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// A quantidade de prefixos ou de sufixos.
    Count(ModGroup),
    Mirrored,
    Sanctified,
    /// Uma linha da lista, pela posição.
    Stat(usize),
}

/// A vez de um filtro na ordem do [`PricePlan::fit`]: o peso, depois o pior tier, depois a linha mais de baixo. O
/// menor sai primeiro.
type Turn = (u8, Reverse<u32>, Reverse<usize>);

impl PricePlan {
    /// Quantos filtros a busca de agora tem a mais do que o site aceita sem login (0 = cabe). Fora da busca de itens
    /// (câmbio, classe que o site não tem), sempre 0.
    pub fn excess(&self, listing: Listing) -> usize {
        if self.mode != PriceMode::Search {
            return 0;
        }
        excess(&build_search_query(self, listing, None))
    }

    /// Desliga filtros até a busca caber no teto do site, do que menos muda o resultado para o que mais muda, e
    /// devolve quantos desligou. O "agrupar por vendedor" não entra na conta: quem o tira, sem aviso, é o próprio
    /// [`build_search_query`].
    ///
    /// A ordem:
    ///
    /// 1. a quantidade de prefixos (ou de sufixos) que os modificadores marcados já garantem: com os 3 prefixos do raro
    ///    exigidos um a um, "3 prefixos" não tira anúncio nenhum;
    /// 2. "Espelhado: Não" e depois "Santificado: Não": são raros no site;
    /// 3. as linhas que já entram em outro filtro: a escondida (somada num pseudo-mod), a do aprimoramento (a runa se
    ///    troca) e a do dano ou da defesa do próprio item quando o dano por segundo ou a defesa estão marcados;
    /// 4. a quantidade de prefixos e de sufixos que sobrou;
    /// 5. as outras linhas: a habilidade concedida, os implícitos e os modificadores, do pior tier para o melhor;
    /// 6. por último, os encantamentos, as propriedades e os pseudo-mods.
    pub fn fit(&mut self, listing: Listing) -> usize {
        let mut desligados = 0;
        while self.excess(listing) > 0 {
            let Some(corte) = self.next_cut() else { break };
            self.cut(corte);
            desligados += 1;
        }
        desligados
    }

    fn cut(&mut self, corte: Cut) {
        match corte {
            Cut::Count(lado) => self.count_mut(lado).enabled = false,
            Cut::Mirrored => self.filters.no_mirrored = false,
            Cut::Sanctified => self.filters.no_sanctified = false,
            Cut::Stat(posicao) => self.stats[posicao].enabled = false,
        }
    }

    /// O próximo filtro a sair: o de menor peso entre os que estão no corpo da busca.
    fn next_cut(&self) -> Option<Cut> {
        let f = &self.filters;
        let mut cortes: Vec<(Turn, Cut)> = Vec::new();
        let fixo = |peso: u8| (peso, Reverse(0), Reverse(0));
        for lado in [ModGroup::Prefix, ModGroup::Suffix] {
            if self.count_sent(lado) {
                cortes.push((fixo(if self.count_implied(lado) { 0 } else { 5 }), Cut::Count(lado)));
            }
        }
        if f.no_mirrored {
            cortes.push((fixo(1), Cut::Mirrored));
        }
        if f.no_sanctified && f.corrupted != Corrupted::Yes {
            cortes.push((fixo(2), Cut::Sanctified));
        }
        for (posicao, stat) in self.stats.iter().enumerate() {
            let vai = stat.enabled && (stat.kind == StatKind::Stat || stat.prop_key.is_some());
            if vai {
                let peso = (self.weight(stat), Reverse(stat.tier.unwrap_or(0)), Reverse(posicao));
                cortes.push((peso, Cut::Stat(posicao)));
            }
        }
        cortes.into_iter().min_by_key(|(peso, _)| *peso).map(|(_, corte)| corte)
    }

    /// O peso de uma linha na ordem do [`Self::fit`]: a de menor peso sai primeiro.
    fn weight(&self, stat: &StatFilter) -> u8 {
        if stat.kind != StatKind::Stat || stat.tag == "pseudo" {
            return 9;
        }
        if stat.hidden || stat.group == ModGroup::Augment || stat.tag == "rune" {
            return 3;
        }
        if self.covered(stat) {
            return 4;
        }
        match stat.group {
            ModGroup::Skill => 6,
            ModGroup::Implicit => 7,
            ModGroup::Enchant => 9,
            _ => 8,
        }
    }

    /// A linha já está dentro de uma propriedade marcada: o dano da própria arma no dano por segundo, a defesa da
    /// própria armadura na defesa. Só as armas têm o dano por segundo, e só as armaduras, a defesa.
    fn covered(&self, stat: &StatFilter) -> bool {
        let marcada = |chave: &str| {
            self.stats
                .iter()
                .any(|outro| outro.enabled && outro.kind == StatKind::Prop && outro.prop_key.as_deref() == Some(chave))
        };
        match stat.key.as_str() {
            "adds # to # physical damage" | "#% increased physical damage" => marcada("pdps"),
            "adds # to # fire damage" | "adds # to # cold damage" | "adds # to # lightning damage" => marcada("edps"),
            "# to armour" | "#% increased armour" => marcada("ar"),
            "# to evasion rating" | "#% increased evasion rating" => marcada("ev"),
            "# to maximum energy shield" | "#% increased energy shield" => marcada("es"),
            "#% increased armour and evasion" => marcada("ar") && marcada("ev"),
            "#% increased armour and energy shield" => marcada("ar") && marcada("es"),
            "#% increased evasion and energy shield" => marcada("ev") && marcada("es"),
            _ => false,
        }
    }

    /// O filtro de quantidade de um lado, quantos o item tem desse lado e o id do pseudo-mod no site.
    fn count_of(&self, lado: ModGroup) -> (NumFilter, usize, &'static str) {
        match lado {
            ModGroup::Prefix => (self.filters.prefixes, self.affixes.prefixes, PSEUDO_PREFIXES),
            _ => (self.filters.suffixes, self.affixes.suffixes, PSEUDO_SUFFIXES),
        }
    }

    fn count_mut(&mut self, lado: ModGroup) -> &mut NumFilter {
        match lado {
            ModGroup::Prefix => &mut self.filters.prefixes,
            _ => &mut self.filters.suffixes,
        }
    }

    /// A quantidade desse lado vai no corpo da busca.
    fn count_sent(&self, lado: ModGroup) -> bool {
        let (filtro, _, id) = self.count_of(lado);
        affix_count(id, &filtro).is_some()
    }

    /// Os modificadores marcados já garantem a quantidade pedida: o lado está cheio (3 no raro, 1 no mágico), todo
    /// modificador dele tem uma linha marcada e o filtro pede esse mesmo número. O anúncio que tem os três não pode
    /// ter um quarto.
    fn count_implied(&self, lado: ModGroup) -> bool {
        let (filtro, tem, _) = self.count_of(lado);
        if tem == 0 || tem != self.affixes.max {
            return false;
        }
        let pedido = tem as f64;
        if filtro.min.is_some_and(|min| min > pedido) || filtro.max.is_some_and(|max| max < pedido) {
            return false;
        }
        let mut marcados: Vec<usize> = self
            .stats
            .iter()
            .filter(|stat| stat.enabled && stat.kind == StatKind::Stat && stat.group == lado)
            .filter_map(|stat| stat.source)
            .collect();
        marcados.sort_unstable();
        marcados.dedup();
        marcados.len() >= tem
    }
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    /// As buscas mandadas ao site em 31/12/2026, com a nota que ele devolveu em cada uma.
    #[test]
    fn a_conta_bate_com_as_notas_que_o_site_devolveu() {
        let categoria = json!({ "type_filters": { "filters": { "category": { "option": "weapon.spear" } } } });
        let corpo = |stats: Value, filters: Value| json!({ "query": { "status": { "option": "securable" }, "stats": stats, "filters": filters }, "sort": { "price": "asc" } });
        let com = |extra: Value| {
            let mut filtros = categoria.clone();
            for (chave, valor) in extra.as_object().cloned().unwrap_or_default() {
                filtros[chave] = valor;
            }
            filtros
        };
        let vazio = json!([{ "type": "and", "filters": [] }]);
        let um = |id: &str| json!({ "id": id, "value": { "min": 37 }, "disabled": false });

        // A categoria e o grupo "e" vazio.
        assert_eq!(score(&corpo(vazio.clone(), categoria.clone())), 35);
        // Sem grupo nenhum.
        assert_eq!(score(&corpo(json!([]), categoria.clone())), 30);
        // Um modificador, só com mínimo e com mínimo e máximo.
        assert_eq!(score(&corpo(json!([{ "type": "and", "filters": [um("explicit.stat_1")] }]), categoria.clone())), 40);
        let faixa = json!({ "id": "explicit.stat_1", "value": { "min": 37, "max": 46 }, "disabled": false });
        assert_eq!(score(&corpo(json!([{ "type": "and", "filters": [faixa] }]), categoria.clone())), 40);
        // O grupo "não" com um filtro.
        let nao = json!([{ "type": "and", "filters": [] }, { "type": "not", "filters": [um("pseudo.x")] }]);
        assert_eq!(score(&corpo(nao, categoria.clone())), 45);
        // O grupo de contagem com um e com dois filtros.
        let conta = |filtros: Value| json!([{ "type": "and", "filters": [] }, { "type": "count", "value": { "min": 1 }, "filters": filtros }]);
        assert_eq!(score(&corpo(conta(json!([um("explicit.a")])), categoria.clone())), 50);
        assert_eq!(score(&corpo(conta(json!([um("explicit.a"), um("explicit.b")])), categoria.clone())), 55);
        // Raridade, nível do item e qualidade no bloco do tipo.
        let tipo = json!({ "type_filters": { "filters": {
            "category": { "option": "weapon.spear" }, "rarity": { "option": "nonunique" }, "ilvl": { "min": 80 }, "quality": { "min": 1 },
        } } });
        assert_eq!(score(&corpo(vazio.clone(), tipo)), 50);
        // Um bloco a mais com um filtro: corrompido, dano por segundo.
        assert_eq!(score(&corpo(vazio.clone(), com(json!({ "misc_filters": { "filters": { "corrupted": { "option": "false" } } } })))), 45);
        assert_eq!(score(&corpo(vazio.clone(), com(json!({ "equipment_filters": { "filters": { "edps": { "min": 128 } } } })))), 45);
        // Nível exigido e soquetes, cada um no bloco dele.
        let dois = com(json!({
            "req_filters": { "filters": { "lvl": { "max": 75 } } },
            "equipment_filters": { "filters": { "rune_sockets": { "min": 1 } } },
        }));
        assert_eq!(score(&corpo(vazio.clone(), dois)), 55);
        // A moeda do preço sozinha não custa; o "anunciado" custa.
        assert_eq!(score(&corpo(vazio.clone(), com(json!({ "trade_filters": { "filters": { "price": { "option": "exalted" } } } })))), 40);
        assert_eq!(score(&corpo(vazio.clone(), com(json!({ "trade_filters": { "filters": { "indexed": { "option": "1week" } } } })))), 45);
        let tudo = com(json!({
            "req_filters": { "filters": { "lvl": { "max": 75 } } },
            "equipment_filters": { "filters": { "rune_sockets": { "min": 1 } } },
            "trade_filters": { "filters": { "price": { "option": "exalted" }, "indexed": { "option": "1week" }, "collapse": { "option": "true" } } },
        }));
        assert_eq!(score(&corpo(vazio.clone(), tudo)), 70);
        // Pela base, sem bloco nenhum.
        let base = json!({ "query": { "type": "Guardian Spear", "status": { "option": "securable" }, "stats": vazio, "filters": {} } });
        assert_eq!(score(&base), 30);
        // O único: nome, base e raridade.
        let unico = json!({ "query": {
            "name": "Adonia's Ego", "type": "Siphoning Wand", "status": { "option": "securable" },
            "stats": [{ "type": "and", "filters": [] }],
            "filters": { "type_filters": { "filters": { "rarity": { "option": "unique" } } } },
        } });
        assert_eq!(score(&unico), 45);
        // O waystone: o tier e três propriedades no bloco do mapa, e o "agrupar por vendedor".
        let waystone = json!({
            "type_filters": { "filters": { "category": { "option": "map.waystone" } } },
            "map_filters": { "filters": {
                "map_tier": { "min": 15, "max": 15 }, "map_iir": { "min": 36 }, "map_rare_monsters": { "min": 92 }, "map_bonus": { "min": 108 },
            } },
            "trade_filters": { "filters": { "collapse": { "option": "true" } } },
        });
        assert_eq!(score(&corpo(vazio.clone(), waystone)), 70);
        // A gema: a base, a qualidade, o nível da gema e o corrompido.
        let gema = json!({ "query": {
            "type": "Herald of Ice", "status": { "option": "securable" }, "stats": vazio,
            "filters": {
                "type_filters": { "filters": { "quality": { "min": 20 } } },
                "misc_filters": { "filters": { "gem_level": { "min": 18 }, "corrupted": { "option": "false" } } },
                "trade_filters": { "filters": { "collapse": { "option": "true" } } },
            },
        } });
        assert_eq!(score(&gema), 65);
        // A lança do relato, depois do ajuste: 7 modificadores, a categoria, os dois danos por segundo e dois "Não".
        let mods: Vec<Value> = (0..7).map(|i| um(&format!("explicit.stat_{i}"))).collect();
        let lanca = com(json!({
            "misc_filters": { "filters": { "corrupted": { "option": "false" }, "sanctified": { "option": "false" } } },
            "equipment_filters": { "filters": { "edps": { "min": 128 }, "pdps": { "min": 89 } } },
        }));
        assert_eq!(score(&corpo(json!([{ "type": "and", "filters": mods }]), lanca)), 100);
    }

    /// Uma linha marcada de um modificador do item.
    fn linha(grupo: ModGroup, source: usize, tier: Option<u32>, key: &str) -> StatFilter {
        StatFilter {
            key: key.into(),
            kind: StatKind::Stat,
            group: grupo,
            source: Some(source),
            trade_id: format!("explicit.{source}"),
            tag: if grupo == ModGroup::Implicit { "implicit" } else { "explicit" }.into(),
            tier,
            value: Some(10.0),
            min: Some(9.0),
            enabled: true,
            ..StatFilter::default()
        }
    }

    /// Uma arma rara cheia, com tudo marcado: o dano por segundo, um pseudo-mod, o aprimoramento, a habilidade, o
    /// implícito, 3 prefixos e 3 sufixos.
    fn arma() -> PricePlan {
        let exato = NumFilter { enabled: true, min: Some(3.0), max: Some(3.0) };
        let propriedade = |chave: &str| StatFilter {
            kind: StatKind::Prop,
            prop_key: Some(chave.into()),
            tag: "property".into(),
            min: Some(100.0),
            enabled: true,
            ..StatFilter::default()
        };
        let mut plano = PricePlan {
            category: Some("weapon.spear".into()),
            affixes: super::super::AffixCount { prefixes: 3, suffixes: 3, max: 3 },
            ..PricePlan::default()
        };
        plano.filters.corrupted = Corrupted::No;
        plano.filters.no_mirrored = true;
        plano.filters.no_sanctified = true;
        plano.filters.prefixes = exato;
        plano.filters.suffixes = exato;
        plano.stats = vec![
            StatFilter { trade_id: "pseudo.life".into(), tag: "pseudo".into(), min: Some(80.0), enabled: true, ..StatFilter::default() },
            propriedade("edps"),
            propriedade("pdps"),
            StatFilter { tag: "rune".into(), ..linha(ModGroup::Augment, 0, None, "# to strength") },
            linha(ModGroup::Implicit, 1, None, "#% increased attack speed"),
            StatFilter { tag: "skill".into(), ..linha(ModGroup::Skill, 2, None, "grants skill: level # spear throw") },
            linha(ModGroup::Prefix, 3, Some(2), "adds # to # fire damage"),
            linha(ModGroup::Prefix, 4, Some(1), "#% increased elemental damage with attacks"),
            linha(ModGroup::Prefix, 5, Some(8), "adds # to # physical damage"),
            linha(ModGroup::Suffix, 6, Some(3), "#% increased critical hit chance"),
            linha(ModGroup::Suffix, 7, Some(5), "# to dexterity"),
            linha(ModGroup::Suffix, 8, Some(1), "causes #% increased stun buildup"),
        ];
        plano
    }

    /// A ordem inteira do que sai, do que menos muda o resultado para o que mais muda.
    #[test]
    fn o_que_menos_muda_a_busca_sai_primeiro() {
        let mut plano = arma();
        let mut ordem = Vec::new();
        while let Some(corte) = plano.next_cut() {
            plano.cut(corte);
            ordem.push(corte);
        }
        assert_eq!(
            ordem,
            [
                // Os 3 de cada lado estão exigidos um a um: a quantidade não tira anúncio nenhum.
                Cut::Count(ModGroup::Prefix),
                Cut::Count(ModGroup::Suffix),
                Cut::Mirrored,
                Cut::Sanctified,
                // O aprimoramento.
                Cut::Stat(3),
                // O dano da própria arma, que já está no dano por segundo: o físico (tier 8) antes do de fogo (tier 2).
                Cut::Stat(8),
                Cut::Stat(6),
                // A habilidade concedida e o implícito.
                Cut::Stat(5),
                Cut::Stat(4),
                // Os modificadores, do pior tier para o melhor; no empate, o de baixo primeiro.
                Cut::Stat(10),
                Cut::Stat(9),
                Cut::Stat(11),
                Cut::Stat(7),
                // As propriedades e o pseudo-mod por último.
                Cut::Stat(2),
                Cut::Stat(1),
                Cut::Stat(0),
            ]
        );
        assert!(plano.next_cut().is_none());
    }

    /// Com um lado incompleto, ou com um modificador dele desmarcado, a quantidade diz algo que as linhas não dizem
    /// (o lugar livre para o craft): ela só sai depois das linhas que já estão em outro filtro.
    #[test]
    fn a_quantidade_que_diz_algo_fica_mais() {
        // Um prefixo desmarcado: "3 prefixos" deixa de estar garantido.
        let mut plano = arma();
        plano.stats[7].enabled = false;
        assert!(!plano.count_implied(ModGroup::Prefix) && plano.count_implied(ModGroup::Suffix));
        let mut ordem = Vec::new();
        for _ in 0..6 {
            let corte = plano.next_cut().expect("ainda há o que tirar");
            plano.cut(corte);
            ordem.push(corte);
        }
        let esperado =
            [Cut::Count(ModGroup::Suffix), Cut::Mirrored, Cut::Sanctified, Cut::Stat(3), Cut::Stat(8), Cut::Stat(6)];
        assert_eq!(ordem, esperado);
        assert_eq!(plano.next_cut(), Some(Cut::Count(ModGroup::Prefix)));

        // Dois sufixos num raro: o lado não está cheio.
        let mut plano = arma();
        plano.affixes.suffixes = 2;
        plano.filters.suffixes = NumFilter { enabled: true, min: Some(2.0), max: Some(2.0) };
        assert!(!plano.count_implied(ModGroup::Suffix));
        // O filtro que pede outro número também não: "no máximo 2" com 3 exigidos não acharia nada, e é do jogador.
        let mut plano = arma();
        plano.filters.prefixes.max = Some(2.0);
        assert!(!plano.count_implied(ModGroup::Prefix));
        // Desligada, a quantidade não está no corpo: não há o que tirar.
        let mut plano = arma();
        plano.filters.prefixes.enabled = false;
        assert!(!plano.count_sent(ModGroup::Prefix));
    }

    /// O `fit` só tira o que precisa, e não mexe em quem já cabe.
    #[test]
    fn a_busca_que_cabe_fica_como_esta() {
        let listing = Listing::Securable;
        let mut plano = arma();
        // 20 + categoria 10 + corrompido, espelhado e santificado 20 + dano por segundo 15 + 12 linhas no grupo "e" 65.
        assert_eq!(score(&build_search_query(&plano, listing, None)), 130);
        assert_eq!(plano.excess(listing), 6);
        assert_eq!(plano.fit(listing), 6);
        assert_eq!(plano.excess(listing), 0);
        assert_eq!(plano.stats.iter().filter(|stat| !stat.enabled).count(), 2, "o aprimoramento e o dano físico");
        let antes = plano.clone();
        assert_eq!(plano.fit(listing), 0);
        assert_eq!(plano, antes);

        // Com folga, o "agrupar por vendedor" vai junto; sem folga, é o primeiro a sair, antes de qualquer filtro.
        let mut pequeno = arma();
        for stat in pequeno.stats.iter_mut().skip(3) {
            stat.enabled = false;
        }
        let corpo = build_search_query(&pequeno, listing, None);
        assert_eq!(corpo["query"]["filters"]["trade_filters"]["filters"]["collapse"]["option"], "true");
        assert_eq!(score(&corpo), 95);
        pequeno.stats[3].enabled = true;
        pequeno.stats[4].enabled = true;
        let corpo = build_search_query(&pequeno, listing, None);
        assert!(corpo["query"]["filters"].get("trade_filters").is_none(), "{corpo}");
        assert_eq!((score(&corpo), pequeno.excess(listing)), (95, 0));

        // O câmbio e a classe que o site não tem não têm busca para caber.
        let mut cambio = arma();
        cambio.mode = PriceMode::Bulk;
        assert_eq!((cambio.excess(listing), cambio.fit(listing)), (0, 0));
    }

    #[test]
    fn o_que_passa_do_teto_conta_em_filtros() {
        let com = |quantos: usize| {
            let filtros: Vec<Value> = (0..quantos).map(|i| json!({ "id": format!("explicit.s{i}"), "value": {} })).collect();
            json!({ "query": { "stats": [{ "type": "and", "filters": filtros }], "filters": {} } })
        };
        // 20 + 5 do grupo + 5 por filtro: 15 filtros dão 100.
        assert_eq!((score(&com(15)), excess(&com(15))), (100, 0));
        assert_eq!((score(&com(16)), excess(&com(16))), (105, 1));
        assert_eq!(excess(&com(18)), 3);
    }

    #[test]
    fn a_recusa_do_site_e_reconhecida_pela_frase() {
        assert!(refused("Query is too complex. Please reduce the amount of filters used. Logging in will increase this limit."));
        assert!(!refused("Invalid query"));
    }
}
