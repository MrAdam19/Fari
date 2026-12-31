//! Médecine, circulation : écoulement dans un vaisseau (Poiseuille) et
//! vitesse de l'onde de pouls. Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::science::err;
use crate::science::grandeur::{self, Grandeur};
use crate::value::Value;
use std::f64::consts::PI;

const RAYON: Attendue = Attendue { nom: "le rayon intérieur", exemple: "3 mm", unite: "mm", min: 0.001, max: 200.0, voisines: &["mm", "cm", "µm"] };
const DIAMETRE: Attendue = Attendue { nom: "le diamètre intérieur", exemple: "6 mm", min: 0.002, max: 400.0, ..RAYON };
const LONGUEUR: Attendue = Attendue { nom: "la longueur du vaisseau", exemple: "10 cm", unite: "cm", min: 1e-4, max: 1000.0, voisines: &["cm", "mm", "m"] };
const VISCOSITE: Attendue = Attendue { nom: "la viscosité", exemple: "3.5 mPa·s", unite: "mPa·s", min: 0.01, max: 1e5, voisines: &["mPa·s", "Pa·s"] };
const DEBIT: Attendue = Attendue { nom: "le débit", exemple: "300 mL/min", unite: "mL/min", min: 0.0, max: 1e5, voisines: &["mL/min", "L/min"] };
const DIFFERENCE: Attendue = Attendue { nom: "la différence de pression", exemple: "2 mmHg", unite: "mmHg", min: 0.0, max: 600.0, voisines: &["mmHg", "Pa"] };
const MASSE_VOLUMIQUE: Attendue = Attendue { nom: "la masse volumique", exemple: "1050 kg/m³", unite: "kg/m³", min: 100.0, max: 20_000.0, voisines: &["kg/m³", "g/cm³"] };
const FREQUENCE: Attendue = Attendue { nom: "la fréquence des battements", exemple: "1.2 Hz", unite: "Hz", min: 0.001, max: 100.0, voisines: &["Hz", "min⁻¹"] };
const MODULE: Attendue = Attendue { nom: "le module d'élasticité", exemple: "0.5 MPa", unite: "MPa", min: 1e-4, max: 1e5, voisines: &["MPa", "kPa"] };
const DISTENSIBILITE: Attendue = Attendue { nom: "la distensibilité", exemple: "0.003 mmHg⁻¹", unite: "kPa⁻¹", min: 1e-7, max: 10.0, voisines: &["kPa⁻¹", "mmHg⁻¹"] };
const VITESSE: Attendue = Attendue { nom: "la vitesse de l'onde", exemple: "6 m/s", unite: "m/s", min: 0.01, max: 2000.0, voisines: &["m/s", "cm/s"] };
const EPAISSEUR: Attendue = Attendue { nom: "l'épaisseur de la paroi", exemple: "1 mm", unite: "mm", min: 0.0001, max: 100.0, voisines: &["mm", "µm"] };

/// Masse volumique du sang, en kg/m³ : OpenStax, *College Physics*, 11.2.
const SANG: f64 = 1050.0;
/// Écoulement laminaire au-dessous, turbulent au-dessus : OpenStax, 12.5.
const LAMINAIRE: f64 = 2000.0;
const TURBULENT: f64 = 3000.0;

fn nb(x: f64) -> Grandeur {
    Grandeur::nombre(x)
}

/// Rayon, donné tel quel ou par le diamètre.
fn creux(rayon: &mut Option<Value>, diametre: &mut Option<Value>, quoi: &str) -> FariResult<Option<Grandeur>> {
    match (lue(rayon, &RAYON, quoi)?, lue(diametre, &DIAMETRE, quoi)?) {
        (Some(_), Some(_)) => Err(err(format!("{quoi} : « rayon » et « diametre » : l'un ou l'autre"))),
        (None, Some(d)) => Ok(Some(sur(&d, &nb(2.0))?)),
        (r, None) => Ok(r),
    }
}

// ─── Écoulement ──────────────────────────────────────────────────────────

const USAGE_ECOULEMENT: &str = "ecoulement_vaisseau({\"rayon\": 3 mm, \"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s, \"debit\": 300 mL/min})";

