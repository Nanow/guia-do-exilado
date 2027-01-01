# Políticas da GGG (resumo para o Guia do Exilado)

Resumo em português, parafraseado, das regras da Grinding Gear Games que afetam uma
ferramenta como o Guia do Exilado. **Não é aconselhamento jurídico** e não substitui
as páginas oficiais: em caso de dúvida, vale o texto original (e ele muda com o tempo).
Anotado em 28/11/2026. Complementa o [SEGURANCA.md](SEGURANCA.md).

As seções 1 a 6 são sobre as regras. A auditoria de 02/12/2026 confere contra elas o app em Rust, que na época rodava só
no Linux; a camada do Windows (05/12/2026, na Release desde a 0.9.0, ainda em teste) está no fim da auditoria. As
auditorias de 29 e 30/11/2026 eram do app em Electron (0.6.0), que só existe no git e que quem preferir continua usando
no Windows; o que elas acharam e decidiram está no fim da auditoria nova.

## Fontes

| Fonte | Situação |
| --- | --- |
| https://www.pathofexile.com/developer/docs (seção de políticas de terceiros) | Lida |
| https://www.pathofexile.com/developer/docs/authorization | Lida |
| https://www.pathofexile.com/legal/terms-of-use-and-privacy-policy | Termos lidos; fim da Política de Privacidade só resumido |
| Página de suporte "Third-Party Tools and Programs" (support.pathofexile.com) | **Não lida** (falha de DNS) |
| https://www.pathofexile.com/trade/about | **Não lida** (HTTP 403) |

Pendências: reler as duas páginas não lidas pelo navegador (a de suporte ainda falha por DNS, reconfirmado em 29/11/2026).
A regra de macros/overlay foi **relida em 29/11/2026 no developer/docs** e confirma o resumo das seções 2 e 3: disparo manual,
função fixa, no máximo uma ação que interage com o jogo por invocação (uma mensagem de chat conta como uma) e leitura de
tela/área de transferência só **uma vez por tecla apertada** (a frase "uma ação por tecla" não aparece literal; vale o texto
acima).

## Auditoria de 02/12/2026 (app em Rust, conferida no código)

Feita lendo o código de `crates/` e `src/`, e as duas cópias corrigidas em `vendor/`, com busca por texto. Sem abrir o app
e sem o jogo: **nada disto foi conferido dentro do jogo** (ver [TESTES_PENDENTES.md](TESTES_PENDENTES.md)). Os caminhos
abaixo são de `crates/`, e as linhas são as de 02/12/2026.

**1. Memória do jogo: nada lê nem escreve.** Nenhuma ocorrência de `/proc/<pid>/mem`, `/proc/<pid>/maps`, `ptrace`,
`process_vm_readv` ou `process_vm_writev`. O workspace não usa `libc` nem `nix` direto e proíbe `unsafe` (`Cargo.toml`,
`unsafe_code = "forbid"`). A única leitura em `/proc` de outro processo é a do item 5.

**2. Injeção e o processo do jogo: nada.** Nenhum `LD_PRELOAD`, `dlopen`, `pidfd` ou sinal mandado ao jogo. Os programas que
o app abre são só estes: ele mesmo, para os overlays (`gde-ui/src/overlays/process.rs`, função `spawn`) e para recomeçar com
o driver de vídeo certo (`gde-platform/src/linux/environment.rs`); o que abre endereço e pasta (o `xdg-open` ou, sem ele, os
parecidos que o crate `open` conhece), com clique do jogador (`gde-platform/src/linux/programs.rs`); o tocador do som do
alarme (`gde-platform/src/sound.rs`); e, no atualizador, o **próprio** app novo, que espera o antigo sair antes de abrir
(`gde-net/src/updater.rs`, função `relaunch`). O `kill` só aparece para o processo dos overlays do próprio app
(`process.rs`). O
`Client.txt` é aberto só para leitura (`gde-platform/src/log_watcher.rs:232` e `:333`), e nada é gravado na pasta do jogo.

