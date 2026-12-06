# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Figuras dos itens (04/12/2026)

- A janela de preço mostra a **figura do item buscado** no topo, à esquerda do nome: a do único, a da gema ou a da base
  (antes, só o câmbio tinha figura). O item mágico copiado sem os nomes dos afixos também acha a dele, pela base que
  aparece no nome.
- O app passou de 579 para **3.666 nomes com figura**: entraram 1.346 figuras do PoE2DB (únicos, gemas, frascos, charms,
  jewels, waystones, tablets, relíquias, as armas fora do Craft e as moedas que o poe.ninja não lista), e as 1.506 bases
  do Craft, que já tinham figura, passaram a ser achadas pelo nome. Dos 3.591 itens que o site de trade lista hoje,
  24 ficaram sem figura: 19 únicos que o PoE2DB ainda não tem com a figura do jogo (18 equipamentos e o Forgotten By
  Time, da seção de mapas), 1 nome de teste (`INCOMPLETE`) e 4 gemas (Rake, Fan The Flames, Heavy Swing, Unleash).
- Comando novo: `cargo run -p gde-importar -- figuras`.
- Nada é pedido à internet por figura; o executável fica uns 10 MB maior (não medido no de release).
- **Não testado no jogo.** Conferido com testes e com capturas da janela, sem o jogo.

## PoB2 (Alpha) em Ferramentas (04/12/2026)

- Subaba nova **Ferramentas → PoB2 (Alpha)**, o começo do comparador com o Path of Building 2: acha o PoB2 instalado (no
  Linux, o Rusty PoB do Flathub ou o comum), lista as builds salvas nele e mostra o resumo de cada uma (vida, escudo de
  energia, mana, espírito, EHP, DPS e resistências, como o PoB2 gravou). Se o PoB2 estiver noutra pasta, o campo **Pasta
  do PoB2** grava a escolha.
- O Guia **nunca abre o `Settings.xml` do PoB2**, onde fica o login do jogador no site da GGG, e não muda nada na pasta
  dele.
- Por baixo, sem tela ainda: o motor que vai comparar itens com a build (o PoB2 instalado rodando num processo à parte do
  Guia, `--pob`, com acesso só de leitura à pasta do programa do PoB2). O executável fica maior com o LuaJIT dentro (não
  medido no de release).
- **Não testado no jogo.** Conferido com testes, com capturas da subaba e com o PoB2 0.23.1 desta máquina.

## A pasta do jogo nas Configurações (06/12/2026)

- Quando o Guia não acha o jogo sozinho, **Configurações → Integração com o jogo** mostra o campo **Onde o jogo foi
  instalado**, mesmo com a detecção automática ligada. Vale a pasta da instalação (a que tem a pasta `logs` dentro), a
  própria pasta `logs`, o `Client.txt` ou o `PathOfExile.exe`; as aspas do "Copiar como caminho" do Windows saem
  sozinhas. Antes o campo só aparecia com a detecção desligada e pedia o caminho do arquivo.
- Sem `Client.txt` no caminho, nada é gravado e um aviso diz por quê (pasta errada, ou o jogo nunca abriu dali).
- Na config vai sempre o arquivo (`log.file`), o mesmo que a 0.6.0 em Electron lê.
- O "Client.txt não encontrado" da barra de baixo agora leva direto a esse campo.
- **Não testado no jogo.** Conferido com testes e com a captura da tela, num Windows sem o jogo instalado.

## O clique por cima do jogo no Windows (06/12/2026)

- No Windows, com o jogo em tela cheia sem bordas (o modo em que ele abre), o HUD dizia "Em tela cheia o jogo prende o
  mouse", e o popup de item, a janela de preço e o card do PoB2 trocavam os botões pelas teclas. Isso é do Wine, no Linux.
  No Windows o clique chega: o aviso sumiu e os botões voltam a valer.
- Medido com o PoE2 aberto na tela de login, num monitor de 2560x1440: o HUD por cima do jogo, o Windows mandando ao
  Guia o clique na seta, no "Ver rota" e no X, e o jogo sem prender o ponteiro. **Sem clique de verdade e sem entrar
  numa área.**

