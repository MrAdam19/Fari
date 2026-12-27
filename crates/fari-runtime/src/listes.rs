//! Listes et textes indexés : les règles de l'interpréteur
//! (`Value::index_get`, `index_set`, tranches, `list_method`, égalité et
//! ordre des listes), reprises pour les valeurs d'un programme compilé.
//!
//! Les valeurs reçues sont empruntées ; une valeur rendue appartient à
//! l'appelant. Un programme compilé n'a qu'un fil et aucun code du programme
//! ne tourne pendant ces fonctions : une liste ne change pas pendant qu'on la
//! parcourt (elle peut néanmoins se contenir elle-même).

use std::cell::RefCell;
use std::collections::HashSet;

use fari_abi::Valeur;
use fari_commun::tranche;
use fari_commun::types_liste::{TypeConteneur, TypeElement, TypeListe};

use crate::dicts;
use crate::messages::{self, Chemin, OuElement};
use crate::objets::{self, ObjListe};
use crate::operations;
use crate::valeur::{self, vue, NUL, V};

pub type Resultat = Result<Valeur, String>;

/// Message d'une comparaison qui ne finirait pas (deux structures
/// circulaires distinctes), comme dans l'interpréteur.
pub const STRUCTURE_CIRCULAIRE: &str = "Comparaison impossible : structure circulaire";

// ─── Listes typées ────────────────────────────────────────────────────────

/// Endroit où des éléments entrent dans un conteneur typé, pour les
/// messages : `ou`, et le type de la liste ou du dictionnaire qui reçoit là.
#[derive(Clone, Copy, Debug)]
pub struct Endroit<'a> {
    pub ou: OuElement<'a>,
    pub conteneur: TypeConteneur,
}

impl<'a> Endroit<'a> {
    pub fn new(ou: OuElement<'a>, conteneur: impl Into<TypeConteneur>) -> Self {
        Endroit { ou, conteneur: conteneur.into() }
    }
}

/// Une valeur simple convient-elle au dernier niveau d'une liste typée ?
fn convient(base: TypeElement, v: V) -> bool {
    matches!((base, v), (TypeElement::Entier, V::Entier(_)) | (TypeElement::Reel, V::Reel(_))
        | (TypeElement::Bool, V::Bool(_)) | (TypeElement::Texte, V::Texte(_)))
}

/// `v` peut-elle entrer dans une liste de type `t` ? Comme
/// `verifier_element` dans l'interpréteur : au dernier niveau, pas de
/// conversion (un entier n'est pas un réel), un entier sans limite n'est
/// pas un entier de 64 bits ; au-dessus, une liste du type des éléments,
/// une liste marquée (neuve) prenant ce type.
///
/// # Safety
/// Une valeur valide.
pub unsafe fn verifier_element(t: TypeListe, v: Valeur, endroit: Endroit, chemin: &Chemin) -> Result<(), String> {
    let v = vue(v);
    let refus = |attendu: &str, recu: &str| {
        messages::element_mauvais_type(endroit.ou, &endroit.conteneur.annotation(), chemin, attendu, recu, &v.afficher())
    };
    match t.interieur() {
        None => match (t.base(), v) {
            (base, v) if convient(base, v) => Ok(()),
            (TypeElement::Entier, V::Grand(_)) => {
                Err(messages::element_trop_grand(endroit.ou, &endroit.conteneur.annotation(), chemin, &v.afficher()))
            }
            (base, _) => Err(refus(base.nom(), &v.annotation())),
        },
        Some(interieur) => match v {
            V::Liste(l) if l.marquee() => naitre(l, interieur, endroit, chemin),
            V::Liste(l) if l.type_liste() == Some(interieur) => Ok(()),
            _ => Err(refus(&interieur.annotation(), &v.annotation())),
        },
    }
}

/// Toutes les valeurs, avant tout ajout : un refus laisse la liste intacte
/// (seules des listes marquées, neuves, ont pu prendre leur type).
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn verifier_elements(t: TypeListe, valeurs: &[Valeur], endroit: Endroit) -> Result<(), String> {
    for v in valeurs {
        verifier_element(t, *v, endroit, &Chemin::Racine)?;
    }
    Ok(())
}

