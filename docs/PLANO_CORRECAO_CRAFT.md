# Plano: por que o Planejador de Craft falha e como corrigir

> **Estado (11/12/2026): as Fases 0 e 1 estão implementadas** e saíram na 0.9.12. Da Fase 2, a parte
> que não depende dos dados novos entrou em 11/12/2026 (seção 11.6), também na 0.9.12; o resto espera os dados da
> 1.0. O que entrou, o que saiu diferente do plano e os números do código final estão na **seção 11**. As seções 1 a 5
> descrevem o código de **antes** da correção (a 0.9.11): os números da seção 2 foram medidos nele, com um teste
> temporário, apagado depois. **Nada foi conferido dentro do jogo.**
> O que cada parte do Craft faz hoje: [funcionalidades/craft.md](funcionalidades/craft.md). O estudo
> que deu origem ao Planejador: [ESTUDO_PLANEJADOR_CRAFT.md](ESTUDO_PLANEJADOR_CRAFT.md).
>
> **Corrigido no mesmo dia, depois de uma pergunta do mantenedor:** a primeira versão deste plano tratava o Omen of Homogenising
> Exaltation como uma das ferramentas da correção. Ele **não cai desde a 0.4.0**, e as notas da 1.0 não o trazem de
> volta (seção 3.4). O plano não depende mais dele, e os casos foram medidos de novo sem ele.
>
> **Também em 10/12/2026:** entrou o mapa do que fica e do que é reescrito (seção 6) e o desenho da receita por vaga
> (seção 7), conferido com um protótipo descartável.

## 1. Resumo

A bancada (as regras de cada material) está em bom estado. Quem falha é o **Planejador**: ele não pensa como um guia de
craft. Um guia diz "garanta este modificador, proteja o que já está certo, estreite a sorte do próximo". O Planejador
conta moedas e aposta.

As causas, da mais grave para a menos:

1. **As receitas não protegem o que já está certo.** Quando o Exalted erra, a receita usa Orb of Annulment ao acaso,
   que tira um modificador bom tantas vezes quanto tira o ruim. O craft vira um caça-níquel: de 40 a 12.000 Annulment
   por item nos casos medidos com os materiais de fábrica.
2. **A conta só enxerga "passos", e todo passo vale 1.** Jogar a base fora, usar um Chaos às cegas e usar uma essência
   garantida custam o mesmo. Com isso, apostar e recomeçar é a resposta "certa" da conta.
3. **As ferramentas que tiram a sorte estão fora da conta.** O Omen of Light, o Whittling (no melhor caminho), o
   Fracturing e o Omen of Greater Exaltation existem na bancada e o Planejador não usa. Os presságios de Coronation e
   de Crystallisation nem existem na bancada. E os que existem começam desmarcados.
4. **A lógica de tags do Planejador gira em torno de um presságio que a liga não tem mais.** O Omen of Homogenising
   Exaltation não cai desde a 0.4.0 e só existe como sobra no Standard. Uma receita inteira, três versões "+ presságio
   da mesma tag" e uma família de ações do melhor caminho servem só a ele.
5. **O modelo do melhor caminho esquece o que importa.** O "lixo" não tem nome nem nível, e o Whittling precisa do
   nível para saber o que sai.
6. **A revelação do profanado é sorteada sem peso.** Um tier raro tem a mesma chance de um comum. O melhor caminho
   descobre esse furo e manda profanar para conseguir tier alto.
7. **O que a tela mostra não dá para seguir.** O "caminho principal" é o caso em que tudo dá certo (0,4% de chance num
   dos casos medidos), e receitas de milhares de passos aparecem como "chega sempre".

**A correção, em uma frase:** planejar **por vaga** (de onde vem cada alvo) com **passos seguros** (repetir só onde não
há nada a perder), medir o **risco** antes dos passos, e dizer ao jogador com todas as letras onde ainda sobra sorte.
O plano está na seção 6, em fases; a primeira não mexe em regra do jogo. O desenho da receita nova, conferido num
protótipo, está na seção 7.

## 2. O que foi medido

Base branca, iLvl 82, sem preços, opções de fábrica da simulação (6 s por receita), em compilação release, neste
Windows. Três jeitos de marcar a lista "Materiais na conta":

- **Padrão do app:** como ela abre (Homogenising, Erasure, Annulment de lado e Whittling desmarcados).
- **Tudo, menos o Homogenising:** o máximo que um jogador de liga consegue ter (seção 3.4).
- **Tudo:** com o Homogenising, que hoje só existe no Standard.

**Anel (Ruby Ring): Life, Cold Resistance e Lightning Resistance**

| Caso | Receitas do catálogo (passos em média) | Melhor caminho (medido) |
| --- | --- | --- |
| Qualquer tier, padrão do app | 81 a 135 | 20,8 passos e 2,2 bases novas |
| Qualquer tier, tudo menos o Homogenising | 19 a 52 | 14,3 passos e 0,8 base |
| Qualquer tier, tudo | 16 a 52 | 13,3 passos e 0,3 base |
| T3 ou melhor, padrão do app | 215 a 292 | 25,3 passos e 2,4 bases |
| T3 ou melhor, tudo menos o Homogenising | 28 a 72 | 17,7 passos e 0,9 base |
| T3 ou melhor, tudo | 19 a 72 | 17,7 passos e 0,8 base |

**Arco (Heavy Bow): os três prefixos de dano físico**

| Caso | Receitas do catálogo (passos em média) | Melhor caminho (medido) |
| --- | --- | --- |
| Qualquer tier, padrão do app | 81 a 188 | 19,5 passos e 2,9 bases |
| Qualquer tier, tudo menos o Homogenising | 54 a 119 | 17,4 passos e 0,7 base |
| Qualquer tier, tudo | 54 a 119 | 17,4 passos e 0,7 base |
| Os três em T3 ou melhor + Attack Speed T2, padrão do app | 4.607 a 24.171 | 179 passos e 34,8 bases |
| Os três em T3 ou melhor + Attack Speed T2, tudo menos o Homogenising | 361 a 2.068 | 59,8 passos e 7,3 bases |
| Os três em T3 ou melhor + Attack Speed T2, tudo | 361 a 2.107 | 57,6 passos e 1,3 base |

**O Homogenising quase não muda os números.** Com ou sem ele, as receitas continuam um caça-níquel e o melhor caminho
continua apostando. As causas da seção 3 não dependem dele.

O que há dentro desses números:

- **Anel, padrão do app, receita "Mágico e Regal":** 6,7 Transmutation, **61,8 Orb of Annulment** e 58 Exalted, para
  um anel com vida e duas resistências em qualquer tier. A receita "Alchemy e Chaos": **106,6 Chaos**.
- **Arco difícil, padrão do app, receita "Profanação":** 2.300 Annulment e 2.290 Perfect Exalted. "Alchemy e Chaos":
  10.940 Perfect Chaos. Três receitas não chegam ao item em 20% a 25% dos crafts, mesmo com o limite de 50.000 passos
  por craft. No tempo que tem, a conta chega a rodar um craft só.
- **Melhor caminho, arco difícil, padrão do app:** 46,8 Perfect Transmutation, 38,3 Perfect Augmentation e **34,8
  bases jogadas fora** por item. É aposta no item mágico até saírem dois alvos juntos.
- **Caminho principal mostrado no anel:** Perfect Transmutation "com 3,8% de chance", depois Perfect Augmentation "com
  11,1%", depois a essência. A sequência mostrada acontece em 0,4% dos crafts.
- **Perfect sem motivo:** com alvo em "qualquer tier", a conta escolhe a Perfect Orb of Transmutation porque ela sobe
  um pouco a chance (de 15% para 19% no anel), já que o preço não entra.

O melhor caminho chega a números de passos razoáveis nos casos fáceis. O problema dele é outro: chega lá apostando,
usa furos do modelo (seção 3.6) e não vira um roteiro que o jogador consiga seguir.

## 3. Por que falha

### 3.1 As receitas não protegem o que já está certo

Em `RecipePolicy::finish` e `RecipePolicy::remove` (`crates/gde-core/src/craft/plan.rs`), quando falta vaga ou o
Exalted trouxe lixo, a receita manda **Orb of Annulment**. Com o presságio de lado, ele tira um modificador ao acaso
**daquele lado**; sem o presságio (o padrão do app), ao acaso **do item inteiro**. Em nenhum dos dois casos a receita
olha se há alvo entre os que podem sair.

Exemplo: o arco tem dois prefixos bons e um ruim. O Annulment tira o ruim em 1 de 3 vezes e um bom em 2 de 3. Cada
erro do Exalted custa, em média, mais do que um acerto ganha. É por isso que as receitas gastam dezenas ou milhares
de Annulment.

