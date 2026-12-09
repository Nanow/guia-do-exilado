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

Atos 1 a 4 e Interlúdios 1 a 3 (no guia, atos 5 a 7): rota conferida com o poe2db, **sem teste em jogo**. Os Interlúdios
ganharam os chefes de cada área; o poe2db não lista as missões deles. O "Act 5" (Oriath) do poe2db não tem lista de
áreas/IDs e fica de fora. O ato 8 existe só nos dados (`areas.json`), para a cidade do endgame.

**Falta testar no jogo:** a campanha inteira, a morte e a troca de personagem. Num teste curto do autor, em 01/12/2026, o log
avançou o guia duas vezes com o jogo aberto; fora isso, o guia foi conferido pelos testes (também os de
`crates/gde-ui/src/progress.rs`, como `o_log_anda_com_o_guia` e `renascer_nao_avanca`) e por uma rodada do app com um
`Client.txt` de mentira. O que falta conferir jogando: [../TESTES_PENDENTES.md](../TESTES_PENDENTES.md).

## Imagens do painel da Campanha

O painel usa `assets/arte/ato-1.webp` a `ato-4.webp` e uma só, `interludio.webp`, para os três interlúdios e para a cidade
do endgame (`crates/gde-ui/src/art.rs`). Guia para gerar as imagens em [../ARTE_PROMPTS.md](../ARTE_PROMPTS.md).
