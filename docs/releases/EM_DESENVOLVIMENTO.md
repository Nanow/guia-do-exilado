# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.3](v0.9.3.md):

## Craft: o Planejador (08 e 09/12/2026), sem teste no jogo

Uma subaba nova no Craft, ao lado da bancada, que continua como estava. O jogador cola o item copiado no jogo (botão
**Colar** ou **Ctrl+V**, com o Guia em foco), escolhe os modificadores que quer, com o tier mínimo, e o app mostra as
formas de chegar até eles, **da que leva menos passos para a que leva mais**. O preço não decide nada: o custo aparece
ao lado, só de referência.

- **Materiais na conta:** a lista do que a conta pode usar para aquele item (as versões Greater e Perfect das moedas,
  os presságios, as essências e Alloys, os ossos), com o ícone e o preço ao lado. O desmarcado fica fora das receitas e
  do melhor caminho; as moedas comuns entram sempre. Começam desmarcados o Omen of Homogenising Exaltation e os
  presságios que tiram a sorte do Chaos e do Annulment (Erasure, Annulment de lado e Whittling): com os preços de
  09/12/2026, eles levavam o custo a milhares de Divine.
- **Receitas:** sete receitas comparadas por simulação, entre elas a **Profanação** (osso, presságios de lado e de
  lorde, Abyssal Echoes e a escolha na revelação) e o **presságio da mesma tag** (Homogenising), com os **passos em
  média**, o "9 em 10 terminam em até", o custo médio, o "9 em 10 gastam até" e quantas bases novas cada uma gasta;
  abrir uma receita mostra a chance de terminar em até 10, 20 e 50 passos. Um alvo que só sai por profanação
  (exclusivo de lorde) pode ser pedido. Material sem cotação entra no custo como 0, marcado com "≥", e ganha um campo
  para o preço.
- **Tags dos modificadores**, como no Craft of Exile: a busca, os alvos e a pool da bancada mostram as tags coloridas de cada
  modificador pelo nome do jogo ("Vida", "Eletricidade"), e a busca acha pela tag. As receitas de Essência e de
  Profanação ganham uma versão com o **presságio da mesma tag**: a essência planta a tag, o lixo sai antes do Exalted
  quando vale a pena, e os Exalted só puxam o que divide tag com ela. Num anel com três alvos de vida, a simulação caiu
  de 105 para 9 passos em média (no arco, onde quase tudo tem a tag "Attack", o presságio ajuda pouco).
- **Melhor caminho:** a estratégia de menos passos achada pelo próprio app, conferida pela simulação; com os mesmos
  passos, fica a ação mais simples (o Exalted comum em vez do Perfect). Mostra a comparação entre continuar o item
  colado e recomeçar numa base nova e o caminho principal com o que fazer quando dá errado. A conta roda em blocos e a
  simulação usa todos os núcleos do processador.
- **Valores em** Divine, Exalted ou Chaos, à escolha, pelos ícones ao lado de Bancada e Planejador: a troca vale para
  as duas subabas (o preço dos materiais e o gasto da bancada, o custo das receitas e do melhor caminho).
- A revelação do profanado é **aproximada** (os pesos dela não estão no PoE2DB: as três opções saem com chances iguais),
  e a tela avisa. Fraturar entra depois do patch 1.0.
- **Abrir na bancada:** um craft de exemplo, seguindo a receita, vai para a bancada com o histórico.
- O preço da base nova é opcional (vazio, a base não tem valor) e, como os outros preços, só muda o custo mostrado.
  Nenhuma consulta nova: o Planejador usa as cotações que a bancada já tem.

Como funciona: [../funcionalidades/craft.md](../funcionalidades/craft.md), "Planejador". A leitura da área de
transferência com o Guia em foco está em [../POLITICAS_GGG.md](../POLITICAS_GGG.md), [../SEGURANCA.md](../SEGURANCA.md) e
[../PRIVACIDADE.md](../PRIVACIDADE.md). **Nada foi usado dentro do jogo**; o Colar no Linux (Wayland) não foi conferido.
