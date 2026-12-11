# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.11](v0.9.11.md):

## Craft: o Planejador não aposta mais

Até aqui, quando o Exalted errava, as receitas do Planejador usavam Annulment ao acaso, que tira um modificador bom
tantas vezes quanto o ruim. Num anel com vida e duas resistências, a receita "Mágico e Regal" gastava 62 Annulment e 58
Exalted. O plano e as medições: [../PLANO_CORRECAO_CRAFT.md](../PLANO_CORRECAO_CRAFT.md).

- **Receita nova, "Alvo por alvo, sem apostar".** Cada alvo tem uma fonte: o item mágico (Transmutation até sair), a
  essência, a profanação (escolhe entre três; não veio, Omen of Light + Annulment) e o lado que ainda não tem alvo
  (Exalted do lado; errou, desfaz). Ela só usa passo que não pode tirar um alvo que já está no item nem travar um alvo
  que falta. Aberta, mostra de onde vem cada alvo e o roteiro, com a chance de cada passo e o que fazer se errar.
- **Quando não há passo seguro, ela para** e diz qual alvo ficou sem fonte e qual material desmarcado daria uma (com o
  preço de referência).
- **O Omen of Light começa desmarcado**, como os outros presságios que tiram a sorte do Annulment e do Chaos: ele é
  caro (cerca de 69 Divine no poe.ninja do Standard em 10/12/2026). Sem ele a profanação é uma tentativa só, e a
  receita costuma parar com um alvo a menos e apontá-lo. Num anel com vida e duas resistências: de fábrica, fecha os
  três em 18% dos crafts e para nos outros; com o Omen of Light marcado, fecha sempre, em 19,6 passos em média.
- **As receitas antigas também não apostam:** param no lugar do Annulment ou do Chaos ao acaso. Ficam na lista para
  comparar.
- **A ordem das receitas:** primeiro as que chegam sempre sem perder alvo, por passos.
- **O melhor caminho em dois níveis:** "Poupando o item" (na conta, cada alvo perdido pesa como 20 passos a mais) e
  "Mais rápido" (o de antes, que aposta). O caminho mostrado segue a saída mais provável, com a chance de avançar e o
  risco de cada passo. Entraram o Omen of Light (quando marcado) e o Omen of Greater Exaltation.
- **Omen of Homogenising Exaltation: "só no Standard".** Ele não cai desde a 0.4.0. Continua desmarcado e não é mais
  sugerido.
- **Materiais na conta:** entram o Omen of Light (desmarcado) e o Omen of Greater Exaltation; os ossos aparecem sempre
  que a classe tem osso.
- Com os alvos em "qualquer tier", as versões Greater e Perfect das moedas não entram mais.
- **Na bancada**, com um material na mão que tira modificador, cada modificador que pode sair leva o selo "pode sair ·
  1 em N" (ou "vai sair"), já com os presságios ativos, como o jogo mostra antes de gastar a moeda.

Nada disto foi usado dentro do jogo. Falta a Fase 2 do plano, que espera o patch 1.0 (a revelação pelos pesos, os
presságios de Coronation e de Crystallisation, o Fracturing).

