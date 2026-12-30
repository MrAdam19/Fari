//! Médecine, cellule et énergie : influx nerveux de Hodgkin et Huxley,
//! constante d'espace, quotient respiratoire, dépense d'énergie. Voir
//! `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, Grandeur};
use crate::science::unite::Unite;
use crate::science::{en_grandeur, err};
use crate::value::Value;

// ─── Influx nerveux ──────────────────────────────────────────────────────

const DEPOLARISATION: Attendue = Attendue { nom: "la dépolarisation", exemple: "15 mV", unite: "mV", min: -100.0, max: 100.0, voisines: &["mV", "µV"] };
const COURANT: Attendue = Attendue { nom: "le courant", exemple: "10 µA/cm²", unite: "µA/cm²", min: -1000.0, max: 1000.0, voisines: &["µA/cm²", "nA/cm²"] };
const DUREE: Attendue = Attendue { nom: "la durée", exemple: "20 ms", unite: "ms", min: 0.1, max: 1000.0, voisines: &["ms", "µs"] };
const INSTANT: Attendue = Attendue { nom: "le début du courant", exemple: "5 ms", min: 0.0, ..DUREE };
const FROID: Attendue = Attendue { nom: "la température", exemple: "6.3 °C", unite: "°C", min: 0.0, max: 40.0, voisines: &["°C", "K"] };
const SODIUM: Attendue = Attendue { nom: "la conductance au sodium", exemple: "120 mS/cm²", unite: "mS/cm²", min: 0.0, max: 1000.0, voisines: &["mS/cm²", "µS/cm²", "S/m²"] };
const POTASSIUM: Attendue = Attendue { nom: "la conductance au potassium", exemple: "36 mS/cm²", ..SODIUM };
const FUITE: Attendue = Attendue { nom: "la conductance de fuite", exemple: "0.3 mS/cm²", ..SODIUM };

/// Potentiel de repos. L'article compte les potentiels à partir du repos ;
/// -65 mV est la valeur retenue depuis.
const REPOS: f64 = -65.0;

/// L'axone géant de calmar, en mV à partir du repos, ms, µA/cm² et mS/cm².
struct Axone {
    sodium: f64,
    potassium: f64,
    fuite: f64,
    /// Accélération des canaux : 3 par 10 °C, à partir de 6.3 °C.
    vitesse: f64,
}

/// État : potentiel, m, h, n.
type Etat = [f64; 4];

/// x / (eˣ − 1), qui vaut 1 en 0.
fn expo(x: f64) -> f64 {
    if x.abs() < 1e-7 { 1.0 - x / 2.0 } else { x / x.exp_m1() }
}

/// Ouverture et fermeture (α, β) des portes m, h et n : équations 20, 21,
/// 23, 24, 12 et 13 de l'article, au signe du potentiel près.
fn taux(v: f64) -> [(f64, f64); 3] {
    [
        (expo((25.0 - v) / 10.0), 4.0 * (-v / 18.0).exp()),
        (0.07 * (-v / 20.0).exp(), 1.0 / (((30.0 - v) / 10.0).exp() + 1.0)),
        (0.1 * expo((10.0 - v) / 10.0), 0.125 * (-v / 80.0).exp()),
    ]
}

impl Axone {
    /// Courant à travers les canaux, avec les potentiels de la table 3.
    fn ionique(&self, [v, m, h, n]: Etat) -> f64 {
        self.sodium * m.powi(3) * h * (v - 115.0) + self.potassium * n.powi(4) * (v + 12.0) + self.fuite * (v - 10.613)
    }

    /// Équation 26, avec 1 µF/cm².
    fn pente(&self, y: Etat, courant: f64) -> Etat {
        let [v, m, h, n] = y;
        let [tm, th, tn] = taux(v).map(|(a, b)| (self.vitesse * a, self.vitesse * b));
        let porte = |(a, b): (f64, f64), x: f64| a * (1.0 - x) - b * x;
        [courant - self.ionique(y), porte(tm, m), porte(th, h), porte(tn, n)]
    }

