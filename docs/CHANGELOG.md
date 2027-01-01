# Histórico de entregas

Movido do `STATUS.md`. Notas completas de cada versão em `releases/`; detalhes técnicos de 0.4.10 a 0.5.4 em [releases/NOTAS_TECNICAS_0.4-0.5.md](releases/NOTAS_TECNICAS_0.4-0.5.md).

- **Próxima** (sem número): ver [releases/EM_DESENVOLVIMENTO.md](releases/EM_DESENVOLVIMENTO.md).
- **0.9.28** (01/01/2027): Linux e Windows (em teste). A checagem de preço com os modificadores cuja faixa vai de um valor negativo a um positivo (`+20(-40-+40)% to Fire Resistance`), que o Guia não entendia: as três resistências do Ventor's Gamble não apareciam na janela nem iam para a busca. O mesmo na leitura do jogo em português e no item que o comparador manda ao PoB2. Conferida pelos testes (2.001), com o anel copiado do jogo, e por uma busca de verdade no site de trade, não no jogo. Notas em [releases/v0.9.28.md](releases/v0.9.28.md).
- **0.9.27** (01/01/2027): Linux e Windows (em teste). A checagem de preço corrigida. A busca cabe no limite do site para quem não faz login (o "Query is too complex […] Logging in will increase this limit" do raro cheio): o Guia faz a conta do site antes de buscar, desmarca ao abrir o que menos muda o resultado e segura o Pesquisar quando se marca mais do que cabe. A revisão de todos os ids de modificador, contra o PoB2 0.28.1 e o Exiled Exchange 2: os textos que o site guarda com mais de um id passam a ser escolhidos pelo item (o crítico da arma, o dano mágico da varinha e do foco, a proteção rúnica, o espírito da runa, as habilidades-chave das joias únicas), cerca de 400 frases que o jogo escreve diferente do site, a habilidade concedida como filtro, o roubo de vida e de mana das armas e a duração de frascos e talismãs com o jogo em português, e o editor de runas sem o corte na 60ª, com 12 valores corrigidos, o Bat Idol e a Lesser Charging Rune. O `Ctrl+Alt+D` abre com a quantidade de prefixos e de sufixos marcada. No Craft, a Bancada aceita um item colado do jogo (o botão Colar e o `Ctrl+V`). Conferida pelos testes (1.998), pelas capturas e por buscas de verdade no site de trade, não no jogo. Notas em [releases/v0.9.27.md](releases/v0.9.27.md).
- **0.9.26** (28/12/2026): Linux e Windows (em teste). A busca de mapas refeita e as tábuas, pelo canvas "Mapas e tábuas", com as regras do último commit sob a licença MIT da versão do zahduk (`305b480`; nada do poe.re): Mapas › Buscar (era "RegEx"), com a busca do baú no idioma do jogo, sem acertar nome de pedra-guia nem nota de preço, a "Busca mais curta", o salvar em Meus RegEx e no F6 e os filtros do site de trade (preço, raridade, corrompido, delirantes, santificado); 17 modificadores abissais em Meus critérios; a "Item Quantity" fora da busca; as tábuas na Criar Regex (tipo, raridade, utilizações, o que se quer e o que se evita), com a mesma busca no site; e a tábua na checagem de preço, pela base, com as utilizações num filtro próprio e só o que mais pesa no preço marcado (82 linhas de tábua acham o id certo nas 8 bases). Na checagem de preço, a quantidade de prefixos e de sufixos do item como filtro. O aviso de versão nova refeito: faixa debaixo do cabeçalho, selo depois do "Depois", e ponto, dica e item de menu na bandeja; sem notificação do sistema e sem nada por cima do jogo. Conferida pelos testes (1.958), pelas capturas e por buscas de verdade no site de trade, não no jogo. Notas em [releases/v0.9.26.md](releases/v0.9.26.md).
- **0.9.25** (27/12/2026): Linux e Windows (em teste). O que saiu com a 1.0.1 do jogo (23/12/2026) e com o PoB2 0.28, e quatro regras da bancada do Craft corrigidas. O PoB2 0.28.0 e o 0.28.1 conferidos; a busca de upgrades do Targe, que eles mandam para a categoria dos focos, o Guia corrige, e a de escudo espera o PoB2, que veio sem os pesos. No Craft: o Bloodvial of Eldra nos escudos, no broquel e no foco e o de Komaki no cetro (46 classes com Bloodmark), 27 bases, a Bloodbound Essence, a Essence of the Sanguar, o Bat Idol, o sufixo novo do cetro (também na regex de vendedor), os valores da 1.0.1 e 23 soquetáveis a mais em 11 classes de arma. As quatro regras: o Orb of Alchemy no item mágico, o Jawbone na aljava (era o Rib), profanar o item cheio tira um modificador ao acaso (a bancada recusava), e o limite de prefixos e sufixos pela base (Dusk, Gloam, Penumbra, Tenebrous, Lament, Portent, Absent, Twisted e Distorted), na bancada e no Planejador. Na checagem de preço, 9 runas "Legacy of" a mais no editor de runas, e o tempo de um efeito em segundos (aparecia com 4000). 2 gemas de suporte, 41 nomes em português e 5 corrigidos, 35 figuras e o chefe do Mausoleum (Ravaging Blightfiend). O importador do Craft lê o formato novo do PoE2DB e guarda sozinho os modificadores dos três escudos e o português que a página perdeu. Conferida pelos testes (1.893, 6 ignorados), pelas capturas, com o PoB2 0.28.1 e com buscas de verdade no site de trade, não dentro do jogo. Notas em [releases/v0.9.25.md](releases/v0.9.25.md).
- **0.9.24** (21/12/2026): Linux e Windows (em teste). Os Forgemarks na bancada do Craft: a aba Forgemarks com as moedas do lugar da peça (Irons e Sanguar Resin em arma e aljava; Hides e Sanguar Thread em armadura, escudo, foco e cinto; Golds e Sanguar Oil em anel e amuleto), a marca no modificador clicado e o botão Reforjar, que troca cada marca por um fraturado do mesmo lado; as três Sanguar marcam para subir 1 tier. Os nomes em português dos nove Irons, Hides e Golds e da Raw Bloodstone. Corrigido no Windows o quadrado preto no lugar da prévia do anúncio, na janela de preço: com o DirectX 12 (desde a 0.9.9), a janela que deixa o clique passar ficava preta e a janela vazia também; o Guia passa a declarar ao Windows como ela se mistura e a encobrir a janela sem nada a mostrar. O `quests.json` com Sanguar Resin no lugar de Crimson Copper no prêmio de duas missões. No Windows os overlays continuam sem transparência com o DirectX 12. Conferida pelos testes e pelas capturas, no DirectX 12 e no Vulkan; nada usado no jogo, e o que o PoE2DB não diz sobre os Forgemarks é suposição. Notas em [releases/v0.9.24.md](releases/v0.9.24.md).
- **0.9.23** (21/12/2026): Linux e Windows (em teste). O que saiu desde 16/12/2026 (as notas 1.0.0b e 1.0.0c do jogo, o PoB2 0.27.0, o PoE2DB e o poe.ninja), só com acréscimos ao que já existe. O PoB2 0.27.0 conferido (quem tem build salva antes dele deve abri-la no PoB2 e salvar de novo). No Histórico dos mapas, os 9 que a 1.0.0c ligou, com o chefe. No Craft, o peso de verdade dos 157 modificadores das adagas, 8 essências e 5 ligas nas armadilhas, em português, e três valores que a 1.0.0c mudou (um Bloodmark dos amuletos, um profanado das espadas e uma base de bota). Na Economia, a figura de Sanguar Resin, Thread e Oil, e 7 nomes em português de gemas e de uma runa. O Exile-UI 1.67.2 e o Exiled Exchange 2 1.0.104 não trouxeram nada que entrasse. Conferida pelos testes, pelas capturas, pelos preços lidos do poe.ninja e com o PoB2 0.27.0; nada usado no jogo. Notas em [releases/v0.9.23.md](releases/v0.9.23.md).
- **0.9.22** (18/12/2026): Linux e Windows (em teste). O PoB2 dentro da Minha build: a aba PoB2 sai do cabeçalho, e a Minha build passa a ter as subabas Etapas, Comparar e Buscar upgrade, com uma faixa da build e um "Trocar de build" só. A build seguida é a das contas, inclusive a colada, que guarda o XML na pasta de dados (quem já seguia uma colada precisa colar de novo); com o planner do Maxroll, o Comparar pede uma build do PoB2 só para as contas. As etapas numa barra de uma linha, as gemas e o equipamento lado a lado, e os caminhos entre o item do slot, a busca e o veredito. A aba Builds oculta de novo, e o quadrado preto que podia ficar por cima do jogo depois de um popup, corrigido. Leva junto a 0.9.21, que ficou em rascunho. Conferida pelos testes, pelas capturas e com o PoB2 0.26.0; nada usado no jogo. Notas em [releases/v0.9.22.md](releases/v0.9.22.md).
- **0.9.21** (16/12/2026): Linux e Windows (em teste). O que saiu para a 1.0 do jogo até 16/12/2026, só com acréscimos ao que já existe. Na Economia, a categoria das Tábuas do poe.ninja, com uma linha por raridade, 254 nomes que apareciam em inglês agora em português e o "abrir no poe.ninja" de Ritual, Delirium e Breach corrigido. Na regex de vendedor, os 27 modificadores novos da 1.0, em 25 opções, com o grupo "Cargas e mecânicas de habilidade" (os que saíram do jogo continuam na lista). Na Minha build, 161 gemas com a cor e o tipo certos. O chefe de 17 mapas no Histórico, três runas "Legacy of" no editor de runas da checagem de preço, 5 figuras e os modificadores novos do foco, do cajado e da varinha em português no Craft. Conferida pelos testes, pelas capturas, pelos preços lidos do poe.ninja e no jogo, pelo mantenedor. Notas em [releases/v0.9.21.md](releases/v0.9.21.md).
- **0.9.20** (15/12/2026): Linux e Windows (em teste). Na checagem de preço, o preço dos únicos pelo poe.ninja: o `Ctrl+Alt+D` num único mostra o preço do poe.ninja (com quantos à venda, o mini-gráfico e a variação dos 7 dias) sem buscar no site de trade, e o `Ctrl+D` busca como sempre, com esse preço em cima; o único não identificado mostra o preço de cada possível, e o corrompido avisa que o poe.ninja só tem o preço sem corrupção. Na busca de upgrades da aba PoB2, amuleto, anel, cinto e aljava voltam a achar anúncios (o filtro de atributo do site tirava todo item sem requisito), e a busca exige o atributo que o item de hoje garante à build. Conferida pelos testes, pelas capturas e por buscas de verdade; nada usado no jogo. Notas em [releases/v0.9.20.md](releases/v0.9.20.md).
- **0.9.19** (15/12/2026): Linux e Windows (em teste). Correção do Comparar da aba PoB2: o lado Sai (o item que a build usa hoje no slot) volta a aparecer inteiro, com a cor da raridade, a figura e os modificadores, quando o item é raro ou único; aparecia só o nome, porque o PoB2 chama esses itens de "Título, Base" e a build salva traz os dois em linhas separadas. As contas do veredito não mudam. Conferida pelos testes e pelas capturas; nada usado no jogo. Notas em [releases/v0.9.19.md](releases/v0.9.19.md).
- **0.9.18** (14/12/2026): Linux e Windows (em teste). A busca de upgrades da aba PoB2. O que o item precisa ter: modificadores exigidos por slot (até 10), com o mínimo pelos tiers do jogo, todos ou pelo menos alguns, e o que cada anúncio tem deles à vista nos resultados. O que ele não pode ter: até 5 modificadores proibidos por slot. Encaixes de runa vazios (o filtro do site conta os cheios; o Guia confere cada anúncio e repõe os que tira), sem itens espelhados e contar ou não os modificadores de corrupção. O conjunto de armas, I ou II (e III, na build que o tem), cada um com a arma e as escolhas dele, com aviso quando a habilidade principal não o usa; a arma do segundo conjunto passa a ser "Weapon 1 (II)". Preço máximo também em Orbe do Caos. Conferida com buscas de verdade e o PoB2 0.26.0; nada usado no jogo. Notas em [releases/v0.9.18.md](releases/v0.9.18.md).
- **0.9.17** (14/12/2026): Linux e Windows (em teste). O que a GGG, o Exile-UI, o PoB2, o Exiled Exchange 2, o poe.ninja, o site de trade e o PoE2DB mostravam em 14/12/2026. No Craft, os quatro Bloodvials como materiais da Bancada (aba Bloodmarks, nas 40 classes que têm Bloodmark: o sufixo clicado vira um Bloodmark já fraturado; nomes e textos em inglês também com o jogo em português, por enquanto), as bases da 1.0 nos três escudos (os modificadores continuam os da 0.5) e um cajado que não existe fora da lista. Na checagem de preço, o editor de runas com os valores da 1.0 (307 itens) e as runas por tipo de escudo. O PoB2 0.26.0 conferido com o PoB2 instalado (nada quebrou; a faixa e o card deixam de avisar da versão). 103 nomes em português e 131 figuras de itens da 1.0. Nada usado no jogo. Notas em [releases/v0.9.17.md](releases/v0.9.17.md).
- **0.9.16** (13/12/2026): Linux e Windows (em teste). O que apareceu nos dois primeiros dias do PoE2 1.0, pelo Exile-UI 1.67.1, pelo poe.ninja, pelo site de trade e pelo PoE2DB. Os 17 mapas novos da 1.0 no registro de mapas (antes a passada por eles não era gravada). Os Atos 5 e 6 do guia revistos (os chefes, os waypoints, os pontos opcionais com o que dão; Thrax, Heart of the Blight e Armando no passo em que o jogador chega até eles; ainda rascunho) e os dois Books of Specialisation do Ato 6 confirmados. Na Economia e na checagem de preço, as categorias Verisium e Forgemarks & Bloodmarks; 25 ícones novos; a conversão de Exalted para Divine conferida com uma resposta de verdade. No Craft, a cotação das 13 ligas, os dados reimportados do PoE2DB sem perder texto em português (a habilidade que as bases concedem, os implícitos das armadilhas) e a fonte Bloodmarks na aba Outros, só listada. Nos importadores: o do Exile-UI escreve os Atos 5 e 6 pela tabela própria, o dos ícones aceita o endereço inteiro do poe.ninja (só dos servidores conhecidos) e o do Craft junta inglês e português pela posição e depois pela chave. Nada usado dentro do jogo. Notas em [releases/v0.9.16.md](releases/v0.9.16.md).
- **0.9.15** (12/12/2026): Linux e Windows (em teste). O app acompanha o PoE2 1.0 (liga Conquerors of Wraeclast), pelas notas da 1.0.0 e pelas tabelas novas do PoE2DB. Na Campanha, os Atos 5 e 6 no lugar dos Interlúdios (26 áreas, os chefes e as opcionais do Ato 5, os dois atos como rascunho), a Una em The Grim Tangle no Ato 1, os bônus permanentes dos Interlúdios nos Atos 5 e 6 e o cronômetro de seis atos (a campanha de antes da 1.0 continua guardada, sem valer como recorde). As classes de item novas (Tower Shields, Crest Shields, Targes, espadas, adagas e armadilhas) na checagem de preço, no popup do item, nas runas, no comparador e na busca de upgrade; a regex de vendedor com os três escudos e os padrões novos de Bestas e Talismãs. No Craft, o Flux troca uma resistência só, os dados reimportados do PoE2DB com quatro classes novas (47), e o peso de 799 dos 6.922 tiers estimado (o PoE2DB ainda não o tem); os três escudos com os modificadores da 0.5. O PoB2 0.25.0 conferido, com o terceiro conjunto de armas. O preço que o poe.ninja manda em Exalted no começo da liga convertido para Divine. O importador do Craft virou `cargo run -p gde-importar -- craft`. Nada usado no jogo. Notas em [releases/v0.9.15.md](releases/v0.9.15.md).
- **0.9.14** (11/12/2026): Linux e Windows (em teste). Alarmes, Notas e Trocas redesenhados: o estado do som e do alarme no jogo no alto dos Alarmes, o alarme que tocou numa faixa com Repetir e Dispensar, os alarmes salvos de um clique e o anel do tempo que falta com o "toca às"; nas Notas, objetivos e anotações lado a lado e os modelos dizendo o que trazem; nas Trocas, o veredito grande com a régua de −30% a +30%, o saldo de cada moeda em cartões, as trocas por dia e a vírgula em português. No PoB2, a comparação sem o Full DPS (4 a 7 vezes mais rápida em quem o usa) e a busca de upgrade com os pesos guardados e cada anúncio só no slot dele; no Windows, o motor do PoB2 com uns 150 MB a menos (segment heap). Nada usado no jogo. Notas em [releases/v0.9.14.md](releases/v0.9.14.md).
- **0.9.13** (11/12/2026): Linux e Windows (em teste). Na Bancada do Craft, os materiais dizem o que fazem sem precisar clicar: a linha vem aberta, com o preço, uma frase curta do que o material faz e o modificador garantido da essência, da liga e do que se encaixa, em azul; os níveis (Normal, Greater, Perfect e o Lesser das essências) são chips embaixo da linha; o presságio diz a moeda em que age; e uma pesquisa procura no nome e no que o material faz, em todos os tipos e níveis de uma vez. A coluna dos materiais de 340 para 400. Nada usado no jogo. Notas em [releases/v0.9.13.md](releases/v0.9.13.md).
- **0.9.12** (11/12/2026): Linux e Windows (em teste). O Planejador do Craft abre num plano guiado (cole o item, diga o que quer, siga o plano, com três passos sempre à vista e um anel de exemplo) e não aposta mais: as receitas param no lugar do Annulment ou do Chaos ao acaso, a receita nova "Alvo por alvo, sem apostar" só usa passo que não tira alvo do item e, sem passo seguro, diz o que destravaria; o melhor caminho em dois níveis (poupando o item e mais rápido); textos que dizem o que fazer em cada passo; o selo "pode sair · 1 em N" na bancada; o Omen of Light desmarcado de fábrica. Os presságios de Crystallisation no Craft e o Fracturing Orb com a regra da 1.0. No PoB2, o Comparar mostra lado a lado o item que entra e o que sai, com os valores, e os filtros avançados abertos do Buscar upgrade ficam à vista. Por dentro: o LuaJIT compila sem o aviso do `cc`. Nada usado no jogo. Notas em [releases/v0.9.12.md](releases/v0.9.12.md).
- **0.9.11** (10/12/2026): Linux e Windows (em teste). Os overlays (o HUD, o card do `Alt+B`, os widgets de alarme e de notas) se arrastam pelo cabeçalho inteiro, como uma janela, e no Windows o arrasto não para quando o mouse sai do overlay; o card do `Alt+B` com tudo aberto não perde o topo (o resto rola por dentro) e mostra de novo a ficha do item ao passar o mouse. A Regex vira um item das Ferramentas (oito abas no cabeçalho); a janela volta no mesmo lugar e tamanho ao ser reaberta; o "Comprar por" do Buscar upgrade abre o anúncio exato no site de trade, sem pedido ao site; o seletor de placas sai do app (subabas com o fio de cobre, pílulas, listas, bolinhas e o contador − e +); a Central de ajuda com todos os atalhos das Configurações; imagens 42% menores. Por dentro: a bateria de testes de ~50 s para ~18 s e o LuaJIT compilando em qualquer terminal do Windows. Nada usado no jogo. Notas em [releases/v0.9.11.md](releases/v0.9.11.md).
- **0.9.10** (10/12/2026): Linux e Windows (em teste). A Minha build arrumada, na tela e no jogo, pelos canvas de 10/12/2026: os itens pela figura, com a borda na cor da raridade; os grupos de gemas que abrem e fecham, com Abrir todos / Fechar todos; os blocos das etapas da mesma altura, sem quebrar o texto; a página na largura toda. O card do `Alt+B` mais baixo (de cerca de 1.200 para cerca de 770 px com uma build de 12 etapas em 1440p), com a ficha do item ao passar o mouse e o Voltar ao meu nível dizendo a etapa; o aviso de etapa nova com a figura dos suportes que entram e as gemas que saem numa linha própria. Nada usado no jogo. Notas em [releases/v0.9.10.md](releases/v0.9.10.md).
- **0.9.9** (10/12/2026): Linux e Windows (em teste). Desempenho, medido no Windows: o desenho só pelo DirectX 12 no Windows; as imagens das Builds e dos Guias abertas no tamanho em que aparecem (pela escala do app e do monitor), e a Minha build abrindo só a dela; as chances da Alquimia no Craft fora da janela; a janela de preço sem acompanhar cada movimento do mouse; as Notas gravando meio segundo depois da última tecla; as fontes chinesas e japonesas do Windows que não abrem mais. Menos memória (a aba Builds de 368 para cerca de 230 MB, a janela fechada de 207 para 135, os overlays de 190 para 157). Notas em [releases/v0.9.9.md](releases/v0.9.9.md).
- **0.9.8** (10/12/2026): Linux e Windows (em teste). A aba nova **Minha build**: seguir uma build do PoB2 (da pasta, colada ou por link, inclusive um guia do Maxroll) por etapas de nível, com gemas, equipamento e notas de cada etapa, o card do `Alt+B` no jogo e o aviso de etapa nova; a aba Builds de volta ao cabeçalho, com o Seguir; a aba PoB2 em bancada, como a do Craft, e a habilidade principal escolhida no Guia; no Craft, as tags de cada modificador no item e o número fixo do tier como `#`. Notas em [releases/v0.9.8.md](releases/v0.9.8.md).
- **0.9.7** (09/12/2026): Linux e Windows (em teste). A aba PoB2 passa a funcionar com o Path of Building 2 0.24.0 (com ele, a 0.9.6 não compara nem busca upgrades), e as armas seguem o conjunto da habilidade principal, como o PoB2 0.24.0; a 0.23.1 continua funcionando. Nada usado no jogo. Notas em [releases/v0.9.7.md](releases/v0.9.7.md).
- **0.9.6** (09/12/2026): Linux e Windows (em teste). Nada muda para quem joga: uma arrumação por dentro do código (a raiz da interface dividida por assunto, as regras do jogo em pastas e o formato das telas escrito). Nada usado no jogo. Notas em [releases/v0.9.6.md](releases/v0.9.6.md).
- **0.9.5** (09/12/2026): Linux e Windows (em teste). Configurações reorganizadas: cada ajuste num lugar só, em dois grupos (O Guia: Geral, Jogo, Atalhos, Por cima do jogo; Por função: Campanha, Regex, Itens e waystones, PoB2, Preço e trade, Ferramentas) e o Sobre com a versão; as subabas "Ajustes" da Campanha, da Regex e dos Mapas viraram um botão "Ajustes" em cada aba, com o caminho de volta; a liga mora em Jogo, e a Economia ganha "Ver liga" e "Mudar a sua liga…". Busca nas Configurações (Ctrl+F). O cronômetro recomeça sozinho com o personagem recriado. As teclas de fábrica da checagem de preço trocadas (Ctrl+D fica na tela, Ctrl+Alt+D fecha sozinha; quem já usa mantém as suas). Figura do item no Buscar upgrade e correções vindas do projeto de origem (item Normal pela base, cliente em português, a regex copiada junto da busca de mapas, o "+" da Pool do Craft). Nada usado no jogo. Notas em [releases/v0.9.5.md](releases/v0.9.5.md).
- **0.9.4** (09/12/2026): Linux e Windows (em teste). Craft: o Planejador, uma subaba nova ao lado da bancada. O jogador cola o item do jogo (Colar ou Ctrl+V, com o Guia em foco), escolhe os modificadores com o tier mínimo, e o app compara sete receitas por simulação (entre elas a Profanação e o presságio da mesma tag) e acha o próprio melhor caminho, tudo pelos passos; o custo, com as cotações da bancada, fica só de referência, em Divine, Exalted ou Chaos. A lista "Materiais na conta" deixa desmarcar o que não se quer usar (o Homogenising, o Erasure, o Annulment de lado e o Whittling começam desmarcados). Tags coloridas dos modificadores na busca, nos alvos e na pool da bancada; "Abrir na bancada" com um craft de exemplo. Aba PoB2 com a interface nova: a faixa da build no topo (números, resistências, "Trocar build"), o "Antes de começar" sem PoB2 ou sem build, o Comparar em duas colunas com a figura do item e os últimos comparados, e o Buscar upgrade com os slots da build em grade; as contas não mudam. Nada usado no jogo. Notas em [releases/v0.9.4.md](releases/v0.9.4.md).
- **0.9.3** (08/12/2026): Linux e Windows (em teste). Craft: um modificador de essência ou de Alloy por item, como na 0.5; os encaixes pela base; o nível mínimo das moedas Greater e Perfect sem tirar tipo da pool; as cotações renovadas a cada 30 min e defeitos da bancada. Checagem de preço: a gema bruta vai ao câmbio. Janela com o botão de maximizar e os botões sempre inteiros; "Precisa de ajuda?" com o GitHub do projeto na Ajuda. Notas em [releases/v0.9.3.md](releases/v0.9.3.md).
- **0.9.2** (07/12/2026): Linux e Windows (em teste). Mapas: três modificadores que não rolam mais na 0.5 saíram da regex e da busca no site de trade (com um deles marcado, a busca achava 0 pedras-guia); o "Trade ↗" do câmbio volta a abrir a busca no site; "Encaixes" ("Sockets"), o nome do jogo, no lugar de "soquete"; no Windows, o menu de macros e de regex não fecha com outro programa na frente. Notas em [releases/v0.9.2.md](releases/v0.9.2.md).
- **0.9.1** (06/12/2026, publicada em 07/12/2026): Linux e Windows (em teste). Na checagem de preço travada (`Ctrl+Alt+D`), um clique no número abre o campo para digitar; a janela principal muda de tamanho pelas bordas; no Windows, a primeira versão que a 0.9.0 pode baixar sozinha. Notas em [releases/v0.9.1.md](releases/v0.9.1.md).
- **0.9.0** (06/12/2026): Linux e, pela primeira vez, **Windows**, em teste (`-portatil.exe` e `-instalador.exe`). Aba PoB2: compara um item com a build do Path of Building 2 instalado e busca upgrades no site de trade, simulando cada anúncio; figura do item na janela de preço; a pasta do jogo nas Configurações quando o Guia não a acha. Notas em [releases/v0.9.0.md](releases/v0.9.0.md).
- **0.8.0** (04/12/2026): só Linux. Mapas buscam no site de trade com os critérios da regex; checagem de preço com tudo marcado no `Ctrl+D` e os modificadores por tipo; ícone novo em vetor; overlays em janela comum onde não há `wlr-layer-shell` (GNOME, nunca testado lá); um valor estranho no `config.json` não leva mais a config inteira ao padrão. Notas em [releases/v0.8.0.md](releases/v0.8.0.md).
- **0.7.0** (03/12/2026): a primeira do app em **Rust**, só Linux (`.AppImage`, `.deb`, `.rpm`, `.tar.gz`). Craft em aba própria e fora do BETA, overlays redesenhados, checagem de preço com ícones e nomes em português e menos memória; Guias e Builds ocultas. Notas em [releases/v0.7.0.md](releases/v0.7.0.md).
- **0.6.0** (publicada, 30/11/2026): Simulador de Craft (BETA), app completo em português e inglês, tela de abertura transparente, ícones e imagens dentro do app, botão ! de problemas (administrador, atalho recusado, jogo não encontrado) e grande redução de memória. Notas em [releases/v0.6.0.md](releases/v0.6.0.md).
- **0.5.5** (publicada, 30/11/2026): aba Builds, Central de ajuda e engrenagem, aba Guias redesenhada com 3 guias novos, Discord no rodapé, selo da live corrigido (Cloudflare), F6 mais rápido e revisão completa de segurança e das regras da GGG. Notas em [releases/v0.5.5.md](releases/v0.5.5.md).
- **0.5.4** (publicada, 30/11/2026): auditoria GGG, detecção do jogo em cascata, aviso de atalho recusado, itens em português, F6 mais rápido. Notas em [releases/v0.5.4.md](releases/v0.5.4.md).
- **0.5.3** (publicada, 29/11/2026): checagem de preço completa, Regex e Mapas redesenhados, overlays padronizados.
- **0.5.0 a 0.5.2** (publicadas, 28–29/11/2026): Ferramentas, Economia, Mapas, Guias, nomes do jogo em português, OBS ao vivo sem imagens (notas em `docs/releases/`).
- **0.4.9 a 0.4.18**: números intermediários, sem Release própria (reunidos nas versões seguintes).

