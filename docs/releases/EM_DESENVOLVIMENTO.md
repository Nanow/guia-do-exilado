# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.24](v0.9.24.md): a checagem de 22/12/2026, **quatro regras da bancada do Craft corrigidas** e a
checagem de 26/12/2026, com o que a **1.0.1 do jogo** (23/12/2026) e o **PoB2 0.28** trouxeram. As checagens foram
conferidas pelos testes, pelas capturas da bancada e, a de 26/12, também com o PoB2 0.28.1 instalado e com buscas de
verdade no site de trade; as regras, só pelos testes. **Nada foi conferido dentro do jogo.**

As quatro regras saíram de uma comparação, em 22/12/2026, com o emulador do Craft of Exile (que é fechado: só serviu de
segunda opinião) e foram confirmadas no PoE2DB antes de entrar.

## Novo

- **Craft: 23 soquetáveis a mais em 11 classes de arma** (arcos, bestas, adagas, maças, espadas, bordões, lanças,
  talismãs e armadilhas): os núcleos d'alma de Jiquani, os ídolos do Mártir, do Fariseu e do Adulador, as runas de
  Aldur (Paixão, Sopro, Ira e Traição), a Runa da Libertação, a Runa da Vitalidade e o Poder de Thrud, que o PoE2DB
  agora lista para essas classes. As varinhas e os cajados já os tinham.
- **2 nomes em português** que apareciam em inglês: a gema Reflection (Reflexão) e o único Echo of Kalandra (Eco de
  Kalandra).

Da checagem de 26/12/2026:

- **PoB2 0.28.0 e 0.28.1 conferidos.** O aviso de versão não conferida some para quem atualizou o PoB2. Os números
  mudam um pouco em relação aos da 0.27.0, como em toda versão dele; os itens lidos, os slots e os erros são os mesmos.
  Uma coisa não depende do Guia: o PoB2 0.28 veio sem os pesos dos modificadores de escudo e com poucos dos de bordão,
  e a **busca de upgrades de escudo** não tem o que buscar até ele corrigir (o Guia avisa; exigir um modificador na
  busca continua funcionando).
- **Craft com a 1.0.1 do jogo** (PoE2DB, 26/12/2026):
  - o **Bloodvial of Eldra** agora serve nos três escudos, no broquel e no foco, e o **Bloodvial of Komaki**, no
    cetro: a aba Bloodmarks aparece nessas seis classes (eram 40, são 46; só a aljava não tem);
  - **27 bases novas**: os amuletos Enriched Crimson e Enriched Bloodstone e 25 bases Runeforged e Runemastered de
    armadura, escudo, adaga, espada e besta;
  - as essências **Bloodbound Essence** (11 classes de arma) e **Essence of the Sanguar** (varinhas e cajados), o
    **Bat Idol** (botas e cetro) e a runa **Legacy of Aegis Aurora** (escudos);
  - o sufixo novo do cetro, "Surpassing Chance to gain a Puppet Master stack" (dois tiers, com peso estimado);
  - os valores que a 1.0.1 mudou: o dano elemental e de caos dos anéis, o dano de magia dos amuletos, os requisitos
    dos peitorais de nível 54 ou mais e a Salvaguarda Rúnica de várias bases. Nos escudos, as runas passam a ter os
    valores da 1.0.
