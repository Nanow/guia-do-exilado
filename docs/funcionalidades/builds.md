# Aba Builds

Biblioteca visual de **builds de criadores de conteúdo**, na mesma filosofia da aba Guias: cartões, busca e poucos filtros. O Guia **não monta
nem ensina a build** (sem árvore, equipamentos ou gemas): ele leva o jogador ao conteúdo de quem a criou (Mobalytics, Maxroll, vídeo, Path of
Building) e valoriza o criador (YouTube, Twitch). Código: `src/app/pages/builds/` (tela), `src/app/core/builds/builds.service.ts`
(dados e favoritas), catálogo em `public/data/builds.json`.

## O que a tela faz

- **Biblioteca:** busca (nome, habilidade, classe, ascendência, criador, sem acentos), **classe** (só as que existem no catálogo),
  **ascendência** (aparece só depois de escolher uma classe com mais de uma ascendência), **finalidade** (League Start, Endgame),
  **idioma do conteúdo** (Português, Inglês) e **Favoritas**. Grade de 2/3/4 colunas, como em Guias.
- **Cartão:** arte, classe · ascendência, estrela de favorita, nome, resumo, etiquetas (finalidade e idioma), criador com ícones de
  YouTube/Twitch (só aparecem se o criador tiver o link) e "Ver build".
- **Detalhes:** barra "Voltar às builds" fixa, arte, etiquetas, resumo, estado de atualização (se informado), características (só as
  preenchidas), **links da build** e o criador com todos os links dele.
- Favoritas ficam só neste computador (`localStorage`, chave `gde.builds.v1`).

## Como cadastrar uma build

Editar `public/data/builds.json` (não precisa mexer em código). Dois blocos: `creators` e `builds`.

```json
{ "id": "deadrabb1t", "name": "DEADRABB1T" }
```

```json
{
  "id": "chaos-dot-lich", "name": "Chaos DoT Lich", "class": "Witch", "ascendancy": "Lich", "skill": "Contagion",
  "summary": "Uma frase curta.", "summaryEn": "One short sentence.", "purposes": ["league-start", "endgame"], "languages": ["en"],
  "creator": "deadrabb1t", "image": "builds/lich.webp",
  "links": [
    { "type": "mobalytics", "label": "Guia de leveling", "url": "https://…" },
    { "type": "mobalytics", "label": "Guia de endgame", "url": "https://…" }
  ],
  "status": "current", "league": "0.5.5",
  "playstyle": "Projéteis", "damage": "Cold Damage", "investment": "Baixo", "difficulty": "Iniciante"
}
```

- `links` é uma lista (uma build pode ter vários guias, como leveling e endgame). `type`: `mobalytics`, `maxroll`, `video` ou `pob`;
  `label` é o texto extra do botão ("Guia de leveling"). Links inválidos ou sem https são descartados.
- Campos opcionais (`status`, `league`, `playstyle`, `damage`, `investment`, `difficulty`; `difficultyEn` e `labelEn` nos links são as versões em inglês): se estiverem vazios, **não
  aparecem** na tela. Com `league` e sem `status`, a página mostra só "Guia para a versão X". `status`: `current` (atualizada para a liga atual), `waiting` (aguardando atualização) ou `old` (liga anterior):
  quem decide é o autor, o app nunca afirma sozinho que uma build "ainda funciona".
- `languages`: idiomas dos guias do criador para aquela build (`pt-BR`, `en`). Vazio = a build não aparece nos filtros de idioma.
- **Links só `https://`** (o app só abre esses; o serviço descarta o resto). `image` é um caminho dentro do app, em `public/builds/`
  (a tela recorta em 16:9 no cartão e em 3:4 nos detalhes, com um pequeno zoom porque a arte de classe é um círculo; qualquer imagem serve); sem imagem, o cartão mostra o ícone da classe.
- Nomes de classe e ascendência em **inglês oficial** (como no jogo). Traduzir para o idioma do jogo ainda não foi feito.
- Depois de editar: `npx ng build`, abrir a aba, conferir cartão e detalhes e gerar o EXE de teste (skill `entrega`).

