//! Science : grandeurs physiques avec unités et incertitudes, constantes,
//! conversions, chimie, physique, biologie, médecine, astronomie, données
//! d'expériences, capteurs.
//!
//! Les valeurs scientifiques sont des `Value::Science` ; les fonctions Fari
//! sont dans les tables `api*.rs`, appelées avant les fonctions
//! mathématiques (voir `intercepter`). Dans le code, une unité s'écrit après
//! un nombre, séparée par une espace (`30 km/h`, `9.81 ± 0.02 m/s²`), et une
//! conversion avec `en` (`v en km/h`) : voir `expr.rs`.

pub mod api;
pub mod astronomie;
pub mod biologie;
pub mod capteurs;
pub mod chimie;
pub mod constantes;
pub mod dimension;
pub mod donnees;
pub mod grandeur;
pub mod medecine;
pub mod physique;
pub mod unite;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::ast::BinOp;
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{Value, Verrou as _};
pub use grandeur::Grandeur;

/// Valeur scientifique (toujours derrière un `Arc`, dans `Value::Science`).
#[derive(Debug)]
pub enum Valeur {
    Grandeur(Grandeur),
    /// Élément chimique (numéro atomique).
    Element(u8),
    /// Nucléide (noyau atomique, éventuellement isomère).
    Noyau(chimie::nucleaire::Noyau),
    /// Espèce chimique : molécule, ion, solide ionique (`H2O`, `SO4^2-`).
    Espece(chimie::formule::Formule),
    /// Équation de réaction (`2 H2 + O2 -> 2 H2O`).
    Reaction(chimie::reaction::Reaction),
    /// Simulation de corps (`simulation({…})`), partagée et modifiable.
    Simulation(std::sync::Arc<std::sync::Mutex<physique::simulation::Simulation>>),
    /// Corps d'une simulation (son numéro).
    Corps(std::sync::Arc<std::sync::Mutex<physique::simulation::Simulation>>, usize),
    /// Séquence biologique : ADN, ARN ou protéine.
    Sequence(biologie::sequence::Sequence),
    /// Tableau de mesures (colonnes avec unités et incertitudes), modifiable.
    Tableau(Arc<std::sync::Mutex<donnees::tableau::Tableau>>),
    /// Résultat d'un ajustement de modèle.
    Ajustement(Box<donnees::Ajustement>),
    /// Port série ouvert (réel ou simulé).
    Port(Arc<capteurs::appareil::PortFari>),
    /// Carte Arduino pilotée en Firmata (réelle ou simulée).
    Carte(Arc<capteurs::appareil::CarteFari>),
}

pub fn err(m: impl Into<String>) -> FariError {
    FariError::new(m)
}

/// Minuscules, sans accents, `-`/`_`/espaces → `_`.
pub fn normaliser(s: &str) -> String {
    normaliser_espaces(s).replace(' ', "_")
}

/// Minuscules, sans accents, tirets et apostrophes → espace, espaces simples.
pub fn normaliser_espaces(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' => r.push('a'),
            'é' | 'è' | 'ê' | 'ë' => r.push('e'),
            'î' | 'ï' | 'í' => r.push('i'),
            'ô' | 'ö' | 'ó' => r.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => r.push('u'),
            'ç' => r.push('c'),
            'œ' => r.push_str("oe"),
            'æ' => r.push_str("ae"),
            '-' | '_' | '\'' | '’' => r.push(' '),
            c => r.push(c),
        }
    }
    r.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ─── Valeurs ─────────────────────────────────────────────────────────────

/// Grandeur → valeur Fari : un nombre sans unité ni incertitude redevient
/// un réel.
pub fn g_v(g: Grandeur) -> Value {
    if g.unite.est_vide() && g.inc.is_empty() && g.chiffres.is_none() {
        return Value::Float(g.v);
    }
    Value::Science(Arc::new(Valeur::Grandeur(g)))
}

/// Comme `g_v`, mais garde toujours la grandeur (`grandeur(5, "")`).
pub fn g_toujours(g: Grandeur) -> Value {
    Value::Science(Arc::new(Valeur::Grandeur(g)))
}

/// Grandeur d'une valeur Fari : nombre (sans unité) ou grandeur.
pub fn en_grandeur(v: &Value) -> Option<Grandeur> {
    match v {
        Value::Science(s) => match &**s {
            Valeur::Grandeur(g) => Some(g.clone()),
            _ => None,
        },
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) => v.to_number().map(Grandeur::nombre),
        Value::Sym(_) => v.to_number().map(Grandeur::nombre),
        _ => None,
    }
}

