//! Noms des espèces chimiques : ions, composés courants, et nomenclature
//! systématique dans les deux sens (`Fe2(SO4)3` ↔ « sulfate de fer(III) »,
//! `N2O4` ↔ « tétraoxyde de diazote », `C8H18` ↔ « octane »).

use std::sync::OnceLock;

use super::element;
use super::formule::{self, Formule};
use crate::science::{normaliser, normaliser_espaces};

/// Ions polyatomiques et ions particuliers : (formule, nom sans « ion »).
pub static IONS: &[(&str, &str)] = &[
    ("H^+", "hydrogène"), ("H3O^+", "oxonium"), ("NH4^+", "ammonium"), ("Hg2^2+", "mercure(I)"), ("UO2^2+", "uranyle"),
    ("NO2^+", "nitronium"), ("CH3NH3^+", "méthylammonium"), ("C6H5NH3^+", "anilinium"), ("C5H5NH^+", "pyridinium"),
    ("OH^-", "hydroxyde"), ("O^2-", "oxyde"), ("O2^2-", "peroxyde"), ("O2^-", "superoxyde"), ("H^-", "hydrure"),
    ("CN^-", "cyanure"), ("SCN^-", "thiocyanate"), ("OCN^-", "cyanate"), ("N3^-", "azoture"),
    ("NO3^-", "nitrate"), ("NO2^-", "nitrite"),
    ("SO4^2-", "sulfate"), ("HSO4^-", "hydrogénosulfate"), ("SO3^2-", "sulfite"), ("HSO3^-", "hydrogénosulfite"),
    ("S2O3^2-", "thiosulfate"), ("S4O6^2-", "tétrathionate"), ("S2O8^2-", "peroxodisulfate"), ("S2O5^2-", "disulfite"),
    ("HS^-", "hydrogénosulfure"),
    ("CO3^2-", "carbonate"), ("HCO3^-", "hydrogénocarbonate"), ("C2O4^2-", "oxalate"), ("HC2O4^-", "hydrogénooxalate"),
    ("CH3COO^-", "éthanoate"), ("HCOO^-", "méthanoate"), ("C6H5COO^-", "benzoate"), ("C2H5COO^-", "propanoate"),
    ("PO4^3-", "phosphate"), ("HPO4^2-", "hydrogénophosphate"), ("H2PO4^-", "dihydrogénophosphate"),
    ("P2O7^4-", "diphosphate"), ("AsO4^3-", "arséniate"),
    ("ClO^-", "hypochlorite"), ("ClO2^-", "chlorite"), ("ClO3^-", "chlorate"), ("ClO4^-", "perchlorate"),
    ("BrO^-", "hypobromite"), ("BrO3^-", "bromate"), ("IO^-", "hypoiodite"), ("IO3^-", "iodate"), ("IO4^-", "periodate"),
    ("MnO4^-", "permanganate"), ("MnO4^2-", "manganate"), ("CrO4^2-", "chromate"), ("Cr2O7^2-", "dichromate"),
    ("SiO3^2-", "métasilicate"), ("SiO4^4-", "orthosilicate"), ("BO3^3-", "borate"), ("B4O7^2-", "tétraborate"),
    ("AlO2^-", "aluminate"), ("ZnO2^2-", "zincate"), ("MoO4^2-", "molybdate"), ("WO4^2-", "tungstate"),
    ("[Fe(CN)6]^3-", "hexacyanoferrate(III)"), ("[Fe(CN)6]^4-", "hexacyanoferrate(II)"),
    ("[Cu(NH3)4]^2+", "tétraamminecuivre(II)"), ("[Ag(NH3)2]^+", "diammineargent(I)"),
    ("I3^-", "triiodure"), ("C^4-", "carbure"), ("C2^2-", "acétylure"),
];

/// Anions monoatomiques : « -ure » (et l'oxyde).
fn anion_simple(z: u8) -> Option<&'static str> {
    Some(match z {
        1 => "hydrure", 5 => "borure", 6 => "carbure", 7 => "nitrure", 8 => "oxyde", 9 => "fluorure", 14 => "siliciure",
        15 => "phosphure", 16 => "sulfure", 17 => "chlorure", 33 => "arséniure", 34 => "séléniure", 35 => "bromure",
        52 => "tellurure", 53 => "iodure", _ => return None,
    })
}

