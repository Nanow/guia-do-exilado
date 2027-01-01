# Plano da migração para Rust

O Guia do Exilado foi reescrito de Angular + Electron para **Rust puro** (decisão de 30/11/2026). Prioridade: **Linux**; o
Windows vem por último. Mantido por Nanow desde 02/12/2026.

**Onde está (11/12/2026):** a migração do Linux está feita e publicada. A **0.7.0**, a primeira versão em Rust, saiu em
03/12/2026 (tag `v0.7.0`, pelo `release.yml`); a 0.8.0, em 04/12/2026; a **0.9.0**, a primeira com o Windows (em teste), em
06/12/2026, a 0.9.1 no mesmo dia, a 0.9.2 em 07/12/2026, a 0.9.3 em 08/12/2026, a 0.9.4, a 0.9.5, a 0.9.6 e a 0.9.7 em 09/12/2026, a 0.9.8, a 0.9.9, a 0.9.10 e a 0.9.11 em 10/12/2026, a 0.9.12, a 0.9.13 e a 0.9.14 em 11/12/2026, a 0.9.15 em 12/12/2026, a 0.9.16 em 13/12/2026, a 0.9.17 e a 0.9.18 em 14/12/2026, a 0.9.19 e a 0.9.20 em 15/12/2026, a 0.9.21 em 16/12/2026, a 0.9.22 em 18/12/2026, a 0.9.23 e a 0.9.24 em 21/12/2026, a 0.9.25 em 27/12/2026, a 0.9.26 em 28/12/2026 e a 0.9.27 e a 0.9.28 em 01/01/2027. Quem preferir
continua no Windows com a 0.6.0 em Electron, que só existe no git (commit `5968c5e`). Pouco foi usado dentro do jogo:
conferir isso é a Fase 2.

Este arquivo guarda só o que serve daqui para frente: o que ficou fora de propósito, as decisões que continuam valendo, as
fases que faltam, o checklist de paridade, os riscos e as decisões que esperam o mantenedor. Até 03/12/2026 ele ficava fora
do repositório, com o relato de cada fase (medições, achados, a ordem das coisas). Esse relato não foi guardado: o que dele
ainda importa está aqui ou nos documentos abaixo.

