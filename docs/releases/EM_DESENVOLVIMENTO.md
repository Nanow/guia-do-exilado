# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.11](v0.9.11.md):

## PoB2 → Comparar: os valores do item que entra e do que sai

- Até a 0.9.11, o "Item testado" mostrava os modificadores só do item colado. O item que veio do jogo (pela tecla do
  comparador, pelo "Abrir na janela" do card ou pelo "Abrir em Comparar" do Buscar upgrade) aparecia só com o nome e a
  figura, e o item que sai da build também, numa linha embaixo que pedia rolagem.
- Agora a coluna do meio mostra os dois lado a lado, no mesmo desenho, como a dica do jogo: **Entra** (o item testado,
  com o texto copiado, no idioma do jogo) e **Sai · <slot>** (o que a build usa hoje naquele slot, com as linhas da
  build salva no PoB2: os implícitos, um fio e os explícitos, sem as marcas `{crafted}` e `{rune}` do PoB2). Trocar o
  slot em "Onde equipar" troca o lado Sai. Com o slot vazio na build, o lado Sai diz que nada sai.
- O desenho está no canvas "PoB2 — nova versão, com o espaço do Upgrader" (a prancheta de 10/12/2026 com os valores).
- Conferido em captura (`cargo run -p gde-ui --example pob_aba`), nos dois idiomas. **Não usado no jogo** nem com o
  PoB2 de verdade: falta ver um item copiado no jogo chegando com o texto inteiro e um único da build que o PoB2 grava
  com faixa (`+(60-80) to maximum Life`), que aparece com a faixa, como está no arquivo.

## PoB2 → Buscar upgrade: os filtros avançados abertos ficam à vista

- Com os filtros avançados abertos, o botão "Filtros avançados" fica aceso em cobre, e a coluna da direita ganha a
  borda de cobre (como durante a busca). Embaixo dos filtros, um aviso resume o que eles pedem: "Filtros avançados
  abertos ao lado: DPS 1,00 · EHP 0,50 · só o que a build consegue usar".
- Embaixo dos pesos, a dica do que eles são: vão de 0 a 1, de 0,05 em 0,05, e cada um é o peso daquele número na nota
  do anúncio.
- As páginas continuam no contador "− 3 +". O canvas trocou a fileira 1 a 5 por ele, a pedido do mantenedor.
- O desenho está no canvas "PoB2 — nova versão, com o espaço do Upgrader" (a prancheta dos filtros avançados).
  Conferido em captura, nos dois idiomas.

## Por dentro (para quem contribui): a compilação sem aviso do LuaJIT

- A cópia do `luajit-src` em `vendor/luajit-src` (a da 0.9.11, que faz o LuaJIT compilar em qualquer terminal do
  Windows) mostrava um aviso em toda compilação do zero: `use of deprecated method cc::Tool::env`. O `cc` 1.7 trocou
  esse método pelo `get_envs()`, e um pacote que entra por caminho, e não pelo crates.io, tem os avisos à mostra. A
  cópia passa a chamar o `get_envs()` e a pedir o `cc` 1.7 ou mais novo. As variáveis que o `msvcbuild.bat` recebe são
  as mesmas. O motivo está em `vendor/LEIA.md`.
- Nada muda no app.
