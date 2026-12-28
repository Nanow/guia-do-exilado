# Segurança, anti-cheat e política da GGG

O objetivo é que o Guia do Exilado seja tão "passivo" quanto um navegador aberto ao lado do jogo. Toda função nova precisa
seguir as regras abaixo. Este documento descreve o app em Rust, que roda no **Linux** e, desde a 0.9.0, no Windows,
ainda em teste (o que muda lá está em "No Windows"); a rede está em [PRIVACIDADE.md](PRIVACIDADE.md) e as regras da GGG,
em [POLITICAS_GGG.md](POLITICAS_GGG.md).

## O que o app faz

| Ação | Como | Por que é seguro |
| --- | --- | --- |
| Lê o log do jogo | Procura o `Client.txt` (ou `LatestClient.txt`) nas bibliotecas da Steam (nativa, Flatpak, Snap e as do `libraryfolders.vdf`), no prefixo do Proton (AppID 2694490), no `WINEPREFIX` e em `~/.wine`; o jogador também pode escolher o arquivo. Ao abrir, lê os últimos 3 MiB; depois, só o que foi acrescentado, a cada 500 ms | É um arquivo de texto que o próprio jogo grava; só leitura |
| Sabe se o jogo está em foco | Pelo XWayland (`x11rb`), a cada 250 ms: lê, da janela ativa, a classe, o título e o PID. Reconhece o jogo em cascata: classe do Steam (`steam_app_2694490`) + título, só a classe do Steam, o título escolhido pelo jogador, título que começa com "Path of Exile 2" (até 60 caracteres, nunca de navegador) e a classe do cliente da GGG. Último recurso: o **nome do executável**, lido de `/proc/<pid>/cmdline` (ou `comm`) | Só consulta qual janela está na frente. `/proc/<pid>/cmdline` é o mesmo que o `ps` mostra: o app **não abre o processo do jogo e não lê a memória dele** |
| Sabe se o jogo está aberto | A lista de janelas do X11 e, sem ela, o protocolo `ext_foreign_toplevel_list_v1` do compositor (nome e título das janelas) | Só lista janelas; serve para o aviso "jogo não encontrado" e para dispensar os overlays com o jogo fechado |
| Overlays (HUD, popup de item, menus, preço, widgets) | Num processo separado, pelo `wlr-layer-shell` do compositor, na camada mais alta. A região que recebe clique é só a dos botões; fora dela o clique atravessa para o jogo. Onde o compositor não tem o layer-shell (o GNOME), em janela comum sempre por cima, pelo X11: sem região (a janela inteira recebe o clique enquanto tem botão à vista) e fora do gerenciador de janelas, sem receber o foco. Sem teclado, exceto nos menus rápidos, que pegam o teclado enquanto estão abertos e só entendem dígitos, setas, Enter e Esc, e na janela de preço com o campo de número aberto (o jogador clicou no número, no `Ctrl+Alt+D`), que só entende dígitos, vírgula, ponto, menos, Backspace, Enter e Esc. No X11 (GNOME) o campo não abre | São janelas próprias do app desenhadas pelo compositor; não desenham dentro do jogo nem injetam nada. Um menu travado por mais de 2,5 s é encerrado e o teclado volta |
| Posição do mouse | `QueryPointer` do X11, para abrir o popup e os menus junto ao mouse | Só a posição, e o X11 só a vê em cima do jogo |
| Regex e buscas | Copia o texto para a área de transferência | Quem cola no jogo (Ctrl+F, Ctrl+V) é o jogador — ou o menu rápido, ver abaixo |
| Lê a área de transferência | Com o jogo em foco e só depois de uma cópia nova **do lado do jogo**: o app conta as trocas de dono pelo XFixes, sem ler o conteúdo, e só então lê. Sem XFixes, a omnikey lê 220 ms depois de copiar | Só lê texto que o próprio jogador copiou com o PoE 2 na frente; cópias feitas em outros programas não são lidas |
| Colar no Planejador do Craft | O botão Colar ou o `Ctrl+V`, na subaba Planejador, com a **janela do Guia** em foco: uma leitura da área de transferência por clique ou tecla, pela própria janela (iced) | Só lê quando o jogador pede, uma vez; não manda tecla ao jogo. O texto fica na memória da tela: não vai para o `debug.log`, para a config nem para a rede, e o que não é item é recusado |
| Omnikey (padrão **CapsLock**; pode ser trocada ou desligada) | Uma tecla do jogador gera **um** Ctrl+Alt+C pelo teclado virtual (`/dev/uinput`), só com o PoE 2 em foco. Uma trava impede a segunda cópia enquanto a primeira não terminou, e a soltura de Ctrl e Alt é repetida por segurança | Copiar o item é uma ação local do cliente; uma tecla = uma cópia. Mesmo modelo do Exile-UI e do Awakened PoE Trade |
| Checagem de preço (padrão **Ctrl+D** e **Ctrl+Alt+D**; pode ser desligada em Configurações → Preço) | Cada aperto solta as teclas do atalho e gera **um** Ctrl+Alt+C; depois o app faz **uma busca** no site de trade da GGG e lê o poe.ninja (num item único, o Ctrl+Alt+D só lê o poe.ninja; o site de trade só com o botão Pesquisar). Um segundo aperto durante a primeira é ignorado | A busca vai ao **site**, não ao servidor do jogo, respeitando os limites que o site informa (ver [PRIVACIDADE.md](PRIVACIDADE.md)). Sem busca ao passar o mouse; mudar um filtro não busca, só o botão Pesquisar |
| Buscar no site de trade (Mapas → Buscar; e Ferramentas → Regex → Criar Regex → Tábuas) | Um clique = **uma busca** no site de trade da GGG com os critérios da tela (os mesmos da busca do baú); o app abre a página da busca no navegador. Com a busca a caminho, o botão não aceita outro clique | Não envia tecla nem toca no jogo. A busca vai ao **site**, com os limites da checagem de preço (ver [PRIVACIDADE.md](PRIVACIDADE.md)); se o site pedir espera, o botão mostra a contagem em vez de tentar de novo |
| Macros de chat | Cada escolha do jogador envia **uma** mensagem: Enter, Ctrl+V, Enter (5 ms entre eles), com o PoE 2 em foco. O texto anterior da área de transferência volta 500 ms depois | Uma tecla = uma mensagem no chat, como no Exile-UI. Uma macro por vez |
| Menu rápido de regex | Cada escolha copia a busca e, se a opção estiver ligada (Configurações → Regex), envia **Ctrl+F e Ctrl+V** (com esperas de 15 e 45 ms) para colar no campo de busca. A busca fica na área de transferência | São teclas de interface do cliente (focar e colar), não ações no servidor; uma escolha = esse par, sem repetição. Dá para desligar e só copiar |
| Atalhos — modo **atalho do sistema** (o padrão) | O jogador registra cada atalho no próprio desktop, chamando `guia-do-exilado --acao <id>`; o comando entrega a ação ao app aberto e sai | **O app não lê o teclado.** O `<id>` só passa se for letra e número, até 48 caracteres |
| Atalhos — modo **leitura do teclado** (evdev; escolha do jogador, com aviso) | O app lê `/dev/input/event*`. Ver a seção "O evdev e o teclado", abaixo | Filtrado na hora, só as combinações configuradas, só com o jogo em foco, e nada é gravado |
| Segurar ESC abre o Guia (só no modo evdev; pode ser desligado) | Segurado por 250 ms, abre o Guia. Tocado, não faz nada | O evdev não consome a tecla: o jogo já recebeu o ESC, então não há o que devolver e nenhuma tecla é enviada |
| Acesso ao teclado | Para o aviso das Configurações, o app abre e fecha `/dev/input/event*` e `/dev/uinput` só para saber se tem permissão | É o equivalente Linux do "aviso de administrador" do app no Windows. Nada é lido nem enviado nessa conferência |
| Uma instância só | Um socket Unix no namespace abstrato (pelo crate `interprocess`); a segunda abertura e o `--acao` mandam um recado de até 64 bytes (`show`, `acao <id>`, ou `ping`, do app que acabou de se atualizar esperando o antigo sair) | Ver "Pontos conhecidos" |
| Bandeja | StatusNotifierItem, com Abrir e Sair | — |
| Som do alarme | Grava o aviso num WAV em `$XDG_RUNTIME_DIR` (a pasta do usuário; sem ela, a temporária do sistema), um arquivo por toque, toca com `pw-play`, `paplay` ou `aplay` e apaga o arquivo quando o som acaba | O arquivo só existe enquanto toca, numa pasta que outro usuário não lê nem prepara |
| Links e pastas | `xdg-open` (ou, sem ele, `gio`, `gnome-open` ou `kde-open`, a lista do crate `open`), só para endereço `https` validado ou pasta absoluta, e sempre com clique | O navegador abre com o ambiente limpo, sem herdar os ajustes de vídeo do Guia |
| Driver de vídeo | Na abertura, lê `/sys/class/drm` e as listas do Vulkan, escolhe só o driver da placa e recomeça o próprio processo (o mesmo PID) com essas variáveis. `GDE_AMBIENTE=0` desliga | Só o ambiente do próprio Guia; na dúvida (placa desconhecida, máquina virtual, variável já definida) nada muda |
| Comparar no PoB2 (atalho `pobCompare`, que vem sem tecla; e o botão do popup da omnikey) | Cada aperto solta as teclas do atalho e gera **um** Ctrl+Alt+C, como a checagem de preço; um segundo aperto durante o primeiro é ignorado. A conta é feita pelo motor do PoB2, neste computador | Copiar o item é uma ação local do cliente; uma tecla = uma cópia. Comparar não faz busca no site de trade (só o item copiado em português pode pedir as listas do site para ser traduzido, como na checagem de preço) |
| Buscar upgrade (Minha build → Buscar upgrade) | Um clique em Buscar upgrades = **uma busca** no site de trade da GGG e até 5 páginas de 10 anúncios em seguida (até 10, quando é preciso repor anúncios com os encaixes cheios ou com algo proibido), pelo mesmo cliente da checagem de preço. Quando o site pede espera, o lote espera o tempo dito (até 60 s), com aviso na tela; um 429 encerra o lote com o que chegou. O botão Parar também encerra | Não envia tecla nem toca no jogo. A busca vai ao **site**, com os limites lidos dos cabeçalhos dele (ver [PRIVACIDADE.md](PRIVACIDADE.md)); um lote por vez |
| Aba PoB2 (Comparar) | Procura o Path of Building 2 instalado (ou usa a pasta que o jogador escreveu) e lê o começo do `manifest.xml` e as builds (`.xml`) da pasta de builds dele, conferindo o tamanho | Só leitura, só desses arquivos. **Nunca** abre o `Settings.xml` do PoB2, que guarda o login do jogador no site da GGG, nem o `poe_api_response.json` |
| Minha build (aba própria, e o Seguir da aba Builds) | A build vem da pasta de builds do PoB2 (o mesmo `.xml` que o Comparar lê), do código ou do XML colado, ou de um link: um clique em Seguir = **um** pedido `https` ao site do link (dois num guia do Maxroll: a página e o planner), de uma lista fechada (`pobb.in`, `poe.ninja`, `poe2db.tw`, `pastebin.com`, `rentry.co`, `maxroll.gg`, `planners.maxroll.gg`, em `gde_net::pob_code`), sem cookie e sem login; o Atualizar da build do Maxroll repete o pedido no clique, no máximo um a cada 10 s; até 5 MB, 20 s e no máximo três redirecionamentos, só dentro do mesmo site. O botão Colar lê a área de transferência uma vez por clique, com a janela do Guia em foco. Guarda até cinco builds na pasta `follow` dos dados do app; da colada ou trazida por link, também o XML do código, que o motor do PoB2 recebe para as contas e que sai com a build. Para dar nome às gemas do Maxroll, lê o `Data/Gems.lua` do PoB2 como texto | O texto que volta só é lido como XML do PoB2 ou como o JSON do planner (nada é executado; o `Gems.lua` é lido com expressões regulares, não roda no Lua), e o que não é build é recusado. Nada do jogador vai no pedido. A página do Mobalytics (o pedido dá 403 da proteção contra robôs) e a build do personagem no poe.ninja ficam de fora: pedem um navegador escondido para passar por ela |
| Card da Minha build e aviso de etapa nova (atalho `followBuild`, padrão **Alt+B**; só no ar com uma build seguida e a função ligada) | O atalho abre e fecha o card por cima do jogo; as setas do card trocam de etapa **por clique**, e o clique no nome de uma gema copia o nome. O aviso aparece sozinho quando o nível lido do `Client.txt` entra numa etapa nova e some em 8 s. Os dois só aparecem com o jogo (ou o Guia) na frente | Não envia tecla nem toca no jogo. No `upstream`, Q e E trocavam a etapa com o mouse no card e a tecla também chegava ao jogo (duas ações por tecla): aqui virou clique |
| Motor do PoB2 | O processo `guia-do-exilado --pob`, aberto só quando pedido, roda o código Lua do PoB2 instalado num LuaJIT embutido. Ver "O motor do PoB2 e a cerca", abaixo | O Lua só lê arquivos pela cerca, não grava nada e não roda programa; o processo não tem rede |
| Atualizador | Ver [PRIVACIDADE.md](PRIVACIDADE.md). Só o AppImage se troca sozinho, e só depois de conferir tamanho e SHA-256 e de o jogador clicar | `.deb`, `.rpm` e binário solto só avisam |

