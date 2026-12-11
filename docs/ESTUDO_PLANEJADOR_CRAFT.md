# Estudo: planejador de Craft (o caminho mais barato até o item)

> **Estado (08/12/2026): implementado** no ramo `craft-planejador`, as duas etapas, como subaba do Craft. Como ficou na
> tela e no código: [funcionalidades/craft.md](funcionalidades/craft.md), "Planejador". Do catálogo da seção 4, sete
> receitas entram na conta (Exaltar o que falta, Mágico e Regal, Essência primeiro, Essência que troca no fim, Alchemy e
> Chaos, Profanação e Homogenising, as duas últimas desde a tarde de 08/12/2026); Fraturar fica em "Fora da conta" até o
> patch 1.0. Também desde a tarde de 08/12/2026, a pedido do mantenedor ("o objetivo é conseguir algo com um número
> menor de passos e de forma menos randômica"), a **prioridade** "Mais barato" ou "Menos passos", os passos de cada
> receita e caminho e a moeda dos valores (Divine, Exalted ou Chaos). **Desde 09/12/2026, o preço não decide nada**
> (decisão do mantenedor): a escolha "Mais barato / Menos passos" saiu, as receitas e o melhor caminho vão pelo número de
> passos, o custo fica só de referência, e o jogador marca os materiais que a conta pode usar ("Materiais na conta"; o
> Omen of Homogenising Exaltation, o Erasure, o Annulment de lado e o Whittling começam desmarcados). Onde o texto
> abaixo fala em "mais barato", vale hoje "menos passos"; a seção 11 conta a decisão. O tempo medido do que foi feito
> está na seção 7. **Nada foi usado dentro do jogo.** O texto abaixo é o do estudo, para decidir antes de escrever
> código; as decisões que ainda esperam o mantenedor estão na seção 11. A bancada em que o planejador se apoia:
> [funcionalidades/craft.md](funcionalidades/craft.md). O estudo que deu origem à bancada: [ESTUDO_CRAFT.md](ESTUDO_CRAFT.md)
> (as fases 2 e 3 de lá, "Calculadora" e "Simulador", são o que este estudo detalha de outro jeito). Há um desenho da
> tela num canvas de design de 08/12/2026 (o link fica fora do repositório, como os da aba PoB2).
>
> **Desde 10/12/2026 o Planejador não aposta** ([PLANO_CORRECAO_CRAFT.md](PLANO_CORRECAO_CRAFT.md)): a receita por vaga
> ("Alvo por alvo, sem apostar") vem primeiro, as receitas do catálogo da seção 4 param em vez de usar Annulment ou Chaos
> ao acaso, a ordem põe "não perder alvo" antes dos passos, e o melhor caminho tem dois níveis (poupando o item e mais
> rápido). O Omen of Homogenising Exaltation, que o catálogo trata como uma receita, não cai desde a 0.4.0 e só existe
> no Standard. Onde o texto abaixo descreve as receitas repetindo Annulment "com o presságio do lado", vale hoje: só
> quando nenhum alvo pode sair.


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
| As regras de cada material e presságio | `craft::apply` (`crates/gde-core/src/craft/mod.rs`) | Simular uma receita ou uma estratégia milhares de vezes, com as mesmas regras da bancada |
| O que serve e o que não serve | `craft::why_not` | Saber, em cada passo, quais ações são possíveis |
| A pool e os pesos | `craft::eligible_rows`, `pick_weighted` | A chance de cada modificador, com o iLvl, o nível mínimo das Greater e Perfect, o lado e as famílias que o item já tem |
| O "tipo" de modificador | `craft::mod_type` | A unidade do alvo (é o que a estrela da aba Chances marca) |
| O tier de cada linha | `craft::tier_map`, `tier_of` | O tier mínimo de cada alvo |
| A chance exata por uso | `craft_odds::odds_for_targets` | A chance de acertar um alvo com uma moeda que põe um modificador só (Transmutation, Augmentation, Regal, Exalted, Chaos) |
| "Usos em média" | `craft_odds::expected_tries` (1 ÷ chance) | O caso mais simples do planejador: repetir a mesma moeda até acertar |
| Os preços | `craft::prices` (poe.ninja, oito categorias) | O preço em Exalted de cada material e presságio |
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
- o preço de uma base nova, para as receitas que recomeçam. É **opcional**: vazio, a base não tem valor (seção 5).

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
Alchemy), e as outras aparecem como "recomeça": partem de uma base nova (sem valor, ou pelo preço digitado). A que não
se aplica ao item (Mágico e Regal num item que já é raro, sem recomeçar) vai para "Fora da conta", com o motivo.

