# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Figuras dos itens (04/12/2026)

- A janela de preço mostra a **figura do item buscado** no topo, à esquerda do nome: a do único, a da gema ou a da base
  (antes, só o câmbio tinha figura). O item mágico copiado sem os nomes dos afixos também acha a dele, pela base que
  aparece no nome.
- O app passou de 579 para **3.666 nomes com figura**: entraram 1.346 figuras do PoE2DB (únicos, gemas, frascos, charms,
  jewels, waystones, tablets, relíquias, as armas fora do Craft e as moedas que o poe.ninja não lista), e as 1.506 bases
  do Craft, que já tinham figura, passaram a ser achadas pelo nome. Dos 3.591 itens que o site de trade lista hoje,
  24 ficaram sem figura: 19 únicos que o PoE2DB ainda não tem com a figura do jogo (18 equipamentos e o Forgotten By
  Time, da seção de mapas), 1 nome de teste (`INCOMPLETE`) e 4 gemas (Rake, Fan The Flames, Heavy Swing, Unleash).
- Comando novo: `cargo run -p gde-importar -- figuras`.
- Nada é pedido à internet por figura; o executável fica uns 10 MB maior (não medido no de release).
- **Não testado no jogo.** Conferido com testes e com capturas da janela, sem o jogo.
