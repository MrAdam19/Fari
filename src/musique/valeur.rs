//! Valeurs musicales de Fari : note, intervalle, accord, gamme, morceau,
//! instrument, instrument en direct. Affichage, opérateurs, comparaisons,
//! attributs (`n.frequence`, `m.tempo = 90`), parcours (`por cadhuna`).

use std::fmt;
use std::sync::{Arc, Mutex};

use num_rational::{BigRational, Rational64};
use num_traits::{ToPrimitive, Zero};

use super::accord::{self, Accord};
use super::gamme::{self, Gamme};
use super::hauteur::{self, Hauteur};
use super::intervalle::{self, Intervalle};
use super::morceau::{self, Morceau, Temps};
use super::reglages;
use super::synthe::instrument::{self, Instrument};
use crate::ast::BinOp;
use crate::error::{FariError, FariResult};
use crate::value::{FariDict, FariList, Value, Verrou};

// Une valeur musicale vit toujours derrière un `Arc` (`Value::Musique`) :
// la taille du morceau n'est jamais copiée.
#[allow(clippy::large_enum_variant)]
pub enum Valeur {
    Note(Hauteur),
    Intervalle(Intervalle),
    Accord(Accord),
    Gamme(Gamme),
    /// Modifiable sur place (comme une liste) : `m.tempo = 90`, `m.ajouter(…)`.
    Morceau(Mutex<Morceau>),
    Instrument(Arc<Instrument>),
    Direct(Arc<super::direct::Direct>),
}

impl fmt::Debug for Valeur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", afficher(self))
    }
}

pub fn v(x: Valeur) -> Value {
    Value::Musique(Arc::new(x))
}

pub fn note_v(h: Hauteur) -> Value {
    v(Valeur::Note(h))
}

pub fn intervalle_v(i: Intervalle) -> Value {
    v(Valeur::Intervalle(i))
}

pub fn accord_v(a: Accord) -> Value {
    v(Valeur::Accord(a))
}

pub fn gamme_v(g: Gamme) -> Value {
    v(Valeur::Gamme(g))
}

pub fn morceau_v(m: Morceau) -> Value {
    v(Valeur::Morceau(Mutex::new(m)))
}

pub fn instrument_v(i: Arc<Instrument>) -> Value {
    v(Valeur::Instrument(i))
}

pub fn type_nom(x: &Valeur) -> &'static str {
    match x {
        Valeur::Note(_) => "note",
        Valeur::Intervalle(_) => "intervalle_musical",
        Valeur::Accord(_) => "accord",
        Valeur::Gamme(_) => "gamme",
        Valeur::Morceau(_) => "morceau",
        Valeur::Instrument(_) => "instrument",
        Valeur::Direct(_) => "instrument_direct",
    }
}

pub fn afficher(x: &Valeur) -> String {
    match x {
        Valeur::Note(h) => h.to_string(),
        Valeur::Intervalle(i) => i.nom(),
        Valeur::Accord(a) => a.to_string(),
        Valeur::Gamme(g) => g.to_string(),
        Valeur::Morceau(m) => m.verrou().resume(),
        Valeur::Instrument(i) => format!("instrument « {} »", i.nom),
        Valeur::Direct(d) => format!("instrument en direct « {} »", d.nom()),
    }
}

pub fn copie(x: &Valeur) -> Value {
    match x {
        Valeur::Morceau(m) => morceau_v(m.verrou().clone()),
        Valeur::Note(h) => note_v(*h),
        Valeur::Intervalle(i) => intervalle_v(*i),
        Valeur::Accord(a) => accord_v(a.clone()),
        Valeur::Gamme(g) => gamme_v(g.clone()),
        Valeur::Instrument(i) => instrument_v(i.clone()),
        Valeur::Direct(d) => v(Valeur::Direct(d.clone())),
    }
}

// ─── Conversions ─────────────────────────────────────────────────────────

pub fn err(m: impl Into<String>) -> FariError {
    FariError::new(m.into())
}

/// Note depuis une valeur : note, « do#3 », numéro MIDI (60), fréquence (440.0).
pub fn en_note(x: &Value) -> Option<Hauteur> {
    match x {
        Value::Musique(m) => match &**m {
            Valeur::Note(h) => Some(*h),
            _ => None,
        },
        Value::Str(s) => hauteur::lire(s.trim()),
        Value::Int(n) if (0..=127).contains(n) => Some(Hauteur::depuis_midi_usuel(*n as i32)),
        Value::Float(f) if *f > 0.0 => Hauteur::depuis_frequence(*f),
        _ => None,
    }
}

