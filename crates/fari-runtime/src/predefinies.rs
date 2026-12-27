//! Fonctions prédéfinies des programmes compilés : les règles de
//! l'interpréteur (`builtins::call` et, avant lui, les fonctions
//! mathématiques qui prennent certains arguments : `abs`, `est_entier`,
//! `est_nombre`, `entier` d'un entier sans limite, `reel` avec un entier
//! sans limite), reprises pour les valeurs d'un programme compilé. Les
//! calculs sur les textes et les encodages sont ceux de `fari-commun`,
//! partagés avec l'interpréteur.
//!
//! Les arguments sont empruntés ; la valeur rendue appartient à l'appelant.

use std::io::{BufRead, Write};

use fari_abi::predefinie::{Fonction, NOMS};
use fari_abi::Valeur;
use fari_commun::encodage::{self, Encodage};
use indexmap::IndexMap;
use num_bigint::BigInt;
use num_traits::Signed;

use crate::listes::Echec;
use crate::objets;
use crate::operations;
use crate::valeur::{self, vue, NUL, V};

type Resultat = Result<Valeur, Echec>;

/// Erreur située à la ligne de l'appel (`FariError::at`).
pub(crate) fn a_la_ligne(message: impl Into<String>, ligne: usize) -> Echec {
    Echec { message: message.into(), ligne: Some(ligne), indice: None }
}

/// Prédéfinie qui rappelle une fonction (voir `fonctionnelles`) :
/// `filtrer`, `reduire`… et `trier(l, f)`, qui est `trier_par`.
///
/// # Safety
/// Des arguments valides ; `numero` vient du compilateur.
pub unsafe fn fonctionnelle(numero: u64, args: &[Valeur]) -> Option<Fonction> {
    use Fonction::*;
    match NOMS[numero as usize].1 {
        Trier if args.get(1).is_some_and(|f| f.etiquette == fari_abi::etiquette::FONCTION) => Some(TrierPar),
        f @ (Filtrer | Cartographier | Reduire | Partition | TrierPar | PrendreTantQue | GrouperPar | CompterSi | Tout
        | Aucun | Certains | Memoiser | SiAlors | RepeterAppliquer | Composer | Currifier) => Some(f),
        _ => None,
    }
}

