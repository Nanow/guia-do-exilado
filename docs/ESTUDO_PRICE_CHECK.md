# Estudo: checagem de preço (Exiled Exchange 2)

> **Nota (02/12/2026):** este estudo é de antes do porte para Rust; foi escrito quando o Guia era Angular + Electron. O que
> ele diz do Exiled Exchange 2 continua valendo (os arquivos `.ts` citados são do EE2, que é em TypeScript). O que falava da
> nossa implementação foi corrigido abaixo. Como a checagem de preço funciona hoje:
> [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md) e os módulos `price`, `price::check` e `price::tip` do
> `gde-core`, `trade`, `gate` e `http` do `gde-net`, e `price.rs` e `overlays/price.rs` do `gde-ui`.

Resumo do que o [Exiled Exchange 2](https://github.com/kvan7/Exiled-Exchange-2) (EE2, licença MIT, fork do Awakened PoE Trade) faz e
de como fazer a nossa versão. Código lido em `_referencia/Exiled-Exchange-2` (pasta fora do projeto, commit `cca3066`). Nenhum
código do EE2 foi copiado para cá; os dados de runas (`assets/data/augments.json`) derivam dos dados dele, com o crédito no
[NOTICE.md](../NOTICE.md).

## 1. Como o EE2 funciona (resumo em um parágrafo)

O jogador aperta uma tecla; o app manda **um Ctrl+C** ao jogo e lê o texto do item na área de transferência. Esse texto vira um
objeto (`ParsedItem`); a partir dele o app monta **filtros editáveis** (tipo, ilvl, qualidade, mods com faixa mín–máx, pseudo-mods
somados). O jogador marca/desmarca e o app faz a busca na **API de trade do site da GGG** (`/api/trade2/...`), mostra os anúncios mais
baratos e, para itens comuns (moedas, cartas, waystones), usa o **poe.ninja** para um preço de referência. Tudo roda num overlay.

## 2. Peças e como cada uma funciona

### 2.1 Captura do item
- EE2: `uiohook-napi` simula Ctrl+C (com o "Ctrl+Alt" quando quer mods avançados), espera o texto aparecer na área de transferência
  (poll a cada 48 ms, limite de 500 ms), restaura o que havia antes (opcional, até 120 ms depois).
- No Guia (hoje, em Rust): a checagem de preço tem **tecla própria** (`Ctrl+D` e `Ctrl+Alt+D`), separada da omnikey. Cada aperto
  manda um Ctrl+Alt+C pelo teclado virtual do Guia (`/dev/uinput`, `crates/gde-platform/src/linux/keyboard.rs`), soltando antes a
  tecla do atalho. A leitura espera uma cópia nova do lado do jogo (contada pelo XFixes do XWayland, sem ler nada) e só então lê,
  com o jogo em foco; sem a contagem, lê 220 ms depois; desiste em 1,5 s. O que havia antes na área de transferência **não** é
  restaurado. Detalhes em [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md).

### 2.2 Parser do item (`renderer/src/parser/Parser.ts`, ~2.300 linhas)
- Divide o texto em seções por `--------`; uma lista de parsers (`parseGem`, `parseArmour`, `parseWeapon`, `parseMap`/waystone,
  `parseModifiers`, `parseSockets`…) consome cada seção no máximo uma vez.
- Acha o item no banco (`items.ndjson`: nome, base, categoria, ícone, tags de trade) e, quando não acha, tenta pela tradução ou pelos
  dados da própria API de trade.
- Os mods são ligados ao **id de stat do trade** (`explicit.stat_2582079000`) por *matchers* de texto com `#` no lugar dos números
  (`stats.ndjson`). Se o texto vem do cliente em português, isso é resolvido pelo `stats.ndjson` da língua (ver 2.4).
- Detecta o idioma do cliente pelas linhas `Item Class:` / `Rarity:` (em PT: `Classe do Item:` / `Raridade:`).
- No Guia: na época do estudo, o parser do item (`item-parser.ts`) não ligava mods a ids de trade, e essa era a maior peça que
  faltava. Hoje o item é lido por `crates/gde-core/src/item/mod.rs` e a ligação texto → id é do `crates/gde-core/src/price/mod.rs`
  (`PriceData`, com `#` no lugar dos números, montado a partir da lista `/api/trade2/data/stats`). O item do cliente em
  português (reconhecido pelo `Classe do Item:`) é traduzido para o inglês antes, com as listas do `br.pathofexile.com`
  (`crates/gde-core/src/item/lang.rs`).

### 2.3 Filtros (`price-check/filters/`)
- `create-item-filters.ts` (tipo/ilvl/qualidade/sockets/corrupted/etc.) e `create-stat-filters.ts` (um filtro por mod).
- Regras de padrão: mods explícitos só vêm **marcados se forem tier ≤ 2**; implícitos/enchant sempre marcados; a faixa vem do roll
  com uma **pequena folga** (`searchStatRange`, % configurável) para achar itens parecidos, em vez do valor exato.
- **Pseudo-mods** (`filters/pseudo/`): somam resistências elementais, vida, atributos, etc. num filtro único (`pseudo.pseudo_…`).
- O jogador ajusta tudo na janela; o botão pesquisa de novo.
- No Guia a regra de padrão é outra: **nenhum mod vem marcado**, só os pseudo-mods (resistência elemental, resistência a caos e
  vida), algumas propriedades e, em únicos com até 3 mods, todos. A folga é a "Folga dos filtros" (10% de fábrica). Lista
  completa em [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md).

### 2.3.1 Corpo da busca (`createTradeRequest`, ~700 linhas)
```json
{ "query": { "status": {"option": "securable"}, "name": "...", "type": "...",
             "stats": [{"type":"and","filters":[{"id":"explicit.stat_123","value":{"min":10},"disabled":false}]}],
             "filters": { "type_filters": {...}, "equipment_filters": {...}, "misc_filters": {...},
                          "trade_filters": {"filters": {"price": {"option": "exalted"}}} } },
  "sort": { "price": "asc" } }
```
`listingType`: `securable` (padrão: instant buyout + online), `available`, `online`, `any`. Há `collapse` (agrupa vendedores) e `indexed`
(listado há quanto tempo).

### 2.4 Dados do jogo (`dataParser/`, Python)
- Baixa do próprio site (`/api/trade2/data/filters|stats|items|static`, com `cloudscraper` por causa do Cloudflare) **em cada idioma**
  (inclusive `br.pathofexile.com` para português), cruza com as tabelas do jogo (tiers, tags) e gera `items.ndjson` (~1,7 MB) e
  `stats.ndjson` (~0,9 MB) por língua. O repositório já traz o resultado pronto em `renderer/public/data/pt/` (MIT).
- Para nós, a ideia era gerar um pacote próprio a partir desses endpoints, sem a parte das tabelas do jogo (que só dá tiers — o
  tier já vem do Ctrl+Alt+C que lemos). **Como ficou:** o Guia não gera pacote. Baixa do site, na hora, as listas
  `/api/trade2/data/stats`, `items` e `static` (sem `filters` e sem `cloudscraper`), guarda por 12 h em
  `~/.config/guia-do-exilado/price-data/` e, para o cliente em português, baixa as mesmas listas do `br.pathofexile.com`.

### 2.5 Chamadas ao site da GGG (`trade/pathofexile-trade.ts`, `common.ts`, `proxy.ts`)
| Chamada | Uso |
| --- | --- |
| `GET /api/trade2/data/leagues` | ligas disponíveis |
| `POST /api/trade2/search/{liga}` | cria a busca → `{id, result:[ids], total}` |
| `GET /api/trade2/fetch/{id1,id2…(até 10)}?query={id}` | detalhes dos anúncios (preço, vendedor, data, status) |
| `POST /api/trade2/exchange/{liga}` | mercado de moedas/itens "bulk" (`have`/`want`) |

- Tudo passa por um **proxy no processo principal** (`net.request` do Electron, com cookies da sessão, só para hosts da lista
  branca: sites da GGG, `poe.ninja`, `poeprices.info`, o servidor do autor do EE2). O renderer não fala direto com a internet.
- **Rate limit** (parte mais importante): `RateLimiter` de janela deslizante; a cada resposta lê `x-rate-limit-rules`,
  `x-rate-limit-<regra>` e `-state` e **ajusta os limites do cliente** ao que o servidor informa (somando uma folga
  `apiLatencySeconds`). Se a espera estimada passa de **1,5 s**, **não enfileira**: mostra "Tente de novo em N segundos".
  Valor inicial: 1 requisição a cada 5 s por tipo (search/fetch/exchange).
- **Cache** de 300 s por busca (hash da consulta) e por lote de ids; invalida quando muda a moeda base.
- Busca e fetch: 1ª busca → primeiros 20 resultados (2 fetchs em paralelo) → depois sob demanda, em lotes de 10, até 100.
  Agrupa anúncios repetidos do mesmo vendedor.
- **Atraso artificial de 900 ms** antes de mostrar a lista (`artificialSlowdown`): evita rajada de buscas ao passar o mouse.
- Preço normalizado: converte a moeda do anúncio para a "moeda núcleo" (Exalted/Chaos) e Divine usando o poe.ninja.
- **No Guia** (`crates/gde-net/src/trade.rs`, `gate.rs`, `http.rs`): sem proxy e sem cookies; os pedidos saem do processo do app,
  com lista fechada de hosts (`www.pathofexile.com`, `br.pathofexile.com`, `poe.ninja`), sem seguir redirecionamento, e com o
  `User-Agent` `GuiaDoExilado/<versão>`. Os limites seguem o modelo do EE2 (cada regra com a própria lista, ajuste pelos
  cabeçalhos com 1 s de folga, espera acima de 1,5 s vira aviso), mas começam com os limites conhecidos do site, não com 1 a
  cada 5 s. Cache de 5 min para busca, anúncios e câmbio. Só os primeiros 20 anúncios, sem "mais". **Sem o atraso de 900 ms**
  (nem na 0.6.0, nem no Rust): a lista aparece quando a primeira página chega. A rajada é evitada de outro jeito: não há busca
  ao passar o mouse, mexer num filtro não busca, e o mesmo atalho é ignorado por 1,2 s depois de a janela abrir.

### 2.6 Preços de referência (`background/Prices.ts`, poe.ninja)
- Moedas, fragmentos, cartas, gemas, únicos: preço vem do **poe.ninja**, taxas de câmbio (`rates`), histórico (sparkline).
- **Atenção:** o EE2 **não chama o poe.ninja direto**: lê `api.exiledexchange2.dev/proxy/<liga>/overviewData.json`, um servidor do
  autor do EE2 que agrega o poe.ninja e serve JSON compacto (+ `namespaceMap.json`, `item-drop.json`). Dependemos de algo assim ou
  falamos direto com o poe.ninja (ver riscos).
- Atualiza a cada 31 min e só se o jogador pediu preço nos últimos 20 min.
- **No Guia:** o poe.ninja é chamado direto (`/poe2/api/economy/exchange/current/overview` e `/poe2/api/data/index-state`), sem
  servidor no meio, com cache de 30 min. Na checagem de preço, só quando o jogador pede, mais o aquecimento 4 s depois de abrir
  o app (a aba Economia e a bancada de Craft também o leem; ver [PRIVACIDADE.md](PRIVACIDADE.md)).

### 2.7 Previsão de raros (`price-prediction/poeprices.ts`)
- Envia o **texto do item em base64** ao `poeprices.info` (modelo de ML) e mostra faixa de preço + confiança. Opcional. (Obs.: um comentário no código do EE2 indica
  que o poeprices.info ainda não suporta PoE 2.) **Descartar:** manda o texto do item a um terceiro.
- **Como ficou:** descartado. No lugar, o Guia mostra uma estimativa feita no próprio app (mediana e faixa dos anúncios mais
  baratos que o site já devolveu), só para raros.

### 2.8 Janela e atalhos
- Overlay único em tela cheia (Electron), com widgets; atalhos: `Ctrl+D` (fecha ao tirar o mouse), `Ctrl+Alt+D` (fixa), `Alt+W` (wiki).
- Janela de preço: seção de filtros à esquerda/centro, resultados embaixo; busca "exata" e "relaxada" (só base/categoria).
- Item editor (adicionar runas/augments e ver o efeito no preço), liga de itens relacionados, links "abrir no site de trade".
- **No Guia:** cada overlay é uma superfície própria do `wlr-layer-shell`, no processo dos overlays. A janela de preço e a prévia
  do anúncio são duas superfícies, e a janela nunca pede o teclado. Os mesmos dois atalhos (`Ctrl+D` e `Ctrl+Alt+D`); o editor
  de runas, os itens parecidos do poe.ninja e o "Trade ↗" (abrir no site) existem.

## 3. Licença e política

- **EE2 é MIT** (© 2020 Alexander Drozdov, fork de Awakened PoE Trade): podemos usar ideias e até trechos desde que mantenhamos o
  aviso de copyright e os créditos, igual fazemos com o Exile-UI. O `NOTICE.md` já tem o EE2 e o Awakened PoE Trade, com o aviso
  de copyright, e Configurações → Sobre e créditos cita o EE2 como modelo da checagem de preço.
- O **AI_POLICY.md do EE2 só vale para contribuições ao repositório deles** (proíbe colar código gerado por IA lá). Não nos
  impede de estudar nem de escrever o nosso, mas **evitamos copiar blocos**: a implementação é nossa, no nosso estilo (era
  Angular e serviços; hoje é Rust, nos crates `gde-core`, `gde-net` e `gde-ui`), usando o EE2 como referência de comportamento.
- GGG: o FAQ do EE2 resume a regra usada pela comunidade: **uma ação no servidor por tecla**, sem mexer no cliente do jogo. A busca de
  preço é uma requisição ao **site** (não ao servidor do jogo), uma por aperto de tecla, respeitando os rate limits informados
  nos cabeçalhos. Não há aprovação oficial de nenhum app. Isso está na [SEGURANCA.md](SEGURANCA.md) e, o que vai pela rede, na
  [PRIVACIDADE.md](PRIVACIDADE.md).

## 4. O que muda para o Guia

| Antes da checagem de preço | Com ela (como ficou) |
| --- | --- |
| "O programa não envia dados a lugar nenhum" | Envia **a consulta de busca** (filtros/mods do item) ao site da GGG e consulta o poe.ninja. Precisava de **tecla própria**, **aviso** e **opção de desligar**: tem tecla própria e opção de desligar (Configurações → Preço); o aviso ficou na `PRIVACIDADE.md`, e a tela de Preço não tem aviso próprio |
| Overlay HUD/popups só leem | A janela de preço é o primeiro overlay com rede, mas quem pede é o processo do app (`gde-net`, lista fechada de hosts); o processo dos overlays só desenha e devolve os cliques |
| Nome dos itens/mods em inglês (cliente EN) | A ligação texto → id usa a lista de stats do site; o item do cliente em português é traduzido para o inglês antes, com as listas do `br.pathofexile.com` |

## 5. Proposta de arquitetura (de antes) e onde cada peça ficou

A proposta foi escrita para o app em Electron. A coluna da direita diz onde cada peça está no app em Rust.

| Proposta | No app em Rust |
| --- | --- |
| **Processo principal:** `trade-client.cjs`, com `net.request` só para uma lista de hosts (GGG e poe.ninja), `User-Agent` claro do app, cookies de sessão, leitura de `x-rate-limit-*`, fila com limite e "tente em N s", cache de 5 min | `crates/gde-net/src/trade.rs` (cliente e cache), `gate.rs` (limites) e `http.rs` (transporte `ureq` com rustls e a lista de hosts). Porte do `electron/trade.cjs`. `User-Agent` só com o nome e a versão; **sem cookies** |
| Cache em disco do pacote de dados (stats/items/static da língua), atualizado quando a versão do jogo/liga muda | `price-data/trade-data-en.json` e `trade-data-pt.json`, guardados por **12 h** (não olha a versão do jogo nem a liga) |
| **Angular:** `core/trade-data.service.ts`, que carrega `stats`/`items`/`static` e indexa os matchers (`# to maximum Life` → ids) | `PriceData`, em `crates/gde-core/src/price/mod.rs` |
| `core/price-check/`: `item-to-query.ts` (item → filtros padrão), `pseudo.ts` | `crates/gde-core/src/price/mod.rs` (o plano de busca, os pseudo-mods e os corpos da busca e do câmbio) |
| `trade.service.ts` (search → fetch, agrupamento) | A sequência em `crates/gde-ui/src/price.rs`; as linhas e o agrupamento em `crates/gde-core/src/price/check.rs` |
| `ninja.service.ts` (preço de referência), `currency.ts` (conversão Exalted/Divine/Chaos) | O pedido ao poe.ninja no `gde-net`; a referência e a conversão em `crates/gde-core/src/price/check.rs` |
| Overlay `#/price`: janela do item (mesmo visual do popup de item) + filtros + lista | `crates/gde-ui/src/overlays/price.rs`, no processo dos overlays, e a prévia do anúncio (`crates/gde-core/src/price/tip.rs`) |
| Aba **Preço** (ajustes, liga, moeda núcleo, histórico de buscas) | Sem aba própria: **Configurações → Preço** (liga, tipo de anúncio, folga dos filtros, moeda dos preços baixos, vendedor e os dois atalhos). **Sem histórico de buscas** |
| **Atalhos:** tecla própria (sugestão `Ctrl+D`, a mesma do EE2), opção "fixar janela" | `Ctrl+Alt+D` (fecha sozinho) e `Ctrl+D` (sem fechar sozinho); trocados em 09/12/2026 |

## 6. Plano em fases

1. **Base:** liga + pacote de dados (stats/items) + `trade-client` com rate limit + preço **de moeda/fragmentos/cartas** pelo mercado de
   moedas (`/exchange`, não precisa de filtros) e pelo poe.ninja. Resolve "quanto vale isso?" para o que mais se usa.
2. **Itens únicos e gemas:** busca por nome/base + ilvl/qualidade/nível; lista de anúncios.
3. **Raros e mágicos:** filtros por mod (ligação texto→id), faixas com folga, pseudo-mods (resistências, vida, atributos), tier.
4. **Waystones:** juntar o preço ao Map-info que já temos.
5. **Extras:** item editor (runas), histórico de preço (sparkline), links para o site de trade.

**Situação em 02/12/2026:** as cinco fases saíram no app em Electron até a 0.5.3 e foram portadas para o Rust, com três
diferenças. Os pseudo-mods somam resistências e vida, não atributos. O waystone tem preço pela própria janela de preço (por
tier e propriedades), e não dentro do popup do waystone. E o histórico de preço é o mini-gráfico de 7 dias do poe.ninja, só no
câmbio.

## 7. Riscos e decisões em aberto

1. **Cloudflare/403:** o EE2 usa os cookies da sessão do Electron e a `User-Agent` do Chromium; sem isso o site recusa. Precisávamos
   testar com um EXE real (não dá para validar só em simulação). **Situação:** na 0.5.3, em Electron, as buscas reais funcionaram
   num EXE de teste, pela rede do Chromium. O app em Rust manda só `GuiaDoExilado/<versão>`, sem cookies. A lista de ligas do
   site respondeu assim, mas busca, anúncios e câmbio ainda não foram pedidos ao site de verdade: **o risco está aberto** até o
   primeiro teste no jogo.
2. **poe.ninja:** sem API oficial para PoE 2; o EE2 usa um servidor próprio. Opções: (a) chamar o poe.ninja direto (frágil), (b) usar o
   mercado de moedas da própria GGG (`/exchange`) para moedas, (c) manter um JSON público no nosso repositório. **Decisão:** (a) e
   (b) juntas: o poe.ninja direto para a referência de preço e a conversão para Divine, e o `/exchange` da GGG para as ofertas de
   câmbio. Se o poe.ninja mudar a API, a referência, a conversão e a aba Economia param.
3. **Dados por língua:** o app lia texto do item **só em inglês**; o EE2 já cobre PT (Classe do Item/Raridade). Valia suportar
   cliente em PT já na ligação com os ids. **Feito** na 0.5.4 e portado: o item em português é traduzido para o inglês antes de
   ser lido. Nenhum item copiado de um cliente em português foi testado no app em Rust.
4. **Liga:** ligas e privadas (precisa login no navegador interno no EE2). Primeira versão: ligas públicas. **Continua assim:**
   sem login e sem ligas privadas.
5. **Responsabilidade com a GGG:** manter exatamente uma consulta por tecla, atraso de 900 ms antes de mostrar resultados, sem busca
   automática ao passar o mouse. **Como ficou:** uma busca por aperto, nenhuma ao passar o mouse, e mexer num filtro não busca
   (só o botão Pesquisar). O atraso de 900 ms **não** foi adotado.
6. **Esforço:** o EE2 tem ~19 mil linhas só no price check. Faseado (acima) a fase 1 é pequena; a fase 3 é a grande.

## 8. Créditos a acrescentar

Exiled Exchange 2 (kvan7, MIT), Awakened PoE Trade (SnosMe, MIT), poe.ninja, RePoE; texto do aviso de copyright do EE2 no `NOTICE.md`.

**Situação em 02/12/2026:** o EE2, o Awakened PoE Trade e o aviso de copyright do EE2 estão no [NOTICE.md](../NOTICE.md). O
poe.ninja aparece no `NOTICE.md` (ícones dos itens e preços) e em Configurações → Sobre e créditos. O RePoE não entrou: o Guia não usa
dados dele (as listas vêm do próprio site de trade).