/// Racines des éléments dans les noms binaires (« dichlorure », « de soufre »).
fn racine_anion(z: u8) -> Option<&'static str> {
    anion_simple(z)
}

/// Composés courants : formule, puis noms (le premier est le nom affiché).
pub static COMPOSES: &[(&str, &[&str])] = &[
    ("H2O", &["eau", "water", "oxyde de dihydrogène"]),
    ("H2O2", &["peroxyde d'hydrogène", "eau oxygénée"]),
    ("D2O", &["eau lourde"]),
    ("H2", &["dihydrogène", "hydrogène gazeux"]), ("O2", &["dioxygène"]), ("N2", &["diazote"]), ("O3", &["ozone", "trioxygène"]),
    ("F2", &["difluor"]), ("Cl2", &["dichlore"]), ("Br2", &["dibrome"]), ("I2", &["diiode"]), ("P4", &["phosphore blanc", "tétraphosphore"]),
    ("S8", &["cyclooctasoufre", "octasoufre"]),
    ("NH3", &["ammoniac", "ammonia"]), ("N2H4", &["hydrazine"]), ("NH2OH", &["hydroxylamine"]),
    ("CO", &["monoxyde de carbone"]), ("CO2", &["dioxyde de carbone", "gaz carbonique"]),
    ("NO", &["monoxyde d'azote"]), ("NO2", &["dioxyde d'azote"]), ("N2O", &["protoxyde d'azote", "monoxyde de diazote"]),
    ("N2O4", &["tétraoxyde de diazote", "peroxyde d'azote"]), ("N2O5", &["pentaoxyde de diazote"]),
    ("SO2", &["dioxyde de soufre"]), ("SO3", &["trioxyde de soufre"]), ("H2S", &["sulfure d'hydrogène"]),
    ("HCl", &["chlorure d'hydrogène", "acide chlorhydrique"]), ("HBr", &["bromure d'hydrogène", "acide bromhydrique"]),
    ("HI", &["iodure d'hydrogène", "acide iodhydrique"]), ("HF", &["fluorure d'hydrogène", "acide fluorhydrique"]),
    ("HCN", &["cyanure d'hydrogène", "acide cyanhydrique"]),
    ("HNO3", &["acide nitrique"]), ("HNO2", &["acide nitreux"]), ("H2SO4", &["acide sulfurique"]), ("H2SO3", &["acide sulfureux"]),
    ("H3PO4", &["acide phosphorique", "acide orthophosphorique"]), ("H2CO3", &["acide carbonique"]),
    ("HClO", &["acide hypochloreux"]), ("HClO2", &["acide chloreux"]), ("HClO3", &["acide chlorique"]), ("HClO4", &["acide perchlorique"]),
    ("HIO3", &["acide iodique"]), ("H3BO3", &["acide borique"]), ("HN3", &["acide azothydrique"]),
    ("NaCl", &["chlorure de sodium", "sel", "sel de cuisine", "halite"]), ("NaOH", &["hydroxyde de sodium", "soude"]),
    ("KOH", &["hydroxyde de potassium", "potasse"]), ("CaO", &["oxyde de calcium", "chaux vive"]),
    ("Ca(OH)2", &["hydroxyde de calcium", "chaux éteinte"]), ("CaCO3", &["carbonate de calcium", "calcaire", "calcite"]),
    ("NaHCO3", &["hydrogénocarbonate de sodium", "bicarbonate de sodium", "bicarbonate de soude"]),
    ("Na2CO3", &["carbonate de sodium"]), ("NaClO", &["hypochlorite de sodium"]), ("KMnO4", &["permanganate de potassium"]),
    ("K2Cr2O7", &["dichromate de potassium"]), ("CuSO4", &["sulfate de cuivre(II)", "sulfate de cuivre"]),
    ("CuSO4·5H2O", &["sulfate de cuivre(II) pentahydraté", "sulfate de cuivre pentahydraté"]),
    ("CaSO4·2H2O", &["sulfate de calcium dihydraté", "gypse"]), ("Fe2O3", &["oxyde de fer(III)", "hématite", "rouille"]),
    ("Fe3O4", &["magnétite", "oxyde magnétique de fer"]), ("Al2O3", &["oxyde d'aluminium", "alumine", "corindon"]),
    ("SiO2", &["dioxyde de silicium", "silice", "quartz"]), ("TiO2", &["dioxyde de titane"]), ("MnO2", &["dioxyde de manganèse"]),
    // Chimie organique
    ("CH4", &["méthane"]), ("C2H6", &["éthane"]), ("C3H8", &["propane"]), ("C4H10", &["butane"]),
    ("C2H4", &["éthène", "éthylène"]), ("C2H2", &["éthyne", "acétylène"]), ("C3H6", &["propène", "propylène"]),
    ("C6H6", &["benzène"]), ("C6H5CH3", &["toluène", "méthylbenzène"]), ("C6H12", &["cyclohexane"]), ("C10H8", &["naphtalène"]),
    ("CH3OH", &["méthanol", "alcool méthylique"]), ("C2H5OH", &["éthanol", "alcool éthylique", "alcool"]),
    ("CH3CH2CH2OH", &["propan-1-ol", "propanol"]), ("CH3CH(OH)CH3", &["propan-2-ol", "isopropanol"]),
    ("CH3(CH2)3OH", &["butan-1-ol", "butanol"]), ("C3H5(OH)3", &["glycérol", "propane-1,2,3-triol", "glycérine"]),
    ("HOCH2CH2OH", &["éthane-1,2-diol", "éthylène glycol", "glycol"]),
    ("HCHO", &["méthanal", "formaldéhyde"]), ("CH3CHO", &["éthanal", "acétaldéhyde"]),
    ("CH3COCH3", &["propanone", "acétone"]), ("CH3COC2H5", &["butanone"]),
    ("HCOOH", &["acide méthanoïque", "acide formique"]), ("CH3COOH", &["acide éthanoïque", "acide acétique"]),
    ("C2H5COOH", &["acide propanoïque", "acide propionique"]), ("C3H7COOH", &["acide butanoïque", "acide butyrique"]),
    ("C6H5COOH", &["acide benzoïque"]), ("ClCH2COOH", &["acide chloroéthanoïque", "acide chloroacétique"]),
    ("CH3CH(OH)COOH", &["acide lactique", "acide 2-hydroxypropanoïque"]), ("C6H8O7", &["acide citrique"]),
    ("C6H8O6", &["acide ascorbique", "vitamine C"]), ("H2C2O4", &["acide oxalique", "acide éthanedioïque"]),
    ("HOC6H4COOH", &["acide salicylique"]), ("CH3COOC6H4COOH", &["acide acétylsalicylique", "aspirine"]),
    ("C4H6O5", &["acide malique"]), ("C4H6O6", &["acide tartrique"]), ("C4H6O4", &["acide succinique", "acide butanedioïque"]),
    ("C4H4O4", &["acide maléique"]), ("C5H4N4O3", &["acide urique"]),
    ("CH3COOC2H5", &["éthanoate d'éthyle", "acétate d'éthyle"]), ("CH3COONa", &["éthanoate de sodium", "acétate de sodium"]),
    ("C2H5OC2H5", &["éthoxyéthane", "éther diéthylique", "éther"]),
    ("C6H5OH", &["phénol"]), ("C6H5NH2", &["aniline", "phénylamine"]), ("C5H5N", &["pyridine"]),
    ("CH3NH2", &["méthylamine", "méthanamine"]), ("C2H5NH2", &["éthylamine", "éthanamine"]), ("(CH3)2NH", &["diméthylamine"]),
    ("(CH3)3N", &["triméthylamine"]), ("C3H4N2", &["imidazole"]), ("(HOCH2)3CNH2", &["tris", "trométamol"]),
    ("C6H12O6", &["glucose", "dextrose"]), ("C12H22O11", &["saccharose", "sucrose", "sucre"]),
    ("CO(NH2)2", &["urée"]), ("C8H10N4O2", &["caféine"]), ("C8H9NO2", &["paracétamol"]), ("C13H18O2", &["ibuprofène"]),
    ("C27H46O", &["cholestérol"]), ("NH2CH2COOH", &["glycine"]), ("CH3CH(NH2)COOH", &["alanine"]),
    ("HOOC(CH2)2CH(NH2)COOH", &["acide glutamique"]),
    ("CHCl3", &["trichlorométhane", "chloroforme"]), ("CCl4", &["tétrachlorométhane", "tétrachlorure de carbone"]),
    ("CS2", &["disulfure de carbone", "sulfure de carbone"]), ("C3H5N3O9", &["nitroglycérine", "trinitrate de glycéryle"]),
    ("C7H5N3O6", &["trinitrotoluène", "TNT"]), ("C8H18", &["octane"]), ("C16H34", &["hexadécane", "cétane"]),
];

