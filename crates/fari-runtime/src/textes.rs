//! Méthodes des textes (`t.majuscule()`, `t.sous_chaine(2, 4)`…) : les
//! calculs de `fari-commun`, partagés avec l'interpréteur. Une méthode qui
//! est une fonction prédéfinie (`t.diviser(",")` = `diviser(t, ",")`)
//! appelle celle-ci.

use fari_abi::predefinie;
use fari_abi::Valeur;
use fari_commun::texte::{self, Argument, Rendu};

use crate::listes::Echec;
use crate::objets;
use crate::predefinies;
use crate::valeur::{self, vue};

/// Argument emprunté, vu comme l'interpréteur le voit.
struct Arg(Valeur);

impl Argument for Arg {
    fn afficher(&self) -> String {
        // SAFETY : un argument reçu de la runtime est valide.
        unsafe { vue(self.0) }.afficher()
    }
    fn en_entier(&self) -> Option<i64> {
        // SAFETY : comme ci-dessus.
        unsafe { vue(self.0) }.en_entier()
    }
}

/// `s.nom(args)` ; `objet` : le texte `s` lui-même.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn methode(s: &str, objet: Valeur, nom: &str, args: &[Valeur], ligne: usize) -> Result<Valeur, Echec> {
    if let Some((fonction, motif_d_abord)) = texte::fonction_de_methode(nom) {
        let Some(numero) = predefinie::numero(fonction) else {
            return Err(Echec::from(format!(
                "la méthode « .{nom}() » d'un texte : pas encore prise en charge par les programmes compilés \
                 (l'interpréteur l'exécute : « fari programme.fari »)."
            )));
        };
        let mut tous = Vec::with_capacity(args.len() + 1);
        let mut reste = args.iter().copied();
        if motif_d_abord {
            tous.extend(reste.next());
        }
        tous.push(objet);
        tous.extend(reste);
        return predefinies::appeler(numero, &tous, ligne);
    }
    let arguments: Vec<Arg> = args.iter().map(|v| Arg(*v)).collect();
    match texte::methode(s, nom, &arguments) {
        Some(Rendu::Texte(t)) => Ok(objets::texte(&t)),
        Some(Rendu::Entier(n)) => Ok(valeur::entier(n)),
        Some(Rendu::Booleen(b)) => Ok(valeur::booleen(b)),
        None => {
            let (message, suggestion) = texte::methode_inconnue(nom);
            Err(Echec::from(match suggestion {
                Some(s) => format!("{message}\n  ↳ Vouliez-vous dire « {s} » ?"),
                None => message,
            }))
        }
    }
}
