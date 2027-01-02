# Arquitetura do Guia do Exilado

Como o app em Rust é organizado, para quem for contribuir. As regras do projeto estão em [REGRAS.md](REGRAS.md); o que o app
faz no sistema e na rede, em [SEGURANCA.md](SEGURANCA.md) e [PRIVACIDADE.md](PRIVACIDADE.md); o estado das entregas, em
[STATUS.md](STATUS.md).

O app é Rust puro: sem navegador embutido, sem JavaScript, sem runtime. Um executável só, com fontes, dados, ilustrações e
ícones dentro. Roda no **Linux** e, desde a 0.9.0, no **Windows**, ainda em teste: com o jogo, só a tela de login e uma
checagem de preço (ver [LIMITACOES.md](LIMITACOES.md)).

## Camadas

```
guia-do-exilado                         (src/main.rs)
  ├─ sem argumento        → o app: janela principal, bandeja, leitura do Client.txt, atalhos, rede
  │     ├─ abre e vigia → guia-do-exilado --overlays   (processo dos overlays: HUD, popups, menus, preço, widgets)
  │     └─ sob demanda  → guia-do-exilado --pob        (motor do PoB2: o PoB2 instalado num LuaJIT embutido)
  └─ --acao <id>          → entrega uma ação ao app que já está aberto e sai (modo "atalho do sistema")
```

**Dois processos, de propósito.** Os overlays desenham por cima do jogo num motor próprio, que abre as janelas por um de
dois caminhos: o `wlr-layer-shell` do Wayland (`iced_layershell`) ou a janela comum do iced (`winit`), sem borda e sempre
por cima, que é a do Windows e a do X11 (no Linux, onde o compositor não tem o layer-shell, como o GNOME). A janela
principal usa o motor comum do iced (`winit`). Separados, uma queda do driver de vídeo no
processo dos overlays não derruba o Guia: o app percebe, registra no `debug.log` e abre outro (até 4 vezes por minuto).
O app nunca espera pelo processo dos overlays, e quando um menu está com o teclado do jogador, o processo é vigiado:
travado por mais de 2,5 s, é encerrado e o compositor devolve o foco.

O app é o dono do **estado do jogo** (guia, cronômetro, nível, preço) e manda ao processo dos overlays um retrato pronto
para desenhar; o processo devolve só o que o jogador clicou. A conversa é uma linha de JSON por recado, pela entrada e pela
saída padrão (`gde-ui/src/overlays/wire.rs`).

**O terceiro, só quando pedido: o motor do PoB2** (`--pob`, crate `gde-pob`). Roda o Path of Building (PoE2)
instalado pelo jogador num LuaJIT embutido (`mlua`, no modo seguro: sem `ffi`, sem `debug`, sem módulo em C) para comparar
um item com a build e calcular os pesos da busca de upgrades ([funcionalidades/comparador.md](funcionalidades/comparador.md)). Fica num processo à parte porque o PoB2 ocupa uns 300 MB e pode travar ou cair numa build esquisita:
o app abre o processo na primeira comparação, fecha depois de parado, encerra à força quando estoura o prazo e abre de
novo depois de uma queda. A conversa é a mesma ideia dos overlays, uma linha de JSON por pedido
(`gde-pob/src/protocol.rs`); o que o PoB2 imprime vai para a saída de erro, e o app guarda as últimas linhas para
explicar uma queda. O Lua só abre arquivo pela **cerca** do `gde-pob/src/engine.rs` (ver [SEGURANCA.md](SEGURANCA.md)).

## O workspace

Workspace Cargo com seis crates (pacotes de código) do app, o binário `guia-do-exilado` e uma ferramenta à parte:

| Crate | O que é | Conhece o sistema? |
| --- | --- | --- |
| `gde-core` | Tipos e regras do jogo: guia da campanha, item copiado, preço, craft, regex, mapas, config | **Não.** Nada aqui abre arquivo, olha o relógio, sorteia número ou desenha tela |
| `gde-platform` | Camada de sistema: pastas, gravação atômica, `debug.log`, instância única, bandeja, foco do jogo, atalhos, envio de tecla, área de transferência, `Client.txt` | Sim — e é o único |
| `gde-net` | Rede: site de trade da GGG, poe.ninja, o atualizador pelo GitHub Releases e o código do PoB2 dos links da "Minha build" | Só a rede |
| `gde-ui` | Interface em iced: tema, componentes, as abas, os overlays e o laço do app | Pelo `gde-platform` |
| `gde-pob` | O motor do PoB2: o PoB2 instalado num LuaJIT embutido (`mlua`), o processo `--pob` e o cliente que o abre, vigia e fecha | Só lê a pasta do PoB2, pela cerca, e a build que o app aponta |
| `gde-win32` | As chamadas do Windows que pedem `unsafe` (janela em foco, `SendInput`, `RegisterHotKey`, monitores, o lugar dos overlays em pixels de verdade, o executável e a elevação do jogo), embrulhadas em funções seguras. O **único** crate com `unsafe`, cada bloco com o porquê; vazio fora do Windows | Sim, só pelo `gde-platform` e pelos overlays, e sem regra do jogo |
| `gde-importar` | **Fora do app**: refaz os dados do jogo em `assets/` (ver "Dados", abaixo). Não entra no pacote | Lê e grava `assets/`, pede aos sites |

**A regra que paga depois: `gde-core` não conhece iced nem sistema operacional.** O instante, o sorteio e os dados da
rede entram como parâmetro. Toda regra do jogo se testa com `cargo test -p gde-core`, sem abrir janela. A única exceção
(09/12/2026, [REGRAS.md](REGRAS.md), seção 8): as contas longas do Craft (`craft::plan` e `craft::optimizer`) olham o
relógio só para o prazo e dividem a simulação entre os núcleos; o resultado não depende disso, porque cada craft tem a
sua semente e o prazo só corta onde estiver.

