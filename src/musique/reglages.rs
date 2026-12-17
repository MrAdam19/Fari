//! Réglages musicaux communs à tout le programme : langue des noms de notes,
//! diapason, tempérament.

use std::sync::RwLock;

#[derive(Clone, Debug)]
pub struct Temperament {
    pub nom: String,
    /// Classe de hauteur de la note de départ (0 = do).
    pub tonique: i32,
    /// Écart en cents de chaque degré chromatique au-dessus de la tonique,
    /// par rapport au tempérament égal.
    pub ecarts: [f64; 12],
}

#[derive(Clone, Debug)]
struct Reglages {
    anglais: bool,
    diapason: f64,
    temperament: Temperament,
}

static REGLAGES: RwLock<Option<Reglages>> = RwLock::new(None);

fn lire<R>(f: impl FnOnce(&Reglages) -> R) -> R {
    let g = REGLAGES.read().unwrap_or_else(|e| e.into_inner());
    match &*g {
        Some(r) => f(r),
        None => f(&defaut()),
    }
}

fn ecrire(f: impl FnOnce(&mut Reglages)) {
    let mut g = REGLAGES.write().unwrap_or_else(|e| e.into_inner());
    let r = g.get_or_insert_with(defaut);
    f(r);
}

fn defaut() -> Reglages {
    Reglages { anglais: false, diapason: 440.0, temperament: egal() }
}

pub fn egal() -> Temperament {
    Temperament { nom: "egal".into(), tonique: 0, ecarts: [0.0; 12] }
}

pub fn anglais() -> bool {
    lire(|r| r.anglais)
}

pub fn regler_anglais(a: bool) {
    ecrire(|r| r.anglais = a);
}

pub fn diapason() -> f64 {
    lire(|r| r.diapason)
}

pub fn regler_diapason(f: f64) {
    ecrire(|r| r.diapason = f);
}

pub fn temperament() -> Temperament {
    lire(|r| r.temperament.clone())
}

pub fn regler_temperament(t: Temperament) {
    ecrire(|r| r.temperament = t);
}

/// Fréquence d'un numéro MIDI de classe `classe` : la 440 (MIDI 69) reste au
/// diapason, les autres notes suivent le tempérament.
pub fn frequence_midi(midi: i32, classe: i32) -> f64 {
    lire(|r| {
        let t = &r.temperament;
        let ecart = |c: i32| t.ecarts[(c - t.tonique).rem_euclid(12) as usize];
        let cents = ecart(classe) - ecart(9);
        r.diapason * 2f64.powf((midi as f64 - 69.0) / 12.0 + cents / 1200.0)
    })
}

/// Rapports (en cents au-dessus de la tonique) des tempéraments connus.
fn cents_absolus(nom: &str) -> Option<[f64; 12]> {
    let ratio = |n: f64, d: f64| 1200.0 * (n / d).log2();
    Some(match nom {
        "egal" | "tempere" | "temperament_egal" | "12_edo" | "12edo" | "equal" => {
            let mut t = [0.0; 12];
            for (i, x) in t.iter_mut().enumerate() { *x = 100.0 * i as f64; }
            t
        }
        "juste" | "naturel" | "zarlino" | "just" | "just_intonation" => [
            0.0, ratio(16.0, 15.0), ratio(9.0, 8.0), ratio(6.0, 5.0), ratio(5.0, 4.0), ratio(4.0, 3.0),
            ratio(45.0, 32.0), ratio(3.0, 2.0), ratio(8.0, 5.0), ratio(5.0, 3.0), ratio(9.0, 5.0), ratio(15.0, 8.0),
        ],
        "pythagoricien" | "pythagore" | "pythagorean" => [
            0.0, ratio(256.0, 243.0), ratio(9.0, 8.0), ratio(32.0, 27.0), ratio(81.0, 64.0), ratio(4.0, 3.0),
            ratio(729.0, 512.0), ratio(3.0, 2.0), ratio(128.0, 81.0), ratio(27.0, 16.0), ratio(16.0, 9.0), ratio(243.0, 128.0),
        ],
        "mesotonique" | "meantone" | "mesotonique_quart_de_comma" => [
            0.0, 76.049, 193.157, 310.265, 386.314, 503.422, 579.471, 696.578, 772.627, 889.735, 1006.843, 1082.892,
        ],
        "werckmeister" | "werckmeister3" | "werckmeister_3" | "werckmeister_iii" => [
            0.0, 90.225, 192.180, 294.135, 390.225, 498.045, 588.270, 696.090, 792.180, 888.270, 996.090, 1092.180,
        ],
        "kirnberger" | "kirnberger3" | "kirnberger_3" | "kirnberger_iii" => [
            0.0, 90.225, 193.157, 294.135, 386.314, 498.045, 590.224, 696.578, 792.180, 889.735, 996.090, 1088.269,
        ],
        "vallotti" => [
            0.0, 94.135, 196.090, 298.045, 392.180, 501.955, 592.180, 698.045, 796.090, 894.135, 1000.0, 1090.225,
        ],
        "young" | "young2" => [
            0.0, 90.225, 196.090, 294.135, 392.180, 498.045, 588.270, 698.045, 792.180, 894.135, 996.090, 1090.225,
        ],
        _ => return None,
    })
}

pub const TEMPERAMENTS: &str = "egal, juste, pythagoricien, mesotonique, werckmeister, kirnberger, vallotti, young";

/// Tempérament nommé, à partir de la tonique `tonique` (classe de hauteur).
/// Les tempéraments historiques sont donnés en do ; la tonique les décale.
pub fn temperament_nomme(nom: &str, tonique: i32) -> Option<Temperament> {
    let cents = cents_absolus(nom)?;
    let mut ecarts = [0.0; 12];
    for (i, e) in ecarts.iter_mut().enumerate() {
        *e = cents[i] - 100.0 * i as f64;
    }
    Some(Temperament { nom: nom.to_string(), tonique: tonique.rem_euclid(12), ecarts })
}

/// Tempérament défini par 12 valeurs en cents (au-dessus de la tonique).
pub fn temperament_cents(cents: &[f64], tonique: i32) -> Option<Temperament> {
    if cents.len() != 12 {
        return None;
    }
    let mut ecarts = [0.0; 12];
    for (i, e) in ecarts.iter_mut().enumerate() {
        *e = cents[i] - cents[0] - 100.0 * i as f64;
    }
    Some(Temperament { nom: "personnalise".into(), tonique: tonique.rem_euclid(12), ecarts })
}

/// Pour les tests : retour aux réglages d'origine.
pub fn reinitialiser() {
    let mut g = REGLAGES.write().unwrap_or_else(|e| e.into_inner());
    *g = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn juste_et_egal() {
        let t = temperament_nomme("juste", 0).unwrap();
        assert!((t.ecarts[7] - 1.955).abs() < 0.001);
        assert!((t.ecarts[4] + 13.686).abs() < 0.001);
        let e = temperament_nomme("egal", 0).unwrap();
        assert!(e.ecarts.iter().all(|x| x.abs() < 1e-9));
    }
}