const ALCANES: [&str; 20] = [
    "méthane", "éthane", "propane", "butane", "pentane", "hexane", "heptane", "octane", "nonane", "décane", "undécane",
    "dodécane", "tridécane", "tétradécane", "pentadécane", "hexadécane", "heptadécane", "octadécane", "nonadécane", "icosane",
];

const PREFIXES: [&str; 13] = ["", "mono", "di", "tri", "tétra", "penta", "hexa", "hepta", "octa", "nona", "déca", "undéca", "dodéca"];
const ROMAINS: [&str; 9] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII"];

struct Index {
    composes: Vec<(Formule, &'static str)>,
    noms: Vec<(String, &'static str)>,
    ions: Vec<(Formule, &'static str)>,
}

fn index() -> &'static Index {
    static I: OnceLock<Index> = OnceLock::new();
    I.get_or_init(|| {
        let mut composes = Vec::new();
        let mut noms = Vec::new();
        for (f, n) in COMPOSES {
            if let Ok(x) = formule::lire(f) {
                composes.push((x, n[0]));
            }
            for nom in *n {
                noms.push((normaliser_espaces(nom), *f));
            }
        }
        let ions = IONS.iter().filter_map(|(f, n)| formule::lire(f).ok().map(|x| (x, *n))).collect();
        Index { composes, noms, ions }
    })
}

fn voyelle(s: &str) -> bool {
    s.starts_with(|c: char| "aeéèêiîoôuyhAEÉIOUYH".contains(c))
}

fn de(nom: &str) -> String {
    if voyelle(nom) { format!("d'{nom}") } else { format!("de {nom}") }
}

/// Nom d'un cation monoatomique : « sodium », « fer(III) ».
fn nom_cation_simple(z: u8, q: i32) -> Option<String> {
    let e = element::par_z(z as u32)?;
    if !element::est_metal(e) && z != 1 {
        return None;
    }
    let positifs = e.oxydation.iter().filter(|&&x| x > 0).count();
    if positifs > 1 || !e.oxydation.contains(&(q as i8)) {
        Some(format!("{}({})", e.nom, ROMAINS.get(q as usize).copied().unwrap_or("?")))
    } else {
        Some(e.nom.to_string())
    }
}

/// Nom d'un ion (sans « ion ») : table, puis ions monoatomiques.
pub fn nom_ion(f: &Formule) -> Option<String> {
    if let Some((_, n)) = index().ions.iter().find(|(x, _)| x.meme_espece(f)) {
        return Some(n.to_string());
    }
    let pe = f.par_element();
    if pe.len() == 1 {
        let (&z, &k) = pe.iter().next()?;
        if f.charge > 0 && k == 1 {
            return nom_cation_simple(z, f.charge);
        }
        if f.charge < 0 && k == 1 {
            return anion_simple(z).map(String::from);
        }
    }
    None
}

/// Nom d'une espèce : table des composés, ion, composé ionique, composé
/// binaire, alcane.
pub fn nom(f: &Formule) -> Option<String> {
    if f.est_electron() {
        return Some("électron".into());
    }
    let ix = index();
    // Même écriture d'abord (C2H5OH : éthanol), puis même composition.
    if let Some((_, n)) = ix.composes.iter().find(|(x, _)| x.meme_espece(f) && x.ecriture == f.ecriture) {
        return Some(n.to_string());
    }
    if f.charge != 0 {
        return nom_ion(f).map(|n| format!("ion {n}"));
    }
    // Corps simple : « cobalt », « dibrome », « octasoufre ».
    let pe = f.par_element();
    if pe.len() == 1 && f.atomes.keys().all(|a| a.1 == 0) {
        let (&z, &n) = pe.iter().next()?;
        let e = element::par_z(z as u32)?;
        return Some(if n == 1 { e.nom.to_string() } else { format!("{}{}", PREFIXES.get(n as usize).copied().unwrap_or(""), e.nom) });
    }
    if let Some(n) = nom_ionique(f) {
        return Some(n);
    }
    if let Some(n) = nom_binaire(f) {
        return Some(n);
    }
    if let Some((_, n)) = ix.composes.iter().find(|(x, _)| x.meme_espece(f)) {
        return Some(n.to_string());
    }
    let pe = f.par_element();
    if pe.len() == 2 {
        if let (Some(&c), Some(&h)) = (pe.get(&6), pe.get(&1)) {
            if h == 2 * c + 2 && (1..=20).contains(&c) {
                return Some(ALCANES[c as usize - 1].to_string());
            }
        }
    }
    None
}

/// Composé ionique : un cation et un anion connus (hydrate éventuel).
fn nom_ionique(f: &Formule) -> Option<String> {
    let (anhydre, eau) = sans_eau(f);
    let candidats_anions: Vec<Formule> = {
        let mut v: Vec<Formule> = index().ions.iter().filter(|(x, _)| x.charge < 0).map(|(x, _)| x.clone()).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.nombre_atomes()));
        for z in [9u8, 17, 35, 53, 8, 16, 7, 15, 6, 1, 34, 52, 33, 14, 5] {
            let mut a = Formule { atomes: [((z, 0), 1)].into_iter().collect(), charge: -(charge_anion_simple(z)), etat: None, ecriture: String::new() };
            a.ecriture = formule::symbole((z, 0)) + &formule::texte_charge(a.charge);
            v.push(a);
        }
        v
    };
    let cations_poly: Vec<Formule> = index().ions.iter().filter(|(x, _)| x.charge > 0 && x.nombre_atomes() > 1).map(|(x, _)| x.clone()).collect();
    for a in &candidats_anions {
        for k in 1..=6i64 {
            let Some(reste) = retirer(&anhydre, a, k) else { break };
            if reste.is_empty() {
                break;
            }
            let charge_anions = -(a.charge as i64) * k;
            // Cation polyatomique
            for c in &cations_poly {
                for m in 1..=6i64 {
                    if m * c.charge as i64 == charge_anions && egal_compo(&reste, c, m) {
                        return Some(assembler(&nom_ion(a)?, &nom_ion(c)?, eau));
                    }
                }
            }
            // Cation monoatomique (métal)
            if reste.len() == 1 {
                let (&(z, _), &m) = reste.iter().next()?;
                if charge_anions % m == 0 {
                    let q = (charge_anions / m) as i32;
                    let e = element::par_z(z as u32)?;
                    if (1..=8).contains(&q) && element::est_metal(e) && e.oxydation.contains(&(q as i8)) {
                        return Some(assembler(&nom_ion(a)?, &nom_cation_simple(z, q)?, eau));
                    }
                }
            }
        }
    }
    None
}