- **0.4.8** (no GitHub, sem Release): checagem de preço, ajustes finos da janela (faixa categoria/base, Trade em destaque, tiers T1 amarelo
  / T2 verde / T3 dourado, waystone sem nome nem iLvl, até 20 anúncios), correção dos limites de taxa por regra, foco do jogo preservado, overlays
  100% = antigo 80% (config v8). Junto, o que estava em 0.4.4 abaixo.
- **0.4.4 (agrupada na 0.4.8)**: Configurações refeitas com menu lateral e textos curtos; padrão visual único para telas de
  ajustes (`.set-row`, `.set-label`, `.set-ctrl`, `.set-group` em `styles.scss`), usado também em Campanha/Regex/Mapas › Ajustes;
  abas internas únicas (`.subtabs`, com ícones, em Campanha/Regex/Mapas) e margem lateral única (`--page-x`); textos do HUD e dos
  menus mais claros; escala de texto (`--fs-*`) e texto secundário mais claro; opção do selo do canal removida; "Tamanho dos overlays" saiu da
  Campanha e foi para Configurações › Overlays.

- **0.4.3** (publicada; inclui 0.3.9 a 0.4.3)
  - Campanha e Atos unificadas; Progressão em duas colunas com a paisagem do ato e faixa de progresso; Recompensas com os 32 bônus; Desempenho com fontes maiores.
  - Títulos repetidos removidos das páginas.
  - Regex "Criar" refeita (tudo visível, ícones, espadas/machados/armadilhas, "Marcar todas"); "Meus RegEx".
  - Menu rápido de regex só no estilo compacto, maior e sempre no mouse; menu de macros no mesmo padrão; aba Macros refeita.
  - Ajustes de cada função nas próprias abas; Configurações só com o geral; Segurança e Sobre reescritos.
