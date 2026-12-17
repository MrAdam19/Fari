//! Fonctions Fari de théorie musicale : notes, intervalles, accords,
//! gammes, harmonie, réglages (diapason, tempérament, noms anglais).

use std::sync::Arc;

use indexmap::IndexMap;

use super::accord::{self, Accord};
use super::gamme::{self, Gamme};
use super::harmonie;
use super::hauteur::{self, Hauteur};
use super::intervalle::{self, Intervalle};
use super::reglages;
use super::valeur::*;
use super::{Api, Quand};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{Value, Verrou};

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["note"], note, Quand::Toujours),
    (&["notes"], notes, Quand::Toujours),
    (&["intervalle", "intervalle_musical"], intervalle_f, Quand::Si(intervalle_musical)),
    (&["accord"], accord_f, Quand::Toujours),
    (&["gamme", "mode_de"], gamme_f, Quand::Toujours),
    (&["frequence", "frequence_note"], frequence, Quand::Toujours),
    (&["midi", "numero_midi"], midi, Quand::Toujours),
    (&["note_de_frequence", "note_frequence"], note_de_frequence, Quand::Toujours),
    (&["transposer", "transposition"], transposer, Quand::Si(premier_musical_ou_texte)),
    (&["enharmonique", "enharmoniques"], enharmonique, Quand::Toujours),
    (&["enharmonies"], enharmonies, Quand::Toujours),
    (&["renverser", "renversement"], renverser, Quand::Toujours),
    (&["chiffrage", "degre_romain", "chiffrer"], chiffrage, Quand::Toujours),
    (&["degre"], degre, Quand::Si(premier_gamme)),
    (&["degre_dans", "degre_de"], degre_dans, Quand::Toujours),
    (&["accords_de", "accords_de_gamme", "accords_diatoniques"], accords_de, Quand::Toujours),
    (&["progression", "suite_accords"], progression, Quand::Toujours),
    (&["progressions"], progressions, Quand::Toujours),
    (&["armure"], armure, Quand::Toujours),
    (&["relative", "gamme_relative"], relative, Quand::Toujours),
    (&["homonyme", "gamme_homonyme"], homonyme, Quand::Toujours),
    (&["mode_gamme", "mode_degre"], mode_gamme, Quand::Toujours),
    (&["consonance"], consonance, Quand::Toujours),
    (&["identifier_accord", "reconnaitre_accord", "nom_accord"], identifier_accord, Quand::Toujours),
    (&["intervalles"], intervalles, Quand::Toujours),
    (&["diapason"], diapason, Quand::Toujours),
    (&["temperament"], temperament, Quand::Toujours),
    (&["notation_anglaise", "noms_anglais"], notation_anglaise, Quand::Toujours),
    (&["gammes"], gammes, Quand::Toujours),
    (&["types_accords", "accords_connus"], types_accords, Quand::Toujours),
    (&["temperaments"], temperaments, Quand::Toujours),
    (&["cycle_quintes", "cycle_des_quintes"], cycle_quintes, Quand::Toujours),
    (&["est_dans", "appartient"], est_dans, Quand::Si(premier_musical_ou_texte)),
];

pub(crate) fn premier_musical(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Musique(_)))
}

pub(crate) fn premier_musical_ou_texte(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Musique(_) | Value::Str(_)))
}

fn premier_gamme(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Musique(m)) if matches!(**m, Valeur::Gamme(_))) || (matches!(a.first(), Some(Value::Str(_))) && a.first().and_then(en_gamme).is_some() && a.len() == 2)
}

fn intervalle_musical(a: &[Value]) -> bool {
    match a {
        [Value::Musique(_), ..] | [_, Value::Musique(_), ..] => true,
        [Value::Str(s)] => intervalle::lire(s).is_some(),
        [Value::Str(x), Value::Str(y)] => hauteur::lire(x).is_some() && hauteur::lire(y).is_some(),
        _ => false,
    }
}

pub(crate) fn options(args: &[Value], i: usize) -> IndexMap<String, Value> {
    match args.get(i) {
        Some(Value::Dict(d)) => d.0.verrou().iter().map(|(k, v)| (crate::jeu::couleur::normaliser_nom(k), v.clone())).collect(),
        _ => IndexMap::new(),
    }
}

