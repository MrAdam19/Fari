//! Ajustement de modèles à des mesures : moindres carrés pondérés par les
//! incertitudes (Levenberg-Marquardt), incertitudes des paramètres
//! (matrice de covariance), χ² et probabilité, incertitudes sur x par la
//! méthode de la variance effective.

use crate::maths::proba;

/// Modèle à ajuster : `y = f(x, p)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Modele {
    /// y = a·x
    Lineaire,
    /// y = a·x + b
    Affine,
    /// y = c₀ + c₁·x + … + cₙ·xⁿ
    Polynome(usize),
    /// y = a·e^(b·x)
    Exponentielle,
    /// y = a·e^(−x/τ) + c
    Decroissance,
    /// y = a·xᵇ
    Puissance,
    /// y = a·ln(x) + b
    Logarithme,
    /// y = A·e^(−(x−μ)²/(2σ²))
    Gauss,
    /// y = A / (1 + ((x − x₀)/γ)²)
    Lorentz,
    /// y = A·sin(ω·x + φ) + c
    Sinus,
    /// y = K / (1 + e^(−r·(x − x₀)))
    Logistique,
    /// Fonction donnée (nombre de paramètres).
    Libre(usize),
}

impl Modele {
    pub fn depuis_nom(n: &str) -> Option<Modele> {
        Some(match n {
            "lineaire" | "proportionnel" | "proportionnelle" | "proportionnalite" => Modele::Lineaire,
            "affine" | "droite" => Modele::Affine,
            "parabole" | "quadratique" | "polynome2" => Modele::Polynome(2),
            "cubique" | "polynome3" => Modele::Polynome(3),
            "exponentielle" | "exp" => Modele::Exponentielle,
            "decroissance" | "decroissance_exponentielle" | "exponentielle_decroissante" | "relaxation" => Modele::Decroissance,
            "puissance" | "loi_puissance" => Modele::Puissance,
            "logarithme" | "logarithmique" | "ln" => Modele::Logarithme,
            "gauss" | "gaussienne" | "normale" => Modele::Gauss,
            "lorentz" | "lorentzienne" | "resonance" => Modele::Lorentz,
            "sinus" | "sinusoide" | "sinusoidale" => Modele::Sinus,
            "logistique" | "sigmoide" => Modele::Logistique,
            _ => {
                let d = n.strip_prefix("polynome").map(|r| r.trim_start_matches('_'))?;
                Modele::Polynome(d.parse().ok().filter(|d| (1..=10).contains(d))?)
            }
        })
    }

    pub fn nom(&self) -> String {
        match self {
            Modele::Lineaire => "linéaire".into(),
            Modele::Affine => "affine".into(),
            Modele::Polynome(d) => format!("polynôme de degré {d}"),
            Modele::Exponentielle => "exponentielle".into(),
            Modele::Decroissance => "décroissance exponentielle".into(),
            Modele::Puissance => "loi de puissance".into(),
            Modele::Logarithme => "logarithmique".into(),
            Modele::Gauss => "gaussienne".into(),
            Modele::Lorentz => "lorentzienne".into(),
            Modele::Sinus => "sinusoïde".into(),
            Modele::Logistique => "logistique".into(),
            Modele::Libre(_) => "modèle donné".into(),
        }
    }

    /// Noms des paramètres.
    pub fn parametres(&self) -> Vec<String> {
        let v: &[&str] = match self {
            Modele::Lineaire => &["a"],
            Modele::Affine => &["a", "b"],
            Modele::Polynome(d) => return (0..=*d).map(|k| format!("c{k}")).collect(),
            Modele::Exponentielle => &["a", "b"],
            Modele::Decroissance => &["a", "tau", "c"],
            Modele::Puissance => &["a", "b"],
            Modele::Logarithme => &["a", "b"],
            Modele::Gauss => &["A", "mu", "sigma"],
            Modele::Lorentz => &["A", "x0", "gamma"],
            Modele::Sinus => &["A", "omega", "phi", "c"],
            Modele::Logistique => &["K", "r", "x0"],
            Modele::Libre(n) => return (1..=*n).map(|k| format!("p{k}")).collect(),
        };
        v.iter().map(|s| s.to_string()).collect()
    }