/// Une liste marquée prend le type `t`, chacun de ses éléments vérifié (les
/// listes marquées qu'elle contient prennent à leur tour le type de leur
/// niveau). `chemin` : où elle est, à partir de l'endroit.
///
/// # Safety
/// Une liste valide.
pub unsafe fn naitre(l: &ObjListe, t: TypeListe, endroit: Endroit, chemin: &Chemin) -> Result<(), String> {
    for (i, v) in l.elements().iter().enumerate() {
        verifier_element(t, *v, endroit, &Chemin::Dans(chemin, i + 1))?;
    }
    l.typer(t);
    Ok(())
}

/// Valeur partie à une place sans type : ses listes marquées (et elle-même,
/// si c'est un dictionnaire marqué) redeviennent sans type. Un conteneur
/// marqué n'est tenu que par d'autres conteneurs marqués de la même
/// expression.
///
/// # Safety
/// Une valeur valide.
pub unsafe fn effacer(v: Valeur) {
    let marque = |v: Valeur| match vue(v) {
        V::Liste(l) => l.marquee(),
        V::Dict(d) => d.marque(),
        _ => false,
    };
    if !marque(v) || crate::controle::oubli() {
        return;
    }
    let mut pile = vec![v];
    while let Some(v) = pile.pop() {
        match vue(v) {
            V::Liste(l) => {
                l.effacer();
                pile.extend(l.elements().iter().copied().filter(|e| marque(*e)));
            }
            V::Dict(d) => {
                d.effacer();
                pile.extend(d.entrees().values().copied().filter(|e| marque(*e)));
            }
            _ => {}
        }
    }
}

/// Marque toutes les listes sans type d'une copie profonde neuve (et la
/// copie elle-même, si c'est un dictionnaire) : `copie_profonde(u)` à une
/// place typée crée des conteneurs typés à tous les niveaux.
///
/// # Safety
/// Une valeur valide.
pub unsafe fn marquer_copie(v: Valeur) {
    let mut pile = match vue(v) {
        V::Liste(l) if l.sans_type() && l.seule() => vec![l],
        V::Dict(d) if d.marquer() => {
            d.entrees().values().filter_map(|e| match vue(*e) {
                V::Liste(m) => Some(m),
                _ => None,
            }).collect()
        }
        _ => return,
    };
    while let Some(l) = pile.pop() {
        if !l.sans_type() {
            continue;
        }
        l.marquer_copie();
        for e in l.elements() {
            if let V::Liste(m) = vue(*e) {
                pile.push(m);
            }
        }
    }
}

/// `a + b` entre listes : une liste typée et une liste sans type (ou
/// marquée) donnent une liste typée (les éléments de l'autre vérifiés) ;
/// deux types différents, une erreur.
///
/// # Safety
/// Des listes valides.
pub unsafe fn concatener(a: &ObjListe, b: &ObjListe) -> Result<Valeur, String> {
    let t = match (a.type_liste(), b.type_liste()) {
        (Some(ta), Some(tb)) if ta != tb => return Err(messages::listes_incompatibles("+", &ta.annotation(), &tb.annotation())),
        (Some(t), None) => {
            verifier_elements(t, b.elements(), Endroit::new(OuElement::Operation("+"), t))?;
            Some(t)
        }
        (None, Some(t)) => {
            verifier_elements(t, a.elements(), Endroit::new(OuElement::Operation("+"), t))?;
            Some(t)
        }
        (t, _) => t,
    };
    let mut v = objets::copies(a.elements());
    v.extend(objets::copies(b.elements()));
    Ok(objets::liste_typee(v, t))
}

// ─── Égalité et ordre ─────────────────────────────────────────────────────

thread_local! {
    /// Paires de listes (ou de dictionnaires) en cours de comparaison. Un
    /// ensemble : une liste imbriquée très profondément se compare en un
    /// temps proportionnel à sa profondeur.
    static COMPARAISONS: RefCell<HashSet<(usize, usize)>> = RefCell::new(HashSet::new());
}

