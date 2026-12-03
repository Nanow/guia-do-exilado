# Guia do Exilado no Linux — pacotes

Este arquivo vai junto em todo pacote (`/usr/share/doc/guia-do-exilado/LEIA.md`) e explica como cada formato se
comporta. Para gerar os pacotes: `cargo xtask pacotes` (`cargo xtask pacotes --help` lista os formatos).

| Formato | Para quem | Atualização |
| --- | --- | --- |
| `Guia_do_Exilado-<versão>-x86_64.AppImage` | Qualquer distribuição. É o equivalente ao "portátil" do Windows: um arquivo só, sem instalar nada | **Se atualiza sozinho, no lugar**: o app baixa a versão nova ao lado, confere tamanho e SHA-256, e troca o arquivo |
| `guia-do-exilado_<versão>_amd64.deb` | Debian, Ubuntu, Pop!_OS, Mint | O app **só avisa** que há versão nova; quem instala é o gerenciador de pacotes |
| `guia-do-exilado-<versão>-1.x86_64.rpm` | Fedora, openSUSE | Igual ao `.deb`: só avisa |
| `guia-do-exilado-<versão>-linux-x86_64.tar.gz` | Quem prefere descompactar e rodar | Só avisa |

## O que o app precisa do sistema

O binário só se liga à **glibc 2.35 ou mais nova** (Ubuntu 22.04, Debian 12, Fedora 36 em diante). O resto é aberto
em tempo de execução, e todo desktop Linux já tem: `libwayland-client` e `libxkbcommon` (obrigatórios), Vulkan ou EGL
(sem os dois o app desenha por software, mais devagar), e as bibliotecas do X11 numa sessão X11. Nada de GTK,
WebKit, Electron ou runtime extra — as fontes, os ícones e os dados vão dentro do binário.

## Atalhos e permissões

O app tem dois modos de atalho (Configurações → Atalhos):

- **Atalhos do sistema (recomendado no COSMIC):** você registra cada atalho no próprio desktop, chamando
  `guia-do-exilado --acao <id>`. O app não lê o teclado. O script `atalhos-cosmic.py` (em
  `/usr/share/guia-do-exilado/` nos pacotes, ou na pasta do `.tar.gz`) registra todos de uma vez: F6 a F10, e `Ctrl+D` e
  `Ctrl+Alt+D` para a checagem de preço, que no desktop valem fora do jogo também (o terminal deixa de receber o `Ctrl+D`;
  para tirar, `priceCheck= priceLocked=`). Com o AppImage, troque `guia-do-exilado` pelo caminho do arquivo `.AppImage`.
- **Leitura do teclado (evdev):** o app lê `/dev/input`, filtra na hora só as combinações configuradas, só com o
  Path of Exile 2 em foco, e nunca grava tecla nenhuma em arquivo. Exige que seu usuário possa ler `/dev/input`
  (grupo `input`).

Para mandar teclas ao jogo (copiar o item, colar a busca, as macros do chat) o app usa `/dev/uinput`. Na maioria das
distribuições com Steam ele já é gravável pelo usuário da sessão (a regra de udev do Steam). Os pacotes **não**
instalam regra de udev nem mudam permissão nenhuma do sistema: se o app avisar que não consegue, a correção é sua
(por exemplo, a regra `KERNEL=="uinput", TAG+="uaccess"`).

## O ícone no menu e no dock

O dock acha o ícone de uma janela pelo `.desktop` instalado com o nome dela (`guia-do-exilado.desktop`). O `.deb` e o
`.rpm` instalam esse arquivo e o ícone em todos os tamanhos; sem eles, o dock mostra um ícone genérico. Com o `.tar.gz`,
de dentro da pasta descompactada:

```bash
install -Dm644 guia-do-exilado.desktop ~/.local/share/applications/guia-do-exilado.desktop
install -Dm644 guia-do-exilado.png ~/.local/share/icons/hicolor/256x256/apps/guia-do-exilado.png
```

O `Exec=` do `.desktop` chama `guia-do-exilado`: se o executável não estiver no `PATH`, troque pelo caminho dele. Com o
AppImage, quem faz isso é um integrador (AppImageLauncher, Gear Lever). O ícone da bandeja vai dentro do binário e
aparece em qualquer formato.

## Onde ficam os dados

`~/.config/guia-do-exilado/` — o mesmo `config.json` do app em Electron. Desinstalar o pacote não apaga essa pasta.
