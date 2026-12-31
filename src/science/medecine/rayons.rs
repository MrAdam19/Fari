//! Médecine, imagerie : atténuation des rayons X d'une seule énergie, unités
//! de Hounsfield. Un faisceau étroit traverse des couches ; aucune dose, aucun
//! conseil de protection. Voir `IMAGERIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{en_grandeur, err, normaliser};
use crate::value::Value;

const ENERGIE: Attendue = Attendue { nom: "l'énergie des photons", exemple: "60 keV", unite: "keV", min: 10.0, max: 1000.0, voisines: &["keV", "MeV"] };
const EPAISSEUR: Attendue = Attendue { nom: "l'épaisseur", exemple: "5 cm", unite: "cm", min: 0.0, max: 100_000.0, voisines: &["cm", "mm"] };
const MASSE_VOLUMIQUE: Attendue = Attendue { nom: "la masse volumique", exemple: "1.05 g/cm³", unite: "g/cm³", min: 1e-5, max: 25.0, voisines: &["g/cm³", "kg/m³"] };
const PAR_LONGUEUR: Attendue = Attendue { nom: "le coefficient d'atténuation", exemple: "0.2 cm⁻¹", unite: "cm⁻¹", min: 0.0, max: 1e4, voisines: &["cm⁻¹", "mm⁻¹", "m⁻¹"] };
const PAR_MASSE: Attendue = Attendue { nom: "le coefficient d'atténuation", exemple: "0.2 cm²/g", unite: "cm²/g", min: 0.0, max: 1e3, voisines: &["cm²/g", "m²/kg"] };

/// Coefficients d'atténuation massiques totaux (cm²/g), diffusion cohérente
/// comprise : NIST, NISTIR 5632, tableaux 3 (aluminium) et 4 (ICRU-44) ;
/// masses volumiques (g/cm³) : tableaux 1 et 2. Aucun seuil d'absorption dans
/// ces matières au-dessus de 8 keV.
struct Matiere {
    nom: &'static str,
    masse_volumique: f64,
    massiques: [f64; 20],
}

/// En keV. Une valeur au-delà de chaque bout du domaine accepté (10 keV à
/// 1 MeV) tient la courbe aux extrémités.
const ENERGIES: [f64; 20] = [8.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 150.0, 200.0, 300.0, 400.0, 500.0, 600.0, 800.0, 1000.0, 1250.0, 1500.0];