/// Compare deux conteneurs distincts (leurs adresses) : si la même paire
/// est déjà en cours de comparaison plus haut, la comparaison tournerait
/// sans fin.
pub(crate) fn comparer_conteneurs<R>(a: usize, b: usize, comparer: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    let paire = (a, b);
    if !COMPARAISONS.with(|c| c.borrow_mut().insert(paire)) {
        return Err(STRUCTURE_CIRCULAIRE.to_string());
    }
    struct Garde((usize, usize));
    impl Drop for Garde {
        fn drop(&mut self) {
            COMPARAISONS.with(|c| c.borrow_mut().remove(&self.0));
        }
    }
    let _garde = Garde(paire);
    comparer()
}

/// `a == b` entre listes : élément par élément ; la même liste est égale à
/// elle-même sans rien parcourir.
pub fn egal(a: &ObjListe, b: &ObjListe) -> Result<bool, String> {
    if a.adresse() == b.adresse() {
        return Ok(true);
    }
    comparer_conteneurs(a.adresse(), b.adresse(), || unsafe {
        let (x, y) = (a.elements(), b.elements());
        if x.len() != y.len() {
            return Ok(false);
        }
        for (u, w) in x.iter().zip(y) {
            if !operations::egal(vue(*u), vue(*w))? {
                return Ok(false);
            }
        }
        Ok(true)
    })
}

/// `a < b` entre listes : ordre lexicographique ; une liste n'est pas
/// inférieure à elle-même.
pub fn inferieur(a: &ObjListe, b: &ObjListe) -> Result<bool, String> {
    if a.adresse() == b.adresse() {
        return Ok(false);
    }
    comparer_conteneurs(a.adresse(), b.adresse(), || unsafe {
        let (x, y) = (a.elements(), b.elements());
        for (u, w) in x.iter().zip(y) {
            if operations::egal(vue(*u), vue(*w))? {
                continue;
            }
            return operations::inferieur(vue(*u), vue(*w));
        }
        Ok(x.len() < y.len())
    })
}

/// Position du premier élément égal à `v` (comparaison de `==`).
unsafe fn position(l: &ObjListe, v: Valeur) -> Result<Option<usize>, String> {
    for (i, x) in l.elements().iter().enumerate() {
        if operations::egal(vue(*x), vue(v))? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

// ─── Indexation ───────────────────────────────────────────────────────────

/// Position (à partir de 0, négative si hors de la liste) de l'index `n`
/// (à partir de 1, négatif depuis la fin).
fn position_index(n: i64, longueur: usize) -> i64 {
    if n < 0 {
        longueur as i64 + n
    } else {
        n - 1
    }
}

/// `objet[index]`.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn indexer(objet: Valeur, index: Valeur) -> Resultat {
    let (o, i) = (vue(objet), vue(index));
    match o {
        V::Liste(l) => {
            let n = i.en_entier().ok_or("Index doit être un entier")?;
            let elements = l.elements();
            match elements.get(position_index(n, elements.len()) as usize) {
                Some(v) => {
                    objets::retenir(*v);
                    Ok(*v)
                }
                None => Err(format!("Index {} hors bornes.", i.afficher())),
            }
        }
        V::Texte(s) => {
            let n = i.en_entier().ok_or("Index doit être un entier")?;
            let caracteres: Vec<char> = s.chars().collect();
            caracteres
                .get(position_index(n, caracteres.len()) as usize)
                .map(|c| objets::texte(c.encode_utf8(&mut [0; 4])))
                .ok_or_else(|| format!("Index {} hors bornes.", i.afficher()))
        }
        V::Dict(d) => dicts::lire(d, index),
        _ => Err(format!("'{}' n'est pas indexable.", o.type_nom())),
    }
}

/// `objet[index] <- valeur`. Rend nul, ou, pour un texte (qui ne change
/// pas), le texte modifié : le programme le réaffecte à la cible.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn indexer_ecrire(objet: Valeur, index: Valeur, valeur: Valeur) -> Resultat {
    let (o, i) = (vue(objet), vue(index));
    match o {
        V::Texte(s) => {
            let n = i.en_entier().ok_or("Index doit être un entier")?;
            let mut caracteres: Vec<char> = s.chars().collect();
            let p = position_index(n, caracteres.len());
            if p < 0 || p >= caracteres.len() as i64 {
                return Err(format!("Index {n} hors bornes (longueur {}).", caracteres.len()));
            }
            let p = p as usize;
            caracteres.splice(p..=p, vue(valeur).afficher().chars());
            Ok(objets::texte(&caracteres.into_iter().collect::<String>()))
        }
        V::Liste(l) => {
            let n = i.en_entier().ok_or("Index doit être un entier")?;
            let longueur = l.elements().len();
            let position = position_index(n, longueur) as usize;
            if position >= longueur {
                return Err(format!("Index {} hors bornes (longueur {longueur}).", i.afficher()));
            }
            match l.type_liste() {
                Some(t) => verifier_element(t, valeur, Endroit::new(OuElement::Index(&i.afficher()), t), &Chemin::Racine)?,
                None => effacer(valeur),
            }
            let place = &mut l.elements_mut()[position];
            objets::retenir(valeur);
            let ancienne = std::mem::replace(place, valeur);
            objets::relacher(ancienne);
            Ok(NUL)
        }
        V::Dict(d) => {
            if d.type_dict().is_none() {
                effacer(valeur);
            }
            dicts::poser_verifie(d, index, valeur, None)?;
            Ok(NUL)
        }
        _ => Err(format!("'{}' n'est pas indexable.", o.type_nom())),
    }
}

