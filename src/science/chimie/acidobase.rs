//! Acides et bases, solubilité : pH d'un mélange quelconque (résolution
//! exacte de l'électroneutralité, autoprotolyse de l'eau comprise),
//! distribution des formes, titrages, indicateurs colorés, produits de
//! solubilité.
//!
//! Sources (à 25 °C) : pKa des fiches de Wikipédia en anglais, qui citent le
//! CRC Handbook, Harris (« Quantitative Chemical Analysis ») ou Perrin ;
//! produits de solubilité des mêmes fiches (température indiquée quand ce
//! n'est pas 25 °C) ; zones de virage : Wikipédia, « pH indicator ». Les
//! solutions sont supposées idéales (activité = concentration en mol/L).

use std::sync::OnceLock;

use super::formule::{self, Formule};

/// Acidité « forte » : dissociation totale.
pub const FORT: f64 = -10.0;

pub struct Famille {
    /// Formes, de la plus protonée à la moins protonée.
    pub formes: &'static [&'static str],
    pub noms: &'static [&'static str],
    pub pka: &'static [f64],
}

const fn f(formes: &'static [&'static str], noms: &'static [&'static str], pka: &'static [f64]) -> Famille {
    Famille { formes, noms, pka }
}

pub static FAMILLES: &[Famille] = &[
    // Acides forts
    f(&["HCl", "Cl^-"], &["acide chlorhydrique", "ion chlorure"], &[FORT]),
    f(&["HBr", "Br^-"], &["acide bromhydrique", "ion bromure"], &[FORT]),
    f(&["HI", "I^-"], &["acide iodhydrique", "ion iodure"], &[FORT]),
    f(&["HNO3", "NO3^-"], &["acide nitrique", "ion nitrate"], &[FORT]),
    f(&["HClO4", "ClO4^-"], &["acide perchlorique", "ion perchlorate"], &[FORT]),
    f(&["HClO3", "ClO3^-"], &["acide chlorique", "ion chlorate"], &[-2.7]),
    f(&["H2SO4", "HSO4^-", "SO4^2-"], &["acide sulfurique", "ion hydrogénosulfate", "ion sulfate"], &[FORT, 1.99]),
    // Acides minéraux
    f(&["H3PO4", "H2PO4^-", "HPO4^2-", "PO4^3-"], &["acide phosphorique", "ion dihydrogénophosphate", "ion hydrogénophosphate", "ion phosphate"], &[2.16, 7.20, 12.32]),
    f(&["H2CO3", "HCO3^-", "CO3^2-"], &["dioxyde de carbone dissous (acide carbonique)", "ion hydrogénocarbonate", "ion carbonate"], &[6.35, 10.33]),
    f(&["H2SO3", "HSO3^-", "SO3^2-"], &["dioxyde de soufre dissous (acide sulfureux)", "ion hydrogénosulfite", "ion sulfite"], &[1.857, 7.172]),
    f(&["H2S", "HS^-"], &["sulfure d'hydrogène", "ion hydrogénosulfure"], &[7.0]),
    f(&["HF", "F^-"], &["acide fluorhydrique", "ion fluorure"], &[3.17]),
    f(&["HNO2", "NO2^-"], &["acide nitreux", "ion nitrite"], &[3.15]),
    f(&["HClO", "ClO^-"], &["acide hypochloreux", "ion hypochlorite"], &[7.53]),
    f(&["HClO2", "ClO2^-"], &["acide chloreux", "ion chlorite"], &[1.96]),
    f(&["HCN", "CN^-"], &["acide cyanhydrique", "ion cyanure"], &[9.21]),
    f(&["HN3", "N3^-"], &["acide azothydrique", "ion azoture"], &[4.6]),
    f(&["HIO3", "IO3^-"], &["acide iodique", "ion iodate"], &[0.75]),
    f(&["H2O2", "HO2^-"], &["peroxyde d'hydrogène", "ion hydroperoxyde"], &[11.75]),
    f(&["H3BO3", "H2BO3^-"], &["acide borique", "ion borate"], &[9.24]),
    // Ions ammonium et amines
    f(&["NH4^+", "NH3"], &["ion ammonium", "ammoniac"], &[9.25]),
    f(&["CH3NH3^+", "CH3NH2"], &["ion méthylammonium", "méthylamine"], &[10.66]),
    f(&["C2H5NH3^+", "C2H5NH2"], &["ion éthylammonium", "éthylamine"], &[10.8]),
    f(&["(CH3)2NH2^+", "(CH3)2NH"], &["ion diméthylammonium", "diméthylamine"], &[10.71]),
    f(&["(CH3)3NH^+", "(CH3)3N"], &["ion triméthylammonium", "triméthylamine"], &[9.81]),
    f(&["C6H5NH3^+", "C6H5NH2"], &["ion anilinium", "aniline"], &[4.63]),
    f(&["C5H5NH^+", "C5H5N"], &["ion pyridinium", "pyridine"], &[5.23]),
    f(&["N2H5^+", "N2H4"], &["ion hydrazinium", "hydrazine"], &[8.10]),
    f(&["NH3OH^+", "NH2OH"], &["ion hydroxylammonium", "hydroxylamine"], &[6.03]),
    f(&["C3H5N2^+", "C3H4N2"], &["ion imidazolium", "imidazole"], &[6.95]),
    f(&["(HOCH2)3CNH3^+", "(HOCH2)3CNH2"], &["tris protoné", "tris"], &[8.07]),
    // Acides organiques
    f(&["HCOOH", "HCOO^-"], &["acide méthanoïque", "ion méthanoate"], &[3.745]),
    f(&["CH3COOH", "CH3COO^-"], &["acide éthanoïque", "ion éthanoate"], &[4.756]),
    f(&["C2H5COOH", "C2H5COO^-"], &["acide propanoïque", "ion propanoate"], &[4.88]),
    f(&["C3H7COOH", "C3H7COO^-"], &["acide butanoïque", "ion butanoate"], &[4.82]),
    f(&["C6H5COOH", "C6H5COO^-"], &["acide benzoïque", "ion benzoate"], &[4.202]),
    f(&["ClCH2COOH", "ClCH2COO^-"], &["acide chloroéthanoïque", "ion chloroéthanoate"], &[2.86]),
    f(&["CH3CH(OH)COOH", "CH3CH(OH)COO^-"], &["acide lactique", "ion lactate"], &[3.86]),
    f(&["C6H8O7", "C6H7O7^-", "C6H6O7^2-", "C6H5O7^3-"], &["acide citrique", "ion dihydrogénocitrate", "ion hydrogénocitrate", "ion citrate"], &[3.13, 4.76, 6.39]),
    f(&["C6H8O6", "C6H7O6^-", "C6H6O6^2-"], &["acide ascorbique", "ion ascorbate", "ion ascorbate (2−)"], &[4.10, 11.6]),
    f(&["H2C2O4", "HC2O4^-", "C2O4^2-"], &["acide oxalique", "ion hydrogénooxalate", "ion oxalate"], &[1.25, 4.28]),
    f(&["HOC6H4COOH", "HOC6H4COO^-"], &["acide salicylique", "ion salicylate"], &[2.97]),
    f(&["C4H6O5", "C4H5O5^-", "C4H4O5^2-"], &["acide malique", "ion hydrogénomalate", "ion malate"], &[3.40, 5.20]),
    f(&["C4H6O6", "C4H5O6^-", "C4H4O6^2-"], &["acide tartrique", "ion hydrogénotartrate", "ion tartrate"], &[2.89, 4.40]),
    f(&["C4H6O4", "C4H5O4^-", "C4H4O4^2-"], &["acide succinique", "ion hydrogénosuccinate", "ion succinate"], &[4.2, 5.6]),
    f(&["C4H4O4", "C4H3O4^-", "C4H2O4^2-"], &["acide maléique", "ion hydrogénomaléate", "ion maléate"], &[1.90, 6.07]),
    f(&["C6H5OH", "C6H5O^-"], &["phénol", "ion phénolate"], &[9.95]),
    f(&["C5H4N4O3", "C5H3N4O3^-"], &["acide urique", "ion urate"], &[5.6]),
    // Acides aminés (la forme neutre est l'amphion)
    f(&["NH3CH2COOH^+", "NH3CH2COO", "NH2CH2COO^-"], &["glycine (forme acide)", "glycine", "ion glycinate"], &[2.34, 9.6]),
    f(&["C5H10NO4^+", "C5H9NO4", "C5H8NO4^-", "C5H7NO4^2-"], &["acide glutamique (forme acide)", "acide glutamique", "ion glutamate", "ion glutamate (2−)"], &[2.10, 4.07, 9.47]),
];

