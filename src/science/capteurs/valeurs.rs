//! Lecture des lignes qu'envoie un appareil : `23.5`, `23.5,40`,
//! `T=23.5;H=40`, `temp: 23.5 °C`, `T:23.5 H:40.1` (format du traceur série
//! d'Arduino), `9.81 ± 0.02 m/s²`, `nan` (mesure ratée).

use crate::science::api::lire_grandeur;
use crate::science::grandeur::Grandeur;

/// Une valeur lue.
#[derive(Debug, Clone)]
pub enum Champ {
    Entier(i64),
    Reel(f64),
    Grandeur(Grandeur),
    Texte(String),
}

impl Champ {
    /// Valeur et unité (les textes n'en ont pas).
    pub fn grandeur(&self) -> Option<Grandeur> {
        match self {
            Champ::Entier(n) => Some(Grandeur::nombre(*n as f64)),
            Champ::Reel(x) => Some(Grandeur::nombre(*x)),
            Champ::Grandeur(g) => Some(g.clone()),
            Champ::Texte(_) => None,
        }
    }
}

/// Champs d'une ligne : (nom s'il est donné, valeur).
pub fn analyser(ligne: &str) -> Vec<(Option<String>, Champ)> {
    let ligne = ligne.trim().trim_matches('\0');
    if ligne.is_empty() {
        return Vec::new();
    }
    // Séparateur : « ; », tabulation ou « | » d'abord (la virgule est alors
    // décimale), puis la virgule, sinon les espaces.
    let fort = [';', '\t', '|'].into_iter().find(|c| ligne.contains(*c));
    let morceaux: Vec<String> = match fort {
        Some(c) => ligne.split(c).map(str::to_string).collect(),
        None if ligne.contains(',') => ligne.split(',').map(|m| m.replace(',', ".")).collect(),
        None => grouper_espaces(ligne),
    };
    let virgule_decimale = fort.is_some();
    morceaux
        .iter()
        .map(|m| m.trim())
        .filter(|m| !m.is_empty())
        .map(|m| champ(m, virgule_decimale))
        .collect()
}

/// `T=23.5 H=40 °C` → [`T=23.5`, `H=40 °C`] ; `1 2 3` → [`1`, `2`, `3`] ;
/// `23.5 °C 40 %` → [`23.5 °C`, `40 %`].
fn grouper_espaces(ligne: &str) -> Vec<String> {
    let jetons: Vec<&str> = ligne.split_whitespace().collect();
    let mut champs: Vec<String> = Vec::new();
    // Le champ en cours a-t-il déjà sa valeur ?
    let mut a_valeur = false;
    let mut k = 0;
    while k < jetons.len() {
        let j = jetons[k];
        let suivant_egal = jetons.get(k + 1).is_some_and(|s| *s == "=" || *s == ":");
        let nombre = commence_par_nombre(j);
        let incertitude = ["±", "+/-", "+-"].contains(&j) || champs.last().is_some_and(|c| c.ends_with('±') || c.ends_with("+/-"));
        if !nombre && (nom_en_tete(j).is_some() || suivant_egal || j.ends_with('=') || j.ends_with(':')) {
            // Champ nommé : « T=23.5 », « T: 23.5 », « T = 23.5 ».
            let mut c = j.to_string();
            while k + 1 < jetons.len() && (c.ends_with('=') || c.ends_with(':') || jetons[k + 1] == "=" || jetons[k + 1] == ":") {
                k += 1;
                c.push_str(jetons[k]);
            }
            a_valeur = nom_en_tete(&c).is_some_and(|(_, v)| !v.is_empty());
            champs.push(c);
        } else if champs.is_empty() || (nombre && a_valeur && !incertitude) {
            champs.push(j.to_string());
            a_valeur = nombre;
        } else {
            // Valeur d'un nom, incertitude ou unité : dans le champ en cours.
            let c = champs.last_mut().unwrap();
            if !(c.ends_with('=') || c.ends_with(':')) {
                c.push(' ');
            }
            c.push_str(j);
            a_valeur |= nombre;
        }
        k += 1;
    }
    champs
}

fn commence_par_nombre(t: &str) -> bool {
    let t = t.strip_prefix(['-', '+']).unwrap_or(t);
    t.starts_with(|c: char| c.is_ascii_digit()) || t.eq_ignore_ascii_case("nan") || t.eq_ignore_ascii_case("inf")
}

