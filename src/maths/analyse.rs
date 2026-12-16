//! Analyse numérique : zéros (Brent, Newton), intégrales (Gauss–Kronrod
//! adaptatif, bornes infinies), dérivées (Richardson), extremums (Brent,
//! Nelder–Mead), équations différentielles (Dormand–Prince à pas adaptatif),
//! moindres carrés, splines cubiques.
//!
//! Les fonctions évaluées peuvent échouer (fonction Fari qui lève une
//! erreur) : les algorithmes prennent des `FnMut(f64) -> FariResult<f64>`.

use crate::error::{FariError, FariResult};

fn err(msg: impl Into<String>) -> FariError { FariError::new(msg) }

/// Zéro de `f` dans [a, b] (changement de signe), méthode de Brent ; version
/// sans erreur pour le solveur symbolique.
pub fn brent(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64, maxiter: usize) -> Option<f64> {
    brent_res(&mut |x| Ok(f(x)), a, b, tol, maxiter).ok().flatten()
}

/// Brent : `Ok(None)` s'il n'y a pas de changement de signe.
pub fn brent_res(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64, tol: f64, maxiter: usize) -> FariResult<Option<f64>> {
    let (mut a, mut b) = (a, b);
    let (mut fa, mut fb) = (f(a)?, f(b)?);
    if fa == 0.0 { return Ok(Some(a)); }
    if fb == 0.0 { return Ok(Some(b)); }
    if !fa.is_finite() || !fb.is_finite() || fa.signum() == fb.signum() { return Ok(None); }
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..maxiter {
        if fb.signum() == fc.signum() {
            c = a; fc = fa; d = b - a; e = d;
        }
        if fc.abs() < fb.abs() {
            a = b; b = c; c = a;
            fa = fb; fb = fc; fc = fa;
        }
        let tol1 = 2.0 * f64::EPSILON * b.abs() + 0.5 * tol;
        let xm = 0.5 * (c - b);
        if xm.abs() <= tol1 || fb == 0.0 { return Ok(Some(b)); }
        if e.abs() >= tol1 && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q);
            if a == c {
                p = 2.0 * xm * s;
                q = 1.0 - s;
            } else {
                let qq = fa / fc;
                let r = fb / fc;
                p = s * (2.0 * xm * qq * (qq - r) - (b - a) * (r - 1.0));
                q = (qq - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 { q = -q; } else { p = -p; }
            let min1 = 3.0 * xm * q - (tol1 * q).abs();
            let min2 = (e * q).abs();
            if 2.0 * p < min1.min(min2) {
                e = d;
                d = p / q;
            } else {
                d = xm; e = d;
            }
        } else {
            d = xm; e = d;
        }
        a = b; fa = fb;
        b += if d.abs() > tol1 { d } else { tol1.copysign(xm) };
        fb = f(b)?;
        if !fb.is_finite() { return Ok(None); }
    }
    Ok(Some(b))
}

/// Zéros de `f` sur [a, b] : balayage en `n` morceaux puis Brent sur chaque
/// changement de signe (et les zéros tangents repérés par un minimum de |f|).
pub fn zeros(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64, n: usize) -> FariResult<Vec<f64>> {
    let mut res: Vec<f64> = Vec::new();
    let h = (b - a) / n as f64;
    let mut x0 = a;
    let mut f0 = f(x0)?;
    let mut fprec = f64::NAN;
    for i in 1..=n {
        let x1 = if i == n { b } else { a + h * i as f64 };
        let f1 = f(x1)?;
        if f0 == 0.0 {
            res.push(x0);
        } else if f0.is_finite() && f1.is_finite() && f0.signum() != f1.signum() && f1 != 0.0 {
            // Évite les pôles : |f| doit rester petit au point trouvé.
            if let Some(r) = brent_res(f, x0, x1, 1e-15, 200)? {
                let fr = f(r)?;
                if fr.abs() <= 1e-6 * (1.0 + f0.abs().min(f1.abs())) { res.push(r); }
            }
        } else if fprec.is_finite() && f0.is_finite() && f1.is_finite() && f0.abs() < fprec.abs() && f0.abs() < f1.abs() && f0.signum() == f1.signum() && f0.abs() < 1e-3 {
            // Minimum local de |f| proche de 0 : zéro double possible.
            let mut g = |x: f64| -> FariResult<f64> { Ok(f(x)?.abs()) };
            let (xm, fm) = minimum_brent(&mut g, x0 - h, x1, 1e-14)?;
            if fm < 1e-10 { res.push(xm); }
        }
        fprec = f0;
        x0 = x1;
        f0 = f1;
    }
    if f0 == 0.0 { res.push(x0); }
    res.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    res.dedup_by(|p, q| (*p - *q).abs() < 1e-9 * (1.0 + p.abs()));
    Ok(res)
}