**3. Tela: sem captura e sem OCR.** Nenhum `GetImage` do X11, `screencopy` do Wayland, portal de captura (`Screenshot`,
`ScreenCast`) ou biblioteca de OCR. O único `window::screenshot` fotografa a **própria** janela do Guia, no modo captura
(`GDE_SNAPSHOT_DIR`, `gde-ui/src/app/start.rs`), e o desenho sem janela de `gde-ui/src/overlays/headless.rs` desenha os overlays
do próprio app, nos testes e nos exemplos. Do X11 o app lê só propriedades da janela da frente, a posição do mouse e quais
modificadores estão apertados (`gde-platform/src/linux/focus.rs:253`, `:306` e `:314`); o `x11rb` entra só com as extensões
`randr` (monitores) e `xfixes` (aviso de cópia), sem nenhuma que leia imagem (`Cargo.toml`).

**4. Uma tecla do jogador = uma ação.**

- As teclas saem por um teclado virtual (`/dev/uinput`) em quatro sequências, e só nelas
  (`gde-platform/src/linux/keyboard.rs`): a omnikey, um Ctrl+Alt+C (`:112`); a checagem de preço, que solta as teclas do
  atalho e faz um Ctrl+Alt+C (`:149`); a macro de chat, Enter, Ctrl+V, Enter (`:202`); a busca do vendedor, Ctrl+F e Ctrl+V
  (`:225`). Não há outra: o `key_tap` e o `ctrl_tap`, que nada chamava, saíram em 02/12/2026.
- Todas passam por `com_o_jogo_em_foco` (`gde-platform/src/linux/mod.rs:113`): sem o PoE 2 na frente, recusam e deixam uma
  linha no `debug.log`.
- Quem dispara é um atalho do jogador (evdev ou `--acao`) ou uma escolha num menu do Guia (os `Message::Outside` de
  `gde-ui/src/app/update.rs` e o `App::overlay_event`, em `app/overlay_sync.rs`). O relógio (`InGame::tick`, `gde-ui/src/ingame.rs:665`) só termina uma sequência que o jogador começou —
  espera o foco voltar ao jogo e a área de transferência chegar ao X11 — e nunca começa uma. Nada dispara pelo log, pelo
  tempo ou por algo na tela.
- Uma de cada vez: a omnikey tem trava contra a tecla segurada (`keyboard.rs:115`); a checagem de preço ignora a repetição
  enquanto a cópia não chega (`ingame.rs:399`, `App::price_key` em `app/trade.rs`); macros e buscas, uma por vez (`ingame.rs:517` e `:562`).
- Macro de chat: só a primeira linha do texto, até o limite do chat (`gde-core/src/macros.rs:117`).
- Modo evdev: a repetição automática do kernel é descartada, os modificadores são comparados de forma exata e o atalho só
  passa com o jogo em foco (`gde-platform/src/linux/hotkeys.rs:107` a `:124`); o teclado virtual do próprio Guia nunca é
  ouvido (`:131`); nenhum `EVIOCGRAB` (só citado num comentário). Os atalhos que valem fora do jogo (`prev`, `next`,
  `pause`, `toggleHud`, `gde-platform/src/platform.rs:301`) não mandam tecla nenhuma.
- ESC segurado (modo evdev): abre o Guia depois de 250 ms e não devolve tecla ao jogo, que já a recebeu (`bridge_hotkeys`, em
  `gde-ui/src/machine.rs`). O app em Electron repassava o ESC; este não.
- Menus rápidos: pegam o teclado só enquanto estão à vista, só entendem as teclas do menu, e a tecla segurada não escolhe
  de novo — só as setas repetem (`gde-ui/src/overlays/stage.rs:518` e `:969`).
- Janela de preço (06/12/2026): pega o teclado só enquanto o campo de número está aberto (o jogador clicou no número, na
  janela do `Ctrl+Alt+D`), e só entende as teclas de um número; só o Backspace repete (`Step::Keyboard` e `price_key` em
  `gde-ui/src/overlays/stage.rs`).