- **0.3.8** (publicada): Map-info com caveiras/estrelas e abas; Regex minimalista; menu rápido F6; respawn e troca de personagem; opcional por área; dica do vendedor e recompensas de chefes no HUD; HUD sem `forward`; tamanho do texto do app; `publish-release.ps1` envia cópia do EXE.
- **0.3.5**: link do OBS que espelha as janelas do Guia (servidor local em 127.0.0.1 com chave).
- **0.3.4**: guia sem rascunho (Ato 4 e Interlúdios com chefes).
- **0.3.3**: abas Profit Calculator e Craft ("em breve"); selo Twitch/YouTube no rodapé; sem SignPath (o autor envia os EXEs à Microsoft); `release.yml` é só build manual de conferência.
- **0.3.2**: layout com navegação no topo; HUD e popups escalam com a resolução; segurar ESC abre o Guia; ícone na bandeja; atalhos padrão F5/F3.
- **0.3.0**: regex de vendedor; recompensas oficiais das missões (poe2db); morte não avança o guia.
- **0.2.0**: atualizador automático; chat macros; idioma do app e nomes do jogo (EN/PT).
- **0.1.0**: Act Tracker, HUD, cronômetro e CSV; Regex; Item info com omnikey; Map-info.

## O que o STATUS contava, de 02 a 09/12/2026

