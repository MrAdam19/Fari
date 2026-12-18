//! Tableau de mesures : colonnes nommées, chacune avec son unité et,
//! s'il y a lieu, les incertitudes de ses valeurs ; lecture et écriture
//! de fichiers CSV (unités dans l'en-tête : « t (s) », « x [m] », « v/(m/s) »).

use crate::science::grandeur::{fmt_mesure, fmt_nombre, nouvelle_source, Grandeur};
use crate::science::unite::{self, Unite};

/// Composantes de l'incertitude d'une valeur : (mesure d'origine, contribution).
pub type Inc = Vec<(u64, f64)>;

#[derive(Clone, Debug)]
pub struct Colonne {
    pub nom: String,
    pub unite: Unite,
    /// Valeurs (NaN : case vide ; colonne de texte : toutes NaN).
    pub v: Vec<f64>,
    /// Incertitudes, cellule par cellule (comme celles des grandeurs : les
    /// corrélations entre colonnes calculées sont gardées).
    pub inc: Option<Vec<Inc>>,
    /// Colonne de texte (étiquettes, dates…).
    pub textes: Option<Vec<String>>,
}

impl Colonne {
    /// Colonne de nombres ; chaque incertitude non nulle est une mesure indépendante.
    pub fn nombres(nom: &str, unite: Unite, v: Vec<f64>, u: Option<Vec<f64>>) -> Colonne {
        let inc = u.map(|u| u.iter().map(|x| if *x != 0.0 && x.is_finite() { vec![(nouvelle_source(), x.abs())] } else { Vec::new() }).collect());
        Colonne { nom: nom.to_string(), unite, v, inc, textes: None }
    }

    pub fn textes(nom: &str, t: Vec<String>) -> Colonne {
        Colonne { nom: nom.to_string(), unite: Unite::vide(), v: vec![f64::NAN; t.len()], inc: None, textes: Some(t) }
    }

    /// Colonne de grandeurs (déjà dans la même unité).
    pub fn grandeurs(nom: &str, unite: Unite, g: &[Grandeur]) -> Colonne {
        let a_inc = g.iter().any(|x| !x.inc.is_empty());
        Colonne {
            nom: nom.to_string(),
            unite,
            v: g.iter().map(|x| x.v).collect(),
            inc: a_inc.then(|| g.iter().map(|x| x.inc.clone()).collect()),
            textes: None,
        }
    }

    /// Incertitudes-types.
    pub fn u(&self) -> Option<Vec<f64>> {
        self.inc.as_ref().map(|i| i.iter().map(|c| c.iter().map(|(_, x)| x * x).sum::<f64>().sqrt()).collect())
    }

    pub fn cellule(&self, i: usize) -> Grandeur {
        Grandeur { v: self.v[i], unite: self.unite.clone(), inc: self.inc.as_ref().map(|c| c[i].clone()).unwrap_or_default(), chiffres: None }
    }

    pub fn est_texte(&self) -> bool {
        self.textes.is_some()
    }

    pub fn len(&self) -> usize {
        self.v.len()
    }

