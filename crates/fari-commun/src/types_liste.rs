//! Types des conteneurs typés, communs à l'interpréteur et au socle :
//! `liste[entier]`, `liste[reel]`, `liste[bool]`, `liste[texte]`, les
//! listes imbriquées (`liste[liste[entier]]`…, 63 niveaux au plus) et les
//! dictionnaires aux clés textes (`dict[texte, entier]`,
//! `dict[texte, liste[reel]]`…).
//!
//! Le type vit sur la liste : fixé à sa naissance, il ne change plus, et
//! chaque élément ajouté est vérifié. Une liste sans type (`[1, "a"]` hors de
//! toute annotation) garde le comportement de toujours.
//!
//! Il est rangé dans un octet de la liste : 0 pour une liste sans type,
//! 1 à 252 pour un type (voir [`TypeListe::code`]) et [`CODE_MARQUE`] pour une
//! liste que l'expression en cours vient de créer, qui prendra son type en
//! arrivant à sa place (ou redeviendra sans type). Un dictionnaire suit les
//! mêmes règles (voir [`TypeDict`]).

use alloc::borrow::Cow;
use alloc::string::String;

/// Type des éléments du niveau le plus profond d'une liste typée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeElement {
    Entier,
    Reel,
    Bool,
    Texte,
}

impl TypeElement {
    pub const TOUS: [TypeElement; 4] = [TypeElement::Entier, TypeElement::Reel, TypeElement::Bool, TypeElement::Texte];

    /// Nom du type, tel qu'on l'écrit (`entier`…).
    pub fn nom(self) -> &'static str {
        match self {
            TypeElement::Entier => "entier",
            TypeElement::Reel => "reel",
            TypeElement::Bool => "bool",
            TypeElement::Texte => "texte",
        }
    }

    /// Type d'après le nom écrit entre les crochets.
    pub fn de_nom(nom: &str) -> Option<TypeElement> {
        TypeElement::TOUS.into_iter().find(|t| t.nom() == nom)
    }

    fn indice(self) -> u8 {
        self as u8
    }
}

/// Code d'une liste créée par l'expression en cours, pas encore arrivée à sa
/// place : elle y prendra son type (chaque élément vérifié), ou redeviendra
/// sans type si la place n'en a pas. Jamais visible du programme : une liste
/// marquée se lit comme une liste sans type.
pub const CODE_MARQUE: u8 = 255;

/// Type d'une liste typée : sa profondeur (1 pour `liste[entier]`, 2 pour
/// `liste[liste[entier]]`…) et le type des éléments du niveau le plus profond.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeListe {
    profondeur: u8,
    base: TypeElement,
}

/// Pourquoi une annotation à crochets n'est pas un type pris en charge
/// (voir [`TypeListe::lire`] et [`TypeConteneur::lire`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusType {
    /// `liste[liste]` : le type des éléments du dernier niveau manque.
    SansElements,
    /// Plus de [`TypeListe::PROFONDEUR_MAX`] niveaux.
    TropDeNiveaux,
    /// `dict[texte]` : le type des valeurs manque.
    SansValeurs,
    /// `dict[entier, texte]` : les clés sont des textes.
    ClesPasTextes,
    /// `dict[texte, dict[…]]` : un dictionnaire typé n'en contient pas
    /// d'autre.
    DictDansDict,
    /// Autre chose (`liste[nombre]`, `liste[dict]`, `liste[entier, texte]`…).
    NonPrisEnCharge,
}

impl TypeListe {
    /// Profondeur la plus grande : le code tient dans un octet.
    pub const PROFONDEUR_MAX: u8 = 63;

    /// `liste[T]`.
    pub const fn simple(base: TypeElement) -> TypeListe {
        TypeListe { profondeur: 1, base }
    }

    /// Type de profondeur `profondeur` (1 à 63).
    pub fn nouveau(profondeur: u8, base: TypeElement) -> Option<TypeListe> {
        (1..=Self::PROFONDEUR_MAX).contains(&profondeur).then_some(TypeListe { profondeur, base })
    }

    pub fn profondeur(self) -> u8 {
        self.profondeur
    }

