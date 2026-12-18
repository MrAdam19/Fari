//! Temps astronomique : jour julien, calendriers, ΔT, fuseaux horaires,
//! temps sidéral.

use super::donnees::{self, Fuseau, Regle, FUSEAUX, VILLES};
use crate::science::normaliser_espaces;

pub const J2000: f64 = 2_451_545.0;

/// Jour julien d'une date du calendrier (grégorien depuis le 15 octobre
/// 1582, julien avant), `j` comptant la fraction du jour (Meeus, ch. 7).
pub fn jour_julien(a: i64, m: u32, j: f64) -> f64 {
    let (mut y, mut mo) = (a as f64, m as f64);
    if m <= 2 {
        y -= 1.0;
        mo += 12.0;
    }
    let gregorien = a > 1582 || (a == 1582 && (m > 10 || (m == 10 && j >= 15.0)));
    let b = if gregorien {
        let aa = (y / 100.0).floor();
        2.0 - aa + (aa / 4.0).floor()
    } else {
        0.0
    };
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (mo + 1.0)).floor() + j + b - 1524.5
}

/// Date du calendrier d'un jour julien : année, mois, jour (avec fraction).
pub fn calendrier(jd: f64) -> (i64, u32, f64) {
    let jd = jd + 0.5;
    let z = jd.floor();
    let f = jd - z;
    let a = if z < 2_299_161.0 {
        z
    } else {
        let al = ((z - 1_867_216.25) / 36_524.25).floor();
        z + 1.0 + al - (al / 4.0).floor()
    };
    let b = a + 1524.0;
    let c = ((b - 122.1) / 365.25).floor();
    let d = (365.25 * c).floor();
    let e = ((b - d) / 30.6001).floor();
    let jour = b - d - (30.6001 * e).floor() + f;
    let mois = if e < 14.0 { e - 1.0 } else { e - 13.0 };
    let annee = if mois > 2.0 { c - 4716.0 } else { c - 4715.0 };
    (annee as i64, mois as u32, jour)
}

/// Composantes d'un instant, arrondi à la seconde (ou à la minute).
pub fn composantes(jd: f64, a_la_minute: bool) -> (i64, u32, u32, u32, u32, u32) {
    let pas = if a_la_minute { 1440.0 } else { 86_400.0 };
    let jd = ((jd + 0.5) * pas).round() / pas - 0.5;
    let (a, m, j) = calendrier(jd);
    let jour = j.floor();
    let s = ((j - jour) * 86_400.0).round() as u32;
    (a, m, jour as u32, s / 3600, s / 60 % 60, s % 60)
}

/// Jour de la semaine (0 = dimanche).
pub fn jour_semaine(jd: f64) -> u32 {
    ((jd + 1.5).floor() as i64).rem_euclid(7) as u32
}

pub fn jours_du_mois(a: i64, m: u32) -> u32 {
    let suivant = if m == 12 { jour_julien(a + 1, 1, 1.0) } else { jour_julien(a, m + 1, 1.0) };
    (suivant - jour_julien(a, m, 1.0)).round() as u32
}

/// Année décimale d'un jour julien.
pub fn annee_decimale(jd: f64) -> f64 {
    2000.0 + (jd - J2000) / 365.25
}

// ─── ΔT = TT − UT ─────────────────────────────────────────────────────────

