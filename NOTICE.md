<!-- Porte em Rust: adaptado de guia-do-exilado/NOTICE.md em 02/12/2026. Vai junto em todo pacote
     (.deb, .rpm, AppImage, .tar.gz), em /usr/share/doc/guia-do-exilado/. -->

# Avisos de terceiros e créditos

## Exile-UI

O Guia do Exilado reimplementa, em Rust (e antes em Angular + Electron), ideias e funções do
[Exile-UI](https://github.com/Lailloken/Exile-UI) (Act-Tracker e search-strings).
Nenhum código AutoHotkey foi copiado. Os arquivos `assets/data/areas.json` e
`assets/data/gems.json` foram **derivados** dos dados do Exile-UI (comando
`areas-e-gemas` do `gde-importar`; antes, `scripts/import-exileui-data.mjs`), e os padrões de modificadores de mapa em
`assets/data/map-mods.json` foram derivados de `map-info 2.txt` (comando `mods-de-mapa`; antes,
`scripts/import-map-mods.mjs`). A lista de mapas e chefes de `assets/data/atlas-maps.json` também vem dos dados do
Exile-UI (os 17 mapas da 1.0 do jogo, da versão 1.67.1, em 13/12/2026); o chefe de 17 mapas que ele não traz e as 161
gemas da 1.0 que ele ainda não lista são do [PoE2DB](https://poe2db.tw/) (16/12/2026), e também os 9 mapas que a
1.0.0c do jogo ligou, com o chefe de cada um (21/12/2026), as 2 gemas de suporte da 1.0.1 e o chefe do Mausoleum
depois dela (26/12/2026). Por isso, o aviso de copyright e a licença
dele são reproduzidos abaixo:

```
MIT License

Copyright (c) 2022 Lailloken

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Exiled Exchange 2 e Awakened PoE Trade

A checagem de preço segue o modelo do
[Exiled Exchange 2](https://github.com/kvan7/Exiled-Exchange-2) (kvan7), fork do
[Awakened PoE Trade](https://github.com/SnosMe/awakened-poe-trade) (SnosMe). A implementação é própria
(em Rust, como antes em Angular/Electron); o comportamento de busca, os limites de taxa e os filtros foram estudados no código deles, ambos sob licença MIT:

```
MIT License

Copyright (c) 2020 Alexander Drozdov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED.
```

## Path of Building (PoE2) e o motor do comparador

O comparador com o PoB2 (a aba PoB2 e o card por cima do jogo; ver
[docs/funcionalidades/comparador.md](docs/funcionalidades/comparador.md)) roda o
[Path of Building Community (PoE2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) **que o jogador
instalou**: o Guia não traz nem baixa o PoB2. O arquivo `crates/gde-pob/src/lua/hospede.lua`, que faz o PoB2 rodar
sem janela, é uma cópia adaptada do `HeadlessWrapper.lua` dele, sob a licença MIT:

```
Path of Building Community

Copyright (c) 2016 David Gowor

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

A busca de upgrades no site de trade usa a conta do próprio PoB2: o `crates/gde-pob/src/lua/busca.lua` pilota o
`Classes/TradeQueryGenerator.lua` do PoB2 instalado, sem copiar código dele, e o `crates/gde-core/src/pob/trade.rs`
monta o texto do item a partir do anúncio do site como o PoB2 faz ao ler um item colado. Vêm da PR #2 do `upstream` (o
repositório de onde este fork saiu, MIT) três ideias, reescritas aqui sem copiar código: pôr o item copiado no slot só
durante a conta, buscar com os pesos do PoB2 e simular cada anúncio na build, e a busca sem login com os 12
modificadores de maior ganho num grupo de contagem.

Da versão 0.8 do `upstream` (MIT) vieram, também reescritas sem copiar código: a base do item Normal na checagem de
preço (com o "Exceptional"), o "Item Rompido" e o "Resta(m) N utilização(ões)" do cliente em português, a regex que
acompanha a busca de Mapas no site de trade, o modificador posto à mão no Craft, a coluna do preço que cresce com o valor,
a regra do cronômetro com personagem recriado (`timer-reset.ts`: o dono da run, os 20 min, os 10 min e a volta à
primeira área) e a busca nas Configurações (sem acento, com todas as palavras).

Da versão 0.8.2 do `upstream` (MIT) veio a **"Minha build"** (aba Builds, o card do Alt+B e o aviso de etapa nova): um
porte em Rust da função `follow` dele (TypeScript), com o código como especificação. Vêm de lá a divisão da build em
etapas pelo título dos conjuntos do PoB2 ("Level 15-28", "Ato 2", "59+"), a etapa do nível atual, o "pular" e o nível
escolhido pelo jogador, as gemas novas e as que saem, o formato do arquivo de cada build (`follow/<id>.json`, formato 1),
o código colado do PoB2 e os endereços "crus" dos sites de código. As builds de exemplo dos testes e os textos são
próprios; as teclas Q e E do card viraram clique.

Do **último commit sob a licença MIT** do `upstream` (`305b480`, de 26/12/2026; dali em diante o projeto de lá deixou de
ser MIT, e nada posterior foi trazido) vieram, em 28/12/2026, reescritas em Rust com o código de lá como especificação:
- **a busca de mapas**: a conferência de cada trecho contra os nomes das pedras-guia e as notas de preço, a busca em
  português e os filtros do site de trade (`crates/gde-core/src/maps/`), com os nomes das pedras-guia
  (`assets/data/waystone-nomes.tsv`), os trechos em português e os 17 modificadores abissais
  (`assets/data/map-mods.json`; lá, os textos em português vêm da lista do site de trade) e as pedras-guia dos testes
  (`crates/gde-core/tests/pedras-guia/`);
- **as tábuas**: a busca do baú e a do site (`mod-regex.ts`, `mod-search.ts` e `mod-trade.ts` de lá, em
  `crates/gde-core/src/regex_tools/tablets.rs`), os dados (`tablet.json` de lá, que os tira do PoE2DB, em
  `assets/data/tablets.json`), a lista dos modificadores que pesam no preço de cada base (`tablet-mods.ts`, em
  `crates/gde-core/src/price/tablet.rs`) e as tábuas dos testes (`crates/gde-core/tests/tabuas/`).

O arquivo de tábuas de lá é completado, pelo script dele, com dados do [poe.re](https://github.com/veiset/poe.re), que
é **AGPL-3.0**: o singular de nove linhas e a linha da raridade dos monstros da Expedition. **Nada disso foi usado.**
Esses dez pontos foram refeitos pela lista oficial de modificadores do site de trade da GGG (em inglês e em português,
pelo mesmo id) e, o lado e a faixa da linha que faltava, por anúncios do próprio site, em 28/12/2026. Os ids do site de
trade de cada linha vêm da mesma lista.

No Linux, o PoB2 que o Guia acha sozinho é o do [Rusty Path of Building](https://github.com/meehl/rusty-path-of-building)
(MIT), que roda o PoB2 fora do Windows e é o "Path of Building" do Flathub. Nenhum código dele foi copiado: o Guia só
sabe onde ele instala o PoB2 e onde guarda as builds.

O código Lua roda no [LuaJIT](https://luajit.org/), compilado dentro do binário pelo crate
[mlua](https://github.com/mlua-rs/mlua) (MIT, Copyright (c) 2020-2025 Aleksandr Orlenko). O aviso do LuaJIT:

```
LuaJIT -- a Just-In-Time Compiler for Lua. https://luajit.org/

Copyright (C) 2005-2026 Mike Pall. All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

[ LuaJIT includes code from Lua 5.1/5.2, which has this license statement: ]

Copyright (C) 1994-2012 Lua.org, PUC-Rio.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

[ LuaJIT includes code from dlmalloc, which has this license statement: ]

This is a version (aka dlmalloc) of malloc/free/realloc written by
Doug Lea and released to the public domain, as explained at
https://creativecommons.org/licenses/publicdomain
```

## Fontes de dados

- **[Path of Building (PoE2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2)**:
  dados de gemas usados pelo Exile-UI.
- **[poedb / poe2db](https://poe2db.tw/)**: dados de áreas e níveis usados pelo Exile-UI.
- Faixas de nível recomendadas por área: Exile-UI.
- **Simulador de Craft** (`assets/data/craft/`): modificadores, pesos, essências e bases de cada classe de item,
  gerados das páginas do [poe2db](https://poe2db.tw/) por `cargo run -p gde-importar -- craft`.
- **Preços** (checagem de preço, Economia e o gasto do Craft): o câmbio e os preços de referência vêm do
  [poe.ninja](https://poe.ninja/poe2), pedidos na hora, e os anúncios, do site de trade oficial da GGG (ver
  [docs/PRIVACIDADE.md](docs/PRIVACIDADE.md)).

## Nomes em português

`assets/data/names-pt.json` (classes, bases, itens únicos e áreas) foi gerado pelo `scripts/import-poe2db-names.mjs`
do app em Electron (hoje, o comando `nomes` do `gde-importar`) a partir das páginas em português do
[poe2db](https://poe2db.tw/pt/), que reproduzem os nomes do cliente oficial em pt-BR. Os das moedas e dos itens do câmbio
vêm também da lista do site de trade oficial da GGG, nas duas línguas (comando `nomes-do-cambio`, 16/12/2026).

## Ícones do jogo

Os ícones de minimapa e de itens que o app em Electron usava (waypoint, portal, checkpoint, NPC de missão,
entrada de área, arena, gemas, anel, runa, frascos...) são arte do **Path of Exile 2 © Grinding Gear Games**,
usados como referência visual nesta ferramenta de fã gratuita, como no Exile-UI (de onde foram copiados). O app em Rust
não os usa, e eles saíram do repositório com a pasta `public/` em 02/12/2026.
Os demais ícones (ouro, livro, pontos de passiva etc.) foram desenhados para este projeto.

Os ícones de moedas e materiais em `assets/icons/ninja/` (604 imagens: moedas, essências, presságios, runas,
núcleos d'alma, fragmentos...) e as três ligas em `assets/icons/misc/` também são arte do
**Path of Exile 2 © Grinding Gear Games**. Os de `ninja/` foram baixados das listas de preço do
[poe.ninja](https://poe.ninja/poe2) em 30/11/2026, pelo `import-icons.mjs` do app em Electron (hoje, o comando `icones`
do `gde-importar`, que em 13/12/2026 trouxe 25, de itens da 1.0 do jogo, e em 14/12/2026 mais 3), e vão embutidos no
programa para as abas Economia e Guias aparecerem sem pedir imagem à internet.

As figuras das bases de equipamento em `assets/icons/bases/` (568 imagens, as das 55 classes da bancada de Craft)
também são arte do **Path of Exile 2 © Grinding Gear Games**, baixadas do CDN do [PoE2DB](https://poe2db.tw/) — 172
pelo `import-poe2db-craft.mjs` do app em Electron (30/11/2026), 263 em 02/12/2026, para as classes novas, 116 em
11/12/2026, para as bases e as classes da 1.0 do jogo, 7 em 14/12/2026, para as bases novas dos três escudos, e
8 em 02/01/2027, as dos jewels — e vão embutidas no programa para o cartão do item da bancada.

As figuras dos itens em `assets/icons/poe2db/` (1.542 imagens, 196 delas da 1.0 do jogo, 65 de 11/12/2026, 128 de 14/12/2026 e 3 de 16/12/2026: únicos, gemas, frascos, charms, jewels, waystones, tablets,
relíquias, as armas fora da bancada de Craft e as moedas que o poe.ninja não lista) também são arte do
**Path of Exile 2 © Grinding Gear Games**, baixadas do CDN do [PoE2DB](https://poe2db.tw/) em 04/12/2026 pelo comando
`figuras` do `gde-importar`, que usa a lista de itens do site de trade para saber o que buscar. Vão embutidas no programa
para a janela de preço mostrar a figura do item sem pedir imagem à internet.

## Arte das ascendências (aba Builds)

As ilustrações das ascendências (Deadeye, Gemling Legionnaire, Tactician, Martial Artist, Disciple of Varashta, Lich, Abyssal Lich e Oracle)
são arte oficial do **Path of Exile 2 © Grinding Gear Games** (as "BaseClassIllustrations" das ascendências, baixadas do CDN do PoE2DB em
30/11/2026), usadas nesta ferramenta de fã gratuita e sem fins comerciais.

## Missões e recompensas

`assets/data/quests.json` (missões e recompensas oficiais) foi gerado pelo comando `missoes` do `gde-importar`
(antes, `scripts/import-poe2db-quests.mjs`) a partir da página Quest do
[poe2db](https://poe2db.tw/us/Quest). 

## Guia da campanha

`assets/data/guide.json` foi **escrito do zero** para este projeto. Nos Atos 5 e 6 (a 1.0 do jogo), a ordem das áreas,
os pontos opcionais e o que cada um dá foram conferidos, em 13/12/2026, com a rota que o Exile-UI 1.67.1 traz e com
as páginas do [poe2db](https://poe2db.tw/); o texto, nos dois idiomas, é próprio, e nenhuma frase da rota foi copiada
nem traduzida. Nos Atos 1 a 4, o guia padrão
do Exile-UI não foi usado: o README dele informa que o guia deriva do
[exile-leveling](https://github.com/HeartofPhos/exile-leveling), e há indicação de
que a versão de PoE2 deriva do guia de u/xebtria. Contribuições ao guia precisam ser
autorais, ou ter permissão explícita do autor original.

## Fontes tipográficas

- [Cinzel](https://fonts.google.com/specimen/Cinzel) e
  [EB Garamond](https://fonts.google.com/specimen/EB+Garamond), sob a SIL Open Font
  License 1.1, embutidas no binário (`assets/fontes/`).

## Marca

Path of Exile é marca registrada da Grinding Gear Games. Este projeto não é
afiliado, endossado nem patrocinado pela Grinding Gear Games. Os nomes de áreas
aparecem em inglês, como no cliente do jogo, apenas para fins de referência.


`assets/data/augments.json` (runas, núcleos d'alma e ídolos por tipo de equipamento) deriva dos dados do Exiled Exchange 2 (MIT, © 2020 Alexander Drozdov, kvan7), via o comando `augments` do `gde-importar` (antes, `scripts/import-ee2-augments.mjs`). Desde 14/12/2026 são os da versão 1.0.101 dele (13/12/2026), com as runas da 1.0 do jogo; desde 01/01/2027, os do commit `5b794ed` (31/12/2026).

`assets/data/textos-do-trade.tsv` (as frases do jogo que o site de trade guarda de outro jeito, em inglês e em português) deriva dos mesmos dados (`stats.ndjson`, MIT, © 2020 Alexander Drozdov, kvan7, commit `5b794ed`), via o comando `textos-do-trade` do `gde-importar`, comparados com as listas públicas do site de trade. Os ids dos modificadores foram conferidos com os dados do [PoB2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2); nenhum dado dele foi copiado nesta tabela.


## Bibliotecas em Rust

O binário é montado com crates de código aberto sob licenças permissivas (MIT, Apache-2.0, BSD, Zlib, ISC,
Unicode-3.0), entre elas o [iced](https://github.com/iced-rs/iced) (MIT) para a interface e o
[iced_layershell](https://github.com/waycrate/exwlshelleventloop) (MIT) para os overlays, e o
[mlua](https://github.com/mlua-rs/mlua) (MIT) com o LuaJIT (MIT) para o motor do PoB2. A lista completa, com a
licença de cada uma, sai de `cargo metadata` sobre o `Cargo.lock` do projeto. Nenhuma dependência GPL entra no binário
(o `cosmic-protocols`, GPL-3.0, ficou de fora de propósito).
