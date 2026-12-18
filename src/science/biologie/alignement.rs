//! Alignement de deux séquences : global (Needleman-Wunsch) ou local
//! (Smith-Waterman), avec pénalités de trou affines (Gotoh, 1982).
//! Protéines : matrice BLOSUM62 (NCBI) ; acides nucléiques : score
//! d'identité et de différence.

const LETTRES: &str = "ARNDCQEGHILKMFPSTWYVBZX*";
/// BLOSUM62, telle que distribuée par le NCBI (ftp.ncbi.nlm.nih.gov/blast/matrices).
#[rustfmt::skip]
const BLOSUM62: [[i8; 24]; 24] = [
    [4, -1, -2, -2, 0, -1, -1, 0, -2, -1, -1, -1, -1, -2, -1, 1, 0, -3, -2, 0, -2, -1, 0, -4],
    [-1, 5, 0, -2, -3, 1, 0, -2, 0, -3, -2, 2, -1, -3, -2, -1, -1, -3, -2, -3, -1, 0, -1, -4],
    [-2, 0, 6, 1, -3, 0, 0, 0, 1, -3, -3, 0, -2, -3, -2, 1, 0, -4, -2, -3, 3, 0, -1, -4],
    [-2, -2, 1, 6, -3, 0, 2, -1, -1, -3, -4, -1, -3, -3, -1, 0, -1, -4, -3, -3, 4, 1, -1, -4],
    [0, -3, -3, -3, 9, -3, -4, -3, -3, -1, -1, -3, -1, -2, -3, -1, -1, -2, -2, -1, -3, -3, -2, -4],
    [-1, 1, 0, 0, -3, 5, 2, -2, 0, -3, -2, 1, 0, -3, -1, 0, -1, -2, -1, -2, 0, 3, -1, -4],
    [-1, 0, 0, 2, -4, 2, 5, -2, 0, -3, -3, 1, -2, -3, -1, 0, -1, -3, -2, -2, 1, 4, -1, -4],
    [0, -2, 0, -1, -3, -2, -2, 6, -2, -4, -4, -2, -3, -3, -2, 0, -2, -2, -3, -3, -1, -2, -1, -4],
    [-2, 0, 1, -1, -3, 0, 0, -2, 8, -3, -3, -1, -2, -1, -2, -1, -2, -2, 2, -3, 0, 0, -1, -4],
    [-1, -3, -3, -3, -1, -3, -3, -4, -3, 4, 2, -3, 1, 0, -3, -2, -1, -3, -1, 3, -3, -3, -1, -4],
    [-1, -2, -3, -4, -1, -2, -3, -4, -3, 2, 4, -2, 2, 0, -3, -2, -1, -2, -1, 1, -4, -3, -1, -4],
    [-1, 2, 0, -1, -3, 1, 1, -2, -1, -3, -2, 5, -1, -3, -1, 0, -1, -3, -2, -2, 0, 1, -1, -4],
    [-1, -1, -2, -3, -1, 0, -2, -3, -2, 1, 2, -1, 5, 0, -2, -1, -1, -1, -1, 1, -3, -1, -1, -4],
    [-2, -3, -3, -3, -2, -3, -3, -3, -1, 0, 0, -3, 0, 6, -4, -2, -2, 1, 3, -1, -3, -3, -1, -4],
    [-1, -2, -2, -1, -3, -1, -1, -2, -2, -3, -3, -1, -2, -4, 7, -1, -1, -4, -3, -2, -2, -1, -2, -4],
    [1, -1, 1, 0, -1, 0, 0, 0, -1, -2, -2, 0, -1, -2, -1, 4, 1, -3, -2, -2, 0, 0, 0, -4],
    [0, -1, 0, -1, -1, -1, -1, -2, -2, -1, -1, -1, -1, -2, -1, 1, 5, -2, -2, 0, -1, -1, 0, -4],
    [-3, -3, -4, -4, -2, -2, -3, -2, -2, -3, -2, -3, -1, 1, -4, -3, -2, 11, 2, -3, -4, -3, -2, -4],
    [-2, -2, -2, -3, -2, -1, -2, -3, 2, -1, -1, -2, -1, 3, -3, -2, -2, 2, 7, -1, -3, -2, -1, -4],
    [0, -3, -3, -3, -1, -2, -2, -3, -3, 3, 1, -2, 1, -1, -2, -2, 0, -3, -1, 4, -3, -2, -1, -4],
    [-2, -1, 3, 4, -3, 0, 1, -1, 0, -3, -4, 0, -3, -3, -2, 0, -1, -4, -3, -3, 4, 1, -1, -4],
    [-1, 0, 0, 1, -3, 3, 4, -2, 0, -3, -3, 1, -1, -3, -1, 0, -1, -3, -2, -2, 1, 4, -1, -4],
    [0, -1, -1, -1, -2, -1, -1, -1, -1, -1, -1, -1, -1, -1, -2, 0, 0, -2, -1, -1, -1, -1, -1, -4],
    [-4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, 1],
];

