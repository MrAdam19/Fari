//! Calculs sur les textes : `diviser`, `remplacer`, `est_lettres` et les
//! autres prédicats de texte.

use alloc::string::String;
use alloc::vec::Vec;

/// `diviser(texte, séparateur, n)` : sans séparateur, les mots ; avec `""`,
/// les caractères ; avec `n`, au plus `n` coupures.
pub fn morceaux(s: &str, sep: Option<&str>, maxn: Option<i64>) -> Vec<String> {
    let texte = String::from;
    match (sep, maxn) {
        (None, None) => s.split_whitespace().map(texte).collect(),
        (None, Some(n)) => {
            // Comme Python : les n premiers mots, puis le reste tel quel.
            let mut v = Vec::new();
            let mut reste = s.trim_start();
            while !reste.is_empty() && (v.len() as i64) < n.max(0) {
                let fin = reste.find(char::is_whitespace).unwrap_or(reste.len());
                v.push(texte(&reste[..fin]));
                reste = reste[fin..].trim_start();
            }
            if !reste.is_empty() {
                v.push(texte(reste));
            }
            v
        }
        (Some(""), n) => {
            let c: Vec<char> = s.chars().collect();
            let n = n.map_or(c.len(), |n| (n.max(0) as usize).min(c.len()));
            let mut v: Vec<String> = c[..n].iter().map(|c| String::from(*c)).collect();
            if n < c.len() {
                v.push(c[n..].iter().collect());
            }
            v
        }
        (Some(d), None) => s.split(d).map(texte).collect(),
        (Some(d), Some(n)) => s.splitn(n.max(0) as usize + 1, d).map(texte).collect(),
    }
}

/// `remplacer(texte, ancien, nouveau, n)` : au plus `n` remplacements, de
/// gauche à droite (le texte mis à la place n'est pas relu).
pub fn remplacer(s: &str, old: &str, new: &str, count: Option<i64>) -> String {
    match count {
        None => s.replace(old, new),
        Some(n) if old.is_empty() => {
            // Comme Python : le nouveau texte avant chacun des n premiers caractères.
            let mut r = String::new();
            let mut c = s.chars();
            for _ in 0..n.max(0) {
                r.push_str(new);
                match c.next() {
                    Some(x) => r.push(x),
                    None => break,
                }
            }
            r.push_str(c.as_str());
            r
        }
        Some(n) => s.replacen(old, new, n.max(0) as usize),
    }
}

/// Prédicats de texte (`est_lettres`, `est_chiffres`, `est_alphanumerique`,
/// `est_espaces`, `est_majuscules`, `est_minuscules`, `est_ascii`) ; `None`
/// pour un autre nom.
pub fn est_genre(nom: &str, s: &str) -> Option<bool> {
    let tous = |f: fn(char) -> bool| !s.is_empty() && s.chars().all(f);
    let casse = |f: fn(char) -> bool| {
        // Au moins une lettre qui a une casse, et toutes dans la bonne.
        let lettres: Vec<char> = s.chars().filter(|c| c.is_uppercase() || c.is_lowercase()).collect();
        !lettres.is_empty() && lettres.into_iter().all(f)
    };
    Some(match nom {
        "est_lettres" => tous(char::is_alphabetic),
        "est_chiffres" => tous(|c| c.is_ascii_digit()),
        "est_alphanumerique" => tous(char::is_alphanumeric),
        "est_espaces" => tous(char::is_whitespace),
        "est_majuscules" => casse(char::is_uppercase),
        "est_minuscules" => casse(char::is_lowercase),
        "est_ascii" => s.is_ascii(),
        _ => return None,
    })
}

// ─── Méthodes des textes ──────────────────────────────────────────────────

