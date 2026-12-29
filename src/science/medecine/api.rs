//! Fonctions Fari de la médecine : lecture stricte des données (unités,
//! effectifs, proportions), puis calcul. Des nombres, jamais un avis.

use super::calculs::{self, Mesure};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::constantes;
use crate::science::grandeur::{self, fmt_nombre, nature_ou_dim, Grandeur, R};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_toujours, g_v, normaliser, Api, Quand};
use crate::value::{FariDict, FariList, Value};

use Quand::Toujours;

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Physiologie
    (&["pression_moyenne", "pression_arterielle_moyenne", "pression_artérielle_moyenne"], pression_moyenne, Toujours),
    (&["debit_cardiaque", "débit_cardiaque"], debit_cardiaque, Toujours),
    (&["potentiel_membrane"], potentiel_membrane, Toujours),
    (&["imc", "indice_masse_corporelle"], imc, Toujours),
    // Épidémiologie
    (&["performance_test"], performance_test, Toujours),
    (&["valeurs_predictives", "valeurs_prédictives"], valeurs_predictives, Toujours),
    (&["prevalence", "prévalence"], prevalence, Toujours),
    (&["incidence"], incidence, Toujours),
    (&["comparer_risques"], comparer_risques, Toujours),
];

// ─── Résultats ───────────────────────────────────────────────────────────

fn r<T>(x: R<T>) -> FariResult<T> {
    x.map_err(err)
}

fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

