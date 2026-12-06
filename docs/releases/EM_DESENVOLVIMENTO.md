# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.0](v0.9.0.md):

- **Checagem de preço: dá para digitar os números no `Ctrl+Alt+D`.** Um clique no número abre o campo com o valor de agora
  marcado; Enter confirma, Esc desiste, e clicar em outra coisa fica com o que foi digitado. Só enquanto o campo está aberto
  as teclas de um número deixam de ir ao jogo (no Windows, como as do menu de macros; no Linux, a janela pega o teclado).
  No `Ctrl+D` e no X11 (GNOME), continua só com a roda, o − e o +. Ainda não testado dentro do jogo.
- **A janela principal muda de tamanho pelas bordas.** Ela não tem moldura, e no Windows não havia borda nenhuma para
  puxar: só dava pelo teclado (Win+setas, Alt+Espaço → Tamanho). Agora as quatro bordas e os quatro cantos puxam, com a
  seta do sistema no cursor; maximizada, a janela fica sem elas. Testado pelo mantenedor no Windows em 06/12/2026; no
  Linux (COSMIC), ainda não.