**A camada de sistema é um contrato.** O `trait Platform` e o `trait TrayIcon` (`gde-platform/src/platform.rs`) dizem o
que o app precisa do sistema, e nada mais. A interface guarda `Option<Box<dyn Platform>>`: peça que falta (sem XWayland,
sem `/dev/uinput`, sem bandeja) vira linha no `debug.log` e função que recusa, nunca queda. Fora dos overlays, o único
arquivo da interface que sabe em qual sistema está é o `gde-ui/src/machine.rs`: sobe a bandeja, a plataforma e os
overlays (`start_system`), cuida da instância única e guarda o que só um sistema tem (o que fazer antes de sair, a linha
do ambiente no `debug.log`, os ajustes da janela). A pasta `app/` não tem nenhum `#[cfg(target_os = …)]`. O Windows entrou
por ali (ver "Para o Windows", no fim).

**Regras do compilador** (`Cargo.toml` do workspace): `unsafe_code = "forbid"` e `clippy::unwrap_used = "warn"` (o
`clippy.toml` libera `unwrap` nos testes). Padrão escrito no código usa `.expect("padrão fixo")`.

## `gde-core` — as regras do jogo

Um assunto grande vira pasta, com o módulo principal no `mod.rs` e as partes ao lado: `craft/`, `price/`, `pob/`,
`item/`, `maps/` e `regex_tools/` (desde 09/12/2026; antes eram arquivos soltos com prefixo, como `craft_plan.rs`). Quem
usa de fora escreve o caminho inteiro (`gde_core::craft::plan`) ou dá um nome curto na importação
(`use gde_core::craft::plan as craft_plan`), o que o `gde-ui` faz onde o nome da pasta já é o de uma tela dele.

| Módulo | O que é |
| --- | --- |
| `config` | `config.json`, no formato que o app em Electron também lê, com as migrações de versão |
| `state` | `state.json`: onde o jogador parou e o cronômetro |
| `i18n` | Idioma da interface e os termos do jogo (`{game:...}`, ver [REGRAS.md](REGRAS.md)) |
| `data` | Os arquivos de `assets/data/` em structs; nomes e termos no idioma do jogo |
| `guide_engine` | Que passo do guia mostrar e quando avançar sozinho |
| `timer` · `level` · `rewards` · `campaign` | Cronômetro por ato, indicador de nível, recompensas e as contas de Recompensas e Desempenho |
| `item` (`lang`, `card`) | Lê o item copiado (Ctrl+C e Ctrl+Alt+C), traduz o copiado em português e monta o popup |
| `price` (`check`, `tip`, `tablet`) | Do item lido à busca no site de trade, o resultado pronto para a janela e a prévia do anúncio. O `tablet` cuida da tábua: a base, as utilizações, o id de cada linha no site e o que sai marcado |
| `craft` (`bench`, `odds`, `prices`, `paste`, `plan`, `optimizer`) | O simulador de craft (patch 0.5.x), a bancada, as chances, o gasto e o Planejador (o item colado, as receitas e o melhor caminho) |
| `regex_tools` (`library`, `saved`, `tablets`) | As buscas que o jogador cola no jogo, a biblioteca e Meus RegEx com o menu rápido. O `tablets` lê `assets/data/tablets.json` e monta a busca de tábuas do baú e a do site de trade. A pasta não se chama `regex` para não esconder o crate `regex` |
| `maps` (`profiles`, `tokens`) | Waystones (leitura, notas, busca) e os perfis de risco e de farm. O `tokens` calcula o trecho de busca de cada modificador, uma vez por idioma do jogo, conferindo contra os nomes das waystones e as notas de preço |
| `economy` · `builds` · `guides` · `tools` | As contas da Economia, o catálogo de builds, a biblioteca de guias e a aba Ferramentas |
| `macros` · `hotkeys` | O menu de macros e o que vai para o chat; os atalhos, a captura de tecla e os conflitos |
| `hud` · `overlay` | O retrato do HUD e a geometria dos overlays (tamanho, zoom pela altura da tela, posição) |
| `pob` (`verdict`) | As builds do PoB2 (o resumo lido do XML), o resultado do motor (o antes e o depois de cada slot) e o veredito do card: as quatro faixas, o motivo e o slot recomendado |
| `pob::upgrade` · `pob::trade` | A busca de upgrades: montar a busca anônima, cortar, afrouxar e ordenar; o anúncio do site virando o texto de item que o PoB2 lê |
| `pob::wanted` | O que o item da busca precisa ter e não pode ter: os modificadores de cada slot com os tiers (dos dados do Craft), o valor deles num item, os encaixes vazios, o filtro do site, o anúncio que não serve e o que ceder quando ninguém vende |
| `pob::build_data` · `follow` (`stage`, `card`, `page`, `import`, `maxroll`, `store`) | A "Minha build" (desde 10/12/2026, porte do `upstream`): a build inteira do PoB2 (conjuntos de gemas, árvores e itens), o código colado (base64 com zlib), os links aceitos, o planner do Maxroll virando etapas (com os nomes das gemas do `Gems.lua`), as contas da aba (blocos, resumo, a etapa escolhida), as etapas por nível (o título do conjunto, "Level 15-28" ou "Ato 2"), o card e o aviso de etapa nova, e o arquivo de cada build guardada |

## `gde-platform` — o sistema

**Uma pasta por sistema, com as mesmas funções.** Os arquivos de cima são a regra, sem sistema operacional; o que fala
com o sistema mora em `linux/` e em `windows/` (este, pelo `gde-win32`). As funções que todo sistema oferece com os mesmos
nomes (`prepare_process`, `can_raise_windows`, `ui_language`, `game_folders` e os módulos `programs`, `access` e `setup`)
são chamadas por `os`, e o `lib.rs` é o único lugar do crate que escolhe o sistema. Fora do Linux e do Windows, `os` é o
`unported.rs`, que recusa sem derrubar o app. Fora do `linux/` e do `windows/`, nenhum arquivo do crate tem
`#[cfg(target_os = …)]` (só um teste do `vk`). Onde um crate
pronto já sabe os dois sistemas, o código é um só, sem `os`: o fuso (`jiff`), a instância única (`interprocess`) e o abrir
pasta e link (`open`, chamado pelo `programs` de cada sistema).

