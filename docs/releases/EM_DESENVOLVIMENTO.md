# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.11](v0.9.11.md):

## PoB2 → Comparar: os valores do item que entra e do que sai

- Até a 0.9.11, o "Item testado" mostrava os modificadores só do item colado. O item que veio do jogo (pela tecla do
  comparador, pelo "Abrir na janela" do card ou pelo "Abrir em Comparar" do Buscar upgrade) aparecia só com o nome e a
  figura, e o item que sai da build também, numa linha embaixo que pedia rolagem.
- Agora a coluna do meio mostra os dois lado a lado, no mesmo desenho, como a dica do jogo: **Entra** (o item testado,
  com o texto copiado, no idioma do jogo) e **Sai · <slot>** (o que a build usa hoje naquele slot, com as linhas da
  build salva no PoB2: os implícitos, um fio e os explícitos, sem as marcas `{crafted}` e `{rune}` do PoB2). Trocar o
  slot em "Onde equipar" troca o lado Sai. Com o slot vazio na build, o lado Sai diz que nada sai.
- O desenho está no canvas "PoB2 — nova versão, com o espaço do Upgrader" (a prancheta de 10/12/2026 com os valores).
- Conferido em captura (`cargo run -p gde-ui --example pob_aba`), nos dois idiomas. **Não usado no jogo** nem com o
  PoB2 de verdade: falta ver um item copiado no jogo chegando com o texto inteiro e um único da build que o PoB2 grava
  com faixa (`+(60-80) to maximum Life`), que aparece com a faixa, como está no arquivo.

## PoB2 → Buscar upgrade: os filtros avançados abertos ficam à vista

- Com os filtros avançados abertos, o botão "Filtros avançados" fica aceso em cobre, e a coluna da direita ganha a
  borda de cobre (como durante a busca). Embaixo dos filtros, um aviso resume o que eles pedem: "Filtros avançados
  abertos ao lado: DPS 1,00 · EHP 0,50 · só o que a build consegue usar".
- Embaixo dos pesos, a dica do que eles são: vão de 0 a 1, de 0,05 em 0,05, e cada um é o peso daquele número na nota
  do anúncio.
- As páginas continuam no contador "− 3 +". O canvas trocou a fileira 1 a 5 por ele, a pedido do mantenedor.
- O desenho está no canvas "PoB2 — nova versão, com o espaço do Upgrader" (a prancheta dos filtros avançados).
  Conferido em captura, nos dois idiomas.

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

- **Omen of Sinistral e Dextral Crystallisation** (11/12/2026): a Perfect Essence, a essência corrompida e o Alloy
  tiram só do lado do presságio. Eles entram na bancada, nas Chances e no Planejador, marcados de fábrica (cerca de 1
  Divine no poe.ninja do Standard). Na receita por vaga, a troca deixa de arriscar o alvo que já está do outro lado:
  num anel com mana percentual (só da Perfect Essence) e uma resistência, ela passa a fechar sempre; sem o presságio,
  fecha em 32% dos crafts e para nos outros.
- **Fracturing Orb com a regra da 1.0** (11/12/2026): na bancada, ele pede 4 modificadores que possam ser fraturados,
  e o profanado não pode. Antes bastavam 4 modificadores quaisquer.
- **Textos do Planejador reescritos** (11/12/2026), a pedido do mantenedor: estavam confusos sobre o que fazer e para
  que servia cada passo. Na receita aberta, cada passo ganhou uma frase com o objetivo ("Para pôr: ...", "Tenta um
  alvo que falta: ..."), e o resumo diz primeiro o que acontece ("Chega ao item em 17 de cada 100 crafts. Nos outros
  83 ela para no meio...") e o que fazer quando ela para. No melhor caminho, cada "se" diz o que fazer, jogar fora um
  item com alvo vem em vermelho e com todas as letras, e o caminho de mais de 200 passos em média ganha um aviso.
  Saíram os plurais errados ("1 usos", "1 passos").
- **Plano guiado** (11/12/2026): o Planejador passa a abrir num passo a passo para quem chega, com três passos
  sempre à vista. "Cole o item" explica o Ctrl+C e tem um anel de exemplo. "Diga o que quer" mostra os modificadores
  por assunto e os lugares de prefixo e de sufixo do item. "Siga o plano" mostra um plano só, com passos que se
  marcam, a escolha "Sem arriscar o item" ou "Aceito arriscar para terminar" e, quando falta caminho seguro, as três
  saídas lado a lado. A tela de antes continua inteira em "Todas as receitas", agora com uma legenda dos números.
  Colar de novo um item da mesma classe guarda os alvos e, no plano guiado, continua o plano de onde o item ficou.

Nada disto foi usado dentro do jogo. Do plano faltam a revelação pelos pesos, o Fracturing na receita e a reimportação
dos dados da 1.0 (em 11/12/2026, antes de o jogo abrir, o PoE2DB ainda tinha as tabelas antigas). Os presságios de
Coronation, que o plano previa, não entram: não se conseguem desde a 0.3.0.

## Por dentro (para quem contribui): a compilação sem aviso do LuaJIT

- A cópia do `luajit-src` em `vendor/luajit-src` (a da 0.9.11, que faz o LuaJIT compilar em qualquer terminal do
  Windows) mostrava um aviso em toda compilação do zero: `use of deprecated method cc::Tool::env`. O `cc` 1.7 trocou
  esse método pelo `get_envs()`, e um pacote que entra por caminho, e não pelo crates.io, tem os avisos à mostra. A
  cópia passa a chamar o `get_envs()` e a pedir o `cc` 1.7 ou mais novo. As variáveis que o `msvcbuild.bat` recebe são
  as mesmas. O motivo está em `vendor/LEIA.md`.
- Nada muda no app.
