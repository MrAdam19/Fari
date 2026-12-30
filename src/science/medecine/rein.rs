//! Médecine, rein et liquides : clairance, fraction de filtration,
//! réabsorption, échanges à travers un capillaire, pression osmotique, pH du
//! sang. Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::science::chimie::thermo::R;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{en_grandeur, err};
use crate::value::Value;

const URINE: Attendue = Attendue { nom: "la concentration dans l'urine", exemple: "40 mM ou 5 mg/mL", unite: "mM", min: 0.0, max: 5000.0, voisines: &["mM", "µM"] };
const PLASMA: Attendue = Attendue { nom: "la concentration dans le plasma", exemple: "5 mM ou 0.25 mg/mL", ..URINE };
const DEBIT_URINE: Attendue = Attendue { nom: "le débit d'urine", exemple: "1.2 mL/min", unite: "mL/min", min: 0.0, max: 500.0, voisines: &["mL/min", "mL/h", "L/j"] };
const FILTRATION: Attendue = Attendue { nom: "le débit de filtration", exemple: "125 mL/min ou 180 L/j", unite: "mL/min", min: 0.001, max: 2000.0, voisines: &["mL/min", "L/j"] };
const DEBIT_PLASMA: Attendue = Attendue { nom: "le débit de plasma dans les reins", exemple: "660 mL/min", unite: "mL/min", min: 0.001, max: 20_000.0, voisines: &["mL/min", "L/min"] };
const DEBIT_SANG: Attendue = Attendue { nom: "le débit de sang dans les reins", exemple: "1200 mL/min", ..DEBIT_PLASMA };
const DANS_CAPILLAIRE: Attendue = Attendue { nom: "la pression dans le capillaire", exemple: "35 mmHg ou 4.7 kPa", unite: "mmHg", min: 0.0, max: 200.0, voisines: &["mmHg", "kPa"] };
const DANS_TISSU: Attendue = Attendue { nom: "la pression dans le tissu", exemple: "0 mmHg", min: -50.0, ..DANS_CAPILLAIRE };
const ONCOTIQUE_CAPILLAIRE: Attendue = Attendue { nom: "la pression oncotique dans le capillaire", exemple: "25 mmHg", ..DANS_CAPILLAIRE };
const ONCOTIQUE_TISSU: Attendue = Attendue { nom: "la pression oncotique dans le tissu", exemple: "0 mmHg", ..DANS_CAPILLAIRE };
const PERMEABILITE: Attendue = Attendue { nom: "le coefficient de filtration", exemple: "0.01 mL/min/mmHg", unite: "mL/min/mmHg", min: 0.0, max: 1000.0, voisines: &["mL/min/mmHg", "mL/h/mmHg"] };
const DISSOUS: Attendue = Attendue { nom: "la concentration dissoute", exemple: "300 mM ou 0.3 M", unite: "mM", min: 0.0, max: 6000.0, voisines: &["mM", "µM"] };
const CHALEUR: Attendue = Attendue { nom: "la température", exemple: "37 °C ou 310.15 K", unite: "°C", min: 0.0, max: 100.0, voisines: &["°C", "K"] };
const ALBUMINE: Attendue = Attendue { nom: "l'albumine", exemple: "4.5 g/dL ou 45 g/L", unite: "g/dL", min: 0.0, max: 15.0, voisines: &["g/L", "g/dL"] };
const GLOBULINES: Attendue = Attendue { nom: "les globulines", exemple: "2.5 g/dL ou 25 g/L", ..ALBUMINE };
const BICARBONATE: Attendue = Attendue { nom: "le bicarbonate", exemple: "24 mM", unite: "mM", min: 0.1, max: 200.0, voisines: &["mM", "µM"] };
const CO2: Attendue = Attendue { nom: "la pression de CO₂", exemple: "40 mmHg ou 5.3 kPa", unite: "mmHg", min: 1.0, max: 250.0, voisines: &["mmHg", "kPa"] };
const SOLUBILITE: Attendue = Attendue { nom: "la solubilité du CO₂", exemple: "0.03 mM/mmHg", unite: "mM/mmHg", min: 0.01, max: 0.1, voisines: &["mM/mmHg", "mM/kPa"] };

