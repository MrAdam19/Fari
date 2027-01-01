//! Fonctions Fari de composition : morceaux, pistes, batterie, grilles
//! d'accords et accompagnements, transformations, harmonisation,
//! improvisation, instruments et effets.

use std::sync::Arc;

use indexmap::IndexMap;
use num_traits::Zero;

use super::accord::Accord;
use super::analyse;
use super::api::{nombre_v, octave_saisie, opt, opt_bool, opt_nombre, option_connue, option_inconnue, options, texte_arg, verifier_options, Noms, INSTRUMENT};
use super::gamme::{self, Gamme};
use super::hauteur::{self, Hauteur};
use super::intervalle::Intervalle;
use super::morceau::{self, t, t_entier, Evenement, Morceau, Piste, Temps};
use super::notation::{self, Options};
use super::synthe::dsp::{onde_par_nom, type_filtre, Adsr};
use super::synthe::effets::{self, Reglage};
use super::synthe::instrument::{self, FiltreP, Instrument, Modele, Osc, Patch};
use super::valeur::*;
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::{Value, Verrou};

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["morceau", "musique"], morceau_f, Quand::Toujours),
    (&["melodie", "piste"], melodie, Quand::Toujours),
    (&["batterie", "percussions_morceau"], batterie, Quand::Toujours),
    (&["rythme", "motif_rythmique"], rythme, Quand::Toujours),
    (&["accords", "grille", "accompagnement"], accords, Quand::Toujours),
    (&["styles_accompagnement"], styles_accompagnement, Quand::Toujours),
    (&["styles_batterie"], styles_batterie, Quand::Toujours),
    (&["superposer", "ensemble_morceaux"], superposer, Quand::Toujours),
    (&["enchainer", "a_la_suite"], enchainer, Quand::Toujours),
    (&["repeter"], repeter, Quand::Si(super::api::premier_musical)),
    (&["retrograde", "a_rebours"], retrograde, Quand::Toujours),
    (&["miroir", "renversement_melodique"], miroir, Quand::Si(super::api::premier_musical_ou_texte)),
    (&["etirer", "augmentation", "diminution"], etirer, Quand::Si(super::api::premier_musical_ou_texte)),
    (&["extraire", "mesures_de"], extraire, Quand::Toujours),
    (&["quantifier", "quantification"], quantifier, Quand::Toujours),
    (&["decaler", "retarder"], decaler, Quand::Toujours),
    (&["ajouter_piste"], ajouter_piste, Quand::Toujours),
    (&["ajouter_note", "ajouter_notes"], ajouter_note, Quand::Toujours),
    (&["regler_piste", "piste_regler"], regler_piste, Quand::Toujours),
    (&["retirer_piste", "supprimer_piste"], retirer_piste, Quand::Toujours),
    (&["effet", "ajouter_effet"], effet, Quand::Toujours),
    (&["instrument"], instrument_f, Quand::Toujours),
    (&["instruments"], instruments, Quand::Toujours),
    (&["percussions"], percussions, Quand::Toujours),
    (&["effets_audio", "liste_effets"], effets_audio, Quand::Toujours),
    (&["tempo"], tempo, Quand::Toujours),
    (&["mesure"], mesure, Quand::Toujours),
    (&["paroles"], paroles, Quand::Toujours),
    (&["arpeger", "arpege"], arpeger, Quand::Toujours),
    (&["harmoniser"], harmoniser, Quand::Toujours),
    (&["improviser", "generer_melodie"], improviser, Quand::Toujours),
    (&["swing"], swing, Quand::Toujours),
    (&["humaniser"], humaniser, Quand::Toujours),
    (&["canon"], canon, Quand::Toujours),
    (&["ambitus"], ambitus, Quand::Toujours),
    (&["tonalite", "tonalite_de"], tonalite, Quand::Toujours),
    (&["analyser_morceau", "analyse_musicale"], analyser_morceau, Quand::Toujours),
    (&["notation", "texte_musical"], notation_f, Quand::Toujours),
    (&["nuance"], nuance, Quand::Toujours),
];

// ─── Lecture des textes ──────────────────────────────────────────────────

/// Options d'un texte en notation, lues par `lire_texte`.
pub(crate) const TEXTE: Noms = &[&["instrument", "son"], &["octave"], &["mesure"], &["force", "nuance"]];
/// Options d'une piste, lues par `regler_pistes`.
const PISTE: Noms = &[&["volume"], &["pan", "panoramique"], &["muette", "muet"], &["clef", "cle"], &["effets", "effet"]];
/// Options du morceau entier, lues par `regler_morceau`.
const MORCEAU: Noms = &[&["tempo", "bpm"], &["mesure"], &["tonalite", "ton"], &["titre"], &["compositeur", "auteur"], &["effets_general", "effets_maitre", "master"]];
/// Le texte d'une piste décrite par un dict.
const TEXTE_PISTE: &[&str] = &["texte", "notes", "musique", "partition"];

/// Morceau d'une piste depuis un texte en notation, avec options
/// (instrument, octave, tempo…).
pub(crate) fn lire_texte(texte: &str, o: &IndexMap<String, Value>, nom_piste: Option<&str>) -> FariResult<Morceau> {
    let mut instr = match opt(o, &["instrument", "son"]) {
        Some(v) => Some(instrument_arg(v, "instrument")?),
        None => None,
    };
    let mut opts = Options::default();
    if let Some(oct) = opt(o, &["octave"]).and_then(Value::to_int) {
        opts.octave = octave_saisie(oct);
    }
    if let Some(m) = opt(o, &["mesure"]) {
        opts.mesure = notation::lire_mesure(&m.to_display()).ok_or_else(|| err(format!("mesure {} illisible", montrer(m))))?;
    }
    if let Some(f) = opt(o, &["force", "nuance"]) {
        opts.force = match f {
            Value::Str(s) => notation::force_nuance(s).ok_or_else(|| err(format!("nuance « {s} » inconnue (pp p mp mf f ff)")))?,
            v => v.to_number().map(|x| if x > 1.0 { x / 127.0 } else { x }).unwrap_or(0.7) as f32,
        };
    }
    opts.percussion = instr.as_ref().is_some_and(|i| i.percussion);
    let mut p = notation::lire(texte, &opts).map_err(err)?;
    if instr.is_none() {
        if let Some(n) = &p.instrument {
            let i = instrument::par_nom(n).ok_or_else(|| err(format!("instrument « {n} » inconnu — instruments() donne la liste")))?;
            if i.percussion && !opts.percussion {
                opts.percussion = true;
                p = notation::lire(texte, &opts).map_err(err)?;
            }
            instr = Some(i);
        }
    }
    let instr = instr.unwrap_or_else(instrument::defaut);
    let mut m = Morceau::default();
    let mut piste = Piste::new(nom_piste.unwrap_or(&instr.nom), instr.clone());
    piste.evenements = p.evenements.clone();
    piste.accords = p.accords.clone();
    m.pistes.push(piste);
    p.regler_morceau(&mut m);
    Ok(m)
}

/// Morceau d'une valeur quelconque (texte : notation), options d'une piste.
fn morceau_de(x: &Value, o: &IndexMap<String, Value>, nom: Option<&str>) -> FariResult<Morceau> {
    match x {
        Value::Str(s) => lire_texte(s, o, nom),
        Value::Dict(d) => {
            // { "texte": "…", "instrument": "violon", "volume": 0.8 }
            let d: IndexMap<String, Value> = d.0.verrou().iter().map(|(k, v)| (crate::jeu::couleur::normaliser_nom(k), v.clone())).collect();
            if let Some(k) = d.keys().find(|k| option_connue(k, &[MORCEAU]) && !option_connue(k, &[TEXTE, PISTE])) {
                return Err(err(format!("piste : « {k} » se règle sur le morceau entier (morceau({{…}}, {{\"{k}\": …}}))")));
            }
            verifier_options(&d, "piste", &[&[TEXTE_PISTE], TEXTE, PISTE])?;
            let mut o2 = o.clone();
            for (k, v) in &d {
                o2.insert(k.clone(), v.clone());
            }
            let texte = opt(&d, TEXTE_PISTE).ok_or_else(|| err("piste : clé « texte » attendue ({\"texte\": \"do ré mi\", \"instrument\": \"violon\"})"))?;
            let mut m = morceau_de(texte, &o2, nom)?;
            regler_pistes(&mut m, &o2)?;
            Ok(m)
        }
        autre => {
            let mut m = morceau_arg(std::slice::from_ref(autre), 0, "morceau")?;
            if let Some(n) = nom {
                for p in &mut m.pistes {
                    p.nom = n.to_string();
                }
            }
            if let Some(i) = opt(o, &["instrument"]) {
                let i = instrument_arg(i, "instrument")?;
                for p in &mut m.pistes {
                    p.instrument = i.clone();
                }
            }
            Ok(m)
        }
    }
}

/// Volume, panoramique, effets, muette : sur toutes les pistes du morceau.
fn regler_pistes(m: &mut Morceau, o: &IndexMap<String, Value>) -> FariResult<()> {
    for p in &mut m.pistes {
        if let Some(v) = opt(o, &["volume"]).and_then(Value::to_number) {
            p.volume = v.clamp(0.0, 4.0);
        }
        if let Some(v) = opt(o, &["pan", "panoramique"]).and_then(Value::to_number) {
            p.pan = v.clamp(-1.0, 1.0);
        }
        if let Some(v) = opt(o, &["muette", "muet"]) {
            p.muette = v.is_truthy();
        }
        if let Some(v) = opt(o, &["clef", "cle"]) {
            p.cle = Some(v.to_display());
        }
        if let Some(v) = opt(o, &["effets", "effet"]) {
            p.effets.extend(reglages_effets(v)?);
        }
    }
    Ok(())
}

