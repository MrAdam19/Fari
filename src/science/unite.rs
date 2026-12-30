//! Unités : table (SI, unités admises, anglo-saxonnes, astronomie…),
//! préfixes, lecture d'une écriture d'unité (`km/h`, `m/s²`, `J/(kg·K)`,
//! `kg·m²·s⁻²`, « kilomètre par heure »), affichage et conversions.

use std::f64::consts::PI;
use std::fmt;

use super::dimension::Dim;

/// Sorte d'unité, pour les règles particulières.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sorte {
    Normale,
    /// Angle (radian, degré, tour…) : sans dimension, gardé quand il a un sens.
    Angle,
    /// Rapport sans dimension (%, ppm) : disparaît dans les produits.
    Rapport,
}

/// Préfixes admis par une unité.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prefixes {
    Aucun,
    Tous,
    /// Multiples seulement (kilo-années, mégatonnes, kiloparsecs).
    Grands,
}

pub struct Def {
    pub sym: &'static str,
    /// Autres écritures du symbole (`l` pour `L`, `ohm` pour `Ω`).
    pub alias: &'static [&'static str],
    /// Noms en toutes lettres (sans accents, au singulier).
    pub noms: &'static [&'static str],
    pub facteur: f64,
    pub dim: Dim,
    pub decalage: f64,
    pub prefixes: Prefixes,
    pub sorte: Sorte,
}

