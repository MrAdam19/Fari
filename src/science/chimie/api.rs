//! Fonctions Fari de la chimie : éléments, nucléides et radioactivité,
//! espèces et quantités de matière, réactions (équilibrage, avancement,
//! thermochimie), solutions (pH, titrages, solubilité), oxydoréduction,
//! cinétique.

use std::sync::Arc;

use indexmap::IndexMap;
use num_traits::{ToPrimitive, Zero};

use super::formule::{self, Etat, Formule};
use super::nucleaire::{self, Noyau};
use super::reaction::{self, Coef, Reaction};
use super::{acidobase, element, noms, redox, smiles, thermo};
use crate::ast::BinOp;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::{opt, options, verifier_options, Noms};
use crate::science::dimension::Dim;
use crate::science::grandeur::{self, fmt_nombre, Grandeur};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_toujours, g_v, normaliser, Api, Quand, Valeur};
use crate::value::{FariDict, FariList, Value, Verrou as _};

use Quand::{Si, Toujours};

/// Constante d'Avogadro (mol⁻¹), exacte depuis 2019.
pub const NA: f64 = 6.022_140_76e23;

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Éléments
    (&["element", "élément"], element_f, Toujours),
    (&["elements", "éléments"], elements_f, Toujours),
    (&["tableau_periodique", "tableau_périodique"], tableau_periodique, Toujours),
    (&["configuration_electronique", "configuration_électronique"], configuration_electronique, Toujours),
    (&["fiche"], fiche, Toujours),
    // Nucléides, radioactivité
    (&["nucleide", "nucléide", "isotope"], nucleide_f, Toujours),
    (&["isotopes"], isotopes, Toujours),
    (&["demi_vie"], demi_vie, Toujours),
    (&["desintegration", "désintégration"], desintegration, Toujours),
    (&["chaine_desintegration", "chaîne_désintégration"], chaine_desintegration, Toujours),
    (&["energie_liaison", "énergie_liaison"], energie_liaison, Toujours),
    (&["energie_liaison_par_nucleon", "énergie_liaison_par_nucléon"], energie_liaison_par_nucleon, Toujours),
    (&["constante_radioactive"], constante_radioactive, Toujours),
    (&["decroissance", "décroissance"], decroissance, Toujours),
    (&["activite", "activité"], activite, Toujours),
    (&["datation"], datation, Toujours),
    // Espèces, quantités
    (&["espece", "espèce", "formule", "molecule", "molécule"], espece_f, Toujours),
    (&["smiles"], smiles_f, Toujours),
    (&["nom"], nom_f, Toujours),
    (&["masse_molaire"], masse_molaire, Toujours),
    (&["composition"], composition, Toujours),
    (&["composition_massique"], composition_massique, Toujours),
    (&["formule_brute"], formule_brute, Toujours),
    (&["formule_empirique"], formule_empirique, Toujours),
    (&["insaturations"], insaturations, Toujours),
    (&["nombres_oxydation", "nombre_oxydation"], nombres_oxydation, Toujours),
    (&["quantite", "quantité", "quantite_matiere", "quantité_matière"], quantite, Toujours),
    (&["masse"], masse, Toujours),
    (&["nombre_entites", "nombre_entités"], nombre_entites, Toujours),
    (&["concentration"], concentration, Toujours),
    (&["concentration_massique"], concentration_massique, Toujours),
    (&["dilution"], dilution, Toujours),
    (&["facteur_dilution"], facteur_dilution, Toujours),
    (&["preparer", "préparer", "preparer_solution", "préparer_solution"], preparer, Toujours),
    (&["gaz_parfait"], gaz_parfait, Toujours),
    (&["volume_molaire"], volume_molaire, Toujours),
    // Réactions
    (&["reaction", "réaction", "equation_chimique", "équation_chimique"], reaction_f, Toujours),
    (&["equilibrer", "équilibrer"], equilibrer, Toujours),
    (&["est_equilibree", "est_équilibrée"], est_equilibree, Toujours),
    (&["avancement"], avancement, Toujours),
    (&["tableau_avancement"], tableau_avancement, Toujours),
    (&["rendement"], rendement, Toujours),
    // Thermochimie
    (&["enthalpie_formation"], enthalpie_formation, Toujours),
    (&["entropie_molaire", "entropie_standard"], entropie_molaire, Toujours),
    (&["enthalpie_libre_formation"], enthalpie_libre_formation, Toujours),
    (&["reaction_formation", "réaction_formation"], reaction_formation, Toujours),
    (&["enthalpie_reaction", "enthalpie_réaction"], enthalpie_reaction, Toujours),
    (&["entropie_reaction", "entropie_réaction"], entropie_reaction, Toujours),
    (&["enthalpie_libre_reaction", "enthalpie_libre_réaction"], enthalpie_libre_reaction, Toujours),
    (&["constante_equilibre", "constante_équilibre"], constante_equilibre, Toujours),
    (&["temperature_inversion", "température_inversion"], temperature_inversion, Toujours),
    (&["quotient_reaction", "quotient_réaction"], quotient_reaction, Toujours),
    (&["sens_evolution", "sens_évolution"], sens_evolution, Toujours),
    // Acides et bases
    (&["ph", "pH"], ph, Toujours),
    (&["poh", "pOH"], poh, Toujours),
    (&["concentration_h3o", "h3o"], concentration_h3o, Toujours),
    (&["concentration_oh"], concentration_oh, Toujours),
    (&["pka", "pKa"], pka, Toujours),
    (&["ka", "Ka"], ka, Toujours),
    (&["pkb", "pKb"], pkb, Toujours),
    (&["distribution"], distribution, Toujours),
    (&["predominance", "prédominance", "espece_predominante", "espèce_prédominante"], predominance, Toujours),
    (&["diagramme_predominance", "diagramme_prédominance"], diagramme_predominance, Toujours),
    (&["titrage"], titrage, Toujours),
    (&["indicateurs"], indicateurs, Toujours),
    (&["indicateur"], indicateur, Toujours),
    // Solubilité
    (&["ksp", "Ks", "produit_solubilite", "produit_solubilité"], ksp, Toujours),
    (&["solubilite", "solubilité"], solubilite, Toujours),
    (&["precipite", "précipite", "precipitation", "précipitation"], precipite, Toujours),
    // Oxydoréduction
    (&["couple"], couple_f, Toujours),
    (&["potentiel_standard"], potentiel_standard, Toujours),
    (&["potentiel"], potentiel, Toujours),
    (&["demi_equation", "demi_équation"], demi_equation, Toujours),
    (&["equation_redox", "équation_redox"], equation_redox, Toujours),
    (&["pile"], pile, Si(deux_couples)),
    (&["pile_electrochimique", "pile_électrochimique"], pile, Toujours),
    // Cinétique
    (&["cinetique", "cinétique"], cinetique, Toujours),
    (&["temps_demi_reaction", "temps_demi_réaction"], temps_demi_reaction, Toujours),
    (&["arrhenius"], arrhenius, Toujours),
    (&["energie_activation", "énergie_activation"], energie_activation, Toujours),
    (&["ordre_reaction", "ordre_réaction"], ordre_reaction, Toujours),
];

fn deux_couples(a: &[Value]) -> bool {
    matches!(a, [Value::Str(x), Value::Str(y), ..] if x.contains('/') && y.contains('/'))
}

// ─── Valeurs ─────────────────────────────────────────────────────────────

fn sci(v: Valeur) -> Value {
    Value::Science(Arc::new(v))
}

pub fn v_espece(f: Formule) -> Value {
    sci(Valeur::Espece(f))
}

pub fn v_reaction(r: Reaction) -> Value {
    sci(Valeur::Reaction(r))
}

fn v_element(z: u8) -> Value {
    sci(Valeur::Element(z))
}

fn v_noyau(n: Noyau) -> Value {
    sci(Valeur::Noyau(n))
}

fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

fn gr(v: f64, unite: &str) -> Grandeur {
    Grandeur::new(v, u(unite))
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(Arc::new(std::sync::Mutex::new(v))))
}

fn dict(paires: Vec<(String, Value)>) -> Value {
    Value::Dict(FariDict(Arc::new(std::sync::Mutex::new(paires.into_iter().collect()))))
}

fn texte(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

fn r<T>(x: Result<T, String>) -> FariResult<T> {
    x.map_err(err)
}

/// Nombre ou fraction exacte.
fn v_coef(c: Coef) -> Value {
    if c.is_integer() {
        Value::Int(*c.numer())
    } else {
        Value::Fraction(Arc::new(num_rational::BigRational::new((*c.numer()).into(), (*c.denom()).into())))
    }
}

/// Écriture à taper au clavier, pour les clés des dictionnaires :
/// `CO₂` → `CO2`, `SO₄²⁻` → `SO4^2-`, `NH₄⁺` → `NH4^+`.
pub fn cle_ascii(ecriture: &str) -> String {
    let fin: String = ecriture.chars().rev().take_while(|c| "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻".contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
    let corps = &ecriture[..ecriture.len() - fin.len()];
    let mut s: String = corps.chars().map(|c| match "₀₁₂₃₄₅₆₇₈₉".chars().position(|x| x == c) {
        Some(i) => char::from(b'0' + i as u8),
        None => c,
    }).collect();
    if !fin.is_empty() {
        s.push('^');
        for c in fin.chars() {
            s.push(match c {
                '⁺' => '+',
                '⁻' => '-',
                c => char::from(b'0' + "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|x| x == c).unwrap_or(0) as u8),
            });
        }
    }
    s
}

fn arrondi(x: f64, decimales: i32) -> f64 {
    let k = 10f64.powi(decimales);
    (x * k).round() / k
}

pub fn afficher(x: &Valeur) -> String {
    match x {
        Valeur::Element(z) => element::par_z(*z as u32).map_or("?".into(), |e| format!("{} ({}, Z = {})", e.sym, e.nom, e.z)),
        Valeur::Noyau(n) => nucleaire::ecrire(*n, false),
        Valeur::Espece(f) => f.afficher(),
        Valeur::Reaction(r) => r.afficher(),
        Valeur::Grandeur(g) => g.afficher(),
        _ => String::new(),
    }
}

/// `r1 + r2`, `r1 - r2`, `2 * r`, `r / 2` : combinaisons de réactions.
pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    let rx = |v: &Value| match v {
        Value::Science(s) => match &**s {
            Valeur::Reaction(r) => Some(r.clone()),
            _ => None,
        },
        _ => None,
    };
    let chimique = |v: &Value| matches!(v, Value::Science(s) if !matches!(**s, Valeur::Grandeur(_)));
    if !chimique(a) && !chimique(b) {
        return None;
    }
    let coef = |v: &Value| -> Option<Coef> {
        match v {
            Value::Int(n) => Some(Coef::from_integer(*n)),
            Value::Fraction(q) => Some(Coef::new(q.numer().to_i64()?, q.denom().to_i64()?)),
            Value::Float(x) if (x * 1e6).fract() == 0.0 => Some(Coef::new((x * 1e6) as i64, 1_000_000)),
            _ => None,
        }
    };
    // Texte et autres valeurs : opérations ordinaires (`"…" + r` dans un
    // texte interpolé).
    let autre = |v: &Value| !chimique(v) && coef(v).is_none() && !matches!(v, Value::Float(_));
    if autre(a) || autre(b) {
        return None;
    }
    let un = Coef::from_integer(1);
    Some(match (op, rx(a), rx(b)) {
        (BinOp::Add, Some(x), Some(y)) => Ok(v_reaction(reaction::combiner(&[(un, &x), (un, &y)]))),
        (BinOp::Sub, Some(x), Some(y)) => Ok(v_reaction(reaction::combiner(&[(un, &x), (-un, &y)]))),
        (BinOp::Mul, Some(x), None) => match coef(b) {
            Some(k) => Ok(v_reaction(x.multiplier(k))),
            None => Err(err("une réaction se multiplie par un nombre")),
        },
        (BinOp::Mul, None, Some(y)) => match coef(a) {
            Some(k) => Ok(v_reaction(y.multiplier(k))),
            None => Err(err("une réaction se multiplie par un nombre")),
        },
        (BinOp::Div, Some(x), None) => match coef(b) {
            Some(k) if !k.is_zero() => Ok(v_reaction(x.multiplier(un / k))),
            _ => Err(err("une réaction se divise par un nombre non nul")),
        },
        _ => Err(err(format!("opération impossible entre {} et {}", a.type_name(), b.type_name()))),
    })
}

pub fn egal(a: &Value, b: &Value) -> Option<bool> {
    let (Value::Science(x), Value::Science(y)) = (a, b) else {
        return match (a, b) {
            (Value::Science(x), _) | (_, Value::Science(x)) if !matches!(**x, Valeur::Grandeur(_)) => Some(false),
            _ => None,
        };
    };
    Some(match (&**x, &**y) {
        (Valeur::Grandeur(_), Valeur::Grandeur(_)) => return None,
        (Valeur::Element(p), Valeur::Element(q)) => p == q,
        (Valeur::Noyau(p), Valeur::Noyau(q)) => p == q,
        (Valeur::Espece(p), Valeur::Espece(q)) => p == q,
        (Valeur::Reaction(p), Valeur::Reaction(q)) => {
            let d = reaction::combiner(&[(Coef::from_integer(1), p), (Coef::from_integer(-1), q)]);
            d.reactifs.is_empty() && d.produits.is_empty()
        }
        _ => false,
    })
}

// ─── Arguments ───────────────────────────────────────────────────────────

fn nommer(i: usize) -> &'static str {
    ["premier", "deuxième", "troisième", "quatrième", "cinquième", "sixième"].get(i).copied().unwrap_or("dernier")
}

fn manque(quoi: &str, i: usize) -> crate::error::FariError {
    err(format!("{quoi} : {} argument manquant", nommer(i)))
}

/// Espèce donnée par un texte : nom (« eau », « sulfate de fer(III) »),
/// élément (« fer »), ou formule (« H2SO4 », « Fe3+ », « H2O(l) »).
pub fn espece_texte(s: &str) -> Result<Formule, String> {
    let (corps, etat) = formule::separer_etat(s);
    if let Some(f) = noms::formule_de(corps) {
        return formule::lire(&f).map(|x| x.avec_etat(etat.or(x.etat)));
    }
    let n = normaliser(corps);
    if let Some(e) = element::ELEMENTS.iter().find(|e| normaliser(e.nom) == n || normaliser(e.nom_en) == n) {
        return formule::lire(e.sym).map(|x| x.avec_etat(etat));
    }
    if let Some(p) = noms::precisions(corps) {
        return Err(format!("« {corps} » : précisez le nombre d'oxydation du métal : {}", p.iter().map(|x| format!("« {x} »")).collect::<Vec<_>>().join(" ou ")));
    }
    formule::lire(s).map_err(|e| {
        let tous = noms::COMPOSES.iter().flat_map(|(_, n)| n.iter().copied());
        match crate::error::suggest(&crate::science::normaliser_espaces(corps), tous) {
            Some(p) if corps.chars().next().is_some_and(char::is_lowercase) => format!("« {s} » : ni formule ni nom connus (vouliez-vous dire « {p} » ?)"),
            _ => e,
        }
    })
}

fn espece_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Formule> {
    match a.get(i) {
        Some(Value::Science(s)) => match &**s {
            Valeur::Espece(f) => Ok(f.clone()),
            Valeur::Element(z) => r(formule::lire(element::par_z(*z as u32).map_or("?", |e| e.sym))),
            // Une séquence biologique : la formule de la molécule.
            Valeur::Sequence(q) => r(crate::science::biologie::sequence::formule(q).and_then(|f| formule::lire(&f))).map_err(|e| err(format!("{quoi} : {}", e.message))),
            autre => Err(err(format!("{quoi} : espèce chimique attendue, pas {}", crate::science::type_nom(autre)))),
        },
        Some(Value::Str(s)) => r(espece_texte(s)).map_err(|e| err(format!("{quoi} : {}", e.message))),
        Some(v) => Err(err(format!("{quoi} : espèce chimique attendue (texte comme \"H2O\" ou \"eau\"), pas {}", v.type_name()))),
        None => Err(manque(quoi, i)),
    }
}

fn reaction_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Reaction> {
    match a.get(i) {
        Some(Value::Science(s)) => match &**s {
            Valeur::Reaction(x) => Ok(x.clone()),
            autre => Err(err(format!("{quoi} : réaction attendue, pas {}", crate::science::type_nom(autre)))),
        },
        Some(Value::Str(s)) => r(reaction::lire(s)).map_err(|e| err(format!("{quoi} : {}", e.message))),
        Some(v) => Err(err(format!("{quoi} : réaction attendue (texte comme \"H2 + O2 -> H2O\"), pas {}", v.type_name()))),
        None => Err(manque(quoi, i)),
    }
}

fn element_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<element::Element> {
    let introuvable = |t: &str| {
        let mut e = err(format!("{quoi} : élément « {t} » inconnu"));
        if let Some(p) = element::proposer(t) {
            e = e.with_hint(p);
        }
        e
    };
    match a.get(i) {
        Some(Value::Int(z)) => element::par_z(*z as u32).ok_or_else(|| err(format!("{quoi} : il n'y a pas d'élément de numéro atomique {z} (1 à 118)"))),
        Some(Value::Str(s)) => element::trouver(s).ok_or_else(|| introuvable(s)),
        Some(Value::Science(s)) => match &**s {
            Valeur::Element(z) => element::par_z(*z as u32).ok_or_else(|| err("élément")),
            Valeur::Noyau(n) => element::par_z(n.z as u32).ok_or_else(|| err("élément")),
            Valeur::Espece(f) if f.par_element().len() == 1 => element::par_z(*f.par_element().keys().next().unwrap_or(&0) as u32).ok_or_else(|| err("élément")),
            autre => Err(err(format!("{quoi} : élément attendu, pas {}", crate::science::type_nom(autre)))),
        },
        Some(v) => Err(err(format!("{quoi} : élément attendu (symbole, nom ou numéro atomique), pas {}", v.type_name()))),
        None => Err(manque(quoi, i)),
    }
}

fn noyau_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Noyau> {
    match a.get(i) {
        Some(Value::Science(s)) => match &**s {
            Valeur::Noyau(n) => Ok(*n),
            autre => Err(err(format!("{quoi} : nucléide attendu, pas {}", crate::science::type_nom(autre)))),
        },
        Some(Value::Str(s)) => {
            let n = nucleaire::lire(s).ok_or_else(|| err(format!("{quoi} : « {s} » n'est pas un nucléide (écrivez \"C-14\", \"U-235\" ou \"Tc-99m\")")))?;
            if !nucleaire::existe(n) {
                return Err(err(format!("{quoi} : le nucléide {} n'existe pas", nucleaire::ecrire(n, false))));
            }
            Ok(n)
        }
        Some(v) => Err(err(format!("{quoi} : nucléide attendu (texte comme \"C-14\"), pas {}", v.type_name()))),
        None => Err(manque(quoi, i)),
    }
}

fn g_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(v) => en_grandeur(v).ok_or_else(|| err(format!("{quoi} : le {} argument doit être un nombre ou une grandeur, pas {}", nommer(i), v.type_name()))),
        None => Err(manque(quoi, i)),
    }
}

