//! Fonctions Fari des données d'expériences : tableaux de mesures,
//! ajustements, statistiques, signaux, figures de mesures.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use indexmap::IndexMap;

use super::ajustement::{self, Modele};
use super::signal::{self, Poids};
use super::tableau::{self, Colonne, Inc, Tableau};
use super::{Ajustement, Forme};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::maths::sym::{self, Sym};
use crate::musique::api::{opt, options, verifier_options, Noms};
use crate::science::grandeur::{fmt_chiffres, nouvelle_source, Grandeur};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_toujours, g_v, normaliser, Api, Quand, Valeur};
use crate::value::{FariDict, FariList, Value, Verrou as _};
use Quand::{Si, Toujours};

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Tableaux de mesures
    (&["tableau", "tableau_mesures"], tableau_f, Toujours),
    (&["lire_mesures", "lire_tableau"], lire_mesures, Toujours),
    (&["ecrire_mesures", "ecrire_tableau"], ecrire_mesures, Toujours),
    (&["colonne"], colonne, Si(premier_tableau)),
    (&["colonnes"], colonnes, Si(premier_tableau)),
    (&["longueur", "len"], longueur, Si(premier_tableau)),
    (&["ajouter_colonne"], ajouter_colonne, Toujours),
    (&["retirer_colonne"], retirer_colonne, Toujours),
    (&["renommer_colonne"], renommer_colonne, Toujours),
    (&["ajouter_ligne"], ajouter_ligne, Toujours),
    (&["sans_lignes"], sans_lignes, Toujours),
    (&["trier", "sort"], trier, Si(premier_tableau)),
    (&["filtrer"], filtrer, Si(premier_tableau)),
    // Ajustements
    (&["ajuster"], ajuster, Toujours),
    (&["predire"], predire, Toujours),
    (&["tracer_ajustement"], tracer_ajustement, Toujours),
    (&["courbe_ajustement"], courbe_ajustement, Toujours),
    (&["tracer_residus"], tracer_residus, Toujours),
    (&["tracer_mesures"], tracer_mesures, Toujours),
    // Statistiques de mesures
    (&["resume", "résumé"], resume, Toujours),
    (&["moyenne_ponderee"], moyenne_ponderee, Toujours),
    (&["valeurs_aberrantes"], valeurs_aberrantes, Toujours),
    (&["sans_aberrantes"], sans_aberrantes, Toujours),
    (&["test_student"], test_student, Toujours),
    (&["intervalle_confiance"], intervalle_confiance, Toujours),
    // Signaux échantillonnés
    (&["deriver_donnees", "derivee_donnees"], deriver_donnees, Toujours),
    (&["integrer_donnees", "integrale_donnees"], integrer_donnees, Toujours),
    (&["aire_sous_courbe"], aire_sous_courbe, Toujours),
    (&["interpoler_donnees"], interpoler_donnees, Toujours),
    (&["lisser"], lisser, Toujours),
    (&["spectre", "spectre_signal"], spectre, Si(premier_serie)),
    (&["frequence_dominante"], frequence_dominante, Toujours),
    (&["pics"], pics, Toujours),
    (&["periode_signal"], periode_signal, Toujours),
    (&["frequence_signal"], frequence_signal, Toujours),
];

// ─── Valeurs ─────────────────────────────────────────────────────────────

pub fn v_tableau(t: Tableau) -> Value {
    Value::Science(Arc::new(Valeur::Tableau(Arc::new(Mutex::new(t)))))
}

fn v_ajustement(a: Ajustement) -> Value {
    Value::Science(Arc::new(Valeur::Ajustement(Box::new(a))))
}

fn tableau_de(v: &Value) -> Option<Arc<Mutex<Tableau>>> {
    match v {
        Value::Science(s) => match &**s {
            Valeur::Tableau(t) => Some(t.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn premier_tableau(a: &[Value]) -> bool {
    a.first().is_some_and(|v| tableau_de(v).is_some())
}

/// Une série de mesures (liste ou tableau), pas un son.
fn premier_serie(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::List(_) | Value::Matrice(_))) || premier_tableau(a)
}

fn ajustement_de<'a>(a: &'a [Value], quoi: &str) -> FariResult<&'a Ajustement> {
    match a.first() {
        Some(Value::Science(s)) => match &**s {
            Valeur::Ajustement(x) => Ok(x),
            _ => Err(err(format!("{quoi} : ajustement attendu (le résultat de ajuster(…))"))),
        },
        Some(v) => Err(err(format!("{quoi} : ajustement attendu (le résultat de ajuster(…)), pas {}", v.type_name()))),
        None => Err(err(format!("{quoi} : ajustement manquant"))),
    }
}

/// Strictement positif (faux pour NaN).
fn positif(x: f64) -> bool {
    x > 0.0
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(Arc::new(Mutex::new(v))))
}

fn dict(paires: Vec<(String, Value)>) -> Value {
    Value::Dict(FariDict(Arc::new(Mutex::new(paires.into_iter().collect()))))
}

fn nombres(v: &[f64]) -> Value {
    liste(v.iter().map(|x| Value::Float(*x)).collect())
}

/// Nombre court pour les formules (4 chiffres significatifs, sans zéros inutiles).
fn court(x: f64) -> String {
    let s = fmt_chiffres(x, 4);
    if s.contains('.') && !s.contains('×') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn opts(a: &[Value], i: usize, quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    if let Some(v) = a.get(i) {
        if !matches!(v, Value::Dict(_)) {
            return Err(err(format!("{quoi} : options attendues (dictionnaire) en dernier argument, pas {}", v.type_name())));
        }
    }
    if a.len() > i + 1 {
        return Err(err(format!("{quoi} : trop d'arguments")));
    }
    let o = options(a, i);
    verifier_options(&o, quoi, &[admises])?;
    Ok(o)
}

// ─── Séries de mesures ───────────────────────────────────────────────────

/// Série de valeurs dans une même unité, avec leurs incertitudes détaillées.
#[derive(Clone)]
struct Serie {
    v: Vec<f64>,
    inc: Option<Vec<Inc>>,
    unite: Unite,
    nom: String,
    /// Lignes du tableau d'origine (cases vides écartées).
    lignes: Vec<usize>,
}

impl Serie {
    fn u(&self) -> Option<Vec<f64>> {
        self.inc.as_ref().map(|i| i.iter().map(|c| c.iter().map(|(_, x)| x * x).sum::<f64>().sqrt()).collect())
    }

    fn grandeur(&self, i: usize) -> Grandeur {
        Grandeur { v: self.v[i], unite: self.unite.clone(), inc: self.inc.as_ref().map(|c| c[i].clone()).unwrap_or_default(), chiffres: None }
    }

    fn valeur(&self, i: usize) -> Value {
        if self.v[i].is_nan() {
            return Value::Null;
        }
        g_v(self.grandeur(i))
    }

    fn valeurs(&self) -> Value {
        liste((0..self.v.len()).map(|i| self.valeur(i)).collect())
    }

    fn choisir(&self, idx: &[usize]) -> Serie {
        Serie {
            v: idx.iter().map(|&i| self.v[i]).collect(),
            inc: self.inc.as_ref().map(|c| idx.iter().map(|&i| c[i].clone()).collect()),
            unite: self.unite.clone(),
            nom: self.nom.clone(),
            lignes: idx.iter().map(|&i| self.lignes[i]).collect(),
        }
    }

    fn mettre_a_l_echelle(&mut self, k: f64) {
        if k == 1.0 {
            return;
        }
        for x in &mut self.v {
            *x *= k;
        }
        if let Some(inc) = &mut self.inc {
            for c in inc.iter_mut().flatten() {
                c.1 *= k;
            }
        }
    }

    /// Étiquette d'axe : « t (s) ».
    fn etiquette(&self) -> String {
        match (self.nom.is_empty(), self.unite.est_vide()) {
            (true, true) => String::new(),
            (true, false) => format!("({})", self.unite),
            (false, true) => self.nom.clone(),
            (false, false) => format!("{} ({})", self.nom, self.unite),
        }
    }
}

/// Composantes d'une combinaison linéaire Σ wₖ·Xₖ.
fn fusion<'a>(termes: impl Iterator<Item = (&'a Inc, f64)>) -> Inc {
    let mut m: BTreeMap<u64, f64> = BTreeMap::new();
    for (inc, w) in termes {
        for (s, c) in inc {
            *m.entry(*s).or_default() += w * c;
        }
    }
    m.into_iter().filter(|(_, c)| *c != 0.0).collect()
}

/// Opération linéaire sur une série (incertitudes propagées).
fn combiner(s: &Serie, p: &Poids, unite: Unite, nom: &str) -> Serie {
    Serie {
        v: signal::appliquer(p, &s.v),
        inc: s.inc.as_ref().map(|inc| p.iter().map(|l| fusion(l.iter().map(|(k, w)| (&inc[*k], *w)))).collect()),
        unite,
        nom: nom.to_string(),
        lignes: (0..p.len()).collect(),
    }
}

/// Valeurs d'une liste (nombres, grandeurs, mesures ; `nul` : case vide),
/// converties dans l'unité donnée ou dans celle de la première grandeur.
fn grandeurs_de(e: &[Value], unite: Option<&Unite>, quoi: &str) -> FariResult<(Vec<Grandeur>, Unite)> {
    let mut gs: Vec<Option<Grandeur>> = Vec::with_capacity(e.len());
    for (k, x) in e.iter().enumerate() {
        match x {
            Value::Null => gs.push(None),
            _ => gs.push(Some(en_grandeur(x).ok_or_else(|| err(format!("{quoi} : la valeur {} ({}) n'est ni un nombre ni une grandeur", k + 1, x.to_repr())))?)),
        }
    }
    let cible = match unite {
        Some(u) => u.clone(),
        None => gs.iter().flatten().find(|g| !g.unite.est_vide()).map(|g| g.unite.clone()).unwrap_or_default(),
    };
    let mut r = Vec::with_capacity(gs.len());
    for (k, g) in gs.into_iter().enumerate() {
        r.push(match g {
            None => Grandeur::nombre(f64::NAN),
            Some(g) if g.unite.est_vide() && !g.dim().est_nulle() => g,
            Some(g) if g.unite.est_vide() => Grandeur { unite: cible.clone(), ..g },
            Some(g) => g.convertir(&cible).map_err(|m| err(format!("{quoi} : valeur {} : {m}", k + 1)))?,
        });
    }
    Ok((r, cible))
}

fn serie_de(v: &Value, quoi: &str) -> FariResult<Serie> {
    let e = crate::maths::elements(v).ok_or_else(|| err(format!("{quoi} : liste de mesures attendue, pas {}", v.type_name())))?;
    if e.is_empty() {
        return Err(err(format!("{quoi} : liste vide")));
    }
    let (gs, unite) = grandeurs_de(&e, None, quoi)?;
    let a_inc = gs.iter().any(|g| !g.inc.is_empty());
    Ok(Serie {
        v: gs.iter().map(|g| g.v).collect(),
        inc: a_inc.then(|| gs.iter().map(|g| g.inc.clone()).collect()),
        unite,
        nom: String::new(),
        lignes: (0..gs.len()).collect(),
    })
}

fn colonne_de<'a>(t: &'a Tableau, nom: &str, quoi: &str) -> FariResult<&'a Colonne> {
    t.colonne(nom).ok_or_else(|| {
        let e = err(format!("{quoi} : pas de colonne « {nom} » (colonnes : {})", t.noms().join(", ")));
        match crate::error::suggest(nom, t.colonnes.iter().map(|c| c.nom.as_str())) {
            Some(p) => e.with_hint(p),
            None => e,
        }
    })
}

fn serie_colonne(t: &Tableau, nom: &str, quoi: &str) -> FariResult<Serie> {
    let c = colonne_de(t, nom, quoi)?;
    if c.est_texte() {
        return Err(err(format!("{quoi} : la colonne « {} » contient du texte, pas des nombres", c.nom)));
    }
    Ok(Serie { v: c.v.clone(), inc: c.inc.clone(), unite: c.unite.clone(), nom: c.nom.clone(), lignes: (0..c.len()).collect() })
}

fn nom_colonne<'a>(a: &'a [Value], i: usize, quoi: &str) -> FariResult<&'a str> {
    match a.get(i) {
        Some(Value::Str(s)) => Ok(s),
        Some(v) => Err(err(format!("{quoi} : nom de colonne attendu (texte), pas {}", v.type_name()))),
        None => Err(err(format!("{quoi} : nom de colonne manquant"))),
    }
}