Cada receita testa também a versão Greater e Perfect das moedas: elas custam mais, mas cortam os tiers baixos e podem
sair mais baratas para alvo de tier alto.

**Como cada receita é medida.** Simulação de Monte Carlo com o motor da bancada (`craft::apply`): roda a receita do ponto
de partida até o item pronto, muitas vezes, com o gerador de semente fixa. Para cada receita:

- o **custo médio**, a **mediana** e um "**pior caso razoável**" (o custo que 90% das tentativas não passam);
- quantas **bases** são usadas em média;
- quanto de cada material é gasto, em média;
- os materiais **sem cotação** (o custo fica marcado como incompleto, e não entra na ordem como se fosse grátis).

As receitas aparecem da mais barata para a mais cara (em empate, a que gasta menos bases). A que não chega ao item (o
alvo não está ao alcance dela) some da lista, com o motivo. **Desde 09/12/2026**, da de menos passos para a de mais; o
material sem cotação entra no custo como 0, marcado, e não muda a ordem; a versão das moedas (normal, Greater, Perfect)
é a de menos passos, entre as marcadas.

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

**Como ficou (08/12/2026, o "motor novo").** A iteração de valor do grafo inteiro foi trocada por três peças, para a
conta aguentar a situação maior que os métodos dos tutoriais de craft vão pedir:

- **O recomeço como um número só.** "Base nova" leva sempre à mesma situação, então o valor dela, `r`, é um número só.
  Com `r` fixo, a base nova vira uma saída de preço conhecido (`r` + preço da base) e o maior laço do grafo some. A conta
  devolve o valor da base nova, `f(r)`, e o certo é `f(r) = r`. Como `f` é côncava, crescente e de inclinação entre 0 e 1
  (a chance de a estratégia recomeçar), a **secante vindo de cima** (de `r` = sem recomeço) desce até a raiz sem passar
  dela, em poucas rodadas (é o algoritmo de Dinkelbach para razões: custo por tentativa ÷ chance de acertar). De baixo
  não serve: com a base de graça, "recomeçar sempre" dá `f(r) = r` + o custo de uma tentativa, e a secante salta longe.
- **Blocos.** Sem as saídas do recomeço, o grafo se parte nas componentes fortemente conexas (Tarjan), resolvidas do
  item pronto para trás: cada bloco só depende dos que já foram feitos.
- **Dentro do bloco:** uma situação só, uma conta; até 300 situações, **iteração de política** com a conta exata da
  estratégia (eliminação de Gauss); maior que isso, ou se a conta exata falhar, iteração de valor com a extrapolação de
  antes.

Medido no arco com 6 alvos: o Annulment e o Chaos ligam quase tudo com tudo, e o grafo de hoje sai num bloco de 399 das
425 situações; a conta ficou com o mesmo tempo da antiga (10 a 12 ms contra 12 a 16 ms). Os blocos e a secante valem
para a situação maior, que ainda não existe. Um teste (`a_conta_em_blocos_bate_com_a_iteracao_de_valor`) confere a conta
nova contra a iteração de valor antiga, com 1 a 3 alvos, base de graça e com preço, por custo e por passos.

