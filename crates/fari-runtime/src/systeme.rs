//! Hasard et système dans les programmes compilés : `aleatoire`,
//! `melanger`, `choisir`, les lois (`alea_normale`…), `aleatoire_graine`,
//! puis `attendre`, `arguments`, `sortir`, `erreur`, les variables
//! d'environnement… Mêmes règles et mêmes messages que l'interpréteur.
//!
//! Le générateur est celui de `fari_commun::hasard`, que l'interpréteur
//! emploie aussi : après `aleatoire_graine(n)`, un programme compilé tire la
//! même suite que le même programme interprété.

use std::cell::Cell;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;

use fari_abi::predefinie::Fonction;
use fari_abi::Valeur;
use fari_commun::environnement;
use fari_commun::hasard::Hasard;
use indexmap::IndexMap;

use crate::listes::Echec;
use crate::objets;
use crate::predefinies::{a_la_ligne, maths};
use crate::valeur::{self, vue, NUL, V};

type Resultat = Result<Valeur, Echec>;

thread_local! {
    static HASARD: Cell<Option<Hasard>> = const { Cell::new(None) };
}

/// Graine tirée du hasard du système (les clés aléatoires que la
/// bibliothèque standard donne à chaque table de hachage).
fn graine_du_systeme() -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(std::process::id() as u64);
    h.finish()
}

/// Applique `f` au générateur (semé par le système au premier tirage).
fn avec<R>(f: impl FnOnce(&mut Hasard) -> R) -> R {
    HASARD.with(|cellule| {
        let mut h = cellule.get().unwrap_or_else(|| Hasard::depuis_graine(graine_du_systeme()));
        let r = f(&mut h);
        cellule.set(Some(h));
        r
    })
}

