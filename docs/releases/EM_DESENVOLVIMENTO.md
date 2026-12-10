# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.10](v0.9.10.md):

## Os overlays se arrastam como uma janela

- **O HUD, o card da Minha build (`Alt+B`) e os widgets de alarme e de notas se arrastam pelo cabeçalho inteiro**
  (qualquer ponto dele, menos o X), como uma janela pela barra de título. A alça à esquerda saiu de todos. Em
  Configurações › Campanha, a dica da posição do HUD diz isso.
- **No Windows o arrasto não para mais quando o mouse sai do overlay.** Lá só a janela da frente (o jogo) pode prender o
  mouse, então o overlay só recebia o movimento enquanto o mouse estava em cima dele: num arrasto normal o card mal saía
  do lugar. Agora, durante o arrasto, o processo dos overlays pergunta ao Windows onde o mouse está e se o botão continua
  apertado (as mesmas perguntas pontuais que os atalhos já fazem), e o overlay vai junto até soltar.

*The HUD, the `Alt+B` build card and the alarm and notes widgets now drag by their whole header, like a window title
bar. On Windows the drag no longer stops when the mouse leaves the overlay.*

Conferido no Windows sem o jogo, com o exemplo `overlays` (`GDE_CARD=1`) e o mouse movido por um script, com outro
programa na frente: o card e o HUD andaram exatamente o que o mouse andou, aos poucos e num salto só (o mouse já longe
deles), pararam na borda da tela, o lugar novo foi contado ao soltar e a janela da frente não mudou. O widget de alarme
passou pelo mesmo teste (`GDE_ALARME`, que põe um alarme no exemplo): quatro arrastos, com ele rodando e tocando e o tempo
correndo no meio do arrasto, todos iguais ao mouse, presos à borda e contados ao soltar. A nota usa o mesmo caminho, mas
não foi arrastada. Um detalhe que ficou: apertar
de novo **no mesmo pixel** em que o overlay foi solto, sem mexer o mouse, não pega (a biblioteca de janelas não avisa um
movimento para a mesma posição dentro da janela, e o overlay andou junto); mexendo um pixel, pega. **Não testado com o
jogo, nem no Linux** (lá o arrasto continua pelo mouse que chega à janela; só o cabeçalho mudou).

## O card da Minha build com tudo aberto

- **Com tudo aberto (Abrir todos, as notas), o topo do card (`Alt+B`) não sumia mais da tela.** A janela do overlay
  não passa da altura da tela, e o conteúdo mais alto que ela era cortado em cima: o nome da build, o X e o cabeçalho
  por onde ele se arrasta ficavam fora de alcance. Agora o cabeçalho fica sempre à vista e o resto **rola por dentro**,
  com a roda do mouse, como na janela de preço.
- Fechado ou com pouca coisa aberta, nada muda: sem o que rolar, só os botões recebem clique e o resto passa para o jogo.

*With everything expanded, the `Alt+B` build card no longer loses its top off the screen: the header stays visible and
the rest scrolls inside the card with the mouse wheel.*

Conferido por teste, sem janela (um card de 12 grupos de 5 suportes, 10 itens e as notas abertas numa tela de 1080p:
antes passava da tela, agora cabe e a rolagem recebe o mouse). **Não testado com o jogo**, nem a roda do mouse por
cima do jogo no Windows e no Linux.

## Os atributos dos itens no card da Minha build

- **Com o mouse em cima de um item do card (`Alt+B`), a ficha com os atributos dele abre de novo**: o nome na cor da
  raridade, o lugar, a raridade e os modificadores (os implícitos primeiro, separados por um traço). A borda do item
  acendia, mas a ficha nunca aparecia: o widget que mede cada overlay (a altura da janela e onde ela recebe clique) não
  passava adiante a camada de cima, que é onde a ficha é desenhada. Agora passa, em todos os overlays.

*Hovering an item on the `Alt+B` build card shows its attributes again (name, slot, rarity and modifiers). The item
border lit up, but the sheet never appeared.*

Conferido por teste, sem janela (o mouse num item do card: sem a correção a ficha não abre, com ela abre depois do
atraso), pelo desenho do card com a ficha aberta, e pelo mantenedor no Windows, no app de verdade (o card aberto pelo
botão da aba Minha build, sem o jogo). **Não testado com o jogo, nem no Linux.** A ficha fica dentro da janela do card: num card curto (poucos grupos de gemas) e um item de muitas linhas, ela
cobre o card inteiro e as últimas linhas ficam cortadas (ver [LIMITACOES.md](../LIMITACOES.md)).

