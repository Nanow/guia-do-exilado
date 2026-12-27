# Comparador e busca de upgrades (as subabas PoB2 da Minha build)

O Guia usa o **Path of Building 2 que o jogador instalou** para duas coisas: dizer se um item do jogo melhora ou piora a
build, e buscar no site de trade da GGG itens que melhoram um slot dela. Quem faz as contas é o próprio PoB2, rodando
escondido num processo do Guia; o Guia só escolhe o que perguntar e desenha a resposta. Não há login, nem Python, e o
Guia não traz nem baixa o PoB2.

Este documento descreve o **app em Rust** (05/12/2026, Fases C4 e C5 do
[plano do comparador](../PLANO_COMPARADOR_POB2.md)). O que vai pela rede: [../PRIVACIDADE.md](../PRIVACIDADE.md); como o
código do PoB2 roda preso: [../SEGURANCA.md](../SEGURANCA.md), "O motor do PoB2 e a cerca".

> **Nada disto foi usado dentro do PoE 2.** O card, o popup e a aba foram conferidos em captura, e a busca de upgrades
> foi feita no site de verdade pelo exemplo `buscar_upgrade` (capacete, anel, foco e varinha), sem a janela do app. O
> roteiro do teste no jogo está em [../TESTES_PENDENTES.md](../TESTES_PENDENTES.md), seção 9.

## Antes de usar

Desde 18/12/2026 o **Comparar** e a **Buscar upgrade** são subabas da **Minha build**, com a faixa e o **Trocar de build**
dela ([minha-build.md](minha-build.md)); até então eram a aba PoB2. As contas usam a build seguida; a do planner do Maxroll,
que não é uma build do PoB2, pede uma só para as contas.

Sem o PoB2, ou com ele mas sem build salva, a subaba mostra só o **Antes de começar**: os três passos (instalar, salvar uma
build, voltar), cada um no seu estado, o campo da pasta e, ao lado, o que as subabas fazem. Com o PoB2 e uma build, cada
uma é uma **bancada**, no molde da do Craft: na faixa da build, o botão **Habilidade principal** e os números dela (DPS,
EHP, Vida, Escudo de energia, Espírito e Mana, os que couberem na largura); no meio, três colunas que ocupam a altura da
janela, cada uma rolando sozinha; e, no pé, as resistências (no máximo, ou quanto falta) e o estado do PoB2 (versão e se
está aberto).

