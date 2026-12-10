#!/usr/bin/env python3
"""
Cria, troca ou remove os atalhos do Guia do Exilado no COSMIC.
Creates, changes or removes the Guia do Exilado shortcuts in COSMIC.

    python3 -I scripts/atalhos-cosmic.py                     # cria / create
    python3 -I scripts/atalhos-cosmic.py --simular           # só mostra / --dry-run
    python3 -I scripts/atalhos-cosmic.py omnikey=Ctrl+Alt+D  # troca uma tecla / change a key
    python3 -I scripts/atalhos-cosmic.py hideout=            # tira uma ação / drop an action
    python3 -I scripts/atalhos-cosmic.py --remover           # tira todas / --remove

Mexe num arquivo só, o dos atalhos personalizados do COSMIC, e só nas linhas que chamam o Guia. O
que já existia volta intacto, com cópia de segurança. Se alguma coisa não bater, não grava nada: uma
linha que o COSMIC não entenda derruba TODOS os atalhos personalizados, não só a linha errada.
"""
import argparse
import ctypes
import json
import os
import re
import shlex
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

PROJETO = Path(__file__).resolve().parent.parent
PROGRAMA = "guia-do-exilado"
PASTA_COSMIC = "cosmic/com.system76.CosmicSettings.Shortcuts"

# As teclas de fábrica deste script. F1 a F12 sozinhas o COSMIC aceita; Caps Lock e letras, não. A checagem de preço leva
# as mesmas combinações de fábrica das Configurações do Guia (decisão do mantenedor, 02/12/2026). No desktop elas valem fora
# do jogo também: o terminal e o navegador deixam de receber o Ctrl+D. Para tirá-las: priceCheck= priceLocked=
PADRAO = {
    "regexMenu": "F6", "macroMenu": "F7", "omnikey": "F8", "hideout": "F9", "toggleHud": "F10",
    "priceCheck": "Ctrl+Alt+D", "priceLocked": "Ctrl+D",
}

# Tudo o que o Guia entende hoje (`Outside::from_action`, em crates/gde-ui/src/app.rs).
ACOES = (
    *PADRAO, "prev", "next", "pause",
    "itemWiki", "itemDb", "itemMods", "itemCraft", "pobCompare", "followBuild",
    *(f"macro{n}" for n in range(1, 10)),
)

MODIFICADORES = ("Super", "Ctrl", "Alt", "Shift")  # na ordem em que o COSMIC grava

