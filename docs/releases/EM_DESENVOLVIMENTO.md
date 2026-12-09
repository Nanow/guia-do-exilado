# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.4](v0.9.4.md):

## Aba PoB2: a interface aprimorada (09/12/2026), sem teste no jogo

O desenho do canvas "PoB2 — interface aprimorada", nos dois idiomas. Nada muda nas contas: o PoB2 calcula o mesmo, e o
card por cima do jogo continua como estava.

- **A faixa da build**, no topo das duas subabas: o nome, a classe, o nível e quando foi salva, o DPS, o EHP, a Vida, o
  Escudo de energia, a Mana e o Espírito que o PoB2 gravou, as resistências (no máximo ou quanto falta) e o PoB2 (versão
  e se está aberto). O **Trocar build** abre a lista ali mesmo, da mais recente para a mais antiga, com filtro pelo nome.
- **Antes de começar:** sem o PoB2, ou sem build salva nele, a aba mostra os três passos, cada um no seu estado (instalar,
  salvar uma build, voltar), com o botão de baixar o PoB2 e o "Procurar de novo".
- **Comparar em duas colunas:** à esquerda, o item (a tecla do jogo, o campo, o botão **Colar** e **Limpar**) e os
  **últimos comparados** (cinco, só da sessão); à direita, o resultado, com a **figura do item** e a do que ele substitui,
  os slots onde ele cabe, o DPS e o EHP em destaque e uma tabela do que mais muda.
- **Buscar upgrade:** os dez slots da build numa grade, cada um com o item que ela usa e a figura dele; os filtros em
  duas colunas e, ao lado, os quatro passos da busca, que viram o progresso enquanto ela roda.
- As resistências da faixa usam o máximo de base (75%) e o excedente que o PoB2 grava: ele não grava na build o
  máximo de verdade. Com um máximo maior (por item ou passiva), uma resistência entre 75% e ele aparece como "máx."
  sem estar no máximo.
- Conferido em captura nos dois idiomas, pelo exemplo novo `pob_aba` (um PoB2 de mentira, sem rede).
