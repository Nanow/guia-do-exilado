# Estudo: planejador de Craft (o caminho mais barato até o item)

> **Estado (08/12/2026):** estudo pedido pelo mantenedor, para decidir antes de escrever código. **Nada disto está
> implementado.** As decisões que esperam o mantenedor estão na seção 11. A bancada em que o planejador se apoia:
> [funcionalidades/craft.md](funcionalidades/craft.md). O estudo que deu origem à bancada: [ESTUDO_CRAFT.md](ESTUDO_CRAFT.md)
> (as fases 2 e 3 de lá, "Calculadora" e "Simulador", são o que este estudo detalha de outro jeito). Há um desenho da
> tela num canvas de design de 08/12/2026 (o link fica fora do repositório, como os da aba PoB2).

## 1. O que o jogador quer

O jogador informa a **base**, o **iLvl** e os **modificadores que quer** (prefixos e sufixos, cada um com um tier mínimo).
O app responde **qual a forma mais barata de chegar lá**: que moedas, essências e presságios usar, em que ordem, o que
fazer quando o sorteio der errado e quando vale mais **jogar o item fora e começar com uma base nova**. O custo sai em
Exalted ≈ Divine, com os preços do poe.ninja, como o gasto da bancada.

Também deve responder a partir do **item que já está na bancada**: "continuar daqui custa X em média; começar de novo
custa Y".

No estudo de 30/11/2026, nem o Craft of Exile fazia isso: a Calculadora dele dá a chance de **um** método, e no Simulador
quem monta o fluxograma de passos é o jogador.

## 2. O que já existe e serve

| Peça | Onde | Para o planejador |
| --- | --- | --- |
| As regras de cada material e presságio | `craft::apply` (`crates/gde-core/src/craft.rs`) | Simular uma receita ou uma estratégia milhares de vezes, com as mesmas regras da bancada |
| O que serve e o que não serve | `craft::why_not` | Saber, em cada passo, quais ações são possíveis |
| A pool e os pesos | `craft::eligible_rows`, `pick_weighted` | A chance de cada modificador, com o iLvl, o nível mínimo das Greater e Perfect, o lado e as famílias que o item já tem |
| O "tipo" de modificador | `craft::mod_type` | A unidade do alvo (é o que a estrela da aba Chances marca) |
| O tier de cada linha | `craft::tier_map`, `tier_of` | O tier mínimo de cada alvo |
| A chance exata por uso | `craft_odds::odds_for_targets` | A chance de acertar um alvo com uma moeda que põe um modificador só (Transmutation, Augmentation, Regal, Exalted, Chaos) |
| "Usos em média" | `craft_odds::expected_tries` (1 ÷ chance) | O caso mais simples do planejador: repetir a mesma moeda até acertar |
| Os preços | `craft_prices` (poe.ninja, oito categorias) | O preço em Exalted de cada material e presságio |
| O gerador de números com semente | `craft_bench::Rng` | Simulações que dão sempre o mesmo resultado (para os testes e para a tela não "pular") |
| O histórico de 200 passos | `craft_bench::Bench` | Mostrar na bancada um exemplo de craft seguindo a estratégia |

Falta: o alvo com **tier mínimo** (hoje `odds_for_targets` conta o tipo em qualquer tier), o preço da **base**, e tudo o
que é do planejador em si (seções 4 a 6).

## 3. Por que "a melhor forma" não é uma lista de passos

- **Cada moeda é um sorteio.** A resposta certa é uma **estratégia**: "se saiu isto, faça aquilo; se não saiu, faça
  aquilo outro". Uma lista fixa só serve para o caminho em que tudo dá certo.
- **O que já foi gasto não conta.** A decisão olha só para a frente: daqui em diante, o que custa menos? Se o jogador já
  gastou 50 Exalted num item, isso não entra na conta de continuar ou recomeçar.
- **Recomeçar é uma ação como as outras.** Com base barata, recomeçar pode sair mais barato que consertar; com o item
  quase pronto, consertar quase sempre compensa. A conta acha sozinha o ponto em que vale desistir.