fn nombre_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<f64> {
    let g = g_arg(a, i, quoi)?;
    r(grandeur::sans_unite(&g)).map(|g| g.v)
}

/// Options : le dictionnaire en position `i` (s'il y en a un).
fn opts(a: &[Value], i: usize, quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    let o = options(a, i);
    verifier_options(&o, quoi, &[admises])?;
    Ok(o)
}

const INC: Noms = &[&["incertitude", "incertitudes"]];

fn avec_inc(o: &IndexMap<String, Value>) -> bool {
    opt(o, &["incertitude", "incertitudes"]).is_some_and(Value::is_truthy)
}

fn est_dim(g: &Grandeur, d: Dim) -> bool {
    g.dim() == d
}

const QUANTITE: Dim = Dim::de(0, 0, 0, 0, 0, 1, 0);
const MASSE: Dim = Dim::de(0, 1, 0, 0, 0, 0, 0);
const VOLUME: Dim = Dim::de(3, 0, 0, 0, 0, 0, 0);
const C_MOLAIRE: Dim = Dim::de(-3, 0, 0, 0, 0, 1, 0);
const C_MASSIQUE: Dim = Dim::de(-3, 1, 0, 0, 0, 0, 0);
const PRESSION: Dim = Dim::de(-1, 1, -2, 0, 0, 0, 0);
const TEMPERATURE: Dim = Dim::de(0, 0, 0, 0, 1, 0, 0);
const DUREE: Dim = Dim::de(0, 0, 1, 0, 0, 0, 0);
const MASSE_VOLUMIQUE: Dim = Dim::de(-3, 1, 0, 0, 0, 0, 0);

fn conv(g: &Grandeur, cible: &str) -> FariResult<Grandeur> {
    r(g.convertir(&u(cible)))
}

fn mul(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::multiplier(a, b))
}

fn div(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::diviser(a, b))
}

fn r_gaz() -> Grandeur {
    gr(thermo::R, "J/(K·mol)")
}

fn na() -> Grandeur {
    gr(NA, "mol⁻¹")
}

/// Grandeur en kelvins : `25 °C` → 298,15 K ; un nombre est en kelvins.
fn kelvins(g: &Grandeur, quoi: &str) -> FariResult<Grandeur> {
    if g.unite.est_vide() && g.dim().est_nulle() {
        return Ok(gr(g.v, "K"));
    }
    if !est_dim(g, TEMPERATURE) {
        return Err(err(format!("{quoi} : température attendue, pas {}", g.afficher())));
    }
    conv(g, "K")
}

// ─── Éléments ────────────────────────────────────────────────────────────

fn element_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(v_element(element_arg(a, 0, "element")?.z))
}

const FILTRES: Noms = &[&["famille"], &["groupe"], &["periode"], &["bloc"], &["etat"], &["metal", "metaux"]];

fn elements_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "elements", FILTRES)?;
    let mut v = Vec::new();
    for e in element::ELEMENTS.iter() {
        if let Some(f) = opt(&o, &["famille"]) {
            if !normaliser(e.famille).contains(&normaliser(&f.to_display())) {
                continue;
            }
        }
        if let Some(g) = opt(&o, &["groupe"]).and_then(Value::to_number) {
            if element::groupe(e.z).map(f64::from) != Some(g) {
                continue;
            }
        }
        if let Some(p) = opt(&o, &["periode"]).and_then(Value::to_number) {
            if f64::from(element::periode(e.z)) != p {
                continue;
            }
        }
        if let Some(b) = opt(&o, &["bloc"]) {
            if element::bloc(e.z).to_string() != b.to_display().to_lowercase() {
                continue;
            }
        }
        if let Some(x) = opt(&o, &["etat"]) {
            if !normaliser(e.etat).starts_with(&normaliser(&x.to_display())) {
                continue;
            }
        }
        if let Some(m) = opt(&o, &["metal", "metaux"]) {
            if element::est_metal(e) != m.is_truthy() {
                continue;
            }
        }
        v.push(v_element(e.z));
    }
    Ok(liste(v))
}

fn tableau_periodique(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    let mut grille = vec![vec![String::new(); 18]; 7];
    let mut f = [Vec::new(), Vec::new()];
    for e in element::ELEMENTS.iter() {
        match element::groupe(e.z) {
            Some(g) => grille[element::periode(e.z) as usize - 1][g as usize - 1] = e.sym.to_string(),
            None => f[if e.z < 90 { 0 } else { 1 }].push(e.sym.to_string()),
        }
    }
    let mut s = String::new();
    s.push_str((1..=18).map(|g| format!("{g:<3}")).collect::<String>().trim_end());
    s.push('\n');
    for (p, ligne) in grille.iter().enumerate() {
        let l: String = ligne.iter().map(|x| format!("{:<3}", if x.is_empty() { "·" } else { x })).collect();
        s.push_str(l.trim_end());
        s.push_str(&format!("   {}\n", p + 1));
    }
    s.push('\n');
    for (k, rangee) in f.iter().enumerate() {
        s.push_str(&format!("      {}", rangee.iter().map(|x| format!("{x:<3}")).collect::<String>().trim_end()));
        if k == 0 {
            s.push('\n');
        }
    }
    Ok(texte(s))
}

fn configuration_electronique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "configuration_electronique", &[&["complete", "complète", "developpee"]])?;
    // Atome ou ion : « Fe », « Fe3+ », 26, element("Fe").
    let (z, q) = match a.first() {
        Some(Value::Str(s)) if formule::lire(s).is_ok_and(|f| f.charge != 0) || element::trouver(s).is_none() => {
            let f = r(formule::lire(s))?;
            let pe = f.par_element();
            if pe.len() != 1 || pe.values().next() != Some(&1) {
                return Err(err("configuration_electronique : un atome ou un ion monoatomique est attendu"));
            }
            (*pe.keys().next().unwrap_or(&1), f.charge)
        }
        Some(Value::Science(s)) if matches!(&**s, Valeur::Espece(f) if f.charge != 0) => {
            let Valeur::Espece(f) = &**s else { unreachable!() };
            (*f.par_element().keys().next().unwrap_or(&1), f.charge)
        }
        _ => (element_arg(a, 0, "configuration_electronique")?.z, 0),
    };
    let c = r(element::configuration(z, q))?;
    let complete = opt(&o, &["complete", "complète", "developpee"]).is_some_and(Value::is_truthy);
    Ok(texte(if complete { element::ecrire(&c) } else { element::ecrire_abregee(&c, q == 0) }))
}

