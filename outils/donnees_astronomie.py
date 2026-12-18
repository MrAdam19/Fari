#!/usr/bin/env python3
"""Génère src/science/astronomie/donnees.rs à partir des sources publiques.

Usage : python3 outils/donnees_astronomie.py DOSSIER_SOURCES SORTIE.rs

Sources attendues dans DOSSIER_SOURCES :
- VSOP87D.mer … VSOP87D.nep : théorie VSOP87 (Bretagnon & Francou 1988),
  https://ftp.imcce.fr/pub/ephem/planets/vsop87/
- moonposition.go, nutation.go, pluto.go : tables de Meeus, « Astronomical
  Algorithms » (2e éd.) ch. 47, 22 et 37, transcrites par Sonia Keys
  (github.com/soniakeys/meeus, licence MIT)
- bsc5_catalog.gz : Yale Bright Star Catalogue, 5e éd. (CDS V/50)
- IAU-CSN.txt : noms propres d'étoiles de l'UAI (WGSN, E. Mamajek)
- vi42_data.dat : limites des constellations (Roman 1987, CDS VI/42)
- ngc2000.dat, ngc_names.dat : NGC 2000.0 (Sinnott 1988, CDS VII/118)
- cities15000.txt : villes de GeoNames (CC BY 4.0)
- eopc04.txt : UT1−UTC de l'IERS (série EOP 20 C04, Observatoire de Paris)
"""
import gzip
import math
import re
import sys
import unicodedata

SRC = sys.argv[1]
SORTIE = sys.argv[2]

# ---------------------------------------------------------------- VSOP87D
# Termes gardés : amplitude ≥ 3·10⁻⁷ (rad pour L et B, ua pour R). Erreur de
# troncature mesurée sur 1800-2200 : moins de 0,7″.
SEUIL = 3e-7
PLANETES = [("mer", "MERCURE", 0.387), ("ven", "VENUS", 0.723), ("ear", "TERRE", 1.0),
            ("mar", "MARS", 1.524), ("jup", "JUPITER", 5.203), ("sat", "SATURNE", 9.537),
            ("ura", "URANUS", 19.19), ("nep", "NEPTUNE", 30.07)]


def lire_vsop(p):
    series = {}
    cur = None
    for line in open(f"{SRC}/VSOP87D.{p}"):
        if "VSOP87" in line:
            m = re.search(r"VARIABLE (\d).*\*T\*\*(\d)", line)
            cur = (int(m.group(1)), int(m.group(2)))
            series[cur] = []
        else:
            f = line.split()
            series[cur].append((float(f[-3]), float(f[-2]), float(f[-1])))
    return series


def flottant(x):
    r = repr(float(x))
    if "e" in r or "E" in r:
        return r
    return r if "." in r else r + ".0"


def vsop_rs():
    out = []
    total = 0
    for code, nom, a in PLANETES:
        s = lire_vsop(code)
        variables = []
        for v in (1, 2, 3):
            seuil = SEUIL
            puissances = []
            k = 0
            while (v, k) in s:
                termes = [t for t in s[(v, k)] if t[0] >= seuil]
                total += len(termes)
                puissances.append("&[" + ", ".join(f"[{flottant(A)}, {flottant(B)}, {flottant(C)}]" for A, B, C in termes) + "]")
                k += 1
            variables.append("&[\n        " + ",\n        ".join(puissances) + ",\n    ]")
        out.append(f"pub static VSOP_{nom}: Vsop = [\n    " + ",\n    ".join(variables) + ",\n];\n")
    return "/// Séries VSOP87D tronquées : [L, B, R][puissance de τ][terme] = [A, B, C].\npub type Vsop = [&'static [&'static [[f64; 3]]]; 3];\n\n" + "\n".join(out), total


# ---------------------------------------------------------------- Meeus
def tableau_go(fichier, nom):
    t = open(f"{SRC}/{fichier}").read()
    i = t.index(f"var {nom} ")
    ligne = t[i:t.index("\n", i)]
    debut = t.index("}{", i) + 1 if "struct" in ligne else t.index("{", i)
    j = t.index("\n}", debut)
    lignes = []
    for m in re.finditer(r"\{([^{}]*)\}", t[debut + 1:j]):
        champs = [x.strip() for x in m.group(1).split(",") if x.strip()]
        if champs:
            lignes.append([float(eval(c.replace("/", "/1.0/"))) if "/" in c else float(c) for c in champs])
    return lignes


def meeus_rs():
    ta = tableau_go("moonposition.go", "ta")
    tb = tableau_go("moonposition.go", "tb")
    nut = tableau_go("nutation.go", "table22A")
    plu = tableau_go("pluto.go", "t37")
    assert len(ta) == 60 and len(tb) == 60, (len(ta), len(tb))
    assert len(nut) == 63, len(nut)
    assert len(plu) == 43, len(plu)
    def ent(x):
        return str(int(x))
    s = "/// Lune, termes en longitude et distance (Meeus, table 47.A) :\n/// D, M, M′, F, Σl (10⁻⁶ °), Σr (10⁻³ km).\n"
    s += "pub static LUNE_LR: [[i32; 6]; 60] = [\n" + "".join(f"    [{', '.join(ent(x) for x in l)}],\n" for l in ta) + "];\n\n"
    s += "/// Lune, termes en latitude (Meeus, table 47.B) : D, M, M′, F, Σb (10⁻⁶ °).\n"
    s += "pub static LUNE_B: [[i32; 5]; 60] = [\n" + "".join(f"    [{', '.join(ent(x) for x in l)}],\n" for l in tb) + "];\n\n"
    s += "/// Nutation (UAI 1980, Meeus table 22.A) : D, M, M′, F, Ω, puis\n/// Δψ = (s0 + s1·T) sin, Δε = (c0 + c1·T) cos, en 0,0001″.\n"
    s += "pub static NUTATION: [[f64; 9]; 63] = [\n" + "".join(f"    [{', '.join(flottant(x) for x in l)}],\n" for l in nut) + "];\n\n"
    s += "/// Pluton (Meeus, table 37.A) : i, j, k, puis l (A, B) en °, b (A, B)\n/// en °, r (A, B) en ua, écliptique et équinoxe J2000.\n"
    s += "pub static PLUTON: [[f64; 9]; 43] = [\n" + "".join(f"    [{', '.join(flottant(x) for x in l)}],\n" for l in plu) + "];\n"
    return s