fn charge_anion_simple(z: u8) -> i32 {
    match z {
        9 | 17 | 35 | 53 | 1 => 1,
        8 | 16 | 34 | 52 => 2,
        7 | 15 | 33 | 5 => 3,
        6 | 14 => 4,
        _ => 1,
    }
}

fn assembler(anion: &str, cation: &str, eau: i64) -> String {
    let mut s = format!("{anion} {}", de(cation));
    if eau > 0 {
        let p = PREFIXES.get(eau as usize).copied().unwrap_or("poly");
        let p = if eau == 1 { "mono" } else { p };
        s.push_str(&format!(" {p}hydraté"));
    }
    s
}

type Compo = std::collections::BTreeMap<formule::Atome, i64>;

/// Retire les molécules d'eau d'hydratation (écrites après un point).
fn sans_eau(f: &Formule) -> (Compo, i64) {
    let eau = f.ecriture.split('·').skip(1).filter_map(|p| {
        let n: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
        let reste = &p[n.len()..];
        (reste == "H₂O").then(|| n.parse::<i64>().unwrap_or(1))
    }).sum::<i64>();
    let mut c = f.atomes.clone();
    if eau > 0 {
        *c.entry((1, 0)).or_insert(0) -= 2 * eau;
        *c.entry((8, 0)).or_insert(0) -= eau;
        c.retain(|_, k| *k != 0);
    }
    (c, eau)
}

