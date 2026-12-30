//! Médecine, circulation : éjection du cœur, débit par la méthode de Fick,
//! résistance vasculaire, tension de paroi. Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::science::err;
use crate::science::grandeur::{self, Grandeur};
use crate::value::Value;

const REMPLI: Attendue = Attendue { nom: "le volume en fin de remplissage (télédiastolique)", exemple: "120 mL", unite: "mL", min: 0.1, max: 2000.0, voisines: &["mL", "L"] };
const RESTANT: Attendue = Attendue { nom: "le volume en fin de contraction (télésystolique)", exemple: "50 mL", min: 0.0, ..REMPLI };
const FREQUENCE: Attendue = Attendue { nom: "la fréquence cardiaque", exemple: "70 min⁻¹", unite: "min⁻¹", min: 1.0, max: 600.0, voisines: &["min⁻¹"] };
const CONSOMMATION: Attendue = Attendue { nom: "la consommation d'oxygène", exemple: "250 mL/min", unite: "mL/min", min: 0.1, max: 10_000.0, voisines: &["mL/min", "L/min"] };
const ARTERIEL: Attendue = Attendue { nom: "le contenu artériel en oxygène", exemple: "20 mL/dL", unite: "mL/dL", min: 0.0, max: 45.0, voisines: &["mL/dL", "mL/L"] };
const VEINEUX: Attendue = Attendue { nom: "le contenu veineux en oxygène", exemple: "15 mL/dL", ..ARTERIEL };
const ENTREE: Attendue = Attendue { nom: "la pression d'entrée", exemple: "93 mmHg ou 12.4 kPa", unite: "mmHg", min: 0.0, max: 600.0, voisines: &["mmHg", "kPa"] };
const SORTIE: Attendue = Attendue { nom: "la pression de sortie", exemple: "3 mmHg ou 0.4 kPa", min: -50.0, ..ENTREE };
const DEBIT: Attendue = Attendue { nom: "le débit de sang", exemple: "5 L/min", unite: "L/min", min: 1e-6, max: 100.0, voisines: &["L/min", "mL/min"] };
const PRESSION: Attendue = Attendue { nom: "la pression", exemple: "120 mmHg ou 16 kPa", ..ENTREE };
const RAYON: Attendue = Attendue { nom: "le rayon intérieur", exemple: "25 mm ou 2.5 cm", unite: "mm", min: 0.001, max: 200.0, voisines: &["mm", "cm", "µm"] };
const EPAISSEUR: Attendue = Attendue { nom: "l'épaisseur de la paroi", exemple: "10 mm ou 1 cm", unite: "mm", min: 0.0001, max: 100.0, voisines: &["mm", "cm", "µm"] };

const USAGE_EJECTION: &str = "ejection_coeur(120 mL, 50 mL, {\"frequence\": 70 min⁻¹})";

/// Volume éjecté : VTD − VTS ; fraction : volume éjecté / VTD.
pub(super) fn ejection_coeur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ejection_coeur";
    au_plus(a, 3, USAGE_EJECTION)?;
    let rempli = REMPLI.lire(a.first(), quoi)?;
    let restant = RESTANT.lire(a.get(1), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_EJECTION, &[&["frequence", "frequence_cardiaque"]])?;
    if rempli.si() < restant.si() {
        return Err(err(format!("{quoi} : le volume en fin de remplissage ({}) est plus petit que le volume en fin de contraction ({}) — le plus grand s'écrit en premier", rempli.afficher(), restant.afficher())));
    }
    let volume = moins(&rempli, &restant)?;
    let mut d = vec![("volume", resultat(volume.clone())), ("fraction", pourcent(&sur(&volume, &rempli)?)?)];
    if let Some(f) = donnee(&mut o[0]) {
        let f = FREQUENCE.lire(Some(&f), quoi)?;
        d.push(("debit", resultat(en(&fois(&f, &volume)?, "L/min")?)));
    }
    Ok(dict(d))
}

/// Q = VO₂ / (CaO₂ − CvO₂), en L/min.
pub(super) fn debit_fick(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "debit_fick";
    au_plus(a, 3, "debit_fick(250 mL/min, 20 mL/dL, 15 mL/dL)")?;
    let vo2 = CONSOMMATION.lire(a.first(), quoi)?;
    let arteriel = ARTERIEL.lire(a.get(1), quoi)?;
    let veineux = VEINEUX.lire(a.get(2), quoi)?;
    if veineux.si() > arteriel.si() {
        return Err(err(format!("{quoi} : le contenu veineux ({}) dépasse le contenu artériel ({}) — le contenu artériel s'écrit en premier", veineux.afficher(), arteriel.afficher())));
    }
    if veineux.si() == arteriel.si() {
        return Err(err(format!("{quoi} : résultat indéfini : contenus artériel et veineux égaux ({}), on ne peut pas diviser par zéro", arteriel.afficher())));
    }
    Ok(resultat(en(&sur(&vo2, &moins(&arteriel, &veineux)?)?, "L/min")?))
}

/// R = (P entrée − P sortie) / Q, en mmHg·min/L (unités Wood).
pub(super) fn resistance_vasculaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "resistance_vasculaire";
    au_plus(a, 3, "resistance_vasculaire(93 mmHg, 3 mmHg, 5 L/min)")?;
    let entree = ENTREE.lire(a.first(), quoi)?;
    let sortie = SORTIE.lire(a.get(1), quoi)?;
    let debit = DEBIT.lire(a.get(2), quoi)?;
    if sortie.si() > entree.si() {
        return Err(err(format!("{quoi} : la pression de sortie ({}) dépasse la pression d'entrée ({}) — la pression d'entrée s'écrit en premier", sortie.afficher(), entree.afficher())));
    }
    Ok(resultat(en(&sur(&moins(&entree, &sortie)?, &debit)?, "mmHg·min/L")?))
}

const USAGE_PAROI: &str = "tension_paroi(120 mmHg, 25 mm, 10 mm, {\"forme\": \"sphere\", \"paroi\": \"epaisse\"})";

/// Loi de Laplace, tension moyenne dans la paroi, en kPa. Sphère :
/// P·r / (h·(2 + h/r)), ou P·r / 2h si h est négligeable ; cylindre : P·r/h.
pub(super) fn tension_paroi(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tension_paroi";
    au_plus(a, 4, USAGE_PAROI)?;
    let p = PRESSION.lire(a.first(), quoi)?;
    let rayon = RAYON.lire(a.get(1), quoi)?;
    let epaisseur = en(&EPAISSEUR.lire(a.get(2), quoi)?, "mm")?;
    let mut o = options(a.get(3), quoi, USAGE_PAROI, &[&["forme"], &["paroi"]])?;
    let cylindre = choix(&mut o[0], "forme", &["sphere", "cylindre"], quoi)? == 1;
    let mince = choix(&mut o[1], "paroi", &["epaisse", "mince"], quoi)? == 1;
    let rapport = sur(&en(&rayon, "mm")?, &epaisseur)?;
    let diviseur = match (cylindre, mince) {
        (true, _) => Grandeur::nombre(1.0),
        (false, true) => Grandeur::nombre(2.0),
        (false, false) => plus(&Grandeur::nombre(2.0), &sur(&Grandeur::nombre(1.0), &rapport)?)?,
    };
    let sans_unite = r(grandeur::sans_unite(&sur(&rapport, &diviseur)?))?;
    Ok(resultat(en(&fois(&p, &sans_unite)?, "kPa")?))
}