# ---------------------------------------------------------------- Constellations
CONSTELLATIONS = [
    ("And", "Andromeda", "Andromedae", "Andromède"),
    ("Ant", "Antlia", "Antliae", "Machine pneumatique"),
    ("Aps", "Apus", "Apodis", "Oiseau de paradis"),
    ("Aqr", "Aquarius", "Aquarii", "Verseau"),
    ("Aql", "Aquila", "Aquilae", "Aigle"),
    ("Ara", "Ara", "Arae", "Autel"),
    ("Ari", "Aries", "Arietis", "Bélier"),
    ("Aur", "Auriga", "Aurigae", "Cocher"),
    ("Boo", "Bootes", "Bootis", "Bouvier"),
    ("Cae", "Caelum", "Caeli", "Burin"),
    ("Cam", "Camelopardalis", "Camelopardalis", "Girafe"),
    ("Cnc", "Cancer", "Cancri", "Cancer"),
    ("CVn", "Canes Venatici", "Canum Venaticorum", "Chiens de chasse"),
    ("CMa", "Canis Major", "Canis Majoris", "Grand Chien"),
    ("CMi", "Canis Minor", "Canis Minoris", "Petit Chien"),
    ("Cap", "Capricornus", "Capricorni", "Capricorne"),
    ("Car", "Carina", "Carinae", "Carène"),
    ("Cas", "Cassiopeia", "Cassiopeiae", "Cassiopée"),
    ("Cen", "Centaurus", "Centauri", "Centaure"),
    ("Cep", "Cepheus", "Cephei", "Céphée"),
    ("Cet", "Cetus", "Ceti", "Baleine"),
    ("Cha", "Chamaeleon", "Chamaeleontis", "Caméléon"),
    ("Cir", "Circinus", "Circini", "Compas"),
    ("Col", "Columba", "Columbae", "Colombe"),
    ("Com", "Coma Berenices", "Comae Berenices", "Chevelure de Bérénice"),
    ("CrA", "Corona Australis", "Coronae Australis", "Couronne australe"),
    ("CrB", "Corona Borealis", "Coronae Borealis", "Couronne boréale"),
    ("Crv", "Corvus", "Corvi", "Corbeau"),
    ("Crt", "Crater", "Crateris", "Coupe"),
    ("Cru", "Crux", "Crucis", "Croix du Sud"),
    ("Cyg", "Cygnus", "Cygni", "Cygne"),
    ("Del", "Delphinus", "Delphini", "Dauphin"),
    ("Dor", "Dorado", "Doradus", "Dorade"),
    ("Dra", "Draco", "Draconis", "Dragon"),
    ("Equ", "Equuleus", "Equulei", "Petit Cheval"),
    ("Eri", "Eridanus", "Eridani", "Éridan"),
    ("For", "Fornax", "Fornacis", "Fourneau"),
    ("Gem", "Gemini", "Geminorum", "Gémeaux"),
    ("Gru", "Grus", "Gruis", "Grue"),
    ("Her", "Hercules", "Herculis", "Hercule"),
    ("Hor", "Horologium", "Horologii", "Horloge"),
    ("Hya", "Hydra", "Hydrae", "Hydre"),
    ("Hyi", "Hydrus", "Hydri", "Hydre mâle"),
    ("Ind", "Indus", "Indi", "Indien"),
    ("Lac", "Lacerta", "Lacertae", "Lézard"),
    ("Leo", "Leo", "Leonis", "Lion"),
    ("LMi", "Leo Minor", "Leonis Minoris", "Petit Lion"),
    ("Lep", "Lepus", "Leporis", "Lièvre"),
    ("Lib", "Libra", "Librae", "Balance"),
    ("Lup", "Lupus", "Lupi", "Loup"),
    ("Lyn", "Lynx", "Lyncis", "Lynx"),
    ("Lyr", "Lyra", "Lyrae", "Lyre"),
    ("Men", "Mensa", "Mensae", "Table"),
    ("Mic", "Microscopium", "Microscopii", "Microscope"),
    ("Mon", "Monoceros", "Monocerotis", "Licorne"),
    ("Mus", "Musca", "Muscae", "Mouche"),
    ("Nor", "Norma", "Normae", "Règle"),
    ("Oct", "Octans", "Octantis", "Octant"),
    ("Oph", "Ophiuchus", "Ophiuchi", "Ophiuchus"),
    ("Ori", "Orion", "Orionis", "Orion"),
    ("Pav", "Pavo", "Pavonis", "Paon"),
    ("Peg", "Pegasus", "Pegasi", "Pégase"),
    ("Per", "Perseus", "Persei", "Persée"),
    ("Phe", "Phoenix", "Phoenicis", "Phénix"),
    ("Pic", "Pictor", "Pictoris", "Peintre"),
    ("Psc", "Pisces", "Piscium", "Poissons"),
    ("PsA", "Piscis Austrinus", "Piscis Austrini", "Poisson austral"),
    ("Pup", "Puppis", "Puppis", "Poupe"),
    ("Pyx", "Pyxis", "Pyxidis", "Boussole"),
    ("Ret", "Reticulum", "Reticuli", "Réticule"),
    ("Sge", "Sagitta", "Sagittae", "Flèche"),
    ("Sgr", "Sagittarius", "Sagittarii", "Sagittaire"),
    ("Sco", "Scorpius", "Scorpii", "Scorpion"),
    ("Scl", "Sculptor", "Sculptoris", "Sculpteur"),
    ("Sct", "Scutum", "Scuti", "Écu de Sobieski"),
    ("Ser", "Serpens", "Serpentis", "Serpent"),
    ("Sex", "Sextans", "Sextantis", "Sextant"),
    ("Tau", "Taurus", "Tauri", "Taureau"),
    ("Tel", "Telescopium", "Telescopii", "Télescope"),
    ("Tri", "Triangulum", "Trianguli", "Triangle"),
    ("TrA", "Triangulum Australe", "Trianguli Australis", "Triangle austral"),
    ("Tuc", "Tucana", "Tucanae", "Toucan"),
    ("UMa", "Ursa Major", "Ursae Majoris", "Grande Ourse"),
    ("UMi", "Ursa Minor", "Ursae Minoris", "Petite Ourse"),
    ("Vel", "Vela", "Velorum", "Voiles"),
    ("Vir", "Virgo", "Virginis", "Vierge"),
    ("Vol", "Volans", "Volantis", "Poisson volant"),
    ("Vul", "Vulpecula", "Vulpeculae", "Petit Renard"),
]
assert len(CONSTELLATIONS) == 88
IDX = {c[0].lower(): i for i, c in enumerate(CONSTELLATIONS)}


