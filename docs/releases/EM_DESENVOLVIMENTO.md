# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.14](v0.9.14.md):

## PoE2 1.0 (Conquerors of Wraeclast)

A 1.0 do jogo abriu em 11/12/2026. O que mudou no app, no mesmo dia, pelas notas da 1.0.0 e pelas tabelas novas do
PoE2DB. **Nada disto foi usado dentro do jogo.**

- **Campanha: os Atos 5 e 6 no lugar dos Interlúdios.** O guia tem os seis atos, com as 26 áreas novas (Oriath e o fim
  da campanha), os chefes e as missões opcionais do Ato 5. Os dois atos novos estão marcados como **rascunho**: a rota
  saiu das páginas do PoE2DB (áreas, ligações e passos das missões) e ninguém a jogou ainda. No Ato 1, a Una agora
  espera em The Grim Tangle, sem a volta à cidade. Quem estava num passo de Interlúdio cai no começo do guia, e ao
  entrar numa área o guia pula para o ato dela.
- **Bônus permanentes.** Os que ficavam nos Interlúdios foram para o Ato 5 (+5% de vida, +40 de Spirit e dois Books of
  Specialisation) e o Ato 6 (dois Books of Specialisation, vistos só nos dados do jogo). A soma continua 24 pontos e
  100 de Spirit. Os Seven Pillars e o único grátis do Elder Madox não foram achados na 1.0 e saíram da lista.
- **Cronômetro.** Conta os seis atos. A campanha de antes da 1.0 continua guardada, mas não vale mais como recorde (eram
  outros atos), e na planilha ganha as colunas dos Interlúdios.
- **Classes de item novas.** Os escudos viraram três classes (Tower Shields, Crest Shields e Targes), e chegaram as
  espadas, as adagas e as armadilhas: a checagem de preço, o popup do item, as runas, o comparador com o PoB2 e a busca de
  upgrade as reconhecem.
- **Regex de vendedor.** Os escudos são três opções, e as Bestas e os Talismãs ganharam padrões que não acham os
  escudos novos (`s: cro` e `s: tal`; o `s: cr` acharia os Crest Shields, e o `s: ta`, os Targes). O "Dano mágico"
  acha também o "more Spell Damage" da varinha, do cajado e do foco, e o crítico acende nas luvas. O resto da lista
  de modificadores ainda é a da 0.5.
- **Nomes em português.** 219 nomes novos do PoE2DB (as classes, as bases e os únicos novos, as áreas e os chefes dos
  Atos 5 e 6), e 94 missões no lugar de 77.
- **Craft.** O Flux troca **uma** resistência ao acaso e não cria uma repetida (antes trocava todas). O Fracturing Orb
  já pedia quatro modificadores que possam ser fraturados. Os modificadores e as bases foram reimportados do PoE2DB: o
  nível de feitiço da varinha, do cajado e do foco como prefixo, o dano "more", os sufixos novos de arma, as bases novas.
  As espadas de uma e de duas mãos, as adagas e as armadilhas entraram na Bancada e no Planejador. Os três escudos
  continuam com os modificadores da 0.5: o PoE2DB ainda não publicou a calculadora deles. **O peso de 799 dos 6.922
  tiers é estimado** (o dos modificadores novos e o das classes novas): o PoE2DB ainda não tem o peso deles, e o app usa
  o do modificador que foi trocado ou o do mesmo modificador em outra classe. A chance mostrada para eles é aproximada.
- **PoB2 0.25.0**, a versão da 1.0: conferida, e o terceiro conjunto de armas dela é reconhecido (a mão `Weapon 1 Set 3`).
- **Economia.** No começo da liga o poe.ninja cota em Exalted, não em Divine: o app converte, para os números não
  saírem como Divine. Sem conferência com uma resposta de verdade: no dia do lançamento a liga ainda não tinha preços.
  O endereço do poe.ninja na checagem de preço passou a servir também para a liga hardcore.
- **Para quem mantém:** o importador do Craft virou `cargo run -p gde-importar -- craft` (o script em Python saiu), e o
  id de cada modificador deixou de vir do `hover` do PoE2DB, que passou a chegar ofuscado.

**O que ficou de fora**, à espera de dados ou de decisão: a ilustração dos Atos 5 e 6 (usam a que era dos Interlúdios),
as builds do catálogo (ainda as da 0.5.5), as gemas das duas classes novas, a missão da liga (o Varric), os ícones dos
itens novos e os preços da liga nova, que dependem de o poe.ninja e o site de trade os listarem.

*PoE2 1.0 (Conquerors of Wraeclast), launched on 12/11/2026. Changed on the same day, from the 1.0.0 patch notes and the
new PoE2DB tables; none of it was used in game. The campaign guide has Acts 5 and 6 in place of the Interludes (26 new
areas, bosses and the optional Act 5 quests), both marked as drafts; in Act 1 Una now waits in The Grim Tangle. The
permanent bonuses that sat in the Interludes moved to Acts 5 and 6. The timer counts six acts; campaigns from before 1.0
are kept but no longer count as the record. New item classes (three shield classes, swords, daggers and traps) are
recognised by the price check, the item popup, runes, the PoB2 comparator and the upgrade search. The vendor regex has
the three shields and patterns that no longer collide with them. Craft: a Flux now converts one random resistance, and
modifiers and bases were re-imported from PoE2DB, with swords, daggers and traps added; the three shields still use the
0.5 modifiers. PoB2 0.25.0 was checked, including its third weapon set. Early-league poe.ninja prices quoted in Exalted
are converted to Divine (not checked against a real reply yet).*
