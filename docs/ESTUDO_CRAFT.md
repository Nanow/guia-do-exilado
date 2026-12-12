# Estudo: simulador de Craft (Craft of Exile 2)

> **Nota (02/12/2026):** este estudo é de 30/11/2026, anterior ao porte do app para Rust, e descreve o Craft of Exile 2
> daquela data. A bancada que nasceu dele está no app: começou em Ferramentas → Craft (BETA) e, desde 02/12/2026, é uma aba
> própria do cabeçalho, sem o BETA. O que ela faz hoje, de onde vêm os dados e o que falta:
> [funcionalidades/craft.md](funcionalidades/craft.md).

> **Decisões do autor (30/11/2026):** primeira fase só com o **emulador**; itens: corpo, arco, anel, amuleto, cinto, escudo; mostrar o **gasto em preço do poe.ninja** e contar as moedas; fica em **Ferramentas → Craft**; PoE2DB como fonte dos pesos, com cache, **sem aviso de "estimativa"**. O visual **não** deve parecer o do Craft of Exile: três colunas (Materiais · Item atual · Pool), **ícone da moeda grudado no mouse** e clique no item para aplicar (erro visível se não der). Implementação e o que falta: [funcionalidades/craft.md](funcionalidades/craft.md).

Estudo feito em 30/11/2026 sobre o **Craft of Exile 2** (`beta.craftofexile.com/?game=poe2`, versão "Beta 0.6", dados do patch 0.5.5.5),
para planejar o simulador de craft do Guia do Exilado. Na data do estudo, nada estava implementado; a fase 1 (o emulador) entrou
na 0.6.0 e foi portada para o app em Rust em 02/12/2026. Leia junto com [funcionalidades/guias.md](funcionalidades/guias.md) (o guia
"Craft básico" e a oficina didática).

> Regra de ouro do projeto: tudo que o simulador mostrar tem que existir **em português e em inglês** (REGRAS 4) e os nomes do jogo seguem o
> idioma do jogo (PoE2DB). Na época, a aba **Ferramentas → Craft** era um "em breve"; hoje a bancada de Craft é uma aba própria do cabeçalho.

## 1. O que é e como o site se organiza

Uma ferramenta única com três modos (o site juntou emulador e calculadora numa só tela):

| Módulo | Para que serve |
| --- | --- |
| **Emulador** | Escolhe uma moeda/método, passa o mouse no item e **clica para aplicar**. Tem desfazer (Ctrl+Z), contador de ações, gasto total e "últimas mudanças". |
| **Calculadora** | Monta **requisitos** ("quero Life tier ≤ 3 E Fire Res") e calcula a **chance por tentativa**, o **custo esperado** e a **confiança** para N tentativas. Botão "Simular este resultado" roda o método até dar certo e devolve o item resultante ao emulador. |
| **Simulador** | Cria um **fluxograma de passos** (cada passo = um método) com rotas condicionais, roda milhares de vezes e mostra custo médio, passos e distribuição. |
| Extras | **Inventário** (salvar itens), **Importar item** (cola o Ctrl+C do jogo ou link de pastebin/gist), **Dados** (navegar por itens e modificadores), **Comparar** patches, preços customizáveis (poe.ninja). |

Tela principal do emulador (de cima para baixo): **escolher base** (grupo → classe → base + iLvl) → **método** (abas) → **moeda** (+ versão Greater/Perfect + presságios)
→ **requisitos / cálculos** → **filtro por tags** → **lista de modificadores** (pool da base). O **cartão do item** fica fixo à direita.

## 2. Itens: grupos e classes

15 grupos, com as classes abaixo (o site tem 4934 itens e 16712 modificadores no total).

| Grupo | Classes |
| --- | --- |
| Body Armour | por atributo (BASE, DEX, DEX/INT, INT, STR, STR/DEX, STR/DEX/INT, STR/INT) + Grasping Mail |
| Boots / Gloves / Helmet | as mesmas 8 combinações de atributo |
| Offhand | Bucklers, Foci, Quivers, Shields (STR, STR/DEX, STR/DEX/INT, STR/INT) |
| One-Handed Weapon | Claws, Daggers, Flails, 1H Axes/Maces/Swords, Sceptres, Spears, Wands (e por elemento: Chaos, Cold, Fire, Lightning, Physical) |
| Two-Handed Weapon | Bows, Crossbows, Quarterstaves, Staves (e por elemento), Talismans, Trarthan Cannon, 2H Axes/Maces/Swords |
| Jewellery | Amulets, Belts, Rings |
| Jewel | Diamond, Emerald, Ruby, Sapphire e as 4 versões Time-Lost |
| Flask | Life Flasks, Mana Flasks |
| Charm | Charms |
| Relic | Large, Medium, Small |
| Tablet | Abyss, Breach, Delirium, Expedition, Irradiated, Overseer, Ritual, Temple |
| Waystone | LOW, MID, HIGH, UBER |
| Strongboxes | Arcane, Armourer, Blacksmith, Cartographer, Generic, Jewellers, Research |

