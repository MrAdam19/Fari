//! Musique : théorie (notes, intervalles, accords, gammes, harmonie),
//! composition, synthèse, fichiers, partitions, jeu en direct.
//!
//! Les valeurs musicales sont des `Value::Musique` (voir `valeur.rs`) ; les
//! fonctions Fari sont dans les tables `api*.rs`, appelées avant les autres
//! fonctions prédéfinies (voir `intercepter`).

pub mod accord;
pub mod analyse;
pub mod api;
pub mod api_audio;
pub mod api_morceau;
pub mod api_son;
pub mod audio;
pub mod clavier;
pub mod direct;
pub mod ecriture;
pub mod fichiers;
pub mod formats;
pub mod gamme;
pub mod harmonie;
pub mod hauteur;
pub mod intervalle;
pub mod micro;
pub mod midi;
pub mod midi_entree;
pub mod morceau;
pub mod notation;
pub mod partition;
pub mod reglages;
pub mod synthe;
pub mod valeur;
pub mod volume;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

pub use valeur::{egal, inferieur, operer, Valeur};

/// Nombre sans « .0 » inutile : 20 → « 20 », 12.5 → « 12.5 ».
pub fn fmt_nombre(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{x}") }
}

pub(crate) type Api = fn(&mut Interpreter, &[Value]) -> FariResult<Value>;

/// Quand une fonction de ce module prend la main sur un nom existant.
#[derive(Clone, Copy)]
pub(crate) enum Quand {
    Toujours,
    Si(fn(&[Value]) -> bool),
}

fn table() -> &'static HashMap<&'static str, (Api, Quand)> {
    static T: OnceLock<HashMap<&'static str, (Api, Quand)>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = HashMap::new();
        for (noms, f, q) in api::TABLE.iter().chain(api_morceau::TABLE).chain(api_son::TABLE).chain(api_audio::TABLE).chain(partition::TABLE).chain(micro::TABLE).chain(midi_entree::TABLE).chain(clavier::TABLE) {
            for n in *noms {
                t.insert(*n, (*f, *q));
            }
        }
        t
    })
}

/// Appel d'une fonction musicale : `None` si ce module ne la prend pas.
pub fn intercepter(interp: &mut Interpreter, nom: &str, args: &[Value], line: usize) -> Option<FariResult<Value>> {
    let (f, quand) = table().get(nom)?;
    let prendre = match quand {
        Quand::Toujours => true,
        Quand::Si(c) => c(args),
    };
    if !prendre {
        return None;
    }
    Some(f(interp, args).map_err(|e| situer(e, nom, line)))
}

fn situer(mut e: FariError, nom: &str, line: usize) -> FariError {
    if e.line.is_none() && line > 0 {
        e.line = Some(line);
    }
    let court = nom.trim_start_matches("direct_");
    if !e.message.starts_with(nom) && !e.message.starts_with(court) && !e.message.contains(" : ") {
        e.message = format!("{nom} : {}", e.message);
    }
    e
}

/// Méthode sur une valeur musicale : `x.f(a, b)` vaut `f(x, a, b)`.
pub fn methode(interp: &mut Interpreter, obj: Value, nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let est_direct = matches!(&obj, Value::Musique(m) if matches!(**m, Valeur::Direct(_)));
    let nom_fn: String = match nom {
        "copie" | "copier" | "clone" => {
            if let Value::Musique(m) = &obj {
                return Ok(valeur::copie(m));
            }
            nom.to_string()
        }
        "appuyer" | "relacher" | "jouer" | "pedale" | "tout_relacher" | "enregistrement" | "effacer" | "fermer" if est_direct => format!("direct_{nom}"),
        "ajouter" => "ajouter_note".into(),
        "piste_ajouter" => "ajouter_piste".into(),
        "texte" | "en_texte" => "notation".into(),
        "son" => "son_de".into(),
        "analyser" => "analyser_morceau".into(),
        "midi" if matches!(&obj, Value::Musique(m) if matches!(**m, Valeur::Note(_))) => "midi".into(),
        autre => autre.to_string(),
    };
    let mut tous = vec![obj.clone()];
    tous.extend(args);
    if let Some((f, _)) = table().get(nom_fn.as_str()) {
        return f(interp, &tous).map_err(|e| situer(e, &nom_fn, line));
    }
    let type_nom = obj.type_name();
    let proposition = crate::error::suggest(nom, table().keys().copied());
    let mut e = FariError::at(format!("Méthode '.{nom}()' indisponible sur '{type_nom}'."), line);
    if let Some(p) = proposition {
        e = e.with_hint(format!("Vouliez-vous dire '.{p}()' ?"));
    }
    Err(e)
}

/// Noms des fonctions musicales (complétion, `noms()` des prédéfinies).
pub fn noms() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = table().keys().copied().filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect();
    v.sort_unstable();
    v
}