fn capitaliser(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn fiche(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = match a.first() {
        Some(Value::Science(s)) => match &**s {
            Valeur::Element(z) => return Ok(texte(fiche_element(element::par_z(*z as u32).ok_or_else(|| err("élément"))?))),
            Valeur::Noyau(n) => return fiche_noyau(*n).map(texte),
            Valeur::Espece(f) => return fiche_espece(f).map(texte),
            _ => return Err(err("fiche : élément, nucléide ou espèce attendu")),
        },
        Some(Value::Int(_)) => return Ok(texte(fiche_element(element_arg(a, 0, "fiche")?))),
        Some(Value::Str(s)) => s.clone(),
        _ => return Err(err("fiche : élément, nucléide ou espèce attendu")),
    };
    // Symbole exact, nom ou numéro d'élément (« CO » reste le monoxyde de carbone).
    let n = normaliser(&quoi);
    let el = element::par_symbole(quoi.trim())
        .or_else(|| element::ELEMENTS.iter().find(|e| normaliser(e.nom) == n || normaliser(e.nom_en) == n))
        .or_else(|| quoi.trim().parse::<u32>().ok().and_then(element::par_z));
    if let Some(e) = el {
        return Ok(texte(fiche_element(e)));
    }
    if let Some(n) = nucleaire::lire(&quoi).filter(|n| nucleaire::existe(*n)) {
        return fiche_noyau(n).map(texte);
    }
    fiche_espece(&espece_arg(a, 0, "fiche")?).map(texte)
}

fn fiche_element(e: element::Element) -> String {
    let mut s = format!("{} ({}) — numéro atomique {}\n", capitaliser(e.nom), e.sym, e.z);
    let masse = if e.radioactif { format!("{} g/mol (isotope le plus stable)", e.masse) } else { format!("{} g/mol", fmt_nombre(e.masse)) };
    s += &format!("  Masse molaire : {masse}\n");
    let groupe = element::groupe(e.z).map_or("rangée des lanthanides ou actinides".to_string(), |g| format!("groupe {g}"));
    s += &format!("  Place : période {}, {groupe}, bloc {} — {}\n", element::periode(e.z), element::bloc(e.z), e.famille);
    if let Ok(c) = element::configuration(e.z, 0) {
        s += &format!("  Configuration électronique : {}\n", element::ecrire_abregee(&c, true));
    }
    if let Some(x) = e.electronegativite {
        s += &format!("  Électronégativité (Pauling) : {}\n", fmt_nombre(x));
    }
    if let Some(x) = e.rayon {
        s += &format!("  Rayon atomique (van der Waals) : {} pm\n", fmt_nombre(x));
    }
    if let Some(x) = e.ionisation {
        s += &format!("  Énergie de première ionisation : {} eV\n", fmt_nombre(x));
    }
    if let Some(x) = e.affinite {
        s += &format!("  Affinité électronique : {} eV\n", fmt_nombre(x));
    }
    if !e.oxydation.is_empty() {
        let no: Vec<String> = e.oxydation.iter().map(|n| if *n > 0 { format!("+{n}") } else { n.to_string() }).collect();
        s += &format!("  Nombres d'oxydation : {}\n", no.join(", "));
    }
    let mut etat = format!("  État à 25 °C : {}", e.etat);
    if let Some(f) = e.fusion {
        etat += &format!(" ; fusion à {} K ({} °C)", fmt_nombre(f), fmt_nombre(arrondi(f - 273.15, 2)));
    }
    if let Some(b) = e.ebullition {
        etat += &format!(" ; ébullition à {} K ({} °C)", fmt_nombre(b), fmt_nombre(arrondi(b - 273.15, 2)));
    }
    s += &etat;
    s.push('\n');
    if let Some(m) = e.masse_volumique {
        s += &format!("  Masse volumique : {} g/cm³\n", fmt_nombre(m));
    }
    s += &format!("  Découverte : {}\n", if e.decouverte == 0 { "connu depuis l'Antiquité".to_string() } else { format!("en {}", e.decouverte) });
    let naturels: Vec<String> = element::isotopes(e.z).iter().filter(|n| n.abondance > 0.0).map(|n| format!("{} ({} %)", element::nom_nucleide(n.z, n.a), fmt_nombre(arrondi(n.abondance * 100.0, 6)))).collect();
    if !naturels.is_empty() {
        s += &format!("  Isotopes naturels : {}\n", naturels.join(", "));
    }
    s.trim_end().to_string()
}

fn fiche_noyau(n: Noyau) -> FariResult<String> {
    let mut s = format!("{} — {} : {} protons, {} neutrons\n", nucleaire::ecrire(n, false), nucleaire::nom(n), n.z, n.a as i32 - n.z as i32);
    if let Some(x) = element::nucleide(n.z, n.a) {
        s += &format!("  Masse atomique : {} u\n", fmt_nombre(x.masse));
        if x.abondance > 0.0 {
            s += &format!("  Abondance naturelle : {} %\n", fmt_nombre(arrondi(x.abondance * 100.0, 6)));
        }
        if n.iso == ' ' && n.a > 1 {
            let b = element::energie_liaison(x);
            s += &format!("  Énergie de liaison : {} MeV ({} MeV par nucléon)\n", fmt_nombre(arrondi(b, 3)), fmt_nombre(arrondi(b / n.a as f64, 4)));
        }
    }
    match nucleaire::donnees(n) {
        Some(d) if d.demi_vie.is_infinite() => s += "  Stable\n",
        Some(d) if d.demi_vie.is_nan() => s += "  Demi-vie inconnue\n",
        Some(d) => {
            let t = g_demi_vie(&d, false);
            s += &format!("  Demi-vie : {}{}\n", if d.borne.is_empty() { "" } else { d.borne }, t.afficher());
            let modes: Vec<String> = d.modes.iter().map(|m| {
                let p = if m.1.is_nan() { String::new() } else { format!(" ({}{} %)", m.2.replace('~', "≈ "), fmt_nombre(m.1)) };
                format!("{}{p}", nucleaire::nom_mode(m.0))
            }).collect();
            if !modes.is_empty() {
                s += &format!("  Désintégration : {}\n", modes.join(", "));
            }
            if let Some(m) = nucleaire::principal(n) {
                if let Some(eq) = nucleaire::equation(n, m) {
                    let q = nucleaire::energie(n, m).map_or(String::new(), |q| format!(" ({} MeV libérés)", fmt_nombre(arrondi(q, 4))));
                    s += &format!("  {eq}{q}\n");
                }
            }
        }
        None => {}
    }
    Ok(s.trim_end().to_string())
}

fn fiche_espece(f: &Formule) -> FariResult<String> {
    let nom = noms::nom(f).map_or(String::new(), |n| format!(" — {n}"));
    let mut s = format!("{}{nom}\n", f.afficher());
    if !f.est_electron() {
        s += &format!("  Formule brute : {}\n", f.brute());
        let m = masse_molaire_de(f, false)?;
        s += &format!("  Masse molaire : {}\n", m.afficher());
        let comp: Vec<String> = composition_massique_de(f)?.into_iter().map(|(sym, p)| format!("{sym} {} %", fmt_nombre(arrondi(p, 2)))).collect();
        s += &format!("  Composition massique : {}\n", comp.join(", "));
    }
    if let Ok((_, t)) = thermo::chercher(f) {
        let sv = t.s.map_or(String::new(), |(x, _)| format!(" ; S° = {} J/(K·mol)", fmt_nombre(x)));
        s += &format!("  {}({}) : ΔfH° = {} kJ/mol{sv}\n", f.ecriture, t.etat, fmt_nombre(t.dh.0));
    }
    if let Some((fi, j)) = acidobase::trouver(f) {
        let fam = &acidobase::FAMILLES[fi];
        let pk: Vec<String> = fam.pka.iter().map(|p| if *p <= acidobase::FORT { "acide fort".into() } else { fmt_nombre(*p) }).collect();
        s += &format!("  Acide-base : {} (pKa : {})\n", fam.noms[j], pk.join(", "));
    }
    if let Some(k) = acidobase::ksp(f) {
        s += &format!("  Produit de solubilité : Ks = {} à {} °C\n", fmt_nombre(k.5), fmt_nombre(k.6));
    }
    Ok(s.trim_end().to_string())
}

// ─── Nucléides ───────────────────────────────────────────────────────────

fn nucleide_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(v_noyau(noyau_arg(a, 0, "nucleide")?))
}

fn isotopes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "isotopes", &[&["tous"]])?;
    let e = element_arg(a, 0, "isotopes")?;
    let tous = opt(&o, &["tous"]).is_some_and(Value::is_truthy);
    let v = element::isotopes(e.z).iter().filter(|n| {
        if tous {
            return true;
        }
        let d = nucleaire::donnees(Noyau { z: n.z, a: n.a, iso: ' ' });
        n.abondance > 0.0 || d.as_ref().is_some_and(|d| d.demi_vie >= nucleaire::AN_NUBASE)
    }).map(|n| v_noyau(Noyau { z: n.z, a: n.a, iso: ' ' })).collect();
    Ok(liste(v))
}

/// Demi-vie dans une unité lisible (a, j, h, min, s, ms…).
fn g_demi_vie(d: &nucleaire::Donnees, inc: bool) -> Grandeur {
    let s = d.demi_vie;
    let (k, unite) = if s >= nucleaire::AN_NUBASE {
        (nucleaire::AN_NUBASE, "a")
    } else if s >= 86_400.0 {
        (86_400.0, "j")
    } else if s >= 3_600.0 {
        (3_600.0, "h")
    } else if s >= 60.0 {
        (60.0, "min")
    } else if s >= 1.0 {
        (1.0, "s")
    } else {
        [(1e-3, "ms"), (1e-6, "µs"), (1e-9, "ns"), (1e-12, "ps"), (1e-15, "fs"), (1e-18, "as"), (1e-21, "zs"), (1e-24, "ys")]
            .into_iter().find(|(k, _)| s >= *k).unwrap_or((1e-24, "ys"))
    };
    let mut g = Grandeur::new(arrondi_sig(s / k, 10), u(unite));
    if inc && d.incertitude > 0.0 {
        g.inc = vec![(grandeur::nouvelle_source(), d.incertitude / k)];
    }
    g
}

/// Arrondi à `n` chiffres significatifs (enlève le bruit des conversions).
fn arrondi_sig(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let e = x.abs().log10().floor() as i32;
    let k = 10f64.powi(n - 1 - e);
    (x * k).round() / k
}

fn donnees_instables(n: Noyau, quoi: &str) -> FariResult<nucleaire::Donnees> {
    let d = nucleaire::donnees(n).ok_or_else(|| err(format!("{quoi} : pas de données pour {}", nucleaire::ecrire(n, false))))?;
    if d.demi_vie.is_infinite() {
        return Err(err(format!("{quoi} : {} est stable", nucleaire::ecrire(n, false))));
    }
    if d.demi_vie.is_nan() {
        return Err(err(format!("{quoi} : demi-vie de {} inconnue", nucleaire::ecrire(n, false))));
    }
    Ok(d)
}

fn demi_vie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "demi_vie", INC)?;
    let n = noyau_arg(a, 0, "demi_vie")?;
    let d = donnees_instables(n, "demi_vie")?;
    Ok(g_toujours(g_demi_vie(&d, avec_inc(&o))))
}

fn desintegration(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "desintegration", &[&["mode"]])?;
    let n = noyau_arg(a, 0, "desintegration")?;
    let d = donnees_instables(n, "desintegration")?;
    let code = match opt(&o, &["mode"]) {
        Some(m) => {
            let m = m.to_display();
            let trouve = d.modes.iter().find(|x| x.0.eq_ignore_ascii_case(&m) || nucleaire::nom_mode(x.0) == m || normaliser(&nucleaire::nom_mode(x.0)) == normaliser(&m));
            trouve.map(|x| x.0).ok_or_else(|| err(format!("desintegration : {} ne se désintègre pas par « {m} »", nucleaire::ecrire(n, false))))?
        }
        None => nucleaire::principal(n).ok_or_else(|| err("desintegration : mode inconnu"))?,
    };
    let mut v = vec![("mode".to_string(), texte(nucleaire::nom_mode(code)))];
    let part = d.modes.iter().find(|m| m.0 == code).map(|m| m.1).unwrap_or(f64::NAN);
    if part.is_finite() {
        v.push(("proportion".into(), g_v(gr(part, "%"))));
    }
    if let Some(f) = nucleaire::fils(n, code) {
        v.push(("fils".into(), v_noyau(f)));
    }
    if let Some(eq) = nucleaire::equation(n, code) {
        v.push(("equation".into(), texte(eq)));
    }
    if let Some(q) = nucleaire::energie(n, code) {
        v.push(("energie".into(), g_toujours(gr(arrondi_sig(q, 8), "MeV"))));
    }
    Ok(dict(v))
}

fn chaine_desintegration(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = noyau_arg(a, 0, "chaine_desintegration")?;
    Ok(liste(nucleaire::chaine(n).into_iter().map(|(x, _)| v_noyau(x)).collect()))
}

fn liaison(a: &[Value], quoi: &str) -> FariResult<(f64, u16)> {
    let n = noyau_arg(a, 0, quoi)?;
    let x = element::nucleide(n.z, n.a).ok_or_else(|| err(format!("{quoi} : masse de {} inconnue", nucleaire::ecrire(n, false))))?;
    Ok((element::energie_liaison(x), n.a))
}

fn energie_liaison(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (b, _) = liaison(a, "energie_liaison")?;
    Ok(g_toujours(gr(arrondi_sig(b, 9), "MeV")))
}

fn energie_liaison_par_nucleon(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (b, n) = liaison(a, "energie_liaison_par_nucleon")?;
    Ok(g_toujours(gr(arrondi_sig(b / n as f64, 9), "MeV")))
}

/// Demi-vie : grandeur de durée, ou nucléide.
fn duree_ou_noyau(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    if let Some(Value::Str(_) | Value::Science(_)) = a.get(i) {
        if let Ok(n) = noyau_arg(a, i, quoi) {
            return Ok(g_demi_vie(&donnees_instables(n, quoi)?, false));
        }
    }
    let t = g_arg(a, i, quoi)?;
    if !est_dim(&t, DUREE) {
        return Err(err(format!("{quoi} : demi-vie attendue (durée ou nucléide), pas {}", t.afficher())));
    }
    Ok(t)
}

fn constante_radioactive(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = duree_ou_noyau(a, 0, "constante_radioactive")?;
    let l = div(&Grandeur::nombre(std::f64::consts::LN_2), &conv(&t, "s")?)?;
    Ok(g_v(conv(&l, "s⁻¹")?))
}

/// decroissance(N0, demi-vie ou nucléide, t) = N0 · 2^(−t/T).
fn decroissance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q0 = g_arg(a, 0, "decroissance")?;
    let t_demi = duree_ou_noyau(a, 1, "decroissance")?;
    let t = g_arg(a, 2, "decroissance")?;
    let x = r(grandeur::sans_unite(&div(&t, &t_demi)?))?;
    let f = r(grandeur::fonction(&x, |x| 2f64.powf(-x), |x| -std::f64::consts::LN_2 * 2f64.powf(-x)))?;
    Ok(g_v(mul(&q0, &f)?))
}

/// activite(N ou m, nucléide) = λ·N, en becquerels.
fn activite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = g_arg(a, 0, "activite")?;
    let n = noyau_arg(a, 1, "activite")?;
    let d = donnees_instables(n, "activite")?;
    let lambda = gr(std::f64::consts::LN_2 / d.demi_vie, "s⁻¹");
    let nombre = if est_dim(&x, MASSE) {
        let m_nuc = element::nucleide(n.z, n.a).map(|x| x.masse).ok_or_else(|| err("activite : masse du nucléide inconnue"))?;
        mul(&div(&x, &gr(m_nuc, "g/mol"))?, &na())?
    } else if est_dim(&x, QUANTITE) {
        mul(&x, &na())?
    } else if x.dim().est_nulle() {
        x
    } else {
        return Err(err(format!("activite : nombre de noyaux, quantité ou masse attendue, pas {}", x.afficher())));
    };
    Ok(g_v(conv(&mul(&nombre, &lambda)?, "Bq")?))
}