Ao escolher a classe o site já escolhe uma base (configurável). O **iLvl** (padrão 100) filtra os tiers que podem aparecer.

## 3. Métodos (abas) e quando cada um está disponível

Abas: **Currencies (Moedas), Essences, Desecrate, Socketables, Temple, Fluxes, Generate, Misc** (nos anéis/amuletos "Socketables" vira **Catalysts**).
A disponibilidade depende da **base** e do **estado do item** (o site risca o que não dá para usar agora):

| Estado do item | Disponível | Riscado |
| --- | --- | --- |
| Normal | Transmutation, Alchemy, Vaal, Artificer's, quality (Scrap/Whetstone...), Vaal Infuser | Augmentation, Regal, Chaos, Exalted, Annulment, Divine, Fracturing; abas Essences, Desecrate, Socketables, Temple, Fluxes |
| Mágico | Augmentation, Regal, Alchemy, Essências (Lesser/Normal/Greater) | Perfect/Corrupted/Alloy; Desecrate |
| Raro (poucos mods) | Chaos, Exalted, Annulment, Divine, Vaal, Essences, Desecrate, Fluxes | Regal, Alchemy, Transmutation, Augmentation; Fracturing só com 4+ modificadores |

Restrições por classe (confirmadas no site):

| Classe | O que se pode usar |
| --- | --- |
| Armadura, arma, escudo | todas as moedas; qualidade por tipo (Scrap, Whetstone, Etcher...); sockets |
| Amuleto, anel | moedas + **Catalysts** (não há Essences/Desecrate marcado como disponível em todos os estados), **Vaal Catalysing Infuser** |
| Cinto | sem Transmutation (começa normal com implícito); moedas de raro |
| Waystone | só **Alchemy, Chaos, Exalted, Annulment, Divine, Fracturing, Vaal** (waystone não é mágico) |
| Flask | só **Vaal Orb** e **Glassblower's Bauble** (qualidade) |
| Charm | só **Vaal Orb** |
| Joia | moedas de mágico/raro (sem qualidade); extra pool **Emotions** (Distilled Emotions) |
| Tablet | Chaos, Exalted, Annulment, Divine, Fracturing, **Ancient Infuser**; Essences liberadas |
| Relic | praticamente só Generate/Misc (sem moedas listadas) |

## 4. Moedas e variações

- **Moedas**: Orb of Transmutation, Augmentation, Regal, Alchemy, Chaos, Exalted, Annulment, Divine, Fracturing, Vaal, Artificer's. Qualidade: Armourer's Scrap, Blacksmith's Whetstone, Arcanist's Etcher, Glassblower's Bauble, Gemcutter's Prism. **Vaal Infusers** (Armourer's/Blacksmith's/Catalysing/Ancient...) melhoram a qualidade acima de 20% com chance de corromper (5% por ponto acima de 20).
- **Greater / Perfect** de Transmutation, Augmentation, Regal, Chaos e Exalted: só rolam modificadores a partir de um nível mínimo (Greater ~35, Perfect ~50; o Transmutation Greater 44 e Perfect 70, como no guia Craft básico). Conferir os valores exatos por patch.
- **Textos das moedas** (tooltip): Chaos = remove um modificador aleatório e adiciona um novo; Annulment = remove um aleatório; Divine = rerrola os **valores**; Fracturing = trava 1 modificador aleatório de um raro com **4+ modificadores** (não dá para desfazer); Vaal = modifica o item de forma imprevisível e **corrompe**. Todas têm **tamanho de pilha 20** (Chaos/Exalted etc.) e **preço** (poe.ninja).

### Presságios (omens) por moeda