O mesmo vale na receita de Profanação (`RecipePolicy::desecrate`): o profanado que não serviu sai com Annulment de
lado, que pode tirar um alvo. O jogo tem a ferramenta exata para isso, o **Omen of Light** (o Annulment só tira o
profanado), e a bancada já a simula. O Planejador nunca a usa.

### 3.2 A conta só enxerga "passos"

Desde 09/12/2026 o preço não decide nada e tudo vai pelo número de passos em média (`Obj::Moves` em
`craft/optimizer.rs`, e a ordem das receitas em `plan::rank`). A decisão de tirar o preço da frente continua valendo
aqui. O que falta é a conta distinguir três coisas que hoje valem o mesmo "1 passo":

- um passo **certo** (essência: o modificador entra sempre);
- uma **tentativa sem perda** (errou, desfaz só o erro e tenta de novo);
- uma **aposta com perda** (errou, perde um modificador bom ou o item).

Com tudo valendo 1 e a base de graça, "Transmutation e, se não vier, base nova" é imbatível na conta. O jogador pediu
o contrário: menos repetição ao acaso.

### 3.3 As ferramentas de controle estão fora

| Ferramenta | O que ela controla | Bancada | Receitas | Melhor caminho |
| --- | --- | --- | --- | --- |
| Omen of Sinistral / Dextral Exaltation | o lado do Exalted | sim | sim | sim |
| Omen of Homogenising Exaltation (**não cai desde a 0.4.0**; seção 3.4) | só modificador com tag que o item já tem | sim | sim, **desmarcado** | só com o item sem lixo, **desmarcado** |
| Omen of Sinistral / Dextral Annulment | o lado do que sai | sim | sim, **desmarcado** | sim, **desmarcado** |
| Omen of Whittling | sai o modificador de menor nível | sim | só na receita do Chaos, **desmarcado** | **não** |
| Omen of Sinistral / Dextral Erasure | o lado do que o Chaos tira | sim | só na receita do Chaos, **desmarcado** | sim, **desmarcado** |
| Omen of Light | o Annulment só tira o profanado | sim | **não** | **não** |
| Omen of Greater Exaltation | dois modificadores por Exalted | sim | **não** | **não** |
| Fracturing Orb | trava um modificador | sim | fora até a 1.0 | **não** |
| Omen of Sinistral / Dextral Necromancy, Abyssal Echoes, lordes | o lado e as opções da profanação | sim | sim | sim |
| Omen of Sinistral / Dextral Coronation (**não se conseguem desde a 0.3.0**; seção 11.6) | o lado do Regal | **não existe** | — | — |
| Omen of Sinistral / Dextral Crystallisation | o lado do que a Perfect Essence tira (na 1.0, também o Alloy) | **não existe** | — | — |
| Hinekora's Lock | ver o resultado antes de gastar | **não existe** | — | — |
| Catalysts + Omen of Catalysing Exaltation | subir a chance de um tipo de modificador (bijuteria) | **não existe** | — | — |

Fora da lista de propósito: a recombinação (as notas da 0.5.0 desligam o Recombinator e tiram o Omen of Recombination)
e o Omen of Homogenising Coronation (não cai desde a 0.4.0, como o de Exaltation).

Os presságios desmarcados de fábrica (`plan::DEFAULT_OFF`) são justamente os que tiram a sorte. O motivo foi o preço
(o Erasure a cerca de 144 Divine em 09/12/2026), e faz sentido não empurrar isso ao jogador. Mas hoje o Planejador
**não avisa** que, sem eles, o que sobra é aposta, nem diz qual deles destravaria um caminho seguro.

### 3.4 A lógica de tags depende de um presságio que a liga não tem mais

O único material da bancada que usa as tags é o **Omen of Homogenising Exaltation** (o Exalted só põe modificador que
divide tag com algum que já está no item). O que as notas de patch dizem dele:

| Patch | O que diz |
| --- | --- |
| 0.3.0 | O presságio entra no jogo |
| 0.4.0 | Ele e o Omen of Homogenising Coronation **deixam de cair**; os que já existem continuam funcionando |
| 0.5.0 (atualização de 25/05/2026) | Os dois só aparecem na troca de moedas das ligas **Standard** |
| 1.0.0 | Nenhuma linha sobre eles: nada muda |

Quem joga a liga da 1.0 **não tem como conseguir** esse presságio. É por isso que ele não tinha cotação no poe.ninja
em 09/12/2026, quando foi desmarcado de fábrica.

O que no Planejador só existe por causa dele:

- a receita "presságio da mesma tag" (`RecipeId::Homogenising`) e as versões "+ presságio da mesma tag" das receitas de
  Essência, Perfect e Profanação (`RecipeSpec::homo`), com a limpeza do lado antes do Exalted (`clean_side`);
- as ações `Kind::ExaltHomo` e as pools por combinação de alvos (`homo_pools`) no melhor caminho;
- a linha dele em "Materiais na conta", que aparece sempre que dois alvos dividem tag, e a receita em "Fora da
  conta: você desmarcou o material que ela usa". Para o jogador de liga, as duas sugerem um caminho que não existe.

Nos casos medidos (seção 2), ligar o presságio quase não muda o resultado. A correção **não pode** se apoiar nele.

O que sobra das tags:

- **Informação.** As tags dizem quais modificadores disputam a mesma pool, e a aba Pool e o Planejador já as mostram.
  Isso continua útil.
- **Catalysts com o Omen of Catalysing Exaltation**, em bijuteria: gasta a qualidade do Catalyst para subir a chance
  do tipo de modificador dele. É a alavanca de tag que as notas lidas não tiram do jogo. A bancada não simula
  Catalysts, e não foi conferido se o presságio ainda se consegue na 1.0.

Um defeito que continua valendo sem o presságio: `odds::target_chance` conta o **tipo** em qualquer tier. Qualquer
conta de chance com alvo "T3 ou melhor" precisa do tier (Fase 0).

### 3.5 O modelo do melhor caminho esquece o que importa

A situação do item no otimizador (`State` em `craft/optimizer.rs`) guarda, de cada lado, só **quantos** modificadores
indesejados há. Sem saber qual é o lixo:

- não há como saber se ele é o de **menor nível** (o Whittling fica de fora);
- a pool depois do lixo é uma média.

Além disso, as ações do otimizador (`build_actions`) não têm Whittling, Omen of Light, Greater Exaltation nem
Fracturing.

### 3.6 A revelação do profanado é sorteada sem peso

`craft::reveal_options` sorteia cada opção com a mesma chance entre as **linhas** (cada tier é uma linha), e o
otimizador copia isso (`Model::reveal_odds`). Um tier raro vale o mesmo que um comum:

| Caso | Chance no app (com Abyssal Echoes) | Se a revelação seguir os pesos da pool |
| --- | --- | --- |
| Arco, % de dano físico só no T1 (peso 25), osso Ancient | 14,8% | 1,1% |
| Arco, híbrido físico T1 a T3, osso Ancient | 38,9% | 26,5% |
| Anel, Life em qualquer tier, osso Preserved | 37,3% | 52,0% |

O app erra para os dois lados: promete tier raro fácil demais e modificador comum difícil demais. O melhor caminho
passa a mandar profanar para pegar tier alto. Os pesos reais da revelação não são públicos; "seguir os pesos da pool"
também é hipótese, mas é a mesma regra de todos os outros sorteios do jogo.

Outras duas diferenças para o que as fontes dizem (seção 10):

- no jogo, **pelo menos uma das três opções é um modificador exclusivo da profanação** quando o nível do item deixa
  (em geral, 65 ou mais). A bancada não garante isso, então sobram três vagas para os comuns quando deviam ser duas;
- o piso do osso Ancient (nível 40) tem a mesma exceção das moedas (o tipo nunca sai da pool inteira). A bancada
  corta sem exceção.

### 3.7 O que a tela mostra não dá para seguir

- `main_path` (`craft/optimizer.rs`) segue, em cada passo, a saída **melhor**, não a mais provável. O jogador vê
  "Perfect Transmutation → Perfect Augmentation → essência" e, na prática, isso quase nunca acontece.
- Uma receita que leva 4.600 passos em média aparece na tabela como qualquer outra. Não há linha que diga "isto
  depende de sorte: 1 em 59 por tentativa".
- Nenhum passo diz **o que está em risco** nele.

## 4. Como os guias fazem

O roteiro que os guias da 0.5 repetem (fontes na seção 10):

1. Escolher a base pelo nível de item, que é o teto dos tiers.
2. **Essência** para o modificador que não pode faltar. É certo, e gasta a vaga de criação (uma por item).
3. **Profanar** com o Omen of Necromancy do lado que falta e escolher a melhor das três opções (o Abyssal Echoes
   sorteia outras três).
