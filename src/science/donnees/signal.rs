//! Traitement de séries de mesures : dérivée, intégrale, interpolation,
//! lissage, spectre, pics, période ; statistiques de mesures (résumé,
//! moyenne pondérée, valeurs aberrantes, test de Student, intervalle de
//! confiance).

use crate::maths::proba;

/// Indices rangés selon x croissant.
pub fn ordre(xs: &[f64]) -> Vec<usize> {
    let mut i: Vec<usize> = (0..xs.len()).collect();
    i.sort_by(|a, b| xs[*a].total_cmp(&xs[*b]));
    i
}

/// Opération linéaire sur une série : pour chaque point du résultat, les
/// (indice, poids) des points d'entrée. Les incertitudes se propagent par
/// les mêmes poids.
pub type Poids = Vec<Vec<(usize, f64)>>;

pub fn appliquer(p: &Poids, ys: &[f64]) -> Vec<f64> {
    p.iter().map(|l| l.iter().map(|(k, w)| w * ys[*k]).sum()).collect()
}

/// Dérivée dy/dx en chaque point : formule à trois points (pas inégaux
/// permis, exacte sur les paraboles), décentrée aux bords.
pub fn poids_derivee(xs: &[f64]) -> Option<Poids> {
    let n = xs.len();
    if n < 2 {
        return None;
    }
    let mut p = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 && i < n - 1 {
            let (h1, h2) = (xs[i] - xs[i - 1], xs[i + 1] - xs[i]);
            if h1 <= 0.0 || h2 <= 0.0 {
                return None;
            }
            let d = h1 * h2 * (h1 + h2);
            p.push(vec![(i - 1, -h2 * h2 / d), (i, (h2 * h2 - h1 * h1) / d), (i + 1, h1 * h1 / d)]);
        } else {
            let (a, b) = if i == 0 { (0, 1) } else { (n - 2, n - 1) };
            let h = xs[b] - xs[a];
            if h <= 0.0 {
                return None;
            }
            p.push(vec![(a, -1.0 / h), (b, 1.0 / h)]);
        }
    }
    Some(p)
}

/// Aire sous la courbe (trapèzes) entre le premier et le dernier point.
pub fn poids_aire(xs: &[f64]) -> Vec<(usize, f64)> {
    let n = xs.len();
    (0..n).map(|k| {
        let g = if k > 0 { xs[k] - xs[k - 1] } else { 0.0 };
        let d = if k + 1 < n { xs[k + 1] - xs[k] } else { 0.0 };
        (k, (g + d) / 2.0)
    }).collect()
}

/// Intégrale cumulée (trapèzes, premier terme nul).
pub fn integrer_cumul(xs: &[f64], ys: &[f64]) -> Vec<f64> {
    let mut c = vec![0.0; xs.len()];
    for i in 1..xs.len() {
        c[i] = c[i - 1] + (xs[i] - xs[i - 1]) * (ys[i] + ys[i - 1]) / 2.0;
    }
    c
}

/// Poids de l'intégrale cumulée (taille quadratique : petites séries).
pub fn poids_cumul(xs: &[f64]) -> Poids {
    (0..xs.len()).map(|i| poids_aire(&xs[..=i])).collect()
}

/// Interpolation linéaire en x (points rangés selon x) ; None hors des données.
pub fn poids_interpolation(xs: &[f64], x: f64) -> Option<Vec<(usize, f64)>> {
    let n = xs.len();
    if n == 0 || !(x >= xs[0] && x <= xs[n - 1]) {
        return None;
    }
    let k = xs.partition_point(|v| *v < x);
    if k == 0 || xs[k] == x {
        return Some(vec![(k, 1.0)]);
    }
    let t = (x - xs[k - 1]) / (xs[k] - xs[k - 1]);
    Some(vec![(k - 1, 1.0 - t), (k, t)])
}