/// Écarte les cases vides (NaN) d'une ou de plusieurs séries alignées.
fn sans_vides(series: &mut [&mut Serie]) {
    let n = series[0].v.len();
    let garder: Vec<usize> = (0..n).filter(|&i| series.iter().all(|s| s.v[i].is_finite())).collect();
    if garder.len() < n {
        for s in series.iter_mut() {
            **s = s.choisir(&garder);
        }
    }
}

/// Une série : `(liste, …)` ou `(tableau, "colonne", …)` ; indice suivant.
fn une_serie(a: &[Value], quoi: &str) -> FariResult<(Serie, usize)> {
    let premier = a.first().ok_or_else(|| err(format!("{quoi} : mesures manquantes")))?;
    let (mut s, k) = match tableau_de(premier) {
        Some(t) => (serie_colonne(&t.verrou(), nom_colonne(a, 1, quoi)?, quoi)?, 2),
        None => (serie_de(premier, quoi)?, 1),
    };
    sans_vides(&mut [&mut s]);
    Ok((s, k))
}

/// Deux séries alignées : `(xs, ys, …)` ou `(tableau, "x", "y", …)`.
fn deux_series(a: &[Value], quoi: &str) -> FariResult<(Serie, Serie, usize)> {
    let premier = a.first().ok_or_else(|| err(format!("{quoi} : mesures manquantes")))?;
    let (mut x, mut y, k) = match tableau_de(premier) {
        Some(t) => {
            let t = t.verrou();
            (serie_colonne(&t, nom_colonne(a, 1, quoi)?, quoi)?, serie_colonne(&t, nom_colonne(a, 2, quoi)?, quoi)?, 3)
        }
        None => {
            let y = a.get(1).ok_or_else(|| err(format!("{quoi} : il faut les x puis les y")))?;
            let mut x = serie_de(premier, quoi)?;
            let mut y = serie_de(y, quoi)?;
            x.nom = "x".into();
            y.nom = "y".into();
            (x, y, 2)
        }
    };
    if x.v.len() != y.v.len() {
        return Err(err(format!("{quoi} : {} x pour {} y : il en faut autant", x.v.len(), y.v.len())));
    }
    sans_vides(&mut [&mut x, &mut y]);
    Ok((x, y, k))
}

/// Unité d'un produit `a · b^signe`, avec le facteur des unités fusionnées.
fn produit(a: &Unite, b: &Unite, signe: i8) -> (Unite, f64) {
    Unite::produit_physique(a, b, signe)
}

/// x rangés en ordre strictement croissant (signaux).
fn croissants(x: &Serie, quoi: &str) -> FariResult<()> {
    if x.v.windows(2).any(|w| w[1] <= w[0]) {
        return Err(err(format!("{quoi} : les x doivent croître strictement (trier(t, \"{}\") d'abord)", if x.nom.is_empty() { "x" } else { &x.nom })));
    }
    Ok(())
}

/// Grandeur → nombre dans l'unité `u` (un nombre seul y est déjà).
fn dans_unite(v: &Value, u: &Unite, quoi: &str) -> FariResult<Grandeur> {
    let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : nombre ou grandeur attendu, pas {}", v.type_name())))?;
    if g.unite.est_vide() && g.dim().est_nulle() {
        return Ok(Grandeur { unite: u.clone(), ..g });
    }
    g.convertir(u).map_err(|m| err(format!("{quoi} : {m}")))
}

/// Incertitudes données en option : liste, ou une valeur pour tous.
fn incertitudes_opt(o: &IndexMap<String, Value>, noms: &[&str], s: &Serie, quoi: &str) -> FariResult<Option<Vec<f64>>> {
    let Some(v) = opt(o, noms) else { return Ok(None) };
    let n = s.v.len();
    let u: Vec<f64> = match v {
        Value::List(_) | Value::Matrice(_) => {
            let e = crate::maths::elements(v).unwrap_or_default();
            let lignes = &s.lignes;
            if e.len() != n && lignes.last().is_none_or(|l| e.len() <= *l) {
                return Err(err(format!("{quoi} : {} incertitudes pour {n} points", e.len())));
            }
            let mut u = Vec::with_capacity(e.len());
            for x in &e {
                u.push(dans_unite(x, &s.unite, quoi)?.v.abs());
            }
            if e.len() == n { u } else { lignes.iter().map(|&l| u[l]).collect() }
        }
        autre => vec![dans_unite(autre, &s.unite, quoi)?.v.abs(); n],
    };
    Ok(Some(u))
}

// ─── Tableaux ────────────────────────────────────────────────────────────

const OPTIONS_TABLEAU: Noms = &[&["unites", "unite"], &["incertitudes", "incertitude"]];

/// Colonne faite de valeurs Fari (nombres, grandeurs, mesures, textes).
fn colonne_depuis(nom: &str, e: &[Value], unite: Option<&Unite>, inc: Option<&Value>, quoi: &str) -> FariResult<Colonne> {
    let textes = e.iter().any(|x| matches!(x, Value::Str(_)));
    if textes {
        if e.iter().any(|x| !matches!(x, Value::Str(_) | Value::Null)) {
            return Err(err(format!("{quoi} : la colonne « {nom} » mêle textes et nombres")));
        }
        return Ok(Colonne::textes(nom, e.iter().map(|x| match x { Value::Str(s) => s.clone(), _ => String::new() }).collect()));
    }
    let (gs, u) = grandeurs_de(e, unite, &format!("{quoi} (colonne « {nom} »)"))?;
    let mut c = Colonne::grandeurs(nom, u.clone(), &gs);
    if let Some(i) = inc {
        let s = Serie { v: c.v.clone(), inc: None, unite: u, nom: nom.into(), lignes: (0..c.len()).collect() };
        let mut o = IndexMap::new();
        o.insert("u".to_string(), i.clone());
        let us = incertitudes_opt(&o, &["u"], &s, &format!("{quoi} (incertitudes de « {nom} »)"))?.unwrap_or_default();
        c = Colonne::nombres(nom, c.unite.clone(), c.v.clone(), Some(us));
    }
    Ok(c)
}

fn unite_de_texte(v: &Value, quoi: &str) -> FariResult<Unite> {
    match v {
        Value::Str(s) => unite::lire(s).map_err(|e| err(format!("{quoi} : « {s} » : {e}"))),
        Value::Science(_) => en_grandeur(v).map(|g| g.unite).ok_or_else(|| err(format!("{quoi} : unité attendue"))),
        autre => Err(err(format!("{quoi} : unité attendue (texte comme \"m/s\"), pas {}", autre.type_name()))),
    }
}

fn dict_opt(o: &IndexMap<String, Value>, noms: &[&str]) -> IndexMap<String, Value> {
    match opt(o, noms) {
        Some(Value::Dict(d)) => d.0.verrou().clone(),
        _ => IndexMap::new(),
    }
}

/// `tableau({"t": [...], "x": [...]}, options)` ou `tableau([ligne, ligne…])`.
fn tableau_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "tableau";
    let (colonnes, io): (Vec<(String, Vec<Value>)>, usize) = match a.first() {
        None => (Vec::new(), 0),
        Some(Value::Dict(d)) if a.len() == 1 || matches!(a.get(1), Some(Value::Dict(_))) && !a.get(1).is_some_and(est_ligne) => {
            let d = d.0.verrou();
            let mut c = Vec::new();
            for (k, v) in d.iter() {
                let e = crate::maths::elements(v).ok_or_else(|| err(format!("{q} : la colonne « {k} » doit être une liste, pas {}", v.type_name())))?;
                c.push((k.clone(), e));
            }
            (c, 1)
        }
        Some(Value::List(l)) => {
            let lignes = l.0.verrou().clone();
            let mut noms: Vec<String> = Vec::new();
            for x in &lignes {
                match x {
                    Value::Dict(d) => for k in d.0.verrou().keys() {
                        if !noms.contains(k) {
                            noms.push(k.clone());
                        }
                    },
                    autre => return Err(err(format!("{q} : lignes attendues (dictionnaires), pas {}", autre.type_name()))),
                }
            }
            let c = noms.iter().map(|n| {
                let v = lignes.iter().map(|x| match x { Value::Dict(d) => d.0.verrou().get(n).cloned().unwrap_or(Value::Null), _ => Value::Null }).collect();
                (n.clone(), v)
            }).collect();
            (c, 1)
        }
        Some(v) => return Err(err(format!("{q} : colonnes (dictionnaire nom → liste) ou lignes (liste de dictionnaires) attendues, pas {}", v.type_name()))),
    };
    let o = opts(a, io, q, OPTIONS_TABLEAU)?;
    let unites = dict_opt(&o, &["unites", "unite"]);
    let incs = dict_opt(&o, &["incertitudes", "incertitude"]);
    for k in unites.keys().chain(incs.keys()) {
        if !colonnes.iter().any(|(n, _)| n == k) {
            return Err(err(format!("{q} : pas de colonne « {k} »")));
        }
    }
    let mut t = Tableau::default();
    for (nom, e) in &colonnes {
        let u = unites.get(nom).map(|v| unite_de_texte(v, q)).transpose()?;
        t.poser(colonne_depuis(nom, e, u.as_ref(), incs.get(nom), q)?).map_err(|m| err(format!("{q} : {m}")))?;
    }
    Ok(v_tableau(t))
}

/// Une « ligne » : dictionnaire dont les valeurs ne sont pas des listes.
fn est_ligne(v: &Value) -> bool {
    match v {
        Value::Dict(d) => d.0.verrou().values().all(|x| !matches!(x, Value::List(_))) && !d.0.verrou().keys().any(|k| matches!(k.as_str(), "unites" | "incertitudes")),
        _ => false,
    }
}

const OPTIONS_LIRE: Noms = &[&["separateur"], &["virgule", "decimale"], &["unites", "unite"], &["incertitudes", "incertitude"]];

