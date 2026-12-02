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
