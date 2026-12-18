//! Radioactivité : demi-vies et modes de désintégration (NUBASE2020),
//! équations de désintégration, énergie libérée, chaînes de
//! désintégration, isomères nucléaires.

use super::element::{self, exposant, indice, MEV_PAR_U};
use super::tables::{DEMI_VIES, ISOMERES};

/// Masse de l'électron (u), CODATA 2022.
pub const MASSE_ELECTRON_U: f64 = 5.485_799_090_441e-4;
/// Année de NUBASE (365,2422 jours), en secondes.
pub const AN_NUBASE: f64 = 31_556_926.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noyau {
    pub z: u8,
    pub a: u16,
    /// ' ' : état fondamental ; 'm', 'n' : isomères.
    pub iso: char,
}

pub type Modes = &'static [(&'static str, f64, &'static str)];

pub struct Donnees {
    /// Demi-vie (s) : infinie si stable, NaN si inconnue.
    pub demi_vie: f64,
    pub incertitude: f64,
    pub approchee: bool,
    pub borne: &'static str,
    pub modes: Modes,
    /// Énergie d'excitation d'un isomère (keV).
    pub excitation: f64,
}

pub fn donnees(n: Noyau) -> Option<Donnees> {
    if n.iso == ' ' {
        let i = DEMI_VIES.binary_search_by_key(&(n.z, n.a), |d| (d.0, d.1)).ok()?;
        let d = &DEMI_VIES[i];
        Some(Donnees { demi_vie: d.2, incertitude: d.3, approchee: d.4, borne: d.5, modes: d.6, excitation: 0.0 })
    } else {
        let d = ISOMERES.iter().find(|d| d.0 == n.z && d.1 == n.a && d.2 == n.iso)?;
        Some(Donnees { demi_vie: d.4, incertitude: d.5, approchee: d.6, borne: d.7, modes: d.8, excitation: d.3 })
    }
}

pub fn existe(n: Noyau) -> bool {
    donnees(n).is_some() || (n.iso == ' ' && element::nucleide(n.z, n.a).is_some())
}

pub fn stable(n: Noyau) -> bool {
    donnees(n).is_some_and(|d| d.demi_vie.is_infinite())
}

/// « ²³⁸₉₂U », « ⁹⁹ᵐ₄₃Tc » (notation complète) ou « ²³⁸U » (`avec_z` faux).
pub fn ecrire(n: Noyau, avec_z: bool) -> String {
    let sym = element::par_z(n.z as u32).map_or("?", |e| e.sym);
    let iso = match n.iso {
        'm' => "ᵐ",
        'n' => "ⁿ",
        _ => "",
    };
    if avec_z {
        format!("{}{iso}{}{sym}", exposant(n.a as i64), indice(n.z as u64))
    } else {
        format!("{}{iso}{sym}", exposant(n.a as i64))
    }
}

/// « carbone 14 », « technétium 99m ».
pub fn nom(n: Noyau) -> String {
    let e = element::par_z(n.z as u32).map_or("?", |e| e.nom);
    let iso = if n.iso == ' ' { String::new() } else { n.iso.to_string() };
    format!("{e} {}{iso}", n.a)
}

pub fn nom_mode(code: &str) -> String {
    match code {
        "A" => "α".into(),
        "B-" => "β⁻".into(),
        "B+" | "e+" => "β⁺".into(),
        "EC" => "capture électronique".into(),
        "IT" => "transition isomérique".into(),
        "SF" => "fission spontanée".into(),
        "p" => "émission d'un proton".into(),
        "2p" => "émission de deux protons".into(),
        "3p" => "émission de trois protons".into(),
        "n" => "émission d'un neutron".into(),
        "2n" => "émission de deux neutrons".into(),
        "B-n" => "β⁻ suivie d'un neutron".into(),
        "B-2n" => "β⁻ suivie de deux neutrons".into(),
        "B-3n" => "β⁻ suivie de trois neutrons".into(),
        "B-p" => "β⁻ suivie d'un proton".into(),
        "B-d" => "β⁻ suivie d'un deutéron".into(),
        "B-t" => "β⁻ suivie d'un triton".into(),
        "B+p" | "ECp" => "β⁺ suivie d'un proton".into(),
        "B+2p" | "EC2p" => "β⁺ suivie de deux protons".into(),
        "B+3p" => "β⁺ suivie de trois protons".into(),
        "B+A" | "ECA" => "β⁺ suivie d'une particule α".into(),
        "B-A" => "β⁻ suivie d'une particule α".into(),
        "B+SF" | "ECSF" | "ECF" => "β⁺ suivie d'une fission".into(),
        "B-SF" => "β⁻ suivie d'une fission".into(),
        "2B-" => "double β⁻".into(),
        "2B+" => "double β⁺".into(),
        "2EC" => "double capture électronique".into(),
        c => match amas(c) {
            Some((z, a)) => format!("émission d'un noyau de {} {a}", element::par_z(z as u32).map_or("?", |e| e.nom)),
            None => c.into(),
        },
    }
}

