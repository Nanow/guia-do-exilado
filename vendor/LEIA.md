# Pacotes corrigidos à mão

**`iced_exdevtools` 0.19.1** (MIT, <https://github.com/waycrate/exwlshelleventloop>) — dependência obrigatória
do `iced_layershell`, que desenha os overlays por cima do jogo. O pacote publicado não compila com o `winit-core`
0.31.0-beta.4: um `match` sem ramo `_` em `src/keymap.rs`. A cópia muda **só isso**: um ramo `_` e o comentário dele.

Entra pelo `[patch.crates-io]` do `Cargo.toml`. Quando sair uma versão consertada, apague esta pasta e o `[patch]`.

**`clipboard_wayland` 0.2.2** (Apache-2.0, <https://github.com/hecrj/window_clipboard>) — a área de transferência do
iced. O publicado cria uma ligação a cada janela que abre e a destrói a cada uma que fecha. Se o compositor oferece
algo (`data_offer`) nesse instante, a numeração de objetos da conexão fica com um buraco e a conexão **inteira** com o
Wayland cai: `not a valid new object id`, e o app junto. Como aqui a janela fecha e o app continua, isso acontecia de
verdade. Na cópia a ligação nasce com a primeira janela, é uma só para o processo e
só é desfeita na saída do app (`shutdown`).

Duas coisas que o primeiro campo de texto mostrou (01/12/2026):

- Uma versão anterior desta cópia criava a ligação no primeiro copiar ou colar, e **perdia esse primeiro uso em
  silêncio**: ela só funciona depois de ver o teclado entrar na janela. Por isso nasce com a primeira janela.
- Saindo com ela de pé, uma vez em cem o app terminava em **falha de segmentação**: a thread dela usava a conexão com o
  Wayland no instante em que ela fechava. O `App::leave` chama o `shutdown`, que espera a thread acabar.

**`luajit-src` 210.7.5+63c8f1a** (MIT, <https://github.com/mlua-rs/luajit-src-rs>; o LuaJIT dentro dele, MIT,
<https://luajit.org/>) — o código do LuaJIT que o `mlua` compila para o motor do PoB2. No Windows, o
`luajit2/src/msvcbuild.bat` roda os dois programas que ele mesmo acabou de compilar, `minilua` e `buildvm`, pelo nome
puro, contando que o `cmd` procure na pasta atual. Onde a variável `NoDefaultCurrentDirectoryInExePath` está ligada (o
terminal do Claude Code a liga, como proteção), ele não procura, e a compilação para em "'minilua' não é reconhecido".
A cópia muda **só duas coisas**:

- As dez chamadas do `.bat` ganham o `.\` na frente (`.\minilua`, `.\buildvm`), o que vale com ou sem a variável. O
  `.bat` continua em CRLF (o `.gitattributes` tira esta pasta da conversão de fim de linha).
- Em `src/lib.rs`, o `cl.env()` virou `cl.get_envs()`, e o `cc` pedido passou de `1.2` para `1.7` (no `Cargo.toml` e no
  `Cargo.toml.orig`). O `cc` 1.7 marcou o `Tool::env` como obsoleto, e como a cópia entra por caminho, e não pelo
  crates.io, o aviso aparecia em toda compilação do zero (`use of deprecated method cc::Tool::env`). O `env()` do `cc`
  só copia o que o `get_envs()` devolve: o `msvcbuild.bat` recebe as mesmas variáveis.

A versão publicada mais nova ainda é esta (10/12/2026), e o `msvcbuild.bat` do próprio LuaJIT, no ramo `v2.1`, chama do
mesmo jeito. Quando o `mlua` pedir outra versão do `luajit-src`, o `[patch]` deixa de valer (o `cargo` avisa) e a
compilação volta a falhar só onde a variável está ligada: copiar a versão nova para cá e repetir as duas trocas (a do
`cc`, só se a versão nova ainda chamar o `env()`).