def limites():
    rows = []
    for line in open(f"{SRC}/vi42_data.dat"):
        if line.strip():
            rows.append((float(line[1:8]), float(line[9:16]), float(line[17:25]), IDX[line[26:29].lower()]))
    return rows


# Précession rigoureuse (Meeus 21.2-21.4), utilisée pour ranger les étoiles
# sans désignation dans leur constellation (limites de 1875).
def jd_annee_besselienne(b):
    return 2415020.3135 + (b - 1900.0) * 365.242198781


def precesser(ra, dec, jd0, jd):
    T = (jd0 - 2451545.0) / 36525
    t = (jd - jd0) / 36525
    s = 1 / 3600
    zeta = ((2306.2181 + 1.39656 * T - 0.000139 * T * T) * t + (0.30188 - 0.000344 * T) * t * t + 0.017998 * t ** 3) * s
    z = ((2306.2181 + 1.39656 * T - 0.000139 * T * T) * t + (1.09468 + 0.000066 * T) * t * t + 0.018203 * t ** 3) * s
    th = ((2004.3109 - 0.85330 * T - 0.000217 * T * T) * t - (0.42665 + 0.000217 * T) * t * t - 0.041833 * t ** 3) * s
    zeta, z, th = map(math.radians, (zeta, z, th))
    a, d = math.radians(ra), math.radians(dec)
    A = math.cos(d) * math.sin(a + zeta)
    B = math.cos(th) * math.cos(d) * math.cos(a + zeta) - math.sin(th) * math.sin(d)
    C = math.sin(th) * math.cos(d) * math.cos(a + zeta) + math.cos(th) * math.sin(d)
    return (math.degrees(math.atan2(A, B) + z)) % 360, math.degrees(math.asin(C))


def constellation_de(ra, dec, lim):
    ra1875, dec1875 = precesser(ra, dec, 2451545.0, jd_annee_besselienne(1875.0))
    h = ra1875 / 15
    for lo, up, dlo, i in lim:
        if dec1875 >= dlo and lo <= h < up:
            return i
    raise ValueError((ra, dec))


# ---------------------------------------------------------------- Étoiles
GRECS = {"Alp": "α", "Bet": "β", "Gam": "γ", "Del": "δ", "Eps": "ε", "Zet": "ζ", "Eta": "η", "The": "θ",
         "Iot": "ι", "Kap": "κ", "Lam": "λ", "Mu": "μ", "Nu": "ν", "Xi": "ξ", "Omi": "ο", "Pi": "π",
         "Rho": "ρ", "Sig": "σ", "Tau": "τ", "Ups": "υ", "Phi": "φ", "Chi": "χ", "Psi": "ψ", "Ome": "ω"}
EXPOSANTS = "⁰¹²³⁴⁵⁶⁷⁸⁹"
# Noms français usuels (les noms de l'UAI restent reconnus).
NOMS_FR = {"Vega": "Véga", "Altair": "Altaïr", "Betelgeuse": "Bételgeuse", "Aldebaran": "Aldébaran",
           "Antares": "Antarès", "Regulus": "Régulus", "Saiph": "Saïph", "Polaris": "Étoile polaire",
           "Rigil Kentaurus": "Alpha du Centaure", "Algieba": "Algieba", "Fomalhaut": "Fomalhaut",
           "Alpheratz": "Alphératz", "Denebola": "Dénébola", "Rasalhague": "Rasalhague",
           "Menkalinan": "Menkalinan", "Alhena": "Alhéna", "Mira": "Mira", "Spica": "Spica"}
ALIAS = {"Polaris": ["Polaris", "Polaire"], "Rigil Kentaurus": ["Rigil Kentaurus", "Alpha Centauri", "Rigil Kent"],
         "Spica": ["Épi", "Épi de la Vierge"], "Hadar": ["Agena"], "Toliman": ["Alpha du Centaure B"]}
MAG_MAX = 5.5


def sans_accents(s):
    return "".join(c for c in unicodedata.normalize("NFD", s) if unicodedata.category(c) != "Mn")