/// Méthodes de texte qui sont des fonctions prédéfinies : `t.methode(a, b)`
/// appelle `fonction(t, a, b)`, ou `fonction(a, t, b)` pour les regex, dont
/// le motif vient d'abord (`t.regex_teste(r"\d+")` = `regex_teste(r"\d+", t)`).
pub const METHODES_FONCTIONS: &[(&str, &str)] = &[
    ("majuscules", "majuscules"), ("minuscules", "minuscules"), ("titre", "titre"),
    ("remplacer", "remplacer"), ("replace", "remplacer"), ("diviser", "diviser"), ("split", "diviser"),
    ("lignes", "lignes"), ("chercher", "chercher"), ("chercher_dernier", "chercher_dernier"),
    ("compter_mots", "compter_mots"), ("compter_caracteres", "compter_caracteres"),
    ("aligner_droite", "aligner_droite"), ("aligner_gauche", "aligner_gauche"),
    ("centrer", "centrer_texte"), ("centrer_texte", "centrer_texte"), ("tronquer", "tronquer"), ("epurer", "epurer"),
    ("sans_accents", "sans_accents"), ("chiffre_cesar", "chiffre_cesar"), ("rot13", "rot13"),
    ("palindrome", "palindrome"), ("anagramme", "anagramme"),
    ("distance_levenshtein", "distance_levenshtein"), ("similarite_texte", "similarite_texte"),
    ("comparer_textes", "comparer_textes"),
    ("encoder_html", "encoder_html"), ("decoder_html", "decoder_html"),
    ("encoder_url", "encoder_url"), ("decoder_url", "decoder_url"),
    ("markdown_vers_html_simple", "markdown_vers_html_simple"),
    ("envelopper", "envelopper_texte"), ("envelopper_texte", "envelopper_texte"), ("envelopper_lignes", "envelopper_lignes"),
    ("indenter", "texte_indenter"), ("dedenter", "texte_dedenter"),
    ("supprimer_prefixe", "supprimer_prefixe"), ("supprimer_suffixe", "supprimer_suffixe"),
    ("est_lettres", "est_lettres"), ("est_chiffres", "est_chiffres"), ("est_alphanumerique", "est_alphanumerique"),
    ("est_espaces", "est_espaces"), ("est_majuscules", "est_majuscules"), ("est_minuscules", "est_minuscules"),
    ("est_ascii", "est_ascii"),
    ("graphemes", "graphemes"), ("largeur_affichage", "largeur_affichage"),
    ("unicode_normaliser", "unicode_normaliser"), ("normaliser", "unicode_normaliser"),
    ("octets", "octets"), ("formater", "formater"),
    ("email_analyser", "email_analyser"),
];

/// Méthodes regex : le motif est le premier argument de la fonction.
pub const METHODES_REGEX: &[(&str, &str)] = &[
    ("regex_teste", "regex_teste"), ("correspond_motif", "regex_teste"),
    ("regex_chercher", "regex_chercher"), ("regex_trouver_tout", "regex_trouver_tout"),
    ("regex_groupes", "regex_groupes"), ("regex_groupes_tous", "regex_groupes_tous"),
    ("regex_groupes_nommes", "regex_groupes_nommes"),
    ("regex_diviser", "regex_diviser"), ("regex_remplacer", "regex_remplacer"),
];

/// Méthodes propres au texte (voir [`methode`]), pour les suggestions.
pub const METHODES_TEXTE: &[&str] = &[
    "majuscule", "upper", "minuscule", "lower", "capitaliser", "capitalize", "commence_par", "starts_with",
    "finit_par", "ends_with", "contient", "contains", "supprimer_espaces", "strip", "trim",
    "supprimer_espaces_debut", "lstrip", "supprimer_espaces_fin", "rstrip", "longueur", "len",
    "trouver", "find", "index", "compter", "count", "repeter", "repeat", "rembourrer", "pad_left", "zfill",
    "sous_chaine", "substring", "slice", "est_numerique", "is_numeric", "est_vide", "is_empty",
    "inverser", "reverse",
];

/// `Some((fonction, motif_d_abord))` si `t.methode(…)` est une fonction
/// prédéfinie appelée avec le texte.
pub fn fonction_de_methode(methode: &str) -> Option<(&'static str, bool)> {
    METHODES_FONCTIONS
        .iter()
        .find(|(m, _)| *m == methode)
        .map(|(_, f)| (*f, false))
        .or_else(|| METHODES_REGEX.iter().find(|(m, _)| *m == methode).map(|(_, f)| (*f, true)))
}

/// Argument d'une méthode de texte, vu comme l'interpréteur le voit.
pub trait Argument {
    /// Texte affiché (`to_display`).
    fn afficher(&self) -> String;
    /// Entier (`to_int`) : réel tronqué, texte lu, booléen 0 ou 1.
    fn en_entier(&self) -> Option<i64>;
}

/// Résultat d'une méthode de texte.
#[derive(Debug, PartialEq, Eq)]
pub enum Rendu {
    Texte(String),
    Entier(i64),
    Booleen(bool),
}