| Módulo | O que é |
| --- | --- |
| `platform` | O contrato (`Platform`, `TrayIcon`) e a tradução da config em atalhos |
| `game_window` | A regra que diz se uma janela é o PoE 2, sem sistema: a cascata da 0.6.0 para o Windows e as regras do Linux |
| `linux/focus` · `windows/focus` | Qual janela está na frente (no Linux, pelo XWayland e o `x11rb`; no Windows, pelo `gde-win32`); quem decide se é o jogo é o `game_window` |
| `linux/toplevel` | Reserva do Wayland: "existe janela do jogo aberta?" pelo `ext_foreign_toplevel_list_v1` |
| `linux/hotkeys` · `keys` · `linux/keymap` | Atalho global pelo evdev; a combinação como está na config; nome de tecla → número do kernel |
| `windows/hotkeys` | Atalho global pelo `RegisterHotKey`, no ar só com o jogo em foco, o ESC tocado de leve devolvido ao jogo, e as teclas do menu de macros e de regex enquanto ele está à vista (o menu não pega o foco), e as do campo de número da janela de preço enquanto ele está aberto |
| `vk` | Nome de tecla → código virtual do Windows, com as mesmas teclas da tabela do Linux |
| `linux/keyboard` · `windows/keyboard` | Envio de tecla ao jogo, por `/dev/uinput` ou pelo `SendInput` |
| `clipboard` | Área de transferência (`arboard`, nos dois sistemas), lida só com o jogo em foco |
| `linux/layer` | O compositor sabe desenhar overlays (`wlr-layer-shell`)? |
| `linux/environment` | Na abertura, escolhe o driver de vídeo e recomeça o processo com ele; devolve memória ao fechar a janela |
| `access` · `linux/access` · `windows/access` | O Guia pode ler `/dev/input` e gravar em `/dev/uinput`? (o "aviso de administrador" do Linux); no Windows, o jogo roda como administrador e o Guia não? |
| `hotkey_setup` · `linux/setup` · `windows/setup` | Como os atalhos chegam ao Guia, descrito para as telas: modos, quadros, avisos de acesso e dicas, em chaves do dicionário |
| `poe_paths` · `log_watcher` · `log_state` | Onde está o `Client.txt` (Steam e Proton no Linux; Steam, GGG e Epic em cada unidade no Windows), a leitura do final dele e o que ela diz do personagem |
| `pob_paths` | Onde está o PoB2 instalado (Flatpak, pasta comum, a pasta que o jogador escolheu), a pasta das builds dele e o `Data/Gems.lua` (os nomes das gemas, para a build do Maxroll na "Minha build"). Nunca abre o `Settings.xml` |
| `follow_store` | As builds da "Minha build" na pasta `follow/` dos dados (um `.json` cada, as cinco mais novas, e o `.xml` das coladas) e a data do arquivo do PoB2, para ler de novo quando ele muda |
| `instance` | Uma instância só; a segunda abertura e o `--acao` avisam a primeira. O canal é o `local_socket` do `interprocess`: socket do namespace abstrato no Linux, named pipe no Windows |
| `linux/tray` · `windows/tray` | Ícone na bandeja (StatusNotifierItem no Linux; `tray-icon` no Windows, numa thread própria). Com versão nova, o ícone leva um ponto, a dica diz a versão e o menu ganha o item que abre o Guia com o aviso |
| `tray_mark` | O ponto de aviso pintado no ícone da bandeja: conta de pixel, igual nos dois sistemas. A cor vem da interface |
| `store` · `paths` · `log` · `exports` · `local_time` · `sound` · `system` | JSON na pasta de dados, as pastas (no Windows, também a da 0.6.0, se for a que existe), o `debug.log`, o CSV das campanhas, a hora local (pelo `jiff`), o som do alarme e leituras do ambiente |
| `linux/programs` · `windows/programs` | Os programas do sistema que o Guia chama: o que abre endereço e pasta (o crate `open`: `xdg-open` e os parecidos no Linux, `ShellExecuteW` no Windows) e o som (no Windows, `PlaySound`) |
| `unported` | O `os` de onde não há porte (fora do Linux e do Windows): as mesmas funções, que recusam sem derrubar o app (menos abrir pasta e link, que o `open` já faz) |

## `gde-net` — a rede

Tudo **bloqueante** (sem tokio): quem chama roda numa thread (`gde-ui/src/net_task.rs`) e o resultado volta como
mensagem. A interface conversa com o `trait TradeApi`, não com o cliente concreto, então cada tela se testa com um site de
mentira e nenhum teste usa a rede.

| Módulo | O que é |
| --- | --- |
| `http` | O transporte (`ureq` 3 com rustls), a **lista fechada de hosts** e o `NoNetwork` dos testes |
| `gate` | Os limites de cada família de pedidos, lidos dos cabeçalhos `X-Rate-Limit-*` |
| `trade` | Site de trade e poe.ninja, cache em memória e as listas do site em disco (`price-data/`) |
| `batch` | O lote da busca de upgrades: uma busca e algumas páginas em seguida (repõe o anúncio que não serve, até 10 páginas), esperando o tempo que o site manda (até 60 s); um 429 encerra o lote |
| `pob_code` | A "Minha build" por link: um GET no clique a um site de código do PoB2 ou ao planner do Maxroll (lista fechada própria: pobb.in, poe.ninja, poe2db.tw, pastebin.com, rentry.co, maxroll.gg, planners.maxroll.gg), até 5 MB e três redirecionamentos no mesmo site |
| `updater` | A última Release do GitHub e a troca do AppImage no lugar, com tamanho e SHA-256 |
| `error` | O erro sem texto: a interface escolhe a frase no dicionário (`net.err.*`) |