/// Q = π·r⁴·ΔP / (8·µ·L) : deux des trois (r, Q, ΔP) donnent la troisième.
pub(super) fn ecoulement_vaisseau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ecoulement_vaisseau";
    au_plus(a, 1, USAGE_ECOULEMENT)?;
    let mut o = champs(a.first(), quoi, USAGE_ECOULEMENT, &[&["rayon"], &["diametre"], &["longueur"], &["viscosite"], &["debit"], &["difference_pression"], &["masse_volumique"], &["frequence"]])?;
    let manque = |nom: &str| err(format!("{quoi} : « {nom} » manque — {USAGE_ECOULEMENT}"));
    let mut diametre = o[1].take();
    let rayon = creux(&mut o[0], &mut diametre, quoi)?;
    let longueur = lue(&mut o[2], &LONGUEUR, quoi)?.ok_or_else(|| manque("longueur"))?;
    let viscosite = lue(&mut o[3], &VISCOSITE, quoi)?.ok_or_else(|| manque("viscosite"))?;
    let (debit, difference) = (lue(&mut o[4], &DEBIT, quoi)?, lue(&mut o[5], &DIFFERENCE, quoi)?);
    let masse = lue(&mut o[6], &MASSE_VOLUMIQUE, quoi)?;
    let frequence = lue(&mut o[7], &FREQUENCE, quoi)?;
    if frequence.is_some() && masse.is_none() {
        return Err(err(format!("{quoi} : « frequence » demande aussi « masse_volumique »")));
    }

    // Résistance × r⁴ = 8·µ·L/π.
    let base = fois(&nb(8.0 / PI), &fois(&viscosite, &longueur)?)?;
    let quatrieme = |r: &Grandeur| self::r(grandeur::puissance(r, 4.0));
    let (rayon, debit, difference, donnees) = match (rayon, debit, difference) {
        (Some(r), Some(q), None) => {
            let p = en(&sur(&fois(&base, &q)?, &quatrieme(&r)?)?, "mmHg")?;
            (r, q, p, [true, true, false])
        }
        (Some(r), None, Some(p)) => {
            let q = en(&sur(&fois(&p, &quatrieme(&r)?)?, &base)?, "mL/min")?;
            (r, q, p, [true, false, true])
        }
        (None, Some(q), Some(p)) => {
            if q.v == 0.0 || p.v == 0.0 {
                return Err(err(format!("{quoi} : rayon indéfini : il faut un débit et une différence de pression plus grands que zéro")));
            }
            let r = en(&self::r(grandeur::puissance(&en(&sur(&fois(&base, &q)?, &p)?, "mm⁴")?, 0.25))?, "mm")?;
            (r, q, p, [false, true, true])
        }
        _ => return Err(err(format!("{quoi} : donner deux des trois : « rayon » (ou « diametre »), « debit », « difference_pression » — la troisième est calculée"))),
    };
    let montre = |g: &Grandeur, donnee: bool| if donnee { resultat(g.clone()) } else { chiffres(g.clone(), 4) };

    let vitesse = en(&sur(&debit, &fois(&nb(PI), &r(grandeur::puissance(&rayon, 2.0))?)?)?, "cm/s")?;
    // Frottement sur la paroi : ΔP·r / (2·L) = 4·µ·Q / (π·r³).
    let cisaillement = en(&sur(&fois(&fois(&nb(4.0 / PI), &viscosite)?, &debit)?, &r(grandeur::puissance(&rayon, 3.0))?)?, "Pa")?;
    let taux = en(&sur(&cisaillement, &viscosite)?, "s⁻¹")?;
    let mut d = vec![
        ("rayon", montre(&rayon, donnees[0])),
        ("debit", montre(&debit, donnees[1])),
        ("difference_pression", montre(&difference, donnees[2])),
        ("resistance", chiffres(en(&sur(&base, &quatrieme(&rayon)?)?, "mmHg·min/L")?, 4)),
        ("vitesse_moyenne", chiffres(vitesse.clone(), 4)),
        ("vitesse_max", chiffres(fois(&nb(2.0), &vitesse)?, 4)),
        ("cisaillement", chiffres(cisaillement, 4)),
        ("taux_cisaillement", chiffres(taux.clone(), 4)),
    ];

    let mut remarques = Vec::new();
    if en(&rayon, "mm")?.v < 0.5 * (1.0 - 1e-12) {
        remarques.push("rayon de moins de 0.5 mm : la viscosité du sang n'y est plus fixe".to_string());
    }
    if taux.v > 0.0 && taux.v < 100.0 * (1.0 - 1e-12) {
        remarques.push(format!("moins de 100 s⁻¹ à la paroi ({}) : le sang qui coule aussi lentement devient plus visqueux", cite(&taux)));
    }
    if let Some(rho) = &masse {
        // Reynolds : 2·ρ·v·r/µ ; longueur d'entrée : 0.065·Re·2r.
        let re = r(grandeur::sans_unite(&sur(&fois(&fois(&nb(2.0), rho)?, &fois(&vitesse, &rayon)?)?, &viscosite)?))?;
        let entree = en(&fois(&fois(&nb(0.13), &re)?, &rayon)?, "cm")?;
        if re.v > LAMINAIRE {
            remarques.push(format!("nombre de Reynolds de {} : laminaire au-dessous de {LAMINAIRE}, turbulent au-dessus de {TURBULENT} ; la formule ne vaut que pour un écoulement laminaire", cite(&re)));
        } else if entree.si() > longueur.si() * (1.0 + 1e-12) {
            remarques.push(format!("l'écoulement ne s'établit qu'après {}, plus que la longueur du vaisseau : la vraie différence de pression est plus grande", cite(&entree)));
        }
        d.extend([("reynolds", chiffres(re, 4)), ("longueur_entree", chiffres(entree, 4))]);
        if let Some(f) = &frequence {
            // Épaisseur freinée par la paroi : √(2µ/(ρω)) ; Womersley : r·√(ρω/µ).
            let omega_rho = fois(&fois(&nb(2.0 * PI), f)?, rho)?;
            let couche = en(&r(grandeur::puissance(&en(&sur(&fois(&nb(2.0), &viscosite)?, &omega_rho)?, "mm²")?, 0.5))?, "mm")?;
            let womersley = r(grandeur::sans_unite(&fois(&sur(&rayon, &couche)?, &nb(std::f64::consts::SQRT_2))?))?;
            if couche.si() < rayon.si() {
                remarques.push(format!("débit qui bat à {} : entre deux battements, la paroi ne freine le sang que sur {} ; la formule suppose un débit régulier", f.brute().afficher(), cite(&couche)));
            }
            d.push(("womersley", chiffres(womersley, 4)));
        }
    }
    d.push(("remarques", liste(remarques.into_iter().map(Value::Str).collect())));
    Ok(dict(d))
}

