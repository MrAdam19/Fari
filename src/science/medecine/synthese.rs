//! Médecine, biostatistique : synthèse d'études et modèles de plusieurs
//! facteurs. Voir `BIOSTATISTIQUE.md`.

use super::calculs;
use super::epidemiologie::strate;
use super::groupes::phrase;
use super::lecture::*;
use super::modeles::{self, Echec, Egalites, Modele};
use super::multiples::student_bilateral;
use super::survie;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::maths::fonctions::erfc;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::donnees::signal::student_quantile;
use crate::science::grandeur::Grandeur;
use crate::science::unite::Unite;
use crate::science::{err, normaliser};
use crate::value::Value;

/// Valeur p d'un écart, en erreurs-types (test de Wald).
fn p_wald(effet: f64, erreur: f64) -> Value {
    probabilite(erfc((effet / erreur).abs() / std::f64::consts::SQRT_2))
}

/// eˣ, ou `nul` si un nombre ne peut pas l'écrire.
fn exponentielle(x: f64) -> Value {
    if x.exp().is_normal() { reel(x.exp()) } else { Value::Null }
}

// ─── Synthèse d'études ───────────────────────────────────────────────────

const ETUDES: Noms = &[&["effets"], &["rapports"], &["erreurs_types"], &["intervalles"], &["noms"]];
pub(super) const USAGE_ETUDES: &str = "{\"effets\": [2.1, 3.4], \"erreurs_types\": [0.8, 1.1]}, {\"rapports\": [0.8, 1.3], \"intervalles\": [[0.6, 1.1], [0.9, 1.9]]} ou {\"Étude A\": [[cas, non-cas], [cas, non-cas]], …}";
const MESURES: &[&str] = &["rapport_cotes", "risque_relatif", "difference_risques"];

/// Études lues : effet et erreur-type, sur l'échelle du calcul.
pub(super) struct Etudes {
    pub(super) noms: Vec<Value>,
    pub(super) lues: Vec<(f64, f64)>,
    /// Le calcul se fait sur les logarithmes.
    rapports: bool,
    /// Rapports de cotes calculés ici, à partir de tableaux.
    pub(super) cotes: bool,
    unite: Unite,
    /// Unité d'un effet moyen, puis d'un écart entre deux effets.
    unite_ecart: Unite,
}

impl Etudes {
    /// Effet, remis en rapport s'il le faut.
    pub(super) fn effet(&self, x: f64) -> Value {
        if self.rapports { exponentielle(x) } else { resultat(Grandeur::new(x, self.unite.clone())) }
    }

    /// Écart ou erreur-type ; ceux des rapports restent des logarithmes.
    pub(super) fn erreur(&self, x: f64) -> Value {
        if self.rapports { rapport(x) } else { resultat(Grandeur::new(x, self.unite_ecart.clone())) }
    }

    /// Effet ± z erreurs-types.
    pub(super) fn intervalle(&self, (x, erreur): (f64, f64), z: f64) -> Value {
        liste(vec![self.effet(x - z * erreur), self.effet(x + z * erreur)])
    }
}

/// Mesure d'un tableau et son erreur-type ; une case à zéro n'est jamais
/// corrigée.
fn mesurer([a, b, c, d]: [f64; 4], mesure: usize, quoi: &str) -> FariResult<(f64, f64)> {
    let (n1, n2) = (a + b, c + d);
    let refuse = |pourquoi: &str, conseil: &str| Err(err(format!("{quoi} : {pourquoi} — {conseil}")));
    if n1 == 0.0 || n2 == 0.0 {
        return refuse("personne dans un des deux groupes", "rien à comparer dans cette étude");
    }
    let (effet, variance) = match mesure {
        0 => ((a * d / (b * c)).ln(), 1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d),
        1 => ((a * n2 / (c * n1)).ln(), b / (a * n1) + d / (c * n2)),
        _ => (100.0 * (a / n1 - c / n2), 1e4 * (a * b / n1.powi(3) + c * d / n2.powi(3))),
    };
    if effet.is_finite() && variance.is_finite() && variance > 0.0 {
        return Ok((effet, variance.sqrt()));
    }
    match mesure {
        0 | 1 => refuse(&format!("{} ou son erreur-type indéfini à cause d'une case à zéro", ["rapport de cotes", "risque relatif"][mesure]), "Fari n'ajoute pas ½ en silence ; `mantel_haenszel` accepte ces études"),
        _ => refuse("erreur-type nulle : personne ou tout le monde est un cas, dans les deux groupes", "l'étude aurait un poids infini ; `mantel_haenszel` l'accepte"),
    }
}