/// datation(N/N0, demi-vie ou nucléide) = T · log₂(N0/N).
fn datation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let rapport = g_arg(a, 0, "datation")?;
    let rp = r(grandeur::sans_unite(&rapport))?;
    if !(rp.v > 0.0 && rp.v <= 1.0) {
        return Err(err("datation : la proportion restante doit être entre 0 et 1 (ou 0 % et 100 %)"));
    }
    let t_demi = duree_ou_noyau(a, 1, "datation")?;
    let f = r(grandeur::fonction(&rp, |x| -x.log2(), |x| -1.0 / (x * std::f64::consts::LN_2)))?;
    Ok(g_v(mul(&t_demi, &f)?))
}

// ─── Espèces ─────────────────────────────────────────────────────────────

fn espece_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(v_espece(espece_arg(a, 0, "espece")?))
}

fn smiles_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a.first() {
        Some(Value::Str(s)) => r(smiles::lire(s)).map(v_espece),
        _ => Err(err("smiles : texte SMILES attendu, par exemple smiles(\"CCO\")")),
    }
}

fn nom_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(Value::Science(s)) = a.first() {
        match &**s {
            Valeur::Element(z) => return Ok(texte(element::par_z(*z as u32).map_or("?", |e| e.nom))),
            Valeur::Noyau(n) => return Ok(texte(nucleaire::nom(*n))),
            _ => {}
        }
    }
    let f = espece_arg(a, 0, "nom")?;
    noms::nom(&f).map(texte).ok_or_else(|| err(format!("nom : pas de nom connu pour {}", f.afficher())))
}

/// Source d'incertitude de la masse atomique de chaque élément.
fn source_masse(z: u8) -> u64 {
    (1u64 << 61) + z as u64
}

pub fn masse_molaire_de(f: &Formule, inc: bool) -> FariResult<Grandeur> {
    let mut v = 0.0;
    let mut contributions: Vec<(u64, f64)> = Vec::new();
    for (&(z, a), &k) in &f.atomes {
        if a == 0 {
            let e = element::par_z(z as u32).ok_or_else(|| err("élément"))?;
            v += k as f64 * e.masse;
            if inc && e.inc_masse > 0.0 {
                contributions.push((source_masse(z), k as f64 * e.inc_masse));
            }
        } else {
            let n = element::nucleide(z, a).ok_or_else(|| err("nucléide inconnu"))?;
            v += k as f64 * n.masse;
            if inc && n.inc > 0.0 {
                contributions.push((grandeur::nouvelle_source(), k as f64 * n.inc));
            }
        }
    }
    let mut g = gr(arrondi_sig(v, 12), "g/mol");
    g.inc = contributions;
    Ok(g)
}

fn masse_molaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "masse_molaire", INC)?;
    let f = espece_arg(a, 0, "masse_molaire")?;
    Ok(g_toujours(masse_molaire_de(&f, avec_inc(&o))?))
}

fn composition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // Séquence biologique : nombre de chaque base ou acide aminé.
    if let Some(Value::Science(s)) = a.first() {
        if let Valeur::Sequence(q) = &**s {
            let mut v: Vec<(String, Value)> = Vec::new();
            for c in q.residus.chars().filter(|c| *c != '-') {
                match v.iter_mut().find(|x| x.0 == c.to_string()) {
                    Some(x) => x.1 = Value::Int(x.1.to_number().unwrap_or(0.0) as i64 + 1),
                    None => v.push((c.to_string(), Value::Int(1))),
                }
            }
            v.sort_by(|x, y| x.0.cmp(&y.0));
            return Ok(dict(v));
        }
    }
    let f = espece_arg(a, 0, "composition")?;
    Ok(dict(atomes_hill(&f).into_iter().map(|(at, k)| (formule::symbole(at), Value::Int(k))).collect()))
}

/// Atomes dans l'ordre de Hill (C, H, puis par ordre alphabétique).
fn atomes_hill(f: &Formule) -> Vec<(formule::Atome, i64)> {
    let carbone = f.contient(6);
    let mut v: Vec<(formule::Atome, i64)> = f.atomes.iter().map(|(a, k)| (*a, *k)).collect();
    v.sort_by_key(|(a, _)| {
        let s = element::par_z(a.0 as u32).map_or("", |e| e.sym);
        (if carbone && a.0 == 6 { 0 } else if carbone && a.0 == 1 { 1 } else { 2 }, s, a.1)
    });
    v
}

fn composition_massique_de(f: &Formule) -> FariResult<Vec<(String, f64)>> {
    let total = masse_molaire_de(f, false)?.v;
    let mut v = Vec::new();
    for (z, a, k) in atomes_hill(f).into_iter().map(|((z, a), k)| (z, a, k)) {
        let m = if a == 0 { element::par_z(z as u32).map_or(0.0, |e| e.masse) } else { element::nucleide(z, a).map_or(0.0, |n| n.masse) };
        v.push((formule::symbole((z, a)), 100.0 * k as f64 * m / total));
    }
    Ok(v)
}

fn composition_massique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = espece_arg(a, 0, "composition_massique")?;
    Ok(dict(composition_massique_de(&f)?.into_iter().map(|(s, p)| {
        let mut g = gr(p, "%");
        g.chiffres = Some(4);
        (s, g_toujours(g))
    }).collect()))
}

fn formule_brute(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(texte(espece_arg(a, 0, "formule_brute")?.brute()))
}

/// formule_empirique(espèce) ou formule_empirique({"C": 40 %, "H": 6.7 %, …}).
fn formule_empirique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let Some(Value::Dict(d)) = a.first() else {
        return Ok(v_espece(espece_arg(a, 0, "formule_empirique")?.empirique()));
    };
    let mut moles: Vec<(u8, f64)> = Vec::new();
    for (k, v) in d.0.verrou().iter() {
        let e = element::trouver(k).ok_or_else(|| err(format!("formule_empirique : élément « {k} » inconnu")))?;
        let g = en_grandeur(v).ok_or_else(|| err("formule_empirique : pourcentage ou masse attendu"))?;
        let x = if est_dim(&g, MASSE) { conv(&g, "g")?.v } else { r(grandeur::sans_unite(&g))?.v * if g.unite.est_vide() { 1.0 } else { 100.0 } };
        moles.push((e.z, x / e.masse));
    }
    let min = moles.iter().map(|m| m.1).fold(f64::INFINITY, f64::min);
    if min.is_nan() || min <= 0.0 {
        return Err(err("formule_empirique : proportions positives attendues"));
    }
    for k in 1..=12 {
        let ratios: Vec<f64> = moles.iter().map(|m| m.1 / min * k as f64).collect();
        if ratios.iter().all(|x| (x - x.round()).abs() < 0.08 * x.round().max(1.0).sqrt().min(1.5)) {
            let mut f = Formule { atomes: moles.iter().zip(&ratios).map(|(m, x)| ((m.0, 0u16), x.round() as i64)).collect(), charge: 0, etat: None, ecriture: String::new() };
            f.ecriture = f.brute();
            return Ok(v_espece(f));
        }
    }
    Err(err("formule_empirique : pas de rapport simple entre les quantités (vérifiez les pourcentages)"))
}

/// Nombre d'insaturations (doubles liaisons et cycles) : C + 1 − (H + X)/2 + N/2.
fn insaturations(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = espece_arg(a, 0, "insaturations")?;
    let pe = f.par_element();
    let n = |z: u8| *pe.get(&z).unwrap_or(&0);
    let tetra = n(6) + n(14);
    let mono = n(1) + n(9) + n(17) + n(35) + n(53);
    let tri = n(7) + n(15);
    let x2 = 2 * tetra + 2 - mono + tri;
    if x2 < 0 || x2 % 2 != 0 {
        return Err(err(format!("insaturations : {} n'est pas une molécule organique neutre cohérente", f.afficher())));
    }
    Ok(Value::Int(x2 / 2))
}

fn nombres_oxydation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = espece_arg(a, 0, "nombres_oxydation")?;
    let v = r(redox::nombres_oxydation(&f))?;
    Ok(dict(v.into_iter().map(|(z, n)| (element::par_z(z as u32).map_or("?", |e| e.sym).to_string(), v_coef(n))).collect()))
}

// ─── Quantités de matière ────────────────────────────────────────────────

fn grandeurs_et_espece(a: &[Value], quoi: &str) -> FariResult<(Vec<Grandeur>, Option<Formule>)> {
    let mut g = Vec::new();
    let mut f = None;
    for (i, v) in a.iter().enumerate() {
        match v {
            Value::Str(_) | Value::Science(_) if en_grandeur(v).is_none() || matches!(v, Value::Str(_)) => f = Some(espece_arg(a, i, quoi)?),
            Value::Dict(_) => {}
            _ => g.push(g_arg(a, i, quoi)?),
        }
    }
    Ok((g, f))
}

/// La grandeur de cette dimension parmi les arguments (sans la retirer :
/// chaque cas essayé voit tous les arguments).
fn prendre(g: &mut [Grandeur], d: Dim) -> Option<Grandeur> {
    g.iter().find(|x| x.dim() == d).cloned()
}

/// quantite(m, espèce), quantite(C, V), quantite(Cm, V, espèce),
/// quantite(N), quantite(V, T, P) (gaz parfait).
fn quantite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "quantite";
    let (mut g, f) = grandeurs_et_espece(a, quoi)?;
    let n = if let (Some(m), Some(f)) = (prendre(&mut g, MASSE), f.as_ref()) {
        div(&m, &masse_molaire_de(f, false)?)?
    } else if let (Some(c), Some(v)) = (prendre(&mut g, C_MOLAIRE), prendre(&mut g, VOLUME)) {
        mul(&c, &v)?
    } else if let (Some(cm), Some(v), Some(f)) = (prendre(&mut g, C_MASSIQUE), prendre(&mut g, VOLUME), f.as_ref()) {
        div(&mul(&cm, &v)?, &masse_molaire_de(f, false)?)?
    } else if let (Some(v), Some(t), Some(p)) = (prendre(&mut g, VOLUME), prendre(&mut g, TEMPERATURE), prendre(&mut g, PRESSION)) {
        div(&mul(&p, &v)?, &mul(&r_gaz(), &kelvins(&t, quoi)?)?)?
    } else if g.len() == 1 && g[0].dim().est_nulle() {
        div(&g[0], &na())?
    } else {
        return Err(err("quantite : donnez une masse et l'espèce, une concentration et un volume, un nombre d'entités, ou le volume, la température et la pression d'un gaz"));
    };
    Ok(g_v(conv(&n, "mol")?))
}

/// masse(n, espèce) = n·M ; masse(C, V, espèce) ; masse(V, ρ).
fn masse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "masse";
    let (mut g, f) = grandeurs_et_espece(a, quoi)?;
    let m = if let (Some(n), Some(f)) = (prendre(&mut g, QUANTITE), f.as_ref()) {
        mul(&n, &masse_molaire_de(f, false)?)?
    } else if let (Some(c), Some(v), Some(f)) = (prendre(&mut g, C_MOLAIRE), prendre(&mut g, VOLUME), f.as_ref()) {
        mul(&mul(&c, &v)?, &masse_molaire_de(f, false)?)?
    } else if let (Some(v), Some(rho)) = (prendre(&mut g, VOLUME), prendre(&mut g, MASSE_VOLUMIQUE)) {
        mul(&v, &rho)?
    } else {
        return Err(err("masse : donnez une quantité de matière et l'espèce, une concentration, un volume et l'espèce, ou un volume et une masse volumique"));
    };
    Ok(g_v(conv(&m, "g")?))
}

fn nombre_entites(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "nombre_entites";
    let (mut g, f) = grandeurs_et_espece(a, quoi)?;
    let n = if let Some(n) = prendre(&mut g, QUANTITE) {
        n
    } else if let (Some(m), Some(f)) = (prendre(&mut g, MASSE), f.as_ref()) {
        div(&m, &masse_molaire_de(f, false)?)?
    } else {
        return Err(err("nombre_entites : quantité de matière (mol), ou masse et espèce, attendues"));
    };
    Ok(g_toujours(r(grandeur::sans_unite(&mul(&n, &na())?))?))
}

/// concentration(n, V) ; concentration(m, V, espèce) (molaire) ; concentration(m, V) (massique).
fn concentration(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "concentration";
    let (mut g, f) = grandeurs_et_espece(a, quoi)?;
    let v = prendre(&mut g, VOLUME).ok_or_else(|| err("concentration : un volume est attendu"))?;
    let c = if let Some(n) = prendre(&mut g, QUANTITE) {
        conv(&div(&n, &v)?, "mol/L")?
    } else if let Some(m) = prendre(&mut g, MASSE) {
        match f {
            Some(f) => conv(&div(&div(&m, &masse_molaire_de(&f, false)?)?, &v)?, "mol/L")?,
            None => conv(&div(&m, &v)?, "g/L")?,
        }
    } else {
        return Err(err("concentration : une quantité de matière ou une masse est attendue"));
    };
    Ok(g_v(c))
}

/// concentration_massique(C, espèce) = C·M ; concentration_massique(m, V).
fn concentration_massique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "concentration_massique";
    let (mut g, f) = grandeurs_et_espece(a, quoi)?;
    let cm = if let (Some(c), Some(f)) = (prendre(&mut g, C_MOLAIRE), f.as_ref()) {
        mul(&c, &masse_molaire_de(f, false)?)?
    } else if let (Some(m), Some(v)) = (prendre(&mut g, MASSE), prendre(&mut g, VOLUME)) {
        div(&m, &v)?
    } else {
        return Err(err("concentration_massique : concentration et espèce, ou masse et volume, attendues"));
    };
    Ok(g_v(conv(&cm, "g/L")?))
}