**5. O que se lê de `/proc/<pid>/cmdline`, e para quê.** Só em `process_exe_name` (`linux/focus.rs:146`), o último recurso
para reconhecer o jogo quando a classe e o título da janela da frente não bastaram (`:265`). O PID vem da própria janela
(`_NET_WM_PID`). Do arquivo só conta o primeiro argumento: dele sobra o nome do arquivo, comparado com
`^pathofexile(_x64)?(steam|egs)?(_kg)?\.exe$` (`:49`); sem linha de comando, vale o `/proc/<pid>/comm`. Nada disso vai para o
`debug.log` (`:107`). É o mesmo texto que o `ps` mostra: o app não abre o processo, não usa `ptrace` nem `pidfd` e não pede
direito nenhum sobre ele. Sob o Proton o processo do jogo se chama `Main` e esta regra não o reconhece; quem reconhece é a
classe `steam_app_2694490` (`:57`). Observação: a regra vale para a janela X11 que estiver na frente e não for o jogo, então
lê a linha de comando **desse outro programa**, só para comparar. Desde 02/12/2026 o nome fica guardado em memória para
aquela janela (`ExeCache`): o `/proc` é lido uma vez por janela e processo, e não mais a cada pulso de 250 ms (o app em
Electron também guardava por janela).

**6. Rede.**

- Lista fechada de hosts, em duas: o site de trade e o poe.ninja (`gde-net/src/trade.rs:43`: `www.pathofexile.com`,
  `br.pathofexile.com`, `poe.ninja`) e o atualizador (`gde-net/src/updater.rs:28`: `api.github.com`, `github.com`,
  `release-assets.githubusercontent.com`, `objects.githubusercontent.com`). Quem confere é o `host_allowed`
  (`gde-net/src/http.rs:153`), que só aceita `https`, sem porta e sem usuário no endereço (`http.rs:141`). Redirecionamento
  não é seguido (`http.rs:90`); o atualizador segue à mão, conferindo cada salto (`updater.rs:329` e `:413`).
- Limites (`gde-net/src/gate.rs`): cada família começa com os limites conhecidos — busca, 5 em 10 s e 15 em 60 s; anúncios,
  12 em 4 s e 16 em 12 s; câmbio, 5 em 15 s e 10 em 90 s (`trade.rs:189`, os mesmos do app em Electron) — e se ajusta a
  cada resposta pelos cabeçalhos `X-Rate-Limit-Rules`, `X-Rate-Limit-<regra>` e `X-Rate-Limit-<regra>-State`, com 1 s de
  folga por regra; um `restricted` bloqueia pelo tempo dito (`gate.rs:95`). Espera acima de 1,5 s não vira fila: o pedido
  não sai e o jogador é avisado (`trade.rs:46` e `:372`). Um 429 bloqueia a família pelo `Retry-After`, ou 10 s se ele não
  vier (`trade.rs:402`).
- Cache: busca, anúncios e câmbio, 5 min; ligas e poe.ninja, 30 min; as listas do site, 12 h, também em disco
  (`trade.rs:48` a `:52`).
- Observação: as listas do site, as ligas e os preços do poe.ninja não passam pelos limites (`trade.rs:451` a `:453`,
  `:503` e `:580`). São poucos pedidos e ficam no cache; um 429 neles vira erro e não bloqueia os seguintes. Era assim
  também no app em Electron.
- User-Agent: `GuiaDoExilado/<versão>`, o mesmo no site, no poe.ninja e no atualizador (`trade.rs:288`, `updater.rs:359`).
  Sem login, sem OAuth, sem chave nem segredo no código: a busca por `secret`, `token`, `client_id` e `Authorization` só
  acha nomes de variável (o `token` de quem lê um atalho) e o nome de uma missão do jogo.

**7. Área de transferência: lida só por ação do jogador.** Só com o jogo em foco (`linux/mod.rs:266`) e só depois de uma
cópia nova do lado do jogo, que o XFixes conta sem ler o conteúdo (`linux/focus.rs:321`; `ingame.rs:279` e `:293`). A
exceção é a macro de chat, que guarda o que estava lá e devolve 500 ms depois (`ingame.rs:572` e `:654`). Sem o XFixes, a
omnikey lê 220 ms depois de copiar (`ingame.rs:272`). Se o texto lido ainda é o anterior (a cópia não chegou), o app olha
mais uma vez, 160 ms depois (`ingame.rs:301`): são até duas leituras por tecla, à espera da mesma cópia.

**O Colar do Planejador do Craft (08/12/2026).** A subaba Planejador lê a área de transferência por outro caminho: o
botão Colar ou o `Ctrl+V` com a **janela do Guia em foco** (não o jogo) leem o texto uma vez, pelo próprio iced
(`iced::clipboard::read`, `craft_action` em `gde-ui/src/app/update.rs`). É uma leitura por clique ou tecla do jogador, sem nada
que leia sozinho, sem tecla mandada ao jogo e sem o leitor da plataforma (que só lê com o jogo em foco). O texto fica só
na memória da tela, não vai para o `debug.log`, para a config nem para a rede; o que não é item é recusado com um aviso.
Desde 01/01/2027 a subaba Bancada tem o mesmo Colar, pelo mesmo caminho.