Exemplo, **com números inventados**: a Transmutation custa 1 e tem 10% de chance de dar o alvo; senão o item fica mágico
com um modificador inútil, que o Annulment (preço 2) tira, voltando a normal. O custo a partir da base normal é
c = 1 + 0,9 × (2 + c), então c = 28. Se uma base nova custa 1, recomeçar no lugar do Annulment dá c = 1 + 0,9 × (1 + c),
então c = 19: o planejador troca o Annulment por "base nova".

## 4. Proposta em duas etapas

A Etapa 1 constrói a base que a Etapa 2 também precisa (os alvos, a checagem do impossível, a simulação em massa e a conta
do custo). Se a Etapa 2 nunca for feita, a 1 já é útil sozinha.

### Etapa 1 — Comparador de receitas

**Entrada:**

- o **item colado**, que é sempre o ponto de partida: dele vêm a classe, a base, o iLvl, a raridade e os modificadores que
  ele já tem (seção 5);
- os alvos: cada um é um **tipo** de modificador (`mod_type`) com um **tier mínimo** (T1, T2...; "qualquer" também). O lado
  (prefixo ou sufixo) vem dos dados;
- o preço de uma base nova, para as receitas que recomeçam (seção 5).

No começo, todos os alvos são obrigatórios (E). "N de M" e "NÃO" ficam para depois (seção 9).

**Checagem do impossível**, antes de simular, com o motivo escrito:

- dois alvos da mesma família (um modificador por família);
- mais de 3 alvos do mesmo lado;
- alvo que não sai nesse iLvl, ou cujo tier mínimo pede iLvl maior;
- mais de um alvo que só vem por essência, Alloy ou Perfect Essence (um modificador de criação por item);
- mais de um alvo que só vem por profanação (um profanado por item).

**Catálogo inicial de receitas.** Cada receita é uma estratégia escrita em código, com testes. É um ponto de partida para
o mantenedor ajustar (seção 11):

| Receita | Passos | Quando entra |
| --- | --- | --- |
| Mágico e Regal | Transmutation (normal, Greater ou Perfect) até sair um alvo; Augmentation no outro lado; Regal; Exalted com Sinistral ou Dextral Exaltation no lado que falta; lixo no raro sai com Annulment com o presságio do lado | Sempre que os alvos saem por moeda |
| Essência primeiro | Transmutation; a essência (Lesser, normal ou Greater) que garante um alvo leva o item a raro; depois como acima | Quando uma essência da classe garante um dos alvos |
| Perfect Essence ou Alloy no fim | Item raro com os outros alvos; a Perfect Essence ou o Alloy troca um modificador pelo alvo garantido | Quando o alvo garantido existe para a classe |
| Alchemy e Chaos | Alchemy; Chaos repetido (com Whittling ou Erasure) até os alvos | Quando há poucos alvos e a pool é "limpa" |
| Profanação | Osso do grupo da classe, com presságio de lado e de lorde; revelar (com Abyssal Echoes para rerrolar as opções) | Quando um alvo é exclusivo da profanação |
| Fraturar e rerrolar | Item raro com 4 ou mais modificadores, um deles o alvo difícil: Fracturing (o modificador fraturado é sorteado; só serve quando cai no alvo); depois Chaos ou Annulment sem risco de perder o alvo fraturado | Quando um alvo é caro de acertar e o resto é fácil |
| Homogenising | Exalted com Omen of Homogenising Exaltation quando os alvos que faltam têm etiqueta em comum com o item | Quando os alvos dividem etiquetas |
| Exaltar o que falta | Exalted com Sinistral ou Dextral Exaltation no lado do alvo que falta; o que sai errado sai com Annulment com o presságio do lado | Quando o item colado já é raro, tem parte dos alvos e há lugar para os outros |

**Do item colado.** As receitas partem do item colado. Com uma base branca, todas começam do zero. Com um item mágico ou
raro, entram as que continuam dali (as que mudam a raridade pulam esse passo, como o Chaos com Whittling num raro, sem o
Alchemy), e as outras aparecem como "recomeça": partem de uma base nova, pelo preço digitado. A que não se aplica ao item
(Mágico e Regal num item que já é raro, sem recomeçar) vai para "Fora da conta", com o motivo.

Cada receita testa também a versão Greater e Perfect das moedas: elas custam mais, mas cortam os tiers baixos e podem
sair mais baratas para alvo de tier alto.

