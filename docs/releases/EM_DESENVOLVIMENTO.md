# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.26](v0.9.26.md): na checagem de preço, o `Ctrl+Alt+D` passa a abrir com a **quantidade de prefixos e de
sufixos** marcada (28/12/2026, a pedido do mantenedor). Conferido pelos testes do `gde-core` e do `gde-ui`, pelo
`clippy` e pelas capturas `raro` (o `Ctrl+Alt+D`, com os dois chips marcados) e `raro-vendedor-travada` (o `Ctrl+D`,
com os dois desligados) do exemplo `preco`. **Não foi conferido:** uma busca de verdade no site com tudo marcado, e
**nada dentro do jogo**.

## Mudou

- **Checagem de preço: no `Ctrl+Alt+D`, a quantidade de prefixos e de sufixos já vem marcada.** A janela desse atalho
  abre com tudo marcado, e os chips **Prefixos** e **Sufixos**, que saíram na 0.9.26 desligados, entram junto: a
  primeira busca já pede anúncios com a mesma quantidade do item (por exemplo, 3 prefixos e 1 sufixo). Para a busca
  antiga, é só desmarcar os dois chips e clicar em Pesquisar. No `Ctrl+D` nada muda: os dois continuam desligados, à
  escolha do jogador. Vale onde os chips aparecem (item mágico e raro com o texto avançado); na tábua, em que o Guia
  escolhe o que sai marcado, continuam desligados.

  Com tudo marcado e a quantidade exata, a busca fica mais estreita: um anúncio com os mesmos modificadores e um a mais
  deixa de aparecer.

  *Price check: on Ctrl+Alt+D, the number of prefixes and suffixes now starts ticked. That window opens with everything
  ticked, and the Prefixes and Suffixes chips, shipped switched off in 0.9.26, now join in: the first search already
  asks for listings with the item's own count (for example 3 prefixes and 1 suffix). To get the old search back, untick
  both chips and press Search. Ctrl+D is unchanged: both stay off. This applies wherever the chips are shown (magic and
  rare items copied with the advanced text); on tablets, where the app picks what starts ticked, they stay off.*

## Para quem mexe no código

- `PricePlan::select_all` liga `filters.prefixes` e `filters.suffixes` quando `PricePlan::counts_affixes` diz que a
  janela mostra os dois chips (a mesma condição que o `check::num_chips` usa). Onde eles não aparecem (único, gema,
  waystone, sem a contagem), nada liga: um filtro ligado e escondido não teria como ser desligado.
