# Otimização (memória, processador, placa de vídeo e tamanho)

Última revisão: 05/12/2026, sobre o app em Rust (só Linux). Objetivo: o Guia ser leve em PC fraco, sem perder função nem
fluidez. Regra: **antes de criar um relógio, um overlay, uma imagem guardada ou um movimento contínuo, ler "Regras para não
voltar a pesar"**, no fim deste arquivo. Como o código é organizado: [ARQUITETURA.md](ARQUITETURA.md).

## Como medir

Sempre em release (em debug o app pesa bem mais e o número não serve) e com uma pasta de dados de teste, para não mexer na
config de verdade. O app abre escondido na bandeja. Abrir de novo, com a **mesma** pasta, mostra a janela do primeiro: a
instância única é por pasta de dados.

```bash
cargo build --release
export GDE_USER_DATA=/tmp/gde-medida        # pasta de teste
./target/release/guia-do-exilado            # abre na bandeja
./target/release/guia-do-exilado            # em outro terminal, com o mesmo GDE_USER_DATA: mostra a janela
```

São **dois processos com o mesmo nome**: o app (janela, bandeja, log, atalhos, rede) e o dos overlays, que tem `--overlays`
na linha de comando. O segundo só nasce quando há algo para mostrar por cima do jogo e é dispensado 30 s depois de o jogo
fechar. Sem o jogo, uma nota com "Fixar no jogo" (Ferramentas → Notas), com a janela do Guia na frente, já o faz nascer
(ela aparece como widget).

```bash
pgrep -a guia-do-exilado                    # os dois PIDs; o dos overlays tem --overlays

# Memória proporcional (PSS), a medida usada nos números abaixo, em MB:
for pid in $(pgrep guia-do-exilado); do
  echo "$pid $(awk '/^Pss:/ {print int($2/1024)}' /proc/$pid/smaps_rollup) MB $(tr '\0' ' ' < /proc/$pid/cmdline)"
done

# Processador gasto em 20 s, em tiques (com `getconf CLK_TCK` = 100, o resultado ÷ 20 é a % de um núcleo):
t() { awk '{print $14 + $15}' /proc/$1/stat; }
a=$(t PID); sleep 20; b=$(t PID); echo $((b - a))
```

O `ps -o pid,rss,args -C guia-do-exilado` também serve, mas o RSS sai maior: ele conta inteira cada biblioteca e o driver
de vídeo que o app divide com outros programas. O PSS divide.

| Variável | Para quê |
| --- | --- |
| `GDE_MOTION=live` | Movimento contínuo ligado mesmo sem foco. Sem isto, o terminal em que você mede tira o foco da janela e as animações param. É o pior caso |
| `GDE_MOTION=subtle` · `off` | Só acontecimentos · nada se mexe (o piso) |
| `GDE_AMBIENTE=0` | Desliga a escolha do driver de vídeo na abertura, para comparar |
| `ICED_BACKEND=tiny-skia` | Desenho sem placa de vídeo |

O `GDE_MOTION` só vale para a janela principal (`crates/gde-ui/src/motion.rs:109`); os overlays nunca têm movimento
contínuo. O `debug.log` da pasta de teste ajuda a cronometrar: `overlays: processo N aberto`, `overlays: o jogo está fechado;
processo dispensado até ele voltar`, `janela fechada; o Guia segue na bandeja` e, na abertura, `vídeo: só Vulkan, drivers …`.

## Números medidos

### 05/12/2026, sem o jogo

A mesma máquina e o mesmo roteiro da rodada de 02 para 03/12/2026, sobre o código do PR #36 (dívidas técnicas), agora com o
comparador com o PoB2 e as figuras do PoE2DB. Os scripts de `poc-rust/medidas/` ganharam a aba PoB2 e o `pob.py`, que fala
direto com o processo do motor; o executável medido ficou guardado lá (`binarios/`), para a próxima rodada ter com o que
comparar. **O driver da NVIDIA foi reinstalado em 03/12/2026 às 18h37**, depois da rodada anterior: janela e overlays de
antes e de depois dessa data não se comparam um a um.