TEXTOS = {
    "pt": {
        "root": "Rode sem sudo: os atalhos são do seu usuário.",
        "sem_cosmic": "Este script só serve para o COSMIC, e não achei a pasta de atalhos dele: {0}",
        "sem_binario": "Não achei o programa em {0}\nCompile com: cargo build --release   (ou aponte com --binario)",
        "argumento": "Não entendi '{0}'. Use acao=tecla, por exemplo omnikey=F8.",
        "acao": "Ação desconhecida: '{0}'. As que existem: {1}",
        "tecla": "'{0}' não é uma tecla que o COSMIC conheça ({1}).",
        "proibida": "O COSMIC não aceita '{0}' sozinha ({1}). Use F1 a F12 ou junte Ctrl, Alt ou Super.",
        "repetida": "'{0}' ficou em duas ações: {1} e {2}.",
        "ocupada": "'{0}' ({1}) já é de outro atalho: {2}",
        "ilegivel": "Não entendi o arquivo de atalhos, então não mexi nele: {0} ({1})",
        "conferencia": "A conferência final não bateu; nada foi gravado.",
        "nada_gravado": "Nada foi gravado.",
        "titulo": "Atalhos do Guia em {0}:",
        "vazio": "  (nenhum)",
        "outros": "Outros atalhos seus, que ficam como estão: {0}",
        "igual": "Já estava tudo assim; nada a gravar.",
        "simulado": "Simulação: nada foi gravado.",
        "copia": "Cópia do que havia antes: {0}",
        "gravado": "Gravado. O Guia precisa estar aberto (pode ser na bandeja) para os atalhos agirem.",
        "removido": "Gravado: o COSMIC não chama mais o Guia.",
        "ajuda_acao": "acao=tecla (troca) ou acao= (tira)",
        "ajuda_simular": "mostra o que faria, sem gravar",
        "ajuda_remover": "tira todos os atalhos do Guia",
        "ajuda_binario": "onde está o programa",
        "macro": "Macro {0}",
    },
    "en": {
        "root": "Run without sudo: the shortcuts belong to your user.",
        "sem_cosmic": "This script is for COSMIC only, and its shortcuts folder was not found: {0}",
        "sem_binario": "Program not found at {0}\nBuild it with: cargo build --release   (or point to it with --binary)",
        "argumento": "Could not understand '{0}'. Use action=key, for example omnikey=F8.",
        "acao": "Unknown action: '{0}'. Available: {1}",
        "tecla": "'{0}' is not a key COSMIC knows ({1}).",
        "proibida": "COSMIC does not accept '{0}' alone ({1}). Use F1 to F12 or add Ctrl, Alt or Super.",
        "repetida": "'{0}' is on two actions: {1} and {2}.",
        "ocupada": "'{0}' ({1}) already belongs to another shortcut: {2}",
        "ilegivel": "Could not understand the shortcuts file, so it was left alone: {0} ({1})",
        "conferencia": "The final check did not match; nothing was written.",
        "nada_gravado": "Nothing was written.",
        "titulo": "Guia shortcuts in {0}:",
        "vazio": "  (none)",
        "outros": "Your other shortcuts, left as they are: {0}",
        "igual": "Everything was already like this; nothing to write.",
        "simulado": "Dry run: nothing was written.",
        "copia": "Copy of what was there before: {0}",
        "gravado": "Written. The Guia must be open (the tray is fine) for the shortcuts to act.",
        "removido": "Written: COSMIC no longer calls the Guia.",
        "ajuda_acao": "action=key (change) or action= (drop)",
        "ajuda_simular": "show what would be done, without writing",
        "ajuda_remover": "remove every Guia shortcut",
        "ajuda_binario": "where the program is",
        "macro": "Macro {0}",
    },
}


class Recusa(Exception):
    """Um motivo para parar sem gravar."""


# --- idioma ---------------------------------------------------------------------------------------

def pasta_config() -> Path:
    return Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")


def idioma() -> str:
    """O da interface do Guia; sem config, o do sistema."""
    dados = Path(os.environ.get("GDE_USER_DATA") or pasta_config() / PROGRAMA)
    try:
        escolhido = json.loads((dados / "config.json").read_text("utf-8"))["ui"]["lang"]
    except (OSError, ValueError, KeyError, TypeError):
        escolhido = os.environ.get("LC_ALL") or os.environ.get("LANG") or ""
    return "pt" if str(escolhido).lower().startswith("pt") else "en"


LINGUA = idioma()


def t(chave: str, *partes) -> str:
    return TEXTOS[LINGUA][chave].format(*partes)


def nomes_das_acoes() -> dict[str, str]:
    """Os nomes que a tela do Guia usa, para não haver dois nomes para a mesma coisa."""
    nomes = {f"macro{n}": t("macro", n) for n in range(1, 10)}
    tag = "pt-BR" if LINGUA == "pt" else "en"
    pasta = PROJETO / "assets/i18n"
    linhas = []
    for arquivo in [pasta / f"{tag}.lang", *sorted((pasta / "app").glob(f"*{tag}.lang"))]:
        try:
            linhas += arquivo.read_text("utf-8").splitlines()
        except OSError:
            pass
    for linha in linhas:
        chave, sinal, valor = linha.partition(" = ")
        if sinal and chave.startswith("settings.hk."):
            nomes[chave.removeprefix("settings.hk.")] = valor.strip()
    return nomes


