//! Dimensions physiques : exposants des sept grandeurs de base du SI
//! (longueur, masse, durée, intensité électrique, température, quantité de
//! matière, intensité lumineuse). `5 m/s` a la dimension L·T⁻¹.

use std::fmt;

/// Exposants de L, M, T, I, Θ, N, J (dans cet ordre).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Dim(pub [i8; 7]);

pub const L: usize = 0;
pub const M: usize = 1;
pub const T: usize = 2;
pub const I: usize = 3;
pub const THETA: usize = 4;
pub const N: usize = 5;
pub const J: usize = 6;

const SYMBOLES: [&str; 7] = ["L", "M", "T", "I", "Θ", "N", "J"];

impl Dim {
    pub const UN: Dim = Dim([0; 7]);

    pub const fn de(l: i8, m: i8, t: i8, i: i8, th: i8, n: i8, j: i8) -> Dim {
        Dim([l, m, t, i, th, n, j])
    }

    pub fn est_nulle(&self) -> bool {
        self.0 == [0; 7]
    }

    /// Dimension de a·b^k.
    pub fn plus(&self, autre: &Dim, k: i8) -> Dim {
        let mut d = self.0;
        for (x, y) in d.iter_mut().zip(autre.0) {
            *x = x.saturating_add(y.saturating_mul(k));
        }
        Dim(d)
    }

    pub fn fois(&self, k: i8) -> Dim {
        Dim(self.0.map(|x| x.saturating_mul(k)))
    }

    /// Dimension divisée par k, si elle reste entière (racine carrée de L² → L).
    pub fn divisee(&self, k: i8) -> Option<Dim> {
        if k == 0 || self.0.iter().any(|x| x % k != 0) {
            return None;
        }
        Some(Dim(self.0.map(|x| x / k)))
    }

    /// Nom courant de la grandeur (« vitesse », « force »…), s'il y en a un.
    pub fn nature(&self) -> Option<&'static str> {
        NATURES.iter().find(|(d, _)| d == self).map(|(_, n)| *n)
    }
}

impl fmt::Display for Dim {
    /// `L·T⁻²` ; « 1 » pour une grandeur sans dimension.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.est_nulle() {
            return write!(f, "1");
        }
        let parts: Vec<String> = (0..7)
            .filter(|&k| self.0[k] != 0)
            .map(|k| if self.0[k] == 1 { SYMBOLES[k].to_string() } else { format!("{}{}", SYMBOLES[k], super::unite::exposant(self.0[k])) })
            .collect();
        write!(f, "{}", parts.join("·"))
    }
}

/// Grandeur de base par son nom (`dimension("longueur")`) ou son symbole.
/// Nom d'une grandeur : « vitesse », « énergie », « travail »…
pub fn par_grandeur(nom: &str) -> Option<Dim> {
    let n = super::normaliser(nom);
    NATURES.iter().find(|(_, x)| super::normaliser(x) == n).map(|(d, _)| *d)
        .or_else(|| ALIAS.iter().find(|(x, _)| super::normaliser(x) == n).map(|(_, d)| *d))
}

/// Lettre d'une grandeur de base : L, M, T, I, Θ, N, J. Cinq d'entre elles
/// sont aussi des unités (litre, molaire, tesla, newton, joule) : les
/// unités passent avant (voir `api::dim_de_texte`).
pub fn par_symbole(nom: &str) -> Option<Dim> {
    let k = SYMBOLES.iter().position(|s| *s == nom.trim())?;
    let mut d = [0; 7];
    d[k] = 1;
    Some(Dim(d))
}

const fn d(l: i8, m: i8, t: i8, i: i8, th: i8, n: i8, j: i8) -> Dim {
    Dim::de(l, m, t, i, th, n, j)
}

