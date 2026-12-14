# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.17](v0.9.17.md):

## PoB2 → Buscar upgrade: o que o item precisa ter

- **Modificadores exigidos.** Na busca de upgrades, o jogador diz o que o item precisa ter, mesmo que não conte no DPS ou no
  EHP (velocidade de movimento, raridade de itens encontrados, menos congelamento): **O item precisa ter**, embaixo dos
  filtros. A lista de cada slot vem dos dados do PoE2DB, com os tiers do jogo, e o mínimo anda de tier em tier. Dá para
  exigir todos ou pelo menos alguns, e um botão exige de uma vez o que o item de hoje já tem. A escolha fica guardada por
  slot e vale para todas as builds; até 10 por slot.
- **Nos resultados,** cada anúncio mostra o que tem do que foi exigido, e o escolhido compara com o item de hoje. Quando
  ninguém vende, a tela propõe o que ceder e busca de novo com um clique; o Guia não afrouxa sozinho o que o jogador exigiu.
- **Preço máximo em Orbe do Caos,** ao lado do Exaltado e do Divino. O site só traz anúncio com preço na moeda escolhida.

Conferido em 14/12/2026, no Windows, fora do jogo: os 589 pares de modificador e tipo de item da lista têm filtro no site de
trade; três buscas de verdade com o PoB2 0.26.0 e uma build da 1.0 (com preço em Caos, com "pelo menos 2 de 4" e com o
"reduced", que o site guarda com o sinal trocado) trouxeram só anúncios com o que foi exigido; 1.813 testes passando (5
ignorados) e o clippy limpo; as telas, em captura, nos dois idiomas (`cargo run -p gde-ui --example pob_aba`). A janela
aberta, clicando, e o jogo: não.
