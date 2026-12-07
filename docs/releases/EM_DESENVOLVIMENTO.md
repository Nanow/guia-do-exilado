# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.1](v0.9.1.md):

- **Mapas: três modificadores que não rolam mais na liga Runes of Aldur (0.5) saíram das buscas.** O de monstros
  raros com modificador a mais, o de projéteis e o de área de efeito ainda estão no poe2db, mas nenhuma pedra-guia
  anunciada na liga os tem. Com o primeiro marcado, "Buscar no site de trade" achava 0 pedras-guia. Agora os três
  ficam junto dos modificadores de versões antigas: escondidos no catálogo e fora da regex e da busca no site. O
  modelo "Raros" ficou com a raridade de monstros e o pack size. Os outros 32 foram conferidos no site de trade em
  06/12/2026. Ainda não testado com o Guia aberto no jogo.
- **Windows: o menu de macros ou de regex não fecha mais quando outro programa vem para a frente.** As teclas dele
  voltam ao outro programa, e o menu fica à vista até a escolha, o atalho de novo ou os 15 s sem escolha. De volta ao
  jogo, as teclas são do menu de novo. Conferido em 07/12/2026 com o jogo na tela de login; dentro de uma partida, não.
  No Linux nada muda: lá o menu pega o teclado e fecha.
- **Checagem de preço: o "Trade ↗" do câmbio volta a ter endereço.** O site devolve a busca de câmbio num formato que o
  app recusava (com `-` e `_`), e o botão não abria nada. Agora abre a mesma busca no site, como o da busca de itens. O
  endereço foi montado com uma busca de verdade do site em 07/12/2026, mas não foi aberto num navegador.
- **"Soquetes" virou o nome do jogo.** O Craft, o gerador de Regex, a janela de preço e o guia de craft diziam
  "soquete", que não é o nome oficial. Agora dizem "Encaixes" com o jogo em português e "Sockets" com o jogo em inglês,
  como o PoE2DB e o próprio jogo.