/// Newton–Raphson (dérivée numérique si `df` est absente).
pub fn newton(f: &mut dyn FnMut(f64) -> FariResult<f64>, mut x: f64, tol: f64, maxiter: usize) -> FariResult<f64> {
    for _ in 0..maxiter {
        let fx = f(x)?;
        if fx == 0.0 { return Ok(x); }
        let h = 1e-7 * x.abs().max(1.0);
        let d = (f(x + h)? - f(x - h)?) / (2.0 * h);
        if d == 0.0 || !d.is_finite() { return Err(err("Newton : dérivée nulle, la méthode s'arrête.")); }
        let pas = fx / d;
        x -= pas;
        if !x.is_finite() { return Err(err("Newton : la suite diverge.")); }
        if pas.abs() <= tol * (1.0 + x.abs()) { return Ok(x); }
    }
    Err(err("Newton : pas de convergence (essayer un autre point de départ)."))
}

/// Dérivée numérique d'ordre 1 à 4 (différences centrées + extrapolation de Richardson).
pub fn derivee(f: &mut dyn FnMut(f64) -> FariResult<f64>, x: f64, ordre: u32) -> FariResult<f64> {
    let d = |f: &mut dyn FnMut(f64) -> FariResult<f64>, h: f64| -> FariResult<f64> {
        Ok(match ordre {
            1 => (f(x + h)? - f(x - h)?) / (2.0 * h),
            2 => (f(x + h)? - 2.0 * f(x)? + f(x - h)?) / (h * h),
            3 => (f(x + 2.0 * h)? - 2.0 * f(x + h)? + 2.0 * f(x - h)? - f(x - 2.0 * h)?) / (2.0 * h * h * h),
            _ => (f(x + 2.0 * h)? - 4.0 * f(x + h)? + 6.0 * f(x)? - 4.0 * f(x - h)? + f(x - 2.0 * h)?) / (h * h * h * h),
        })
    };
    let h0 = match ordre { 1 => 1e-2, 2 => 1e-2, _ => 5e-2 } * x.abs().max(1.0);
    // Tableau de Richardson (erreur en h²).
    let mut t: Vec<Vec<f64>> = Vec::new();
    let mut h = h0;
    let mut meilleur = f64::NAN;
    let mut erreur = f64::INFINITY;
    for i in 0..8 {
        let mut ligne = vec![d(f, h)?];
        let mut p = 4.0;
        for j in 1..=i {
            let v = ligne[j - 1] + (ligne[j - 1] - t[i - 1][j - 1]) / (p - 1.0);
            ligne.push(v);
            p *= 4.0;
        }
        if i > 0 {
            let e = (ligne[i] - t[i - 1][i - 1]).abs();
            if e < erreur { erreur = e; meilleur = ligne[i]; }
            else if e > 2.0 * erreur { break; }
        } else {
            meilleur = ligne[0];
        }
        t.push(ligne);
        h /= 2.0;
    }
    Ok(meilleur)
}