**A habilidade principal.** O botão mostra a habilidade que entra no DPS da faixa, da comparação e da busca de upgrade.
Ele abre a lista dos grupos de gemas da build (do conjunto de habilidades em uso), cada um com o DPS que o PoB2 calcula
com ele como principal (o dos lacaios, quando é de lacaio), "sem dano" para aura e afins, e os grupos desligados no PoB2
apagados. Escolher outra vale só no Guia: ela fica guardada por build (`pob.mainSkills` no `config.json`, a chave é o
caminho da build) e o motor troca a principal **na memória** antes de cada conta; o arquivo da build não muda. **Usar a do
PoB2** volta à gravada na build. A lista abre o PoB2 se ele estiver fechado (uns 3 s); medido com uma build real de 11
grupos, o DPS de todos sai em menos de 2 s. A habilidade presa a um conjunto de armas mostra qual ("conjunto de armas:
II").

1. **O PoB2 instalado.** No Linux, o Guia acha sozinho o Rusty Path of Building do Flathub (o "Path of Building" de lá) e o
   Rusty PoB comum. Outro PoB2 (o oficial pelo Wine, o portátil, um `git clone`) entra pelo campo **Pasta do PoB2** (no
   "Antes de começar", ou em **Trocar de build → Usar outra pasta**): a pasta onde fica a `Launch.lua`. O Guia foi testado
   com o PoB2 **0.23.1**, **0.24.0**, **0.25.0**, **0.26.0**, **0.27.0**, **0.28.0** e **0.28.1**; com outra versão, a faixa e o card avisam e pedem para
   conferir o número no PoB2. Sem PoB2 achado, o primeiro passo tem um botão que abre a página de onde baixá-lo (o
   Flathub no Linux, as Releases do PoB2 oficial no GitHub no Windows).
2. **A build salva no PoB2** (Ctrl+S nele). Sem build seguida, o comparador do jogo usa a mais recente; **Trocar de build** mostra as da
   pasta `Builds` do PoB2, da mais recente para a mais antiga, com a data e a subpasta. Não precisa recarregar nada: antes de cada
   comparação o Guia confere a data do arquivo, e a build salva de novo vale na comparação seguinte. Depois de
   atualizar o PoB2, vale abrir a build nele e salvar de novo: os números da faixa são os gravados no arquivo, na
   versão em que ele foi salvo, e as comparações já usam a conta da versão nova.
3. **Uma tecla** em **Configurações → Atalhos → Comparar no PoB2** (vem sem tecla). No modo atalho do sistema, a tecla
   também é registrada no desktop, chamando `guia-do-exilado --acao pobCompare` (no COSMIC:
   `python3 -I scripts/atalhos-cosmic.py pobCompare=F11`, ou outra tecla livre).

## Comparar um item

Há três caminhos para a mesma conta:

- **A tecla, no jogo:** com o mouse em cima do item, a tecla manda **um** Ctrl+Alt+C ao jogo (como a omnikey e a checagem
  de preço) e o **card** aparece no lugar da janela de preço: o mesmo lugar e o mesmo jeito de fechar, e os dois nunca
  aparecem juntos. No item que cabe em dois slots (um anel), a tecla de novo **no mesmo item** mostra o outro slot sem
  refazer a conta; em outro item, compara esse.
- **O popup da omnikey**, no grupo **Na sua build**: **Comparar no PoB2** mostra o card; **Buscar upgrade** abre a janela do
  Guia na subaba Buscar upgrade, com o slot do item. Em tela cheia sem bordas o jogo prende o mouse e os botões não recebem
  clique: o popup diz qual tecla usar.
- **Minha build → Comparar:** três colunas. Sem nada testado, a do meio conta de onde um item chega (o jogo, o Colar, o
  "Testar outro item aqui" das Etapas e o "Abrir em Comparar" da busca). À esquerda, **Testar um item**: o **Colar e comparar** lê a área de transferência
  uma vez (pela janela do Guia) e já compara o item copiado no jogo, em inglês ou em português; **Ver ou escrever o texto**
  abre o campo do texto, para colar, corrigir ou escrever. Embaixo, os **últimos comparados** (cinco, só da sessão: somem
  quando o Guia fecha), com a figura, o slot recomendado, de onde vieram, a hora e o veredito; um clique volta a um deles
  sem refazer a conta. No meio, o **Item testado**, com os dois itens lado a lado no desenho da dica do jogo: **Entra**
  (o item, pelo texto colado ou copiado no jogo, no idioma do jogo) e **Sai · <slot>** (o que a build usa hoje no slot
  mostrado, com as linhas de modificador da build salva: os implícitos, um fio e os explícitos, sem as marcas do PoB2;
  o único que o PoB2 grava com faixa sai com a faixa). No pé, **Onde equipar**, com os slots onde ele cabe; trocar o slot
  troca o lado Sai. À direita, as abas **Veredito** (o veredito do card, o DPS e o EHP em destaque e o que mais muda)
  e **Diferenças** (a tabela inteira: antes → depois e a diferença), com o **Buscar upgrade para <slot>** no pé, que
  leva o slot à outra subaba, e o **Ver <slot> em Etapas**. A comparação feita no jogo aparece ali também.

As figuras dos itens vêm dos ícones que o Guia já traz (`assets/data/icons.json`): o único pelo nome, o raro e o normal
pela base, o mágico pela base achada dentro do nome. Item sem figura conhecida fica sem ela.

**O motor.** A primeira comparação abre o PoB2 (o processo `guia-do-exilado --pob`) e carrega a build: medido fora do jogo,
uns 2 s para subir o PoB2 e pouco mais de 1 s para a build, e o card diz que está abrindo. As seguintes levam centésimos
de segundo. Com 1 s sem pedido, o motor coleta o lixo que o Lua do PoB2 deixou (sem isso, o processo ficava uns 60 MB
maior). Com 5 minutos sem comparação nem busca, o processo fecha sozinho e os ~300 MB do PoB2 voltam ao sistema (a
aba avisa enquanto ele está aberto). Se o PoB2 cair ou travar, o Guia abre outro na comparação seguinte, e as
últimas linhas que ele escreveu vão para o `debug.log`.

**Item do cliente em português.** O PoB2 só lê item em inglês. O Guia traduz o copiado antes, com os mesmos dicionários da
checagem de preço (as listas do site de trade, guardadas no disco). Linha que não foi reconhecida fica fora da conta, e o
card diz quantas foram: o resultado pode mudar.

## De onde vem cada número

**A conta é a do tooltip do PoB2**, a mesma que ele mostra ao passar o mouse num item na aba Items: para cada slot ativo e
visível onde o item cabe (nas armas, as mãos do conjunto das contas: o da habilidade principal com o PoB2 0.24.0, o
mostrado na aba Items com a 0.23.1), o PoB2 recalcula a build com o item no lugar do que está equipado. Um anel dá
duas contas (Ring 1 e Ring 2); um capacete, uma. O Full DPS (a soma das habilidades marcadas para ele) fica de fora: o
card não o mostra, e o PoB2 refaria uma build inteira por habilidade marcada em cada conta. O código está em
`crates/gde-pob/src/lua/ponte.lua` (`gde_evaluate`).

Os números que o card mostra saem da saída do PoB2, com estes nomes:

| No card | No PoB2 | Como se lê a diferença |
| --- | --- | --- |
| DPS | `CombinedDPS` (o da habilidade principal escolhida na build) | Em % do valor de antes |
| DPS dos lacaios | `CombinedDPS` dos lacaios | Em % |
| EHP | `TotalEHP` | Em % |
| Vida, Escudo de energia, Mana, Espírito | `Life`, `EnergyShield`, `Mana`, `Spirit` | O número em si |
| Armadura, Evasão | `Armour`, `Evasion` | O número em si |
| Resistências (fogo, frio, raio, caos) | `FireResist` e as outras; o "no máximo" sai de `MissingFireResist` e das outras | O número em si |
| Requisito de atributo | `Str`, `Dex`, `Int` contra `ReqStr`, `ReqDex`, `ReqInt` | Pede tanto, a build tem tanto |

**O dano da build** é o DPS do personagem; numa build de lacaios, em que o PoB2 grava 0 para o personagem, é o DPS dos
lacaios. **A defesa** é o EHP.

**O veredito** (`crates/gde-core/src/pob/verdict.rs`; os limiares numa tabela só, `LIMITS`) sai em quatro faixas, por slot:

1. **Piora**, se a build deixa de atender o requisito de um atributo com o item.
2. **Piora**, se uma resistência que estava no máximo sai dele (mesmo com mais dano: o card diz "Mais dano, mas … sai do
   máximo").
3. Senão, contam o dano e a defesa, em %. Mudança abaixo de **1%** não conta:

   | Dano | Defesa | Faixa |
   | --- | --- | --- |
   | sobe | sobe ou igual | **Melhora** |
   | igual | sobe | **Melhora** |
   | sobe | cai | **Troca** |
   | cai | sobe | **Troca** |
   | cai | cai ou igual | **Piora** |
   | igual | cai | **Piora** |
   | igual | igual | **Quase igual** |

**O slot recomendado** é o da melhor faixa; na mesma faixa, o de maior nota, com **dano em % × 1 + defesa em % × 0,5** (os
pesos de fábrica da busca do PoB2); no empate, o primeiro (Ring 1 antes de Ring 2).

**As linhas do card** são os números que mudaram: pelo menos 0,05% no dano e no EHP, pelo menos 0,5 nos outros. Vêm na
ordem: a resistência que sai do máximo, o dano, o EHP e o resto pelo tamanho da mudança. Uma resistência que cai e continua
no máximo aparece como tal ("continua no máximo"). No rodapé, a versão do PoB2 e a hora em que a build foi salva.

## Buscar upgrade

Na subaba **Minha build → Buscar upgrade**, o jogador escolhe o slot na coluna da esquerda, com os dez slots da build (cada um
com o item que a build usa nele e a figura dele, lidos do conjunto de itens ativo da build salva), o preço máximo e quantas
páginas ler no meio, e clica em **Buscar upgrades para <slot>**. À direita, os quatro passos da busca viram o progresso
enquanto ela roda; **Filtros avançados** (os pesos e as opções) abrem no lugar deles. Os resultados ficam nas mesmas três
colunas: os slots, estreitos, com o resumo da busca e o **Mudar filtros**; os anúncios no meio; o anúncio escolhido à
direita, com o comprar, o testar no Comparar e o copiar no pé. Dos filtros, **Voltar aos resultados** volta sem buscar de
novo. Vindo do popup, o item copiado no jogo entra no slot só na memória, e a busca procura o que é melhor que ele. O
caminho tem três etapas, com o progresso na tela e o botão **Parar**, que guarda o que já chegou:

1. **Os pesos, no PoB2.** O gerador de busca do próprio PoB2 (`Classes/TradeQueryGenerator.lua`, o "Find best" da janela de
   trade dele) roda sem tela e mede quanto cada modificador do site de trade ajuda a build naquele slot. De fábrica ele
   valoriza o DPS total com peso 1 e o EHP com peso 0,5; **Filtros avançados → O que a busca valoriza** muda isso. Os
   pesos ficam guardados enquanto o app está aberto: buscar de novo o mesmo slot, com o mesmo item e os mesmos pesos (só o
   preço, as páginas ou a liga mudaram), não refaz a conta, que leva de 0,2 a 2,4 s com uma build de verdade. A build
   salva de novo no PoB2, outra habilidade principal ou outra versão do PoB2 contam de novo. Na mesma conta, o motor
   calcula a build com o slot vazio (o `repSlotName` sem item da calculadora do PoB2, só na memória) e devolve a Força, a
   Destreza e a Inteligência dela, com e sem o item de hoje, e o maior requisito dos outros itens e das gemas.
2. **A busca no site**, sem login (`crates/gde-core/src/pob/upgrade.rs`). Medido em 05/12/2026: sem login, o site recusa a
   busca com pesos como "complexa demais", até com 6 modificadores. Então vai uma busca de **contagem** com os **12
   modificadores de maior ganho** (o item precisa ter pelo menos 3), mais a categoria do slot, a raridade e o preço máximo.
   Com **Só o que a build consegue usar** (ligado de fábrica), vão também a Força, a Destreza e a Inteligência da build
   como limite de requisito, e o nível dela, abaixo do 80. O site tira da busca todo item **sem** requisito de atributo
   assim que ela leva um limite de atributo; por isso amuleto, anel, cinto e aljava, que só pedem nível, vão sem os
   atributos (medido em 15/12/2026: 10.000 amuletos sem o filtro, nenhum com ele; até a 0.9.19, a busca desses quatro
   slots voltava vazia). Nos outros slots, a base que não pede atributo nenhum (a varinha e o elmo mais simples, por
   exemplo) continua de fora.
   **O atributo que o item de hoje garante** (desde 15/12/2026, com a mesma opção ligada): se, sem ele, a build deixa de
   atender o requisito de outro item ou de uma gema, a busca exige que o novo dê o que falta, no **total** do atributo
   no site (que soma o "a todos os atributos", o implícito e a runa). O mínimo é o que falta com o slot vazio menos o
   que já faltava com o item de hoje, arredondado para cima, e conta o valor do item sem o aumento em % que a build tenha
   no atributo (com ele, pede um pouco a mais). Vai num grupo "todos", com o que o jogador exigiu ou à parte, se ele
   pediu "pelo menos N"; o que ele proibiu não é exigido, e o atributo que ele já exigiu fica com o maior mínimo. A tela
   diz, acima dos anúncios, o que foi exigido e por quê. Medido em 15/12/2026 com uma build cujo amuleto dava 37 de
   Inteligência (a build tinha 96, e outro item pedia 93): sem isso, os 10 amuletos simulados pioravam a build pelo
   requisito; com 34 de Inteligência exigidos, os 10 melhoravam. Desligar a opção busca sem o atributo.
   Se o site ainda achar a busca complexa, o grupo é cortado pela
   metade, uma vez; com menos de uma página de anúncios, o mínimo do grupo cai pela metade, até duas vezes.
3. **O lote e a simulação.** As páginas vêm em seguida, 10 anúncios cada (3 de fábrica, até 5), pelo mesmo cliente da
   checagem de preço (`crates/gde-net/src/batch.rs`). Quando o site pede espera, o lote espera o tempo dito (até 60 s) e a
   tela avisa; um bloqueio (429) encerra o lote com o que chegou. Cada anúncio vira texto de item, como o PoB2 lê um item
   colado (`crates/gde-core/src/pob/trade.rs`), e volta ao PoB2: o resultado é o mesmo veredito do card, no slot buscado.
   O PoB2 calcula o anúncio só nesse slot (um anel buscado no Ring 1 não é calculado também no Ring 2).

### O que o item precisa ter

Nem tudo o que se quer num item conta no DPS ou no EHP: velocidade de movimento, raridade, menos congelamento. A seção **O
item precisa ter**, embaixo dos filtros, exige esses modificadores, com um mínimo, e a busca só traz quem os tem
(`crates/gde-core/src/pob/wanted.rs` e `crates/gde-ui/src/screens/pob/wanted.rs`; desde 14/12/2026).

- **Escolher:** as sugestões de conforto na própria seção (um toque e entram), ou **+ Modificador**, que abre à direita a
  lista do slot, com procura nos dois idiomas, em quatro grupos: Conforto, Defesas, Mana e atributos, Dano e habilidades.
  **Exigir o que <item> já tem** marca de uma vez os modificadores do item que a build usa.
- **A lista** sai dos dados do Craft (PoE2DB): o que rola com moeda naquele tipo de item. Nas armas, o tipo é o do item da
  mão (ou o do item copiado no jogo); a mão vazia não tem lista. O dano adicionado ("de 4 a 21") fica de fora, porque tem
  dois números.
- **O mínimo** anda de tier em tier, com os valores do jogo. Entra no tier do que o item de hoje tem; sem ele, no do meio.
- **Todos, ou pelo menos N:** com dois ou mais, dá para aceitar o item que tem só parte deles.
- **Onde fica:** no `config.json` (`pob.wanted`), por slot, valendo para todas as builds. O número no slot diz quantas
  escolhas valem nele (exigidos, proibidos e os encaixes). O limite é de 10 exigidos por slot.
- **No site:** onde ele tem um total pronto (velocidade de movimento, resistências a fogo, a frio, a raio e a caos, Força,
  Destreza e Inteligência), vai o total, que soma o implícito e a runa; nos outros, o modificador explícito, que também
  acha o fraturado e o profanado. Os exigidos vão num grupo à parte do dos 12 modificadores do PoB2, e o Guia nunca afrouxa
  esse grupo sozinho. Medido sem login em 14/12/2026: no "todos", o site aceita 10 exigidos com os 12 do PoB2; no "pelo
  menos", aceita 6, e com mais que isso a busca passa depois do corte automático do grupo do PoB2 (de 12 para 6).
- **Nos resultados,** cada anúncio mostra o que tem do que foi exigido, e o escolhido compara com o item de hoje ("25% →
  30%"). Se ninguém vende, a tela propõe o que ceder (aceitar um a menos, baixar um mínimo, não exigir um deles) e busca de
  novo com um clique.

### O que o item não pode ter, encaixes vazios, espelhados e corrupção

Desde 14/12/2026, quatro filtros que o PoB2 também tem. Os dois primeiros ficam guardados por slot, como os exigidos; os
dois últimos ficam em **Filtros avançados** e valem até o app fechar.

- **O item não pode ter:** na mesma lista de modificadores, o sinal de proibido na ponta de cada linha. Vale ter o
  modificador em qualquer valor. Até 5 por slot (o mesmo do PoB2). O mesmo modificador não fica exigido e proibido: um desfaz
  o outro. O proibido sai também dos 12 que o PoB2 escolheu, e a vaga vai para o seguinte.
- **Encaixes de runa vazios**, na seção do que o item precisa ter: de "tanto faz" até o máximo que se acha à venda (4 no
  peitoral e nas armas de duas mãos, 3 no resto). Amuleto, anel, cinto e aljava não têm encaixe, e a linha não aparece.
  O filtro do site conta **todos** os encaixes, com runa ou sem: em 100 botas boas, 83 já vinham com runa. Então o Guia
  confere cada anúncio, tira os cheios antes de simular e baixa as páginas seguintes da mesma busca para repor, até os 100
  anúncios que o site devolve. A tela diz quantos ficaram de fora.
- **Sem itens espelhados** (desligado de fábrica): o espelhado é uma cópia, que as moedas não mudam mais.
- **Contar os modificadores de corrupção** (ligado de fábrica, como a caixa "Corrupted Mods" do PoB2): desligado, os
  modificadores que só entram corrompendo o item não disputam os 12 da busca. Não tira o item corrompido dos resultados.
- **Quando o site acha a busca complexa demais** mesmo com menos modificadores do PoB2, ela sai sem os proibidos, e o Guia
  tira os anúncios que têm algum.
- **Se nada serve,** as saídas também são pedir um encaixe a menos e deixar de proibir o último.

**O preço máximo** é em Orbe Exaltado, Orbe do Caos ou Orbe Divino. Com a moeda escolhida, o site só traz anúncio com preço
**nela**: até 40 de caos não mostra quem pede 1 Divino, mesmo que valha menos.

**Os slots** são os dez da build: Weapon 1, Weapon 2, Elmo, Peitoral, Luvas, Botas, Amuleto, Anel 1, Anel 2 e Cinto (com o
jogo em inglês, os nomes do PoB2: Helmet, Body Armour e os outros). A categoria sai do item da mão: varinha busca
varinhas; foco, focos. A mão vazia não tem busca (o aviso diz "Este slot está vazio na build"). O item copiado troca de
mão se só cabe na outra, ou se cabe nas duas e a outra tem um item do mesmo tipo.

**O conjunto de armas.** Os botões **I** e **II**, em cima das duas armas, escolhem de qual conjunto é a arma que a busca
troca (o **III** só aparece na build que tem o terceiro). Começa no da habilidade principal, que é o das contas; nos
outros slots o conjunto não muda nada. Cada conjunto tem a arma, a lista de modificadores e as escolhas dele (no
`config.json`, `pob.wanted` guarda o segundo como `Weapon 1 Swap`, o nome do PoB2). O motor abre o conjunto pedido só na
memória, o mesmo que os botões I e II da aba Items do PoB2 fazem, e volta ao da build no pedido seguinte; trocar leva uns
0,1 s. A habilidade principal que só usa o outro conjunto não ganha nem perde DPS com essa arma: a tela diz isso, apaga o
**Buscar** e oferece **Trocar a habilidade**, que abre a lista da faixa da build. Trocar a habilidade solta o conjunto que
ela não usa; trocar a build volta ao dela. No Comparar e no card, a arma do segundo conjunto é "Weapon 1 (II)".

**Os resultados** dizem quantos anúncios o site achou, quantos foram simulados e quantos melhoram a build. Cada anúncio
vem com a figura do item (pela base, como no Comparar), na lista e no anúncio escolhido. A ordem:

| Ordenar por | Como |
| --- | --- |
| Maior ganho | A nota do veredito (dano em % × 1 + defesa em % × 0,5) |
| Ganho por preço | A nota dividida pelo preço em Divine, pelos preços do poe.ninja; só para quem melhora a build |
| Menor preço | O preço em Divine |
| Mais DPS · Mais EHP | A mudança daquele número |

O anúncio que o PoB2 não leu vai sempre para o fim. Em cada candidato: **Comprar por <preço>** (sem preço, **Ver anúncio**)
abre na hora, no navegador, a busca exata daquele anúncio, onde dá para falar com o vendedor — a mesma busca que o achou, mais
a conta do vendedor, a base, o nome do único, o preço exato e o nível do item, em qualquer situação (`listing_search`, no
molde do "Comprar por" do `upstream`). A busca vai escrita no endereço, compactada como o site faz (`search_url`), sem
pedido ao site; com os nomes do jogo em português, abre o `br.pathofexile.com`, e o "Abrir a busca no site" também.
**Abrir em Comparar** leva o item à outra subaba; **Copiar o item**
copia o texto, para colar no PoB2 em "Create custom item from text" (não conferido no PoB2). A liga é a de **Configurações → Preço**.

## O que não é avaliado

- **Frascos e patuás:** o PoB2 não os compara por troca de slot (o tooltip dele mostra o efeito ativo), e o card diz que
  não compara esse tipo de item. Também não estão na lista de slots da busca.
- **Joias:** fora da lista de slots da busca. No card, o motor usa os mesmos lugares que o PoB2 mostra; uma joia nos
  encaixes da árvore **não foi conferida**.
- **A configuração da build é a que foi salva:** o conjunto de itens, a árvore, o loadout e a aba Configuration do PoB2
  (inimigo, buffs, cargas). O Guia ainda não troca nenhum deles: troque no PoB2 e salve. A habilidade principal é a
  exceção: ela se escolhe no Guia (ver "Antes de usar").
- **Só os números da tabela acima.** Outros efeitos do item (velocidade de movimento, regeneração, efeitos que o PoB2 não
  calcula) não entram no veredito; o que o PoB2 não calcula, o Guia também não sabe. Na busca, dá para exigi-los ("O item
  precisa ter").
- **A busca é anônima:** até 12 modificadores, sem os pesos completos que o site libera com login. Quem ordena de verdade é a
  simulação no PoB2, mas um item bom fora desses 12 modificadores pode não aparecer.
- **Ainda não existem** (o desenho está no canvas da C3): "Avaliar uma busca sua", "Outra
  conta do PoB2", os perfis de build com código e o `pobb.in`, e as linhas do anúncio no idioma do jogo (hoje saem em
  inglês, como o site manda para o PoB2).
- **Preço sem valor conhecido:** moeda que o poe.ninja não lista fica sem preço em Divine, e o anúncio sai do "Ganho por
  preço".
- **Windows:** o motor compila para o Windows, mas nunca rodou lá.

## Onde está o código

| Arquivo | O que faz |
| --- | --- |
| `crates/gde-pob/` | O motor: o PoB2 num LuaJIT embutido (`mlua`), a cerca de arquivos, o processo `--pob` e o cliente que o abre e fecha |
| `crates/gde-pob/src/lua/ponte.lua` · `busca.lua` | As funções que o Rust chama: carregar a build, comparar, os pesos da busca, trocar a habilidade principal na memória e o DPS de cada uma |
| `crates/gde-core/src/pob/mod.rs` | O resumo da build salva e o resultado do motor (o antes e o depois de cada slot) |
| `crates/gde-core/src/pob/skills.rs` | Os grupos de gemas da build salva (o conjunto em uso) e a principal gravada no PoB2 |
| `crates/gde-core/src/pob/verdict.rs` | O veredito: as quatro faixas, o motivo, os alertas e o slot recomendado |
| `crates/gde-core/src/pob/upgrade.rs` · `pob/trade.rs` | A busca de upgrades: montar, cortar, afrouxar e ordenar; o anúncio virando texto de item |
| `crates/gde-net/src/batch.rs` | O lote de páginas, com as esperas que o site pede |
| `crates/gde-platform/src/pob_paths.rs` | Onde está o PoB2 e a pasta das builds dele (nunca abre o `Settings.xml`) |
| `crates/gde-ui/src/comparator.rs` | O motor do lado do app, o card e as frases do veredito |
| `crates/gde-ui/src/upgrade_search.rs` | A busca rodando numa thread: PoB2, site, PoB2 |
| `crates/gde-ui/src/screens/pob/` | A aba: a bancada (a faixa da build, a lista das habilidades, as colunas, o pé), o "Antes de começar" e as subabas Comparar e Buscar upgrade (`look.rs`: as peças comuns, as colunas e a figura do item) |
| `crates/gde-ui/src/overlays/pob_card.rs` | O card por cima do jogo |

Para testar sem o jogo: `cargo run -p gde-pob --example avaliar -- <pasta do PoB2> <build.xml> <item.txt>` compara um item,
`cargo run -p gde-ui --example pob_aba -- <pasta>` desenha a aba inteira em PNG (com um PoB2 de mentira, sem rede), e
o exemplo `buscar_upgrade` faz uma busca de verdade no site (ver [../ARQUITETURA.md](../ARQUITETURA.md), "Testar sem o jogo").
