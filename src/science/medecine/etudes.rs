//! Médecine, biostatistique : combien de sujets pour une étude, et avec
//! quelle puissance. Voir `BIOSTATISTIQUE.md`.

use super::calculs;
use super::groupes::phrase;
use super::lecture::*;
use super::puissance::{self, Methode, Seuil};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::err;
use crate::value::Value;

const PUISSANCE: &[&str] = &["puissance"];
const ALPHA: &[&str] = &["alpha"];
const BILATERAL: &[&str] = &["bilateral"];
const RATIO: &[&str] = &["ratio"];
const SUJETS: &[&str] = &["sujets"];

/// Options communes : les cinq premières de chaque liste.
const COMMUNES: Noms = &[PUISSANCE, ALPHA, BILATERAL, RATIO, SUJETS];
const MOYENNES: Noms = &[PUISSANCE, ALPHA, BILATERAL, RATIO, SUJETS, &["apparies"]];
const SURVIES: Noms = &[PUISSANCE, ALPHA, BILATERAL, RATIO, SUJETS, &["rapport"], &["methode"]];
const USAGE: &str = "{\"puissance\": 90 %, \"alpha\": 5 %, \"ratio\": 1}";

/// Ce qu'on demande : assez de sujets pour une puissance, ou la puissance
/// d'effectifs déjà connus.
enum But {
    Sujets { puissance: f64, ratio: f64 },
    Puissance(f64, f64),
}

struct Demande {
    seuil: Seuil,
    but: But,
    /// Options propres à la fonction.
    autres: Vec<Option<Value>>,
}

fn entre_0_et_1(v: &Value, quoi: &str, nom: &str) -> FariResult<f64> {
    let p = proportion(v, quoi, nom)?;
    if !p.inc.is_empty() || p.v <= 0.0 || p.v >= 1.0 {
        return Err(err(format!("{quoi} : « {nom} » : entre 0 et 1 (0 et 100 %), bornes exclues, reçu {}", montrer(v))));
    }
    Ok(p.v)
}

fn vrai_ou_faux(v: Option<&Value>, quoi: &str, nom: &str, defaut: bool) -> FariResult<bool> {
    match v {
        None => Ok(defaut),
        Some(Value::Bool(b)) => Ok(*b),
        Some(x) => Err(err(format!("{quoi} : « {nom} » : vrai ou faux attendu, reçu {}", montrer(x)))),
    }
}

impl Demande {
    /// `noms` : `COMMUNES`, puis les options propres à la fonction ; `min` :
    /// le plus petit groupe possible.
    fn lire(v: Option<&Value>, quoi: &str, noms: Noms, min: f64) -> FariResult<Demande> {
        let mut o = options(v, quoi, USAGE, noms)?;
        let autres = o.split_off(COMMUNES.len());
        let alpha = o[1].as_ref().map_or(Ok(0.05), |x| entre_0_et_1(x, quoi, "alpha"))?;
        let seuil = Seuil { alpha, bilateral: vrai_ou_faux(o[2].as_ref(), quoi, "bilateral", true)? };
        let but = match &o[4] {
            Some(n) => {
                if let Some(i) = [0, 3].into_iter().find(|i| o[*i].is_some()) {
                    return Err(err(format!("{quoi} : « sujets » et « {} » ne vont pas ensemble — donner les sujets pour avoir la puissance, ou la puissance pour avoir les sujets", COMMUNES[i][0])));
                }
                let lus = match n {
                    Value::List(_) => elements(Some(n), quoi, "« sujets »")?.iter().map(|x| effectif(x, quoi, "sujets")).collect::<FariResult<Vec<f64>>>()?,
                    x => vec![effectif(x, quoi, "sujets")?; 2],
                };
                let [n1, n2] = lus[..] else {
                    return Err(err(format!("{quoi} : « sujets » : un nombre par groupe ([60, 40]) ou le même pour les deux (50), reçu {}", montrer(n))));
                };
                if n1.min(n2) < min {
                    return Err(err(format!("{quoi} : « sujets » : au moins {min} par groupe, reçu {}", montrer(n))));
                }
                But::Puissance(n1, n2)
            }
            None => {
                let puissance = o[0].as_ref().map_or(Ok(0.8), |x| entre_0_et_1(x, quoi, "puissance"))?;
                if puissance <= alpha {
                    return Err(err(format!("{quoi} : « puissance » : plus grande que « alpha » ({}), reçu {}", niveau_v(alpha), niveau_v(puissance))));
                }
                let ratio = match &o[3] {
                    None => 1.0,
                    Some(Value::Int(_) | Value::Float(_) | Value::Fraction(_)) => o[3].as_ref().and_then(Value::to_number).unwrap_or(f64::NAN),
                    Some(_) => f64::NAN,
                };
                if !(0.01..=100.0).contains(&ratio) {
                    return Err(err(format!("{quoi} : « ratio » : sujets du second groupe pour un sujet du premier, de 0.01 à 100, reçu {}", o[3].as_ref().map_or("rien".into(), montrer))));
                }
                But::Sujets { puissance, ratio }
            }
        };
        Ok(Demande { seuil, but, autres })
    }

