//! Médecine, respiration : air alvéolaire, saturation et contenu du sang en
//! oxygène, espace mort, shunt, compliance. Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::err;
use crate::science::grandeur::{self, Grandeur};
use crate::value::Value;

const CO2: Attendue = Attendue { nom: "la pression de CO₂ dans le sang artériel", exemple: "40 mmHg ou 5.3 kPa", unite: "mmHg", min: 1.0, max: 250.0, voisines: &["mmHg", "kPa"] };
const CO2_EXPIRE: Attendue = Attendue { nom: "la pression de CO₂ dans l'air expiré", exemple: "28 mmHg ou 3.7 kPa", min: 0.0, ..CO2 };
const O2: Attendue = Attendue { nom: "la pression d'oxygène", exemple: "95 mmHg ou 12.7 kPa", unite: "mmHg", min: 0.0, max: 800.0, voisines: &["mmHg", "kPa"] };
const ATMOSPHERE: Attendue = Attendue { nom: "la pression atmosphérique", exemple: "760 mmHg ou 101.3 kPa", unite: "mmHg", min: 50.0, max: 3000.0, voisines: &["mmHg", "kPa", "hPa"] };
const VAPEUR: Attendue = Attendue { nom: "la pression de vapeur d'eau", exemple: "47 mmHg ou 6.3 kPa", unite: "mmHg", min: 0.0, max: 100.0, voisines: &["mmHg", "kPa"] };
const SANG: Attendue = Attendue { nom: "la température du sang", exemple: "37 °C ou 310.15 K", unite: "°C", min: 15.0, max: 45.0, voisines: &["°C", "K"] };
const DPG: Attendue = Attendue { nom: "la concentration de 2,3-DPG dans les globules rouges", exemple: "4.65 mM", unite: "mM", min: 0.0, max: 15.0, voisines: &["mM", "µM"] };
const HEMOGLOBINE: Attendue = Attendue { nom: "la concentration d'hémoglobine", exemple: "15 g/dL ou 150 g/L", unite: "g/dL", min: 0.0, max: 30.0, voisines: &["g/L", "g/dL"] };
const POUVOIR: Attendue = Attendue { nom: "l'oxygène porté par gramme d'hémoglobine", exemple: "1.34 mL/g", unite: "mL/g", min: 1.0, max: 1.5, voisines: &["mL/g"] };
const SOLUBILITE: Attendue = Attendue { nom: "la solubilité de l'oxygène", exemple: "0.003 mL/dL/mmHg", unite: "mL/dL/mmHg", min: 0.001, max: 0.01, voisines: &["mL/dL/mmHg", "mL/L/mmHg", "mL/dL/kPa", "mL/L/kPa"] };
const COURANT: Attendue = Attendue { nom: "le volume courant", exemple: "500 mL", unite: "mL", min: 1.0, max: 10_000.0, voisines: &["mL", "L"] };
const RYTHME: Attendue = Attendue { nom: "la fréquence respiratoire", exemple: "12 min⁻¹", unite: "min⁻¹", min: 1.0, max: 300.0, voisines: &["min⁻¹"] };
const CAPILLAIRE: Attendue = Attendue { nom: "le contenu capillaire", exemple: "20 mL/dL", unite: "mL/dL", min: 0.0, max: 45.0, voisines: &["mL/dL", "mL/L"] };
const ARTERIEL: Attendue = Attendue { nom: "le contenu artériel", exemple: "18 mL/dL", ..CAPILLAIRE };
const VEINEUX: Attendue = Attendue { nom: "le contenu veineux", exemple: "14 mL/dL", ..CAPILLAIRE };
const GONFLE: Attendue = Attendue { nom: "la variation de volume", exemple: "500 mL", unite: "mL", min: 0.0, max: 10_000.0, voisines: &["mL", "L"] };
const DISTENSION: Attendue = Attendue { nom: "la différence de pression", exemple: "5 cmH2O ou 0.5 kPa", unite: "cmH2O", min: 0.01, max: 200.0, voisines: &["cmH2O", "Pa", "kPa"] };

// ─── Air alvéolaire ──────────────────────────────────────────────────────

const USAGE_AIR: &str = "air_alveolaire(40 mmHg, {\"fraction_oxygene\": 0.21, \"pression\": 760 mmHg, \"vapeur\": 47 mmHg, \"quotient\": 0.8, \"formule\": \"complete\"})";

