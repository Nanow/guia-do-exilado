# Regras do projeto

Valem para qualquer pessoa (ou IA) que contribua com o Guia do Exilado.

## 1. Mantenedor e privacidade

- O projeto é mantido por **Nanow** desde 02/12/2026, no repositório `github.com/Nanow/guia-do-exilado`.
- **Nunca** colocar nome real, e-mail pessoal, caminhos de pasta do usuário (`/home/...`, `C:\Users\...`) ou qualquer dado
  pessoal em código, commits, issues, releases, documentação **ou binário**. O `cargo xtask pacotes` compila trocando
  os caminhos da pasta pessoal por neutros e recusa empacotar se sobrar algum; build de release feito à mão não tem essa
  proteção.
- Commits usam a identidade git do mantenedor.
- O `debug.log` não guarda tecla, conteúdo da área de transferência, texto de item nem título de janela que não seja o jogo
  (ver [SEGURANCA.md](SEGURANCA.md)).

## 1.1 Git e releases

- Commit e push **só quando o mantenedor pedir**: o trabalho fica local e sobe em lotes.
- **Versão nova só quando o mantenedor pedir.** O número fica em `version`, no `[workspace.package]` do `Cargo.toml`.
- Os pacotes saem de `cargo xtask pacotes` (`.deb`, `.rpm`, AppImage, `.tar.gz` e `SHA256SUMS` em `dist/`; com
  `--sistema windows`, o `-portatil.exe` e o `-instalador.exe`). O atualizador exige o SHA-256 que o GitHub publica para
  cada arquivo da Release, e acha o seu pelo nome (`crates/gde-net/src/updater.rs`): se trocar o nome de um pacote, troque
  lá também. Só se trocam sozinhos o AppImage e, no Windows, o portátil e o instalado.
- O atualizador lê a última Release **deste** repositório (o `REPO` de `crates/gde-net/src/updater.rs`). Trocar o
  repositório de lugar exige trocar essa linha.
- **Publicar uma versão** passa pelo `.github/workflows/release.yml`, que cria a Release só como **rascunho**:
  1. Subir `version` no `[workspace.package]` do `Cargo.toml` e rodar `cargo update --workspace` (o `Cargo.lock` acompanha).
  2. Passar as notas de `docs/releases/EM_DESENVOLVIMENTO.md` para `docs/releases/vX.Y.Z.md` e esvaziar o primeiro. O
     atualizador mostra o começo delas na tela.
  3. Commit no `main` e push.
  4. `git tag vX.Y.Z` e `git push origin vX.Y.Z`. O workflow confere a tag (versão igual à do `Cargo.toml`, `Cargo.lock`
     atualizado, notas existindo, commit no `main`), roda a CI do Linux e a do Windows inteiras e cria o rascunho com os
     seis pacotes (os quatro do Linux, o `-portatil.exe` e o `-instalador.exe`) e um `SHA256SUMS` só. Se uma das duas
     falhar, não sai rascunho: para conferir o Windows antes da tag, rodar o workflow "Windows" à mão (Run workflow).
  5. Conferir o rascunho em Releases e clicar em **Publish release**. Só então o atualizador enxerga a versão.

  Se a conferência da tag falhar, nada foi compilado: apagar a tag (`git push origin :refs/tags/vX.Y.Z` e
  `git tag -d vX.Y.Z`), corrigir e repetir o passo 4. Release já publicada o workflow não toca.

## 2. Anti-cheat e política da GGG

Detalhes em [SEGURANCA.md](SEGURANCA.md) e [POLITICAS_GGG.md](POLITICAS_GGG.md). Resumo:

- Pode: ler o `Client.txt`, ler a área de transferência depois de uma cópia feita no jogo, ver qual janela está na frente,
  desenhar janelas próprias por cima do jogo.
- Não pode: ler/escrever memória do jogo, abrir o processo do jogo, injetar código, capturar a tela/OCR, automatizar ações no
  servidor.
- Simular teclas só no padrão "uma tecla do jogador = uma ação local" (ex.: omnikey → Ctrl+Alt+C), sempre com o PoE 2 em foco,
  documentado e com opção de desligar.
