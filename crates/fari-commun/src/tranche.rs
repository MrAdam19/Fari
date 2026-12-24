//! Tranches `x[debut..fin pas p]` : positions lues ou écrites, communes à
//! l'interpréteur et aux programmes compilés.
//!
//! Les bornes sont celles du programme : à partir de 1, fin comprise,
//! négatives depuis la fin ; `None` : borne absente (ou qui n'est pas un
//! entier). Les positions rendues partent de 0.

use alloc::vec::Vec;

/// Positions lues par `[debut..fin]` avec le pas `pas` (non nul ; négatif :
/// de la fin vers le début).
pub fn indices(len: usize, debut: Option<i64>, fin: Option<i64>, pas: i64) -> Vec<usize> {
    let n = len as i64;
    let si = debut.map(|d| if d >= 0 { (d - 1).max(0) } else { (n + d).max(0) }).unwrap_or(0).min(n) as usize;
    let ei = fin.map(|f| if f >= 0 { f.min(n) } else { (n + f + 1).max(0) }).unwrap_or(n) as usize;
    if si >= ei {
        return Vec::new();
    }
    if pas > 0 {
        (si..ei).step_by(pas as usize).collect()
    } else {
        (si..ei).rev().step_by(pas.unsigned_abs() as usize).collect()
    }
}

/// Début et fin (exclue) d'une affectation de tranche, à partir de 0 (la fin
/// peut dépasser la longueur : l'appelant la borne).
pub fn bornes_affectation(len: usize, debut: Option<i64>, fin: Option<i64>) -> (usize, usize) {
    let n = len as i64;
    let si = debut.map(|d| if d >= 0 { (d - 1).max(0) } else { (n + d).max(0) } as usize).unwrap_or(0);
    let ei = fin.map(|f| if f >= 0 { f.min(n) } else { (n + f + 1).max(0) } as usize).unwrap_or(len);
    (si, ei)
}

/// Positions écrites par une affectation de tranche étendue (pas ≠ 1), dans
/// l'ordre de la lecture.
pub fn indices_affectation(len: usize, si: usize, ei: usize, pas: i64) -> Vec<usize> {
    if pas > 0 {
        (si..ei.min(len)).step_by(pas as usize).collect()
    } else {
        let hi = ei.saturating_sub(1);
        (si..=hi).rev().step_by(pas.unsigned_abs() as usize).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn lecture() {
        assert_eq!(indices(5, Some(2), Some(4), 1), vec![1, 2, 3]);
        assert_eq!(indices(5, None, None, 2), vec![0, 2, 4]);
        assert_eq!(indices(5, None, None, -1), vec![4, 3, 2, 1, 0]);
        assert_eq!(indices(5, Some(-2), None, 1), vec![3, 4]);
        assert_eq!(indices(5, Some(4), Some(2), 1), Vec::<usize>::new());
        assert_eq!(indices(3, Some(0), Some(99), 1), vec![0, 1, 2]);
        assert_eq!(indices(3, None, None, i64::MIN), vec![2]);
    }

    #[test]
    fn affectation() {
        assert_eq!(bornes_affectation(5, Some(2), Some(3)), (1, 3));
        assert_eq!(bornes_affectation(5, None, None), (0, 5));
        assert_eq!(bornes_affectation(5, Some(-1), Some(-1)), (4, 5));
        assert_eq!(bornes_affectation(2, Some(9), None), (8, 2));
        assert_eq!(indices_affectation(5, 0, 5, 2), vec![0, 2, 4]);
        assert_eq!(indices_affectation(5, 0, 5, -2), vec![4, 2, 0]);
        assert_eq!(indices_affectation(5, 0, 0, -1), vec![0]);
    }
}
