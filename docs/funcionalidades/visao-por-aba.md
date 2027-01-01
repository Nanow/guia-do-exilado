# O que existe hoje, aba por aba

Estado do app em Rust em 02/12/2026. Detalhes por assunto: [builds.md](builds.md), [guias.md](guias.md),
[guide-engine.md](guide-engine.md), [craft.md](craft.md), [checagem-preco.md](checagem-preco.md); o código, em
[../ARQUITETURA.md](../ARQUITETURA.md). O histórico do app em Electron (até a 0.6.0) está em
[../releases/NOTAS_TECNICAS_0.4-0.5.md](../releases/NOTAS_TECNICAS_0.4-0.5.md) e nas notas de cada versão.

**Quase nada disto foi conferido dentro do jogo.** Em 01/12/2026 o autor usou o HUD por cima do jogo (setas, X e arrasto), viu
o log avançar o guia, o popup de item aparecer e uma passada por mapa bater com o log; o resto só foi visto em captura e nos
testes. O que falta conferir jogando está em [../TESTES_PENDENTES.md](../TESTES_PENDENTES.md).

As abas ficam no cabeçalho, nesta ordem: Campanha, Mapas, Minha build, Craft, Economia e Ferramentas.
O PoB2, aba própria de 05/12 a 18/12/2026, foi para dentro da Minha build, a pedido.
Guias está **oculta** desde 02/12/2026, a pedido do mantenedor: saiu do cabeçalho, mas o código, os dados e o que o
jogador guardou ficaram (ver `Tab::HIDDEN` em `crates/gde-ui/src/app/mod.rs`). Builds saiu junto, voltou em 10/12/2026,
com a Minha build, e está oculta de novo desde 18/12/2026 (vinha entre a Minha build e o Craft). A Regex, que vinha depois da Campanha, virou um item das Ferramentas em 10/12/2026, a pedido. À
direita, o (!) quando
há o que resolver, a Ajuda (i), a engrenagem das Configurações e os botões da janela. Cada tela é uma pasta em
`crates/gde-ui/src/screens/`.

## Janela principal

- **Campanha** (`screens/campaign/`; uma aba, quatro visões): *Progressão* (a rota do ato como corrente de etapas, o objetivo de
  agora com notas, recompensas, opcionais e dica do vendedor; voltar, próxima etapa e recomeçar com pergunta; espiar outro ato;
  a ilustração do ato ao fundo; embaixo, o progresso por ato, o cronômetro e o nível), *Recompensas* (os 32 bônus permanentes:
  24 pontos passivos, 100 Spirit, resistências, vida/mana, escolhas e utilidades, marcados pelo lugar no guia; clicar leva à
  etapa; dados em `assets/data/campaign-bonuses.json`), *Desempenho* (tempo por ato contra a melhor campanha concluída,
  gráfico, iniciar, pausar, zerar, exportar o CSV e abrir a pasta; o CSV também sai sozinho ao virar o ato e no fim). Na ponta
  direita, o botão **Ajustes**, que abre Configurações → Campanha (guia, cronômetro e HUD; até 09/12/2026 era a quarta
  visão). Regras do guia em [guide-engine.md](guide-engine.md).
  **Personagem recriado** (regra do `upstream`, `gde-core/src/timer.rs`): a run guarda o dono (o personagem), e a decisão
  vem a cada nível ganho no Ato 1. Com o mesmo nome, nível 1 ou 2 recomeça a campanha se a run já tem 10 min de jogo, se
  começou há mais de 20 min, se já passou do Ato 1 ou se o personagem voltou à primeira área vindo de fora do Ato 1 (o
  nível 2 de quem só está começando não recomeça nada). Com um nome novo, nível 1 ou 2 numa run recém-começada só troca o
  dono; numa run mais velha, recomeça. Uma run sem dono ganha o personagem que passar do nível 2. A run interrompida vai
  para o histórico (não vira recorde), e a nova aproveita até 10 min já jogados desde a volta à primeira área.
