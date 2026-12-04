# Guia do Exilado

Ferramenta de auxílio para quem joga **Path of Exile 2**, em português e em inglês. Projeto open source (MIT), inspirado no
[Exile-UI](https://github.com/Lailloken/Exile-UI) e feito em Rust puro: um executável só, sem navegador embutido e sem
runtime. *[English below](#english).*

- **Segurança e privacidade:** [SEGURANCA.md](docs/SEGURANCA.md) · [PRIVACIDADE.md](docs/PRIVACIDADE.md)
- **Limitações conhecidas:** [LIMITACOES.md](docs/LIMITACOES.md)
- **Créditos:** [NOTICE.md](NOTICE.md)

> **Esta versão roda só no Linux.** Quem joga no Windows continua com a versão 0.6.0, em Electron.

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

## Baixar e instalar

Na página de Releases deste repositório:

| Arquivo | Para quem | Atualização |
| --- | --- | --- |
| `.AppImage` | Qualquer distribuição: um arquivo só, sem instalar | Se atualiza sozinho, conferindo tamanho e SHA-256 |
| `.deb` | Debian, Ubuntu, Pop!_OS, Mint | O app avisa; quem instala é o gerenciador de pacotes |
| `.rpm` | Fedora, openSUSE | O app avisa |
| `.tar.gz` | Quem prefere descompactar e rodar | O app avisa |

Precisa de glibc 2.35 ou mais nova (Ubuntu 22.04, Debian 12, Fedora 36 em diante) e de um desktop Wayland com
`wlr-layer-shell` para os overlays (COSMIC, KDE, sway, Hyprland; no GNOME eles vão em janela comum pelo X11, sem a região de
clique, e isso nunca foi testado). Só foi testado no COSMIC. Detalhes em
[`empacotamento/linux/LEIA.md`](empacotamento/linux/LEIA.md).

**Jogue em janela comum** para clicar no HUD: em fullscreen sem bordas o overlay aparece, mas o jogo prende o mouse (os atalhos
continuam funcionando).

## Atalhos

O Wayland não deixa um app registrar atalho global, então há dois modos (Configurações → Atalhos):

- **Atalho do sistema** (padrão): você registra cada atalho no próprio desktop, chamando o comando abaixo. O app não lê o
  teclado. No COSMIC, `scripts/atalhos-cosmic.py` registra todos de uma vez.
- **Leitura do teclado:** o app lê o teclado e reage só aos atalhos configurados, só com o jogo na frente, sem gravar nada.
  Exige acesso a `/dev/input` (grupo `input`).

| Comando | O que faz |
| --- | --- |
| `guia-do-exilado --acao omnikey` | Copia o item debaixo do mouse e abre o popup |
| `guia-do-exilado --acao priceCheck` · `priceLocked` | Checagem de preço |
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

Planejado, ainda não começado. O plano, com as fases e as opções de implementação, está em
[PLANO_COMPARADOR_POB2.md](docs/PLANO_COMPARADOR_POB2.md).

- **Comparar um item com a sua build do Path of Building 2:** com uma tecla em cima do item, o app diz se ele melhora ou piora
  a sua build e quanto mudam o DPS, o EHP, a vida, o escudo de energia e as resistências. Também com o jogo em português.
- **Buscar upgrades no site de trade:** o app monta a busca com o que mais pesa na sua build, simula cada anúncio no Path of
  Building 2 e ordena pelo ganho real ou pelo ganho por preço.
- **Melhorias junto:** perfis de build (o arquivo do PoB2, que recarrega sozinho quando você salva, um código ou um link do
  pobb.in), troca de conjunto de itens, árvore e loadout, e comparação em cada lugar onde o item cabe (Anel 1 ou Anel 2, por
  exemplo).

O app vai usar o Path of Building 2 que você já tem no computador (no Linux, o
[Rusty Path of Building](https://github.com/meehl/rusty-path-of-building) ou o PoB2 pelo Wine), sem login.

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

> **This version runs on Linux only.** Windows players stay on version 0.6.0 (Electron).

**Features:** campaign guide that advances by itself from the game log, with an in-game HUD and act timer · regex builder for
vendors and gems, with a library and an in-game quick menu · waystone reader · economy (poe.ninja) · Craft
simulator with odds, pool and cost · tools: alarms, notes, chat macros, trade log · one-key price check on the GGG trade site.

**Download:** from this repository's Releases page. The AppImage updates itself (size and SHA-256 checked); the `.deb`, `.rpm`
and `.tar.gz` only tell you there is a new version. Needs glibc 2.35+ and a Wayland desktop with `wlr-layer-shell` for the
overlays (COSMIC, KDE, sway, Hyprland; on GNOME they open as plain always-on-top windows through X11, never tested); only tested on COSMIC. **Play in windowed mode** to click the HUD:
in borderless fullscreen the game grabs the mouse (shortcuts still work).

**Shortcuts:** Wayland does not let an app register global shortcuts, so there are two modes (Settings → Hotkeys): *system
shortcuts* (default — you bind each one in your desktop to `guia-do-exilado --acao <id>`, and the app never reads the
keyboard; see the table above) or *keyboard reading* (the app reads `/dev/input`, reacts only to your configured shortcuts,
only with the game in the foreground, and never records anything).

**Will I get banned?** The app follows GGG's rules: one key press = one action, no memory reading, no injection, no OCR.
Everything it does is listed in [SEGURANCA.md](docs/SEGURANCA.md); privacy in [PRIVACIDADE.md](docs/PRIVACIDADE.md).

**Next steps** (planned, not started; the plan, in Portuguese, is in [PLANO_COMPARADOR_POB2.md](docs/PLANO_COMPARADOR_POB2.md)):
compare an item against your Path of Building 2 build with one key (better or worse, and how DPS, EHP, life, energy shield
and resistances change; also with the game in Portuguese) · search the trade site for upgrades, simulating each listing in
PoB2 and sorting by real gain or gain per price · build profiles (the PoB2 file, reloaded when you save it, a code or a
pobb.in link), item set, tree and loadout switching, and comparison in every slot the item fits. It will use the Path of
Building 2 already on your computer (on Linux, [Rusty Path of Building](https://github.com/meehl/rusty-path-of-building) or
PoB2 through Wine), with no login.

**Development:** stable Rust (1.88+); `cargo run`, `cargo test --workspace --tests`, `cargo clippy --workspace --all-targets`.
See [ARQUITETURA.md](docs/ARQUITETURA.md).

MIT license. Path of Exile is a trademark of Grinding Gear Games; this project is not affiliated with GGG.