| Moeda | Presságios disponíveis |
| --- | --- |
| Alchemy | Dextral Alchemy, Sinistral Alchemy |
| Chaos | Dextral Erasure, Sinistral Erasure, Whittling |
| Exalted | Catalysing Exaltation, Dextral Exaltation, Greater Exaltation, Homogenising Exaltation, Sinistral Exaltation |
| Annulment | Dextral Annulment, Greater Annulment, Light, Sinistral Annulment |
| Divine | Sanctification, the Blessed |
| Vaal | Corruption |
| Desecrar | Abyssal Echoes, Dextral Necromancy, Putrefaction, Sinistral Necromancy, the Blackblooded, the Liege, the Sovereign |

Dextral/Sinistral = limitam o resultado a **sufixos/prefixos** (ou o lado a remover). Ainda faltam, no roadmap do próprio site, partes dos presságios na **calculadora** (mas já existem no emulador). Presságios de Regal/Augmentation **não foram vistos** neste estudo: conferir.

## 5. Essências, profanação, fluxos e outros

- **Essências** (abas por nível): **Lesser, Normal, Greater, Perfect, Corrupted, Alloy**. Tipos: Body, Enhancement, Ruin, Infinite, Insulation, Thawing, Grounding (e Seeking só na Perfect); **Corrupted**: Hysteria, Delirium, Abyss; **Alloy**: Expansive, Cyclonic, Sovereign. Num item **mágico** valem Lesser/Normal/Greater (mágico → raro com 1 modificador garantido); **Perfect/Corrupted/Alloy** ficam riscadas (vão em raros: a Perfect remove e adiciona com garantia). Cada essência garante um modificador que depende da **classe** do item (aparece na pool "Essence"); "Essence of the Abyss" adiciona "Bears the Mark of the Abyssal Lord".
- **Desecrate (profanar)**: ossos **Ancient Rib, Gnawed Rib, Preserved Rib** (a Gnawed fica riscada num item de iLvl alto) + presságios acima. Cria um modificador **não revelado** que depois é revelado (**Misc → Reveal**), com a escolha entre opções dos lordes do Abismo (**Amanamu, Kurgal, Ulaman**). Pode ser feito em item corrompido.
- **Fluxes**: Blazing, Chilling, Crackling, Void.
- **Socketables**: Runas (Lesser/Normal/Greater/Perfect/Special: Adept, Body, Charging, Desert, Glacial, Inspiration, Iron, Mind, Rebirth, Resolve, Robust, Stone, Storm, Tempered, Vision, Ward...), **Soul Cores** (Atmohua, Cholotl, Citaqualotl, Jiquani, Tacati, Ticaba, Zantipi...), **Idols** (Fox, Hawk, Panther, Rabbit, Stoat, Idol of Eramir/Maxarius, Carved Cunning/Majesty/Mischief...), Thesis, Legacies, Astrid's Creativity, Serle's Triumph e as runas únicas. Só com o item com **soquetes**.
- **Catalysts** (anel/amuleto), **Orbs of Sacrifice** (Yaomac, Kopec, Kamasa, Yugul), **Abyssal Eye**, **Temple** (crafts do templo), **Misc → Reveal**, **Generate** (gera item Normal/Mágico/Raro aleatório para começar).
- **Editar item**: raridade, valores, iLvl, qualidade, corromper, espelhar, dividir (split), santificar, strands, intangibilidade, soquetes. **Editar modificador**: valores, fraturar, ver dados brutos, remover, profanar, marcar como crafted.

## 6. Pools de modificadores (o coração do cálculo)

Para cada base o site lista **Prefixos** e **Sufixos** com as colunas **Tiers · iLvl · Peso · Type % · Weight %**. Conferido num arco:
prefixos somam **44755** (45,19% do total) e sufixos **54275** (54,81%); o "Weight %" de cada modificador é `peso / (pesoPrefixos + pesoSufixos)` e o "Type %" é `peso / pesoDoLado`.

Pools por origem (a mesma base mostra várias seções, uma por origem):

| Seção | Aparece em | Observação |
| --- | --- | --- |
| **Base** (explícitos) | tudo | os pesos "normais" |
| **Desecrated** | armas, armaduras, anéis, amuletos, cintos, joias | marca o lorde (Amanamu/Kurgal/Ulaman); sem peso (escolha) |
| **Essence** | armas, armaduras, joias bijuteria | o que a essência garante por classe; inclui "Mark of the Abyssal Lord" |
| **Perfect Essence / Alloy** | armaduras (poe2db) | só o 1 tier |
| **Otherworldly / Genesis Tree** | anéis, amuletos, cintos | mecânicas novas da liga (pesos baixos 1–8) |
| **Soul / Chronomancy / Destruction / Decay / Marksman / Berserking** | corpo, armas | pools de liga; **pesos reunidos pela comunidade** (Krakenbul), não dos arquivos do jogo |
| **Emotions** | joias | Distilled Emotions |
| **Corrupted implicits / Vaal enchantments / Orb of Sacrifice** | itens corrompíveis | implícitos pós-corrupção |