/// Appelle une fonction du hasard ou du système.
///
/// # Safety
/// Des arguments valides.
pub unsafe fn appeler(fonction: Fonction, nom: &str, args: &[Valeur], ligne: usize) -> Resultat {
    let at = |m: &str| a_la_ligne(m, ligne);
    let premier = args.first().map(|v| vue(*v));
    let nombre_ou = |i: usize, defaut: f64| args.get(i).and_then(|v| vue(*v).en_nombre()).unwrap_or(defaut);
    match fonction {
        Fonction::Aleatoire => Ok(valeur::reel(avec(|h| h.reel()))),
        Fonction::AleatoireGraine => match premier {
            Some(V::Entier(n)) if args.len() == 1 => {
                HASARD.with(|h| h.set(Some(Hasard::depuis_graine(n as u64))));
                Ok(NUL)
            }
            _ => Err(at("aleatoire_graine(n) : un entier est attendu.")),
        },
        Fonction::AleatoireEntier => {
            let requis = || at("aleatoire_entier(): entiers requis.");
            let a = premier.and_then(|v| v.en_entier()).ok_or_else(requis)?;
            let b = args.get(1).and_then(|v| vue(*v).en_entier()).ok_or_else(requis)?;
            if a > b {
                return Err(at("aleatoire_entier(): a <= b requis."));
            }
            Ok(valeur::entier(avec(|h| h.entre(a, b))))
        }
        Fonction::Melanger => match premier {
            None => Err(at("melanger(): argument requis.")),
            Some(V::Liste(l)) => {
                let mut copie = objets::copies(l.elements());
                avec(|h| h.melanger(&mut copie));
                Ok(objets::liste(copie))
            }
            Some(_) => Err(at("melanger(): liste requise.")),
        },
        Fonction::Choisir => choisir(premier, ligne),
        Fonction::ChoisirPondere => {
            let Some(V::Liste(l)) = premier else {
                return Err(at("aleatoire_choix_pondere(): liste requise."));
            };
            let poids: Vec<f64> = match args.get(1).map(|v| vue(*v)) {
                Some(V::Liste(p)) => p.elements().iter().filter_map(|v| vue(*v).en_nombre()).collect(),
                _ => return choisir(premier, ligne),
            };
            let elements = l.elements();
            let total: f64 = poids.iter().sum();
            let mut r = avec(|h| h.reel()) * total;
            for (e, w) in elements.iter().zip(poids.iter()) {
                r -= w;
                if r <= 0.0 {
                    objets::retenir(*e);
                    return Ok(*e);
                }
            }
            match elements.last() {
                Some(e) => {
                    objets::retenir(*e);
                    Ok(*e)
                }
                None => Ok(NUL),
            }
        }
        Fonction::Echantillon => {
            let Some(V::Liste(l)) = premier else {
                return Err(at("aleatoire_echantillon(): liste requise."));
            };
            let n = args.get(1).and_then(|v| vue(*v).en_entier()).unwrap_or(1).max(0) as usize;
            let choisis = avec(|h| h.echantillon(l.elements(), n));
            Ok(objets::liste(objets::copies(&choisis)))
        }
        Fonction::AleatoireUniforme => {
            let (a, b) = (nombre_ou(0, 0.0), nombre_ou(1, 1.0));
            Ok(valeur::reel(a + (b - a) * avec(|h| h.reel())))
        }
        Fonction::AleatoireGaussien => {
            let (mu, sigma) = (nombre_ou(0, 0.0), nombre_ou(1, 1.0));
            Ok(valeur::reel(avec(|h| h.gaussien(mu, sigma))))
        }
        Fonction::AleatoireExponentiel => {
            let lambda = nombre_ou(0, 1.0);
            Ok(valeur::reel(avec(|h| h.exponentielle(lambda))))
        }
        // Lois du module de mathématiques : ses messages.
        Fonction::AleaUniforme => {
            let (bas, haut) = loi(|| Ok((reel_ou(args, 0, 0.0)?, reel_ou(args, 1, 1.0)?)), nom, ligne)?;
            tirages(args.get(2), nom, ligne, &mut || bas + (haut - bas) * avec(|h| h.reel()))
        }
        Fonction::AleaNormale => {
            let (mu, sigma) = loi(
                || {
                    let mu = reel_ou(args, 0, 0.0)?;
                    let sigma = reel_ou(args, 1, 1.0)?;
                    if sigma <= 0.0 {
                        return Err("l'écart type σ doit être strictement positif.".to_string());
                    }
                    Ok((mu, sigma))
                },
                nom,
                ligne,
            )?;
            tirages(args.get(2), nom, ligne, &mut || avec(|h| h.normale(mu, sigma)))
        }
        Fonction::AleaExponentielle => {
            let (lambda, _) = loi(
                || {
                    let l = reel_arg(args, 0, "λ")?;
                    if l <= 0.0 {
                        return Err("λ doit être strictement positif.".to_string());
                    }
                    Ok((l, 0.0))
                },
                nom,
                ligne,
            )?;
            tirages(args.get(1), nom, ligne, &mut || avec(|h| h.exponentielle(lambda)))
        }
        // Système.
        Fonction::Attendre => {
            let ms = premier.and_then(|v| v.en_entier()).unwrap_or(0);
            std::thread::sleep(std::time::Duration::from_millis(ms.max(0) as u64));
            Ok(NUL)
        }
        Fonction::Arguments => {
            // Comme un programme empaqueté : l'exécutable puis ses arguments.
            Ok(objets::liste(std::env::args().map(|a| objets::texte(&a)).collect()))
        }
        Fonction::Sortir => {
            let code = premier.and_then(|v| v.en_entier()).unwrap_or(0);
            let _ = std::io::stdout().flush();
            std::process::exit(code.clamp(0, 255) as i32)
        }
        Fonction::LeverErreur => Err(at(&premier.map(|v| v.afficher()).unwrap_or_default())),
        Fonction::VariableSysteme => {
            let nom = premier.map(|v| v.afficher()).unwrap_or_default();
            Ok(std::env::var(&nom).map(|v| objets::texte(&v)).unwrap_or(NUL))
        }
        Fonction::EnvContient => {
            let nom = premier.map(|v| v.afficher()).unwrap_or_default();
            Ok(valeur::booleen(std::env::var(&nom).is_ok()))
        }
        Fonction::EnvTout => {
            // Comme dans l'interpréteur, une variable qui n'est pas en
            // UTF-8 est laissée de côté (`variable_systeme` la rend nul).
            let entrees: IndexMap<String, Valeur> = std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, objets::texte(&v.into_string().ok()?))))
                .collect();
            Ok(objets::dict(entrees))
        }
        Fonction::EnvDefinir => {
            let cle = premier.map(|v| v.afficher()).ok_or_else(|| at("env_definir(): clé requise."))?;
            let val = args.get(1).map(|v| vue(*v).afficher()).unwrap_or_default();
            environnement::verifier("env_definir", &cle, Some(&val)).map_err(|m| at(&m))?;
            std::env::set_var(&cle, &val);
            Ok(NUL)
        }
        Fonction::EnvSupprimer => {
            let cle = premier.map(|v| v.afficher()).ok_or_else(|| at("env_supprimer(): clé requise."))?;
            environnement::verifier("env_supprimer", &cle, None).map_err(|m| at(&m))?;
            std::env::remove_var(&cle);
            Ok(NUL)
        }
        Fonction::SystemeOs => Ok(objets::texte(std::env::consts::OS)),
        Fonction::SystemeMachine => Ok(objets::texte(std::env::consts::ARCH)),
        Fonction::FariVersion => Ok(objets::texte(env!("CARGO_PKG_VERSION"))),
        Fonction::Horodatage => {
            let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
            Ok(valeur::entier(s as i64))
        }
        autre => Err(at(&format!("incohérence interne : {autre:?} n'est pas une fonction du hasard ou du système."))),
    }
}

