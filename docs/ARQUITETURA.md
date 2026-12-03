# Arquitetura do Guia do Exilado

Como o app em Rust é organizado, para quem for contribuir. As regras do projeto estão em [REGRAS.md](REGRAS.md); o que o app
faz no sistema e na rede, em [SEGURANCA.md](SEGURANCA.md) e [PRIVACIDADE.md](PRIVACIDADE.md); o estado das entregas, em
[STATUS.md](STATUS.md).

O app é Rust puro: sem navegador embutido, sem JavaScript, sem runtime. Um executável só, com fontes, dados, ilustrações e
ícones dentro. Hoje roda **só no Linux** (ver [LIMITACOES.md](LIMITACOES.md)).

## Camadas

```
guia-do-exilado                         (src/main.rs)
  ├─ sem argumento        → o app: janela principal, bandeja, leitura do Client.txt, atalhos, rede
  │     └─ abre e vigia → guia-do-exilado --overlays   (processo dos overlays: HUD, popups, menus, preço, widgets)
  └─ --acao <id>          → entrega uma ação ao app que já está aberto e sai (modo "atalho do sistema")
```

**Dois processos, de propósito.** Os overlays desenham por cima do jogo pelo `wlr-layer-shell`, num motor próprio
(`iced_layershell`); a janela principal usa o motor comum do iced (`winit`). Separados, uma queda do driver de vídeo no
processo dos overlays não derruba o Guia: o app percebe, registra no `debug.log` e abre outro (até 4 vezes por minuto).
O app nunca espera pelo processo dos overlays, e quando um menu está com o teclado do jogador, o processo é vigiado:
travado por mais de 2,5 s, é encerrado e o compositor devolve o foco.

O app é o dono do **estado do jogo** (guia, cronômetro, nível, preço) e manda ao processo dos overlays um retrato pronto
para desenhar; o processo devolve só o que o jogador clicou. A conversa é uma linha de JSON por recado, pela entrada e pela
saída padrão (`gde-ui/src/overlays/wire.rs`).

## O workspace

Workspace Cargo com quatro crates (pacotes de código) do app, o binário `guia-do-exilado` e uma ferramenta à parte:

| Crate | O que é | Conhece o sistema? |
| --- | --- | --- |
| `gde-core` | Tipos e regras do jogo: guia da campanha, item copiado, preço, craft, regex, mapas, config | **Não.** Nada aqui abre arquivo, olha o relógio, sorteia número ou desenha tela |
| `gde-platform` | Camada de sistema: pastas, gravação atômica, `debug.log`, instância única, bandeja, foco do jogo, atalhos, envio de tecla, área de transferência, `Client.txt` | Sim — e é o único |
| `gde-net` | Rede: site de trade da GGG, poe.ninja e o atualizador pelo GitHub Releases | Só a rede |
| `gde-ui` | Interface em iced: tema, componentes, as abas, os overlays e o laço do app | Pelo `gde-platform` |
| `gde-importar` | **Fora do app**: refaz os dados do jogo em `assets/` (ver "Dados", abaixo). Não entra no pacote | Lê e grava `assets/`, pede aos sites |

**A regra que paga depois: `gde-core` não conhece iced nem sistema operacional.** O instante, o sorteio e os dados da
rede entram como parâmetro. Toda regra do jogo se testa com `cargo test -p gde-core`, sem abrir janela.

**A camada de sistema é um contrato.** O `trait Platform` e o `trait TrayIcon` (`gde-platform/src/platform.rs`) dizem o
que o app precisa do sistema, e nada mais. A interface guarda `Option<Box<dyn Platform>>`: peça que falta (sem XWayland,
sem `/dev/uinput`, sem bandeja) vira linha no `debug.log` e função que recusa, nunca queda. O único lugar da interface que
sabe em qual sistema está é a função `start_system`, em `gde-ui/src/app.rs`. O Windows entra por ali (ver
[STATUS.md](STATUS.md)).