/// PAO₂ = FIO₂·(PB − PH₂O) − PaCO₂·(FIO₂ + (1 − FIO₂)/R), dans l'unité de la
/// PaCO₂ ; forme simple : … − PaCO₂/R.
pub(super) fn air_alveolaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "air_alveolaire";
    au_plus(a, 2, USAGE_AIR)?;
    let co2 = CO2.lire(a.first(), quoi)?;
    let mut o = options(a.get(1), quoi, USAGE_AIR, &[&["fraction_oxygene", "fio2"], &["pression", "pression_atmospherique"], &["vapeur"], &["quotient", "quotient_respiratoire"], &["formule"]])?;
    let f = match donnee(&mut o[0]) {
        None => Grandeur::nombre(0.21),
        Some(v) => proportion(&v, quoi, "fraction_oxygene")?,
    };
    let pression = ou_defaut(&mut o[1], &ATMOSPHERE, 760.0, quoi)?;
    let vapeur = ou_defaut(&mut o[2], &VAPEUR, 47.0, quoi)?;
    let quotient = nombre_ou(&mut o[3], "le quotient respiratoire", 0.8, (0.3, 3.0), quoi)?;
    let complete = choix(&mut o[4], "formule", &["complete", "simple"], quoi)? == 0;
    if vapeur.si() >= pression.si() {
        return Err(err(format!("{quoi} : la vapeur d'eau ({}) ne peut pas atteindre la pression atmosphérique ({})", vapeur.afficher(), pression.afficher())));
    }
    let inspire = r(fois(&f, &moins(&pression, &vapeur)?)?.convertir(&co2.unite))?;
    let un = Grandeur::nombre(1.0);
    let par_co2 = if complete { plus(&f, &sur(&moins(&un, &f)?, &quotient)?)? } else { sur(&un, &quotient)? };
    let alveolaire = moins(&inspire, &fois(&co2, &par_co2)?)?;
    if alveolaire.v <= 0.0 {
        return Err(err(format!("{quoi} : valeurs impossibles ensemble : l'air inspiré ({} d'oxygène) n'a pas assez d'oxygène pour {} de CO₂", montrer(&resultat(inspire)), co2.afficher())));
    }
    Ok(resultat(alveolaire))
}

// ─── Saturation ──────────────────────────────────────────────────────────

const USAGE_SATURATION: &str = "saturation_oxygene(95 mmHg, {\"ph\": 7.4, \"pression_co2\": 40 mmHg, \"temperature\": 37 °C, \"dpg\": 4.65 mM})";

/// Pression de demi-saturation aux conditions habituelles, en mmHg.
const P50: f64 = 26.8;

/// Dash, Korman et Bassingthwaighte (2016), équations 6, 9, 10 et 11.
pub(super) fn saturation_oxygene(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "saturation_oxygene";
    au_plus(a, 2, USAGE_SATURATION)?;
    let p = nombre_en(&O2.lire(a.first(), quoi)?, "mmHg")?;
    let mut o = options(a.get(1), quoi, USAGE_SATURATION, &[&["ph"], &["pression_co2", "paco2"], &["temperature"], &["dpg"]])?;
    let ph = nombre_ou(&mut o[0], "le pH", 7.4, (6.5, 8.5), quoi)?;
    let co2 = nombre_en(&ou_defaut(&mut o[1], &CO2, 40.0, quoi)?, "mmHg")?;
    let t = nombre_en(&ou_defaut(&mut o[2], &SANG, 37.0, quoi)?, "°C")?;
    let dpg = nombre_en(&ou_defaut(&mut o[3], &DPG, 4.65, quoi)?, "mM")?;
    if p.v == 0.0 {
        return pourcent_de(0.0);
    }
    // Chaque facteur est le rapport à la P50 habituelle. Le pH est celui des
    // globules rouges : 0.795·pH + 1.357, soit 7.24 pour 7.4.
    let facteurs = [
        image(&ph, |x| { let d = 0.795 * (x - 7.4); 1.0 + (-25.535 * d + 10.646 * d * d - 1.764 * d * d * d) / P50 },
            |x| { let d = 0.795 * (x - 7.4); 0.795 * (-25.535 + 2.0 * 10.646 * d - 3.0 * 1.764 * d * d) / P50 })?,
        image(&co2, |x| { let d = x - 40.0; 1.0 + (0.1273 * d + 1.083e-4 * d * d) / P50 }, |x| (0.1273 + 2.0 * 1.083e-4 * (x - 40.0)) / P50)?,
        image(&dpg, |x| { let d = (x - 4.65) / 1000.0; 1.0 + (795.63 * d - 19_660.89 * d * d) / P50 },
            |x| (795.63 - 2.0 * 19_660.89 * (x - 4.65) / 1000.0) / 1000.0 / P50)?,
        image(&t, |x| { let d = x - 37.0; 1.0 + (1.435 * d + 4.163e-2 * d * d + 6.86e-4 * d * d * d) / P50 },
            |x| { let d = x - 37.0; (1.435 + 2.0 * 4.163e-2 * d + 3.0 * 6.86e-4 * d * d) / P50 })?,
    ];
    let mut p50 = Grandeur::nombre(P50);
    for f in &facteurs {
        p50 = fois(&p50, f)?;
    }
    let pente = image(&p, |x| 2.82 - 1.2 * 10f64.powf(-x / 29.25), |x| 1.2 * std::f64::consts::LN_10 / 29.25 * 10f64.powf(-x / 29.25))?;
    let cote = fois(&pente, &image(&sur(&p, &p50)?, f64::ln, |x| 1.0 / x)?)?;
    pourcent(&image(&cote, |x| 1.0 / (1.0 + (-x).exp()), |x| 1.0 / (2.0 + x.exp() + (-x).exp()))?)
}

