# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.25](v0.9.25.md): o **aviso de versão nova** refeito (28/12/2026), pelo desenho que o mantenedor escolheu
no mesmo dia. Conferido pelos testes, pelas capturas da janela no Windows (em português e em inglês) e, a bandeja, com
um ícone de exemplo na barra de tarefas do Windows. **Não foi conferido:** a bandeja no Linux (só compilada), o item
novo do menu da bandeja (não foi clicado), uma atualização de verdade de ponta a ponta com o aviso novo, e **nada dentro
do jogo**.

No mesmo dia, a pedido, **a busca de mapas refeita e as tábuas** (canvas "Mapas e tábuas", pelas propostas dele): a
busca de pedras-guia corrigida e em português, os filtros do site de trade, as tábuas na Criar Regex e na checagem de
preço. Conferido pelos testes (inclusive contra pedras-guia e tábuas copiadas do jogo, em inglês e em português) e
pelas capturas das telas no Windows, e por nove buscas montadas pelo código do app e enviadas à API do site de trade em
28/12/2026 (quatro de tábuas, três da checagem de preço de tábua e duas de mapas): o site aceitou todas, e os anúncios
lidos de três delas batiam com o pedido. **Não foi conferido:** nada dentro do jogo (nenhuma busca foi colada no baú,
nem em inglês nem em português, e as âncoras de começo e fim de linha que alguns trechos usam vêm da versão de origem,
sem teste nosso no jogo); o botão "Buscar no site de trade" não foi clicado no app aberto (o endereço que ele abre no
navegador não foi visto); a janela de preço da tábua só foi vista em captura, com um site de mentira.

No mesmo dia, a **quantidade de prefixos e de sufixos** na checagem de preço. Conferida pelos testes, pela captura da
janela e por buscas de verdade no site de trade, em 28/12/2026. **Nada foi conferido dentro do jogo.**

## Novo

- **Mapas › Buscar** (era "RegEx"): a busca do baú e a do site de trade ficam lado a lado, com as mesmas escolhas de
  Meus critérios. O botão do site saiu de Meus critérios e veio para cá.
  - **Funciona com o jogo em português.** A busca sai no idioma do jogo escolhido nas Configurações, e a tela diz qual.
  - **"Busca mais curta"** arredonda cada mínimo para a dezena de baixo (45% vira 40%) e gasta menos letras. Quando
    nem assim cabe nas 250 letras do campo do jogo, a tela diz o que ficou de fora.
  - **Salvar em Meus RegEx**, e no menu rápido (F6), sem sair da aba.
  - **Filtros que só o site tem:** preço mínimo e máximo, raridade, corrompido, delirantes e santificado.
- **17 modificadores abissais** no catálogo de Meus critérios (tipo "Abismo"). O PoE2DB os lista; no site de trade,
  nenhuma pedra-guia anunciada tinha um deles em 28/12/2026 (na liga atual e na Standard).
- **Tábuas na Criar Regex** (Ferramentas › Regex): duas pílulas no alto, Equipamentos e Tábuas. Nas tábuas: o tipo
  (um ou vários), a raridade, o mínimo de utilizações, o que se **quer** (todos, qualquer um ou pelo menos 2, com
  mínimo no número) e o que se **evita**. A busca sai no idioma do jogo, cabe nas 250 letras ou diz o que não coube, e
  pode ir para Meus RegEx e para o F6. O botão **Buscar no site de trade** abre a mesma busca no navegador.
- **A tábua na checagem de preço.** A rara e a mágica são procuradas **pela base** (antes, por qualquer tábua), com as
  **utilizações** num filtro próprio e o implícito desmarcado. Saem marcados **só os modificadores que mais pesam no
  preço daquela base, até três**; os outros o jogador marca. Os valores vão como estão no item, sem a folga das
  Configurações. Na lista de anúncios, a coluna do nível do item dá lugar às **utilizações**. A tábua única não muda.

## Corrigido

- **A busca de mapas marcava pedra-guia errada.** Um trecho curto podia acertar o nome da pedra-guia ou a nota de
  preço do vendedor. Cada trecho agora é conferido contra os nomes e as notas, nos dois idiomas.
- **A "Item Quantity" saiu da busca.** As pedras-guia de hoje não têm mais essa linha; o critério continua no perfil de
  quem já o tinha, sem efeito. O modelo "Currency" de perfil novo passou a levar raridade dos itens, raridade dos
  monstros e pack size.
- **Linhas de tábua que a checagem de preço não reconhecia.** A lista do site escreve várias só no singular
  ("Expeditions contain 1 Vaal Relic in Map"), e a tábua com 2 caía em "linha não reconhecida". Quatro linhas têm dois
  ids com o mesmo texto, um deles só do Overseer Tablet, e o singular de qualquer tábua pegava o id errado. As 82 linhas
  agora acham o id certo nas 8 bases.

## Novo (o aviso de versão nova)

- **O aviso de versão nova ficou à vista.** Antes era um texto pequeno na barra de estado, embaixo. Agora é uma **faixa
  debaixo do cabeçalho**, em todas as abas, com a versão, as **Novidades** (o primeiro parágrafo das notas, no idioma
  da interface e sem as marcas do Markdown) e o botão que cabe na hora: **Atualizar agora**, o andamento do download,
  **Reiniciar agora** ou **Tentar de novo**, se algo falhar. Quem instalou por pacote (`.deb`, `.rpm`) ou roda o
  binário solto lê por onde a versão chega, sem botão de atualizar.