/// Appelle la fonction prédéfinie de numéro `numero` (dans [`NOMS`]) ;
/// celles qui rappellent une fonction passent par `fonctionnelles`.
///
/// # Safety
/// Des arguments valides ; `numero` vient du compilateur.
pub unsafe fn appeler(numero: u64, args: &[Valeur], ligne: usize) -> Resultat {
    let (nom, fonction) = NOMS[numero as usize];
    let premier = args.first().map(|v| vue(*v));
    let at = |m: String| a_la_ligne(m, ligne);
    match fonction {
        Fonction::Longueur => {
            let v = premier.ok_or_else(|| at("longueur(): argument requis.".into()))?;
            let n = match v {
                V::Texte(s) => s.chars().count(),
                V::Liste(l) => l.elements().len(),
                V::Dict(d) => d.entrees().len(),
                _ => return Err(at(format!("longueur(): '{}' n'a pas de longueur.", v.type_nom()))),
            };
            Ok(valeur::entier(n as i64))
        }
        Fonction::Type => Ok(objets::texte(premier.unwrap_or(V::Nul).type_nom())),
        Fonction::Texte => Ok(objets::texte(&premier.unwrap_or(V::Nul).afficher())),
        Fonction::Entier => entier(premier, ligne),
        Fonction::Reel => reel(nom, args, ligne),
        Fonction::Abs => {
            let v = args.first().ok_or_else(|| maths(nom, "argument 1 manquant (x).".into(), ligne))?;
            absolu(*v).map_err(|m| maths(nom, m, ligne))
        }
        Fonction::Min | Fonction::Max => {
            let elements: Vec<Valeur> = match (args.len(), premier) {
                (1, Some(V::Liste(l))) => l.elements().clone(),
                _ => args.to_vec(),
            };
            let garder_premier = |a: Valeur, b: Valeur| {
                // `min` garde `a` si a < b ; `max` si b < a ; une
                // comparaison impossible garde `b`, comme l'interpréteur.
                let (x, y) = if fonction == Fonction::Min { (a, b) } else { (b, a) };
                matches!(operations::inferieur(vue(x), vue(y)), Ok(true))
            };
            let choisi = elements.into_iter().reduce(|a, b| if garder_premier(a, b) { a } else { b });
            match choisi {
                Some(v) => {
                    objets::retenir(v);
                    Ok(v)
                }
                None => Err(at(format!("{}(): séquence vide.", if fonction == Fonction::Min { "min" } else { "max" }))),
            }
        }
        // `somme(f, a, b)` : une série, du module de mathématiques.
        Fonction::Somme if matches!(premier, Some(V::Fonction(_))) => Err(at(
            "la fonction « somme » d'une fonction (série du module de mathématiques) : pas encore prise en charge par \
             les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »)."
                .into(),
        )),
        Fonction::Somme => {
            let elements: Vec<Valeur> = match premier {
                Some(V::Liste(l)) => l.elements().clone(),
                _ => args.to_vec(),
            };
            let mut somme = valeur::entier(0);
            for v in elements {
                let r = operations::ajouter(vue(somme), vue(v));
                objets::relacher(somme);
                somme = r.map_err(Echec::from)?;
            }
            Ok(somme)
        }
        Fonction::Trier => match premier {
            None => Err(at("trier(): argument requis.".into())),
            Some(V::Liste(l)) => {
                let copie = objets::copies(l.elements());
                match fari_commun::tri::trier(copie.clone(), &mut |a: &Valeur, b: &Valeur| operations::inferieur(vue(*a), vue(*b))) {
                    Ok(triee) => Ok(objets::liste(triee)),
                    Err(m) => {
                        for v in copie {
                            objets::relacher(v);
                        }
                        Err(at(m))
                    }
                }
            }
            Some(_) => Err(at("trier(): liste requise.".into())),
        },
        Fonction::Inverser => match premier {
            None => Err(at("inverser(): argument requis.".into())),
            Some(V::Liste(l)) => {
                let mut copie = objets::copies(l.elements());
                copie.reverse();
                Ok(objets::liste(copie))
            }
            Some(V::Texte(s)) => Ok(objets::texte(&s.chars().rev().collect::<String>())),
            Some(_) => Err(at("inverser(): liste ou texte requis.".into())),
        },
        Fonction::Joindre => {
            let Some(V::Liste(l)) = premier else {
                return Err(at("joindre(): liste requise.".into()));
            };
            let morceaux: Vec<String> = l.elements().iter().map(|v| vue(*v).afficher()).collect();
            let separateur = args.get(1).map(|v| vue(*v).afficher()).unwrap_or_default();
            Ok(objets::texte(&morceaux.join(&separateur)))
        }
        Fonction::Diviser => {
            let s = texte_arg(args, 0, "diviser", ligne)?;
            let separateur = args.get(1).map(|v| vue(*v)).filter(|v| !matches!(v, V::Nul)).map(|v| v.afficher());
            let maximum = args.get(2).and_then(|v| vue(*v).en_entier());
            let morceaux = fari_commun::texte::morceaux(&s, separateur.as_deref(), maximum);
            Ok(objets::liste(morceaux.iter().map(|m| objets::texte(m)).collect()))
        }
        Fonction::Majuscules => Ok(objets::texte(&texte_arg(args, 0, "majuscules", ligne)?.to_uppercase())),
        Fonction::Minuscules => Ok(objets::texte(&texte_arg(args, 0, "minuscules", ligne)?.to_lowercase())),
        Fonction::Remplacer => {
            let s = texte_arg(args, 0, "remplacer", ligne)?;
            let ancien = texte_arg(args, 1, "remplacer", ligne)?;
            let nouveau = texte_arg(args, 2, "remplacer", ligne)?;
            let nombre = args.get(3).map(|v| vue(*v)).filter(|v| !matches!(v, V::Nul)).and_then(|v| v.en_entier());
            Ok(objets::texte(&fari_commun::texte::remplacer(&s, &ancien, &nouveau, nombre)))
        }
        Fonction::Intervalle => intervalle(nom, args, ligne),
        Fonction::CopieProfonde => Ok(copie_profonde(args.first().copied().unwrap_or(NUL), &mut Vec::new())),
        Fonction::EstNeant => Ok(valeur::booleen(matches!(premier, None | Some(V::Nul)))),
        Fonction::EstEntier => Ok(valeur::booleen(matches!(premier, Some(V::Entier(_) | V::Grand(_))))),
        Fonction::EstReel => Ok(valeur::booleen(matches!(premier, Some(V::Reel(_))))),
        Fonction::EstTexte => Ok(valeur::booleen(matches!(premier, Some(V::Texte(_))))),
        Fonction::EstListe => Ok(valeur::booleen(matches!(premier, Some(V::Liste(_))))),
        Fonction::EstDict => Ok(valeur::booleen(matches!(premier, Some(V::Dict(_))))),
        Fonction::EstBool => Ok(valeur::booleen(matches!(premier, Some(V::Bool(_))))),
        Fonction::EstNombre => Ok(valeur::booleen(matches!(premier, Some(V::Entier(_) | V::Grand(_) | V::Reel(_))))),
        Fonction::EstPair => Ok(valeur::booleen(entier_arg(args, 0, nom, ligne)? % 2 == 0)),
        Fonction::EstImpair => Ok(valeur::booleen(entier_arg(args, 0, nom, ligne)? % 2 != 0)),
        Fonction::EstPositif => Ok(valeur::booleen(nombre_arg(args, 0, nom, ligne)? > 0.0)),
        Fonction::EstNegatif => Ok(valeur::booleen(nombre_arg(args, 0, nom, ligne)? < 0.0)),
        Fonction::EstMersenne => {
            let n = entier_arg(args, 0, nom, ligne)?;
            Ok(valeur::booleen(n >= 1 && n & n.wrapping_add(1) == 0))
        }
        Fonction::EstAnneeBissextile => {
            let a = entier_arg(args, 0, nom, ligne)?;
            Ok(valeur::booleen((a % 4 == 0 && a % 100 != 0) || a % 400 == 0))
        }
        Fonction::EstGenreTexte => {
            let s = texte_arg(args, 0, nom, ligne)?;
            let oui = fari_commun::texte::est_genre(nom, &s).unwrap_or_else(|| unreachable!("est_genre({nom})"));
            Ok(valeur::booleen(oui))
        }
        Fonction::Entree => {
            if let Some(invite) = premier {
                let mut sortie = std::io::stdout().lock();
                let _ = sortie.write_all(invite.afficher().as_bytes());
                let _ = sortie.flush();
            }
            let mut ligne_lue = String::new();
            std::io::stdin().lock().read_line(&mut ligne_lue).map_err(|e| Echec::from(e.to_string()))?;
            Ok(objets::texte(ligne_lue.trim_end_matches('\n').trim_end_matches('\r')))
        }
        Fonction::Lire => {
            let chemin = texte_arg(args, 0, "lire", ligne)?;
            let enc = encodage_arg(args.get(1), "lire", ligne)?;
            let octets = std::fs::read(&chemin).map_err(|e| at(format!("lire '{chemin}': {e}")))?;
            match encodage::decoder(&octets, enc, true) {
                Ok(s) => Ok(objets::texte(&s)),
                Err(position) => {
                    let m = format!("lire '{chemin}' : le fichier n'est pas en {} (octet {position} invalide).", enc.nom().to_uppercase());
                    Err(if enc == Encodage::Utf8 {
                        at(m).avec_indice("lire(chemin, \"windows-1252\") ou lire(chemin, \"latin-1\") pour un fichier écrit sous Windows ou en latin-1, ou octets_vers_texte(lire_octets(chemin)) pour remplacer les octets invalides par « � ».")
                    } else {
                        at(m)
                    })
                }
            }
        }
        Fonction::Ecrire => {
            let chemin = texte_arg(args, 0, "ecrire", ligne)?;
            let enc = encodage_arg(args.get(2), "ecrire", ligne)?;
            let texte = args.get(1).map(|v| vue(*v).afficher()).unwrap_or_default();
            let octets = encodage::encoder(&texte, enc).map_err(|c| {
                at(format!("ecrire : « {c} » (U+{:04X}) n'existe pas en {}.", c as u32, enc.nom()))
                    .avec_indice("\"utf-8\" sait écrire tous les caractères.")
            })?;
            std::fs::write(&chemin, octets).map_err(|e| at(format!("ecrire '{chemin}': {e}")))?;
            Ok(NUL)
        }
        Fonction::Usuelle
        | Fonction::Ln
        | Fonction::Log
        | Fonction::Racine
        | Fonction::Arrondir
        | Fonction::Troncature
        | Fonction::PartieFractionnaire
        | Fonction::Atan2
        | Fonction::Puissance
        | Fonction::Pi
        | Fonction::E
        | Fonction::Clamp
        | Fonction::Modulo
        | Fonction::Pgcd
        | Fonction::Ppcm
        | Fonction::EstPremier
        | Fonction::Factorielle
        | Fonction::Binomial => crate::numeriques::appeler(fonction, nom, args, ligne),
        Fonction::Aleatoire
        | Fonction::AleatoireGraine
        | Fonction::AleatoireEntier
        | Fonction::Melanger
        | Fonction::Choisir
        | Fonction::ChoisirPondere
        | Fonction::Echantillon
        | Fonction::AleatoireUniforme
        | Fonction::AleatoireGaussien
        | Fonction::AleatoireExponentiel
        | Fonction::AleaUniforme
        | Fonction::AleaNormale
        | Fonction::AleaExponentielle
        | Fonction::Attendre
        | Fonction::Arguments
        | Fonction::Sortir
        | Fonction::LeverErreur
        | Fonction::VariableSysteme
        | Fonction::EnvContient
        | Fonction::EnvTout
        | Fonction::EnvDefinir
        | Fonction::EnvSupprimer
        | Fonction::SystemeOs
        | Fonction::SystemeMachine
        | Fonction::FariVersion
        | Fonction::Horodatage => crate::systeme::appeler(fonction, nom, args, ligne),
        Fonction::EstSavir => Ok(valeur::booleen(matches!(premier, Some(V::Fonction(_))))),
        Fonction::Filtrer
        | Fonction::Cartographier
        | Fonction::Reduire
        | Fonction::Partition
        | Fonction::TrierPar
        | Fonction::PrendreTantQue
        | Fonction::GrouperPar
        | Fonction::CompterSi
        | Fonction::Tout
        | Fonction::Aucun
        | Fonction::Certains
        | Fonction::Memoiser
        | Fonction::SiAlors
        | Fonction::RepeterAppliquer
        | Fonction::Composer
        | Fonction::Currifier => unreachable!("{nom} : prédéfinie qui rappelle une fonction (voir `fonctionnelle`)"),
    }
}