fn etudes_en_tableaux(v: Option<&Value>, mesure: usize, quoi: &str) -> FariResult<Etudes> {
    let bruts = groupes_bruts(v, quoi, USAGE_ETUDES)?;
    let lues = bruts.iter().map(|(_, texte, x)| {
        let ici = format!("{quoi} : {}", texte.replacen("groupe", "étude", 1));
        mesurer(strate(x, &ici, USAGE_ETUDES)?, mesure, &ici)
    }).collect::<FariResult<_>>()?;
    let unite = if mesure == 2 { u("%") } else { Unite::default() };
    Ok(Etudes { noms: bruts.into_iter().map(|b| b.0).collect(), lues, rapports: mesure < 2, cotes: mesure == 0, unite_ecart: unite.clone(), unite })
}

fn etudes_en_listes(v: &Value, niveau_etudes: f64, quoi: &str, remarques: &mut Vec<Value>) -> FariResult<Etudes> {
    let c = champs(Some(v), quoi, USAGE_ETUDES, ETUDES)?;
    let (rapports, nom, effets) = match (&c[0], &c[1]) {
        (Some(e), None) => (false, "« effets »", serie(Some(e), quoi, "« effets »", None)?),
        (None, Some(e)) => (true, "« rapports »", serie(Some(e), quoi, "« rapports »", None)?),
        _ => return Err(err(format!("{quoi} : « effets » (différences) ou « rapports » (rapports de cotes, de risques…), l'un des deux — {USAGE_ETUDES}"))),
    };
    let modele = &effets[0];
    let ecart = unite_ecart(&effets)?;
    let echelle = |g: &Grandeur, ou: &str| match rapports {
        false => Ok(g.v),
        true if !g.unite.est_vide() => Err(err(format!("{quoi} : {ou} : un rapport n'a pas d'unité, reçu {}", g.afficher()))),
        true if g.v <= 0.0 => Err(err(format!("{quoi} : {ou} : un rapport est positif, reçu {}", g.afficher()))),
        true => Ok(g.v.ln()),
    };
    let points = effets.iter().enumerate().map(|(i, g)| echelle(g, &format!("{nom}, valeur {}", i + 1))).collect::<FariResult<Vec<f64>>>()?;
    let compter = |n: usize, quoi_donc: &str| match n == points.len() {
        true => Ok(()),
        false => Err(err(format!("{quoi} : {} effets et {n} {quoi_donc} — il en faut un par étude, dans le même ordre", points.len()))),
    };
    let erreurs: Vec<f64> = match (&c[2], &c[3]) {
        (Some(e), None) => {
            let unite = Grandeur::new(1.0, if rapports { Unite::default() } else { ecart.clone() });
            let s = serie(Some(e), quoi, "« erreurs_types »", Some(&unite))?;
            if let Some(i) = s.iter().position(|g| g.v <= 0.0) {
                return Err(err(format!("{quoi} : « erreurs_types », valeur {} : une erreur-type est positive, reçu {}", i + 1, s[i].afficher())));
            }
            nombres(&s)
        }
        (None, Some(e)) => {
            let z = calculs::z(niveau_etudes);
            let intervalles = elements(Some(e), quoi, "« intervalles »")?;
            compter(intervalles.len(), "intervalles")?;
            intervalles.iter().zip(&points).enumerate().map(|(i, (x, point))| {
                let ici = format!("« intervalles », étude {}", i + 1);
                let bornes = serie(Some(x), quoi, &ici, Some(modele))?;
                let [bas, haut] = &bornes[..] else {
                    return Err(err(format!("{quoi} : {ici} : deux bornes attendues, [basse, haute], reçu {}", montrer(x))));
                };
                let (bas, haut) = (echelle(bas, &ici)?, echelle(haut, &ici)?);
                if !(bas <= *point && *point <= haut && bas < haut) {
                    return Err(err(format!("{quoi} : {ici} : l'effet ({}) doit être entre les deux bornes, reçu {}", effets[i].afficher(), montrer(x))));
                }
                if ((bas + haut) / 2.0 - point).abs() > 0.1 * (haut - bas) {
                    remarques.push(phrase(format!("étude {} : l'effet n'est pas au milieu de son intervalle{} — à vérifier dans la publication", i + 1, if rapports { " (en logarithme)" } else { "" })));
                }
                Ok((haut - bas) / (2.0 * z))
            }).collect::<FariResult<_>>()?
        }
        _ => return Err(err(format!("{quoi} : « erreurs_types » ou « intervalles », l'un des deux — {USAGE_ETUDES}"))),
    };
    compter(erreurs.len(), "erreurs-types")?;
    let noms = match &c[4] {
        None => (1..=points.len()).map(|i| Value::Int(i as i64)).collect(),
        Some(n) => {
            let n = elements(Some(n), quoi, "« noms »")?;
            compter(n.len(), "noms")?;
            n
        }
    };
    Ok(Etudes { noms, lues: points.into_iter().zip(erreurs).collect(), rapports, cotes: false, unite: modele.unite.clone(), unite_ecart: ecart })
}