- Atalhos só valem com o PoE 2 em foco. No modo evdev: filtrar na hora, só as combinações configuradas, e **nunca** gravar
  tecla em arquivo.

## 3. Créditos e licenças

- Manter o aviso de copyright do Exile-UI (MIT, (c) 2022 Lailloken) e os demais créditos em [NOTICE.md](../NOTICE.md).
- Creditar fontes de dados: Path of Building, poe2db, poe.ninja, Exile-UI.
- O guia da campanha é autoral. Não copiar guias de terceiros sem permissão explícita.
- Dependência nova só com licença compatível com a MIT. O crate `cosmic-protocols` é GPL-3.0 e não entra: se as ligações do
  COSMIC forem necessárias, elas são geradas do XML (licença permissiva) com `wayland-scanner`.

## 4. Idioma e texto

- **Tudo em português E em inglês**: interface, guias, campanha, builds, mensagens de erro e da bandeja. Todo texto visível
  vai nos dicionários (`assets/i18n/pt-BR.lang` e `en.lang`, e os pares por área em `assets/i18n/app/`), com a mesma chave e
  os mesmos `{parâmetros}` nos dois. **Nada de texto fixo em português no código**: erro da rede, por exemplo, é um
  `NetError`, e a interface escolhe a frase no dicionário. Os testes `os_dois_dicionarios_tem_as_mesmas_chaves` e
  `chaves_do_porte_entram_nos_dois_idiomas` quebram se um idioma ficar sem uma chave.
- **Idioma do app × idioma do jogo** (Configurações). O idioma do app vale para menus, botões e explicações. O **idioma do
  jogo** (padrão: inglês) vale para **tudo o que é do jogo**: itens, moedas, gemas, modificadores, áreas, chefes, classes,
  raridades e estados. Em inglês, o texto oficial do jogo; em português, o nome oficial em português do PoE2DB, caindo para o
  inglês só quando não existir.
- **Nome do jogo é sempre o oficial do PoE2DB, nunca tradução própria.** Onde procurar: `assets/data/names-pt.json`,
  `assets/data/modificadores.tsv`, `assets/data/map-mods-nomes.tsv`, `assets/data/textos-do-jogo.tsv`, ou o poe2db.tw (`/us/`
  e `/pt/`). Rótulo curto pode **encurtar** o texto oficial, mas só com palavras dele (o teste `os_nomes_usam_as_palavras_do_jogo`
  cobra isso).
- **Termo do jogo dentro de um texto da interface segue o idioma do jogo.** Nos dados, o nome fica em inglês e
  `GameView::localize`/`game_name` traduz. No dicionário, o termo vai marcado (`{game:waystones}`) e o `Dictionary`, criado
  com `.with_game(...)`, escolhe a palavra pela tabela `GAME_WORDS` de `gde-core/src/i18n.rs`. Frase com termo marcado não
  pode depender de gênero ("um waystone" × "uma pedra-guia"): reescrever sem artigo. O teste
  `os_textos_usados_marcam_os_termos_do_jogo` barra termo escrito direto.
- Vocabulário comum (classe, ascendência, modificador, raridade) segue a interface.
- **Ícones e imagens do jogo ficam dentro do app** (`assets/icons/`, embutidos pelo `build.rs`): nada é pedido à internet por
  eles.
- Arquivos sempre em **UTF-8 sem BOM** (o CSV exportado é a exceção, de propósito, para o Excel).

## 4b. Medida e layout

- **Nada de cor ou medida escrita à mão nas telas**: só os tokens do `gde-ui` (`theme.rs`: paleta, escala de texto, fontes,
  cantos, espaçamento). Medida em pixels do desenho, sempre por `Theme::px`; o HUD usa a régua `u()` de `overlays/hud.rs`.
- A janela principal acompanha o tamanho da janela (`Theme::room` diz quanto do desenho cabe).
- Movimento só por `motion` e `ornaments`. Por cima do jogo só existe acontecimento, que toca uma vez e para.

## 5. Design

