# Otimização (memória, processador, placa de vídeo e tamanho)

Última revisão: 10/12/2026, a primeira rodada no Windows (0.9.8) e as melhorias que saíram dela; as anteriores foram só no Linux. Objetivo: o Guia ser leve em PC fraco, sem perder função nem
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

### No Windows

O mesmo roteiro, em PowerShell. Não há PSS no Windows; os números do Windows **não se comparam um a um** com os do Linux,
só em ordem de grandeza. São três medidas de memória:

- **privada** (`PrivateMemorySize64`): tudo o que o processo comprometeu e é só dele. É a mais estável e a usada aqui;
- **a "Memória" do Gerenciador de Tarefas** (o conjunto de trabalho privado): a parte da privada que está na RAM agora.
  O Windows tira páginas do processo parado, então ela oscila;
- **a da placa de vídeo** (dedicada e compartilhada), do contador `GPU Process Memory`.

```powershell
$env:GDE_USER_DATA = "$env:TEMP\gde-medida"   # pasta de teste
.\target\release\guia-do-exilado.exe          # abre na bandeja
.\target\release\guia-do-exilado.exe          # de novo, com a mesma pasta: mostra a janela

# Os processos (o dos overlays tem --overlays; o do motor do PoB2, --pob):
Get-CimInstance Win32_Process -Filter "Name='guia-do-exilado.exe'" | Select-Object ProcessId, CommandLine

# Memória privada e a "Memória" do Gerenciador, em MB:
$id = 1234
$p = Get-Process -Id $id
$w = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$id").WorkingSetPrivate
"privada {0:N1} · Gerenciador {1:N1}" -f ($p.PrivateMemorySize64 / 1MB), ($w / 1MB)

# Placa de vídeo (bytes):
Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory |
  Where-Object Name -like "pid_${id}_*" | Select-Object DedicatedUsage, SharedUsage
```

**Processador: pelos ciclos, não pelo `TotalProcessorTime`.** O Windows conta o tempo de processador em fatias de 15,6 ms.
Com centenas de despertares por segundo, a mesma aba parada saiu com 0% numa medida e 5 a 7% na seguinte. Os ciclos
(`QueryProcessCycleTime`) são exatos: divididos pela frequência do momento, dão a fração de um núcleo.

```powershell
Add-Type 'using System;using System.Runtime.InteropServices;public static class C{[DllImport("kernel32.dll")]static extern
bool QueryProcessCycleTime(IntPtr h,out ulong c);[DllImport("kernel32.dll")]static extern IntPtr OpenProcess(uint a,bool i,
int p);public static ulong Of(int p){ulong c;QueryProcessCycleTime(OpenProcess(0x1000,false,p),out c);return c;}}'
$a = [C]::Of($id); Start-Sleep 10; $b = [C]::Of($id)
$f = Get-CimInstance Win32_PerfFormattedData_Counters_ProcessorInformation -Filter "Name='_Total'"
"{0:N2}% de um núcleo" -f (100 * ($b - $a) / ($f.ProcessorFrequency * $f.PercentofMaximumFrequency / 100 * 1e6) / 10)
```

Detalhes que mudam o número:

- **O 1º uso de um `.exe` novo leva ~3,4 s até a bandeja** (contra ~0,11 s depois): é o antivírus lendo o arquivo. Abrir
  uma vez antes de medir.
- **Esperar o Guia da medida anterior sair de vez** antes de abrir o próximo (`Get-Process` até não sobrar nenhum): se ele
  ainda está fechando, o novo diz "já tinha um Guia aberto", pede a janela a ele e sai, e o roteiro mede um processo que
  não existe mais. No `debug.log`, essa linha **antes** do "abrindo" denuncia (depois dele, é o 2º `.exe` que pede a
  janela, o normal).
- Com o DirectX 12, a memória de uma aba com figuras tem um pico nos primeiros ~4 s depois de a janela abrir (no Craft,
  ~260 MB, que assentam em ~226): medir depois dele.