/// Écritures qui désignent une forme d'une famille : (écriture, forme).
pub static ALIAS: &[(&str, &str)] = &[("CO2", "H2CO3"), ("SO2", "H2SO3"), ("NH4OH", "NH3"), ("H3O^+", "H^+")];

/// Ions spectateurs (ni acides ni basiques dans l'eau).
const SPECTATEURS: &[&str] = &["Li^+", "Na^+", "K^+", "Rb^+", "Cs^+", "Mg^2+", "Ca^2+", "Sr^2+", "Ba^2+"];

/// Produits de solubilité : (sel, cation, nombre, anion, nombre, Ks, °C).
pub static KSP: &[(&str, &str, i64, &str, i64, f64, f64)] = &[
    ("AgCl", "Ag^+", 1, "Cl^-", 1, 1.77e-10, 25.0),
    ("AgBr", "Ag^+", 1, "Br^-", 1, 5.4e-13, 25.0),
    ("AgI", "Ag^+", 1, "I^-", 1, 8.52e-17, 25.0),
    ("Ag2CrO4", "Ag^+", 2, "CrO4^2-", 1, 1.12e-12, 25.0),
    ("Ag2CO3", "Ag^+", 2, "CO3^2-", 1, 8.46e-12, 25.0),
    ("Ag2SO4", "Ag^+", 2, "SO4^2-", 1, 1.2e-5, 25.0),
    ("Ag3PO4", "Ag^+", 3, "PO4^3-", 1, 8.89e-17, 25.0),
    ("Ag2S", "Ag^+", 2, "S^2-", 1, 6.31e-50, 25.0),
    ("BaSO4", "Ba^2+", 1, "SO4^2-", 1, 1.0842e-10, 25.0),
    ("BaCO3", "Ba^2+", 1, "CO3^2-", 1, 2.58e-9, 25.0),
    ("BaF2", "Ba^2+", 1, "F^-", 2, 1.84e-7, 25.0),
    ("CaCO3", "Ca^2+", 1, "CO3^2-", 1, 3.3e-9, 25.0),
    ("CaF2", "Ca^2+", 1, "F^-", 2, 3.9e-11, 25.0),
    ("Ca(OH)2", "Ca^2+", 1, "OH^-", 2, 5.02e-6, 25.0),
    ("CaSO4", "Ca^2+", 1, "SO4^2-", 1, 4.93e-5, 25.0),
    ("CaC2O4", "Ca^2+", 1, "C2O4^2-", 1, 2.7e-9, 25.0),
    ("MgCO3", "Mg^2+", 1, "CO3^2-", 1, 1.58e-8, 25.0),
    ("Mg(OH)2", "Mg^2+", 1, "OH^-", 2, 5.61e-12, 25.0),
    ("MgF2", "Mg^2+", 1, "F^-", 2, 5.16e-11, 25.0),
    ("SrSO4", "Sr^2+", 1, "SO4^2-", 1, 3.44e-7, 25.0),
    ("Fe(OH)2", "Fe^2+", 1, "OH^-", 2, 8.0e-16, 25.0),
    ("Fe(OH)3", "Fe^3+", 1, "OH^-", 3, 2.79e-39, 25.0),
    ("Cu(OH)2", "Cu^2+", 1, "OH^-", 2, 2.20e-20, 25.0),
    ("CuS", "Cu^2+", 1, "S^2-", 1, 6e-37, 25.0),
    ("CuCl", "Cu^+", 1, "Cl^-", 1, 1.72e-7, 25.0),
    ("CuI", "Cu^+", 1, "I^-", 1, 1.27e-12, 25.0),
    ("Zn(OH)2", "Zn^2+", 1, "OH^-", 2, 1.8e-14, 25.0),
    ("ZnCO3", "Zn^2+", 1, "CO3^2-", 1, 1.46e-10, 25.0),
    ("Al(OH)3", "Al^3+", 1, "OH^-", 3, 3e-34, 25.0),
    ("Ni(OH)2", "Ni^2+", 1, "OH^-", 2, 5.48e-16, 25.0),
    ("Co(OH)2", "Co^2+", 1, "OH^-", 2, 1.0e-15, 25.0),
    ("Cd(OH)2", "Cd^2+", 1, "OH^-", 2, 7.2e-15, 25.0),
    ("PbCl2", "Pb^2+", 1, "Cl^-", 2, 1.7e-5, 20.0),
    ("PbI2", "Pb^2+", 1, "I^-", 2, 4.41e-9, 20.0),
    ("PbSO4", "Pb^2+", 1, "SO4^2-", 1, 2.13e-8, 20.0),
    ("PbF2", "Pb^2+", 1, "F^-", 2, 2.05e-8, 20.0),
    ("Hg2Cl2", "Hg2^2+", 1, "Cl^-", 2, 1.43e-18, 25.0),
];