    /// Type des éléments du niveau le plus profond.
    pub fn base(self) -> TypeElement {
        self.base
    }

    /// Type des éléments, s'ils sont des listes (`liste[entier]` pour une
    /// `liste[liste[entier]]`) ; `None` pour une liste d'un seul niveau.
    pub fn interieur(self) -> Option<TypeListe> {
        (self.profondeur > 1).then(|| TypeListe { profondeur: self.profondeur - 1, base: self.base })
    }

    /// Code rangé dans une liste : 1 à 252 (0 : liste sans type ; 255 :
    /// [`CODE_MARQUE`]). Les quatre types d'un niveau gardent les codes 1 à 4.
    pub fn code(self) -> u8 {
        self.base.indice() + 1 + 4 * (self.profondeur - 1)
    }

    /// Type d'après son code (0, 253 à 255 : aucun).
    pub fn de_code(code: u8) -> Option<TypeListe> {
        let c = code.checked_sub(1)?;
        let profondeur = c / 4 + 1;
        (profondeur <= Self::PROFONDEUR_MAX).then(|| TypeListe { profondeur, base: TypeElement::TOUS[usize::from(c % 4)] })
    }

    /// Annotation, telle que l'analyseur la range (`liste[liste[entier]]`).
    pub fn annotation(self) -> Cow<'static, str> {
        match self.profondeur {
            1 => Cow::Borrowed(match self.base {
                TypeElement::Entier => "liste[entier]",
                TypeElement::Reel => "liste[reel]",
                TypeElement::Bool => "liste[bool]",
                TypeElement::Texte => "liste[texte]",
            }),
            p => {
                let p = usize::from(p);
                let mut a = String::with_capacity(7 * p + 5);
                (0..p).for_each(|_| a.push_str("liste["));
                a.push_str(self.base.nom());
                (0..p).for_each(|_| a.push(']'));
                Cow::Owned(a)
            }
        }
    }

    /// Type des éléments, tel qu'on l'écrit : `entier` pour une
    /// `liste[entier]`, `liste[entier]` pour une `liste[liste[entier]]`.
    pub fn element(self) -> Cow<'static, str> {
        match self.interieur() {
            Some(t) => t.annotation(),
            None => Cow::Borrowed(self.base.nom()),
        }
    }

    /// Type d'une annotation `liste[…]` sans espaces (telle que l'analyseur
    /// la range) : `Ok(None)` si ce n'est pas une annotation à crochets de
    /// liste, une erreur si elle n'est pas prise en charge.
    pub fn lire(annotation: &str) -> Result<Option<TypeListe>, RefusType> {
        let mut reste = annotation;
        let mut profondeur = 0usize;
        while let Some(r) = reste.strip_prefix("liste[") {
            reste = r;
            profondeur += 1;
        }
        if profondeur == 0 {
            return Ok(None);
        }
        let fin = reste.len().checked_sub(profondeur).filter(|&i| reste.is_char_boundary(i) && reste[i..].bytes().all(|b| b == b']'));
        let Some(fin) = fin else { return Err(RefusType::NonPrisEnCharge) };
        let nom = &reste[..fin];
        if nom == "liste" {
            return Err(RefusType::SansElements);
        }
        let base = TypeElement::de_nom(nom).ok_or(RefusType::NonPrisEnCharge)?;
        u8::try_from(profondeur).ok().and_then(|p| TypeListe::nouveau(p, base)).map(Some).ok_or(RefusType::TropDeNiveaux)
    }

    /// Type d'une annotation prise en charge ; `None` pour toute autre.
    pub fn de_annotation(annotation: &str) -> Option<TypeListe> {
        TypeListe::lire(annotation).ok().flatten()
    }
}

/// Type d'un dictionnaire typé : `dict[texte, V]`, V = `entier`, `reel`,
/// `bool`, `texte` ou une liste typée (62 niveaux au plus). Les clés sont
/// des textes.
///
/// Une valeur s'y vérifie comme un élément d'une liste de V : le type est
/// rangé comme celui de cette liste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeDict {
    valeurs: TypeListe,
}

