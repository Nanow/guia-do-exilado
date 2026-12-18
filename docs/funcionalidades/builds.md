# Aba Builds

> **Oculta de novo desde 18/12/2026**, a pedido do mantenedor: fora do cabeçalho, com o código, o catálogo e as favoritas
> no lugar (`Tab::HIDDEN`). Já tinha ficado oculta de 02/12 a 10/12/2026; nesse meio, voltou logo depois da aba **Minha
> build** (a build que o jogador segue, com o card do Alt+B: [minha-build.md](minha-build.md)), que continua no
> cabeçalho e, com a aba escondida, não leva mais a ela. Voltar = devolver `Tab::Builds` ao `Tab::NAV`, depois da Minha
> build. O cartão e a página de uma build cujo guia o Guia sabe ler (hoje, a do Maxroll) têm o botão **Seguir**, que leva
> a build à Minha build; nas outras, a página explica como seguir colando o código do PoB2. `GDE_TAB=builds` ainda abre a
> aba, e `GDE_TAB=myBuild`, a Minha build.

Biblioteca visual de **builds de criadores de conteúdo**, na mesma filosofia da aba Guias: cartões, busca e poucos filtros. O Guia
**não monta nem ensina a build** (sem árvore, equipamentos ou gemas): ele mostra o que o criador publicou e leva ao guia da build
(Mobalytics, Maxroll, vídeo, Path of Building). Do criador, o app mostra só o nome.

Código: `crates/gde-ui/src/screens/builds/mod.rs` (tela) e `crates/gde-core/src/builds.rs` (leitura do catálogo, filtros e
favoritas). Catálogo em `assets/data/builds.json`, embutido no executável; imagens em `assets/builds/`.

**Fora do app em Rust (decisão de 30/11/2026):** os links de perfil dos criadores (canais, perfis em sites de build). Cada
criador fica só com `id` e `name`.

## O que a tela faz

- **Biblioteca:** busca (nome, classe, ascendência, habilidade, resumo e criador; sem acento e sem diferença de maiúscula; cada
  palavra tem de aparecer), **Favoritas** (com a contagem), **Todas** e uma etiqueta por **classe** (só as que existem no
  catálogo). Favoritas, Todas e classe são uma escolha só, e clicar de novo na mesma classe volta para todas. A **ascendência**
  aparece só depois de escolher uma classe com mais de uma ascendência. Depois, **finalidade** (League Start, Endgame) e
  **idioma do guia** (Português, Inglês). "Limpar filtros" aparece quando há algum filtro ligado. Grade de 2 colunas; 1 quando a
  janela fica estreita.
- **Cartão:** uma faixa do alto da imagem (onde fica o rosto do personagem), estrela de favorita, classe · ascendência, nome,
  resumo, etiquetas (finalidade e idioma), o nome do criador e "Ver build →". Sem imagem, o ícone da classe.
- **Detalhes:** barra fixa com "Voltar às builds" e o botão de favorita; a imagem inteira; classe · ascendência, nome, etiquetas,
  resumo; a linha de estado (se informada); as características preenchidas (habilidade principal, estilo de jogo, dano
  principal, investimento inicial, dificuldade); os **links da build** (cada um abre no navegador); e "Build criada por" com o
  nome do criador, sem link.
- **Favoritas** ficam só neste computador, no arquivo `builds-favoritas.json` da pasta de dados (`~/.config/guia-do-exilado/`,
  ou a de `GDE_USER_DATA`). As do app 0.6.0 ficavam no `localStorage` do Electron e não vêm para cá. Com alguma favorita, a aba
  já abre nelas.
- O app só abre endereço que está no catálogo, e só `https` (teste `so_abre_link_do_catalogo`; quem abre é o navegador padrão do sistema).
- **Não conferido:** a aba usada com a mão (só foi vista em captura, nos dois idiomas e em três tamanhos) e os links abrindo
  no navegador.

## Como cadastrar uma build

Editar `assets/data/builds.json` (não precisa mexer em código, a não ser para imagem nova). Dois blocos: `creators` e `builds`.

```json
{ "id": "deadrabb1t", "name": "DEADRABB1T" }
```

