//! Événements : lever, passage au méridien et coucher, crépuscules,
//! saisons, phases de la Lune, éclipses, almanach (instants en UT).

use super::coord::{self, norm180, norm360};
use super::systeme::{self, Corps, Eph, Lieu, UA_KM};
use super::temps;

fn sin(x: f64) -> f64 {
    x.to_radians().sin()
}

fn cos(x: f64) -> f64 {
    x.to_radians().cos()
}

/// Position géocentrique à un instant UT.
pub fn eph_ut(c: &Corps, jd_ut: f64) -> Eph {
    systeme::position(c, temps::jde(jd_ut))
}

/// Recherche d'un zéro par dichotomie (f change de signe sur [a, b]).
fn zero(f: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64, mut fa: f64) -> f64 {
    for _ in 0..40 {
        let m = (a + b) / 2.0;
        let fm = f(m);
        if (fm < 0.0) == (fa < 0.0) {
            a = m;
            fa = fm;
        } else {
            b = m;
        }
        if b - a < 1e-7 {
            break;
        }
    }
    (a + b) / 2.0
}

/// Minimum par la section d'or sur [a, b].
fn minimum(f: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    while b - a > 1e-7 {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    let x = (a + b) / 2.0;
    (x, f(x))
}

// ─── Lever et coucher ─────────────────────────────────────────────────────

/// Hauteur (géométrique, centre) qui marque le lever : réfraction
/// standard de 34′ et demi-diamètre pour le Soleil et la Lune.
pub fn hauteur_horizon(c: &Corps, e: &Eph, distance_topo: f64) -> f64 {
    let refr = -34.0 / 60.0;
    match c {
        Corps::Soleil => refr - 16.0 / 60.0,
        Corps::Lune => refr - (1737.4 / (distance_topo * UA_KM)).asin().to_degrees(),
        _ => {
            let _ = e;
            refr
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ephemeride {
    pub lever: Option<f64>,
    pub passage: Option<f64>,
    pub coucher: Option<f64>,
    pub hauteur_passage: Option<f64>,
    pub azimut_lever: Option<f64>,
    pub azimut_coucher: Option<f64>,
    /// Toujours au-dessus (Some(true)) ou au-dessous (Some(false)) de
    /// l'horizon ce jour-là.
    pub permanent: Option<bool>,
}

/// Lever, passage au méridien et coucher pendant le jour local qui commence
/// à `debut` (UT) ; `seuil` remplace la hauteur du lever (crépuscules).
pub fn ephemeride(c: &Corps, debut: f64, lieu: &Lieu, seuil: Option<f64>) -> Ephemeride {
    let duree = 1.0;
    let n = 72;
    let f = |t: f64| {
        let e = eph_ut(c, t);
        let h = systeme::vu_de(&e, t, lieu);
        let s = seuil.unwrap_or_else(|| hauteur_horizon(c, &e, h.distance));
        (h.hauteur - s, h.angle_horaire, h.azimut, h.hauteur)
    };
    let mut res = Ephemeride::default();
    let mut prec = f(debut);
    let mut tous_dessus = prec.0 > 0.0;
    let mut tous_dessous = prec.0 <= 0.0;
    for k in 1..=n {
        let t = debut + duree * k as f64 / n as f64;
        let cour = f(t);
        if cour.0 > 0.0 {
            tous_dessous = false;
        } else {
            tous_dessus = false;
        }
        let t0 = t - duree / n as f64;
        if (prec.0 > 0.0) != (cour.0 > 0.0) {
            let mut g = |x: f64| f(x).0;
            let z = zero(&mut g, t0, t, prec.0);
            if cour.0 > 0.0 {
                if res.lever.is_none() {
                    res.lever = Some(z);
                    res.azimut_lever = Some(f(z).2);
                }
            } else if res.coucher.is_none() {
                res.coucher = Some(z);
                res.azimut_coucher = Some(f(z).2);
            }
        }
        if prec.1 < 0.0 && cour.1 >= 0.0 && cour.1 - prec.1 < 90.0 && res.passage.is_none() {
            let mut g = |x: f64| f(x).1;
            let z = zero(&mut g, t0, t, prec.1);
            res.passage = Some(z);
            res.hauteur_passage = Some(f(z).3);
        }
        prec = cour;
    }
    if seuil.is_none() || res.lever.is_none() && res.coucher.is_none() {
        if tous_dessus {
            res.permanent = Some(true);
        } else if tous_dessous {
            res.permanent = Some(false);
        }
    }
    res
}

// ─── Saisons ──────────────────────────────────────────────────────────────

/// Équinoxes et solstices de l'année : instants TT (k = 0 mars, 1 juin,
/// 2 septembre, 3 décembre), affinés sur la longitude apparente du Soleil.
pub fn saison(annee: i64, k: usize) -> f64 {
    const C: [[f64; 5]; 4] = [
        [2_451_623.809_84, 365_242.374_04, 0.051_69, -0.004_11, -0.000_57],
        [2_451_716.567_67, 365_241.626_03, 0.003_25, 0.008_88, -0.000_30],
        [2_451_810.217_15, 365_242.017_67, -0.115_75, 0.003_37, 0.000_78],
        [2_451_900.059_52, 365_242.740_49, -0.062_23, -0.008_23, 0.000_32],
    ];
    let y = (annee as f64 - 2000.0) / 1000.0;
    let c = C[k];
    let mut jde = c[0] + y * (c[1] + y * (c[2] + y * (c[3] + y * c[4])));
    let cible = 90.0 * k as f64;
    for _ in 0..20 {
        let l = systeme::soleil(jde).lambda;
        let d = 58.0 * sin(cible - l);
        jde += d;
        if d.abs() < 1e-7 {
            break;
        }
    }
    jde
}

// ─── Phases de la Lune ────────────────────────────────────────────────────

pub const PHASES: [&str; 4] = ["nouvelle lune", "premier quartier", "pleine lune", "dernier quartier"];

/// Instant TT de la phase q (0 nouvelle, 1 premier quartier, 2 pleine,
/// 3 dernier quartier) de la lunaison k (k = 0 : 6 janvier 2000).
pub fn phase(k: f64, q: usize) -> f64 {
    let kk = k + q as f64 / 4.0;
    let t = kk / 1236.85;
    let mut jde = 2_451_550.097_66 + 29.530_588_861 * kk + 0.000_154_37 * t * t - 0.000_000_150 * t * t * t
        + 0.000_000_000_73 * t.powi(4);
    let cible = 90.0 * q as f64;
    for _ in 0..20 {
        let d = norm180(systeme::lune(jde).lambda - systeme::soleil(jde).lambda - cible);
        let dt = -d / 12.190_749;
        jde += dt;
        if dt.abs() < 1e-7 {
            break;
        }
    }
    jde
}

/// Numéro de lunaison (fractionnaire) d'un instant.
pub fn lunaison(jde: f64) -> f64 {
    (jde - 2_451_550.097_66) / 29.530_588_861
}

/// Phases (instant TT, q) entre deux instants TT.
pub fn phases_entre(debut: f64, fin: f64) -> Vec<(f64, usize)> {
    let mut v = Vec::new();
    let k0 = lunaison(debut).floor() - 1.0;
    let mut k = k0;
    while k < lunaison(fin) + 1.0 {
        for q in 0..4 {
            let t = phase(k, q);
            if t >= debut && t < fin {
                v.push((t, q));
            }
        }
        k += 1.0;
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// Les quatre phases principales valent à ±6° près (une demi-journée de
/// part et d'autre de l'instant exact), comme dans les almanachs ; entre
/// elles : croissants et lunes gibbeuses.
pub fn nom_phase(elongation: f64) -> &'static str {
    let e = norm360(elongation);
    const DEMI: f64 = 6.1;
    match e {
        x if !(DEMI..360.0 - DEMI).contains(&x) => "nouvelle lune",
        x if x < 90.0 - DEMI => "premier croissant",
        x if x <= 90.0 + DEMI => "premier quartier",
        x if x < 180.0 - DEMI => "gibbeuse croissante",
        x if x <= 180.0 + DEMI => "pleine lune",
        x if x < 270.0 - DEMI => "gibbeuse décroissante",
        x if x <= 270.0 + DEMI => "dernier quartier",
        _ => "dernier croissant",
    }
}

// ─── Éclipses ─────────────────────────────────────────────────────────────

const RAYON_TERRE: f64 = 6378.137;
/// Rayon de la Lune des éclipses (k = 0,272 508 Rₜ) et du Soleil (959,63″).
const RAYON_LUNE: f64 = 0.272_508 * RAYON_TERRE;
const RAYON_SOLEIL: f64 = 695_990.0;

fn vecteur(ra: f64, dec: f64, d: f64) -> [f64; 3] {
    [d * cos(dec) * cos(ra), d * cos(dec) * sin(ra), d * sin(dec)]
}

fn pscal(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sousv(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norme(a: [f64; 3]) -> f64 {
    pscal(a, a).sqrt()
}

/// Soleil et Lune géocentriques (km) à l'instant TT.
fn soleil_lune(jde: f64) -> ([f64; 3], [f64; 3]) {
    let s = systeme::soleil(jde);
    let l = systeme::lune(jde);
    (vecteur(s.ra, s.dec, s.distance * UA_KM), vecteur(l.ra, l.dec, l.distance * UA_KM))
}

/// Éclipse de Soleil : γ (signé, rayons terrestres), rayons de la pénombre
/// et de l'ombre dans le plan fondamental, tan f₂.
fn geometrie_solaire(jde: f64) -> (f64, f64, f64, f64, [f64; 3], [f64; 3]) {
    let (s, m) = soleil_lune(jde);
    let sm = sousv(m, s);
    let g = norme(sm);
    let d = [sm[0] / g, sm[1] / g, sm[2] / g];
    let md = pscal(m, d);
    let perp = [m[0] - md * d[0], m[1] - md * d[1], m[2] - md * d[2]];
    // Nord du plan fondamental : pôle céleste projeté.
    let nord = [-d[2] * d[0], -d[2] * d[1], 1.0 - d[2] * d[2]];
    let signe = if pscal(perp, nord) >= 0.0 { 1.0 } else { -1.0 };
    let gamma = signe * norme(perp) / RAYON_TERRE;
    let zm = -md;
    let f1 = ((RAYON_SOLEIL + RAYON_LUNE) / g).asin();
    let f2 = ((RAYON_SOLEIL - RAYON_LUNE) / g).asin();
    let l1 = (zm * f1.tan() + RAYON_LUNE / f1.cos()) / RAYON_TERRE;
    let l2 = (zm * f2.tan() - RAYON_LUNE / f2.cos()) / RAYON_TERRE;
    (gamma, l1, l2, f2.tan(), s, m)
}

/// Éclipse de Lune : distance (°) de la Lune au centre de l'ombre, rayons
/// de l'ombre et de la pénombre (Danjon), demi-diamètre de la Lune, γ.
fn geometrie_lunaire(jde: f64) -> (f64, f64, f64, f64, f64) {
    let s = systeme::soleil(jde);
    let l = systeme::lune(jde);
    let m = coord::separation(norm360(s.ra + 180.0), -s.dec, l.ra, l.dec);
    let dkm = l.distance * UA_KM;
    let pi_l = (RAYON_TERRE / dkm).asin().to_degrees();
    let pi_s = 8.794 / 3600.0 / s.distance;
    let s_s = 959.63 / 3600.0 / s.distance;
    let s_l = (RAYON_LUNE / dkm).asin().to_degrees();
    let ombre = 1.01 * pi_l - s_s + pi_s;
    let penombre = 1.01 * pi_l + s_s + pi_s;
    let signe = if l.dec >= -s.dec { 1.0 } else { -1.0 };
    let gamma = signe * sin(m) * dkm / RAYON_TERRE;
    (m, ombre, penombre, s_l, gamma)
}

#[derive(Clone, Debug)]
pub struct Eclipse {
    pub solaire: bool,
    pub sorte: &'static str,
    /// Maximum, instant TT.
    pub maximum: f64,
    pub gamma: f64,
    pub magnitude: f64,
    /// Éclipses de Lune : grandeur dans la pénombre et contacts (TT) :
    /// pénombre, ombre, totalité (début, fin).
    pub magnitude_penombre: f64,
    pub penombre: Option<(f64, f64)>,
    pub partielle: Option<(f64, f64)>,
    pub totalite: Option<(f64, f64)>,
}

/// Éclipse de Soleil de la nouvelle lune k, s'il y en a une.
pub fn eclipse_solaire(k: f64) -> Option<Eclipse> {
    let t0 = phase(k, 0);
    // Argument de latitude : pas d'éclipse loin d'un nœud.
    let tt = k / 1236.85;
    let f = 160.7108 + 390.670_502_84 * k - 0.001_611_8 * tt * tt;
    if sin(f).abs() > 0.36 {
        return None;
    }
    let mut g = |t: f64| geometrie_solaire(t).0.abs();
    let (tmax, _) = minimum(&mut g, t0 - 0.25, t0 + 0.25);
    let (gamma, l1, l2, tf2, s, m) = geometrie_solaire(tmax);
    let ag = gamma.abs();
    if ag > 0.9972 + l1 {
        return None;
    }
    let central = ag < 0.9972;
    let sorte = if !central {
        if ag < 0.9972 + l2.abs() && ag < 1.026 {
            if l2 < 0.0 { "totale (non centrale)" } else { "annulaire (non centrale)" }
        } else {
            "partielle"
        }
    } else if l2 < 0.0 {
        "totale"
    } else if l2 - (1.0 - gamma * gamma).sqrt() * tf2 < 0.0 {
        "hybride"
    } else {
        "annulaire"
    };
    let magnitude = if sorte == "partielle" {
        (l1 + 0.9972 - ag) / (l1 + l2)
    } else {
        // Rapport des diamètres apparents au point du maximum.
        let z0 = (1.0 - gamma.min(0.9999).powi(2)).sqrt() * RAYON_TERRE;
        let dm = norme(m) - z0;
        let ds = norme(s) - z0;
        (RAYON_LUNE / dm).asin() / (RAYON_SOLEIL / ds).asin()
    };
    Some(Eclipse { solaire: true, sorte, maximum: tmax, gamma, magnitude, magnitude_penombre: 0.0, penombre: None, partielle: None, totalite: None })
}

/// Éclipse de Lune de la pleine lune k, s'il y en a une.
pub fn eclipse_lunaire(k: f64) -> Option<Eclipse> {
    let t0 = phase(k, 2);
    let tt = (k + 0.5) / 1236.85;
    let f = 160.7108 + 390.670_502_84 * (k + 0.5) - 0.001_611_8 * tt * tt;
    if sin(f).abs() > 0.36 {
        return None;
    }
    let mut g = |t: f64| geometrie_lunaire(t).0;
    let (tmax, _) = minimum(&mut g, t0 - 0.25, t0 + 0.25);
    let (m, ombre, penombre, s_l, gamma) = geometrie_lunaire(tmax);
    let mag_o = (ombre + s_l - m) / (2.0 * s_l);
    let mag_p = (penombre + s_l - m) / (2.0 * s_l);
    if mag_p <= 0.0 {
        return None;
    }
    let sorte = if mag_o >= 1.0 { "totale" } else if mag_o > 0.0 { "partielle" } else { "pénombrale" };
    let contacts = |seuil: f64| -> Option<(f64, f64)> {
        let mut h = |t: f64| {
            let (m, o, p, s, _) = geometrie_lunaire(t);
            m - match seuil as i32 {
                0 => p + s,
                1 => o + s,
                _ => o - s,
            }
        };
        let f0 = h(tmax);
        if f0 >= 0.0 {
            return None;
        }
        let fa = h(tmax - 0.3);
        let fb = h(tmax + 0.3);
        let a = zero(&mut h, tmax - 0.3, tmax, fa);
        let b = zero(&mut h, tmax, tmax + 0.3, f0);
        let _ = fb;
        Some((a, b))
    };
    Some(Eclipse {
        solaire: false,
        sorte,
        maximum: tmax,
        gamma,
        magnitude: mag_o,
        magnitude_penombre: mag_p,
        penombre: contacts(0.0),
        partielle: contacts(1.0),
        totalite: contacts(2.0),
    })
}

/// Éclipses dont le maximum tombe entre deux instants TT.
pub fn eclipses_entre(debut: f64, fin: f64, solaires: bool, lunaires: bool) -> Vec<Eclipse> {
    let mut v = Vec::new();
    let mut k = lunaison(debut).floor() - 1.0;
    while k <= lunaison(fin) + 1.0 {
        if solaires {
            if let Some(e) = eclipse_solaire(k) {
                if e.maximum >= debut && e.maximum < fin {
                    v.push(e);
                }
            }
        }
        if lunaires {
            if let Some(e) = eclipse_lunaire(k) {
                if e.maximum >= debut && e.maximum < fin {
                    v.push(e);
                }
            }
        }
        k += 1.0;
    }
    v.sort_by(|a, b| a.maximum.total_cmp(&b.maximum));
    v
}

#[derive(Clone, Debug, Default)]
pub struct EclipseLocale {
    pub debut: Option<f64>,
    pub maximum: f64,
    pub fin: Option<f64>,
    pub magnitude: f64,
    pub obscuration: f64,
    /// Totalité ou anneau vus du lieu (début, fin).
    pub centrale: Option<(f64, f64)>,
    pub annulaire: bool,
    pub hauteur_soleil: f64,
    pub azimut_soleil: f64,
}

/// Séparation topocentrique Soleil-Lune et demi-diamètres (°), instant UT.
fn disques(jd_ut: f64, lieu: &Lieu) -> (f64, f64, f64, f64, f64) {
    let jde = temps::jde(jd_ut);
    let s = systeme::soleil(jde);
    let l = systeme::lune(jde);
    let hs = systeme::vu_de(&s, jd_ut, lieu);
    let hl = systeme::vu_de(&l, jd_ut, lieu);
    let sep = coord::separation(hs.ra, hs.dec, hl.ra, hl.dec);
    let rs = (RAYON_SOLEIL / (hs.distance * UA_KM)).asin().to_degrees();
    let rl = (RAYON_LUNE / (hl.distance * UA_KM)).asin().to_degrees();
    (sep, rs, rl, hs.hauteur, hs.azimut)
}

/// Fraction de la surface du Soleil cachée.
fn obscuration(sep: f64, rs: f64, rl: f64) -> f64 {
    if sep >= rs + rl {
        return 0.0;
    }
    if sep <= (rl - rs).abs() {
        return if rl >= rs { 1.0 } else { (rl / rs).powi(2) };
    }
    let a = ((sep * sep + rs * rs - rl * rl) / (2.0 * sep * rs)).clamp(-1.0, 1.0).acos();
    let b = ((sep * sep + rl * rl - rs * rs) / (2.0 * sep * rl)).clamp(-1.0, 1.0).acos();
    let aire = rs * rs * (a - a.sin() * a.cos()) + rl * rl * (b - b.sin() * b.cos());
    aire / (std::f64::consts::PI * rs * rs)
}

/// Circonstances locales de l'éclipse de Soleil dont le maximum général
/// est `t_max` (TT).
pub fn eclipse_locale(t_max: f64, lieu: &Lieu) -> Option<EclipseLocale> {
    let centre = temps::ut_de_tt(t_max);
    let mut f = |t: f64| {
        let (sep, rs, rl, _, _) = disques(t, lieu);
        sep - rs - rl
    };
    let (tm, fm) = minimum(&mut f, centre - 0.2, centre + 0.2);
    if fm >= 0.0 {
        return None;
    }
    let fa = f(centre - 0.25);
    let debut = if fa > 0.0 { Some(zero(&mut f, centre - 0.25, tm, fa)) } else { None };
    let fin = if f(centre + 0.25) > 0.0 { Some(zero(&mut f, tm, centre + 0.25, fm)) } else { None };
    let (sep, rs, rl, h, az) = disques(tm, lieu);
    let mut res = EclipseLocale {
        debut,
        maximum: tm,
        fin,
        magnitude: (rs + rl - sep) / (2.0 * rs),
        obscuration: obscuration(sep, rs, rl),
        centrale: None,
        annulaire: rl < rs,
        hauteur_soleil: h,
        azimut_soleil: az,
    };
    if sep < (rs - rl).abs() {
        let mut g = |t: f64| {
            let (sep, rs, rl, _, _) = disques(t, lieu);
            sep - (rs - rl).abs()
        };
        let g0 = g(tm);
        let ga = g(tm - 0.01);
        let a = zero(&mut g, tm - 0.01, tm, ga);
        let b = zero(&mut g, tm, tm + 0.01, g0);
        res.centrale = Some((a, b));
    }
    Some(res)
}

// ─── Almanach : oppositions, conjonctions, élongations, apsides ──────────

/// Différence de longitude géocentrique planète − Soleil (°).
fn ecart_soleil(p: usize, jde: f64) -> f64 {
    norm180(systeme::planete(&Corps::Planete(p), jde).lambda - systeme::soleil(jde).lambda)
}

/// Instants TT (et sorte) entre deux dates où l'écart vaut `cible` (0 ou 180).
pub fn conjonctions(p: usize, debut: f64, fin: f64, cible: f64) -> Vec<f64> {
    let mut v = Vec::new();
    let pas = if p <= 1 { 2.0 } else { 5.0 };
    let mut f = |t: f64| norm180(ecart_soleil(p, t) - cible);
    let mut t = debut;
    let mut ft = f(t);
    while t < fin {
        let t2 = (t + pas).min(fin);
        let f2 = f(t2);
        if (ft < 0.0) != (f2 < 0.0) && (ft - f2).abs() < 90.0 {
            v.push(zero(&mut f, t, t2, ft));
        }
        t = t2;
        ft = f2;
    }
    v
}

/// Plus grandes élongations (Mercure, Vénus) : (instant TT, élongation
/// signée, + à l'est).
pub fn elongations_max(p: usize, debut: f64, fin: f64) -> Vec<(f64, f64)> {
    let mut v = Vec::new();
    let pas = 1.0;
    let e = |t: f64| systeme::planete(&Corps::Planete(p), t).elongation.unwrap_or(0.0);
    let mut t = debut;
    let (mut e0, mut e1) = (e(t - pas), e(t));
    while t < fin {
        let e2 = e(t + pas);
        if e1 > e0 && e1 >= e2 && e1 > 15.0 {
            let mut g = |x: f64| -e(x);
            let (tm, em) = minimum(&mut g, t - pas, t + pas);
            let signe = if ecart_soleil(p, tm) > 0.0 { 1.0 } else { -1.0 };
            v.push((tm, -em * signe));
        }
        t += pas;
        e0 = e1;
        e1 = e2;
    }
    v
}

/// Extrêmes de distance (périgées et apogées de la Lune ; périhélie et
/// aphélie de la Terre) : (instant TT, distance, est_minimum).
pub fn apsides(lune: bool, debut: f64, fin: f64) -> Vec<(f64, f64, bool)> {
    let mut v = Vec::new();
    let pas = if lune { 0.5 } else { 4.0 };
    let d = |t: f64| if lune { systeme::lune_geometrique(t).2 } else { systeme::soleil(t).distance };
    let mut t = debut;
    let (mut d0, mut d1) = (d(t - pas), d(t));
    while t < fin {
        let d2 = d(t + pas);
        let min = d1 < d0 && d1 <= d2;
        let max = d1 > d0 && d1 >= d2;
        if min || max {
            let s = if min { 1.0 } else { -1.0 };
            let mut g = |x: f64| s * d(x);
            let (tm, dm) = minimum(&mut g, t - pas, t + pas);
            if tm >= debut && tm < fin {
                v.push((tm, s * dm, min));
            }
        }
        t += pas;
        d0 = d1;
        d1 = d2;
    }
    v
}

/// Équation du temps (minutes) : temps solaire vrai − temps solaire moyen
/// (Meeus, ch. 28).
pub fn equation_du_temps(jde: f64) -> f64 {
    let tau = (jde - temps::J2000) / 365_250.0;
    let l0 = norm360(
        280.466_456_7 + 360_007.698_277_9 * tau + 0.030_320_28 * tau * tau + tau.powi(3) / 49_931.0
            - tau.powi(4) / 15_300.0 - tau.powi(5) / 2_000_000.0,
    );
    let s = systeme::soleil(jde);
    let (dpsi, _) = coord::nutation(jde);
    let eps = coord::obliquite_vraie(jde);
    let e = l0 - 0.005_718_3 - s.ra + dpsi * cos(eps);
    norm180(e) * 4.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::science::astronomie::temps::{ecrire_date, jour_julien, Zone};

    fn utc(jde: f64) -> String {
        ecrire_date(temps::ut_de_tt(jde), &Zone::Utc, true)
    }

    #[test]
    fn saisons_meeus() {
        // Meeus, ex. 27.a : solstice de juin 1962, JDE 2437837.39245
        assert!((saison(1962, 1) - 2_437_837.392_45).abs() < 0.0005);
        // Équinoxe de mars 2026 : 20 mars, 14 h 46 UTC (IMCCE)
        assert_eq!(utc(saison(2026, 0)), "2026-03-20 14:46");
    }

    #[test]
    fn phases_meeus() {
        // Meeus, ex. 49.a : nouvelle lune de février 1977, JDE 2443192.65118
        assert!((phase(-283.0, 0) - 2_443_192.651_18).abs() < 0.0007, "{}", phase(-283.0, 0));
        // Pleine lune du 3 mars 2026, 11 h 38 UTC (éclipse totale)
        let v = phases_entre(jour_julien(2026, 3, 1.0), jour_julien(2026, 3, 5.0));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].1, 2);
        assert_eq!(utc(v[0].0), "2026-03-03 11:38");
    }

    #[test]
    fn eclipses_nasa() {
        // NASA (F. Espenak), éclipses 2021-2030 : maximum (TD), sorte, grandeur.
        let attendues: &[(i64, u32, u32, &str, bool, &str, f64)] = &[
            (2023, 4, 20, "04:17:55", true, "hybride", 1.013),
            (2023, 5, 5, "17:24:05", false, "pénombrale", -0.046),
            (2023, 10, 14, "18:00:40", true, "annulaire", 0.952),
            (2023, 10, 28, "20:15:18", false, "partielle", 0.122),
            (2024, 3, 25, "07:13:59", false, "pénombrale", -0.132),
            (2024, 4, 8, "18:18:29", true, "totale", 1.057),
            (2024, 9, 18, "02:45:25", false, "partielle", 0.085),
            (2024, 10, 2, "18:46:13", true, "annulaire", 0.933),
            (2025, 3, 14, "06:59:56", false, "totale", 1.178),
            (2025, 3, 29, "10:48:36", true, "partielle", 0.938),
            (2025, 9, 7, "18:12:58", false, "totale", 1.362),
            (2025, 9, 21, "19:43:04", true, "partielle", 0.855),
            (2026, 2, 17, "12:13:05", true, "annulaire", 0.963),
            (2026, 3, 3, "11:34:52", false, "totale", 1.151),
            (2026, 8, 12, "17:47:05", true, "totale", 1.039),
            (2026, 8, 28, "04:14:04", false, "partielle", 0.930),
            (2027, 2, 6, "16:00:47", true, "annulaire", 0.928),
            (2027, 2, 20, "23:14:06", false, "pénombrale", -0.057),
            (2027, 7, 18, "16:04:09", false, "pénombrale", -1.068),
            (2027, 8, 2, "10:07:49", true, "totale", 1.079),
            (2027, 8, 17, "07:14:59", false, "pénombrale", -0.525),
            (2028, 1, 12, "04:14:13", false, "partielle", 0.066),
            (2028, 1, 26, "15:08:58", true, "annulaire", 0.921),
            (2028, 7, 6, "18:20:57", false, "partielle", 0.389),
            (2028, 7, 22, "02:56:39", true, "totale", 1.056),
            (2028, 12, 31, "16:53:15", false, "totale", 1.246),
            (2029, 1, 14, "17:13:47", true, "partielle", 0.871),
            (2029, 6, 12, "04:06:13", true, "partielle", 0.458),
            (2029, 6, 26, "03:23:22", false, "totale", 1.844),
            (2029, 7, 11, "15:37:18", true, "partielle", 0.230),
            (2029, 12, 5, "15:03:57", true, "partielle", 0.891),
            (2029, 12, 20, "22:43:12", false, "totale", 1.117),
            (2030, 6, 1, "06:29:13", true, "annulaire", 0.944),
            (2030, 6, 15, "18:34:34", false, "partielle", 0.502),
            (2030, 11, 25, "06:51:37", true, "totale", 1.047),
            (2030, 12, 9, "22:28:51", false, "pénombrale", -0.163),
        ];
        let v = eclipses_entre(jour_julien(2023, 1, 1.0), jour_julien(2031, 1, 1.0), true, true);
        assert_eq!(v.len(), attendues.len());
        let mut ecart_max: f64 = 0.0;
        for (e, a) in v.iter().zip(attendues) {
            let h: Vec<f64> = a.3.split(':').map(|x| x.parse().unwrap()).collect();
            let t = jour_julien(a.0, a.1, a.2 as f64 + (h[0] + h[1] / 60.0 + h[2] / 3600.0) / 24.0);
            let dt = (e.maximum - t) * 86_400.0;
            ecart_max = ecart_max.max(dt.abs());
            assert!(dt.abs() < 60.0, "{a:?} : écart {dt} s");
            assert_eq!((e.solaire, e.sorte), (a.4, a.5), "{a:?}");
            assert!((e.magnitude - a.6).abs() < 0.006, "{a:?} : grandeur {}", e.magnitude);
        }
        assert!(ecart_max < 60.0);
        // 2024 avril 8 : γ = 0,3431 ; 2026 août 12 : γ = 0,8977
        assert!((v[5].gamma - 0.3431).abs() < 0.002, "{}", v[5].gamma);
        assert!((v[14].gamma - 0.8977).abs() < 0.002, "{}", v[14].gamma);
        // 2025 mars 14 : partielle 3 h 38 min, totale 1 h 05 min
        let (p, tot) = (v[8].partielle.unwrap(), v[8].totalite.unwrap());
        assert!(((p.1 - p.0) * 1440.0 - 218.0).abs() < 2.0, "{}", (p.1 - p.0) * 1440.0);
        assert!(((tot.1 - tot.0) * 1440.0 - 65.0).abs() < 2.0, "{}", (tot.1 - tot.0) * 1440.0);
    }


    /// USNO (aa.usno.navy.mil), à la minute : lever, passage, coucher.
    #[test]
    fn levers_usno() {
        use crate::science::astronomie::systeme::Lieu;
        let minutes = |jd: Option<f64>, z: &Zone| -> i64 {
            let s = ecrire_date(jd.expect("instant"), z, true);
            s[11..13].parse::<i64>().unwrap() * 60 + s[14..16].parse::<i64>().unwrap()
        };
        let hm = |s: &str| -> i64 { s[..2].parse::<i64>().unwrap() * 60 + s[3..].parse::<i64>().unwrap() };
        type Cas<'a> = (f64, f64, i32, (i64, u32, u32), [&'a str; 8]);
        let cas: &[Cas] = &[
            // soleil : aube civile, lever, passage, coucher, crépuscule ; lune : lever, passage, coucher
            (48.85341, 2.3488, 120, (2026, 6, 21), ["05:04", "05:47", "13:52", "21:58", "22:41", "13:30", "19:41", "01:23"]),
            (48.85341, 2.3488, 60, (2026, 12, 18), ["08:02", "08:39", "12:47", "16:55", "17:32", "13:02", "19:51", "01:43"]),
            (45.50884, -73.58781, -300, (2026, 12, 18), ["06:55", "07:30", "11:51", "16:12", "16:47", "12:14", "19:05", "00:58"]),
        ];
        for (lat, lon, dec, (a, m, j), att) in cas {
            let z = Zone::Fixe(*dec);
            let lieu = Lieu { nom: String::new(), lat: *lat, lon: *lon, altitude: 0.0, zone: z };
            let debut = z.vers_ut(jour_julien(*a, *m, *j as f64));
            let s = ephemeride(&Corps::Soleil, debut, &lieu, None);
            let c = ephemeride(&Corps::Soleil, debut, &lieu, Some(-6.0));
            let l = ephemeride(&Corps::Lune, debut, &lieu, None);
            let calc = [c.lever, s.lever, s.passage, s.coucher, c.coucher, l.lever, l.passage, l.coucher];
            for (k, (x, y)) in calc.iter().zip(att.iter()).enumerate() {
                let d = minutes(*x, &z) - hm(y);
                assert!(d.abs() <= 1, "{a}-{m}-{j} ({lat}, {lon}) n° {k} : {} au lieu de {y}", ecrire_date(x.unwrap(), &z, true));
            }
        }
        // Tromsø en décembre : nuit polaire, aube civile 09:29, crépuscule 13:53
        let z = Zone::Fixe(60);
        let lieu = Lieu { nom: String::new(), lat: 69.65, lon: 18.96, altitude: 0.0, zone: z };
        let debut = z.vers_ut(jour_julien(2026, 12, 18.0));
        let s = ephemeride(&Corps::Soleil, debut, &lieu, None);
        assert_eq!((s.lever, s.coucher, s.permanent), (None, None, Some(false)));
        let c = ephemeride(&Corps::Soleil, debut, &lieu, Some(-6.0));
        assert!((minutes(c.lever, &z) - hm("09:29")).abs() <= 1);
        assert!((minutes(c.coucher, &z) - hm("13:53")).abs() <= 1);
    }
}