    pub fn is_empty(&self) -> bool {
        self.v.is_empty()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tableau {
    pub colonnes: Vec<Colonne>,
}

impl Tableau {
    pub fn lignes(&self) -> usize {
        self.colonnes.first().map_or(0, |c| c.v.len())
    }

    pub fn colonne(&self, nom: &str) -> Option<&Colonne> {
        self.colonnes.iter().find(|c| c.nom == nom).or_else(|| {
            let n = crate::science::normaliser(nom);
            self.colonnes.iter().find(|c| crate::science::normaliser(&c.nom) == n)
        })
    }

    pub fn noms(&self) -> Vec<String> {
        self.colonnes.iter().map(|c| c.nom.clone()).collect()
    }

    /// Ajoute (ou remplace) une colonne.
    pub fn poser(&mut self, c: Colonne) -> Result<(), String> {
        if !self.colonnes.is_empty() && c.v.len() != self.lignes() {
            let pl = |n: usize, mot: &str| if n > 1 { format!("{n} {mot}s") } else { format!("{n} {mot}") };
            return Err(format!("la colonne « {} » a {}, le tableau {}", c.nom, pl(c.v.len(), "valeur"), pl(self.lignes(), "ligne")));
        }
        match self.colonnes.iter_mut().find(|x| x.nom == c.nom) {
            Some(x) => *x = c,
            None => self.colonnes.push(c),
        }
        Ok(())
    }

    /// Garde les lignes d'indices donnés, dans cet ordre.
    pub fn choisir(&self, indices: &[usize]) -> Tableau {
        Tableau {
            colonnes: self.colonnes.iter().map(|c| Colonne {
                nom: c.nom.clone(),
                unite: c.unite.clone(),
                v: indices.iter().map(|&i| c.v[i]).collect(),
                inc: c.inc.as_ref().map(|u| indices.iter().map(|&i| u[i].clone()).collect()),
                textes: c.textes.as_ref().map(|t| indices.iter().map(|&i| t[i].clone()).collect()),
            }).collect(),
        }
    }

    pub fn entete(c: &Colonne) -> String {
        if c.unite.est_vide() { c.nom.clone() } else { format!("{} ({})", c.nom, c.unite) }
    }

    /// Texte aligné (au plus `max` lignes, puis « … »).
    pub fn afficher(&self, max: usize) -> String {
        let n = self.lignes();
        let montrees = n.min(max);
        let cellules: Vec<Vec<String>> = self.colonnes.iter().map(|c| {
            let mut v = vec![Tableau::entete(c)];
            let u = c.u();
            for i in 0..montrees {
                v.push(match (&c.textes, &u) {
                    (Some(t), _) => t[i].clone(),
                    (_, Some(u)) if u[i] > 0.0 && c.v[i].is_finite() => fmt_mesure(c.v[i], u[i]),
                    _ if c.v[i].is_nan() => "—".into(),
                    _ => fmt_nombre(c.v[i]),
                });
            }
            v
        }).collect();
        let largeurs: Vec<usize> = cellules.iter().map(|c| c.iter().map(|s| s.chars().count()).max().unwrap_or(0)).collect();
        let mut t = String::new();
        for l in 0..=montrees {
            let ligne: Vec<String> = cellules.iter().zip(&largeurs).map(|(c, w)| {
                let s = &c[l];
                format!("{s}{}", " ".repeat(w - s.chars().count()))
            }).collect();
            t.push_str(ligne.join("   ").trim_end());
            t.push('\n');
        }
        if n > montrees {
            t.push_str(&format!("… ({n} lignes en tout)\n"));
        }
        t.trim_end().to_string()
    }
}

/// Nom et unité d'un en-tête : « t (s) », « x [mm] », « v/(m/s) », « T/K ».
pub fn lire_entete(e: &str) -> (String, Unite) {
    let e = e.trim();
    for (o, f) in [('(', ')'), ('[', ']')] {
        if let (Some(a), true) = (e.rfind(o), e.ends_with(f)) {
            let u = &e[a + 1..e.len() - 1];
            if let Ok(un) = unite::lire(u.trim()) {
                return (e[..a].trim().to_string(), un);
            }
        }
    }
    if let Some(a) = e.find('/') {
        let u = e[a + 1..].trim().trim_start_matches('(').trim_end_matches(')');
        if let Ok(un) = unite::lire(u) {
            if !e[..a].trim().is_empty() {
                return (e[..a].trim().to_string(), un);
            }
        }
    }
    (e.to_string(), Unite::vide())
}

/// Colonne d'incertitude d'une autre : « u(x) », « Δx », « delta x », « u_x », « x_u ».
pub fn incertitude_de(nom: &str) -> Option<String> {
    let n = nom.trim();
    if let Some(r) = n.strip_prefix("u(").and_then(|r| r.strip_suffix(')')) {
        return Some(r.trim().to_string());
    }
    for p in ["Δ", "δ", "delta ", "delta_", "u_", "incertitude ", "incertitude_"] {
        if let Some(r) = n.strip_prefix(p) {
            if !r.is_empty() {
                return Some(r.trim().to_string());
            }
        }
    }
    n.strip_suffix("_u").map(|r| r.to_string())
}

/// Nombre écrit avec un point ou une virgule (« 1,25 », « 3.2e-3 ») ;
/// « 1.23 ± 0.02 » donne aussi l'incertitude.
pub fn lire_nombre(s: &str, virgule: bool) -> Option<(f64, Option<f64>)> {
    let s = s.trim();
    if s.is_empty() {
        return Some((f64::NAN, None));
    }
    let sep = ["±", "+/-", "+-"].iter().find_map(|p| s.find(p).map(|i| (i, p.len())));
    let conv = |x: &str| -> Option<f64> {
        let x = x.trim().replace(['\u{a0}', ' ', '\u{202f}'], "").replace('−', "-");
        let x = if virgule { x.replace(',', ".") } else { x };
        x.parse::<f64>().ok()
    };
    match sep {
        Some((i, l)) => Some((conv(&s[..i])?, Some(conv(&s[i + l..])?.abs()))),
        None => Some((conv(s)?, None)),
    }
}

/// Lecture d'un texte CSV (séparateur deviné parmi `;`, tabulation, `,`) ;
/// une colonne dont une case n'est pas un nombre est une colonne de texte.
pub fn lire_csv(texte: &str, separateur: Option<char>, virgule: Option<bool>) -> Result<Tableau, String> {
    let lignes: Vec<&str> = texte.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).collect();
    let entete = lignes.first().ok_or("fichier vide")?;
    let sep = separateur.unwrap_or_else(|| {
        if entete.contains(';') { ';' } else if entete.contains('\t') { '\t' } else { ',' }
    });
    let virgule = virgule.unwrap_or(sep != ',');
    let corps = lignes.join("\n");
    let mut lecteur = csv::ReaderBuilder::new().has_headers(true).delimiter(sep as u8).flexible(true).trim(csv::Trim::All).from_reader(corps.as_bytes());
    let titres: Vec<String> = lecteur.headers().map_err(|e| e.to_string())?.iter().map(str::to_string).collect();
    let mut cellules: Vec<Vec<String>> = vec![Vec::new(); titres.len()];
    for r in lecteur.records() {
        let r = r.map_err(|e| e.to_string())?;
        for (j, c) in cellules.iter_mut().enumerate() {
            c.push(r.get(j).unwrap_or("").to_string());
        }
    }
    let mut t = Tableau::default();
    let mut incertitudes: Vec<(String, Unite, Vec<f64>)> = Vec::new();
    for (j, titre) in titres.iter().enumerate() {
        let (nom, un) = lire_entete(titre);
        let lus: Option<Vec<(f64, Option<f64>)>> = cellules[j].iter().map(|c| lire_nombre(c, virgule)).collect();
        let Some(lus) = lus else {
            t.poser(Colonne::textes(titre.trim(), cellules[j].clone()))?;
            continue;
        };
        let v: Vec<f64> = lus.iter().map(|x| x.0).collect();
        if let Some(cible) = incertitude_de(&nom) {
            if titres.iter().any(|x| lire_entete(x).0 == cible) {
                incertitudes.push((cible, un, v));
                continue;
            }
        }
        let u = lus.iter().any(|x| x.1.is_some()).then(|| lus.iter().map(|x| x.1.unwrap_or(0.0)).collect());
        t.poser(Colonne::nombres(&nom, un, v, u))?;
    }
    for (cible, un, u) in incertitudes {
        let c = t.colonnes.iter_mut().find(|c| c.nom == cible).ok_or("colonne d'incertitude orpheline")?;
        // Incertitudes dans une autre unité de même dimension : converties.
        let f = if un.est_vide() || un == c.unite { 1.0 } else if un.dim() == c.unite.dim() && un.reperee().is_none() { un.facteur() / c.unite.facteur() } else {
            return Err(format!("incertitude de « {cible} » en {un}, la colonne est en {}", c.unite));
        };
        let nouvelle = Colonne::nombres(&cible, c.unite.clone(), c.v.clone(), Some(u.iter().map(|x| if x.is_nan() { 0.0 } else { x.abs() * f }).collect()));
        *c = nouvelle;
    }
    Ok(t)
}

/// Texte CSV : en-têtes avec unités, colonnes « u(x) » pour les incertitudes.
pub fn ecrire_csv(t: &Tableau, sep: char, virgule: bool) -> String {
    let mut titres = Vec::new();
    for c in &t.colonnes {
        titres.push(Tableau::entete(c));
        if c.inc.is_some() {
            titres.push(if c.unite.est_vide() { format!("u({})", c.nom) } else { format!("u({}) ({})", c.nom, c.unite) });
        }
    }
    let ecrire = |x: f64| -> String {
        if x.is_nan() {
            return String::new();
        }
        let s = format!("{x}");
        if virgule { s.replace('.', ",") } else { s }
    };
    let citer = |s: String| if s.contains(sep) || s.contains('"') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s };
    let mut out = titres.into_iter().map(citer).collect::<Vec<_>>().join(&sep.to_string());
    out.push('\n');
    let us: Vec<Option<Vec<f64>>> = t.colonnes.iter().map(Colonne::u).collect();
    for i in 0..t.lignes() {
        let mut l = Vec::new();
        for (c, u) in t.colonnes.iter().zip(&us) {
            match &c.textes {
                Some(x) => l.push(citer(x[i].clone())),
                None => l.push(citer(ecrire(c.v[i]))),
            }
            if let Some(u) = u {
                l.push(citer(ecrire(u[i])));
            }
        }
        out.push_str(&l.join(&sep.to_string()));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entetes() {
        assert_eq!(lire_entete("t (s)").0, "t");
        assert_eq!(lire_entete("x [mm]").1.to_string(), "mm");
        assert_eq!(lire_entete("v/(m/s)").1.to_string(), "m/s");
        assert_eq!(lire_entete("T/K").0, "T");
        assert_eq!(lire_entete("nom").1.to_string(), "");
        assert_eq!(incertitude_de("u(x)").as_deref(), Some("x"));
        assert_eq!(incertitude_de("Δx").as_deref(), Some("x"));
        assert_eq!(lire_nombre("1,25", true), Some((1.25, None)));
        assert_eq!(lire_nombre("2.5 ± 0.1", false), Some((2.5, Some(0.1))));
    }

    #[test]
    fn csv_aller_retour() {
        let t = lire_csv("t (s);x (m);u(x) (cm)\n0;0,00;0,5\n0,1;0,12;0,5\n", None, None).unwrap();
        assert_eq!(t.lignes(), 2);
        let x = t.colonne("x").unwrap();
        assert_eq!(x.u().unwrap()[0], 0.005);
        let s = ecrire_csv(&t, ',', false);
        assert_eq!(s.lines().next(), Some("t (s),x (m),u(x) (m)"));
        let t2 = lire_csv(&s, None, None).unwrap();
        assert_eq!(t2.colonne("x").unwrap().v, x.v);
        // Colonne de texte et cases vides.
        let t3 = lire_csv("nom,m (g)\nA,1.5\nB,\n", None, None).unwrap();
        assert!(t3.colonne("nom").unwrap().est_texte());
        assert!(t3.colonne("m").unwrap().v[1].is_nan());
    }
}