    /// Formule lisible (paramètres par leur nom).
    pub fn formule(&self) -> String {
        match self {
            Modele::Lineaire => "y = a·x".into(),
            Modele::Affine => "y = a·x + b".into(),
            Modele::Polynome(d) => {
                let mut t = "y = c0".to_string();
                for k in 1..=*d {
                    t.push_str(&if k == 1 { " + c1·x".to_string() } else { format!(" + c{k}·x{}", crate::science::unite::exposant(k as i8)) });
                }
                t
            }
            Modele::Exponentielle => "y = a·exp(b·x)".into(),
            Modele::Decroissance => "y = a·exp(−x/τ) + c".into(),
            Modele::Puissance => "y = a·x^b".into(),
            Modele::Logarithme => "y = a·ln(x) + b".into(),
            Modele::Gauss => "y = A·exp(−(x − μ)²/(2σ²))".into(),
            Modele::Lorentz => "y = A/(1 + ((x − x0)/γ)²)".into(),
            Modele::Sinus => "y = A·sin(ω·x + φ) + c".into(),
            Modele::Logistique => "y = K/(1 + exp(−r·(x − x0)))".into(),
            Modele::Libre(_) => String::new(),
        }
    }

    /// Valeur du modèle (hors modèle libre).
    pub fn f(&self, x: f64, p: &[f64]) -> f64 {
        match self {
            Modele::Lineaire => p[0] * x,
            Modele::Affine => p[0] * x + p[1],
            Modele::Polynome(_) => p.iter().rev().fold(0.0, |acc, c| acc * x + c),
            Modele::Exponentielle => p[0] * (p[1] * x).exp(),
            Modele::Decroissance => p[0] * (-x / p[1]).exp() + p[2],
            Modele::Puissance => p[0] * x.powf(p[1]),
            Modele::Logarithme => p[0] * x.ln() + p[1],
            Modele::Gauss => p[0] * (-(x - p[1]).powi(2) / (2.0 * p[2] * p[2])).exp(),
            Modele::Lorentz => p[0] / (1.0 + ((x - p[1]) / p[2]).powi(2)),
            Modele::Sinus => p[0] * (p[1] * x + p[2]).sin() + p[3],
            Modele::Logistique => p[0] / (1.0 + (-p[1] * (x - p[2])).exp()),
            Modele::Libre(_) => f64::NAN,
        }
    }

    /// Modèle linéaire en ses paramètres : résolu exactement.
    pub fn est_lineaire(&self) -> bool {
        matches!(self, Modele::Lineaire | Modele::Affine | Modele::Polynome(_))
    }
}

/// Résultat d'un ajustement.
#[derive(Clone, Debug)]
pub struct Resultat {
    pub p: Vec<f64>,
    /// Matrice de covariance des paramètres.
    pub cov: Vec<Vec<f64>>,
    pub chi2: f64,
    pub ddl: usize,
    /// Probabilité d'un χ² au moins aussi grand (si les incertitudes sont justes).
    pub p_valeur: f64,
    pub r2: f64,
    pub residus: Vec<f64>,
    /// Incertitudes utilisées (variance effective comprise).
    pub sigmas: Vec<f64>,
    /// Les incertitudes des paramètres viennent de la dispersion des points
    /// (aucune incertitude donnée).
    pub dispersion: bool,
    pub iterations: usize,
}

