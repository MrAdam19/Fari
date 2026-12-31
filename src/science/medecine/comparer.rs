//! Médecine, biostatistique : comparaisons multiples, corrélations et taille
//! d'un effet. Voir `BIOSTATISTIQUE.md`.

use super::comparaisons;
use super::groupes::{effectifs, groupes, phrase};
use super::lecture::*;
use super::liens::{self, Effet, Loi};
use super::multiples::{self, Correction, Paire};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::donnees::signal::{ecart_type, moyenne};
use crate::science::err;
use crate::science::grandeur::{fmt_nombre, Grandeur};
use crate::value::Value;

// ─── Correction de valeurs p ─────────────────────────────────────────────

const CORRECTIONS: &[&str] = &["holm", "bonferroni", "hochberg", "benjamini_hochberg", "benjamini_yekutieli"];

fn correction(v: &mut Option<Value>, nom: &str, quoi: &str) -> FariResult<(Correction, Value)> {
    let i = choix(v, nom, CORRECTIONS, quoi)?;
    let c = [Correction::Holm, Correction::Bonferroni, Correction::Hochberg, Correction::BenjaminiHochberg, Correction::BenjaminiYekutieli][i];
    Ok((c, phrase(CORRECTIONS[i].into())))
}

fn probabilites(p: &[f64]) -> Value {
    liste(p.iter().map(|p| probabilite(*p)).collect())
}

/// Plusieurs tests sur la même question : valeurs p corrigées.
pub(super) fn corriger_p(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "corriger_p";
    let usage = "corriger_p([0.01, 0.04, 0.03]) ou corriger_p({\"poids\": 0.01, \"taille\": 0.04})";
    au_plus(a, 2, usage)?;
    let mut o = options(a.get(1), quoi, "{\"methode\": \"holm\"}", &[&["methode"]])?;
    let (c, nom) = correction(&mut o[0], "methode", quoi)?;
    let bruts = groupes_bruts(a.first(), quoi, usage)?;
    if bruts.is_empty() {
        return Err(err(format!("{quoi} : aucune valeur p — {usage}")));
    }
    let (mut tests, mut p) = (Vec::new(), Vec::new());
    for (i, (test, _, v)) in bruts.into_iter().enumerate() {
        let ici = match &test { Value::Str(s) => s.clone(), _ => format!("valeur {}", i + 1) };
        if matches!(v, Value::Null) {
            return Err(err(format!("{quoi} : « {ici} » manque (nul) — la retirer soi-même : rien n'est écarté en silence")));
        }
        p.push(proportion(&v, quoi, &ici)?.v);
        tests.push(test);
    }
    Ok(dict(vec![
        ("methode", nom),
        ("tests", liste(tests)),
        ("p_valeurs", probabilites(&p)),
        ("p_corrigees", probabilites(&multiples::corriger(&p, c))),
    ]))
}

// ─── Deux à deux ─────────────────────────────────────────────────────────

const METHODES: &[&str] = &["tukey", "games_howell", "dunn"];

