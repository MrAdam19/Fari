//! Coordonnées célestes : obliquité, nutation, changements de repère,
//! précession, aberration, réfraction, constellations (angles en degrés).

use super::donnees::{CONSTELLATIONS, LIMITES, NUTATION};
use super::temps::J2000;

pub fn norm360(x: f64) -> f64 {
    x.rem_euclid(360.0)
}

/// Ramène dans ]−180°, 180°].
pub fn norm180(x: f64) -> f64 {
    let y = x.rem_euclid(360.0);
    if y > 180.0 { y - 360.0 } else { y }
}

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

/// Siècles juliens depuis J2000.
pub fn siecles(jde: f64) -> f64 {
    (jde - J2000) / 36_525.0
}

/// Obliquité moyenne de l'écliptique (°), Meeus 22.2.
pub fn obliquite_moyenne(jde: f64) -> f64 {
    let t = siecles(jde);
    23.0 + 26.0 / 60.0 + (21.448 - 46.8150 * t - 0.00059 * t * t + 0.001813 * t * t * t) / 3600.0
}

/// Nutation en longitude et en obliquité (°), UAI 1980 (Meeus, ch. 22).
pub fn nutation(jde: f64) -> (f64, f64) {
    let t = siecles(jde);
    let d = 297.850_36 + 445_267.111_48 * t - 0.001_914_2 * t * t + t * t * t / 189_474.0;
    let m = 357.527_72 + 35_999.050_340 * t - 0.000_160_3 * t * t - t * t * t / 300_000.0;
    let mp = 134.962_98 + 477_198.867_398 * t + 0.008_697_2 * t * t + t * t * t / 56_250.0;
    let f = 93.271_91 + 483_202.017_538 * t - 0.003_682_5 * t * t + t * t * t / 327_270.0;
    let om = 125.044_52 - 1_934.136_261 * t + 0.002_070_8 * t * t + t * t * t / 450_000.0;
    let (mut dpsi, mut deps) = (0.0, 0.0);
    for l in NUTATION.iter() {
        let arg = l[0] * d + l[1] * m + l[2] * mp + l[3] * f + l[4] * om;
        dpsi += (l[5] + l[6] * t) * sin(arg);
        deps += (l[7] + l[8] * t) * cos(arg);
    }
    (dpsi * 0.0001 / 3600.0, deps * 0.0001 / 3600.0)
}

pub fn obliquite_vraie(jde: f64) -> f64 {
    obliquite_moyenne(jde) + nutation(jde).1
}

/// Écliptiques → équatoriales.
pub fn ecl_vers_eq(l: f64, b: f64, eps: f64) -> (f64, f64) {
    let ra = atan2(sin(l) * cos(eps) - tan(b) * sin(eps), cos(l));
    let dec = asin(sin(b) * cos(eps) + cos(b) * sin(eps) * sin(l));
    (norm360(ra), dec)
}

/// Équatoriales → écliptiques.
pub fn eq_vers_ecl(ra: f64, dec: f64, eps: f64) -> (f64, f64) {
    let l = atan2(sin(ra) * cos(eps) + tan(dec) * sin(eps), cos(ra));
    let b = asin(sin(dec) * cos(eps) - cos(dec) * sin(eps) * sin(ra));
    (norm360(l), b)
}

/// Angle horaire et déclinaison → (azimut compté du nord vers l'est, hauteur).
pub fn eq_vers_hor(h: f64, dec: f64, lat: f64) -> (f64, f64) {
    let az_sud = atan2(sin(h), cos(h) * sin(lat) - tan(dec) * cos(lat));
    let haut = asin(sin(lat) * sin(dec) + cos(lat) * cos(dec) * cos(h));
    (norm360(az_sud + 180.0), haut)
}

/// (azimut depuis le nord, hauteur) → (angle horaire, déclinaison).
pub fn hor_vers_eq(az: f64, haut: f64, lat: f64) -> (f64, f64) {
    let a = az - 180.0;
    let h = atan2(sin(a), cos(a) * sin(lat) + tan(haut) * cos(lat));
    let dec = asin(sin(lat) * sin(haut) - cos(lat) * cos(haut) * cos(a));
    (norm360(h), dec)
}

