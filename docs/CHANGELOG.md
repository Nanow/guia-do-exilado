# Histórico de entregas

Movido do `STATUS.md`. Notas completas de cada versão em `releases/`; detalhes técnicos de 0.4.10 a 0.5.4 em [releases/NOTAS_TECNICAS_0.4-0.5.md](releases/NOTAS_TECNICAS_0.4-0.5.md).

- **Próxima** (sem número): ver [releases/EM_DESENVOLVIMENTO.md](releases/EM_DESENVOLVIMENTO.md).
- **0.9.5** (09/12/2026): Linux e Windows (em teste). Configurações reorganizadas: cada ajuste num lugar só, em dois grupos (O Guia: Geral, Jogo, Atalhos, Por cima do jogo; Por função: Campanha, Regex, Itens e waystones, PoB2, Preço e trade, Ferramentas) e o Sobre com a versão; as subabas "Ajustes" da Campanha, da Regex e dos Mapas viraram um botão "Ajustes" em cada aba, com o caminho de volta; a liga mora em Jogo, e a Economia ganha "Ver liga" e "Mudar a sua liga…". Busca nas Configurações (Ctrl+F). O cronômetro recomeça sozinho com o personagem recriado. As teclas de fábrica da checagem de preço trocadas (Ctrl+D fica na tela, Ctrl+Alt+D fecha sozinha; quem já usa mantém as suas). Figura do item no Buscar upgrade e correções vindas do projeto de origem (item Normal pela base, cliente em português, a regex copiada junto da busca de mapas, o "+" da Pool do Craft). Nada usado no jogo. Notas em [releases/v0.9.5.md](releases/v0.9.5.md).
- **0.9.4** (09/12/2026): Linux e Windows (em teste). Craft: o Planejador, uma subaba nova ao lado da bancada. O jogador cola o item do jogo (Colar ou Ctrl+V, com o Guia em foco), escolhe os modificadores com o tier mínimo, e o app compara sete receitas por simulação (entre elas a Profanação e o presságio da mesma tag) e acha o próprio melhor caminho, tudo pelos passos; o custo, com as cotações da bancada, fica só de referência, em Divine, Exalted ou Chaos. A lista "Materiais na conta" deixa desmarcar o que não se quer usar (o Homogenising, o Erasure, o Annulment de lado e o Whittling começam desmarcados). Tags coloridas dos modificadores na busca, nos alvos e na pool da bancada; "Abrir na bancada" com um craft de exemplo. Aba PoB2 com a interface nova: a faixa da build no topo (números, resistências, "Trocar build"), o "Antes de começar" sem PoB2 ou sem build, o Comparar em duas colunas com a figura do item e os últimos comparados, e o Buscar upgrade com os slots da build em grade; as contas não mudam. Nada usado no jogo. Notas em [releases/v0.9.4.md](releases/v0.9.4.md).
- **0.9.3** (08/12/2026): Linux e Windows (em teste). Craft: um modificador de essência ou de Alloy por item, como na 0.5; os encaixes pela base; o nível mínimo das moedas Greater e Perfect sem tirar tipo da pool; as cotações renovadas a cada 30 min e defeitos da bancada. Checagem de preço: a gema bruta vai ao câmbio. Janela com o botão de maximizar e os botões sempre inteiros; "Precisa de ajuda?" com o GitHub do projeto na Ajuda. Notas em [releases/v0.9.3.md](releases/v0.9.3.md).
- **0.9.2** (07/12/2026): Linux e Windows (em teste). Mapas: três modificadores que não rolam mais na 0.5 saíram da regex e da busca no site de trade (com um deles marcado, a busca achava 0 pedras-guia); o "Trade ↗" do câmbio volta a abrir a busca no site; "Encaixes" ("Sockets"), o nome do jogo, no lugar de "soquete"; no Windows, o menu de macros e de regex não fecha com outro programa na frente. Notas em [releases/v0.9.2.md](releases/v0.9.2.md).
- **0.9.1** (06/12/2026, publicada em 07/12/2026): Linux e Windows (em teste). Na checagem de preço travada (`Ctrl+Alt+D`), um clique no número abre o campo para digitar; a janela principal muda de tamanho pelas bordas; no Windows, a primeira versão que a 0.9.0 pode baixar sozinha. Notas em [releases/v0.9.1.md](releases/v0.9.1.md).
- **0.9.0** (06/12/2026): Linux e, pela primeira vez, **Windows**, em teste (`-portatil.exe` e `-instalador.exe`). Aba PoB2: compara um item com a build do Path of Building 2 instalado e busca upgrades no site de trade, simulando cada anúncio; figura do item na janela de preço; a pasta do jogo nas Configurações quando o Guia não a acha. Notas em [releases/v0.9.0.md](releases/v0.9.0.md).
- **0.8.0** (04/12/2026): só Linux. Mapas buscam no site de trade com os critérios da regex; checagem de preço com tudo marcado no `Ctrl+D` e os modificadores por tipo; ícone novo em vetor; overlays em janela comum onde não há `wlr-layer-shell` (GNOME, nunca testado lá); um valor estranho no `config.json` não leva mais a config inteira ao padrão. Notas em [releases/v0.8.0.md](releases/v0.8.0.md).
- **0.7.0** (03/12/2026): a primeira do app em **Rust**, só Linux (`.AppImage`, `.deb`, `.rpm`, `.tar.gz`). Craft em aba própria e fora do BETA, overlays redesenhados, checagem de preço com ícones e nomes em português e menos memória; Guias e Builds ocultas. Notas em [releases/v0.7.0.md](releases/v0.7.0.md).
- **0.6.0** (publicada, 30/11/2026): Simulador de Craft (BETA), app completo em português e inglês, tela de abertura transparente, ícones e imagens dentro do app, botão ! de problemas (administrador, atalho recusado, jogo não encontrado) e grande redução de memória. Notas em [releases/v0.6.0.md](releases/v0.6.0.md).
- **0.5.5** (publicada, 30/11/2026): aba Builds, Central de ajuda e engrenagem, aba Guias redesenhada com 3 guias novos, Discord no rodapé, selo da live corrigido (Cloudflare), F6 mais rápido e revisão completa de segurança e das regras da GGG. Notas em [releases/v0.5.5.md](releases/v0.5.5.md).
- **0.5.4** (publicada, 30/11/2026): auditoria GGG, detecção do jogo em cascata, aviso de atalho recusado, itens em português, F6 mais rápido. Notas em [releases/v0.5.4.md](releases/v0.5.4.md).
- **0.5.3** (publicada, 29/11/2026): checagem de preço completa, Regex e Mapas redesenhados, overlays padronizados.
- **0.5.0 a 0.5.2** (publicadas, 28–29/11/2026): Ferramentas, Economia, Mapas, Guias, nomes do jogo em português, OBS ao vivo sem imagens (notas em `docs/releases/`).
- **0.4.9 a 0.4.18**: números intermediários, sem Release própria (reunidos nas versões seguintes).

