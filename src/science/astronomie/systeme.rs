//! Positions apparentes : Soleil et planètes (VSOP87), Pluton (Meeus 37),
//! Lune (Meeus 47), orbites képlériennes (comètes, astéroïdes), étoiles et
//! objets de Messier ; magnitudes (Mallama et Hilton 2018), phases,
//! diamètres apparents, position vue d'un lieu.

use super::coord::{self, norm180, norm360};
use super::donnees::{self, Etoile, Messier, Vsop, LUNE_B, LUNE_LR, PLUTON};
use super::temps::{self, J2000};

pub const UA_KM: f64 = 149_597_870.7;
/// Vitesse de la lumière : jours par unité astronomique.
const TEMPS_LUMIERE: f64 = 0.005_775_518_3;
const EPS_J2000: f64 = 23.439_291_1;

fn sin(x: f64) -> f64 {
    x.to_radians().sin()
}

fn cos(x: f64) -> f64 {
    x.to_radians().cos()
}

fn tan(x: f64) -> f64 {
    x.to_radians().tan()
}

fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x).to_degrees()
}

fn asin(x: f64) -> f64 {
    x.clamp(-1.0, 1.0).asin().to_degrees()
}

// ─── Données physiques ────────────────────────────────────────────────────

pub struct Physique {
    pub nom: &'static str,
    pub sorte: &'static str,
    /// Rayons équatorial et moyen (km).
    pub rayon_eq: f64,
    pub rayon: f64,
    pub masse: f64,
    /// Masse volumique (g/cm³).
    pub densite: f64,
    /// Rotation sidérale (jours ; négative : rétrograde).
    pub rotation: f64,
    /// Révolution sidérale (années).
    pub revolution: f64,
    pub albedo: f64,
    /// Pesanteur à l'équateur (m/s²) et vitesse de libération (km/s).
    pub gravite: f64,
    pub liberation: f64,
    pub satellites: u32,
    pub anneaux: bool,
    /// Orbite moyenne J2000 : demi-grand axe (ua), excentricité, inclinaison (°).
    pub a: f64,
    pub e: f64,
    pub i: f64,
}

/// JPL (Planetary Physical Parameters ; éléments approchés de Standish,
/// table 1) ; satellites connus : NASA Planetary Fact Sheet, novembre 2026.
pub static PLANETES: [Physique; 9] = [
    Physique { nom: "Mercure", sorte: "planète", rayon_eq: 2440.53, rayon: 2439.4, masse: 0.330103e24, densite: 5.4289, rotation: 58.6462, revolution: 0.2408467, albedo: 0.106, gravite: 3.70, liberation: 4.25, satellites: 0, anneaux: false, a: 0.38709927, e: 0.20563593, i: 7.00497902 },
    Physique { nom: "Vénus", sorte: "planète", rayon_eq: 6051.8, rayon: 6051.8, masse: 4.86731e24, densite: 5.243, rotation: -243.018, revolution: 0.61519726, albedo: 0.65, gravite: 8.87, liberation: 10.36, satellites: 0, anneaux: false, a: 0.72333566, e: 0.00677672, i: 3.39467605 },
    Physique { nom: "Terre", sorte: "planète", rayon_eq: 6378.1366, rayon: 6371.0084, masse: 5.97217e24, densite: 5.5134, rotation: 0.99726968, revolution: 1.0000174, albedo: 0.367, gravite: 9.80, liberation: 11.19, satellites: 1, anneaux: false, a: 1.00000261, e: 0.01671123, i: 0.0 },
    Physique { nom: "Mars", sorte: "planète", rayon_eq: 3396.19, rayon: 3389.50, masse: 0.641691e24, densite: 3.9340, rotation: 1.02595676, revolution: 1.8808476, albedo: 0.150, gravite: 3.71, liberation: 5.03, satellites: 2, anneaux: false, a: 1.52371034, e: 0.09339410, i: 1.84969142 },
    Physique { nom: "Jupiter", sorte: "planète", rayon_eq: 71492.0, rayon: 69911.0, masse: 1898.125e24, densite: 1.3262, rotation: 0.41354, revolution: 11.862615, albedo: 0.52, gravite: 24.79, liberation: 60.20, satellites: 95, anneaux: true, a: 5.20288700, e: 0.04838624, i: 1.30439695 },
    Physique { nom: "Saturne", sorte: "planète", rayon_eq: 60268.0, rayon: 58232.0, masse: 568.317e24, densite: 0.6871, rotation: 0.44401, revolution: 29.447498, albedo: 0.47, gravite: 10.44, liberation: 36.09, satellites: 274, anneaux: true, a: 9.53667594, e: 0.05386179, i: 2.48599187 },
    Physique { nom: "Uranus", sorte: "planète", rayon_eq: 25559.0, rayon: 25362.0, masse: 86.8099e24, densite: 1.270, rotation: -0.71833, revolution: 84.016846, albedo: 0.51, gravite: 8.87, liberation: 21.38, satellites: 28, anneaux: true, a: 19.18916464, e: 0.04725744, i: 0.77263783 },
    Physique { nom: "Neptune", sorte: "planète", rayon_eq: 24764.0, rayon: 24622.0, masse: 102.4092e24, densite: 1.638, rotation: 0.67125, revolution: 164.79132, albedo: 0.41, gravite: 11.15, liberation: 23.56, satellites: 16, anneaux: true, a: 30.06992276, e: 0.00859048, i: 1.77004347 },
    Physique { nom: "Pluton", sorte: "planète naine", rayon_eq: 1188.3, rayon: 1188.3, masse: 1.30246e22, densite: 1.853, rotation: -6.3872, revolution: 247.92065, albedo: 0.3, gravite: 0.62, liberation: 1.21, satellites: 5, anneaux: false, a: 39.482, e: 0.2488, i: 17.14 },
];