// Pôle galactique (UAI 1958, rapporté à J2000).
const PG_AD: f64 = 192.859_48;
const PG_DEC: f64 = 27.128_25;
const L_PNC: f64 = 122.931_92;

pub fn eq_vers_gal(ra: f64, dec: f64) -> (f64, f64) {
    let b = asin(sin(dec) * sin(PG_DEC) + cos(dec) * cos(PG_DEC) * cos(ra - PG_AD));
    let l = L_PNC - atan2(cos(dec) * sin(ra - PG_AD), sin(dec) * cos(PG_DEC) - cos(dec) * sin(PG_DEC) * cos(ra - PG_AD));
    (norm360(l), b)
}

pub fn gal_vers_eq(l: f64, b: f64) -> (f64, f64) {
    let dec = asin(sin(b) * sin(PG_DEC) + cos(b) * cos(PG_DEC) * cos(L_PNC - l));
    let ra = PG_AD + atan2(cos(b) * sin(L_PNC - l), sin(b) * cos(PG_DEC) - cos(b) * sin(PG_DEC) * cos(L_PNC - l));
    (norm360(ra), dec)
}

/// Angles de précession ζ, z, θ (°) entre deux époques (Meeus 21.2).
fn angles_precession(jd0: f64, jd: f64) -> (f64, f64, f64) {
    let tt = siecles(jd0);
    let t = (jd - jd0) / 36_525.0;
    let s = 1.0 / 3600.0;
    let a = 2306.2181 + 1.39656 * tt - 0.000139 * tt * tt;
    let zeta = (a * t + (0.30188 - 0.000344 * tt) * t * t + 0.017998 * t * t * t) * s;
    let z = (a * t + (1.09468 + 0.000066 * tt) * t * t + 0.018203 * t * t * t) * s;
    let th = ((2004.3109 - 0.85330 * tt - 0.000217 * tt * tt) * t - (0.42665 + 0.000217 * tt) * t * t - 0.041833 * t * t * t) * s;
    (zeta, z, th)
}

/// Précession rigoureuse de coordonnées équatoriales moyennes.
pub fn precesser(ra: f64, dec: f64, jd0: f64, jd: f64) -> (f64, f64) {
    if (jd - jd0).abs() < 1e-9 {
        return (ra, dec);
    }
    let (zeta, z, th) = angles_precession(jd0, jd);
    let a = cos(dec) * sin(ra + zeta);
    let b = cos(th) * cos(dec) * cos(ra + zeta) - sin(th) * sin(dec);
    let c = sin(th) * cos(dec) * cos(ra + zeta) + cos(th) * sin(dec);
    let ra2 = atan2(a, b) + z;
    let dec2 = if c.abs() > 0.99 { a.hypot(b).min(1.0).acos().to_degrees() * c.signum() } else { asin(c) };
    (norm360(ra2), dec2)
}