- **0.4.8** (no GitHub, sem Release): checagem de preço, ajustes finos da janela (faixa categoria/base, Trade em destaque, tiers T1 amarelo
  / T2 verde / T3 dourado, waystone sem nome nem iLvl, até 20 anúncios), correção dos limites de taxa por regra, foco do jogo preservado, overlays
  100% = antigo 80% (config v8). Junto, o que estava em 0.4.4 abaixo.
- **0.4.4 (agrupada na 0.4.8)**: Configurações refeitas com menu lateral e textos curtos; padrão visual único para telas de
  ajustes (`.set-row`, `.set-label`, `.set-ctrl`, `.set-group` em `styles.scss`), usado também em Campanha/Regex/Mapas › Ajustes;
  abas internas únicas (`.subtabs`, com ícones, em Campanha/Regex/Mapas) e margem lateral única (`--page-x`); textos do HUD e dos
  menus mais claros; escala de texto (`--fs-*`) e texto secundário mais claro; opção do selo do canal removida; "Tamanho dos overlays" saiu da
  Campanha e foi para Configurações › Overlays.

- **0.4.3** (publicada; inclui 0.3.9 a 0.4.3)
  - Campanha e Atos unificadas; Progressão em duas colunas com a paisagem do ato e faixa de progresso; Recompensas com os 32 bônus; Desempenho com fontes maiores.
  - Títulos repetidos removidos das páginas.
  - Regex "Criar" refeita (tudo visível, ícones, espadas/machados/armadilhas, "Marcar todas"); "Meus RegEx".
  - Menu rápido de regex só no estilo compacto, maior e sempre no mouse; menu de macros no mesmo padrão; aba Macros refeita.
  - Ajustes de cada função nas próprias abas; Configurações só com o geral; Segurança e Sobre reescritos.
- **0.3.8** (publicada): Map-info com caveiras/estrelas e abas; Regex minimalista; menu rápido F6; respawn e troca de personagem; opcional por área; dica do vendedor e recompensas de chefes no HUD; HUD sem `forward`; tamanho do texto do app; `publish-release.ps1` envia cópia do EXE.
- **0.3.5**: link do OBS que espelha as janelas do Guia (servidor local em 127.0.0.1 com chave).
- **0.3.4**: guia sem rascunho (Ato 4 e Interlúdios com chefes).
- **0.3.3**: abas Profit Calculator e Craft ("em breve"); selo Twitch/YouTube no rodapé; sem SignPath (o autor envia os EXEs à Microsoft); `release.yml` é só build manual de conferência.
- **0.3.2**: layout com navegação no topo; HUD e popups escalam com a resolução; segurar ESC abre o Guia; ícone na bandeja; atalhos padrão F5/F3.
- **0.3.0**: regex de vendedor; recompensas oficiais das missões (poe2db); morte não avança o guia.
- **0.2.0**: atualizador automático; chat macros; idioma do app e nomes do jogo (EN/PT).
- **0.1.0**: Act Tracker, HUD, cronômetro e CSV; Regex; Item info com omnikey; Map-info.
