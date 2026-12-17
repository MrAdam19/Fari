//! Fonctions Fari d'analyse du son : hauteur, tempo, attaques, spectre,
//! tonalité, transcription d'un enregistrement en morceau.

use std::sync::Arc;

use super::analyse;
use super::api::{nombre_v, opt, options, verifier_options};
use super::hauteur::Hauteur;
use super::synthe::TAUX;
use super::valeur::*;
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::Value;

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["analyser_son", "analyse_son"], analyser_son, Quand::Toujours),
    (&["hauteur_son", "note_du_son"], hauteur_son, Quand::Toujours),
    (&["frequence_son"], frequence_son, Quand::Toujours),
    (&["tempo_son", "tempo_de"], tempo_son, Quand::Toujours),
    (&["attaques_son", "attaques"], attaques_son, Quand::Toujours),
    (&["spectre_son", "spectre"], spectre_son, Quand::Toujours),
    (&["niveau_son", "volume_son"], niveau_son, Quand::Toujours),
    (&["tonalite_son"], tonalite_son, Quand::Toujours),
    (&["transcrire", "transcription"], transcrire, Quand::Toujours),
    (&["ecart_cents", "justesse"], ecart_cents, Quand::Toujours),
];

/// Échantillons stéréo d'un son Fari ou d'un fichier.
pub(crate) fn stereo_arg(a: &[Value], quoi: &str) -> FariResult<Arc<Vec<f32>>> {
    match a.first() {
        Some(d @ Value::Dict(_)) => crate::jeu::son::echantillons_son(d).ok_or_else(|| err(format!("{quoi} : son attendu (son_charger(\"…\"), son_de(morceau), micro_enregistrer(…))"))),
        Some(Value::Str(chemin)) => crate::jeu::son::charger_fichier(chemin).map(Arc::new).map_err(|e| err(format!("{quoi} : {e}"))),
        Some(Value::Musique(m)) if matches!(**m, Valeur::Morceau(_)) => {
            let m = morceau_arg(a, 0, quoi)?;
            Ok(Arc::new(super::synthe::rendre_tout(&m, true)))
        }
        Some(autre) => Err(err(format!("{quoi} : son ou chemin de fichier attendu, reçu {}", montrer(autre)))),
        None => Err(err(format!("{quoi} : son ou chemin de fichier attendu"))),
    }
}

fn mono_arg(a: &[Value], quoi: &str) -> FariResult<Vec<f32>> {
    Ok(analyse::mono(&stereo_arg(a, quoi)?))
}

/// Hauteur dominante d'un enregistrement : médiane des hauteurs nettes,
/// trame par trame. (fréquence, clarté moyenne)
pub(crate) fn hauteur_globale(x: &[f32], taux: f64) -> Option<(f64, f64)> {
    let taille = 4096.min(x.len());
    if taille < 512 {
        return None;
    }
    let saut = taille / 2;
    let mut f = Vec::new();
    let mut i = 0;
    while i + taille <= x.len() {
        let bout = &x[i..i + taille];
        if analyse::niveau(bout).0 > 0.01 {
            if let Some((h, c)) = analyse::hauteur_yin(bout, taux, 30.0, 4200.0) {
                if c > 0.8 {
                    f.push((h, c));
                }
            }
        }
        i += saut;
    }
    if f.is_empty() {
        return None;
    }
    // La note la plus présente (en nombre de trames) : celle d'un son tenu,
    // ou la plus fréquente d'une mélodie ; puis ses seules trames.
    let la = super::reglages::diapason();
    let demi_ton = |h: f64| (69.0 + 12.0 * (h / la).log2()).round() as i64;
    let mut compte: std::collections::BTreeMap<i64, usize> = std::collections::BTreeMap::new();
    for x in &f {
        *compte.entry(demi_ton(x.0)).or_default() += 1;
    }
    let mode = compte.iter().max_by_key(|(k, n)| (**n, -**k)).map(|(k, _)| *k)?;
    f.retain(|x| demi_ton(x.0) == mode);
    f.sort_by(|a, b| a.0.total_cmp(&b.0));
    let m = f[f.len() / 2].0;
    let clarte = f.iter().map(|x| x.1).sum::<f64>() / f.len() as f64;
    // Écart des trames autour de la médiane, en cents.
    let cents: Vec<f64> = f.iter().map(|x| 1200.0 * (x.0 / m).log2()).filter(|c| c.abs() < 100.0).collect();
    let q = |p: f64| cents[((cents.len() - 1) as f64 * p).round() as usize];
    let etendue = if cents.len() >= 3 { q(0.9) - q(0.1) } else { 0.0 };
    let f0 = if etendue < 6.0 {
        // Note stable : le pic du spectre, juste même si les partiels
        // sont étirés (piano).
        analyse::affiner_frequence(x, taux, m)
    } else {
        // Vibrato : la hauteur perçue est la moyenne.
        m * 2f64.powf(cents.iter().sum::<f64>() / cents.len() as f64 / 1200.0)
    };
    Some((f0, clarte))
}

fn note_et_cents(f: f64) -> Value {
    match Hauteur::depuis_frequence(f) {
        Some(h) => note_v(h),
        None => Value::Null,
    }
}

