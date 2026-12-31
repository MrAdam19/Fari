//! Médecine : figures toutes faites, à partir des mêmes données que les
//! fonctions de calcul. Rien n'est calculé ici : chaque trait vient de
//! `kaplan_meier`, `courbe_roc`, `concordance`, `meta_analyse` ou
//! `biais_publication`.
//! Voir `BIOSTATISTIQUE.md`.

use indexmap::IndexMap;

use super::durees::{self, Courbe};
use super::lecture::*;
use super::{biostatistique, calculs, publication, survie, synthese};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::maths::courbes as c;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{fmt_nombre, Grandeur};
use crate::science::{en_grandeur, err, normaliser};
use crate::value::Value;

type Options = IndexMap<String, Value>;
type Points = Vec<(f64, f64)>;

// ─── Options ─────────────────────────────────────────────────────────────

/// Options communes à toutes les figures ; plusieurs noms pour une seule.
const FIGURE: &[&[&str]] = &[
    &["fichier"], &["titre"], &["etiquette_x", "nom_x"], &["etiquette_y", "nom_y"], &["xmin"], &["xmax"], &["ymin"], &["ymax"],
    &["largeur"], &["hauteur"], &["grille"], &["legende"],
];

struct Choisies {
    /// Celles de la figure.
    figure: Options,
    /// Celles de la fonction de calcul, à lui passer telles quelles.
    calcul: Options,
    /// Celles du dessin, dans l'ordre demandé.
    dessin: Vec<Option<Value>>,
}

fn lire_options(v: Option<&Value>, quoi: &str, calcul: &[&str], dessin: &[&str]) -> FariResult<Choisies> {
    let mut o = Choisies { figure: Options::new(), calcul: Options::new(), dessin: vec![None; dessin.len()] };
    let d = match v {
        None => return Ok(o),
        Some(Value::Dict(d)) => d.0.verrou().iter().map(|(k, x)| (k.to_string(), x.clone())).collect::<Vec<_>>(),
        Some(v) => return Err(err(format!("{quoi} : options nommées attendues, {{\"titre\": \"…\"}}, reçu {}", montrer(v)))),
    };
    for (cle, valeur) in d {
        let n = normaliser(&cle);
        let deja = if let Some(noms) = FIGURE.iter().find(|noms| noms.contains(&n.as_str())) {
            o.figure.insert(noms[0].to_string(), valeur).is_some()
        } else if calcul.contains(&n.as_str()) {
            o.calcul.insert(n, valeur).is_some()
        } else if let Some(i) = dessin.iter().position(|d| *d == n) {
            o.dessin[i].replace(valeur).is_some()
        } else {
            let connues: Vec<&str> = dessin.iter().chain(calcul).copied().chain(FIGURE.iter().map(|n| n[0])).collect();
            let mut e = err(format!("{quoi} : option « {cle} » inconnue — attendu : {}", connues.join(", ")));
            if let Some(p) = crate::error::suggest(&n, connues.iter().copied()) {
                e = e.with_hint(p);
            }
            return Err(e);
        };
        if deja {
            return Err(err(format!("{quoi} : option « {cle} » donnée deux fois")));
        }
    }
    Ok(o)
}

impl Choisies {
    /// Réglage de la figure, si le script n'en donne pas.
    fn defaut(&mut self, nom: &str, v: f64) {
        self.figure.entry(nom.to_string()).or_insert(Value::Float(v));
    }

    fn etiquettes(&mut self, x: &str, y: &str) {
        for (nom, t) in [("etiquette_x", x), ("etiquette_y", y)] {
            if !t.is_empty() {
                self.figure.entry(nom.to_string()).or_insert(Value::Str(t.to_string()));
            }
        }
    }

    /// Vrai ou faux ; `defaut` si rien n'est écrit.
    fn oui(&self, i: usize, nom: &str, defaut: bool, quoi: &str) -> FariResult<bool> {
        match &self.dessin[i] {
            None | Some(Value::Null) => Ok(defaut),
            Some(Value::Bool(b)) => Ok(*b),
            Some(v) => Err(err(format!("{quoi} : « {nom} » : vrai ou faux attendu, reçu {}", montrer(v)))),
        }
    }