/// `T=23.5` → (`T`, `23.5`) ; pas d'heure `12:30:05` ni de nombre en nom.
fn nom_en_tete(t: &str) -> Option<(&str, &str)> {
    let k = t.find(['=', ':'])?;
    let (nom, reste) = (t[..k].trim(), t[k + 1..].trim());
    if nom.is_empty() || commence_par_nombre(nom) {
        return None;
    }
    Some((nom, reste))
}

fn champ(m: &str, virgule_decimale: bool) -> (Option<String>, Champ) {
    match nom_en_tete(m) {
        Some((nom, v)) => (Some(nom.to_string()), valeur(v, virgule_decimale)),
        None => (None, valeur(m, virgule_decimale)),
    }
}

fn valeur(t: &str, virgule_decimale: bool) -> Champ {
    let t = t.trim();
    let bas = t.to_ascii_lowercase();
    if ["nan", "-nan", "ovf", "inf", "-inf", "err", "error", "erreur"].contains(&bas.as_str()) {
        return Champ::Reel(f64::NAN);
    }
    // Heure ou date : texte.
    if t.contains(':') || t.matches('-').count() >= 2 && t.starts_with(|c: char| c.is_ascii_digit()) {
        return Champ::Texte(t.to_string());
    }
    let t = if virgule_decimale { t.replace(',', ".") } else { t.to_string() };
    if let Ok(n) = t.parse::<i64>() {
        return Champ::Entier(n);
    }
    if let Ok(x) = t.parse::<f64>() {
        return Champ::Reel(x);
    }
    if commence_par_nombre(&t) {
        if let Ok(g) = lire_grandeur(&t) {
            return Champ::Grandeur(g);
        }
        // Unité inconnue (« 23.5 deg ») : le nombre seul.
        let fin = t.find(|c: char| !(c.is_ascii_digit() || ".-+eE".contains(c))).unwrap_or(t.len());
        if let Ok(x) = t[..fin].parse::<f64>() {
            return Champ::Reel(x);
        }
    }
    Champ::Texte(t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noms(l: &str) -> Vec<Option<String>> {
        analyser(l).into_iter().map(|c| c.0).collect()
    }

    fn texte(c: &Champ) -> String {
        match c {
            Champ::Entier(n) => n.to_string(),
            Champ::Reel(x) => x.to_string(),
            Champ::Grandeur(g) => g.afficher(),
            Champ::Texte(t) => format!("«{t}»"),
        }
    }

    fn valeurs(l: &str) -> Vec<String> {
        analyser(l).iter().map(|c| texte(&c.1)).collect()
    }

    #[test]
    fn formes_usuelles() {
        assert_eq!(valeurs("512"), ["512"]);
        assert_eq!(valeurs("23.5,40.1\r"), ["23.5", "40.1"]);
        assert_eq!(valeurs("23,5;40,1"), ["23.5", "40.1"]);
        assert_eq!(valeurs("1\t2\t3"), ["1", "2", "3"]);
        assert_eq!(valeurs("1 2 3"), ["1", "2", "3"]);
        assert_eq!(noms("T=23.5;H=40"), [Some("T".into()), Some("H".into())]);
        assert_eq!(valeurs("T:23.5,H:40"), ["23.5", "40"]);
        assert_eq!(noms("T:23.5 H:40.1"), [Some("T".into()), Some("H".into())]);
        assert_eq!(valeurs("temp: 23.5 °C"), ["23.5 °C"]);
        assert_eq!(noms("T = 23.5 °C  H = 40 %"), [Some("T".into()), Some("H".into())]);
        assert_eq!(valeurs("T = 23.5 °C  H = 40 %"), ["23.5 °C", "40 %"]);
        assert_eq!(valeurs("23.5 °C 40 %"), ["23.5 °C", "40 %"]);
        assert_eq!(valeurs("g = 9.81 ± 0.02 m/s²"), ["(9.81 ± 0.02) m/s²"]);
        assert_eq!(valeurs("12:30:05 23.5"), ["«12:30:05»", "23.5"]);
        assert_eq!(valeurs("etat: OK"), ["«OK»"]);
        assert!(matches!(analyser("T=nan")[0].1, Champ::Reel(x) if x.is_nan()));
        assert_eq!(valeurs("d=12.5 bidule"), ["12.5"]);
        assert_eq!(valeurs("2026-12-18 4"), ["«2026-12-18»", "4"]);
        assert!(analyser("  \r").is_empty());
    }
}