/// Polynômes d'Espenak et Meeus (NASA, 2006), corrigés pour l'accélération
/// séculaire de la Lune d'ELP-2000/82 avant 1955.
fn delta_t_polynome(y: f64) -> f64 {
    let dt = if y < -500.0 {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    } else if y < 500.0 {
        let u = y / 100.0;
        10583.6 - 1014.41 * u + 33.78311 * u.powi(2) - 5.952053 * u.powi(3) - 0.1798452 * u.powi(4)
            + 0.022174192 * u.powi(5) + 0.0090316521 * u.powi(6)
    } else if y < 1600.0 {
        let u = (y - 1000.0) / 100.0;
        1574.2 - 556.01 * u + 71.23472 * u.powi(2) + 0.319781 * u.powi(3) - 0.8503463 * u.powi(4)
            - 0.005050998 * u.powi(5) + 0.0083572073 * u.powi(6)
    } else if y < 1700.0 {
        let t = y - 1600.0;
        120.0 - 0.9808 * t - 0.01532 * t * t + t.powi(3) / 7129.0
    } else if y < 1800.0 {
        let t = y - 1700.0;
        8.83 + 0.1603 * t - 0.0059285 * t * t + 0.00013336 * t.powi(3) - t.powi(4) / 1_174_000.0
    } else if y < 1860.0 {
        let t = y - 1800.0;
        13.72 - 0.332447 * t + 0.0068612 * t * t + 0.0041116 * t.powi(3) - 0.00037436 * t.powi(4)
            + 0.0000121272 * t.powi(5) - 0.0000001699 * t.powi(6) + 0.000000000875 * t.powi(7)
    } else if y < 1900.0 {
        let t = y - 1860.0;
        7.62 + 0.5737 * t - 0.251754 * t * t + 0.01680668 * t.powi(3) - 0.0004473624 * t.powi(4) + t.powi(5) / 233_174.0
    } else if y < 1920.0 {
        let t = y - 1900.0;
        -2.79 + 1.494119 * t - 0.0598939 * t * t + 0.0061966 * t.powi(3) - 0.000197 * t.powi(4)
    } else if y < 1941.0 {
        let t = y - 1920.0;
        21.20 + 0.84493 * t - 0.076100 * t * t + 0.0020936 * t.powi(3)
    } else if y < 1961.0 {
        let t = y - 1950.0;
        29.07 + 0.407 * t - t * t / 233.0 + t.powi(3) / 2547.0
    } else if y < 1986.0 {
        let t = y - 1975.0;
        45.45 + 1.067 * t - t * t / 260.0 - t.powi(3) / 718.0
    } else if y < 2005.0 {
        let t = y - 2000.0;
        63.86 + 0.3345 * t - 0.060374 * t * t + 0.0017275 * t.powi(3) + 0.000651814 * t.powi(4) + 0.00002373599 * t.powi(5)
    } else if y < 2050.0 {
        let t = y - 2000.0;
        62.92 + 0.32217 * t + 0.005589 * t * t
    } else if y < 2150.0 {
        -20.0 + 32.0 * ((y - 1820.0) / 100.0).powi(2) - 0.5628 * (2150.0 - y)
    } else {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    };
    if y < 1955.0 {
        dt - 0.000012932 * (y - 1955.0).powi(2)
    } else {
        dt
    }
}

/// ΔT en secondes pour un instant UT : valeurs de l'IERS depuis 1973,
/// polynômes avant, et après la dernière mesure, la tendance des polynômes
/// raccordée à cette mesure.
pub fn delta_t(jd_ut: f64) -> f64 {
    let (a0, m0) = donnees::DELTA_T_DEBUT;
    let t = &donnees::DELTA_T;
    let (a, m, j) = calendrier(jd_ut);
    let mois = (a - a0 as i64) as f64 * 12.0 + (m as f64 - m0 as f64) + (j - 1.0) / jours_du_mois(a, m) as f64;
    if mois < 0.0 {
        return delta_t_polynome(annee_decimale(jd_ut));
    }
    let n = t.len();
    if mois <= (n - 1) as f64 {
        let i = (mois.floor() as usize).min(n - 2);
        let f = mois - i as f64;
        return t[i] * (1.0 - f) + t[i + 1] * f;
    }
    let y_fin = a0 as f64 + (m0 as f64 - 1.0 + (n - 1) as f64) / 12.0;
    let y = annee_decimale(jd_ut);
    t[n - 1] + delta_t_polynome(y) - delta_t_polynome(y_fin)
}

/// Temps terrestre (jour julien des éphémérides) d'un instant UT.
pub fn jde(jd_ut: f64) -> f64 {
    jd_ut + delta_t(jd_ut) / 86_400.0
}

/// Instant UT d'un temps terrestre.
pub fn ut_de_tt(jde: f64) -> f64 {
    let mut jd = jde - delta_t(jde) / 86_400.0;
    jd = jde - delta_t(jd) / 86_400.0;
    jd
}

// ─── Fuseaux horaires ─────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    Utc,
    /// Décalage fixe, en minutes.
    Fixe(i32),
    Nommee(&'static Fuseau),
    /// Heure de la machine.
    Locale,
}