/// Radioactivité « en amas » : `14C` → (6, 14).
fn amas(code: &str) -> Option<(u8, u16)> {
    let k = code.chars().take_while(|c| c.is_ascii_digit()).count();
    if k == 0 {
        return None;
    }
    let a: u16 = code[..k].parse().ok()?;
    let e = element::par_symbole(&code[k..])?;
    Some((e.z, a))
}

/// (ΔZ, ΔA) d'un mode ; `None` pour la fission.
pub fn variation(code: &str) -> Option<(i32, i32)> {
    Some(match code {
        "A" => (-2, -4),
        "B-" => (1, 0),
        "B+" | "e+" | "EC" => (-1, 0),
        "IT" => (0, 0),
        "p" => (-1, -1),
        "2p" => (-2, -2),
        "3p" => (-3, -3),
        "n" => (0, -1),
        "2n" => (0, -2),
        "B-n" => (1, -1),
        "B-2n" => (1, -2),
        "B-3n" => (1, -3),
        "B-p" => (0, -1),
        "B-d" => (0, -2),
        "B-t" => (0, -3),
        "B+p" | "ECp" => (-2, -1),
        "B+2p" | "EC2p" => (-3, -2),
        "B+3p" => (-4, -3),
        "B+A" | "ECA" => (-3, -4),
        "B-A" => (-1, -4),
        "2B-" => (2, 0),
        "2B+" | "2EC" => (-2, 0),
        c => {
            let (z, a) = amas(c)?;
            (-(z as i32), -(a as i32))
        }
    })
}

/// Noyau fils d'un mode de désintégration.
pub fn fils(n: Noyau, code: &str) -> Option<Noyau> {
    let (dz, da) = variation(code)?;
    let z = n.z as i32 + dz;
    let a = n.a as i32 + da;
    if z < 0 || a < 1 || z > 118 {
        return None;
    }
    Some(Noyau { z: z as u8, a: a as u16, iso: ' ' })
}

/// Mode principal (plus grande intensité).
pub fn principal(n: Noyau) -> Option<&'static str> {
    let d = donnees(n)?;
    d.modes.iter().max_by(|x, y| {
        let a = if x.1.is_nan() { -1.0 } else { x.1 };
        let b = if y.1.is_nan() { -1.0 } else { y.1 };
        a.total_cmp(&b)
    }).map(|m| m.0)
}

/// Masse atomique (u), isomère compris.
fn masse(n: Noyau) -> Option<f64> {
    let m = element::nucleide(n.z, n.a)?.masse;
    let exc = if n.iso == ' ' { 0.0 } else { donnees(n)?.excitation / 1000.0 / MEV_PAR_U };
    Some(m + exc)
}

/// Énergie libérée (MeV), avec les masses atomiques.
pub fn energie(n: Noyau, code: &str) -> Option<f64> {
    let p = masse(n)?;
    if code == "IT" {
        return donnees(n).map(|d| d.excitation / 1000.0);
    }
    let f = fils(n, code)?;
    let d = masse(f)?;
    let me = MASSE_ELECTRON_U;
    let mh = element::nucleide(1, 1)?.masse;
    let mn = element::MASSE_NEUTRON_U;
    let mhe = element::nucleide(2, 4)?.masse;
    let dm = match code {
        "A" => p - d - mhe,
        "B-" | "EC" | "2B-" | "2EC" => p - d,
        "B+" | "e+" => p - d - 2.0 * me,
        "2B+" => p - d - 4.0 * me,
        "n" => p - d - mn,
        "2n" => p - d - 2.0 * mn,
        "p" => p - d - mh,
        "2p" => p - d - 2.0 * mh,
        "B-n" => p - d - mn,
        c => {
            let (z, a) = amas(c)?;
            p - d - element::nucleide(z, a)?.masse
        }
    };
    Some(dm * MEV_PAR_U)
}

