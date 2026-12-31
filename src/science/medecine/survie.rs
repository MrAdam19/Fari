//! Médecine, biostatistique : durées de survie. Voir `BIOSTATISTIQUE.md`.

use super::calculs;
use super::durees::{self, Suivi};
use super::groupes::phrase;
use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::grandeur::Grandeur;
use crate::science::{err, unite::Unite};
use crate::value::Value;

const CHAMPS: Noms = &[&["temps"], &["evenements"]];
const USAGE: &str = "{\"temps\": [6, 7, 9], \"evenements\": [vrai, vrai, faux]}";

/// Durées de suivi et événements d'un groupe, dans l'unité de `modele` (ou
/// de la première durée).
pub(super) struct Lus {
    pub(super) suivis: Vec<Suivi>,
    pub(super) modele: Grandeur,
}

pub(super) fn suivis(v: Option<&Value>, quoi: &str, modele: Option<&Grandeur>) -> FariResult<Lus> {
    let lus = champs_requis(v, quoi, USAGE, CHAMPS)?;
    let (temps, modele) = durees_lues(&lus[0], quoi, modele)?;
    let evenements = oui_ou_non(&lus[1], quoi, "« evenements »", "si l'événement a eu lieu", "si le suivi s'est arrêté avant")?;
    if temps.len() != evenements.len() {
        let s = if evenements.len() > 1 { "s" } else { "" };
        return Err(err(format!("{quoi} : {} temps et {} événement{s} — il en faut un de chaque par sujet, dans le même ordre", temps.len(), evenements.len())));
    }
    Ok(Lus { suivis: temps.into_iter().zip(evenements).collect(), modele })
}

/// Durées de suivi dans l'unité de `modele` (ou de la première), et celle-ci.
pub(super) fn durees_lues(v: &Value, quoi: &str, modele: Option<&Grandeur>) -> FariResult<(Vec<f64>, Grandeur)> {
    let temps = serie(Some(v), quoi, "« temps »", modele)?;
    for (i, t) in temps.iter().enumerate() {
        if !t.unite.est_vide() && t.dim() != u("s").dim() {
            return Err(err(format!("{quoi} : « temps », valeur {} : une durée (6 sem, 2 a) ou un nombre sans unité attendu, reçu {}", i + 1, t.afficher())));
        }
        if t.v < 0.0 {
            return Err(err(format!("{quoi} : « temps », valeur {} : un temps de suivi ne peut pas être négatif, reçu {}", i + 1, t.afficher())));
        }
    }
    // 21 j et 3 sem sont la même durée, malgré l'arrondi de la conversion.
    Ok((temps.iter().map(|t| arrondi_sig(t.v, 12)).collect(), temps[0].clone()))
}

/// Liste de vrai (ou 1) et de faux (ou 0).
pub(super) fn oui_ou_non(v: &Value, quoi: &str, nom: &str, oui: &str, non: &str) -> FariResult<Vec<bool>> {
    elements(Some(v), quoi, nom)?.iter().enumerate().map(|(i, x)| match x {
        Value::Bool(b) => Ok(*b),
        Value::Int(0) => Ok(false),
        Value::Int(1) => Ok(true),
        _ => Err(err(format!("{quoi} : {nom}, valeur {} : vrai (ou 1) {oui}, faux (ou 0) {non}, reçu {}", i + 1, montrer(x)))),
    }).collect()
}

