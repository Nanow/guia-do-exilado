# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.27](v0.9.27.md):

## Corrigido

- **Checagem de preço: modificadores que ficavam de fora da busca.** Quando a faixa do modificador vai de um valor negativo a
  um positivo, o jogo a escreve com um `+` no máximo (`+20(-40-+40)% to Fire Resistance`), e o Guia não entendia essa linha.
  No Ventor's Gamble, as três resistências não apareciam na janela nem iam para o site. O mesmo com o jogo em português.
- **PoB2:** o item com uma linha dessas ia para o PoB2 com a faixa no meio do texto, no comparador. Agora vai só o valor.

## Para quem mexe no código

- As três leituras da faixa (`item/mod.rs`, `item/lang.rs` e `pob/mod.rs`) aceitam o sinal nos dois números.
- A qualidade da rolagem (`ItemMod::roll`, que tela nenhuma mostra hoje) saía 0, ou um número inválido, em toda faixa que
  passa pelo zero, também na que já era lida (`4(-25-25)%`): com sinais diferentes, ela é agora a distância do mínimo.
- O anel do relato entrou nos itens de teste (`tests/itens/anel-unico-ventors-gamble.txt`).
