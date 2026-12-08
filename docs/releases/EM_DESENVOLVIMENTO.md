# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.3](v0.9.3.md):

## Craft: o Planejador (08/12/2026), sem teste no jogo

Uma subaba nova no Craft, ao lado da bancada, que continua como estava. O jogador cola o item copiado no jogo (botão
**Colar** ou **Ctrl+V**, com o Guia em foco), escolhe os modificadores que quer, com o tier mínimo, e o app diz o caminho
mais barato até eles:

- **Receitas:** cinco receitas comparadas por simulação, com o custo médio, a mediana, o "9 em 10 gastam até" e quantas
  bases novas cada uma gasta, da mais barata para a mais cara; os materiais sem cotação ganham um campo para o preço.
- **Melhor caminho:** a estratégia achada pelo próprio app, conferida pela simulação, com a comparação entre continuar o
  item colado e recomeçar numa base nova, e o caminho principal com o que fazer quando dá errado.
- **Abrir na bancada:** um craft de exemplo, seguindo a receita, vai para a bancada com o histórico.
- O preço da base nova é opcional (vazio, a base não tem valor). Nenhuma consulta nova: o Planejador usa as cotações que
  a bancada já tem.

Como funciona: [../funcionalidades/craft.md](../funcionalidades/craft.md), "Planejador". A leitura da área de
transferência com o Guia em foco está em [../POLITICAS_GGG.md](../POLITICAS_GGG.md), [../SEGURANCA.md](../SEGURANCA.md) e
[../PRIVACIDADE.md](../PRIVACIDADE.md). **Nada foi usado dentro do jogo**; o Colar no Linux (Wayland) não foi conferido.
