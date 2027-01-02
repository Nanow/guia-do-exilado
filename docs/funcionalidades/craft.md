# Simulador de Craft (aba Craft)

Estado: **aba própria do cabeçalho, sem o selo de BETA**, desde 02/12/2026 (antes ficava em Ferramentas → Craft (BETA)). Entrou
na 0.6.0 (app em Electron, 30/11/2026, 13 classes de item) e foi portado para o app em Rust em 02/12/2026, já com 43 classes (47 desde 11/12/2026, com as da 1.0 do jogo, e 55 desde 02/01/2027, com os oito jewels), o
painel de chances e o gasto com cotação. A tela foi redesenhada no mesmo dia, pelo desenho que o autor aprovou no canvas
"Craft — tela exclusiva". **Nada disto foi usado dentro do jogo.** Na tela, a bancada só foi vista pelos testes, pela captura do
app em modo captura (`GDE_TAB=craft`) e pelas capturas do exemplo `craft` (`cargo run -p gde-ui --example craft -- <pasta>`,
que também desenha a janela mínima, 1200 × 680).

O estudo que deu origem à bancada, com as decisões do autor de 30/11/2026: [../ESTUDO_CRAFT.md](../ESTUDO_CRAFT.md).

## O que o jogador faz

A aba fica no cabeçalho, depois de Builds. Em cima, o título e o item que está na bancada; embaixo, três colunas (materiais,
item, análise) e a faixa do gasto.

1. Na faixa de cima, escolhe o **tipo de item** (a classe, com o nome oficial no idioma do jogo), a **base** (também com o
   nome oficial: "Arco Fanático" com o jogo em português) e o **iLvl**. A bancada abre num arco (Bows), iLvl 82, com a base de
   nível mais alto. Trocar a base recomeça o item; trocar o iLvl vale para o item de agora, sem apagar o que já foi feito.
   Em vez de escolher, dá para **colar um item do jogo** ("Colar um item na Bancada", abaixo).
   Bases com encaixe têm o campo **Encaixes** (− e +; "Sockets" com o jogo em inglês), até o máximo da base. O botão redondo (↻,
   "Reiniciar") volta ao item normal (ou ao item colado), sem histórico e sem gasto. **Copiar item** põe o item na área de transferência, em
   texto no formato que o jogo copia, sempre em inglês: uma linha de nome no item normal e no mágico (o mágico com os
   afixos), nome e base no raro (o nome é a própria base: a bancada não sorteia nome), o nível, as runas, os implícitos da
   base (`... (implicit)`), os modificadores e, no item corrompido, `Corrupted`. A bancada não rola o implícito: o que tem
   faixa sai com ela (`+(10-15) to Strength (implicit)`). Até 08/12/2026 o normal e o mágico repetiam a base numa segunda
   linha, e os implícitos e o `Corrupted` não saíam. Na janela estreita, a frase embaixo do título some, para a bancada
   não perder altura.