// ─── Intégration ─────────────────────────────────────────────────────────

const GK_X: [f64; 8] = [
    0.991_455_371_120_812_6, 0.949_107_912_342_758_5, 0.864_864_423_359_769_1, 0.741_531_185_599_394_4,
    0.586_087_235_467_691_1, 0.405_845_151_377_397_2, 0.207_784_955_007_898_5, 0.0,
];
const GK_WK: [f64; 8] = [
    0.022_935_322_010_529_22, 0.063_092_092_629_978_55, 0.104_790_010_322_250_2, 0.140_653_259_715_525_9,
    0.169_004_726_639_267_9, 0.190_350_578_064_785_4, 0.204_432_940_075_298_9, 0.209_482_141_084_727_8,
];
const GK_WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

/// Gauss–Kronrod 7-15 sur [a, b] : (intégrale, estimation d'erreur).
fn gk15(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64) -> FariResult<(f64, f64)> {
    let c = 0.5 * (a + b);
    let h = 0.5 * (b - a);
    let fc = f(c)?;
    let mut k = fc * GK_WK[7];
    let mut g = fc * GK_WG[3];
    for i in 0..7 {
        let dx = h * GK_X[i];
        let s = f(c - dx)? + f(c + dx)?;
        k += GK_WK[i] * s;
        if i % 2 == 1 { g += GK_WG[i / 2] * s; }
    }
    Ok((k * h, ((k - g) * h).abs()))
}

/// ∫ₐᵇ f, adaptatif ; bornes infinies par changement de variable.
pub fn integrale(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64, tol: f64) -> FariResult<f64> {
    if a == b { return Ok(0.0); }
    if a > b { return Ok(-integrale(f, b, a, tol)?); }
    match (a.is_infinite(), b.is_infinite()) {
        (true, true) => {
            // x = t/(1 − t²), t ∈ ]−1, 1[
            let mut g = |t: f64| -> FariResult<f64> {
                let u = 1.0 - t * t;
                if u <= 0.0 { return Ok(0.0); }
                let v = f(t / u)? * (1.0 + t * t) / (u * u);
                Ok(if v.is_finite() { v } else { 0.0 })
            };
            adaptatif(&mut g, -1.0, 1.0, tol)
        }
        (false, true) => {
            // x = a + t/(1 − t), t ∈ [0, 1[
            let mut g = |t: f64| -> FariResult<f64> {
                if t >= 1.0 { return Ok(0.0); }
                let u = 1.0 - t;
                let v = f(a + t / u)? / (u * u);
                Ok(if v.is_finite() { v } else { 0.0 })
            };
            adaptatif(&mut g, 0.0, 1.0, tol)
        }
        (true, false) => {
            let mut g = |t: f64| -> FariResult<f64> {
                if t >= 1.0 { return Ok(0.0); }
                let u = 1.0 - t;
                let v = f(b - t / u)? / (u * u);
                Ok(if v.is_finite() { v } else { 0.0 })
            };
            adaptatif(&mut g, 0.0, 1.0, tol)
        }
        _ => adaptatif(f, a, b, tol),
    }
}