/// Dimension → nom de la grandeur. Quand deux grandeurs partagent une
/// dimension (énergie et moment d'une force), la plus courante est nommée.
pub const NATURES: &[(Dim, &str)] = &[
    (d(1, 0, 0, 0, 0, 0, 0), "longueur"),
    (d(0, 1, 0, 0, 0, 0, 0), "masse"),
    (d(0, 0, 1, 0, 0, 0, 0), "durée"),
    (d(0, 0, 0, 1, 0, 0, 0), "intensité électrique"),
    (d(0, 0, 0, 0, 1, 0, 0), "température"),
    (d(0, 0, 0, 0, 0, 1, 0), "quantité de matière"),
    (d(0, 0, 0, 0, 0, 0, 1), "intensité lumineuse"),
    (d(2, 0, 0, 0, 0, 0, 0), "surface"),
    (d(3, 0, 0, 0, 0, 0, 0), "volume"),
    (d(1, 0, -1, 0, 0, 0, 0), "vitesse"),
    (d(1, 0, -2, 0, 0, 0, 0), "accélération"),
    (d(1, 0, -3, 0, 0, 0, 0), "à-coup"),
    (d(0, 0, -1, 0, 0, 0, 0), "fréquence"),
    (d(0, 0, -2, 0, 0, 0, 0), "accélération angulaire"),
    (d(1, 1, -2, 0, 0, 0, 0), "force"),
    (d(2, 1, -2, 0, 0, 0, 0), "énergie"),
    (d(2, 1, -3, 0, 0, 0, 0), "puissance"),
    (d(-1, 1, -2, 0, 0, 0, 0), "pression"),
    (d(1, 1, -1, 0, 0, 0, 0), "quantité de mouvement"),
    (d(2, 1, -1, 0, 0, 0, 0), "moment cinétique"),
    (d(2, 1, 0, 0, 0, 0, 0), "moment d'inertie"),
    (d(-3, 1, 0, 0, 0, 0, 0), "masse volumique"),
    (d(-2, 1, 0, 0, 0, 0, 0), "masse surfacique"),
    (d(-1, 1, 0, 0, 0, 0, 0), "masse linéique"),
    (d(3, -1, 0, 0, 0, 0, 0), "volume massique"),
    (d(0, 1, -1, 0, 0, 0, 0), "débit massique"),
    (d(3, 0, -1, 0, 0, 0, 0), "débit volumique"),
    (d(0, 1, -2, 0, 0, 0, 0), "raideur"),
    (d(-1, 1, -1, 0, 0, 0, 0), "viscosité dynamique"),
    (d(2, 0, -1, 0, 0, 0, 0), "viscosité cinématique"),
    (d(-1, 0, 0, 0, 0, 0, 0), "nombre d'onde"),
    (d(3, -1, -2, 0, 0, 0, 0), "constante de gravitation"),
    (d(2, 0, -2, 0, 0, 0, 0), "énergie massique"),
    (d(-1, 1, -3, 0, 0, 0, 0), "puissance volumique"),
    (d(0, 1, -3, 0, 0, 0, 0), "éclairement énergétique"),
    // Électricité, magnétisme
    (d(0, 0, 1, 1, 0, 0, 0), "charge électrique"),
    (d(2, 1, -3, -1, 0, 0, 0), "tension électrique"),
    (d(2, 1, -3, -2, 0, 0, 0), "résistance électrique"),
    (d(-2, -1, 3, 2, 0, 0, 0), "conductance électrique"),
    (d(-2, -1, 4, 2, 0, 0, 0), "capacité électrique"),
    (d(2, 1, -2, -2, 0, 0, 0), "inductance"),
    (d(0, 1, -2, -1, 0, 0, 0), "champ magnétique"),
    (d(2, 1, -2, -1, 0, 0, 0), "flux magnétique"),
    (d(1, 1, -3, -1, 0, 0, 0), "champ électrique"),
    (d(-1, 0, 0, 1, 0, 0, 0), "excitation magnétique"),
    (d(-2, 0, 0, 1, 0, 0, 0), "densité de courant"),
    (d(-3, 0, 1, 1, 0, 0, 0), "densité de charge"),
    (d(-2, 0, 1, 1, 0, 0, 0), "charge surfacique"),
    (d(3, 1, -3, -2, 0, 0, 0), "résistivité"),
    (d(-3, -1, 3, 2, 0, 0, 0), "conductivité électrique"),
    (d(-3, -1, 4, 2, 0, 0, 0), "permittivité"),
    (d(1, 1, -2, -2, 0, 0, 0), "perméabilité"),
    (d(2, 0, 0, 1, 0, 0, 0), "moment magnétique"),
    (d(0, -1, 1, 1, 0, 0, 0), "exposition aux rayonnements"),
    // Thermique, chimie
    (d(2, 1, -2, 0, -1, 0, 0), "capacité thermique"),
    (d(2, 0, -2, 0, -1, 0, 0), "capacité thermique massique"),
    (d(1, 1, -3, 0, -1, 0, 0), "conductivité thermique"),
    (d(0, 1, -3, 0, -1, 0, 0), "coefficient de transfert thermique"),
    (d(2, 1, -3, 0, -1, 0, 0), "conductance thermique"),
    (d(-2, -1, 3, 0, 1, 0, 0), "résistance thermique"),
    (d(0, 0, 0, 0, -1, 0, 0), "coefficient de dilatation"),
    (d(-3, 0, 0, 0, 0, 1, 0), "concentration molaire"),
    (d(0, -1, 0, 0, 0, 1, 0), "molalité"),
    (d(0, 1, 0, 0, 0, -1, 0), "masse molaire"),
    (d(3, 0, 0, 0, 0, -1, 0), "volume molaire"),
    (d(0, 0, -1, 0, 0, 1, 0), "activité catalytique"),
    (d(-3, 0, -1, 0, 0, 1, 0), "vitesse de réaction"),
    (d(0, 0, 0, 0, 0, -1, 0), "nombre par mole"),
    (d(2, 1, -2, 0, 0, -1, 0), "énergie molaire"),
    (d(2, 1, -2, 0, -1, -1, 0), "capacité thermique molaire"),
    (d(0, 0, 1, 1, 0, -1, 0), "charge molaire"),
    (d(2, 0, -1, 0, 0, 0, 0), "coefficient de diffusion"),
    (d(1, 0, 0, 0, 1, 0, 0), "constante de Wien"),
    (d(0, 1, -3, 0, -4, 0, 0), "constante de Stefan-Boltzmann"),
    // Photométrie, radioactivité
    (d(-2, 0, 0, 0, 0, 0, 1), "luminance"),
];