/// Erreur d'une fonction mathématique de l'interpréteur (`maths::intercepter`) :
/// située à la ligne de l'appel, et précédée du nom appelé s'il n'y figure pas
/// (sauf pour un opérateur comme « ! », qui n'a pas de lettre).
pub(crate) fn maths(nom: &str, message: String, ligne: usize) -> Echec {
    let operateur = nom.chars().all(|c| !c.is_alphanumeric());
    let message = if message.contains(nom) || operateur { message } else { format!("{nom} : {message}") };
    a_la_ligne(message, ligne)
}

/// Argument affiché en texte (`str_arg`).
unsafe fn texte_arg(args: &[Valeur], i: usize, fonction: &str, ligne: usize) -> Result<String, Echec> {
    args.get(i).map(|v| vue(*v).afficher()).ok_or_else(|| a_la_ligne(format!("{fonction}(): argument texte requis."), ligne))
}

/// Argument entier (`int_arg`).
unsafe fn entier_arg(args: &[Valeur], i: usize, fonction: &str, ligne: usize) -> Result<i64, Echec> {
    args.get(i).and_then(|v| vue(*v).en_entier()).ok_or_else(|| a_la_ligne(format!("{fonction}(): entier requis."), ligne))
}

/// Argument nombre (`num_arg`).
unsafe fn nombre_arg(args: &[Valeur], i: usize, fonction: &str, ligne: usize) -> Result<f64, Echec> {
    args.get(i)
        .and_then(|v| vue(*v).en_nombre())
        .ok_or_else(|| a_la_ligne(format!("{fonction}(): argument numérique requis."), ligne))
}

