# Otimização (memória, processador, placa de vídeo e tamanho)

Última revisão: 02/12/2026, sobre o app em Rust (só Linux). Objetivo: o Guia ser leve em PC fraco, sem perder função nem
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
completas e dos ícones dos itens dentro do executável (02/12/2026). **Não foram refeitos.**

### 01/12/2026, com o jogo (o primeiro teste dentro do jogo, lido no `debug.log`)

38 minutos, a mesma máquina, um processo de overlays só do começo ao fim, nenhuma queda. O driver certo foi escolhido. O
primeiro HUD levou 590 ms (o jogo ainda carregava); as seis voltas seguintes, de 23 a 29 ms. Com o jogo aberto, durante
30 s: o Guia com 93 MB e 0,7% de um núcleo (janela aberta), os overlays com 58 MB e 0,9%; o jogo usava 231%. O jogo fechou e
o processo dos overlays saiu 30,3 s depois de o HUD sumir, em 154 ms. No fim, na bandeja: 41 MB.

### Tamanho

Os pacotes refeitos na manhã de 02/12/2026, já com os ícones dos itens e as figuras das bases dentro: `.deb` 23 MB, `.rpm`
27 MB, AppImage 27 MB e `.tar.gz` 27 MB (antes dos ícones: 13, 17, 16 e 17 MB). Tudo vai dentro do executável: fontes,
dados, ilustrações e ícones (só os ícones dos itens são 6,7 MB, e as figuras das bases, 6,1 MB). Em troca, nenhum pedido
de rede por imagem. O tamanho dos pacotes não foi medido de novo desde então.

Na noite de 02/12/2026 os 576 ícones do poe.ninja passaram de PNG para **WebP sem perda** (`libwebp`, esforço máximo):
os arquivos foram de 5,98 MB para 4,73 MB, com os mesmos pixels (conferido com o decodificador do app, arquivo por
arquivo), e o executável de release caiu 1.105.920 bytes (de 51.168.856 para 50.062.936). A queda no executável é
menor que a dos arquivos porque 53 ícones são cópias idênticas de outros, e o ligador guarda cada conteúdo uma vez só.

## O que mantém o app leve (conferido no código em 02/12/2026)

### Movimento

- **Movimento contínuo** (brasas, estandarte, selo, tocha) só na janela principal, com ela em foco e o jogo fora de foco
  (`Pace::main`, `crates/gde-ui/src/motion.rs:97`). Com o jogo ou outra janela na frente, ele para. O jogador escolhe em
  Configurações → Aparência e idioma → Animações (Completas, Discretas, Desligadas).
- **Por cima do jogo só existe acontecimento**, que toca uma vez e para (`Pace::overlay`, `motion.rs:119`).
- Quem anima é o próprio componente e só pede o próximo quadro enquanto tem o que mostrar: parado, o app não redesenha
  por causa dele.
- **Enfeite parado guarda o desenho** (`Drawn`, `crates/gde-ui/src/ornaments.rs:67`). O pulso de 250 ms remonta a tela; sem
  o cache, cada enfeite parado seria refeito quatro vezes por segundo — são mais de quarenta na Campanha.

### Relógios

- **O pulso de 250 ms** é o único relógio rápido permanente (`crates/gde-ui/src/app.rs:65` e `:1807`): o foco a cada
  pulso, o `Client.txt` a cada 2 (500 ms), a janela do jogo, a inatividade, o monitor e o cronômetro a cada 4 (1 s).
- **O relógio de 40 ms** só existe com algo em andamento por cima do jogo: uma cópia esperada, um popup ou menu à vista,
  uma macro ou busca a caminho, a janela de preço aberta (`app.rs:69` e `:1813`; `ingame.rs:219`).
- **O atualizador** confere 8 s depois de abrir e a cada 6 h, se a checagem estiver ligada
  (`crates/gde-ui/src/updates.rs:23` e `:25`; `app.rs:1810`).
- **Atalhos no modo evdev:** a leitura é bloqueante (a linha dorme até o kernel ter evento) e a lista de teclados é refeita
  a cada 2 s (`crates/gde-platform/src/linux/hotkeys.rs:48` e `:388`). No modo atalho do sistema, o padrão, não há linha
  nenhuma lendo teclado.
- Trabalho lento (abrir uma imagem, a rede) roda fora do laço da interface (`Task::perform`, `net_task`).

