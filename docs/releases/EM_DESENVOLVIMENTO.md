# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Craft

- **O número fixo do tier não aparece mais antes de escolher o tier.** Modificador com número fixo em cada tier, sem faixa
  (`+4 to Level of all Spell Skills`, `25% increased Movement Speed`, `+2% to Maximum Fire Resistance`), saía na pool da
  bancada, na busca do Planejador e nas chances com o número do primeiro tier. Agora sai `+# to Level of all Spell Skills`:
  o número que muda de um tier para outro vira `#`, e o tipo tem um texto só (no tier com singular e plural, o do tier mais
  alto). Quando o tipo tem um tier só, o número fica (`+1 to Level of all Projectile Skills` na aljava).

*Craft: a modifier with a fixed number per tier (no range) no longer shows the first tier's number in the bench pool, the
Planner search and the odds before a tier is chosen; it reads `+# to Level of all Spell Skills`.*