fn dict(paires: Vec<(&str, Value)>) -> Value {
    Value::Dict(FariDict::nouveau(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList::nouvelle(v))
}

fn arrondi_sig(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let k = 10f64.powi(n - 1 - x.abs().log10().floor() as i32);
    (x * k).round() / k
}

/// Grandeur calculée, débarrassée du bruit d'arrondi (12 chiffres).
fn resultat(g: Grandeur) -> Value {
    g_v(Grandeur { v: arrondi_sig(g.v, 12), ..g })
}

/// Fraction en %, à quatre chiffres ; davantage près de 100 %, pour que
/// 99.998 % ne s'affiche pas « 100.0 % ».
fn pourcent(fraction: &Grandeur) -> FariResult<Value> {
    let mut g = r(fraction.convertir(&u("%")))?;
    let reste = 100.0 - g.v;
    let de_plus = if reste > 0.0 && reste < 1.0 { (-reste.log10()).ceil().clamp(1.0, 11.0) as u8 - 1 } else { 0 };
    g.chiffres = Some(4 + de_plus);
    Ok(g_toujours(g))
}

fn pourcent_de(fraction: f64) -> FariResult<Value> {
    pourcent(&Grandeur::nombre(fraction))
}

fn pourcents((bas, haut): (f64, f64)) -> FariResult<Value> {
    Ok(liste(vec![pourcent_de(bas)?, pourcent_de(haut)?]))
}

/// Rapport (risque relatif, rapport de cotes) à six chiffres.
fn rapport(x: f64) -> Value {
    Value::Float(arrondi_sig(x, 6))
}

// ─── Lecture des données ─────────────────────────────────────────────────

/// Refuse un argument en trop plutôt que de l'ignorer.
fn au_plus(a: &[Value], n: usize, usage: &str) -> FariResult<()> {
    match a.get(n) {
        Some(v) => Err(err(format!("argument en trop : {} — {usage}", montrer(v)))),
        None => Ok(()),
    }
}

/// Valeurs nommées d'un dictionnaire, dans l'ordre de `noms` : un nom
/// inconnu ou donné deux fois est une erreur, un nom absent vaut `None`.
fn champs(v: Option<&Value>, quoi: &str, usage: &str, noms: Noms) -> FariResult<Vec<Option<Value>>> {
    let Some(Value::Dict(d)) = v else {
        let recu = v.map_or("rien".to_string(), montrer);
        return Err(err(format!("{quoi} : données nommées attendues, reçu {recu} — {usage}")));
    };
    let mut lus: Vec<Option<Value>> = vec![None; noms.len()];
    for (cle, valeur) in d.0.verrou().iter() {
        let n = normaliser(cle);
        let Some(i) = noms.iter().position(|s| s.contains(&n.as_str())) else {
            let principaux: Vec<&str> = noms.iter().map(|s| s[0]).collect();
            let mut e = err(format!("{quoi} : « {cle} » inconnu — attendu : {}", principaux.join(", ")));
            if let Some(p) = crate::error::suggest(&n, principaux.iter().copied()) {
                e = e.with_hint(p);
            }
            return Err(e);
        };
        if lus[i].replace(valeur.clone()).is_some() {
            return Err(err(format!("{quoi} : « {} » donné deux fois", noms[i][0])));
        }
    }
    Ok(lus)
}

/// Comme `champs`, mais tout est obligatoire.
fn champs_requis(v: Option<&Value>, quoi: &str, usage: &str, noms: Noms) -> FariResult<Vec<Value>> {
    let lus = champs(v, quoi, usage, noms)?;
    lus.into_iter().zip(noms).map(|(x, n)| match x {
        Some(x) if !matches!(x, Value::Null) => Ok(x),
        _ => Err(err(format!("{quoi} : « {} » manque — {usage}", n[0]))),
    }).collect()
}

/// Plus grand effectif accepté : au-delà de l'humanité entière.
const EFFECTIF_MAX: f64 = 1e10;

/// Nombre de personnes ou de cas : entier, positif ou nul, sans unité.
fn effectif(v: &Value, quoi: &str, nom: &str) -> FariResult<f64> {
    let refuse = |pourquoi: &str| Err(err(format!("{quoi} : « {nom} » : {pourquoi}, reçu {}", montrer(v))));
    let x = match v {
        Value::Int(n) => *n as f64,
        Value::Float(x) => *x,
        Value::Grand(_) | Value::Fraction(_) => v.to_number().unwrap_or(f64::NAN),
        Value::Science(_) if en_grandeur(v).is_some() => return refuse("un effectif s'écrit sans unité ni incertitude"),
        _ => return refuse("effectif attendu (nombre entier)"),
    };
    if x < 0.0 {
        return refuse("un effectif ne peut pas être négatif");
    }
    if !x.is_finite() || x.fract() != 0.0 {
        return refuse("un effectif est un nombre entier");
    }
    if x > EFFECTIF_MAX {
        return refuse("effectif trop grand (plus de 10 milliards)");
    }
    Ok(x)
}

/// Probabilité : nombre de 0 à 1, ou pourcentage.
fn proportion(v: &Value, quoi: &str, nom: &str) -> FariResult<Grandeur> {
    let g = match v {
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    };
    let Some(g) = g else {
        return Err(err(format!("{quoi} : « {nom} » : proportion attendue (0.9 ou 90 %), reçu {}", montrer(v))));
    };
    if g.unite.a_des_angles() || !g.dim().est_nulle() {
        return Err(err(format!("{quoi} : « {nom} » : proportion attendue (0.9 ou 90 %), reçu {}", g.afficher())));
    }
    let p = r(grandeur::sans_unite(&g))?;
    if !(0.0..=1.0).contains(&p.v) {
        let aide = if g.unite.est_vide() && p.v > 1.0 && p.v <= 100.0 {
            format!(" — écrire {0} % ou {1}", fmt_nombre(p.v), fmt_nombre(p.v / 100.0))
        } else {
            String::new()
        };
        return Err(err(format!("{quoi} : « {nom} » : une proportion va de 0 à 1 (0 à 100 %), reçu {}{aide}", g.afficher())));
    }
    Ok(p)
}

/// Niveau de confiance des intervalles : `{"niveau": 0.9}`, 95 % sinon.
fn niveau(v: Option<&Value>, quoi: &str) -> FariResult<f64> {
    let Some(v) = v else { return Ok(0.95) };
    let lu = champs(Some(v), quoi, "{\"niveau\": 0.95}", &[&["niveau", "confiance"]])?;
    let Some(x) = &lu[0] else { return Ok(0.95) };
    let p = proportion(x, quoi, "niveau")?;
    if !p.inc.is_empty() || p.v <= 0.0 || p.v >= 1.0 {
        return Err(err(format!("{quoi} : « niveau » : entre 0 et 1, bornes exclues (0.95 ou 95 %), reçu {}", montrer(x))));
    }
    Ok(p.v)
}

fn niveau_v(n: f64) -> Value {
    g_toujours(Grandeur::new(arrondi_sig(100.0 * n, 12), u("%")))
}

/// Grandeur attendue en argument, avec des bornes larges dont le seul but
/// est d'attraper une erreur d'unité.
struct Attendue {
    /// « la taille »
    nom: &'static str,
    /// « 1.75 m ou 175 cm »
    exemple: &'static str,
    /// Unité des bornes et du calcul.
    unite: &'static str,
    min: f64,
    max: f64,
    /// Unités à proposer quand la valeur sort des bornes.
    voisines: &'static [&'static str],
}

