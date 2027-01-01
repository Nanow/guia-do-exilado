# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.26](v0.9.26.md): na checagem de preço, o `Ctrl+Alt+D` passa a abrir com a **quantidade de prefixos e de
sufixos** marcada (28/12/2026, a pedido do mantenedor). Conferido pelos testes do `gde-core` e do `gde-ui`, pelo
`clippy` e pelas capturas `raro` (o `Ctrl+Alt+D`, com os dois chips marcados) e `raro-vendedor-travada` (o `Ctrl+D`,
com os dois desligados) do exemplo `preco`. **Não foi conferido:** uma busca de verdade no site com tudo marcado, e
**nada dentro do jogo**.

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
  cetros) virou filtro. No `Ctrl+D` vem desmarcada; no `Ctrl+Alt+D`, que marca tudo, vem marcada.

  *Price check: the skill an item grants ("Grants Skill: Level 18 Chaos Bolt" on wands, staves and sceptres) is now a
  filter. Unticked on Ctrl+D; ticked on Ctrl+Alt+D, which ticks everything.*

## Corrigido

- **Checagem de preço: modificadores que não achavam nada.** O site guarda alguns textos com dois ou três ids, e o Guia
  usava sempre o primeiro. Agora o item escolhe: o crítico da própria arma, o dano mágico da varinha e do foco, a
  proteção rúnica (Runic Ward) da armadura, o espírito da runa na armadura, as habilidades-chave das joias únicas e outros.

  *Price check: some modifiers never found a listing. The site keeps a few texts under two or three ids and the app always
  used the first. The item now decides: a weapon's own critical hit chance, spell damage on wands and foci, Runic Ward on
  armour, Spirit from a rune in body armour, keystones on unique jewels, and others.*

- **Checagem de preço: linhas que o Guia não reconhecia** (`Minions Revive 10% slower`, `Always Poison on Hit`, `Lose 2% of
  maximum Life on Kill`…). São cerca de 400 frases que o jogo escreve de um jeito e o site de outro.

  *Price check: lines the app did not recognise, about 400 phrases the game words differently from the trade site.*

- **Com o jogo em português**, o roubo de vida e de mana das armas procurava o modificador de luva e anel, `+12% de vida
  máxima` podia virar o contrário, e a duração de frascos e talismãs não era reconhecida.

  *With the game in Portuguese, life and mana leech on weapons searched for the glove and ring modifier, "+12% de vida
  máxima" could turn into its opposite, and flask and charm duration was not recognised.*

- **Editor de runas: 12 runas com o valor errado, e as que não apareciam.** A lista parava na 60ª runa, e até 34 por peça
  ficavam de fora. As Rebirth Runes pediam de 21 a 30% de vida por segundo no lugar de
  0,35 a 0,5%, e a Warding Rune of Hollowing, -15 onde o site guarda 15. Entraram também o Bat Idol e a Lesser Charging Rune,
  e a runa de dano com dois números (`Adds 19 to 29`) pede a média, como as linhas do item.

  *Rune editor: the list stopped at the 60th rune, leaving out up to 34 per item, and 12 runes had the wrong value (Rebirth Runes asked for 21 to 30% life per second instead of 0.35 to 0.5%;
  Warding Rune of Hollowing for -15 where the site stores 15). Bat Idol and Lesser Charging Rune were added, and a damage rune
  with two numbers ("Adds 19 to 29") now asks for the average, like the item's own lines.*

## Mudou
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

## Para quem mexe no código

- `PricePlan::select_all` liga `filters.prefixes` e `filters.suffixes` quando `PricePlan::counts_affixes` diz que a
  janela mostra os dois chips (a mesma condição que o `check::num_chips` usa). Onde eles não aparecem (único, gema,
  waystone, sem a contagem), nada liga: um filtro ligado e escondido não teria como ser desligado.
- `Bench::from_pasted` abre a bancada com o `Pasted` do leitor; `Bench::start` guarda o item, e o `reset` volta a ele. O
  `craft::Action::Paste` e o `craft::Message::Pasted` levam a subaba que pediu, para o texto voltar a ela.
- `PriceData::match_line` recebe um `price::Place` (a classe e, no único, o nome) no lugar da função de qualificadores, e
  procura grupo por grupo. Os textos com mais de um id, as frases que mudam e as que o português junta ficam em
  `price/wording.rs`; a tabela `assets/data/textos-do-trade.tsv` sai de `gde-importar -- textos-do-trade`.