**Como cada receita é medida.** Simulação de Monte Carlo com o motor da bancada (`craft::apply`): roda a receita do ponto
de partida até o item pronto, muitas vezes, com o gerador de semente fixa. Para cada receita:

- o **custo médio**, a **mediana** e um "**pior caso razoável**" (o custo que 90% das tentativas não passam);
- quantas **bases** são usadas em média;
- quanto de cada material é gasto, em média;
- os materiais **sem cotação** (o custo fica marcado como incompleto, e não entra na ordem como se fosse grátis).

As receitas aparecem da mais barata para a mais cara. A que não chega ao item (o alvo não está ao alcance dela) some da
lista, com o motivo.

### Etapa 2 — Otimizador (o app acha a estratégia sozinho)

O problema é um **Processo de Decisão de Markov** do tipo **caminho mais curto estocástico**: chegar ao item pronto com o
menor custo médio, quando cada ação tem resultado sorteado.

**A situação do item, simplificada** (o item real tem informação demais para a conta):

- a raridade (normal, mágico, raro);
- cada alvo: ausente, presente com tier bom ou presente com **tier fraco**. O fraco também ocupa a família e impede o
  mesmo tipo de sair de novo, então é pior que lixo;
- quantos modificadores indesejados ("lixo") ocupam cada lado, sem dizer quais;
- se a vaga do modificador de criação (essência, Alloy) está ocupada;
- o profanado: nenhum, por revelar, revelado;
- o que está fraturado (um alvo, um lixo ou nada);
- se o item está corrompido (só sai recomeçando).

Com 6 alvos, o limite de cima fica na casa das centenas de milhares de situações, mas só uma parte pequena é alcançável a
partir da base (**estimativa, não medida**). Por isso a conta parte da situação do item colado (do zero, quando ele é
uma base branca) e gera só as situações alcançáveis.

**As ações:** as moedas (normal, Greater e Perfect), Alchemy, Annulment, Fracturing, as essências e Alloys que garantem um
alvo, os ossos, os presságios que mudam a chance (de lado, Greater, Whittling, Homogenising, de lorde, Light) e **base
nova**. No começo, só as combinações de presságio que fazem sentido para os alvos; o resto entra se o primeiro protótipo
mostrar que cabe.

**As chances de cada ação** saem dos pesos da pool, pelas mesmas regras do `eligible_rows`. Na situação simplificada o
lixo não tem nome, então a pool de cada lado é a da classe menos as famílias dos alvos presentes (o lixo entra pela média).
É uma aproximação, conferida no passo seguinte.

**A conta:** a **equação de Bellman** (custo de uma situação = o menor valor, entre as ações, de preço + soma de cada
resultado × chance × custo da situação em que ele deixa o item), resolvida por **iteração de valor**: começa com um palpite
e repete a equação até os custos pararem de mudar. Se ficar lento, **iteração de política**, **RTDP** ou **LAO\*** são
alternativas conhecidas. Aprendizado por reforço (Q-learning) foi descartado: é exagero e difícil de conferir. Tudo deve
caber em algumas centenas de linhas escritas à mão (estimativa), **sem biblioteca nova**.

**A conferência:** a estratégia achada roda no motor completo (a mesma simulação da Etapa 1), e o custo mostrado é o
**medido**. Se o medido se afastar muito do calculado, a tela avisa. Isso protege contra a aproximação e contra o risco do
otimizador: **ele acha os furos do modelo**. Se uma regra da bancada estiver errada e deixar um caminho barato demais, é
esse caminho que ele recomenda. Por isso a tela mostra, ao lado, o custo da **melhor receita da Etapa 1**.

**Na tela**, a estratégia completa pode ter dezenas de casos. Mostrar o **caminho principal** (o que acontece quando tudo
dá certo) e, para cada passo, "**se der errado**" (a ação mais provável de ser necessária).

## 5. Recomeçar com base nova

- É a ação "base nova", com o preço da base, disponível em toda situação. O item corrompido, ou com lixo fraturado, só tem
  essa saída, e o otimizador trata isso sem regra especial.
- **O preço da base:** o poe.ninja não cota bases, então o jogador **digita** o preço (base comum que cai no chão pode
  ser 0). Buscar no site de trade fica de fora: seria uma consulta nova, e o planejador não faz nenhuma (seção 6).