const SYSTOLIQUE: Attendue = Attendue { nom: "la pression systolique", exemple: "120 mmHg ou 16 kPa", unite: "mmHg", min: 5.0, max: 600.0, voisines: &["mmHg", "kPa"] };
const DIASTOLIQUE: Attendue = Attendue { nom: "la pression diastolique", exemple: "80 mmHg ou 10.7 kPa", unite: "mmHg", min: 0.0, max: 600.0, voisines: &["mmHg", "kPa"] };
const FREQUENCE: Attendue = Attendue { nom: "la fréquence cardiaque", exemple: "70 min⁻¹", unite: "min⁻¹", min: 1.0, max: 600.0, voisines: &["min⁻¹"] };
const VOLUME: Attendue = Attendue { nom: "le volume éjecté", exemple: "70 mL", unite: "mL", min: 0.1, max: 1000.0, voisines: &["mL"] };
const MASSE: Attendue = Attendue { nom: "la masse", exemple: "70 kg", unite: "kg", min: 0.1, max: 1000.0, voisines: &["kg", "g"] };
const TAILLE: Attendue = Attendue { nom: "la taille", exemple: "1.75 m ou 175 cm", unite: "m", min: 0.2, max: 3.0, voisines: &["cm", "m", "mm"] };
const TEMPERATURE: Attendue = Attendue { nom: "la température", exemple: "37 °C ou 310.15 K", unite: "°C", min: -5.0, max: 60.0, voisines: &["°C", "K"] };
const DEHORS: Attendue = Attendue { nom: "la concentration dehors", exemple: "5 mM", unite: "mM", min: 0.0, max: 10_000.0, voisines: &["mM"] };
const DEDANS: Attendue = Attendue { nom: "la concentration dedans", exemple: "140 mM", unite: "mM", min: 0.0, max: 10_000.0, voisines: &["mM"] };

impl Attendue {
    fn lire(&self, v: Option<&Value>, quoi: &str) -> FariResult<Grandeur> {
        let (nom, exemple) = (self.nom, self.exemple);
        let g = match v {
            Some(Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_)) => v.and_then(en_grandeur),
            _ => None,
        };
        let Some(g) = g else {
            return Err(err(format!("{quoi} : {nom} s'écrit avec son unité ({exemple}), reçu {}", v.map_or("rien".into(), montrer))));
        };
        if g.unite.est_vide() {
            return Err(err(format!("{quoi} : {nom} s'écrit avec son unité ({exemple}), reçu {} sans unité", g.afficher())));
        }
        let cible = u(self.unite);
        // Des tours ou des becquerels ont la dimension d'une fréquence, sans
        // compter des battements.
        let autre_sens = g.unite.a_des_angles() || g.unite.parts.iter().any(|(s, _)| matches!(unite::DEFS[s.def].sym, "Bq" | "Ci"));
        if g.dim() != cible.dim() || autre_sens {
            return Err(err(format!("{quoi} : {nom} attend une unité comme {exemple}, reçu {} ({})", g.afficher(), nature_ou_dim(&g.dim()))));
        }
        let c = r(g.convertir(&cible))?;
        // Tolérance : une borne convertie d'une autre unité reste acceptée
        // (mais rien de négatif quand la borne est 0).
        let marge = |borne: f64| 1e-9 * borne.abs();
        if !c.v.is_finite() || c.v < self.min - marge(self.min) || c.v > self.max + marge(self.max) {
            let voisine = self.voisines.iter().find_map(|t| {
                let autre = Grandeur::new(g.v, u(t));
                let x = autre.convertir(&cible).ok()?.v;
                (autre.unite != g.unite && x >= self.min && x <= self.max && x != 0.0).then(|| autre.afficher())
            });
            let aide = voisine.map_or("vérifier la valeur et son unité".to_string(), |t| format!("vérifier l'unité ({t} ?)"));
            let borne = |x: f64| Grandeur::new(x, cible.clone()).afficher();
            return Err(err(format!("{quoi} : {} hors des bornes acceptées pour {nom} ({} à {}) — {aide}", g.afficher(), borne(self.min), borne(self.max))));
        }
        Ok(g.brute())
    }
}