- Tema escuro, detalhes em cobre/laranja, tipografia serifada (EB Garamond + Cinzel), azul para destaques no HUD.
- Overlays priorizam **legibilidade sobre o jogo**: fundo quase preto, texto claro e grande.
- **Escolher uma entre várias tem a peça certa para cada caso** (`widgets.rs`, desde 10/12/2026): subaba, `subtabs`
  (o fio de cobre); filtro de lista, `filter_pills`; nomes curtos que ninguém troca toda hora, `select`; até umas três
  opções, ou opções que pedem explicação, `radios`; um número pequeno, `plain_stepper`. O seletor de placas lado a lado
  saiu do app a pedido do mantenedor: não voltar com ele.
- Paridade com o app antigo é **função**, não semelhança de pixel: nada de comparar print com o Angular.

## 6. Como testar

No dia a dia, **só os testes e o clippy do que mudou**: o crate e, quando der, o filtro do módulo.

```bash
cargo test -p gde-platform instance
cargo clippy -p gde-platform --all-targets -- -D warnings
```

A bateria inteira (~1.700 testes, e o clippy de todos os crates) roda **só antes de abrir um PR ou de commitar e enviar ao
`main`** (decisão do mantenedor, 03/12/2026):

```bash
cargo test --workspace --tests
cargo clippy --workspace --all-targets -- -D warnings
```

Medido no Windows em 18/12/2026 (8 núcleos, 16 linhas): já compilada, ~8 s, com ~41 s de processador e no máximo ~140 MB de
memória (com o `gde-core` sem otimização e os testes lendo os dados de novo a cada vez, ~22 s e ~131 s); a primeira rodada
depois de compilar leva uns 7 a 10 s a mais (o antivírus examina os executáveis novos). Recompilar depois de mexer no
`gde-core` gasta ~37 s de processador; no relógio, de 24 a 68 s com `CARGO_BUILD_JOBS=4`, boa parte espera do antivírus. A
compilação chega a ~3,4 GB de memória (o `gde-ui` sozinho, ~1,8 GB, medido em 10/12/2026).

Para o computador ficar mais livre, rodar um teste por núcleo de verdade, e não por linha do processador: num de 8 núcleos,
`RUST_TEST_THREADS=8`. O tempo quase não muda (o `gde-core` fica igual, o `gde-ui` vai de 3,0 para 3,5 s) e o processador
gasto cai um quarto. O número é de cada máquina: por isso não está no `.cargo/config.toml`.

Para os testes continuarem leves:

- Teste que passa de 1 s sozinho é quase sempre conta do Craft. Se um novo passar disso, ver se ele repete trabalho caro
  (abrir os mesmos dados ou imagens a cada volta, sortear de novo com a mesma semente, rodar a conta do Planejador com os
  limites do jogador) antes de aceitar.
- Os dados vêm prontos: no `gde-core`, `craft::class_data_once` (uma classe do Craft); no `gde-ui`, `crate::game_data_once`
  (os dados do jogo). Cada um lê uma vez por bateria.
- A simulação do Craft usa só 2 linhas (`TEST_THREADS`, em `craft::plan`), porque o `cargo test` já roda vários testes ao
  mesmo tempo.
- O `gde-core` e as bibliotecas de JSON, regex e imagem compilam otimizados também nos testes; o porquê e os números estão
  no `Cargo.toml`. O `lto = "off"` do `[profile.dev]` faz parte disso: sem ele, recompilar o `gde-core` custa o triplo.

O `--tests` roda os mesmos testes sem ligar os 17 exemplos (`examples/`), que o `cargo test` sozinho liga só para provar que
compilam; quem prova isso é o clippy com `--all-targets`, sem ligar nada. O binário principal (`src/main.rs`) não tem teste e
fica fora da bateria (`test = false` no `Cargo.toml`): antes, ela ligava o app inteiro só para rodar zero testes. Não há teste
em comentário (doctest) no projeto.

- Sem o jogo: `GDE_USER_DATA` (pasta de dados separada) e `GDE_SNAPSHOT_DIR` + `GDE_TAB` (salva um PNG da tela e fecha); os
  exemplos do `gde-ui` desenham cada parte em PNG, sem janela. Ver [ARQUITETURA.md](ARQUITETURA.md).