/// Équation de désintégration en notation ᴬ_Z X.
pub fn equation(n: Noyau, code: &str) -> Option<String> {
    let parent = ecrire(n, true);
    if code == "SF" {
        return Some(format!("{parent} → fragments de fission + neutrons"));
    }
    let f = fils(n, code)?;
    let fille = ecrire(f, true);
    let e = "⁰₋₁e";
    let positon = "⁰₊₁e";
    Some(match code {
        "A" => format!("{parent} → {fille} + ⁴₂He"),
        "B-" => format!("{parent} → {fille} + {e} + ν̄ₑ"),
        "B+" | "e+" => format!("{parent} → {fille} + {positon} + νₑ"),
        "EC" => format!("{parent} + {e} → {fille} + νₑ"),
        "IT" => format!("{parent} → {fille} + γ"),
        "n" => format!("{parent} → {fille} + ¹₀n"),
        "2n" => format!("{parent} → {fille} + 2 ¹₀n"),
        "p" => format!("{parent} → {fille} + ¹₁p"),
        "2p" => format!("{parent} → {fille} + 2 ¹₁p"),
        "B-n" => format!("{parent} → {fille} + {e} + ν̄ₑ + ¹₀n"),
        "2B-" => format!("{parent} → {fille} + 2 {e} + 2 ν̄ₑ"),
        "2B+" => format!("{parent} → {fille} + 2 {positon} + 2 νₑ"),
        "2EC" => format!("{parent} + 2 {e} → {fille} + 2 νₑ"),
        c => match amas(c) {
            Some((z, a)) => format!("{parent} → {fille} + {}", ecrire(Noyau { z, a, iso: ' ' }, true)),
            None => format!("{parent} → {fille} ({})", nom_mode(c)),
        },
    })
}

/// Chaîne de désintégration, en suivant le mode principal, jusqu'à un
/// noyau stable : (noyau, mode qui le transforme).
pub fn chaine(n: Noyau) -> Vec<(Noyau, Option<&'static str>)> {
    let mut v = Vec::new();
    let mut x = n;
    for _ in 0..80 {
        let mode = if stable(x) { None } else { principal(x) };
        v.push((x, mode));
        match mode.and_then(|m| fils(x, m)) {
            Some(f) => x = f,
            None => break,
        }
    }
    v
}

/// Lecture : « U-238 », « 238U », « Tc-99m », « ⁹⁹ᵐTc », « technétium 99m ».
pub fn lire(texte: &str) -> Option<Noyau> {
    let t = texte.trim();
    let (base, iso) = if let Some(b) = t.strip_suffix(['m', 'n']).filter(|b| b.ends_with(|c: char| c.is_ascii_digit())) {
        (b.to_string(), t.chars().last().unwrap_or(' '))
    } else if t.contains('ᵐ') {
        (t.replace('ᵐ', ""), 'm')
    } else {
        (t.to_string(), ' ')
    };
    // « 99mTc »
    let base = if iso == ' ' {
        let k = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if k > 0 && t[k..].starts_with(['m', 'n']) && t[k + 1..].starts_with(|c: char| c.is_uppercase()) {
            let iso2 = t[k..].chars().next().unwrap_or(' ');
            let b = format!("{}{}", &t[..k], &t[k + 1..]);
            let (e, a) = element::lire_nucleide(&b)?;
            return Some(Noyau { z: e.z, a, iso: iso2 });
        }
        base
    } else {
        base
    };
    let (e, a) = element::lire_nucleide(&base)?;
    Some(Noyau { z: e.z, a, iso })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(t: &str) -> Noyau {
        lire(t).unwrap_or_else(|| panic!("{t}"))
    }

    #[test]
    fn desintegrations() {
        assert_eq!(principal(n("C-14")), Some("B-"));
        assert_eq!(equation(n("C-14"), "B-").unwrap(), "¹⁴₆C → ¹⁴₇N + ⁰₋₁e + ν̄ₑ");
        assert_eq!(equation(n("U-238"), "A").unwrap(), "²³⁸₉₂U → ²³⁴₉₀Th + ⁴₂He");
        let q = energie(n("U-238"), "A").unwrap();
        assert!((q - 4.27).abs() < 0.01, "{q}");
        let q = energie(n("C-14"), "B-").unwrap();
        assert!((q - 0.156).abs() < 0.001, "{q}");
        let d = donnees(n("C-14")).unwrap();
        assert!((d.demi_vie / AN_NUBASE - 5700.0).abs() < 1e-6);
        assert!(stable(n("C-12")));
        let tc = n("Tc-99m");
        assert_eq!(tc.iso, 'm');
        assert!((donnees(tc).unwrap().demi_vie / 3600.0 - 6.0066).abs() < 1e-6);
        assert_eq!(n("99mTc"), tc);
        assert_eq!(ecrire(tc, false), "⁹⁹ᵐTc");
        let c = chaine(n("U-238"));
        let fin = c.last().unwrap().0;
        assert_eq!((fin.z, fin.a), (82, 206), "{:?}", c);
        assert_eq!(c.len(), 15, "{:?}", c.iter().map(|x| ecrire(x.0, false)).collect::<Vec<_>>());
    }
}
