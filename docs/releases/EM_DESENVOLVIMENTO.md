# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.16](v0.9.16.md):

## PoE2 1.0: o que as fontes trouxeram até 14/12

Em 14/12/2026 a GGG, o Exile-UI, o PoB2, o Exiled Exchange 2, o poe.ninja, o site de trade e o PoE2DB foram conferidos
de novo, e o que tinham de novo entrou no app. **Nada disto foi usado dentro do jogo.**

- **Runas da 1.0.** O editor de runas da checagem de preço (o que simula encaixar uma runa, um núcleo d'alma ou um
  ídolo no encaixe vazio) usa os valores da 1.0: até aqui eram os da 0.5. São 307 itens (eram 292). Entraram 18, entre
  eles três Ancient Runes (of Blades, of Extraction, of Mechanism), a Rune of Liberation, cinco Jiquani's Soul Cores e
  o Soul Core of Vizoma; saíram a Rune of Acrobatics e o Legacy of A Worthy Foe; e cerca de 60 mudaram de efeito (a
  Body Rune dá 60 de vida no lugar de 45, a Desert Rune dá 14% de dano extra de fogo no lugar de 8%).
- **Runas por tipo de escudo.** A runa que só vale em alguns escudos aparece só neles: o Idol of Greust, por exemplo,
  dá um efeito no Targe e outro no Tower Shield e no Crest Shield. A armadilha ganhou a runa dela (Ancient Rune of
  Mechanism).
- **Craft: bases dos escudos.** Tower Shields, Targes e Crest Shields passam a ter as bases da 1.0: 13 bases novas (dez
  Runeforged, o Runemastered Effigial Tower Shield, o Golden Flame e o Golden Shield), e os Targes concedem Parry, como
  o PoE2DB os mostra hoje. Os **modificadores continuam os da 0.5**: a lista que o PoE2DB publicou para dois deles
  está incompleta (ver abaixo).
- **Craft: cajados.** Saiu da lista de bases um item que não existe no jogo (`[DNT-UNUSED] Unused Staff`).
- **Craft: os Bloodvials.** Os quatro Bloodvials da liga viraram materiais da bancada, numa aba nova (Bloodmarks), nas
  40 classes que têm Bloodmark: Komaki nas armas, Eldra nas armaduras, Rithva no anel e no amuleto, Sevira no amuleto
  e no cinto. Com o Bloodvial na mão, cada sufixo do item vira um botão: o clique troca aquele sufixo por um
  Bloodmark da classe, que entra já fraturado, e a aba Chances mostra a chance de cada um. O item precisa de nível 65
  ou mais e não pode ter outro modificador fraturado. No jogo são dois passos (marcar o sufixo e reforjar o item); a
  bancada faz os dois de uma vez, e todo Bloodmark tem a mesma chance, porque o jogo não publica os pesos. **Os
  nomes e os textos dos Bloodmarks aparecem em inglês também com o jogo em português**, por enquanto.
- **PoB2 0.26.0.** O Path of Building 2 0.26.0 saiu em 14/12/2026 e foi conferido no mesmo dia, com o PoB2 instalado
  no Windows e três builds: a comparação, a lista de habilidades e a busca de upgrade funcionam como com a 0.25.0, e
  a faixa e o card deixam de avisar que a versão não foi conferida. Com ele, a busca de upgrade de uma adaga passou a
  pesar os modificadores próprios da arma (26 modificadores com ganho, onde a 0.25.0 achava 4); a mesma correção do
  PoB2 vale para garra, espada, machado e armadilha, que não foram medidos. **Depois de atualizar o PoB2, abra a build
  nele e salve de novo:** a faixa da aba PoB2 mostra os números gravados no arquivo, que são os da versão anterior, e
  a versão nova muda algumas contas (uma runa que dava 45 de vida passou a dar 60).
- **Nomes em português.** O app aprendeu o nome oficial em português de 58 únicos da 1.0 (Sable Edge, Cradle of Blood,
  Pale Sovereign's Demand...) e de 45 habilidades (Shadowstep, Arctic Cyclone...), para quem joga com o jogo em
  português.
- **Figuras.** 131 figuras novas: 128 de itens da 1.0 que o PoE2DB passou a ter (únicos, gemas, runas Legacy) e 3 de
  gemas de suporte de linhagem do poe.ninja (Sevira's Devotion, Sevira's Malice e Silas' Hunger). A janela de preço
  acha a figura de 174 itens a mais. Na bancada do Craft, 7 figuras para as bases novas dos escudos.
- **Para quem mantém.** O importador do Craft ganhou `--so-bases` (troca só as bases de uma classe, sem mexer nos
  modificadores), não traz mais a base que a página marca como fora do jogo (`[DNT...`) e mantém o implícito em
  português de antes quando a página em português o manda vazio e o inglês não mudou.

**O que continua de fora**, à espera de dados ou de decisão:

- **Os modificadores dos três escudos do Craft.** O PoE2DB publicou a calculadora de Tower Shields e de Targes, mas
  ela traz a mesma lista nas duas classes, sem os modificadores de armadura e de atributo e sem peso; a de Crest
  Shields está vazia. Trocar os modificadores de hoje por essa lista pioraria o simulador.
- **Nove runas "Legacy of"** (Elevore, Gatecrasher, Keeper of the Arc, Redbeak, Rondel de Ezo, Shiversting, The Fallen
  Formation, Winter's Bite e Wulfsbane) não aparecem no editor de runas: a fonte ainda não traz o filtro do site de
  trade para o efeito delas.
- **14 itens da 1.0 sem figura** no PoE2DB.
- O peso de verdade dos modificadores novos (e dos Bloodmarks), os Bloodmarks em português, o Bloodvial no
  Planejador, os Forgemarks na bancada, o chefe de 15 mapas novos, a ilustração dos Atos 5 e 6, as builds do catálogo, as gemas das duas classes novas e a
  missão da liga.

No jogo, desde a 0.9.16, saíram os hotfixes 7 e 8 da 1.0.0 (ajuste de dano e correção de travamentos): nenhum mexe em
dado do app.

*PoE2 1.0, what the sources had by 12/14/2026 (GGG, Exile-UI, PoB2, Exiled Exchange 2, poe.ninja, the trade site and
PoE2DB were checked again; none of it was used in game). The rune editor in the price check now uses the 1.0 values
(307 items, 18 new, about 60 with a changed effect), and a rune that only fits some shield types shows up only on
those. In Craft, the three shield classes got their 1.0 bases (13 new ones, and Targes grant Parry); their modifiers
are still the 0.5 ones, because the list PoE2DB published for two of them is incomplete (the same list for both
classes, without armour and attribute modifiers and without weights). The app learned the official Portuguese name of
58 new uniques and 45 skills, and 131 new item pictures were added. The four Bloodvials are now materials in the Craft
bench (a new Bloodmarks tab, in the 40 item classes that have Bloodmarks): with one in hand, click the suffix to
replace and a Bloodmark comes in its place, already fractured; the bench does the marking and the reforging in one
step, and every Bloodmark has the same chance, since the game's weights aren't public. Path of Building 2 0.26.0
(12/14/2026) was checked with the installed PoB2 and three builds: comparing, the skill list and the upgrade search
work as before, and the "version not checked" warning is gone for it; after updating PoB2, open your build in it and
save again, since the numbers stored in the build file are the old version's. Still missing: the shield modifiers, nine
"Legacy of" runes in the rune editor, pictures for 14 items, real weights for the new modifiers.*