/// dilution(C mère, C fille, V fille) → volume de solution mère à
/// prélever ; dilution(C mère, V mère, V fille) → concentration fille.
fn dilution(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g: Vec<Grandeur> = (0..3).map(|i| g_arg(a, i, "dilution")).collect::<FariResult<_>>()?;
    let conc = |x: &Grandeur| est_dim(x, C_MOLAIRE) || est_dim(x, C_MASSIQUE);
    match (conc(&g[0]), conc(&g[1]), est_dim(&g[2], VOLUME)) {
        (true, true, true) => {
            if r(grandeur::comparer(&g[1], &g[0]))? == std::cmp::Ordering::Greater {
                return Err(err("dilution : la solution fille ne peut pas être plus concentrée que la solution mère"));
            }
            let v = mul(&div(&g[1], &g[0])?, &g[2])?;
            Ok(g_v(r(v.convertir(&g[2].unite))?))
        }
        (true, false, true) if est_dim(&g[1], VOLUME) => {
            let c = mul(&g[0], &div(&g[1], &g[2])?)?;
            Ok(g_v(r(c.convertir(&g[0].unite))?))
        }
        _ => Err(err("dilution(C mère, C fille, V fille) donne le volume à prélever ; dilution(C mère, V mère, V fille) donne la concentration fille")),
    }
}

fn facteur_dilution(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = g_arg(a, 0, "facteur_dilution")?;
    let y = g_arg(a, 1, "facteur_dilution")?;
    let f = r(grandeur::sans_unite(&div(&x, &y)?))?;
    Ok(g_toujours(if f.v < 1.0 { r(grandeur::sans_unite(&div(&y, &x)?))? } else { f }))
}

const PREPARER: Noms = &[&["purete", "pureté"], &["masse_volumique", "densite"]];

/// preparer(C, V, espèce) → masse à peser (ou volume à prélever pour un
/// liquide de masse volumique donnée).
fn preparer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 3, "preparer", PREPARER)?;
    let c = g_arg(a, 0, "preparer")?;
    let v = g_arg(a, 1, "preparer")?;
    let f = espece_arg(a, 2, "preparer")?;
    let m_mol = masse_molaire_de(&f, false)?;
    let mut m = if est_dim(&c, C_MOLAIRE) {
        mul(&mul(&c, &v)?, &m_mol)?
    } else if est_dim(&c, C_MASSIQUE) {
        mul(&c, &v)?
    } else {
        return Err(err("preparer(C, V, espèce) : C est une concentration (mol/L ou g/L)"));
    };
    if !est_dim(&m, MASSE) {
        return Err(err("preparer(C, V, espèce) : V est un volume"));
    }
    if let Some(p) = opt(&o, &["purete", "pureté"]) {
        let p = en_grandeur(p).ok_or_else(|| err("preparer : pureté attendue (95 % ou 0.95)"))?;
        m = div(&m, &r(grandeur::sans_unite(&p))?)?;
    }
    if let Some(rho) = opt(&o, &["masse_volumique", "densite"]) {
        let mut rho = en_grandeur(rho).ok_or_else(|| err("preparer : masse volumique attendue"))?;
        if rho.dim().est_nulle() {
            rho = gr(rho.v, "g/mL");
        }
        return Ok(g_v(conv(&div(&m, &rho)?, "mL")?));
    }
    Ok(g_v(conv(&m, "g")?))
}

/// gaz_parfait : trois grandeurs parmi P, V, n, T → la quatrième.
fn gaz_parfait(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "gaz_parfait";
    let mut g: Vec<Grandeur> = (0..a.len()).filter(|i| !matches!(a[*i], Value::Dict(_))).map(|i| g_arg(a, i, quoi)).collect::<FariResult<_>>()?;
    if g.len() != 3 {
        return Err(err("gaz_parfait : trois grandeurs parmi la pression, le volume, la quantité de matière et la température"));
    }
    let (p, v, n, t) = (prendre(&mut g, PRESSION), prendre(&mut g, VOLUME), prendre(&mut g, QUANTITE), prendre(&mut g, TEMPERATURE));
    let t = t.map(|t| kelvins(&t, quoi)).transpose()?;
    let rg = r_gaz();
    let res = match (p, v, n, t) {
        (None, Some(v), Some(n), Some(t)) => conv(&div(&mul(&mul(&n, &rg)?, &t)?, &v)?, "bar")?,
        (Some(p), None, Some(n), Some(t)) => conv(&div(&mul(&mul(&n, &rg)?, &t)?, &p)?, "L")?,
        (Some(p), Some(v), None, Some(t)) => conv(&div(&mul(&p, &v)?, &mul(&rg, &t)?)?, "mol")?,
        (Some(p), Some(v), Some(n), None) => conv(&div(&mul(&p, &v)?, &mul(&n, &rg)?)?, "K")?,
        _ => return Err(err("gaz_parfait : trois grandeurs différentes parmi P, V, n et T")),
    };
    Ok(g_v(res))
}

fn volume_molaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "volume_molaire";
    let mut g: Vec<Grandeur> = (0..2).map(|i| g_arg(a, i, quoi)).collect::<FariResult<_>>()?;
    let t = prendre(&mut g, TEMPERATURE).ok_or_else(|| err("volume_molaire(T, P) : température attendue"))?;
    let p = prendre(&mut g, PRESSION).ok_or_else(|| err("volume_molaire(T, P) : pression attendue"))?;
    Ok(g_v(conv(&div(&mul(&r_gaz(), &kelvins(&t, quoi)?)?, &p)?, "L/mol")?))
}

// ─── Réactions ───────────────────────────────────────────────────────────

fn reaction_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(v_reaction(reaction_arg(a, 0, "reaction")?))
}

fn texte_reaction(a: &[Value]) -> String {
    match a.first() {
        Some(Value::Str(s)) => s.clone(),
        Some(v) => v.to_display(),
        None => String::new(),
    }
}

fn equilibrer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = reaction_arg(a, 0, "equilibrer")?;
    r(reaction::equilibrer(&x, &texte_reaction(a))).map(v_reaction)
}

fn est_equilibree(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(reaction_arg(a, 0, "est_equilibree")?.est_equilibree()))
}

fn verifier_equilibree(x: &Reaction, quoi: &str) -> FariResult<()> {
    if x.est_equilibree() {
        return Ok(());
    }
    let d = x.desequilibres();
    Err(err(format!("{quoi} : l'équation {} n'est pas équilibrée ({}) ; equilibrer(…) la corrige", x.afficher(), d.join(" ; "))))
}

/// Quantités initiales (mol) pour chaque espèce de la réaction.
fn quantites_initiales(x: &Reaction, d: &Value, quoi: &str) -> FariResult<Vec<f64>> {
    let Value::Dict(d) = d else {
        return Err(err(format!("{quoi} : quantités initiales attendues dans un dictionnaire, par exemple {{\"H2\": 3 mol, \"O2\": 1 mol}}")));
    };
    let mut n: Vec<f64> = vec![0.0; x.reactifs.len() + x.produits.len()];
    let especes: Vec<&Formule> = x.termes().map(|t| &t.espece).collect();
    for (k, v) in d.0.verrou().iter() {
        let f = r(espece_texte(k)).map_err(|e| err(format!("{quoi} : {}", e.message)))?;
        let i = especes.iter().position(|e| **e == f).or_else(|| especes.iter().position(|e| e.meme_espece(&f)))
            .ok_or_else(|| err(format!("{quoi} : {} n'apparaît pas dans {}", f.afficher(), x.afficher())))?;
        n[i] = match v {
            Value::Str(s) if normaliser(s).starts_with("exces") => f64::INFINITY,
            _ => {
                let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : quantité attendue pour {k}")))?;
                if est_dim(&g, QUANTITE) {
                    conv(&g, "mol")?.v
                } else if est_dim(&g, MASSE) {
                    conv(&g, "g")?.v / masse_molaire_de(&f, false)?.v
                } else if g.dim().est_nulle() && g.unite.est_vide() {
                    g.v
                } else {
                    return Err(err(format!("{quoi} : quantité (mol) ou masse attendue pour {k}, pas {}", g.afficher())));
                }
            }
        };
    }
    Ok(n)
}

fn avancement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = reaction_arg(a, 0, "avancement")?;
    verifier_equilibree(&x, "avancement")?;
    let n0 = quantites_initiales(&x, a.get(1).unwrap_or(&Value::Null), "avancement")?;
    let av = r(reaction::avancement(&x, &n0))?;
    let mol = |n: f64| if n.is_finite() { g_toujours(gr(arrondi_sig(n, 12), "mol")) } else { texte("excès") };
    let especes: Vec<&reaction::Terme> = x.termes().collect();
    let limitants: Vec<Value> = av.limitants.iter().map(|&i| v_espece(x.reactifs[i].espece.clone())).collect();
    Ok(dict(vec![
        ("x_max".into(), mol(av.xmax)),
        ("limitant".into(), if limitants.len() == 1 { limitants[0].clone() } else { liste(limitants) }),
        ("initial".into(), dict(especes.iter().zip(&av.initial).map(|(t, n)| (cle_ascii(&t.espece.ecriture), mol(*n))).collect())),
        ("final".into(), dict(especes.iter().zip(&av.final_).map(|(t, n)| (cle_ascii(&t.espece.ecriture), mol(*n))).collect())),
    ]))
}

fn tableau_avancement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = reaction_arg(a, 0, "tableau_avancement")?;
    verifier_equilibree(&x, "tableau_avancement")?;
    let n0 = quantites_initiales(&x, a.get(1).unwrap_or(&Value::Null), "tableau_avancement")?;
    let av = r(reaction::avancement(&x, &n0))?;
    let plus_grand = n0.iter().chain(&av.final_).filter(|n| n.is_finite()).fold(0.0f64, |m, n| m.max(n.abs()));
    let (k, unite) = if plus_grand > 0.0 && plus_grand < 1e-3 { (1e-6, "µmol") } else if plus_grand > 0.0 && plus_grand < 1.0 { (1e-3, "mmol") } else { (1.0, "mol") };
    Ok(texte(reaction::tableau(&x, &av, k, unite)))
}

fn rendement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let obtenu = g_arg(a, 0, "rendement")?;
    let theorique = g_arg(a, 1, "rendement")?;
    let q = r(grandeur::sans_unite(&div(&obtenu, &theorique)?))?;
    Ok(g_v(conv(&q, "%")?))
}

// ─── Thermochimie ────────────────────────────────────────────────────────

const THERMO_OPTS: Noms = &[&["incertitude", "incertitudes"]];

fn enthalpie_formation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "enthalpie_formation", THERMO_OPTS)?;
    let f = espece_arg(a, 0, "enthalpie_formation")?;
    r(thermo::enthalpie_formation(&f, avec_inc(&o))).map(g_toujours)
}

fn entropie_molaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "entropie_molaire", THERMO_OPTS)?;
    let f = espece_arg(a, 0, "entropie_molaire")?;
    r(thermo::entropie(&f, avec_inc(&o))).map(g_toujours)
}

/// Température (2e argument), 298,15 K par défaut.
fn temperature(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(Value::Dict(_)) | None => Ok(gr(298.15, "K")),
        Some(_) => kelvins(&g_arg(a, i, quoi)?, quoi),
    }
}

fn dernier_opts(a: &[Value], quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    match a.iter().rposition(|v| matches!(v, Value::Dict(_))) {
        Some(i) => opts(a, i, quoi, admises),
        None => Ok(IndexMap::new()),
    }
}

fn enthalpie_libre_formation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "enthalpie_libre_formation", THERMO_OPTS)?;
    let f = espece_arg(a, 0, "enthalpie_libre_formation")?;
    let t = temperature(a, 1, "enthalpie_libre_formation")?;
    let rf = r(thermo::reaction_formation(&f))?;
    r(thermo::enthalpie_libre_reaction(&rf, &t, avec_inc(&o))).map(g_toujours)
}

fn reaction_formation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = espece_arg(a, 0, "reaction_formation")?;
    r(thermo::reaction_formation(&f)).map(v_reaction)
}

fn reaction_thermo(a: &[Value], quoi: &str) -> FariResult<Reaction> {
    let x = reaction_arg(a, 0, quoi)?;
    verifier_equilibree(&x, quoi)?;
    Ok(x)
}

fn enthalpie_reaction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "enthalpie_reaction", THERMO_OPTS)?;
    let x = reaction_thermo(a, "enthalpie_reaction")?;
    r(thermo::enthalpie_reaction(&x, avec_inc(&o))).map(g_toujours)
}

fn entropie_reaction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "entropie_reaction", THERMO_OPTS)?;
    let x = reaction_thermo(a, "entropie_reaction")?;
    r(thermo::entropie_reaction(&x, avec_inc(&o))).map(g_toujours)
}

fn enthalpie_libre_reaction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "enthalpie_libre_reaction", THERMO_OPTS)?;
    let x = reaction_thermo(a, "enthalpie_libre_reaction")?;
    let t = temperature(a, 1, "enthalpie_libre_reaction")?;
    r(thermo::enthalpie_libre_reaction(&x, &t, avec_inc(&o))).map(g_toujours)
}

fn constante_equilibre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "constante_equilibre", THERMO_OPTS)?;
    let x = reaction_thermo(a, "constante_equilibre")?;
    let t = temperature(a, 1, "constante_equilibre")?;
    let mut k = r(thermo::constante_equilibre(&x, &t, avec_inc(&o)))?;
    if k.inc.is_empty() {
        k.v = arrondi_sig(k.v, 6);
    }
    Ok(g_toujours(k))
}

