# Checagem de preço

O jogador põe o mouse em cima de um item no jogo e aperta um atalho. O Guia copia o item, monta uma busca e mostra, numa
janela por cima do jogo, os anúncios mais baratos do site de trade da GGG. Para moedas e outros itens empilháveis, mostra o
mercado de câmbio e o preço de referência do poe.ninja. Para **únicos**, o `Ctrl+Alt+D` mostra o preço do poe.ninja, sem
buscar no site, e o `Ctrl+D` busca no site com o preço do poe.ninja em cima (desde 15/12/2026; ver "Único: o preço do
poe.ninja"). O modelo é o do Exiled Exchange 2 (estudo em [../ESTUDO_PRICE_CHECK.md](../ESTUDO_PRICE_CHECK.md)).

Este documento descreve o **app em Rust** (02/12/2026). O que vai pela rede: [../PRIVACIDADE.md](../PRIVACIDADE.md); por que
isso respeita as regras da GGG: [../SEGURANCA.md](../SEGURANCA.md).

Histórico: o texto nasceu no `STATUS.md` (o título antigo dizia "novo, não publicado"; a checagem saiu na 0.5.3 do app em
Electron). As melhorias da 0.5.3 estão em [../releases/NOTAS_TECNICAS_0.4-0.5.md](../releases/NOTAS_TECNICAS_0.4-0.5.md) e
foram todas portadas.

> **Pouco disto foi usado dentro do PoE 2:** duas checagens de preço no Linux (03/12/2026) e uma no Windows. Sem o jogo,
> em 06/12/2026, a busca de itens e o câmbio foram pedidos ao site de trade de verdade pelo app em Rust, com itens de
> teste. O que falta conferir está no fim deste arquivo.

## Os atalhos

| Atalho | De fábrica | Como fecha |
| --- | --- | --- |
| `priceCheck` — "fecha sozinho" | `Ctrl+Alt+D` | Ao afastar o mouse. Segurar um modificador do atalho (o Ctrl ou o Alt) mantém aberta |
| `priceLocked` — "sem fechar sozinho" | `Ctrl+D` | Pelo botão de fechar ou pelo mesmo atalho de novo |

As teclas de fábrica trocaram de lugar em 09/12/2026, a pedido do mantenedor: até a 0.9.4, o `Ctrl+D` era o "fecha
sozinho" e o `Ctrl+Alt+D`, o "sem fechar sozinho". A troca vale para quem instala agora; quem já usava o Guia tem as
teclas gravadas no `config.json` e continua com as antigas até trocá-las nas Configurações.

- Os dois mudam em **Configurações → Preço** (grupo Atalhos) e em **Configurações → Atalhos** (grupo Checagem de preço).
- Só ficam no ar com **Ativar checagem de preço** ligado (Configurações → Preço; ligado de fábrica).
- Como em todo atalho no Linux, há dois modos (ver [../LIMITACOES.md](../LIMITACOES.md)):
  - **Atalho do sistema** (o padrão): o desktop chama `guia-do-exilado --acao priceCheck` ou `--acao priceLocked`. O
    `scripts/atalhos-cosmic.py` registra as duas com as teclas de fábrica das Configurações, `Ctrl+Alt+D` e `Ctrl+D`
    (decisão do mantenedor, 02/12/2026; antes ele não dava tecla nenhuma a elas). No desktop elas valem **fora do jogo
    também**: o terminal e o navegador deixam de receber o `Ctrl+D`. O padrão só entra na primeira vez que o script roda;
    quem já tinha os atalhos do Guia acrescenta com `python3 -I scripts/atalhos-cosmic.py priceCheck=Ctrl+Alt+D
    priceLocked=Ctrl+D`, e tira com `priceCheck= priceLocked=`.
  - **Leitura do teclado (evdev)**: o Guia reage às combinações das Configurações, só com o jogo em foco. A tecla não é
    consumida: o jogo também recebe o `Ctrl+D`.
- **No modo atalho do sistema**, a combinação do desktop pode ser outra que a das Configurações. O Guia pergunta ao
  XWayland quais modificadores o jogador segura agora, em vez de supor os das Configurações: o que está segurado não é
  apertado de novo, e o resto é (`ingame.rs`, `holding`). Até 02/12/2026 ele supunha, e com outra tecla no desktop (ou o
  Ctrl já solto) o jogo recebia só `Alt+C`. A combinação das Configurações continua dizendo quais teclas soltar e qual
  modificador segurado mantém a janela aberta no "fecha sozinho".

O que acontece a cada aperto:

- Só com o PoE 2 em foco. Fora dele, a ação é recusada e o motivo vai para o `debug.log`.
- Enquanto a cópia anterior não chegou, outro aperto não conta (nem com um menu rápido aberto ou uma macro a caminho). E o
  mesmo atalho é ignorado por **1,2 s** depois de a janela abrir: a tecla segurada se repete, e cada repetição seria uma busca
  nova.
- Com uma janela "sem fechar sozinho" aberta, o `Ctrl+D` de novo a fecha.
- O popup de item, se estiver aberto, sai da frente.
- Sem `wlr-layer-shell` (o GNOME), a janela abre como janela comum pelo X11; nunca foi testado assim.

## Como o item chega

1. **A cópia.** Pelo teclado virtual do Guia (`/dev/uinput`), um `Ctrl+Alt+C` por aperto. Antes, o Guia manda a soltura da
   tecla do atalho (o `D`); no "sem fechar sozinho", também a dos modificadores. Depois aperta o `Ctrl` e o `Alt` que faltam —
   no "fecha sozinho" não reaperta os do atalho, porque o jogador ainda os segura —, toca o `C` e solta tudo 10 ms depois, na
   ordem inversa. Mesmo modelo do Exiled Exchange 2.
2. **A leitura.** O Guia não lê a área de transferência à toa: conta pelo XWayland (XFixes) as cópias feitas do lado do jogo,
   sem ler nada. Quando a contagem muda, ele lê 60 ms depois (o tempo de a cópia atravessar do X11 para o Wayland) e, se o
   texto for o mesmo de antes, olha de novo 160 ms depois. Sem como contar as cópias, lê 220 ms depois do aperto. Enquanto
   espera, olha a cada 40 ms, e desiste em 1,5 s. Só lê com o jogo em foco. O que havia antes na área de transferência não
   volta: o item copiado fica lá.
3. **Não é item** (mouse em lugar vazio): nada abre.
4. **Cliente do jogo em português** (o texto começa com `Classe do Item:`): o item é traduzido para o inglês antes de ser lido,
   com as listas do site em português (`br.pathofexile.com`). Se o jogador nunca escolheu o idioma do jogo à mão, o Guia
   passa os nomes do jogo para português.

## A janela

- É uma superfície do `wlr-layer-shell`, na camada mais alta, no monitor do jogo, desenhada pelo processo dos overlays.
  **O teclado é do jogo**: a janela só o pede enquanto o campo de um número está aberto para digitar (ver "Números",
  abaixo). A janela inteira recebe clique; fora dela, o clique vai para o jogo.
- **Posição:** ao lado do painel lateral do jogo, do lado oposto ao cursor, colada no topo da tela. A conta é a do Exiled
  Exchange 2: o painel ocupa 986/1600 da altura da tela.
- **Tamanho:** 575 unidades de largura vezes o zoom dos overlays, que acompanha a altura da tela e o ajuste de Configurações →
  Overlays → **Tamanho dos overlays**. Em 1080p, com 100%, são **518 px** (eram 460 px na 0.6.0; ver "Tamanho dos overlays",
  abaixo). A altura é a do conteúdo, até a altura da tela menos 12 px; passou disso, o conteúdo rola por dentro.
- **Fecha:**
  - pelo botão de fechar, no topo;
  - no "fecha sozinho", quando o mouse se afasta mais de 40 unidades (36 px em 1080p). Antes de o mouse entrar na janela, conta
    a distância até o ponto do item; depois, até a própria janela. Nos primeiros 600 ms o mouse não a fecha. **Segurar um
    modificador do atalho** (o Ctrl ou o Alt do `Ctrl+Alt+D`) a mantém aberta: o Guia lê só o estado dos modificadores no X11, nunca uma
    tecla. O mouse encostado na janela conta como dentro, porque em cima do overlay o X11 deixa de ver o mouse e fica a última
    posição, na borda;
  - no "sem fechar sozinho", pelo mesmo atalho de novo;
  - nos dois modos, **quando outra janela toma a frente do jogo** — inclusive o navegador aberto pelo botão "Trade ↗".
  - **Não fecha com Esc nem com clique fora**, como fazia a 0.6.0: o app em Rust não lê o teclado nem o mouse do sistema.
- **Em fullscreen sem bordas** o clique não chega à janela (o Wine prende o ponteiro). Ela mostra um aviso, e fecha pelo
  atalho ou afastando o mouse.
- **Números:** a roda do mouse muda de 1 em 1, os botões − e + também, e o botão direito apaga o valor. As listas
  (anunciado há quanto tempo, moeda, tipo de anúncio) abrem como botões dentro da própria janela.
- **Digitar o número** (desde 06/12/2026, decisão do mantenedor: só no `Ctrl+D`, com um clique):
  - Na janela "sem fechar sozinha", **um clique no número** abre o campo, aceso em cobre, com o valor de agora marcado: a
    primeira tecla o substitui, e o Backspace o apaga inteiro. Vale nos mínimos e máximos dos modificadores, nos números
    do item (nível, qualidade, encaixes…) e na qualidade simulada.
  - Aceita `0`–`9` (das duas fileiras), a vírgula ou o ponto (um separador só; aparece como vírgula em português), o
    menos (só nos modificadores) e até 7 caracteres.
  - **Enter** leva o número ao filtro, que liga, como na roda; a busca não sai sozinha, o **Pesquisar** chama. **Esc**
    desiste. **Clicar em outra coisa** (outro número, um filtro, o Pesquisar) fecha o campo ficando com o que foi digitado.
    Confirmar o campo vazio apaga o número, como o botão direito; confirmar sem digitar nada não muda nada.
  - **Só enquanto o campo está aberto** as teclas de um número deixam de ir ao jogo. No Windows elas viram atalhos do
    `RegisterHotKey` (como as do menu de macros) e a janela continua sem foco; no Wayland a janela pega o teclado do
    compositor (`Exclusive`, como os menus) e o solta quando o campo fecha. Com um menu de macros ou de regex à vista, as
    teclas são do menu.
  - No `Ctrl+Alt+D` o clique não abre campo (a janela fecha quando o mouse sai). No X11 (GNOME) também não: lá a janela nasce
    fora do gerenciador de janelas e nunca recebe o foco.

## O que a janela mostra

- **Topo:** a liga, um alfinete no modo "sem fechar sozinho" e o botão de fechar. Embaixo, o nome do item na cor da raridade
  e a base. À esquerda, a figura do item (desde 04/12/2026): a do único pelo nome, a da gema, ou a da base; sem figura
  embutida, só o texto. No câmbio, a figura fica ao lado da dica, como antes. As figuras vêm do comando `figuras` do
  `gde-importar` (ver [ARQUITETURA.md](../ARQUITETURA.md)); nada é pedido à internet por elas.
- **Faixa de cima** (como no Exiled Exchange 2): vem pela categoria ("Categoria: Amulet"); clicar troca para a base ("Gold
  Amulet") e de volta. Únicos, gemas e waystones têm faixa fixa. O corrompido fica à direita, e o clique alterna entre
  qualquer, sim e não.
- **Waystone:** só "Waystone (Tier N)", sem nome nem iLvl, e o corrompido começa em "qualquer".
- **Chips:** nível do item, qualidade, encaixes, nível exigido (só o máximo), nível da gema e tier do waystone, conforme o
  item. Fora de únicos, gemas e waystones, também a raridade (desligada → a do item → qualquer não único), "sem espelhados" e
  "sem santificados". E quantos filtros estão marcados.
- **Quantidade de prefixos e de sufixos** (desde 28/12/2026): dois chips, "Prefixos" e "Sufixos", lado a lado, no fim da
  grade. Ver "Quantidade de prefixos e de sufixos", abaixo.
- **Único não identificado:** a lista "Qual único?" traz os únicos daquela base; escolher um busca na hora.
- **Simular qualidade:** recalcula a defesa e o dano físico para outra qualidade.
- **Editor de runas:** simula encaixar runa, núcleo d'alma ou ídolo nos encaixes vazios. Sem busca por texto (a janela não
  tem teclado): a lista rola com a roda. Os dados são os do Exiled Exchange 2 (`assets/data/augments.json`, os da 1.0 do
  jogo desde 14/12/2026), que dizem em que tipo de peça cada efeito vale; o importador separa o número de cada efeito e passa
  para segundos o que vem por minuto (01/01/2027). Nos três escudos da 1.0 valem os efeitos que
  vêm com o nome de cada um (`TowerShield`, `CrestShield`, `Targe`) e os que os dados ainda marcam só com `Shield`, o
  escudo de antes (`price::aug_fits`); a armadilha é `TrapTool`. O efeito que vem sem o filtro do site de trade não
  entra na lista.
- **Modificadores:** cada um com mínimo e máximo, e o tier colorido (T1 verde, T2 amarelo, T3 laranja; na 0.6.0 eram T1
  amarelo cheio, T2 verde e T3 dourado simples). Botões **Recolher/Expandir** e **Ocultos (N)**. As linhas que o site não
  tem são só contadas ("N linha(s) do item não reconhecida(s)"). Como cada linha acha o modificador do site: "Do texto do
  item ao modificador do site", abaixo.
- **Um grupo por tipo** (decisão do mantenedor, 03/12/2026; o desenho é a proposta A do canvas "Janela de preço —
  redesenho"): num item com prefixo ou sufixo, os pseudo-mods e as propriedades ficam em cima e o resto vem em grupos, na
  ordem em que o jogo mostra o item, cada um com um título: **Encantamentos, Aprimoramentos, Implícitos, Prefixos,
  Sufixos** (e, se aparecerem, Explícitos, Sanctum, Habilidades). Prefixos e sufixos dizem quantos o item tem e quantos
  cabem ("3 de 3"; 3 no raro, 1 no mágico, pela raridade, sem conferir joias). Dentro do grupo a linha não repete o tipo:
  só a origem, quando há (trincado, refinado, profanado). As linhas do mesmo modificador (um híbrido) ficam juntas, sem o
  fio entre elas. O tipo vem do cabeçalho do `Ctrl+Alt+C` (`{ Prefix Modifier … }`) e, onde ele não diz, do grupo do site
  (`gde-core/src/price/mod.rs`, `group_of`). Item sem prefixo nem sufixo (único, normal, texto básico) fica com a lista de sempre, com o
  tipo escrito em cada linha. Os ocultos, quando à vista, entram no grupo deles. A runa simulada no editor fica em cima.
- **Opções da busca:** anunciado há (qualquer data, último dia, 3 dias, 1 semana, 2 semanas, 1 mês, 2 meses), preço em
  (qualquer moeda, Exalted, Chaos, Divine) e tipo de anúncio (Compra imediata, Compra imediata + presencial, Vendedor online,
  Qualquer; o padrão vem de Configurações → Preço).
- **Linha do resultado:** "Encontrados: N", o botão **Trade ↗** (abre a mesma busca no site) e **Pesquisar**, que acende
  quando um filtro mudou depois da última busca.
- **Anúncios:** até **20** (duas páginas de 10), sem "mostrar mais" — o Exiled Exchange 2 também não tem. Anúncios repetidos
  do mesmo vendedor pelo mesmo preço viram uma linha. Colunas: preço, nível e qualidade (gemas), DPS (armas), iLvl (menos em
  waystone), vendedor (só com **Mostrar vendedor** ligado) e há quanto tempo foi listado. Um ponto colorido diz se o vendedor
  está online, ausente ou fora.
- **Olho em cada linha:** passar o mouse mostra a **prévia do item** numa superfície própria, ao lado da janela (do lado com
  mais espaço), alinhada à linha. Ela tem 380 unidades de largura (342 px em 1080p) e nunca recebe clique. O texto é o do
  site, em inglês, como na 0.6.0.
- **Estimativa (só raros):** a mediana e a faixa dos 10 anúncios mais baratos com preço conhecido, com a confiança: alta com
  20 ou mais encontrados e pelo menos 8 desses preços; média com 5 ou mais encontrados; baixa no resto. É uma conta feita no
  app, com os anúncios que o site já devolveu: nada vai a terceiros. Nos outros itens, aparecem o menor preço e a mediana.
- **Preços:** em Divine; abaixo de 0,8 Divine, na moeda de Configurações → Preço → **Moeda para preços baixos** (Exalted ou
  Chaos), pelo câmbio do poe.ninja.
- **Câmbio** (moedas e itens empilháveis que o site tem no mercado de câmbio): as 12 ofertas mais baratas, com o preço por
  unidade e o estoque. Em cima, a referência do poe.ninja: valor, total da pilha, mini-gráfico de 7 dias, variação e
  "Parecidos" (dois itens de valor próximo de cada lado). Clicar na referência abre a página da moeda no poe.ninja (só a
  página de Currency tem endereço conhecido). Aqui o "Trade ↗" abre `/trade2/exchange/...`; a 0.6.0 abria `/search/`.
  O site devolve o id da busca de câmbio compactado (`H4sI…`, com `-` e `_`): é a própria busca, em gzip e base64 de
  endereço. Até 07/12/2026 o `exchange_url` (`gde-core/src/price/check.rs`) só aceitava letras e números, e o endereço
  saía vazio; agora aceita o mesmo que o `trade_url`. O endereço novo não foi aberto num navegador (o daqui parou na
  verificação de segurança do site).

## Único: o preço do poe.ninja

Desde 15/12/2026, a pedido do mantenedor: "o `Ctrl+Alt+D` vai mostrar o valor do poe.ninja e o `Ctrl+D` vai trazer para a
edição dos valores".

- **O que o poe.ninja tem:** oito páginas de únicos do PoE2 (armas, armaduras, acessórios, frascos, patuás, joias,
  relíquias e tablets), cada único numa linha por **nome e base**: a mesma arma numa base `Runeforged`/`Runemastered` é
  outra linha, com outro preço. Em cada linha, o preço (em Divine), a variação dos 7 dias e quantos anúncios ele viu. Não
  olha o valor dos modificadores: é um preço só para todos os itens com aquele nome e aquela base.
- **A página certa:** pela classe do item (`Item Class:`) e a categoria do site de trade
  (`gde-core/src/price/check.rs`, `ninja_unique_kind`): `weapon.*` em armas, `armour.*` em armaduras (com a aljava e os
  três escudos da 1.0, como no poe.ninja), `accessory.*` em acessórios, o patuá em patuás, os frascos de vida e mana em
  frascos, joia, relíquia (`UniqueSanctumRelics`) e tablet.
- **A linha certa** (`unique_line`): o nome e a base, sem diferença de maiúsculas. Sem a base exata, vale o nome só quando
  todas as linhas dele são da mesma base; na dúvida, nenhuma. Com o único corrompido e não corrompido em linhas
  separadas, fica a do estado do item (em 15/12/2026, todas as linhas vinham sem corrupção).
- **`Ctrl+Alt+D`** (a janela que fecha sozinha): o preço do poe.ninja em destaque, no lugar da estimativa: a quantia na
  moeda que se lê melhor (Divine; abaixo de 0,8 Divine, a moeda de **Moeda para preços baixos**), com o ícone, o
  mini-gráfico e a variação dos 7 dias e "~N à venda". Sem os filtros e sem os anúncios: **não busca no site de
  trade**. Um clique no preço abre a página do único no poe.ninja; o **Pesquisar** busca no site (com tudo marcado, como
  sempre no `Ctrl+Alt+D`) e a janela volta a ser a de sempre, com o preço do poe.ninja numa linha em cima.
- **`Ctrl+D`** (sem fechar sozinha): a busca no site, os filtros e a edição dos números, como antes; o preço do poe.ninja
  vem numa linha em cima dos filtros, como referência (o mesmo desenho da referência do câmbio).
- **Sem o preço do poe.ninja**, o `Ctrl+Alt+D` busca no site como antes e diz por quê: "O poe.ninja não tem o preço deste
  item único" (o único não está na página, ou está só em outra base) ou "O poe.ninja não respondeu" (falha de rede, ou o
  pedido perdido no meio).
- **Item corrompido** com o preço só do não corrompido: um aviso, "O poe.ninja só tem o preço sem corrupção".
- **Único não identificado:** no `Ctrl+Alt+D`, sem busca no site, a lista "Qual único?" traz cada único possível com o
  preço do poe.ninja ao lado ("Headhunter · 118 div"); escolher um mostra o cartão dele. Se nenhum dos possíveis tem
  preço, busca no site pela base, como antes. No `Ctrl+D`, escolher continua buscando no site.
- **A rede:** um pedido por página, `https://poe.ninja/poe2/api/economy/stash/current/item/overview?league=<liga>&type=
  <UniqueWeapons…>`, só com a liga e a página; guardado na memória por 30 min, como o resto do poe.ninja. As respostas
  são grandes (as armaduras tinham ~600 KB em 15/12/2026); do que vem, o app guarda só o nome, a base, o preço, a
  variação, os anúncios, a corrupção e o id da página. A cotação segue a do câmbio: se o poe.ninja mandar em Exalted, o
  `rates.divine` converte.
- **Onde está:** a rede em `gde-net/src/trade.rs` (`ninja_uniques`, `parse_ninja_uniques`); a regra em
  `gde-core/src/price/check.rs` (`ninja_unique_kind`, `unique_line`, `unique_ref`); a sequência em `gde-ui/src/price.rs`
  (`ask_uniques`, `settle_uniques`); o desenho em `gde-ui/src/overlays/price.rs` (`quick`, `ninja_card`, `ninja_line`).
- **Conferido** pelos testes e pelas capturas do exemplo `preco` (`unico-ninja`, `unico-ninja-travada`,
  `unico-nao-identificado`, `unico-escolhido`), com o endereço e o formato lidos do poe.ninja de verdade em 15/12/2026.
  **Nada usado no jogo.**

## Quantidade de prefixos e de sufixos

Desde 28/12/2026, a pedido do mantenedor: "na busca `Ctrl+D` e `Ctrl+Alt+D`, a opção de quantidade de sufixos e
prefixos do item na hora de buscar".

- **O que aparece:** dois chips no fim da grade dos números do item, **Prefixos** e **Sufixos**, cada um com mínimo e
  máximo. Os dois vêm com o número do item ("3 – 3", "1 – 1"). No `Ctrl+Alt+D` vêm **marcados**, com o resto do "tudo
  marcado" (pedido do mantenedor, 28/12/2026, depois de a primeira versão sair com eles desligados nas duas janelas): a
  primeira busca já pede anúncios com a mesma quantidade do item. No `Ctrl+D` vêm **desligados**, e marcar a caixinha
  pede a mesma coisa. A roda, o − e o +, o botão direito e (no `Ctrl+D`) o clique para digitar mudam os números, como
  nos outros chips. Na tábua em que o plano escolhe o que sai marcado, ficam desligados também no `Ctrl+Alt+D`.
- **Quando aparecem:** em item mágico ou raro com o lado de algum modificador conhecido (o cabeçalho do `Ctrl+Alt+C`).
  Não aparecem em único, gema, waystone, item normal, item não identificado nem com o texto básico
  (`AffixCount::known`, `PricePlan::counts_affixes`, `check::num_chips`). Um lado vazio não tira o chip: o item com 0
  prefixos mostra "0 – 0".
- **Como vai ao site:** pelos pseudo-mods `pseudo.pseudo_number_of_prefix_mods` ("# Prefix Modifiers") e
  `pseudo.pseudo_number_of_suffix_mods` ("# Suffix Modifiers"), na lista de modificadores da busca
  (`affix_count`, em `gde-core/src/price/mod.rs`).
  - Com mínimo de 1 ou mais: `{ "min": 2, "max": 2 }` no grupo de sempre.
  - **Sem mínimo, ou com mínimo 0**: o máximo vai ao contrário, num grupo "não" do site. "No máximo 1" vira "não ter 2
    ou mais"; "nenhum" (0 – 0) vira "não ter 1 ou mais". O motivo: para o site, o item **sem nenhum** prefixo não tem o
    pseudo-mod, e pedir "máximo 0" na lista de sempre devolve 0 anúncios.
  - Número quebrado: o mínimo sobe e o máximo desce para o inteiro.
- **O que o site conta:** profanado, trincado e refinado entram na contagem, como no Guia (o cabeçalho
  `{ Desecrated Prefix Modifier … }` conta como prefixo).
- **Conferido** em 28/12/2026 com buscas de verdade no site (peitorais raros, liga Conquerors of Wraeclast): "3 – 3"
  de prefixos com "1 – 1" de sufixos devolveu só anúncios com 3 e 1; "máximo 0" de prefixos na lista de sempre devolveu
  0 anúncios, e o grupo "não" devolveu 45, os que foram olhados sem prefixo nenhum; "não ter 2 ou mais" devolveu
  anúncios com 1 prefixo. Pelos testes e pela captura `raro-afixos` do exemplo `preco`. **Nada usado no jogo.**
- **Não feito:** as vagas vazias ("# Empty Prefix Modifiers"), que dependem do limite da base; o modificador profanado
  ainda não revelado, que o site conta à parte ("# Unrevealed Prefix Modifiers") e não foi visto num item copiado.

## Mods marcados por padrão

Depende do atalho (decisão do mantenedor, 03/12/2026; as teclas trocaram de lugar em 09/12/2026):

- **Ctrl+Alt+D** (`priceCheck`, a janela que fecha sozinha): **tudo o que a janela mostra vem marcado**, ou seja, pseudo-mods,
  propriedades e modificadores (`PricePlan::select_all`). Só os **Ocultos** ficam desmarcados: os mods que já entraram
  na soma de um pseudo-mod (marcá-los repetiria a mesma exigência) e os mods do waystone. A **quantidade de prefixos e
  de sufixos** vem marcada junto, com o número do item (desde 28/12/2026), onde a janela mostra os dois chips. Os
  outros filtros (raridade, nível do item, qualidade, encaixes, corrompido) seguem a regra de baixo. Quando tudo
  marcado passa do que o site aceita sem login, o Guia desmarca o que menos muda o resultado e diz quantos filtros
  desmarcou (desde 31/12/2026; ver "O limite do site para a busca sem login").
- **Ctrl+D** (`priceLocked`, sem fechar sozinha): a escolha de sempre, descrita abaixo.

A escolha do Ctrl+D segue o modelo do Exiled Exchange 2, com a mesma regra da 0.6.0: **nenhum modificador vem marcado.**
Vêm marcados só:

- os **pseudo-mods**: resistência elemental total, resistência a caos total e vida máxima total, somados dos mods do item. Os
  mods que entraram na soma vão para **Ocultos**;
- a **defesa**, quando o item tem um tipo só (armadura, evasão ou escudo de energia). Híbrido: o jogador escolhe;
- o **DPS elemental**, quando é pelo menos 15% do DPS total, e o **DPS físico**, quando é pelo menos 67%;
- o **anoint** (a linha `Allocates X`), que vira filtro com opção;
- em **waystones**: o tier (mínimo = máximo) e as propriedades `Item Rarity` e `Monster Rarity`. As outras (`Pack Size`,
  `Monster Effectiveness`, `Waystone Drop Chance`, `Revives Available`) vêm desmarcadas, e os mods do waystone ficam
  escondidos;
- em **únicos**: sem pseudo-mods. Com até 3 mods à vista, todos marcados;
- em item **Normal**, a raridade exata e a **base** (desde 09/12/2026, ideia do `upstream`): o item Normal tem só a linha do
  nome, que é a própria base; sem o "Superior" (e o "Exceptional", que vem do `upstream` e não foi conferido no jogo)
  da frente. Antes a busca caía na categoria e achava anúncios de qualquer base.

### A tábua (tablet)

Desde 28/12/2026 (regras do último commit MIT do `upstream`, `tablet-mods.ts` e `create-stat-filters.ts`; em
`gde-core/src/price/tablet.rs`), a tábua **mágica e a rara** têm regra própria. A única não muda (nome e base, como todo
único), e a normal já era procurada pela base.

- **A busca é pela base** (`Ritual Tablet`, `Overseer Tablet`…), tirada do nome do item, com a raridade "Qualquer
  Não-Único" ligada, para a única da mesma base não entrar.
- **As utilizações** (`10 uses remaining`) viram um filtro próprio, marcado, com o número do item como mínimo
  (`pseudo.pseudo_number_of_uses_remaining`). O implícito ("Adds Ritual Altars to a Map") aparece **desmarcado e sem
  valor**: toda tábua daquela base o tem.
- **Só o que mais pesa no preço sai marcado, até três modificadores** (`MAX_MODS`). Cada base tem uma lista de
  modificadores "fortes", em ordem, e uma de reserva; os fortes do item entram na ordem da lista até três, e a reserva
  só entra quando o item não tem nenhum forte. As listas são opinião do `upstream`, com os preços de 22/12/2026; quando
  a liga mudar, troca-se a tabela `WORTH`. Item sem nenhum modificador da lista: nada marcado, e o jogador escolhe. Uma
  frase no alto da janela diz que a escolha é essa.
- **Vale nos dois atalhos.** O Ctrl+Alt+D não marca tudo na tábua (`PricePlan::own_choice`): marcar os três ou quatro
  modificadores de uma tábua rara quase nunca acha anúncio.
- **O valor vai como está no item**, só com o mínimo, sem a Folga dos filtros e sem máximo. Um "28% reduced" do item
  vai ao site como "no máximo −28" no filtro "increased", como em qualquer linha invertida.
- **O id de cada linha vem da tabela do app**, antes da lista do site (`tablet::match_line`). A lista do site escreve
  várias linhas de tábua só no singular ou com o "1" escrito, e quatro delas (Shrines, Strongboxes, Essences, Azmeri
  Spirits) têm **dois ids com o mesmo texto**, um que só rola no Overseer Tablet e outro das demais: a tabela diz qual
  vale para a base. Sem a cópia avançada (Ctrl+Alt+C) o item não diz se a linha é prefixo ou sufixo, e no Overseer
  Tablet, onde essas linhas rolam dos dois lados, vale a do sufixo.
- **Na lista de anúncios**, a coluna do nível do item dá lugar às **utilizações** de cada anúncio, lidas do implícito
  dele ("…\n10 uses remaining"); o anúncio que não trouxer o número fica com a célula vazia. Quem decide é o plano
  (`PricePlan::level_col`), não a janela.

**Diferenças do `upstream`:** lá a regra dos fortes só vale para a rara (aqui, também para a mágica), e o item sem nenhum
modificador da lista sai com todos marcados (aqui, com nenhum).

O mínimo de cada filtro fica abaixo do valor do item, pela **Folga dos filtros** (Configurações → Preço; 10% de fábrica, de 0 a
30%). Com a faixa do tier conhecida, desce uma fração da faixa, sem passar do mínimo do tier.

## O limite do site para a busca sem login

Desde 31/12/2026, pelo relato do mantenedor: o `Ctrl+Alt+D` numa lança rara com 3 prefixos e 3 sufixos fazia o site
responder "Query is too complex. Please reduce the amount of filters used. Logging in will increase this limit.". O
Guia busca sem login, e continua assim ([../POLITICAS_GGG.md](../POLITICAS_GGG.md)). O site dá uma nota de
complexidade a cada busca, e quem busca sem login só passa com a nota até **100**. A lança, com tudo marcado, dava 125.

- **A conta** (medida em 31/12/2026 com cerca de 50 buscas de verdade; a resposta de toda busca aceita traz a nota, no
  campo `complexity`):
  - 20 de saída;
  - 5 pelo nome e 5 pela base;
  - cada bloco de filtros do site (tipo, equipamento, requisitos, diversos, troca) com algum filtro: 5, mais 5 por
    filtro. Só a moeda do preço, sem valor, não custa;
  - cada grupo de modificadores: 5 no "e" e no "não", 10 no de contagem, mais 5 por modificador.

  O tipo de anúncio e a ordem não custam, e o filtro só com mínimo custa o mesmo que o com mínimo e máximo. Nota 100
  passou; 105 foi recusada. A conta fica em `gde-core/src/price/budget.rs` (`score`), e as buscas medidas viraram teste.
- **O "agrupar por vendedor"** (`collapse`) custa 5 ou 10 e só muda quantos anúncios do mesmo vendedor o site devolve;
  a janela já junta as linhas do mesmo vendedor. Por isso ele só vai na busca quando sobra lugar
  (`build_search_query`). É o primeiro a sair, sem aviso.
- **Ao abrir a janela** (nos dois atalhos): se o que veio marcado passa do teto, o Guia desmarca filtros até caber,
  do que menos muda o resultado para o que mais muda (`PricePlan::fit`), e uma linha debaixo dos filtros diz quantos
  desmarcou. A ordem:
  1. a quantidade de prefixos (ou de sufixos) que os modificadores marcados já garantem: com os 3 prefixos do raro
     exigidos um a um, "3 prefixos" não tira anúncio nenhum;
  2. "Espelhado: Não" e depois "Santificado: Não";
  3. as linhas que já estão em outro filtro: a do aprimoramento (a runa se troca) e a do dano ou da defesa da própria
     peça, quando o dano por segundo ou a defesa estão marcados;
  4. a quantidade de prefixos e de sufixos que sobrou;
  5. a habilidade concedida, os implícitos e os modificadores, do pior tier para o melhor;
  6. por último, os encantamentos, as propriedades e os pseudo-mods.

  Na lança do relato saem só três: as duas quantidades e o "Espelhado: Não". As 9 linhas ficam, e a busca vai com a
  nota 100.
- **Depois, com o jogador mexendo:** o Guia não desmarca mais nada sozinho. Se a escolha passar do teto, a janela diz
  quantos filtros desmarcar (no rodapé e no lugar dos anúncios), o botão Pesquisar espera, e **a busca não sai**: assim
  não gasta um pedido do limite de taxa com uma busca que o site recusaria. No `Ctrl+Alt+D`, cuja busca já saiu ao
  abrir, o aviso aparece quando o jogador marca algo a mais.
- **A prova da conta:** a cada busca aceita, o Guia compara a nota que o site devolveu com a que ele calculou. Se um
  dia não bater (o site mudou a conta), o Guia para de se guiar por ela até ser fechado: não desmarca nem segura mais
  nada, e a recusa volta a ser a do site. Fica uma linha no `debug.log`, sem nada do item.
- **Se o site recusar mesmo assim**, a janela mostra a frase do Guia ("filtros demais para quem busca sem login.
  Desmarque alguns filtros…") no lugar da frase do site, que manda fazer login, coisa que o Guia não faz.
- **Conferido** em 31/12/2026: a conta, contra as notas que o site devolveu; as buscas que o Guia monta para a lança
  do relato depois do ajuste (o site aceitou, com a nota 100, a mesma do Guia), para um waystone (70) e para uma gema
  (65), mandadas ao site de verdade; os testes do `gde-core` (a ordem do que sai, a lança) e do `gde-ui` (a janela
  abre dentro do teto, segura a busca a mais, troca a frase da recusa); as capturas `lanca-coube` e
  `lanca-filtro-a-mais` do exemplo `preco`. **Não conferido: nada dentro do jogo.** Os grupos de peso do site não
  foram medidos (a checagem de preço não usa); contam como o de contagem. O preço com valor mínimo ou máximo (que a
  janela não manda) também não.

## Do texto do item ao modificador do site

Cada linha de modificador do item vira um filtro só se o app achar o modificador dela na lista do site de trade
(`PriceData::match_line`, em `crates/gde-core/src/price/mod.rs`). O texto que o jogo copia nem sempre é o da lista do site, e
até 02/12/2026 o app só comparava o texto exato (com os números trocados por `#`). Na revisão desse dia, com a lista real do
site e todos os prefixos e sufixos do PoE2DB, ~8% das linhas não viravam filtro e 8 modificadores achavam a versão errada.
Desde então, as tentativas, da mais fiel para a menos:

1. **O texto exato**, com a versão que o site guarda para aquele tipo de item na frente:
   - **`(Local)`:** na peça de armadura (corpo, elmo, luvas, botas, escudo, broquel, foco), a defesa e o bloqueio
     (`+# to Armour`, `#% increased Evasion Rating`, `+# to maximum Energy Shield`, `#% increased Block chance`); na arma,
     tudo o que tiver versão local (`#% increased Attack Speed`, `+# to Accuracy Rating`, `Culling Strike`). Nas luvas, na
     aljava e na bijuteria, velocidade de ataque e precisão continuam globais. Antes o app sempre usava a global, e o filtro,
     marcado, não achava o item;
   - `(Charm)` no patuá, `(Flask)` no frasco, `(Jewel)` na joia, `(Gold Piles)` na tablet e no waystone;
   - **o mesmo texto com dois ids, sem marca nenhuma** (desde 31/12/2026): o site guarda `#% increased Critical Hit
     Chance` duas vezes no mesmo grupo, e só o segundo id (`stat_2375316951`) é o da arma. Com o primeiro, o global, a
     busca numa categoria de arma achava **0 anúncios**; com o da arma, 19 mil lanças (medido em 31/12/2026). O tipo do
     item escolhe, aqui e nos outros textos repetidos (a tabela `TWINS`; ver "A revisão de todos os ids", abaixo).
2. **O sentido trocado:** o jogo escreve `15% reduced Attribute Requirements` e o site só tem `#% increased Attribute
   Requirements`, com valor negativo (o "reduced Attribute Requirements" existe em 39 das 43 classes do Craft). A janela
   mostra a linha, o mínimo e o máximo como o item escreve; a busca manda com o sinal trocado: "pelo menos 31% reduced" vai
   como `max: -31`.
3. **Os números que o site escreve no texto:** `#% chance for Skills to retain 40% of Glory on use`, `... within 2m`,
   `... at least 10 Combo`, e o `for 60 seconds` do Headhunter. O app tenta deixar os números do item no lugar, dos que deixam
   menos para os que deixam mais; o que fica no texto não vira filtro.
4. **Qualquer qualificador**, se der um id só.
5. **O texto "dobrado"**, se der um id só: plural e singular (`0.1 metres` × `# metre`, `Charm Slots` × `Charm Slot`,
   `10 uses remaining` × `# use remaining`), `2 additional bolts` × `an additional bolt`, `additional` × `added` (o cetro:
   `Allies in your Presence deal # to # added Attack Fire Damage`).
6. **A outra frase do jogo** para o mesmo modificador, da tabela `assets/data/textos-do-trade.tsv` (ver abaixo).

Cada grupo do site (explícito, profanado, runa…) passa por todas as tentativas antes do seguinte: o `Recover #% of maximum
Mana on Kill` profanado, que o site só tem como `… (Jewel)`, caía no explícito de mesmo texto.

**A faixa de cada número** (`45(40-49)`) sai do texto antes da procura e vira o mínimo e o máximo da rolagem. Quando ela vai
de um valor negativo a um positivo num modificador que o jogo escreve com sinal, o máximo vem com o `+`: `+20(-40-+40)% to
Fire Resistance`, do Ventor's Gamble. Até a 0.9.27 o leitor não entendia esse `+`, e a linha ia inteira procurar o modificador
no site: não achava, e ficava só na contagem das não reconhecidas. Na faixa que passa pelo zero, com ou sem o `+`, a qualidade
da rolagem é a distância do mínimo.

E ainda: o número com melhoria (`+4(3)`) entra com o valor de agora; a frase do site com quebra de linha (`Adds Ritual Altars
to a Map` + `# use remaining`, da tablet) junta as linhas do item num filtro só, até quatro (fora da tablet, as linhas juntas
vêm antes da linha sozinha); a relíquia procura no grupo `sanctum` do site; e o `Allocates Incendiary()` da Megalomaniac (cabeçalho `{ Enhancement }`) acha o explícito `Allocates Incendiary`.

**Cliente em português:** antes de tudo isso, o item é traduzido para o inglês pela lista do site em português. O que ela não
tem (os `reduzidos`, que o site só escreve como `aumentado`) vem da frase oficial do PoE2DB, `assets/data/modificadores.tsv`, e,
por último, da tabela `textos-do-trade.tsv`. O sinal decide o sentido: `+12% de vida máxima` não é o `#% less maximum Life` que
o site escreve `-#% de vida máxima`. A frase de várias linhas é traduzida inteira, porque os dois idiomas a quebram em lugares
diferentes.

### A revisão de todos os ids (01/01/2027)

A lista do site (9.682 entradas, 222 delas as habilidades) foi comparada com duas fontes que não dependem uma da outra: os
ids de cada modificador no PoB2 0.28.1 e as frases e regras do Exiled Exchange 2 (de 31/12/2026). Onde as duas não bastavam, a
quantidade de anúncios no site decidiu: com o id errado a busca não dá erro, ela só não acha nada. Nenhum id escrito no código
ou nos dados sumiu do site. O que estava errado ou faltando:

- **O mesmo texto com dois ou três ids.** O app usava sempre o primeiro. Quem decide agora é o item (`TWINS`, em
  `price/wording.rs`): o crítico da própria arma, o `#% more Spell Damage` da varinha e do foco (o primeiro id é o do cajado), o
  `#% more Spell Fire Damage` do cajado, a proteção rúnica (`Runic Ward`) da peça de armadura e a do resto, o `#% increased
  Spirit` fora do cetro, a runa de espírito na armadura, o ganho de experiência fora de tablets e waystones, o `Dazes on Hit`
  da arma única, as habilidades-chave da joia única e alguns únicos. O `# to all Attributes` fica com o primeiro id também na
  arma, ao contrário do que diz o Exiled Exchange 2: 21.399 anúncios contra 838. O mesmo com o `random non-damaging
  Shrine buff`: 13.097 contra nenhum.
- **A frase do jogo que o site guarda de outro jeito** (`Minions Revive 10% slower` × `Minions Revive #% faster`, `Always
  Poison on Hit` = 100% de `#% chance to Poison on Hit`, `Lose` × `Recover`): a tabela `textos-do-trade.tsv`, com o sentido, o
  valor e a frase em português; cerca de 400 frases passaram a ser reconhecidas. O valor segue o texto do **site** (medido:
  `#% less` e `-# second` são positivos). Com outra quantidade de números nas duas frases, o filtro vai sem valor.
- **A habilidade que o item concede** (`Grants Skill: Level 18 Chaos Bolt`): o grupo `skill` do site não era consultado. Ela
  aparece como filtro, desmarcada no `Ctrl+D`.
- **Uma frase em português para dois modificadores:** o roubo de vida e de mana da própria arma e o do personagem. A tradução
  só traz um deles, e o tipo do item escolhe (`SAME_IN_PT`). Sete pares de passivas (`Atribui Ruína` é Ruin e Ruination) não
  têm como ser separados.
- **As runas** (`augments.json`): a fonte manda em cada efeito os números de todos os efeitos da runa, e alguns por minuto ou
  com o sinal contrário ao do site. 50 efeitos de 39 runas estavam errados nos dados; na janela, que mostra um efeito por runa,
  12 (as Rebirth Runes, de 0,35 a 0,5% de vida por segundo, pediam de 21 a 30%). Faltavam o Bat Idol e a Lesser Charging Rune.
  Com dois números (`Adds 19 to 29`), o filtro pede a média, como nas linhas do item. E a lista do editor parava na 60ª runa,
  herança do app em Electron, que tinha busca por texto: até 34 por peça não tinham como ser escolhidas.

**O que a revisão não olhou, e a conferência depois dela (01/01/2027):** ela passou as frases direto pelo buscador de ids, sem a
faixa que o `Ctrl+Alt+C` traz, e por isso não viu a do Ventor's Gamble. Na conferência, o item inteiro foi montado como o jogo o
copia e passou pela leitura e pela busca, com e sem a faixa, no código de antes da revisão, no da 0.9.27 e no de agora: 5.198
modificadores diferentes do PoB2 0.28.1, as linhas dos itens únicos e as 4.856 frases com número da lista do site em português. A
revisão não perdeu nenhum; a faixa com o `+` já falhava antes dela (Ventor's Gamble, Glimpse of Chaos, Adonia's Ego e Hateforge), e agora
nenhum muda de filtro por causa da faixa. Os formatos de faixa do jogo foram montados a partir dos itens copiados que existem.

Para repetir: `cargo run -p gde-importar -- textos-do-trade <pasta do Exiled Exchange 2>` e `… augments <pasta>`.

**O que continua sem filtro**, porque o site não tem a frase: a habilidade sem nível (`Grants Skill: Parry`, que todo escudo
daquele tipo tem), o `You can only Socket` das joias de esmeralda e de safira e o `Wind Skills…` de um chão que não seja o
incendiado (o site guarda os três números num texto só, e não se sabe como), e modificadores que o PoB2 ainda lista e o jogo
não dá mais; e, nos itens de teste, o texto da runa `Forged by the Passion of Aldur`. O `When stealing …` acha o modificador,
sem dizer de qual monstro. Conferido com a lista do site de 01/01/2027: das linhas do PoB2 que dizem de que item são, todas as
que o site tem acham o id certo; e, de ponta a ponta, o id e o sentido do valor batem com os do Exiled Exchange 2 em 97% das
frases, nos dois idiomas (a diferença é do teste, que põe toda frase num anel). **Foram feitas buscas de verdade só para decidir
entre ids**, não com um item do jogo.

## A rede

- **Uma busca por aperto.** Busca de itens: a busca e, em seguida, as duas páginas de anúncios ao mesmo tempo; junto, o câmbio
  de moedas do poe.ninja, se ainda não há. Câmbio: a busca no mercado de câmbio e a referência do poe.ninja. Único: os únicos
  do poe.ninja da página dele (no `Ctrl+Alt+D`, no lugar da busca; ver "Único: o preço do poe.ninja"). Mexer num filtro
  **não busca**: só o botão Pesquisar (a exceção é escolher o único em "Qual único?"). Resposta de uma busca velha é jogada
  fora. Os pedidos saem do processo do app, nunca do processo dos overlays.
- **Hosts:** `www.pathofexile.com`, `br.pathofexile.com` (só as listas, para o cliente em português) e `poe.ninja`. A lista é
  fechada no código, e redirecionamento não é seguido. `User-Agent`: `GuiaDoExilado/<versão>`. Sem cookies e sem login.
- **Limites de taxa:** três famílias (busca, anúncios, câmbio), e em cada uma **cada regra do servidor tem a própria lista de
  pedidos**, como o RateLimiter do Exiled Exchange 2. No app em Electron, antes da correção, uma lista única fazia os pedidos
  que o servidor já contava na janela de 6 h parecerem "de agora" e bloqueava por minutos ("Aguarde 171 s"); a correção veio
  para o Rust.
  - Limites iniciais (o servidor corrige na primeira resposta): busca 5 em 10 s e 15 em 60 s; anúncios 12 em 4 s e 16 em
    12 s; câmbio 5 em 15 s e 10 em 90 s.
  - A cada resposta, os cabeçalhos `X-Rate-Limit-*` ajustam os limites e a contagem, com **1 s de folga** em cada regra. Um
    `restricted` bloqueia por aquele tanto; um 429 bloqueia pelo `Retry-After` (10 s, sem ele).
  - Espera de até **1,5 s**: o pedido espera em silêncio. Mais que isso: o pedido não sai, e a janela diz "Aguarde N s para
    pesquisar de novo".
- **Cache em memória:** busca, anúncios e câmbio por 5 min; ligas e poe.ninja por 30 min; as listas do site por 12 h. No
  máximo 300 respostas; passou disso, sai a mais antiga.
- **Listas do site em disco:** `~/.config/guia-do-exilado/price-data/trade-data-en.json` e `trade-data-pt.json`, por 12 h, no
  **mesmo formato do app em Electron** (os dois dividem a pasta). Gravadas por arquivo temporário e troca, e baixadas uma vez
  só, mesmo com dois pedidos juntos.
- **Aquecimento:** 4 s depois de abrir, com a checagem ligada, o Guia baixa as listas do site, a lista de ligas e o câmbio de
  moedas do poe.ninja. Com os nomes do jogo em português, também as listas do `br.pathofexile.com`. Falha aqui não importa: a
  primeira checagem tenta de novo.
- **Liga:** a de Configurações → Preço. "Automática" usa a sugerida: a corrente, pelo poe.ninja; sem ele, a primeira que não
  é Standard nem Hardcore.
- **Velocidade:** na 0.6.0, com tudo quente, a busca e os anúncios levavam ~0,6 s. **No Rust não foi medido.**
- **Registro:** o `debug.log` recebe o caminho de cada pedido (sem a consulta), o tempo e o código de resposta, e quando a
  janela abre e fecha. Nunca o texto do item.

## Tamanho dos overlays

- **Na 0.6.0 (Electron):** o 100% passou a ser o que antes era 80% (`BASE_SCALE` 0,8 em `main.cjs`). A config versão 8
  converte a escala antiga ÷ 0,8.
- **No Rust:** o `BASE_SCALE` é **0,90** (`crates/gde-core/src/overlay.rs`), decisão de 01/12/2026, depois de ver o HUD
  dentro do jogo num 1440p. Por isso a janela de preço tem 518 px em 1080p, e não 460. A migração da versão 8 continua com o
  0,8, porque converte o que o app em Electron gravou. Os dois apps leem o mesmo `hud.scale` e mostram tamanhos diferentes.

## Outras diferenças da 0.6.0

- O tier do waystone também é lido do nome da base (`Waystone (Tier 15)`): o waystone de hoje não tem mais a linha
  `Waystone Tier:`, e a 0.6.0 só olhava essa linha.
- `Item Class: Tablet`, no singular, é reconhecida. Na 0.6.0 só existia o plural, e a tablet caía em "Tipo de item ainda sem
  suporte".

## Onde está no código

| Parte | Arquivo |
| --- | --- |
| Os atalhos, o padrão, quando ficam no ar | `crates/gde-core/src/hotkeys.rs`, `crates/gde-core/src/config.rs` (`Hotkeys`, `Price`) |
| O aperto, a cópia e a leitura | `crates/gde-ui/src/ingame.rs` (`price_check`), `crates/gde-ui/src/app/trade.rs` (`price_key`, `price_tick`) |
| A tecla ao jogo, a área de transferência, o modificador segurado | `crates/gde-platform/src/linux/keyboard.rs` e `windows/keyboard.rs`, `clipboard.rs`, `linux/mod.rs` e `windows/mod.rs` |
| Do item à busca: filtros, pseudo-mods, corpo da busca | `crates/gde-core/src/price/mod.rs` (porte de `price-build.ts` e `price-data.service.ts`) |
| O limite do site para a busca sem login: a nota da busca e o que sai para ela caber | `crates/gde-core/src/price/budget.rs` |
| A tábua: a base, as utilizações, o id de cada linha e o que sai marcado | `crates/gde-core/src/price/tablet.rs` (os dados, em `assets/data/tablets.json`; os testes com a lista do site, em `crates/gde-core/tests/busca_de_tabua.rs`) |
| O resultado: linhas, câmbio, poe.ninja, estimativa, quando a janela some | `crates/gde-core/src/price/check.rs` (porte de `price.service.ts`, `price-check.component.ts` e do `priceTick()`) |
| A prévia do anúncio | `crates/gde-core/src/price/tip.rs` (porte de `price-tip.ts`) |
| A sequência: o que pedir, em que ordem | `crates/gde-ui/src/price.rs` |
| O desenho da janela e da prévia | `crates/gde-ui/src/overlays/price.rs` |
| Digitar o número: o campo, as teclas | `crates/gde-ui/src/price.rs` (`Typing`), `overlays/price.rs` (`TypeKey`, `typing_cell`), `overlays/stage.rs` (`Step::Keyboard`, Wayland), `crates/gde-platform/src/windows/hotkeys.rs` (`typing_keys`, Windows) |
| Posição e tamanho | `crates/gde-core/src/overlay.rs` |
| Rede, limites, cache e listas em disco | `crates/gde-net/src/trade.rs`, `gate.rs`, `http.rs` (porte de `electron/trade.cjs`) |
| Configurações → Preço | `crates/gde-ui/src/screens/settings/price.rs` |
| Textos | `assets/i18n/pt-BR.lang` e `en.lang` (`price.*`, `set.price.*`), `assets/i18n/app/preco.*.lang` e `rede.*.lang` |

## Pontos conhecidos

Os achados na revisão dos documentos (02/12/2026) foram corrigidos no mesmo dia:

- A ajuda do "Sem fechar sozinho" dizia "Feche com Esc, × ou clicando fora", o texto da 0.6.0. Agora diz o que o app em Rust
  faz: fecha pelo × ou apertando o mesmo atalho de novo.
- A ajuda de **Moeda para preços baixos** dizia "menores que 1 Divine"; o corte no código é 0,8 Divine, e é o que ela diz agora.
- Uma resposta inesperada do site aparecia como "Resposta inesperada do site ({code})", sem o número, na janela de preço e
  na lista de ligas das Configurações. As duas agora usam `crates/gde-ui/src/net_text.rs`, como o resto do app.
- No modo atalho do sistema, a cópia supunha o Ctrl segurado (ver "Os atalhos").

## Testado e o que falta testar

**Na 0.5.3 (Electron), num EXE de teste, sem o jogo:** buscas reais de anel, amuleto, waystone, único, gema e moeda, com
capturas.

**No app em Rust, sem o jogo:** testes automáticos com um site de mentira (o fluxo inteiro, limite com espera, câmbio,
resposta velha, filtros, runas, retrato que atravessa até o processo dos overlays, cliques, altura que não passa da tela).
`cargo run -p gde-ui --example preco -- <pasta>` desenha a janela e a prévia em PNG. A sonda de rede
(`cargo run -p gde-net --example sonda_rede`) pede ao site de trade só a lista de ligas; busca, anúncios e câmbio nunca
saíram para o site de verdade.

**Falta testar no jogo** (a lista geral está em [../TESTES_PENDENTES.md](../TESTES_PENDENTES.md)):

- [ ] `Ctrl+Alt+D` e `Ctrl+D` (ou `--acao priceCheck` / `priceLocked`) num raro, numa moeda, numa gema, num único e num
      waystone. O resultado bate com o da 0.6.0? Apareceu 429 ou 403? A 0.6.0 usava a rede do Chromium, com o `User-Agent` do
      navegador mais o nome do app; o Rust manda só `GuiaDoExilado/<versão>`.
- [ ] O preço do poe.ninja num único (15/12/2026): o `Ctrl+Alt+D` mostra o cartão sem buscar no site, e o valor bate
      com a página do único no poe.ninja? O `Ctrl+D` busca com a linha do poe.ninja em cima? Um único numa base
      `Runeforged`, um corrompido e um não identificado.
- [ ] O mesmo com o cliente do jogo em português.
- [ ] Modo atalho do sistema: o `Ctrl+Alt+D` registrado no COSMIC. Apertar e soltar depressa: a cópia ainda sai? (Desde
      02/12/2026 o Guia pergunta ao XWayland se o Ctrl ainda está segurado e, se não estiver, aperta o `Ctrl+Alt+C` inteiro.)
      E com outra tecla no desktop (F11, por exemplo)? O desktop fica com o `Ctrl+D` também fora do jogo (no navegador, no
      terminal)?
- [ ] Modo evdev: o jogo também recebe o `Ctrl+D`. Ele faz alguma coisa no jogo?
- [ ] A soltura das teclas do atalho pelo teclado virtual tem efeito? No Linux cada teclado guarda o próprio estado de teclas,
      e a tecla foi apertada no teclado de verdade.
- [ ] A posição ao lado do painel do jogo, em 1080p e 1440p.
- [ ] Clique, roda, − e +, botão direito, as listas, o "Trade ↗" (e a janela fechando quando o navegador toma a frente), a
      referência do poe.ninja.
- [ ] Clicar na janela não tira o foco do jogo. Se tirar, ela se fecha sozinha.
- [ ] Digitar no `Ctrl+D` (desde 06/12/2026): clicar num mínimo, digitar `50`, Enter; o Esc; clicar em outro número e
      no Pesquisar com o campo aberto. No **Windows**: com o campo aberto, os números e o Backspace não chegam ao jogo, e
      voltam a chegar logo depois do Enter ou do Esc? O personagem não anda nem abre nada enquanto se digita? No
      **Linux (COSMIC)**: a janela pega o teclado ao abrir o campo e o devolve ao jogo no Enter, sem a janela de preço
      fechar no caminho (o app tolera 900 ms sem o jogo em foco)?
- [ ] A prévia ao passar o mouse no olho.
- [ ] Fechar ao afastar o mouse, e o Ctrl segurado mantendo aberta.
- [ ] Em fullscreen sem bordas: o aviso, e fechar pelo atalho.
- [ ] Marcar um filtro de defesa local (`+# to Armour` num peitoral), de velocidade de ataque numa arma e um `reduced`
      (`reduced Attribute Requirements`) e pesquisar: o site acha itens? O "Trade ↗" abre a busca com os filtros certos?

## Limitações

- O texto do item é lido em inglês; o do cliente em português é traduzido antes. Nenhum item copiado de um cliente em
  português foi testado no app em Rust (ver [../LIMITACOES.md](../LIMITACOES.md)).
- O nome, a base, a categoria, os modificadores e a prévia aparecem em inglês na janela, mesmo com o jogo em português.
- Sem login e sem ligas privadas. Sem login, o site limita quantos filtros uma busca pode ter: o Guia faz a busca
  caber e avisa quando o jogador marca mais do que cabe (ver "O limite do site para a busca sem login").
- Sem previsão de preço de raro por terceiros (o poeprices.info não suporta PoE 2 e receberia o texto do item): a
  estimativa é local.
- O anoint vira filtro, mas o formato da linha `Allocates X` ainda não foi conferido no jogo (desde a 0.5.3).
- Digitar números só no `Ctrl+D`, e não no X11 (GNOME). Sem busca por texto no editor de runas.
- Sem histórico das buscas.