/// Encodage nommé (UTF-8 s'il est absent ou `nul`).
unsafe fn encodage_arg(v: Option<&Valeur>, fonction: &str, ligne: usize) -> Result<Encodage, Echec> {
    match v.map(|v| vue(*v)) {
        None | Some(V::Nul) => Ok(Encodage::Utf8),
        Some(V::Texte(s)) => encodage::par_nom(s)
            .ok_or_else(|| a_la_ligne(format!("{fonction} : encodage « {s} » inconnu ({}).", encodage::NOMS), ligne)),
        Some(autre) => Err(a_la_ligne(
            format!("{fonction} : l'encodage est un texte ({}), pas {}.", encodage::NOMS, autre.type_nom()),
            ligne,
        )),
    }
}

/// Entier sans limite écrit en base 10 (`nombre::lire_entier`).
fn lire_grand(texte: &str) -> Option<BigInt> {
    texte.chars().filter(|c| *c != '_').collect::<String>().parse::<BigInt>().ok()
}

/// `entier(x)`.
unsafe fn entier(v: Option<V>, ligne: usize) -> Resultat {
    match v {
        // Un texte qu'un entier de 64 bits ne lit pas mais un entier sans
        // limite si (« 1_000 », « 10**30 » écrit en chiffres) : la fonction
        // mathématique de l'interpréteur.
        Some(V::Texte(s)) if s.trim().parse::<i64>().is_err() => match lire_grand(s.trim()) {
            Some(n) => Ok(objets::grand(n)),
            None => s
                .trim()
                .parse::<f64>()
                .map(|f| valeur::entier(f as i64))
                .map_err(|_| a_la_ligne(format!("entier(): impossible de convertir '{s}'."), ligne)),
        },
        Some(V::Texte(s)) => Ok(valeur::entier(s.trim().parse::<i64>().unwrap_or_default())),
        Some(V::Grand(n)) => Ok(objets::grand(n.clone())),
        Some(V::Entier(n)) => Ok(valeur::entier(n)),
        Some(V::Reel(f)) => Ok(valeur::entier(f as i64)),
        Some(V::Bool(b)) => Ok(valeur::entier(b as i64)),
        _ => Err(a_la_ligne("entier(): conversion impossible.", ligne)),
    }
}

