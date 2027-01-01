# Privacy policy / Política de privacidade

[English](#english) · [Português](#português)

## English

This program will not transfer any information to other networked systems unless specifically requested by the user or
the person installing or operating it. It has no telemetry, no account, no login and no cookies. Every request carries
the same `User-Agent`, with only the app's name and version (`GuiaDoExilado/<version>`).

### What happens on its own

Two things, both can be turned off:

1. **Update check** (Settings → Version; on by default): 8 seconds after start and then every 6 hours, the app reads the
   latest release of this repository from the GitHub API. Nothing is downloaded until you click **Update now**, and only the
   AppImage updates itself; the `.deb`, `.rpm` and loose binary only tell you there is a new version.
2. **Price check warm-up** (Settings → Price check; on by default): 4 seconds after start, the app downloads the trade site's
   public data lists (modifiers, items, currencies), the league list and the current currency prices from poe.ninja, so
   the first price check is fast. If the game names are in Portuguese, it also downloads the Portuguese lists from
   `br.pathofexile.com`. The lists are kept for 12 hours in `~/.config/guia-do-exilado/price-data/`. No item and no
   personal data is sent.

### What happens when you ask

- **Price check** (your key; Settings → Price check): the item's **search filters** (base type, rarity, modifier ids and their
  ranges, item level, quality) are sent to the GGG trade website, and prices are read from poe.ninja. One search per key
  press; changing a filter does not search, only the Search button does. The site's rate limits are respected: if the
  wait would be longer than 1.5 seconds, the app tells you instead of queueing. For a **unique item**, the app reads that
  kind of unique (weapons, armour, accessories…) from poe.ninja, sending only the league and the kind; with the auto-closing
  key (Ctrl+Alt+D) that price is the answer, and nothing goes to the trade site unless you press Search.
- **Maps → My criteria → Search on trade site** (a click): the search criteria (the ids of the waystone modifiers to avoid
  or want, the property minimums, the league and the listing type) are sent to the GGG trade website, which answers with a
  search id; the app then opens that search page in your browser. One search per click, with the same rate limits as the
  price check.
- **My build → Find upgrades** (the Search upgrades button): the search criteria (the slot's item category, the ids of the
  modifiers your build gains the most from, the maximum price, and, with "Only what the build can use", your build's
  Strength, Dexterity, Intelligence and level as requirement limits) go to the GGG trade website; then up to 5 pages of
  10 listings are read, waiting whenever the site asks. **Buy for <price>** makes no request: it opens in your browser
  the trade site's page for that listing, with the search written into the address (the same search, plus the seller's
  account name, the base type, the price and the item level of that listing, all of which the site itself sent). Your
  build itself, your account and the item texts are not sent; the listings are compared with your build by PoB2, on this
  computer.
- **Economy tab**: opening it, filtering and the Refresh button read the league list (trade site and poe.ninja) and prices
  from poe.ninja.
- **Craft tab**: the first time it opens, it reads current prices from poe.ninja and, if no league was chosen in
  Settings → Price, the league list (trade site and poe.ninja). It reads the prices again when they are more than 30
  minutes old, only with the tab open and the window on screen (hidden in the tray, never). The **Planner** subtab makes
  no request of its own: it uses those same prices, and the item you paste stays on this computer.
