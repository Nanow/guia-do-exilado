# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.24](v0.9.24.md): a checagem de 22/12/2026 e **quatro regras da bancada do Craft corrigidas**. A checagem
foi conferida pelos testes e pela captura da bancada; as regras, só pelos testes. **Nada foi conferido dentro do jogo.**

As quatro regras saíram de uma comparação, em 22/12/2026, com o emulador do Craft of Exile (que é fechado: só serviu de
segunda opinião) e foram confirmadas no PoE2DB antes de entrar.

## Novo

- **Craft: 23 soquetáveis a mais em 11 classes de arma** (arcos, bestas, adagas, maças, espadas, bordões, lanças,
  talismãs e armadilhas): os núcleos d'alma de Jiquani, os ídolos do Mártir, do Fariseu e do Adulador, as runas de
  Aldur (Paixão, Sopro, Ira e Traição), a Runa da Libertação, a Runa da Vitalidade e o Poder de Thrud, que o PoE2DB
  agora lista para essas classes. As varinhas e os cajados já os tinham.
- **2 nomes em português** que apareciam em inglês: a gema Reflection (Reflexão) e o único Echo of Kalandra (Eco de
  Kalandra).

## Correções

- **Orb of Alchemy no item mágico.** A bancada só aceitava o Alchemy no item normal. No jogo ele serve no normal e no
  mágico: o item vira raro com 4 modificadores novos, e os do mágico não ficam. A frase do material e a aba Pool
  acompanham.

  *Orb of Alchemy on a magic item: the bench only took it on a normal item. In the game it works on normal and magic
  items: the item becomes rare with 4 new modifiers, and the magic item's modifiers are not kept.*

- **Osso da aljava.** A aljava usava o Rib (o osso das armaduras). O osso dela é o **Jawbone**, o mesmo das armas: o
  texto do Jawbone diz "arma ou aljava". O presságio do lorde continua só em arma e bijuteria.

  *Quiver bone: quivers used the Rib (the armour bone). Their bone is the Jawbone, the same as weapons.*

- **Profanar o item cheio.** Com 3 prefixos e 3 sufixos, a bancada recusava o osso. No jogo o osso serve: **um
  modificador sai ao acaso** e o profanado entra. Com o Necromancy, sai um do lado do presságio; o fraturado nunca
  sai. Antes de gastar o osso, os modificadores que podem sair aparecem com o selo "pode sair", como no Chaos. E no
  item com a **Mark of the Abyssal Lord** (da Essence of the Abyss), o osso sempre tira a marca e põe o profanado no
  lugar dela.

  *Desecrating a full item: with 3 prefixes and 3 suffixes the bench refused the bone. In the game it works: a random
  modifier is removed and the desecrated one comes in (from the omen's side with Necromancy; never a fractured one).
  The modifiers at risk show the "may leave" badge first. On an item with the Mark of the Abyssal Lord, the bone
  always removes the mark and puts the desecrated modifier in its place.*

- **Bases com outro limite de prefixos e sufixos.** Toda base era 3 + 3. Agora a bancada lê o implícito da base: Dusk
  4 + 2, Gloam 2 + 4, Penumbra 5 + 1 e Tenebrous 1 + 5 (anel e amuleto); Lament e Twisted Amulet 2 + 3; Portent e
  Distorted Amulet 3 + 2; Absent Amulet 2 + 2. Vale no sorteio, no Exalted, nas essências, na profanação, no cartão do
  item ("2 de 4") e no Planejador (os alvos que cabem, as receitas e o melhor caminho). O item **mágico** continua com
  1 + 1 nessas bases: é o que o Craft of Exile faz, e não foi conferido no jogo.

  *Bases with a different prefix and suffix limit: every base was 3 + 3. The bench now reads the base's implicit (Dusk
  4 + 2, Gloam 2 + 4, Penumbra 5 + 1, Tenebrous 1 + 5, Lament and Twisted 2 + 3, Portent and Distorted 3 + 2, Absent
  2 + 2), on the bench and in the Planner. Magic items stay at 1 + 1 on these bases; not checked in-game.*

O que ficou como estava, por falta de fonte para decidir: a revelação com chances iguais (o Craft of Exile sorteia
pelos pesos), o corte seco do osso Ancient, o Omen of Light no item sem profanado e o Necromancy de um lado cheio num
item que ainda tem vaga do outro ([funcionalidades/craft.md](../funcionalidades/craft.md), "Regras implementadas" e "O
que conferir no jogo").

## Corrigido (para quem mantém o app)

- **O importador do Craft voltou a ler o PoE2DB**, que em 22/12/2026 mudou as páginas: os soquetáveis vêm numa lista por
  tipo, e o `Code` das essências sumiu. Sem o conserto, a próxima importação deixaria as classes sem nenhuma runa e as
  armadilhas sem o português de 8 essências e 5 ligas.

## Para quem mexe no código

- **`craft::side_cap`, `side_caps` e `mods_cap`** (`gde-core/src/craft/mod.rs`) dão o limite de cada lado e o total
  pela base e pela raridade; o `max_per_side` continua sendo o da base comum. Quem conta vaga usa as novas.
- **`plan::check` recebe a base**, e o `{n}` da `plan.check.sideFull` passou a ser o limite do lado (era a quantidade
  de alvos). O `ItemView::max` virou um par (prefixos, sufixos).
- **`craft::removal_candidates`** responde também pelo osso (item cheio ou com a marca).
- Chave nova nos dois idiomas: `craft.err.needNormalOrMagic`. Onze testes novos no `gde-core`
  ([funcionalidades/craft.md](../funcionalidades/craft.md), a tabela de testes).
