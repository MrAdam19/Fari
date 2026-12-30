//! Intervalles de confiance des proportions, des taux et des comparaisons
//! de risques. Nombres purs : les données sont vérifiées dans `api.rs`.

use crate::maths::proba;

/// Quantile de la loi normale pour un intervalle bilatéral (0.95 → 1.96).
pub fn z(niveau: f64) -> f64 {
    -proba::normale_quantile_std((1.0 - niveau) / 2.0)
}

/// Intervalle du score pour une proportion x/n (Wilson, JASA, 1927), sans
/// correction de continuité. n > 0.
pub fn wilson(x: f64, n: f64, z: f64) -> (f64, f64) {
    let z2 = z * z;
    let centre = 2.0 * x + z2;
    let demi = z * (z2 + 4.0 * x * (1.0 - x / n)).sqrt();
    let d = 2.0 * (n + z2);
    // Aux bords, la formule vaut exactement 0 ou 1 : pas de bruit d'arrondi.
    (if x == 0.0 { 0.0 } else { (centre - demi) / d }, if x == n { 1.0 } else { (centre + demi) / d })
}

/// Intervalle de x1/n1 − x2/n2, deux groupes indépendants : méthode 10 de
/// Newcombe (Statistics in Medicine, 1998, 17:873-890), qui combine les
/// intervalles de Wilson des deux proportions, sans correction de
/// continuité.
pub fn newcombe(x1: f64, n1: f64, x2: f64, n2: f64, z: f64) -> (f64, f64) {
    let (p1, p2) = (x1 / n1, x2 / n2);
    let ((l1, u1), (l2, u2)) = (wilson(x1, n1, z), wilson(x2, n2, z));
    let d = p1 - p2;
    (d - (p1 - l1).hypot(u2 - p2), d + (u1 - p1).hypot(p2 - l2))
}

/// Intervalle exact d'une moyenne de Poisson quand x cas sont observés
/// (Garwood, Biometrika, 1936) : la borne basse rend « x cas ou plus » de
/// probabilité α/2, la borne haute « x cas ou moins ». Autrement dit
/// χ²(α/2 ; 2x)/2 et χ²(1 − α/2 ; 2x + 2)/2.
pub fn garwood(x: f64, niveau: f64) -> (f64, f64) {
    let demi_alpha = (1.0 - niveau) / 2.0;
    (if x == 0.0 { 0.0 } else { quantile_gamma(x, demi_alpha) }, quantile_gamma(x + 1.0, 1.0 - demi_alpha))
}

/// Quantile de la loi gamma de forme `a` et d'échelle 1.
pub fn quantile_gamma(a: f64, p: f64) -> f64 {
    let marge = 10.0 * a.sqrt() + 10.0;
    proba::quantile_numerique(&|m| proba::gamma_inc(a, m), p, (a - marge).max(0.0), a + marge)
}

/// Mesure d'association : la valeur et son intervalle, et la raison quand
/// l'un des deux n'existe pas.
#[derive(Debug, PartialEq)]
pub struct Mesure {
    pub valeur: Option<f64>,
    pub intervalle: Option<(f64, f64)>,
    pub raison: Option<String>,
}

impl Mesure {
    fn indefinie(nom: &str, cause: &str) -> Mesure {
        Mesure { valeur: None, intervalle: None, raison: Some(format!("{nom} indéfini : {cause} (division par zéro)")) }
    }

    fn sans_intervalle(valeur: f64, nom: &str, cause: &str) -> Mesure {
        Mesure { valeur: Some(valeur), intervalle: None, raison: Some(format!("intervalle du {nom} indéfini : {cause}")) }
    }

    /// Intervalle symétrique sur l'échelle du logarithme.
    fn logarithmique(valeur: f64, erreur_type: f64, z: f64) -> Mesure {
        let (l, e) = (valeur.ln(), z * erreur_type);
        Mesure { valeur: Some(valeur), intervalle: Some(((l - e).exp(), (l + e).exp())), raison: None }
    }
}

const SANS_CAS_EXPOSES: &str = "aucun cas chez les exposés";
const SANS_CAS_NON_EXPOSES: &str = "aucun cas chez les non exposés";

/// Ce qu'il faut dire quand un rapport de deux proportions, ou son
/// intervalle, n'existe pas.
struct Causes {
    nom: &'static str,
    /// x1 = 0
    premier_nul: &'static str,
    /// x2 = 0
    second_nul: &'static str,
    /// x1 = n1 et x2 = n2
    tous: &'static str,
}

