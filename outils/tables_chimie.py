"""Produit src/science/chimie/tables.rs : demi-vies et modes de désintégration
(NUBASE2020), grandeurs thermochimiques standard (CODATA, NIST WebBook,
Wikipédia), potentiels standard d'oxydoréduction (Wikipédia, d'après le CRC).

    python3 -I outils/tables_chimie.py DOSSIER_DES_SOURCES src/science/chimie/tables.rs

Sources attendues dans DOSSIER_DES_SOURCES :
- nubase.txt : https://www-nds.iaea.org/amdc/ame2020/nubase_4.mas20.txt
- key1.html : https://codata.info/resources/databases/key1.html
- webbook/<formule>.html : NIST Chemistry WebBook (cTG=on, cTC=on, Units=SI)
- wiki/<page>.wiki : texte brut des pages de Wikipédia en anglais (action=raw)
- e0.wiki : « Standard electrode potential (data page) » (action=raw)
"""
import html
import math
import os
import re
import sys

D, OUT = sys.argv[1], sys.argv[2]

# ─── Formules : mini-lecteur pour vérifier les équations ────────────────

def lire_formule(t):
    """« MnO4^- » → ({'Mn': 1, 'O': 4}, -1) ; « e^- » → ({}, -1)."""
    t = t.strip()
    charge = 0
    if '^' in t:
        t, c = t.split('^', 1)
        s = -1 if c.endswith('-') else 1
        n = c.strip('+-')
        charge = s * (int(n) if n else 1)
    if t == 'e':
        return {}, -1
    pile = [{}]
    i = 0
    while i < len(t):
        c = t[i]
        if c in '([':
            pile.append({}); i += 1
        elif c in ')]':
            g = pile.pop(); i += 1
            m = re.match(r'\d+', t[i:])
            k = int(m.group(0)) if m else 1
            i += len(m.group(0)) if m else 0
            for a, n in g.items():
                pile[-1][a] = pile[-1].get(a, 0) + n * k
        elif c.isupper():
            m = re.match(r'[A-Z][a-z]?', t[i:])
            sym = m.group(0); i += len(sym)
            m = re.match(r'\d+', t[i:])
            k = int(m.group(0)) if m else 1
            i += len(m.group(0)) if m else 0
            pile[-1][sym] = pile[-1].get(sym, 0) + k
        else:
            raise ValueError(f'formule illisible : {t!r}')
    if len(pile) != 1:
        raise ValueError(f'parenthèses : {t!r}')
    return pile[0], charge


def bilan(cote):
    """[(coef, formule)] → (atomes, charge)."""
    at, q = {}, 0
    for k, f in cote:
        a, c = lire_formule(re.sub(r'\((s|l|g|aq)\)$', '', f))
        for s, n in a.items():
            at[s] = at.get(s, 0) + k * n
        q += k * c
    return at, q

# ─── NUBASE2020 ──────────────────────────────────────────────────────────

AN = 31556926.0  # NUBASE : 1 an = 365,2422 jours
UNITES = {'ys': 1e-24, 'zs': 1e-21, 'as': 1e-18, 'fs': 1e-15, 'ps': 1e-12, 'ns': 1e-9, 'us': 1e-6, 'ms': 1e-3,
          's': 1.0, 'm': 60.0, 'h': 3600.0, 'd': 86400.0, 'y': AN, 'ky': 1e3 * AN, 'My': 1e6 * AN, 'Gy': 1e9 * AN,
          'Ty': 1e12 * AN, 'Py': 1e15 * AN, 'Ey': 1e18 * AN, 'Zy': 1e21 * AN, 'Yy': 1e24 * AN}
MODES_CONNUS = {'A', 'B-', 'B+', 'EC', 'e+', 'IT', 'SF', 'p', '2p', 'n', '2n', 'B-n', 'B-2n', 'B-3n', 'B+p', 'B+2p',
                'B+A', 'B-A', 'ECp', 'EC2p', 'ECA', 'B+SF', 'B-SF', 'ECSF', '2B-', '2B+', '14C', '24Ne', '28Mg', '20Ne',
                '25Ne', '22Ne', '34Si', '20O', '23F', '26Ne', '3p', 'B-d', 'B-t', 'B+3p', 'ECF', '2EC', 'B-p'}