**O JSON do site atravessa cru.** A busca e os anúncios do site de trade passam pelo `TradeApi` como `serde_json::Value`,
e quem lê é o `gde-core` (`price`, `pob::trade`), campo a campo, sem recusar o anúncio inteiro por um campo novo ou
faltando: o formato do site muda sem aviso, e uma struct rígida no `gde-net` derrubaria a checagem de preço por um campo
que ela nem usa. Pensado na revisão de 09/12/2026 e mantido assim de propósito.

Os hosts, o que vai em cada pedido e quando: [PRIVACIDADE.md](PRIVACIDADE.md).

## `gde-pob` — o motor do PoB2

| Módulo | O que é |
| --- | --- |
| `engine` | O PoB2 dentro do LuaJIT: abre a pasta, carrega a build, compara o item. E a cerca, que decide cada arquivo que o Lua pede |
| `lua/hospede.lua` · `lua/ponte.lua` | O PoB2 sem janela (cópia própria do `HeadlessWrapper.lua` dele, MIT) e as funções que o Rust chama |
| `lua/busca.lua` | Os pesos da busca de upgrades: o `TradeQueryGenerator` do PoB2 pilotado sem tela, e as armas do conjunto em uso (o escolhido na tela, que o `gde_use_weapon_set` da `ponte.lua` abre na memória), e os atributos da build com o slot vazio (o que o item de hoje garante) |
| `protocol` | Os pedidos e as respostas, uma linha de JSON cada, com códigos de erro fixos (`Code`) |
| `server` | O laço do processo `--pob`: um pedido por vez, do stdin ao stdout |
| `client` | O lado do app: fila de um pedido por vez, prazo por pedido, abrir de novo depois de uma queda, fechar parado |

O item vai **em inglês**, como o Ctrl+C do jogo em inglês; o copiado em português é traduzido antes, no app
(`gde-ui/src/comparator.rs`, pelo `item_lang` da checagem de preço). O executável do motor é o próprio `guia-do-exilado` (o `src/main.rs`
desvia para o `gde_pob::server` antes de tudo quando recebe `--pob`); o `gde-pob-motor` é o mesmo laço sozinho, para os
testes e para depurar. Com o PoB2 de mentira de `crates/gde-pob/tests/pob-falso/`, tudo se testa sem o PoB2 instalado.

## `gde-ui` — a interface

| Onde | O que é |
| --- | --- |
| `app/` | A raiz: junta tudo, em `iced::daemon`. Não sabe em qual sistema está. `mod.rs` tem as mensagens, o estado (`App`) e o que é de todas as telas; o resto, um arquivo por assunto: `update.rs` (o `update` da raiz), `view.rs`, `start.rs` (a abertura e as assinaturas), `main_window.rs` (a janela principal), `game.rs` (o pulso, o `Client.txt` e as ações no jogo), `overlay_sync.rs` (os retratos mandados aos overlays), `trade.rs` (a checagem de preço e o site de trade), `pob_engine.rs` (o comparador com o PoB2), `my_build.rs` (os pedidos da "Minha build": importar, o Maxroll, atualizar, seguir, apagar) e `tests.rs`. Os campos do `App` vão agrupados do mesmo jeito (`MainWindow`, `GameLink`, `OverlaySync`, `ComparatorLink`, `Capture`), cada grupo no arquivo que cuida dele |
| `machine.rs` | A camada de sistema desta máquina: bandeja, plataforma, overlays, instância única e o que só um sistema tem |
| `shell.rs` | O quadro da janela: cabeçalho com a marca, as abas e o selo da versão nova, barra de estado embaixo |
| `screens/` | Uma pasta por aba: `campaign`, `maps`, `guides`, `builds` (o catálogo, com o "Seguir"), `mine` (a "Minha build", aba própria desde 10/12/2026: a moldura das três subabas e as Etapas), `craft` (a bancada, aba própria desde 02/12/2026, e a subaba Planejador, desde 08/12/2026), `pob` (as subabas Comparar e Buscar upgrade, desenhadas dentro da `mine` desde 18/12/2026), `economy`, `tools` (macros, `regex` — aba própria até 10/12/2026 —, alarmes, notas, trocas), `settings`, mais `help` e `coming_soon`. O `site.rs` é o pedaço que Mapas e Regex dividem: o estado do pedido ao site de trade e o botão com a contagem da espera |
| `overlays/` | Os overlays: `hud`, `item` (popup de item e waystone), `macros`, `quick` (menu rápido de regex), `price` (janela de preço e prévia), `pob_card` (o card do comparador, no lugar da janela de preço), `widget_alarm`, `widget_note` e `widget_build` (o card da "Minha build" e o aviso de etapa nova); `process` (o lado do app), `stage` (o motor do processo dos overlays), `layer` e `windowed` (os dois caminhos das janelas), `wire` (a conversa), `measure` (onde cada um recebe clique) |
| `ingame.rs` | O que o jogador faz dentro do jogo: copiar um item, abrir um menu, mandar uma macro, procurar no vendedor |
| `progress.rs` · `map_log.rs` · `tools_desk.rs` | Os arquivos do jogador: `state.json`, `mapas.json`, `ferramentas.json` |
| `follow_desk.rs` | A "Minha build" do lado da interface: as builds guardadas, a etapa vista no card, o aviso de etapa nova (8 s) e as figuras das gemas |
| `price.rs` · `updates.rs` | A checagem de preço e o atualizador do lado da interface. O `updates.rs` desenha o aviso de versão nova: a faixa debaixo do cabeçalho, o selo em que ela se recolhe e o cartão do Sobre |
| `comparator.rs` · `upgrade_search.rs` | O comparador com o PoB2: o motor dividido entre as threads, o card e as frases do veredito; a busca de upgrades rodando numa thread (PoB2, site, PoB2) |
| `theme.rs` · `widgets.rs` | O design system: cores, escala de texto, fontes e os componentes |
| `motion.rs` · `ornaments.rs` | O movimento e os enfeites desenhados |
| `art.rs` · `game_icons.rs` | As ilustrações e os ícones dos itens, embutidos |

