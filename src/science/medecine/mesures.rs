//! Biostatistique des tests et des mesures : courbe ROC, accord kappa,
//! limites de concordance, test de McNemar. Nombres purs : les données sont
//! vérifiées dans `biostatistique.rs`.

use super::calculs;
use crate::maths::proba;
use crate::science::donnees::signal;

/// Rangs de 1 à n ; les ex æquo ont le rang moyen.
pub fn rangs(v: &[f64]) -> Vec<f64> {
    let mut ordre: Vec<usize> = (0..v.len()).collect();
    ordre.sort_by(|&i, &j| v[i].total_cmp(&v[j]));
    let mut r = vec![0.0; v.len()];
    let mut debut = 0;
    while debut < ordre.len() {
        let mut fin = debut;
        while fin + 1 < ordre.len() && v[ordre[fin + 1]] == v[ordre[debut]] {
            fin += 1;
        }
        for &i in &ordre[debut..=fin] {
            r[i] = (debut + fin + 2) as f64 / 2.0;
        }
        debut = fin + 1;
    }
    r
}

/// Somme des carrés des écarts à la moyenne, divisée par n − 1.
fn variance(v: &[f64]) -> f64 {
    signal::ecart_type(v).powi(2)
}

// ─── Courbe ROC ──────────────────────────────────────────────────────────

/// Aire sous la courbe ROC et son erreur-type.
#[derive(Debug, PartialEq)]
pub struct Aire {
    pub aire: f64,
    /// Absente avec un seul malade ou un seul non-malade.
    pub erreur_type: Option<f64>,
}

/// Aire sous la courbe ROC empirique : probabilité qu'un malade ait une
/// valeur plus haute qu'un non-malade, une égalité comptant pour moitié
/// (Hanley et McNeil, 1982). Erreur-type de DeLong, DeLong et Clarke-Pearson
/// (1988), calculée par les rangs plutôt qu'en comparant toutes les paires.
pub fn aire_roc(malades: &[f64], non_malades: &[f64]) -> Aire {
    let (m, n) = (malades.len() as f64, non_malades.len() as f64);
    let ensemble: Vec<f64> = malades.iter().chain(non_malades).copied().collect();
    let tous = rangs(&ensemble);
    // Part des sujets de l'autre groupe que chacun dépasse.
    let part = |groupe: &[f64], rangs_ensemble: &[f64], autres: f64| -> Vec<f64> {
        rangs(groupe).iter().zip(rangs_ensemble).map(|(r, t)| (t - r) / autres).collect()
    };
    let v10 = part(malades, &tous[..malades.len()], n);
    let v01 = part(non_malades, &tous[malades.len()..], m);
    let erreur_type = (m > 1.0 && n > 1.0).then(|| (variance(&v10) / m + variance(&v01) / n).sqrt());
    Aire { aire: signal::moyenne(&v10), erreur_type }
}

/// Un point de la courbe ROC : « positif si la valeur atteint le seuil ».
#[derive(Debug, PartialEq)]
pub struct Point {
    /// Absent au premier point, où personne n'est positif.
    pub seuil: Option<f64>,
    pub faux_positifs: f64,
    pub sensibilite: f64,
}

/// Points de la courbe, du seuil le plus haut au plus bas : un par valeur
/// observée, après le point (0, 0).
pub fn courbe_roc(malades: &[f64], non_malades: &[f64]) -> Vec<Point> {
    let mut tous: Vec<(f64, bool)> = malades.iter().map(|x| (*x, true)).chain(non_malades.iter().map(|x| (*x, false))).collect();
    tous.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (m, n) = (malades.len() as f64, non_malades.len() as f64);
    let mut points = vec![Point { seuil: None, faux_positifs: 0.0, sensibilite: 0.0 }];
    let (mut vrais, mut faux) = (0.0, 0.0);
    for (i, (x, malade)) in tous.iter().enumerate() {
        if *malade { vrais += 1.0 } else { faux += 1.0 }
        if tous.get(i + 1).is_none_or(|suivant| suivant.0 != *x) {
            points.push(Point { seuil: Some(*x), faux_positifs: faux / n, sensibilite: vrais / m });
        }
    }
    points
}

// ─── Accord kappa ────────────────────────────────────────────────────────

