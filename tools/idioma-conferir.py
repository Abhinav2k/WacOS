# Confere os dicionários contra o inglês (a lista de chaves de referência), do mesmo jeito que o
# rust-teste/comum/build.rs os junta: src/comum/idioma_<código>.inc (o C++, quando existe) +
# rust-teste/comum/idioma/idioma_<código>.inc + ajustes-windows_<código>.inc. Assim os idiomas
# que só existem no Rust (ar, zh_tw) também entram. Chaves que faltam saem em inglês até alguém
# traduzir; formato diferente (%d/%ls que não bate com o inglês) é erro.
#   python tools/idioma-conferir.py            -> resumo por idioma
#   python tools/idioma-conferir.py fr         -> lista as chaves que faltam em francês
#   python tools/idioma-conferir.py zh_tw      -> idem, chinês tradicional
import glob, os, re, sys

AQUI = os.path.dirname(os.path.abspath(__file__))
CPP = os.path.join(AQUI, '..', 'src', 'comum')
RUST = os.path.join(AQUI, '..', 'rust-teste', 'comum', 'idioma')
PAR = re.compile(r'\{ L"(.*)", L"(.*)" \},?\s*$')
FMT = re.compile(r'%[-+ #0]*\d*(?:\.\d+)?(ll|l|z|h|)([diouxXeEfFgGaAcsp%])')


def desescapar(s):
    # as chaves com \u201C no .inc são o mesmo texto que a chave com o caractere literal
    s = re.sub(r'\\u([0-9a-fA-F]{4})', lambda m: chr(int(m.group(1), 16)), s)
    s = re.sub(r'\\x([0-9a-fA-F]+)', lambda m: chr(int(m.group(1), 16)), s)
    return s.replace('\\n', '\n').replace('\\t', '\t').replace('\\"', '"').replace('\\\\', '\\')


def ler(caminho, d):
    if os.path.exists(caminho):
        for linha in open(caminho, encoding='utf-8-sig'):
            m = PAR.match(linha)
            if m:
                d[desescapar(m.group(1))] = desescapar(m.group(2))
    return d


def dicionario(cod):
    d = {}
    ler(os.path.join(CPP, f'idioma_{cod}.inc'), d)
    ler(os.path.join(RUST, f'idioma_{cod}.inc'), d)
    ler(os.path.join(RUST, f'ajustes-windows_{cod}.inc'), d)
    return d


def formato(s):
    s = re.sub(r'%\d+', '', s)  # %1, %2: marcadores substituídos depois, não são printf
    # ordenado: reordenar os %ls na frase é tradução normal, faltar/sobrar é que é erro
    return sorted(m.groups() for m in FMT.finditer(s) if m.group(2) != '%')


en = dicionario('en')
so = sys.argv[1] if len(sys.argv) > 1 else None
codigos = sorted(
    {os.path.basename(c)[7:-4] for c in glob.glob(os.path.join(CPP, 'idioma_*.inc'))}
    | {os.path.basename(c)[7:-4] for c in glob.glob(os.path.join(RUST, 'idioma_*.inc'))}
)
erros = 0
for cod in codigos:
    if cod == 'en' or (so and cod != so):
        continue
    d = dicionario(cod)
    falta = [k for k in en if k not in d]
    ruins = [k for k in en if k in d and formato(d[k]) != formato(en[k])]
    erros += len(ruins)
    print(f'{cod}: {len(en) - len(falta)}/{len(en)} traduzidas, {len(falta)} faltando, {len(ruins)} com formato diferente')
    for k in ruins:
        print('   FORMATO', repr(k), '->', repr(d[k]))
    if so:
        for k in falta:
            print('   FALTA', repr(k), '(en:', repr(en[k]) + ')')
sys.exit(1 if erros else 0)