## O que o app NUNCA faz

- Ler ou escrever a memória do jogo, ou abrir o processo do jogo (nem para consulta). A exceção é a do Windows, com o
  direito mínimo, só para o nome do executável e o bit de elevação (ver "No Windows", abaixo).
- Injetar código, biblioteca ou *hook* no processo do jogo.
- Capturar a tela, fazer OCR ou ler pixels (nada de barra de EXP).
- Enviar teclas ou cliques ao jogo — exceto a omnikey, a checagem de preço e o comparar no PoB2 (um Ctrl+Alt+C por aperto), as macros de chat (uma
  mensagem por escolha) e o menu rápido de regex (um Ctrl+F e um Ctrl+V por escolha), descritos acima, e, no Windows, o
  ESC tocado de leve, devolvido ao jogo.
- Enviar mais de uma ação por tecla apertada, ou qualquer ação sem o jogador apertar uma tecla.
- Automatizar qualquer ação do jogo (a regra da GGG: uma ação no servidor por tecla apertada pelo jogador).
- Interceptar o tráfego de rede do jogo.
- Usar `EVIOCGRAB` (tomar o teclado inteiro para si).
- Instalar regra de udev ou mudar permissão do sistema: os pacotes não mexem em nada disso.

## No Windows

A camada do Windows existe desde 05/12/2026 e foi conferida num Windows 11 **sem o jogo**; quem joga no Windows continua
na 0.6.0 até ela ser usada com o jogo. A tabela acima é a do Linux; no Windows muda o seguinte:

| Ação | Como | Por que é seguro |
| --- | --- | --- |
| Sabe se o jogo está em foco | `GetForegroundWindow`, a classe (`POEWindowClass`) e o título da janela, pela mesma cascata da 0.6.0. Último recurso: o nome do executável, pelo `OpenProcess` com `PROCESS_QUERY_LIMITED_INFORMATION`, fechado na hora, com cache por processo | A exceção documentada em [POLITICAS_GGG.md](POLITICAS_GGG.md): o direito pedido não permite ler nem escrever memória |
| Jogo como administrador | O mesmo handle abre o token do jogo (`TOKEN_QUERY`) só para ler o bit de elevação | Serve ao aviso da tela de atalhos: o Windows não deixa um programa comum mandar tecla a um elevado |
| Atalhos | `RegisterHotKey`, registrados só com o jogo em foco (e tirados quando ele sai da frente); a soltura é vista consultando só a tecla do atalho, a cada 20 ms | Sem gancho no teclado: o Windows só avisa as combinações configuradas, e só elas. Fora do jogo, nenhuma tecla é tomada de outro programa. Nada é gravado |
| Teclas dos menus de macros e de regex | Também `RegisterHotKey`, sem modificador: `1`–`9` das duas fileiras, as setas, `Enter` e `Esc`, só enquanto o menu está à vista e o jogo (ou o Guia) na frente; saem do registro quando ele fecha | O menu não pega o foco (pegar exigiria apertar um `Alt` de mentira no jogo). Com ele à vista essas teclas são do menu, não do jogo, como na 0.6.0, em que o menu tinha o foco. Nada é gravado |
| Teclas do campo de número da janela de preço | Também `RegisterHotKey`, sem modificador: `0`–`9` das duas fileiras, a vírgula e o ponto, o menos, `Backspace`, `Enter` e `Esc`, só enquanto o jogador digita num número da janela "sem fechar sozinha" (`Ctrl+Alt+D`, depois de clicar no número) e o jogo (ou o Guia) está na frente; saem do registro quando o campo fecha (Enter, Esc ou outro clique) | O mesmo caminho dos menus: a janela não pega o foco, e com o campo aberto essas teclas são dele, não do jogo. O que se digita só vira o número do filtro; nada é gravado |
| ESC | O atalho consome a tecla: o toque curto (menos de 250 ms) é devolvido ao jogo como um ESC só (`SendInput`); segurado, abre o Guia | É a tecla que o jogador apertou, uma vez, só com o jogo em foco. Com o jogo como administrador o ESC nem é registrado |
| Envio de tecla | `SendInput`, com código virtual e scancode, nas mesmas sequências do Linux e da 0.6.0 | Uma tecla do jogador = uma ação, só com o jogo em foco |
| Lê a área de transferência | O contador de cópias do Windows (`GetClipboardSequenceNumber`) e o número do processo dono da cópia (`GetClipboardOwner`), sem ler o conteúdo; o texto só é lido com o jogo em foco e depois de uma cópia do lado do jogo | A mesma regra do XFixes: cópias feitas em outros programas não são lidas. O Colar do Planejador do Craft é igual ao do Linux: um clique ou `Ctrl+V` com o Guia em foco, uma leitura |
| Overlays | Janelas comuns sem borda, sempre por cima, que nascem escondidas e aparecem sem serem ativadas (`WS_EX_NOACTIVATE`), com o clique atravessando (`WS_EX_TRANSPARENT`) fora dos botões | Janelas próprias do app; não desenham dentro do jogo nem injetam nada |
| Uma instância só | Named pipe, pelo crate `interprocess` | O mesmo recado curto do Linux |
| Bandeja, som, links | `tray-icon`; `PlaySound` com o WAV; `ShellExecuteW` (crate `open`) | — |
| Vídeo | Na abertura, define `WGPU_BACKEND=dx12` no próprio ambiente: sem o OpenGL, cuja janela escondida travava o Guia na troca do idioma do teclado, e sem o Vulkan, que deixava o driver dele carregado depois de a janela fechar (desde 10/12/2026). Não recomeça o processo | Só o ambiente do próprio Guia (os overlays e os programas que ele abre herdam); com a variável já definida, nada muda |
| `Client.txt` | As bibliotecas da Steam (a pasta do registro do usuário, `HKCU\Software\Valve\Steam`, e o `libraryfolders.vdf`) e as pastas da GGG e da Epic em cada unidade local | Só leitura; unidades de rede ficam de fora |