// ─── Physiologie ─────────────────────────────────────────────────────────

/// PAM ≈ PAD + (PAS − PAD)/3, dans l'unité de la systolique.
fn pression_moyenne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "pression_moyenne";
    au_plus(a, 2, "pression_moyenne(120 mmHg, 80 mmHg)")?;
    let s = SYSTOLIQUE.lire(a.first(), quoi)?;
    let d = DIASTOLIQUE.lire(a.get(1), quoi)?;
    if s.si() < d.si() {
        return Err(err(format!("{quoi} : la systolique ({}) est plus petite que la diastolique ({}) — la systolique s'écrit en premier", s.afficher(), d.afficher())));
    }
    let d = r(d.convertir(&s.unite))?;
    let ecart = r(grandeur::ajouter(&s, &d, -1.0))?;
    let tiers = r(grandeur::diviser(&ecart, &Grandeur::nombre(3.0)))?;
    Ok(resultat(r(grandeur::ajouter(&d, &tiers, 1.0))?))
}

/// Q = fréquence × volume éjecté, en L/min.
fn debit_cardiaque(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "debit_cardiaque";
    au_plus(a, 2, "debit_cardiaque(70 min⁻¹, 70 mL)")?;
    let f = r(FREQUENCE.lire(a.first(), quoi)?.convertir(&u("min⁻¹")))?;
    let v = r(VOLUME.lire(a.get(1), quoi)?.convertir(&u("L")))?;
    Ok(resultat(r(r(grandeur::multiplier(&f, &v))?.convertir(&u("L/min")))?))
}

/// Masse / taille², en kg/m².
fn imc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "imc";
    au_plus(a, 2, "imc(70 kg, 1.75 m)")?;
    let m = r(MASSE.lire(a.first(), quoi)?.convertir(&u("kg")))?;
    let t = r(TAILLE.lire(a.get(1), quoi)?.convertir(&u("m")))?;
    Ok(resultat(r(grandeur::diviser(&m, &r(grandeur::puissance(&t, 2.0))?))?))
}

/// Un ion du potentiel de membrane.
struct Ion {
    nom: &'static str,
    /// +1 ou −1.
    charge: i8,
    dehors: Grandeur,
    dedans: Grandeur,
    permeabilite: Option<Grandeur>,
}

const USAGE_IONS: &str = "potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM, \"permeabilite\": 1}, …})";

fn lire_ion(cle: &str, v: &Value) -> FariResult<Ion> {
    let quoi = "potentiel_membrane";
    let (nom, charge) = match normaliser(cle).trim_end_matches(['+', '⁺', '⁻']).trim_end_matches('_') {
        "k" | "potassium" => ("K⁺", 1),
        "na" | "sodium" => ("Na⁺", 1),
        "cl" | "chlorure" => ("Cl⁻", -1),
        _ => return Err(err(format!("{quoi} : ion « {cle} » non pris en charge — cette équation ne vaut ici que pour K⁺, Na⁺ et Cl⁻"))),
    };
    let ici = format!("{quoi} : {nom}");
    let mut c = champs(Some(v), &ici, USAGE_IONS, &[&["dehors", "exterieur"], &["dedans", "interieur"], &["permeabilite"]])?;
    let permeabilite = match c[2].take() {
        None | Some(Value::Null) => None,
        Some(p) => {
            let g = match &p {
                Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(&p),
                _ => None,
            };
            let g = g.filter(|g| g.dim().est_nulle() || g.dim() == u("m/s").dim()).ok_or_else(|| err(format!("{ici} : « permeabilite » : nombre relatif ou vitesse (cm/s) attendus, reçu {}", montrer(&p))))?;
            if !g.v.is_finite() || g.v < 0.0 {
                return Err(err(format!("{ici} : la perméabilité ne peut pas être négative, reçu {}", g.afficher())));
            }
            Some(if g.dim().est_nulle() { r(grandeur::sans_unite(&g))? } else { r(g.convertir(&u("m/s")))? })
        }
    };
    let mm = u("mM");
    Ok(Ion {
        nom,
        charge,
        dehors: r(DEHORS.lire(c[0].as_ref(), &ici)?.convertir(&mm))?,
        dedans: r(DEDANS.lire(c[1].as_ref(), &ici)?.convertir(&mm))?,
        permeabilite,
    })
}