fn temperature_inversion(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "temperature_inversion", THERMO_OPTS)?;
    let x = reaction_thermo(a, "temperature_inversion")?;
    let dh = r(thermo::enthalpie_reaction(&x, avec_inc(&o)))?;
    let ds = r(thermo::entropie_reaction(&x, avec_inc(&o)))?;
    if ds.v == 0.0 {
        return Err(err("temperature_inversion : ΔrS° nul, pas de température d'inversion"));
    }
    let t = conv(&div(&dh, &ds)?, "K")?;
    if t.v <= 0.0 {
        return Err(err(format!("temperature_inversion : ΔrH° et ΔrS° de même signe opposé ({} ; {}), le sens ne s'inverse à aucune température", dh.afficher(), ds.afficher())));
    }
    Ok(g_v(t))
}

/// Activités des espèces : concentrations (mol/L), pressions (bar) ;
/// solides, liquides purs et eau solvant valent 1.
fn activites(x: &Reaction, d: Option<&Value>, ph: Option<f64>, quoi: &str) -> FariResult<Vec<(f64, f64)>> {
    let valeurs: Vec<(Formule, Grandeur)> = match d {
        Some(Value::Dict(d)) => d.0.verrou().iter().filter(|(k, _)| normaliser(k) != "ph" && normaliser(k) != "t").map(|(k, v)| {
            let f = r(espece_texte(k))?;
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : concentration ou pression attendue pour {k}")))?;
            Ok((f, g))
        }).collect::<FariResult<_>>()?,
        _ => Vec::new(),
    };
    let h = formule::lire("H^+").expect("H+");
    let mut v = Vec::new();
    for (c, f) in x.signes() {
        let k = c.to_f64().unwrap_or(0.0);
        if f.est_electron() || matches!(f.etat, Some(Etat::Solide | Etat::Liquide)) || f.cle() == "H2O" {
            continue;
        }
        let trouve = valeurs.iter().find(|(e, _)| e == f).or_else(|| valeurs.iter().find(|(e, _)| e.meme_espece(f)));
        let a = match trouve {
            Some((_, g)) if est_dim(g, C_MOLAIRE) => conv(g, "mol/L")?.v,
            Some((_, g)) if est_dim(g, PRESSION) => conv(g, "bar")?.v,
            Some((_, g)) if g.dim().est_nulle() => g.v,
            Some((_, g)) => return Err(err(format!("{quoi} : concentration (mol/L) ou pression (bar) attendue pour {}, pas {}", f.afficher(), g.afficher()))),
            None if f.meme_espece(&h) && ph.is_some() => 10f64.powf(-ph.unwrap_or(7.0)),
            None => {
                // Solide connu par la table : activité 1.
                if f.etat.is_none() && thermo::chercher(f).is_ok_and(|(_, t)| t.etat == "s" || t.etat == "l") && f.charge == 0 && trouve.is_none() {
                    continue;
                }
                return Err(err(format!("{quoi} : concentration ou pression de {} manquante", f.afficher())));
            }
        };
        v.push((k, a));
    }
    Ok(v)
}

fn quotient_reaction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = reaction_arg(a, 0, "quotient_reaction")?;
    let ac = activites(&x, a.get(1), None, "quotient_reaction")?;
    let q: f64 = ac.iter().map(|(k, a)| a.powf(*k)).product();
    Ok(g_toujours(Grandeur::nombre(arrondi_sig(q, 10))))
}

/// sens_evolution(réaction, activités, K) : « sens direct », « sens
/// inverse » ou « équilibre ».
fn sens_evolution(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = reaction_arg(a, 0, "sens_evolution")?;
    let ac = activites(&x, a.get(1), None, "sens_evolution")?;
    let q: f64 = ac.iter().map(|(k, a)| a.powf(*k)).product();
    let k = match a.get(2) {
        Some(v) => nombre_arg(std::slice::from_ref(v), 0, "sens_evolution")?,
        None => r(thermo::constante_equilibre(&x, &gr(298.15, "K"), false))?.v,
    };
    let rapport = q / k;
    Ok(texte(if (rapport - 1.0).abs() < 1e-9 { "équilibre" } else if rapport < 1.0 { "sens direct" } else { "sens inverse" }))
}

// ─── Acides et bases ─────────────────────────────────────────────────────

const PH_OPTS: Noms = &[&["pke"], &["decimales"]];

fn pke(o: &IndexMap<String, Value>) -> f64 {
    opt(o, &["pke"]).and_then(Value::to_number).unwrap_or(14.0)
}

fn decimales(o: &IndexMap<String, Value>) -> i32 {
    opt(o, &["decimales"]).and_then(Value::to_number).map_or(2, |x| x as i32)
}

fn c_mol_l(g: &Grandeur, quoi: &str) -> FariResult<f64> {
    if est_dim(g, C_MOLAIRE) {
        Ok(conv(g, "mol/L")?.v)
    } else if g.dim().est_nulle() && g.unite.est_vide() {
        Ok(g.v)
    } else {
        Err(err(format!("{quoi} : concentration attendue (mol/L), pas {}", g.afficher())))
    }
}

/// Espèce acide-base : texte, espèce, ou dictionnaire {"pKa": …, "charge": …, "forme": …}.
fn apport_de(v: &Value, c: f64, quoi: &str) -> FariResult<acidobase::Apport> {
    if let Value::Dict(d) = v {
        let d = d.0.verrou();
        let get = |k: &str| d.iter().find(|(x, _)| normaliser(x) == k).map(|(_, v)| v.clone());
        let pka: Vec<f64> = match get("pka") {
            Some(Value::List(l)) => l.0.verrou().iter().filter_map(Value::to_number).collect(),
            Some(x) => x.to_number().into_iter().collect(),
            None => return Err(err(format!("{quoi} : le dictionnaire d'un acide inconnu doit donner \"pKa\""))),
        };
        if pka.is_empty() {
            return Err(err(format!("{quoi} : pKa attendu")));
        }
        let z0 = get("charge").and_then(|x| x.to_number()).unwrap_or(0.0) as i32;
        let forme = match get("forme") {
            Some(Value::Str(s)) if normaliser(&s) == "base" => pka.len(),
            Some(Value::Str(_)) | None => 0,
            Some(x) => x.to_number().unwrap_or(0.0) as usize,
        }.min(pka.len());
        let mut a = acidobase::Apport::default();
        a.spectateurs -= (z0 - forme as i32) as f64 * c;
        a.systemes.push(acidobase::Systeme { pka, z0, c, famille: None, forme });
        return Ok(a);
    }
    let f = espece_arg(std::slice::from_ref(v), 0, quoi)?;
    r(acidobase::apport(&f, c))
}

/// ph(C) (concentration en H₃O⁺) ; ph(C, espèce) ; ph({espèce: C, …}).
fn ph(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ph";
    match a {
        [Value::Dict(m), reste @ ..] if !m.0.verrou().keys().any(|k| ["pke", "decimales", "pka"].contains(&normaliser(k).as_str())) => {
            let o = match reste.first() {
                Some(Value::Dict(_)) => opts(reste, 0, quoi, PH_OPTS)?,
                _ => IndexMap::new(),
            };
            let mut tout = acidobase::Apport::default();
            for (k, v) in m.0.verrou().iter() {
                let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : concentration attendue pour {k}")))?;
                tout.ajouter(&apport_de(&Value::Str(k.clone()), c_mol_l(&g, quoi)?, quoi)?, 1.0);
            }
            Ok(Value::Float(arrondi(acidobase::ph(&tout, pke(&o)), decimales(&o))))
        }
        [c] | [c, Value::Dict(_)] if en_grandeur(c).is_some() && !matches!(a.get(1), Some(Value::Dict(d)) if d.0.verrou().keys().any(|k| normaliser(k) == "pka")) => {
            let o = opts(a, 1, quoi, PH_OPTS)?;
            let h = c_mol_l(&g_arg(a, 0, quoi)?, quoi)?;
            if h <= 0.0 {
                return Err(err("ph : concentration positive attendue"));
            }
            Ok(Value::Float(arrondi(-h.log10(), decimales(&o))))
        }
        [_, espece, reste @ ..] => {
            let o = match reste.first() {
                Some(Value::Dict(_)) => opts(reste, 0, quoi, PH_OPTS)?,
                _ => IndexMap::new(),
            };
            let c = c_mol_l(&g_arg(a, 0, quoi)?, quoi)?;
            let x = apport_de(espece, c, quoi)?;
            Ok(Value::Float(arrondi(acidobase::ph(&x, pke(&o)), decimales(&o))))
        }
        _ => Err(err("ph(C) ; ph(C, \"CH3COOH\") ; ph(C, {\"pKa\": 4.8}) ; ph({\"CH3COOH\": 0.1 M, \"CH3COONa\": 0.05 M})")),
    }
}

fn poh(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = dernier_opts(a, "poh", PH_OPTS)?;
    let p = ph(i, a)?.to_number().unwrap_or(7.0);
    Ok(Value::Float(arrondi(pke(&o) - p, decimales(&o))))
}

fn concentration_h3o(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let p = nombre_arg(a, 0, "concentration_h3o")?;
    Ok(g_toujours(gr(arrondi_sig(10f64.powf(-p), 10), "mol/L")))
}

fn concentration_oh(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "concentration_oh", PH_OPTS)?;
    let p = nombre_arg(a, 0, "concentration_oh")?;
    Ok(g_toujours(gr(arrondi_sig(10f64.powf(p - pke(&o)), 10), "mol/L")))
}

fn famille_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<(usize, usize)> {
    let f = espece_arg(a, i, quoi)?;
    acidobase::trouver(&f).ok_or_else(|| err(format!("{quoi} : {} n'est pas dans la table des acides et des bases", f.afficher())))
}

fn pka_de(fi: usize, j: usize) -> Vec<f64> {
    let fam = &acidobase::FAMILLES[fi];
    // pKa de l'espèce en tant qu'acide : ses acidités restantes.
    fam.pka[j.min(fam.pka.len())..].to_vec()
}

fn valeurs_pk(v: Vec<f64>, f: impl Fn(f64) -> f64) -> Value {
    let x: Vec<Value> = v.into_iter().map(|p| if p <= acidobase::FORT { texte("fort") } else { Value::Float(f(p)) }).collect();
    if x.len() == 1 { x[0].clone() } else { liste(x) }
}

fn pka(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (fi, j) = famille_arg(a, 0, "pka")?;
    let v = pka_de(fi, j);
    if v.is_empty() {
        return Err(err("pka : cette espèce n'a plus de proton à céder (c'est une base) ; pka de son acide conjugué : pka(acide)"));
    }
    Ok(valeurs_pk(v, |p| p))
}

fn ka(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (fi, j) = famille_arg(a, 0, "ka")?;
    let v = pka_de(fi, j);
    if v.is_empty() {
        return Err(err("ka : cette espèce n'est pas un acide"));
    }
    let x: Vec<Value> = v.into_iter().map(|p| if p <= acidobase::FORT { texte("fort") } else { g_toujours(Grandeur::nombre(arrondi_sig(10f64.powf(-p), 6))) }).collect();
    Ok(if x.len() == 1 { x[0].clone() } else { liste(x) })
}

fn pkb(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "pkb", PH_OPTS)?;
    let (fi, j) = famille_arg(a, 0, "pkb")?;
    if j == 0 {
        return Err(err("pkb : cette espèce n'a pas de proton à capter dans la table (c'est un acide)"));
    }
    let fam = &acidobase::FAMILLES[fi];
    let v: Vec<f64> = fam.pka[..j].iter().rev().map(|p| arrondi(pke(&o) - p, 3)).collect();
    Ok(if v.len() == 1 { Value::Float(v[0]) } else { liste(v.into_iter().map(Value::Float).collect()) })
}

fn distribution(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (fi, _) = famille_arg(a, 0, "distribution")?;
    let p = nombre_arg(a, 1, "distribution")?;
    let fam = &acidobase::FAMILLES[fi];
    let fr = acidobase::fractions(fam.pka, p);
    Ok(dict(fam.formes.iter().zip(fr).map(|(f, x)| {
        let ecr = formule::lire(f).map(|f| cle_ascii(&f.ecriture)).unwrap_or_else(|_| f.to_string());
        let mut g = gr(x * 100.0, "%");
        g.chiffres = Some(4);
        (ecr, g_toujours(g))
    }).collect()))
}

fn predominance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (fi, _) = famille_arg(a, 0, "predominance")?;
    let p = nombre_arg(a, 1, "predominance")?;
    let fam = &acidobase::FAMILLES[fi];
    let fr = acidobase::fractions(fam.pka, p);
    let i = (0..fr.len()).max_by(|x, y| fr[*x].total_cmp(&fr[*y])).unwrap_or(0);
    Ok(v_espece(r(formule::lire(fam.formes[i]))?))
}

fn diagramme_predominance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (fi, _) = famille_arg(a, 0, "diagramme_predominance")?;
    let fam = &acidobase::FAMILLES[fi];
    let mut s = String::from("pH 0 ");
    for (k, f) in fam.formes.iter().enumerate() {
        let e = formule::lire(f).map(|f| f.ecriture).unwrap_or_else(|_| f.to_string());
        s.push_str(&format!("── {e} ──"));
        if let Some(p) = fam.pka.get(k) {
            s.push_str(&if *p <= acidobase::FORT { " (acide fort) ".to_string() } else { format!(" {} ", fmt_nombre(*p)) });
        }
    }
    s.push_str(" 14");
    Ok(texte(s))
}

const TITRAGE: Noms = &[&["volume_max", "vmax"], &["pke"], &["points"]];