Regras de cálculo observadas (e conhecidas do jogo, a conferir no jogo antes de publicar):
1. Só entram modificadores cujo **iLvl mínimo ≤ iLvl do item** e cujo **grupo (família) ainda não está no item** (um grupo por item).
2. Só há **3 prefixos e 3 sufixos** em raro (1 e 1 em mágico). Quando um lado está cheio, só o outro é sorteado.
3. Cada **tier** tem seu peso; a chance de um grupo é a soma dos pesos dos seus tiers elegíveis (por isso o site mostra a coluna "Tiers" e expande os tiers ao clicar).
4. Greater/Perfect, essências e presságios **filtram** a pool (nível mínimo, lado, grupo "Desecrated"...).
5. Waystones, tablets, relics, charms e flasks têm **pesos pequenos e iguais** (1, 2, 3...), ou sem peso.
6. Alguns modificadores só existem em itens **normais/mágicos/raros** ("rare only") ou são **ocultos** (Quantity, Rarity, Pack Size em waystones).

## 7. Calculadora

- **Grupos de requisitos**: tipo **E (And) / OU (Or) / NÃO (Not)**, "Matches" (todos ou parcial), cada requisito = um modificador (com selo PREFIX/SUFFIX), **Tier** (qualquer, ≤ N) ou **valor**, e consultas de **afixos abertos** (prefixo/sufixo).
- **Saída**: *Success chance* ("77% — 1 de 2 tentativas"), *Expected costs* (ex.: "2 Chaos Orb"), *Confidence* (75% para N tentativas, editável). Etapas visíveis: validar setup, rodar método, estados iniciais, combinações de sucesso, permutações.
- **Filtro por tags** (Ailment, Armour, Attribute, Aura, Caster, Chaos, Cold, Critical, Curse, Damage, Elemental, Energy Shield, Evasion, Fire, Life, Lightning, Mana, Physical, Resistance, Speed... e os "Non-"). Busca de modificadores aceita **regex**.

## 8. Simulador

Fluxograma de **passos** (arrastados do painel esquerdo). Cada passo: *ação* (nenhuma ou um método), **o que fazer se não houver rota válida** (Restart / Loop / End = sucesso) e **ordem de prioridade das rotas**. **Rotas** têm condições ("Passthrough" ou "Conditions" avaliadas contra os requisitos); há atalhos "voltar ao início" (casa) e "fim = sucesso" (bandeira). Parâmetros: geração **real-time / fixa / debug**, custo-base, quantos itens guardar, tabelas de distribuição. Resultado: custo médio, custo por item bem-sucedido, melhor/pior craft, tabela de uso de moedas. Roadmap deles: pesos somados, falha-adiante, presets, valores além de tiers.

## 9. De onde vêm os dados (e o que podemos usar)

- O Craft of Exile **não tem API** ("no plans") e diz **não ser afiliado à GGG**. Os pesos do PoE2 vêm de **Krakenbul + Prohibited Library (Discord)** e a extração dos dados do jogo, de **pathofexile-dat (SnowsMe)**; preços do **poe.ninja**.
- **Não copiar dados nem código do Craft of Exile** (são trabalho do autor deles). Integração oficial que eles oferecem: `https://beta.craftofexile.com?game=poe2&eimport=<texto do item>` (o popup de item do Guia abre o Craft of Exile com o item copiado, pelo endereço `https://www.craftofexile.com/?game=poe2&eimport=`).
- **PoE2DB** (já creditado e usado no app) traz a mesma informação por classe: página `poe2db.tw/us/<Classe>` (ex.: `Body_Armours_str`) com as seções **Base Prefix/Suffix, Desecrated, Essence, Perfect Essence/Alloy, Augment, Bonded, Corrupted, Orb of Sacrifice, Vaal Orb Corrupted Enchantment**, e a coluna *Crafting Tag / Tiers / iLvl / Weights* (ex.: "+# to maximum Life: 13 tiers, iLvl 80, peso 13000", idêntico ao Craft of Exile). Também há `/pt/` para os nomes em português.
- **Plano de dados**: um script lê as páginas de classe do PoE2DB e gera um arquivo por classe, carregado **sob demanda**. Foi feito assim. Hoje é o comando `craft` do `gde-importar` (até 11/12/2026, o `scripts/importar-craft-poe2db.py`, porte do script em Node do app antigo): lê `/us/` e `/pt/`, com pausa de 1,5 s entre pedidos e as páginas guardadas numa pasta de cache fora do projeto, e grava `assets/data/craft/<Slug>.json`, que vão embutidos no executável (só a classe aberta é lida). Os valores de cada tier vêm na própria página de classe (o JSON `ModsView`), sem as páginas de modificador. A conferência dos termos de uso do PoE2DB não ficou registrada.
- **Ícones**: a decisão de poder usar imagens da GGG é de 29/11/2026. Hoje os ícones dos materiais vêm do **poe.ninja** (13 categorias, entre elas Currency, Essences, Runes, SoulCores, Idols, Abyss = ossos e Ritual = presságios), baixados pelo `cargo run -p gde-importar -- icones` para `assets/icons/ninja/`, com o mapa nome → arquivo em `assets/data/icons.json`; as três alloys que o poe.ninja não lista vêm do PoE2DB (`assets/icons/misc/`). Tudo vai embutido no executável. O que não tem ícone aparece só com o nome: o app em Rust **não** busca a imagem no `web.poecdn.com`.

