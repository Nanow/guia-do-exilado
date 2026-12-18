Projeto: Guia do Exilado (open source, MIT, pt-BR e inglês)

O que é: app em **Rust puro** com as funções de Path of Exile 2 do Exile-UI (https://github.com/Lailloken/Exile-UI,
AutoHotkey, MIT), reescritas com interface própria. Só PoE2. Até a 0.6.0 era Angular + Electron; a reescrita foi decisão do
autor de 30/11/2026. Roda no **Linux** (Wayland; medido no COSMIC, Pop!_OS 24.04, com o jogo pelo Proton) e, desde a
0.9.0 (06/12/2026), no **Windows**, ainda em teste (com o jogo, só a tela de login e uma checagem de preço). Quem
preferir continua no Windows com a 0.6.0, que lê a mesma config.

Workspace Cargo: `gde-core` (regras do jogo, puro), `gde-platform` (sistema), `gde-net` (rede), `gde-ui` (iced), `gde-pob`
(o motor do PoB2: o PoB2 que o jogador instalou, num LuaJIT embutido pelo `mlua`, para as subabas do PoB2 na Minha build e o card no jogo) e o binário em `src/main.rs`. À parte, fora do pacote: `gde-importar`, que refaz os dados de `assets/` (poe2db, poe.ninja, Exile-UI).
Dois processos: o app (janela principal, bandeja, log, atalhos, rede) e o dos overlays
(`--overlays`: HUD, popup de item/waystone, menus de macros e de regex, janela de preço, widgets), que abre as janelas pelo
`wlr-layer-shell` ou, onde ele não existe (GNOME, Windows), em janela comum sempre por cima. Um terceiro, só quando pedido:
o do motor do PoB2 (`--pob`), com o Lua do PoB2 atrás de uma cerca de arquivos (só lê a pasta do PoB2, nunca a `userdata/`
nem o `Settings.xml`, que guarda o login do jogador; não grava nada).
Detalhes: docs/ARQUITETURA.md.

Regras que valem sempre (detalhes em docs/REGRAS.md):
- **`gde-core` não conhece iced nem sistema operacional.** Toda regra do jogo fica testável com `cargo test`, sem janela.
- Nada de ler valores ou barras da tela (sem OCR), nada de ler memória, abrir o processo do jogo ou injetar. Respeitar a
  política da GGG (docs/POLITICAS_GGG.md, docs/SEGURANCA.md). Uma tecla do jogador = uma ação; atalhos só com o PoE2 em foco.
- Atalho global no Linux pelo **evdev** lê o teclado inteiro: filtrar na hora, só as combinações configuradas, só com o jogo
  em foco, e **nunca** gravar tecla em arquivo — nem no `debug.log`. O padrão é o atalho do sistema (`--acao <id>`), que não
  lê o teclado.
- Mantenedor: **Nanow**, desde 02/12/2026 (`github.com/Nanow/guia-do-exilado`). Nunca expor nome real, e-mail ou caminhos
  pessoais no código **nem nos binários**.
- Manter o aviso de copyright do Exile-UI e creditar as fontes (PoB, poe2db, poe.ninja) em NOTICE.md. Guia da campanha: texto
  próprio.
- **Tudo em português E em inglês**: interface, guias, campanha, builds, mensagens de erro e da bandeja. Nada de texto fixo em
  português no código; todo texto vai em `assets/i18n/` (a mesma chave nos dois idiomas — um teste cobra).
- Interface e idioma do jogo são separados. **Nome do jogo é sempre o oficial do PoE2DB**, em inglês e em português; rótulo
  curto só encurta com palavras dele. Termo do jogo dentro de texto da interface segue o idioma do **jogo** e vai marcado no
  dicionário (`{game:waystones}`), sem frase que dependa de gênero (docs/REGRAS.md, seção 4).
- Design: tema escuro, cobre/laranja, serifada, azul no HUD. **Nada de cor ou medida escrita à mão — só os tokens do `gde-ui`**
  (`Theme::px`, `theme.rs`). Movimento só por `motion`/`ornaments`; por cima do jogo, só acontecimento.
