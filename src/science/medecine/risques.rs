//! Médecine, biostatistique : risques concurrents. Voir `BIOSTATISTIQUE.md`.

use super::calculs;
use super::concurrents::{self, Issue};
use super::durees::forme_quadratique;
use super::groupes::phrase;
use super::lecture::*;
use super::survie::durees_lues;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::err;
use crate::science::grandeur::Grandeur;
use crate::value::Value;

const USAGE: &str = "{\"temps\": [6 a, 7 a, 9 a], \"causes\": [\"cœur\", \"autre\", faux]}";

/// Durées et causes d'un groupe. `noms` reçoit les causes rencontrées.
fn lire(v: Option<&Value>, quoi: &str, modele: Option<&Grandeur>, noms: &mut Vec<String>) -> FariResult<(Vec<Issue>, Grandeur)> {
    let lus = champs_requis(v, quoi, USAGE, &[&["temps"], &["causes"]])?;
    let (temps, modele) = durees_lues(&lus[0], quoi, modele)?;
    let causes = elements(Some(&lus[1]), quoi, "« causes »")?.iter().enumerate().map(|(i, x)| {
        let nom = match x {
            Value::Bool(false) | Value::Int(0) => return Ok(None),
            Value::Str(s) if !s.trim().is_empty() => s.to_string(),
            Value::Int(n) if *n > 0 => n.to_string(),
            _ => return Err(err(format!("{quoi} : « causes », valeur {} : le nom de la cause (un texte, ou un entier à partir de 1), ou faux (ou 0) si le suivi s'est arrêté avant, reçu {}", i + 1, montrer(x)))),
        };
        Ok(Some(noms.iter().position(|n| *n == nom).unwrap_or_else(|| {
            noms.push(nom);
            noms.len() - 1
        })))
    }).collect::<FariResult<Vec<Option<usize>>>>()?;
    if temps.len() != causes.len() {
        let s = if causes.len() > 1 { "s" } else { "" };
        return Err(err(format!("{quoi} : {} temps et {} cause{s} — il en faut un de chaque par sujet, dans le même ordre", temps.len(), causes.len())));
    }
    Ok((temps.into_iter().zip(causes).collect(), modele))
}

/// Ordre d'affichage : celui des nombres, sinon celui des données.
fn rangees(noms: &[String]) -> Vec<usize> {
    let mut ordre: Vec<usize> = (0..noms.len()).collect();
    if let Ok(n) = noms.iter().map(|n| n.parse::<u64>()).collect::<Result<Vec<_>, _>>() {
        ordre.sort_by_key(|i| n[*i]);
    }
    ordre
}

/// Intervalle sur l'échelle ln(−ln F) : il reste entre 0 et 1.
fn bornes((f, variance): (f64, f64), z: f64) -> Option<(f64, f64)> {
    let ln = f.ln();
    (f > 0.0 && f < 1.0 - 1e-12 && variance > 0.0).then(|| {
        let e = (z * variance.sqrt() / (f * ln)).abs();
        (f.powf(e.exp()), f.powf((-e).exp()))
    })
}

/// Probabilité, au fil du temps, d'avoir été touché par chaque cause.
pub(super) fn incidence_cumulee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "incidence_cumulee";
    au_plus(a, 2, &format!("incidence_cumulee({USAGE})"))?;
    let mut noms = Vec::new();
    let (suivis, modele) = lire(a.first(), quoi, None, &mut noms)?;
    let o = options(a.get(1), quoi, "{\"aux_temps\": [1 a, 5 a], \"niveau\": 0.95}", &[&["aux_temps"], NIVEAU])?;
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let choisis = match &o[0] {
        None => None,
        Some(v @ (Value::List(_) | Value::Matrice(_))) => Some(durees_lues_nommees(v, quoi, &modele)?),
        Some(v) => Some(durees_lues_nommees(&liste(vec![v.clone()]), quoi, &modele)?),
    };
    if noms.is_empty() {
        return Err(err(format!("{quoi} : aucun événement — il n'y a rien à compter")));
    }
    let z = calculs::z(niv);
    let dates = concurrents::incidences(&suivis, noms.len());
    let ordre = rangees(&noms);
    let duree = |t: f64| resultat(Grandeur::new(t, modele.unite.clone()));
    let texte = |t: f64| Grandeur::new(t, modele.unite.clone()).afficher();
    let par_cause = |f: &dyn Fn(usize) -> Value| dict(ordre.iter().map(|c| (noms[*c].as_str(), f(*c))).collect());
    let depuis = |premier: Value, suite: &dyn Fn(&concurrents::Date) -> Value| liste(std::iter::once(premier).chain(dates.iter().map(suite)).collect());
    let arretes = suivis.iter().filter(|s| s.1.is_none()).count();
    let mut paires = vec![
        ("sujets", Value::Int(suivis.len() as i64)),
        ("evenements", par_cause(&|c| Value::Int(suivis.iter().filter(|s| s.1 == Some(c)).count() as i64))),
        ("censures", Value::Int(arretes as i64)),
        ("temps", depuis(duree(0.0), &|d| duree(d.temps))),
        ("incidences", par_cause(&|c| depuis(Value::Float(0.0), &|d| rapport(d.incidences[c].0)))),
        ("bornes_basses", par_cause(&|c| depuis(Value::Null, &|d| bornes(d.incidences[c], z).map_or(Value::Null, |b| rapport(b.0))))),
        ("bornes_hautes", par_cause(&|c| depuis(Value::Null, &|d| bornes(d.incidences[c], z).map_or(Value::Null, |b| rapport(b.1))))),
        ("survie", depuis(Value::Float(1.0), &|d| rapport(d.survie))),
        ("a_risque", depuis(Value::Int(suivis.len() as i64), &|d| Value::Int(d.a_risque as i64))),
    ];
    let dernier = suivis.iter().map(|s| s.0).fold(0.0, f64::max);
    paires.push(("dernier_suivi", duree(dernier)));
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    if noms.len() == 1 {
        remarques.push(phrase("une seule cause : l'incidence cumulée est 1 moins la survie de kaplan_meier()".into()));
    }
    if let Some(choisis) = choisis {
        let ici: Vec<Option<Vec<(f64, f64)>>> = choisis.iter().map(|t| {
            let date = dates[..dates.partition_point(|d| d.temps <= *t)].last();
            if *t > dernier && date.is_none_or(|d| d.survie > 0.0) {
                indefinis.push(phrase(format!("incidence à {} indéfinie : le dernier suivi s'arrête à {}", texte(*t), texte(dernier))));
                return None;
            }
            Some(date.map_or(vec![(0.0, 0.0); noms.len()], |d| d.incidences.clone()))
        }).collect();
        paires.push(("incidences_aux_temps", par_cause(&|c| liste(ici.iter().map(|i| i.as_ref().map_or(Value::Null, |i| rapport(i[c].0))).collect()))));
        paires.push(("intervalles_aux_temps", par_cause(&|c| liste(ici.iter().map(|i| i.as_ref().and_then(|i| bornes(i[c], z)).map_or(Value::Null, |(b, h)| liste(vec![rapport(b), rapport(h)]))).collect()))));
    }
    paires.extend([("niveau", niveau_v(niv)), ("indefinis", liste(indefinis)), ("remarques", liste(remarques))]);
    Ok(dict(paires))
}