# --- teclas ---------------------------------------------------------------------------------------

class Teclado:
    """Os nomes de tecla, pela mesma biblioteca que o COSMIC usa (libxkbcommon)."""

    def __init__(self) -> None:
        try:
            self.xkb = ctypes.CDLL("libxkbcommon.so.0")
        except OSError:
            self.xkb = None
            return
        self.xkb.xkb_keysym_from_name.restype = ctypes.c_uint32
        self.xkb.xkb_keysym_from_name.argtypes = (ctypes.c_char_p, ctypes.c_int)
        self.xkb.xkb_keysym_get_name.restype = ctypes.c_int
        self.xkb.xkb_keysym_get_name.argtypes = (ctypes.c_uint32, ctypes.c_char_p, ctypes.c_size_t)

    def nome(self, escrito: str) -> str | None:
        """O nome oficial da tecla, ou `None` se ela não existe."""
        if len(escrito) == 1:
            escrito = escrito.lower()
        if self.xkb is None:  # sem a biblioteca, só o que não tem como errar
            if re.fullmatch(r"[a-z0-9]", escrito):
                return escrito
            return escrito.upper() if re.fullmatch(r"[Ff]([1-9]|1\d|2[0-4])", escrito) else None
        for ignora_caixa in (0, 1):
            codigo = self.xkb.xkb_keysym_from_name(escrito.encode(), ignora_caixa)
            if codigo:
                espaco = ctypes.create_string_buffer(64)
                self.xkb.xkb_keysym_get_name(codigo, espaco, len(espaco))
                return espaco.value.decode()
        return None


# As que o COSMIC recusa sem modificador (`is_forbidden_unmodified_keysym`), por nome.
PROIBIDAS = {
    "space", "Tab", "ISO_Left_Tab", "KP_Tab", "Return", "KP_Enter", "Mode_switch", "Scroll_Lock",
    "Sys_Req", "Multi_key", "Num_Lock", "Caps_Lock", "ISO_Lock",
}
APELIDOS = {"capslock": "Caps_Lock", "espaco": "space", "espaço": "space", "enter": "Return", "esc": "Escape"}


class Tecla(tuple):
    """(modificadores na ordem do COSMIC, nome da tecla)."""

    def __str__(self) -> str:
        return "+".join((*self[0], self[1]))

    def ron(self, descricao: str) -> str:
        modificadores = ", ".join(self[0])
        return f'(modifiers: [{modificadores}], key: {aspas(self[1])}, description: Some({aspas(descricao)}))'


def le_tecla(texto: str, acao: str, teclado: Teclado) -> Tecla:
    modificadores, sobra = set(), []
    for parte in (p.strip() for p in texto.split("+")):
        achado = next((m for m in MODIFICADORES if m.lower() == parte.lower()), None)
        if achado:
            modificadores.add(achado)
        else:
            sobra.append(parte)
    nome = teclado.nome(APELIDOS.get(sobra[0].lower(), sobra[0])) if len(sobra) == 1 and sobra[0] else None
    if nome is None:
        raise Recusa(t("tecla", texto, acao))
    if not modificadores and (nome in PROIBIDAS or re.fullmatch(r"[A-Za-z0-9]", nome) or nome.startswith("ISO_")):
        raise Recusa(t("proibida", texto, acao))
    return Tecla((tuple(m for m in MODIFICADORES if m in modificadores), nome))


# --- o arquivo do COSMIC --------------------------------------------------------------------------
#
# É um mapa em RON: `{ (modifiers: [Super], key: "t"): Spawn("comando"), … }`. Aqui ele não é lido
# inteiro: só se separa uma entrada da outra, para devolver as dos outros letra por letra.

