# Estado do projeto

Última atualização: 09/12/2026 · app em **Rust**, Linux e Windows (em teste) · versão **0.9.4** (09/12/2026: tag `v0.9.4`,
Release pelo `release.yml`; a primeira com o Windows foi a 0.9.0, em 06/12/2026, e a primeira do app em Rust, a 0.7.0, em
03/12/2026).

Ponto de partida para retomar o trabalho, inclusive num chat novo. **Mantenha-o curto**: o que não for estado atual tem lugar
próprio, listado em "Onde está cada coisa".

## Para retomar rápido

1. **O app foi reescrito de Angular + Electron para Rust puro** (decisão do autor, 30/11/2026). As abas, os sete overlays, a
   checagem de preço e o atualizador da 0.6.0 foram portados, mais os pacotes Linux. Três funções ficaram fora de propósito:
   a transmissão no OBS, o selo da live e os endereços fixos do autor (Twitch, YouTube, Discord, GitHub, docs; o GitHub
   atual do projeto pode voltar desde 07/12/2026). **Guias e Builds estão ocultas** desde 02/12/2026, a pedido: fora do
   cabeçalho, com o código e os dados no lugar (`Tab::HIDDEN`).
2. **Linux e, desde a 0.9.0, Windows em teste.** A camada do Windows entrou em 05/12/2026 e abre num Windows 11 com
   bandeja, foco, atalhos e overlays; com o jogo, só foi usada na tela de login e numa checagem de preço
   ([MIGRACAO_RUST.md](MIGRACAO_RUST.md), Fase 4). A 0.9.0 é a primeira Release com o `-portatil.exe` e o `-instalador.exe`;
   quem preferir continua na 0.6.0 em Electron, que lê a mesma config.
3. **Pouco foi usado dentro do jogo:** o HUD, em 01/12/2026 (aparecer por cima do jogo, as setas, fechar e religar,
   arrastar, o foco indo e voltando), e em 03/12/2026 duas checagens de preço, o menu de regex e os atalhos do sistema
   chegando ao Guia. O que falta conferir: [TESTES_PENDENTES.md](TESTES_PENDENTES.md).
4. **Testes:** `cargo test --workspace --tests` com 1.491 testes passando (3 ignorados), e `cargo clippy --workspace --all-targets -- -D
   warnings` limpo (05/12/2026, no Linux, no ramo `divida-tecnica`). No Windows 11, com a camada nova: 1.468 passando (3
   ignorados; os do Linux não rodam lá) e o clippy limpo (05/12/2026); em 08/12/2026, 1.513 passando (3 ignorados) e o
   clippy limpo. **No GitHub, em 06/12/2026:** os workflows
   "Linux" e "Windows" passaram no `main` (clippy, testes e os pacotes; a primeira vez da camada do Windows compilada e
   testada num Linux, e a primeira do `windows.yml`), e de novo na tag `v0.9.0`.
5. **Mantido por Nanow desde 02/12/2026**, em `github.com/Nanow/guia-do-exilado`. O atualizador lê as Releases daqui, e não
   as do app 0.6.0 em Electron: publicar aqui não afeta quem usa aquele app no Windows. Subir só quando o mantenedor mandar.

## Decisões que esperam o mantenedor

- **`rustfmt`:** a CI do Linux instala o componente e nunca o roda, e o código não segue o formato dele (não há
  `rustfmt.toml`; o `cargo fmt --check` mexeria em quase todo arquivo). Adotar, com um `rustfmt.toml` de 120 colunas e um
  commit só de formatação, ou tirar da CI?
- **Issues no GitHub:** estão desligadas no repositório (conferido em 07/12/2026), então o suporte da Ajuda leva só à
  página do projeto, e ninguém consegue relatar um problema por lá. Ligar as Issues (no GitHub: Settings → General →
  Features) e trocar o texto da Ajuda para mandar quem precisa de ajuda até elas?
