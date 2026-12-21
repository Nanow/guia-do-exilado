# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.22](v0.9.22.md), a checagem de 21/12/2026 do que saiu desde 16/12/2026: as notas 1.0.0b e 1.0.0c do jogo,
o PoB2 0.27.0, o Exile-UI 1.67.2, o Exiled Exchange 2 1.0.104, o PoE2DB e o poe.ninja. Só acrescenta dados às funções que
já existem. Conferido pelos testes, pelo clippy, pelas capturas e pelo PoB2 0.27.0 instalado: **nada foi usado dentro do
jogo**.

## Novidades

- **PoB2 0.27.0 conferido** (o de 20/12/2026). A comparação, a lista de habilidades, a busca de upgrades e a leitura de 35
  itens reais saem iguais às da 0.26.0, e o aviso de "versão não conferida" some para quem o atualizou. Quem tem build
  salva numa versão anterior deve abri-la no PoB2 e salvar de novo (veja "O que ainda falta").
- **Mapas: os 9 que a 1.0.0c do jogo ligou** entram no Histórico com o chefe: Cabaret, Cloister, Domicile, Ghetto,
  Mausoleum, Mezzanine, Plaza, Septic e Wharf. O nome do chefe é o do PoE2DB.
- **Craft, Adagas: o peso de verdade.** O PoE2DB publicou o peso dos 157 modificadores das adagas, e a chance que a Bancada
  e o Planejador mostram para elas deixou de ser estimada.
- **Craft, Armadilhas: 8 essências e 5 ligas a mais.** As essências of Battle e of Seeking e a Perfect Essence of Haste,
  que a 1.0.0c passou a aceitar nas armadilhas, e as ligas Protective, Prismatic, Sovereign, Celestial e Transcendent.
  Em português, com o mesmo texto que as outras armas já mostravam.
- **Economia: a figura de Sanguar Resin, Sanguar Thread e Sanguar Oil**, os nomes que a 1.0.0c deu a Crimson Copper,
  Crimson Leather e Crimson Silver.
- **7 nomes em português** de gemas e de uma runa que apareciam em inglês: Redirection, Kinetic Overload, Ancient Rune of
  Mechanism, Forge of the Molten One, Conduit of the Stormy Seas, Tempest of the Snowy Peaks e Shield Throw.

## Correções

- **Craft: três valores que a 1.0.0c mudou.** O Bloodmark dos amuletos "Opening Blows Leech … of Physical Attack Damage as
  Life" passa de 1% para 30%; o modificador profanado das espadas "Movement Speed Penalty while Readied" é "reduced", e
  não "increased"; e a base Runemastered Studded Boots tem os números de agora (nível 48, 133 de evasão, 33 de Runic Ward).

## O que ainda falta

- **Build salva antes do PoB2 0.27.0.** O PoB2 novo deixou de montar sozinho alguns grupos de habilidade (o Into the
  Shadows que vinha da árvore, o de alguns itens) e os tira ao abrir a build. Até ela ser salva de novo no PoB2, as
  habilidades automáticas do fim da lista (o ataque padrão da arma, por exemplo) podem aparecer fora do lugar no Guia:
  repetidas, sem o DPS ou com o conjunto de armas de outra. As habilidades que o jogador montou não mudam. Isso foi
  medido no motor, com duas builds salvas na 0.26.0, e não visto na janela.
- **O prêmio de duas missões ainda diz Crimson Copper**, o nome de antes da 1.0.0c. O PoE2DB e o site de trade em inglês já
  dizem Sanguar Resin; o site em português ainda diz Cobre Carmesim. Trocar o nome que já aparece espera o mantenedor.
- **Dez mapas que o jogo desligou** (Abyss, Academy, Divine Heights, Kingdom's Edge, Marooned, Overlook, Precipice, Suburb,
  Trail e Urban Park) continuam no registro com o nome e o chefe de antes. A 1.0.0c os apontou para outras áreas (no
  PoE2DB, a Academy agora aparece como Epitaph); o que o jogo grava no `Client.txt` nesses casos não foi visto.
- **O peso de 642 dos 6.922 tiers do Craft continua estimado** (eram 799): as espadas, as armadilhas e os modificadores
  novos das outras classes. Os três escudos seguem com os modificadores da 0.5: a calculadora deles no PoE2DB continua
  sem os modificadores de armadura e de atributo.
- **Em português, dois textos do Craft seguem os de antes** porque a página em português do PoE2DB ainda não mudou: os
  números da Runemastered Studded Boots e o "aumentada" da penalidade de velocidade das espadas.
- O resto da lista da [0.9.21](v0.9.21.md) continua igual: seis runas "Legacy of" sem efeito na fonte, o chefe de 4 mapas,
  a figura de 13 itens, os Bloodmarks em português, o Bloodvial no Planejador, a ilustração dos Atos 5 e 6, a missão da
  liga no guia e as builds do catálogo.

## Para quem mexe no código

- `gde-importar craft`: a faixa sai sempre com o menor número primeiro (`faixas_em_ordem`), porque a página em inglês do
  PoE2DB passou a escrever do maior para o menor a faixa de 266 linhas de "reduced"; e a fonte que fica em inglês
  (`FONTES_EM_INGLES`) mantém o português que o arquivo de antes já tinha (os Bloodmarks das armadilhas). A essência e a
  liga que a página em português da classe ainda não tem ficam com o português que outra classe já tinha para a mesma
  linha, achada pelo id e pelo texto em inglês (`PortuguesDasOutras`): foram as 13 das armadilhas.
- `comparator::TESTED` ganhou a 0.27.0. Os testes `de_verdade` do `gde-pob` passam com uma build salva na 0.27.0; com
  build salva na 0.26.0, o da lista de habilidades e o dos conjuntos falham pelo motivo de "O que ainda falta".
- O Exile-UI 1.67.2 só mexeu no nível recomendado de dez áreas (meio nível) e abreviou dois nomes: nada foi importado.
  O Exiled Exchange 2 1.0.104 não mudou as runas.

## In English

- **PoB2 0.27.0 checked** (released 12/20/2026): comparison, skill list, upgrade search and the reading of 35 real items
  match 0.26.0, and the "untested version" notice is gone. Builds saved in an older PoB2 should be opened and saved again.
- **Maps:** the 9 maps enabled by game patch 1.0.0c (Cabaret, Cloister, Domicile, Ghetto, Mausoleum, Mezzanine, Plaza,
  Septic and Wharf) are in the map history with their boss.
- **Craft:** real weights for the 157 dagger modifiers; 8 more essences and 5 alloys on traps; three values changed by
  1.0.0c (an amulet Bloodmark, a desecrated sword modifier and one boot base).
- **Economy:** icons for Sanguar Resin, Sanguar Thread and Sanguar Oil. **7 Portuguese names** for gems and one rune.
- Still pending: two quest rewards still say Crimson Copper; ten maps the game disabled keep their old name and boss; 642
  of 6,922 Craft tiers still use an estimated weight; the three shields keep the 0.5 modifiers.