## 10. Proposta para o Guia do Exilado

**Onde fica:** aba **Ferramentas → Craft** (na época, "em breve"). Layout responsivo (REGRAS 4b), tema escuro/cobre, só os tokens do `gde-ui`.

**Fases:**

1. **Emulador** (mínimo útil): escolher grupo/classe/base/iLvl, abas Moedas + Essências + Profanar + Gerar, cartão do item, desfazer, contador/gasto (preço do poe.ninja), lista de modificadores com peso/chance. Começar por **armadura (corpo/elmo/luva/bota), escudo, arcos/armas principais, anel/amuleto/cinto**.
2. **Calculadora**: requisitos E/OU/NÃO, chance por tentativa, custo esperado, confiança.
3. **Simulador** (fluxograma): só depois que as fases 1–2 estiverem boas.
4. **Importar o item do jogo** (Ctrl+Alt+C; o leitor do item copiado já existe, em `crates/gde-core/src/item/mod.rs`) para começar o craft com o item de verdade; **salvar** itens (inventário local).

**Diferenciais do Guia:** funciona **em português e em inglês** (nomes e textos dos modificadores), integra o **item copiado** e o **preço** do próprio app, e conversa com o guia "Craft básico".

**Cuidados:**
- É uma **estimativa**: os pesos vêm de dados extraídos e de levantamentos da comunidade; avisar na tela e creditar as fontes (PoE2DB, poe.ninja; citar o Craft of Exile como referência de estudo, sem copiar dados). O autor decidiu **não** pôr o aviso de estimativa (ver o topo).
- Regras mudam a cada patch: guardar a versão do patch nos dados e mostrar na tela. Não foi feito: os dados guardam só a data da importação (no `index.json`), e a tela não mostra o patch.
- Sem ler tela/memória e sem automação: o simulador é 100% local e não toca no jogo (nada de teclas).
- Performance: carregar a pool **só da classe aberta**; cálculo pesado (permutações, simulações de milhares de execuções) em **Web Worker** para não travar a janela. No app em Rust não há Web Worker: as classes vêm embutidas e só a aberta é lida, e a única conta pesada (os 4.000 sorteios do painel de chances) roda só quando a escolha muda.

**Onde chegou (02/12/2026):** a fase 1 está feita, com 43 classes, mas sem a aba Gerar. Da fase 2 existe o painel de chances
(chance por uso, usos em média, chance em 5, 10 e 20 usos), sem requisitos E/OU/NÃO, custo esperado nem confiança. As fases 3 e 4
não existem. Detalhes: [funcionalidades/craft.md](funcionalidades/craft.md).

## 11. Perguntas para o autor (antes de implementar)

Respondidas pelo autor em 30/11/2026: ver as decisões no topo.

1. Começar só pelo **emulador** (fase 1) e entregar, ou já planejar a calculadora junto?
2. Quais **itens** primeiro (sugestão: corpo, arco, anel, amuleto, cinto, escudo)?
3. **Preços**: usar o poe.ninja já integrado (mostrar gasto em Exalted/Divine) ou só contar as moedas?
4. O Craft ocupa a aba **Ferramentas → Craft** ou ganha uma **aba própria** no menu principal?
5. OK usar o **PoE2DB** como fonte dos pesos (com crédito e cache), deixando claro que é estimativa?