fn retirer(c: &Compo, ion: &Formule, k: i64) -> Option<Compo> {
    let mut r = c.clone();
    for (a, n) in &ion.atomes {
        let x = r.get_mut(a)?;
        *x -= n * k;
        if *x < 0 {
            return None;
        }
    }
    r.retain(|_, n| *n != 0);
    Some(r)
}

fn egal_compo(c: &Compo, ion: &Formule, m: i64) -> bool {
    c.len() == ion.atomes.len() && ion.atomes.iter().all(|(a, n)| c.get(a) == Some(&(n * m)))
}

/// Ordre des non-métaux dans les noms binaires : le dernier prend « -ure ».
const SEQUENCE: [u8; 16] = [5, 14, 6, 51, 33, 15, 7, 1, 52, 34, 16, 53, 35, 17, 8, 9];

fn nom_binaire(f: &Formule) -> Option<String> {
    let pe = f.par_element();
    if pe.len() != 2 || f.atomes.keys().any(|a| a.1 != 0) {
        return None;
    }
    let mut v: Vec<(u8, i64)> = pe.into_iter().collect();
    let rang = |z: u8| SEQUENCE.iter().position(|&x| x == z);
    if v.iter().any(|(z, _)| rang(*z).is_none()) {
        return None;
    }
    v.sort_by_key(|(z, _)| rang(*z));
    let (z1, n1) = v[0];
    let (z2, n2) = v[1];
    let racine = racine_anion(z2)?;
    let p2 = if n2 == 1 && z2 == 8 { "mon" } else if n2 == 1 { "" } else { PREFIXES.get(n2 as usize)? };
    let premier = format!("{p2}{racine}");
    let e1 = element::par_z(z1 as u32)?;
    let second = if n1 == 1 { de(e1.nom) } else { format!("de {}{}", PREFIXES.get(n1 as usize)?, e1.nom) };
    Some(format!("{premier} {second}"))
}

