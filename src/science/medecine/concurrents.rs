//! Calculs des risques concurrents : plusieurs causes, dont la première qui
//! survient empêche les autres.

/// Durée de suivi, et le rang de la cause survenue (`None` : suivi arrêté).
pub type Issue = (f64, Option<usize>);

/// Une date où quelque chose est survenu.
#[derive(Debug)]
pub struct Date {
    pub temps: f64,
    pub a_risque: usize,
    /// Part des sujets à qui rien n'est encore arrivé.
    pub survie: f64,
    /// Incidence cumulée de chaque cause, et sa variance.
    pub incidences: Vec<(f64, f64)>,
}

/// Dates d'événement en ordre croissant.
fn dates(suivis: &[Issue]) -> Vec<f64> {
    let mut t: Vec<f64> = suivis.iter().filter(|s| s.1.is_some()).map(|s| s.0).collect();
    t.sort_by(f64::total_cmp);
    t.dedup();
    t
}

/// Sujets encore suivis, et ceux touchés par chaque cause, à chaque date.
fn comptes(suivis: &[Issue], dates: &[f64], causes: usize) -> Vec<(f64, Vec<f64>)> {
    let mut durees: Vec<f64> = suivis.iter().map(|s| s.0).collect();
    durees.sort_by(f64::total_cmp);
    let mut lus: Vec<(f64, Vec<f64>)> = dates.iter().map(|t| ((durees.len() - durees.partition_point(|x| x < t)) as f64, vec![0.0; causes])).collect();
    for (t, cause) in suivis {
        if let (Some(c), Ok(i)) = (cause, dates.binary_search_by(|d| d.total_cmp(t))) {
            lus[i].1[*c] += 1.0;
        }
    }
    lus
}

/// Correction de la variance quand `d` événements ont la même date, parmi
/// `n` sujets.
fn simultanes(d: f64, n: f64) -> f64 {
    if d > 1.0 { 1.0 - (d - 1.0) / (n - 1.0) } else { 1.0 }
}

/// Incidence cumulée de chaque cause (Aalen, 1978), avec sa
/// variance.
pub fn incidences(suivis: &[Issue], causes: usize) -> Vec<Date> {
    let dates = dates(suivis);
    let mut survie = 1.0;
    let mut valeurs = vec![0.0; causes];
    // Pour une cause : F(t) − vraie valeur ≈ Σ (a − b·[F(t) − F(u)])·dM(u).
    // Sommes de a'², a'·b et b², où a' = a − b·[F(t) − F(u)] suit F(t).
    let mut sommes = vec![[0.0_f64; 3]; causes];
    dates.iter().zip(comptes(suivis, &dates, causes)).map(|(temps, (n, d))| {
        let tous: f64 = d.iter().sum();
        let avant = survie;
        survie = avant * (n - tous) / n;
        let b = if n > tous { 1.0 / survie } else { 0.0 };
        for (c, [aa, ab, bb]) in sommes.iter_mut().enumerate() {
            let hausse = avant * d[c] / n;
            *aa += hausse * (hausse * *bb - 2.0 * *ab);
            *ab -= hausse * *bb;
            valeurs[c] += hausse;
            let poids = |d: f64| avant * avant * d / (n * n) * simultanes(d, n);
            let (elle, autres) = (poids(d[c]), poids(tous - d[c]));
            *aa += elle;
            *ab += b * elle;
            *bb += b * b * (elle + autres);
        }
        Date { temps: *temps, a_risque: n as usize, survie, incidences: valeurs.iter().zip(&sommes).map(|(f, s)| (*f, s[0].max(0.0))).collect() }
    }).collect()
}

/// Ce que le test de Gray garde d'une date, pour chaque groupe.
struct Etape {
    /// Poids du groupe r dans l'écart du groupe k, et sa somme jusqu'ici.
    a: Vec<Vec<f64>>,
    cumul: Vec<Vec<f64>>,
    /// (1 − incidence commune) / survie du groupe.
    ecart: Vec<f64>,
    /// Variances de ce qui vient de la cause, puis des autres.
    variances: Vec<(f64, f64)>,
}