/// Études données par des tableaux d'effectifs, ou par leurs effets.
pub(super) fn etudes_lues(v: Option<&Value>, mesure: &mut Option<Value>, niveau_etudes: Option<&Value>, quoi: &str, remarques: &mut Vec<Value>) -> FariResult<Etudes> {
    match v {
        Some(v @ Value::Dict(d)) if d.0.verrou().iter().any(|(k, _)| ETUDES[..4].iter().any(|n| n[0] == normaliser(k))) => {
            if mesure.is_some() {
                return Err(err(format!("{quoi} : « mesure » ne sert qu'avec des tableaux d'effectifs ; ici les effets sont déjà calculés")));
            }
            etudes_en_listes(v, niveau_lu(niveau_etudes, quoi)?, quoi, remarques)
        }
        v => {
            if niveau_etudes.is_some() {
                return Err(err(format!("{quoi} : « niveau_etudes » ne sert qu'avec « intervalles »")));
            }
            etudes_en_tableaux(v, choix(mesure, "mesure", MESURES, quoi)?, quoi)
        }
    }
}

/// Synthèse d'études, à effet fixe et à effets aléatoires.
pub(super) fn meta_analyse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "meta_analyse";
    au_plus(a, 2, &format!("meta_analyse({USAGE_ETUDES})"))?;
    let mut o = options(a.get(1), quoi, "{\"mesure\": \"risque_relatif\", \"niveau\": 0.95}", &[&["mesure"], &["niveau_etudes"], NIVEAU])?;
    let niv = niveau_lu(o[2].as_ref(), quoi)?;
    let mut remarques = Vec::new();
    let niveau_etudes = o[1].take();
    let e = etudes_lues(a.first(), &mut o[0], niveau_etudes.as_ref(), quoi, &mut remarques)?;
    if e.lues.len() < 2 {
        return Err(err(format!("{quoi} : au moins 2 études — {USAGE_ETUDES}")));
    }
    let s = modeles::synthese(&e.lues);
    let z = calculs::z(niv);
    let effet = |x: f64| e.effet(x);
    let intervalle = |x: (f64, f64)| e.intervalle(x, z);
    let parts = |p: &[f64]| p.iter().map(|p| pourcent_de(*p)).collect::<FariResult<Vec<_>>>().map(liste);
    let ddl = e.lues.len() - 1;
    let mut indefinis = Vec::new();
    let prediction = s.prediction(niv);
    if prediction.is_none() {
        indefinis.push(phrase("intervalle de prédiction indéfini : il faut au moins 3 études".into()));
    }
    if s.i2().is_none() {
        indefinis.push(phrase("i2 indéfini : toutes les études ont le même effet (division par zéro)".into()));
    }
    let bornes = |(x, erreur): (f64, f64)| [x - z * erreur, x + z * erreur];
    let ecrites = e.lues.iter().chain([&s.aleatoire, &s.fixe]).flat_map(|x| bornes(*x)).chain(prediction.iter().flat_map(|(b, h)| [*b, *h])).all(|x| x.exp().is_normal());
    if e.rapports && !ecrites {
        indefinis.push(phrase("une borne indéfinie : trop grande ou trop petite pour être écrite — les erreurs-types sont immenses".into()));
    }
    let tau = s.tau2.sqrt();
    Ok(dict(vec![
        ("etudes", liste(e.noms.clone())),
        ("effets", liste(e.lues.iter().map(|x| effet(x.0)).collect())),
        ("intervalles", liste(e.lues.iter().map(|x| intervalle(*x)).collect())),
        ("poids", parts(&s.poids)?),
        ("effet", effet(s.aleatoire.0)),
        ("intervalle", intervalle(s.aleatoire)),
        ("p_valeur", p_wald(s.aleatoire.0, s.aleatoire.1)),
        ("prediction", prediction.map_or(Value::Null, |(b, h)| liste(vec![effet(b), effet(h)]))),
        ("poids_fixes", parts(&s.poids_fixes)?),
        ("effet_fixe", effet(s.fixe.0)),
        ("intervalle_fixe", intervalle(s.fixe)),
        ("p_fixe", p_wald(s.fixe.0, s.fixe.1)),
        ("q", rapport(s.q)),
        ("ddl", Value::Int(ddl as i64)),
        ("p_heterogeneite", probabilite(super::strates::p_khi2(s.q, ddl as f64))),
        ("i2", s.i2().map_or(Ok(Value::Null), pourcent_de)?),
        ("tau", e.erreur(tau)),
        ("niveau", niveau_v(niv)),
        ("remarques", liste(remarques)),
        ("indefinis", liste(indefinis)),
    ]))
}