impl TypeDict {
    /// Dictionnaire dont les valeurs ont le type des éléments de `valeurs`
    /// (`liste[entier]` pour un `dict[texte, entier]`).
    pub const fn nouveau(valeurs: TypeListe) -> TypeDict {
        TypeDict { valeurs }
    }

    /// Type de la liste dont les éléments ont le type de ses valeurs.
    pub fn valeurs(self) -> TypeListe {
        self.valeurs
    }

    /// Code rangé dans un dictionnaire : 1 à 252 (0 : sans type ; 255 :
    /// [`CODE_MARQUE`]), celui de [`TypeDict::valeurs`].
    pub fn code(self) -> u8 {
        self.valeurs.code()
    }

    /// Type d'après son code (0, 253 à 255 : aucun).
    pub fn de_code(code: u8) -> Option<TypeDict> {
        TypeListe::de_code(code).map(TypeDict::nouveau)
    }

    /// Annotation, telle que l'analyseur la range (`dict[texte, entier]`).
    pub fn annotation(self) -> Cow<'static, str> {
        if self.valeurs.profondeur == 1 {
            return Cow::Borrowed(match self.valeurs.base {
                TypeElement::Entier => "dict[texte, entier]",
                TypeElement::Reel => "dict[texte, reel]",
                TypeElement::Bool => "dict[texte, bool]",
                TypeElement::Texte => "dict[texte, texte]",
            });
        }
        let v = self.valeurs.element();
        let mut a = String::with_capacity(v.len() + 13);
        a.push_str("dict[texte, ");
        a.push_str(&v);
        a.push(']');
        Cow::Owned(a)
    }

    /// Type d'une annotation `dict[…]`, avec ou sans espace après la virgule :
    /// `Ok(None)` si ce n'est pas une annotation à crochets de
    /// dictionnaire, une erreur si elle n'est pas prise en charge.
    pub fn lire(annotation: &str) -> Result<Option<TypeDict>, RefusType> {
        let Some(reste) = annotation.strip_prefix("dict[") else { return Ok(None) };
        let interieur = reste.strip_suffix(']').ok_or(RefusType::NonPrisEnCharge)?;
        let Some((cle, valeur)) = interieur.split_once(',') else {
            // `dict[texte]` ; `dict[]` et `dict[[…` ne veulent rien dire.
            return Err(if TypeElement::de_nom(interieur).is_some() { RefusType::SansValeurs } else { RefusType::NonPrisEnCharge });
        };
        let valeur = valeur.strip_prefix(' ').unwrap_or(valeur);
        if valeur == "dict" || valeur.starts_with("dict[") {
            return Err(RefusType::DictDansDict);
        }
        let valeurs = match TypeElement::de_nom(valeur) {
            Some(base) => TypeListe::simple(base),
            None if valeur == "liste" => return Err(RefusType::SansElements),
            None => {
                let v = TypeListe::lire(valeur)?.ok_or(RefusType::NonPrisEnCharge)?;
                TypeListe::nouveau(v.profondeur + 1, v.base).ok_or(RefusType::TropDeNiveaux)?
            }
        };
        match cle {
            "texte" => Ok(Some(TypeDict { valeurs })),
            _ => Err(RefusType::ClesPasTextes),
        }
    }
}

/// Type d'un conteneur typé : une liste ou un dictionnaire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeConteneur {
    Liste(TypeListe),
    Dict(TypeDict),
}

impl From<TypeListe> for TypeConteneur {
    fn from(t: TypeListe) -> TypeConteneur {
        TypeConteneur::Liste(t)
    }
}

impl From<TypeDict> for TypeConteneur {
    fn from(t: TypeDict) -> TypeConteneur {
        TypeConteneur::Dict(t)
    }
}

impl TypeConteneur {
    /// Ajouté au code d'un type de dictionnaire (voir
    /// [`TypeConteneur::code`]).
    const DICT: u16 = 0x100;

    /// Code du type, pour le code généré : celui de la liste (1 à 252) ou
    /// 256 + celui du dictionnaire.
    pub fn code(self) -> u16 {
        match self {
            TypeConteneur::Liste(t) => u16::from(t.code()),
            TypeConteneur::Dict(t) => Self::DICT | u16::from(t.code()),
        }
    }