- **O ponto de partida é sempre o item colado** (pedido do mantenedor, 08/12/2026; não há escolha "Começar de"). Uma
  base branca começa do zero. Um item mágico ou raro já começado entra na situação em que está, e o planejador compara
  "continuar" com "recomeçar" numa base nova, pelo preço digitado; o que já foi gasto nele não entra na conta. O leitor
  do texto copiado já existe (`parse_item`, em `crates/gde-core/src/item.rs`): dá a classe, a raridade, a base, o iLvl,
  os soquetes, os modificadores e se o item está corrompido; com Ctrl+Alt+C, o texto traz também os tiers.
- **Item que não serve:** o corrompido só recomeça (as receitas partem de uma base nova da mesma base e iLvl); o único não
  se crafta; texto que não é item, ou classe sem dados de craft (Claws, por exemplo), não troca o item de antes. Nos três
  casos, o motivo aparece no painel do item. Antes do primeiro item colado, a subaba mostra só como copiar o item.

## 6. Custo e preços

- A unidade é a da bancada: tudo somado em **Exalted** e mostrado como "X Exalted ≈ Y Divine" (os nomes do jogo, no idioma
  do jogo). O poe.ninja dá o preço em Divine e quantos Exalted vale um Divine; o app converte. Mostrar também em Chaos é só
  mais uma conversão (decisão na seção 11).
- Os presságios entram no custo, como no gasto da bancada (cada moeda gasta só os presságios dela).
- Material sem cotação (em 02/12/2026, por exemplo, o Greater Orb of Transmutation): a receita fica marcada, e o jogador
  pode digitar o preço que falta. Sem isso, o otimizador trataria o material como grátis e o recomendaria.
- **Nenhuma consulta nova** (decisão do mantenedor, 08/12/2026). O planejador usa só as cotações que a bancada já tem
  na memória (`CraftPrices`) e nunca pede nada ao poe.ninja, nem a outro site. Toda conta nova (trocar um alvo, o preço
  da base, colar outro item) é feita com os mesmos preços, sem rede.
- **Como os preços chegam** (no código desde 08/12/2026, a pedido do mantenedor): a bancada pede as oito categorias na
  primeira abertura da aba Craft (`craft_prices` em `crates/gde-ui/src/app.rs`) e **renova a cada 30 min**, ao abrir a
  aba ou, com ela aberta e a janela à vista, sozinha; escondido na bandeja, não pede. As velhas valem até as novas
  chegarem. Cada categoria fica 30 min no cache em memória do `gde-net` (`ninja:<liga>:<categoria>`), dividido com a
  checagem de preço, a aba Economia e a busca de upgrade: o que outra tela pediu nesse tempo não sai de novo para a rede.
  Detalhes: [funcionalidades/craft.md](funcionalidades/craft.md), "Gasto e cotações". Antes, a bancada ficava com as
  cotações da primeira abertura até o app fechar.
- O planejador pega a cotação que a bancada tiver na hora da conta. A tela deve dizer de quando ela é (com a aba
  esquecida aberta, ou sem rede, ela pode ser mais velha que 30 min).
- Sem cotação nenhuma (sem rede), o planejador ainda calcula, com tudo marcado "sem cotação"; ele não pede de novo por
  conta própria.

## 7. Desempenho (medido em 08/12/2026)

Medido neste Windows 11, em compilação release, com um teste temporário (apagado depois), nas classes Bows, Rings,
Body_Armours_str e Wands, iLvl 82:

| Operação | Tempo por chamada |
| --- | --- |
| `craft::apply` de Transmutation e de Annulment | 2,3 a 2,6 µs |
| `craft::apply` de Chaos num raro de 4 modificadores | 8,1 a 8,5 µs |
| `craft_odds::odds_for_targets` do Exalted num raro | 67 a 86 µs |

O que isso quer dizer:

- Uma simulação "de tentativa em tentativa" faz de 100 mil a 400 mil moedas por segundo. Uma receita com alvo raro pode
  precisar de centenas ou milhares de moedas **por craft**. Dez receitas × 2.000 crafts × 500 moedas = 10 milhões de
  moedas, de 25 s a mais de 1 min: **lento demais** para a tela, se for feito do jeito ingênuo.