**Cada tela é dona das suas mensagens e do seu estado.** A tela declara o próprio `Message`, o próprio `State` e um
`Action` com o que ela não resolve sozinha (gravar a config, trocar o idioma). A raiz só embrulha
(`app::Message::Settings(settings::Message)`) e atende o `Action`. Assim a tela se testa sozinha, sem `App` e sem janela.

O formato, para uma aba nova:

- `State::update(&mut self, message, …) -> Action`. Os argumentos depois da mensagem são só o que a tela precisa ler
  ou mudar: a config (`&mut AppConfig`, quando ela muda um ajuste e pede a gravação pelo `Action`), os dados do jogo
  (`GameView`), o dicionário, o instante. Cada aba pede o seu, e por isso as assinaturas não são iguais.
- **Nada de rede, thread ou área de transferência dentro do `update`.** A tela devolve o pedido no `Action`
  (`economy::Action::Load`, `craft::Action::Paste`…) e a raiz o roda (`app/update.rs`). Quando o pedido é da aba, a
  função que o roda pode morar na tela (`economy::load`), mas quem a chama é a raiz.
- **Arquivo:** o `config.json` só a raiz grava (a tela muda a config e pede pelo `Action`). As abas com arquivo próprio
  (Guias, Builds e Economia, os favoritos e o que foi lido) gravam o delas pelo `JsonStore` que recebem na abertura; nos
  testes a tela abre sem arquivo.
- **Instante:** o que muda o estado recebe o `Instant` de fora (o Craft, o Mapas no registro da passada). Guias, Mapas
  e Regex ainda leem o relógio sozinhos para o aviso que some depois de uns segundos ("copiado") e para a contagem do
  "tentar de novo" do site; é só aparência.
- As subtelas de uma aba (as subabas de Ferramentas, o Planejador do Craft, as três da Minha build) seguem a
  mesma ideia com o que for mais simples para a aba delas: devolvem o próprio tipo (`Outcome`, `Act`) ou nada.

**Medida e movimento saem do `gde-ui`, nunca da tela.** Medida se escreve em pixels do desenho e passa por `Theme::px`
(o HUD tem régua própria, a `u()` de `overlays/hud.rs`). Movimento é de `motion` e `ornaments`; contínuo só na janela
principal em foco, e **por cima do jogo só existe acontecimento**, que toca uma vez e para. Ícone só pelo `widgets` (o `svg`
direto do iced perde linhas do desenho em algumas escalas).

**Memória.** Na bandeja não há janela, ilustração nem placa de vídeo: o que só serve para a tela é solto quando ela fecha.
Com o jogo fechado há 30 s e nada à vista, o processo dos overlays é dispensado.

## Dados (`assets/`)

| Pasta | O que é |
| --- | --- |
| `data/` | Os dados do jogo (guia, áreas, gemas, missões, nomes em português, modificadores, craft, builds, guias), embutidos com `include_str!` |
| `i18n/` | `pt-BR.lang` e `en.lang` (`chave = valor`), e em `app/` as chaves escritas à mão, um par de arquivos por área. Os dois primeiros nasceram dos dicionários do app em Electron (o conversor, `scripts/i18n-do-ts.py`, saiu em 05/12/2026 e está no git); sem o código antigo, eles são a fonte e se editam à mão |
| `fontes/` | Cinzel e EB Garamond (SIL OFL), embutidas |
| `arte/` · `guias/` · `builds/` | Ilustrações dos atos, capas dos guias e das builds, em WebP |
| `icons/` | Ícones dos itens do jogo (WebP sem perda, 4,7 MB), embutidos pelo `build.rs` do `gde-ui` — um ícone novo na pasta entra sem mexer no código |
| `icones/` · `marca/` | Ícones da interface (`icones/ui/`) e do app (`icones/app/`: os dois desenhos, os PNG de cada lado e o `.ico` gravado no `.exe`); o estandarte |

Os nomes do jogo vêm do PoE2DB: `data/names-pt.json` (classes, bases, únicos, áreas, itens), `data/modificadores.tsv`,
`data/map-mods-nomes.tsv` e `data/textos-do-jogo.tsv`.

**De onde os dados vêm e como se refazem.** Todos com o `gde-importar` (`cargo run -p gde-importar -- --help`), porte dos
scripts em Node do app antigo; os do Craft entraram nele em 11/12/2026 (antes era o `scripts/importar-craft-poe2db.py`):

| Comando | Fonte | Grava |
| --- | --- | --- |
| `areas-e-gemas <pasta>` · `mods-de-mapa <pasta>` | Uma cópia do Exile-UI | `data/areas.json`, `data/gems.json` · `data/map-mods.json` |
| `gemas-que-faltam` | poe2db (as listas de gemas) e a lista do site de trade; depois do `areas-e-gemas`, só acrescenta | `data/gems.json` |
| `augments <pasta>` | Uma cópia do Exiled Exchange 2 | `data/augments.json` |
| `textos-do-trade <pasta>` | Uma cópia do Exiled Exchange 2 e as duas listas do site de trade | `data/textos-do-trade.tsv` |
| `missoes` | poe2db (`/us/Quest` e `/br/Quest`) | `data/quests.json` |
| `nomes` · `chefes` · `itens-de-recompensa` | poe2db (`/br/`) | `data/names-pt.json` |
| `craft [classes]` | poe2db (`/us/<Classe>` e `/br/<Classe>`, e as figuras das bases no CDN dele) | `data/craft/<Classe>.json`, `data/craft/index.json`, `icons/bases/` (ver [funcionalidades/craft.md](funcionalidades/craft.md), "Refazer os dados") |
| `nomes-do-cambio` | Site de trade (`/api/trade2/data/static`, nas duas línguas) e poe2db (as gemas de linhagem) | `data/names-pt.json` |
| `nomes-extra` | `crates/gde-importar/names-pt-extra.txt` | `data/names-pt.json` |
| `recompensas-no-guia` | `data/quests.json` | `data/guide.json` |
| `icones` | poe.ninja | `icons/ninja/`, `icons/misc/`, `data/icons.json` |
| `figuras` | Site de trade (`/api/trade2/data/items`, a lista do que buscar) e poe2db (as páginas de classe e a de cada item) | `icons/poe2db/`, `data/icons.json` (também as bases do Craft, sem download) |
| `icone-do-app` | `icones/app/app.svg` e `pequeno.svg` (até 32 px) | `icones/app/*.png`, `icones/app/app.ico` |