4. **Exalted** com o presságio de lado nas vagas que sobram.
5. Deu errado? **Omen of Light + Annulment** refaz só o profanado; **Whittling + Chaos** troca só o pior modificador
   (o de menor nível, que o jogo mostra antes de aplicar).
6. Divine só com a lista de modificadores fechada. Corromper por último.

Os guias mais antigos (0.3) acrescentam: Fracturing para travar o modificador caro antes de arriscar, e o Omen of
Crystallisation para a Perfect Essence tirar só do lado que não tem nada de bom. Eles também giravam em torno do
Homogenising, que deixou de cair na 0.4.0; o guia da 0.5 lido aqui já nem o cita.

O que todos têm em comum, e o Planejador não tem:

- **cada passo ou garante, ou estreita, ou protege**;
- **só se repete onde não há nada a perder**;
- a ordem vem do item: o garantido primeiro, a escolha (profanação) no alvo mais difícil, a sorte por último e na
  vaga mais barata de limpar.

## 5. A lógica que falta: passos seguros

Um passo é **seguro** quando, dando errado, nenhum alvo que já está no item sai e nenhum alvo que falta fica travado
(a definição completa e o desenho estão na seção 7). Os laços seguros que as regras da bancada já permitem:

| Laço | Como é | Quando é seguro | Passos em média |
| --- | --- | --- | --- |
| Vaga garantida | Essência (item mágico) ou Perfect Essence / Alloy | sempre, uma por item | 1 |
| Item mágico | Transmutation, Augmentation; errou, Annulment ou base nova | o item ainda não tem alvo | 2 ÷ chance − 1 |
| Lado isolado | Exalted + presságio do lado; errou, Annulment + presságio do lado | o lado não tem nenhum alvo | 2 ÷ chance − 1 |
| Lado cheio | Exalted sem presságio | o outro lado está cheio: o Exalted só pode cair no lado que falta | igual ao de cima, sem gastar presságio |
| Profanação | osso + Necromancy do lado; escolhe entre três; errou, Omen of Light + Annulment | sempre (precisa de vaga no lado) | 2 ÷ chance − 1 (o Echoes sobe a chance) |
| Whittling | Chaos + Whittling (com Erasure, só daquele lado) | o modificador de menor nível é lixo | 1 ÷ chance, enquanto a condição valer |
| Troca no lado só com lixo | Chaos + Erasure daquele lado | o lado só tem lixo e o outro está cheio: sai o lixo e o novo cai no mesmo lado | 1 ÷ chance (o melhor caminho de hoje já acha este) |
| Trava | Fracturing Orb | todos os modificadores do item são alvos (qualquer um que travar serve) | 1 (regra muda na 1.0) |

Fora disso, o passo é **arriscado**, e a chance de perder um alvo sai exata das regras: no Annulment ao acaso, é a
fração de alvos entre os que podem sair.

**Exemplo, o anel da seção 2 (conta de papel, com a revelação pelos pesos):**

1. Transmutation até sair um dos três alvos (15% por tentativa; errou, Annulment e de novo). Nada a perder.
2. Essência de um dos outros dois alvos: certo.
3. O terceiro alvo pela profanação, com Necromancy do lado dele: cerca de 30% por osso; errou, Omen of Light +
   Annulment e outro osso.

São cerca de 20 passos em média (12 no item mágico, 1 da essência e 6 a 8 na profanação), **nenhum deles com
risco**, só com materiais que hoje já estão marcados, mais o Omen of Light. As receitas de hoje gastam de 81 a 135
passos no mesmo anel, com 38 a 65 Annulment ao acaso. O melhor caminho de hoje chega perto no número (20,8 passos),
mas jogando 2,2 bases fora e usando Chaos e Annulment às cegas no meio. Este roteiro não usa o Homogenising. **O
protótipo da seção 7 mediu 19,6 passos** para este anel, com nenhum passo arriscado.

**Exemplo honesto, o arco difícil:** nenhum laço seguro dá chance alta para três prefixos físicos em T3 ou melhor
(1 em 59 por Perfect Exalted com o presságio de lado). O Planejador deve dizer isso, e não devolver uma receita de 4.600
passos: "um alvo sai da essência, um da profanação; o terceiro depende de sorte, 1 em 59 por tentativa", e apontar as
saídas (aceitar um tier abaixo, começar de uma base que já tenha o modificador, travar com Fracturing).

## 6. Plano de correção

### O que fica, o que muda e o que é reescrito

**Não é o caso de reescrever tudo.** O Craft tem cerca de 7.400 linhas de regra e conta no `gde-core` (sem os testes)
e 122 testes. As sete causas da seção 3 estão em duas peças; o resto funciona e é conferido por teste.

| Peça | Onde | Linhas (sem testes) | O que acontece |
| --- | --- | --- | --- |
| As regras de cada material, a pool e a revelação | `craft/mod.rs` | 2.230 | **Fica.** Ganha a função que diz o que pode sair (Fase 0, item 1). As regras só mudam na Fase 2 |
| As chances | `craft/odds.rs` | 415 | **Fica.** Ganha o tier no alvo (item 5) |
| A bancada e o leitor do item colado | `craft/bench.rs`, `craft/paste.rs` | 1.330 | **Fica** |
| Os alvos, a checagem do impossível, os preços, os materiais na conta | `craft/plan.rs` | 740 | **Fica.** Entram o Omen of Light e o aviso do Homogenising |
| A simulação que mede uma estratégia (`Plan::measure`, `Policy`) | `craft/plan.rs` | 530 | **Fica.** Ganha os contadores novos (item 6) |
| **O catálogo de receitas** (`Plan::recipes`, `RecipePolicy`) | `craft/plan.rs` | 500 | **Reescrito:** vira a receita por vaga (item 4). É a peça que aposta |
| A conta do melhor caminho (o grafo, os blocos, a secante, as três passadas) | `craft/optimizer.rs` | 570 | **Fica.** É genérica: resolve qualquer modelo que receber |
| **O modelo do melhor caminho** (a situação do item, as ações, as chances) | `craft/optimizer.rs` | 940 | **Muda bastante** (Fase 1): os níveis de risco, o nível do lixo, as ações que faltam, sem o Homogenising |
| O caminho mostrado (`main_path`) e a ligação com a simulação | `craft/optimizer.rs` | 180 | `main_path` é **reescrito** (40 linhas); o resto fica |
| A tela do Planejador | `gde-ui/src/screens/craft/planner.rs` | 2.140 (com os testes) | **Muda** onde desenha as receitas e o caminho |

Em números: reescrever cerca de 540 linhas (7%), mudar a fundo outras 940 (13%), e somar coisa pequena no resto.

Por que não começar do zero:

- nenhuma causa da seção 3 vem das regras, da simulação ou da conta do melhor caminho;
- a simulação é o que **confere** qualquer algoritmo novo com as regras da bancada. Jogá-la fora tira a régua;
- reescrever as regras obrigaria a conferir de novo tudo o que os 55 testes delas cobram hoje.

Por que reescrever o catálogo, em vez de remendar: ele é uma lista de roteiros fixos que dividem o mesmo acabamento
("Exalted; errou, Annulment"). Trocar só a remoção (item 2) tira o pior, mas o desenho continua sem saber **de onde
vem cada alvo**, que é a pergunta que a receita por vaga responde. O item 2 vale como primeiro passo, porque é pequeno
e já corta os milhares de Annulment.

**A receita por vaga já está desenhada e conferida num protótipo: seção 7.**

**O que este plano ainda não define** (precisa de um desenho curto antes do código):

1. No melhor caminho (Fase 1): como o risco limitado entra na conta (ações proibidas, ou um peso), e quanto o estado
   cresce com o nível do lixo.
2. Na tela: o desenho do roteiro por alvo e por passo (o que ela recebe está na seção 7.7).

A Fase 0 inteira já está definida o bastante para escrever.

### Fase 0 — o Planejador para de apostar (sem mexer em regra do jogo)

Pode ser feita já: usa só o que a bancada simula hoje. Tudo em `gde-core`, testável sem janela.

1. **Medir o risco de cada passo.** Uma função pura que, para o item de agora, um material e os presságios, devolve
   quais modificadores podem sair e a chance de cada um (a mesma regra do `remove_one` de `craft/mod.rs`, exposta).
   Dela sai "a chance de este passo tirar um alvo". A bancada pode usar a mesma função para **acender no cartão os
   modificadores que podem sair** com o material na mão, como o jogo faz.
