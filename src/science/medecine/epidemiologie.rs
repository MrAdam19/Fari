//! Médecine, épidémiologie : prévalence, incidence, comparaison de risques.
//! Voir `EPIDEMIOLOGIE.md`.

use super::calculs;
use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, fmt_nombre, nature_ou_dim, Grandeur};
use crate::science::{en_grandeur, err, g_toujours};
use crate::value::Value;

/// Cas existants / population, intervalle de Wilson.
pub(super) fn prevalence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "prevalence";
    au_plus(a, 3, "prevalence(cas, population, {\"niveau\": 0.95})")?;
    let vide = Value::Null;
    let cas = effectif(a.first().unwrap_or(&vide), quoi, "cas")?;
    let population = effectif(a.get(1).unwrap_or(&vide), quoi, "population")?;
    let niv = niveau(a.get(2), quoi)?;
    if population == 0.0 {
        return Err(err(format!("{quoi} : prévalence indéfinie : population vide (division par zéro)")));
    }
    if cas > population {
        return Err(err(format!("{quoi} : plus de cas ({}) que de personnes ({}) — prevalence(cas, population)", fmt_nombre(cas), fmt_nombre(population))));
    }
    Ok(dict(vec![
        ("prevalence", pourcent_de(cas / population)?),
        ("intervalle", pourcents(calculs::wilson(cas, population, calculs::z(niv)))?),
        ("niveau", niveau_v(niv)),
    ]))
}

/// Nouveaux cas / personnes-temps, intervalle exact de Garwood.
pub(super) fn incidence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "incidence";
    au_plus(a, 3, "incidence(cas, personnes-temps, {\"niveau\": 0.95})")?;
    let vide = Value::Null;
    let cas = effectif(a.first().unwrap_or(&vide), quoi, "cas")?;
    let v = a.get(1).unwrap_or(&vide);
    let exemple = "6400 an pour 6400 personnes-années";
    let Some(t) = (match v {
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    }) else {
        return Err(err(format!("{quoi} : personnes-temps attendues ({exemple}), reçu {}", montrer(v))));
    };
    if t.unite.est_vide() {
        return Err(err(format!("{quoi} : les personnes-temps n'ont pas d'unité (reçu {}) — écrire par exemple {exemple}", t.afficher())));
    }
    if t.dim() != u("s").dim() {
        return Err(err(format!("{quoi} : personnes-temps attendues ({exemple}), reçu {} ({})", t.afficher(), nature_ou_dim(&t.dim()))));
    }
    if !t.inc.is_empty() || !t.v.is_finite() || t.v < 0.0 {
        return Err(err(format!("{quoi} : personnes-temps positives et sans incertitude attendues, reçu {}", t.afficher())));
    }
    let niv = niveau(a.get(2), quoi)?;
    if t.v == 0.0 {
        return Err(err(format!("{quoi} : incidence indéfinie : aucune personne suivie (0 personne-temps, division par zéro)")));
    }
    let taux = |x: f64| -> FariResult<Value> {
        let mut g = r(grandeur::diviser(&Grandeur::nombre(x), &t))?;
        g.chiffres = Some(4);
        Ok(g_toujours(g))
    };
    let (bas, haut) = calculs::garwood(cas, niv);
    Ok(dict(vec![("taux", taux(cas)?), ("intervalle", liste(vec![taux(bas)?, taux(haut)?])), ("niveau", niveau_v(niv))]))
}

/// Risque relatif (Katz), rapport de cotes (Woolf), différence de risques
/// (Newcombe, 1998, méthode 10).
pub(super) fn comparer_risques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "comparer_risques";
    let usage = "comparer_risques({\"cas_exposes\": 30, \"total_exposes\": 200, \"cas_non_exposes\": 12, \"total_non_exposes\": 200})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["cas_exposes"], &["total_exposes"], &["cas_non_exposes"], &["total_non_exposes"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let e: Vec<f64> = c.iter().zip(noms).map(|(v, n)| effectif(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let niv = niveau(a.get(1), quoi)?;
    for (k, groupe) in [(0, "exposés"), (2, "non exposés")] {
        if e[k + 1] == 0.0 {
            return Err(err(format!("{quoi} : risque indéfini : groupe des {groupe} vide ({} = 0, division par zéro)", noms[k + 1][0])));
        }
        if e[k] > e[k + 1] {
            return Err(err(format!("{quoi} : « {} » ({}) dépasse « {} » ({}) — le total compte les cas et les non-cas", noms[k][0], fmt_nombre(e[k]), noms[k + 1][0], fmt_nombre(e[k + 1]))));
        }
    }
    let (x1, n1, x2, n2) = (e[0], e[1], e[2], e[3]);
    let z = calculs::z(niv);
    let mut indefinis = Vec::new();
    let (rr, irr) = mesure(calculs::risque_relatif(x1, n1, x2, n2, z), &mut indefinis);
    let (rc, irc) = mesure(calculs::rapport_cotes(x1, n1, x2, n2, z), &mut indefinis);
    Ok(dict(vec![
        ("risque_exposes", pourcent_de(x1 / n1)?),
        ("risque_non_exposes", pourcent_de(x2 / n2)?),
        ("difference_risques", pourcent_de(x1 / n1 - x2 / n2)?),
        ("intervalle_difference", pourcents(calculs::newcombe(x1, n1, x2, n2, z))?),
        ("risque_relatif", rr),
        ("intervalle_risque_relatif", irr),
        ("rapport_cotes", rc),
        ("intervalle_rapport_cotes", irc),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}