/// Jour julien (0 h UT) du n-ième jour de semaine `js` (0 = dimanche) du
/// mois ; n = −1 : le dernier.
fn jour_du_mois(a: i64, m: u32, js: u32, n: i32) -> f64 {
    if n > 0 {
        let premier = jour_julien(a, m, 1.0);
        let d = (js + 7 - jour_semaine(premier)) % 7;
        premier + d as f64 + 7.0 * (n - 1) as f64
    } else {
        let dernier = jour_julien(a, m, jours_du_mois(a, m) as f64);
        let d = (jour_semaine(dernier) + 7 - js) % 7;
        dernier - d as f64
    }
}

/// L'heure d'été s'applique-t-elle à cet instant UT ?
fn heure_ete(regle: Regle, std: i32, jd: f64) -> bool {
    let (a, _, _) = calendrier(jd);
    let h = |heures: f64| heures / 24.0;
    let off = std as f64 / 1440.0;
    match regle {
        Regle::Aucune => false,
        Regle::Ue => {
            let debut = jour_du_mois(a, 3, 0, -1) + h(1.0);
            let fin = jour_du_mois(a, 10, 0, -1) + h(1.0);
            jd >= debut && jd < fin
        }
        Regle::AmN => {
            let debut = jour_du_mois(a, 3, 0, 2) + h(2.0) - off;
            let fin = jour_du_mois(a, 11, 0, 1) + h(1.0) - off;
            jd >= debut && jd < fin
        }
        Regle::AusSe => {
            let fin = jour_du_mois(a, 4, 0, 1) + h(2.0) - off;
            let debut = jour_du_mois(a, 10, 0, 1) + h(2.0) - off;
            jd < fin || jd >= debut
        }
        Regle::Nz => {
            let fin = jour_du_mois(a, 4, 0, 1) + h(2.0) - off;
            let debut = jour_du_mois(a, 9, 0, -1) + h(2.0) - off;
            jd < fin || jd >= debut
        }
        Regle::Egypte => {
            let debut = jour_du_mois(a, 4, 5, -1) - off;
            let fin = jour_du_mois(a, 10, 4, -1) + 1.0 - h(1.0) - off;
            jd >= debut && jd < fin
        }
    }
}

impl Zone {
    /// Décalage (minutes) à un instant UT.
    pub fn decalage(&self, jd_ut: f64) -> i32 {
        match self {
            Zone::Utc => 0,
            Zone::Fixe(m) => *m,
            Zone::Nommee(f) => f.decalage + if heure_ete(f.regle, f.decalage, jd_ut) { 60 } else { 0 },
            Zone::Locale => {
                use chrono::{Offset, TimeZone};
                let s = ((jd_ut - 2_440_587.5) * 86_400.0).round() as i64;
                chrono::Local.timestamp_opt(s, 0).single().map_or(0, |d| d.offset().fix().local_minus_utc() / 60)
            }
        }
    }

    /// Instant UT d'une heure locale.
    pub fn vers_ut(&self, jd_local: f64) -> f64 {
        let d0 = self.decalage(jd_local) as f64 / 1440.0;
        let d1 = self.decalage(jd_local - d0) as f64 / 1440.0;
        jd_local - d1
    }

    pub fn nom(&self, jd_ut: f64) -> String {
        match self {
            Zone::Utc => "UTC".into(),
            _ => {
                let m = self.decalage(jd_ut);
                if m == 0 {
                    return "UTC".into();
                }
                let s = if m < 0 { '−' } else { '+' };
                let m = m.abs();
                if m % 60 == 0 {
                    format!("UTC{s}{}", m / 60)
                } else {
                    format!("UTC{s}{}:{:02}", m / 60, m % 60)
                }
            }
        }
    }
}

pub fn fuseau_nomme(nom: &str) -> Option<&'static Fuseau> {
    let n = nom.trim().to_lowercase();
    FUSEAUX.iter().find(|f| f.nom.to_lowercase() == n)
}

pub fn ville(nom: &str) -> Option<&'static donnees::Ville> {
    let n = normaliser_espaces(nom);
    VILLES.iter().find(|v| normaliser_espaces(v.nom) == n)
        .or_else(|| VILLES.iter().find(|v| normaliser_espaces(v.nom).split(' ').next() == Some(n.as_str()) && n.len() > 3))
}