fn analyser_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "analyser_son")?;
    let taux = TAUX as f64;
    let (rms, crete) = analyse::niveau(&x);
    let hauteur = hauteur_globale(&x, taux);
    let tempo = analyse::tempo(&x, taux);
    let attaques = analyse::attaques(&x, taux);
    let chroma = analyse::chromagramme(&x, taux);
    let classement = analyse::tonalites_profil(&chroma);
    let ton = classement.first().filter(|_| chroma.iter().sum::<f64>() > 0.0).map(|(t, m, _)| gamme_v(analyse::gamme_de_classe(*t, *m)));
    let noms = ["do", "do#", "ré", "mib", "mi", "fa", "fa#", "sol", "lab", "la", "sib", "si"];
    let total: f64 = chroma.iter().sum::<f64>().max(1e-12);
    Ok(dict(vec![
        ("duree", Value::Float((x.len() as f64 / taux * 1000.0).round() / 1000.0)),
        ("niveau", Value::Float((rms * 10000.0).round() / 10000.0)),
        ("crete", Value::Float((crete * 10000.0).round() / 10000.0)),
        ("decibels", Value::Float(if rms > 0.0 { (20.0 * rms.log10() * 10.0).round() / 10.0 } else { f64::NEG_INFINITY })),
        ("note", hauteur.map(|(f, _)| note_et_cents(f)).unwrap_or(Value::Null)),
        ("frequence", hauteur.map(|(f, _)| Value::Float((f * 100.0).round() / 100.0)).unwrap_or(Value::Null)),
        ("clarte", hauteur.map(|(_, c)| Value::Float((c * 1000.0).round() / 1000.0)).unwrap_or(Value::Float(0.0))),
        ("tempo", tempo.map(|t| Value::Float((t * 10.0).round() / 10.0)).unwrap_or(Value::Null)),
        ("attaques", liste(attaques.iter().map(|t| Value::Float((t * 1000.0).round() / 1000.0)).collect())),
        ("tonalite", ton.unwrap_or(Value::Null)),
        ("chromagramme", dict(noms.iter().zip(chroma.iter()).map(|(n, c)| (*n, Value::Float((c / total * 1000.0).round() / 1000.0))).collect())),
    ]))
}

fn hauteur_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "hauteur_son")?;
    Ok(hauteur_globale(&x, TAUX as f64).map(|(f, _)| note_et_cents(f)).unwrap_or(Value::Null))
}

fn frequence_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "frequence_son")?;
    Ok(hauteur_globale(&x, TAUX as f64).map(|(f, _)| Value::Float((f * 100.0).round() / 100.0)).unwrap_or(Value::Null))
}

fn tempo_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "tempo_son")?;
    Ok(analyse::tempo(&x, TAUX as f64).map(|t| Value::Float((t * 10.0).round() / 10.0)).unwrap_or(Value::Null))
}

fn attaques_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "attaques_son")?;
    Ok(liste(analyse::attaques(&x, TAUX as f64).iter().map(|t| Value::Float((t * 1000.0).round() / 1000.0)).collect()))
}

fn spectre_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "spectre_son")?;
    let nb = a.get(1).and_then(Value::to_int).unwrap_or(10).clamp(1, 200) as usize;
    let pics = analyse::pics_spectre(&x, TAUX as f64, nb);
    Ok(liste(pics.into_iter().map(|(f, amp)| dict(vec![
        ("frequence", Value::Float((f * 100.0).round() / 100.0)),
        ("amplitude", Value::Float((amp * 10000.0).round() / 10000.0)),
        ("note", note_et_cents(f)),
    ])).collect()))
}

fn niveau_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "niveau_son")?;
    let (rms, crete) = analyse::niveau(&x);
    Ok(dict(vec![
        ("niveau", Value::Float((rms * 10000.0).round() / 10000.0)),
        ("crete", Value::Float((crete * 10000.0).round() / 10000.0)),
        ("decibels", Value::Float(if rms > 0.0 { (20.0 * rms.log10() * 10.0).round() / 10.0 } else { f64::NEG_INFINITY })),
    ]))
}

fn tonalite_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "tonalite_son")?;
    let chroma = analyse::chromagramme(&x, TAUX as f64);
    if chroma.iter().sum::<f64>() <= 0.0 {
        return Ok(Value::Null);
    }
    let (t, m, _) = analyse::tonalites_profil(&chroma)[0];
    Ok(gamme_v(analyse::gamme_de_classe(t, m)))
}

fn transcrire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = mono_arg(a, "transcrire")?;
    let o = options(a, 1);
    verifier_options(&o, "transcrire", &[&[&["tempo"], &["instrument"]]])?;
    let tempo = match a.get(1) {
        Some(v) if v.to_number().is_some() => v.to_number(),
        _ => opt(&o, &["tempo"]).and_then(Value::to_number),
    };
    let mut m = analyse::transcrire(&x, TAUX as f64, tempo);
    if let Some(i) = opt(&o, &["instrument"]) {
        let i = instrument_arg(i, "transcrire")?;
        for p in &mut m.pistes {
            p.instrument = i.clone();
        }
    }
    Ok(morceau_v(m))
}

/// Écart en cents d'une fréquence à une note (ou à la note la plus proche).
fn ecart_cents(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = a.first().and_then(Value::to_number).filter(|f| *f > 0.0).ok_or_else(|| err("ecart_cents : fréquence en Hz attendue"))?;
    let cible = match a.get(1) {
        Some(_) => note_arg(a, 1, "ecart_cents")?.placee(),
        None => Hauteur::depuis_frequence(f).ok_or_else(|| err("ecart_cents : fréquence hors de l'audible"))?.placee(),
    };
    let mut juste = cible;
    juste.cents = 0.0;
    let ecart = 1200.0 * (f / juste.frequence()).log2();
    Ok(nombre_v((ecart * 10.0).round() / 10.0))
}
