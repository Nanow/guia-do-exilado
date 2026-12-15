# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.19](v0.9.19.md):

## O preço dos únicos pelo poe.ninja (15/12/2026)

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