/// Résolution de A·x = b (Gauss avec pivot partiel) ; None si singulière.
pub fn resoudre(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let piv = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[piv][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, piv);
        b.swap(c, piv);
        for l in c + 1..n {
            let k = a[l][c] / a[c][c];
            if k != 0.0 {
                for j in c..n {
                    a[l][j] -= k * a[c][j];
                }
                b[l] -= k * b[c];
            }
        }
    }
    let mut x = vec![0.0; n];
    for c in (0..n).rev() {
        let s: f64 = (c + 1..n).map(|j| a[c][j] * x[j]).sum();
        x[c] = (b[c] - s) / a[c][c];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Inverse d'une matrice symétrique (Gauss-Jordan) ; None si singulière.
pub fn inverser(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = a.iter().enumerate().map(|(i, l)| {
        let mut r = l.clone();
        r.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
        r
    }).collect();
    for c in 0..n {
        let piv = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[piv][c].abs() < 1e-300 {
            return None;
        }
        m.swap(c, piv);
        let d = m[c][c];
        for v in m[c].iter_mut() {
            *v /= d;
        }
        for l in 0..n {
            if l != c {
                let k = m[l][c];
                if k != 0.0 {
                    for j in 0..2 * n {
                        m[l][j] -= k * m[c][j];
                    }
                }
            }
        }
    }
    let inv: Vec<Vec<f64>> = m.into_iter().map(|l| l[n..].to_vec()).collect();
    inv.iter().flatten().all(|v| v.is_finite()).then_some(inv)
}

/// Droite des moindres carrés pondérés : (pente, ordonnée).
fn droite(xs: &[f64], ys: &[f64], w: &[f64]) -> Option<(f64, f64)> {
    let sw: f64 = w.iter().sum();
    let sx: f64 = xs.iter().zip(w).map(|(x, w)| w * x).sum();
    let sy: f64 = ys.iter().zip(w).map(|(y, w)| w * y).sum();
    let sxx: f64 = xs.iter().zip(w).map(|(x, w)| w * x * x).sum();
    let sxy: f64 = xs.iter().zip(ys).zip(w).map(|((x, y), w)| w * x * y).sum();
    let d = sw * sxx - sx * sx;
    if d.abs() < 1e-300 || sw == 0.0 {
        return None;
    }
    let a = (sw * sxy - sx * sy) / d;
    Some((a, (sy - a * sx) / sw))
}

/// Valeurs de départ raisonnables pour les modèles non linéaires.
pub fn depart(m: &Modele, xs: &[f64], ys: &[f64]) -> Option<Vec<f64>> {
    let n = xs.len();
    let un = vec![1.0; n];
    let (imax, ymax) = ys.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let ymin = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let (xmin, xmax) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| (a.min(x), b.max(x)));
    let etendue = (xmax - xmin).max(1e-300);
    Some(match m {
        Modele::Lineaire | Modele::Affine | Modele::Polynome(_) | Modele::Libre(_) => return None,
        Modele::Exponentielle => {
            let s = if ys.iter().filter(|y| **y < 0.0).count() * 2 > n { -1.0 } else { 1.0 };
            let (px, py): (Vec<f64>, Vec<f64>) = xs.iter().zip(ys).filter(|(_, y)| s * **y > 0.0).map(|(x, y)| (*x, (s * y).ln())).unzip();
            let (b, ln_a) = droite(&px, &py, &vec![1.0; px.len()])?;
            vec![s * ln_a.exp(), b]
        }
        Modele::Decroissance => {
            // Asymptote : la dernière valeur, un peu au-delà ; puis ln|y − c|.
            let ordre = {
                let mut i: Vec<usize> = (0..n).collect();
                i.sort_by(|a, b| xs[*a].total_cmp(&xs[*b]));
                i
            };
            let fin = ys[ordre[n - 1]];
            let debut = ys[ordre[0]];
            let c = fin - 0.05 * (debut - fin);
            let s = (debut - c).signum();
            let (px, py): (Vec<f64>, Vec<f64>) = xs.iter().zip(ys).filter(|(_, y)| s * (**y - c) > 0.0).map(|(x, y)| (*x, (s * (y - c)).ln())).unzip();
            let (b, ln_a) = droite(&px, &py, &vec![1.0; px.len()])?;
            let tau = if b < 0.0 { -1.0 / b } else { etendue / 3.0 };
            vec![s * ln_a.exp(), tau, c]
        }
        Modele::Puissance => {
            let (px, py): (Vec<f64>, Vec<f64>) = xs.iter().zip(ys).filter(|(x, y)| **x > 0.0 && **y > 0.0).map(|(x, y)| (x.ln(), y.ln())).unzip();
            let (b, ln_a) = droite(&px, &py, &vec![1.0; px.len()])?;
            vec![ln_a.exp(), b]
        }
        Modele::Logarithme => {
            let (px, py): (Vec<f64>, Vec<f64>) = xs.iter().zip(ys).filter(|(x, _)| **x > 0.0).map(|(x, y)| (x.ln(), *y)).unzip();
            let (a, b) = droite(&px, &py, &vec![1.0; px.len()])?;
            vec![a, b]
        }
        Modele::Gauss | Modele::Lorentz => {
            // Largeur à mi-hauteur.
            let moitie = ymax / 2.0;
            let au_dessus: Vec<f64> = xs.iter().zip(ys).filter(|(_, y)| **y >= moitie).map(|(x, _)| *x).collect();
            let lmh = au_dessus.iter().copied().fold(f64::NEG_INFINITY, f64::max) - au_dessus.iter().copied().fold(f64::INFINITY, f64::min);
            let lmh = if lmh > 0.0 { lmh } else { etendue / 4.0 };
            match m {
                Modele::Gauss => vec![ymax, xs[imax], lmh / 2.354_820_045],
                _ => vec![ymax, xs[imax], lmh / 2.0],
            }
        }
        Modele::Sinus => {
            let c = ys.iter().sum::<f64>() / n as f64;
            let a = (ymax - ymin) / 2.0;
            // Pulsation : passages par la moyenne (points rangés selon x).
            let mut i: Vec<usize> = (0..n).collect();
            i.sort_by(|p, q| xs[*p].total_cmp(&xs[*q]));
            let mut passages = Vec::new();
            for k in 1..n {
                let (y0, y1) = (ys[i[k - 1]] - c, ys[i[k]] - c);
                if y0 == 0.0 || y0 * y1 < 0.0 {
                    let (x0, x1) = (xs[i[k - 1]], xs[i[k]]);
                    passages.push(if y1 == y0 { x0 } else { x0 + (x1 - x0) * y0 / (y0 - y1) });
                }
            }
            let omega = if passages.len() >= 2 {
                let demi = (passages[passages.len() - 1] - passages[0]) / (passages.len() - 1) as f64;
                std::f64::consts::PI / demi
            } else {
                2.0 * std::f64::consts::PI / etendue
            };
            // Phase : la meilleure de 24 essais.
            let phi = (0..24).map(|k| k as f64 * std::f64::consts::PI / 12.0).min_by(|p, q| {
                let e = |phi: f64| xs.iter().zip(ys).map(|(x, y)| (a * (omega * x + phi).sin() + c - y).powi(2)).sum::<f64>();
                e(*p).total_cmp(&e(*q))
            })?;
            vec![a, omega, phi, c]
        }
        Modele::Logistique => {
            let k = ymax * 1.05;
            let mut i: Vec<usize> = (0..n).collect();
            i.sort_by(|p, q| xs[*p].total_cmp(&xs[*q]));
            let x0 = i.iter().map(|&j| (xs[j], ys[j])).min_by(|a, b| (a.1 - k / 2.0).abs().total_cmp(&(b.1 - k / 2.0).abs()))?.0;
            let (px, py): (Vec<f64>, Vec<f64>) = xs.iter().zip(ys).filter(|(_, y)| **y > 0.0 && **y < k).map(|(x, y)| (*x, (y / (k - y)).ln())).unzip();
            let r = droite(&px, &py, &un[..px.len()]).map(|(r, _)| r).filter(|r| r.is_finite() && *r != 0.0).unwrap_or(4.0 / etendue);
            vec![k, r, x0]
        }
    })
}