/// Concentration en quantité (mM) ou en masse (mg/mL) par volume.
fn concentration(v: Option<&Value>, attendue: &Attendue, quoi: &str) -> FariResult<Grandeur> {
    let masse = u("mg/mL");
    match v.and_then(en_grandeur) {
        Some(g) if !g.unite.est_vide() && g.dim() == masse.dim() => Attendue { unite: "mg/mL", max: 1000.0, voisines: &["mg/mL", "mg/dL", "µg/mL"], ..*attendue }.lire(v, quoi),
        _ => attendue.lire(v, quoi),
    }
}

/// Urine puis plasma, de même nature.
fn urine_et_plasma(urine: Option<&Value>, plasma: Option<&Value>, quoi: &str) -> FariResult<(Grandeur, Grandeur)> {
    let u = concentration(urine, &URINE, quoi)?;
    let p = concentration(plasma, &PLASMA, quoi)?;
    if u.dim() != p.dim() {
        return Err(err(format!("{quoi} : les deux concentrations doivent être de même nature (deux en mM, ou deux en mg/mL), reçu {} dans l'urine et {} dans le plasma", u.afficher(), p.afficher())));
    }
    Ok((u, p))
}

/// C = U·V / P, en mL/min.
pub(super) fn clairance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "clairance";
    au_plus(a, 3, "clairance(42 mM, 15 mL/min, 5 mM)")?;
    let debit = DEBIT_URINE.lire(a.get(1), quoi)?;
    let (urine, plasma) = urine_et_plasma(a.first(), a.get(2), quoi)?;
    if plasma.v == 0.0 {
        return Err(err(format!("{quoi} : résultat indéfini : la concentration dans le plasma est nulle, on ne peut pas diviser par zéro")));
    }
    Ok(resultat(en(&fois(&sur(&urine, &plasma)?, &debit)?, "mL/min")?))
}

const USAGE_FRACTION: &str = "fraction_filtration(125 mL/min, 1200 mL/min, {\"hematocrite\": 45 %})";

/// DFG / débit plasmatique ; avec un hématocrite, le second débit est celui
/// du sang, dont le plasma fait 1 − hématocrite.
pub(super) fn fraction_filtration(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "fraction_filtration";
    au_plus(a, 3, USAGE_FRACTION)?;
    let filtre = FILTRATION.lire(a.first(), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_FRACTION, &[&["hematocrite"]])?;
    let plasma = match donnee(&mut o[0]) {
        None => DEBIT_PLASMA.lire(a.get(1), quoi)?,
        Some(h) => {
            let sang = DEBIT_SANG.lire(a.get(1), quoi)?;
            let h = proportion(&h, quoi, "hematocrite")?;
            if h.v >= 1.0 {
                return Err(err(format!("{quoi} : « hematocrite » : 100 % de globules ne laisse pas de plasma")));
            }
            fois(&sang, &moins(&Grandeur::nombre(1.0), &h)?)?
        }
    };
    if filtre.si() > plasma.si() {
        return Err(err(format!("{quoi} : le débit de filtration ({}) dépasse le débit de plasma ({}) — il s'écrit en premier", filtre.afficher(), plasma.afficher())));
    }
    pourcent(&sur(&filtre, &plasma)?)
}

