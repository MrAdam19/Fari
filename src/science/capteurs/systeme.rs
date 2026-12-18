//! Capteurs de l'ordinateur lui-même, lus dans `/sys` : batterie et secteur
//! (`power_supply`), températures (`thermal`, `hwmon`), et sur portables,
//! tablettes et Chromebooks l'accéléromètre, le gyroscope, la boussole, la
//! lumière ambiante (`iio`).

use std::path::{Path, PathBuf};

/// Un capteur : où le lire et comment.
#[derive(Debug, Clone)]
pub struct Capteur {
    /// `batterie.tension`, `thermique.cpu`, `accelerometre.x`…
    pub nom: String,
    pub description: String,
    pub unite: &'static str,
    lecture: Lecture,
}

#[derive(Debug, Clone)]
enum Lecture {
    /// Valeur entière × échelle.
    Simple(PathBuf, f64),
    /// (brut + décalage) × échelle (iio).
    Iio { brut: PathBuf, echelle: Option<PathBuf>, decalage: Option<PathBuf>, facteur: f64 },
}

fn lire_f64(p: &Path) -> Option<f64> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

fn lire_texte(p: &Path) -> String {
    std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default()
}

impl Capteur {
    pub fn lire(&self) -> Option<f64> {
        match &self.lecture {
            Lecture::Simple(p, k) => lire_f64(p).map(|v| v * k),
            Lecture::Iio { brut, echelle, decalage, facteur } => {
                let b = lire_f64(brut)?;
                let e = echelle.as_deref().and_then(lire_f64).unwrap_or(1.0);
                let d = decalage.as_deref().and_then(lire_f64).unwrap_or(0.0);
                Some((b + d) * e * facteur)
            }
        }
    }
}

/// Nom de capteur en minuscules, sans espaces ni tirets.
fn propre(s: &str) -> String {
    let s: String = s.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    s.trim_matches('_').to_string()
}

fn ajouter(v: &mut Vec<Capteur>, nom: String, description: String, unite: &'static str, lecture: Lecture) {
    let mut n = nom.clone();
    let mut k = 2;
    while v.iter().any(|c| c.nom == n) {
        n = format!("{nom}{k}");
        k += 1;
    }
    let c = Capteur { nom: n, description, unite, lecture };
    // Un capteur qui ne se lit pas, ou une température nulle (non fournie), n'est pas gardé.
    match c.lire() {
        Some(x) if x.is_finite() && !(unite == "°C" && x == 0.0) => v.push(c),
        _ => {}
    }
}