| Medida | 03/12 | 05/12 |
| --- | --- | --- |
| Executável | 50,1 MB | **64,1 MB** (+10,7 de dados, as figuras do PoE2DB; +1,5 de código, o LuaJIT e o comparador) |
| Na bandeja, nunca aberto (2 s) | 25 MB | 28 a 29 (os 4 a mais são páginas do executável, que cresceu, e não memória do app) |
| Na bandeja, depois do aquecimento da checagem de preço | 35 (inglês) · 37 a 39 (português, rede) · 28 (português, disco) | 39 · 41 · 31 |
| Janela aberta | 145 · 148 a 150 · 139 | **131 · 134 · 125** |
| Fechada depois de aberta (1ª / 2ª vez, inglês) | 54 / 58 MB | 58 / 62 |
| Com a checagem de preço desligada: bandeja, janela, fechada | 26 · 135 · 45 / 49 MB | 31 · 123 · 50 / 55 |
| Janela: até o 1º quadro · reabrir pela bandeja | 249 · 258 a 270 ms | 239 · 251 a 259 ms |
| Processador: com animações · sem · escondido | 4,7 a 5,0% · 0,8 a 0,9% · 0,1 a 0,2% | 4,6% · 0,8 a 0,9% · 0 a 0,2% |
| Na bandeja, vezes que o app acorda por segundo | ~73 | ~58 |
| Processo dos overlays sozinho, com o HUD · escondido | 95 a 97 · 87 a 89 MB | **78 · 70** |
| Guia e overlays juntos | overlays 90 MB, Guia 19 MB | overlays 73, Guia 23 |
| HUD, popup de item e menus: 1ª vez · seguintes | 260 a 291 · 29 (HUD), 47 a 62 ms | 263 a 281 · 32 (HUD), 53 a 60 ms |

A janela e os overlays caíram sem mudança no app que explique: o mais provável é o driver reinstalado. **Cada aba**, na 1ª
visita: o Craft subiu de +10,2 para +20,4 MB, mas quase tudo são páginas do executável que o sistema pode descartar (as
figuras das bases e do PoE2DB: 8,7 → 28,5 MB lidos do arquivo; memória do app, +0,7 MB). A aba PoB2, sem build escolhida,
não muda a memória; montar as Configurações leva 1,0 ms. A bateria de captura abriu as **34 telas** (as 32 de antes e as
duas subabas do PoB2), todas limpas; o processo dos overlays foi dispensado 30,3 s depois de o HUD sumir e voltou ao religar; a
escolha do driver, o `--acao` (3 ms), a segunda abertura (5 ms) e o Vulkan quebrado se comportaram como antes.

**O motor do PoB2** (o processo `--pob`, novo nesta rodada), com o PoB2 0.23.1 desta máquina, uma build salva nele e uma
armadura rara dos testes do `gde-core`. A primeira comparação é a do app: subir o PoB2, conferir, carregar a build e
comparar, um pedido logo depois do outro. "Parado" é 1,5 s depois da última resposta.

| Passo | Sem a coleta de lixo | Com a coleta (desde 05/12/2026) |
| --- | --- | --- |
| 1ª comparação (subir 1,3 s, build 0,3 s, comparar) | 1,6 s · 319 a 322 MB | 1,6 s · 317 a 323 MB logo depois, **304 a 310** parado |
| Comparar o mesmo item 10 vezes | 5 a 9 ms cada · 329 a 331 MB | 6 a 7 ms · 304 a 310 MB (sem coleta: não chega aos 16 MB) |
| Pesos de um slot (busca de upgrades): 1ª · de novo | 443 a 524 · 193 a 275 ms · 367 a 381 MB | 323 a 344 · 206 a 212 ms · **304 a 310** MB |
| Parado 5 s | 0% de um núcleo, a memória não volta | 0%, 304 a 310 MB |
| Fechar | 415 ms | 314 ms |

Cada coleta gasta 0,3 a 0,4 s de processador, com a conversa já parada. Testado e **não adotado**: coletar logo depois de
cada resposta (o motor ficou em 254 a 261 MB, mas cada pedido da primeira comparação esperaria a coleta do anterior: pela
conta, 0,4 s depois de subir e 0,3 s depois da build) e
coletar também no fim de subir o PoB2 (254 a 257 MB, com +0,4 s na primeira comparação, que passa a 2,0 s). Os 50 MB de
diferença são o lixo de subir o PoB2 misturado com a build carregada logo depois: coletado só no fim, deixa buracos no meio
do que continua em uso, que o sistema não consegue pegar de volta. Também testado: o ajuste do alocador que deixaria
devolver mais memória ao fechar a janela sem `unsafe` (`glibc.malloc.mmap_threshold` menor) tira só 1 a 2 MB; descartado.

### Noite de 02 para 03/12/2026, antes da 1.0, sem o jogo