fn separateur_opt(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<Option<char>> {
    match opt(o, &["separateur"]) {
        None => Ok(None),
        Some(Value::Str(s)) => {
            let s = if s == "\\t" || s.eq_ignore_ascii_case("tab") || s == "tabulation" { "\t" } else { s.as_str() };
            let mut c = s.chars();
            match (c.next(), c.next()) {
                (Some(x), None) if x.is_ascii() => Ok(Some(x)),
                _ => Err(err(format!("{quoi} : séparateur d'un caractère attendu (\";\", \",\", \"\\t\")"))),
            }
        }
        Some(v) => Err(err(format!("{quoi} : séparateur attendu (texte), pas {}", v.type_name()))),
    }
}

fn virgule_opt(o: &IndexMap<String, Value>) -> Option<bool> {
    opt(o, &["virgule", "decimale"]).map(|v| match v {
        Value::Str(s) => s.trim() == ",",
        autre => autre.is_truthy(),
    })
}

/// `lire_mesures("mesures.csv", options)` : en-têtes « t (s) », « u(x) »…
fn lire_mesures(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_mesures";
    let chemin = match a.first() {
        Some(Value::Str(s)) => s.clone(),
        _ => return Err(err(format!("{q} : nom de fichier attendu"))),
    };
    let o = opts(a, 1, q, OPTIONS_LIRE)?;
    let contenu = std::fs::read(crate::paquet::chemin(&chemin).as_ref()).map_err(|e| err(format!("{q} : « {chemin} » : {e}")))?;
    let texte = String::from_utf8_lossy(&contenu);
    let texte = texte.trim_start_matches('\u{feff}');
    let mut t = tableau::lire_csv(texte, separateur_opt(&o, q)?, virgule_opt(&o)).map_err(|m| err(format!("{q} : « {chemin} » : {m}")))?;
    // Unités et incertitudes données à part.
    for (k, v) in dict_opt(&o, &["unites", "unite"]) {
        let u = unite_de_texte(&v, q)?;
        let c = t.colonnes.iter_mut().find(|c| c.nom == k).ok_or_else(|| err(format!("{q} : pas de colonne « {k} »")))?;
        if !c.unite.est_vide() && c.unite != u {
            return Err(err(format!("{q} : la colonne « {k} » est déjà en {}", c.unite)));
        }
        c.unite = u;
    }
    for (k, v) in dict_opt(&o, &["incertitudes", "incertitude"]) {
        let c = t.colonnes.iter().find(|c| c.nom == k).ok_or_else(|| err(format!("{q} : pas de colonne « {k} »")))?.clone();
        let s = Serie { v: c.v.clone(), inc: None, unite: c.unite.clone(), nom: k.clone(), lignes: (0..c.len()).collect() };
        let mut oo = IndexMap::new();
        oo.insert("u".to_string(), v);
        let u = incertitudes_opt(&oo, &["u"], &s, q)?;
        t.poser(Colonne::nombres(&k, c.unite.clone(), c.v.clone(), u)).map_err(|m| err(format!("{q} : {m}")))?;
    }
    Ok(v_tableau(t))
}

const OPTIONS_ECRIRE: Noms = &[&["separateur"], &["virgule", "decimale"]];

fn ecrire_mesures(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ecrire_mesures";
    let t = a.first().and_then(tableau_de).ok_or_else(|| err(format!("{q} : tableau attendu en premier argument")))?;
    let chemin = match a.get(1) {
        Some(Value::Str(s)) => s.clone(),
        _ => return Err(err(format!("{q} : nom de fichier attendu en deuxième argument"))),
    };
    let o = opts(a, 2, q, OPTIONS_ECRIRE)?;
    let virgule = virgule_opt(&o).unwrap_or(false);
    let sep = separateur_opt(&o, q)?.unwrap_or(if chemin.to_lowercase().ends_with(".tsv") { '\t' } else if virgule { ';' } else { ',' });
    if virgule && sep == ',' {
        return Err(err(format!("{q} : avec la virgule décimale, choisir un autre séparateur (\";\")")));
    }
    let texte = tableau::ecrire_csv(&t.verrou(), sep, virgule);
    std::fs::write(&chemin, texte).map_err(|e| err(format!("{q} : « {chemin} » : {e}")))?;
    Ok(Value::Str(chemin))
}

/// Valeur d'une case.
fn case(c: &Colonne, i: usize) -> Value {
    match &c.textes {
        Some(t) => Value::Str(t[i].clone()),
        None if c.v[i].is_nan() => Value::Null,
        None => g_v(c.cellule(i)),
    }
}

fn colonne_valeur(c: &Colonne) -> Value {
    liste((0..c.len()).map(|i| case(c, i)).collect())
}

fn ligne_valeur(t: &Tableau, i: usize) -> Value {
    dict(t.colonnes.iter().map(|c| (c.nom.clone(), case(c, i))).collect())
}

fn colonne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "colonne";
    let t = tableau_de(&a[0]).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let t = t.verrou();
    Ok(colonne_valeur(colonne_de(&t, nom_colonne(a, 1, q)?, q)?))
}

fn colonnes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = tableau_de(&a[0]).ok_or_else(|| err("colonnes : tableau attendu"))?;
    let noms = t.verrou().noms();
    Ok(liste(noms.into_iter().map(Value::Str).collect()))
}

fn longueur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = tableau_de(&a[0]).ok_or_else(|| err("longueur : tableau attendu"))?;
    let n = t.verrou().lignes();
    Ok(Value::Int(n as i64))
}

const OPTIONS_COLONNE: Noms = &[&["unite"], &["incertitudes", "incertitude"]];

/// `ajouter_colonne(t, "v", valeurs | fonction(ligne), options)` : le
/// tableau est modifié (et rendu).
fn ajouter_colonne(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ajouter_colonne";
    let tv = a.first().cloned().unwrap_or(Value::Null);
    let t = tableau_de(&tv).ok_or_else(|| err(format!("{q} : tableau attendu en premier argument")))?;
    let nom = nom_colonne(a, 1, q)?.to_string();
    let source = a.get(2).ok_or_else(|| err(format!("{q} : valeurs (liste) ou fonction de la ligne attendues")))?;
    let o = opts(a, 3, q, OPTIONS_COLONNE)?;
    let valeurs: Vec<Value> = match source {
        Value::Func(_) | Value::Instance(_) => {
            let lignes: Vec<Value> = {
                let t = t.verrou();
                (0..t.lignes()).map(|k| ligne_valeur(&t, k)).collect()
            };
            let mut v = Vec::with_capacity(lignes.len());
            for l in lignes {
                v.push(i.call_value(source.clone(), vec![l], 0)?);
            }
            v
        }
        autre => crate::maths::elements(autre).ok_or_else(|| err(format!("{q} : valeurs (liste) ou fonction attendues, pas {}", autre.type_name())))?,
    };
    let u = opt(&o, &["unite"]).map(|v| unite_de_texte(v, q)).transpose()?;
    let c = colonne_depuis(&nom, &valeurs, u.as_ref(), opt(&o, &["incertitudes", "incertitude"]), q)?;
    t.verrou().poser(c).map_err(|m| err(format!("{q} : {m}")))?;
    Ok(tv)
}

fn retirer_colonne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "retirer_colonne";
    let tv = a.first().cloned().unwrap_or(Value::Null);
    let t = tableau_de(&tv).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let nom = nom_colonne(a, 1, q)?;
    let mut t = t.verrou();
    let vrai = colonne_de(&t, nom, q)?.nom.clone();
    t.colonnes.retain(|c| c.nom != vrai);
    drop(t);
    Ok(tv)
}

fn renommer_colonne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "renommer_colonne";
    let tv = a.first().cloned().unwrap_or(Value::Null);
    let t = tableau_de(&tv).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let (ancien, nouveau) = (nom_colonne(a, 1, q)?, nom_colonne(a, 2, q)?);
    let mut t = t.verrou();
    let vrai = colonne_de(&t, ancien, q)?.nom.clone();
    if t.colonnes.iter().any(|c| c.nom == nouveau) {
        return Err(err(format!("{q} : la colonne « {nouveau} » existe déjà")));
    }
    if let Some(c) = t.colonnes.iter_mut().find(|c| c.nom == vrai) {
        c.nom = nouveau.to_string();
    }
    drop(t);
    Ok(tv)
}

/// `ajouter_ligne(t, {"t": 0.5 s, "x": 1.2 m})` ou `ajouter_ligne(t, [0.5, 1.2])`.
fn ajouter_ligne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ajouter_ligne";
    let tv = a.first().cloned().unwrap_or(Value::Null);
    let t = tableau_de(&tv).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let mut t = t.verrou();
    let valeurs: Vec<(String, Value)> = match a.get(1) {
        Some(Value::Dict(d)) => {
            let d = d.0.verrou();
            if t.colonnes.is_empty() {
                for k in d.keys() {
                    t.colonnes.push(Colonne::nombres(k, Unite::vide(), Vec::new(), None));
                }
            }
            for k in d.keys() {
                colonne_de(&t, k, q)?;
            }
            t.colonnes.iter().map(|c| (c.nom.clone(), d.iter().find(|(k, _)| t.colonne(k).is_some_and(|x| x.nom == c.nom)).map_or(Value::Null, |(_, v)| v.clone()))).collect()
        }
        Some(Value::List(l)) => {
            let l = l.0.verrou();
            if l.len() != t.colonnes.len() {
                return Err(err(format!("{q} : {} valeurs pour {} colonnes", l.len(), t.colonnes.len())));
            }
            t.colonnes.iter().zip(l.iter()).map(|(c, v)| (c.nom.clone(), v.clone())).collect()
        }
        _ => return Err(err(format!("{q} : ligne attendue (dictionnaire colonne → valeur, ou liste)"))),
    };
    let vide = t.lignes() == 0;
    for (c, (_, v)) in t.colonnes.iter_mut().zip(valeurs) {
        match (&mut c.textes, v) {
            (Some(tx), Value::Str(s)) => {
                tx.push(s);
                c.v.push(f64::NAN);
            }
            (Some(tx), Value::Null) => {
                tx.push(String::new());
                c.v.push(f64::NAN);
            }
            (None, Value::Str(s)) if vide && c.v.is_empty() => {
                *c = Colonne::textes(&c.nom, vec![s]);
            }
            (None, Value::Null) => {
                c.v.push(f64::NAN);
                if let Some(i) = &mut c.inc {
                    i.push(Vec::new());
                }
            }
            (None, v) => {
                let g = if vide && c.v.is_empty() && c.unite.est_vide() {
                    let g = en_grandeur(&v).ok_or_else(|| err(format!("{q} : « {} » : nombre attendu, pas {}", c.nom, v.type_name())))?;
                    c.unite = g.unite.clone();
                    g
                } else {
                    dans_unite(&v, &c.unite, &format!("{q} (« {} »)", c.nom))?
                };
                c.v.push(g.v);
                match (&mut c.inc, g.inc.is_empty()) {
                    (Some(i), _) => i.push(g.inc),
                    (None, false) => {
                        let mut i = vec![Vec::new(); c.v.len() - 1];
                        i.push(g.inc);
                        c.inc = Some(i);
                    }
                    (None, true) => {}
                }
            }
            (Some(_), v) => return Err(err(format!("{q} : la colonne « {} » est de texte, pas {}", c.nom, v.type_name()))),
        }
    }
    drop(t);
    Ok(tv)
}

/// Indices (à partir de 1, négatifs depuis la fin) → indices internes.
fn indices(v: &Value, n: usize, quoi: &str) -> FariResult<Vec<usize>> {
    let e = match v {
        Value::List(_) => crate::maths::elements(v).unwrap_or_default(),
        autre => vec![autre.clone()],
    };
    let mut r = Vec::new();
    for x in e {
        let k = x.to_int().ok_or_else(|| err(format!("{quoi} : numéro de ligne entier attendu, pas {}", x.type_name())))?;
        let i = if k < 0 { n as i64 + k } else { k - 1 };
        if i < 0 || i >= n as i64 {
            return Err(err(format!("{quoi} : pas de ligne {k} ({n} lignes)")));
        }
        r.push(i as usize);
    }
    Ok(r)
}

/// `sans_lignes(t, [3, 7])` : nouveau tableau sans ces lignes.
fn sans_lignes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "sans_lignes";
    let t = a.first().and_then(tableau_de).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let t = t.verrou();
    let retirer = indices(a.get(1).ok_or_else(|| err(format!("{q} : numéros des lignes attendus")))?, t.lignes(), q)?;
    let garder: Vec<usize> = (0..t.lignes()).filter(|k| !retirer.contains(k)).collect();
    Ok(v_tableau(t.choisir(&garder)))
}

/// `trier(t, "colonne")`, `trier(t, "colonne", vrai)` (décroissant).
fn trier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "trier";
    let t = tableau_de(&a[0]).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let t = t.verrou();
    let c = colonne_de(&t, nom_colonne(a, 1, q)?, q)?;
    let decroissant = a.get(2).is_some_and(Value::is_truthy);
    let mut idx: Vec<usize> = (0..t.lignes()).collect();
    match &c.textes {
        Some(tx) => idx.sort_by(|i, j| tx[*i].cmp(&tx[*j])),
        None => idx.sort_by(|i, j| {
            // Cases vides à la fin.
            match (c.v[*i].is_nan(), c.v[*j].is_nan()) {
                (true, true) => std::cmp::Ordering::Equal,
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => c.v[*i].total_cmp(&c.v[*j]),
            }
        }),
    }
    if decroissant {
        let (mut pleins, vides): (Vec<usize>, Vec<usize>) = idx.into_iter().partition(|k| c.textes.is_some() || !c.v[*k].is_nan());
        pleins.reverse();
        idx = pleins.into_iter().chain(vides).collect();
    }
    Ok(v_tableau(t.choisir(&idx)))
}

/// `filtrer(t, f)` : les lignes pour lesquelles `f(ligne)` est vraie.
fn filtrer(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "filtrer";
    let t = tableau_de(&a[0]).ok_or_else(|| err(format!("{q} : tableau attendu")))?;
    let f = a.get(1).cloned().ok_or_else(|| err(format!("{q} : fonction de la ligne attendue")))?;
    let lignes: Vec<Value> = {
        let t = t.verrou();
        (0..t.lignes()).map(|k| ligne_valeur(&t, k)).collect()
    };
    let mut garder = Vec::new();
    for (k, l) in lignes.into_iter().enumerate() {
        if i.call_value(f.clone(), vec![l], 0)?.is_truthy() {
            garder.push(k);
        }
    }
    let t = t.verrou();
    Ok(v_tableau(t.choisir(&garder)))
}