const fn u(sym: &'static str, alias: &'static [&'static str], noms: &'static [&'static str], facteur: f64, dim: Dim, prefixes: Prefixes) -> Def {
    Def { sym, alias, noms, facteur, dim, decalage: 0.0, prefixes, sorte: Sorte::Normale }
}

const fn angle(sym: &'static str, alias: &'static [&'static str], noms: &'static [&'static str], facteur: f64, prefixes: Prefixes) -> Def {
    Def { sym, alias, noms, facteur, dim: Dim::UN, decalage: 0.0, prefixes, sorte: Sorte::Angle }
}

const fn rapport(sym: &'static str, alias: &'static [&'static str], noms: &'static [&'static str], facteur: f64) -> Def {
    Def { sym, alias, noms, facteur, dim: Dim::UN, decalage: 0.0, prefixes: Prefixes::Aucun, sorte: Sorte::Rapport }
}

const fn dd(l: i8, m: i8, t: i8, i: i8, th: i8, n: i8, j: i8) -> Dim {
    Dim::de(l, m, t, i, th, n, j)
}

use Prefixes::{Aucun, Grands, Tous};

const LONGUEUR: Dim = dd(1, 0, 0, 0, 0, 0, 0);
const MASSE: Dim = dd(0, 1, 0, 0, 0, 0, 0);
const DUREE: Dim = dd(0, 0, 1, 0, 0, 0, 0);
const SURFACE: Dim = dd(2, 0, 0, 0, 0, 0, 0);
const VOLUME: Dim = dd(3, 0, 0, 0, 0, 0, 0);
const VITESSE: Dim = dd(1, 0, -1, 0, 0, 0, 0);
const FREQUENCE: Dim = dd(0, 0, -1, 0, 0, 0, 0);
const FORCE: Dim = dd(1, 1, -2, 0, 0, 0, 0);
const ENERGIE: Dim = dd(2, 1, -2, 0, 0, 0, 0);
const PUISSANCE: Dim = dd(2, 1, -3, 0, 0, 0, 0);
const PRESSION: Dim = dd(-1, 1, -2, 0, 0, 0, 0);
const CHARGE: Dim = dd(0, 0, 1, 1, 0, 0, 0);
const TEMPERATURE: Dim = dd(0, 0, 0, 0, 1, 0, 0);
const DOSE: Dim = dd(2, 0, -2, 0, 0, 0, 0);

/// Unité de masse atomique (CODATA 2022), en kg.
pub const DALTON: f64 = 1.660_539_068_92e-27;
/// Charge élémentaire (exacte), en C.
pub const E: f64 = 1.602_176_634e-19;
/// Unité astronomique (exacte, UAI 2012), en m.
pub const UA: f64 = 149_597_870_700.0;
/// Année julienne, en s.
pub const ANNEE: f64 = 31_557_600.0;
/// Année-lumière (UAI), en m.
pub const ANNEE_LUMIERE: f64 = 9_460_730_472_580_800.0;
/// Parsec (UAI 2015 : 648000/π ua), en m.
pub const PARSEC: f64 = 648_000.0 / PI * UA;

pub static DEFS: &[Def] = &[
    // Unités de base du SI
    u("m", &[], &["metre"], 1.0, LONGUEUR, Tous),
    u("g", &[], &["gramme"], 1e-3, MASSE, Tous),
    u("s", &[], &["seconde"], 1.0, DUREE, Tous),
    u("A", &[], &["ampere"], 1.0, dd(0, 0, 0, 1, 0, 0, 0), Tous),
    u("K", &[], &["kelvin"], 1.0, TEMPERATURE, Tous),
    u("mol", &[], &["mole"], 1.0, dd(0, 0, 0, 0, 0, 1, 0), Tous),
    u("cd", &[], &["candela"], 1.0, dd(0, 0, 0, 0, 0, 0, 1), Tous),
    // Unités dérivées nommées
    u("Hz", &[], &["hertz"], 1.0, FREQUENCE, Tous),
    u("N", &[], &["newton"], 1.0, FORCE, Tous),
    u("Pa", &[], &["pascal"], 1.0, PRESSION, Tous),
    u("J", &[], &["joule"], 1.0, ENERGIE, Tous),
    u("W", &[], &["watt"], 1.0, PUISSANCE, Tous),
    u("C", &[], &["coulomb"], 1.0, CHARGE, Tous),
    u("V", &[], &["volt"], 1.0, dd(2, 1, -3, -1, 0, 0, 0), Tous),
    u("F", &[], &["farad"], 1.0, dd(-2, -1, 4, 2, 0, 0, 0), Tous),
    u("Ω", &["Ω", "ohm"], &["ohm"], 1.0, dd(2, 1, -3, -2, 0, 0, 0), Tous),
    u("S", &[], &["siemens"], 1.0, dd(-2, -1, 3, 2, 0, 0, 0), Tous),
    u("Wb", &[], &["weber"], 1.0, dd(2, 1, -2, -1, 0, 0, 0), Tous),
    u("T", &[], &["tesla"], 1.0, dd(0, 1, -2, -1, 0, 0, 0), Tous),
    u("H", &[], &["henry"], 1.0, dd(2, 1, -2, -2, 0, 0, 0), Tous),
    u("lm", &[], &["lumen"], 1.0, dd(0, 0, 0, 0, 0, 0, 1), Tous),
    u("lx", &[], &["lux"], 1.0, dd(-2, 0, 0, 0, 0, 0, 1), Tous),
    u("Bq", &[], &["becquerel"], 1.0, FREQUENCE, Tous),
    u("Gy", &[], &["gray"], 1.0, DOSE, Tous),
    u("Sv", &[], &["sievert"], 1.0, DOSE, Tous),
    u("kat", &[], &["katal"], 1.0, dd(0, 0, -1, 0, 0, 1, 0), Tous),
    angle("rad", &[], &["radian"], 1.0, Tous),
    angle("sr", &[], &["steradian"], 1.0, Aucun),
    // Températures repérées
    Def { sym: "°C", alias: &["degC"], noms: &["degre celsius", "celsius"], facteur: 1.0, dim: TEMPERATURE, decalage: 273.15, prefixes: Aucun, sorte: Sorte::Normale },
    Def { sym: "°F", alias: &["degF"], noms: &["degre fahrenheit", "fahrenheit"], facteur: 5.0 / 9.0, dim: TEMPERATURE, decalage: 459.67 * 5.0 / 9.0, prefixes: Aucun, sorte: Sorte::Normale },
    // Durées
    u("min", &[], &["minute"], 60.0, DUREE, Aucun),
    u("h", &[], &["heure"], 3600.0, DUREE, Aucun),
    u("j", &["jour"], &["jour"], 86_400.0, DUREE, Aucun),
    u("sem", &[], &["semaine"], 604_800.0, DUREE, Aucun),
    u("a", &["an"], &["annee", "an"], ANNEE, DUREE, Grands),
    // Volumes, surfaces, masses
    u("L", &["l"], &["litre"], 1e-3, VOLUME, Tous),
    u("ha", &[], &["hectare"], 1e4, SURFACE, Aucun),
    u("are", &[], &["are"], 100.0, SURFACE, Aucun),
    u("t", &[], &["tonne"], 1e3, MASSE, Grands),
    u("Da", &["u"], &["dalton", "unite de masse atomique"], DALTON, MASSE, Tous),
    // Énergie, puissance, pression, électricité
    u("eV", &[], &["electronvolt", "electron volt"], E, ENERGIE, Tous),
    u("cal", &[], &["calorie"], 4.184, ENERGIE, Tous),
    u("Cal", &[], &["grande calorie"], 4184.0, ENERGIE, Aucun),
    u("Wh", &[], &["wattheure", "watt heure"], 3600.0, ENERGIE, Tous),
    u("Ah", &[], &["ampere heure", "ampereheure"], 3600.0, CHARGE, Tous),
    u("erg", &[], &["erg"], 1e-7, ENERGIE, Aucun),
    u("dyn", &[], &["dyne"], 1e-5, FORCE, Aucun),
    u("kgf", &[], &["kilogramme force"], 9.806_65, FORCE, Aucun),
    u("bar", &[], &["bar"], 1e5, PRESSION, Tous),
    u("atm", &[], &["atmosphere"], 101_325.0, PRESSION, Aucun),
    u("mmHg", &[], &["millimetre de mercure"], 133.322_387_415, PRESSION, Aucun),
    u("cmH2O", &[], &["centimetre d'eau", "centimetre d eau"], 98.0665, PRESSION, Aucun),
    u("Torr", &["torr"], &["torr"], 101_325.0 / 760.0, PRESSION, Aucun),
    u("psi", &[], &["psi"], 6_894.757_293_168_361, PRESSION, Aucun),
    u("cv", &["ch"], &["cheval vapeur", "cheval"], 735.498_75, PUISSANCE, Aucun),
    u("hp", &[], &["horsepower"], 745.699_871_582_270_2, PUISSANCE, Aucun),
    u("Ci", &[], &["curie"], 3.7e10, FREQUENCE, Tous),
    // Chimie
    u("M", &[], &["molaire"], 1e3, dd(-3, 0, 0, 0, 0, 1, 0), Tous),
    // Optique : vergence
    u("δ", &["dpt"], &["dioptrie"], 1.0, dd(-1, 0, 0, 0, 0, 0, 0), Aucun),
    // Longueurs (astronomie, atomes)
    u("ua", &["au"], &["unite astronomique"], UA, LONGUEUR, Aucun),
    u("al", &["ly"], &["annee lumiere"], ANNEE_LUMIERE, LONGUEUR, Grands),
    u("pc", &[], &["parsec"], PARSEC, LONGUEUR, Grands),
    u("Å", &["Å", "angstrom"], &["angstrom"], 1e-10, LONGUEUR, Aucun),
    // Angles
    angle("°", &["deg"], &["degre"], PI / 180.0, Aucun),
    angle("′", &["arcmin", "'"], &["minute d'arc", "minute d arc"], PI / 10_800.0, Aucun),
    angle("″", &["arcsec", "''"], &["seconde d'arc", "seconde d arc"], PI / 648_000.0, Aucun),
    angle("mas", &[], &["milliseconde d'arc", "milliseconde d arc"], PI / 648_000_000.0, Aucun),
    angle("tr", &["rev"], &["tour", "revolution"], 2.0 * PI, Aucun),
    Def { sym: "rpm", alias: &[], noms: &["tour par minute"], facteur: 2.0 * PI / 60.0, dim: FREQUENCE, decalage: 0.0, prefixes: Aucun, sorte: Sorte::Angle },
    // Rapports
    rapport("%", &[], &["pour cent", "pourcent"], 0.01),
    rapport("‰", &[], &["pour mille"], 1e-3),
    rapport("‱", &[], &["pour dix mille", "point de base"], 1e-4),
    rapport("ppm", &[], &["partie par million"], 1e-6),
    rapport("ppb", &[], &["partie par milliard"], 1e-9),
    // Niveau en décibels : une étiquette (60 dB vaut 60), le calcul des
    // niveaux se fait par les fonctions d'acoustique.
    rapport("dB", &["db"], &["decibel"], 1.0),
    // Unités anglo-saxonnes, marine
    u("po", &["inch", "in"], &["pouce", "inch"], 0.0254, LONGUEUR, Aucun),
    u("ft", &[], &["pied", "foot", "feet"], 0.3048, LONGUEUR, Aucun),
    u("yd", &[], &["yard"], 0.9144, LONGUEUR, Aucun),
    u("mi", &[], &["mile"], 1_609.344, LONGUEUR, Aucun),
    u("nmi", &[], &["mille marin", "mille nautique"], 1_852.0, LONGUEUR, Aucun),
    u("kn", &["nd"], &["noeud"], 1_852.0 / 3_600.0, VITESSE, Aucun),
    u("mph", &[], &["mile par heure"], 0.447_04, VITESSE, Aucun),
    u("lb", &[], &["livre", "pound"], 0.453_592_37, MASSE, Aucun),
    u("oz", &[], &["once", "ounce"], 0.028_349_523_125, MASSE, Aucun),
    u("gal", &[], &["gallon"], 3.785_411_784e-3, VOLUME, Aucun),
];

pub const PREFIXES: &[(&str, &str, i32)] = &[
    ("Q", "quetta", 30), ("R", "ronna", 27), ("Y", "yotta", 24), ("Z", "zetta", 21),
    ("E", "exa", 18), ("P", "peta", 15), ("T", "tera", 12), ("G", "giga", 9),
    ("M", "mega", 6), ("k", "kilo", 3), ("h", "hecto", 2), ("da", "deca", 1),
    ("d", "deci", -1), ("c", "centi", -2), ("m", "milli", -3), ("µ", "micro", -6),
    ("n", "nano", -9), ("p", "pico", -12), ("f", "femto", -15), ("a", "atto", -18),
    ("z", "zepto", -21), ("y", "yocto", -24), ("r", "ronto", -27), ("q", "quecto", -30),
];

fn puissance10(e: i32) -> f64 {
    // `10f64.powi` arrondit mal certaines puissances négatives (1e-6) :
    // passer par le texte donne la valeur décimale la plus proche.
    format!("1e{e}").parse().unwrap_or(1.0)
}

/// Unité simple (éventuellement préfixée) : `km`, `°C`, `µF`.
#[derive(Clone, Debug, PartialEq)]
pub struct Simple {
    pub sym: String,
    pub facteur: f64,
    pub dim: Dim,
    pub decalage: f64,
    pub sorte: Sorte,
    /// Indice dans `DEFS` et exposant du préfixe (0 : sans préfixe).
    pub def: usize,
    pub prefixe: i32,
}

impl Simple {
    fn de(def: usize, prefixe: Option<(&str, i32)>) -> Simple {
        let d = &DEFS[def];
        let (p, e) = prefixe.unwrap_or(("", 0));
        Simple {
            sym: format!("{p}{}", d.sym),
            facteur: d.facteur * puissance10(e),
            dim: d.dim,
            decalage: d.decalage,
            sorte: d.sorte,
            def,
            prefixe: e,
        }
    }

    /// Même unité avec un autre préfixe (s'il est admis).
    pub fn reprefixer(&self, e: i32) -> Option<Simple> {
        let d = &DEFS[self.def];
        if e == 0 {
            return Some(Simple::de(self.def, None));
        }
        let (p, _, _) = PREFIXES.iter().find(|(_, _, x)| *x == e)?;
        let admis = match d.prefixes {
            Tous => true,
            Grands => e > 0,
            Aucun => false,
        };
        admis.then(|| Simple::de(self.def, Some((p, e))))
    }

    pub fn prefixable(&self) -> bool {
        DEFS[self.def].prefixes != Aucun
    }
}

/// Unité simple par son symbole : exact d'abord (`min`, `Pa`, `cd`), puis
/// préfixe + symbole (`km`, `mmol`, `kWh`).
pub fn simple(sym: &str) -> Option<Simple> {
    if let Some(i) = DEFS.iter().position(|d| d.sym == sym || d.alias.contains(&sym)) {
        return Some(Simple::de(i, None));
    }
    let mut candidats: Vec<(&str, i32)> = PREFIXES.iter().map(|(p, _, e)| (*p, *e)).collect();
    candidats.extend([("μ", -6), ("u", -6)]);
    candidats.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    for (p, e) in candidats {
        let Some(reste) = sym.strip_prefix(p) else { continue };
        if reste.is_empty() {
            continue;
        }
        let Some(i) = DEFS.iter().position(|d| d.sym == reste || d.alias.contains(&reste)) else { continue };
        let d = &DEFS[i];
        let admis = match d.prefixes {
            Tous => true,
            Grands => e > 0,
            Aucun => false,
        };
        // Le kilogramme s'écrit « kg » : pas de « kkg ».
        if admis {
            let p = if p == "μ" || p == "u" { "µ" } else { p };
            return Some(Simple::de(i, Some((p, e))));
        }
    }
    None
}

/// Unité nommée en toutes lettres (« kilomètre », « degrés Celsius »).
fn par_nom(nom: &str) -> Option<Simple> {
    let n = super::normaliser_espaces(nom);
    let cherche = |n: &str| DEFS.iter().position(|d| d.noms.contains(&n));
    let essais = |n: &str| -> Option<(usize, Option<(&'static str, i32)>)> {
        if let Some(i) = cherche(n) {
            return Some((i, None));
        }
        for (p, nom_p, e) in PREFIXES {
            if let Some(reste) = n.strip_prefix(nom_p) {
                let reste = reste.trim_start();
                if let Some(i) = cherche(reste) {
                    if DEFS[i].prefixes == Tous || (DEFS[i].prefixes == Grands && *e > 0) {
                        return Some((i, Some((*p, *e))));
                    }
                }
            }
        }
        None
    };
    let pluriel = |n: &str| -> Option<String> {
        // « mètres », « degrés celsius », « années lumière » : un « s » par mot.
        let mots: Vec<String> = n.split(' ').map(|m| m.strip_suffix('s').filter(|r| !r.is_empty() && m != "lux" && m != "siemens" && m != "celsius").unwrap_or(m).to_string()).collect();
        let s = mots.join(" ");
        (s != n).then_some(s)
    };
    let (i, p) = essais(&n).or_else(|| pluriel(&n).and_then(|s| essais(&s)))?;
    Some(Simple::de(i, p))
}

/// Unité composée : produit d'unités simples à des puissances entières, dans
/// l'ordre de l'écriture. Vide : nombre sans unité.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Unite {
    pub parts: Vec<(Simple, i8)>,
}

impl Unite {
    pub fn vide() -> Unite {
        Unite::default()
    }

    pub fn de_simple(s: Simple) -> Unite {
        Unite { parts: vec![(s, 1)] }
    }

    pub fn est_vide(&self) -> bool {
        self.parts.is_empty()
    }

    /// Facteur vers les unités de base du SI (sans le décalage).
    pub fn facteur(&self) -> f64 {
        self.parts.iter().map(|(s, p)| s.facteur.powi(*p as i32)).product()
    }

    pub fn dim(&self) -> Dim {
        self.parts.iter().fold(Dim::UN, |d, (s, p)| d.plus(&s.dim, *p))
    }

    /// Température repérée (°C, °F seuls) : son décalage vers le kelvin.
    pub fn reperee(&self) -> Option<f64> {
        match self.parts.as_slice() {
            [(s, 1)] if s.decalage != 0.0 => Some(s.decalage),
            _ => None,
        }
    }

    pub fn a_des_angles(&self) -> bool {
        self.parts.iter().any(|(s, _)| s.sorte == Sorte::Angle)
    }

    /// Unités autres que des angles.
    fn a_des_non_angles(&self) -> bool {
        self.parts.iter().any(|(s, _)| s.sorte != Sorte::Angle)
    }

    /// Produit `self · autre^signe` : l'unité obtenue et le facteur numérique
    /// qui vient des unités fusionnées (km · m → km², avec le facteur 1/1000).
    pub fn produit(&self, autre: &Unite, signe: i8) -> (Unite, f64) {
        let mut parts = self.parts.clone();
        let mut k = 1.0;
        for (s, p) in &autre.parts {
            let p = p * signe;
            if let Some(e) = parts.iter_mut().find(|(x, _)| x.sym == s.sym) {
                e.1 += p;
            } else if let Some(e) = parts.iter_mut().find(|(x, _)| x.dim == s.dim && !x.dim.est_nulle() && x.sorte == s.sorte) {
                // Même dimension, autre unité (km et m, °C et K) : convertie
                // dans la première.
                k *= (s.facteur / e.0.facteur).powi(p as i32);
                e.1 += p;
            } else {
                parts.push((s.clone(), p));
            }
        }
        parts.retain(|(_, p)| *p != 0);
        let mut u = Unite { parts };
        k *= u.reduire_rapports();
        (u, k)
    }

    /// Les rapports (%, ppm) ne restent que seuls, à la puissance 1.
    fn reduire_rapports(&mut self) -> f64 {
        let seul = self.parts.len() == 1 && self.parts[0].1 == 1;
        if seul {
            return 1.0;
        }
        let mut k = 1.0;
        self.parts.retain(|(s, p)| {
            if s.sorte == Sorte::Rapport {
                k *= s.facteur.powi(*p as i32);
                false
            } else {
                true
            }
        });
        k
    }

    /// Les angles disparaissent d'un produit qui a d'autres unités et dont
    /// l'autre facteur n'a pas d'angle (ω × r donne des m/s), sauf s'il ne
    /// resterait rien (ω × t donne des rad).
    pub fn produit_physique(a: &Unite, b: &Unite, signe: i8) -> (Unite, f64) {
        let (u, k) = a.produit(b, signe);
        let retirer = if signe > 0 {
            (a.a_des_angles() && !b.a_des_angles() && b.a_des_non_angles())
                || (b.a_des_angles() && !a.a_des_angles() && a.a_des_non_angles())
        } else {
            // Au dénominateur : v / ω donne des m.
            b.a_des_angles() && !a.a_des_angles()
        };
        if !retirer || !u.a_des_angles() {
            return (u, k);
        }
        let sans: Vec<(Simple, i8)> = u.parts.iter().filter(|(s, _)| s.sorte != Sorte::Angle).cloned().collect();
        if sans.is_empty() {
            return (u, k);
        }
        let k2: f64 = u.parts.iter().filter(|(s, _)| s.sorte == Sorte::Angle).map(|(s, p)| s.facteur.powi(*p as i32)).product();
        (Unite { parts: sans }, k * k2)
    }

    pub fn puissance(&self, n: i8) -> Unite {
        Unite { parts: self.parts.iter().map(|(s, p)| (s.clone(), p.saturating_mul(n))).filter(|(_, p)| *p != 0).collect() }
    }

    /// Racine k-ième, si toutes les puissances restent entières.
    pub fn racine(&self, k: i8) -> Option<Unite> {
        let mut parts = Vec::new();
        for (s, p) in &self.parts {
            if p % k != 0 {
                return None;
            }
            parts.push((s.clone(), p / k));
        }
        Some(Unite { parts })
    }

    /// Unités de base du SI pour cette dimension (kg·m²/s²).
    pub fn si(dim: &Dim) -> Unite {
        const ORDRE: [(usize, &str); 7] = [(1, "kg"), (0, "m"), (2, "s"), (3, "A"), (4, "K"), (5, "mol"), (6, "cd")];
        let parts = ORDRE
            .iter()
            .filter(|(k, _)| dim.0[*k] != 0)
            .filter_map(|(k, sym)| simple(sym).map(|s| (s, dim.0[*k])))
            .collect();
        Unite { parts }
    }

    /// Unité SI nommée pour cette dimension (N, J, W, Pa…), s'il y en a une.
    pub fn nommee(dim: &Dim) -> Option<Unite> {
        const NOMMEES: [&str; 12] = ["N", "J", "W", "Pa", "C", "V", "Ω", "F", "H", "T", "Wb", "S"];
        NOMMEES.iter().filter_map(|s| simple(s)).find(|s| s.dim == *dim).map(Unite::de_simple)
    }
}

/// Exposant en caractères surélevés : 2 → « ² », -1 → « ⁻¹ ».
pub fn exposant(n: impl Into<i32>) -> String {
    let n: i32 = n.into();
    n.to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            _ => '⁹',
        })
        .collect()
}

impl fmt::Display for Unite {
    /// `km/h`, `m/s²`, `J/(kg·K)`, `mol⁻¹`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let terme = |s: &Simple, p: i8| if p == 1 { s.sym.clone() } else { format!("{}{}", s.sym, exposant(p)) };
        let num: Vec<String> = self.parts.iter().filter(|(_, p)| *p > 0).map(|(s, p)| terme(s, *p)).collect();
        let den: Vec<String> = self.parts.iter().filter(|(_, p)| *p < 0).map(|(s, p)| terme(s, -p)).collect();
        if num.is_empty() {
            let tous: Vec<String> = self.parts.iter().map(|(s, p)| terme(s, *p)).collect();
            return write!(f, "{}", tous.join("·"));
        }
        write!(f, "{}", num.join("·"))?;
        match den.len() {
            0 => Ok(()),
            1 => write!(f, "/{}", den[0]),
            _ => write!(f, "/({})", den.join("·")),
        }
    }
}

// ─── Lecture ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
enum Jeton {
    Sym(String),
    Exp(i8),
    Fois,
    Par,
    Ouvre,
    Ferme,
    Un,
}

fn surs(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        '⁻' => '-',
        _ => return None,
    })
}

fn est_lettre(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '°' | '%' | '‰' | '′' | '″' | '\'' | 'Ω' | 'Å' | 'µ')
}