- **Settings → Price check**: opening it reads the league list.
- **My build tab** (and **Follow** in the Builds tab): following a build **by link** makes one request, when you click
  Follow, to the site in the link (pobb.in, poe.ninja, poe2db, pastebin, rentry or maxroll), to read the PoB2 code behind
  it. A Maxroll planner is read from `planners.maxroll.gg` (one request); a Maxroll guide takes two (the guide's page, to
  find its planner, then the planner). **Refresh**, only on a Maxroll build, repeats that when you click it. Only the
  address you pasted (or the build's own link) goes, with no login and no cookie. Picking a build from the PoB2 folder
  or pasting the code (or the XML) makes no request at all.

The item text itself, your account name, the game log and any personal data are **never** sent by these requests (the
only account name that goes is a seller's, in the address that Buy for <price> opens, taken from the site's own listing).

### The only hosts the app talks to

`www.pathofexile.com` and `br.pathofexile.com` (trade site), `poe.ninja` (prices), for the updater only,
`api.github.com`, `github.com`, `release-assets.githubusercontent.com` and `objects.githubusercontent.com`, and, only to
import a build by link (My build), `pobb.in`, `poe.ninja`, `poe2db.tw`, `pastebin.com`, `rentry.co`, `maxroll.gg` and
`planners.maxroll.gg`. The
list is closed in the code: any other address is refused, and redirects are not followed (the updater checks each hop
against its list; the build import follows at most three, only within the same site). Item icons and pictures are bundled with the app; nothing is requested for them.

### Links

Links open in your browser **only when you click them**: the wiki, poe2db, the trade site, poe.ninja, the links inside
the guides and builds, and the project's GitHub page (Help → "Project on GitHub"). **Craft of Exile** receives the
copied item's text in the address (that is how the site imports the item), so clicking it sends that text to
craftofexile.com.

### On your computer

The app reads the game's `Client.txt` log, which window is in the foreground, and the clipboard — only right after you copy
something with the game in the foreground, or when you click **Paste** (or press Ctrl+V) in the Craft tab (Bench or
Planner) or in the My build tab, with
the Guia window in the foreground: one read per click or key. In the optional keyboard-reading mode (evdev), it filters keys on the spot,
reacts only to the shortcuts you configured, only with the game in the foreground, and never writes any key anywhere. It
does not read game memory, inject code or capture the screen. See [SEGURANCA.md](SEGURANCA.md).

When you open the My build tab, the app looks for Path of Building 2 on this computer and reads only two things from
it: the start of its `manifest.xml` (the version) and the builds (`.xml`) in its `Builds` folder. It never opens PoB2's
`Settings.xml`, which holds your login to the game's site, nor any other file of it, and it changes nothing there. If
you type a folder in the **PoB2 folder** field, the same applies to that folder: the app checks that it has PoB2's
`Launch.lua` and reads only the version and the builds.

The engine that compares items with your build (the card over the game and the Compare and Find upgrades subtabs) runs PoB2's own code in a separate process of
the app. That code can read only PoB2's program files (its `.lua` and data files), never anything inside `userdata/` nor
`Settings.xml`, and it cannot write, delete or rename files, run programs or use the network.

**My build** keeps up to five imported builds in the `follow` folder inside the app's data folder (one `.json` each),
with the level and the skipped stages you chose. For a build you pasted (or brought by a PoB2 code link), the code's own
XML is kept next to it (`<id>.xml`), so that PoB2 can do the math with it; both go away when you delete the build. A build picked from the PoB2 folder is read again from its `.xml` when
you open the My build tab or the card, if the file changed; nothing is written in PoB2's folder. When you follow (or
refresh) a Maxroll build, the app also reads `Data/Gems.lua` from PoB2's program folder, only to name the gems (the
planner carries just each gem's code).

## Português

O programa não envia dados a lugar nenhum, a não ser quando o usuário pede. Não tem telemetria, conta, login nem cookies.
Todo pedido leva o mesmo `User-Agent`, só com o nome e a versão do app (`GuiaDoExilado/<versão>`).

### O que acontece sozinho

Duas coisas, e as duas podem ser desligadas:

1. **Checagem de atualização** (Configurações → Sobre; ligada de fábrica): 8 segundos depois de abrir e depois a cada 6
   horas, o app lê a última Release deste repositório na API do GitHub. Nada é baixado sem o clique em **Atualizar agora**, e só o
   AppImage se atualiza sozinho; o `.deb`, o `.rpm` e o binário solto só avisam que há versão nova.