/// Indicateurs colorés : (nom, teinte acide, début, fin, teinte basique).
pub static INDICATEURS: &[(&str, &str, f64, f64, &str)] = &[
    ("violet de méthyle", "jaune", 0.0, 2.0, "bleu-violet"),
    ("vert de malachite (1re zone)", "jaune", 0.0, 2.0, "vert"),
    ("bleu de thymol (1re zone)", "rouge", 1.2, 2.8, "jaune"),
    ("jaune de méthyle", "rouge", 2.9, 4.0, "jaune"),
    ("bleu de bromophénol", "jaune", 3.0, 4.6, "bleu"),
    ("rouge Congo", "bleu-violet", 3.0, 5.0, "rouge"),
    ("hélianthine", "rouge", 3.1, 4.4, "jaune"),
    ("vert de bromocrésol", "jaune", 3.8, 5.4, "bleu"),
    ("rouge de méthyle", "rouge", 4.4, 6.2, "jaune"),
    ("tournesol", "rouge", 4.5, 8.3, "bleu"),
    ("pourpre de bromocrésol", "jaune", 5.2, 6.8, "pourpre"),
    ("bleu de bromothymol", "jaune", 6.0, 7.6, "bleu"),
    ("rouge de phénol", "jaune", 6.4, 8.0, "rouge"),
    ("rouge neutre", "rouge", 6.8, 8.0, "jaune"),
    ("rouge de crésol", "jaune", 7.2, 8.8, "pourpre"),
    ("bleu de thymol (2e zone)", "jaune", 8.0, 9.6, "bleu"),
    ("phénolphtaléine", "incolore", 8.3, 10.0, "rose"),
    ("thymolphtaléine", "incolore", 9.3, 10.5, "bleu"),
    ("jaune d'alizarine R", "jaune", 10.2, 12.0, "rouge"),
    ("vert de malachite (2e zone)", "vert", 11.6, 14.0, "incolore"),
    ("carmin d'indigo", "bleu", 11.4, 13.0, "jaune"),
];