/// Tempo, mesure, tonalité, titre… du morceau.
fn regler_morceau(m: &mut Morceau, o: &IndexMap<String, Value>) -> FariResult<()> {
    if let Some(v) = opt(o, &["tempo", "bpm"]) {
        m.tempo = v.to_number().filter(|t| (1.0..=2000.0).contains(t)).ok_or_else(|| err("tempo : noires par minute (1 à 2000)"))?;
    }
    if let Some(v) = opt(o, &["mesure"]) {
        m.mesure = notation::lire_mesure(&v.to_display()).ok_or_else(|| err(format!("mesure {} illisible", montrer(v))))?;
    }
    if let Some(v) = opt(o, &["tonalite", "ton"]) {
        m.tonalite = Some(en_gamme(v).ok_or_else(|| err(format!("tonalité {} illisible", montrer(v))))?);
    }
    if let Some(v) = opt(o, &["titre"]) {
        m.titre = Some(v.to_display());
    }
    if let Some(v) = opt(o, &["compositeur", "auteur"]) {
        m.compositeur = Some(v.to_display());
    }
    if let Some(v) = opt(o, &["effets_general", "effets_maitre", "master"]) {
        m.effets.extend(reglages_effets(v)?);
    }
    Ok(())
}

/// Piste « accords » d'un morceau : une grille à accompagner.
fn est_grille(nom: &str, v: &Value) -> bool {
    matches!(v, Value::Str(_)) && matches!(crate::jeu::couleur::normaliser_nom(nom).as_str(), "accords" | "grille")
}

fn morceau_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = match a.get(1) {
        Some(Value::Str(s)) => {
            let mut o = IndexMap::new();
            o.insert("instrument".to_string(), Value::Str(s.clone()));
            o
        }
        _ => options(a, 1),
    };
    verifier_options(&o, "morceau", match a.first() {
        None | Some(Value::Null) => &[MORCEAU],
        Some(Value::Dict(d)) if d.0.verrou().iter().any(|(k, v)| est_grille(k, v)) => &[TEXTE, PISTE, MORCEAU, ACCOMPAGNEMENT],
        Some(Value::Str(_) | Value::Dict(_)) => &[TEXTE, PISTE, MORCEAU],
        Some(_) => &[INSTRUMENT, PISTE, MORCEAU],
    })?;
    let mut m = match a.first() {
        None | Some(Value::Null) => Morceau::default(),
        Some(Value::Dict(d)) => {
            let d = d.0.verrou().clone();
            let mut m = Morceau::default();
            let mut premier = true;
            for (nom, v) in &d {
                let mut o2 = o.clone();
                // La clé nomme la piste, et l'instrument si c'en est un.
                if opt(&o2, &["instrument"]).is_none() && !matches!(v, Value::Dict(_)) {
                    if let Some(i) = instrument::par_nom(nom) {
                        o2.insert("instrument".into(), instrument_v(i));
                    }
                }
                if let Value::Dict(dv) = v {
                    if !dv.0.verrou().keys().any(|k| k == "instrument") {
                        if let Some(i) = instrument::par_nom(nom) {
                            o2.insert("instrument".into(), instrument_v(i));
                        }
                    }
                }
                let mut p = if est_grille(nom, v) {
                    accompagnement_de(&v.to_display(), &o2)?
                } else {
                    morceau_de(v, &o2, Some(nom))?
                };
                // Une piste décrite par un dict a déjà ces réglages (ou les siens).
                if !matches!(v, Value::Dict(_)) {
                    regler_pistes(&mut p, &o)?;
                }
                if premier {
                    m = p;
                    premier = false;
                } else {
                    m = m.superposer(&p);
                }
            }
            m
        }
        Some(x) => morceau_de(x, &o, None)?,
    };
    regler_morceau(&mut m, &o)?;
    if !matches!(a.first(), Some(Value::Dict(_))) {
        regler_pistes(&mut m, &o)?;
    }
    Ok(morceau_v(m))
}

fn melodie(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    morceau_f(i, a)
}

// ─── Batterie ────────────────────────────────────────────────────────────

/// Styles : (nom, mesure, pas par mesure, motifs).
type StyleBatterie = (&'static str, (u32, u32), usize, &'static [(&'static str, &'static str)]);

const STYLES_BATTERIE: &[StyleBatterie] = &[
    ("rock", (4, 4), 16, &[("gc", "X.......x.x....."), ("cc", "....X.......X..."), ("ch", "x.x.x.x.x.x.x.x.")]),
    ("pop", (4, 4), 16, &[("gc", "X.....x.x......."), ("cc", "....X.......X..."), ("ch", "x.x.x.x.x.x.x.x.")]),
    ("ballade", (4, 4), 16, &[("gc", "x.......x.x....."), ("rs", "....x.......x..."), ("ch", "o.o.o.o.o.o.o.o.")]),
    ("disco", (4, 4), 16, &[("gc", "X...X...X...X..."), ("cc", "....X.......X..."), ("co", "..x...x...x...x."), ("ch", "x...x...x...x...")]),
    ("funk", (4, 4), 16, &[("gc", "X.x...x...x..x.."), ("cc", "....X..o.o..X..o"), ("ch", "xxxxxxxxxxxxxxxx")]),
    ("hiphop", (4, 4), 16, &[("gc", "X......x..x....."), ("cc", "....X.......X..."), ("ch", "x.x.x.x.x.x.x.x.")]),
    ("reggae", (4, 4), 16, &[("gc", "........X......."), ("rs", "........X......."), ("ch", "x.x.x.x.x.x.x.x.")]),
    ("bossa", (4, 4), 16, &[("gc", "x..xx..xx..xx..x"), ("rs", "x..x..x...x..x.."), ("ch", "x.x.x.x.x.x.x.x.")]),
    ("samba", (2, 4), 8, &[("gc", "x..xx..x"), ("ta", "xoxxxoxx"), ("rs", "x..x.x..")]),
    ("jazz", (4, 4), 12, &[("ri", "X..x.xX..x.x"), ("cp", "...X.....X.."), ("gc", "o.....o.....")]),
    ("shuffle", (4, 4), 12, &[("gc", "X.....x.....")
        , ("cc", "...X.....X.."), ("ch", "x.xx.xx.xx.x")]),
    ("valse", (3, 4), 12, &[("gc", "X..........."), ("ch", "....x...x..."), ("rs", "....o...o...")]),
    ("marche", (2, 4), 8, &[("gc", "X...x..."), ("cc", "..x.xxx.")]),
    ("techno", (4, 4), 16, &[("gc", "X...X...X...X..."), ("cl", "....x.......x..."), ("co", "..x...x...x...x."), ("ch", "x.xxx.xxx.xxx.xx")]),
    ("metal", (4, 4), 16, &[("gc", "xxxxxxxxxxxxxxxx"), ("cc", "....X.......X..."), ("cr", "X...............")]),
    ("latin", (4, 4), 16, &[("cb", "x.x.xx.x.x.xx.x."), ("cg", "..x...xx..x...xx"), ("gc", "x.....x.x.....x.")]),
];

fn styles_batterie(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(STYLES_BATTERIE.iter().map(|s| Value::Str(s.0.to_string())).collect()))
}

/// Événements d'un motif « x..x » : X accent, x normal, o léger, . ou - silence.
fn motif(chaine: &str, note: i32, pas: Temps, debut: Temps) -> FariResult<Vec<Evenement>> {
    let mut v = Vec::new();
    let mut k = 0i64;
    for c in chaine.chars() {
        let force = match c {
            'X' | '!' => Some(0.95),
            'x' | '*' | '1' => Some(0.75),
            'o' | '°' => Some(0.4),
            '.' | '-' | '_' | '0' => None,
            ' ' | '|' => continue,
            autre => return Err(err(format!("motif « {chaine} » : signe « {autre} » inconnu (X accent, x coup, o léger, . silence)"))),
        };
        if let Some(f) = force {
            v.push(Evenement::new(debut + pas * k, pas, Hauteur::depuis_midi(note, false), f));
        }
        k += 1;
    }
    Ok(v)
}

fn piste_batterie(evts: Vec<Evenement>) -> Piste {
    let mut p = Piste::new("batterie", instrument::batterie());
    p.evenements = evts;
    p.trier();
    p
}

/// Batterie depuis des motifs { "gc": "x...x...", "cc": "....x..." }.
fn motifs_dict(d: &IndexMap<String, Value>, pas: Temps, mesures: usize) -> FariResult<(Vec<Evenement>, Temps)> {
    let mut evts = Vec::new();
    let mut longueur = Temps::zero();
    for (nom, v) in d {
        let note = morceau::percussion_par_nom(nom).or_else(|| nom.parse::<i32>().ok()).ok_or_else(|| err(format!("batterie : percussion « {nom} » inconnue — percussions() donne la liste")))?;
        let chaine = v.to_display();
        let n = chaine.chars().filter(|c| !matches!(c, ' ' | '|')).count() as i64;
        let l = pas * n;
        for k in 0..mesures.max(1) as i64 {
            evts.extend(motif(&chaine, note, pas, l * k)?);
        }
        longueur = longueur.max(l * mesures.max(1) as i64);
    }
    Ok((evts, longueur))
}