- Assinar o `.exe` e os defeitos que continuam na 0.6.0: [MIGRACAO_RUST.md](MIGRACAO_RUST.md), no fim.
- **As funções novas do `upstream`** (a 0.8.0 e a 0.8.1 dele, ainda em Electron): o plano de 09/12/2026, com o que entra,
  o que fica de fora e oito decisões, em [PLANO_FUNCOES_UPSTREAM.md](PLANO_FUNCOES_UPSTREAM.md). As cinco correções
  pequenas (o bloco U) entraram no `main` pelo PR #67 em 09/12/2026. No mesmo dia, no ramo
  `cronometro-e-busca-configuracoes`: **A2**, o cronômetro que recomeça quando o personagem é recriado (a
  run guarda o dono), e **C1**, a busca nas Configurações (Ctrl+F). Nada disso foi usado no jogo; o A2 se confere
  recriando um personagem, mesmo antes da 1.0. O resto espera as decisões.
- **Configurações reorganizadas** (canvas "Configurações — reorganização", 09/12/2026): implementado no mesmo dia, sem
  commit, com as decisões abertas do canvas tomadas pelo padrão dele, à espera do mantenedor: a liga mora em Jogo; o
  PoB2 tem seção própria; os nomes "Popup do item" e "Popup de waystone"; teclas só mudam em Atalhos (nas outras seções
  ficam só para ver); a Versão dentro do Sobre; o som e o widget dos alarmes nas Configurações → Ferramentas; na
  Economia, "Ver liga" com "Mudar a sua liga…". Detalhes em
  [funcionalidades/visao-por-aba.md](funcionalidades/visao-por-aba.md), "Configurações".
- **Planejador de Craft** (o caminho mais barato até o item): **implementado em 08/12/2026** no ramo `craft-planejador`,
  como subaba do Craft ([funcionalidades/craft.md](funcionalidades/craft.md), "Planejador"); nada usado no jogo. Ainda
  esperam o mantenedor: "N de M" e o catálogo de receitas; desde a tarde de 08/12/2026 há a prioridade "Menos passos", a
  profanação, o Homogenising (também nas receitas de Essência e Profanação), as tags na tela e os valores em Divine,
  Exalted ou Chaos (o seletor de ícones ao lado das subabas vale também para a bancada)
  ([ESTUDO_PLANEJADOR_CRAFT.md](ESTUDO_PLANEJADOR_CRAFT.md), seção 11). Depois, ainda em 08/12/2026, o começo do motor novo:
  a conta em blocos com o recomeço como um número só, e a simulação dividida entre os núcleos (seções 4 e 7). **Em
  09/12/2026, o preço deixou de decidir:** tudo vai pelos passos (a escolha "Mais barato / Menos passos" saiu), o custo é
  só referência, e a lista "Materiais na conta" deixa o jogador desmarcar o que não quer usar (começam desmarcados o
  Omen of Homogenising Exaltation, o Erasure, o Annulment de lado e o Whittling) (seção 11).

**Decididas em 07/12/2026:** o suporte da Ajuda aponta para o GitHub do projeto (feito); "Soquetes" virou o
nome do jogo, "Encaixes" (`{game:sockets}`); o `Ctrl+D` fica como está; o "Preço máximo" da busca de upgrade fica; o
`malloc_trim` fica de fora. **Em 09/12/2026**, as teclas de fábrica da checagem de preço trocaram de lugar: `Ctrl+D`
é a que fica na tela (a escolha do plano), `Ctrl+Alt+D` a que fecha sozinha (com tudo marcado).

## Pontos conhecidos, não corrigidos

