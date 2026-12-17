//! Fonctions Fari d'écoute et de jeu en direct : jouer, son_de, métronome,
//! instrument en direct, boucles, fichiers (enregistrer, charger).

use std::sync::Arc;

use indexmap::IndexMap;

use super::api::{nombre_v, opt, opt_bool, opt_nombre, options, texte_arg, verifier_options, Noms, INSTRUMENT};
use super::direct::{self, Direct};
use super::morceau::Morceau;
use super::synthe;
use super::valeur::*;
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::Value;

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["jouer", "ecouter"], jouer, Quand::Toujours),
    (&["son_de", "rendre_son"], son_de, Quand::Toujours),
    (&["metronome"], metronome, Quand::Toujours),
    (&["instrument_direct", "jouer_en_direct"], instrument_direct, Quand::Toujours),
    (&["direct_appuyer"], direct_appuyer, Quand::Toujours),
    (&["direct_relacher"], direct_relacher, Quand::Toujours),
    (&["direct_jouer"], direct_jouer, Quand::Toujours),
    (&["direct_pedale"], direct_pedale, Quand::Toujours),
    (&["direct_tout_relacher"], direct_tout_relacher, Quand::Toujours),
    (&["direct_enregistrement"], direct_enregistrement, Quand::Toujours),
    (&["direct_effacer"], direct_effacer, Quand::Toujours),
    (&["direct_fermer"], direct_fermer, Quand::Toujours),
    (&["boucle", "boucle_direct"], boucle, Quand::Toujours),
    (&["arreter_boucle", "arreter_boucles"], arreter_boucle, Quand::Toujours),
    (&["boucles"], boucles, Quand::Toujours),
    (&["tempo_boucles", "tempo_direct"], tempo_boucles, Quand::Toujours),
    (&["enregistrer"], enregistrer, Quand::Si(premier_musical_ou_notation)),
    (&["charger_morceau", "morceau_charger", "ouvrir_morceau"], charger_morceau, Quand::Toujours),
    (&["formats_musique"], formats_musique, Quand::Toujours),
];

fn premier_musical_ou_notation(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Musique(_)))
}

/// Morceau à jouer depuis n'importe quelle valeur, avec options d'écoute
/// (`propres` : celles de la fonction, en plus de l'instrument).
fn a_jouer(a: &[Value], quoi: &str, propres: Noms) -> FariResult<(Morceau, IndexMap<String, Value>)> {
    let o = match a.get(1) {
        Some(Value::Str(s)) => {
            let mut o = IndexMap::new();
            o.insert("instrument".to_string(), Value::Str(s.clone()));
            o
        }
        Some(Value::Musique(m)) if matches!(**m, Valeur::Instrument(_)) => {
            let mut o = IndexMap::new();
            o.insert("instrument".to_string(), a[1].clone());
            o
        }
        Some(v) if v.to_number().is_some() => {
            let mut o = IndexMap::new();
            o.insert("tempo".to_string(), v.clone());
            o
        }
        _ => options(a, 1),
    };
    let communes = if matches!(a.first(), Some(Value::Str(_))) { super::api_morceau::TEXTE } else { INSTRUMENT };
    verifier_options(&o, quoi, &[communes, propres])?;
    let mut m = match a.first() {
        Some(Value::Str(s)) => super::api_morceau::lire_texte(s, &o, None)?,
        Some(Value::Dict(d)) if crate::jeu::son::echantillons_son(&a[0]).is_none() => {
            let _ = d;
            return Err(err(format!("{quoi} : pour plusieurs pistes, morceau({{…}}) d'abord")));
        }
        _ => morceau_arg(a, 0, quoi)?,
    };
    if !matches!(a.first(), Some(Value::Str(_))) {
        if let Some(i) = opt(&o, &["instrument"]) {
            let i = instrument_arg(i, quoi)?;
            for p in m.pistes.iter_mut().filter(|p| !p.percussion()) {
                p.instrument = i.clone();
            }
        }
    }
    if let Some(t) = opt(&o, &["tempo"]).and_then(Value::to_number) {
        if !(1.0..=2000.0).contains(&t) {
            return Err(err(format!("{quoi} : tempo entre 1 et 2000")));
        }
        let ancien = m.tempo;
        m.tempo = t;
        for x in &mut m.tempos {
            x.1 *= t / ancien;
        }
    }
    Ok((m, o))
}