### Pontos de atenção (app em Rust)

Nenhum viola o texto das regras, mas são os mais próximos do limite.

1. **`/proc/<pid>/cmdline`** (item 5). O checklist da seção 6 diz "não abre handle do processo": no Linux não há handle, é a
   leitura de um arquivo do `/proc`, a mesma do `ps`. Substitui a exceção do `OpenProcess` do app em Electron (abaixo).
2. **Menu rápido de regex com colar automático** (padrão **F6**): cada escolha envia Ctrl+F e Ctrl+V, ligado de fábrica.
   Lido por analogia com a regra de que uma mensagem de chat (Enter, Ctrl+V, Enter) conta como uma ação, é uma ação só
   (buscar um texto). Quem quiser a leitura mais estrita desliga "Colar na busca do vendedor" em Configurações → Regex. Decidido
   pelo autor na auditoria de 30/11/2026.
3. **Endpoints internos do site de trade** (`/api/trade2/*`) e do poe.ninja: a seção 5 pede só endpoints documentados, mas o
   checklist aceita o site de trade "como o Exiled Exchange 2 faz". O User-Agent identifica o app, sem e-mail de contato (a
   regra do contato vale para a API OAuth, que o app não usa).
4. **Pedidos automáticos de dados públicos**, sem tecla do jogador: as listas do site, as ligas e os preços das moedas, 4 s
   depois de abrir, se a checagem de preço estiver ligada (o `Message::Ready`, em `gde-ui/src/app/update.rs`); a última Release, 8 s depois de abrir e a cada
   6 h, se a checagem de atualização estiver ligada. Aceitos pelo autor em 29/11/2026. Diferença do app em Electron: os
   ícones das moedas vão dentro do app e não são mais pedidos.
5. **Sem XWayland, o app assume o jogo em foco** (`gde-platform/src/platform.rs:115`): a tecla iria para a janela da frente,
   qualquer que fosse. Continua sendo uma ação por tecla do jogador. Ver [SEGURANCA.md](SEGURANCA.md), "Pontos conhecidos".
