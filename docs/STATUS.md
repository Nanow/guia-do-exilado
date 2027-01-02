# Estado do projeto

Última atualização: 02/01/2027 · app em **Rust**, Linux e Windows (em teste) · versão **0.9.28** (01/01/2027: tag `v0.9.28`,
Release pelo `release.yml`; a primeira com o Windows foi a 0.9.0, em 06/12/2026, e a primeira do app em Rust, a 0.7.0, em
03/12/2026).

Ponto de partida para retomar o trabalho, inclusive num chat novo. **Mantenha-o curto**: o que não for estado atual tem lugar
próprio, listado em "Onde está cada coisa".

## Para retomar rápido

1. **O app foi reescrito de Angular + Electron para Rust puro** (decisão do autor, 30/11/2026). As abas, os sete overlays, a
   checagem de preço e o atualizador da 0.6.0 foram portados, mais os pacotes Linux. Três funções ficaram fora de propósito:
   a transmissão no OBS, o selo da live e os endereços fixos do autor (Twitch, YouTube, Discord, GitHub, docs; o GitHub
   atual do projeto pode voltar desde 07/12/2026). **Guias está oculta** desde 02/12/2026, a pedido: fora do
   cabeçalho, com o código e os dados no lugar (`Tab::HIDDEN`). Builds saiu junto, voltou em 10/12/2026, com a aba
   "Minha build" ao lado, e **saiu de novo em 18/12/2026**, a pedido (a Minha build ficou). No mesmo dia, o **PoB2 foi para
   dentro da Minha build**: seis abas no cabeçalho.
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
   clippy limpo; em 09/12/2026, depois da revisão da arquitetura, 1.586 passando (3 ignorados) e o clippy
   limpo, e na 0.9.7, 1.588 (3 ignorados). Na 0.9.8, com a aba PoB2 em bancada e a "Minha build", 1.665
   passando (4 ignorados) e o clippy limpo; na 0.9.9, depois das melhorias de desempenho, 1.682 (4
   ignorados), na 0.9.10, com a Minha build arrumada, 1.684 (4 ignorados), na 0.9.11, com os overlays
   arrastados pelo cabeçalho e a Regex nas Ferramentas, 1.703 (4 ignorados), na 0.9.12, com o Planejador de Craft
   sem aposta e o plano guiado, 1.723 (4 ignorados), na 0.9.13, com os materiais do Craft com descrição e pesquisa,
   1.725 (4 ignorados), na 0.9.14, com Alarmes, Notas e Trocas redesenhados, 1.736 (4 ignorados), e na 0.9.15, com as
   mudanças da 1.0 do jogo, 1.766 (4 ignorados), na 0.9.16, com o que apareceu nos dois primeiros dias da liga, 1.776
   (4 ignorados), na 0.9.17, com os Bloodvials na bancada do Craft e o PoB2 0.26.0, 1.790 (4 ignorados), na 0.9.18,
   com a busca de upgrades que exige, proíbe e escolhe o conjunto de armas, 1.824 (6 ignorados), na 0.9.19, com o lado
   Sai do Comparar corrigido, 1.825 (6 ignorados), na 0.9.20, com o preço dos únicos pelo poe.ninja e a busca de
   amuletos corrigida, 1.840 (6 ignorados), na 0.9.21, com o que saiu para a 1.0 do jogo até 16/12/2026, 1.853 (6
   ignorados), na 0.9.22, com o PoB2 dentro da Minha build, 1.860 (6 ignorados), na 0.9.23, com o que saiu até
   21/12/2026, 1.863 (6 ignorados), na 0.9.24, com os Forgemarks no Craft e a prévia do anúncio corrigida no Windows,
   1.877 (6 ignorados), na 0.9.25, com a 1.0.1 do jogo, o PoB2 0.28 e quatro regras do Craft corrigidas, 1.893 (6
   ignorados), na 0.9.26, com a busca de mapas refeita, as tábuas e o aviso de versão nova, 1.958 (6 ignorados), na
   0.9.27, com a busca no limite do site, a revisão dos ids de modificador e o Colar da Bancada, 1.998 (6 ignorados), e na
   0.9.28, com a faixa de negativo a positivo lida na checagem de preço, 2.001 (6 ignorados) e o clippy limpo, no Windows.
   **No GitHub, em 06/12/2026:** os workflows "Linux" e "Windows" passaram no `main` (clippy, testes e os pacotes; a
   primeira vez da camada do Windows compilada e testada num Linux, e a primeira do `windows.yml`), e de novo na tag
   `v0.9.0`.
