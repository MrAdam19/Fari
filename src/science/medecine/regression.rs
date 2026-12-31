//! Médecine, biostatistique : régressions à plusieurs facteurs et
//! vérification du modèle de Cox. Voir `BIOSTATISTIQUE.md`.

use super::groupes::phrase;
use super::lecture::*;
use super::modeles::{self, Echec, Echelle};
use super::multiples::student_bilateral;
use super::regressions;
use super::strates::p_khi2;
use super::synthese::{egalites, ensemble, facteurs, lire_cox, Seuil, SEPARE};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::maths::proba::fisher_survie;
use crate::science::donnees::signal::student_quantile;
use crate::science::err;
use crate::science::grandeur::Grandeur;
use crate::science::unite::Unite;
use crate::value::Value;

/// Une mesure selon plusieurs facteurs : moindres carrés.
pub(super) fn regression_multiple(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "regression_multiple";
    let usage = "{\"valeurs\": [120 mmHg, 131 mmHg, …], \"facteurs\": {\"age\": [52 a, 47 a, …], \"fumeur\": [faux, vrai, …]}}";
    au_plus(a, 2, &format!("regression_multiple({usage})"))?;
    let c = champs_requis(a.first(), quoi, usage, &[&["valeurs"], &["facteurs"]])?;
    let niv = niveau(a.get(1), quoi)?;
    let serie_y = serie(Some(&c[0]), quoi, "« valeurs »", None)?;
    let y = nombres(&serie_y);
    let f = facteurs(&c[1], y.len(), quoi)?;
    let (n, p) = (y.len(), f.noms.len());
    if n < p + 2 {
        return Err(err(format!("{quoi} : {n} sujets pour {} coefficients (un par facteur, plus la constante) — il en faut au moins {}", p + 1, p + 2)));
    }
    if y.iter().all(|v| *v == y[0]) {
        return Err(err(format!("{quoi} : « valeurs » : la même chez tous les sujets — rien à expliquer")));
    }
    let m = regressions::lineaire(&f.valeurs, &y).map_err(|e| f.echec(e, quoi, ""))?;
    let (unite, unite_ecart) = (serie_y[0].unite.clone(), unite_ecart(&serie_y)?);
    let t = student_quantile((1.0 + niv) / 2.0, m.ddl);
    // Une constante est une valeur ; un effet, un écart par unité du facteur.
    let en_unites = |j: usize, x: f64, valeur: bool| -> FariResult<Value> {
        let g = match j {
            0 => Grandeur::new(x, if valeur { unite.clone() } else { unite_ecart.clone() }),
            _ => sur(&Grandeur::new(x, unite_ecart.clone()), &Grandeur::new(1.0, f.unites[j - 1].clone()))?,
        };
        Ok(if g.unite.est_vide() { reel(g.v) } else { resultat(Grandeur::new(arrondi_sig(g.v, 6), g.unite)) })
    };
    let nom = |j: usize| if j == 0 { "constante" } else { f.noms[j - 1].as_str() };
    let tous = |x: &dyn Fn(usize) -> FariResult<Value>| -> FariResult<Value> { Ok(dict((0..=p).map(|j| Ok((nom(j), x(j)?))).collect::<FariResult<_>>()?)) };
    let (b, s) = (&m.coefficients, &m.erreurs);
    let parfait = m.ecart == 0.0;
    let mut indefinis = Vec::new();
    if parfait {
        indefinis.push(phrase("intervalles, tests et influences indéfinis : le modèle passe exactement par toutes les valeurs (aucun résidu)".into()));
    } else {
        for (i, _) in m.influences.iter().enumerate().filter(|(_, d)| d.is_none()) {
            indefinis.push(phrase(format!("influence du sujet {} indéfinie : il décide seul d'un coefficient, le modèle passe forcément par sa valeur", i + 1)));
        }
    }
    let ou_nul = |v: Value| if parfait { Value::Null } else { v };
    let test = (m.r2 / p as f64) / ((1.0 - m.r2) / m.ddl);
    Ok(dict(vec![
        ("sujets", Value::Int(n as i64)),
        ("coefficients", tous(&|j| en_unites(j, b[j], true))?),
        ("erreurs_types", tous(&|j| en_unites(j, s[j], false))?),
        ("intervalles", tous(&|j| Ok(ou_nul(liste(vec![en_unites(j, b[j] - t * s[j], true)?, en_unites(j, b[j] + t * s[j], true)?]))))?),
        ("p_valeurs", tous(&|j| Ok(ou_nul(probabilite(student_bilateral(b[j] / s[j], m.ddl)))))?),
        ("inflation", dict(f.noms.iter().zip(&m.inflation).map(|(n, v)| (n.as_str(), rapport(*v))).collect())),
        ("r2", rapport(m.r2)),
        ("r2_ajuste", rapport(1.0 - (1.0 - m.r2) * (n as f64 - 1.0) / m.ddl)),
        ("ecart_residuel", court(m.ecart, &unite_ecart)),
        ("f", ou_nul(rapport(test))),
        ("ddl", liste(vec![Value::Int(p as i64), Value::Int(m.ddl as i64)])),
        ("p_valeur", ou_nul(probabilite(fisher_survie(test, p as f64, m.ddl)))),
        ("calculees", liste(m.calculees.iter().map(|x| court(*x, &unite)).collect())),
        ("residus", liste(m.residus.iter().map(|x| court(*x, &unite_ecart)).collect())),
        ("influences", liste(m.influences.iter().map(|d| d.map_or(Value::Null, reel)).collect())),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Un nombre de cas selon plusieurs facteurs, par durée de suivi ou par
/// population.
pub(super) fn regression_poisson(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "regression_poisson";
    let usage = "{\"cas\": [32, 104, …], \"exposition\": [52407 a, 43248 a, …], \"facteurs\": {\"fumeur\": [vrai, faux, …]}}";
    au_plus(a, 2, &format!("regression_poisson({usage})"))?;
    let lus = champs(a.first(), quoi, usage, &[&["cas"], &["facteurs"], &["exposition", "personnes_temps", "population"]])?;
    let (Some(cas), Some(f)) = (&lus[0], &lus[1]) else {
        return Err(err(format!("{quoi} : « cas » et « facteurs » sont nécessaires — {usage}")));
    };
    let mut o = options(a.get(1), quoi, "{\"dispersion\": \"estimee\", \"niveau\": 0.95}", &[&["dispersion"], NIVEAU])?;
    let estimee = choix(&mut o[0], "dispersion", &["poisson", "estimee"], quoi)? == 1;
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let cas = elements(Some(cas), quoi, "« cas »")?.iter().enumerate().map(|(i, x)| effectif(x, quoi, &format!("« cas », valeur {}", i + 1))).collect::<FariResult<Vec<f64>>>()?;
    let f = facteurs(f, cas.len(), quoi)?;
    let exposition = match &lus[2] {
        None => vec![Grandeur::new(1.0, Unite::default()); cas.len()],
        Some(v) => serie(Some(v), quoi, "« exposition »", None)?,
    };
    if exposition.len() != cas.len() {
        return Err(err(format!("{quoi} : {} cas et {} expositions — il en faut un de chaque par ligne, dans le même ordre", cas.len(), exposition.len())));
    }
    if let Some((i, e)) = exposition.iter().enumerate().find(|(_, e)| e.v <= 0.0) {
        return Err(err(format!("{quoi} : « exposition », valeur {} : une durée de suivi ou une population plus grande que zéro, reçu {}", i + 1, e.afficher())));
    }
    let total: f64 = cas.iter().sum();
    if total == 0.0 {
        return Err(err(format!("{quoi} : « cas » : aucun cas — rien à expliquer")));
    }
    let (n, p) = (cas.len(), f.noms.len());
    let r = regressions::poisson(&f.valeurs, &cas, &nombres(&exposition)).map_err(|e| f.echec(e, quoi, "un facteur, ou plusieurs ensemble, isole des lignes sans aucun cas"))?;
    let reste = n as f64 - p as f64 - 1.0;
    if reste == 0.0 && estimee {
        return Err(err(format!("{quoi} : autant de coefficients que de lignes — la dispersion ne peut pas être estimée")));
    }
    let dispersion = r.pearson / reste;
    if estimee && dispersion <= 1e-12 {
        return Err(err(format!("{quoi} : les cas attendus sont exactement les cas observés — la dispersion ne peut pas être estimée")));
    }
    let mut m = r.modele;
    let seuil = if estimee {
        m.erreurs.iter_mut().for_each(|s| *s *= dispersion.sqrt());
        Seuil::Student(reste)
    } else {
        Seuil::Normale
    };
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let du_reste = |x: f64| if reste > 0.0 { x } else { f64::NAN };
    let (dispersion, p_deviance, p_pearson) = (du_reste(dispersion), du_reste(p_khi2(r.deviance, reste)), du_reste(p_khi2(r.pearson, reste)));
    if reste == 0.0 {
        indefinis.push(phrase("dispersion et tests de l'ajustement indéfinis : autant de coefficients que de lignes, le modèle passe forcément par tous les cas".into()));
    }
    let petits = r.attendus.iter().filter(|x| **x < 5.0).count();
    if petits > 0 && reste > 0.0 {
        remarques.push(phrase(format!("{petits} ligne{} moins de 5 cas attendus : p_deviance et p_pearson sont approximatives", if petits > 1 { "s ont" } else { " a" })));
    }
    let ou_nul = |x: f64, f: &dyn Fn(f64) -> Value| if x.is_nan() { Value::Null } else { f(x) };
    let base = Grandeur::new(1.0, exposition[0].unite.puissance(-1));
    let mut paires = vec![("lignes", Value::Int(n as i64)), ("cas", Value::Int(total as i64))];
    let taux = m.coefficients[0].exp();
    let mut resultats = f.resultats(&m, true, "rapports_taux", niv, seuil);
    resultats.insert(2, ("taux_base", if taux.is_normal() { if base.unite.est_vide() { reel(taux) } else { resultat(Grandeur::new(arrondi_sig(taux, 6), base.unite)) } } else { Value::Null }));
    paires.extend(resultats);
    if estimee {
        let test = m.test(p).0 / p as f64 / dispersion;
        paires.extend([("f", rapport(test)), ("ddl", liste(vec![Value::Int(p as i64), Value::Int(reste as i64)])), ("p_valeur", probabilite(fisher_survie(test, p as f64, reste)))]);
    } else {
        paires.extend(ensemble(&m, p));
    }
    paires.extend([
        ("attendus", liste(r.attendus.iter().map(|x| rapport(*x)).collect())),
        ("deviance", reel(r.deviance)),
        ("khi2_pearson", reel(r.pearson)),
        ("ddl_reste", Value::Int(reste as i64)),
        ("p_deviance", ou_nul(p_deviance, &probabilite)),
        ("p_pearson", ou_nul(p_pearson, &probabilite)),
        ("dispersion", ou_nul(dispersion, &rapport)),
        ("niveau", niveau_v(niv)),
    ]);
    indefinis.extend(f.indefinis(&m, true, niv, seuil));
    paires.extend([("indefinis", liste(indefinis)), ("remarques", liste(remarques))]);
    Ok(dict(paires))
}

const ECHELLES: &[&str] = &["survie", "rang", "temps", "log"];

/// L'effet de chaque facteur reste-t-il le même pendant tout le suivi ?
pub(super) fn verifier_cox(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "verifier_cox";
    let (lus, f, evenements) = lire_cox(a, quoi)?;
    let mut o = options(a.get(1), quoi, "{\"echelle\": \"log\", \"egalites\": \"efron\"}", &[&["echelle"], &["egalites"]])?;
    let e = choix(&mut o[0], "echelle", ECHELLES, quoi)?;
    let echelle = [Echelle::Survie, Echelle::Rang, Echelle::Temps, Echelle::Log][e];
    let egalites = egalites(&mut o[1], quoi)?;
    if echelle == Echelle::Log && lus.suivis.iter().any(|s| s.1 && s.0 == 0.0) {
        return Err(err(format!("{quoi} : « echelle » : un événement au temps 0 n'a pas de logarithme — prendre \"survie\", \"rang\" ou \"temps\"")));
    }
    let v = modeles::verifier_cox(&f.valeurs, &lus.suivis, egalites, echelle).map_err(|e: Echec| f.echec(e, quoi, SEPARE))?;
    let mut indefinis = Vec::new();
    for (nom, k) in f.noms.iter().zip(&v.khi2) {
        if k.is_none() {
            indefinis.push(phrase(format!("facteur « {nom} » : test indéfini, il faut des événements à plusieurs dates, avec des facteurs qui varient encore parmi les sujets suivis")));
        }
    }
    let par_facteur = |x: &dyn Fn(usize) -> Value| dict(f.noms.iter().enumerate().map(|(j, n)| (n.as_str(), x(j))).collect());
    let effet = |j: usize, x: f64| {
        let unite = f.unites[j].puissance(-1);
        if unite.est_vide() { reel(x) } else { resultat(Grandeur::new(arrondi_sig(x, 6), unite)) }
    };
    let [bien, mal, egales] = v.paires;
    let paires = bien + mal + egales;
    if paires == 0.0 {
        indefinis.push(phrase("concordance indéfinie : aucune paire de sujets ne peut être comparée".into()));
    }
    Ok(dict(vec![
        ("sujets", Value::Int(lus.suivis.len() as i64)),
        ("evenements", Value::Int(evenements as i64)),
        ("echelle", phrase(ECHELLES[e].into())),
        ("khi2", par_facteur(&|j| v.khi2[j].map_or(Value::Null, reel))),
        ("p_valeurs", par_facteur(&|j| v.khi2[j].map_or(Value::Null, |k| probabilite(p_khi2(k, 1.0))))),
        ("khi2_ensemble", v.ensemble.map_or(Value::Null, |e| reel(e.0))),
        ("ddl_ensemble", v.ensemble.map_or(Value::Null, |e| Value::Int(e.1 as i64))),
        ("p_ensemble", v.ensemble.map_or(Value::Null, |e| probabilite(p_khi2(e.0, e.1 as f64)))),
        ("concordance", if paires > 0.0 { rapport((bien + egales / 2.0) / paires) } else { Value::Null }),
        ("temps", liste(v.dates.iter().map(|t| resultat(Grandeur::new(*t, lus.modele.unite.clone()))).collect())),
        ("effets", par_facteur(&|j| liste(v.effets[j].iter().map(|x| effet(j, *x)).collect()))),
        ("indefinis", liste(indefinis)),
    ]))
}