/// `choisir(liste)`.
unsafe fn choisir(premier: Option<V>, ligne: usize) -> Resultat {
    match premier {
        None => Err(a_la_ligne("choisir(): argument requis.", ligne)),
        Some(V::Liste(l)) => {
            let elements = l.elements();
            if elements.is_empty() {
                return Err(a_la_ligne("choisir(): liste vide.", ligne));
            }
            let e = elements[avec(|h| h.sous(elements.len() as u64)) as usize];
            objets::retenir(e);
            Ok(e)
        }
        Some(_) => Err(a_la_ligne("choisir(): liste requise.", ligne)),
    }
}

/// Paramètres d'une loi, le message situé comme par le module de
/// mathématiques.
fn loi(f: impl FnOnce() -> Result<(f64, f64), String>, nom: &str, ligne: usize) -> Result<(f64, f64), Echec> {
    f().map_err(|m| maths(nom, m, ligne))
}

/// `api::reel` : `nul` vaut NaN.
unsafe fn reel_arg(args: &[Valeur], i: usize, quoi: &str) -> Result<f64, String> {
    let v = vue(*args.get(i).ok_or_else(|| format!("argument {} manquant ({quoi}).", i + 1))?);
    match v {
        V::Nul => Ok(f64::NAN),
        autre => autre
            .en_nombre()
            .ok_or_else(|| format!("argument {} : nombre réel attendu ({quoi}), reçu {}.", i + 1, autre.type_nom())),
    }
}

/// `api::reel_ou` : la valeur par défaut pour un argument absent ou `nul`.
unsafe fn reel_ou(args: &[Valeur], i: usize, defaut: f64) -> Result<f64, String> {
    match args.get(i).map(|v| vue(*v)) {
        None | Some(V::Nul) => Ok(defaut),
        Some(_) => reel_arg(args, i, "nombre"),
    }
}

/// `api::tirages` : un tirage, ou une liste de `n` tirages.
unsafe fn tirages(n: Option<&Valeur>, nom: &str, ligne: usize, f: &mut dyn FnMut() -> f64) -> Resultat {
    match n.and_then(|v| vue(*v).en_entier()) {
        None => Ok(valeur::reel(f())),
        Some(n) if (0..=50_000_000).contains(&n) => Ok(objets::liste((0..n).map(|_| valeur::reel(f())).collect())),
        Some(_) => Err(maths(nom, "nombre de tirages invalide.".to_string(), ligne)),
    }
}