// ─── Accès : t["x"], t[3], t.colonnes, boucles ───────────────────────────

pub fn indexer_tableau(t: &Mutex<Tableau>, idx: &Value) -> FariResult<Value> {
    let t = t.verrou();
    match idx {
        Value::Str(nom) => Ok(colonne_valeur(colonne_de(&t, nom, "tableau")?)),
        autre => {
            let i = indices(autre, t.lignes(), "tableau")?;
            Ok(ligne_valeur(&t, i[0]))
        }
    }
}

/// `t["v"] <- liste` : pose (ou remplace) une colonne.
pub fn poser_tableau(t: &Mutex<Tableau>, idx: &Value, val: Value) -> FariResult<()> {
    let nom = match idx {
        Value::Str(s) => s.clone(),
        _ => return Err(err("tableau : t[\"colonne\"] <- valeurs (seules les colonnes se remplacent)")),
    };
    let e = crate::maths::elements(&val).ok_or_else(|| err(format!("tableau : liste attendue pour la colonne « {nom} »")))?;
    let c = colonne_depuis(&nom, &e, None, None, "tableau")?;
    t.verrou().poser(c).map_err(|m| err(format!("tableau : {m}")))
}

pub fn parcourir_tableau(t: &Mutex<Tableau>) -> Vec<Value> {
    let t = t.verrou();
    (0..t.lignes()).map(|k| ligne_valeur(&t, k)).collect()
}

pub fn attribut_tableau(t: &Mutex<Tableau>, nom: &str) -> FariResult<Value> {
    let t = t.verrou();
    Ok(match nom {
        "colonnes" | "noms" => liste(t.noms().into_iter().map(Value::Str).collect()),
        "lignes" | "longueur" | "n" => Value::Int(t.lignes() as i64),
        "unites" => dict(t.colonnes.iter().map(|c| (c.nom.clone(), Value::Str(c.unite.to_string()))).collect()),
        autre => match t.colonne(autre) {
            Some(c) => colonne_valeur(c),
            None => return Err(err(format!("tableau : pas d'attribut « {autre} » (colonnes, lignes, unites, ou une colonne : {})", t.noms().join(", ")))),
        },
    })
}

pub fn afficher_tableau(t: &Mutex<Tableau>) -> String {
    let t = t.verrou();
    if t.colonnes.is_empty() {
        return "tableau vide".into();
    }
    t.afficher(30)
}

pub fn copier_tableau(t: &Mutex<Tableau>) -> Value {
    v_tableau(t.verrou().clone())
}

// ─── Ajustements ─────────────────────────────────────────────────────────

const OPTIONS_AJUSTER: Noms = &[
    &["incertitudes", "incertitudes_y", "u_y", "erreurs", "erreurs_y"],
    &["incertitudes_x", "u_x", "erreurs_x"],
    &["depart", "initial", "valeurs_initiales"],
    &["parametres"],
    &["variable"],
    &["unites", "unites_parametres"],
    &["entre", "intervalle"],
];

/// Unités des paramètres d'un modèle nommé (et facteurs des unités fusionnées).
fn unites_parametres(m: &Modele, ux: &Unite, uy: &Unite) -> Vec<(Unite, f64)> {
    let un = || (Unite::vide(), 1.0);
    let inv = || produit(&Unite::vide(), ux, -1);
    let rad = unite::lire("rad").unwrap_or_default();
    match m {
        Modele::Lineaire => vec![produit(uy, ux, -1)],
        Modele::Affine => vec![produit(uy, ux, -1), (uy.clone(), 1.0)],
        Modele::Polynome(d) => (0..=*d).map(|k| produit(uy, &ux.puissance(k as i8), -1)).collect(),
        Modele::Exponentielle => vec![(uy.clone(), 1.0), inv()],
        Modele::Decroissance => vec![(uy.clone(), 1.0), (ux.clone(), 1.0), (uy.clone(), 1.0)],
        // a·x^b : l'unité de a n'en est une que si x n'en a pas.
        Modele::Puissance => vec![if ux.est_vide() { (uy.clone(), 1.0) } else { un() }, un()],
        Modele::Logarithme => vec![(uy.clone(), 1.0), (uy.clone(), 1.0)],
        Modele::Gauss | Modele::Lorentz => vec![(uy.clone(), 1.0), (ux.clone(), 1.0), (ux.clone(), 1.0)],
        Modele::Sinus => vec![(uy.clone(), 1.0), if ux.est_vide() { un() } else { produit(&rad, ux, -1) }, if ux.est_vide() { un() } else { (rad.clone(), 1.0) }, (uy.clone(), 1.0)],
        Modele::Logistique => vec![(uy.clone(), 1.0), inv(), (ux.clone(), 1.0)],
        Modele::Libre(n) => vec![un(); *n],
    }
}

/// Évalue le modèle (fonction Fari, expression ou modèle nommé).
fn evaluer(i: &mut Interpreter, m: &Modele, forme: &Forme, x: f64, p: &[f64]) -> Result<f64, String> {
    match forme {
        Forme::Nomme => Ok(m.f(x, p)),
        Forme::Fonction(f) => {
            let mut args = vec![Value::Float(x)];
            args.extend(p.iter().map(|v| Value::Float(*v)));
            let r = i.call_value(f.clone(), args, 0).map_err(|e| e.message)?;
            match en_grandeur(&r) {
                Some(g) => Ok(g.v),
                None => crate::maths::valeur_reelle(&r).map_err(|e| e.message),
            }
        }
        Forme::Expression(s, vars) => Ok(s.evaluer(&|v| vars.iter().position(|w| &**w == v).map(|k| if k == 0 { x } else { p[k - 1] })).unwrap_or(f64::NAN)),
    }
}

/// Racine de Cholesky (covariance presque définie positive tolérée).
fn cholesky(c: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = c.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s: f64 = c[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            if i == j {
                l[i][i] = if s > 0.0 { s.sqrt() } else { 0.0 };
            } else {
                l[i][j] = if l[j][j] > 0.0 { s / l[j][j] } else { 0.0 };
            }
        }
    }
    l
}

fn ajuster(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ajuster";
    let (mut x, mut y, k) = deux_series(a, q)?;
    let modele_v = a.get(k).filter(|v| !matches!(v, Value::Dict(_)));
    let io = if modele_v.is_some() { k + 1 } else { k };
    let o = opts(a, io, q, OPTIONS_AJUSTER)?;
    // Points retenus : option « entre » [a, b] sur x.
    if let Some(v) = opt(&o, &["entre", "intervalle"]) {
        let e = crate::maths::elements(v).filter(|e| e.len() == 2).ok_or_else(|| err(format!("{q} : « entre » attend [x_min, x_max]")))?;
        let (lo, hi) = (dans_unite(&e[0], &x.unite, q)?.v, dans_unite(&e[1], &x.unite, q)?.v);
        let garder: Vec<usize> = (0..x.v.len()).filter(|&k| x.v[k] >= lo && x.v[k] <= hi).collect();
        x = x.choisir(&garder);
        y = y.choisir(&garder);
    }
    let n = x.v.len();
    let sy = match incertitudes_opt(&o, &["incertitudes", "incertitudes_y", "u_y", "erreurs", "erreurs_y"], &y, q)? {
        Some(u) => Some(u),
        None => y.u(),
    };
    let sx = match incertitudes_opt(&o, &["incertitudes_x", "u_x", "erreurs_x"], &x, q)? {
        Some(u) => Some(u),
        None => x.u(),
    };
    let sy = sy.filter(|u| u.iter().any(|v| *v > 0.0));
    let sx = sx.filter(|u| u.iter().any(|v| *v > 0.0));
    if let Some(u) = &sy {
        if let Some(k) = u.iter().position(|v| !positif(*v)) {
            return Err(err(format!("{q} : le point {} n'a pas d'incertitude en y (toutes doivent être positives, ou aucune)", k + 1)));
        }
    }
    // Modèle.
    let (modele, forme, noms): (Modele, Forme, Vec<String>) = match modele_v {
        None => (Modele::Affine, Forme::Nomme, Modele::Affine.parametres()),
        Some(Value::Str(s)) => {
            let m = Modele::depuis_nom(&normaliser(s)).ok_or_else(|| {
                let e = err(format!("{q} : modèle « {s} » inconnu (affine, lineaire, polynome2…, exponentielle, decroissance, puissance, logarithme, gauss, lorentz, sinus, logistique ; ou une fonction, ou une expression)"));
                let noms = ["affine", "lineaire", "parabole", "cubique", "exponentielle", "decroissance", "puissance", "logarithme", "gauss", "lorentz", "sinus", "logistique"];
                match crate::error::suggest(&normaliser(s), noms.iter().copied()) {
                    Some(p) => e.with_hint(p),
                    None => e,
                }
            })?;
            let noms = m.parametres();
            (m, Forme::Nomme, noms)
        }
        Some(f @ Value::Func(fd)) => {
            if fd.params.len() < 2 {
                return Err(err(format!("{q} : la fonction doit prendre x puis les paramètres : savir f(x, a, b)")));
            }
            let noms: Vec<String> = fd.params[1..].to_vec();
            (Modele::Libre(noms.len()), Forme::Fonction(f.clone()), noms)
        }
        Some(Value::Sym(s)) => {
            let s = match &**s {
                Sym::Egal(_, d) => (**d).clone(),
                autre => autre.clone(),
            };
            let variable = match opt(&o, &["variable"]) {
                Some(Value::Str(v)) => v.clone(),
                Some(Value::Sym(v)) => sym::affichage::afficher(v),
                _ => "x".into(),
            };
            let toutes = s.variables();
            if !toutes.iter().any(|v| **v == *variable) {
                return Err(err(format!("{q} : l'expression ne contient pas la variable « {variable} » (option \"variable\" pour en choisir une autre)")));
            }
            let noms: Vec<String> = match opt(&o, &["parametres"]) {
                Some(v) => crate::maths::elements(v).unwrap_or_default().iter().map(|p| match p {
                    Value::Sym(s) => sym::affichage::afficher(s),
                    autre => autre.to_display(),
                }).collect(),
                None => toutes.iter().filter(|v| ***v != *variable).map(|v| v.to_string()).collect(),
            };
            for v in &toutes {
                if **v != *variable && !noms.iter().any(|n| **n == **v) {
                    return Err(err(format!("{q} : « {v} » n'est ni la variable ni un paramètre")));
                }
            }
            if noms.is_empty() {
                return Err(err(format!("{q} : l'expression n'a aucun paramètre à ajuster")));
            }
            let mut vars: Vec<Arc<str>> = vec![Arc::from(variable.as_str())];
            vars.extend(noms.iter().map(|n| Arc::from(n.as_str())));
            (Modele::Libre(noms.len()), Forme::Expression(s, vars), noms)
        }
        Some(v) => return Err(err(format!("{q} : modèle attendu (nom comme \"affine\", fonction ou expression), pas {}", v.type_name()))),
    };
    let kp = noms.len();
    if n < kp {
        return Err(err(format!("{q} : {n} points pour {kp} paramètres : il en faut au moins autant")));
    }
    // Unités des paramètres.
    let mut unites = unites_parametres(&modele, &x.unite, &y.unite);
    for (k, v) in dict_opt(&o, &["unites", "unites_parametres"]) {
        let pos = noms.iter().position(|n| *n == k).ok_or_else(|| err(format!("{q} : pas de paramètre « {k} » (paramètres : {})", noms.join(", "))))?;
        unites[pos] = (unite_de_texte(&v, q)?, 1.0);
    }
    // Valeurs de départ.
    let mut p0 = match &forme {
        Forme::Nomme => ajustement::depart(&modele, &x.v, &y.v).unwrap_or_else(|| vec![1.0; kp]),
        _ => vec![1.0; kp],
    };
    match opt(&o, &["depart", "initial", "valeurs_initiales"]) {
        None => {}
        Some(Value::Dict(d)) => {
            for (k, v) in d.0.verrou().iter() {
                let pos = noms.iter().position(|n| n == k).ok_or_else(|| err(format!("{q} : départ : pas de paramètre « {k} » (paramètres : {})", noms.join(", "))))?;
                p0[pos] = dans_unite(v, &unites[pos].0, q)?.v / unites[pos].1;
            }
        }
        Some(v @ Value::List(_)) => {
            let e = crate::maths::elements(v).unwrap_or_default();
            if e.len() != kp {
                return Err(err(format!("{q} : départ : {} valeurs pour {kp} paramètres", e.len())));
            }
            for (pos, v) in e.iter().enumerate() {
                p0[pos] = dans_unite(v, &unites[pos].0, q)?.v / unites[pos].1;
            }
        }
        Some(v) => return Err(err(format!("{q} : départ : dictionnaire ou liste attendu, pas {}", v.type_name()))),
    }
    let res = {
        let mut f = |xv: f64, p: &[f64]| evaluer(i, &modele, &forme, xv, p);
        ajustement::ajuster(&modele, &mut f, &x.v, &y.v, sy.as_deref(), sx.as_deref(), p0).map_err(|m| err(format!("{q} : {m}")))?
    };
    // Composantes corrélées des paramètres (Cholesky), sur de nouvelles mesures.
    let l = cholesky(&res.cov);
    let sources: Vec<u64> = (0..kp).map(|_| nouvelle_source()).collect();
    let composantes: Vec<Vec<(u64, f64)>> = (0..kp).map(|r| (0..=r).filter(|&c| l[r][c] != 0.0).map(|c| (sources[c], l[r][c])).collect()).collect();
    let formule = match &forme {
        Forme::Nomme => ecrire_formule(&modele, &noms, &x.nom, &y.nom),
        Forme::Fonction(Value::Func(f)) => format!("{} = {}({})", nom_ou(&y.nom, "y"), f.name, std::iter::once(nom_ou(&x.nom, "x")).chain(noms.iter().map(String::as_str)).collect::<Vec<_>>().join(", ")),
        Forme::Fonction(_) => String::new(),
        Forme::Expression(s, _) => format!("{} = {}", nom_ou(&y.nom, "y"), sym::affichage::afficher(s)),
    };
    // Paramètres affichés (et leurs composantes) = paramètres bruts × facteur d'unité.
    let aj = Ajustement {
        modele,
        forme,
        noms,
        unites: unites.iter().map(|u| u.0.clone()).collect(),
        formule,
        res,
        composantes: composantes.iter().zip(&unites).map(|(c, u)| c.iter().map(|(s, v)| (*s, v * u.1)).collect()).collect(),
        xs: x.v.clone(),
        ys: y.v.clone(),
        sx,
        sy,
        unite_x: x.unite.clone(),
        unite_y: y.unite.clone(),
        nom_x: x.nom.clone(),
        nom_y: y.nom.clone(),
        facteurs: unites.iter().map(|u| u.1).collect(),
    };
    Ok(v_ajustement(aj))
}

