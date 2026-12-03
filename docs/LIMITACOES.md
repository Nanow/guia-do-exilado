# Limitações conhecidas

O que o app em Rust não faz, ou faz pela metade, e por quê. O que ainda precisa ser conferido dentro do jogo está em
[TESTES_PENDENTES.md](TESTES_PENDENTES.md).

## Sistema

- **Só Linux.** O Windows ([Fase 4 do plano da migração](MIGRACAO_RUST.md#fase-4--windows--g)) foi adiado: quem joga no
  Windows continua com a versão 0.6.0, em Electron. Compilado para outro sistema, o app abriria só a janela, sem bandeja,
  foco do jogo, atalhos nem overlays — e nem isso foi conferido.
- **Pacotes só para x86_64**, com glibc 2.35 ou mais nova (Ubuntu 22.04, Debian 12, Fedora 36 em diante).
- **Overlays em janela comum onde não há `wlr-layer-shell`** — o GNOME é o caso conhecido. O app detecta, registra no
  `debug.log` e abre os overlays como janelas comuns sempre por cima, pelo X11 (o XWayland, onde o jogo também roda). Sem a
  região de clique: com um botão à vista, a janela inteira recebe o clique. **Nunca foi testado no GNOME**; sem X11, não
  há overlays.
- **Sem bandeja no GNOME sem extensão** (AppIndicator). Sem bandeja, a janela abre à vista em vez de escondida, e o motivo
  vai para o `debug.log`.
- **Sem XWayland, o app não sabe qual janela está na frente** e assume o jogo em foco (como o app no Windows fazia quando a
  leitura falhava). Com o PoE 2 pelo Proton o XWayland sempre existe; isso só pesa em compositor sem ele.

## Modo de tela do jogo

| Modo do PoE 2 | Overlays aparecem | HUD clicável |
| --- | --- | --- |
| Janela comum | sim | **sim** |
| Fullscreen sem bordas | sim | **não** — o Wine prende o ponteiro e o clique não chega ao overlay |
| Tela cheia exclusiva | não | não |

O app avisa quando o jogo está num modo que impede o clique. Toda ação importante também existe como atalho, que funciona em
qualquer modo. Duas saídas para o clique em fullscreen sem bordas foram testadas e falharam (overlay como janela X11, ajuste
do Wine); passar o foco ao app por um atalho antes de clicar ficou como ideia, não testada.

## Atalhos

O Wayland não deixa um app comum registrar atalho global. Por isso há dois modos (Configurações → Atalhos):

- **Atalho do sistema** (padrão): cada atalho é registrado no desktop, chamando `guia-do-exilado --acao <id>`. O app não lê o
  teclado. Custa registrar um por um (no COSMIC, o `scripts/atalhos-cosmic.py` registra todos). Ações que dependem de soltar
  a tecla — como **segurar ESC para abrir o Guia** — não existem neste modo.
- **Leitura do teclado (evdev)**: o app lê `/dev/input` e exige que o usuário possa lê-lo (grupo `input`). **A tecla não é
  consumida**: o jogo também a recebe, e quem usa CapsLock como omnikey vê o CapsLock alternar no jogo. A troca de modo vale
  na próxima abertura.
- **Sem botões do mouse** nos atalhos: só teclado.
- **Enviar tecla ao jogo exige `/dev/uinput` gravável.** Na maioria das distribuições com Steam já é; se não for, o app avisa.
  Os pacotes não mudam permissão nenhuma.
- **A inatividade só conta o teclado, e só no modo evdev.** O Wayland não diz há quanto tempo o jogador está parado. Mexer o
  mouse não conta, e no modo atalho do sistema o cronômetro não pausa por inatividade.

## Jogo e dados

- **Regex de vendedor e de gemas só funciona com o cliente do jogo em inglês:** os padrões são trechos do texto em inglês.
- **Cliente do jogo em português:** o item copiado é traduzido para o formato em inglês antes de ser lido, mas **nenhum item
  copiado de um cliente em português foi testado** — o teste usa itens montados com a tabela oficial de rótulos. As linhas
  de nível e de morte do `Client.txt` em português também não foram conferidas.
- **Modificadores novos de waystone** aparecem como "não reconhecidos" até os dados (`assets/data/map-mods.json`) serem
  atualizados.
- **Profit Calculator** continua "em breve" dentro de Ferramentas.

## Atualização

- **Só o AppImage se atualiza sozinho.** O `.deb`, o `.rpm` e o `.tar.gz` só avisam que há versão nova; quem instala é o
  gerenciador de pacotes ou o jogador.
- **O atualizador nunca rodou de ponta a ponta:** nenhuma Release ainda tem AppImage.