**Regras do compilador** (`Cargo.toml` do workspace): `unsafe_code = "forbid"` e `clippy::unwrap_used = "warn"` (o
`clippy.toml` libera `unwrap` nos testes). Padrão escrito no código usa `.expect("padrão fixo")`.

## `gde-core` — as regras do jogo

| Módulo | O que é |
| --- | --- |
| `config` | `config.json`, no formato que o app em Electron também lê, com as migrações de versão |
| `state` | `state.json`: onde o jogador parou e o cronômetro |
| `i18n` | Idioma da interface e os termos do jogo (`{game:...}`, ver [REGRAS.md](REGRAS.md)) |
| `data` | Os arquivos de `assets/data/` em structs; nomes e termos no idioma do jogo |
| `guide_engine` | Que passo do guia mostrar e quando avançar sozinho |
| `timer` · `level` · `rewards` · `campaign` | Cronômetro por ato, indicador de nível, recompensas e as contas de Recompensas e Desempenho |
| `item` · `item_lang` · `item_card` | Lê o item copiado (Ctrl+C e Ctrl+Alt+C), traduz o copiado em português e monta o popup |
| `price` · `price_check` · `price_tip` | Do item lido à busca no site de trade, o resultado pronto para a janela e a prévia do anúncio |
| `craft` · `craft_bench` · `craft_odds` · `craft_prices` | O simulador de craft (patch 0.5.x), a bancada, as chances e o gasto |
| `regex_tools` · `regex_library` · `regex_saved` | As buscas que o jogador cola no jogo, a biblioteca e Meus RegEx com o menu rápido |
| `maps` · `map_profiles` | Waystones (leitura, notas, busca) e os perfis de risco e de farm |
| `economy` · `builds` · `guides` · `tools` | As contas da Economia, o catálogo de builds, a biblioteca de guias e a aba Ferramentas |
| `macros` · `hotkeys` | O menu de macros e o que vai para o chat; os atalhos, a captura de tecla e os conflitos |
| `hud` · `overlay` | O retrato do HUD e a geometria dos overlays (tamanho, zoom pela altura da tela, posição) |

## `gde-platform` — o sistema

| Módulo | O que é |
| --- | --- |
| `platform` | O contrato (`Platform`, `TrayIcon`) e a tradução da config em atalhos |
| `linux/focus` | Qual janela está na frente e se é o PoE 2 (XWayland, pelo `x11rb`) |
| `linux/toplevel` | Reserva do Wayland: "existe janela do jogo aberta?" pelo `ext_foreign_toplevel_list_v1` |
| `linux/hotkeys` · `keys` · `linux/keymap` | Atalho global pelo evdev; a combinação como está na config; nome de tecla → número do kernel |
| `linux/keyboard` | Envio de tecla ao jogo, por `/dev/uinput` |
| `linux/clipboard` | Área de transferência, lida só com o jogo em foco |
| `linux/layer` | O compositor sabe desenhar overlays (`wlr-layer-shell`)? |
| `linux/environment` | Na abertura, escolhe o driver de vídeo e recomeça o processo com ele; devolve memória ao fechar a janela |
| `access` | O Guia pode ler `/dev/input` e gravar em `/dev/uinput`? (o "aviso de administrador" do Linux) |
| `poe_paths` · `log_watcher` · `log_state` | Onde está o `Client.txt`, a leitura do final dele e o que ela diz do personagem |
| `instance` | Uma instância só; a segunda abertura e o `--acao` avisam a primeira |
| `tray` | Ícone na bandeja (StatusNotifierItem) |
| `store` · `paths` · `log` · `exports` · `local_time` · `sound` · `system` | JSON na pasta de dados, as pastas, o `debug.log`, o CSV das campanhas, a hora local, o som do alarme e leituras do ambiente |

## `gde-net` — a rede

Tudo **bloqueante** (sem tokio): quem chama roda numa thread (`gde-ui/src/net_task.rs`) e o resultado volta como
mensagem. A interface conversa com o `trait TradeApi`, não com o cliente concreto, então cada tela se testa com um site de
mentira e nenhum teste usa a rede.