**A conferência:** a estratégia achada roda no motor completo (a mesma simulação da Etapa 1), e o custo mostrado é o
**medido**. Se o medido se afastar muito do calculado, a tela avisa. Isso protege contra a aproximação e contra o risco do
otimizador: **ele acha os furos do modelo**. Se uma regra da bancada estiver errada e deixar um caminho barato demais, é
esse caminho que ele recomenda. Por isso a tela mostra, ao lado, o custo da **melhor receita da Etapa 1**.

**Na tela**, a estratégia completa pode ter dezenas de casos. Mostrar o **caminho principal** (o que acontece quando tudo
dá certo) e, para cada passo, "**se der errado**" (a ação mais provável de ser necessária).

## 5. Recomeçar com base nova

- É a ação "base nova", com o preço da base, disponível em toda situação. O item corrompido, ou com lixo fraturado, só tem
  essa saída, e o otimizador trata isso sem regra especial.
- **O preço da base é opcional** (decisão do mantenedor, 08/12/2026: a base pode não ter valor). O poe.ninja não cota
  bases, e muitas não valem nada (a que cai no chão, a que ninguém vende). Campo vazio quer dizer **base sem valor**: cada
  base nova entra na conta como 0 e **não** vira aviso de "sem cotação" (ao contrário do material sem cotação, seção 6).
  Quem compra a base digita o preço, e ele entra no custo de cada base nova. Buscar no site de trade fica de fora: seria
  uma consulta nova, e o planejador não faz nenhuma (seção 6).
- **Base sem valor não é base infinita.** Toda receita e todo caminho mostram quantas bases gastam em média (a coluna
  "Bases novas" e o "+ 1 base" do recomeçar). Quando consertar e recomeçar empatam, o planejador continua o item, sem
  gastar base à toa; entre receitas de mesmo custo, vem primeiro a que gasta menos bases. Quem tem poucas bases pode
  digitar um preço pequeno, e a conta passa a poupar base.
- **O ponto de partida é sempre o item colado** (pedido do mantenedor, 08/12/2026; não há escolha "Começar de"). Uma
  base branca começa do zero. Um item mágico ou raro já começado entra na situação em que está, e o planejador compara
  "continuar" com "recomeçar" numa base nova (sem valor, ou pelo preço digitado); o que já foi gasto nele não entra na
  conta. O leitor do texto copiado já existe (`parse_item`, em `crates/gde-core/src/item/mod.rs`): dá a classe, a raridade,
  a base, o iLvl, os soquetes, os modificadores e se o item está corrompido; com Ctrl+Alt+C, o texto traz também os
  tiers.
- **Item que não serve:** o corrompido só recomeça (as receitas partem de uma base nova da mesma base e iLvl); o único não
  se crafta; texto que não é item, ou classe sem dados de craft (Claws, por exemplo), não troca o item de antes. Nos três
  casos, o motivo aparece no painel do item. Antes do primeiro item colado, a subaba mostra só como copiar o item.

## 6. Custo e preços

- A unidade é a da bancada: tudo somado em **Exalted** e mostrado como "X Exalted ≈ Y Divine" (os nomes do jogo, no idioma
  do jogo). O poe.ninja dá o preço em Divine e quantos Exalted vale um Divine; o app converte. Mostrar também em Chaos é só
  mais uma conversão (decisão na seção 11).
- Os presságios entram no custo, como no gasto da bancada (cada moeda gasta só os presságios dela).
- Material sem cotação (em 02/12/2026, por exemplo, o Greater Orb of Transmutation): a receita fica marcada, e o jogador
  pode digitar o preço que falta. Sem isso, o otimizador trataria o material como grátis e o recomendaria. A base é a
  exceção (seção 5): com o preço vazio, ela não tem valor, de propósito, e a tela mostra quantas bases cada caminho gasta.
  **Desde 09/12/2026 o preço não decide nada** (seção 11): a conta vai pelos passos, o material sem cotação entra como 0
  só no custo mostrado (marcado, com o "≥"), e o que o jogador não quer usar ele desmarca na lista "Materiais na conta".