/// Options qu'une fonction accepte : pour chacune, le nom documenté puis ses
/// synonymes (noms normalisés, comme les rend `options`).
pub(crate) type Noms = &'static [&'static [&'static str]];

/// L'option `instrument`, seule à valoir pour un morceau déjà écrit.
pub(crate) const INSTRUMENT: Noms = &[&["instrument"]];

pub(crate) fn option_connue(nom: &str, admises: &[Noms]) -> bool {
    admises.iter().any(|l| l.iter().any(|n| n.contains(&nom)))
}

/// « jouer : l'option « volum » n'existe pas — options : … », avec le nom le
/// plus proche en suggestion.
pub(crate) fn option_inconnue(nom: &str, quoi: &str, admises: &[Noms]) -> FariError {
    let mut noms: Vec<&str> = Vec::new();
    for n in admises.iter().flat_map(|l| l.iter()) {
        if !noms.contains(&n[0]) {
            noms.push(n[0]);
        }
    }
    let liste = if noms.is_empty() { String::new() } else { format!(" — options : {}", noms.join(", ")) };
    let e = err(format!("{quoi} : l'option « {nom} » n'existe pas{liste}"));
    match crate::error::suggest(nom, admises.iter().flat_map(|l| l.iter()).flat_map(|n| n.iter().copied())) {
        Some(proche) => e.with_hint(proche),
        None => e,
    }
}

/// Refuse une option inconnue : ignorée sans rien dire, elle laisserait
/// croire qu'elle a servi.
pub(crate) fn verifier_options(o: &IndexMap<String, Value>, quoi: &str, admises: &[Noms]) -> FariResult<()> {
    match o.keys().find(|k| !option_connue(k, admises)) {
        Some(k) => Err(option_inconnue(k, quoi, admises)),
        None => Ok(()),
    }
}

pub(crate) fn opt<'a>(o: &'a IndexMap<String, Value>, noms: &[&str]) -> Option<&'a Value> {
    noms.iter().find_map(|n| o.get(*n)).filter(|v| !matches!(v, Value::Null))
}

pub(crate) fn opt_nombre(o: &IndexMap<String, Value>, noms: &[&str], defaut: f64) -> f64 {
    opt(o, noms).and_then(Value::to_number).unwrap_or(defaut)
}

pub(crate) fn opt_bool(o: &IndexMap<String, Value>, noms: &[&str], defaut: bool) -> bool {
    opt(o, noms).map(Value::is_truthy).unwrap_or(defaut)
}

pub(crate) fn texte_arg(args: &[Value], i: usize, quoi: &str) -> FariResult<String> {
    match args.get(i) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(v) => Err(err(format!("{quoi} : texte attendu, reçu {}", montrer(v)))),
        None => Err(err(format!("{quoi} : texte attendu"))),
    }
}

/// Octave saisie par l'utilisateur : française (do3 = do central) ou anglaise.
pub(crate) fn octave_saisie(o: i64) -> i32 {
    if reglages::anglais() { o as i32 } else { o as i32 + 1 }
}

pub(crate) fn nombre_v(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 1e15 { Value::Int(x as i64) } else { Value::Float(x) }
}

fn note(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut h = note_arg(a, 0, "note")?;
    if let Some(o) = a.get(1) {
        let o = o.to_int().ok_or_else(|| err("note : l'octave est un entier (note(\"do\", 4))"))?;
        h = h.avec_octave(octave_saisie(o));
    }
    Ok(note_v(h))
}

fn notes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mots: Vec<Value> = match a.first() {
        Some(Value::Str(s)) => s.split(|c: char| c.is_whitespace() || c == ',').filter(|m| !m.is_empty()).map(|m| Value::Str(m.to_string())).collect(),
        Some(Value::List(l)) => l.0.verrou().clone(),
        Some(Value::Musique(m)) => return Ok(liste(parcourir(m)?.into_iter().filter(|v| matches!(v, Value::Musique(_))).collect())),
        _ => return Err(err("notes : texte (« do mi sol ») ou liste attendu")),
    };
    let mut v = Vec::new();
    for m in &mots {
        v.push(note_v(en_note(m).ok_or_else(|| err(format!("notes : {} n'est pas une note", montrer(m))))?));
    }
    Ok(liste(v))
}

fn intervalle_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if a.len() >= 2 {
        let x = note_arg(a, 0, "intervalle")?;
        let y = note_arg(a, 1, "intervalle")?;
        let (x2, y2) = if x.octave.is_some() && y.octave.is_some() { (x, y) } else { (x.sans_octave(), y.sans_octave()) };
        return Ok(intervalle_v(Intervalle::entre(&x2, &y2)));
    }
    Ok(intervalle_v(intervalle_arg(a, 0, "intervalle")?))
}