/// Filtré = P·DFG ; excrété = U·V ; réabsorbé = filtré − excrété.
pub(super) fn reabsorption_renale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "reabsorption_renale";
    au_plus(a, 4, "reabsorption_renale(120.5 mL/min, 139 mM, 13.8 mM, 12.5 mL/min)")?;
    let filtration = FILTRATION.lire(a.first(), quoi)?;
    let (urine, plasma) = urine_et_plasma(a.get(2), a.get(1), quoi)?;
    let debit = DEBIT_URINE.lire(a.get(3), quoi)?;
    if debit.si() > filtration.si() {
        return Err(err(format!("{quoi} : le débit d'urine ({}) dépasse le débit de filtration ({}) — le débit de filtration s'écrit en premier", debit.afficher(), filtration.afficher())));
    }
    if plasma.v == 0.0 {
        return Err(err(format!("{quoi} : résultat indéfini : rien n'est filtré quand la concentration dans le plasma est nulle")));
    }
    let unite = if plasma.dim() == u("mM").dim() { "mmol/min" } else { "mg/min" };
    let filtre = en(&fois(&plasma, &filtration)?, unite)?;
    let excrete = en(&fois(&urine, &debit)?, unite)?;
    let reabsorbe = moins(&filtre, &excrete)?;
    let excretee = sur(&excrete, &filtre)?;
    let sens = if reabsorbe.v < 0.0 { "sécrétion" } else { "réabsorption" };
    Ok(dict(vec![
        ("filtre", resultat(filtre)),
        ("excrete", resultat(excrete)),
        ("reabsorbe", resultat(reabsorbe)),
        ("fraction_excretee", pourcent(&excretee)?),
        ("fraction_reabsorbee", pourcent(&moins(&Grandeur::nombre(1.0), &excretee)?)?),
        ("sens", Value::Str(sens.into())),
    ]))
}

const USAGE_ECHANGE: &str = "echange_capillaire(35 mmHg, 0 mmHg, 25 mmHg, 0 mmHg, {\"reflexion\": 0.9, \"coefficient\": 0.01 mL/min/mmHg})";

/// Starling : (Pc − Pt) − σ·(πc − πt), et le débit si Kf est donné.
pub(super) fn echange_capillaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "echange_capillaire";
    au_plus(a, 5, USAGE_ECHANGE)?;
    let pc = DANS_CAPILLAIRE.lire(a.first(), quoi)?;
    let pt = DANS_TISSU.lire(a.get(1), quoi)?;
    let oc = ONCOTIQUE_CAPILLAIRE.lire(a.get(2), quoi)?;
    let ot = ONCOTIQUE_TISSU.lire(a.get(3), quoi)?;
    let mut o = options(a.get(4), quoi, USAGE_ECHANGE, &[&["reflexion"], &["coefficient", "kf"]])?;
    let reflexion = match donnee(&mut o[0]) {
        None => Grandeur::nombre(1.0),
        Some(v) => proportion(&v, quoi, "reflexion")?,
    };
    let nette = en(&moins(&moins(&pc, &pt)?, &fois(&reflexion, &moins(&oc, &ot)?)?)?, "mmHg")?;
    let sens = if nette.v.abs() < 1e-9 {
        "équilibre"
    } else if nette.v > 0.0 {
        "filtration"
    } else {
        "réabsorption"
    };
    let mut d = vec![("pression_nette", resultat(nette.clone())), ("sens", Value::Str(sens.into()))];
    if let Some(k) = donnee(&mut o[1]) {
        let k = PERMEABILITE.lire(Some(&k), quoi)?;
        d.push(("debit", resultat(en(&fois(&k, &nette)?, "mL/min")?)));
    }
    Ok(dict(d))
}

const USAGE_OSMOSE: &str = "pression_osmotique(300 mM, {\"temperature\": 37 °C, \"particules\": 1, \"coefficient\": 1}) ou pression_osmotique({\"albumine\": 4.5 g/dL, \"globulines\": 2.5 g/dL})";

