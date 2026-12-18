import csv, re, html, sys
D = sys.argv[1]; OUT = sys.argv[2]
NOMS = """hydrogène hélium lithium béryllium bore carbone azote oxygène fluor néon sodium magnésium aluminium silicium phosphore soufre chlore argon potassium calcium scandium titane vanadium chrome manganèse fer cobalt nickel cuivre zinc gallium germanium arsenic sélénium brome krypton rubidium strontium yttrium zirconium niobium molybdène technétium ruthénium rhodium palladium argent cadmium indium étain antimoine tellure iode xénon césium baryum lanthane cérium praséodyme néodyme prométhium samarium europium gadolinium terbium dysprosium holmium erbium thulium ytterbium lutécium hafnium tantale tungstène rhénium osmium iridium platine or mercure thallium plomb bismuth polonium astate radon francium radium actinium thorium protactinium uranium neptunium plutonium américium curium berkélium californium einsteinium fermium mendélévium nobélium lawrencium rutherfordium dubnium seaborgium bohrium hassium meitnérium darmstadtium roentgenium copernicium nihonium flérovium moscovium livermorium tennesse oganesson""".split()
assert len(NOMS) == 118
FAMILLE = {'Nonmetal': 'non-métal', 'Noble gas': 'gaz noble', 'Alkali metal': 'métal alcalin',
  'Alkaline earth metal': 'métal alcalino-terreux', 'Metalloid': 'métalloïde', 'Halogen': 'halogène',
  'Post-transition metal': 'métal pauvre', 'Transition metal': 'métal de transition',
  'Lanthanide': 'lanthanide', 'Actinide': 'actinide'}
ETAT = {'Gas': 'gaz', 'Liquid': 'liquide', 'Solid': 'solide', 'Expected to be a Solid': 'solide (prévu)', 'Expected to be a Gas': 'gaz (prévu)'}
# Isotope le plus stable (nombre de masse) des éléments sans masse atomique
# standard, quand le NIST n'en donne pas : valeurs du tableau de l'IUPAC.
PLUS_STABLE = {95: 243, 96: 247, 97: 247, 98: 251, 99: 252, 100: 257, 101: 258, 102: 259, 103: 262, 104: 267, 105: 268, 106: 269, 107: 270, 108: 269, 109: 278, 110: 281, 111: 282, 112: 285,
  113: 286, 114: 290, 115: 290, 116: 293, 117: 294, 118: 294}

def valeur_inc(s):
    """« 12.0000000(00) » → (12.0, 0.0, estimée) ; « 84.95058(43#) » → estimée."""
    s = s.strip()
    m = re.fullmatch(r'([0-9.]+)\(([0-9]+)(#?)\)', s)
    if not m:
        m2 = re.fullmatch(r'([0-9.]+)(#?)', s)
        if m2: return float(m2.group(1)), 0.0, bool(m2.group(2))
        return None
    v, u, est = m.group(1), m.group(2), bool(m.group(3))
    dec = len(v.split('.')[1]) if '.' in v else 0
    return float(v), int(u) * 10 ** -dec, est

pub = list(csv.DictReader(open(f'{D}/pubchem.csv', encoding='utf-8')))
assert len(pub) == 118
t = open(f'{D}/ciaaw_abrege.html', encoding='utf-8', errors='replace').read()
abr = {}
for r in re.findall(r'<tr[^>]*>(.*?)</tr>', t, re.S):
    c = [html.unescape(re.sub(r'<[^>]+>', '', x)).strip() for x in re.findall(r'<t[dh][^>]*>(.*?)</t[dh]>', r, re.S)]
    if c and c[0].isdigit():
        m = re.fullmatch(r'([0-9.]+)\s*±\s*([0-9.]+)', c[3].replace('\u00a0', ' '))
        abr[int(c[0])] = (float(m.group(1)), float(m.group(2))) if m else None
assert len(abr) == 118, len(abr)

nuc, saw = [], {}
for bloc in open(f'{D}/nist_tous.txt', encoding='utf-8', errors='replace').read().split('Atomic Number = ')[1:]:
    champs = dict(re.findall(r'^([A-Za-z ]+?) = (.*)$', 'Atomic Number = ' + bloc, re.M))
    z = int(champs['Atomic Number']); a = int(champs['Mass Number'])
    m = valeur_inc(champs['Relative Atomic Mass'])
    if m is None: print('masse illisible', z, a, champs['Relative Atomic Mass'], file=sys.stderr); continue
    ic = champs.get('Isotopic Composition', '').replace('&nbsp;', '').strip()
    ab = valeur_inc(ic) if ic else None
    nuc.append((z, a, m[0], m[1], m[2], ab[0] if ab else -1.0, ab[1] if ab else 0.0))
    s = champs.get('Standard Atomic Weight', '').strip()
    mm = re.fullmatch(r'\[(\d+)\]', s)
    if mm: saw[z] = int(mm.group(1))
nuc.sort(key=lambda x: (x[0], x[1]))
# Un seul nucléide par (Z, A) : D et T sont des nucléides de l'hydrogène.
vus = set(); uniques = []
for n in nuc:
    if (n[0], n[1]) not in vus: vus.add((n[0], n[1])); uniques.append(n)

