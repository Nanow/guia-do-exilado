# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.18](v0.9.18.md):

## Correções

- **PoB2 → Comparar: o lado Sai inteiro com item raro ou único.** O item que a build usa hoje aparecia só com o nome, em
  branco, sem os modificadores, quando era raro ou único (o caso da maioria). O PoB2 chama esses itens de "Título, Base"
  ("Hate Guardian, Runeforged Leatherbound Hood"), e a build salva traz o título e a base em linhas separadas: o Guia
  achava que a build tinha mudado desde a conta. Agora os dois nomes se reconhecem, e o lado Sai mostra a cor da
  raridade, a figura, os implícitos e os explícitos, como o lado Entra. O mágico e o comum já apareciam inteiros.