    /// Type d'après son code.
    pub fn de_code(code: u16) -> Option<TypeConteneur> {
        match u8::try_from(code & !Self::DICT) {
            Ok(c) if code & Self::DICT != 0 => TypeDict::de_code(c).map(TypeConteneur::Dict),
            Ok(c) => TypeListe::de_code(c).map(TypeConteneur::Liste),
            Err(_) => None,
        }
    }

    /// Annotation, telle que l'analyseur la range.
    pub fn annotation(self) -> Cow<'static, str> {
        match self {
            TypeConteneur::Liste(t) => t.annotation(),
            TypeConteneur::Dict(t) => t.annotation(),
        }
    }

    /// Type des éléments de la liste ou des valeurs du dictionnaire, en
    /// profondeur : celui d'une liste qui les aurait pour éléments.
    pub fn elements(self) -> TypeListe {
        match self {
            TypeConteneur::Liste(t) => t,
            TypeConteneur::Dict(t) => t.valeurs(),
        }
    }

    /// Le type de liste, si c'en est un.
    pub fn liste(self) -> Option<TypeListe> {
        match self {
            TypeConteneur::Liste(t) => Some(t),
            TypeConteneur::Dict(_) => None,
        }
    }

    /// Type d'une annotation à crochets (voir [`TypeListe::lire`] et
    /// [`TypeDict::lire`]).
    pub fn lire(annotation: &str) -> Result<Option<TypeConteneur>, RefusType> {
        if let Some(t) = TypeListe::lire(annotation)? {
            return Ok(Some(TypeConteneur::Liste(t)));
        }
        Ok(TypeDict::lire(annotation)?.map(TypeConteneur::Dict))
    }

    /// Type d'une annotation prise en charge ; `None` pour toute autre.
    pub fn de_annotation(annotation: &str) -> Option<TypeConteneur> {
        TypeConteneur::lire(annotation).ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn codes_et_annotations() {
        let mut vus = [false; 256];
        for p in 1..=TypeListe::PROFONDEUR_MAX {
            for b in TypeElement::TOUS {
                let t = TypeListe::nouveau(p, b).unwrap();
                assert_eq!(TypeListe::de_code(t.code()), Some(t));
                assert_eq!(TypeListe::de_annotation(&t.annotation()), Some(t));
                assert!(!vus[usize::from(t.code())], "code {} en double", t.code());
                vus[usize::from(t.code())] = true;
            }
        }
        // Les codes de L0 ne changent pas.
        for b in TypeElement::TOUS {
            assert_eq!(TypeListe::simple(b).code(), b as u8 + 1);
            assert_eq!(TypeElement::de_nom(b.nom()), Some(b));
        }
        for code in [0, 253, 254, CODE_MARQUE] {
            assert_eq!(TypeListe::de_code(code), None);
        }
        assert_eq!(TypeListe::nouveau(0, TypeElement::Entier), None);
        assert_eq!(TypeListe::nouveau(64, TypeElement::Entier), None);
        let m = TypeListe::de_annotation("liste[liste[entier]]").unwrap();
        assert_eq!((m.profondeur(), m.base()), (2, TypeElement::Entier));
        assert_eq!(m.element(), "liste[entier]");
        assert_eq!(m.interieur(), Some(TypeListe::simple(TypeElement::Entier)));
        assert_eq!(TypeListe::simple(TypeElement::Reel).element(), "reel");
        assert_eq!(TypeListe::simple(TypeElement::Reel).interieur(), None);
    }

    #[test]
    fn annotations_refusees() {
        for a in ["liste", "entier", "dict[texte,entier]"] {
            assert_eq!(TypeListe::lire(a), Ok(None), "{a}");
        }
        for a in ["liste[liste]", "liste[liste[liste]]"] {
            assert_eq!(TypeListe::lire(a), Err(RefusType::SansElements), "{a}");
        }
        for a in ["liste[]", "liste[nombre]", "liste[liste[nombre]]", "liste[dict]", "liste[entier,texte]", "liste[entier]]", "liste[liste[entier]", "liste[é]"] {
            assert_eq!(TypeListe::lire(a), Err(RefusType::NonPrisEnCharge), "{a}");
        }
        let profonde = |p: usize| format!("{}entier{}", "liste[".repeat(p), "]".repeat(p));
        assert!(TypeListe::lire(&profonde(63)).unwrap().is_some());
        assert_eq!(TypeListe::lire(&profonde(64)), Err(RefusType::TropDeNiveaux));
        assert_eq!(TypeListe::lire(&profonde(300)), Err(RefusType::TropDeNiveaux));
    }

    #[test]
    fn types_de_dictionnaires() {
        for p in 1..=TypeListe::PROFONDEUR_MAX {
            for b in TypeElement::TOUS {
                let l = TypeListe::nouveau(p, b).unwrap();
                let d = TypeDict::nouveau(l);
                assert_eq!(TypeDict::de_code(d.code()), Some(d));
                assert_eq!(TypeDict::lire(&d.annotation()), Ok(Some(d)));
                assert_eq!(TypeDict::lire(&d.annotation().replace(' ', "")), Ok(Some(d)));
                for t in [TypeConteneur::Liste(l), TypeConteneur::Dict(d)] {
                    assert_eq!(TypeConteneur::de_code(t.code()), Some(t));
                    assert_eq!(TypeConteneur::de_annotation(&t.annotation()), Some(t));
                    assert_eq!(t.elements(), l);
                }
            }
        }
        for code in [0, 253, 255, 256, 256 + 253, 256 + 255, 512, 513, u16::MAX] {
            assert_eq!(TypeConteneur::de_code(code), None, "{code}");
        }
        let a = |s: &str| TypeConteneur::de_annotation(s).unwrap().annotation().into_owned();
        assert_eq!(a("dict[texte,entier]"), "dict[texte, entier]");
        assert_eq!(a("dict[texte,liste[liste[reel]]]"), "dict[texte, liste[liste[reel]]]");
        assert_eq!(a("liste[liste[bool]]"), "liste[liste[bool]]");
    }

    #[test]
    fn annotations_de_dictionnaires_refusees() {
        for a in ["dict", "entier", "dictionnaire[texte,entier]", ""] {
            assert_eq!(TypeConteneur::lire(a), Ok(None), "{a}");
        }
        for (a, r) in [
            ("dict[texte]", RefusType::SansValeurs),
            ("dict[entier]", RefusType::SansValeurs),
            ("dict[entier,texte]", RefusType::ClesPasTextes),
            ("dict[nombre,texte]", RefusType::ClesPasTextes),
            ("dict[texte,dict]", RefusType::DictDansDict),
            ("dict[texte,dict[texte,entier]]", RefusType::DictDansDict),
            ("dict[texte,liste]", RefusType::SansElements),
            ("dict[texte,liste[liste]]", RefusType::SansElements),
            ("dict[texte,nombre]", RefusType::NonPrisEnCharge),
            ("dict[texte,liste[dict]]", RefusType::NonPrisEnCharge),
            ("dict[texte,entier,texte]", RefusType::NonPrisEnCharge),
            ("dict[]", RefusType::NonPrisEnCharge),
            ("dict[texte,entier", RefusType::NonPrisEnCharge),
            ("dict[texte,entier]]", RefusType::NonPrisEnCharge),
            ("liste[dict[texte,entier]]", RefusType::NonPrisEnCharge),
        ] {
            assert_eq!(TypeConteneur::lire(a), Err(r), "{a}");
        }
        // Le dictionnaire compte pour un niveau.
        let dict = |p: usize| format!("dict[texte,{}entier{}]", "liste[".repeat(p), "]".repeat(p));
        assert!(TypeConteneur::de_annotation(&dict(62)).is_some());
        assert_eq!(TypeConteneur::lire(&dict(63)), Err(RefusType::TropDeNiveaux));
        assert_eq!(TypeConteneur::lire(&dict(64)), Err(RefusType::TropDeNiveaux));
    }
}