fn jouer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // Un son déjà rendu (son_charger, son_de) : le lecteur de sons.
    if let Some(Value::Dict(_)) = a.first() {
        if crate::jeu::son::echantillons_son(&a[0]).is_some() {
            return crate::jeu::son::appeler("son_jouer", a, 0);
        }
    }
    let (m, o) = a_jouer(a, "jouer", &[&["tempo"], &["volume"], &["depuis", "debut", "position"], &["attendre"], &["normaliser"]])?;
    let depuis = opt_nombre(&o, &["depuis", "debut", "position"], 0.0);
    let volume = opt_nombre(&o, &["volume"], 1.0).clamp(0.0, 4.0);
    let id = direct::jouer_morceau(&m, depuis, volume, opt_bool(&o, &["normaliser"], true)).map_err(|e| err(format!("jouer : {e}")))?;
    if opt_bool(&o, &["attendre"], true) {
        direct::attendre(id);
        Ok(Value::Null)
    } else {
        Ok(Value::Int(id as i64))
    }
}

fn son_de(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, o) = a_jouer(a, "son_de", &[&["tempo"], &["volume"], &["normaliser"]])?;
    Ok(crate::jeu::son::ranger_son(synthe::rendre_volume(&m, opt_bool(&o, &["normaliser"], true), opt_nombre(&o, &["volume"], 1.0))))
}

fn metronome(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // metronome(tempo, mesures, options) ou metronome(tempo, options).
    let o = options(a, a.iter().position(|v| matches!(v, Value::Dict(_))).unwrap_or(a.len()));
    verifier_options(&o, "metronome", &[&[&["mesure"], &["volume"], &["attendre"], &["morceau"]]])?;
    let tempo = a.first().and_then(Value::to_number).unwrap_or(120.0).clamp(1.0, 2000.0);
    let mesures = a.get(1).and_then(Value::to_int).unwrap_or(4).clamp(1, 10_000) as usize;
    let mesure = match opt(&o, &["mesure"]) {
        Some(v) => super::notation::lire_mesure(&v.to_display()).ok_or_else(|| err("metronome : mesure illisible"))?,
        None => (4, 4),
    };
    let m = direct::metronome(tempo, mesure, mesures);
    if opt_bool(&o, &["morceau"], false) {
        return Ok(morceau_v(m));
    }
    let id = direct::jouer_morceau(&m, 0.0, opt_nombre(&o, &["volume"], 1.0), true).map_err(|e| err(format!("metronome : {e}")))?;
    if opt_bool(&o, &["attendre"], true) {
        direct::attendre(id);
        Ok(Value::Null)
    } else {
        Ok(Value::Int(id as i64))
    }
}

// ─── Instrument en direct ────────────────────────────────────────────────

fn instrument_direct(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let i = match a.first() {
        Some(x) => instrument_arg(x, "instrument_direct")?,
        None => super::synthe::instrument::defaut(),
    };
    let volume = a.get(1).and_then(Value::to_number).unwrap_or(1.0).clamp(0.0, 4.0);
    Ok(v(Valeur::Direct(Direct::new(i, volume))))
}

fn direct_arg(a: &[Value], quoi: &str) -> FariResult<Arc<Direct>> {
    match a.first() {
        Some(Value::Musique(m)) => match &**m {
            Valeur::Direct(d) => Ok(d.clone()),
            _ => Err(err(format!("{quoi} : instrument en direct attendu (instrument_direct(\"piano\"))"))),
        },
        _ => Err(err(format!("{quoi} : instrument en direct attendu (instrument_direct(\"piano\"))"))),
    }
}

fn force_arg(a: &[Value], i: usize) -> f32 {
    match a.get(i) {
        Some(Value::Str(s)) => super::notation::force_nuance(s).unwrap_or(0.7),
        Some(v) => v.to_number().map(|x| if x > 1.0 { x / 127.0 } else { x }).unwrap_or(0.7) as f32,
        None => 0.7,
    }
}