// ─── Appartenance ─────────────────────────────────────────────────────────

/// `x in collection` (`BinOp::In` de l'interpréteur) : un élément égal dans
/// une liste, ou le texte affiché de `x` dans un texte. `nier` : l'erreur
/// est celle de `non in`.
///
/// # Safety
/// `x` et `collection` doivent être des valeurs valides.
pub unsafe fn contient(x: Valeur, collection: Valeur, nier: bool) -> Result<bool, String> {
    let collection = vue(collection);
    match collection {
        V::Liste(l) => Ok(position(l, x)?.is_some()),
        V::Dict(d) => Ok(d.entrees().contains_key(&dicts::cle(x))),
        V::Texte(s) => Ok(s.contains(vue(x).afficher().as_str())),
        _ => Err(format!("'{}': '{}' n'est pas une collection.", if nier { "non in" } else { "in" }, collection.type_nom())),
    }
}

// ─── Tranches ─────────────────────────────────────────────────────────────

/// Pas d'une tranche : 1 s'il est absent ou n'est pas un entier ; zéro est
/// une erreur.
fn pas_de(pas: V) -> Result<i64, String> {
    match pas.en_entier().unwrap_or(1) {
        0 => Err("Tranche: le pas ne peut pas être zéro.".to_string()),
        p => Ok(p),
    }
}

/// `objet[debut..fin pas p]` (une borne absente vaut nul).
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn tranche(objet: Valeur, debut: Valeur, fin: Valeur, pas: Valeur) -> Resultat {
    let o = vue(objet);
    let pas = pas_de(vue(pas))?;
    let (debut, fin) = (vue(debut).en_entier(), vue(fin).en_entier());
    match o {
        V::Liste(l) => {
            let elements = l.elements();
            let choisis: Vec<Valeur> = tranche::indices(elements.len(), debut, fin, pas).into_iter().map(|i| elements[i]).collect();
            Ok(objets::liste_typee(objets::copies(&choisis), l.type_liste()))
        }
        V::Texte(s) => {
            let caracteres: Vec<char> = s.chars().collect();
            let t: String = tranche::indices(caracteres.len(), debut, fin, pas).into_iter().map(|i| caracteres[i]).collect();
            Ok(objets::texte(&t))
        }
        _ => Err(format!("'{}' ne supporte pas le slicing [..].", o.type_nom())),
    }
}