    /// Effectifs des deux groupes : ceux donnés, ou les plus petits qui
    /// atteignent la puissance demandée.
    fn effectifs(&self, quoi: &str, min: f64, puissance: impl Fn(f64, f64) -> f64) -> FariResult<(f64, f64)> {
        match self.but {
            But::Puissance(n1, n2) => Ok((n1, n2)),
            But::Sujets { puissance: cible, ratio } => {
                let second = |n1: f64| arrondi_haut(ratio * n1).max(min);
                puissance::plus_petit(min, EFFECTIF_MAX, cible, |n1| puissance(n1, second(n1)))
                    .map(|n1| (n1, second(n1)))
                    .ok_or_else(|| err(format!("{quoi} : il faudrait plus de 10 milliards de sujets — différence trop petite")))
            }
        }
    }

    fn resultat(&self, (n1, n2): (f64, f64), puissance: f64) -> FariResult<Vec<(&'static str, Value)>> {
        Ok(vec![
            ("sujets", liste(vec![Value::Int(n1 as i64), Value::Int(n2 as i64)])),
            ("total", Value::Int((n1 + n2) as i64)),
            ("puissance", pourcent_de(puissance)?),
            ("alpha", niveau_v(self.seuil.alpha)),
            ("bilateral", Value::Bool(self.seuil.bilateral)),
        ])
    }
}

/// Entier au-dessus, sans qu'un bruit d'arrondi ajoute un sujet.
fn arrondi_haut(x: f64) -> f64 {
    (x * (1.0 - 1e-12)).ceil()
}

fn requis<'a>(v: Option<&'a Value>, quoi: &str, usage: &str) -> FariResult<&'a Value> {
    v.ok_or_else(|| err(format!("{quoi} : argument manquant — {usage}")))
}

/// Combien de sujets pour connaître une proportion à une marge près ?
pub(super) fn sujets_proportion(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "sujets_proportion";
    let usage = "sujets_proportion(15 %, 3 %, {\"niveau\": 0.95, \"population\": 2000})";
    au_plus(a, 3, usage)?;
    let p = entre_0_et_1(requis(a.first(), quoi, usage)?, quoi, "proportion attendue")?;
    let marge = entre_0_et_1(requis(a.get(1), quoi, usage)?, quoi, "marge")?;
    let o = options(a.get(2), quoi, "{\"niveau\": 0.95, \"population\": 2000}", &[NIVEAU, &["population"]])?;
    let niv = niveau_lu(o[0].as_ref(), quoi)?;
    let population = o[1].as_ref().map(|x| effectif(x, quoi, "population")).transpose()?;
    if population == Some(0.0) {
        return Err(err(format!("{quoi} : « population » : au moins 1 personne")));
    }
    let n = arrondi_haut(puissance::estimer_proportion(p, marge, calculs::z(niv), population)).max(1.0);
    if n > EFFECTIF_MAX {
        return Err(err(format!("{quoi} : il faudrait plus de 10 milliards de sujets — marge trop petite")));
    }
    let mut remarques = Vec::new();
    let rares = n * p.min(1.0 - p);
    if rares < 5.0 && population.is_none_or(|t| n < t) {
        remarques.push(phrase(format!("{} attendus dans le plus petit des deux camps, moins de 5 : la formule, fondée sur la loi normale, est alors grossière", montrer(&rapport(arrondi_sig(rares, 2))))));
    }
    Ok(dict(vec![
        ("sujets", Value::Int(n as i64)),
        ("proportion", pourcent_de(p)?),
        ("marge", pourcent_de(marge)?),
        ("population", population.map_or(Value::Null, |t| Value::Int(t as i64))),
        ("niveau", niveau_v(niv)),
        ("remarques", liste(remarques)),
    ]))
}