TEXTO_RON = r'"(?:[^"\\]|\\.)*"'
PEDACO = re.compile(
    r'(?P<cru>r(?P<cerca>#*)".*?"(?P=cerca))|(?P<texto>' + TEXTO_RON + r')'
    r"|(?P<letra>'(?:[^'\\]|\\.)')|(?P<nota>//[^\n]*|/\*.*?\*/)|(?P<sinal>[{}()\[\],:])|(?P<resto>[^\s])",
    re.S,
)
PARES = {"}": "{", ")": "(", "]": "["}


def aspas(texto: str) -> str:
    return '"' + texto.replace("\\", "\\\\").replace('"', '\\"') + '"'


def sem_aspas(texto: str) -> str:
    """O conteúdo de um texto do RON, com ou sem `r#`."""
    if texto.startswith("r"):
        return texto.lstrip("r").strip("#")[1:-1]
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t", "r": "\r"}.get(m[1], m[1]), texto[1:-1], flags=re.S)


class Entrada:
    def __init__(self, bruto: str, chave: str, valor: str, nota_no_fim: bool) -> None:
        self.bruto, self.valor, self.nota_no_fim = bruto, valor, nota_no_fim
        limpa = re.sub(r"description\s*:\s*(?:Some\(\s*)?" + TEXTO_RON, "", chave, flags=re.S)
        mods = re.search(r"modifiers\s*:\s*\[([^\]]*)\]", limpa)
        tecla = re.search(r'\bkey\s*:\s*(?:Some\(\s*)?"([^"]*)"', limpa)
        if mods is None:
            raise ValueError("modifiers")
        juntos = {m.strip() for m in mods[1].split(",")} - {""}
        if juntos - set(MODIFICADORES):
            raise ValueError("modifiers")
        self.tecla = Tecla((tuple(m for m in MODIFICADORES if m in juntos), tecla[1] if tecla else ""))
        # Do Guia? Só se a entrada roda um comando, e o comando é o nosso programa com `--acao`.
        self.acao = None
        if achado := re.fullmatch(r"Spawn\s*\(\s*(r#*\".*\"#*|" + TEXTO_RON + r")\s*,?\s*\)", valor, re.S):
            self.acao = acao_do_comando(sem_aspas(achado[1]))


def acao_do_comando(comando: str) -> str | None:
    try:
        partes = shlex.split(comando)
    except ValueError:
        return None
    if len(partes) == 3 and Path(partes[0]).name == PROGRAMA and partes[1] == "--acao":
        return partes[2]
    return None


class Arquivo:
    """O texto partido em: o que vem antes, as entradas, e o que vem depois."""

    def __init__(self, texto: str) -> None:
        self.entradas: list[Entrada] = []
        pilha, inicio, dois_pontos, ultimo, nota, fim = [], None, None, None, False, None
        for m in PEDACO.finditer(texto):
            if m["nota"]:
                nota = ultimo is not None
                continue
            if fim is not None:
                raise ValueError("sobra depois do fim")
            sinal = m["sinal"]
            if sinal in ("{", "(", "["):
                pilha.append(sinal)
                if pilha == ["{"]:
                    inicio = abertura = m.end()
                    continue
            elif sinal in PARES:
                if not pilha or pilha.pop() != PARES[sinal]:
                    raise ValueError("chaves que não fecham")
                if not pilha and sinal == "}" and inicio is not None:
                    if ultimo is not None:
                        self._guarda(texto, inicio, dois_pontos, ultimo, m.start(), nota)
                        inicio = m.start()
                    fim = m.start()
                    continue
            if m["resto"] == '"':
                raise ValueError("texto que não fecha")
            if inicio is None:
                continue
            if pilha == ["{"] and sinal == ",":
                self._guarda(texto, inicio, dois_pontos, ultimo, m.start(), nota)
                inicio, dois_pontos, ultimo, nota = m.end(), None, None, False
                continue
            if pilha == ["{"] and sinal == ":" and dois_pontos is None:
                dois_pontos = m.start()
            ultimo, nota = m.end(), False
        if fim is None or inicio is None:
            raise ValueError("sem mapa")
        self.antes = texto[:abertura]
        self.depois = texto[inicio:fim].rstrip()
        self.final = texto[fim:]

    def _guarda(self, texto, inicio, dois_pontos, ultimo, ate, nota) -> None:
        if dois_pontos is None or ultimo is None:
            raise ValueError("entrada sem ':'")
        chave = re.sub(r"^(?:\s|//[^\n]*\n|/\*.*?\*/)+", "", texto[inicio:dois_pontos], flags=re.S)
        valor = re.sub(r"^(?:\s|//[^\n]*\n|/\*.*?\*/)+", "", texto[dois_pontos + 1 : ultimo], flags=re.S)
        self.entradas.append(Entrada(texto[inicio:ate].rstrip(), chave, valor, nota))

    def com(self, novas: list[str]) -> str:
        """O arquivo de novo, com as entradas dos outros iguais e as do Guia trocadas por `novas`."""
        saida = [self.antes]
        for e in self.entradas:
            if e.acao is None:
                saida.append(e.bruto + ("\n," if e.nota_no_fim else ","))
        saida.append(self.depois)
        saida.extend(f"\n    {linha}," for linha in novas)
        return "".join(saida).rstrip() + "\n" + self.final