pub static AUTRES: [Physique; 3] = [
    Physique { nom: "Soleil", sorte: "étoile", rayon_eq: 695_700.0, rayon: 695_700.0, masse: 1.988_416e30, densite: 1.408, rotation: 25.38, revolution: 0.0, albedo: 0.0, gravite: 274.0, liberation: 617.6, satellites: 8, anneaux: false, a: 0.0, e: 0.0, i: 0.0 },
    Physique { nom: "Lune", sorte: "satellite", rayon_eq: 1738.1, rayon: 1737.4, masse: 0.07346e24, densite: 3.344, rotation: 27.3217, revolution: 0.0748, albedo: 0.12, gravite: 1.62, liberation: 2.38, satellites: 0, anneaux: false, a: 0.002_569_55, e: 0.0549, i: 5.145 },
    Physique { nom: "Cérès", sorte: "planète naine", rayon_eq: 482.1, rayon: 469.7, masse: 938.416e18, densite: 2.162, rotation: 0.37809042, revolution: 4.61, albedo: 0.090, gravite: 0.27, liberation: 0.51, satellites: 0, anneaux: false, a: 2.77, e: 0.0785, i: 10.59 },
];

fn serie(p: usize) -> &'static Vsop {
    match p {
        0 => &donnees::VSOP_MERCURE,
        1 => &donnees::VSOP_VENUS,
        2 => &donnees::VSOP_TERRE,
        3 => &donnees::VSOP_MARS,
        4 => &donnees::VSOP_JUPITER,
        5 => &donnees::VSOP_SATURNE,
        6 => &donnees::VSOP_URANUS,
        _ => &donnees::VSOP_NEPTUNE,
    }
}

// ─── Corps et orbites ─────────────────────────────────────────────────────

/// Éléments d'une orbite héliocentrique (écliptique et équinoxe J2000).
#[derive(Clone, Debug, PartialEq)]
pub struct Elements {
    pub nom: String,
    /// Distance au périhélie (ua).
    pub q: f64,
    pub e: f64,
    pub i: f64,
    pub noeud: f64,
    pub perihelie: f64,
    /// Passage au périhélie (jour julien TT).
    pub t_peri: f64,
    /// Magnitudes : astéroïde (H, G) ou comète (M1, K1).
    pub h: Option<f64>,
    pub g: f64,
    pub m1: Option<f64>,
    pub k1: f64,
}

