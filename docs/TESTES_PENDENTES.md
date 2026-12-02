# O que o autor ainda precisa testar no jogo

**Nada do app em Rust foi usado dentro do PoE 2 até 02/12/2026.** Tudo foi conferido com testes automáticos, capturas de tela
e as ferramentas abaixo, sem o jogo. Esta lista é o que só dá para fechar jogando, em ordem de importância.

Ferramentas que ajudam (nenhuma abre a janela do app):

```bash
cargo run -p gde-platform --example foco -- 60              # quem está em foco e qual regra reconheceria o jogo
cargo run -p gde-platform --example atalhos -- 120 --enviar # os atalhos da sua config, e a omnikey de verdade
cargo run -p gde-platform --example log                     # o Client.txt desta máquina e o que o app entendeu dele
```

## 1. Checagem de preço

- [ ] `Ctrl+D` / `Ctrl+Alt+D` (ou `--acao priceCheck` / `priceLocked`) num item raro, numa moeda e numa gema. O resultado bate
      com o da 0.6.0? Apareceu algum 429 (limite do site)? Os limites `X-Rate-Limit-*` de verdade só aparecem aqui.
- [ ] O mesmo com o cliente do jogo em português.
- [ ] A janela de preço por cima do jogo: posição ao lado do painel, clique, roda nos números, a prévia do anúncio, fechar ao
      afastar o mouse, Ctrl segurado mantendo aberta.

## 2. Teclas chegando ao jogo

- [ ] Omnikey, macro de chat e o menu rápido de regex (F6) chegando ao PoE 2 pelo teclado virtual.
- [ ] O foco reconhecido com o jogo rodando (`steam_app_2694490` + `Path of Exile 2`).
- [ ] **CapsLock alternando no jogo** com a omnikey no modo evdev (a tecla não é consumida): incomoda? Isso decide se a omnikey
      padrão continua sendo o CapsLock no Linux.

## 3. Atalhos

- [ ] Modo atalho do sistema: um atalho registrado no COSMIC (`scripts/atalhos-cosmic.py`) chegando ao Guia **aberto**.
- [ ] Modo evdev (Configurações → Atalhos → leitura do teclado; vale na próxima abertura): omnikey, macros, ESC segurado
      abrindo o Guia.
- [ ] A captura de tecla no campo de atalho, com a mão.
- [ ] Teclado sem fio desligado e religado no meio da sessão.

## 4. Overlays

- [ ] HUD em janela comum: clique, arrasto, posição guardada. Em fullscreen sem bordas, o aviso de que o clique não chega.
- [ ] Popup de item e de waystone, menu de macros e menu de regex junto ao mouse.
- [ ] Os widgets de alarme e de nota por cima do jogo, o arrasto, e o **som** do alarme (`pw-play`).

## 5. Telas e configurações

- [ ] Clique e rolagem em Guias, Builds, Economia, Ferramentas, Configurações e Ajuda (só foram vistas em captura).
- [ ] O caminho do `Client.txt` escrito à mão; o `Client.txt` dentro do prefixo do Proton (nesta máquina só havia o da Steam).
- [ ] O (!) do cabeçalho clicado (sem acesso ao teclado, atalho em conflito, jogo não encontrado).

## 6. Cliente do jogo em português

- [ ] Um item raro e um waystone copiados (Ctrl+Alt+C) de um cliente em português: o teste usa itens montados com a tabela de
      rótulos, não copiados.
- [ ] As linhas de nível e de morte do `Client.txt` em português.

## 7. Pacotes e atualização

- [ ] O `.deb`, o `.rpm`, o AppImage e o `.tar.gz` instalados **nesta** máquina, com o jogo. (Em máquina limpa, sem jogo, os
      três primeiros abriram e fecharam sem erro.)
- [ ] O atualizador de ponta a ponta: pede uma Release com AppImage. **Cuidado:** se ela for a "latest" do repositório, o app
      0.6.0 no Windows anuncia a versão e não consegue baixar. Um repositório de teste evita isso.