- **Nenhuma consulta nova** (decisão do mantenedor, 08/12/2026). O planejador usa só as cotações que a bancada já tem
  na memória (`CraftPrices`) e nunca pede nada ao poe.ninja, nem a outro site. Toda conta nova (trocar um alvo, o preço
  da base, colar outro item) é feita com os mesmos preços, sem rede.
- **Como os preços chegam** (no código desde 08/12/2026, a pedido do mantenedor): a bancada pede as oito categorias na
  primeira abertura da aba Craft (`craft_prices` em `crates/gde-ui/src/app/mod.rs`) e **renova a cada 30 min**, ao abrir a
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
- A conta exata das Chances refaz o mapa de tiers (`tier_map`) a cada chamada. As receitas com o presságio da mesma tag
  perguntam essa chance várias vezes por passo; desde 08/12/2026 usam a conta curta (`craft_odds::target_chance`), que
  só soma a chance dos alvos, sem o mapa (ver a medição abaixo).
- O otimizador (Etapa 2) calcula as chances pelos pesos, sem chamar o `craft::apply`, então o custo dele depende do número
  de situações e de ações. Só um protótipo diz se cabe em segundos.

**O que foi feito, medido (08/12/2026, mesmo Windows, compilação release, teste temporário apagado depois).** Arco
(Heavy Bow), iLvl 82, base branca, alvos em qualquer tier, com as opções de fábrica: cada receita simula de 200 a 4.000
crafts e para com a margem do custo médio em 2% ou com 4 s; o otimizador tem 8 s para a conta, e a conferência pela
simulação segue as regras de uma receita.

| Alvos | Receitas (todas) | Melhor caminho (conta + conferência) | Situações | Calculado × medido |
| --- | --- | --- | --- | --- |
| 1 | 1,0 s (2 receitas) | 0,2 s | 34 | 0,6% |
| 2 | 1,0 s (2) | 0,6 s | 58 | 2,7% |
| 3 | 2,6 s (3) | 1,7 s | 96 | 4,3% |
| 4 | 2,5 s (3) | 4,0 s | 160 | 2,9% |
| 6 | 16 s (4, cada uma no limite de 4 s) | 4,0 s | 425 | 1,4% |

- Com 4 alvos ou mais, o tempo do melhor caminho é quase todo da conferência, que bate no limite de 4 s; a conta em si
  convergiu em todos os casos, longe das 40 mil situações do limite.
- Com 6 alvos e os preços dos testes (inventados, não os do poe.ninja), as receitas do catálogo saíram de cerca de 1.100
  a 7.000 Exalted, e o melhor caminho, medido, cerca de 970: a estratégia achada pelo app (que recomeça quando vale)
  ganha das receitas escritas à mão.
- A diferença entre o calculado e o medido ficou abaixo de 5% em todos: a aproximação do lixo pela média serviu nesses
  casos. Não foi medido com item colado já começado, nem em outras classes.

**Com o motor novo (08/12/2026, mesmo Windows, 16 núcleos lógicos, compilação release, teste temporário apagado
depois).** A simulação divide os crafts em linhas (os núcleos menos um, até 8): cada craft tem a sua semente e entra na
conta em ordem, então o resultado não muda com o número de núcleos. Mesmo arco, base branca, sem preço na base:

| Alvos | Receitas (todas) | Melhor caminho (conta + conferência) |
| --- | --- | --- |
| 1 | — | 0,04 s (antes 0,2 s) |
| 2 | — | 0,10 s (antes 0,6 s) |
| 3 | 4,0 s, 7 receitas (12 s só com as linhas; 15,7 s em uma linha) | 0,5 s (antes 1,7 s) |
| 4 | — | 1,0 a 1,3 s (antes 4,0 s) |
| 6 | 21 s, 11 receitas (25 s só com as linhas; 44 s em uma linha) | 2,7 a 3,4 s (antes 4,0 s, no limite) |

