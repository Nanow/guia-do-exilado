# Minha build (aba própria) e o card no jogo

Desde 10/12/2026 (ramo `minha-build`). Porte em Rust da função `follow` do `upstream` 0.8.2 (zahduk/guia-do-exilado,
MIT), com o código dele como especificação e a tela dele (aberta lado a lado) como modelo, desenhada com os tokens do
Guia: o crédito está no [NOTICE.md](../../NOTICE.md). Plano e decisões: [PLANO_FUNCOES_UPSTREAM.md](../PLANO_FUNCOES_UPSTREAM.md),
itens B1 a B3. **Nada foi usado dentro do jogo**: o que falta conferir está em
[TESTES_PENDENTES.md](../TESTES_PENDENTES.md), seção 10.

## O que o jogador vê

**Minha build** é uma aba do cabeçalho, logo depois de Mapas. Até 18/12/2026 vinha logo antes de **Builds** (como no
`upstream`), o catálogo de builds de criadores ([builds.md](builds.md)), com o **Seguir**; desde então a aba Builds está
**oculta** de novo, e a Minha build não leva a ela (`Scene::catalog` em `screens/mine/`: com a aba de volta ao
cabeçalho, o botão e o texto voltam sozinhos).

**Sem build seguida**, a aba mostra o convite e, ao lado, o **Como seguir uma build** (cinco passos):

- **Cole o código do Path of Building ou o link da build:** o código do PoB2 (o "Export" dele), o XML inteiro ou um
  link de pobb.in, poe.ninja (`/pob/`), poe2db, pastebin, rentry ou do **Maxroll** (o código do PoB2 de lá, um planner
  `maxroll.gg/poe2/planner/<id>` ou um guia `maxroll.gg/poe2/build-guides/...`). **Seguir** (ou Enter) importa o que está
  no campo; **Colar** lê a área de transferência uma vez e importa. As pílulas "Funciona com" mostram os sites. O link é
  buscado uma vez, no clique (ver "Rede").
- **Ainda não tem uma build? Escolher na aba Builds** leva ao catálogo. Só aparece com a aba Builds no cabeçalho (oculta
  desde 18/12/2026); sem ela, o primeiro passo do "Como seguir" também deixa de citar o "Seguir" da aba Builds.
- **Das suas builds no PoB2:** as builds da pasta do PoB2 (a mesma lista da aba PoB2), com filtro quando passam de oito.
  Um clique segue a build. Sem PoB2 achado, um link leva às Configurações › PoB2.
- **Outras builds guardadas:** com **Seguir** e **Apagar**. O Guia guarda as cinco mais novas.

**Com build seguida:**

- **O cabeçalho:** a arte (a imagem de uma build do catálogo da mesma ascendência, senão da mesma classe; sem nenhuma,
  o ícone da rota), inteira dentro da moldura, a classe e a ascendência, o nome, **Seu nível**, **Etapa atual**,
  **Próxima etapa no nível**, de onde veio e quando foi importada, o link da página de onde veio (só o que a própria build
  guarda, só `https`) e os botões **Atualizar** (só na build do Maxroll; ver abaixo), **Trocar de build** (abre o campo,
  as builds do PoB2 e as guardadas) e **Parar de seguir** (pede um segundo clique: "Clique de novo para parar"). Embaixo
  dos botões, o **card no jogo** numa linha: a tecla (`Alt+B`), **Mostrar o card** (abre o card sem o jogo, para ver como
  fica e arrastá-lo antes de jogar) e **Ajustes** (Configurações › PoB2). Card desligado ou sem tecla: a linha diz.
- **Os blocos das etapas**, em grade (quantos cabem na largura, de 180 em diante), **todos da mesma altura**: uma por
  conjunto de gemas do PoB2 (ou por passo do planner do Maxroll, com o passo primeiro e o perfil em letra menor no que
  sobra), na ordem dela. Cada um tem três linhas que não quebram: o título (cortado com "…" se não couber) e a marca
  **você** na etapa do nível; o nível em que começa (ou **nível** com um campo pequeno, quando a build não diz o nível ou
  o jogador escolheu um; vazio volta ao da build, Enter grava) e o **Pular** (a última etapa seguida não pode ser pulada; a
  pulada fica apagada e diz "Pulada"); e o resumo em contadores com símbolo: na primeira, o total de habilidades e de
  reforços; depois, o que entra (`+1`, `+5`) e quantas gemas saem, ou "nada muda". A legenda dos símbolos fica uma vez só,
  acima dos blocos. A etapa atual tem a borda e o degradê cobre; a escolhida, a borda clara.