## A janela volta onde estava

- **Fechar a janela (o X, que deixa o Guia na bandeja) e abrir de novo traz a janela no mesmo lugar e do mesmo
  tamanho.** Antes ela voltava do tamanho certo, mas no lugar que o Windows escolhe para toda janela nova (um pouco mais
  abaixo e à direita a cada vez): depois de maximizar ou de aumentar a janela, ela voltava passando da borda da tela.
- **Maximizada ao fechar, maximizada ao abrir**, no mesmo monitor; desmaximizando, ela volta ao tamanho de antes. O
  tamanho da tela inteira não conta mais como "o tamanho em que o jogador deixou a janela".
- No Windows o lugar vem do próprio sistema (`GetWindowPlacement`), em pixels de verdade: vale também com monitores de
  escalas diferentes, e se o monitor onde ela estava foi desligado, o Windows a traz para a tela. A janela nova nasce
  escondida e só aparece já no lugar.
- Vale enquanto o Guia está aberto: o lugar não vai para a config, e ao abrir o app de novo a janela nasce onde o
  Windows quiser, como antes.

*Closing the window (X, which keeps the Guide in the tray) and opening it again now brings it back in the same place and
size, maximized if it was maximized. Before, after maximizing or enlarging it, it came back spilling past the screen
edge.*

Conferido no Windows com o app de verdade (uma cópia com outra pasta de dados, a janela movida, redimensionada e
maximizada por um script, fechada pelo X e reaberta): nos três casos ela voltou ao mesmo retângulo, maximizada quando
estava. No Linux o lugar fica com o compositor (no Wayland o app nem sabe onde a janela está); lá muda só o tamanho
depois de maximizar e a volta maximizada, que **não foram testados no Linux**. Nada usado no jogo.

## Buscar upgrade: "Comprar por" abre o anúncio exato

- **No anúncio escolhido, o "Buscar por <preço>" virou "Comprar por <preço>"** (sem preço, "Ver anúncio"), como no
  `upstream`: abre na hora, no navegador, o site de trade com aquele item — a mesma busca que o achou, mais o vendedor, a
  base, o nome do único, o preço exato e o nível do item.
- **Sem pedido ao site:** antes o botão mandava uma busca e esperava a resposta para abrir (podia demorar, gastar o limite
  de buscas ou falhar). Agora a busca vai escrita no próprio endereço, compactada do mesmo jeito que o site faz.
- Com os nomes do jogo em português, o botão e o "Abrir a busca no site" abrem o `br.pathofexile.com`.

*In Search upgrade, the chosen listing's button is now "Buy for <price>": it opens that exact item on the trade site
right away, with no request to the site first.*

Conferido o formato do endereço contra um id de busca que o site devolveu, e um endereço montado assim (base, nível do
item e preço exato) aberto no Chrome: o site mostrou a busca com os filtros (10/12/2026). Clicar no botão depois de uma
busca de verdade, com o PoB2, **não foi testado**. Nada usado no jogo.

## Um jeito só de escolher entre opções

O seletor de placas lado a lado (a placa acesa deslizando de uma opção para outra) saiu do app. Cada lugar que o usava
ganhou a peça que combina com o tipo de escolha, pelo canvas de 10/12/2026:

- **Subabas** (Craft: Bancada e Planejador; PoB2: Comparar e Buscar upgrade): o mesmo fio de cobre embaixo da subaba
  aberta que a Campanha, a Regex e os Mapas já usavam. As cinco abas passam a desenhar as subabas pela mesma peça.
- **Moeda dos valores no Craft**: "Valores em" e as três moedas soltas, a escolhida com um aro de cobre, na ponta direita
  da fila das subabas.
- **Filtro da Biblioteca de Regex** (Favoritos, Todos, Essenciais, Armas): pílulas, como filtro de lista.
- **Criar Regex, modificadores**: a regra virou uma frase com a lista no meio — "O item precisa ter [qualquer um ▾] dos
  modificadores marcados." Antes, "Todos" sozinho ao lado do título podia ser lido como "mostrar todos".
