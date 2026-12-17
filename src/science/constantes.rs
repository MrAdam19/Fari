//! Constantes physiques (CODATA 2022, NIST) et astronomiques (UAI).
//!
//! Chaque constante mesurée porte son incertitude-type ; elle a sa propre
//! source d'incertitude, la même à chaque appel : `G - G` vaut 0 ± 0.

use std::f64::consts::PI;

use super::grandeur::Grandeur;
use super::unite;

pub struct Constante {
    pub sym: &'static str,
    /// Autres écritures acceptées (sensibles à la casse).
    pub alias: &'static [&'static str],
    /// Noms en toutes lettres (sans accents, minuscules).
    pub noms: &'static [&'static str],
    pub description: &'static str,
    pub valeur: f64,
    pub incertitude: f64,
    pub unite: &'static str,
}

const H: f64 = 6.626_070_15e-34;
const E: f64 = 1.602_176_634e-19;
const K: f64 = 1.380_649e-23;
const NA: f64 = 6.022_140_76e23;
const C: f64 = 299_792_458.0;
const G: f64 = 6.674_30e-11;
const UG: f64 = 0.000_15e-11;

/// Masse d'un astre à partir de son paramètre gravitationnel GM (connu bien
/// plus précisément que G) : l'incertitude vient de G.
const fn masse(gm: f64) -> (f64, f64) {
    let m = gm / G;
    (m, m * UG / G)
}

const fn c(
    sym: &'static str,
    alias: &'static [&'static str],
    noms: &'static [&'static str],
    description: &'static str,
    valeur: f64,
    incertitude: f64,
    unite: &'static str,
) -> Constante {
    Constante { sym, alias, noms, description, valeur, incertitude, unite }
}

const SOLEIL: (f64, f64) = masse(1.327_124_400_41e20);
const TERRE: (f64, f64) = masse(3.986_004_418e14);
const LUNE: (f64, f64) = masse(4.902_800_118e12);

