# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.11](v0.9.11.md):

## Por dentro (para quem contribui): a compilação sem aviso do LuaJIT

- A cópia do `luajit-src` em `vendor/luajit-src` (a da 0.9.11, que faz o LuaJIT compilar em qualquer terminal do
  Windows) mostrava um aviso em toda compilação do zero: `use of deprecated method cc::Tool::env`. O `cc` 1.7 trocou
  esse método pelo `get_envs()`, e um pacote que entra por caminho, e não pelo crates.io, tem os avisos à mostra. A
  cópia passa a chamar o `get_envs()` e a pedir o `cc` 1.7 ou mais novo. As variáveis que o `msvcbuild.bat` recebe são
  as mesmas. O motivo está em `vendor/LEIA.md`.

Nada muda no app.
