//! Médecine, épidémiologie : populations types, taux standardisés sur l'âge,
//! table de mortalité, années de vie perdues. Voir `EPIDEMIOLOGIE.md`.

use super::calculs;
use super::epidemiologie::{par_temps, personnes_temps};
use super::lecture::*;
use super::{mortalite, standards, taux};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{fmt_nombre, Grandeur};
use crate::science::{en_grandeur, err, normaliser};
use crate::value::Value;

/// Personnes-temps de chaque tranche, dans l'unité de la première.
fn temps_par_tranche(v: &Value, quoi: &str, champ: &str) -> FariResult<Vec<Grandeur>> {
    let mut lus: Vec<Grandeur> = Vec::new();
    for (i, x) in elements(Some(v), quoi, &format!("« {champ} »"))?.iter().enumerate() {
        let ici = format!("{quoi} : « {champ} », tranche {}", i + 1);
        if let Value::Int(_) | Value::Float(_) = x {
            return Err(err(format!("{ici} : les personnes-temps n'ont pas d'unité (reçu {}) — écrire [n * 1 an por cadhuna n in [...]]", montrer(x))));
        }
        let t = personnes_temps(x, &ici, "personnes-temps")?;
        if t.v == 0.0 {
            return Err(err(format!("{ici} : taux indéfini : aucune personne suivie (division par zéro) — réunir deux tranches")));
        }
        lus.push(match lus.first() {
            Some(m) => r(t.convertir(&m.unite))?,
            None => t,
        });
    }
    Ok(lus)
}

fn effectifs(v: &Value, quoi: &str, champ: &str) -> FariResult<Vec<f64>> {
    elements(Some(v), quoi, &format!("« {champ} »"))?.iter().enumerate().map(|(i, x)| effectif(x, quoi, &format!("{champ}, tranche {}", i + 1))).collect()
}

/// Autant de tranches partout.
fn memes_tranches(quoi: &str, listes: &[(&str, usize)]) -> FariResult<()> {
    let (nom, n) = listes[0];
    match listes.iter().find(|l| l.1 != n) {
        Some((autre, m)) => Err(err(format!("{quoi} : {n} valeurs dans « {nom} » et {m} dans « {autre} » — il en faut une par tranche d'âge, dans le même ordre"))),
        None => Ok(()),
    }
}

/// Donnée obligatoire parmi celles qu'on a lues.
fn requis<'a>(lues: &'a [Option<Value>], noms: Noms, i: usize, quoi: &str, usage: &str) -> FariResult<&'a Value> {
    match &lues[i] {
        Some(v) if !matches!(v, Value::Null) => Ok(v),
        _ => Err(err(format!("{quoi} : « {} » manque — {usage}", noms[i][0]))),
    }
}