## Builds cadastradas (30/11/2026)

| Build | Classe · ascendência | Criador | Idioma |
| --- | --- | --- | --- |
| Chaos DoT Lich | Witch · Lich | DEADRABB1T (Mobalytics) | Inglês |
| Plants Abyssal Lich | Witch · Abyssal Lich | DEADRABB1T (Mobalytics) | Inglês |
| Grim Pillars | Druid · Oracle | Palsteron (Maxroll) | Inglês |
| Twister Gemling | Mercenary · Gemling Legionnaire | animeprincess (Mobalytics) | Inglês |
| Tactician Buff Stacker | Mercenary · Tactician | Ruetoo (Mobalytics) | Inglês |
| Giga Bonk Martial Artist | Monk · Martial Artist | FGKorbyn21 (Mobalytics) | Inglês |
| Oil Barrage Martial Artist | Monk · Martial Artist | Peuget2 (Mobalytics) | Inglês |
| Djinn Sorceress | Sorceress · Disciple of Varashta | ds_lily (Mobalytics, só leveling) | Inglês |

Classe, ascendência, finalidades e versão foram tiradas das páginas dos guias (Mobalytics e Maxroll, lidas em 30/11/2026); os resumos são
nossos. Todas as páginas trazem a etiqueta **0.5.5 FR** (Forbidden Rites), por isso o campo `league` é "Forbidden Rites 0.5.5". O `status`
não foi preenchido (quem decide é o autor). **Canais (30/11/2026):** os criadores têm YouTube e Twitch cadastrados, e cada build tem o vídeo do criador. Os endereços vieram dos links oficiais do
próprio canal do YouTube (página Sobre) ou do perfil do criador no Mobalytics; não foram deduzidos pelo nome. **Atenção:** o vídeo da Oil Barrage Martial Artist é do **J_Macc**, não do Peuget2 (autor do guia no Mobalytics): o botão diz "Vídeo · por J_Macc". Trocar por um vídeo do Peuget2 se existir.
Atenção: o Grim Pillars é mais difícil de conseguir no evento Forbidden Rites (a própria página avisa).

## Imagens: arte oficial das ascendências

Cada cartão usa a arte oficial da **ascendência** (`public/builds/<ascendência>.webp`, 1500×1500, círculo com fundo transparente; créditos
em `NOTICE.md`). Origem: `https://cdn.poe2db.tw/image/Art/2DArt/BaseClassIllustrations/<nome>.webp`, onde o nome varia (`DeadeyeAscendancy`,
`GemlingAscendancy`, `TacticianAscendancy`, `MartialArtistIllustration`, `DiscipleoftheDjinnAscendancy`, `LichAscendancy`,
`LichAbyssalAscendancy`, `OracleAscendancy`): conferir o nome exato no HTML da página da ascendência no PoE2DB (procurar por
"BaseClassIllustrations"). Baixar para uma pasta isolada, conferir que é WebP e guardar em `public/builds/`. Podem ser trocadas por arte
própria da build (campo `image`).

## Decisão: catálogo empacotado ou JSON no GitHub?

Foi sugerido guardar o catálogo num JSON no GitHub para atualizar sem lançar versão. **Decisão (30/11/2026): começar empacotado**, pelos motivos:
as builds mudam pouco, o app funciona offline, não cria uma nova leitura de rede (e uma nova linha na política de privacidade) e o
conteúdo não depende de ninguém ter permissão no repositório. O formato é o mesmo, então dá para ligar a atualização remota depois.

Se ligar depois (quando houver vários criadores ou builds mudando toda liga), fazer assim: ler `builds.json` da `main` (ou de um Worker),
**validar tudo** com o mesmo `parse()` (só https, tamanhos limitados, imagem só de dentro do app), guardar a última cópia boa em disco,
cair no catálogo empacotado se a rede falhar, campo `version` para recusar formato que o app não entende, e atualizar o
`PRIVACIDADE.md`. Risco a lembrar: quem puder editar o arquivo remoto controla os links que o app abre, então só o autor deve ter acesso
de escrita e pull requests de criadores precisam ser revisados (REGRAS, seção 9).
