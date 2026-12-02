#!/usr/bin/env python3
"""
Converte os dicionarios TypeScript do app atual (src/app/core/i18n/*.ts)
para o formato .lang lido pelo gde-core.

Formato de saida:  chave = valor     (uma por linha, \n escapado)
As chaves ficam iguais as de hoje, para o port ser mecanico.

Uso: python3 -I scripts/i18n-do-ts.py <pasta-do-app-angular> <pasta-de-saida>
"""
import re
import sys
from pathlib import Path

ENTRADA = re.compile(
    r"""(?:'(?P<k1>(?:[^'\\]|\\.)*)'|"(?P<k2>(?:[^"\\]|\\.)*)")\s*:\s*"""
    r"""(?:'(?P<v1>(?:[^'\\]|\\.)*)'|"(?P<v2>(?:[^"\\]|\\.)*)"|`(?P<v3>(?:[^`\\]|\\.)*)`)\s*,""",
    re.S,
)

FUGAS = {"n": "\n", "t": "\t", "r": "\r", "'": "'", '"': '"', "`": "`", "\\": "\\"}


def tira_fugas(texto: str) -> str:
    saida, i = [], 0
    while i < len(texto):
        c = texto[i]
        if c == "\\" and i + 1 < len(texto):
            prox = texto[i + 1]
            if prox == "u" and i + 5 < len(texto):
                saida.append(chr(int(texto[i + 2 : i + 6], 16)))
                i += 6
                continue
            saida.append(FUGAS.get(prox, prox))
            i += 2
            continue
        saida.append(c)
        i += 1
    return "".join(saida)


def converte(origem: Path, destino: Path, nome: str) -> int:
    texto = origem.read_text(encoding="utf-8")
    # Comentarios de bloco e de linha saem antes, para nao virarem entradas.
    texto = re.sub(r"/\*.*?\*/", "", texto, flags=re.S)
    texto = re.sub(r"^\s*//.*$", "", texto, flags=re.M)
    linhas = [f"# Dicionario {nome} — gerado por scripts/i18n-do-ts.py a partir de {origem.name}."]
    vistas = set()
    for m in ENTRADA.finditer(texto):
        chave = tira_fugas(m.group("k1") if m.group("k1") is not None else m.group("k2"))
        bruto = next(m.group(g) for g in ("v1", "v2", "v3") if m.group(g) is not None)
        valor = tira_fugas(bruto)
        if chave in vistas:
            print(f"  aviso: chave repetida {chave!r} em {origem.name}", file=sys.stderr)
        vistas.add(chave)
        linhas.append(f"{chave} = " + valor.replace("\\", "\\\\").replace("\n", "\\n"))
    destino.write_text("\n".join(linhas) + "\n", encoding="utf-8")
    return len(vistas)


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    app, saida = Path(sys.argv[1]), Path(sys.argv[2])
    saida.mkdir(parents=True, exist_ok=True)
    total = {}
    for arquivo, nome in (("pt-BR.ts", "pt-BR"), ("en.ts", "en")):
        origem = app / "src/app/core/i18n" / arquivo
        if not origem.exists():
            print(f"nao achei {origem}", file=sys.stderr)
            return 1
        total[nome] = converte(origem, saida / f"{nome}.lang", nome)
        print(f"{nome}: {total[nome]} chaves -> {saida / (nome + '.lang')}")
    if len(set(total.values())) != 1:
        print(f"ATENCAO: os dicionarios tem contagens diferentes: {total}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