fn jetons(texte: &str) -> Result<Vec<Jeton>, String> {
    let cs: Vec<char> = texte.chars().collect();
    let mut v = Vec::new();
    let mut i = 0;
    let lire_exp = |i: &mut usize, cs: &[char]| -> Result<i8, String> {
        let debut = *i;
        if *i < cs.len() && matches!(cs[*i], '-' | '−') {
            *i += 1;
        }
        while *i < cs.len() && cs[*i].is_ascii_digit() {
            *i += 1;
        }
        let s: String = cs[debut..*i].iter().map(|c| if *c == '−' { '-' } else { *c }).collect();
        s.parse::<i8>().map_err(|_| format!("exposant invalide après « {} »", cs[..debut].iter().collect::<String>()))
    };
    while i < cs.len() {
        let c = cs[i];
        if c == '°' && i + 1 < cs.len() && matches!(cs[i + 1], 'C' | 'F') && !(i + 2 < cs.len() && cs[i + 2].is_alphabetic()) {
            v.push(Jeton::Sym(format!("°{}", cs[i + 1])));
            i += 2;
        } else if c == '\'' && i + 1 < cs.len() && cs[i + 1] == '\'' {
            v.push(Jeton::Sym("″".into()));
            i += 2;
        } else if est_lettre(c) {
            let debut = i;
            while i < cs.len() && est_lettre(cs[i]) && !(i > debut && cs[i] == '°') {
                i += 1;
            }
            // Le centimètre d'eau : ici, le 2 n'est pas un exposant.
            let suite = |k: usize| cs.get(i + k).copied();
            if cs[debut..i] == ['c', 'm', 'H'] && suite(0) == Some('2') && suite(1) == Some('O') && !suite(2).is_some_and(est_lettre) {
                i += 2;
            }
            v.push(Jeton::Sym(cs[debut..i].iter().collect()));
            // `m2`, `s-1` : exposant collé (écriture sans caractères surélevés).
            if i < cs.len() && (cs[i].is_ascii_digit() || (matches!(cs[i], '-' | '−') && i + 1 < cs.len() && cs[i + 1].is_ascii_digit())) {
                v.push(Jeton::Exp(lire_exp(&mut i, &cs)?));
            }
        } else if surs(c).is_some() {
            let debut = i;
            while i < cs.len() && surs(cs[i]).is_some() {
                i += 1;
            }
            let s: String = cs[debut..i].iter().filter_map(|c| surs(*c)).collect();
            v.push(Jeton::Exp(s.parse().map_err(|_| "exposant invalide".to_string())?));
        } else if c == '^' || (c == '*' && i + 1 < cs.len() && cs[i + 1] == '*') {
            i += if c == '^' { 1 } else { 2 };
            let paren = i < cs.len() && cs[i] == '(';
            if paren {
                i += 1;
            }
            v.push(Jeton::Exp(lire_exp(&mut i, &cs)?));
            if paren {
                if i < cs.len() && cs[i] == ')' {
                    i += 1;
                } else {
                    return Err("« ) » attendue après l'exposant".into());
                }
            }
        } else if matches!(c, '·' | '*' | '.' | '⋅' | '∙' | '×') {
            v.push(Jeton::Fois);
            i += 1;
        } else if matches!(c, '/' | '÷') {
            v.push(Jeton::Par);
            i += 1;
        } else if c == '(' {
            v.push(Jeton::Ouvre);
            i += 1;
        } else if c == ')' {
            v.push(Jeton::Ferme);
            i += 1;
        } else if c == '1' && (i + 1 == cs.len() || !cs[i + 1].is_ascii_digit()) {
            v.push(Jeton::Un);
            i += 1;
        } else if c.is_whitespace() {
            // Espace entre deux unités : produit (« N m »).
            if matches!(v.last(), Some(Jeton::Sym(_) | Jeton::Exp(_) | Jeton::Ferme)) {
                let mut j = i;
                while j < cs.len() && cs[j].is_whitespace() {
                    j += 1;
                }
                if j < cs.len() && (est_lettre(cs[j]) || cs[j] == '(') {
                    v.push(Jeton::Fois);
                }
            }
            i += 1;
        } else {
            return Err(format!("caractère inattendu « {c} »"));
        }
    }
    Ok(v)
}