// ─── Index ───────────────────────────────────────────────────────────────

struct Index {
    formes: Vec<Vec<Formule>>,
    alias: Vec<(Formule, Formule)>,
    spectateurs: Vec<Formule>,
}

fn index() -> &'static Index {
    static I: OnceLock<Index> = OnceLock::new();
    I.get_or_init(|| Index {
        formes: FAMILLES.iter().map(|f| f.formes.iter().map(|x| formule::lire(x).expect("forme d'acide")).collect()).collect(),
        alias: ALIAS.iter().map(|(a, b)| (formule::lire(a).expect("alias"), formule::lire(b).expect("alias"))).collect(),
        spectateurs: SPECTATEURS.iter().map(|x| formule::lire(x).expect("ion")).collect(),
    })
}

pub fn forme_de(f: &Formule) -> Option<&'static Formule> {
    let i = index();
    for (fi, formes) in i.formes.iter().enumerate() {
        if let Some(j) = formes.iter().position(|x| x.meme_espece(f)) {
            return Some(&i.formes[fi][j]);
        }
    }
    None
}

/// (famille, forme) d'une espèce, alias compris (`CO2` → `H2CO3`).
pub fn trouver(f: &Formule) -> Option<(usize, usize)> {
    let i = index();
    let f = i.alias.iter().find(|(a, _)| a.meme_espece(f)).map(|(_, b)| b).unwrap_or(f);
    // Même écriture d'abord (deux familles peuvent avoir la même formule brute).
    for passe in 0..2 {
        for (fi, formes) in i.formes.iter().enumerate() {
            if let Some(j) = formes.iter().position(|x| x.meme_espece(f) && (passe == 1 || x.ecriture == f.ecriture)) {
                return Some((fi, j));
            }
        }
    }
    None
}

