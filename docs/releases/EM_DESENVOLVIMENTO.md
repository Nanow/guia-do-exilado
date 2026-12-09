# Em desenvolvimento (sem número de versão)

Notas do que já está no código mas ainda não saiu numa versão. Quando o mantenedor pedir a próxima versão, estas notas viram o `vX.Y.Z.md` e este arquivo é esvaziado.

Depois da [0.9.5](v0.9.5.md):

- **Para quem contribui (nada muda para o jogador):** o código da interface que juntava tudo num arquivo só
  (`app.rs`) foi dividido por assunto, e as regras do jogo ganharam pastas (Craft, preço, PoB2, item, mapas, regex).
  Detalhes em [ARQUITETURA.md](../ARQUITETURA.md), "Revisão de 09/12/2026".