def demi_vie(champ, unite, inc):
    """→ (secondes, incertitude, approchée, borne) ; secondes = inf si stable, nan si inconnue."""
    c = champ.strip()
    if c == 'stbl':
        return math.inf, 0.0, False, ''
    if not c or c.startswith('p-unst') or not unite.strip():
        return math.nan, 0.0, False, ''
    borne = ''
    approchee = '#' in c or '~' in c
    if c[0] in '<>':
        borne = c[0]
        c = c[1:]
    c = c.replace('#', '').replace('~', '').strip()
    try:
        v = float(c)
    except ValueError:
        return math.nan, 0.0, False, ''
    f = UNITES[unite.strip()]
    try:
        u = float(inc.replace('#', '').strip()) if re.match(r'^[0-9.eE+-]+#?$', inc.strip()) else 0.0
    except ValueError:
        u = 0.0
    return v * f, u * f, approchee, borne


def modes(br):
    out = []
    for m in br.split(';'):
        m = m.strip()
        mm = re.match(r'^([A-Za-z0-9+-]+?)\s*([=~<>]|$)\s*([0-9.eE+-]*)', m)
        if not mm:
            continue
        code, op, val = mm.groups()
        if code == 'IS' or code not in MODES_CONNUS:
            continue
        code = code.rstrip('?')
        try:
            p = float(val) if val else math.nan
        except ValueError:
            p = math.nan
        out.append((code, p, op if op in '<>~' else ''))
    return out


nubase = []
isomeres = []
for ligne in open(f'{D}/nubase.txt', encoding='utf-8', errors='replace'):
    if ligne.startswith('#') or len(ligne) < 90:
        continue
    a = int(ligne[0:3])
    z = int(ligne[4:7])
    i = int(ligne[7])
    nom = ligne[11:16].strip()
    s, u, approx, borne = demi_vie(ligne[69:78], ligne[78:80], ligne[81:88])
    br = ligne[119:209].strip() if len(ligne) > 119 else ''
    ms = modes(br.replace('?', ''))
    if i == 0:
        nubase.append((z, a, s, u, approx, borne, ms))
    elif i in (1, 2) and ligne[16] in 'mn' and not math.isnan(s) and s >= 1.0:
        exc = ligne[42:54].replace('#', '').strip()
        try:
            e = float(exc)
        except ValueError:
            continue
        isomeres.append((z, a, ligne[16], e, s, u, approx, borne, ms))
nubase.sort()
isomeres.sort()

# ─── Thermochimie ────────────────────────────────────────────────────────

def nombre(txt):
    txt = txt.replace('−', '-').replace('&minus;', '-').replace(',', '').strip()
    m = re.match(r'^(-?[0-9]+\.?[0-9]*)\s*(?:±\s*([0-9.]+))?', txt)
    if not m:
        return None
    v = float(m.group(1))
    u = float(m.group(2)) if m.group(2) else 0.0
    return v, u


# 1. CODATA Key Values (Cox, Wagman, Medvedev 1989)
thermo = {}   # (formule, état) → dict
ordre = []


def ajouter(f, etat, dh, s, source, note=''):
    cle = (f, etat)
    if cle in thermo:
        return
    thermo[cle] = {'dh': dh, 's': s, 'source': source, 'note': note}
    ordre.append(cle)


t = open(f'{D}/key1.html', encoding='utf-8', errors='replace').read()
for r in re.findall(r'<tr[^>]*>(.*?)</tr>', t, re.S | re.I):
    cells = re.findall(r'<td[^>]*>(.*?)</td>', r, re.S | re.I)

    def propre(c):
        c = re.sub(r'<sub>\s*(.*?)\s*</sub>', r'_\1', c, flags=re.S | re.I)
        c = re.sub(r'<sup>\s*(.*?)\s*</sup>', r'^\1', c, flags=re.S | re.I)
        c = re.sub(r'<[^>]+>', ' ', c)
        return re.sub(r'\s+', ' ', html.unescape(c)).strip()
    cells = [propre(c) for c in cells]
    if len(cells) < 4 or not cells[1] or not re.match(r'^[a-z]', cells[1]):
        continue
    f = cells[0].replace(' ', '')
    if '/' in f:       # CdSO4·8/3H2O : indice fractionnaire
        continue
    # Al_2O_3 → Al2O3 ; Al^+3 → Al^3+ ; HS- → HS^-
    m = re.match(r'^(.*?)\^?([+-])(\d*)$', f.replace('_', ''))
    if m and m.group(1) and m.group(1)[-1] != '^' and (('^' in f) or f.endswith(('+', '-'))):
        f = f"{m.group(1)}^{m.group(3)}{m.group(2)}" if m.group(3) else f"{m.group(1)}^{m.group(2)}"
    else:
        f = f.replace('_', '')
    etat_txt = cells[1]
    etat = {'cr': 's', 'l': 'l', 'g': 'g', 'aq': 'aq'}[etat_txt.split(',')[0]]
    note = etat_txt.split(',', 1)[1].strip() if ',' in etat_txt else ''
    note = {'undissoc.': 'non dissocié', 'graphite': 'graphite', 'rhombic': 'rhomboédrique', 'corundum': 'corindon',
            'alpha quartz': 'quartz α', 'tetragonal': 'quadratique', 'white': 'blanc', 'red': 'rouge',
            'gamma': 'γ'}.get(note, note)
    dh = nombre(cells[2]) if cells[2] not in ('', '0') else (0.0, 0.0)
    s = nombre(cells[3])
    lire_formule(f)
    ajouter(f, etat, dh, s, 'C', note)