#[rustfmt::skip]
static MATIERES: [Matiere; 10] = [
    Matiere { nom: "eau", masse_volumique: 1.0, massiques: [10.37, 5.329, 1.673, 0.8096, 0.3756, 0.2683, 0.2269, 0.2059, 0.1837, 0.1707, 0.1505, 0.137, 0.1186, 0.1061, 0.09687, 0.08956, 0.07865, 0.07072, 0.06323, 0.05754] },
    Matiere { nom: "air", masse_volumique: 0.001205, massiques: [9.921, 5.12, 1.614, 0.7779, 0.3538, 0.2485, 0.208, 0.1875, 0.1662, 0.1541, 0.1356, 0.1233, 0.1067, 0.09549, 0.08712, 0.08055, 0.07074, 0.06358, 0.05687, 0.05175] },
    Matiere { nom: "tissu_mou", masse_volumique: 1.06, massiques: [10.42, 5.379, 1.699, 0.823, 0.379, 0.2688, 0.2264, 0.2048, 0.1823, 0.1693, 0.1492, 0.1358, 0.1175, 0.1052, 0.09598, 0.08873, 0.07793, 0.07006, 0.06265, 0.05701] },
    Matiere { nom: "graisse", masse_volumique: 0.95, massiques: [6.3, 3.268, 1.083, 0.5677, 0.3063, 0.2396, 0.2123, 0.1974, 0.18, 0.1688, 0.15, 0.1368, 0.1187, 0.1062, 0.09696, 0.08965, 0.07873, 0.07078, 0.0633, 0.0576] },
    Matiere { nom: "muscle", masse_volumique: 1.05, massiques: [10.37, 5.356, 1.693, 0.8205, 0.3783, 0.2685, 0.2262, 0.2048, 0.1823, 0.1693, 0.1492, 0.1358, 0.1176, 0.1052, 0.09598, 0.08874, 0.07793, 0.07007, 0.06265, 0.05701] },
    Matiere { nom: "sang", masse_volumique: 1.06, massiques: [10.68, 5.519, 1.744, 0.8428, 0.3852, 0.2715, 0.2278, 0.2057, 0.1827, 0.1695, 0.1492, 0.1358, 0.1176, 0.1052, 0.09598, 0.08874, 0.07793, 0.07007, 0.06265, 0.05701] },
    Matiere { nom: "cerveau", masse_volumique: 1.04, massiques: [10.47, 5.41, 1.71, 0.8281, 0.3811, 0.2702, 0.2275, 0.2058, 0.1831, 0.1701, 0.1498, 0.1364, 0.1181, 0.1056, 0.0964, 0.08913, 0.07827, 0.07037, 0.06293, 0.05726] },
    Matiere { nom: "poumon", masse_volumique: 1.05, massiques: [10.58, 5.459, 1.721, 0.8316, 0.3815, 0.2699, 0.227, 0.2053, 0.1826, 0.1695, 0.1493, 0.1359, 0.1177, 0.1053, 0.09607, 0.08882, 0.078, 0.07013, 0.06271, 0.05706] },
    Matiere { nom: "os", masse_volumique: 1.92, massiques: [53.23, 28.51, 9.032, 4.001, 1.331, 0.6655, 0.4242, 0.3148, 0.2229, 0.1855, 0.148, 0.1309, 0.1113, 0.09908, 0.09022, 0.08332, 0.07308, 0.06566, 0.05871, 0.05346] },
    Matiere { nom: "aluminium", masse_volumique: 2.699, massiques: [50.33, 26.23, 7.955, 3.441, 1.128, 0.5685, 0.3681, 0.2778, 0.2018, 0.1704, 0.1378, 0.1223, 0.1042, 0.09276, 0.08445, 0.07802, 0.06841, 0.06146, 0.05496, 0.05006] },
];

/// Valeur et pente, en `x`, de la spline cubique naturelle qui passe par les
/// points (`xs`, `ys`).
fn spline(xs: &[f64; 20], ys: &[f64; 20], x: f64) -> (f64, f64) {
    const N: usize = 20;
    let h = |i: usize| xs[i + 1] - xs[i];
    let pente = |i: usize| (ys[i + 1] - ys[i]) / h(i);
    // Dérivées secondes : système tridiagonal, nul aux deux bouts.
    let (mut diag, mut second) = ([1.0; N], [0.0; N]);
    for i in 1..N - 1 {
        let w = if i == 1 { 0.0 } else { h(i - 1) / diag[i - 1] };
        diag[i] = 2.0 * (h(i - 1) + h(i)) - w * h(i - 1);
        second[i] = 6.0 * (pente(i) - pente(i - 1)) - w * second[i - 1];
    }
    for i in (1..N - 1).rev() {
        second[i] = (second[i] - h(i) * second[i + 1]) / diag[i];
    }
    let i = xs.partition_point(|&t| t < x).clamp(1, N - 1) - 1;
    let (t, reste) = (x - xs[i], xs[i + 1] - x);
    let (a, b) = (ys[i] / h(i) - second[i] * h(i) / 6.0, ys[i + 1] / h(i) - second[i + 1] * h(i) / 6.0);
    let valeur = (second[i] * reste.powi(3) + second[i + 1] * t.powi(3)) / (6.0 * h(i)) + a * reste + b * t;
    let derivee = (second[i + 1] * t * t - second[i] * reste * reste) / (2.0 * h(i)) - a + b;
    (valeur, derivee)
}