fn adaptatif(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64, tol: f64) -> FariResult<f64> {
    // File des intervalles, on découpe celui de plus grande erreur.
    let mut morceaux: Vec<(f64, f64, f64, f64)> = Vec::new();
    let (v, e) = gk15(f, a, b)?;
    morceaux.push((a, b, v, e));
    for _ in 0..2000 {
        let total: f64 = morceaux.iter().map(|m| m.2).sum();
        let erreur: f64 = morceaux.iter().map(|m| m.3).sum();
        if erreur <= tol.max(1e-14 * total.abs()) { break; }
        let (i, _) = morceaux.iter().enumerate().max_by(|x, y| x.1 .3.partial_cmp(&y.1 .3).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or((0, &morceaux[0]));
        let (ma, mb, _, _) = morceaux.swap_remove(i);
        let mid = 0.5 * (ma + mb);
        if mid <= ma || mid >= mb { break; }
        let (v1, e1) = gk15(f, ma, mid)?;
        let (v2, e2) = gk15(f, mid, mb)?;
        morceaux.push((ma, mid, v1, e1));
        morceaux.push((mid, mb, v2, e2));
    }
    let total: f64 = morceaux.iter().map(|m| m.2).sum();
    if !total.is_finite() { return Err(err("Intégrale : la fonction n'est pas intégrable sur cet intervalle (valeur infinie ou non définie).")); }
    Ok(total)
}

// ─── Extremums ───────────────────────────────────────────────────────────

/// Minimum de f sur [a, b] (Brent : section dorée + interpolation parabolique),
/// après un balayage pour éviter les minimums locaux.
pub fn minimum(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64) -> FariResult<(f64, f64)> {
    let n = 200;
    let h = (b - a) / n as f64;
    let mut meilleur = (a, f(a)?);
    for i in 1..=n {
        let x = a + h * i as f64;
        let y = f(x)?;
        if y < meilleur.1 || meilleur.1.is_nan() { meilleur = (x, y); }
    }
    let (lo, hi) = ((meilleur.0 - h).max(a), (meilleur.0 + h).min(b));
    let r = minimum_brent(f, lo, hi, 1e-12)?;
    Ok(if r.1 <= meilleur.1 { r } else { meilleur })
}

pub fn minimum_brent(f: &mut dyn FnMut(f64) -> FariResult<f64>, a: f64, b: f64, tol: f64) -> FariResult<(f64, f64)> {
    let or = 0.381_966_011_250_105_1;
    let (mut a, mut b) = (a.min(b), a.max(b));
    let mut x = a + or * (b - a);
    let (mut w, mut v) = (x, x);
    let mut fx = f(x)?;
    let (mut fw, mut fv) = (fx, fx);
    let (mut d, mut e) = (0.0f64, 0.0f64);
    for _ in 0..200 {
        let xm = 0.5 * (a + b);
        let tol1 = tol * x.abs() + 1e-15;
        let tol2 = 2.0 * tol1;
        if (x - xm).abs() <= tol2 - 0.5 * (b - a) { break; }
        let mut parabole = false;
        if e.abs() > tol1 {
            let r = (x - w) * (fx - fv);
            let mut q = (x - v) * (fx - fw);
            let mut p = (x - v) * q - (x - w) * r;
            q = 2.0 * (q - r);
            if q > 0.0 { p = -p; }
            q = q.abs();
            let etemp = e;
            e = d;
            if p.abs() < (0.5 * q * etemp).abs() && p > q * (a - x) && p < q * (b - x) {
                d = p / q;
                let u = x + d;
                if u - a < tol2 || b - u < tol2 { d = tol1.copysign(xm - x); }
                parabole = true;
            }
        }
        if !parabole {
            e = if x >= xm { a - x } else { b - x };
            d = or * e;
        }
        let u = if d.abs() >= tol1 { x + d } else { x + tol1.copysign(d) };
        let fu = f(u)?;
        if fu <= fx {
            if u >= x { a = x; } else { b = x; }
            v = w; fv = fw; w = x; fw = fx; x = u; fx = fu;
        } else {
            if u < x { a = u; } else { b = u; }
            if fu <= fw || w == x { v = w; fv = fw; w = u; fw = fu; }
            else if fu <= fv || v == x || v == w { v = u; fv = fu; }
        }
    }
    Ok((x, fx))
}

/// Nelder–Mead (plusieurs variables) : (point, valeur).
pub fn nelder_mead(f: &mut dyn FnMut(&[f64]) -> FariResult<f64>, x0: &[f64], tol: f64, maxiter: usize) -> FariResult<(Vec<f64>, f64)> {
    let n = x0.len();
    let mut simplexe: Vec<(Vec<f64>, f64)> = Vec::with_capacity(n + 1);
    simplexe.push((x0.to_vec(), f(x0)?));
    for i in 0..n {
        let mut p = x0.to_vec();
        p[i] += if p[i] != 0.0 { 0.05 * p[i] } else { 0.00025 };
        let v = f(&p)?;
        simplexe.push((p, v));
    }
    for _ in 0..maxiter {
        simplexe.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let (meilleur, pire) = (simplexe[0].1, simplexe[n].1);
        if (pire - meilleur).abs() <= tol * (meilleur.abs() + pire.abs() + 1e-300) {
            let ecart = simplexe.iter().map(|s| s.0.iter().zip(&simplexe[0].0).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)).fold(0.0, f64::max);
            if ecart < tol.sqrt() { break; }
        }
        let centre: Vec<f64> = (0..n).map(|j| simplexe[..n].iter().map(|s| s.0[j]).sum::<f64>() / n as f64).collect();
        let point = |t: f64| -> Vec<f64> { (0..n).map(|j| centre[j] + t * (simplexe[n].0[j] - centre[j])).collect() };
        let xr = point(-1.0);
        let fr = f(&xr)?;
        if fr < simplexe[0].1 {
            let xe = point(-2.0);
            let fe = f(&xe)?;
            simplexe[n] = if fe < fr { (xe, fe) } else { (xr, fr) };
        } else if fr < simplexe[n - 1].1 {
            simplexe[n] = (xr, fr);
        } else {
            let (xc, fc) = if fr < simplexe[n].1 { let x = point(-0.5); let v = f(&x)?; (x, v) } else { let x = point(0.5); let v = f(&x)?; (x, v) };
            if fc < simplexe[n].1.min(fr) {
                simplexe[n] = (xc, fc);
            } else {
                let x0 = simplexe[0].0.clone();
                for s in simplexe.iter_mut().skip(1) {
                    for j in 0..n { s.0[j] = x0[j] + 0.5 * (s.0[j] - x0[j]); }
                    s.1 = f(&s.0)?;
                }
            }
        }
    }
    simplexe.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(simplexe.swap_remove(0))
}