2. **Trocar a remoção das receitas.** `RecipePolicy::remove` passa a escolher, nesta ordem: Omen of Light + Annulment
   (o lixo é o profanado); Annulment simples ou de lado (só há lixo entre os que podem sair); Chaos + Whittling (o de
   menor nível é lixo). Sem remoção segura, a receita **não** usa Annulment ao acaso: ou segue por outra vaga, ou
   para e diz o que falta (item 6).
3. **Omen of Light no laço da profanação** (`RecipePolicy::desecrate`) e na lista "Materiais na conta".
4. **Receita nova, "por vaga", no lugar do catálogo fixo.** O desenho completo está na **seção 7**: as fontes de cada
   alvo, a divisão (quem vem de onde), a ordem, o que fazer sem passo seguro e o que a tela recebe. Ela é uma
   `Policy`, medida pela simulação que já existe (`Plan::measure`). As receitas de hoje ficam só como comparação, até
   saírem. **Nenhuma peça da receita nova usa o Homogenising.**
5. **Chance com tier.** `odds::target_chance` aceita o alvo com tier mínimo, para as chances mostradas e as contas da
   receita por vaga baterem com o que o jogador pediu.
6. **Novos números por receita, e nova ordem.** A simulação passa a contar: passos certos, tentativas de sorte (e a
   chance de cada uma), **alvos perdidos por craft** e bases. A tabela ordena por: nenhum alvo perdido primeiro;
   depois menos tentativas de sorte; depois passos. O custo continua só de referência.
