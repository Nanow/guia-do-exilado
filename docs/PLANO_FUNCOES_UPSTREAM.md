# Plano: as funções novas do `upstream` (0.8.0 e 0.8.1)

Escrito em 09/12/2026, a pedido. **Feitos:** o bloco U (no `main` pelo PR #67) e, no mesmo dia, A2 e C1 (ramo `cronometro-e-busca-configuracoes`). Em 10/12/2026, a pedido, **B1, B2 e B3**, a "Minha build" da 0.8.2 do `upstream` (ramo `minha-build`, ver o fim do bloco B). O plano diz o que o `upstream` fez depois que este fork saiu, o
que vale trazer para o app em Rust, por onde entra, o que bate nas regras do projeto e o que espera o mantenedor.

## De onde vem

- O `upstream` é o repositório de onde este fork saiu, em 30/11/2026, logo depois da **0.6.0** (commit `5968c5e`). Ele
  seguiu em **Angular + Electron, só Windows**, e lançou a **0.8.0** (07/12/2026) e a **0.8.1** (08/12/2026). Os números
  colidem com os daqui: a 0.8.x deste repositório é o app em Rust, outra coisa.
- Em 07/12/2026 o histórico dele foi **reescrito**: tudo entre a 0.6.0 e a 0.8.0 virou um commit só ("Limpando repo e
  preparando o app pro lançamento da versão 1.0.0"). Os dois repositórios **não têm commit em comum**, então nada entra por
  merge ou cherry-pick: tudo é reescrito em Rust, com o código dele (MIT) como especificação. Ele também apagou quase
  toda a `docs/`.
- Lido em 09/12/2026 no commit `3889790` (a 0.8.1 com o README novo), numa cópia fora do repositório. Nenhum código dele
  foi rodado.
- **Desde 26/12/2026 o `upstream` não é mais MIT.** O último commit sob a MIT é o `305b480`: só se traz coisa dele para
  trás, com crédito no NOTICE. A busca de mapas e as tábuas de 28/12/2026 vieram desse commit.
- **Nenhuma função lê a tela, faz OCR ou lê a memória do jogo.** Procurado por `desktopCapturer`, `getDisplayMedia`,
  `tesseract`, `BitBlt`, `PrintWindow` e `GetPixel`: o único `capturePage` fotografa as janelas do próprio app. O
  ExileLens listado no NOTICE dele vem da PR #2 do comparador ([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md)) e
  não aparece no código.

Tamanho, como nos outros planos: **P** 1 a 3 dias · **M** 4 a 8 · **G** 9 a 15 (estimativa grosseira).

## Em uma tela

| ID | Função | Tamanho | Situação |
| --- | --- | --- | --- |
| U1 | Item Normal: a base pelo nome, na checagem de preço | P | Feito (09/12/2026) |
| U2 | Correções do item copiado no cliente em português | P a M | Feito em parte (09/12/2026) |
| U3 | Mapas: "Buscar no site de trade" também copia a busca regex | P | Feito (09/12/2026) |
| U4 | Craft: pôr um modificador direto da lista | P | Feito (09/12/2026) |
| U5 | Janela de preço: valor longo cortado | P | Feito (09/12/2026) |
| W1 | Windows: o foco volta ao jogo ao fechar o Guia | M | Fase 4; só se confere com o jogo |
| W2 | Windows: segurar o atalho de preço não pode fazer duas checagens | P | Fase 4; conferir antes de mexer |
| W3 | Windows: perceber a troca de janela na hora, sem perder o primeiro aperto | P a M | Fase 4 |
| W4 | Atalhos em teclado não americano (AZERTY) | M | Dá para conferir sem o jogo |
| A1 | Unções (Ferramentas) | P a M | Sem atrito, com um ajuste |
| A2 | Cronômetro reinicia com personagem recriado | P a M | Feito (09/12/2026) |
| A3 | Figura dos itens de recompensa na campanha | P | Depois da 1.0 |
| A4 | Preços no baú (segurar F7) | M | Sem atrito; dados do Exile-UI |
| A5 | Runeshape com preço (Alt+R) | P a M | Esperar a 1.0: a mecânica é da liga 0.5 |
| A6 | Regex e trade das tábuas (tablets) | M a G | **Feito em 28/12/2026**, sem os dados do poe.re |
| A7 | Layouts das áreas (Alt+L) | M | Licença das imagens incerta; campanha muda na 1.0 |
| B1 | Ler a build inteira do PoB2 (gemas, árvores, conjuntos) e o código colado | P a M | Feito (10/12/2026) |
| B2 | "Minha build": seguir uma build com etapas por nível | M | Feito (10/12/2026); decisões tomadas, à espera |
| B3 | Card da build no jogo (Alt+B) e aviso de etapa nova | M | Feito (10/12/2026), com clique no lugar de Q/E |
| B4 | Árvore de passivas por cima do jogo (Alt+T) | M a G | "Acompanhar" o mouse fica de fora no Wayland |
| B5 | Aba PoB2: o que o Upgrader tem a mais, sem login | M a G | Junta com o "ficou para depois" do comparador |
| A8 | Gemas da build com a omnikey numa gema (e nas uncut) | M | Depende de B1 |
| C1 | Busca nas Configurações (Ctrl+F) | M | Feito (09/12/2026) |
| C2 | Ajuda nova, em página | M | Conteúdo reescrito só com o que o app tem |
| C3 | Overlays: tamanho por overlay, tachinha e ESC que fecha | M | Decisão sobre o ESC |
| C4 | HUD em barra horizontal | M | Sem piscar contínuo |
| C5 | Shift+Espaço abre o Guia por cima do jogo | P a M | Risco com a esquiva |
| D1 | Aba Filtro (filtro de itens) | G | Decisões de política |
| — | Guias novos (endgame, filtro, farms, divines) | M | Aba oculta; depois da 1.0; um precisa de permissão |
| — | OBS, Comunidade, links de criadores, ir ao hideout com login… | — | **Fica de fora** (ver abaixo) |

---

## Bloco U: correções que valem já

Pequenas, sem decisão e sem relação com a 1.0. Cada uma com teste no `gde-core`.

**Feito em 09/12/2026** (no `main` pelo PR #67; nada usado no jogo):

- **U1** só no item Normal identificado, que tem a linha do nome e nenhuma de base; o não identificado continua como
  estava. O "Exceptional" vem do `upstream` e não foi conferido no jogo.
- **U2**: "Item Rompido", as marcas em inglês dentro do cliente em português, "Resta(m) N utilização(ões)" e a base do
  item mágico (a base mais longa do dicionário que aparece em palavras inteiras no nome). "Item Rompido" vem do
  `upstream`, sem conferir no PoE2DB. Ficaram de fora: a contagem de linhas não traduzidas (o comparador já avisa as
  linhas que o PoB2 não leu, `pob.card.unread`) e os rótulos extras de DPS (o app não os traduz de propósito: a janela
  calcula o DPS dela).
- **U3**: a regex vazia ou acima de 250 caracteres não é copiada; o site abre do mesmo jeito.
- **U4**: o "+" fica em cada tier aberto da aba Pool (Base). Não gasta moeda e entra no histórico como "Posto à mão".
- **U5**: na captura, o "12.500" encostava no ponto de presença. A coluna do número agora cresce com o preço mais longo
  da lista (no mínimo a largura de antes). A cena `precos-longos` do exemplo `preco` mostra o caso.

**U1. Item Normal na checagem de preço.** O `upstream` passou a tirar a base do nome do item Normal (sem o "Superior" e o
"Exceptional"), e a busca voltou a achar anúncios daquela base. Aqui, `crates/gde-core/src/item/mod.rs` só preenche a base
de item **mágico** (`magic_base`, conferido); no Normal ela fica vazia, e a busca cai para categoria e raridade: acha
anúncios, mas de qualquer base. O teste de `gde-core/src/price/mod.rs` não confere a base.

**U2. Cliente em português** (`crates/gde-core/src/item/lang.rs`). O `item::lang` daqui já está à frente em parte ("Dano de
Caos", "Sem Identificação", o sinal invertido do `-#`, o caminho de volta). Falta, do `renderer/src/parser/item-lang.ts`
dele: "Item Rompido" → "Fractured Item"; as marcas em inglês dentro do cliente em português, como `(rune)` (o padrão
daqui só aceita as palavras em português); "Resta(m) N utilizações" → "N uses remaining"; a base de item mágico em
português; a contagem de linhas não traduzidas (para o comparador avisar quando o item não foi lido inteiro); os rótulos
extras de DPS. **Conferir cada frase no PoE2DB** antes de escrever (REGRAS, seção 8).

**U3. Copiar a busca ao abrir o trade dos Mapas.** O `upstream` copia a regex da waystone quando o jogador abre a busca
no site (`trade-regex-copy.ts`) e mostra um aviso por 10 s. Aqui o `map_trade` (`crates/gde-ui/src/app/trade.rs`) só abre o
site. Só escreve na área de transferência: sem atrito.

**U4. Craft: modificador direto da lista.** O botão "+" na lista de modificadores (`addManual`) põe o modificador no
item, com as travas do jogo: item corrompido, família repetida e nível de item baixo; sobe de mágico para raro quando
precisa. Entra em `crates/gde-core/src/craft/bench.rs` e numa `Message` de `screens/craft/pool.rs`.

**U5. Preço cortado.** Na janela de preço, o número tem largura fixa (`crates/gde-ui/src/overlays/price.rs`); valor com 4
caracteres ou mais pode quebrar a linha. Conferir em captura (`cargo run -p gde-ui --example preco`) com preços longos
antes de mexer.

Já resolvido aqui ou não se aplica: a classe Luvas no Craft (já existe, com mais classes), as moedas do mesmo tamanho (só
CSS dele), a rolagem separada nas colunas da Regex e da Economia (já existe), o nível no HUD (já existe), a janela de
preço "mais larga" (ele corrigiu um estreitamento que ele mesmo fez; aqui continua a largura da 0.6.0) e o ESC que
mandava o foco para a barra de tarefas (defeito do Electron: os overlays daqui nunca pegam o foco).

## Bloco W: o que o Windows do `upstream` ensina (Fase 4)

Os quatro entram na Fase 4 do [MIGRACAO_RUST.md](MIGRACAO_RUST.md). **Nenhum foi reproduzido aqui ainda:** a causa vem do
código dele, e o app em Rust só parece ter o mesmo defeito.

**W1. O foco volta ao jogo ao fechar o Guia.** O defeito dele: escondia a janela e só 80 ms depois pedia o
`SetForegroundWindow`, que o Windows recusa a um programa em segundo plano. A correção: devolver o foco **antes** de
esconder, com o Guia ainda na frente; sem o jogo guardado, achar a primeira janela visível abaixo do Guia, pulando as
"sempre por cima"; repetir aos 80 e aos 250 ms. Aqui, o `hide()` de `crates/gde-ui/src/app/main_window.rs` fecha a janela sem
devolver o foco (conferido). Entra no `gde-win32` (ordem das janelas) e em `gde-platform/src/windows/focus.rs`, chamado
pelo `machine.rs`. Só se confere com o jogo.

**W2. Segurar o atalho de preço.** O `MOD_NOREPEAT` do `RegisterHotKey` já evita a repetição simples. Mas a checagem de
preço solta a letra de mentira para copiar o item (`windows/keyboard.rs`, `price_steps`), e a repetição seguinte da tecla
ainda segurada pode contar como aperto novo. A correção dele: travar a combinação até o `GetAsyncKeyState` mostrar a
tecla solta, mais o atraso de repetição do Windows (`SPI_GETKEYBOARDDELAY`) + 80 ms. **Conferir no jogo, segurando o
atalho, antes de mexer.** No Linux não acontece: a repetição chega marcada e é ignorada.

**W3. A troca de janela na hora.** O `upstream` passou a ouvir o `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`. Aqui os
atalhos conferem o foco a cada 250 ms (`windows/hotkeys.rs`) e perdem o primeiro aperto logo depois de voltar ao jogo.
O gancho vai para o `gde-win32` (é `unsafe`).

**W4. Teclado não americano.** No AZERTY, a fileira dos números digita `& é " '`. O `upstream` grava as letras pela tecla
do layout e os números, o teclado numérico, as setas e o espaço pela posição física. Aqui, a captura usa a tecla do
layout (`screens/settings`), e `&` vira tecla não suportada (`gde-core/src/hotkeys.rs`). **No Linux é pior:** o evdev usa
a posição física americana, então o "A" gravado num AZERTY vigiaria a tecla do Q. A correção pede capturar também a
tecla física (o iced entrega as duas) sem mudar o formato do `config.json`, que é dividido com a 0.6.0. Dá para conferir
sem o jogo, trocando o layout do teclado.

## Bloco A: funções novas sem atrito com as regras

**A1. Unções** (Ferramentas). Lista os notáveis que dá para ungir com as emoções que o jogador tem, com a opção de contar
a troca de 3 emoções por uma acima, e filtro por palavra. No `upstream`:
- **As receitas** vêm do `TreeData/<versão>/tree.json` do PoB2 instalado (os nós com `recipe`). Nada embutido. Aqui,
  pelo `pob_paths` do `gde-platform`; a leitura do JSON e a conta no `gde-core` (`anoints`).
- **As emoções do jogador:** digitadas, ou pela omnikey numa pilha (o "Stack Size" do item copiado; o `item::lang` já lê).
- **O "custo"** não é preço: é um peso. Dá para pôr o preço do poe.ninja depois, se ele listar as emoções.
- **Ajuste:** no `upstream`, o clique na janela do app **puxa o foco para o jogo** e manda Ctrl+F e Ctrl+V. Aqui tecla só
  vai ao jogo com ele já em foco. Opções: só copiar a busca (o jogador cola), ou mandar a busca para o menu rápido de
  regex, que já faz isso por cima do jogo.

**A2. Cronômetro com personagem recriado.** Regras puras do `upstream` (`timer-reset.ts`, 41 linhas), com um dono da run
(o nome do personagem): nível 1 ou 2 com a run já velha reinicia; nome novo numa run recém-começada só troca o dono; até 10
min já jogados são aproveitados. Aqui o `gde-core/src/timer.rs` só começa com o cronômetro parado e não guarda dono; o
nome já vem do `Client.txt` (`log_watcher.rs`). Só se confere recriando um personagem (e jogando em grupo).

**Feito em 09/12/2026** (sem uso no jogo): `restart_decision` e `seed_seconds` em `gde-core/src/timer.rs`, com os
casos do `upstream` num teste. A run guarda o dono no campo `character` do `state.json`, o mesmo nome do `upstream` (o app
em Electron não o conhece e, se regravar o arquivo, a run só perde o dono). O nível 2 é tarde a partir de 10 min de jogo, e
a volta à primeira área conta só vindo de fora do Ato 1 e de fora de um esconderijo, como lá. A run interrompida vai para
o histórico (que não vira recorde: os recordes só olham as runs terminadas).

**A3. Figura dos itens de recompensa na campanha.** 47 figuras do PoE2DB no `upstream`. Aqui entra pelo `gde-importar
figuras`, com o crédito que o NOTICE já tem para essas figuras. **Depois da 1.0**: as recompensas mudam com os Atos 5 e
6.

**A4. Preços no baú** (segurar F7). O preço do poe.ninja em cima de cada espaço fixo das abas especiais (moedas,
fragmentos, essências, delirium, ritual, breach…). **Não sabe o que está no baú:** é uma tabela fixa de posições do
Exile-UI (MIT, `stash-tabs.json`), escalada pela área interna da janela do jogo; o preço aparece em todo espaço, com item
ou não. O jogador escolhe a aba e corrige um deslocamento.
- Já existe: o poe.ninja com todas essas abas (`gde-net/src/trade.rs`), o clique atravessando o overlay, o importador do
  Exile-UI (`gde-importar/src/exileui.rs`).
- Novo: `gde-core::stash_layout`, o overlay `overlays/stash.rs`, a área interna da janela do jogo.
- **"Segurar" pede a tecla solta:** no Windows, o `RegisterHotKey` não avisa; precisa do `GetAsyncKeyState`. No Linux, o
  evdev avisa; o modo "atalho do sistema" não.
- **Fica de fora:** acompanhar sozinho a aba clicada no jogo (o `upstream` vigia o botão do mouse a cada 15 ms). Não dá
  no Wayland e não é preciso: o jogador escolhe a aba na faixa do overlay.
- Depois da 1.0, conferir se as abas mudaram.

**A5. Runeshape com preço** (Alt+R). As "runas" do `upstream` são o **Runeshape** da liga Runes of Aldur: um painel onde o
jogador digita as recompensas oferecidas, compara até 8 e vê a mais cara. Recompensas do PoE2DB
(`Runeshape_Combinations`), preços do poe.ninja. **Esperar a 1.0:** a mecânica é da liga da 0.5. Se ficar, escolher as
recompensas por clique numa lista (um campo de texto num overlay que não pega o foco é difícil aqui) e as figuras
embutidas (o `upstream` pede ao `web.poecdn.com`, host que não está na lista).

**A6. Regex e trade das tábuas** (tablets). O app daqui não tem nem um nem outro. A busca do site (categoria
`map.tablet`, grupos e/contagem/não) tem especificação no `scripts/test-tablet-trade.mjs` dele. Entra em
`gde-core/src/maps/mod.rs` (ou um módulo novo) e em `screens/regex`. **Os dados não podem vir do poe.re:** o `upstream`
completa a regex de tábuas, relíquias, joias, frascos e charms com o JSON do poe.re, que é **AGPL-3.0** (conferido no
GitHub em 09/12/2026). Refazer do PoE2DB. Depois da 1.0.
**Feito em 28/12/2026**, a pedido, junto com a busca de mapas refeita e a tábua na checagem de preço: as regras em
`gde-core/src/regex_tools/tablets.rs` e `gde-core/src/price/tablet.rs`, a tela em `screens/tools/regex/tablets.rs`. Só
as tábuas; relíquias, joias, frascos e charms continuam de fora. O `tablet.json` dele vem do PoE2DB, mas dez pontos
eram completados com o poe.re (o singular de nove linhas e a linha da raridade dos monstros da Expedition): esses foram
refeitos pela lista oficial do site de trade, e nada do poe.re entrou (`NOTICE.md`).

**A7. Layouts das áreas** (Alt+L). O desenho das variantes do mapa da área atual por cima do jogo (a área vem do
`Client.txt`; a variante, o jogador escolhe numa árvore). No `upstream`: 301 SVG de 61 áreas (atos 1 a 4), 5,8 MB,
vetorizados das imagens "zones 2" do Exile-UI. **Duas travas:**
- **Licença incerta:** o Exile-UI é MIT, mas o README dele não diz quem fez as imagens de layout, que reproduzem o
  minimapa do jogo. Antes de trazer, perguntar ao Lailloken ou ter crédito claro.
- **A campanha muda na 1.0** (Interlúdios saem, Atos 5 e 6 entram): os desenhos dos atos novos não existem.

## Bloco B: "Minha build", a árvore e o Upgrader

**B1. Ler a build inteira.** Hoje o `gde-core/src/pob/mod.rs` lê o resumo e o conjunto de itens ativo. Falta: os conjuntos de
gemas (`SkillSet`, com os grupos desligados), as árvores (`Spec`) e todos os conjuntos de itens; e o código colado do
PoB2 (base64 de URL com zlib). O `flate2` e o `base64` já estão no `Cargo.lock` como dependências indiretas (MIT e
Apache-2.0); passariam a diretas. É a base de B2 a B5 e de A8.

**B2. Seguir uma build.** O jogador escolhe uma build e o Guia divide em etapas pelos títulos dos conjuntos ("Level 15-28",
"Ato 2", "59+", em PT e EN), mostra a etapa do nível atual (o `LevelUp` do `Client.txt` já existe), deixa pular etapa e
ajustar o nível de cada uma. Grupos desligados no PoB2 não contam como gemas novas. Regras no `gde-core` (um
`pob_follow`), com as fixtures do `upstream` como especificação.
- **De onde vem a build:** começar pelas builds da pasta do PoB2 (como a aba PoB2) e pelo código colado, **sem rede**.
- **Por link**, o `upstream` aceita pobb.in, poe.ninja (`/pob/raw`), poe2db, pastebin, rentry, maxroll e mobalytics:
  cada host é uma decisão (lista fechada do `gde-net`, PRIVACIDADE.md). O PLANO_COMPARADOR já tem o "`pobb.in`
  (decidir)".
- **Decisão de desenho:** no `upstream`, a build seguida e a do Upgrader são a mesma. Aqui, a sugestão é a mesma coisa:
  uma build ativa, a da aba PoB2.

**B3. O card da build no jogo** (Alt+B) e o aviso de etapa nova. O card mostra a etapa atual: gemas, equipamento com
figura (`assets/icons/` já cobre) e a árvore pequena. O aviso aparece no topo do jogo ao subir de nível e entrar numa
etapa nova, com as gemas novas e as que saíram: um acontecimento, que toca uma vez e some. **Ajuste:** no `upstream`, Q e
E trocam a etapa enquanto o mouse está no card, e a tecla **também chega ao jogo** (dispara a habilidade). Aqui, trocar
por clique. O `overlays/pob_card.rs` serve de molde. O Alt+B está livre.

**B4. A árvore por cima do jogo** (Alt+T). Desenha só os nós da build sobre a árvore do jogo: novo, mantido e removido
(no `upstream`, laranja, azul e vermelho tracejado). "Novo" é em relação à árvore anterior da mesma build, não ao
personagem: **nada vem do jogo**. A geometria sai do `tree.json` do PoB2 instalado (as contas de órbita e arco do PoB2),
num `gde-core::passive_tree` puro, e o desenho num `canvas` do iced (`overlays/tree.rs`), com o clique atravessando
menos na barra. O jogador alinha à mão.
- **Fica de fora:** o "acompanhar", que segue o arrasto da árvore do jogo vigiando o mouse globalmente (não dá no
  Wayland), e as teclas Q, E, `=` e `−` lidas enquanto chegam ao jogo (viram botões).
- A escala (altura do jogo ÷ 10.000) e a versão do `tree.json` × patch só se conferem com o jogo.

**B5. O que o Upgrader tem a mais** (para a aba PoB2, sem login). Contexto Mapa ou Chefe (inimigo nível 82 ou 84); escolher
o conjunto de itens, a árvore e o loadout; colar um link do site de trade e testar cada anúncio; na tela, os
modificadores obrigatórios e proibidos (o `pob/upgrade.rs` já tem), corrompidos, espelhados, runas e unção; a ordem do
site; copiar a mensagem para o vendedor; mais números (FullDPS, sangramento, ignição, veneno, regeneração, roubo de
vida). Junta com o "Ficou para depois" do [PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md) e segue por lá. **Decidir**
se o comparar ganha tecla padrão (no `upstream`, Ctrl+Shift+C; aqui vem sem).

**Feito em 10/12/2026 (B1 a B3, ramo `minha-build`)**, a pedido do mantenedor ("quero adicionar overlay de build igual ao
que ele implementou"), lido no `upstream` 0.8.2 (09/12/2026). Nada usado no jogo. Como funciona e onde está:
[funcionalidades/minha-build.md](funcionalidades/minha-build.md). As decisões, tomadas na migração e à espera do
mantenedor:

- **Hosts por link:** os sites de código do PoB2 (pobb.in, poe.ninja `/pob/`, poe2db, pastebin, rentry, maxroll) e o
  planner do Maxroll (`planners.maxroll.gg`; de um guia, a página dele primeiro, para achar o planner), numa lista
  fechada própria (`gde_net::pob_code`), só no clique. Mobalytics e a build do personagem no poe.ninja ficam de fora (ver
  "Fica de fora"; o pedido ao Mobalytics dá 403 da proteção contra robôs, conferido em 10/12/2026). Voltar ao "sem rede" =
  esvaziar a lista.
- **Uma build só:** seguir uma build da pasta do PoB2 também a escolhe no comparador (`pob.buildPath`).
- Q e E viraram clique nas setas do card; o arquivo do PoB2 é lido de novo ao abrir a aba ou o card (o `upstream` vigia o
  arquivo); o card e o aviso só aparecem com o jogo ou o Guia na frente.
- **Abas, como no `upstream`:** "Minha build" é aba própria, logo antes de Builds, que voltou ao cabeçalho só com o
  catálogo. A tela segue a do `upstream` (cabeçalho com a arte, blocos das etapas, gemas e boneco do equipamento lado a
  lado, "Como seguir uma build" ao lado), com o design do Guia. Guias continua oculta.
- **"Seguir" no catálogo** (cartão e página), para a build cujo guia o Guia sabe ler (hoje, a do Maxroll); a build do
  Maxroll ganha **Atualizar**, que guarda o nível e o "pular" de cada etapa.
- Ficaram para depois: a árvore desenhada na aba (pedido do mantenedor, 10/12/2026; no lugar, os pontos da etapa), B4 (a
  árvore no jogo), A8 (as gemas na omnikey), a árvore pequena no card e o Mobalytics.

**A8. Gemas da build com a omnikey.** Numa gema, os grupos da build em que ela está; numa gema uncut, as gemas da build
daquele tipo (skill, support, spirit), com a figura. O clique cola a busca na janela de lapidação (Ctrl+F e Ctrl+V, a
mesma ação que o menu rápido de regex já manda por cima do jogo). O `assets/data/gems.json` já tem os tipos; os
ícones das gemas já vêm do PoE2DB (falta conferir as lacunas pelo `gde-importar`); os nomes das gemas em português não
estão no `names-pt.json`. Depende de B1.

## Bloco C: interface

**C1. Busca nas Configurações** (Ctrl+F). Sem DOM no iced, a busca pede um índice explícito: seção, grupo e chave do
rótulo de cada linha, filtrando sem acento. **Sem reorganizar as seções:** o `upstream` levou os Ajustes de Campanha e de
Regex para dentro das Configurações, o contrário da regra daqui ("cada aba guarda os próprios ajustes", REGRAS, seção
8), e juntou Suporte/doação, Comunidade e OBS, que estão fora.

**Feito em 09/12/2026** (sem uso no jogo): o índice em `gde-ui/src/screens/settings/search.rs` (seção, grupo, rótulo e
explicação de cada linha, pelas chaves do dicionário; os atalhos vêm da lista do `gde-core`). O campo fica em cima do menu
lateral; com palavras, o lugar da seção mostra os resultados, e o clique abre a seção da linha. Procura no idioma da
interface, sem maiúscula nem acento, com todas as palavras; o rótulo que acha vem antes da explicação. Ctrl+F leva o cursor
ao campo; Esc limpa. Um teste cobra que toda chave do índice existe nos dois idiomas e que toda seção tem o que achar;
**linha nova numa seção precisa entrar no índice** (a busca não vê a tela).

**C2. Ajuda nova.** Uma página com seções, menu lateral, busca, perguntas frequentes e botões "Abrir X", no lugar do
painel de atalhos de hoje (`screens/help.rs`). O conteúdo do `upstream` não serve como está: descreve abas que não
existem aqui, leva ao Discord e à documentação antiga (fora do escopo) e as demonstrações usam o personagem e o filtro
do autor dele. Reescrever só com o que o app tem, nos dois idiomas. Incluir o atalho do comparar, que já existe e não
aparece na Ajuda.

**C3. Overlays: tamanho, tachinha e ESC.** No `upstream`, cada overlay tem tamanho próprio (60% a 200%), abre um por vez,
e o ESC fecha os que não estão presos (sem nenhum aberto, o ESC vai ao jogo). Aqui o zoom é um só e o ESC vai **sempre**
ao jogo (decisão da Fase 4). **Decidir o ESC:** no Linux o evdev não segura a tecla, então fechar um overlay com ESC
também abriria o menu do jogo. O tamanho por overlay pode entrar sem o ESC.

**C4. HUD em barra horizontal** (opcional). Nova forma do HUD em `overlays/hud.rs`; a trava na tela já existe
(`hud_fit`). Sem o alarme piscando sem parar do `upstream`: por cima do jogo só acontecimento.

**C5. Shift+Espaço abre o Guia por cima do jogo.** No PoE2 o Espaço é a esquiva: quem esquiva segurando Shift abriria o
Guia. Se entrar, como atalho configurável e desligado por padrão. O "modo por cima do jogo" (sempre no topo, ESC fecha,
foco devolvido) não existe aqui; o ESC segurado já abre o Guia.

## Bloco D: o Filtro de itens

**D1. Aba Filtro.** O jogador escolhe um dos filtros online que segue e muda tiers, bases, cores, sons e Mostrar/Esconder.
"Aplicar" grava uma cópia com as mudanças, e as mudanças voltam quando o filtro online muda de versão, porque se prendem às
marcas `$type->X $tier->Y` do NeverSink/FilterBlade, não à linha. É a maior e a mais delicada.
- **O filtro não é baixado pelo app:** vem dos arquivos que o jogo baixa em `Documents/My Games/Path of Exile 2/OnlineFilters`.
  No Linux, essa pasta fica dentro do prefixo do Proton; o `poe_paths` não conhece nenhuma das duas.
- **Grava na pasta de documentos do jogo** (`GuiaDoExilado.filter`, com cópias de segurança). O POLITICAS_GGG diz hoje
  que "nada é gravado na pasta do jogo": é a pasta onde o jogador põe filtros, não a da instalação, mas pede decisão e
  revisão do POLITICAS_GGG e da SEGURANCA.
- **"Aplica com um clique":** no `upstream`, o clique no app puxa o foco para o jogo e manda `/itemfilter GuiaDoExilado`
  pelo chat. Aqui não (tecla só com o jogo já em foco). Opções: o jogador escolhe o filtro nas opções do jogo; ou uma
  macro no menu de macros, que ele dispara dentro do jogo.
- **Os sons:** escolher o som de cada tier é só escrever o `PlayAlertSound` no filtro; quem toca é o jogo. O botão
  "ouvir" do `upstream` decodifica o banco de sons do jogo pela `fmod.dll` do próprio jogo: **fica de fora** (DLL
  proprietária, `unsafe`, mexer em arquivo do jogo). Sem prévia, ou com prévia só dos sons do jogador (WAV já toca
  aqui; MP3/OGG pede dependência de licença conferida).
- **O difícil:** o leitor tem de devolver o arquivo idêntico, byte a byte, e reaplicar as mudanças em cada versão nova.
  Especificação no `scripts/test-lootfilter.mjs` dele (508 linhas).
- Onde entra: `gde-core::lootfilter` (ler, mudar, gravar, reaplicar), as pastas no `gde-platform`, a aba
  `screens/lootfilter`.

## Guias novos

A aba Guias está **oculta** desde 02/12/2026. O `upstream` trouxe 8 guias (pt e en): `endgame-primeiros-passos`,
`filtro-de-itens`, `farm-abyss`, `farm-boss-rush-lineages`, `farm-breach`, `farm-delirium`, `farm-expedition` e
`divines-comeco-da-liga`.
- **Tudo foi escrito para a 0.5**, com pontos "a confirmar" nas notas; as regex só em inglês, nunca testadas no jogo.
  Esperar a 1.0 e revisar.
- O guia de divines é o resumo de um vídeo do ChibaTTV, **escrito em primeira pessoa como se fosse ele**, e a capa parece
  a miniatura do vídeo (conferido). Não há permissão registrada. Pela regra do NOTICE (texto próprio ou permissão
  explícita), só entra com permissão escrita dele.
- O "quem fez cada guia" do `upstream` leva botões de YouTube, Twitch, Mobalytics e Maxroll: fora do escopo. Só o nome
  pode entrar.
- O modelo daqui (`gde-core/src/guides/`) não tem `creator` e `about`, nem os blocos `h`, `goto` e `video`. O
  `filtro-de-itens` descreve a aba Filtro, e os farms apontam para a regex de tábuas: dependem de D1 e A6.

## Fica de fora

| O quê | Por quê |
| --- | --- |
| OBS refeito, Comunidade/parceiros, Suporte/doação, links de perfil dos criadores | Fora do escopo (decisões de 30/11/2026) |
| "Ir até o hideout" pelo site e a busca de upgrades com login | Exigem o cookie `POESESSID` (login no site, guardado 90 dias). O app daqui não tem login nem cookie (POLITICAS_GGG, PRIVACIDADE) |
| Build do personagem no poe.ninja e no Mobalytics | Janela de navegador oculta para passar pelo Cloudflare e pelo depurador do Chromium: contorna a proteção contra robôs e pede um navegador embutido |
| Ouvir os sons do jogo no Filtro | Carrega a `fmod.dll` do jogo e decodifica o banco de sons dele |
| Teclas lidas enquanto chegam ao jogo (Q/E no card, na árvore e nas gemas) | Uma tecla vira duas ações; trocar por clique |
| Clique no app que puxa o foco para o jogo e manda tecla (Filtro, Unções) | Tecla só vai ao jogo com ele já em foco |
| Acompanhar o mouse globalmente (árvore, baú) | Não dá no Wayland; o jogador escolhe à mão |
| Dados do poe.re | AGPL-3.0 |

## Decisões que esperam o mantenedor

1. **A ordem.** A sugestão está abaixo: as correções (U, W) já; o resto depois da 1.0 (11/12/2026), como decidido em
   07/12/2026 para o que depende do jogo.
2. **Hosts para importar build por link** (B2): nenhum, só o pobb.in, ou mais? *Em 10/12/2026, na migração: os seis
   sites de código do PoB2 (ver o bloco B); confirmar.*
3. **Uma build ativa só**, a da aba PoB2, para seguir e para comparar (B2)? *Em 10/12/2026: sim, a da pasta do PoB2
   seguida vira a do comparador; confirmar.*
4. **Filtro** (D1): gravar na pasta de documentos do jogo? Como o jogador aplica?
5. **ESC fechando overlays** (C3), sabendo que no Linux ele também chega ao jogo.
6. **Tecla padrão do comparar** (B5): Ctrl+Shift+C, como no `upstream`?
7. **Layouts** (A7): perguntar ao Lailloken sobre as imagens?
8. **Guias** (seção acima): voltar a aba depois da 1.0 com os guias revisados? Pedir permissão ao ChibaTTV?

## Ordem sugerida

| Fase | O quê | Quando |
| --- | --- | --- |
| F1 | U1 a U5 (cada um pequeno, um PR só) | Feito em 09/12/2026 (PR #67) |
| F2 | W2 e W3 agora; W1 e W4 com o Windows e o jogo | Já, na Fase 4 |
| F3 | B1, B2, B3 e A8: "Minha build" sem rede | B1 a B3 feitos em 10/12/2026, a pedido, antes da 1.0 (com links); A8 depois |
| F4 | A1 Unções e A3 figuras da campanha (o A2 foi adiantado: feito em 09/12/2026) | Depois da 1.0 |
| F5 | B4 árvore e B5 extras do comparador | Depois de F3 |
| F6 | C2 Ajuda (o C1 foi feito em 09/12/2026) | Depois das funções novas |
| F7 | A4 baú, A5 Runeshape, A6 tábuas, A7 layouts, C3 a C5, D1 Filtro, guias | Cada um depois da sua decisão |

Cada fase termina como as outras: testes e clippy do que mudou, captura nos dois idiomas, o STATUS e o
TESTES_PENDENTES atualizados, e o crédito ao `upstream` (MIT) no NOTICE quando a regra ou os dados vierem dele.