- As receitas contam agora as versões "+ presságio da mesma tag" (por isso 7 e 11, e não 3 e 4 como na tabela de cima).
  Essas versões gastavam ~50 vezes mais por passo: antes da conta curta das chances, 5 das 11 receitas de 6 alvos
  paravam no limite de 4 s com 150 a 180 crafts e margem de 6% a 8%; agora todas chegam à margem de 2% (as com o
  presságio em 2,3 a 3,7 s, ainda ~4 vezes mais caras por passo que as outras).
- Com o preço de 0,5 na base, o melhor caminho de 6 alvos ficou em 1,1 a 1,5 s.
- Não medido no Linux nem num processador de poucos núcleos (com 2 núcleos, é uma linha só, como antes).

## 8. Onde fica no código e na tela

- **`crates/gde-core/src/craft/plan.rs`**: os alvos, a checagem do impossível, o catálogo de receitas e a simulação. Na
  implementação, o otimizador ficou à parte, em `craft/optimizer.rs`, e o leitor do item colado em `craft/paste.rs`. Sem
  iced e sem sistema, testável com `cargo test` (REGRAS, seção 8).
- **`crates/gde-ui/src/screens/craft/`**: a tela. **Decidido em 08/12/2026: o planejador é uma subaba do Craft**, ao lado
  da bancada ("Bancada" e "Planejador"), com o mesmo controle das subabas da PoB2 (`widgets::subtabs`, o fio de cobre
  embaixo da subaba aberta, desde 10/12/2026), logo abaixo do menu. A bancada fica como está: o planejador é uma função a mais e não substitui nada. Cada subaba tem o seu item: a
  bancada, o que o jogador monta nela; o planejador, o item colado. O planejador não tem seletores de tipo, base e iLvl:
  tudo vem do item colado. (A coluna da direita da bancada, com Chances, Pool e Histórico, seria estreita para a
  tabela de receitas e para a estratégia.) Dentro da subaba, duas vistas: **Receitas** (Etapa 1) e **Melhor caminho**
  (Etapa 2). O desenho do autor já tinha uma aba "Planejador", pensada como calculadora de chance por requisitos (ver
  [funcionalidades/craft.md](funcionalidades/craft.md), "Ainda não existe").
- **Painel "Ponto de partida"**, no alto da coluna da esquerda: mostra o item colado (a figura, as propriedades, o
  requisito e os modificadores que ele já tem, cada um marcado como alvo ou "a mais") e encolhe numa linha só, com o
  nome, a raridade e o iLvl. Cada alvo diz se já está no item ou se falta. Antes de colar, o painel e a área das receitas
  explicam como copiar o item, e o Calcular fica apagado. É por ele que o item do jogo entra no planejador: **decidido em
  08/12/2026, por um botão "Colar" (ou Ctrl+V) na janela do Guia**, como está no desenho. É ação do jogador (uma leitura
  da área de transferência a cada clique ou tecla), mas com o Guia em foco, o que a regra de hoje não permite: ela só lê
  com o PoE 2 em foco e depois de uma cópia do lado do jogo ([POLITICAS_GGG.md](POLITICAS_GGG.md), item 7;
  [SEGURANCA.md](SEGURANCA.md)). Por isso a regra muda, e POLITICAS_GGG.md, SEGURANCA.md e PRIVACIDADE.md (nos dois
  idiomas) contam isso quando o código entrar. A outra opção, um botão no popup da omnikey ao lado do "Buscar upgrade",
  ficou de fora.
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
- Material sem cotação nunca entra como grátis. (Desde 09/12/2026: entra como 0 no custo mostrado, marcado, e não muda a
  ordem nem o caminho; o material desmarcado não aparece em nenhum passo, nas receitas e no melhor caminho; com os mesmos
  passos, o melhor caminho fica com o mais simples, o Exalted comum e não o Perfect.)
