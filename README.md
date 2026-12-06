# Guia do Exilado

Ferramenta de auxílio para quem joga **Path of Exile 2**, em português e em inglês. Projeto open source (MIT), inspirado no
[Exile-UI](https://github.com/Lailloken/Exile-UI) e feito em Rust puro: um executável só, sem navegador embutido e sem
runtime. *[English below](#english).*

- **Segurança e privacidade:** [SEGURANCA.md](docs/SEGURANCA.md) · [PRIVACIDADE.md](docs/PRIVACIDADE.md)
- **Limitações conhecidas:** [LIMITACOES.md](docs/LIMITACOES.md)
- **Créditos:** [NOTICE.md](NOTICE.md)

> **Roda no Linux e, desde a 0.9.0, no Windows, ainda em teste.** No Windows, com o jogo, ela só foi usada na tela de
> login e numa checagem de preço; quem preferir continua com a versão 0.6.0, em Electron, que lê a mesma config.

## O que tem

- **Campanha:** o guia passo a passo, que avança sozinho lendo o log do jogo, com HUD por cima do jogo, cronômetro por ato,
  recompensas e desempenho.
- **Regex:** gerador de buscas para o vendedor (até 250 caracteres, em partes), biblioteca e as suas buscas, com um menu
  rápido dentro do jogo.
- **Mapas:** leitura do waystone copiado, com notas e perfis de risco.
- **Economia** (preços do poe.ninja).
- **Craft:** simulador de craft com a chance de cada modificador, a pool da classe e o gasto pelo poe.ninja.
- **Ferramentas:** alarmes, notas, macros de chat e diário de trocas.
- **Checagem de preço** de um item com uma tecla, no site de trade da GGG.
- **PoB2:** compara um item com a sua build do Path of Building 2 com uma tecla (melhora, troca, quase igual ou piora, com os
  números do PoB2) e busca upgrades no site de trade, simulando cada anúncio na build. Usa o PoB2 que você já tem no
  computador (no Linux, o [Rusty Path of Building](https://github.com/meehl/rusty-path-of-building) do Flathub), sem login;
  também com o jogo em português. Ainda não foi usado dentro do jogo. Como funciona:
  [comparador.md](docs/funcionalidades/comparador.md).

## Baixar e instalar

Na página de Releases deste repositório:

| Arquivo | Para quem | Atualização |
| --- | --- | --- |
| `.AppImage` | Qualquer distribuição: um arquivo só, sem instalar | Se atualiza sozinho, conferindo tamanho e SHA-256 |
| `.deb` | Debian, Ubuntu, Pop!_OS, Mint | O app avisa; quem instala é o gerenciador de pacotes |
| `.rpm` | Fedora, openSUSE | O app avisa |
| `.tar.gz` | Quem prefere descompactar e rodar | O app avisa |
| `-portatil.exe` | Windows 10 ou 11: um arquivo só, sem instalar | Se atualiza sozinho, conferindo tamanho e SHA-256 |
| `-instalador.exe` | Windows 10 ou 11: instala só para o seu usuário, sem administrador, com atalhos | Se atualiza sozinho |

No Windows, os `.exe` não são assinados, e o Windows pode avisar ("Mais informações → Executar assim mesmo"). A config é a
mesma da 0.6.0 (`%APPDATA%\guia-do-exilado`).

No Linux, precisa de glibc 2.35 ou mais nova (Ubuntu 22.04, Debian 12, Fedora 36 em diante) e de um desktop Wayland com
`wlr-layer-shell` para os overlays (COSMIC, KDE, sway, Hyprland; no GNOME eles vão em janela comum pelo X11, sem a região de
clique, e isso nunca foi testado). Só foi testado no COSMIC. Detalhes em
[`empacotamento/linux/LEIA.md`](empacotamento/linux/LEIA.md).

**No Linux, jogue em janela comum** para clicar no HUD: em fullscreen sem bordas o overlay aparece, mas o jogo prende o mouse
(os atalhos continuam funcionando). No Windows, o clique chega também em fullscreen sem bordas.

## Atalhos

**No Windows**, os atalhos são registrados no próprio Windows, só enquanto o jogo está na frente, como na 0.6.0: basta
escolher as teclas em Configurações → Atalhos.

**No Linux**, o Wayland não deixa um app registrar atalho global, então há dois modos (Configurações → Atalhos):

- **Atalho do sistema** (padrão): você registra cada atalho no próprio desktop, chamando o comando abaixo. O app não lê o
  teclado. No COSMIC, `scripts/atalhos-cosmic.py` registra todos de uma vez.
- **Leitura do teclado:** o app lê o teclado e reage só aos atalhos configurados, só com o jogo na frente, sem gravar nada.
  Exige acesso a `/dev/input` (grupo `input`).

| Comando | O que faz |
| --- | --- |
| `guia-do-exilado --acao omnikey` | Copia o item debaixo do mouse e abre o popup |
| `guia-do-exilado --acao priceCheck` · `priceLocked` | Checagem de preço |
| `guia-do-exilado --acao pobCompare` | Compara o item debaixo do mouse com a sua build do PoB2 |
| `guia-do-exilado --acao macroMenu` | Abre e fecha o menu de macros |
| `guia-do-exilado --acao regexMenu` | Abre e fecha o menu rápido de regex |
| `guia-do-exilado --acao macro1` … `macro9` | Manda a macro sem abrir o menu (funciona em tela cheia) |
| `guia-do-exilado --acao hideout` | Manda `/hideout` |
| `guia-do-exilado --acao itemWiki` · `itemDb` · `itemMods` · `itemCraft` | Os botões do popup que está à vista |
| `guia-do-exilado --acao prev` · `next` · `pause` · `toggleHud` | O HUD |

## Perguntas

**É pesado?** Não. Escondido na bandeja, perto de 20 MB de memória; com a janela aberta, perto de 100 MB; os overlays rodam num
processo à parte, que é dispensado com o jogo fechado. (Medido sem o jogo, em 01/12/2026.)

**Corro risco de tomar ban?** O app segue as regras da GGG: uma tecla do jogador = uma ação, sem ler a memória do jogo, sem
injetar nada, sem OCR (leitura de tela). Tudo o que ele faz está em [SEGURANCA.md](docs/SEGURANCA.md).

## Próximos passos

No comparador com o PoB2 (o plano está em [PLANO_COMPARADOR_POB2.md](docs/PLANO_COMPARADOR_POB2.md)):

- **Conferir no jogo** o card, o popup e a busca de upgrades.
- **Trocar pelo Guia** o conjunto de itens, a árvore e o loadout da build, e perfis de build com um código ou um link do
  pobb.in.
- **Na busca:** exigir ou proibir um modificador, avaliar uma busca sua, e frascos, patuás e joias na lista de slots.

## Desenvolvimento

Requisitos: Rust estável (1.88 ou mais novo) e, para compilar, `pkg-config`, `libxkbcommon-dev` e `libwayland-dev`.

```bash
cargo run                                              # abre o app (escondido na bandeja)
cargo test --workspace --tests
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask pacotes                                    # os pacotes em dist/ (--help para os formatos)
```

Para contribuir: [ARQUITETURA.md](docs/ARQUITETURA.md) e [REGRAS.md](docs/REGRAS.md). Estado atual: [STATUS.md](docs/STATUS.md).

## Licença

MIT. Veja [LICENSE](LICENSE). Path of Exile é marca da Grinding Gear Games; este projeto não é afiliado à GGG.

---

## English

A companion tool for **Path of Exile 2**, in Portuguese and English. Open source (MIT), inspired by
[Exile-UI](https://github.com/Lailloken/Exile-UI), written in pure Rust: a single executable, no embedded browser, no
runtime.

> **Runs on Linux and, since 0.9.0, on Windows, still in testing.** On Windows it has only been used with the game on the
> login screen and for one price check; if you prefer, stay on version 0.6.0 (Electron), which reads the same config.

**Features:** campaign guide that advances by itself from the game log, with an in-game HUD and act timer · regex builder for
vendors and gems, with a library and an in-game quick menu · waystone reader · economy (poe.ninja) · Craft
simulator with odds, pool and cost · tools: alarms, notes, chat macros, trade log · one-key price check on the GGG trade site ·
PoB2: compare an item against your Path of Building 2 build with one key (upgrade, trade-off, about the same or downgrade,
with PoB2's numbers) and search the trade site for upgrades, simulating each listing in your build. It uses the PoB2 already on
your computer (on Linux, [Rusty Path of Building](https://github.com/meehl/rusty-path-of-building) from Flathub), with no
login, also with the game in Portuguese; not yet used in-game (how it works, in Portuguese:
[comparador.md](docs/funcionalidades/comparador.md)).

**Download:** from this repository's Releases page. On Windows 10/11, `-portatil.exe` (a single portable file) or
`-instalador.exe` (a per-user installer, no admin rights); both update themselves. The `.exe` files are not signed, so Windows
may warn ("More info → Run anyway"). On Linux, the AppImage updates itself (size and SHA-256 checked); the `.deb`, `.rpm`
and `.tar.gz` only tell you there is a new version. Linux needs glibc 2.35+ and a Wayland desktop with `wlr-layer-shell` for the
overlays (COSMIC, KDE, sway, Hyprland; on GNOME they open as plain always-on-top windows through X11, never tested); only tested on COSMIC. **On Linux, play in windowed mode** to click the HUD:
in borderless fullscreen the game grabs the mouse (shortcuts still work).

**Shortcuts:** on Windows, they are registered with Windows itself, only while the game is in the foreground, as in 0.6.0.
On Linux, Wayland does not let an app register global shortcuts, so there are two modes (Settings → Hotkeys): *system
shortcuts* (default — you bind each one in your desktop to `guia-do-exilado --acao <id>`, and the app never reads the
keyboard; see the table above) or *keyboard reading* (the app reads `/dev/input`, reacts only to your configured shortcuts,
only with the game in the foreground, and never records anything).

**Will I get banned?** The app follows GGG's rules: one key press = one action, no memory reading, no injection, no OCR.
Everything it does is listed in [SEGURANCA.md](docs/SEGURANCA.md); privacy in [PRIVACIDADE.md](docs/PRIVACIDADE.md).

**Next steps** in the PoB2 comparator (the plan, in Portuguese, is in [PLANO_COMPARADOR_POB2.md](docs/PLANO_COMPARADOR_POB2.md)):
check it in-game · switch the build's item set, tree and loadout from the app, and build profiles from a code or a pobb.in
link · in the upgrade search, require or forbid a modifier, evaluate a search of your own, and flasks, charms and jewels in
the slot list.

**Development:** stable Rust (1.88+); `cargo run`, `cargo test --workspace --tests`, `cargo clippy --workspace --all-targets`.
See [ARQUITETURA.md](docs/ARQUITETURA.md).

MIT license. Path of Exile is a trademark of Grinding Gear Games; this project is not affiliated with GGG.