// ─── Modèles de plusieurs facteurs ───────────────────────────────────────

pub(super) struct Facteurs {
    pub(super) noms: Vec<String>,
    pub(super) valeurs: Vec<Vec<f64>>,
    /// Unité d'un écart de chaque facteur.
    pub(super) unites: Vec<Unite>,
}

/// Loi qui donne les intervalles et les valeurs p : normale, ou de Student.
#[derive(Clone, Copy)]
pub(super) enum Seuil {
    Normale,
    Student(f64),
}

impl Seuil {
    fn marge(self, niv: f64) -> f64 {
        match self {
            Seuil::Normale => calculs::z(niv),
            Seuil::Student(ddl) => student_quantile((1.0 + niv) / 2.0, ddl),
        }
    }

    fn p(self, effet: f64, erreur: f64) -> Value {
        match self {
            Seuil::Normale => p_wald(effet, erreur),
            Seuil::Student(ddl) => probabilite(student_bilateral(effet / erreur, ddl)),
        }
    }
}

/// Pourquoi un coefficient serait infini, quand l'issue est oui ou non.
pub(super) const SEPARE: &str = "un facteur, ou plusieurs ensemble, sépare parfaitement les sujets avec et sans l'événement (par exemple aucun événement dans une catégorie)";

/// Facteurs nommés : des mesures, ou vrai et faux (1 et 0), une par sujet.
pub(super) fn facteurs(v: &Value, sujets: usize, quoi: &str) -> FariResult<Facteurs> {
    let Value::Dict(d) = v else {
        return Err(err(format!("{quoi} : « facteurs » : facteurs nommés attendus, {{\"age\": […], \"fumeur\": [vrai, faux, …]}}, reçu {}", montrer(v))));
    };
    let bruts: Vec<(String, Value)> = d.0.verrou().iter().map(|(k, x)| (k.to_string(), x.clone())).collect();
    if bruts.is_empty() {
        return Err(err(format!("{quoi} : « facteurs » : au moins un facteur")));
    }
    let mut f = Facteurs { noms: Vec::new(), valeurs: Vec::new(), unites: Vec::new() };
    for (nom, x) in bruts {
        let ici = format!("facteur « {nom} »");
        if normaliser(&nom) == "constante" {
            return Err(err(format!("{quoi} : {ici} : ce nom est celui de la constante du modèle, en choisir un autre")));
        }
        let e = elements(Some(&x), quoi, &ici)?;
        if e.iter().any(|x| matches!(x, Value::Str(_))) {
            return Err(err(format!("{quoi} : {ici} : nombres, ou vrai et faux, attendus — pour des catégories, un facteur vrai ou faux par catégorie, sauf une, à laquelle les autres sont comparées")));
        }
        let oui_non = e.iter().map(|x| if let Value::Bool(b) = x { Some(f64::from(u8::from(*b))) } else { None }).collect::<Option<Vec<f64>>>();
        let (valeurs, unite) = match oui_non {
            Some(v) => (v, Unite::default()),
            None => {
                let s = serie(Some(&x), quoi, &ici, None)?;
                (nombres(&s), unite_ecart(&s)?)
            }
        };
        if valeurs.len() != sujets {
            return Err(err(format!("{quoi} : {ici} : {} valeurs pour {sujets} sujets — il en faut une par sujet, dans le même ordre", valeurs.len())));
        }
        f.noms.push(nom);
        f.valeurs.push(valeurs);
        f.unites.push(unite);
    }
    Ok(f)
}

