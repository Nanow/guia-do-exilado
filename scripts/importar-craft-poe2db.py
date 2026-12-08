#!/usr/bin/env python3
"""Gera os dados do simulador de Craft (assets/data/craft/*.json) a partir do PoE2DB, em inglês e português.

Porte do scripts/import-poe2db-craft.mjs do app em Electron (02/12/2026, expansão do Craft BETA; o .mjs saiu do
repositório no mesmo dia, ver `git show 5968c5e:scripts/import-poe2db-craft.mjs`): o mesmo formato de arquivo, as mesmas
regras de leitura, para o motor (gde-core/src/craft.rs) ler as classes novas sem mudar nada. Os outros importadores de
dados estão no crate gde-importar (cargo run -p gde-importar -- --help).

    scripts/importar-craft-poe2db.py --cache /tmp/cache-poe2db             # todas as classes da lista
    scripts/importar-craft-poe2db.py --cache /tmp/cache-poe2db Gloves_str  # só algumas (o índice não muda)
    scripts/importar-craft-poe2db.py --so-indice                           # refaz o index.json com o que já existe
    scripts/importar-craft-poe2db.py --cache /tmp/cache-poe2db --sem-imagens  # sem baixar as figuras das bases

Cada página de classe do PoE2DB (ex.: /us/Bows) traz um objeto JSON "new ModsView({...})" com os modificadores (tier a
tier: nível, peso, família, texto com faixas), as essências e os profanados, e a lista de bases em HTML. As páginas
ficam guardadas na pasta de --cache (fora do projeto) e há uma pausa de 1,5 s entre pedidos. Fonte creditada no app e
no NOTICE.md: PoE2DB (poe2db.tw). Os pesos são os do arquivo do jogo que o site publica.

As figuras das bases vão para assets/icons/bases/ (o cartão do item da bancada as mostra, embutidas no executável), como
o `localImage` do script de lá: só a que ainda não existe é baixada, só do cdn.poe2db.tw, com a mesma pausa, e só fica se
for um WebP de verdade. O `img` de cada base guarda o caminho local (`icons/bases/...webp`), igual ao de lá. Sem rede, o
caminho fica assim mesmo e o teste `toda_base_do_craft_tem_a_figura` (gde-ui) aponta o arquivo que falta.
"""

from __future__ import annotations

import argparse
import datetime
import html as html_lib
import json
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request

RAIZ = pathlib.Path(__file__).resolve().parent.parent
SAIDA = RAIZ / "assets" / "data" / "craft"
FIGURAS = RAIZ / "assets" / "icons" / "bases"
# Sem endereço de ninguém: só diz o que é.
UA = "Mozilla/5.0 (compatible; gde-craft-import)"

# Classes de item: slug da página do PoE2DB, grupo e tipo (o tipo decide os soquetes; o grupo, os ossos).
# As 13 primeiras são as do app em Electron; as outras são a expansão de 02/12/2026.
CLASSES = [
    {"slug": "Bows", "group": "weapon", "kind": "bow"},
    {"slug": "Rings", "group": "jewellery", "kind": "ring"},
    {"slug": "Amulets", "group": "jewellery", "kind": "amulet"},
    {"slug": "Belts", "group": "jewellery", "kind": "belt"},
    {"slug": "Body_Armours_str", "group": "armour", "kind": "body", "attr": "str"},
    {"slug": "Body_Armours_dex", "group": "armour", "kind": "body", "attr": "dex"},
    {"slug": "Body_Armours_int", "group": "armour", "kind": "body", "attr": "int"},
    {"slug": "Body_Armours_str_dex", "group": "armour", "kind": "body", "attr": "str_dex"},
    {"slug": "Body_Armours_str_int", "group": "armour", "kind": "body", "attr": "str_int"},
    {"slug": "Body_Armours_dex_int", "group": "armour", "kind": "body", "attr": "dex_int"},
    {"slug": "Shields_str", "group": "offhand", "kind": "shield", "attr": "str"},
    {"slug": "Shields_str_dex", "group": "offhand", "kind": "shield", "attr": "str_dex"},
    {"slug": "Shields_str_int", "group": "offhand", "kind": "shield", "attr": "str_int"},
]
for _peca, _tipo in (("Helmets", "helmet"), ("Gloves", "gloves"), ("Boots", "boots")):
    for _attr in ("str", "dex", "int", "str_dex", "str_int", "dex_int"):
        CLASSES.append({"slug": f"{_peca}_{_attr}", "group": "armour", "kind": _tipo, "attr": _attr})
