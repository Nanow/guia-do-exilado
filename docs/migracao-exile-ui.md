# Migração dos módulos do Exile-UI (só PoE2)

Movida do `STATUS.md`. Referência: Exile-UI (AutoHotkey, MIT) em https://github.com/Lailloken/Exile-UI.

A situação vale para o app em Rust (02/12/2026). Os módulos citados ficam em `crates/`: `core/` é o `gde-core`, `platform/` o
`gde-platform`, `net/` o `gde-net` e `ui/` o `gde-ui`. **Quase nada do app em Rust foi usado dentro do jogo**: só testes curtos
do autor em 01/12/2026 (o HUD, o popup de item e uma passada por mapa no Histórico). O que falta conferir jogando está em
[TESTES_PENDENTES.md](TESTES_PENDENTES.md).

| Módulo do Exile-UI | Situação | Onde está aqui |
| --- | --- | --- |
| Act-Tracker (guia, areaIDs, condições) | ✅ Migrado (guia próprio) | `core/src/guide_engine.rs`, `assets/data/guide.json` e `areas.json`; regras em [funcionalidades/guide-engine.md](funcionalidades/guide-engine.md) |
| Leitura do Client.txt | ✅ Migrado | `platform/src/log_watcher.rs`, `log_state.rs` e `poe_paths.rs` (acha o arquivo na Steam e no prefixo do Proton) |
| Timer da campanha + CSV | ✅ Migrado e ampliado (pausa no endgame) | `core/src/timer.rs`, `ui/src/progress.rs`; o CSV em `platform/src/exports.rs` |
| Indicador de nível da área | ✅ Migrado (fórmula do PoE2) | `core/src/level.rs` |
| Search-strings | ✅ Reescrito sem leitura de tela | Ferramentas › **Regex**: `core/src/regex_tools/mod.rs`, `regex_tools/library.rs`, `regex_tools/saved.rs`, `ui/src/screens/tools/regex/`; menu rápido em `ui/src/overlays/quick.rs` |
| Item info (item-checker) | 🟡 Parcial: o item é lido com tiers e faixas (Ctrl+Alt+C), mas o popup só tem os botões Wiki, PoE2DB, modificadores (PoE2DB) e Craft of Exile. Os tiers aparecem na janela de preço; a ficha de tiers e rolagem do item-checker não existe | `core/src/item/mod.rs`, `item/lang.rs` (cliente em português), `item/card.rs`; popup em `ui/src/overlays/item.rs` |
| Omnikey | 🟡 Parcial: só o popup de item e de waystone (manda Ctrl+Alt+C com o jogo em foco) | `ui/src/ingame.rs`; a tecla sai por `platform/src/linux/keyboard.rs` |
| Map-info | ✅ Migrado e redesenhado (caveiras/estrelas) | Aba **Mapas**: `core/src/maps/mod.rs`, `maps/profiles.rs`, `ui/src/screens/maps/`; o popup do waystone em `ui/src/overlays/item.rs` |
| Chat macros | ✅ Migrado e redesenhado | **Ferramentas → Macros** (`ui/src/screens/tools/macros.rs`), menu em `ui/src/overlays/macros.rs`, regras em `core/src/macros.rs` |
| (extra) Checagem de preço, modelo Exiled Exchange 2 | ✅ Portada da 0.6.0 | `core/src/price/mod.rs`, `price/check.rs`, `price/tip.rs`; `net/src/trade.rs`; `ui/src/price.rs` e a janela em `ui/src/overlays/price.rs`. Ver [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md) |
| Alarme/timer (contagem regressiva e cronômetro, com som) | ✅ Migrado | **Ferramentas → Alarmes** (`ui/src/screens/tools/alarms.rs`), regras em `core/src/tools.rs`, som em `platform/src/sound.rs`; até 3 alarmes no rodapé do HUD e o widget `ui/src/overlays/widget_alarm.rs` |
| Bloco de notas | ✅ Migrado, com notas fixas por cima do jogo | **Ferramentas → Notas** (`ui/src/screens/tools/notes.rs`), salvas em `ferramentas.json` (`ui/src/tools_desk.rs`); o widget `ui/src/overlays/widget_note.rs` |
| Statlas (atlas: mapas, chefes e estatísticas) | ✅ Sem OCR | **Mapas → Histórico** (`ui/src/screens/maps/atlas.rs`), passadas em `mapas.json` (`ui/src/map_log.rs`), `assets/data/atlas-maps.json`. Escolhe o mapa na lista ou segue o mapa atual (Client.txt); tempo e mortes por passada. Sem imagens de layout/chefe (não há onde pô-las, e nenhuma foi copiada do Exile-UI: é arte do jogo). Sem contagem de kills |
| Vaal Street (exchange e async trade) | ✅ Versão sem tela | **Ferramentas → Trocas** (`ui/src/screens/tools/trades.rs`, `core/src/tools.rs`): calculadora de razão e diário de compras/vendas com saldo, tudo preenchido à mão. Sem log automático nem repreço (dependiam de ler a tela) |
| Rune-Ninja e Stash-Ninja (preços sobre a tela) | ✅ Alternativa sem tela | Aba **Economia** (`ui/src/screens/economy/`, `core/src/economy.rs`): as 13 categorias do poe.ninja (moedas, runas, núcleos d'alma, essências...) em Divine/Exalted, com gráfico de 7 dias e conversor. O overlay sobre o inventário/stash não é feito (exigiria ler a tela) |
| Act-decoder, cheat sheets, map tracker, anoints, sanctum, lootfilter, seed-explorer, TLDR | ⬜ Não iniciado | — |
| Geartracker, PoB import, árvore de passivas | ⬜ Fora do escopo atual | — |