/// Système acide-base d'un mélange : pKa, charge de la forme la plus
/// protonée, concentration totale.
#[derive(Clone, Debug)]
pub struct Systeme {
    pub pka: Vec<f64>,
    pub z0: i32,
    pub c: f64,
    /// Famille connue (pour les noms).
    pub famille: Option<usize>,
    /// Forme apportée.
    pub forme: usize,
}

/// Ce qu'apporte une espèce dissoute.
#[derive(Clone, Debug, Default)]
pub struct Apport {
    pub systemes: Vec<Systeme>,
    /// Somme des charges des ions spectateurs (mol/L).
    pub spectateurs: f64,
    /// Ions hydroxyde et oxonium apportés directement (soude, acide fort
    /// écrit H⁺) : comptés pour les équivalences.
    pub oh: f64,
    pub h: f64,
}

impl Apport {
    pub fn ajouter(&mut self, autre: &Apport, k: f64) {
        for s in &autre.systemes {
            self.systemes.push(Systeme { c: s.c * k, ..s.clone() });
        }
        self.spectateurs += autre.spectateurs * k;
        self.oh += autre.oh * k;
        self.h += autre.h * k;
    }
}

fn systeme(fi: usize, j: usize, c: f64) -> Systeme {
    let fam = &FAMILLES[fi];
    Systeme { pka: fam.pka.to_vec(), z0: index().formes[fi][0].charge, c, famille: Some(fi), forme: j }
}

/// Ce qu'apporte `c` mol/L de l'espèce `f`. Un ion seul est accompagné d'un
/// ion spectateur (Na⁺ ou Cl⁻) qui le neutralise.
pub fn apport(f: &Formule, c: f64) -> Result<Apport, String> {
    let mut a = Apport::default();
    let h = formule::lire("H^+").expect("H+");
    let oh = formule::lire("OH^-").expect("OH-");
    if f.meme_espece(&h) || f.meme_espece(&formule::lire("H3O^+").expect("H3O+")) {
        a.spectateurs -= c;
        a.h += c;
        return Ok(a);
    }
    if f.meme_espece(&oh) {
        a.spectateurs += c;
        a.oh += c;
        return Ok(a);
    }
    if let Some((fi, j)) = trouver(f) {
        let s = systeme(fi, j, c);
        a.spectateurs -= (s.z0 - j as i32) as f64 * c;
        a.systemes.push(s);
        return Ok(a);
    }
    if f.charge != 0 {
        if index().spectateurs.iter().any(|x| x.meme_espece(f)) || f.par_element().len() == 1 {
            return Ok(a);
        }
        return Err(format!("{} : ion ni acide ni basique connu (donnez son pKa)", f.afficher()));
    }
    // Sel : un cation et un anion (eau d'hydratation retirée).
    if let Some((cation, nc, anion, na)) = decomposer(f) {
        for (ion, n) in [(&cation, nc), (&anion, na)] {
            let x = c * n as f64;
            if ion.meme_espece(&oh) {
                a.oh += x;
            } else if let Some((fi, j)) = trouver(ion) {
                a.systemes.push(systeme(fi, j, x));
                continue;
            } else {
                a.spectateurs += ion.charge as f64 * x;
                continue;
            }
        }
        // Les ions spectateurs portent leur charge ; une famille apportée
        // sous forme chargée est compensée dans la somme des charges : rien
        // à ajouter, l'électroneutralité porte sur les formes.
        return Ok(a);
    }
    Err(format!("{} : ni acide ni base connus ; donnez son pKa, par exemple {{\"pKa\": 4.2}}", f.afficher()))
}

