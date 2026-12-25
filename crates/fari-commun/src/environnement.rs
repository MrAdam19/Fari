//! Variables d'environnement : les noms et les valeurs que le système
//! accepte. La bibliothèque standard s'arrête (panique) sur un nom vide, un
//! nom avec « = » ou un caractère nul, ou une valeur avec un caractère nul ;
//! `env_definir` et `env_supprimer` refusent ces cas avant elle, avec le
//! même message dans les deux modes et sur tous les systèmes.

use alloc::format;
use alloc::string::String;

/// Vérifie le nom `cle` (et `valeur`, si elle est donnée) avant de
/// définir ou de supprimer une variable ; `fonction` nomme la prédéfinie
/// dans le message.
pub fn verifier(fonction: &str, cle: &str, valeur: Option<&str>) -> Result<(), String> {
    if cle.is_empty() || cle.contains('=') || cle.contains('\0') {
        return Err(format!(
            "{fonction}(): nom de variable invalide (vide, ou avec « = » ou un caractère nul)."
        ));
    }
    if valeur.is_some_and(|v| v.contains('\0')) {
        return Err(format!("{fonction}(): valeur avec un caractère nul."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::verifier;

    #[test]
    fn noms_et_valeurs() {
        assert!(verifier("env_definir", "FARI_X", Some("été")).is_ok());
        assert!(verifier("env_definir", "FARI_X", Some("")).is_ok());
        assert!(verifier("env_supprimer", "FARI_X", None).is_ok());
        for cle in ["", "A=B", "=C:", "A\0B"] {
            assert!(verifier("env_definir", cle, Some("x")).is_err(), "{cle:?}");
        }
        assert_eq!(
            verifier("env_definir", "FARI_X", Some("a\0b")),
            Err("env_definir(): valeur avec un caractère nul.".into())
        );
    }
}