def le(caminho: Path) -> tuple[str | None, Arquivo]:
    try:
        texto = caminho.read_text("utf-8")
    except FileNotFoundError:
        return None, Arquivo("{\n}\n")
    except (OSError, UnicodeDecodeError) as erro:
        raise Recusa(t("ilegivel", caminho, erro)) from erro
    try:
        return texto, Arquivo(texto if texto.strip() else "{\n}\n")
    except ValueError as erro:
        raise Recusa(t("ilegivel", caminho, erro)) from erro


def grava(caminho: Path, texto: str) -> None:
    """De uma vez só: ou fica o arquivo velho, ou o novo inteiro."""
    caminho = caminho.resolve()  # se for um link, o link continua
    caminho.parent.mkdir(parents=True, exist_ok=True)
    modo = caminho.stat().st_mode & 0o777 if caminho.exists() else 0o644
    descritor, temporario = tempfile.mkstemp(dir=caminho.parent, prefix=".atomicwrite")
    try:
        with os.fdopen(descritor, "w", encoding="utf-8") as f:
            f.write(texto)
            f.flush()
            os.fsync(f.fileno())
        os.chmod(temporario, modo)
        os.replace(temporario, caminho)
    except BaseException:
        Path(temporario).unlink(missing_ok=True)
        raise


# --- o trabalho -----------------------------------------------------------------------------------

def pedidos(argumentos: list[str]) -> dict[str, str]:
    trocas = {}
    for argumento in argumentos:
        acao, sinal, tecla = argumento.partition("=")
        if not sinal:
            raise Recusa(t("argumento", argumento))
        if acao not in ACOES:
            raise Recusa(t("acao", acao, ", ".join(ACOES)))
        trocas[acao] = tecla.strip()
    return trocas


def desejados(arquivo: Arquivo, trocas: dict[str, str], teclado: Teclado) -> list[tuple[str, Tecla]]:
    """Na 1ª vez, o padrão; depois, o que já estava (até o que o jogador mudou no COSMIC). Com as trocas."""
    lista = [(e.acao, e.tecla) for e in arquivo.entradas if e.acao]
    if not lista:
        lista = [(acao, le_tecla(tecla, acao, teclado)) for acao, tecla in PADRAO.items() if acao not in trocas]
    lista = [(acao, tecla) for acao, tecla in lista if acao not in trocas]
    lista.extend((acao, le_tecla(tecla, acao, teclado)) for acao, tecla in trocas.items() if tecla)
    return lista


