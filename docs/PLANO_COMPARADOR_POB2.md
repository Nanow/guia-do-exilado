# Plano: comparador de itens e busca de upgrades com o Path of Building 2

Escrito em 03/12/2026, a pedido. **Começado em 04/12/2026:** a C1 (a prova) e a maior parte da C2: a aba Ferramentas →
PoB2 (Alpha) e o motor (crate `gde-pob`, processo `--pob`), que ainda não tem tela. Ver "Andamento", logo abaixo da tabela
das fases.

**O que se quer:** com a build do jogador no Path of Building 2 (PoB2),

1. **checar se um item melhora a build**, com uma tecla em cima do item, dentro do jogo;
2. **encontrar itens melhores** no site de trade, simulando cada anúncio na build;
3. as **melhorias de qualidade** que vêm junto: perfis de build que recarregam sozinhos, troca de conjunto de itens, árvore e
   loadout, comparação em cada slot possível, testar um item colado.

**De onde vem a ideia:** a **PR #2 do `upstream`** (o repositório de onde este fork saiu; o endereço está no
`git remote -v`), de um colaborador de fora (`nathanmds20` no GitHub). Ela está aberta, sem merge, e em 03/12/2026 o dono do
`upstream` pediu que fosse refeita do zero. Como ela pode sumir a qualquer momento, a **Parte 1** registra o que ela faz com
detalhe suficiente para reimplementar sem ela, e o **Apêndice A** guarda os textos da tela dela, nos dois idiomas. A
**Parte 2** é o plano para o app em Rust, com as possibilidades de implementação.

Uma cópia do diff, da descrição e dos comentários da PR foi guardada fora do repositório (o diff tem SHA-256
`98d52c1f…c5ac9`). As fases daqui se chamam **C1 a C6** para não se confundir com as Fases 1 a 4 do
[plano da migração](MIGRACAO_RUST.md). É função nova, não paridade com a 0.6.0; o README a lista em "Próximos passos".

---

## Em uma tela

- **A PR** roda o PoB2 por um programa em Python (o ExileLens, MIT) que carrega o `lua51.dll` da instalação do PoB2: **só
  funciona no Windows**, e só com o jogo em inglês. Não dá para trazer o código dela.