/// Van 't Hoff, φ·n·c·R·T ; pour les protéines du plasma, Nitta et al. (1981).
pub(super) fn pression_osmotique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "pression_osmotique";
    au_plus(a, 2, USAGE_OSMOSE)?;
    let mut o = options(a.get(1), quoi, USAGE_OSMOSE, &[&["temperature"], &["particules"], &["coefficient", "coefficient_osmotique"]])?;
    if let Some(d @ Value::Dict(_)) = a.first() {
        let mut p = options(Some(d), quoi, USAGE_OSMOSE, &[&["albumine"], &["globulines"]])?;
        if let Some(i) = o.iter_mut().position(|v| donnee(v).is_some()) {
            return Err(err(format!("{quoi} : « {} » ne sert pas pour des protéines : leur formule est ajustée sur des mesures", ["temperature", "particules", "coefficient"][i])));
        }
        return oncotique(donnee(&mut p[0]), donnee(&mut p[1]), quoi);
    }
    let c = DISSOUS.lire(a.first(), quoi)?;
    let t = r(ou_defaut(&mut o[0], &CHALEUR, 37.0, quoi)?.convertir(&u("K")))?;
    let n = nombre_ou(&mut o[1], "« particules »", 1.0, (1.0, 10.0), quoi)?;
    let phi = nombre_ou(&mut o[2], "« coefficient »", 1.0, (0.1, 2.0), quoi)?;
    let rt = fois(&Grandeur::new(R, u("J/mol/K")), &t)?;
    Ok(resultat(en(&fois(&fois(&fois(&phi, &n)?, &c)?, &rt)?, "mmHg")?))
}

/// π = A/c·(2.8c + 0.18c² + 0.012c³) + G/c·(0.9c + 0.12c² + 0.004c³), avec
/// c = A + G en g/dL et π en mmHg ; écrit ici sans diviser par c.
fn oncotique(albumine: Option<Value>, globulines: Option<Value>, quoi: &str) -> FariResult<Value> {
    if albumine.is_none() && globulines.is_none() {
        return Err(err(format!("{quoi} : « albumine » ou « globulines » attendu — {USAGE_OSMOSE}")));
    }
    let lire = |v: Option<Value>, attendue: &Attendue| match v {
        None => Ok(Grandeur::nombre(0.0)),
        Some(v) => nombre_en(&attendue.lire(Some(&v), quoi)?, "g/dL"),
    };
    let (al, gl) = (lire(albumine, &ALBUMINE)?, lire(globulines, &GLOBULINES)?);
    let c = plus(&al, &gl)?;
    let part = |x: &Grandeur, [k1, k2, k3]: [f64; 3]| {
        let somme = plus(&Grandeur::nombre(k1), &fois(&c, &plus(&Grandeur::nombre(k2), &fois(&Grandeur::nombre(k3), &c)?)?)?)?;
        fois(x, &somme)
    };
    let p = plus(&part(&al, [2.8, 0.18, 0.012])?, &part(&gl, [0.9, 0.12, 0.004])?)?;
    Ok(resultat(Grandeur { unite: u("mmHg"), ..p }))
}

const USAGE_PH: &str = "ph_sang(24 mM, 40 mmHg, {\"pk\": 6.1, \"solubilite\": 0.03 mM/mmHg})";

/// Henderson-Hasselbalch : pH = pK + log₁₀(HCO₃⁻ / (s·PCO₂)).
pub(super) fn ph_sang(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ph_sang";
    au_plus(a, 3, USAGE_PH)?;
    let bicarbonate = BICARBONATE.lire(a.first(), quoi)?;
    let co2 = CO2.lire(a.get(1), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_PH, &[&["pk"], &["solubilite"]])?;
    let pk = nombre_ou(&mut o[0], "« pk »", 6.1, (5.5, 6.5), quoi)?;
    let solubilite = ou_defaut(&mut o[1], &SOLUBILITE, 0.03, quoi)?;
    let rapport = r(grandeur::sans_unite(&sur(&bicarbonate, &fois(&solubilite, &co2)?)?))?;
    let log = image(&rapport, f64::log10, |x| 1.0 / (x * std::f64::consts::LN_10))?;
    Ok(resultat(plus(&pk, &log)?))
}
