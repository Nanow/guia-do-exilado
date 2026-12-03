# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## O app em Rust (no `main` desde 02/12/2026)

- O app foi reescrito de Angular + Electron para **Rust puro**: um executável só, sem navegador embutido. Esta versão roda
  **só no Linux**, em `.deb`, `.rpm`, AppImage e `.tar.gz`. Quem joga no Windows continua na 0.6.0.
- Ficaram de fora, de propósito: a transmissão no OBS, o selo da live e os links fixos para Twitch, YouTube e Discord.
- Nenhuma Release do app em Rust foi publicada, e o número no `Cargo.toml` ainda é o herdado (0.6.0).
- O estado de cada parte e o que falta conferir dentro do jogo: [STATUS.md](../STATUS.md) e
  [TESTES_PENDENTES.md](../TESTES_PENDENTES.md).

## Abas

- **Guias e Builds saíram do cabeçalho** (estão ocultas). O que você marcou nelas (favoritos, guias lidos, onde parou) fica
  guardado na pasta de dados.

## Craft

- O simulador de Craft saiu das Ferramentas e virou **aba própria** no cabeçalho, depois de Mapas, e **deixou de ser BETA**.
- Tela nova: os tipos de material numa trilha de ícones, um material por linha com o preço e o motivo de não servir escritos,
  as vagas livres do item à vista, a faixa "Na mão" com o presságio e o "Manter na mão", e as abas Chances, Pool e
  **Histórico** (novo: o que cada passo fez no item).
- Com o jogo em português, a base sai com o nome oficial ("Arco Fanático") e as ligas também ("Liga Protetora", "Ligas").
- O **Flux** troca todas as resistências do item, como diz o texto do jogo (antes trocava uma), e o **Copiar item** escreve a
  classe como o jogo escreve (`Item Class: Body Armours`).
- A **pool separa os modificadores que dividem a mesma família**: numa varinha, o Fire, o Cold, o Lightning, o Chaos e o
  Spell Physical Damage têm cada um a sua linha, a sua chance e a sua estrela (antes eram uma linha só, com o texto de um
  deles). A busca acha qualquer um, e o **tier** é contado como no PoE2DB (no cinto, o Mana de nível 63 é T1, não T3). As
  listas Profanados e Outros também separam. Continua valendo um modificador por família no item.

## Correções

- Configurações → Sobre mostra a frase oficial de não afiliação com a GGG ("This product isn't affiliated with or endorsed by
  Grinding Gear Games in any way."), também em português.
- Checagem de preço: com outra tecla no desktop, ou o Ctrl solto depressa, a cópia sai inteira (antes o jogo podia receber só
  Alt+C); o erro fora do comum do site mostra o número; as ajudas de "Sem fechar sozinho" e de "Moeda para preços baixos"
  dizem o que o app faz.
- Checagem de preço: o ícone da moeda voltou ao lado do preço, nos anúncios, nas ofertas do câmbio e nos "Parecidos". Moeda que
  o app não tem o ícone embutido (a Swift Alloy, por exemplo) fica só com o nome.
- Checagem de preço: com o jogo em português, o nome da moeda sai em português ("Orbe Exaltado", "Orbe do Caos"), e o filtro
  de moeda também ("Exaltado", "Caos", "Divino"), seja qual for o idioma da interface. O topo da janela também: o nome do
  item, a base, a classe ("Categoria: Peitorais") e os únicos possíveis do item não identificado. E a lista de modificadores:
  a frase oficial do PoE2DB e, para o que ela não tem (implícitos de base, runas, únicos, os totais), o texto do site de
  trade em português; as propriedades ("Escudo de Energia: 600") como o cliente em português escreve.
- As capas de Guias e de Builds e a prévia das Configurações saem da memória quando a janela fecha.
- Com a checagem de preço ligada, o app gasta bem menos memória: as listas do site de trade ficam guardadas no disco e não
  mais na memória. Na bandeja, de 50–69 MB para 28–39 MB; com a janela aberta, ~25 MB a menos.
- O guia de equipamentos diz onde fica a pasta de filtros no Linux, pelo Proton.
- O `scripts/atalhos-cosmic.py` registra também a checagem de preço no COSMIC (`Ctrl+D` e `Ctrl+Alt+D`). No desktop essas
  teclas valem fora do jogo também.
