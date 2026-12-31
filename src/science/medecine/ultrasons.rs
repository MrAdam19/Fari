//! Médecine, imagerie : écho, réflexion et effet Doppler des ultrasons.
//! Voir `IMAGERIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{en_grandeur, err, normaliser};
use crate::value::Value;

const FREQUENCE: Attendue = Attendue { nom: "la fréquence des ultrasons", exemple: "5 MHz", unite: "MHz", min: 0.02, max: 1000.0, voisines: &["MHz", "kHz", "GHz"] };
const PROFONDEUR: Attendue = Attendue { nom: "la profondeur", exemple: "4 cm", unite: "cm", min: 1e-4, max: 1000.0, voisines: &["cm", "mm", "m"] };
const DUREE: Attendue = Attendue { nom: "la durée de l'aller-retour", exemple: "52 µs", unite: "µs", min: 1e-3, max: 1e5, voisines: &["µs", "ms"] };
const CELERITE: Attendue = Attendue { nom: "la célérité des ultrasons", exemple: "1540 m/s", unite: "m/s", min: 100.0, max: 10_000.0, voisines: &["m/s", "km/s"] };
const PAR_FREQUENCE: Attendue = Attendue { nom: "l'atténuation", exemple: "0.7 dB/cm/MHz", unite: "dB/cm/MHz", min: 0.0, max: 1000.0, voisines: &["dB/cm/MHz"] };
const PAR_LONGUEUR: Attendue = Attendue { nom: "l'atténuation", exemple: "0.7 dB/cm/MHz", unite: "dB/cm", min: 0.0, max: 1e5, voisines: &["dB/cm"] };
const IMPEDANCE: Attendue = Attendue { nom: "l'impédance acoustique", exemple: "1.7e6 kg/m²/s", unite: "kg/m²/s", min: 1.0, max: 1e9, voisines: &["kg/m²/s"] };
const VITESSE: Attendue = Attendue { nom: "la vitesse du sang", exemple: "60 cm/s", unite: "cm/s", min: -5000.0, max: 5000.0, voisines: &["cm/s", "mm/s", "m/s"] };
const DECALAGE: Attendue = Attendue { nom: "le décalage de fréquence", exemple: "1.9 kHz", unite: "Hz", min: -1e7, max: 1e7, voisines: &["Hz", "kHz"] };
const CADENCE: Attendue = Attendue { nom: "la cadence des impulsions", exemple: "5 kHz", unite: "kHz", min: 1e-3, max: 1e4, voisines: &["kHz", "Hz"] };

/// Célérité supposée par les appareils, en m/s.
const TISSU_MOU: f64 = 1540.0;

/// Atténuation, en dB/cm/MHz : AIEA, *Diagnostic Radiology Physics*,
/// tableau 12.1. Seuls les tissus mous suivent à peu près la fréquence.
const ATTENUATIONS: [(&str, f64); 4] = [("graisse", 0.52), ("foie", 0.96), ("sang", 0.17), ("muscle", 1.2)];

/// Impédances, en kg/(m²·s) : OpenStax, *College Physics*, 17.7 ; foie : AIEA,
/// tableau 12.1.
const IMPEDANCES: [(&str, f64); 6] = [("air", 429.0), ("eau", 1.50e6), ("graisse", 1.34e6), ("foie", 1.65e6), ("sang", 1.66e6), ("muscle", 1.70e6)];

fn connue(table: &[(&str, f64)], nom: &str) -> Option<f64> {
    table.iter().find(|(n, _)| *n == normaliser(nom)).map(|(_, x)| *x)
}

fn noms(table: &[(&str, f64)]) -> String {
    table.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
}

fn deux() -> Grandeur {
    Grandeur::nombre(2.0)
}

/// Une grandeur de cette nature ?
fn est(v: Option<&Value>, a: &Attendue) -> bool {
    v.and_then(en_grandeur).is_some_and(|g| g.dim() == u(a.unite).dim())
}

// ─── Écho ────────────────────────────────────────────────────────────────

const USAGE_ECHO: &str = "echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": 0.7 dB/cm/MHz})";