Movido do [STATUS.md](STATUS.md) em 09/12/2026, como estava (sem resumir), para ele voltar a ser curto. Os links
relativos continuam valendo: os dois arquivos estão na mesma pasta.

### Waystones da 0.5 conferidas no site de trade (06/12/2026), sem o jogo

A busca de Mapas → "Buscar no site de trade" achava 0 pedras-guia com o 013 marcado. Numa amostra de 60 pedras-guia
raras de tier 15 da Runes of Aldur (0.5), os outros 32 modificadores têm o mesmo texto e o mesmo id da `TRADE_STATS`;
o 013 (raros com modificador a mais), o 045 (projéteis) e o 046 (área de efeito) não aparecem em nenhuma da liga, embora
o poe2db ainda os liste. Os três viraram "de versões antigas" (`CURRENT_WAYSTONE_MODS`, em `gde-core/src/maps/mod.rs`) e o
modelo "Raros" ficou com a raridade de monstros e o pack size. O `map-mods.json` não mudou.

### Medido antes da 1.0 (noite de 02 para 03/12/2026, sem o jogo)

Todas as baterias passaram (testes, clippy, as 32 telas na bateria de captura, os comportamentos da abertura e dos overlays,
os pacotes `.deb` e `.tar.gz`). Tempos iguais aos de 01/12/2026. Uma otimização entrou: **as listas do site de trade não
ficam mais na memória** quando estão gravadas no disco. Com a checagem de preço ligada, a bandeja caiu de 50–69 para 28–39
MB e a janela aberta, ~25 MB; a primeira checagem da sessão leva +4 ms por lista. Números, o que não foi explicado e o que
ficou para depois (as capas de Guias e Builds, se as abas voltarem): [OTIMIZACAO.md](OTIMIZACAO.md).

