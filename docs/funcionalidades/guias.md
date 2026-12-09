# Aba Guias: como funciona e como criar um guia

> **Oculta desde 02/12/2026**, a pedido do mantenedor: a aba saiu do cabeçalho, mas o código, os dados e o arquivo do jogador
> continuam. Para voltar, devolver a aba ao `Tab::NAV` (`crates/gde-ui/src/app/mod.rs`), depois de Mapas. `GDE_TAB=guides` ainda a
> abre para captura.

Código da tela em `crates/gde-ui/src/screens/guides/` (`mod.rs` a biblioteca e o leitor, `blocks.rs` o desenho de cada bloco,
`workshop.rs` a oficina, `art.rs` as capas). Regras e leitura dos guias em `crates/gde-core/src/guides/`. Conteúdo em
`assets/data/guias/` (um par de arquivos JSON por guia); capas em `assets/guias/`. Tudo vai embutido no executável.

## Como a aba funciona

- **Biblioteca:** busca por nome e conteúdo (sem acento, todas as palavras precisam aparecer; os nomes do jogo valem nos dois
  idiomas, "Orb" ou "Orbe"), 5 categorias + Todos (Campanha, Endgame, Farm, Crafting, Economia), filtro de dificuldade (Iniciante,
  Intermediário, Avançado, com a explicação ao passar o mouse). Grade de 2 colunas; 1 quando a janela fica estreita.
- **Os seus guias:** os botões Favoritos (estrela), Ler mais tarde (marcador) e Histórico (os 20 últimos abertos, do mais
  recente), cada um com a contagem; no cartão, "Continuar" ou "Lido" no lugar de "Ler guia". Tudo fica no arquivo
  `guias.json` da pasta de dados (`~/.config/guia-do-exilado/`, ou a de `GDE_USER_DATA`), junto com o capítulo em que você
  parou. Não vai para a nuvem. O que o app 0.6.0 guardava no `localStorage` do Electron não vem para cá.
- **Leitor:** barra fixa com "Voltar aos guias" e a trilha "Categoria / Guia"; índice "Neste guia" à esquerda; capa, botões de
  favorito e de ler mais tarde, minutos de leitura e "Capítulo N de M"; capítulos com botões Anterior/Próximo. Capítulo novo
  começa do topo. Reabrir o guia volta ao capítulo em que você parou; chegar ao último marca o guia como lido.
- **Links** abrem no navegador padrão do sistema, e só os que estão nos guias, só `https`. O botão **Copiar** de uma busca põe o texto
  na área de transferência e mostra "Copiado"; se a cópia falha, aparece um aviso.
- **Não conferido:** a aba usada com a mão (só foi vista em captura, nos dois idiomas e em três tamanhos), os links abrindo no
  navegador e a cópia. As buscas dos guias ainda não foram coladas no jogo.

## Como criar um guia

1. Escrever `assets/data/guias/<id>.pt-BR.json`. O modelo é o `Guide` de `crates/gde-core/src/guides/mod.rs`; exemplos: os
   quatro guias de hoje (`craft-basico`, `regex-no-poe2`...).
   - `id`, `title`, `desc` (a frase do cartão), `readMin` (minutos de leitura; conte ~200 palavras por minuto).
   - `category`: `campanha | endgame | farm | crafting | economia`. `level`: `iniciante | intermediario | avancado`.
   - `cover` (opcional): caminho como `guias/<nome>.webp`, com o arquivo em `assets/guias/`. Sem capa, o cartão mostra um ícone.
   - `chapters`: cada um com `id`, `title`, `intro` (opcional) e `blocks`.
2. Escrever a **versão em inglês** em `<id>.en.json`: mesmo `id`, mesma categoria, dificuldade, minutos e capa, mesmos capítulos
   e blocos, mesmas buscas e links; só o texto muda (o teste `as_duas_versoes_tem_a_mesma_estrutura` confere). Citar os nomes das
   abas e botões **como estão no inglês do app** (`assets/i18n/en.lang` e os `assets/i18n/app/*.en.lang`).
3. Registrar o `id` na lista `GUIDE_FILES` de `crates/gde-core/src/guides/mod.rs` (a ordem da lista é a da biblioteca; o primeiro
   aparece primeiro).
4. **Imagens:** a capa e toda imagem de bloco `image` entram na lista `PICTURES` de `crates/gde-ui/src/screens/guides/art.rs`
   (o teste `toda_imagem_dos_guias_esta_embutida` quebra se faltar). No cartão e no alto do leitor, a capa aparece recortada
   numa faixa larga, tirada do meio da imagem; o bloco `image` mostra a imagem inteira.
5. **Nomes do jogo dentro do texto** vão marcados e saem no idioma do jogo, não no da interface:
   - `{name:Orb of Transmutation}`: nome oficial em inglês de moeda, base, único, área... Precisa existir em
     `assets/data/names-pt.json` (teste `todo_nome_marcado_existe_no_jogo`).
   - `{game:waystones}`: termo do jogo da tabela `GAME_WORDS` (`crates/gde-core/src/i18n.rs`).
   - `{mod:...}`: frase inteira de `assets/data/textos-do-jogo.tsv`.
   - Frase em português sem artigo antes do nome marcado ("a Orb" e "o Orbe" não podem depender do idioma do jogo).
   - Nos cartões de item (`flow`), os modificadores são a frase oficial em inglês, com os números; precisam ter molde em
     `assets/data/modificadores.tsv` (teste `todo_modificador_dos_guias_tem_molde`).