fn accord_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if a.len() >= 2 {
        if let Some(Value::Str(t)) = a.get(1) {
            let f = note_arg(a, 0, "accord")?;
            let ty = accord::type_par_nom(t).ok_or_else(|| err(format!("accord : type « {t} » inconnu — types_accords() donne la liste")))?;
            return Ok(accord_v(Accord::depuis_type(f, ty)));
        }
        // accord("do", "mi", "sol") : notes en arguments.
        let notes: Option<Vec<Hauteur>> = a.iter().map(en_note).collect();
        if let Some(n) = notes {
            return accord_de_notes(&n).map(accord_v).ok_or_else(|| err("accord : notes attendues"));
        }
    }
    Ok(accord_v(accord_arg(a, 0, "accord")?))
}

fn gamme_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let (Some(t), Some(Value::Str(ty))) = (a.first(), a.get(1)) {
        let tonique = en_note(t).ok_or_else(|| err(format!("gamme : tonique {} illisible", montrer(t))))?;
        let k = gamme::type_par_nom(ty).ok_or_else(|| err(format!("gamme : type « {ty} » inconnu — gammes() donne la liste")))?;
        return Ok(gamme_v(Gamme::new(tonique.sans_octave(), k)));
    }
    Ok(gamme_v(gamme_arg(a, 0, "gamme")?))
}

fn frequence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let h = note_arg(a, 0, "frequence")?;
    Ok(Value::Float((h.placee().frequence() * 1000.0).round() / 1000.0))
}

fn midi(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(Value::Musique(m)) = a.first() {
        if let Valeur::Accord(x) = &**m {
            return Ok(liste(super::notation::disposer(x, hauteur::OCTAVE_DEFAUT).iter().map(|h| Value::Int(h.midi() as i64)).collect()));
        }
    }
    Ok(Value::Int(note_arg(a, 0, "midi")?.placee().midi() as i64))
}

fn note_de_frequence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = a.first().and_then(Value::to_number).filter(|f| *f > 0.0).ok_or_else(|| err("note_de_frequence : fréquence en Hz attendue"))?;
    Hauteur::depuis_frequence(f).map(note_v).ok_or_else(|| err("note_de_frequence : fréquence hors de l'audible"))
}

fn transposer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let i = intervalle_arg(a, 1, "transposer")?;
    match a.first() {
        Some(Value::Musique(m)) => transposer_valeur(m, &i).ok_or_else(|| err(format!("transposer : impossible sur {}", type_nom(m)))),
        Some(Value::Str(s)) => {
            if let Some(h) = hauteur::lire(s) {
                return Ok(note_v(i.appliquer(&h)));
            }
            if let Some(x) = accord::lire(s) {
                return Ok(accord_v(x.transposer(&i)));
            }
            let m = morceau_arg(a, 0, "transposer")?;
            Ok(morceau_v(m.transposer(&i)))
        }
        _ => Err(err("transposer : note, accord, gamme ou morceau attendu")),
    }
}

fn enharmonique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = note_arg(a, 0, "enharmonique")?;
    let y = note_arg(a, 1, "enharmonique")?;
    let (x, y) = if x.octave.is_some() && y.octave.is_some() { (x, y) } else { (x.sans_octave(), y.sans_octave()) };
    Ok(Value::Bool(if x.octave.is_some() { x.midi() == y.midi() } else { x.classe() == y.classe() }))
}

fn enharmonies(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let h = note_arg(a, 0, "enharmonies")?;
    let mut v = Vec::new();
    for l in 0..7u8 {
        for alt in -2i8..=2 {
            let mut c = Hauteur::new(l, alt, None);
            if c.classe() != h.classe() || (l == h.lettre && alt == h.alteration) {
                continue;
            }
            if let Some(o) = h.octave {
                // Même hauteur : l'octave peut changer (si# = do de l'octave d'au-dessus).
                let base = c.avec_octave(o);
                let d = (h.midi() - base.midi()) / 12;
                c = c.avec_octave(o + d);
            }
            v.push(note_v(c));
        }
    }
    Ok(liste(v))
}

fn renverser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = a.get(1).and_then(Value::to_int).unwrap_or(1);
    if let Some(i) = a.first().and_then(|x| if matches!(x, Value::Musique(m) if matches!(**m, Valeur::Intervalle(_))) { en_intervalle(x) } else { None }) {
        return Ok(intervalle_v(i.renverse()));
    }
    let x = accord_arg(a, 0, "renverser")?;
    Ok(accord_v(x.renverser(n as i32)))
}