- Com o preço da base vazio, a base entra como 0, o custo não fica marcado como incompleto e o número de bases aparece;
  quando consertar e recomeçar empatam, o caminho continua o item.
- Os textos novos passam nos testes dos dicionários.

## 11. Decisões para o mantenedor

**Decidido em 08/12/2026:**

- o planejador não faz consulta nova; usa só as cotações que a bancada já tem (seção 6);
- o planejador é uma **subaba do Craft**, ao lado da bancada, que fica como está (seção 8). Era o item 3 desta lista;
- o ponto de partida é **sempre o item colado**; não há escolha "Começar de" (seções 5 e 8);
- o **preço da base é opcional**: vazio, a base não tem valor e não entra no custo, e cada receita e caminho mostra
  quantas bases gasta (seção 5). Era o item 4 desta lista;
- o item do jogo entra por um botão **"Colar" (ou Ctrl+V) na janela do Guia**: a área de transferência é lida uma vez a
  cada clique ou tecla do jogador, com o Guia em foco. Muda a regra de hoje, e POLITICAS_GGG.md, SEGURANCA.md e
  PRIVACIDADE.md (nos dois idiomas) contam isso quando o código entrar (seção 8). Era o item 8 desta lista.

**Decidido em 09/12/2026** ("não focar mais nos preços, eles servirem apenas como referência de quanto custa e informar
as formas possíveis de como alcançar os atributos nos itens"):

- **o preço não decide nada**: sai a escolha "Mais barato / Menos passos"; as receitas, a versão das moedas, a essência
  e o osso de cada receita, o "conserta ou recomeça" do item mágico e o melhor caminho vão pelos **passos**; o custo é
  só a referência ao lado. Com os preços daquele dia, o Omen of Homogenising Exaltation nem tinha cotação (o melhor
  caminho o deixava de fora), o "Mais barato" caía em centenas de Chaos comum e o "Menos passos" sugeria presságios de
  até 144 Divine;
- **o jogador marca os materiais** que a conta pode usar (as versões Greater e Perfect, os presságios, as essências e
  Alloys, os ossos); o desmarcado fica fora das receitas e do melhor caminho; as moedas comuns entram sempre. **O Omen of
  Homogenising Exaltation começa desmarcado** (caro demais, para o mantenedor). Depois da medição com os preços do
  mesmo dia, **também começam desmarcados o Sinistral e o Dextral Erasure, o Sinistral e o Dextral Annulment e o
  Whittling**: com eles marcados, o caminho de menos passos custava de 1.700 a 360 mil Divine nos nove itens medidos
  (um anel com vida e duas resistências: 44 passos e uns 1.700 Divine; sem eles, 117 passos e uns 91 Divine);
- **não há bloco "como conseguir" por alvo**: as formas de chegar ao item aparecem pelas receitas e pelo melhor caminho;
- no melhor caminho, com os mesmos passos, fica a ação mais simples (menos presságios, versão mais baixa da moeda); o
  custo é o da estratégia achada, calculado depois.

1. **Começar pela Etapa 1** e só depois a Etapa 2? Feito: as duas entraram juntas em 08/12/2026, a Etapa 1 primeiro.
2. **Quando:** feito agora, com as regras do patch 0.5 e sem a receita que depende do Fracturing (a profanação entrou na
   tarde de 08/12/2026); ela entra depois do patch.
3. **Onde na tela:** decidido (acima).
4. **Preço da base:** decidido (acima).
5. **Alvos:** só "todos" no começo, ou já "N de M"?
6. **Unidade do custo:** decidido em 08/12/2026: o jogador escolhe Divine, Exalted ou Chaos para os valores.
7. **Catálogo de receitas:** as oito da seção 4 estão boas para começar? Falta alguma que o mantenedor usa no jogo?
8. **Como o item do jogo entra no planejador:** decidido (acima).