// ─── Équations différentielles ───────────────────────────────────────────

/// Dormand–Prince 5(4) à pas adaptatif : y' = f(t, y), y vecteur.
/// Renvoie les instants et les états (avec les points `sorties` si donnés).
/// Instants et états d'une solution d'équation différentielle.
pub type Trajectoire = (Vec<f64>, Vec<Vec<f64>>);

#[allow(clippy::type_complexity)]
pub fn dormand_prince(
    f: &mut dyn FnMut(f64, &[f64]) -> FariResult<Vec<f64>>,
    t0: f64, y0: &[f64], t1: f64, tol: f64, pas_max: Option<f64>,
) -> FariResult<Trajectoire> {
    const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
    const A: [[f64; 6]; 7] = [
        [0.0; 6],
        [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
        [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
        [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
        [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
        [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
    ];
    const B5: [f64; 7] = [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0, 0.0];
    const B4: [f64; 7] = [5179.0 / 57600.0, 0.0, 7571.0 / 16695.0, 393.0 / 640.0, -92097.0 / 339200.0, 187.0 / 2100.0, 1.0 / 40.0];
    let n = y0.len();
    let sens = if t1 >= t0 { 1.0 } else { -1.0 };
    let duree = (t1 - t0).abs();
    let pas_max = pas_max.unwrap_or(duree / 50.0).max(1e-300);
    let mut h = (duree / 100.0).min(pas_max);
    let (mut t, mut y) = (t0, y0.to_vec());
    let mut ts = vec![t];
    let mut ys = vec![y.clone()];
    let mut k: Vec<Vec<f64>> = vec![vec![0.0; n]; 7];
    k[0] = f(t, &y)?;
    let mut etapes = 0;
    while (t1 - t) * sens > 1e-14 * duree.max(1.0) {
        etapes += 1;
        if etapes > 1_000_000 { return Err(err("edo : trop de pas (équation raide ou solution qui explose ?).")); }
        if h > (t1 - t).abs() { h = (t1 - t).abs(); }
        for s in 1..7 {
            let ys_: Vec<f64> = (0..n).map(|i| y[i] + sens * h * (0..s).map(|j| A[s][j] * k[j][i]).sum::<f64>()).collect();
            k[s] = f(t + sens * C[s] * h, &ys_)?;
        }
        let y5: Vec<f64> = (0..n).map(|i| y[i] + sens * h * (0..7).map(|j| B5[j] * k[j][i]).sum::<f64>()).collect();
        let y4: Vec<f64> = (0..n).map(|i| y[i] + sens * h * (0..7).map(|j| B4[j] * k[j][i]).sum::<f64>()).collect();
        let erreur = (0..n).map(|i| {
            let echelle = tol + tol * y[i].abs().max(y5[i].abs());
            ((y5[i] - y4[i]) / echelle).powi(2)
        }).sum::<f64>().sqrt() / (n as f64).sqrt();
        if !erreur.is_finite() { return Err(err("edo : la solution n'est plus définie (division par zéro ou explosion).")); }
        if erreur <= 1.0 {
            t += sens * h;
            y = y5;
            k[0] = k[6].clone();
            ts.push(t);
            ys.push(y.clone());
        }
        let facteur = if erreur == 0.0 { 5.0 } else { (0.9 * erreur.powf(-0.2)).clamp(0.2, 5.0) };
        h = (h * facteur).min(pas_max);
        if h < 1e-14 * duree.max(1e-300) { return Err(err("edo : pas trop petit (équation raide ou singularité).")); }
    }
    Ok((ts, ys))
}

// ─── Moindres carrés, splines ────────────────────────────────────────────

/// Polynôme de degré `d` des moindres carrés : coefficients a₀…a_d.
pub fn moindres_carres(xs: &[f64], ys: &[f64], d: usize) -> Option<Vec<f64>> {
    // Équations normales résolues par QR implicite (Householder) pour la stabilité.
    let m = xs.len();
    let n = d + 1;
    if m < n { return None; }
    let mut a: Vec<Vec<f64>> = xs.iter().map(|&x| (0..n).map(|j| x.powi(j as i32)).collect()).collect();
    let mut b = ys.to_vec();
    for j in 0..n {
        let norme = (j..m).map(|i| a[i][j] * a[i][j]).sum::<f64>().sqrt();
        if norme == 0.0 { return None; }
        let alpha = if a[j][j] > 0.0 { -norme } else { norme };
        let mut v: Vec<f64> = (j..m).map(|i| a[i][j]).collect();
        v[0] -= alpha;
        let vn = v.iter().map(|x| x * x).sum::<f64>();
        if vn == 0.0 { continue; }
        for c in j..n {
            let s: f64 = (j..m).map(|i| v[i - j] * a[i][c]).sum::<f64>() * 2.0 / vn;
            for i in j..m { a[i][c] -= s * v[i - j]; }
        }
        let s: f64 = (j..m).map(|i| v[i - j] * b[i]).sum::<f64>() * 2.0 / vn;
        for i in j..m { b[i] -= s * v[i - j]; }
    }
    let mut coef = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * coef[j]).sum();
        if a[i][i].abs() < 1e-300 { return None; }
        coef[i] = (b[i] - s) / a[i][i];
    }
    Some(coef)
}

/// Spline cubique naturelle : dérivées secondes aux nœuds.
pub fn spline_naturelle(xs: &[f64], ys: &[f64]) -> Vec<f64> {
    let n = xs.len();
    let mut m = vec![0.0; n];
    if n < 3 { return m; }
    let mut c = vec![0.0; n];
    let mut d = vec![0.0; n];
    for i in 1..n - 1 {
        let h0 = xs[i] - xs[i - 1];
        let h1 = xs[i + 1] - xs[i];
        let diag = 2.0 * (h0 + h1);
        let rhs = 6.0 * ((ys[i + 1] - ys[i]) / h1 - (ys[i] - ys[i - 1]) / h0);
        let denom = diag - h0 * c[i - 1];
        c[i] = h1 / denom;
        d[i] = (rhs - h0 * d[i - 1]) / denom;
    }
    for i in (1..n - 1).rev() { m[i] = d[i] - c[i] * m[i + 1]; }
    m
}

pub fn spline_eval(xs: &[f64], ys: &[f64], m: &[f64], x: f64) -> f64 {
    let n = xs.len();
    if n == 1 { return ys[0]; }
    let i = match xs.iter().position(|&xi| xi > x) {
        Some(0) => 0,
        Some(i) => i - 1,
        None => n - 2,
    };
    let h = xs[i + 1] - xs[i];
    let a = (xs[i + 1] - x) / h;
    let b = (x - xs[i]) / h;
    a * ys[i] + b * ys[i + 1] + ((a * a * a - a) * m[i] + (b * b * b - b) * m[i + 1]) * h * h / 6.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeros_et_integrales() {
        let r = brent(&|x| x * x - 2.0, 0.0, 2.0, 1e-15, 100).unwrap();
        assert!((r - 2f64.sqrt()).abs() < 1e-14);
        let v = integrale(&mut |x| Ok(x.sin()), 0.0, std::f64::consts::PI, 1e-12).unwrap();
        assert!((v - 2.0).abs() < 1e-12);
        let v = integrale(&mut |x| Ok((-x * x).exp()), f64::NEG_INFINITY, f64::INFINITY, 1e-12).unwrap();
        assert!((v - std::f64::consts::PI.sqrt()).abs() < 1e-10, "{v}");
        let v = integrale(&mut |x| Ok(1.0 / (1.0 + x * x)), 0.0, f64::INFINITY, 1e-12).unwrap();
        assert!((v - std::f64::consts::FRAC_PI_2).abs() < 1e-10);
        let z = zeros(&mut |x| Ok(x.sin()), -1.0, 7.0, 100).unwrap();
        assert_eq!(z.len(), 3);
    }

    #[test]
    fn derivees() {
        let d = derivee(&mut |x| Ok(x.exp()), 1.0, 1).unwrap();
        assert!((d - std::f64::consts::E).abs() < 1e-10, "{d}");
        let d = derivee(&mut |x| Ok(x.sin()), 0.0, 2).unwrap();
        assert!(d.abs() < 1e-8);
    }

    #[test]
    fn edo_exponentielle() {
        let (ts, ys) = dormand_prince(&mut |_, y| Ok(vec![y[0]]), 0.0, &[1.0], 1.0, 1e-10, None).unwrap();
        assert!((ts.last().unwrap() - 1.0).abs() < 1e-12);
        assert!((ys.last().unwrap()[0] - std::f64::consts::E).abs() < 1e-8);
    }

    #[test]
    fn optimisation() {
        let (x, _) = minimum(&mut |x| Ok((x - 2.0).powi(2) + 1.0), -10.0, 10.0).unwrap();
        assert!((x - 2.0).abs() < 1e-6);
        let (p, _) = nelder_mead(&mut |v| Ok((v[0] - 1.0).powi(2) + 100.0 * (v[1] - v[0] * v[0]).powi(2)), &[-1.2, 1.0], 1e-14, 5000).unwrap();
        assert!((p[0] - 1.0).abs() < 1e-4 && (p[1] - 1.0).abs() < 1e-4, "{p:?}");
        let c = moindres_carres(&[0.0, 1.0, 2.0, 3.0], &[1.0, 3.0, 5.0, 7.0], 1).unwrap();
        assert!((c[0] - 1.0).abs() < 1e-12 && (c[1] - 2.0).abs() < 1e-12);
    }
}
