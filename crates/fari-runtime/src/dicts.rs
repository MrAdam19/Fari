//! Dictionnaires : les règles de l'interpréteur (`Value::index_get`,
//! `index_set`, égalité, `dict_method`), reprises pour les valeurs d'un
//! programme compilé. Les clés sont le texte affiché de la clé donnée.
//!
//! Comme pour les listes, les valeurs reçues sont empruntées et une valeur
//! rendue appartient à l'appelant.

use fari_abi::Valeur;
use fari_commun::types_liste::TypeDict;
use indexmap::IndexMap;

use crate::listes::{comparer_conteneurs, verifier_element, Endroit, Resultat};
use crate::messages::{self, Chemin, OuElement};
use crate::objets::{self, ObjDict};
use crate::operations;
use crate::valeur::{self, vue, NUL};

/// Clé d'une valeur : son texte affiché.
///
/// # Safety
/// Une valeur valide.
pub unsafe fn cle(v: Valeur) -> String {
    vue(v).afficher()
}

/// `a == b` entre dictionnaires : mêmes clés, mêmes valeurs, dans n'importe
/// quel ordre.
pub fn egal(a: &ObjDict, b: &ObjDict) -> Result<bool, String> {
    if a.adresse() == b.adresse() {
        return Ok(true);
    }
    comparer_conteneurs(a.adresse(), b.adresse(), || unsafe {
        let (x, y) = (a.entrees(), b.entrees());
        if x.len() != y.len() {
            return Ok(false);
        }
        for (k, v) in x {
            match y.get(k) {
                Some(w) if operations::egal(vue(*v), vue(*w))? => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    })
}

/// `d[cle]`.
///
/// # Safety
/// Une valeur valide.
pub unsafe fn lire(d: &ObjDict, i: Valeur) -> Resultat {
    let k = cle(i);
    match d.entrees().get(&k) {
        Some(v) => {
            objets::retenir(*v);
            Ok(*v)
        }
        None => Err(format!("Clé '{k}' introuvable.")),
    }
}

/// Pose une paire d'un littéral ou d'une compréhension, sans vérification
/// (le dictionnaire, en construction, n'a pas encore de type).
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn poser(d: &ObjDict, i: Valeur, valeur: Valeur) {
    objets::retenir(valeur);
    d.poser(cle(i), valeur);
}

/// `d[cle] <- valeur` (`methode` : `None`) ou `d.definir(cle, valeur)`. Dans
/// un dictionnaire typé, la clé doit être un texte et la valeur du bon type
/// (une liste marquée prend ce type) ; un refus laisse le dictionnaire
/// intact.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn poser_verifie(d: &ObjDict, i: Valeur, valeur: Valeur, methode: Option<&str>) -> Result<(), String> {
    let texte = cle(i);
    if let Some(t) = d.type_dict() {
        if !matches!(vue(i), valeur::V::Texte(_)) {
            return Err(messages::cle_pas_texte(&t.annotation(), &vue(i).annotation(), &texte));
        }
        let (ou, chemin) = match methode {
            Some(m) => (OuElement::Methode(m), Chemin::Cle(&Chemin::Racine, &texte)),
            None => (OuElement::Cle(&texte), Chemin::Racine),
        };
        verifier_element(t.valeurs(), valeur, Endroit::new(ou, t), &chemin)?;
    }
    objets::retenir(valeur);
    d.poser(texte, valeur);
    Ok(())
}

/// Les valeurs de `d` conviennent-elles à un dictionnaire de type `t` (dans
/// l'ordre ; les listes marquées y prennent leur type) ?
unsafe fn verifier(d: &ObjDict, t: TypeDict, ou: OuElement) -> Result<(), String> {
    let endroit = Endroit::new(ou, t);
    d.entrees().iter().try_for_each(|(k, v)| verifier_element(t.valeurs(), *v, endroit, &Chemin::Cle(&Chemin::Racine, k)))
}

/// Un dictionnaire marqué prend le type `t` à l'endroit `ou` : d'abord ses
/// clés (des textes), puis ses valeurs.
///
/// # Safety
/// Un dictionnaire valide.
pub unsafe fn naitre(d: &ObjDict, t: TypeDict, ou: OuElement) -> Result<(), String> {
    if let Some(refus) = d.cle_refusee() {
        return Err(messages::cle_pas_texte(&t.annotation(), &refus.0, &refus.1));
    }
    verifier(d, t, ou)?;
    d.typer(t);
    Ok(())
}

/// Clé d'un littéral ou d'une compréhension qui va à une place typée, avant
/// sa valeur : si elle n'est pas un texte, le dictionnaire la note.
///
/// # Safety
/// Une valeur valide.
pub unsafe fn noter_cle(d: &ObjDict, i: Valeur) {
    let v = vue(i);
    if !matches!(v, valeur::V::Texte(_)) {
        d.refuser_cle(v.annotation().into_owned(), v.afficher());
    }
}

/// Les clés, en textes.
///
/// # Safety
/// Aucune.
pub unsafe fn cles(d: &ObjDict) -> Vec<Valeur> {
    d.entrees().keys().map(|k| objets::texte(k)).collect()
}

/// Les paires `[clé, valeur]`.
///
/// # Safety
/// Aucune.
pub unsafe fn paires(d: &ObjDict) -> Vec<Valeur> {
    d.entrees().iter().map(|(k, v)| {
        objets::retenir(*v);
        objets::liste(vec![objets::texte(k), *v])
    }).collect()
}

/// Copie (les valeurs sont partagées).
///
/// # Safety
/// Aucune.
pub unsafe fn copie(d: &ObjDict) -> IndexMap<String, Valeur> {
    d.entrees().iter().map(|(k, v)| {
        objets::retenir(*v);
        (k.clone(), *v)
    }).collect()
}

/// `dict_method` de l'interpréteur.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn methode(d: &ObjDict, nom: &str, args: &[Valeur]) -> Resultat {
    // Clé du premier argument ; sans argument : le texte vide.
    let cle0 = || args.first().map(|v| cle(*v)).unwrap_or_default();
    match nom {
        "clefs" | "cles" | "keys" => Ok(objets::liste(cles(d))),
        "valeurs" | "values" => Ok(objets::liste(objets::copies(&d.entrees().values().copied().collect::<Vec<_>>()))),
        "items" | "paires" => Ok(objets::liste(paires(d))),
        "contient" | "contains" | "a_clef" | "a_cle" => Ok(valeur::booleen(d.entrees().contains_key(&cle0()))),
        // Le retrait garde l'ordre des autres clés ; la référence de la
        // valeur passe à l'appelant.
        "retirer" | "supprimer" => Ok(d.entrees_mut().shift_remove(&cle0()).unwrap_or(NUL)),
        "obtenir" | "get" => {
            let v = d.entrees().get(&cle0()).copied().unwrap_or_else(|| args.get(1).copied().unwrap_or(NUL));
            objets::retenir(v);
            Ok(v)
        }
        "mettre_a_jour" | "update" => {
            if let Some(valeur::V::Dict(autre)) = args.first().map(|a| vue(*a)) {
                // Tout est vérifié avant le premier ajout.
                if let Some(t) = d.type_dict() {
                    verifier(autre, t, OuElement::Methode("mettre_a_jour"))?;
                }
                // Copie d'abord : `d.mettre_a_jour(d)`.
                for (k, v) in copie(autre) {
                    d.poser(k, v);
                }
            }
            Ok(NUL)
        }
        "vider" | "clear" => {
            for (_, v) in std::mem::take(d.entrees_mut()) {
                objets::relacher(v);
            }
            Ok(NUL)
        }
        "copier" | "copy" => Ok(objets::dict_type(copie(d), d.type_dict())),
        "longueur" | "len" => Ok(valeur::entier(d.entrees().len() as i64)),
        "definir" | "set" => {
            let v = args.get(1).copied().unwrap_or(NUL);
            match args.first() {
                Some(k) => poser_verifie(d, *k, v, Some("definir"))?,
                None => {
                    let k = objets::texte("");
                    let r = poser_verifie(d, k, v, Some("definir"));
                    objets::relacher(k);
                    r?;
                }
            }
            Ok(NUL)
        }
        _ => Err(format!("Méthode '{nom}' inconnue sur dict.")),
    }
}