fn dossiers(rep: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(rep).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Tous les capteurs lisibles maintenant.
pub fn liste() -> Vec<Capteur> {
    let mut v = Vec::new();
    alimentations(&mut v);
    thermiques(&mut v);
    hwmon(&mut v);
    iio(&mut v);
    v
}

fn alimentations(v: &mut Vec<Capteur>) {
    for d in dossiers("/sys/class/power_supply") {
        let genre = lire_texte(&d.join("type"));
        let base = match genre.as_str() {
            "Battery" => "batterie",
            "Mains" => "secteur",
            "USB" => "usb",
            _ => continue,
        };
        let quoi = match base {
            "batterie" => "batterie",
            "secteur" => "alimentation secteur",
            _ => "alimentation USB",
        };
        let champs: &[(&str, &str, &str, &'static str, f64)] = &[
            ("capacity", "niveau", "niveau de charge", "%", 1.0),
            ("voltage_now", "tension", "tension", "V", 1e-6),
            ("current_now", "courant", "courant", "A", 1e-6),
            ("power_now", "puissance", "puissance", "W", 1e-6),
            ("charge_now", "charge", "charge", "A·h", 1e-6),
            ("charge_counter", "charge", "charge", "A·h", 1e-6),
            ("charge_full", "charge_pleine", "charge à pleine capacité", "A·h", 1e-6),
            ("charge_full_design", "charge_nominale", "charge nominale (neuve)", "A·h", 1e-6),
            ("energy_now", "energie", "énergie", "W·h", 1e-6),
            ("energy_full", "energie_pleine", "énergie à pleine capacité", "W·h", 1e-6),
            ("temp", "temperature", "température", "°C", 0.1),
            ("online", "branche", "branché (1) ou non (0)", "", 1.0),
        ];
        for (fichier, nom, desc, unite, k) in champs {
            let p = d.join(fichier);
            if p.exists() && !(nom == &"charge" && v.iter().any(|c| c.nom == format!("{base}.charge"))) {
                ajouter(v, format!("{base}.{nom}"), format!("{quoi} : {desc}"), unite, Lecture::Simple(p, *k));
            }
        }
    }
}

fn thermiques(v: &mut Vec<Capteur>) {
    for d in dossiers("/sys/class/thermal") {
        let n = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !n.starts_with("thermal_zone") {
            continue;
        }
        let genre = propre(&lire_texte(&d.join("type")));
        let nom = if genre.is_empty() { n.clone() } else { genre.clone() };
        ajouter(v, format!("thermique.{nom}"), format!("température de la zone « {genre} »"), "°C", Lecture::Simple(d.join("temp"), 1e-3));
    }
}

fn hwmon(v: &mut Vec<Capteur>) {
    for d in dossiers("/sys/class/hwmon") {
        let puce = propre(&lire_texte(&d.join("name")));
        let mut fichiers: Vec<String> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
        fichiers.sort();
        for f in fichiers {
            let Some(racine) = f.strip_suffix("_input") else { continue };
            let genres: &[(&str, &str, &'static str, f64)] = &[
                ("temp", "température", "°C", 1e-3),
                ("in", "tension", "V", 1e-3),
                ("curr", "courant", "A", 1e-3),
                ("power", "puissance", "W", 1e-6),
                ("fan", "ventilateur", "tr/min", 1.0),
                ("humidity", "humidité", "%", 1e-3),
            ];
            let Some((prefixe, desc, unite, k)) = genres.iter().find(|g| racine.starts_with(g.0) && racine[g.0.len()..].chars().all(|c| c.is_ascii_digit())) else { continue };
            let etiquette = propre(&lire_texte(&d.join(format!("{racine}_label"))));
            let nom = if etiquette.is_empty() { racine.to_string() } else { etiquette };
            let _ = prefixe;
            ajouter(v, format!("{puce}.{nom}"), format!("{desc} ({puce})"), unite, Lecture::Simple(d.join(&f), *k));
        }
    }
}

fn iio(v: &mut Vec<Capteur>) {
    for d in dossiers("/sys/bus/iio/devices") {
        let nom_app = lire_texte(&d.join("name"));
        let mut fichiers: Vec<String> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
        fichiers.sort();
        // (préfixe iio, nom, description, unité, facteur vers l'unité)
        let genres: &[(&str, &str, &str, &'static str, f64)] = &[
            ("in_accel", "accelerometre", "accélération", "m/s²", 1.0),
            ("in_anglvel", "gyroscope", "vitesse angulaire", "rad/s", 1.0),
            // Le champ magnétique est donné en gauss.
            ("in_magn", "magnetometre", "champ magnétique", "T", 1e-4),
            ("in_illuminance", "lumiere", "éclairement", "lx", 1.0),
            ("in_pressure", "pression", "pression", "kPa", 1.0),
            ("in_temp", "temperature", "température", "°C", 1e-3),
            ("in_humidityrelative", "humidite", "humidité relative", "%", 1e-3),
            ("in_proximity", "proximite", "proximité (valeur brute)", "", 1.0),
        ];
        for f in &fichiers {
            let (racine, brut) = if let Some(r) = f.strip_suffix("_raw") {
                (r, true)
            } else if let Some(r) = f.strip_suffix("_input") {
                (r, false)
            } else {
                continue;
            };
            let Some((prefixe, nom, desc, unite, facteur)) = genres.iter().find(|g| racine == g.0 || racine.starts_with(&format!("{}_", g.0))) else { continue };
            // Une valeur déjà convertie (_input) l'emporte sur la brute.
            if brut && fichiers.contains(&format!("{racine}_input")) {
                continue;
            }
            let axe = racine[prefixe.len()..].trim_start_matches('_');
            let nom_complet = if axe.is_empty() { (*nom).to_string() } else { format!("{nom}.{}", propre(axe)) };
            let echelle = [format!("{racine}_scale"), format!("{prefixe}_scale")].into_iter().map(|s| d.join(s)).find(|p| p.exists());
            let decalage = [format!("{racine}_offset"), format!("{prefixe}_offset")].into_iter().map(|s| d.join(s)).find(|p| p.exists());
            let lecture = if brut {
                Lecture::Iio { brut: d.join(f), echelle, decalage, facteur: *facteur }
            } else {
                Lecture::Simple(d.join(f), *facteur)
            };
            let description = if axe.is_empty() { format!("{desc} ({nom_app})") } else { format!("{desc} selon {axe} ({nom_app})") };
            ajouter(v, nom_complet, description, unite, lecture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_propres_et_lecture() {
        assert_eq!(propre("x86_pkg_temp"), "x86_pkg_temp");
        assert_eq!(propre(" Core 0 "), "core_0");
        // Sur toute machine : la liste se lit sans erreur et chaque capteur se relit.
        for c in liste() {
            assert!(c.lire().is_some(), "{}", c.nom);
            assert!(!c.nom.is_empty());
        }
    }
}
