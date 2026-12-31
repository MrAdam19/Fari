//! Médecine, biostatistique : manque-t-il des études ? Voir
//! `BIOSTATISTIQUE.md`.

use super::entonnoir::{self, Impossible};
use super::groupes::phrase;
use super::lecture::*;
use super::multiples::student_bilateral;
use super::synthese::{etudes_lues, USAGE_ETUDES};
use super::{calculs, comparer, modeles};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::science::donnees::signal::student_quantile;
use crate::science::err;
use crate::value::Value;

/// Tests d'asymétrie d'un entonnoir, et effet moyen si on le complète.
pub(super) fn biais_publication(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "biais_publication";
    au_plus(a, 2, &format!("biais_publication({USAGE_ETUDES})"))?;
    let mut o = options(a.get(1), quoi, "{\"mesure\": \"risque_relatif\", \"cote\": \"gauche\"}", &[&["mesure"], &["niveau_etudes"], NIVEAU, &["modele"], &["cote"]])?;
    let niv = niveau_lu(o[2].as_ref(), quoi)?;
    let fixe = choix(&mut o[3], "modele", &["aleatoire", "fixe"], quoi)? == 1;
    let gauche = match donnee(&mut o[4]) {
        None => None,
        cote => Some(choix(&mut { cote }, "cote", &["gauche", "droite"], quoi)? == 0),
    };
    let mut remarques = Vec::new();
    let niveau_etudes = o[1].take();
    let e = etudes_lues(a.first(), &mut o[0], niveau_etudes.as_ref(), quoi, &mut remarques)?;
    let k = e.lues.len();
    if k < 3 {
        return Err(err(format!("{quoi} : au moins 3 études — {USAGE_ETUDES}")));
    }
    if k < 10 {
        remarques.push(phrase("moins de 10 études : le manuel Cochrane déconseille alors ces tests, trop peu puissants".into()));
    }
    if e.cotes {
        remarques.push(phrase("rapport de cotes : le manuel Cochrane déconseille le test d'Egger, l'erreur-type y dépend de l'effet".into()));
    }
    let mut indefinis = Vec::new();
    let egger = match entonnoir::egger(&e.lues) {
        Ok(r) => {
            let t = student_quantile((1.0 + niv) / 2.0, r.ddl);
            let bornes = |(x, erreur): (f64, f64)| [x - t * erreur, x + t * erreur];
            let rapport_t = r.biais.0 / r.biais.1;
            dict(vec![
                ("biais", reel(r.biais.0)),
                ("intervalle", liste(bornes(r.biais).map(reel).to_vec())),
                ("t", rapport(rapport_t)),
                ("ddl", Value::Int(r.ddl as i64)),
                ("p_valeur", probabilite(student_bilateral(rapport_t, r.ddl))),
                ("effet_limite", e.effet(r.limite.0)),
                ("intervalle_limite", liste(bornes(r.limite).map(|x| e.effet(x)).to_vec())),
            ])
        }
        Err(Impossible::MemeTaille) => {
            indefinis.push(phrase("tests d'Egger et de Begg indéfinis : toutes les études ont la même erreur-type, il n'y a pas d'entonnoir".into()));
            Value::Null
        }
        Err(Impossible::SansDispersion) => {
            indefinis.push(phrase("test d'Egger indéfini : les effets suivent exactement une droite (division par zéro)".into()));
            Value::Null
        }
    };
    let begg = match entonnoir::begg(&e.lues) {
        Some(lien) => dict(vec![("tau", rapport(lien.r)), ("p_valeur", probabilite(lien.p)), ("loi", comparer::nom_loi(lien.loi))]),
        None => {
            if !entonnoir::meme_taille(&e.lues) {
                indefinis.push(phrase("test de Begg indéfini : toutes les études ont le même effet (division par zéro)".into()));
            }
            Value::Null
        }
    };
    let z = calculs::z(niv);
    let complement = if gauche.is_none() && entonnoir::meme_taille(&e.lues) {
        indefinis.push(phrase("complément indéfini : des études de même taille ne disent pas de quel côté il en manque — écrire « cote »".into()));
        Value::Null
    } else if let Some(c) = entonnoir::completer(&e.lues, fixe, gauche) {
        dict(vec![
            ("manquantes", Value::Int(c.ajoutees.len() as i64)),
            ("cote", Value::Str(if c.gauche { "gauche" } else { "droite" }.into())),
            ("effets", liste(c.ajoutees.iter().map(|x| e.effet(x.0)).collect())),
            ("erreurs_types", liste(c.ajoutees.iter().map(|x| e.erreur(x.1)).collect())),
            ("effet", e.effet(c.effet.0)),
            ("intervalle", e.intervalle(c.effet, z)),
        ])
    } else {
        indefinis.push(phrase("complément indéfini : le nombre d'études manquantes ne se stabilise pas".into()));
        Value::Null
    };
    let s = modeles::synthese(&e.lues);
    let moyen = if fixe { s.fixe } else { s.aleatoire };
    Ok(dict(vec![
        ("etudes", liste(e.noms.clone())),
        ("effets", liste(e.lues.iter().map(|x| e.effet(x.0)).collect())),
        ("erreurs_types", liste(e.lues.iter().map(|x| e.erreur(x.1)).collect())),
        ("effet", e.effet(moyen.0)),
        ("intervalle", e.intervalle(moyen, z)),
        ("egger", egger),
        ("begg", begg),
        ("complement", complement),
        ("niveau", niveau_v(niv)),
        ("remarques", liste(remarques)),
        ("indefinis", liste(indefinis)),
    ]))
}