## O evdev e o teclado

No Wayland, um app comum não tem como registrar atalho global. Por isso existem os dois modos, e **o padrão é o atalho do
sistema, que não lê o teclado**. O modo evdev é escolha do jogador, com aviso nas Configurações, e vale na próxima abertura.

Ler `/dev/input` é ler **todo o teclado do sistema**, não só as teclas do jogo. Isso tem forma de keylogger e é tratado como tal:

- **só são abertos os dispositivos que têm alguma tecla configurada**, e nunca o teclado virtual do próprio Guia (sem isso, as
  teclas que o Guia manda ao jogo voltariam como atalho); a lista é refeita a cada 2 s, para teclado sem fio que troca de nó;
- o filtro é o **primeiro passo** de cada evento: só eventos de tecla, só as combinações configuradas (modificadores
  comparados de forma exata), a repetição automática é descartada, e só com o PoE 2 em foco;
- de uma tecla que não é atalho, o único efeito é guardar **o instante** do último aperto (para o cronômetro saber de
  inatividade) — nunca a tecla;
- **nenhuma tecla vai para arquivo nenhum, nem para o `debug.log`.** O log recebe só quantos atalhos estão no ar e em que
  modo, o atalho recusado (o texto da config, não o que foi apertado) e o nome do dispositivo aberto;