/// Zone décrite par un texte : « UTC », « local », « +02:00 », « UTC−5 »,
/// « Europe/Paris » ou un nom de ville.
pub fn zone(texte: &str) -> Result<Zone, String> {
    let t = texte.trim();
    let n = normaliser_espaces(t);
    if matches!(n.as_str(), "utc" | "tu" | "z" | "gmt" | "temps universel") {
        return Ok(Zone::Utc);
    }
    if matches!(n.as_str(), "local" | "locale" | "heure locale" | "machine") {
        return Ok(Zone::Locale);
    }
    let reste = t.strip_prefix("UTC").or_else(|| t.strip_prefix("utc")).or_else(|| t.strip_prefix("GMT")).unwrap_or(t).trim();
    if let Some(m) = decalage_texte(reste) {
        return Ok(Zone::Fixe(m));
    }
    if let Some(f) = fuseau_nomme(t) {
        return Ok(Zone::Nommee(f));
    }
    if let Some(v) = ville(t) {
        return Ok(Zone::Nommee(fuseau_nomme(v.fuseau).expect("fuseau des villes")));
    }
    Err(format!("fuseau « {t} » inconnu (exemples : \"UTC\", \"+02:00\", \"Europe/Paris\", \"Montréal\", \"local\")"))
}

/// « +2 », « −03:30 », « +0530 » → minutes.
fn decalage_texte(t: &str) -> Option<i32> {
    let t = t.replace('−', "-");
    let (signe, corps) = match t.chars().next()? {
        '+' => (1, &t[1..]),
        '-' => (-1, &t[1..]),
        _ => return None,
    };
    let (h, m) = if let Some((h, m)) = corps.split_once(':') {
        (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?)
    } else if corps.len() == 4 && corps.chars().all(|c| c.is_ascii_digit()) {
        (corps[..2].parse().ok()?, corps[2..].parse().ok()?)
    } else {
        (corps.parse::<i32>().ok()?, 0)
    };
    if h > 14 || m >= 60 {
        return None;
    }
    Some(signe * (h * 60 + m))
}

// ─── Lecture et écriture des dates ────────────────────────────────────────

/// Instant lu dans un texte. `Ok((jd_ut, heure_donnee))` ; une date sans
/// heure désigne minuit dans la zone.
pub fn lire_date(texte: &str, defaut: &Zone) -> Result<(f64, bool), String> {
    let t = texte.trim();
    let mauvais = || format!("date « {t} » illisible (exemples : \"2026-08-12\", \"2026-08-12 18:30\", \"2026-08-12T16:30:00Z\")");
    let (corps, zone_texte) = separer_zone(t);
    let zone_lue = match zone_texte {
        Some(z) => zone(&z).map_err(|_| mauvais())?,
        None => *defaut,
    };
    let (date, heure) = match corps.split_once(['T', ' ']) {
        Some((d, h)) => (d.trim(), Some(h.trim())),
        None => (corps.trim(), None),
    };
    let (neg, date) = match date.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, date),
    };
    let p: Vec<&str> = date.split('-').collect();
    if p.len() != 3 {
        return Err(mauvais());
    }
    let mut a: i64 = p[0].parse().map_err(|_| mauvais())?;
    if neg {
        a = -a;
    }
    let m: u32 = p[1].parse().map_err(|_| mauvais())?;
    let j: u32 = p[2].parse().map_err(|_| mauvais())?;
    if !(1..=12).contains(&m) || j < 1 || j > jours_du_mois(a, m) {
        return Err(format!("date « {t} » impossible"));
    }
    let mut frac = 0.0;
    if let Some(h) = heure.filter(|h| !h.is_empty()) {
        let q: Vec<&str> = h.split(':').collect();
        if q.is_empty() || q.len() > 3 {
            return Err(mauvais());
        }
        let hh: f64 = q[0].parse().map_err(|_| mauvais())?;
        let mm: f64 = q.get(1).map_or(Ok(0.0), |x| x.parse()).map_err(|_| mauvais())?;
        let ss: f64 = q.get(2).map_or(Ok(0.0), |x| x.replace(',', ".").parse()).map_err(|_| mauvais())?;
        if !(0.0..=24.0).contains(&hh) || !(0.0..60.0).contains(&mm) || !(0.0..61.0).contains(&ss) {
            return Err(format!("heure « {h} » impossible"));
        }
        frac = (hh + mm / 60.0 + ss / 3600.0) / 24.0;
    }
    let local = jour_julien(a, m, j as f64 + frac);
    Ok((zone_lue.vers_ut(local), heure.is_some()))
}