6. Blocos disponíveis (o tipo vai no campo `t`): `p` (texto; `**negrito**`), `callout` (`kind`: `good | bad | info | warn`),
   `table` (`head` e `rows`), `image` (`src`, `alt` e `caption`), `code` (busca copiável com botão Copiar: `label`, `pattern` e
   `note`; aceita várias linhas, ex.: bloco de filtro), `rarity`, `cur` (moedas, com ícone), `flow` (antes → moeda → depois),
   `tree` (a árvore de decisão do craft), `workshop` (a oficina), `links`, `layers` (o quadro de camadas), `bars` (gráfico de
   barras por base) e `stash` (o baú antes e depois de uma busca). Os três últimos são desenhados pelo app, nos dois idiomas.
7. Rodar os testes: `cargo test -p gde-core guides` e `cargo test -p gde-ui guides`. Eles conferem que os dois arquivos abrem e
   têm a mesma estrutura, que ids não se repetem, que os links são `https`, que as buscas de uma linha cabem nos 250 caracteres
   da barra do jogo, que nenhuma marca sobra na tela nos dois idiomas do jogo e que o português não usa gelo, raio, esquiva,
   feitiço nem "currency". As chaves de texto da tela (botões, filtros) têm o próprio teste nos dois idiomas
   (`todo_texto_da_tela_existe_nos_dois_idiomas`).
8. Conferir sem o jogo: `GDE_USER_DATA=<pasta> GDE_SNAPSHOT_DIR=<pasta> GDE_TAB=guides GDE_SECTION=<id> cargo run` abre o guia e
   salva um PNG (com `GDE_USER_DATA`, para o histórico não ir para a sua pasta de verdade). O exemplo
   `cargo run -p gde-ui --example guias -- <pasta>` desenha a biblioteca e capítulos escolhidos, nos dois idiomas e em três
   tamanhos; para incluir o guia novo, acrescentá-lo à lista `shots` de `crates/gde-ui/examples/guias.rs`. Com o app aberto
   (`cargo run`), conferir com a mão: busca por uma palavra do conteúdo, cada capítulo, botão Copiar.
9. Registrar o guia em [../releases/EM_DESENVOLVIMENTO.md](../releases/EM_DESENVOLVIMENTO.md).

## Como escrever (pedido do autor)

- Tom **amigável e natural**, curto e direto ao ponto. Abrir com uma situação do jogador, mostrar o benefício, dar exemplos
  e mostrar como fazer **dentro do Guia do Exilado**.
- **Não ensinar teoria nem sintaxe** (no guia de Regex, ninguém monta regex no dedo: só o que é, exemplos prontos e como o app faz).
- Evitar jargão ("padrão de texto", "itens que casam", "sintaxe própria"). Nomes do jogo seguem o idioma do jogo
  ([REGRAS.md](../REGRAS.md), seção 4).
- **Toda frase sobre o app tem de ser verdadeira**: conferir no código. Ex.: o F6 abre o menu rápido de regex e, com "Colar na
  busca do vendedor" ligado, a busca escolhida é colada sozinha (Ctrl+F, Ctrl+V); o vendedor já filtra sem Enter. No Linux, a
  tecla só chega ao app se estiver registrada no sistema ou no modo que lê o teclado (Configurações → Atalhos).
- Pesquisar em fontes públicas, citar as fontes no fim do guia (bloco `links`) e dizer a data da consulta. Texto e ilustrações próprios
  (sem copiar guias de terceiros). Regras de conteúdo que mudam a cada patch devem pedir conferência no jogo.
- Imagens: capa enviada pelo mantenedor (WebP). Desenho com texto vira bloco desenhado pelo app (`layers`, `bars`, `stash`), para sair
  nos dois idiomas: imagem com texto em português dentro não serve. Os ícones das moedas vêm do poe.ninja e ficam dentro do app
  (`assets/icons/`, pelo nome em inglês do `cur`); moeda sem ícone mostra um martelo no lugar.

## Guias existentes

| Guia | Categoria | Dificuldade | Arquivo |
| --- | --- | --- | --- |
| Defesas e resistências: como sobreviver melhor | Campanha | Iniciante | `defesas-resistencias` (3 camadas, no bloco `layers`: resistências, vida/escudo, armadura/esquiva/bloqueio; teto de 75% e dicas por ato da Maxroll de 18/09/2026, tabelas de defesa do PoE2DB; a **wiki do PoE2 bloqueou a leitura**, então a tabela exata de penalidades por ato não foi conferida; **buscas falta testar no jogo**; capa do autor) |
| Equipamentos na campanha: quando trocar de arma | Campanha | Iniciante | `equipamentos-campanha` (degraus de dano do arco, no bloco `bars`; onde gastar moedas e buscas por nome de base, e um capítulo de **filtros de loot** (blocos de exemplo copiáveis: formato das ações conferido na página oficial da GGG; pasta `Documentos\My Games\Path of Exile 2` e escolha do filtro segundo Boostmatch/NeverSink, a página da GGG não traz a pasta); números do PoE2DB em 30/11/2026; dano/seg é estimativa nossa; **buscas e blocos de filtro faltam testar no jogo**; capa do autor. A pasta citada é a do Windows: no Linux, pelo Proton, ela fica dentro do prefixo do jogo, e o guia ainda não diz isso) |
| Regex: o que é e como usar | Campanha | Iniciante | `regex-no-poe2` (5 capítulos, 3 min de leitura; o baú antes e depois no bloco `stash`; busca de exemplo conferida contra o gerador do app, **falta testar no jogo**) |
| Craft básico | Crafting | Iniciante | `craft-basico` (a partir das páginas do PoE2DB em 28/11/2026; com a árvore de decisão e a oficina; rever a cada patch) |

Observação: tabelas com mais de 2 colunas funcionam (a primeira coluna fica estreita) e as de 2 colunas ajustam a largura ao
tamanho do texto; ver `column_weights` em `crates/gde-core/src/guides/mod.rs`.