fn batterie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // batterie(style, mesures, options) ou batterie(style, options).
    let o = match a.get(1) {
        Some(Value::Int(n)) => {
            let mut o = options(a, 2);
            o.insert("mesures".to_string(), Value::Int(*n));
            o
        }
        _ => options(a, 1),
    };
    let style_connu = matches!(a.first(), Some(Value::Str(s)) if STYLES_BATTERIE.iter().any(|x| x.0 == crate::jeu::couleur::normaliser_nom(s)));
    let propres: Noms = match a.first() {
        Some(Value::Dict(_)) => &[&["grille", "pas"]],
        Some(Value::Str(_)) if !style_connu => &[&["octave"], &["force", "nuance"]],
        _ => &[],
    };
    verifier_options(&o, "batterie", &[&[&["mesures", "repetitions", "fois"]], propres, PISTE, MORCEAU])?;
    let mesures = opt_nombre(&o, &["mesures", "repetitions", "fois"], 1.0).max(1.0) as usize;
    let mut m = Morceau::default();
    match a.first() {
        Some(Value::Str(s)) => {
            let nom = crate::jeu::couleur::normaliser_nom(s);
            if let Some((_, mes, pas_mesure, motifs)) = STYLES_BATTERIE.iter().find(|x| x.0 == nom) {
                let pas = morceau::duree_mesure(*mes) / t_entier(*pas_mesure as i64);
                let d: IndexMap<String, Value> = motifs.iter().map(|(k, v)| (k.to_string(), Value::Str(v.to_string()))).collect();
                let (evts, longueur) = motifs_dict(&d, pas, mesures)?;
                m.mesure = *mes;
                m.pistes.push(piste_batterie(evts));
                m.longueur = Some(longueur);
            } else {
                let mut o2 = o.clone();
                o2.insert("instrument".into(), instrument_v(instrument::batterie()));
                m = lire_texte(s, &o2, Some("batterie"))?;
                if mesures > 1 {
                    m = m.repeter(mesures);
                }
            }
        }
        Some(Value::Dict(d)) => {
            let d: IndexMap<String, Value> = d.0.verrou().clone();
            let pas = match opt(&o, &["grille", "pas"]) {
                Some(v) => en_temps(v).ok_or_else(|| err("batterie : grille en noires (1/4 = double croche)"))?,
                None => t(1, 4),
            };
            let (evts, longueur) = motifs_dict(&d, pas, mesures)?;
            m.pistes.push(piste_batterie(evts));
            m.longueur = Some(longueur);
        }
        _ => return Err(err(format!("batterie : style ({}), texte en notation (« gc ch cc ch ») ou motifs ({{\"gc\": \"x...x...\"}}) attendu", STYLES_BATTERIE.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))),
    }
    regler_morceau(&mut m, &o)?;
    regler_pistes(&mut m, &o)?;
    Ok(morceau_v(m))
}

fn rythme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let chaine = texte_arg(a, 0, "rythme")?;
    let note = match a.get(1) {
        Some(Value::Str(s)) => morceau::percussion_par_nom(s).ok_or_else(|| err(format!("rythme : percussion « {s} » inconnue")))?,
        Some(Value::Int(n)) => *n as i32,
        Some(v) if en_note(v).is_some() => en_note(v).map(|h| h.placee().midi()).unwrap_or(36),
        _ => 36,
    };
    let pas = match a.get(2) {
        Some(v) => en_temps(v).ok_or_else(|| err("rythme : durée d'un pas en noires (1/4 = double croche)"))?,
        None => t(1, 4),
    };
    let evts = motif(&chaine, note, pas, Temps::zero())?;
    let n = chaine.chars().filter(|c| !matches!(c, ' ' | '|')).count() as i64;
    let percu = morceau::nom_percussion(note) != "percussion";
    let mut m = Morceau::default();
    if percu {
        m.pistes.push(piste_batterie(evts));
    } else {
        let mut p = Piste::new("rythme", instrument::defaut());
        p.evenements = evts;
        m.pistes.push(p);
    }
    m.longueur = Some(pas * n);
    Ok(morceau_v(m))
}

// ─── Accords et accompagnement ───────────────────────────────────────────

pub const STYLES_ACCOMPAGNEMENT: &str = "plaque, arpege, arpege_aller_retour, alberti, valse, pop, rock, reggae, bossa, ballade, marche, guitare";

fn styles_accompagnement(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(STYLES_ACCOMPAGNEMENT.split(", ").map(|s| Value::Str(s.to_string())).collect()))
}

fn basse_de(a: &Accord, octave: i32) -> Hauteur {
    let b = a.basse.unwrap_or(a.fondamentale).sans_octave();
    let mut h = b.avec_octave(octave - 2);
    while h.midi() < 36 {
        h = h.avec_octave(h.octave.unwrap_or(2) + 1);
    }
    while h.midi() > 50 {
        h = h.avec_octave(h.octave.unwrap_or(3) - 1);
    }
    h
}

/// Événements d'accompagnement pour une suite d'accords.
pub(crate) fn accompagner(accs: &[(Temps, Accord)], fin: Temps, style: &str, mesure: (u32, u32), octave: i32, force: f32) -> FariResult<Vec<Evenement>> {
    let style = crate::jeu::couleur::normaliser_nom(style);
    if !STYLES_ACCOMPAGNEMENT.split(", ").any(|s| s == style) {
        return Err(err(format!("accompagnement : style « {style} » inconnu — {STYLES_ACCOMPAGNEMENT}")));
    }
    let mut v = Vec::new();
    let mut prec: Vec<Hauteur> = Vec::new();
    let temps_mesure = morceau::duree_mesure(mesure);
    let ev = |v: &mut Vec<Evenement>, d: Temps, l: Temps, h: Hauteur, f: f32| {
        if l > Temps::zero() {
            v.push(Evenement::new(d, l, h, f));
        }
    };
    for (k, (t0, a)) in accs.iter().enumerate() {
        let t1 = accs.get(k + 1).map(|x| x.0).unwrap_or(fin);
        if t1 <= *t0 {
            continue;
        }
        let voix = notation::enchainer_voix(a, &prec, octave);
        prec = voix.clone();
        let basse = basse_de(a, octave);
        let quinte = Intervalle::depuis_demi_tons(7).appliquer(&basse);
        // Motifs répétés sur la durée de l'accord : (début relatif, durée, quoi).
        // quoi : 'b' basse, 'q' quinte grave, 'a' accord, '1'..'9' n-ième note de l'accord.
        let (cellule, motif_txt): (Temps, &[(Temps, Temps, char)]) = match style.as_str() {
            "plaque" => (t1 - t0, &[]),
            "arpege" | "arpege_aller_retour" | "alberti" | "guitare" => (Temps::zero(), &[]),
            "valse" => (temps_mesure, &[(t_entier(0), t_entier(1), 'b'), (t_entier(1), t_entier(1), 'a'), (t_entier(2), t_entier(1), 'a')]),
            "pop" => (t_entier(4), &[(t_entier(0), t(3, 2), 'a'), (t(3, 2), t(3, 2), 'a'), (t_entier(3), t_entier(1), 'a'), (t_entier(0), t_entier(2), 'b'), (t_entier(2), t_entier(2), 'b')]),
            "rock" => (t_entier(1), &[(t_entier(0), t(1, 2), 'a'), (t(1, 2), t(1, 2), 'a'), (t_entier(0), t(1, 2), 'b'), (t(1, 2), t(1, 2), 'b')]),
            "reggae" => (t_entier(2), &[(t_entier(1), t(1, 2), 'a'), (t_entier(0), t_entier(1), 'b')]),
            "bossa" => (t_entier(4), &[(t_entier(0), t(3, 2), 'b'), (t(3, 2), t(1, 2), 'q'), (t_entier(2), t(3, 2), 'q'), (t(7, 2), t(1, 2), 'b'), (t_entier(0), t(1, 2), 'a'), (t(3, 4), t(1, 2), 'a'), (t(3, 2), t_entier(1), 'a'), (t(11, 4), t(1, 2), 'a')]),
            "ballade" => (t_entier(4), &[(t_entier(0), t_entier(4), 'b'), (t(1, 2), t(1, 2), '1'), (t_entier(1), t(1, 2), '2'), (t(3, 2), t(1, 2), '3'), (t_entier(2), t(1, 2), '4'), (t(5, 2), t(1, 2), '3'), (t_entier(3), t(1, 2), '2'), (t(7, 2), t(1, 2), '1')]),
            "marche" => (t_entier(2), &[(t_entier(0), t_entier(1), 'b'), (t_entier(1), t_entier(1), 'a')]),
            _ => (t1 - t0, &[]),
        };
        let duree = t1 - t0;
        match style.as_str() {
            "plaque" => {
                ev(&mut v, *t0, duree, basse, force);
                for h in &voix {
                    ev(&mut v, *t0, duree, *h, force * 0.85);
                }
            }
            "arpege" | "arpege_aller_retour" | "alberti" | "guitare" => {
                let mut serie: Vec<Hauteur> = vec![basse];
                serie.extend(voix.iter().copied());
                let ordre: Vec<usize> = match style.as_str() {
                    "arpege" => (0..serie.len()).collect(),
                    "arpege_aller_retour" => (0..serie.len()).chain((1..serie.len() - 1).rev()).collect(),
                    "alberti" => vec![1, serie.len() - 1, 2.min(serie.len() - 1), serie.len() - 1],
                    _ => {
                        // Guitare : basse, puis l'accord égrené vers le haut et vers le bas.
                        let mut o = vec![0];
                        o.extend(1..serie.len());
                        o.extend((1..serie.len() - 1).rev());
                        o
                    }
                };
                let pas = t(1, 2);
                let mut x = *t0;
                let mut k = 0;
                while x < t1 {
                    let h = serie[ordre[k % ordre.len()]];
                    let l = if k % ordre.len() == 0 && style != "alberti" { (t1 - x).min(t_entier(2)) } else { pas.min(t1 - x) };
                    ev(&mut v, x, l, h, force * if k % ordre.len() == 0 { 1.0 } else { 0.8 });
                    x += pas;
                    k += 1;
                }
                if style == "alberti" {
                    ev(&mut v, *t0, duree, basse, force * 0.7);
                }
            }
            _ => {
                let mut debut = *t0;
                while debut < t1 {
                    for (rel, l, quoi) in motif_txt {
                        let d = debut + *rel;
                        if d >= t1 {
                            continue;
                        }
                        let l = (*l).min(t1 - d);
                        match quoi {
                            'b' => ev(&mut v, d, l, basse, force),
                            'q' => ev(&mut v, d, l, quinte, force * 0.9),
                            'a' => {
                                for h in &voix {
                                    ev(&mut v, d, l, *h, force * 0.8);
                                }
                            }
                            c => {
                                let i = c.to_digit(10).unwrap_or(1) as usize;
                                if let Some(h) = voix.get((i - 1) % voix.len().max(1)) {
                                    ev(&mut v, d, l, *h, force * 0.75);
                                }
                            }
                        }
                    }
                    if cellule <= Temps::zero() {
                        break;
                    }
                    debut += cellule;
                }
            }
        }
    }
    for e in &mut v {
        if matches!(style.as_str(), "reggae" | "rock") && e.note.midi() > 52 {
            e.articulation.staccato = style == "reggae";
        }
    }
    Ok(v)
}