5. **Mantido por Nanow desde 02/12/2026**, em `github.com/Nanow/guia-do-exilado`. O atualizador lê as Releases daqui, e não
   as do app 0.6.0 em Electron: publicar aqui não afeta quem usa aquele app no Windows. Subir só quando o mantenedor mandar.
6. **Na 0.9.26 (28/12/2026, PRs #144, #145 e #146):** o aviso de versão nova refeito, pelo desenho que o mantenedor
   escolheu: faixa debaixo do cabeçalho, selo no cabeçalho depois do "Depois", e ponto, dica e item de menu na bandeja;
   sem notificação do sistema e sem nada por cima do jogo. As notas e o que não foi conferido (a bandeja no Linux, o
   item do menu, uma atualização de verdade) estão em [releases/v0.9.26.md](releases/v0.9.26.md).
   **No mesmo dia, a busca de mapas refeita e as tábuas** (canvas "Mapas e tábuas"; regras do último commit MIT do
   `upstream`, o `305b480`): Mapas › Buscar (era "RegEx") com a busca do baú no idioma do jogo, sem acertar nome nem
   nota de preço, a "Busca mais curta", o salvar no F6 e os filtros do site de trade; os 17 modificadores abissais; as
   tábuas na Criar Regex (Ferramentas › Regex), com a mesma busca no site; e a tábua na checagem de preço (pela base,
   com as utilizações e só o que pesa no preço marcado). Nada disso foi testado dentro do jogo; as notas dizem o resto.
7. **Na 0.9.27 (01/01/2027, PRs #148, #149, #150 e #151):** as notas estão em [releases/v0.9.27.md](releases/v0.9.27.md). O
   `Ctrl+Alt+D` com a quantidade de prefixos e de sufixos marcada, o Colar na Bancada do Craft, a busca no limite do site
   sem login e **a revisão de todos os ids de modificador** do site de trade: textos com mais de um id,
   cerca de 400 frases e as 222 habilidades que faltavam, a tradução do português e as runas do editor. O que foi
   feito e como repetir: [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "A revisão de todos os
   ids". Nada foi testado dentro do jogo.
8. **Na 0.9.28 (01/01/2027, PR #153):** a faixa que vai de negativo a positivo (`+20(-40-+40)%`), que tirava da busca de preço as
   três resistências do Ventor's Gamble; o mesmo no jogo em português e no texto que vai para o PoB2. As notas:
   [releases/v0.9.28.md](releases/v0.9.28.md). Nada foi testado dentro do jogo.

## PoE2 1.0 (11/12/2026)

A 1.0 do jogo (liga Conquerors of Wraeclast) abriu em 11/12/2026, e o app foi adaptado no mesmo dia, a pedido (PR #111,
**saiu na 0.9.15**, em 12/12/2026); fora os testes, só foi vista pelo modo captura (a Campanha no Ato 5 e a Bancada do
Craft). O que mudou para o jogador está em [releases/v0.9.15.md](releases/v0.9.15.md); o que ainda vem da 0.5 ou não
foi conferido, em
[LIMITACOES.md](LIMITACOES.md), "Jogo e dados". Em resumo:

- **Feito:** os Atos 5 e 6 no lugar dos Interlúdios (guia, áreas, bônus, cronômetro de seis atos); as classes de item
  novas (três escudos, espadas, adagas, armadilhas) na checagem de preço, no comparador e na regex de vendedor; o Flux
  da 1.0; os dados do Craft reimportados do PoE2DB, com quatro classes novas; o PoB2 0.25.0 conferido, com o terceiro
  conjunto de armas; os preços do poe.ninja em Exalted convertidos para Divine; o importador do Craft em Rust
  (`cargo run -p gde-importar -- craft`, no lugar do script em Python, que não rodava no Windows).
- **Decisões tomadas pelo recomendado, à espera do mantenedor:** os Atos 5 e 6 entram como rascunho, escritos das
  páginas do PoE2DB; o recorde da campanha recomeça na 1.0 (a campanha de antes continua guardada e, na planilha, ganha
  as colunas dos Interlúdios); os escudos são três opções na regex; o id de cada modificador do Craft é montado pelo
  importador (o PoE2DB passou a mandar ofuscado o `hover` de onde ele saía, e o importador não o decodifica); os três
  escudos do Craft ficam com os modificadores da 0.5 até o PoE2DB ter a calculadora deles inteira (em 14/12/2026 a de
  dois deles veio incompleta, e só as bases foram trocadas pelas da 1.0); o peso dos
  modificadores que o PoE2DB ainda lista sem peso (799 de 6.922 tiers, as classes novas inteiras) é estimado pelo
  importador, pelos dados de antes, e o modificador que a página lista sem ser da classe fica de fora
  ([funcionalidades/craft.md](funcionalidades/craft.md), "O peso provisório").
- **Na 0.9.16 (13/12/2026, PR #113):** o que o Exile-UI 1.67.1, o poe.ninja, o site de trade e o
  PoE2DB trouxeram nos dois primeiros dias da liga. Os 17 mapas novos no registro; a rota dos Atos 5 e 6 revista (ainda
  rascunho) e os dois livros do Ato 6 confirmados; as categorias Verisium e Forgemarks & Bloodmarks na Economia e na
  checagem de preço; o preço das ligas no Craft; os dados do Craft reimportados, com a fonte Bloodmarks na aba
  Outros; 25 ícones; a conversão de Exalted para Divine conferida com uma resposta de verdade. As notas estão em
  [releases/v0.9.16.md](releases/v0.9.16.md). Conferida só pelos testes.
- **Na 0.9.17 (14/12/2026, PRs #115, #116 e #117):** as runas da 1.0 (Exiled Exchange 2
  1.0.101), com os três escudos e a armadilha achando as runas pelo tipo de cada um; as bases da 1.0 nos três escudos
  do Craft, com os modificadores de antes; 103 nomes em português e 131 figuras de itens da 1.0. As notas estão em
  [releases/v0.9.17.md](releases/v0.9.17.md). Conferido só pelos testes (1.778 passando, 4
  ignorados, e o clippy limpo, no Windows). No mesmo dia, **os Bloodvials viraram materiais da bancada do Craft**: a
  aba Bloodmarks, nas 40 classes que têm Bloodmark, troca o sufixo que o jogador clicar por um Bloodmark já fraturado
  ([funcionalidades/craft.md](funcionalidades/craft.md), "O Bloodvial"). Em inglês também com o jogo em português, por
  decisão do mantenedor. Conferido pelos testes (1.790 passando, 4 ignorados, e o clippy limpo, no Windows) e pelas
  capturas do exemplo `craft`, não no jogo. E **o PoB2 0.26.0 foi conferido** ("Comparador com o PoB2", em
  "Próximos passos"): o aviso de versão não conferida some para quem o atualizou.
- **Na 0.9.21 (16/12/2026, PR #127):** as tábuas na Economia e os links de Ritual, Delirium e Breach corrigidos, 254 nomes
  em português, 27 modificadores na regex de vendedor, 161 gemas, o chefe de 17 mapas, 3 runas e 5 figuras. As notas
  estão em [releases/v0.9.21.md](releases/v0.9.21.md). Conferida pelos testes, pelas capturas, pelos preços lidos do
  poe.ninja e no jogo, pelo mantenedor, em 16/12/2026.
- **Na 0.9.23 (21/12/2026, PR #134):** a checagem de 21/12/2026, com o que saiu desde 16/12/2026. As notas estão em
  [releases/v0.9.23.md](releases/v0.9.23.md). O PoB2 0.27.0 conferido, os 9 mapas que a 1.0.0c do jogo ligou, o peso de verdade das
  adagas no Craft, 8 essências e 5 ligas nas armadilhas, três valores do Craft que a 1.0.0c mudou, a figura das três
  moedas renomeadas (Sanguar Resin, Thread e Oil) e 7 nomes em português. O Exile-UI 1.67.2 e o Exiled Exchange 2
  1.0.104 não trouxeram nada que entrasse. Conferida pelos testes, pelas capturas e pelo PoB2 instalado, não no jogo.
- **Falta:** usar no jogo o que veio antes da 0.9.21; a ilustração dos Atos 5 e 6; as builds do catálogo para a 1.0; a missão da liga no
  guia; os modificadores dos escudos do Craft e os pesos de verdade dos 644 tiers que ainda são estimados, quando o
  PoE2DB os tiver inteiros; duas runas
  "Legacy of" sem efeito na fonte (Ervig's Cane e Rondel de Ezo); os Bloodmarks em português (o PoE2DB já tem os
  textos; a decisão é do mantenedor); o Bloodvial no Planejador; e a busca de upgrades de escudo com o PoB2 0.28, que
  espera o PoB2 trazer de volta os pesos dos modificadores de escudo.
- **Na 0.9.25 (27/12/2026, PRs #140, #141 e #142):** as notas estão em [releases/v0.9.25.md](releases/v0.9.25.md).
  **A checagem de 22/12**: o importador do Craft lê o formato novo do PoE2DB (soquetáveis numa lista por tipo, sem o
  `Code`), 23 soquetáveis a mais em 11 classes de arma e 2 nomes em português. **Quatro regras da bancada do Craft
  corrigidas**, achadas numa comparação com o emulador do Craft of Exile (fechado: só segunda opinião) e confirmadas
  no PoE2DB: o Alchemy no item mágico; o Jawbone na aljava (era o Rib); profanar o item cheio tira um modificador ao
  acaso (a bancada recusava), e a Mark of the Abyssal Lord sai sempre; e o limite de prefixos e sufixos pela base
  (Dusk, Gloam, Penumbra, Tenebrous, Lament, Portent, Absent, Twisted e Distorted), na bancada e no Planejador
  ([funcionalidades/craft.md](funcionalidades/craft.md), "Regras implementadas"). Conferidas só pelos testes, e o
  mágico dessas bases com 1 + 1 é suposição. **A checagem de 26/12**, com a 1.0.1 do jogo (23/12/2026), o PoB2 0.28 e
  o Exile-UI 1.67.3.
  **O PoB2 0.28.0 e o 0.28.1 conferidos**: a categoria do Targe, que eles mandam errada ao site, o Guia corrige; a busca
  de upgrades de escudo espera o PoB2, que veio sem os pesos ([LIMITACOES.md](LIMITACOES.md), "Comparador e busca de
  upgrades"). **O Craft reimportado**: os Bloodvials em escudo, broquel, foco e cetro (46 classes), 27 bases, duas
  essências, o Bat Idol, o sufixo novo do cetro (também na regex de vendedor) e os valores da 1.0.1. **As runas do
  Exiled Exchange 2 1.0.104**: 9 "Legacy of" a mais no editor de runas, e o tempo de três efeitos em segundos (a
  fonte dá milissegundos). 2 gemas de suporte, 39 nomes em português e 5 corrigidos, 35 figuras e o chefe do
  Mausoleum. O importador do Craft passou a guardar sozinho os modificadores dos três escudos e o português que a
  página perdeu. Conferida pelos testes (1.893 passando, 6 ignorados, e o clippy limpo, no Windows), pelas capturas da
  bancada, pelo PoB2 0.28.1 instalado e por buscas de verdade no site de trade; nada no jogo.
- **Na 0.9.24 (21/12/2026, PRs #136, #137 e #138):** as notas estão em [releases/v0.9.24.md](releases/v0.9.24.md).
  **Os Forgemarks na bancada do Craft**, a pedido: a aba Forgemarks com as moedas do lugar da peça, a marca no
  modificador clicado e o botão Reforjar, que a troca por um fraturado; as três Sanguar sobem 1 tier. Os Irons, Hides e
  Golds ganharam o nome em português ([funcionalidades/craft.md](funcionalidades/craft.md), "Os Forgemarks"). O lado
  do fraturado, a reforja sem custo e as outras moedas recusadas com marca à espera são suposições. **O quadrado preto
  no lugar da prévia do anúncio**, na janela de preço, corrigido no Windows: com o DirectX 12 ficavam pretas a janela
  que deixa o clique passar e a janela vazia; o Guia agora declara ao Windows como ela se mistura e encobre a janela
  sem nada a mostrar ([LIMITACOES.md](LIMITACOES.md), "Sistema"). E o `quests.json` com Sanguar Resin no prêmio de duas
  missões, no lugar de Crimson Copper (decisão do mantenedor); só o dado: o guia não mostra o prêmio dessas duas.
  Conferida pelos testes e pelas capturas (a prévia, no DirectX 12 e no Vulkan), não no jogo.
- **Decisões da checagem que esperam o mantenedor:** o que fazer com os dez mapas que o jogo desligou e apontou para
  outras áreas (em dois deles o Exile-UI 1.67.3 já fez a troca: a `trail` como Creek e a `kingdomsedge` como
  Deserted); os níveis recomendados do Exile-UI (meio nível em dez áreas); e, desde 16/12/2026, os Bloodmarks em
  português, o nome do chefe nos mapas em que o Exile-UI e o PoE2DB diferem, e tirar da Regex os modificadores que
  saíram do jogo ([LIMITACOES.md](LIMITACOES.md), "Jogo e dados"). Desde 26/12/2026: usar na checagem de preço a
  categoria de cada escudo (Tower Shield, Crest Shield, Targe) no lugar de "qualquer escudo"; e o nome das gemas de
  suporte em português, que o app nunca teve (o PoE2DB tem o de 691; o app, o de 5).

## Decisões que esperam o mantenedor

- **Transparência dos overlays no Windows** (21/12/2026): com o DirectX 12, o padrão lá desde a 0.9.9, a janela dos
  overlays não tem transparência: os cantos arredondados saem com um cantinho preto e o fundo da janela de preço fica
  sólido ([LIMITACOES.md](LIMITACOES.md), "Sistema"). Deixar assim, voltar o processo dos overlays para o Vulkan (cerca
  de 35 MB a mais), ou mexer no `iced_wgpu` para ele abrir a janela pelo DirectComposition (uma dependência alterada
  para manter)?
- **`rustfmt`:** a CI do Linux instala o componente e nunca o roda, e o código não segue o formato dele (não há
  `rustfmt.toml`; o `cargo fmt --check` mexeria em quase todo arquivo). Adotar, com um `rustfmt.toml` de 120 colunas e um
  commit só de formatação, ou tirar da CI?
- **Issues no GitHub:** estão desligadas no repositório (conferido em 07/12/2026), então o suporte da Ajuda leva só à
  página do projeto, e ninguém consegue relatar um problema por lá. Ligar as Issues (no GitHub: Settings → General →
  Features) e trocar o texto da Ajuda para mandar quem precisa de ajuda até elas?
- Assinar o `.exe` e os defeitos que continuam na 0.6.0: [MIGRACAO_RUST.md](MIGRACAO_RUST.md), no fim.
- **As funções novas do `upstream`** (a 0.8.0 e a 0.8.1 dele, ainda em Electron): o plano de 09/12/2026, com o que entra,
  o que fica de fora e oito decisões, em [PLANO_FUNCOES_UPSTREAM.md](PLANO_FUNCOES_UPSTREAM.md). As cinco correções
  pequenas (o bloco U) entraram no `main` pelo PR #67 em 09/12/2026. No mesmo dia, pelo PR #68: **A2**, o cronômetro
  que recomeça quando o personagem é recriado (a run guarda o dono), e **C1**, a busca nas Configurações (Ctrl+F).
  Tudo isso saiu na 0.9.5. Nada disso foi usado no jogo; o A2 se confere recriando um personagem, mesmo antes da 1.0. O
  resto espera as decisões.
- **"Minha build"** (B1 a B3 do plano do `upstream`, a pedido, 10/12/2026; no `main` pelo PR #79 e na 0.9.8): a aba
  "Minha build" (seguir uma build por etapas de nível, na tela do `upstream` com o design do Guia: blocos das etapas,
  gemas, boneco do equipamento, notas), a aba Builds de volta ao cabeçalho com o "Seguir", o card do `Alt+B` e o aviso de
  etapa nova por cima do jogo. Nada usado no jogo ([TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 10). Decisões
  tomadas na migração, à espera: importar por link de seis sites de código do PoB2 (pobb.in, poe.ninja, poe2db,
  pastebin, rentry, maxroll) e do planner do Maxroll (com Atualizar), sem o Mobalytics; a build da pasta seguida ser
  também a do comparador; e as duas abas no cabeçalho (eram nove abas; oito desde que a Regex foi para as
  Ferramentas, em 10/12/2026). A árvore desenhada ficou para depois, a pedido.
  A tela, o card e o aviso no desenho dos canvas de 10/12/2026 entraram pelos PRs #84 e #85 e saíram na 0.9.10.
  Detalhes: [funcionalidades/minha-build.md](funcionalidades/minha-build.md).
  **Minha build com o PoB2 dentro** (18/12/2026, pedido do mantenedor, canvas aprovado como desenhado): as subabas Etapas,
  Comparar e Buscar upgrade, uma faixa e um "Trocar de build" para as três, a etapa numa barra de uma linha, e a build
  colada valendo nas contas do PoB2. No `main` pelo PR #132 e na 0.9.22; conferido por testes e capturas, não no jogo.
- **Configurações reorganizadas** (canvas "Configurações — reorganização", 09/12/2026): no `main` pelo PR #70 e na
  0.9.5, com as decisões abertas do canvas tomadas pelo padrão dele, à espera do mantenedor: a liga mora em Jogo; o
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
  09/12/2026, o preço deixou de decidir:** tudo vai pelos passos (a escolha "Mais barato / Menos passos" saiu), o custo
  é só referência, e a lista "Materiais na conta" deixa o jogador desmarcar o que não quer usar (começam desmarcados o
  Omen of Homogenising Exaltation, o Erasure, o Annulment de lado, o Whittling e, desde 10/12/2026, o Omen of Light)
  (seção 11). **Em 10/12/2026, o
  Planejador deixou de apostar** ([PLANO_CORRECAO_CRAFT.md](PLANO_CORRECAO_CRAFT.md), Fases 0 e 1; saíram
  na 0.9.12): a receita por vaga (`craft::slots`: cada alvo com a fonte dele, só passos que não tiram alvo nem
  travam a família de um alvo; sem passo seguro ela para e diz o que destravaria), as receitas do catálogo sem
  Annulment ao acaso, a ordem por "não perder alvo" antes dos passos e o melhor caminho em dois níveis (poupando o
  item e mais rápido). Com os materiais de fábrica a receita por vaga costuma parar com um alvo a menos e apontar o
  Omen of Light, que começa desmarcado por ser caro (cerca de 69 Divine no Standard em 10/12/2026); com ele marcado,
  o anel e o arco de três alvos fecham sempre. **Em 11/12/2026 entrou parte da Fase 2:** os presságios de
  Crystallisation (a Perfect Essence e o Alloy tiram só de um lado; marcados de fábrica) e a regra da 1.0 do Fracturing
  na bancada (seção 11.6 do plano). **Faltam** a revelação pelos pesos e o Fracturing na receita (os dados da 1.0
  foram reimportados em 11/12/2026, ver "PoE2 1.0"). Os presságios de Coronation ficaram de fora: não se conseguem
  desde a 0.3.0. Das decisões da seção 8
  do plano, a do Omen of Light (desmarcado) foi confirmada pelo mantenedor em 11/12/2026; as outras entraram pelo
  recomendado (seção 11.5). **Ainda em 11/12/2026, a subaba passou a abrir no plano guiado** (o canvas "Craft —
  Planejador para quem é novo"; `screens/craft/planner/guide.rs`): três passos sempre à vista (colar, dizer o que
  quer, seguir o plano), um plano só com passos que se marcam, a escolha "Sem arriscar o item" ou "Aceito arriscar
  para terminar" e as três saídas quando falta caminho seguro. A tela de antes continua inteira em "Todas as
  receitas". Visto só pelo modo captura; nada no jogo. Tudo isso saiu na 0.9.12.
- **Materiais do Craft com descrição e pesquisa** (canvas "Craft — materiais com descrição e os perfeitos à vista",
  11/12/2026; PR #103, saiu na 0.9.13): cada linha já diz o que o material faz, os níveis são
  chips embaixo dela e há uma pesquisa em todos os tipos. O mantenedor escolheu a opção C e a pesquisa em todos os
  tipos; as **frases curtas** e o **presságio dizendo a moeda** entraram pelo padrão do canvas, sem resposta dele.
  Visto só pelo modo captura; nada no jogo. Detalhes: [funcionalidades/craft.md](funcionalidades/craft.md), "O que o
  jogador faz", item 2.
- **Alarmes, Notas e Trocas redesenhados** (canvas "Alarmes, notas e trocas", 11/12/2026; PR #108, saiu na 0.9.14):
  o estado do som e do alarme no jogo no alto, os alarmes salvos de um clique e o anel do tempo que falta; objetivos e
  anotações lado a lado nas Notas, com os modelos dizendo o que trazem; nas Trocas, o veredito com a régua, o saldo de
  cada moeda em cartões e as trocas por dia. As oito decisões do canvas entraram pelo padrão dele, sem resposta do
  mantenedor. Visto só pelo modo captura; nada no jogo. Detalhes: [funcionalidades/visao-por-aba.md](funcionalidades/visao-por-aba.md).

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

## Revisão da arquitetura (09/12/2026, na 0.9.6), sem mudança para o jogador

A pedido, depois de uma avaliação: o `app.rs` virou a pasta `app/` (um arquivo por assunto, com os campos do
`App` em grupos), o `gde-core` ganhou pastas (`craft/`, `price/`, `pob/`, `item/`, `maps/`, `regex_tools/`) e o
formato das telas ficou escrito. A CI por PR foi proposta e recusada. Detalhes em [ARQUITETURA.md](ARQUITETURA.md),
"Revisão de 09/12/2026". As seções de entregas que moravam aqui (de 02 a 09/12/2026) foram para o
[CHANGELOG.md](CHANGELOG.md), sem resumir.

## Próximos passos

- **Windows:** a camada entrou em 05/12/2026 e saiu na 0.9.0 (a seção "A camada do Windows", no
  [CHANGELOG.md](CHANGELOG.md)). Falta usá-la com o jogo ([TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 8),
  conferir o instalador publicado (instalar, atalhos, desinstalar), ver o atualizador do Windows na próxima versão e
  decidir a assinatura do `.exe`. O caminho inteiro, as decisões e o histórico estão na Fase 4 do
  [plano da migração](MIGRACAO_RUST.md); a arquitetura, em [ARQUITETURA.md](ARQUITETURA.md), "Para o Windows".
- **Comparador com o PoB2:** a C6 no jogo, com o mantenedor ([TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 9; os
  documentos já foram feitos), e o que ficou para depois da C4 e da C5 ([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md), "Andamento").
  **O PoB2 0.24.0 (08/12/2026) quebra a comparação e a busca da 0.9.6;** a correção, para a 0.23.1 e a 0.24.0, saiu na
  0.9.7 ([releases/v0.9.7.md](releases/v0.9.7.md)). A cada PoB2 novo: os testes `de_verdade` do `gde-pob` com ele, e a
  versão em `comparator::TESTED`. **A 0.26.0 (14/12/2026) foi conferida no mesmo dia**, com o PoB2 instalado no Windows
  e três builds: nada quebrou (a comparação, a lista de habilidades, a busca e a leitura de 35 itens reais iguais à
  0.25.0), e ela entrou na lista. **A 0.27.0 (20/12/2026) foi conferida em 21/12/2026**, do mesmo jeito: com a build
  salva nela, tudo igual à 0.26.0; com build salva antes, o PoB2 novo tira alguns grupos de habilidade automáticos e os
  últimos da lista mudam de número até a build ser salva de novo. Os testes `de_verdade` pedem uma build salva na mesma versão do PoB2 (os dados novos
  mudam a conta: [LIMITACOES.md](LIMITACOES.md), "Comparador e busca de upgrades").
- **Desempenho no Windows** (medido em 10/12/2026, na 0.9.8, sem o jogo e só numa placa NVIDIA): os números e onze pontos
  a melhorar em [OTIMIZACAO.md](OTIMIZACAO.md) ("Anotado em 10/12/2026"). Feitos no mesmo dia (no main pelos PRs
  #81 e #82, e na 0.9.9): o desenho só pelo DirectX 12, as capas das Builds no tamanho de uso, as
  chances da Alquimia fora da janela, a janela de preço mais leve, menos disco na linha da janela, as fontes chinesas e
  japonesas que não abrem mais e os menores; o antes e o depois estão lá. **Ficaram de fora:** a janela principal num
  processo à parte (a memória que o driver segura depois de fechar), relatar a sobra ao iced/wgpu, a primeira procura das
  builds do PoB2 fora da janela, a lista virtual da Economia e encolher as figuras no `gde-importar` (o WebP sem perda sai
  maior). Falta conferir o DirectX 12 numa placa AMD e numa Intel, e tudo com o jogo
  ([releases/v0.9.9.md](releases/v0.9.9.md)).
- **Desempenho do Craft, da Minha build e do PoB2** (medido em 11/12/2026, na 0.9.13, sem o jogo): a memória das abas
  não mudou e a Minha build e o Planejador estão leves; o que pesa é o motor do PoB2 com uma build de verdade (o Full DPS
  calculado e jogado fora a cada comparação, os pesos da busca refeitos a cada "Buscar", a lista das habilidades em até
  2,3 s e 420 a 780 MB de memória). **Saiu na 0.9.14:** a comparação sem o Full DPS (4 a 7 vezes mais rápida em quem
  o usa, os mesmos números) e a busca de upgrade com os pesos guardados e cada anúncio só no slot dela (PR 105); e, no
  Windows, a memória do motor, pelo segment heap ligado no manifesto do `.exe` (parado, de 360 a 440 MB para 204 a 248,
  nos mesmos tempos; o app e os overlays iguais). Falta o jogo nos dois, e o PoB2 0.23.1 do Linux na comparação.
  Os números e os outros pontos, nada feito ainda, em [OTIMIZACAO.md](OTIMIZACAO.md) ("Anotado em 11/12/2026").
- **A busca de upgrades da 0.9.18** (14/12/2026, PRs #119 e #120, [releases/v0.9.18.md](releases/v0.9.18.md)): exigir e
  proibir modificadores, encaixes vazios, sem espelhados, a corrupção, o conjunto de armas e o preço em Orbe do Caos, feitos
  e conferidos fora do jogo, com buscas de verdade; o conjunto III não foi visto com uma build real. As decisões de desenho
  dos filtros (a lista única, proibir em qualquer valor, contar só o encaixe vazio, aceitar espelhado de fábrica) esperam o
  mantenedor. O que falta da busca: as runas do item de hoje no anúncio, "Avaliar uma busca sua" e "Outra conta do PoB2".
- **A correção do Comparar da 0.9.19** (15/12/2026, [releases/v0.9.19.md](releases/v0.9.19.md)): o lado Sai mostrava só
  o nome do item raro ou único da build (o PoB2 o chama de "Título, Base"); agora aparece inteiro. Conferida pelos testes e
  pela captura, não no jogo.
- **A 0.9.20** (15/12/2026, [releases/v0.9.20.md](releases/v0.9.20.md)): na checagem de preço, o `Ctrl+Alt+D` num único
  mostra o preço do poe.ninja sem buscar no site, e o `Ctrl+D` busca com esse preço em cima; na busca de upgrades,
  amuleto, anel, cinto e aljava voltam a achar anúncios, e a busca exige o atributo que o item de hoje garante.
  Conferida pelos testes, pelas capturas e por buscas de verdade, não no jogo.
- **A quantidade de prefixos e de sufixos na checagem de preço** (28/12/2026, a pedido; saiu na 0.9.26,
  [releases/v0.9.26.md](releases/v0.9.26.md)): dois chips na janela do `Ctrl+D` e do
  `Ctrl+Alt+D`, com o número do item e desligados; "nenhum prefixo" vai ao site num grupo "não"
  ([funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "Quantidade de prefixos e de sufixos").
  Conferida pelos testes, pela captura e por buscas de verdade, não no jogo. **Na 0.9.27** (28/12/2026, a
  pedido): no `Ctrl+Alt+D` os dois chips vêm marcados, com o resto do "tudo marcado"; no `Ctrl+D` seguem desligados.
  Conferido pelos testes e pela captura da janela, não no jogo
  ([releases/v0.9.27.md](releases/v0.9.27.md)).
- **Colar um item na Bancada do Craft** (01/01/2027, a pedido; saiu na 0.9.27): o botão Colar e o `Ctrl+V`, que só o
  Planejador tinha; o Reiniciar volta ao item colado. As runas já encaixadas, a qualidade e o valor do implícito não vêm
  ([funcionalidades/craft.md](funcionalidades/craft.md), "Colar um item na Bancada"). Conferido pelos testes e pelas
  capturas, não no app aberto nem no jogo.
- **O limite do site para a busca sem login** (31/12/2026, pelo relato do mantenedor; saiu na 0.9.27): o site
  recusava a checagem de um raro cheio com "Query is too complex […] Logging in will increase this limit". O Guia faz
  agora a conta do site (teto 100, medida no próprio site), desmarca ao abrir o que menos muda o resultado e segura a
  busca quando o jogador marca mais do que cabe; e a chance de crítico de arma usa o id do site que acha arma
  ([funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "O limite do site para a busca sem login").
  Conferido pelos testes e por buscas de verdade, não no jogo
  ([releases/v0.9.27.md](releases/v0.9.27.md)).
- **Os jewels no Craft** (02/01/2027, a pedido; ainda sem versão): os oito, na Bancada e no Planejador, com as Liquid Emotions, o
  Preserved Cranium e a Raw Bloodstone ([funcionalidades/craft.md](funcionalidades/craft.md), "Os jewels"). Junto, o Colar
  passa a reconhecer o modificador de duas linhas do Ctrl+Alt+C em qualquer item, e o importador usa a pasta `/br/` do
  PoE2DB. Conferido pelos testes e pelas capturas do exemplo `craft`, não no app aberto nem no jogo.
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