// ─── Contenu du sang en oxygène ──────────────────────────────────────────

const USAGE_CONTENU: &str = "contenu_oxygene(15 g/dL, 98 %, 95 mmHg, {\"pouvoir\": 1.34 mL/g, \"solubilite\": 0.003 mL/dL/mmHg})";

/// Hb × pouvoir oxyphorique × saturation + solubilité × PO₂, en mL/dL.
pub(super) fn contenu_oxygene(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "contenu_oxygene";
    au_plus(a, 4, USAGE_CONTENU)?;
    let hb = HEMOGLOBINE.lire(a.first(), quoi)?;
    let Some(s) = a.get(1) else { return Err(err(format!("{quoi} : la saturation manque — {USAGE_CONTENU}"))) };
    let s = proportion(s, quoi, "saturation")?;
    let p = O2.lire(a.get(2), quoi)?;
    let mut o = options(a.get(3), quoi, USAGE_CONTENU, &[&["pouvoir", "pouvoir_oxyphorique"], &["solubilite"]])?;
    let pouvoir = ou_defaut(&mut o[0], &POUVOIR, 1.34, quoi)?;
    let solubilite = ou_defaut(&mut o[1], &SOLUBILITE, 0.003, quoi)?;
    let lie = en(&fois(&fois(&hb, &pouvoir)?, &s)?, "mL/dL")?;
    let dissous = en(&fois(&solubilite, &p)?, "mL/dL")?;
    Ok(resultat(plus(&lie, &dissous)?))
}

// ─── Espace mort ─────────────────────────────────────────────────────────

const USAGE_ESPACE: &str = "espace_mort(500 mL, 40 mmHg, 28 mmHg, {\"frequence\": 12 min⁻¹})";

/// Bohr, avec le CO₂ artériel d'Enghoff : (PaCO₂ − PĒCO₂)/PaCO₂.
pub(super) fn espace_mort(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "espace_mort";
    au_plus(a, 4, USAGE_ESPACE)?;
    let courant = COURANT.lire(a.first(), quoi)?;
    let co2 = CO2.lire(a.get(1), quoi)?;
    let expire = CO2_EXPIRE.lire(a.get(2), quoi)?;
    let mut o = options(a.get(3), quoi, USAGE_ESPACE, &[&["frequence", "frequence_respiratoire"]])?;
    if expire.si() > co2.si() {
        return Err(err(format!("{quoi} : le CO₂ expiré ({}) dépasse celui du sang artériel ({}) — le sang artériel s'écrit en premier", expire.afficher(), co2.afficher())));
    }
    let fraction = r(grandeur::sans_unite(&sur(&moins(&co2, &expire)?, &co2)?))?;
    let volume = fois(&courant, &fraction)?;
    let mut d = vec![("fraction", pourcent(&fraction)?), ("volume", resultat(volume.clone()))];
    if let Some(f) = donnee(&mut o[0]) {
        let f = RYTHME.lire(Some(&f), quoi)?;
        let par_minute = |v: &Grandeur| Ok(resultat(en(&fois(&f, v)?, "L/min")?));
        d.push(("ventilation_minute", par_minute(&courant)?));
        d.push(("ventilation_alveolaire", par_minute(&moins(&courant, &volume)?)?));
    }
    Ok(dict(d))
}

// ─── Shunt ───────────────────────────────────────────────────────────────

/// (Cc − Ca)/(Cc − Cv) : part du débit qui n'a pas rencontré d'air.
pub(super) fn shunt_pulmonaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "shunt_pulmonaire";
    au_plus(a, 3, "shunt_pulmonaire(20 mL/dL, 18 mL/dL, 14 mL/dL)")?;
    let c = CAPILLAIRE.lire(a.first(), quoi)?;
    let ar = ARTERIEL.lire(a.get(1), quoi)?;
    let v = VEINEUX.lire(a.get(2), quoi)?;
    if c.si() < ar.si() || ar.si() < v.si() {
        return Err(err(format!("{quoi} : dans l'ordre, capillaire ({}), artériel ({}), veineux ({}) : chacun doit être au moins égal au suivant", c.afficher(), ar.afficher(), v.afficher())));
    }
    if c.si() == v.si() {
        return Err(err(format!("{quoi} : résultat indéfini : contenus capillaire et veineux égaux ({}), on ne peut pas diviser par zéro", c.afficher())));
    }
    pourcent(&sur(&moins(&c, &ar)?, &moins(&c, &v)?)?)
}

// ─── Compliance ──────────────────────────────────────────────────────────

/// ΔV/ΔP, en mL/cmH₂O.
pub(super) fn compliance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "compliance";
    au_plus(a, 2, "compliance(500 mL, 5 cmH2O)")?;
    let v = GONFLE.lire(a.first(), quoi)?;
    let p = DISTENSION.lire(a.get(1), quoi)?;
    Ok(resultat(en(&sur(&v, &p)?, "mL/cmH2O")?))
}
