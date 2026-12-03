# Estado do projeto

Última atualização: 02/12/2026 · app em **Rust**, só Linux · número no `Cargo.toml`: **0.6.0** (herdado; nenhuma Release do app em
Rust foi publicada).

Ponto de partida para retomar o trabalho, inclusive num chat novo. **Mantenha-o curto**: o que não for estado atual tem lugar
próprio, listado em "Onde está cada coisa".

## Para retomar rápido

1. **O app foi reescrito de Angular + Electron para Rust puro** (decisão do autor, 30/11/2026). As abas, os sete overlays, a
   checagem de preço e o atualizador da 0.6.0 foram portados, mais os pacotes Linux. Três funções ficaram fora de propósito:
   a transmissão no OBS, o selo da live e os endereços fixos do autor (Twitch, YouTube, Discord, GitHub, docs). **Guias e
   Builds estão ocultas** desde 02/12/2026, a pedido: fora do cabeçalho, com o código e os dados no lugar (`Tab::HIDDEN`).
2. **Só Linux.** O Windows foi adiado em 02/12/2026; quem joga no Windows continua na 0.6.0 em Electron. O caminho para ele
   entrar está pronto: o `trait Platform` e a função `start_system` (ver [ARQUITETURA.md](ARQUITETURA.md)).
3. **Quase nada foi usado dentro do jogo:** só o HUD, em 01/12/2026 (aparecer por cima do jogo, as setas, fechar e religar,
   arrastar, o foco indo e voltando). O que falta conferir: [TESTES_PENDENTES.md](TESTES_PENDENTES.md).
4. **Testes:** `cargo test --workspace` com 1.311 testes passando (28 do `gde-importar`), e `cargo clippy --workspace --all-targets -- -D warnings`
   limpo (02/12/2026).
5. **Mantido por Nanow desde 02/12/2026**, em `github.com/Nanow/guia-do-exilado`. O atualizador lê as Releases daqui, e não
   as do app 0.6.0 em Electron: publicar aqui não afeta quem usa aquele app no Windows. Subir só quando o mantenedor mandar.

## Decisões que esperam o mantenedor

- **A primeira Release com AppImage**, para o atualizador rodar de ponta a ponta.
- **Suporte:** sem o Discord, a Ajuda não aponta para lugar nenhum. Outro destino, um texto, ou nada?
- **`malloc_trim` ao fechar a janela** levaria a bandeja de ~40 para ~30 MB, mas exige `unsafe`, que o workspace proíbe.

## Pontos conhecidos, não corrigidos

- O socket da instância única aceita recado de qualquer usuário da máquina, e o WAV do alarme vai para `/tmp` com nome
  previsível (ver [SEGURANCA.md](SEGURANCA.md), "Pontos conhecidos").
- No GNOME (sem `wlr-layer-shell`) não há overlays; a reserva de janela comum sempre no topo não existe.
- O app regrava o `config.json` uma vez na abertura (o Electron grava `1` onde o Rust grava `1.0`): inofensivo.
- **Checagem de preço, modificadores** (revisão de 02/12/2026, com a lista real do site e os itens de `tests/itens/`): ~8% dos
  prefixos e sufixos não viram filtro e só aparecem contados como "não reconhecida(s)". Causas: "reduced" no item contra
  "increased" no site (o "reduced Attribute Requirements" está em 39 das 43 classes do Craft), número fixo no texto do site
  ("40% of Glory", "within 2m", o "60 seconds" do Headhunter), singular e plural, "(Charm)"/"(Flask)", o "+4(3)" de valor
  aumentado e o grupo `sanctum` das relíquias. E 8 modificadores locais de armadura e arma (Armour, Evasion, Energy Shield,
  Attack Speed, Accuracy, Block) usam o id global do site em vez do "(Local)". Tudo em `crates/gde-core/src/price.rs`
  (`build_plan`, `types_for`); os testes de preço usam uma lista do site feita à mão, com 6 modificadores.
