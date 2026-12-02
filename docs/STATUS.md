# Estado do projeto

Última atualização: 02/12/2026 · app em **Rust**, só Linux · número no `Cargo.toml`: **0.6.0** (herdado; nenhuma Release do app em
Rust foi publicada).

Ponto de partida para retomar o trabalho, inclusive num chat novo. **Mantenha-o curto**: o que não for estado atual tem lugar
próprio, listado em "Onde está cada coisa".

## Para retomar rápido

1. **O app foi reescrito de Angular + Electron para Rust puro** (decisão do autor, 30/11/2026). As abas, os sete overlays, a
   checagem de preço e o atualizador da 0.6.0 foram portados, mais os pacotes Linux. Três funções ficaram fora de propósito:
   a transmissão no OBS, o selo da live e os endereços fixos do autor (Twitch, YouTube, Discord, GitHub, docs).
2. **Só Linux.** O Windows foi adiado em 02/12/2026; quem joga no Windows continua na 0.6.0 em Electron. O caminho para ele
   entrar está pronto: o `trait Platform` e a função `start_system` (ver [ARQUITETURA.md](ARQUITETURA.md)).
3. **Nada foi usado dentro do jogo.** O que falta conferir: [TESTES_PENDENTES.md](TESTES_PENDENTES.md).
4. **Testes:** `cargo test --workspace` com 1.248 testes passando, e `cargo clippy --workspace --all-targets -- -D warnings`
   limpo (02/12/2026).
5. **Subir só quando o autor mandar**, e com a decisão sobre o Windows tomada (abaixo).

## Decisões que esperam o autor

- **Publicar sem o Windows.** O app 0.6.0 no Windows e o app em Rust leem a mesma Release "latest". Uma Release só com pacotes
  Linux faz o Windows anunciar uma versão que não consegue baixar. Caminhos: o Linux como pré-release (nenhum dos dois
  atualizadores vê; baixa-se à mão), ou cada Release levar também o EXE do Electron, gerado de um ramo guardado.
- **Release de teste com AppImage**, para o atualizador rodar de ponta a ponta — num repositório de teste, pelo motivo acima.
- **Suporte:** sem o Discord, a Ajuda não aponta para lugar nenhum. Outro destino, um texto, ou nada?
- **Scripts de importação de dados** (`import-*.mjs`, em Node): continuam em Node, fora do app, ou viram Rust?
- **`malloc_trim` ao fechar a janela** levaria a bandeja de ~40 para ~30 MB, mas exige `unsafe`, que o workspace proíbe.

## Pontos conhecidos, não corrigidos

- O socket da instância única aceita recado de qualquer usuário da máquina, e o WAV do alarme vai para `/tmp` com nome
  previsível (ver [SEGURANCA.md](SEGURANCA.md), "Pontos conhecidos").
- No GNOME (sem `wlr-layer-shell`) não há overlays; a reserva de janela comum sempre no topo não existe.
- O app regrava o `config.json` uma vez na abertura (o Electron grava `1` onde o Rust grava `1.0`): inofensivo.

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
| Pacotes Linux | [`empacotamento/linux/LEIA.md`](../empacotamento/linux/LEIA.md) |
| Dependências corrigidas à mão | [`vendor/LEIA.md`](../vendor/LEIA.md) |
| Itens de teste copiados do jogo | [`crates/gde-core/tests/itens/README.md`](../crates/gde-core/tests/itens/README.md) |

Depois de cada entrega: atualizar este arquivo, o [TESTES_PENDENTES.md](TESTES_PENDENTES.md) e, se mudar a estrutura do código,
a [ARQUITETURA.md](ARQUITETURA.md).