A mesma máquina e o mesmo roteiro de 01/12/2026, agora com todas as abas, a checagem de preço e o Craft. Os scripts estão
em `poc-rust/medidas/`, fora do repositório (com um `LEIA.md` de como montar a cópia instrumentada). "Rede" é a primeira
abertura do dia, quando o app baixa as listas do site de trade; "disco", o app reaberto em menos de 12 h, com as listas já
gravadas. "Antes" e "depois" da única mudança desta rodada (ver "A checagem de preço", em "O que mantém o app leve").

| Medida | 01/12 | 02/12, antes | 03/12, depois |
| --- | --- | --- | --- |
| Na bandeja, nunca aberto (2 s, antes do aquecimento) | 19 MB | 24 MB | 25 MB |
| Na bandeja, depois do aquecimento da checagem de preço | — | 50 MB (inglês) · 64 a 69 (português, rede) · 60 (português, disco) | **35** (inglês) · **37 a 39** (português, rede) · **28** (português, disco) |
| Janela aberta | 106 MB | 159 a 161 (inglês) · 171 a 180 (português) | **145** (inglês) · **148 a 150** (português, rede) · **139** (português, disco) |
| Fechada depois de aberta (1ª / 2ª vez) | 39 / 44 MB | 70 / 73 (inglês) · 80 a 88 / 84 a 92 (português) | **54 / 58** (inglês) · **57 / 61** (português, rede) · **48 / 52** (português, disco) |
| Com a checagem de preço desligada: bandeja, janela, fechada | — | 26 · 135 · 45 / 49 MB | igual |
| Janela: até o 1º quadro (8 aberturas, mediana) | 242 ms | 249 ms | igual (nada mudou na abertura) |
| Janela: reabrir pela bandeja | — | 258 a 270 ms | igual |
| Processador: com animações · sem · escondido | 4,5% · 0,8% · 0,2% | 4,7 a 5,0% · 0,8 a 0,9% · 0,1 a 0,2% | igual |
| Processo dos overlays sozinho, com o HUD · escondido | 70 · 62 MB | 95 a 97 · 87 a 89 MB | igual |
| Guia e overlays juntos (código e driver divididos entre os dois) | — | overlays 90 MB, Guia 19 MB | igual |
| HUD, popup de item e menus: 1ª vez · seguintes | 265 a 285 · ~30/~55 ms | 260 a 291 · 29 (HUD), 47 a 62 ms (popups e menus) | igual |