/// (x1/n1)/(x2/n2), deux groupes indépendants, intervalle logarithmique de
/// Katz et al. (Biometrics, 1978).
fn rapport_proportions(x1: f64, n1: f64, x2: f64, n2: f64, z: f64, causes: &Causes) -> Mesure {
    let nom = causes.nom;
    if x2 == 0.0 {
        return Mesure::indefinie(nom, causes.second_nul);
    }
    let v = (x1 / n1) / (x2 / n2);
    if x1 == 0.0 {
        return Mesure::sans_intervalle(v, nom, &format!("{} (logarithme de zéro)", causes.premier_nul));
    }
    if x1 == n1 && x2 == n2 {
        // L'erreur-type vaut 0 : l'intervalle [1, 1] ferait croire à une certitude.
        return Mesure::sans_intervalle(v, nom, &format!("{} (erreur-type nulle)", causes.tous));
    }
    Mesure::logarithmique(v, ((n1 - x1) / (x1 * n1) + (n2 - x2) / (x2 * n2)).sqrt(), z)
}

/// Risque relatif (x1/n1)/(x2/n2) et son intervalle de Katz.
pub fn risque_relatif(x1: f64, n1: f64, x2: f64, n2: f64, z: f64) -> Mesure {
    rapport_proportions(x1, n1, x2, n2, z, &Causes {
        nom: "risque relatif",
        premier_nul: SANS_CAS_EXPOSES,
        second_nul: SANS_CAS_NON_EXPOSES,
        tous: "tous les sujets des deux groupes sont des cas",
    })
}

/// Rapports de vraisemblance positif Se/(1 − Sp) et négatif (1 − Se)/Sp. Ce
/// sont des rapports de deux proportions indépendantes : l'intervalle de
/// Simel, Samsa et Matchar (1991) est celui de Katz.
pub fn rapports_vraisemblance(vp: f64, faux_n: f64, fp: f64, vn: f64, z: f64) -> (Mesure, Mesure) {
    let (malades, sains) = (vp + faux_n, vn + fp);
    let positif = rapport_proportions(vp, malades, fp, sains, z, &Causes {
        nom: "rapport de vraisemblance positif",
        premier_nul: "aucun vrai positif",
        second_nul: "aucun faux positif",
        tous: "tous les résultats sont positifs",
    });
    let negatif = rapport_proportions(faux_n, malades, vn, sains, z, &Causes {
        nom: "rapport de vraisemblance négatif",
        premier_nul: "aucun faux négatif",
        second_nul: "aucun vrai négatif",
        tous: "tous les résultats sont négatifs",
    });
    (positif, negatif)
}