```json
{
  "id": "chaos-dot-lich", "name": "Chaos DoT Lich", "class": "Witch", "ascendancy": "Lich", "skill": "Contagion",
  "summary": "Uma frase curta.", "summaryEn": "One short sentence.", "purposes": ["league-start", "endgame"], "languages": ["en"],
  "creator": "deadrabb1t", "image": "builds/lich.webp",
  "links": [
    { "type": "mobalytics", "label": "Guia de leveling", "labelEn": "Leveling guide", "url": "https://…" },
    { "type": "mobalytics", "label": "Guia de endgame", "labelEn": "Endgame guide", "url": "https://…" }
  ],
  "status": "current", "league": "0.5.5",
  "playstyle": "Projéteis", "damage": "Cold Damage", "investment": "Baixo", "difficulty": "Iniciante", "difficultyEn": "Beginner"
}
```

- **Criador:** só `id` e `name`. Qualquer outro campo é ignorado na leitura e não entra no app (o arquivo de hoje ainda traz
  endereços de perfil herdados da 0.6.0; os testes `o_criador_nao_traz_link_de_perfil` e `o_criador_aparece_sem_link` garantem
  que nenhum chega à tela).
- `links` é uma lista (uma build pode ter vários guias, como leveling e endgame), com até 8 links. `type`: `mobalytics`,
  `maxroll`, `video` ou `pob`; outro tipo é descartado. `label` é o texto extra do botão ("Mobalytics · Guia de leveling").
- **Links só `https://`**, sem espaço: o resto é descartado na leitura. Letra com acento vira o escape do navegador
  (`ç` → `%C3%A7`), porque o sistema só abre endereço ASCII (`crates/gde-platform/src/system.rs`); aspas, `<`, `>`, `{`, `}`,
  `|`, `\` e crase, que ele também recusa, descartam o link já na leitura (desde 02/12/2026; antes o link com acento aparecia
  e não abria).
- Versões em inglês: `summaryEn`, `difficultyEn` e `labelEn` nos links. Todo link com `label` precisa do `labelEn` (o teste
  `todo_rotulo_de_link_tem_o_ingles` cobra; sem ele, a interface em inglês mostrava "Video · por J_Macc"). `playstyle`, `damage` e `investment` não têm versão em
  inglês: aparecem como estão escritos, nos dois idiomas da interface.
- Campos opcionais (`status`, `league`, `playstyle`, `damage`, `investment`, `difficulty`): se estiverem vazios, **não aparecem**
  na tela. Com `league` e sem `status`, a página mostra só "Guia para a versão X". `status`: `current` (atualizada para a liga
  atual), `waiting` (aguardando atualização) ou `old` (liga anterior): quem decide é o mantenedor, o app nunca afirma sozinho
  que uma build "ainda funciona".
- `purposes`: `league-start` e `endgame`. `languages`: idiomas dos guias do criador para aquela build (`pt-BR`, `en`). Vazio = a
  build não aparece nos filtros de idioma. Valor desconhecido é ignorado.
- `image` é um caminho de dentro do app (`builds/<nome>.webp`, arquivo em `assets/builds/`). Só letras, números e `_-./`, sem
  `..` e sem endereço externo; caminho recusado vira o ícone da classe. **Imagem nova precisa entrar na lista `PICTURES` de
  `crates/gde-ui/src/screens/builds/mod.rs`** (o teste `toda_imagem_das_builds_esta_embutida` quebra se faltar). No cartão sai
  uma faixa do alto da imagem (`TOP`, no mesmo arquivo); nos detalhes, a imagem inteira. Qualquer imagem serve.
- Textos são limpos e cortados no tamanho (nome 80 letras, resumo 240, rótulo de link e características 60). Build sem `id`
  ou sem `name` não entra. Arquivo que não abre deixa a aba vazia, sem derrubar o app (o teste `o_catalogo_embutido_abre` não
  deixa isso chegar a ser publicado).
- Nomes de classe, ascendência e habilidade em **inglês oficial** (como no jogo). Mostrar no idioma do jogo ainda não foi feito.
- Depois de editar: `cargo test -p gde-core builds` e `cargo test -p gde-ui builds`, e conferir cartão e detalhes em captura
  (`cargo run -p gde-ui --example guias -- <pasta>` desenha a biblioteca e a página da Chaos DoT Lich; para outra build, a mão
  no app ou `GDE_USER_DATA=<pasta> GDE_SNAPSHOT_DIR=<pasta> GDE_TAB=builds cargo run`). Alguns testes usam o catálogo de hoje
  (as duas builds da Witch, "nenhuma build em português", em `crates/gde-core/src/builds.rs`): build nova pode pedir ajuste
  neles. Registrar a mudança em [../releases/EM_DESENVOLVIMENTO.md](../releases/EM_DESENVOLVIMENTO.md).

## Builds cadastradas (30/11/2026)

| Build | Classe · ascendência | Criador (onde está o guia) | Idioma |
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
não foi preenchido (quem decide é o mantenedor). **Vídeos (30/11/2026):** cada build tem o vídeo do criador (link `video`).
**Atenção:** o vídeo da Oil Barrage Martial Artist é do **J_Macc**, não do Peuget2 (autor do guia no Mobalytics): o botão diz
"Vídeo · por J_Macc". Trocar por um vídeo do Peuget2 se existir.
Atenção: o Grim Pillars é mais difícil de conseguir no evento Forbidden Rites (a própria página avisa).

## Imagens: arte oficial das ascendências

Cada cartão usa a arte oficial da **ascendência** (`assets/builds/<ascendência>.webp`, 1000×1000, círculo com fundo transparente; créditos
em `NOTICE.md`). Origem: `https://cdn.poe2db.tw/image/Art/2DArt/BaseClassIllustrations/<nome>.webp`, onde o nome varia (`DeadeyeAscendancy`,
`GemlingAscendancy`, `TacticianAscendancy`, `MartialArtistIllustration`, `DiscipleoftheDjinnAscendancy`, `LichAscendancy`,
`LichAbyssalAscendancy`, `OracleAscendancy`): conferir o nome exato no HTML da página da ascendência no PoE2DB (procurar por
"BaseClassIllustrations"). Baixar para uma pasta isolada, conferir que é WebP, encolher, guardar em `assets/builds/` e pôr na lista
`PICTURES` (ver acima). O PoE2DB entrega 1500×1500; a página da build usa 435 px de altura com o Windows a 100% e 870 a 200%, então
a imagem vai com 1000×1000, pelo `cwebp` (libwebp), que grava com perda (o `image` do app só grava sem perda, e o arquivo sairia
maior; ver [OTIMIZACAO.md](../OTIMIZACAO.md), 10/12/2026):