/// Courbe de survie et sa médiane.
pub(super) fn kaplan_meier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "kaplan_meier";
    au_plus(a, 2, &format!("kaplan_meier({USAGE})"))?;
    let lus = suivis(a.first(), quoi, None)?;
    let o = options(a.get(1), quoi, "{\"aux_temps\": [6, 12], \"niveau\": 0.95}", &[&["aux_temps"], NIVEAU])?;
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let choisis = match &o[0] {
        None => None,
        Some(v @ (Value::List(_) | Value::Matrice(_))) => Some(serie(Some(v), quoi, "« aux_temps »", Some(&lus.modele))?),
        Some(v) => Some(serie(Some(&liste(vec![v.clone()])), quoi, "« aux_temps »", Some(&lus.modele))?),
    };
    let c = durees::kaplan_meier(&lus.suivis, niv);
    let unite = &lus.modele.unite;
    let duree = |t: f64| resultat(Grandeur::new(t, unite.clone()));
    let texte = |t: f64| Grandeur::new(t, Unite::clone(unite)).afficher();
    let ou_nul = |t: Option<f64>| t.map_or(Value::Null, duree);
    let mut indefinis = Vec::new();
    if c.mediane.is_none() {
        indefinis.push(phrase("médiane indéfinie : la survie reste au-dessus de 50 % jusqu'au dernier suivi".into()));
    }
    match (c.mediane_basse, c.mediane_haute) {
        (None, _) => indefinis.push(phrase("bornes de la médiane indéfinies : l'intervalle de la courbe ne passe pas sous 50 %".into())),
        (_, None) => indefinis.push(phrase("borne haute de la médiane indéfinie : l'intervalle de la courbe ne passe pas entièrement sous 50 %".into())),
        _ => {}
    }
    let evenements = lus.suivis.iter().filter(|s| s.1).count();
    let depuis_zero = |premier: Value, suite: &dyn Fn(&durees::Palier) -> Value| liste(std::iter::once(premier).chain(c.paliers.iter().map(suite)).collect());
    let borne = |b: Option<f64>| b.map_or(Value::Null, rapport);
    let mut paires = vec![
        ("sujets", Value::Int(lus.suivis.len() as i64)),
        ("evenements", Value::Int(evenements as i64)),
        ("censures", Value::Int((lus.suivis.len() - evenements) as i64)),
        ("mediane", ou_nul(c.mediane)),
        ("intervalle_mediane", liste(vec![ou_nul(c.mediane_basse), ou_nul(c.mediane_haute)])),
        ("temps", depuis_zero(duree(0.0), &|p| duree(p.temps))),
        ("survie", depuis_zero(Value::Float(1.0), &|p| rapport(p.survie))),
        ("borne_basse", depuis_zero(Value::Null, &|p| borne(p.bornes.map(|b| b.0)))),
        ("borne_haute", depuis_zero(Value::Null, &|p| borne(p.bornes.map(|b| b.1)))),
        ("a_risque", depuis_zero(Value::Int(lus.suivis.len() as i64), &|p| Value::Int(p.a_risque as i64))),
        ("survenus", depuis_zero(Value::Int(0), &|p| Value::Int(p.survenus as i64))),
        ("dernier_suivi", duree(c.dernier)),
    ];
    if let Some(choisis) = choisis {
        let (mut survies, mut intervalles) = (Vec::new(), Vec::new());
        for t in choisis {
            let t = arrondi_sig(t.v, 12);
            if t < 0.0 {
                return Err(err(format!("{quoi} : « aux_temps » : un temps de suivi ne peut pas être négatif, reçu {}", texte(t))));
            }
            let ici = c.a(t);
            if ici.is_none() {
                indefinis.push(phrase(format!("survie à {} indéfinie : le dernier suivi s'arrête à {}", texte(t), texte(c.dernier))));
            }
            survies.push(ici.map_or(Value::Null, |x| rapport(x.0)));
            intervalles.push(ici.and_then(|x| x.1).map_or(Value::Null, |(b, h)| liste(vec![rapport(b), rapport(h)])));
        }
        paires.push(("survie_aux_temps", liste(survies)));
        paires.push(("intervalles_aux_temps", liste(intervalles)));
    }
    paires.extend([("niveau", niveau_v(niv)), ("indefinis", liste(indefinis))]);
    Ok(dict(paires))
}

fn entiers(v: &[f64]) -> Value {
    liste(v.iter().map(|x| Value::Int(*x as i64)).collect())
}

