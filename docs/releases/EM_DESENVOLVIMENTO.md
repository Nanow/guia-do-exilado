# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.15](v0.9.15.md):

## PoE2 1.0: o que apareceu nos dois primeiros dias da liga

Em 12 e 13/12/2026 o Exile-UI (1.67.1), o poe.ninja, o site de trade e o PoE2DB foram conferidos de novo, e o que
tinham de novo entrou no app. **Nada disto foi usado dentro do jogo.**

- **Mapas.** O registro de mapas conhece os 17 mapas que chegaram com a 1.0: Academy, Amphitheatre, Archives, Ashlands,
  Asylum, Catacombs, Circuit, Colony, Divine Heights, Docks, Domes, Kingdom's Edge, Marooned, Overlook, Suburb, Trail e
  Urban Park. Antes, a passada por um deles não era gravada. O chefe só vem escrito em Ashlands e Trail.
- **Campanha, Atos 5 e 6.** A rota foi revista: onde fica cada chefe, as áreas em que vale destravar o waypoint e
  voltar depois, e os pontos opcionais com o que cada um dá (o baú do navio, o enigma das estátuas, o tabuleiro de
  xadrez, os sinos, os cofres). Três opcionais mudaram de passo, para o lugar em que o jogador chega até eles: Thrax
  (em Fallen Estates), o Heart of the Blight (pelo waypoint, a partir de Estate of the High Templar) e Armando (pelo
  painel de The Undercroft). Os dois atos continuam marcados como **rascunho**: ninguém os jogou com o guia aberto, e o
  que cada ponto opcional dá veio de uma lista que também pede conferência.
- **Bônus permanentes.** Os dois Books of Specialisation do Ato 6 foram confirmados (um ao derrotar Oriana, the
  Fractured, o outro com Doryani em The Ziggurat Refuge) e perderam o aviso de "visto só nos dados do jogo".
- **Economia.** Duas categorias novas, as da liga: **Verisium** (as ligas, os minérios, os brasões) e **Forgemarks &
  Bloodmarks** (os Bloodvials, os ouros, os ferros, os couros). São 15 categorias. A checagem de preço também passa a
  achar no poe.ninja o preço dos itens desses dois grupos.
- **Craft: preço das ligas.** As 13 ligas (Alloys) da bancada e do Planejador ganharam cotação: elas ficam na
  categoria Verisium do poe.ninja, que o Craft não pedia.
- **Craft: dados reimportados do PoE2DB (13/12).** As bases que concedem habilidade trazem isso escrito (o Parry dos
  broquéis e das espadas, a habilidade das armadilhas); as armadilhas ganharam os implícitos de corrupção e os da Orb
  of Sacrifice; e a aba Outros lista uma fonte nova, **Bloodmarks**: o que um Bloodvial põe no lugar de um sufixo. Ela
  só aparece listada, não se aplica no simulador, e quase toda em inglês, porque o PoE2DB em português ainda não a
  tem. Nenhum texto em português que o app já tinha se perdeu, e os pesos são os mesmos.
- **Ícones.** 25 figuras novas do poe.ninja (os três selos de Sevira, oito gemas de suporte de linhagem, três runas
  antigas e onze itens de Forgemarks & Bloodmarks).
- **Preços em Exalted.** A conversão para Divine, que na 0.9.15 saiu sem conferência, foi conferida com a resposta de
  verdade do poe.ninja para a liga hardcore, que ainda cota em Exalted (um teste guarda essa resposta).
- **Para quem mantém.** O importador do Exile-UI escreve os Atos 5 e 6 sempre com o nome oficial e o nível da área (o
  Exile-UI 1.67.1 os lista sem nível e com a grafia dele) e aproveita dele só o nível recomendado. O dos ícones aceita o
  endereço inteiro que o poe.ninja passou a mandar, guarda a figura que já vem em WebP e não baixa de novo o que o app
  já tem. O do Craft junta inglês e português primeiro pela posição e depois por família, lado, nível e números (a
  página em português tem linhas a mais, e só pela posição 248 modificadores ficariam sem tradução); lê a lista
  `bloodmark`; e, quando a página em inglês manda uma linha sem texto, fica com o texto de antes.

**O que continua de fora**, à espera de dados ou de decisão: os três escudos do Craft (o PoE2DB ainda não publicou a
calculadora deles), o peso de verdade dos modificadores novos, o Bloodvial como material da bancada (hoje os
Bloodmarks só aparecem listados), o chefe dos outros 15 mapas novos, a ilustração dos Atos 5 e 6, as builds do
catálogo, as gemas das duas classes novas e a missão da liga.

*PoE2 1.0, what showed up in the league's first two days (checked on 12/12 and 12/13/2026 against Exile-UI 1.67.1,
poe.ninja, the trade site and PoE2DB; none of it was used in game). The map log knows the 17 maps added in 1.0 (a run
in one of them was not recorded before). The Acts 5 and 6 route was revised: where each boss is, which waypoints to
unlock, and the optional spots with what each one gives; Thrax, the Heart of the Blight and Armando moved to the step
where the player actually reaches them. Both acts are still drafts. The two Act 6 Books of Specialisation were
confirmed. Economy has two new categories, Verisium and Forgemarks & Bloodmarks (15 in total), and the price check
finds poe.ninja prices for those items. In Craft, the 13 alloys now have a price, bases that grant a skill say so,
traps gained their corruption and Orb of Sacrifice implicits, and the Other tab lists a new source, Bloodmarks (listed
only, mostly in English for now). 25 new poe.ninja icons. The Exalted-to-Divine price conversion was checked against a
real poe.ninja reply. Still waiting on data: the three shield classes in Craft, real weights for the new modifiers,
and the Bloodvial as a bench material.*