CLASSES += [
    {"slug": "Bucklers", "group": "offhand", "kind": "buckler", "attr": "dex"},
    {"slug": "Foci", "group": "offhand", "kind": "focus", "attr": "int"},
    {"slug": "Quivers", "group": "offhand", "kind": "quiver"},
    {"slug": "Wands", "group": "weapon", "kind": "wand"},
    {"slug": "Staves", "group": "weapon", "kind": "staff"},
    {"slug": "Sceptres", "group": "weapon", "kind": "sceptre"},
    {"slug": "One_Hand_Maces", "group": "weapon", "kind": "onemace"},
    {"slug": "Two_Hand_Maces", "group": "weapon", "kind": "twomace"},
    {"slug": "Quarterstaves", "group": "weapon", "kind": "quarterstaff"},
    {"slug": "Crossbows", "group": "weapon", "kind": "crossbow"},
    {"slug": "Spears", "group": "weapon", "kind": "spear"},
    {"slug": "Talismans", "group": "weapon", "kind": "talisman"},
]


def pagina(cache: pathlib.Path, lang: str, slug: str) -> str:
    cache.mkdir(parents=True, exist_ok=True)
    arquivo = cache / f"{lang}_{slug}.html"
    if arquivo.exists():
        return arquivo.read_text(encoding="utf-8")
    time.sleep(1.5)
    pedido = urllib.request.Request(f"https://poe2db.tw/{lang}/{slug}", headers={"User-Agent": UA})
    with urllib.request.urlopen(pedido, timeout=60) as resposta:
        corpo = resposta.read().decode("utf-8")
    arquivo.write_text(corpo, encoding="utf-8")
    return corpo


ENT = {"&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#39;": "'", "&nbsp;": " "}


def texto(valor) -> str:
    """O `text()` do script de lá: <br> vira quebra, as etiquetas somem e só as seis entidades voltam."""
    s = "" if valor is None else str(valor)
    s = re.sub(r"<br\s*/?>", "\n", s, flags=re.I)
    s = re.sub(r"<[^>]+>", "", s)
    s = re.sub(r"&(amp|lt|gt|quot|#39|nbsp);", lambda m: ENT[m.group(0)], s)
    s = re.sub(r"[ \t]+", " ", s)
    return s.strip()


def mods_view(html: str) -> dict:
    """O objeto do `new ModsView({...})`, contando as chaves e respeitando os textos entre aspas."""
    chave = "new ModsView("
    i = html.find(chave)
    if i < 0:
        raise ValueError("ModsView não encontrado")
    s = html[i + len(chave):]
    fundo, em_texto, escape = 0, False, False
    for j, c in enumerate(s):
        if em_texto:
            if escape:
                escape = False
            elif c == "\\":
                escape = True
            elif c == '"':
                em_texto = False
            continue
        if c == '"':
            em_texto = True
        elif c in "{[":
            fundo += 1
        elif c in "}]":
            fundo -= 1
            if fundo == 0:
                return json.loads(s[: j + 1])
    raise ValueError("ModsView sem fim")


def verdade(valor) -> bool:
    """O `!!` do JavaScript (a string "0" é verdadeira lá, e continua sendo aqui)."""
    return valor not in (None, False, 0, "", 0.0)


def numero(valor):
    """O `Number()` do JavaScript, guardando inteiro como inteiro (o arquivo fica igual ao de lá)."""
    try:
        n = float(valor)
    except (TypeError, ValueError):
        return 0
    return int(n) if n.is_integer() else n


def id_de(hover) -> str:
    s = urllib.parse.unquote(str(hover or ""))
    s = re.sub(r"^[?]s=", "", s)
    return re.sub(r"^Data[^A-Za-z]+Mods[^A-Za-z]+", "", s)


def etiquetas(linha) -> list[str]:
    out = []
    for h in linha.get("mod_no") or []:
        m = re.search(r'data-tag="([^"]+)"', str(h))
        if m:
            out.append(m.group(1))
    return out