6. **Aviso de não afiliação.** Configurações → Sobre mostra a frase oficial da seção 5, em inglês, literal: "This product
   isn't affiliated with or endorsed by Grinding Gear Games in any way." Em português ela vem traduzida e, entre parênteses,
   no original (`about.ggg`; o teste `a_frase_oficial_da_ggg_aparece_no_sobre` cobra os dois idiomas). **Corrigido em
   02/12/2026:** até então a tela mostrava uma versão própria ("Este projeto é independente e não possui vínculo oficial com
   a GGG"), e a oficial estava numa chave sem uso, `settings.aboutText`, que saiu. Conferido no git: o app 0.6.0 em
   Electron também mostrava a versão própria nessa tela (`5968c5e`, `settings.component.html`), apesar do que diz a tabela
   abaixo. O [NOTICE.md](../NOTICE.md) e o [README](../README.md) trazem versões próprias.
7. **Pacotes sem assinatura digital.** Os pacotes Linux saem com `SHA256SUMS`; o atualizador recusa o AppImage sem o SHA-256
   publicado pelo GitHub (`updater.rs:425`).

### Decisões do autor que continuam valendo

- **29/11/2026: ícones e imagens da GGG e do PoE 2 podem ser usados** (o app é gratuito, sem assinatura, pagamento ou
  monetização; a regra da GGG é contra receita comercial com a propriedade intelectual). Hoje são os ícones dos itens em
  `assets/icons/` (os do poe.ninja, as figuras das bases e, desde 04/12/2026, as dos únicos, gemas, frascos e do resto
  que o site de trade negocia, do PoE2DB) e a arte oficial das ascendências em `assets/builds/`
  (aba Builds), tudo dentro do executável. Continua valendo: manter o aviso de não afiliação e nunca monetizar.
- **29/11/2026: pedidos automáticos de dados públicos aceitos** (ponto 4).
- **30/11/2026: o colar automático do menu de regex fica**, com a opção de desligar (ponto 2).
- **08/12/2026: o Planejador do Craft lê a área de transferência na janela do Guia**, uma vez por clique no Colar ou por
  `Ctrl+V`, com o Guia em foco (item 7). Desde 01/01/2027, a Bancada também.

### As auditorias do app em Electron (29 e 30/11/2026)

O app em Electron (0.6.0) só existe no git (commit `5968c5e`). As auditorias revisaram o processo principal (`electron/`),
os serviços do app e os arquivos novos, contra as seções 2, 3, 5 e 6. O que acharam, e como está no app em Rust:

| No app em Electron | Data | No app em Rust |
| --- | --- | --- |
| Corrigido: a área de transferência era lida a cada mudança, mesmo fora do jogo; passou a ser lida só com o PoE 2 em foco (ou com pedido de preço pendente) | 29/11 | Só com o jogo em foco e depois de uma cópia do lado do jogo (item 7) |
| Corrigido: ela era lida uma vez ao ligar, sem o jogo em foco; passou a consultar só o número de sequência do Windows | 30/11 | O XFixes conta as cópias sem ler (item 7) |
| Corrigido: macro com quebra de linha mandava mais de uma mensagem; passou a ter uma linha só | 30/11 | `macros::chat_line` (item 4) |
| Corrigido: o atualizador seguia sem o SHA-256 informado pelo GitHub; passou a recusar | 30/11 | Recusa antes de baixar (`updater.rs:425`) |
| Corrigido: frase oficial de não afiliação em Configurações › Sobre, em português e inglês, além do README e do NOTICE | 30/11 | Na tela desde 02/12/2026 (ponto 6); a 0.6.0 publicada mostrava a versão própria |
| Teclas só no F6, na omnikey, na checagem de preço, nas macros/hideout e no ESC repassado; todas por tecla ou clique do jogador e só com o PoE 2 em foco; nenhuma por timer, log ou evento | 30/11 | As mesmas; o ESC só é repassado no Windows, onde o atalho consome a tecla (ver "A camada do Windows", abaixo); no Linux o jogo já o recebe (item 4) |
| Sem leitura/escrita de memória, injeção, OCR ou captura de tela (o único `capturePage` era o dos testes de visual) | 29 e 30/11 | Igual (itens 1 a 3) |
| Sem login, sem chaves ou segredos no binário | 30/11 | Igual (item 6) |
| Hosts em lista fechada, `X-Rate-Limit-*` e `Retry-After` respeitados (`trade.cjs`), cache e espera máxima de 1,5 s; o app não envia dado pessoal | 30/11 | Igual (item 6; o que vai em cada pedido está no [PRIVACIDADE.md](PRIVACIDADE.md)) |
| Executável não assinado (aviso do SmartScreen) | 30/11 | Pacotes Linux sem assinatura (ponto 7) |

**A exceção do `OpenProcess` (só Windows; decisão do autor de 29/11/2026).** Como último recurso para reconhecer o jogo, o
app em Electron abria o processo da janela da frente com `PROCESS_QUERY_LIMITED_INFORMATION`, só para ler o nome do
executável, com cache por janela, decidido seguindo o PoE Overlay, que faz o mesmo. Era o único lugar que abria um handle
de processo: a exceção documentada ao checklist da seção 6. O mesmo handle abria o token (`OpenProcessToken`, `TOKEN_QUERY`)
só para ler o bit de elevação e avisar quando o jogo rodava como administrador (decisão do autor de 30/11/2026). Nada era
lido da memória do jogo. **Conferido no código-fonte em 30/11/2026:** o PoE Overlay Community Fork (MIT) reconhece o jogo
pelo caminho do executável da janela ativa (`electron/game.ts` compara o nome com `pathofexile*.exe` e o título), obtido pela
biblioteca `node-window-manager`, cuja função `getWindowProcess` (`lib/windows.cc`) faz
`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW` + `CloseHandle`, a mesma chamada. Diferença:
lá isso é o método principal e roda a cada 500 ms. Isso mostra que ferramentas conhecidas fazem o mesmo, mas **não é uma
aprovação da GGG**: o direito pedido não permite ler nem escrever memória (documentação da Microsoft). **No app em Rust não há
handle:** o nome sai do `/proc/<pid>/cmdline` (item 5), e o aviso de permissão vem de abrir e fechar `/dev/input` e
`/dev/uinput` (`gde-platform/src/access.rs`), sem tocar no jogo.

**A camada do Windows do app em Rust (05/12/2026, conferida num Windows sem o jogo).** Segue as mesmas regras, com o que
só o Windows pede, tudo no `gde-win32` (o único crate com `unsafe`) e no `gde-platform/src/windows/`:

- **A exceção do `OpenProcess` volta, igual à de cima:** `PROCESS_QUERY_LIMITED_INFORMATION` + `QueryFullProcessImageNameW`
  para o nome do executável, e `OpenProcessToken` com `TOKEN_QUERY` para o bit de elevação, fechando o handle na hora
  (`gde-win32/src/process.rs`). O nome é o último recurso da cascata, depois da classe e do título, com cache por processo
  (até 64); a elevação é lida para o aviso de administrador. Nada é lido da memória do jogo.
- **Atalhos pelo `RegisterHotKey`, no ar só com o jogo em foco**, sem gancho no teclado (nada de `SetWindowsHookEx`). Para
  saber quando a tecla do atalho foi solta, o Guia consulta só aquela tecla (`GetAsyncKeyState`) a cada 20 ms, até ela
  subir. Antes de agir, confere que a janela em foco ainda é a do jogo. Nenhuma tecla é gravada.
- **Os menus de macros e de regex não tiram o foco do jogo** (06/12/2026): as teclas deles (`1`–`9`, as setas, `Enter` e
  `Esc`) são atalhos do `RegisterHotKey` só enquanto o menu está à vista, e saem quando ele fecha. Dar o foco ao menu
  faria o `winit` apertar um `Alt` de mentira no jogo, uma tecla que o jogador não apertou.
- **O campo de número da janela de preço também não tira o foco do jogo** (06/12/2026): só depois de o jogador clicar num
  número da janela "sem fechar sozinha" (`Ctrl+Alt+D`), as teclas de um número (`0`–`9`, a vírgula e o ponto, o menos,
  `Backspace`, `Enter` e `Esc`) são atalhos do `RegisterHotKey`, e saem quando o campo fecha. O que se digita só muda o
  filtro; a busca continua saindo só pelo botão Pesquisar. No Linux (Wayland), a janela pega o teclado do compositor só
  enquanto o campo está aberto, como os menus.
- **O ESC repassado, como na 0.6.0:** o atalho do ESC consome a tecla, então o toque curto (menos de 250 ms) é devolvido ao
  jogo como um ESC só, pelo `SendInput`. É a mesma tecla que o jogador apertou, uma vez, e só com o jogo em foco; com o
  jogo como administrador o ESC nem é registrado.
- **A área de transferência:** o contador do Windows (`GetClipboardSequenceNumber`) e o número do processo dono da cópia
  (`GetClipboardOwner`), sem ler o conteúdo; o texto só é lido com o jogo em foco e depois de uma cópia do lado do jogo,
  a mesma regra do XFixes no Linux.
- **O envio de tecla** (`SendInput`, com código virtual e scancode) faz as mesmas sequências da 0.6.0 e do Linux: uma tecla
  do jogador = uma ação.

## 1. Tipos de aplicação (developer/docs)

Do menos para o mais arriscado para o jogador:

1. **Sites e web apps** que chamam a API: risco mínimo para o jogador.
2. **Executáveis independentes do jogo**: "não encorajados, mas permitidos"; precisam usar
   cliente OAuth público.
3. **Executáveis que interagem com o jogo ou com os arquivos do jogo**: a GGG os trata como
   contrários aos Termos (itens 7b, 7c e 7i na redação da documentação) e fala em banimento.

> Ponto de atenção para nós: o app lê o `Client.txt` (arquivo do jogo, só leitura) e envia
> teclas pontuais. Comunidade e GGG toleram leitura de log e macros de uma ação por tecla,
> mas esta é a faixa de maior risco da lista. Mudanças que aumentem o contato com o jogo
> exigem revisão deste documento antes.

## 2. Regras de macro (automação de teclas/entradas)

- O disparo tem que ser **manual**, pelo jogador. Nada de timers, reação a mudança de arquivo
  ou leitura de tela como gatilho.
- Cada invocação tem **uma função fixa**, sem alternar entre ações.
- Cada invocação faz **no máximo uma ação** que interage com o jogo (um comando ou uma
  mensagem de chat conta como uma).

## 3. Regras de overlay

- O jogador precisa saber o que o app lê (tela, área de transferência, logs).
- Leitura de tela ou da área de transferência só **uma vez por tecla apertada** pelo jogador.

## 4. Termos de Uso (resumo)

Exigem autorização por escrito da GGG para: modificar o cliente ou seus dados (7.2); usar
bots ou software automatizado no acesso ao site/serviços (7.3); sobrecarregar servidores
(7.4); conectar aos servidores com software que não seja o cliente oficial (7.5); extrair
dados do site (7.6); fazer engenharia reversa ou descobrir protocolos (7.9).

Outras cláusulas:
- **APIs (22)**: seguir a documentação e as políticas; respeitar limites; não contorná-los;
  a GGG pode mudar ou remover APIs a qualquer momento.
- **Troca de itens (23)**: uso pessoal e não comercial, pelo mecanismo do jogo e APIs oficiais.
- **Links e marca (24)**: não usar logo/marca da GGG sem aprovação prévia por escrito.
- **Credenciais (16)**: manter em sigilo.
- **Conta (6 e 17)**: a GGG pode restringir ou encerrar contas a seu critério, sem aviso.
- **Streaming (8)**: gravar e transmitir é permitido; a GGG pode pedir remoção.
- **Anti-cheat**: segundo o resumo da privacidade, a GGG coleta lista de processos (PC),
  identificadores de hardware e dados ligados a detecção de trapaça.

## 5. Exigências para quem usa a API

- **User-Agent obrigatório**: `OAuth {clientId}/{versão} (contact: {contato}) ...`.
- Respeitar os cabeçalhos `X-Rate-Limit-*` e `Retry-After`; limites são dinâmicos.
- Erros 4xx (401, 403, 429…) contam como requisições inválidas; excesso restringe o acesso.
- Só usar endpoints documentados ou os Data Exports; não usar endpoints internos.
- Não compartilhar nem embutir credenciais/segredos no binário distribuído.
- **Aviso obrigatório** em apps públicos, visível: "This product isn't affiliated with or
  endorsed by Grinding Gear Games in any way."
- Não usar logos da GGG de forma que imite plataformas oficiais.
- A IP do jogo não pode gerar receita comercial (inclui itens físicos e copiar assets para
  outros jogos).
- Novos registros de aplicação estavam **suspensos** na data da leitura.

### OAuth

- App de desktop = cliente **público**: só Authorization Code + PKCE, redirect local
  (`http://127.0.0.1:porta/callback`), sem escopos `service:*`, token de acesso 10 h,
  refresh 7 dias, limite compartilhado entre todos os clientes públicos.
- Escopos de conta: `account:profile`, `leagues`, `stashes`, `characters`,
  `league_accounts`, `item_filter`. Um token com escopo de conta dá acesso a dados da conta:
  guardar com cuidado, nunca compartilhar.

## 6. Checklist antes de qualquer função nova

- [ ] Dispara só por tecla/clique do jogador? Uma ação por disparo?
- [ ] Não lê memória, não injeta, não abre handle do processo, não captura tela/OCR?
- [ ] Leitura de clipboard/log é clara para o jogador e ocorre por ação dele?
- [ ] Chamadas de rede obedecem `X-Rate-Limit-*`, `Retry-After`, User-Agent correto?
- [ ] Usa só endpoints documentados (ou o site de trade como o Exiled Exchange 2 faz)?
- [ ] Nenhum logo/marca/asset da GGG de forma que sugira afiliação? Aviso de não-afiliação presente?
- [ ] Imagens e textos são nossos (ou com licença creditada)?
- [ ] Em dúvida? **Não entra.**

## 7. Observação sobre as ilustrações da Campanha

As artes de fundo (uma por ato, em `assets/arte/`, ver [ARTE_PROMPTS.md](ARTE_PROMPTS.md)) eram pensadas como **originais**
(geradas por IA a partir de texto). A imagem dos interlúdios (`interludio.webp`, o mesmo arquivo que no app em Electron eram
três cópias, `ato-5/6/7.webp`) parece uma captura do jogo; com a decisão do autor de 29/11/2026 (imagens da GGG/PoE 2
liberadas, app gratuito e sem monetização) isso deixou de ser pendência obrigatória, só uma preferência estética.