pub fn est_grandeur(v: &Value) -> bool {
    matches!(v, Value::Science(s) if matches!(**s, Valeur::Grandeur(_)))
}

pub fn type_nom(x: &Valeur) -> &'static str {
    match x {
        Valeur::Grandeur(g) if !g.inc.is_empty() => "mesure",
        Valeur::Grandeur(_) => "grandeur",
        Valeur::Element(_) => "élément",
        Valeur::Noyau(_) => "nucléide",
        Valeur::Espece(_) => "espèce",
        Valeur::Reaction(_) => "réaction",
        Valeur::Simulation(_) => "simulation",
        Valeur::Corps(..) => "corps",
        Valeur::Sequence(_) => "séquence",
        Valeur::Tableau(_) => "tableau",
        Valeur::Ajustement(_) => "ajustement",
        Valeur::Port(_) => "port série",
        Valeur::Carte(_) => "carte",
    }
}

pub fn afficher(x: &Valeur) -> String {
    match x {
        Valeur::Grandeur(g) => g.afficher(),
        Valeur::Simulation(_) | Valeur::Corps(..) => physique::api::afficher(x),
        Valeur::Sequence(s) => biologie::api::afficher(s),
        Valeur::Tableau(t) => donnees::api::afficher_tableau(t),
        Valeur::Ajustement(a) => donnees::api::afficher_ajustement(a),
        Valeur::Port(p) => capteurs::api::afficher_port(p),
        Valeur::Carte(c) => capteurs::api::afficher_carte(c),
        autre => chimie::api::afficher(autre),
    }
}

/// `t["x"]`, `t[3]`, `aj["a"]`.
pub fn indexer(x: &Valeur, idx: &Value) -> FariResult<Value> {
    match x {
        Valeur::Tableau(t) => donnees::api::indexer_tableau(t, idx),
        Valeur::Ajustement(a) => donnees::api::indexer_ajustement(a, idx),
        autre => Err(err(format!("un(e) {} n'est pas indexable", type_nom(autre)))),
    }
}

/// `t["v"] <- valeurs`.
pub fn indexer_poser(x: &Valeur, idx: &Value, v: Value) -> FariResult<()> {
    match x {
        Valeur::Tableau(t) => donnees::api::poser_tableau(t, idx, v),
        autre => Err(err(format!("un(e) {} ne se modifie pas par indice", type_nom(autre)))),
    }
}

/// `por cadhuna ligne in t`.
pub fn parcourir(x: &Valeur) -> FariResult<Vec<Value>> {
    match x {
        Valeur::Tableau(t) => Ok(donnees::api::parcourir_tableau(t)),
        autre => Err(err(format!("un(e) {} n'est pas itérable", type_nom(autre)))),
    }
}

/// Copie profonde (`copie(t)`) : un tableau copié se modifie à part.
pub fn copie(x: &Arc<Valeur>) -> Value {
    match &**x {
        Valeur::Tableau(t) => donnees::api::copier_tableau(t),
        _ => Value::Science(x.clone()),
    }
}

pub fn verite(x: &Valeur) -> bool {
    match x {
        Valeur::Grandeur(g) => g.v != 0.0,
        _ => true,
    }
}

/// Nombre ordinaire d'une grandeur sans dimension (pour les fonctions qui
/// attendent un nombre) ; `None` sinon.
pub fn en_nombre(x: &Valeur) -> Option<f64> {
    match x {
        Valeur::Grandeur(g) => grandeur::sans_unite(g).ok().map(|g| g.v),
        _ => None,
    }
}

// ─── Opérateurs ──────────────────────────────────────────────────────────

fn situer(r: grandeur::R<Grandeur>) -> FariResult<Value> {
    r.map(g_v).map_err(err)
}

/// Opération où l'un des deux opérandes au moins est une valeur
/// scientifique ; `None` si elle ne relève pas de ce module.
pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    if !matches!(a, Value::Science(_)) && !matches!(b, Value::Science(_)) {
        return None;
    }
    if let Some(r) = chimie::api::operer(op, a, b) {
        return Some(r);
    }
    let (x, y) = (en_grandeur(a)?, en_grandeur(b)?);
    Some(match op {
        BinOp::Add => situer(grandeur::ajouter(&x, &y, 1.0)),
        BinOp::Sub => situer(grandeur::ajouter(&x, &y, -1.0)),
        BinOp::Mul | BinOp::Croix => situer(grandeur::multiplier(&x, &y)),
        BinOp::Div => situer(grandeur::diviser(&x, &y)),
        BinOp::Pow => situer(grandeur::puissance_mesure(&x, &y)),
        BinOp::FloorDiv | BinOp::Mod => {
            // a // b : combien de fois b dans a ; a % b : ce qui reste.
            let q = match grandeur::diviser(&x, &y).and_then(|q| grandeur::sans_unite(&q)) {
                Ok(q) => q.v.floor(),
                Err(e) => return Some(Err(err(e))),
            };
            if *op == BinOp::FloorDiv {
                return Some(Ok(Value::Int(q as i64)));
            }
            situer(grandeur::multiplier(&y, &Grandeur::nombre(q)).and_then(|p| grandeur::ajouter(&x, &p, -1.0)))
        }
        _ => return None,
    })
}