Os dados foram corrigidos à mão depois de importados (nomes oficiais de área e de missão, seções novas no
`names-pt.json`), e o importador respeita isso: os comandos de nomes e de ícones **só acrescentam**, as recompensas
entram no guia sem mexer no resto do passo, e as áreas levam uma tabela de nomes oficiais. `--saida <pasta>` grava numa
pasta de teste, para comparar antes de trocar os dados de verdade.

## Os arquivos do jogador

Pasta de dados: `~/.config/guia-do-exilado/` (troca com `GDE_USER_DATA`).

| Arquivo | O que guarda |
| --- | --- |
| `config.json` | Os ajustes, as notas e os perfis. Mesmo formato do app 0.6.0 em Electron: chave desconhecida volta intacta, valor estranho cai no padrão, números em `f64` |
| `state.json` | O guia, o cronômetro e as campanhas. Abrir não grava; arquivo ilegível é guardado ao lado (`state.ilegivel.json`) |
| `mapas.json` · `ferramentas.json` · `widgets.json` · `economia.json` | As passadas pelos mapas, as ferramentas, a posição dos widgets e a Economia |
| `guias.json` · `builds-favoritas.json` | A estante dos guias (favoritos, ler depois, lidos e onde parou) e as builds favoritas |
| `price-data/` | As listas públicas do site de trade (12 h) |
| `follow/` | As builds da "Minha build" (`<id>.json`, o formato 1 do `upstream`), as cinco mais novas, e o XML das coladas (`<id>.xml`), que o motor do PoB2 abre nas contas |
| `debug.log` | Diagnóstico. **Nunca** recebe tecla nenhuma (ver [SEGURANCA.md](SEGURANCA.md)) |

A planilha das campanhas vai para `Documentos/Guia do Exilado/campanhas-poe2.csv` (com `GDE_USER_DATA`, para dentro dela).

## Testar sem o jogo

```bash
cargo test --workspace --tests               # todos os testes, sem rede e sem janela (e sem ligar os exemplos)
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p gde-core                       # só as regras do jogo
cargo test -p gde-importar                   # o importador, contra os dados de hoje (sem rede)
```

| Variável | Para quê |
| --- | --- |
| `GDE_USER_DATA` | Troca a pasta de dados, para não mexer na config de verdade |
| `GDE_SNAPSHOT_DIR` + `GDE_TAB` | Modo captura: abre a aba, salva um PNG e fecha. `GDE_SECTION` escolhe a subtela; `GDE_SNAPSHOT_FRAME` e `GDE_SNAPSHOT_STEP`, o quadro. `GDE_UPDATE=<versão>` põe uma versão nova de mentira, sem rede, para capturar o aviso: `GDE_UPDATE_PHASE` (`available`, `notes`, `downloading`, `ready`, `failed`), `GDE_UPDATE_LATER=1` (a faixa recolhida no selo), `GDE_UPDATE_NOTES=<arquivo>` (as notas) e `GDE_UPDATE_INSTALL=package` ou `loose` |
| `GDE_MOTION` | `live`, `subtle` ou `off`: força o ritmo das animações, para medir e capturar |
| `GDE_AMBIENTE=0` | Desliga a escolha do driver de vídeo na abertura (Linux) |
| `WGPU_BACKEND` | Do wgpu: quais interfaces gráficas usar. Definida, o Guia não a troca; sem ela, no Windows, vai `dx12` (o OpenGL travava o Guia na troca do idioma do teclado; o Vulkan deixava o driver dele carregado depois de a janela fechar, desde 10/12/2026) |
| `ICED_BACKEND=tiny-skia` | Do iced: desenha sem placa de vídeo |

Cada parte tem um exemplo que desenha em PNG, sem janela e sem rede (`cargo run -p gde-ui --example <nome> -- <pasta>`):
`hud`, `popups`, `regex`, `campanha`, `mapas`, `guias`, `economia`, `ferramentas`, `craft`, `configuracoes`, `preco`,
`atualizador` e `pob_upgrade` (a subaba Buscar upgrade, com anúncios de exemplo). O `cargo run -p gde-pob --example avaliar -- <pasta do PoB2> <build.xml> <item.txt>` compara um item com
uma build pelo PoB2 instalado (`--processo <executável>` passa pelo processo à parte, como o app), e o `cargo run -p gde-ui --example buscar_upgrade -- <pasta do PoB2> <build.xml> Helmet` faz a busca de upgrades de ponta a ponta, **com pedidos de verdade ao site**. O `overlays` abre o processo dos overlays de verdade, com um HUD de exemplo, pelo caminho do sistema ou pela
janela comum (`-- janela`). A camada de sistema tem três para conferir com o jogo rodando: `cargo run -p gde-platform --example log`,
`foco -- 60` e `atalhos -- 120`. O `cargo run -p gde-ui --example bandeja` põe o ícone na bandeja de verdade com o
aviso de versão nova (o ponto, a dica e o item do menu), sem abrir o app e sem rede: é como conferir a bandeja no Linux
e no Windows sem esperar uma versão sair. O `cargo run -p gde-net --example sonda_rede` **faz pedidos de verdade**.

