# Itens copiados do jogo

Texto que o Path of Exile 2 põe na área de transferência quando o jogador copia um item (Ctrl+C e
Ctrl+Alt+C). São itens **reais**, não escritos à mão: é contra eles que o `item.rs`, o `price.rs` e o
`maps.rs` são conferidos, em `../itens_reais.rs`.

São 37 itens e cobrem todas as classes que o app sabe tratar — armadura, as sete famílias de arma,
bijuteria, joia, frasco, patuá, relíquia, aljava, broquel, gema, gema bruta, moeda, essência, runa,
fragmento, tablet e waystone.

## De onde vieram

Da suíte de testes do **[Sidekick](https://github.com/Sidekick-Poe/Sidekick)** (licença MIT), outra
ferramenta companheira de Path of Exile e Path of Exile 2, em
`tests/Sidekick.Game.Parser.Tests/Poe2/Parser/`. Os textos foram copiados sem mudar uma vírgula —
inclusive o espaço sobrando no fim das linhas de `Sockets:`, que é como o jogo escreve.

Os itens em si são saída do jogo (© Grinding Gear Games), usados aqui como material de teste.

## Quais são, e de quando

A **data** é a do commit que acrescentou aquele item na suíte do Sidekick, ou seja, mais ou menos
quando ele foi copiado do jogo. Isso importa: o texto do item muda de patch para patch. Os dois
waystones de dezembro de 2025 são de um patch em que o waystone era escrito de outra forma, e foram
**os itens recentes que revelaram os defeitos** que os antigos não pegavam.

### Do jogo do mantenedor

Estes não vieram do Sidekick: foram copiados do jogo pelo mantenedor (Ctrl+Alt+C), na liga 1.0.

| Arquivo | Copiado em | O que exercita |
| --- | --- | --- |
| `lanca-rara-rune-edge.txt` | 31/12 | lança rara com 3 prefixos e 3 sufixos: com tudo marcado, a busca passava do limite do site para quem busca sem login; e a chance de crítico da arma, que o site guarda com dois ids |
| `anel-unico-ventors-gamble.txt` | 01/01/2027 | **a faixa com o `+` no máximo** (`+20(-40-+40)%`), que o leitor não entendia: as três resistências ficavam fora da busca de preço; e a faixa que passa pelo zero sem o `+` (`4(-25-25)%`) |

### Os recentes (junho a novembro de 2026)

| Arquivo | Copiado em | O que exercita |
| --- | --- | --- |
| `runa-voranas-carnage.txt` | 22/11 | `Item Class: Augment`, `Limited to: 1`, `Socket-bound (rune)`, texto de ambiente |
| `aljava-normal-nao-utilizavel.txt` | 22/11 | o aviso `You cannot use this item` **no lugar do nome**, com o nome na seção seguinte |
| `botas-unicas-knight-errant.txt` | 22/11 | base `Runemastered`, `Runic Ward`, exigência com `(unmet)` no meio, keystone sem número |
| `elmo-unico-ironride.txt` | 22/11 | cabeçalho `{ Corruption Enhancement — Mana }` e dois atributos exigidos com `(augmented)` |
| `botas-raras-loath-tread.txt` | 22/11 | raro com cabeçalho, defesa híbrida |
| `broquel-magico.txt` | 22/11 | `Block chance:` em minúsculas, `Grants Skill: Parry` depois do nível do item |
| `talisma-magico-lumbering.txt` | 22/11 | mágico com `Requires:` numa linha só |
| `fragmento-sacred-bloom.txt` | 22/11 | `Item Class: Map Fragments`, sem nível de item |
| `cinto-raro-gloom-lash.txt` | 21/11 | raro com cabeçalho e tier em todos os afixos |
| `cinto-unico-headhunter-corrompido.txt` | 15/11 | único corrompido, com melhoria, texto de ambiente e `Note: ~b/o` |
| `cinto-unico-headhunter-duas-vezes.txt` | 15/11 | **`Twice Corrupted`**, que o app não conhecia |
| `besta-rara-gloom-core.txt` | 08/11 | besta com cabeçalho em todos os afixos |
| `waystone-t15-barren-frontier.txt` | 31/10 | **o waystone de hoje**: oito mods com cabeçalho e tier |
| `waystone-t15-barren-resolve.txt` | 12/10 | o mesmo, com `Pack Size` sem o `Monster`, sem a linha `Waystone Tier:` e com uma faixa invertida (`29(30-25)%`) |
| `joia-unica-megalomaniac.txt` | 15/08 | cabeçalho `{ Enhancement }` **sem a palavra `Modifier`**, `Allocates Incendiary()` |
| `moeda-swift-alloy.txt` | 27/06 | moeda com `Stack Size: 6/10` |
| `armadura-rara-pain-guardian.txt` | 10/06 | Ctrl+Alt+C completo: implícito, profanado, prefixos, sufixos, criado, duas runas, `Runic Ward`, e `Requires:` com `(augmented)` no meio |
| `tablet-rara-voidtouched-invocation.txt` | 10/06 | **`Item Class: Tablet`**, no singular, e implícito de duas linhas |
| `tablet-unica-freedom-of-faith.txt` | 10/06 | tablet única |

### Os de dezembro de 2025

Continuam valendo para o que não mudou: exigências, propriedades, faixas de dano, raridade, gemas.

| Arquivo | Copiado em | O que exercita |
| --- | --- | --- |
| `patua-magico.txt` | 18/12 | patuá com implícito de condição (`Used when you become Stunned`) |
| `waystone-t13-putrid-navigation.txt` | 16/12 | patch antigo, e a linha sem número (`Area has patches of Ignited Ground`) que derruba a seção |
| `waystone-t1-forsaken-bearings.txt` | 04/12 | patch antigo: mods como linhas soltas, texto que não existe mais no jogo |
| `arco-raro-brood-fletch.txt` | 04/12 | bloco `Requirements:` em várias linhas, dano físico e de frio, dano por segundo |
| `besta-rara-blood-core.txt` | 04/12 | `Elemental Damage: 20-31 (fire), 2-91 (lightning)` — duas faixas na mesma linha |
| `arco-magico-classe-desconhecida.txt` | 04/12 | **`Item Class: Unknown`**, `Critical Strike Chance` (nome antigo), `Weapon Range` |
| `cajado-magico-ashen-staff.txt` | 04/12 | mágico sem cabeçalho de mod, com `(unmet)` na exigência |
| `bastao-raro-kraken-pillar.txt` | 04/12 | bastão (`Quarterstaves`) |
| `cetro-magico-rattling.txt` | 04/12 | cetro |
| `joia-rara-soul-bliss.txt` | 04/12 | joia rara |
| `reliquia-magica-urna.txt` | 04/12 | `Item Class: Relics`, sem seção de propriedades |
| `frasco-de-vida-magico.txt` | 04/12 | frasco: todas as propriedades são frases sem `:` |
| `gema-herald-of-ice.txt` | 04/12 | gema: linha de etiquetas sem `:`, dois `Requires:` e seções de descrição |
| `gema-bruta-uncut-skill-gem.txt` | 04/12 | gema bruta de habilidade |
| `gema-bruta-de-espirito.txt` | 04/12 | gema bruta de espírito |
| `essencia-of-enhancement.txt` | 04/12 | essência |

## Por que não vieram do jogo nesta máquina

O jogo roda aqui via Proton, mas copiar item exige jogar: entrar no mapa, achar a peça, apontar o
mouse. Os textos acima são do jogo de verdade e cobrem os casos que importam; se o autor copiar
itens dele mesmo, basta soltar o `.txt` nesta pasta e acrescentar as conferências.

**Falta ainda um item copiado de um cliente em português.** O que existe hoje é a tabela oficial de
textos do cliente em pt-BR (também do Sidekick, `data/poe2/pt/texts.json`), usada para conferir os
rótulos do `item/lang.rs`. O item em português do teste é montado com esses rótulos, não copiado de
um cliente de verdade.