/// Sel → (cation, nombre, anion, nombre).
pub fn decomposer(f: &Formule) -> Option<(Formule, i64, Formule, i64)> {
    let ix = index();
    let mut anions: Vec<Formule> = ix.formes.iter().flatten().filter(|x| x.charge < 0).cloned().collect();
    anions.push(formule::lire("OH^-").ok()?);
    anions.sort_by_key(|x| std::cmp::Reverse(x.nombre_atomes()));
    let mut cations: Vec<Formule> = ix.formes.iter().flatten().filter(|x| x.charge > 0).cloned().collect();
    cations.extend(ix.spectateurs.iter().cloned());
    // Eau d'hydratation
    let mut atomes = f.atomes.clone();
    let eau: i64 = f.ecriture.split('·').skip(1).filter_map(|p| {
        let n: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
        (p[n.len()..] == *"H₂O").then(|| n.parse::<i64>().unwrap_or(1))
    }).sum();
    if eau > 0 {
        *atomes.entry((1, 0)).or_insert(0) -= 2 * eau;
        *atomes.entry((8, 0)).or_insert(0) -= eau;
        atomes.retain(|_, k| *k != 0);
    }
    for an in &anions {
        for na in 1..=4i64 {
            let mut reste = atomes.clone();
            let mut ok = true;
            for (at, n) in &an.atomes {
                match reste.get_mut(at) {
                    Some(x) if *x >= n * na => *x -= n * na,
                    _ => ok = false,
                }
            }
            if !ok {
                break;
            }
            reste.retain(|_, k| *k != 0);
            if reste.is_empty() {
                continue;
            }
            let charge = -(an.charge as i64) * na;
            for ca in &cations {
                for nc in 1..=4i64 {
                    if nc * ca.charge as i64 == charge && reste.len() == ca.atomes.len() && ca.atomes.iter().all(|(at, n)| reste.get(at) == Some(&(n * nc))) {
                        return Some((ca.clone(), nc, an.clone(), na));
                    }
                }
            }
            // Cation métallique quelconque (spectateur)
            if reste.len() == 1 {
                let (&(z, _), &m) = reste.iter().next()?;
                if charge % m == 0 && super::element::par_z(z as u32).is_some_and(super::element::est_metal) {
                    let q = (charge / m) as i32;
                    let mut c = Formule { atomes: [((z, 0), 1)].into_iter().collect(), charge: q, etat: None, ecriture: String::new() };
                    c.ecriture = formule::symbole((z, 0)) + &formule::texte_charge(q);
                    return Some((c, m, an.clone(), na));
                }
            }
        }
    }
    None
}

// ─── pH ──────────────────────────────────────────────────────────────────

/// Fractions des formes d'un système à [H⁺] = 10^-ph.
pub fn fractions(pka: &[f64], ph: f64) -> Vec<f64> {
    let n = pka.len();
    let mut logs = Vec::with_capacity(n + 1);
    let mut somme_pka = 0.0;
    for i in 0..=n {
        if i > 0 {
            somme_pka += pka[i - 1];
        }
        // log t_i = (n − i)·log h − Σ pKa = −(n − i)·pH − Σ pKa
        logs.push(-((n - i) as f64) * ph - somme_pka);
    }
    let m = logs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let t: Vec<f64> = logs.iter().map(|l| 10f64.powf(l - m)).collect();
    let s: f64 = t.iter().sum();
    t.iter().map(|x| x / s).collect()
}

/// Charge totale (mol/L) au pH donné : nulle à l'équilibre.
fn charge(a: &Apport, ph: f64, pke: f64) -> f64 {
    let h = 10f64.powf(-ph);
    let oh = 10f64.powf(ph - pke);
    let mut q = h - oh + a.spectateurs;
    for s in &a.systemes {
        let alpha = fractions(&s.pka, ph);
        q += s.c * alpha.iter().enumerate().map(|(i, x)| x * (s.z0 - i as i32) as f64).sum::<f64>();
    }
    q
}

/// pH d'un mélange, par dichotomie sur l'électroneutralité (la charge
/// décroît quand le pH augmente).
pub fn ph(a: &Apport, pke: f64) -> f64 {
    let (mut lo, mut hi) = (-3.0, pke + 3.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if charge(a, mid, pke) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-13 {
            break;
        }
    }
    0.5 * (lo + hi)
}

// ─── Titrages ────────────────────────────────────────────────────────────

/// Protons que l'apport peut céder à une base forte (acidités de pKa
/// inférieur à pKe − 1, pour être titrables dans l'eau).
pub fn protons_cedes(a: &Apport, pke: f64) -> f64 {
    a.h + a.systemes.iter().map(|s| s.c * s.pka.iter().skip(s.forme).filter(|&&p| p < pke - 1.0).count() as f64).sum::<f64>()
}

/// Protons que l'apport peut capter d'un acide fort (pKa > 1).
pub fn protons_captes(a: &Apport) -> f64 {
    a.oh + a.systemes.iter().map(|s| s.c * s.pka.iter().take(s.forme).filter(|&&p| p > 1.0).count() as f64).sum::<f64>()
}