// ─── Onde de pouls ───────────────────────────────────────────────────────

const USAGE_ONDE: &str = "onde_pouls({\"module\": 0.5 MPa, \"epaisseur\": 1 mm, \"rayon\": 10 mm})";

/// Bramwell et Hill : c² = 1/(ρ·D). Moens et Korteweg, paroi mince :
/// D = 2·r·(1 − ν²)/(E·h).
pub(super) fn onde_pouls(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "onde_pouls";
    au_plus(a, 1, USAGE_ONDE)?;
    let mut o = champs(a.first(), quoi, USAGE_ONDE, &[&["module"], &["distensibilite"], &["vitesse"], &["epaisseur"], &["rayon"], &["diametre"], &["masse_volumique"], &["poisson"]])?;
    let manque = |nom: &str| err(format!("{quoi} : « {nom} » manque — {USAGE_ONDE}"));
    let (module, distensibilite, vitesse) = (lue(&mut o[0], &MODULE, quoi)?, lue(&mut o[1], &DISTENSIBILITE, quoi)?, lue(&mut o[2], &VITESSE, quoi)?);
    let epaisseur = lue(&mut o[3], &EPAISSEUR, quoi)?;
    let mut diametre = o[5].take();
    let rayon = creux(&mut o[4], &mut diametre, quoi)?;
    let rho = ou_defaut(&mut o[6], &MASSE_VOLUMIQUE, SANG, quoi)?;
    let poisson_donne = matches!(&o[7], Some(v) if !matches!(v, Value::Null));
    let poisson = nombre_ou(&mut o[7], "« poisson »", 0.0, (0.0, 0.5), quoi)?;
    if [&module, &distensibilite, &vitesse].iter().filter(|g| g.is_some()).count() != 1 {
        return Err(err(format!("{quoi} : donner un seul des trois : « module », « distensibilite » ou « vitesse » — les autres sont calculés")));
    }
    // 2·r·(1 − ν²)/h : ce qui relie la distensibilité au module.
    let paroi = match (epaisseur, rayon) {
        (Some(h), Some(r)) => {
            let retenue = moins(&nb(1.0), &fois(&poisson, &poisson)?)?;
            Some(fois(&sur(&fois(&nb(2.0), &r)?, &h)?, &retenue)?)
        }
        (Some(_), None) => return Err(manque("rayon")),
        (None, Some(_)) => return Err(manque("epaisseur")),
        (None, None) if module.is_some() => return Err(manque("epaisseur")),
        (None, None) if poisson_donne => return Err(err(format!("{quoi} : « poisson » ne sert qu'avec « epaisseur » et « rayon »"))),
        (None, None) => None,
    };
    let inverse = |g: &Grandeur| sur(&nb(1.0), g);
    let (v_montree, d_montree, dist) = match (&module, distensibilite, vitesse) {
        (_, _, Some(c)) => {
            let dist = en(&inverse(&fois(&rho, &r(grandeur::puissance(&c, 2.0))?)?)?, "kPa⁻¹")?;
            (resultat(en(&c, "m/s")?), chiffres(dist.clone(), 4), dist)
        }
        (_, donnee, None) => {
            let (montree, dist) = match (donnee, &module, &paroi) {
                (Some(dist), _, _) => (resultat(dist.clone()), dist),
                (None, Some(e), Some(p)) => {
                    let dist = en(&sur(p, e)?, "kPa⁻¹")?;
                    (chiffres(dist.clone(), 4), dist)
                }
                _ => return Err(manque("epaisseur")),
            };
            let carre = en(&inverse(&fois(&rho, &dist)?)?, "m²/s²")?;
            (chiffres(en(&r(grandeur::puissance(&carre, 0.5))?, "m/s")?, 4), montree, dist)
        }
    };
    let mut d = vec![("vitesse", v_montree), ("distensibilite", d_montree)];
    match (module, paroi) {
        (Some(e), _) => d.push(("module", resultat(e))),
        (None, Some(p)) => d.push(("module", chiffres(en(&sur(&p, &dist)?, "MPa")?, 4))),
        _ => {}
    }
    Ok(dict(d))
}
