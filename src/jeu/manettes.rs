//! Manettes de jeu, lues directement dans le noyau Linux (evdev,
//! `/dev/input/event*`) : aucune bibliothèque à installer. Branchement et
//! débranchement à chaud, sticks avec zone morte, gâchettes analogiques,
//! croix, vibration (moteurs fort et faible).
//!
//! Les noms des boutons suivent la position (disposition Xbox) : `a` en bas,
//! `b` à droite, `x` à gauche, `y` en haut — avec leurs équivalents `sud`,
//! `est`, `ouest`, `nord` et PlayStation `croix`, `rond`, `carre`, `triangle`.
//!
//! Il faut le droit de lire `/dev/input/event*` (groupe `input`, ou session
//! locale avec systemd-logind, le cas habituel). `manette_simuler` crée une
//! manette virtuelle pour essayer un jeu sans manette.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fs::File;
use std::time::Instant;

use super::{liste, nombre_ou};
use crate::error::{FariError, FariResult};
use crate::value::Value;

#[cfg(target_os = "linux")]
#[path = "manettes_linux.rs"]
mod noyau;
// Ailleurs : aucune manette réelle, et `manette_diagnostic()` dit pourquoi. Les
// manettes simulées marchent partout.
#[cfg(any(test, not(target_os = "linux")))]
#[path = "manettes_absentes.rs"]
mod absentes;
#[cfg(not(target_os = "linux"))]
use absentes as noyau;

pub const NOMS: &[&str] = &[
    "manettes", "manette_connectee", "manette_nom", "manette_bouton", "manette_appuye", "manette_relache",
    "manette_boutons", "manette_axe", "manette_stick", "manette_vibrer", "manette_simuler", "manette_zone_morte",
    "manette_diagnostic",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Bouton {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    Select,
    Start,
    Guide,
    L3,
    R3,
    Haut,
    Bas,
    Gauche,
    Droite,
}

const TOUS: [Bouton; 17] = [
    Bouton::A, Bouton::B, Bouton::X, Bouton::Y, Bouton::Lb, Bouton::Rb, Bouton::Lt, Bouton::Rt, Bouton::Select,
    Bouton::Start, Bouton::Guide, Bouton::L3, Bouton::R3, Bouton::Haut, Bouton::Bas, Bouton::Gauche, Bouton::Droite,
];

fn nom_bouton(b: Bouton) -> &'static str {
    match b {
        Bouton::A => "a",
        Bouton::B => "b",
        Bouton::X => "x",
        Bouton::Y => "y",
        Bouton::Lb => "lb",
        Bouton::Rb => "rb",
        Bouton::Lt => "lt",
        Bouton::Rt => "rt",
        Bouton::Select => "select",
        Bouton::Start => "start",
        Bouton::Guide => "guide",
        Bouton::L3 => "l3",
        Bouton::R3 => "r3",
        Bouton::Haut => "haut",
        Bouton::Bas => "bas",
        Bouton::Gauche => "gauche",
        Bouton::Droite => "droite",
    }
}