- **Páginas do Buscar upgrade** (1 a 5): o contador de − e +, como o tamanho do texto e o dos overlays.
- **Configurações**: os dois idiomas viram lista de escolha; as Animações e a moeda para preços baixos (com o ícone de
  cada moeda), bolinhas; no Linux, o modo dos atalhos vira dois quadros com a explicação de cada modo à vista.

*The side-by-side "plates" selector is gone: subtabs use the copper underline everywhere, the Craft currency is a row of
coins, the Regex library filter uses pills, the modifier rule reads as a sentence with a dropdown, the upgrade pages use
the − / + stepper, and Settings use dropdowns and radio buttons.*

Nada muda no `config.json`. Conferido pelas capturas das telas (os exemplos `craft`, `pob_aba`, `pob_upgrade`, `regex`
e `configuracoes`); nada usado no jogo, e o quadro dos atalhos só aparece no Linux, onde **não foi visto**.

## A Central de ajuda mostra todos os atalhos

- **Os dois atalhos do PoB2 entraram na Ajuda:** "Comparar no PoB2" e "Mostrar ou ocultar o card da minha build"
  (`Alt+B`). A lista da Ajuda era escrita à mão e tinha ficado sem eles.
- **A Ajuda usa a mesma lista das Configurações**, nos mesmos grupos e na mesma ordem (Campanha, Regex, Itens e pedras-guia,
  PoB2, Checagem de preço, Ferramentas), com o "Geral" do ESC no alto. Um atalho novo passa a aparecer nela sozinho, e um
  teste cobra isso.
- O card da minha build diz "Desligado" com a função desligada e, sem build seguida, avisa embaixo do nome que só
  funciona com uma build seguida.

*The Help center now lists every shortcut from Settings, in the same groups and order, including the two PoB2 ones
(Compare in PoB2 and the `Alt+B` build card) that were missing.*

Conferido no Windows pelas capturas do exemplo `configuracoes`, nos dois idiomas. Nada usado no jogo, nem visto no Linux.

## A Regex mora nas Ferramentas

- **A aba Regex saiu do cabeçalho e virou um item das Ferramentas**, logo depois das Macros (as duas mandam texto para o
  jogo e têm um menu rápido). O cabeçalho fica com oito abas. Dentro do item, tudo continua igual: Criar Regex, Biblioteca
  e Meus RegEx no alto, e as buscas salvas, as favoritas e o menu rápido (F6) sem mudança.
- **O "Ajustes" do menu das Ferramentas segue o item aberto:** com a Regex aberta, abre Configurações › Regex (o botão
  próprio que a Regex tinha saiu, para não haver dois "Ajustes" na mesma tela), e o "‹ Voltar para Regex" de lá reabre
  o item. Com os outros itens, continua indo a Configurações › Ferramentas.
- O "Abrir Regex" do vendedor, na Campanha, abre Ferramentas › Regex em Meus RegEx, e o menu rápido sem buscas salvas
  diz para criar em Ferramentas › Regex.
- As colunas do Criar Regex (e o "Exportar/Importar" de Meus RegEx, que vira só ícone sem lugar) se medem pelo espaço
  ao lado do menu, e não pela janela inteira: a coluna dos modificadores fica mais estreita que antes, mas cabe. Na
  janela menor (1200×680), alguns nomes de modificador quebram em duas linhas.

*The Regex tab moved out of the header into Tools, right after Macros; the header now has eight tabs. Everything inside
works as before. With Regex open, the Tools menu "Settings" button opens Settings › Regex, and its back link returns to
the Regex item.*

Nada muda no `config.json`: as buscas salvas, as favoritas e os ajustes do menu rápido ficam onde estavam. Conferido no
Windows pelas capturas do exemplo `regex` (as três vistas, nos dois idiomas, na janela padrão e na menor) e do app em
modo captura (`GDE_TAB=tools GDE_TOOLS=regex`), e por testes (o Ajustes e o Voltar, o Abrir Regex da Campanha). Os
cliques não foram feitos à mão; nada usado no jogo, nem visto no Linux.

## Imagens menores

- **As imagens das Builds, das capas dos Guias e das ilustrações dos atos ocupam 42% menos dentro do app** (17 arquivos,
  de 2.705 para 1.557 KB). As das Builds passaram de 1500×1500 para 1000×1000, o bastante para ficarem nítidas com o
  Windows a 200%; as capas e as ilustrações ficaram do mesmo tamanho. Todas foram regravadas pelo `cwebp` (libwebp), que
  comprime melhor que a ferramenta do app.