## Pacotes e CI

`cargo xtask pacotes` (a ferramenta em Rust de `xtask/`, sem bash) gera em `dist/`, com `SHA256SUMS`: no Linux, `.deb`,
`.rpm`, AppImage e `.tar.gz`; com `--sistema windows`, o `.exe` portátil e o instalador (NSIS,
`empacotamento/windows/instalador.nsi`), no Windows ou daqui do Linux. No Windows com MSVC, o C runtime vai dentro do
`.exe` (`crt-static`, no `.cargo/config.toml` e repetido no `xtask`, cujo `CARGO_ENCODED_RUSTFLAGS` passa por cima do
outro), o mesmo jeito do LuaJIT; a versão do `Cargo.toml` vai para as Propriedades do arquivo pelo `build.rs`, que grava também o manifesto
(`empacotamento/windows/guia-do-exilado.manifest`: o segment heap, que devolve ao sistema a memória solta; o motor do PoB2
parado ocupa uns 150 MB a menos, OTIMIZACAO.md). Ela compila em release trocando os caminhos da pasta
pessoal por neutros e **recusa** empacotar binário que ainda tenha a pasta pessoal dentro. O formato cuja ferramenta falta
(`dpkg-deb`, `rpmbuild`, `appimagetool`, `makensis`) é pulado com aviso.
O que cada pacote faz: [`empacotamento/linux/LEIA.md`](../empacotamento/linux/LEIA.md). A CI
(`.github/workflows/linux.yml`, à mão, sem publicar) compila em Ubuntu 22.04 (glibc 2.35), roda o clippy, os testes e
guarda os pacotes como artefato. O `.github/workflows/windows.yml` faz o mesmo no Windows Server 2022 (a imagem do
GitHub que traz o NSIS): clippy, testes, o `-portatil.exe` e o `-instalador.exe`. Rodar as duas sozinhas em todo PR foi
proposto e recusado pelo mantenedor (09/12/2026). O `.github/workflows/release.yml` roda
as duas quando chega uma tag `vX.Y.Z`, ao mesmo tempo, junta os seis pacotes com um `SHA256SUMS` só e cria a Release como
**rascunho**, que o mantenedor publica à mão (passo a passo em [REGRAS.md](REGRAS.md), seção 1.1).

O `windows.yml` rodou no GitHub em 06/12/2026, à mão e na tag `v0.9.0`, sem falha. Num Windows 11, à mão, o clippy e
os testes passam (05/12/2026), e o `cargo xtask pacotes` gera os dois `.exe` (06/12/2026). No Linux a conferência é cruzada:
`cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings`, com o alvo instalado pelo `rustup`
e o `gcc-mingw-w64-x86-64` (o `ring` da conexão segura tem código em C), e os testes compilados para Windows rodam no Wine
(ver [REGRAS.md](REGRAS.md), "Como testar").

## Dependências corrigidas à mão (`vendor/`)

Duas, pelo `[patch.crates-io]` do `Cargo.toml`, com o motivo em [`vendor/LEIA.md`](../vendor/LEIA.md):
`iced_exdevtools` (não compilava com o `winit-core` em uso) e `clipboard_wayland` (derrubava a conexão com o Wayland ao
fechar uma janela). Quando sair versão consertada, apaga-se a pasta e o `[patch]`.

## Para o Windows: o que muda na arquitetura

Revisão de 03/12/2026, a pedido, olhando onde o Linux ficou fora da camada de sistema. As oito propostas foram feitas no
mesmo dia (as 4, 1 e 2 em PRs próprios; as 6, 5, 3, 7 e 8 num PR só). O que elas deixam para a camada do Windows (Fase 4 do
plano) está no fim de cada uma.

1. ✅ **Uma pasta por sistema no `gde-platform`, com as mesmas funções.** `instance`, `sound`, `system` e `access` traziam a
   versão do Linux e um substituto vazio lado a lado; agora a parte do Linux está em `linux/` (`programs`, `access`,
   `setup`, e a bandeja em `linux/tray`), os substitutos estão juntos no `unported.rs`, e o `lib.rs` escolhe um dos dois.
   A camada do Windows (`windows/`, 05/12/2026) entrou com as mesmas funções.
2. ✅ **As Configurações e a Ajuda não falam de `/dev/input`.** A aba Atalhos, a Ajuda e os Ajustes das abas desenham a
   descrição que o sistema entrega (`gde-platform/src/hotkey_setup.rs`): os modos (a escolha só aparece com mais de um), o
   quadro de cada modo, os avisos de acesso com a correção, a linha do jogo não encontrado e a do conflito, a dica da Ajuda
   e as ações fora dos campos (o script do COSMIC). O Linux a monta em `linux/setup.rs`; o `unported.rs` diz que os atalhos
   ainda não chegam ao Guia (`set.hk.unported`). No Windows (`windows/setup.rs`), a descrição tem um modo só, o
   registrado no sistema, e o aviso de "jogo como administrador".
