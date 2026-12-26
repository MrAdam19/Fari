//! Type des éléments d'une liste typée (`liste[entier]`, `liste[reel]`,
//! `liste[bool]`, `liste[texte]`), commun à l'interpréteur et au socle.
//!
//! Le type vit sur la liste : fixé à sa naissance, il ne change plus, et
//! chaque élément ajouté est vérifié. Une liste sans type (`[1, "a"]` hors de
//! toute annotation) garde le comportement de toujours.

/// Type des éléments d'une liste typée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeElement {
    Entier,
    Reel,
    Bool,
    Texte,
}

impl TypeElement {
    pub const TOUS: [TypeElement; 4] = [TypeElement::Entier, TypeElement::Reel, TypeElement::Bool, TypeElement::Texte];

    /// Nom du type des éléments, tel qu'on l'écrit (`entier`…).
    pub fn nom(self) -> &'static str {
        match self {
            TypeElement::Entier => "entier",
            TypeElement::Reel => "reel",
            TypeElement::Bool => "bool",
            TypeElement::Texte => "texte",
        }
    }

    /// Annotation de la liste (`liste[entier]`…).
    pub fn annotation(self) -> &'static str {
        match self {
            TypeElement::Entier => "liste[entier]",
            TypeElement::Reel => "liste[reel]",
            TypeElement::Bool => "liste[bool]",
            TypeElement::Texte => "liste[texte]",
        }
    }

    /// Code rangé dans une liste : 1 à 4 (0 : liste sans type).
    pub fn code(self) -> u8 {
        self as u8 + 1
    }

    /// Type d'après son code (0 ou inconnu : aucun).
    pub fn de_code(code: u8) -> Option<TypeElement> {
        TypeElement::TOUS.get(usize::from(code).wrapping_sub(1)).copied()
    }

    /// Type d'après le nom écrit entre les crochets.
    pub fn de_nom(nom: &str) -> Option<TypeElement> {
        TypeElement::TOUS.into_iter().find(|t| t.nom() == nom)
    }

    /// Type des éléments d'une annotation `liste[T]` (sans espaces, telle que
    /// l'analyseur la range) ; `None` pour toute autre annotation.
    pub fn de_annotation(annotation: &str) -> Option<TypeElement> {
        annotation.strip_prefix("liste[")?.strip_suffix(']').and_then(TypeElement::de_nom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_et_annotations() {
        for t in TypeElement::TOUS {
            assert_eq!(TypeElement::de_code(t.code()), Some(t));
            assert_eq!(TypeElement::de_annotation(t.annotation()), Some(t));
            assert_eq!(TypeElement::de_nom(t.nom()), Some(t));
        }
        assert_eq!(TypeElement::de_code(0), None);
        assert_eq!(TypeElement::de_code(5), None);
        for a in ["liste", "liste[]", "liste[nombre]", "liste[liste[entier]]", "dict[texte, entier]", "entier"] {
            assert_eq!(TypeElement::de_annotation(a), None, "{a}");
        }
    }
}