/// Sépare un suffixe de zone : « Z », « UTC », « +02:00 », « UTC+2 ».
fn separer_zone(t: &str) -> (String, Option<String>) {
    let t = t.trim();
    if let Some(c) = t.strip_suffix('Z') {
        if c.contains(':') || c.contains('T') {
            return (c.to_string(), Some("UTC".into()));
        }
    }
    for suffixe in [" UTC", " TU", " GMT"] {
        if let Some(c) = t.strip_suffix(suffixe) {
            return (c.to_string(), Some("UTC".into()));
        }
    }
    if let Some(i) = t.rfind(" UTC").or_else(|| t.rfind(" GMT")) {
        return (t[..i].to_string(), Some(t[i + 1..].to_string()));
    }
    // Décalage collé à l'heure : 18:30+02:00, 18:30-05
    if let Some(pos_heure) = t.find([' ', 'T']) {
        let h = &t[pos_heure + 1..];
        if let Some(i) = h.rfind(['+', '-', '−']) {
            let z = &h[i..];
            if decalage_texte(z).is_some() {
                return (t[..pos_heure + 1 + i].trim().to_string(), Some(z.to_string()));
            }
        }
    }
    (t.to_string(), None)
}

/// « 2026-08-12 18:30:05 » dans la zone (à la minute si demandé).
pub fn ecrire_date(jd_ut: f64, zone: &Zone, a_la_minute: bool) -> String {
    let local = jd_ut + zone.decalage(jd_ut) as f64 / 1440.0;
    let (a, m, j, h, mi, s) = composantes(local, a_la_minute);
    let an = if a < 0 { format!("-{:04}", -a) } else { format!("{a:04}") };
    if a_la_minute {
        format!("{an}-{m:02}-{j:02} {h:02}:{mi:02}")
    } else {
        format!("{an}-{m:02}-{j:02} {h:02}:{mi:02}:{s:02}")
    }
}

pub fn ecrire_jour(jd_ut: f64, zone: &Zone) -> String {
    let local = jd_ut + zone.decalage(jd_ut) as f64 / 1440.0;
    let (a, m, j) = calendrier(local);
    format!("{a:04}-{m:02}-{:02}", j.floor() as u32)
}

/// Minuit local (en UT) du jour qui contient l'instant.
pub fn minuit_local(jd_ut: f64, zone: &Zone) -> f64 {
    let local = jd_ut + zone.decalage(jd_ut) as f64 / 1440.0;
    let minuit = (local - 0.5).floor() + 0.5;
    zone.vers_ut(minuit)
}

pub fn maintenant() -> f64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    2_440_587.5 + d / 86_400.0
}

// ─── Temps sidéral ────────────────────────────────────────────────────────

/// Temps sidéral moyen de Greenwich (°), Meeus 12.4.
pub fn sideral_moyen(jd_ut: f64) -> f64 {
    let t = (jd_ut - J2000) / 36_525.0;
    (280.460_618_37 + 360.985_647_366_29 * (jd_ut - J2000) + 0.000_387_933 * t * t - t * t * t / 38_710_000.0).rem_euclid(360.0)
}

