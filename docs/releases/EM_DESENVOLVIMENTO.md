# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Melhorado

- **Buscar upgrade não traz mais o item que a build não consegue usar por causa do item de hoje.** Quando o item do
  slot dá um atributo que outro item ou uma gema pede (um amuleto com +37 de Inteligência numa build que precisa de 93
  e, sem ele, fica com 59), a busca exige que o novo dê o que falta (34), no total do atributo. Antes, todo anúncio vinha
  como "piora" pelo requisito; na mesma build, os 10 amuletos simulados passaram a melhorar a build. A tela diz o que foi
  exigido e por quê, e vale com "Só o que a build consegue usar" ligado (o de fábrica): desligado, busca sem isso.

## Corrigido

- **Buscar upgrade de amuleto, anel, cinto e aljava voltava vazio.** Com "Só o que a build consegue usar" ligado (o de
  fábrica), a busca levava ao site a Força, a Destreza e a Inteligência da build como limite de requisito, e o site tira
  da busca todo item sem requisito de atributo, que é o caso desses quatro: 10.000 amuletos sem o filtro, nenhum com ele
  (medido em 15/12/2026). Agora eles vão só com o nível (abaixo do 80, como antes); os outros slots não mudam.