fn tonalite_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Gamme> {
    match a.get(i) {
        Some(Value::Musique(m)) => match &**m {
            Valeur::Gamme(g) => Ok(g.clone()),
            Valeur::Morceau(x) => x.verrou().tonalite.clone().or_else(|| super::analyse::tonalite(&x.verrou())).ok_or_else(|| err(format!("{quoi} : tonalité inconnue"))),
            _ => gamme_arg(a, i, quoi),
        },
        _ => gamme_arg(a, i, quoi),
    }
}

fn chiffrage(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let ton = tonalite_arg(a, 1, "chiffrage")?;
    if let Some(Value::List(l)) = a.first() {
        let l = l.0.verrou().clone();
        let mut v = Vec::new();
        for x in &l {
            let acc = en_accord(x).ok_or_else(|| err(format!("chiffrage : {} n'est pas un accord", montrer(x))))?;
            v.push(Value::Str(harmonie::chiffrage(&acc, &ton)));
        }
        return Ok(liste(v));
    }
    let x = accord_arg(a, 0, "chiffrage")?;
    Ok(Value::Str(harmonie::chiffrage(&x, &ton)))
}

fn degre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = gamme_arg(a, 0, "degre")?;
    if let Some(Value::Str(r)) = a.get(1) {
        // degre(gamme, "V7") : l'accord de ce degré.
        return harmonie::accord_de_degre(r, &g).map(accord_v).ok_or_else(|| err(format!("degre : chiffrage « {r} » illisible (I, ii, V7, viiø7, V/V, bVII…)")));
    }
    let n = a.get(1).and_then(Value::to_int).filter(|n| *n != 0).ok_or_else(|| err("degre : numéro de degré attendu (1 = tonique)"))?;
    Ok(note_v(g.degre(n as i32)))
}

fn degre_dans(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let h = note_arg(a, 0, "degre_dans")?;
    let g = tonalite_arg(a, 1, "degre_dans")?;
    Ok(g.degre_de(&h).map(|d| Value::Int(d as i64)).unwrap_or(Value::Null))
}

fn accords_de(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = tonalite_arg(a, 0, "accords_de")?;
    let n = match a.get(1) {
        Some(Value::Str(s)) if s.starts_with("sept") => 4,
        Some(Value::Str(s)) if s.starts_with("neuv") => 5,
        Some(v) => v.to_int().unwrap_or(3).clamp(2, 7) as usize,
        None => 3,
    };
    Ok(liste(g.accords(n).into_iter().map(accord_v).collect()))
}

fn progression(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = texte_arg(a, 0, "progression")?;
    let ton = match a.get(1) {
        Some(_) => tonalite_arg(a, 1, "progression")?,
        None => gamme::lire("do majeur").expect("do majeur"),
    };
    harmonie::progression(&t, &ton).map(|v| liste(v.into_iter().map(accord_v).collect())).map_err(err)
}

fn progressions(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(dict(harmonie::PROGRESSIONS.split(", ").filter_map(|n| harmonie::progression_nommee(n).map(|p| (n, Value::Str(p.to_string())))).collect()))
}

fn armure(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = tonalite_arg(a, 0, "armure")?;
    Ok(notes_v(&g.armure()))
}

fn relative(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(gamme_v(tonalite_arg(a, 0, "relative")?.relative()))
}

fn homonyme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(gamme_v(tonalite_arg(a, 0, "homonyme")?.homonyme()))
}

fn mode_gamme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = tonalite_arg(a, 0, "mode_gamme")?;
    let k = a.get(1).and_then(Value::to_int).filter(|k| *k >= 1).ok_or_else(|| err("mode_gamme : degré de départ attendu (2 = dorien depuis une gamme majeure)"))?;
    Ok(gamme_v(g.mode(k as i32)))
}

fn consonance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let i = if a.len() >= 2 {
        let x = note_arg(a, 0, "consonance")?;
        let y = note_arg(a, 1, "consonance")?;
        Intervalle::entre(&x, &y)
    } else {
        intervalle_arg(a, 0, "consonance")?
    };
    Ok(Value::Str(i.consonance().to_string()))
}

fn identifier_accord(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let notes: Vec<Hauteur> = match a {
        [Value::List(l)] => l.0.verrou().iter().filter_map(en_note).collect(),
        [Value::Str(s)] => s.split_whitespace().filter_map(hauteur::lire).collect(),
        _ => a.iter().filter_map(en_note).collect(),
    };
    Ok(accord::identifier(&notes).map(accord_v).unwrap_or(Value::Null))
}