- **Saídas:** (1) nas fases de "repetir até acertar", sortear direto **quantas tentativas** foram, pela distribuição
  geométrica (a mesma conta do "usos em média"), em vez de simular cada uma; (2) parar a simulação quando o erro do custo
  médio ficar abaixo de um limite (por exemplo, 2%), em vez de um número fixo; (3) rodar fora da interface, como os pedidos
  de rede, com progresso e botão de cancelar.
- Os testes rodam em compilação de depuração, bem mais lenta: os testes do planejador usam poucas simulações e casos
  pequenos.
- A conta exata das Chances refaz o mapa de tiers (`tier_map`) a cada chamada; guardar o mapa deve baixar esse tempo. Não
  medido.
- O otimizador (Etapa 2) calcula as chances pelos pesos, sem chamar o `craft::apply`, então o custo dele depende do número
  de situações e de ações. Só um protótipo diz se cabe em segundos.

## 8. Onde fica no código e na tela

- **`crates/gde-core/src/craft_plan.rs`** (nome sugerido): os alvos, a checagem do impossível, o catálogo de receitas, a
  simulação e, na Etapa 2, o otimizador. Sem iced e sem sistema, testável com `cargo test` (REGRAS, seção 8).
- **`crates/gde-ui/src/screens/craft/`**: a tela. **Decidido em 08/12/2026: o planejador é uma subaba do Craft**, ao lado
  da bancada ("Bancada" e "Planejador"), com o mesmo controle das subabas da PoB2 (`widgets::segmented`), logo abaixo do
  menu. A bancada fica como está: o planejador é uma função a mais e não substitui nada. Cada subaba tem o seu item: a
  bancada, o que o jogador monta nela; o planejador, o item colado. O planejador não tem seletores de tipo, base e iLvl:
  tudo vem do item colado. (A coluna da direita da bancada, com Chances, Pool e Histórico, seria estreita para a
  tabela de receitas e para a estratégia.) Dentro da subaba, duas vistas: **Receitas** (Etapa 1) e **Melhor caminho**
  (Etapa 2). O desenho do autor já tinha uma aba "Planejador", pensada como calculadora de chance por requisitos (ver
  [funcionalidades/craft.md](funcionalidades/craft.md), "Ainda não existe").
- **Painel "Ponto de partida"**, no alto da coluna da esquerda: mostra o item colado (a figura, as propriedades, o
  requisito e os modificadores que ele já tem, cada um marcado como alvo ou "a mais") e encolhe numa linha só, com o
  nome, a raridade e o iLvl. Cada alvo diz se já está no item ou se falta. Antes de colar, o painel e a área das receitas
  explicam como copiar o item, e o Calcular fica apagado. É por ele que o item do jogo entra no planejador. Como ele entra é decisão
  (seção 11, item 8), por causa da regra da área de transferência:
  - **pelo popup da omnikey:** um botão ao lado do "Buscar upgrade", que abre a janela do Guia na subaba com o item que o
    popup já leu. Segue a regra de hoje: a área de transferência só é lida com o PoE 2 em foco e depois de uma cópia do
    lado do jogo ([POLITICAS_GGG.md](POLITICAS_GGG.md), item 7; [SEGURANCA.md](SEGURANCA.md));
  - **por um botão "Colar" (ou Ctrl+V) na janela do Guia**, como está no desenho: também é ação do jogador, mas lê a área
    de transferência com o Guia em foco, o que a regra de hoje não permite. Pede mudar a regra e contar isso em
    POLITICAS_GGG.md, SEGURANCA.md e PRIVACIDADE.md (nos dois idiomas).
- **Abrir na bancada:** um botão que roda um craft de exemplo a partir do item colado, seguindo a estratégia, e põe o
  resultado na bancada, com o histórico,
  para o jogador ver um exemplo passo a passo (o Craft of Exile tem um "Simular este resultado" parecido).
- **Textos:** tudo em português e em inglês, nos dicionários, com os termos do jogo marcados (`{game:...}`) e os nomes
  oficiais do PoE2DB (REGRAS, seção 4). Os nomes do jogo (moedas, bases, modificadores e a unidade do preço) seguem o
  idioma escolhido nas configurações, como a bancada já faz; no canvas de design, as moedas aparecem em inglês só para o
  desenho.
