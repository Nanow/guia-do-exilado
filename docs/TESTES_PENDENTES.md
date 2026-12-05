# O que o autor ainda precisa testar no jogo

**Do app em Rust, só o HUD foi usado dentro do PoE 2 até 02/12/2026** (01/12/2026, em janela maximizada: aparecer por cima
do jogo, as setas, fechar no X e religar, arrastar pela alça, o foco indo e voltando e o log avançando o guia). O resto foi
conferido com testes automáticos, capturas de tela e as ferramentas abaixo, sem o jogo. Esta lista é o que só dá para fechar jogando, em ordem de importância.

**Na manhã de 03/12/2026**, pelo `debug.log`, com o Guia no modo atalho do sistema: duas checagens de preço, o menu de regex
duas vezes e o HUD por cima do jogo. Os itens abaixo dizem o que isso fechou e o que ficou aberto.

> Para testar no jogo, abra o Guia **sem** `GDE_USER_DATA`. Com a pasta de teste, os atalhos do COSMIC chamam
> `guia-do-exilado --acao ...` sem a variável, procuram o Guia da pasta de verdade e são descartados ("sem app aberto para
> receber"). Foi o que aconteceu na primeira tentativa desse dia.

Ferramentas que ajudam (nenhuma abre a janela do app):

```bash
cargo run -p gde-platform --example foco -- 60              # quem está em foco e qual regra reconheceria o jogo
cargo run -p gde-platform --example atalhos -- 120 --enviar # os atalhos da sua config, e a omnikey de verdade
cargo run -p gde-platform --example log                     # o Client.txt desta máquina e o que o app entendeu dele
```

## 1. Checagem de preço

- [ ] `Ctrl+D` / `Ctrl+Alt+D` (ou `--acao priceCheck` / `priceLocked`) num item raro, numa moeda e numa gema. O resultado bate
      com o da 0.6.0? Apareceu algum 429 (limite do site)? Os limites `X-Rate-Limit-*` de verdade só aparecem aqui.
      **Em parte, 03/12/2026:** os dois atalhos abriram a janela por cima do jogo (a primeira da sessão, 124 ms depois da
      tecla; a busca saiu 48 ms depois disso, já contando ler as listas do disco e montar os índices); três buscas e seis pedidos de anúncios, todos com 200, de 228 a
      334 ms; nenhum 429. Um `Ctrl+D` apertado com o menu de regex aberto foi ignorado, como o código manda. Falta: que item
      era, a comparação com a 0.6.0, a moeda e a gema.
- [ ] O mesmo com o cliente do jogo em português. Desde 02/12/2026 a janela mostra os nomes do jogo em português (moeda,
      item, base, classe, modificadores, propriedades): algum ficou em inglês ou diferente do que o jogo escreve? O ícone da
      moeda aparece ao lado do preço?
- [ ] A figura do item no topo da janela (04/12/2026): num único, num raro, numa gema, num frasco, num charm e numa waystone,
      a figura aparece e é a do item que o jogo mostra? E com o cliente em português? Só foi conferida em captura, sem o jogo.
- [ ] A janela de preço por cima do jogo: posição ao lado do painel, clique, roda nos números, a prévia do anúncio, fechar ao
      afastar o mouse, Ctrl segurado mantendo aberta. **Em parte, 03/12/2026:** a do `Ctrl+D` fechou ao afastar o mouse; a do
      `Ctrl+Alt+D` ficou aberta e fez duas buscas novas (filtro mexido e Pesquisar). Posição, roda e prévia não conferidas.
- [ ] `Ctrl+D` num item raro: todas as linhas à vista vêm marcadas, e os mods somados num pseudo-mod continuam em
      **Ocultos**, desmarcados? O site acha algum item, ou a busca fica apertada demais? `Ctrl+Alt+D` no mesmo item: só os
      pseudo-mods e as propriedades principais marcados, como antes (03/12/2026).
- [ ] Um raro com runa, implícito, prefixos e sufixos (03/12/2026): os grupos saem na ordem do jogo, o "3 de 3" bate com o
      item, cada linha caiu no grupo certo (um profanado, um trincado, um refinado), e as duas linhas de um híbrido ficam
      juntas? Um único e um item normal continuam com a lista de sempre?
- [ ] Modo atalho do sistema com **outra** tecla no desktop (F11, por exemplo) e com o `Ctrl+D` apertado e solto depressa: a
      cópia sai? Desde 02/12/2026 o Guia pergunta ao XWayland se o Ctrl ainda está segurado, em vez de supor.
- [ ] Os filtros novos de 02/12/2026 (ver [funcionalidades/checagem-preco.md](funcionalidades/checagem-preco.md), "Do texto
      do item ao modificador do site"): marcar `+# to Armour` num peitoral, a velocidade de ataque numa arma e um
      `reduced Attribute Requirements`, pesquisar, e ver se o site acha itens. Nenhuma linha do item fica "não reconhecida"
      além das que o site não tem?

## 2. Teclas chegando ao jogo

- [ ] Omnikey, macro de chat e o menu rápido de regex (F6) chegando ao PoE 2 pelo teclado virtual. **Em parte, 03/12/2026:**
      o F6 abriu o menu duas vezes e o registro diz "busca enviada ao campo do vendedor" nas duas; se o texto apareceu no
      campo do jogo não foi conferido. Omnikey e macro, não usados.
- [x] O foco reconhecido com o jogo rodando (`steam_app_2694490` + `Path of Exile 2`): `via=classe+título`, 03/12/2026.
- [ ] **CapsLock alternando no jogo** com a omnikey no modo evdev (a tecla não é consumida): incomoda? Isso decide se a omnikey
      padrão continua sendo o CapsLock no Linux.

## 3. Atalhos

- [x] Modo atalho do sistema: um atalho registrado no COSMIC (`scripts/atalhos-cosmic.py`) chegando ao Guia **aberto**
      (03/12/2026: `F6`, `Ctrl+D` e `Ctrl+Alt+D`, "ação entregue pelo compositor"). `F7` a `F10` não foram apertados.
- [ ] Modo evdev (Configurações → Atalhos → leitura do teclado; vale na próxima abertura): omnikey, macros, ESC segurado
      abrindo o Guia.
- [ ] A captura de tecla no campo de atalho, com a mão.
- [ ] Teclado sem fio desligado e religado no meio da sessão.

## 4. Overlays

- [ ] HUD em janela comum: clique, arrasto, posição guardada. Em fullscreen sem bordas, o aviso de que o clique não chega.
- [ ] Popup de item e de waystone, menu de macros e menu de regex junto ao mouse. (03/12/2026: o menu de regex apareceu; se
      junto ao mouse, não conferido. O HUD apareceu em 206 ms, e o processo dos overlays saiu 30,6 s depois de o jogo fechar.)
- [ ] Os widgets de alarme e de nota por cima do jogo, o arrasto, e o **som** do alarme (`pw-play`).
- [ ] O desenho novo dos overlays (03/12/2026), por cima do jogo: o HUD lê bem de relance (etapa, setas, alarme na faixa
      própria, rodapé)? Em fullscreen sem bordas, com as teclas de etapa configuradas, o aviso e as teclas embaixo das setas
      batem com o que a tecla faz? Na waystone aberta, clicar num modificador perigoso muda a nota dele? No alarme tocando,
      Dispensar e Repetir funcionam? Na nota, o objetivo feito sai riscado?

## 5. Telas e configurações

- [ ] Clique e rolagem em Guias, Builds, Economia, Ferramentas, Configurações e Ajuda (só foram vistas em captura).
- [ ] O caminho do `Client.txt` escrito à mão; o `Client.txt` dentro do prefixo do Proton (nesta máquina só havia o da Steam).
- [ ] O (!) do cabeçalho clicado (sem acesso ao teclado, atalho em conflito, jogo não encontrado).
- [ ] **Craft, Flux:** desde 02/12/2026 o simulador troca todas as resistências (o texto do jogo diz "all"), e o item pode
      sair com duas da mesma. É o que o jogo faz? E com o item já tendo a resistência de destino?
- [ ] Craft, "Copiar item": o texto colado no site de trade ou noutra ferramenta é aceito (`Item Class: Body Armours`)?
- [ ] Craft, tier por tipo de modificador (02/12/2026): o tier que o cartão mostra bate com o do jogo (Ctrl+Alt+C) num cinto
      com Flask Mana Recovery rate e num amuleto com +1 Minion Skills? E o modificador de essência (ex.: +5 Spell num cajado)?
- [ ] Fechar a janela em Guias, em Builds e em Configurações → Aparência, e reabrir pela bandeja: as capas e a prévia voltam?
- [ ] **Mapas → Meus critérios → Buscar no site de trade** (04/12/2026): o botão abre a página do site no seu navegador, e as
      waystones listadas batem com o que a regex acha no baú (o mesmo perfil, com "pelo menos um" e com "todos")? O pedido ao
      site foi aceito em 04/12/2026, e o autor abriu a página com o perfil Minions (os grupos "Not" e "Count" vieram
      certos; o Endgame Filters veio desligado, corrigido no mesmo dia, falta ver de novo). Conferir também os avisos
      (mínimo que fica de fora pelo "ou"; mínimos que viram obrigatórios, só com propriedades; Item Quantity de fora) e a
      contagem do botão quando o site pede espera.
- [ ] **Config com valor estranho** (04/12/2026): com o app fechado, trocar no `config.json` um número de `mapInfo.mins` por
      `7.5` e o `timer.afkSeconds` por `"abc"`, e abrir. As outras escolhas continuam, o mínimo vira 8, o tempo de AFK volta
      a 10, e o original fica em `config.ilegivel.json` (o `debug.log` diz onde).

## 6. Cliente do jogo em português

- [ ] Um item raro e um waystone copiados (Ctrl+Alt+C) de um cliente em português: o teste usa itens montados com a tabela de
      rótulos, não copiados.
- [ ] As linhas de nível e de morte do `Client.txt` em português.

## 7. Pacotes e atualização

- [ ] O `.deb`, o `.rpm`, o AppImage e o `.tar.gz` instalados **nesta** máquina, com o jogo. (Em máquina limpa, sem jogo, os
      três primeiros abriram e fecharam sem erro.)
- [ ] O atualizador de ponta a ponta: pede uma Release com AppImage neste repositório (`Nanow/guia-do-exilado`).
- [ ] A CI no GitHub: o `linux.yml` (à mão) e o `release.yml` (com uma tag) nunca rodaram lá. Os passos de conferência do
      `release.yml` só foram rodados nesta máquina, com um `gh` de mentira.
- [ ] O `windows.yml` (à mão) nunca rodou. Os testes nunca rodaram num Windows de verdade: só o clippy, de forma cruzada, e
      os testes compilados para Windows no Wine, nesta máquina (03/12/2026).
- [ ] O `cargo xtask pacotes` (03/12/2026) gerou aqui o `.deb`, o `.tar.gz` e o `-portatil.exe`; o `.rpm` e o AppImage
      ficaram sem gerar (sem `rpmbuild` nem `appimagetool` nesta máquina) e só rodam na CI, que nunca rodou no GitHub. O
      instalador NSIS nunca foi gerado nem aberto.

## 8. Windows e overlays em janela comum (revisão para o Windows, 03/12/2026)

- [ ] Os overlays em janela comum no **GNOME** (sem `wlr-layer-shell`, pelo XWayland): só foram conferidos no COSMIC,
      forçando o caminho (`GDE_OVERLAYS=janela`), com o HUD do exemplo `overlays` (lugar, tamanho e altura seguindo o
      conteúdo). Os popups, os menus com teclado, a janela de preço, os widgets e o arrasto do HUD por esse caminho, nunca.
- [ ] Num Windows: o portátil e o instalado se atualizando (o `.exe` em uso renomeado para `.old` e apagado na abertura
      seguinte; o app novo esperando o antigo fechar), o instalador (pasta por usuário, atalhos, desinstalar), a instância
      única pelo named pipe (no Wine, o pedido de primeira instância do pipe não vale; num Windows, deve valer), abrir pasta
      e link pelo `ShellExecuteW`, o fuso do sistema, e o `.exe` de release abrindo sem console.
- [ ] Num Windows com a 0.6.0 instalada: qual pasta ela usa (`%APPDATA%\guia-do-exilado` ou `%APPDATA%\Guia do Exilado`), e
      que o app em Rust lê a mesma config.