- **A etapa escolhida** (a do nível, até o jogador clicar noutro bloco): o nome dela uma vez só, grande, com o que ela
  tem ("10 habilidades · 31 reforços · 13 itens · 138 pontos de habilidade passiva"), e embaixo duas colunas (uma, na
  janela estreita):
  - **Gemas**, com quantos grupos e **Abrir todos / Fechar todos**: os grupos em grade, **cada um fechado na gema
    principal** (a figura, o nome na cor do atributo, **NOVA**, quantos reforços e a seta); o clique abre os reforços.
    Abertos ou fechados valem só enquanto o app está aberto (não vão para a config); build nova volta tudo fechado.
    Depois, o "Grupo desligado pelo autor", as gemas que **saem** e as **Notas do autor** da etapa.
  - **Equipamento**, com "N itens trocam": o boneco no arranjo do inventário do jogo (arma e mão secundária dos lados,
    elmo, peitoral e cinto no meio, anéis dos lados do peitoral, amuleto ao lado do elmo, luvas e botas embaixo), **cada
    item pela figura** (a do único pelo nome, senão a da base, como na aba PoB2), com a borda na cor da raridade; sem
    figura, o símbolo do lugar e o começo do nome. O encaixe vazio mostra o nome do lugar. Embaixo, **Frascos · Patuás**
    numa fileira de cinco (com os vazios). O item que troca nesta etapa tem a borda cobre. O clique num item mostra o que
    ele tem (a figura, o nome na cor da raridade, o lugar, a raridade e a base, implícitos em azul, explícitos, ou "O autor
    não colocou os atributos deste item").
  - **Pontos de habilidade passiva**, no lugar da árvore desenhada do `upstream` (que fica para depois, pedido do
    mantenedor de 10/12/2026): quantos pontos a mais nesta etapa e o total.
- **Sobre a build:** as notas da build, na largura toda.
- **No fim, o Como seguir uma build** numa faixa (os cinco passos lado a lado) e o link **Seguir outra build** (abre o
  "Trocar de build").
- **A faixa do resultado**, no alto: buscando, importada, atualizada, nada mudou, ou o erro (com o × para fechar).

**Atualizar (só a build do Maxroll):** busca o planner de novo e troca as etapas, guardando o nível escolhido e o "pular"
de cada etapa (pela mesma etapa ou pelo mesmo título). Se nada mudou, diz. Um clique a cada 10 segundos. A build do PoB2
não precisa: ela acompanha o arquivo sozinha (relida ao abrir a aba e o card); a colada por código não muda nunca.

**Na aba Builds:** o cartão e a página da build ganham **Seguir** quando o guia dela é um que o Guia sabe ler (hoje, no
catálogo, só o guia do Maxroll da Grim Pillars; os do Mobalytics não). O clique leva à Minha build e importa; a build
já seguida diz **Seguindo** e só leva à aba. Na página das outras, uma linha explica como seguir colando o código do PoB2.

**No jogo** (só com o jogo ou o Guia na frente):

- **O card** (`Alt+B`, abre e fecha), no desenho do canvas "Overlays da build — card e aviso" (10/12/2026): a etapa do
  nível atual com o **você** ao lado do nome, a posição ("Etapa 2 de 3") e os níveis; a barra de progresso dentro da
  etapa, com o seu nível de um lado e onde a próxima etapa começa do outro. Os **grupos de gemas abrem e fecham** como
  na aba: fechados, a habilidade e a figura dos suportes; abre sozinho o grupo que muda na etapa, e há **Abrir todos /
  Fechar todos** (vale enquanto o card estiver aberto; nada vai para a config). As gemas que saem numa linha própria; os
  pontos numa linha só; os **itens pela figura**, com a ficha dos atributos ao passar o mouse; as **notas fechadas** na
  primeira linha (abertas, rolam numa caixa baixa; a escolha vale enquanto o app estiver aberto); e o que vem na próxima
  etapa. As **setas** trocam de etapa por clique; **Voltar ao meu nível (etapa)** volta à etapa do nível. O clique no
  nome de uma gema copia o nome (para colar na busca do vendedor). O nome comprido da build termina em "…". O card se
  arrasta pelo **cabeçalho inteiro** (menos o X), como uma janela pela barra de título, e o lugar fica guardado no
  `widgets.json` (chave `build`). Até 10/12/2026 era por uma alça à esquerda, e no Windows o arrasto parava assim que o
  mouse saía do card (lá só a janela da frente, o jogo, pode prender o mouse): agora, no Windows, o motor dos overlays
  pergunta ao sistema onde o mouse está e se o botão continua apertado, e o card vai junto até soltar. **Mais alto que a
  tela** (tudo aberto), o card para na altura da tela e o que passa **rola por dentro**, com a roda, embaixo do
  cabeçalho, que fica sempre à vista; a rolagem recebe o mouse só quando há o que rolar. Até 10/12/2026 a janela parava
  na altura da tela e o excesso era cortado em cima, com o cabeçalho junto.
- **O aviso de etapa nova:** quando o nível lido do `Client.txt` entra numa etapa nova, um aviso aparece no alto e no
  centro da tela por 8 segundos, com até 4 grupos que mudam (a habilidade, o **NOVA** como no card, e a figura e o nome dos
  suportes que entram), "e mais N grupos mudam" quando há mais, as gemas que saem numa linha própria e os pontos. O título
  esfria da brasa uma vez (movimento só por `motion`, um acontecimento). O primeiro nível lido na sessão não avisa.

**Configurações › PoB2**, grupo "Minha build": **Card da build no jogo** (desligado, nem card nem aviso, e o `Alt+B` sai
do ar), **Aviso de etapa nova** e a tecla, que só fica registrada com uma build seguida e a função ligada (quem não usa
a função não perde o `Alt+B`). O "Voltar" das Configurações volta à Minha build.

## Maxroll

O planner do Maxroll (`planners.maxroll.gg/profiles/poe2/<id>`) é um JSON com perfis (por exemplo "Plants Leveling",
"Totem Respec", "Endgame"), e cada perfil tem passos de gemas, variantes de árvore e de equipamento e notas. Vira uma
etapa por perfil e passo ("Perfil: Passo"), com o nível do passo (o primeiro passo usa o nível mínimo do perfil), as
gemas, os itens com nome, os nós da árvore e as notas do perfil na primeira etapa dele. Os nomes das gemas vêm do
`Data/Gems.lua` do PoB2 instalado (só leitura, no clique); sem PoB2, o nome sai do próprio id ("Grim Pillars" de
`SkillGemGrimPillars`). A classe vem do campo `ascendancy` ("Druid1" vira Druid); a ascendência não, porque o número do
Maxroll não foi conferido com o nome. De um guia (`build-guides`), o Guia lê a página uma vez para achar o planner
(`data-poe2-profile`). Conferido em 10/12/2026 com a Grim Pillars do catálogo: 9 etapas, níveis 1 a 97.

## Onde está no código

| O quê | Onde |
| --- | --- |
| Ler a build inteira do PoB2 (conjuntos de gemas, árvores, itens, notas) | `crates/gde-core/src/pob/build_data.rs` |
| As etapas (títulos, níveis, atos, pular, etapa atual, diferença entre etapas) | `crates/gde-core/src/follow/stage.rs` |
| O código colado (base64 de URL com zlib), os links aceitos, o planner do Maxroll e os endereços "crus" | `crates/gde-core/src/follow/import.rs` |
| O planner do Maxroll virando etapas, e os nomes das gemas do `Gems.lua` | `crates/gde-core/src/follow/maxroll.rs` |
| As contas da aba: blocos, resumo, cabeçalho, a etapa escolhida, o que é novo | `crates/gde-core/src/follow/page.rs` |
| A build guardada (formato 1 do `upstream`), quais apagar e o ajuste que passa para a build atualizada (`carry_over`) | `crates/gde-core/src/follow/store.rs` e `mod.rs` |
| O card e o aviso prontos para desenhar, e os comandos do card | `crates/gde-core/src/follow/card.rs` |
| A pasta `follow/` em disco; o `Data/Gems.lua` do PoB2 (`read_gem_table`) | `crates/gde-platform/src/follow_store.rs`, `pob_paths.rs` |
| O pedido ao site de código e ao Maxroll | `crates/gde-net/src/pob_code.rs` |
| O estado do lado da interface (etapa vista, aviso, figuras das gemas, importar e atualizar o planner) | `crates/gde-ui/src/follow_desk.rs` |
| A aba | `crates/gde-ui/src/screens/mine/mod.rs` (estado, cabeçalho, importar) e `parts.rs` (blocos, gemas, boneco, como seguir, card) |
| O "Seguir" do catálogo e a arte da ascendência (`art_for`) | `crates/gde-ui/src/screens/builds/mod.rs` |
| Os pedidos da aba na raiz (importar, Maxroll, atualizar, seguir, apagar, nível, pular) | `crates/gde-ui/src/app/my_build.rs` |
| O desenho do card e do aviso por cima do jogo | `crates/gde-ui/src/overlays/widget_build.rs` |
| O atalho, o nível e o envio aos overlays | `app/game.rs` (`follow_key`, `apply_log`), `app/overlay_sync.rs`, `tools_desk.rs` (`BuildParts`) |
| Os textos | `assets/i18n/app/build.pt-BR.lang` e `build.en.lang` |

## Decisões (10/12/2026, tomadas na migração, à espera do mantenedor)

- **Aba própria, como no `upstream`:** "Minha build" no cabeçalho, logo antes de Builds (nove abas). A primeira versão
  do porte usava uma subaba dentro de Builds; a comparação com o app do `upstream` aberto pediu a troca.
- **Sites aceitos por link:** os de código do PoB2 (pobb.in, poe.ninja `/pob/`, poe2db, pastebin, rentry, maxroll) e o
  planner do Maxroll (`planners.maxroll.gg`), numa lista fechada própria (`gde_net::pob_code::ALLOWED_HOSTS`). Ficam de
  fora o **Mobalytics** (o pedido dá 403 da proteção contra robôs, conferido em 10/12/2026; o `upstream` abre um
  navegador escondido para passar por ela) e a build do **personagem no poe.ninja** (pelo mesmo motivo). Para voltar ao
  "sem rede" do plano, basta esvaziar a lista: colar o código continua funcionando.
- **Maxroll só no clique:** os termos do Maxroll não aceitam coleta automática; o Guia busca a página e o planner só
  quando o jogador clica em Seguir ou Atualizar, e o Atualizar espera 10 s entre um clique e outro.
- **Resumo com os nomes do jogo encurtados:** "habilidades" e "reforços" (de "Gemas de Habilidade" e "Gemas de Reforço",
  `names-pt.json`), no idioma do jogo, marcados como termos do jogo; o `upstream` diz "skills" e "suportes".
- **Uma build só:** seguir uma build da pasta do PoB2 também a escolhe no comparador (`pob.buildPath`), como no `upstream`.
  A build colada não mexe no comparador (ele precisa do arquivo).
- **Q e E viraram clique** nas setas do card (no `upstream` a tecla chegava também ao jogo: duas ações por tecla).
- **O arquivo do PoB2 é lido de novo** ao abrir a aba Minha build e ao abrir o card, se a data dele mudou (o `upstream`
  vigia o arquivo o tempo todo). O nível escolhido e as etapas puladas ficam.
- **A config** é a do `upstream` (`follow.enabled`, `follow.activeId`, `follow.notify`, gravada só quando sai do padrão);
  a posição do card fica no `widgets.json`, como a dos outros widgets. O `hotkeys.followBuild` (padrão `Alt+B`) também só
  é gravado quando muda, para o `config.json` da 0.6.0 não ganhar chave sem o jogador mexer.
- **Nomes das gemas em inglês** nos dois idiomas: os dados do app não têm o nome das gemas em português.
- **Slot de arma** fica como o PoB2 escreve ("Weapon 1"), como no comparador: o nome em português não foi conferido.

## Rede

Um clique em **Seguir** com um link de site de código = **um** `GET https` ao endereço "cru" do site (por exemplo
`pobb.in/<id>/raw`). Com um planner do Maxroll, **um** `GET` ao JSON dele em `planners.maxroll.gg`; com um guia do
Maxroll, **dois** (a página do guia, para achar o planner, e o planner). O **Atualizar** repete o mesmo. Sempre sem
cookie e sem login, com o mesmo `User-Agent` do resto do app, até 5 MB, 20 s e no máximo três redirecionamentos, só
dentro do mesmo site. O que volta só é aceito se for código ou XML do PoB2, ou um planner que vire etapas. Detalhes
em [PRIVACIDADE.md](../PRIVACIDADE.md) e [SEGURANCA.md](../SEGURANCA.md).

## Capturas

`cargo run -p gde-ui --example guias -- <pasta>` desenha, com `GDE_SHOT=minha`, a aba vazia, com a build de exemplo
(`crates/gde-ui/examples/dados/build-exemplo.xml`, própria), com um item aberto, com os grupos de gemas abertos e com o "Trocar de build"; com
`GDE_SHOT=build`, o catálogo e as páginas de build (com e sem o Seguir). `cargo run -p gde-ui --example ferramentas --
<pasta>` desenha o card (`widget-build-*.png`) e o aviso (`widget-notice-*.png`), nos dois idiomas.

## Ficou para depois

- **A árvore de passivas desenhada** na aba (o `upstream` mostra a árvore da etapa; aqui, só os pontos), **B4, a árvore
  por cima do jogo** (`Alt+T`) e **A8, as gemas da build com a omnikey**: ver o plano.
- O Mobalytics e o personagem do poe.ninja (ver as decisões).
- A ascendência das builds do Maxroll (o planner diz "Druid1"; o nome que o número quer dizer não foi conferido).
- Vigiar o arquivo do PoB2 o tempo todo (hoje, só ao abrir a aba ou o card).
