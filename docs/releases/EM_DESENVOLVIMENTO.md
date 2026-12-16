# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.20](v0.9.20.md), no ramo `poe2-1-0-checagem-16-12`, a checagem de 16/12/2026 do que saiu para a 1.0 do jogo.
Só acrescenta dados às funções que já existem. Conferido pelos testes, pelo clippy e pelas capturas da Economia, da Regex e
do Histórico dos mapas: **nada foi usado dentro do jogo**.

## Novidades

- **Economia: as Tábuas.** A categoria nova do poe.ninja, com uma linha para cada raridade (Normal, Mágico, Raro).
- **Regex de vendedor: os modificadores novos da 1.0.** 25 opções: as cargas adicionais, a fúria, a glória, os clamores, as
  infusões, as Trevas, as Penumbras, as granadas e os tremores no grupo novo "Cargas e mecânicas de habilidade"; a
  maldição, a Atrofia, a Exposição, a Podridão, as afecções danosas e a quebra de armadura em "Atordoamento e afecções"; e
  as outras nos grupos que já existiam. O dano adicionado agora acende também nas armadilhas.
- **Minha build: 161 gemas da 1.0** com a cor do atributo e o tipo certos (antes, brancas).
- **Mapas: o chefe de 17 mapas** no Histórico, como o PoE2DB o escreve.
- **Checagem de preço:** as runas Legacy of Keeper of the Arc, Shiversting e Winter's Bite no editor de runas, e a figura de
  5 itens (Windripper, Fire Inhibitor, Lightning Inhibitor, Legacy of Bluetongue e Legacy of Greentusk).

## Correções

- **Economia: o "abrir no poe.ninja" de Ritual, Delirium e Breach** levava a uma página que não existe.
- **Economia em português:** 251 nomes que apareciam em inglês (moedas, ossos, convites, gemas brutas e de linhagem), da
  lista oficial do site de trade e do PoE2DB, e mais 6 corrigidos. Duas entradas com o nome escrito errado (The Runebinder's Alloy e The Runefather's Alloy) foram refeitas.
- **Craft em português:** os afixos novos do foco, do cajado e da varinha.

## Para quem mexe no código

- Comandos novos do `gde-importar`: `nomes-do-cambio` e `gemas-que-faltam`. O `craft` mantém os Bloodmarks em inglês ao
  reimportar (`FONTES_EM_INGLES`), e o `augments` sabe o filtro de três runas que a fonte não traz (`FILTROS`).
- `gde-net`: a rota dos itens do poe.ninja (`stash/current/item/overview`), com a raridade em `NinjaLine::variant`.