/// Moindres carrés pondérés exacts pour un modèle linéaire en ses
/// paramètres (fonctions de base φₖ(x)).
fn lineaire(m: &Modele, xs: &[f64], ys: &[f64], s: &[f64]) -> Option<Vec<f64>> {
    let base = |x: f64| -> Vec<f64> {
        match m {
            Modele::Lineaire => vec![x],
            Modele::Affine => vec![x, 1.0],
            Modele::Polynome(d) => (0..=*d).map(|k| x.powi(k as i32)).collect(),
            _ => vec![],
        }
    };
    let k = m.parametres().len();
    let mut a = vec![vec![0.0; k]; k];
    let mut b = vec![0.0; k];
    for ((x, y), s) in xs.iter().zip(ys).zip(s) {
        let phi = base(*x);
        let w = 1.0 / (s * s);
        for i in 0..k {
            b[i] += w * phi[i] * y;
            for j in 0..k {
                a[i][j] += w * phi[i] * phi[j];
            }
        }
    }
    resoudre(a, b)
}

/// Ajuste `f(x, p)` aux points (x, y) d'incertitudes `sy` (et `sx`).
/// `f` peut échouer (fonction Fari) : l'erreur remonte.
pub fn ajuster<F>(
    m: &Modele,
    f: &mut F,
    xs: &[f64],
    ys: &[f64],
    sy: Option<&[f64]>,
    sx: Option<&[f64]>,
    p0: Vec<f64>,
) -> Result<Resultat, String>
where
    F: FnMut(f64, &[f64]) -> Result<f64, String>,
{
    let n = xs.len();
    let k = p0.len();
    if n != ys.len() {
        return Err("autant de x que de y attendus".into());
    }
    if n < k {
        return Err(format!("{n} points pour {k} paramètres : il en faut au moins autant"));
    }
    if let Some(s) = sy {
        if s.iter().any(|u| !(u.is_finite() && *u > 0.0)) {
            return Err("incertitudes strictement positives attendues".into());
        }
    }
    let dispersion = sy.is_none();
    let s0: Vec<f64> = sy.map_or_else(|| vec![1.0; n], <[f64]>::to_vec);
    let mut p = p0;
    let mut sigmas = s0.clone();
    let mut iterations = 0;
    // Variance effective : jusqu'à trois passes quand x a une incertitude.
    let passes = if sx.is_some() { 4 } else { 1 };
    for passe in 0..passes {
        if passe > 0 {
            let sxv = sx.unwrap_or(&[]);
            for i in 0..n {
                let h = 1e-6 * xs[i].abs().max(1e-6);
                let d = (f(xs[i] + h, &p)? - f(xs[i] - h, &p)?) / (2.0 * h);
                sigmas[i] = (s0[i].powi(2) + (d * sxv[i]).powi(2)).sqrt();
            }
        }
        if m.est_lineaire() {
            p = lineaire(m, xs, ys, &sigmas).ok_or("points insuffisants ou tous à la même abscisse")?;
            iterations += 1;
            continue;
        }
        let (p_lm, it) = levenberg_marquardt(f, xs, ys, &sigmas, p)?;
        p = p_lm;
        iterations += it;
    }
    // Covariance : (JᵀWJ)⁻¹.
    let j = jacobien(f, xs, &p)?;
    let mut jtj = vec![vec![0.0; k]; k];
    for (i, ji) in j.iter().enumerate() {
        let w = 1.0 / (sigmas[i] * sigmas[i]);
        for a in 0..k {
            for b in 0..k {
                jtj[a][b] += w * ji[a] * ji[b];
            }
        }
    }
    let mut cov = inverser(&jtj).ok_or("paramètres indéterminés (modèle ou points dégénérés)")?;
    let modele: Vec<f64> = xs.iter().map(|x| f(*x, &p)).collect::<Result<_, _>>()?;
    let residus: Vec<f64> = ys.iter().zip(&modele).map(|(y, m)| y - m).collect();
    let chi2: f64 = residus.iter().zip(&sigmas).map(|(r, s)| (r / s).powi(2)).sum();
    let ddl = n - k;
    if dispersion && ddl > 0 {
        // Sans incertitudes : celles des points tirées de leur dispersion.
        let s2 = chi2 / ddl as f64;
        for l in cov.iter_mut() {
            for v in l.iter_mut() {
                *v *= s2;
            }
        }
    }
    let p_valeur = if ddl > 0 && !dispersion { 1.0 - proba::khi2_repartition(chi2, ddl as f64) } else { f64::NAN };
    let my = ys.iter().sum::<f64>() / n as f64;
    let sst: f64 = ys.iter().map(|y| (y - my).powi(2)).sum();
    let sse: f64 = residus.iter().map(|r| r * r).sum();
    let r2 = if sst > 0.0 { 1.0 - sse / sst } else { 1.0 };
    let sigmas = if dispersion && ddl > 0 { vec![(chi2 / ddl as f64).sqrt(); n] } else { sigmas };
    Ok(Resultat { p, cov, chi2, ddl, p_valeur, r2, residus, sigmas, dispersion, iterations })
}

