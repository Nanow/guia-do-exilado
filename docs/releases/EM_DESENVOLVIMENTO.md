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

E a **revisão de todos os ids de modificador do site de trade** (01/01/2027, a pedido do mantenedor), contra os dados do
PoB2 0.28.1 e do Exiled Exchange 2. Conferido pelos testes do `gde-core` e do `gde-importar`, por uma passagem de milhares de
linhas de modificador pelo caminho do app, antes e depois, e por buscas no site só para decidir entre ids repetidos. **Não foi
conferido:** a janela de preço com os filtros novos, e **nada dentro do jogo**.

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

- **Checagem de preço: a habilidade que o item concede** (`Grants Skill: Level 18 Chaos Bolt`, das varinhas, cajados e
  cetros) virou filtro. No `Ctrl+D` vem desmarcada; no `Ctrl+Alt+D`, que marca tudo, vem marcada, e é a primeira linha de
  modificador a sair quando a busca não cabe no limite do site.

  *Price check: the skill an item grants ("Grants Skill: Level 18 Chaos Bolt" on wands, staves and sceptres) is now a
  filter. Unticked on Ctrl+D; ticked on Ctrl+Alt+D, which ticks everything, and the first modifier line to go when the search
  does not fit the site's limit.*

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

- **Checagem de preço: outros modificadores que não achavam nada**, pelo mesmo motivo do crítico. O site guarda alguns textos
  com dois ou três ids, e o Guia usava sempre o primeiro. Agora o item escolhe: o dano mágico da varinha e do foco, a
  proteção rúnica (Runic Ward) da armadura, o espírito da runa na armadura, as habilidades-chave das joias únicas e outros.

  *Price check: other modifiers never found a listing, for the same reason as the critical hit chance. The site keeps a few
  texts under two or three ids and the app always used the first. The item now decides: spell damage on wands
  and foci, Runic Ward on armour, Spirit from a rune in body armour, keystones on unique jewels, and others.*

- **Checagem de preço: linhas que o Guia não reconhecia** (`Minions Revive 10% slower`, `Always Poison on Hit`, `Lose 2% of
  maximum Life on Kill`…). São cerca de 400 frases que o jogo escreve de um jeito e o site de outro.

  *Price check: lines the app did not recognise, about 400 phrases the game words differently from the trade site.*

- **Com o jogo em português**, o roubo de vida e de mana das armas procurava o modificador de luva e anel, `+12% de vida
  máxima` podia virar o contrário, e a duração de frascos e talismãs não era reconhecida.

  *With the game in Portuguese, life and mana leech on weapons searched for the glove and ring modifier, "+12% de vida
  máxima" could turn into its opposite, and flask and charm duration was not recognised.*

- **Editor de runas: 12 runas com o valor errado, e as que não apareciam.** A lista parava na 60ª runa, e até 34 por peça
  ficavam de fora. As Rebirth Runes pediam de 21 a 30% de vida por segundo no lugar de 0,35 a 0,5%, e a Warding Rune of
  Hollowing, -15 onde o site guarda 15. Entraram também o Bat Idol e a Lesser Charging Rune, e a runa de dano com dois
  números (`Adds 19 to 29`) pede a média, como as linhas do item.

  *Rune editor: the list stopped at the 60th rune, leaving out up to 34 per item, and 12 runes had the wrong
  value (Rebirth Runes asked for 21 to 30% life per second instead of 0.35 to 0.5%; Warding Rune of Hollowing for -15 where
  the site stores 15). Bat Idol and Lesser Charging Rune were added, and a damage rune with two numbers ("Adds 19 to 29")
  now asks for the average, like the item's own lines.*

## Para quem mexe no código

- A nota de complexidade do site fica em `gde-core/src/price/budget.rs`: `score` (a conta, medida em 31/12/2026),
  `PricePlan::excess` e `PricePlan::fit`. O `SearchResult` do `gde-net` ganhou `complexity`, a nota que o site devolve;
  a janela compara as duas e, se um dia não baterem, para de se guiar pela conta (`State::off_budget`).
  `pob::upgrade::is_complex` usa agora o mesmo `budget::refused`.
- `build_search_query` só manda o `collapse` quando a busca ainda cabe no teto com ele.
- `PricePlan::select_all` liga `filters.prefixes` e `filters.suffixes` quando `PricePlan::counts_affixes` diz que a
  janela mostra os dois chips (a mesma condição que o `check::num_chips` usa). Onde eles não aparecem (único, gema,
  waystone, sem a contagem), nada liga: um filtro ligado e escondido não teria como ser desligado.
- `Bench::from_pasted` abre a bancada com o `Pasted` do leitor; `Bench::start` guarda o item, e o `reset` volta a ele. O
  `craft::Action::Paste` e o `craft::Message::Pasted` levam a subaba que pediu, para o texto voltar a ela.
- `PriceData::match_line` recebe um `price::Place` (a classe e, no único, o nome) no lugar da função de qualificadores, e
  procura grupo por grupo. Os textos com mais de um id, as frases que mudam e as que o português junta ficam em
  `price/wording.rs`; a tabela `assets/data/textos-do-trade.tsv` sai de `gde-importar -- textos-do-trade`.