- **a tecla não é consumida**: o jogo também a recebe. Quem usa CapsLock como omnikey vê o CapsLock alternar no jogo. No modo
  atalho do sistema, a tecla é do desktop e não chega ao jogo.

O código que garante isso está em `crates/gde-platform/src/linux/hotkeys.rs` (o filtro) e `crates/gde-platform/src/log.rs`
(a regra do log). Se o portal `GlobalShortcuts` chegar ao COSMIC, ele passa a ser o caminho padrão e o evdev vira reserva.

## O motor do PoB2 e a cerca

Para comparar um item com a build, o Guia roda o código do **próprio PoB2 que o jogador instalou** (`crates/gde-pob`). Esse
código não é do Guia e muda a cada versão do PoB2, então ele roda preso:

- **num processo à parte** (`guia-do-exilado --pob`), aberto só quando pedido e fechado quando parado. Se travar, o app o
  encerra quando o prazo estoura; se cair, o app não cai. O processo conversa só pela entrada e pela saída padrão, com o
  app que o abriu; **não abre conexão de rede** (o `require` do `lcurl`, que o PoB2 usa para baixar coisas, devolve nada);
- **no modo seguro do `mlua`**: sem `ffi`, sem `debug`, sem carregar módulo em C (`package.cpath` vazio). Também saem
  `os.execute`, `os.exit`, `io.popen`, `io.tmpfile` e a leitura do stdin;