/// Spline cubique naturelle : elle est linéaire en y, ses poids sont les
/// splines des vecteurs unitaires (calcul quadratique : petites séries).
pub fn poids_spline(xs: &[f64], points: &[f64]) -> Poids {
    let n = xs.len();
    let mut p: Poids = vec![Vec::new(); points.len()];
    let mut e = vec![0.0; n];
    for j in 0..n {
        e[j] = 1.0;
        let m = crate::maths::analyse::spline_naturelle(xs, &e);
        for (q, x) in points.iter().enumerate() {
            let w = crate::maths::analyse::spline_eval(xs, &e, &m, *x);
            if w != 0.0 {
                p[q].push((j, w));
            }
        }
        e[j] = 0.0;
    }
    p
}

/// Moyenne glissante centrée sur `fenetre` points (raccourcie aux bords).
pub fn poids_moyenne(n: usize, fenetre: usize) -> Poids {
    let m = fenetre / 2;
    (0..n).map(|i| {
        let (a, b) = (i.saturating_sub(m), (i + m + 1).min(n));
        let w = 1.0 / (b - a) as f64;
        (a..b).map(|k| (k, w)).collect()
    }).collect()
}

/// Médiane glissante (supprime les points isolés aberrants) : non linéaire,
/// elle choisit pour chaque point un point d'entrée.
pub fn mediane_glissante(ys: &[f64], fenetre: usize) -> Vec<usize> {
    let n = ys.len();
    let m = fenetre / 2;
    (0..n).map(|i| {
        let (a, b) = (i.saturating_sub(m), (i + m + 1).min(n));
        let mut idx: Vec<usize> = (a..b).collect();
        idx.sort_by(|p, q| ys[*p].total_cmp(&ys[*q]));
        idx[idx.len() / 2]
    }).collect()
}

/// Filtre de Savitzky-Golay (polynôme de degré `degre` sur la fenêtre),
/// points également espacés ; aux bords, le polynôme de la première (ou
/// dernière) fenêtre.
pub fn poids_savitzky_golay(n: usize, fenetre: usize, degre: usize) -> Poids {
    let mu = fenetre / 2;
    let m = mu as i64;
    if n < fenetre || fenetre < degre + 2 {
        return (0..n).map(|i| vec![(i, 1.0)]).collect();
    }
    // Ligne 0 de (AᵀA)⁻¹Aᵀ : valeur au centre du polynôme des moindres carrés.
    let a: Vec<Vec<f64>> = (-m..=m).map(|k| (0..=degre).map(|p| (k as f64).powi(p as i32)).collect()).collect();
    let mut ata = vec![vec![0.0; degre + 1]; degre + 1];
    for l in &a {
        for i in 0..=degre {
            for j in 0..=degre {
                ata[i][j] += l[i] * l[j];
            }
        }
    }
    let Some(inv) = super::ajustement::inverser(&ata) else {
        return (0..n).map(|i| vec![(i, 1.0)]).collect();
    };
    // Poids de la valeur en la position `t` (−m…m) du polynôme de la fenêtre.
    let poids = |t: f64| -> Vec<f64> {
        let tp: Vec<f64> = (0..=degre).map(|p| t.powi(p as i32)).collect();
        a.iter().map(|l| (0..=degre).map(|j| (0..=degre).map(|q| tp[q] * inv[q][j]).sum::<f64>() * l[j]).sum()).collect()
    };
    let centre = poids(0.0);
    (0..n).map(|i| {
        if i < mu {
            // Bords : polynôme de la première (dernière) fenêtre, évalué au point.
            poids(i as f64 - mu as f64).into_iter().enumerate().collect()
        } else if i + mu >= n {
            let debut = n - fenetre;
            poids((i - debut) as f64 - mu as f64).into_iter().enumerate().map(|(k, w)| (debut + k, w)).collect()
        } else {
            centre.iter().enumerate().map(|(k, w)| (i + k - mu, *w)).collect()
        }
    }).collect()
}

