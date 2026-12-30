//! Médecine, biostatistique : comparer des groupes. Voir
//! `BIOSTATISTIQUE.md`.

use super::comparaisons::{self, Rangs};
use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{en_grandeur, err, normaliser};
use crate::value::Value;

fn phrase(t: String) -> Value {
    Value::Str(t)
}

/// Un groupe sans personne, ou une réponse que personne n'a donnée.
fn sans_vide(t: &[Vec<f64>], quoi: &str) -> FariResult<()> {
    if let Some(i) = t.iter().position(|l| l.iter().sum::<f64>() == 0.0) {
        return Err(err(format!("{quoi} : la ligne {} est vide (total nul) — la retirer du tableau", i + 1)));
    }
    if let Some(j) = (0..t[0].len()).find(|j| t.iter().map(|l| l[*j]).sum::<f64>() == 0.0) {
        return Err(err(format!("{quoi} : la colonne {} est vide (total nul) — la retirer du tableau", j + 1)));
    }
    Ok(())
}

/// Test exact de Fisher, tableau 2 × 2 ou plus grand.
pub(super) fn test_fisher(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_fisher";
    au_plus(a, 1, "test_fisher([[10, 2], [3, 15]])")?;
    let t = tableau(a.first().unwrap_or(&Value::Null), quoi, false)?;
    sans_vide(&t, quoi)?;
    let n: f64 = t.iter().flatten().sum();
    let Some(f) = comparaisons::fisher(&t) else {
        return Err(err(format!("{quoi} : trop de tableaux possibles pour un calcul exact ({} × {}, {n} sujets) — voir test_khi2()", t.len(), t[0].len())));
    };
    let mut indefinis = Vec::new();
    if f.cotes.is_none() {
        indefinis.push(phrase("p_moins et p_plus n'existent que pour un tableau de 2 lignes et 2 colonnes".into()));
    }
    let cote = |x: Option<f64>| x.map_or(Value::Null, probabilite);
    Ok(dict(vec![
        ("effectif", Value::Int(n as i64)),
        ("p_valeur", probabilite(f.p)),
        ("p_mi", probabilite(f.p_mi)),
        ("p_moins", cote(f.cotes.map(|c| c.0))),
        ("p_plus", cote(f.cotes.map(|c| c.1))),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Khi-deux d'indépendance : `test_khi2` avec un tableau (la conformité à des
/// proportions est dans `biologie`).
pub(crate) fn khi2_independance(a: &[Value]) -> FariResult<Value> {
    let quoi = "test_khi2";
    au_plus(a, 1, "test_khi2([[20, 30], [15, 40]]) pour un tableau, ou test_khi2(observés, attendus)")?;
    let t = tableau(&a[0], quoi, false)?;
    sans_vide(&t, quoi)?;
    let k = comparaisons::khi2(&t);
    let cases = t.len() * t[0].len();
    let petites = k.attendus.iter().flatten().filter(|x| **x < 5.0).count();
    let mut remarques = Vec::new();
    if petites > 0 {
        remarques.push(phrase(format!("{petites} case{} sur {cases} {} un effectif attendu inférieur à 5 : la loi du khi-deux est alors une approximation moins sûre — voir test_fisher()",
            if petites > 1 { "s" } else { "" }, if petites > 1 { "ont" } else { "a" })));
    }
    Ok(dict(vec![
        ("effectif", Value::Int(t.iter().flatten().sum::<f64>() as i64)),
        ("khi2", rapport(k.khi2)),
        ("ddl", Value::Int(k.ddl as i64)),
        ("p_valeur", probabilite(k.p)),
        ("v_cramer", rapport(k.v)),
        ("attendus", liste(k.attendus.iter().map(|l| liste(l.iter().map(|x| rapport(*x)).collect())).collect())),
        ("remarques", liste(remarques)),
    ]))
}

// ─── Tests des rangs ─────────────────────────────────────────────────────

/// Décalage, intervalle, valeur p et méthode, communs aux deux tests.
fn suite_rangs(r: &Rangs, unite: &crate::science::unite::Unite, niv: f64, mut indefinis: Vec<Value>, remarques: Vec<Value>, sans_p: &str) -> FariResult<Vec<(&'static str, Value)>> {
    if r.p.is_none() {
        indefinis.push(phrase(format!("valeur p indéfinie : {sans_p}")));
    }
    if r.intervalle.is_none() {
        indefinis.push(phrase(format!("intervalle du décalage indéfini : trop peu de mesures pour un niveau de {}", niveau_v(niv))));
    }
    Ok(vec![
        ("decalage", court(r.decalage, unite)),
        ("intervalle_decalage", r.intervalle.map_or(Value::Null, |(b, h)| liste(vec![court(b, unite), court(h, unite)]))),
        ("p_valeur", r.p.map_or(Value::Null, probabilite)),
        ("methode", Value::Str(if r.exacte { "exacte" } else { "loi normale" }.into())),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ])
}

/// Deux groupes indépendants, par les rangs.
pub(super) fn test_mann_whitney(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_mann_whitney";
    au_plus(a, 3, "test_mann_whitney([5.1, 6.2, 4.8], [7.0, 6.5, 8.1])")?;
    let x = serie(a.first(), quoi, "premier groupe", None)?;
    let y = serie(a.get(1), quoi, "second groupe", x.first())?;
    let niv = niveau(a.get(2), quoi)?;
    let r = comparaisons::mann_whitney(&nombres(&x), &nombres(&y), niv);
    let (m, n) = (x.len(), y.len());
    let mut paires = vec![
        ("effectifs", liste(vec![Value::Int(m as i64), Value::Int(n as i64)])),
        ("u", Value::Float(r.statistique)),
        ("superiorite", rapport(r.statistique / (m as f64 * n as f64))),
    ];
    paires.extend(suite_rangs(&r, &unite_ecart(&x)?, niv, Vec::new(), Vec::new(), "toutes les mesures sont égales")?);
    Ok(dict(paires))
}

/// Mesures appariées, ou une série et une valeur, par les rangs signés.
pub(super) fn test_wilcoxon(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_wilcoxon";
    let usage = "test_wilcoxon([5.1, 6.2, 4.8], [5.0, 6.5, 4.9]) ou test_wilcoxon([5.1, 6.2, 4.8], 5)";
    au_plus(a, 3, usage)?;
    let x = serie(a.first(), quoi, "première série", None)?;
    let y = match a.get(1) {
        Some(v @ (Value::List(_) | Value::Matrice(_))) => serie(Some(v), quoi, "seconde série", x.first())?,
        Some(v) if en_grandeur(v).is_some() => vec![serie(Some(&liste(vec![v.clone()])), quoi, "valeur de comparaison", x.first())?.remove(0); x.len()],
        v => return Err(err(format!("{quoi} : seconde série, ou valeur de comparaison, attendue, reçu {} — {usage}", v.map_or("rien".into(), montrer)))),
    };
    let n = x.len();
    if n != y.len() {
        return Err(err(format!("{quoi} : {n} mesures dans la première série et {} dans la seconde — il en faut une de chaque par sujet, dans le même ordre ; pour deux groupes différents, voir test_mann_whitney()", y.len())));
    }
    let o = options(a.get(2), quoi, "{\"zeros\": \"gardes\", \"niveau\": 0.95}", &[&["zeros"], NIVEAU])?;
    let garder = match &o[0] {
        None => true,
        Some(Value::Str(s)) if normaliser(s) == "gardes" => true,
        Some(Value::Str(s)) if normaliser(s) == "ecartes" => false,
        Some(v) => return Err(err(format!("{quoi} : « zeros » : \"gardes\" (Pratt) ou \"ecartes\" (Wilcoxon), reçu {}", montrer(v)))),
    };
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    // 1.1 − 1 et 2.1 − 2 sont la même différence : arrondir à ce que valent
    // les mesures, pour ne pas inventer un ordre entre elles.
    let taille = x.iter().chain(&y).fold(0.0_f64, |m, g| m.max(g.v.abs()));
    let pas = if taille > 0.0 { 10f64.powi(taille.log10().floor() as i32 - 12) } else { 1.0 };
    let differences: Vec<f64> = x.iter().zip(&y).map(|(x, y)| arrondi_sig(((x.v - y.v) / pas).round() * pas, 15)).collect();
    let nulles = differences.iter().filter(|d| **d == 0.0).count();
    let mut remarques = Vec::new();
    if nulles > 0 {
        let s = if nulles > 1 { "s" } else { "" };
        remarques.push(phrase(format!("{nulles} différence{s} nulle{s}, {} : l'autre façon de compter donne une autre valeur p (option « zeros »)",
            if garder { format!("gardée{s} dans les rangs (Pratt)") } else { format!("écartée{s} avant les rangs (Wilcoxon)") })));
    }
    let r = comparaisons::wilcoxon(&differences, garder, niv);
    let mut paires = vec![
        ("sujets", Value::Int(n as i64)),
        ("rangs_positifs", Value::Float(r.statistique)),
        ("rangs_negatifs", Value::Float(r.autre)),
    ];
    paires.extend(suite_rangs(&r, &unite_ecart(&x)?, niv, Vec::new(), remarques, "toutes les différences sont nulles")?);
    Ok(dict(paires))
}

// ─── Plusieurs groupes ───────────────────────────────────────────────────

/// Groupes de mesures, avec leurs noms (ou leurs numéros).
fn groupes(v: Option<&Value>, quoi: &str, usage: &str) -> FariResult<(Vec<Value>, Vec<Vec<Grandeur>>)> {
    let bruts: Vec<(Value, String, Value)> = match v {
        Some(Value::Dict(d)) => d.0.verrou().iter().map(|(k, x)| (Value::Str(k.to_string()), format!("groupe « {k} »"), x.clone())).collect(),
        Some(l @ (Value::List(_) | Value::Matrice(_))) => elements(Some(l), quoi, "groupes")?.into_iter().enumerate().map(|(i, x)| (Value::Int(i as i64 + 1), format!("groupe {}", i + 1), x)).collect(),
        _ => return Err(err(format!("{quoi} : groupes attendus, reçu {} — {usage}", v.map_or("rien".into(), montrer)))),
    };
    let (mut noms, mut series) = (Vec::new(), Vec::<Vec<Grandeur>>::new());
    for (nom, texte, x) in bruts {
        let modele = series.first().map(|s| s[0].clone());
        series.push(serie(Some(&x), quoi, &texte, modele.as_ref())?);
        noms.push(nom);
    }
    if series.len() < 2 {
        return Err(err(format!("{quoi} : au moins 2 groupes — {usage}")));
    }
    Ok((noms, series))
}

fn effectifs(series: &[Vec<Grandeur>]) -> Value {
    liste(series.iter().map(|s| Value::Int(s.len() as i64)).collect())
}

/// Analyse de variance à un facteur, classique et de Welch.
pub(super) fn anova(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "anova";
    let usage = "anova({\"A\": [5.1, 4.8, 6.0], \"B\": [6.2, 7.9, 6.6]})";
    au_plus(a, 1, usage)?;
    let (noms, series) = groupes(a.first(), quoi, usage)?;
    let n: usize = series.iter().map(Vec::len).sum();
    let k = series.len();
    if n <= k {
        return Err(err(format!("{quoi} : il faut plus de mesures que de groupes ({n} mesures, {k} groupes)")));
    }
    let v: Vec<Vec<f64>> = series.iter().map(|s| nombres(s)).collect();
    let taille = v.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
    let d = comparaisons::anova(&v, 1e-13 * taille);
    let tailles: Vec<f64> = v.iter().map(|g| g.len() as f64).collect();
    let mut indefinis = Vec::new();
    let f = d.f(n as f64);
    if f.is_none() {
        indefinis.push(phrase("F indéfini : dans chaque groupe, toutes les mesures sont égales (division par zéro)".into()));
    }
    let w = d.welch(&tailles);
    if w.is_none() {
        let i = d.ecarts_types.iter().position(|s| s.is_none_or(|s| s == 0.0)).unwrap_or(0);
        let nom = match &noms[i] { Value::Int(i) => format!("groupe {i}"), autre => format!("groupe « {} »", montrer(autre).trim_matches('"')) };
        indefinis.push(phrase(format!("test de Welch indéfini : {nom} {}", if d.ecarts_types[i].is_none() { "d'une seule mesure, sans écart type" } else { "sans dispersion (écart type nul)" })));
    }
    let total = d.entre + d.dans;
    if total == 0.0 {
        indefinis.push(phrase("eta2 indéfini : toutes les mesures sont égales (division par zéro)".into()));
    }
    let unite = &series[0][0].unite;
    let ecart = unite_ecart(&series[0])?;
    let u = Grandeur::new(1.0, ecart.clone());
    let au_carre = r(grandeur::multiplier(&u, &u))?;
    let carre = |x: f64| resultat(Grandeur { v: x * au_carre.v, ..au_carre.clone() });
    let nombre = |x: Option<f64>| x.map_or(Value::Null, rapport);
    Ok(dict(vec![
        ("groupes", liste(noms)),
        ("effectifs", effectifs(&series)),
        ("moyennes", liste(d.moyennes.iter().map(|m| resultat(Grandeur::new(*m, unite.clone()))).collect())),
        ("ecarts_types", liste(d.ecarts_types.iter().map(|s| s.map_or(Value::Null, |s| resultat(Grandeur::new(s, ecart.clone())))).collect())),
        ("carres_groupes", carre(d.entre)),
        ("carres_residu", carre(d.dans)),
        ("ddl_groupes", Value::Int(k as i64 - 1)),
        ("ddl_residu", Value::Int((n - k) as i64)),
        ("f", nombre(f.as_ref().map(|f| f.f))),
        ("p_valeur", f.as_ref().map_or(Value::Null, |f| probabilite(f.p))),
        ("eta2", nombre((total > 0.0).then(|| d.entre / total))),
        ("f_welch", nombre(w.as_ref().map(|f| f.f))),
        ("ddl_welch", nombre(w.as_ref().map(|f| f.ddl.1))),
        ("p_welch", w.as_ref().map_or(Value::Null, |f| probabilite(f.p))),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Plusieurs groupes indépendants, par les rangs.
pub(super) fn test_kruskal_wallis(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_kruskal_wallis";
    let usage = "test_kruskal_wallis({\"A\": [5.1, 4.8, 6.0], \"B\": [6.2, 7.9, 6.6]})";
    au_plus(a, 1, usage)?;
    let (noms, series) = groupes(a.first(), quoi, usage)?;
    let v: Vec<Vec<f64>> = series.iter().map(|s| nombres(s)).collect();
    let k = comparaisons::kruskal_wallis(&v);
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    if k.h.is_none() {
        indefinis.push(phrase("H indéfini : toutes les mesures sont égales (division par zéro)".into()));
    }
    let petits = v.iter().filter(|g| g.len() < 5).count();
    if petits > 0 && k.h.is_some() {
        remarques.push(phrase(format!("{petits} groupe{} de moins de 5 valeurs : la loi du khi-deux est alors une approximation moins sûre", if petits > 1 { "s" } else { "" })));
    }
    Ok(dict(vec![
        ("groupes", liste(noms)),
        ("effectifs", effectifs(&series)),
        ("rangs_moyens", liste(k.rangs_moyens.iter().map(|x| rapport(*x)).collect())),
        ("h", k.h.map_or(Value::Null, |h| rapport(h.0))),
        ("ddl", Value::Int(v.len() as i64 - 1)),
        ("p_valeur", k.h.map_or(Value::Null, |h| probabilite(h.1))),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}