### Overlays redesenhados em 03/12/2026, sem teste no jogo

A pedido, o HUD, o popup de item e de waystone, os menus de macros e de RegEx e os widgets de alarme e de nota seguem o canvas
"Overlays — redesenho", como a janela de preço já seguia o dela. O que mudou está em
[funcionalidades/visao-por-aba.md](funcionalidades/visao-por-aba.md), "Por cima do jogo". Dado novo: as teclas de voltar e
avançar a etapa vão no retrato do HUD (`prev_key`, `next_key`), para o aviso de tela cheia dizer quais são. Na lista aberta da
waystone, os modificadores de atenção também mudam de nota com um clique (antes ficavam fora dela). Conferido em captura, nos
dois idiomas; **nada foi usado dentro do jogo.**

### Aba PoB2: interface aprimorada (09/12/2026, na 0.9.4), sem teste no jogo

O desenho do canvas "PoB2 — interface aprimorada": a faixa da build no topo (números, resistências, "Trocar build"),
o "Antes de começar" sem PoB2 ou sem build, o Comparar em duas colunas com a figura do item e os últimos comparados, e o
Buscar upgrade com os slots da build em grade. Conferido em captura nos dois idiomas (`cargo run -p gde-ui --example
pob_aba`); o que muda: [releases/v0.9.4.md](releases/v0.9.4.md); como funciona:
[funcionalidades/comparador.md](funcionalidades/comparador.md).

