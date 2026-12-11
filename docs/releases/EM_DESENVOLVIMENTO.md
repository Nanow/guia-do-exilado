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