fn nom_ou<'a>(n: &'a str, defaut: &'a str) -> &'a str {
    if n.is_empty() { defaut } else { n }
}

/// Valeur arrondie à la précision de son incertitude (deux chiffres de u).
fn valeur_arrondie(v: f64, u: f64) -> String {
    if !(u > 0.0 && u.is_finite() && v.is_finite()) {
        return court(v);
    }
    let pos = u.log10().floor() as i32 - 1;
    let r = (v / 10f64.powi(pos)).round() * 10f64.powi(pos);
    if r == 0.0 {
        return "0".into();
    }
    let e = r.abs().log10().floor() as i32;
    if (-4..9).contains(&e) {
        format!("{:.*}", (-pos).max(0) as usize, r)
    } else {
        fmt_chiffres(r, (e - pos + 1).clamp(1, 17) as usize)
    }
}

/// Formule d'un modèle nommé ; `p` : noms ou valeurs des paramètres (les
/// termes de valeur nulle sont omis).
fn ecrire_formule(m: &Modele, p: &[String], x: &str, y: &str) -> String {
    let (x, y) = (nom_ou(x, "x"), nom_ou(y, "y"));
    let nul = |s: &str| s.parse::<f64>().is_ok_and(|v| v == 0.0);
    // « + c » (rien si c est nul).
    let plus = |s: &str| if nul(s) { String::new() } else { match s.strip_prefix('-') {
        Some(r) => format!(" − {r}"),
        None => format!(" + {s}"),
    } };
    // « x − x0 » (x seul si x0 est nul).
    let moins = |s: &str| if nul(s) { x.to_string() } else { match s.strip_prefix('-') {
        Some(r) => format!("{x} + {r}"),
        None => format!("{x} − {s}"),
    } };
    // Paramètre suivi d'un signe : « + 0.97 » ou « − 0.97 ».
    let signe = |s: &str| match s.strip_prefix('-') {
        Some(r) => format!(" − {r}"),
        None => format!(" + {s}"),
    };
    let xp = if x.chars().count() > 1 { format!("({x})") } else { x.to_string() };
    match m {
        Modele::Lineaire => format!("{y} = {}·{x}", p[0]),
        Modele::Affine | Modele::Polynome(_) => {
            // Coefficients par puissance croissante (affine : a·x + b).
            let c: Vec<&String> = if matches!(m, Modele::Affine) { vec![&p[1], &p[0]] } else { p.iter().collect() };
            let mut termes: Vec<String> = Vec::new();
            for k in (0..c.len()).rev() {
                if nul(c[k]) {
                    continue;
                }
                let puiss = if k <= 1 { String::new() } else { unite::exposant(k as i8) };
                let terme = if k == 0 { c[0].clone() } else { format!("{}·{}{puiss}", c[k], if k == 1 { x } else { &xp }) };
                termes.push(terme);
            }
            // Affine : a·x + b ; polynômes : du degré 0 au plus haut.
            if matches!(m, Modele::Polynome(_)) {
                termes.reverse();
            }
            match termes.split_first() {
                None => format!("{y} = 0"),
                Some((t0, reste)) => {
                    let mut t = format!("{y} = {}", t0.replacen('-', "−", 1));
                    for r in reste {
                        t.push_str(&signe(r));
                    }
                    t
                }
            }
        }
        Modele::Exponentielle => format!("{y} = {}·exp({}·{x})", p[0], p[1]),
        Modele::Decroissance => format!("{y} = {}·exp(−{x}/{}){}", p[0], p[1], plus(&p[2])),
        Modele::Puissance => format!("{y} = {}·{xp}^{}", p[0], p[1]),
        Modele::Logarithme => format!("{y} = {}·ln({x}){}", p[0], plus(&p[1])),
        Modele::Gauss => format!("{y} = {}·exp(−({})²/(2·{}²))", p[0], moins(&p[1]), p[2]),
        Modele::Lorentz => format!("{y} = {}/(1 + (({})/{})²)", p[0], moins(&p[1]), p[2]),
        Modele::Sinus => format!("{y} = {}·sin({}·{x}{}){}", p[0], p[1], plus(&p[2]), plus(&p[3])),
        Modele::Logistique => format!("{y} = {}/(1 + exp(−{}·({})))", p[0], p[1], moins(&p[2])),
        Modele::Libre(_) => String::new(),
    }
}

/// Formule avec les valeurs ajustées.
fn formule_valeurs(aj: &Ajustement) -> String {
    let vals: Vec<String> = (0..aj.noms.len()).map(|k| valeur_arrondie(aj.res.p[k] * aj.facteurs[k], aj.res.cov[k][k].max(0.0).sqrt() * aj.facteurs[k].abs())).collect();
    match &aj.forme {
        Forme::Nomme => ecrire_formule(&aj.modele, &vals, &aj.nom_x, &aj.nom_y),
        Forme::Expression(s, vars) => {
            let mut e = s.clone();
            for (k, v) in vars.iter().skip(1).enumerate() {
                if let Some(c) = sym::depuis_valeur(&Value::Float(aj.res.p[k])) {
                    e = e.substituer(&Sym::Var(v.clone()), &c);
                }
            }
            format!("{} = {}", nom_ou(&aj.nom_y, "y"), sym::affichage::afficher(&e))
        }
        Forme::Fonction(_) => {
            let p: Vec<String> = aj.noms.iter().zip(&vals).zip(&aj.unites).map(|((n, v), u)| format!("{n} = {}", crate::science::grandeur::avec_unite(v, u))).collect();
            format!("{} ; {}", aj.formule, p.join(", "))
        }
    }
}

/// Paramètre k en grandeur (unité, composantes corrélées).
fn parametre(aj: &Ajustement, k: usize) -> Value {
    g_toujours(Grandeur { v: aj.res.p[k] * aj.facteurs[k], unite: aj.unites[k].clone(), inc: aj.composantes[k].clone(), chiffres: None })
}

fn verdict(aj: &Ajustement) -> String {
    let r = &aj.res;
    if r.dispersion {
        return "incertitudes des paramètres estimées d'après la dispersion des points (aucune incertitude de mesure donnée)".into();
    }
    if r.ddl == 0 {
        return "autant de paramètres que de points : le χ² ne dit rien".into();
    }
    if r.p_valeur < 0.01 {
        "χ² trop grand : le modèle ne décrit pas les mesures, ou les incertitudes sont sous-estimées".into()
    } else if r.p_valeur < 0.05 {
        "χ² un peu grand : accord douteux entre le modèle et les mesures".into()
    } else if r.p_valeur > 0.99 {
        "χ² très petit : les incertitudes semblent surestimées".into()
    } else {
        "modèle compatible avec les mesures et leurs incertitudes".into()
    }
}

pub fn afficher_ajustement(aj: &Ajustement) -> String {
    let r = &aj.res;
    let mut t = format!("ajustement {} : {}   ({} points)", aj.modele.nom(), if aj.formule.is_empty() { formule_valeurs(aj) } else { aj.formule.clone() }, aj.xs.len());
    let large = aj.noms.iter().map(|n| n.chars().count()).max().unwrap_or(1);
    for (k, n) in aj.noms.iter().enumerate() {
        let g = match parametre(aj, k) {
            Value::Science(s) => crate::science::afficher(&s),
            autre => autre.to_display(),
        };
        t.push_str(&format!("\n  {n}{} = {g}", " ".repeat(large - n.chars().count())));
    }
    if r.dispersion {
        let s = (r.chi2 / r.ddl.max(1) as f64).sqrt();
        t.push_str(&format!("\n  R² = {} ; écart type des résidus {} (incertitudes estimées d'après la dispersion)", court(r.r2), crate::science::grandeur::avec_unite(&court(s), &aj.unite_y)));
    } else {
        t.push_str(&format!("\n  χ² = {} pour {} ddl (χ²/ddl = {}, p = {}) ; R² = {}", court(r.chi2), r.ddl, court(r.chi2 / r.ddl.max(1) as f64), court(r.p_valeur), court(r.r2)));
    }
    t
}

pub fn attribut_ajustement(aj: &Ajustement, nom: &str) -> FariResult<Value> {
    let r = &aj.res;
    let kp = aj.noms.len();
    let matrice = |m: Vec<Vec<f64>>| crate::maths::matrice::Mat::depuis_lignes(m.into_iter().map(|l| l.into_iter().map(Value::Float).collect()).collect()).en_valeur();
    Ok(match nom {
        "parametres" => dict((0..kp).map(|k| (aj.noms[k].clone(), parametre(aj, k))).collect()),
        "noms" | "noms_parametres" => liste(aj.noms.iter().cloned().map(Value::Str).collect()),
        "valeurs" => nombres(&(0..kp).map(|k| r.p[k] * aj.facteurs[k]).collect::<Vec<_>>()),
        "incertitudes" => nombres(&(0..kp).map(|k| r.cov[k][k].max(0.0).sqrt() * aj.facteurs[k].abs()).collect::<Vec<_>>()),
        "chi2" | "khi2" => Value::Float(r.chi2),
        "chi2_reduit" | "khi2_reduit" => Value::Float(r.chi2 / r.ddl.max(1) as f64),
        "ddl" => Value::Int(r.ddl as i64),
        "p_valeur" | "p" => Value::Float(r.p_valeur),
        "r2" => Value::Float(r.r2),
        "n" => Value::Int(aj.xs.len() as i64),
        "iterations" => Value::Int(r.iterations as i64),
        "residus" => liste(r.residus.iter().zip(&r.sigmas).map(|(e, s)| {
            if r.dispersion { g_v(Grandeur::new(*e, aj.unite_y.clone())) } else { g_v(Grandeur::mesure(*e, *s, aj.unite_y.clone())) }
        }).collect()),
        "residus_normalises" => nombres(&r.residus.iter().zip(&r.sigmas).map(|(e, s)| if r.dispersion { e / (r.chi2 / r.ddl.max(1) as f64).sqrt() } else { e / s }).collect::<Vec<_>>()),
        "covariance" => matrice((0..kp).map(|a| (0..kp).map(|b| r.cov[a][b] * aj.facteurs[a] * aj.facteurs[b]).collect()).collect()),
        "correlation" => matrice((0..kp).map(|a| (0..kp).map(|b| {
            let d = (r.cov[a][a] * r.cov[b][b]).sqrt();
            if d > 0.0 { r.cov[a][b] / d } else if a == b { 1.0 } else { 0.0 }
        }).collect()).collect()),
        "modele" => Value::Str(aj.modele.nom()),
        "formule" => Value::Str(formule_valeurs(aj)),
        "formule_generale" => Value::Str(aj.formule.clone()),
        "x" => serie_ajustement(aj, true).valeurs(),
        "y" => serie_ajustement(aj, false).valeurs(),
        "verdict" | "conclusion" => Value::Str(verdict(aj)),
        "incertitudes_estimees" => Value::Bool(r.dispersion),
        autre => match aj.noms.iter().position(|n| n == autre) {
            Some(k) => parametre(aj, k),
            None => return Err(err(format!("ajustement : pas d'attribut « {autre} » (parametres, {}, chi2, chi2_reduit, ddl, p_valeur, r2, residus, covariance, correlation, formule…)", aj.noms.join(", ")))),
        },
    })
}