// ─── Du nom à la formule ─────────────────────────────────────────────────

/// Formule d'un nom : table des composés, « ion … », alcanes, noms
/// systématiques (« sulfate de fer(III) », « dioxyde de soufre »).
pub fn formule_de(nom: &str) -> Option<String> {
    let n = normaliser_espaces(nom);
    if let Some((_, f)) = index().noms.iter().find(|(x, _)| *x == n) {
        return Some(f.to_string());
    }
    if let Some(i) = ALCANES.iter().position(|a| normaliser_espaces(a) == n) {
        let c = i + 1;
        return Some(if c == 1 { "CH4".into() } else { format!("C{c}H{}", 2 * c + 2) });
    }
    if let Some(reste) = n.strip_prefix("ion ") {
        return ion_de(reste).map(|f| f.0);
    }
    systematique(&n)
}

/// Nom ionique dont le métal a plusieurs nombres d'oxydation et n'en
/// précise aucun (« chlorure de fer ») : les noms possibles.
pub fn precisions(nom: &str) -> Option<Vec<String>> {
    let n = normaliser_espaces(nom);
    let (anion, metal) = n.split_once(" de ").or_else(|| n.split_once(" d "))?;
    if !ion_de(anion).is_some_and(|(_, q)| q < 0) {
        return None;
    }
    let e = element::ELEMENTS.iter().find(|e| normaliser_espaces(e.nom) == metal)?;
    let pos: Vec<i8> = e.oxydation.iter().copied().filter(|&x| x > 0).collect();
    if pos.len() < 2 || !element::est_metal(e) {
        return None;
    }
    let base = nom.trim();
    Some(pos.iter().rev().map(|q| format!("{base}({})", ROMAINS.get(*q as usize).copied().unwrap_or("?"))).collect())
}