### O processo dos overlays

- **Nasce só quando há o que mostrar** (`Process::send`, `crates/gde-ui/src/overlays/process.rs:171`). Esconder não abre
  processo.
- **É dispensado com o jogo fechado há 30 s e nada à vista** (`app.rs:73` e `:711`; `process.rs:236`). Parado, ele segurava
  ~100 MB e 40 MB de vídeo até o app sair. Sem saber se o jogo está aberto, ele fica. O preço: o primeiro HUD depois de o
  jogo voltar leva ~270 ms, e não ~30.
- **A âncora**, uma superfície invisível de 1×1, segura a conexão gráfica entre um HUD e outro
  (`crates/gde-ui/src/overlays/stage.rs:328`). Sem ela, cada alt-tab criaria e desfaria uma, e o HUD voltaria em 230 ms em
  vez de 37 (medido em 01/12/2026).
- Uma queda em série não vira laço: até 4 aberturas por minuto (`process.rs:30`).

### Ao fechar a janela

- **A janela é fechada de verdade**, não escondida, e a placa de vídeo fica livre para o jogo (`app.rs:1242`). Só o "Sair"
  da bandeja encerra o app.
- **A ilustração do ato é solta** (`campaign::State::release_art`, `crates/gde-ui/src/screens/campaign/mod.rs:271`, chamada
  em `app.rs:1246` e `:1337`), e na bandeja ela nem é aberta (`app.rs:630`).
- **O alocador do sistema fica com limite fixo** (`glibc.malloc.trim_threshold=131072`,
  `crates/gde-platform/src/linux/environment.rs:47`). De fábrica esse limite cresce quando o app devolve um bloco grande (a
  ilustração), e da segunda vez em diante os blocos grandes ficavam com o app.
- **O que só serve à tela sai junto com ela** (desde 02/12/2026): ao fechar a janela, além da ilustração do ato, saem as
  capas de Guias e de Builds e a imagem da prévia das Configurações (2,3 MB aberta), e voltam a ser abertas quando a tela
  aparecer de novo (`App::release_art`, em `crates/gde-ui/src/app.rs`). As Configurações usam os dados do jogo que o app já
  tem abertos, em vez de uma segunda cópia em memória estática. Até então as capas, a prévia e a cópia ficavam até o app
  sair. Quanto isso tira da bandeja **não foi medido**.
- **`malloc_trim` ao fechar a janela** levaria a bandeja de 39/44 para 30/31 MB (medido em 01/12/2026), mas exige `unsafe`,
  que o workspace proíbe. Ficou de fora; a decisão espera o mantenedor ([STATUS.md](STATUS.md)).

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

## Conhecido e não mexido

Anotado em 01/12/2026 e não refeito:

- O pulso de 250 ms redesenha a janela mesmo sem mudança: 1,1% de um núcleo em vez de 0,3%.
- **Em software, as animações ocupam ~90% de um núcleo**, a 8 quadros por segundo. Quem não tem placa que sirva pode usar
  Animações → Discretas ou Desligadas.
- A prévia das Configurações abria uma segunda cópia dos dados do jogo: ~1,5 MB e 15 ms no primeiro clique. Corrigido em
  02/12/2026: ela usa a cópia do app.
- Com a NVIDIA, a cada fecha e abre da janela o driver deixa dois descritores abertos (`/dev/dri/renderD128` e
  `/dev/nvidiactl`). Não é do app (em software não cresce), e o limite daquela máquina era de 1.048.576.

## O que não foi conferido

- **Nada foi medido depois de 01/12/2026**: as abas novas, o Craft e os ícones dentro do executável entraram depois.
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
   `rest_overlays` (`app.rs:711`). Sem isso, o processo pode ser dispensado com ele aberto.
5. **O que só serve à tela é solto quando ela fecha e não é aberto na bandeja**, como a ilustração do ato. Memória estática
   (`static`, `OnceLock`) fica até o app sair: só para o que é pequeno.
6. **Imagem nova:** WebP, já no tamanho de uso, dentro do executável, aberta fora do desenho. Ícone de item: dentro do app,
   sem pedido de rede.
7. **Dependência nova:** licença compatível com a MIT ([REGRAS.md](REGRAS.md)), e o tamanho do pacote entra na conta.
8. **Medir antes e depois** de mudança grande, com o roteiro acima, e anotar aqui com a data e a máquina.