/// Options d'accompagnement, lues par `accompagnement_de` (avec l'octave, la
/// mesure et l'instrument).
const ACCOMPAGNEMENT: Noms = &[&["style"], &["basse"]];

fn accompagnement_de(grille: &str, o: &IndexMap<String, Value>) -> FariResult<Morceau> {
    let mut opts = Options::default();
    if let Some(oct) = opt(o, &["octave"]).and_then(Value::to_int) {
        opts.octave = octave_saisie(oct);
    }
    if let Some(m) = opt(o, &["mesure"]) {
        opts.mesure = notation::lire_mesure(&m.to_display()).ok_or_else(|| err(format!("mesure {} illisible", montrer(m))))?;
    }
    let p = notation::lire_grille(grille, &opts).map_err(err)?;
    let style = opt(o, &["style"]).map(|v| v.to_display()).unwrap_or_else(|| "plaque".into());
    let mesure = p.mesure.unwrap_or(opts.mesure);
    let evts = accompagner(&p.accords, p.fin, &style, mesure, opts.octave, opts.force)?;
    let instr = match opt(o, &["instrument"]) {
        Some(v) => instrument_arg(v, "accords")?,
        None => instrument::defaut(),
    };
    let mut m = Morceau { mesure, ..Morceau::default() };
    let mut piste = Piste::new(&instr.nom.clone(), instr);
    piste.evenements = evts;
    piste.accords = p.accords.clone();
    piste.trier();
    m.pistes.push(piste);
    if let Some(tp) = p.tempo {
        m.tempo = tp;
    }
    m.tonalite = p.tonalite.clone();
    m.titre = p.titre.clone();
    m.longueur = Some(p.fin);
    if opt_bool(o, &["basse"], false) {
        let b = instrument::par_nom("contrebasse").unwrap_or_else(instrument::defaut);
        let mut pb = Piste::new("basse", b);
        for (k, (t0, a)) in p.accords.iter().enumerate() {
            let t1 = p.accords.get(k + 1).map(|x| x.0).unwrap_or(p.fin);
            let h = basse_de(a, opts.octave);
            let mut x = *t0;
            let mut n = 0;
            while x < t1 {
                // Fondamentale, puis quinte, en noires.
                let note = if n % 2 == 0 { h } else { Intervalle::depuis_demi_tons(7).appliquer(&h) };
                pb.evenements.push(Evenement::new(x, t_entier(1).min(t1 - x), note, 0.75));
                x += t_entier(1);
                n += 1;
            }
        }
        m.pistes.push(pb);
    }
    Ok(m)
}

fn accords(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = match a.get(1) {
        Some(Value::Str(s)) => {
            let mut o = IndexMap::new();
            o.insert("style".to_string(), Value::Str(s.clone()));
            o
        }
        _ => options(a, 1),
    };
    verifier_options(&o, "accords", &[ACCOMPAGNEMENT, INSTRUMENT, &[&["octave"]], PISTE, MORCEAU])?;
    let grille = match a.first() {
        Some(Value::Str(s)) => s.clone(),
        Some(Value::List(l)) => l.0.verrou().iter().map(|x| match en_accord(x) {
            Some(acc) => acc.symbole(super::reglages::anglais()),
            None => x.to_display(),
        }).collect::<Vec<_>>().join(" "),
        Some(v) if en_accord(v).is_some() => en_accord(v).map(|x| x.symbole(super::reglages::anglais())).unwrap_or_default(),
        _ => return Err(err("accords : grille attendue (« Do Lam | Fa Sol7 », « Do:2 Sol:2 ») ou liste d'accords")),
    };
    let mut m = accompagnement_de(&grille, &o)?;
    regler_morceau(&mut m, &o)?;
    regler_pistes(&mut m, &o)?;
    Ok(morceau_v(m))
}

// ─── Assemblage et transformations ───────────────────────────────────────

fn tous_les_morceaux(a: &[Value], quoi: &str) -> FariResult<Vec<Morceau>> {
    let elements: Vec<Value> = match a {
        [Value::List(l)] => l.0.verrou().clone(),
        _ => a.to_vec(),
    };
    elements.iter().map(|x| morceau_de(x, &IndexMap::new(), None)).collect::<FariResult<Vec<_>>>().and_then(|v| if v.is_empty() { Err(err(format!("{quoi} : au moins un morceau attendu"))) } else { Ok(v) })
}

fn superposer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = tous_les_morceaux(a, "superposer")?;
    let mut m = v[0].clone();
    for x in &v[1..] {
        m = m.superposer(x);
    }
    Ok(morceau_v(m))
}

fn enchainer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = tous_les_morceaux(a, "enchainer")?;
    let mut m = v[0].clone();
    for x in &v[1..] {
        m = m.enchainer(x);
    }
    Ok(morceau_v(m))
}

fn repeter(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "repeter")?;
    let n = a.get(1).and_then(Value::to_int).filter(|n| (0..=10_000).contains(n)).ok_or_else(|| err("repeter : nombre de fois attendu"))?;
    Ok(morceau_v(m.repeter(n as usize)))
}

fn retrograde(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(morceau_v(morceau_arg(a, 0, "retrograde")?.retrograde()))
}

fn miroir(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "miroir")?;
    let axe = match a.get(1) {
        Some(_) => note_arg(a, 1, "miroir")?,
        None => m.pistes.iter().find(|p| !p.percussion()).and_then(|p| p.evenements.first()).map(|e| e.note).ok_or_else(|| err("miroir : morceau sans notes"))?,
    };
    Ok(morceau_v(m.miroir(&axe)))
}

fn etirer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "etirer")?;
    let k = a.get(1).and_then(en_temps).filter(|k| *k > Temps::zero()).ok_or_else(|| err("etirer : facteur positif attendu (2 : deux fois plus lent, 1/2 : deux fois plus rapide)"))?;
    Ok(morceau_v(m.etirer(k)))
}

fn extraire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "extraire")?;
    let de = a.get(1).and_then(Value::to_int).filter(|n| *n >= 1).ok_or_else(|| err("extraire : numéro de la première mesure (à partir de 1)"))? as usize;
    let jusqua = a.get(2).and_then(Value::to_int).map(|n| n as usize).unwrap_or(de).max(de);
    Ok(morceau_v(m.extraire(de, jusqua)))
}

fn quantifier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "quantifier")?;
    let g = match a.get(1) {
        Some(v) => en_temps(v).filter(|g| *g > Temps::zero()).ok_or_else(|| err("quantifier : grille en noires (1/4 = double croche)"))?,
        None => t(1, 4),
    };
    Ok(morceau_v(m.quantifier(g)))
}

fn decaler(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut m = morceau_arg(a, 0, "decaler")?;
    let d = a.get(1).and_then(en_temps).ok_or_else(|| err("decaler : durée en noires attendue"))?;
    if d < Temps::zero() {
        // Vers la gauche : ce qui tombe avant zéro est coupé.
        for p in &mut m.pistes {
            p.evenements.retain(|e| e.debut + d >= Temps::zero());
        }
    }
    m.decaler(d);
    Ok(morceau_v(m))
}

fn morceau_modifiable(a: &[Value], quoi: &str) -> FariResult<Arc<Valeur>> {
    a.first().and_then(morceau_ref).ok_or_else(|| err(format!("{quoi} : un morceau (variable) attendu en premier argument")))
}

fn ajouter_piste(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "ajouter_piste")?;
    let nouveau = match &a[1..] {
        [x] => morceau_de(x, &IndexMap::new(), None)?,
        [Value::Str(nom), x] => morceau_de(x, &IndexMap::new(), Some(nom))?,
        [Value::Str(nom), x, o, ..] => {
            let o = match o {
                Value::Dict(_) => options(a, 3),
                autre => {
                    let mut m = IndexMap::new();
                    m.insert("instrument".to_string(), autre.clone());
                    m
                }
            };
            let texte = if matches!(x, Value::Str(_) | Value::Dict(_)) { TEXTE } else { INSTRUMENT };
            verifier_options(&o, "ajouter_piste", &[texte, PISTE])?;
            let mut p = morceau_de(x, &o, Some(nom))?;
            regler_pistes(&mut p, &o)?;
            p
        }
        _ => return Err(err("ajouter_piste(m, nom, texte, instrument) ou ajouter_piste(m, autre_morceau)")),
    };
    avec_morceau(&r, |m| {
        let ancien = m.clone();
        let vide = ancien.pistes.is_empty();
        let mut fusion = ancien.superposer(&nouveau);
        if vide {
            // Premier ajout : le morceau prend les indications du texte.
            fusion.tempo = nouveau.tempo;
            fusion.mesure = nouveau.mesure;
            fusion.anacrouse = nouveau.anacrouse;
            fusion.tonalite = nouveau.tonalite.clone();
            fusion.tempos = nouveau.tempos.clone();
            fusion.points_orgue = nouveau.points_orgue.clone();
        }
        *m = fusion;
    });
    Ok(Value::Null)
}