/// Ion d'un nom : (formule avec `^`, charge).
fn ion_de(nom: &str) -> Option<(String, i32)> {
    let n = normaliser_espaces(nom);
    if let Some((f, _)) = IONS.iter().find(|(_, x)| normaliser_espaces(x) == n) {
        let q = formule::lire(f).ok()?.charge;
        return Some((f.to_string(), q));
    }
    // Anions monoatomiques
    for z in 1..=60u8 {
        if anion_simple(z).is_some_and(|a| normaliser_espaces(a) == n) {
            let q = -charge_anion_simple(z);
            let s = element::par_z(z as u32)?.sym;
            return Some((format!("{s}^{}-", -q), q));
        }
    }
    // Cations : « fer(III) », « fer iii », « sodium »
    let (racine, romain) = match n.find(['(', ' ']) {
        Some(p) => (n[..p].trim(), n[p..].trim_matches(|c: char| c == '(' || c == ')' || c == ' ').to_uppercase()),
        None => (n.as_str(), String::new()),
    };
    let e = element::ELEMENTS.iter().find(|e| normaliser(e.nom) == normaliser(racine))?;
    let q = if romain.is_empty() {
        let pos: Vec<i8> = e.oxydation.iter().copied().filter(|&x| x > 0).collect();
        if pos.len() != 1 {
            return None;
        }
        pos[0] as i32
    } else {
        ROMAINS.iter().position(|r| *r == romain)? as i32
    };
    if q == 0 {
        return None;
    }
    Some((format!("{}^{}+", e.sym, if q == 1 { String::new() } else { q.to_string() }), q))
}

fn systematique(n: &str) -> Option<String> {
    // Hydrate : « … pentahydraté »
    let (n, eau) = match n.rsplit_once(' ') {
        Some((debut, fin)) if fin.ends_with("hydrate") => {
            let p = fin.trim_end_matches("hydrate");
            let k = if p == "mono" { 1 } else { PREFIXES.iter().position(|x| normaliser(x) == p)? };
            (debut, k)
        }
        _ => (n, 0),
    };
    let (a, c) = n.split_once(" de ").or_else(|| n.split_once(" d "))?;
    let eau_txt = if eau > 0 { format!("·{}H2O", if eau == 1 { String::new() } else { eau.to_string() }) } else { String::new() };
    // Composé ionique
    if let (Some((fa, qa)), Some((fc, qc))) = (ion_de(a), ion_de(c)) {
        if qa < 0 && qc > 0 {
            let g = num_integer::gcd(-qa, qc);
            let (nc, na) = (-qa / g, qc / g);
            let morceau = |f: &str, k: i32| {
                let corps = f.split('^').next().unwrap_or(f);
                let simple = corps.chars().filter(|c| c.is_uppercase()).count() == 1 && !corps.contains('(');
                match (k, simple) {
                    (1, _) => corps.to_string(),
                    (k, true) => format!("{corps}{k}"),
                    (k, false) => format!("({corps}){k}"),
                }
            };
            return Some(format!("{}{}{eau_txt}", morceau(&fc, nc), morceau(&fa, na)));
        }
    }
    // Composé binaire : « dioxyde de soufre », « tétraoxyde de diazote »
    let (p1, racine) = prefixe(a);
    let z2 = SEQUENCE.iter().copied().find(|&z| racine_anion(z).is_some_and(|r| normaliser(r) == racine || (racine == "xyde" && z == 8)))?;
    let (p2, nom1) = prefixe(c);
    // Deux non-métaux (« dioxyde de soufre ») ; un métal passe par les ions.
    let e1 = element::ELEMENTS.iter().find(|e| normaliser(e.nom) == nom1 && SEQUENCE.contains(&e.z))?;
    let e2 = element::par_z(z2 as u32)?;
    let k = |p: usize| if p <= 1 { String::new() } else { p.to_string() };
    Some(format!("{}{}{}{}{eau_txt}", e1.sym, k(p2), e2.sym, k(p1)))
}