- Na tela não muda nada: os recortes comparados lado a lado, em tamanho real, não mostram diferença.

*The Builds images, the Guides covers and the act illustrations take 42% less space inside the app (2,705 → 1,557 KB).
The Builds images went from 1500×1500 to 1000×1000, still sharp with Windows at 200%; they look the same on screen.*

Conferido pelas capturas das abas Builds, Guias, Minha build e Campanha (exemplos `guias` e `campanha`) e pelos testes.
Com o Windows a mais de 200% (ou a 200% com a "Escala da interface" acima da padrão), a imagem inteira da página de uma
build pode ficar um pouco esticada; **não foi visto numa tela assim**. Nada usado no jogo.

## Por dentro (para quem contribui): a bateria de testes de 50 s para 18 s

- **A bateria inteira (`cargo test --workspace --tests`, já compilada) caiu de ~50 s para ~18 s** no Windows. Os 4 testes
  mais lentos (11 s cada) abriam as imagens das Builds com a biblioteca de imagens sem otimização. A memória dos testes
  nunca passa de ~170 MB, todos somados; quem pesa é a compilação (até ~3 GB).
- O `image` e o `image-webp` compilam otimizados também no perfil de desenvolvimento (`Cargo.toml`), e o encolher das
  imagens passa pelo caminho que vem pronto de dentro deles (`art::fit_height`, o mesmo cálculo de antes). De brinde,
  as imagens abrem mais rápido no `cargo run`.
- O teste `varias_classes_voltam_iguais` (Craft) monta 6 itens por classe em vez de 20 e confere que algum passou por um
  modificador de duas linhas, em vez de contar com a sorte: de 11 s para 2,6 s.
- Três testes do Craft faziam conta demais e deixavam a bateria com uma ou duas linhas do processador trabalhando:
  `o_sorteio_guardado_reconta_os_alvos` sorteava as mesmas 4.000 vezes para cada um dos quatro grupos de alvos (agora
  sorteia uma vez: de 4,6 s para 2,4 s); `a_medicao_nao_depende_do_numero_de_linhas` ia até 300 rodadas em duas das três
  receitas, quando o que ele confere é a conta parando pelo erro no meio de um lote (agora as três param assim: de 6,6 s
  para 1,4 s); e `o_planejador_do_colar_a_bancada`, que só confere a tela, rodava a conta do Planejador com os limites
  do jogador (de 15 s de processador para 1,4 s). O processador gasto pela bateria caiu de ~185 s para ~150 s.
- Dois testes de texto grande demais passavam de 80 MB: `colecao_estranha_nao_entra_e_a_grande_e_cortada` (Regex)
  montava 400 entradas de 54 KB e só conferia a primeira (agora 2 MB), e `recusa_o_que_nao_e_build` (PoB2) copiava o
  texto de 20 MB mais de uma vez (agora 21 MB).
- O teste `quem_copiou_e_travou_nao_trava_o_app` (área de transferência) falhava às vezes com a máquina ocupada: o teto
  de 1 s incluía gravar uma linha no registro. O teto passou a 10 s; que a leitura usa o prazo curto, outro teste já cobre.

Nada muda no app além da velocidade das imagens na versão de desenvolvimento. Conferido no Windows: a bateria e o clippy
passam. **Não medido no Linux.**

## Por dentro (para quem contribui): o LuaJIT compila em qualquer terminal do Windows

- O `luajit-src` (o código do LuaJIT que o `mlua` compila) vem de `vendor/luajit-src`, pelo `[patch.crates-io]`, com uma
  mudança só: o `msvcbuild.bat` chama `.\minilua` e `.\buildvm` em vez do nome puro. Onde a variável
  `NoDefaultCurrentDirectoryInExePath` está ligada (o terminal do Claude Code a liga), a primeira compilação parava em
  "'minilua' não é reconhecido" e pedia a pasta do LuaJIT no `PATH`. O motivo e como atualizar estão em
  `vendor/LEIA.md`.
- O `.gitattributes` deixa a pasta sem conversão de fim de linha, para o `.bat` continuar em CRLF.

Nada muda no app. Conferido no Windows: o `gde-pob` compilado do zero com a variável ligada, sem mexer no `PATH`.