struct Lecteur {
    j: Vec<Jeton>,
    i: usize,
}

impl Lecteur {
    /// expr := facteur ((· | /) facteur)* ; après « / », les facteurs liés
    /// par « · » restent au dénominateur (`W/m·K` = W/(m·K)).
    fn expr(&mut self) -> Result<Unite, String> {
        let mut u = self.facteur()?;
        let mut signe = 1;
        loop {
            match self.j.get(self.i) {
                Some(Jeton::Fois) => {
                    self.i += 1;
                }
                Some(Jeton::Par) => {
                    self.i += 1;
                    signe = -1;
                }
                _ => return Ok(u),
            }
            let f = self.facteur()?;
            u = Unite { parts: fusionner(u.parts, f.puissance(signe).parts) };
        }
    }

    fn facteur(&mut self) -> Result<Unite, String> {
        let base = match self.j.get(self.i).cloned() {
            Some(Jeton::Sym(s)) => {
                self.i += 1;
                Unite::de_simple(simple(&s).ok_or_else(|| inconnue(&s))?)
            }
            Some(Jeton::Ouvre) => {
                self.i += 1;
                let u = self.expr()?;
                if self.j.get(self.i) != Some(&Jeton::Ferme) {
                    return Err("« ) » manquante".into());
                }
                self.i += 1;
                u
            }
            Some(Jeton::Un) => {
                self.i += 1;
                Unite::vide()
            }
            Some(j) => return Err(format!("unité attendue, pas « {} »", montrer(&j))),
            None => return Err("unité attendue".into()),
        };
        if let Some(Jeton::Exp(e)) = self.j.get(self.i) {
            let e = *e;
            self.i += 1;
            return Ok(base.puissance(e));
        }
        Ok(base)
    }
}

