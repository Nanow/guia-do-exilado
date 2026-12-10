# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.10](v0.9.10.md):

## A janela volta onde estava

- **Fechar a janela (o X, que deixa o Guia na bandeja) e abrir de novo traz a janela no mesmo lugar e do mesmo
  tamanho.** Antes ela voltava do tamanho certo, mas no lugar que o Windows escolhe para toda janela nova (um pouco mais
  abaixo e à direita a cada vez): depois de maximizar ou de aumentar a janela, ela voltava passando da borda da tela.
- **Maximizada ao fechar, maximizada ao abrir**, no mesmo monitor; desmaximizando, ela volta ao tamanho de antes. O
  tamanho da tela inteira não conta mais como "o tamanho em que o jogador deixou a janela".
- No Windows o lugar vem do próprio sistema (`GetWindowPlacement`), em pixels de verdade: vale também com monitores de
  escalas diferentes, e se o monitor onde ela estava foi desligado, o Windows a traz para a tela. A janela nova nasce
  escondida e só aparece já no lugar.
- Vale enquanto o Guia está aberto: o lugar não vai para a config, e ao abrir o app de novo a janela nasce onde o
  Windows quiser, como antes.

*Closing the window (X, which keeps the Guide in the tray) and opening it again now brings it back in the same place and
size, maximized if it was maximized. Before, after maximizing or enlarging it, it came back spilling past the screen
edge.*

Conferido no Windows com o app de verdade (uma cópia com outra pasta de dados, a janela movida, redimensionada e
maximizada por um script, fechada pelo X e reaberta): nos três casos ela voltou ao mesmo retângulo, maximizada quando
estava. No Linux o lugar fica com o compositor (no Wayland o app nem sabe onde a janela está); lá muda só o tamanho
depois de maximizar e a volta maximizada, que **não foram testados no Linux**. Nada usado no jogo.