/// Goldman-Hodgkin-Katz : V = (RT/F)·ln(Σ entrée / Σ sortie), en mV. Un
/// seul ion : la perméabilité se simplifie, c'est la formule de Nernst.
fn potentiel_membrane(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "potentiel_membrane";
    au_plus(a, 2, USAGE_IONS)?;
    let Some(Value::Dict(d)) = a.first() else {
        return Err(err(format!("{quoi} : dictionnaire d'ions attendu, reçu {} — {USAGE_IONS}", a.first().map_or("rien".into(), montrer))));
    };
    let mut ions: Vec<Ion> = Vec::new();
    for (cle, v) in d.0.verrou().iter() {
        let i = lire_ion(cle, v)?;
        if ions.iter().any(|x| x.nom == i.nom) {
            return Err(err(format!("{quoi} : {} donné deux fois", i.nom)));
        }
        ions.push(i);
    }
    if ions.is_empty() {
        return Err(err(format!("{quoi} : aucun ion — {USAGE_IONS}")));
    }
    let t = match a.get(1) {
        None => None,
        Some(o) => champs(Some(o), quoi, "{\"temperature\": 37 °C}", &[&["temperature"]])?.remove(0),
    };
    let t = match t {
        None | Some(Value::Null) => Grandeur::new(37.0, u("°C")),
        Some(v) => TEMPERATURE.lire(Some(&v), quoi)?,
    };
    let seul = ions.len() == 1;
    let mut haut: Option<Grandeur> = None;
    let mut bas: Option<Grandeur> = None;
    for i in &ions {
        let p = match &i.permeabilite {
            Some(p) => p.clone(),
            None if seul => Grandeur::nombre(1.0),
            None => return Err(err(format!("{quoi} : « permeabilite » manque pour {} — obligatoire avec plusieurs ions", i.nom))),
        };
        if ions.iter().filter_map(|x| x.permeabilite.as_ref()).any(|x| x.dim() != p.dim()) {
            return Err(err(format!("{quoi} : perméabilités toutes relatives (1, 0.04…) ou toutes en cm/s, sans mélange")));
        }
        // Un anion compte à l'envers : dedans en haut, dehors en bas.
        let (h, b) = if i.charge > 0 { (&i.dehors, &i.dedans) } else { (&i.dedans, &i.dehors) };
        for (somme, c) in [(&mut haut, h), (&mut bas, b)] {
            let terme = r(grandeur::multiplier(&p, c))?;
            *somme = Some(match somme.take() {
                None => terme,
                Some(s) => r(grandeur::ajouter(&s, &terme, 1.0))?,
            });
        }
    }
    let (Some(haut), Some(bas)) = (haut, bas) else { return Err(err(format!("{quoi} : aucun ion"))) };
    if haut.v == 0.0 || bas.v == 0.0 {
        return Err(err(format!("{quoi} : potentiel indéfini : concentration ou perméabilité nulle (le logarithme de 0 ou une division par 0 n'existent pas)")));
    }
    let constante = |nom: &str| constantes::trouver(nom).map(constantes::valeur).ok_or_else(|| err(format!("constante {nom} introuvable")));
    let rtf = r(grandeur::diviser(&r(grandeur::multiplier(&constante("R")?, &r(t.convertir(&u("K")))?))?, &constante("F")?))?;
    let ln = r(grandeur::fonction(&r(grandeur::diviser(&haut, &bas))?, f64::ln, |x| 1.0 / x))?;
    Ok(resultat(r(r(grandeur::multiplier(&rtf, &ln))?.convertir(&u("mV")))?))
}

// ─── Épidémiologie ───────────────────────────────────────────────────────