def confere_conflitos(lista, ocupadas: dict[Tecla, str]) -> None:
    problemas, donas = [], {}
    for acao, tecla in lista:
        if tecla in donas and donas[tecla] != acao:
            problemas.append(t("repetida", tecla, donas[tecla], acao))
        donas.setdefault(tecla, acao)
        if tecla in ocupadas:
            problemas.append(t("ocupada", tecla, acao, " ".join(ocupadas[tecla].split())))
    if problemas:
        raise Recusa("\n".join(problemas))


def executa(opcoes) -> None:
    if os.geteuid() == 0:
        raise Recusa(t("root"))
    pasta = pasta_config() / PASTA_COSMIC
    if not pasta.is_dir():
        raise Recusa(t("sem_cosmic", pasta))
    destino = pasta / "v1/custom"
    teclado = Teclado()
    texto, arquivo = le(destino)
    alheias = [e for e in arquivo.entradas if e.acao is None]

    novas, lista = [], []
    if not opcoes.remover:
        binario = Path(os.path.abspath(Path(opcoes.binario).expanduser()))
        if not os.access(binario, os.X_OK) or not binario.is_file():
            raise Recusa(t("sem_binario", binario))
        if binario.name != PROGRAMA:  # senão o script não reconheceria depois o que ele mesmo criou
            raise Recusa(t("sem_binario", binario.with_name(PROGRAMA)))
        lista = desejados(arquivo, pedidos(opcoes.trocas), teclado)
        ocupadas = {}
        for fabrica in (Path("/usr/share") / PASTA_COSMIC / "v1/defaults", pasta / "v1/defaults"):
            ocupadas.update((e.tecla, e.valor) for e in le(fabrica)[1].entradas)
        ocupadas.update((e.tecla, e.valor) for e in alheias)
        confere_conflitos(lista, ocupadas)
        nomes = nomes_das_acoes()
        for acao, tecla in lista:
            comando = f"{shlex.quote(str(binario))} --acao {acao}"
            novas.append(f"{tecla.ron('Guia do Exilado: ' + nomes.get(acao, acao))}: Spawn({aspas(comando)})")

    novo = arquivo.com(novas)
    # A prova: relê o que vai ser gravado. O alheio tem de ser o mesmo, e o do Guia o pedido.
    try:
        relido = Arquivo(novo)
    except ValueError as erro:
        raise Recusa(t("conferencia")) from erro
    identico = Counter((e.bruto.strip()) for e in relido.entradas if e.acao is None)
    if identico != Counter(e.bruto.strip() for e in alheias) or sorted(
        (e.acao, e.tecla) for e in relido.entradas if e.acao
    ) != sorted(lista):
        raise Recusa(t("conferencia"))

    print(t("titulo", destino))
    for acao, tecla in lista:
        print(f"  {str(tecla):<14} {nomes.get(acao, acao)}  ({acao})")
    if not lista:
        print(t("vazio"))
    if alheias:
        print(t("outros", len(alheias)))
    print()
    if novo == texto or (texto is None and not lista):
        print(t("igual"))
    elif opcoes.simular:
        print(t("simulado"))
    else:
        if texto is not None:
            copia = pasta / f"custom.{time.strftime('%Y%m%d-%H%M%S')}-{os.getpid()}.bak"
            grava(copia, texto)
            print(t("copia", copia))
        grava(destino, novo)
        print(t("gravado") if lista else t("removido"))


def main() -> int:
    leitor = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    leitor.add_argument("trocas", nargs="*", metavar="acao=tecla", help=t("ajuda_acao"))
    leitor.add_argument("--simular", "--dry-run", action="store_true", help=t("ajuda_simular"))
    leitor.add_argument("--remover", "--remove", action="store_true", help=t("ajuda_remover"))
    leitor.add_argument(
        "--binario", "--binary", default=str(PROJETO / "target/release" / PROGRAMA), help=t("ajuda_binario")
    )
    try:
        executa(leitor.parse_args())
    except Recusa as motivo:
        print(f"{motivo}\n{t('nada_gravado')}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
