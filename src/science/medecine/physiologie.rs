//! Médecine, physiologie : pression moyenne, débit cardiaque, potentiel de
//! membrane, indice de masse corporelle. Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::constantes;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{en_grandeur, err, normaliser};
use crate::value::Value;

const SYSTOLIQUE: Attendue = Attendue { nom: "la pression systolique", exemple: "120 mmHg ou 16 kPa", unite: "mmHg", min: 5.0, max: 600.0, voisines: &["mmHg", "kPa"] };
const DIASTOLIQUE: Attendue = Attendue { nom: "la pression diastolique", exemple: "80 mmHg ou 10.7 kPa", unite: "mmHg", min: 0.0, max: 600.0, voisines: &["mmHg", "kPa"] };
const FREQUENCE: Attendue = Attendue { nom: "la fréquence cardiaque", exemple: "70 min⁻¹", unite: "min⁻¹", min: 1.0, max: 600.0, voisines: &["min⁻¹"] };
const VOLUME: Attendue = Attendue { nom: "le volume éjecté", exemple: "70 mL", unite: "mL", min: 0.1, max: 1000.0, voisines: &["mL"] };
const MASSE: Attendue = Attendue { nom: "la masse", exemple: "70 kg", unite: "kg", min: 0.1, max: 1000.0, voisines: &["kg", "g"] };
const TAILLE: Attendue = Attendue { nom: "la taille", exemple: "1.75 m ou 175 cm", unite: "m", min: 0.2, max: 3.0, voisines: &["cm", "m", "mm"] };
const TEMPERATURE: Attendue = Attendue { nom: "la température", exemple: "37 °C ou 310.15 K", unite: "°C", min: -5.0, max: 60.0, voisines: &["°C", "K"] };
const DEHORS: Attendue = Attendue { nom: "la concentration dehors", exemple: "5 mM", unite: "mM", min: 0.0, max: 10_000.0, voisines: &["mM"] };
const DEDANS: Attendue = Attendue { nom: "la concentration dedans", exemple: "140 mM", unite: "mM", min: 0.0, max: 10_000.0, voisines: &["mM"] };

/// PAM ≈ PAD + (PAS − PAD)/3, dans l'unité de la systolique.
pub(super) fn pression_moyenne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "pression_moyenne";
    au_plus(a, 2, "pression_moyenne(120 mmHg, 80 mmHg)")?;
    let s = SYSTOLIQUE.lire(a.first(), quoi)?;
    let d = DIASTOLIQUE.lire(a.get(1), quoi)?;
    if s.si() < d.si() {
        return Err(err(format!("{quoi} : la systolique ({}) est plus petite que la diastolique ({}) — la systolique s'écrit en premier", s.afficher(), d.afficher())));
    }
    let d = r(d.convertir(&s.unite))?;
    let ecart = r(grandeur::ajouter(&s, &d, -1.0))?;
    let tiers = r(grandeur::diviser(&ecart, &Grandeur::nombre(3.0)))?;
    Ok(resultat(r(grandeur::ajouter(&d, &tiers, 1.0))?))
}

/// Q = fréquence × volume éjecté, en L/min.
pub(super) fn debit_cardiaque(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "debit_cardiaque";
    au_plus(a, 2, "debit_cardiaque(70 min⁻¹, 70 mL)")?;
    let f = r(FREQUENCE.lire(a.first(), quoi)?.convertir(&u("min⁻¹")))?;
    let v = r(VOLUME.lire(a.get(1), quoi)?.convertir(&u("L")))?;
    Ok(resultat(r(r(grandeur::multiplier(&f, &v))?.convertir(&u("L/min")))?))
}

/// Masse / taille², en kg/m².
pub(super) fn imc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "imc";
    au_plus(a, 2, "imc(70 kg, 1.75 m)")?;
    let m = r(MASSE.lire(a.first(), quoi)?.convertir(&u("kg")))?;
    let t = r(TAILLE.lire(a.get(1), quoi)?.convertir(&u("m")))?;
    Ok(resultat(r(grandeur::diviser(&m, &r(grandeur::puissance(&t, 2.0))?))?))
}

/// Un ion du potentiel de membrane.
struct Ion {
    nom: &'static str,
    /// +1 ou −1.
    charge: i8,
    dehors: Grandeur,
    dedans: Grandeur,
    permeabilite: Option<Grandeur>,
}

const USAGE_IONS: &str = "potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM, \"permeabilite\": 1}, …})";