/// Méthode propre au texte `s` ; `None` si elle n'existe pas (voir
/// [`methode_inconnue`]).
pub fn methode<A: Argument>(s: &str, methode: &str, args: &[A]) -> Option<Rendu> {
    let texte_arg = || args.first().map(|v| v.afficher()).unwrap_or_default();
    Some(match methode {
        "majuscule" | "upper" => Rendu::Texte(s.to_uppercase()),
        "minuscule" | "lower" => Rendu::Texte(s.to_lowercase()),
        "capitaliser" | "capitalize" => {
            let mut c = s.chars();
            Rendu::Texte(match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            })
        }
        "commence_par" | "starts_with" => Rendu::Booleen(s.starts_with(texte_arg().as_str())),
        "finit_par" | "ends_with" => Rendu::Booleen(s.ends_with(texte_arg().as_str())),
        "contient" | "contains" => Rendu::Booleen(s.contains(texte_arg().as_str())),
        "supprimer_espaces" | "strip" | "trim" => Rendu::Texte(String::from(s.trim())),
        "supprimer_espaces_debut" | "lstrip" => Rendu::Texte(String::from(s.trim_start())),
        "supprimer_espaces_fin" | "rstrip" => Rendu::Texte(String::from(s.trim_end())),
        "longueur" | "len" => Rendu::Entier(s.chars().count() as i64),
        "trouver" | "find" | "index" => {
            let p = texte_arg();
            Rendu::Entier(match s.find(p.as_str()) {
                Some(i) => s[..i].chars().count() as i64 + 1,
                None => -1,
            })
        }
        "compter" | "count" => Rendu::Entier(s.matches(texte_arg().as_str()).count() as i64),
        "repeter" | "repeat" => {
            let n = args.first().and_then(|v| v.en_entier()).unwrap_or(1);
            Rendu::Texte(s.repeat(n.max(0) as usize))
        }
        "rembourrer" | "pad_left" | "zfill" => {
            let n = args.first().and_then(|v| v.en_entier()).unwrap_or(0).max(0) as usize;
            let c = args.get(1).map(|v| v.afficher()).unwrap_or_else(|| String::from(" "));
            let remplissage = c.chars().next().unwrap_or(' ');
            let longueur = s.chars().count();
            if longueur >= n {
                Rendu::Texte(String::from(s))
            } else {
                Rendu::Texte(core::iter::repeat_n(remplissage, n - longueur).collect::<String>() + s)
            }
        }
        "sous_chaine" | "substring" | "slice" => {
            let chars: Vec<char> = s.chars().collect();
            let a = (args.first().and_then(|v| v.en_entier()).unwrap_or(1) - 1).max(0) as usize;
            let b = args.get(1).and_then(|v| v.en_entier()).unwrap_or(chars.len() as i64) as usize;
            let debut = a.min(chars.len());
            // `.max(debut)` : `"bonjour".sous_chaine(6, 2)` rend "".
            let fin = b.min(chars.len()).max(debut);
            Rendu::Texte(chars[debut..fin].iter().collect())
        }
        // Un nombre écrit en chiffres (« 12 », « -3.5 », « 1e3 ») ; pas
        // « inf » ni « NaN », que `parse` accepterait.
        "est_numerique" | "is_numeric" => {
            let t = s.trim();
            Rendu::Booleen(t.parse::<f64>().is_ok() && !t.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E'))
        }
        "est_vide" | "is_empty" => Rendu::Booleen(s.trim().is_empty()),
        "inverser" | "reverse" => Rendu::Texte(s.chars().rev().collect()),
        _ => return None,
    })
}

/// Erreur d'une méthode de texte inconnue : le message, et la méthode la
/// plus proche s'il y en a une.
pub fn methode_inconnue(methode: &str) -> (String, Option<String>) {
    let noms = METHODES_TEXTE
        .iter()
        .copied()
        .chain(METHODES_FONCTIONS.iter().chain(METHODES_REGEX).map(|(m, _)| *m));
    (alloc::format!("Méthode '{methode}' inconnue sur texte."), crate::suggestion::suggerer(methode, noms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diviser() {
        assert_eq!(morceaux(" a  b c ", None, None), ["a", "b", "c"]);
        assert_eq!(morceaux(" a  b c ", None, Some(1)), ["a", "b c "]);
        assert_eq!(morceaux("abc", Some(""), Some(1)), ["a", "bc"]);
        assert_eq!(morceaux("a,b,c", Some(","), Some(1)), ["a", "b,c"]);
    }

    struct A(&'static str);
    impl Argument for A {
        fn afficher(&self) -> String {
            String::from(self.0)
        }
        fn en_entier(&self) -> Option<i64> {
            self.0.parse().ok()
        }
    }

    #[test]
    fn methodes() {
        assert_eq!(methode("bonjour", "sous_chaine", &[A("6"), A("2")]), Some(Rendu::Texte(String::new())));
        assert_eq!(methode("abc", "trouver", &[A("c")]), Some(Rendu::Entier(3)));
        assert_eq!(methode::<A>("x", "inconnue", &[]), None);
        assert_eq!(methode_inconnue("majuscle").1.as_deref(), Some("majuscule"));
    }

    #[test]
    fn remplacements() {
        assert_eq!(remplacer("aaa", "a", "b", Some(2)), "bba");
        assert_eq!(remplacer("ab", "", "-", Some(5)), "-a-b-");
        assert_eq!(est_genre("est_majuscules", "AB1"), Some(true));
        assert_eq!(est_genre("autre", "x"), None);
    }
}