### Aba PoB2: o comparador (C4) e a busca de upgrades (C5), 05/12/2026, sem teste no jogo

O PoB2 saiu de Ferramentas e virou uma aba própria, entre Craft e Economia, com duas subabas
([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md), "Andamento"):

- **Comparar:** a pasta do PoB2, as builds, o resumo e o "Testar um item" (colar o Ctrl+C do jogo). No jogo, o atalho
  `hotkeys.pobCompare` copia o item sob o mouse e mostra o **card** no lugar da janela de preço, com uma das quatro faixas
  (melhora, troca, quase igual, piora) e os números do PoB2; a tecla de novo no mesmo item mostra o outro slot. O popup de
  item ganhou "Na sua build" (Comparar no PoB2, Buscar upgrade).
- **Buscar upgrade:** o PoB2 calcula os pesos do slot, o site de trade devolve os anúncios (sem login: até 12
  modificadores numa busca de contagem, mais os atributos da build) e cada anúncio volta ao PoB2. Progresso, botão de
  parar, lista com o veredito, "Buscar por <preço>" e "Abrir em Comparar". Conferido com buscas de verdade (capacete e
  anel, sem 429) e em captura nos dois idiomas. Ajustes do mesmo dia: o preço com o ícone da moeda, o resumo dos filtros
  numa faixa com o botão "Mudar filtros", as setas de DPS e EHP pequenas e de traço, e os links da tela em cobre.
  **Armas** entraram no mesmo dia: as duas mãos do conjunto em uso, com a categoria tirada do item da mão (varinha busca
  varinhas; foco, focos). Conferido com o site (foco: 36 achados, 10 simulados, 10 melhoram).