fn trouver_piste(m: &Morceau, v: Option<&Value>) -> FariResult<usize> {
    match v {
        None | Some(Value::Null) => {
            if m.pistes.is_empty() {
                Err(err("le morceau n'a pas encore de piste"))
            } else {
                Ok(0)
            }
        }
        Some(Value::Int(i)) => {
            let i = *i;
            if i >= 1 && (i as usize) <= m.pistes.len() { Ok(i as usize - 1) } else { Err(err(format!("piste {i} : le morceau en a {}", m.pistes.len()))) }
        }
        Some(x) => {
            let n = crate::jeu::couleur::normaliser_nom(&x.to_display());
            m.pistes.iter().position(|p| crate::jeu::couleur::normaliser_nom(&p.nom) == n).ok_or_else(|| err(format!("pas de piste « {} » (pistes : {})", x.to_display(), m.pistes.iter().map(|p| p.nom.clone()).collect::<Vec<_>>().join(", "))))
        }
    }
}

fn ajouter_note(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "ajouter_note")?;
    let quoi = a.get(1).unwrap_or(&Value::Null);
    let notes: Vec<Hauteur> = if let Some(h) = en_note(quoi) {
        vec![h.placee()]
    } else if let Some(acc) = en_accord(quoi) {
        notation::disposer(&acc, hauteur::OCTAVE_DEFAUT)
    } else if let Some(k) = morceau::percussion_par_nom(&quoi.to_display()) {
        vec![Hauteur::depuis_midi(k, false)]
    } else {
        return Err(err(format!("ajouter_note : note, accord ou percussion attendu, reçu {}", montrer(quoi))));
    };
    let o = options(a, 4);
    verifier_options(&o, "ajouter_note", &[&[&["force", "nuance"], &["piste"]]])?;
    avec_morceau(&r, |m| -> FariResult<()> {
        let debut = match a.get(2) {
            Some(v) => en_temps(v).ok_or_else(|| err("ajouter_note : début en noires attendu"))?,
            None => m.fin(),
        };
        let duree = match a.get(3) {
            Some(v) => en_temps(v).filter(|d| *d > Temps::zero()).ok_or_else(|| err("ajouter_note : durée en noires attendue"))?,
            None => t_entier(1),
        };
        let force = opt(&o, &["force", "nuance"]).map(|f| match f {
            Value::Str(s) => notation::force_nuance(s).unwrap_or(0.7),
            v => v.to_number().map(|x| if x > 1.0 { x / 127.0 } else { x }).unwrap_or(0.7) as f32,
        }).unwrap_or(0.7);
        if m.pistes.is_empty() {
            let i = instrument::defaut();
            m.pistes.push(Piste::new(&i.nom.clone(), i));
        }
        let ip = trouver_piste(m, opt(&o, &["piste"]))?;
        for h in &notes {
            m.pistes[ip].evenements.push(Evenement::new(debut, duree, *h, force));
        }
        m.pistes[ip].trier();
        Ok(())
    })?;
    Ok(Value::Null)
}

fn regler_piste(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "regler_piste")?;
    let o = options(a, 2);
    verifier_options(&o, "regler_piste", &[INSTRUMENT, &[&["nom"]], PISTE])?;
    avec_morceau(&r, |m| -> FariResult<()> {
        let ip = trouver_piste(m, a.get(1))?;
        let p = &mut m.pistes[ip];
        if let Some(i) = opt(&o, &["instrument"]) {
            p.instrument = instrument_arg(i, "regler_piste")?;
        }
        if let Some(n) = opt(&o, &["nom"]) {
            p.nom = n.to_display();
        }
        let mut seul = Morceau::default();
        seul.pistes.push(p.clone());
        regler_pistes(&mut seul, &o)?;
        *p = seul.pistes.remove(0);
        Ok(())
    })?;
    Ok(Value::Null)
}

fn retirer_piste(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "retirer_piste")?;
    avec_morceau(&r, |m| -> FariResult<()> {
        let ip = trouver_piste(m, a.get(1))?;
        m.pistes.remove(ip);
        Ok(())
    })?;
    Ok(Value::Null)
}

/// Réglages d'effets : « reverb », ["echo", {"temps": 0.3}], {"nom": "chorus"}, liste de ceux-ci.
pub(crate) fn reglages_effets(v: &Value) -> FariResult<Vec<Reglage>> {
    let un = |nom: &str, params: Option<&Value>| -> FariResult<Reglage> {
        let canon = effets::nom_canonique(nom).ok_or_else(|| err(format!("effet « {nom} » inconnu — {}", effets::NOMS)))?;
        let mut r = Reglage { nom: canon.to_string(), params: Vec::new() };
        if let Some(Value::Dict(d)) = params {
            for (k, v) in d.0.verrou().iter() {
                if k == "nom" {
                    continue;
                }
                let cle = crate::jeu::couleur::normaliser_nom(k);
                if !option_connue(&cle, &[effets::reglages(canon)]) {
                    return Err(option_inconnue(&cle, &format!("effet « {nom} »"), &[effets::reglages(canon)]));
                }
                let x = match v {
                    Value::Bool(b) => if *b { 1.0 } else { 0.0 },
                    Value::Str(s) if k == "type" => match type_filtre(s) {
                        Some(super::synthe::dsp::TypeFiltre::PasseHaut) => 1.0,
                        Some(super::synthe::dsp::TypeFiltre::PasseBande) => 2.0,
                        Some(super::synthe::dsp::TypeFiltre::Coupe) => 3.0,
                        _ => 0.0,
                    },
                    autre => autre.to_number().ok_or_else(|| err(format!("effet « {nom} » : réglage « {k} » numérique attendu")))?,
                };
                r.params.push((cle, x));
            }
        }
        Ok(r)
    };
    match v {
        Value::Str(s) => Ok(vec![un(s, None)?]),
        Value::Dict(d) => {
            let nom = d.0.verrou().get("nom").map(|x| x.to_display()).ok_or_else(|| err("effet : clé « nom » attendue"))?;
            Ok(vec![un(&nom, Some(v))?])
        }
        Value::List(l) => {
            let l = l.0.verrou().clone();
            if let (Some(Value::Str(nom)), Some(p @ Value::Dict(_)), 2) = (l.first(), l.get(1), l.len()) {
                return Ok(vec![un(nom, Some(p))?]);
            }
            let mut v = Vec::new();
            for x in &l {
                v.extend(reglages_effets(x)?);
            }
            Ok(v)
        }
        autre => Err(err(format!("effet : nom d'effet attendu, reçu {}", montrer(autre)))),
    }
}

fn effet(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "effet")?;
    let mut regl = reglages_effets(a.get(1).unwrap_or(&Value::Null))?;
    if let (Some(p @ Value::Dict(_)), 1) = (a.get(2), regl.len()) {
        regl = reglages_effets(&liste(vec![Value::Str(regl[0].nom.clone()), p.clone()]))?;
    }
    let piste = match a.get(2) {
        Some(Value::Dict(_)) => a.get(3),
        autre => autre,
    };
    avec_morceau(&r, |m| -> FariResult<()> {
        match piste {
            None | Some(Value::Null) => m.effets.extend(regl),
            Some(_) => {
                let ip = trouver_piste(m, piste)?;
                m.pistes[ip].effets.extend(regl);
            }
        }
        Ok(())
    })?;
    Ok(Value::Null)
}

// ─── Instruments ─────────────────────────────────────────────────────────

/// Réglages d'un synthé, lus par `instrument_dict`.
const SYNTHE: Noms = &[
    &["nom"], &["base", "modele"], &["onde", "forme"], &["oscillateurs"], &["unisson"], &["etalement", "desaccord"], &["bruit"],
    &["attaque"], &["declin", "decroissance"], &["maintien", "soutien", "sustain"], &["relachement", "release"],
    &["filtre", "coupure"], &["type_filtre"], &["resonance"], &["ouverture", "enveloppe_filtre", "env_filtre"], &["suivi_clavier", "suivi"],
    &["vibrato"], &["vitesse_vibrato"], &["tremolo"], &["vitesse_tremolo"], &["volume", "gain"], &["octave"], &["programme"], &["effets"],
];
const OSCILLATEUR: Noms = &[&["onde"], &["rapport", "octave"], &["desaccord"], &["niveau", "volume"]];