fn montrer(j: &Jeton) -> String {
    match j {
        Jeton::Sym(s) => s.clone(),
        Jeton::Exp(e) => exposant(*e),
        Jeton::Fois => "·".into(),
        Jeton::Par => "/".into(),
        Jeton::Ouvre => "(".into(),
        Jeton::Ferme => ")".into(),
        Jeton::Un => "1".into(),
    }
}

fn inconnue(s: &str) -> String {
    format!("unité inconnue « {s} »")
}

/// Fusion par symbole (m · m = m²), sans conversion.
fn fusionner(mut a: Vec<(Simple, i8)>, b: Vec<(Simple, i8)>) -> Vec<(Simple, i8)> {
    for (s, p) in b {
        if let Some(e) = a.iter_mut().find(|(x, _)| x.sym == s.sym) {
            e.1 += p;
        } else {
            a.push((s, p));
        }
    }
    a.retain(|(_, p)| *p != 0);
    a
}

/// Lit une unité écrite en symboles (`km/h`, `J/(kg·K)`, `m.s-2`) ou en
/// toutes lettres (« kilomètre par heure », « mètre par seconde carrée »).
pub fn lire(texte: &str) -> Result<Unite, String> {
    let t = texte.trim();
    if t.is_empty() || t == "1" {
        return Ok(Unite::vide());
    }
    let symboles = jetons(t).and_then(|j| {
        let mut l = Lecteur { j, i: 0 };
        let u = l.expr()?;
        if l.i < l.j.len() {
            return Err(format!("« {} » inattendu", montrer(&l.j[l.i])));
        }
        Ok(u)
    });
    match symboles {
        Ok(u) => Ok(u),
        Err(e) => lire_en_lettres(t).ok_or(e),
    }
}