/// Chaque groupe contre chaque autre, sans multiplier les faux positifs.
pub(super) fn comparer_deux_a_deux(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "comparer_deux_a_deux";
    let usage = "comparer_deux_a_deux({\"A\": [5.1, 4.8, 6.0], \"B\": [6.2, 7.9, 6.6], \"C\": [4.0, 4.4, 5.2]})";
    au_plus(a, 2, usage)?;
    let mut o = options(a.get(1), quoi, "{\"methode\": \"tukey\", \"niveau\": 0.95}", &[&["methode"], NIVEAU, &["correction"]])?;
    let methode = choix(&mut o[0], "methode", METHODES, quoi)?;
    let (dunn, nom) = (methode == 2, phrase(METHODES[methode].into()));
    if dunn && o[1].is_some() {
        return Err(err(format!("{quoi} : « niveau » : la méthode de Dunn compare des rangs, sans intervalle")));
    }
    if !dunn && donnee(&mut o[2].clone()).is_some() {
        return Err(err(format!("{quoi} : « correction » : seulement avec la méthode \"dunn\" ; \"tukey\" et \"games_howell\" tiennent déjà compte du nombre de comparaisons")));
    }
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let (noms, series) = groupes(a.first(), quoi, usage)?;
    let v: Vec<Vec<f64>> = series.iter().map(|s| nombres(s)).collect();
    let k = v.len();
    let paires = liste(multiples::paires(k).map(|(i, j)| liste(vec![noms[i].clone(), noms[j].clone()])).collect());
    let mut indefinis = Vec::new();
    if dunn {
        let (c, nom_c) = correction(&mut o[2], "correction", quoi)?;
        let d = multiples::dunn(&v);
        if d.paires.is_none() {
            indefinis.push(phrase("z et p indéfinis : toutes les mesures sont égales (division par zéro)".into()));
        }
        let mut remarques = Vec::new();
        let petits = v.iter().filter(|g| g.len() < 5).count();
        if petits > 0 && d.paires.is_some() {
            remarques.push(phrase(format!("{petits} groupe{} de moins de 5 valeurs : la loi normale est alors une approximation moins sûre", if petits > 1 { "s" } else { "" })));
        }
        let p = d.paires.as_ref().map(|l| l.iter().map(|x| x.2).collect::<Vec<f64>>());
        let colonne = |f: &dyn Fn(&(f64, f64, f64)) -> f64| d.paires.as_ref().map_or(Value::Null, |l| liste(l.iter().map(|x| rapport(f(x))).collect()));
        return Ok(dict(vec![
            ("methode", nom),
            ("groupes", liste(noms)),
            ("effectifs", effectifs(&series)),
            ("rangs_moyens", liste(d.rangs_moyens.iter().map(|x| rapport(*x)).collect())),
            ("paires", paires),
            ("differences", colonne(&|x| x.0)),
            ("z", colonne(&|x| x.1)),
            ("p_brutes", p.as_ref().map_or(Value::Null, |p| probabilites(p))),
            ("p_valeurs", p.map_or(Value::Null, |p| probabilites(&multiples::corriger(&p, c)))),
            ("correction", nom_c),
            ("indefinis", liste(indefinis)),
            ("remarques", liste(remarques)),
        ]));
    }
    let taille = v.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
    let d = comparaisons::anova(&v, 1e-13 * taille);
    let tailles: Vec<f64> = v.iter().map(|g| g.len() as f64).collect();
    // Tukey : les mêmes degrés de liberté pour toutes les paires, un seul calcul.
    let mut connus: Vec<(f64, f64)> = Vec::new();
    let mut seuil = |ddl: f64| connus.iter().find(|c| c.0 == ddl).map(|c| c.1).unwrap_or_else(|| {
        let s = multiples::plage_seuil(1.0 - niv, k, ddl);
        connus.push((ddl, s));
        s
    });
    let resultats: Vec<Option<Paire>> = multiples::paires(k).map(|ij| {
        let variance = if methode == 0 { multiples::variance_commune(&d, &tailles, ij) } else { multiples::variance_welch(&d, &tailles, ij) };
        variance.map(|x| multiples::par_plage(ij, d.moyennes[ij.0] - d.moyennes[ij.1], x, k, &mut seuil))
    }).collect();
    if resultats.iter().any(Option::is_none) {
        indefinis.push(phrase(if methode == 0 {
            "aucune dispersion dans les groupes (mesures égales, ou une seule par groupe) : q, p et intervalles indéfinis".into()
        } else {
            "certaines paires sont indéfinies : il faut au moins 2 mesures par groupe, et une dispersion dans l'un des deux".into()
        }));
    }
    let ecart = unite_ecart(&series[0])?;
    let unite = &series[0][0].unite;
    let colonne = |f: &dyn Fn(&Paire) -> Value| liste(resultats.iter().map(|x| x.as_ref().map_or(Value::Null, f)).collect());
    Ok(dict(vec![
        ("methode", nom),
        ("groupes", liste(noms)),
        ("effectifs", effectifs(&series)),
        ("moyennes", liste(d.moyennes.iter().map(|m| resultat(Grandeur::new(*m, unite.clone()))).collect())),
        ("paires", paires),
        ("differences", liste(multiples::paires(k).map(|(i, j)| court(d.moyennes[i] - d.moyennes[j], &ecart)).collect())),
        ("intervalles", colonne(&|x| liste(vec![court(x.intervalle.0, &ecart), court(x.intervalle.1, &ecart)]))),
        ("q", colonne(&|x| rapport(x.statistique))),
        ("ddl", colonne(&|x| rapport(x.ddl))),
        ("p_valeurs", colonne(&|x| probabilite(x.p))),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

// ─── Corrélation ─────────────────────────────────────────────────────────

const LIENS: &[&str] = &["pearson", "spearman", "kendall"];

/// Deux séries mesurées sur les mêmes sujets, d'unités quelconques.
fn deux_series(a: &[Value], quoi: &str) -> FariResult<(Vec<Grandeur>, Vec<Grandeur>)> {
    let x = serie(a.first(), quoi, "première série", None)?;
    let y = serie(a.get(1), quoi, "seconde série", None)?;
    if x.len() != y.len() {
        return Err(err(format!("{quoi} : {} mesures dans la première série et {} dans la seconde — il en faut une de chaque par sujet, dans le même ordre", x.len(), y.len())));
    }
    Ok((x, y))
}

/// Deux mesures varient-elles ensemble ?
pub(super) fn test_correlation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_correlation";
    au_plus(a, 3, "test_correlation([5.1, 6.2, 4.8, 7.0], [1.2, 1.9, 1.1, 2.4], {\"methode\": \"pearson\"})")?;
    let mut o = options(a.get(2), quoi, "{\"methode\": \"pearson\", \"niveau\": 0.95}", &[&["methode"], NIVEAU])?;
    let methode = choix(&mut o[0], "methode", LIENS, quoi)?;
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let (x, y) = deux_series(a, quoi)?;
    let n = x.len();
    if n < 3 {
        return Err(err(format!("{quoi} : au moins 3 paires, reçu {n} — deux points sont toujours alignés")));
    }
    let lien = [liens::pearson, liens::spearman, liens::kendall][methode](&nombres(&x), &nombres(&y));
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let intervalle = lien.as_ref().and_then(|l| l.intervalle(niv));
    match &lien {
        None => indefinis.push(phrase("corrélation indéfinie : l'une des séries ne varie pas (division par zéro)".into())),
        Some(l) if intervalle.is_none() => indefinis.push(phrase(if l.r.abs() == 1.0 {
            format!("intervalle indéfini : la corrélation observée vaut {}", fmt_nombre(l.r))
        } else {
            format!("intervalle indéfini : au moins {} paires", if methode == 2 { 5 } else { 4 })
        })),
        Some(l) if methode > 0 && (n < 10 || l.r.abs() > 0.8) => remarques.push(phrase("intervalle moins sûr que son niveau : moins de 10 paires, ou lien au-delà de 0.8".into())),
        Some(_) => {}
    }
    let valeur = |f: &dyn Fn(&liens::Lien) -> Value| lien.as_ref().map_or(Value::Null, f);
    Ok(dict(vec![
        ("methode", phrase(LIENS[methode].into())),
        ("paires", Value::Int(n as i64)),
        ("r", valeur(&|l| rapport(l.r))),
        ("intervalle", intervalle.map_or(Value::Null, |(b, h)| liste(vec![rapport(b), rapport(h)]))),
        ("p_valeur", valeur(&|l| probabilite(l.p))),
        ("loi", valeur(&|l| nom_loi(l.loi))),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}

/// Loi qui a donné la valeur p.
pub(super) fn nom_loi(loi: Loi) -> Value {
    phrase(match loi { Loi::Exacte => "exacte", Loi::Student => "loi de Student", Loi::Normale => "loi normale" }.into())
}

// ─── Taille d'un effet ───────────────────────────────────────────────────

/// La différence de deux moyennes, comparée à la dispersion des mesures.
pub(super) fn taille_effet(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "taille_effet";
    au_plus(a, 3, "taille_effet([5.1, 6.2, 4.8], [7.0, 6.5, 8.1], {\"apparie\": faux})")?;
    let o = options(a.get(2), quoi, "{\"apparie\": vrai, \"niveau\": 0.95}", &[&["apparie"], NIVEAU])?;
    let apparie = match &o[0] {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(v) => return Err(err(format!("{quoi} : « apparie » : vrai ou faux attendu, reçu {}", montrer(v)))),
    };
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let x = serie(a.first(), quoi, "premier groupe", None)?;
    let y = serie(a.get(1), quoi, "second groupe", x.first())?;
    if apparie && x.len() != y.len() {
        return Err(err(format!("{quoi} : {} mesures dans la première série et {} dans la seconde — mesures appariées : une de chaque par sujet, dans le même ordre", x.len(), y.len())));
    }
    let (vx, vy) = (nombres(&x), nombres(&y));
    // Un écart type plus petit que cela n'est que de l'arrondi.
    let bruit = 1e-13 * vx.iter().chain(&vy).fold(0.0_f64, |m, x| m.max(x.abs()));
    let e = if apparie {
        liens::effet_differences(&vx.iter().zip(&vy).map(|(x, y)| x - y).collect::<Vec<f64>>(), bruit, niv)
    } else {
        liens::effet_groupes(&vx, &vy, bruit, niv)
    };
    let mut indefinis = Vec::new();
    if e.is_none() {
        indefinis.push(phrase(if apparie {
            "d et g indéfinis : les différences ne varient pas (ou il n'y en a qu'une)"
        } else {
            "d et g indéfinis : aucune dispersion dans les groupes (mesures égales, ou une seule par groupe)"
        }.into()));
    }
    let g = e.as_ref().filter(|e| e.correction > 0.0);
    if e.is_some() && g.is_none() {
        indefinis.push(phrase("g indéfini : trop peu de mesures pour la correction (au moins 2 degrés de liberté)".into()));
    }
    let difference = moyenne(&vx) - moyenne(&vy);
    let s = |v: &[f64]| if v.len() > 1 { ecart_type(v) } else { 0.0 };
    // Autre dénominateur : le second groupe seul (Glass), ou la moyenne des
    // deux écarts types pour des mesures appariées (d_av de Lakens).
    let (nom, autre) = if apparie { ("d_moyen", (s(&vx) + s(&vy)) / 2.0) } else { ("delta_glass", s(&vy)) };
    if autre <= bruit {
        indefinis.push(phrase(format!("{nom} indéfini : aucune dispersion {}", if apparie { "dans les deux séries" } else { "dans le second groupe" })));
    }
    let bornes = |e: &Effet, c: f64| liste(vec![rapport(c * e.intervalle.0), rapport(c * e.intervalle.1)]);
    Ok(dict(vec![
        ("effectifs", effectifs(&[x.clone(), y.clone()])),
        ("difference", court(difference, &unite_ecart(&x)?)),
        ("d", e.as_ref().map_or(Value::Null, |e| rapport(e.d))),
        ("intervalle", e.as_ref().map_or(Value::Null, |e| bornes(e, 1.0))),
        ("g", g.map_or(Value::Null, |e| rapport(e.correction * e.d))),
        ("intervalle_g", g.map_or(Value::Null, |e| bornes(e, e.correction))),
        (nom, if autre <= bruit { Value::Null } else { rapport(difference / autre) }),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}