fn lire_ion(cle: &str, v: &Value) -> FariResult<Ion> {
    let quoi = "potentiel_membrane";
    let (nom, charge) = match normaliser(cle).trim_end_matches(['+', '⁺', '⁻']).trim_end_matches('_') {
        "k" | "potassium" => ("K⁺", 1),
        "na" | "sodium" => ("Na⁺", 1),
        "cl" | "chlorure" => ("Cl⁻", -1),
        _ => return Err(err(format!("{quoi} : ion « {cle} » non pris en charge — cette équation ne vaut ici que pour K⁺, Na⁺ et Cl⁻"))),
    };
    let ici = format!("{quoi} : {nom}");
    let mut c = champs(Some(v), &ici, USAGE_IONS, &[&["dehors", "exterieur"], &["dedans", "interieur"], &["permeabilite"]])?;
    let permeabilite = match c[2].take() {
        None | Some(Value::Null) => None,
        Some(p) => {
            let g = match &p {
                Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(&p),
                _ => None,
            };
            let g = g.filter(|g| g.dim().est_nulle() || g.dim() == u("m/s").dim()).ok_or_else(|| err(format!("{ici} : « permeabilite » : nombre relatif ou vitesse (cm/s) attendus, reçu {}", montrer(&p))))?;
            if !g.v.is_finite() || g.v < 0.0 {
                return Err(err(format!("{ici} : la perméabilité ne peut pas être négative, reçu {}", g.afficher())));
            }
            Some(if g.dim().est_nulle() { r(grandeur::sans_unite(&g))? } else { r(g.convertir(&u("m/s")))? })
        }
    };
    let mm = u("mM");
    Ok(Ion {
        nom,
        charge,
        dehors: r(DEHORS.lire(c[0].as_ref(), &ici)?.convertir(&mm))?,
        dedans: r(DEDANS.lire(c[1].as_ref(), &ici)?.convertir(&mm))?,
        permeabilite,
    })
}

/// Goldman-Hodgkin-Katz : V = (RT/F)·ln(Σ entrée / Σ sortie), en mV. Un
/// seul ion : la perméabilité se simplifie, c'est la formule de Nernst.
pub(super) fn potentiel_membrane(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "potentiel_membrane";
    au_plus(a, 2, USAGE_IONS)?;
    let Some(Value::Dict(d)) = a.first() else {
        return Err(err(format!("{quoi} : dictionnaire d'ions attendu, reçu {} — {USAGE_IONS}", a.first().map_or("rien".into(), montrer))));
    };
    let mut ions: Vec<Ion> = Vec::new();
    for (cle, v) in d.0.verrou().iter() {
        let i = lire_ion(cle, v)?;
        if ions.iter().any(|x| x.nom == i.nom) {
            return Err(err(format!("{quoi} : {} donné deux fois", i.nom)));
        }
        ions.push(i);
    }
    if ions.is_empty() {
        return Err(err(format!("{quoi} : aucun ion — {USAGE_IONS}")));
    }
    let t = match a.get(1) {
        None => None,
        Some(o) => champs(Some(o), quoi, "{\"temperature\": 37 °C}", &[&["temperature"]])?.remove(0),
    };
    let t = match t {
        None | Some(Value::Null) => Grandeur::new(37.0, u("°C")),
        Some(v) => TEMPERATURE.lire(Some(&v), quoi)?,
    };
    let seul = ions.len() == 1;
    let mut haut: Option<Grandeur> = None;
    let mut bas: Option<Grandeur> = None;
    for i in &ions {
        let p = match &i.permeabilite {
            Some(p) => p.clone(),
            None if seul => Grandeur::nombre(1.0),
            None => return Err(err(format!("{quoi} : « permeabilite » manque pour {} — obligatoire avec plusieurs ions", i.nom))),
        };
        if ions.iter().filter_map(|x| x.permeabilite.as_ref()).any(|x| x.dim() != p.dim()) {
            return Err(err(format!("{quoi} : perméabilités toutes relatives (1, 0.04…) ou toutes en cm/s, sans mélange")));
        }
        // Un anion compte à l'envers : dedans en haut, dehors en bas.
        let (h, b) = if i.charge > 0 { (&i.dehors, &i.dedans) } else { (&i.dedans, &i.dehors) };
        for (somme, c) in [(&mut haut, h), (&mut bas, b)] {
            let terme = r(grandeur::multiplier(&p, c))?;
            *somme = Some(match somme.take() {
                None => terme,
                Some(s) => r(grandeur::ajouter(&s, &terme, 1.0))?,
            });
        }
    }
    let (Some(haut), Some(bas)) = (haut, bas) else { return Err(err(format!("{quoi} : aucun ion"))) };
    if haut.v == 0.0 || bas.v == 0.0 {
        return Err(err(format!("{quoi} : potentiel indéfini : concentration ou perméabilité nulle (le logarithme de 0 ou une division par 0 n'existent pas)")));
    }
    let constante = |nom: &str| constantes::trouver(nom).map(constantes::valeur).ok_or_else(|| err(format!("constante {nom} introuvable")));
    let rtf = r(grandeur::diviser(&r(grandeur::multiplier(&constante("R")?, &r(t.convertir(&u("K")))?))?, &constante("F")?))?;
    let ln = r(grandeur::fonction(&r(grandeur::diviser(&haut, &bas))?, f64::ln, |x| 1.0 / x))?;
    Ok(resultat(r(r(grandeur::multiplier(&rtf, &ln))?.convertir(&u("mV")))?))
}