pub fn note_arg(args: &[Value], i: usize, quoi: &str) -> FariResult<Hauteur> {
    let a = args.get(i).unwrap_or(&Value::Null);
    en_note(a).ok_or_else(|| err(format!("{quoi} : note attendue (« do3 », « sol#4 », « C4 », numéro MIDI 60 ou fréquence 440.0), reçu {}", montrer(a))))
}

pub fn montrer(a: &Value) -> String {
    match a {
        Value::Null => "rien".into(),
        Value::Str(s) => format!("« {s} »"),
        autre => format!("{} ({})", autre.to_display(), autre.type_name()),
    }
}

/// Intervalle : intervalle, « 3M », « quinte juste », nombre de demi-tons.
pub fn en_intervalle(x: &Value) -> Option<Intervalle> {
    match x {
        Value::Musique(m) => match &**m {
            Valeur::Intervalle(i) => Some(*i),
            _ => None,
        },
        Value::Str(s) => intervalle::lire(s.trim()),
        Value::Int(n) if n.abs() <= 240 => Some(Intervalle::depuis_demi_tons(*n as i32)),
        _ => None,
    }
}

pub fn intervalle_arg(args: &[Value], i: usize, quoi: &str) -> FariResult<Intervalle> {
    let a = args.get(i).unwrap_or(&Value::Null);
    en_intervalle(a).ok_or_else(|| err(format!("{quoi} : intervalle attendu (« 3M », « quinte juste », « -2m » ou un nombre de demi-tons), reçu {}", montrer(a))))
}

/// Accord : accord, « Sol7 », liste de notes (reconnue si possible).
pub fn en_accord(x: &Value) -> Option<Accord> {
    match x {
        Value::Musique(m) => match &**m {
            Valeur::Accord(a) => Some(a.clone()),
            _ => None,
        },
        Value::Str(s) => accord::lire(s.trim()),
        Value::List(l) => {
            let notes: Option<Vec<Hauteur>> = l.0.verrou().iter().map(en_note).collect();
            accord_de_notes(&notes?)
        }
        _ => None,
    }
}

/// Accord formé de notes : reconnu, sinon construit sur la plus grave.
pub fn accord_de_notes(notes: &[Hauteur]) -> Option<Accord> {
    if notes.is_empty() {
        return None;
    }
    if let Some(a) = accord::identifier(notes) {
        return Some(a);
    }
    let base = notes.iter().min_by(|a, b| a.midi_reel().total_cmp(&b.midi_reel()))?;
    let ints: Vec<Intervalle> = notes.iter().map(|n| Intervalle::entre(&base.placee(), &n.placee())).collect();
    Some(Accord::depuis_intervalles(*base, ints))
}

pub fn accord_arg(args: &[Value], i: usize, quoi: &str) -> FariResult<Accord> {
    let a = args.get(i).unwrap_or(&Value::Null);
    en_accord(a).ok_or_else(|| err(format!("{quoi} : accord attendu (« Do », « Lam7 », « Sol7/Si », « F#m7b5 » ou une liste de notes), reçu {}", montrer(a))))
}

pub fn en_gamme(x: &Value) -> Option<Gamme> {
    match x {
        Value::Musique(m) => match &**m {
            Valeur::Gamme(g) => Some(g.clone()),
            _ => None,
        },
        Value::Str(s) => gamme::lire(&s.replace('_', " ")),
        _ => None,
    }
}

pub fn gamme_arg(args: &[Value], i: usize, quoi: &str) -> FariResult<Gamme> {
    let a = args.get(i).unwrap_or(&Value::Null);
    en_gamme(a).ok_or_else(|| err(format!("{quoi} : gamme attendue (« ré mineur », « Sol », « la mineur harmonique », « D dorian »), reçu {}", montrer(a))))
}

pub fn en_instrument(x: &Value) -> Option<Arc<Instrument>> {
    match x {
        Value::Musique(m) => match &**m {
            Valeur::Instrument(i) => Some(i.clone()),
            Valeur::Direct(d) => Some(d.instrument()),
            _ => None,
        },
        Value::Str(s) => instrument::par_nom(s),
        Value::Int(n) if (0..128).contains(n) => Some(instrument::gm(*n as u8)),
        _ => None,
    }
}