- O `GDE_TAB=<aba>` (o fim da chave `nav.*`: `campaign`, `myBuild`, `builds`, `pob`, …) abre a janela direto numa aba: é
  como se mede a memória de cada uma.
- **Para o processo dos overlays nascer sem o jogo**, um alarme vencido com o widget ligado: com a janela em foco não
  dá, porque o PowerShell não consegue trazê-la para a frente. No `ferramentas.json` da pasta de teste:
  `{"tools":{"alarms":[{"id":"a","label":"x","total":4000,"endsAt":<agora + 4000 ms>,"left":0,"state":"running"}],"overlay":true,"sound":false}}`.
- `WGPU_BACKEND=dx12`, `vulkan` ou `ICED_BACKEND=tiny-skia` escolhem o desenho, para comparar.
- O motor do PoB2 se mede pelo stdin e pelo stdout (`guia-do-exilado.exe --pob`), um pedido JSON por linha (ver
  `crates/gde-pob/src/protocol.rs`). O PowerShell 5.1 põe um BOM no começo da entrada: o 1º pedido deve ser descartável.

## Números medidos

### 10/12/2026, no Windows, sem o jogo (0.9.8)

A mesma máquina das rodadas do Linux (Ryzen 7 5700X, RTX 3070, 1440p a 60 Hz), agora no **Windows 11 Home** (26300), driver
da NVIDIA 32.0.16.2147, com o executável de release do `main` da 0.9.8 (64,5 MB). Medido com o método de "No Windows",
acima. Os roteiros desta rodada ficaram fora do repositório. Na coluna do Linux, o PSS de 05/12/2026, que serve só como
ordem de grandeza.

| Medida | Windows, 0.9.8 | Linux, 05/12 |
| --- | --- | --- |
| Abrir até a bandeja | 113 ms (3,4 s no 1º uso de um `.exe` novo: o antivírus) | — |
| Na bandeja, nunca aberto (2 s) · depois do aquecimento (16 s) | **9,6 · 13,4 MB** privada (8,3 · 11,6 no Gerenciador) | 28 a 29 · 39 |
| Janela aberta (Campanha) | 311 MB privada · 152 no Gerenciador · vídeo 126 dedicada + 74 compartilhada | 131 |
| Fechada depois de aberta (1ª / 2ª / 10ª vez) | **207 / 212 / 227 MB** privada (133 / 152 / 172 no Gerenciador) | 58 / 62 |
| Janela à vista: 1ª vez · de novo | 590 · 450 ms (contando ~110 ms da 2ª abertura do `.exe`, que pede a janela) | 239 · 251 a 259 (até o 1º quadro) |
| Processador: com animações · sem · na bandeja (pelos ciclos) | 5,5% · 0,8 a 1,0% · 0,2% | 4,6% · 0,8 a 0,9% · 0 a 0,2% |
| Despertares por segundo: na bandeja · janela parada | ~70 · ~450 (três threads do driver acordam 155, 111 e 111 vezes) | ~58 · — |
| Processo dos overlays, com um widget de alarme | 190 MB privada · 95 no Gerenciador · vídeo 49 + 58 · 0,1% | 78 (com o HUD) |

**Cada aba**, num processo novo, sem animação, 6 s depois de abrir (memória privada · Gerenciador · vídeo dedicado). A
maioria fica no mesmo patamar: Regex, Mapas, Craft, PoB2 (sem build), Economia e Ferramentas, de 235 a 241 MB · 106 a 110 ·
98,5. Acima dele: Campanha **294** · 133 · 126 (a ilustração do ato); Configurações 256 · 109 · 115; **Minha build 312 · 185**
· 98,5; **Builds 368 · 185 · 150**; Guias (oculta) 340 · 145 · 163. A Minha build abre as sete capas das Builds só para usar
uma no cabeçalho (`App::load_art`, `Tab::Builds | Tab::MyBuild`). Parado, o processador fica entre 0,8 e 1,0% em todas as
abas.

