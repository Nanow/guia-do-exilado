# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.25](v0.9.25.md): o **aviso de versão nova** refeito (28/12/2026), pelo desenho que o mantenedor escolheu
no mesmo dia. Conferido pelos testes, pelas capturas da janela no Windows (em português e em inglês) e, a bandeja, com
um ícone de exemplo na barra de tarefas do Windows. **Não foi conferido:** a bandeja no Linux (só compilada), o item
novo do menu da bandeja (não foi clicado), uma atualização de verdade de ponta a ponta com o aviso novo, e **nada dentro
do jogo**.

No mesmo dia, a **quantidade de prefixos e de sufixos** na checagem de preço. Conferida pelos testes, pela captura da
janela e por buscas de verdade no site de trade, em 28/12/2026. **Nada foi conferido dentro do jogo.**

## Novo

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

## Corrigido

- **Sem placa de vídeo, a ilustração da Campanha passava da caixa dela.** Ficava escondida atrás do cabeçalho; com a
  faixa nova, apareceria por cima dela. A ilustração agora é cortada na caixa também nesse modo de desenho.

## Para quem mexe no código

- A config ganhou `updates.dismissedVersion` (a versão deixada para depois). Só é gravada quando o jogador clica em
  "Depois". O que a 0.6.0 em Electron faz com ela ao regravar o arquivo não foi conferido; se a tirar, a faixa só abre
  de novo.
- `GDE_UPDATE=<versão>` põe uma versão nova de mentira no modo captura, sem rede (`docs/ARQUITETURA.md`, "Como
  rodar"), e o `cargo run -p gde-ui --example bandeja` mostra a bandeja com o aviso.
- A busca da quantidade de prefixos e de sufixos usa os pseudo-mods "# Prefix Modifiers" e "# Suffix Modifiers" do site
  de trade. Para o site, o item sem nenhum prefixo não tem esse número, e "no máximo 0" na lista de sempre devolve 0
  anúncios: sem um mínimo de 1 ou mais, o Guia manda o máximo ao contrário, num grupo "não" ("nenhum" vira "não ter 1
  ou mais"). Detalhes em [funcionalidades/checagem-preco.md](../funcionalidades/checagem-preco.md), "Quantidade de
  prefixos e de sufixos".
- Textos novos nos dois idiomas: `price.prefixes` e `price.suffixes`. O exemplo `preco` ganhou a captura `raro-afixos`.