2. Na coluna da esquerda, escolhe o **tipo de material** na trilha de ícones (Moedas — o nome segue o idioma do jogo —,
   Emoções, Essências, Profanar, Ligas, Fluxes, Forgemarks, Bloodmarks, Encaixes e Presságios; cada uma só nas classes
   que têm: o jewel tem Emoções e não tem Essências nem Fluxes) e o **material** na
   lista ao lado: um por linha, **já aberta** (desde 11/12/2026, a opção C do canvas "Craft — materiais com descrição e
   os perfeitos à vista"). A linha traz o ícone, o nome com o preço por unidade ao lado, **o que o material faz** numa
   frase curta e, na essência, na liga e no que se encaixa, o modificador garantido, em azul. Os níveis do mesmo material
   (Inferior, Normal, Maior, Perfeito, com os nomes do jogo) ficam numa linha só, com **um chip por nível** embaixo dela:
   a linha mostra o nível normal até o jogador clicar num chip, que pega aquele nível e troca o nome, o preço e a frase
   (o Greater e o Perfect dizem o nível mínimo dos modificadores; com ele na mão, a linha explica também o que acontece
   com o tipo que não chega a esse nível). Clicar na linha pega o nível à vista, e clicar de novo solta. O motivo de o
   material não servir vai escrito na linha (em vermelho quando ele está na mão); quando nenhuma linha serve, e pelo
   mesmo motivo, ele vai uma vez só, em cima da lista. Os ossos são uma linha cada. O presságio diz a moeda em que age
   ("Exalted Orb: só prefixos"; os de Necromancy e os dos lordes, "Profanar"; os de Crystallisation, "Essência que troca
   um modificador"). O canto da coluna conta quantos servem para o item agora ("4 de 9 servem").
   Em cima da lista fica a **pesquisa** ("Pesquisar material ou efeito…"): procura no nome do tipo, no nome do material
   (o do jogo e o em inglês) e no que ele faz, em **todos os tipos e níveis de uma vez** (decisão do mantenedor,
   11/12/2026), sem ligar para maiúscula ou acento; com duas palavras, as duas precisam aparecer ("perfect haste"). O
   resultado vem com um título por tipo, e a linha mostra o nível achado (o normal, se ele foi achado). O ×, o Esc dado
   num campo de texto e o clique num tipo da trilha saem da pesquisa; o Esc fora de um campo continua soltando o
   material. Até 11/12/2026 a frase, os níveis e o nível mínimo só apareciam depois de escolher a linha, e as frases
   eram mais longas. A coluna passou de 340 para 400 px do desenho, com a lista mais justa por dentro (cada linha já
   tem a folga dela), tirados das outras duas: a da análise ficou com 352 (eram 400) e a do item, com 472 (eram 484), o
   bastante para a frase do rodapé dele continuar numa linha só. No canvas a coluna tinha 412.
3. **Clica no item** (coluna do meio). Com material na mão, o cartão inteiro é o botão de aplicar, com a borda em cobre e o
   selo "Clique para aplicar". O cartão mostra a figura da base ao lado das propriedades, os encaixes, e os prefixos e
   sufixos com as **vagas livres à vista** ("Prefixo livre") e quantas estão ocupadas ("2 de 3"). Cada modificador leva o
   tier (T1, T2...; com o mouse em cima, a faixa de valores daquele tier) e, embaixo do texto, as **tags** dele, nas
   mesmas pílulas da pool (desde 09/12/2026). O que acabou de entrar fica aceso por um instante, com o selo **Novo**; o
   que só teve o valor rerrolado acende sem o selo. Com um material na mão que tira modificador (Annulment, Chaos,
   Perfect Essence, Alloy), cada modificador que ele **pode tirar** leva o selo "pode sair · 1 em N" (ou "vai sair",
   quando é o único), já com os presságios ativos: o lado, só o profanado com o Omen of Light, só o de menor nível com o
   Whittling (desde 10/12/2026; `craft_bench::at_risk`, a mesma regra do sorteio). É o que o jogo acende antes de o
   jogador gastar a moeda.
4. Embaixo do item fica a faixa **"Na mão"**: o material escolhido (com o preço), o × para soltar, os **presságios ativos**
   — cada um com o seu x para tirar; com um material na mão, o que é de outra moeda fica apagado, esperando a moeda dele —,
   o botão "+ Presságio", que abre a aba dos presságios para pôr mais um, e a opção **"Manter na mão"**, que deixa o
   material na mão depois de aplicar. Com muitos presságios a linha quebra para baixo. A última linha da faixa diz o resultado do último material (verde) ou o motivo de não
   ter dado (vermelho); sem resultado recente, como se usa a bancada. **Esc**, o **×** ou o **botão direito** em qualquer
   lugar da bancada soltam o material (o Esc também fecha a revelação). **Ctrl+Z** ou o botão **Desfazer** no título do item
   desfazem, até **200 passos**, e o desfazer devolve também o gasto. Esc e Ctrl+Z só valem com a aba Craft aberta e quando
   nenhum campo de texto está usando a tecla.
5. O profanado por revelar aparece no item em cobre; clicar nele abre a **revelação logo embaixo dele**, com as 3 opções
   (o lorde ou o tier de cada uma) e, com o Presságio dos Ecos Abissais entre os ativos, o botão de rerrolar as opções.
   Abrir a revelação solta o material da mão, e pegar um material (ou mudar o iLvl) fecha a revelação: as opções valem
   para o item de quando foram sorteadas. A opção cuja família o item já tem é recusada. Até 08/12/2026 a revelação
   ficava aberta com um material na mão, e um Exalted aplicado por baixo dela podia trazer a família de uma das opções:
   revelada essa opção, o item ficava com dois modificadores da mesma família.
6. A coluna da direita tem três abas. **Chances**: com um material na mão, a **estrela** marca tipos de modificador como
   alvo, e a caixa de cima diz, em destaque, a chance de acertar pelo menos um alvo por uso, quantos usos em média e a chance
   em 5, 10 e 20 usos (com barras); embaixo, os tipos que podem sair, do mais provável para o menos, com a chance no melhor
   tier e uma barrinha do tamanho da chance. **Pool**: cada tipo de modificador com a **chance** de cair na próxima adição,
   com o material e os presságios escolhidos — a mesma conta da aba Chances (ver "Chances", abaixo); clicar num tipo abre
   os tiers (tier, iLvl, peso e chance); embaixo do texto de cada tipo, as **tags** dele (as etiquetas do PoE2DB, pelo nome
   do jogo: Dano, Fogo, Ataque), cada uma numa pílula miúda (`Fs::Xxs`) com a cor dela (`TAG_*` em `theme.rs`: fogo
   vermelho, frio azul, raio amarelo, caos roxo, vida carmim, escudo de energia ciano...; as raras e o "Dano", que está em quase tudo, ficam
   discretas); há busca (no idioma
   do jogo ou em inglês, em todos os tiers do tipo, e pelo nome da tag), filtro de prefixo e sufixo e as listas de origem (abaixo). O que é
   "tipo" está em "Família e tipo", abaixo. Em cada tier aberto, um **"+"** põe aquele modificador no item **sem
   moeda** (09/12/2026, ideia do `upstream`, como no Craft of Exile): o item normal vira mágico, e o mágico vira raro
   quando o lado do modificador já está cheio; recusa, com o motivo, o item corrompido, a família que já está no item, o
   nível de item abaixo do tier e o lado sem vaga no raro. O "+" apaga quando o tipo já está no item, o item está
   corrompido ou o nível não chega. Entra no histórico ("Posto à mão") e o Desfazer o tira; não entra no gasto. **Histórico**: cada passo, do mais novo para o mais
   velho, com o material e o que ele fez no item (o que entrou, o que saiu, a raridade nova, os valores rerrolados, a runa).
7. A faixa de baixo é o **gasto**: cada material usado, com o ícone, a quantidade e o preço, e o total na moeda escolhida
   ao lado das subabas (abaixo), com o Divine de referência (ou o Exalted, quando o total já está em Divine). O nome é o
   do jogo sem "Orb", no idioma do jogo: Exaltado e Divino em português.

Material que não serve para o item agora fica apagado, com o **motivo escrito embaixo do nome**. Quando nenhum serve e o motivo
é o mesmo para todos (os encaixes cheios, por exemplo), ele aparece uma vez só, em cima da lista.

### Colar um item na Bancada (01/01/2027)

Pedido do mantenedor. No jogo, Ctrl+C com o mouse no item (Ctrl+Alt+C traz também os tiers); no Guia, o botão **Colar**, no
título da coluna do item, ou **Ctrl+V** com a Bancada aberta e nenhum campo de texto em uso. O leitor é o do Planejador
(`craft_paste::read`), com as mesmas recusas: o que não é item, o único, o não identificado, o que não é equipamento e a
classe sem dados só dão o aviso, e a bancada fica como estava.

- O item colado **toma o lugar** do que estava na bancada, com o tipo, a base e o iLvl dele na faixa de cima. O
  histórico e o gasto recomeçam (o Desfazer não volta ao item de antes). Os alvos das Chances continuam quando a classe
  é a mesma.
- O **Reiniciar volta ao item colado**, para tentar de novo a partir dele; escolher a base na lista, mesmo que seja a
  mesma, larga o item colado e começa do normal.
- A linha que não está nos dados entra com o selo "não reconhecido" no lugar do tier. Ela ocupa a vaga, e as moedas
  podem tirá-la.
- O corrompido e o espelhado entram, mas nenhuma moeda funciona neles (o aviso diz).
- O título do item se ajusta à janela (`HEAD_COUNT`, `HEAD_KEYS` e `HEAD_WORDS`, em `item_card.rs`): a contagem de ações só
  na mais larga que a padrão, e na estreita os botões ficam sem o atalho escrito e, por fim, só com o ícone; a dica diz o
  que falta.
- **Não vêm do texto:** as runas que já estão nos encaixes (eles aparecem vazios, na quantidade do item), a qualidade e
  o valor que o implícito rolou (o cartão mostra a faixa da base).

## Planejador (subaba, desde 08/12/2026)

Logo abaixo do menu, o controle **Bancada / Planejador** troca de subaba. Ao lado dele, três ícones (Divine, Exalted e
Chaos, com o nome ao passar o mouse) escolhem a **moeda dos valores** das duas subabas, desde 08/12/2026, a pedido do
mantenedor: o preço de cada material, o gasto, o custo das receitas e o do melhor caminho. As contas são sempre em
Exalted; a troca é só na tela, pelas cotações do poe.ninja (o Divine pela taxa, o Chaos pelo preço do Chaos Orb). Sem a
cotação da moeda escolhida, os valores ficam em Exalted, com aviso. A escolha vale até fechar o app (não vai para o
`config.json`), e o Exalted é o padrão. A bancada fica como está; o Planejador é uma
função a mais, com o seu próprio item (o colado), sem seletor de tipo, base e iLvl. O estudo, com as decisões do
mantenedor: [../ESTUDO_PLANEJADOR_CRAFT.md](../ESTUDO_PLANEJADOR_CRAFT.md). **Nada disto foi usado dentro do jogo**; na
tela, só pelos testes e pelo modo captura (abaixo).

**Desde 11/12/2026 a subaba abre no plano guiado**, pensado para quem chega (o canvas "Craft — Planejador para quem é
novo"; a tela em `crates/gde-ui/src/screens/craft/planner/guide.rs`). No cabeçalho, ao lado do título, a troca **Plano
guiado / Todas as receitas**: a tela completa, descrita mais abaixo, continua inteira em "Todas as receitas", e a
escolha vale até fechar o app. O plano guiado não tem conta própria: mostra as mesmas contas de outro jeito.

- **Três passos sempre à vista** (as pílulas "1 · Cole o item", "2 · Diga o que quer", "3 · Siga o plano"): o de
  agora aceso, os que já passaram com o visto, e um clique volta a um passo que já tem o que mostrar. Sem item, o
  passo é o 1; com item e sem conta, o 2; com conta feita ou rodando, o 3.
- **1 · Cole o item:** os três passos em palavras, o Ctrl+C do jogo, o botão Colar e "Veja com um anel de exemplo"
  (uma Ruby Ring branca, copiada pela bancada como o jogo copia). Embaixo, o que dá para colar, a dica do Ctrl+Alt+C e
  o que o app lê.
- **2 · Diga o que quer:** à esquerda, "Seu item" com os **lugares** de prefixo e de sufixo (o que o item tem, com um
  clique para pedir; o que foi pedido e falta; o que está livre) e a checagem. À direita, os modificadores que o item
  pode ter **por assunto** (vida e mana, resistências, atributos, defesas, crítico e velocidade, lacaios e gemas,
  dano), tirados das tags do jogo que os dados já trazem (`SUBJECTS`; até 8 por assunto, o resto pela busca), a busca
  de sempre, o **tier em palavras** ("Com que força?") e os materiais, o preço da base e o botão "Montar o plano",
  que é o Calcular.
- **3 · Siga o plano**, com a escolha "Sem arriscar o item" / "Aceito arriscar para terminar":
  - *sem arriscar* é o roteiro da receita por vaga: cada passo num cartão, com o material, **Para quê**, **Chance**
    e **Se não vier**, uma pílula ("dá certo sempre", "repete sem perder nada", "uma tentativa só", "depende de
    sorte") e um visto para marcar como feito (o passo que dá um alvo só marca o lugar dele em "Seu item"; a marca
    vale até a próxima conta). O que ficou sem caminho seguro ganha as **três saídas lado a lado**: parar, tentar de
    novo sem risco (os materiais desmarcados que destravam, com o preço e o botão "Tenho: refazer o plano", que
    marca o material e refaz a conta) ou arriscar (com os passos e os modificadores perdidos em média);
  - *arriscando* é o melhor caminho que poupa o item: o **passo de agora** em destaque, com o risco, e as saídas
    dele como botões com a chance de cada uma. O jogador clica no que saiu e vê o próximo passo; a saída que joga
    fora um item com alvo vem em vermelho. Embaixo, "o caminho inteiro".
- **Colar de novo continua o plano:** colar um item da mesma classe guarda os alvos que ele ainda pode ter (antes,
  todo Colar zerava os alvos) e, no plano guiado com conta feita, refaz a conta na hora. É o "cole de novo" depois
  de uma aposta.

**Desde 10/12/2026 o Planejador não aposta** ([../PLANO_CORRECAO_CRAFT.md](../PLANO_CORRECAO_CRAFT.md), Fases 0 e 1). Até
então as receitas, quando o Exalted errava, usavam Annulment ao acaso, que tira um modificador bom tantas vezes quanto o
ruim: de 40 a 12.000 Annulment por item nos casos medidos. O que mudou:

- **A receita "Alvo por alvo, sem apostar"** (`craft::slots`) vem primeiro quando fecha sempre. Cada alvo tem uma **fonte**: o item
  mágico (Transmutation até sair; não veio, Annulment), a essência (ou a Perfect Essence ou o Alloy), a profanação
  (escolhe entre três; não veio, Omen of Light + Annulment) e o lado que ainda não tem alvo (Exalted do lado; errou,
  desfaz). Ela só usa passo que **não pode tirar um alvo que já está no item** nem **travar a família de um alvo que
  falta** (o mesmo modificador num tier abaixo do pedido ocupa o lugar dele). Sem passo seguro, ela **para** e diz
  qual alvo ficou sem fonte e qual material desmarcado daria uma. Com o **Omen of Sinistral ou Dextral
  Crystallisation** (desde 11/12/2026; marcado de fábrica), a Perfect Essence e o Alloy tiram só do lado do presságio:
  o item mágico pode trazer antes outro alvo, que não corre risco na troca, e basta um modificador que não serve
  daquele lado. **Com os materiais de fábrica ela costuma parar com
  um alvo a menos**, porque o Omen of Light começa desmarcado (é caro; item 4 abaixo): num anel com vida e duas
  resistências, ela fecha os três alvos em 18% dos crafts e, nos outros, para com dois e aponta o Omen of Light; com
  ele marcado, fecha sempre, em 19,6 passos em média.
- **As receitas do catálogo também não apostam mais:** o passo que poderia tirar um alvo, e a base nova que jogaria
  fora um alvo, viram parada. Elas ficam na lista só para comparar.
- **A ordem:** primeiro as que chegam sempre e não perdem alvo, por passos; depois as que nem sempre chegam, da que
  chega mais para a que chega menos.
- **O melhor caminho tem dois níveis:** *Poupando o item* (na conta, cada alvo perdido pesa como 20 passos a mais,
  seja num sorteio, seja jogando o item fora) e *Mais rápido* (o de antes, que aposta). O que não arrisca nada é a
  receita.
- **O Omen of Homogenising Exaltation só existe no Standard** (não cai desde a 0.4.0): continua desmarcado, leva o
  aviso "só no Standard", a receita dele não aparece mais em "Fora da conta" e ele nunca é sugerido.

1. **Colar o item.** No jogo, Ctrl+C com o mouse no item (Ctrl+Alt+C traz os tiers); no Guia, o botão **Colar** ou
   **Ctrl+V** com a subaba aberta. Cada clique ou tecla lê a área de transferência **uma vez**, pela própria janela
   (`iced::clipboard::read`), com o Guia em foco ([../POLITICAS_GGG.md](../POLITICAS_GGG.md), item 7). O texto é lido por
   `craft_paste::read`: a classe, a base, o iLvl, a raridade, os modificadores (com o lado e o tier, quando o texto os
   traz; no Ctrl+C simples, deduzidos, com aviso) e se o item está corrompido ou espelhado. O que não é item, o único, o
   não identificado, o que não é equipamento e a classe sem dados são recusados com o motivo, sem trocar o item de antes.
   O item colado é sempre o **ponto de partida**: uma base branca começa do zero; um mágico ou raro pode continuar dali
   ou recomeçar numa base nova. O que já foi gasto nele não entra na conta. O painel encolhe numa linha (nome,
   raridade, iLvl).
2. **Os alvos.** Clicar num modificador do item o pede como alvo, no tier dele ou melhor; a busca acha os outros tipos da
   pool do item (até 8 resultados, no idioma do jogo ou em inglês, ou pelo nome da tag). Cada resultado e cada alvo
   mostram as **tags** do tipo, coloridas como na pool (as etiquetas do PoE2DB, pelo nome do jogo: "Vida", "Eletricidade"), as mesmas que o Omen
   of Homogenising Exaltation usa. Cada alvo tem o tier mínimo (T1, T2... ou qualquer),
   diz se já está no item, se está abaixo do tier ou se falta, e sai com o ×. Todos os alvos são obrigatórios; o lado
   vem dos dados. A **checagem do impossível** (`craft_plan::check`) roda a cada mudança: dois da mesma família, mais de
   3 de um lado, tier ou tipo que o iLvl não deixa, dois que só vêm de essência ou Alloy, dois que só saem por
   profanação (só cabe um profanado por item). A busca também acha os exclusivos dos lordes ("só profanação"): um deles
   pode ser alvo. Com problema, o Calcular fica apagado.
3. **O preço não decide nada; tudo vai por passos** (decisão do mantenedor de 09/12/2026). Até então havia a escolha
   **Mais barato / Menos passos**; com os preços daquele dia, o "Mais barato" caía em centenas de Chaos comum (os
   presságios que tiram a sorte custavam de 20 a 144 Divine) e o "Menos passos" sugeria Chaos com Erasure a 144 Divine
   cada. Agora as receitas e o melhor caminho procuram o **menor número de passos em média**, e o **custo fica só de
   referência**, ao lado. Um passo é cada material usado (com os presságios dele), cada base nova e cada nova sorteada
   das opções da revelação. O material sem cotação entra no custo como 0 e é marcado ("sem cotação", com o "≥"); o campo
   para digitar o preço só completa o custo mostrado. Os valores saem na moeda escolhida ao lado das subabas (acima); os
   campos de preço (base e materiais sem cotação) continuam em Exalted.
4. **Materiais na conta** (desde 09/12/2026): uma lista que abre e fecha, com o que a conta pode usar para aquele item e
   aqueles alvos (`craft_plan::plan_materials`), em grupos: as versões Greater e Perfect de cada moeda que o nível do
   item deixa; os presságios de lado do Exalted, do Annulment e do Chaos (Erasure) e o Whittling; o Omen of
   Homogenising Exaltation, só quando dois alvos dividem etiqueta; os dois Omen of Crystallisation (desde 11/12/2026,
   marcados), só quando algum alvo tem Perfect Essence ou Alloy; as essências, Perfect Essences e Alloys que servem a
   algum alvo; e, quando a profanação pode dar algum alvo, os ossos, o Necromancy, o presságio do lorde (com alvo de
   lorde) e o Abyssal Echoes. Cada um tem o ícone, o nome no idioma do jogo e o preço ao lado, só de referência (ou "sem
   cotação"). **O desmarcado fica fora das receitas e do melhor caminho** (`Plan::off`): a versão das moedas cai para a
   de baixo, o presságio não vai junto, a revelação não sorteia de novo sem o Echoes, e a receita que dependia dele vai
   para "Fora da conta" ("você desmarcou o material que ela usa"; a do Homogenising, não: desmarcada, nem aparece). As
   moedas comuns (Transmutation, Augmentation, Regal, Alchemy, Exalted, Chaos, Annulment) entram sempre e não aparecem.
   Desde 10/12/2026 a lista traz também o **Omen of Light** e o **Omen of Greater Exaltation**, e os ossos, o Necromancy
   e o Abyssal Echoes aparecem sempre que a classe tem osso (a profanação serve a qualquer alvo, não só ao exclusivo
   dela); o Homogenising leva o aviso **"só no Standard"** (`plan::STANDARD_ONLY`). **Começam desmarcados**
   (`DEFAULT_OFF`) o Omen of Homogenising Exaltation (o mantenedor o achou caro demais para entrar na conta; ele nem
   tinha cotação no poe.ninja) e os presságios que tiram a sorte do Chaos e do Annulment: Sinistral e Dextral Erasure,
   Sinistral e Dextral Annulment, Whittling e, desde 10/12/2026, o **Omen of Light**. Medido com os preços de
   09/12/2026: com eles marcados, o caminho de menos passos de um anel com vida e duas resistências levava 44 passos e
   uns 1.700 Divine (o Erasure saía a cerca de 144 Divine); sem eles, 117 passos e uns 91 Divine. O Omen of Light entrou
   pela mesma regra: no poe.ninja do Standard, em 10/12/2026, estava a cerca de 69 Divine (o Dextral Annulment a 92, o
   Whittling a 118). **Sem ele a profanação é uma tentativa só**, e a receita por vaga para com um alvo a menos e o
   aponta como o que destrava (item 7). Marcar ou desmarcar avisa que a conta ficou velha; a escolha fica até fechar o
   app.
5. **Preço da base nova**, opcional: vazio, a base não tem valor (entra como 0 e não vira "sem cotação"); com um número,
   cada base nova entra no custo por ele. Não muda o caminho, só o custo mostrado.
6. **Calcular** roda as contas **fora da interface**, uma de cada vez, com progresso e **Cancelar**; mudar um alvo, um
   preço ou um material marcado depois disso avisa que a conta ficou velha. As contas usam só as cotações que a bancada
   já tem: **nenhuma consulta nova**.
7. **Receitas** (Etapa 1, `craft::plan` e `craft::slots`): a receita **"Alvo por alvo, sem apostar"** e as do catálogo
   (Exaltar o que falta, Mágico e Regal, Essência primeiro, Essência que troca no fim, Alchemy e Chaos, **Profanação**
   e **presságio da mesma tag**; cada uma "continua" ou "recomeça") são simuladas pelo motor da bancada, de 200 a 4.000
   crafts, até a margem dos passos em média cair a 2% (ou 4 s por receita). Aberta, a receita por vaga mostra **de onde
   vem cada alvo**, o **roteiro** do ramo mais provável (cada passo com a chance por tentativa, o que fazer se errar
   e, na tentativa sem volta, a chance de travar um alvo), o que ficou **sem fonte segura** e os materiais
   desmarcados que dariam fonte a mais um alvo, com o preço de referência. Toda receita mostra também os passos de
   sorte em média, se algum craft perdeu um alvo num sorteio (a pílula "aposta") e em quantos crafts ela parou (a
   pílula "para em N% dos crafts"). Com os alvos em "qualquer tier", as versões Greater e Perfect das moedas não entram. Desde
   08/12/2026 os crafts se dividem entre os núcleos do processador (os núcleos menos um, até 8 linhas); cada craft tem
   a sua semente e entra na conta em ordem, então o resultado é o mesmo com qualquer número de núcleos (um teste
   confere). As moedas que põem modificador entram nas versões normal, Greater e Perfect que o nível do item deixa e
   que estão marcadas, e fica a de menos passos (uma versão acima só ganha poupando mais de 5% dos passos: a escolha
   roda poucas rodadas e tem ruído). A tabela mostra os **passos em média**, o "**9 em 10 terminam em até**" (passos),
   o custo médio e o "9 em 10 gastam até" (de referência) e as bases novas, da de menos passos para a de mais (no
   empate, a que gasta menos base; as incompletas depois; a falta de cotação não rebaixa). Abrir
   uma receita mostra o **passo a passo**: cada passo com o material e os presságios, **para que serve** numa frase
   (desde 11/12/2026: "Tenta um alvo que falta: põe mais um sufixo, sorteado", "Para pôr: ... Abre um sufixo
   profanado: saem três opções e você escolhe uma") e os usos por craft (abaixo de um, "1 uso a cada N crafts").
   Embaixo, as notas vêm na ordem do que o jogador precisa saber: primeiro **o que acontece** (chega sempre sem
   arriscar; chega em N de cada 100 e para no meio nos outros, com o que fazer então; ou aposta, com quantos
   modificadores se perdem), depois **quanto custa** ("metade dos crafts termina em até ... e gasta até ..."; quantos
   terminam em até 10, 20 e 50 passos, só quando a receita chega sempre), e por fim as bases, a revelação aproximada e a
   margem. Os materiais **sem cotação** vêm com um campo para digitar o preço por unidade
   (vale só no planejador, até fechar o app). Na receita de **Profanação**, o osso vai para o alvo que só sai por
   profanação (ou, sem ele, o alvo mais difícil pelas moedas): Ancient quando todas as linhas do alvo são de nível 40
   para cima, senão o Gnawed (iLvl até 64) e, acima disso, o Preserved (os marcados; o preço não entra; a essência de
   cada alvo é a marcada de linha mais fraca que ainda dá o tier pedido); com o Omen of Sinistral/Dextral Necromancy
   (quando o outro lado tem vaga), o presságio do lorde (alvo só de um lorde, em arma e bijuteria) e o Omen of Abyssal
   Echoes. Na revelação, fica a opção do alvo; sem ela, o Echoes sorteia outras três; sem ele, fica a opção que não
   ocupa a família de um alvo. A receita do **presságio da mesma tag** (Omen of Homogenising Exaltation) só entra
   quando dois alvos dividem etiqueta, e põe o presságio no Exalted quando ele aumenta a chance de sair um alvo que
   falta (pela conta das Chances). **Essência primeiro, Essência que troca no fim e Profanação ganham uma segunda
   versão "+ presságio da mesma tag"** (desde 08/12/2026, a pedido do mantenedor, para depender menos da sorte) quando um
   alvo que sai do Exalted divide etiqueta com o que pode estar no item antes dele (outro alvo, a essência ou, continuando
   o item, o que já está nele); as duas versões são simuladas e a tabela as ordena. Na versão de Essência primeiro, a
   essência vai logo no primeiro item mágico, mesmo com lixo: ela **planta a tag**, e os Exalted com o presságio só puxam
   o que divide etiqueta com ela. (Tirar o lixo do mágico antes não serve: sem modificador, ele volta a normal.) Nas
   versões com o presságio, o item raro também **tira o lixo antes do Exalted** (Annulment com o presságio do lado, só
   quando aquele lado tem só lixo) quando a chance com o presságio, sem aquele lixo, poupa mais Exalted do que o
   Annulment gasta. Medido numa simulação de 08/12/2026, com 3 alvos de vida no anel: a Essência primeiro cai de 105 para 9 passos em média
   (e o custo, de 1.900 para 150 Exalted, com os preços de teste do `craft::plan`). **Fraturar primeiro** continua em
   "Fora da conta": a regra da 1.0 já vale na bancada (a tabela de regras, abaixo), mas o Fracturing trava um
   modificador sorteado, e a receita dele não foi escrita.
8. **Melhor caminho** (Etapa 2, `craft::optimizer`), em dois níveis desde 10/12/2026, escolhidos na própria vista:
   **Poupando o item** (na conta dos passos, cada alvo que já está no item e sai, num sorteio ou na base nova que joga
   o item fora, pesa como 20 passos a mais, o `LOSS_WEIGHT`; os passos mostrados são só passos, sem o peso, e a conta
   diz também quantos alvos o caminho perde em média) e **Mais rápido** (o de menos passos, apostando o que for
   preciso). As duas contas rodam depois das receitas. Um caminho de mais de 5.000 passos em média vira "não dá"
   (`MAX_PATH`). A primeira tentativa do nível do meio proibia o passo com mais de 1 chance em 3 de tirar um alvo:
   medido em 10/12/2026, a perda somada não ficava limitada (13 alvos por craft num arco com quatro alvos) e, onde não
   havia outro jeito, a conta devolvia um caminho de mais de um milhão de passos; por isso o peso. Entraram as ações
   do **Omen of Light** (o Annulment só tira o profanado; só com ele marcado, porque começa desmarcado) e do **Omen of
   Greater Exaltation** (dois modificadores). O **Omen of Whittling** ficou de fora do melhor
   caminho: a conta não guarda o nível de cada modificador, e a aproximação tentada em 10/12/2026 (a chance de o de
   menor nível ser um que não serve, pelos níveis da pool) calculava 30 passos onde o medido dava 60; ele vale na
   receita por vaga, que olha o item de verdade. Jogar fora um item que já tem alvo conta como alvo perdido, no
   calculado e no medido. O **caminho principal**
   segue a saída mais provável entre as que avançam, e a chance de cada passo é a de o item avançar (até
   então mostrava só a melhor saída: num anel, "3,8%" numa Transmutation que avançava em 19% das vezes); o passo que
   pode tirar um alvo mostra o risco. Desde 11/12/2026 cada passo diz o objetivo ("Para pôr: ..."), a chance por uso e
   os usos em média (ou "dá certo sempre"); cada "se sair diferente" diz a situação do item e o que fazer ("Faça:
   ..."); a saída que joga fora um item com alvo vem em vermelho, com todas as letras ("Jogue o item fora e recomece
   numa base nova... O que já estava nele se perde"); e, acima de 200 passos em média, a tela avisa que o caminho é
   longo e aponta a aba Receitas. Quando a conta cai numa situação que não previu, segue a receita por vaga. O
   app acha a estratégia pela equação de Bellman sobre a

   situação simplificada do item (raridade, cada alvo ausente, bom ou fraco, quantos modificadores a mais de cada lado,
   a vaga do modificador de criação, o profanado), com Transmutation, Augmentation, Regal, Alchemy, Exalted (com ou sem
   presságio de lado e com ou sem o Homogenising), Annulment e Chaos (com ou sem presságio de lado), as essências e
   Alloys que garantem um alvo, os ossos (um sem piso e o Ancient, com ou sem Necromancy, presságio de lorde e
   Abyssal Echoes) e **base nova**, só com os materiais marcados (o sem cotação entra, com custo 0). Até 6 alvos e 40
   mil situações. A conta é em três voltas (desde 09/12/2026): primeiro os **passos**; entre as ações empatadas neles, a
   **mais simples** (um por uso, mais um por presságio, mais um pela versão Greater e dois pela Perfect: com os mesmos
   passos fica o Exalted comum); por fim, o **custo** da estratégia achada, só para mostrar. Em cada volta (desde
   08/12/2026), o
   recomeço vira um número só, o valor da base nova, acertado pela secante de cima para baixo (poucas rodadas, em vez
   de girar a conta inteira pelo recomeço); com ele fixo, as situações se dividem em blocos que só caem para a frente,
   resolvidos do item pronto para trás, o bloco de até 300 situações de forma exata e o maior por iteração de valor. Um
   teste confere o resultado contra a iteração de valor antiga. A estratégia achada roda depois na
   simulação da Etapa 1, e os números mostrados são os **medidos**, com a diferença para o calculado e, ao lado, a
   melhor receita pronta. A vista compara **continuar** com **recomeçar** pelos passos (no empate, continua: não gasta
   base), mostra os passos de cada um (e o custo embaixo) e o **caminho principal**, passo a passo, com o "**Se** ficar assim (x%)" de
   cada passo. **A revelação é aproximada**: o PoE2DB não traz os pesos dela, então as três opções são sorteadas com
   chances iguais entre as linhas possíveis (o aviso aparece na receita e no melhor caminho que profanam). No modelo do
   melhor caminho, o Homogenising só entra com o item sem modificador a mais.
9. **Abrir na bancada**: faz um craft **típico** da receita, o do meio entre 24 sorteados (pelos passos), e põe o
   resultado na bancada,
   com o histórico e o gasto, e os alvos marcados com a estrela; a subaba passa para a Bancada. Numa receita de Chaos
   para alvos difíceis, o craft típico tem mesmo dezenas ou centenas de Chaos: é a receita, não o exemplo. Quando o
   craft recomeça numa base nova, a bancada mostra só a última base (o histórico e o gasto recomeçam com ela).

Os textos seguem as duas línguas e os nomes do jogo seguem o idioma do jogo, como a bancada. Para ver sem o jogo:
`GDE_TAB=craft` com `GDE_SECTION=planner` (o plano guiado antes de colar), `planner-targets` (o passo 2, com um arco
raro colado e dois alvos), `planner-guide` (o plano sem risco) e `planner-risk` (o plano que arrisca); na tela
completa, `planner-item` (o arco colado e dois alvos), `planner-calc` (com as contas) ou `planner-best` (com o melhor
caminho à vista), com a lista "Materiais na conta" aberta. As contas começam
quando as cotações do poe.ninja chegam: use
um `GDE_SNAPSHOT_FRAME` alto (4200, cerca de 70 s, bastou em 08/12/2026). Na Bancada, `GDE_SECTION=bench-search` abre
com "exalted" na pesquisa de materiais; `bench-essences`, nas Essências com uma Perfect na mão; `bench-pool`, na aba
Pool; e `bench-chances`, com um arco raro e o Exalted na mão.

### O que o app em Electron fazia e o app em Rust não faz

- O ícone do material **não acompanha o mouse**: o material na mão aparece na faixa "Na mão", embaixo do item. A decisão do autor de
  30/11/2026 pedia o ícone grudado no mouse; a mudança é do porte para Rust.
- **Shift + clique** não existe: virou a opção "Manter na mão".
- O cartão **não treme** quando o material não serve.
- Material sem ícone embutido **não busca a imagem no site do jogo**: aparece só com o nome.
- As cotações **não ficam no disco** (o app em Electron guardava 6 h no `localStorage`, chave `gde.craft.prices.v1`) e são
  pedidas uma categoria por vez, não em paralelo. O pedido sai na primeira abertura da aba Craft e se renova a cada 30
  min (ver "Gasto e cotações").

## Regras implementadas (`crates/gde-core/src/craft/mod.rs`, função `apply`)

| Material | Regra |
| --- | --- |
| Transmutation | normal → mágico, com 1 modificador |
| Augmentation | mágico com menos de 2 modificadores → +1 |
| Regal | mágico → raro, +1 |
| Alchemy | normal **ou mágico** → raro, com 4 modificadores novos: os do mágico não ficam (PoE2DB, Orb of Alchemy: "Upgrades a Normal or Magic item to a Rare item with 4 random modifiers [...] Current modifiers are not retained"). Só o fraturado do mágico fica e conta entre os quatro. Até 22/12/2026 a bancada só aceitava o item normal |
| Chaos | raro: tira 1 (não fraturado) e põe 1 |
| Exalted | raro com vaga: +1. O item cheio é o do total da base (6 na base comum; ver "Limite de prefixos e sufixos por base") |
| Annulment | mágico ou raro: tira 1 (não fraturado). Mágico que fica sem modificador volta a normal |
| Divine | rola de novo os valores de todos os modificadores (precisa de pelo menos um) |
| Fracturing | raro com 4 ou mais modificadores **que possam ser fraturados** e nenhum fraturado: fratura 1 deles, que não sai mais. O profanado (revelado ou não) não pode ser fraturado e não conta para os 4. É a regra da 1.0 (as notas da 1.0.0 no PoE2DB), na bancada desde 11/12/2026 (`craft::fracturable`); antes bastavam 4 modificadores quaisquer, e só o não revelado ficava de fora. As notas não citam outra exceção |
| Greater / Perfect | só rolam modificadores a partir de um nível mínimo: Transmutation e Augmentation 44 / 70; Regal, Chaos e Exalted 35 / 50 (valores do PoE2DB). **O mínimo nunca tira um tipo da pool:** o tipo sem nenhum tier que chegue lá fica com o tier mais alto que o item pode ter (PoE2DB, página Minimum Modifier Level). Em item de nível abaixo do mínimo, a moeda é recusada ("o item precisa de nível 70 ou mais"). Até 08/12/2026 o tipo saía da pool inteira (na Perfect Exalted, o arco de nível 82 perdia 3 de 21 famílias, entre elas o Attack Speed; o anel, 7 de 31), e o item de nível baixo dava "pool vazia" |
| Profanar (ossos) | raro: põe **1 modificador profanado não revelado**, que ocupa uma vaga. Um profanado por item, revelado ou não. **No item cheio, o osso tira 1 modificador ao acaso** (não fraturado) e o profanado entra do lado dele (PoE2DB, Desecrated Modifiers: "If modifiers are full then a random modifier is also removed"); com o Necromancy, sai um do lado do presságio. Com a **Mark of the Abyssal Lord** no item (o modificador da Essence of the Abyss), o osso sempre tira a marca e põe o profanado no lugar dela, com ou sem vaga. O selo "pode sair" mostra quem corre o risco antes de gastar o osso. Até 22/12/2026 a bancada recusava o osso no item cheio. O osso depende da classe, pelo texto de cada um no PoE2DB: Rings, Amulets e Belts = **Collarbone**; armas **e Quivers** = **Jawbone** ("a Rare Weapon or Quiver"; até 22/12/2026 a aljava usava o Rib); o resto (armaduras, Shields, Bucklers, Foci) = **Rib**. **Gnawed** só em item de iLvl até 64; **Preserved** sem limite; **Ancient** só dá opções de nível 40 para cima na revelação |
| Revelar | clicar na linha do profanado no item abre **3 opções**, sem custo, do lado da vaga e de famílias que o item ainda não tem. Saem dos modificadores **comuns** da classe (os mesmos de um Exalted: pelo nível do item e acima do piso do osso) e dos **exclusivos** da profanação (Amanamu, Kurgal, Ulaman; todos de nível 65). O revelado continua profanado (o Omen of Light ainda o tira). Com presságio de lorde, os exclusivos dos outros dois lordes ficam de fora da revelação (poe2wiki, Omen of the Liege) |
| Altered Collarbone | só em Rings, Amulets e Belts (as classes com a fonte Otherworldly): como o Collarbone, e a revelação também oferece modificadores **Otherworldly** |
| Essências | Lesser, normal e Greater: mágico → raro, com o modificador garantido. **Perfect**: raro, tira 1 e garante o modificador; se o lado dele está cheio, tira desse lado. Só as essências que existem para a classe; o modificador garantido respeita o iLvl. **Um modificador de criação por item** (patch 0.5): essência, Perfect, corrompida e Alloy disputam a mesma vaga, e o material é recusado num item que já tem um modificador de essência ("o item já tem um modificador de essência ou de liga"). Tirado esse modificador (Annulment, Chaos), a vaga abre de novo. Até 08/12/2026 a bancada deixava empilhar |
| Essências corrompidas (Hysteria, Delirium, Horror, Insanity, the Abyss, the Breach) | agem como as Perfect |
| Alloys (Temple) | raro: tira 1 e garante o modificador do Alloy para a classe (Adaptive, Celestial, Cyclonic, Expansive, Mystic, Prismatic, Protective, Runic, Sovereign, Swift, Transcendent, The Runebinder's e The Runefather's, conforme a classe) |
| Liquid Emotions (só nos jewels) | raro: tira 1 e garante o modificador da emoção, como o Alloy, e disputa a mesma vaga de modificador de criação. A Potent Liquid Ferocity (jewels comuns) e a Contempt sorteiam entre um prefixo e um sufixo. Ver "Os jewels" |
| Flux | mágico ou raro: troca **todas** as resistências das outras famílias pela do flux — Blazing → Fire, Chilling → Cold, Crackling → Lightning, Void → Chaos —, cada uma no mesmo tier e com o valor na mesma posição da faixa, como diz o texto do jogo (PoE2DB: "Transforms all…"). A fraturada fica. O item pode sair com duas da mesma resistência, e já ter a de destino não impede; recusa só sem nada para trocar. Até 02/12/2026 trocava uma só e recusava quando o item já tinha a de destino. **Não conferido no jogo** |
| Bloodvial (liga da 1.0; desde 14/12/2026) | item de nível 65 ou mais, com pelo menos um sufixo revelado e **nenhum modificador fraturado**: troca **o sufixo que o jogador escolher** por um Bloodmark da classe, no mesmo lugar, **já fraturado**. Cada classe tem os Bloodvials do tipo dela: **Komaki** nas armas, **Eldra** nas armaduras, **Rithva** no anel e no amuleto, **Sevira** no amuleto e no cinto (escudo, foco, aljava e cetro não têm Bloodmark). O Bloodmark respeita a família, como todo modificador, e todos os que cabem têm a mesma chance. Ver "O Bloodvial", abaixo |
| Forgemarks (liga da 1.0; desde 21/12/2026) | item **sem modificador fraturado**: troca **o modificador que o jogador escolher**, de qualquer lado, por uma **marca**, e o item pode ter várias. O botão **Reforjar** troca cada marca por um modificador **fraturado** do mesmo lado, sorteado da pool do item (Greater: nível 35 ou mais; Perfect: 50 ou mais, com a exceção por tipo das moedas). As de **subir tier** (Sanguar Resin, Thread e Oil; item de nível até 35) marcam o modificador, e a reforja põe o tier de cima. Com marca à espera, só mais marcas e runas servem. Arma e aljava têm os Irons e a Resin; armadura, escudo, broquel, foco e cinto, os Hides e a Thread; anel e amuleto, os Golds e o Oil. Ver "Os Forgemarks", abaixo |
| Encaixes (runas, núcleos d'alma, ídolos) | o item tem encaixes conforme a **base** (`craft::max_sockets`). Manda o implícito da base: **"Has 3 Sockets"** dá 3 (Runemastered Spiritbone Crown, elmo FOR/INT; Kalguuran Forgehammer e as Runeforged, maças de uma mão). A bijuteria que conta o soquetável como outra peça ("gains bonuses from Socketed Items as though it was…": **Corona Amulet** = elmo, **Grasping Ring** = luvas, **Stalking Belt** = botas) tem **1**, com os soquetáveis e os efeitos dessa peça (os do `Helmets_str`, `Gloves_str` e `Boots_str`, iguais nas seis combinações de atributo). As outras bases seguem a classe: Body Armours, Bows, Crossbows, Quarterstaves, Two Hand Maces, Staves e Talismans, 2; Shields, Helmets, Gloves, Boots, Bucklers, Foci, One Hand Maces, Spears, Wands e Sceptres, 1; Rings, Amulets, Belts e Quivers, nenhum. O item nasce com o máximo, a aba Encaixes só aparece na base que tem, e trocar a base troca os dois. O material ocupa um encaixe vazio e o efeito aparece no cartão; clicar no encaixe cheio (sem material na mão) tira o que está nele. Os efeitos por classe vêm do PoE2DB. Até 08/12/2026 o número era só o da classe (as bases com 3 ficavam com 1; as três bijuterias, sem nenhum). **Não conferidos no jogo:** os encaixes das 30 classes de 02/12/2026, o "1" das três bijuterias (o PoE2DB não diz quantos) e o efeito da runa nelas. A corrupção, que pode dar um encaixe a mais, não existe na bancada |
| Presságios | **Vários ficam ativos ao mesmo tempo**, como no jogo (desde 02/12/2026; antes, um só, como no app em Electron). Cada moeda usa e gasta (entram no gasto) **só os presságios dela**; os de outra moeda continuam ativos, esperando a moeda deles (o Abyssal Echoes, por exemplo, atravessa a profanação e espera a revelação). Os efeitos se somam: Greater + Sinistral/Dextral Exaltation põe dois prefixos/sufixos; Greater + Homogenising põe dois, cada um com etiqueta que o item já tinha; Greater + Sinistral/Dextral Annulment tira dois do lado; Whittling + Erasure tira o de nível mais baixo daquele lado; Necromancy + lorde profana daquele lado e com aquele lorde. **Combinação inválida recusa a moeda** ("esta combinação de presságios não é válida") e nada é gasto: Sinistral com Dextral da mesma moeda; dois lordes; Putrefaction com Necromancy ou com lorde. **Sinistral / Dextral**: no Alchemy e no Exalted, só prefixo / só sufixo no que entra; no Chaos (Erasure) e no Annulment, no que sai. **Crystallisation** (Sinistral / Dextral, desde 11/12/2026): a Perfect Essence, a essência corrompida e o Alloy tiram só daquele lado (o texto do jogo fala das essências; as notas da 1.0 dizem que vale também com Alloys); a essência comum não tira nada e não gasta o presságio; sem modificador daquele lado a bancada recusa, e também com o lado do modificador garantido cheio e o presságio do outro lado (não conferido no jogo). **Whittling**: o Chaos tira o de menor nível (empate: sorteado entre eles). **Greater**: Exalted +2, Annulment −2 (falha se não couberem os dois). **Light**: o Annulment só tira profanado. **Homogenising**: o Exalted só põe modificador com etiqueta que o item já tinha antes da moeda; item sem etiqueta nenhuma sorteia da pool inteira. **Necromancy** Sinistral / Dextral: a profanação só em prefixo / sufixo. **Blackblooded / Liege / Sovereign** (Kurgal / Amanamu / Ulaman): pelo menos uma das opções da revelação é desse lorde, e os modificadores dos outros dois lordes não saem (sem modificador do lorde possível, só os comuns); só em armas e em Rings, Amulets e Belts. **Abyssal Echoes**: rerrola as opções da revelação uma vez (o botão aparece na revelação com ele entre os ativos; só ele é gasto). Fontes: poe2wiki (página Omen e a de cada presságio) e o simulador do Craft of Exile. **Putrefaction**: troca todos os modificadores por não revelados, até o limite de cada lado (seis na base comum, três de cada lado), e **corrompe** o item; item corrompido recusa qualquer material, mas ainda revela |

**Não conferido no jogo:** o Alchemy com Sinistral / Dextral dá 3 do lado escolhido e 1 do outro (numa base que aceita
menos de 3 daquele lado, quantos couberem, e o resto do outro); o fraturado do mágico ficar no Alchemy; a regra "1
profanado por item" vem da prática do jogo; com um modificador de criação no item, se o jogo recusa a essência ou o Alloy
(como a bancada) ou troca o modificador antigo pelo novo (a regra "um por item" é das notas da 0.5, citadas no fórum
oficial); o número de não revelados do Putrefaction; o osso dos Bucklers e dos Foci (usam o Rib, como armadura). Da
profanação: o profanado do item cheio entrar do lado do modificador que saiu; o Necromancy de um lado cheio num item que
ainda tem vaga do outro lado (a bancada recusa; o Craft of Exile tira um modificador daquele lado); o Necromancy do lado
contrário ao da Mark of the Abyssal Lord (a bancada tira a marca mesmo assim, porque o texto diz "always"); e o "of a
higher tier" do profanado que entra no lugar da marca, que a bancada não modela (a revelação é a de sempre).

### Limite de prefixos e sufixos por base

O raro tem 3 prefixos e 3 sufixos, menos nas bases cujo implícito muda isso (`craft::side_cap`, que lê "+1 Prefix
Modifier allowed" e "-2 Suffix Modifiers allowed" do implícito da base; PoE2DB, a página de cada base, 22/12/2026):

| Base | Prefixos | Sufixos |
| --- | --- | --- |
| Dusk Ring, Dusk Amulet | 4 | 2 |
| Gloam Ring, Gloam Amulet | 2 | 4 |
| Penumbra Ring, Penumbra Amulet | 5 | 1 |
| Tenebrous Ring, Tenebrous Amulet | 1 | 5 |
| Lament Amulet, Twisted Amulet | 2 | 3 |
| Portent Amulet, Distorted Amulet | 3 | 2 |
| Absent Amulet | 2 | 2 |

O limite vale em tudo o que conta vaga: o sorteio, o Exalted (o item cheio é o do total da base: 5 no Lament, 4 no
Absent), a essência, o modificador posto à mão, o Putrefaction, a profanação, o cartão do item ("2 de 4"), a leitura do
item colado e o Planejador (a checagem dos alvos, as receitas e o melhor caminho). Até 22/12/2026 toda base era 3 + 3: o
Dusk Ring recusava o quarto prefixo e aceitava o terceiro sufixo.

No Planejador, as regras de 22/12/2026 não criam aposta nova: as receitas e o melhor caminho continuam usando o Alchemy só
no item normal e o osso só num lado com vaga (com o lado do alvo cheio, tiram o lixo antes ou param). A essência comum só
entra na conta quando o modificador dela cabe no raro (na base de 1 prefixo, não cabe se o mágico já tem um). A regra da
Mark of the Abyssal Lord não entra na conta do melhor caminho: num item colado com a marca, a simulação segue a bancada e
o número calculado pode ficar um pouco diferente do medido.

O **mágico fica com 1 + 1 em toda base**: o implícito só vale no raro. É o que o Craft of Exile faz; o PoE2DB só traz o
texto do implícito, e isso **não foi conferido no jogo**. O teste `o_limite_de_cada_lado_vem_do_implicito_da_base` acusa
a base nova com limite e o texto de implícito que o código não entender.

**Sorteio** (`eligible_rows` e `pick_weighted`): entram as linhas com peso, nível ≤ iLvl, nível ≥ mínimo do material (ou o
tier mais alto do tipo, quando nenhum tier dele chega ao mínimo), família ainda fora do item e vaga no lado (mágico 1 + 1;
raro 3 + 3, ou o limite da base). A exceção do mínimo é por **tipo** ("Família e tipo", abaixo), porque o texto do PoE2DB fala em "Modifier
type"; o poe2-craftsim, simulador aberto usado na comparação de 08/12/2026, faz por família. O piso do osso Ancient (40)
continua cortando sem exceção, porque o PoE2DB não diz se ela vale para a revelação. A chance é o peso dividido pela soma dos pesos. Nos dados de hoje
os prefixos do arco somam 44755, o mesmo total que o PoE2DB e o Craft of Exile mostravam no estudo de 30/11/2026. O tier T1 é o
de maior nível do tipo de modificador.

**Família e tipo** (`craft::mod_type`, 02/12/2026). A **família** é a regra do jogo: um modificador por família no item. Mas
uma família pode ter vários **tipos**: `WeaponDamageTypePrefix` (Wands, Staves, Foci) tem o Fire, o Cold, o Lightning, o
Chaos e o Spell Physical Damage; `IncreaseSocketedGemLevel` tem o Level of all Spell, Minion, Melee e Projectile Skills
(Amulets) ou os de cada elemento (Staves, Wands); `BeltFlaskRecoveryRate` tem o Life e o Mana (Belts);
`ReducedAilmentDuration` tem Bleeding, Poison e Ignite (Body Armours) ou Shock, Chill e Freeze (Boots). O sorteio, o Flux e a
revelação continuam por família; **a pool, a busca, o tier e a estrela das chances são por tipo**. Com o Fire Damage no item,
os outros quatro tipos da família aparecem com "—" (chance 0), e só o Fire diz "no item".

- O PoE2DB não manda um campo de tipo, e o id de algumas linhas é só o endereço da página. O tipo sai do texto em inglês sem
  os números (e com "an"/"a" e o plural igualados, para "Loads an additional bolt" e "Loads 2 additional bolts" serem o
  mesmo tipo). É calculado uma vez, quando a classe abre (`class_data`).
- **O tier é contado dentro do tipo**, só com as linhas que rolam com moeda. A linha que só vem por essência ou profanação é
  encaixada entre os tiers do tipo sem empurrá-los (o +5 Spell da essência do cajado, nível 72, sai T2, e o +2 continua T4).
  Tipo que só existe por essência ou profanação conta os próprios níveis.
- Até 02/12/2026 tudo isso era por família (como no app em Electron): a pool juntava os tipos numa linha, com o texto de um
  só; a busca não achava os outros; o tier misturava os níveis (no cinto, o Mana T1 saía T3; no amuleto, o +1 Minion saía T4;
  no cajado, todos); a estrela marcava a família inteira (marcar o Fire de uma varinha somava os cinco). As listas
  Profanados (51 casos, como "+# to Strength and Dexterity" e "...and Intelligence") e Outros (34) também juntavam.

**A revelação é aproximação, não regra medida:** cada opção sai por sorteio igual entre as linhas da pool, como já era no app
em Electron. Os pesos reais da revelação não estão nos dados do PoE2DB, então a frequência dos exclusivos é uma estimativa.
Até 02/12/2026 (relato do autor) as opções saíam só dos exclusivos, e a revelação abria vazia em três casos: prefixo em
armaduras, Shields e Bucklers (não têm exclusivo de prefixo), qualquer profanado em Sceptres (a classe não tem exclusivo) e
item abaixo do nível 65. O app em Rust corrigiu isso no mesmo dia; **o app 0.6.0 em Electron continua com o defeito**.

### Os jewels (02/01/2027)

Pedido do mantenedor. No seletor, **Jewels** ("Joias" com o jogo em português) é um tipo só, e a lista de bases traz os oito:
Ruby, Emerald, Sapphire e Diamond, e os Time-Lost de cada um. Nos dados cada um é uma classe, porque o PoE2DB dá uma página
e uma pool para cada; escolher outro na lista de bases recomeça o item.

| O quê | Regra na bancada | De onde vem |
| --- | --- | --- |
| Limite | Raro com 2 prefixos e 2 sufixos; mágico com 1 e 1 (`craft::side_cap`) | Nenhuma página lida diz. A joia rara copiada do jogo que está nos testes (de antes da 1.0) tem 2 e 2. **Não conferido na 1.0** |
| Pesos | Todos iguais | O PoE2DB não publica peso nenhum para jewel (o `DropChance` é 1 em toda linha). A aba Pool avisa |
| Níveis | Toda linha é de nível 1 e de tier único: as moedas Greater e Perfect não mudam o que sai | PoE2DB |
| Moedas | As de sempre (Transmutation a Fracturing), com os presságios delas | PoE2DB |
| Osso | Só o **Preserved Cranium**. Sem lorde: o presságio de lorde é recusado | PoE2DB (o texto do Cranium) |
| Forgemark | Só a **Raw Bloodstone** ("Marca da Forja (Joias)") | PoE2DB e o site de trade |
| Não tem | Essências, Alloys, Fluxes, encaixes e Bloodmarks | PoE2DB (as páginas não trazem nenhum) |

**As Liquid Emotions** (aba Emoções; `craft::emotion_materials`, `MatTier::Emotion`): cada uma tira um modificador ao acaso de
um jewel raro e põe o dela, garantido. Os jewels comuns usam as Diluted, as normais, as Concentrated e as Potent; os Time-Lost,
as versões Ancient. Contam como o modificador de criação do item (o mesmo lugar da essência): só um por item.

- **Duas dão um prefixo ou um sufixo, sorteado** (`Material::alt`, a segunda linha): a Potent Liquid Ferocity (efeito dos
  modificadores do outro lado aumentado, só nos comuns) e a Potent Liquid Contempt, com a Ancient. A bancada sorteia metade
  para cada lado; só um guia de jogador fala em metade, e o site não publica. Quando um dos lados não cabe, sai o outro.
- **A Contempt abre uma vaga a mais do outro lado** ("+1 Suffix Modifier allowed" no prefixo e o contrário no sufixo): o raro
  fica com 2 e 3 ou 3 e 2 (`craft::item_caps`, `side_cap_with`), e o Exalted enche a quinta. Ela **entra fraturada**
  (`enters_fractured`): as notas da 1.0.0 dizem que o modificador dela passa a contar como fraturado. Por isso não sai mais,
  e o item recusa o Fracturing Orb e a Raw Bloodstone.
- **A Ferocity só é mostrada:** os valores dos outros modificadores não são recalculados.
- **Os presságios de Crystallisation não valem para as emoções:** o texto deles fala em Perfect e Corrupted Essence, e as
  notas da 1.0 só acrescentam os Alloys.

**Colar um jewel do jogo** funciona na Bancada e no Planejador. O leitor ganhou duas correções: o modificador de **duas
linhas** do Ctrl+Alt+C, que virava "não reconhecido" em **qualquer** classe (a armadura com escudo de energia, por exemplo), e
a linha sem número nenhum ("Upgrades Radius to Large") no Ctrl+C simples, que fazia o leitor descartar todos os
modificadores do jewel.

**No Planejador**, as emoções entram como fonte de alvo, menos as duas de lado sorteado (a conta supõe que o material garante
sempre a mesma linha). O jewel colado com a Contempt aceita três alvos do lado que ela abriu (`plan::check_item`); numa base
nova a conta volta a dois. Um alvo que só vem da emoção com outro do lado contrário faz a receita por vaga parar, porque não há
presságio que proteja o outro; o melhor caminho resolve, enchendo antes o lado da emoção.

**Não conferido no jogo:** nada dos jewels foi usado no jogo. Em especial: o limite de 2 e 2 na 1.0; a chance de cada lado na
Ferocity e na Contempt; se a Contempt entra num item que já tem um fraturado (a bancada deixa) e se ocupa o lugar do
modificador de criação (a bancada diz que sim); o Crystallisation com emoção; e o que a revelação do Cranium oferece.

Testes: `os_oito_jewels_abrem_com_a_base_e_os_pesos_iguais`, `o_jewel_tem_so_os_materiais_dele`,
`o_jewel_raro_enche_com_dois_e_dois`, `a_emocao_troca_um_modificador_pelo_dela`,
`a_contempt_abre_a_quinta_vaga_e_entra_fraturada` e `o_cranium_profana_e_revela_no_jewel` (`craft/mod.rs`), e os de nome com
"jewel" ou "joia" em `bench.rs`, `paste.rs`, `plan.rs`, `optimizer.rs` e na tela (`o_jewel_na_bancada`).

## Chances (`crates/gde-core/src/craft/odds.rs`)

Novo no app em Rust (02/12/2026, a pedido do autor). Usa a mesma pool e os mesmos pesos do simulador, então os dois nunca
discordam.

- **Conta exata** quando o material põe um modificador só: Transmutation, Augmentation, Regal, Exalted (com ou sem presságio
  de lado e Homogenising, sozinhos ou juntos) e Chaos (com ou sem Whittling e Erasure, sozinhos ou juntos).
- **Estimativa** quando põe mais de um (Alchemy; Exalted com Omen of Greater Exaltation, com os outros presságios da moeda
  valendo para os dois): o próprio simulador roda 4.000
  vezes com um gerador fixo. O resultado não muda de uma vez para outra, e o erro fica perto de 1 ponto. O selo "Estimativa"
  da tela fala desse sorteio, não dos pesos do PoE2DB.
- Material que não sorteia modificador (Divine, Annulment, essência, profanação...) não tem conta.
- Presságio de outra moeda não muda a conta; combinação inválida de presságios não tem conta (o painel diz por quê).
- "Usos em média" é 1 dividido pela chance, recomeçando sempre do mesmo item.
- A conta é refeita só quando a escolha muda (item, material, presságios ou alvos). A conta exata roda na própria
  interface. **O sorteio da estimativa roda fora dela** (desde 10/12/2026: travava a janela ~0,1 s por clique): o
  `refresh_odds` da tela deixa o pedido em `odds_job`, a raiz o roda em `net_task::blocking`, e enquanto isso o painel diz
  "Sorteando 4.000 vezes…". O sorteio fica guardado (`odds::Sample`, por item, material e presságios), e marcar ou
  desmarcar alvos só reconta os acertos de cada tentativa (`Sample::hit`), na hora. Resposta de uma escolha que já mudou é
  descartada. O item conta também o que está fraturado: até 08/12/2026, desfazer um Fracturing deixava as chances do Chaos
  com o item de antes.
- **A aba Pool usa a mesma conta fechada**, linha por linha (`craft_odds::row_chances`), então as duas abas dão o mesmo
  número: com o Chaos, a pool que sobra depois de tirar um (o lado do Erasure diz o que sai, não o que entra); com o
  Exalted, o lado do presságio e o Homogenising; com o Omen of Greater Exaltation, a chance do primeiro dos dois. Sem
  conta fechada (Alchemy, material que não serve agora, nenhum material), a Pool mostra a pool da raridade que o material
  dá, com o lado do presságio (no Alchemy, o do primeiro dos quatro). Até 08/12/2026 a Pool tinha conta própria: com o
  Chaos num raro cheio dava 0 em tudo (contava o item antes de o Chaos tirar um), com o Erasure só deixava entrar o lado
  do presságio, e o Homogenising não mudava nada nela.

## Gasto e cotações (`crates/gde-core/src/craft/prices.rs`; o pedido em `crates/gde-ui/src/app/mod.rs`, `craft_prices`)

- Na primeira vez que a aba Craft abre, o app pede ao poe.ninja onze categorias: Currency, Essences, Ritual
  (presságios), Abyss (ossos), Expedition (fluxes), Runes, SoulCores, Idols, desde 13/12/2026, Verisium (as ligas:
  sem ela, as 13 Alloys ficavam sem cotação) e, desde 14/12/2026, Forgemarks (a categoria "Forgemarks & Bloodmarks",
  para o preço dos Bloodvials; a Economia e a checagem de preço já a pediam) e, desde 02/01/2027, Delirium (as Liquid Emotions dos jewels). A liga é a da checagem de preço; vazia, a
  sugerida (antes, o app pede a lista de ligas ao site de trade e ao poe.ninja). O que sai na rede:
  [../PRIVACIDADE.md](../PRIVACIDADE.md).
- Os pedidos rodam fora da interface, um depois do outro. A resposta fica no cache em memória do `gde-net` (30 min),
  dividido com a checagem de preço, a aba Economia e a busca de upgrade: categoria pedida por outra tela nesse tempo não
  sai de novo para a rede. Nada vai para o disco.
- **As cotações se renovam a cada 30 min** (pedido do mantenedor, 08/12/2026; antes, a bancada ficava com as da primeira
  abertura até o app fechar). Quando elas passam de 30 min, o app pede de novo ao abrir a aba ou, com ela aberta e a
  janela à vista, sozinho (pelo pulso do app); escondido na bandeja, não pede. As velhas valem até as novas chegarem. O
  tempo é o mesmo do cache do `gde-net`, então cada renovação sai uma vez para a rede (`PRICES_MAX_AGE` em
  `crates/gde-ui/src/screens/craft/mod.rs`; teste `as_cotacoes_se_renovam_depois_de_30_min`).
- Preço em Exalted = preço em Divine × a taxa da categoria. A procura é pelo nome em inglês, sem diferença de maiúscula. O
  gasto soma o que tem preço e conta os usos sem cotação ("N sem cotação").
- Sem rede, a tela diz "sem cotação" (ou fica com as cotações que já tinha), e o app pede de novo na próxima abertura
  da aba ou, com ela aberta, a cada 5 min.
- Num pedido de 02/12/2026, o Greater Orb of Transmutation não tinha cotação no poe.ninja.

## De onde vem cada modificador (aba Pool)

Abas: **Base** (a pool das moedas, com a chance), **Profanados** (os tipos que só saem por profanação, com o lorde:
Amanamu, Kurgal, Ulaman), **Essências** (cada essência e o que cada nível dela garante nesta classe), **Emoções** (só no jewel: o que cada Liquid
Emotion garante, com as duas linhas da que sorteia o lado), **Ligas** (as Alloys
do Templo, só nas classes que têm: lado, iLvl e o modificador garantido) e **Outros** (abaixo).

No cartão do item, o modificador de essência leva o selo "Essência"; o profanado, o nome do lorde (ou "Profanado"); o
fraturado tem ◆ antes do tier. Todos mostram o tier (T1, T2...).

## O Bloodvial

Os Bloodvials são materiais da liga da 1.0 do jogo. Desde 14/12/2026 eles ficam na aba **Bloodmarks** dos materiais, nas
46 classes que têm Bloodmark (`craft::bloodvial_materials`); o amuleto tem dois (Rithva e Sevira), cada um com os
Bloodmarks dele, e duas habilidades saem dos dois. Eram 40 até 26/12/2026: a 1.0.1 do jogo deu Bloodmarks do
Bloodvial of Eldra aos três escudos, ao broquel e ao foco, e o PoE2DB passou a listar os do cetro (do de Komaki). Só a
aljava não tem.

**Como se usa.** Com o Bloodvial na mão, cada sufixo que pode sair vira um botão no cartão do item, com o selo "trocar
este": o clique troca aquele sufixo (`Message::ApplyOn`, `Bench::apply_on`, `craft::apply_on`). Com um sufixo só, o
clique no item já vale por ele; com mais de um, o clique no item só avisa "Clique no sufixo que vai sair". O Bloodmark
entra no lugar do sufixo, com o selo **Bloodforged** e o ◆ de fraturado, e a aba Chances mostra a chance de cada um
(conta fechada).

**A regra, e de onde ela vem** (PoE2DB, páginas Bloodmarks e Forgemarks, e as notas da 1.0.0, lidas em 14/12/2026):

- "Applies a Bloodmark in place of a suffix modifier of your choice": é o jogador quem escolhe o sufixo. Não serve o
  fraturado nem o profanado por revelar.
- "Bloodmarks behave identically to Forgemarks, but transform into exclusive Bloodforged Modifiers when the item is
  Reforged. An item may only have a single Bloodmark." Os Forgemarks viram modificadores **fraturados** e não entram em
  item que já tem um fraturado; o site de trade lista os modificadores de Bloodmark também entre os fraturados. Por isso
  o Bloodmark entra fraturado, e o item com um fraturado recusa o Bloodvial.
- Todos os Bloodmarks são sufixos de nível 65: abaixo disso o item é recusado ("o item precisa de nível 65 ou mais").

**O que a bancada simplifica.** No jogo são dois passos: o Bloodvial marca o sufixo, e a reforja do item (na Forgemaster's
Bench) troca a marca pelo modificador. A bancada faz os dois de uma vez, porque não se sabe o que as outras moedas fazem
com um item marcado e ainda não reforjado. Os pesos não são públicos (o PoE2DB lista todos com peso 1): todo Bloodmark
que cabe tem a mesma chance.

**Em inglês, por enquanto.** O Bloodvial, o Bloodmark e os modificadores deles aparecem em inglês também com o jogo em
português (decisão do mantenedor de 14/12/2026), e o `names-pt.json` não tem o nome dos Bloodvials. Desde 16/12/2026 a
calculadora em português do PoE2DB já traz a lista ("Marcas de Sangue", "+1 ao nível de todas as habilidades de vento"),
e o importador a deixa em inglês de propósito (`FONTES_EM_INGLES`, em `crates/gde-importar/src/craft.rs`): para tê-los
em português, é esvaziar essa lista e reimportar. As armadilhas já estavam em português antes da regra e ficaram assim.

**Fora:** o Planejador não usa Bloodvials; e o item **colado do jogo** que já tem um entra com essa linha como modificador desconhecido (ocupa a vaga e continua fraturado, mas a bancada não sabe que é um
Bloodmark). Os Forgemarks, que marcam um modificador para virar um fraturado comum, têm aba própria desde 21/12/2026
("Os Forgemarks", abaixo); o Bloodvial continua de um passo só.

**Não conferido no jogo:** se o Bloodvial serve em item mágico (a bancada aceita qualquer item com sufixo), se o sufixo
de essência ou o profanado revelado podem ser marcados (a bancada aceita), se a família vale para o Bloodmark como para
os outros modificadores, e o que acontece com a marca entre o Bloodvial e a reforja.

**Os dados.** Cada linha da fonte `bloodmark` dos arquivos de classe tem o campo `vials`, com o dono do Bloodvial que a
dá (`komaki`, `eldra`, `rithva`, `sevira`). O importador o tira da marca do conquistador que a página põe na linha
(`conquerors_karui_mod`, `..._ezomyte_mod`, `..._maraketh_mod`, `..._vampire_mod`, no campo `fossil_no`), pelo `Type` de
cada Bloodvial no PoE2DB (`ConquerorsReforgeKarui` é o de Komaki, e assim por diante): `donos_do_bloodmark`, em
`gde-importar/src/craft.rs`.

## Os Forgemarks

Os Forgemarks são materiais da liga da 1.0 do jogo, como os Bloodvials. Desde 21/12/2026 eles ficam na aba **Forgemarks**
dos materiais ("Marcas da Forja" com o jogo em português), em todas as classes da bancada, com as moedas do lugar da peça
(`craft::forgemark_materials`, `craft::mark_fit`):

| Lugar | Marca (normal, Greater, Perfect) | Subir tier |
| --- | --- | --- |
| Arma e aljava | Crimson Iron, Sanguine Iron, Sovereign Iron | Sanguar Resin |
| Armadura, escudo, broquel, foco e cinto | Scarlet Hide, Incurable Hide, Undying Hide | Sanguar Thread |
| Anel e amuleto | Vermilion Gold, Auric Gold, Eternal Gold | Sanguar Oil |
| Jewel (desde 02/01/2027) | Raw Bloodstone (só a normal) | — |

Na lista, as três marcas são uma linha com os chips de
nível, e a de subir tier é outra.

**Como se usa.** Com a moeda na mão, cada modificador que pode receber a marca vira um botão no cartão, dos dois lados,
com o selo "trocar este" ("subir este" na de subir tier). Com um só, o clique no item vale por ele; com mais de um, o
clique no item avisa "Clique no modificador que vai dar lugar à marca". A marca toma o lugar do modificador, com o texto
oficial do jogo ("Greater Forgemark (Weapons)", "Marca da Forja Maior (Armas)", do site de trade, `explicit.forgemarked`)
e o selo "à espera da reforja"; a de subir tier fica no próprio modificador, com o selo "sobe 1 tier na reforja". Com
marca no item, o cartão ganha a faixa **Reforjar** (`Message::Reforge`, `Bench::reforge`, `craft::reforge`), que resolve
todas as marcas de uma vez e vai para o histórico como "Reforja", sem entrar no gasto. A aba Chances mostra o que a
reforja pode pôr (conta fechada, cada modificador marcável com a mesma parte); a de subir tier não tem conta. O
Desfazer volta a marca e a reforja, um passo de cada vez.

**A regra, e de onde ela vem** (PoE2DB, páginas Forgemarks e de cada moeda, e as notas da 1.0.0, lidas em 21/12/2026):

- "Applies a Forgemark in place of a modifier of your choice": é o jogador quem escolhe, de qualquer lado. Não serve o
  fraturado, o profanado por revelar nem o que já tem marca.
- "When an item is Reforged, Forgemarks are transformed into random Fractured modifiers": a marca vira um fraturado da
  pool comum do item. A Greater só dá modificador de nível 35 ou mais, e a Perfect, 50 ou mais, com a mesma exceção das
  moedas Greater e Perfect (o tipo sem tier que chegue lá fica com o tier mais alto que o item pode ter).
- "There is no limit to the number of Forgemarks an item can have, but items with a Fractured modifier cannot be
  Forgemarked": várias marcas no mesmo item, e o item com fraturado recusa a moeda.
- As de subir tier ("Apply an Upgrading Forgemark to a modifier"): na reforja, o modificador marcado sobe 1 tier. Só
  servem em item de nível até 35 ("o item precisa de nível 35 ou menos").

**O que a bancada supõe** (o PoE2DB não diz): o fraturado sai do mesmo lado do modificador que a marca tirou; o
modificador que subiu de tier não fica fraturado e vai para o tier de cima do mesmo tipo, com valores novos, mesmo que o
nível do item não chegue a ele; com marca à espera, as outras moedas são recusadas (só mais marcas e as runas servem),
porque não se sabe o que fazem com ela; a reforja não custa nada; escudo, broquel e foco contam como armadura. Os pesos
são os da pool comum.

**Os nomes.** Desde 21/12/2026 o `names-pt.json` tem os nomes em português dos Irons, Hides e Golds e da Raw Bloodstone,
pareados pelo id com o site de trade em português ("Ferro Carmesim", "Couro Escarlate", "Ouro Cinábrio"). As Sanguar
Resin, Thread e Oil ficaram em inglês até 26/12/2026, quando o site em português trocou o nome antigo (Cobre, Couro e
Prata Carmesim) por Resina, Segmento e Óleo Sanguar, e o importador parou de deixá-las de fora. O preço
vem da categoria Forgemarks do poe.ninja, que a bancada já pedia.

**Fora:** o Planejador não usa Forgemarks (as contas param com marca à espera); o item **colado do jogo** com uma marca
entra com a linha como modificador desconhecido.

**Não conferido no jogo:** tudo o que está em "O que a bancada supõe", se a marca serve em item mágico e no modificador
de essência, se a família vale para o fraturado que a reforja põe, e o custo da reforja.

## Outras fontes (aba Outros)

Lista, com uma explicação, as fontes que o PoE2DB mostra para a classe e que o importador traz: as influências da liga
(**Medved's Tending** = Soul, **Thrud's Might** = Destruction, **Uhtred's Sidereus** = Chronomancy, **Kolr's Hunt** = Marksman,
**Katla's Gloom** = Decay, **Vorana's Carnage** = Berserking), **Otherworldly**, **The Genesis Tree** (Minion e Caster),
**Corrupted** (implícitos da Vaal Orb), **Orb of Sacrifice** (implícitos aprimorados; desde 26/12/2026 o PoE2DB dá o
título pelo lugar da peça, com o nome do item de cada um: Yaomac's Orb of Sacrifice em arma, aljava e cetro, Kopec's em
armadura, Kamasa's em bijuteria, e só "Orb of Sacrifice", sem português, nos três escudos, no broquel e no foco) e,
desde 13/12/2026, **Bloodmarks**
(o sufixo que um Bloodvial põe no lugar de outro, à escolha do jogador: Eldra em armadura, escudo, broquel e foco,
Komaki em arma e cetro, Rithva em amuleto ou anel, Sevira em amuleto ou cinto; 187 linhas em 46 classes, em inglês por
decisão de 14/12/2026). Elas só aparecem listadas: não se
aplicam no simulador, **menos os Bloodmarks**, que desde 14/12/2026 entram pelo Bloodvial (ver "O Bloodvial"). O que se
aplica: a pool Base (moedas), Profanados, Essências, Alloys, Flux, Bloodmarks, Encaixes e os Otherworldly
(pelo Altered Collarbone). Os efeitos **Bonded** das runas não são importados. O que cada influência e a Árvore fazem **na
prática** não foi conferido no jogo.

## Nomes e idiomas

- Nomes do jogo e textos dos modificadores seguem o **idioma do jogo**; o resto da tela, o idioma do app
  ([../REGRAS.md](../REGRAS.md), seção 4).
- **Classe:** o nome oficial do `assets/data/names-pt.json` (seção `classes`), com os atributos encurtados das palavras
  oficiais: STR/DEX/INT em inglês, FOR/DES/INT em português (`craft::class_label`). Exemplo: "Body Armours (STR/DEX)" e
  "Peitorais (FOR/DES)". Decisão de 02/12/2026: antes a tela dizia "Armaduras de corpo (FOR)", que não é o nome do jogo.
- **Base, propriedades, implícitos e modificadores:** os próprios dados trazem inglês e português (páginas `/us/` e `/br/` do
  PoE2DB). Sem português, fica o inglês. Hoje todas as linhas de modificador dos dados têm o texto em português.
- **Materiais e presságios:** pelo `names-pt.json` (`GameView::game_name`). As ligas que ele não tem (Protective Alloy,
  The Runebinder's Alloy) usam o nome em português que vem nos próprios dados do Craft ("Liga Protetora", "A Liga do Fundidor
  de Runas"). O nível escrito ("Greater", "Maior") sai da diferença entre o nome do material e o do tipo, já no idioma do
  jogo. Fluxes e ossos não têm nome em português nos dados: ficam em inglês. Os Bloodvials e os Bloodmarks também, por
  decisão de 14/12/2026 (ver "O Bloodvial").
- **Base:** os dados do Craft trazem o nome em português igual ao inglês quando o PoE2DB não tinha a tradução na hora da
  importação ("Fanatic Bow"); a tela usa o `names-pt.json` (seção `bases`), que tem o oficial ("Arco Fanático"). As
  propriedades da base ("Physical Damage", "Requires") continuam em inglês, porque os dados não têm a versão em português.
- **Termos do jogo nos textos da tela** vão marcados no dicionário: a aba Currencies é `{game:Currencies}` ("Moedas" com o
  jogo em português), a dos presságios é `{game:Omen}s`, e a das ligas é `{game:Alloys}` ("Ligas" com o jogo em português: o
  plural da palavra oficial de "Liga Soberana" e "Liga Protetora"; o nome da categoria no jogo não foi conferido).
- Os textos da bancada estão em `assets/i18n/pt-BR.lang` e `en.lang`, e os escritos à mão no porte em
  `assets/i18n/app/ferramentas.*.lang` e `assets/i18n/app/pt-BR.lang` / `en.lang`.

## Ícones e figuras

- Os ícones dos materiais ficam **dentro do executável** (decisão do autor, 02/12/2026), achados pelo
  `assets/data/icons.json` (nome em inglês, minúsculo → arquivo), em três pastas: `assets/icons/ninja/` (576 arquivos, do
  poe.ninja), `assets/icons/misc/` (as 3 alloys que o poe.ninja não lista, do PoE2DB) e, desde 04/12/2026,
  `assets/icons/poe2db/` (1.346 figuras do PoE2DB, a maior parte de itens fora do Craft; para a bancada, trouxeram os
  materiais que o poe.ninja não lista, como os quatro presságios e os níveis de essência que faltavam). O `build.rs` do
  `gde-ui` embute tudo de `assets/icons/`. Nada é pedido à internet por eles.
- A procura (`craft_bench::icon_path`): o nome do material; depois o tipo sem Lesser/Greater/Perfect; no botão do grupo, o
  nível normal primeiro e depois os outros. Alloy sem ícone próprio usa o da Sovereign Alloy.
- Sem ícone, o material aparece só com o nome (no encaixe, a primeira letra). Em 08/12/2026, em todas as bases das 43
  classes, só a **Tempered Rune** (nos três níveis) ficava sem ícone, e a Lesser Charging Rune usava o da Charging Rune.
  Todos os presságios têm ícone. Até 04/12/2026 faltavam vários níveis das essências, os soquetáveis "Legacy of…", alguns
  ídolos, runas e núcleos d'alma e quatro presságios.
- Refazer os ícones: `cargo run -p gde-importar -- icones` (pede ao poe.ninja e só acrescenta) e `cargo run -p
  gde-importar -- figuras` (a lista de itens do site de trade, com a figura do PoE2DB para o que ainda não tem; também só
  acrescenta).
- As **figuras das bases** (no cartão do item, no máximo 128 × 152, sem aumentar as pequenas; a pedido do autor, 02/12/2026)
  ficam em `assets/icons/bases/`: 568 WebP, as de todas as 55 classes (as 8 dos jewels, de 02/01/2027), do
  `cdn.poe2db.tw`, baixadas pelo importador do Craft.

## Dados (`assets/data/craft/`)

- 55 arquivos `<Slug>.json`, um por página de classe do PoE2DB, e o `index.json` (5,6 MB no total). Entram no executável por
  `include_str!` (a lista `CLASSES` de `crates/gde-core/src/craft/mod.rs`); o JSON de uma classe só é lido quando ela abre
  (`craft::class_data`).
- Cada arquivo traz as bases (nome em inglês e português, figura, propriedades, requisitos, implícitos), os modificadores tier
  a tier (família, lado, nível, peso, etiquetas, texto em inglês e português com as faixas), as essências, os alloys, as
  emoções (nos jewels), os profanados (com o lorde), os soquetáveis e as outras fontes. O `index.json` traz também o nome de cada etiqueta
  (`tags`: `lightning` = Lightning / Eletricidade, como as páginas do PoE2DB mostram), que a pool e o Planejador mostram
  (`craft::tag_name`); um teste cobra que toda etiqueta dos dados tenha nome nos dois idiomas.
- As classes: Bows, Rings, Amulets, Belts; Body Armours, Helmets, Gloves e Boots, cada uma nas seis combinações de atributo;
  Shields (STR, STR/DEX, STR/INT); Bucklers, Foci, Quivers; Wands, Staves, Sceptres, One Hand Maces, Two Hand Maces,
  Quarterstaves, Crossbows, Spears e Talismans. Do app em Electron vieram 13: Bows, Rings, Amulets, Belts, as seis Body
  Armours e os três Shields. As outras 30 entraram em 02/12/2026, a pedido do autor.
- Os dados não guardam a versão do patch: o `index.json` só tem a fonte e a data da importação. As regras são as do patch
  0.5.x.

### Refazer os dados: `cargo run -p gde-importar -- craft`

O comando `craft` do `gde-importar` (`crates/gde-importar/src/craft.rs`), como os outros dados do app
([../ARQUITETURA.md](../ARQUITETURA.md), "Dados"). Até 11/12/2026 era o `scripts/importar-craft-poe2db.py`, em Python.

```bash
cargo run -p gde-importar -- craft                      # todas as classes da lista
cargo run -p gde-importar -- craft Gloves_str Bows      # só algumas
cargo run -p gde-importar -- craft --so-indice          # só refaz o index.json
cargo run -p gde-importar -- craft --so-bases Targes    # só troca as bases da classe; os modificadores ficam
cargo run -p gde-importar -- craft --sem-imagens        # sem baixar as figuras das bases
cargo run -p gde-importar -- craft --cache <pasta>      # onde guardar as páginas baixadas
cargo run -p gde-importar -- craft --saida <pasta>      # grava numa pasta de teste, não em assets/
```

O que ele faz:

1. Para cada classe da lista `CLASSES` do `craft.rs`, pede `poe2db.tw/us/<Slug>` e `poe2db.tw/br/<Slug>` (até o fim de 2026 era
   `/pt/`, que em 02/01/2027 respondia 404), com 1,5 s de pausa
   antes de cada pedido. As páginas ficam na pasta de `--cache` (sem ela, numa pasta temporária do sistema; nunca dentro
   do projeto) e não são pedidas de novo: para pedir de novo depois de um patch, apagar a pasta ou dar outra.
2. Lê de cada página o JSON embutido `new ModsView({...})` (modificadores tier a tier, essências, profanados, soquetáveis e
   outras fontes) e a lista de bases, no HTML. Junta inglês e português pela posição, conferindo família e nível; a linha
   que não confere procura o par pela chave (família, lado, nível e os números do texto) entre as linhas em português
   que sobraram, e só sem par fica sem português (em 13/12/2026 a página em português tinha linhas a mais em cada
   classe, e só pela posição 248 modificadores perdiam a tradução). A linha que a página em português manda **em
   inglês** (ou sem texto) fica com o português do arquivo de antes, se o inglês é o mesmo (`portugues_de_antes`, desde
   26/12/2026: depois da 1.0.1 do jogo, 24 linhas que já estavam traduzidas voltariam ao inglês, como a "Surpassing
   chance to Pierce a target" dos arcos e o implícito de dois bordões); o resumo da classe diz quantas. A fonte que a
   página em português não tem fica com
   o título em inglês, e a linha que a página em inglês manda sem texto fica com o texto em inglês do arquivo de antes
   (o resumo da classe diz quantas). Acha as bases das maças (`OneHandMacesItem`), que o script em Node do app antigo não
   achava.
3. Grava `assets/data/craft/<Slug>.json` e refaz o `index.json` com as classes que têm arquivo e o nome de cada tag
   (`tags`: o texto do `<span data-tag="...">` da página em inglês e da em português; os nomes que já estavam ficam quando
   a importação é de uma classe só).
4. Baixa para `assets/icons/bases/` a figura de base que ainda não existe: só do `cdn.poe2db.tw` e só se for WebP de verdade.
   Falha vira aviso.
5. Uma classe que falha (página que não existe, sem bases ou sem modificadores) não para as outras: aparece como
   `ERRO <Slug>: ...`, o arquivo que já existia fica como estava e continua no índice, e o comando sai com erro no fim.
6. No resumo de cada classe, diz quantos ids vieram do `Code` e quantos foram montados, e aponta as listas do `ModsView`
   que têm linhas e o importador não lê (em 11/12/2026, a `bonded`).
   Os soquetáveis (runas, núcleos d'alma, ídolos) vinham numa lista só, `socketable`; desde 22/12/2026 o PoE2DB manda
   uma por tipo (`Rune`, `SoulCore`, `UniqueRune`, `Idol`, `AbyssalEye`, `CongealedMist`). O importador lê toda lista
   cujas linhas dizem `"type":"socketable"`, na ordem da página, e pareia o português lista a lista.
7. A base que a página marca como fora do jogo (`[DNT-UNUSED] Unused Staff`) não entra. A base que a página em
   português manda sem o implícito fica com o implícito em português do arquivo de antes, se o nome e o implícito em
   inglês são os mesmos (em 14/12/2026 a página em português não listava a habilidade que a base concede, e o "Concede
   Habilidade: Erguer Escudo" dos escudos se perderia); se o inglês mudou, fica vazio e o app mostra o inglês.
8. Com `--so-bases`, só as bases do arquivo que já existe são trocadas, e as figuras que faltam, baixadas: os
   modificadores e o resto ficam como estavam. É para a classe cuja calculadora o site ainda não tem inteira. Em
   14/12/2026 eram os três escudos: a calculadora de Tower Shields e a de Targes traziam a mesma lista, sem os
   modificadores de armadura e de atributo e sem peso, e a de Crest Shields estava vazia; as bases das três páginas já
   eram as da 1.0.
9. Desde 26/12/2026 os três escudos nem precisam do `--so-bases`: a classe que está em `MODIFICADORES_DE_ANTES`
   (`craft.rs`) pega da página **tudo menos os modificadores** (as bases, as runas, as essências, os Bloodmarks, as
   linhas do Orb of Sacrifice), e os modificadores ficam os do arquivo de antes. O resumo avisa e diz quantos tiers e
   famílias a página tem contra os que ficaram (em 26/12/2026, 86 ou 87 tiers de 16 famílias na página, contra 123 a
   134 tiers de 20 a 22 famílias no app). Quando a calculadora de uma delas estiver inteira, é tirar a classe da lista
   e importar.

O formato do arquivo é o do script em Python, campo a campo e na mesma ordem (ele já era o porte do importador em Node do
app antigo, `git show 5968c5e:scripts/import-poe2db-craft.mjs`; as 13 classes que vieram de lá ainda têm o `lord` antes do
`name` nos profanados, o que para o motor dá no mesmo). Só o **`id` de cada linha** mudou em 11/12/2026, porque o PoE2DB
passou a mandar ofuscado o `hover` de onde ele saía (`?s=LZ4...`); o importador não tenta decodificá-lo. Os arquivos
importados antes dessa data ainda trazem o id antigo (`Dexterity1`). A regra de agora:

- a linha que traz `Code` usa o `Code`: `Strength2`. Até 21/12/2026 eram as das essências e das ligas e as de algumas
  fontes; em 22/12/2026 o `Code` sumiu das páginas, e na próxima importação de cada classe essas linhas passam ao id
  montado (`Essence:Strength:2:11`). O id só serve dentro do arquivo da classe (o app não o grava na config), então a
  troca não muda nada para quem usa; o português que a essência pega de outra classe (`PortuguesDasOutras`) é achado
  pelo nome do material e pelo texto em inglês, não pelo id;
- as outras ganham um id montado, `<lista>:<família>:<gen>:<nível>`: a `<lista>` não aparece nos modificadores normais e é
  `Essence`, `Desecrated` ou o id da fonte (`corrupted`, `sacrifice`...) nas outras listas; a `<família>` é a primeira da
  linha (`x` se não houver); o `<gen>` é o lado que a página dá (1 prefixo, 2 sufixo); o `<nível>` é o nível de item que
  a linha pede. Ex.: `Intelligence:2:1`, `Essence:SpellSkillLevel:1:72`, `corrupted:IncreasedMana:5:1`;
- o id é único no arquivo inteiro da classe: quando repete (dois modificadores da mesma família, do mesmo lado e do mesmo
  nível), o segundo ganha `#2`, o terceiro `#3`, na ordem da página.

**O peso provisório** (`crates/gde-importar/src/pesos.rs`, desde 11/12/2026). O peso de um modificador não vem nos
arquivos do jogo: eles só dizem se o modificador pode sair em cada etiqueta de item. O PoE2DB publica o peso de verdade
dos modificadores que já conhece (em texto, `"DropChance":"1000"`) e, para os que chegam num patch, só o "pode sair"
(em número, `"DropChance":1`). Na 1.0 do jogo vieram assim o "more Spell Damage" da varinha, o nível de feitiço como
prefixo, o crítico "increased" das armas e as classes novas inteiras: 799 dos 6.922 tiers (642 desde 21/12/2026, quando
o site publicou o peso dos 157 das adagas). Gravados com peso 1, o Craft
diria que quase nunca saem. O importador, só nas linhas de peso provisório dos modificadores normais:

1. **Tira a linha que não é da classe.** A página lista também o modificador que só "pode sair" pela etiqueta `default`:
   três tiers de Flammability Magnitude, Freeze Buildup e chance to Shock, sufixos de varinha e de cajado, apareciam em
   bota, anel, arco e nas outras 39 classes. A linha fica se alguma etiqueta dela é da classe (a tabela está no
   `pesos.rs`, por `kind`); com uma etiqueta desconhecida, fica.
2. **Estima o peso** pelos dados de antes (os arquivos de `assets/data/craft/` na hora, ou os da pasta de `--pesos-de`):
   o mesmo modificador no mesmo nível ou no nível mais perto, na mesma classe; a mesma família no mesmo nível (o
   modificador trocado no lugar, como o crítico das armas); o mesmo em outras classes (o que as espadas têm igual às
   maças); e, para a família que não existia, o peso típico dos modificadores daquele nível. A linha sai com
   `"est":true`, e o resumo da importação conta quantas foram por cada caminho.

Quando o PoE2DB publicar o peso de verdade, a importação seguinte grava esse e a marca some. A estimativa **não foi
conferida com o jogo**: serve para comparar tiers e não deixar a chance em zero, não como número exato. O motor ainda
não usa a marca `est` (a tela não avisa que a chance é estimada).

### Acrescentar uma classe

1. Achar o slug da página da classe no PoE2DB (`poe2db.tw/us/<Slug>`) e pô-lo em `CLASSES` do `craft.rs`, com `group` (decide o
   osso: `jewellery` = Collarbone, `weapon` = Jawbone, o resto = Rib; a aljava, pelo `kind`, também usa o Jawbone),
   `kind` (decide os encaixes) e `attr` quando a página é por atributo.
2. Rodar o comando só com ela: `cargo run -p gde-importar -- craft <Slug>`.
3. Pôr a linha da classe em `CLASSES` de `crates/gde-core/src/craft/mod.rs` (o `include_str!`).
4. Se o `kind` é novo, acrescentá-lo em `max_sockets` (`gde-core/src/craft/mod.rs`); sem isso, a classe fica sem encaixe.
5. Conferir se o nome da classe está na seção `classes` do `assets/data/names-pt.json` (o `gde-importar nomes` refaz essa
   seção pelo PoE2DB). A tela não usa chave de dicionário por classe (as `craft.class.*` que sobravam saíram em
   02/12/2026). O "Copiar item" tira o nome da classe do slug (`craft::class_name_en`: `Body_Armours_str` → `Body Armours`).
6. Rodar `cargo test --workspace`. O que cobra a classe nova:

| Teste | Onde | O que cobra |
| --- | --- | --- |
| `todas_as_classes_abrem` | `gde-core/src/craft/mod.rs` | O `index.json` e a lista embutida têm as mesmas classes; cada uma abre, tem base, prefixo e sufixo e aceita uma Transmutation |
| `toda_etiqueta_tem_nome` | `gde-core/src/craft/mod.rs` | Toda etiqueta dos 55 arquivos tem nome em inglês e em português no `index.json` (Lightning = Eletricidade); o texto das tags e a busca por tag |
| `os_arquivos_de_craft_abrem` | `gde-core/src/craft/mod.rs` | O número de classes (hoje 55): mudar junto |
| `rotulo_da_classe_e_o_nome_do_jogo` | `gde-core/src/craft/mod.rs` | **Os dois idiomas do jogo:** toda classe tem nome oficial em português no `names-pt.json`, e o rótulo começa pelo nome oficial em inglês e em português |
| `toda_classe_revela_prefixo_e_sufixo` | `gde-core/src/craft/mod.rs` | A revelação dá 3 opções de famílias diferentes nos dois lados |
| `um_modificador_de_criacao_por_item` | `gde-core/src/craft/mod.rs` | Com um modificador de essência no arco, outra Perfect e um Alloy são recusados; sem ele, os dois servem |
| `o_nivel_minimo_nao_tira_o_tipo_da_pool` · `moeda_com_nivel_minimo_recusa_item_de_nivel_baixo` | `gde-core/src/craft/mod.rs` | Com os mínimos 35, 44, 50 e 70, no arco e no anel, a pool tem os mesmos tipos que sem mínimo, e abaixo do mínimo só o tier mais alto do tipo (o Attack Speed do arco fica na Perfect Exalted, no nível 37); a Perfect Transmutation recusa item de nível 69 e serve no 70, e o osso Ancient não é recusado |
| `os_soquetes_seguem_a_base` · `os_soquetes_trocam_com_a_base` | `gde-core/src/craft/mod.rs` · `craft/bench.rs` | As bases com "Has 3 Sockets" têm 3; Corona Amulet, Grasping Ring e Stalking Belt têm 1, com os soquetáveis do elmo, das luvas e das botas; as outras bases seguem a classe; trocar a base troca os encaixes e a aba |
| `toda_aba_moeda_e_fluxo_tem_icone` | `gde-core/src/craft/bench.rs` | Toda aba de material da classe tem ícone, e os quatro Bloodvials também |
| `cada_classe_tem_os_bloodvials_do_tipo_dela` · `no_amuleto_cada_bloodvial_da_os_bloodmarks_dele` · `todo_bloodvial_serve_na_classe_dele` | `gde-core/src/craft/mod.rs` | Komaki nas armas e no cetro, Eldra nas armaduras, nos escudos, no broquel e no foco, Rithva no anel e no amuleto, Sevira no amuleto e no cinto, nenhum na aljava; toda linha de Bloodmark tem dono conhecido; no amuleto, cada Bloodvial só dá os dele |
| `o_bloodvial_troca_o_sufixo_escolhido_por_um_bloodmark_fraturado` · `o_bloodvial_recusa_o_que_nao_pode_marcar` · `o_bloodmark_nao_repete_familia_do_item` | `gde-core/src/craft/mod.rs` | O sufixo escolhido sai e o Bloodmark entra no lugar dele, fraturado, sem mexer no resto; recusa o item sem sufixo, com fraturado, de nível abaixo de 65 e o corrompido; a família do item tira o Bloodmark da mesma família, a não ser que seja ela a que sai |
| `o_bloodvial_da_a_mesma_chance_a_cada_bloodmark` | `gde-core/src/craft/odds.rs` | A conta fechada das Chances: no anel, 20% para cada um dos cinco |
| `a_aba_dos_bloodvials_so_onde_ha_bloodmark` · `o_bloodvial_na_bancada_escolhe_o_sufixo` | `gde-core/src/craft/bench.rs` | A aba só nas classes com Bloodmark; a escolha entre os sufixos, o histórico, o Desfazer e o `(fractured)` no texto copiado |
| `o_bloodvial_troca_o_sufixo_clicado` · `os_bloodmarks_ficam_em_ingles_com_o_jogo_em_portugues` | `gde-ui/src/screens/craft/mod.rs` | Com dois sufixos o clique no item só avisa e o clique no sufixo troca; com um, o clique no item vale; os nomes e os textos em inglês nos dois idiomas do jogo, e a pesquisa de materiais acha o Bloodvial |
| `cada_classe_tem_os_forgemarks_do_lugar_dela` · `todo_forgemark_serve_na_classe_dele` | `gde-core/src/craft/mod.rs` | Irons e Resin em arma e aljava, Hides e Thread em armadura, escudo, broquel, foco e cinto, Golds e Oil em anel e amuleto; cada moeda serve em cada classe dela |
| `a_forgemark_toma_o_lugar_do_modificador_escolhido` · `com_marca_a_espera_so_servem_forgemarks` · `a_reforja_troca_as_marcas_por_fraturados` · `a_marca_de_subir_tier_sobe_um_tier_na_reforja` · `a_forgemark_recusa_o_que_nao_pode_marcar` | `gde-core/src/craft/mod.rs` | A marca entra no lugar do escolhido, dos dois lados; com marca à espera, só mais marcas e runas; a reforja põe um fraturado do mesmo lado, de nível 35 ou mais na Greater; a de subir tier põe o tier de cima e recusa item acima do nível 35; recusa o item com fraturado, o fraturado, o por revelar e o já marcado |
| `a_forgemark_mostra_o_que_a_reforja_pode_por` | `gde-core/src/craft/odds.rs` | A conta fechada das Chances com a moeda na mão |
| `os_forgemarks_na_bancada_marcam_e_reforjam` | `gde-core/src/craft/bench.rs` | A ordem das abas, as duas linhas de moedas, a escolha, o texto da marca no cartão e no texto copiado, a reforja no histórico e fora do gasto, o Desfazer |
| `a_forgemark_marca_o_clicado_e_o_reforjar_resolve` · `os_forgemarks_com_o_jogo_em_portugues` | `gde-ui/src/screens/craft/mod.rs` | O aviso com dois modificadores, a marca no clicado, o Chaos recusado com marca à espera, o Reforjar; os nomes em português (Ferro Carmesim; a Sanguar Resin em inglês), a aba "Marcas da Forja" e a pesquisa |
| `o_bloodmark_guarda_o_dono_do_bloodvial` | `gde-importar/src/craft.rs` | O campo `vials` sai da marca do conquistador, só nas linhas de Bloodmark |
| `a_pool_e_as_chances_dao_o_mesmo_numero` | `gde-core/src/craft/bench.rs` | No arco, a aba Pool e a aba Chances dão a mesma chance a cada tipo, com o Chaos (raro cheio, Erasure, Whittling) e com o Homogenising |
| `o_que_o_material_pode_tirar` | `gde-core/src/craft/bench.rs` | O selo "pode sair": o Annulment marca todos; com o presságio de lado, só os daquele lado; o Chaos com o Whittling, só o de menor nível; o Exalted e o material que não serve agora, nenhum |
| `o_item_colado_e_o_ponto_de_partida` · `o_colado_espelhado_ou_corrompido_nao_aceita_moeda` | `gde-core/src/craft/bench.rs` | O item colado entra como veio, com os encaixes dele; o Reiniciar volta a ele, trocar a base o larga; o espelhado não se confunde com o corrompido, e nenhum aceita moeda |
| `o_colar_da_bancada_poe_o_item_do_jogo` · `o_colar_da_bancada_recusa_sem_mexer_em_nada` · `o_item_colado_desenha_na_bancada` | `gde-ui/src/screens/craft/mod.rs` | O Colar troca a classe, a base e o iLvl, guarda os alvos na mesma classe e avisa o que não reconheceu; a recusa não mexe em nada; desenha nos dois idiomas |
| `o_texto_copiado_segue_o_ctrl_c_do_jogo` | `gde-core/src/craft/bench.rs` | Uma linha de nome no normal, nome e base no raro, o implícito com a faixa e o `Corrupted`, e o leitor do app lê de volta |
| `o_anel_fecha_sem_apostar` · `o_arco_dificil_para_e_diz_o_que_destrava` · `com_tier_minimo_nenhuma_tentativa_trava_o_alvo` · `a_perfect_essence_so_troca_lixo` | `gde-core/src/craft/slots.rs` | A receita por vaga, com os materiais de fábrica mais o Omen of Light: o anel com vida e duas resistências fecha sempre, sem alvo perdido e sem o Homogenising; o arco com quatro alvos difíceis para, e o roteiro aponta o Omen of Dextral Annulment; com tier mínimo nenhuma tentativa trava a família de um alvo; a Perfect Essence só troca lixo |
| `sem_o_omen_of_light_a_profanacao_nao_e_fonte_segura` · `cinco_alvos_dizem_o_que_sobra` · `o_item_colado_continua_sem_perder_o_que_serve` | `gde-core/src/craft/slots.rs` | Com os materiais de fábrica (o Omen of Light desmarcado), a profanação é uma tentativa só: o anel para sem perder alvo e o roteiro aponta o presságio; cinco alvos passam das fontes seguras, e o roteiro diz quantos sobram; o item colado continua sem perder o que já serve |
| `nenhuma_receita_aposta` | `gde-core/src/craft/plan.rs` | Com os materiais de fábrica, e também com o Omen of Light marcado, nenhum craft simulado de nenhuma receita perde um alvo; de fábrica a receita por vaga para na maioria dos crafts; com o Omen of Light ela fecha sempre e vem primeiro, e as que não chegam sempre vêm depois, da que chega mais para a que chega menos |
| `o_crystallisation_escolhe_o_lado_da_troca` · `a_fratura_pede_quatro_que_possam_ser_fraturados` | `gde-core/src/craft/mod.rs` | Com o Crystallisation, a Perfect Essence e o Alloy tiram só do lado do presságio; os dois juntos são combinação inválida, sem modificador daquele lado (ou sem vaga para o garantido) a bancada recusa, e a essência comum não gasta o presságio. O Fracturing pede quatro modificadores que possam ser fraturados e nunca cai no profanado |
| `o_crystallisation_deixa_a_perfect_essence_segura` · `a_perfect_no_fim_ganha_o_crystallisation` · `o_crystallisation_tira_so_do_lado_dele` | `gde-core/src/craft/slots.rs` · `plan.rs` · `optimizer.rs` | Num anel com mana percentual (só da Perfect Essence) e uma resistência: com o Crystallisation de fábrica, a receita por vaga dá fonte segura aos dois e fecha sempre; sem ele, para e o aponta como o que destrava. A receita "Perfect Essence no fim" ganha o presságio na guarda e passa a chegar. No melhor caminho, a troca com o presságio não tira o alvo do outro lado |
| `o_nivel_que_poupa_o_item_perde_menos_alvos` · `o_caminho_mostra_a_chance_de_avancar` · `o_omen_of_light_tira_so_o_profanado` | `gde-core/src/craft/optimizer.rs` | O melhor caminho: o nível que poupa o item perde menos alvos que o mais rápido e não leva menos passos, e os passos mostrados não levam o peso; a chance do passo é a de avançar; a ação do Omen of Light (com ele marcado) |
| `o_limite_de_cada_lado_vem_do_implicito_da_base` · `as_moedas_enchem_ate_o_limite_da_base` | `gde-core/src/craft/mod.rs` | As 13 bases com limite próprio (4 + 2, 2 + 4, 5 + 1, 1 + 5, 2 + 3, 3 + 2 e 2 + 2 no raro; 1 + 1 no mágico) e as outras com 3 + 3; todo implícito de limite dos dados é entendido. O Regal, o Exalted, o modificador posto à mão e o Putrefaction param no limite de cada lado |
| `o_alchemy_serve_no_magico_e_troca_os_modificadores` · `a_pool_do_alchemy_no_magico_e_a_do_item_vazio` | `gde-core/src/craft/mod.rs` · `craft/bench.rs` | O Alchemy no mágico dá um raro com 4 modificadores novos e é recusado no raro; com o presságio de lado, 3 + 1 (1 + 3 na base de um prefixo); o fraturado fica. A aba Pool mostra a pool do item vazio |
| `o_osso_de_cada_classe` | `gde-core/src/craft/mod.rs` | Jawbone em arma e na aljava, Collarbone em anel, amuleto e cinto, Rib no resto; o presságio do lorde continua recusado na aljava |
| `profanar_o_item_cheio_tira_um_modificador` · `profanar_tira_a_marca_do_lorde_abissal` | `gde-core/src/craft/mod.rs` | No item cheio o osso tira um modificador ao acaso (dos dois lados; com o Necromancy, do lado dele; o fraturado nunca) e o profanado entra do lado dele; com vaga nada sai; o Necromancy do lado cheio com vaga do outro continua recusado. A Mark of the Abyssal Lord sai sempre, e o profanado entra no lugar dela |
| `a_checagem_usa_o_limite_da_base` · `as_receitas_seguem_o_limite_da_base` · `o_melhor_caminho_segue_o_limite_da_base` · `o_cartao_segue_o_limite_da_base` | `gde-core/src/craft/plan.rs` · `optimizer.rs` · `bench.rs` | Quatro prefixos são alvos possíveis no Dusk Ring e demais no Gloam Ring; no Tenebrous Ring (1 + 5) nenhuma receita perde alvo, a receita por vaga chega, o modelo do melhor caminho nunca passa de 1 prefixo e o calculado fica perto do medido; o cartão do Dusk Ring raro mostra 4 e 2 |
| `a_revelacao_recusa_familia_que_o_item_ja_tem` · `pegar_material_ou_mudar_o_nivel_fecha_a_revelacao` | `gde-core/src/craft/mod.rs` · `gde-ui/src/screens/craft/mod.rs` | A opção velha não entra, e a tela fecha a revelação ao pegar um material ou mudar o iLvl |
| `desfazer_o_fracturing_refaz_as_chances` | `gde-ui/src/screens/craft/mod.rs` | Depois do Ctrl+Z num Fracturing, as Chances do Chaos são as do item de agora |
| `cada_tipo_da_familia_tem_a_propria_linha_na_pool` · `o_tier_e_contado_por_tipo` · `o_tipo_no_item_bloqueia_os_irmaos_da_familia` | `gde-core/src/craft/mod.rs` | Família e tipo (acima), com Wands, Amulets, Belts, Body Armours, Staves e Crossbows |
| `toda_base_do_craft_tem_a_figura` · `todo_nome_do_mapa_tem_o_arquivo_e_todo_arquivo_tem_nome` | `gde-ui/src/game_icons.rs` | Toda base tem a figura em `assets/icons/bases/`, e nenhum arquivo de `assets/icons/` sobra |
| `a_pesquisa_de_materiais_olha_todos_os_tipos` · `as_linhas_dizem_o_que_o_material_faz` | `gde-ui/src/screens/craft/mod.rs` | A pesquisa acha o Exalted Orb (uma linha, no nível normal) e os presságios dele, que só o dizem no efeito; duas palavras precisam aparecer as duas; maiúscula, acento e espaço sobrando não contam; pegar um achado não troca o tipo aberto, e clicar num tipo sai da pesquisa. A linha diz a frase do material, o nível mínimo do Greater, o modificador da essência à parte e a moeda do presságio |

Texto novo na tela tem de cumprir os testes dos dicionários: a mesma chave nos dois idiomas
(`os_dois_dicionarios_tem_as_mesmas_chaves`, `gde-core/src/i18n.rs`), termo do jogo marcado com `{game:...}`
(`os_textos_usados_marcam_os_termos_do_jogo`, `gde-ui/src/app/tests.rs`) e nada de "gelo", "raio" ou "feitiço" no português
(`o_portugues_nao_usa_gelo_raio_nem_feitico`). Nenhum teste confere se cada modificador dos dados tem o texto em português.

## Onde está no código

| Arquivo | O que é |
| --- | --- |
| `crates/gde-core/src/craft/mod.rs` | As regras: tipos, materiais, presságios, `apply`, a revelação, a pool e os dados embutidos |
| `crates/gde-core/src/craft/bench.rs` | A bancada: materiais por aba, histórico de 200 passos, gasto, cartão do item, listas de origem, ícones, texto copiado |
| `crates/gde-core/src/craft/odds.rs` | O painel de chances |
| `crates/gde-core/src/craft/prices.rs` | A conta do gasto com as cotações |
| `crates/gde-core/src/craft/paste.rs` | Bancada e Planejador: o leitor do item colado (texto do jogo → item da bancada) |
| `crates/gde-core/src/craft/plan.rs` | Planejador, Etapa 1: os alvos, a checagem do impossível, as receitas do catálogo e a simulação (com os contadores de alvo perdido, de passo de sorte e de parada) |
| `crates/gde-core/src/craft/slots.rs` | Planejador: a receita por vaga (a divisão dos alvos pelas fontes, a estratégia que não aposta e o roteiro para a tela) |

| `crates/gde-core/src/craft/optimizer.rs` | Planejador, Etapa 2: o melhor caminho (a conta em blocos, com o recomeço como um número só) e a conferência pela simulação |
| `crates/gde-ui/src/screens/craft/planner.rs` | A subaba Planejador; o Colar (também o da Bancada) e as contas fora da interface ficam em `craft_action` (`app/update.rs`) |
| `crates/gde-ui/src/screens/craft/planner/guide.rs` | O plano guiado (a vista padrão): os três passos, os lugares do item, os assuntos, o plano sem risco com as saídas e o plano que arrisca |
| `crates/gde-ui/src/screens/craft/` | A tela: `mod.rs` (estado, cabeçalho, rodapé), `materials.rs`, `item_card.rs`, `pool.rs`, `odds.rs`, `history.rs` (a aba Histórico) |
| `crates/gde-ui/src/app/` | O pedido das cotações (`craft_prices`, em `mod.rs`) e as teclas Esc e Ctrl+Z (`update.rs`) |
| `crates/gde-ui/examples/craft.rs` | Capturas da bancada em PNG, sem janela e sem rede |
| `crates/gde-importar/src/craft.rs` | O importador dos dados do Craft (`cargo run -p gde-importar -- craft`) |

## Ainda não existe (próximos passos)

- **Vaal Orb e corrupção** (fora a do Putrefaction) e **Orbs of Sacrifice** (precisam do implícito de corrupção),
  **Catalysts** e qualidade (os valores do item não mudam com qualidade), efeitos **Bonded** das runas, aplicar as
  influências da liga (Medved's Tending, Thrud's Might...) e a The Genesis Tree (só aparecem listadas).
- Outros presságios (Omen of Catalysing Exaltation, Omen of Sanctification, Omen of the Blessed, Omen of Corruption...).
- **Importar o item do jogo na bancada** (o Planejador já cola o item; a bancada, não) e **salvar itens**; as abas
  "Modificadores" e "Meus itens" do desenho do autor; o simulador de fluxo. O painel de chances cobre só a chance por
  uso, sem requisitos E / OU / NÃO.
- **No Planejador:** alvos "N de M" e "NÃO"; valores rolados (só tiers); a receita de fraturar (a regra da 1.0 já
  está na bancada; a receita, não);
  os pesos da revelação do profanado (hoje, opções com chances iguais); mais de um alvo que só sai por profanação; a
  escolha do presságio de lado pelo preço (hoje a receita usa sempre o Sinistral ou o Dextral, mesmo quando ele é caro;
  o melhor caminho compara com e sem); um limite de passos ("terminar em até N"). Ver "Planejador",
  acima. Da correção de 10/12/2026 ([../PLANO_CORRECAO_CRAFT.md](../PLANO_CORRECAO_CRAFT.md)), a **Fase 2** entrou em
  parte em 11/12/2026 (os presságios de Crystallisation e a regra do Fracturing na bancada). Faltam: a revelação pelos
  pesos (com uma opção exclusiva garantida), o Fracturing na receita e a reimportação dos dados da 1.0, que o PoE2DB
  ainda não tinha nesse dia. Os presságios de Coronation ficaram de fora: não se conseguem desde a 0.3.0. Falta também
  a divisão exata da receita por vaga (hoje ela escolhe por contagem de alvos sem fonte, não pelo número de passos).

- Outras classes: Claws, Daggers, Flails, One Hand Axes, One Hand Swords, Two Hand Axes, Two Hand Swords, Traps, Life
  Flasks, Mana Flasks, Charms, Waystones, Tablet e Relics.

## Pontos conhecidos

Os achados na revisão dos documentos (02/12/2026) foram corrigidos no mesmo dia:

- **Copiar item** gravava a classe pelo nome do arquivo de dados (`Item Class: Body_Armours_str`); agora grava o nome do
  jogo (`Body Armours`) em todas as 43 classes, e o leitor de itens do app aceita o texto de volta (teste
  `o_texto_copiado_usa_o_nome_da_classe_do_jogo`). O app 0.6.0 em Electron fazia igual ao defeito.
- **Flux:** a descrição na tela é a do jogo e diz "todas"; o simulador trocava uma só. Agora troca todas (ver a tabela). A
  descrição em inglês é a do PoE2DB; a do Blazing e a do Void foram conferidas lá, nos dois idiomas, e a do Chilling e a do
  Crackling seguem o mesmo modelo, sem conferir.
- O texto da aba Essências (`craft.origin.essenceHint`) falava das etiquetas "E" e "P", que nenhuma tela desenha: saiu essa
  parte.
- As chaves sem uso `craft.class.*` e `craft.keys` saíram dos dicionários.

Os achados na revisão do Craft de 08/12/2026, conferidos rodando o código, foram corrigidos no mesmo dia: a revelação
que ficava aberta com um material na mão (item com duas da mesma família), a aba Pool com conta própria (o Chaos, o
Erasure e o Homogenising; ver "Chances"), o "Copiar item" fora do formato do jogo (a base repetida, sem implícitos e sem
`Corrupted`) e as chances velhas depois de desfazer um Fracturing. Duas regras ficaram em dúvida: ver "O que conferir no
jogo".

Continua: os Fluxes e os ossos não têm nome em português nos dados (ficam em inglês com o jogo em português). O PoE2DB dá
"Fluxo Fulgente" e "Fluxo do Vazio"; os outros dois não foram procurados.

## O que conferir no jogo

Nenhuma regra da bancada foi conferida dentro do jogo. Em especial: o Bloodvial (ver "O Bloodvial": item mágico, sufixo
de essência ou profanado, a família, a marca antes da reforja), os Forgemarks (ver "Os Forgemarks": o lado do fraturado,
o tier de cima, as outras moedas com marca à espera, o custo da reforja), o Flux, o Alchemy com presságio de lado e no
mágico com fraturado, o limite de prefixos e sufixos do item **mágico** nas bases com limite próprio (a bancada usa 1 + 1),
a profanação do item cheio (de que lado entra o profanado; o Necromancy com o lado cheio) e do item com a Mark of the
Abyssal Lord, "1 profanado
por item", a essência ou o Alloy num item que já tem modificador de criação, os encaixes do Corona Amulet, do Grasping
Ring e do Stalking Belt, o nível mínimo das Greater e Perfect (a exceção por tipo e não por família; a recusa em item de
nível baixo; se o osso Ancient também tem a exceção), o Putrefaction, as combinações de presságios (Sinistral com Dextral recusa a moeda ou desativa o anterior — as
fontes discordam —; dois lordes; Putrefaction com Necromancy ou lorde; Light com Greater ou com lado; o presságio de outra
moeda ficar ativo), o osso e os encaixes das classes novas, a frequência dos exclusivos na revelação e o que as
influências fazem. Clique e rolagem com a mão: [../TESTES_PENDENTES.md](../TESTES_PENDENTES.md), seção 5.

Duas regras ficaram em dúvida na revisão de 08/12/2026, sem fonte que as resolvesse (o poe2wiki recusa a leitura
automática):

- **Divine em modificador fraturado:** a bancada rola de novo o valor dele, como o dos outros. No PoE1 o fraturado fica
  com o valor travado; no PoE2, não conferido.
- **Whittling com profanado por revelar:** na bancada o não revelado tem nível 0, então o Chaos com o Omen of Whittling
  tira sempre ele (e as Chances contam igual). Não se sabe que nível o jogo dá ao não revelado, nem se o Chaos o tira.