/// « dioxyde » → (2, "oxyde") ; « monoxyde » → (1, "oxyde").
fn prefixe(mot: &str) -> (usize, String) {
    let m = normaliser(mot);
    if let Some(r) = m.strip_prefix("mon").filter(|r| r.starts_with('o')) {
        return (1, r.to_string());
    }
    for (i, p) in PREFIXES.iter().enumerate().rev().filter(|(i, _)| *i > 0) {
        if let Some(r) = m.strip_prefix(&normaliser(p)) {
            if !r.is_empty() {
                return (i, r.to_string());
            }
        }
    }
    (1, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(f: &str) -> String {
        nom(&formule::lire(f).unwrap()).unwrap_or_else(|| panic!("pas de nom pour {f}"))
    }

    #[test]
    fn noms() {
        assert_eq!(n("H2O"), "eau");
        assert_eq!(n("NaCl"), "chlorure de sodium");
        assert_eq!(n("Fe2(SO4)3"), "sulfate de fer(III)");
        assert_eq!(n("FeCl2"), "chlorure de fer(II)");
        assert_eq!(n("NH4NO3"), "nitrate d'ammonium");
        assert_eq!(n("AgNO3"), "nitrate d'argent");
        assert_eq!(n("CuSO4·5H2O"), "sulfate de cuivre(II) pentahydraté");
        assert_eq!(n("Al2O3"), "oxyde d'aluminium");
        assert_eq!(n("N2O4"), "tétraoxyde de diazote");
        assert_eq!(n("CO"), "monoxyde de carbone");
        assert_eq!(n("PCl5"), "pentachlorure de phosphore");
        assert_eq!(n("SF6"), "hexafluorure de soufre");
        assert_eq!(n("C8H18"), "octane");
        assert_eq!(n("C20H42"), "icosane");
        assert_eq!(n("Co"), "cobalt");
        assert_eq!(n("O2"), "dioxygène");
        assert_eq!(n("S8"), "cyclooctasoufre");
        assert_eq!(n("Se8"), "octasélénium");
        assert_eq!(n("Fe3+"), "ion fer(III)");
        assert_eq!(n("SO4 2-"), "ion sulfate");
        assert_eq!(n("Na+"), "ion sodium");
        assert_eq!(n("Cl-"), "ion chlorure");
        assert_eq!(n("C2H5OH"), "éthanol");
        assert_eq!(n("CH3COOH"), "acide éthanoïque");
        assert_eq!(n("K4[Fe(CN)6]"), "hexacyanoferrate(II) de potassium");
    }

    #[test]
    fn formules() {
        let f = |n: &str| formule_de(n).unwrap_or_else(|| panic!("pas de formule pour {n}"));
        assert_eq!(f("eau"), "H2O");
        assert_eq!(f("sulfate de fer(III)"), "Fe2(SO4)3");
        assert_eq!(f("Chlorure de sodium"), "NaCl");
        assert_eq!(f("nitrate d'ammonium"), "NH4NO3");
        assert_eq!(f("phosphate de calcium"), "Ca3(PO4)2");
        assert_eq!(f("hydroxyde d'aluminium"), "Al(OH)3");
        assert_eq!(f("sulfate de cuivre(II) pentahydraté"), "CuSO4·5H2O");
        assert_eq!(f("chlorure de cobalt(II) hexahydraté"), "CoCl2·6H2O");
        assert_eq!(f("dioxyde de soufre"), "SO2");
        assert_eq!(f("pentaoxyde de diphosphore"), "P2O5");
        assert_eq!(f("monoxyde d'azote"), "NO");
        assert_eq!(f("octane"), "C8H18");
        assert_eq!(f("ion fer(II)"), "Fe^2+");
        assert_eq!(f("ion sulfate"), "SO4^2-");
        assert!(formule_de("truc").is_none());
        assert!(formule_de("chlorure de fer").is_none());
        assert_eq!(precisions("chlorure de fer").unwrap(), ["chlorure de fer(II)", "chlorure de fer(III)"]);
        assert!(precisions("chlorur de fer").is_none());
    }
}