pub fn instrument_arg(x: &Value, quoi: &str) -> FariResult<Arc<Instrument>> {
    en_instrument(x).ok_or_else(|| {
        let mut e = err(format!("{quoi} : instrument inconnu {} — instruments() donne la liste (piano, violon, guitare, flute, batterie…)", montrer(x)));
        if let Value::Str(s) = x {
            if let Some(h) = crate::error::suggest(s, instrument::noms()) {
                e = e.with_hint(h);
            }
        }
        e
    })
}

/// Le morceau partagé d'une valeur (pour le modifier sur place).
pub fn morceau_ref(x: &Value) -> Option<Arc<Valeur>> {
    match x {
        Value::Musique(m) if matches!(**m, Valeur::Morceau(_)) => Some(m.clone()),
        _ => None,
    }
}

pub fn avec_morceau<R>(x: &Arc<Valeur>, f: impl FnOnce(&mut Morceau) -> R) -> R {
    match &**x {
        Valeur::Morceau(m) => f(&mut m.verrou()),
        _ => unreachable!("avec_morceau sur autre chose qu'un morceau"),
    }
}

/// Copie d'un morceau depuis n'importe quelle valeur musicale ou un texte en notation.
pub fn en_morceau(x: &Value) -> Result<Option<Morceau>, String> {
    Ok(Some(match x {
        Value::Musique(m) => match &**m {
            Valeur::Morceau(m) => m.verrou().clone(),
            Valeur::Note(h) => morceau_de_notes(&[vec![*h]], morceau::t_entier(1)),
            Valeur::Accord(a) => morceau_de_notes(&[super::notation::disposer(a, hauteur::OCTAVE_DEFAUT)], morceau::t_entier(2)),
            Valeur::Gamme(g) => {
                let mut n: Vec<Vec<Hauteur>> = gamme::defaut_octave(g).notes_placees(1).into_iter().map(|h| vec![h]).collect();
                if g.intervalles.len() >= 5 {
                    n.push(vec![super::intervalle::Intervalle::OCTAVE.appliquer(&gamme::defaut_octave(g).tonique)]);
                }
                morceau_de_notes(&n, morceau::t(1, 2))
            }
            Valeur::Intervalle(i) => {
                let base = Hauteur::new(0, 0, Some(hauteur::OCTAVE_DEFAUT));
                let haut = i.appliquer(&base);
                let mut m = morceau_de_notes(&[vec![base], vec![haut]], morceau::t_entier(1));
                let p = &mut m.pistes[0];
                p.evenements.extend([morceau::Evenement::new(morceau::t_entier(2), morceau::t_entier(2), base, 0.7), morceau::Evenement::new(morceau::t_entier(2), morceau::t_entier(2), haut, 0.7)]);
                m
            }
            _ => return Ok(None),
        },
        Value::Str(s) => {
            let p = super::notation::lire(s, &super::notation::Options::default())?;
            let instr = match &p.instrument {
                Some(n) => instrument::par_nom(n).ok_or_else(|| format!("instrument « {n} » inconnu"))?,
                None => instrument::defaut(),
            };
            let mut m = Morceau::default();
            let mut piste = morceau::Piste::new(&instr.nom, instr.clone());
            piste.evenements = p.evenements.clone();
            piste.accords = p.accords.clone();
            m.pistes.push(piste);
            p.regler_morceau(&mut m);
            m
        }
        Value::List(l) => {
            // Liste de notes ou d'accords : une noire chacun.
            let mut groupes = Vec::new();
            for x in l.0.verrou().iter() {
                if let Some(h) = en_note(x) {
                    groupes.push(vec![h.placee()]);
                } else if let Some(a) = en_accord(x) {
                    groupes.push(super::notation::disposer(&a, hauteur::OCTAVE_DEFAUT));
                } else {
                    return Ok(None);
                }
            }
            morceau_de_notes(&groupes, morceau::t_entier(1))
        }
        _ => return Ok(None),
    }))
}

