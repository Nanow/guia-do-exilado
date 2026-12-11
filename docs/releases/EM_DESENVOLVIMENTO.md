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