impl Matiere {
    fn lire(nom: &str) -> Option<&'static Matiere> {
        MATIERES.iter().find(|m| m.nom == nom)
    }

    /// µ/ρ à cette énergie, en cm²/g. Autour de la valeur, il suit une
    /// puissance de l'énergie : la pente y porte l'incertitude.
    fn massique(&self, energie: &Grandeur) -> FariResult<Grandeur> {
        let e = en(energie, "keV")?;
        let (ln, pente) = spline(&ENERGIES.map(f64::ln), &self.massiques.map(f64::ln), e.v.ln());
        let relatif = r(grandeur::puissance(&r(grandeur::sans_unite(&sur(&e, &Grandeur::new(e.v, u("keV")))?))?, pente))?;
        fois(&Grandeur::new(ln.exp(), u("cm²/g")), &relatif)
    }

    /// µ = ρ · (µ/ρ), en cm⁻¹.
    fn coefficient(&self, energie: &Grandeur, masse_volumique: Option<Grandeur>) -> FariResult<Grandeur> {
        let rho = masse_volumique.unwrap_or_else(|| Grandeur::new(self.masse_volumique, u("g/cm³")));
        en(&fois(&rho, &self.massique(energie)?)?, "cm⁻¹")
    }
}

fn inconnue(quoi: &str, nom: &str, aide: &str) -> crate::error::FariError {
    let noms = || MATIERES.iter().map(|m| m.nom);
    let e = err(format!("{quoi} : « {nom} » : matière inconnue — {} ; {aide}", noms().collect::<Vec<_>>().join(", ")));
    match crate::error::suggest(&normaliser(nom), noms()) {
        Some(p) => e.with_hint(p),
        None => e,
    }
}

/// Coefficient écrit : par longueur (cm⁻¹), ou par masse (cm²/g) avec la
/// masse volumique ; rendu en cm⁻¹.
fn coefficient_ecrit(v: &Value, masse_volumique: Option<Grandeur>, quoi: &str) -> FariResult<Grandeur> {
    if en_grandeur(v).is_some_and(|g| g.dim() == u("cm²/g").dim()) {
        let massique = PAR_MASSE.lire(Some(v), quoi)?;
        let Some(rho) = masse_volumique else {
            return Err(err(format!("{quoi} : « masse_volumique » manque : le coefficient {} est donné par masse", montrer(v))));
        };
        return en(&fois(&rho, &massique)?, "cm⁻¹");
    }
    let mu = PAR_LONGUEUR.lire(Some(v), quoi)?;
    if masse_volumique.is_some() {
        return Err(err(format!("{quoi} : « masse_volumique » ne sert à rien ici : le coefficient {} est déjà donné par longueur", montrer(v))));
    }
    en(&mu, "cm⁻¹")
}

const USAGE_ATTENUATION: &str = "attenuation_rayons_x(60 keV, {\"muscle\": 5 cm, \"os\": 1 cm})";
const MASSE: &[&str] = &["masse_volumique", "densite"];