pub fn morceau_arg(args: &[Value], i: usize, quoi: &str) -> FariResult<Morceau> {
    let a = args.get(i).unwrap_or(&Value::Null);
    match en_morceau(a) {
        Ok(Some(m)) => Ok(m),
        Ok(None) => Err(err(format!("{quoi} : morceau attendu (morceau(\"do ré mi\"), une note, un accord, une gamme ou un texte en notation), reçu {}", montrer(a)))),
        Err(e) => Err(err(format!("{quoi} : {e}"))),
    }
}

pub fn morceau_de_notes(groupes: &[Vec<Hauteur>], duree: Temps) -> Morceau {
    let instr = instrument::defaut();
    let mut m = Morceau::default();
    let mut p = morceau::Piste::new(&instr.nom.clone(), instr);
    let mut pos = Temps::zero();
    for g in groupes {
        for h in g {
            p.evenements.push(morceau::Evenement::new(pos, duree, h.placee(), 0.7));
        }
        pos += duree;
    }
    m.pistes.push(p);
    m
}

/// Temps musical (en noires) → valeur exacte : entier ou fraction.
pub fn temps_v(t: Temps) -> Value {
    if t.is_integer() {
        Value::Int(t.to_integer())
    } else {
        crate::maths::nombre::rationnel(BigRational::new((*t.numer()).into(), (*t.denom()).into()))
    }
}

/// Valeur → temps exact : entier, réel, fraction, « 1/2 », « n. ».
pub fn en_temps(x: &Value) -> Option<Temps> {
    match x {
        Value::Int(n) => Some(Rational64::from_integer(*n)),
        Value::Float(f) if f.is_finite() => Some(morceau::depuis_reel(*f)),
        Value::Fraction(q) => Some(Rational64::new(q.numer().to_i64()?, q.denom().to_i64()?)),
        Value::Str(s) => super::notation::lire_duree(s.trim()).filter(|(_, r)| r.is_empty()).map(|(d, _)| d),
        _ => None,
    }
}

// ─── Opérateurs ──────────────────────────────────────────────────────────

fn m_de(x: &Value) -> Option<&Valeur> {
    match x {
        Value::Musique(m) => Some(m),
        _ => None,
    }
}

/// Transposition d'une valeur musicale par un intervalle.
pub fn transposer_valeur(x: &Valeur, i: &Intervalle) -> Option<Value> {
    Some(match x {
        Valeur::Note(h) => note_v(i.appliquer(h)),
        Valeur::Accord(a) => accord_v(a.transposer(i)),
        Valeur::Gamme(g) => gamme_v(g.transposer(i)),
        Valeur::Morceau(m) => morceau_v(m.verrou().transposer(i)),
        _ => return None,
    })
}

pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    let (ma, mb) = (m_de(a), m_de(b));
    if ma.is_none() && mb.is_none() {
        return None;
    }
    let r: FariResult<Value> = match (op, ma, mb) {
        // note − note : l'intervalle qui va de la seconde à la première.
        (BinOp::Sub, Some(Valeur::Note(x)), Some(Valeur::Note(y))) => Ok(intervalle_v(Intervalle::entre(y, x))),
        (BinOp::Add | BinOp::Sub, Some(Valeur::Intervalle(x)), Some(Valeur::Intervalle(y))) => {
            Ok(intervalle_v(if *op == BinOp::Add { x.plus(y) } else { x.plus(&y.oppose()) }))
        }
        (BinOp::Mul, Some(Valeur::Intervalle(x)), None) | (BinOp::Mul, None, Some(Valeur::Intervalle(x))) => {
            let n = if ma.is_some() { b } else { a };
            match n {
                Value::Int(k) if k.abs() <= 64 => Ok(intervalle_v(x.fois(*k as i32))),
                _ => return None,
            }
        }
        (BinOp::Add, Some(Valeur::Morceau(x)), Some(Valeur::Morceau(y))) => {
            let r = if std::ptr::eq(x, y) {
                let m = x.verrou().clone();
                m.enchainer(&m)
            } else {
                let (x, y) = (x.verrou().clone(), y.verrou().clone());
                x.enchainer(&y)
            };
            Ok(morceau_v(r))
        }
        (BinOp::Mul, Some(Valeur::Morceau(x)), None) | (BinOp::Mul, None, Some(Valeur::Morceau(x))) => {
            let n = if ma.is_some() { b } else { a };
            match n {
                Value::Int(k) if (0..=10_000).contains(k) => Ok(morceau_v(x.verrou().repeter(*k as usize))),
                _ => return None,
            }
        }
        // Transpositions : x + intervalle, intervalle + x, x − intervalle.
        (BinOp::Add, Some(x), _) if !matches!(x, Valeur::Intervalle(_)) => {
            let i = en_intervalle(b)?;
            Ok(transposer_valeur(x, &i)?)
        }
        (BinOp::Add, _, Some(x)) if !matches!(x, Valeur::Intervalle(_)) => {
            let i = en_intervalle(a)?;
            Ok(transposer_valeur(x, &i)?)
        }
        (BinOp::Sub, Some(x), _) if !matches!(x, Valeur::Intervalle(_)) => {
            if let (Valeur::Note(h), Some(autre)) = (x, en_note_stricte(b)) {
                return Some(Ok(intervalle_v(Intervalle::entre(&autre, h))));
            }
            let i = en_intervalle(b)?;
            Ok(transposer_valeur(x, &i.oppose())?)
        }
        _ => return None,
    };
    Some(r)
}