fn intervalles(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a.first() {
        Some(Value::Musique(m)) => match &**m {
            Valeur::Accord(x) => Ok(liste(x.intervalles.iter().map(|i| intervalle_v(*i)).collect())),
            Valeur::Gamme(g) => Ok(liste(g.intervalles.iter().map(|i| intervalle_v(*i)).collect())),
            Valeur::Morceau(x) => {
                // Intervalles mélodiques de la première piste.
                let x = x.verrou();
                let notes: Vec<Hauteur> = x.pistes.iter().find(|p| !p.percussion()).map(|p| p.evenements.iter().map(|e| e.note).collect()).unwrap_or_default();
                Ok(liste(notes.windows(2).map(|w| intervalle_v(Intervalle::entre(&w[0], &w[1]))).collect()))
            }
            autre => Err(err(format!("intervalles : impossible sur {}", type_nom(autre)))),
        },
        Some(Value::List(l)) => {
            let notes: Vec<Hauteur> = l.0.verrou().iter().filter_map(en_note).collect();
            Ok(liste(notes.windows(2).map(|w| intervalle_v(Intervalle::entre(&w[0], &w[1]))).collect()))
        }
        Some(Value::Str(s)) => {
            if let Some(x) = accord::lire(s) {
                return Ok(liste(x.intervalles.iter().map(|i| intervalle_v(*i)).collect()));
            }
            if let Some(g) = gamme::lire(s) {
                return Ok(liste(g.intervalles.iter().map(|i| intervalle_v(*i)).collect()));
            }
            let notes: Vec<Hauteur> = s.split_whitespace().filter_map(hauteur::lire).collect();
            Ok(liste(notes.windows(2).map(|w| intervalle_v(Intervalle::entre(&w[0], &w[1]))).collect()))
        }
        _ => Err(err("intervalles : accord, gamme, morceau ou liste de notes attendu")),
    }
}

fn diapason(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(x) = a.first() {
        let f = x.to_number().filter(|f| (300.0..=600.0).contains(f)).ok_or_else(|| err("diapason : fréquence du la en Hz (300 à 600 ; 440 par défaut, 415 baroque, 432…)"))?;
        reglages::regler_diapason(f);
    }
    Ok(nombre_v(reglages::diapason()))
}

fn temperament(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(x) = a.first() {
        let nom = x.to_display();
        let tonique = match a.get(1) {
            Some(t) => en_note(t).ok_or_else(|| err(format!("temperament : tonique {} illisible", montrer(t))))?.classe(),
            None => 0,
        };
        let t = reglages::temperament_nomme(&nom, tonique).ok_or_else(|| err(format!("temperament : « {nom} » inconnu — {}", reglages::TEMPERAMENTS)))?;
        reglages::regler_temperament(t);
    }
    Ok(Value::Str(reglages::temperament().nom.clone()))
}

fn notation_anglaise(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(x) = a.first() {
        let oui = match x {
            Value::Str(s) => matches!(crate::jeu::couleur::normaliser_nom(s).as_str(), "anglais" | "anglaise" | "english" | "en" | "oui" | "vrai"),
            v => v.is_truthy(),
        };
        reglages::regler_anglais(oui);
    }
    Ok(Value::Bool(reglages::anglais()))
}

fn gammes(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(gamme::catalogue().iter().map(|t| Value::Str(t.nom.to_string())).collect()))
}

fn types_accords(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(dict(accord::catalogue().iter().map(|t| (if t.suffixe.is_empty() { "(majeur)" } else { t.suffixe }, Value::Str(t.nom.to_string()))).collect()))
}

fn temperaments(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(reglages::TEMPERAMENTS.split(", ").map(|s| Value::Str(s.to_string())).collect()))
}

fn cycle_quintes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mineur = a.first().is_some_and(|x| matches!(x, Value::Str(s) if s.starts_with("min")));
    Ok(liste((-7..=7).map(|q| gamme_v(Gamme::new(gamme::tonique_de_quintes(q, mineur), gamme::type_par_nom(if mineur { "mineur" } else { "majeur" }).expect("type")))).collect()))
}

fn est_dans(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let h = note_arg(a, 0, "est_dans")?;
    let b = a.get(1).unwrap_or(&Value::Null);
    if let Some(g) = en_gamme(b).filter(|_| !matches!(b, Value::Musique(m) if matches!(**m, Valeur::Accord(_)))) {
        return Ok(Value::Bool(g.contient(&h)));
    }
    if let Some(x) = en_accord(b) {
        return Ok(Value::Bool(x.contient(&h)));
    }
    Err(err("est_dans : gamme ou accord attendu en second argument"))
}

/// Nom d'une valeur musicale (pour les messages).
pub fn _nom(x: &Arc<Valeur>) -> String {
    afficher(x)
}
