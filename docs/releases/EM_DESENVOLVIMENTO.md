# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.2](v0.9.2.md):

- **A Ajuda ganhou o suporte de volta: "Precisa de ajuda?" com o link "GitHub do projeto ↗".** Fica acima do rodapé,
  sempre à vista, e abre a página do projeto no navegador. É o único endereço do projeto no app. Visto só em captura; o
  clique não foi testado na janela.
- **Checagem de preço: a gema bruta (Uncut Skill/Spirit/Support Gem) vai ao câmbio, com o preço do poe.ninja.** Antes ela
  caía na busca de gema comum e, com "compra imediata", o site não achava nenhuma: em 07/12/2026, a busca do `Ctrl+D`
  deu 0 nos níveis 9, 19 e 20, e o câmbio tinha oferta. O erro vinha da 0.6.0. A gema lapidada continua na busca de
  gema. Conferido só com os textos copiados do jogo e o site; não testado dentro do jogo.
- **Craft: um modificador de criação por item, como na 0.5.** A bancada deixava pôr uma essência Perfect (ou corrompida,
  ou um Alloy) num item que já tinha um modificador de essência; agora recusa, com o motivo embaixo do material. Desde a
  0.5 o jogo só aceita um modificador de criação por item, e essência, Perfect e Alloy disputam essa vaga. Não conferido
  no jogo se ele recusa a moeda (como a bancada) ou troca o modificador antigo.
- **Craft: os encaixes seguem a base, não só a classe.** As bases com "Has 3 Sockets" no implícito (Runemastered
  Spiritbone Crown e as Kalguuran Forgehammer) ficavam com 1 encaixe e agora têm 3. O Corona Amulet, o Grasping Ring e o
  Stalking Belt, que contam a runa como elmo, luvas e botas, ficavam sem encaixe e agora têm 1, com as runas e os efeitos
  dessa peça. Não conferido no jogo; o número de encaixes dessas três bijuterias não está no PoE2DB.
- **Craft: defeitos da bancada achados numa revisão.**
  - A revelação do profanado ficava aberta com um material na mão; um Exalted aplicado por baixo dela podia trazer a
    família de uma das opções, e revelada essa opção o item ficava com dois modificadores da mesma família. Agora pegar
    um material (ou mudar o iLvl) fecha a revelação, e a opção repetida é recusada.
  - A aba Pool tinha conta própria e discordava da aba Chances: com o Chaos num raro cheio mostrava chance 0 em tudo,
    com o Sinistral ou o Dextral Erasure só deixava entrar o lado do presságio (que diz o que sai), e ignorava o
    Homogenising. Agora usa a mesma conta das Chances.
  - "Copiar item" saía fora do formato do jogo: o item normal e o mágico repetiam a base numa segunda linha, e os
    implícitos e o "Corrupted" não saíam. O implícito com faixa sai com a faixa, porque a bancada não o rola.
  - Depois de desfazer um Fracturing, as Chances do Chaos continuavam com o item fraturado.

  Conferido pelos testes e rodando as regras; nada usado dentro do jogo.
- **Craft: o nível mínimo das moedas Greater e Perfect não tira mais um tipo de modificador da pool.** O tipo que não tem
  nenhum tier do nível mínimo para cima ainda pode sair, no tier mais alto que o item permite, como diz o PoE2DB. Antes
  ele sumia: na Perfect Exalted, o arco de nível 82 perdia 3 de 21 famílias (o Attack Speed entre elas) e o anel, 7 de
  31; na Perfect Transmutation, o anel perdia 13 de 31. Isso mudava o sorteio, as Chances e a aba Pool. E a moeda agora
  é recusada em item de nível abaixo do mínimo ("o item precisa de nível 70 ou mais"), em vez de "pool vazia". Achado
  comparando com o poe2-craftsim, um simulador aberto; não conferido no jogo.
- **Craft: as cotações do gasto se renovam a cada 30 min.** Antes a bancada pedia os preços ao poe.ninja só na primeira
  abertura da aba e ficava com eles até o app fechar. Agora, quando passam de 30 min, ela pede de novo ao abrir a aba
  ou, com a aba aberta e a janela à vista, sozinha; escondido na bandeja, não pede. As cotações velhas valem até as
  novas chegarem, e sem rede ficam as que já estavam. O tempo é o mesmo do cache do app, então cada renovação sai uma
  vez para a rede, e o que outra tela pediu nesse meio tempo não sai de novo. Conferido pelos testes; não visto na
  janela nem no jogo.