pub fn oppose(x: &Valeur) -> FariResult<Value> {
    match x {
        Valeur::Grandeur(g) => Ok(g_v(grandeur::oppose(g))),
        Valeur::Reaction(r) => Ok(Value::Science(Arc::new(Valeur::Reaction(r.inverse())))),
        autre => Err(err(format!("opposé d'un(e) {} impossible", type_nom(autre)))),
    }
}

/// `a == b` : mêmes dimensions et même valeur une fois converties.
pub fn egal(a: &Value, b: &Value) -> Option<bool> {
    if !matches!(a, Value::Science(_)) && !matches!(b, Value::Science(_)) {
        return None;
    }
    if let (Value::Science(x), Value::Science(y)) = (a, b) {
        match (&**x, &**y) {
            (Valeur::Simulation(p), Valeur::Simulation(q)) => return Some(Arc::ptr_eq(p, q)),
            (Valeur::Corps(p, i), Valeur::Corps(q, j)) => return Some(Arc::ptr_eq(p, q) && i == j),
            (Valeur::Sequence(p), Valeur::Sequence(q)) => return Some(p.genre == q.genre && p.residus == q.residus),
            (Valeur::Tableau(p), Valeur::Tableau(q)) => return Some(Arc::ptr_eq(p, q)),
            (Valeur::Ajustement(p), Valeur::Ajustement(q)) => return Some(std::ptr::eq(&**p, &**q)),
            (Valeur::Port(p), Valeur::Port(q)) => return Some(Arc::ptr_eq(p, q)),
            (Valeur::Carte(p), Valeur::Carte(q)) => return Some(Arc::ptr_eq(p, q)),
            _ => {}
        }
    }
    if let Some(r) = chimie::api::egal(a, b) {
        return Some(r);
    }
    match (en_grandeur(a), en_grandeur(b)) {
        (Some(x), Some(y)) => Some(grandeur::egales(&x, &y)),
        _ => Some(false),
    }
}

pub fn inferieur(a: &Value, b: &Value) -> Option<FariResult<bool>> {
    if !matches!(a, Value::Science(_)) && !matches!(b, Value::Science(_)) {
        return None;
    }
    Some(match (en_grandeur(a), en_grandeur(b)) {
        (Some(x), Some(y)) => grandeur::comparer(&x, &y).map(|o| o == Ordering::Less).map_err(err),
        _ => Err(err(format!("comparaison '<' impossible entre {} et {}", a.type_name(), b.type_name()))),
    })
}

/// `g.valeur`, `g.unite`, `g.incertitude`…
pub fn attribut(x: &Valeur, nom: &str) -> FariResult<Value> {
    match x {
        Valeur::Grandeur(g) => api::attribut(g, nom),
        Valeur::Simulation(_) | Valeur::Corps(..) => physique::api::attribut(x, nom),
        Valeur::Sequence(s) => biologie::api::attribut(s, nom),
        Valeur::Tableau(t) => donnees::api::attribut_tableau(t, nom),
        Valeur::Ajustement(a) => donnees::api::attribut_ajustement(a, nom),
        Valeur::Port(p) => capteurs::api::attribut_port(p, nom),
        Valeur::Carte(c) => capteurs::api::attribut_carte(c, nom),
        autre => chimie::api::attribut(autre, nom),
    }
}

// ─── Fonctions et méthodes ───────────────────────────────────────────────

pub(crate) type Api = fn(&mut Interpreter, &[Value]) -> FariResult<Value>;

/// Quand une fonction de ce module prend la main sur un nom existant.
#[derive(Clone, Copy)]
pub(crate) enum Quand {
    Toujours,
    /// Seulement si un argument (ou un élément d'une liste en argument) est
    /// une grandeur : `racine(16 m²)`, `moyenne([1 m, 2 m])`.
    AvecGrandeur,
    /// Sauf si le premier argument est une valeur musicale (`mesure(m)`
    /// est la mesure d'un morceau).
    PasMusique,
    /// Seulement si les arguments s'y prêtent (`pile("Zn2+/Zn", "Cu2+/Cu")`
    /// face à la pile, structure de données).
    Si(fn(&[Value]) -> bool),
}

