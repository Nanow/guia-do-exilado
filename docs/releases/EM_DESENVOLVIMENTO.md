# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.4](v0.9.4.md):

## Aba PoB2: a figura do item nos resultados do Buscar upgrade (09/12/2026), sem teste no jogo

Na 0.9.4, os resultados da busca de upgrades mostravam só o texto de cada anúncio. Agora cada anúncio da lista vem
com a figura do item, e o anúncio escolhido com a figura grande em cima do texto, pelo mesmo caminho do Comparar (o
único pelo nome, os outros pela base, o mágico pela base dentro do nome). Item sem figura conhecida fica só com o nome.
Conferido em captura pelo exemplo `pob_upgrade` (anúncios inventados, sem rede).