/// Instrument de synthèse décrit par un dict : onde, filtre, enveloppe…
fn instrument_dict(o: &IndexMap<String, Value>) -> FariResult<Instrument> {
    verifier_options(o, "instrument", &[SYNTHE])?;
    let mut p = Patch::default();
    let base = opt(o, &["base", "modele"]).map(|v| instrument_arg(v, "instrument")).transpose()?;
    if let Some(b) = &base {
        if let Modele::Synthe(bp) = &b.modele {
            p = bp.clone();
        } else if o.keys().all(|k| matches!(k.as_str(), "base" | "modele" | "nom" | "effets" | "volume" | "octave")) {
            let mut i = (**b).clone();
            if let Some(n) = opt(o, &["nom"]) {
                i.nom = n.to_display();
            }
            if let Some(e) = opt(o, &["effets"]) {
                i.effets.extend(reglages_effets(e)?);
            }
            i.volume *= opt_nombre(o, &["volume"], 1.0) as f32;
            i.octave += opt_nombre(o, &["octave"], 0.0) as i32;
            return Ok(i);
        }
    }
    if let Some(v) = opt(o, &["onde", "forme"]) {
        let onde = onde_par_nom(&v.to_display()).ok_or_else(|| err(format!("instrument : onde {} inconnue (sinus, triangle, scie, carre, impulsion, bruit)", montrer(v))))?;
        p.oscs = vec![Osc { onde, rapport: 1.0, desaccord: 0.0, niveau: 1.0 }];
    }
    if let Some(Value::List(l)) = opt(o, &["oscillateurs"]) {
        p.oscs.clear();
        for x in l.0.verrou().iter() {
            let Value::Dict(_) = x else { return Err(err("instrument : oscillateurs = liste de dicts {\"onde\": \"scie\", \"rapport\": 1, \"desaccord\": 7, \"niveau\": 1}")) };
            let d = options(std::slice::from_ref(x), 0);
            verifier_options(&d, "oscillateur", &[OSCILLATEUR])?;
            let onde = onde_par_nom(&opt(&d, &["onde"]).map(|v| v.to_display()).unwrap_or_else(|| "scie".into())).ok_or_else(|| err("instrument : onde inconnue"))?;
            p.oscs.push(Osc { onde, rapport: opt_nombre(&d, &["rapport", "octave"], 1.0) as f32, desaccord: opt_nombre(&d, &["desaccord"], 0.0) as f32, niveau: opt_nombre(&d, &["niveau", "volume"], 1.0) as f32 });
        }
    }
    if let Some(n) = opt(o, &["unisson"]).and_then(Value::to_int) {
        p.unisson = n.clamp(1, 9) as u8;
        p.etalement = opt_nombre(o, &["etalement", "desaccord"], 15.0) as f32;
    }
    p.bruit = opt_nombre(o, &["bruit"], p.bruit as f64) as f32;
    let a = opt_nombre(o, &["attaque"], p.amp.attaque as f64) as f32;
    let d = opt_nombre(o, &["declin", "decroissance"], p.amp.declin as f64) as f32;
    let s = opt_nombre(o, &["maintien", "soutien", "sustain"], p.amp.maintien as f64) as f32;
    let r = opt_nombre(o, &["relachement", "release"], p.amp.relachement as f64) as f32;
    p.amp = Adsr::new(a.max(0.0005), d.max(0.001), s.clamp(0.0, 1.0), r.max(0.005));
    if let Some(v) = opt(o, &["filtre", "coupure"]) {
        match v {
            Value::Bool(false) => p.filtre = None,
            v => {
                let f = p.filtre.clone().unwrap_or(FiltreP { type_: super::synthe::dsp::TypeFiltre::PasseBas, coupure: 2000.0, resonance: 0.1, env: 1.0, suivi: 0.5 });
                p.filtre = Some(FiltreP { coupure: v.to_number().unwrap_or(f.coupure as f64) as f32, ..f });
            }
        }
    }
    if let Some(f) = &mut p.filtre {
        if let Some(t) = opt(o, &["type_filtre"]).and_then(|v| type_filtre(&v.to_display())) {
            f.type_ = t;
        }
        f.resonance = opt_nombre(o, &["resonance"], f.resonance as f64).clamp(0.0, 1.0) as f32;
        f.env = opt_nombre(o, &["enveloppe_filtre", "env_filtre", "ouverture"], f.env as f64) as f32;
        f.suivi = opt_nombre(o, &["suivi_clavier", "suivi"], f.suivi as f64) as f32;
    }
    if let Some(v) = opt(o, &["vibrato"]) {
        p.vibrato = [opt_nombre(o, &["vitesse_vibrato"], 5.5) as f32, v.to_number().unwrap_or(20.0) as f32, 0.2];
    }
    if let Some(v) = opt(o, &["tremolo"]) {
        p.tremolo = [opt_nombre(o, &["vitesse_tremolo"], 5.0) as f32, v.to_number().unwrap_or(0.3) as f32];
    }
    let nom = opt(o, &["nom"]).map(|v| v.to_display()).unwrap_or_else(|| "synthé".into());
    let mut effets_i = base.as_ref().map(|b| b.effets.clone()).unwrap_or_default();
    if let Some(e) = opt(o, &["effets"]) {
        effets_i.extend(reglages_effets(e)?);
    }
    Ok(Instrument {
        nom,
        programme: opt_nombre(o, &["programme"], base.as_ref().map(|b| b.programme as f64).unwrap_or(80.0)).clamp(0.0, 127.0) as u8,
        percussion: false,
        modele: Modele::Synthe(p),
        gain: 1.0,
        volume: opt_nombre(o, &["volume", "gain"], 1.0) as f32,
        effets: effets_i,
        etalement: 0.0,
        octave: opt_nombre(o, &["octave"], 0.0) as i32,
    })
}

fn instrument_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a.first() {
        Some(d @ Value::Dict(_)) if crate::jeu::son::echantillons_son(d).is_some() => {
            let stereo = crate::jeu::son::echantillons_son(d).expect("son");
            echantillon_instrument(&stereo, a, "échantillon")
        }
        Some(Value::Dict(_)) => Ok(instrument_v(Arc::new(instrument_dict(&options(a, 0))?))),
        Some(Value::Str(s)) if s.to_lowercase().ends_with(".sf2") => {
            let octets = std::fs::read(crate::paquet::chemin(s).as_ref()).map_err(|e| err(format!("instrument : impossible de lire « {s} » ({e})")))?;
            let (nom, numero) = match a.get(1) {
                Some(Value::Str(n)) => (Some(n.as_str()), None),
                Some(Value::Int(p)) => (None, Some((0u16, *p as u16))),
                Some(Value::List(l)) => {
                    let l = l.0.verrou();
                    (None, Some((l.first().and_then(Value::to_int).unwrap_or(0) as u16, l.get(1).and_then(Value::to_int).unwrap_or(0) as u16)))
                }
                _ => (None, None),
            };
            let (banque, percussion, programme) = super::synthe::echantillons::charger_sf2(&octets, nom, numero).map_err(|e| err(format!("instrument : {e}")))?;
            Ok(instrument_v(Arc::new(Instrument { nom: banque.nom.clone(), programme, percussion, modele: Modele::Echantillons(Arc::new(banque)), gain: 1.0, volume: 1.0, effets: Vec::new(), etalement: 0.0, octave: 0 })))
        }
        Some(Value::Str(s)) if [".wav", ".ogg", ".flac", ".mp3"].iter().any(|e| s.to_lowercase().ends_with(e)) => {
            let stereo = crate::jeu::son::charger_fichier(s).map_err(|e| err(format!("instrument : {e}")))?;
            echantillon_instrument(&stereo, a, s)
        }
        Some(x) => Ok(instrument_v(instrument_arg(x, "instrument")?)),
        None => Ok(instrument_v(instrument::defaut())),
    }
}

/// Instrument joué à partir d'un enregistrement (sa note : 2e argument, do3 par défaut).
fn echantillon_instrument(stereo: &[f32], a: &[Value], nom: &str) -> FariResult<Value> {
    let racine = match a.get(1) {
        Some(v) => en_note(v).ok_or_else(|| err("instrument : note de l'échantillon attendue (ex. \"la3\")"))?.placee().midi_reel() as f32,
        None => {
            // Hauteur détectée, sinon do3.
            let mono = analyse::mono(stereo);
            let debut = mono.len().min(4800);
            let bout = &mono[debut..mono.len().min(debut + 9600)];
            analyse::hauteur_yin(bout, 48_000.0, 40.0, 2000.0).filter(|(_, c)| *c > 0.8).map(|(f, _)| (69.0 + 12.0 * (f / super::reglages::diapason()).log2()) as f32).unwrap_or(60.0)
        }
    };
    let o = options(a, 2);
    verifier_options(&o, "instrument", &[&[&["boucle"], &["attaque"], &["relachement"]]])?;
    let mono = analyse::mono(stereo);
    let boucle = opt_bool(&o, &["boucle"], false).then(|| (mono.len() / 3, mono.len() * 9 / 10));
    let amp = Adsr::new(opt_nombre(&o, &["attaque"], 0.002) as f32, 0.1, 1.0, opt_nombre(&o, &["relachement"], 0.2) as f32);
    let banque = super::synthe::echantillons::depuis_son(nom, mono, 48_000, racine, boucle, amp);
    Ok(instrument_v(Arc::new(Instrument { nom: nom.to_string(), programme: 0, percussion: false, modele: Modele::Echantillons(Arc::new(banque)), gain: 1.0, volume: 1.0, effets: Vec::new(), etalement: 0.0, octave: 0 })))
}

fn instruments(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(Value::Str(s)) = a.first() {
        if s.to_lowercase().ends_with(".sf2") {
            let octets = std::fs::read(crate::paquet::chemin(s).as_ref()).map_err(|e| err(format!("instruments : impossible de lire « {s} » ({e})")))?;
            let p = super::synthe::echantillons::presets_sf2(&octets).map_err(err)?;
            return Ok(liste(p.into_iter().map(|p| dict(vec![("nom", Value::Str(p.nom)), ("banque", Value::Int(p.banque as i64)), ("programme", Value::Int(p.programme as i64))])).collect()));
        }
    }
    Ok(liste(instrument::NOMS_GM.iter().map(|s| Value::Str(s[0].replace('_', " "))).chain(std::iter::once(Value::Str("batterie".into()))).collect()))
}

fn percussions(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(dict(morceau::PERCUSSIONS.iter().map(|(n, _)| (n[0], Value::Str(n[1].replace('_', " ")))).collect()))
}

fn effets_audio(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(effets::NOMS.split(", ").map(|s| Value::Str(s.to_string())).collect()))
}

// ─── Réglages du morceau ─────────────────────────────────────────────────

fn tempo(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "tempo")?;
    if let Some(v) = a.get(1) {
        regler_attribut(&r, "tempo", v.clone())?;
    }
    attribut(&r, "tempo")
}