/// Écarts entre les groupes pour une cause, et leur covariance (Gray, 1988,
/// poids constant) : comme un log-rank, où un sujet touché par une autre
/// cause compte encore, à la part de ceux qui seraient toujours suivis.
pub fn gray(groupes: &[Vec<Issue>], cause: usize) -> (Vec<f64>, Vec<Vec<f64>>) {
    let k = groupes.len();
    let deux: Vec<Vec<Issue>> = groupes.iter().map(|g| g.iter().map(|(t, c)| (*t, c.map(|c| usize::from(c != cause)))).collect()).collect();
    let dates = dates(&deux.concat());
    let lus: Vec<Vec<(f64, Vec<f64>)>> = deux.iter().map(|g| comptes(g, &dates, 2)).collect();
    let (mut survies, mut incidences, mut commune) = (vec![1.0; k], vec![0.0; k], 0.0);
    let mut ecarts = vec![0.0; k];
    let mut cumul = vec![vec![0.0; k]; k];
    let mut etapes = Vec::new();
    for i in 0..dates.len() {
        let n: Vec<f64> = lus.iter().map(|g| g[i].0).collect();
        let d: Vec<(f64, f64)> = lus.iter().map(|g| (g[i].1[0], g[i].1[1])).collect();
        let ensemble: f64 = d.iter().map(|d| d.0).sum();
        // Effectif au départ qui donnerait n sujets suivis aujourd'hui.
        let h: Vec<f64> = n.iter().zip(&survies).map(|(n, s)| if *n > 0.0 { n / s } else { 0.0 }).collect();
        let a_risque: Vec<f64> = h.iter().zip(&incidences).map(|(h, f)| h * (1.0 - f)).collect();
        let (h_total, r_total) = (h.iter().sum::<f64>(), a_risque.iter().sum::<f64>());
        let hausse = ensemble / h_total;
        let mut a = vec![vec![0.0; k]; k];
        for g in 0..k {
            if ensemble > 0.0 {
                ecarts[g] += d[g].0 - ensemble * a_risque[g] / r_total;
            }
            for r in 0..k {
                a[g][r] = h[r] * (f64::from(u8::from(g == r)) - h[g] / h_total);
                if ensemble > 0.0 {
                    cumul[g][r] += a[g][r] * hausse / (1.0 - commune);
                }
            }
        }
        commune += hausse;
        let (mut ecart, mut variances) = (vec![0.0; k], vec![(0.0, 0.0); k]);
        for r in (0..k).filter(|r| n[*r] > 0.0) {
            let avant = survies[r];
            survies[r] = avant * (n[r] - d[r].0 - d[r].1) / n[r];
            incidences[r] += avant * d[r].0 / n[r];
            if survies[r] > 0.0 {
                ecart[r] = (1.0 - commune) / survies[r];
                variances[r].1 = avant * avant * d[r].1 / (n[r] * n[r]) * simultanes(d[r].1, n[r]);
            }
            variances[r].0 = avant * hausse / n[r] * simultanes(ensemble, h_total * avant);
        }
        etapes.push(Etape { a, cumul: cumul.clone(), ecart, variances });
    }
    let mut covariance = vec![vec![0.0; k]; k];
    for e in &etapes {
        for r in 0..k {
            let reste = |g: usize| cumul[g][r] - e.cumul[g][r];
            let elle: Vec<f64> = (0..k).map(|g| e.a[g][r] + reste(g) * (1.0 - e.ecart[r])).collect();
            let autres: Vec<f64> = (0..k).map(|g| reste(g) * e.ecart[r]).collect();
            for g in 0..k {
                for j in 0..k {
                    covariance[g][j] += elle[g] * elle[j] * e.variances[r].0 + autres[g] * autres[j] * e.variances[r].1;
                }
            }
        }
    }
    (ecarts, covariance)
}