- **atrás da cerca de arquivos** (`Fence`, em `crates/gde-pob/src/engine.rs`): toda abertura de arquivo do Lua (`io.open`,
  `io.lines`, `loadfile`, `dofile`, `require`) passa por uma regra em Rust, que não depende do código do PoB2:
  - **só leitura.** Gravar, apagar e renomear são recusados, em qualquer lugar;
  - **só dentro da pasta do PoB2** (e da pasta de cima quando a escolhida é a `src/` de um `git clone`); caminho relativo
    vale a partir dela, e `..` é resolvido antes de conferir;
  - **nunca dentro de `userdata/`** (onde o Rusty PoB guarda as configurações e as builds) e **nunca um arquivo chamado
    `Settings.xml`, `poe_api_response.json` ou `first.run`**, em qualquer pasta;
  - cada recusa vai para a saída de erro do processo com o caminho pedido e o motivo, e é contada.

A build não passa pela cerca: quem a lê é o Rust (com limite de tamanho), e o Lua recebe só o texto. Assim a build pode
estar em `userdata/` sem o Lua ter acesso à pasta. Com o PoB2 0.23.1 do Flatpak, a cerca recusou só o `first.run` e o
`Settings.xml` que o próprio PoB2 procura ao subir, e nenhum arquivo da pasta mudou. O que o PoB2 imprime fica na memória
do app (as últimas 50 linhas, para explicar uma queda); nada disso vai para o `debug.log`.

## O que vai para o `debug.log`

`~/.config/guia-do-exilado/debug.log` (no Windows, `%APPDATA%\guia-do-exilado\debug.log`), girado em 512 KiB. Serve para
investigar relato de jogador:

- mudança de foco: se é o jogo, por qual regra, a **classe** da janela da frente (por exemplo `firefox`) e a fonte da leitura;
- o **título** da janela só quando é o jogo reconhecido por uma regra alternativa (para saber qual regra valeu);
- o caminho do `Client.txt`, as recusas (atalho, envio de tecla sem teclado virtual, log sem permissão), o caminho de cada
  pedido de rede (sem a busca) com o tempo e o código de resposta, e os eventos dos overlays.

Nunca: tecla, conteúdo da área de transferência, texto do item, título de janela que não seja o jogo.

## Pontos conhecidos

- **Sem XWayland, o app assume o jogo em foco.** Num compositor sem XWayland não há como ler a janela da frente, e o app faz o
  mesmo que o app do Windows fazia quando o `user32` não carregava: considera o jogo em foco. Nesse caso os atalhos do modo
  evdev valem fora do jogo também. No COSMIC, sway, Hyprland e KDE, com o jogo pelo Proton, o XWayland existe.
- **O socket da instância única aceita recado de qualquer processo da máquina.** Ele fica no namespace abstrato, que é
  compartilhado entre os usuários, e o app não confere quem conectou. Numa máquina com mais de um usuário, outro usuário
  poderia mandar `show` ou `acao <id>` — e uma ação que envia tecla ainda exige o jogo em foco. O `<id>` recebido vai para o
  `debug.log` antes de ser conferido. Correção possível: conferir o usuário de quem conecta, ou passar o socket para
  `$XDG_RUNTIME_DIR`, que só o dono lê. **Não corrigido.**
- **O `unsafe` é proibido no workspace** (`unsafe_code = "forbid"`). A exceção é a cópia corrigida do `clipboard_wayland` em
  `vendor/`, que fica fora do workspace e tem dois blocos `unsafe` herdados do original (ver `vendor/LEIA.md`).

## Notas

- **O HUD clicável pede o jogo em janela comum.** Em fullscreen sem bordas o overlay aparece, mas o Wine prende o ponteiro e o
  clique não chega a ele; em tela cheia exclusiva nenhum overlay aparece. O app avisa, e toda ação importante também existe
  como atalho, que funciona em qualquer modo (ver [LIMITACOES.md](LIMITACOES.md)).
- Para mandar teclas, o app precisa gravar em `/dev/uinput`. Na maioria das distribuições com Steam ele já é gravável pelo
  usuário da sessão; se não for, o app avisa e a correção é do jogador (o `LEIA.md` dos pacotes explica).
- O executável não leva caminho pessoal de quem compilou: o script de pacotes troca esses caminhos e recusa empacotar se
  sobrar algum.
- A política oficial de ferramentas de terceiros está na página de
  [Developer Docs](https://www.pathofexile.com/developer/docs) e nos Termos de Uso da GGG. Em caso de dúvida sobre um recurso
  novo, ele não entra.