```bash
cwebp -q 80 -m 6 -sharp_yuv -alpha_q 100 -metadata none -resize 1000 1000 <baixada>.webp -o assets/builds/<ascendência>.webp
``` Podem ser trocadas por arte própria da build (campo `image`). Toda imagem da lista vai dentro do executável, então
só entra na lista a que alguma build usa (o teste `toda_imagem_das_builds_esta_embutida` cobra). A `deadeye.webp` fica na pasta,
fora da lista, até uma build de Deadeye entrar.

## Decisão: catálogo empacotado ou JSON no GitHub?

Foi sugerido guardar o catálogo num JSON no GitHub para atualizar sem lançar versão. **Decisão (30/11/2026): começar empacotado**, pelos motivos:
as builds mudam pouco, o app funciona offline, não cria uma nova leitura de rede (e uma nova linha na política de privacidade) e o
conteúdo não depende de ninguém ter permissão no repositório. O formato é o mesmo, então dá para ligar a atualização remota depois.

Se ligar depois (quando houver vários criadores ou builds mudando toda liga), fazer assim: ler `builds.json` da `main` (ou de um Worker),
**validar tudo** com a mesma conferência de hoje (`Catalog::from`, em `crates/gde-core/src/builds.rs`: só https, tamanhos limitados,
imagem só de dentro do app — e, como as imagens são embutidas, só as que já estão na lista `PICTURES`), guardar a última cópia boa em
disco, cair no catálogo empacotado se a rede falhar, campo `version` para recusar formato que o app não entende (hoje a leitura o
ignora), pôr o host na lista fechada do `gde-net` e atualizar o [PRIVACIDADE.md](../PRIVACIDADE.md). Risco a lembrar: quem puder
editar o arquivo remoto controla os links que o app abre, então só o mantenedor deve ter acesso de escrita e pull requests de
criadores precisam ser revisados ([REGRAS.md](../REGRAS.md), seção 9).