/// Jacobien ∂f/∂pⱼ par différences centrées.
fn jacobien<F>(f: &mut F, xs: &[f64], p: &[f64]) -> Result<Vec<Vec<f64>>, String>
where
    F: FnMut(f64, &[f64]) -> Result<f64, String>,
{
    let mut j = vec![vec![0.0; p.len()]; xs.len()];
    let mut q = p.to_vec();
    for c in 0..p.len() {
        let h = 1e-7 * p[c].abs().max(1e-7);
        q[c] = p[c] + h;
        let plus: Vec<f64> = xs.iter().map(|x| f(*x, &q)).collect::<Result<_, _>>()?;
        q[c] = p[c] - h;
        let moins: Vec<f64> = xs.iter().map(|x| f(*x, &q)).collect::<Result<_, _>>()?;
        q[c] = p[c];
        for i in 0..xs.len() {
            j[i][c] = (plus[i] - moins[i]) / (2.0 * h);
        }
    }
    Ok(j)
}

fn chi2<F>(f: &mut F, xs: &[f64], ys: &[f64], s: &[f64], p: &[f64]) -> Result<f64, String>
where
    F: FnMut(f64, &[f64]) -> Result<f64, String>,
{
    let mut c = 0.0;
    for i in 0..xs.len() {
        let r = (ys[i] - f(xs[i], p)?) / s[i];
        c += r * r;
    }
    Ok(if c.is_finite() { c } else { f64::INFINITY })
}

