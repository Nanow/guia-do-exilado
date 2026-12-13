# Regras do guia da campanha (`GuideEngine`)

Movido do `STATUS.md`. Código em `crates/gde-core/src/guide_engine.rs`; visão geral em [../ARQUITETURA.md](../ARQUITETURA.md).

**As regras abaixo são os testes do fim desse arquivo** (`cargo test -p gde-core guide_engine`), um ou mais por regra, com o
`guide.json` que entra no app. Mudou a regra aqui, muda o teste lá, e o contrário também.

O guia só anda pelo que o `Client.txt` conta: entrada em área, morte e volta à seleção de personagem. Nada é lido da tela.
Quem lê o log é o `gde-platform` (`log_watcher`, `log_state`); quem avisa o guia é o `crates/gde-ui/src/progress.rs`.

## As regras

1. **Avança só ao entrar na área de destino do passo.** Entrar de novo na **mesma área** (respawn no checkpoint, recarga)
   nunca avança. Com "Avançar sozinho" desligado (Configurações → Campanha), o log não mexe no guia. Depois de o jogador mexer no
   guia à mão (próxima, anterior, clicar numa etapa, recomeçar), o log fica quieto por 2 s, para não desfazer a escolha.
2. **Morte, renascimento e login.** Depois da morte, a primeira área é o renascimento e não conta. Isso vale por 5 minutos:
   depois disso o jogador voltou a jogar e a área conta de novo. A seleção de personagem (login) zera a morte pendente e
   libera voltar de ato.
3. **Outro personagem, outro ato.** Área de um ato **à frente** leva o guia para esse ato, no passo daquela área (ou no
   primeiro passo do ato), mesmo sem login. Para **trás**, só ao abrir o app ou depois de um login: voltar de waypoint a um
   ato anterior não desfaz o progresso. No **mesmo ato**, ao abrir o app ou depois de um login, o guia vai para o passo da
   área em que o personagem está, na primeira vez que ela aparece no ato (cidade fica de fora). Ao abrir o app, as áreas
   lidas do fim do log acertam o lugar do jogador, mas não contam como "chegou ao destino". Áreas do endgame (ato 8) não
   mexem no guia.
4. **Pulou etapas.** Jogando, se a área nova é a de um passo **até 8 passos à frente**, o guia vai para ele. Mais longe que
   isso, fica onde estava. Cidade e hideout nunca sincronizam (o jogador volta a elas o tempo todo), e a área do próprio
   passo também não.
5. **Navegação à mão.** Voltar, avançar, ir a um passo ou ao começo de um ato. No primeiro passo não há "anterior"; no último,
   não há "próxima". Ir para um passo que não existe não faz nada.
6. **Progresso guardado.** O passo vai para o `state.json` e volta dele. Passo guardado que não existe mais (guia novo) cai no
   primeiro.
7. **Filtros dos Ajustes.** Os ajustes escondem passos marcados no `guide.json` (`tags`): `optional` some com "Mostrar
   opcionais" desligado; `leaguestart` some com "Modo início de liga" desligado; `twink` (apadrinhado) só aparece com ele
   desligado. Se o passo em que o jogador está for escondido, vale o próximo visível (ou o último). **O `guide.json` de hoje
   não marca nenhum passo**, então esses testes montam os passos à mão. Maiúscula ou minúscula tanto faz (`leagueStart`
   vale); texto que não é um dos três é ignorado (`step_tags`, em `crates/gde-core/src/data.rs`). Até 02/12/2026 ele virava
   `optional` e escondia o passo.

## Dados

Atos 1 a 6, os da 1.0 do jogo (11/12/2026): rota conferida com o poe2db, **sem teste em jogo**. Até a 0.5 eram os Atos 1
a 4 e os Interlúdios 1 a 3 (no guia, atos 5 a 7); a 1.0 tirou os Interlúdios e pôs os Atos 5 (Oriath) e 6 no lugar. Os
dois atos novos saíram das páginas do poe2db no dia do lançamento (as áreas com o id, o nível e as ligações, e os passos
das missões `The Siege of Oriath`, `The Edge of Oblivion` e das opcionais) e estão marcados como **rascunho** no
`guide.json` (`"draft": true`): a tela da Campanha escreve "Rascunho" ao lado do lugar no ato. No Ato 1, a Una passou a
esperar em The Grim Tangle (o passo `a1-10`, a volta à cidade, saiu). O ato 8 existe só nos dados (`areas.json`), para
a cidade do endgame.

Os bônus permanentes que ficavam nos Interlúdios foram para o Ato 5 (o +5% de vida do Mysterious Vial, o +40 de Spirit
do Gemcrust Skull e dois Books of Specialisation) e o Ato 6 (dois Books of Specialisation: um ao derrotar Oriana, the
Fractured, o outro com Doryani em The Ziggurat Refuge; confirmados em 13/12/2026 pela rota do Exile-UI 1.67.1 e pelas
páginas das missões no PoE2DB). Os Seven Pillars, o único grátis do Elder Madox e o Warden's Ledger não foram achados na 1.0 e
saíram da lista.

Em 13/12/2026 os Atos 5 e 6 foram revistos pela **ordem** da rota que o Exile-UI 1.67.1 passou a trazer e pelas páginas
das áreas e das missões no PoE2DB: onde fica cada chefe, os waypoints que vale destravar, e os pontos opcionais com o
que cada um dá. O texto é próprio, nos dois idiomas; da rota do Exile-UI vieram só fatos (a ordem, o ponto opcional e
o que ele dá, que ela mesma marca como "a confirmar"). Três opcionais com área mudaram de passo, para o passo em
que o jogador chega até eles (o opcional com `area` só vira o objetivo do HUD quando é do passo atual): Thrax em
`a5-08`, o Heart of the Blight em `a5-10` e Armando em `a5-11`. Os dois atos continuam como rascunho. Cada passo
precisa caber no HUD: o teste `a_altura_do_hud_em_todos_os_passos_do_guia` (`gde-ui`) mede todos e recusa nota longa
demais.

O cronômetro conta os seis atos, e o `state.json` continua com as sete posições de tempo do app em Electron. A campanha
de antes da 1.0 (a que tem tempo na sétima posição, a do Interlúdio 3) não vira recorde, e na planilha ganha as colunas
dos Interlúdios.

**Falta testar no jogo:** a campanha inteira, a morte e a troca de personagem. Num teste curto do autor, em 01/12/2026, o log
avançou o guia duas vezes com o jogo aberto; fora isso, o guia foi conferido pelos testes (também os de
`crates/gde-ui/src/progress.rs`, como `o_log_anda_com_o_guia` e `renascer_nao_avanca`) e por uma rodada do app com um
`Client.txt` de mentira. O que falta conferir jogando: [../TESTES_PENDENTES.md](../TESTES_PENDENTES.md).

## Imagens do painel da Campanha

O painel usa `assets/arte/ato-1.webp` a `ato-4.webp` e uma só, `interludio.webp` (a que era dos três interlúdios), para
os Atos 5 e 6 e para a cidade do endgame (`crates/gde-ui/src/art.rs`). Os Atos 5 e 6 ainda não têm ilustração própria. Guia para gerar as imagens em [../ARTE_PROMPTS.md](../ARTE_PROMPTS.md).