/// Sensibilité VP/(VP + FN) et spécificité VN/(VN + FP), intervalles de
/// Wilson.
fn performance_test(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "performance_test";
    let usage = "performance_test({\"vp\": 90, \"fn\": 10, \"fp\": 30, \"vn\": 170})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["vp", "vrais_positifs"], &["fn", "faux_negatifs"], &["fp", "faux_positifs"], &["vn", "vrais_negatifs"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let e: Vec<f64> = c.iter().zip(noms).map(|(v, n)| effectif(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let (vp, faux_n, fp, vn) = (e[0], e[1], e[2], e[3]);
    let niv = niveau(a.get(1), quoi)?;
    if vp + faux_n == 0.0 {
        return Err(err(format!("{quoi} : sensibilité indéfinie : aucun malade (vp + fn = 0)")));
    }
    if vn + fp == 0.0 {
        return Err(err(format!("{quoi} : spécificité indéfinie : aucun non-malade (vn + fp = 0)")));
    }
    let z = calculs::z(niv);
    Ok(dict(vec![
        ("sensibilite", pourcent_de(vp / (vp + faux_n))?),
        ("intervalle_sensibilite", pourcents(calculs::wilson(vp, vp + faux_n, z))?),
        ("specificite", pourcent_de(vn / (vn + fp))?),
        ("intervalle_specificite", pourcents(calculs::wilson(vn, vn + fp, z))?),
        ("niveau", niveau_v(niv)),
    ]))
}