- **Mapas** (`screens/maps/`): *Meus critérios* (3 caveiras de perigo, 3 estrelas de interesse, mínimos e o catálogo de
  modificadores), *Buscar* (até 28/12/2026, "RegEx": a busca de waystones para o baú e a do site de trade, lado a lado), *Perfis* (de risco e de
  farm: criar, trocar, renomear, apagar, exportar e importar), *Histórico* (tempo, melhor tempo e mortes por mapa, pelo
  `Client.txt`) e o botão **Ajustes**, que abre Configurações → Itens e waystones (os dois popups e a omnikey).
  - **Buscar** (28/12/2026, canvas "Mapas e tábuas"; regras do último commit MIT do `upstream`): a busca do baú sai no
    **idioma do jogo** (inglês ou português), e cada trecho é conferido contra os nomes das waystones e as notas de preço
    (`gde-core/src/maps/tokens.rs`), para não marcar a waystone errada. "Busca mais curta" (`mapInfo.roundMins`) arredonda
    os mínimos para a dezena de baixo; quando nem assim cabe nas 250 letras, a tela diz o que ficou de fora. A busca pode
    ser salva em Meus RegEx e no menu rápido (F6). Do lado do site, além das escolhas de Meus critérios: preço mínimo e
    máximo, raridade, corrompido, delirantes e santificado (`SiteFilters`). Item Quantity saiu da busca (as waystones de
    hoje não têm a linha), e o catálogo ganhou os 17 modificadores abissais (nenhum anúncio com eles em 28/12/2026).
  - **Buscar no site de trade** (04/12/2026, canvas "Mapas — buscar no site de trade", proposta A; o botão ficava em Meus
    critérios até 28/12/2026): monta a busca de
    waystones (`map.waystone`) com as mesmas escolhas da busca do baú (evitar, caveiras, querer, estrelas e "todos"; as duas
    saem do mesmo `chosen` do `gde-core/src/maps/mod.rs`), pede ao site (`POST /api/trade2/search/poe2/<liga>`) e abre a página
    no navegador. Evitar vira um grupo "não"; querer vira "e" (com "todos") ou "contagem, no mínimo 1"; os mínimos viram os
    filtros de mapa do site (o grupo Endgame Filters, mandado ligado: sem o `"disabled": false` o site aplica o mínimo, mas
    a página desenha o grupo desligado). O id de cada modificador no site está em `TRADE_STATS` (um teste cobra que todo
    modificador que rola na versão atual tem o seu). Os de versões antigas (fora de `CURRENT_WAYSTONE_MODS`) ficam
    escondidos no catálogo e fora da busca e da regex; na 0.5, entram aí o 013, o 045 e o 046, que o poe2db ainda
    lista mas nenhuma pedra-guia da liga tem (conferido no site de trade em 06/12/2026). O site não faz "ou" entre
    propriedade e modificador, nem entre duas propriedades;
    no modo "pelo menos um", a propriedade procurada junto de modificadores **fica de fora** (exigi-la esconderia as
    waystones que têm só o modificador, que a regex marca; de fora, o site só perde as que têm só a propriedade), e só
    propriedades, duas ou mais, viram obrigatórias. Item Quantity fica de fora (o site não tem esse filtro). Tudo isso é
    avisado na tela. Não há o limite de 250 caracteres da regex, e vale com o jogo em qualquer idioma. Desde 09/12/2026 (ideia do
    `upstream`), o botão também copia a regex da aba, com o aviso "Copiado! No jogo: Ctrl+F e Ctrl+V.", para marcar no baú
    as waystones que vierem do site; a regex vazia ou acima de 250 caracteres não é copiada.
    A liga é a de Configurações → Jogo, e o tipo de anúncio o de Configurações → Preço e trade. Um clique, uma busca; se o site pedir espera, o botão mostra
    a contagem. O detalhe dobrável mostra cada grupo como vai para o site.
- **Guias** (`screens/guides/`, oculta): biblioteca com busca, assunto, dificuldade, favoritos, ler mais tarde e histórico; leitor com
  capítulos, a árvore de decisão e a oficina de craft. Ver [guias.md](guias.md).