**O desenho pela placa: qual interface.** A 0.9.8 pede `WGPU_BACKEND=vulkan,dx12` (`windows/environment.rs`, sem o OpenGL; depois desta rodada, só `dx12`).
O wgpu abre as duas para escolher, carrega os dois drivers da NVIDIA e fica com o Vulkan (os números do padrão e os de "só
Vulkan" são iguais). Na aba Ferramentas, abrindo e fechando a janela 4 vezes:

| | Padrão (Vulkan e DX12) | Só Vulkan | Só DX12 | Em software (tiny-skia) |
| --- | --- | --- | --- | --- |
| Janela aberta: privada · Gerenciador · vídeo | 234 · 106 · 98,5 + 57,5 | 236 · 106 · 98,5 + 57,5 | **205 · 97 · 78 + 48** | **21** · — · 0 |
| Fechada, da 1ª à 4ª vez (privada) | 134 → 138 | 153 → 154 | 120 → 154 | **14,2 → 14,6** |
| Janela à vista: 1ª vez · seguintes | 590 · 450 ms | **400 · 270** | 580 · 390 | — |
| Arquivos da NVIDIA depois de fechar | o do Vulkan e o compilador (`nvoglv64`, `nvgpucomp64`) ficam | ficam | **todos saem** | — |
| Overlays, widget do alarme: privada · Gerenciador · processador | 190 · 95 · 0,1% | 190 · 95 · 0,1% | **160 · 60 · 0,03%** | — |

**De quem é a memória que fica depois de fechar.** O desenho em software prova que não é do app: com ele, o Guia tem 21 MB
privados com a janela aberta e volta a 14 MB ao fechar, estável depois de 4 aberturas. Com a placa, sobram 115 a 155 MB, e a
maior parte está em três blocos de 32, 32 e 18 MB que sobrevivem ao fechamento (lido região por região, com
`VirtualQueryEx`). O iced solta o compositor quando a última janela fecha e cria outro na abertura seguinte
(`iced_winit` 0.14.1, `lib.rs:1419`), mas o wgpu e o driver não devolvem tudo, e a sobra cresce alguns MB a cada abertura.
Na Campanha, ela fica de 155 a 227 MB. À parte, nos dois modos, **~50 MB de fontes chinesas e japonesas do Windows ficam
mapeadas** (`simsunb.ttf` 21, `simsun.ttc` 17,5, `msgothic.ttc` 8,6, `SimsunExtG.ttf` 3,4): o texto do iced vai atrás delas
procurando algum caractere que as fontes do Guia não têm. É memória de arquivo, que o Windows descarta sozinho; o
Gerenciador nem a conta na coluna "Memória".

**Depois das melhorias** (o mesmo dia, o ramo `desempenho-windows` em release, 64,6 MB; os itens em "Anotado em
10/12/2026", abaixo). O mesmo roteiro, lado a lado com a 0.9.8 (memória privada; no Gerenciador entre parênteses):

| Medida | 0.9.8 | Depois |
| --- | --- | --- |
| Na bandeja (2 s · 16 s) | 9,6 · 13,4 MB | 9,2 · 13,8 (igual) |
| Janela aberta, Campanha: aos 4 s · depois de 20 s animando · sem animação | 311 · 314 · 291 | 287 · **259** · **248** |
| Fechada depois de aberta (1ª / 2ª / 10ª vez) | 207 / 212 / 227 (133 / 152 / 172) | **135 / 152 / 187** (86 / 120 / 155) |
| Abas, sem animação: Regex, Mapas, PoB2, Economia, Ferramentas | 235 a 241 (106 a 110) | **195 a 200** (84 a 90) |
| Campanha · Configurações · Guias | 294 · 256 · 340 | 249 · 217 · 230 |
| **Minha build · Builds** | **312 · 368** (185 · 185) | **200 · 232** (90 · 115) |
| Craft, assentado | 241 | 228 (com o DirectX 12, um pico de ~260 nos primeiros 4 s, igual na 0.9.8 forçada a ele) |
| Fontes do Windows mapeadas (Ferramentas) | 53,4 MB (SimSun, MS Gothic, Courier, Cascadia…) | **0,4** (só a Consolas) |
| Processo dos overlays, widget do alarme | 190 (95) · 0,1% | **157 (60)** · 0,09% |
| Processador pelos ciclos: bandeja · janela parada · com animações | 0,25% · 0,92 a 0,99% · 5,8% | 0,23% · 0,95 a 1,01% · 5,6% (igual) |
| Despertares por segundo, janela parada (as threads que mais acordam) | 152, 108, 108, 49… | **69, 47, 26…** (as três do driver do Vulkan saem) |
| Janela à vista, por aba | 572 a 688 ms | 456 a 602 |

O tempo das contas, no programa à parte que chama o `gde-core` com os dados reais, as duas versões em seguida e nas mesmas
condições: a tradução de um título da Campanha em português, **18,6 → 0,1 µs**, e a lista do Ato 1, **284 → 16 µs**; a figura
de um item mágico (`base_in_name`), **307 → 0,4 µs**; a busca da Economia ordenada pelo nome, 293 → 107 µs (pelo preço,
107 → 89). A Alquimia continua com ~94 ms, agora fora da janela; marcar um alvo depois dela só reconta. O processador da
tabela foi lido pelos ciclos, porque o roteiro geral (pelo `TotalProcessorTime`) deu o dobro para a versão nova numa
medida e o mesmo na seguinte. Os tempos de abrir até a bandeja e a primeira janela da rodada (7,8 e 3,6 s) são do
antivírus lendo o `.exe` novo; e parte das medidas de depois rodou com outro trabalho pesado na máquina (não do Guia):
os números de memória privada não mudam com isso, os de tempo foram refeitos quando ela ficou livre.

**O motor do PoB2**, com o PoB2 0.24.0 desta máquina, a build de exemplo do repositório
(`crates/gde-ui/examples/dados/build-exemplo.xml`, nível 52, pequena: não havia build salva no PoB2) e a mesma armadura rara.
Subir o PoB2 **2,2 s**; carregar a build, 8 ms; a 1ª comparação, 24 ms, e as seguintes, 5 a 8 ms; os pesos de um slot (a busca
de upgrades), 217 ms e depois 130 ms; memória, ~310 MB depois da 1ª comparação e 326 MB depois dos pesos (a coleta, 1 s
depois, gastou 0,3 s de processador e não devolveu nada); fechar, 293 ms. Com uma build de verdade, carregar e
comparar levam mais.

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

Anotado em 10/12/2026 (a rodada do Windows, na 0.9.8), do maior ganho para o menor, e **feito no mesmo dia** no ramo
`desempenho-windows`, menos o que cada item diz que ficou de fora (o depois, em "Depois das melhorias", na rodada do
Windows acima). Os itens 4 a 9 vêm de uma leitura do código. Onde há tempo, ele foi medido num programa à parte que chama as funções do `gde-core` com os dados
reais, e não no app.

1. **No Windows, desenhar só pelo DirectX 12** (`WITHOUT_GL = "dx12"` em `crates/gde-platform/src/windows/environment.rs`,
   no lugar de `"vulkan,dx12"`). Medido na NVIDIA: −30 MB com a janela aberta, **−35 MB no processo dos overlays**, que
   vive a partida inteira, menos processador parado nele, a janela reabre 60 ms mais rápido, e todos os arquivos do driver
   saem ao fechar. "Só Vulkan" abre a janela mais rápido (270 ms em vez de 450), sem ganho de memória. Falta conferir numa
   placa AMD e numa Intel, e o que acontece numa máquina sem DirectX 12 (pela regra do iced, cai no desenho em software).
   **Feito** (`ONLY_DX12`); quem pôs o `WGPU_BACKEND` continua com o seu.
2. **A memória que fica depois de fechar a janela no Windows** (115 a 227 MB, contra 14 MB do próprio app) é do wgpu e
   do driver, e não do código do Guia. O item 1 diminui a sobra. Para tirá-la de vez, só desenhando a janela principal num
   processo à parte, como os overlays, que sai quando ela fecha: é uma reestruturação grande, e não vale antes de saber se
   o jogador nota. Vale também conferir se a sobra que cresce a cada abertura é um vazamento do iced/wgpu ao recriar o
   compositor, para relatar lá. **Ficou de fora:** o processo à parte (pelo tamanho da mudança) e o relato (é publicar
   fora do projeto, decisão do mantenedor).
3. **As capas das Builds, agora no cabeçalho:** a aba soma **+133 MB** (+51 na placa) e a Minha build **+77 MB**, porque
   abre as sete capas de 1500×1500 só para usar uma no cabeçalho. É o que estava anotado para "antes de elas voltarem"
   (acima, 02 para 03/12/2026). O que fazer: encolher as imagens no `gde-importar` para o tamanho de uso (o cartão tem 150 px
   de altura; a página, a largura da coluna), e na Minha build abrir só a capa que ela mostra. Pela conta, cada capa
   aberta passa de 9 MB para menos de 3. **Feito ao abrir, e não no `gde-importar`:** `art::open` encolhe a capa e a
   imagem inteira, e a Minha build pede só a imagem da build dela (`Builds::load_art_for`). Medido com limites fixos (a
   capa a 320 px de altura, a imagem inteira a 560 nas Builds e a 640 nos Guias): Builds de 368 para **232 MB**, Minha
   build de 312 para **200**. Na revisão do mesmo dia, o limite fixo deixava a imagem esticada com o Windows a 200% e a
   janela larga: passou a ser a altura que a tela chega a mostrar na escala do app e do monitor (`art::Fit`, pelo
   `Theme::most_pixels`), e a escala crescendo (outro monitor, a "Escala da interface") abre as imagens de novo. Na
   escala padrão elas ficam menores que com o limite fixo (a inteira das Builds com 435 px, a capa com 233; não medido
   de novo); com o Windows a 200%, com o dobro.
   Encolher os arquivos não serve: o `image` só grava WebP sem perda, e a
   560 px o arquivo sai maior que o de 1500 px com perda (625 KB → 1.065 KB nas três capas medidas).
   **Revisto mais tarde no mesmo dia, a pedido do mantenedor:** com o `cwebp` (libwebp 1.6.0, o oficial do Google,
   assinatura conferida), que grava com perda, encolher serve. As 8 das Builds foram de 1500×1500 para **1000×1000**
   (nítidas até o Windows a 200%, onde a página usa 870 px de altura), com qualidade 80; as 4 capas dos Guias e as 5
   ilustrações dos atos ficaram do mesmo tamanho (já estão no limite do que a tela a 200% usa) e foram regravadas com
   qualidade 85 (os originais tinham ~90; as das Builds, ~74, do PoE2DB). As 17 foram de **2.705 KB para 1.557 KB**
   (−42%); a diferença para o original ficou acima de 39 dB de PSNR em todas, e os recortes conferidos lado a lado,
   em tamanho real, não mostram diferença. A `previa.webp` (26 KB) ficou como estava. O comando de cada grupo está em
   [funcionalidades/builds.md](funcionalidades/builds.md) e em [ARTE_PROMPTS.md](ARTE_PROMPTS.md).
4. **As chances da Alquimia, no Craft, travam a janela ~0,1 s por clique:** 4.000 sorteios no `update`, ao escolher a
   Alquimia (ou o Exalt com o Omen of Greater Exaltation) e a cada alvo marcado (`refresh_odds`,
   `crates/gde-ui/src/screens/craft/mod.rs`; `TRIALS`, `crates/gde-core/src/craft/odds.rs`). Medido: 95 a 104 ms em
   release. O que fazer: rodar fora da interface, como o Planejador (`net_task::blocking`), ou guardar os sorteios por item,
   material e presságios e só recontar os acertos quando os alvos mudam. **Feitos os dois** (`odds::sample` e
   `Sample::hit`; a tela em [funcionalidades/craft.md](funcionalidades/craft.md), "Chances").
5. **A janela de preço por cima do jogo refaz mais do que precisa:** cada movimento do mouse sobre ela vira uma mensagem
   (`price_pointer`, `crates/gde-ui/src/overlays/stage.rs`), e cada mensagem remonta todas as telas do processo dos
   overlays. O relógio de 40 ms monta o quadro dela duas vezes por volta (`App::quick` chama `play`, que já termina em
   `sync_overlays`, e chama `sync_overlays` de novo; `app/game.rs`), e cada quadro procura a figura de um item mágico
   percorrendo as 2.108 bases com um `format!` cada (`data.base_in_name`, ~0,3 ms medido). Só isso dá ~1,5% de um núcleo
   enquanto a janela está aberta. O que fazer: só ouvir o mouse com a dica à vista, tirar a segunda chamada, guardar a
   figura no `Check` quando o plano chega e procurar a base por um `HashSet` com os pedaços do nome. O mesmo `base_in_name`
   roda na `view` das telas do PoB2 (`pob/look.rs`), por candidato sem figura. O cartão da Minha build
   (`sync_widgets`) é montado antes de ver se o processo dos overlays existe. **Feito**, menos guardar a figura no `Check`,
   que deixou de ser preciso: a prévia pergunta onde está o olho da linha quando abre (`measure::visible_bounds`, uma
   operação de widget), sem ouvir o mouse; o relógio monta o quadro uma vez (`App::act`); o `base_in_name` procura os
   trechos do nome direto no mapa das bases (`get_key_value`), sem `format!`; e o `sync_widgets` sai antes de montar o
   cartão quando não há processo dos overlays.
6. **Gravação no disco na linha da interface:** cada tecla nas Notas lê, interpreta e regrava o `ferramentas.json`
   (`tools_desk.rs`, `save`), e o cronômetro da Campanha regrava e relê o `state.json` a cada 5 s (`progress.rs`). Com o
   antivírus do Windows, cada gravação pode custar alguns ms. O que fazer: nas Notas, gravar 0,5 s depois da última tecla e
   ao sair; no cronômetro, guardar o que foi gravado em vez de reler. **Feito** (`ToolsDesk::change_typing` e `flush`;
   `Store::write_text`). O cronômetro ainda lê o `state.json` **antes** de gravar: é a regra do arquivo dividido com a 0.6.0
   (olhar se mudou por fora), e pular a leitura pela data do arquivo não é seguro no Windows, onde ela anda em passos de até
   15 ms.
7. **Leituras do PoB2 na linha da interface:** a primeira comparação percorre a pasta de builds e interpreta o XML da build
   (`pob.ensure_scanned`, `screens/pob/mod.rs` e `compare.rs`), e a Minha build interpreta o `Data/Gems.lua` do PoB2
   (`crates/gde-ui/src/app/my_build.rs`). Com muitas builds, pode passar de 100 ms (não medido). O que fazer: `net_task::blocking`.
   **Feito em parte:** o `Gems.lua` é lido na thread da busca do Planejador, e o comparador não relê a build quando o
   caminho e a data do arquivo são os mesmos (`summary_of`; a data lida do arquivo na hora, e só o resumo que deu certo
   fica guardado). **Ficou de fora** a primeira procura na pasta de builds
   (`ensure_scanned`), que continua na interface: ela alimenta a lista, o "Antes de começar" e a escolha da build no mesmo
   `update`, e passá-la para uma thread muda o fluxo dessa tela inteira.
8. **A Campanha com os nomes do jogo em português:** `GameView::localize` percorre ~1.200 pares de nomes por título (~22 µs
   cada; 0,1 µs em inglês), e a lista remonta a cada evento de rolagem. Medido: ~0,3 ms por remontagem do Ato 1, ~2% de um
   núcleo rolando. O que fazer: guardar os textos traduzidos por passo, refeitos só quando muda o idioma. **Feito** no
   próprio `localize`, que lembra até 4.096 traduções por idioma (`Localized`, em `gde-core/src/data.rs`).
9. Menores, cada um abaixo de 0,6 ms por remontagem: a lista de modificadores e os motivos de bloqueio da bancada do Craft
   refeitos a cada `view`; a tabela da Economia inteira, sem lista virtual, e os gráficos pequenos sem `Cache`; o
   `svg::Handle` dos ícones refeito a cada `view` (`widgets.rs`, `framed`); com o jogo fechado, o foco percorre todas as
   janelas do sistema duas vezes por segundo (`game_window_exists` e `game_place` no mesmo pulso;
   `crates/gde-platform/src/windows/mod.rs` e `focus.rs`). **Feito:** a pool da bancada guardada pela escolha e refeita só
   com a aba Pool à vista (`refresh_pool`); a Economia ordena pelo nome com a chave calculada uma vez e busca sem copiar o
   nome quando ele é ASCII; os gráficos pequenos com `canvas::Cache` (`SparkDrawn`); os ícones recortados lembrados
   (`FRAMED`); e a janela do jogo procurada uma vez por volta do pulso (lembrada por 100 ms, `janela_do_jogo`). **Ficaram de
   fora** os motivos de bloqueio da bancada (~0,12 ms por desenho) e a lista virtual da Economia (o iced 0.14 não traz uma pronta; seria
   um widget próprio, para uma tabela de algumas centenas de linhas).
10. **Tamanho:** as figuras ainda vão no tamanho em que o PoE2DB entrega. 464 das `icons/poe2db` (6,4 MB) e 392 das
    `icons/bases` (5,0 MB) passam de 128 px, e o cartão da bancada mostra a base em no máximo 84×132. Encolher no
    `gde-importar` tiraria uns 5 a 9 MB do executável e do pacote, sem efeito na memória (ver 05/12/2026, acima).
    **Medido e deixado de fora:** o `image` só grava WebP sem perda, e as do PoE2DB vêm com perda. Encolhidas a 128 px
    (`poe2db`) e a 132 (`bases`), ficando com o menor arquivo de cada, as 856 passam de 11,9 MB para 9,2 MB: **−2,7 MB**, e
    370 delas sairiam maiores. E 132 px é o tamanho lógico: numa tela com escala de 150% o cartão desenha ~200 px, e em 2×
    o ganho seria menor ainda. Não compensa mudar a regra do importador (e do `scripts/importar-craft-poe2db.py`), que
    guarda os bytes como o site entrega.
11. **As fontes chinesas e japonesas mapeadas** (~50 MB de arquivo, ver a rodada do Windows): falta achar o caractere que
    o texto não acha nas fontes do Guia. Os candidatos são os símbolos da interface (▲ ▼ ◆ ○ ● ★ ☠ ✓ ⌄ ≈ ≤ ≥). Trocar
    por ícone SVG, ou embutir uma fonte pequena com eles. **Achado e feito:** não era um símbolo (todos estão na Segoe UI
    Symbol, que o fallback do `cosmic-text` tenta antes), e sim a letra de largura fixa das buscas: com a família genérica
    (`Font::MONOSPACE`), o `cosmic-text` abre **todas** as fontes de largura fixa do sistema que cobrem a escrita do texto,
    para contar quantos caracteres cada uma tem, e no Windows entram as chinesas e a japonesa. No Windows, `code_font`
    pede a Consolas pelo nome (`theme.rs`): de 53,4 MB mapeados para 0,4. À parte, o `ㅤ` (U+3164, invisível) que o poe2db
    põe em alguns textos em português do Craft abria a Malgun Gothic só para ele: sai ao ler os dados
    (`craft::without_filler`).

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
- **A rodada do Windows (10/12/2026) também foi sem o jogo**, numa placa só (NVIDIA): nada medido com o PoE2 aberto, nem o
  HUD, a janela de preço ou o card do comparador por cima dele; nenhuma placa AMD ou Intel. O motor do PoB2 foi medido com
  uma build de exemplo pequena, e não com uma de verdade. Os tempos de abrir a janela da primeira rodada daquele dia
  tiveram uma compilação rodando ao lado; os da tabela das interfaces foram refeitos com a máquina parada e batem com eles.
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