# Os nomes das etiquetas como a página mostra (`<span data-tag="lightning">Lightning</span>`, "Eletricidade" na página
# em português): vão para o `tags` do index.json, que a tela do Craft usa.
NOMES_DAS_ETIQUETAS: dict[str, dict[str, str]] = {}


def guardar_nomes_das_etiquetas(linha, idioma: str) -> None:
    for h in (linha or {}).get("mod_no") or []:
        m = re.search(r'data-tag="([^"]+)">([^<]*)<', str(h))
        if m and not m.group(1).endswith("_mod") and texto(m.group(2)).strip():
            NOMES_DAS_ETIQUETAS.setdefault(m.group(1), {})[idioma] = texto(m.group(2)).strip()


def nome_do_link(html) -> str:
    m = re.search(r">([^<]+)</a>", str(html))
    return texto(m.group(1) if m else html)


def linha_mod(r: dict, pt: dict | None, src: str) -> dict:
    guardar_nomes_das_etiquetas(r, "en")
    guardar_nomes_das_etiquetas(pt, "pt")
    out = {
        "id": id_de(r["hover"]) if r.get("hover") else (r.get("Code") or ""),
        "fam": (r.get("ModFamilyList") or [""])[0] if r.get("ModFamilyList") else "",
        "gen": numero(r.get("ModGenerationTypeID")),
        "lvl": numero(r.get("Level")),
        "w": numero(r.get("DropChance")),
        "tags": [t for t in etiquetas(r) if not t.endswith("_mod")],
        "en": texto(r.get("str")),
        "pt": texto(pt.get("str")) if pt else "",
    }
    nome_pt = (pt or {}).get("Name") if pt else None
    if src in ("normal", "desecrated", "source"):
        out["name"] = {"en": r.get("Name"), "pt": nome_pt if nome_pt is not None else r.get("Name")}
    if src == "desecrated":
        lorde = next((t for t in etiquetas(r) if t.endswith("_mod")), "")
        out["lord"] = lorde[: -len("_mod")] if lorde else ""
    if src == "essence":
        out["essence"] = {"en": nome_do_link(r.get("Name")), "pt": nome_do_link(pt.get("Name")) if pt else nome_do_link(r.get("Name"))}
        out["perfect"] = r.get("IsPerfect") in ("1", 1)
        out["alloy"] = verdade(r.get("IsAlloy"))
        out["removes"] = verdade(r.get("Removes"))
        out["req"] = numero(r.get("reqlvl") if r.get("reqlvl") is not None else 0)
        out["items"] = r.get("spawn_no") or []
    return out


def juntar(en: list, pt: list, src: str, filtro=None) -> list:
    """Une as listas em inglês e português (mesma ordem; confere pela família e pelo nível)."""
    linhas = []
    for i, r in enumerate(en):
        p = pt[i] if i < len(pt) else None
        if p is not None and not (p.get("Level") == r.get("Level") and p.get("ModFamilyList") == r.get("ModFamilyList")):
            p = None
        if filtro and not filtro(r):
            continue
        linhas.append(linha_mod(r, p, src))
    return linhas


def caminho_da_imagem(url: str) -> str:
    if not url:
        return ""
    arquivo = re.sub(r"[^A-Za-z0-9._-]", "_", url.split("/")[-1])
    return "icons/bases/" + arquivo


def baixar_figura(url: str) -> None:
    """Baixa a figura da base para assets/icons/bases, se ainda não estiver lá. Falha vira aviso, não erro."""
    if not url:
        return
    destino = RAIZ / "assets" / caminho_da_imagem(url)
    if destino.exists():
        return
    if not (url.startswith("https://cdn.poe2db.tw/") and url.endswith(".webp")):
        print(f"aviso: figura fora do cdn.poe2db.tw, não baixada: {url}")
        return
    time.sleep(1.5)
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": UA}), timeout=30) as resposta:
            dados = resposta.read(5_000_000)
        if not (dados[:4] == b"RIFF" and dados[8:12] == b"WEBP"):
            raise ValueError(f"não é WebP ({len(dados)} bytes)")
    except Exception as erro:  # noqa: BLE001 — sem a figura a classe ainda serve
        print(f"aviso: figura não baixada ({destino.name}): {erro}")
        return
    FIGURAS.mkdir(parents=True, exist_ok=True)
    destino.write_bytes(dados)