- **Minha build** (`screens/mine/`, desde 10/12/2026; com o PoB2 dentro desde 18/12/2026): a build que o jogador segue, em
  três subabas com a mesma faixa e um **Trocar de build** só. *Etapas*: a barra da etapa, as gemas com as notas e o
  equipamento, de onde cada item leva à busca ou ao Comparar. Importada da pasta do PoB2, colada ou por link (inclusive do
  Maxroll), com o card do Alt+B por cima do jogo. Ver [minha-build.md](minha-build.md).
  As outras duas são do **PoB2** (`screens/pob/`), o comparador com o Path of Building 2 que o jogador instalou. Com o PoB2
  e uma build, cada uma é uma bancada como a do Craft: a faixa com a **Habilidade principal** e os números da build, três
  colunas da altura da janela e as resistências no pé.
  Subaba *Comparar*: "Testar um item" (o "Colar e comparar" e os últimos comparados), o item testado com o que sai da
  build, e o veredito com as diferenças. Subaba *Buscar upgrade*: os slots (com **I** e **II** para o conjunto de armas), os filtros (o preço máximo em Exaltado, Caos
  ou Divino, as páginas e os avançados), o que **o item precisa ter** (modificadores exigidos por slot, com um mínimo, e encaixes vazios), o
  que **não pode ter** e o passo a passo, que vira o progresso com Parar; nos resultados, os anúncios simulados na build e o
  escolhido, com o veredito, "Comprar por <preço>", "Abrir em Comparar" e "Copiar o item". Ver [comparador.md](comparador.md).
- **Builds** (`screens/builds/`): biblioteca de builds de criadores, com filtros, favoritas e página de detalhes com os
  links do guia de cada build e o **Seguir**. Ver [builds.md](builds.md).
- **Craft** (`screens/craft/`): a bancada de craft, aba própria desde 02/12/2026 (antes era *Craft (BETA)*, dentro das
  Ferramentas). Os materiais à esquerda, o item no meio com a faixa "na mão", e à direita as abas Chances, Pool e Histórico;
  o gasto embaixo. O item pode vir do jogo, pelo Colar. Ver [craft.md](craft.md).
- **Economia** (`screens/economy/`): preços do poe.ninja em 16 categorias (as duas da liga, Verisium e Forgemarks & Bloodmarks, desde 13/12/2026; as Tábuas, com uma linha por raridade, desde 16/12/2026), em Divine e Exalted, com cotações rápidas, busca,
  ordem por coluna, gráfico de 7 dias, painel de detalhes, conversor e "abrir no poe.ninja". Pede cada categoria uma vez e
  guarda por 30 min; não atualiza sozinha com a aba aberta, só ao voltar a ela com preços de 30 min ou mais, ou no botão
  Atualizar. A hora do rodapé é a da resposta mais antiga do poe.ninja entre os preços carregados. Os favoritos ficam em
  `economia.json`. "Ver liga" mostra outra liga sem mexer na sua (marcada "· a sua"); a última opção, "Mudar a sua liga…",
  abre Configurações → Jogo.
- **Ferramentas** (`screens/tools/`, menu lateral): *Macros* (comandos de chat: criar, editar, ordenar, trocar o ícone e apagar,
  com a prévia do menu; padrão F3 para o menu e F5 para `/hideout`), *Regex* (`screens/tools/regex/`; aba própria do
  cabeçalho até 10/12/2026), *Profit
  Calculator* ("em breve"), *Alarmes* (no alto, o estado do som e do alarme por cima do jogo; o alarme que tocou numa faixa com Repetir e
  Dispensar; o tempo grande, digitado ou na roda do mouse; os salvos começam com um clique; os que correm com o anel do
  tempo que falta e "toca às"; o cronômetro), *Notas* (objetivos com barra de progresso e anotações lado a lado, fixar
  por cima do jogo; o "Nova nota" mostra os modelos, cada um dizendo o que traz), *Trocas* (calculadora de razão com o
  veredito e a régua de −30% a +30%; diário de compras e vendas com o saldo de cada moeda em cartões e as trocas por
  dia). Desenho do canvas "Alarmes, notas e trocas" (11/12/2026). Alarmes, notas e trocas ficam em `ferramentas.json`.
  No fim do menu, **Ajustes** abre Configurações → Ferramentas (o som, o volume e o widget dos alarmes, e as teclas), ou
  Configurações → Regex com a Regex aberta.
  - **Regex:** três vistas no alto do conteúdo, ao lado do menu: *Criar Regex* (tudo à vista em três colunas:
    equipamentos, modificadores e o resumo com a busca pronta, até 250 caracteres por parte; desde 28/12/2026, duas
    pílulas no alto, Equipamentos e **Tábuas**), *Biblioteca* (buscas prontas
    para a campanha) e *Meus RegEx* (o acesso rápido, na ordem do menu F6, e as demais). O **Ajustes** do menu abre
    Configurações → Regex (só favoritas, fechar depois de escolher, lembrar a última, colar na busca do vendedor), e o
    "‹ Voltar para Regex" de lá reabre o item. O "Abrir Regex" do vendedor, na Campanha, leva a *Meus RegEx*. As buscas
    de equipamento só funcionam com o cliente do jogo em inglês.
    - **Tábuas** (`screens/tools/regex/tablets.rs`; regras em `gde-core/src/regex_tools/tablets.rs`, dados em
      `assets/data/tablets.json`): o tipo (um ou vários), a raridade, o mínimo de utilizações, e os modificadores em
      três estados: nada, **quero** (toque no nome, com mínimo no número) e **evito** (no sinal). O "quero" vale como
      todos, qualquer um ou pelo menos 2 (no baú, "pelo menos 2" vale como "qualquer um": a busca do jogo não conta). A
      busca sai no idioma do jogo, cabe nas 250 letras ou diz o que não coube, e vai para Meus RegEx e para o F6.
      **Buscar no site de trade** monta a mesma busca (`map.tablet`, grupos "e", "contagem" e "não", as utilizações em
      `pseudo.pseudo_number_of_uses_remaining`) e abre a página no navegador; a tela avisa do que o site não tem filtro.