/// λ = c/f ; z = c·t/2 ; cadence maximale c/(2z) ; atténuation α·f·2z.
pub(super) fn echo_ultrasons(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "echo_ultrasons";
    au_plus(a, 3, USAGE_ECHO)?;
    let f = FREQUENCE.lire(a.first(), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_ECHO, &[&["celerite", "vitesse"], &["attenuation"]])?;
    let c = ou_defaut(&mut o[0], &CELERITE, TISSU_MOU, quoi)?;
    let z = if est(a.get(1), &DUREE) {
        sur(&fois(&c, &DUREE.lire(a.get(1), quoi)?)?, &deux())?
    } else if est(a.get(1), &PROFONDEUR) {
        PROFONDEUR.lire(a.get(1), quoi)?
    } else {
        return Err(err(format!("{quoi} : profondeur (4 cm) ou durée de l'aller-retour (52 µs) attendue, avec son unité, reçu {} — {USAGE_ECHO}", a.get(1).map_or("rien".into(), montrer))));
    };
    let z = en(&z, "cm")?;
    let duree = sur(&fois(&deux(), &z)?, &c)?;
    let mut d = vec![
        ("longueur_onde", chiffres(en(&sur(&c, &f)?, "mm")?, 4)),
        ("profondeur", chiffres(z.clone(), 4)),
        ("duree", chiffres(en(&duree, "µs")?, 4)),
        ("cadence_max", chiffres(en(&sur(&Grandeur::nombre(1.0), &duree)?, "kHz")?, 4)),
    ];
    if let Some(v) = donnee(&mut o[1]) {
        let mhz = nombre_en(&f, "MHz")?;
        let par_cm = match &v {
            Value::Str(s) => match connue(&ATTENUATIONS, s) {
                Some(x) => fois(&Grandeur::nombre(x), &mhz)?,
                None => return Err(err(format!("{quoi} : « {s} » : atténuation inconnue — {}, ou un nombre avec son unité (0.7 dB/cm/MHz, ou 2 dB/cm à cette fréquence)", noms(&ATTENUATIONS)))),
            },
            _ => {
                // Sans dB, 0.7 cm⁻¹ pourrait être en népers.
                if en_grandeur(&v).is_some_and(|g| !g.unite.est_vide() && !g.unite.to_string().contains("dB")) {
                    return Err(err(format!("{quoi} : l'atténuation s'écrit en dB (0.7 dB/cm/MHz, ou 2 dB/cm à cette fréquence), reçu {}", montrer(&v))));
                }
                if est(Some(&v), &PAR_LONGUEUR) {
                    nombre_en(&PAR_LONGUEUR.lire(Some(&v), quoi)?, "dB/cm")?
                } else {
                    fois(&nombre_en(&PAR_FREQUENCE.lire(Some(&v), quoi)?, "dB/cm/MHz")?, &mhz)?
                }
            }
        };
        let db = fois(&par_cm, &fois(&deux(), &nombre_en(&z, "cm")?)?)?;
        let reste = image(&db, |x| 10f64.powf(-x / 10.0), |x| -std::f64::consts::LN_10 / 10.0 * 10f64.powf(-x / 10.0))?;
        d.push(("attenuation", chiffres(Grandeur { unite: u("dB"), ..db }, 4)));
        d.push(("reste", pourcent(&reste)?));
    }
    Ok(dict(d))
}

// ─── Réflexion ───────────────────────────────────────────────────────────

const USAGE_REFLEXION: &str = "reflexion_ultrasons(\"graisse\", \"muscle\") ou reflexion_ultrasons(1.34e6 kg/m²/s, 1.7e6 kg/m²/s)";

fn impedance(v: Option<&Value>, quoi: &str) -> FariResult<Grandeur> {
    match v {
        None => Err(err(format!("{quoi} : deux milieux attendus — {USAGE_REFLEXION}"))),
        Some(Value::Str(s)) => match connue(&IMPEDANCES, s) {
            Some(x) => Ok(Grandeur::new(x, u("kg/m²/s"))),
            None if normaliser(s) == "os" => Err(err(format!("{quoi} : « os » : son impédance va de 5.7 à 7.8×10⁶ kg/(m²·s) selon l'os : écrire la valeur (7e6 kg/m²/s)"))),
            None => Err(err(format!("{quoi} : « {s} » : milieu inconnu — {}, ou une impédance (1.7e6 kg/m²/s, ou masse volumique × célérité)", noms(&IMPEDANCES)))),
        },
        _ => en(&IMPEDANCE.lire(v, quoi)?, "kg/m²/s"),
    }
}

/// Incidence droite : amplitude (Z₂ − Z₁)/(Z₂ + Z₁) ; intensité : son carré.
pub(super) fn reflexion_ultrasons(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "reflexion_ultrasons";
    au_plus(a, 2, USAGE_REFLEXION)?;
    let (z1, z2) = (impedance(a.first(), quoi)?, impedance(a.get(1), quoi)?);
    let amplitude = r(grandeur::sans_unite(&sur(&moins(&z2, &z1)?, &plus(&z2, &z1)?)?))?;
    let reflechi = image(&amplitude, |x| x * x, |x| 2.0 * x)?;
    Ok(dict(vec![
        ("reflechi", pourcent(&reflechi)?),
        ("transmis", pourcent(&moins(&Grandeur::nombre(1.0), &reflechi)?)?),
        ("amplitude", nombre(amplitude)),
        ("impedances", liste(vec![resultat(z1), resultat(z2)])),
    ]))
}