/// titrage(titré, C, V, titrant, C') : courbe et équivalences.
fn titrage(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "titrage";
    let o = opts(a, 5, quoi, TITRAGE)?;
    let ca = c_mol_l(&g_arg(a, 1, quoi)?, quoi)?;
    let va = g_arg(a, 2, quoi)?;
    if !est_dim(&va, VOLUME) {
        return Err(err("titrage(titré, C, V, titrant, C') : V est le volume de solution titrée"));
    }
    let cb = c_mol_l(&g_arg(a, 4, quoi)?, quoi)?;
    let titre = apport_de(a.first().ok_or_else(|| manque(quoi, 0))?, ca, quoi)?;
    let titrant = apport_de(a.get(3).ok_or_else(|| manque(quoi, 3))?, cb, quoi)?;
    let vmax = match opt(&o, &["volume_max", "vmax"]) {
        Some(v) => {
            let g = en_grandeur(v).ok_or_else(|| err("titrage : volume_max attendu"))?;
            Some(if g.unite.est_vide() { g.v } else { r(g.convertir(&va.unite))?.v })
        }
        None => None,
    };
    let pk = pke(&o);
    let t = r(acidobase::titrer(&titre, va.v, &titrant, vmax, pk))?;
    let vol = |v: f64| g_toujours(Grandeur::new(arrondi_sig(v, 10), va.unite.clone()));
    let eqs: Vec<Value> = t.equivalences.iter().map(|e| dict(vec![
        ("volume".into(), vol(e.volume)),
        ("ph".into(), Value::Float(arrondi(e.ph, 2))),
        ("saut".into(), Value::Float(arrondi(e.saut, 2))),
    ])).collect();
    let premiere = t.equivalences.iter().find(|e| e.saut >= 0.5).or(t.equivalences.first());
    let mut v = vec![];
    if let Some(e) = premiere {
        v.push(("volume_equivalence".to_string(), vol(e.volume)));
        v.push(("ph_equivalence".into(), Value::Float(arrondi(e.ph, 2))));
        let demi = {
            let mut m = acidobase::Apport::default();
            m.ajouter(&titre, va.v / (va.v + e.volume / 2.0));
            m.ajouter(&titrant, (e.volume / 2.0) / (va.v + e.volume / 2.0));
            acidobase::ph(&m, pk)
        };
        v.push(("ph_demi_equivalence".into(), Value::Float(arrondi(demi, 2))));
        v.push(("indicateurs".into(), liste(acidobase::indicateurs_pour(e.ph).into_iter().map(texte).collect())));
    }
    v.push(("ph_initial".into(), Value::Float(arrondi(t.ph_initial, 2))));
    v.push(("equivalences".into(), liste(eqs)));
    v.push(("unite_volume".into(), texte(va.unite.to_string())));
    v.push(("volumes".into(), liste(t.volumes.iter().map(|x| Value::Float(arrondi_sig(*x, 10))).collect())));
    v.push(("ph".into(), liste(t.ph.iter().map(|x| Value::Float(arrondi(*x, 3))).collect())));
    Ok(dict(v))
}

fn indicateurs(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if a.is_empty() {
        return Ok(liste(acidobase::INDICATEURS.iter().map(|i| dict(vec![
            ("nom".into(), texte(i.0)),
            ("teinte_acide".into(), texte(i.1)),
            ("zone".into(), liste(vec![Value::Float(i.2), Value::Float(i.3)])),
            ("teinte_basique".into(), texte(i.4)),
        ])).collect()));
    }
    let p = nombre_arg(a, 0, "indicateurs")?;
    Ok(liste(acidobase::indicateurs_pour(p).into_iter().map(texte).collect()))
}

/// L'indicateur dont la zone de virage est la plus centrée sur ce pH.
fn indicateur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let p = nombre_arg(a, 0, "indicateur")?;
    const USUELS: [&str; 10] = ["hélianthine", "vert de bromocrésol", "rouge de méthyle", "bleu de bromothymol", "rouge de phénol",
        "rouge de crésol", "bleu de thymol (2e zone)", "phénolphtaléine", "thymolphtaléine", "jaune d'alizarine R"];
    acidobase::INDICATEURS.iter().filter(|i| USUELS.contains(&i.0) && i.2 <= p && p <= i.3)
        .min_by(|x, y| ((x.2 + x.3) / 2.0 - p).abs().total_cmp(&((y.2 + y.3) / 2.0 - p).abs()))
        .map(|i| texte(i.0))
        .ok_or_else(|| err(format!("indicateur : aucun indicateur ne vire à pH {}", fmt_nombre(p))))
}

// ─── Solubilité ──────────────────────────────────────────────────────────

fn ksp_arg(a: &[Value], quoi: &str) -> FariResult<&'static (&'static str, &'static str, i64, &'static str, i64, f64, f64)> {
    let f = espece_arg(a, 0, quoi)?;
    acidobase::ksp(&f).ok_or_else(|| err(format!("{quoi} : produit de solubilité de {} inconnu", f.afficher())))
}

fn ksp(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(g_toujours(Grandeur::nombre(ksp_arg(a, "ksp")?.5)))
}

/// Concentrations initiales des ions (dictionnaire).
fn ions(d: Option<&Value>, quoi: &str) -> FariResult<Vec<(Formule, f64)>> {
    match d {
        Some(Value::Dict(d)) => d.0.verrou().iter().map(|(k, v)| {
            let f = r(formule::lire(k))?;
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : concentration attendue pour {k}")))?;
            Ok((f, c_mol_l(&g, quoi)?))
        }).collect(),
        _ => Ok(Vec::new()),
    }
}

fn solubilite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = ksp_arg(a, "solubilite")?;
    let ions = ions(a.get(1), "solubilite")?;
    let cation = r(formule::lire(k.1))?;
    let anion = r(formule::lire(k.3))?;
    let c0 = ions.iter().filter(|(f, _)| f.meme_espece(&cation)).map(|(_, c)| c).sum();
    let a0 = ions.iter().filter(|(f, _)| f.meme_espece(&anion)).map(|(_, c)| c).sum();
    let s = acidobase::solubilite(k.5, k.2, k.4, c0, a0);
    Ok(g_toujours(gr(arrondi_sig(s, 6), "mol/L")))
}

fn precipite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = ksp_arg(a, "precipite")?;
    let ions = ions(a.get(1), "precipite")?;
    let cation = r(formule::lire(k.1))?;
    let anion = r(formule::lire(k.3))?;
    let c: f64 = ions.iter().filter(|(f, _)| f.meme_espece(&cation)).map(|(_, c)| c).sum();
    let x: f64 = ions.iter().filter(|(f, _)| f.meme_espece(&anion)).map(|(_, c)| c).sum();
    Ok(Value::Bool(c.powi(k.2 as i32) * x.powi(k.4 as i32) > k.5))
}

// ─── Oxydoréduction ──────────────────────────────────────────────────────

const MILIEU: Noms = &[&["milieu"]];

fn basique(o: &IndexMap<String, Value>) -> FariResult<bool> {
    match opt(o, &["milieu"]) {
        None => Ok(false),
        Some(v) => match normaliser(&v.to_display()).as_str() {
            "acide" => Ok(false),
            "basique" | "base" => Ok(true),
            autre => Err(err(format!("milieu « {autre} » : \"acide\" ou \"basique\""))),
        },
    }
}

fn couple_arg(a: &[Value], i: usize, quoi: &str, basique: bool) -> FariResult<redox::Couple> {
    let t = match a.get(i) {
        Some(Value::Str(s)) => s.clone(),
        Some(v) => return Err(err(format!("{quoi} : couple attendu (texte comme \"Cu2+/Cu\"), pas {}", v.type_name()))),
        None => return Err(manque(quoi, i)),
    };
    let (ox, red) = r(redox::lire_couple(&t))?;
    r(redox::couple(&ox, &red, basique))
}

fn couple_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "couple", MILIEU)?;
    let c = couple_arg(a, 0, "couple", basique(&o)?)?;
    Ok(dict(vec![
        ("oxydant".into(), v_espece(c.ox.clone())),
        ("reducteur".into(), v_espece(c.red.clone())),
        ("demi_equation".into(), v_reaction(c.demi.clone())),
        ("electrons".into(), Value::Int(c.n)),
        ("potentiel_standard".into(), c.e0.map_or(Value::Null, |e| g_toujours(gr(arrondi_sig(e, 8), "V")))),
    ]))
}

fn potentiel_standard(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "potentiel_standard", MILIEU)?;
    let c = couple_arg(a, 0, "potentiel_standard", basique(&o)?)?;
    c.e0.map(|e| g_toujours(gr(arrondi_sig(e, 8), "V"))).ok_or_else(|| err(format!("potentiel_standard : potentiel du couple {} inconnu", c.nom())))
}

fn temperature_opt(o: &IndexMap<String, Value>) -> FariResult<f64> {
    match opt(o, &["temperature", "t"]) {
        Some(v) => Ok(kelvins(&en_grandeur(v).ok_or_else(|| err("température attendue"))?, "température")?.v),
        None => Ok(298.15),
    }
}

/// potentiel(couple, {espèce: concentration…}, {"pH": …, "température": …}).
fn potentiel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "potentiel";
    let o = match a.get(2) {
        Some(Value::Dict(_)) => opts(a, 2, quoi, &[&["ph"], &["temperature", "t"], &["milieu"]])?,
        _ => IndexMap::new(),
    };
    let c = couple_arg(a, 0, quoi, basique(&o)?)?;
    let ph = opt(&o, &["ph"]).and_then(Value::to_number).or_else(|| match a.get(1) {
        Some(Value::Dict(d)) => d.0.verrou().iter().find(|(k, _)| normaliser(k) == "ph").and_then(|(_, v)| v.to_number()),
        _ => None,
    });
    let t = temperature_opt(&o)?;
    let e0 = c.e0.ok_or_else(|| err(format!("{quoi} : potentiel standard du couple {} inconnu", c.nom())))?;
    // Formule de Nernst : E = E° − (RT/nF)·ln Q.
    let ac = activites(&c.demi, a.get(1), ph, quoi)?;
    if ac.iter().any(|(_, a)| *a <= 0.0) {
        return Err(err(format!("{quoi} : concentrations positives attendues")));
    }
    let ln_q: f64 = ac.iter().map(|(k, a)| k * a.ln()).sum();
    let e = e0 - thermo::R * t / (c.n as f64 * redox::F) * ln_q;
    Ok(g_toujours(gr(arrondi_sig(e, 8), "V")))
}

fn demi_equation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "demi_equation", MILIEU)?;
    let c = couple_arg(a, 0, "demi_equation", basique(&o)?)?;
    Ok(v_reaction(c.demi))
}

fn equation_redox(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 2, "equation_redox", MILIEU)?;
    let b = basique(&o)?;
    let c1 = couple_arg(a, 0, "equation_redox", b)?;
    let c2 = couple_arg(a, 1, "equation_redox", b)?;
    let (eq, _) = r(redox::equation(&c1, &c2))?;
    Ok(v_reaction(eq))
}

/// pile(couple, couple, {concentrations}) : pôles, force électromotrice,
/// équation de fonctionnement.
fn pile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "pile";
    let c1 = couple_arg(a, 0, quoi, false)?;
    let c2 = couple_arg(a, 1, quoi, false)?;
    let e1 = c1.e0.ok_or_else(|| err(format!("{quoi} : potentiel du couple {} inconnu", c1.nom())))?;
    let e2 = c2.e0.ok_or_else(|| err(format!("{quoi} : potentiel du couple {} inconnu", c2.nom())))?;
    let avec_conc = matches!(a.get(2), Some(Value::Dict(_)));
    let pot = |c: &redox::Couple, e0: f64| -> FariResult<f64> {
        if !avec_conc {
            return Ok(e0);
        }
        let ac = activites(&c.demi, a.get(2), None, quoi)?;
        let ln_q: f64 = ac.iter().map(|(k, a)| k * a.ln()).sum();
        Ok(e0 - thermo::R * 298.15 / (c.n as f64 * redox::F) * ln_q)
    };
    let (p1, p2) = (pot(&c1, e1)?, pot(&c2, e2)?);
    let (plus, moins, ep, em) = if p1 >= p2 { (&c1, &c2, p1, p2) } else { (&c2, &c1, p2, p1) };
    let (eq, _) = r(redox::equation(plus, moins))?;
    let n = num_integer::lcm(plus.n, moins.n);
    let fem = ep - em;
    let k0 = ((e1.max(e2) - e1.min(e2)) * n as f64 * redox::F / (thermo::R * 298.15)).exp();
    Ok(dict(vec![
        ("pole_positif".into(), texte(plus.nom())),
        ("pole_negatif".into(), texte(moins.nom())),
        ("cathode".into(), texte(plus.nom())),
        ("anode".into(), texte(moins.nom())),
        ("fem".into(), g_toujours(gr(arrondi_sig(fem, 8), "V"))),
        ("equation".into(), v_reaction(eq)),
        ("electrons".into(), Value::Int(n)),
        ("constante_equilibre".into(), g_toujours(Grandeur::nombre(arrondi_sig(k0, 4)))),
    ]))
}

// ─── Cinétique ───────────────────────────────────────────────────────────

fn ordre_arg(a: &[Value], quoi: &str) -> FariResult<u8> {
    let o = nombre_arg(a, 0, quoi)?;
    if ![0.0, 1.0, 2.0].contains(&o) {
        return Err(err(format!("{quoi} : ordre 0, 1 ou 2")));
    }
    Ok(o as u8)
}

/// cinetique(ordre, C0, k, t) : concentration du réactif à l'instant t.
fn cinetique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "cinetique";
    let ordre = ordre_arg(a, quoi)?;
    let c0 = g_arg(a, 1, quoi)?;
    let k = g_arg(a, 2, quoi)?;
    let t = g_arg(a, 3, quoi)?;
    let kt = mul(&k, &t)?;
    let c = match ordre {
        0 => {
            let c = r(grandeur::ajouter(&c0, &kt, -1.0))?;
            if c.v < 0.0 { Grandeur { v: 0.0, ..c } } else { c }
        }
        1 => {
            let x = r(grandeur::sans_unite(&kt))?;
            mul(&c0, &r(grandeur::fonction(&x, |x| (-x).exp(), |x| -(-x).exp()))?)?
        }
        _ => {
            let inv = r(grandeur::ajouter(&div(&Grandeur::nombre(1.0), &c0)?, &kt, 1.0))?;
            div(&Grandeur::nombre(1.0), &inv)?
        }
    };
    Ok(g_v(r(c.convertir(&c0.unite))?))
}

