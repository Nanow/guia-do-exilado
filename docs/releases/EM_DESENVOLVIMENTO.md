# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.26](v0.9.26.md): na checagem de preço, o `Ctrl+Alt+D` passa a abrir com a **quantidade de prefixos e de
sufixos** marcada (28/12/2026, a pedido do mantenedor). Conferido pelos testes do `gde-core` e do `gde-ui`, pelo
`clippy` e pelas capturas `raro` (o `Ctrl+Alt+D`, com os dois chips marcados) e `raro-vendedor-travada` (o `Ctrl+D`,
com os dois desligados) do exemplo `preco`. **Não foi conferido:** uma busca de verdade no site com tudo marcado, e
**nada dentro do jogo**.

E, em 31/12/2026, pelo relato do mantenedor: a checagem de preço deixa de receber do site o "Query is too complex […]
Logging in will increase this limit" (a busca agora cabe no limite de quem busca sem login), e a chance de crítico de
uma arma volta a achar anúncios. Conferido pelos testes do `gde-core` e do `gde-ui`, pelo `clippy`, e por buscas de
verdade no site (a conta do limite, o id do crítico e a busca da lança do relato depois do ajuste). **Não foi
conferido: nada dentro do jogo.**

E na Bancada do Craft, o **Colar** (01/01/2027, a pedido do mantenedor). Conferido pelos testes do `gde-core` e do `gde-ui`,
pelo `clippy` e pelas capturas `colado` e `colado-recusado` do exemplo `craft` (e, à parte, com a janela de 1200 e de 1600
e a interface em 110% e 120%). **Não foi conferido:** o Colar e o `Ctrl+V` no app aberto, com um item
copiado do jogo.

## Novo

- **Craft: a Bancada aceita um item colado do jogo.** Copie o item no jogo (`Ctrl+C`, ou `Ctrl+Alt+C` para vir com os
  tiers) e, na Bancada, clique em **Colar**, no título do item, ou aperte `Ctrl+V`. O item entra com a base, o nível e os
  modificadores dele, e os materiais funcionam a partir daí. O **Reiniciar** volta ao item colado, para tentar de novo.
  Até aqui só o Planejador aceitava colar. As runas que já estão no item, a qualidade e o valor do implícito não vêm
  junto.

  *Craft: the Bench now takes an item pasted from the game. Copy the item in the game (Ctrl+C, or Ctrl+Alt+C to bring the
  tiers) and, on the Bench, click Paste in the item's title bar or press Ctrl+V. It arrives with its base, item level and
  modifiers, and every material works from there. Reset goes back to the pasted item, so you can try again. Until now only
  the Planner accepted a pasted item. Runes already in the item, its quality and the rolled implicit value are not
  carried over.*

## Mudou

- **Craft: o título do item na Bancada** deu lugar ao Colar. A contagem de ações ("Nenhuma ação", "4 ações") fica só na
  janela mais larga que a padrão (a aba Histórico continua mostrando o número), e na janela estreita os botões perdem o
  atalho escrito e depois o nome, que ficam na dica ao passar o mouse.

  *Craft: the item title bar on the Bench made room for Paste. The action count now shows only when the window is wider
  than the default (the History tab still has the number), and in a narrow window the buttons drop the written shortcut
  and then the label, both kept in the tooltip.*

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

## Corrigido

- **Checagem de preço: o site mandava fazer login.** Num raro com muitos modificadores (uma lança com 3 prefixos e 3
  sufixos, por exemplo), o `Ctrl+Alt+D` abria com tudo marcado e o site respondia "Query is too complex. Please reduce
  the amount of filters used. Logging in will increase this limit.". O Guia busca sem login, e sem login o site limita
  quantos filtros uma busca pode ter. Agora o Guia faz a conta do site antes de buscar:
  - ao abrir, se o que veio marcado não cabe, ele desmarca o que menos muda o resultado (primeiro a quantidade de
    prefixos e de sufixos que os modificadores marcados já garantem, depois "Espelhado: Não" e "Santificado: Não", e só
    então linhas, do pior tier para o melhor) e diz, debaixo dos filtros, quantos desmarcou. Naquela lança saem três
    filtros e os 9 modificadores ficam;
  - se o jogador marcar mais do que cabe, a janela diz quantos filtros desmarcar e o Pesquisar espera, em vez de a
    busca ir e voltar recusada;
  - o "agrupar por vendedor" do site só vai na busca quando sobra lugar (a janela já junta os anúncios do mesmo
    vendedor).

  *Price check: the site kept asking to log in. On a rare with many modifiers, Ctrl+Alt+D opened with everything
  ticked and the site answered "Query is too complex […] Logging in will increase this limit". The app searches without
  login, and the site caps how many filters such a search may have. The app now does the site's sum before searching:
  on open it unticks what changes the result least and says how many filters it unticked; if you tick more than fits,
  the window says how many to untick and Search waits.*
- **Checagem de preço: a chance de crítico de uma arma achava 0 anúncios.** O site guarda "#% increased Critical Hit
  Chance" com dois ids, e o Guia usava o primeiro, que não é o das armas. Com essa linha marcada numa arma, a busca não
  achava nada. Agora a arma usa o id certo.

  *Price check: a weapon's critical hit chance found no listings. The site keeps that line under two ids and the app
  used the one that is not for weapons. Weapons now use the right one.*

## Para quem mexe no código

- A nota de complexidade do site fica em `gde-core/src/price/budget.rs`: `score` (a conta, medida em 31/12/2026),
  `PricePlan::excess` e `PricePlan::fit`. O `SearchResult` do `gde-net` ganhou `complexity`, a nota que o site devolve;
  a janela compara as duas e, se um dia não baterem, para de se guiar pela conta (`State::off_budget`).
  `pob::upgrade::is_complex` usa agora o mesmo `budget::refused`.
- `build_search_query` só manda o `collapse` quando a busca ainda cabe no teto com ele.
- `PriceData::match_line` consulta a tabela `UNMARKED` (texto sem marca que o site guarda com dois ids) antes de cair
  no primeiro id.
- `PricePlan::select_all` liga `filters.prefixes` e `filters.suffixes` quando `PricePlan::counts_affixes` diz que a
  janela mostra os dois chips (a mesma condição que o `check::num_chips` usa). Onde eles não aparecem (único, gema,
  waystone, sem a contagem), nada liga: um filtro ligado e escondido não teria como ser desligado.
- `Bench::from_pasted` abre a bancada com o `Pasted` do leitor; `Bench::start` guarda o item, e o `reset` volta a ele. O
  `craft::Action::Paste` e o `craft::Message::Pasted` levam a subaba que pediu, para o texto voltar a ela.
