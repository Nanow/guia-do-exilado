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

## PoB2 → Buscar upgrade: proibir, encaixes vazios, espelhados e corrupção

- **O item não pode ter.** Na mesma lista de modificadores, o sinal de proibido tira da busca os itens com aquele
  modificador, em qualquer valor: serve para o que ocupa espaço no item e a build não aproveita. Até 5 por slot, guardados
  como os exigidos.
- **Encaixes de runa vazios.** Dá para pedir quantos encaixes o item precisa ter livres. O filtro do site conta também os que
  já têm runa, então o Guia confere cada anúncio, tira os cheios e baixa mais páginas da mesma busca para repor (até os 100
  anúncios que o site devolve). A tela diz quantos ficaram de fora.
- **Sem itens espelhados** e **Contar os modificadores de corrupção**, em Filtros avançados.
- Quando nada serve, as saídas também são pedir um encaixe a menos e deixar de proibir.

Conferido em 14/12/2026, no Windows, fora do jogo: três buscas de verdade com o PoB2 0.26.0 e uma build da 1.0. Com "1
encaixe vazio" nas botas, as 3 páginas pedidas davam 5 anúncios (25 cheios); repondo, 17 de 100. Com dois proibidos no
peitoral, nenhum anúncio veio com eles. 1.821 testes passando (5 ignorados) e o clippy limpo. As telas, em captura, nos dois
idiomas. A janela aberta, clicando, e o jogo: não.

## PoB2 → Buscar upgrade: o conjunto de armas, I ou II

- **Botões I e II em cima das duas armas** escolhem de qual conjunto é a arma que a busca troca (o III só aparece na build
  que tem o terceiro). Cada conjunto mostra a arma dele e guarda as escolhas dele. A busca começa no conjunto que a
  habilidade principal usa; antes, a lista mostrava o que estava aberto no PoB2, que podia ser o outro.
- Se a habilidade principal não usa o conjunto escolhido, trocar a arma não muda o DPS dela: a tela diz isso no lugar de
  buscar, e um botão abre a lista de habilidades, que agora mostra o conjunto das que só usam um.
- No Comparar e no card do jogo, a arma do segundo conjunto passa a ser "Weapon 1 (II)", no lugar do nome interno do PoB2
  ("Weapon 1 Swap").

Conferido em 14/12/2026, no Windows, fora do jogo: com o PoB2 0.26.0 e uma build da 1.0 cuja habilidade principal só usa o
II, o Guia e o PoB2 concordam nas 13 habilidades dela sobre o conjunto que cada uma usa; a busca no I para com o aviso, sem
ir ao site; a do II trouxe 10 adagas, todas melhores que a da build. 1.824 testes passando (6 ignorados) e o clippy limpo;
as telas, em captura, nos dois idiomas. O III foi só por teste, sem uma build real. A janela aberta, clicando, e o jogo: não.
