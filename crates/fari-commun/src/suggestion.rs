//! Suggestions « Vouliez-vous dire… ? » pour un nom inconnu (fonction,
//! méthode, variable…).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Distance d'édition (Levenshtein, inversions de voisines comprises).
pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (la, lb) = (a.len(), b.len());
    if la == 0 {
        return lb;
    }
    if lb == 0 {
        return la;
    }
    let mut dp = vec![vec![0usize; lb + 1]; la + 1];
    for (i, ligne) in dp.iter_mut().enumerate() {
        ligne[0] = i;
    }
    for (j, case) in dp[0].iter_mut().enumerate() {
        *case = j;
    }
    for i in 1..=la {
        for j in 1..=lb {
            let cout = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1).min(dp[i][j - 1] + 1).min(dp[i - 1][j - 1] + cout);
            // Deux lettres voisines inversées (`gti` → `git`) : une seule faute.
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                dp[i][j] = dp[i][j].min(dp[i - 2][j - 2] + 1);
            }
        }
    }
    dp[la][lb]
}

/// Fautes tolérées selon la longueur du nom : aucune pour une seule lettre
/// (tout nom d'une ou deux lettres serait « proche » : `f` → `e`).
fn seuil(longueur: usize) -> usize {
    match longueur {
        0..=1 => 0,
        2..=3 => 1,
        4..=6 => 2,
        _ => 3,
    }
}

/// Le nom de `candidats` le plus proche de `cible` (faute de frappe
/// probable) ; `None` si rien n'est assez proche pour être utile.
pub fn suggerer<'a, I: IntoIterator<Item = &'a str>>(cible: &str, candidats: I) -> Option<String> {
    let limite = seuil(cible.chars().count());
    let premiere = cible.chars().next();
    // À distance égale : même première lettre d'abord, puis l'ordre
    // alphabétique (résultat stable, quel que soit l'ordre des candidats).
    let mut meilleur: Option<(usize, bool, &str)> = None;
    for c in candidats {
        if c == cible {
            continue;
        }
        let d = distance(cible, c);
        let cle = (d, c.chars().next() != premiere, c);
        if d <= limite && meilleur.is_none_or(|m| cle < m) {
            meilleur = Some(cle);
        }
    }
    meilleur.map(|(_, _, s)| String::from(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions() {
        assert_eq!(distance("gti", "git"), 1);
        assert_eq!(suggerer("longeur", ["longueur", "len"]).as_deref(), Some("longueur"));
        assert_eq!(suggerer("zzqqxx", ["longueur"]), None);
        assert_eq!(suggerer("f", ["e", "pi", "fa"]), None);
        assert_eq!(suggerer("ln", ["lg", "exp"]).as_deref(), Some("lg"));
    }
}