fn levenberg_marquardt<F>(f: &mut F, xs: &[f64], ys: &[f64], s: &[f64], mut p: Vec<f64>) -> Result<(Vec<f64>, usize), String>
where
    F: FnMut(f64, &[f64]) -> Result<f64, String>,
{
    let k = p.len();
    let mut lambda = 1e-3;
    let mut c = chi2(f, xs, ys, s, &p)?;
    if !c.is_finite() {
        return Err("le modèle ne se calcule pas aux valeurs de départ (donner \"depart\")".into());
    }
    let mut it = 0;
    while it < 500 {
        it += 1;
        let j = jacobien(f, xs, &p)?;
        let mut a = vec![vec![0.0; k]; k];
        let mut g = vec![0.0; k];
        for i in 0..xs.len() {
            let w = 1.0 / (s[i] * s[i]);
            let r = ys[i] - f(xs[i], &p)?;
            for u in 0..k {
                g[u] += w * j[i][u] * r;
                for v in 0..k {
                    a[u][v] += w * j[i][u] * j[i][v];
                }
            }
        }
        let mut progres = false;
        for _ in 0..30 {
            let mut b = a.clone();
            for u in 0..k {
                b[u][u] += lambda * a[u][u].max(1e-300);
            }
            if let Some(dp) = resoudre(b, g.clone()) {
                let q: Vec<f64> = p.iter().zip(&dp).map(|(p, d)| p + d).collect();
                let cq = chi2(f, xs, ys, s, &q)?;
                if cq <= c {
                    let petit = (c - cq) <= 1e-12 * c.max(1e-300) && dp.iter().zip(&q).all(|(d, q)| d.abs() <= 1e-10 * q.abs().max(1e-12));
                    p = q;
                    c = cq;
                    lambda = (lambda / 10.0).max(1e-12);
                    progres = true;
                    if petit {
                        return Ok((p, it));
                    }
                    break;
                }
            }
            lambda *= 10.0;
            if lambda > 1e15 {
                break;
            }
        }
        if !progres {
            break;
        }
    }
    Ok((p, it))
}

