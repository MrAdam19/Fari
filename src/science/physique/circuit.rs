//! Circuits électriques linéaires : analyse nodale modifiée (comme SPICE),
//! en continu ou en régime sinusoïdal (impédances complexes).
//!
//! Composants : résistance `R`, condensateur `C`, bobine `L`, source de
//! tension `V` (aussi `E`, `U` : borne + puis borne −), source de courant
//! `I` (aussi `J` : le courant traverse la source du premier nœud vers le
//! second). La masse s'appelle `0`, `masse`, `gnd` ou `terre`.
//! En continu, un condensateur est un circuit ouvert et une bobine un
//! fil. En alternatif, les valeurs des sources sont des valeurs efficaces
//! (amplitude complexe), et une phase en degrés peut suivre.

use num_complex::Complex64 as C64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    Resistance,
    Condensateur,
    Bobine,
    SourceTension,
    SourceCourant,
}

#[derive(Clone, Debug)]
pub struct Composant {
    pub nom: String,
    pub sorte: Sorte,
    pub a: String,
    pub b: String,
    /// Valeur dans l'unité SI (Ω, F, H, V, A).
    pub valeur: f64,
    /// Phase (radians) d'une source.
    pub phase: f64,
}

pub fn sorte_de(nom: &str) -> Option<Sorte> {
    Some(match nom.chars().next()?.to_ascii_uppercase() {
        'R' => Sorte::Resistance,
        'C' => Sorte::Condensateur,
        'L' => Sorte::Bobine,
        'V' | 'E' | 'U' => Sorte::SourceTension,
        'I' | 'J' => Sorte::SourceCourant,
        _ => return None,
    })
}

pub fn est_masse(n: &str) -> bool {
    matches!(crate::science::normaliser(n).as_str(), "0" | "masse" | "gnd" | "terre" | "ground")
}

pub struct Solution {
    /// Nœuds (sans la masse) et leur potentiel.
    pub potentiels: Vec<(String, C64)>,
    /// Pour chaque composant : tension U = V(a) − V(b) et courant de a vers
    /// b à travers lui (pour une source : courant qu'elle débite par sa
    /// borne +, ou du premier nœud vers le second pour une source de
    /// courant).
    pub branches: Vec<(String, C64, C64)>,
}

/// Résout le circuit ; `omega` = 0 pour le continu.
pub fn resoudre(comps: &[Composant], omega: f64) -> Result<Solution, String> {
    if comps.is_empty() {
        return Err("circuit vide".into());
    }
    let mut noeuds: Vec<String> = Vec::new();
    for c in comps {
        for n in [&c.a, &c.b] {
            if !est_masse(n) && !noeuds.contains(n) {
                noeuds.push(n.clone());
            }
        }
    }
    if !comps.iter().any(|c| est_masse(&c.a) || est_masse(&c.b)) {
        return Err("le circuit n'a pas de masse : nommez « 0 » (ou « masse ») un de ses nœuds".into());
    }
    let idx = |n: &str| if est_masse(n) { None } else { noeuds.iter().position(|x| x == n) };
    // Inconnues supplémentaires : courants des sources de tension (et des
    // bobines en continu).
    let courant_inconnu = |c: &Composant| c.sorte == Sorte::SourceTension || (c.sorte == Sorte::Bobine && omega == 0.0);
    let extra: Vec<usize> = comps.iter().enumerate().filter(|(_, c)| courant_inconnu(c)).map(|(i, _)| i).collect();
    let n = noeuds.len() + extra.len();
    let mut g = vec![vec![C64::new(0.0, 0.0); n]; n];
    let mut rhs = vec![C64::new(0.0, 0.0); n];
    let j = C64::new(0.0, 1.0);
    let admittance = |c: &Composant| -> Option<C64> {
        match c.sorte {
            Sorte::Resistance => Some(C64::new(1.0 / c.valeur, 0.0)),
            Sorte::Condensateur if omega > 0.0 => Some(j * omega * c.valeur),
            Sorte::Bobine if omega > 0.0 => Some(C64::new(1.0, 0.0) / (j * omega * c.valeur)),
            _ => None,
        }
    };
    for c in comps {
        if c.sorte == Sorte::Resistance && c.valeur <= 0.0 {
            return Err(format!("{} : une résistance est positive", c.nom));
        }
        if matches!(c.sorte, Sorte::Condensateur | Sorte::Bobine) && c.valeur <= 0.0 {
            return Err(format!("{} : valeur positive attendue", c.nom));
        }
    }
    for c in comps {
        let (a, b) = (idx(&c.a), idx(&c.b));
        if let Some(y) = admittance(c) {
            if let Some(a) = a {
                g[a][a] += y;
            }
            if let Some(b) = b {
                g[b][b] += y;
            }
            if let (Some(a), Some(b)) = (a, b) {
                g[a][b] -= y;
                g[b][a] -= y;
            }
        } else if c.sorte == Sorte::SourceCourant {
            let i = C64::from_polar(c.valeur, c.phase);
            if let Some(a) = a {
                rhs[a] -= i;
            }
            if let Some(b) = b {
                rhs[b] += i;
            }
        }
    }
    for (k, &ci) in extra.iter().enumerate() {
        let c = &comps[ci];
        let r = noeuds.len() + k;
        let (a, b) = (idx(&c.a), idx(&c.b));
        if let Some(a) = a {
            g[a][r] += 1.0;
            g[r][a] += 1.0;
        }
        if let Some(b) = b {
            g[b][r] -= 1.0;
            g[r][b] -= 1.0;
        }
        rhs[r] = if c.sorte == Sorte::SourceTension { C64::from_polar(c.valeur, c.phase) } else { C64::new(0.0, 0.0) };
    }
    let x = gauss(g, rhs).ok_or("circuit mal posé : un nœud n'est relié à rien de déterminé (condensateur seul en continu, nœud isolé) ou deux sources de tension forment une boucle")?;
    let v = |nom: &str| idx(nom).map_or(C64::new(0.0, 0.0), |i| x[i]);
    let mut branches = Vec::new();
    for (ci, c) in comps.iter().enumerate() {
        let u = v(&c.a) - v(&c.b);
        let i = if let Some(k) = extra.iter().position(|&e| e == ci) {
            let ik = x[noeuds.len() + k];
            // Courant inconnu : de a vers b à travers le composant. Une
            // source débite −ik par sa borne +.
            if c.sorte == Sorte::SourceTension { -ik } else { ik }
        } else {
            match c.sorte {
                Sorte::SourceCourant => C64::from_polar(c.valeur, c.phase),
                _ => admittance(c).map_or(C64::new(0.0, 0.0), |y| u * y),
            }
        };
        branches.push((c.nom.clone(), u, i));
    }
    Ok(Solution { potentiels: noeuds.iter().map(|n| (n.clone(), v(n))).collect(), branches })
}