/// Précession d'un vecteur équatorial cartésien.
pub fn precesser_vecteur(v: [f64; 3], jd0: f64, jd: f64) -> [f64; 3] {
    let (zeta, z, th) = angles_precession(jd0, jd);
    let (cz, sz) = (cos(zeta), sin(zeta));
    let (cz2, sz2) = (cos(z), sin(z));
    let (ct, st) = (cos(th), sin(th));
    let m = [
        [cz * ct * cz2 - sz * sz2, -sz * ct * cz2 - cz * sz2, -st * cz2],
        [cz * ct * sz2 + sz * cz2, -sz * ct * sz2 + cz * cz2, -st * sz2],
        [cz * st, -sz * st, ct],
    ];
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Nutation et aberration annuelle d'une position moyenne de la date
/// (Meeus 23.1 et 23.3) ; `soleil` : longitude vraie du Soleil (°).
pub fn apparente_etoile(ra: f64, dec: f64, jde: f64, soleil: f64) -> (f64, f64) {
    let t = siecles(jde);
    let (dpsi, deps) = nutation(jde);
    let eps = obliquite_moyenne(jde) + deps;
    let tdec = tan(dec);
    let dra1 = (cos(eps) + sin(eps) * sin(ra) * tdec) * dpsi - cos(ra) * tdec * deps;
    let ddec1 = sin(eps) * cos(ra) * dpsi + sin(ra) * deps;
    let k = 20.495_52 / 3600.0;
    let e = 0.016_708_634 - 0.000_042_037 * t - 0.000_000_126_7 * t * t;
    let pi = 102.937_35 + 1.719_46 * t + 0.000_46 * t * t;
    let cd = cos(dec).max(1e-9);
    let dra2 = -k * (cos(ra) * cos(soleil) * cos(eps) + sin(ra) * sin(soleil)) / cd
        + e * k * (cos(ra) * cos(pi) * cos(eps) + sin(ra) * sin(pi)) / cd;
    let ddec2 = -k * (cos(soleil) * cos(eps) * (tan(eps) * cos(dec) - sin(ra) * sin(dec)) + cos(ra) * sin(dec) * sin(soleil))
        + e * k * (cos(pi) * cos(eps) * (tan(eps) * cos(dec) - sin(ra) * sin(dec)) + cos(ra) * sin(dec) * sin(pi));
    (norm360(ra + dra1 + dra2), dec + ddec1 + ddec2)
}

/// Réfraction (°) à ajouter à une hauteur vraie (Sæmundsson), 1010 hPa, 10 °C.
pub fn refraction_vraie(h: f64, pression: f64, temperature: f64) -> f64 {
    if h < -1.9 {
        return 0.0;
    }
    let r = 1.02 / tan(h + 10.3 / (h + 5.11)) / 60.0;
    r.max(0.0) * (pression / 1010.0) * (283.0 / (273.0 + temperature))
}

/// Réfraction (°) à retrancher d'une hauteur apparente (Bennett).
pub fn refraction_apparente(h: f64, pression: f64, temperature: f64) -> f64 {
    if h < -1.9 {
        return 0.0;
    }
    let r = 1.0 / tan(h + 7.31 / (h + 4.4)) / 60.0;
    r.max(0.0) * (pression / 1010.0) * (283.0 / (273.0 + temperature))
}

/// Masse d'air (Kasten et Young 1989), hauteur apparente en degrés.
pub fn masse_air(h: f64) -> f64 {
    if h <= 0.0 {
        return f64::INFINITY;
    }
    let z = 90.0 - h;
    1.0 / (cos(z) + 0.505_72 * (96.079_95 - z).powf(-1.6364))
}

/// Séparation angulaire (°), formule de Vincenty.
pub fn separation(ra1: f64, dec1: f64, ra2: f64, dec2: f64) -> f64 {
    let d = ra2 - ra1;
    let num = ((cos(dec2) * sin(d)).powi(2) + (cos(dec1) * sin(dec2) - sin(dec1) * cos(dec2) * cos(d)).powi(2)).sqrt();
    let den = sin(dec1) * sin(dec2) + cos(dec1) * cos(dec2) * cos(d);
    num.atan2(den).to_degrees()
}

/// Angle de position (°, du nord vers l'est) du point 2 vu du point 1.
pub fn angle_position(ra1: f64, dec1: f64, ra2: f64, dec2: f64) -> f64 {
    let d = ra2 - ra1;
    norm360(atan2(sin(d), cos(dec1) * tan(dec2) - sin(dec1) * cos(d)))
}

/// Constellation (indice) d'une position J2000 (Roman 1987).
pub fn constellation(ra: f64, dec: f64) -> usize {
    let b1875 = 2_405_889.258_550_475;
    let (ra1875, dec1875) = precesser(ra, dec, J2000, b1875);
    let h = ra1875 / 15.0;
    for &(lo, up, dlo, i) in LIMITES.iter() {
        if dec1875 >= dlo as f64 && h >= lo as f64 && h < up as f64 {
            return i as usize;
        }
    }
    CONSTELLATIONS.iter().position(|c| c.abr == "Oct").unwrap_or(0)
}

// ─── Lecture et écriture des angles ───────────────────────────────────────

/// « 6h45m08.9s » (heures, minutes, secondes).
pub fn hms(deg: f64, decimales: usize) -> String {
    let total = norm360(deg) / 15.0 * 3600.0;
    let p = 10f64.powi(decimales as i32);
    let total = (total * p).round() / p;
    let total = if total >= 86_400.0 { total - 86_400.0 } else { total };
    let h = (total / 3600.0).floor();
    let m = ((total - h * 3600.0) / 60.0).floor();
    let s = total - h * 3600.0 - m * 60.0;
    let largeur = if decimales > 0 { 3 + decimales } else { 2 };
    format!("{}h {:02}m {:0largeur$.decimales$}s", h as u32, m as u32, s)
}

/// « +22° 00′ 52″ » (degrés, minutes, secondes d'arc).
pub fn dms(deg: f64, decimales: usize, signe: bool) -> String {
    let s0 = if deg < 0.0 { "−" } else if signe { "+" } else { "" };
    let p = 10f64.powi(decimales as i32);
    let total = (deg.abs() * 3600.0 * p).round() / p;
    let d = (total / 3600.0).floor();
    let m = ((total - d * 3600.0) / 60.0).floor();
    let s = total - d * 3600.0 - m * 60.0;
    let largeur = if decimales > 0 { 3 + decimales } else { 2 };
    format!("{s0}{}° {:02}′ {:0largeur$.decimales$}″", d as u32, m as u32, s)
}

/// Lit « 6h45m08.9s », « 06:45:08.9 » (heures si `heures`), « −16°42′58″ »,
/// « 16d42m58s », « 101.287 ». Renvoie des degrés.
pub fn lire_angle(t: &str, heures_par_defaut: bool) -> Option<f64> {
    let mut s = t.trim().replace('−', "-").replace(',', ".");
    // Point cardinal en fin (« 48°51′N », « 2°21′E », « 73°34′O » ou « W »).
    let mut cardinal_neg = false;
    if let Some(c) = s.chars().last().filter(|c| matches!(c, 'N' | 'S' | 'E' | 'O' | 'W')) {
        cardinal_neg = matches!(c, 'S' | 'O' | 'W');
        s.pop();
        s = s.trim().to_string();
        if s.starts_with(['-', '+']) {
            return None;
        }
    }
    let (neg, corps) = match s.strip_prefix('-') {
        Some(r) => (true, r.trim().to_string()),
        None => (false, s.strip_prefix('+').unwrap_or(&s).trim().to_string()),
    };
    let en_heures = corps.contains('h') || (heures_par_defaut && !corps.contains(['°', 'd']));
    let mut nombres = Vec::new();
    let mut courant = String::new();
    for c in corps.chars() {
        if c.is_ascii_digit() || c == '.' {
            courant.push(c);
        } else {
            if !courant.is_empty() {
                nombres.push(courant.parse::<f64>().ok()?);
                courant.clear();
            }
            if !matches!(c, 'h' | 'm' | 's' | 'd' | '°' | '\'' | '′' | '"' | '″' | ':' | ' ') {
                return None;
            }
        }
    }
    if !courant.is_empty() {
        nombres.push(courant.parse::<f64>().ok()?);
    }
    if nombres.is_empty() || nombres.len() > 3 {
        return None;
    }
    let mut v = 0.0;
    for (i, x) in nombres.iter().enumerate() {
        v += x / 60f64.powi(i as i32);
    }
    if en_heures {
        v *= 15.0;
    }
    Some(if neg != cardinal_neg { -v } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::science::astronomie::temps::jour_julien;

    #[test]
    fn nutation_et_obliquite() {
        // Meeus, ex. 22.a : 1987 avril 10, 0 h TD
        let jde = 2_446_895.5;
        let (dpsi, deps) = nutation(jde);
        assert!((dpsi * 3600.0 + 3.788).abs() < 0.01);
        assert!((deps * 3600.0 - 9.443).abs() < 0.01);
        assert!((obliquite_moyenne(jde) - (23.0 + 26.0 / 60.0 + 27.407 / 3600.0)).abs() < 1e-5);
    }

    #[test]
    fn reperes() {
        // Meeus, ex. 13.a : Pollux
        let (l, b) = eq_vers_ecl(116.328_942, 28.026_183, 23.439_281_1);
        assert!((l - 113.215_630).abs() < 1e-5 && (b - 6.684_170).abs() < 1e-5);
        let (ra, dec) = ecl_vers_eq(l, b, 23.439_281_1);
        assert!((ra - 116.328_942).abs() < 1e-6 && (dec - 28.026_183).abs() < 1e-6);
        // Meeus, ex. 13.b : Vénus vue de Washington (H = 64.352133°)
        let (az, h) = eq_vers_hor(64.352_133, -6.719_892, 38.0 + 55.0 / 60.0 + 17.0 / 3600.0);
        assert!((az - (68.0342 + 180.0)).abs() < 1e-3, "{az}");
        assert!((h - 15.1249).abs() < 1e-3, "{h}");
        let (hh, dd) = hor_vers_eq(az, h, 38.0 + 55.0 / 60.0 + 17.0 / 3600.0);
        assert!((hh - 64.352_133).abs() < 1e-6 && (dd + 6.719_892).abs() < 1e-6);
        // Centre galactique (l = 0, b = 0) et Sgr A* (l = 359,944°, b = −0,046°)
        let (l, b) = eq_vers_gal(266.405, -28.936);
        assert!(norm180(l).abs() < 0.01 && b.abs() < 0.01, "{l} {b}");
        let (l2, b2) = eq_vers_gal(266.416_83, -29.007_81);
        assert!((l2 - 359.944).abs() < 0.002 && (b2 + 0.046).abs() < 0.002, "{l2} {b2}");
        let (ra, dec) = gal_vers_eq(l, b);
        assert!((ra - 266.405).abs() < 1e-6 && (dec + 28.936).abs() < 1e-6);
    }

    #[test]
    fn precession_meeus() {
        // Meeus, ex. 21.b : θ Persei de J2000 à 2028 nov. 13.19
        let ans = 28.867_05;
        let ra = (2.0 + 44.0 / 60.0 + 11.986 / 3600.0) * 15.0 + 0.034_25 * 15.0 * ans / 3600.0;
        let dec = 49.0 + 13.0 / 60.0 + 42.48 / 3600.0 - 0.0895 * ans / 3600.0;
        let (r, d) = precesser(ra, dec, J2000, 2_462_088.69);
        assert!((r - 41.547_214).abs() < 2e-5, "{r}");
        assert!((d - 49.348_483).abs() < 2e-5, "{d}");
    }

    #[test]
    fn constellations() {
        let nom = |ra, dec| CONSTELLATIONS[constellation(ra, dec)].abr;
        assert_eq!(nom(88.79, 7.41), "Ori"); // Bételgeuse
        assert_eq!(nom(37.95, 89.26), "UMi"); // Polaire
        assert_eq!(nom(10.68, 41.27), "And"); // M31
        assert_eq!(nom(266.4, -29.0), "Sgr"); // centre galactique
        let _ = jour_julien(2000, 1, 1.0);
    }

    #[test]
    fn angles_textes() {
        assert_eq!(hms(101.287_083, 1), "6h 45m 08.9s");
        assert_eq!(dms(-16.716_111, 0, true), "−16° 42′ 58″");
        assert!((lire_angle("6h45m08.9s", false).unwrap() - 101.287_083).abs() < 1e-5);
        assert!((lire_angle("-16°42′58″", false).unwrap() + 16.716_111).abs() < 1e-5);
        assert!((lire_angle("06:45:08.9", true).unwrap() - 101.287_083).abs() < 1e-5);
        assert!((lire_angle("−16:42:58", false).unwrap() + 16.716_111).abs() < 1e-5);
        assert!(lire_angle("abc", false).is_none());
        assert!((lire_angle("48°51′N", false).unwrap() - 48.85).abs() < 1e-9);
        assert!((lire_angle("33°52′ S", false).unwrap() + 33.866_667).abs() < 1e-5);
        assert!((lire_angle("73°34′O", false).unwrap() + 73.566_667).abs() < 1e-5);
        assert!((lire_angle("73.5W", false).unwrap() + 73.5).abs() < 1e-9);
        assert!((lire_angle("2°21′E", false).unwrap() - 2.35).abs() < 1e-9);
        assert!(lire_angle("-2°E", false).is_none());
    }
}