- **"Depois" recolhe a faixa num selo no cabeçalho** ("Atualizar"; com o cabeçalho apertado, só a marca, e a dica diz a
  versão). Clicar no selo reabre a faixa. Ela só volta sozinha quando sair **outra** versão, e isso vale entre uma
  abertura e outra do Guia.
- **A bandeja avisa.** Com versão nova, o ícone ganha um **ponto**, a dica passa a dizer a versão e o menu ganha, em
  cima, **"Atualizar para a X"**, que abre o Guia com a faixa. No Linux e no Windows.
- **O cartão de Configurações → Sobre** segue o mesmo desenho e ganhou o "Tentar de novo".
- Como antes: nada é baixado nem instalado sem o jogador clicar, e **nada aparece por cima do jogo**. Não há
  notificação do sistema.
- **Checagem de preço: a quantidade de prefixos e de sufixos do item como filtro** (`Ctrl+D` e `Ctrl+Alt+D`). Dois
  chips novos na grade dos números do item, **Prefixos** e **Sufixos**, lado a lado, cada um com mínimo e máximo. Vêm
  com a quantidade do item nos dois campos e desligados: marcar pede anúncios com a mesma quantidade (por exemplo, 3
  prefixos e 1 sufixo, para achar itens com os mesmos lugares livres). Os números mudam pela roda, pelo − e +, pelo
  botão direito e, no `Ctrl+D`, digitando. "0 – 0" procura item sem nenhum prefixo (ou sufixo). Aparecem em item
  mágico e raro; não em único, gema, waystone, item normal nem item não identificado. Profanado, trincado e refinado
  entram na conta, como no site.

  *Price check: the item's number of prefixes and suffixes as a filter (Ctrl+D and Ctrl+Alt+D). Two new chips in the
  item numbers grid, Prefixes and Suffixes, each with a minimum and a maximum. They start at the item's own count and
  switched off: ticking one asks for listings with the same count (for example 3 prefixes and 1 suffix, to find items
  with the same open slots). "0 – 0" searches for items with no prefix (or suffix) at all. Shown on magic and rare
  items; not on uniques, gems, waystones, normal or unidentified items.*

## Corrigido (o aviso de versão nova)

- **Sem placa de vídeo, a ilustração da Campanha passava da caixa dela.** Ficava escondida atrás do cabeçalho; com a
  faixa nova, apareceria por cima dela. A ilustração agora é cortada na caixa também nesse modo de desenho.

## Para quem mexe no código

- A config ganhou `updates.dismissedVersion` (a versão deixada para depois). Só é gravada quando o jogador clica em
  "Depois". O que a 0.6.0 em Electron faz com ela ao regravar o arquivo não foi conferido; se a tirar, a faixa só abre
  de novo.
- `GDE_UPDATE=<versão>` põe uma versão nova de mentira no modo captura, sem rede (`docs/ARQUITETURA.md`, "Como
  rodar"), e o `cargo run -p gde-ui --example bandeja` mostra a bandeja com o aviso.
- **De onde vieram as regras de mapas e de tábuas:** do último commit sob a licença MIT da versão do zahduk
  (`305b480`, de 26/12/2026). Dali em diante o projeto de lá deixou de ser MIT, e nada posterior foi trazido. O que lá
  vinha do **poe.re (AGPL-3.0)** não foi usado: os dez pontos do arquivo de tábuas que dependiam dele foram refeitos pela
  lista oficial do site de trade (`NOTICE.md`).
- `assets/data/tablets.json` (novo): as 8 bases, os 84 modificadores com as formas no singular e no plural nos dois
  idiomas, e o id de cada linha no site de trade. `regex_tools::tablets` monta a busca do baú e a do site;
  `price::tablet` cuida da tábua na checagem de preço (a lista do que pesa no preço é opinião da versão de origem, com
  os preços de 22/12/2026: troca-se ali quando a liga mudar).
- `maps::tokens` (novo) calcula o trecho de cada modificador de mapa, uma vez por idioma, conferindo contra os nomes
  das pedras-guia (`assets/data/waystone-nomes.tsv`) e as notas de preço.
- A config **não mudou de formato**. `mapInfo.roundMins` ("Busca mais curta") só é gravada quando ligada. O perfil de
  fábrica continua o da 0.6.0.
- Capturas: `cargo run -p gde-ui --example regex` ganhou a seção `tablets`, e o `--example preco`, a tábua.
- O que as três buscas do site passaram a dividir: `price::SiteRarity` (a raridade do filtro) e `price::PriceUnit` (a
  moeda do preço) servem aos mapas, às tábuas e ao "Buscar upgrade"; `price::LevelCol` diz o que a lista de anúncios
  mostra na coluna do nível (o nível do item, as utilizações da tábua, ou nada). As notas de preço que nenhum trecho
  pode acertar (`regex_tools::price_notes`) valem para mapas e tábuas. "Guardar sem repetir" é regra do núcleo
  (`config::Regex::keep`), usada pela subaba Buscar dos mapas.
- A busca da quantidade de prefixos e de sufixos usa os pseudo-mods "# Prefix Modifiers" e "# Suffix Modifiers" do site
  de trade. Para o site, o item sem nenhum prefixo não tem esse número, e "no máximo 0" na lista de sempre devolve 0
  anúncios: sem um mínimo de 1 ou mais, o Guia manda o máximo ao contrário, num grupo "não" ("nenhum" vira "não ter 1
  ou mais"). Detalhes em [funcionalidades/checagem-preco.md](../funcionalidades/checagem-preco.md), "Quantidade de
  prefixos e de sufixos".
- Textos novos nos dois idiomas: `price.prefixes` e `price.suffixes`. O exemplo `preco` ganhou a captura `raro-afixos`.