/// Autres noms reconnus par `dimension("…")`.
const ALIAS: &[(&str, Dim)] = &[
    ("temps", d(0, 0, 1, 0, 0, 0, 0)),
    ("duree", d(0, 0, 1, 0, 0, 0, 0)),
    ("distance", d(1, 0, 0, 0, 0, 0, 0)),
    ("aire", d(2, 0, 0, 0, 0, 0, 0)),
    ("travail", d(2, 1, -2, 0, 0, 0, 0)),
    ("chaleur", d(2, 1, -2, 0, 0, 0, 0)),
    ("moment de force", d(2, 1, -2, 0, 0, 0, 0)),
    ("couple", d(2, 1, -2, 0, 0, 0, 0)),
    ("poids", d(1, 1, -2, 0, 0, 0, 0)),
    ("contrainte", d(-1, 1, -2, 0, 0, 0, 0)),
    ("tension", d(2, 1, -3, -1, 0, 0, 0)),
    ("potentiel electrique", d(2, 1, -3, -1, 0, 0, 0)),
    ("resistance", d(2, 1, -3, -2, 0, 0, 0)),
    ("capacite", d(-2, -1, 4, 2, 0, 0, 0)),
    ("courant", d(0, 0, 0, 1, 0, 0, 0)),
    ("intensite", d(0, 0, 0, 1, 0, 0, 0)),
    ("charge", d(0, 0, 1, 1, 0, 0, 0)),
    ("concentration", d(-3, 0, 0, 0, 0, 1, 0)),
    ("concentration massique", d(-3, 1, 0, 0, 0, 0, 0)),
    ("entropie", d(2, 1, -2, 0, -1, 0, 0)),
    ("activite", d(0, 0, -1, 0, 0, 0, 0)),
    ("vitesse angulaire", d(0, 0, -1, 0, 0, 0, 0)),
    ("dose absorbee", d(2, 0, -2, 0, 0, 0, 0)),
    ("flux lumineux", d(0, 0, 0, 0, 0, 0, 1)),
    ("eclairement lumineux", d(-2, 0, 0, 0, 0, 0, 1)),
    ("eclairement", d(-2, 0, 0, 0, 0, 0, 1)),
    ("induction magnetique", d(0, 1, -2, -1, 0, 0, 0)),
    ("tension superficielle", d(0, 1, -2, 0, 0, 0, 0)),
    ("action", d(2, 1, -1, 0, 0, 0, 0)),
    ("sans dimension", Dim::UN),
    ("nombre", Dim::UN),
];
