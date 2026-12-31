//! Populations types et table d'années perdues, recopiées des publications
//! citées dans `EPIDEMIOLOGIE.md`. Nombres purs : les données sont vérifiées
//! dans `populations.rs`.

/// Une répartition par âge publiée. La dernière tranche est ouverte.
pub struct PopulationType {
    pub cle: &'static str,
    pub nom: &'static str,
    /// La première année est séparée des quatre suivantes.
    premiere_annee: bool,
    /// Personnes par tranche, pour 100 000 (à l'arrondi de la publication
    /// près).
    pub poids: &'static [u32],
}

pub const POPULATIONS: &[PopulationType] = &[
    PopulationType {
        cle: "oms_2026", nom: "OMS, 2026", premiere_annee: false,
        poids: &[7210, 7130, 7110, 7120, 7150, 7080, 6890, 6660, 6350, 6040, 5750, 5410, 4970, 4430, 3770, 2980, 2080, 1890],
    },
    PopulationType {
        cle: "oms_2001", nom: "OMS, 2001", premiere_annee: false,
        poids: &[8860, 8690, 8600, 8470, 8220, 7930, 7610, 7150, 6590, 6040, 5370, 4550, 3720, 2960, 2210, 1520, 910, 440, 150, 40, 5],
    },
    PopulationType {
        cle: "europe_2013", nom: "Europe, 2013", premiere_annee: true,
        poids: &[1000, 4000, 5500, 5500, 5500, 6000, 6000, 6500, 7000, 7000, 7000, 7000, 6500, 6000, 5500, 5000, 4000, 2500, 1500, 800, 200],
    },
    PopulationType {
        cle: "europe_1976", nom: "Europe, 1976", premiere_annee: true,
        poids: &[1600, 6400, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 6000, 5000, 4000, 3000, 2000, 1000, 1000],
    },
    PopulationType {
        cle: "segi", nom: "Segi, 1960", premiere_annee: false,
        poids: &[12000, 10000, 9000, 9000, 8000, 8000, 6000, 6000, 6000, 6000, 5000, 4000, 4000, 3000, 2000, 1000, 500, 500],
    },
];

impl PopulationType {
    /// Début de chaque tranche, en années.
    pub fn ages(&self) -> Vec<f64> {
        (0..self.poids.len()).map(|i| match (self.premiere_annee, i) {
            (false, i) => 5.0 * i as f64,
            (true, 0 | 1) => i as f64,
            (true, i) => 5.0 * (i - 1) as f64,
        }).collect()
    }

    /// Poids des tranches qui commencent à `debuts`, des limites de la
    /// population type ; la dernière s'arrête à `fin`, ou reste ouverte.
    pub fn regrouper(&self, debuts: &[f64], fin: Option<f64>) -> Vec<u32> {
        let ages = self.ages();
        debuts.iter().enumerate().map(|(i, debut)| {
            let suivant = debuts.get(i + 1).copied().or(fin).unwrap_or(f64::INFINITY);
            ages.iter().zip(self.poids).filter(|(a, _)| **a >= *debut && **a < suivant).map(|(_, p)| p).sum()
        }).collect()
    }
}

/// Vingt-huit jours, en années.
const VINGT_HUIT_JOURS: f64 = 28.0 / 365.25;

/// OMS, 2026 : début de la tranche d'âge, et années qu'un décès y fait
/// perdre. La dernière est ouverte.
pub const ANNEES_PERDUES: [(f64, f64); 20] = [
    (0.0, 92.65), (VINGT_HUIT_JOURS, 92.21), (1.0, 89.74), (5.0, 85.25), (10.0, 80.26), (15.0, 75.27), (20.0, 70.28), (25.0, 65.31), (30.0, 60.34), (35.0, 55.38),
    (40.0, 50.43), (45.0, 45.51), (50.0, 40.61), (55.0, 35.74), (60.0, 30.92), (65.0, 26.21), (70.0, 21.62), (75.0, 17.19), (80.0, 13.08), (85.0, 7.28),
];

/// Un âge de l'OMS, à un tiers de jour près : 28 jours font 0,0767 an.
fn meme_age(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// Années perdues par un décès de la tranche `debut..fin` ; sinon, la plus
/// grande et la plus petite valeur de l'OMS entre ces âges.
pub fn annees_perdues(debut: f64, fin: Option<f64>) -> Result<f64, (f64, f64)> {
    let suivante = |i: usize| ANNEES_PERDUES.get(i + 1).map(|t| t.0);
    let exacte = ANNEES_PERDUES.iter().enumerate().find(|(i, t)| meme_age(t.0, debut) && match (suivante(*i), fin) {
        (None, None) => true,
        (Some(a), Some(b)) => meme_age(a, b),
        _ => false,
    });
    if let Some((_, t)) = exacte {
        return Ok(t.1);
    }
    let touchees: Vec<f64> = ANNEES_PERDUES.iter().enumerate().filter(|(i, t)| suivante(*i).is_none_or(|s| s > debut) && fin.is_none_or(|f| t.0 < f)).map(|(_, t)| t.1).collect();
    Err((touchees[0], touchees[touchees.len() - 1]))
}