pub static CONSTANTES: &[Constante] = &[
    // Constantes exactes du SI (2019)
    c("c", &["c0"], &["vitesse de la lumiere", "celerite de la lumiere", "vitesse de la lumiere dans le vide"], "vitesse de la lumière dans le vide", C, 0.0, "m/s"),
    c("h", &[], &["constante de planck", "planck"], "constante de Planck", H, 0.0, "J·s"),
    c("ħ", &["hbar", "h_barre"], &["constante de planck reduite", "planck reduite"], "constante de Planck réduite (h/2π)", H / (2.0 * PI), 0.0, "J·s"),
    c("e", &["qe"], &["charge elementaire"], "charge élémentaire", E, 0.0, "C"),
    c("k", &["kB", "k_B"], &["constante de boltzmann", "boltzmann"], "constante de Boltzmann", K, 0.0, "J/K"),
    c("NA", &["N_A", "Na"], &["constante d avogadro", "nombre d avogadro", "avogadro"], "constante d'Avogadro", NA, 0.0, "mol⁻¹"),
    c("R", &[], &["constante des gaz parfaits", "constante molaire des gaz", "constante des gaz"], "constante des gaz parfaits (NA·k)", NA * K, 0.0, "J/(mol·K)"),
    c("F", &[], &["constante de faraday", "faraday"], "constante de Faraday (NA·e)", NA * E, 0.0, "C/mol"),
    c("σ", &["sigma"], &["constante de stefan boltzmann", "stefan boltzmann"], "constante de Stefan-Boltzmann", 5.670_374_419e-8, 0.0, "W/(m²·K⁴)"),
    c("b", &["b_wien"], &["constante de wien", "wien"], "constante de la loi de Wien (λmax·T)", 2.897_771_955e-3, 0.0, "m·K"),
    c("Vm", &["V_m"], &["volume molaire", "volume molaire des gaz"], "volume molaire d'un gaz parfait à 0 °C et 101 325 Pa", NA * K * 273.15 / 101_325.0 * 1e3, 0.0, "L/mol"),
    c("Φ0", &["phi0"], &["quantum de flux magnetique", "quantum de flux"], "quantum de flux magnétique (h/2e)", H / (2.0 * E), 0.0, "Wb"),
    c("KJ", &["K_J"], &["constante de josephson", "josephson"], "constante de Josephson (2e/h)", 2.0 * E / H, 0.0, "Hz/V"),
    c("RK", &["R_K"], &["constante de von klitzing", "von klitzing"], "constante de von Klitzing (h/e²)", H / (E * E), 0.0, "Ω"),
    // Conventions
    c("g", &["g0", "g_n"], &["pesanteur", "pesanteur standard", "acceleration de la pesanteur", "intensite de la pesanteur"], "accélération normale de la pesanteur (conventionnelle)", 9.806_65, 0.0, "m/s²"),
    c("atm", &["p0"], &["atmosphere normale", "pression atmospherique normale", "atmosphere"], "atmosphère normale", 101_325.0, 0.0, "Pa"),
    // Constantes mesurées (CODATA 2022)
    c("G", &[], &["constante gravitationnelle", "constante de gravitation", "constante de la gravitation universelle"], "constante gravitationnelle", G, UG, "m³/(kg·s²)"),
    c("ε0", &["eps0", "epsilon0", "ε_0"], &["permittivite du vide", "permittivite dielectrique du vide"], "permittivité du vide", 8.854_187_818_8e-12, 0.000_000_001_4e-12, "F/m"),
    c("µ0", &["μ0", "mu0", "µ_0"], &["permeabilite du vide", "permeabilite magnetique du vide"], "perméabilité du vide", 1.256_637_061_27e-6, 0.000_000_000_20e-6, "N/A²"),
    c("Z0", &["Z_0"], &["impedance du vide", "impedance caracteristique du vide"], "impédance caractéristique du vide", 376.730_313_412, 0.000_000_059, "Ω"),
    c("me", &["m_e"], &["masse de l electron", "masse electron"], "masse de l'électron", 9.109_383_713_9e-31, 0.000_000_002_8e-31, "kg"),
    c("mp", &["m_p"], &["masse du proton", "masse proton"], "masse du proton", 1.672_621_925_95e-27, 0.000_000_000_52e-27, "kg"),
    c("mn", &["m_n"], &["masse du neutron", "masse neutron"], "masse du neutron", 1.674_927_500_56e-27, 0.000_000_000_85e-27, "kg"),
    c("mµ", &["mμ", "m_mu", "mmu"], &["masse du muon", "masse muon"], "masse du muon", 1.883_531_627e-28, 0.000_000_042e-28, "kg"),
    c("mα", &["m_alpha", "malpha"], &["masse de la particule alpha", "masse alpha"], "masse de la particule α", 6.644_657_345_0e-27, 0.000_000_002_1e-27, "kg"),
    c("md", &["m_d"], &["masse du deuteron", "masse deuteron"], "masse du deuton", 3.343_583_776_8e-27, 0.000_000_001_0e-27, "kg"),
    c("mu", &["m_u"], &["constante de masse atomique", "unite de masse atomique"], "constante de masse atomique (1 Da)", unite::DALTON, 0.000_000_000_52e-27, "kg"),
    c("α", &["alpha"], &["constante de structure fine", "structure fine"], "constante de structure fine", 7.297_352_564_3e-3, 0.000_000_001_1e-3, ""),
    c("a0", &["a_0"], &["rayon de bohr", "bohr"], "rayon de Bohr", 5.291_772_105_44e-11, 0.000_000_000_82e-11, "m"),
    c("R∞", &["Rinf", "R_inf"], &["constante de rydberg", "rydberg"], "constante de Rydberg", 10_973_731.568_157, 0.000_012, "m⁻¹"),
    c("re", &["r_e"], &["rayon classique de l electron", "rayon de l electron"], "rayon classique de l'électron", 2.817_940_320_5e-15, 0.000_000_001_3e-15, "m"),
    c("λC", &["lambda_C", "lambdaC"], &["longueur d onde de compton", "compton"], "longueur d'onde de Compton de l'électron", 2.426_310_235_38e-12, 0.000_000_000_76e-12, "m"),
    c("µB", &["μB", "mu_B", "muB"], &["magneton de bohr"], "magnéton de Bohr", 9.274_010_065_7e-24, 0.000_000_002_9e-24, "J/T"),
    c("µN", &["μN", "mu_N", "muN"], &["magneton nucleaire"], "magnéton nucléaire", 5.050_783_739_3e-27, 0.000_000_001_6e-27, "J/T"),
    c("Eh", &["E_h"], &["energie de hartree", "hartree"], "énergie de Hartree", 4.359_744_722_206_0e-18, 0.000_000_000_004_8e-18, "J"),
    // Astronomie (UAI 2015, valeurs nominales ; masses par GM/G)
    c("ua", &["au"], &["unite astronomique"], "unité astronomique", unite::UA, 0.0, "m"),
    c("al", &["ly"], &["annee lumiere"], "année-lumière", unite::ANNEE_LUMIERE, 0.0, "m"),
    c("pc", &[], &["parsec"], "parsec", unite::PARSEC, 0.0, "m"),
    c("M☉", &["Msoleil", "M_soleil"], &["masse du soleil", "masse solaire"], "masse du Soleil", SOLEIL.0, SOLEIL.1, "kg"),
    c("R☉", &["Rsoleil", "R_soleil"], &["rayon du soleil", "rayon solaire"], "rayon du Soleil (nominal UAI)", 6.957e8, 0.0, "m"),
    c("L☉", &["Lsoleil", "L_soleil"], &["luminosite du soleil", "luminosite solaire"], "luminosité du Soleil (nominale UAI)", 3.828e26, 0.0, "W"),
    c("M⊕", &["Mterre", "M_terre"], &["masse de la terre", "masse terrestre"], "masse de la Terre", TERRE.0, TERRE.1, "kg"),
    c("R⊕", &["Rterre", "R_terre"], &["rayon de la terre", "rayon terrestre", "rayon moyen de la terre"], "rayon moyen de la Terre", 6.371_008_8e6, 0.0, "m"),
    c("Réq", &["Rterre_equateur", "R_equateur"], &["rayon equatorial de la terre", "rayon equatorial"], "rayon équatorial de la Terre (WGS 84)", 6.378_137e6, 0.0, "m"),
    c("Mlune", &["M_lune", "M☾"], &["masse de la lune", "masse lunaire"], "masse de la Lune", LUNE.0, LUNE.1, "kg"),
    c("Rlune", &["R_lune", "R☾"], &["rayon de la lune", "rayon lunaire"], "rayon moyen de la Lune", 1.737_4e6, 0.0, "m"),
    c("dlune", &["d_lune", "dterre_lune"], &["distance terre lune", "distance de la lune"], "distance moyenne Terre-Lune", 3.844e8, 0.0, "m"),
];