/// Notes d'un argument : une note, un accord, une liste.
fn notes_de(x: &Value, quoi: &str) -> FariResult<Vec<super::hauteur::Hauteur>> {
    if let Some(h) = en_note(x) {
        return Ok(vec![h]);
    }
    if let Some(acc) = en_accord(x) {
        return Ok(super::notation::disposer(&acc, super::hauteur::OCTAVE_DEFAUT));
    }
    if let Some(k) = super::morceau::percussion_par_nom(&x.to_display()) {
        return Ok(vec![super::hauteur::Hauteur::depuis_midi(k, false)]);
    }
    Err(err(format!("{quoi} : note ou accord attendu, reçu {}", montrer(x))))
}

fn direct_appuyer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let d = direct_arg(a, "appuyer")?;
    let f = force_arg(a, 2);
    for h in notes_de(a.get(1).unwrap_or(&Value::Null), "appuyer")? {
        d.appuyer(h, f);
    }
    Ok(Value::Null)
}

fn direct_relacher(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let d = direct_arg(a, "relacher")?;
    match a.get(1) {
        None | Some(Value::Null) => d.tout_relacher(),
        Some(x) => {
            for h in notes_de(x, "relacher")? {
                d.relacher(h);
            }
        }
    }
    Ok(Value::Null)
}

fn direct_jouer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let d = direct_arg(a, "jouer")?;
    let duree = a.get(2).and_then(Value::to_number).unwrap_or(0.5).clamp(0.0, 600.0);
    let f = force_arg(a, 3);
    for h in notes_de(a.get(1).unwrap_or(&Value::Null), "jouer")? {
        d.jouer(h, f, duree);
    }
    Ok(Value::Null)
}

fn direct_pedale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let d = direct_arg(a, "pedale")?;
    d.pedale(a.get(1).is_none_or(Value::is_truthy));
    Ok(Value::Null)
}

fn direct_tout_relacher(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    direct_arg(a, "tout_relacher")?.tout_relacher();
    Ok(Value::Null)
}

fn direct_enregistrement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let d = direct_arg(a, "enregistrement")?;
    let tempo = a.get(1).and_then(Value::to_number).unwrap_or(120.0).clamp(1.0, 2000.0);
    Ok(morceau_v(d.enregistrement(tempo)))
}

fn direct_effacer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    direct_arg(a, "effacer")?.effacer();
    Ok(Value::Null)
}

fn direct_fermer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    direct_arg(a, "fermer")?.fermer();
    Ok(Value::Null)
}

// ─── Boucles ─────────────────────────────────────────────────────────────

fn boucle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let nom = texte_arg(a, 0, "boucle")?;
    let reste = &a[1..];
    let (m, o) = a_jouer(reste, "boucle", &[&["tempo"], &["volume"]])?;
    direct::boucle(&nom, m, opt_nombre(&o, &["volume"], 1.0).clamp(0.0, 4.0)).map_err(|e| err(format!("boucle : {e}")))?;
    Ok(Value::Null)
}

fn arreter_boucle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let nom = match a.first() {
        Some(Value::Str(s)) => Some(s.clone()),
        _ => None,
    };
    let net = a.iter().any(|x| matches!(x, Value::Bool(true)));
    Ok(Value::Int(direct::arreter_boucle(nom.as_deref(), net) as i64))
}

fn boucles(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(direct::noms_boucles().into_iter().map(Value::Str).collect()))
}

fn tempo_boucles(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(nombre_v(direct::tempo_boucles(a.first().and_then(Value::to_number))))
}

// ─── Fichiers ────────────────────────────────────────────────────────────

fn enregistrer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "enregistrer")?;
    let chemin = texte_arg(a, 1, "enregistrer")?;
    let o = options(a, 2);
    super::fichiers::verifier_ecriture(&chemin, &o)?;
    super::fichiers::enregistrer(&m, &chemin, &o).map_err(|e| err(format!("enregistrer : {e}")))?;
    Ok(Value::Str(chemin))
}

fn charger_morceau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let chemin = texte_arg(a, 0, "charger_morceau")?;
    let o = options(a, 1);
    super::fichiers::verifier_lecture(&chemin, &o)?;
    let m = super::fichiers::charger(&chemin, &o).map_err(|e| err(format!("charger_morceau : {e}")))?;
    Ok(morceau_v(m))
}

fn formats_musique(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(dict(vec![
        ("enregistrer", liste(super::fichiers::FORMATS_ECRITURE.iter().map(|s| Value::Str(s.to_string())).collect())),
        ("charger", liste(super::fichiers::FORMATS_LECTURE.iter().map(|s| Value::Str(s.to_string())).collect())),
    ]))
}