/// Valeurs prédictives positive et négative, par la formule de Bayes.
fn valeurs_predictives(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "valeurs_predictives";
    let usage = "valeurs_predictives({\"sensibilite\": 90 %, \"specificite\": 95 %, \"prevalence\": 2 %})";
    au_plus(a, 1, usage)?;
    let noms: Noms = &[&["sensibilite"], &["specificite"], &["prevalence"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let p: Vec<Grandeur> = c.iter().zip(noms).map(|(v, n)| proportion(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let contraire = |x: &Grandeur| r(grandeur::ajouter(&Grandeur::nombre(1.0), x, -1.0));
    let fois = |x: &Grandeur, y: &Grandeur| r(grandeur::multiplier(x, y));
    let (se, sp, pr) = (&p[0], &p[1], &p[2]);
    let sains = contraire(pr)?;
    let (vp, fp) = (fois(se, pr)?, fois(&contraire(sp)?, &sains)?);
    let (vn, faux_n) = (fois(sp, &sains)?, fois(&contraire(se)?, pr)?);
    let mut indefinis = Vec::new();
    let mut part = |bons: &Grandeur, mauvais: &Grandeur, nom: &str, signe: &str| -> FariResult<Value> {
        let total = r(grandeur::ajouter(bons, mauvais, 1.0))?;
        if total.v == 0.0 {
            indefinis.push(Value::Str(format!("{nom} indéfinie : avec ces données, aucun résultat n'est {signe} (division par zéro)")));
            return Ok(Value::Null);
        }
        pourcent(&r(grandeur::diviser(bons, &total))?)
    };
    let vpp = part(&vp, &fp, "valeur prédictive positive", "positif")?;
    let vpn = part(&vn, &faux_n, "valeur prédictive négative", "négatif")?;
    Ok(dict(vec![("vpp", vpp), ("vpn", vpn), ("indefinis", liste(indefinis))]))
}

/// Cas existants / population, intervalle de Wilson.
fn prevalence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "prevalence";
    au_plus(a, 3, "prevalence(cas, population, {\"niveau\": 0.95})")?;
    let vide = Value::Null;
    let cas = effectif(a.first().unwrap_or(&vide), quoi, "cas")?;
    let population = effectif(a.get(1).unwrap_or(&vide), quoi, "population")?;
    let niv = niveau(a.get(2), quoi)?;
    if population == 0.0 {
        return Err(err(format!("{quoi} : prévalence indéfinie : population vide (division par zéro)")));
    }
    if cas > population {
        return Err(err(format!("{quoi} : plus de cas ({}) que de personnes ({}) — prevalence(cas, population)", fmt_nombre(cas), fmt_nombre(population))));
    }
    Ok(dict(vec![
        ("prevalence", pourcent_de(cas / population)?),
        ("intervalle", pourcents(calculs::wilson(cas, population, calculs::z(niv)))?),
        ("niveau", niveau_v(niv)),
    ]))
}

/// Nouveaux cas / personnes-temps, intervalle exact de Garwood.
fn incidence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "incidence";
    au_plus(a, 3, "incidence(cas, personnes-temps, {\"niveau\": 0.95})")?;
    let vide = Value::Null;
    let cas = effectif(a.first().unwrap_or(&vide), quoi, "cas")?;
    let v = a.get(1).unwrap_or(&vide);
    let exemple = "6400 an pour 6400 personnes-années";
    let Some(t) = (match v {
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    }) else {
        return Err(err(format!("{quoi} : personnes-temps attendues ({exemple}), reçu {}", montrer(v))));
    };
    if t.unite.est_vide() {
        return Err(err(format!("{quoi} : les personnes-temps n'ont pas d'unité (reçu {}) — écrire par exemple {exemple}", t.afficher())));
    }
    if t.dim() != u("s").dim() {
        return Err(err(format!("{quoi} : personnes-temps attendues ({exemple}), reçu {} ({})", t.afficher(), nature_ou_dim(&t.dim()))));
    }
    if !t.inc.is_empty() || !t.v.is_finite() || t.v < 0.0 {
        return Err(err(format!("{quoi} : personnes-temps positives et sans incertitude attendues, reçu {}", t.afficher())));
    }
    let niv = niveau(a.get(2), quoi)?;
    if t.v == 0.0 {
        return Err(err(format!("{quoi} : incidence indéfinie : aucune personne suivie (0 personne-temps, division par zéro)")));
    }
    let taux = |x: f64| -> FariResult<Value> {
        let mut g = r(grandeur::diviser(&Grandeur::nombre(x), &t))?;
        g.chiffres = Some(4);
        Ok(g_toujours(g))
    };
    let (bas, haut) = calculs::garwood(cas, niv);
    Ok(dict(vec![("taux", taux(cas)?), ("intervalle", liste(vec![taux(bas)?, taux(haut)?])), ("niveau", niveau_v(niv))]))
}

/// Risque relatif (Katz), rapport de cotes (Woolf), différence de risques
/// (Newcombe, 1998, méthode 10).
fn comparer_risques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "comparer_risques";
    let usage = "comparer_risques({\"cas_exposes\": 30, \"total_exposes\": 200, \"cas_non_exposes\": 12, \"total_non_exposes\": 200})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["cas_exposes"], &["total_exposes"], &["cas_non_exposes"], &["total_non_exposes"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let e: Vec<f64> = c.iter().zip(noms).map(|(v, n)| effectif(v, quoi, n[0])).collect::<FariResult<_>>()?;
    let niv = niveau(a.get(1), quoi)?;
    for (k, groupe) in [(0, "exposés"), (2, "non exposés")] {
        if e[k + 1] == 0.0 {
            return Err(err(format!("{quoi} : risque indéfini : groupe des {groupe} vide ({} = 0, division par zéro)", noms[k + 1][0])));
        }
        if e[k] > e[k + 1] {
            return Err(err(format!("{quoi} : « {} » ({}) dépasse « {} » ({}) — le total compte les cas et les non-cas", noms[k][0], fmt_nombre(e[k]), noms[k + 1][0], fmt_nombre(e[k + 1]))));
        }
    }
    let (x1, n1, x2, n2) = (e[0], e[1], e[2], e[3]);
    let z = calculs::z(niv);
    let mut indefinis = Vec::new();
    let mut rendre = |m: Mesure| {
        indefinis.extend(m.raison.map(Value::Str));
        (m.valeur.map_or(Value::Null, rapport), m.intervalle.map_or(Value::Null, |(l, h)| liste(vec![rapport(l), rapport(h)])))
    };
    let (rr, irr) = rendre(calculs::risque_relatif(x1, n1, x2, n2, z));
    let (rc, irc) = rendre(calculs::rapport_cotes(x1, n1, x2, n2, z));
    Ok(dict(vec![
        ("risque_exposes", pourcent_de(x1 / n1)?),
        ("risque_non_exposes", pourcent_de(x2 / n2)?),
        ("difference_risques", pourcent_de(x1 / n1 - x2 / n2)?),
        ("intervalle_difference", pourcents(calculs::newcombe(x1, n1, x2, n2, z))?),
        ("risque_relatif", rr),
        ("intervalle_risque_relatif", irr),
        ("rapport_cotes", rc),
        ("intervalle_rapport_cotes", irc),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}
