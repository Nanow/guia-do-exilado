# Limitações conhecidas

O que o app em Rust não faz, ou faz pela metade, e por quê. O que ainda precisa ser conferido dentro do jogo está em
[TESTES_PENDENTES.md](TESTES_PENDENTES.md).

## Sistema

- **Windows em teste.** A camada do Windows existe desde 05/12/2026 e saiu na 0.9.0 (o `-portatil.exe` e o
  `-instalador.exe`), mas com o jogo só foi usada na tela de login e numa checagem de preço
  ([Fase 4 do plano da migração](MIGRACAO_RUST.md#fase-4--windows--g)). Quem preferir continua com a versão 0.6.0, em
  Electron, que lê a mesma config. Os `.exe` não são assinados, e o Windows pode avisar antes de abrir. Fora do Linux e do
  Windows, o app abre só a janela, sem bandeja, foco do jogo, atalhos nem overlays.
- **Pacotes só para x86_64**: no Linux, com glibc 2.35 ou mais nova (Ubuntu 22.04, Debian 12, Fedora 36 em diante); no
  Windows, 10 ou 11.
- **Overlays em janela comum onde não há `wlr-layer-shell`** — o GNOME é o caso conhecido. O app detecta, registra no
  `debug.log` e abre os overlays como janelas comuns sempre por cima, pelo X11 (o XWayland, onde o jogo também roda). Sem a
  região de clique: com um botão à vista, a janela inteira recebe o clique. **Nunca foi testado no GNOME**; sem X11, não
  há overlays.
- **Overlays sem transparência no Windows.** Desde a 0.9.9 o Guia desenha lá só pelo DirectX 12
  ([OTIMIZACAO.md](OTIMIZACAO.md), a rodada do Windows), e o iced 0.14 abre a janela do DirectX 12 de um jeito que não
  aceita transparência (o `wgpu` tem o outro jeito, pelo DirectComposition, mas o iced não deixa escolher). O que o
  desenho deixa vazio sai preto: os cantos arredondados ganham um cantinho preto no lugar do recorte, e o fundo levemente
  translúcido da janela de preço fica sólido. A janela que não desenha nada (um popup à espera do tamanho, a prévia do
  anúncio sem o mouse num olho) seria um retângulo preto, e por isso fica encoberta até ter o que mostrar
  (`overlays/windowed.rs`). Medido em 21/12/2026, numa NVIDIA: com `WGPU_BACKEND=vulkan` a transparência volta, ao custo
  da memória que o DirectX 12 economizou (~35 MB no processo dos overlays).
- **Sem bandeja no GNOME sem extensão** (AppIndicator). Sem bandeja, a janela abre à vista em vez de escondida, e o motivo
  vai para o `debug.log`.
- **Sem XWayland, o app não sabe qual janela está na frente** e assume o jogo em foco (como o app no Windows fazia quando a
  leitura falhava). Com o PoE 2 pelo Proton o XWayland sempre existe; isso só pesa em compositor sem ele.

## Modo de tela do jogo

No Linux:

| Modo do PoE 2 | Overlays aparecem | HUD clicável |
| --- | --- | --- |
| Janela comum | sim | **sim** |
| Fullscreen sem bordas | sim | **não** — o Wine prende o ponteiro e o clique não chega ao overlay |
| Tela cheia exclusiva | não | não |

O app avisa quando o jogo está num modo que impede o clique. Toda ação importante também existe como atalho, que funciona em
qualquer modo. Duas saídas para o clique em fullscreen sem bordas foram testadas e falharam (overlay como janela X11, ajuste
do Wine); passar o foco ao app por um atalho antes de clicar ficou como ideia, não testada.

No Windows, o clique chega também em fullscreen sem bordas, que é o modo em que o PoE 2 abre de saída: medido em
06/12/2026 com o jogo na tela de login, o Windows entrega ao HUD o clique nos botões, e o jogo não prende o ponteiro. Por
isso o aviso de que o clique não chega só aparece no Linux.

## Atalhos

O Wayland não deixa um app comum registrar atalho global. Por isso há dois modos (Configurações → Atalhos):

- **Atalho do sistema** (padrão): cada atalho é registrado no desktop, chamando `guia-do-exilado --acao <id>`. O app não lê o
  teclado. Custa registrar um por um (no COSMIC, o `scripts/atalhos-cosmic.py` registra todos). Ações que dependem de soltar
  a tecla — como **segurar ESC para abrir o Guia** — não existem neste modo.
- **Leitura do teclado (evdev)**: o app lê `/dev/input` e exige que o usuário possa lê-lo (grupo `input`). **A tecla não é
  consumida**: o jogo também a recebe, e quem usa CapsLock como omnikey vê o CapsLock alternar no jogo. A troca de modo vale
  na próxima abertura.
- **Sem botões do mouse** nos atalhos: só teclado.
- **Enviar tecla ao jogo exige `/dev/uinput` gravável.** Na maioria das distribuições com Steam já é; se não for, o app avisa.
  Os pacotes não mudam permissão nenhuma.
- **A inatividade só conta o teclado, e só no modo evdev.** O Wayland não diz há quanto tempo o jogador está parado. Mexer o
  mouse não conta, e no modo atalho do sistema o cronômetro não pausa por inatividade.

**No Windows** há um modo só, o da 0.6.0: o atalho é registrado no Windows (`RegisterHotKey`), e só enquanto o jogo está
em foco, para não tomar a tecla de outro programa. Um atalho que outro programa já registrou fica fora, com aviso na tela
de atalhos. O ESC tocado de leve volta ao jogo (o Guia o reenvia); segurado, abre o Guia. Com o jogo rodando como
administrador e o Guia não, o Windows bloqueia o envio de tecla ao jogo: a omnikey, as macros e o ESC devolvido não
funcionam, e a tela de atalhos avisa (abrir o Guia como administrador também, ou o jogo sem).
Com o menu de macros ou de regex à vista, `1`–`9`, as setas, `Enter` e `Esc` são do menu e não chegam ao jogo (o menu não
pega o foco, então o Guia registra essas teclas enquanto ele está aberto). Se outro programa já registrou uma delas, ela
não vale no menu: só o mouse.

## Jogo e dados

- **Regex de vendedor e de gemas só funciona com o cliente do jogo em inglês:** os padrões são trechos do texto em inglês.
- **Cliente do jogo em português:** o item copiado é traduzido para o formato em inglês antes de ser lido, mas **nenhum item
  copiado de um cliente em português foi testado** — o teste usa itens montados com a tabela oficial de rótulos. As linhas
  de nível e de morte do `Client.txt` em português também não foram conferidas.
- **Modificadores novos de waystone** aparecem como "não reconhecidos" até os dados (`assets/data/map-mods.json`) serem
  atualizados. E um modificador que **deixa de rolar** só sai da regex e da busca no site quando a lista do código é
  atualizada: o poe2db pode continuar listando o que não rola mais (na 0.5, três deles; conferido em 06/12/2026).
- **Profit Calculator** continua "em breve" dentro de Ferramentas.
- **PoE2 1.0 (desde 11/12/2026), o que ainda vem da 0.5 ou não foi conferido:**
  - **Os Atos 5 e 6 do guia são rascunho:** a rota saiu das páginas do PoE2DB no dia do lançamento (áreas, ligações e
    passos das missões) e foi revista em 13/12/2026 pela ordem da rota do Exile-UI 1.67.1; ninguém a jogou com o guia
    aberto. O que cada ponto opcional dá (o baú do navio, as estátuas, o tabuleiro, os sinos) veio dessa rota, que
    também o marca como "a confirmar". No HUD cabem dois opcionais por passo: o terceiro só aparece na aba Campanha.
    Os Seven Pillars e o único grátis do Elder Madox, que ficavam nos Interlúdios, não foram achados e saíram da lista
    de bônus.
  - **O peso de 644 dos 6.924 tiers do Craft é estimado** (eram 799 até 21/12/2026, quando o PoE2DB publicou o peso
    dos 157 das adagas, e 642 até 26/12/2026, quando entraram os dois tiers do sufixo que a 1.0.1 deu ao cetro, também
    sem peso): o PoE2DB ainda lista os modificadores novos da 1.0 (e duas
    classes novas inteiras: espadas e armadilhas) só com o "pode sair", sem o peso. O importador herda o peso do
    modificador que foi trocado ou do mesmo modificador em outra classe, e a chance que a Bancada e o Planejador mostram
    para eles é aproximada; a tela ainda não avisa quais são ([funcionalidades/craft.md](funcionalidades/craft.md),
    "O peso provisório").
  - **Os três escudos do Craft** (Tower Shields, Crest Shields e Targes) usam os modificadores da 0.5 com as bases da
    1.0. Em 14/12/2026 o PoE2DB já tinha a calculadora de Tower Shields e de Targes, mas incompleta: a mesma lista nas
    duas classes, sem os modificadores de armadura e de atributo e sem peso. A de Crest Shields estava vazia. Por isso
    só as bases foram trocadas (`craft --so-bases`); os modificadores entram com `cargo run -p gde-importar -- craft
    Tower_Shields Targes Crest_Shields` quando a calculadora estiver inteira. Em 21/12/2026 a de Crest Shields já
    existia, e as três continuavam incompletas do mesmo jeito (16 famílias de modificador, contra 20 a 22 no app); em
    26/12/2026, também. Desde esse dia o importador cuida disso sozinho: as três classes pegam da página tudo menos os
    modificadores (bases, runas, essências, Bloodmarks, as linhas do Orb of Sacrifice) e ficam com os modificadores do
    arquivo de antes (`MODIFICADORES_DE_ANTES`, em `gde-importar/src/craft.rs`). Com a calculadora inteira, é tirar a
    classe dessa lista e importar.
  - **A lista de modificadores da regex de vendedor** (`assets/data/modificadores.tsv`) tem os modificadores novos da
    1.0 desde 16/12/2026 (27 linhas, das páginas de Craft do PoE2DB), com opção no gerador, e o sufixo que a 1.0.1 deu
    ao cetro (Puppet Master) desde 26/12/2026. Alguns que saíram do jogo
    continuam nela (a duração do atordoamento, o dano de armadilha, o dano de um elemento só na varinha, no cajado e
    no foco): marcar um deles não acha nada. Os três escudos seguem com os modificadores da 0.5. O bônus de
    metamorfose dos talismãs ("Bonuses gained from Shapeshifting") aparece em inglês, porque o jogo ainda não o
    traduziu. A 0.9.21 foi testada no jogo pelo mantenedor em 16/12/2026; quais buscas novas foram coladas no
    vendedor não ficou anotado.
  - **As builds do catálogo** são as da 0.5.5, e a árvore de passivas da 1.0 é outra.
  - **As gemas de suporte aparecem em inglês** também com o jogo em português: o `names-pt.json` tem o nome de 5 das
    691 que a página do PoE2DB lista (medido em 26/12/2026). O comando `nomes` do `gde-importar` lê os links de item das
    páginas, e os das gemas têm outra classe (`gem_green`, `gem_red`, `gem_blue`); as de habilidade não foram medidas.
    Trazer esses nomes espera o mantenedor.
  - **As gemas da 1.0** (161, as da Duelist e da Shadow inclusive) entraram em 16/12/2026 das listas do PoE2DB, porque
    o Exile-UI ainda não as traz: têm o atributo e o tipo, mas não o `tier` (fica 0; nada no app o usa). Em 26/12/2026
    entraram do mesmo jeito as duas de suporte da 1.0.1 (Scattered Fragments e Toxic Residue); o Exile-UI 1.67.3
    também não as traz. Quem refizer o `gems.json` com o `areas-e-gemas` tem de rodar o `gemas-que-faltam` em seguida.
  - **As runas** (`augments.json`) são as da 1.0 desde 14/12/2026, do Exiled Exchange 2; desde 26/12/2026, as da
    1.0.104 dele (312 nomes), e desde 01/01/2027, as de 31/12/2026 (314, com a Lesser Charging Rune). Duas "Legacy of" (Ervig's Cane e Rondel de Ezo) vêm de lá sem efeito, porque o site de
    trade não tem o filtro delas, e não aparecem no editor de runas da checagem de preço. Dez efeitos ganham o filtro
    no importador (`FILTROS`, em `gde-importar/src/augments.rs`): os de Keeper of the Arc, Shiversting e Winter's Bite
    desde 16/12/2026, e os de Elevore, Gatecrasher, Redbeak, The Fallen Formation (dois), Wulfsbane e Aegis Aurora
    desde 26/12/2026, cada um conferido com uma busca de verdade no site. A checagem de 21/12/2026 dizia que a 1.0.103
    e a 1.0.104 não tinham mudado nada nessa lista: tinham, e só entraram em 26/12. Três efeitos em segundos vêm da
    fonte em milissegundos (8000, 4000 e 1000), e o site espera segundos (com 8000 não acha nada, com 8 acha): o
    importador converte. Em 01/01/2027, a revisão de todos os ids achou 50 efeitos de 39 runas com o valor de outro efeito
    da mesma runa, por minuto no lugar de por segundo ou com o sinal trocado (12 runas apareciam erradas na janela, que mostra
    um efeito por runa): o importador passou a separá-los. A Lesser Charging Rune, que o
    Exiled Exchange 2 ainda não tem, entra pela lista `QUE_FALTAM`. Os valores não foram conferidos dentro do jogo.
  - **Sete pares de passivas com o mesmo nome em português** no site de trade (`Atribui Ruína` é Ruin e Ruination;
    também Represália, Partimento, Incendiário, Golpe Rápido, Sede de Poder e Brados Ensurdecedores): com o item copiado
    em português não há como saber qual é, e o app usa o primeiro da lista.
  - **13 itens da 1.0 ainda não têm figura** na janela de preço, porque o PoE2DB não a tinha em 26/12/2026: Blessed
    Bonds, Caged Mammoth, Demigod's Virtue, Forbidden Gaze, Merit of Service, The Deepest Tower, The Road Warrior,
    Guiding Palm, The Dancing Dervish, Wylund's Stake, Forgotten By Time, a gema Unleash e um item que o
    site de trade lista como "INCOMPLETE".
  - **A missão da liga** (o Varric e as batalhas) não está no guia.
  - **Os preços da liga nova** dependem de o poe.ninja os listar. Enquanto ele cota uma liga em Exalted (em 13/12/2026,
    só a hardcore), o app converte para Divine pelo câmbio que vem junto; a conta foi conferida com a resposta desse
    dia, não dentro do jogo.
  - **O Bloodvial na bancada do Craft** (desde 14/12/2026) troca o sufixo escolhido por um Bloodmark já fraturado,
    de uma vez: no jogo são dois passos (marcar e reforjar), e não se sabe o que as outras moedas fazem com o item
    marcado. Todo Bloodmark tem a mesma chance, porque os pesos não são públicos. A regra vem do texto do PoE2DB, sem
    conferência no jogo (se serve em item mágico, se o sufixo de essência pode ser marcado). O Planejador não usa
    Bloodvials.
  - **Os Forgemarks na bancada do Craft** (desde 21/12/2026) seguem o texto do PoE2DB, sem conferência no jogo. A
    bancada supõe o que ele não diz: o fraturado da reforja sai do mesmo lado do modificador marcado; o que sobe de tier
    (Sanguar Resin, Thread e Oil) não fica fraturado e vai para o tier de cima mesmo acima do nível do item; com marca
    à espera, as outras moedas são recusadas (só mais marcas e runas); a reforja não custa nada; escudo, broquel e foco
    usam as moedas de armadura. O Planejador para com marca à espera.
  - **Os jewels no Craft** (desde 02/01/2027) seguem o PoE2DB e as notas da 1.0, sem conferência no jogo. O limite do raro
    (2 prefixos e 2 sufixos) não está escrito em nenhuma página lida; os pesos não são públicos, e a conta trata todos os
    modificadores como iguais; a Liquid Ferocity e a Liquid Contempt sorteiam o lado meio a meio, e a Ferocity só aparece
    (os valores dos outros modificadores não mudam). O Planejador não usa essas duas. Detalhes:
    [funcionalidades/craft.md](funcionalidades/craft.md), "Os jewels".
  - **Os Bloodmarks e os Bloodvials aparecem em inglês** também com o jogo em português, por enquanto (decisão de
    14/12/2026). Desde 16/12/2026 a calculadora em português do PoE2DB traz a lista, e dá para importá-la se a decisão
    mudar; até lá o importador os mantém em inglês (`FONTES_EM_INGLES`, em `gde-importar/src/craft.rs`). As armadilhas
    são a exceção: os Bloodmarks delas já estavam em português e ficaram assim (desde 21/12/2026 o importador guarda
    esse português ao reimportar a classe). Desde 26/12/2026 os três escudos, o broquel e o foco têm os Bloodmarks do
    Bloodvial of Eldra, e o cetro, os do de Komaki (a 1.0.1 do jogo); só a aljava não tem nenhum.
  - **Quatro mapas não têm o chefe escrito**: Outlands e The Monument (a página do PoE2DB não o diz), Inferno e Vaal
    Village (o PoE2DB os marca como não usados). Nos 17 que o Exile-UI não trazia, o nome é o do PoE2DB desde
    16/12/2026. Nos outros, o Exile-UI costuma dar o nome que o chefe tem na Campanha, que nem sempre é o que
    aparece no mapa.
  - **Dez mapas que o jogo desligou continuam no registro com o nome de antes:** Abyss, Academy, Divine Heights,
    Kingdom's Edge, Marooned, Overlook, Precipice, Suburb, Trail e Urban Park. A 1.0.0c do jogo (17/12/2026) ligou
    nove mapas novos (Cabaret, Cloister, Domicile, Ghetto, Mausoleum, Mezzanine, Plaza, Septic e Wharf, no registro
    desde 21/12/2026, com o chefe do PoE2DB) e apontou os outros para áreas que já existiam: no PoE2DB, a `MapAcademy`
    agora aparece como Epitaph, a `MapDivineHeights` como Lofty Summit, a `MapMarooned` como Sandspit, a
    `MapOverlook` como Vaal City, a `MapPrecipice` como Forge, a `MapSuburb` como Necropolis, a `MapTrail` como Creek
    e a `MapUrbanPark` como Riverhold. O que o jogo grava no `Client.txt` nesses casos não foi visto, e trocar o nome
    ou o chefe de um mapa que já aparece espera o mantenedor. O Exile-UI 1.67.3 (26/12/2026) já fez a troca em dois:
    nele a `trail` é Creek (chefe: The Bloated Miller) e a `kingdomsedge` é Deserted (chefe: Lord of the Pit). Os três
    refúgios novos não entram: o Histórico não conta refúgio.
  - **Sanguar Resin, Thread e Oil** (os Crimson Copper, Leather e Silver que a 1.0.0c renomeou) têm o nome em
    português desde 26/12/2026: Resina Sanguar, Segmento Sanguar e Óleo Sanguar, como o PoE2DB e o site de trade em
    português passaram a dizer. O prêmio das duas missões que dão a Resina (A Call to Arms e Forged in Blood) não
    aparece em tela nenhuma: o guia só mostra o das missões da lista dele (`gde-importar/src/missoes.rs`). A missão
    Gemling Orders, do Ato 5, que o PoE2DB passou a listar em 26/12/2026, está no `quests.json` e também não é citada
    no guia.
  - **Alguns textos do Craft em português seguem a página do PoE2DB, que anda atrás da inglesa** (26/12/2026): o
    efeito do Bat Idol e o da Essence of the Sanguar aparecem em inglês, e o título "Orb of Sacrifice" dos três
    escudos, do broquel e do foco também (nas outras classes ele virou o nome do item de cada lugar, como Orbe do
    Sacrifício de Yaomac). 24 linhas que a página em português passou a mandar em inglês depois da 1.0.1 (a "Surpassing
    chance to Pierce a target" de arcos, lanças, aljavas e luvas, e o implícito de dois bordões) ficaram com o
    português de antes, que o importador guarda. As 8 essências e as 5 ligas que as armadilhas ganharam também não
    estão na página em português delas; como são as mesmas linhas das outras armas, o importador pôs o português que o
    PoE2DB mostra na página dessas classes (`PortuguesDasOutras`, em `gde-importar/src/craft.rs`). Os dois textos que
    estavam errados em 21/12/2026 (os números da Runemastered Studded Boots e a penalidade "aumentada" das espadas)
    a página corrigiu.
  - **O Flux** (uma resistência ao acaso, sem repetir) segue o texto do PoE2DB e as notas da 1.0.0, sem conferência no
    jogo.

## Comparador e busca de upgrades (PoB2)

Como funciona: [funcionalidades/comparador.md](funcionalidades/comparador.md).

- **Nunca foi usado dentro do jogo**, e foi testado só com o PoB2 **0.23.1**, **0.24.0**, **0.25.0**, **0.26.0**,
  **0.27.0**, **0.28.0** e **0.28.1** (a 0.25.0, a da 1.0 do jogo, pelo código-fonte dela e com uma build salva na
  0.24.0; a 0.26.0, com o PoB2 instalado no Windows e três builds, em 14/12/2026; a 0.27.0, do mesmo jeito, em
  21/12/2026, com uma build salva nela e duas salvas na 0.26.0; a 0.28.1, instalada no Windows, e a 0.28.0, pelo
  código-fonte dela, em 26/12/2026, com uma build salva na 0.28; com outra versão, o card avisa e pede para conferir o
  número no PoB2). Cada versão nova do PoB2 pode mudar o que o Guia usa por dentro: a 0.24.0 quebrou a comparação e a
  busca da 0.9.6.
- **Com o PoB2 0.28.0 e 0.28.1, a busca de upgrades de escudo não acha o que buscar** (e a de bordão acha pouco): o
  arquivo de pesos que vem com essas duas versões (`Data/QueryMods.lua`) saiu sem os modificadores de Tower Shield,
  Targe, Crest Shield e Buckler, e com 13 dos 56 do bordão (medido em 26/12/2026, comparando com o da 0.27.0). O Guia
  avisa que o PoB2 não achou modificador para o slot; a busca volta quando o PoB2 corrigir o arquivo. Exigir um
  modificador na busca continua funcionando, e a comparação do item copiado no jogo não muda. Essas versões também
  mandam a busca do Targe para a categoria dos focos; isso o Guia corrige (a busca vai para os targes).
- **Depois de atualizar o PoB2, abra a build nele e salve de novo.** A faixa da build, no Comparar, mostra os números gravados no
  arquivo da build, que são os da versão em que ela foi salva; as comparações já saem pela conta da versão nova, e os
  dois podem diferir (com a 0.26.0, uma runa que dava 45 de vida passou a dar 60). A habilidade que a versão nova passou
  a montar sozinha (na 0.26.0, o Into the Shadows do Assassin e o ataque padrão das adagas) só entra na lista de
  habilidades do Guia depois de a build ser salva de novo. A 0.27.0 fez o contrário: deixou de montar alguns desses
  grupos (o Into the Shadows que vinha da árvore, o de alguns itens) e os tira ao abrir a build. Com a build salva
  antes dela, as habilidades automáticas do fim da lista podem aparecer fora do lugar no Guia (repetidas, sem o DPS ou
  com o conjunto de armas de outra) até a build ser salva de novo; as que o jogador montou ficam nos mesmos números.
  Isso foi medido no motor, com duas builds salvas na 0.26.0, e não visto na janela.
- **A busca de arma pede uma habilidade principal que use aquele conjunto de armas.** As contas do PoB2 são as da
  habilidade principal: se ela só usa o II, outra arma no I não muda nada, e o Guia avisa em vez de buscar. A comparação
  com o item copiado no jogo segue só no conjunto da habilidade principal, sem escolha.
- **Vale a build como foi salva:** o conjunto de itens, a árvore, o loadout, a habilidade principal (a do DPS) e a aba
  Configuration do PoB2. O Guia ainda não troca nenhum deles; troque no PoB2 e salve.
- **Frascos e patuás não são comparados** (o PoB2 não os compara por troca de slot). Joia nos encaixes da árvore não foi
  conferida. A busca de upgrades não tem frascos, patuás nem joias.
- **A busca é sem login:** o site de trade recusa a busca com os pesos do PoB2 como "complexa demais" (medido em
  05/12/2026), então ela vai com os 12 modificadores de maior ganho numa busca de contagem. Um item bom fora desses 12 pode
  não aparecer.
- **Encaixes vazios:** o site não tem filtro para isso (o dele conta também os que já têm runa). O Guia confere cada anúncio
  e repõe os cheios até os 100 que uma busca devolve; quando quase todos vêm com runa, sobram poucos (em 14/12/2026, 17 de
  100 botas).
- **O que o item precisa ter** vai até 10 modificadores por slot (o que o site aceita sem login, medido em 14/12/2026). A
  lista só tem os que rolam com moeda e têm um número: ficam de fora o dano adicionado ("de 4 a 21") e o que só vem de
  essência, profanação ou runa. Exigir um modificador não muda o veredito, que continua no DPS e no EHP.
- **O preço máximo vale numa moeda só:** o site compara apenas anúncios com preço na moeda escolhida (Exaltado, Caos ou
  Divino), sem converter.
- **A pasta de builds trocada nas opções do PoB2** ("Build save path") não é acompanhada: ela fica no `Settings.xml`, que
  guarda o login do jogador e que o Guia nunca abre. Fora isso, o Guia acha as pastas de builds conhecidas.
- **As resistências da faixa da build** contam o máximo de base (75%): o PoB2 grava na build o valor e o excedente, não o
  máximo. Com o máximo aumentado (por item ou passiva), uma resistência entre 75% e ele aparece como "máx.".
- **Os últimos comparados** da aba ficam só na memória: somem quando o Guia fecha.
- **Memória:** com o PoB2 aberto, uns 300 MB a mais, num processo à parte que fecha sozinho depois de 5 minutos parado.
- **Windows:** o motor rodou lá só fora do jogo, comparando um item com uma build do PoB2 da máquina.

## Minha build (a aba e o card do Alt+B)

- **Nunca foi usada dentro do jogo** (ver [TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 10).
- **No Linux, em fullscreen sem bordas,** o card abre e fecha pelo `Alt+B`, mas as setas e o clique na gema não chegam
  (o mesmo do HUD, acima): só a etapa do nível aparece.
- **A etapa depende do título** dos conjuntos de gemas no PoB2 ("Level 15-28", "Ato 2", "59+"). Conjunto sem nível nem ato
  no título fica "sem nível de início" até o jogador escrever um na aba.
- **O arquivo do PoB2 é lido de novo** só ao abrir a aba Minha build ou o card, não enquanto o card está aberto.
- **A ficha de um item não passa da janela do card.** Num card curto (uma etapa com poucos grupos de gemas, sem notas) e
  um item de muitas linhas (um único de 13 modificadores), a ficha cobre o card inteiro e as últimas linhas ficam
  cortadas embaixo. No card comum ela cabe com folga.
- **Nomes das gemas em inglês** nos dois idiomas (os dados do app não têm os nomes em português), e o slot de arma como o
  PoB2 escreve ("Weapon 1").
- **Sem a árvore desenhada:** a aba mostra só quantos pontos de passiva cada etapa ganha (a árvore do `upstream` ficou
  para depois).
- **Maxroll:** a build do Maxroll precisa do PoB2 instalado para os nomes das gemas (sem ele, o nome sai do código da
  gema: "Grim Pillars" de `SkillGemGrimPillars`, às vezes diferente do nome do jogo); a ascendência não aparece (o
  planner diz só "Druid1"); e se o Maxroll mudar o formato do planner, a importação para até o Guia ser ajustado.
- **Por link**, só os sites de código do PoB2 e o planner do Maxroll. A página de uma build no Mobalytics e a build de um
  personagem no poe.ninja não entram: exigiriam passar pela proteção contra robôs dos sites. Na aba Builds, por isso,
  só a build com guia do Maxroll tem o **Seguir**; nas outras, a página explica como colar o código do PoB2.



## Atualização

- **Só o AppImage e os dois do Windows se atualizam sozinhos** (o portátil e o instalado baixam o `-portatil.exe` e trocam o
  `.exe`). O `.deb`, o `.rpm` e o `.tar.gz` só avisam que há versão nova; quem instala é o gerenciador de pacotes ou o
  jogador.
- **O atualizador nunca rodou de ponta a ponta:** a 0.7.0 e a 0.8.0 têm AppImage, mas ninguém abriu o AppImage da 0.7.0
  para ver se ele acha a 0.8.0, baixa, confere e se troca. No Windows, a 0.9.0 é a primeira com `.exe`, e da 0.9.1
  à 0.9.28, as primeiras que ela pode baixar: a troca ainda não foi vista.