/// `reel(x)`.
unsafe fn reel(nom: &str, args: &[Valeur], ligne: usize) -> Resultat {
    // Un entier sans limite parmi les arguments (ou dans une liste
    // argument) : la fonction mathématique de l'interpréteur.
    let grand = |v: &Valeur| matches!(vue(*v), V::Grand(_));
    let avec_grand = args.iter().any(|a| grand(a) || matches!(vue(*a), V::Liste(l) if l.elements().iter().any(grand)));
    let premier = args.first().map(|v| vue(*v));
    if avec_grand {
        let x = match premier.unwrap_or(V::Nul) {
            V::Nul => f64::NAN,
            autre => autre.en_nombre().ok_or_else(|| maths(nom, format!("Nombre attendu, reçu {}.", autre.type_nom()), ligne))?,
        };
        return Ok(valeur::reel(x));
    }
    match premier {
        Some(V::Reel(f)) => Ok(valeur::reel(f)),
        Some(V::Entier(n)) => Ok(valeur::reel(n as f64)),
        Some(V::Bool(b)) => Ok(valeur::reel(if b { 1.0 } else { 0.0 })),
        Some(V::Texte(s)) => s
            .trim()
            .parse::<f64>()
            .map(valeur::reel)
            .map_err(|_| a_la_ligne(format!("reel(): impossible de convertir '{s}'."), ligne)),
        _ => Err(a_la_ligne("reel(): conversion impossible.", ligne)),
    }
}

/// `abs(x)` (fonction mathématique de l'interpréteur) : exacte sur les
/// entiers, terme à terme sur une liste.
unsafe fn absolu(v: Valeur) -> Result<Valeur, String> {
    match vue(v) {
        V::Liste(l) => {
            let mut resultat = Vec::with_capacity(l.elements().len());
            for e in l.elements().clone() {
                match absolu(e) {
                    Ok(r) => resultat.push(r),
                    Err(m) => {
                        for r in resultat {
                            objets::relacher(r);
                        }
                        return Err(m);
                    }
                }
            }
            Ok(objets::liste(resultat))
        }
        V::Entier(n) => Ok(n.checked_abs().map(valeur::entier).unwrap_or_else(|| objets::grand(BigInt::from(n).abs()))),
        V::Grand(n) => Ok(objets::grand(n.abs())),
        V::Reel(x) => Ok(valeur::reel(x.abs())),
        V::Bool(b) => Ok(valeur::entier(b as i64)),
        autre => match autre.en_nombre() {
            Some(x) => Ok(valeur::reel(x.abs())),
            None => Err(format!("abs() : nombre attendu, reçu {}.", autre.type_nom())),
        },
    }
}