## Os menus sem tirar o foco do jogo no Windows (06/12/2026)

- No Windows, abrir o menu de macros ou de regex tirava o foco do jogo, e para isso a biblioteca de janelas apertava um
  `Alt` que o jogador não apertou. Agora o menu aparece por cima como os outros overlays, e o jogo continua na frente.
- Enquanto o menu está à vista, `1`–`9` (das duas fileiras), as setas, `Enter` e `Esc` são do menu e não chegam ao jogo.
  Quando ele fecha, voltam ao jogo na hora, antes do `Enter` da macro de chat. Trocando de programa com o menu aberto, as
  teclas voltam ao outro programa.
- Medido com o PoE2 na tela de login, abrindo e fechando o menu de macros sem apertar tecla (`--acao macroMenu`): o jogo
  ficou na frente o tempo todo, e as teclas entraram no registro e saíram com o menu. **Nenhuma tecla foi apertada de
  verdade no menu, e nenhuma macro foi escolhida no jogo.**

## O Guia não trava mais na troca do idioma do teclado no Windows (06/12/2026)

- No Windows, trocar o idioma do teclado (Alt+Shift, Win+Espaço) podia travar o Guia de vez: a janela parava de
  responder, e nem o "Sair" da bandeja o fechava (só o Gerenciador de Tarefas). A causa era uma janela escondida que a
  biblioteca de vídeo cria para o OpenGL e que nunca responde ao Windows. O Guia desenha pelo Vulkan ou pelo DirectX 12,
  e agora o OpenGL fica de fora.
- Quem definiu `WGPU_BACKEND` antes de abrir o Guia fica com a própria escolha. O `debug.log` diz na abertura qual valeu
  (`vídeo: ...`).
- Reproduzido no app de depuração, sem o jogo, mandando a cada Guia o pedido de troca de idioma que o Windows manda ao
  programa da frente: com o OpenGL ligado à força, o Guia travou em segundos, na mesma mensagem do Guia instalado que
  tinha travado; com a correção, trocou de idioma duas vezes e continuou respondendo, e a janela escondida do OpenGL
  nem existe mais. Um Alt+Shift de verdade com outro programa na frente não travou nenhum dos dois. **O Alt+Shift com a
  janela do Guia na frente, e com o jogo aberto, não foi testado.**

## Os overlays com a escala de tela acima de 100% no Windows (06/12/2026)

- No Windows, com a escala de tela acima de 100% (125%, 150%, em Configurações → Sistema → Tela), o HUD e os outros
  overlays saíam maiores do que deviam: o desenho esticado para os lados e a parte de baixo do HUD cortada pela borda da
  tela. A sobra transparente também segurava o clique que devia ir ao jogo. Agora eles saem iguais aos de 100%, em
  qualquer monitor, inclusive com dois monitores de escalas diferentes.
- Os overlays seguem a resolução da tela, e não a escala do Windows, como no Linux. Para aumentá-los, o ajuste
  **Tamanho dos overlays**.
- Medido sem o jogo, com o HUD e o menu de macros de exemplo, em dois monitores (2560x1440 e 1920x1080), com as escalas
  100% e 125%, e depois 150% e 100%. Antes da correção, o HUD a 125% tinha 495x145 pixels em vez de 396x116. Depois, o
  lugar e o tamanho batem com os de 100% nas duas telas. Com o jogo na tela principal a 150%, uma checagem de preço de
  verdade abriu a janela de preço nítida e do tamanho certo. **Não testado:** o jogo na tela que não é a principal, o
  HUD numa área da campanha, o popup de item e os widgets.

## De onde baixar o PoB2 (06/12/2026)

- Quando o Guia não acha o Path of Building 2, **PoB2 → Comparar** mostra, junto do aviso, um botão que abre no navegador
  a página de onde baixá-lo: no Linux, a do Path of Building no Flathub (o Rusty PoB, o que o Guia acha sozinho); no
  Windows, a das versões do PoB2 oficial no GitHub. Só abre com o clique; o Guia não baixa nada.
- **Não testado no jogo.** Conferido com testes e com a captura da tela.
