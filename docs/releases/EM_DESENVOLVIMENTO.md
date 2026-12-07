# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.1](v0.9.1.md):

- **Mapas: três modificadores que não rolam mais na liga Runes of Aldur (0.5) saíram das buscas.** O de monstros
  raros com modificador a mais, o de projéteis e o de área de efeito ainda estão no poe2db, mas nenhuma pedra-guia
  anunciada na liga os tem. Com o primeiro marcado, "Buscar no site de trade" achava 0 pedras-guia. Agora os três
  ficam junto dos modificadores de versões antigas: escondidos no catálogo e fora da regex e da busca no site. O
  modelo "Raros" ficou com a raridade de monstros e o pack size. Os outros 32 foram conferidos no site de trade em
  06/12/2026. Ainda não testado com o Guia aberto no jogo.