pub fn indexer_ajustement(aj: &Ajustement, idx: &Value) -> FariResult<Value> {
    match idx {
        Value::Str(n) => attribut_ajustement(aj, n),
        autre => {
            let k = indices(autre, aj.noms.len(), "ajustement")?;
            Ok(parametre(aj, k[0]))
        }
    }
}

fn serie_ajustement(aj: &Ajustement, en_x: bool) -> Serie {
    let (v, u, unite, nom) = if en_x { (&aj.xs, &aj.sx, &aj.unite_x, &aj.nom_x) } else { (&aj.ys, &aj.sy, &aj.unite_y, &aj.nom_y) };
    Serie {
        v: v.clone(),
        inc: u.as_ref().map(|u| u.iter().map(|x| if *x > 0.0 { vec![(nouvelle_source(), *x)] } else { Vec::new() }).collect()),
        unite: unite.clone(),
        nom: nom.clone(),
        lignes: (0..v.len()).collect(),
    }
}

/// Valeur du modèle en x, avec l'incertitude due aux paramètres (et à x).
fn prediction(i: &mut Interpreter, aj: &Ajustement, x: &Grandeur) -> FariResult<Grandeur> {
    let p = &aj.res.p;
    let f0 = evaluer(i, &aj.modele, &aj.forme, x.v, p).map_err(err)?;
    let mut termes: Vec<(Inc, f64)> = Vec::new();
    let mut q = p.clone();
    for k in 0..p.len() {
        let h = 1e-7 * p[k].abs().max(1e-7);
        q[k] = p[k] + h;
        let a = evaluer(i, &aj.modele, &aj.forme, x.v, &q).map_err(err)?;
        q[k] = p[k] - h;
        let b = evaluer(i, &aj.modele, &aj.forme, x.v, &q).map_err(err)?;
        q[k] = p[k];
        // Composantes affichées = brutes × facteur : on revient aux brutes.
        termes.push((aj.composantes[k].clone(), (a - b) / (2.0 * h) / aj.facteurs[k]));
    }
    if !x.inc.is_empty() {
        let h = 1e-7 * x.v.abs().max(1e-7);
        let a = evaluer(i, &aj.modele, &aj.forme, x.v + h, p).map_err(err)?;
        let b = evaluer(i, &aj.modele, &aj.forme, x.v - h, p).map_err(err)?;
        termes.push((x.inc.clone(), (a - b) / (2.0 * h)));
    }
    let inc = fusion(termes.iter().map(|(c, w)| (c, *w)));
    Ok(Grandeur { v: f0, unite: aj.unite_y.clone(), inc, chiffres: None })
}

/// `predire(aj, x)` : y prévu par le modèle, avec son incertitude.
fn predire(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "predire";
    let aj = ajustement_de(a, q)?.clone();
    let x = a.get(1).ok_or_else(|| err(format!("{q} : valeur de x attendue")))?;
    let une = |i: &mut Interpreter, v: &Value| -> FariResult<Value> {
        let g = dans_unite(v, &aj.unite_x, q)?;
        Ok(g_v(prediction(i, &aj, &g)?))
    };
    match x {
        Value::List(_) => {
            let e = crate::maths::elements(x).unwrap_or_default();
            let mut r = Vec::with_capacity(e.len());
            for v in &e {
                r.push(une(i, v)?);
            }
            Ok(liste(r))
        }
        autre => une(i, autre),
    }
}

const OPTIONS_TRACE: Noms = &[
    &["fichier"], &["titre"], &["taille", "largeur", "hauteur"], &["grille"], &["axes"], &["legende"],
    &["etiquette_x", "nom_x"], &["etiquette_y", "nom_y"], &["x", "xmin", "xmax"], &["y", "ymin", "ymax"],
    &["echelle_x", "log_x"], &["echelle_y", "log_y"], &["bande"], &["normalises"], &["relier", "lignes"],
    &["couleur"], &["nom"], &["orthonorme"],
];

/// Options de la figure seule (sans celles des tracés).
fn options_figure(o: &IndexMap<String, Value>) -> IndexMap<String, Value> {
    o.iter().filter(|(k, _)| !matches!(k.as_str(), "bande" | "normalises" | "relier" | "lignes" | "couleur" | "nom")).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// Ajoute les mesures et la courbe du modèle à la figure en cours.
fn dessiner_ajustement(i: &mut Interpreter, aj: &Ajustement, o: &IndexMap<String, Value>) -> FariResult<()> {
    let x = serie_ajustement(aj, true);
    let y = serie_ajustement(aj, false);
    crate::maths::courbes::etiquettes_par_defaut(&x.etiquette(), &y.etiquette());
    let pts: Vec<(f64, f64)> = aj.xs.iter().copied().zip(aj.ys.iter().copied()).collect();
    let erreurs: Vec<(f64, f64)> = if aj.sx.is_some() || aj.sy.is_some() {
        (0..pts.len()).map(|k| (aj.sx.as_ref().map_or(0.0, |u| u[k]), aj.sy.as_ref().map_or(0.0, |u| u[k]))).collect()
    } else {
        Vec::new()
    };
    let mut op: IndexMap<String, Value> = IndexMap::new();
    if let Some(c) = opt(o, &["couleur"]) {
        op.insert("couleur".into(), c.clone());
    }
    let nom = match opt(o, &["nom"]) {
        Some(v) => v.to_display(),
        None => "mesures".into(),
    };
    crate::maths::courbes::ajouter_points(pts, erreurs, Some(nom), &op)?;
    // Courbe du modèle sur l'étendue des x (au pas logarithmique si l'axe l'est).
    let (lo, hi) = aj.xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
    let log = crate::maths::courbes::echelle_log_x() && lo > 0.0;
    let marge = if log { 1.0 } else { 0.02 * (hi - lo) };
    let (lo, hi) = (lo - marge * (!log as u8 as f64), hi + marge * (!log as u8 as f64));
    let n = 400;
    let mut courbe = Vec::with_capacity(n + 1);
    let mut bas = Vec::new();
    let mut haut = Vec::new();
    let bande = opt(o, &["bande"]).is_some_and(Value::is_truthy);
    for k in 0..=n {
        let s = k as f64 / n as f64;
        let xv = if log { lo * (hi / lo).powf(s) } else { lo + (hi - lo) * s };
        let g = prediction(i, aj, &Grandeur::nombre(xv))?;
        courbe.push((xv, g.v));
        if bande {
            bas.push((xv, g.v - g.u()));
            haut.push((xv, g.v + g.u()));
        }
    }
    let mut om: IndexMap<String, Value> = IndexMap::new();
    if let Some(Value::Str(c)) = opt(o, &["couleur"]) {
        om.insert("couleur".into(), Value::Str(c.clone()));
    }
    crate::maths::courbes::ajouter_ligne(courbe, Some(formule_valeurs(aj)), &om)?;
    if bande {
        crate::maths::courbes::ajouter_bande(bas, haut);
    }
    Ok(())
}

/// `tracer_ajustement(aj, options)` : mesures (barres d'erreur) et modèle.
fn tracer_ajustement(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "tracer_ajustement";
    let aj = ajustement_de(a, q)?.clone();
    let o = opts(a, 1, q, OPTIONS_TRACE)?;
    crate::maths::courbes::nouvelle_figure(&options_figure(&o))?;
    dessiner_ajustement(i, &aj, &o)?;
    crate::maths::courbes::montrer(i, &o)
}

/// `courbe_ajustement(aj)` : ajoute mesures et modèle à la figure en cours.
fn courbe_ajustement(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "courbe_ajustement";
    let aj = ajustement_de(a, q)?.clone();
    let o = opts(a, 1, q, &[&["bande"], &["couleur"], &["nom"]])?;
    dessiner_ajustement(i, &aj, &o)?;
    Ok(Value::Null)
}

/// `tracer_residus(aj, options)` : résidus et leurs barres d'erreur.
fn tracer_residus(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "tracer_residus";
    let aj = ajustement_de(a, q)?.clone();
    let o = opts(a, 1, q, OPTIONS_TRACE)?;
    let r = &aj.res;
    let normalises = opt(&o, &["normalises"]).is_some_and(Value::is_truthy);
    let mut of = options_figure(&o);
    if !of.contains_key("titre") {
        of.insert("titre".into(), Value::Str(if normalises { "Résidus normalisés".into() } else { "Résidus".into() }));
    }
    crate::maths::courbes::nouvelle_figure(&of)?;
    let x = serie_ajustement(&aj, true);
    let ey = if normalises { String::new() } else { format!("{} − modèle{}", nom_ou(&aj.nom_y, "y"), if aj.unite_y.est_vide() { String::new() } else { format!(" ({})", aj.unite_y) }) };
    crate::maths::courbes::etiquettes_par_defaut(&x.etiquette(), &ey);
    let s_disp = (r.chi2 / r.ddl.max(1) as f64).sqrt();
    let pts: Vec<(f64, f64)> = aj.xs.iter().zip(&r.residus).zip(&r.sigmas).map(|((x, e), s)| {
        let d = if r.dispersion { s_disp } else { *s };
        (*x, if normalises { e / d } else { *e })
    }).collect();
    let erreurs: Vec<(f64, f64)> = if normalises || r.dispersion { Vec::new() } else { r.sigmas.iter().map(|s| (0.0, *s)).collect() };
    let (lo, hi) = aj.xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
    crate::maths::courbes::ajouter_reference(vec![(lo, 0.0), (hi, 0.0)]);
    crate::maths::courbes::ajouter_points(pts, erreurs, None, &IndexMap::new())?;
    crate::maths::courbes::montrer(i, &o)
}

/// `tracer_mesures(t, "x", "y", options)` ou `tracer_mesures(xs, ys, options)`.
fn tracer_mesures(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "tracer_mesures";
    let (x, y, k) = deux_series(a, q)?;
    let o = opts(a, k, q, OPTIONS_TRACE)?;
    crate::maths::courbes::nouvelle_figure(&options_figure(&o))?;
    crate::maths::courbes::etiquettes_par_defaut(&x.etiquette(), &y.etiquette());
    let (ux, uy) = (x.u(), y.u());
    let erreurs: Vec<(f64, f64)> = if ux.is_some() || uy.is_some() {
        (0..x.v.len()).map(|k| (ux.as_ref().map_or(0.0, |u| u[k]), uy.as_ref().map_or(0.0, |u| u[k]))).collect()
    } else {
        Vec::new()
    };
    let pts: Vec<(f64, f64)> = x.v.iter().copied().zip(y.v.iter().copied()).collect();
    let mut op: IndexMap<String, Value> = IndexMap::new();
    for c in ["couleur", "nom"] {
        if let Some(v) = opt(&o, &[c]) {
            op.insert(c.into(), v.clone());
        }
    }
    if opt(&o, &["relier", "lignes"]).is_some_and(Value::is_truthy) {
        crate::maths::courbes::ajouter_ligne(pts.clone(), None, &op)?;
    }
    crate::maths::courbes::ajouter_points(pts, erreurs, None, &op)?;
    crate::maths::courbes::montrer(i, &o)
}

// ─── Statistiques ────────────────────────────────────────────────────────

fn g(v: f64, s: &Serie) -> Value {
    g_v(Grandeur::new(v, s.unite.clone()))
}

fn resume_serie(s: &Serie) -> Value {
    let v = &s.v;
    let n = v.len();
    let m = signal::moyenne(v);
    let et = if n > 1 { signal::ecart_type(v) } else { 0.0 };
    let (mi, ma) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
    dict(vec![
        ("n".into(), Value::Int(n as i64)),
        ("moyenne".into(), g(m, s)),
        ("ecart_type".into(), g(et, s)),
        ("incertitude_type".into(), g(et / (n as f64).sqrt(), s)),
        ("mesure".into(), g_toujours(Grandeur::mesure(m, et / (n as f64).sqrt(), s.unite.clone()))),
        ("mediane".into(), g(signal::mediane(v), s)),
        ("q1".into(), g(signal::quantile(v, 0.25), s)),
        ("q3".into(), g(signal::quantile(v, 0.75), s)),
        ("min".into(), g(mi, s)),
        ("max".into(), g(ma, s)),
        ("etendue".into(), g(ma - mi, s)),
    ])
}

/// `resume(mesures)` ou `resume(t)` (chaque colonne de nombres).
fn resume(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "resume";
    if let (Some(t), 1) = (a.first().and_then(tableau_de), a.len()) {
        let t = t.verrou();
        let mut r = Vec::new();
        for c in t.colonnes.iter().filter(|c| !c.est_texte()) {
            let mut s = serie_colonne(&t, &c.nom, q)?;
            sans_vides(&mut [&mut s]);
            if !s.v.is_empty() {
                r.push((c.nom.clone(), resume_serie(&s)));
            }
        }
        return Ok(dict(r));
    }
    let (s, k) = une_serie(a, q)?;
    if a.len() > k {
        return Err(err(format!("{q} : trop d'arguments")));
    }
    if s.v.is_empty() {
        return Err(err(format!("{q} : aucune valeur")));
    }
    Ok(resume_serie(&s))
}

/// Moyenne pondérée par 1/u² : `moyenne_ponderee(mesures)`,
/// `moyenne_ponderee(valeurs, incertitudes)` ou `(t, "colonne")`.
fn moyenne_ponderee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "moyenne_ponderee";
    let (mut s, k) = une_serie(a, q)?;
    let mut k = k;
    if let Some(u) = a.get(k).filter(|v| matches!(v, Value::List(_))) {
        let mut o = IndexMap::new();
        o.insert("u".to_string(), u.clone());
        let us = incertitudes_opt(&o, &["u"], &s, q)?.unwrap_or_default();
        s.inc = Some(us.iter().map(|x| if *x > 0.0 { vec![(nouvelle_source(), *x)] } else { Vec::new() }).collect());
        k += 1;
    }
    let o = opts(a, k, q, &[&["birge", "agrandir"]])?;
    let u = s.u().ok_or_else(|| err(format!("{q} : il faut des mesures avec incertitudes (ou les incertitudes en deuxième argument)")))?;
    if let Some(p) = u.iter().position(|x| !positif(*x)) {
        return Err(err(format!("{q} : la mesure {} n'a pas d'incertitude", p + 1)));
    }
    let w: Vec<f64> = u.iter().map(|x| 1.0 / (x * x)).collect();
    let sw: f64 = w.iter().sum();
    let poids: Poids = vec![w.iter().enumerate().map(|(k, x)| (k, x / sw)).collect()];
    let mut r = combiner(&s, &poids, s.unite.clone(), "");
    let (_, _, chi2r) = signal::moyenne_ponderee(&s.v, &u).unwrap_or((0.0, 0.0, 1.0));
    // Facteur de Birge : incertitude agrandie quand les mesures se dispersent plus que prévu.
    if opt(&o, &["birge", "agrandir"]).is_some_and(Value::is_truthy) && chi2r > 1.0 {
        let f = chi2r.sqrt();
        for c in r.inc.iter_mut().flatten().flatten() {
            c.1 *= f;
        }
    }
    Ok(g_toujours(r.grandeur(0)))
}