| Módulo | O que é |
| --- | --- |
| `http` | O transporte (`ureq` 3 com rustls), a **lista fechada de hosts** e o `NoNetwork` dos testes |
| `gate` | Os limites de cada família de pedidos, lidos dos cabeçalhos `X-Rate-Limit-*` |
| `trade` | Site de trade e poe.ninja, cache em memória e as listas do site em disco (`price-data/`) |
| `updater` | A última Release do GitHub e a troca do AppImage no lugar, com tamanho e SHA-256 |
| `error` | O erro sem texto: a interface escolhe a frase no dicionário (`net.err.*`) |

Os hosts, o que vai em cada pedido e quando: [PRIVACIDADE.md](PRIVACIDADE.md).

## `gde-ui` — a interface

| Onde | O que é |
| --- | --- |
| `app.rs` | Junta tudo: estado, mensagens, as janelas (`iced::daemon`), a bandeja e o `start_system` |
| `shell.rs` | O quadro da janela: cabeçalho com a marca e as abas, barra de estado embaixo |
| `screens/` | Uma pasta por aba: `campaign`, `regex`, `maps`, `guides`, `builds`, `craft` (a bancada, aba própria desde 02/12/2026), `economy`, `tools` (alarmes, notas, macros, trocas), `settings`, mais `help` e `coming_soon` |
| `overlays/` | Os overlays: `hud`, `item` (popup de item e waystone), `macros`, `quick` (menu rápido de regex), `price` (janela de preço e prévia), `widget_alarm` e `widget_note`; `process` (o lado do app), `stage` (o processo dos overlays), `wire` (a conversa), `measure` (onde cada um recebe clique) |
| `ingame.rs` | O que o jogador faz dentro do jogo: copiar um item, abrir um menu, mandar uma macro, procurar no vendedor |
| `progress.rs` · `map_log.rs` · `tools_desk.rs` | Os arquivos do jogador: `state.json`, `mapas.json`, `ferramentas.json` |
| `price.rs` · `updates.rs` | A checagem de preço e o atualizador do lado da interface |
| `theme.rs` · `widgets.rs` | O design system: cores, escala de texto, fontes e os componentes |
| `motion.rs` · `ornaments.rs` | O movimento e os enfeites desenhados |
| `art.rs` · `game_icons.rs` | As ilustrações e os ícones dos itens, embutidos |

**Cada tela é dona das suas mensagens e do seu estado.** A tela declara o próprio `Message`, o próprio `State` e um
`Action` com o que ela não resolve sozinha (gravar a config, trocar o idioma). A raiz só embrulha
(`app::Message::Settings(settings::Message)`) e atende o `Action`. Assim a tela se testa sozinha, sem `App` e sem janela.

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
| `i18n/` | `pt-BR.lang` e `en.lang` (`chave = valor`), e em `app/` as chaves escritas à mão, um par de arquivos por área. Os dois primeiros nasceram dos dicionários do app em Electron (`scripts/i18n-do-ts.py`); sem o código antigo, eles são a fonte e se editam à mão |
| `fontes/` | Cinzel e EB Garamond (SIL OFL), embutidas |
| `arte/` · `guias/` · `builds/` | Ilustrações dos atos, capas dos guias e das builds, em WebP |
| `icons/` | Ícones dos itens do jogo (WebP sem perda, 4,7 MB), embutidos pelo `build.rs` do `gde-ui` — um ícone novo na pasta entra sem mexer no código |
| `icones/` · `marca/` | Ícones da interface e do app; o estandarte |

Os nomes do jogo vêm do PoE2DB: `data/names-pt.json` (classes, bases, únicos, áreas, itens), `data/modificadores.tsv`,
`data/map-mods-nomes.tsv` e `data/textos-do-jogo.tsv`.

**De onde os dados vêm e como se refazem.** Os do Craft, com `scripts/importar-craft-poe2db.py` (pede ao PoE2DB). O resto,
com o `gde-importar` (`cargo run -p gde-importar -- --help`), porte dos scripts em Node do app antigo:

| Comando | Fonte | Grava |
| --- | --- | --- |
| `areas-e-gemas <pasta>` · `mods-de-mapa <pasta>` | Uma cópia do Exile-UI | `data/areas.json`, `data/gems.json` · `data/map-mods.json` |
| `augments <pasta>` | Uma cópia do Exiled Exchange 2 | `data/augments.json` |
| `missoes` | poe2db (`/us/Quest` e `/pt/Quest`) | `data/quests.json` |
| `nomes` · `chefes` · `itens-de-recompensa` | poe2db (`/pt/`) | `data/names-pt.json` |
| `nomes-extra` | `crates/gde-importar/names-pt-extra.txt` | `data/names-pt.json` |
| `recompensas-no-guia` | `data/quests.json` | `data/guide.json` |
| `icones` | poe.ninja | `icons/ninja/`, `icons/misc/`, `data/icons.json` |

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
| `debug.log` | Diagnóstico. **Nunca** recebe tecla nenhuma (ver [SEGURANCA.md](SEGURANCA.md)) |

A planilha das campanhas vai para `Documentos/Guia do Exilado/campanhas-poe2.csv` (com `GDE_USER_DATA`, para dentro dela).

## Testar sem o jogo

```bash
cargo test --workspace                       # todos os testes, sem rede e sem janela
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p gde-core                       # só as regras do jogo
cargo test -p gde-importar                   # o importador, contra os dados de hoje (sem rede)
```

| Variável | Para quê |
| --- | --- |
| `GDE_USER_DATA` | Troca a pasta de dados, para não mexer na config de verdade |
| `GDE_SNAPSHOT_DIR` + `GDE_TAB` | Modo captura: abre a aba, salva um PNG e fecha. `GDE_SECTION` escolhe a subtela; `GDE_SNAPSHOT_FRAME` e `GDE_SNAPSHOT_STEP`, o quadro |
| `GDE_MOTION` | `live`, `subtle` ou `off`: força o ritmo das animações, para medir e capturar |
| `GDE_AMBIENTE=0` | Desliga a escolha do driver de vídeo na abertura |
| `ICED_BACKEND=tiny-skia` | Do iced: desenha sem placa de vídeo |

Cada parte tem um exemplo que desenha em PNG, sem janela e sem rede (`cargo run -p gde-ui --example <nome> -- <pasta>`):
`hud`, `popups`, `regex`, `campanha`, `mapas`, `guias`, `economia`, `ferramentas`, `craft`, `configuracoes`, `preco`,
`atualizador`. A camada de sistema tem três para conferir com o jogo rodando: `cargo run -p gde-platform --example log`,
`foco -- 60` e `atalhos -- 120`. O `cargo run -p gde-net --example sonda_rede` **faz pedidos de verdade**.

## Pacotes e CI

`scripts/empacotar-linux.sh` gera `.deb`, `.rpm`, AppImage e `.tar.gz` em `dist/`, com `SHA256SUMS`. Ele compila em release
trocando os caminhos da pasta pessoal por neutros e **recusa** empacotar binário que ainda tenha a pasta pessoal dentro.
O que cada pacote faz: [`empacotamento/linux/LEIA.md`](../empacotamento/linux/LEIA.md). A CI
(`.github/workflows/linux.yml`, à mão, sem publicar) compila em Ubuntu 22.04 (glibc 2.35), roda o clippy, os testes e
guarda os pacotes como artefato. O `.github/workflows/release.yml` roda essa mesma CI quando chega uma tag `vX.Y.Z` e cria a
Release como **rascunho**, que o mantenedor publica à mão (passo a passo em [REGRAS.md](REGRAS.md), seção 1.1).

## Dependências corrigidas à mão (`vendor/`)

Duas, pelo `[patch.crates-io]` do `Cargo.toml`, com o motivo em [`vendor/LEIA.md`](../vendor/LEIA.md):
`iced_exdevtools` (não compilava com o `winit-core` em uso) e `clipboard_wayland` (derrubava a conexão com o Wayland ao
fechar uma janela). Quando sair versão consertada, apaga-se a pasta e o `[patch]`.