# 2. NIST-JANAF (Chase, 1998) : métaux dans leur état de référence (solide),
#    absents des valeurs clés du CODATA.
for fichier in sorted(os.listdir(f'{D}/janaf')):
    lignes = open(f'{D}/janaf/{fichier}', encoding='utf-8', errors='replace').read().split('\n')
    sym = fichier[:-4]
    for l in lignes:
        c = l.split('\t')
        if c[0] == '298.15' and c[5].strip() in ('0.', '0'):
            ajouter(sym, 's', (0.0, 0.0), (float(c[2]), 0.0), 'J')

# 3. NIST Chemistry WebBook : valeur de synthèse (« Review »), sinon moyenne
#    du NIST (« AVG »), sinon la mesure publiée la plus récente.
WEBBOOK_FORMULE = {'C3H8O-2': None, 'C-diamant': None, 'C6H6O': None}
PHASES = {'gas': 'g', 'liquid': 'l', 'solid': 's'}
NOMS_WEBBOOK = {}
for fichier in sorted(os.listdir(f'{D}/webbook')):
    base = fichier[:-5]
    if base in WEBBOOK_FORMULE:
        continue
    t = open(f'{D}/webbook/{fichier}', encoding='utf-8', errors='replace').read()
    if 'Not Found' in t[:3000] or 'Search Results' in t[:3000]:
        continue
    lignes = []
    for r in re.findall(r'<tr[^>]*>(.*?)</tr>', t, re.S):
        c = [re.sub(r'\s+', ' ', html.unescape(re.sub(r'<[^>]+>', ' ', x))).strip() for x in re.findall(r'<t[dh][^>]*>(.*?)</t[dh]>', r, re.S)]
        if c and re.match(r'^(Δ f H°|S°) ', c[0]):
            lignes.append(c)
    for phase, etat in PHASES.items():
        def choisir(motif):
            rang = [c for c in lignes if re.match(motif, c[0])]
            if not rang:
                return None
            for meth in ('Review', 'AVG'):
                x = [c for c in rang if len(c) > 3 and c[3] == meth]
                if x:
                    return nombre(x[0][1]), meth
            # Le WebBook range les mesures de la plus récente à la plus
            # ancienne : la plus récente.
            vals = [nombre(c[1]) for c in rang if nombre(c[1])]
            if not vals:
                return None
            return vals[0], 'récente'
        dh = choisir(rf'^Δ f H° {phase}$')
        if not dh:
            continue
        s = choisir(rf'^S° {phase},1 bar$') or choisir(rf'^S° {phase}$')
        f = base
        lire_formule(f.replace('(', '(').replace(')', ')'))
        ajouter(f, etat, dh[0], s[0] if s else None, 'N')