impl Facteurs {
    /// `infini` : ce qui donnerait un coefficient infini dans ce modèle.
    pub(super) fn echec(&self, e: Echec, quoi: &str, infini: &str) -> crate::error::FariError {
        let nom = |j: usize| &self.noms[j];
        err(format!("{quoi} : {}", match e {
            Echec::Constant(j) => format!("facteur « {} » : la même valeur chez tous les sujets — il ne peut rien expliquer, le retirer", nom(j)),
            Echec::Lie(j) => format!("facteur « {} » : il se déduit exactement des précédents — leurs effets ne peuvent pas être séparés, en retirer un", nom(j)),
            Echec::Muet(j) => format!("facteur « {} » : il ne varie pas (ou se déduit des précédents) parmi les sujets encore suivis au moment des événements — le retirer", nom(j)),
            Echec::Infini => format!("pas de solution finie : {infini} — un coefficient serait infini"),
        }))
    }

    /// Coefficients (par unité du facteur), rapports, intervalles et tests.
    pub(super) fn resultats(&self, m: &Modele, constante: bool, rapports: &'static str, niv: f64, seuil: Seuil) -> Vec<(&'static str, Value)> {
        let z = seuil.marge(niv);
        let decalage = usize::from(constante);
        let par_unite = |j: usize, x: f64| {
            let unite = if j < decalage { Unite::default() } else { self.unites[j - decalage].puissance(-1) };
            if unite.est_vide() { reel(x) } else { resultat(Grandeur::new(arrondi_sig(x, 6), unite)) }
        };
        let nom = |j: usize| if j < decalage { "constante" } else { self.noms[j - decalage].as_str() };
        let tous = |f: &dyn Fn(usize) -> Value, depart: usize| dict((depart..m.coefficients.len()).map(|j| (nom(j), f(j))).collect());
        let (b, s) = (&m.coefficients, &m.erreurs);
        vec![
            ("coefficients", tous(&|j| par_unite(j, b[j]), 0)),
            ("erreurs_types", tous(&|j| par_unite(j, s[j]), 0)),
            (rapports, tous(&|j| exponentielle(b[j]), decalage)),
            ("intervalles", tous(&|j| liste(vec![exponentielle(b[j] - z * s[j]), exponentielle(b[j] + z * s[j])]), decalage)),
            ("p_valeurs", tous(&|j| seuil.p(b[j], s[j]), 0)),
        ]
    }

    /// Rapports et bornes que `resultats` n'a pas pu écrire.
    pub(super) fn indefinis(&self, m: &Modele, constante: bool, niv: f64, seuil: Seuil) -> Vec<Value> {
        let z = seuil.marge(niv);
        let muets = self.noms.iter().zip(m.coefficients.iter().zip(&m.erreurs).skip(usize::from(constante))).filter(|(_, (b, s))| [**b, **b - z * **s, **b + z * **s].iter().any(|x| !x.exp().is_normal()));
        muets.map(|(nom, _)| phrase(format!("facteur « {nom} » : rapport ou intervalle indéfini, trop grand ou trop petit pour être écrit : une unité de ce facteur est immense devant ses valeurs — le compter dans une unité plus petite"))).collect()
    }
}

/// Ce que le modèle entier apporte : rapport des vraisemblances.
pub(super) fn ensemble(m: &Modele, ddl: usize) -> Vec<(&'static str, Value)> {
    let (khi2, p) = m.test(ddl);
    vec![
        ("log_vraisemblance", rapport(m.ln.0)),
        ("log_vraisemblance_nulle", rapport(m.ln.1)),
        ("khi2", rapport(khi2)),
        ("ddl", Value::Int(ddl as i64)),
        ("p_valeur", probabilite(p)),
    ]
}