/// « kilomètre par heure », « joule par kilogramme et par kelvin »,
/// « mètre par seconde carrée », « newton mètre », « degrés Celsius ».
fn lire_en_lettres(texte: &str) -> Option<Unite> {
    let n = super::normaliser_espaces(texte);
    let mots: Vec<&str> = n.split(' ').filter(|m| !m.is_empty()).collect();
    let mut parts: Vec<(Simple, i8)> = Vec::new();
    let mut signe = 1i8;
    let mut i = 0;
    while i < mots.len() {
        let m = mots[i];
        match m {
            "par" => {
                signe = -1;
                i += 1;
                continue;
            }
            "et" => {
                i += 1;
                continue;
            }
            "carre" | "carres" | "carree" | "carrees" | "cube" | "cubes" => {
                let e = if m.starts_with("carre") { 2 } else { 3 };
                let (_, p) = parts.last_mut()?;
                *p *= e;
                i += 1;
                continue;
            }
            _ => {}
        }
        // Nom le plus long d'abord : « unité astronomique », « degré Celsius ».
        let mut trouve = None;
        for k in (1..=4.min(mots.len() - i)).rev() {
            let essai = mots[i..i + k].join(" ");
            if let Some(s) = par_nom(&essai).or_else(|| if k == 1 { simple(mots[i]) } else { None }) {
                trouve = Some((s, k));
                break;
            }
        }
        let (s, k) = trouve?;
        parts = fusionner(parts, vec![(s, signe)]);
        i += k;
    }
    (!parts.is_empty()).then_some(Unite { parts })
}