/// Spectre d'amplitude d'un signal échantillonné au pas `dt` (moyenne
/// retirée, fenêtre de Hann, complété de zéros jusqu'à une puissance de
/// deux) : (fréquences, amplitudes), amplitude d'un sinus = son amplitude.
pub fn spectre(ys: &[f64], dt: f64, hann: bool) -> (Vec<f64>, Vec<f64>) {
    let n = ys.len();
    let moy = ys.iter().sum::<f64>() / n as f64;
    let w: Vec<f64> = (0..n).map(|i| if hann { 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n.max(2) - 1) as f64).cos() } else { 1.0 }).collect();
    let somme_w: f64 = w.iter().sum();
    let taille = n.next_power_of_two().max(2) * 2;
    let mut re = vec![0.0; taille];
    let mut im = vec![0.0; taille];
    for i in 0..n {
        re[i] = (ys[i] - moy) * w[i];
    }
    crate::musique::analyse::fft(&mut re, &mut im);
    let moitie = taille / 2;
    let f: Vec<f64> = (0..=moitie).map(|k| k as f64 / (taille as f64 * dt)).collect();
    let a: Vec<f64> = (0..=moitie).map(|k| 2.0 * re[k].hypot(im[k]) / somme_w).collect();
    (f, a)
}

/// Fréquence dominante, affinée par interpolation parabolique du pic.
pub fn frequence_dominante(f: &[f64], a: &[f64]) -> Option<(f64, f64)> {
    let k = (1..a.len()).max_by(|i, j| a[*i].total_cmp(&a[*j]))?;
    if k == 0 || k + 1 >= a.len() {
        return Some((f[k], a[k]));
    }
    let (y0, y1, y2) = (a[k - 1].max(1e-300).ln(), a[k].max(1e-300).ln(), a[k + 1].max(1e-300).ln());
    let d = y0 - 2.0 * y1 + y2;
    let delta = if d.abs() > 1e-300 { 0.5 * (y0 - y2) / d } else { 0.0 };
    let df = f[1] - f[0];
    Some((f[k] + delta * df, a[k]))
}

/// Pics : maxima locaux dont la proéminence dépasse `seuil`.
pub fn pics(xs: &[f64], ys: &[f64], seuil: f64) -> Vec<(f64, f64, f64)> {
    let n = ys.len();
    let mut v = Vec::new();
    for i in 0..n {
        let g = if i > 0 { ys[i - 1] } else { f64::NEG_INFINITY };
        let d = if i + 1 < n { ys[i + 1] } else { f64::NEG_INFINITY };
        if ys[i] > g && ys[i] >= d && (i > 0 || i + 1 < n) {
            // Proéminence : hauteur au-dessus du plus haut des deux creux qui
            // séparent ce pic d'un pic plus haut (ou du bord).
            let mut creux_g = ys[i];
            let mut j = i;
            while j > 0 && ys[j - 1] <= ys[i] {
                j -= 1;
                creux_g = creux_g.min(ys[j]);
            }
            let mut creux_d = ys[i];
            let mut j = i;
            while j + 1 < n && ys[j + 1] <= ys[i] {
                j += 1;
                creux_d = creux_d.min(ys[j]);
            }
            let prom = ys[i] - creux_g.max(creux_d);
            if prom >= seuil && (i > 0 && i + 1 < n) {
                v.push((xs[i], ys[i], prom));
            }
        }
    }
    v
}