pub struct Equivalence {
    pub volume: f64,
    pub ph: f64,
    /// Saut de pH autour de l'équivalence (±2 % du volume).
    pub saut: f64,
}

pub struct Titrage {
    pub equivalences: Vec<Equivalence>,
    pub volumes: Vec<f64>,
    pub ph: Vec<f64>,
    pub ph_initial: f64,
}

/// Titrage de `va` (volume) de solution `a` (apport pour 1 mol/L × `ca`)
/// par la solution `b` (apport × `cb`). Volumes dans une même unité.
pub fn titrer(a: &Apport, va: f64, b: &Apport, vmax: Option<f64>, pke: f64) -> Result<Titrage, String> {
    let melange = |v: f64| {
        let mut m = Apport::default();
        m.ajouter(a, va / (va + v));
        m.ajouter(b, v / (va + v));
        m
    };
    let (donne, recoit) = (protons_cedes(a, pke), protons_captes(b));
    let (donne2, recoit2) = (protons_cedes(b, pke), protons_captes(a));
    // Équivalences : k-ième proton échangé, k = 1… (un par acidité).
    let mut eqs: Vec<f64> = Vec::new();
    if donne > 0.0 && recoit > 0.0 {
        let par_mole = recoit;
        let n = protons_par_unite(a, pke, true);
        for k in 1..=n.max(1) {
            eqs.push(va * donne * k as f64 / n.max(1) as f64 / par_mole);
        }
    } else if recoit2 > 0.0 && donne2 > 0.0 {
        let n = protons_par_unite(a, pke, false);
        for k in 1..=n.max(1) {
            eqs.push(va * recoit2 * k as f64 / n.max(1) as f64 / donne2);
        }
    } else {
        return Err("le titrant doit réagir avec l'espèce titrée : un acide se titre par une base, une base par un acide".into());
    }
    let derniere = *eqs.last().unwrap_or(&va);
    let vmax = vmax.unwrap_or(derniere * if eqs.len() > 1 { 1.25 } else { 2.0 });
    let n = 400;
    let mut volumes: Vec<f64> = (0..=n).map(|i| vmax * i as f64 / n as f64).collect();
    for &v in &eqs {
        for d in [-0.01, -0.005, -0.001, 0.0, 0.001, 0.005, 0.01] {
            let x = v * (1.0 + d);
            if x > 0.0 && x <= vmax {
                volumes.push(x);
            }
        }
    }
    volumes.sort_by(|x, y| x.total_cmp(y));
    volumes.dedup_by(|x, y| (*x - *y).abs() < 1e-12 * vmax);
    let phs: Vec<f64> = volumes.iter().map(|&v| ph(&melange(v), pke)).collect();
    let equivalences = eqs.iter().map(|&v| Equivalence {
        volume: v,
        ph: ph(&melange(v), pke),
        saut: (ph(&melange(v * 1.02), pke) - ph(&melange(v * 0.98), pke)).abs(),
    }).collect();
    Ok(Titrage { equivalences, volumes, ph: phs, ph_initial: ph(a, pke) })
}

/// Nombre de protons échangés par unité de l'espèce titrée (1 pour un
/// monoacide, 2 ou 3 pour un polyacide dont les acidités sont titrables).
fn protons_par_unite(a: &Apport, pke: f64, acide: bool) -> usize {
    let mut n = 0usize;
    for s in &a.systemes {
        let k = if acide {
            s.pka.iter().skip(s.forme).filter(|&&p| p < pke - 1.0).count()
        } else {
            s.pka.iter().take(s.forme).filter(|&&p| p > 1.0).count()
        };
        n = n.max(k);
    }
    if acide && a.h > 0.0 || !acide && a.oh > 0.0 {
        n = n.max(1);
    }
    n
}

/// Indicateurs dont la zone de virage contient ce pH.
pub fn indicateurs_pour(ph: f64) -> Vec<&'static str> {
    INDICATEURS.iter().filter(|i| i.2 <= ph && ph <= i.3).map(|i| i.0).collect()
}

// ─── Solubilité ──────────────────────────────────────────────────────────

pub fn ksp(f: &Formule) -> Option<&'static (&'static str, &'static str, i64, &'static str, i64, f64, f64)> {
    KSP.iter().find(|k| formule::lire(k.0).is_ok_and(|x| x.meme_espece(f)))
}

