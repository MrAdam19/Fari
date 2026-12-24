//! Style entités-composants-systèmes (ECS).
//!
//! Une **entité** est un dict de composants (`{"pos": [10, 20], "vit": [50, 0]}`),
//! partagé : un système qui le modifie le modifie pour tous. Un **système**
//! est une fonction appelée pour chaque entité qui a tous les composants
//! demandés. Les requêtes lisent les dicts eux-mêmes : un composant ajouté par
//! `e["bouclier"] <- 3` est vu tout de suite.
//!
//! ```text
//! entite({"pos": [100, 100], "vit": [80, 0], "rayon": 10})
//! savir deplacer(e, dt):
//!     e["pos"] <- vec_ajouter(e["pos"], vec_multiplier(e["vit"], dt))
//! ci fine
//! systeme(["pos", "vit"], deplacer)
//! systeme(["pos", "rayon"], savir(e, dt): cercle(e["pos"][1], e["pos"][2], e["rayon"], "blanc"), "dessin")
//! in quant jeu_image():
//!     effacer("noir")
//!     systemes_jouer()
//! ci fine
//! ```

use crate::value::Verrou as _;
use std::cell::RefCell;
use std::collections::HashSet;

use super::monde::ident;
use super::{dict, liste};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

pub const NOMS: &[&str] = &[
    "entite", "entite_detruire", "entites", "entites_vider", "entite_vivante", "requete",
    "composant_ajouter", "composant_retirer", "a_composant",
    "systeme", "systemes_jouer", "systemes_vider",
];

struct Systeme {
    avec: Vec<String>,
    sans: Vec<String>,
    f: Value,
    dessin: bool,
    par_lot: bool,
}

#[derive(Default)]
struct Registre {
    entites: Vec<Value>,
    detruites: HashSet<usize>,
    systemes: Vec<Systeme>,
}

thread_local! {
    static REGISTRE: RefCell<Registre> = RefCell::new(Registre::default());
}

fn avec<R>(f: impl FnOnce(&mut Registre) -> R) -> R {
    REGISTRE.with(|r| f(&mut r.borrow_mut()))
}

pub fn reinitialiser() {
    avec(|r| *r = Registre::default());
}

fn noms(v: Option<&Value>, fonction: &str, line: usize) -> FariResult<Vec<String>> {
    match v {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Str(s)) => Ok(vec![s.clone()]),
        Some(Value::List(l)) => Ok(l.elements().iter().map(Value::to_display).collect()),
        Some(v) => Err(FariError::at(format!("{fonction} : liste de noms de composants attendue, reçu {}.", v.type_name()), line)),
    }
}

fn correspond(e: &Value, avec_: &[String], sans: &[String]) -> bool {
    let Value::Dict(d) = e else { return false };
    let d = d.0.verrou();
    avec_.iter().all(|c| d.contains_key(c)) && !sans.iter().any(|c| d.contains_key(c))
}

/// Entités vivantes ayant `avec` et pas `sans`.
fn selection(avec_: &[String], sans: &[String]) -> Vec<Value> {
    avec(|r| {
        let mortes = &r.detruites;
        r.entites.iter().filter(|e| !mortes.contains(&ident(e)) && correspond(e, avec_, sans)).cloned().collect()
    })
}

fn nettoyer() {
    avec(|r| {
        if !r.detruites.is_empty() {
            let mortes = std::mem::take(&mut r.detruites);
            r.entites.retain(|e| !mortes.contains(&ident(e)));
        }
    });
}

fn entite_arg(args: &[Value], fonction: &str, line: usize) -> FariResult<Value> {
    match args.first() {
        Some(e @ Value::Dict(_)) => Ok(e.clone()),
        _ => Err(FariError::at(format!("{fonction} : entité attendue (résultat de entite(...))."), line)),
    }
}