/// Période d'un signal : instants des passages par le milieu de son étendue
/// (interpolés, avec une hystérésis de 10 % de l'amplitude contre le
/// bruit). Les périodes vont d'un passage montant au suivant, et d'un
/// descendant au suivant ; faute de deux passages de même sens, deux
/// demi-périodes. Rend (moyenne, écart type, nombre de périodes).
pub fn periode(ts: &[f64], ys: &[f64]) -> Option<(f64, f64, usize)> {
    let n = ys.len();
    if n < 3 {
        return None;
    }
    // Niveau de référence : milieu entre le plus haut et le plus bas (la
    // moyenne d'un enregistrement court dépend de l'endroit où il s'arrête).
    let (mi, ma) = ys.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(*y), b.max(*y)));
    let moy = (mi + ma) / 2.0;
    let h = 0.1 * (ma - mi) / 2.0;
    // État : -1 sous la bande, +1 au-dessus, 0 inconnu.
    let mut etat = 0i8;
    let mut montants = Vec::new();
    let mut descendants = Vec::new();
    let passage = |i: usize| {
        let (y0, y1) = (ys[i - 1] - moy, ys[i] - moy);
        if y1 == y0 { ts[i] } else { ts[i - 1] + (ts[i] - ts[i - 1]) * (-y0) / (y1 - y0) }
    };
    let mut dernier_croisement = 0usize;
    for i in 0..n {
        let d = ys[i] - moy;
        if i > 0 && (ys[i - 1] - moy) * d <= 0.0 && d != ys[i - 1] - moy {
            dernier_croisement = i;
        }
        if d > h && etat != 1 {
            if etat == -1 {
                montants.push(passage(dernier_croisement.max(1)));
            }
            etat = 1;
        } else if d < -h && etat != -1 {
            if etat == 1 {
                descendants.push(passage(dernier_croisement.max(1)));
            }
            etat = -1;
        }
    }
    let mut p: Vec<f64> = montants.windows(2).chain(descendants.windows(2)).map(|w| w[1] - w[0]).collect();
    if p.is_empty() {
        // Deux demi-périodes au moins.
        let mut tous: Vec<f64> = montants.iter().chain(&descendants).copied().collect();
        tous.sort_by(f64::total_cmp);
        if tous.len() < 2 {
            return None;
        }
        p = tous.windows(2).map(|w| 2.0 * (w[1] - w[0])).collect();
    }
    let m = p.iter().sum::<f64>() / p.len() as f64;
    let s = if p.len() > 1 { (p.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (p.len() - 1) as f64).sqrt() } else { 0.0 };
    Some((m, s, p.len()))
}

// ─── Statistiques de mesures ─────────────────────────────────────────────

