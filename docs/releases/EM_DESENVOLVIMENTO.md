# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.4](v0.9.4.md):

## Aba PoB2: a figura do item nos resultados do Buscar upgrade (09/12/2026), sem teste no jogo

Na 0.9.4, os resultados da busca de upgrades mostravam só o texto de cada anúncio. Agora cada anúncio da lista vem
com a figura do item, e o anúncio escolhido com a figura grande em cima do texto, pelo mesmo caminho do Comparar (o
único pelo nome, os outros pela base, o mágico pela base dentro do nome). Item sem figura conhecida fica só com o nome.
Conferido em captura pelo exemplo `pob_upgrade` (anúncios inventados, sem rede).

## Correções vindas do `upstream` (09/12/2026, PR #67), sem teste no jogo

- Checagem de preço: o item Normal procura pela base, tirada do nome (antes a busca achava anúncios de qualquer base).
- Cliente em português: "Item Rompido", as marcas em inglês dentro do texto em português, "Resta(m) N utilização(ões)" e
  a base do item mágico pelo nome.
- Mapas: "Buscar no site de trade" também copia a regex da aba.
- Craft: um "+" em cada tier aberto da aba Pool põe o modificador no item sem gastar moeda ("Posto à mão" no histórico).
- Janela de preço: o valor longo ("12.500") não encosta mais no ponto de presença.

## Campanha: o cronômetro recomeça com o personagem recriado (09/12/2026), sem teste no jogo

A run do cronômetro guarda o dono (o personagem). Quem apaga o personagem e cria outro (com o mesmo nome ou não) não
precisa mais zerar à mão: no nível 1 ou 2 do Ato 1, com a run já andando (10 min de jogo, 20 min desde o começo, o Ato 1
já passado ou a volta à primeira área vindo de fora dele), a campanha recomeça, a run interrompida vai para o histórico
e a nova aproveita até 10 min já jogados. Um nome novo numa run que acabou de começar só vira o dono, e os outros
personagens do grupo não mexem em nada. Regra do `upstream` (`timer-reset.ts`, MIT). Testes no `gde-core` com os casos
dele; ainda não conferido recriando um personagem.

## Checagem de preço: Ctrl+D e Ctrl+Alt+D trocados (09/12/2026), sem teste no jogo

A pedido do mantenedor, as teclas de fábrica trocaram de lugar: o `Ctrl+D` agora abre a janela que fica na tela, com a
escolha do plano (a busca mais solta), e o `Ctrl+Alt+D` a que fecha sozinha ao afastar o mouse, com tudo marcado. O
`scripts/atalhos-cosmic.py` registra as novas na primeira vez que roda. Quem já usava o Guia tem as teclas gravadas no
`config.json` e continua com as antigas: para trocar, Configurações → Atalhos (grupo Checagem de preço); no COSMIC,
`python3 -I scripts/atalhos-cosmic.py priceCheck=Ctrl+Alt+D priceLocked=Ctrl+D`.

## Configurações: busca (09/12/2026)

Um campo em cima do menu lateral (Ctrl+F leva o cursor até ele; Esc limpa). Acha a linha pelo nome da seção, do grupo,
do rótulo ou da explicação, no idioma da interface, sem diferença de maiúscula e de acento, com todas as palavras; o
clique no resultado abre a seção. Conferido em captura nos dois idiomas pelo exemplo `configuracoes`.