/// Une durée en années : un nombre, ou une grandeur (`28 j`).
fn annees_lues(v: &Value, quoi: &str, ici: &str) -> FariResult<f64> {
    let refuse = || err(format!("{quoi} : {ici} : des âges en années (0, 1, 5…) ou des durées attendus, reçu {}", montrer(v)));
    let g = match v {
        Value::Int(_) | Value::Float(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    }.ok_or_else(refuse)?;
    let an = u("a");
    let x = if g.unite.est_vide() { g.v } else if g.dim() == an.dim() && !g.unite.a_des_angles() { arrondi_sig(r(g.convertir(&an))?.v, 12) } else { return Err(refuse()) };
    if g.inc.is_empty() && (0.0..=150.0).contains(&x) { Ok(x) } else { Err(err(format!("{quoi} : {ici} : de 0 à 150 ans et sans incertitude, reçu {}", montrer(v)))) }
}

/// Début de chaque tranche d'âge, en années, du plus jeune au plus vieux.
fn debuts_ages(v: &Value, quoi: &str) -> FariResult<Vec<f64>> {
    let ages = elements(Some(v), quoi, "« ages »")?.iter().enumerate().map(|(i, x)| annees_lues(x, quoi, &format!("« ages », tranche {}", i + 1))).collect::<FariResult<Vec<f64>>>()?;
    match (1..ages.len()).find(|i| ages[*i] <= ages[i - 1]) {
        Some(i) => Err(err(format!("{quoi} : « ages » : début de chaque tranche, du plus jeune au plus vieux ; {} vient après {}", fmt_nombre(ages[i]), fmt_nombre(ages[i - 1])))),
        None => Ok(ages),
    }
}

/// Part de chaque tranche fermée que vivent, en moyenne, ceux qui y meurent.
fn fractions_lues(v: &Value, tranches: usize, quoi: &str) -> FariResult<Vec<f64>> {
    let f = elements(Some(v), quoi, "« fractions »")?.iter().map(|x| Ok(proportion(x, quoi, "fractions")?.v)).collect::<FariResult<Vec<f64>>>()?;
    if f.len() + 1 != tranches {
        return Err(err(format!("{quoi} : « fractions » : une par tranche fermée, soit {}, reçu {}", tranches - 1, f.len())));
    }
    Ok(f)
}

/// « 1 an », « 65 ans ».
fn ans(x: f64) -> String {
    format!("{} an{}", fmt_nombre(x), if x >= 2.0 { "s" } else { "" })
}

/// Population type : personnes (ou poids) de chaque tranche.
fn poids_par_tranche(v: &Value, quoi: &str) -> FariResult<Vec<f64>> {
    if let Value::Str(s) = v {
        return Err(err(format!("{quoi} : « population_type » : une liste attendue — écrire population_type(\"{s}\", âges)[\"poids\"], avec le début de chaque tranche")));
    }
    let poids = elements(Some(v), quoi, "« population_type »")?.iter().enumerate().map(|(i, x)| match x {
        Value::Int(_) | Value::Float(_) | Value::Fraction(_) => x.to_number().filter(|p| p.is_finite() && *p >= 0.0),
        _ => None,
    }.ok_or_else(|| err(format!("{quoi} : « population_type », tranche {} : nombre de personnes (ou poids) positif et sans unité attendu, reçu {}", i + 1, montrer(x))))).collect::<FariResult<Vec<f64>>>()?;
    if poids.iter().sum::<f64>() == 0.0 {
        return Err(err(format!("{quoi} : « population_type » : tous les poids sont nuls")));
    }
    Ok(poids)
}

/// Une population type publiée, réunie selon les tranches d'âge voulues.
pub(super) fn population_type(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "population_type";
    let usage = "population_type(\"oms_2026\", [0, 15, 45, 65])";
    au_plus(a, 3, usage)?;
    let connue = match a.first() {
        Some(Value::Str(s)) => standards::POPULATIONS.iter().find(|p| p.cle == normaliser(s)),
        _ => None,
    };
    let Some(p) = connue else {
        let cles: Vec<String> = standards::POPULATIONS.iter().map(|p| format!("\"{}\"", p.cle)).collect();
        return Err(err(format!("{quoi} : population type attendue ({}), reçu {} — {usage}", cles.join(", "), a.first().map_or("rien".into(), montrer))));
    };
    let limites = p.ages();
    let derniere = limites[limites.len() - 1];
    let limite = |x: f64| if limites.contains(&x) { Ok(x) } else {
        let premieres: Vec<String> = limites.iter().take(4).map(|x| fmt_nombre(*x)).collect();
        Err(err(format!("{quoi} : {} n'est pas une limite des tranches d'âge de {} ({}… {})", ans(x), p.nom, premieres.join(", "), fmt_nombre(derniere))))
    };
    let fin = match donnee(&mut options(a.get(2), quoi, "{\"fin\": 75}", &[&["fin"]])?[0]) {
        None => None,
        Some(v) => Some(limite(annees_lues(&v, quoi, "« fin »")?)?),
    };
    let ages = match a.get(1) {
        None => limites.clone(),
        Some(v) => debuts_ages(v, quoi)?.into_iter().map(limite).collect::<FariResult<_>>()?,
    };
    if let Some(f) = fin.filter(|f| *f <= ages[ages.len() - 1]) {
        return Err(err(format!("{quoi} : « fin » : après {}, le début de la dernière tranche, reçu {}", ans(ages[ages.len() - 1]), ans(f))));
    }
    Ok(dict(vec![
        ("nom", Value::Str(p.nom.into())),
        ("ages", liste(ages.iter().map(|x| annees_exactes(*x, &u("a"))).collect())),
        ("poids", liste(p.regrouper(&ages, fin).into_iter().map(|p| Value::Int(p as i64)).collect())),
    ]))
}

/// Taux qu'aurait une population si elle avait les âges de la population type.
pub(super) fn standardisation_directe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "standardisation_directe";
    let usage = "standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [60000, 40000]})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["cas"], &["personnes_temps"], &["population_type"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let niv = niveau(a.get(1), quoi)?;
    let cas = effectifs(&c[0], quoi, "cas")?;
    let temps = temps_par_tranche(&c[1], quoi, "personnes_temps")?;
    let poids = poids_par_tranche(&c[2], quoi)?;
    memes_tranches(quoi, &[("cas", cas.len()), ("personnes_temps", temps.len()), ("population_type", poids.len())])?;
    let tranches: Vec<taux::Tranche> = cas.iter().zip(&temps).zip(&poids).map(|((c, t), p)| (*c, t.v, *p)).collect();
    let (valeur, (bas, haut)) = taux::standardise(&tranches, niv);
    let un = Grandeur::new(1.0, temps[0].unite.clone());
    let brut = cas.iter().sum::<f64>() / temps.iter().map(|t| t.v).sum::<f64>();
    Ok(dict(vec![
        ("taux", par_temps(valeur, &un)?),
        ("intervalle", liste(vec![par_temps(bas, &un)?, par_temps(haut, &un)?])),
        ("taux_brut", par_temps(brut, &un)?),
        ("taux_tranches", liste(tranches.iter().map(|t| par_temps(t.0 / t.1, &un)).collect::<FariResult<_>>()?)),
        ("niveau", niveau_v(niv)),
    ]))
}