// ─── Doppler ─────────────────────────────────────────────────────────────

const USAGE_DOPPLER: &str = "doppler_sang(5 MHz, 60 cm/s, {\"angle\": 60°, \"cadence\": 5 kHz})";

/// Δf = 2·f₀·v·cos θ / c. Émission par impulsions : au-delà de cadence/2, le
/// décalage se replie.
pub(super) fn doppler_sang(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "doppler_sang";
    au_plus(a, 3, USAGE_DOPPLER)?;
    let f = FREQUENCE.lire(a.first(), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_DOPPLER, &[&["angle"], &["celerite"], &["cadence", "prf"], &["profondeur"]])?;
    let theta = donnee(&mut o[0]).map_or(Ok(Grandeur::nombre(0.0)), |v| angle(&v, quoi))?;
    let c = ou_defaut(&mut o[1], &CELERITE, TISSU_MOU, quoi)?;
    let mut cos = image(&theta, f64::cos, |x| -x.sin())?;
    let droit = cos.v.abs() < 1e-12;
    if droit {
        cos.v = 0.0;
    }
    // Décalage pour une vitesse de 1 : 2·f₀·cos θ / c.
    let facteur = sur(&fois(&fois(&deux(), &f)?, &cos)?, &c)?;
    let (decalage, vitesse) = if est(a.get(1), &VITESSE) {
        let v = VITESSE.lire(a.get(1), quoi)?;
        (en(&fois(&facteur, &v)?, "Hz")?, en(&v, "cm/s")?)
    } else if est(a.get(1), &DECALAGE) {
        let d = DECALAGE.lire(a.get(1), quoi)?;
        if droit {
            return Err(err(format!("{quoi} : résultat indéfini : à 90°, le sang ne produit aucun décalage, quelle que soit sa vitesse")));
        }
        (en(&d, "Hz")?, en(&sur(&d, &facteur)?, "cm/s")?)
    } else {
        return Err(err(format!("{quoi} : vitesse (60 cm/s) ou décalage de fréquence (1.9 kHz) attendu, avec son unité, reçu {} — {USAGE_DOPPLER}", a.get(1).map_or("rien".into(), montrer))));
    };
    let mut d = vec![("decalage", chiffres(decalage.clone(), 4)), ("vitesse", chiffres(vitesse, 4))];

    let cadence = donnee(&mut o[2]).map(|v| CADENCE.lire(Some(&v), quoi)).transpose()?;
    let profondeur = donnee(&mut o[3]).map(|v| PROFONDEUR.lire(Some(&v), quoi)).transpose()?;
    let cadence_max = profondeur.as_ref().map(|z| en(&sur(&c, &fois(&deux(), z)?)?, "kHz")).transpose()?;
    if let Some(m) = &cadence_max {
        d.push(("cadence_max", chiffres(m.clone(), 4)));
    }
    let Some(emise) = cadence.or_else(|| cadence_max.clone()) else { return Ok(dict(d)) };
    let (mut remarques, mut indefinis) = (Vec::new(), Vec::new());
    if let (Some(m), Some(z)) = (&cadence_max, &profondeur) {
        if emise.si() > m.si() * (1.0 + 1e-12) {
            let m = Grandeur { v: arrondi_sig(m.v, 4), inc: Vec::new(), ..m.clone() };
            remarques.push(Value::Str(format!("cadence maximale dépassée ({} pour {}) : l'écho revient après l'impulsion suivante, et sa profondeur devient ambiguë", m.afficher(), z.afficher())));
        }
    }
    let emise = en(&emise, "Hz")?;
    // Un décalage hors de ± cadence/2 est relevé à un multiple de la cadence près.
    let tours = if decalage.v.abs() > emise.v / 2.0 * (1.0 + 1e-12) { (decalage.v / emise.v).round() } else { 0.0 };
    let affiche = moins(&decalage, &fois(&Grandeur::nombre(tours), &emise)?)?;
    let (limite, vitesse_affichee) = if droit {
        indefinis.push(Value::Str("vitesse limite et vitesse affichée : à 90°, aucune vitesse ne produit de décalage".into()));
        (Value::Null, Value::Null)
    } else {
        let limite = en(&sur(&sur(&emise, &deux())?, &facteur)?, "cm/s")?;
        (chiffres(grandeur::absolu(&limite), 4), chiffres(en(&sur(&affiche, &facteur)?, "cm/s")?, 4))
    };
    d.extend([
        ("cadence", chiffres(en(&emise, "kHz")?, 4)),
        ("vitesse_limite", limite),
        ("repliement", Value::Bool(tours != 0.0)),
        ("decalage_affiche", chiffres(affiche, 4)),
        ("vitesse_affichee", vitesse_affichee),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]);
    Ok(dict(d))
}