- O `scripts/atalhos-cosmic.py` registra o `Ctrl+D` e o `Ctrl+Alt+D` da checagem de preço no desktop (decisão do mantenedor,
  02/12/2026). Eles valem fora do jogo também: o terminal e o navegador deixam de receber essas teclas. Para tirar:
  `python3 -I scripts/atalhos-cosmic.py priceCheck= priceLocked=`.

## Corrigido em 02/12/2026, sem teste no jogo

Os defeitos achados na revisão dos documentos: a frase oficial da GGG na tela Sobre ([POLITICAS_GGG.md](POLITICAS_GGG.md),
ponto 6), o "Copiar item" do Craft, os textos que não batiam com o código, o "({code})" sem número, a cópia do preço no modo
atalho do sistema, as capas e a prévia soltas ao fechar a janela, entre outros. **O Flux mudou de regra:** troca todas as
resistências, como diz o texto do jogo, e não mais uma ([funcionalidades/craft.md](funcionalidades/craft.md)).

**Craft, pool por tipo de modificador** (a pedido, depois da revisão da checagem de preço): a pool, a busca, o tier e a
estrela das chances passaram a ser por tipo, não por família. Antes, numa varinha, o Fire, o Cold, o Lightning, o Chaos e o
Spell Physical Damage viravam uma linha só, e os tiers de cintos, amuletos e cajados saíam errados. A regra do jogo (um por
família no item) não mudou. Detalhes: [funcionalidades/craft.md](funcionalidades/craft.md), "Família e tipo".

## Próximos passos

- **Windows**, se o autor quiser: foco do jogo, envio de tecla e área de transferência pelo crate `windows`, overlays pelo
  `winit`, instalador e um `.exe` portátil de verdade.
- Profit Calculator (hoje "em breve" em Ferramentas), o resto do Craft e as próximas fases da checagem de preço.

## Onde está cada coisa

| Assunto | Arquivo |
| --- | --- |
| O que o app faz (visão do jogador) | [README](../README.md) |
| Como o código é organizado | [ARQUITETURA.md](ARQUITETURA.md) |
| Regras do projeto e como trabalhar | [REGRAS.md](REGRAS.md) |
| Segurança, privacidade, regras da GGG | [SEGURANCA.md](SEGURANCA.md) · [PRIVACIDADE.md](PRIVACIDADE.md) · [POLITICAS_GGG.md](POLITICAS_GGG.md) |
| Limitações conhecidas · o que testar no jogo | [LIMITACOES.md](LIMITACOES.md) · [TESTES_PENDENTES.md](TESTES_PENDENTES.md) |
| Como cada função funciona | [Visão por aba](funcionalidades/visao-por-aba.md) e os outros arquivos de `funcionalidades/` |
| Memória e desempenho · o que veio do Exile-UI | [OTIMIZACAO.md](OTIMIZACAO.md) · [migracao-exile-ui.md](migracao-exile-ui.md) |
| Estudos e a arte dos atos | [ESTUDO_CRAFT.md](ESTUDO_CRAFT.md) · [ESTUDO_PRICE_CHECK.md](ESTUDO_PRICE_CHECK.md) · [ARTE_PROMPTS.md](ARTE_PROMPTS.md) |
| Histórico (até a 0.6.0, em Electron) | [CHANGELOG.md](CHANGELOG.md) · [`releases/`](releases/) · [BRIEFING_INICIAL.md](BRIEFING_INICIAL.md) · [PROPOSTA_ORGANIZACAO_DOCS.md](PROPOSTA_ORGANIZACAO_DOCS.md) |
| Pacotes Linux | [`empacotamento/linux/LEIA.md`](../empacotamento/linux/LEIA.md) |
| Dependências corrigidas à mão | [`vendor/LEIA.md`](../vendor/LEIA.md) |
| Itens de teste copiados do jogo | [`crates/gde-core/tests/itens/README.md`](../crates/gde-core/tests/itens/README.md) |

Depois de cada entrega: atualizar este arquivo, o [TESTES_PENDENTES.md](TESTES_PENDENTES.md) e, se mudar a estrutura do código,
a [ARQUITETURA.md](ARQUITETURA.md).
