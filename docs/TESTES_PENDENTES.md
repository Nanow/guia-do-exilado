# O que o autor ainda precisa testar no jogo

**Do app em Rust, só o HUD foi usado dentro do PoE 2 até 02/12/2026** (01/12/2026, em janela maximizada: aparecer por cima
do jogo, as setas, fechar no X e religar, arrastar pela alça, o foco indo e voltando e o log avançando o guia). O resto foi
conferido com testes automáticos, capturas de tela e as ferramentas abaixo, sem o jogo. Esta lista é o que só dá para fechar jogando, em ordem de importância.

**Na manhã de 03/12/2026**, pelo `debug.log`, com o Guia no modo atalho do sistema: duas checagens de preço, o menu de regex
duas vezes e o HUD por cima do jogo. Os itens abaixo dizem o que isso fechou e o que ficou aberto.

> Para testar no jogo, abra o Guia **sem** `GDE_USER_DATA`. Com a pasta de teste, os atalhos do COSMIC chamam
> `guia-do-exilado --acao ...` sem a variável, procuram o Guia da pasta de verdade e são descartados ("sem app aberto para
> receber"). Foi o que aconteceu na primeira tentativa desse dia.

Ferramentas que ajudam (nenhuma abre a janela do app):

```bash
cargo run -p gde-platform --example foco -- 60              # quem está em foco e qual regra reconheceria o jogo
cargo run -p gde-platform --example atalhos -- 120 --enviar # os atalhos da sua config, e a omnikey de verdade
cargo run -p gde-platform --example log                     # o Client.txt desta máquina e o que o app entendeu dele
```

## 1. Checagem de preço

Desde 09/12/2026 as teclas de fábrica estão trocadas: `Ctrl+Alt+D` é a que fecha sozinha (com tudo marcado) e `Ctrl+D`, a
que fica na tela. As notas abaixo já usam as teclas novas, inclusive nos resultados antigos.

- [ ] `Ctrl+Alt+D` / `Ctrl+D` (ou `--acao priceCheck` / `priceLocked`) num item raro, numa moeda e numa gema. O resultado bate
      com o da 0.6.0? Apareceu algum 429 (limite do site)? Os limites `X-Rate-Limit-*` de verdade só aparecem aqui.
      **Em parte, 03/12/2026:** os dois atalhos abriram a janela por cima do jogo (a primeira da sessão, 124 ms depois da
      tecla; a busca saiu 48 ms depois disso, já contando ler as listas do disco e montar os índices); três buscas e seis pedidos de anúncios, todos com 200, de 228 a
      334 ms; nenhum 429. Um `Ctrl+Alt+D` apertado com o menu de regex aberto foi ignorado, como o código manda. Falta: que item
      era, a comparação com a 0.6.0, a moeda e a gema.
- [ ] O mesmo com o cliente do jogo em português. Desde 02/12/2026 a janela mostra os nomes do jogo em português (moeda,
      item, base, classe, modificadores, propriedades): algum ficou em inglês ou diferente do que o jogo escreve? O ícone da
      moeda aparece ao lado do preço?
- [ ] A figura do item no topo da janela (04/12/2026): num único, num raro, numa gema, num frasco, num charm e numa waystone,
      a figura aparece e é a do item que o jogo mostra? E com o cliente em português? Só foi conferida em captura, sem o jogo.
- [ ] A janela de preço por cima do jogo: posição ao lado do painel, clique, roda nos números, a prévia do anúncio, fechar ao
      afastar o mouse, Ctrl segurado mantendo aberta. **Em parte, 03/12/2026:** a do `Ctrl+Alt+D` fechou ao afastar o mouse; a do
      `Ctrl+D` ficou aberta e fez duas buscas novas (filtro mexido e Pesquisar). Posição, roda e prévia não conferidas.
- [ ] **Digitar o número no `Ctrl+D`** (06/12/2026, pedido do mantenedor no Windows): clicar num mínimo, digitar `50` e
      Enter (o filtro liga e o Pesquisar chama); Esc desiste; clicar em outro número ou no Pesquisar com o campo aberto fica
      com o que foi digitado. **Windows:** com o campo aberto, os números, a vírgula, o Backspace e o Esc não chegam ao jogo,
      e voltam a chegar logo depois de ele fechar? **Linux (COSMIC):** a janela pega o teclado ao abrir o campo e o devolve
      ao jogo no Enter, sem fechar no caminho? Só testado com testes automáticos, sem o jogo.
- [ ] `Ctrl+Alt+D` num item raro: todas as linhas à vista vêm marcadas, e os mods somados num pseudo-mod continuam em
      **Ocultos**, desmarcados? O site acha algum item, ou a busca fica apertada demais? `Ctrl+D` no mesmo item: só os
      pseudo-mods e as propriedades principais marcados, como antes (03/12/2026). **Sem o jogo, 06/12/2026**, com o
      peitoral raro dos testes (`armadura-rara-pain-guardian`) e o site de verdade: o `Ctrl+Alt+D` marca 12 linhas (o
      `+46 to maximum Life` fica em Ocultos, desmarcado) e o site acha **0** itens; o `Ctrl+D` marca a vida somada e
      a energia, e acha 10.000. Num raro com muitos modificadores, a busca do `Ctrl+Alt+D` fica apertada demais; o mantenedor
      decidiu deixar como está (07/12/2026) e, em 09/12/2026, trocar as teclas: o `Ctrl+D` ficou com a escolha do plano.
      Falta a janela no jogo.
- [ ] Um raro com runa, implícito, prefixos e sufixos (03/12/2026): os grupos saem na ordem do jogo, o "3 de 3" bate com o
      item, cada linha caiu no grupo certo (um profanado, um trincado, um refinado), e as duas linhas de um híbrido ficam
      juntas? Um único e um item normal continuam com a lista de sempre?
- [ ] Modo atalho do sistema com **outra** tecla no desktop (F11, por exemplo) e com o `Ctrl+Alt+D` apertado e solto depressa: a
      cópia sai? Desde 02/12/2026 o Guia pergunta ao XWayland se o Ctrl ainda está segurado, em vez de supor.
- [ ] Os filtros novos de 02/12/2026 (ver [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "Do texto
      do item ao modificador do site"): marcar `+# to Armour` num peitoral, a velocidade de ataque numa arma e um
      `reduced Attribute Requirements`, pesquisar, e ver se o site acha itens. Nenhuma linha do item fica "não reconhecida"
      além das que o site não tem? **Em parte, 06/12/2026, sem o jogo:** com itens de teste e o site de verdade (liga Runes
      of Aldur), o `+60 to Armour` de um peitoral foi pelo filtro "(Local)" e achou 10.000 itens; a velocidade de ataque
      de um bastão, pelo "(Local)", 1.046; o `35% reduced Attribute Requirements` de um arco foi com o sinal trocado
      (`max: -31`) e achou 10.000. Nenhuma linha não reconhecida nos quatro itens. Falta com um item copiado do jogo.

## 2. Teclas chegando ao jogo

- [ ] Omnikey, macro de chat e o menu rápido de regex (F6) chegando ao PoE 2 pelo teclado virtual. **Em parte, 03/12/2026:**
      o F6 abriu o menu duas vezes e o registro diz "busca enviada ao campo do vendedor" nas duas; se o texto apareceu no
      campo do jogo não foi conferido. Omnikey e macro, não usados.
- [x] O foco reconhecido com o jogo rodando (`steam_app_2694490` + `Path of Exile 2`): `via=classe+título`, 03/12/2026.
- [ ] **CapsLock alternando no jogo** com a omnikey no modo evdev (a tecla não é consumida): incomoda? Isso decide se a omnikey
      padrão continua sendo o CapsLock no Linux.

## 3. Atalhos

- [x] Modo atalho do sistema: um atalho registrado no COSMIC (`scripts/atalhos-cosmic.py`) chegando ao Guia **aberto**
      (03/12/2026: `F6`, `Ctrl+D` e `Ctrl+Alt+D`, "ação entregue pelo compositor"). `F7` a `F10` não foram apertados.
- [ ] Modo evdev (Configurações → Atalhos → leitura do teclado; vale na próxima abertura): omnikey, macros, ESC segurado
      abrindo o Guia.
- [ ] A captura de tecla no campo de atalho, com a mão.
- [ ] Teclado sem fio desligado e religado no meio da sessão.

## 4. Overlays

- [ ] HUD em janela comum: clique, arrasto, posição guardada. Em fullscreen sem bordas, o aviso de que o clique não chega.
- [ ] Popup de item e de waystone, menu de macros e menu de regex junto ao mouse. (03/12/2026: o menu de regex apareceu; se
      junto ao mouse, não conferido. O HUD apareceu em 206 ms, e o processo dos overlays saiu 30,6 s depois de o jogo fechar.)
- [ ] Os widgets de alarme e de nota por cima do jogo, o arrasto, e o **som** do alarme (`pw-play`).
- [ ] O desenho novo dos overlays (03/12/2026), por cima do jogo: o HUD lê bem de relance (etapa, setas, alarme na faixa
      própria, rodapé)? Em fullscreen sem bordas, com as teclas de etapa configuradas, o aviso e as teclas embaixo das setas
      batem com o que a tecla faz? Na waystone aberta, clicar num modificador perigoso muda a nota dele? No alarme tocando,
      Dispensar e Repetir funcionam? Na nota, o objetivo feito sai riscado?

## 5. Telas e configurações

- [ ] Clique e rolagem em Guias, Builds, Economia, Ferramentas, Configurações e Ajuda (só foram vistas em captura).
- [ ] Ajuda → "GitHub do projeto ↗" abre `github.com/Nanow/guia-do-exilado` no navegador, no Linux e no Windows, e a
  Ajuda continua aberta (07/12/2026: só visto em captura).
- [ ] O caminho do `Client.txt` escrito à mão; o `Client.txt` dentro do prefixo do Proton (nesta máquina só havia o da Steam).
- [ ] A pasta do jogo escrita em Integração com o jogo → **Onde o jogo foi instalado** (o campo que aparece quando nada é
      achado): o Guia passa a ler o `Client.txt` de dentro dela, e o aviso aparece numa pasta sem log. O clique no
      "Client.txt não encontrado" da barra de baixo abrindo essa seção.
- [ ] O (!) do cabeçalho clicado (sem acesso ao teclado, atalho em conflito, jogo não encontrado).
- [ ] **As bordas da janela principal no Linux** (06/12/2026, testadas pelo mantenedor só no Windows): no COSMIC, o cursor
      vira a seta nas quatro bordas e nos quatro cantos, e puxar muda o tamanho. Maximizada, as bordas somem. A barra de
      rolagem que encosta na borda direita continua dando para arrastar.
- [ ] **Craft, Flux:** desde 02/12/2026 o simulador troca todas as resistências (o texto do jogo diz "all"), e o item pode
      sair com duas da mesma. É o que o jogo faz? E com o item já tendo a resistência de destino?
- [ ] Craft, "Copiar item": o texto colado no site de trade ou noutra ferramenta é aceito (`Item Class: Body Armours`)?
      **Em parte, 06/12/2026:** o texto de 12 classes (peitoral, elmo, luvas, botas, anel, amuleto, cinto, varinha, arco,
      bastão, foco e broquel), cada uma rara com 6 ou 7 modificadores do simulador, entrou no PoB2 desta máquina sem
      nenhuma linha não lida. Falta o site de trade.
- [ ] Craft, tier por tipo de modificador (02/12/2026): o tier que o cartão mostra bate com o do jogo (Ctrl+Alt+C) num cinto
      com Flask Mana Recovery rate e num amuleto com +1 Minion Skills? E o modificador de essência (ex.: +5 Spell num cajado)?
- [ ] Fechar a janela em Guias, em Builds e em Configurações → Geral, e reabrir pela bandeja: as capas e a prévia voltam?
- [ ] **Mapas → Buscar → Buscar no site de trade** (04/12/2026; o botão ficava em Meus critérios até 28/12/2026): o botão abre a página do site no seu navegador, e as
      waystones listadas batem com o que a regex acha no baú (o mesmo perfil, com "pelo menos um" e com "todos")? O pedido ao
      site foi aceito em 04/12/2026, e o autor abriu a página com o perfil Minions (os grupos "Not" e "Count" vieram
      certos; o Endgame Filters veio desligado, corrigido no mesmo dia, falta ver de novo). Conferir também os avisos
      (mínimo que fica de fora pelo "ou"; mínimos que viram obrigatórios, só com propriedades; Item Quantity de fora) e a
      contagem do botão quando o site pede espera. **06/12/2026, sem o jogo:** as buscas montadas pela config do mantenedor
      ("pelo menos um" e "todos") e uma com mínimos foram aceitas pelo site (200, nenhum 429), e com os mínimos obrigatórios o
      grupo vai com `disabled: false`. Mas as três acharam **0** pedras-guia: o 013 (`Rare Monsters have # additional
      Modifier`, `explicit.stat_2550456553`), o único procurado dela, não acha nenhuma na Runes of Aldur (0.5),
      nem com "qualquer vendedor", e o "Surpassing chance" do mesmo efeito (`stat_3732878551`) também não. O 026, o 027 e
      o 048 juntos acham 10.000. **Corrigido no mesmo dia:** numa amostra de 60 pedras-guia raras de tier 15 da liga, os
      32 outros modificadores apareceram com o mesmo texto e o mesmo id da `TRADE_STATS`, e nenhum desconhecido; o 013, o
      045 (projéteis) e o 046 (área de efeito) não acham nenhuma pedra-guia na liga, de jeito nenhum. Os três viraram
      "de versões antigas" (`CURRENT_WAYSTONE_MODS`): ficam fora das duas buscas, e o modelo "Raros" não marca mais o
      013. Falta ver de novo, com o Guia, a busca da config do mantenedor no site.
- [x] **Config com valor estranho** (04/12/2026): com o app fechado, trocar no `config.json` um número de `mapInfo.mins` por
      `7.5` e o `timer.afkSeconds` por `"abc"`, e abrir. As outras escolhas continuam, o mínimo vira 8, o tempo de AFK volta
      a 10, e o original fica em `config.ilegivel.json` (o `debug.log` diz onde). **Conferido em 06/12/2026, no Windows**,
      com uma cópia da config de verdade numa pasta de teste: só os dois valores mudaram (7,5 → 8 e "abc" → 10), as
      outras 111 escolhas ficaram iguais, e o `debug.log` disse o motivo e onde ficou o original.

## 6. Cliente do jogo em português

- [ ] Um item raro e um waystone copiados (Ctrl+Alt+C) de um cliente em português: o teste usa itens montados com a tabela de
      rótulos, não copiados.
- [ ] As linhas de nível e de morte do `Client.txt` em português.

## 7. Pacotes e atualização

- [ ] O `.deb`, o `.rpm`, o AppImage e o `.tar.gz` instalados **nesta** máquina, com o jogo. (Em máquina limpa, sem jogo, os
      três primeiros abriram e fecharam sem erro.)
- [ ] O atualizador de ponta a ponta: abrir o AppImage da 0.7.0 e ver se ele acha a 0.8.0, baixa, confere o SHA-256 e
      se troca (as duas Releases têm AppImage).
- [x] A CI no GitHub: o `release.yml`, com o `linux.yml` dentro, rodou com sucesso nas tags `v0.7.0` (03/12/2026) e
      `v0.8.0` (04/12/2026), e as duas Releases saíram com os quatro pacotes e o `SHA256SUMS`. Na `v0.9.0` (06/12/2026),
      já com as Actions do Node 24 e com o `windows.yml` dentro, saíram os seis pacotes e um `SHA256SUMS` só.
- [x] O `windows.yml` no GitHub (06/12/2026): à mão no `main` e depois dentro do `release.yml`, na tag `v0.9.0`, os dois
      sem falha (o NSIS da imagem achado, clippy, testes, o `-portatil.exe` e o `-instalador.exe`). No mesmo dia, o
      `linux.yml` no `main` compilou e testou num Linux, pela primeira vez, a camada do Windows.
- [ ] O `cargo xtask pacotes` (03/12/2026) gerou aqui o `.deb`, o `.tar.gz` e o `-portatil.exe`; o `.rpm` e o AppImage
      ficaram sem gerar (sem `rpmbuild` nem `appimagetool` nesta máquina) e só saem na CI, como saíram nas Releases. O
      instalador NSIS não saía daqui. No Windows, o `-portatil.exe` saiu de lá e abre (05/12/2026), e o instalador saiu
      pelo `cargo xtask pacotes` (06/12/2026, NSIS 3.13); a instalação com ele está na seção 8.

## 8. Windows e overlays em janela comum

**A camada do Windows entrou em 05/12/2026 e foi conferida num Windows 11 de verdade, sem o jogo** (o PoE 2 não estava
instalado na máquina). O que já se viu lá: o app abre com bandeja e atalhos, o idioma da primeira abertura segue o do
Windows, a instância única (a segunda abertura chama a primeira e sai em 0,09 s), o `.exe` de release sem console e sem
pedir o `VCRUNTIME140.dll`, a versão nas Propriedades do arquivo, o HUD do exemplo `overlays` aparecendo no lugar sem
tirar o foco de quem estava na frente e fora da barra de tarefas, e a aba PoB2 comparando um item com a build, pelo PoB2
instalado (oficial 0.23.1, builds no OneDrive). Para testar no jogo, o `debug.log` fica em
`%APPDATA%\guia-do-exilado\debug.log`.

- [ ] **O foco do jogo:** com o PoE 2 na frente, o `debug.log` diz `foco: jogo=true ... fonte=win32`, pela Steam e pelo
      cliente da GGG; o HUD aparece e some com o foco. **Pela Steam, 07/12/2026**, com o Guia de release e o jogo na tela
      de login: `foco: jogo=true via=classe+título classe=POEWindowClass fonte=win32` a cada vez que o jogo voltou para a
      frente, e `jogo=false` com o Bloco de Notas na frente (quatro vezes). O HUD não aparece na tela de login, de
      propósito (`HudGate`, `at_login`), então o "aparece e some" fica para dentro do jogo. O cliente da GGG, nunca.
- [ ] **Os atalhos com o jogo em foco:** cada um da tela de atalhos, e, fora do jogo, as mesmas teclas voltando a funcionar
      nos outros programas (o Guia só as registra com o jogo na frente). **Em parte, 07/12/2026**, com o jogo na tela de
      login e as teclas mandadas pelo controle do computador do Claude: o `F3` e o `F6` abriram os menus por cima do jogo;
      o `Ctrl+D` e o `Ctrl+Alt+D`, sem item embaixo do mouse, não abriram nada (não havia o que copiar). Fora do jogo, no
      Bloco de Notas, o `F5` escreveu a data e a hora, e o `F3`, o `F6` e o `Ctrl+D` não abriram nada do Guia. Faltam o
      `F5` com o jogo na frente (a macro manda `Enter`, que na tela de login é o botão Log In), o `CapsLock` (omnikey) e o
      `Insert` (comparar no PoB2), que a ferramenta do Claude não manda.
- [ ] **O ESC:** o toque curto chega ao jogo (fecha o painel ou abre o menu dele); segurado, abre o Guia, e o jogo não
      recebe nada. Em 07/12/2026 não deu: com o controle do computador do Claude ligado, o Esc fica com ele (o Guia
      aberto depois disso registrou `atalho recusado: escMenu = Escape (Taken)`, e todo menu avisou que o `menu.esc` estava
      com outro programa). No log de 06/12/2026, sem o Claude no controle, esse aviso não aparece.
- [ ] **As teclas chegando ao jogo:** a omnikey (`Ctrl+Alt+C`), a cópia para o preço, a macro de chat (`Enter`, `Ctrl+V`,
      `Enter`) e a busca do vendedor (`Ctrl+F`, `Ctrl+V`), num teclado ABNT2 (o scancode depende do layout).
- [ ] **A cópia do jogo reconhecida:** a checagem de preço aceita o `Ctrl+C` feito no jogo (o Guia confere quem é o dono
      da área de transferência; se o jogo não aparecer como dono, a cópia é descartada).
- [ ] **O jogo como administrador:** o aviso na tela de atalhos e no (!) do cabeçalho, os atalhos chegando mesmo assim,
      e o ESC fora do ar (o Windows não deixa devolvê-lo).
- [ ] **As teclas dos menus de macros e de regex** (desde 06/12/2026 o menu não pega o foco no Windows: com ele à vista,
      `1`–`9` das duas fileiras, as setas, `Enter` e `Esc` ficam registradas como atalho, e saem quando ele fecha). Com o
      menu aberto, apertar de verdade `↓`, um número, `Enter` e `Esc`: o menu responde e o jogo não recebe nada (o `1` não
      bebe o frasco, o `Esc` não abre o menu do jogo). Fechado, as mesmas teclas voltam ao jogo. A macro escolhida chega
      ao chat (o `Enter` dela não pode ser engolido pelo Guia). Com o menu aberto, trocar de programa (`Alt+Tab`): as
      teclas voltam ao outro programa, e o menu continua à vista (de propósito) até fechar sozinho. Em 06/12/2026, com o jogo na tela de login e o menu aberto pelo `--acao`, sem
      apertar tecla: o jogo ficou na frente o tempo todo, as teclas entraram no registro com o menu à vista e saíram
      quando ele fechou (pelo atalho de novo e sozinho, depois de 15 s). **07/12/2026**, Guia de release, jogo na tela de
      login: no menu de macros, `↓` duas vezes desceu até a 3ª linha; no de regex, o `2` abriu as variantes da 2ª linha e o
      `1` escolheu uma (`busca enviada ao campo do vendedor`), com o jogo na frente o tempo todo. O `Enter` e o `Esc` ficaram
      sem testar (o `Enter` que escapasse apertaria o Log In; o Esc estava com o Claude), e nenhuma macro foi escolhida (ela
      manda `Enter` ao jogo). **O `Alt+Tab` com o menu de macros aberto:** primeiro, a `↑` seguinte foi para o Bloco de
      Notas, mas o menu **fechou** na hora (`menu fechado: outra janela tomou a frente`), contra a decisão de 06/12/2026.
      Corrigido no mesmo dia e conferido de novo: com o Bloco de Notas na frente o menu ficou à vista e o `2` foi para o
      Bloco de Notas; de volta ao jogo, a `↓` andou no menu, e ele fechou sozinho aos 15 s (`menu fechado: ninguém
      escolheu`). A macro escolhida pelo mouse com outro programa na frente não foi testada (só nos testes do código: ela
      espera o jogo voltar).
- [ ] **Os overlays por cima do jogo:** o clique atravessando até o jogo fora dos botões do HUD; o clique nas linhas dos
      menus; a janela de preço, o popup de item e os widgets; o arrasto do HUD. **Em parte, 07/12/2026**, na tela de login:
      um clique na linha "Vida máxima" do menu de regex escolheu a busca, e o jogo continuou na frente. Os dois menus
      nasceram junto do mouse. O HUD não aparece na tela de login, e a janela de preço e o popup pedem um item do jogo.
      Desde 10/12/2026 o HUD e os widgets se arrastam pelo cabeçalho inteiro (sem a alça), e o arrasto pergunta ao
      Windows pelo mouse: sem o jogo, com o exemplo `overlays` e o mouse movido por script, o HUD seguiu o mouse aos
      poucos e num salto e parou na borda da tela, com outro programa na frente. O widget de alarme também, do mesmo
      jeito (`GDE_ALARME`), rodando e tocando, com o tempo correndo no meio do arrasto. A nota não foi arrastada.
- [ ] **O jogo num monitor de outra escala:** com dois monitores de escalas diferentes, o jogo no que não é o principal:
      o HUD aparece embaixo e no meio dele, do mesmo tamanho que a 100%, e o menu de macros no meio. Levando o jogo de
      uma tela para a outra, o HUD vai junto. Em 06/12/2026, sem o jogo, com o exemplo `overlays` (o HUD e o menu de
      macros, `GDE_MENU=1`) em dois monitores, 2560x1440 e 1920x1080, com as escalas 100%/125% e 150%/100%: lugar e
      tamanho iguais aos de 100% nas duas telas, com foto. Antes da correção do mesmo dia, o HUD a 125% saía 25% maior
      (495x145 em vez de 396x116), esticado e cortado embaixo. Com o jogo, no mesmo dia, com o Guia de depuração: o
      jogo na tela principal a 150% (a outra a 100%), e uma checagem de preço de verdade abriu a janela de preço em
      `\\.\DISPLAY1` com 690x365, nítida e no lugar pedido (medida e foto); o menu de macros pelo `--acao` abriu na mesma
      tela (só pelo `debug.log`, sem medida). Falta o jogo na tela que não é a principal, o HUD numa área da campanha e
      levar o jogo de uma tela para a outra. Em 07/12/2026 as duas telas estavam a 100%, e mover o jogo de tela poderia
      mudar a resolução salva dele: ficou para o mantenedor.
- [x] **O processo dos overlays nascendo junto com o menu:** em 06/12/2026, com o HUD escondido (fora da campanha), o
      primeiro menu de macros pelo `--acao` depois de abrir o Guia de depuração recém-compilado fez o processo dos
      overlays nascer, e ele ficou 2,5 s sem responder ao vigia: foi encerrado à força. Nas duas vezes seguintes, também
      nascendo com o menu, não. Ver se acontece no Guia de release, no primeiro menu da sessão com o HUD escondido. Pede o
      jogo aberto: sem ele em foco, o menu não abre (`may_open`). **Não se repetiu, 07/12/2026:** no Guia de release
      (compilado do `main`), com o jogo na tela de login e o HUD escondido, duas sessões: o menu de macros pelo `--acao`
      (processo aberto e menu à vista em 14 ms; fechou sozinho em 15 s) e o menu de regex pelo `F6` (16 ms). Nenhum
      encerramento pelo vigia, e os dois processos seguiram respondendo.
- [ ] **O clique no HUD com o jogo em tela cheia sem bordas,** dentro de uma área: um clique de verdade na seta, no "Ver
      rota" e no X. Em 06/12/2026, com o jogo na tela de login, o HUD apareceu por cima sem o aviso de "o jogo prende o
      mouse", e o Windows mandava ao Guia o clique nesses botões; ninguém clicou, e o jogo não passou do login. Em
      07/12/2026, mesmo com o HUD ligado, destravado e liberado fora da campanha numa cópia da config, ele não apareceu na
      tela de login: é o que o `HudGate` manda (`at_login`). Em 06/12 o Guia talvez ainda não soubesse, pelo log, que o
      jogo estava no login. Este teste pede o personagem dentro de uma área.
- [ ] **O som do alarme** (`PlaySound`): nunca foi ouvido.
- [ ] **A bandeja:** o clique mostra e esconde, o menu Abrir e Sair, o ícone nítido a 125% e 150%, e o menu mudando de
      idioma com a interface.
- [ ] **A troca do idioma do teclado** (Alt+Shift ou Win+Espaço, com dois idiomas no Windows), com a janela do Guia aberta,
      escondida na bandeja e com o jogo na frente: o Guia continua respondendo e o "Sair" fecha. Até 06/12/2026 isso
      travava o Guia de vez (a janela escondida do OpenGL do wgpu, que saiu). Em 06/12/2026, mandando ao processo o
      pedido de troca que o Windows manda ao programa da frente: com o OpenGL ligado à força o Guia travou, e com a
      correção não. Um Alt+Shift de verdade, só com outro programa na frente (aí nem o antigo trava). Em 07/12/2026 esta
      máquina tinha um idioma de teclado só (pt-BR, Estados Unidos-Internacional): pede um segundo idioma no Windows.
- [ ] **O `Client.txt` achado sozinho** numa instalação da Steam (inclusive numa biblioteca em outro disco), do cliente da
      GGG e da Epic. **Em parte, 06/12/2026:** numa biblioteca da Steam em outro disco (`D:\SteamLibrary`, pelo
      `libraryfolders.vdf`), o exemplo `log` achou o `Client.txt` e o `LatestClient.txt` e leu o personagem, o nível e a
      área. Falta o cliente da GGG e a Epic.
- [ ] Os overlays em janela comum no **GNOME** (sem `wlr-layer-shell`, pelo XWayland): só foram conferidos no COSMIC,
      forçando o caminho (`GDE_OVERLAYS=janela`), com o HUD do exemplo `overlays` (lugar, tamanho e altura seguindo o
      conteúdo). Os popups, os menus com teclado, a janela de preço, os widgets e o arrasto do HUD por esse caminho, nunca.
- [ ] Num Windows: o portátil e o instalado se atualizando (o `.exe` em uso renomeado para `.old` e apagado na abertura
      seguinte; o app novo esperando o antigo fechar; dá para ver abrindo a 0.9.0 até a 0.9.20, que devem achar a 0.9.25), o
      instalador (pasta por usuário, atalhos, desinstalar), abrir pasta e link pelo `ShellExecuteW` e o fuso do sistema.
- [ ] Num Windows com a 0.6.0 instalada: qual pasta ela usa (`%APPDATA%\guia-do-exilado` ou `%APPDATA%\Guia do Exilado`), e
      que o app em Rust lê a mesma config.

## 9. Comparador e busca de upgrades com o PoB2 (Fase C6, a partir de 05/12/2026)

Nada do comparador foi usado dentro do jogo: o card, o popup e a subaba foram conferidos em captura, e a busca de upgrades
com o site de verdade pelo exemplo `buscar_upgrade` (um capacete e um anel, sem 429), sem a janela do app.

Antes de começar: em **Minha build → Trocar de build**, escolher a build (o PoB2 do Flathub é achado sozinho). Escolher a tecla em
**Configurações → Atalhos → Comparar no PoB2** (vem sem tecla). No modo atalho do sistema, registrar também no COSMIC:
`python3 -I scripts/atalhos-cosmic.py pobCompare=F11` (ou outra tecla livre).

- [ ] **O card, em janela comum:** com o mouse num item, a tecla. O card aparece no lugar da janela de preço, com a faixa
      (melhora, troca, quase igual, piora) e os números, e fecha do mesmo jeito que ela. A tecla de novo no mesmo anel (ou
      outro item que cabe em dois slots) mostra o outro slot. Os números batem com os do PoB2 aberto, com o mesmo item?
- [ ] **A primeira comparação da sessão:** o PoB2 leva alguns segundos para abrir e carregar a build. O card espera sem
      travar o jogo? Quanto tempo levou?
- [ ] **O card em tela cheia sem bordas, no Linux:** aparece com a tecla (o clique não chega, como no HUD).
- [ ] **O popup da omnikey, "Na sua build":** "Comparar no PoB2" mostra o card; "Buscar upgrade" abre a janela do Guia na
      subaba, com o slot do item. Em tela cheia, aparece o aviso com a tecla?
- [ ] **A subaba Buscar upgrade:** uma busca de capacete e uma de anel pelo botão **Buscar upgrades**, com preço máximo. O
      progresso anda, o **Parar** no meio guarda o que chegou, a lista traz o veredito, e o `debug.log` não tem 429. A liga
      é a de Configurações → Preço.
- [ ] **Armas na subaba:** uma busca na **Weapon 1** e uma na **Weapon 2** (o menu de slot começa por elas). Os anúncios são
      do mesmo tipo do item da mão (varinha com varinha, foco com foco) e trazem o veredito. Com o segundo conjunto de
      armas em uso no PoB2, a busca usa as armas dele (o resumo diz `Weapon 1 Swap`)? Uma mão vazia mostra o aviso "Este
      slot está vazio na build"? No popup, "Buscar upgrade" numa arma ou num foco copiado abre na mão certa?
- [ ] **Os resultados:** o preço vem com o ícone da moeda (exalted, divine, chaos e as outras que o site mandar);
      **Mudar filtros**, na ponta do resumo, volta aos filtros sem perder a busca; as setas de DPS e EHP ficam pequenas e
      legíveis no tamanho de texto que você usa.
- [ ] **Os botões do candidato:** **Comprar por <preço>** abre no navegador a busca daquele anúncio (o vendedor aparece);
      **Abrir em Comparar** leva o item à subaba Comparar; **Copiar o item** copia o texto (colado no PoB2, em "Create custom
      item from text", sai o mesmo item?). **Em parte, 06/12/2026:** o texto copiado é o mesmo que a busca passa ao PoB2;
      no teste com o PoB2 de verdade (`com_o_pob2_de_verdade_busca_de_verdade`), um capacete do site entrou sem linha não
      lida. Colado à mão no PoB2, não.
- [ ] **Item do cliente em português:** um raro copiado, no card e no "Testar um item". As linhas que o PoB2 não leu
      aparecem contadas no card: quantas, e quais?
- [ ] **O motor fecha sozinho:** 5 minutos depois da última comparação ou busca, o processo do PoB2 some
      (`pgrep -af -- '--pob'` não mostra nada).

## 10. Minha build: o card do Alt+B e o aviso de etapa nova (a partir de 10/12/2026)

Nada da "Minha build" foi usado dentro do jogo: a aba, o card e o aviso foram conferidos em captura, nos dois idiomas,
e a importação por link só com sites de mentira nos testes. Fora do jogo, em 10/12/2026, a build do Maxroll do catálogo
(Grim Pillars) foi importada do site de verdade: 9 etapas, e o Atualizar com o mesmo planner disse que nada mudou. Como funciona:
[funcionalidades/minha-build.md](funcionalidades/minha-build.md).

Antes de começar: na aba **Minha build**, seguir uma build da pasta do PoB2 que tenha conjuntos de gemas com o
nível no título ("Level 1-12", "Ato 2"...). No modo atalho do sistema, registrar o `Alt+B` no desktop
(`python3 -I scripts/atalhos-cosmic.py followBuild=Alt+B`, no COSMIC).

- [ ] **O card:** `Alt+B` com o jogo na frente abre o card na etapa do nível do personagem; de novo, fecha. Aparece em
      janela comum? Em tela cheia sem bordas, no Linux, aparece com a tecla (o clique não chega, como no HUD)?
- [ ] **As setas e o "Voltar ao meu nível":** trocam de etapa por clique, sem nenhuma tecla chegar ao jogo.
- [ ] **Copiar a gema:** o clique no nome copia; colado na busca do vendedor (Ctrl+F), acha a gema?
- [ ] **Arrastar:** o card se arrasta pelo cabeçalho (qualquer ponto dele, menos o X), acompanha o mouse mesmo rápido e
      fora do card, e volta no mesmo lugar depois de fechar o Guia. **Em parte, 10/12/2026, no Windows, sem o jogo:** com
      o exemplo `overlays` (`GDE_CARD=1`) e o mouse movido por script, o card seguiu o mouse (aos poucos e num salto),
      parou na borda e contou o lugar novo; a janela da frente não mudou. Falta com o jogo na frente e no Linux.
- [ ] **O aviso:** subir de nível e entrar numa etapa nova mostra o aviso no alto por 8 s, uma vez. O primeiro nível lido
      ao abrir o Guia não avisa. Desligado em Configurações › PoB2, não aparece.
- [ ] **O arquivo do PoB2 mudou:** salvar a build de novo no PoB2 (uma gema a mais) e abrir o card ou a aba Minha build: a
      gema nova aparece, e o nível escolhido e as etapas puladas ficam.
- [ ] **Por link:** importar um link do pobb.in e um do poe.ninja (`/pob/...`). Entra a mesma build que o PoB2 mostra? O
      `debug.log` registra o site, sem o código?
- [ ] **Windows:** as mesmas conferências no Windows (o card em janela comum por cima do jogo).