/// Loi de Beer et Lambert : I/I₀ = exp(−Σ µᵢ·xᵢ), photons d'une seule
/// énergie, faisceau étroit.
pub(super) fn attenuation_rayons_x(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "attenuation_rayons_x";
    au_plus(a, 2, USAGE_ATTENUATION)?;
    let energie = ENERGIE.lire(a.first(), quoi)?;
    let Some(Value::Dict(d)) = a.get(1) else {
        return Err(err(format!("{quoi} : couches attendues (matière et épaisseur), reçu {} — {USAGE_ATTENUATION}", a.get(1).map_or("rien".into(), montrer))));
    };
    let donnees: Vec<(String, Value)> = d.0.verrou().iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    if donnees.is_empty() {
        return Err(err(format!("{quoi} : aucune couche — {USAGE_ATTENUATION}")));
    }
    let (mut total, mut couches, mut vues) = (Grandeur::nombre(0.0), Vec::new(), Vec::new());
    for (nom, v) in &donnees {
        let cle = normaliser(nom);
        if vues.contains(&cle) {
            return Err(err(format!("{quoi} : « {cle} » donné deux fois")));
        }
        let ici = format!("{quoi} : « {nom} »");
        let (epaisseur, rho, ecrit) = match v {
            Value::Dict(_) => {
                let mut o = champs(Some(v), &ici, "{\"epaisseur\": 5 cm, \"masse_volumique\": 1.05 g/cm³}", &[&["epaisseur"], MASSE, &["coefficient"]])?;
                let Some(x) = donnee(&mut o[0]) else {
                    return Err(err(format!("{ici} : « epaisseur » manque")));
                };
                (x, donnee(&mut o[1]).map(|v| MASSE_VOLUMIQUE.lire(Some(&v), &ici)).transpose()?, donnee(&mut o[2]))
            }
            _ => (v.clone(), None, None),
        };
        let mu = match (ecrit, Matiere::lire(&cle)) {
            (Some(c), _) => coefficient_ecrit(&c, rho, &ici)?,
            (None, Some(m)) => m.coefficient(&energie, rho)?,
            (None, None) => return Err(inconnue(quoi, nom, "pour une autre, donner son coefficient : {\"epaisseur\": 3 cm, \"coefficient\": 0.2 cm⁻¹}")),
        };
        let epaisseur = EPAISSEUR.lire(Some(&epaisseur), &ici)?;
        let x = r(grandeur::sans_unite(&fois(&mu, &en(&epaisseur, "cm")?)?))?;
        // ln 2 / µ ; une matière transparente n'a pas de demi-atténuation.
        let demi = if mu.v == 0.0 { Value::Null } else { chiffres(sur(&Grandeur::nombre(std::f64::consts::LN_2), &mu).and_then(|g| en(&g, "cm"))?, 4) };
        couches.push(dict(vec![
            ("matiere", Value::Str(nom.clone())),
            ("epaisseur", resultat(epaisseur)),
            ("coefficient", chiffres(mu, 4)),
            ("demi_attenuation", demi),
            ("transmission", pourcent(&transmise(&x)?)?),
        ]));
        total = plus(&total, &x)?;
        vues.push(cle);
    }
    Ok(dict(vec![("transmission", pourcent(&transmise(&total)?)?), ("attenuation", nombre(total)), ("couches", liste(couches))]))
}

/// Part transmise : exp(−µx).
fn transmise(x: &Grandeur) -> FariResult<Grandeur> {
    image(x, |x| (-x).exp(), |x| -(-x).exp())
}

const USAGE_HOUNSFIELD: &str = "unites_hounsfield(70 keV, \"os\") ou unites_hounsfield(70 keV, 0.25 cm⁻¹)";

/// 1000 · (µ − µ eau) / µ eau, à cette énergie.
pub(super) fn unites_hounsfield(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "unites_hounsfield";
    au_plus(a, 3, USAGE_HOUNSFIELD)?;
    let energie = ENERGIE.lire(a.first(), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_HOUNSFIELD, &[MASSE])?;
    let rho = donnee(&mut o[0]).map(|v| MASSE_VOLUMIQUE.lire(Some(&v), quoi)).transpose()?;
    let mu = match a.get(1) {
        None => return Err(err(format!("{quoi} : matière ou coefficient attendu, reçu rien — {USAGE_HOUNSFIELD}"))),
        Some(Value::Str(nom)) => match Matiere::lire(&normaliser(nom)) {
            Some(m) => m.coefficient(&energie, rho)?,
            None => return Err(inconnue(quoi, nom, "pour une autre, donner son coefficient (0.25 cm⁻¹)")),
        },
        Some(v) => coefficient_ecrit(v, rho, quoi)?,
    };
    let eau = MATIERES[0].coefficient(&energie, None)?;
    let relatif = r(grandeur::sans_unite(&sur(&moins(&mu, &eau)?, &eau)?))?;
    Ok(chiffres(fois(&relatif, &Grandeur::nombre(1000.0))?, 4))
}