- **Preço** (sem aba própria): atalhos Ctrl+Alt+D (fecha sozinho) e Ctrl+D (fica na tela), a janela de preço por cima do jogo e
  os ajustes em Configurações → Preço e trade (a liga, em Configurações → Jogo). Ver [checagem-preco.md](checagem-preco.md).
- **Configurações** (a engrenagem; `screens/settings/`, menu lateral): desde 09/12/2026 (canvas "Configurações —
  reorganização"), **todo ajuste tem uma casa só**, aqui. As abas Campanha, Regex, Mapas, Minha build e Ferramentas não têm mais
  ajuste próprio: no lugar, um botão **Ajustes** (a engrenagem) abre a seção da função com "‹ Voltar para {aba}" no alto
  (o caminho de volta some se o jogador sair por outro lugar); na Economia, "Mudar a sua liga…" no fim da lista "Ver liga"
  leva a Jogo. A busca em cima do menu (Ctrl+F; Esc limpa) acha a linha pelo rótulo ou pela explicação, sem acento, e abre
  a seção dela (o índice está em `settings/search.rs`). O menu tem dois grupos e o Sobre:
  - *O Guia*: **Geral** (idioma da interface e do jogo, tamanho, animações com a prévia, a janela: bandeja e ESC) ·
    **Jogo** (a liga, que vale para a checagem de preço, a Economia, a busca de waystones e a de upgrade; o `Client.txt`,
    com a lista dos achados e um campo para a pasta do jogo ou o caminho do arquivo, que aparece sozinho quando nada é
    achado; o personagem; o título da janela) · **Atalhos** (o único lugar onde as teclas mudam: o modo no Linux, a
    captura de tecla, os conflitos, os avisos de acesso e o comando `--acao` de cada ação; cada grupo leva à seção da
    função) · **Por cima do jogo** (o tamanho de todos os overlays e a lista do que aparece por cima do jogo, com o estado
    de cada um e o caminho até a seção dele).
  - *Por função*: **Campanha** (guia, cronômetro, HUD com a opacidade e o lugar) · **Regex** (o menu rápido) · **Itens e
    waystones** (o popup do item com a omnikey e o popup de waystone) · **PoB2** (a pasta do PoB2, achada sozinha ou
    escolhida à mão, em `pob.pobPath`) · **Preço e trade** (a checagem de preço; a liga só aparece, com o caminho até
    Jogo) · **Ferramentas** (o som, o volume e o widget dos alarmes, que ficam em `ferramentas.json`). Cada uma mostra as
    suas teclas só para ver, com "Mudar em Atalhos ›".
  - **Sobre** (a versão, a busca automática e o cartão do atualizador, que até 09/12/2026 eram a seção Versão; licença,
    segurança e créditos em texto, sem link).
  A config não mudou: as mesmas chaves do `config.json`, nos mesmos lugares; só a tela mudou de lugar.
- **Ajuda** (o (i) do cabeçalho; `screens/help.rs`): a Central de ajuda, um painel por cima do conteúdo. Mostra os atalhos
  **lidos da configuração do jogador** (nunca teclas fixas no código): todos os que as Configurações deixam escolher, nos mesmos
  grupos por função e na mesma ordem (a lista é a mesma, `hotkeys::FIELDS`; até 10/12/2026 era escrita à mão e não tinha os dois
  do PoB2), mais o Geral do ESC. "Desligado" quando a função está desligada, "Não configurado" quando não há tecla, e o card
  da minha build avisa quando ainda não há build seguida. O "Abrir o
  Guia: Segurar ESC" só aparece no modo que lê o teclado; no modo atalho do sistema, cada linha mostra o comando `--acao` e há
  uma explicação no alto. Link "Personalizar atalhos" (abre Configurações → Atalhos) e a versão do app (a do `Cargo.toml`).
  Fecha com ESC, clique fora ou no X. Acima do rodapé, fora da rolagem, fica o suporte (desde 07/12/2026): "Precisa de
  ajuda?", uma frase sobre o projeto e o link "GitHub do projeto ↗", que abre `github.com/Nanow/guia-do-exilado` no
  navegador. É o único endereço do projeto no app (o `PROJECT_PAGE` de `gde-net/src/updater.rs`, o mesmo repositório das
  Releases).
- **O (!) do cabeçalho** só aparece quando há o que resolver: sem acesso ao teclado ou ao envio de tecla, atalho em conflito ou
  recusado, jogo não encontrado. Clicar leva a Configurações → Atalhos.

## Por cima do jogo

Os overlays rodam num processo à parte, pelo `wlr-layer-shell` (`crates/gde-ui/src/overlays/`). No GNOME, que não o tem, vão em
janela comum sempre por cima, pelo X11, sem a região de clique (nunca testado lá).

O desenho de todos segue os canvas do modo design: "Janela de preço — redesenho" (02/12/2026) e "Overlays — redesenho"
(03/12/2026). O que vale para todos: o mesmo cabeçalho (título em versal; a tecla e o X à direita; o cabeçalho inteiro,
menos o X, arrasta o overlay, como a barra de título de uma janela; até 10/12/2026 era uma alça à esquerda), a resposta primeiro, cor de estado só para estado, o que recebe clique com cara de botão, e em tela cheia o aviso no
topo com as teclas à vista.

- **HUD:** no cabeçalho o ato, a área e "Etapa 4 de 182"; a etapa de agora, entre as setas (a de avançar em cobre), com as
  notas, o opcional da área em que o jogador entrou, as recompensas, a dica do vendedor (com a tecla das buscas) e o destino
  em cobre claro; os alarmes numa faixa própria; no rodapé, o cronômetro (pausado, com o motivo), o tempo do ato, o nível com a
  diferença numa pílula da cor do estado e "Ver rota". Arrasto pelo cabeçalho. Em fullscreen sem bordas o clique não chega (o Wine
  prende o ponteiro): o aviso sobe para o topo e diz as teclas de voltar e avançar a etapa, que também aparecem embaixo das
  setas; sem tecla configurada, ele manda escolher em Configurações → Atalhos.
- **Popup de item e de waystone:** outro item, quatro botões (Wiki, PoE2DB, modificadores e Craft of Exile), cada um com o
  site embaixo, e, num equipamento, o grupo "Na sua build" (Comparar no PoB2, Buscar upgrade). Waystone mostra a análise da aba Mapas: o risco numa faixa da cor dele, com quantos modificadores pedem
  atenção; o nome e a pílula do corrompido; os três números; os de atenção um por linha, com a nota (0–4) num selo e o valor;
  os critérios de farm. "Ver todos os modificadores (n)" abre a lista inteira, com os de atenção, e cada linha muda a nota com
  um clique; embaixo, a legenda das notas.
- **Menu de macros** e **menu rápido de regex**, os dois junto ao mouse: o número de cada linha como tecla, e um rodapé com
  todas as teclas que o menu aceita (1–9, ↑↓, Enter, Esc). Aberta uma busca com variações, o título mostra o caminho
  ("RegEx favoritos ›") e a variação escolhida aparece inteira.
- **Janela de preço** e a **prévia do anúncio**.
- **Card do comparador com o PoB2** (o atalho *Comparar no PoB2*, que vem sem tecla, ou o botão do popup): no lugar da
  janela de preço, com o mesmo jeito de fechar. O veredito numa das quatro faixas (Melhora, Troca, Quase igual, Piora),
  com o motivo, o slot onde equipar (o recomendado marcado; a tecla de novo no mesmo item mostra o outro) e os números do
  PoB2 que mudam. Ver [comparador.md](comparador.md).
- **Widgets** de alarme e de notas fixadas, que se arrastam pelo cabeçalho. O alarme tocando vira um bloco na cor de aviso, com
  Dispensar e Repetir; o pausado diz "Pausado". Na nota, o progresso (1/4) fica ao lado do título, e o objetivo feito sai
  riscado.

## Fora da janela

- **Bandeja:** o app abre escondido nela ("Iniciar minimizado na bandeja", ligado de fábrica, em Configurações →
  Geral), e fechar a janela não fecha o Guia. Uma instância só.
- **Atalhos:** dois modos (Configurações → Atalhos). No padrão, cada atalho é registrado no desktop e chama
  `guia-do-exilado --acao <id>`; o app não lê o teclado. No outro, o app lê o teclado (evdev), só com o jogo em foco. As teclas
  da configuração (F3, F5, F6, Ctrl+D...) só chegam ao app no segundo modo, ou depois de registradas no desktop.
- **Segurar ESC abre o Guia** por cima do jogo (Configurações → Geral), só no modo que lê o teclado.
- **Atualizador:** lê as Releases deste repositório; o AppImage e os dois `.exe` do Windows se trocam sozinhos, os outros
  pacotes só avisam. **O aviso de versão nova** (desde 28/12/2026; antes era um texto pequeno na barra de estado) é uma
  **faixa debaixo do cabeçalho**, em todas as abas: a versão, as novidades (o parágrafo das notas no idioma da interface)
  e o botão que cabe agora ("Atualizar agora", o progresso, "Reiniciar agora" ou "Tentar de novo"); quem instalou por
  pacote lê por onde a versão chega, sem botão. O **"Depois"** recolhe a faixa num **selo no cabeçalho**, e ela só abre
  sozinha de novo quando sair outra versão (a versão deixada para depois fica na config, em `updates.dismissedVersion`).
  Com o Guia fechado na bandeja, o **ícone ganha um ponto**, a dica diz a versão e o menu ganha o "Atualizar para a X",
  que abre o Guia com a faixa. Por cima do jogo não aparece nada, e nada é instalado sem o jogador clicar.

## O que o app em Electron tinha e o app em Rust não tem

Decisões do autor de 30/11/2026, salvo onde diz outra data:

- Configurações → Transmissão (OBS) e o espelho das janelas no OBS.
- O selo da live no rodapé.
- Os endereços fixos do autor e do projeto, inclusive a coluna "Precisa de ajuda?" da Central de ajuda (suporte, bugs e
  sugestões, documentação e GitHub). O app não abre nenhum deles. Exceção de 07/12/2026: o GitHub atual do projeto
  (`github.com/Nanow/guia-do-exilado`), que voltou no suporte da Ajuda.
- Os links de perfil dos criadores de build.
- A opção "Desenhar o app sem a placa de vídeo" (decisão de 01/12/2026): o app em Rust desenha sempre com a placa.

## Ver uma tela sem o jogo

- `GDE_USER_DATA=<pasta> GDE_SNAPSHOT_DIR=<pasta> GDE_TAB=<aba> cargo run` abre a aba, salva um PNG e fecha. `<aba>`: `campaign`,
  `maps`, `guides`, `builds`, `craft`, `economy`, `tools` ou `settings` (as ocultas também abrem por aqui; a Regex, com
  `GDE_TAB=tools GDE_TOOLS=regex`). `GDE_SECTION` escolhe a visão (por exemplo `rewards`,
  `perf` na Campanha; `library` ou `saved` na Regex; `search`, `profiles` ou `atlas` nos Mapas; o nome da seção nas
  Configurações, como `general`, `game`, `hotkeys`, `overlays`, `campaign`, `regex`, `items`, `pob`, `price`, `tools` ou `about`, e
  `GDE_FROM` a aba de onde elas foram abertas, para o "‹ Voltar"; o id de um guia nos Guias), `GDE_TOOLS` o item das Ferramentas (`macros`, `regex`, `alarm`,
  `notes`, `trades`...) e `GDE_HELP=1` abre a Ajuda. Use sempre o `GDE_USER_DATA`, para não mexer na config de verdade.
- `cargo run -p gde-ui --example <nome> -- <pasta>` desenha uma parte em PNG, sem janela e sem rede: `hud`, `popups`, `regex`,
  `campanha` (menos a Progressão), `mapas`, `guias` (Guias e Builds), `economia`, `ferramentas`, `craft`, `configuracoes`,
  `preco`, `atualizador` (a faixa, o selo e o cartão do aviso de versão nova, em cada fase). À parte, o
  `cargo run -p gde-ui --example bandeja` põe o ícone na bandeja de verdade com esse aviso, por 60 s.
