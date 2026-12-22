# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.24](v0.9.24.md): a checagem de 22/12/2026. Conferida pelos testes e pela captura da bancada, **não dentro
do jogo**.

## Novo

- **Craft: 23 soquetáveis a mais em 11 classes de arma** (arcos, bestas, adagas, maças, espadas, bordões, lanças,
  talismãs e armadilhas): os núcleos d'alma de Jiquani, os ídolos do Mártir, do Fariseu e do Adulador, as runas de
  Aldur (Paixão, Sopro, Ira e Traição), a Runa da Libertação, a Runa da Vitalidade e o Poder de Thrud, que o PoE2DB
  agora lista para essas classes. As varinhas e os cajados já os tinham.
- **2 nomes em português** que apareciam em inglês: a gema Reflection (Reflexão) e o único Echo of Kalandra (Eco de
  Kalandra).

## Corrigido (para quem mantém o app)

- **O importador do Craft voltou a ler o PoE2DB**, que em 22/12/2026 mudou as páginas: os soquetáveis vêm numa lista por
  tipo, e o `Code` das essências sumiu. Sem o conserto, a próxima importação deixaria as classes sem nenhuma runa e as
  armadilhas sem o português de 8 essências e 5 ligas.
