# Proposta: como organizar documentos, regras e skills

> **Histórico, do app em Electron.** A proposta é de 30/11/2026, anterior ao porte para Rust. Os caminhos, os comandos
> (`ng build`, `dist:teste`, `check:i18n`) e as skills citados aqui são daquele app. A organização dos documentos que vale
> hoje está no [STATUS.md](STATUS.md), em "Onde está cada coisa".

Análise de 30/11/2026, **aplicada no mesmo dia** (com os ajustes listados abaixo). O diagnóstico (seções 1 e 2) descreve o estado *antes*
da reorganização; a estrutura em vigor está no topo do [STATUS.md](STATUS.md).

## 0. O que foi aplicado e no que difere da proposta

- `STATUS.md` caiu de ~230 para ~65 linhas. O texto foi **movido sem reescrever** para: `releases/EM_DESENVOLVIMENTO.md` (só o que ainda
  não saiu), `releases/NOTAS_TECNICAS_0.4-0.5.md` (as notas dos blocos `>` já publicados, 14 blocos), `TESTES_PENDENTES.md`,
  `migracao-exile-ui.md`, `CHANGELOG.md`, `LIMITACOES.md` e `funcionalidades/` (`visao-por-aba`, `checagem-preco`, `guide-engine`).
- **Diferenças da proposta:** as notas já publicadas não são "em desenvolvimento", então foram para `NOTAS_TECNICAS_0.4-0.5.md` e só a
  nota pós-0.5.4 ficou em `EM_DESENVOLVIMENTO.md`; `LIMITACOES.md` ficou em `docs/` (um arquivo, em vez de uma seção por assunto);
  não criei `regex.md`, `mapas.md`, `ferramentas-e-economia.md`, `overlays-obs-atalhos.md` nem `idioma-do-jogo.md` porque não havia texto
  próprio para mover (a visão por aba cobre isso; criar quando houver o que dizer); `funcionalidades/guias.md` é novo (como criar um guia).
- `CLAUDE.md` (`claude.md`) ficou curto, com o índice "quando ler o quê"; o briefing original foi movido para `BRIEFING_INICIAL.md`.
- Removidos do "Próximos passos" por estarem velhos: "Corrigir o que aparecer nos testes da 0.4.3". Atualizados: checagem de preço
  (saiu na 0.5.3) e alarme/notas (feitos na 0.4.12).
- Skills criadas em `.claude/skills/`: `entrega` e `novo-guia`. As outras (`publicar-versao`, `auditoria-ggg`, `testar-sem-jogo`) ficam
  para quando surgir a necessidade.
- Memória do assistente atualizada (tom dos guias; fato "última Release" tirado da memória do EXE).



## 1. Diagnóstico

Tamanho atual (bytes): `STATUS.md` 31 564 · `ESTUDO_PRICE_CHECK.md` 11 972 · `ARQUITETURA.md` 9 977 · `SEGURANCA.md` 8 812 ·
`REGRAS.md` 7 932 · `POLITICAS_GGG.md` 7 472 · `CLAUDE.md` 3 025. Total ≈ 90 KB, dos quais **o STATUS é mais de um terço**.

O `CLAUDE.md` manda todo chat novo ler o STATUS primeiro. Hoje isso custa ~9 mil tokens antes de qualquer trabalho, e a maior parte
não serve para retomar: é histórico.

O STATUS mistura sete coisas com ritmos de mudança diferentes:

| O que há dentro | Linhas | Problema |
| --- | --- | --- |
| Notas "Em desenvolvimento (após a 0.x)" em blocos `>` (26 blocos) | 5–53 | Repete o que vai para `docs/releases/`; cresce a cada entrega; é o maior pedaço |
| Para retomar rápido | 55–67 | **É o que um chat novo precisa.** Está enterrado depois do histórico |
| Bugs em investigação | 69–80 | Útil, curto |
| Falta o autor testar no jogo | 82–99 | Lista que só cresce; itens de versões antigas misturados com os novos |
| Tabela de migração do Exile-UI | 101–121 | Estável, consulta ocasional |
| Descrições por aba, Checagem de preço, regras do GuideEngine, Limitações | 123–186 | É documentação de funcionalidade, não "estado" |
| Próximos passos e Histórico de entregas | 188–232 | O histórico duplica `docs/releases/`; os próximos passos têm itens numerados "0a, 0b, 0, 1…" fora de ordem |

Outros sintomas:

- **Informação velha convivendo com a nova.** "Checagem de preço (novo, não publicado)" saiu na 0.5.3; o item "Corrigir o que aparecer
  nos testes da 0.4.3" ainda está nos próximos passos; a memória dizia "v0.4.10 é a última" (corrigido hoje).
- **Regras repetidas em três lugares:** `CLAUDE.md`, `REGRAS.md` (seção 8) e a memória do assistente (EXE de teste, versão só quando
  o autor pedir, nome público do autor).
- **Procedimentos escritos como prosa.** "Após cada entrega…", "Fluxo: varredura de privacidade → commit → push → script" e o checklist
  da GGG são receitas. Hoje dependem de o assistente reler e interpretar.
- `REGRAS.md` seção 7 lista os documentos à mão: vai desatualizar a cada arquivo novo.

## 2. Princípio

Separar por **como a informação envelhece e quem a usa**:

1. **Estado** (muda a cada entrega): pequeno, sempre lido.
2. **Funcionalidade** (muda quando a funcionalidade muda): um arquivo por assunto, lido só quando se mexe nele.
3. **Histórico** (só cresce): nunca lido por padrão.
4. **Regras** (quase não mudam): curtas, sempre à mão.
5. **Procedimentos** (receitas repetidas): viram skills.

## 3. Estrutura proposta

```
CLAUDE.md                     ≤ 40 linhas: o que é o projeto + índice "quando ler o quê" + 8 regras que valem sempre
docs/
  STATUS.md                   ≤ 60 linhas: Para retomar rápido, bugs abertos, próximos passos (ordem real)
  TESTES_PENDENTES.md         só o que o autor ainda precisa conferir no jogo, agrupado por versão (apagar o que já foi confirmado)
  CHANGELOG.md                histórico de entregas (1 linha por versão, link para releases/)
  releases/
    EM_DESENVOLVIMENTO.md     as 26 notas "após a 0.x" saem do STATUS e ficam aqui; viram a nota da próxima versão
    vX.Y.Z.md                 como hoje
  funcionalidades/
    campanha-e-guideengine.md   (regras do GuideEngine, dados, recompensas)
    regex.md                    (Criar, Biblioteca, Meus RegEx, F6, limite de 250, cliente em inglês)
    mapas.md                    (critérios, busca rápida, perfis, histórico)
    checagem-preco.md           (conteúdo hoje no STATUS + ESTUDO_PRICE_CHECK.md como anexo)
    ferramentas-e-economia.md
    guias.md                    (como criar um guia, tipos de bloco, categorias, tom de escrita, fontes)
    overlays-obs-atalhos.md
    idioma-do-jogo.md           (item-lang, nomes em português, escala de texto)
  migracao-exile-ui.md        a tabela de migração
  ARQUITETURA.md  REGRAS.md  SEGURANCA.md  PRIVACIDADE.md  POLITICAS_GGG.md   continuam, com ajustes pequenos
```

Regra de ouro: **STATUS nunca passa de ~70 linhas.** Se crescer, algo está no lugar errado.

## 4. Skills do projeto (`.claude/skills/<nome>/SKILL.md`)

Skills servem para **procedimentos**; fatos ficam nos documentos. Candidatas, da mais útil para a menos:

| Skill | Faz | Quando dispara |
| --- | --- | --- |
| `entrega` | Atualiza STATUS, `EM_DESENVOLVIMENTO.md` e TESTES_PENDENTES; roda `ng build`; gera `dist:teste`; **confere o log do build e a data dos arquivos** (hoje o portátil ficou velho sem aviso, porque só se lia o fim do log); informa os caminhos | Depois de qualquer mudança no app |
| `novo-guia` | Pesquisa, escreve `core/guides/<id>.ts`, registra em `guides-index.ts`, escolhe categoria/dificuldade, cuida da capa, confere a busca e o leitor no navegador. Já leva o **tom do autor** (ver §5) | "Crie um guia sobre X" |
| `publicar-versao` | Varredura de privacidade → `git fetch` → commit com a identidade do autor → push → **só depois** `publish-release.ps1`. Só dispara quando o autor digita o comando (efeito externo) | Autor pede uma versão |
| `auditoria-ggg` | Checklist da seção 6 do POLITICAS_GGG sobre o diff atual, em linguagem simples | Antes de função que mexe em teclas, área de transferência, rede ou overlay |
| `testar-sem-jogo` | Capturas com `GDE_SNAPSHOT_*`, simulação do GuideEngine, navegador de teste; lembra de dizer o que não foi testado no jogo | Antes de entregar |

Não vale criar skill para: regras de visual (`--fs-*`, `.set-*`, cores) e idioma. São **regras de consulta**, não receitas; ficam em
`REGRAS.md` (ou, se a versão do Claude Code suportar, em `.claude/rules/` com escopo por pasta, para só carregarem ao editar `src/`).

## 5. Memória do assistente (o que guardar e o que não)

Guardar só o que **não está no repositório**: preferências do autor e correções de rumo.

- Já existem: EXE de teste sem subir versão; política de versões/Releases; português do Brasil; pseudônimo do autor.
- **Novo (criado hoje):** tom dos guias (amigável, curto, direto ao ponto; não ensinar sintaxe de regex; mostrar exemplos e como fazer no
  próprio app).
- **Corrigir:** a memória "sempre-gerar-exe" ainda dizia "última Release: v0.4.10". Fato que envelhece não deve morar na memória: ela
  deve apontar para o STATUS.

## 6. Ordem de execução sugerida (uma sessão, ~1 h, sem mexer em código)

1. Criar `releases/EM_DESENVOLVIMENTO.md` e **mover** (não reescrever) os blocos `>` do STATUS. Conferir contagem de linhas antes/depois.
2. Mover tabela de migração, Checagem de preço, regras do GuideEngine e Limitações para `funcionalidades/` e `migracao-exile-ui.md`.
3. Mover o histórico para `CHANGELOG.md`; apagar duplicatas com `releases/` só depois de conferir.
4. Separar `TESTES_PENDENTES.md`; perguntar ao autor o que já foi confirmado e apagar.
5. Reescrever o STATUS enxuto e o `CLAUDE.md` com o índice "quando ler o quê".
6. Atualizar `REGRAS.md` seção 7 (lista de documentos) e os links quebrados (`grep -rn "STATUS.md#"`, links relativos).
7. Criar as skills `entrega` e `novo-guia` primeiro (as duas que mais se repetem); as outras quando surgir a necessidade.

## 7. Riscos e cuidados

- **Mover, não resumir.** Resumir apaga decisões ("o autor decidiu em 29/11 que imagens da GGG podem ser usadas"). Primeiro move, depois enxuga.
- **Links:** vários documentos apontam para seções do STATUS; conferir depois de mover.
- **Não exagerar na fragmentação.** Arquivo com menos de ~30 linhas que ninguém abre sozinho deve ficar junto de outro.
- **Skill demais atrapalha:** cada skill listada ocupa espaço no contexto. Começar com duas.
- Fazer a reorganização **antes** de publicar a próxima versão, para a nota da versão já sair de `EM_DESENVOLVIMENTO.md`.