/// Éléments d'une valeur itérable, dans une liste neuve (`elements_iterables`
/// de l'interpréteur ; les clés d'un dictionnaire). `genre`
/// ([`fari_abi::iteration`]) : `PAIRES` pour ce que parcourt
/// `por cadhuna a, b in …` (les paires `[clé, valeur]` d'un dictionnaire),
/// `PARTIES` pour chacun de ses éléments (autre message d'erreur).
///
/// # Safety
/// Une valeur valide.
pub unsafe fn elements(v: Valeur, genre: u64) -> Resultat {
    use fari_abi::iteration::{PAIRES, PARTIES};
    match vue(v) {
        V::Liste(l) => Ok(objets::liste(objets::copies(l.elements()))),
        V::Texte(s) => Ok(objets::liste(s.chars().map(|c| objets::texte(c.encode_utf8(&mut [0; 4]))).collect())),
        V::Dict(d) if genre == PAIRES => Ok(objets::liste(dicts::paires(d))),
        V::Dict(d) => Ok(objets::liste(dicts::cles(d))),
        _ if genre == PARTIES => Err("por cadhuna multi-variables : chaque élément doit être une collection.".to_string()),
        autre => Err(format!("'{}' n'est pas itérable.", autre.type_nom())),
    }
}

/// `objet[debut..fin pas p] <- …` ; `remplacement` : la liste rendue par
/// [`elements`]. Rend nul, ou le texte modifié (comme [`indexer_ecrire`]).
///
/// # Safety
/// Des valeurs valides ; `remplacement` est une liste.
pub unsafe fn tranche_ecrire(objet: Valeur, debut: Valeur, fin: Valeur, pas: Valeur, remplacement: Valeur) -> Resultat {
    let o = vue(objet);
    let pas = pas_de(vue(pas))?;
    let (debut, fin) = (vue(debut).en_entier(), vue(fin).en_entier());
    let V::Liste(r) = vue(remplacement) else {
        return Err("tranche : éléments attendus".to_string());
    };
    let remplacement = r.elements();
    match o {
        V::Liste(l) => {
            // Liste typée : tout est vérifié avant de modifier.
            match l.type_liste() {
                Some(t) => verifier_elements(t, remplacement, Endroit::new(OuElement::Tranche, t))?,
                None => remplacement.iter().for_each(|v| effacer(*v)),
            }
            let (si, ei) = tranche::bornes_affectation(l.elements().len(), debut, fin);
            let anciens: Vec<Valeur> = if pas == 1 {
                let elements = l.elements_mut();
                let lo = si.min(elements.len());
                let hi = ei.min(elements.len()).max(lo);
                elements.splice(lo..hi, objets::copies(remplacement)).collect()
            } else {
                let indices = tranche::indices_affectation(l.elements().len(), si, ei, pas);
                if indices.len() != remplacement.len() {
                    return Err(format!(
                        "Affectation de tranche étendue (pas {}): {} élément(s) attendu(s), {} fourni(s).",
                        pas, indices.len(), remplacement.len()));
                }
                let elements = l.elements_mut();
                let mut anciens = Vec::new();
                for (i, v) in indices.into_iter().zip(remplacement) {
                    if i < elements.len() {
                        objets::retenir(*v);
                        anciens.push(std::mem::replace(&mut elements[i], *v));
                    }
                }
                anciens
            };
            for a in anciens {
                objets::relacher(a);
            }
            Ok(NUL)
        }
        V::Texte(s) => {
            let mut caracteres: Vec<char> = s.chars().collect();
            let (si, ei) = tranche::bornes_affectation(caracteres.len(), debut, fin);
            if pas == 1 {
                let nouveaux: Vec<char> = remplacement.iter().flat_map(|v| vue(*v).afficher().chars().collect::<Vec<_>>()).collect();
                let lo = si.min(caracteres.len());
                let hi = ei.min(caracteres.len()).max(lo);
                caracteres.splice(lo..hi, nouveaux);
            } else {
                let indices = tranche::indices_affectation(caracteres.len(), si, ei, pas);
                if indices.len() != remplacement.len() {
                    return Err(format!(
                        "Affectation de tranche étendue sur texte (pas {}): {} caractère(s) attendu(s), {} fourni(s).",
                        pas, indices.len(), remplacement.len()));
                }
                for (i, v) in indices.into_iter().zip(remplacement) {
                    let c = vue(*v).afficher().chars().next().unwrap_or('\0');
                    if i < caracteres.len() {
                        caracteres[i] = c;
                    }
                }
            }
            Ok(objets::texte(&caracteres.into_iter().collect::<String>()))
        }
        _ => Err(format!("Affectation de tranche non supportée sur '{}' (listes et texte sont assignables).", o.type_nom())),
    }
}

