# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Novo: o preço dos únicos pelo poe.ninja

- **`Ctrl+Alt+D` num único:** a janela mostra o preço do poe.ninja, sem buscar no site de trade: o valor em destaque,
  quantos estão à venda, o mini-gráfico e a variação dos 7 dias. Um clique no preço abre a página do único no poe.ninja;
  o **Pesquisar** busca os anúncios no site, como antes.
- **`Ctrl+D` num único:** a busca no site e a edição dos filtros de sempre, com o preço do poe.ninja numa linha em cima.
- O preço é o do único naquela base (a mesma arma numa base `Runeforged` tem outro preço) e não olha o valor dos
  modificadores. Item corrompido ganha um aviso: o poe.ninja só tem o preço sem corrupção.
- **Único não identificado:** no `Ctrl+Alt+D`, cada opção de "Qual único?" vem com o preço do poe.ninja.
- Sem o único no poe.ninja (ou sem resposta dele), o `Ctrl+Alt+D` busca no site, como antes, e diz por quê.
- Pela rede: um pedido ao poe.ninja por tipo de único (armas, armaduras, acessórios…), só com a liga, guardado por 30 min.

Conferido pelos testes e pelas capturas do exemplo `preco`; **nada usado no jogo**. Detalhes em
[../funcionalidades/checagem-preco.md](../funcionalidades/checagem-preco.md), "Único: o preço do poe.ninja".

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