# 4. Wikipédia (fiches des corps, d'après le CRC Handbook et les tables NBS)
WIKI = [  # (formule, état, ΔfH, S)
    ('CaCO3', 's', -1207.0, 93.0), ('NaHCO3', 's', -950.8, 101.7), ('KNO3', 's', -494.00, None),
    ('HNO3', 'l', -207.0, 146.0), ('H2SO4', 'l', -814.0, 157.0), ('H2O2', 'l', -187.80, None),
    ('MnO2', 's', -520.0, 53.1), ('C6H12O6', 's', -1271.0, 209.2), ('KMnO4', 's', -813.4, 171.7),
    ('AgBr', 's', -100.0, 107.0), ('AgI', 's', -61.8, 115.5), ('BaSO4', 's', -1465.0, 132.0),
    ('BaCO3', 's', -1219.0, 112.0), ('CaSO4', 's', -1433.0, 107.0), ('Cu(OH)2', 's', -450.0, 108.0),
    ('PbCl2', 's', -359.41, 135.98), ('Ag2CrO4', 's', -731.7, 217.6), ('Ag2CO3', 's', -505.8, 167.4),
    ('Ag2SO4', 's', -715.9, 200.4), ('Ag2O', 's', -31.0, 122.0), ('ZnS', 's', -204.6, None),
    ('CdS', 's', -162.0, 65.0), ('MgCO3', 's', -1113.0, 65.7), ('SrSO4', 's', -1453.1, 117.0),
    ('Hg2Cl2', 's', -265.0, 196.0), ('C2H2O4', 's', None, 109.8), ('C3H6O', 'l', -248.4, 199.8),
    ('CH2O2', 'l', -425.0, 131.8), ('C2H4O2', 'l', None, 158.0), ('C6H8O7', 's', -1543.8, 252.1),
    ('C7H6O2', 's', -385.2, 167.6), ('H3PO4', 's', -1271.7, 150.8), ('NaOH', 's', -425.8, 64.4),
]
for f, etat, dh, s in WIKI:
    if dh is None:
        continue
    lire_formule(f)
    ajouter(f, etat, (dh, 0.0), (s, 0.0) if s is not None else None, 'W')

# État par défaut de chaque corps neutre (hors solution) : l'état de
# référence d'un élément (ΔfH = 0), sinon le plus stable à 25 °C (ΔfH − T·S
# le plus bas : les entropies des éléments sont les mêmes pour chaque état).
defaut = set()
par_formule = {}
for (f, e) in ordre:
    par_formule.setdefault(f, []).append(e)
for f, etats in par_formule.items():
    candidats = [e for e in etats if e != 'aq'] or etats
    ref = [e for e in candidats if thermo[(f, e)]['dh'][0] == 0.0]
    if ref:
        defaut.add((f, ref[0]))
        continue
    def g(e):
        x = thermo[(f, e)]
        return x['dh'][0] - 298.15 * (x['s'][0] if x['s'] else 0.0) / 1000.0 if x['s'] else x['dh'][0]
    defaut.add((f, min(candidats, key=g)))

# État réel à 25 °C sous 1 bar quand une entropie manque pour trancher (ou
# que l'ébullition est proche de 25 °C) : températures d'ébullition connues.
ETAT_25C = {'C3H8': 'g', 'C4H10O': 'l', 'CCl4': 'l', 'CHCl3': 'l', 'H2O2': 'l', 'N2O4': 'g', 'C2H4O': 'g',
            'C3H8O3': 'l', 'C10H8': 's', 'CH4N2O': 's', 'SiC': 's'}
for f, e in ETAT_25C.items():
    if (f, e) in thermo:
        for x in par_formule[f]:
            defaut.discard((f, x))
        defaut.add((f, e))

# ─── Potentiels standard ─────────────────────────────────────────────────

t = open(f'{D}/e0.wiki', encoding='utf-8', errors='replace').read()
debut = t.find('{|class="sortable wikitable')
t = t[debut:t.find('\n|}', debut)]


def nettoyer(c):
    c = re.sub(r'<ref[^>]*/>', '', c)
    c = re.sub(r'<ref[^>]*>.*?</ref>', '', c, flags=re.S)
    c = re.sub(r'\{\{rp\|[^}]*\}\}', '', c)
    c = re.sub(r'\[\[[^|\]]*\|([^\]]*)\]\]', r'\1', c)
    c = re.sub(r'\[\[([^\]]*)\]\]', r'\1', c)
    c = c.replace('&nbsp;', ' ').replace('–', '-').replace('−', '-').replace('&minus;', '-')
    c = re.sub(r'\{\{H\+[^}]*\}\}', 'H^+', c)
    c = re.sub(r'\{\{OH-[^}]*\}\}', 'OH^-', c)
    c = re.sub(r'\{\{H2O-nl\}\}', 'H2O', c)
    c = re.sub(r'\{\{CO2\}\}', 'CO2', c)
    c = re.sub(r'e<sup>-</sup>', 'e^-', c)

    def chem2(x):
        x = x.split('|')[-1]
        x = re.sub(r'_\{(\d+)\}', r'\1', x)
        x = re.sub(r'\((\d*)([+-])\)$', lambda k: f'^{k.group(1)}{k.group(2)}', x)
        if '^' not in x:
            x = re.sub(r'^(.*?[A-Za-z0-9\])])([+-])$', r'\1^\2', x)
        return x
    # {{chem2|…}} avec des accolades imbriquées (`ClO_{3}-`).
    while '{{chem2|' in c:
        i = c.index('{{chem2|')
        j, prof = i + 2, 2
        while j < len(c) and prof:
            prof += {'{': 1, '}': -1}.get(c[j], 0)
            j += 1
        c = c[:i] + chem2(c[i + 8:j - 2]) + c[j:]
    c = re.sub(r'\{\{(\d*[+-])\}\}', r'^\1', c)
    c = re.sub(r'<sub>(\d+)</sub>', r'\1', c)
    c = re.sub(r'<sup>(\d*[+-])</sup>', lambda k: '^' + (k.group(1) if len(k.group(1)) == 1 else k.group(1)[:-1] + k.group(1)[-1]), c)
    c = re.sub(r"'''|''", '', c)
    return re.sub(r'\s+', ' ', c).strip()