def etoiles(lim):
    noms = {}
    for line in open(f"{SRC}/IAU-CSN.txt", encoding="utf-8"):
        if line.startswith("#") or not line.strip():
            continue
        m = re.match(r"(.{18})(.{18})(HR\s+\d+)", line)
        if m:
            noms[int(m.group(3).split()[1])] = m.group(2).strip()
    res = []
    with gzip.open(f"{SRC}/bsc5_catalog.gz", "rt", encoding="latin-1") as f:
        for line in f:
            line = line.rstrip("\n").ljust(197)
            if not line[102:107].strip() or not line[75:77].strip():
                continue
            hr = int(line[0:4])
            vmag = float(line[102:107])
            if vmag > MAG_MAX and hr not in noms:
                continue
            ra = (int(line[75:77]) + int(line[77:79]) / 60 + float(line[79:83]) / 3600) * 15
            dec = int(line[84:86]) + int(line[86:88]) / 60 + int(line[88:90]) / 3600
            if line[83] == "-":
                dec = -dec
            flam, bayer, exp, con = line[4:7].strip(), line[7:10].strip(), line[10].strip(), line[11:14].strip()
            if con:
                ci = IDX[con.lower()]
                if bayer:
                    lettre = GRECS.get(bayer, bayer)
                    desig = lettre + (EXPOSANTS[int(exp)] if exp.isdigit() else "") + " " + CONSTELLATIONS[ci][0]
                else:
                    desig = flam + " " + CONSTELLATIONS[ci][0]
            else:
                ci = constellation_de(ra, dec, lim)
                desig = ""
            bv = float(line[109:114]) if line[109:114].strip() else float("nan")
            sp = line[127:147].strip()
            pmra = float(line[148:154]) if line[148:154].strip() else 0.0
            pmde = float(line[154:160]) if line[154:160].strip() else 0.0
            par = float(line[161:166]) if line[161:166].strip() and line[160] != "D" else float("nan")
            vr = float(line[166:170]) if line[166:170].strip() else float("nan")
            iau = noms.get(hr, "")
            nom = NOMS_FR.get(iau, iau)
            alias = []
            if iau and iau != nom:
                alias.append(iau)
            alias += [a for a in ALIAS.get(iau, []) if a not in alias and a != nom]
            res.append((hr, nom, "|".join(alias), desig, ci, ra, dec, vmag, bv, sp, pmra, pmde, par, vr))
    return res


def f32(x):
    if x != x:
        return "f32::NAN"
    r = repr(float(x))
    return r if ("." in r or "e" in r) else r + ".0"


