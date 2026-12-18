# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.21](v0.9.21.md):

## Mudanças

- **A aba Builds está oculta de novo**, a pedido do mantenedor (já tinha ficado de 02/12 a 10/12/2026). Sai do
  cabeçalho, mas o catálogo e as suas favoritas ficam guardados para quando ela voltar. A **Minha build** continua: sem a
  aba Builds, o convite perde o "Escolher na aba Builds" e o "Como seguir uma build" deixa de citá-la. Seguir pelo código
  ou link colado, pelas builds do seu PoB2 ou pelas guardadas não muda. Conferido pelos testes, pelo clippy e pela
  captura da tela, **não dentro do jogo**.

  *The Builds tab is hidden again, at the maintainer's request (it already was from 12/02 to 12/10/2026). It leaves the
  header, but the catalog and your favorites stay saved for when it comes back. **My build** stays: without the Builds
  tab, its invite loses "Pick one in the Builds tab" and "How to follow a build" no longer mentions it. Following by a
  pasted code or link, from your PoB2 builds or from the saved ones does not change. Checked by tests and screenshots,
  **not in-game**.*

## Correções

- **Quadrado preto por cima do jogo depois do popup do item ou do waystone** (Windows, e no Linux o caminho do X11): com
  a omnikey (`Caps Lock`), quando o popup aparecia e sumia no mesmo instante (o mouse já saindo, o jogo perdendo o foco),
  a janela dele podia ficar na tela, preta e vazia, até o Guia fechar. O pedido de fechar chegava antes de a janela
  existir, e a biblioteca de janelas o esquecia; agora, ao terminar de abrir, a janela que já não tem dono fecha na hora.
  Vale para todos os overlays que abrem e fecham (o popup, os menus, a janela de preço, os widgets). Visto no Windows em
  18/12/2026; conferido pelos testes, **não dentro do jogo**.

  *Black square over the game after the item or waystone popup (Windows, and the X11 path on Linux): with the omnikey
  (`Caps Lock`), when the popup showed and hid in the same instant, its window could stay on screen, black and empty,
  until the Guide closed. The close request arrived before the window existed and the windowing library dropped it; now
  a window that has no owner when it finishes opening is closed right away. Checked by tests, **not in-game**.*