Ficou para depois: a configuração da build (Item set, Tree set, Loadout), os perfis com código e o `pobb.in`, "Outra conta
do PoB2", exigir ou proibir modificador, "Avaliar uma busca sua", e frascos, patuás e joias na busca. **Nada foi
usado dentro do jogo** (a C6, com o mantenedor: [TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 9).

**Os documentos da C6 (05/12/2026):** como funciona em [funcionalidades/comparador.md](funcionalidades/comparador.md) (de
onde vem cada número, a regra do veredito, a busca e o que não é avaliado); a aba PoB2 e o card na ARQUITETURA, na
SEGURANCA, nas LIMITACOES, no README e na visão por aba; os créditos no NOTICE (o PoB2, as ideias da PR #2 do `upstream` e
o Rusty PoB, de quem nenhum código foi copiado) e na tela Sobre.

### A camada do Windows (05/12/2026), sem teste no jogo

A pedido, num Windows 11 de verdade e sem o jogo instalado (o que só o jogo mostra está em
[TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 8; o que entrou e as decisões, na Fase 4 do
[plano da migração](MIGRACAO_RUST.md)):

- **O crate `gde-win32`**, o único com `unsafe`, e a pasta `gde-platform/src/windows/`: foco do jogo pela cascata da 0.6.0,
  envio de tecla (`SendInput`), atalhos pelo `RegisterHotKey` só com o jogo em foco, o ESC tocado de leve devolvido ao jogo,
  as cópias do jogo pelo dono da área de transferência, o aviso de jogo como administrador, bandeja (`tray-icon`), som
  (`PlaySound`) e o idioma da primeira abertura (o do Windows).
- **Overlays:** o processo abre pelo `start_system` do Windows, e as janelas aparecem sem tirar o foco de quem está na
  frente, fora da barra de tarefas; a escala do app é dividida pela do Windows. Conferido com o exemplo `overlays`. Os
  menus de macros e de regex também não tiram o foco do jogo (06/12/2026): as teclas deles viram atalhos enquanto estão à
  vista. Lugar e tamanho vão em pixels de verdade pelo `gde-win32` (06/12/2026): com a escala acima de 100%, o HUD saía
  25% maior. Conferido com dois monitores de escalas diferentes (100%/125% e 150%/100%) pelo exemplo, e com o jogo na
  tela principal a 150% (a janela de preço). O jogo na outra tela, ainda não.
- **O `Client.txt`** pela busca da 0.6.0 (Steam, GGG e Epic em cada unidade local, com a pasta da Steam do registro).
- **O `.exe`:** a versão nas Propriedades do arquivo (`VERSIONINFO`) e o C runtime dentro (`crt-static`), o que acabou com
  o aviso `LNK4098` e com a dependência do `VCRUNTIME140.dll`. O `cargo xtask pacotes` gerou o portátil lá (59 MB), que
  abre, e em 06/12/2026 o instalador (30,5 MB, NSIS 3.13), depois de os caminhos do `.nsi` passarem a usar `\`.
- **Os dois `.exe` na Release (06/12/2026):** o `windows.yml` gera os pacotes, e o `release.yml` o roda junto com o do
  Linux e põe os seis no rascunho. Rodou na tag `v0.9.0`, a primeira Release com o Windows.
- **Conferido lá:** a instância única pelo named pipe, o `.exe` de release sem console, a aba PoB2 com o PoB2 da máquina
  (as builds no OneDrive, o caminho agora com uma barra só) e a comparação de um item pelo processo `--pob`.
- **O travamento na troca do idioma do teclado (06/12/2026):** a janela escondida do OpenGL do wgpu nunca respondia ao
  Windows e travava o Guia inteiro, até o "Sair". O wgpu agora vai sem o OpenGL (só Vulkan e DirectX 12). Reproduzido
  mandando o pedido de troca ao processo: com o OpenGL o Guia trava, sem ele não. O Alt+Shift com a janela do Guia na
  frente, ainda não (seção 8 do [TESTES_PENDENTES.md](TESTES_PENDENTES.md)).

### Fase 1 do plano feita (05/12/2026)

As sobras do corte ([MIGRACAO_RUST.md](MIGRACAO_RUST.md), "Fase 1"): o `scripts/i18n-do-ts.py` saiu (os `.lang` são a
fonte desde o corte; o script continua no git); as Actions do GitHub subiram para as versões do Node 24 (`checkout@v7`,
`cache@v6`, `upload-artifact@v7`, `download-artifact@v8`), **ainda sem rodar no GitHub**; e os "Fase N" da numeração
antiga nos comentários do código viraram nomes ("a camada Linux", "os overlays", "quando o Windows entrar").

### Dívidas técnicas pagas (05/12/2026)

As que não pediam decisão, achadas numa revisão do código depois da Fase 1:

- **A tela "em breve" das abas** era um braço do `match` que nenhuma aba alcançava (todas têm tela) e mostrava a numeração
  antiga das fases. Saiu, com as funções e as 18 chaves que só ela usava; a do Profit Calculator, dentro de Ferramentas,
  continua.
- **Os botões do cabeçalho** (Configurações, Ajuda, minimizar, esconder) ganharam o nome ao passar o mouse, como o
  `title` da 0.6.0. As três caixinhas de dica que existiam (ferramentas, Craft, Guias) viraram uma só, `widgets::tip`
  e `widgets::hint`. **Não conferido com o mouse.**
- **Referências ao plano antigo** ("§2 do plano", "§6"…, de um arquivo que não existe mais) apontam para o documento
  certo; "app atual", que quer dizer o app em Electron, virou "app em Electron" (285 trocas); um link quebrado na
  documentação do código; os `#[allow]` viraram `#[expect]`, que avisa quando a exceção deixa de ser necessária.
- **Documentos:** a CI e as Releases já rodaram no GitHub e as duas Releases têm AppImage (o LIMITACOES e o
  TESTES_PENDENTES diziam que não).

### PoB2 (Alpha), 04/12/2026, sem teste no jogo

Começo do comparador com o Path of Building 2 ([PLANO_COMPARADOR_POB2.md](PLANO_COMPARADOR_POB2.md), "Andamento"), no
"modo ponte": o Guia usa o PoB2 que o jogador instalou. A subaba nova acha o PoB2 (no Linux, o Rusty PoB do Flathub ou o
comum), lista as builds salvas nele e mostra o resumo que o PoB2 gravou em cada uma. Nunca lê o `Settings.xml` do PoB2,
que guarda o login do jogador. Conferido em captura nos dois idiomas, com o PoB2 desta máquina. Para o PoB2 fora das
pastas conhecidas, um campo **Pasta do PoB2** na mesma subaba (gravado em `pob.pobPath`, a chave da PR do `upstream`), que
vale no lugar da procura.

**O motor (Fase C2):** o crate `gde-pob` roda o PoB2 instalado num LuaJIT embutido (`mlua`, modo seguro), no processo
`guia-do-exilado --pob`, aberto só quando pedido, com prazo, reabertura depois de queda e fechamento quando parado. Carrega
uma build e compara um item (texto do jogo em inglês) em cada slot onde ele cabe, com os mesmos números do PoB2. O Lua só
lê arquivos pela cerca: a pasta do PoB2, sem `userdata/` e sem o `Settings.xml`; não grava nada. Conferido com o PoB2
0.23.1 desta máquina (`cargo run -p gde-pob --example avaliar`). O `.exe` do motor compila para Windows; não foi rodado.

### Corrigido em 02/12/2026, sem teste no jogo

Os defeitos achados na revisão dos documentos: a frase oficial da GGG na tela Sobre ([POLITICAS_GGG.md](POLITICAS_GGG.md),
ponto 6), o "Copiar item" do Craft, os textos que não batiam com o código, o "({code})" sem número, a cópia do preço no modo
atalho do sistema, as capas e a prévia soltas ao fechar a janela, entre outros. **O Flux mudou de regra:** troca todas as
resistências, como diz o texto do jogo, e não mais uma ([funcionalidades/craft.md](funcionalidades/craft.md)).

**Craft, pool por tipo de modificador** (a pedido, depois da revisão da checagem de preço): a pool, a busca, o tier e a
estrela das chances passaram a ser por tipo, não por família. Antes, numa varinha, o Fire, o Cold, o Lightning, o Chaos e o
Spell Physical Damage viravam uma linha só, e os tiers de cintos, amuletos e cajados saíam errados. A regra do jogo (um por
família no item) não mudou. Detalhes: [funcionalidades/craft.md](funcionalidades/craft.md), "Família e tipo".

**Checagem de preço, todos os prefixos e sufixos viram filtro** (a pedido, depois da revisão com a lista real do site): ~8%
das linhas eram só contadas como "não reconhecida(s)" (o "reduced" que o site escreve "increased", o número fixo no texto do
site, plural, "(Charm)", o "+4(3)", as relíquias), e 8 modificadores de armadura e arma achavam a versão global do site em
vez da "(Local)". Hoje 856 de 858 linhas acham; as duas que sobram o site não tem. O cliente em português traduz os
"reduzidos" pela frase oficial do PoE2DB. **Nenhuma busca com esses filtros foi feita no site de verdade.** Detalhes:
[funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "Do texto do item ao modificador do site".
