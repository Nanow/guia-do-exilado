# Minha build (as Etapas, com o PoB2 dentro) e o card no jogo

Desde 10/12/2026 (ramo `minha-build`). Porte em Rust da função `follow` do `upstream` 0.8.2 (zahduk/guia-do-exilado,
MIT), com o código dele como especificação e a tela dele (aberta lado a lado) como modelo, desenhada com os tokens do
Guia: o crédito está no [NOTICE.md](../../NOTICE.md). Plano e decisões: [PLANO_FUNCOES_UPSTREAM.md](../PLANO_FUNCOES_UPSTREAM.md),
itens B1 a B3. **Nada foi usado dentro do jogo**: o que falta conferir está em
[TESTES_PENDENTES.md](../TESTES_PENDENTES.md), seção 10.

## O que o jogador vê

**Minha build** é uma aba do cabeçalho, logo depois de Mapas. Desde 18/12/2026 (o canvas "Minha build com o PoB2 dentro")
ela tem **três subabas**: **Etapas**, que é este documento, e, depois do rótulo **PoB2**, o **Comparar** e a **Buscar
upgrade** ([comparador.md](comparador.md)), que até então eram a aba PoB2. Em cima das três, a mesma moldura
(`screens/mine/frame.rs`):

- **A linha das subabas**, com o **Ajustes** (Configurações › PoB2) na ponta. O **ponto** no Comparar diz que um item
  chegou pela tecla do jogo e ainda não foi visto; abrir a subaba o apaga.
- **A faixa da build:** a arte (a imagem de uma build do catálogo da mesma ascendência, senão da mesma classe; sem
  nenhuma, o ícone da rota), a classe e a ascendência, o nome, de onde ela veio (a do PoB2, com a hora em que foi salva),
  o **Atualizar** (só na build do Maxroll; ver abaixo) e o **Trocar de build**. À direita, nas Etapas, **Seu nível**,
  **Etapa atual**, **Próxima etapa** e, se couber, a barra do caminho até ela ("faltam 4 níveis"); nas do PoB2, a
  **Habilidade principal** e os números da build.
- **O Trocar de build** é um só, e vale para as três subabas e para o card no jogo. Abre por cima da tela com o campo do
  código ou do link, as builds da pasta do PoB2 (a mais recente primeiro, com filtro quando passam de oito e a marca
  **seguindo**), as **outras builds guardadas** (com **Seguir** e **Apagar**; o Guia guarda as cinco mais novas), a pasta
  do PoB2 com **Usar outra pasta**, e **Parar de seguir**, que pede um segundo clique. Um clique fora fecha.
- **A linha do resultado**, quando há: buscando, importada, atualizada, nada mudou, ou o erro (com o × para fechar).

**Uma build só.** A build seguida é a das contas do PoB2:

| A build seguida veio | As contas do PoB2 usam |
| --- | --- |
| da pasta do PoB2 | o arquivo dela, que o Guia relê quando muda |
| do código ou de um link de código | o XML que veio no código, guardado pelo Guia em `follow/<id>.xml` |
| do planner do Maxroll | nenhuma: o Comparar e a Buscar upgrade explicam e pedem **uma build do PoB2 para as contas**. A faixa passa a mostrar "Contas com <build>" e o **Trocar** dela. As etapas continuam com o planner |

A colada antes de 18/12/2026 não tem o XML guardado, e cai no caso do planner até ser colada de novo.

**Sem build seguida**, a aba mostra o convite e, ao lado, o que cada subaba faz:

- **Das suas builds no PoB2**, primeiro, porque são as que liberam as três subabas. Sem o PoB2, a caixa diz o que fica de
  fora, com **Onde está o PoB2** (Configurações › PoB2) e **Baixar o PoB2**; com ele e sem build salva, diz como salvar.
- **Ou cole o código do Path of Building ou o link da build:** o código do PoB2 (o "Export" dele), o XML inteiro ou um
  link de pobb.in, poe.ninja (`/pob/`), poe2db, pastebin, rentry ou do **Maxroll** (o código do PoB2 de lá, um planner
  `maxroll.gg/poe2/planner/<id>` ou um guia `maxroll.gg/poe2/build-guides/...`). **Seguir** (ou Enter) importa o que está
  no campo; **Colar** lê a área de transferência uma vez e importa. O link é buscado uma vez, no clique (ver "Rede").
- **Outras builds guardadas.**
- **Ainda não tem uma build? Escolher na aba Builds** leva ao catálogo. Só aparece com a aba Builds no cabeçalho (oculta
  desde 18/12/2026, `Scene::catalog`).

O Comparar e a Buscar upgrade ficam apagados até haver uma build seguida. A exceção é o item que chega do jogo (o card ou
o popup) sem build seguida: a subaba abre com a build que o comparador usaria, a faixa diz "Nenhuma build seguida" e
oferece **Seguir esta build**.

**As Etapas**, com a build seguida:

- **A barra da etapa**, uma linha só: **‹ ›** andam pelas etapas seguidas (as puladas ficam de fora), o nome com a posição
  e o nível em que ela começa, a marca **você** na etapa do nível (ou **Voltar à minha etapa**, noutra), o que entra e o
  que sai em contadores com símbolo, o **Pular** e, na ponta, o **card no jogo**: a tecla (`Alt+B`) e **Mostrar o card**
  (abre o card sem o jogo, para ver como fica e arrastá-lo antes de jogar). Build de **uma etapa só** (muitas builds do
  PoB2 têm um conjunto de gemas) não tem setas, lista nem Pular: a barra diz "uma só: a build inteira".