const OPTIONS_ABERRANTES: Noms = &[&["methode"], &["seuil", "alpha", "risque"]];

fn aberrantes(a: &[Value], q: &str) -> FariResult<(Serie, Vec<usize>)> {
    let (s, mut k) = une_serie(a, q)?;
    let mut methode = "grubbs".to_string();
    if let Some(Value::Str(m)) = a.get(k) {
        methode = normaliser(m);
        k += 1;
    }
    let o = opts(a, k, q, OPTIONS_ABERRANTES)?;
    if let Some(Value::Str(m)) = opt(&o, &["methode"]) {
        methode = normaliser(m);
    }
    let alpha = opt(&o, &["seuil", "alpha", "risque"]).and_then(Value::to_number).unwrap_or(0.05);
    if s.v.len() < 3 {
        return Err(err(format!("{q} : au moins trois valeurs")));
    }
    let i = match methode.as_str() {
        "grubbs" => signal::grubbs(&s.v, alpha),
        "chauvenet" => signal::chauvenet(&s.v),
        "tukey" | "quartiles" | "iqr" | "boite" => signal::tukey(&s.v),
        autre => return Err(err(format!("{q} : méthode « {autre} » inconnue (grubbs, chauvenet, tukey)"))),
    };
    Ok((s, i))
}

/// `valeurs_aberrantes(mesures, "grubbs")` : numéros (à partir de 1).
fn valeurs_aberrantes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (s, i) = aberrantes(a, "valeurs_aberrantes")?;
    Ok(liste(i.iter().map(|k| Value::Int(s.lignes[*k] as i64 + 1)).collect()))
}

/// `sans_aberrantes(mesures)` : la liste (ou le tableau) sans elles.
fn sans_aberrantes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (s, i) = aberrantes(a, "sans_aberrantes")?;
    let retirees: Vec<usize> = i.iter().map(|k| s.lignes[*k]).collect();
    if let Some(t) = a.first().and_then(tableau_de) {
        let t = t.verrou();
        let garder: Vec<usize> = (0..t.lignes()).filter(|k| !retirees.contains(k)).collect();
        return Ok(v_tableau(t.choisir(&garder)));
    }
    let garder: Vec<usize> = (0..s.v.len()).filter(|k| !i.contains(k)).collect();
    Ok(s.choisir(&garder).valeurs())
}

const OPTIONS_STUDENT: Noms = &[&["apparie", "appariees", "apparies"], &["seuil", "alpha", "risque"], &["moyenne", "mu"]];

/// `test_student(a, b)` (Welch), `test_student(a, b, {"apparie": vrai})`,
/// `test_student(a, valeur)` : moyenne comparée à une valeur.
fn test_student(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "test_student";
    let (s1, k) = une_serie(a, q)?;
    let (s2, mu0, k) = match a.get(k) {
        Some(v @ (Value::List(_) | Value::Matrice(_))) => {
            let mut s = serie_de(v, q)?;
            sans_vides(&mut [&mut s]);
            if !s.unite.est_vide() || !s1.unite.est_vide() {
                let conv = s.v.iter().map(|x| Grandeur::new(*x, s.unite.clone()).convertir(&s1.unite).map(|g| g.v)).collect::<Result<Vec<_>, _>>().map_err(|m| err(format!("{q} : {m}")))?;
                s.v = conv;
            }
            (Some(s), 0.0, k + 1)
        }
        Some(Value::Dict(_)) | None => (None, 0.0, k),
        Some(v) => (None, dans_unite(v, &s1.unite, q)?.v, k + 1),
    };
    let o = opts(a, k, q, OPTIONS_STUDENT)?;
    let mu0 = match opt(&o, &["moyenne", "mu"]) {
        Some(v) => dans_unite(v, &s1.unite, q)?.v,
        None => mu0,
    };
    let apparie = opt(&o, &["apparie", "appariees", "apparies"]).is_some_and(Value::is_truthy);
    let alpha = opt(&o, &["seuil", "alpha", "risque"]).and_then(Value::to_number).unwrap_or(0.05);
    let (t, ddl, p) = signal::test_t(&s1.v, s2.as_ref().map(|s| s.v.as_slice()), mu0, apparie)
        .ok_or_else(|| err(format!("{q} : au moins deux valeurs par série (et autant dans chacune pour des mesures appariées), dispersion non nulle")))?;
    let significatif = p < alpha;
    let conclusion = match (&s2, significatif) {
        (Some(_), true) => format!("différence significative (p = {} < {})", court(p), court(alpha)),
        (Some(_), false) => format!("pas de différence significative (p = {} ≥ {})", court(p), court(alpha)),
        (None, true) => format!("moyenne significativement différente de {} (p = {} < {})", court(mu0), court(p), court(alpha)),
        (None, false) => format!("moyenne compatible avec {} (p = {} ≥ {})", court(mu0), court(p), court(alpha)),
    };
    Ok(dict(vec![
        ("t".into(), Value::Float(t)),
        ("ddl".into(), Value::Float(ddl)),
        ("p".into(), Value::Float(p)),
        ("significatif".into(), Value::Bool(significatif)),
        ("conclusion".into(), Value::Str(conclusion)),
    ]))
}

/// `intervalle_confiance(mesures, 0.95)` : [bas, haut] de la moyenne (Student).
fn intervalle_confiance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "intervalle_confiance";
    let (s, k) = une_serie(a, q)?;
    let niveau = match a.get(k) {
        None => 0.95,
        Some(v) => {
            let x = v.to_number().ok_or_else(|| err(format!("{q} : niveau de confiance attendu (0.95)")))?;
            if x > 1.0 && x < 100.0 { x / 100.0 } else { x }
        }
    };
    if !(niveau > 0.0 && niveau < 1.0) {
        return Err(err(format!("{q} : niveau entre 0 et 1 attendu (0.95)")));
    }
    let n = s.v.len();
    if n < 2 {
        return Err(err(format!("{q} : au moins deux valeurs")));
    }
    let m = signal::moyenne(&s.v);
    let d = signal::student_quantile(0.5 + niveau / 2.0, n as f64 - 1.0) * signal::ecart_type(&s.v) / (n as f64).sqrt();
    Ok(liste(vec![g(m - d, &s), g(m + d, &s)]))
}

// ─── Signaux ─────────────────────────────────────────────────────────────

/// `deriver_donnees(ts, xs)` : dérivée en chaque point.
fn deriver_donnees(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "deriver_donnees";
    let (x, y, k) = deux_series(a, q)?;
    opts(a, k, q, &[])?;
    croissants(&x, q)?;
    let p = signal::poids_derivee(&x.v).ok_or_else(|| err(format!("{q} : au moins deux points")))?;
    let (u, f) = produit(&y.unite, &x.unite, -1);
    let mut d = combiner(&y, &p, u, "");
    d.mettre_a_l_echelle(f);
    Ok(d.valeurs())
}

/// `integrer_donnees(ts, vs)` : intégrale cumulée (trapèzes), nulle au début.
fn integrer_donnees(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "integrer_donnees";
    let (x, y, k) = deux_series(a, q)?;
    opts(a, k, q, &[])?;
    croissants(&x, q)?;
    let (u, f) = produit(&y.unite, &x.unite, 1);
    let mut r = if y.inc.is_some() && x.v.len() <= 2000 {
        combiner(&y, &signal::poids_cumul(&x.v), u, "")
    } else {
        // Grande série : valeurs, et incertitudes sans les corrélations entre points.
        let v = signal::integrer_cumul(&x.v, &y.v);
        let inc = y.u().map(|uy| {
            let mut var = 0.0;
            let mut c = vec![Vec::new()];
            for i in 1..x.v.len() {
                let h = x.v[i] - x.v[i - 1];
                var += (h / 2.0).powi(2) * (uy[i] * uy[i] + uy[i - 1] * uy[i - 1]);
                c.push(vec![(nouvelle_source(), var.sqrt())]);
            }
            c
        });
        Serie { v, inc, unite: u, nom: String::new(), lignes: (0..x.v.len()).collect() }
    };
    r.mettre_a_l_echelle(f);
    Ok(r.valeurs())
}