/// Rapport de cotes ad/(bc), intervalle logarithmique de Woolf (Annals of
/// Human Genetics, 1955).
pub fn rapport_cotes(x1: f64, n1: f64, x2: f64, n2: f64, z: f64) -> Mesure {
    let nom = "rapport de cotes";
    let (a, b, c, d) = (x1, n1 - x1, x2, n2 - x2);
    if c == 0.0 {
        return Mesure::indefinie(nom, SANS_CAS_NON_EXPOSES);
    }
    if b == 0.0 {
        return Mesure::indefinie(nom, "tous les exposés sont des cas");
    }
    let v = (a / b) / (c / d);
    if a == 0.0 {
        return Mesure::sans_intervalle(0.0, nom, &format!("{SANS_CAS_EXPOSES} (logarithme de zéro)"));
    }
    if d == 0.0 {
        return Mesure::sans_intervalle(0.0, nom, "tous les non exposés sont des cas (logarithme de zéro)");
    }
    Mesure::logarithmique(v, (1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d).sqrt(), z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, tolerance: f64) {
        assert!((x - attendu).abs() <= tolerance, "{x} au lieu de {attendu} (± {tolerance})");
    }

    /// Bornes publiées avec un certain nombre de décimales.
    fn bornes(i: (f64, f64), attendu: (f64, f64), tolerance: (f64, f64)) {
        proche(i.0, attendu.0, tolerance.0);
        proche(i.1, attendu.1, tolerance.1);
    }

    #[test]
    fn quantile_normal() {
        proche(z(0.95), 1.959_963_984_540_054, 1e-14);
        proche(z(0.99), 2.575_829_303_548_901, 1e-14);
    }

    /// Les bornes de Wilson sont les racines de (p − x/n)² = z²·p(1 − p)/n :
    /// vérifie la formule par sa définition, sans la réécrire.
    #[test]
    fn wilson_par_sa_definition() {
        for (x, n) in [(7.0, 34.0), (1.0, 34.0), (468.0, 1150.0), (3.0, 1e6), (999.0, 1000.0)] {
            for niveau in [0.5, 0.9, 0.95, 0.999] {
                let z = z(niveau);
                let (l, u) = wilson(x, n, z);
                assert!(0.0 < l && l < x / n && x / n < u && u < 1.0);
                for p in [l, u] {
                    let (g, d) = ((p - x / n).powi(2), z * z * p * (1.0 - p) / n);
                    proche(g, d, 1e-9 * d);
                }
            }
        }
    }

    #[test]
    fn wilson_aux_bords() {
        let z = z(0.95);
        let (l, u) = wilson(0.0, 20.0, z);
        assert_eq!(l, 0.0);
        proche(u, z * z / (20.0 + z * z), 1e-15);
        let (l, u) = wilson(20.0, 20.0, z);
        assert_eq!(u, 1.0);
        proche(l, 20.0 / (20.0 + z * z), 1e-15);
    }

    /// Fagerland, Lydersen et Laake (Stat Methods Med Res, 2015), tableaux
    /// 2, 3, 5 et 6 : 7 sur 34 contre 1 sur 34.
    #[test]
    fn exemple_publie_de_fagerland() {
        let z = z(0.95);
        bornes(newcombe(7.0, 34.0, 1.0, 34.0, z), (0.019, 0.34), (5e-4, 5e-3));
        let rr = risque_relatif(7.0, 34.0, 1.0, 34.0, z);
        proche(rr.valeur.unwrap(), 7.0, 1e-12);
        bornes(rr.intervalle.unwrap(), (0.91, 54.0), (5e-3, 0.5));
        let rc = rapport_cotes(7.0, 34.0, 1.0, 34.0, z);
        proche(rc.valeur.unwrap(), 8.6, 0.05);
        bornes(rc.intervalle.unwrap(), (0.99, 74.0), (5e-3, 0.5));
    }

    /// 56 sur 70 contre 48 sur 80 : bornes recalculées hors de Fari, en
    /// cherchant les bornes de Wilson par dichotomie sur le test du score.
    #[test]
    fn newcombe_recalcule_a_part() {
        bornes(newcombe(56.0, 70.0, 48.0, 80.0, z(0.95)), (0.052_431_47, 0.333_872_7), (1e-8, 1e-7));
    }

    /// Bland, cours de l'université d'York : 26 sur 273 contre 44 sur 1046.
    #[test]
    fn exemple_publie_de_bland() {
        let z = z(0.95);
        let rr = risque_relatif(26.0, 273.0, 44.0, 1046.0, z);
        proche(rr.valeur.unwrap(), 2.26, 5e-3);
        bornes(rr.intervalle.unwrap(), (1.42, 3.61), (5e-3, 5e-3));
        let rc = rapport_cotes(26.0, 273.0, 44.0, 1046.0, z);
        proche(rc.valeur.unwrap(), 2.397, 5e-3);
        bornes(rc.intervalle.unwrap(), (1.45, 3.97), (5e-3, 5e-3));
    }

    /// Table de Garwood (1936) : 5 % puis 1 % de chaque côté.
    #[test]
    fn table_de_garwood() {
        for (x, bas, haut, tb, th) in [
            (0.0, 0.0, 3.00, 0.0, 5e-3),
            (1.0, 0.0513, 4.74, 5e-5, 5e-3),
            (2.0, 0.355, 6.30, 5e-4, 5e-3),
            (5.0, 1.97, 10.51, 5e-3, 5e-3),
            (10.0, 5.43, 16.96, 5e-3, 5e-3),
            (20.0, 13.255, 29.062, 5e-4, 5e-4),
            (50.0, 38.965, 63.287, 5e-4, 5e-4),
        ] {
            bornes(garwood(x, 0.90), (bas, haut), (tb, th));
        }
        bornes(garwood(10.0, 0.98), (4.13, 20.14), (5e-3, 5e-3));
        bornes(garwood(20.0, 0.98), (11.082, 33.103), (5e-4, 5e-4));
        bornes(garwood(50.0, 0.98), (35.032, 69.067), (5e-4, 5e-4));
    }

    /// Grands nombres de cas : développement de Cornish-Fisher de la loi
    /// gamma, m ≈ a + z·√a + (z² − 1)/3.
    #[test]
    fn garwood_grands_nombres() {
        let z = z(0.95);
        for x in [1e4, 1e6, 1e8] {
            let attendu = |a: f64, z: f64| a + z * a.sqrt() + (z * z - 1.0) / 3.0;
            let (bas, haut) = garwood(x, 0.95);
            proche(bas, attendu(x, -z), 0.01);
            proche(haut, attendu(x + 1.0, z), 0.01);
        }
    }

    /// Exemple du paquet R epiR (`epi.tests`, d'après Scott et al.) : 3.75 de
    /// 3.32 à 4.24 ; le négatif est recalculé à part, à partir de la formule de
    /// Simel écrite avec la sensibilité et la spécificité.
    #[test]
    fn exemple_publie_de_vraisemblance() {
        let z = z(0.95);
        let (positif, negatif) = rapports_vraisemblance(670.0, 74.0, 202.0, 640.0, z);
        proche(positif.valeur.unwrap(), 3.75, 5e-3);
        bornes(positif.intervalle.unwrap(), (3.32, 4.24), (5e-3, 5e-3));
        let (se, sp) = (670.0 / 744.0, 640.0 / 842.0);
        let v: f64 = (1.0 - se) / sp;
        let e = z * (se / (744.0 * (1.0 - se)) + (1.0 - sp) / (842.0 * sp)).sqrt();
        proche(negatif.valeur.unwrap(), v, 1e-14);
        bornes(negatif.intervalle.unwrap(), ((v.ln() - e).exp(), (v.ln() + e).exp()), (1e-14, 1e-14));
    }

    #[test]
    fn vraisemblance_cases_a_zero() {
        let cas = |vp: f64, faux_n: f64, fp: f64, vn: f64| {
            let (p, n) = rapports_vraisemblance(vp, faux_n, fp, vn, z(0.95));
            [p, n].map(|m| (m.valeur, m.intervalle.is_some(), m.raison.unwrap_or_default()))
        };
        let [p, n] = cas(40.0, 10.0, 0.0, 50.0);
        assert_eq!(p, (None, false, "rapport de vraisemblance positif indéfini : aucun faux positif (division par zéro)".into()));
        assert_eq!((n.0, n.1), (Some(0.2), true));
        let [p, n] = cas(50.0, 0.0, 50.0, 0.0);
        assert_eq!(p, (Some(1.0), false, "intervalle du rapport de vraisemblance positif indéfini : tous les résultats sont positifs (erreur-type nulle)".into()));
        assert_eq!(n, (None, false, "rapport de vraisemblance négatif indéfini : aucun vrai négatif (division par zéro)".into()));
        let [p, n] = cas(0.0, 50.0, 10.0, 40.0);
        assert_eq!(p, (Some(0.0), false, "intervalle du rapport de vraisemblance positif indéfini : aucun vrai positif (logarithme de zéro)".into()));
        assert_eq!((n.0, n.1), (Some(1.25), true));
    }

    /// Une case à zéro : rien n'est inventé, la raison est donnée.
    #[test]
    fn cases_a_zero() {
        let z = z(0.95);
        let raison = |m: Mesure| (m.valeur, m.intervalle, m.raison.unwrap_or_default());
        let (v, i, r) = raison(risque_relatif(5.0, 50.0, 0.0, 50.0, z));
        assert!(v.is_none() && i.is_none() && r.contains("risque relatif indéfini : aucun cas chez les non exposés"), "{r}");
        let (v, i, r) = raison(risque_relatif(0.0, 50.0, 5.0, 50.0, z));
        assert!(v == Some(0.0) && i.is_none() && r.contains("intervalle du risque relatif indéfini : aucun cas chez les exposés"), "{r}");
        let (v, i, r) = raison(risque_relatif(50.0, 50.0, 40.0, 40.0, z));
        assert!(v == Some(1.0) && i.is_none() && r.contains("erreur-type nulle"), "{r}");
        let (v, _, r) = raison(risque_relatif(0.0, 50.0, 0.0, 50.0, z));
        assert!(v.is_none() && !r.is_empty(), "{r}");
        let (v, i, r) = raison(rapport_cotes(5.0, 50.0, 0.0, 50.0, z));
        assert!(v.is_none() && i.is_none() && r.contains("aucun cas chez les non exposés"), "{r}");
        let (v, i, r) = raison(rapport_cotes(50.0, 50.0, 5.0, 50.0, z));
        assert!(v.is_none() && i.is_none() && r.contains("tous les exposés sont des cas"), "{r}");
        let (v, i, r) = raison(rapport_cotes(0.0, 50.0, 5.0, 50.0, z));
        assert!(v == Some(0.0) && i.is_none() && r.contains("aucun cas chez les exposés"), "{r}");
        let (v, i, r) = raison(rapport_cotes(5.0, 50.0, 50.0, 50.0, z));
        assert!(v == Some(0.0) && i.is_none() && r.contains("tous les non exposés sont des cas"), "{r}");
        // La différence de risques, elle, existe toujours et reste dans [−1, 1].
        for (a, c) in [(0.0, 0.0), (0.0, 50.0), (50.0, 0.0), (50.0, 50.0), (5.0, 0.0)] {
            let (l, u) = newcombe(a, 50.0, c, 50.0, z);
            assert!(-1.0 <= l && l < u && u <= 1.0, "{a} {c} : {l} {u}");
        }
    }
}