/// Fonctions par nom ; un même nom peut servir à plusieurs volets
/// (`longueur` d'une séquence, d'un tableau) : la première entrée dont la
/// condition vaut pour les arguments prend la main.
fn table() -> &'static HashMap<&'static str, Vec<(Api, Quand)>> {
    static T: OnceLock<HashMap<&'static str, Vec<(Api, Quand)>>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t: HashMap<&'static str, Vec<(Api, Quand)>> = HashMap::new();
        let tables = api::TABLE.iter().chain(chimie::api::TABLE).chain(physique::api::TABLE).chain(biologie::api::TABLE).chain(medecine::api::TABLE).chain(astronomie::api::TABLE).chain(donnees::api::TABLE).chain(capteurs::api::TABLE);
        for (noms, f, q) in tables {
            for n in *noms {
                let e = t.entry(*n).or_default();
                // Une entrée sans condition remplace les précédentes (comme avant).
                if matches!(q, Quand::Toujours) {
                    e.retain(|(_, x)| !matches!(x, Quand::Toujours));
                }
                e.push((*f, *q));
            }
        }
        // Les entrées conditionnelles d'abord, celle qui vaut toujours en dernier.
        for e in t.values_mut() {
            e.sort_by_key(|(_, q)| matches!(q, Quand::Toujours));
        }
        t
    })
}

fn prend(quand: &Quand, args: &[Value]) -> bool {
    match quand {
        Quand::Toujours => true,
        Quand::AvecGrandeur => contient_grandeur(args),
        Quand::PasMusique => !matches!(args.first(), Some(Value::Musique(_))),
        Quand::Si(f) => f(args),
    }
}

pub fn contient_grandeur(args: &[Value]) -> bool {
    args.iter().any(|a| match a {
        Value::Science(_) => est_grandeur(a),
        Value::List(l) => l.0.verrou().iter().any(est_grandeur),
        _ => false,
    })
}

/// Appel d'une fonction scientifique : `None` si ce module ne la prend pas.
pub fn intercepter(interp: &mut Interpreter, nom: &str, args: &[Value], line: usize) -> Option<FariResult<Value>> {
    let (f, _) = table().get(nom)?.iter().find(|(_, q)| prend(q, args))?;
    Some(f(interp, args).map_err(|e| situer_err(e, nom, line)))
}

fn situer_err(mut e: FariError, nom: &str, line: usize) -> FariError {
    if e.line.is_none() && line > 0 {
        e.line = Some(line);
    }
    let public = nom.chars().all(|c| c.is_alphanumeric() || c == '_');
    if public && !e.message.starts_with(nom) && !e.message.contains(" : ") {
        e.message = format!("{nom} : {}", e.message);
    }
    e
}

/// Méthode sur une valeur scientifique : `x.f(a, b)` vaut `f(x, a, b)`.
pub fn methode(interp: &mut Interpreter, obj: Value, nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom_fn = match nom {
        "en" | "convertir_en" | "vers" => "convertir",
        "si" => "en_si",
        "copie" | "copier" | "clone" => return Ok(match &obj {
            Value::Science(s) => copie(s),
            autre => autre.clone(),
        }),
        "texte" | "en_texte" => return Ok(Value::Str(obj.to_display())),
        "arrondi" => "arrondir",
        "chiffres" => "chiffres_significatifs",
        autre => autre,
    };
    let mut tous = vec![obj.clone()];
    tous.extend(args);
    if let Some(e) = table().get(nom_fn) {
        let (f, _) = e.iter().find(|(_, q)| prend(q, &tous)).unwrap_or(&e[0]);
        return f(interp, &tous).map_err(|e| situer_err(e, nom_fn, line));
    }
    let proposition = crate::error::suggest(nom, table().keys().copied().filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_')));
    let mut e = FariError::at(format!("Méthode '.{nom}()' indisponible sur '{}'.", obj.type_name()), line);
    if let Some(p) = proposition {
        e = e.with_hint(format!(".{p}()"));
    }
    Err(e)
}

/// Noms des fonctions scientifiques (complétion, `noms()` des prédéfinies).
pub fn noms() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = table()
        .iter()
        .filter(|(n, e)| e.iter().any(|(_, q)| !matches!(q, Quand::AvecGrandeur | Quand::Si(_))) && n.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .map(|(n, _)| *n)
        .collect();
    v.sort_unstable();
    v
}
