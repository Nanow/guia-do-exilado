# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Craft

- **O número fixo do tier não aparece mais antes de escolher o tier.** Modificador com número fixo em cada tier, sem faixa
  (`+4 to Level of all Spell Skills`, `25% increased Movement Speed`, `+2% to Maximum Fire Resistance`), saía na pool da
  bancada, na busca do Planejador e nas chances com o número do primeiro tier. Agora sai `+# to Level of all Spell Skills`:
  o número que muda de um tier para outro vira `#`, e o tipo tem um texto só (no tier com singular e plural, o do tier mais
  alto). Quando o tipo tem um tier só, o número fica (`+1 to Level of all Projectile Skills` na aljava).
- **As tags de cada modificador no item.** No "Item atual" da bancada, cada prefixo e sufixo mostra embaixo as tags dele
  (Dano, Elemental, Fogo, Ataque...), com as mesmas cores da pool. As tags ficaram menores nas três telas (pool, Planejador e
  item): antes eram quase do tamanho do texto do modificador.

*Craft: a modifier with a fixed number per tier (no range) no longer shows the first tier's number in the bench pool, the
Planner search and the odds before a tier is chosen; it reads `+# to Level of all Spell Skills`. In the bench's "Current
item", each prefix and suffix now shows its tags underneath, in the same colors as the pool; tags are now smaller in the
pool, the Planner and the item.*

## Aba PoB2

- **A aba vira uma bancada, como a do Craft.** As subabas e o "Ajustes" numa linha, a faixa da build numa linha só (nome,
  classe e nível, habilidade principal, DPS, EHP, Vida, Escudo de energia, Mana, Espírito, "Trocar build"), três colunas que
  ocupam a altura da janela e as resistências com o estado do PoB2 no pé. No Comparar: "Testar um item" à esquerda (o
  "Colar e comparar" lê o item copiado e já compara; o texto só aparece em "Ver ou escrever o texto"), o item testado no
  meio, com o que sai da build e onde equipar, e o veredito à direita, com as diferenças numa aba ao lado. No Buscar
  upgrade: os slots à esquerda, os filtros no meio e o passo a passo (ou os filtros avançados) à direita; nos resultados,
  os anúncios no meio e o anúncio escolhido à direita. A lista de builds abre por cima da bancada.
- **A habilidade principal se escolhe no Guia.** O botão da faixa abre os grupos de gemas da build, cada um com o DPS que
  o PoB2 calcula com ele como principal. A escolhida vale no DPS da faixa, na comparação e na busca de upgrade; fica
  guardada por build, e a build no PoB2 não muda. "Usar a do PoB2" volta à gravada na build.

*PoB2 tab: the tab becomes a bench like the Craft one: sub-tabs and Settings on one line, the build strip on one line (with
the main skill), three columns that fill the window and the resistances with the PoB2 state at the bottom. Compare has
"Test an item" (the new "Paste and compare" reads the copied item and compares it at once), the tested item with what
leaves the build, and the verdict with the differences in a tab beside it; Find upgrades has the slots, the filters and the
steps, and the results have the listings and the chosen listing. The main skill is now chosen in the Guide: the button
lists the build's gem groups with the DPS PoB2 calculates for each, and the choice is kept per build without changing the
build in PoB2.*

## Minha build e Builds: seguir uma build e o card no jogo

- **Aba nova, Minha build**, logo antes de **Builds**, que voltou ao cabeçalho com as builds de criadores.
- **Minha build:** siga uma build do Path of Building 2, escolhida na pasta do PoB2 ou colada (o código, o XML ou um link
  de pobb.in, poe.ninja, poe2db, pastebin, rentry ou do Maxroll, inclusive um guia ou um planner de lá). O Guia divide a
  build em etapas e mostra, em blocos, o nível de cada uma e o que muda ("+1 habilidade · +5 reforços · 2 saem"). Clique
  num bloco para ver as gemas da etapa (o que é novo e o que sai), o equipamento num boneco (clique num item para ver o
  que ele tem), os pontos de passiva e as notas do autor. Dá para mudar o nível de cada etapa e pular etapas. A build da
  pasta acompanha o arquivo: salvou de novo no PoB2, o Guia lê de novo; a do Maxroll tem o botão **Atualizar**. O Guia
  guarda as cinco últimas builds.
- **Na aba Builds**, o botão **Seguir** leva a build à Minha build, quando o guia dela é um que o Guia sabe ler (hoje, o
  do Maxroll). As do Mobalytics não: o site não deixa o Guia ler.
- **No jogo:** o `Alt+B` abre o card da etapa do seu nível, com setas (clique) para ver as outras; o clique no nome de
  uma gema copia o nome. Ao subir de nível e entrar numa etapa nova, um aviso aparece no alto da tela por 8 segundos.
  Os dois se desligam em Configurações › PoB2, e o `Alt+B` só fica registrado com uma build seguida.
- Porte da função "follow" do projeto de origem (MIT). A árvore de passivas desenhada fica para depois. **Nada usado no
  jogo.**

*My build and Builds: a new **My build** tab, right before **Builds**, which is back with the creators' builds. My build
follows a Path of Building 2 build picked from the PoB2 folder or pasted (code, XML or a pobb.in, poe.ninja, poe2db,
pastebin, rentry or Maxroll link, Maxroll guides and planners included), split into stages shown as blocks with each
stage's level and what changes; clicking a block shows that stage's gems (new and removed), the equipment on a paper
doll (click an item to see its mods), passive points and the author's notes. A stage's level can be changed and stages
skipped; a PoB2 folder build follows its file, and a Maxroll build has a **Refresh** button. In the Builds tab, **Follow**
sends a build to My build when its guide is one the Guide can read (today, Maxroll's; Mobalytics doesn't allow it). In
game, `Alt+B` opens the card for your level's stage (arrows by click; clicking a gem's name copies it), and a notice
shows at the top for 8 seconds when your level reaches a new stage. Both can be turned off in Settings › PoB2. Ported
from the original project's "follow" feature (MIT); the drawn passive tree comes later. Not yet used in game.*