**Cada aba**, com a janela aberta e as animações ligadas, 3 s em cada uma, na ordem: o quanto a memória sobe ao entrar
pela primeira vez. Campanha +0,7 MB · Regex +1,2 · Mapas +0,2 · Craft +10,2 (quase tudo é o executável: as figuras das
bases) · Economia +0,2 · Ferramentas +0,1 · Configurações +2,4 · **Guias +37,6 · Builds +78,0** (ocultas; ver "Conhecido e
não mexido"). Montar a tela leva de 0,13 a 0,36 ms (as Configurações, 1,1 ms); desenhar e apresentar um quadro, até 1,3 ms;
com as animações, 32 a 36 quadros por segundo.

**As baterias, todas passando:** 1.324 testes (`cargo test --workspace`; eram 1.321 antes desta rodada), clippy com
`-D warnings` limpo; a bateria de captura abriu as 32 telas (todas as abas e seções, em português e inglês) e cada uma saiu
limpa, com o PNG; o processo dos overlays foi dispensado 30,3 s depois de o HUD sumir e voltou ao religar; a escolha do
driver, o `GDE_AMBIENTE=0`, a escolha do jogador (`WGPU_BACKEND=gl`), o `--acao` (3 ms), a segunda abertura (5 ms) e o
Vulkan quebrado (o app sobe em software, sem cair) se comportaram como em 01/12/2026. Os formatos `.rpm` e AppImage não
foram gerados (sem `rpmbuild` e `appimagetool` nesta máquina).

**Não explicado:** sem a checagem de preço, a janela aberta pesa 135 MB contra 106 em 01/12/2026, e o processo dos overlays,
95 contra 70. O driver da NVIDIA é o mesmo desde 04/11/2026. Nos overlays, a parte do próprio app é só ~16 MB: o resto é o
driver (37 MB), a memória de vídeo mapeada (20 a 28 MB) e as páginas do executável (18 MB), que crescem com o código. Não
há binário de 01/12/2026 para comparar (a cópia de segurança não guardou o `target/`).

### 01/12/2026, sem o jogo

Máquina: Ryzen 7 5700X, RTX 3070, Pop!_OS 24.04 com COSMIC (Wayland), monitor 1440p a 60 Hz. Em release, memória
proporcional (PSS). "Antes" e "depois" das três mudanças descritas em "O que mantém o app leve".

| Medida | Antes | Depois |
| --- | --- | --- |
| Escondido na bandeja, nunca aberto | 26 MB | **19 MB** |
| Janela aberta | 143 MB | **106 MB** |
| Fechada depois de aberta (1ª vez / 2ª) | 82 / 86 MB | **39 / 44 MB** |
| Janela: até o 1º quadro | 316 ms | **242 ms** |
| Processo dos overlays, com o HUD | 106 MB | **70 MB** |
| Processo dos overlays, escondido | 98 MB | **62 MB**, e **zero** 30 s depois de o jogo fechar |
| HUD, popup de item e menus: a 1ª vez | 318 a 355 ms (um HUD, 464) | **265 a 285 ms** |
| Os mesmos, da 2ª em diante (HUD / popup e menus) | ~30 / ~55 ms | igual |

O que já estava bom e não mudou:

- trocar de aba não custa memória (±0,1 MB; as Configurações somam 5 MB uma vez);
- não vaza: 10 voltas nas 8 abas, +0,2 MB; 20 aberturas da janela, estável depois das primeiras;
- processador: 4,5% de um núcleo com as animações, 0,8% sem, 0,2% escondido; as telas da Campanha (Recompensas,
  Desempenho, Ajustes) e Mapas, abertas e paradas, de 0,6% a 1,0%, com 2.000 passadas no arquivo de mapas;
- placa de vídeo: +2 W com as animações, nada mensurável sem; quadro de 1,1 ms, o pior de 3,0 ms;
- overlays parados: 0,2% de um núcleo e nenhum quadro; 5 minutos de HUD mudando a cada segundo, com o popup abrindo e
  fechando: 70,8 MB desde o primeiro minuto.

**Atenção:** estes números são de antes das abas Guias, Builds, Economia e Ferramentas (com o Craft), das Configurações
completas, da checagem de preço e dos ícones dos itens dentro do executável. Refeitos na noite de 02 para 03/12/2026 (acima).

### 01/12/2026, com o jogo (o primeiro teste dentro do jogo, lido no `debug.log`)

38 minutos, a mesma máquina, um processo de overlays só do começo ao fim, nenhuma queda. O driver certo foi escolhido. O
primeiro HUD levou 590 ms (o jogo ainda carregava); as seis voltas seguintes, de 23 a 29 ms. Com o jogo aberto, durante
30 s: o Guia com 93 MB e 0,7% de um núcleo (janela aberta), os overlays com 58 MB e 0,9%; o jogo usava 231%. O jogo fechou e
o processo dos overlays saiu 30,3 s depois de o HUD sumir, em 154 ms. No fim, na bandeja: 41 MB.

### Tamanho

Os pacotes refeitos na manhã de 02/12/2026, já com os ícones dos itens e as figuras das bases dentro: `.deb` 23 MB, `.rpm`
27 MB, AppImage 27 MB e `.tar.gz` 27 MB (antes dos ícones: 13, 17, 16 e 17 MB). Tudo vai dentro do executável: fontes,
dados, ilustrações e ícones (só os ícones dos itens são 6,7 MB, e as figuras das bases, 6,1 MB). Em troca, nenhum pedido
de rede por imagem. Na Release da 0.9.0 (06/12/2026, já com o motor do PoB2): `.deb` 32,6 MB, `.rpm` 36,3 MB, AppImage
36,0 MB, `.tar.gz` 36,3 MB, e no Windows o `-portatil.exe` 59,0 MB e o `-instalador.exe` 30,5 MB (MiB, lidos dos arquivos
da Release). De onde vieram os ~10 MB a mais dos pacotes Linux desde 02/12/2026 não foi medido.

Na noite de 02/12/2026 os 576 ícones do poe.ninja passaram de PNG para **WebP sem perda** (`libwebp`, esforço máximo):
os arquivos foram de 5,98 MB para 4,73 MB, com os mesmos pixels (conferido com o decodificador do app, arquivo por
arquivo), e o executável de release caiu 1.105.920 bytes (de 51.168.856 para 50.062.936). A queda no executável é
menor que a dos arquivos porque 53 ícones são cópias idênticas de outros, e o ligador guarda cada conteúdo uma vez só.

Em 04/12/2026 entraram as figuras do PoE2DB (comando `figuras` do `gde-importar`): 1.346 arquivos WebP, 10,48 MB, como o
site entrega. Medido em 05/12/2026: o executável de release foi a **64,1 MB** (os dados, +10,7 MB; o código, +1,5 MB, com o
LuaJIT e o comparador). Os pacotes não foram refeitos; comprimindo só o executável, a estimativa é de uns 10,5 MB a mais
em cada um (o `.deb`, de 23 para uns 33 MB). Ver "Conhecido e não mexido".

Refeitos na madrugada de 03/12/2026, do zero (3 min 14 s): `.deb` **22,9 MB** e `.tar.gz` **26,5 MB**; o executável, 50,1 MB
(22,5 MB de código e 20,1 MB de dados, quase todos imagens e fontes). Nenhum caminho pessoal dentro, e ele só se liga à
glibc. O `.rpm` e o AppImage não foram gerados (faltam as ferramentas nesta máquina).

## O que mantém o app leve (conferido no código em 02/12/2026)

### Movimento

- **Movimento contínuo** (brasas, estandarte, selo, tocha) só na janela principal, com ela em foco e o jogo fora de foco
  (`Pace::main`, `crates/gde-ui/src/motion.rs:97`). Com o jogo ou outra janela na frente, ele para. O jogador escolhe em
  Configurações → Geral → Animações (Completas, Discretas, Desligadas).
- **Por cima do jogo só existe acontecimento**, que toca uma vez e para (`Pace::overlay`, `motion.rs:119`).
- Quem anima é o próprio componente e só pede o próximo quadro enquanto tem o que mostrar: parado, o app não redesenha
  por causa dele.
- **Enfeite parado guarda o desenho** (`Drawn`, `crates/gde-ui/src/ornaments.rs:67`). O pulso de 250 ms remonta a tela; sem
  o cache, cada enfeite parado seria refeito quatro vezes por segundo — são mais de quarenta na Campanha.

### Relógios

- **O pulso de 250 ms** é o único relógio rápido permanente (o `PULSE` de `crates/gde-ui/src/app/mod.rs` e a assinatura em `app/start.rs`): o foco a cada
  pulso, o `Client.txt` a cada 2 (500 ms), a janela do jogo, a inatividade, o monitor e o cronômetro a cada 4 (1 s).
- **O relógio de 40 ms** só existe com algo em andamento por cima do jogo: uma cópia esperada, um popup ou menu à vista,
  uma macro ou busca a caminho, a janela de preço aberta (o `QUICK` de `app/mod.rs` e a assinatura em `app/start.rs`; `ingame.rs:219`).
- **O atualizador** confere 8 s depois de abrir e a cada 6 h, se a checagem estiver ligada
  (`crates/gde-ui/src/updates.rs:23` e `:25`; `app/start.rs`).
- **Atalhos no modo evdev:** a leitura é bloqueante (a linha dorme até o kernel ter evento) e a lista de teclados é refeita
  a cada 2 s (`crates/gde-platform/src/linux/hotkeys.rs:48` e `:388`). No modo atalho do sistema, o padrão, não há linha
  nenhuma lendo teclado.
- Trabalho lento (abrir uma imagem, a rede) roda fora do laço da interface (`Task::perform`, `net_task`).

### O processo dos overlays

- **Nasce só quando há o que mostrar** (`Process::send`, `crates/gde-ui/src/overlays/process.rs:171`). Esconder não abre
  processo.
- **É dispensado com o jogo fechado há 30 s e nada à vista** (o `GAME_GONE` de `app/mod.rs` e o `rest_overlays` de `app/game.rs`; `process.rs:236`). Parado, ele segurava
  ~100 MB e 40 MB de vídeo até o app sair. Sem saber se o jogo está aberto, ele fica. O preço: o primeiro HUD depois de o
  jogo voltar leva ~270 ms, e não ~30.
- **A âncora**, uma superfície invisível de 1×1, segura a conexão gráfica entre um HUD e outro
  (`crates/gde-ui/src/overlays/stage.rs:328`). Sem ela, cada alt-tab criaria e desfaria uma, e o HUD voltaria em 230 ms em
  vez de 37 (medido em 01/12/2026).
- Uma queda em série não vira laço: até 4 aberturas por minuto (`process.rs:30`).

### Ao fechar a janela

- **A janela é fechada de verdade**, não escondida, e a placa de vídeo fica livre para o jogo (`App::hide`, em `crates/gde-ui/src/app/main_window.rs`). Só o "Sair"
  da bandeja encerra o app.
- **A ilustração do ato é solta** (`campaign::State::release_art`, `crates/gde-ui/src/screens/campaign/mod.rs:271`, chamada
  pelo `App::release_art`, em `app/main_window.rs`), e na bandeja ela nem é aberta.
- **O alocador do sistema fica com limite fixo** (`glibc.malloc.trim_threshold=131072`,
  `crates/gde-platform/src/linux/environment.rs:47`). De fábrica esse limite cresce quando o app devolve um bloco grande (a
  ilustração), e da segunda vez em diante os blocos grandes ficavam com o app.
- **O que só serve à tela sai junto com ela** (desde 02/12/2026): ao fechar a janela, além da ilustração do ato, saem as
  capas de Guias e de Builds e a imagem da prévia das Configurações (2,3 MB aberta), e voltam a ser abertas quando a tela
  aparecer de novo (`App::release_art`, em `crates/gde-ui/src/app/main_window.rs`). As Configurações usam os dados do jogo que o app já
  tem abertos, em vez de uma segunda cópia em memória estática. Até então as capas, a prévia e a cópia ficavam até o app
  sair. Quanto isso tira da bandeja **não foi medido**.
- **`malloc_trim` ao fechar a janela** levaria a bandeja de 39/44 para 30/31 MB (medido em 01/12/2026), mas exige `unsafe`,
  que o workspace proíbe. Ficou de fora, por decisão do mantenedor (07/12/2026).

### Na abertura

- **Só o driver da placa** (`linux/environment.rs:53`). Sem isto, a biblioteca do Vulkan carregava o driver de todas as
  placas, com o LLVM do de software, e o motor subia o OpenGL junto. Medido em 01/12/2026: um terço da memória e um quarto
  do tempo de abrir a janela eram disso. O Guia lê em `/sys/class/drm` quem cuida da placa, confere se o Vulkan dela está
  instalado e recomeça a si mesmo com as variáveis certas (o mesmo processo, ~2 ms). **Na dúvida nada muda:** placa
  desconhecida, máquina virtual, driver ausente ou variável que o jogador já definiu. O navegador que o app abre não herda
  nada disso (`environment.rs:80`). `GDE_AMBIENTE=0` desliga.
- **Sempre com a placa de vídeo** (decisão do autor, 01/12/2026). O ajuste "Desenhar o app sem a placa de vídeo" saiu; a
  chave `window.disableGpu` continua intacta no `config.json`, porque o app em Electron ainda a usa. O iced cai sozinho para
  o desenho em software quando a máquina não tem placa que sirva.

### Imagens

- WebP, dentro do executável, abertas fora do desenho (`crates/gde-ui/src/art.rs`): abrir uma ilustração leva dezenas de
  milissegundos e travaria a troca de ato.
- Cada ícone de item ganha um só `Handle`, criado uma vez (`crates/gde-ui/src/game_icons.rs:23`): um novo a cada quadro
  faria o iced decodificar a imagem de novo toda vez.

### O motor do PoB2 (desde 04/12/2026)

- **Processo à parte, aberto só na primeira comparação ou busca** e fechado com 5 minutos parado (`IDLE`,
  `crates/gde-ui/src/comparator.rs`): os ~300 MB do PoB2 voltam inteiros ao sistema.
- **O lixo do Lua é coletado com a conversa parada há 1 s** (`QUIET` e `Engine::tidy`, `crates/gde-pob/src/server.rs` e
  `engine.rs`; desde 05/12/2026), e só se o Lua cresceu 16 MB desde a última coleta: comparar um item deixa ~1 MB, então
  não há coleta a cada comparação. Sem isso o LuaJIT só coleta quando o Lua dobra de tamanho, e o motor ficava em 367 a
  381 MB em vez de 304 a 310. Os pedidos chegam por uma thread à parte, só para o laço saber quando a conversa parou; o Lua
  fica numa só.

### A checagem de preço (desde 03/12/2026)

- **As listas do site de trade não ficam na memória quando estão no disco** (`load_lists` e `ensure_lists`,
  `crates/gde-net/src/trade.rs`). O aquecimento, 4 s depois de abrir, só confere se o arquivo de 12 h está em dia e, se não
  está, baixa e grava; nem o abre. A primeira checagem de preço da sessão lê do disco e monta os índices, que ela guarda.
  Antes, as listas cruas ficavam no cache do cliente de rede para sempre: 7 MB vivos (14 MB com o jogo em português), mais o
  que o alocador retinha das cópias. O custo: **+4 ms por lista** na primeira checagem, numa thread de fundo (montar os
  índices já levava 13 ms). Sem pasta de dados, ficam na memória, como antes.
- **Sem cópia inteira das listas:** o `result` sai da resposta com `Value::take`, e o arquivo é escrito direto delas
  (`write_lists`), sem montar um terceiro JSON. O pico ao baixar caiu de ~3 cópias para uma.
- **As listas em inglês são lidas uma vez** quando a primeira checagem monta os índices e os dicionários do português juntos
  (`Job::Prepare`, `crates/gde-ui/src/price.rs`).
- Testado e **descartado**: limitar as arenas do alocador (`glibc.malloc.arena_max=1`). Antes desta mudança tirava ~8 MB; depois
  dela, nada no caso comum e 7 MB a mais na bandeja quando as listas vêm da rede.

## Conhecido e não mexido

Anotado em 01/12/2026 e não refeito:

- O pulso de 250 ms redesenha a janela mesmo sem mudança: 1,1% de um núcleo em vez de 0,3%.
- **Em software, as animações ocupam ~90% de um núcleo**, a 8 quadros por segundo. Quem não tem placa que sirva pode usar
  Animações → Discretas ou Desligadas.
- A prévia das Configurações abria uma segunda cópia dos dados do jogo: ~1,5 MB e 15 ms no primeiro clique. Corrigido em
  02/12/2026: ela usa a cópia do app.
- Com a NVIDIA, a cada fecha e abre da janela o driver deixa dois descritores abertos (`/dev/dri/renderD128` e
  `/dev/nvidiactl`). Não é do app (em software não cresce), e o limite daquela máquina era de 1.048.576.

Anotado na noite de 02 para 03/12/2026:

- **As capas de Guias e Builds são abertas por inteiro.** As 8 das Builds têm 1500×1500 (8,6 MB cada, abertas, mais o
  recorte) para um cartão de 150 px de altura; as 4 das Guias, ~6 MB cada. Entrar nas duas abas soma 116 MB, que só saem
  quando a janela fecha. Como as duas estão ocultas, o jogador não paga isso hoje. **Antes de elas voltarem ao cabeçalho:**
  abrir só o recorte, já no tamanho do cartão, e a imagem inteira só na página da build, soltando-a ao sair dela.
- **Na bandeja, o app acorda ~73 vezes por segundo** somando as threads (0,1 a 0,2% de um núcleo). É o pulso de 250 ms: a
  thread do relógio (`async-io`) troca de vez ~42 vezes por segundo esperando trava, e a principal, ~17. Mexer nisso é
  reestruturar o pulso; não vale antes da 1.0.
- O pulso continua redesenhando a janela sem mudança: com a janela aberta e as animações desligadas, 0,8 a 0,9% de um
  núcleo (o mesmo de 01/12/2026). O iced redesenha toda janela depois de qualquer mensagem
  (`iced_winit` 0.14.1, `lib.rs:1215`).

Anotado em 05/12/2026:

- **As figuras do PoE2DB vão no tamanho em que o site entrega**: 464 delas passam de 128 px (até 212×420), e aparecem
  com 64 px no máximo. Encolhidas para caber em 128 px, iriam de 6,4 para 1,7 MB: −4,7 MB no executável e no pacote, sem
  efeito na memória. Seria no comando `figuras` do `gde-importar` (a regra 6, abaixo). A qualidade não foi conferida a olho.
- **Coletar o lixo também no fim de subir o PoB2** tiraria mais 50 MB do motor, ao custo de +0,4 s na primeira comparação
  (ver a rodada de 05/12/2026). Ficou de fora; é escolha do mantenedor.
- O `malloc_trim` ao fechar a janela ficou de fora (decisão do mantenedor, 07/12/2026); o ajuste sem `unsafe` foi
  testado e não serve.

## O que não foi conferido

- **A rodada de 02 para 03/12/2026 foi sem o jogo.** A primeira checagem de preço lendo as listas do disco foi medida só pela
  leitura em si (4 ms por lista) e pelos testes com um site de mentira; nenhuma checagem foi feita com um item do jogo. Na
  manhã de 03/12/2026, com o jogo aberto no esconderijo (fora da campanha, então sem HUD): o Guia na bandeja com 30 MB e
  0,15% de um núcleo, enquanto o jogo usava 144% e 7,4 GB; com as listas já no disco, o aquecimento não baixou nem abriu
  nenhuma (só a liga e as moedas). A janela aberta e os overlays por cima do jogo não foram medidos. Logo depois, a
  primeira checagem de preço de verdade da sessão: a janela abriu 124 ms depois do `Ctrl+D`, e a busca saiu 48 ms depois
  disso, já contando ler as listas do disco e montar os índices.
- Por que a janela e o processo dos overlays pesam ~25 a 30 MB a mais que em 01/12/2026 (ver "Não explicado", acima). Em
  05/12/2026, depois de o driver ser reinstalado, caíram 14 e 17 a 19 MB: provavelmente é dele, mas não foi provado.
- **A rodada de 05/12/2026 também foi sem o jogo.** Não medidos: a janela de preço com a figura por cima do jogo, a busca de
  upgrades contra o site de trade (só a parte do motor, sem pedido ao site) e o card do comparador no jogo. Os pacotes não
  foram refeitos.
- **Com o jogo, só o teste de 01/12/2026.** Não conferidos: o HUD voltando quando o jogo abre de novo, depois de o processo
  dos overlays ser dispensado; os menus e o popup por cima do jogo; o efeito nos quadros do jogo; placas AMD e Intel e
  notebook com duas placas (só a regra da escolha de driver foi testada, com os arquivos delas). Ver
  [TESTES_PENDENTES.md](TESTES_PENDENTES.md).

## Histórico: o app em Electron

A 0.5.5 foi medida em 30/11/2026 **no Windows, em outra máquina**, somando o *working set* dos processos do Electron com o
app aberto e o jogo fechado. Não é a mesma medida do PSS: a comparação vale só como ordem de grandeza.

| | Electron 0.5.5 (Windows, 30/11/2026) | Rust (Linux, 01/12/2026) |
| --- | --- | --- |
| Processos | 4 (eram 12 antes da otimização daquele dia) | 1 na bandeja; 2 com algo por cima do jogo |
| Memória com a janela aberta, sem o jogo | ~425 MB (eram ~1056 MB) | 106 MB; 19 MB na bandeja |
| Ao focar o jogo | +~320 MB (as janelas de overlay já prontas) | o processo dos overlays: 58 a 70 MB |
| Processador parado | ~0,3% (0,06 s em 20 s) | 0,2% na bandeja; 0,8% com a janela aberta, sem animação |
| Pacote | instalador de ~116 MB (quase todo o Chromium) | 23 a 27 MB |

Lá o ganho de 30/11/2026 veio de criar as janelas de overlay só quando o jogo ganhava o foco e fechá-las 3 min depois de ele
sair; aqui esse papel é do processo dos overlays, dispensado 30 s depois de o jogo fechar. O documento antigo, com o roteiro
em PowerShell, está no git: `git show 5968c5e:docs/OTIMIZACAO.md`.

## Regras para não voltar a pesar

1. **Movimento contínuo só na janela principal**, pelo `Pace` de `motion.rs`: com ela em foco, nunca com o jogo em foco.
   Por cima do jogo, só acontecimento. Nada de componente que peça quadro parado.
2. **Enfeite novo passa pelo `Drawn`** de `ornaments.rs`, que guarda o desenho enquanto nada muda.
3. **Relógio novo só enquanto o recurso está ativo**, como o de 40 ms. Nada abaixo de 250 ms permanente. Trabalho lento sai
   do laço da interface.
4. **Overlay novo vai no processo dos overlays**, nasce só quando há o que mostrar e entra na conta de "à vista" do
   `rest_overlays` (`app/game.rs`). Sem isso, o processo pode ser dispensado com ele aberto.
5. **O que só serve à tela é solto quando ela fecha e não é aberto na bandeja**, como a ilustração do ato. Memória estática
   (`static`, `OnceLock`) fica até o app sair: só para o que é pequeno.
6. **Imagem nova:** WebP, já no tamanho de uso, dentro do executável, aberta fora do desenho. Ícone de item: dentro do app,
   sem pedido de rede.
7. **Dependência nova:** licença compatível com a MIT ([REGRAS.md](REGRAS.md)), e o tamanho do pacote entra na conta.
8. **Medir antes e depois** de mudança grande, com o roteiro acima, e anotar aqui com a data e a máquina.