def bases(html: str, slug: str) -> list:
    # As maças vêm como `OneHandMacesItem` (o slug sem os sublinhados): o padrão do script de lá não as achava.
    sem_sublinhado = re.escape(slug.replace("_", ""))
    m = re.search(rf'id="({re.escape(slug)}Item|{sem_sublinhado}Item|[A-Za-z]+BaseItem)"', html)
    if not m:
        return []
    inicio = m.start()
    fim = html.find('id="ModifiersCalc"', inicio)
    bloco = html[inicio: fim if fim > 0 else inicio + 400000]
    out = []
    for cartao in bloco.split('<div class="flex-shrink-0">')[1:]:
        nome = re.search(r'<a class="whiteitem[^"]*"[^>]*>([^<]+)</a>', cartao)
        if not nome:
            continue
        img = re.search(r'<img[^>]*src="([^"]+)"', cartao)
        props = [texto(x) for x in re.findall(r'<div class="property">(.*?)</div>', cartao)]
        req_m = re.search(r'<div class="requirements">(.*?)</div>', cartao)
        req = texto(req_m.group(1) if req_m else "")
        implicito = [linha for x in re.findall(r'<div class="implicitMod">(.*?)</div>', cartao) for linha in texto(x).split("\n") if linha]
        nivel = re.search(r"Level (\d+)", req) or re.search(r"Nível (\d+)", req)
        out.append({
            "name": texto(nome.group(1)),
            "img": img.group(1) if img else "",
            "props": props,
            "req": req,
            "lvl": int(nivel.group(1)) if nivel else 0,
            "implicit": implicito,
        })
    return out


def soquetaveis(en: list, pt: list) -> list:
    out = []
    for i, r in enumerate(en):
        p = pt[i] if i < len(pt) else None
        out.append({
            "name": {"en": nome_do_link(r.get("Name")), "pt": nome_do_link(p.get("Name")) if p else nome_do_link(r.get("Name"))},
            "fam": (r.get("ModFamilyList") or [""])[0] if r.get("ModFamilyList") else "",
            "en": texto(r.get("str")),
            "pt": texto(p.get("str")) if p else "",
        })
    return out


FONTES = [
    ("soul", "soul"), ("destruction", "destruction"), ("chronomancy", "chronomancy"), ("marksman", "marksman"),
    ("decay", "decay"), ("berserking", "berserking"), ("breach_otherworldly", "otherworldly"),
    ("breach_minion", "genesis_minion"), ("breach_caster", "genesis_caster"), ("corrupted", "corrupted"),
    ("corruption_upgrade", "sacrifice"),
]


def fontes(en: dict, pt: dict) -> list:
    out = []
    for chave, ident in FONTES:
        linhas = en.get(chave) or []
        if not linhas:
            continue

        def titulo(x):
            return re.sub(r"\s+", " ", texto(((x or {}).get("config") or {}).get(chave, {}).get("title") or ident))

        pt_linhas = pt.get(chave) or []
        rows = []
        for i, r in enumerate(linhas):
            p = pt_linhas[i] if i < len(pt_linhas) else None
            linha = linha_mod(r, p if p and p.get("Level") == r.get("Level") else None, "source")
            linha["gen"] = numero(r.get("ModGenerationTypeID"))
            rows.append(linha)
        out.append({"id": ident, "title": {"en": titulo(en), "pt": titulo(pt)}, "rows": rows})
    return out