pub enum Score {
    Blosum62,
    Identite { identique: i32, different: i32 },
}

impl Score {
    fn de(&self, a: char, b: char) -> i32 {
        match self {
            Score::Blosum62 => {
                let i = LETTRES.find(a).unwrap_or(22);
                let j = LETTRES.find(b).unwrap_or(22);
                BLOSUM62[i][j] as i32
            }
            Score::Identite { identique, different } => {
                let (a, b) = (if a == 'U' { 'T' } else { a }, if b == 'U' { 'T' } else { b });
                if a == b && a != 'N' { *identique } else { *different }
            }
        }
    }
}

pub struct Alignement {
    pub a: String,
    pub b: String,
    pub score: i32,
    /// Positions de début (1 = premier résidu) dans chaque séquence.
    pub debut_a: usize,
    pub debut_b: usize,
}

impl Alignement {
    pub fn identite(&self) -> f64 {
        let n = self.a.chars().count();
        if n == 0 {
            return 0.0;
        }
        let same = self.a.chars().zip(self.b.chars()).filter(|(x, y)| x == y && *x != '-').count();
        100.0 * same as f64 / n as f64
    }

    pub fn trous(&self) -> usize {
        self.a.chars().chain(self.b.chars()).filter(|c| *c == '-').count()
    }

    /// Trois lignes : séquence a, correspondances (`|` identique, `:`
    /// score positif, espace sinon), séquence b.
    pub fn texte(&self, score: &Score) -> String {
        let milieu: String = self.a.chars().zip(self.b.chars()).map(|(x, y)| {
            if x == '-' || y == '-' {
                ' '
            } else if x == y {
                '|'
            } else if score.de(x, y) > 0 {
                ':'
            } else {
                ' '
            }
        }).collect();
        format!("{}\n{}\n{}", self.a, milieu, self.b)
    }
}

const MOINS_INF: i32 = i32::MIN / 4;