/// `aire_sous_courbe(xs, ys)` : intégrale des mesures (trapèzes).
fn aire_sous_courbe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "aire_sous_courbe";
    let (x, y, k) = deux_series(a, q)?;
    opts(a, k, q, &[])?;
    croissants(&x, q)?;
    let (u, f) = produit(&y.unite, &x.unite, 1);
    let mut r = combiner(&y, &vec![signal::poids_aire(&x.v)], u, "");
    r.mettre_a_l_echelle(f);
    Ok(r.valeur(0))
}

/// `interpoler_donnees(xs, ys, x, "lineaire" | "spline")`.
fn interpoler_donnees(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "interpoler_donnees";
    let (x, y, k) = deux_series(a, q)?;
    let cible = a.get(k).ok_or_else(|| err(format!("{q} : valeur(s) de x attendue(s)")))?;
    let methode = match a.get(k + 1) {
        None => "lineaire".to_string(),
        Some(Value::Str(m)) => normaliser(m),
        Some(v) => return Err(err(format!("{q} : méthode attendue (\"lineaire\" ou \"spline\"), pas {}", v.type_name()))),
    };
    if a.len() > k + 2 {
        return Err(err(format!("{q} : trop d'arguments")));
    }
    // Données rangées selon x.
    let ordre = signal::ordre(&x.v);
    let (x, y) = (x.choisir(&ordre), y.choisir(&ordre));
    croissants(&x, q)?;
    let une_liste = matches!(cible, Value::List(_));
    let cibles = if une_liste { crate::maths::elements(cible).unwrap_or_default() } else { vec![cible.clone()] };
    let points: Vec<f64> = cibles.iter().map(|v| dans_unite(v, &x.unite, q).map(|g| g.v)).collect::<FariResult<_>>()?;
    let p: Poids = match methode.as_str() {
        "lineaire" | "lineaire_par_morceaux" => {
            let mut p = Vec::new();
            for xv in &points {
                p.push(signal::poids_interpolation(&x.v, *xv).ok_or_else(|| err(format!("{q} : x = {} hors des mesures [{} ; {}]", court(*xv), court(x.v[0]), court(x.v[x.v.len() - 1]))))?);
            }
            p
        }
        "spline" | "cubique" => {
            if x.v.len() < 3 {
                return Err(err(format!("{q} : la spline demande au moins trois points")));
            }
            if let Some(xv) = points.iter().find(|v| !(**v >= x.v[0] && **v <= x.v[x.v.len() - 1])) {
                return Err(err(format!("{q} : x = {} hors des mesures", court(*xv))));
            }
            if x.v.len() > 400 {
                // Grande série : valeurs seules (les poids coûteraient trop cher).
                let m = crate::maths::analyse::spline_naturelle(&x.v, &y.v);
                let v: Vec<Value> = points.iter().map(|xv| g(crate::maths::analyse::spline_eval(&x.v, &y.v, &m, *xv), &y)).collect();
                return Ok(if une_liste { liste(v) } else { v.into_iter().next().unwrap_or(Value::Null) });
            }
            signal::poids_spline(&x.v, &points)
        }
        autre => return Err(err(format!("{q} : méthode « {autre} » inconnue (lineaire, spline)"))),
    };
    let r = combiner(&y, &p, y.unite.clone(), "");
    Ok(if une_liste { r.valeurs() } else { r.valeur(0) })
}

const OPTIONS_LISSER: Noms = &[&["methode"], &["fenetre", "largeur"], &["degre"]];

/// `lisser(mesures, {"methode": "moyenne" | "mediane" | "savitzky_golay", "fenetre": 5})`.
fn lisser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lisser";
    let (s, k) = une_serie(a, q)?;
    let o = opts(a, k, q, OPTIONS_LISSER)?;
    let methode = match opt(&o, &["methode"]) {
        Some(Value::Str(m)) => normaliser(m),
        Some(v) => return Err(err(format!("{q} : méthode attendue (texte), pas {}", v.type_name()))),
        None => "moyenne".into(),
    };
    let fenetre = opt(&o, &["fenetre", "largeur"]).and_then(Value::to_int).unwrap_or(5);
    if fenetre < 1 || fenetre % 2 == 0 {
        return Err(err(format!("{q} : la fenêtre doit être un nombre impair de points (3, 5, 7…)")));
    }
    let fenetre = fenetre as usize;
    let p: Poids = match methode.as_str() {
        "moyenne" | "moyenne_glissante" => signal::poids_moyenne(s.v.len(), fenetre),
        "mediane" | "mediane_glissante" => signal::mediane_glissante(&s.v, fenetre).into_iter().map(|k| vec![(k, 1.0)]).collect(),
        "savitzky_golay" | "sg" | "savitzky" => {
            let degre = opt(&o, &["degre"]).and_then(Value::to_int).unwrap_or(2);
            if degre < 0 || degre as usize + 2 > fenetre {
                return Err(err(format!("{q} : le degré doit être inférieur à la fenêtre moins un")));
            }
            signal::poids_savitzky_golay(s.v.len(), fenetre, degre as usize)
        }
        autre => return Err(err(format!("{q} : méthode « {autre} » inconnue (moyenne, mediane, savitzky_golay)"))),
    };
    Ok(combiner(&s, &p, s.unite.clone(), "").valeurs())
}

/// Pas d'échantillonnage : `(ys, dt)` ou instants réguliers.
fn echantillons(a: &[Value], q: &str) -> FariResult<(Serie, f64, Unite, usize)> {
    let deux = tableau_de(&a[0]).is_some() || matches!(a.get(1), Some(Value::List(_) | Value::Matrice(_)));
    if deux {
        let (x, y, k) = deux_series(a, q)?;
        croissants(&x, q)?;
        let n = x.v.len();
        if n < 4 {
            return Err(err(format!("{q} : au moins quatre points")));
        }
        let dt = (x.v[n - 1] - x.v[0]) / (n - 1) as f64;
        if x.v.windows(2).any(|w| ((w[1] - w[0]) - dt).abs() > 0.01 * dt) {
            return Err(err(format!("{q} : échantillonnage irrégulier (interpoler_donnees sur des instants réguliers d'abord)")));
        }
        Ok((y, dt, x.unite, k))
    } else {
        let (y, k) = une_serie(a, q)?;
        let d = a.get(k).ok_or_else(|| err(format!("{q} : pas d'échantillonnage attendu (spectre(ys, 0.01 s)) ou les instants")))?;
        let g = en_grandeur(d).ok_or_else(|| err(format!("{q} : pas d'échantillonnage attendu (nombre ou durée)")))?;
        if !positif(g.v) {
            return Err(err(format!("{q} : pas d'échantillonnage positif attendu")));
        }
        Ok((y, g.v, g.unite, k + 1))
    }
}

/// Unité des fréquences (Hz si le temps est en secondes ou dérivées).
fn unite_frequence(ut: &Unite) -> (Unite, f64) {
    let (u, f) = produit(&Unite::vide(), ut, -1);
    if let Ok(hz) = unite::lire("Hz") {
        if !ut.est_vide() && u.dim() == hz.dim() {
            return (hz, f * u.facteur() / unite::lire("Hz").map(|h| h.facteur()).unwrap_or(1.0));
        }
    }
    (u, f)
}

/// Fréquences, amplitudes, unité des fréquences et son facteur, signal.
type Spectre = (Vec<f64>, Vec<f64>, Unite, f64, Serie);

fn analyse_spectrale(a: &[Value], q: &str) -> FariResult<Spectre> {
    let (y, dt, ut, k) = echantillons(a, q)?;
    let o = opts(a, k, q, &[&["fenetre"]])?;
    let hann = match opt(&o, &["fenetre"]) {
        None => true,
        Some(Value::Str(f)) => match normaliser(f).as_str() {
            "hann" | "hanning" => true,
            "aucune" | "rectangulaire" | "rectangle" => false,
            autre => return Err(err(format!("{q} : fenêtre « {autre} » inconnue (hann, rectangulaire)"))),
        },
        Some(v) => v.is_truthy(),
    };
    if y.v.len() < 4 {
        return Err(err(format!("{q} : au moins quatre points")));
    }
    let (f, amp) = signal::spectre(&y.v, dt, hann);
    let (uf, kf) = unite_frequence(&ut);
    Ok((f, amp, uf, kf, y))
}

/// `spectre(ys, dt)` ou `spectre(ts, ys)` : fréquences et amplitudes.
fn spectre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "spectre";
    let (f, amp, uf, kf, y) = analyse_spectrale(a, q)?;
    let (f0, a0) = signal::frequence_dominante(&f, &amp).unwrap_or((0.0, 0.0));
    Ok(dict(vec![
        ("frequences".into(), liste(f.iter().map(|x| g_v(Grandeur::new(x * kf, uf.clone()))).collect())),
        ("amplitudes".into(), liste(amp.iter().map(|x| g(*x, &y)).collect())),
        ("frequence".into(), g_v(Grandeur::new(f0 * kf, uf.clone()))),
        ("amplitude".into(), g(a0, &y)),
    ]))
}

fn frequence_dominante(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (f, amp, uf, kf, _) = analyse_spectrale(a, "frequence_dominante")?;
    let (f0, _) = signal::frequence_dominante(&f, &amp).unwrap_or((0.0, 0.0));
    Ok(g_v(Grandeur::new(f0 * kf, uf)))
}

/// `pics(xs, ys, {"proeminence": …})` : maxima locaux nets.
fn pics(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "pics";
    let deux = tableau_de(&a[0]).is_some() || matches!(a.get(1), Some(Value::List(_) | Value::Matrice(_)));
    let (x, y, k) = if deux {
        deux_series(a, q)?
    } else {
        let (y, k) = une_serie(a, q)?;
        let x = Serie { v: (1..=y.v.len()).map(|k| k as f64).collect(), inc: None, unite: Unite::vide(), nom: String::new(), lignes: y.lignes.clone() };
        (x, y, k)
    };
    let o = opts(a, k, q, &[&["proeminence", "seuil", "hauteur"], &["nombre", "max"]])?;
    let (mi, ma) = y.v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    let seuil = match opt(&o, &["proeminence", "seuil", "hauteur"]) {
        Some(v) => dans_unite(v, &y.unite, q)?.v,
        // Par défaut : un dixième de l'étendue.
        None => 0.1 * (ma - mi),
    };
    let mut p = signal::pics(&x.v, &y.v, seuil);
    if let Some(n) = opt(&o, &["nombre", "max"]).and_then(Value::to_int) {
        p.sort_by(|a, b| b.2.total_cmp(&a.2));
        p.truncate(n.max(0) as usize);
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    Ok(liste(p.iter().map(|(xv, yv, pr)| {
        let ind = x.v.iter().position(|v| v == xv).map_or(0, |k| y.lignes[k] + 1);
        dict(vec![
            ("x".into(), g(*xv, &x)),
            ("y".into(), g(*yv, &y)),
            ("proeminence".into(), g(*pr, &y)),
            ("indice".into(), Value::Int(ind as i64)),
        ])
    }).collect()))
}

fn mesure_periode(a: &[Value], q: &str) -> FariResult<(Grandeur, Unite)> {
    let (x, y, k) = deux_series(a, q)?;
    opts(a, k, q, &[])?;
    croissants(&x, q)?;
    let (t, s, n) = signal::periode(&x.v, &y.v).ok_or_else(|| err(format!("{q} : moins de deux périodes complètes dans les mesures")))?;
    let u = if n > 1 { s / (n as f64).sqrt() } else { 0.0 };
    // Signal calculé, sans bruit : l'écart n'est que celui des arrondis.
    let u = if u < 1e-9 * t.abs() { 0.0 } else { u };
    Ok((Grandeur::mesure(t, u, x.unite.clone()), x.unite))
}

/// `periode_signal(ts, ys)` : période moyenne (passages montants par la moyenne).
fn periode_signal(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(g_v(mesure_periode(a, "periode_signal")?.0))
}

fn frequence_signal(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (t, ut) = mesure_periode(a, "frequence_signal")?;
    let (uf, kf) = unite_frequence(&ut);
    let f = 1.0 / t.v;
    let inc = t.inc.iter().map(|(s, c)| (*s, -c * f * f * kf)).collect();
    Ok(g_v(Grandeur { v: f * kf, unite: uf, inc, chiffres: None }))
}