/// Incertitude du modèle en x (propagation par la covariance).
pub fn incertitude_modele<F>(f: &mut F, x: f64, p: &[f64], cov: &[Vec<f64>]) -> Result<f64, String>
where
    F: FnMut(f64, &[f64]) -> Result<f64, String>,
{
    let mut q = p.to_vec();
    let mut g = vec![0.0; p.len()];
    for c in 0..p.len() {
        let h = 1e-7 * p[c].abs().max(1e-7);
        q[c] = p[c] + h;
        let a = f(x, &q)?;
        q[c] = p[c] - h;
        let b = f(x, &q)?;
        q[c] = p[c];
        g[c] = (a - b) / (2.0 * h);
    }
    let mut v = 0.0;
    for a in 0..p.len() {
        for b in 0..p.len() {
            v += g[a] * cov[a][b] * g[b];
        }
    }
    Ok(v.max(0.0).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ajuster_nomme(m: Modele, xs: &[f64], ys: &[f64], sy: Option<&[f64]>) -> Resultat {
        let p0 = depart(&m, xs, ys).unwrap_or_else(|| vec![1.0; m.parametres().len()]);
        let mm = m.clone();
        let mut f = move |x: f64, p: &[f64]| Ok(mm.f(x, p));
        ajuster(&m, &mut f, xs, ys, sy, None, p0).unwrap()
    }

    /// Droite pondérée, calculée à la main : pente Σ(x − x̄)(y − ȳ)/Σ(x − x̄)²
    /// = 20.3/10, ordonnée ȳ − a·x̄ = 7.06 − 2.03 × 3.
    #[test]
    fn droite_ponderee() {
        let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
        let ys = [2.9, 5.1, 7.2, 9.0, 11.1];
        let r = ajuster_nomme(Modele::Affine, &xs, &ys, Some(&[0.1; 5]));
        assert!((r.p[0] - 2.03).abs() < 1e-9, "{:?}", r.p);
        assert!((r.p[1] - 0.97).abs() < 1e-9);
        // u(a) = σ/√(Σ(x − x̄)²) = 0.1/√10
        assert!((r.cov[0][0].sqrt() - 0.1 / 10f64.sqrt()).abs() < 1e-9);
        assert_eq!(r.ddl, 3);
        assert!(r.chi2 > 0.0 && r.p_valeur > 0.0 && r.p_valeur < 1.0);
    }

    /// Sans incertitude, celles des paramètres viennent de la dispersion
    /// (comme la régression linéaire classique).
    #[test]
    fn dispersion() {
        let xs = [0.0, 1.0, 2.0, 3.0];
        let ys = [1.0, 3.1, 4.9, 7.0];
        let r = ajuster_nomme(Modele::Affine, &xs, &ys, None);
        let s2 = r.residus.iter().map(|e| e * e).sum::<f64>() / 2.0;
        let sxx: f64 = xs.iter().map(|x| (x - 1.5f64).powi(2)).sum();
        assert!((r.cov[0][0] / (s2 / sxx) - 1.0).abs() < 1e-7, "{} {}", r.cov[0][0], s2 / sxx);
        assert!(r.dispersion && r.p_valeur.is_nan());
    }

    #[test]
    fn modeles_non_lineaires() {
        let xs: Vec<f64> = (0..30).map(|i| i as f64 * 0.2).collect();
        let cas: Vec<(Modele, Vec<f64>)> = vec![
            (Modele::Exponentielle, vec![2.5, -0.7]),
            (Modele::Decroissance, vec![4.0, 1.3, 0.5]),
            (Modele::Puissance, vec![1.7, 1.5]),
            (Modele::Gauss, vec![3.0, 2.9, 0.8]),
            (Modele::Lorentz, vec![2.0, 3.1, 0.5]),
            (Modele::Sinus, vec![1.5, 2.2, 0.4, 0.3]),
            (Modele::Logistique, vec![10.0, 2.0, 3.0]),
        ];
        for (m, vrai) in cas {
            let xs: Vec<f64> = if m == Modele::Puissance { xs.iter().map(|x| x + 0.1).collect() } else { xs.clone() };
            // Bruit déterministe de ±0.3 %.
            let ys: Vec<f64> = xs.iter().enumerate().map(|(i, x)| m.f(*x, &vrai) * (1.0 + 0.003 * ((i * 7 % 5) as f64 - 2.0) / 2.0) + 1e-3 * ((i * 3 % 4) as f64 - 1.5)).collect();
            let r = ajuster_nomme(m.clone(), &xs, &ys, None);
            for (p, v) in r.p.iter().zip(&vrai) {
                assert!((p - v).abs() < 0.03 * v.abs().max(0.1), "{m:?} : {:?} au lieu de {vrai:?}", r.p);
            }
        }
    }

    #[test]
    fn variance_effective() {
        // y = 2x ; incertitude sur x seule : u_eff = 2·u(x).
        let xs = [1.0, 2.0, 3.0, 4.0];
        let ys = [2.1, 3.9, 6.1, 7.9];
        let m = Modele::Lineaire;
        let mut f = |x: f64, p: &[f64]| Ok(p[0] * x);
        let r = ajuster(&m, &mut f, &xs, &ys, Some(&[1e-9; 4]), Some(&[0.05; 4]), vec![1.0]).unwrap();
        assert!((r.sigmas[0] - 2.0 * 0.05).abs() < 0.01, "{:?}", r.sigmas);
    }
}