/// Issue vrai ou faux selon plusieurs facteurs.
pub(super) fn regression_logistique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "regression_logistique";
    let usage = "{\"issues\": [vrai, faux, …], \"facteurs\": {\"age\": [52, 47, …], \"fumeur\": [faux, vrai, …]}}";
    au_plus(a, 2, &format!("regression_logistique({usage})"))?;
    let c = champs_requis(a.first(), quoi, usage, &[&["issues"], &["facteurs"]])?;
    let niv = niveau(a.get(1), quoi)?;
    let issues = survie::oui_ou_non(&c[0], quoi, "« issues »", "si l'événement a eu lieu", "sinon")?;
    let f = facteurs(&c[1], issues.len(), quoi)?;
    let oui = issues.iter().filter(|x| **x).count();
    if oui == 0 || oui == issues.len() {
        return Err(err(format!("{quoi} : « issues » : la même issue chez tous les sujets — rien à expliquer")));
    }
    let (m, probabilites) = modeles::logistique(&f.valeurs, &issues).map_err(|e| f.echec(e, quoi, SEPARE))?;
    let mut paires = vec![("sujets", Value::Int(issues.len() as i64)), ("evenements", Value::Int(oui as i64))];
    paires.extend(f.resultats(&m, true, "rapports_cotes", niv, Seuil::Normale));
    paires.extend(ensemble(&m, f.noms.len()));
    paires.push(("probabilites", liste(probabilites.into_iter().map(rapport).collect())));
    paires.push(("niveau", niveau_v(niv)));
    paires.push(("indefinis", liste(f.indefinis(&m, true, niv, Seuil::Normale))));
    Ok(dict(paires))
}

/// Données d'un modèle de Cox : suivis, facteurs, nombre d'événements.
pub(super) fn lire_cox(a: &[Value], quoi: &str) -> FariResult<(survie::Lus, Facteurs, usize)> {
    let usage = "{\"temps\": [6, 7, …], \"evenements\": [vrai, faux, …], \"facteurs\": {\"age\": [52, 47, …]}}";
    au_plus(a, 2, &format!("{quoi}({usage})"))?;
    let c = champs_requis(a.first(), quoi, usage, &[&["temps"], &["evenements"], &["facteurs"]])?;
    let lus = survie::suivis(Some(&dict(vec![("temps", c[0].clone()), ("evenements", c[1].clone())])), quoi, None)?;
    let f = facteurs(&c[2], lus.suivis.len(), quoi)?;
    let evenements = lus.suivis.iter().filter(|s| s.1).count();
    if evenements == 0 {
        return Err(err(format!("{quoi} : aucun événement — rien à expliquer")));
    }
    Ok((lus, f, evenements))
}

/// Option « egalites » : événements à la même date.
pub(super) fn egalites(v: &mut Option<Value>, quoi: &str) -> FariResult<Egalites> {
    Ok([Egalites::Efron, Egalites::Breslow][choix(v, "egalites", &["efron", "breslow"], quoi)?])
}

/// Durées de survie selon plusieurs facteurs.
pub(super) fn modele_cox(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "modele_cox";
    let (lus, f, evenements) = lire_cox(a, quoi)?;
    let mut o = options(a.get(1), quoi, "{\"egalites\": \"efron\", \"niveau\": 0.95}", &[&["egalites"], NIVEAU])?;
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let egalites = egalites(&mut o[0], quoi)?;
    let m = modeles::cox(&f.valeurs, &lus.suivis, egalites).map_err(|e| f.echec(e, quoi, SEPARE))?;
    let mut paires = vec![("sujets", Value::Int(lus.suivis.len() as i64)), ("evenements", Value::Int(evenements as i64))];
    paires.extend(f.resultats(&m, false, "rapports_risques", niv, Seuil::Normale));
    paires.extend(ensemble(&m, f.noms.len()));
    paires.push(("niveau", niveau_v(niv)));
    paires.push(("indefinis", liste(f.indefinis(&m, false, niv, Seuil::Normale))));
    Ok(dict(paires))
}