/// Comparer deux proportions : khi-deux, et test de Fisher par la formule
/// corrigée.
pub(super) fn sujets_deux_proportions(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "sujets_deux_proportions";
    let usage = "sujets_deux_proportions(50 %, 75 %, {\"puissance\": 90 %})";
    au_plus(a, 3, usage)?;
    let lire = |i: usize, nom: &str| -> FariResult<f64> {
        let v = requis(a.get(i), quoi, usage)?;
        let p = proportion(v, quoi, nom)?;
        if p.inc.is_empty() { Ok(p.v) } else { Err(err(format!("{quoi} : « {nom} » : proportion sans incertitude attendue, reçu {}", montrer(v)))) }
    };
    let (p1, p2) = (lire(0, "première proportion")?, lire(1, "seconde proportion")?);
    if p1 == p2 {
        return Err(err(format!("{quoi} : deux proportions différentes attendues, reçu deux fois {} — aucune étude ne montre une différence nulle", montrer(&pourcent_de(p1)?))));
    }
    let d = Demande::lire(a.get(2), quoi, COMMUNES, 2.0)?;
    let calcul = |n1: f64, n2: f64| puissance::proportions((p1, p2), (n1, n2), d.seuil);
    let (n1, n2) = d.effectifs(quoi, 2.0, calcul)?;
    let ecart = p1 - p2;
    // Pour Fisher : l'effectif corrigé, puis la puissance de même.
    let ratio = n2 / n1;
    let (f1, f2) = match d.but {
        But::Puissance(..) => (n1, n2),
        But::Sujets { puissance, ratio } => {
            let exact = puissance::plus_petit(2.0, EFFECTIF_MAX, puissance, |n| {
                let equivalent = puissance::decorriger(n, ecart, ratio);
                if equivalent > 0.0 { calcul(equivalent, ratio * equivalent) } else { 0.0 }
            }).ok_or_else(|| err(format!("{quoi} : il faudrait plus de 10 milliards de sujets — différence trop petite")))?;
            (exact, arrondi_haut(ratio * exact).max(2.0))
        }
    };
    let equivalent = puissance::decorriger(f1, ecart, f2 / f1);
    let mut paires = d.resultat((n1, n2), calcul(n1, n2))?;
    paires.push(("sujets_fisher", liste(vec![Value::Int(f1 as i64), Value::Int(f2 as i64)])));
    paires.push(("puissance_fisher", pourcent_de(if equivalent > 0.0 { calcul(equivalent, equivalent * f2 / f1) } else { 0.0 })?));
    let commune = (p1 + ratio * p2) / (1.0 + ratio);
    let mut remarques = Vec::new();
    let rares = n1.min(n2) * commune.min(1.0 - commune);
    if rares < 5.0 {
        remarques.push(phrase(format!("{} attendus dans une case si les groupes étaient pareils, moins de 5 : le khi-deux n'est plus sûr, lire plutôt « sujets_fisher »", montrer(&rapport(arrondi_sig(rares, 2))))));
    }
    paires.push(("remarques", liste(remarques)));
    Ok(dict(paires))
}