def opt(x):
    x = x.strip()
    return f'Some({float(x)!r})' if x not in ('', '-') else 'None'
def ox(s):
    v = [int(x.strip().replace('+', '')) for x in s.split(',') if x.strip()]
    return '&[' + ', '.join(map(str, v)) + ']'

L = []
L.append('//! Données des éléments et des nucléides. **Fichier produit par un script, ne pas le modifier à la main.**')
L.append('//!')
L.append('//! - Masses atomiques abrégées et leur incertitude : CIAAW (IUPAC), « Abridged Standard')
L.append('//!   Atomic Weights » (ciaaw.org). Éléments sans masse atomique standard : nombre de masse')
L.append('//!   de l\'isotope le plus stable (NIST, sinon tableau périodique de l\'IUPAC).')
L.append('//! - Nucléides (masses, compositions isotopiques) : NIST, « Atomic Weights and Isotopic')
L.append('//!   Compositions for All Elements » (masses de l\'AME 2020) ; `estimee` : valeur notée `#`.')
L.append('//! - Électronégativité (Pauling), rayon atomique (pm), énergie d\'ionisation et affinité')
L.append('//!   électronique (eV), états d\'oxydation, état standard, températures de fusion et')
L.append('//!   d\'ébullition (K), masse volumique (g/cm³), famille, année de découverte, couleur CPK :')
L.append('//!   PubChem (NCBI), tableau périodique.')
L.append('')
L.append('pub struct DonneesElement {')
for ch in ['pub z: u8', 'pub sym: &\'static str', 'pub nom: &\'static str', 'pub nom_en: &\'static str',
           'pub masse: f64', 'pub inc_masse: f64', '/// Pas de masse atomique standard : `masse` est un nombre de masse.\n    pub radioactif: bool',
           'pub famille: &\'static str', 'pub electronegativite: Option<f64>', 'pub rayon: Option<f64>',
           'pub ionisation: Option<f64>', 'pub affinite: Option<f64>', 'pub oxydation: &\'static [i8]',
           'pub etat: &\'static str', 'pub fusion: Option<f64>', 'pub ebullition: Option<f64>',
           'pub masse_volumique: Option<f64>', '/// 0 : connu depuis l\'Antiquité.\n    pub decouverte: u16', 'pub couleur: &\'static str']:
    L.append(f'    {ch},')
L.append('}')
L.append('')
L.append('pub struct Nucleide {')
L.append('    pub z: u8,\n    pub a: u16,\n    /// Masse atomique (u) et son incertitude-type.\n    pub masse: f64,\n    pub inc: f64,\n    pub estimee: bool,\n    /// Abondance naturelle (fraction) ; négative si nulle ou inconnue.\n    pub abondance: f64,\n    pub inc_abondance: f64,')
L.append('}')
L.append('')
L.append('pub static ELEMENTS: [DonneesElement; 118] = [')
for i, e in enumerate(pub):
    z = i + 1; assert int(e['AtomicNumber']) == z
    if abr[z]: m, u, rad = abr[z][0], abr[z][1], 'false'
    else: m, u, rad = float(saw.get(z) or PLUS_STABLE[z]), 0.0, 'true'
    dec = 0 if e['YearDiscovered'] == 'Ancient' else int(e['YearDiscovered'])
    L.append(f'    DonneesElement {{ z: {z}, sym: "{e["Symbol"]}", nom: "{NOMS[i]}", nom_en: "{e["Name"].lower()}", masse: {m!r}, inc_masse: {u!r}, radioactif: {rad}, '
             f'famille: "{FAMILLE[e["GroupBlock"]]}", electronegativite: {opt(e["Electronegativity"])}, rayon: {opt(e["AtomicRadius"])}, '
             f'ionisation: {opt(e["IonizationEnergy"])}, affinite: {opt(e["ElectronAffinity"])}, oxydation: {ox(e["OxidationStates"])}, '
             f'etat: "{ETAT[e["StandardState"]]}", fusion: {opt(e["MeltingPoint"])}, ebullition: {opt(e["BoilingPoint"])}, '
             f'masse_volumique: {opt(e["Density"])}, decouverte: {dec}, couleur: "{e["CPKHexColor"]}" }},')
L.append('];')
L.append('')
L.append('const fn n(z: u8, a: u16, masse: f64, inc: f64, estimee: bool, abondance: f64, inc_abondance: f64) -> Nucleide {')
L.append('    Nucleide { z, a, masse, inc, estimee, abondance, inc_abondance }')
L.append('}')
L.append('')
L.append(f'/// {len(uniques)} nucléides, rangés par Z puis A.')
L.append('pub const NUCLEIDES: &[Nucleide] = &[')
for z, a, m, u, est, ab, uab in uniques:
    L.append(f'    n({z}, {a}, {m!r}, {float("%.3g" % u)!r}, {str(est).lower()}, {ab!r}, {float("%.3g" % uab)!r}),')
L.append('];')
open(OUT, 'w', encoding='utf-8').write('\n'.join(L) + '\n')
rad = [(z, ELM) for z, ELM in ((z, abr[z]) for z in range(1, 119)) if not ELM]
print('éléments radioactifs :', [(pub[z-1]['Symbol'], saw.get(z, PLUS_STABLE.get(z))) for z, _ in rad])
print('nucléides :', len(uniques))
