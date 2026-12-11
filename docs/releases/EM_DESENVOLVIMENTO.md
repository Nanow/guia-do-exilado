# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.13](v0.9.13.md):

- **Windows: o motor do PoB2 com uns 150 MB a menos.** O processo que calcula com o PoB2 (o Comparar, o card no jogo e
  o Buscar upgrade) ficava em 360 a 440 MB parado com uma build de verdade, mas só uns 130 MB eram dados do PoB2: o resto
  era memória já solta que o Windows guardava. O `.exe` agora liga o "segment heap" do Windows 10 2004 em diante, que a
  devolve ao sistema: o motor parado fica em 204 a 248 MB, com os mesmos tempos. O app e os overlays não mudaram.
  Medido sem o jogo (docs/OTIMIZACAO.md, rodada de 11/12/2026).

  *Windows: the PoB2 engine uses about 150 MB less. The process that runs PoB2 (Compare, the in-game card and Search
  upgrade) sat at 360 to 440 MB when idle with a real build, but only about 130 MB of it was PoB2 data: the rest was
  freed memory that Windows kept. The `.exe` now turns on the Windows "segment heap" (Windows 10 2004 and later), which
  hands it back to the system: the idle engine stays at 204 to 248 MB, with the same timings. The app and the overlays
  are unchanged. Measured without the game.*