    /// Un pas de Runge-Kutta d'ordre 4.
    fn pas(&self, y: Etat, dt: f64, courant: f64) -> Etat {
        let avance = |k: Etat, d: f64| std::array::from_fn(|i| y[i] + d * k[i]);
        let k1 = self.pente(y, courant);
        let k2 = self.pente(avance(k1, dt / 2.0), courant);
        let k3 = self.pente(avance(k2, dt / 2.0), courant);
        let k4 = self.pente(avance(k3, dt), courant);
        std::array::from_fn(|i| y[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
    }
}

/// Plus haut point entre deux pas, s'il y en a un : la courbe du troisième
/// degré qui a ces deux valeurs et ces deux pentes (par pas). Rend l'endroit,
/// de 0 à 1, et la valeur.
fn plus_haut(v0: f64, v1: f64, p0: f64, p1: f64) -> Option<(f64, f64)> {
    if p0 <= 0.0 || p1 >= 0.0 {
        return None;
    }
    let ecart = 6.0 * (v0 - v1);
    let (a, b) = (ecart + 3.0 * (p0 + p1), -ecart - 4.0 * p0 - 2.0 * p1);
    let s = 2.0 * p0 / ((b * b - 4.0 * a * p0).sqrt() - b);
    Some((s, v0 + s * (p0 + s * (b / 2.0 + s * a / 3.0))))
}

/// Un influx : le potentiel monte encore au-delà de 50 mV au-dessus du repos ;
/// il doit repasser sous 20 mV avant le suivant.
const HAUT: f64 = 50.0;
const BAS: f64 = 20.0;

const USAGE_INFLUX: &str = "influx_nerveux({\"depolarisation\": 15 mV}) ou influx_nerveux({\"courant\": 10 µA/cm², \"debut\": 0 ms, \"duree_courant\": 20 ms, \"duree\": 20 ms, \"temperature\": 6.3 °C, \"points\": 400})";

pub(super) fn influx_nerveux(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "influx_nerveux";
    au_plus(a, 1, USAGE_INFLUX)?;
    let mut o = options(a.first(), quoi, USAGE_INFLUX, &[&["depolarisation"], &["courant"], &["debut"], &["duree_courant"], &["duree"], &["temperature"], &["points"], &["conductance_sodium"], &["conductance_potassium"], &["conductance_fuite"]])?;
    let present = |v: &Option<Value>| v.as_ref().is_some_and(|v| !matches!(v, Value::Null));
    if !present(&o[0]) && !present(&o[1]) {
        return Err(err(format!("{quoi} : « depolarisation » ou « courant » attendu — {USAGE_INFLUX}")));
    }
    let mut lire = |i: usize, attendue: &Attendue, defaut: f64| -> FariResult<f64> { Ok(en(&ou_defaut(&mut o[i], attendue, defaut, quoi)?, attendue.unite)?.v) };
    let depart = lire(0, &DEPOLARISATION, 0.0)?;
    let courant = lire(1, &COURANT, 0.0)?;
    let debut = lire(2, &INSTANT, 0.0)?;
    let duree = lire(4, &DUREE, 20.0)?;
    let fin = debut + lire(3, &Attendue { nom: "la durée du courant", ..DUREE }, duree)?;
    let temperature = lire(5, &FROID, 6.3)?;
    let axone = Axone { sodium: lire(7, &SODIUM, 120.0)?, potassium: lire(8, &POTASSIUM, 36.0)?, fuite: lire(9, &FUITE, 0.3)?, vitesse: 3f64.powf((temperature - 6.3) / 10.0) };
    let points = match donnee(&mut o[6]) {
        None => 400,
        Some(Value::Int(n)) if (10..=20_000).contains(&n) => n,
        Some(v) => return Err(err(format!("{quoi} : « points » : nombre entier de 10 à 20 000 attendu, reçu {}", montrer(&v)))),
    };

    // Au départ, les portes sont à l'équilibre du repos.
    let [m, h, n] = taux(0.0).map(|(a, b)| a / (a + b));
    let mut y: Etat = [depart, m, h, n];
    let pas_max = 0.005 / axone.vitesse.max(1.0);
    let (mut influx, mut arme) = (0, true);
    let mut sommet = (0.0, depart);
    let mut courbe = vec![(0.0, y)];
    let instant = |k: i64| duree * k as f64 / points as f64;
    for k in 0..points {
        // Le courant change d'un coup : aucun pas ne traverse ce moment.
        let mut bords = vec![instant(k)];
        bords.extend([debut, fin].into_iter().filter(|t| *t > instant(k) && *t < instant(k + 1)));
        bords.push(instant(k + 1));
        for t in bords.windows(2) {
            let i = if t[0] >= debut && t[0] < fin { courant } else { 0.0 };
            let pas = ((t[1] - t[0]) / pas_max).ceil().max(1.0);
            let dt = (t[1] - t[0]) / pas;
            for j in 1..=pas as u64 {
                let avant = y;
                y = axone.pas(y, dt, i);
                let pente = |y: Etat| dt * (i - axone.ionique(y));
                let (ou, haut) = plus_haut(avant[0], y[0], pente(avant), pente(y)).unwrap_or((1.0, y[0]));
                if haut > sommet.1 {
                    sommet = (t[0] + dt * ((j - 1) as f64 + ou), haut);
                }
                if arme && y[0] > HAUT && y[0] > avant[0] {
                    influx += 1;
                    arme = false;
                } else if y[0] < BAS {
                    arme = true;
                }
            }
        }
        courbe.push((instant(k + 1), y));
    }
    if !y.iter().all(|x| x.is_finite()) {
        return Err(err(format!("{quoi} : le calcul diverge avec ces valeurs")));
    }
    let suite = |f: &dyn Fn(&(f64, Etat)) -> Value| liste(courbe.iter().map(f).collect());
    let (ms, mv) = (u("ms"), u("mV"));
    let en_unite = |x: f64, unite: &Unite| resultat(Grandeur::new(x, unite.clone()));
    let nombre = |x: f64| Value::Float(arrondi_sig(x, 10));
    Ok(dict(vec![
        ("temps", suite(&|p| en_unite(p.0, &ms))),
        ("potentiel", suite(&|p| en_unite(REPOS + p.1[0], &mv))),
        ("m", suite(&|p| nombre(p.1[1]))),
        ("h", suite(&|p| nombre(p.1[2]))),
        ("n", suite(&|p| nombre(p.1[3]))),
        ("influx", Value::Int(influx)),
        ("sommet", en_unite(REPOS + sommet.1, &mv)),
        ("instant_sommet", en_unite(sommet.0, &ms)),
    ]))
}

// ─── Constante d'espace ──────────────────────────────────────────────────

const DIAMETRE: Attendue = Attendue { nom: "le diamètre de la fibre", exemple: "2 µm", unite: "µm", min: 0.01, max: 5000.0, voisines: &["µm", "mm", "nm"] };
const MEMBRANE: Attendue = Attendue { nom: "la résistance de la membrane", exemple: "30 kΩ·cm²", unite: "Ω·cm²", min: 1.0, max: 1e7, voisines: &["kΩ·cm²", "Ω·cm²", "Ω·m²"] };
const INTERIEUR: Attendue = Attendue { nom: "la résistivité de l'intérieur", exemple: "100 Ω·cm", unite: "Ω·cm", min: 0.1, max: 1e5, voisines: &["Ω·cm", "Ω·m"] };

/// λ = √(d·Rm / (4·Ri)), en mm.
pub(super) fn constante_espace(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "constante_espace";
    au_plus(a, 3, "constante_espace(2 µm, 30 kΩ·cm², 100 Ω·cm)")?;
    let d = DIAMETRE.lire(a.first(), quoi)?;
    let rm = MEMBRANE.lire(a.get(1), quoi)?;
    let ri = INTERIEUR.lire(a.get(2), quoi)?;
    let carre = nombre_en(&sur(&fois(&d, &rm)?, &fois(&Grandeur::nombre(4.0), &ri)?)?, "mm²")?;
    let lambda = image(&carre, f64::sqrt, |x| 0.5 / x.sqrt())?;
    Ok(resultat(Grandeur { unite: u("mm"), ..lambda }))
}

// ─── Énergie ─────────────────────────────────────────────────────────────

const O2: Attendue = Attendue { nom: "l'oxygène consommé", exemple: "250 mL/min ou 360 L/j", unite: "mL/min", min: 0.0, max: 10_000.0, voisines: &["mL/min", "L/j", "L/min"] };
const CO2: Attendue = Attendue { nom: "le CO₂ produit", exemple: "200 mL/min ou 288 L/j", ..O2 };
const AZOTE: Attendue = Attendue { nom: "l'azote de l'urine", exemple: "12 g/j", unite: "g/j", min: 0.0, max: 100.0, voisines: &["g/j", "mg/j"] };

/// CO₂ produit / O₂ consommé : deux débits, deux volumes ou deux quantités.
pub(super) fn quotient_respiratoire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "quotient_respiratoire";
    au_plus(a, 2, "quotient_respiratoire(250 mL/min, 200 mL/min) (O₂ puis CO₂)")?;
    let lire = |i: usize, attendue: &Attendue| -> FariResult<Grandeur> {
        let g = match a.get(i) {
            Some(Value::Science(_)) => a.get(i).and_then(en_grandeur),
            _ => None,
        };
        match g {
            Some(g) if ["mL", "mol", "mol/min"].iter().any(|t| g.dim() == u(t).dim()) => {
                if g.v < 0.0 {
                    return Err(err(format!("{quoi} : {} ne peut pas être négatif, reçu {}", attendue.nom, g.afficher())));
                }
                Ok(g)
            }
            _ => attendue.lire(a.get(i), quoi),
        }
    };
    let (o2, co2) = (lire(0, &O2)?, lire(1, &CO2)?);
    if o2.dim() != co2.dim() {
        return Err(err(format!("{quoi} : les deux valeurs doivent être de même nature (deux débits, deux volumes ou deux quantités), reçu {} et {}", o2.afficher(), co2.afficher())));
    }
    if o2.v == 0.0 {
        return Err(err(format!("{quoi} : résultat indéfini : aucun oxygène consommé, on ne peut pas diviser par zéro")));
    }
    Ok(resultat(r(grandeur::sans_unite(&sur(&co2, &o2)?))?))
}

const USAGE_ENERGIE: &str = "depense_energie(250 mL/min, 200 mL/min, {\"azote\": 12 g/j}) (O₂ puis CO₂)";

/// Weir (1949) : 3.941·VO₂ + 1.106·VCO₂ − 2.17·N, en kcal, L et g par jour.
pub(super) fn depense_energie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "depense_energie";
    au_plus(a, 3, USAGE_ENERGIE)?;
    let o2 = O2.lire(a.first(), quoi)?;
    let co2 = CO2.lire(a.get(1), quoi)?;
    let mut o = options(a.get(2), quoi, USAGE_ENERGIE, &[&["azote"]])?;
    let azote = ou_defaut(&mut o[0], &AZOTE, 0.0, quoi)?;
    let terme = |x: &Grandeur, unite: &str, k: f64| fois(&Grandeur::nombre(k), &nombre_en(x, unite)?);
    let somme = moins(&plus(&terme(&o2, "L/j", 3.941)?, &terme(&co2, "L/j", 1.106)?)?, &terme(&azote, "g/j", 2.17)?)?;
    if somme.v < 0.0 {
        return Err(err(format!("{quoi} : valeurs impossibles ensemble : {} d'azote pour {} d'oxygène", azote.afficher(), o2.afficher())));
    }
    Ok(resultat(Grandeur { unite: u("kcal/j"), ..somme }))
}