pub fn appeler(interp: &mut Interpreter, nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    match nom {
        "entite" => {
            let e = match args.first() {
                None | Some(Value::Null) => dict(vec![]),
                Some(Value::Dict(d)) => Value::Dict(d.clone()),
                Some(v) => return Err(FariError::at(format!("{nom}(composants) : dict attendu, reçu {}.", v.type_name()), line)),
            };
            avec(|r| {
                if !r.entites.iter().any(|x| ident(x) == ident(&e)) {
                    r.entites.push(e.clone());
                }
                r.detruites.remove(&ident(&e));
            });
            Ok(e)
        }
        "entite_detruire" => {
            let e = entite_arg(args, nom, line)?;
            avec(|r| r.detruites.insert(ident(&e)));
            Ok(Value::Null)
        }
        "entite_vivante" => {
            let e = entite_arg(args, nom, line)?;
            Ok(Value::Bool(avec(|r| !r.detruites.contains(&ident(&e)) && r.entites.iter().any(|x| ident(x) == ident(&e)))))
        }
        "entites" => {
            nettoyer();
            Ok(liste(avec(|r| r.entites.clone())))
        }
        "entites_vider" => {
            avec(|r| {
                r.entites.clear();
                r.detruites.clear();
            });
            Ok(Value::Null)
        }
        "requete" => {
            let a = noms(args.first(), nom, line)?;
            let s = noms(args.get(1), nom, line)?;
            Ok(liste(selection(&a, &s)))
        }
        "composant_ajouter" => {
            let e = entite_arg(args, nom, line)?;
            let c = args.get(1).map(Value::to_display).ok_or_else(|| FariError::at(format!("{nom}(entite, nom, valeur) : nom attendu."), line))?;
            let v = args.get(2).cloned().unwrap_or(Value::Bool(true));
            if let Value::Dict(d) = &e {
                d.0.verrou().insert(c, v);
            }
            Ok(e)
        }
        "composant_retirer" => {
            let e = entite_arg(args, nom, line)?;
            let c = args.get(1).map(Value::to_display).unwrap_or_default();
            if let Value::Dict(d) = &e {
                d.0.verrou().shift_remove(&c);
            }
            Ok(e)
        }
        "a_composant" => {
            let e = entite_arg(args, nom, line)?;
            let c = noms(args.get(1), nom, line)?;
            Ok(Value::Bool(correspond(&e, &c, &[])))
        }
        "systeme" => {
            // systeme(composants, fonction, phase="maj"|"dessin", options {"sans": […], "par_lot": vrai})
            let a = noms(args.first(), nom, line)?;
            let f = match args.get(1) {
                Some(f @ Value::Func(_)) => f.clone(),
                _ => return Err(FariError::at(format!("{nom}(composants, fonction) : fonction (entite, dt) attendue."), line)),
            };
            let phase = args.get(2).map(|v| super::couleur::normaliser_nom(&v.to_display())).unwrap_or_default();
            let o = super::options(args, 3, nom, line)?;
            let sans = noms(super::opt(&o, &["sans", "exclure"]), nom, line)?;
            let par_lot = super::opt_bool(&o, &["par_lot", "lot"], false);
            avec(|r| r.systemes.push(Systeme { avec: a, sans, f, dessin: phase.starts_with("dessin"), par_lot }));
            Ok(Value::Null)
        }
        "systemes_vider" => {
            avec(|r| r.systemes.clear());
            Ok(Value::Null)
        }
        "systemes_jouer" => {
            let dt = super::avec(|e| e.horloge.dt);
            let phases: &[bool] = match args.first().map(|v| super::couleur::normaliser_nom(&v.to_display())) {
                Some(p) if p.starts_with("dessin") => &[true],
                Some(p) if p.starts_with("maj") || p.starts_with("mise") => &[false],
                _ => &[false, true],
            };
            for &dessin in phases {
                let systemes: Vec<(Vec<String>, Vec<String>, Value, bool)> = avec(|r| r.systemes.iter().filter(|s| s.dessin == dessin)
                    .map(|s| (s.avec.clone(), s.sans.clone(), s.f.clone(), s.par_lot)).collect());
                for (a, s, f, par_lot) in systemes {
                    let ents = selection(&a, &s);
                    let args_dt = vec![Value::Float(dt)];
                    if par_lot {
                        let mut v = vec![liste(ents)];
                        v.extend(args_dt);
                        super::appeler_adapte(interp, &f, v, line)?;
                    } else {
                        for e in ents {
                            // Détruite par un système précédent pendant ce tour ?
                            if avec(|r| r.detruites.contains(&ident(&e))) {
                                continue;
                            }
                            let mut v = vec![e];
                            v.extend(args_dt.iter().cloned());
                            super::appeler_adapte(interp, &f, v, line)?;
                        }
                    }
                }
            }
            nettoyer();
            Ok(Value::Null)
        }
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}