fn temps_demi_reaction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "temps_demi_reaction";
    let ordre = ordre_arg(a, quoi)?;
    let c0 = g_arg(a, 1, quoi)?;
    let k = g_arg(a, 2, quoi)?;
    let t = match ordre {
        0 => div(&c0, &mul(&Grandeur::nombre(2.0), &k)?)?,
        1 => div(&Grandeur::nombre(std::f64::consts::LN_2), &k)?,
        _ => div(&Grandeur::nombre(1.0), &mul(&k, &c0)?)?,
    };
    if !est_dim(&t, DUREE) {
        return Err(err(format!("{quoi} : unités incohérentes entre la concentration et la constante de vitesse ({})", t.afficher())));
    }
    Ok(g_v(conv(&t, "s")?))
}

/// arrhenius(A, Ea, T) = A·exp(−Ea/(R·T)).
fn arrhenius(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "arrhenius";
    let fa = g_arg(a, 0, quoi)?;
    let ea = g_arg(a, 1, quoi)?;
    let t = kelvins(&g_arg(a, 2, quoi)?, quoi)?;
    let x = r(grandeur::sans_unite(&div(&ea, &mul(&r_gaz(), &t)?)?))?;
    let f = r(grandeur::fonction(&x, |x| (-x).exp(), |x| -(-x).exp()))?;
    Ok(g_v(mul(&fa, &f)?))
}

/// energie_activation(k1, T1, k2, T2) = R·ln(k2/k1) / (1/T1 − 1/T2).
fn energie_activation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "energie_activation";
    let k1 = g_arg(a, 0, quoi)?;
    let t1 = kelvins(&g_arg(a, 1, quoi)?, quoi)?;
    let k2 = g_arg(a, 2, quoi)?;
    let t2 = kelvins(&g_arg(a, 3, quoi)?, quoi)?;
    let rapport = r(grandeur::sans_unite(&div(&k2, &k1)?))?;
    let ln = r(grandeur::fonction(&rapport, f64::ln, |x| 1.0 / x))?;
    let inv = r(grandeur::ajouter(&div(&Grandeur::nombre(1.0), &t1)?, &div(&Grandeur::nombre(1.0), &t2)?, -1.0))?;
    if inv.v == 0.0 {
        return Err(err(format!("{quoi} : deux températures différentes attendues")));
    }
    Ok(g_v(conv(&div(&mul(&r_gaz(), &ln)?, &inv)?, "kJ/mol")?))
}

fn reels(v: &Value, quoi: &str) -> FariResult<(Vec<f64>, Option<Unite>)> {
    let Value::List(l) = v else {
        return Err(err(format!("{quoi} : liste attendue")));
    };
    let mut unite = None;
    let mut x = Vec::new();
    for e in l.0.verrou().iter() {
        let g = en_grandeur(e).ok_or_else(|| err(format!("{quoi} : nombres ou grandeurs attendus")))?;
        let g = match &unite {
            None => {
                unite = Some(g.unite.clone());
                g
            }
            Some(u) => r(g.convertir(u))?,
        };
        x.push(g.v);
    }
    Ok((x, unite.filter(|u| !u.est_vide())))
}

/// Régression linéaire y = a·x + b : (a, b, R²).
fn droite(x: &[f64], y: &[f64]) -> (f64, f64, f64) {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
    let pente = sxy / sxx;
    let r2 = if syy == 0.0 { 1.0 } else { sxy * sxy / (sxx * syy) };
    (pente, my - pente * mx, r2)
}

/// ordre_reaction(temps, concentrations) : ajuste C, ln C et 1/C en
/// fonction du temps et garde l'ordre le mieux aligné.
fn ordre_reaction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ordre_reaction";
    let (t, ut) = reels(a.first().ok_or_else(|| manque(quoi, 0))?, quoi)?;
    let (c, uc) = reels(a.get(1).ok_or_else(|| manque(quoi, 1))?, quoi)?;
    if t.len() != c.len() || t.len() < 3 {
        return Err(err(format!("{quoi} : au moins trois mesures, autant de temps que de concentrations")));
    }
    if c.iter().any(|x| *x <= 0.0) {
        return Err(err(format!("{quoi} : concentrations positives attendues")));
    }
    let ln: Vec<f64> = c.iter().map(|x| x.ln()).collect();
    let inv: Vec<f64> = c.iter().map(|x| 1.0 / x).collect();
    let fits = [droite(&t, &c), droite(&t, &ln), droite(&t, &inv)];
    let meilleur = (0..3).max_by(|i, j| fits[*i].2.total_cmp(&fits[*j].2)).unwrap_or(1);
    let k = match meilleur {
        0 => -fits[0].0,
        1 => -fits[1].0,
        _ => fits[2].0,
    };
    let unite_k = match (&ut, &uc) {
        (Some(ut), Some(uc)) => {
            let s = match meilleur {
                0 => format!("({uc})/({ut})"),
                1 => format!("1/({ut})"),
                _ => format!("1/(({uc})·({ut}))"),
            };
            unite::lire(&s).ok()
        }
        _ => None,
    };
    let kv = match unite_k {
        Some(uk) => g_toujours(Grandeur::new(arrondi_sig(k, 8), uk)),
        None => Value::Float(arrondi_sig(k, 8)),
    };
    Ok(dict(vec![
        ("ordre".into(), Value::Int(meilleur as i64)),
        ("k".into(), kv),
        ("r2".into(), dict((0..3).map(|i| (i.to_string(), Value::Float(arrondi(fits[i].2, 6)))).collect())),
    ]))
}

// ─── Attributs ───────────────────────────────────────────────────────────

pub const ATTRIBUTS_ELEMENT: &[&str] = &[
    "symbole", "nom", "nom_anglais", "z", "numero_atomique", "masse_molaire", "groupe", "periode", "bloc", "famille",
    "configuration", "configuration_complete", "electrons_valence", "electronegativite", "rayon", "energie_ionisation",
    "affinite_electronique", "nombres_oxydation", "etat", "fusion", "ebullition", "masse_volumique", "decouverte", "couleur",
    "isotopes", "metal", "radioactif", "protons", "electrons",
];
pub const ATTRIBUTS_NOYAU: &[&str] = &[
    "z", "a", "protons", "neutrons", "nucleons", "symbole", "nom", "element", "masse", "abondance", "stable", "demi_vie",
    "desintegration", "fils", "energie_liaison", "energie_liaison_par_nucleon",
];
pub const ATTRIBUTS_ESPECE: &[&str] = &[
    "formule", "brute", "nom", "masse_molaire", "charge", "etat", "composition", "atomes", "electrons", "empirique",
];
pub const ATTRIBUTS_REACTION: &[&str] = &["reactifs", "produits", "coefficients", "especes", "equilibree", "inverse", "texte"];

fn inconnu(nom: &str, quoi: &str, liste: &[&str]) -> crate::error::FariError {
    let mut e = err(format!("Attribut '{nom}' introuvable sur {quoi}."));
    if let Some(p) = crate::error::suggest(nom, liste.iter().copied()) {
        e = e.with_hint(p);
    }
    e
}

fn opt_g(x: Option<f64>, unite: &str) -> Value {
    x.map_or(Value::Null, |v| g_toujours(gr(v, unite)))
}

pub fn attribut(x: &Valeur, nom: &str) -> FariResult<Value> {
    let nom = normaliser(nom);
    match x {
        Valeur::Element(z) => {
            let e = element::par_z(*z as u32).ok_or_else(|| err("élément"))?;
            let conf = || element::configuration(e.z, 0).unwrap_or_default();
            Ok(match nom.as_str() {
                "symbole" => texte(e.sym),
                "nom" => texte(e.nom),
                "nom_anglais" => texte(e.nom_en),
                "z" | "numero" | "numero_atomique" | "protons" => Value::Int(e.z as i64),
                "electrons" => Value::Int(e.z as i64),
                "masse_molaire" => g_toujours(gr(e.masse, "g/mol")),
                "masse_atomique" => g_toujours(gr(e.masse, "u")),
                "groupe" => element::groupe(e.z).map_or(Value::Null, |g| Value::Int(g as i64)),
                "periode" => Value::Int(element::periode(e.z) as i64),
                "bloc" => texte(element::bloc(e.z).to_string()),
                "famille" => texte(e.famille),
                "configuration" => texte(element::ecrire_abregee(&conf(), true)),
                "configuration_complete" => texte(element::ecrire(&conf())),
                "electrons_valence" => Value::Int(element::electrons_valence(e.z) as i64),
                "electronegativite" => e.electronegativite.map_or(Value::Null, Value::Float),
                "rayon" | "rayon_atomique" => opt_g(e.rayon, "pm"),
                "energie_ionisation" | "ionisation" => opt_g(e.ionisation, "eV"),
                "affinite_electronique" | "affinite" => opt_g(e.affinite, "eV"),
                "nombres_oxydation" | "oxydation" => liste(e.oxydation.iter().map(|n| Value::Int(*n as i64)).collect()),
                "etat" => texte(e.etat),
                "fusion" | "temperature_fusion" => opt_g(e.fusion, "K"),
                "ebullition" | "temperature_ebullition" => opt_g(e.ebullition, "K"),
                "masse_volumique" => opt_g(e.masse_volumique, "g/cm³"),
                "decouverte" => Value::Int(e.decouverte as i64),
                "couleur" => texte(format!("#{}", e.couleur)),
                "isotopes" => liste(element::isotopes(e.z).iter().filter(|n| n.abondance > 0.0).map(|n| v_noyau(Noyau { z: n.z, a: n.a, iso: ' ' })).collect()),
                "metal" => Value::Bool(element::est_metal(e)),
                "radioactif" => Value::Bool(e.radioactif),
                autre => return Err(inconnu(autre, "un élément", ATTRIBUTS_ELEMENT)),
            })
        }
        Valeur::Noyau(n) => {
            let nuc = element::nucleide(n.z, n.a);
            Ok(match nom.as_str() {
                "z" | "protons" | "numero_atomique" => Value::Int(n.z as i64),
                "a" | "nucleons" | "nombre_de_masse" => Value::Int(n.a as i64),
                "neutrons" | "n" => Value::Int(n.a as i64 - n.z as i64),
                "symbole" | "texte" => texte(nucleaire::ecrire(*n, false)),
                "notation" => texte(nucleaire::ecrire(*n, true)),
                "nom" => texte(nucleaire::nom(*n)),
                "element" => v_element(n.z),
                "masse" => nuc.map_or(Value::Null, |x| g_toujours(gr(x.masse, "u"))),
                "abondance" => match nuc {
                    Some(x) if x.abondance >= 0.0 => g_toujours(gr(arrondi_sig(x.abondance * 100.0, 10), "%")),
                    _ => g_toujours(gr(0.0, "%")),
                },
                "stable" => Value::Bool(nucleaire::stable(*n)),
                "demi_vie" => match nucleaire::donnees(*n) {
                    Some(d) if d.demi_vie.is_finite() => g_toujours(g_demi_vie(&d, false)),
                    _ => Value::Null,
                },
                "desintegration" | "mode" => nucleaire::principal(*n).filter(|_| !nucleaire::stable(*n)).map_or(Value::Null, |m| texte(nucleaire::nom_mode(m))),
                "fils" => nucleaire::principal(*n).filter(|_| !nucleaire::stable(*n)).and_then(|m| nucleaire::fils(*n, m)).map_or(Value::Null, v_noyau),
                "energie_liaison" => nuc.map_or(Value::Null, |x| g_toujours(gr(arrondi_sig(element::energie_liaison(x), 9), "MeV"))),
                "energie_liaison_par_nucleon" => nuc.map_or(Value::Null, |x| g_toujours(gr(arrondi_sig(element::energie_liaison(x) / n.a as f64, 9), "MeV"))),
                autre => return Err(inconnu(autre, "un nucléide", ATTRIBUTS_NOYAU)),
            })
        }
        Valeur::Espece(f) => Ok(match nom.as_str() {
            "formule" | "texte" => texte(f.ecriture.clone()),
            "brute" | "formule_brute" => texte(f.brute()),
            "empirique" | "formule_empirique" => v_espece(f.empirique()),
            "nom" => noms::nom(f).map_or(Value::Null, texte),
            "masse_molaire" => g_toujours(masse_molaire_de(f, false)?),
            "charge" => Value::Int(f.charge as i64),
            "etat" => f.etat.map_or(Value::Null, |e| texte(e.nom())),
            "composition" => dict(atomes_hill(f).into_iter().map(|(at, k)| (formule::symbole(at), Value::Int(k))).collect()),
            "atomes" | "nombre_atomes" => Value::Int(f.nombre_atomes()),
            "electrons" => Value::Int(f.electrons()),
            autre => return Err(inconnu(autre, "une espèce", ATTRIBUTS_ESPECE)),
        }),
        Valeur::Reaction(x) => Ok(match nom.as_str() {
            "reactifs" => liste(x.reactifs.iter().map(|t| v_espece(t.espece.clone())).collect()),
            "produits" => liste(x.produits.iter().map(|t| v_espece(t.espece.clone())).collect()),
            "especes" => liste(x.termes().map(|t| v_espece(t.espece.clone())).collect()),
            "coefficients" => liste(x.termes().map(|t| v_coef(t.coef)).collect()),
            "equilibree" => Value::Bool(x.est_equilibree()),
            "inverse" => v_reaction(x.inverse()),
            "texte" => texte(x.afficher()),
            autre => return Err(inconnu(autre, "une réaction", ATTRIBUTS_REACTION)),
        }),
        _ => Err(err("attribut")),
    }
}

