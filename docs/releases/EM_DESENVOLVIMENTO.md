# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.7.0](v0.7.0.md):

- **Checagem de preço:** o `Ctrl+D` abre com todas as linhas à vista marcadas (pseudo-mods, propriedades e modificadores).
  O `Ctrl+Alt+D` continua como antes, com só os pseudo-mods e as propriedades principais.
- **Checagem de preço:** num item com prefixo ou sufixo, os modificadores vêm num grupo por tipo (Encantamentos,
  Aprimoramentos, Implícitos, Prefixos, Sufixos), com "3 de 3" nos prefixos e sufixos, e as linhas de um modificador
  híbrido juntas.
- **Economia:** o "Atualizado às" do rodapé mostra a hora em que o poe.ninja respondeu, não a do clique em Atualizar.
  O app guarda os preços por 30 min; antes, um clique nesse tempo trazia os mesmos preços com a hora do clique. O aviso
  ao lado diz "Atualização no máximo uma vez a cada 30 min" (antes, "a cada 30 min", como se a aba se atualizasse sozinha).
- **Mapas:** na aba Meus critérios, o botão **Buscar no site de trade** abre o site de trade da GGG com os mesmos critérios
  da busca da RegEx (evitar, querer, caveiras, estrelas e mínimos), na liga e no tipo de anúncio de Configurações → Preço.
  A tela avisa o que o site não consegue repetir: no "pelo menos um", a propriedade procurada junto de modificadores
  fica de fora (o site não faz esse "ou"), e a Item Quantity não tem filtro no site.
- **Config:** um valor estranho no `config.json` não apaga mais a config inteira. Um decimal onde o campo é inteiro (a 0.6.0
  grava o que o JavaScript der) é arredondado; um valor do tipo errado volta ao padrão só daquele campo; uma entrada
  estranha nas notas, no interesse ou nos mínimos dos mapas sai sozinha; e o que nem assim dá para ler leva só a sua seção
  ao padrão. Antes, um valor assim fazia tudo voltar ao padrão e o app regravava por cima. Agora o original fica guardado
  em `config.ilegivel.json` antes de qualquer regravação (também quando o arquivo nem é JSON), e sem essa cópia o app não
  regrava.
- **Atualizador (Windows):** a troca do `.exe` em uso tenta de novo por um instante quando o antivírus ou o OneDrive
  seguram o arquivo. Se o novo não toma o lugar e nem o antigo consegue voltar, nada é apagado: os dois ficam na pasta
  (`.part` e `.old`) e a mensagem diz como voltar a um deles. Antes, o novo era apagado e o app podia ficar sem executável.
- **Site de trade:** o endereço da busca aceita o id comprimido que o site devolve para buscas com grupo "não" ou
  "contagem" (com `-` e `_`). Antes, um id assim era recusado.