/// Note écrite (pas un nombre : `do − 3` est une transposition).
fn en_note_stricte(x: &Value) -> Option<Hauteur> {
    match x {
        Value::Int(_) | Value::Float(_) => None,
        autre => en_note(autre),
    }
}

pub fn oppose(x: &Valeur) -> Option<FariResult<Value>> {
    match x {
        Valeur::Intervalle(i) => Some(Ok(intervalle_v(i.oppose()))),
        _ => None,
    }
}

fn meme_note(a: &Hauteur, b: &Hauteur) -> bool {
    let octaves = match (a.octave, b.octave) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    };
    a.lettre == b.lettre && a.alteration == b.alteration && octaves && (a.cents - b.cents).abs() < 1e-9
}

pub fn egal(a: &Value, b: &Value) -> Option<bool> {
    let (ma, mb) = (m_de(a), m_de(b));
    Some(match (ma?, b) {
        (Valeur::Note(x), _) => meme_note(x, &en_note_stricte(b)?),
        (Valeur::Intervalle(x), _) => en_intervalle(b).is_some_and(|y| y == *x),
        (Valeur::Accord(x), _) => en_accord(b).is_some_and(|y| x.notes().iter().map(|h| (h.lettre, h.alteration)).eq(y.notes().iter().map(|h| (h.lettre, h.alteration))) && x.basse.map(|h| h.classe()) == y.basse.map(|h| h.classe())),
        (Valeur::Gamme(x), _) => en_gamme(b).is_some_and(|y| y.tonique.lettre == x.tonique.lettre && y.tonique.alteration == x.tonique.alteration && y.intervalles == x.intervalles),
        (Valeur::Morceau(x), _) => match mb {
            Some(Valeur::Morceau(y)) => std::ptr::eq(x, y),
            _ => false,
        },
        (Valeur::Instrument(x), _) => en_instrument(b).is_some_and(|y| y.nom == x.nom),
        (Valeur::Direct(x), _) => match mb {
            Some(Valeur::Direct(y)) => Arc::ptr_eq(x, y),
            _ => false,
        },
    })
}

pub fn inferieur(a: &Value, b: &Value) -> Option<FariResult<bool>> {
    let (ma, mb) = (m_de(a), m_de(b));
    if ma.is_none() && mb.is_none() {
        return None;
    }
    let notes = |x: &Value| en_note_stricte(x).or_else(|| if let Value::Int(n) = x { en_note(&Value::Int(*n)) } else { None });
    if matches!(ma, Some(Valeur::Note(_))) || matches!(mb, Some(Valeur::Note(_))) {
        return Some(match (notes(a), notes(b)) {
            (Some(x), Some(y)) => Ok(x.placee().midi_reel() < y.placee().midi_reel()),
            _ => Err(err(format!("comparaison '<' impossible entre {} et {}", a.type_name(), b.type_name()))),
        });
    }
    if matches!(ma, Some(Valeur::Intervalle(_))) || matches!(mb, Some(Valeur::Intervalle(_))) {
        return Some(match (en_intervalle(a), en_intervalle(b)) {
            (Some(x), Some(y)) => Ok((x.demi_tons, x.degres) < (y.demi_tons, y.degres)),
            _ => Err(err(format!("comparaison '<' impossible entre {} et {}", a.type_name(), b.type_name()))),
        });
    }
    Some(Err(err(format!("comparaison '<' impossible entre {} et {}", a.type_name(), b.type_name()))))
}