def chaine(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


# ---------------------------------------------------------------- Messier
MESSIER_NOMS = {
    1: "Nébuleuse du Crabe", 6: "Amas du Papillon", 7: "Amas de Ptolémée", 8: "Nébuleuse de la Lagune",
    11: "Amas du Canard sauvage", 13: "Grand amas d'Hercule", 16: "Nébuleuse de l'Aigle",
    17: "Nébuleuse Oméga", 20: "Nébuleuse Trifide", 22: "Grand amas du Sagittaire",
    24: "Nuage stellaire du Sagittaire", 27: "Nébuleuse de l'Haltère", 31: "Galaxie d'Andromède",
    33: "Galaxie du Triangle", 40: "Winnecke 4", 42: "Grande nébuleuse d'Orion",
    43: "Nébuleuse de De Mairan", 44: "Amas de la Crèche", 45: "Pléiades", 51: "Galaxie du Tourbillon",
    57: "Nébuleuse de l'Anneau", 63: "Galaxie du Tournesol", 64: "Galaxie de l'Œil noir",
    76: "Petite nébuleuse de l'Haltère", 81: "Galaxie de Bode", 82: "Galaxie du Cigare",
    83: "Galaxie du Moulinet austral", 87: "Virgo A", 97: "Nébuleuse du Hibou",
    101: "Galaxie du Moulinet", 104: "Galaxie du Sombrero",
}
TYPES = {"Gx": "galaxie", "OC": "amas ouvert", "Gb": "amas globulaire", "Nb": "nébuleuse",
         "Pl": "nébuleuse planétaire", "C+N": "amas et nébuleuse", "Ast": "astérisme", "D*": "étoile double",
         "*": "étoile"}
# Objets sans entrée NGC/IC (Sinnott 1988, p. XXII ; SEDS) et M102 = NGC 5866.
MESSIER_HORS_NGC = {
    24: ("", "Ast", (18, 16.9), (-1, 18, 29), "Sgr", 90.0, 4.6, "nuage stellaire"),
    40: ("", "D*", (12, 22.4), (1, 58, 5), "UMa", 0.8, 8.4, None),
    45: ("", "OC", (3, 47.0), (1, 24, 7), "Tau", 110.0, 1.6, None),
}


def messier(lim):
    ngc = {}
    for line in open(f"{SRC}/ngc2000.dat", encoding="latin-1"):
        line = line.rstrip("\n").ljust(99)
        ngc[line[0:5].strip()] = line
    corr = {}
    for line in open(f"{SRC}/ngc_names.dat", encoding="latin-1"):
        m = re.match(r"M\s+(\d+)\s*$", line[:35])
        if m and line[36:41].strip():
            corr.setdefault(int(m.group(1)), line[36:41].strip())
    corr[102] = "5866"
    res = []
    for n in range(1, 111):
        if n in MESSIER_HORS_NGC:
            ident, typ, (h, mn), (sg, d, dm), con, taille, mag, t2 = MESSIER_HORS_NGC[n]
            ra = (h + mn / 60) * 15
            dec = sg * (d + dm / 60)
            typ_fr = t2 or TYPES[typ]
        else:
            ident = corr[n]
            l = ngc[ident]
            typ = l[6:9].strip()
            ra = (int(l[10:12]) + float(l[13:17]) / 60) * 15
            dec = int(l[20:22]) + int(l[23:25]) / 60
            if l[19] == "-":
                dec = -dec
            con = l[29:32].strip()
            taille = float(l[33:38]) if l[33:38].strip() else float("nan")
            mag = float(l[40:44]) if l[40:44].strip() else float("nan")
            typ_fr = TYPES.get(typ, typ)
        if ident:
            ident = ("IC " + ident[1:]) if ident.startswith("I") else "NGC " + ident
        res.append((n, ident, typ_fr, MESSIER_NOMS.get(n, ""), ra, dec, IDX[con.lower()], taille, mag))
    return res


# ---------------------------------------------------------------- Villes et fuseaux
# (nom français, nom GeoNames, pays)
VILLES = [
    ("Paris", "Paris", "FR"), ("Marseille", "Marseille", "FR"), ("Lyon", "Lyon", "FR"),
    ("Toulouse", "Toulouse", "FR"), ("Nice", "Nice", "FR"), ("Nantes", "Nantes", "FR"),
    ("Montpellier", "Montpellier", "FR"), ("Strasbourg", "Strasbourg", "FR"), ("Bordeaux", "Bordeaux", "FR"),
    ("Lille", "Lille", "FR"), ("Rennes", "Rennes", "FR"), ("Reims", "Reims", "FR"), ("Toulon", "Toulon", "FR"),
    ("Saint-Étienne", "Saint-Etienne", "FR"), ("Le Havre", "Le Havre", "FR"), ("Grenoble", "Grenoble", "FR"),
    ("Dijon", "Dijon", "FR"), ("Angers", "Angers", "FR"), ("Nîmes", "Nimes", "FR"),
    ("Clermont-Ferrand", "Clermont-Ferrand", "FR"), ("Le Mans", "Le Mans", "FR"),
    ("Aix-en-Provence", "Aix-en-Provence", "FR"), ("Brest", "Brest", "FR"), ("Tours", "Tours", "FR"),
    ("Amiens", "Amiens", "FR"), ("Limoges", "Limoges", "FR"), ("Annecy", "Annecy", "FR"),
    ("Perpignan", "Perpignan", "FR"), ("Metz", "Metz", "FR"), ("Besançon", "Besancon", "FR"),
    ("Orléans", "Orleans", "FR"), ("Rouen", "Rouen", "FR"), ("Caen", "Caen", "FR"), ("Nancy", "Nancy", "FR"),
    ("Avignon", "Avignon", "FR"), ("Poitiers", "Poitiers", "FR"), ("La Rochelle", "La Rochelle", "FR"),
    ("Pau", "Pau", "FR"), ("Bayonne", "Bayonne", "FR"), ("Ajaccio", "Ajaccio", "FR"), ("Bastia", "Bastia", "FR"),
    ("Saint-Denis de La Réunion", "Saint-Denis", "RE"), ("Fort-de-France", "Fort-de-France", "MQ"),
    ("Pointe-à-Pitre", "Pointe-a-Pitre", "GP"), ("Cayenne", "Cayenne", "GF"), ("Mamoudzou", "Mamoudzou", "YT"),
    ("Nouméa", "Noumea", "NC"), ("Papeete", "Papeete", "PF"),
    ("Bruxelles", "Brussels", "BE"), ("Liège", "Liege", "BE"), ("Namur", "Namur", "BE"),
    ("Charleroi", "Charleroi", "BE"), ("Anvers", "Antwerp", "BE"), ("Gand", "Gent", "BE"),
    ("Genève", "Geneva", "CH"), ("Lausanne", "Lausanne", "CH"), ("Berne", "Bern", "CH"), ("Zurich", "Zuerich", "CH"),
    ("Neuchâtel", "Neuchatel", "CH"), ("Fribourg", "Fribourg", "CH"), ("Sion", "Sitten", "CH"), ("Bâle", "Basel", "CH"),
    ("Luxembourg", "Luxembourg", "LU"), ("Monaco", "Monaco", "MC"),
    ("Montréal", "Montreal", "CA"), ("Québec", "Quebec", "CA"), ("Ottawa", "Ottawa", "CA"),
    ("Gatineau", "Gatineau", "CA"), ("Sherbrooke", "Sherbrooke", "CA"), ("Toronto", "Toronto", "CA"),
    ("Vancouver", "Vancouver", "CA"), ("Moncton", "Moncton", "CA"),
    ("Dakar", "Dakar", "SN"), ("Abidjan", "Abidjan", "CI"), ("Alger", "Algiers", "DZ"), ("Oran", "Oran", "DZ"),
    ("Tunis", "Tunis", "TN"), ("Rabat", "Rabat", "MA"), ("Casablanca", "Casablanca", "MA"),
    ("Marrakech", "Marrakesh", "MA"), ("Kinshasa", "Kinshasa", "CD"), ("Brazzaville", "Brazzaville", "CG"),
    ("Yaoundé", "Yaounde", "CM"), ("Douala", "Douala", "CM"), ("Libreville", "Libreville", "GA"),
    ("Bamako", "Bamako", "ML"), ("Niamey", "Niamey", "NE"), ("Ouagadougou", "Ouagadougou", "BF"),
    ("Antananarivo", "Antananarivo", "MG"), ("Lomé", "Lome", "TG"), ("Cotonou", "Cotonou", "BJ"),
    ("Conakry", "Conakry", "GN"), ("Nouakchott", "Nouakchott", "MR"), ("N'Djaména", "N'Djamena", "TD"),
    ("Bangui", "Bangui", "CF"), ("Djibouti", "Djibouti", "DJ"), ("Port-Louis", "Port Louis", "MU"),
    ("Kigali", "Kigali", "RW"), ("Bujumbura", "Bujumbura", "BI"), ("Le Caire", "Cairo", "EG"),
    ("Port-au-Prince", "Port-au-Prince", "HT"), ("New York", "New York City", "US"),
    ("Los Angeles", "Los Angeles", "US"), ("Chicago", "Chicago", "US"), ("Washington", "Washington", "US"),
    ("Mexico", "Mexico City", "MX"), ("Rio de Janeiro", "Rio de Janeiro", "BR"), ("São Paulo", "Sao Paulo", "BR"),
    ("Buenos Aires", "Buenos Aires", "AR"), ("Lima", "Lima", "PE"), ("Bogota", "Bogota", "CO"),
    ("Londres", "London", "GB"), ("Berlin", "Berlin", "DE"), ("Madrid", "Madrid", "ES"),
    ("Barcelone", "Barcelona", "ES"), ("Lisbonne", "Lisbon", "PT"), ("Rome", "Rome", "IT"),
    ("Amsterdam", "Amsterdam", "NL"), ("Vienne", "Vienna", "AT"), ("Prague", "Prague", "CZ"),
    ("Varsovie", "Warsaw", "PL"), ("Athènes", "Athens", "GR"), ("Moscou", "Moscow", "RU"),
    ("Stockholm", "Stockholm", "SE"), ("Oslo", "Oslo", "NO"), ("Copenhague", "Copenhagen", "DK"),
    ("Helsinki", "Helsinki", "FI"), ("Dublin", "Dublin", "IE"), ("Reykjavik", "Reykjavik", "IS"),
    ("Istanbul", "Istanbul", "TR"), ("Tokyo", "Tokyo", "JP"), ("Pékin", "Beijing", "CN"),
    ("Shanghai", "Shanghai", "CN"), ("Hong Kong", "Hong Kong", "HK"), ("Séoul", "Seoul", "KR"),
    ("Bombay", "Mumbai", "IN"), ("New Delhi", "New Delhi", "IN"), ("Bangkok", "Bangkok", "TH"),
    ("Hanoï", "Hanoi", "VN"), ("Hô Chi Minh-Ville", "Ho Chi Minh City", "VN"), ("Phnom Penh", "Phnom Penh", "KH"),
    ("Vientiane", "Vientiane", "LA"), ("Singapour", "Singapore", "SG"), ("Dubaï", "Dubai", "AE"),
    ("Téhéran", "Tehran", "IR"), ("Sydney", "Sydney", "AU"), ("Melbourne", "Melbourne", "AU"),
    ("Auckland", "Auckland", "NZ"),
]

# Fuseaux : décalage d'hiver (minutes) et règle d'heure d'été actuelle.
REGLES = {"aucune": 0, "UE": 1, "AmN": 2, "AusSE": 3, "NZ": 4, "Egypte": 5}
FUSEAUX = {
    "Europe/Paris": (60, "UE"), "Europe/Brussels": (60, "UE"), "Europe/Zurich": (60, "UE"),
    "Europe/Luxembourg": (60, "UE"), "Europe/Monaco": (60, "UE"), "Europe/Berlin": (60, "UE"),
    "Europe/Madrid": (60, "UE"), "Europe/Rome": (60, "UE"), "Europe/Amsterdam": (60, "UE"),
    "Europe/Vienna": (60, "UE"), "Europe/Prague": (60, "UE"), "Europe/Warsaw": (60, "UE"),
    "Europe/Stockholm": (60, "UE"), "Europe/Oslo": (60, "UE"), "Europe/Copenhagen": (60, "UE"),
    "Europe/Athens": (120, "UE"), "Europe/Helsinki": (120, "UE"), "Europe/London": (0, "UE"),
    "Europe/Dublin": (0, "UE"), "Europe/Lisbon": (0, "UE"), "Europe/Moscow": (180, "aucune"),
    "Europe/Istanbul": (180, "aucune"), "Atlantic/Reykjavik": (0, "aucune"),
    "Indian/Reunion": (240, "aucune"), "America/Martinique": (-240, "aucune"),
    "America/Guadeloupe": (-240, "aucune"), "America/Cayenne": (-180, "aucune"),
    "Indian/Mayotte": (180, "aucune"), "Pacific/Noumea": (660, "aucune"), "Pacific/Tahiti": (-600, "aucune"),
    "America/Toronto": (-300, "AmN"), "America/Montreal": (-300, "AmN"), "America/Vancouver": (-480, "AmN"),
    "America/Moncton": (-240, "AmN"), "America/New_York": (-300, "AmN"), "America/Chicago": (-360, "AmN"),
    "America/Los_Angeles": (-480, "AmN"), "America/Port-au-Prince": (-300, "AmN"),
    "America/Mexico_City": (-360, "aucune"), "America/Sao_Paulo": (-180, "aucune"),
    "America/Argentina/Buenos_Aires": (-180, "aucune"), "America/Lima": (-300, "aucune"),
    "America/Bogota": (-300, "aucune"),
    "Africa/Dakar": (0, "aucune"), "Africa/Abidjan": (0, "aucune"), "Africa/Algiers": (60, "aucune"),
    "Africa/Tunis": (60, "aucune"), "Africa/Casablanca": (60, "aucune"), "Africa/Kinshasa": (60, "aucune"),
    "Africa/Brazzaville": (60, "aucune"), "Africa/Douala": (60, "aucune"), "Africa/Libreville": (60, "aucune"),
    "Africa/Bamako": (0, "aucune"), "Africa/Niamey": (60, "aucune"), "Africa/Ouagadougou": (0, "aucune"),
    "Indian/Antananarivo": (180, "aucune"), "Africa/Lome": (0, "aucune"), "Africa/Porto-Novo": (60, "aucune"),
    "Africa/Conakry": (0, "aucune"), "Africa/Nouakchott": (0, "aucune"), "Africa/Ndjamena": (60, "aucune"),
    "Africa/Bangui": (60, "aucune"), "Africa/Djibouti": (180, "aucune"), "Indian/Mauritius": (240, "aucune"),
    "Africa/Kigali": (120, "aucune"), "Africa/Bujumbura": (120, "aucune"), "Africa/Cairo": (120, "Egypte"),
    "Asia/Tokyo": (540, "aucune"), "Asia/Shanghai": (480, "aucune"), "Asia/Hong_Kong": (480, "aucune"),
    "Asia/Seoul": (540, "aucune"), "Asia/Kolkata": (330, "aucune"), "Asia/Bangkok": (420, "aucune"),
    "Asia/Ho_Chi_Minh": (420, "aucune"), "Asia/Phnom_Penh": (420, "aucune"), "Asia/Vientiane": (420, "aucune"),
    "Asia/Singapore": (480, "aucune"), "Asia/Dubai": (240, "aucune"), "Asia/Tehran": (210, "aucune"),
    "Australia/Sydney": (600, "AusSE"), "Australia/Melbourne": (600, "AusSE"), "Pacific/Auckland": (720, "NZ"),
    "UTC": (0, "aucune"),
}


def villes():
    cand = {}
    for line in open(f"{SRC}/cities15000.txt", encoding="utf-8"):
        f = line.rstrip("\n").split("\t")
        cle = (f[2], f[8])
        pop = int(f[14] or 0)
        if cle not in cand or pop > cand[cle][0]:
            elev = f[15] or f[16]
            cand[cle] = (pop, float(f[4]), float(f[5]), int(elev) if elev and int(elev) > -100 else 0, f[17])
    res = []
    for fr, ascii_nom, pays in VILLES:
        if (ascii_nom, pays) not in cand:
            raise SystemExit(f"ville introuvable : {ascii_nom} ({pays})")
        pop, lat, lon, alt, tz = cand[(ascii_nom, pays)]
        if tz not in FUSEAUX:
            raise SystemExit(f"fuseau non décrit : {tz} ({fr})")
        res.append((fr, pays, lat, lon, alt, tz))
    return res


# ---------------------------------------------------------------- ΔT
SAUTS = [(1972, 1, 10), (1972, 7, 11), (1973, 1, 12), (1974, 1, 13), (1975, 1, 14), (1976, 1, 15), (1977, 1, 16),
         (1978, 1, 17), (1979, 1, 18), (1980, 1, 19), (1981, 7, 20), (1982, 7, 21), (1983, 7, 22), (1985, 7, 23),
         (1988, 1, 24), (1990, 1, 25), (1991, 1, 26), (1992, 7, 27), (1993, 7, 28), (1994, 7, 29), (1996, 1, 30),
         (1997, 7, 31), (1999, 1, 32), (2006, 1, 33), (2009, 1, 34), (2012, 7, 35), (2015, 7, 36), (2017, 1, 37)]


def tai_utc(a, m):
    v = 10
    for (sa, sm, s) in SAUTS:
        if (a, m) >= (sa, sm):
            v = s
    return v


def delta_t():
    ut1 = {}
    for line in open(f"{SRC}/eopc04.txt"):
        if line.startswith("#") or not line.strip():
            continue
        f = line.split()
        a, m, j = int(f[0]), int(f[1]), int(f[2])
        if j == 1 and a >= 1973:
            ut1[(a, m)] = float(f[7])
    cles = sorted(ut1)
    assert cles[0] == (1973, 1)
    valeurs = []
    for (a, m) in cles:
        valeurs.append(32.184 + tai_utc(a, m) - ut1[(a, m)])
    return cles[0], valeurs


# ---------------------------------------------------------------- Écriture
def main():
    lim = limites()
    vs, nvsop = vsop_rs()
    ets = etoiles(lim)
    mes = messier(lim)
    vil = villes()
    (a0, m0), dt = delta_t()
    o = []
    o.append("//! Données d'astronomie, générées par `outils/donnees_astronomie.py` :\n"
             "//! ne pas modifier à la main. Sources : VSOP87D (Bretagnon & Francou 1988,\n"
             "//! IMCCE), tables de Meeus (« Astronomical Algorithms », 2e éd., transcrites\n"
             "//! par S. Keys, licence MIT), Yale Bright Star Catalogue 5e éd. (CDS V/50),\n"
             "//! noms d'étoiles de l'UAI (WGSN), limites des constellations (Roman 1987,\n"
             "//! CDS VI/42), NGC 2000.0 (CDS VII/118), GeoNames (CC BY 4.0), IERS EOP 20 C04.\n"
             + '//!\n//! Tables de Meeus (LUNE_LR, LUNE_B, NUTATION, PLUTON) reprises de\n//! https://github.com/soniakeys/meeus :\n//!\n//! Copyright 2018 Sonia Keys\n//!\n//! Permission is hereby granted, free of charge, to any person obtaining a copy\n//! of this software and associated documentation files (the "Software"), to deal\n//! in the Software without restriction, including without limitation the rights\n//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell\n//! copies of the Software, and to permit persons to whom the Software is\n//! furnished to do so, subject to the following conditions:\n//!\n//! The above copyright notice and this permission notice shall be included in all\n//! copies or substantial portions of the Software.\n//!\n//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\n//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\n//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\n//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\n//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\n//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\n//! SOFTWARE.\n'
             "#![allow(clippy::approx_constant, clippy::excessive_precision, clippy::unreadable_literal)]\n")
    o.append(vs)
    o.append(meeus_rs())
    o.append("#[derive(Debug)]\npub struct Constellation {\n    pub abr: &'static str,\n    pub latin: &'static str,\n    pub genitif: &'static str,\n    pub nom: &'static str,\n}\n\n")
    o.append("pub static CONSTELLATIONS: [Constellation; 88] = [\n" + "".join(
        f"    Constellation {{ abr: {chaine(a)}, latin: {chaine(l)}, genitif: {chaine(g)}, nom: {chaine(n)} }},\n" for a, l, g, n in CONSTELLATIONS) + "];\n\n")
    o.append("/// Limites des constellations (équinoxe 1875) : AD min (h), AD max (h),\n/// déclinaison min (°), constellation. À parcourir dans l'ordre.\n")
    o.append("pub static LIMITES: [(f32, f32, f32, u8); %d] = [\n" % len(lim) + "".join(f"    ({f32(a)}, {f32(b)}, {f32(c)}, {i}),\n" for a, b, c, i in lim) + "];\n\n")
    o.append("#[derive(Debug)]\npub struct Etoile {\n    pub hr: u16,\n    pub nom: &'static str,\n    /// Autres noms reconnus, séparés par « | ».\n    pub alias: &'static str,\n    pub designation: &'static str,\n    pub constellation: u8,\n    /// J2000, en degrés.\n    pub ad: f64,\n    pub dec: f64,\n    pub mag: f32,\n    pub bv: f32,\n    pub spectre: &'static str,\n    /// Mouvement propre (″/an ; en AD : μα·cos δ).\n    pub pm_ad: f32,\n    pub pm_dec: f32,\n    /// Parallaxe trigonométrique (″).\n    pub parallaxe: f32,\n    /// Vitesse radiale (km/s).\n    pub vr: f32,\n}\n\n")
    o.append("#[allow(clippy::too_many_arguments)]\nconst fn e(hr: u16, nom: &'static str, alias: &'static str, designation: &'static str, constellation: u8, ad: f64, dec: f64, mag: f32, bv: f32, spectre: &'static str, pm_ad: f32, pm_dec: f32, parallaxe: f32, vr: f32) -> Etoile {\n    Etoile { hr, nom, alias, designation, constellation, ad, dec, mag, bv, spectre, pm_ad, pm_dec, parallaxe, vr }\n}\nconst N: f32 = f32::NAN;\n\n")
    def g(x):
        return "N" if x != x else f32(x)
    o.append(f"/// Étoiles du Bright Star Catalogue jusqu'à la magnitude {MAG_MAX}, et toutes\n/// celles qui ont un nom propre : e(HR, nom, alias, désignation, constellation,\n/// AD (°), déc. (°), V, B−V, spectre, μα·cos δ (″/an), μδ (″/an), parallaxe (″), vr (km/s)).\npub static ETOILES: [Etoile; {len(ets)}] = [\n" + "".join(
        f"    e({hr}, {chaine(nom)}, {chaine(al)}, {chaine(de)}, {ci}, {flottant(round(ra, 6))}, {flottant(round(dec, 6))}, {g(vm)}, {g(bv)}, {chaine(sp)}, {g(pa)}, {g(pd)}, {g(pr)}, {g(vr)}),\n"
        for hr, nom, al, de, ci, ra, dec, vm, bv, sp, pa, pd, pr, vr in ets) + "];\n\n")
    o.append("#[derive(Debug)]\npub struct Messier {\n    pub numero: u8,\n    pub ngc: &'static str,\n    pub sorte: &'static str,\n    pub nom: &'static str,\n    /// J2000, en degrés.\n    pub ad: f64,\n    pub dec: f64,\n    pub constellation: u8,\n    /// Plus grande dimension (′).\n    pub taille: f32,\n    pub mag: f32,\n}\n\n")
    o.append("pub static MESSIER: [Messier; 110] = [\n" + "".join(
        f"    Messier {{ numero: {n}, ngc: {chaine(ng)}, sorte: {chaine(t)}, nom: {chaine(nm)}, ad: {flottant(round(ra, 5))}, dec: {flottant(round(dec, 5))}, constellation: {ci}, taille: {f32(ta)}, mag: {f32(mg)} }},\n"
        for n, ng, t, nm, ra, dec, ci, ta, mg in mes) + "];\n\n")
    o.append("#[derive(Clone, Copy, PartialEq, Eq, Debug)]\npub enum Regle {\n    Aucune,\n    /// Union européenne : dernier dimanche de mars → dernier dimanche d'octobre, à 1 h UTC.\n    Ue,\n    /// États-Unis, Canada, Haïti : 2e dimanche de mars → 1er dimanche de novembre, à 2 h locales.\n    AmN,\n    /// Sud-est de l'Australie : 1er dimanche d'octobre → 1er dimanche d'avril.\n    AusSe,\n    /// Nouvelle-Zélande : dernier dimanche de septembre → 1er dimanche d'avril.\n    Nz,\n    /// Égypte : dernier vendredi d'avril → dernier jeudi d'octobre.\n    Egypte,\n}\n\n")
    regle_rs = {"aucune": "Aucune", "UE": "Ue", "AmN": "AmN", "AusSE": "AusSe", "NZ": "Nz", "Egypte": "Egypte"}
    o.append("#[derive(Debug, PartialEq)]\npub struct Fuseau {\n    pub nom: &'static str,\n    /// Décalage d'heure d'hiver (minutes).\n    pub decalage: i32,\n    pub regle: Regle,\n}\n\n")
    o.append(f"pub static FUSEAUX: [Fuseau; {len(FUSEAUX)}] = [\n" + "".join(
        f"    Fuseau {{ nom: {chaine(n)}, decalage: {d}, regle: Regle::{regle_rs[r]} }},\n" for n, (d, r) in FUSEAUX.items()) + "];\n\n")
    o.append("#[derive(Debug)]\npub struct Ville {\n    pub nom: &'static str,\n    pub pays: &'static str,\n    pub latitude: f64,\n    pub longitude: f64,\n    pub altitude: f32,\n    pub fuseau: &'static str,\n}\n\n")
    o.append(f"pub static VILLES: [Ville; {len(vil)}] = [\n" + "".join(
        f"    Ville {{ nom: {chaine(n)}, pays: {chaine(p)}, latitude: {flottant(la)}, longitude: {flottant(lo)}, altitude: {f32(al)}, fuseau: {chaine(tz)} }},\n"
        for n, p, la, lo, al, tz in vil) + "];\n\n")
    o.append(f"/// ΔT = TT − UT1 (s) au 1er de chaque mois depuis {a0:04d}-{m0:02d}\n/// (32,184 s + TAI−UTC − (UT1−UTC) de l'IERS).\npub const DELTA_T_DEBUT: (i32, u32) = ({a0}, {m0});\npub static DELTA_T: [f64; {len(dt)}] = [\n" +
             "".join("    " + ", ".join(f"{x:.4f}" for x in dt[i:i + 8]) + ",\n" for i in range(0, len(dt), 8)) + "];\n")
    open(SORTIE, "w", encoding="utf-8").write("".join(o))
    print(f"{nvsop} termes VSOP87, {len(ets)} étoiles ({sum(1 for e in ets if e[1])} nommées), {len(mes)} Messier, {len(vil)} villes, {len(dt)} valeurs de ΔT")


main()