/// Accord entre deux juges.
#[derive(Debug, PartialEq)]
pub struct Accord {
    pub observe: f64,
    pub hasard: f64,
    /// Absent quand le hasard donne à lui seul un accord total.
    pub kappa: Option<f64>,
    /// Absente quand elle vaut 0 : accord parfait, désaccord complet, ou un
    /// juge qui n'emploie qu'une catégorie.
    pub erreur_type: Option<f64>,
}

/// Kappa de Cohen (1960), ou kappa pondéré (Cohen, 1968) : `poids(i, j)` va
/// de 1 pour un accord à 0 pour le pire désaccord. Erreur-type pour grands
/// échantillons de Fleiss, Cohen et Everitt (1969).
pub fn kappa(tableau: &[Vec<f64>], poids: &dyn Fn(usize, usize) -> f64) -> Accord {
    let k = tableau.len();
    let n: f64 = tableau.iter().flatten().sum();
    let p = |i: usize, j: usize| tableau[i][j] / n;
    let lignes: Vec<f64> = (0..k).map(|i| (0..k).map(|j| p(i, j)).sum()).collect();
    let colonnes: Vec<f64> = (0..k).map(|j| (0..k).map(|i| p(i, j)).sum()).collect();
    let somme = |f: &dyn Fn(usize, usize) -> f64| -> f64 { (0..k).map(|i| (0..k).map(|j| f(i, j)).sum::<f64>()).sum() };
    let observe = somme(&|i, j| poids(i, j) * p(i, j));
    let hasard = somme(&|i, j| poids(i, j) * lignes[i] * colonnes[j]);
    // Un seul degré utilisé par les deux juges : 1 − hasard = 0.
    if (0..k).any(|i| tableau[i][i] == n) {
        return Accord { observe, hasard, kappa: None, erreur_type: None };
    }
    // Deux sommes égales aux arrondis près : kappa vaut 0, pas 5×10⁻¹⁷.
    let ecart = observe - hasard;
    let kappa = if ecart.abs() < 1e-15 { 0.0 } else { ecart / (1.0 - hasard) };
    let w_ligne: Vec<f64> = (0..k).map(|i| (0..k).map(|j| colonnes[j] * poids(i, j)).sum()).collect();
    let w_colonne: Vec<f64> = (0..k).map(|j| (0..k).map(|i| lignes[i] * poids(i, j)).sum()).collect();
    let carres = somme(&|i, j| p(i, j) * (poids(i, j) - (w_ligne[i] + w_colonne[j]) * (1.0 - kappa)).powi(2));
    let variance = carres - (kappa - hasard * (1.0 - kappa)).powi(2);
    // Une différence de deux nombres égaux ne laisse que du bruit d'arrondi.
    let erreur_type = (variance > 1e-12 * carres).then(|| (variance / n).sqrt() / (1.0 - hasard));
    Accord { observe, hasard, kappa: Some(kappa), erreur_type }
}

// ─── Concordance de deux mesures ─────────────────────────────────────────

/// Biais et limites de concordance de Bland et Altman.
#[derive(Debug, PartialEq)]
pub struct Concordance {
    pub biais: f64,
    pub ecart_type: f64,
    pub limites: (f64, f64),
    /// Demi-largeurs des intervalles du biais et de chaque limite.
    pub marge_biais: f64,
    pub marge_limites: f64,
}

/// Limites à 95 % : biais ± 1.96 écart type des différences. Intervalles de
/// Student, avec les erreurs-types s/√n (biais) et environ √(3s²/n)
/// (limites), données par Bland et Altman (1986). Au moins deux différences.
pub fn concordance(differences: &[f64], niveau: f64) -> Concordance {
    let n = differences.len() as f64;
    let biais = signal::moyenne(differences);
    let s = signal::ecart_type(differences);
    // 1.96, comme dans les articles, et non le quantile 1.959964.
    let etendue = 1.96 * s;
    let t = signal::student_quantile(0.5 + niveau / 2.0, n - 1.0);
    Concordance {
        biais,
        ecart_type: s,
        limites: (biais - etendue, biais + etendue),
        marge_biais: t * s / n.sqrt(),
        marge_limites: t * s * (3.0 / n).sqrt(),
    }
}

// ─── Test de McNemar ─────────────────────────────────────────────────────

/// Test de McNemar sur `b` et `c`, les paires en désaccord.
#[derive(Debug, PartialEq)]
pub struct McNemar {
    pub khi2: f64,
    /// Loi du khi-deux à 1 degré de liberté, sans correction de continuité.
    pub p: f64,
    /// Valeur p « mi-p » (Fagerland, Lydersen et Laake, 2013).
    pub p_mi: f64,
}