2. **Aquecimento da checagem de preço** (Configurações → Preço; ligada de fábrica): 4 segundos depois de abrir, o app baixa
   as listas públicas do site de trade (modificadores, itens, moedas), a lista de ligas e os preços atuais das moedas no
   poe.ninja, para a primeira checagem ser rápida. Com os nomes do jogo em português, baixa também as listas em português do
   `br.pathofexile.com`. As listas ficam guardadas por 12 horas em `~/.config/guia-do-exilado/price-data/`. Nenhum item e
   nenhum dado pessoal é enviado.

### O que acontece quando você pede

- **Checagem de preço** (a sua tecla; Configurações → Preço): os **filtros de busca do item** (base, raridade, ids dos
  modificadores e seus valores, nível do item, qualidade) vão para o site de trade da GGG, e os preços são lidos do
  poe.ninja. Uma busca por aperto; mudar um filtro não busca, só o botão Pesquisar. Os limites do site são respeitados: se a
  espera passar de 1,5 segundo, o app avisa em vez de enfileirar. Num **item único**, o app lê do poe.ninja aquele tipo de
  único (armas, armaduras, acessórios…), mandando só a liga e o tipo; no atalho que fecha sozinho (Ctrl+Alt+D) esse preço é
  a resposta, e nada vai ao site de trade a não ser que você aperte Pesquisar.
- **Mapas → Buscar → Buscar no site de trade** e **Ferramentas → Regex → Criar Regex → Tábuas → Buscar no site de
  trade** (um clique): os critérios da busca (os ids dos modificadores de waystone ou de tábua a evitar ou a querer, os
  mínimos, os filtros do site que a tela oferece — preço, raridade, corrompido —, a liga e o tipo de anúncio) vão para o site de trade da GGG,
  que responde com o id da busca; o app então abre a página dessa busca no navegador. Uma busca por clique, com os mesmos
  limites da checagem de preço.
- **Minha build → Buscar upgrade** (o botão Buscar upgrades): os critérios da busca (a categoria de item do slot, os ids dos
  modificadores com que a sua build mais ganha, os que você exigiu, com o mínimo de cada um, os que você proibiu, os
  encaixes, "sem espelhados", o preço máximo e, com "Só o que a build consegue usar", a Força, a Destreza, a Inteligência e
  o nível da build como limite de requisito) vão para o site de trade da GGG; depois, até 5 páginas de 10 anúncios são
  lidas, esperando sempre que o site pede. Quando anúncios chegam com os encaixes cheios ou com algo que você proibiu, as
  páginas seguintes da mesma busca os repõem, até 10 no total. **Comprar por <preço>** não faz pedido: abre no
  navegador a página do site de trade daquele anúncio, com a busca escrita no próprio endereço (a mesma busca, mais o
  nome da conta do vendedor, a base, o preço e o nível do item daquele anúncio, tudo vindo do próprio site). A sua build,
  a sua conta e o texto dos itens não vão; quem compara os anúncios com a sua build é o PoB2, neste computador.
- **Aba Economia**: abrir, filtrar e o botão Atualizar leem a lista de ligas (site de trade e poe.ninja) e os preços do
  poe.ninja.
- **Aba Craft**: na primeira vez que abre, lê os preços atuais no poe.ninja e, se nenhuma liga foi escolhida em
  Configurações → Preço, a lista de ligas (site de trade e poe.ninja). Lê os preços de novo quando eles passam de 30
  minutos, só com a aba aberta e a janela à vista (escondido na bandeja, nunca). A subaba **Planejador** não faz pedido
  próprio: usa esses mesmos preços, e o item colado fica neste computador.
- **Configurações → Preço**: abrir a seção lê a lista de ligas.
- **Aba Minha build** (e o **Seguir** da aba Builds): seguir uma build **por link** faz um pedido, quando você clica em
  Seguir, ao site do link (pobb.in, poe.ninja, poe2db, pastebin, rentry ou maxroll), para ler o código do PoB2 que está
  lá. Um planner do Maxroll é lido em `planners.maxroll.gg` (um pedido); um guia do Maxroll, em dois (a página do guia,
  para achar o planner dele, e o planner). O **Atualizar**, só na build do Maxroll, repete isso quando você clica. Só vai
  o endereço que você colou (ou o link da própria build), sem login e sem cookie. Escolher uma build da pasta do PoB2 ou
  colar o código (ou o XML) não faz pedido nenhum.