    /// Bornes des axes écrites avec une unité : dans celle de la figure.
    fn bornes(&mut self, noms: [&str; 2], modele: &Grandeur, quoi: &str) -> FariResult<()> {
        for nom in noms {
            let Some(g) = self.figure.get(nom).and_then(en_grandeur).filter(|g| !g.unite.est_vide()) else { continue };
            let g = g.convertir(&modele.unite).map_err(|e| err(format!("{quoi} : « {nom} » : {e}")))?;
            self.figure.insert(nom.to_string(), Value::Float(g.v));
        }
        Ok(())
    }

    fn calcul(&self) -> Value {
        Value::Dict(crate::value::FariDict::nouveau(self.calcul.clone()))
    }
}

// ─── Lecture des résultats ───────────────────────────────────────────────

fn champ(d: &Value, nom: &str) -> Value {
    match d {
        Value::Dict(d) => d.0.verrou().get(nom).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// Nombre d'un résultat, dans son unité ; `None` s'il n'existe pas (`nul`).
fn nombre(v: &Value) -> Option<f64> {
    en_grandeur(v).map(|g| g.v).filter(|x| x.is_finite())
}

fn suite(v: &Value) -> Vec<Value> {
    crate::maths::elements(v).unwrap_or_default()
}

fn paire(v: &Value) -> Option<(f64, f64)> {
    match &suite(v)[..] {
        [a, b] => Some((nombre(a)?, nombre(b)?)),
        _ => None,
    }
}

/// Trois chiffres : assez pour lire une figure.
fn trois(x: f64) -> String {
    fmt_nombre(arrondi_sig(x, 3)).replace('-', "−")
}

fn avec_intervalle(x: f64, i: Option<(f64, f64)>) -> String {
    i.map_or(trois(x), |(bas, haut)| format!("{} [{}, {}]", trois(x), trois(bas), trois(haut)))
}

/// Unité d'une mesure, entre parenthèses, après le nom d'un axe.
fn axe(nom: &str, v: Option<&Grandeur>) -> String {
    match v {
        Some(g) if !g.unite.est_vide() => format!("{nom} ({})", g.unite),
        _ => nom.to_string(),
    }
}

/// Un seul jeu de données (il a la clé `cle`), ou plusieurs groupes nommés.
fn jeux(v: Option<&Value>, cles: &[&str], quoi: &str, usage: &str) -> FariResult<Vec<(Option<String>, Value)>> {
    if let Some(v @ Value::Dict(d)) = v {
        if d.0.verrou().keys().any(|k| cles.contains(&normaliser(k).as_str())) {
            return Ok(vec![(None, v.clone())]);
        }
    }
    let bruts = groupes_bruts(v, quoi, usage)?;
    if bruts.is_empty() {
        return Err(err(format!("{quoi} : aucun groupe — {usage}")));
    }
    Ok(bruts.into_iter().map(|(nom, texte, x)| (Some(if let Value::Str(s) = nom { s } else { texte }), x)).collect())
}

// ─── Survie ──────────────────────────────────────────────────────────────

/// Escalier : la valeur change aux durées données, jusqu'à `fin`.
fn escalier(depart: (f64, f64), marches: impl Iterator<Item = (f64, f64)>, fin: f64) -> Points {
    let mut pts = vec![depart];
    let mut y = depart.1;
    for (t, suivant) in marches {
        pts.extend([(t, y), (t, suivant)]);
        y = suivant;
    }
    pts.push((fin, y));
    pts
}

/// Bornes de la courbe : à partir du premier événement, et tant qu'elles
/// existent (elles n'existent plus quand la survie vaut 0).
fn bornes_en_escalier(courbe: &Courbe, y: &dyn Fn(f64) -> f64) -> Option<(Points, Points)> {
    let connus: Vec<(f64, (f64, f64))> = courbe.paliers.iter().map_while(|p| p.bornes.map(|b| (p.temps, b))).collect();
    let (premier, reste) = connus.split_first()?;
    let fin = courbe.paliers.get(connus.len()).map_or(courbe.dernier, |p| p.temps);
    let tracer = |cote: fn((f64, f64)) -> f64| escalier((premier.0, y(cote(premier.1))), reste.iter().map(|(t, b)| (*t, y(cote(*b)))), fin);
    Some((tracer(|b| b.0), tracer(|b| b.1)))
}

/// Courbe de survie d'un ou de plusieurs groupes.
pub(super) fn tracer_survie(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tracer_survie";
    let usage = "tracer_survie({\"temps\": [6, 7, 9], \"evenements\": [vrai, vrai, faux]}) ou tracer_survie({\"A\": {\"temps\": …, \"evenements\": …}, \"B\": …})";
    au_plus(a, 2, usage)?;
    let mut o = lire_options(a.get(1), quoi, &[], &["intervalle", "encore_suivis", "cumul", "niveau"])?;
    let niv = niveau_lu(o.dessin[3].as_ref(), quoi)?;
    let mut groupes: Vec<(Option<String>, survie::Lus)> = Vec::new();
    for (nom, x) in jeux(a.first(), &["temps", "evenements"], quoi, usage)? {
        let ici = nom.as_ref().map_or(quoi.to_string(), |n| format!("{quoi} : groupe « {n} »"));
        let lus = survie::suivis(Some(&x), &ici, groupes.first().map(|g| &g.1.modele))?;
        groupes.push((nom, lus));
    }
    let intervalle = o.oui(0, "intervalle", groupes.len() == 1, quoi)?;
    let suivis = o.oui(1, "encore_suivis", true, quoi)?;
    let cumul = o.oui(2, "cumul", false, quoi)?;
    let modele = groupes[0].1.modele.clone();
    o.bornes(["xmin", "xmax"], &modele, quoi)?;
    o.etiquettes(&axe("temps", Some(&modele)), if cumul { "événements cumulés (%)" } else { "survie (%)" });
    o.defaut("xmin", 0.0);
    o.defaut("ymin", 0.0);
    if !cumul {
        o.defaut("ymax", 102.0);
    }
    c::nouvelle_figure(&o.figure)?;
    let y = |s: f64| 100.0 * if cumul { 1.0 - s } else { s };
    for (nom, lus) in groupes {
        let courbe = durees::kaplan_meier(&lus.suivis, niv);
        c::ajouter_ligne(escalier((0.0, y(1.0)), courbe.paliers.iter().map(|p| (p.temps, y(p.survie))), courbe.dernier), nom.clone(), &Options::new())?;
        if suivis {
            c::ajouter_suivis(nom, lus.suivis.iter().map(|s| s.0).collect());
        }
        let mut arretes: Vec<f64> = lus.suivis.iter().filter(|s| !s.1).map(|s| s.0).collect();
        arretes.sort_by(f64::total_cmp);
        arretes.dedup();
        c::ajouter_marques(arretes.into_iter().filter_map(|t| courbe.a(t).map(|s| (t, y(s.0)))).collect());
        if let Some((bas, haut)) = bornes_en_escalier(&courbe, &y).filter(|_| intervalle) {
            c::ajouter_bande(bas, haut);
        }
    }
    c::montrer(i, &o.figure)
}

// ─── Courbe ROC ──────────────────────────────────────────────────────────

/// Courbe ROC d'une ou de plusieurs mesures.
pub(super) fn tracer_roc(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tracer_roc";
    let usage = "tracer_roc({\"malades\": [7, 9], \"non_malades\": [2, 5]}) ou tracer_roc({\"mesure A\": {\"malades\": …, \"non_malades\": …}, \"mesure B\": …})";
    au_plus(a, 2, usage)?;
    let mut o = lire_options(a.get(1), quoi, &["sens", "niveau"], &[])?;
    o.etiquettes("1 − spécificité", "sensibilité");
    for (nom, v) in [("xmin", -0.02), ("xmax", 1.02), ("ymin", -0.02), ("ymax", 1.02), ("largeur", 640.0), ("hauteur", 620.0)] {
        o.defaut(nom, v);
    }
    let mut courbes = Vec::new();
    for (nom, x) in jeux(a.first(), &["malades", "non_malades"], quoi, usage)? {
        let r = biostatistique::courbe_roc(i, &[x, o.calcul()]).map_err(|mut e| {
            if let Some(n) = &nom {
                e.message = format!("{quoi} : groupe « {n} » : {}", e.message);
            }
            e
        })?;
        let points = suite(&champ(&r, "faux_positifs")).iter().zip(suite(&champ(&r, "sensibilites"))).filter_map(|(x, y)| Some((nombre(x)?, nombre(&y)?))).collect::<Vec<_>>();
        let aire = nombre(&champ(&r, "aire")).map_or(String::new(), |x| format!("aire {}", avec_intervalle(x, paire(&champ(&r, "intervalle")))));
        courbes.push((nom.map_or(aire.clone(), |n| format!("{n} : {aire}")), points));
    }
    c::nouvelle_figure(&o.figure)?;
    c::ajouter_reference(vec![(0.0, 0.0), (1.0, 1.0)], Some("au hasard : aire 0.5"));
    for (nom, points) in courbes {
        c::ajouter_ligne(points, Some(nom), &Options::new())?;
    }
    c::montrer(i, &o.figure)
}

// ─── Concordance de deux mesures ─────────────────────────────────────────

/// Graphique de Bland et Altman : différences contre moyennes.
pub(super) fn tracer_concordance(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tracer_concordance";
    au_plus(a, 3, "tracer_concordance([5.1, 6.2, 4.8], [5.0, 6.5, 4.9])")?;
    let mut o = lire_options(a.get(2), quoi, &["niveau"], &["intervalles"])?;
    let intervalles = o.oui(0, "intervalles", true, quoi)?;
    let r = biostatistique::concordance(i, &[a.first().cloned().unwrap_or(Value::Null), a.get(1).cloned().unwrap_or(Value::Null), o.calcul()])?;
    let (moyennes, differences) = (suite(&champ(&r, "moyennes")), suite(&champ(&r, "differences")));
    let (moyenne, difference) = (moyennes.first().and_then(en_grandeur), differences.first().and_then(en_grandeur));
    if let Some(g) = &moyenne {
        o.bornes(["xmin", "xmax"], g, quoi)?;
    }
    if let Some(g) = &difference {
        o.bornes(["ymin", "ymax"], g, quoi)?;
    }
    o.etiquettes(&axe("moyenne des deux méthodes", moyenne.as_ref()), &axe("première − seconde", difference.as_ref()));
    c::nouvelle_figure(&o.figure)?;
    let limites = paire(&champ(&r, "limites"));
    let niveaux = [("limite basse", limites.map(|l| l.0), "intervalle_limite_basse", 1), ("biais", nombre(&champ(&r, "biais")), "intervalle_biais", 0), ("limite haute", limites.map(|l| l.1), "intervalle_limite_haute", 1)];
    if intervalles {
        for (_, _, cle, serie) in niveaux {
            if let Some((bas, haut)) = paire(&champ(&r, cle)) {
                c::ajouter_bande_y(bas, haut, serie);
            }
        }
    }
    let mut notes = Vec::new();
    for (nom, y, _, serie) in niveaux {
        let Some(y) = y else { continue };
        c::ajouter_niveau(y, serie, serie == 1);
        // Toutes les différences égales : les trois niveaux n'en font qu'un.
        if nom == "biais" || limites.is_some_and(|l| l.0 < l.1) {
            notes.push((y, format!("{nom} {}", trois(y))));
        }
    }
    c::ecrire_autour(Vec::new(), notes);
    let points = moyennes.iter().zip(&differences).filter_map(|(x, y)| Some((nombre(x)?, nombre(y)?))).collect();
    c::ajouter_points(points, Vec::new(), None, &Options::new())?;
    c::montrer(i, &o.figure)
}

// ─── Synthèse d'études ───────────────────────────────────────────────────

const MODELES: &[&str] = &["aleatoire", "fixe"];

/// Côté du carré de la plus grande étude, et le plus petit visible (pixels).
const COTES: (f64, f64) = (18.0, 3.0);

/// Les effets sont-ils des rapports, et leur nom.
fn nature(donnees: &Value, calcul: &Options) -> (bool, &'static str) {
    let cle = |nom: &str| matches!(donnees, Value::Dict(d) if d.0.verrou().keys().any(|k| normaliser(k) == nom));
    let mesure = match calcul.get("mesure") { Some(Value::Str(s)) => normaliser(s), _ => "rapport_cotes".into() };
    match (cle("effets"), cle("rapports"), mesure.as_str()) {
        (true, ..) => (false, "effet"),
        (_, true, _) => (true, "rapport"),
        (.., "risque_relatif") => (true, "risque relatif"),
        (.., "difference_risques") => (false, "différence de risques"),
        _ => (true, "rapport de cotes"),
    }
}

/// Graphique en forêt d'une synthèse d'études.
pub(super) fn tracer_foret(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tracer_foret";
    au_plus(a, 2, "tracer_foret({\"Étude A\": [[cas, non-cas], [cas, non-cas]], …}) : les mêmes données que meta_analyse")?;
    let mut o = lire_options(a.get(1), quoi, &["mesure", "niveau", "niveau_etudes"], &["modele", "prediction"])?;
    let fixe = choix(&mut o.dessin[0], "modele", MODELES, quoi)? == 1;
    let prediction = o.oui(1, "prediction", !fixe, quoi)?;
    if fixe && prediction {
        return Err(err(format!("{quoi} : « prediction » n'existe pas avec un effet fixe, qui suppose le même effet partout")));
    }
    let donnees = a.first().cloned().unwrap_or(Value::Null);
    let r = synthese::meta_analyse(i, &[donnees.clone(), o.calcul()])?;
    let (rapports, nom) = nature(&donnees, &o.calcul);
    let (effet, intervalle, poids) = if fixe { ("effet_fixe", "intervalle_fixe", "poids_fixes") } else { ("effet", "intervalle", "poids") };
    let impossible = || err(format!("{quoi} : une borne d'intervalle est trop grande ou trop petite pour être dessinée — les erreurs-types sont immenses"));
    let effets = suite(&champ(&r, "effets"));
    let unite = effets.first().and_then(en_grandeur);
    let etudes: Vec<(String, f64, (f64, f64), f64)> = suite(&champ(&r, "etudes")).iter().zip(&effets).zip(suite(&champ(&r, "intervalles"))).zip(suite(&champ(&r, poids))).map(|(((n, e), i), p)| {
        let nom = if let Value::Int(n) = n { format!("étude {n}") } else { n.to_display() };
        // Les poids sont en %.
        Ok((nom, nombre(e).ok_or_else(impossible)?, paire(&i).ok_or_else(impossible)?, nombre(&p).ok_or_else(impossible)?))
    }).collect::<FariResult<_>>()?;
    let moyen = nombre(&champ(&r, effet)).ok_or_else(impossible)?;
    let (bas, haut) = paire(&champ(&r, intervalle)).ok_or_else(impossible)?;
    let suivante = paire(&champ(&r, "prediction")).filter(|_| prediction);

    if let Some(g) = &unite {
        o.bornes(["xmin", "xmax"], g, quoi)?;
    }
    let n = etudes.len() as f64;
    let dernier = if suivante.is_some() { -1.0 } else { 0.0 };
    o.etiquettes(&if rapports { format!("{nom} (échelle logarithmique)") } else { axe(nom, unite.as_ref()) }, "");
    o.defaut("ymin", dernier - 0.7);
    o.defaut("ymax", n + 1.5);
    o.defaut("hauteur", (120.0 + 32.0 * (n + 1.0 - dernier)).min(8000.0));
    if rapports {
        o.figure.insert("echelle_x".into(), Value::Str("log".into()));
    }
    c::nouvelle_figure(&o.figure)?;
    c::ajouter_repere_vertical(if rapports { 1.0 } else { 0.0 });
    let niveau = champ(&r, "niveau").to_display();
    let mut noms = Vec::new();
    let mut notes = vec![(n + 1.0, format!("{nom} [{niveau}], poids"))];
    let plus_lourd = etudes.iter().map(|e| e.3).fold(0.0, f64::max);
    for (k, (nom, effet, intervalle, poids)) in etudes.into_iter().enumerate() {
        let y = n - k as f64;
        // L'aire du carré suit le poids.
        let cote = (COTES.0 * (poids / plus_lourd).sqrt()).max(COTES.1);
        c::ajouter_etude(y, effet, intervalle, cote as f32);
        noms.push((y, nom));
        notes.push((y, format!("{}, {} %", avec_intervalle(effet, Some(intervalle)), trois(poids))));
    }
    c::ajouter_effet_moyen(0.0, [bas, moyen, haut], suivante.map(|(b, h)| (-1.0, b, h)));
    noms.push((0.0, if fixe { "effet fixe" } else { "effet moyen" }.into()));
    notes.push((0.0, avec_intervalle(moyen, Some((bas, haut)))));
    if let Some((b, h)) = suivante {
        noms.push((-1.0, "une étude de plus".into()));
        notes.push((-1.0, format!("[{}, {}]", trois(b), trois(h))));
    }
    c::ecrire_autour(noms, notes);
    c::montrer(i, &o.figure)
}

/// Graphique en entonnoir : l'effet de chaque étude contre son erreur-type,
/// les plus grandes études en haut.
pub(super) fn tracer_entonnoir(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tracer_entonnoir";
    au_plus(a, 2, "tracer_entonnoir({\"Étude A\": [[cas, non-cas], [cas, non-cas]], …}) : les mêmes données que biais_publication")?;
    let mut o = lire_options(a.get(1), quoi, &["mesure", "niveau", "niveau_etudes", "modele", "cote"], &["complement"])?;
    let complement = o.oui(0, "complement", false, quoi)?;
    let donnees = a.first().cloned().unwrap_or(Value::Null);
    let r = publication::biais_publication(i, &[donnees.clone(), o.calcul()])?;
    let (rapports, nom) = nature(&donnees, &o.calcul);
    let impossible = || err(format!("{quoi} : un effet est trop grand ou trop petit pour être dessiné"));
    // Les grandes études en haut : l'erreur-type descend.
    let points = |d: &Value| suite(&champ(d, "effets")).iter().zip(suite(&champ(d, "erreurs_types"))).map(|(x, s)| Ok((nombre(x).ok_or_else(impossible)?, -nombre(&s).ok_or_else(impossible)?))).collect::<FariResult<Points>>();
    let etudes = points(&r)?;
    let ajoutees = if complement { champ(&r, "complement") } else { Value::Null };
    if complement && matches!(ajoutees, Value::Null) {
        return Err(err(format!("{quoi} : pas de complément — {}", suite(&champ(&r, "indefinis")).iter().map(Value::to_display).collect::<Vec<_>>().join(" ; "))));
    }
    let ajoutees = points(&ajoutees)?;
    let moyen = nombre(&champ(&r, "effet")).ok_or_else(impossible)?;

    let (effet, erreur) = (suite(&champ(&r, "effets")).first().and_then(en_grandeur), suite(&champ(&r, "erreurs_types")).first().and_then(en_grandeur));
    if let Some(g) = &effet {
        o.bornes(["xmin", "xmax"], g, quoi)?;
    }
    if let Some(g) = &erreur {
        o.bornes(["ymin", "ymax"], g, quoi)?;
    }
    let plus_petite = etudes.iter().map(|e| -e.1).fold(0.0, f64::max);
    // « ymin » et « ymax » se lisent sur l'axe, donc dans l'autre sens.
    let mut borne = |nom: &str, defaut: f64| match o.figure.shift_remove(nom) {
        None => Ok(-defaut),
        Some(v) => v.to_number().map(|x| -x).ok_or_else(|| err(format!("{quoi} : « {nom} » : nombre attendu, reçu {}", montrer(&v)))),
    };
    let (haut, bas) = (borne("ymin", -0.03 * plus_petite)?, borne("ymax", 1.06 * plus_petite)?);
    o.defaut("ymin", bas);
    o.defaut("ymax", haut);
    if rapports {
        o.figure.insert("echelle_x".into(), Value::Str("log".into()));
        o.etiquettes(&format!("{nom} (échelle logarithmique)"), "erreur-type du logarithme");
    } else {
        o.etiquettes(&axe(nom, effet.as_ref()), &axe("erreur-type", erreur.as_ref()));
    }
    c::nouvelle_figure(&o.figure)?;
    c::opposer_ordonnees();
    let niveau = champ(&r, "niveau");
    let z = calculs::z(nombre(&niveau).map_or(0.95, |n| n / 100.0));
    let bord = |signe: f64| if rapports { moyen * (signe * z * -bas).exp() } else { moyen + signe * z * -bas };
    c::ajouter_repere_vertical(moyen);
    c::ajouter_reference(vec![(bord(-1.0), bas), (moyen, 0.0), (bord(1.0), bas)], Some(&format!("{} des études, sans biais", niveau.to_display())));
    c::ajouter_points(etudes, Vec::new(), Some("études".into()), &Options::new())?;
    if !ajoutees.is_empty() {
        c::ajouter_points(ajoutees, Vec::new(), Some("ajoutées par symétrie".into()), &Options::new())?;
    }
    c::montrer(i, &o.figure)
}
