# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.9](v0.9.9.md):

## Minha build: tela arrumada

O desenho do canvas "Minha build — layout arrumado" (10/12/2026), com o design system do Guia:

- **Os itens do equipamento aparecem pela figura** (a do único pelo nome, senão a da base, como na aba PoB2), com a borda
  na cor da raridade, no arranjo do inventário do jogo; os frascos e patuás numa fileira embaixo. O clique mostra a figura,
  o nome, o lugar, a raridade e os atributos.
- **Os blocos das etapas não quebram mais o texto:** todos da mesma altura, o título numa linha (com "…" se não couber), o
  nível e o Pular na outra, e o resumo em contadores com símbolo (a legenda fica uma vez só, acima dos blocos).
- **Os grupos de gemas abrem e fecham**, fechados na gema principal, com **Abrir todos / Fechar todos**. Vale enquanto o
  app está aberto; nada vai para a config.
- O nome da etapa escolhida aparece uma vez só, grande, com o que ela tem; as caixas embaixo não repetem.
- A página usa a largura toda: o card do jogo (`Alt+B`, Mostrar o card, Ajustes) fica numa linha do cabeçalho, e o "Como
  seguir uma build" numa faixa no fim, com o "Seguir outra build".
- A arte da classe no cabeçalho cabe inteira na moldura (antes vazava por cima do texto).

Nada disso foi testado dentro do jogo: a tela foi conferida em PNG, sem janela (`cargo run -p gde-ui --example guias`),
com a build de exemplo e com uma build do Mobalytics de 12 etapas.

## Minha build: o card no jogo (Alt+B) e o aviso de etapa nova

O desenho do canvas "Overlays da build — card e aviso" (10/12/2026), no mesmo espírito da tela:

- **O card ficou mais baixo:** com uma build de 12 etapas, numa tela de 1440p, de cerca de 1.200 px para cerca de 770 px.
  As notas do autor começam fechadas, na primeira linha; abertas, rolam numa caixa baixa.
- **Os grupos de gemas abrem e fecham** como na aba: fechados, a habilidade e a figura dos suportes. Abre sozinho o grupo
  que muda na etapa, e há **Abrir todos / Fechar todos**.
- **Os itens aparecem pela figura**, com a borda na cor da raridade; com o mouse em cima, uma ficha mostra o lugar, a
  raridade e os atributos que o autor pôs na build.
- O **você** fica ao lado do nome da etapa, e a barra diz o que mede: o seu nível e onde a próxima etapa começa. Noutra
  etapa, **Voltar ao meu nível** diz qual é a etapa.
- O nome comprido da build termina em "…" (antes era cortado no meio de uma letra), e o "nova" dos suportes é o mesmo
  **NOVA** da aba, em vez de um ponto sem explicação.
- **O aviso de etapa nova** marca o novo do mesmo jeito, mostra a figura dos suportes que entram, diz "e mais N grupos
  mudam" quando não cabe tudo e põe as gemas que saem numa linha própria.
- Gemas que os dados do app ainda não listam (como a Savage Fury, da 0.4) ganham a figura quando ela existe.

Nada disso foi testado dentro do jogo: o card e o aviso foram conferidos em PNG, sem janela (`cargo run -p gde-ui
--example ferramentas`), com a build de exemplo e com uma build do Mobalytics de 12 etapas. A ficha do item ao passar o
mouse não aparece nessas capturas. No Linux com o jogo em tela cheia sem bordas o mouse não chega ao card, e a ficha não
abre: os atributos continuam no clique do item, na aba.
