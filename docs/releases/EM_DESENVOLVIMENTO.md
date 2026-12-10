# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

## Desempenho

Da rodada de medidas no Windows de 10/12/2026 ([OTIMIZACAO.md](../OTIMIZACAO.md), "Anotado em 10/12/2026").

- **No Windows, o desenho só pelo DirectX 12.** Antes o Guia abria o Vulkan e o DirectX 12 para escolher, carregava os dois
  drivers da placa e ficava com o Vulkan. Só com o DirectX 12, a janela e o processo dos overlays (o que fica por cima do
  jogo a partida inteira) gastam menos memória, e o driver sai todo quando a janela fecha. Quem escolheu outro desenho
  (`WGPU_BACKEND`) continua com o seu.
- **As capas das Builds no tamanho em que aparecem.** As imagens das builds são de 1500×1500; agora abrem encolhidas
  à altura que a tela mostra, pela escala do app e do monitor (com o Windows a 200%, com o dobro de pixels, e
  continuam nítidas). A aba Minha build abre só a capa da build dela, e não
  as sete.
- **O Craft não trava mais ao calcular as chances da Alquimia.** Os 4.000 sorteios rodam fora da janela, com o aviso
  "Sorteando 4.000 vezes…" enquanto isso, e ficam guardados: marcar e desmarcar alvos só reconta, na hora. A lista de
  modificadores da bancada só é refeita quando o item, o material ou os presságios mudam.
- **A janela de preço por cima do jogo trabalha menos:** não acompanha mais cada movimento do mouse (pergunta onde está o
  olho só quando a prévia abre), monta o quadro uma vez por volta do relógio, e a procura da figura de um item mágico não
  percorre mais todas as bases.
- **Menos disco na linha da janela.** As Notas gravam meio segundo depois da última tecla (e ao fechar o Guia), e não a
  cada tecla. O cronômetro da Campanha não relê o `state.json` logo depois de gravar. A Minha build lê os nomes das gemas
  do PoB2 junto com a busca, fora da janela, e o comparador não relê a build quando o arquivo não mudou.
- **Menores:** a Campanha com os nomes do jogo em português lembra as traduções (rolar a lista refazia todas); a tabela da
  Economia ordena e busca sem copiar os nomes; os gráficos pequenos dela e os ícones dos botões são desenhados uma vez; no
  Windows, com o jogo fechado, a janela do jogo é procurada uma vez a cada volta, e não duas.
- **As fontes chinesas e japonesas do Windows não são mais abertas.** A letra de largura fixa das buscas (Regex, macros,
  Ajuda) era a genérica do sistema, e para escolhê-la o desenho do texto abria todas as fontes de largura fixa, ~50 MB
  delas chinesas e japonesas; no Windows ela passou a ser a Consolas. E um caractere invisível que o poe2db põe em alguns
  textos em português do Craft (o `ㅤ` coreano) abria uma fonte coreana só para ele; ele sai ao ler os dados.

**Não testado dentro do jogo.** Tudo acima foi medido e testado sem o PoE2 aberto, numa placa NVIDIA. Falta conferir: o
DirectX 12 numa placa AMD e numa Intel (e numa máquina sem ele, onde o iced cai no desenho em software); a prévia da
janela de preço na altura certa da linha, com o jogo; e o Linux, onde nada disto foi rodado (a parte do Windows não vale
lá, e o resto passou só nos testes e na checagem do Linux feita daqui).

*Performance (Windows measurements of 10/12/2026): on Windows the app now draws only through DirectX 12 (less memory in the
window and in the overlay process, and the driver unloads when the window closes); build covers open at the size they are
shown, and My build opens only its own cover; the Alchemy odds in Craft no longer freeze the window (the 4,000 rolls run in
the background and are kept, so toggling targets recounts at once); the price window over the game no longer follows every
mouse move and builds its frame once per tick; Notes save half a second after the last key; the Campaign remembers game-name
translations; Economy sorts and searches without copying names; small charts and button icons are drawn once; and the
Chinese and Japanese Windows fonts are no longer opened (the monospace search font is now Consolas on Windows, and an
invisible Korean filler character from poe2db is stripped from Craft texts). Not tested in game, only on an NVIDIA card,
and not run on Linux.*