3. ✅ **O motor dos overlays com uma tradução por sistema.** As contas (`HudWindow`, `Popup`, os widgets, a prévia do
   anúncio), a conversa com o app, o `update`, o `view` e as assinaturas (`overlays/stage.rs`) compilam em qualquer
   sistema e devolvem passos (`Step`). Quem os traduz é um de dois caminhos (`overlays::Engine`), escolhido pelo app ao
   abrir o processo (`--overlays layer|janela`): o `overlays/layer.rs` (o `wlr-layer-shell`, só no Linux) e o
   `overlays/windowed.rs` (janela do iced sem borda, transparente, sempre por cima, posicionada pelo canto de cima, que o
   motor sabe: `Stage::rect`). Na janela comum não há região de clique: a janela inteira recebe o clique ou nenhuma parte;
   no X11 a janela sem teclado fica fora do gerenciador (`override_redirect`) e nunca recebe o foco. No Linux, o app usa
   o layer-shell onde há e, onde não há (o GNOME), a janela comum pelo X11; `GDE_OVERLAYS=janela` força a janela comum.
   Os dois processos continuam. **Feito em 05/12/2026:** o `start_system` do Windows abre o processo dos overlays; a
   janela sem teclado nasce escondida e aparece pelo `gde-win32` sem ser ativada (`WS_EX_NOACTIVATE`, `SW_SHOWNOACTIVATE`),
   com o clique atravessando por ele também; e a escala do app é dividida pela do Windows no monitor. Falta conferir a
   escala acima de 100% e mais de um monitor.
4. ✅ **A ligação com o sistema saiu do `app.rs`** para o `machine.rs`. O `main.rs` também ficou sem `#[cfg]`: chama
   `gde_platform::prepare_process()` e `overlays::child()`, que não fazem nada onde não há o que fazer.
5. ✅ **O atualizador conhece o Windows.** Dois tipos de instalação novos: o **portátil** (o `.exe` avulso) e o
   **instalado** (com o `desinstalar.exe` do instalador ao lado). Os dois baixam o `-portatil.exe` da Release (é o mesmo
   programa) e o trocam no lugar: o Windows não deixa gravar por cima do `.exe` em uso, mas deixa renomeá-lo, então o atual
   vira `.old`, o novo toma o nome, e o `.old` é apagado na abertura seguinte. O app novo reabre com
   `--depois-de-atualizar` e espera o antigo soltar a instância única. **Os nomes dos arquivos na Release** ficam
   decididos no `gde-net/src/updater.rs`: os do Linux como sempre, e `Guia-do-Exilado-<versão>-portatil.exe` e
   `-instalador.exe`, que terminam como os da 0.6.0. A versão em "Aplicativos instalados" fica a da instalação.
6. ✅ **Crate pronto onde o Windows dobraria o código:** o fuso (`jiff`, no lugar da leitura do TZif à mão; no Windows ele
   leva a base de fusos dentro), a instância única (`interprocess`: o mesmo socket abstrato no Linux, named pipe no Windows)
   e abrir pasta e link (`open`, que no Windows chama o `ShellExecuteW`). Licenças: Unlicense ou MIT, 0BSD ou Apache-2.0,
   e MIT. A instância única pergunta antes de criar o nome: o Wine aceita dois named pipes com o mesmo nome.
7. ✅ **Empacotar sem bash:** o `empacotar-linux.sh` virou o `cargo xtask pacotes` (`xtask/`), que gera os pacotes dos
   dois sistemas (ver "Pacotes e CI").
8. ✅ **Pequenos:** o `.gitattributes` (LF ao clonar no Windows), o `.exe` de release sem a janela de console
   (`windows_subsystem`; o de depuração mantém o console), os exemplos com a pasta temporária do sistema no lugar de
   `/tmp`, os testes que só rodam no Unix marcados, e **a pasta da 0.6.0 no Windows**: o empacotador antigo tinha
   `productName: "Guia do Exilado"` (no `build`, não no topo do `package.json`), e sem uma máquina com a 0.6.0 não se sabe
   se a pasta é `%APPDATA%\guia-do-exilado` ou `%APPDATA%\Guia do Exilado`. O app aceita as duas: usa a de sempre, e a
   outra só quando a de sempre não existe e ela tem um `config.json` (`gde-platform/src/paths.rs`).

A camada do Windows entrou em 05/12/2026 por esses caminhos, sem mexer no `app.rs`: o `gde-win32`, a pasta
`gde-platform/src/windows/` e o `start_system` do Windows no `machine.rs`. As decisões tomadas no caminho (atalhos só
com o jogo em foco, o ESC devolvido, o dono da área de transferência, o overlay sem foco, a escala) estão no
[plano da migração](MIGRACAO_RUST.md), Fase 4.

Fica de fora, de propósito: quebrar o `gde-ui` em mais crates, juntar os dois processos no Windows e mover para o
`gde-core` as leituras que não dependem de sistema (como a do `Client.txt`).

## Revisão de 09/12/2026: manutenção

A pedido, depois de uma avaliação da arquitetura (a separação em camadas, os processos e os contratos ficaram como
estavam). Nada muda para o jogador; os testes e o clippy passam como antes.

1. ❌ **CI nos PRs:** proposta (o `linux.yml` e o `windows.yml` rodando sozinhos em todo PR) e recusada pelo
   mantenedor. Os dois continuam à mão e na tag.
2. ✅ **O `app.rs` virou a pasta `app/`.** Eram 4.521 linhas, com um `App` de uns 60 campos misturando a janela, os
   overlays, a checagem de preço, o motor do PoB2, o `Client.txt` e o modo captura. Agora é um arquivo por assunto, e os
   campos vão em grupos (ver a tabela do `gde-ui`). O código das funções não mudou: só o lugar e o caminho dos campos
   (`self.visible` virou `self.window.visible`).
3. ✅ **O `gde-core` ganhou pastas.** Os arquivos com prefixo (`craft_plan.rs`, `price_check.rs`, `pob_verdict.rs`…)
   foram para `craft/`, `price/`, `pob/`, `item/`, `maps/` e `regex_tools/` (ver a tabela do `gde-core`).
4. ✅ **O formato das telas está escrito** (ver "Cada tela é dona das suas mensagens", acima), com o que as telas fazem
   de fato hoje.
5. ✅ **Pequenos:** a `Surface::Overlay`, que sobrou do plano em que os overlays seriam janelas do app no Windows, saiu
   (toda janela do app é a principal); a exceção do relógio do Craft ficou escrita na regra do `gde-core`; e o JSON do
   site cru no `TradeApi` foi pensado e mantido (ver o `gde-net`).