/// Source d'incertitude propre à la constante n° i.
fn source(i: usize) -> u64 {
    (1u64 << 62) + i as u64
}

pub fn trouver(nom: &str) -> Option<&'static Constante> {
    let t = nom.trim();
    if let Some(c) = CONSTANTES.iter().find(|c| c.sym == t || c.alias.contains(&t)) {
        return Some(c);
    }
    let n = super::normaliser_espaces(t);
    CONSTANTES.iter().find(|c| c.noms.contains(&n.as_str()))
        .or_else(|| CONSTANTES.iter().find(|c| super::normaliser_espaces(c.sym) == n || c.alias.iter().any(|a| super::normaliser_espaces(a) == n)))
}

/// Masses tirées de GM/G : leur incertitude est celle de G (en sens
/// inverse), si bien que G·M redevient GM, connu bien plus précisément.
const PAR_G: &[&str] = &["M☉", "M⊕", "Mlune"];

pub fn valeur(c: &Constante) -> Grandeur {
    let i = CONSTANTES.iter().position(|x| std::ptr::eq(x, c)).unwrap_or(0);
    let u = unite::lire(c.unite).unwrap_or_default();
    let mut g = Grandeur::new(c.valeur, u);
    if PAR_G.contains(&c.sym) {
        let ig = CONSTANTES.iter().position(|x| x.sym == "G").unwrap_or(0);
        g.inc = vec![(source(ig), -c.incertitude)];
    } else if c.incertitude > 0.0 {
        g.inc = vec![(source(i), c.incertitude)];
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toutes_les_unites_se_lisent() {
        for c in CONSTANTES {
            assert!(unite::lire(c.unite).is_ok(), "{} : {}", c.sym, c.unite);
            assert!(trouver(c.sym).is_some_and(|x| std::ptr::eq(x, c)), "{}", c.sym);
            for n in c.noms {
                assert!(trouver(n).is_some_and(|x| std::ptr::eq(x, c)), "{n}");
            }
        }
    }

    #[test]
    fn valeurs_derivees() {
        let r = trouver("R").unwrap();
        assert!((r.valeur - 8.314_462_618).abs() < 1e-9);
        let f = trouver("constante de Faraday").unwrap();
        assert!((f.valeur - 96_485.332_12).abs() < 1e-5);
        let vm = trouver("Vm").unwrap();
        assert!((vm.valeur - 22.413_969_54).abs() < 1e-8);
        let m = trouver("masse du Soleil").unwrap();
        assert!((m.valeur / 1.988_41e30 - 1.0).abs() < 1e-5);
        assert!(trouver("vitesse de la lumière").is_some());
        assert!(trouver("G").is_some_and(|c| c.valeur == G));
        assert!(trouver("g").is_some_and(|c| c.valeur == 9.806_65));
    }
}