// ─── Méthodes ─────────────────────────────────────────────────────────────

/// Échec d'une méthode : le message, s'il y en a une la ligne de l'appel
/// (sinon, celle de l'instruction), et la suggestion éventuelle
/// (« Vouliez-vous dire… ? »), affichée sous le message.
pub struct Echec {
    pub message: String,
    pub ligne: Option<usize>,
    pub indice: Option<String>,
}

impl Echec {
    pub fn avec_indice(mut self, indice: impl Into<String>) -> Echec {
        self.indice = Some(indice.into());
        self
    }
}

impl From<String> for Echec {
    fn from(message: String) -> Echec {
        Echec { message, ligne: None, indice: None }
    }
}

impl From<&str> for Echec {
    fn from(message: &str) -> Echec {
        Echec { message: message.to_string(), ligne: None, indice: None }
    }
}

/// `objet.nom(args…)` ; `ligne` : celle de l'appel.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn methode(objet: Valeur, nom: &str, args: &[Valeur], ligne: usize) -> Result<Valeur, Echec> {
    let o = vue(objet);
    // Un argument créé pour un conteneur typé (`m.ajouter([…])`,
    // `d.definir(cle, […])`) qui arrive ailleurs redevient sans type (les
    // listes le décident elles-mêmes).
    let entre = match o {
        V::Liste(_) => true,
        V::Dict(d) => d.type_dict().is_some() && matches!(nom, "definir" | "set" | "mettre_a_jour" | "update"),
        _ => false,
    };
    if !entre {
        args.iter().for_each(|a| effacer(*a));
    }
    match o {
        V::Liste(l) => methode_liste(l, nom, args).map_err(Echec::from),
        V::Dict(d) => dicts::methode(d, nom, args).map_err(Echec::from),
        V::Texte(s) => crate::textes::methode(s, objet, nom, args, ligne),
        V::Grand(_) => Err(Echec::from(format!(
            "la méthode « .{nom}() » d'un entier sans limite : pas encore prise en charge par les programmes \
             compilés (l'interpréteur l'exécute : « fari programme.fari »)."))),
        _ => Err(Echec {
            message: format!("Méthode '.{nom}()' indisponible sur '{}'.", o.type_nom()),
            ligne: (ligne > 0).then_some(ligne),
            indice: None,
        }),
    }
}