/// Élimination de Gauss avec pivot partiel.
fn gauss(mut a: Vec<Vec<C64>>, mut b: Vec<C64>) -> Option<Vec<C64>> {
    let n = b.len();
    let echelle = a.iter().flatten().map(|z| z.norm()).fold(0.0f64, f64::max).max(1e-300);
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| a[i][col].norm().total_cmp(&a[j][col].norm()))?;
        if a[p][col].norm() <= 1e-13 * echelle {
            return None;
        }
        a.swap(col, p);
        b.swap(col, p);
        for r in col + 1..n {
            let f = a[r][col] / a[col][col];
            if f.norm() == 0.0 {
                continue;
            }
            for k in col..n {
                let t = a[col][k] * f;
                a[r][k] -= t;
            }
            let t = b[col] * f;
            b[r] -= t;
        }
    }
    let mut x = vec![C64::new(0.0, 0.0); n];
    for i in (0..n).rev() {
        let s: C64 = (i + 1..n).map(|k| a[i][k] * x[k]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(nom: &str, a: &str, b: &str, v: f64) -> Composant {
        Composant { nom: nom.into(), sorte: sorte_de(nom).unwrap(), a: a.into(), b: b.into(), valeur: v, phase: 0.0 }
    }

    #[test]
    fn diviseur() {
        let s = resoudre(&[c("V1", "a", "0", 12.0), c("R1", "a", "b", 1000.0), c("R2", "b", "0", 2000.0)], 0.0).unwrap();
        let vb = s.potentiels.iter().find(|p| p.0 == "b").unwrap().1;
        assert!((vb.re - 8.0).abs() < 1e-12);
        let (_, u, i) = &s.branches[0];
        assert!((u.re - 12.0).abs() < 1e-12 && (i.re - 0.004).abs() < 1e-12, "{u} {i}");
        let (_, _, i) = &s.branches[1];
        assert!((i.re - 0.004).abs() < 1e-12);
    }

    #[test]
    fn source_de_courant_et_bobine() {
        // 1 mA dans 1 kΩ en série avec une bobine (fil en continu).
        let s = resoudre(&[c("I1", "0", "a", 0.001), c("L1", "a", "b", 0.1), c("R1", "b", "0", 1000.0)], 0.0).unwrap();
        let va = s.potentiels.iter().find(|p| p.0 == "a").unwrap().1;
        assert!((va.re - 1.0).abs() < 1e-12, "{va}");
        assert!((s.branches[1].2.re - 0.001).abs() < 1e-12);
    }

    #[test]
    fn filtre_rc() {
        // À la fréquence de coupure, |H| = 1/√2 et la phase vaut −45°.
        let (r, cap) = (1000.0, 1e-6);
        let w = 1.0 / (r * cap);
        let s = resoudre(&[c("V1", "e", "0", 1.0), c("R1", "e", "s", r), c("C1", "s", "0", cap)], w).unwrap();
        let vs = s.potentiels.iter().find(|p| p.0 == "s").unwrap().1;
        assert!((vs.norm() - 1.0 / 2f64.sqrt()).abs() < 1e-12);
        assert!((vs.arg().to_degrees() + 45.0).abs() < 1e-9);
    }

    #[test]
    fn mal_pose() {
        assert!(resoudre(&[c("V1", "a", "0", 5.0), c("C1", "a", "b", 1e-6)], 0.0).is_err());
        assert!(resoudre(&[c("R1", "a", "b", 5.0)], 0.0).is_err());
    }
}