fn durees_lues_nommees(v: &Value, quoi: &str, modele: &Grandeur) -> FariResult<Vec<f64>> {
    let t: Vec<f64> = serie(Some(v), quoi, "« aux_temps »", Some(modele))?.iter().map(|t| arrondi_sig(t.v, 12)).collect();
    match t.iter().find(|t| **t < 0.0) {
        Some(t) => Err(err(format!("{quoi} : « aux_temps » : un temps de suivi ne peut pas être négatif, reçu {}", Grandeur::new(*t, modele.unite.clone()).afficher()))),
        None => Ok(t),
    }
}

/// Compare l'incidence cumulée de chaque cause entre des groupes.
pub(super) fn test_gray(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_gray";
    let usage = format!("test_gray({{\"A\": {USAGE}, \"B\": …}})");
    au_plus(a, 1, &usage)?;
    let bruts = groupes_bruts(a.first(), quoi, &usage)?;
    let mut noms = Vec::new();
    let (mut groupes, mut modele): (Vec<Vec<Issue>>, Option<Grandeur>) = (Vec::new(), None);
    for (_, texte, x) in &bruts {
        let (g, m) = lire(Some(x), &format!("{quoi} : {texte}"), modele.as_ref(), &mut noms)?;
        groupes.push(g);
        modele.get_or_insert(m);
    }
    if groupes.len() < 2 {
        return Err(err(format!("{quoi} : au moins 2 groupes — {usage}")));
    }
    if noms.is_empty() {
        return Err(err(format!("{quoi} : aucun événement — il n'y a rien à comparer")));
    }
    let mut indefinis = Vec::new();
    let tests: Vec<Option<(f64, usize)>> = noms.iter().enumerate().map(|(c, nom)| {
        let (ecarts, covariance) = concurrents::gray(&groupes, c);
        let (khi2, ddl) = forme_quadratique(covariance, ecarts);
        if ddl == 0 {
            indefinis.push(phrase(format!("cause « {nom} » : test indéfini, elle n'est jamais survenue pendant que plusieurs groupes étaient suivis")));
        }
        (ddl > 0).then_some((khi2, ddl))
    }).collect();
    let ordre = rangees(&noms);
    let par_cause = |f: &dyn Fn(usize) -> Value| dict(ordre.iter().map(|c| (noms[*c].as_str(), f(*c))).collect());
    let du_test = |f: &dyn Fn((f64, usize)) -> Value| par_cause(&|c| tests[c].map_or(Value::Null, f));
    Ok(dict(vec![
        ("groupes", liste(bruts.into_iter().map(|b| b.0).collect())),
        ("effectifs", liste(groupes.iter().map(|g| Value::Int(g.len() as i64)).collect())),
        ("evenements", par_cause(&|c| liste(groupes.iter().map(|g| Value::Int(g.iter().filter(|s| s.1 == Some(c)).count() as i64)).collect()))),
        ("khi2", du_test(&|t| rapport(t.0))),
        ("ddl", du_test(&|t| Value::Int(t.1 as i64))),
        ("p_valeurs", du_test(&|t| probabilite(super::strates::p_khi2(t.0, t.1 as f64)))),
        ("indefinis", liste(indefinis)),
    ]))
}