- Com o jogo: os exemplos do `gde-platform` (`log`, `foco`, `atalhos`) mostram o que o app enxerga.
- Para o Windows, sem Windows: `cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings` (com o
  alvo do `rustup` e o `gcc-mingw-w64-x86-64`), e os testes compilados para Windows rodam no Wine (o do sistema ou o que vem
  com o Proton), numa pasta de Wine só para isso, nunca a do jogo:

  ```bash
  cargo test -p gde-platform --lib --no-run --target x86_64-pc-windows-gnu   # mostra o caminho do .exe de teste
  WINEPREFIX="$HOME/.wine-gde" wine <o .exe de teste> [filtro]
  ```

  O Wine não é o Windows (ele aceita, por exemplo, dois named pipes com o mesmo nome): o que passa lá ainda precisa do
  `windows.yml` num Windows de verdade. Os overlays pela janela comum se conferem no Linux com
  `cargo run -p gde-ui --example overlays -- janela`.
- Toda mudança visível ao jogador deve ser conferida em captura antes da entrega.
- **Dizer sempre o que não foi testado dentro do jogo.**

## 7. Documentos do projeto

O índice ("Onde está cada coisa") fica no [STATUS.md](STATUS.md). Resumo:

- [README.md](../README.md): o que o app faz e como usar. [ARQUITETURA.md](ARQUITETURA.md): como o código é organizado.
- [STATUS.md](STATUS.md): estado atual e próximos passos (**curto**; o resto tem arquivo próprio).
- [TESTES_PENDENTES.md](TESTES_PENDENTES.md) e [LIMITACOES.md](LIMITACOES.md).
- [SEGURANCA.md](SEGURANCA.md), [PRIVACIDADE.md](PRIVACIDADE.md), [POLITICAS_GGG.md](POLITICAS_GGG.md).
- [`empacotamento/linux/LEIA.md`](../empacotamento/linux/LEIA.md): o que cada pacote faz e exige.

**Ao mexer nos documentos:** mover texto em vez de resumir (resumir apaga decisões); não deixar o STATUS crescer; depois de
mover, conferir os links.

## 8. Como trabalhar neste projeto (para qualquer chat ou IA)

- **Idioma**: responder sempre em português do Brasil, em linguagem simples.
- **Não subir nada ao GitHub e não mudar a versão sem o autor pedir.**
- **A regra que paga depois: `gde-core` não conhece iced nem sistema operacional.** Regra do jogo nova entra lá, com teste;
  o que toca sistema entra no `gde-platform`; o que toca a rede, no `gde-net`. O instante, o sorteio e os dados da rede
  entram como parâmetro. **Uma exceção, decidida em 09/12/2026:** as contas longas do Craft (`craft::plan` e
  `craft::optimizer`) olham o relógio só para o prazo e dividem a simulação entre os núcleos. O resultado não depende
  disso (cada craft tem a sua semente; o prazo só corta onde estiver), e os testes usam prazos folgados.
- **O `config.json` é dividido com o app 0.6.0 em Electron.** Chave desconhecida volta intacta, valor estranho cai no padrão,
  números em `f64`, e nada de "consertar" esquisitice que faria os dois divergirem sobre o mesmo arquivo.
- **Dados do jogo**: confirmar no poe2db antes de escrever; não inventar rotas, IDs ou valores. Dizer o que é literal, o que
  foi encurtado e o que não foi conferido.
- **Cada aba guarda os próprios ajustes**; Configurações é só para o que é geral do app (exceções: Atalhos reúne todas as
  teclas e Overlays liga/desliga cada overlay).
- **Compilar com cuidado:** a bateria inteira liga um programa com o iced dentro (o de teste do `gde-ui`) e compila o resto ao
  lado. Com as dependências prontas, ela chega a 1,9 GB de memória (medido em 04/12/2026, com o nosso código só com as linhas
  da depuração, o padrão do `Cargo.toml`). Em máquina com pouca memória, ou com várias compilações em paralelo, usar
  `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_BUILD_JOBS` baixo e um `CARGO_TARGET_DIR` próprio para cada uma.