- **O caminho aqui:** o Guia roda o código Lua do **próprio PoB2** em Rust (`mlua` + LuaJIT), num processo à parte que só
  abre quando o jogador usa a função. A camada que faz o PoB2 rodar em Rust vem do
  [Rusty Path of Building](https://github.com/meehl/rusty-path-of-building) (MIT), que já roda o PoB2 no Linux e é o "Path
  of Building" do Flathub.
- **Comparar** é a mesma conta do tooltip do PoB2. **Escolher o que buscar** também sai do PoB2: o gerador de busca
  dele, pilotado sem tela, ou a mesma conta refeita, como a PR fez (decidido na C1). **Buscar no trade** fica com o `gde-net`, que já busca no site público com os limites. **Telas e melhorias** são do Guia.
- **Item copiado em português funciona:** o `item/lang.rs`, que a checagem de preço já usa, traduz o item antes.
- **Sem login, sem Python, sem espelho no OBS.**

| Fase | O quê | Tamanho | Depende de |
| --- | --- | --- | --- |
| C1 | Prova: o PoB2 rodando dentro do Rust, com o código do Rusty PoB | P a M | — |
| C2 | O motor no app: crate `gde-pob` e o processo `--pob` | M | C1 |
| C3 | Design: as telas no canvas, adaptadas ao app | P a M | nada (pode andar junto com C1 e C2) |
| C4 | O comparador: a tela e o card no jogo | M | C2 e C3 |
| C5 | A busca de upgrades no trade | M a G | C4 |
| C6 | Conferir no jogo, documentar e creditar | P | C4 e C5 |

Tamanho, como no plano da migração: **P** 1 a 3 dias · **M** 4 a 8 · **G** 9 a 15 (estimativa grosseira).

## Andamento

**04/12/2026 — o "modo ponte" (decisão do mantenedor):** o Guia não traz o PoB2 nem o baixa; usa o que o jogador
instalou (o código Lua e as builds salvas) e só desenha as telas. O PoB2 não tem porta, API nem modo sem janela oficial
(o `LaunchServer.lua` dele só recebe a volta do login por 30 s), então "usar" é rodar o código Lua dele num processo do
Guia. Primeiro só no Linux, deixando o Windows pronto para compilar (sem rodar no Wine).

**C1, as duas sondas** (fora do repositório, em `poc-rust/`), com o PoB2 0.23.1 do Flatpak do Rusty PoB (0.3.5) e uma build
de lacaios real:

| | `luajit` que vem no Flatpak (`flatpak run --command=luajit`) | `mlua` 0.12 com LuaJIT `vendored`, modo seguro |
| --- | --- | --- |
| Subir o PoB2 + carregar a build | 2,4 s | 2,5 s |
| Comparar um item (a conta do tooltip) | 0,01 s | 0,01 s |
| Memória | ~350 MB | ~357 MB |

Os números da build e o antes/depois de um capacete de teste saíram **iguais** nos dois e iguais aos que o PoB2 gravou no
`.xml`. O modo seguro do `mlua` basta (o PoB2 só pede o `jit`; o `ffi` aparece só no `lua/sha2.lua`, que funciona sem ele).
Remendos que a ponte precisa, nos dois: tirar a linha `#@` do começo dos arquivos (o LuaJIT novo não aceita),
`package.path` com `lua/`, um `lua-utf8` mínimo (o Flatpak não traz o módulo em C; o PoB2 só usa `reverse`, `gsub`,
`find` e `sub`) e `arg = {}`. O motor só grava arquivo ao fechar (`Settings.xml`) e às vezes `Data/ModCache.lua`: a sonda
do `mlua` rodou direto na pasta do Flatpak com uma trava que recusa toda escrita, e nenhum arquivo mudou.

**Diferenças entre as instalações:** o código Lua e o formato da build são os mesmos em todas. O `luajit` separado só vem
no Flatpak, por escolha de quem empacota no Flathub (o LuaJIT é uma peça à parte do manifesto), sem promessa de continuar.
O Rusty PoB comum, o PoB2 oficial (Windows, Wine, portátil) e o `git clone` não trazem `luajit` utilizável. As builds
podem estar em outra pasta (a opção "Build save path" do PoB2, gravada só no `Settings.xml`, que o Guia não lê). **Por isso
o caminho único é o `mlua` (opção A)**, no Linux e no Windows; o `luajit` do Flatpak fica como referência de teste.

**C2, primeiro pedaço (04/12/2026, sem teste no jogo):**

- `gde-core/src/pob/mod.rs`: o resumo da build salva (classe, ascendência, nível, os `PlayerStat` e `MinionStat`, o DPS do
  personagem e o dos lacaios), a versão do `manifest.xml` e o número com o milhar da interface. XML pelo `roxmltree` 0.20,
  que já vinha no projeto pelo SVG do iced.
- `gde-platform/src/pob_paths.rs`: acha o PoB2 (Flatpak e Rusty PoB comum no Linux; o oficial e o Rusty PoB no Windows,
  testado só como lista de pastas), lista os `.xml` de `Builds/` (da mais recente para a mais antiga, até 4 subpastas, sem
  seguir link) e lê a build conferindo o tamanho. **Nunca abre o `Settings.xml`** (o login do jogador na GGG) nem o
  `poe_api_response.json`.
- A subaba **Ferramentas → PoB2 (Alpha)** (`gde-ui/src/screens/tools/pob.rs`; título "PoB2 upgrades"; o nome inteiro
  quebrava no menu na janela mínima): o PoB2 achado e a versão, as builds salvas, o resumo da escolhida (vida, escudo de
  energia, mana, espírito, EHP, DPS e resistências, com os termos do jogo marcados `{game:...}`) e o que vem a seguir.
  Procura de novo a cada abertura e no "Procurar de novo"; sem escolha, abre na build mais recente.
- **A pasta do PoB2 escolhida à mão** (a pedido, 04/12/2026): um campo na mesma subaba, gravado em `pob.pobPath` (a chave
  da PR, seção 1.12; a seção só vai para o arquivo quando tem algo, e as outras chaves da PR voltam intactas). Vale no
  lugar da procura. Aceita o caminho como o jogador cola (aspas, `~`, `file://` do gerenciador de arquivos, a própria
  `Launch.lua`) e a pasta do código-fonte (a `Launch.lua` em `src/`); só grava pasta que tem a `Launch.lua`, e diz por que
  não gravou (caminho pela metade, pasta que não existe, pasta sem o PoB2). A pasta das builds sai pela regra do
  `Modules/Main.lua` do PoB2: `userdata/Path of Building (PoE2)/Builds` (Rusty PoB), `Builds/` na própria pasta
  (portátil), os Documentos do usuário do `AppData` (o oficial no Windows ou num Wine) e os Documentos do sistema. Se a
  pasta gravada some, a subaba avisa e volta à procura automática, sem apagar a escolha. **Limite:** a pasta de builds
  trocada nas opções do PoB2 fica no `Settings.xml`, que o Guia não lê; esse caso não é acompanhado.

**C2, o motor (04/12/2026, a pedido: "Começar a C2"; sem tela e sem teste no jogo):**

- **Crate `gde-pob`** (`mlua` 0.12.3, LuaJIT `vendored`, modo seguro; dependências novas todas MIT ou MIT/Apache):
  `engine.rs` sobe o PoB2 da pasta escolhida, carrega uma build e compara um item; `lua/hospede.lua` é a nossa cópia do
  `HeadlessWrapper.lua` do PoB2 (MIT, aviso em [NOTICE.md](../NOTICE.md)) com os remendos da C1; `lua/ponte.lua` tem as
  três funções que o Rust chama (carregar a build, resumir, comparar). A comparação é a do tooltip do PoB2
  (`ItemsTab:AddItemTooltip`): todo slot ativo e visível onde o item cabe, no conjunto de armas em uso, com o
  `calcFunc` contra a base do `GetMiscCalculator`. Frascos e amuletos de carga (`base.flask`) ficam de fora, com código
  de erro próprio. Erro de leitura da build no PoB2 (o `ShowErrMsg`, que na tela vira um aviso) vira erro com a mensagem.
- **A cerca** (`Fence`, em `engine.rs`): todo arquivo que o Lua pede passa pelo Rust, inclusive pelo `require` (o
  buscador de arquivos do LuaJIT abre em C; o hospedeiro o troca por um que passa pela cerca). Só leitura, só dentro da pasta do
  PoB2 (e da de cima, quando a pasta é a `src/` de um `git clone`), nunca dentro de `userdata/` e nunca um arquivo
  chamado `Settings.xml`, `poe_api_response.json` ou `first.run`, em qualquer pasta. Gravar, apagar, renomear e rodar
  programa (`os.execute`, `io.popen`) são recusados; o stdin e o stdout do Lua são da conversa com o app, e o que o PoB2
  imprime vai para o stderr. A build é lida pelo Rust (pode estar em `userdata/`) e entregue ao Lua como texto.
- **O processo `--pob`** (`server.rs`; o executável é o próprio `guia-do-exilado`, e o `gde-pob-motor` é o mesmo laço
  sozinho): um pedido JSON por linha (`ping`, `open`, `load_build`, `evaluate`, `shutdown`), códigos de erro fixos
  (`protocol.rs`). Fecha com o `shutdown` ou quando o app fecha a conversa (inclusive se o app cair).
- **O cliente** (`client.rs`, para usar de uma thread): abre o processo na primeira chamada, um pedido por vez, prazo por
  pedido (120 s para abrir o PoB2 e carregar a build, 30 s para o resto), fecha à força quando o prazo estoura, abre de
  novo depois de uma queda (refazendo o `open` e mandando a build junto com cada comparação), fecha depois de parado
  (`close_if_idle`) e guarda as últimas 50 linhas do stderr para explicar uma queda. No Windows, sem janela de console.
- **`gde-core/src/pob/mod.rs`** ganhou o resultado: o resumo da build vindo do motor, o antes e o depois de cada slot e a
  diferença de cada número.
- **Testes:** um PoB2 de mentira (`crates/gde-pob/tests/pob-falso/`, um Lua pequeno com a mesma forma) cobre a cerca (ele
  tenta abrir o `Settings.xml` de mentira, um arquivo fora da pasta, gravar, apagar, renomear e o `require` de um `.lua`
  da `userdata/`, e tudo tem que falhar),
  a comparação por slot (anel no 1 e no 2, o 3 escondido fora; arma só no conjunto em uso), os códigos de erro, a build
  recarregada quando o arquivo muda, o laço do processo e, com o processo de verdade, a queda (`kill -9`) seguida de
  reabertura, o prazo estourado (um item que trava o Lua) e o fechamento depois de parado. O teste com o PoB2 de verdade é
  `#[ignore]` (`GDE_POB_DIR` e `GDE_POB_BUILD`).
- **Conferido com o PoB2 0.23.1 desta máquina** e uma build real de lacaios, pelo exemplo
  `cargo run -p gde-pob --example avaliar -- <pasta do PoB2> <build.xml> <item.txt>`:

  | | Dentro do exemplo (cópia do PoB2) | Pelo `guia-do-exilado --pob` (a pasta do Flatpak) |
  | --- | --- | --- |
  | Subir o PoB2 | 1,5 s | 2,0 s (com o processo) |
  | Carregar a build | 1,3 s | — |
  | Comparar um item | 0,013 s | 0,030 s |
  | Memória (pico) | 357 MB | — |

  Os números da build saíram iguais aos que o PoB2 gravou no `.xml`; um anel foi comparado nos dois slots de anel. Na
  pasta do Flatpak, nenhum arquivo do PoB2 mudou, o processo fechou sozinho e a cerca recusou só três pedidos do próprio
  PoB2: o `first.run` e duas vezes o `Settings.xml` no caminho de usuário vazio (o hospedeiro diz ao PoB2 que a pasta de
  usuário é `""`). O `Settings.xml` de verdade nem chegou a ser pedido.
- **Windows:** o `gde-pob` passa no clippy para `x86_64-pc-windows-gnu`, e o `gde-pob-motor.exe` compila e liga com o
  LuaJIT feito pelo `mingw` (o risco da compilação cruzada, da seção 2.6, caiu). **Não foi rodado** (decisão do
  mantenedor: nada no Wine).
- **Desvio do plano:** o aceite pedia o item "nos dois idiomas do jogo". O motor recebe o item **em inglês**; traduzir o
  copiado em português pede os dicionários da checagem de preço, que estão na interface (as listas do site de trade), e
  entra na C4, quando a tela chamar o motor.

**C3, o design (04/12/2026, a pedido: "inicia o C3 usando /design"):** o canvas "Comparador PoB2 — design (C3)", no modo
design (o link fica fora do repositório, na memória do assistente). Cada fileira tem o print de hoje do app à esquerda (o
popup de item e Ferramentas → PoB2 (Alpha)) e as propostas à direita, com a nota laranja "o que mudou". As capturas da PR
ficaram de fora, a pedido: o que elas mostram está na seção 1.11.

- **O card no jogo:** melhora (um slot); dois slots (anel), com o recomendado marcado; piora com os detalhes abertos
  (resistência abaixo do máximo, requisito não atendido); tela cheia, sem clique; e seis estados (calculando, nenhuma build,
  PoB2 não encontrado, item em português com linhas não lidas, motor parado, versão do PoB2 não testada).
- **O popup da omnikey:** A, dois botões novos; B, o veredito no próprio popup.
- **A tela:** A, aba própria no cabeçalho; B, dentro de Ferramentas. As duas com o mesmo conteúdo: o PoB2 achado, as builds,
  a configuração da build (Item Set, Tree Set e Loadout, sem o "Contexto Mapa/Chefe" da PR, que vinha do ExileLens), o
  resumo e testar um item, com o resultado no mesmo desenho do card.
- **A busca de upgrades:** os filtros com o lote andando ("página 2 de 3", Parar) e os resultados (a lista e o card do
  anúncio escolhido, com o mesmo veredito).

**Escolhas do mantenedor (04/12/2026):** "aba própria, popup A e as 4 faixas". Ficam registradas em "Veredito", "Entrada no
jogo" e "Onde fica a tela" (seção 2.4). Os textos, com a origem de cada nome do jogo, estão no
[Apêndice B](#apêndice-b--os-textos-do-app-c3). E, no item que cabe em dois slots, apertar o atalho de novo no mesmo item
mostra o outro slot ("sim, mostra o outro slot", 04/12/2026; registrado em "Entrada no jogo"). **O canvas foi aprovado
em 04/12/2026 ("Sim, aprovado"): a C3 está feita**, e o desenho vai para o Rust na C4 e na C5.

**C4 e C5 feitas em 05/12/2026** (ramo `comparador-c4-c5`, a pedido: "pode iniciar o desenvolvimento da c4 e c5"; a C6,
conferir no jogo, é do mantenedor):

- **C4, o comparador:** a regra do veredito em `gde-core/src/pob/verdict.rs` (as 4 faixas, os limiares numa tabela só); o
  card na janela de preço (`overlays/pob_card.rs`; o mesmo lugar e o mesmo jeito de fechar; a tecla de novo no mesmo item
  mostra o outro slot); o atalho `hotkeys.pobCompare` (copia com Ctrl+Alt+C, e o `pob::plain_item_text` deixa o texto como
  o do Ctrl+C); o popup com "Na sua build" (Comparar no PoB2, Buscar upgrade); a aba PoB2 entre Craft e Economia, com as
  subabas Comparar (a pasta, as builds, o resumo e o "Testar um item" com o desenho do card) e Buscar upgrade. O item em
  português passa pelo `item::lang`, e as linhas que o PoB2 não leu são contadas no card. **Ficou para depois:** a
  configuração da build (Item set, Tree set, Loadout), os perfis com o código Base64 e o `pobb.in`.
- **C5, a busca de upgrades:** o motor calcula os pesos do slot com o `TradeQueryGenerator` do próprio PoB2, pilotado sem
  tela (`gde-pob/src/lua/busca.lua`); `gde-core/src/pob/upgrade.rs` monta a busca, corta e afrouxa; `gde-net/src/batch.rs`
  faz o lote com paciência; `gde-ui/src/upgrade_search.rs` junta motor, site e motor numa thread; a subaba segue o canvas.
- **Medido no site em 05/12/2026 (cerca de 10 buscas, nenhum 429):** **sem login, o site recusa o grupo de pesos** ("Query is
  too complex... Logging in will increase this limit") com 33, 16, 12 e até 6 modificadores. A busca anônima vai então com
  um grupo de **contagem** com os 12 modificadores de maior ganho (pelo menos 3 no item, como a PR fazia), mais o **filtro de
  requisitos** com a Força, a Destreza e a Inteligência da build (sem ele, o capacete da build de teste trouxe 10 de 10
  tiaras que a build não veste). Com 12 + categoria + raridade + preço + 3 atributos, o site aceitou. Capacete até 50 ex:
  62 achados (depois de 1 ajuste), 10 simulados, 10 melhoram; anel: 10.000 achados, 20 simulados, 20 melhoram. Quem ordena
  de verdade é a simulação no PoB2.
- **Armas na busca (05/12/2026):** `Weapon 1` e `Weapon 2` na lista de slots, sempre as do **conjunto em uso** (no segundo
  conjunto, o motor troca pela `Weapon 1 Swap`, como a comparação faz; a simulação de cada anúncio procura o slot que o
  motor devolveu). A categoria vem do `getTradeCategory` do PoB2, pelo item da mão (`weapon.wand`, `armour.focus`). A mão
  vazia não tem busca (`SLOT_EMPTY`, com aviso na tela): sem item, o PoB2 faria a conta com uma joia (`Diamond`) no lugar da
  arma. O item copiado no jogo troca de mão se só cabe na outra, ou se cabe nas duas e a outra tem um item do mesmo tipo (o
  cetro na mão do cetro). **Sem a regra da PR para arma** (só os filtros "E"/"Não", ordenado pelo DPS da arma): o DPS da
  arma só serve para build de ataque, e a busca de contagem com a simulação vale para todas. Medido com o site, com a build
  de teste (Druid nível 12, varinha e foco): foco, 12 modificadores, 36 achados, 10 simulados, 10 melhoram; varinha, só 4
  modificadores com ganho e 0 achados com o filtro de requisitos (10.000 sem ele: as varinhas que dão mais dano pedem de 23 a
  114 de Inteligência, e a build tem 16).
- **Ficou para depois (o canvas tem):** "Outra conta do PoB2", "Exigir ou proibir um modificador" (o núcleo já monta os
  grupos "E" e "Não"), "Avaliar uma busca sua", frascos, patuás e joias na lista de slots, e as linhas do anúncio no
  idioma do jogo (hoje saem em inglês, como o site manda para o PoB2).

**Os documentos da C6 foram feitos em 05/12/2026** (a pedido: "Faça agora"; ver a lista da C6, na seção 2.5).

**Falta:** a C6 no jogo (o mantenedor; ver [TESTES_PENDENTES.md](TESTES_PENDENTES.md)), o que ficou para depois acima e,
para o Windows, rodar o motor lá e conferir as pastas do oficial (o PoB2 portátil e o do Wine já entram pela pasta
escolhida à mão).

---

# Parte 1 — O que a PR faz

Descrição feita em 03/12/2026, lendo o diff inteiro e, para comparar, os originais do PoB2 (ramo `dev`) e o ExileLens (ramo
padrão). **Nada foi rodado.** Os caminhos citados são os da PR (a estrutura nova do `upstream`: `main/`, `ipc/`,
`renderer/`). Onde a regra vem do ExileLens, que não faz parte da PR, isso está dito. Os defeitos e as pontas soltas vistos
na leitura estão juntos na seção 1.13.

## 1.1 Visão geral

| | |
| --- | --- |
| Título | "feat: integra comparador PoB2 do ExileLens e Trader (busca de upgrades no Trade) ao Guia do Exilado (reestruturado)" |
| Autor | `nathanmds20` (GitHub) |
| Ramo | `feat/integracao-exilelens` → `main` do `upstream` |
| Aberta em | 29/11/2026; refeita num commit só (`f176b39`, 04/12/2026 no fuso UTC) sobre a estrutura nova (`35a78c9`) |
| Tamanho | 58 arquivos, +9.903 −75 |
| Estado em 03/12/2026 | Aberta, sem merge, sem revisão formal. Dois comentários do dono do `upstream`: em 02/12, que a melhoria deve entrar mas precisa ser refinada com a versão mais recente; em 03/12, que a estrutura do projeto mudou e vai mudar de novo, e que a PR deve ser refeita do zero para o merge |

**As duas funções:**

1. **Comparador de itens** (motor do ExileLens): avalia um item contra a build do jogador, num card por cima do jogo
   (`Shift+C`) e numa tela de Ferramentas.
2. **Busca de upgrades no trade** (lógica do Trader do PoB2): gera uma busca ponderada a partir da build, baixa até 100
   anúncios, simula cada um no PoB2 e ordena. Abre pela tela ou pelo quinto botão do popup da omnikey (`CapsLock`).

**Requisito declarado:** as duas só funcionam com o **cliente do jogo em inglês**, porque o PoB2 só lê texto de item
nesse idioma.

**O que a PR diz ter validado:** contrato IPC (`npm run check:ipc`: 110 membros, 86 canais recebidos e 23 enviados);
paridade de textos (`npm run check:i18n`: 1.388 chaves em `pt-BR` e `en`); suítes `test:craft` e `test:regex`; build
completo e geração do `pob-sidecar.exe`; teste de fumaça real pelo `PobWorker` e pela API anônima do trade (`ping`,
`discover`, `loadBuild`, `traderGetMeta`, `traderGenerateQuery` e `traderEvaluateResults` em Helmet e Ring 1). Nenhum teste
automático novo.

**Capturas de tela da descrição da PR** (não baixadas; podem sumir junto com ela):
[card no jogo](https://github.com/user-attachments/assets/8f0d8d1b-b769-4346-afa0-69f62093e979) ·
[tela do comparador](https://github.com/user-attachments/assets/462a0b28-487c-4cd7-bfd2-76434610a563) ·
[popup da omnikey com o quinto botão](https://github.com/user-attachments/assets/feba2c2f-bc8f-4b03-8d15-5f1cd17b5f04) ·
[filtros e sessão da busca](https://github.com/user-attachments/assets/40a5824f-9f18-46b6-928c-0041a32689eb) ·
[resultados simulados](https://github.com/user-attachments/assets/a6a038bb-fccd-4fc3-af33-80c20b37568a).

## 1.2 Arquitetura do motor

**Quem chama quem:** tela Angular (`renderer/src/web/background/pob.service.ts`) → preload (`main/src/preload.cjs`, que
expõe `window.exilado.pob`, `compare`, `pobTrader` e `tradeAuth`) → processo principal (`main/src/pob/pob-ipc.cjs`,
`main/src/windowing/compare-window.cjs`) → classe `PobWorker` (`main/src/pob/pob-worker.cjs`) → processo filho Python, o
**sidecar** (`main/pob-sidecar/bridge_server.py`) → ExileLens (`Engine(cfg, use_subprocess=False)`), que roda o PoB2 em Lua
**dentro do mesmo processo Python**. Tem que ser o mesmo processo porque o `trader.py` usa o `LuaHost` da sessão do ExileLens
(`engine._session.host`) para carregar a ponte do Trader.

**Como o ExileLens roda o PoB2** (fora da PR, `exilelens/pob/lua_host.py`): carrega por `ctypes` o `lua51.dll` da pasta
`runtime` da instalação do PoB2 (e antes o `zlib1.dll`, o `libcurl.dll` e o `lcurl.dll`), cria o estado Lua, monta o
`package.path` com o `src` do PoB2 e os módulos Lua, desvia o `io.stdout` para o stderr e roda um `worker_init.lua` próprio,
com um "headless wrapper" e as definições do SimpleGraphic dele. **Só existe no Windows.**

**Quando o sidecar sobe:** o objeto `PobWorker` nasce em `app.whenReady` (`initPobWorker`, `main/src/main.cjs`), mas o Python
só sobe na **primeira requisição**. Perguntar o estado (`pob:status`) não sobe nada.

**Como o sidecar é achado:**

- Se `GDE_POB_DEV_PYTHON` não for `1`, procura um `.exe` nesta ordem: `<resourcesPath>/pob-sidecar/pob-sidecar.exe`,
  `main/pob-sidecar/dist/pob-sidecar/pob-sidecar.exe` e `main/pob-sidecar/dist/pob-sidecar.exe`. Achando, roda com `cwd` na
  pasta do exe, `PYTHONUTF8=1` e sem `PYTHONHOME`, `PYTHONPATH`, `PYTHONSTARTUP` e `PYTHONUSERBASE`.
- Senão, Python de desenvolvimento: `GDE_PYTHON`, ou `main/pob-sidecar/.venv/Scripts/python.exe`, ou `python`, com
  `-X utf8 bridge_server.py`. O ExileLens vem de `EXILELENS_SRC` ou de uma pasta `ExileLens/src` ao lado do repositório.
- Os três canais em pipe, janela escondida.

**Saída limpa:** o sidecar força UTF-8 e duplica a saída padrão para as respostas JSON, apontando a saída do nível C para o
stderr, para que o `ConPrintf` do Lua e o `lua51.dll` nunca sujem o protocolo. O log vai para o stderr
(`... [pob-sidecar] NÍVEL nome: mensagem`).

**Fila e prazos:** uma requisição por vez (cadeia de Promises). O prazo só conta quando ela sai da fila:

| Constante | Valor | Para |
| --- | --- | --- |
| `DEFAULT_TIMEOUT_MS` | 45.000 ms | o resto |
| `HEAVY_TIMEOUT_MS` | 240.000 ms | `load_build`, `set_preset`, `evaluate_item` e os seis `trader_*` |
| `SHUTDOWN_TIMEOUT_MS` | 3.000 ms | encerrar |

A chamada **nunca rejeita**: sempre devolve `{ok:true, data}` ou `{ok:false, error, code, details}`.

**Quando algo falha** (código `WORKER_UNHEALTHY` em todos):

- Prazo estourado: mata o processo, devolve erro a todos os pendentes, estado `error`, mensagem
  "Timeout (<s>s) waiting for PoB2 sidecar response to '<método>'."
- Falha ao iniciar: "Failed to start PoB2 sidecar: …". Falha ao escrever: "Failed to send '<método>' to PoB2 sidecar: …".
- Saída inesperada: "PoB2 sidecar exited unexpectedly (code=…, signal=…): <últimas 5 linhas do stderr>". O worker guarda até
  50 linhas de stderr e manda as últimas 10 em `details.stderrTail`.

**Reinício:** não há reinício ativo. A próxima requisição vê o processo morto e sobe outro; o estado Python (motor, build) se
perde. Avaliar e carregar build se recuperam sozinhos (mandam o caminho da build). Trocar preset responde `NO_BUILD_LOADED`, e
a tela trata recarregando o perfil ativo.

**Leitura das respostas:** acumula até a quebra de linha. Linha que não começa com `{` vai para o log (200 caracteres);
JSON inválido e `id` desconhecido são ignorados.

**Estado do worker:** `{state: idle|starting|ready|error, running, pid, pobPath, buildPath, lastError}`, mandado à janela
principal pelo evento `pob:status` a cada mudança. Toda resposta `ok` (menos `shutdown`) põe `ready` e copia o `pob_path` e
o caminho da build, quando vêm.

**Encerramento:** ao sair do app, `shutdownPobWorker()` sem esperar. Com o processo vivo: manda `shutdown` (prazo de 3 s) e
mata se ainda estiver vivo. O Python responde `{"shutting_down": true}`, sai do laço e fecha o motor.

**Arquivos:** builds importadas por código ou link vão para `<userData>/pob-builds/<id>.xml` (id filtrado por
`[^a-zA-Z0-9_-]`; vazio vira `build-<agora>`), com escrita atômica (temporário `.pob-import-*.tmp` + `os.replace`). Builds
`.xml` locais **não** são copiadas: o perfil aponta para o arquivo do jogador.

## 1.3 O protocolo

**Formato:** uma linha JSON por mensagem. Pedido `{"id": n, "method": "…", "params": {…}}`; resposta
`{"id": n, "ok": true, "result": …}` ou `{"id": n, "ok": false, "error": {"code", "message", "details"?}}`. JSON compacto,
sem escapar acentos.

**Métodos:**

| Método | Parâmetros | Devolve |
| --- | --- | --- |
| `ping` | — | `pong`, versão do Python e do ExileLens, se está empacotado, se o motor está aberto, `pob_path`, `build_path` |
| `discover_pob` | `saved_path` | `selected` (ou nulo), `candidates[]`, `ambiguous[]`; cada um `{path, version, layout, source, identity_status, display}` |
| `validate_pob` | `pob_path` | `{valid: true, path, version, layout, status}` ou `{valid: false, code, message, details?}` (**vem como `ok: true`**) |
| `import_pob_code` | `input`, `dest_path` | `{xml_path, bytes, source_kind: xml\|code\|pobbin, meta}` |
| `load_build` | `pob_path?`, `build_path`, `context`, `item_set`, `tree_set`, `loadout` | `{build, presets, context, reloaded}` |
| `list_presets` | — | `{item_sets, tree_sets, loadouts, context}` |
| `set_preset` | `context?`, `item_set?`, `tree_set?`, `loadout?` (ausente ou nulo = mantém) | igual a `load_build` |
| `evaluate_item` | `item_raw`, `build_path?`, `pob_path?`, `context?`, `item_set?`, `tree_set?`, `loadout?`, `value_profile?` | ver 1.6 |
| `trader_get_meta`, `trader_detect_slot`, `trader_list_slot_mods`, `trader_generate_query`, `trader_evaluate_results`, `trader_parse_url` | ver 1.8 | ver 1.8 |
| `shutdown` | — | `{shutting_down: true}` e encerra |

**Códigos de erro:**

- Do ExileLens: `POB_PATH_INVALID`, `POB_BOOT_FAILED`, `UNSUPPORTED_POB_REVISION`, `POB_LOADOUT_API_UNSUPPORTED`,
  `BUILD_NOT_FOUND`, `BUILD_PARSE_FAILED`, `BUILD_SOURCE_INCOMPLETE`, `STALE_BUILD_GENERATION`, `NO_BUILD_LOADED`,
  `ITEM_PARSE_FAILED`, `ITEM_INCOMPATIBLE`, `NOT_POE2_ITEM`, `ITEM_UNSUPPORTED`, `UNSUPPORTED_GAME_LANGUAGE`, `SLOT_INVALID`,
  `SLOT_RESOLUTION_FAILED`, `SLOT_RESOLUTION_AMBIGUOUS`, `NO_COMPATIBLE_SLOT`, `CALC_FAILED`, `RESTORE_FAILED`,
  `WORKER_UNHEALTHY`, `EVALUATION_INVALID_BUILD_STATE`, `PRIMARY_METRIC_UNRESOLVED`, `BASELINE_ITEM_UNRESOLVED`.
- Do sidecar: `INVALID_INPUT` (entrada inválida, XML, zlib, rede do pobb.in; pedido que não é objeto; `params` que não é
  objeto), `UNKNOWN_METHOD`, `SIDECAR_ERROR` (o resto). Sem mensagem, o worker usa "Unknown error in PoB2 engine.".
- Da ponte do Trader: `QUERY_MODS_MISSING`, `BASELINE_INVALID`, `SLOT_INVALID`, `SLOT_UNSUPPORTED`, `NO_MODS`, `INVALID_URL`,
  `UNKNOWN_TRADER_METHOD`, `TRADER_LUA_ERROR`; do `trader.py`, `ENGINE_UNAVAILABLE`, `TRADER_LUA_MISSING`,
  `TRADER_LUA_EMPTY`; da orquestração, `TRADER_ERROR`.

**Canais do Electron** (`invoke`, todos devolvem a resposta do worker, salvo quando dito):

| Canal | O que faz |
| --- | --- |
| `pob:status` | estado do worker (sem worker, o estado parado) |
| `pob:discover` · `pob:validate` | `discover_pob` com o caminho salvo · `validate_pob` |
| `pob:pick-folder` · `pob:pick-xml` | diálogo de pasta ("Selecione a pasta do Path of Building (PoE2)") · de arquivo `.xml` ("Build PoB2 (XML)"); devolvem o caminho ou nulo |
| `pob:import-code` | `input` e `profileId` → importa |
| `pob:load-build` · `pob:list-presets` · `pob:set-preset` · `pob:evaluate` | os métodos de mesmo nome |
| `pob:delete-xml` | apaga só `.xml` dentro de `pob-builds`; devolve verdadeiro mesmo se não existia |
| `pob-trader:meta`, `:detect-slot`, `:slot-mods`, `:generate-query`, `:search-upgrades`, `:evaluate-url` | a busca de upgrades (1.8 e 1.9) |
| `trade:auth-status`, `:auth-set`, `:auth-clear`, `:auth-characters`, `trade:open-login` | a sessão (1.10) |

Eventos do processo principal para a tela: `pob:status`, `compare:state`, `pob-trader:progress`,
`pob-trader:open-from-item` (`{raw, at}`). Da tela para o processo principal: `compare:size` (altura), `compare:close`,
`compare:pin` (liga/desliga), `compare:open-from-item` (exposto, mas nada da PR chama) e `pob-trader:open-from-item` (esconde
o popup de item, mostra a janela principal por cima do jogo se ele estiver em foco e navega para
`/ferramentas?tab=pob&sub=upgrade`).

## 1.4 Achar e validar o PoB2

- **Ao abrir a tela:** sem caminho salvo, procura e, havendo um candidato escolhido, grava `pob.pobPath` sem validar de
  novo; com caminho, valida e carrega o perfil ativo. Escolher a pasta à mão valida, grava e recarrega o perfil.
- **No sidecar:** usa o caminho do pedido, ou o do estado, ou a busca padrão. Nada achado: `POB_PATH_INVALID` "Path of
  Building 2 installation folder was not found. Select it in settings." Mesmo caminho reaproveita o motor; outro fecha o
  antigo e abre um novo.
- **Regras do ExileLens** (fora da PR): exige `Launch.lua`, `Modules/Main.lua`, `Modules/Build.lua` e `Data/ModItem.lua` (na
  raiz, layout "installed", ou em `src/`, layout "source"), mais `lua51.dll` e `lua/xml.lua`. Num `git clone` com `HEAD`
  diferente da revisão testada: `UNSUPPORTED_POB_REVISION`. Lê a identidade no `manifest.xml` (até 1 MB; `verified`,
  `unverified`, `malformed` ou `missing`). Procura em `POB2_PATH`, no caminho salvo, no registro do Windows, nos locais
  padrão ("Path of Building Community (PoE2)", "PathOfBuilding-PoE2"), nos atalhos do Menu Iniciar e numa varredura rasa,
  com 3 s de orçamento. Recusa manifesto de outro repositório e pasta com `Path of Building.exe` sem
  `Path of Building-PoE2.exe` (o do PoE 1).
- **Ambiguidade:** se o melhor candidato não veio do jogador e há dois ou mais equivalentes (mesma verificação, layout e
  versão), `selected` vem nulo e a lista vai em `ambiguous`.

## 1.5 Builds, perfis e presets

**Três jeitos de importar:**

- **`.xml` local:** o perfil guarda o caminho do arquivo do jogador. Nome = nome do arquivo sem `.xml` (até 50 caracteres;
  vazio vira "Build PoB2"). **Recarga:** a PR não vigia o arquivo; a cada carga e a cada avaliação, o ExileLens compara um
  sinal `mtime_ns:size` do arquivo e recarrega se o caminho, o contexto ou o arquivo mudaram.
- **Código Base64:** tira todo espaço, troca `-`→`+` e `_`→`/`, completa com `=`, decodifica (validando) e descomprime zlib,
  até **20 MB** ("Decompressed PoB XML exceeds 20 MB limit"). Vazio: "PoB export code is empty".
- **Link do pobb.in:** só `https` e os hosts `pobb.in` e `www.pobb.in`; acrescenta `/raw` ao caminho; o pedido sempre vai para
  `https://pobb.in/<caminho>` (sem `www`, query e fragmento), com User-Agent `GuiaDoExilado-PoBSidecar/1.0`, prazo de 10 s,
  redirecionamento só para https num host aceito, até **5 MB**. Mensagens: "Only https://pobb.in URLs are supported", "Host
  '<h>' is not allowed; expected pobb.in", "Missing build ID in pobb.in URL", "Redirect to disallowed host blocked: …",
  "Downloaded pobb.in payload exceeds 5 MB limit".

A caixa de importação classifica a entrada assim: começa com `http://` ou `https://` → link; começa com `<` → XML colado; o
resto → código.

**Metadados lidos do XML:** raiz `PathOfBuilding` ou `PathOfBuilding2`; do `<Build>`, `className`, `ascendClassName`,
`level`, `mainSocketGroup` e `targetVersion`. Nome sugerido: "<ascendência, ou classe> · Lv <nível>", ou "Imported PoB2
Build".

**Perfil** (`PobBuildProfile`, em `ipc/models.ts`): `id` (`pob-<agora>`), `name` (até 50), `sourceKind` (`xml`, `code`,
`pobbin`), `xmlPath`, `sourceRef` (o link do pobb.in, que nada usa depois), `context` (`MAP` ou `BOSS`, padrão `MAP`),
`itemSetId`, `treeSetId`, `loadoutId`, `meta`, `updatedAt`. O perfil ativo é o `activeProfileId` com arquivo, senão o
primeiro com arquivo. Apagar o ativo passa o ativo ao primeiro que sobrar; apagar um perfil importado apaga o `.xml` dele.

**Presets:** o contexto vira maiúsculas e o que não for `MAP`/`BOSS` vira `MAP`; trocar o contexto força recarregar a build.
Os presets não vazios são aplicados nesta ordem: loadout, conjunto de itens (id numérico vira inteiro), árvore. Vazio quer
dizer "não mexer" (não há como voltar ao padrão). Eles são reaplicados em toda carga e em toda avaliação. O cache de itens é
limpo quando muda a combinação (build, contexto, conjunto de itens, árvore, loadout) ou quando houve recarga. As listas vêm
como `item_sets {active_id, active_name, item_sets[]}`, `tree_sets {active_id, tree_sets[]}` e `loadouts {active,
loadouts[]}`.

## 1.6 Comparar um item, de ponta a ponta

1. **Tecla:** `hotkeys.pobCompare` (padrão `Shift+C`), registrada se `pob.enabled` não for falso.
2. **Disparo:** ignora repetição em menos de 350 ms ou com pedido pendente; exige o PoE 2 em foco; abre uma janela de espera
   de 1.500 ms.
3. **Cópia** (`copyItemForCompare`, em `main/src/app/win32.cjs`): solta as teclas do atalho e manda um único Ctrl+Alt+C
   (Ctrl em 0 ms, Alt em 8, C em 16, solta C em 28, Alt em 44, Ctrl em 54; em 95 ms solta de novo Alt e Ctrl se não
   estiverem apertados de verdade), com trava de 240 ms contra repetição.
4. **Área de transferência:** a cada 40 ms, até o fim da espera, olha o número de sequência do Windows. Texto novo que não é
   item cancela o pedido. Sendo item: a checagem de preço pendente tem prioridade; depois a comparação; senão, o popup comum.
5. **Idioma:** o texto vai **cru**, sem tradução. O ExileLens recusa cliente que não é inglês com
   `UNSUPPORTED_GAME_LANGUAGE`, e o card mostra "Item copiado em português" para esse código, seja qual for o idioma. (O
   botão "Buscar Upgrade" da omnikey, ao contrário, traduz antes.)
6. **Janela:** cria se faltar, esconde o popup de item, guarda o cursor como âncora, mostra "carregando" sem roubar o foco.
   Sem perfil com arquivo: estado `no-build`. Sem worker: "PoB2 engine is not initialized yet." Senão, avalia com a build,
   a pasta do PoB2, o contexto e os presets do perfil ativo, **sem perfil de valor** (o sidecar usa `BALANCED`). Uma resposta
   que chega depois de outro Shift+C, ou com a janela escondida, é descartada.
7. **Sidecar:** carrega a build (1.5) e chama o `evaluate_item` do ExileLens com origem "área de transferência" e densidade
   `STANDARD` (no ExileLens, até 6 linhas).

**O que volta** (`PobEvaluateData`):

- `presentation` (do ExileLens): nome, base, raridade; contra o que comparou (`compared_against {title, name, base_type,
  slot, item_set, loadout}`); `rows[]`, cada uma com `key`, `label`, diferença absoluta e percentual, texto da diferença,
  faixa, direção, importância, ênfase, estado e rótulo do limite (`cap_state`, `cap_label`), aviso e tipo; notas, avisos e
  grupos de aviso; **veredito** (`verdict`, `verdict_label`, `verdict_class`, motivo, explicação, ênfase); motivos, por que
  não é melhoria, trocas, **correções na build**, manchete do melhor slot, selos, confiança e motivos da confiança. A decisão
  em si fica em `presentation.decision`.
- `recommended_slot`, `slots[]` (`{pob_slot, product_slot, label, is_recommended, presentation}`), `timings` e `build`
  (`{path, context, item_set, tree_set, reloaded}`).

**Vários slots:** uma entrada por slot comparado. O recomendado usa a apresentação principal; os outros ganham uma decisão e
uma apresentação próprias. Encaixe de joia ganha rótulo próprio, pela ordem. O card abre no recomendado e volta a ele a cada
item novo.

**Os 23 vereditos** (chaves do ExileLens): `STRONG_UPGRADE`, `CLEAR_UPGRADE`, `MAJOR_UPGRADE`, `MEANINGFUL_UPGRADE`,
`MINOR_UPGRADE`, `OFFENSE_UPGRADE`, `DEFENSE_UPGRADE`, `BUILD_FIX`, `POTENTIAL_UPGRADE`, `TRADEOFF`, `SIDEGRADE`,
`NO_CHANGE`, `MINOR_DOWNGRADE`, `MEANINGFUL_DOWNGRADE`, `DOWNGRADE`, `STRONG_DOWNGRADE`, `POTENTIAL_DOWNGRADE`, `UNSAFE`,
`BLOCKED`, `NOT_VIABLE`, `UNCERTAIN`, `UNRESOLVED`, `NOT_EVALUATED`. Os textos e as cores estão em 1.11 e no Apêndice A.

## 1.7 A janela do card (`main/src/windowing/compare-window.cjs`)

- **Janela:** sem moldura, transparente, sem redimensionar, **sem receber foco**, fora da barra de tarefas, sem sombra, sempre
  no topo (nível `screen-saver`), nunca em tela cheia; rota `/compare`; mostrada sem roubar o foco.
- **Tamanho:** largura `440 × zoom` (zoom do card = zoom dos overlays × 0,9); altura inicial 360. A tela mede o card + 8 px e
  manda a altura, que fica entre 80 e 1.600 (× zoom) e nunca passa da altura da tela − 16.
- **Posição** (`pob.overlayPosition`): `cursor` (padrão) põe o card 28 px à direita do mouse (à esquerda, se não couber) e com
  o topo a um terço da altura acima do mouse; `side` põe o card ao lado do painel do jogo (painel = altura da tela × 986/1600),
  do lado oposto ao do mouse, a 12 px do topo. Sempre com 8 px de margem das bordas.
- **Quando some** (vigiado a cada 60 ms, menos quando fixado): clique fora depois de 450 ms; o jogo perdeu o foco depois de
  450 ms; antes de 700 ms, nada mais; depois, se o mouse já entrou no card, some ao se afastar mais de 56 px (× zoom) dele; se
  nunca entrou, ao se afastar mais de 220 px do ponto de origem.
- **Fixar:** liga e desliga, e reemite o último estado. Shift+C com o card fixado reaproveita a janela (continua fixada) e a
  leva para o novo ponto.
- **Espelho no OBS:** o estado do card vai para o servidor local do OBS (`#/compare`).
- **Ciclo de vida:** a janela é destruída depois de 3 min sem o jogo, se não estiver à vista nem com pedido pendente.
- **Modo captura:** `GDE_SNAPSHOT_COMPARE` (arquivo com o texto do item) e `GDE_SNAPSHOT_COMPARE_WAIT` (padrão 5.000 ms).

## 1.8 Busca de upgrades: a ponte Lua (`main/pob-sidecar/trader_bridge.lua`)

Roda **dentro do estado Lua do PoB2** que o ExileLens já abriu. Carrega `dkjson` e `Classes/TradeHelpers` do PoB2 e lê uma
vez o `Data/QueryMods.lua` (a tabela de modificadores do trade do PoB2; falhando, `QUERY_MODS_MISSING`). A função global
`gde_trader_dispatch` recebe `{method, params}` em JSON e devolve `{ok, result | error}`.

**Constantes:**

- `BASE_SLOTS`: Weapon 1, Weapon 2, Weapon 1 Swap, Weapon 2 Swap, Helmet, Body Armour, Gloves, Boots, Amulet, Ring 1, Ring 2,
  Ring 3, Belt, Charm 1–3, Flask 1–2.
- `AUGMENTABLE_SLOTS` (aceitam runa): as quatro armas, Helmet, Body Armour, Gloves, Boots.
- Pseudo ignorados (igual ao PoB2): `lake`, `logbook`, `temple`, `map`, `ritual`.
- A categoria do trade vem de `tradeHelpers.getTradeCategory`, com ajustes (joia vira `BaseJewel`/`RadiusJewel`,
  `weapon.flail` vira `Flail`, frascos de vida e mana). Charm fica de fora; Flask entra.

**Equipar só na memória** (`with_temporary_baseline`): se veio o texto de um item copiado e ele é diferente do equipado
(compara uma "assinatura": raridade, título, base, qualidade e as linhas sem cor), acrescenta o item à lista do PoB2,
seleciona no slot, recalcula (até 4 voltas de `OnFrame`) e roda a função; **a limpeza roda sempre**, mesmo com erro: volta o
item anterior, apaga o temporário, recalcula. O `.xml` nunca é gravado. Item inválido para o slot: `BASELINE_INVALID`.

**`detect_slot_for_item({item_raw})`** — de que slot é o item copiado:

1. Lê o item; vazio ou sem base → `matched: false` (`empty` ou `not_equippable`). Joia é `Radius` se a base tem "Time-Lost"
   ou o texto tem "Radius:"; senão `Base`.
2. Candidatos: cada slot visível em que o item cabe, depois os encaixes de joia ativos da árvore (`Jewel <nó>`).
3. Desempate: ignora os " Swap" (se sobrar algum); por padrão fica o primeiro (Weapon 1 antes de Weapon 2, Ring 1 antes de
   Ring 2). Com mais de um, compara com o equipado em cada um: **3** pontos se título e base iguais, **2** só o título, **1**
   só a base. O de maior nota só ganha se for maior que 0 e único.
4. Devolve o slot, o rótulo, o nó, o tipo de joia, o item, o equipado e se precisa da referência temporária.

**`get_meta()`** — o que a tela precisa: os slots visíveis (e os encaixes de joia de equipamento e da árvore), cada um com
categoria, se é arma, joia, amuleto ou aceita runa, se é suportado, e o item equipado (`name`, `title`, `base_name`,
`rarity`, `type`, `raw`); os atributos de força da build (`data.powerStatList`, sem os ignorados para itens), com rótulo e
se têm transformação; pesos de fábrica **FullDPS 1,0 e TotalEHP 0,5**; e nome, classe, ascendência, nível, habilidade
principal e Str/Dex/Int da build.

**`list_slot_mods(...)`** — a lista para os filtros AND/NOT: percorre o `QueryMods` (Explicit, Implicit, Corrupted) na
categoria do slot, sem repetir id, encurta "X Passive Skills in Radius also grant " para "X: ", junta os pseudo do
`getTradeStats()` e ordena por texto. Pseudo nunca recebe peso.

**`generate_query(params)` — os pesos:**

1. Resolve o slot (`SLOT_INVALID`, `SLOT_UNSUPPORTED`) e entra na referência temporária, com recálculo.
2. Pesos de atributo: `{stat, weightMult, label}` com peso > 0; vazio vira os de fábrica.
3. Item de teste: `Rarity: RARE / Stat Tester / <base do item ativo ou "Diamond">` (joia Radius: Time-Lost Sapphire,
   `Radius: Small`).
4. `calc_func, base_output = calcsTab:GetMiscCalculator()`; o valor de referência é o do slot **vazio**, × 1.000.
5. **Razão ponderada (WRO):** para cada atributo, `razão = min(novo/base, maxStatIncrease)` (padrão 2; base 0 conta como 1;
   base infinita dá 0; novo infinito dá o máximo); sem FullDPS, usa TotalDPS + TotalDotDPS + CombinedDPS; aplica a
   transformação e soma `razão × peso`.
6. **Cada modificador da categoria:** valor = `ceil((max − min) × q + min)`, com `q` = qualidade de afixo padrão do PoB2 (0,5
   se não houver; valor 0 é pulado); monta a linha (singular, plural ou texto do trade; inverte increased/reduced,
   more/less, slower/faster quando o valor é negativo), troca o `#` pelo número e **tira "(Local)"**, para o PoB2 ler como
   local do item (é a única separação entre local e global: as duas versões já têm ids diferentes no `QueryMods`); põe a
   linha no item de teste e mede `ganho = WRO × 1000 − referência`. Se `ganho > 0,01`, guarda `{tradeModId, text,
   modType, weight = ganho/valor, meanStatDiff = ganho}`.
7. Seções: Explicit (joia Radius, só as de raio), Implicit, Corrupted (menos com `include_corrupted = false`) e Rune (só com
   `include_runes = true`).
8. O ganho do item **atual** (`current_stat_diff`) usa as linhas dele no item de teste. Os pesos são ordenados por ganho e
   depois por peso. **Peso mínimo** = metade do ganho do item atual (ou o `min_weight` pedido), nunca negativo.

**`generate_query` — o corpo da busca:**

- Base: `category` do slot e `rarity: nonunique`. **Orçamento de complexidade** do site: 200 − 54 − 4 − 4 = **138**.
- Cada opção desconta 3: sem espelhados (`mirrored: false`, salvo `include_mirrored`), preço máximo (com a moeda, se houver),
  nível máximo, soquetes mínimos (`rune_sockets.min`).
- Cada AND/NOT desconta 4. Os filtros de peso entram em ordem enquanto o orçamento for pelo menos 8, 4 cada: com as opções de
  fábrica cabem **32** (a tela diz "até 35"). Sem peso e sem AND: `NO_MODS`.
- Corpo completo: `status` = tipo de anúncio (padrão `securable`), grupos `weight` (com `min` = peso mínimo), `and` e
  `not`, ordenado por `statgroup.0` decrescente.
- **Corpo anônimo:** arma → só `and`/`not`, ordenado por `dps` decrescente; o resto → grupo `count` com os até **12**
  modificadores de maior ganho (menos os AND/NOT), `min` 2 para joia e 3 para o resto, ordenado pelo primeiro `explicit.`
  escolhido (ou preço crescente).
- Devolve também o link completo (`https://www.pathofexile.com/trade2/search/poe2/<liga>/<consulta em Base64+gzip>`, com
  `?q=<json>` de reserva) e os 45 primeiros pesos, marcando quais entraram em cada corpo.

**`evaluate_results(params)` — simular os anúncios:**

1. **Anúncio → texto do PoB2** (igual ao `FetchResultBlock` do PoB2): raridade, nome, base, propriedades (Armour, Evasion,
   Energy Shield, Quality, Spirit, Charm Slots, Radius, Limited to), Item Level, `Sockets`, nível exigido, `Implicits: n`,
   as linhas de enchant (`{enchant}`), runa (`{enchant}{rune}`), implícitos, explícitos (com `{fractured}`, `{desecrated}`,
   `{crafted}`) e os estados (Mirrored, Corrupted, Twice Corrupted, Sanctified). O peso do anúncio vem do "Sum:" do
   primeiro pseudo.
2. Item que não lê ou não cabe no slot conta como filtrado.
3. **Runa e anoint** ("Copiar atual", "Manter do anúncio", "Remover"): copiar usa o `CopyAnointsAndAugments` do PoB2;
   remover runa troca por "None" as que não são presas ao soquete; anoint "Manter" devolve os enchants originais.
4. Calcula com `calc({repSlotName, repItem})`. **Pontuação** (`stat_value`) = WRO sem ×1.000 (um item igual ao atual dá a
   soma dos pesos, 1,5 de fábrica); por atributo, a variação percentual; `score_percent` = média ponderada; diferença de
   DPS e EHP em valor e em %.
5. Linhas de comparação do próprio PoB2 (`build:AddStatComparesToTooltip`): verde = positiva, vermelho = negativa.
6. **Preço em divine** pelas cotações recebidas (sem cotação, nada). **Link exato:** a consulta usada, com o peso do anúncio
   ±1 e o vendedor; no anônimo de arma, base + vendedor + preço exato + nível do item.
7. Cartão do item: dano físico e DPS (elemental, caos, total), crítico, ataques por segundo, recarga; Armour, Evasion,
   Energy Shield, Ward, Block; Spirit, Quality, requisitos, modificadores com as marcas, soquetes, nível, estados; ícone só de
   `https://web.poecdn.com/`.
8. Lista ordenada por `stat_value`, com quantos foram avaliados e filtrados.

**`parse_url({url})`** — avaliar um link do trade colado: aceita `…/trade2/search/…` com `?q=` ou com a consulta em
Base64+gzip no caminho (busca comum por id do servidor **não** funciona: "URL query payload could not be decoded…"); põe o
primeiro grupo `weight` na frente. Erros com `INVALID_URL`.

**O `trader.py`** carrega a ponte uma vez por estado Lua, garante a build e chama a ponte. Ele **refaz o grupo anônimo**
(mesma regra dos 12, a partir dos 45 pesos) e tem duas funções de recuo de complexidade que **nenhum código chama** (o recuo
que roda é o do `trade.cjs`). Constantes: 12 filtros anônimos, mínimo de 6 no recuo, peso mínimo 1e-4, ganho mínimo 0,01.

## 1.9 Busca de upgrades: o trade e a orquestração

**Caminho:** tela → `pob-trader:search-upgrades` → `trader_generate_query` → `TradeClient.searchUpgradesPaginated`
(`main/src/trade/trade.cjs`) → cotações do poe.ninja → `trader_evaluate_results`. O progresso vai à tela por
`pob-trader:progress`, em quatro etapas: `weights`, `searching`, `fetching` (página, total de páginas, quantos vieram) e
`evaluating`.

**Mudanças no cliente do trade:**

- A espera máxima pelo limite do site, de 1,5 s no app, passa a ser configurável; a busca de upgrades usa **15.000 ms**.
- Cache de 5 min, com a chave separando busca anônima e com sessão.
- Pedido de anúncios: de 1 a 10 ids em hexadecimal, `queryId` em `[A-Za-z0-9_-]`.
- Endereços: `POST /api/trade2/search/poe2/<liga>` e `GET /api/trade2/fetch/<ids>?query=<id>&realm=poe2`, em
  `www.pathofexile.com`.

**`searchUpgradesPaginated` passo a passo:**

1. Páginas entre 1 e 10; `maxFetch = páginas × 10`. Usa o corpo com sessão se houver sessão válida; senão, o anônimo.
2. **Até 8 tentativas** de busca, cada uma com 15 s de prazo. Nos erros: ordenação desconhecida vira preço crescente; **busca
   complexa demais** (400 com "too complex", "complexity", "exceeds" ou "too many") → no anônimo com peso, converte uma vez
   para `count` com os 12 maiores pesos; senão, corta os filtros pela metade (até 6, ajustando o `min`); com 6 ou menos,
   desiste. Depois de 8: "Consulta muito complexa para a API de Trade."
3. **Volta ao anônimo** se a busca com sessão falha por 401/403, por texto de login ou por complexidade (só os de login marcam
   a sessão como expirada).
4. **Ajuste do peso mínimo** (porte do `SearchWithQueryWeightAdjusted` do PoB2), até 4 voltas: entre `maxFetch` e 10.000
   resultados, para; abaixo de `maxFetch`, divide o mínimo por 2 (se for maior que 0,5) e busca de novo; 10.000 ou mais,
   baixa os 10 primeiros e sobe o mínimo para a média entre o maior peso e o mínimo.
5. **Ajuste do `count`**, até 3 voltas: alvo `min(20, maxFetch)`; baixa o `min` de 1 em 1.
6. Baixa os anúncios em lotes de 10. Se vieram menos que `maxFetch`, completa com os da busca anterior, mais larga.
7. Devolve id da busca, total, quantos baixou, os itens, a consulta final, se usou o anônimo, se a sessão expirou, se está
   autenticado e a liga.

**Orquestração** (`pob-ipc.cjs`): gera a consulta, busca, monta as cotações do poe.ninja (`rates[id] = valor em divine`,
sempre com `divine: 1`; erro devolve só esse) e avalia. Erro vira `TRADER_ERROR`. "Avaliar URL do Trade" manda o mesmo corpo
como normal e anônimo, sem ajuste de peso.

## 1.10 Sessão `POESESSID` (registro; fica fora do plano)

- **Guardar:** `<userData>/trade-session.bin`, cifrado com o `safeStorage` do Electron; recusa valor vazio, com espaço, quebra
  de linha ou `;`, com menos de 8 ou mais de 256 caracteres ("POESESSID inválido. Cole apenas o valor do cookie sem
  espaços."); sem cifragem disponível, recusa ("Criptografia local indisponível neste sistema.").
- **Usar:** cookie `POESESSID` em `.pathofexile.com` (seguro, só HTTP) numa partição só da memória (`poe-trade-api`), só para
  `www.pathofexile.com`. Mudar a sessão limpa o cache de busca.
- **Testar:** `GET https://www.pathofexile.com/character-window/get-characters?realm=poe2`. Resposta que não é lista ou
  401/403: expirada. Sucesso: a lista de personagens (`name`, `class`, `league`, `level`, `current`), usada para escolher a
  liga.
- **Entrar:** o botão abre `https://www.pathofexile.com/login` no navegador do sistema; o jogador copia o cookie pelas
  ferramentas do navegador (F12 → Application/Armazenamento → Cookies) e cola no app.
- **Com sessão,** segundo a PR, a busca usa até 35 filtros de peso (o código permite 32 com as opções de fábrica).

## 1.11 As telas

Descrição tirada dos componentes da tela (`renderer/src/web/compare/`, `renderer/src/web/tools/pob-*.component.*`,
`item-tiles`, `settings-*`, `hotkey-field`). Os textos aparecem aqui como a PR os escreveu, nos dois idiomas no
[Apêndice A](#apêndice-a--os-textos-da-pr). Nenhum deles foi conferido com o PoE2DB nem com o site de trade: isso é da C3.
Medidas em px de CSS, antes do zoom.

### O card no jogo

**Abrir e fechar.** O atalho próprio (`Shift+C`) só vale com o jogo em foco e ignora repetição em menos de 350 ms. Ele manda
o jogo copiar o item e espera até 1,5 s por um item na área de transferência; se o que chegar não for item, desiste. O popup
da omnikey some quando o card abre. A janela, o fechamento automático e a fixação estão em 1.7. Cada item novo fecha os
detalhes e volta ao slot recomendado.

**Tamanho de verdade.** O card é desenhado para 440 px. O zoom dele é o dos overlays × 0,9, e o dos overlays é
(altura da tela ÷ 1080) × 0,8 × a escala do HUD. Em 1080p, com escala 1, fica perto de 0,72: o card tem uns 317 px de
largura e o texto de 18 px aparece com uns 13. Em 1440p, uns 422 px; em 4K, uns 634.

**De cima para baixo:** barra do topo → cabeçalho do item → abas de slot → faixa do veredito → "Impacto na build" → avisos →
botão de detalhes → detalhes. O veredito vem **depois** do nome do item e das abas.

**Fundo:** degradê quase preto, borda marrom de 1 px que vira cobre quando o card está fixado, cantos de 10, sombra forte e um
fio de luz cobre no topo. Divisórias de 1 px entre as partes.

1. **Barra do topo**, em todos os estados, inclusive "calculando":
   - à esquerda, o ícone de espadas, "PoB2", "·" e o nome do perfil de build (cortado com reticências), e uma etiqueta com o
     contexto, `MAP` ou `BOSS`, crua, sem tradução;
   - à direita, dois botões de 26×26: **fixar** (ícone de alfinete; dica "Fixar card" ou "Desafixar card"; ligado, fica
     cobre) e **fechar** ("×").
2. **Estados**, numa caixa centralizada:

   | Estado | O que mostra |
   | --- | --- |
   | Calculando | Um círculo girando (uma volta a cada 0,8 s) e "Calculando impacto no PoB2..." |
   | Sem build | Título laranja "Nenhuma build PoB2 configurada" e o caminho até a tela de Ferramentas |
   | Item em português (código `UNSUPPORTED_GAME_LANGUAGE`, que vem do motor) | Título laranja "Item copiado em português" e a explicação de que o jogo precisa estar em inglês |
   | Outro erro | Título vermelho com a mensagem do motor, crua e em inglês (por exemplo "PoB2 engine is not initialized yet."), e embaixo o código em letra monoespaçada (por exemplo `WORKER_UNHEALTHY`) |
   | Resultado | As partes 3 a 8 |

3. **Cabeçalho do item:** nome na fonte de título (20 px, negrito) e a base embaixo (17 px), centralizados, os dois na cor da
   raridade.
4. **Abas de slot**, só quando o item cabe em **mais de um** lugar (Anel 1 e Anel 2, as duas armas, os encaixes de joia):
   pílulas que quebram linha. A ativa fica cobre. O slot **recomendado** ganha uma estrela "★" amarela antes do nome (a dica
   da estrela é "Recomendado"). O nome do slot vem do motor, sem tradução. Clicar troca **tudo** que está abaixo: cada slot
   tem o próprio veredito, as próprias métricas e os próprios detalhes. Começa no recomendado ou, sem ele, no primeiro.
5. **Faixa do veredito:**
   - o título do veredito na fonte de título (19 px, negrito), na cor do **tom**: verde, amarelo ou vermelho, conforme a
     tabela do Apêndice A; código desconhecido fica amarelo;
   - o texto vem da tradução `compare.verdict.<CÓDIGO>`; sem ela, o rótulo do motor; sem ele, o código com espaços no lugar
     de "_";
   - embaixo, a explicação do motor, quando houver;
   - e **sempre** a linha "Substituindo: **nome**": o item que sai; sem ele, a linha de base do motor; sem nada, "Slot vazio".
6. **"Impacto na build"**, quando há métricas ou notas:
   - o título de seção, no estilo de todos os títulos do card: fonte de título, 13 px, maiúsculas, cobre claro;
   - uma linha por métrica: o rótulo à esquerda e o valor à direita, em negrito, com números de largura fixa;
   - **só o valor tem cor:** vermelho se o estado do cap for `CAP_LOST`, `BELOW_CAP_WORSENED` ou `FURTHER_BELOW_CAP`, mesmo
     que a mudança seja positiva; senão, verde se positiva, vermelho se negativa, cinza-areia no resto;
   - a etiqueta vermelha "PERDA DE CAP" ao lado do rótulo quando o estado é `CAP_LOST`;
   - só com os detalhes abertos: uma nota curta sobre o cap ao lado do rótulo e uma linha com a faixa de valores embaixo da
     métrica;
   - depois das métricas, as notas curtas do motor.
   - **Quais métricas e como os números são escritos vêm prontos do motor** (rótulo e texto da diferença); o card não
     formata sinal, porcentagem nem casas. O formato exato não foi conferido. A descrição da PR cita DPS, EHP, vida, escudo
     de energia e resistências, com "+DPS" e "+EHP" de exemplo.
7. **Avisos**, sempre à vista e sem título: cada linha começa com "⚠", em laranja, ou vermelho quando a gravidade é
   `critical`.
8. **Detalhes:** um botão da largura do card, "Ver detalhes" ou "Ocultar detalhes" com a seta "⌄", que só aparece se houver
   o que mostrar. Aberto, uma área de até 240 px com rolagem própria: "Motivos principais" (lista), "Pontos negativos /
   Trocas" (lista em rosa-avermelhado; junta as trocas com o "por que não é melhoria"), "Correções na build" (lista em
   verde) e, sem título, as notas de confiança.

O motor manda mais do que o card mostra: `badges`, `best_slot_headline`, `confidence`, `verdict_reason`,
`why_section_title`, `tradeoff_title`, `warning_groups`, `baseline_meta`, `absolute_delta` e `percent_delta` ficam sem uso.

### A aba "Comparador PoB2"

**Onde fica:** um item novo **no topo** do menu lateral de Ferramentas, com o ícone de espadas. Ferramentas passou a abrir
nele (antes abria em Macros). Endereço `/ferramentas?tab=pob`, com `&sub=builds` ou `&sub=upgrade`.

**Topo, igual nas duas sub-abas:** o título "Comparador de Itens PoB2" com o ícone e uma frase embaixo; à direita, enquanto
houver qualquer operação do PoB2, uma pílula com o círculo girando e "Calculando impacto no PoB2..." (o mesmo texto para
detectar, carregar e avaliar); as sub-abas em pílulas, **"Builds & Teste"** (ícone de escudo) e **"Buscar Upgrade no
Trade"** (lupa); e uma faixa vermelha com o último erro do PoB2, com "×" para limpar (as mensagens vêm do motor, em inglês).

#### Sub-aba "Builds & Teste"

Duas colunas (1,05 : 0,95), uma só abaixo de 960 px de largura. Cada bloco é um cartão com título e ícone.

**Coluna da esquerda:**

1. **"Instalação do Path of Building (PoE2)"**
   - um selo: verde "PoB2 encontrado (v{versão})", verde "PoB2 validado" (sem versão conhecida, **e também antes de
     validar**) ou vermelho "Pasta inválida do PoB2."; ao lado, o caminho encurtado às três últimas pastas, com o caminho
     inteiro na dica;
   - sem pasta: "Nenhuma pasta do PoB2 selecionada."; com mais de uma instalação achada, uma lista para escolher;
   - os botões "Detectar PoB2" (só escolhe sozinho se ainda não havia pasta) e "Escolher pasta" (o seletor de pasta do
     sistema);
   - a lista **"Posição do card PoB2"**: "Perto do cursor" ou "Lateral (como o Price Check)". Fica aqui, não nas
     Configurações.
2. **"Perfis de build (PoB2)"**
   - no canto do título, o botão principal "Abrir .xml local": o perfil novo leva o nome do arquivo sem a extensão (até 50
     caracteres; sem nome, "Build PoB2"), vira o ativo e é carregado;
   - embaixo do título: "Perfis separados dos filtros de Mapas. Arquivos .xml locais atualizam sozinhos quando você salva no
     PoB2.";
   - a lista, com o ativo em cobre. Cada linha: o nome; embaixo, a origem ("XML local", "Código importado" ou "pobb.in"), a
     ascendência (ou a classe, quando a ascendência é "None"), "Nv. {nível}" e o caminho encurtado. Classe e nível só
     existem nos perfis vindos de código. Clicar na linha ativa o perfil e carrega a build;
   - em cada linha, **renomear** (vira um campo com um botão de confirmar; Enter também salva; até 50 caracteres; nome vazio
     é ignorado) e **excluir** (apaga **sem pedir confirmação**; nos perfis vindos de código ou pobb.in, apaga também o XML
     que o app gerou; se era o ativo, o próximo vira ativo);
   - lista vazia: "Nenhuma build adicionada. Importe um arquivo .xml do PoB2 ou cole um código/link pobb.in.";
   - a caixa de importação: "Nome da build (opcional)", uma área de três linhas para o código ou o link, e "Importar build"
     (desligado sem código). Se der certo, limpa os campos e ativa o perfil novo, com o nome digitado, o sugerido pela build
     ou "Build PoB2".

**Coluna da direita:**

3. **"Configuração ativa da build"**, só com um perfil ativo:
   - "Recarregar build" no canto do título;
   - "Contexto", com dois botões lado a lado: "Mapa (Clear)" e "Chefe (Pinnacle)";
   - as listas "Conjunto de itens", "Árvore de passivas" e "Loadout", cada uma **só quando há mais de uma opção**, com os
     nomes que estão na build.
4. **"Resumo da build carregada"**, só com a build carregada:
   - o nome da build e "· {habilidade principal}";
   - quadradinhos em duas colunas: "DPS principal", "EHP", "Vida", "Escudo de Energia" e, na largura toda, "Resistências (F /
     C / L / Caos)";
   - **números:** de 1 milhão para cima, "1.23M"; de 10 mil para cima, "12.3k" (sempre com ponto); abaixo, inteiro com o
     separador de milhar do sistema; sem valor, "—"; resistências como "75% / 75% / 75% / -60%", arredondadas.
5. **"Testar item copiado"**, sempre:
   - a nota de que o PoB2 só lê item copiado com o jogo em inglês;
   - uma área de quatro linhas para colar o item e "Avaliar item" (desligado sem perfil ou sem texto);
   - o resultado numa caixa: o título do veredito, **sempre cobre** (aqui não usa a cor do tom); as pílulas de slot, com
     "★ " visível antes do recomendado; e as linhas "rótulo … **diferença**", verde se positiva, vermelha se negativa;
   - se falhar, o resultado some e o erro vai para a faixa vermelha do topo.

O botão "Testar no Comparador" da outra sub-aba vem para cá, cola o item e já avalia. Abrir a aba sem pasta configurada
tenta detectar o PoB2 e carregar o perfil ativo.

#### Sub-aba "Buscar Upgrade no Trade"

De cima para baixo:

1. O painel da sessão `POESESSID` (1.10; fica fora do plano).
2. **Sem perfil ativo:** só um aviso laranja, "Selecione ou importe uma build na aba "Builds & Teste" para buscar upgrades no
   Trade.".
3. **Com perfil ativo:**
   - **Avisos** (a maioria com "×"): o erro em vermelho; o item vindo da omnikey que não cabe em nenhum slot (laranja); "Slot
     detectado automaticamente a partir do item sob o cursor: {slot}." (azul); a **referência temporária** (azul, quando o
     item da omnikey não está na build: "Referência temporária em memória: {item}", a explicação e o botão "Usar item da
     build" no lugar do "×"); e, depois de uma busca, o aviso de sessão expirada (laranja) ou o de modo anônimo (azul, um
     texto para armas e outro para o resto), os dois com "Abrir Busca Completa" e sem "×".
   - **Controles**, numa grade de colunas de no mínimo 170 px:

     | Campo | Tipo | Opções e padrão |
     | --- | --- | --- |
     | Slot do equipamento (duas colunas) | lista | Só os slots que a busca aceita, como "{slot} — {item equipado}". Padrão: Arma 1, ou o primeiro aceito |
     | Liga | lista | As ligas do site. Escolhida sozinha (abaixo); escolher à mão trava a escolha |
     | Tipo de anúncio | lista | Compra imediata (Instant buyout) (padrão) · Compra imediata + presencial · Presencial (online na liga) · Presencial (online) · Qualquer (inclui offline) |
     | Fetch Pages (×10) | número de 1 a 10 | Padrão 10; vazio ou 0 volta a 10. Cada página traz até 10 itens |
     | Ordenar por | lista | Stat Value (melhoria geral) (padrão) · Stat Value / Preço · Menor Preço · Maior DPS · Maior EHP · Soma Ponderada (ordem do Trade) |
     | Preço máximo (duas colunas) | número + moeda | Vazio é "Sem limite". Moedas: "Exalted Orb Equivalent" (padrão) e mais dez com o nome fixo em inglês (Exalted, Chaos e Divine Orb, Orb of Augmentation, Orb of Transmutation, Regal Orb, Vaal Orb, Orb of Annulment, Orb of Alchemy, Mirror of Kalandra) |

     **A liga escolhida sozinha:** com sessão, a do personagem que tem o nome da build; senão, a de um personagem da mesma
     classe ou ascendência com até 3 níveis de diferença; senão, a do personagem configurado no app; senão, a do personagem
     de nível mais alto fora de Standard e Hardcore. **Sem sessão** (o caso do plano): a liga salva na checagem de preço, a
     sugerida pelo site ou "Standard". Ligas SSF ficam de fora.
   - **Barra de ações:** à esquerda, "Filtros avançados" e uma pílula "Equipado: **{item}**" (ou "Equipado (temp)" com a
     referência temporária); à direita, "Abrir Busca Completa" (quando a última busca tem link) e o botão principal
     **"Buscar Upgrades"**. O **progresso aparece dentro do botão**: o círculo girando e o texto "Calculando pesos no PoB2…"
     → "Buscando anúncios no Trade…" → "Baixando página {page} de {pages}…" → "Simulando {n} itens no PoB2…".
   - **Filtros avançados**, quatro caixas:
     - **"Pesos de atributos (powerStatList)":** uma linha por métrica com um controle deslizante de 0,05 a 1 (passo 0,05),
       um número de 0 a 5 e um "×" (só com mais de uma linha). Padrão: "Full DPS" 1,0 e "Effective Hit Pool" 0,5. Embaixo,
       "Adicionar métrica…" (as métricas do PoB2 ainda não usadas; entram com 0,5). No canto, "Voltar ao padrão".
     - **"Restrições e comportamento":** "Min Weight" (vazio é automático, do PoB2); "Nível máximo" com "Usar da build";
       "Sockets vazios mín." de 0 a 6 (some para joia); "Tipo de Joia", Base ou Radius (Time-Lost), só para joia;
       "Comportamento de Runas" (copiar o atual, manter o do anúncio ou remover), só nos slots com runa; "Comportamento de
       Anoint", as mesmas opções, só para amuleto; e as caixas "Incluir mods corrompidos (Corrupted)" (ligada) e "Incluir
       itens espelhados (Mirrored)" (desligada).
     - **"Mods obrigatórios (AND) / bloqueados (NOT)":** um campo que filtra a lista de modificadores (até 120 opções; o que
       não é explícito ganha "({tipo})"), um "Min" e os botões "+ AND" e "+ NOT", até 5 de cada. Os escolhidos viram
       etiquetas verdes ("**AND** {texto} ≥ {mín}") e vermelhas ("**NOT** …"), cada uma com "×".
     - **"Avaliar URL do Trade":** cola um link `pathofexile.com/trade2/search/...` e simula os anúncios dele.
   - **Resultados**, depois da primeira busca:
     - **cabeçalho:** "Upgrades simulados no PoB2", "{total} anúncios encontrados em {liga} · {n} itens simulados", a
       confirmação verde de cópia (some em 2,2 s) e os botões "Ver pesos ({n})", "Copiar Link do Trade" e "Abrir Busca
       Completa";
     - **"Ver pesos"** abre uma gaveta com cada modificador e o peso (duas casas); os que entraram na busca completa ficam
       destacados em cobre;
     - **sem itens:** "Nenhum item compatível encontrado para este slot com os filtros atuais.";
     - **três colunas** (1,05 : 0,95 : 1; duas abaixo de 1120 px, com a comparação descendo; uma abaixo de 780 px):
       - **a lista** (até 540 px, com rolagem): na primeira linha, "{nome}, {base} ({preço})" na cor da raridade; na
         segunda, pílulas "SV {valor} ({±x.x%})", "DPS {±x.x%}" e "EHP {±x.x%}" (a de EHP só se a variação passar de
         ±0,05%). SV verde acima de 0 e vermelho abaixo; DPS e EHP verdes acima de +0,05, vermelhos abaixo de −0,05, cinza
         no meio. Porcentagem com uma casa, ponto decimal e "+" sempre que for ≥ 0 ("+0.0%"). Passar o mouse mostra o item
         nas outras colunas; clicar seleciona. Item com pontuação negativa fica com o nome mais apagado. Ao terminar a
         busca, o primeiro da ordem fica selecionado;
       - **o card do item**, no estilo do jogo: ícone, nome e base na cor da raridade; o tipo; as propriedades;
         "Sockets: N" e "Item Level: N"; "Requires …"; os mods de encantamento, runa, implícitos e explícitos, cada tipo
         numa cor (fraturado, profanado e criado com cor própria); e "Corrupted", "Mirrored" ou "Sanctified". Esses rótulos
         são fixos em inglês. Embaixo, os botões **"Buscar por {preço}"** (ou "Abrir anúncio no Trade" sem preço: copia o
         link da busca exata, abre no navegador e mostra "Link copiado!"), **"Copiar Whisper"** (só com whisper e preço que
         não seja "~b/o"), **"Testar no Comparador"** e **"Copiar texto do item"**;
       - **a comparação do PoB2:** "Equipando em {slot}:" e "substituindo {item}"; as linhas da dica de comparação do PoB2,
         verdes as positivas e vermelhas as negativas (as neutras viram subtítulos); sem linhas, "Sem diferenças
         mensuráveis nas estatísticas exibidas."; a "Composição do Stat Value", métrica por métrica; e "Preço listado:
         **{preço}**", com o id da moeda cru, como veio do site.

**Ordenação**, feita na tela, sem buscar de novo: Stat Value, do maior para o menor; Stat Value / Preço = SV − 0,1 × log10
(preço em divines), e item sem preço perde 10 pontos; Menor Preço, em divines, com empate decidido pelo SV; Maior DPS e
Maior EHP, também com empate pelo SV; Soma Ponderada, a ordem em que os itens chegaram (veja 1.13).

**Item vindo da omnikey:** carrega a build se precisar, detecta o slot, escolhe o tipo de joia, limpa os filtros AND e NOT,
cria a referência temporária se o item não está na build, mostra o aviso de slot detectado e **já roda a busca**. Trocar de
slot à mão desfaz a referência e os avisos e limpa os filtros AND e NOT.

A busca devolve e a tela não usa: `filteredOutCount`, `minWeight`, `currentStatDiff`, `fullFilterCount`, `anonFilterCount`,
`trader` e `indexed`.

### Fora da aba

- **O quinto botão da omnikey:** a lupa e "Buscar Upgrade". Aparece no popup de item comum, nunca no de pedra-guia ou mapa
  nem com erro de idioma, e só com a função ligada. A grade deixou de ter quatro colunas fixas e passou a se ajustar
  (colunas de no mínimo 100 px). O clique passa o item pelo tradutor de itens do app (o mesmo que o Craft usa), fecha o
  popup, mostra a janela principal (por cima do jogo, se ele estiver em foco) e abre a sub-aba de busca, que roda sozinha.
  O `Shift+C` manda o texto cru, sem traduzir.
- **Configurações → Overlays:** uma linha "Comparação PoB2" ("Overlay com impacto de DPS, EHP e resistências no PoB2."),
  com o link "Ajustes" para a aba e o interruptor que liga a função. Desligada, o atalho não é registrado e o quinto botão
  some; a aba continua.
- **Configurações → Checagem de preço:** o grupo da sessão `POESESSID` (fora do plano).
- **Configurações → Atalhos:** "Comparar item no PoB2" no grupo do jogo, logo depois da Omnikey. O campo de atalho passou a
  recusar tecla já usada por outra ação, sem diferença entre maiúsculas e minúsculas: não grava, deixa a borda vermelha e
  mostra "Tecla já usada em "{nome da outra ação}".", por 4 s.
- **Configurações → Sobre:** uma linha fixa, sem tradução, com o aviso de copyright do ExileLens (MIT).

### Cores, letras e medidas

Para a C3 saber o que trocar por token. A PR usa os tokens do app antigo e, no card, muita cor escrita à mão.

- **Tokens:** cobre `#c98a52` (borda do selecionado: card fixado, sub-aba, perfil e candidato ativos); cobre claro `#d0a36c`
  (ícones, títulos de seção, valores destacados, pesos, preço); verde `#7fd18b`, amarelo `#e8d36a`, laranja `#f0a04b` e
  vermelho `#ec6a5a`, os mesmos valores dos tokens `OK`, `EDGE`, `WARN` e `DANGER` do `theme.rs`; azul `#9cc0f0` (o `BLUE`),
  escrito à mão nos avisos informativos. As seleções translúcidas usam `rgba(194,122,67,…)`, que é o `COPPER` de hoje.
- **À mão, no card:** texto `#f3ede4`, seis tons de cinza-areia (um deles, `#a99b87`, é o `MUTED`), rosa `#f0a499` na lista
  de perdas e a estrela `#f1c453`.
- **Raridade**, em três jogos de cor diferentes:

  | Raridade | Card no jogo | Lista do trade | Card do item no trade |
  | --- | --- | --- | --- |
  | Normal | `#e6e6e6` | cor do texto | `#e8e2d6` |
  | Mágico | `#9d9dff` | `#8888ff` | `#8888ff` |
  | Raro | `#ffef7a` | `#ffff77` | `#ffff77` |
  | Único | `#f08a3e` | `#ff8a32` | `#ff8a32` |

- **Letras:** Cinzel (a fonte de título) no nome do item, no veredito, nos títulos de seção e nas etiquetas; Source Sans 3 no
  resto; monoespaçada no código de erro e nos caminhos.
- **Tamanhos no card:** base 18; nome do item 20; veredito e título de estado 19; métrica e base do item 17; explicação 16;
  abas, avisos, listas, "Substituindo" e o botão de detalhes 15; pílula do topo 14; títulos de seção e código de erro 13;
  etiquetas 11. Cantos: cartões 12, caixas 10, linhas 9, pílulas redondas.

## 1.12 Config, atalhos, área de transferência, empacotamento e documentos

- **Config** (`ipc/models.ts`, `config.service.ts`): `hotkeys.pobCompare = "Shift+C"`; seção
  `pob = {enabled: true, pobPath: "", activeProfileId: "", profiles: [], overlayPosition: "cursor"}`; `version` de 8 para
  **9**. A migração mantém o `pobCompare` se não colidir com outro atalho; senão usa o primeiro livre entre `Shift+C`,
  `Ctrl+Shift+C` e vazio.
- **Registro dos atalhos** (`main/src/shortcuts/hotkeys.cjs`): a primeira ação que pega uma tecla ganha; as seguintes vão para
  o log como "atalho conflito". Ordem: hideout, Escape, macroMenu, regexMenu, priceLocked, priceCheck, pobCompare, prev, next,
  pause, omnikey, toggleHud. Ligar ou desligar `pob.enabled` registra tudo de novo.
- **Campo de atalho:** recusa tecla já usada por outra ação ("Tecla já usada em "{other}".", por 4 s).
- **Área de transferência** (`clipboard-watch.cjs`): também lê quando há comparação pendente; texto que não é item cancela; o
  monitor liga também com `pob.enabled`.
- **Empacotamento:** `scripts/build-pob-sidecar.ps1` (PyInstaller, `--onedir` ou `--onefile`, com o `runtime/lua` do ExileLens
  e o `trader_bridge.lua`, sem PySide6, Qt, tkinter, matplotlib nem as partes de interface do ExileLens); script npm
  `build:sidecar`, rodado antes dos pacotes; `extraResources` leva `main/pob-sidecar/dist/pob-sidecar` para `pob-sidecar`.
- **Documentos:** `NOTICE.md` com os links do ExileLens e do PathOfBuilding-PoE2 e a licença MIT do ExileLens ("Copyright (c)
  2026 ExileLens contributors"); README com "Comparador PoB2 & Trade"; `docs/SEGURANCA.md` dizendo que a avaliação é local,
  em memória, sem alterar o `.xml`, e que o `POESESSID` é opcional, cifrado e só vai ao site oficial; `.gitignore` com as
  pastas do sidecar, `*.py[cod]`, arquivos de sessão do trade, `*.enc`, `.env*`, `debug.log` e `test_*.cjs`.

## 1.13 Defeitos e pontas soltas vistos na leitura

Não confirmados rodando; servem de alerta para quem reimplementar.

- **pobb.in:** o corpo baixado de `/raw` vai direto ao leitor de XML. O próprio PoB trata o `/raw` do pobb.in como código de
  exportação (Base64); se for isso que o site devolve, a importação por link falha com `INVALID_INPUT`.
- **Shift+C não traduz** o item em português (só o botão da omnikey traduz): com o jogo em português, o card sempre mostra o
  aviso de idioma.
- **"Até 35 filtros"** na tela, mas o código monta no máximo 32 com as opções de fábrica (33 incluindo espelhados).
- O recuo de complexidade do `trader.py` existe mas não é chamado; o grupo anônimo é montado duas vezes (Lua e Python).
- XML colado na caixa de código vira perfil `xml` com arquivo em `pob-builds`, e esse arquivo fica órfão ao apagar o perfil.
- Uma busca de upgrades em andamento (até 240 s por etapa) atrasa o Shift+C, porque a fila do sidecar é única.
- Depois de um prazo estourado, a saída do processo morto ainda é tratada como "inesperada" e sobrescreve o último erro.
- O timeout de leitura do pobb.in cai em `SIDECAR_ERROR`, não em `INVALID_INPUT` (dedução pela regra de mapeamento).
- `parse_url` aceita qualquer host e devolve a liga ainda codificada (pode codificar duas vezes).
- O caminho "Megalomaniac" da avaliação nunca é ligado; o `isAnonymous` mandado à ponte é ignorado.
- A ordenação "Soma Ponderada (ordem do Trade)" mantém a ordem recebida, que já é a do `stat_value`, não a do site.
- Uma sessão marcada como expirada só volta a valer depois de salvar de novo ou de um teste de personagens que dê certo.
- Tudo é Windows: `.exe`, `.venv/Scripts/python.exe`, PowerShell, `user32` para teclas.

---

# Parte 2 — Como trazer para o app

## 2.1 O recorte

**Entra:** o comparador (card no jogo e tela), a busca de upgrades no trade sem login, as melhorias de qualidade (perfis,
presets, vários slots, testar item colado, entrada pela omnikey), item copiado em português.

**Fica fora:**

- **Espelho no OBS** (`#/compare`): fora do escopo do app desde 30/11/2026.
- **Login** (o `POESESSID` da PR). O PoB2 faz login no trade por OAuth com a identidade registrada dele (`client_id=pob`,
  em `Classes/PoEAPI.lua`); o Guia não pode se passar por ele, e registros novos de app na GGG estavam suspensos
  ([POLITICAS_GGG.md](POLITICAS_GGG.md), seção 5). O cookie da PR dá acesso à conta, e o app promete "sem login nem cookies"
  ([PRIVACIDADE.md](PRIVACIDADE.md)). Sem login, faz-se o que a PR faz no modo anônimo.
- **Python e o ExileLens em tempo de execução.** A lógica dele pode inspirar (MIT), mas não roda aqui.

## 2.2 O que o Guia já tem

| Precisa | Já existe | Onde |
| --- | --- | --- |
| Copiar o item sob o mouse com uma tecla, só com o jogo em foco | A omnikey | `gde-platform` (`copy_item`), `gde-ui/src/ingame.rs` |
| Item de cliente em português em inglês | A tradução da checagem de preço (856 de 858 linhas acham o modificador) | `gde-core/src/item/lang.rs` |
| Ler o item copiado | O leitor de item | `gde-core/src/item/mod.rs` |
| Buscar e baixar anúncios no site público | O cliente do trade, com os limites lidos dos cabeçalhos, cache e lista fechada de hosts | `gde-net/src/trade.rs`, `gate.rs` |
| Preço em divine | Os preços do poe.ninja, já baixados | `gde-net/src/trade.rs` (`NinjaPrices`) |
| Avisar atalho repetido | Os conflitos de atalho | `gde-core/src/hotkeys.rs` |
| Um overlay novo por cima do jogo | O processo `--overlays`, com o popup de item e a janela de preço | `gde-ui/src/overlays/` |
| Um processo à parte que cai sozinho e volta | O próprio `--overlays` | `gde-ui/src/overlays/process.rs`, `wire.rs` |
| Ler e gravar a config sem perder chave | O `extra` de cada seção | `gde-core/src/config.rs` |

## 2.3 De onde vem cada peça

| Peça | Vem de | O que fazer |
| --- | --- | --- |
| Rodar o PoB2 em Rust | **Rusty PoB** (MIT) | Levar, com crédito: `pob/api/paths.rs`, `compression.rs` (`Inflate`/`Deflate`), `lua.rs` (`LoadModule`, `PCall`), `general.rs`, `callback.rs`, `console.rs`, `pob/modules/luazip`, o modelo do `create_lua`/`launch` de `pob.rs` e o `load_lua_file` de `util.rs`, que tira o cabeçalho `#@` dos arquivos do PoB2 (o LuaJIT novo não aceita). Nenhum desses usa `unsafe` |
| As funções de desenho, sem desenhar | **PoB2**: `HeadlessWrapper.lua` e `_SimpleGraphic.def.lua` | Levar uma cópia própria dentro do app (MIT), para não depender da versão do jogador |
| `lua-utf8` | — | Escrever: o PoB2 só usa `utf8.reverse` (`Modules/Common.lua`) e, na caixa de texto, `utf8.match` e `utf8.next`. O `luautf8-rs` do Rusty PoB **não tem licença** e não entra |
| Item melhora a build? | **PoB2**: a conta do tooltip, `build.calcsTab:GetMiscCalculator()` e `calcFunc({ repSlotName = slot, repItem = item })` (`Classes/ItemsTab.lua`) | Uma ponte Lua pequena que devolve o antes/depois por slot |
| O que buscar (os pesos) | **PoB2**: `Classes/TradeQueryGenerator.lua` (preso às janelas do PoB2: popup e corrotina por quadro) | Um piloto sem tela (ver 2.4, "Pesos da busca") |
| Buscar e baixar anúncios | **Guia** (`gde-net`) | Busca em lote com progresso |
| Simular cada anúncio | **PoB2**: a mesma conta do comparador | Converter o anúncio em texto de item do PoB2 |
| Veredito, card, telas, perfis, presets, entrada pela omnikey | **Guia** | Desenho na C3, código na C4 e C5 |

**O que não levar do Rusty PoB:** a parte de tela (janela, `wgpu` 30, fontes, desenho), onde fica o `unsafe` dele; o
`Lua::unsafe_new`, que só existe para carregar módulos em C; o `luacurl` (libcurl em C; o `HeadlessWrapper` já desliga o
`lcurl`); o `luautf8-rs` (sem licença); o `reqwest` (o Guia usa o `ureq`).

## 2.4 Possibilidades de implementação

Cada decisão com as opções, o que pesa e a recomendação. As marcadas **(decidir)** esperam o mantenedor.

### Motor: como rodar o PoB2

| Opção | A favor | Contra |
| --- | --- | --- |
| **A. O Guia hospeda o PoB2, com o código do Rusty PoB** (recomendada) | Rust puro, sem Python; números iguais aos do PoB2; o Guia controla prazos, memória e quedas | O Guia mantém a ponte quando o PoB2 muda por dentro |
| B. Pedir ao Rusty PoB um modo sem tela e chamá-lo | O autor dele mantém a parte do motor | Depende do ritmo de outro projeto; o Flatpak dele isola arquivos e processos; o jogador precisaria tê-lo instalado |
| C. O sidecar em Python da PR | Pronto | Só Windows (`lua51.dll` por `ctypes`); Python não entra no app |
| D. Reescrever as contas do PoB2 em Rust | Nenhuma dependência | Inviável: o motor de cálculo do PoB2 tem centenas de milhares de linhas e muda a cada liga |

### Onde o PoB2 está

O Guia usa o próprio LuaJIT, então só precisa do código Lua do PoB2. Procurar nesta ordem:

1. A pasta do **Rusty PoB**: `~/.local/share/RustyPathOfBuilding2/` (instalação normal) ou, pelo Flatpak
   (`community.pathofbuilding.PathOfBuilding`), a mesma pasta dentro de `~/.var/app/<id>/data/` (a conferir). Tem a
   `Launch.lua`, o `src/` inteiro do PoB2 e as bibliotecas Lua em `lua/`. As builds do jogador ficam em `userdata/`. O
   próprio Rusty PoB mantém o código atualizado e tem uma tabela de versões que ele aceita (`meehl/rusty-pob-manifest`).
2. O **PoB2 pelo Wine, Proton ou Lutris**: a pasta do instalador dentro do prefixo, ou a versão portátil.
3. Um **`git clone`** do PathOfBuilding-PoE2 (layout `src/` + `runtime/lua/`).
4. **(decidir)** O **Guia baixar o PoB2 sozinho**, do jeito que o Rusty PoB faz (o pacote da tag no GitHub, extraindo só o
   `src/` e o `runtime/lua/`). Funciona para quem não tem PoB nenhum, mas põe um endereço novo na lista do app
   (`codeload.github.com`) e um download que não foi medido.

A validação lê o `manifest.xml` (a versão) e procura a `Launch.lua`.

### Processo

| Opção | A favor | Contra |
| --- | --- | --- |
| **Processo à parte, sob demanda** (`guia-do-exilado --pob`; recomendada) | Memória volta toda ao sistema ao fechar (sem o `malloc_trim`, que pede `unsafe`); queda do LuaJIT não derruba o app | Um protocolo a mais (JSON, uma linha por mensagem, como a PR) |
| Dentro do processo principal | Mais simples | A bandeja (28 a 39 MB hoje) carregaria o estado do PoB2; uma queda leva o app |
| Dentro do processo dos overlays | Perto do card | Mesmo problema de memória, e o processo dos overlays é dispensado com o jogo fechado |

### `unsafe`

O workspace proíbe `unsafe`. Primeiro tentar o `Lua::new()` (modo seguro do `mlua`) com os módulos registrados em Rust. Se o
PoB2 pedir alguma biblioteca que o modo seguro não abre (a `Launch.lua` chama o `jit.opt.start`; conferir também `debug` e
`ffi`), dar uma versão mínima em Rust. Último recurso **(decidir)**: um crate de exceção só para isso, como o que o Windows vai
ter.

### Veredito

| Opção | A favor | Contra |
| --- | --- | --- |
| **Regra própria e curta no `gde-core`** (recomendada) | Testável sem PoB2; poucas faixas, fáceis de ler no meio da luta | Menos nuance que o ExileLens |
| Portar a decisão do ExileLens (MIT) | Os 23 níveis e as explicações da PR | ~1,3 MB de Python em `exilelens/items/`; muda a cada versão dele |
| Só os números, sem veredito | O mais simples | O jogador tem que interpretar |

**Decidido na C3 (04/12/2026): a regra própria, com quatro faixas**, cada uma com o motivo numa frase embaixo e a borda do
card na cor dela. Os 23 níveis da PR (Apêndice A) caem assim:

| Faixa | Token | Quando | Os níveis da PR que ela cobre |
| --- | --- | --- | --- |
| Melhora | `OK` | A build ganha sem perder nada que importe | os oito verdes, de `STRONG_UPGRADE` a `BUILD_FIX` |
| Troca | `EDGE` | Ganha numa coisa e perde em outra | `TRADEOFF`, `POTENTIAL_UPGRADE`, `POTENTIAL_DOWNGRADE` |
| Quase igual | `MUTED` | Diferença pequena demais para importar (menos de 1% no canvas) | `SIDEGRADE`, `NO_CHANGE` |
| Piora | `DANGER` | A build perde, fica abaixo do máximo de resistência ou não atende o requisito | `MINOR_DOWNGRADE` a `STRONG_DOWNGRADE`, `UNSAFE`, `BLOCKED`, `NOT_VIABLE` |

`UNCERTAIN`, `UNRESOLVED` e `NOT_EVALUATED` não viram faixa: viram os estados do card (linhas do item não lidas, PoB2 sem
resposta, nenhuma build). Os limiares ficam numa tabela só, na C4.

### Pesos da busca

| Opção | A favor | Contra |
| --- | --- | --- |
| Fazer como a PR: refazer a conta do `TradeQueryGenerator` com as funções do próprio PoB2 (`QueryMods`, `GetMiscCalculator`, razão ponderada), sem tocar nas janelas dele (seção 1.8) | Já resolve o slot, o item temporário, o orçamento de complexidade, runas e anoint; dá para partir do `trader_bridge.lua`, com crédito | 1.680 linhas que repetem lógica do PoB2 e precisam acompanhar cada mudança dele |
| Chamar o `TradeQueryGenerator` do PoB2 e rodar a corrotina dele até o fim, sem abrir popup | Segue o PoB2 de perto; menos código nosso | Ele abre popup e lê controles da tela; pode não dar sem mexer nele |
| Pesos fixos por tipo de modificador | Sem PoB2 na busca | Não é "a sua build"; pior resultado |

**Recomendado:** decidir na C1. Tentar primeiro chamar o `TradeQueryGenerator`; se ele não rodar sem as janelas, seguir o
caminho da PR, com um piloto menor (só o que a tela usa).

### Busca no trade

| Opção | Situação |
| --- | --- |
| **Site público, sem login, pelo `gde-net`** (recomendada) | É o que a checagem de preço já faz, como o Exiled Exchange 2 |
| `POESESSID` (a PR) | Fora: cookie da conta, contra a promessa de privacidade |
| OAuth com o `client_id=pob` | Proibido: é a identidade do PoB2 |
| OAuth próprio | Registros novos estavam suspensos |

**Lote (decidir):** a PR busca até 10 páginas (1 busca + 10 pedidos de anúncios), mais até 4 buscas de ajuste do peso e
a complementação, espera até 15 s por pedido e tenta até 8 vezes quando o site diz que a busca é complexa demais (seção
1.9). O app hoje não enfileira espera acima de 1,5 s, e erro 4xx conta como pedido inválido para a GGG. Recomendado: 3
páginas de fábrica e 5 no máximo; dentro do lote, esperar é permitido, com progresso ("página 2 de 3") e botão de parar;
mandar a busca já dentro do orçamento de complexidade (a ponte da PR já calcula: 138 de 200), em vez de errar e cortar; no
máximo uma nova tentativa; no máximo 2 buscas de ajuste.

### Entrada no jogo

O `Shift+C` de fábrica da PR não serve aqui: no COSMIC, o atalho do sistema consome a tecla em todos os programas, e ninguém
mais digitaria C maiúsculo (o `Ctrl+D` já tem esse efeito; ver [STATUS.md](STATUS.md)). E em tela cheia os botões do popup da
omnikey apagam, porque o clique não chega.

| Opção | A favor | Contra |
| --- | --- | --- |
| **Atalho sem tecla de fábrica + botões novos no popup da omnikey** (recomendada) | Igual à PR, sem roubar tecla | Em tela cheia, só o atalho funciona |
| Faixa de veredito no próprio popup da omnikey, para equipamento | Funciona em tela cheia sem tecla nova | Roda o PoB2 a cada omnikey em equipamento: medir na C1 |

**Decidido na C3 (04/12/2026): a primeira.** O atalho "Comparar no PoB2" vem sem tecla de fábrica, e o popup da omnikey
ganha uma segunda linha de botões, sob o rótulo "Na sua build": "Comparar no PoB2" (abre o card) e "Buscar upgrade" (abre a
janela do Guia na busca, já rodando para o slot do item). Só para equipamento e só com a função ligada. Em tela cheia os
dois apagam, como os de site, e o aviso do topo diz a tecla do card. A faixa de veredito no popup fica de fora.

**Item que cabe em mais de um slot** (anel, joia, arma de uma mão; decidido em 04/12/2026): o card abre no slot recomendado,
com uma linha por slot e o veredito de cada um. Apertar o atalho de novo, com o mouse no mesmo item, mostra os detalhes do
próximo slot (Ring 2 → Ring 1 → Ring 2). Em outro item, o atalho compara o item novo. É uma tecla para uma ação, e funciona
em tela cheia, onde o clique não chega.

### Onde fica a tela **(decidido na C3)**

**Aba própria no cabeçalho, "PoB2", entre Craft e Economia** (escolhida em 04/12/2026), com as subabas Comparar e Buscar
upgrade, como o Craft. A subaba Ferramentas → PoB2 (Alpha) da C2 sai de Ferramentas quando a aba nascer, na C4.

### Recarregar a build

Recomendado: conferir a data do `.xml` antes de cada avaliação (barato, sem vigia de arquivo, como o `Client.txt`). A
alternativa, um vigia de arquivo, acrescenta dependência e thread sem ganho visível.

### Config

Usar **os mesmos nomes de chave da PR** (`pob` e `hotkeys.pobCompare`), sem mudar o `version`: o `config.json` é dividido com
a 0.6.0 e, se a PR entrar no `upstream`, os dois apps concordam. Chave desconhecida volta intacta, como sempre.

### `pobb.in` **(decidir)**

Pôr `pobb.in` na lista de hosts (só `https://pobb.in/<id>/raw`, até 5 MB, sem seguir redirecionamento, como a PR) ou aceitar
só o código colado. Recomendado: pôr, conferindo antes o que o `/raw` devolve. A PR trata a resposta como XML, mas o PoB2 a
trata como código de exportação (seção 1.13); o mais seguro é aceitar os dois.

## 2.5 As fases

### Fase C1 — Prova: o PoB2 rodando dentro do Rust · P a M

Sonda descartável em `poc-rust/`, fora do repositório, como as da migração.

- [ ] `mlua` (LuaJIT, recurso `vendored`) com as peças do Rusty PoB da seção 2.3, no modo seguro.
- [ ] O `lua-utf8` mínimo (`reverse`, `match`, `next`).
- [ ] Subir o PoB2 pelo `HeadlessWrapper.lua`, com o código da pasta do Rusty PoB e com um `git clone`.
- [ ] Carregar três builds reais (ataque, magia, minion) e ler DPS, EHP, vida, escudo de energia e resistências.
- [ ] Trocar um item na memória pela conta do tooltip e ler o antes/depois.
- [ ] Rodar o `TradeQueryGenerator` de um slot até o fim, sem popup, e ler os pesos.
- [ ] Medir: tempo para subir o PoB2, tempo por item, memória do processo (bancada de `poc-rust/medidas/`).
- [ ] Ver se o modo seguro basta (`jit`, `debug`, `ffi`).
- [ ] Tentar a compilação cruzada para Windows (o LuaJIT compila em duas etapas e pode dar trabalho com o `mingw`).

**Aceite:** os números das três builds iguais aos que o PoB2 mostra; os pesos de um slot saindo; tempos e memória anotados
aqui. Se não fechar, a função para aqui, com o motivo escrito.

### Fase C2 — O motor no app · M

- [x] Crate `gde-pob`: o hospedeiro da C1, as pontes Lua embutidas (`include_str!`) e o laço do `--pob`.
- [ ] No app: subir o `--pob` na primeira comparação; fila, prazo por operação, reinício depois de queda, fechar depois de
      alguns minutos parado. A janela principal conversa com ele numa thread, como o `net_task`, sem assíncrono.
      **Feito:** tudo isso no cliente (`gde-pob/src/client.rs`), testado com o processo de verdade. **Falta:** a thread
      da janela principal, que vem com a primeira tela que compara (C4 ou a subaba).
- [x] Achar e validar o PoB2 (`gde-platform`, ao lado do `poe_paths.rs`), com a versão.
- [ ] Perfis: `.xml` (com a data conferida antes de cada avaliação), código Base64 (decodificar no `gde-core`: Base64 de URL +
      zlib, com limite de tamanho) e `pobb.in` (`gde-net`, se aprovado). **Feito:** o `.xml`, recarregado quando a data ou o
      tamanho mudam.
- [ ] Presets: contexto Mapa/Chefe, conjunto de itens, árvore e loadout.
- [x] Avaliar um item: antes/depois em cada slot compatível.
- [ ] Seção `pob` e `hotkeys.pobCompare` na config, com os nomes da PR. **Feito:** a seção `pob` com o `pobPath`.

**Testes:** `cargo test -p gde-core pob` (código, perfis, config) e `cargo test -p gde-pob` com um PoB2 de mentira (um Lua
pequeno que imita as respostas). O teste com o PoB2 de verdade fica `#[ignore]`, rodado à mão com a pasta numa variável de
ambiente.

**Aceite:** pelo exemplo de linha de comando, carregar uma build e avaliar um item copiado, nos dois idiomas do jogo; o
processo fecha sozinho; a config da 0.6.0 continua intacta.

### Fase C3 — Design: as telas no canvas, adaptadas ao app · P a M

No **modo design** (o canvas Design do claude.ai), do jeito já aprovado para a janela de preço e os overlays: cada prancheta
com a tela da PR ao lado das propostas e uma nota laranja "o que mudou" por linha. Depois de aprovado, o desenho vai para o
Rust nas C4 e C5. A descrição das telas da PR está na Parte 1; as capturas, nos links da seção 1.1.

**Entradas:** o design system do app (tokens iguais aos de `gde-ui/src/theme.rs`; o `hud.md` tem as regras do que fica por
cima do jogo), os canvas "Janela de preço — redesenho" e "Overlays — redesenho" (os links ficam fora do repositório, na
memória do assistente) e as capturas de hoje do popup de item e da janela de preço.

**Pranchetas:** (1) o card no jogo, em todos os estados (calculando, veredito, vários slots, sem build, PoB2 não achado, item
em português com linhas não lidas, erro do motor, tela cheia); (2) o popup da omnikey com a entrada nova; (3) a tela do
comparador (pasta do PoB2, perfis, configuração ativa, resumo, testar item); (4) a busca de upgrades (filtros, progresso do
lote, lista, card do candidato).

**Propostas, decididas no canvas:**

- [x] O card é da mesma família da janela de preço e do popup de item: a mesma moldura, a varredura de abertura
      (`ornaments::sweep`) e a borda na cor do veredito, com os tokens que já existem (`OK`, `EDGE`, `WARN`, `DANGER`,
      `MUTED`).
- [x] Poucas faixas de veredito no lugar dos 23 níveis, com o motivo escrito embaixo.
- [x] Diferença com sinal e seta, não só cor (`+12% ▲`, `−4% ▼`), números alinhados. Na tela, a seta é o chevron de traço
      pequeno (`widgets::delta_mark`), não o caractere: ver o ajuste dos resultados na C5.
- [x] Nada que dependa de clique para o essencial: em tela cheia o clique não chega. Veredito, as três maiores diferenças e o
      slot aparecem sem clicar; trocar de slot e abrir detalhes também pela tecla.
- [x] Onde fica a tela (aba própria ou Ferramentas): desenhar as duas. Escolhida a aba própria.
- [x] Textos: o que tem equivalente no site de trade usa o texto do site (tipos de anúncio etc.; conferir no `data/filters`
      em PT e EN); nome do jogo segue o PoE2DB e vai marcado com `{game:...}` dentro de texto da interface; termos que só
      existem no PoB2 (DPS, EHP, Item Set, Tree Set, Loadout) ficam com o nome do PoB2 entre parênteses, porque o jogador vai
      procurá-los no PoB2, que só tem inglês; o "PERDA DE CAP" vira uma frase com as palavras do jogo; "Fetch Pages" e
      "Stat Value" saem.
- [x] Só tokens: nenhuma das 83 cores e 325 medidas da PR vem para o Rust (`Theme::px` e `theme.rs`). Faltando um token, ele
      nasce no `theme.rs` e no design system juntos.
- [x] Movimento só como acontecimento (o card aparecendo, o veredito chegando); enquanto calcula, uma nota no topo, como a de
      "carregando" da janela de preço.
- [x] A mesma régua de escala do HUD (`BASE_SCALE` e `DESIGN_SCALE`).

**Aceite:** o canvas aprovado, com a lista de chaves de texto (PT e EN) e, para cada nome do jogo, de onde ele veio.

**Feita: canvas aprovado em 04/12/2026.** As escolhas: aba própria, popup A, as quatro faixas, e o atalho de novo no mesmo
item mostra o outro slot. A lista de textos é o [Apêndice B](#apêndice-b--os-textos-do-app-c3).

### Fase C4 — O comparador: a tela e o card no jogo · M

- [x] A regra do veredito no `gde-core`: números antes/depois por slot → faixa, motivos e alertas (resistência abaixo do
      máximo, requisito não atendido, linhas do item não lidas). Limiares numa tabela só.
- [x] Item em português pelo `item/lang.rs`, com as linhas não traduzidas contadas e mostradas no card.
- [x] O card no `--overlays` (pelo `wire.rs`), com o desenho da C3: mora na janela de preço (o mesmo lugar e o mesmo jeito
      de fechar), em vez de um overlay novo.
- [x] A entrada escolhida na C3. Uma tecla do jogador = uma ação: copiar o item é a única ação no jogo.
- [x] A tela: pasta do PoB2, builds, resumo da build, testar item colado. **Os perfis e a configuração ativa (Item set, Tree
      set, Loadout) ficaram para depois.**
- [x] Textos em `assets/i18n/app/pob.*.lang`, a mesma chave nos dois.

**Testes:** `cargo test -p gde-core veredito`, os itens em português de `crates/gde-core/tests/itens/` passando pela
tradução, e capturas (`GDE_SNAPSHOT_DIR` + `GDE_TAB`) do card e da tela nos dois idiomas.

**Aceite:** o card abre por cima do jogo (em janela comum) com o mesmo veredito do item colado na tela, nos dois idiomas do
jogo.

### Fase C5 — A busca de upgrades no trade · M a G

- [x] No motor: o piloto do gerador de busca (pesos por slot, item sob o mouse equipado só na memória e desfeito depois) e a
      avaliação dos anúncios (anúncio → texto de item do PoB2 → antes/depois).
- [x] No `gde-core`: a montagem da busca anônima (contagem, não pesos: ver o Andamento), o orçamento de filtros, o recuo (no
      máximo uma nova tentativa), o ajuste (no máximo 2), a ordenação (ganho, ganho por preço, menor preço, maior DPS, maior
      EHP) e a conversão de preço pelos preços do poe.ninja.
- [x] No `gde-net`: o lote pelos mesmos limites da checagem de preço, esperando o que o site manda (até 60 s), com
      progresso, botão de parar e o limite de páginas; 429 encerra com o que chegou.
- [x] A subtela com o desenho da C3: filtros, progresso, lista, card do candidato, "Buscar por <preço>" (uma busca do mesmo
      vendedor, base e preço, aberta no site) e "Abrir em Comparar". **Fora:** "Outra conta do PoB2", "Exigir ou proibir
      um modificador" e "Avaliar uma busca sua".
- [x] O botão "Buscar upgrade" no popup da omnikey (o slot sai da classe do item).
- [x] Ajuste dos resultados (05/12/2026, a pedido, escolhido no canvas "Buscar upgrade — resultados, ajustes"): o resumo
      dos filtros numa faixa com o botão "Mudar filtros" (ícone de ajustes) na ponta, no lugar do link apagado no fim do
      texto apagado; as setas dos selos de DPS e EHP viram o chevron de traço pequeno (`widgets::delta_mark`), porque o
      ▲▼ não existe nas fontes do app e vinha de outra, da altura das letras; "Mostrar todos" e "Todas as diferenças" (este
      no veredito, que serve também ao card no jogo e à subaba Comparar) em cobre claro (`widgets::accent_link`).

**Testes:** `cargo test -p gde-core pob_upgrade` (montagem, orçamento, recuo, ajuste, ordenação) e `cargo test -p gde-net
lote` com um site de mentira (páginas, espera, 429, parar no meio). A tela: `cargo run -p gde-ui --example pob_upgrade`. A
busca de verdade, sem tela: `cargo run -p gde-ui --example buscar_upgrade -- <pasta do PoB2> <build.xml> Helmet`.

**Aceite:** uma busca de capacete e uma de anel no site de verdade, sem 429 (feitas em 05/12/2026 pelo exemplo
`buscar_upgrade`; resultado no Andamento). **Não conferido:** os números de um candidato contra o tooltip do PoB2 aberto
(cada candidato passa pelo mesmo `evaluate` da C4).

### Fase C6 — Conferir no jogo, documentar e creditar · P

- [ ] [TESTES_PENDENTES.md](TESTES_PENDENTES.md): card em janela comum e em tela cheia, omnikey com a entrada nova, busca de
      upgrade, item em português, PoB2 pelo Rusty PoB e pelo Wine.
- [x] `docs/funcionalidades/comparador.md`: como funciona, de onde vem cada número, o que não é avaliado (05/12/2026).
- [x] `NOTICE.md` e o Sobre (05/12/2026): o PoB2 (MIT; o `hospede.lua` é cópia adaptada do `HeadlessWrapper.lua` dele, e o
      código Lua dele roda dentro do app), as três ideias da PR de origem (reescritas, sem código copiado) e o Rusty Path of
      Building (MIT), como agradecimento: **nenhum código dele foi levado**, o Guia só sabe onde ele instala o PoB2. Do
      ExileLens nada foi portado, então ele não entra. O Sobre diz que as contas da aba PoB2 são do PoB2 instalado.
- [x] [SEGURANCA.md](SEGURANCA.md) e [PRIVACIDADE.md](PRIVACIDADE.md) (05/12/2026): o comparar (uma cópia por aperto) e o
      lote da busca na tabela da segurança; a privacidade já tinha a busca e o motor. O `pobb.in` não entrou.
- [x] [ARQUITETURA.md](ARQUITETURA.md) (os módulos novos da C4 e da C5), [STATUS.md](STATUS.md), [LIMITACOES.md](LIMITACOES.md),
      o README (o comparador em "O que tem"; os "Próximos passos" com o que sobrou dele) e a visão por aba (05/12/2026).
- [ ] Windows (Fase 4 da migração): o mesmo `mlua`; procurar o PoB2 em `%APPDATA%` e nos Documentos.

**Aceite:** a bateria inteira e o clippy limpos antes do PR; o mantenedor usou as duas funções no jogo.

## 2.6 Riscos

| Risco | Efeito | O que reduz |
| --- | --- | --- |
| O PoB2 muda por dentro a cada versão | A ponte quebra depois de uma atualização do PoB2 | Ler a versão no `manifest.xml`, dizer qual foi testada, mensagem clara quando não bater, teste `#[ignore]` com o PoB2 fixado; a tabela de versões do Rusty PoB como referência |
| O Rusty PoB atualiza o código do PoB2 enquanto o Guia o usa | Estado misturado | O `--pob` lê os arquivos só ao subir; reiniciar quando a versão mudar |
| Memória e processador durante o jogo | Quadros perdidos ao comparar | Processo à parte, sob demanda, fechado quando parado; números da C1 antes de seguir |
| Tradução do item em português incompleta | Linha que não traduz some da conta e o veredito sai errado | Contar e mostrar as linhas não lidas |
| Limites do site e erros 4xx | Excesso de pedido inválido restringe o acesso | Lote pequeno, complexidade estimada antes, uma tentativa só |
| O modo seguro do `mlua` não bastar | Precisa de `unsafe` | Versões mínimas em Rust das bibliotecas pedidas; crate de exceção só como último recurso |
| LuaJIT na compilação cruzada para Windows | A Fase 4 da migração demora mais | Testar na C1 |
| A PR sumir ou mudar no `upstream` | Perde-se a referência | A Parte 1 e a cópia fora do repositório |

## 2.7 O que não foi conferido para escrever este plano

- Nada foi rodado: nem a PR, nem o ExileLens, nem o PoB2 em Rust, nem o Rusty PoB (que não está instalado nesta máquina).
  Tempo e memória do motor só se sabem na C1.
- O que a PR diz da busca anônima (12 filtros, armas pelo DPS do site) e da busca com login não foi testado no site.
- A pasta do Rusty PoB no Flatpak é dedução pelo jeito que o Flatpak troca as pastas.
- Os nomes do jogo citados (vida, escudo de energia, Anel) batem com `assets/data/` (`modificadores.tsv`, `names-pt.json`);
  os das telas foram conferidos na C3 (Apêndice B, seção B.6).

---

# Apêndice A — Os textos da PR

Registro dos textos novos da PR, como ela os escreveu, para não se perderem com ela. **Não são os textos do app:** nenhum foi
conferido com o PoE2DB nem com o site de trade, e vários fogem das regras daqui (termo do jogo sem `{game:...}`, inglês
dentro do texto em português, "Fetch Pages", "Stat Value"). Na C3 cada um é decidido de novo, e o que entrar vai para
`assets/i18n/` com a mesma chave nos dois idiomas.

São 193 chaves em cada idioma. Cinco foram criadas e não são usadas: `about.src.exilelens`, `tools.tab.pob.d`,
`settings.hk.reservedEsc`, `compare.sec.warnings` e `compare.sec.slots`. Três grupos são montados no código, sem aparecer
literais: `settings.hk.pobCompare`, `pob.profiles.source.*` e `compare.verdict.*`.

## Navegação, omnikey e Sobre (4)

| chave | pt-BR | en |
| --- | --- | --- |
| `about.src.exilelens` | Motor de comparação de itens com o PoB2 | PoB2 item comparison engine |
| `tools.tab.pob` | Comparador PoB2 | PoB2 Compare |
| `tools.tab.pob.d` | Builds e itens (ExileLens) | Builds & items (ExileLens) |
| `item.tile.upgrade` | Buscar Upgrade | Find Upgrade |

## Atalhos (Configurações → Atalhos) (3)

| chave | pt-BR | en |
| --- | --- | --- |
| `settings.hk.pobCompare` | Comparar item no PoB2 | Compare item in PoB2 |
| `settings.hk.conflict` | Tecla já usada em "{other}". | Key already assigned to "{other}". |
| `settings.hk.reservedEsc` | Esc é reservado ao menu do Guia. | Esc is reserved for the Guide menu. |

## Configurações → Overlays e posição do card (5)

| chave | pt-BR | en |
| --- | --- | --- |
| `set.ov.compare` | Comparação PoB2 | PoB2 Comparison |
| `set.ov.compare.d` | Overlay com impacto de DPS, EHP e resistências no PoB2. | Overlay showing DPS, EHP and resistance deltas in PoB2. |
| `set.ov.comparePos` | Posição do card PoB2 | PoB2 card position |
| `set.ov.comparePos.cursor` | Perto do cursor | Near cursor |
| `set.ov.comparePos.side` | Lateral (como o Price Check) | Side panel (like Price Check) |

## Configurações → Checagem de preço (sessão; fora do plano) (3)

| chave | pt-BR | en |
| --- | --- | --- |
| `set.price.auth` | Sessão do Trade (POESESSID) | Trade Session (POESESSID) |
| `set.price.authTitle` | Conta do Path of Exile | Path of Exile Account |
| `set.price.auth.d` | Opcional: libera buscas ponderadas com até 35 filtros e detecção automática da liga do personagem. | Optional: unlocks weighted searches with up to 35 filters and automatic character league detection. |

## Card no jogo (`compare.*`, menos vereditos) (20)

| chave | pt-BR | en |
| --- | --- | --- |
| `compare.loading` | Calculando impacto no PoB2... | Calculating PoB2 impact... |
| `compare.noBuild.title` | Nenhuma build PoB2 configurada | No PoB2 build configured |
| `compare.noBuild.body` | Abra Ferramentas → Comparador PoB2 para selecionar sua pasta do PoB2 e importar uma build. | Open Tools → PoB2 Compare to select your PoB2 folder and import a build. |
| `compare.langPt.title` | Item copiado em português | Portuguese item detected |
| `compare.langPt.body` | O motor do Path of Building 2 suporta apenas texto de itens com o cliente do PoE 2 em inglês. Altere o idioma do jogo para inglês para usar a comparação PoB2. | Path of Building 2 only supports items copied from an English PoE 2 client. Switch your game language to English to use PoB2 comparison. |
| `compare.pin` | Fixar card | Pin card |
| `compare.unpin` | Desafixar card | Unpin card |
| `compare.close` | Fechar | Close |
| `compare.expand` | Ver detalhes | Show details |
| `compare.collapse` | Ocultar detalhes | Hide details |
| `compare.replacing` | Substituindo | Replacing |
| `compare.emptySlot` | Slot vazio | Empty slot |
| `compare.bestSlot` | Recomendado | Best |
| `compare.capLost` | PERDA DE CAP | CAP LOST |
| `compare.sec.impact` | Impacto na build | Build impact |
| `compare.sec.why` | Motivos principais | Key reasons |
| `compare.sec.warnings` | Alertas | Warnings |
| `compare.sec.tradeoffs` | Pontos negativos / Trocas | Trade-offs / Losses |
| `compare.sec.fixes` | Correções na build | Build fixes |
| `compare.sec.slots` | Slots compatíveis | Compatible slots |

## Vereditos (23)

A chave é `compare.verdict.<CÓDIGO>`. "Tom" é a cor da faixa no card.

| código | tom | pt-BR | en |
| --- | --- | --- | --- |
| `STRONG_UPGRADE` | verde | MELHORIA FORTE | STRONG UPGRADE |
| `CLEAR_UPGRADE` | verde | MELHORIA CLARA | CLEAR UPGRADE |
| `MAJOR_UPGRADE` | verde | GRANDE MELHORIA | MAJOR UPGRADE |
| `MEANINGFUL_UPGRADE` | verde | MELHORIA RELEVANTE | MEANINGFUL UPGRADE |
| `MINOR_UPGRADE` | verde | PEQUENA MELHORIA | MINOR UPGRADE |
| `OFFENSE_UPGRADE` | verde | MELHORIA DE DANO | OFFENSE UPGRADE |
| `DEFENSE_UPGRADE` | verde | MELHORIA DE DEFESA | DEFENSE UPGRADE |
| `BUILD_FIX` | verde | CORRIGE A BUILD | BUILD FIX |
| `POTENTIAL_UPGRADE` | amarelo | MELHORIA EM POTENCIAL | POTENTIAL UPGRADE |
| `TRADEOFF` | amarelo | TROCA EQUIVALENTE | TRADEOFF |
| `SIDEGRADE` | amarelo | EQUIVALENTE | SIDEGRADE |
| `NO_CHANGE` | amarelo | SEM ALTERAÇÃO | NO CHANGE |
| `MINOR_DOWNGRADE` | vermelho | PEQUENA PIORA | MINOR DOWNGRADE |
| `MEANINGFUL_DOWNGRADE` | vermelho | PIORA RELEVANTE | MEANINGFUL DOWNGRADE |
| `DOWNGRADE` | vermelho | PIORA | DOWNGRADE |
| `STRONG_DOWNGRADE` | vermelho | PIORA FORTE | STRONG DOWNGRADE |
| `POTENTIAL_DOWNGRADE` | vermelho | PIORA EM POTENCIAL | POTENTIAL DOWNGRADE |
| `UNSAFE` | vermelho | TROCA ARRISCADA | UNSAFE DOWNGRADE |
| `BLOCKED` | vermelho | INCOMPATÍVEL | BLOCKED |
| `NOT_VIABLE` | vermelho | INVIÁVEL | NOT VIABLE |
| `UNCERTAIN` | amarelo | INCERTO | UNCERTAIN |
| `UNRESOLVED` | amarelo | NÃO RESOLVIDO | UNRESOLVED |
| `NOT_EVALUATED` | amarelo | NÃO AVALIADO | NOT EVALUATED |

## Cabeçalho da aba e sub-abas (4)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.title` | Comparador de Itens PoB2 | PoB2 Item Comparator |
| `pob.sub` | Avalie itens do jogo diretamente contra a sua build do Path of Building 2 (motor ExileLens). | Evaluate in-game items directly against your Path of Building 2 build (ExileLens engine). |
| `pob.subtab.builds` | Builds & Teste | Builds & Test |
| `pob.subtab.upgrade` | Buscar Upgrade no Trade | Find Trade Upgrade |

## Instalação do PoB2 (7)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.install.title` | Instalação do Path of Building (PoE2) | Path of Building (PoE2) installation |
| `pob.install.detect` | Detectar PoB2 | Detect PoB2 |
| `pob.install.pick` | Escolher pasta | Choose folder |
| `pob.install.ok` | PoB2 encontrado (v{v}) | PoB2 found (v{v}) |
| `pob.install.okNoVer` | PoB2 validado | PoB2 validated |
| `pob.install.missing` | Nenhuma pasta do PoB2 selecionada. | No PoB2 folder selected. |
| `pob.install.invalid` | Pasta inválida do PoB2. | Invalid PoB2 folder. |

## Perfis de build (14)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.profiles.title` | Perfis de build (PoB2) | Build profiles (PoB2) |
| `pob.profiles.sub` | Perfis separados dos filtros de Mapas. Arquivos .xml locais atualizam sozinhos quando você salva no PoB2. | Separate from Map filter profiles. Local .xml files auto-refresh when saved in PoB2. |
| `pob.profiles.empty` | Nenhuma build adicionada. Importe um arquivo .xml do PoB2 ou cole um código/link pobb.in. | No build added yet. Import a local PoB2 .xml file or paste a Base64 code / pobb.in link. |
| `pob.profiles.addXml` | Abrir .xml local | Open local .xml |
| `pob.profiles.importTitle` | Importar código Base64 ou link pobb.in | Import Base64 code or pobb.in link |
| `pob.profiles.importNamePh` | Nome da build (opcional) | Build name (optional) |
| `pob.profiles.importCodePh` | Cole o código exportado do PoB2 ou um link https://pobb.in/... | Paste a PoB2 export code or an https://pobb.in/... link |
| `pob.profiles.importBtn` | Importar build | Import build |
| `pob.profiles.reload` | Recarregar build | Reload build |
| `pob.profiles.rename` | Renomear perfil | Rename profile |
| `pob.profiles.delete` | Excluir perfil | Delete profile |
| `pob.profiles.source.xml` | XML local | Local XML |
| `pob.profiles.source.code` | Código importado | Imported code |
| `pob.profiles.source.pobbin` | pobb.in | pobb.in |

## Configuração ativa e resumo (13)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.presets.title` | Configuração ativa da build | Active build preset |
| `pob.presets.context` | Contexto | Context |
| `pob.presets.map` | Mapa (Clear) | Map (Clear) |
| `pob.presets.boss` | Chefe (Pinnacle) | Boss (Pinnacle) |
| `pob.presets.itemSet` | Conjunto de itens | Item Set |
| `pob.presets.treeSet` | Árvore de passivas | Passive Tree Set |
| `pob.presets.loadout` | Loadout | Loadout |
| `pob.summary.title` | Resumo da build carregada | Loaded build summary |
| `pob.summary.dps` | DPS principal | Primary DPS |
| `pob.summary.ehp` | EHP | EHP |
| `pob.summary.life` | Vida | Life |
| `pob.summary.es` | Escudo de Energia | Energy Shield |
| `pob.summary.res` | Resistências (F / C / L / Caos) | Resistances (F / C / L / Chaos) |

## Testar item copiado (4)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.test.title` | Testar item copiado | Test copied item |
| `pob.test.ph` | Cole aqui o texto copiado de um item no jogo (em inglês) para testar a comparação... | Paste an English PoE 2 item text here to test comparison... |
| `pob.test.run` | Avaliar item | Evaluate item |
| `pob.langNote` | Nota: o motor do Path of Building 2 só interpreta itens copiados com o cliente do PoE 2 em inglês. | Note: the Path of Building 2 engine only parses items copied from an English PoE 2 game client. |

## Painel de sessão (POESESSID; fora do plano) (10)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.trade.auth.ok` | Autenticado (até 35 filtros) | Authenticated (up to 35 filters) |
| `pob.trade.auth.chars` | {n} personagem(ns) PoE2 detectado(s) | {n} PoE2 character(s) found |
| `pob.trade.auth.expired` | Sessão expirada — usando modo anônimo | Session expired - using anonymous mode |
| `pob.trade.auth.anon` | Modo anônimo (sem login) | Anonymous mode (not logged in) |
| `pob.trade.auth.loginBtn` | Entrar no PoE | Login on PoE |
| `pob.trade.auth.configBtn` | Configurar POESESSID | Configure POESESSID |
| `pob.trade.auth.clearBtn` | Desconectar | Disconnect |
| `pob.trade.auth.hint` | Entre em pathofexile.com, abra o DevTools (F12 → Application/Armazenamento → Cookies) e cole aqui o valor de POESESSID. Salvo criptografado no seu computador. | Log in on pathofexile.com, open DevTools (F12 -> Application/Storage -> Cookies) and paste the POESESSID value here. Saved encrypted on your PC. |
| `pob.trade.auth.ph` | Cole o cookie POESESSID aqui… | Paste POESESSID cookie value here... |
| `pob.trade.auth.saveBtn` | Salvar e testar | Save & Test |

## Buscar Upgrade: avisos e item vindo da omnikey (10)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.trade.noBuild` | Selecione ou importe uma build na aba "Builds & Teste" para buscar upgrades no Trade. | Select or import a build in the "Builds & Test" tab to search for Trade upgrades. |
| `pob.trade.warn.expired` | Seu cookie POESESSID expirou ou foi recusado; a busca rodou em modo anônimo. | Your POESESSID cookie expired or was rejected; the search ran in anonymous mode. |
| `pob.trade.warn.anonWeapon` | Modo anônimo ativo: armas são ordenadas por DPS nativo no Trade e simuladas no PoB2. Você também pode abrir a busca ponderada completa no navegador. | Anonymous mode active: weapons are sorted by native DPS on Trade and simulated in PoB2. You can also open the full weighted search in your browser. |
| `pob.trade.warn.anonOther` | Modo anônimo ativo: busca ponderada reduzida dentro do limite público da GGG e simulada no PoB2. Para usar até 35 filtros, configure o POESESSID. | Anonymous mode active: reduced weighted search within GGG public complexity limits and simulated in PoB2. Configure POESESSID for up to 35 filters. |
| `pob.trade.tempBaseline.label` | Referência temporária em memória: {item} | Temporary in-memory baseline: {item} |
| `pob.trade.tempBaseline.hint` | Os pesos e deltas estão sendo calculados sobre este item copiado sem alterar o arquivo .xml da build. | Weights and deltas are calculated against this copied item without modifying your build .xml file. |
| `pob.trade.tempBaseline.clear` | Usar item da build | Use build item |
| `pob.trade.fromItem.noBuild` | Selecione ou importe uma build na aba "Builds & Teste" para buscar upgrades a partir do item copiado. | Select or import a build in the "Builds & Test" tab before searching Trade upgrades from a copied item. |
| `pob.trade.fromItem.notEquippable` | O item "{item}" não corresponde a um slot equipável suportado pelo Trader do PoB2. | Item "{item}" does not match a supported equippable PoB2 Trader slot. |
| `pob.trade.fromItem.detected` | Slot detectado automaticamente a partir do item sob o cursor: {slot}. | Slot automatically detected from item under cursor: {slot}. |

## Buscar Upgrade: controles principais e barra de ações (24)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.trade.slot` | Slot do equipamento | Equipment Slot |
| `pob.trade.league` | Liga | League |
| `pob.trade.listingType` | Tipo de anúncio | Listing Type |
| `pob.trade.fetchPages` | Fetch Pages (×10) | Fetch Pages (x10) |
| `pob.trade.fetchPagesHint` | Páginas buscadas no Trade (1 a 10; cada página traz até 10 itens) | Trade result pages to fetch (1 to 10; each page fetches up to 10 items) |
| `pob.trade.sortBy` | Ordenar por | Sort By |
| `pob.trade.maxPrice` | Preço máximo | Max Price |
| `pob.trade.maxPricePh` | Sem limite | No limit |
| `pob.trade.type.securable` | Compra imediata (Instant buyout) | Instant buyout |
| `pob.trade.type.available` | Compra imediata + presencial | Instant buyout + in person |
| `pob.trade.type.onlineleague` | Presencial (online na liga) | In person (online in league) |
| `pob.trade.type.online` | Presencial (online) | In person (online) |
| `pob.trade.type.any` | Qualquer (inclui offline) | Any (includes offline) |
| `pob.trade.sort.statValue` | Stat Value (melhoria geral) | Stat Value (overall upgrade) |
| `pob.trade.sort.statValuePrice` | Stat Value / Preço | Stat Value / Price |
| `pob.trade.sort.price` | Menor Preço | Lowest Price |
| `pob.trade.sort.dps` | Maior DPS | Highest DPS |
| `pob.trade.sort.ehp` | Maior EHP | Highest EHP |
| `pob.trade.sort.weight` | Soma Ponderada (ordem do Trade) | Weighted Sum (Trade order) |
| `pob.trade.cur.exaltedEq` | Exalted Orb Equivalent | Exalted Orb Equivalent |
| `pob.trade.adv.toggle` | Filtros avançados | Advanced filters |
| `pob.trade.equipped` | Equipado | Equipped |
| `pob.trade.openFull` | Abrir Busca Completa | Open Full Search |
| `pob.trade.searchBtn` | Buscar Upgrades | Search Upgrades |

## Buscar Upgrade: progresso (texto do botão) (5)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.trade.prog.working` | Processando… | Processing... |
| `pob.trade.prog.weights` | Calculando pesos no PoB2… | Calculating PoB2 mod weights... |
| `pob.trade.prog.searching` | Buscando anúncios no Trade… | Searching PoE2 Trade... |
| `pob.trade.prog.fetching` | Baixando página {page} de {pages}… | Fetching page {page} of {pages}... |
| `pob.trade.prog.evaluating` | Simulando {n} itens no PoB2… | Simulating {n} items in PoB2... |

## Buscar Upgrade: filtros avançados (26)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.trade.beh.copy` | Copiar atual | Copy Current |
| `pob.trade.beh.keep` | Manter do anúncio | Keep |
| `pob.trade.beh.remove` | Remover | Remove |
| `pob.trade.jewel.base` | Base Jewel | Base Jewel |
| `pob.trade.jewel.radius` | Radius Jewel (Time-Lost) | Radius Jewel (Time-Lost) |
| `pob.trade.adv.weightsTitle` | Pesos de atributos (powerStatList) | Stat weights (powerStatList) |
| `pob.trade.adv.addStatPh` | Adicionar métrica… | Add stat metric... |
| `pob.trade.adv.addBtn` | Adicionar | Add |
| `pob.trade.adv.optionsTitle` | Restrições e comportamento | Constraints & behaviour |
| `pob.trade.adv.minWeight` | Min Weight | Min Weight |
| `pob.trade.adv.auto` | Automático (PoB2) | Automatic (PoB2) |
| `pob.trade.adv.maxLevel` | Nível máximo | Max Level |
| `pob.trade.adv.any` | Qualquer | Any |
| `pob.trade.adv.useBuildLvl` | Usar da build | Use build level |
| `pob.trade.adv.sockets` | Sockets vazios mín. | Min Empty Sockets |
| `pob.trade.adv.jewelType` | Tipo de Joia | Jewel Type |
| `pob.trade.adv.runes` | Comportamento de Runas | Rune Behaviour |
| `pob.trade.adv.anoint` | Comportamento de Anoint | Anoint Behaviour |
| `pob.trade.adv.corrupted` | Incluir mods corrompidos (Corrupted) | Include Corrupted Mods |
| `pob.trade.adv.mirrored` | Incluir itens espelhados (Mirrored) | Include Mirrored Items |
| `pob.trade.adv.modFilters` | Mods obrigatórios (AND) / bloqueados (NOT) | Required (AND) / Blocked (NOT) Mods |
| `pob.trade.adv.modSearchPh` | Filtrar modificador… | Filter modifier... |
| `pob.trade.adv.modPickPh` | Escolha um modificador… | Pick a modifier... |
| `pob.trade.adv.pasteUrlTitle` | Avaliar URL do Trade | Evaluate Trade URL |
| `pob.trade.adv.pasteUrlSub` | Cole um link do pathofexile.com/trade2/search para simular os anúncios direto na build. | Paste a pathofexile.com/trade2/search link to simulate its listings directly on your build. |
| `pob.trade.adv.evalUrlBtn` | Avaliar URL | Evaluate URL |

## Buscar Upgrade: resultados, card do candidato e comparação (18)

| chave | pt-BR | en |
| --- | --- | --- |
| `pob.trade.res.title` | Upgrades simulados no PoB2 | Simulated PoB2 Upgrades |
| `pob.trade.res.summary` | {total} anúncios encontrados em {league} · {eval} itens simulados | {total} listings found in {league} - {eval} items simulated |
| `pob.trade.res.weightsBtn` | Ver pesos ({n}) | View weights ({n}) |
| `pob.trade.copyLink` | Copiar Link do Trade | Copy Trade Link |
| `pob.trade.res.empty` | Nenhum item compatível encontrado para este slot com os filtros atuais. | No compatible items found for this slot with the current filters. |
| `pob.trade.buyFor` | Buscar por {price} | Search for {price} |
| `pob.trade.openItem` | Abrir anúncio no Trade | Open listing on Trade |
| `pob.trade.copyWhisper` | Copiar Whisper | Copy Whisper |
| `pob.trade.testComp` | Testar no Comparador | Test in Comparator |
| `pob.trade.copyItem` | Copiar texto do item | Copy item text |
| `pob.trade.cmp.equipping` | Equipando em {slot}: | Equipping in {slot}: |
| `pob.trade.cmp.replacing` | substituindo {item} | replacing {item} |
| `pob.trade.cmp.noChange` | Sem diferenças mensuráveis nas estatísticas exibidas. | No measurable change in displayed stats. |
| `pob.trade.cmp.scoreTitle` | Composição do Stat Value | Stat Value Breakdown |
| `pob.trade.cmp.listedPrice` | Preço listado | Listed price |
| `pob.trade.copiedUrl` | Link copiado! | Link copied! |
| `pob.trade.copiedWhisper` | Whisper copiado! | Whisper copied! |
| `pob.trade.copiedItem` | Item copiado! | Item copied! |

## Textos visíveis fora do dicionário

São fixos no código, em um idioma só, ou vêm do processo principal:

| Onde | Texto |
|---|---|
| Card do jogo, barra do topo | "PoB2"; contexto cru "MAP" ou "BOSS"; "×"; "·" |
| Card do jogo | "★" (abas de slot); "⚠" (avisos); "⌄" (detalhes); erro "PoB2 engine is not initialized yet." com o código `WORKER_UNHEALTHY`; as outras mensagens de erro do motor, em inglês (por exemplo "Unknown error in PoB2 engine.", "No PoB2 path provided.") |
| Builds & Teste | Nome padrão "Build PoB2"; "★ " nas pílulas do teste; erro "Invalid profile name." |
| Buscar Upgrade | "(temp)"; "Min"; "+ AND"; "+ NOT"; "AND"; "NOT"; "≥"; "SV"; "DPS"; "EHP"; "Sockets:"; "Item Level:"; "Requires"; "Corrupted"; "Mirrored"; "Sanctified"; pesos padrão "Full DPS" e "Effective Hit Pool"; dez nomes de moeda em inglês; a dica `https://www.pathofexile.com/trade2/search/...` |
| Sobre | "ExileLens — Copyright (c) 2026 ExileLens contributors — MIT License." |
| Seletores de arquivo (português e inglês) | "Selecione a pasta do Path of Building (PoE2)" / "Select the Path of Building (PoE2) folder"; "Selecione a build (.xml) do Path of Building 2" / "Select the Path of Building 2 build (.xml)"; filtro "Build PoB2 (XML)" / "PoB2 Build (XML)" |
| Erros de sessão (português e inglês) | "POESESSID inválido. Cole apenas o valor do cookie sem espaços." / "Invalid POESESSID. Paste only the cookie value with no spaces."; "Criptografia local indisponível neste sistema." / "Local encryption is unavailable on this system."; "Sessão POESESSID inválida ou expirada." / "POESESSID session invalid or expired."; "Cookie POESESSID expirado ou inválido." / "POESESSID cookie expired or invalid."; "Consulta muito complexa para a API de Trade." / "Query is too complex for the Trade API." |
| Linhas da comparação no trade e nomes de slot | Vêm prontos do PoB2 ou do ExileLens, em inglês; o app não traduz |

# Apêndice B — Os textos do app (C3)

Os textos das telas escolhidas na C3 (aba própria, popup A, as quatro faixas), chave por chave, para entrarem em
`assets/i18n/pt-BR.lang` e `en.lang` na C4 (card, popup, aba Comparar) e na C5 (Buscar upgrade). São os do canvas, com
os acertos que a lista pediu (o canvas foi atualizado junto). Como ler:

- **reusa**: a chave já existe no app e fica como está.
- `{game:...}`: termo do jogo, que segue o idioma do **jogo** pela tabela `GAME_WORDS` (`gde-core/src/i18n.rs`). "Novo na
  tabela" quer dizer que a palavra entra lá na C4.
- `{stat}`, `{slot}`, `{item}`, `{class}`: chegam prontos, no idioma do jogo (de onde vem cada um está na seção B.6).
- `.1` e `.n`: singular e plural, como o `counted` de `gde-ui/src/overlays/item.rs`.
- Nenhuma frase põe artigo antes de termo do jogo ou de `{slot}` ("Veredito · {slot}", não "Veredito no {slot}").
- Os motivos do veredito falam de **dano** e **defesa** (o DPS e o EHP do PoB2), palavras da interface, para não misturar
  idiomas na frase. O nome do jogo aparece só onde é um número da build (`{stat}`).
- A coluna en é proposta minha, sem revisão de quem fala inglês.

## B.1 Cabeçalho, subabas e atalho

| chave | pt-BR | en | nota |
| --- | --- | --- | --- |
| `nav.pob` | PoB2 | PoB2 | novo; a aba fica entre `nav.craft` e `nav.economy` |
| `pob.tab.compare` | Comparar | Compare | novo |
| `pob.tab.upgrade` | Buscar upgrade | Find upgrades | novo |
| `pob.title` | Comparar com a sua build | Compare with your build | muda (hoje "PoB2 upgrades") |
| `pob.intro` | O PoB2 que você instalou faz as contas; o Guia mostra o resultado aqui e por cima do jogo. | The PoB2 you installed does the math; the Guide shows the result here and over the game. | muda |
| `pob.status.open` | PoB2 aberto · fecha sozinho em {min} min | PoB2 open · closes by itself in {min} min | novo; barra de baixo |
| `settings.hk.pobCompare` | Comparar no PoB2 | Compare in PoB2 | a chave da PR (`hotkeys.pobCompare`); sem tecla de fábrica |
| `tools.tab.pob`, `pob.alpha`, `pob.next.title`, `pob.next.compare`, `pob.next.trade` | — | — | saem quando a aba nascer |

## B.2 Popup da omnikey

| chave | pt-BR | en | nota |
| --- | --- | --- | --- |
| `item.tiles.build` | Na sua build | In your build | novo; em versal pelo estilo, como os rótulos de hoje |
| `item.tile.compare` | Comparar no PoB2 | Compare in PoB2 | novo |
| `item.tile.compare.d` | o card por cima do jogo | the card over the game | novo; a tecla vem ao lado, quando houver |
| `item.tile.upgrade` | Buscar upgrade | Find upgrades | a chave da PR, com texto novo |
| `item.tile.upgrade.d` | no site de trade, pela janela do Guia | on the trade site, in the Guide window | novo |
| `item.fullscreen` | Em tela cheia o jogo prende o mouse: os botões não recebem clique. Para comparar, use {key}. | In fullscreen the game holds the mouse: the buttons get no clicks. To compare, use {key}. | novo |
| `item.fullscreen.nokey` | Em tela cheia o jogo prende o mouse: os botões não recebem clique. Para comparar, escolha uma tecla em Configurações → Atalhos. | In fullscreen the game holds the mouse: the buttons get no clicks. To compare, pick a key in Settings → Hotkeys. | novo; "Configurações → Atalhos" são `nav.settings` e `settings.hotkeys` |

## B.3 O card no jogo

| chave | pt-BR | en | nota |
| --- | --- | --- | --- |
| `pob.card.label` | PoB2 · {class} | PoB2 · {class} | novo; `{class}` vem da build |
| `pob.card.verdict` | Veredito | Verdict | novo |
| `pob.card.verdictIn` | Veredito · {slot} | Verdict · {slot} | novo; item de dois slots |
| `pob.verdict.better` | Melhora | Upgrade | novo; token `OK` |
| `pob.verdict.tradeoff` | Troca | Trade-off | novo; token `EDGE` |
| `pob.verdict.same` | Quase igual | About the same | novo; token `MUTED` |
| `pob.verdict.worse` | Piora | Downgrade | novo; token `DANGER` |
| `pob.why.bothUp` | Mais dano e mais defesa. | More damage and more defence. | novo |
| `pob.why.dmgUp` | Mais dano, a mesma defesa. | More damage, same defence. | novo |
| `pob.why.defUp` | Mais defesa, o mesmo dano. | More defence, same damage. | novo |
| `pob.why.dmgForDef` | Mais dano, menos defesa. | More damage, less defence. | novo; Troca |
| `pob.why.defForDmg` | Mais defesa, menos dano. | More defence, less damage. | novo; Troca |
| `pob.why.dmgDown` | Menos dano, a mesma defesa. | Less damage, same defence. | novo |
| `pob.why.defDown` | Menos defesa, o mesmo dano. | Less defence, same damage. | novo |
| `pob.why.bothDown` | Menos dano e menos defesa. | Less damage and less defence. | novo |
| `pob.why.same` | Quase nada muda: menos de {pct} em dano e em defesa. | Hardly anything changes: under {pct} in damage and defence. | novo |
| `pob.why.dmgButCap` | Mais dano, mas {stat} sai do máximo. | More damage, but {stat} drops below the maximum. | novo |
| `pob.why.cap` | {stat} sai do máximo. | {stat} drops below the maximum. | novo |
| `pob.why.req` | A build não atende o requisito de {stat}. | The build does not meet the {stat} requirement. | novo |
| `pob.card.replaces` | Substitui | Replaces | novo; rótulo, com `{item}` embaixo |
| `pob.card.replacesShort` | substitui {item} | replaces {item} | novo; nas linhas de slot |
| `pob.card.emptySlot` | Slot vazio | Empty slot | novo |
| `pob.card.where` | Onde equipar | Where to equip | novo |
| `pob.card.best` | recomendado | best | novo |
| `pob.card.showing` | mostrando | showing | novo; tela cheia |
| `pob.card.changes` | O que muda | What changes | novo |
| `pob.card.shown` | {shown} de {total} | {shown} of {total} | novo |
| `pob.card.all` | Todas as diferenças ({n}) | All differences ({n}) | novo |
| `pob.card.fewer` | Só as maiores | Only the biggest | novo |
| `pob.card.equal` | igual | same | novo |
| `pob.card.atCap` | no máximo | at maximum | novo |
| `pob.card.capKept` | {stat} cai de {from} para {to}: continua no máximo. | {stat} drops from {from} to {to}: still at the maximum. | novo |
| `pob.card.capLost` | {stat} fica abaixo do máximo ({from} → {to}). | {stat} drops below the maximum ({from} → {to}). | novo; no lugar do "PERDA DE CAP" |
| `pob.card.req` | Pede {need} de {stat}; a build tem {have}. | Requires {need} {stat}; the build has {have}. | novo |
| `pob.card.stamp` | Contas do PoB2 {version} com a build salva às {time}. Mudou algo no PoB2? Salve a build: o Guia confere a data antes de cada comparação. | PoB2 {version} math, with the build saved at {time}. Changed something in PoB2? Save the build: the Guide checks the date before each comparison. | novo |
| `pob.card.keyNext` | outro item | another item | novo; ao lado da tecla |
| `pob.card.keyAgain` | de novo: {slot} | again: {slot} | novo; o próximo slot do mesmo item |
| `pob.card.keyAgainSame` | de novo no mesmo item: {slot} | again on the same item: {slot} | novo; tela cheia |
| `pob.card.keyOther` | em outro item: compara esse | on another item: compares that one | novo; tela cheia |
| `pob.card.fullscreen` | Em tela cheia o jogo prende o mouse: o card só responde às teclas. | In fullscreen the game holds the mouse: the card only answers keys. | novo |
| `pob.card.inWindow.1` / `.n` | A diferença fica na janela do Guia, em PoB2 → Comparar. / As {n} diferenças ficam na janela do Guia, em PoB2 → Comparar. | The difference is in the Guide window, under PoB2 → Compare. / The {n} differences are in the Guide window, under PoB2 → Compare. | novo |

Os estados:

| chave | pt-BR | en | nota |
| --- | --- | --- | --- |
| `pob.card.opening` | Abrindo o PoB2… a primeira comparação leva uns {s} segundos; as próximas, um instante. | Opening PoB2… the first comparison takes about {s} seconds; the next ones, a moment. | novo |
| `pob.card.loading` | Calculando… | Calculating… | novo |
| `pob.card.noBuild` | Nenhuma build escolhida | No build chosen | novo |
| `pob.card.noBuild.d` | Escolha a build na janela do Guia, em PoB2 → Comparar. | Choose the build in the Guide window, under PoB2 → Compare. | novo |
| `pob.card.found.1` / `.n` | O PoB2 já foi achado e tem 1 build salva. / O PoB2 já foi achado e tem {n} builds salvas. | PoB2 was found and has 1 saved build. / PoB2 was found and has {n} saved builds. | novo |
| `pob.card.openWindow` | Abrir na janela do Guia | Open in the Guide window | novo |
| `pob.card.noPob` | Path of Building 2 não encontrado | Path of Building 2 not found | novo |
| `pob.card.noPob.d` | Instale o Path of Building pelo Flathub (o Rusty PoB), salve uma build e tente de novo. Se ele está em outra pasta, informe-a em PoB2 → Comparar. | Install Path of Building from Flathub (Rusty PoB), save a build and try again. If it is in another folder, enter it under PoB2 → Compare. | novo; o começo é o de `pob.install.hint` |
| `pob.card.noPob.d.windows` | Instale o Path of Building 2, salve uma build e tente de novo. Se ele está em outra pasta, informe-a em PoB2 → Comparar. | Install Path of Building 2, save a build and try again. If it is in another folder, enter it under PoB2 → Compare. | novo |
| `pob.card.unread.1` / `.n` | 1 linha do item não foi reconhecida e ficou fora da conta. O resultado pode mudar. / {n} linhas do item não foram reconhecidas e ficaram fora da conta. O resultado pode mudar. | 1 item line was not recognised and was left out. The result may change. / {n} item lines were not recognised and were left out. The result may change. | novo |
| `pob.card.crashed` | O PoB2 parou de responder | PoB2 stopped responding | novo |
| `pob.card.crashed.d` | O Guia abre o PoB2 de novo na próxima comparação. Se continuar, os detalhes ficam no debug.log do Guia. | The Guide opens PoB2 again on the next comparison. If it keeps happening, the details are in the Guide's debug.log. | novo; o código do motor vai só para o `debug.log` |
| `pob.card.untested` | PoB2 {version}: o Guia foi testado com a {tested}. Confira no PoB2 se o número bate. | PoB2 {version}: the Guide was tested with {tested}. Check in PoB2 that the number matches. | novo |
| `pob.card.unsupported` | O PoB2 não compara este tipo de item. | PoB2 does not compare this kind of item. | novo; fora do canvas (frascos e amuletos de carga, o código de erro da C2) |
| `pob.card.noSlot` | A build não tem onde equipar este item. | The build has nowhere to equip this item. | novo; fora do canvas (o `UNRESOLVED` da PR) |

## B.4 A aba, subaba Comparar

Reusa: `pob.install.title`, `pob.install.rescan`, `pob.install.version`, `pob.install.builds`, `pob.kind.*`, `pob.folder.*`,
`pob.builds.*`, `pob.summary.title`, `pob.summary.level`, `pob.stat.*` e `pob.res.*` (os termos do jogo já marcados na C2).

| chave | pt-BR | en | nota |
| --- | --- | --- | --- |
| `pob.install.tested` | versão testada | tested version | novo |
| `pob.install.untested` | versão não testada | untested version | novo |
| `pob.folder.other` | Usar outra pasta… | Use another folder… | novo; abre o campo de `pob.folder.*` |
| `pob.build.title` | Build | Build | novo |
| `pob.build.saved.1` / `.n` | 1 salva no PoB2 / {n} salvas no PoB2 | 1 saved in PoB2 / {n} saved in PoB2 | novo |
| `pob.build.using` | usando | in use | novo |
| `pob.build.note` | Salvou a build no PoB2? O Guia confere a data do arquivo antes de cada comparação; não precisa recarregar. | Saved the build in PoB2? The Guide checks the file date before each comparison; no need to reload. | novo; substitui `pob.summary.note` |
| `pob.config.title` | Configuração da build | Build setup | novo |
| `pob.config.itemSet` | Conjunto de itens (Item set) | Item set | novo |
| `pob.config.treeSet` | Árvore (Tree set) | Tree set | novo |
| `pob.config.loadout` | Loadout | Loadout | novo |
| `pob.config.note` | Os nomes são os que você deu no PoB2. Cada lista só aparece quando a build tem mais de uma opção. | The names are the ones you gave in PoB2. Each list only shows when the build has more than one option. | novo |
| `pob.test.title` | Testar um item | Test an item | novo |
| `pob.test.last` | último do jogo: {time} ({key}) | last from the game: {time} ({key}) | novo |
| `pob.test.ph` | Cole o item copiado do jogo (Ctrl+C em cima dele), em inglês ou em português | Paste the item copied from the game (Ctrl+C over it), in English or Portuguese | novo |
| `pob.test.upgrade` | Buscar upgrade para {slot} | Find upgrades for {slot} | novo |

## B.5 A aba, subaba Buscar upgrade (C5)

Reusa: `price.league` (Liga), `price.listing` e `price.listing.*` (os tipos de anúncio do site), `price.reqLevel` (Requer
nível), `price.corrupted` (Corrompido), `price.yes` e `price.no`, `price.status.online` e `price.status.afk`. As moedas são
os `{game:exalted orb}`, `{game:divine orb}` e `{game:chaos orb}` que já existem.

| chave | pt-BR | en | nota |
| --- | --- | --- | --- |
| `pob.trade.title` | Buscar upgrade no site de trade | Find upgrades on the trade site | novo |
| `pob.trade.intro` | O Guia busca anúncios no site público e simula cada um na sua build ({build}). | The Guide searches listings on the public site and simulates each one on your build ({build}). | novo |
| `pob.trade.slot` | Slot | Slot | a chave da PR, com texto novo |
| `pob.trade.maxPrice` | Preço máximo | Max price | a chave da PR; não conferido no site |
| `pob.trade.pages` | Páginas (10 anúncios cada) | Pages (10 listings each) | novo; no lugar de "Fetch Pages" |
| `pob.trade.sortBy` | Ordenar por | Sort by | a chave da PR |
| `pob.trade.sort.gain` | Maior ganho | Biggest gain | novo; no lugar de "Stat Value" |
| `pob.trade.sort.gainPrice` | Ganho por preço | Gain per price | novo |
| `pob.trade.sort.price` | Menor preço | Lowest price | a chave da PR |
| `pob.trade.sort.dps` | Mais DPS | Most DPS | a chave da PR |
| `pob.trade.sort.ehp` | Mais EHP | Most EHP | a chave da PR |
| `pob.trade.adv.toggle` | Filtros avançados | Advanced filters | a chave da PR |
| `pob.trade.searchBtn` | Buscar upgrades | Find upgrades | a chave da PR |
| `pob.trade.prog.title` | Buscando · etapa {step} de {steps} | Searching · step {step} of {steps} | novo |
| `pob.trade.prog.fetching` | Baixando os anúncios: página {page} de {pages} | Fetching the listings: page {page} of {pages} | a chave da PR |
| `pob.trade.step.weights` / `.weightsDone` | Calcular os pesos no PoB2 / Pesos calculados no PoB2 | Calculate the weights in PoB2 / Weights calculated in PoB2 | novo |
| `pob.trade.step.search` | Buscar no site | Search the site | novo |
| `pob.trade.step.searchDone.1` / `.n` | Busca no site: 1 anúncio / Busca no site: {n} anúncios | Site search: 1 listing / Site search: {n} listings | novo |
| `pob.trade.step.fetch` | Baixando: {got} de {total} | Fetching: {got} of {total} | novo |
| `pob.trade.step.simulate` | Simular na sua build | Simulate on your build | novo |
| `pob.trade.stop` | Parar | Stop | novo |
| `pob.trade.wait` | O site de trade pede uma pausa entre os pedidos; o Guia espera o tempo que ele manda (agora, {s} s). Parar guarda o que já chegou. | The trade site asks for a pause between requests; the Guide waits as long as it says (now, {s} s). Stop keeps what has arrived. | novo |
| `pob.trade.adv.weightsTitle` | O que a busca valoriza | What the search values | a chave da PR, com texto novo |
| `pob.trade.adv.reset` | Voltar ao padrão | Back to default | novo |
| `pob.trade.weight.fullDps` | DPS total (Full DPS) | Full DPS | novo |
| `pob.trade.weight.ehp` | EHP (Effective Hit Pool) | EHP (Effective Hit Pool) | novo |
| `pob.trade.adv.addBtn` | Outra conta do PoB2 | Another PoB2 stat | a chave da PR, com texto novo |
| `pob.trade.adv.optionsTitle` | Restrições | Constraints | a chave da PR, com texto novo |
| `pob.trade.adv.modFilters` | Exigir ou proibir um modificador | Require or forbid a modifier | a chave da PR, com texto novo |
| `pob.trade.mod.require` / `.forbid` | exige / proíbe | requires / forbids | novo; o modificador vem do site, no idioma do jogo |
| `pob.trade.adv.pasteUrlTitle` | Avaliar uma busca sua | Evaluate your own search | a chave da PR, com texto novo |
| `pob.trade.adv.pasteUrlPh` | Link de uma busca do site de trade | Link to a trade site search | novo |
| `pob.trade.adv.pasteUrlSub` | O Guia baixa os anúncios dessa busca e simula cada um na sua build, sem mudar os filtros dela. | The Guide fetches that search's listings and simulates each one on your build, without changing its filters. | a chave da PR, com texto novo |
| `pob.trade.res.title.1` / `.n` | 1 anúncio simulado / {n} anúncios simulados | 1 listing simulated / {n} listings simulated | novo |
| `pob.trade.res.found` | de {n} encontrados | of {n} found | novo |
| `pob.trade.res.better.1` / `.n` | 1 melhora a build / {n} melhoram a build | 1 improves the build / {n} improve the build | novo |
| `pob.trade.res.change` | Mudar filtros | Change filters | novo |
| `pob.trade.res.upTo` | até {price} | up to {price} | novo |
| `pob.trade.res.pages.1` / `.n` | 1 página / {n} páginas | 1 page / {n} pages | novo |
| `pob.trade.res.openSite` | Abrir a busca no site | Open the search on the site | novo |
| `pob.trade.res.gain` | ganho {pct} | gain {pct} | novo |
| `pob.trade.res.capLost` | {stat} abaixo do máximo | {stat} below the maximum | novo |
| `pob.trade.res.more` | Mais {n} anúncios: | {n} more listings: | novo; seguido das três contagens abaixo |
| `pob.trade.count.better.1` / `.n` | 1 melhora / {n} melhoram | 1 improves / {n} improve | novo |
| `pob.trade.count.same.1` / `.n` | 1 quase igual / {n} quase iguais | 1 about the same / {n} about the same | novo |
| `pob.trade.count.worse.1` / `.n` | 1 piora / {n} pioram | 1 is worse / {n} are worse | novo |
| `pob.trade.res.showAll` | Mostrar todos | Show all | novo |
| `pob.trade.res.empty` | Nenhum anúncio encontrado com estes filtros. | No listings found with these filters. | a chave da PR, com texto novo; fora do canvas |
| `pob.trade.buyFor` | Buscar por {price} | Search for {price} | a chave da PR |
| `pob.trade.buyFor.d` | "Buscar por" abre no site a busca exata deste anúncio, onde dá para falar com o vendedor. | "Search for" opens this listing's exact search on the site, where you can contact the seller. | novo |
| `pob.trade.testComp` | Abrir em Comparar | Open in Compare | a chave da PR, com texto novo |
| `pob.trade.copyItem` | Copiar o item | Copy the item | a chave da PR, com texto novo |

As linhas do anúncio (propriedades, requisitos, modificadores) vêm do site de trade no idioma do jogo, como na janela de
preço: não têm chave.

## B.6 De onde vem cada nome do jogo

Conferidos em 04/12/2026 nos dados do app (`assets/data/`), na lista de itens do site de trade em inglês que o app guarda e
no código do PoB2 0.23.1 instalado.

| No canvas (en) | pt-BR | De onde | Situação |
| --- | --- | --- | --- |
| Sacramental Robe, Votive Raiment, Silk Robe | Traje Sacramental, Indumentária Devocional, Traje de Seda | `names-pt.json`, `bases` | literal |
| Solid Mask, Hunter Hood | Máscara Sólida, Capuz de Caçador | `names-pt.json`, `bases`; a Solid Mask é de Dexterity e Intelligence (`craft/Helmets_dex_int.json`) | literal |
| Ruby Ring, Sapphire Ring, Amethyst Ring | Anel de Rubi, Anel de Safira, Anel de Ametista | `names-pt.json`, `bases` | literal |
| Crown of Thorns (Twig Circlet) | Coroa de Espinhos (Coroa de Galhos) | `names-pt.json`, `uniques` e `bases`; a base, pela lista de itens do site de trade | literal |
| Cloak of Flame (Silk Robe) | Manto das Chamas (Traje de Seda) | `names-pt.json`, `uniques` e `bases`; a base, pela lista do site | literal |
| Life, Mana, Spirit, Energy Shield, Resistances, Fire, Cold, Lightning, Chaos | vida, mana, espírito, escudo de energia, resistências, fogo, frio, elétrico, caos | `GAME_WORDS`, já usados no resumo da C2 | encurtado dos modificadores oficiais |
| Fire Resistance, Cold Resistance | resistência a dano de fogo, resistência a dano de frio | `modificadores.tsv` ("+#% to Fire Resistance" = "+#% à resistência a dano de fogo") | encurtado; novo na tabela |
| Strength, Dexterity, Intelligence | Força, Destreza, Inteligência | `modificadores.tsv` ("+# to Strength" = "+# à Força") | encurtado; novo na tabela |
| Exalted Orb, Divine Orb, Chaos Orb | Orbe Exaltado, Orbe Divino, Orbe do Caos | `GAME_WORDS` (de `names-pt.json`, `items`) | literal, já existe |
| Corrupted | Corrompido | `price.corrupted` (o texto do site de trade) | já existe |
| Body Armour, Helmet, Ring 1, Ring 2 (os slots) | Peitoral, Elmo, Anel 1, Anel 2 | o nome do slot vem do PoB2, em inglês (`gde-core/src/pob/mod.rs`); em português, pela classe do item em `names-pt.json`, `classes` (Body Armours = Peitorais, Helmets = Elmos, Rings = Anéis) | o plural é literal; **o singular não foi conferido** |
| Druid, Witch | — | a classe vem da build do PoB2, em inglês; o app hoje não a traduz | **não conferido**: o nome da classe em português |
| DPS, EHP, Full DPS, Effective Hit Pool | — | o PoB2, que só tem inglês (`Classes/SkillsTab.lua` e `Classes/TradeQuery.lua`) | literal do PoB2; entre parênteses no texto em português |
| Item set, Tree set, Loadout | — | os rótulos do PoB2 ("Item set:", "Tree set:", "Loadouts:"; `Modules/Build.lua`) | literal do PoB2, entre parênteses; o "Loadout" fica sem tradução |
| Rapture Shell, Vile Mantle, Doom Loop, Gloom Band, Woe Coil, Grim Visage, Storm Crown, Corpse Wrap, Wrath Coat, Gale Shell | — | inventados para o exemplo: o nome de item raro é sorteado pelo jogo, e o card mostra o que vem no item | não se aplica |
| Fate of the Vaal | — | liga de exemplo; a lista vem do site de trade | não se aplica |

**Não conferido:** o singular dos slots e a coluna en inteira, que é proposta. **Conferido em 06/12/2026:** o site de
trade em português chama o filtro de preço de "Preço de Compra" (`trade_filters`, `price`, em
`br.pathofexile.com/api/trade2/data/filters`), com mínimo e máximo, e não "Preço máximo"; o PoE2DB em português chama as
classes de Druida, Bruxa, Feiticeira, Guerreiro, Monge, Mercenário, Caçadora e Patrulheira. O "Preço máximo" fica
(decisão do mantenedor, 07/12/2026): é texto do Guia, e não o nome do filtro.
