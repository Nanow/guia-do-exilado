# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.10](v0.9.10.md):

## Buscar upgrade: "Comprar por" abre o anúncio exato

- **No anúncio escolhido, o "Buscar por <preço>" virou "Comprar por <preço>"** (sem preço, "Ver anúncio"), como no
  `upstream`: abre na hora, no navegador, o site de trade com aquele item — a mesma busca que o achou, mais o vendedor, a
  base, o nome do único, o preço exato e o nível do item.
- **Sem pedido ao site:** antes o botão mandava uma busca e esperava a resposta para abrir (podia demorar, gastar o limite
  de buscas ou falhar). Agora a busca vai escrita no próprio endereço, compactada do mesmo jeito que o site faz.
- Com os nomes do jogo em português, o botão e o "Abrir a busca no site" abrem o `br.pathofexile.com`.

*In Search upgrade, the chosen listing's button is now "Buy for <price>": it opens that exact item on the trade site
right away, with no request to the site first.*

Conferido o formato do endereço contra um id de busca que o site devolveu, e um endereço montado assim (base, nível do
item e preço exato) aberto no Chrome: o site mostrou a busca com os filtros (10/12/2026). Clicar no botão depois de uma
busca de verdade, com o PoB2, **não foi testado**. Nada usado no jogo.