/// `list_method` de l'interpréteur.
unsafe fn methode_liste(l: &ObjListe, nom: &str, args: &[Valeur]) -> Resultat {
    let premier = || args.first().copied().unwrap_or(NUL);
    let entier_arg = |i: usize| args.get(i).and_then(|v| vue(*v).en_entier());
    match nom {
        "ajouter" | "append" => {
            let v = premier();
            match l.type_liste() {
                Some(t) => verifier_element(t, v, Endroit::new(OuElement::Methode("ajouter"), t), &Chemin::Racine)?,
                None => effacer(v),
            }
            objets::retenir(v);
            l.elements_mut().push(v);
            Ok(NUL)
        }
        "inserer" | "insert" => {
            let i = entier_arg(0).unwrap_or(1).wrapping_sub(1);
            let v = args.get(1).copied().unwrap_or(NUL);
            match l.type_liste() {
                Some(t) => verifier_element(t, v, Endroit::new(OuElement::Methode("inserer"), t), &Chemin::Racine)?,
                None => effacer(v),
            }
            let i = i.max(0) as usize;
            objets::retenir(v);
            let elements = l.elements_mut();
            if i >= elements.len() {
                elements.push(v);
            } else {
                elements.insert(i, v);
            }
            Ok(NUL)
        }
        "retirer" | "remove" => {
            if let Some(p) = position(l, premier())? {
                let retire = l.elements_mut().remove(p);
                objets::relacher(retire);
            }
            Ok(NUL)
        }
        "pop" | "depiler" => {
            let i = entier_arg(0);
            let elements = l.elements_mut();
            if elements.is_empty() {
                return Err("pop(): liste vide.".to_string());
            }
            let p = match i {
                Some(n) => {
                    let p = n.wrapping_sub(1);
                    if p < 0 || p as usize >= elements.len() {
                        return Err(format!("pop(): indice {} hors limites (liste de {} élément(s)).", n, elements.len()));
                    }
                    p as usize
                }
                None => elements.len() - 1,
            };
            // La référence de la liste passe à l'appelant.
            Ok(elements.remove(p))
        }
        "trier" | "sort" => {
            // Éléments incomparables : l'erreur de « < », et la liste reste
            // telle quelle. Même tri (et mêmes comparaisons) que l'interpréteur.
            let copie = l.elements().clone();
            let triee = fari_commun::tri::trier(copie, &mut |a: &Valeur, b: &Valeur| operations::inferieur(vue(*a), vue(*b)))?;
            *l.elements_mut() = triee;
            Ok(NUL)
        }
        "inverser" | "reverse" => {
            l.elements_mut().reverse();
            Ok(NUL)
        }
        "longueur" | "len" => Ok(valeur::entier(l.elements().len() as i64)),
        "contient" | "contains" => Ok(valeur::booleen(position(l, premier())?.is_some())),
        "vider" | "clear" => {
            let anciens = std::mem::take(l.elements_mut());
            for a in anciens {
                objets::relacher(a);
            }
            Ok(NUL)
        }
        "copier" | "copy" => Ok(objets::liste_typee(objets::copies(l.elements()), l.type_liste())),
        "index" | "trouver" => Ok(valeur::entier(match position(l, premier())? {
            Some(i) => i as i64 + 1,
            None => -1,
        })),
        "compter" | "count" => {
            let v = premier();
            let mut n = 0;
            for x in l.elements() {
                if operations::egal(vue(*x), vue(v))? {
                    n += 1;
                }
            }
            Ok(valeur::entier(n))
        }
        "etendre" | "extend" => {
            if let Some(V::Liste(autre)) = args.first().map(|a| vue(*a)) {
                match l.type_liste() {
                    Some(t) => verifier_elements(t, autre.elements(), Endroit::new(OuElement::Methode("etendre"), t))?,
                    None => autre.elements().iter().for_each(|v| effacer(*v)),
                }
                let ajout = objets::copies(autre.elements());
                l.elements_mut().extend(ajout);
            }
            Ok(NUL)
        }
        "premier" | "head" => match l.elements().first() {
            Some(v) => {
                objets::retenir(*v);
                Ok(*v)
            }
            None => Err("premier(): liste vide.".to_string()),
        },
        "dernier" | "last" => match l.elements().last() {
            Some(v) => {
                objets::retenir(*v);
                Ok(*v)
            }
            None => Err("dernier(): liste vide.".to_string()),
        },
        "sous_liste" | "slice" => {
            let a = entier_arg(0).unwrap_or(1) as usize;
            let elements = l.elements();
            let b = entier_arg(1).unwrap_or(elements.len() as i64) as usize;
            let debut = a.saturating_sub(1).min(elements.len());
            let fin = b.min(elements.len()).max(debut);
            Ok(objets::liste_typee(objets::copies(&elements[debut..fin]), l.type_liste()))
        }
        "joindre" | "join" => {
            let separateur = args.first().map(|v| vue(*v).afficher()).unwrap_or_default();
            let textes: Vec<String> = l.elements().iter().map(|v| vue(*v).afficher()).collect();
            Ok(objets::texte(&textes.join(&separateur)))
        }
        _ => Err(format!("Méthode '{nom}' inconnue sur liste.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn liste_circulaire() -> Valeur {
        let l = objets::liste(vec![valeur::entier(1)]);
        objets::retenir(l);
        objets::lire_liste(l.charge).elements_mut().push(l);
        l
    }

    #[test]
    fn affichage_et_comparaison_circulaires() {
        unsafe {
            let (a, b) = (liste_circulaire(), liste_circulaire());
            assert_eq!(vue(a).afficher(), "[1, [...]]");
            assert_eq!(operations::egal(vue(a), vue(a)), Ok(true));
            assert_eq!(operations::inferieur(vue(a), vue(a)), Ok(false));
            assert_eq!(operations::egal(vue(a), vue(b)).unwrap_err(), STRUCTURE_CIRCULAIRE);
            assert_eq!(operations::inferieur(vue(a), vue(b)).unwrap_err(), STRUCTURE_CIRCULAIRE);
            // La comparaison finit sans parcourir le cycle : réponse normale.
            let c = objets::liste(vec![valeur::entier(1), valeur::entier(2)]);
            assert_eq!(operations::egal(vue(a), vue(c)), Ok(false));
            // Une liste circulaire reste en mémoire (comptage de références seul).
            objets::relacher(a);
            objets::relacher(b);
            objets::relacher(c);
        }
    }

    #[test]
    fn dictionnaires_circulaires() {
        unsafe {
            let cercle = || {
                let d = objets::dict(indexmap::IndexMap::from([("a".to_string(), valeur::entier(1))]));
                objets::retenir(d);
                objets::lire_dict(d.charge).poser("moi".into(), d);
                d
            };
            let (a, b) = (cercle(), cercle());
            assert_eq!(vue(a).afficher(), "{a: 1, moi: {...}}");
            assert_eq!(operations::egal(vue(a), vue(a)), Ok(true));
            assert_eq!(operations::egal(vue(a), vue(b)).unwrap_err(), STRUCTURE_CIRCULAIRE);
            // Une liste et un dictionnaire qui se contiennent l'un l'autre.
            let l = objets::liste(vec![]);
            objets::retenir(l);
            dicts::poser(objets::lire_dict(a.charge), valeur::entier(0), l);
            objets::retenir(a);
            objets::lire_liste(l.charge).elements_mut().push(a);
            assert_eq!(vue(l).afficher(), "[{a: 1, moi: {...}, 0: [...]}]");
            objets::relacher(l);
            objets::relacher(a);
            objets::relacher(b);
        }
    }

    #[test]
    fn imbrication_profonde() {
        // Bien plus profond que ce que l'interpréteur affiche ou compare.
        unsafe fn profonde(n: usize) -> Valeur {
            let mut v = objets::liste(Vec::new());
            for _ in 0..n {
                v = objets::liste(vec![v]);
            }
            v
        }
        let fil = std::thread::Builder::new().stack_size(256 << 20).spawn(|| unsafe {
            let (a, b) = (profonde(100_000), profonde(100_000));
            assert_eq!(operations::egal(vue(a), vue(b)), Ok(true));
            assert_eq!(vue(a).afficher().len(), 200_002);
            objets::relacher(a);
            objets::relacher(b);
        });
        fil.unwrap().join().unwrap();
    }

    #[test]
    fn methodes_et_tranches() {
        unsafe {
            let l = objets::liste(vec![valeur::entier(3), valeur::entier(1), valeur::entier(2)]);
            methode(l, "trier", &[], 1).ok().unwrap();
            assert_eq!(vue(l).afficher(), "[1, 2, 3]");
            let t = tranche(l, NUL, NUL, valeur::entier(-1)).unwrap();
            assert_eq!(vue(t).afficher(), "[3, 2, 1]");
            let e = methode(valeur::entier(5), "ajouter", &[], 7).err().unwrap();
            assert_eq!((e.message.as_str(), e.ligne), ("Méthode '.ajouter()' indisponible sur 'entier'.", Some(7)));
            assert_eq!(indexer(l, valeur::entier(4)).unwrap_err(), "Index 4 hors bornes.");
            objets::relacher(t);
            objets::relacher(l);
        }
    }
}
