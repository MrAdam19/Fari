//! Médecine, biostatistique : ce que valent un test, un jugement ou une
//! méthode de mesure. Voir `BIOSTATISTIQUE.md`.

use super::lecture::*;
use super::{calculs, mesures};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, fmt_nombre, Grandeur};
use crate::science::{err, g_toujours, g_v, normaliser};
use crate::value::{Value, Verrou as _};

/// Sensibilité VP/(VP + FN) et spécificité VN/(VN + FP), intervalles de
/// Wilson ; rapports de vraisemblance, intervalles de Simel.
pub(super) fn performance_test(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "performance_test";
    let usage = "performance_test({\"vp\": 90, \"fn\": 10, \"fp\": 30, \"vn\": 170})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["vp", "vrais_positifs"], &["fn", "faux_negatifs"], &["fp", "faux_positifs"], &["vn", "vrais_negatifs"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let e: Vec<f64> = c.iter().zip(noms).map(|(v, n)| effectif(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let (vp, faux_n, fp, vn) = (e[0], e[1], e[2], e[3]);
    let niv = niveau(a.get(1), quoi)?;
    if vp + faux_n == 0.0 {
        return Err(err(format!("{quoi} : sensibilité indéfinie : aucun malade (vp + fn = 0)")));
    }
    if vn + fp == 0.0 {
        return Err(err(format!("{quoi} : spécificité indéfinie : aucun non-malade (vn + fp = 0)")));
    }
    let z = calculs::z(niv);
    let mut indefinis = Vec::new();
    let (positif, negatif) = calculs::rapports_vraisemblance(vp, faux_n, fp, vn, z);
    let (rvp, irvp) = mesure(positif, &mut indefinis);
    let (rvn, irvn) = mesure(negatif, &mut indefinis);
    Ok(dict(vec![
        ("sensibilite", pourcent_de(vp / (vp + faux_n))?),
        ("intervalle_sensibilite", pourcents(calculs::wilson(vp, vp + faux_n, z))?),
        ("specificite", pourcent_de(vn / (vn + fp))?),
        ("intervalle_specificite", pourcents(calculs::wilson(vn, vn + fp, z))?),
        ("rv_positif", rvp),
        ("intervalle_rv_positif", irvp),
        ("rv_negatif", rvn),
        ("intervalle_rv_negatif", irvn),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Valeurs prédictives positive et négative, par la formule de Bayes.
pub(super) fn valeurs_predictives(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "valeurs_predictives";
    let usage = "valeurs_predictives({\"sensibilite\": 90 %, \"specificite\": 95 %, \"prevalence\": 2 %})";
    au_plus(a, 1, usage)?;
    let noms: Noms = &[&["sensibilite"], &["specificite"], &["prevalence"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let p: Vec<Grandeur> = c.iter().zip(noms).map(|(v, n)| proportion(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let contraire = |x: &Grandeur| r(grandeur::ajouter(&Grandeur::nombre(1.0), x, -1.0));
    let fois = |x: &Grandeur, y: &Grandeur| r(grandeur::multiplier(x, y));
    let (se, sp, pr) = (&p[0], &p[1], &p[2]);
    let sains = contraire(pr)?;
    let (vp, fp) = (fois(se, pr)?, fois(&contraire(sp)?, &sains)?);
    let (vn, faux_n) = (fois(sp, &sains)?, fois(&contraire(se)?, pr)?);
    let mut indefinis = Vec::new();
    let mut part = |bons: &Grandeur, mauvais: &Grandeur, nom: &str, signe: &str| -> FariResult<Value> {
        let total = r(grandeur::ajouter(bons, mauvais, 1.0))?;
        if total.v == 0.0 {
            indefinis.push(Value::Str(format!("{nom} indéfinie : avec ces données, aucun résultat n'est {signe} (division par zéro)")));
            return Ok(Value::Null);
        }
        pourcent(&r(grandeur::diviser(bons, &total))?)
    };
    let vpp = part(&vp, &fp, "valeur prédictive positive", "positif")?;
    let vpn = part(&vn, &faux_n, "valeur prédictive négative", "négatif")?;
    Ok(dict(vec![("vpp", vpp), ("vpn", vpn), ("indefinis", liste(indefinis))]))
}

const COURBE_ROC: &str = "courbe_roc({\"malades\": [7, 9, 4], \"non_malades\": [2, 5, 3]})";

/// Courbe ROC empirique, aire et intervalle de DeLong.
pub(super) fn courbe_roc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "courbe_roc";
    au_plus(a, 2, COURBE_ROC)?;
    let c = champs_requis(a.first(), quoi, COURBE_ROC, &[&["malades"], &["non_malades"]])?;
    let malades = serie(Some(&c[0]), quoi, "« malades »", None)?;
    let non_malades = serie(Some(&c[1]), quoi, "« non_malades »", malades.first())?;
    let o = options(a.get(1), quoi, "{\"sens\": \"bas\", \"niveau\": 0.95}", &[&["sens"], NIVEAU])?;
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    // Une valeur basse qui va avec la maladie : même calcul, signe changé.
    let signe = match &o[0] {
        None => 1.0,
        Some(Value::Str(s)) if normaliser(s) == "haut" => 1.0,
        Some(Value::Str(s)) if normaliser(s) == "bas" => -1.0,
        Some(v) => return Err(err(format!("{quoi} : « sens » : \"haut\" (les malades ont des valeurs plus hautes) ou \"bas\", reçu {}", montrer(v)))),
    };
    let orienter = |s: &[Grandeur]| nombres(s).iter().map(|x| signe * x).collect::<Vec<f64>>();
    let (x, y) = (orienter(&malades), orienter(&non_malades));
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let r = mesures::aire_roc(&x, &y);
    let intervalle = match r.erreur_type {
        Some(e) if e > 0.0 => {
            let marge = calculs::z(niv) * e;
            let (bas, haut) = borner((r.aire - marge, r.aire + marge), (0.0, 1.0), "de l'aire", &mut remarques);
            liste(vec![rapport(bas), rapport(haut)])
        }
        autre => {
            let cause = if autre.is_none() {
                "il faut au moins deux malades et deux non-malades"
            } else if r.aire == 1.0 || r.aire == 0.0 {
                "les valeurs séparent entièrement les deux groupes (erreur-type nulle)"
            } else {
                "les deux groupes ne se distinguent pas (erreur-type nulle)"
            };
            indefinis.push(Value::Str(format!("intervalle de l'aire indéfini : {cause}")));
            Value::Null
        }
    };
    let points = mesures::courbe_roc(&x, &y);
    let unite = &malades[0].unite;
    let seuil = |p: &mesures::Point| p.seuil.map_or(Value::Null, |s| g_v(Grandeur::new(signe * s, unite.clone())));
    Ok(dict(vec![
        ("aire", rapport(r.aire)),
        ("intervalle", intervalle),
        ("malades", Value::Int(x.len() as i64)),
        ("non_malades", Value::Int(y.len() as i64)),
        ("seuils", liste(points.iter().map(seuil).collect())),
        ("sensibilites", liste(points.iter().map(|p| rapport(p.sensibilite)).collect())),
        ("faux_positifs", liste(points.iter().map(|p| rapport(p.faux_positifs)).collect())),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}

// ─── Accord de deux juges ────────────────────────────────────────────────

const ACCORD_KAPPA: &str = "accord_kappa([[20, 5], [10, 15]]) ou accord_kappa([\"oui\", \"non\"], [\"oui\", \"oui\"])";

/// Au-delà, ce sont des mesures, pas des catégories.
const CATEGORIES_MAX: usize = 500;

/// Avis d'un juge : texte, nombre ou booléen.
#[derive(Clone, PartialEq)]
enum Avis {
    Nombre(f64),
    Autre(Value),
}

fn avis(v: Option<&Value>, quoi: &str, nom: &str) -> FariResult<Vec<Avis>> {
    elements(v, quoi, nom)?.into_iter().enumerate().map(|(i, x)| match &x {
        Value::Str(_) | Value::Bool(_) => Ok(Avis::Autre(x)),
        Value::Int(_) | Value::Float(_) => Ok(Avis::Nombre(x.to_number().filter(|n| n.is_finite()).ok_or_else(|| err(format!("{quoi} : {nom}, valeur {} : nombre fini attendu", i + 1)))?)),
        _ => Err(err(format!("{quoi} : {nom}, valeur {} : texte, nombre ou booléen attendu, reçu {}", i + 1, montrer(&x)))),
    }).collect()
}

/// Tableau carré d'effectifs, ligne par ligne.
fn tableau_carre(v: &Value, quoi: &str) -> FariResult<Vec<Vec<f64>>> {
    let lignes: Vec<Vec<Value>> = match v {
        Value::Matrice(m) => m.0.verrou().lignes(),
        _ => elements(Some(v), quoi, "tableau")?.iter().enumerate().map(|(i, l)| elements(Some(l), quoi, &format!("ligne {}", i + 1))).collect::<FariResult<_>>()?,
    };
    let k = lignes.len();
    if k < 2 || lignes.iter().any(|l| l.len() != k) {
        let tailles: Vec<String> = lignes.iter().map(|l| l.len().to_string()).collect();
        return Err(err(format!("{quoi} : tableau carré attendu (au moins 2 catégories, les mêmes pour les deux juges), reçu {k} ligne(s) de {} case(s)", tailles.join(", "))));
    }
    lignes.iter().enumerate().map(|(i, l)| l.iter().enumerate().map(|(j, x)| effectif(x, quoi, &format!("ligne {}, colonne {}", i + 1, j + 1))).collect()).collect()
}

/// Kappa de Cohen, simple ou pondéré, intervalle de Fleiss, Cohen et Everitt.
pub(super) fn accord_kappa(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "accord_kappa";
    let est_liste = |v: Option<&Value>| matches!(v, Some(Value::List(_) | Value::Matrice(_)));
    if !est_liste(a.first()) {
        return Err(err(format!("{quoi} : tableau d'effectifs, ou deux listes d'avis, attendus, reçu {} — {ACCORD_KAPPA}", a.first().map_or("rien".into(), montrer))));
    }
    let deux_listes = est_liste(a.get(1));
    let i = if deux_listes { 2 } else { 1 };
    au_plus(a, i + 1, ACCORD_KAPPA)?;
    let o = options(a.get(i), quoi, "{\"poids\": \"lineaire\", \"niveau\": 0.95}", &[&["poids"], &["categories"], NIVEAU])?;
    let puissance = match &o[0] {
        None => None,
        Some(Value::Str(s)) => match normaliser(s).as_str() {
            "aucun" => None,
            "lineaire" => Some(1),
            "quadratique" => Some(2),
            _ => return Err(err(format!("{quoi} : « poids » : \"aucun\", \"lineaire\" ou \"quadratique\", reçu « {s} »"))),
        },
        Some(v) => return Err(err(format!("{quoi} : « poids » : \"aucun\", \"lineaire\" ou \"quadratique\", reçu {}", montrer(v)))),
    };
    let niv = niveau_lu(o[2].as_ref(), quoi)?;
    let (tableau, categories) = if deux_listes {
        croiser(&a[0], &a[1], o[1].as_ref(), puissance.is_some())?
    } else {
        if o[1].is_some() {
            return Err(err(format!("{quoi} : « categories » sert avec deux listes d'avis ; dans un tableau, l'ordre des lignes et des colonnes est déjà celui des catégories")));
        }
        let t = tableau_carre(&a[0], quoi)?;
        let c = (1..=t.len()).map(|x| Avis::Nombre(x as f64)).collect();
        (t, c)
    };
    let n: f64 = tableau.iter().flatten().sum();
    if n == 0.0 {
        return Err(err(format!("{quoi} : accord indéfini : aucun sujet (division par zéro)")));
    }
    // Place des catégories sur une échelle : leur valeur si ce sont des
    // nombres, leur rang sinon.
    let place: Vec<f64> = categories.iter().enumerate().map(|(i, c)| match c { Avis::Nombre(x) => *x, Avis::Autre(_) => i as f64 }).collect();
    let etendue = place.iter().copied().fold(f64::NEG_INFINITY, f64::max) - place.iter().copied().fold(f64::INFINITY, f64::min);
    let poids = |i: usize, j: usize| match puissance {
        _ if i == j => 1.0,
        None => 0.0,
        Some(p) => 1.0 - ((place[i] - place[j]).abs() / etendue).powi(p),
    };
    let r = mesures::kappa(&tableau, &poids);
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let intervalle = match (r.kappa, r.erreur_type) {
        (Some(k), Some(e)) => {
            let marge = calculs::z(niv) * e;
            let (bas, haut) = borner((k - marge, k + marge), (-1.0, 1.0), "de kappa", &mut remarques);
            liste(vec![rapport(bas), rapport(haut)])
        }
        (Some(_), None) => {
            let k = tableau.len();
            let d_accord: f64 = (0..k).map(|i| tableau[i][i]).sum();
            let une_ligne = tableau.iter().any(|l| l.iter().sum::<f64>() == n);
            let une_colonne = (0..k).any(|j| tableau.iter().map(|l| l[j]).sum::<f64>() == n);
            let cause = if d_accord == n {
                "accord parfait"
            } else if une_ligne || une_colonne {
                "un des juges n'emploie qu'une seule catégorie, kappa vaut alors toujours 0"
            } else {
                "désaccord complet"
            };
            indefinis.push(Value::Str(format!("intervalle de kappa indéfini : {cause} (erreur-type nulle)")));
            Value::Null
        }
        _ => {
            indefinis.push(Value::Str("kappa indéfini : les deux juges n'emploient qu'une seule et même catégorie, le hasard suffit à les mettre d'accord (division par zéro)".into()));
            Value::Null
        }
    };
    let nom = |c: &Avis| match c {
        Avis::Nombre(x) if x.fract() == 0.0 && x.abs() < 1e15 => Value::Int(*x as i64),
        Avis::Nombre(x) => Value::Float(*x),
        Avis::Autre(v) => v.clone(),
    };
    Ok(dict(vec![
        ("sujets", Value::Int(n as i64)),
        ("accord_observe", pourcent_de(r.observe)?),
        ("accord_hasard", pourcent_de(r.hasard)?),
        ("kappa", r.kappa.map_or(Value::Null, rapport)),
        ("intervalle", intervalle),
        ("poids", Value::Str(match puissance { None => "aucun", Some(1) => "lineaire", _ => "quadratique" }.into())),
        ("categories", liste(categories.iter().map(nom).collect())),
        ("tableau", liste(tableau.iter().map(|l| liste(l.iter().map(|x| Value::Int(*x as i64)).collect())).collect())),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}

/// Tableau croisé de deux listes d'avis, et ses catégories : celles données,
/// ou les avis rencontrés (nombres en ordre croissant).
fn croiser(premier: &Value, second: &Value, donnees: Option<&Value>, ordonnees: bool) -> FariResult<(Vec<Vec<f64>>, Vec<Avis>)> {
    let quoi = "accord_kappa";
    let (x, y) = (avis(Some(premier), quoi, "premier juge")?, avis(Some(second), quoi, "second juge")?);
    if x.len() != y.len() {
        return Err(err(format!("{quoi} : {} avis du premier juge et {} du second — il en faut un de chacun par sujet, dans le même ordre", x.len(), y.len())));
    }
    let mut categories: Vec<Avis> = Vec::new();
    match donnees {
        Some(d) => for c in avis(Some(d), quoi, "« categories »")? {
            if categories.contains(&c) {
                return Err(err(format!("{quoi} : « categories » : une catégorie est donnée deux fois")));
            }
            categories.push(c);
        },
        None => for c in x.iter().chain(&y) {
            if !categories.contains(c) {
                categories.push(c.clone());
            }
        },
    }
    let nombre = |c: &Avis| match c { Avis::Nombre(n) => Some(*n), Avis::Autre(_) => None };
    let en_nombres = categories.iter().filter_map(nombre).count();
    if en_nombres != 0 && en_nombres != categories.len() {
        return Err(err(format!("{quoi} : avis tous en nombres, ou aucun")));
    }
    if donnees.is_none() {
        if en_nombres != 0 {
            categories.sort_by(|a, b| nombre(a).unwrap_or(0.0).total_cmp(&nombre(b).unwrap_or(0.0)));
        } else if ordonnees {
            return Err(err(format!("{quoi} : avec des poids, l'ordre des catégories compte — le donner : {{\"poids\": \"lineaire\", \"categories\": [\"léger\", \"moyen\", \"fort\"]}}")));
        }
    }
    let k = categories.len();
    if k > CATEGORIES_MAX {
        return Err(err(format!("{quoi} : {k} catégories différentes (au plus {CATEGORIES_MAX}) — pour comparer des mesures, voir concordance()")));
    }
    let mut tableau = vec![vec![0.0; k]; k];
    let rang = |c: &Avis, juge: &str, i: usize| {
        categories.iter().position(|x| x == c).ok_or_else(|| {
            let vu = match c { Avis::Nombre(n) => fmt_nombre(*n), Avis::Autre(v) => montrer(v) };
            err(format!("{quoi} : {juge} juge, avis {} : {vu} absent de « categories »", i + 1))
        })
    };
    for (i, (p, s)) in x.iter().zip(&y).enumerate() {
        tableau[rang(p, "premier", i)?][rang(s, "second", i)?] += 1.0;
    }
    Ok((tableau, categories))
}

// ─── Deux méthodes de mesure ─────────────────────────────────────────────

/// Biais et limites de concordance de Bland et Altman.
pub(super) fn concordance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "concordance";
    au_plus(a, 3, "concordance([5.1, 6.2, 4.8], [5.0, 6.5, 4.9])")?;
    let premiere = serie(a.first(), quoi, "première méthode", None)?;
    let seconde = serie(a.get(1), quoi, "seconde méthode", premiere.first())?;
    let niv = niveau(a.get(2), quoi)?;
    let n = premiere.len();
    if n != seconde.len() {
        return Err(err(format!("{quoi} : {n} mesures de la première méthode et {} de la seconde — il en faut une de chaque par sujet, dans le même ordre", seconde.len())));
    }
    if n < 2 {
        return Err(err(format!("{quoi} : limites indéfinies : un seul sujet (l'écart type demande au moins deux différences)")));
    }
    let differences: Vec<Grandeur> = premiere.iter().zip(&seconde).map(|(x, y)| grandeur::ajouter(x, y, -1.0).map_err(err)).collect::<FariResult<_>>()?;
    let moyennes = premiere.iter().zip(&seconde).map(|(x, y)| resultat(Grandeur { v: x.v / 2.0 + y.v / 2.0, ..x.clone() })).collect();
    let r = mesures::concordance(&nombres(&differences), niv);
    if !r.marge_limites.is_finite() || !r.biais.is_finite() {
        return Err(err(format!("{quoi} : mesures trop grandes pour ce calcul")));
    }
    // 1.1 − 1 et 2.1 − 2 diffèrent seulement par l'arrondi des mesures.
    let taille = premiere.iter().chain(&seconde).fold(0.0_f64, |m, g| m.max(g.v.abs()));
    let disperse = r.ecart_type > 1e-13 * taille;
    let unite = &differences[0].unite;
    let court = |x: f64| {
        let mut g = Grandeur::new(arrondi_sig(x, 12), unite.clone());
        g.chiffres = Some(4);
        g_toujours(g)
    };
    let autour = |x: f64, marge: f64| liste(vec![court(x - marge), court(x + marge)]);
    let mut indefinis = Vec::new();
    let (biais, basse, haute) = if disperse {
        (autour(r.biais, r.marge_biais), autour(r.limites.0, r.marge_limites), autour(r.limites.1, r.marge_limites))
    } else {
        indefinis.push(Value::Str("intervalles indéfinis : toutes les différences sont égales (écart type nul)".into()));
        (Value::Null, Value::Null, Value::Null)
    };
    Ok(dict(vec![
        ("sujets", Value::Int(n as i64)),
        ("biais", court(r.biais)),
        ("intervalle_biais", biais),
        ("ecart_type", court(if disperse { r.ecart_type } else { 0.0 })),
        ("limites", liste(vec![court(r.limites.0), court(r.limites.1)])),
        ("intervalle_limite_basse", basse),
        ("intervalle_limite_haute", haute),
        ("moyennes", liste(moyennes)),
        ("differences", liste(differences.into_iter().map(resultat).collect())),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

// ─── Deux réponses par sujet ─────────────────────────────────────────────

/// Test de McNemar et différence des deux proportions appariées.
pub(super) fn test_mcnemar(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_mcnemar";
    let usage = "test_mcnemar({\"oui_oui\": 59, \"oui_non\": 6, \"non_oui\": 16, \"non_non\": 80})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["oui_oui"], &["oui_non"], &["non_oui"], &["non_non"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let e: Vec<f64> = c.iter().zip(noms).map(|(v, n)| effectif(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let niv = niveau(a.get(1), quoi)?;
    let (oui_oui, oui_non, non_oui, non_non) = (e[0], e[1], e[2], e[3]);
    let n: f64 = e.iter().sum();
    if n == 0.0 {
        return Err(err(format!("{quoi} : proportions indéfinies : aucune paire (division par zéro)")));
    }
    let mut indefinis = Vec::new();
    let t = mesures::mcnemar(oui_non, non_oui);
    if t.is_none() {
        indefinis.push(Value::Str("test de McNemar indéfini : aucune paire en désaccord (oui_non = non_oui = 0, division par zéro)".into()));
    }
    let nombre = |x: Option<f64>| x.map_or(Value::Null, rapport);
    Ok(dict(vec![
        ("paires", Value::Int(n as i64)),
        ("premiere", pourcent_de((oui_oui + oui_non) / n)?),
        ("seconde", pourcent_de((oui_oui + non_oui) / n)?),
        ("difference", pourcent_de((oui_non - non_oui) / n)?),
        ("intervalle_difference", pourcents(mesures::newcombe_apparie(oui_oui, oui_non, non_oui, non_non, calculs::z(niv)))?),
        ("khi2", nombre(t.as_ref().map(|t| t.khi2))),
        ("p_valeur", nombre(t.as_ref().map(|t| t.p))),
        ("p_mi", nombre(t.as_ref().map(|t| t.p_mi))),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}