- O `config.json` (`~/.config/guia-do-exilado/`) é o mesmo que a 0.6.0 em Electron lê e grava: chave desconhecida volta intacta,
  valor estranho cai no padrão, números em `f64`, nada de "consertar" esquisitice que faria os dois divergirem.
- `unsafe` é proibido no workspace (`unsafe_code = "forbid"`). Dependência nova só com licença compatível com a MIT
  (o `cosmic-protocols`, GPL-3.0, não entra).
- Não subir nada ao GitHub e não mudar a versão sem o mantenedor pedir. O atualizador lê as Releases deste repositório.
- Responder em português do Brasil, em linguagem simples. Dizer claramente o que não foi testado dentro do jogo.

Fora do escopo (decisões de 30/11/2026) — não ressuscitar: transmissão de tela no OBS, selo da live, os endereços fixos do autor
e do projeto (Twitch, YouTube, Discord, a documentação antiga), links de perfil dos criadores de build. **Exceção (07/12/2026):**
o GitHub atual do projeto (`github.com/Nanow/guia-do-exilado`) pode aparecer no app, por exemplo no suporte da Ajuda; nenhum
outro endereço do autor ou do projeto.

Particularidades do Linux já medidas:
- Foco do jogo pelo XWayland (`x11rb`, classe `steam_app_2694490`). Sem XWayland, o app assume o jogo em foco.
- Envio de tecla por `/dev/uinput`. Os pacotes não mexem em permissão do sistema.
- **HUD clicável assume o jogo em janela comum.** Em fullscreen sem bordas o overlay aparece, mas o Wine prende o ponteiro:
  o app avisa, e toda ação importante também existe como atalho.

Abrindo o projeto no Windows: os próximos passos já estão definidos em docs/MIGRACAO_RUST.md, "Fase 4 — Windows" (o que
já existe, o que a fase faz, os passos com o que já foi feito marcado e o que só dá para conferir lá). Seguir por ela, sem
começar do zero. A camada do Windows já existe (`crates/gde-platform/src/windows/`, aberta pelo `start_system` de
`crates/gde-ui/src/machine.rs`), e o `unsafe` que ela pede fica só no crate `gde-win32`, não no resto.

Como rodar:
- `cargo run` (abre escondido na bandeja) · `cargo test --workspace --tests` · `cargo clippy --workspace --all-targets -- -D warnings`
- `GDE_USER_DATA=<pasta>` para não mexer na config de verdade; `GDE_SNAPSHOT_DIR` + `GDE_TAB` salvam um PNG da tela e fecham;
  `ICED_BACKEND=tiny-skia` desenha sem placa de vídeo.
- Pacotes: `cargo xtask pacotes` (em `dist/`; `--sistema windows` para o `.exe` portátil e o instalador, daqui mesmo).
- Dados do jogo: `cargo run -p gde-importar -- --help` (e `scripts/importar-craft-poe2db.py` para o Craft).
- Várias compilações ao mesmo tempo estouram a memória: `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_BUILD_JOBS` baixo e um
  `CARGO_TARGET_DIR` próprio para cada uma.

Retomando o trabalho (novo chat): ler docs/STATUS.md (curto: estado, decisões pendentes, próximos passos e "Onde está cada
coisa"). Leia só o que o trabalho pedir:
- mexer em código: docs/ARQUITETURA.md; em regras/estilo: docs/REGRAS.md (seção 8, como trabalhar);
- o que o autor precisa testar no jogo: docs/TESTES_PENDENTES.md; limitações: docs/LIMITACOES.md;
- o que o app faz no sistema e na rede: docs/SEGURANCA.md e docs/PRIVACIDADE.md;
- como uma função funciona (Craft, preço, comparador com o PoB2, guias, builds, guia da campanha): docs/funcionalidades/; memória e desempenho:
  docs/OTIMIZACAO.md;
- o que falta da migração (o Windows, as pendências do Linux), as decisões que a guiaram e as que esperam o mantenedor:
  docs/MIGRACAO_RUST.md;
- histórico: docs/CHANGELOG.md e docs/releases/ (até a 0.6.0, do app em Electron).