def termes(cote):
    out = []
    for p in re.split(r'\s\+\s', cote):
        p = p.strip()
        m = re.match(r'^(\d+(?:/\d+)?)\s+(.*)$', p)
        k, f = (m.group(1), m.group(2)) if m else ('1', p)
        if '/' in k:
            a, b = k.split('/')
            k = int(a) / int(b)
        out.append((int(k) if float(k).is_integer() else k, f.strip()))
    return out


potentiels = []
ecartes = 0
for bloc in t.split('\n|-')[1:]:
    cellules = []
    for l in bloc.split('\n'):
        if not l.startswith('|') or l.startswith('|-') or l.startswith('|}'):
            continue
        l = l[1:]
        if re.match(r'^\s*class="[^"]*"\s*\|', l):
            l = l.split('|', 1)[1]
        cellules.append(l.strip())
    if len(cellules) < 6:
        continue
    ox, red = nettoyer(cellules[1]), nettoyer(cellules[3])
    e = cellules[4].replace('−', '-').replace('–', '-').replace('&minus;', '-').replace(' ', '')
    e = re.sub(r'<ref.*', '', e)
    try:
        e = float(re.sub(r"'''", '', e))
        n = int(re.sub(r'\D', '', cellules[5]) or 0)
    except ValueError:
        ecartes += 1
        continue
    if '(Hg)' in ox + red or 'Hg)' in ox + red or n == 0:
        ecartes += 1
        continue
    try:
        g, d = termes(ox), termes(red)
        etats = re.compile(r'\((s|l|g|aq)\)$')
        for _, f in g + d:
            if re.search(r'\([a-z]+\)$', f) and not etats.search(f):
                raise ValueError(f)
        a1, q1 = bilan(g)
        a2, q2 = bilan(d)
        a1 = {k: v for k, v in a1.items() if v}
        a2 = {k: v for k, v in a2.items() if v}
        ne = sum(k for k, f in g if f == 'e^-')
        if a1 != a2 or abs(q1 - q2) > 1e-9 or ne != n:
            ecartes += 1
            continue
    except (ValueError, KeyError):
        ecartes += 1
        continue
    texte = ' + '.join((f'{k} ' if k != 1 else '') + f for k, f in g) + ' = ' + ' + '.join((f'{k} ' if k != 1 else '') + f for k, f in d)
    potentiels.append((texte, e))

# ─── Écriture ────────────────────────────────────────────────────────────

def flt(x):
    if math.isinf(x):
        return 'f64::INFINITY'
    if math.isnan(x):
        return 'f64::NAN'
    r = repr(float(x))
    return r if ('.' in r or 'e' in r) else r + '.0'


def opt(x):
    return 'None' if x is None else f'Some(({flt(x[0])}, {flt(x[1])}))'