def montar(cls: dict, cache: pathlib.Path, figuras: bool = True) -> dict:
    us, pt = pagina(cache, "us", cls["slug"]), pagina(cache, "pt", cls["slug"])
    en, br = mods_view(us), mods_view(pt)
    bases_en, bases_pt = bases(us, cls["slug"]), bases(pt, cls["slug"])
    if not bases_en:
        raise ValueError("página sem bases")
    lista_bases = []
    for i, b in enumerate(bases_en):
        if figuras:
            baixar_figura(b["img"])
        p = bases_pt[i] if i < len(bases_pt) else None
        lista_bases.append({**b, "img": caminho_da_imagem(b["img"]), "pt": p["name"] if p else b["name"],
                            "ptProps": p["props"] if p else b["props"], "ptImplicit": p["implicit"] if p else b["implicit"]})
    # O título do script de lá sai sempre igual ao slug (o padrão dele procura "s+" em vez de espaço): fica igual.
    dados = {
        "slug": cls["slug"],
        "group": cls["group"],
        "kind": cls["kind"],
        "attr": cls.get("attr", ""),
        "code": (en.get("opt") or {}).get("ItemClassesCode") or "",
        "title": {"en": cls["slug"], "pt": cls["slug"]},
        "bases": lista_bases,
        "mods": juntar(en.get("normal") or [], br.get("normal") or [], "normal",
                       lambda r: numero(r.get("DropChance")) > 0 and str(r.get("ModGenerationTypeID")) in ("1", "2")),
        "essences": [],
        "alloys": [],
        "desecrated": juntar(en.get("desecrated") or [], br.get("desecrated") or [], "desecrated"),
        "sockets": soquetaveis(en.get("socketable") or [], br.get("socketable") or []),
        "sources": fontes(en, br),
    }
    essencias = juntar((en.get("essence") or []) + (en.get("perfect_essence") or []),
                       (br.get("essence") or []) + (br.get("perfect_essence") or []), "essence")
    dados["essences"] = [r for r in essencias if not r["alloy"]]
    dados["alloys"] = [r for r in essencias if r["alloy"]]
    if not dados["mods"]:
        raise ValueError("página sem modificadores")
    SAIDA.mkdir(parents=True, exist_ok=True)
    (SAIDA / f"{cls['slug']}.json").write_text(json.dumps(dados, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"{cls['slug']}: {len(dados['bases'])} bases, {len(dados['mods'])} tiers, {len(dados['essences'])} essências, "
          f"{len(dados['desecrated'])} profanados, {len(dados['sockets'])} soquetáveis")
    return dados


def indice() -> None:
    """O index.json, na ordem da lista, com as classes que têm arquivo."""
    classes = []
    for cls in CLASSES:
        arquivo = SAIDA / f"{cls['slug']}.json"
        if not arquivo.exists():
            continue
        dados = json.loads(arquivo.read_text(encoding="utf-8"))
        classes.append({"slug": cls["slug"], "group": cls["group"], "kind": cls["kind"], "attr": cls.get("attr", ""),
                        "title": dados["title"], "bases": len(dados["bases"])})
    # Os nomes das etiquetas: os desta importação por cima dos que já estavam (importar só uma classe, ou só o índice,
    # não apaga os nomes das outras).
    antigo = SAIDA / "index.json"
    nomes = (json.loads(antigo.read_text(encoding="utf-8")).get("tags") or {}) if antigo.exists() else {}
    for etiqueta, nome in NOMES_DAS_ETIQUETAS.items():
        velho = nomes.get(etiqueta) or {}
        en = nome.get("en") or velho.get("en") or etiqueta
        nomes[etiqueta] = {"en": en, "pt": nome.get("pt") or velho.get("pt") or en}
    (SAIDA / "index.json").write_text(json.dumps({"source": "poe2db.tw", "generated": datetime.date.today().isoformat(),
                                                  "classes": classes, "tags": dict(sorted(nomes.items()))},
                                                 ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"index.json: {len(classes)} classes, {len(nomes)} etiquetas")


def main() -> int:
    args = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    args.add_argument("slugs", nargs="*")
    args.add_argument("--cache", type=pathlib.Path, help="pasta para guardar as páginas baixadas (fora do projeto)")
    args.add_argument("--so-indice", action="store_true")
    args.add_argument("--sem-imagens", action="store_true", help="não baixa as figuras das bases que faltam")
    opcoes = args.parse_args()
    if opcoes.so_indice:
        indice()
        return 0
    if opcoes.cache is None:
        print("--cache é obrigatório (as páginas não ficam dentro do projeto)", file=sys.stderr)
        return 2
    lista = [c for c in CLASSES if c["slug"] in opcoes.slugs] if opcoes.slugs else CLASSES
    erros = 0
    for cls in lista:
        try:
            montar(cls, opcoes.cache, figuras=not opcoes.sem_imagens)
        except Exception as erro:  # noqa: BLE001 — uma classe que falha não para as outras
            erros += 1
            print(f"ERRO {cls['slug']}: {erro}")
    indice()
    return 1 if erros else 0


if __name__ == "__main__":
    sys.exit(main())
