# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.25](v0.9.25.md): a **quantidade de prefixos e de sufixos** na checagem de preço. Conferida pelos testes,
pela captura da janela e por buscas de verdade no site de trade, em 28/12/2026. **Nada foi conferido dentro do jogo.**

## Novo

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

## Por dentro

- A busca usa os pseudo-mods "# Prefix Modifiers" e "# Suffix Modifiers" do site de trade. Para o site, o item sem
  nenhum prefixo não tem esse número, e "no máximo 0" na lista de sempre devolve 0 anúncios: sem um mínimo de 1 ou
  mais, o Guia manda o máximo ao contrário, num grupo "não" ("nenhum" vira "não ter 1 ou mais"). Detalhes em
  [funcionalidades/checagem-preco.md](../funcionalidades/checagem-preco.md), "Quantidade de prefixos e de sufixos".
- Textos novos nos dois idiomas: `price.prefixes` e `price.suffixes`. O exemplo `preco` ganhou a captura `raro-afixos`.