#[derive(Clone, Debug)]
pub enum Corps {
    Soleil,
    Lune,
    /// 0 Mercure … 7 Neptune, 8 Pluton.
    Planete(usize),
    Orbite(Box<Elements>),
    Etoile(&'static Etoile),
    Messier(&'static Messier),
    /// Coordonnées J2000 données (°).
    Fixe { nom: String, ra: f64, dec: f64 },
}

impl Corps {
    pub fn nom(&self) -> String {
        match self {
            Corps::Soleil => "Soleil".into(),
            Corps::Lune => "Lune".into(),
            Corps::Planete(p) => PLANETES[*p].nom.into(),
            Corps::Orbite(e) => e.nom.clone(),
            Corps::Etoile(e) => if e.nom.is_empty() { e.designation.to_string() } else { e.nom.to_string() },
            Corps::Messier(m) => if m.nom.is_empty() { format!("M{}", m.numero) } else { format!("M{} ({})", m.numero, m.nom) },
            Corps::Fixe { nom, .. } => nom.clone(),
        }
    }

    /// Rayon (km) des corps du système solaire.
    pub fn rayon(&self) -> Option<f64> {
        match self {
            Corps::Soleil => Some(695_700.0),
            Corps::Lune => Some(1737.4),
            Corps::Planete(p) => Some(PLANETES[*p].rayon_eq),
            _ => None,
        }
    }

    pub fn proche(&self) -> bool {
        matches!(self, Corps::Soleil | Corps::Lune | Corps::Planete(_) | Corps::Orbite(_))
    }
}

/// Position apparente géocentrique et éphéméride physique.
#[derive(Clone, Debug, Default)]
pub struct Eph {
    pub ra: f64,
    pub dec: f64,
    pub lambda: f64,
    pub beta: f64,
    /// Distance à la Terre (ua) ; infinie pour les objets lointains.
    pub distance: f64,
    /// Distance au Soleil (ua).
    pub r: Option<f64>,
    pub elongation: Option<f64>,
    pub angle_phase: Option<f64>,
    pub fraction: Option<f64>,
    pub magnitude: Option<f64>,
    /// Diamètre apparent (″).
    pub diametre: Option<f64>,
    /// Distance des étoiles (parsecs).
    pub parsecs: Option<f64>,
}

// ─── VSOP87, Pluton, Kepler ───────────────────────────────────────────────

/// (L, B, R) héliocentriques, écliptique et équinoxe de la date (°, ua).
pub fn vsop(s: &Vsop, jde: f64) -> (f64, f64, f64) {
    let tau = (jde - J2000) / 365_250.0;
    let mut v = [0.0f64; 3];
    for (k, var) in s.iter().enumerate() {
        let mut total = 0.0;
        let mut tp = 1.0;
        for puissance in var.iter() {
            let mut somme = 0.0;
            for t in puissance.iter() {
                somme += t[0] * (t[1] + t[2] * tau).cos();
            }
            total += somme * tp;
            tp *= tau;
        }
        v[k] = total;
    }
    (norm360(v[0].to_degrees()), v[1].to_degrees(), v[2])
}

/// Vecteur écliptique J2000 → (L, B, R) écliptiques de la date.
fn j2000_vers_date(x: f64, y: f64, z: f64, jde: f64) -> (f64, f64, f64) {
    let (ce, se) = (cos(EPS_J2000), sin(EPS_J2000));
    let eq = [x, y * ce - z * se, y * se + z * ce];
    let p = coord::precesser_vecteur(eq, J2000, jde);
    let eps = coord::obliquite_moyenne(jde);
    let (ce, se) = (cos(eps), sin(eps));
    let (xe, ye, ze) = (p[0], p[1] * ce + p[2] * se, -p[1] * se + p[2] * ce);
    let r = (xe * xe + ye * ye + ze * ze).sqrt();
    (norm360(atan2(ye, xe)), asin(ze / r), r)
}

/// Pluton (Meeus, ch. 37 ; valable de 1885 à 2099).
fn pluton(jde: f64) -> (f64, f64, f64) {
    let t = (jde - J2000) / 36_525.0;
    let j = 34.35 + 3034.9057 * t;
    let s = 50.08 + 1222.1138 * t;
    let p = 238.96 + 144.96 * t;
    let (mut l, mut b, mut r) = (0.0, 0.0, 0.0);
    for x in PLUTON.iter() {
        let a = x[0] * j + x[1] * s + x[2] * p;
        let (sa, ca) = (sin(a), cos(a));
        l += x[3] * sa + x[4] * ca;
        b += x[5] * sa + x[6] * ca;
        r += x[7] * sa + x[8] * ca;
    }
    let l = l + 238.958_116 + 144.96 * t;
    let b = b - 3.908_239;
    let r = r + 40.724_134_6;
    j2000_vers_date(r * cos(b) * cos(l), r * cos(b) * sin(l), r * sin(b), jde)
}

const K_GAUSS: f64 = 0.017_202_098_95;

/// Position héliocentrique (L, B, R de la date) sur une orbite képlérienne.
pub fn kepler(el: &Elements, jde: f64) -> (f64, f64, f64) {
    let dt = jde - el.t_peri;
    let e = el.e;
    let (nu, r) = if (e - 1.0).abs() < 1e-8 {
        let w = 3.0 * K_GAUSS / (2.0 * el.q.powi(3)).sqrt() * dt;
        let y = (w / 2.0 + (w * w / 4.0 + 1.0).sqrt()).cbrt();
        let s = y - 1.0 / y;
        (2.0 * s.atan(), el.q * (1.0 + s * s))
    } else if e < 1.0 {
        let a = el.q / (1.0 - e);
        let m = (K_GAUSS / a.powf(1.5) * dt).rem_euclid(std::f64::consts::TAU);
        let mut ee = if e > 0.8 { std::f64::consts::PI } else { m };
        for _ in 0..100 {
            let d = (ee - e * ee.sin() - m) / (1.0 - e * ee.cos());
            ee -= d;
            if d.abs() < 1e-14 {
                break;
            }
        }
        let nu = 2.0 * (((1.0 + e) / (1.0 - e)).sqrt() * (ee / 2.0).tan()).atan();
        (nu, a * (1.0 - e * ee.cos()))
    } else {
        let a = el.q / (e - 1.0);
        let m = K_GAUSS / a.powf(1.5) * dt;
        let mut h = (2.0 * m.abs() / e + 1.8).ln().copysign(m);
        for _ in 0..100 {
            let d = (e * h.sinh() - h - m) / (e * h.cosh() - 1.0);
            h -= d;
            if d.abs() < 1e-14 {
                break;
            }
        }
        let nu = 2.0 * (((e + 1.0) / (e - 1.0)).sqrt() * (h / 2.0).tanh()).atan();
        (nu, a * (e * h.cosh() - 1.0))
    };
    let u = el.perihelie + nu.to_degrees();
    let (co, so) = (cos(el.noeud), sin(el.noeud));
    let (cu, su) = (cos(u), sin(u));
    let ci = cos(el.i);
    let x = r * (co * cu - so * su * ci);
    let y = r * (so * cu + co * su * ci);
    let z = r * su * sin(el.i);
    j2000_vers_date(x, y, z, jde)
}

/// Héliocentrique de la date d'une planète, de Pluton ou d'une orbite.
fn helio(c: &Corps, jde: f64) -> (f64, f64, f64) {
    match c {
        Corps::Planete(8) => pluton(jde),
        Corps::Planete(p) => vsop(serie(*p), jde),
        Corps::Orbite(el) => kepler(el, jde),
        _ => (0.0, 0.0, 0.0),
    }
}

/// Passage du repère dynamique de VSOP87 au FK5 (Meeus 32.3).
fn fk5(l: f64, b: f64, jde: f64) -> (f64, f64) {
    let t = (jde - J2000) / 36_525.0;
    let lp = l - 1.397 * t - 0.000_31 * t * t;
    let dl = (-0.090_33 + 0.039_16 * (cos(lp) + sin(lp)) * tan(b)) / 3600.0;
    let db = 0.039_16 * (cos(lp) - sin(lp)) / 3600.0;
    (l + dl, b + db)
}

/// Aberration annuelle en écliptiques (Meeus 23.2) ; `soleil` : longitude
/// vraie du Soleil.
fn aberration(l: f64, b: f64, jde: f64, soleil: f64) -> (f64, f64) {
    let t = (jde - J2000) / 36_525.0;
    let k = 20.495_52 / 3600.0;
    let e = 0.016_708_634 - 0.000_042_037 * t - 0.000_000_126_7 * t * t;
    let pi = 102.937_35 + 1.719_46 * t + 0.000_46 * t * t;
    let dl = (-k * cos(soleil - l) + e * k * cos(pi - l)) / cos(b);
    let db = -k * sin(b) * (sin(soleil - l) - e * sin(pi - l));
    (dl, db)
}

/// Longitude vraie (géométrique, FK5) du Soleil et distance Terre-Soleil.
pub fn soleil_vrai(jde: f64) -> (f64, f64, f64) {
    let (l0, b0, r0) = vsop(serie(2), jde);
    let (l, b) = fk5(norm360(l0 + 180.0), -b0, jde);
    (norm360(l), b, r0)
}

fn equatoriales(e: &mut Eph, jde: f64) {
    let eps = coord::obliquite_vraie(jde);
    let (ra, dec) = coord::ecl_vers_eq(e.lambda, e.beta, eps);
    e.ra = ra;
    e.dec = dec;
}

pub fn soleil(jde: f64) -> Eph {
    let (l, b, r) = soleil_vrai(jde);
    let (dpsi, _) = coord::nutation(jde);
    let mut e = Eph {
        lambda: norm360(l + dpsi - 20.4898 / 3600.0 / r),
        beta: b,
        distance: r,
        r: Some(0.0),
        magnitude: Some(-26.74 + 5.0 * r.log10()),
        diametre: Some(2.0 * 959.63 / r),
        ..Default::default()
    };
    equatoriales(&mut e, jde);
    e
}

/// Position géométrique géocentrique (avec le temps de lumière), FK5 :
/// (λ, β, Δ, r, (L, B, R) héliocentriques).
fn geocentrique(c: &Corps, jde: f64) -> (f64, f64, f64, f64) {
    let (l0, b0, r0) = vsop(serie(2), jde);
    let (x0, y0, z0) = (r0 * cos(b0) * cos(l0), r0 * cos(b0) * sin(l0), r0 * sin(b0));
    let mut tau = 0.0;
    let mut res = (0.0, 0.0, 0.0, 0.0);
    for _ in 0..4 {
        let (l, b, r) = helio(c, jde - tau);
        let x = r * cos(b) * cos(l) - x0;
        let y = r * cos(b) * sin(l) - y0;
        let z = r * sin(b) - z0;
        let d = (x * x + y * y + z * z).sqrt();
        res = (norm360(atan2(y, x)), asin(z / d), d, r);
        tau = TEMPS_LUMIERE * d;
    }
    let (l, b) = fk5(res.0, res.1, jde);
    (norm360(l), b, res.2, res.3)
}

/// Pôles (J2000) pour la géométrie des anneaux et des sous-latitudes.
fn sous_latitude(pole_ra: f64, pole_dec: f64, lambda_vers_corps: f64, beta_vers_corps: f64) -> f64 {
    let (pl, pb) = coord::eq_vers_ecl(pole_ra, pole_dec, EPS_J2000);
    // Latitude de l'observateur vue du corps : direction opposée.
    let (l, b) = (lambda_vers_corps + 180.0, -beta_vers_corps);
    let v = [cos(b) * cos(l), cos(b) * sin(l), sin(b)];
    let p = [cos(pb) * cos(pl), cos(pb) * sin(pl), sin(pb)];
    asin(v[0] * p[0] + v[1] * p[1] + v[2] * p[2])
}

// Coefficients et cas particuliers repris de magnitudelib.py de Skyfield
// (https://github.com/skyfielders/python-skyfield) :
//
// Copyright © 2013–2018 Brandon Rhodes and available under the MIT license:
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

/// Magnitude apparente des planètes (Mallama et Hilton 2018).
#[allow(clippy::too_many_arguments)]
fn magnitude_planete(p: usize, r: f64, d: f64, i: f64, jde: f64, lambda: f64, beta: f64, l_h: f64, b_h: f64) -> f64 {
    let dm = 5.0 * (r * d).log10();
    match p {
        0 => -0.613 + dm + 6.3280e-02 * i - 1.6336e-03 * i.powi(2) + 3.3644e-05 * i.powi(3) - 3.4265e-07 * i.powi(4)
            + 1.6893e-09 * i.powi(5) - 3.0334e-12 * i.powi(6),
        1 => {
            if i < 163.7 {
                -4.384 + dm - 1.044e-03 * i + 3.687e-04 * i * i - 2.814e-06 * i.powi(3) + 8.938e-09 * i.powi(4)
            } else {
                236.05828 + dm - 2.81914 * i + 8.39034e-03 * i * i
            }
        }
        3 => {
            if i <= 50.0 { -1.601 + dm + 2.267e-02 * i - 1.302e-04 * i * i } else { -0.367 + dm - 0.02573 * i + 0.0003445 * i * i }
        }
        4 => {
            if i <= 12.0 {
                -9.395 + dm + (6.16e-04 * i - 3.7e-04) * i
            } else {
                let x = i / 180.0;
                -9.428 + dm - 2.5 * (((((-1.876 * x + 2.809) * x - 0.062) * x - 0.363) * x - 1.507) * x + 1.0).log10()
            }
        }
        5 => {
            let t = (jde - J2000) / 36_525.0;
            let (pra, pdec) = (40.589 - 0.036 * t, 83.537 - 0.004 * t);
            let terre = sous_latitude(pra, pdec, lambda, beta);
            let soleil = sous_latitude(pra, pdec, l_h, b_h);
            let prod = terre * soleil;
            let b = if prod > 0.0 { prod.sqrt() } else { 0.0 };
            if i <= 6.5 && b <= 27.0 {
                -8.914 + dm - 1.825 * sin(b) + 0.026 * i - 0.378 * sin(b) * (-2.25 * i).exp()
            } else {
                -8.94 + dm + 2.446e-4 * i + 2.672e-4 * i * i - 1.506e-6 * i.powi(3) + 4.767e-9 * i.powi(4)
            }
        }
        6 => {
            let terre = sous_latitude(257.311, -15.175, lambda, beta);
            let soleil = sous_latitude(257.311, -15.175, l_h, b_h);
            let phi = (terre.abs() + soleil.abs()) / 2.0;
            -7.110 + dm - 0.00084 * phi + if i > 3.1 { (1.045e-4 * i + 6.587e-3) * i } else { 0.0 }
        }
        7 => {
            let an = temps::annee_decimale(jde);
            let base = (-6.89 - 0.0054 * (an - 1980.0)).clamp(-7.00, -6.89);
            base + dm + if i > 1.9 && an >= 2000.0 { 7.944e-3 * i + 9.617e-5 * i * i } else { 0.0 }
        }
        _ => -1.0 + dm,
    }
}

/// Planète, Pluton ou petit corps : position apparente.
pub fn planete(c: &Corps, jde: f64) -> Eph {
    let (lg, bg, d, r) = geocentrique(c, jde);
    let (ls, _, r0) = soleil_vrai(jde);
    let (dpsi, _) = coord::nutation(jde);
    let (dl, db) = aberration(lg, bg, jde, ls);
    let mut e = Eph { lambda: norm360(lg + dpsi + dl), beta: bg + db, distance: d, r: Some(r), ..Default::default() };
    equatoriales(&mut e, jde);
    let i = ((r * r + d * d - r0 * r0) / (2.0 * r * d)).clamp(-1.0, 1.0).acos().to_degrees();
    let s = soleil(jde);
    e.angle_phase = Some(i);
    e.elongation = Some(coord::separation(s.ra, s.dec, e.ra, e.dec));
    e.fraction = Some((1.0 + cos(i)) / 2.0);
    match c {
        Corps::Planete(p) => {
            let (lh, bh, _) = helio(c, jde - TEMPS_LUMIERE * d);
            e.magnitude = Some(magnitude_planete(*p, r, d, i, jde, lg, bg, lh, bh));
            e.diametre = Some(2.0 * (PLANETES[*p].rayon_eq / (d * UA_KM)).atan().to_degrees() * 3600.0);
        }
        Corps::Orbite(el) => {
            if let Some(h) = el.h {
                let t = (i / 2.0).to_radians().tan();
                let phi1 = (-3.33 * t.powf(0.63)).exp();
                let phi2 = (-1.87 * t.powf(1.22)).exp();
                e.magnitude = Some(h + 5.0 * (r * d).log10() - 2.5 * ((1.0 - el.g) * phi1 + el.g * phi2).log10());
            } else if let Some(m1) = el.m1 {
                e.magnitude = Some(m1 + 5.0 * d.log10() + el.k1 * r.log10());
            }
        }
        _ => {}
    }
    e
}

/// Lune (Meeus, ch. 47) : λ, β apparentes, distance en ua.
pub fn lune(jde: f64) -> Eph {
    let (l, b, dkm) = lune_geometrique(jde);
    let (dpsi, _) = coord::nutation(jde);
    let mut e = Eph { lambda: norm360(l + dpsi), beta: b, distance: dkm / UA_KM, ..Default::default() };
    equatoriales(&mut e, jde);
    let s = soleil(jde);
    let psi = coord::separation(s.ra, s.dec, e.ra, e.dec);
    let r_km = s.distance * UA_KM;
    let i = atan2(r_km * sin(psi), dkm - r_km * cos(psi));
    e.elongation = Some(psi);
    e.angle_phase = Some(i);
    e.fraction = Some((1.0 + cos(i)) / 2.0);
    e.magnitude = Some(-12.73 + 0.026 * i.abs() + 4e-9 * i.powi(4) + 5.0 * (dkm / 384_400.0 * s.distance).log10());
    e.diametre = Some(2.0 * asin(1737.4 / dkm) * 3600.0);
    e.r = Some(s.distance);
    e
}

/// Lune géométrique : longitude et latitude (°, équinoxe moyen de la
/// date), distance (km).
pub fn lune_geometrique(jde: f64) -> (f64, f64, f64) {
    let t = (jde - J2000) / 36_525.0;
    let poly = |c: [f64; 5]| c[0] + t * (c[1] + t * (c[2] + t * (c[3] + t * c[4])));
    let lp = poly([218.316_447_7, 481_267.881_234_21, -0.001_578_6, 1.0 / 538_841.0, -1.0 / 65_194_000.0]);
    let d = poly([297.850_192_1, 445_267.111_403_4, -0.001_881_9, 1.0 / 545_868.0, -1.0 / 113_065_000.0]);
    let m = poly([357.529_109_2, 35_999.050_290_9, -0.000_153_5, 1.0 / 24_490_000.0, 0.0]);
    let mp = poly([134.963_396_4, 477_198.867_505_5, 0.008_741_4, 1.0 / 69_699.0, -1.0 / 14_712_000.0]);
    let f = poly([93.272_095, 483_202.017_523_3, -0.003_653_9, -1.0 / 3_526_000.0, 1.0 / 863_310_000.0]);
    let a1 = 119.75 + 131.849 * t;
    let a2 = 53.09 + 479_264.29 * t;
    let a3 = 313.45 + 481_266.484 * t;
    let e = 1.0 - 0.002_516 * t - 0.000_007_4 * t * t;
    let fac = |m: i32| match m.abs() {
        1 => e,
        2 => e * e,
        _ => 1.0,
    };
    let mut sl = 3958.0 * sin(a1) + 1962.0 * sin(lp - f) + 318.0 * sin(a2);
    let mut sr = 0.0;
    let mut sb = -2235.0 * sin(lp) + 382.0 * sin(a3) + 175.0 * sin(a1 - f) + 175.0 * sin(a1 + f) + 127.0 * sin(lp - mp)
        - 115.0 * sin(lp + mp);
    for x in LUNE_LR.iter() {
        let arg = d * x[0] as f64 + m * x[1] as f64 + mp * x[2] as f64 + f * x[3] as f64;
        let k = fac(x[1]);
        sl += x[4] as f64 * sin(arg) * k;
        sr += x[5] as f64 * cos(arg) * k;
    }
    for x in LUNE_B.iter() {
        let arg = d * x[0] as f64 + m * x[1] as f64 + mp * x[2] as f64 + f * x[3] as f64;
        sb += x[4] as f64 * sin(arg) * fac(x[1]);
    }
    (norm360(lp + sl * 1e-6), sb * 1e-6, 385_000.56 + sr * 1e-3)
}

/// Étoile ou objet fixe : mouvement propre, précession, nutation,
/// aberration.
pub fn fixe(ra0: f64, dec0: f64, pm_ad: f64, pm_dec: f64, jde: f64) -> Eph {
    let ans = (jde - J2000) / 365.25;
    let dec_pm = dec0 + pm_dec * ans / 3600.0;
    let ra_pm = ra0 + pm_ad * ans / 3600.0 / cos(dec0).max(1e-9);
    let (ra, dec) = coord::precesser(ra_pm, dec_pm, J2000, jde);
    let (ls, _, _) = soleil_vrai(jde);
    let (ra, dec) = coord::apparente_etoile(ra, dec, jde, ls);
    let eps = coord::obliquite_vraie(jde);
    let (l, b) = coord::eq_vers_ecl(ra, dec, eps);
    Eph { ra, dec, lambda: l, beta: b, distance: f64::INFINITY, ..Default::default() }
}

/// Position apparente géocentrique d'un corps à l'instant TT `jde`.
pub fn position(c: &Corps, jde: f64) -> Eph {
    match c {
        Corps::Soleil => soleil(jde),
        Corps::Lune => lune(jde),
        Corps::Planete(_) | Corps::Orbite(_) => planete(c, jde),
        Corps::Etoile(e) => {
            let mut p = fixe(e.ad, e.dec, e.pm_ad as f64, e.pm_dec as f64, jde);
            p.magnitude = Some(e.mag as f64);
            if e.parallaxe.is_finite() && e.parallaxe > 0.0 {
                p.parsecs = Some(1.0 / e.parallaxe as f64);
            }
            p
        }
        Corps::Messier(m) => {
            let mut p = fixe(m.ad, m.dec, 0.0, 0.0, jde);
            p.magnitude = if m.mag.is_finite() { Some(m.mag as f64) } else { None };
            p
        }
        Corps::Fixe { ra, dec, .. } => fixe(*ra, *dec, 0.0, 0.0, jde),
    }
}

// ─── Vu d'un lieu ─────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Lieu {
    pub nom: String,
    pub lat: f64,
    /// Longitude, positive à l'est.
    pub lon: f64,
    pub altitude: f64,
    pub zone: temps::Zone,
}

#[derive(Clone, Copy, Debug)]
pub struct Horizontales {
    pub ra: f64,
    pub dec: f64,
    pub azimut: f64,
    /// Hauteur géométrique (sans réfraction).
    pub hauteur: f64,
    pub angle_horaire: f64,
    /// Distance au lieu (ua).
    pub distance: f64,
}

/// Position topocentrique (parallaxe, Meeus ch. 40) et horizontales.
pub fn vu_de(e: &Eph, jd_ut: f64, lieu: &Lieu) -> Horizontales {
    let tsl = temps::sideral_apparent(jd_ut) + lieu.lon;
    let (mut ra, mut dec, mut dist) = (e.ra, e.dec, e.distance);
    if e.distance.is_finite() {
        let u = (0.996_647_19 * tan(lieu.lat)).atan().to_degrees();
        let rs = 0.996_647_19 * sin(u) + lieu.altitude / 6_378_140.0 * sin(lieu.lat);
        let rc = cos(u) + lieu.altitude / 6_378_140.0 * cos(lieu.lat);
        let sp = sin(8.794 / 3600.0) / e.distance;
        let h = tsl - e.ra;
        let dra = atan2(-rc * sp * sin(h), cos(e.dec) - rc * sp * cos(h));
        dec = atan2((sin(e.dec) - rs * sp) * cos(dra), cos(e.dec) - rc * sp * cos(h));
        ra = norm360(e.ra + dra);
        // Distance topocentrique
        let geo = [cos(e.dec) * cos(h), cos(e.dec) * sin(h), sin(e.dec)];
        let obs = [rc * 6378.14 / UA_KM, 0.0, rs * 6378.14 / UA_KM];
        let v = [geo[0] * e.distance - obs[0], geo[1] * e.distance - obs[1], geo[2] * e.distance - obs[2]];
        dist = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    }
    let h = norm180(tsl - ra);
    let (az, haut) = coord::eq_vers_hor(h, dec, lieu.lat);
    Horizontales { ra, dec, azimut: az, hauteur: haut, angle_horaire: h, distance: dist }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::science::astronomie::coord::{dms, hms};

    #[test]
    fn soleil_meeus_25b() {
        // 1992 octobre 13, 0 h TD : α = 13h13m30.749s, δ = −7°47′01.74″
        let s = soleil(2_448_908.5);
        assert!((s.ra - (13.0 + 13.0 / 60.0 + 30.749 / 3600.0) * 15.0).abs() * 3600.0 < 0.5, "{}", hms(s.ra, 3));
        assert!((s.dec + 7.0 + 47.0 / 60.0 + 1.74 / 3600.0).abs() * 3600.0 < 0.5, "{}", dms(s.dec, 2, true));
        assert!((s.distance - 0.997_607_75).abs() < 1e-6);
    }

    #[test]
    fn venus_meeus_33a() {
        // 1992 décembre 20, 0 h TD : α = 21h04m41.454s, δ = −18°53′16.84″
        let v = planete(&Corps::Planete(1), 2_448_976.5);
        assert!((v.ra - (21.0 + 4.0 / 60.0 + 41.454 / 3600.0) * 15.0).abs() * 3600.0 < 1.0, "{}", hms(v.ra, 3));
        assert!((v.dec + 18.0 + 53.0 / 60.0 + 16.84 / 3600.0).abs() * 3600.0 < 1.0, "{}", dms(v.dec, 2, true));
        assert!((v.distance - 0.910_95).abs() < 2e-5, "{}", v.distance);
    }

    #[test]
    fn lune_meeus_47a() {
        // 1992 avril 12, 0 h TD
        let (l, b, d) = lune_geometrique(2_448_724.5);
        assert!((l - 133.162_655).abs() < 1e-5, "{l}");
        assert!((b + 3.229_126).abs() < 1e-5, "{b}");
        assert!((d - 368_409.7).abs() < 0.1, "{d}");
        let e = lune(2_448_724.5);
        assert!((e.ra - 134.688_470).abs() < 2e-4, "{}", e.ra);
        assert!((e.dec - 13.768_368).abs() < 2e-4, "{}", e.dec);
    }

    #[test]
    fn pluton_meeus_37a() {
        // 1992 octobre 13, 0 h TD : α J2000 = 15h31m43.8s, δ = −4°27′29″ (astrométrique)
        let (l, b, r) = pluton(2_448_908.5);
        assert!((r - 29.711_111).abs() < 1e-4, "{r}");
        let _ = (l, b);
    }

    /// Meeus, ex. 23.a : place apparente de θ Persée le 13,19 nov. 2028 TD
    /// (mouvement propre, précession, nutation, aberration).
    #[test]
    fn etoile_meeus_23a() {
        let ra0 = (2.0 + 44.0 / 60.0 + 11.986 / 3600.0) * 15.0;
        let dec0: f64 = 49.0 + 13.0 / 60.0 + 42.48 / 3600.0;
        let pm_ra = 0.034_25 * 15.0 * dec0.to_radians().cos();
        let p = fixe(ra0, dec0, pm_ra, -0.0895, 2_462_088.69);
        let ra = (2.0 + 46.0 / 60.0 + 14.390 / 3600.0) * 15.0;
        let dec = 49.0 + 21.0 / 60.0 + 7.45 / 3600.0;
        let ecart = coord::separation(p.ra, p.dec, ra, dec) * 3600.0;
        assert!(ecart < 0.5, "écart {ecart}″");
    }

    #[test]
    fn kepler_meeus_33b() {
        // Comète d'Encke, 1990 octobre 6.0 TD : α = 10h34m14.2s, δ = +19°09′31″ (J2000)
        let el = Elements {
            nom: "Encke".into(), q: 2.2091404 * (1.0 - 0.8502196), e: 0.8502196, i: 11.94524, noeud: 334.75006,
            perihelie: 186.23352, t_peri: 2_448_192.5 + 0.54502, h: None, g: 0.15, m1: None, k1: 0.0,
        };
        let p = planete(&Corps::Orbite(Box::new(el)), 2_448_170.5);
        // Position apparente de la date (équinoxe 1990.8) : précéder de J2000 ≈ −0.28′ en AD
        let (ra2000, dec2000) = coord::precesser(p.ra, p.dec, 2_448_170.5, J2000);
        assert!((ra2000 - (10.0 + 34.0 / 60.0 + 14.2 / 3600.0) * 15.0).abs() * 3600.0 < 30.0, "{}", hms(ra2000, 1));
        assert!((dec2000 - (19.0 + 9.0 / 60.0 + 31.0 / 3600.0)).abs() * 3600.0 < 30.0, "{}", dms(dec2000, 0, true));
    }

    #[test]
    fn magnitudes_plausibles() {
        let jde = 2_461_041.5; // 2026-01-01
        let v = planete(&Corps::Planete(1), jde).magnitude.unwrap();
        assert!((-4.9..-3.5).contains(&v), "{v}");
        let j = planete(&Corps::Planete(4), jde).magnitude.unwrap();
        assert!((-2.9..-1.6).contains(&j), "{j}");
        let s = planete(&Corps::Planete(5), jde).magnitude.unwrap();
        assert!((-0.6..1.6).contains(&s), "{s}");
    }
}

#[cfg(test)]
mod horizons {
    use super::*;