- **Rede e jogo:** nenhum pedido novo (usa as cotações que a bancada já tem; seção 6), e nada toca o jogo: é conta
  local, sem tecla, sem leitura de tela ([POLITICAS_GGG.md](POLITICAS_GGG.md)).

## 9. Limites (o que o planejador não pode prometer)

- **Nenhuma regra da bancada foi conferida dentro do jogo**, e o planejador herda todas: a revelação do profanado é
  aproximada (os pesos reais não estão nos dados), e duas regras estão em dúvida desde 08/12/2026 (o Divine em modificador
  fraturado e o Whittling com profanado por revelar). Os pesos vêm do PoE2DB.
- **Faltam mecânicas:** Vaal Orb e corrupção, Catalysts e qualidade, efeitos Bonded, alguns presságios (Sanctification,
  Catalysing Exaltation, Blessed, Corruption...). **Faltam classes:** Claws, Daggers, Flails, machados, espadas, Traps,
  Jewels, frascos, Charms e outras.
- **Só tiers, não valores:** "Life com pelo menos 150" fica de fora no começo (o Divine e os valores rolados não entram).
- **Patch 1.0:** o Flux passa a trocar 1 modificador aleatório, o Fracturing muda (4 modificadores que possam ser
  divididos, sem os profanados), os escudos viram três classes, e os dados precisam ser reimportados. Em 07/12/2026 o
  mantenedor decidiu esperar o lançamento antes de mexer em regras. As receitas "Fraturar e rerrolar" e as que usam Flux
  dependem disso.
- **O planejador dá o custo médio, não uma garantia:** um jogador pode gastar bem mais que a média. Por isso a tela mostra
  também o "pior caso razoável".

## 10. Testes que devem cobrar

- A checagem do impossível: cada motivo da seção 4, com uma classe real.
- Uma receita simples bate com a conta fechada: Transmutation repetida até um alvo, no arco, dá custo médio = preço ÷
  chance (dentro da margem da simulação).
- O otimizador num modelo pequeno, montado à mão, dá o custo da conta feita no papel (o exemplo da seção 3: 28 sem base
  barata, 19 com base a 1) e escolhe "base nova" quando ela é mais barata.
- O que já foi gasto não muda a escolha.
- Com um item raro colado, "continuar" e "recomeçar" são comparados; o item corrompido só recomeça; o único e a classe sem
  dados são recusados com o motivo.
- A estratégia do otimizador, conferida pela simulação, fica dentro da margem do custo calculado nos casos de teste.
- A mesma semente dá o mesmo resultado.
- Material sem cotação nunca entra como grátis.
- Os textos novos passam nos testes dos dicionários.

## 11. Decisões para o mantenedor

**Decidido em 08/12/2026:**

- o planejador não faz consulta nova; usa só as cotações que a bancada já tem (seção 6);
- o planejador é uma **subaba do Craft**, ao lado da bancada, que fica como está (seção 8). Era o item 3 desta lista;
- o ponto de partida é **sempre o item colado**; não há escolha "Começar de" (seções 5 e 8). Como o item entra continua
  em aberto (item 8).

1. **Começar pela Etapa 1** (comparador de receitas) e só depois a Etapa 2 (otimizador)? Recomendado.
2. **Quando:** agora, com as regras do patch 0.5, ou depois do lançamento da 1.0? A Etapa 1 pode ser feita agora com as
   receitas que não dependem do Flux e do Fracturing, e as outras entram depois do patch.
3. **Onde na tela:** decidido (acima).
4. **Preço da base:** digitado pelo jogador, com 0 como padrão? (A busca no site de trade ficou de fora: o planejador
   não faz consulta nova.)
5. **Alvos:** só "todos" no começo, ou já "N de M"?
6. **Unidade do custo:** Exalted ≈ Divine, como a bancada, ou também Chaos?
7. **Catálogo de receitas:** as oito da seção 4 estão boas para começar? Falta alguma que o mantenedor usa no jogo?
8. **Como o item do jogo entra no planejador:** por um botão no popup da omnikey, ao lado do "Buscar upgrade" (segue a
   regra de hoje da área de transferência), ou por um "Colar" na janela do Guia, como no desenho (muda a regra e os
   documentos de privacidade e segurança)? Seção 8.