L = []
L.append('//! Tables de la chimie. **Fichier produit par `outils/tables_chimie.py`, ne pas le modifier à la main.**')
L.append('//!')
L.append('//! - Demi-vies et modes de désintégration : NUBASE2020 (F. G. Kondev et al., Chin. Phys. C 45, 030001,')
L.append('//!   2021) ; 1 an = 365,2422 jours.')
L.append("//! - Enthalpies de formation et entropies standard à 298,15 K, sous 1 bar : « CODATA Key Values for")
L.append("//!   Thermodynamics » (Cox, Wagman, Medvedev, 1989), source `C` ; sinon NIST Chemistry WebBook")
L.append("//!   (valeur de synthèse, le plus souvent les tables NIST-JANAF, Chase 1998), source `N` (`J` : tables NIST-JANAF")
L.append("//!   elles-mêmes, pour les métaux dans leur état de référence) ; sinon les")
L.append("//!   fiches de Wikipédia en anglais (d'après le CRC Handbook et les tables NBS), source `W`.")
L.append("//! - Potentiels standard d'oxydoréduction à 25 °C : Wikipédia, « Standard electrode potential (data page) »")
L.append("//!   (surtout CRC Handbook, 87e éd., et Bard, Parsons, Jordan) ; seules les demi-équations équilibrées")
L.append('//!   (atomes, charges et électrons) sont gardées.')
L.append('')
L.append('// Des demi-vies valent 0,318 s : ce ne sont pas 1/π.')
L.append('#![allow(clippy::approx_constant)]')
L.append('')
L.append('/// (Z, A, demi-vie (s ; infini : stable ; NaN : inconnue), incertitude (s), approchée, borne (`<`, `>` ou rien), modes)')
L.append('pub type DemiVie = (u8, u16, f64, f64, bool, &\'static str, &\'static [(&\'static str, f64, &\'static str)]);')
L.append('')
L.append(f'/// {len(nubase)} noyaux dans leur état fondamental, rangés par Z puis A.')
L.append('pub static DEMI_VIES: &[DemiVie] = &[')
for z, a, s, u, approx, borne, ms in nubase:
    if z > 118 or z == 0:
        continue
    mt = ', '.join(f'("{c}", {flt(p)}, "{op}")' for c, p, op in ms)
    L.append(f'    ({z}, {a}, {flt(s)}, {flt(u)}, {str(approx).lower()}, "{borne}", &[{mt}]),')
L.append('];')
L.append('')
L.append('/// Isomères nucléaires de demi-vie d\'au moins une seconde : (Z, A, lettre, énergie d\'excitation (keV),')
L.append('/// demi-vie (s), incertitude (s), approchée, borne, modes).')
L.append('pub type Isomere = (u8, u16, char, f64, f64, f64, bool, &\'static str, &\'static [(&\'static str, f64, &\'static str)]);')
L.append('')
L.append('pub static ISOMERES: &[Isomere] = &[')
for z, a, lettre, e, s, u, approx, borne, ms in isomeres:
    if z > 118 or z == 0:
        continue
    mt = ', '.join(f'("{c}", {flt(p)}, "{op}")' for c, p, op in ms)
    L.append(f"    ({z}, {a}, '{lettre}', {flt(e)}, {flt(s)}, {flt(u)}, {str(approx).lower()}, \"{borne}\", &[{mt}]),")
L.append('];')
L.append('')
L.append('pub struct Thermo {')
L.append('    pub formule: &\'static str,')
L.append('    pub etat: &\'static str,')
L.append('    /// Enthalpie standard de formation (kJ/mol) et son incertitude.')
L.append('    pub dh: (f64, f64),')
L.append('    /// Entropie molaire standard (J/(K·mol)) et son incertitude.')
L.append('    pub s: Option<(f64, f64)>,')
L.append('    /// `C` (CODATA), `J` (NIST-JANAF), `N` (NIST WebBook), `W` (Wikipédia).')
L.append('    pub source: char,')
L.append('    pub note: &\'static str,')
L.append('    /// État retenu quand l\'état n\'est pas écrit.')
L.append('    pub defaut: bool,')
L.append('}')
L.append('')
L.append(f'/// {len(ordre)} corps.')
L.append('pub static THERMO: &[Thermo] = &[')
for (f, e) in ordre:
    x = thermo[(f, e)]
    L.append(f'    Thermo {{ formule: "{f}", etat: "{e}", dh: ({flt(x["dh"][0])}, {flt(x["dh"][1])}), s: {opt(x["s"])}, source: \'{x["source"]}\', note: "{x["note"]}", defaut: {str((f, e) in defaut).lower()} }},')
L.append('];')
L.append('')
L.append(f'/// {len(potentiels)} demi-équations « oxydant + n e⁻ = réducteur » et leur potentiel standard (V).')
L.append('pub static POTENTIELS: &[(&str, f64)] = &[')
for texte, e in potentiels:
    L.append(f'    ("{texte}", {flt(e)}),')
L.append('];')
open(OUT, 'w', encoding='utf-8').write('\n'.join(L) + '\n')
print(f'{len(nubase)} noyaux, {len(isomeres)} isomères, {len(ordre)} corps (thermochimie), {len(potentiels)} potentiels ({ecartes} lignes écartées)')