pub fn moyenne(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Écart type expérimental (n − 1).
pub fn ecart_type(v: &[f64]) -> f64 {
    let m = moyenne(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt()
}

pub fn mediane(v: &[f64]) -> f64 {
    quantile(v, 0.5)
}

/// Quantile (interpolation linéaire, type 7 de Hyndman et Fan, comme R).
pub fn quantile(v: &[f64], p: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let h = (s.len() - 1) as f64 * p;
    let (a, b) = (h.floor() as usize, h.ceil() as usize);
    s[a] + (h - a as f64) * (s[b] - s[a])
}

/// Quantile de la loi de Student à ν degrés de liberté.
pub fn student_quantile(p: f64, nu: f64) -> f64 {
    proba::quantile_numerique(&|t| proba::student_repartition(t, nu), p, -1e3, 1e3)
}

/// Moyenne pondérée par 1/u² : (moyenne, incertitude, χ² réduit).
pub fn moyenne_ponderee(v: &[f64], u: &[f64]) -> Option<(f64, f64, f64)> {
    if v.is_empty() || u.iter().any(|x| x.is_nan() || *x <= 0.0) {
        return None;
    }
    let w: Vec<f64> = u.iter().map(|x| 1.0 / (x * x)).collect();
    let sw: f64 = w.iter().sum();
    let m = v.iter().zip(&w).map(|(x, w)| x * w).sum::<f64>() / sw;
    let chi2 = v.iter().zip(u).map(|(x, u)| ((x - m) / u).powi(2)).sum::<f64>();
    let ddl = v.len().saturating_sub(1).max(1) as f64;
    Some((m, 1.0 / sw.sqrt(), chi2 / ddl))
}

/// Test de Grubbs (une valeur à la fois, bilatéral) : indices des valeurs
/// aberrantes au niveau `alpha`.
pub fn grubbs(v: &[f64], alpha: f64) -> Vec<usize> {
    let mut restants: Vec<usize> = (0..v.len()).collect();
    let mut sortis = Vec::new();
    while restants.len() >= 3 {
        let x: Vec<f64> = restants.iter().map(|&i| v[i]).collect();
        let (m, s) = (moyenne(&x), ecart_type(&x));
        if s == 0.0 {
            break;
        }
        let (k, g) = x.iter().enumerate().map(|(k, xi)| (k, (xi - m).abs() / s)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        let n = x.len() as f64;
        let t = student_quantile(1.0 - alpha / (2.0 * n), n - 2.0);
        let critique = (n - 1.0) / n.sqrt() * (t * t / (n - 2.0 + t * t)).sqrt();
        if g > critique {
            sortis.push(restants.remove(k));
        } else {
            break;
        }
    }
    sortis.sort_unstable();
    sortis
}

/// Critère de Chauvenet : rejeté si n·P(|Z| ≥ z) < 1/2.
pub fn chauvenet(v: &[f64]) -> Vec<usize> {
    let (m, s) = (moyenne(v), ecart_type(v));
    let n = v.len() as f64;
    (0..v.len()).filter(|&i| {
        let z = (v[i] - m).abs() / s;
        let p = 2.0 * (1.0 - proba::normale_repartition(z, 0.0, 1.0));
        s > 0.0 && n * p < 0.5
    }).collect()
}

/// Règle des quartiles (Tukey) : hors de [Q1 − 1,5·EI ; Q3 + 1,5·EI].
pub fn tukey(v: &[f64]) -> Vec<usize> {
    let (q1, q3) = (quantile(v, 0.25), quantile(v, 0.75));
    let ei = q3 - q1;
    (0..v.len()).filter(|&i| v[i] < q1 - 1.5 * ei || v[i] > q3 + 1.5 * ei).collect()
}

/// Test de Student : (t, ddl, p bilatéral). Deux échantillons : Welch ;
/// appariés : sur les différences ; un échantillon : face à `mu0`.
pub fn test_t(a: &[f64], b: Option<&[f64]>, mu0: f64, apparie: bool) -> Option<(f64, f64, f64)> {
    let (t, ddl) = match b {
        Some(b) if apparie => {
            if a.len() != b.len() || a.len() < 2 {
                return None;
            }
            let d: Vec<f64> = a.iter().zip(b).map(|(x, y)| x - y).collect();
            let n = d.len() as f64;
            ((moyenne(&d) - mu0) / (ecart_type(&d) / n.sqrt()), n - 1.0)
        }
        Some(b) => {
            if a.len() < 2 || b.len() < 2 {
                return None;
            }
            let (na, nb) = (a.len() as f64, b.len() as f64);
            let (va, vb) = (ecart_type(a).powi(2) / na, ecart_type(b).powi(2) / nb);
            let t = (moyenne(a) - moyenne(b) - mu0) / (va + vb).sqrt();
            let ddl = (va + vb).powi(2) / (va * va / (na - 1.0) + vb * vb / (nb - 1.0));
            (t, ddl)
        }
        None => {
            if a.len() < 2 {
                return None;
            }
            let n = a.len() as f64;
            ((moyenne(a) - mu0) / (ecart_type(a) / n.sqrt()), n - 1.0)
        }
    };
    let p = 2.0 * (1.0 - proba::student_repartition(t.abs(), ddl));
    t.is_finite().then_some((t, ddl, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derivee_et_integrale() {
        let xs = [0.0, 0.5, 1.5, 2.0, 3.0];
        let ys: Vec<f64> = xs.iter().map(|x| x * x).collect();
        let d = appliquer(&poids_derivee(&xs).unwrap(), &ys);
        // Exacte sur une parabole aux points intérieurs.
        for i in 1..4 {
            assert!((d[i] - 2.0 * xs[i]).abs() < 1e-12, "{d:?}");
        }
        let c = integrer_cumul(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0]);
        assert_eq!(c, vec![0.0, 0.5, 2.0]);
        assert_eq!(appliquer(&poids_cumul(&[0.0, 1.0, 2.0]), &[0.0, 1.0, 2.0]), c);
        assert_eq!(poids_interpolation(&[0.0, 2.0], 0.5), Some(vec![(0, 0.75), (1, 0.25)]));
        assert_eq!(poids_interpolation(&[0.0, 2.0], 3.0), None);
        // La spline passe par les points.
        let xs = [0.0, 1.0, 2.5, 3.0];
        let ys = [1.0, 3.0, -1.0, 2.0];
        let s = appliquer(&poids_spline(&xs, &xs), &ys);
        for k in 0..4 {
            assert!((s[k] - ys[k]).abs() < 1e-12);
        }
    }

    #[test]
    fn spectre_et_periode() {
        let dt = 0.01;
        let ts: Vec<f64> = (0..1000).map(|i| i as f64 * dt).collect();
        let ys: Vec<f64> = ts.iter().map(|t| 2.0 * (2.0 * std::f64::consts::PI * 7.3 * t).sin() + 1.0).collect();
        let (f, a) = spectre(&ys, dt, true);
        let (f0, a0) = frequence_dominante(&f, &a).unwrap();
        assert!((f0 - 7.3).abs() < 0.02, "{f0}");
        assert!((a0 - 2.0).abs() < 0.3, "{a0}");
        let (p, _, n) = periode(&ts, &ys).unwrap();
        assert!((p - 1.0 / 7.3).abs() < 1e-4 && n >= 70, "{p} {n}");
        // Une seule période enregistrée : deux demi-périodes.
        let ts: Vec<f64> = (0..=8).map(|k| k as f64 * 0.25).collect();
        let ys: Vec<f64> = ts.iter().map(|t| 10.0 * (std::f64::consts::PI * t).cos()).collect();
        let (p, _, _) = periode(&ts, &ys).unwrap();
        assert!((p - 2.0).abs() < 0.02, "{p}");
    }

    #[test]
    fn lissages() {
        let ys = [1.0, 2.0, 30.0, 4.0, 5.0];
        assert_eq!(ys[mediane_glissante(&ys, 3)[2]], 4.0);
        let p: Vec<f64> = (0..11).map(|i| (i * i) as f64).collect();
        let s = appliquer(&poids_savitzky_golay(p.len(), 5, 2), &p);
        // Exact sur un polynôme du degré du filtre, bords compris.
        for i in 0..11 {
            assert!((s[i] - p[i]).abs() < 1e-9);
        }
    }

    #[test]
    fn statistiques() {
        let v = [10.1, 10.3, 9.9, 10.0, 10.2, 13.5];
        assert_eq!(grubbs(&v, 0.05), vec![5]);
        assert_eq!(chauvenet(&v), vec![5]);
        assert_eq!(tukey(&v), vec![5]);
        let (m, u, _) = moyenne_ponderee(&[10.0, 12.0], &[1.0, 1.0]).unwrap();
        assert!((m - 11.0).abs() < 1e-12 && (u - 1.0 / 2f64.sqrt()).abs() < 1e-12);
        // Student : quantile à 97,5 % pour 9 ddl = 2.262.
        assert!((student_quantile(0.975, 9.0) - 2.262).abs() < 1e-3);
        let (t, ddl, p) = test_t(&[5.1, 4.9, 5.0, 5.2, 4.8], None, 5.0, false).unwrap();
        assert!(t.abs() < 1e-9 && ddl == 4.0 && (p - 1.0).abs() < 1e-9);
        assert!((quantile(&[1.0, 2.0, 3.0, 4.0], 0.25) - 1.75).abs() < 1e-12);
    }
}