/// `ouverture` et `extension` sont des pénalités positives : un trou de
/// longueur k coûte ouverture + (k − 1)·extension.
pub fn aligner(a: &str, b: &str, score: &Score, ouverture: i32, extension: i32, local: bool) -> Alignement {
    let x: Vec<char> = a.chars().collect();
    let y: Vec<char> = b.chars().collect();
    let (n, m) = (x.len(), y.len());
    // États : 0 = paire (M), 1 = trou dans b (X : x avance), 2 = trou dans
    // a (Y : y avance) ; 3 = début (alignement local).
    let mut v = [vec![vec![MOINS_INF; m + 1]; n + 1], vec![vec![MOINS_INF; m + 1]; n + 1], vec![vec![MOINS_INF; m + 1]; n + 1]];
    let mut p = [vec![vec![3u8; m + 1]; n + 1], vec![vec![3u8; m + 1]; n + 1], vec![vec![3u8; m + 1]; n + 1]];
    v[0][0][0] = 0;
    if !local {
        for i in 1..=n {
            v[1][i][0] = -ouverture - (i as i32 - 1) * extension;
            p[1][i][0] = if i == 1 { 0 } else { 1 };
        }
        for j in 1..=m {
            v[2][0][j] = -ouverture - (j as i32 - 1) * extension;
            p[2][0][j] = if j == 1 { 0 } else { 2 };
        }
    }
    let meilleur_de = |c: [i32; 3]| -> (i32, u8) {
        let k = (0..3).max_by_key(|&k| (c[k], std::cmp::Reverse(k))).unwrap_or(0);
        (c[k], k as u8)
    };
    let mut meilleur = (0, 0, 0);
    for i in 1..=n {
        for j in 1..=m {
            let s = score.de(x[i - 1], y[j - 1]);
            let (d, k) = meilleur_de([v[0][i - 1][j - 1], v[1][i - 1][j - 1], v[2][i - 1][j - 1]]);
            if local && d <= 0 {
                v[0][i][j] = s;
                p[0][i][j] = 3;
            } else {
                v[0][i][j] = d + s;
                p[0][i][j] = k;
            }
            let (d, k) = meilleur_de([v[0][i - 1][j] - ouverture, v[1][i - 1][j] - extension, v[2][i - 1][j] - ouverture]);
            v[1][i][j] = d;
            p[1][i][j] = k;
            let (d, k) = meilleur_de([v[0][i][j - 1] - ouverture, v[1][i][j - 1] - ouverture, v[2][i][j - 1] - extension]);
            v[2][i][j] = d;
            p[2][i][j] = k;
            if local && v[0][i][j] > meilleur.0 {
                meilleur = (v[0][i][j], i, j);
            }
        }
    }
    let (mut i, mut j, mut etat, total) = if local {
        (meilleur.1, meilleur.2, 0u8, meilleur.0)
    } else {
        let (d, k) = meilleur_de([v[0][n][m], v[1][n][m], v[2][n][m]]);
        (n, m, k, d)
    };
    let (mut ra, mut rb) = (Vec::new(), Vec::new());
    if !(local && total <= 0) {
        while (i > 0 || j > 0) && etat != 3 {
            let pred = p[etat as usize][i][j];
            match etat {
                0 => {
                    ra.push(x[i - 1]);
                    rb.push(y[j - 1]);
                    i -= 1;
                    j -= 1;
                }
                1 => {
                    ra.push(x[i - 1]);
                    rb.push('-');
                    i -= 1;
                }
                _ => {
                    ra.push('-');
                    rb.push(y[j - 1]);
                    j -= 1;
                }
            }
            etat = pred;
        }
    }
    ra.reverse();
    rb.reverse();
    Alignement { a: ra.into_iter().collect(), b: rb.into_iter().collect(), score: total.max(if local { 0 } else { total }), debut_a: i + 1, debut_b: j + 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_adn() {
        let s = Score::Identite { identique: 1, different: -1 };
        let a = aligner("GATTACA", "GCATGCA", &s, 2, 2, false);
        assert_eq!(a.a.replace('-', ""), "GATTACA");
        assert_eq!(a.b.replace('-', ""), "GCATGCA");
        assert_eq!(a.a.len(), a.b.len());
        let a = aligner("ACGTACGT", "ACGTACGT", &s, 2, 1, false);
        assert_eq!((a.score, a.identite()), (8, 100.0));
        // Deux alignements optimaux (ACGT-- et ACG--T) : même score.
        let a = aligner("ACGTTT", "ACGT", &s, 2, 1, false);
        assert_eq!(a.b.replace('-', ""), "ACGT");
        assert_eq!(a.b.matches('-').count(), 2);
        assert_eq!(a.score, 4 - 2 - 1);
    }

    #[test]
    fn local_proteine() {
        let a = aligner("HEAGAWGHEE", "PAWHEAE", &Score::Blosum62, 10, 1, true);
        assert!(a.score > 0);
        assert!(a.a.contains("AW") || a.a.contains("HE"), "{} / {}", a.a, a.b);
        let a = aligner("MKTAYIAKQR", "MKTAYIAKQR", &Score::Blosum62, 11, 1, false);
        assert_eq!(a.identite(), 100.0);
    }
}