- **Após cada entrega**, atualizar o [STATUS.md](STATUS.md), o [TESTES_PENDENTES.md](TESTES_PENDENTES.md) e, se mudar a
  estrutura, a [ARQUITETURA.md](ARQUITETURA.md).

## 9. Revisando pull requests de fora (lista para o autor)

Quem não tem permissão no repositório só consegue **propor** (fork + pull request); nada entra sem o autor aceitar. Como o app
se atualiza pelas Releases, o que importa é **ler com atenção antes de aceitar**. Confira, nesta ordem:

1. **Tamanho e assunto:** o que o PR promete bate com o que ele altera? Alterações enormes ou "limpezas" misturadas com funções
   novas são sinal para pedir que o PR seja dividido.
2. **Arquivos de risco** (olhar linha por linha): `crates/gde-platform/` (teclado, envio de tecla, área de transferência, foco,
   arquivos), `crates/gde-net/` (rede e atualizador), `src/main.rs`, `scripts/`, `crates/gde-importar/` (grava em
   `assets/`, que vai embutido no app), `.github/workflows/`, `empacotamento/`,
   `vendor/`, `build.rs`, `Cargo.toml` e `Cargo.lock`.
3. **Dependências novas:** é realmente necessária? Tem muitos downloads, mantenedor conhecido e licença compatível com a MIT?
   Conferir se o `Cargo.lock` só mudou o que devia. Nada de `[patch]` novo sem motivo escrito em `vendor/LEIA.md`.
4. **`unsafe`:** o workspace proíbe. PR que mexa no `unsafe_code = "forbid"` não entra. A única exceção decidida é o
   `gde-win32`, o crate pequeno, só do Windows, da Fase 4 do plano: o `unsafe` fica restrito a ele, cada bloco com o porquê,
   e o resto continua com `forbid`.
5. **Rede e dados:** o PR cria algum acesso à rede, envio de dados ou endereço novo na lista de hosts? Só entra se for claro,
   necessário e declarado em [PRIVACIDADE.md](PRIVACIDADE.md) e [SEGURANCA.md](SEGURANCA.md). Nada de telemetria, contas,
   chaves ou segredos no código.
6. **Regras da GGG** ([POLITICAS_GGG.md](POLITICAS_GGG.md)): nada que leia memória, injete código, abra o processo do jogo,
   capture a tela ou faça OCR; uma tecla do jogador = uma ação. **Em dúvida, não entra.**
7. **Teclado:** nada que grave tecla em arquivo ou log, que use `EVIOCGRAB`, ou que abra dispositivo de entrada sem atalho
   configurado.
8. **Privacidade do autor** (seção 1): nenhum nome real, e-mail, caminho pessoal ou dado de teste pessoal em arquivos,
   capturas ou mensagens de commit.
9. **Créditos e licenças** (seção 3): imagens, textos e dados novos têm origem e licença claras e creditadas.
10. **Padrões do projeto:** textos nos dois idiomas, nomes oficiais do jogo, termo do jogo marcado (seção 4), só tokens do
    `gde-ui` (4b).
11. **Funciona de verdade:** `cargo test --workspace --tests` e `cargo clippy --workspace --all-targets -- -D warnings` limpos, e o app
    aberto. Dizer o que **não** foi testado dentro do jogo.
12. **Workflows de PR de fora:** se o repositório ganhar checagens automáticas, exigir a aprovação do autor antes de rodar o
    código de colaboradores novos (Settings → Actions → General). **O mantenedor recusou a CI por PR em 09/12/2026:** o
    `linux.yml` e o `windows.yml` rodam só à mão e na tag.
13. **Tags e Releases:** o PR não pode mexer em tags nem em Releases.

Decisão do autor sempre vale: pode pedir mudanças, recusar com educação ou aceitar e ajustar depois. Segurança da conta:
manter a **verificação em duas etapas** ligada no GitHub, porque quem controla a conta controla as Releases que o app baixa.
