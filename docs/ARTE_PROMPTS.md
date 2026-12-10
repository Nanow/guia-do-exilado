# Guia de arte: as ilustrações dos atos (Campanha)

Imagem de fundo da Progressão, na Campanha, atrás da rota e do objetivo. Geradas fora do app (IA de imagem) e **embutidas no
executável**: ficam em `assets/arte/` e entram pelo `crates/gde-ui/src/art.rs` (`include_bytes!`). Arquivo que falta não
compila; arquivo que não abre deixa o fundo liso (não existe mais cena de reserva em SVG).

**Hoje são cinco:** uma por ato (1 a 4) e **uma só para os três interlúdios**, que também vale para a cidade do endgame. No app
0.6.0 em Electron eram sete arquivos, mas os três dos interlúdios eram cópias do mesmo. Para ter uma por interlúdio, é preciso
entregar as três **e** mudar `scene()` e `bytes()` em `art.rs` (o teste `os_interludios_dividem_a_mesma` muda junto).

## Como entregar

- Pasta: `assets/arte/`
- Formato: **WebP**, de preferência até ~400 KB (as de hoje têm de 55 a 120 KB; tudo isso vai dentro do executável).
  As de hoje foram regravadas pelo `cwebp` (libwebp) com qualidade 85, em 10/12/2026:
  `cwebp -q 85 -m 6 -sharp_yuv -metadata none <entregue>.webp -o assets/arte/<nome>.webp`. As capas dos Guias
  (`assets/guias/`) também.
- Tamanho: o das de hoje, **1672 × 941** (16:9). Pode gerar em 1920 × 1080 e reduzir para 1672 × 941 antes de entregar.
- **O app mostra um recorte fixo**: 1400 × 940 px a partir de x = 200 (`backdrop`, em
  `crates/gde-ui/src/screens/campaign/mod.rs`). Saem os 200 px da esquerda e o que passar de 1600 px à direita; o assunto tem
  de estar na metade direita. Imagem de outro tamanho pede ajuste desse recorte, conferido em captura:
  `GDE_USER_DATA=<pasta> GDE_SNAPSHOT_DIR=<pasta> GDE_TAB=campaign cargo run` mostra o ato em que está o `state.json` dessa
  pasta (o exemplo `campanha` não desenha a Progressão).
- Nomes (exatos):

| Arquivo | Ato |
| --- | --- |
| `ato-1.webp` | Ato 1 |
| `ato-2.webp` | Ato 2 |
| `ato-3.webp` | Ato 3 (a de hoje tem 1601 × 983 e cabe no recorte) |
| `ato-4.webp` | Ato 4 |
| `interludio.webp` | Interlúdios 1, 2 e 3, e a cidade do endgame |

Na mesma pasta, `previa.webp` (712 × 800) é outra coisa: um recorte do Ato 1 para a prévia de Configurações → Geral e
idioma (`crates/gde-ui/src/screens/settings/appearance.rs`). Trocou o Ato 1, vale refazer o recorte.

## Regras (GGG)

As imagens têm que ser **originais**, geradas a partir do texto. Não use arte, capturas de tela ou mapas
oficiais do jogo como imagem de referência (image-to-image), nem logos da GGG. Veja [POLITICAS_GGG.md](POLITICAS_GGG.md).
Confira também os termos da ferramenta usada (uso público/comercial das imagens).

A imagem dos interlúdios de hoje parece uma captura do jogo. Com a decisão do autor de 29/11/2026 (imagens da GGG e do PoE2
liberadas, app gratuito e sem monetização; [POLITICAS_GGG.md](POLITICAS_GGG.md), seção 7), trocá-la deixou de ser
obrigatório: é só preferência estética.

## Estilo fixo (cole no FIM de todo prompt)

```
dark fantasy digital matte painting, desaturated warm sepia and charcoal palette with copper-orange light accents, moody atmospheric fog, soft volumetric light, painterly brush texture, subtle film grain, wide cinematic composition, dramatic depth with foreground silhouettes, ARPG concept art key painting, no text, no watermark, no UI, no characters in the foreground. LEFT 40% of the frame is darker and calmer (empty space for text), main subject in the RIGHT half, horizon in the upper-middle third, 16:9
```

Dicas: gere 4 variações por ato e escolha a mais escura à esquerda. Use a mesma ferramenta, o mesmo modelo e a
mesma referência de estilo/seed em todas para manter a coerência. Midjourney: acrescente `--ar 16:9 --style raw`.

## Prompts (tema do ato + estilo fixo)

Os prompts 5 a 7 são um por interlúdio. Enquanto o app usar uma imagem só para os três, escolha um deles para o
`interludio.webp` (ou mude o código, como dito no começo).

1. **Ato 1** (`ato-1.webp`): a muddy river at dusk winding through a dark overgrown countryside, a ruined wooden windmill on a hill at the right, a distant survivors' camp with a glowing bonfire, twisted dead trees, ancient ruins, low mist
2. **Ato 2** (`ato-2.webp`): a vast windswept desert at sunset, colossal weathered sandstone gates and titan statues on the right, a distant caravan, drifting sand, hazy golden-bronze sky
3. **Ato 3** (`ato-3.webp`): a humid jungle with a giant stepped ziggurat temple on the right, thick vines, murky green water, shafts of golden-green light, glowing braziers
4. **Ato 4** (`ato-4.webp`): a tropical volcanic island coast at dusk, black rock cliffs, a carved totem and ancestral stone ring on the right, a calm turquoise-grey sea, a small port with lanterns far away
5. **Interlúdio 1**: a burnt farmland and cold moor with an ancient stone circle, a gothic half-timbered town and a stone fortress on a hill on the right, falling ash, stormy red-orange horizon
6. **Interlúdio 2**: a busy desert bazaar city at nightfall, striped awnings and lanterns, sandstone terraces and an oasis pool on the right, warm gold light, dusty air
7. **Interlúdio 3**: snowy mountains at blue dusk, a frozen lake and icy caves, a small wooden village with torches on the right, a deep ravine with faint glowing runes, falling snow

Exemplo completo (Ato 1): o tema acima, seguido do estilo fixo.