- O socket da instância única aceita recado de qualquer usuário da máquina (ver [SEGURANCA.md](SEGURANCA.md), "Pontos
  conhecidos").
- No GNOME (sem `wlr-layer-shell`) os overlays vão em janela comum sempre por cima, pelo X11, sem a região de clique: só
  conferido aqui, forçando o caminho (`GDE_OVERLAYS=janela`), nunca no GNOME.
- O app regrava o `config.json` uma vez na abertura (o Electron grava `1` onde o Rust grava `1.0`): inofensivo.
- O `scripts/atalhos-cosmic.py` registra o `Ctrl+D` e o `Ctrl+Alt+D` da checagem de preço no desktop (decisão do mantenedor,
  02/12/2026). Eles valem fora do jogo também: o terminal e o navegador deixam de receber essas teclas. Para tirar:
  `python3 -I scripts/atalhos-cosmic.py priceCheck= priceLocked=`.

## Waystones da 0.5 conferidas no site de trade (06/12/2026), sem o jogo

A busca de Mapas → "Buscar no site de trade" achava 0 pedras-guia com o 013 marcado. Numa amostra de 60 pedras-guia
raras de tier 15 da Runes of Aldur (0.5), os outros 32 modificadores têm o mesmo texto e o mesmo id da `TRADE_STATS`;
o 013 (raros com modificador a mais), o 045 (projéteis) e o 046 (área de efeito) não aparecem em nenhuma da liga, embora
o poe2db ainda os liste. Os três viraram "de versões antigas" (`CURRENT_WAYSTONE_MODS`, em `gde-core/src/maps.rs`) e o
modelo "Raros" ficou com a raridade de monstros e o pack size. O `map-mods.json` não mudou.

## Medido antes da 1.0 (noite de 02 para 03/12/2026, sem o jogo)

Todas as baterias passaram (testes, clippy, as 32 telas na bateria de captura, os comportamentos da abertura e dos overlays,
os pacotes `.deb` e `.tar.gz`). Tempos iguais aos de 01/12/2026. Uma otimização entrou: **as listas do site de trade não
ficam mais na memória** quando estão gravadas no disco. Com a checagem de preço ligada, a bandeja caiu de 50–69 para 28–39
MB e a janela aberta, ~25 MB; a primeira checagem da sessão leva +4 ms por lista. Números, o que não foi explicado e o que
ficou para depois (as capas de Guias e Builds, se as abas voltarem): [OTIMIZACAO.md](OTIMIZACAO.md).

## Overlays redesenhados em 03/12/2026, sem teste no jogo

A pedido, o HUD, o popup de item e de waystone, os menus de macros e de RegEx e os widgets de alarme e de nota seguem o canvas
"Overlays — redesenho", como a janela de preço já seguia o dela. O que mudou está em
[funcionalidades/visao-por-aba.md](funcionalidades/visao-por-aba.md), "Por cima do jogo". Dado novo: as teclas de voltar e
avançar a etapa vão no retrato do HUD (`prev_key`, `next_key`), para o aviso de tela cheia dizer quais são. Na lista aberta da
waystone, os modificadores de atenção também mudam de nota com um clique (antes ficavam fora dela). Conferido em captura, nos
dois idiomas; **nada foi usado dentro do jogo.**

## Aba PoB2: interface aprimorada (09/12/2026, na 0.9.4), sem teste no jogo

O desenho do canvas "PoB2 — interface aprimorada": a faixa da build no topo (números, resistências, "Trocar build"),
o "Antes de começar" sem PoB2 ou sem build, o Comparar em duas colunas com a figura do item e os últimos comparados, e o
Buscar upgrade com os slots da build em grade. Conferido em captura nos dois idiomas (`cargo run -p gde-ui --example
pob_aba`); o que muda: [releases/v0.9.4.md](releases/v0.9.4.md); como funciona:
[funcionalidades/comparador.md](funcionalidades/comparador.md).

## Aba PoB2: o comparador (C4) e a busca de upgrades (C5), 05/12/2026, sem teste no jogo

O PoB2 saiu de Ferramentas e virou uma aba própria, entre Craft e Economia, com duas subabas
([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md), "Andamento"):

- **Comparar:** a pasta do PoB2, as builds, o resumo e o "Testar um item" (colar o Ctrl+C do jogo). No jogo, o atalho
  `hotkeys.pobCompare` copia o item sob o mouse e mostra o **card** no lugar da janela de preço, com uma das quatro faixas
  (melhora, troca, quase igual, piora) e os números do PoB2; a tecla de novo no mesmo item mostra o outro slot. O popup de
  item ganhou "Na sua build" (Comparar no PoB2, Buscar upgrade).
- **Buscar upgrade:** o PoB2 calcula os pesos do slot, o site de trade devolve os anúncios (sem login: até 12
  modificadores numa busca de contagem, mais os atributos da build) e cada anúncio volta ao PoB2. Progresso, botão de
  parar, lista com o veredito, "Buscar por <preço>" e "Abrir em Comparar". Conferido com buscas de verdade (capacete e
  anel, sem 429) e em captura nos dois idiomas. Ajustes do mesmo dia: o preço com o ícone da moeda, o resumo dos filtros
  numa faixa com o botão "Mudar filtros", as setas de DPS e EHP pequenas e de traço, e os links da tela em cobre.
  **Armas** entraram no mesmo dia: as duas mãos do conjunto em uso, com a categoria tirada do item da mão (varinha busca
  varinhas; foco, focos). Conferido com o site (foco: 36 achados, 10 simulados, 10 melhoram).

Ficou para depois: a configuração da build (Item set, Tree set, Loadout), os perfis com código e o `pobb.in`, "Outra conta
do PoB2", exigir ou proibir modificador, "Avaliar uma busca sua", e frascos, patuás e joias na busca. **Nada foi
usado dentro do jogo** (a C6, com o mantenedor: [TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 9).

**Os documentos da C6 (05/12/2026):** como funciona em [funcionalidades/comparador.md](funcionalidades/comparador.md) (de
onde vem cada número, a regra do veredito, a busca e o que não é avaliado); a aba PoB2 e o card na ARQUITETURA, na
SEGURANCA, nas LIMITACOES, no README e na visão por aba; os créditos no NOTICE (o PoB2, as ideias da PR #2 do `upstream` e
o Rusty PoB, de quem nenhum código foi copiado) e na tela Sobre.

## A camada do Windows (05/12/2026), sem teste no jogo

A pedido, num Windows 11 de verdade e sem o jogo instalado (o que só o jogo mostra está em
[TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 8; o que entrou e as decisões, na Fase 4 do
[plano da migração](MIGRACAO_RUST.md)):

- **O crate `gde-win32`**, o único com `unsafe`, e a pasta `gde-platform/src/windows/`: foco do jogo pela cascata da 0.6.0,
  envio de tecla (`SendInput`), atalhos pelo `RegisterHotKey` só com o jogo em foco, o ESC tocado de leve devolvido ao jogo,
  as cópias do jogo pelo dono da área de transferência, o aviso de jogo como administrador, bandeja (`tray-icon`), som
  (`PlaySound`) e o idioma da primeira abertura (o do Windows).
- **Overlays:** o processo abre pelo `start_system` do Windows, e as janelas aparecem sem tirar o foco de quem está na
  frente, fora da barra de tarefas; a escala do app é dividida pela do Windows. Conferido com o exemplo `overlays`. Os
  menus de macros e de regex também não tiram o foco do jogo (06/12/2026): as teclas deles viram atalhos enquanto estão à
  vista. Lugar e tamanho vão em pixels de verdade pelo `gde-win32` (06/12/2026): com a escala acima de 100%, o HUD saía
  25% maior. Conferido com dois monitores de escalas diferentes (100%/125% e 150%/100%) pelo exemplo, e com o jogo na
  tela principal a 150% (a janela de preço). O jogo na outra tela, ainda não.
- **O `Client.txt`** pela busca da 0.6.0 (Steam, GGG e Epic em cada unidade local, com a pasta da Steam do registro).
- **O `.exe`:** a versão nas Propriedades do arquivo (`VERSIONINFO`) e o C runtime dentro (`crt-static`), o que acabou com
  o aviso `LNK4098` e com a dependência do `VCRUNTIME140.dll`. O `cargo xtask pacotes` gerou o portátil lá (59 MB), que
  abre, e em 06/12/2026 o instalador (30,5 MB, NSIS 3.13), depois de os caminhos do `.nsi` passarem a usar `\`.
- **Os dois `.exe` na Release (06/12/2026):** o `windows.yml` gera os pacotes, e o `release.yml` o roda junto com o do
  Linux e põe os seis no rascunho. Rodou na tag `v0.9.0`, a primeira Release com o Windows.
- **Conferido lá:** a instância única pelo named pipe, o `.exe` de release sem console, a aba PoB2 com o PoB2 da máquina
  (as builds no OneDrive, o caminho agora com uma barra só) e a comparação de um item pelo processo `--pob`.
- **O travamento na troca do idioma do teclado (06/12/2026):** a janela escondida do OpenGL do wgpu nunca respondia ao
  Windows e travava o Guia inteiro, até o "Sair". O wgpu agora vai sem o OpenGL (só Vulkan e DirectX 12). Reproduzido
  mandando o pedido de troca ao processo: com o OpenGL o Guia trava, sem ele não. O Alt+Shift com a janela do Guia na
  frente, ainda não (seção 8 do [TESTES_PENDENTES.md](TESTES_PENDENTES.md)).

## Fase 1 do plano feita (05/12/2026)

As sobras do corte ([MIGRACAO_RUST.md](MIGRACAO_RUST.md), "Fase 1"): o `scripts/i18n-do-ts.py` saiu (os `.lang` são a
fonte desde o corte; o script continua no git); as Actions do GitHub subiram para as versões do Node 24 (`checkout@v7`,
`cache@v6`, `upload-artifact@v7`, `download-artifact@v8`), **ainda sem rodar no GitHub**; e os "Fase N" da numeração
antiga nos comentários do código viraram nomes ("a camada Linux", "os overlays", "quando o Windows entrar").

## Dívidas técnicas pagas (05/12/2026)

As que não pediam decisão, achadas numa revisão do código depois da Fase 1:

- **A tela "em breve" das abas** era um braço do `match` que nenhuma aba alcançava (todas têm tela) e mostrava a numeração
  antiga das fases. Saiu, com as funções e as 18 chaves que só ela usava; a do Profit Calculator, dentro de Ferramentas,
  continua.
- **Os botões do cabeçalho** (Configurações, Ajuda, minimizar, esconder) ganharam o nome ao passar o mouse, como o
  `title` da 0.6.0. As três caixinhas de dica que existiam (ferramentas, Craft, Guias) viraram uma só, `widgets::tip`
  e `widgets::hint`. **Não conferido com o mouse.**
- **Referências ao plano antigo** ("§2 do plano", "§6"…, de um arquivo que não existe mais) apontam para o documento
  certo; "app atual", que quer dizer o app em Electron, virou "app em Electron" (285 trocas); um link quebrado na
  documentação do código; os `#[allow]` viraram `#[expect]`, que avisa quando a exceção deixa de ser necessária.
- **Documentos:** a CI e as Releases já rodaram no GitHub e as duas Releases têm AppImage (o LIMITACOES e o
  TESTES_PENDENTES diziam que não).

## PoB2 (Alpha), 04/12/2026, sem teste no jogo

Começo do comparador com o Path of Building 2 ([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md), "Andamento"), no
"modo ponte": o Guia usa o PoB2 que o jogador instalou. A subaba nova acha o PoB2 (no Linux, o Rusty PoB do Flathub ou o
comum), lista as builds salvas nele e mostra o resumo que o PoB2 gravou em cada uma. Nunca lê o `Settings.xml` do PoB2,
que guarda o login do jogador. Conferido em captura nos dois idiomas, com o PoB2 desta máquina. Para o PoB2 fora das
pastas conhecidas, um campo **Pasta do PoB2** na mesma subaba (gravado em `pob.pobPath`, a chave da PR do `upstream`), que
vale no lugar da procura.

**O motor (Fase C2):** o crate `gde-pob` roda o PoB2 instalado num LuaJIT embutido (`mlua`, modo seguro), no processo
`guia-do-exilado --pob`, aberto só quando pedido, com prazo, reabertura depois de queda e fechamento quando parado. Carrega
uma build e compara um item (texto do jogo em inglês) em cada slot onde ele cabe, com os mesmos números do PoB2. O Lua só
lê arquivos pela cerca: a pasta do PoB2, sem `userdata/` e sem o `Settings.xml`; não grava nada. Conferido com o PoB2
0.23.1 desta máquina (`cargo run -p gde-pob --example avaliar`). O `.exe` do motor compila para Windows; não foi rodado.

## Corrigido em 02/12/2026, sem teste no jogo

Os defeitos achados na revisão dos documentos: a frase oficial da GGG na tela Sobre ([POLITICAS_GGG.md](POLITICAS_GGG.md),
ponto 6), o "Copiar item" do Craft, os textos que não batiam com o código, o "({code})" sem número, a cópia do preço no modo
atalho do sistema, as capas e a prévia soltas ao fechar a janela, entre outros. **O Flux mudou de regra:** troca todas as
resistências, como diz o texto do jogo, e não mais uma ([funcionalidades/craft.md](funcionalidades/craft.md)).

**Craft, pool por tipo de modificador** (a pedido, depois da revisão da checagem de preço): a pool, a busca, o tier e a
estrela das chances passaram a ser por tipo, não por família. Antes, numa varinha, o Fire, o Cold, o Lightning, o Chaos e o
Spell Physical Damage viravam uma linha só, e os tiers de cintos, amuletos e cajados saíam errados. A regra do jogo (um por
família no item) não mudou. Detalhes: [funcionalidades/craft.md](funcionalidades/craft.md), "Família e tipo".

**Checagem de preço, todos os prefixos e sufixos viram filtro** (a pedido, depois da revisão com a lista real do site): ~8%
das linhas eram só contadas como "não reconhecida(s)" (o "reduced" que o site escreve "increased", o número fixo no texto do
site, plural, "(Charm)", o "+4(3)", as relíquias), e 8 modificadores de armadura e arma achavam a versão global do site em
vez da "(Local)". Hoje 856 de 858 linhas acham; as duas que sobram o site não tem. O cliente em português traduz os
"reduzidos" pela frase oficial do PoE2DB. **Nenhuma busca com esses filtros foi feita no site de verdade.** Detalhes:
[funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "Do texto do item ao modificador do site".

## Próximos passos

- **Windows:** a camada entrou em 05/12/2026 e saiu na 0.9.0 (seção acima). Falta usá-la com o jogo
  ([TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 8), conferir o instalador publicado (instalar, atalhos,
  desinstalar), ver o atualizador do Windows na próxima versão e decidir a assinatura do `.exe`. O caminho inteiro, as
  decisões e o histórico estão na Fase 4 do [plano da migração](MIGRACAO_RUST.md); a arquitetura, em
  [ARQUITETURA.md](ARQUITETURA.md), "Para o Windows".
- **Comparador com o PoB2:** a C6 no jogo, com o mantenedor ([TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 9; os
  documentos já foram feitos), e o que ficou para depois da C4 e da C5 ([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md), "Andamento").
- Profit Calculator (hoje "em breve" em Ferramentas), o resto do Craft e as próximas fases da checagem de preço.

## Onde está cada coisa

| Assunto | Arquivo |
| --- | --- |
| O que o app faz (visão do jogador) | [README](../README.md) |
| Como o código é organizado | [ARQUITETURA.md](ARQUITETURA.md) |
| Regras do projeto e como trabalhar | [REGRAS.md](REGRAS.md) |
| O plano da migração: as fases que faltam (o Windows inclusive), decisões e riscos | [MIGRACAO_RUST.md](MIGRACAO_RUST.md) |
| O que trazer das versões novas do `upstream` | [PLANO_FUNCOES_UPSTREAM.md](PLANO_FUNCOES_UPSTREAM.md) |
| Segurança, privacidade, regras da GGG | [SEGURANCA.md](SEGURANCA.md) · [PRIVACIDADE.md](PRIVACIDADE.md) · [POLITICAS_GGG.md](POLITICAS_GGG.md) |
| Limitações conhecidas · o que testar no jogo | [LIMITACOES.md](LIMITACOES.md) · [TESTES_PENDENTES.md](TESTES_PENDENTES.md) |
| Como cada função funciona | [Visão por aba](funcionalidades/visao-por-aba.md) e os outros arquivos de `funcionalidades/` |
| Memória e desempenho · o que veio do Exile-UI | [OTIMIZACAO.md](OTIMIZACAO.md) · [migracao-exile-ui.md](migracao-exile-ui.md) |
| Estudos e a arte dos atos | [ESTUDO_CRAFT.md](ESTUDO_CRAFT.md) · [ESTUDO_PLANEJADOR_CRAFT.md](ESTUDO_PLANEJADOR_CRAFT.md) · [ESTUDO_PRICE_CHECK.md](ESTUDO_PRICE_CHECK.md) · [ARTE_PROMPTS.md](ARTE_PROMPTS.md) |
| Histórico (até a 0.6.0, em Electron) | [CHANGELOG.md](CHANGELOG.md) · [`releases/`](releases/) · [BRIEFING_INICIAL.md](BRIEFING_INICIAL.md) · [PROPOSTA_ORGANIZACAO_DOCS.md](PROPOSTA_ORGANIZACAO_DOCS.md) |
| Pacotes Linux | [`empacotamento/linux/LEIA.md`](../empacotamento/linux/LEIA.md) |
| Dependências corrigidas à mão | [`vendor/LEIA.md`](../vendor/LEIA.md) |
| Itens de teste copiados do jogo | [`crates/gde-core/tests/itens/README.md`](../crates/gde-core/tests/itens/README.md) |

Depois de cada entrega: atualizar este arquivo, o [TESTES_PENDENTES.md](TESTES_PENDENTES.md) e, se mudar a estrutura do código,
a [ARQUITETURA.md](ARQUITETURA.md).