O texto do item, o nome da sua conta, o log do jogo e dados pessoais **nunca** são enviados nesses pedidos (o único nome
de conta que vai é o de um vendedor, no endereço que o Comprar por <preço> abre, tirado do anúncio do próprio site).

### Os únicos endereços com que o app conversa

`www.pathofexile.com` e `br.pathofexile.com` (site de trade), `poe.ninja` (preços), só para o atualizador,
`api.github.com`, `github.com`, `release-assets.githubusercontent.com` e `objects.githubusercontent.com`, e, só para
importar uma build por link (Minha build), `pobb.in`, `poe.ninja`, `poe2db.tw`, `pastebin.com`, `rentry.co`, `maxroll.gg` e
`planners.maxroll.gg`. A
lista é fechada no código: qualquer outro endereço é recusado, e redirecionamento não é seguido (o atualizador confere
cada salto na lista dele; a importação de build segue no máximo três, só dentro do mesmo site). Os ícones e as imagens dos itens vão dentro do app; nada é pedido por eles.

### Links

Os links abrem no navegador **só quando você clica**: a wiki, o poe2db, o site de trade, o poe.ninja, os links dentro dos
guias e das builds, a página do projeto no GitHub (Ajuda → "GitHub do projeto") e, sem o PoB2 instalado, a página de
onde baixá-lo (o Flathub no Linux, o GitHub do PoB2 no Windows). O **Craft of Exile** recebe o texto do item copiado
no endereço (é assim que o site importa o item), então clicar nele envia esse texto ao craftofexile.com.

### No seu computador

O app lê o log do jogo (`Client.txt`), qual janela está na frente e a área de transferência — só logo depois de você copiar
algo com o jogo na frente, ou quando você clica em **Colar** (ou aperta Ctrl+V) na aba Craft (Bancada ou
Planejador) ou na aba Minha build, com a janela
do Guia na frente: uma leitura por clique ou tecla. No modo opcional de leitura do teclado (evdev), ele filtra as teclas na hora, reage só aos
atalhos configurados, só com o jogo na frente, e nunca grava tecla nenhuma. Não lê a memória do jogo, não injeta código e
não captura a tela. Ver [SEGURANCA.md](SEGURANCA.md).

Ao abrir a aba Minha build, o app procura o Path of Building 2 neste computador e lê só duas coisas dele: o começo
do `manifest.xml` (a versão) e as builds (`.xml`) da pasta `Builds`. Nunca abre o `Settings.xml` do PoB2, que guarda o seu
login no site do jogo, nem outro arquivo dele, e não muda nada lá. Se você informar uma pasta no campo **Pasta do PoB2**,
vale o mesmo para ela: o app confere se ali está a `Launch.lua` do PoB2 e lê só a versão e as builds.

O motor que compara itens com a sua build (o card por cima do jogo, o Comparar e a Buscar upgrade) roda o código do próprio PoB2 num processo à parte do app.
Esse código só lê os arquivos do programa do PoB2 (os `.lua` e os dados dele), nunca o que está em `userdata/` nem o
`Settings.xml`, e não grava, não apaga, não renomeia arquivo, não roda programa e não usa a rede.

A **Minha build** guarda até cinco builds importadas na pasta `follow`, dentro da pasta de dados do app (um `.json` cada),
com o nível e as etapas puladas que você escolheu. Da build colada (ou trazida por um link de código do PoB2) fica também o
XML do próprio código (`<id>.xml`), para o PoB2 fazer as contas com ela; os dois saem quando você apaga a build. A escolhida na pasta do PoB2 é lida de novo do `.xml` dela
quando você abre a aba Minha build ou o card, se o arquivo mudou; nada é gravado na pasta do PoB2. Ao seguir (ou
atualizar) uma build do Maxroll, o app lê também o `Data/Gems.lua` da pasta do programa do PoB2, só para dar nome às
gemas (o planner traz só o código de cada uma).