/// Le texte, pris dans du code après un nombre ou `en`, est-il une unité ?
pub fn lire_code(texte: &str) -> bool {
    lire(texte).is_ok_and(|u| !u.est_vide())
}

/// Symboles de toutes les unités (sans préfixe), pour une dimension ou toutes.
pub fn liste(dim: Option<Dim>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Some(d) = dim {
        // L'écriture SI d'abord (m/s), puis les écritures courantes (km/h).
        let si = Unite::si(&d).to_string();
        if !si.is_empty() && simple(&si).is_none() {
            v.push(si);
        }
        for c in COURANTES {
            if lire(c).is_ok_and(|u| u.dim() == d) && !v.iter().any(|x| x == c) {
                v.push(c.to_string());
            }
        }
    }
    for d in DEFS.iter().filter(|x| dim.is_none_or(|y| x.dim == y)) {
        if !v.iter().any(|x| x == d.sym) {
            v.push(d.sym.to_string());
        }
    }
    v
}

/// Unités composées d'usage courant, proposées par `unites(…)`.
const COURANTES: &[&str] = &[
    "km/h", "m/s²", "kg/m³", "g/L", "g/cm³", "mol/L", "g/mol", "L/mol", "J/(kg·K)", "J/(mol·K)",
    "W/(m·K)", "N·m", "kg·m/s", "rad/s", "tr/min", "m³/s", "L/min", "V/m", "A/m²", "Ω·m", "cm⁻¹",
];