/// `intervalle(fin)`, `intervalle(début, fin)`, `intervalle(début, fin, pas)`.
unsafe fn intervalle(nom: &str, args: &[Valeur], ligne: usize) -> Resultat {
    let vues: Vec<V> = args.iter().map(|v| vue(*v)).collect();
    // Sous ce nom, l'interpréteur donne d'abord leur chance aux intervalles
    // musicaux (« 3M », « do4 », « sol4 ») et aux ensembles de nombres
    // (`intervalle(0, ∞)`, bornes en texte) : pas encore compilés.
    if nom == "intervalle" {
        let texte = |v: &V| matches!(v, V::Texte(_));
        let musical = matches!(vues.as_slice(), [a] | [a, _] if texte(a) && vues.iter().all(texte));
        let ensemble = vues.get(2).is_some_and(texte)
            || vues.iter().take(2).any(|v| matches!(v, V::Grand(_)) || matches!(v, V::Reel(f) if f.is_infinite()));
        if musical || ensemble {
            return Err(a_la_ligne(
                "la fonction « intervalle » avec des textes, ∞ ou des entiers sans limite : pas encore prise en \
                 charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).",
                ligne,
            ));
        }
    }
    let n = |i: usize| entier_arg(args, i, "intervalle", ligne);
    let (debut, fin, pas) = match args.len() {
        1 => (0, n(0)?, 1),
        2 => (n(0)?, n(1)?, 1),
        _ => (n(0)?, n(1)?, n(2)?),
    };
    if pas == 0 {
        return Err(a_la_ligne("intervalle(): pas ne peut pas être zéro.", ligne));
    }
    let mut resultat = Vec::new();
    let mut i = debut;
    while (pas > 0 && i < fin) || (pas < 0 && i > fin) {
        resultat.push(valeur::entier(i));
        match i.checked_add(pas) {
            Some(suivant) => i = suivant,
            None => break,
        }
    }
    Ok(objets::liste(resultat))
}

/// Copie profonde (`Value::copie_profonde`) : un conteneur qui se contient
/// renvoie à sa copie (`ancetres` : conteneurs en cours de copie et leur
/// copie) ; un conteneur seulement partagé est copié à chaque fois.
unsafe fn copie_profonde(v: Valeur, ancetres: &mut Vec<(usize, Valeur)>) -> Valeur {
    let deja = |id: usize, ancetres: &Vec<(usize, Valeur)>| ancetres.iter().find(|(a, _)| *a == id).map(|(_, c)| *c);
    match vue(v) {
        V::Liste(l) => {
            if let Some(c) = deja(l.adresse(), ancetres) {
                objets::retenir(c);
                return c;
            }
            // La copie garde le type des éléments (comme l'interpréteur).
            let copie = objets::liste_typee(Vec::new(), l.type_liste());
            ancetres.push((l.adresse(), copie));
            let elements: Vec<Valeur> = l.elements().clone().into_iter().map(|e| copie_profonde(e, ancetres)).collect();
            ancetres.pop();
            *objets::lire_liste(copie.charge).elements_mut() = elements;
            copie
        }
        V::Dict(d) => {
            if let Some(c) = deja(d.adresse(), ancetres) {
                objets::retenir(c);
                return c;
            }
            let copie = objets::dict_type(IndexMap::new(), d.type_dict());
            ancetres.push((d.adresse(), copie));
            let entrees: IndexMap<String, Valeur> =
                d.entrees().clone().into_iter().map(|(k, e)| (k, copie_profonde(e, ancetres))).collect();
            ancetres.pop();
            *objets::lire_dict(copie.charge).entrees_mut() = entrees;
            copie
        }
        _ => {
            objets::retenir(v);
            v
        }
    }
}
