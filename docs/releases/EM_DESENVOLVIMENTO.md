# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.3](v0.9.3.md):

## Craft: o Planejador (08/12/2026), sem teste no jogo

Uma subaba nova no Craft, ao lado da bancada, que continua como estava. O jogador cola o item copiado no jogo (botão
**Colar** ou **Ctrl+V**, com o Guia em foco), escolhe os modificadores que quer, com o tier mínimo, e o app diz o caminho
mais barato até eles:

- **Prioridade:** "Mais barato" ou "**Menos passos**". Com "Menos passos", o app procura o caminho com menos usos de
  material e bases novas, mesmo pagando mais, para fugir de craft com centenas de tentativas.
- **Receitas:** sete receitas comparadas por simulação, entre elas a **Profanação** (osso, presságios de lado e de
  lorde, Abyssal Echoes e a escolha na revelação) e o **presságio da mesma tag** (Homogenising), com o custo médio, o "9
  em 10 gastam até", os **passos em média**, o "9 em 10 terminam em até" e quantas bases novas cada uma gasta, na ordem
  da prioridade; abrir uma receita mostra a chance de terminar em até 10, 20 e 50 passos. Um alvo que só sai por
  profanação (exclusivo de lorde) agora pode ser pedido. Os materiais sem cotação ganham um campo para o preço.
- **Tags dos modificadores**, como no Craft of Exile: a busca, os alvos e a pool da bancada mostram as tags coloridas de cada
  modificador pelo nome do jogo ("Vida", "Eletricidade"), e a busca acha pela tag. As receitas de Essência e de
  Profanação ganham uma versão com o **presságio da mesma tag**: a essência planta a tag, o lixo sai antes do Exalted
  quando vale a pena, e os Exalted só puxam o que divide tag com ela. Num anel com três alvos de vida, a simulação caiu
  de 105 para 9 passos em média (no arco, onde quase tudo tem a tag "Attack", o presságio ajuda pouco). Em "Menos
  passos", receita com material sem cotação não vai mais para o fim da tabela (o Omen of Homogenising Exaltation não
  tem cotação no poe.ninja).
- **Melhor caminho:** a estratégia achada pelo próprio app, conferida pela simulação, com a comparação entre continuar o
  item colado e recomeçar numa base nova (custo e passos de cada um), e o caminho principal com o que fazer quando dá
  errado.
- **Valores em** Divine, Exalted ou Chaos, à escolha, pelos ícones ao lado de Bancada e Planejador: a troca vale para
  as duas subabas (o preço dos materiais e o gasto da bancada, o custo das receitas e do melhor caminho).
- A revelação do profanado é **aproximada** (os pesos dela não estão no PoE2DB: as três opções saem com chances iguais),
  e a tela avisa. Fraturar entra depois do patch 1.0.
- **Abrir na bancada:** um craft de exemplo, seguindo a receita, vai para a bancada com o histórico.
- O preço da base nova é opcional (vazio, a base não tem valor). Nenhuma consulta nova: o Planejador usa as cotações que
  a bancada já tem.

Como funciona: [../funcionalidades/craft.md](../funcionalidades/craft.md), "Planejador". A leitura da área de
transferência com o Guia em foco está em [../POLITICAS_GGG.md](../POLITICAS_GGG.md), [../SEGURANCA.md](../SEGURANCA.md) e
[../PRIVACIDADE.md](../PRIVACIDADE.md). **Nada foi usado dentro do jogo**; o Colar no Linux (Wayland) não foi conferido.