/// Comparer deux moyennes par un test de Student.
pub(super) fn sujets_deux_moyennes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "sujets_deux_moyennes";
    let usage = "sujets_deux_moyennes(5 mmHg, 12 mmHg, {\"puissance\": 90 %})";
    au_plus(a, 3, usage)?;
    let (difference, ecart_type) = (requis(a.first(), quoi, usage)?, requis(a.get(1), quoi, usage)?);
    let lus = serie(Some(&liste(vec![difference.clone(), ecart_type.clone()])), quoi, "différence et écart type", None)?;
    if lus[0].unite.reperee().is_some() && crate::science::en_grandeur(ecart_type).is_some_and(|g| g.unite != lus[0].unite) {
        return Err(err(format!("{quoi} : la différence et l'écart type s'écrivent dans la même unité de température, reçu {} et {}", montrer(difference), montrer(ecart_type))));
    }
    if lus[0].v == 0.0 {
        return Err(err(format!("{quoi} : différence nulle — aucune étude ne la montre")));
    }
    if lus[1].v <= 0.0 {
        return Err(err(format!("{quoi} : l'écart type est positif, reçu {}", montrer(ecart_type))));
    }
    let effet = (lus[0].v / lus[1].v).abs();
    let d = Demande::lire(a.get(2), quoi, MOYENNES, 2.0)?;
    let apparies = vrai_ou_faux(d.autres[0].as_ref(), quoi, "apparies", false)?;
    let mut paires = if apparies {
        // Une seule liste de paires : un ratio n'a pas de sens.
        let n = match d.but {
            But::Sujets { ratio, .. } if ratio != 1.0 => return Err(err(format!("{quoi} : « ratio » ne va pas avec « apparies » : chaque sujet est mesuré deux fois"))),
            But::Puissance(n1, n2) if n1 != n2 => return Err(err(format!("{quoi} : « sujets » : un seul nombre de paires avec « apparies »"))),
            _ => d.effectifs(quoi, 2.0, |n, _| puissance::paires(effet, n, d.seuil))?.0,
        };
        let mut p = d.resultat((n, n), puissance::paires(effet, n, d.seuil))?;
        p[0].1 = Value::Int(n as i64);
        p[1].1 = Value::Int(n as i64);
        p
    } else {
        let calcul = |n1: f64, n2: f64| puissance::moyennes(effet, (n1, n2), d.seuil);
        let n = d.effectifs(quoi, 2.0, calcul)?;
        d.resultat(n, calcul(n.0, n.1))?
    };
    paires.push(("effet", rapport(effet)));
    paires.push(("apparies", Value::Bool(apparies)));
    Ok(dict(paires))
}

/// Comparer deux survies par un test du log-rank.
pub(super) fn sujets_deux_survies(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "sujets_deux_survies";
    let usage = "sujets_deux_survies(45 %, 30 %, {\"puissance\": 90 %})";
    au_plus(a, 3, usage)?;
    let s1 = entre_0_et_1(requis(a.first(), quoi, usage)?, quoi, "survie du premier groupe à la fin de l'étude")?;
    let s2 = entre_0_et_1(requis(a.get(1), quoi, usage)?, quoi, "survie du second groupe à la fin de l'étude")?;
    let d = Demande::lire(a.get(2), quoi, SURVIES, 1.0)?;
    let risques = match &d.autres[0] {
        None => s1.ln() / s2.ln(),
        Some(v @ (Value::Int(_) | Value::Float(_) | Value::Fraction(_))) => v.to_number().unwrap_or(f64::NAN),
        Some(_) => f64::NAN,
    };
    if risques.is_nan() || risques <= 0.0 || risques.is_infinite() {
        return Err(err(format!("{quoi} : « rapport » : rapport des risques instantanés du premier groupe au second, plus grand que 0, reçu {}", d.autres[0].as_ref().map_or("rien".into(), montrer))));
    }
    if risques == 1.0 {
        return Err(err(format!("{quoi} : risques instantanés égaux (rapport 1) — aucune étude ne montre une différence nulle")));
    }
    let methode = match &d.autres[1] {
        None => Methode::Schoenfeld,
        Some(Value::Str(s)) if s == "schoenfeld" => Methode::Schoenfeld,
        Some(Value::Str(s)) if s == "freedman" => Methode::Freedman,
        Some(v) => return Err(err(format!("{quoi} : « methode » : \"schoenfeld\" ou \"freedman\", reçu {}", montrer(v)))),
    };
    let attendus = |n1: f64, n2: f64| n1 * (1.0 - s1) + n2 * (1.0 - s2);
    let calcul = |n1: f64, n2: f64| puissance::survies(risques, n1 / n2, attendus(n1, n2), d.seuil, methode);
    let (n1, n2) = d.effectifs(quoi, 1.0, calcul)?;
    let mut paires = d.resultat((n1, n2), calcul(n1, n2))?;
    let evenements = match d.but {
        But::Puissance(..) => rapport(attendus(n1, n2)),
        But::Sujets { puissance, ratio } => {
            let n = puissance::plus_petit(1.0, EFFECTIF_MAX, puissance, |e| puissance::survies(risques, 1.0 / ratio, e, d.seuil, methode));
            n.map_or(Value::Null, |e| Value::Int(e as i64))
        }
    };
    paires.push(("evenements", evenements));
    paires.push(("rapport", rapport(risques)));
    paires.push(("methode", Value::Str(if methode == Methode::Schoenfeld { "schoenfeld" } else { "freedman" }.into())));
    Ok(dict(paires))
}