/// Solubilité (mol/L) : Ks = (nc·s + c0)^nc · (na·s + a0)^na.
pub fn solubilite(ks: f64, nc: i64, na: i64, c0: f64, a0: f64) -> f64 {
    let q = |s: f64| (nc as f64 * s + c0).powi(nc as i32) * (na as f64 * s + a0).powi(na as i32);
    let (mut lo, mut hi) = (-60.0f64, 3.0f64);
    for _ in 0..300 {
        let mid = 0.5 * (lo + hi);
        if q(10f64.powf(mid)) > ks {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    10f64.powf(0.5 * (lo + hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(f: &str, c: f64) -> f64 {
        ph(&apport(&formule::lire(f).unwrap(), c).unwrap(), 14.0)
    }

    #[test]
    fn ph_simples() {
        assert!((p("HCl", 0.01) - 2.0).abs() < 1e-3);
        assert!((p("NaOH", 0.01) - 12.0).abs() < 1e-3);
        assert!((p("CH3COOH", 0.1) - 2.88).abs() < 0.01, "{}", p("CH3COOH", 0.1));
        assert!((p("NH3", 0.1) - 11.12).abs() < 0.01, "{}", p("NH3", 0.1));
        assert!((p("HCl", 1e-8) - 6.98).abs() < 0.01);
        assert!((p("NaCl", 0.1) - 7.0).abs() < 1e-6);
        assert!((p("NH4Cl", 0.1) - 5.13).abs() < 0.01, "{}", p("NH4Cl", 0.1));
        assert!((p("CH3COONa", 0.1) - 8.88).abs() < 0.01, "{}", p("CH3COONa", 0.1));
        assert!((p("Ba(OH)2", 0.005) - 12.0).abs() < 1e-3);
        assert!((p("CO2", 1e-5) - 5.72).abs() < 0.01, "{}", p("CO2", 1e-5));
    }

    #[test]
    fn tampon() {
        let mut a = Apport::default();
        a.ajouter(&apport(&formule::lire("CH3COOH").unwrap(), 0.1).unwrap(), 1.0);
        a.ajouter(&apport(&formule::lire("CH3COONa").unwrap(), 0.1).unwrap(), 1.0);
        assert!((ph(&a, 14.0) - 4.756).abs() < 0.01, "{}", ph(&a, 14.0));
    }

    #[test]
    fn titrages() {
        let a = apport(&formule::lire("CH3COOH").unwrap(), 0.1).unwrap();
        let b = apport(&formule::lire("NaOH").unwrap(), 0.1).unwrap();
        let t = titrer(&a, 20.0, &b, None, 14.0).unwrap();
        assert_eq!(t.equivalences.len(), 1);
        assert!((t.equivalences[0].volume - 20.0).abs() < 1e-9);
        assert!((t.equivalences[0].ph - 8.72).abs() < 0.02, "{}", t.equivalences[0].ph);
        let a = apport(&formule::lire("H3PO4").unwrap(), 0.1).unwrap();
        let t = titrer(&a, 10.0, &b, None, 14.0).unwrap();
        assert_eq!(t.equivalences.len(), 3);
        assert!((t.equivalences[1].volume - 20.0).abs() < 1e-9);
        let a = apport(&formule::lire("NH3").unwrap(), 0.1).unwrap();
        let hcl = apport(&formule::lire("HCl").unwrap(), 0.05).unwrap();
        let t = titrer(&a, 10.0, &hcl, None, 14.0).unwrap();
        assert!((t.equivalences[0].volume - 20.0).abs() < 1e-9);
        assert!(t.equivalences[0].ph < 6.0);
    }

    #[test]
    fn solubilites() {
        let s = solubilite(1.77e-10, 1, 1, 0.0, 0.0);
        assert!((s - 1.33e-5).abs() < 1e-7);
        let s = solubilite(1.77e-10, 1, 1, 0.0, 0.1);
        assert!((s - 1.77e-9).abs() < 1e-11);
        let (c, nc, a, na) = decomposer(&formule::lire("Na2HPO4").unwrap()).unwrap();
        assert_eq!((c.cle(), nc, a.cle(), na), ("Na+1".into(), 2, "HO4P-2".into(), 1));
    }
}