7. **Dizer onde sobra sorte.** Receita em que algum alvo só sai por tentativa de chance baixa mostra isso por
   extenso ("Attack Speed T2: 1 em 14 por tentativa, sem risco para o resto"), no lugar de um total de milhares de
   passos. E, quando um material desmarcado tornaria um alvo seguro, a tela diz qual ("com o Omen of Dextral
   Annulment marcado, este alvo deixa de arriscar os outros"), com o preço de referência ao lado.
8. **A tela mostra o roteiro, não só a tabela.** Por alvo: de onde ele vem. Por passo: a chance, o que fazer se
   errar e o que está em risco. Textos novos nos dois idiomas, com os termos do jogo marcados.
9. **O Homogenising vira legado no Planejador.** A bancada continua simulando (quem joga Standard ainda pode ter).
   No Planejador ele segue desmarcado, ganha o aviso "só no Standard", a receita dele deixa de aparecer em "Fora da
   conta" enquanto está desmarcado, e ele nunca é sugerido como "o que destrava" (item 7).

### Fase 1 — o melhor caminho com a mesma régua

1. **Três níveis no lugar de um número só:** *Seguro*, *Risco limitado* (até uma chance de perda por passo, mostrada)
   e *Mais rápido* (o de hoje). O jogador vê os três lado a lado: quanto de passo e de material custa não apostar. **O
   nível Seguro é a receita por vaga da seção 7**; o melhor caminho fica com os outros dois, e o risco limitado começa
   de onde a receita por vaga para.
2. **O lixo ganha o que a conta precisa:** de cada lado, se o lixo é o de menor nível (para o Whittling). É mais
   estado; a conta em blocos de 08/12/2026 foi feita para isso. As tags do lixo **não** entram: só serviriam ao
   Homogenising.
3. **Ações que faltam:** Whittling, Omen of Light, Greater Exaltation e, depois da 1.0, Fracturing.
4. **Caminho principal pela saída mais provável**, com a chance acumulada, e não pela melhor.
5. **Sem Perfect à toa:** a versão Greater ou Perfect só entra quando o alvo tem tier mínimo que ela ajuda a
   alcançar, não por alguns pontos de chance em "qualquer tier".

### Fase 2 — regras e dados (depois do patch 1.0 e da reimportação)

A 1.0 abre em 11/12/2026 e a decisão de 07/12/2026 é não mexer em regra antes dela.

1. **Revelação:** sortear pelos pesos, garantir uma opção exclusiva quando o nível deixa, e dar ao piso do Ancient a
   exceção das moedas. Continua marcada como estimativa, com as duas contas à vista enquanto ninguém medir no jogo.
2. **Presságios que faltam na bancada:** os dois de Coronation com lado (o Regal só põe prefixo ou só sufixo) e os
   dois de Crystallisation (a Perfect Essence e, na 1.0, o Alloy só tiram de um lado). Com eles, o Regal e a Perfect
   Essence viram passos seguros. Hinekora's Lock e os Catalysts com o Omen of Catalysing Exaltation ficam para
   depois; a recombinação não entra (desligada na 0.5.0). **Corrigido em 11/12/2026:** os dois de Coronation não se
   conseguem desde a 0.3.0 e não entram (seção 11.6); os de Crystallisation entraram.
3. **Fracturing** com a regra da 1.0 (4 modificadores que possam ser fraturados; o profanado não pode), na receita
   por vaga ("travar o alvo caro antes de arriscar").
4. **Conferir contra a 1.0:** a vaga única de criação; o Omen of Greater Annulment (uma fonte diz que saiu do jogo,
   e o PoE2DB ainda o lista); e se o Omen of Catalysing Exaltation ainda se consegue, antes de gastar tempo com
   Catalysts.

### Testes que cobram a correção

- Nenhuma receita "segura" tem passo com chance de tirar alvo (a função do item 1 da Fase 0 confere cada passo).
- O anel da seção 2, com os materiais de fábrica mais o Omen of Light: a receita por vaga termina com **zero** alvo
  perdido e fica perto dos 20 passos que o protótipo mediu.
- O arco difícil, com os materiais de fábrica: a receita **para**, diz que o Attack Speed não tem fonte segura e
  aponta o Omen of Dextral Annulment como o que destrava; com ele marcado, fecha sempre.
- Com tier mínimo, nenhuma tentativa em vaga sobrando tem chance de travar a família de um alvo.
- Com cinco alvos, a divisão diz quantos têm fonte segura antes de gastar qualquer material.
- O item colado já mágico ou raro: a receita continua dele sem tirar o que já serve.
- Com o Homogenising desmarcado (o padrão), ele não aparece em nenhum passo, em nenhum aviso de "o que destrava" nem
  em "Fora da conta".
- O laço da profanação usa o Omen of Light e nunca tira outro modificador.
- O caminho principal do melhor caminho segue a saída mais provável.
- Os de hoje continuam passando: a mesma semente dá o mesmo resultado, o desmarcado fica fora, os dicionários têm as
  mesmas chaves.

### O que muda na documentação quando o código entrar

[funcionalidades/craft.md](funcionalidades/craft.md) (Planejador), [ESTUDO_PLANEJADOR_CRAFT.md](ESTUDO_PLANEJADOR_CRAFT.md)
(o catálogo de receitas e a seção 11), [STATUS.md](STATUS.md) e o CHANGELOG.

## 7. Desenho da receita por vaga

> **Conferido com um protótipo descartável**, que ficou fora do repositório: uma estratégia escrita em cima das regras
> da bancada e medida pela simulação que já existe (`Plan::measure`). Os números da seção 7.8 são dele. Nada foi
> conferido dentro do jogo.

### 7.1 A ideia

Cada alvo precisa de uma **fonte**: o passo que o põe no item. As fontes seguras são poucas, e cada uma serve a um
alvo só. A receita por vaga faz quatro coisas:

1. decide de onde vem cada alvo que falta (a **divisão**, seção 7.4);
2. segue a ordem que as regras do jogo impõem (seção 7.5);
3. em cada passo, só usa o que não pode tirar um alvo nem travar a família de um alvo (seção 7.2);
4. quando não há passo seguro, **para** e diz o que falta e o que destravaria (seção 7.6).

Ela não guarda nada de um passo para o outro: olha o item de agora e decide. Se a sorte muda o item (o Regal traz um
alvo de graça, a pesca traz outro alvo que o esperado), a divisão é refeita sozinha.

### 7.2 O que é um passo seguro

Duas perguntas, respondidas por duas funções puras do `gde-core`:

| Pergunta | Função nova | Como responde |
| --- | --- | --- |
| Este passo pode **tirar** um alvo? | `craft::removable(item, material, presságios)` | Devolve os modificadores que podem sair, pela mesma regra do `remove_one`: o lado do presságio, só o profanado com o Omen of Light, só o de menor nível com o Whittling, nunca o fraturado. O passo tira alvo se houver alvo na lista |
| Este passo pode **travar** um alvo? | `craft::odds::lock_chance(item, material, presságios, alvos)` | A chance de o modificador novo ser da família de um alvo que falta **sem servir** (tier abaixo do pedido, ou outro tipo da mesma família). Ele ocupa a família, e o alvo não entra mais enquanto ele estiver lá |

**Passo seguro:** nenhum alvo entre os que podem sair, **e** a chance de travar é zero ou existe um passo seguro que
desfaz o erro.

A trava apareceu no protótipo: sem ela na conta, 2% dos crafts do anel "T3 ou melhor" ficavam presos para sempre (um
tier fraco de resistência entrava numa tentativa e nada mais conseguia tirá-lo sem risco).

### 7.3 As fontes

| Fonte | Como é | Quantos alvos | Quando pode | Passos em média |
| --- | --- | --- | --- | --- |
| **Item mágico** | Transmutation; não veio um alvo aceito, Annulment (o item volta a normal) | 1 | o item ainda não tem alvo nenhum | 2 ÷ chance − 1 |
| **Essência** | Lesser, normal ou Greater no item mágico | 1 por item (a vaga de criação) | o alvo tem essência que dá o tier pedido | 1 |
| **Perfect Essence ou Alloy** | troca um modificador pelo garantido, no item raro | o mesmo 1 da vaga de criação | tudo o que pode sair é lixo: nada guardado no item, ou o lado do alvo cheio só de lixo | 1 (**não medido**) |
| **Laço do lado limpo** | Exalted do lado; errou, desfaz e tenta de novo | 1 por lado | o lado não tem alvo nenhum **e** há como desfazer sem risco: o Annulment de lado marcado, ou o item ainda sem alvo | 2 ÷ chance − 1 |
| **Profanação** | osso com o Necromancy do lado; escolhe entre três; não veio, Omen of Light + Annulment | 1 por item | há osso marcado e vaga no lado | 2 ÷ chance − 1 |
| **Vaga sobrando** | um Exalted do lado, sem volta | o que vier | sobra vaga além das que os alvos do lado precisam, **e** a chance de travar é zero | 1 por tentativa |
| **Troca com Chaos** | Chaos com o Erasure do lado, o Whittling ou os dois | o que vier | só lixo pode sair, e do lado que interessa | 1 por tentativa |
| **Tentativa final** | Exalted na última vaga do lado | o que vier | nada acima serve. Não tira alvo, mas se errar o lado fecha | 1 |

Duas variações que encurtam o laço, usadas quando valem:

- **O outro lado cheio:** o Exalted não precisa do presságio de lado (só pode cair no lado que falta), e o Chaos com
  o Erasure do lado troca o lixo num passo só, em vez de dois.
- **A profanação antes do laço**, quando são de lados diferentes: ela enche o lado dela e deixa o laço do outro lado
  na situação acima. No arco difícil, as duas juntas levaram o laço de 58 para 39 passos.

**Quantos alvos cabem com segurança:** um do item mágico, um da vaga de criação, um da profanação e um de cada lado
limpo. Na prática, **até quatro**; o quinto depende de vaga sobrando, de troca com Chaos ou de sorte. No protótipo, o
anel com cinco alvos fechou sem risco em 4% dos crafts com os materiais de fábrica e em 50% com tudo marcado menos o
Homogenising.

### 7.4 A divisão: de onde vem cada alvo

Uma função pura, `split(item)`, refeita a cada passo. Ela é pequena porque as fontes são poucas:

1. **Candidatos à vaga de criação:** nenhum, ou cada alvo que falta e tem essência marcada (só com o item normal ou
   mágico, a vaga de criação livre e a família do alvo livre).
2. **Para cada candidato, por lado:** quantos alvos faltam sem ele; se o lado terá laço (nenhum alvo nele depois da
   essência, Annulment de lado marcado, algum alvo de moeda); o **déficit** = os que faltam menos o do laço.
3. **A profanação** cobre um alvo de um lado com déficit, se há osso marcado e o item não tem profanado.
4. **`falta`** = a soma dos déficits que sobraram. É o número de alvos **sem fonte segura**.
5. Fica o candidato de menor `falta`. No empate, a essência vai para o alvo mais difícil pelas moedas (o de menor
   peso na pool).
6. **O que o item mágico aceita:** o alvo de moeda cuja chegada **diminui** a `falta` (a mesma conta, feita como se
   ele já estivesse no item). No anel, os três alvos são aceitos. No arco, o dano físico plano é recusado: ele é o
   único com essência, e pegá-lo no item mágico desperdiçaria a vaga de criação.
7. **O alvo da profanação:** o que só a profanação dá; senão, o mais difícil entre os dos lados sem laço.

São no máximo sete candidatos e dois lados: a conta não aparece no tempo. Os oito casos da seção 7.8, com mais de
mil crafts cada, rodaram em 2 segundos.

### 7.5 A ordem

A ordem vem das regras do jogo, não de uma escolha: a essência só entra no item mágico, o laço precisa do lado limpo, e
a sorte fica por último para não fechar a vaga de ninguém.

**Item normal:** Transmutation. A versão é a normal com alvo em "qualquer tier"; com tier mínimo, a de maior chance
para os alvos aceitos (com folga de 5%, para não subir de versão à toa).

**Item mágico, com um modificador:**

1. Não é um alvo aceito e a divisão ainda precisa do item mágico → Annulment (nada a perder).
2. É lixo que ocupa a família de um alvo → Annulment (travaria o alvo depois).
3. Senão: a essência que a divisão escolheu; sem essência, Regal.

**Item raro**, o primeiro que servir:

| # | Passo | Quando |
| --- | --- | --- |
| 0 | Omen of Light + Annulment | há um profanado que não serviu |
| 1 | Profanação (osso, Necromancy do lado, Abyssal Echoes) | o alvo dela é de um lado **sem** laço |
| 2 | Laço do lado limpo: Exalted do lado; com lixo no lado, primeiro desfaz (Chaos com Erasure se o outro lado está cheio; senão Annulment simples ou de lado) | o lado não tem alvo e há como desfazer |
| 3 | Vaga sobrando: Exalted do lado | sobra vaga e a chance de travar é zero |
| 4 | Profanação | o alvo dela é de um lado com laço (depois do laço) |
| 5 | Troca com Chaos (Erasure, Whittling) | o lado está cheio e só lixo pode sair |
| 6 | Tentativa final: Exalted do lado | ainda há vaga e algum alvo do lado não está travado |
| 7 | **Parar** | nada acima serve |

No laço (passo 2), desfaz-se antes de tentar de novo quando o lado ainda precisa de mais de um alvo (para não gastar
vaga), quando o lado encheu, ou quando o lixo trava uma família. Com um alvo só faltando no lado, as vagas livres são
tentadas em sequência e só depois se desfaz.

Na revelação: fica a opção que serve a um alvo que falta; sem ela, outras três com o Abyssal Echoes; sem ele, a opção
que não ocupa a família de um alvo. É a regra de hoje (`Plan::reveal_choice`).

### 7.6 Quando não há passo seguro

A receita **não** usa Annulment ao acaso. Ela para e devolve:

- quais alvos têm fonte segura e quais não têm (a `falta` da divisão, já na largada, antes de gastar qualquer coisa);
- para o alvo sem fonte: a chance por tentativa e quantas tentativas cabem;
- **o que destravaria:** a divisão é refeita com cada material desmarcado ligado, um por vez; o que baixa a `falta`
  aparece como sugestão, com o preço de referência. O Homogenising nunca entra nessa lista.

Medido no arco difícil com os materiais de fábrica: três dos quatro alvos têm fonte segura (item mágico, essência,
profanação); o Attack Speed não tem. A receita fecha o item sem risco em 6% dos crafts e para nos outros 94%. Ligando
só o **Omen of Dextral Annulment**, o Attack Speed ganha o laço do lado limpo e a receita fecha em 100% dos crafts,
sem nenhum passo arriscado (107 passos em média).

Seguir depois da parada, com o risco à vista, é o nível "Risco limitado" da Fase 1; não faz parte desta receita.

### 7.7 O que a tela recebe

- **Por alvo:** a fonte (item mágico, essência, laço, profanação, vaga sobrando, sem fonte segura).
- **Por passo do roteiro:** o material e os presságios; os alvos que podem sair nele; a chance por tentativa; o que
  fazer se errar (o passo que desfaz); a chance de tirar alvo (sempre zero nesta receita) e a de travar.
- **Os números medidos**, da simulação: passos em média e "9 em 10 terminam em até", usos de cada material, e dois
  contadores novos: **alvos perdidos por craft** e **crafts que pararam**.
- O roteiro mostrado é o do ramo mais provável. Onde a sorte muda o caminho ("se a pesca trouxer B em vez de A, a
  essência passa a ser a de A"), a divisão refeita para cada caso dá a frase.
- "Abrir na bancada" continua funcionando sem mudança: a receita é uma `Policy` como as de hoje.

### 7.8 Medido no protótipo

Os mesmos casos da seção 2. "Fecha sem risco" é a parte dos crafts que chega ao item sem nenhum passo arriscado.

| Caso | Hoje, receitas (passos) | Hoje, melhor caminho | Por vaga (passos) | Fecha sem risco |
| --- | --- | --- | --- | --- |
| Anel, qualquer tier, padrão do app | 81 a 135 | 20,8 e 2,2 bases fora | **19,6** | 100% |
| Anel, qualquer tier, tudo menos o Homogenising | 19 a 52 | 14,3 e 0,8 base fora | 17,1 | 100% |
| Anel, T3 ou melhor, padrão do app | 215 a 292 | 25,3 e 2,4 bases fora | **18,6** | 100% |
| Anel, T3 ou melhor, tudo menos o Homogenising | 28 a 72 | 17,7 e 0,9 base fora | 18,1 | 100% |
| Arco, qualquer tier, padrão do app | 81 a 188 | 19,5 e 2,9 bases fora | 24,6 | 100% |
| Arco, qualquer tier, tudo menos o Homogenising | 54 a 119 | 17,4 e 0,7 base fora | 24,6 | 100% |
| Arco difícil, padrão do app | 4.607 a 24.171 | 179 e 34,8 bases fora | para (seção 7.6) | 6% |
| Arco difícil, padrão + Omen of Dextral Annulment | — | — | 107,4 | 100% |
| Arco difícil, tudo menos o Homogenising | 361 a 2.068 | 59,8 e 7,3 bases fora | 90,5 | 100% |

O que os números dizem:

- Nos casos comuns, a receita por vaga fica **perto do melhor caminho de hoje** (de 7 passos a menos a 7 a mais), sem
  jogar base fora e sem nenhum passo às cegas, e de 3 a 15 vezes abaixo das receitas de hoje com os materiais de
  fábrica.
- No arco difícil com tudo marcado ela gasta mais passos (90 contra 60), porque o melhor caminho de hoje ganha
  apostando: joga 7 bases fora por item.
- Nenhum passo usado podia tirar um alvo: antes de cada remoção, a estratégia confere a lista do que pode sair. O
  protótipo não tem o contador de alvos perdidos; ele entra com a Fase 0 e passa a cobrar isso por teste.

O roteiro do anel com os materiais de fábrica, como saiu: 6,7 Transmutation e 5,7 Annulment (item mágico), 1
essência, 2,6 ossos com o Necromancy do lado, 2,1 novas opções com o Abyssal Echoes e 1,6 Omen of Light + Annulment.

### 7.9 Onde entra no código

| O quê | Onde | Tamanho estimado |
| --- | --- | --- |
| `removable` (o que pode sair), tirada do `remove_one` para os dois usarem a mesma regra | `craft/mod.rs` | 30 linhas |
| `lock_chance` e a chance com tier mínimo | `craft/odds.rs` | 60 |
| A divisão, a estratégia (`Policy`) e o roteiro para a tela | arquivo novo, `craft/slots.rs` | 450 (o protótipo tem 540 com a medição) |
| Os contadores de alvo perdido e de parada na simulação | `Plan::run_once` e `RecipeResult`, em `craft/plan.rs` | 40 |
| A receita nova na lista e na ordem; o catálogo antigo sai depois | `Plan::recipes`, `plan::rank` | 60 |
| O Omen of Light em "Materiais na conta" | `Plan::materials` | 5 |
| O roteiro na tela | `gde-ui/src/screens/craft/planner.rs` | a desenhar |

### 7.10 Limites deste desenho

- **É uma regra boa, não a melhor conta.** A divisão escolhe por contagem (quantos alvos ficam sem fonte), não pelo
  número de passos. Há uma versão exata: tratar cada laço como uma ação de custo fechado (2 ÷ chance − 1) deixa o
  grafo sem ciclos, e a melhor divisão sai por conta direta, sem iteração. Só vale escrever se a medição mostrar a
  regra perdendo passos; nos casos acima ela empata com o melhor caminho de hoje.
- **Não medido:** a Perfect Essence e o Alloy como fonte; o item colado já mágico ou raro; item com fraturado; o
  presságio do lorde; o Omen of Greater Exaltation; classes além do anel e do arco.
- **A chance da profanação** vem do modelo da revelação, que é aproximado (seção 3.6). Os passos da profanação mudam
  quando a Fase 2 trocar o modelo; a segurança dela não muda.
- **Acima de quatro alvos** a receita depende de tentativa, e diz isso.

## 8. Decisões para o mantenedor

1. **A régua nova:** ordenar por "não perder alvo" antes dos passos (Fase 0, item 6). Recomendado: sim; é o que
   resolve o pedido de "menos repetição ao acaso" sem trazer o preço de volta.
2. **O catálogo de receitas:** trocar pela receita por vaga, ou manter as duas? Recomendado: manter as antigas só
   enquanto a nova é conferida, depois tirar.
3. **Os presságios desmarcados de fábrica:** continuam desmarcados. Recomendado: a receita segura mostrar, por alvo,
   qual presságio desmarcado a destravaria e quanto custa, sem marcar sozinha.
4. **Omen of Light:** entra marcado de fábrica? Recomendado: sim, depois de ver a cotação dele; é a peça que faz a
   profanação poder ser repetida sem risco.
5. **A revelação pelos pesos:** adotar a hipótese (Fase 2) ou esperar alguém medir no jogo?
6. **Quando:** Fase 0 já, ou tudo depois da 1.0?
7. **O Homogenising:** manter no Planejador com o aviso "só no Standard" (Fase 0, item 9), ou tirar de vez a receita,
   as versões "+ presságio da mesma tag" e as ações do melhor caminho? Recomendado: o aviso agora; tirar o código
   depois da 1.0, se as notas finais confirmarem que ele não volta. É bastante código para manter por um material que
   a liga não tem.
8. **No item mágico, quando não vem o alvo:** Annulment (como as receitas de hoje e o protótipo) ou base nova? A conta
   de passos é a mesma; um gasta uma moeda, o outro uma base. Recomendado: Annulment, e a tela dizer que base nova dá
   no mesmo.
9. **O nível Seguro do melhor caminho:** deixar de fazer, já que a receita por vaga é o caminho seguro? Recomendado:
   sim. O melhor caminho fica como "mais rápido, com o risco à vista".
10. **Parar ou arriscar:** quando não há passo seguro, a receita por vaga para e explica (seção 7.6). Recomendado:
    manter assim, e deixar o "seguir com risco" para a Fase 1.

## 9. O que não foi conferido

- **Nada dentro do jogo.** As regras são as da bancada, que também não foram conferidas lá.
- Os números da seção 2 são de uma rodada, em um computador, com 6 s por receita. Servem para a ordem de grandeza.
- As contas de papel das seções 3.6 e 5 usam os pesos dos arquivos do app (PoE2DB, patch 0.5) e não passaram pelo
  motor: são estimativas.
- **O protótipo da seção 7** rodou uma vez, neste computador, no anel e no arco, sempre de base branca. Ele mede os
  passos e quantos crafts fecham; não tem o contador de alvos perdidos. O que ele não cobre está na seção 7.10. O
  arquivo ficou fora do repositório, numa pasta temporária: serve de ponto de partida para a Fase 0, não de código
  pronto.
- **O Homogenising:** a linha da 0.4.0 ("deixam de cair") e a falta de qualquer linha na 1.0.0 foram lidas no texto
  das notas no PoE2DB. A linha da 0.5.0 (só na troca de moedas do Standard) veio de um trecho que a leitura automática
  devolveu resumido, não palavra por palavra. As notas da 1.0 no PoE2DB eram, em 07/12/2026, uma tradução das notas
  chinesas; vale conferir as oficiais no dia.
- Se o Omen of Catalysing Exaltation ainda se consegue, e como exatamente ele sobe a chance.
- Os pesos da revelação não são públicos.
- O preço do Omen of Light e dos outros presságios não foi olhado nesta análise. (Olhado em 10/12/2026, depois da
  implementação: seção 11.2, item 9.)
- A 1.0 pode mudar qualquer uma destas regras.

## 10. Fontes

Guias e páginas lidos para a seção 4 e para as regras citadas. Três sites recusaram a leitura automática (Mobalytics,
Vulkk e o poe2wiki); do poe2wiki só entrou o que apareceu nos resultados da busca.

- [PoE2 0.5 Crafting Guide (Timesaver)](https://timesaver.gg/blog/poe2-0-5-crafting-guide): o roteiro da 0.5, a vaga
  única de criação, Omen of Light e Whittling como as duas formas de refazer sem perder o resto.
- [Omen of Whittling Guide (Timesaver)](https://timesaver.gg/blog/poe2-omen-of-whittling-guide): "menor nível" é o
  nível do modificador, não o tier; o jogo mostra o que vai sair; o par com o Erasure.
- [PoE 2 0.3 Guaranteed Mods Crafting Guide (AOEAH)](https://www.aoeah.com/news/4116--poe-2-03-guaranteed-mods-crafting-guide--how-to-craft-bis-gear-jewels-rings-weapon-armor):
  tags e Homogenising, Fracturing para travar, Crystallisation. É da 0.3: ainda empilha essências, o que a 0.5 não
  deixa.
- PoE2DB: [a lista de presságios](https://poe2db.tw/us/Omen), [Abyss](https://poe2db.tw/us/Abyss),
  [Omen of Light](https://poe2db.tw/us/Omen_of_Light), [Omen of Whittling](https://poe2db.tw/us/Omen_of_Whittling),
  [Omen of Dextral Crystallisation](https://poe2db.tw/us/Omen_of_Dextral_Crystallisation),
  [Omen of Sinistral Coronation](https://poe2db.tw/us/Omen_of_Sinistral_Coronation),
  [Omen of Homogenising Exaltation](https://poe2db.tw/us/Omen_of_Homogenising_Exaltation).
- PoE2DB, as notas de patch: [0.4.0](https://poe2db.tw/us/Version_0.4.0) (os dois presságios de Homogenising deixam
  de cair), [0.5.0](https://poe2db.tw/us/Version_0.5.0) (só no Standard; o Recombinator desligado; o Omen of
  Corruption não se consegue mais) e [1.0.0](https://poe2db.tw/us/Version_1.0.0) (nada sobre o Homogenising; Flux,
  Fracturing e o Crystallisation com Alloys).
- [Omen of Homogenising Exaltation (Game8)](https://game8.co/games/Path-of-Exile-2/archives/550302): repete a linha
  da 0.4.0.
- poe2wiki, pelos resultados da busca: [Desecrated modifier](https://www.poe2wiki.net/wiki/Desecrated_mod) (uma opção
  exclusiva garantida; as três opções não são tiers do mesmo modificador),
  [Ancient Jawbone](https://www.poe2wiki.net/wiki/Ancient_Jawbone) (a exceção do nível mínimo) e
  [Omen of Homogenising Exaltation](https://www.poe2wiki.net/wiki/Omen_of_Homogenising_Exaltation) (a tag decide; o
  histórico de versões põe o fim da queda na 0.4.0).

## 11. Como ficou (implementado em 10/12/2026)

### 11.1 O que entrou

| O quê | Onde |
| --- | --- |
| O que um material pode tirar (`removable`, `removal_candidates`) e a pool e a chance da revelação (`reveal_pool`, `reveal_chance`) | `crates/gde-core/src/craft/mod.rs` |
| A chance com tier mínimo (`chance_of`) e a chance de travar um alvo (`lock_chance`) | `crates/gde-core/src/craft/odds.rs` |
| A receita por vaga: a divisão, a estratégia e o roteiro | `crates/gde-core/src/craft/slots.rs` (arquivo novo) |
| A receita na lista, os contadores (alvos perdidos, passos de sorte, paradas), a ordem nova, o Omen of Light e os ossos em "Materiais na conta", o Homogenising como "só no Standard", as receitas do catálogo sem aposta | `crates/gde-core/src/craft/plan.rs` |
| O melhor caminho em dois níveis, as ações do Omen of Light e do Greater Exaltation, o caminho pela saída mais provável, o risco de cada passo, "não dá" acima de 5.000 passos | `crates/gde-core/src/craft/optimizer.rs` |
| O selo "pode sair" no cartão da bancada | `crates/gde-core/src/craft/bench.rs`, `crates/gde-ui/src/screens/craft/item_card.rs` |
| O roteiro por alvo e por passo, as pílulas "aposta" e "para em N%", o seletor do nível, os textos nos dois idiomas | `crates/gde-ui/src/screens/craft/planner.rs`, `assets/i18n/pt-BR.lang`, `assets/i18n/en.lang` |

Testes: 1.703 antes; 1.715 passando depois (4 ignorados), no Windows; o `clippy` com `-D warnings` limpo. A tela foi
vista só pelo modo captura (a parte de cima da receita aberta e o melhor caminho); o bloco "sem fonte segura" e a
lista do que destrava ficam abaixo do que a captura mostra e não foram vistos desenhados.

### 11.2 O que saiu diferente do plano

1. **A ordem das receitas** ficou em dois critérios: não perder alvo, depois os passos. Os "passos de sorte" aparecem
   na receita aberta, mas não ordenam: ordenar por eles antes dos passos punha na frente receitas mais longas.
2. **As receitas do catálogo** ganharam uma guarda geral, e não só a troca da remoção: o passo que pode tirar um alvo
   e a base nova que jogaria fora um alvo viram parada. Elas quase nunca fecham o item sozinhas (2% a 20% no anel) e
   ficam na lista só para comparar.
3. **O nível do meio do melhor caminho** mudou de regra. O plano falava em "risco limitado" por passo. Tentado com o
   limite de 1 chance em 3: a perda somada não ficava limitada (13 alvos perdidos por craft no arco difícil com tudo
   marcado) e, no arco difícil com os materiais de fábrica, a conta devolvia um caminho de 1,2 milhão de passos. Ficou
   **"Poupando o item"**: na conta, cada alvo perdido pesa como 20 passos a mais (`LOSS_WEIGHT`). Os passos mostrados
   não levam o peso.
4. **O Omen of Whittling ficou de fora do melhor caminho.** A conta resume o item e não guarda o nível de cada
   modificador. Tentada a aproximação "a chance de o de menor nível ser um que não serve, pelos níveis da pool": ela
   calculava 30 passos onde o medido dava 60 e não melhorava o resultado. Saiu. O Whittling vale na receita por vaga,
   que confere o item de verdade.
5. **Jogar fora um item que já tem alvo conta como alvo perdido**, no medido e no calculado (a base nova não é
   sorteio, mas é a mesma perda).
6. **Um caminho de mais de 5.000 passos em média vira "não dá"** (`MAX_PATH`).
7. **O Omen of Greater Exaltation** entrou em "Materiais na conta", marcado, como os presságios de lado do Exalted
   (0,09 Divine no Standard em 10/12/2026).
8. **O Fracturing não entrou**: espera a regra da 1.0, como a Fase 2.
9. **O Omen of Light começa desmarcado.** A decisão 4 da seção 8 recomendava marcá-lo "depois de ver a cotação". A
   cotação, vista no poe.ninja do Standard em 10/12/2026 (a liga temporária já tinha fechado; 1 Divine = 1.523
   Exalted): **Omen of Light 69 Divine**. Para comparar, os que o mantenedor desmarcou em 09/12/2026 por serem caros:
   Dextral Annulment 92, Dextral Erasure 91, Whittling 118, Sinistral Annulment 189, Sinistral Erasure 205. Os baratos:
   Sinistral e Dextral Exaltation 0,29 e 0,52; Sinistral e Dextral Necromancy 0,001 e 0,08; Abyssal Echoes 0,39;
   Preserved Jawbone 0,14. O Omen of Light é da mesma família e da mesma faixa de preço dos desmarcados, então entrou
   na mesma regra (`plan::DEFAULT_OFF`). **O preço disso:** com os materiais de fábrica a profanação é uma tentativa
   só, e a receita por vaga fecha dois alvos e para no terceiro, apontando o Omen of Light (seção 11.3).
   **Confirmado pelo mantenedor em 11/12/2026:** fica desmarcado.

### 11.3 Os números do código final

Os mesmos casos da seção 2, em compilação release, uma rodada, 6 s por conta. "Perdidos" são os alvos que já estavam
no item e se perderam por craft, em média (num sorteio ou com o item jogado fora). "De fábrica" é como o app abre:
desmarcados o Homogenising, os Erasure, os Annulment de lado, o Whittling e o Omen of Light.

| Caso | Alvo por alvo (receita) | Poupando o item | Mais rápido |
| --- | --- | --- | --- |
| Anel, qualquer tier, **de fábrica** | para: fecha os três em 18%; 0 perdido; destravam o Omen of Light ou o Sinistral Annulment | 24,2 passos; 1,0 perdido | 21,2 passos; 2,7 perdidos |
| Anel, qualquer tier, de fábrica + Omen of Light | 19,6 passos; fecha 100%; 0 perdido | 16,2; 0 | 13,9; 1,3 perdido |
| Anel, qualquer tier, tudo menos o Homogenising | 17,1; 100%; 0 | 11,9; 0 | 11,9; 0 |
| Anel, T3 ou melhor, **de fábrica** | para: fecha em 22%; 0 perdido; destravam os mesmos dois | 26,7; 1,5 perdido | 24,6; 2,9 perdidos |
| Anel, T3 ou melhor, de fábrica + Omen of Light | 18,6; 100%; 0 | 16,7; 0 | 15,6; 0,7 perdido |
| Anel, T3 ou melhor, tudo menos o Homogenising | 18,1; 100%; 0 | 13,6; 0 | 13,7; 0 |
| Arco, qualquer tier, **de fábrica** | para: fecha em 13%; 0 perdido; destrava o Omen of Light | 19,3; 1,1 perdido | 19,5; 1,4 perdido |
| Arco, qualquer tier, de fábrica + Omen of Light | 24,6; 100%; 0 | 14,7; 0,3 perdido | 14,4; 0,4 perdido |
| Arco, qualquer tier, tudo menos o Homogenising | 24,6; 100%; 0 | 13,5; 0,4 perdido | 13,3; 0,4 perdido |
| Arco difícil, **de fábrica** | para sempre, com dois dos quatro alvos; destravam o Omen of Light e o Dextral Annulment | 226 passos; 12 perdidos | 179 passos; 22 perdidos |
| Arco difícil, de fábrica + Omen of Light | para: fecha em 6%, com três dos quatro; destrava o Dextral Annulment | 119 passos; 4,9 perdidos | 93 passos; 9,4 perdidos |
| Arco difícil, tudo menos o Homogenising | 90,5; 100%; 0 | 46,4; 0,2 perdido | 45,8; 0,3 perdido |

- Em todos os casos a receita por vaga e as do catálogo terminam com **zero** alvo perdido: quando não há passo
  seguro, param.
- O calculado do melhor caminho fica até 15% acima do medido (a conta resume o item e é um pouco pessimista); os
  alvos perdidos calculados e medidos ficam próximos.
- Antes da correção, as receitas levavam de 81 a 24.171 passos nesses casos (seção 2), com os Annulment ao acaso.
- **O que os números dizem:** sem risco nenhum, os materiais baratos garantem dois alvos (o item mágico e a
  essência). O terceiro pede o Omen of Light (a profanação que se repete) e o quarto, um Annulment de lado. Quem não
  quer pagar por eles tem o melhor caminho, que mostra quantos alvos se perdem no meio.

### 11.4 O que falta

- **O resto da Fase 2** (a seção 11.6 diz o que já entrou): a revelação pelos pesos, o Fracturing na receita por vaga
  e a reimportação dos dados da 1.0.
- **A divisão exata** da receita por vaga (seção 7.10): hoje ela escolhe por contagem de alvos sem fonte.
- **O Whittling no melhor caminho**, com o nível do lixo guardado na situação.
- **Ver a tela dentro do jogo** e usar uma receita num item de verdade.
- **As cotações da liga nova:** as do item 9 acima são do Standard, na véspera da 1.0.

### 11.5 As decisões da seção 8, como entraram

Todas pelo recomendado, menos a 4: (1) a ordem por "não perder alvo"; (2) as receitas
antigas ficam, sem apostar; (3) os presságios caros continuam desmarcados e a receita diz qual destravaria; (4) **o
Omen of Light entrou desmarcado**, porque a cotação mostrou que ele é caro como os outros (seção 11.2, item 9), e o
mantenedor confirmou em 11/12/2026; (5) a
revelação pelos pesos fica para a Fase 2; (6) as Fases 0 e 1 já; (7) o Homogenising com o aviso "só no Standard", sem
tirar o código; (8) Annulment no item mágico; (9) o nível seguro é a receita por vaga; (10) sem passo seguro, a
receita para.

### 11.6 A parte da Fase 2 que não depende dos dados novos (11/12/2026)

O mantenedor perguntou se, com o que o PoE2DB já tinha, dava para adicionar as coisas novas. Conferido em 11/12/2026,
de madrugada, antes de a 1.0 abrir:

- **As regras novas já estavam nas notas da 1.0.0.** O Fracturing Orb passa a pedir 4 modificadores que possam ser
  fraturados, e o profanado diz que não pode. Os Omen of Sinistral e Dextral Crystallisation "também valem com
  Alloys", e a nota diz que é só mudança de texto (já vale hoje).
- **As tabelas de modificadores ainda eram as da 0.5.** Bows e Wands tinham as mesmas 140 e 185 linhas que o app
  importou em 02/12/2026, e o "nível de todos os feitiços" da varinha ainda era sufixo até +4 (na 1.0 vira prefixo até
  +3). As próprias notas dizem que os valores de cajado, varinha e foco não são finais.
- **Para reimportar depois:** o PoE2DB passou a mandar o `hover` de cada modificador comprimido (`?s=LZ4...`), e o
  `id_de` do `scripts/importar-craft-poe2db.py` precisa de ajuste antes. O material novo dos castelos (troca
  modificador que não serve por um fraturado) ainda não tinha nome nem página.
  **Feito em 11/12/2026**, com a 1.0 no ar: o importador virou o comando `craft` do `gde-importar`, o id passou a ser
  montado sem o `hover`, e os dados foram reimportados ([funcionalidades/craft.md](funcionalidades/craft.md), "Refazer
  os dados"). O Flux também passou à regra da 1.0 (uma resistência ao acaso, sem repetir).

**O que entrou:**

1. **Os presságios de Crystallisation**, na bancada e no Planejador. A Perfect Essence, a essência corrompida e o
   Alloy tiram só do lado do presságio (`craft::apply`, `craft::removal_candidates`); a essência comum não o gasta
   (`Omen::applies_to_mat`, `craft::omens_for`). Na receita por vaga (`SlotPolicy::safe_perfect`, `fill_side`,
   `fishing`), a troca usa o presságio do lado em que só sai o que não serve, basta **um** modificador que não serve
   daquele lado (sem o presságio era preciso encher o lado), e o item mágico pode trazer antes um alvo do outro lado.
   A receita "Perfect Essence no fim" ganha o presságio na guarda, e o melhor caminho ganha a ação
   (`Kind::Perfect(alvo, lado)`). Em "Materiais na conta" eles aparecem quando algum alvo tem Perfect Essence ou
   Alloy, **marcados**: no poe.ninja do Standard, em 11/12/2026, custavam 1,08 e 0,86 Divine (o Omen of Light, 66).
2. **A regra da 1.0 do Fracturing, na bancada** (`craft::fracturable`): 4 modificadores que possam ser fraturados, e
   o profanado, revelado ou não, não pode. As notas não citam outra exceção.

**Medido** (num anel com mana percentual, que só vem da Perfect Essence, e uma resistência; materiais de fábrica):

| Receita | Com o Crystallisation | Sem os dois |
| --- | --- | --- |
| Alvo por alvo | fecha sempre; 0 perdido; cerca de 49 passos (quase tudo é a Transmutation até sair a resistência) | fecha em 32%; nos outros, para e aponta o Sinistral Crystallisation |
| Perfect Essence no fim | fecha em 45%; 0 perdido | para sempre antes da troca |

**O que ficou de fora, e por quê:**

- **Os presságios de Coronation.** O item 2 da Fase 2 estava errado: as notas da **0.3.0** dizem que não se
  conseguem mais os Omen of Sinistral e Dextral Coronation, os dois de Alchemy e o Greater Annulment, e o poe.ninja
  do Standard não lista nenhum deles. É o mesmo engano do Homogenising (seção 3.4). A bancada já tinha os dois de
  Alchemy e o Greater Annulment, de antes: ficaram como estavam, e o Planejador não usa nenhum dos três.
- **O Fracturing na receita por vaga.** Ele trava um modificador **sorteado** entre os que podem ser fraturados:
  só é passo seguro quando todos são alvos. Custa cerca de 22 Divine no Standard e, desde a 0.5.0, só cai com passiva
  do Atlas. A receita "Fraturar primeiro" continua em "Fora da conta".
- **A revelação pelos pesos.** Não depende do patch, mas continua estimativa: o PoE2DB dá peso 1 a todo profanado e
  avisa que não consegue esse peso dos arquivos do jogo.

**As duas dúvidas do item 4 da Fase 2:** o Omen of Greater Annulment não se consegue desde a 0.3.0; o Omen of
Catalysing Exaltation se consegue (0,46 Divine no Standard). Os Catalysts continuam fora da bancada.

**Os números da seção 11.3 não mudam:** nenhum alvo daqueles quatro casos tem Perfect Essence nem Alloy, então o
Crystallisation nem aparece em "Materiais na conta" deles.

Testes: 1.722 passando (4 ignorados), no Windows; o `clippy` com `-D warnings` limpo. Cinco testes novos (a tabela
de [funcionalidades/craft.md](funcionalidades/craft.md)). **Nada foi conferido dentro do jogo**, e a tela não foi
aberta depois desta parte: os dois presságios novos entram na aba de presságios da bancada pela mesma lista dos outros.