- **A lista das etapas**, no clique do nome: uma linha por conjunto de gemas do PoB2 (ou por passo do planner do Maxroll),
  na ordem da build, com os contadores, o nível (ou um campo pequeno, quando a build não diz o nível ou o jogador escolheu
  um; vazio volta ao da build, Enter grava) e o **Pular** (a última etapa seguida não pode ser pulada; a pulada fica
  apagada e diz "Pulada").
- **O painel das gemas**, com três vistas: **Gemas** (os grupos em grade, cada um fechado na gema principal: a figura, o
  nome na cor do atributo, **NOVA**, quantos reforços e a seta; o clique abre os reforços, e **Abrir todos / Fechar todos**
  vale para a etapa; depois, as gemas que **saem**), **Notas do autor** (só quando a etapa tem) e **Sobre a build** (de
  onde veio, o link da página, só o que a própria build guarda e só `https`, e as notas da build inteira). Grupos abertos
  valem só enquanto o app está aberto; build nova volta tudo fechado.
- **O painel do equipamento**, com "N trocam": o boneco no arranjo do inventário do jogo, **cada item pela figura** (a do
  único pelo nome, senão a da base), com a borda na cor da raridade e o ponto cobre no que troca na etapa; os frascos e
  patuás numa fileira; os **pontos de habilidade passiva** da etapa, no lugar da árvore desenhada do `upstream` (que fica
  para depois, pedido do mantenedor de 10/12/2026). O painel já abre com um item (o primeiro que troca), e o clique num
  slot mostra o dele: a figura, o nome, a raridade e a base, os implícitos e os explícitos, ou "O autor não colocou os
  atributos deste item".
- No pé do equipamento, o que leva às contas com o slot já escolhido: **Buscar upgrade para <slot>** e **Testar outro item
  aqui**, que abre o Comparar com o slot à espera do próximo item. Frascos e patuás ficam fora das contas do PoB2. A volta
  é o **Ver <slot> em Etapas**, no veredito.
- Na janela estreita (menos de 1000 de largura de desenho), um painel fica embaixo do outro e a página rola.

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
| A aba | `crates/gde-ui/src/screens/mine/`: `mod.rs` (estado, mensagens e a montagem), `frame.rs` (as subabas, a faixa, o Trocar de build, o convite e o painel das contas) e `parts.rs` (a barra e a lista das etapas, as gemas, o boneco) |
| Qual build vale nas contas (`Basis`) | `crates/gde-ui/src/screens/pob/compare.rs`, ligada à seguida pelo `sync_basis` de `app/my_build.rs` |
| O "Seguir" do catálogo e a arte da ascendência (`art_for`) | `crates/gde-ui/src/screens/builds/mod.rs` |
| Os pedidos da aba na raiz (importar, Maxroll, atualizar, seguir, apagar, nível, pular) | `crates/gde-ui/src/app/my_build.rs` |
| O desenho do card e do aviso por cima do jogo | `crates/gde-ui/src/overlays/widget_build.rs` |
| O atalho, o nível e o envio aos overlays | `app/game.rs` (`follow_key`, `apply_log`), `app/overlay_sync.rs`, `tools_desk.rs` (`BuildParts`) |
| Os textos | `assets/i18n/app/build.pt-BR.lang` e `build.en.lang` |

## Decisões (10/12/2026, tomadas na migração, à espera do mantenedor)

- **O PoB2 dentro da Minha build** (18/12/2026, pedido do mantenedor; as dez decisões do canvas aprovadas como desenhadas):
  seis abas no cabeçalho. `Tab::Pob` continua existindo por dentro, é para onde o card, o popup e as Configurações levam,
  e acende a Minha build no cabeçalho (`Tab::header`).
- **Aba própria, como no `upstream`:** "Minha build" no cabeçalho, logo antes de Builds (nove abas, na época). A primeira versão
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
  Desde 18/12/2026 a colada também vale nas contas, pelo XML que o Guia guarda dela, sem mexer no `pob.buildPath`.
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
(`crates/gde-ui/examples/dados/build-exemplo.xml`, própria), com um item aberto, com os grupos de gemas
abertos, com a lista das etapas, com o "Trocar de build", o convite sem o PoB2 e o painel que pede uma build para as
contas; com
`GDE_SHOT=build`, o catálogo e as páginas de build (com e sem o Seguir). `cargo run -p gde-ui --example ferramentas --
<pasta>` desenha o card (`widget-build-*.png`) e o aviso (`widget-notice-*.png`), nos dois idiomas.

## Ficou para depois

- **A árvore de passivas desenhada** na aba (o `upstream` mostra a árvore da etapa; aqui, só os pontos), **B4, a árvore
  por cima do jogo** (`Alt+T`) e **A8, as gemas da build com a omnikey**: ver o plano.
- O Mobalytics e o personagem do poe.ninja (ver as decisões).
- A ascendência das builds do Maxroll (o planner diz "Druid1"; o nome que o número quer dizer não foi conferido).
- Vigiar o arquivo do PoB2 o tempo todo (hoje, só ao abrir a aba ou o card).