/// Cas observés comparés à ceux qu'on attendrait avec les taux d'une
/// population de référence.
pub(super) fn standardisation_indirecte(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "standardisation_indirecte";
    let usage = "standardisation_indirecte({\"cas\": 25, \"personnes_temps\": [9000 an, 4000 an], \"cas_reference\": [50, 300], \"temps_reference\": [90000 an, 60000 an]})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["cas"], &["personnes_temps"], &["cas_reference"], &["temps_reference"], &["taux_reference"]];
    let c = champs(a.first(), quoi, usage, noms)?;
    let niv = niveau(a.get(1), quoi)?;
    let requis = |i: usize| requis(&c, noms, i, quoi, usage);
    let temps = temps_par_tranche(requis(1)?, quoi, "personnes_temps")?;
    let observes = match requis(0)? {
        v @ (Value::List(_) | Value::Matrice(_)) => {
            let cas = effectifs(v, quoi, "cas")?;
            memes_tranches(quoi, &[("cas", cas.len()), ("personnes_temps", temps.len())])?;
            cas.iter().sum()
        }
        v => effectif(v, quoi, "cas")?,
    };
    // Taux de référence, par unité de temps de l'étude ; et le taux brut de
    // la référence si on le connaît.
    let (reference, brut) = if let Some(v) = &c[4] {
        if c[2].is_some() || c[3].is_some() {
            return Err(err(format!("{quoi} : « taux_reference », ou « cas_reference » avec « temps_reference », pas les deux")));
        }
        let par = u("a⁻¹");
        let lus = elements(Some(v), quoi, "« taux_reference »")?.iter().enumerate().map(|(i, x)| {
            let ici = format!("{quoi} : « taux_reference », tranche {}", i + 1);
            let attendu = "un taux par personne et par unité de temps attendu (12 / (1000 an))";
            let g = crate::science::en_grandeur(x).filter(|g| !g.unite.est_vide()).ok_or_else(|| err(format!("{ici} : {attendu}, reçu {}", montrer(x))))?;
            if g.dim() != par.dim() || g.unite.a_des_angles() || !g.inc.is_empty() || !g.v.is_finite() || g.v < 0.0 {
                return Err(err(format!("{ici} : {attendu}, reçu {}", g.afficher())));
            }
            r(crate::science::grandeur::multiplier(&g, &Grandeur::new(1.0, temps[0].unite.clone())).and_then(|n| crate::science::grandeur::sans_unite(&n))).map(|n| n.v)
        }).collect::<FariResult<Vec<f64>>>()?;
        memes_tranches(quoi, &[("personnes_temps", temps.len()), ("taux_reference", lus.len())])?;
        (lus, None)
    } else {
        let cas = effectifs(requis(2)?, quoi, "cas_reference")?;
        let t = temps_par_tranche(requis(3)?, quoi, "temps_reference")?;
        memes_tranches(quoi, &[("personnes_temps", temps.len()), ("cas_reference", cas.len()), ("temps_reference", t.len())])?;
        let t = t.iter().map(|t| Ok(r(t.convertir(&temps[0].unite))?.v)).collect::<FariResult<Vec<f64>>>()?;
        let brut = cas.iter().sum::<f64>() / t.iter().sum::<f64>();
        (cas.iter().zip(&t).map(|(c, t)| c / t).collect(), Some(brut))
    };
    let attendus: f64 = reference.iter().zip(&temps).map(|(x, t)| x * t.v).sum();
    if attendus == 0.0 {
        return Err(err(format!("{quoi} : rapport indéfini : aucun cas attendu, les taux de référence sont nuls (division par zéro)")));
    }
    let (bas, haut) = calculs::garwood(observes, niv);
    let un = Grandeur::new(1.0, temps[0].unite.clone());
    let mut indefinis = Vec::new();
    let (ajuste, intervalle) = match brut {
        Some(b) => (par_temps(observes / attendus * b, &un)?, liste(vec![par_temps(bas / attendus * b, &un)?, par_temps(haut / attendus * b, &un)?])),
        None => {
            indefinis.push(Value::Str("taux ajusté indéfini : il faut « cas_reference » et « temps_reference » pour connaître le taux brut de la référence".into()));
            (Value::Null, Value::Null)
        }
    };
    let total: f64 = temps.iter().map(|t| t.v).sum();
    Ok(dict(vec![
        ("observes", Value::Int(observes as i64)),
        ("attendus", rapport(attendus)),
        ("rapport", rapport(observes / attendus)),
        ("intervalle", liste(vec![rapport(bas / attendus), rapport(haut / attendus)])),
        ("p_valeur", probabilite(taux::p_poisson(observes, attendus))),
        ("taux_brut", par_temps(observes / total, &un)?),
        ("taux_ajuste", ajuste),
        ("intervalle_taux_ajuste", intervalle),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Personnes-années sous lesquelles une espérance de vie est peu sûre
/// (Eayres et Williams, 2004).
const PERSONNES_ANNEES: f64 = 5000.0;

/// Table de mortalité abrégée et espérance de vie.
pub(super) fn table_mortalite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "table_mortalite";
    let usage = "table_mortalite({\"ages\": [0, 20, 40, 60, 80], \"deces\": [30, 40, 120, 900, 2000], \"personnes_temps\": [20000 an, 25000 an, 24000 an, 20000 an, 9000 an]})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["ages"], &["deces"], &["personnes_temps"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let o = options(a.get(1), quoi, "{\"fractions\": [0.1, 0.5, 0.5], \"niveau\": 0.95}", &[NIVEAU, &["fractions"]])?;
    let niv = niveau_lu(o[0].as_ref(), quoi)?;
    let an = u("a");
    let ages = debuts_ages(&c[0], quoi)?;
    let deces = effectifs(&c[1], quoi, "deces")?;
    let temps = temps_par_tranche(&c[2], quoi, "personnes_temps")?.iter().map(|t| Ok(r(t.convertir(&an))?.v)).collect::<FariResult<Vec<f64>>>()?;
    memes_tranches(quoi, &[("ages", ages.len()), ("deces", deces.len()), ("personnes_temps", temps.len())])?;
    let k = ages.len();
    if k < 2 {
        return Err(err(format!("{quoi} : au moins 2 tranches d'âge — {usage}")));
    }
    if deces[k - 1] == 0.0 {
        return Err(err(format!("{quoi} : espérance de vie indéfinie : aucun décès dans la dernière tranche, qui est ouverte (division par zéro) — la réunir à la précédente")));
    }
    let fractions = match &o[1] {
        // La première année, les décès se groupent juste après la naissance.
        None => (0..k).map(|i| if i == 0 && ages[0] == 0.0 && ages[1] == 1.0 { 0.1 } else { 0.5 }).collect(),
        Some(v) => fractions_lues(v, k, quoi)?,
    };
    let t = mortalite::table(&ages, &deces, &temps, &fractions);
    let z = calculs::z(niv);
    let annees = |x: f64| court(x, &an);
    let mut remarques = Vec::new();
    let total: f64 = temps.iter().sum();
    if total < PERSONNES_ANNEES {
        remarques.push(Value::Str(format!("{} personnes-années en tout, moins de 5000 : l'espérance de vie est alors surestimée et son intervalle peu sûr", fmt_nombre(arrondi_sig(total, 4)))));
    }
    if let Some(i) = t[..k - 1].iter().position(|l| l.quotient >= 1.0) {
        remarques.push(Value::Str(format!("tranche {} : le taux de décès est si haut que personne n'en sort dans la table ; pas d'espérance de vie après", i + 1)));
    }
    let colonne = |f: &dyn Fn(&mortalite::Ligne) -> Value| liste(t.iter().map(f).collect());
    let esperance = |l: &mortalite::Ligne, k: f64| l.esperance.map_or(Value::Null, |(e, s)| annees(e + k * s));
    Ok(dict(vec![
        ("esperance", esperance(&t[0], 0.0)),
        ("intervalle", liste(vec![esperance(&t[0], -z), esperance(&t[0], z)])),
        ("ages", liste(ages.iter().map(|x| annees_exactes(*x, &an)).collect())),
        ("taux", liste(t.iter().map(|l| par_temps(l.taux, &Grandeur::new(1.0, an.clone()))).collect::<FariResult<_>>()?)),
        ("quotients", colonne(&|l| rapport(l.quotient))),
        ("survivants", colonne(&|l| rapport(l.survivants))),
        ("deces_table", colonne(&|l| rapport(l.deces))),
        ("annees_vecues", colonne(&|l| rapport(l.annees))),
        ("esperances", colonne(&|l| esperance(l, 0.0))),
        ("bornes_basses", colonne(&|l| esperance(l, -z))),
        ("bornes_hautes", colonne(&|l| esperance(l, z))),
        ("niveau", niveau_v(niv)),
        ("remarques", liste(remarques)),
    ]))
}

fn annees_exactes(x: f64, an: &crate::science::unite::Unite) -> Value {
    resultat(Grandeur::new(x, an.clone()))
}

/// Années qu'un décès de chaque tranche fait perdre, jusqu'à un âge limite.
fn jusqu_a(limite: f64, ages: &[f64], fractions: &[f64], quoi: &str) -> FariResult<Vec<f64>> {
    ages.iter().enumerate().map(|(i, debut)| match ages.get(i + 1) {
        _ if *debut >= limite => Ok(0.0),
        Some(fin) if *fin <= limite => Ok(limite - debut - fractions[i] * (fin - debut)),
        Some(fin) => Err(err(format!("{quoi} : la limite, {}, tombe au milieu de la tranche {} à {} — couper cette tranche en deux, ou changer la limite", ans(limite), fmt_nombre(*debut), ans(*fin)))),
        None => Err(err(format!("{quoi} : la dernière tranche ({} et plus) est ouverte : elle doit commencer à la limite, {}, ou après", ans(*debut), ans(limite)))),
    }).collect()
}

/// Années de vie perdues par des décès, selon leur âge.
pub(super) fn annees_vie_perdues(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "annees_vie_perdues";
    let usage = "annees_vie_perdues({\"ages\": [0, 1, 45, 65], \"deces\": [6, 2, 90, 800]}, {\"limite\": 65})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["ages"], &["deces"], &["personnes_temps"], &["population_type"]];
    let mut c = champs(a.first(), quoi, usage, noms)?;
    let mut o = options(a.get(1), quoi, "{\"limite\": 65}", &[&["limite"], &["reference"], &["esperances"], &["fractions"]])?;
    let ages = debuts_ages(requis(&c, noms, 0, quoi, usage)?, quoi)?;
    let deces = effectifs(requis(&c, noms, 1, quoi, usage)?, quoi, "deces")?;
    memes_tranches(quoi, &[("ages", ages.len()), ("deces", deces.len())])?;
    let k = ages.len();
    let (limite, reference, esperances, fractions) = (donnee(&mut o[0]), donnee(&mut o[1]), donnee(&mut o[2]), donnee(&mut o[3]));
    if fractions.is_some() && limite.is_none() {
        return Err(err(format!("{quoi} : « fractions » ne sert qu'avec « limite »")));
    }
    let limite = limite.map(|v| annees_lues(&v, quoi, "« limite »")).transpose()?;
    let perdues = match (limite, reference, esperances) {
        (Some(l), None, None) => {
            let f = match fractions {
                None => vec![0.5; k - 1],
                Some(v) => fractions_lues(&v, k, quoi)?,
            };
            jusqu_a(l, &ages, &f, quoi)?
        }
        (None, reference @ Some(_), None) => {
            choix(&mut { reference }, "reference", &["oms_2026"], quoi)?;
            (0..k).map(|i| {
                let fin = ages.get(i + 1).copied();
                standards::annees_perdues(ages[i], fin).map_err(|(de, a)| {
                    let tranche = fin.map_or(format!("{} et plus", ans(ages[i])), |f| format!("{} à {}", fmt_nombre(ages[i]), ans(f)));
                    err(format!("{quoi} : la table de l'OMS n'a pas de tranche {tranche} (elle y va de {de} à {a} années) — ses tranches commencent à 0, 28 jours, 1, 5, 10… 85 ans ; ou écrire « esperances », une durée par tranche"))
                })
            }).collect::<FariResult<Vec<f64>>>()?
        }
        (None, None, Some(v)) => {
            let e = elements(Some(&v), quoi, "« esperances »")?.iter().enumerate().map(|(i, x)| annees_lues(x, quoi, &format!("« esperances », tranche {}", i + 1))).collect::<FariResult<Vec<f64>>>()?;
            memes_tranches(quoi, &[("deces", k), ("esperances", e.len())])?;
            e
        }
        _ => return Err(err(format!("{quoi} : jusqu'où compter ? un seul de ces choix : « limite » (un âge, 65 ou 75), « reference » (\"oms_2026\") ou « esperances » (une durée par tranche)"))),
    };
    // Au-delà de la limite, ni les décès ni les personnes ne comptent.
    let comptees = ages.iter().filter(|x| limite.is_none_or(|l| **x < l)).count();
    let tranches: Vec<f64> = deces.iter().zip(&perdues).map(|(d, p)| d * p).collect();
    let total: f64 = tranches.iter().sum();
    let nombre: f64 = deces[..comptees].iter().sum();
    let (temps, poids) = (donnee(&mut c[2]), donnee(&mut c[3]));
    if poids.is_some() && temps.is_none() {
        return Err(err(format!("{quoi} : « population_type » ne sert qu'avec « personnes_temps »")));
    }
    let an = u("a");
    let (mut taux, mut standardise) = (Value::Null, Value::Null);
    if let Some(v) = temps {
        let t = temps_par_tranche(&v, quoi, "personnes_temps")?.iter().map(|t| Ok(r(t.convertir(&an))?.v)).collect::<FariResult<Vec<f64>>>()?;
        memes_tranches(quoi, &[("deces", k), ("personnes_temps", t.len())])?;
        if comptees > 0 {
            taux = reel(total / t[..comptees].iter().sum::<f64>());
        }
        if let Some(v) = poids {
            let w = poids_par_tranche(&v, quoi)?;
            memes_tranches(quoi, &[("deces", k), ("population_type", w.len())])?;
            let somme: f64 = w[..comptees].iter().sum();
            if somme > 0.0 {
                standardise = reel((0..comptees).map(|i| w[i] / somme * tranches[i] / t[i]).sum());
            }
        }
    }
    let mut indefinis = Vec::new();
    if nombre == 0.0 {
        indefinis.push(Value::Str("moyenne indéfinie : aucun décès compté (division par zéro)".into()));
    }
    Ok(dict(vec![
        ("annees", annees_exactes(total, &an)),
        ("deces", Value::Int(nombre as i64)),
        ("moyenne", if nombre > 0.0 { court(total / nombre, &an) } else { Value::Null }),
        ("annees_par_deces", liste(perdues.iter().map(|x| annees_exactes(*x, &an)).collect())),
        ("annees_tranches", liste(tranches.iter().map(|x| annees_exactes(*x, &an)).collect())),
        ("taux", taux),
        ("taux_standardise", standardise),
        ("indefinis", liste(indefinis)),
    ]))
}