fn mesure(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "mesure")?;
    if let Some(v) = a.get(1) {
        regler_attribut(&r, "mesure", v.clone())?;
    }
    attribut(&r, "mesure")
}

/// Syllabes : « Au clair de la lu-ne » ; « _ » saute une note.
fn paroles(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = morceau_modifiable(a, "paroles")?;
    let texte = texte_arg(a, 1, "paroles")?;
    let mut syllabes: Vec<String> = Vec::new();
    for mot in texte.split_whitespace() {
        let parts: Vec<&str> = mot.split('-').collect();
        for (i, p) in parts.iter().enumerate() {
            syllabes.push(if i + 1 < parts.len() { format!("{p}-") } else { p.to_string() });
        }
    }
    avec_morceau(&r, |m| -> FariResult<()> {
        let ip = trouver_piste(m, a.get(2))?;
        let p = &mut m.pistes[ip];
        p.trier();
        let mut k = 0;
        let mut derniere = None;
        for e in p.evenements.iter_mut() {
            if derniere == Some(e.debut) {
                continue;
            }
            derniere = Some(e.debut);
            match syllabes.get(k) {
                Some(s) if s == "_" => e.parole = None,
                Some(s) => e.parole = Some(s.clone()),
                None => break,
            }
            k += 1;
        }
        Ok(())
    })?;
    Ok(Value::Null)
}

fn nuance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut m = morceau_arg(a, 0, "nuance")?;
    let n = texte_arg(a, 1, "nuance")?;
    let f = notation::force_nuance(&n).ok_or_else(|| err(format!("nuance : « {n} » inconnue (ppp pp p mp mf f ff fff)")))?;
    for p in &mut m.pistes {
        for (k, e) in p.evenements.iter_mut().enumerate() {
            e.force = f;
            e.nuance = (k == 0).then(|| n.clone());
        }
    }
    Ok(morceau_v(m))
}

// ─── Arpèges, harmonisation, improvisation ───────────────────────────────

fn arpeger(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "arpeger")?;
    let motif_v = a.get(1).cloned().unwrap_or(Value::Str("haut".into()));
    let pas = match a.get(2) {
        Some(v) => en_temps(v).filter(|p| *p > Temps::zero()).ok_or_else(|| err("arpeger : durée de chaque note en noires (1/2 = croche)"))?,
        None => t(1, 2),
    };
    let mut r = m.clone();
    for p in &mut r.pistes {
        if p.percussion() {
            continue;
        }
        let mut nouveaux = Vec::new();
        let mut i = 0;
        let evts = std::mem::take(&mut p.evenements);
        while i < evts.len() {
            let mut j = i;
            while j < evts.len() && evts[j].debut == evts[i].debut {
                j += 1;
            }
            let mut groupe: Vec<&Evenement> = evts[i..j].iter().collect();
            groupe.sort_by_key(|e| e.note.midi());
            let n = groupe.len();
            let ordre: Vec<usize> = match &motif_v {
                Value::List(l) => l.0.verrou().iter().filter_map(Value::to_int).map(|k| ((k - 1).rem_euclid(n as i64)) as usize).collect(),
                v => match crate::jeu::couleur::normaliser_nom(&v.to_display()).as_str() {
                    "bas" | "descendant" => (0..n).rev().collect(),
                    "haut_bas" | "aller_retour" => (0..n).chain((1..n.saturating_sub(1)).rev()).collect(),
                    "alberti" if n >= 3 => vec![0, n - 1, 1, n - 1],
                    _ => (0..n).collect(),
                },
            };
            if ordre.is_empty() {
                return Err(err("arpeger : motif vide"));
            }
            let debut = groupe[0].debut;
            let fin = groupe.iter().map(|e| e.fin()).max().unwrap_or(debut);
            let mut x = debut;
            let mut k = 0;
            while x < fin {
                let e = groupe[ordre[k % ordre.len()]];
                let mut ne = e.clone();
                ne.debut = x;
                ne.duree = pas.min(fin - x);
                nouveaux.push(ne);
                x += pas;
                k += 1;
            }
            i = j;
        }
        p.evenements = nouveaux;
    }
    Ok(morceau_v(r))
}

fn harmoniser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "harmoniser")?;
    let o = match a.get(1) {
        Some(Value::Dict(_)) => options(a, 1),
        Some(v) => {
            let mut o = options(a, 2);
            o.insert("tonalite".into(), v.clone());
            o
        }
        None => IndexMap::new(),
    };
    verifier_options(&o, "harmoniser", &[&[&["tonalite", "ton"], &["style"], &["instrument"], &["pas", "rythme_harmonique"]]])?;
    let ton = match opt(&o, &["tonalite", "ton"]) {
        Some(v) => en_gamme(v).ok_or_else(|| err(format!("harmoniser : tonalité {} illisible", montrer(v))))?,
        None => m.tonalite.clone().or_else(|| analyse::tonalite(&m)).ok_or_else(|| err("harmoniser : morceau sans notes"))?,
    };
    let pas = match opt(&o, &["pas", "rythme_harmonique"]) {
        Some(v) => en_temps(v).filter(|p| *p > Temps::zero()).ok_or_else(|| err("harmoniser : pas en noires"))?,
        None => morceau::duree_mesure(m.mesure) / if m.mesure.0 >= 4 && m.mesure.0 % 2 == 0 && m.mesure.1 == 4 { t_entier(2) } else { t_entier(1) },
    };
    let mut melodie = m.clone();
    // L'anacrouse se joue sans accord : on décale pour aligner sur les mesures.
    let decal = if m.anacrouse > Temps::zero() { morceau::duree_mesure(m.mesure) - m.anacrouse } else { Temps::zero() };
    melodie.decaler(decal);
    let mut accs = analyse::harmoniser(&melodie, &ton, pas);
    for x in &mut accs {
        x.0 -= decal;
    }
    accs.retain(|x| x.0 >= Temps::zero() || x.0 + pas > Temps::zero());
    for x in &mut accs {
        x.0 = x.0.max(Temps::zero());
    }
    let style = opt(&o, &["style"]).map(|v| v.to_display()).unwrap_or_else(|| "plaque".into());
    let evts = accompagner(&accs, m.fin(), &style, m.mesure, hauteur::OCTAVE_DEFAUT - 1, 0.55)?;
    let instr = match opt(&o, &["instrument"]) {
        Some(v) => instrument_arg(v, "harmoniser")?,
        None => instrument::defaut(),
    };
    let mut p = Piste::new("accords", instr);
    p.evenements = evts;
    p.accords = accs;
    p.trier();
    let mut r = m.clone();
    r.tonalite = Some(ton);
    r.pistes.push(p);
    Ok(morceau_v(r))
}

/// Générateur pseudo-aléatoire reproductible.
struct Alea(u64);