**Numeração.** Desde 03/12/2026 as fases que faltam começam em **1**. "Fase N" em commits e no histórico (`CHANGELOG.md`,
`releases/`) de antes é a numeração antiga (0 a 9): a tradução está em [O que já foi feito](#o-que-já-foi-feito). Os
comentários do código e os documentos trocaram a numeração antiga pelo nome em 05/12/2026 ("a camada Linux", "os
overlays", "quando o Windows entrar").

| Assunto | Onde |
| --- | --- |
| Estado de agora, decisões pendentes e próximos passos | [STATUS.md](STATUS.md) |
| O que conferir dentro do jogo | [TESTES_PENDENTES.md](TESTES_PENDENTES.md) |
| Como o código é organizado | [ARQUITETURA.md](ARQUITETURA.md) |
| Regras do projeto e como trabalhar | [REGRAS.md](REGRAS.md) |
| O que o app não faz, ou faz pela metade | [LIMITACOES.md](LIMITACOES.md) |
| Segurança, privacidade, regras da GGG | [SEGURANCA.md](SEGURANCA.md) · [PRIVACIDADE.md](PRIVACIDADE.md) · [POLITICAS_GGG.md](POLITICAS_GGG.md) |
| Memória, processador e o que foi medido | [OTIMIZACAO.md](OTIMIZACAO.md) |

---

## Fora do escopo — não ressuscitar

Decisões de 30/11/2026. Não propor fase, crate nem teste para nenhuma:

- **Transmissão de tela (espelho no OBS).** Uma Fonte de Navegador do OBS é um Chromium: o que roda nela é HTML/JS por
  definição, qualquer que seja a linguagem do app. As saídas (uma página pequena só para o OBS, ou o app mandar imagem das
  próprias janelas, sem transparência e gastando processador durante o jogo) não pagavam uma fase. Se a função voltar, o
  caminho é a página pequena. A chave `obs` do `config.json` continua no arquivo, intacta, para a 0.6.0.
- **Selo da live** (os ícones de Discord, YouTube e Twitch que acendiam durante a transmissão): apontava para os canais de
  uma pessoa e não é o que o app faz.
- **Os cinco endereços fixos do autor e do projeto** (Twitch, YouTube, Discord, GitHub, documentação). O app não abre
  nenhum. A Ajuda ficou só com os atalhos, e o Sobre mostra a licença em texto, sem link. O que o jogador abre pelo app é só
  o que ele usa jogando: poe2db, Craft of Exile, o site de trade e o guia da build escolhida. **Mudou em 07/12/2026**
  (decisão do mantenedor): o GitHub atual do projeto (`github.com/Nanow/guia-do-exilado`) pode aparecer no app, e
  voltou no suporte da Ajuda ("Precisa de ajuda?" → "GitHub do projeto ↗"). Os outros quatro continuam fora.
- **Links de perfil dos criadores de build.** Cada criador fica só com `id` e `name`. Os `links[]` da build (o guia dela)
  continuam, e a URL do guia já leva ao perfil.

Parece ligado a isso, mas **fica**:

- **O nome do repositório dentro do atualizador** (`gde-net/src/updater.rs`): endereço de serviço para ler as Releases. O
  jogador nunca o vê nem o clica.
- **O filtro de títulos de navegador** na detecção do jogo: uma aba "Path of Exile 2 … - YouTube" não é o jogo. É filtro
  *contra* esses sites; apagar traz o defeito de volta. Vale também para a cascata do Windows (Fase 4).

---

## O que já foi feito

As fases 0 a 8 foram feitas fora do repositório e entraram juntas no commit `5418c00` (o corte). Por isso não há commit por
fase.

| Fase antiga | O que entregou | Quando | O que ficou aberto → fase nova |
| --- | --- | --- | --- |
| 0 — Prova de conceito no COSMIC | Seis perguntas, seis "sim": protocolos do compositor, foco do jogo, atalho por evdev, tecla injetada que fez o jogo copiar o item, overlay com clique atravessando, visual sem CSS | 30/11 | — |
| 1 — Esqueleto | Janela, tema, `config.json` e `state.json` no formato da 0.6.0, textos em português e inglês, `debug.log`, bandeja, uma instância só | 30/11 a 01/12 | — |
| 2 — Núcleo (`gde-core`) | Dados em `serde` e as regras portadas: guia da campanha, cronômetro, nível, recompensas, leitura e tradução de item, busca de preço, Craft, Regex, mapas. Saída comparada com a da 0.6.0 | 01/12 | item de cliente em português → 2; defeitos mantidos iguais → 3 |
| 3 — Camada Linux (`gde-platform`) | Foco pelo XWayland, tecla pelo uinput, atalho pelo evdev e pelo atalho do sistema (`--acao`), `Client.txt`, área de transferência | 01/12 | teclas chegando ao jogo → 2 |
| 4 — Overlays e HUD | Os sete overlays, num processo à parte, pelo `wlr-layer-shell` | 01 e 02/12 | uso no jogo → 2; escala abaixo de 1 e processo congelado → 3 |
| 5 — Telas principais | 5a: Campanha, Regex, Mapas · 5b: Guias, Builds, Economia · 5c: Ferramentas, Configurações, Ajuda. Depois, o Craft em aba própria e Guias e Builds ocultas | 01 e 02/12 | clique e rolagem com a mão → 2 |
| 6 — Rede e atualização (`gde-net`) | Site de trade com os limites, poe.ninja, atualizador por Releases conferindo SHA-256 | 02/12 | busca no site real sem 429; atualizador de ponta a ponta → 2 |
| 7 — Pacotes Linux e CI | `.deb`, `.rpm`, AppImage e `.tar.gz`; `linux.yml`; depois o `release.yml` e a Release `v0.7.0` (`30f7942`) | 02 e 03/12 | pacotes publicados nesta máquina → 2; actions `@v4` → 1 |
| 8 — Windows | Pulada em 02/12/2026, a pedido | — | **Fase 4** |
| 9 — Corte e documentação | Angular e Electron apagados, porte trazido (`5418c00`), troca de mantenedor (`d7b31f6`), sobras do Node viram o `gde-importar` (`e790779`), documentos revisados e os defeitos achados corrigidos (`42d3e4f`) | 02/12 | `i18n-do-ts.py` e os comentários "Fase N" → 1 |

---

## Decisões que continuam valendo

O "porquê" de escolhas que o código não conta sozinho. O "como" está na [ARQUITETURA.md](ARQUITETURA.md) e nas
[REGRAS.md](REGRAS.md).

### Interface

- **iced 0.14, com versão fixa no `Cargo.lock`.** A API é 0.x e muda entre versões: subir só de propósito. Escolhido em
  30/11/2026 porque é MIT, o próprio COSMIC é escrito nele, desenha texto de verdade (`cosmic-text`) e roda em Vulkan aqui e
  em DX12 no Windows. Ficaram de fora: egui (o tema do app ficaria com cara de ferramenta), Slint (licença tripla, com GPL-3),
  GTK4 (sofrido de empacotar no Windows) e Blitz/dioxus-native (o único que aproveitaria o CSS, imaturo; reavaliar em 1 a 2
  anos).
- **Os overlays rodam num processo à parte** (`guia-do-exilado --overlays`), no `iced_layershell`. Medido em 01/12/2026, com
  o jogo aberto: com a janela principal e o HUD desenhando por Vulkan no mesmo processo, destruir a conexão gráfica de um
  derruba o outro (driver da NVIDIA, dentro do `vkQueuePresentKHR`). Em processos separados, nenhuma queda; uma queda do
  overlay fica no overlay, e o app o sobe de novo.
- **A janela principal fica no `iced::daemon` com o winit**, não no `iced_layershell`: ele ignora em silêncio abrir,
  arrastar, minimizar, esconder e focar janela, que a principal usa.
- **Escala dos overlays:** `overlay::BASE_SCALE` vale 0,90 (o "100%" do Guia em Rust; num 1440p o HUD nasce com 528×360) e
  `DESIGN_SCALE` vale 1,20 (a régua do desenho, que não se mexe). A 0.6.0 lê o mesmo `hud.scale` com base 0,80: os dois
  mostram tamanhos diferentes, de propósito (escolha de 01/12/2026, vendo o HUD no jogo). No `iced_winit`, um
  `scale_factor` abaixo de 1 não preenche a janela: sobra `1 − zoom` em cada eixo. O motor dos overlays do Linux não tem
  esse defeito; o do Windows teria (Fase 3 e Fase 4), mas, num Windows de verdade, o HUD a 0,90 preencheu a janela
  (05/12/2026).
- **Regras da camada de interface** (01/12/2026): cada tela é dona do seu `Message`, do seu `State` e de um `Action` com o
  que ela não resolve sozinha, e a raiz só embrulha; a bandeja e a camada de sistema são guardadas pelo contrato
  (`Option<Box<dyn Platform>>`, `Option<Box<dyn TrayIcon>>`), e o único `#[cfg(target_os)]` do `gde-ui` fica no
  `start_system`; os lints são cobrados pela máquina (`unsafe_code = "forbid"`, `clippy::unwrap_used`); medida e movimento
  saem do `gde-ui` (`Theme::px`, `motion`, `ornaments`), nunca da tela.
- **Armadilhas do iced já pagas:** não existe `letter-spacing` (espaçar com U+202F, o espaço fino sem quebra; com U+2009 o
  texto quebra letra por letra); `Handle::from_bytes` cria uma identidade nova a cada chamada, e a imagem é decodificada de
  novo a cada quadro (guardar um `Handle` por imagem); o SVG ignora a transparência da cor; no `iced_layershell`, o evento
  `Focused` é a última superfície clicada, não o foco do teclado, e superfície encoberta não recebe quadro;
  `ContentFit::Cover` vaza por cima do texto no desenho por software. Duas dependências vão corrigidas à mão em `vendor/`
  (ver [`vendor/LEIA.md`](../vendor/LEIA.md)).

### Arquitetura

- **`gde-core` não conhece iced nem sistema operacional.** Toda regra do jogo se testa com `cargo test`, sem janela.
- **Sem assíncrono.** A rede é bloqueante, numa thread (`net_task`), e a resposta volta como mensagem; o `Client.txt` é lido
  a cada 500 ms, no pulso do app. Assim o comportamento inteiro se testa com relógio e transporte de mentira.
- **Textos em `chave = valor` (`.lang`), não em Fluent:** as chaves têm ponto (`nav.campaign`), que o Fluent não aceita, e o
  app só precisa trocar `{parâmetro}`.
- **`unsafe` proibido no workspace.** O do Windows vai para um crate só dele (Fase 4).

### Linux

Medido no COSMIC (Pop!_OS 24.04, Wayland), com o jogo pelo Proton:

| Função | Como o app faz | Em outros compositores |
| --- | --- | --- |
| Overlay sempre no topo, clique atravessando | `wlr-layer-shell`, camada `overlay`, região de entrada só nos botões | sway, Hyprland e KDE: igual. GNOME não tem: janela comum sempre por cima, pelo X11, sem a região (nunca testado lá) |
| Jogo em foco | XWayland com `x11rb`: classe `steam_app_2694490`, título `Path of Exile 2` | igual onde houver XWayland; sem ele, o app assume o jogo em foco |
| Enviar tecla ao jogo | `/dev/uinput` | qualquer distribuição em que ele seja gravável; o `zwp_virtual_keyboard_v1` é a alternativa, não portada |
| Atalho global | atalho do sistema chamando `guia-do-exilado --acao <id>` (o padrão) ou evdev | o portal `GlobalShortcuts` não existe no COSMIC |
| Saber que o jogador copiou | XFixes: conta as trocas de dono sem ler, e de que lado vieram | sem XWayland, só a omnikey lê |
| Posição do mouse | XWayland (`QueryPointer`), que só o vê em cima do jogo | — |
| `Client.txt` | biblioteca da Steam; reserva no prefixo do Proton (AppID 2694490) | — |

- **O HUD clicável assume o jogo em janela comum** (30/11/2026). Em fullscreen sem bordas o Wine prende o ponteiro e o
  clique não chega ao overlay; overlay como janela X11 e ajuste do Wine foram testados e falharam. O app avisa, e toda ação
  importante também existe como atalho, que funciona em qualquer modo.
- **O evdev lê o teclado inteiro.** Filtrar na hora, só as combinações configuradas, só com o jogo em foco, e nunca gravar
  tecla em arquivo, nem no `debug.log`. Ele **não consome a tecla**: o jogo também a recebe (quem usa CapsLock como omnikey vê
  o CapsLock alternar). Tomar o teclado (`EVIOCGRAB`) está fora de questão. O atalho do sistema consome a tecla e não lê o
  teclado; por isso é o padrão.
- **Os menus de macros e de regex pedem o teclado ao compositor** só enquanto estão à vista. Um processo congelado com o
  teclado na mão deixaria o sistema inteiro sem teclado: por isso o app pergunta se ele está vivo (2,5 s) e o menu esquecido
  fecha em 15 s.
- **O crate `cosmic-protocols` é GPL-3.0** e não entra num app MIT. Se precisar das ligações do COSMIC, gerar do XML (licença
  permissiva) com `wayland-scanner`.

### Arquivos divididos com a 0.6.0

- **O `config.json` e o `state.json` são os mesmos** (`~/.config/guia-do-exilado/`). Chave desconhecida volta intacta (toda
  seção tem `extra`; só `hud.pos` é fechado), valor estranho cai no padrão, números em `f64`, config sem `version` não migra
  (como lá), e nada de "consertar" esquisitice que faria os dois divergirem. O app regrava a config uma vez ao abrir (o
  JavaScript grava `1` onde o Rust grava `1.0`): inofensivo.
- **O `state.json`:** abrir não grava; antes de gravar, o app confere se o arquivo mudou por fora; ilegível vira
  `state.ilegivel.json` antes de ser substituído.
- **O que a 0.6.0 guardava no navegador embutido** (passadas de mapa, guias, builds favoritas, ferramentas, favoritos da
  Economia) foi para arquivos próprios. O histórico de lá não vem.
- **O cronômetro pausa no endgame** e só encerra a campanha no Interlúdio 3. A 0.6.0, aberta junto, continua contando.

### Pacotes e CI

- **glibc 2.35** (compilado em Ubuntu 22.04), `Depends` mínimo no `.deb`, e **os pacotes não mexem em permissão** do sistema
  (sem regra de udev): o [LEIA](../empacotamento/linux/LEIA.md) explica o que fazer se o app avisar.
- **Nenhum caminho pessoal no binário:** o script compila com `--remap-path-prefix` e recusa empacotar se sobrar algum.
- **O `rust-toolchain.toml` fica em `stable`; a CI fixa a versão.** Fixar no arquivo faria a máquina de desenvolvimento
  parar de compilar sem rede.
- **Flatpak fica de fora** até valer a pena.
- **Release:** uma tag `vX.Y.Z` vira rascunho de Release, e publicar é o clique do mantenedor
  ([REGRAS.md](REGRAS.md), seção 1.1).

---

## Fases daqui para frente

| Fase | O quê | Tamanho | Depende de |
| --- | --- | --- | --- |
| 1 | Arrumar o que sobrou do corte | P | **feita** (05/12/2026) |
| 2 | Conferir no jogo e fechar os aceites | M | o mantenedor jogando |
| 3 | Pendências conhecidas do Linux | M | decisões do mantenedor, item a item |
| 4 | Windows | G | o mantenedor querer; o teste final pede um Windows |

Tamanho: **P** 1 a 3 dias · **M** 4 a 8 · **G** 9 a 15 (estimativa grosseira). A ordem é a sugerida; a 4 pode andar junto
com as outras, como já anda.

### Fase 1 — Arrumar o que sobrou do corte · P

O que ficou dos passos 6 e 7 da antiga Fase 9, e duas arrumações da mesma natureza.

- [x] O plano entra em `docs/`, e os comentários que o citavam apontam para ele ou dizem a decisão (03/12/2026).
- [x] **`scripts/i18n-do-ts.py`:** gerava os `.lang` a partir dos `.ts` do Angular, que só existem no git
      (`git show 5968c5e:src/app/core/i18n/pt-BR.ts`). Hoje os `.lang` são a fonte e se editam à mão. **Apagado**
      (05/12/2026); continua no git (`git show 5418c00:scripts/i18n-do-ts.py`), e os comentários que o citavam dizem que
      os `.lang` nasceram do app em Electron.
- [x] **"Fase N" da numeração antiga** nos comentários do código e nos documentos. Trocados pelo nome ("quando o Windows
      entrar", "a camada Linux", "os overlays", "a prova de conceito"), que não muda quando as fases mudam (05/12/2026,
      103 trocas, depois de o preparo do Windows entrar no `main`). Ficaram os "Fase N" da numeração nova (1 a 4), os do
      comparador (C1 a C6) e as fases dos estudos (`ESTUDO_CRAFT.md`, `ESTUDO_PRICE_CHECK.md`), que são deles.
- [x] **Actions do GitHub:** `checkout`, `cache`, `upload-artifact` e `download-artifact` na `@v4` usam o Node 20, que o
      GitHub já força para o Node 24 (aviso visto na execução da `v0.7.0`). **Subidas** (05/12/2026) para `checkout@v7`,
      `cache@v6`, `upload-artifact@v7` e `download-artifact@v8`, todas no Node 24; nenhuma mudança delas afeta o jeito
      como os workflows as usam. Ainda não rodaram no GitHub: a próxima tag é o teste.

**Aceite:** nenhum "Fase N" da numeração antiga fora deste arquivo e do histórico (`CHANGELOG.md`, `releases/`); testes e
clippy limpos.

### Fase 2 — Conferir no jogo e fechar os aceites · M

Tudo o que foi feito passou por teste automático e captura de tela, mas pouco foi usado com o PoE 2 aberto (o HUD em
01/12/2026; duas checagens de preço, o menu de regex e os atalhos do sistema em 03/12/2026). Só o mantenedor fecha esta fase.
A lista do que testar, em ordem, é o [TESTES_PENDENTES.md](TESTES_PENDENTES.md). Ela fecha os aceites que as fases antigas
deixaram abertos:

| Aceite aberto | Fase antiga | Onde está no TESTES_PENDENTES |
| --- | --- | --- |
| Omnikey, macro de chat e F6 chegando ao jogo | 3 | 2. Teclas chegando ao jogo |
| Os overlays por cima do jogo (HUD em janela comum, popup, menus, janela de preço, widgets) | 4 | 4. Overlays |
| Cada tela com clique e rolagem, com a mão | 5 | 5. Telas e configurações |
| Checagem de preço com o mesmo resultado da 0.6.0 e nenhum 429 | 6 | 1. Checagem de preço |
| Atualizador de ponta a ponta: um AppImage da 0.7.0 acha a versão seguinte, baixa, confere e se troca | 6 | 7. Pacotes e atualização |
| Item copiado de um cliente em português | 2 | 6. Cliente do jogo em português |
| Os pacotes publicados instalados nesta máquina, com o jogo | 7 | 7. Pacotes e atualização |

Também ficaram sem conferir, e ainda não estão no TESTES_PENDENTES (levar para lá quando ele for mexido):

- [ ] Os dois apps (a 0.6.0 e o Guia em Rust) abertos juntos, na mesma config e no mesmo `state.json`.
- [ ] Monitor com escala fracionária; dois monitores; desligar o monitor com o HUD aberto.
- [ ] O jogo perdendo o foco por um instante quando o menu de macros ou de regex pega o teclado (áudio, câmera, tela cheia).
      Só no Linux: no Windows o menu não pega mais o foco (06/12/2026, Fase 4).
- [ ] O HUD voltando quando o jogo reabre, depois de o processo dos overlays ser dispensado (30 s sem o jogo).
- [ ] Placas AMD e Intel e notebook com duas placas: a escolha do driver só foi testada com os arquivos delas. E o efeito do
      Guia nos quadros do jogo.
- [ ] "Trade ↗" do câmbio abrindo `/trade2/exchange/...` no site (a 0.6.0 abria `/search/`). **06/12/2026, sem o jogo:**
      o site aceita a busca de câmbio (200; divine por exalted, 97 ofertas com "qualquer vendedor"), mas devolve o id
      compactado (`H4sI…`, com `-` e `_`), e o `exchange_url` (`gde-core/src/price/check.rs`) só aceita letras e números:
      o endereço sai vazio e o "Trade ↗" do câmbio não tem para onde ir. O `trade_url` foi corrigido para isso em
      04/12/2026, e o `exchange_url` em 07/12/2026 (o id que o site devolveu nesse dia, aberto, é a própria busca:
      exalted por divine). Falta abrir o endereço num navegador: o daqui parou na verificação de segurança do site.
- [ ] A busca de waystones achando os itens no baú (não foi comparada texto a texto com a 0.6.0, como a da Regex foi); a
      planilha da campanha ao virar o ato; acentos e teclado ABNT2 nos campos de texto.
- [ ] Os soquetes das classes novas do Craft: conferir uma ou duas no jogo.
- [ ] O Super+Q do COSMIC; desminimizar pela barra do sistema; minimizar e reabrir pelo ícone.

**Aceite:** os itens do TESTES_PENDENTES marcados e o [checklist de paridade](#checklist-de-paridade) fechado no Linux.

### Fase 3 — Pendências conhecidas do Linux · M

Defeitos e limites registrados e não corrigidos. Cada um pede uma decisão do mantenedor: corrigir (com teste), aceitar e
levar para o [LIMITACOES.md](LIMITACOES.md) ou o [SEGURANCA.md](SEGURANCA.md), ou apagar daqui. Funções novas (Profit
Calculator, o resto do Craft, as próximas etapas da checagem de preço) não são deste plano: ver "Próximos passos" no
[STATUS.md](STATUS.md).

**Leitura do item** (`gde-core`). Vêm da 0.6.0 e foram mantidos iguais de propósito, para a saída não divergir:

- [ ] No texto básico (`Ctrl+C`), uma linha sem número derruba a seção inteira de modificadores: um waystone com
      `Monsters are Evasive` perde os oito. Com `Ctrl+Alt+C` não acontece. O popup mostra o mapa como "Não avaliado", nunca
      "Bom". Teste: `no_texto_basico_a_linha_sem_numero_derruba_a_secao`.
- [ ] `(augmented)` ou `(unmet)` no meio da linha de exigências come o atributo (`Requires: Level 75, 84 (augmented) Int`).
      Teste: `o_augmented_no_meio_da_exigencia_come_o_atributo`.
- [ ] `Grants Skill: Parry`, depois do nível do item, se perde (mesma causa do primeiro).
- [ ] A faixa de nível recomendada sai com ponto decimal (`16.5–17.5`) também em português, como o JavaScript escrevia.

**Nomes do jogo** (a regra: o oficial do PoE2DB, ver [REGRAS.md](REGRAS.md), seção 4):

- [ ] **Gemas:** só 149 das 898 do `gems.json` têm nome em português no `names-pt.json`; as builds mostram a habilidade em
      inglês. 16 gemas do `gems.json` (vindo do Exile-UI) não aparecem nas listas do poe2db, e 3 nem têm página ("Spectre",
      "Charge Infusion", "Shock Conduction I").
- [ ] **8 únicos** ("Apron of Emiran", "Keelhaul"…) têm nome em português no `names-pt.json`, mas o poe2db os mostra em
      inglês na versão portuguesa. Só o cliente em português diz qual vale.
- [ ] **Sem nome oficial em português conferido**, e por isso em inglês: "Elder Madox", "Psalm of Madness", "Queen of
      Filth"; os nomes do guia sem página no poe2db (The Oubliette, Skullmaw Stairway, Den of the Serpent Priestess, Molten
      Shrine, Silent Hall, Fallen Dekhara, Blood Sacrifice, Essence of Water); "Item Quantity"; "Salvage Bench" e
      "Reforging Bench"; o mapa "Abyss".
- [ ] **Não conferidos:** os nomes de equipamento e de propriedade do gerador de Regex (Peitorais, Broquéis, Raro,
      Soquetes), que vieram da 0.6.0, e o "Ligas" (`{game:Alloys}`) do Craft. **No PoE2DB em português, 06/12/2026:**
      Peitorais, Broquéis, Focos, Aljavas, Escudos e Raro conferem, e os itens são Liga Soberana e Liga Protetora (a
      categoria "Alloys" não tem página, então o plural "Ligas" segue sem conferir). **Soquetes não conferia:** o PoE2DB
      escreve "encaixe" ("Adiciona um encaixe de aprimoramento", Orbe do Artífice), e o cliente em português, "Encaixes:
      S S". Trocado em 07/12/2026, a pedido: o gerador de Regex diz "Encaixes", e o Craft, a janela de preço e o guia de
      craft marcam o termo (`{game:sockets}`: "Encaixes" com o jogo em português, "Sockets" em inglês).
- [ ] **Artigo errado no guia da campanha em português:** a frase foi escrita para o nome em inglês, e o nome traduzido pode
      ter outro gênero ("pegar **o** Relíquia…"). Reescrever as frases sem artigo antes do nome, como os Guias já fazem.

**Segurança** (detalhes no [SEGURANCA.md](SEGURANCA.md), "Pontos conhecidos"):

- [ ] O socket da instância única aceita recado de qualquer usuário da máquina (namespace abstrato, e o app não confere
      quem conectou). Correção: conferir o usuário de quem conecta, ou mudar o socket para `$XDG_RUNTIME_DIR`.
- [x] O WAV do alarme ia para `/tmp` com nome previsível e não era apagado. Agora vai para `$XDG_RUNTIME_DIR`, um
      arquivo por toque, apagado quando o som acaba (03/12/2026).

**Memória e processador** (números no [OTIMIZACAO.md](OTIMIZACAO.md)):

- [ ] As capas de Guias e Builds abertas por inteiro (116 MB ao entrar nas duas), se as abas voltarem.
- [ ] O pulso acorda o app ~73 vezes por segundo na bandeja (0,1 a 0,2% de um núcleo) e redesenha a janela sem mudança.
- [ ] ~25 a 30 MB a mais na janela e nos overlays em relação a 01/12/2026, sem explicação.
- [ ] Em desenho por software, as animações ocupam ~90% de um núcleo.
- [x] `malloc_trim` ao fechar a janela: fica de fora (decisão do mantenedor, 07/12/2026).

**Overlays e sistema:**

- [ ] **A escala abaixo de 1, de verdade:** desenhar o overlay no tamanho em pixel, com o `root_size` do `gde-ui` descendo
      do piso de 15. No Linux não pesa (o motor dos overlays pinta tudo); pesa no Windows, onde o popup de item nasce a 0,63
      num 1080p, e no exemplo `hud`, que usa o `iced_winit`. Num Windows (05/12/2026), o HUD do exemplo `overlays` a 0,90
      preencheu a janela inteira (396×116, conferido pelo retângulo da janela e pela captura); o popup a 0,63, nunca.
- [ ] **Processo de overlays congelado** (não caído) não é percebido: o HUD fica parado na tela até o app sair. Só os menus,
      que pegam o teclado, têm vigia.
- [ ] **Clique no HUD em fullscreen sem bordas:** um atalho que passa o foco ao app (`xdg_activation_v1`) e o Esc
      devolvendo ao jogo. O mecanismo foi provado com o jogo fora de foco; a passagem automática, não.
- [ ] **Protocolos do COSMIC nunca usados**, que resolveriam de graça o que hoje é contorno:
      `zwp_keyboard_shortcuts_inhibit_manager_v1`, `zcosmic_overlap_notify_v1` (o HUD saber que algo passou por cima
      dele), `wp_pointer_warp_v1` e `wp_alpha_modifier_v1` (opacidade do HUD). Sem XWayland, o `ext_foreign_toplevel_list_v1` só diz se a janela do jogo
      existe; o `zcosmic_toplevel_info_v1` daria o foco, mas precisa das ligações geradas do XML.
- [ ] **Outro personagem dentro da campanha** ainda mexe no cronômetro: o log não diz de quem é cada área.

**Aceite:** cada item corrigido com teste, ou aceito e registrado no documento que lhe cabe.

### Fase 4 — Windows · G

A antiga Fase 8, pulada em 02/12/2026. **A 0.9.0 (06/12/2026) é a primeira versão em Rust para o Windows, em
teste**; quem preferir continua na 0.6.0 em Electron, que lê a mesma config. Desde a troca de mantenedor os dois
públicos não se cruzam: o atualizador do Guia em Rust lê as Releases de `Nanow/guia-do-exilado`, e o da 0.6.0 lê as do
repositório de antes.

**Onde está (05/12/2026):** a camada do Windows existe e foi conferida num Windows 11 de verdade, **sem o jogo** (ramo
`windows-primeira-rodada`). O app abre com bandeja, foco, atalhos e overlays, e a aba PoB2 compara itens com o PoB2
instalado. Falta tudo o que só o jogo mostra: passo 8 e [TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 8.

**Como ela entrou**, sem mexer no `app.rs` nem no `main.rs`:
- `crates/gde-win32`: o único crate com `unsafe` (decisão de 03/12/2026), pelo `windows-sys`, com uma operação por bloco
  e o porquê de cada uma (`clippy::undocumented_unsafe_blocks` e `clippy::multiple_unsafe_ops_per_block`), sem regra do
  jogo dentro. O resto do workspace continua com `forbid`. Módulos: `window` (janela em foco, classe, título,
  `FindWindowW`, o ajuste do overlay), `process` (o executável e a elevação, pela exceção do `OpenProcess` de
  [POLITICAS_GGG.md](POLITICAS_GGG.md)), `input` (`SendInput` com código virtual e scancode, o estado de uma tecla, o
  tempo parado), `hotkeys` (`RegisterHotKey` numa thread com fila de mensagens), `messages` (a fila da bandeja) e
  `system` (monitores, escala de tela, contador e dono da área de transferência, `PlaySound`, unidades locais, registro
  do usuário).
- `crates/gde-platform/src/windows/`: as mesmas funções da pasta `linux/` (`prepare_process`, `can_raise_windows`,
  `ui_language`, `programs`, `access`, `setup`) e o `WindowsPlatform`, com `focus.rs` (o jogo pela cascata da 0.6.0, do
  `game_window.rs`), `keyboard.rs` (as sequências de tecla da 0.6.0), `hotkeys.rs` e `tray.rs`. O `clipboard.rs` saiu do
  `linux/` e serve aos dois.
- `crates/gde-ui/src/machine.rs`: o `start_system` do Windows (bandeja, plataforma, atalhos e o processo dos overlays);
  `overlays/windowed.rs`: o overlay que não rouba o foco.

**As decisões tomadas no caminho (05/12/2026):**
- **Atalhos pelo `RegisterHotKey`, no ar só com o jogo em foco** (os que valem fora dele, também com uma janela do Guia em
  foco), com `MOD_NOREPEAT`: fora do jogo, nenhuma tecla é tomada de outro programa. O atalho que outro programa já
  registrou aparece como "já usado por outro programa" na tela de atalhos. Antes de mandar a ação, o Guia confere que a
  janela em foco ainda é a do jogo.
- **O ESC devolvido ao jogo:** o atalho do Windows consome a tecla, então o toque curto (menos de 250 ms, o `ESC_HOLD` do
  `gde-core`) volta ao jogo como um ESC de verdade (o atalho sai do ar, um `SendInput` do ESC, 60 ms, e ele volta);
  segurado, abre o Guia, como na 0.6.0. A
  soltura é vista consultando aquela tecla a cada 20 ms (`GetAsyncKeyState`), sem gancho no teclado. Com o jogo como
  administrador e o Guia não, o Windows bloqueia o envio de tecla ao jogo: o ESC nem é registrado (seria engolido) e a
  tela de atalhos avisa.
- **Cópias do jogo:** o contador do Windows (`GetClipboardSequenceNumber`) e o processo dono da área de transferência
  (`GetClipboardOwner`, só o número do processo). Conta como do jogo quando o dono é o jogo, ou quando não há dono e o
  jogo está na frente. Nada do que foi copiado é lido para isso.
- **Overlay sem roubar o foco:** o iced não tem a opção. A janela nasce escondida, e o `gde-win32` liga `WS_EX_NOACTIVATE`
  e o clique atravessando antes de mostrá-la com `SW_SHOWNOACTIVATE`; o clique atravessando também muda por ele (o
  `winit` reescreveria o estilo inteiro). Os menus de regex e de macros também, desde 06/12/2026 (a seguir).
- **Os menus sem pegar o foco (06/12/2026):** dar o foco ao menu, como na 0.6.0, passava pelo `focus_window` do `winit`,
  que aperta um `Alt` de mentira (`SendInput`) para o Windows deixar trocar a janela da frente: o jogo perdia o foco e
  recebia uma tecla que o jogador não apertou. Agora o menu aparece como os outros overlays, e as teclas dele (`1`–`9`
  das duas fileiras, as setas, `Enter` e `Esc`) viram atalhos do `RegisterHotKey`, só enquanto ele está à vista e o jogo
  (ou o Guia) na frente. O ESC do Guia e o atalho do jogador que use uma delas saem do ar nesse meio-tempo. Fechado o
  menu, elas saem do registro na mesma volta, antes de qualquer tecla ir ao jogo (o `Enter` da macro de chat seria
  engolido). Tecla que outro programa já registrou fica fora, com uma linha no `debug.log`; no menu, ela vale só pelo
  mouse. Com outro programa na frente, as teclas voltam a ele, e o menu **não fecha** (decisão do mantenedor, 06/12/2026):
  fica à vista até a escolha, o atalho de novo ou os 15 s sem escolha. Até 07/12/2026 o código fechava o menu na hora
  (`ingame.other_window()`, chamado pelo `pulse` de `gde-ui/src/app/game.rs`). Agora ele só fecha onde o menu pega o teclado
  (o Linux); no Windows (`Platform::menu_keys_follow_focus`) fica, e a escolha feita pelo mouse com o outro programa na
  frente espera o jogo voltar, como as outras. Conferido no mesmo dia com o jogo na tela de login: com o Bloco de Notas
  na frente o menu ficou à vista e o `2` foi para o Bloco de Notas; de volta ao jogo, a `↓` andou no menu, e ele fechou
  sozinho aos 15 s.
- **Escala de tela:** o iced multiplica pelo DPI do monitor, então a escala do app é dividida pela do Windows naquele
  monitor (`GetDpiForMonitor`), para o overlay ter o tamanho e o lugar pedidos.
- **Idioma da primeira abertura:** o da interface do Windows (`GetUserPreferredUILanguages`, pelo `sys-locale`, que já vinha
  nas dependências). Num Windows em português, o app abre em português.
- **Busca do `Client.txt`:** a da 0.6.0 (Steam, GGG e Epic em cada letra de unidade), com a pasta da Steam do registro do
  usuário e só as unidades locais (`poe_paths::windows_game_folders`).
- **C runtime dentro do `.exe`** (`crt-static`, no `.cargo/config.toml` e no `xtask`): acabou o aviso `LNK4098` do linker
  (o LuaJIT já saía assim, e os dois runtimes se misturavam) e o `.exe` não pede o `VCRUNTIME140.dll`.
- **Versão gravada no `.exe`** (`VERSIONINFO`), a do `Cargo.toml`, pelo `build.rs`: as Propriedades do arquivo mostram
  "Guia do Exilado" e a versão.
- **Manifesto no `.exe`** (11/12/2026, `empacotamento/windows/guia-do-exilado.manifest`, pelo mesmo `.rc`): só o
  segment heap, que devolve ao sistema a memória solta. O motor do PoB2 parado caiu de 360 a 440 MB para 204 a 248; o
  app e os overlays ficaram iguais (OTIMIZACAO.md). Sem `supportedOS`, `dpiAware` nem `requestedExecutionLevel`: o
  resto segue como sem manifesto. O pacote do Windows feito no Linux (`windres`, `x86_64-pc-windows-gnu`) com o
  manifesto não foi montado.
- **Bandeja pelo `tray-icon` 0.24** (MIT ou Apache-2.0; a última que compila com o Rust 1.88 do workspace), numa thread
  própria, com o ícone do recurso do `.exe` no tamanho do sistema.
- **O wgpu sem o OpenGL (06/12/2026):** o Guia 0.8.0 instalado travou de vez (a janela, a bandeja e o "Sair") quando o
  idioma do teclado trocou. Lido o processo parado: todas as threads com janela estavam na mesma mensagem
  (`WM_INPUTLANGCHANGEREQUEST`), esperando a do `wgpu_hal::gles::wgl`, que cria uma janela escondida só para conhecer o
  OpenGL e fica parada num canal, sem nunca atender o Windows. O iced pede ao wgpu todas as interfaces; o
  `prepare_process` do Windows agora define `WGPU_BACKEND=vulkan,dx12` (desde 10/12/2026, só `dx12`: OTIMIZACAO.md,
  "Anotado em 10/12/2026"; `gde-platform/src/windows/environment.rs`),
  menos quando o jogador já definiu a variável. Sem Vulkan e sem DirectX 12, o iced cai para o tiny-skia. Os overlays
  herdam a variável do app. Reproduzido no mesmo dia, mandando `WM_INPUTLANGCHANGEREQUEST` (outro layout) à janela do
  Guia de depuração: com `WGPU_BACKEND=vulkan,dx12,gl` ele trava na hora, sem o `gl` não.

**Passos:**

1. [x] **Compilar para Windows**: do Linux (03/12/2026, `x86_64-pc-windows-gnu`, 1.311 testes no Wine) e num Windows de
   verdade (05/12/2026, Windows 11, `x86_64-pc-windows-msvc`, à mão), com o clippy limpo e a bateria passando. O
   `msvcbuild.bat` do LuaJIT chama o `minilua` sem `.\`, então falhava onde a variável `NoDefaultCurrentDirectoryInExePath`
   está ligada (o terminal do Claude Code a liga); desde 10/12/2026 o `luajit-src` vem corrigido de `vendor/`
   ([vendor/LEIA.md](../vendor/LEIA.md)) e compila em qualquer terminal. O
   `.github/workflows/windows.yml` rodou pela primeira vez no GitHub em 06/12/2026, sem falha, e o `linux.yml`
   compilou e testou a camada do Windows num Linux no mesmo dia. **O lado do Linux, conferido do Windows**
   (06/12/2026): o clippy com
   `--target x86_64-unknown-linux-gnu` passa no `gde-platform`, `gde-core`, `gde-win32` e `xtask`, e achou um erro no
   `overlays/windowed.rs` (uma chamada só do Windows atrás de um `cfg!`, que o Linux não compilava), corrigido. O `gde-ui`
   não compila para Linux de lá (o `smithay-client-toolkit` pede o pkg-config, e o LuaJIT, um compilador C do Linux):
   ele e os testes do Linux ficam para o `linux.yml` ou uma máquina com Linux.
2. [x] **A regra fora de `linux/`** (03/12/2026): `game_window.rs` (a cascata da 0.6.0, com os casos dela como teste) e
   `vk.rs` (nome de tecla em código virtual). No Linux, "Path of Exile 2023…" deixou de contar como o jogo.
3. [x] **As três falhas que dariam errado sem aviso:** o fuso e o atualizador (03/12/2026) e a busca do `Client.txt`
   (05/12/2026).
4. [x] **Overlays em janela comum** (05/12/2026): abertos pelo `start_system`, sem roubar o foco. Conferido com o exemplo
   (`cargo run -p gde-ui --example overlays -- janela`, monitor 2560x1440 a 100%): o HUD aparece no lugar e no tamanho
   pedidos, com os cantos transparentes, e o foco fica onde estava. Com o PoE2 aberto (06/12/2026, tela de login, janela
   sem bordas do tamanho do monitor, o modo de saída do jogo): o HUD aparece por cima e o clique nos botões vai para o
   Guia. O aviso de "o jogo prende o mouse", que é do Wine, deixou de aparecer no Windows (`GamePlace::clicks_blocked`).
   O menu de macros aberto pelo `--acao` (06/12/2026, mesma tela de login): o jogo continuou na frente, e as teclas do
   menu entraram no registro e saíram com ele. **A escala acima de 100% e monitores de escalas diferentes**
   (06/12/2026, sem o jogo, pelo exemplo, com um segundo monitor de 1920x1080): a 125%, o HUD saía 25% maior, esticado
   e cortado embaixo. O iced passa lugar e tamanho ao `winit` em medidas lógicas, que ele converte pela escala do
   monitor onde a janela está (não do monitor para onde ela vai), e o Guia dividia o tamanho pela escala de lá também.
   Agora, no Windows, lugar e tamanho vão em pixels de verdade pelo `gde-win32` (`window::place_overlay`), e o HUD e o
   menu de macros batem com os de 100% nas duas telas, com 100%/125% e 150%/100%. Com o jogo na tela principal a 150%,
   a janela de preço de uma checagem de verdade saiu do tamanho e no lugar pedidos. Falta o jogo na tela que não é a
   principal, o clique atravessando até o jogo e as teclas do menu apertadas de verdade.
5. [x] **Peças pequenas** (05/12/2026): som do alarme (`PlaySound`), bandeja, versão no `.exe`, os textos novos nos dois
   idiomas (os atalhos do Windows, o jogo como administrador, o atalho já usado) e o idioma da primeira abertura.
6. [ ] **Pacotes.** O `cargo xtask pacotes --sistema windows` gera o `Guia-do-Exilado-<versão>-portatil.exe` e o
   `-instalador.exe` (NSIS, por usuário, sem administrador), no Windows ou do Linux; no Windows, ele também acha o
   `makensis` na pasta do NSIS, que não entra no `PATH`. No Windows (05/12/2026), o portátil saiu de lá, com 59 MB, e
   abre: bandeja, atalhos, a versão nas Propriedades do arquivo, sem pedir o `VCRUNTIME140.dll` e sem caminho pessoal
   dentro. O instalador saiu lá em 06/12/2026 (30,5 MB, NSIS 3.13), depois de os caminhos do `.nsi` trocarem `/` por
   `\` (com `/`, o `File` do NSIS no Windows não achava o `LICENSE`). No mesmo dia, os dois entraram na pipe: o
   `windows.yml` (Windows Server 2022, cuja imagem traz o NSIS; a do 2025 não traz) gera os pacotes, e o `release.yml`
   o roda junto com o do Linux e põe os seis no rascunho, com um `SHA256SUMS` só. Rodou na tag `v0.9.0`
   (06/12/2026), a primeira Release com os dois `.exe`. Falta: conferir o instalador publicado (instalar, atalhos,
   desinstalar) e decidir a assinatura do `.exe`.
7. [x] **A arquitetura pronta para o Windows** (revisão de 03/12/2026, a pedido): as oito propostas da `ARQUITETURA.md`,
   "Para o Windows", feitas no mesmo dia. Uma delas resolveu a dúvida da pasta da config: o `productName` "Guia do
   Exilado" do empacotador antigo pode ter levado a 0.6.0 para `%APPDATA%\Guia do Exilado`, em vez de
   `%APPDATA%\guia-do-exilado`; sem uma máquina com a 0.6.0 não dá para saber, então o app aceita as duas
   (`gde-platform/src/paths.rs`).
8. [ ] **Conferir com o jogo**, com o mantenedor: [TESTES_PENDENTES.md](TESTES_PENDENTES.md), seção 8.

**Só no Windows, com o jogo:** o foco real do jogo, a tecla chegando ao jogo, os atalhos com o ESC devolvido, o jogo como
administrador, a escala de tela com mais de um monitor, o clique atravessando o overlay, o instalador e o atualizador
trocando o `.exe` em uso.

**Aceite:** paridade com a 0.6.0 numa máquina com Windows, com os atalhos e a checagem de preço validados no jogo.

---

## Checklist de paridade

Paridade é **função, não semelhança de pixel** (decisão de 30/11/2026). Cada item fecha quando existe e funciona no Guia em
Rust. O aceite visual é outro: a tela usa só os tokens do `gde-ui`, sem comparação de print com o app antigo. Fecha no Linux
pela Fase 2 e no Windows pela Fase 4.

- **Janela principal:** Campanha (Progressão, Recompensas, Desempenho) · Regex (gerador de até 250 caracteres em partes,
  biblioteca, favoritas) · Mapas (waystone, modificadores, interesse) · Guias (4 guias e a oficina; oculta) · Builds
  (oculta) · Craft (aba própria) · Economia · Ferramentas (Trocas; Profit "em breve") · Configurações (atalhos, conflitos,
  aviso de acesso ao teclado, idiomas) · Ajuda.
- **Overlays:** HUD (clique atravessando, botões, arrasto, voltar à posição inicial) · popup de item e de waystone (30%
  menor, botão do Craft of Exile) · menu de macros · menu rápido de regex (F6) · checagem de preço e prévia do anúncio ·
  widgets (alarme e cronômetro, notas).
- **Sistema:** bandeja · abertura · uma instância só · atalhos só com o jogo em foco · omnikey · ESC segurado abre o Guia (no
  Linux, só no modo evdev; a tecla tocada o jogo já recebeu) · foco devolvido ao jogo ao esconder · área de transferência
  lida só com o jogo em foco · `debug.log` · exportar CSV · abrir pasta e links.
- **Dados e rede:** `Client.txt` (área, nível, morte, login) e a escolha manual do arquivo · item em português traduzido ·
  site de trade e poe.ninja respeitando os limites · atualização conferindo SHA-256.
- **Regras do projeto:** sem OCR, sem ler memória, sem injetar nada no jogo · uma tecla do jogador = uma ação · crédito do
  Exile-UI e das fontes (PoB, poe2db, poe.ninja) · tudo em português e inglês · nome real, e-mail e caminhos pessoais fora do
  código e dos binários.

---

## Riscos abertos

| Risco | Como tratar |
| --- | --- |
| Pouco testado dentro do jogo | Fase 2. Fase nenhuma fecha só com teste automático e captura |
| Atalho global no Wayland depende do evdev, que lê o teclado inteiro | O padrão é o atalho do sistema, que não lê o teclado; o evdev é escolha do jogador, com as regras acima. Se o portal `GlobalShortcuts` chegar ao COSMIC, ele vira o caminho e o evdev, a reserva |
| GNOME sem `wlr-layer-shell` | A reserva em janela comum sempre no topo existe (03/12/2026, o caminho `windowed` do motor dos overlays), mas nunca foi aberta no GNOME |
| A API 0.x do iced mudar | Versão fixa no `Cargo.lock`, subir de propósito. A cada subida, conferir se as cópias de `vendor/` ainda são precisas e tirá-las quando a versão publicada resolver |
| Perder paridade sem perceber | O [checklist de paridade](#checklist-de-paridade) como porta das Fases 2 e 4 |
| Os dois apps divergirem sobre o mesmo `config.json` | As regras de "Arquivos divididos com a 0.6.0"; nunca foram testados abertos juntos (Fase 2) |

---

## Decisões que esperam o mantenedor

1. **Suporte sem o Discord** (decidido e feito em 07/12/2026): a Ajuda aponta para o GitHub atual do projeto
   (`github.com/Nanow/guia-do-exilado`), e só para ele. As Issues estão desligadas no repositório: ver
   [STATUS.md](STATUS.md), "Decisões que esperam o mantenedor".
2. **`malloc_trim` ao fechar a janela** (decidido em 07/12/2026): fica de fora. Levaria a bandeja de ~40 para ~30 MB,
   mas exige `unsafe`.
3. **Assinar o `.exe`** do Windows, para o aviso do SmartScreen: custa dinheiro (Fase 4).
4. **Os defeitos que o porte corrigiu continuam na 0.6.0 em Electron**, que é o que roda no Windows: nomes de missão em
   português trocados, a revelação do profanado vazia, o cronômetro contando o tempo de mapa e encerrando a campanha no
   endgame, e leituras de item (sem identificação em português, tier `(Ranque: #)` e `(Tier: #, Lvl: #)`, `Twice
   Corrupted`, `Item Class: Tablet`, o tier da waystone). O código está no commit `5968c5e`; mexer lá só a pedido.
