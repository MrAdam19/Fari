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

    #[test]
    fn remplacements() {
        assert_eq!(remplacer("aaa", "a", "b", Some(2)), "bba");
        assert_eq!(remplacer("ab", "", "-", Some(5)), "-a-b-");
        assert_eq!(est_genre("est_majuscules", "AB1"), Some(true));
        assert_eq!(est_genre("autre", "x"), None);
    }
}
