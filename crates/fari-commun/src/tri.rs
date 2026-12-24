//! Tri stable par fusion, avec une comparaison qui peut échouer.
//!
//! Le tri de la bibliothèque de Rust ne convient pas : avec une comparaison
//! incohérente, son résultat dépend de l'algorithme (qui change d'une
//! version de Rust à l'autre), et il ne sait pas s'arrêter sur une erreur.
//! Ici, l'ordre des comparaisons est fixé par ce code : la première
//! comparaison qui échoue est la même dans l'interpréteur et dans un
//! programme compilé, et le tri s'arrête dessus.

use alloc::vec::Vec;

/// Trie `v` (stable) selon `inferieur(a, b)` : « a < b ». La première
/// comparaison qui échoue arrête le tri et rend son erreur.
///
/// Ordre des comparaisons : tri par fusion descendant ; une suite de `n`
/// éléments est coupée en `n / 2` (à gauche) et le reste, chaque moitié est
/// triée (la gauche d'abord), puis la fusion compare l'élément de droite à
/// celui de gauche (`inferieur(droite, gauche)`) et prend celui de droite
/// seulement s'il est strictement inférieur.
pub fn trier<T, E>(v: Vec<T>, inferieur: &mut impl FnMut(&T, &T) -> Result<bool, E>) -> Result<Vec<T>, E> {
    if v.len() <= 1 {
        return Ok(v);
    }
    let mut gauche = v;
    let droite = gauche.split_off(gauche.len() / 2);
    let gauche = trier(gauche, inferieur)?;
    let droite = trier(droite, inferieur)?;
    let mut resultat = Vec::with_capacity(gauche.len() + droite.len());
    let mut g = gauche.into_iter().peekable();
    let mut d = droite.into_iter().peekable();
    loop {
        let prendre_droite = match (g.peek(), d.peek()) {
            (Some(a), Some(b)) => inferieur(b, a)?,
            (Some(_), None) => false,
            (None, Some(_)) => true,
            (None, None) => break,
        };
        let suivant = if prendre_droite { d.next() } else { g.next() };
        resultat.extend(suivant);
    }
    Ok(resultat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn lt(a: &i32, b: &i32) -> Result<bool, ()> {
        Ok(a < b)
    }

    #[test]
    fn trie() {
        for v in [vec![], vec![1], vec![2, 1], vec![3, 1, 2], vec![5, 3, 9, 1, 1, 0, -4, 7, 2, 8, 6]] {
            let mut attendu = v.clone();
            attendu.sort();
            assert_eq!(trier(v, &mut lt).unwrap(), attendu);
        }
    }

    #[test]
    fn stable() {
        let v = vec![(2, 'a'), (1, 'b'), (2, 'c'), (1, 'd'), (0, 'e'), (2, 'f')];
        let r = trier(v, &mut |a: &(i32, char), b: &(i32, char)| Ok::<_, ()>(a.0 < b.0)).unwrap();
        assert_eq!(r, vec![(0, 'e'), (1, 'b'), (1, 'd'), (2, 'a'), (2, 'c'), (2, 'f')]);
    }

    #[test]
    fn premiere_erreur() {
        // [3, X, 1] : [3] | [X, 1] ; la moitié droite compare d'abord (1, X).
        let mut vues = Vec::new();
        let r = trier(vec![3, -1, 1], &mut |a: &i32, b: &i32| {
            vues.push((*a, *b));
            if *a < 0 || *b < 0 { Err((*a, *b)) } else { Ok(a < b) }
        });
        assert_eq!(r, Err((1, -1)));
        assert_eq!(vues, vec![(1, -1)]);
    }

    #[test]
    fn ordre_des_comparaisons() {
        let mut vues = Vec::new();
        trier(vec![4, 3, 2, 1], &mut |a: &i32, b: &i32| {
            vues.push((*a, *b));
            Ok::<_, ()>(a < b)
        })
        .unwrap();
        // [4, 3] → (3, 4) ; [2, 1] → (1, 2) ; fusion [3, 4] [1, 2] → (1, 3), (2, 3).
        assert_eq!(vues, vec![(3, 4), (1, 2), (1, 3), (2, 3)]);
    }
}