// ─── Attributs, index, parcours ──────────────────────────────────────────

pub fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(Arc::new(Mutex::new(v))))
}

pub fn dict(paires: Vec<(&str, Value)>) -> Value {
    Value::Dict(FariDict(Arc::new(Mutex::new(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))))
}

fn texte(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

/// Octave affichée : française (do3 = do central) ou anglaise (C4).
pub fn octave_affichee(h: &Hauteur) -> Value {
    match h.octave {
        Some(o) => Value::Int(if reglages::anglais() { o } else { o - 1 } as i64),
        None => Value::Null,
    }
}

pub fn notes_v(v: &[Hauteur]) -> Value {
    liste(v.iter().map(|h| note_v(*h)).collect())
}

pub fn evenement_v(m: &Morceau, piste: usize, e: &morceau::Evenement) -> Value {
    let p = &m.pistes[piste];
    let mut d = vec![
        ("note", if p.percussion() { texte(morceau::nom_long_percussion(e.note.midi())) } else { note_v(e.note) }),
        ("debut", temps_v(e.debut)),
        ("duree", temps_v(e.duree)),
        ("force", Value::Float((e.force as f64 * 1000.0).round() / 1000.0)),
        ("piste", texte(p.nom.clone())),
        ("secondes", Value::Float((m.secondes(e.debut) * 1000.0).round() / 1000.0)),
    ];
    if let Some(n) = &e.nuance {
        d.push(("nuance", texte(n.clone())));
    }
    if let Some(s) = &e.parole {
        d.push(("parole", texte(s.clone())));
    }
    dict(d)
}

pub fn attribut(x: &Valeur, nom: &str) -> FariResult<Value> {
    let anglais = reglages::anglais();
    let introuvable = || {
        let noms: &[&str] = match x {
            Valeur::Note(_) => &["nom", "lettre", "alteration", "octave", "midi", "frequence", "classe", "cents"],
            Valeur::Intervalle(_) => &["nom", "abrege", "demi_tons", "numero", "qualite", "consonance", "simple", "renverse", "descendant"],
            Valeur::Accord(_) => &["notes", "fondamentale", "basse", "symbole", "nom", "type", "intervalles", "renversement"],
            Valeur::Gamme(_) => &["notes", "tonique", "nom", "type", "armure", "relative", "intervalles", "degres"],
            Valeur::Morceau(_) => &["titre", "compositeur", "tempo", "mesure", "tonalite", "duree", "longueur", "mesures", "pistes", "nb_notes", "ambitus", "notes", "anacrouse", "instruments", "effets", "notation", "accords"],
            Valeur::Instrument(_) => &["nom", "programme", "modele", "percussion"],
            Valeur::Direct(_) => &["nom", "instrument", "notes"],
        };
        let mut e = err(format!("{} n'a pas d'attribut « {nom} » — attributs : {}", type_nom(x), noms.join(", ")));
        if let Some(h) = crate::error::suggest(nom, noms.iter().copied()) {
            e = e.with_hint(h);
        }
        e
    };
    Ok(match x {
        Valeur::Note(h) => match nom {
            "nom" => texte(h.to_string()),
            "lettre" => texte(h.nom_lettre(anglais)),
            "alteration" => Value::Int(h.alteration as i64),
            "octave" => octave_affichee(h),
            "midi" => Value::Int(h.placee().midi() as i64),
            "frequence" | "freq" => Value::Float((h.placee().frequence() * 1000.0).round() / 1000.0),
            "classe" => Value::Int(h.classe() as i64),
            "cents" => Value::Float(h.cents),
            _ => return Err(introuvable()),
        },
        Valeur::Intervalle(i) => match nom {
            "nom" => texte(i.nom()),
            "abrege" => texte(if anglais { i.abrege_anglais() } else { i.abrege() }),
            "demi_tons" => Value::Int(i.demi_tons as i64),
            "numero" | "degres" => Value::Int(i.numero() as i64),
            "qualite" => texte(i.nom().split(' ').nth(1).unwrap_or("").to_string()),
            "consonance" => texte(i.consonance()),
            "simple" => intervalle_v(i.simple()),
            "renverse" | "renversement" => intervalle_v(i.renverse()),
            "descendant" => Value::Bool(i.demi_tons < 0 || i.degres < 0),
            _ => return Err(introuvable()),
        },
        Valeur::Accord(a) => match nom {
            "notes" => notes_v(&a.notes()),
            "fondamentale" | "racine" => note_v(a.fondamentale),
            "basse" => note_v(a.basse.unwrap_or(a.fondamentale)),
            "symbole" => texte(a.symbole(anglais)),
            "nom" => texte(a.nom()),
            "type" | "suffixe" => texte(a.type_accord().map(|t| t.nom.to_string()).unwrap_or_else(|| a.suffixe.clone())),
            "intervalles" => liste(a.intervalles.iter().map(|i| intervalle_v(*i)).collect()),
            "renversement" => Value::Int(match a.basse {
                Some(b) => a.notes().iter().position(|n| n.classe() == b.classe()).map(|k| k as i64).unwrap_or(-1),
                None => 0,
            }),
            _ => return Err(introuvable()),
        },
        Valeur::Gamme(g) => match nom {
            "notes" => notes_v(&g.notes()),
            "tonique" => note_v(g.tonique),
            "nom" => texte(g.nom()),
            "type" | "mode" => texte(g.nom_type.clone()),
            "armure" => notes_v(&g.armure()),
            "relative" => gamme_v(g.relative()),
            "intervalles" => liste(g.intervalles.iter().map(|i| intervalle_v(*i)).collect()),
            "degres" => Value::Int(g.intervalles.len() as i64),
            _ => return Err(introuvable()),
        },
        Valeur::Morceau(m) => {
            let m = m.verrou();
            match nom {
                "titre" => m.titre.clone().map(texte).unwrap_or(Value::Null),
                "compositeur" | "auteur" => m.compositeur.clone().map(texte).unwrap_or(Value::Null),
                "tempo" => if m.tempo.fract() == 0.0 { Value::Int(m.tempo as i64) } else { Value::Float(m.tempo) },
                "mesure" => texte(format!("{}/{}", m.mesure.0, m.mesure.1)),
                "tonalite" => m.tonalite.clone().map(gamme_v).unwrap_or(Value::Null),
                "duree" | "secondes" => Value::Float((m.duree_secondes() * 1000.0).round() / 1000.0),
                "longueur" | "temps" => temps_v(m.fin()),
                "mesures" | "nb_mesures" => Value::Int(m.nb_mesures() as i64),
                "pistes" => liste(m.pistes.iter().map(|p| texte(p.nom.clone())).collect()),
                "instruments" => liste(m.pistes.iter().map(|p| instrument_v(p.instrument.clone())).collect()),
                "nb_notes" => Value::Int(m.nb_notes() as i64),
                "ambitus" => match m.ambitus() {
                    Some((a, b)) => liste(vec![note_v(a), note_v(b)]),
                    None => Value::Null,
                },
                "notes" | "evenements" => liste(m.evenements().into_iter().map(|(i, e)| evenement_v(&m, i, e)).collect()),
                "anacrouse" | "levee" => temps_v(m.anacrouse),
                "effets" => liste(m.effets.iter().map(|e| texte(e.texte())).collect()),
                "notation" | "texte" => texte(super::notation::ecrire(&m)),
                "accords" => liste(m.pistes.iter().flat_map(|p| p.accords.iter()).map(|(_, a)| accord_v(a.clone())).collect()),
                _ => return Err(introuvable()),
            }
        }
        Valeur::Instrument(i) => match nom {
            "nom" => texte(i.nom.clone()),
            "programme" => Value::Int(i.programme as i64),
            "modele" | "synthese" => texte(i.modele_nom()),
            "percussion" => Value::Bool(i.percussion),
            _ => return Err(introuvable()),
        },
        Valeur::Direct(d) => match nom {
            "nom" => texte(d.nom()),
            "instrument" => instrument_v(d.instrument()),
            "notes" | "enfoncees" => notes_v(&d.enfoncees()),
            _ => return Err(introuvable()),
        },
    })
}

pub fn regler_attribut(x: &Valeur, nom: &str, val: Value) -> FariResult<()> {
    let Valeur::Morceau(m) = x else {
        return Err(err(format!("{} : attributs en lecture seule (« {nom} »)", type_nom(x))));
    };
    let mut m = m.verrou();
    match nom {
        "titre" => m.titre = (!matches!(val, Value::Null)).then(|| val.to_display()),
        "compositeur" | "auteur" => m.compositeur = (!matches!(val, Value::Null)).then(|| val.to_display()),
        "tempo" => {
            let t = val.to_number().filter(|t| (1.0..=2000.0).contains(t)).ok_or_else(|| err("tempo : nombre de noires par minute (1 à 2000) attendu"))?;
            m.tempo = t;
        }
        "mesure" => {
            let s = val.to_display();
            m.mesure = super::notation::lire_mesure(&s).ok_or_else(|| err(format!("mesure « {s} » illisible (ex. \"3/4\")")))?;
        }
        "tonalite" => {
            m.tonalite = match &val {
                Value::Null => None,
                v => Some(en_gamme(v).ok_or_else(|| err(format!("tonalité {} illisible (ex. \"ré mineur\")", montrer(v))))?),
            }
        }
        "anacrouse" | "levee" => m.anacrouse = en_temps(&val).ok_or_else(|| err("anacrouse : durée en noires attendue"))?,
        _ => return Err(err(format!("morceau : on ne peut pas régler « {nom} » (titre, compositeur, tempo, mesure, tonalite, anacrouse)"))),
    }
    Ok(())
}

pub fn parcourir(x: &Valeur) -> FariResult<Vec<Value>> {
    Ok(match x {
        Valeur::Accord(a) => a.notes().into_iter().map(note_v).collect(),
        Valeur::Gamme(g) => g.notes().into_iter().map(note_v).collect(),
        Valeur::Morceau(m) => {
            let m = m.verrou();
            m.evenements().into_iter().map(|(i, e)| evenement_v(&m, i, e)).collect()
        }
        _ => return Err(err(format!("{} : on ne peut pas le parcourir", type_nom(x)))),
    })
}

pub fn indexer(x: &Valeur, idx: &Value) -> FariResult<Value> {
    let rang = |n: usize| -> FariResult<usize> {
        let i = idx.to_int().ok_or_else(|| err("index entier attendu"))?;
        let r = if i < 0 { n as i64 + i } else { i - 1 };
        if (0..n as i64).contains(&r) { Ok(r as usize) } else { Err(err(format!("index {i} hors bornes (1 à {n})"))) }
    };
    match x {
        Valeur::Accord(a) => {
            let n = a.notes();
            Ok(note_v(n[rang(n.len())?]))
        }
        Valeur::Gamme(g) => {
            // Degrés au-delà de l'octave : g[8] = la tonique une octave plus haut.
            let k = idx.to_int().ok_or_else(|| err("degré entier attendu"))?;
            if k == 0 {
                return Err(err("les degrés commencent à 1"));
            }
            Ok(note_v(g.degre(k as i32)))
        }
        Valeur::Morceau(m) => {
            let m = m.verrou();
            let i = match idx {
                Value::Str(nom) => m.pistes.iter().position(|p| crate::jeu::couleur::normaliser_nom(&p.nom) == crate::jeu::couleur::normaliser_nom(nom)).ok_or_else(|| {
                    err(format!("pas de piste « {nom} » (pistes : {})", m.pistes.iter().map(|p| p.nom.clone()).collect::<Vec<_>>().join(", ")))
                })?,
                _ => rang(m.pistes.len())?,
            };
            let mut copie = m.clone();
            copie.pistes = vec![m.pistes[i].clone()];
            Ok(morceau_v(copie))
        }
        _ => Err(err(format!("{} n'est pas indexable", type_nom(x)))),
    }
}

/// `x in accord`, `x in gamme`, `x in morceau` (une note jouée).
pub fn contient(x: &Valeur, el: &Value) -> FariResult<bool> {
    let note = || en_note(el).ok_or_else(|| err(format!("« in » : note attendue, reçu {}", montrer(el))));
    Ok(match x {
        Valeur::Accord(a) => a.contient(&note()?),
        Valeur::Gamme(g) => g.contient(&note()?),
        Valeur::Morceau(m) => {
            let h = note()?;
            let m = m.verrou();
            m.pistes.iter().flat_map(|p| p.evenements.iter()).any(|e| if h.octave.is_some() { e.note.midi() == h.midi() } else { e.note.classe() == h.classe() })
        }
        Valeur::Direct(d) => {
            let h = note()?;
            d.enfoncees().iter().any(|e| e.midi() == h.placee().midi())
        }
        _ => return Err(err(format!("« in » : {} n'est pas une collection", type_nom(x)))),
    })
}