/// Test du log-rank, deux groupes ou plus.
pub(super) fn test_logrank(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_logrank";
    let usage = format!("test_logrank({{\"A\": {USAGE}, \"B\": …}})");
    au_plus(a, 1, &usage)?;
    let bruts = groupes_bruts(a.first(), quoi, &usage)?;
    let mut lus: Vec<Lus> = Vec::new();
    for (_, texte, x) in &bruts {
        let g = suivis(Some(x), &format!("{quoi} : {texte}"), lus.first().map(|l| &l.modele))?;
        lus.push(g);
    }
    if lus.len() < 2 {
        return Err(err(format!("{quoi} : au moins 2 groupes — {usage}")));
    }
    let r = durees::log_rank(&lus.iter().map(|l| l.suivis.clone()).collect::<Vec<_>>());
    let t = r.test();
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    if t.is_none() {
        indefinis.push(phrase("log-rank indéfini : aucun événement pendant que plusieurs groupes étaient suivis".into()));
    } else {
        for ((_, texte, _), _) in bruts.iter().zip(&r.attendus).filter(|(_, e)| **e == 0.0) {
            remarques.push(phrase(format!("{texte} : plus personne n'était suivi au premier événement, il ne compte pas dans le test")));
        }
    }
    Ok(dict(vec![
        ("groupes", liste(bruts.into_iter().map(|b| b.0).collect())),
        ("effectifs", liste(lus.iter().map(|l| Value::Int(l.suivis.len() as i64)).collect())),
        ("observes", entiers(&r.observes)),
        ("attendus", liste(r.attendus.iter().map(|x| rapport(*x)).collect())),
        ("khi2", t.map_or(Value::Null, |t| rapport(t.0))),
        ("ddl", t.map_or(Value::Null, |t| Value::Int(t.1 as i64))),
        ("p_valeur", t.map_or(Value::Null, |t| probabilite(t.2))),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}

/// Rapport des risques instantanés de deux groupes, tiré du log-rank : par
/// les O/E (Pike), et de Peto.
pub(super) fn rapport_risques_instantanes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "rapport_risques_instantanes";
    au_plus(a, 3, &format!("rapport_risques_instantanes({USAGE}, {{\"temps\": …, \"evenements\": …}})"))?;
    let premier = suivis(a.first(), &format!("{quoi} : premier groupe"), None)?;
    let second = suivis(a.get(1), &format!("{quoi} : second groupe"), Some(&premier.modele))?;
    let niv = niveau(a.get(2), quoi)?;
    let z = calculs::z(niv);
    let r = durees::log_rank(&[premier.suivis, second.suivis]);
    let (o1, o2, e1, e2, v) = (r.observes[0], r.observes[1], r.attendus[0], r.attendus[1], r.variance[0][0]);
    let mut indefinis = Vec::new();
    let autour = |ln: f64, erreur: f64| liste(vec![rapport((ln - z * erreur).exp()), rapport((ln + z * erreur).exp())]);
    let comparables = r.test().is_some();
    if !comparables {
        indefinis.push(phrase("rapports indéfinis : aucun événement pendant que les deux groupes étaient suivis".into()));
    } else if o1 == 0.0 {
        indefinis.push(phrase("intervalle du rapport indéfini : aucun événement dans le premier groupe (logarithme de zéro)".into()));
    } else if o2 == 0.0 {
        indefinis.push(phrase("rapport indéfini : aucun événement dans le second groupe (division par zéro)".into()));
    }
    let oe = (o1 / e1) / (o2 / e2);
    let ln_peto = (o1 - e1) / v;
    Ok(dict(vec![
        ("observes", entiers(&r.observes)),
        ("attendus", liste(r.attendus.iter().map(|x| rapport(*x)).collect())),
        ("rapport", if comparables && o2 > 0.0 { rapport(oe) } else { Value::Null }),
        ("intervalle_rapport", if comparables && o1 > 0.0 && o2 > 0.0 { autour(oe.ln(), (1.0 / e1 + 1.0 / e2).sqrt()) } else { Value::Null }),
        ("rapport_peto", if comparables { rapport(ln_peto.exp()) } else { Value::Null }),
        ("intervalle_peto", if comparables { autour(ln_peto, 1.0 / v.sqrt()) } else { Value::Null }),
        ("variance", rapport(v)),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}