- **Regex de vendedor:** a opção "Puppet Master stack" (cetro), em Cargas e mecânicas de habilidade.
- **Runas na checagem de preço** (Exiled Exchange 2 1.0.104): quatro "Legacy of" novas no editor de runas (Aegis
  Aurora, Bluetongue, Greentusk e Seske's Spoon), e cinco que já existiam e não apareciam nele por falta de efeito
  (Elevore, Gatecrasher, Redbeak, The Fallen Formation e Wulfsbane). O Bristleboar ganhou o segundo efeito.
- **2 gemas de suporte da 1.0.1** na Minha build, com a cor e o tipo certos: Scattered Fragments e Toxic Residue.
- **39 nomes em português** que apareciam em inglês: Resina Sanguar, Segmento Sanguar e Óleo Sanguar (as três moedas
  que a 1.0.0c renomeou), Marca de Silas, Ídolo do Morcego, Essência dos Sanguar, Essência Impelida pelo Sangue, os
  únicos Goldshaper, Gatecrasher, Zalatl's Ire e Anoint in Blood, 26 bases da 1.0.1 e as gemas Exsanguinate e
  Stormhunt.
- **35 figuras** de itens da 1.0.1 na janela de preço e na Economia.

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

Da checagem de 26/12/2026:

- **Busca de upgrades do Targe com o PoB2 0.28.** O PoB2 0.28.0 e o 0.28.1 mandam a busca do Targe para a categoria
  dos focos do site de trade. O Guia corrige a categoria antes de buscar.

  *Upgrade search for Targes with PoB2 0.28: PoB2 0.28.0 and 0.28.1 send the Targe search to the trade site's focus
  category. The Guia fixes the category before searching.*

- **Runas com o tempo em milissegundos.** O efeito "Companions gain Onslaught for # seconds" (Carved Majesty)
  aparecia no editor de runas com 4000 segundos, porque a fonte dá esse número em milissegundos. O site de trade espera
  segundos (conferido em 26/12/2026: com 4000 não acha nada, com 4 acha). Agora são 4 segundos, e os dois efeitos novos
  do mesmo tipo (Wulfsbane e Greentusk) já entram certos.

  *Runes with a duration in milliseconds: one rune effect showed 4000 seconds (the source gives milliseconds). The
  trade site expects seconds; it is now 4.*

- **Cinco nomes em português que o jogo mudou**, como o PoE2DB e o site de trade em português escrevem hoje: Espada do
  Santuário (era Lâmina do Santuário), Armadilha de Trava (era Armadilha de Grampos), Armadura de Revestimento
  Runiforjada, Jaqueta do Justiceiro Runiforjada e Veste Umbral Runiforjada (as três estavam com o nome de outra
  base). Com o nome antigo, o item copiado de um jogo em português podia não ser reconhecido.

  *Five Portuguese names changed to what the game uses today.*

- **Chefe do mapa Mausoleum:** Ravaging Blightfiend. A 1.0.1 do jogo tirou a parte do Blighted Core, que o app ainda
  mostrava.

  *Mausoleum map boss: Ravaging Blightfiend (patch 1.0.1 removed the Blighted Core part).*

- **Craft, textos e bases que a fonte corrigiu:** a base Runemastered Reckoner Jacket (aparecia como Runemastered
  Torment Jacket) e a Runeforged Exquisite Vest, que passou para as armaduras de Destreza; nos três escudos, a runa
  Legacy of Eyes of the Runefather (aparecia com o nome antigo, Legacy of A Worthy Foe) e sete linhas do Orb of
  Sacrifice que eram de joia. Em português: os números da Runemastered Studded Boots, a penalidade "reduzida" do
  profanado das espadas e a habilidade que a base concede ("Concede Habilidade: Aparar", "Erguer Escudo"), que
  aparecia em inglês em broquéis, espadas e escudos. O título "Orb of Sacrifice" da aba Outros agora é o do item de
  cada lugar (Orbe do Sacrifício de Yaomac nas armas, de Kopec nas armaduras, de Kamasa nas bijuterias).

  *Craft: base names, shield rune names and Portuguese texts fixed at the source.*

O que ficou como estava, por falta de fonte para decidir: a revelação com chances iguais (o Craft of Exile sorteia
pelos pesos), o corte seco do osso Ancient, o Omen of Light no item sem profanado e o Necromancy de um lado cheio num
item que ainda tem vaga do outro ([funcionalidades/craft.md](../funcionalidades/craft.md), "Regras implementadas" e "O
que conferir no jogo").

## Corrigido (para quem mantém o app)

- **O importador do Craft voltou a ler o PoE2DB**, que em 22/12/2026 mudou as páginas: os soquetáveis vêm numa lista por
  tipo, e o `Code` das essências sumiu. Sem o conserto, a próxima importação deixaria as classes sem nenhuma runa e as
  armadilhas sem o português de 8 essências e 5 ligas.
- **O importador do Craft guarda sozinho o que a página ainda não tem** (26/12/2026): os três escudos pegam da página
  tudo menos os modificadores, que continuam os de antes enquanto a calculadora do PoE2DB estiver incompleta
  (`MODIFICADORES_DE_ANTES`); e a linha que a página em português passou a mandar em inglês fica com o português de
  antes (`portugues_de_antes`; 24 linhas depois da 1.0.1). O resumo de cada classe avisa.
- **O importador das runas** converte para segundos o efeito que a fonte dá em milissegundos e tem sete filtros do site
  de trade a mais (`FILTROS`), cada um conferido com uma busca de verdade.
- **O importador dos nomes** espera até 180 s por página (eram 60 s; a página das gemas de suporte do PoE2DB passou de
  4 MB e o comando `nomes` parava nela), recusa o item fora de uso que o título da página traz sem colchetes
  (`DNT-UNUSED ...`) e não deixa mais de fora a Sanguar Resin, a Thread e o Oil.

## Para quem mexe no código

- **`craft::side_cap`, `side_caps` e `mods_cap`** (`gde-core/src/craft/mod.rs`) dão o limite de cada lado e o total
  pela base e pela raridade; o `max_per_side` continua sendo o da base comum. Quem conta vaga usa as novas.
- **`plan::check` recebe a base**, e o `{n}` da `plan.check.sideFull` passou a ser o limite do lado (era a quantidade
  de alvos). O `ItemView::max` virou um par (prefixos, sufixos).
- **`craft::removal_candidates`** responde também pelo osso (item cheio ou com a marca).
- Chave nova nos dois idiomas: `craft.err.needNormalOrMagic`. Onze testes novos no `gde-core`
  ([funcionalidades/craft.md](../funcionalidades/craft.md), a tabela de testes).
