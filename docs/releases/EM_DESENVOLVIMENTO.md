# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.13](v0.9.13.md):

## PoB2: o comparador e a busca de upgrade mais rápidos

- **A comparação não calcula mais o Full DPS**, que o card e o Comparar não mostram: o PoB2 refazia a conta de todas as
  habilidades marcadas para ele em cada item. Em quem usa o Full DPS, cada comparação ficou 4 a 7 vezes mais rápida
  (32 a 72 ms → 6 a 11 ms, medido com uma build de nível de mapas); nas outras builds, nada muda. Os números do card são
  os mesmos.
- **Buscar upgrade de novo no mesmo slot** (outro preço, outra página) não refaz os pesos do PoB2, que levam de 0,2 a
  3 s. A build salva de novo no PoB2, outra habilidade principal, outro item ou outros pesos contam de novo.
- **Cada anúncio da busca é calculado só no slot buscado:** um anel deixou de ser calculado também no outro anel, e
  uma joia em todos os encaixes (o anel 6,5 → 3,5 ms; a joia 10 → 3,7 ms).
- Medido no Windows, com o PoB2 0.24.0. **Não usado no jogo**, nem com o PoB2 0.23.1 do Linux, nem numa busca inteira
  contra o site de trade.

## Windows: o motor do PoB2 com menos memória

- **O motor do PoB2 com uns 150 MB a menos.** O processo que calcula com o PoB2 (o Comparar, o card no jogo e
  o Buscar upgrade) ficava em 360 a 440 MB parado com uma build de verdade, mas só uns 130 MB eram dados do PoB2: o resto
  era memória já solta que o Windows guardava. O `.exe` agora liga o "segment heap" do Windows 10 2004 em diante, que a
  devolve ao sistema: o motor parado fica em 204 a 248 MB, com os mesmos tempos. O app e os overlays não mudaram.
  Medido sem o jogo (docs/OTIMIZACAO.md, rodada de 11/12/2026).

  *The PoB2 engine uses about 150 MB less. The process that runs PoB2 (Compare, the in-game card and Search
  upgrade) sat at 360 to 440 MB when idle with a real build, but only about 130 MB of it was PoB2 data: the rest was
  freed memory that Windows kept. The `.exe` now turns on the Windows "segment heap" (Windows 10 2004 and later), which
  hands it back to the system: the idle engine stays at 204 to 248 MB, with the same timings. The app and the overlays
  are unchanged. Measured without the game.*

## Ferramentas: Alarmes, Notas e Trocas redesenhados

As três subtelas seguem o canvas "Alarmes, notas e trocas" (11/12/2026), com as escolhas de fábrica dele.

- **Alarmes.** No alto, o estado do som e do alarme por cima do jogo, com o caminho para os Ajustes (sai o cartão do
  rodapé). O alarme que tocou vira uma faixa "Tempo encerrado" com **Repetir** e **Dispensar**, os mesmos do widget no
  jogo. O tempo é grande e se digita ou se ajusta com a roda do mouse; os atalhos de 1 a 30 min ficam ao lado. Os
  **alarmes salvos começam com um clique** (editar e apagar aparecem com o mouse em cima), e "Guardar este tempo em Meus
  alarmes" salva o tempo de agora. Os que estão correndo têm um **anel do tempo que falta** e dizem a hora em que tocam
  ("toca às 21:15"); o pausado diz de quanto era. O cronômetro ganhou um cartão próprio.
- **Notas.** **Objetivos e anotações lado a lado**, o título como cabeçalho, "Fixada no jogo" como botão e o objetivo
  feito riscado (a lixeira dele aparece com o mouse em cima). Na lista, as fixadas primeiro ("Fixadas no jogo") e o
  progresso de cada nota (1/4). O **Nova nota** mostra os modelos no lugar da nota aberta, cada um dizendo o que traz.
- **Trocas.** A sua oferta e a referência lado a lado; o **veredito grande** ("13,3% melhor que a referência") com uma
  **régua de −30% a +30%**. No diário, o **saldo de cada moeda em cartões**, com o ícone, quanto entrou e quanto saiu;
  Vendi e Comprei em botões; as trocas **agrupadas por dia** ("Hoje"); os números com vírgula em português.
- Conferido no Windows por testes e pelo modo captura, nos dois idiomas. **Não usado clicando na janela nem dentro do
  jogo**, nem visto no Linux.

  *Tools: Alarms, Notes and Trades redesigned. Alarms: the header shows the sound and over-the-game state and links to
  Settings; a finished alarm becomes a "Time is up" strip with Repeat and Dismiss; the big time is typed or scrolled;
  saved alarms start with one click; running ones show a ring of the time left and "rings at 9:15 PM"; the stopwatch has
  its own card. Notes: goals and notes side by side, the title as a heading, "Pinned over the game" as a button, done
  goals struck through; the list shows pinned notes first and each note's progress; New note shows the templates, each
  saying what it brings. Trades: your offer and the reference side by side, a big verdict with a −30% to +30% ruler; the
  log shows each currency's balance in cards (what came in and went out), Sold/Bought as buttons, trades grouped by day,
  and decimal commas in Portuguese. Checked on Windows by tests and screenshots, not used in-game.*
