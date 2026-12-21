# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.23](v0.9.23.md): **os Forgemarks na bancada do Craft**, uma correção no Windows e uma troca nos dados
das missões. Os Forgemarks foram feitos pelo que o PoE2DB, o site de trade e o poe.ninja mostravam em 21/12/2026:
**nada foi usado dentro do jogo ainda**.

## Novo

- **Forgemarks no Craft.** A bancada ganhou a aba Forgemarks ("Marcas da Forja" com o jogo em português), com as moedas
  do lugar da peça: os Irons e a Sanguar Resin nas armas e na aljava, os Hides e a Sanguar Thread nas armaduras, nos
  escudos, nos focos e no cinto, os Golds e o Sanguar Oil no anel e no amuleto. Com a moeda na mão, você clica no
  modificador que vai dar lugar à marca, de qualquer lado, e pode marcar vários. O botão **Reforjar**, no item, troca
  cada marca por um modificador fraturado do mesmo lado (de nível 35 ou mais com a Greater, 50 ou mais com a Perfect).
  A Sanguar Resin, a Thread e o Oil marcam o modificador para subir 1 tier na reforja, em item de nível até 35. A aba
  Chances mostra o que a reforja pode pôr, e o gasto mostra o preço do poe.ninja. Enquanto houver marca à espera, a
  bancada só aceita mais marcas e runas: não se sabe o que as outras moedas fazem com ela. O lado do fraturado, a
  reforja sem custo e o tier de cima sem fraturar são suposições, porque o PoE2DB não diz
  ([funcionalidades/craft.md](../funcionalidades/craft.md), "Os Forgemarks").
- **Nomes em português** dos nove Irons, Hides e Golds e da Raw Bloodstone ("Ferro Carmesim", "Couro Escarlate",
  "Ouro Cinábrio"), do site de trade em português, no Craft, na checagem de preço e na Economia. A Sanguar Resin, a
  Thread e o Oil continuam em inglês: o site em português ainda as chama pelo nome antigo.

## Correções

- **Quadrado preto no lugar da prévia do anúncio, na janela de preço** (só no Windows): passar o mouse no olho de um
  anúncio (`Ctrl+D`, `Ctrl+Alt+D`) abria um retângulo preto ao lado da janela, em vez do item, e ele ficava ali até a
  janela de preço fechar. Desde a 0.9.9 o Guia desenha no Windows pelo DirectX 12, e com ele duas coisas mudaram sem
  ninguém notar: a janela que deixa o clique passar para o jogo (a prévia nunca recebe clique) só é desenhada pelo
  Windows se o app declarar como ela se mistura com o que está atrás, e a janela dos overlays não tem transparência, de
  modo que a que não desenha nada vira um retângulo preto. Agora o Guia faz essa declaração, e a janela sem nada a
  mostrar fica encoberta até ter o que mostrar: a prévia sem o mouse num olho, e também os popups (o do item, os menus,
  a janela de preço) no instante entre abrir e saber o tamanho. O quadrado preto corrigido na 0.9.22 era outra
  janela vazia, uma que nascia sem dono: aquela é fechada, esta precisa continuar aberta e por isso fica encoberta.
  Conferido no Windows fora do jogo, com a janela de preço de exemplo e capturas de tela, no DirectX 12 e no Vulkan;
  **não dentro do jogo**.

  *Black square instead of the listing preview in the price window (Windows only): hovering the eye of a listing
  (`Ctrl+D`, `Ctrl+Alt+D`) opened a black rectangle next to the window instead of the item, and it stayed there until
  the price window closed. Since 0.9.9 the Guide draws through DirectX 12 on Windows, where a click-through window is
  only drawn once the app declares how it blends, and overlay windows have no transparency, so a window that draws
  nothing is a black rectangle. The Guide now makes that declaration and keeps a window with nothing to show cloaked
  until it has something: the preview with no eye under the mouse, and the popups (item, menus, price window) in the
  instant between opening and knowing their size. Checked on Windows out of the game, on DirectX 12 and Vulkan;
  **not in-game**.*

- **O que continua diferente no Windows:** com o DirectX 12 os overlays não têm transparência. Os cantos arredondados
  saem com um cantinho preto no lugar do recorte, e o fundo levemente translúcido da janela de preço fica sólido
  ([LIMITACOES.md](../LIMITACOES.md), "Sistema"). Com `WGPU_BACKEND=vulkan` a transparência volta, ao custo da memória que o
  DirectX 12 economizou.

## Para quem mexe no código

- **`names-pt.json`: 10 nomes novos**, os das moedas de Forgemark, do `nomes-do-cambio` do `gde-importar`. O
  importador deixava a categoria Forgemarks inteira em inglês; agora deixa só os Bloodvials, o Bloodstone of Sevira e
  as três Sanguar, que o site em português ainda chama pelo nome antigo (`IDS_FORA`, em `nomes.rs`).
- **`quests.json`: Sanguar Resin no lugar de Crimson Copper** no prêmio de A Call to Arms e de Forged in Blood, como o
  PoE2DB passou a escrever depois da 1.0.0c do jogo (decisão do mantenedor, 21/12/2026). O arquivo é o que o `missoes`
  do `gde-importar` trouxe em 21/12/2026, e a próxima checagem deixa de apontar essa diferença. O guia não mostra o
  prêmio dessas duas missões, então nenhuma tela muda. O nome em português não entrou: o site de trade e o PoE2DB em
  português ainda dizem Cobre Carmesim ([LIMITACOES.md](../LIMITACOES.md), "Jogo e dados").