    /// JPL Horizons (DE441), 2026 décembre 18, 0 h UT : AD et déc.
    /// apparentes (°), magnitude, distance (ua), élongation (°).
    #[test]
    fn comparaison_jpl() {
        let jd = temps::jour_julien(2026, 12, 18.0);
        let jde = temps::jde(jd);
        let jpl: [(Corps, f64, f64, f64, f64, f64); 10] = [
            (Corps::Soleil, 265.710_123_518, -23.378_910_103, -26.777, 0.984_047_648_323_64, f64::NAN),
            (Corps::Lune, 3.271_814_431, 5.214_605_860, -10.475, 0.002_577_333_277_49, 98.9954),
            (Corps::Planete(0), 256.771_826_194, -23.340_805_188, -0.778, 1.413_167_540_556_83, 8.2044),
            (Corps::Planete(1), 218.917_567_164, -12.086_667_016, -4.719, 0.547_851_415_832_51, 45.7660),
            (Corps::Planete(3), 160.044_470_197, 11.446_167_579, 0.176, 1.029_710_109_915_63, 108.7640),
            (Corps::Planete(4), 149.503_581_043, 13.336_805_248, -2.312, 4.783_381_779_264_13, 119.0750),
            (Corps::Planete(5), 8.317_662_952, 0.852_017_118, 0.682, 9.158_786_962_982_67, 101.9015),
            (Corps::Planete(6), 60.755_164_624, 20.573_123_024, 5.608, 18.519_380_883_069_2, 156.7181),
            (Corps::Planete(7), 2.038_192_077, -0.628_395_481, 7.745, 29.764_985_911_043_1, 95.5557),
            (Corps::Planete(8), 307.370_004_932, -23.393_993_738, 14.609, 36.433_538_629_604_2, 38.0987),
        ];
        for (c, ra, dec, mag, dist, elong) in jpl.iter() {
            let e = position(c, jde);
            let ecart = coord::separation(e.ra, e.dec, *ra, *dec) * 3600.0;
            assert!(ecart < 2.0, "{} : écart {ecart}″", c.nom());
            assert!((e.magnitude.unwrap() - mag).abs() < 0.1, "{} : magnitude {:?}", c.nom(), e.magnitude);
            // VSOP87 (ajustée sur DE200) : Neptune à 10 000 km près.
            let tol = if matches!(c, Corps::Lune) { 1e-6 } else { 4e-6 * dist };
            assert!((e.distance - dist).abs() < tol, "{} : distance {}", c.nom(), e.distance);
            if elong.is_finite() {
                assert!((e.elongation.unwrap() - elong).abs() < 0.002, "{} : élongation {:?}", c.nom(), e.elongation);
            }
        }
    }
}