fn bouton(nom: &str) -> Option<Bouton> {
    Some(match super::couleur::normaliser_nom(nom).as_str() {
        "a" | "sud" | "croix" | "cross" | "south" => Bouton::A,
        "b" | "est" | "rond" | "cercle" | "circle" | "east" => Bouton::B,
        "x" | "ouest" | "carre" | "square" | "west" => Bouton::X,
        "y" | "nord" | "triangle" | "north" => Bouton::Y,
        "lb" | "l1" | "l" | "epaule_gauche" | "bouton_gauche" => Bouton::Lb,
        "rb" | "r1" | "r" | "epaule_droite" | "bouton_droit" => Bouton::Rb,
        "lt" | "l2" | "zl" | "gachette_gauche" => Bouton::Lt,
        "rt" | "r2" | "zr" | "gachette_droite" => Bouton::Rt,
        "select" | "retour" | "back" | "partage" | "share" | "moins" | "vue" | "view" => Bouton::Select,
        "start" | "menu" | "options" | "plus" | "pause" => Bouton::Start,
        "guide" | "accueil" | "home" | "ps" | "xbox" | "mode" => Bouton::Guide,
        "l3" | "stick_gauche" | "clic_gauche" | "thumbl" => Bouton::L3,
        "r3" | "stick_droit" | "clic_droit" | "thumbr" => Bouton::R3,
        "haut" | "croix_haut" | "up" => Bouton::Haut,
        "bas" | "croix_bas" | "down" => Bouton::Bas,
        "gauche" | "croix_gauche" | "left" => Bouton::Gauche,
        "droite" | "croix_droite" | "right" => Bouton::Droite,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Axe {
    GaucheX,
    GaucheY,
    DroiteX,
    DroiteY,
    GachetteG,
    GachetteD,
    CroixX,
    CroixY,
}

fn axe(nom: &str) -> Option<Axe> {
    Some(match super::couleur::normaliser_nom(nom).as_str() {
        "gauche_x" | "stick_gauche_x" | "lx" => Axe::GaucheX,
        "gauche_y" | "stick_gauche_y" | "ly" => Axe::GaucheY,
        "droite_x" | "droit_x" | "stick_droit_x" | "rx" => Axe::DroiteX,
        "droite_y" | "droit_y" | "stick_droit_y" | "ry" => Axe::DroiteY,
        "gachette_gauche" | "lt" | "l2" | "zl" => Axe::GachetteG,
        "gachette_droite" | "rt" | "r2" | "zr" => Axe::GachetteD,
        "croix_x" | "dpad_x" => Axe::CroixX,
        "croix_y" | "dpad_y" => Axe::CroixY,
        _ => return None,
    })
}

fn indice_axe(a: Axe) -> usize {
    a as usize
}

#[derive(Clone, Copy, Default)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Plage {
    min: i32,
    max: i32,
}

// Une manette simulée ne lit ni fichier ni plage : seul le code Linux s'en sert.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Manette {
    fichier: Option<File>,
    chemin: String,
    nom: String,
    plages: Vec<Option<Plage>>,
    boutons: HashSet<Bouton>,
    /// Boutons tenus par la croix analogique (chapeau) ou les gâchettes.
    derives: HashSet<Bouton>,
    prec: HashSet<Bouton>,
    axes: [f64; 8],
    effet: Option<i16>,
    vibre: bool,
}

impl Manette {
    fn tenus(&self) -> HashSet<Bouton> {
        self.boutons.union(&self.derives).copied().collect()
    }
}

struct Etat {
    manettes: Vec<Option<Manette>>,
    dernier_examen: Option<Instant>,
    zone_morte: f64,
    refus: Option<String>,
}

thread_local! {
    static ETAT: RefCell<Etat> = const { RefCell::new(Etat { manettes: Vec::new(), dernier_examen: None, zone_morte: 0.15, refus: None }) };
}

/// Croix analogique et gâchettes vues aussi comme boutons.
fn deriver(m: &mut Manette) {
    m.derives.clear();
    let a = m.axes;
    let paires = [
        (a[indice_axe(Axe::CroixY)] < -0.5, Bouton::Haut),
        (a[indice_axe(Axe::CroixY)] > 0.5, Bouton::Bas),
        (a[indice_axe(Axe::CroixX)] < -0.5, Bouton::Gauche),
        (a[indice_axe(Axe::CroixX)] > 0.5, Bouton::Droite),
        (a[indice_axe(Axe::GachetteG)] > 0.5, Bouton::Lt),
        (a[indice_axe(Axe::GachetteD)] > 0.5, Bouton::Rt),
    ];
    for (oui, b) in paires {
        if oui {
            m.derives.insert(b);
        }
    }
}

/// Une fois par image (`jeu_image`) : nouveaux états, branchements.
pub fn mettre_a_jour() {
    ETAT.with(|e| {
        let mut e = e.borrow_mut();
        if e.dernier_examen.is_none_or(|t| t.elapsed().as_secs_f32() > 1.0) {
            noyau::examiner(&mut e);
        }
        for place in e.manettes.iter_mut() {
            let Some(m) = place else { continue };
            m.prec = m.tenus();
            if !noyau::lire(m) {
                *place = None;
                continue;
            }
            deriver(m);
        }
    });
}

fn premiere_fois(e: &mut Etat) {
    if e.dernier_examen.is_none() {
        noyau::examiner(e);
        for m in e.manettes.iter_mut().flatten() {
            noyau::lire(m);
            deriver(m);
            m.prec = m.tenus();
        }
    }
}

/// Manette virtuelle nᵒ `n` (`manette_simuler`).
fn simulee(n: usize) -> Manette {
    Manette {
        fichier: None, chemin: format!("virtuelle:{n}"), nom: "Manette simulée".into(), plages: Vec::new(),
        boutons: HashSet::new(), derives: HashSet::new(), prec: HashSet::new(), axes: [0.0; 8], effet: None, vibre: false,
    }
}

fn numero(args: &[Value], i: usize) -> usize {
    (nombre_ou(args, i, 1.0).max(1.0) as usize) - 1
}

pub fn appeler(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    ETAT.with(|e| {
        let mut e = e.borrow_mut();
        premiere_fois(&mut e);
        let zm = e.zone_morte;
        let err_bouton = |v: &Value| FariError::at(format!("{nom} : bouton « {} » inconnu — a, b, x, y, lb, rb, lt, rt, select, start, guide, l3, r3, haut, bas, gauche, droite.", v.to_display()), line);
        let err_axe = |v: &Value| FariError::at(format!("{nom} : axe « {} » inconnu — gauche_x, gauche_y, droite_x, droite_y, gachette_gauche, gachette_droite, croix_x, croix_y.", v.to_display()), line);
        match nom {
            "manette_diagnostic" => Ok(match diagnostic_de(&e) {
                Some(t) => Value::Str(t),
                None => Value::Null,
            }),
            "manettes" => Ok(liste(e.manettes.iter().enumerate().filter(|(_, m)| m.is_some()).map(|(i, _)| Value::Int(i as i64 + 1)).collect())),
            "manette_connectee" => Ok(Value::Bool(e.manettes.get(numero(args, 0)).is_some_and(Option::is_some))),
            "manette_nom" => Ok(e.manettes.get(numero(args, 0)).and_then(|m| m.as_ref()).map(|m| Value::Str(m.nom.clone())).unwrap_or(Value::Null)),
            "manette_bouton" | "manette_appuye" | "manette_relache" => {
                let v = args.first().cloned().unwrap_or(Value::Null);
                let b = bouton(&v.to_display()).ok_or_else(|| err_bouton(&v))?;
                let Some(Some(m)) = e.manettes.get(numero(args, 1)) else { return Ok(Value::Bool(false)) };
                let t = m.tenus();
                Ok(Value::Bool(match nom {
                    "manette_bouton" => t.contains(&b),
                    "manette_appuye" => t.contains(&b) && !m.prec.contains(&b),
                    _ => !t.contains(&b) && m.prec.contains(&b),
                }))
            }
            "manette_boutons" => {
                let Some(Some(m)) = e.manettes.get(numero(args, 0)) else { return Ok(liste(vec![])) };
                let t = m.tenus();
                Ok(liste(TOUS.iter().filter(|b| t.contains(b)).map(|b| Value::Str(nom_bouton(*b).into())).collect()))
            }
            "manette_axe" => {
                let v = args.first().cloned().unwrap_or(Value::Null);
                let a = axe(&v.to_display()).ok_or_else(|| err_axe(&v))?;
                let Some(Some(m)) = e.manettes.get(numero(args, 1)) else { return Ok(Value::Float(0.0)) };
                let x = m.axes[indice_axe(a)];
                let x = match a {
                    Axe::GachetteG | Axe::GachetteD | Axe::CroixX | Axe::CroixY => x,
                    _ if x.abs() < zm => 0.0,
                    _ => x.signum() * (x.abs() - zm) / (1.0 - zm),
                };
                Ok(Value::Float(x))
            }
            "manette_stick" => {
                // manette_stick("gauche"|"droite", n) → [x, y], zone morte ronde.
                let cote = super::couleur::normaliser_nom(&args.first().map(Value::to_display).unwrap_or_else(|| "gauche".into()));
                let (ax, ay) = match cote.as_str() {
                    "gauche" | "g" | "left" => (Axe::GaucheX, Axe::GaucheY),
                    "droite" | "droit" | "d" | "right" => (Axe::DroiteX, Axe::DroiteY),
                    "croix" | "dpad" => (Axe::CroixX, Axe::CroixY),
                    _ => return Err(FariError::at(format!("{nom} : « gauche », « droite » ou « croix » attendu."), line)),
                };
                let Some(Some(m)) = e.manettes.get(numero(args, 1)) else { return Ok(liste(vec![Value::Float(0.0), Value::Float(0.0)])) };
                let (x, y) = (m.axes[indice_axe(ax)], m.axes[indice_axe(ay)]);
                let l = (x * x + y * y).sqrt();
                let (x, y) = if ax == Axe::CroixX {
                    (x, y)
                } else if l < zm {
                    (0.0, 0.0)
                } else {
                    let k = ((l - zm) / (1.0 - zm)).min(1.0) / l;
                    (x * k, y * k)
                };
                Ok(liste(vec![Value::Float(x), Value::Float(y)]))
            }
            "manette_zone_morte" => {
                if let Some(z) = args.first().and_then(Value::to_number) {
                    e.zone_morte = z.clamp(0.0, 0.9);
                }
                Ok(Value::Float(e.zone_morte))
            }
            "manette_vibrer" => {
                // manette_vibrer(force=0.5, duree=0.2, n=1, force_faible=force) → vrai si la manette vibre.
                let fort = nombre_ou(args, 0, 0.5) as f32;
                let duree = nombre_ou(args, 1, 0.2) as f32;
                let faible = nombre_ou(args, 3, fort as f64) as f32;
                let Some(Some(m)) = e.manettes.get_mut(numero(args, 2)) else { return Ok(Value::Bool(false)) };
                Ok(Value::Bool(noyau::vibrer(m, fort, faible, duree)))
            }
            "manette_simuler" => {
                // manette_simuler(bouton_ou_axe, valeur, n=1) : manette virtuelle (tests, démos).
                let n = numero(args, 2);
                while e.manettes.len() <= n {
                    e.manettes.push(None);
                }
                let m = e.manettes[n].get_or_insert_with(|| simulee(n + 1));
                let quoi = args.first().cloned().unwrap_or(Value::Null);
                let valeur = args.get(1).cloned().unwrap_or(Value::Bool(true));
                if let Some(a) = axe(&quoi.to_display()).filter(|_| valeur.to_number().is_some() && !matches!(valeur, Value::Bool(_))) {
                    m.axes[indice_axe(a)] = valeur.to_number().unwrap_or(0.0).clamp(-1.0, 1.0);
                    deriver(m);
                } else if let Some(b) = bouton(&quoi.to_display()) {
                    if valeur.is_truthy() {
                        m.boutons.insert(b);
                    } else {
                        m.boutons.remove(&b);
                    }
                } else if matches!(quoi, Value::Null) || quoi.to_display() == "debrancher" {
                    e.manettes[n] = None;
                } else {
                    return Err(err_bouton(&quoi));
                }
                Ok(Value::Null)
            }
            _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
        }
    })
}

/// Pourquoi aucune manette n'est lisible (`manette_diagnostic()`), ou rien si
/// au moins une est branchée.
fn diagnostic_de(e: &Etat) -> Option<String> {
    if e.manettes.iter().any(Option::is_some) {
        return None;
    }
    if let Some(r) = &e.refus {
        return Some(r.clone());
    }
    if !std::path::Path::new("/dev/input").is_dir() {
        return Some("/dev/input est absent : ce système ne donne pas accès aux périphériques d'entrée".into());
    }
    Some("aucune manette trouvée dans /dev/input (branchée et allumée ?)".into())
}

#[cfg(test)]
mod tests {
    use super::*;


    /// La version des autres systèmes, essayée aussi sous Linux.
    #[test]
    fn ailleurs_que_sous_linux() {
        let mut e = Etat { manettes: Vec::new(), dernier_examen: None, zone_morte: 0.15, refus: None };
        absentes::examiner(&mut e);
        assert!(e.dernier_examen.is_some() && e.manettes.is_empty());
        let d = diagnostic_de(&e).unwrap();
        assert!(d.starts_with("manettes : pas disponible sur ce système ("), "{d}");
        // Une manette simulée marche partout, sans vibrer.
        let mut m = simulee(1);
        assert!(absentes::lire(&mut m));
        assert!(!absentes::vibrer(&mut m, 1.0, 1.0, 0.1));
        e.manettes.push(Some(m));
        assert_eq!(diagnostic_de(&e), None);
    }

    #[test]
    fn noms() {
        assert_eq!(bouton("Croix"), Some(Bouton::A));
        assert_eq!(bouton("L1"), Some(Bouton::Lb));
        assert_eq!(bouton("gâchette droite"), Some(Bouton::Rt));
        assert_eq!(axe("droite_y"), Some(Axe::DroiteY));
    }
}