/// `None` sans paire en désaccord (0/0).
pub fn mcnemar(b: f64, c: f64) -> Option<McNemar> {
    let n = b + c;
    if n == 0.0 {
        return None;
    }
    let khi2 = (b - c) * (b - c) / n;
    let (moins, total) = (b.min(c) as i64, n as i64);
    let ponctuelle = proba::binomiale_proba(moins, total, 0.5);
    let p_mi = if b == c { 1.0 - ponctuelle / 2.0 } else { 2.0 * proba::binomiale_repartition(moins, total, 0.5) - ponctuelle };
    Some(McNemar { khi2, p: crate::maths::fonctions::erfc((khi2 / 2.0).sqrt()), p_mi })
}

/// Intervalle de (a + b)/n − (a + c)/n pour des données appariées : méthode
/// 10 de Newcombe (Statistics in Medicine, 1998, 17:2635-2650). Elle combine
/// les intervalles de Wilson des deux proportions en tenant compte de leur
/// corrélation ; la méthode prévoit de réduire de n/2 le numérateur d'une
/// corrélation positive, sans changer son signe.
pub fn newcombe_apparie(a: f64, b: f64, c: f64, d: f64, z: f64) -> (f64, f64) {
    let n = a + b + c + d;
    let (p1, p2) = ((a + b) / n, (a + c) / n);
    let ((l1, u1), (l2, u2)) = (calculs::wilson(a + b, n, z), calculs::wilson(a + c, n, z));
    let marges = (a + b) * (c + d) * (a + c) * (b + d);
    let ecart = a * d - b * c;
    let numerateur = if ecart > 0.0 { (ecart - n / 2.0).max(0.0) } else { ecart };
    let phi = if marges == 0.0 { 0.0 } else { numerateur / marges.sqrt() };
    let combiner = |x: f64, y: f64| (x * x - 2.0 * phi * x * y + y * y).max(0.0).sqrt();
    (p1 - p2 - combiner(p1 - l1, u2 - p2), p1 - p2 + combiner(u1 - p1, p2 - l2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, tolerance: f64) {
        assert!((x - attendu).abs() <= tolerance, "{x} au lieu de {attendu} (± {tolerance})");
    }

    #[test]
    fn rangs_avec_ex_aequo() {
        assert_eq!(rangs(&[3.0, 1.0, 3.0, 2.0, 3.0]), [4.0, 1.0, 4.0, 2.0, 4.0]);
        assert_eq!(rangs(&[]), Vec::<f64>::new());
    }

    /// Données de DeLong et al. (1988), 43 patientes, reprises dans la
    /// documentation de SAS (PROC LOGISTIC, exemple 8) avec ses résultats :
    /// albumine, protéines totales, score K-G, groupe.
    const DELONG: [(f64, f64, f64, u8); 43] = [
        (3.0, 5.8, 10.0, 0), (3.2, 6.3, 5.0, 1), (3.9, 6.8, 3.0, 1), (2.8, 4.8, 6.0, 0), (3.2, 5.8, 3.0, 1), (0.9, 4.0, 5.0, 0),
        (2.5, 5.7, 8.0, 0), (1.6, 5.6, 5.0, 1), (3.8, 5.7, 5.0, 1), (3.7, 6.7, 6.0, 1), (3.2, 5.4, 4.0, 1), (3.8, 6.6, 6.0, 1),
        (4.1, 6.6, 5.0, 1), (3.6, 5.7, 5.0, 1), (4.3, 7.0, 4.0, 1), (3.6, 6.7, 4.0, 0), (2.3, 4.4, 6.0, 1), (4.2, 7.6, 4.0, 0),
        (4.0, 6.6, 6.0, 0), (3.5, 5.8, 6.0, 1), (3.8, 6.8, 7.0, 1), (3.0, 4.7, 8.0, 0), (4.5, 7.4, 5.0, 1), (3.7, 7.4, 5.0, 1),
        (3.1, 6.6, 6.0, 1), (4.1, 8.2, 6.0, 1), (4.3, 7.0, 5.0, 1), (4.3, 6.5, 4.0, 1), (3.2, 5.1, 5.0, 1), (2.6, 4.7, 6.0, 1),
        (3.3, 6.8, 6.0, 0), (1.7, 4.0, 7.0, 0), (3.7, 6.1, 5.0, 1), (3.3, 6.3, 7.0, 1), (4.2, 7.7, 6.0, 1), (3.5, 6.2, 5.0, 1),
        (2.9, 5.7, 9.0, 0), (2.1, 4.8, 7.0, 1), (2.8, 6.2, 8.0, 0), (4.0, 7.0, 7.0, 1), (3.3, 5.7, 6.0, 1), (3.7, 6.9, 5.0, 1),
        (3.6, 6.6, 5.0, 1),
    ];

    #[test]
    fn exemple_publie_de_delong() {
        let z = calculs::z(0.95);
        type Colonne = fn(&(f64, f64, f64, u8)) -> f64;
        // Une valeur basse va avec le groupe 1 pour le score : signe changé.
        let cas: [(Colonne, f64, f64, f64, f64); 3] = [
            (|x| x.0, 0.7366, 0.0927, 0.5549, 0.9182),
            (|x| -x.2, 0.7258, 0.1028, 0.5243, 0.9273),
            (|x| x.1, 0.6478, 0.1000, 0.4518, 0.8439),
        ];
        for (colonne, aire, erreur_type, bas, haut) in cas {
            let groupe = |g: u8| DELONG.iter().filter(|x| x.3 == g).map(colonne).collect::<Vec<f64>>();
            let r = aire_roc(&groupe(1), &groupe(0));
            let e = r.erreur_type.unwrap();
            proche(r.aire, aire, 5e-5);
            proche(e, erreur_type, 5e-5);
            proche(r.aire - z * e, bas, 5e-5);
            proche(r.aire + z * e, haut, 5e-5);
        }
    }

    /// L'aire par les rangs, l'aire sous les points (trapèzes) et le compte
    /// de toutes les paires sont le même nombre ; l'erreur-type aussi se
    /// retrouve en comparant toutes les paires.
    #[test]
    fn aire_par_trois_chemins() {
        let malades = [3.0, 5.0, 5.0, 7.0, 2.0, 9.0];
        let sains = [1.0, 2.0, 5.0, 3.0, 0.5];
        let r = aire_roc(&malades, &sains);
        let gagne = |x: f64, y: f64| if x > y { 1.0 } else if x == y { 0.5 } else { 0.0 };
        let v10: Vec<f64> = malades.iter().map(|x| sains.iter().map(|y| gagne(*x, *y)).sum::<f64>() / 5.0).collect();
        let v01: Vec<f64> = sains.iter().map(|y| malades.iter().map(|x| gagne(*x, *y)).sum::<f64>() / 6.0).collect();
        proche(r.aire, signal::moyenne(&v10), 1e-15);
        proche(r.erreur_type.unwrap(), (variance(&v10) / 6.0 + variance(&v01) / 5.0).sqrt(), 1e-15);
        let points = courbe_roc(&malades, &sains);
        let trapezes: f64 = points.windows(2).map(|w| (w[1].faux_positifs - w[0].faux_positifs) * (w[0].sensibilite + w[1].sensibilite) / 2.0).sum();
        proche(r.aire, trapezes, 1e-15);
        assert_eq!(points.first(), Some(&Point { seuil: None, faux_positifs: 0.0, sensibilite: 0.0 }));
        assert_eq!(points.last(), Some(&Point { seuil: Some(0.5), faux_positifs: 1.0, sensibilite: 1.0 }));
        // Sept valeurs différentes, et le point (0, 0).
        assert_eq!(points.len(), 8);
    }

    #[test]
    fn aire_aux_limites() {
        assert_eq!(aire_roc(&[3.0, 4.0], &[1.0, 2.0]), Aire { aire: 1.0, erreur_type: Some(0.0) });
        assert_eq!(aire_roc(&[1.0, 1.0], &[1.0, 1.0]), Aire { aire: 0.5, erreur_type: Some(0.0) });
        assert_eq!(aire_roc(&[2.0], &[1.0, 3.0]), Aire { aire: 0.5, erreur_type: None });
    }

    fn identite(i: usize, j: usize) -> f64 {
        if i == j { 1.0 } else { 0.0 }
    }

    fn lineaire(k: usize) -> impl Fn(usize, usize) -> f64 {
        move |i, j| 1.0 - i.abs_diff(j) as f64 / (k - 1) as f64
    }

    /// Documentation de SAS (PROC FREQ, deux dermatologues), puis exemple à
    /// trois degrés d'un article de SUGI 22 : kappa simple et linéaire.
    #[test]
    fn exemples_publies_de_kappa() {
        let z = calculs::z(0.95);
        let verifier = |a: Accord, kappa: f64, erreur_type: f64, bas: f64, haut: f64, tolerance: f64| {
            let (k, e) = (a.kappa.unwrap(), a.erreur_type.unwrap());
            proche(k, kappa, tolerance);
            proche(e, erreur_type, tolerance);
            proche(k - z * e, bas, tolerance);
            proche(k + z * e, haut, tolerance);
        };
        let peau = [vec![10.0, 4.0, 1.0, 0.0], vec![5.0, 10.0, 12.0, 2.0], vec![2.0, 4.0, 12.0, 5.0], vec![0.0, 2.0, 6.0, 13.0]];
        verifier(kappa(&peau, &identite), 0.3449, 0.0724, 0.2030, 0.4868, 5e-5);
        let trois = [vec![9.0, 0.0, 1.0], vec![1.0, 3.0, 1.0], vec![0.0, 1.0, 8.0]];
        verifier(kappa(&trois, &identite), 0.738, 0.117, 0.509, 0.967, 5e-4);
        verifier(kappa(&trois, &lineaire(3)), 0.784, 0.106, 0.576, 0.992, 5e-4);
    }

    /// Avec des poids quadratiques, kappa se calcule aussi par les moyennes
    /// et les variances des notes : 2·cov / (var₁ + var₂ + (m₁ − m₂)²).
    #[test]
    fn kappa_quadratique_par_les_variances() {
        let t = [vec![10.0, 4.0, 1.0, 0.0], vec![5.0, 10.0, 12.0, 2.0], vec![2.0, 4.0, 12.0, 5.0], vec![0.0, 2.0, 6.0, 13.0]];
        let quadratique = |i: usize, j: usize| 1.0 - (i.abs_diff(j) as f64 / 3.0).powi(2);
        let moyenne = |f: &dyn Fn(f64, f64) -> f64| -> f64 { t.iter().enumerate().map(|(i, l)| l.iter().enumerate().map(|(j, x)| x * f(i as f64, j as f64)).sum::<f64>()).sum::<f64>() / 88.0 };
        let (m1, m2) = (moyenne(&|i, _| i), moyenne(&|_, j| j));
        let (v1, v2) = (moyenne(&|i, _| (i - m1).powi(2)), moyenne(&|_, j| (j - m2).powi(2)));
        let cov = moyenne(&|i, j| (i - m1) * (j - m2));
        proche(kappa(&t, &quadratique).kappa.unwrap(), 2.0 * cov / (v1 + v2 + (m1 - m2).powi(2)), 1e-14);
    }

    #[test]
    fn kappa_aux_limites() {
        // Un seul degré employé : 0/0.
        assert_eq!(kappa(&[vec![7.0, 0.0], vec![0.0, 0.0]], &identite).kappa, None);
        // Accord parfait et désaccord parfait : l'erreur-type vaut 0.
        for (t, attendu) in [([vec![6.0, 0.0], vec![0.0, 4.0]], 1.0), ([vec![0.0, 5.0], vec![5.0, 0.0]], -1.0)] {
            let a = kappa(&t, &identite);
            proche(a.kappa.unwrap(), attendu, 1e-15);
            assert_eq!(a.erreur_type, None);
        }
        // Un juge n'emploie qu'une catégorie : kappa vaut toujours 0.
        for t in [[vec![5.0, 5.0], vec![0.0, 0.0]], [vec![3.0, 0.0], vec![7.0, 0.0]], [vec![0.0, 9.0], vec![0.0, 0.0]]] {
            let a = kappa(&t, &identite);
            assert_eq!((a.kappa, a.erreur_type), (Some(0.0), None), "{t:?}");
        }
        // Aucun lien entre les juges : kappa nul.
        proche(kappa(&[vec![12.0, 28.0], vec![18.0, 42.0]], &identite).kappa.unwrap(), 0.0, 1e-15);
    }

    /// Bland et Altman (1986), débit de pointe de 17 personnes : biais −2.1,
    /// écart type 38.8, biais de −22.0 à 17.8 L/min. Leurs limites (−79.7 et
    /// 75.5) emploient 2 écarts types au lieu de 1.96.
    #[test]
    fn exemple_publie_de_bland_et_altman() {
        let wright = [494.0, 395.0, 516.0, 434.0, 476.0, 557.0, 413.0, 442.0, 650.0, 433.0, 417.0, 656.0, 267.0, 478.0, 178.0, 423.0, 427.0];
        let mini = [512.0, 430.0, 520.0, 428.0, 500.0, 600.0, 364.0, 380.0, 658.0, 445.0, 432.0, 626.0, 260.0, 477.0, 259.0, 350.0, 451.0];
        let d: Vec<f64> = wright.iter().zip(mini).map(|(x, y)| x - y).collect();
        let c = concordance(&d, 0.95);
        proche(c.biais, -2.1, 0.05);
        proche(c.ecart_type, 38.8, 0.05);
        // −79.7 = −2.1 − 2 × 38.8, calculé sur les valeurs déjà arrondies.
        proche(c.biais - 2.0 * c.ecart_type, -79.7, 0.1);
        proche(c.biais + 2.0 * c.ecart_type, 75.5, 0.1);
        proche(c.biais - c.marge_biais, -22.0, 0.1);
        proche(c.biais + c.marge_biais, 17.8, 0.05);
        // −79.7 ± 2.12 × 16.3 : −114.3 à −45.1.
        proche(c.marge_limites, (114.3 - 45.1) / 2.0, 0.1);
    }

    /// Giavarina (2015), tableaux 1 et 2 : 30 paires, limites avec 1.96.
    #[test]
    fn exemple_publie_de_giavarina() {
        let d = [
            -7.0, -11.0, -20.0, -4.0, 11.0, -14.0, 10.0, -8.0, -2.0, 18.0, -32.0, 20.0, -31.0, -59.0, -25.0, -80.0, 30.0, -34.0, -29.0, -87.0,
            -76.0, -48.0, -88.0, -66.0, -43.0, -51.0, -21.0, -57.0, -51.0, 40.0,
        ];
        let c = concordance(&d, 0.95);
        proche(c.biais, -27.17, 5e-3);
        proche(c.ecart_type, 34.81, 5e-3);
        proche(c.limites.0, -95.39, 0.01);
        proche(c.limites.1, 41.05, 0.01);
        proche(c.marge_biais, 13.00, 5e-3);
        proche(c.marge_limites, 22.51, 0.01);
    }

    /// Fagerland, Lydersen et Laake (2013), tableau 6.
    #[test]
    fn exemples_publies_de_mcnemar() {
        for (b, c, p, p_mi) in [(1.0, 7.0, 0.0339, 0.0391), (6.0, 16.0, 0.0330, 0.0347)] {
            for r in [mcnemar(b, c).unwrap(), mcnemar(c, b).unwrap()] {
                proche(r.p, p, 5e-5);
                proche(r.p_mi, p_mi, 5e-5);
            }
        }
        assert_eq!(mcnemar(0.0, 0.0), None);
        // Autant de changements dans les deux sens : 1 − C(10, 5)/2¹¹.
        let r = mcnemar(5.0, 5.0).unwrap();
        assert_eq!((r.khi2, r.p), (0.0, 1.0));
        proche(r.p_mi, 1.0 - 252.0 / 2048.0, 1e-13);
        // Beaucoup de paires : les deux valeurs p se rejoignent.
        let r = mcnemar(4_999_000_000.0, 5_001_000_000.0).unwrap();
        proche(r.p_mi, r.p, 1e-6);
    }

    /// NCSS (documentation, 30, 6, 5, 9) et paquet R `contingencytables` de
    /// Fagerland et al. (Cavo et al. ; table à deux paires).
    #[test]
    fn exemples_publies_de_newcombe_apparie() {
        let z = calculs::z(0.95);
        for ((a, b, c, d), bas, haut) in [((30.0, 6.0, 5.0, 9.0), -0.1145, 0.1537), ((59.0, 6.0, 16.0, 80.0), -0.1186, -0.0046), ((1.0, 0.0, 0.0, 1.0), -0.5734, 0.5734)] {
            let (l, u) = newcombe_apparie(a, b, c, d, z);
            proche(l, bas, 5e-5);
            proche(u, haut, 5e-5);
        }
        // Aucune marge nulle n'arrête le calcul, et l'intervalle reste borné.
        for (a, b, c, d) in [(9.0, 0.0, 0.0, 0.0), (0.0, 9.0, 0.0, 0.0), (0.0, 0.0, 9.0, 0.0), (0.0, 0.0, 0.0, 9.0)] {
            let (l, u) = newcombe_apparie(a, b, c, d, z);
            assert!(-1.0 <= l && l < u && u <= 1.0, "{a} {b} {c} {d} : {l} {u}");
        }
    }
}