/// Temps sidéral apparent de Greenwich (°) : avec l'équation des équinoxes.
pub fn sideral_apparent(jd_ut: f64) -> f64 {
    let jde = jde(jd_ut);
    let (dpsi, _) = super::coord::nutation(jde);
    let eps = super::coord::obliquite_vraie(jde);
    (sideral_moyen(jd_ut) + dpsi * eps.to_radians().cos()).rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jours_juliens() {
        // Meeus, ex. 7.a, 7.b et table 7.A
        assert_eq!(jour_julien(1957, 10, 4.81), 2_436_116.31);
        assert_eq!(jour_julien(333, 1, 27.5), 1_842_713.0);
        assert_eq!(jour_julien(2000, 1, 1.5), 2_451_545.0);
        assert_eq!(jour_julien(1582, 10, 15.0), 2_299_160.5);
        assert_eq!(jour_julien(1582, 10, 4.0), 2_299_159.5);
        assert_eq!(jour_julien(-1000, 7, 12.5), 1_356_001.0);
        let (a, m, j) = calendrier(2_436_116.31);
        assert_eq!((a, m), (1957, 10));
        assert!((j - 4.81).abs() < 1e-6);
        assert_eq!(calendrier(1_842_713.0), (333, 1, 27.5));
        assert_eq!(jour_semaine(jour_julien(1954, 6, 30.0)), 3);
    }

    #[test]
    fn delta_t_connu() {
        // 2000-01-01 : 63,83 s ; 2017-01-01 (IERS) : 68,59 s
        assert!((delta_t(jour_julien(2000, 1, 1.0)) - 63.83).abs() < 0.05);
        assert!((delta_t(jour_julien(2017, 1, 1.0)) - 68.59).abs() < 0.05);
        // Avant 1973 : polynômes (1900 : −2,79 s, corrigé d'ELP)
        assert!((delta_t(jour_julien(1900, 1, 1.0)) + 2.79 + 0.000012932 * 55.0f64.powi(2)).abs() < 0.05);
        // Continuité au bout des mesures
        let fin = jour_julien(2026, 11, 1.0);
        assert!((delta_t(fin + 31.0) - delta_t(fin)).abs() < 0.2);
    }

    #[test]
    fn fuseaux_et_heure_ete() {
        let paris = Zone::Nommee(fuseau_nomme("Europe/Paris").unwrap());
        assert_eq!(paris.decalage(jour_julien(2026, 1, 15.0)), 60);
        assert_eq!(paris.decalage(jour_julien(2026, 7, 15.0)), 120);
        // Passage : 29 mars 2026 à 1 h UTC
        assert_eq!(paris.decalage(jour_julien(2026, 3, 29.0) + 0.9 / 24.0), 60);
        assert_eq!(paris.decalage(jour_julien(2026, 3, 29.0) + 1.1 / 24.0), 120);
        let ny = Zone::Nommee(fuseau_nomme("America/New_York").unwrap());
        // 8 mars 2026 à 2 h EST = 7 h UTC
        assert_eq!(ny.decalage(jour_julien(2026, 3, 8.0) + 6.9 / 24.0), -300);
        assert_eq!(ny.decalage(jour_julien(2026, 3, 8.0) + 7.1 / 24.0), -240);
        let syd = Zone::Nommee(fuseau_nomme("Australia/Sydney").unwrap());
        assert_eq!(syd.decalage(jour_julien(2026, 1, 15.0)), 660);
        assert_eq!(syd.decalage(jour_julien(2026, 7, 15.0)), 600);
        assert_eq!(zone("+05:30").unwrap(), Zone::Fixe(330));
        assert_eq!(zone("UTC−3").unwrap(), Zone::Fixe(-180));
        assert_eq!(zone("Montréal").unwrap(), Zone::Nommee(fuseau_nomme("America/Toronto").unwrap()));
    }

    #[test]
    fn lecture_ecriture() {
        let paris = zone("Paris").unwrap();
        let (jd, h) = lire_date("2026-08-12 20:00", &paris).unwrap();
        assert!(h);
        assert_eq!(ecrire_date(jd, &Zone::Utc, false), "2026-08-12 18:00:00");
        let (jd2, _) = lire_date("2026-08-12T18:00:00Z", &paris).unwrap();
        assert!((jd - jd2).abs() < 1e-9);
        let (jd3, _) = lire_date("2026-08-12 13:00-05:00", &Zone::Utc).unwrap();
        assert!((jd - jd3).abs() < 1e-9);
        assert!(lire_date("2026-02-30", &Zone::Utc).is_err());
        assert_eq!(ecrire_date(J2000, &Zone::Utc, true), "2000-01-01 12:00");
    }

    #[test]
    fn temps_sideral() {
        // Meeus, ex. 12.a et 12.b
        let jd = jour_julien(1987, 4, 10.0);
        assert!((sideral_moyen(jd) - (13.0 + 10.0 / 60.0 + 46.3668 / 3600.0) * 15.0).abs() < 1e-5);
        let jd = jour_julien(1987, 4, 10.0) + (19.0 + 21.0 / 60.0) / 24.0;
        assert!((sideral_moyen(jd) - 128.737_873_4).abs() < 1e-5);
    }
}