/// Nom en toutes lettres d'une unité simple (sans préfixe).
pub fn nom_de(sym: &str) -> Option<&'static str> {
    DEFS.iter().find(|d| d.sym == sym).and_then(|d| d.noms.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> String {
        lire(t).map(|u| u.to_string()).unwrap_or_else(|e| format!("erreur : {e}"))
    }

    #[test]
    fn lecture_et_affichage() {
        assert_eq!(s("km/h"), "km/h");
        assert_eq!(s("m/s²"), "m/s²");
        assert_eq!(s("m/s^2"), "m/s²");
        assert_eq!(s("m.s-2"), "m/s²");
        assert_eq!(s("m/s/s"), "m/s²");
        assert_eq!(s("J/(kg·K)"), "J/(kg·K)");
        assert_eq!(s("W/m·K"), "W/(m·K)");
        assert_eq!(s("kg·m²·s⁻²"), "kg·m²/s²");
        assert_eq!(s("mol⁻¹"), "mol⁻¹");
        assert_eq!(s("1/s"), "s⁻¹");
        assert_eq!(s("N m"), "N·m");
        assert_eq!(s("°C"), "°C");
        assert_eq!(s("µF"), "µF");
        assert_eq!(s("uF"), "µF");
        assert_eq!(s("μs"), "µs");
        assert_eq!(s("ohm"), "Ω");
        assert_eq!(s("kΩ"), "kΩ");
        assert_eq!(s("kWh"), "kWh");
        assert_eq!(s("mmol/L"), "mmol/L");
        assert_eq!(s("Ma"), "Ma");
        assert_eq!(s("(m/s)²"), "m²/s²");
        assert_eq!(s("kilomètre par heure"), "km/h");
        assert_eq!(s("mètres par seconde carrée"), "m/s²");
        assert_eq!(s("joule par kilogramme et par kelvin"), "J/(kg·K)");
        assert_eq!(s("degrés Celsius"), "°C");
        assert_eq!(s("unités astronomiques"), "ua");
        assert_eq!(s("newton mètre"), "N·m");
        assert!(lire("xyz").is_err());
        assert!(lire("m/").is_err());
        assert!(lire("ma").is_err());
    }

    #[test]
    fn centimetre_d_eau() {
        assert_eq!(simple("cmH2O").map(|s| s.facteur), Some(98.0665));
        assert_eq!(s("mL/cmH2O"), "mL/cmH2O");
        // Un chiffre collé est un exposant, comme partout : mmHg2, m2.
        assert_eq!(s("cmH2O2"), "cmH2O²");
        assert!(lire("cmH2").is_err() && lire("cmH2Ox").is_err());
    }

    #[test]
    fn symboles_exacts_avant_les_prefixes() {
        assert_eq!(simple("min").map(|s| s.facteur), Some(60.0));
        assert_eq!(simple("Pa").map(|s| s.facteur), Some(1.0));
        assert_eq!(simple("cd").map(|s| s.dim), Some(Dim::de(0, 0, 0, 0, 0, 0, 1)));
        assert_eq!(simple("ha").map(|s| s.facteur), Some(1e4));
        assert_eq!(simple("cal").map(|s| s.facteur), Some(4.184));
        assert_eq!(simple("kcal").map(|s| s.facteur), Some(4184.0));
        assert_eq!(simple("mm").map(|s| s.facteur), Some(1e-3));
        assert_eq!(simple("kg").map(|s| s.facteur), Some(1.0));
        assert_eq!(simple("µm").map(|s| s.facteur), Some(1e-6));
        assert!(simple("ma").is_none(), "milli-année : préfixe refusé");
        assert!(simple("kmin").is_none());
    }

    #[test]
    fn produits() {
        let km = lire("km").unwrap();
        let m = lire("m").unwrap();
        let (u, k) = km.produit(&m, -1);
        assert!(u.est_vide());
        assert_eq!(k, 1000.0);
        let (u, k) = lire("J/(kg·°C)").unwrap().produit(&lire("K").unwrap(), 1);
        assert_eq!(u.to_string(), "J/kg");
        assert_eq!(k, 1.0);
        let (u, _) = Unite::produit_physique(&lire("rad/s").unwrap(), &lire("m").unwrap(), 1);
        assert_eq!(u.to_string(), "m/s");
        let (u, _) = Unite::produit_physique(&lire("rad/s").unwrap(), &lire("s").unwrap(), 1);
        assert_eq!(u.to_string(), "rad");
        let (u, _) = Unite::produit_physique(&lire("rad/s").unwrap(), &lire("rad/s").unwrap(), 1);
        assert_eq!(u.to_string(), "rad²/s²");
        let (u, _) = Unite::produit_physique(&lire("rad").unwrap(), &lire("s").unwrap(), -1);
        assert_eq!(u.to_string(), "rad/s");
        let (u, k) = lire("%").unwrap().produit(&lire("m").unwrap(), 1);
        assert_eq!((u.to_string(), k), ("m".to_string(), 0.01));
    }
}