impl Alea {
    fn suivant(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn choisir<T: Copy>(&mut self, v: &[(T, f64)]) -> T {
        let total: f64 = v.iter().map(|x| x.1).sum();
        let mut r = self.suivant() * total;
        for (x, p) in v {
            if r < *p {
                return *x;
            }
            r -= p;
        }
        v.last().expect("choix").0
    }
}

fn improviser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = options(a, 1);
    verifier_options(&o, "improviser", &[&[&["mesures"], &["mesure"], &["rythme"], &["octave"], &["instrument"], &["tempo"], &["graine"]]])?;
    // Sur une gamme, ou sur une grille d'accords.
    let (ton, accs): (Gamme, Vec<(Temps, Accord)>) = match a.first() {
        Some(v) if en_gamme(v).is_some() && !matches!(v, Value::Musique(m) if matches!(**m, Valeur::Morceau(_))) => (en_gamme(v).expect("gamme"), Vec::new()),
        Some(Value::Str(s)) => {
            let p = notation::lire_grille(s, &Options::default()).map_err(err)?;
            let ton = p.tonalite.clone().unwrap_or_else(|| {
                let mut h = [0.0; 12];
                for (_, acc) in &p.accords {
                    for n in acc.notes() {
                        h[n.classe() as usize] += 1.0;
                    }
                }
                let (tq, mineur, _) = analyse::tonalites_profil(&h)[0];
                analyse::gamme_de_classe(tq, mineur)
            });
            (ton, p.accords)
        }
        Some(v) => {
            let m = morceau_arg(a, 0, "improviser")?;
            let accs: Vec<(Temps, Accord)> = m.pistes.iter().flat_map(|p| p.accords.iter().cloned()).collect();
            let ton = m.tonalite.clone().or_else(|| analyse::tonalite(&m)).ok_or_else(|| err(format!("improviser : gamme ou grille attendue, reçu {}", montrer(v))))?;
            (ton, accs)
        }
        None => (gamme::lire("do majeur").expect("do"), Vec::new()),
    };
    let mesure = match opt(&o, &["mesure"]) {
        Some(v) => notation::lire_mesure(&v.to_display()).ok_or_else(|| err("improviser : mesure illisible"))?,
        None => (4, 4),
    };
    let temps_mesure = morceau::duree_mesure(mesure);
    let fin_grille = accs.last().map(|x| x.0 + temps_mesure).unwrap_or_default();
    let mesures = opt_nombre(&o, &["mesures"], if accs.is_empty() { 4.0 } else { morceau::reel(fin_grille / temps_mesure).ceil() }).clamp(1.0, 512.0) as i64;
    let fin = temps_mesure * mesures;
    let graine = opt(&o, &["graine"]).and_then(Value::to_int).map(|g| g as u64).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1));
    let mut alea = Alea(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let octave = opt(&o, &["octave"]).and_then(Value::to_int).map(octave_saisie).unwrap_or(hauteur::OCTAVE_DEFAUT);
    let echelle: Vec<Hauteur> = {
        let g = Gamme { tonique: ton.tonique.avec_octave(octave - 1), ..ton.clone() };
        g.notes_placees(3)
    };
    let rythme = opt(&o, &["rythme"]).map(|v| crate::jeu::couleur::normaliser_nom(&v.to_display())).unwrap_or_else(|| "varie".into());
    let durees: Vec<(Temps, f64)> = match rythme.as_str() {
        "simple" | "noires" => vec![(t_entier(1), 3.0), (t_entier(2), 1.0)],
        "rapide" | "croches" => vec![(t(1, 2), 4.0), (t(1, 4), 1.0), (t_entier(1), 1.0)],
        "lent" => vec![(t_entier(2), 2.0), (t_entier(1), 2.0), (t_entier(4), 0.5)],
        _ => vec![(t_entier(1), 3.0), (t(1, 2), 3.0), (t_entier(2), 1.0), (t(3, 2), 0.7), (t(1, 4), 0.4)],
    };
    // Départ près du milieu de l'échelle, sur la tonique.
    let mut i = echelle.len() / 3;
    while i < echelle.len() && echelle[i].classe() != ton.tonique.classe() {
        i += 1;
    }
    let mut i = i.min(echelle.len() - 1) as i64;
    let instr = match opt(&o, &["instrument"]) {
        Some(v) => instrument_arg(v, "improviser")?,
        None => instrument::defaut(),
    };
    let mut p = Piste::new(&instr.nom.clone(), instr);
    let mut pos = Temps::zero();
    let mut elan = 0i64;
    while pos < fin {
        let reste_mesure = temps_mesure - (pos % temps_mesure);
        let mut d = alea.choisir(&durees).min(reste_mesure);
        let derniere = pos + d >= fin;
        if derniere {
            d = fin - pos;
        }
        // Accord en cours : ses notes attirent la mélodie sur les temps forts.
        let accord = accs.iter().rev().find(|x| x.0 <= pos).map(|x| &x.1);
        let fort = (pos % t_entier(1)).is_zero();
        let mut choix: Vec<(i64, f64)> = Vec::new();
        for pas in -4i64..=4 {
            let j = i + pas;
            if j < 0 || j >= echelle.len() as i64 {
                continue;
            }
            let h = echelle[j as usize];
            let mut poids = match pas.abs() {
                0 => 0.6,
                1 => 3.0,
                2 => 2.0,
                3 => 0.8,
                _ => 0.4,
            };
            if pas.signum() == elan.signum() && pas != 0 {
                poids *= 1.4;
            }
            if let Some(acc) = accord {
                if acc.contient(&h) {
                    poids *= if fort { 3.0 } else { 1.5 };
                } else if fort {
                    poids *= 0.4;
                }
            }
            if derniere {
                poids *= if h.classe() == ton.tonique.classe() { 50.0 } else { 0.1 };
            }
            // Reste dans le milieu de l'échelle.
            let centre = echelle.len() as f64 / 2.0;
            poids *= (-((j as f64 - centre) / (echelle.len() as f64 / 2.5)).powi(2)).exp() + 0.1;
            choix.push((j, poids));
        }
        let j = alea.choisir(&choix);
        elan = j - i;
        i = j;
        // Un silence de temps en temps (respiration), jamais à la fin.
        if !derniere && alea.suivant() < 0.07 && !fort {
            pos += d;
            continue;
        }
        let force = if fort { 0.78 } else { 0.65 } + (alea.suivant() as f32 - 0.5) * 0.1;
        p.evenements.push(Evenement::new(pos, d, echelle[i as usize], force));
        pos += d;
    }
    let mut m = Morceau { mesure, tonalite: Some(ton), ..Morceau::default() };
    m.tempo = opt_nombre(&o, &["tempo"], 100.0);
    m.pistes.push(p);
    Ok(morceau_v(m))
}

// ─── Interprétation ──────────────────────────────────────────────────────

fn swing(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut m = morceau_arg(a, 0, "swing")?;
    let r = match a.get(1) {
        Some(v) => en_temps(v).filter(|r| *r > t(1, 2) && *r < t_entier(1)).ok_or_else(|| err("swing : proportion entre 1/2 et 1 (2/3 : swing ternaire)"))?,
        None => t(2, 3),
    };
    let demi = t(1, 2);
    for p in &mut m.pistes {
        for e in &mut p.evenements {
            let dans = e.debut % t_entier(1);
            if dans == demi {
                let fin = e.fin();
                e.debut = e.debut - demi + r;
                if fin > e.debut {
                    e.duree = fin - e.debut;
                }
            } else if dans.is_zero() && e.duree == demi {
                e.duree = r;
            }
        }
    }
    Ok(morceau_v(m))
}

fn humaniser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut m = morceau_arg(a, 0, "humaniser")?;
    let o = options(a, 1);
    verifier_options(&o, "humaniser", &[&[&["temps", "ecart"], &["force"], &["graine"]]])?;
    let ecart_t = opt_nombre(&o, &["temps", "ecart"], 0.02);
    let ecart_f = opt_nombre(&o, &["force"], 0.08) as f32;
    let graine = opt(&o, &["graine"]).and_then(Value::to_int).unwrap_or(7) as u64;
    let mut alea = Alea(graine.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
    for p in &mut m.pistes {
        for e in &mut p.evenements {
            let dt = (alea.suivant() - 0.5) * 2.0 * ecart_t;
            let nd = (morceau::reel(e.debut) + dt).max(0.0);
            e.debut = morceau::depuis_reel(nd);
            e.force = (e.force + (alea.suivant() as f32 - 0.5) * 2.0 * ecart_f).clamp(0.05, 1.0);
        }
        p.trier();
    }
    Ok(morceau_v(m))
}

fn canon(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "canon")?;
    let d = match a.get(1) {
        Some(v) => en_temps(v).filter(|d| *d > Temps::zero()).ok_or_else(|| err("canon : décalage en noires attendu"))?,
        None => morceau::duree_mesure(m.mesure) * 2,
    };
    let voix = a.get(2).and_then(Value::to_int).unwrap_or(2).clamp(2, 8);
    let ecart = match a.get(3) {
        Some(v) => Some(intervalle_arg(a, 3, "canon").map_err(|_| err(format!("canon : intervalle {} illisible", montrer(v))))?),
        None => None,
    };
    let mut r = m.clone();
    for k in 1..voix {
        let mut c = m.clone();
        c.decaler(d * k);
        if let Some(i) = ecart {
            c = c.transposer(&i.fois(k as i32));
        }
        for p in &mut c.pistes {
            p.nom = format!("{} (voix {})", p.nom, k + 1);
        }
        r = r.superposer(&c);
    }
    Ok(morceau_v(r))
}

// ─── Analyse ─────────────────────────────────────────────────────────────

fn ambitus(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "ambitus")?;
    Ok(match m.ambitus() {
        Some((x, y)) => liste(vec![note_v(x), note_v(y)]),
        None => Value::Null,
    })
}

fn tonalite(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(r) = a.first().and_then(morceau_ref) {
        if let Some(v) = a.get(1) {
            regler_attribut(&r, "tonalite", v.clone())?;
        }
        let m = match &*r {
            Valeur::Morceau(m) => m.verrou().clone(),
            _ => unreachable!(),
        };
        return Ok(m.tonalite.clone().or_else(|| analyse::tonalite(&m)).map(gamme_v).unwrap_or(Value::Null));
    }
    if let Some(Value::Str(s)) = a.first() {
        if gamme::lire(&s.replace('_', " ")).is_none() {
            // Un texte en notation : sa tonalité.
            let m = morceau_arg(a, 0, "tonalite")?;
            return Ok(analyse::tonalite(&m).map(gamme_v).unwrap_or(Value::Null));
        }
    }
    let _ = i;
    Ok(gamme_v(gamme_arg(a, 0, "tonalite")?))
}

fn analyser_morceau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "analyser_morceau")?;
    let ton = m.tonalite.clone().or_else(|| analyse::tonalite(&m));
    let h = analyse::histogramme(&m);
    let classement = analyse::tonalites_profil(&h);
    let candidates: Vec<Value> = classement.iter().take(3).map(|(tq, mineur, s)| liste(vec![gamme_v(analyse::gamme_de_classe(*tq, *mineur)), Value::Float((s * 1000.0).round() / 1000.0)])).collect();
    let accords: Vec<Value> = m.pistes.iter().flat_map(|p| p.accords.iter()).map(|(_, x)| accord_v(x.clone())).collect();
    let chiffres: Vec<Value> = match &ton {
        Some(g) => m.pistes.iter().flat_map(|p| p.accords.iter()).map(|(_, x)| Value::Str(super::harmonie::chiffrage(x, g))).collect(),
        None => Vec::new(),
    };
    Ok(dict(vec![
        ("tonalite", ton.map(gamme_v).unwrap_or(Value::Null)),
        ("tonalites_probables", liste(candidates)),
        ("tempo", nombre_v(m.tempo)),
        ("mesure", Value::Str(format!("{}/{}", m.mesure.0, m.mesure.1))),
        ("duree", Value::Float((m.duree_secondes() * 100.0).round() / 100.0)),
        ("mesures", Value::Int(m.nb_mesures() as i64)),
        ("notes", Value::Int(m.nb_notes() as i64)),
        ("ambitus", m.ambitus().map(|(x, y)| liste(vec![note_v(x), note_v(y)])).unwrap_or(Value::Null)),
        ("pistes", liste(m.pistes.iter().map(|p| Value::Str(p.nom.clone())).collect())),
        ("accords", liste(accords)),
        ("chiffrage", liste(chiffres)),
    ]))
}

fn notation_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = morceau_arg(a, 0, "notation")?;
    Ok(Value::Str(notation::ecrire(&m)))
}
