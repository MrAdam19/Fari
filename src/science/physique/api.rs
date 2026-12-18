//! Fonctions Fari de la physique : mécanique, fluides, électricité
//! (circuits), optique, ondes et son, thermique, relativité, physique
//! atomique, matériaux, simulations.

use std::f64::consts::PI;
use std::sync::{Arc, Mutex};

use indexmap::IndexMap;

use super::circuit::{self, Composant, Sorte};
use super::materiaux::{self, Materiau};
use super::simulation::{self, Corps, Lien, Paroi, Point, Ressort, Simulation, Vec3};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::{opt, options, verifier_options, Noms};
use crate::science::constantes;
use crate::science::dimension::Dim;
use crate::science::grandeur::{self, fmt_nombre, Grandeur};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_toujours, g_v, normaliser, Api, Quand, Valeur};
use crate::value::{FariDict, FariList, Value, Verrou as _};

use Quand::{Si, Toujours};

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Mécanique
    (&["poids"], poids, Toujours),
    (&["energie_cinetique", "énergie_cinétique"], energie_cinetique, Toujours),
    (&["energie_potentielle", "énergie_potentielle"], energie_potentielle, Toujours),
    (&["energie_elastique", "énergie_élastique"], energie_elastique, Toujours),
    (&["quantite_mouvement", "quantité_mouvement"], quantite_mouvement, Si(pas_simulation)),
    (&["chute_libre"], chute_libre, Toujours),
    (&["projectile"], projectile, Toujours),
    (&["periode_pendule", "période_pendule"], periode_pendule, Toujours),
    (&["periode_ressort", "période_ressort"], periode_ressort, Toujours),
    (&["force_gravitation"], force_gravitation, Toujours),
    (&["champ_gravitation", "pesanteur"], champ_gravitation, Toujours),
    (&["vitesse_orbitale"], vitesse_orbitale, Toujours),
    (&["periode_orbitale", "période_orbitale"], periode_orbitale, Toujours),
    (&["vitesse_liberation", "vitesse_libération"], vitesse_liberation, Toujours),
    (&["force_centripete", "force_centripète"], force_centripete, Toujours),
    (&["choc"], collision, Toujours),
    (&["collision"], collision, Quand::AvecGrandeur),
    (&["travail"], travail, Toujours),
    // Fluides
    (&["pression_hydrostatique"], pression_hydrostatique, Toujours),
    (&["poussee_archimede", "poussée_archimède"], poussee_archimede, Toujours),
    (&["reynolds", "nombre_reynolds"], reynolds, Toujours),
    // Électricité
    (&["loi_ohm"], loi_ohm, Toujours),
    (&["puissance_electrique", "puissance_électrique"], puissance_electrique, Toujours),
    (&["serie", "série"], serie, Toujours),
    (&["parallele", "parallèle", "derivation", "dérivation"], parallele, Toujours),
    (&["resistance_fil", "résistance_fil"], resistance_fil, Toujours),
    (&["circuit"], circuit_f, Toujours),
    (&["circuit_rc"], circuit_rc, Toujours),
    (&["circuit_rl"], circuit_rl, Toujours),
    (&["circuit_rlc"], circuit_rlc, Toujours),
    (&["force_coulomb"], force_coulomb, Toujours),
    (&["champ_electrique", "champ_électrique"], champ_electrique, Toujours),
    (&["energie_condensateur", "énergie_condensateur"], energie_condensateur, Toujours),
    (&["energie_bobine", "énergie_bobine"], energie_bobine, Toujours),
    // Optique
    (&["lentille"], lentille, Toujours),
    (&["vergence"], vergence, Toujours),
    (&["refraction", "réfraction"], refraction, Toujours),
    (&["angle_limite"], angle_limite, Toujours),
    (&["interfrange"], interfrange, Toujours),
    (&["diffraction"], diffraction, Toujours),
    (&["reseau", "réseau"], reseau, Toujours),
    (&["energie_photon", "énergie_photon"], energie_photon, Toujours),
    (&["couleur_lumiere", "couleur_lumière"], couleur_lumiere, Toujours),
    (&["effet_photoelectrique", "effet_photoélectrique"], effet_photoelectrique, Toujours),
    // Ondes et son
    (&["vitesse_son"], vitesse_son, Toujours),
    (&["doppler"], doppler, Toujours),
    (&["niveau_sonore"], niveau_sonore, Toujours),
    (&["intensite_sonore", "intensité_sonore"], intensite_sonore, Toujours),
    (&["somme_niveaux"], somme_niveaux, Toujours),
    (&["frequences_corde", "fréquences_corde"], frequences_corde, Toujours),
    (&["battements"], battements, Toujours),
    // Thermique
    (&["chaleur"], chaleur, Toujours),
    (&["chaleur_latente"], chaleur_latente, Toujours),
    (&["changement_etat", "changement_état"], changement_etat, Toujours),
    (&["equilibre_thermique", "équilibre_thermique"], equilibre_thermique, Toujours),
    (&["rendement_carnot"], rendement_carnot, Toujours),
    (&["flux_thermique"], flux_thermique, Toujours),
    (&["rayonnement"], rayonnement, Toujours),
    (&["loi_wien"], loi_wien, Toujours),
    // Matériaux
    (&["materiau", "matériau"], materiau, Toujours),
    (&["materiaux", "matériaux"], materiaux_f, Toujours),
    (&["masse_volumique"], masse_volumique, Toujours),
    (&["capacite_thermique_massique", "capacité_thermique_massique"], capacite_thermique_massique, Toujours),
    (&["conductivite_thermique", "conductivité_thermique"], conductivite_thermique, Toujours),
    (&["resistivite", "résistivité"], resistivite, Toujours),
    (&["indice_refraction", "indice_réfraction"], indice_refraction, Toujours),
    // Relativité
    (&["facteur_lorentz"], facteur_lorentz, Toujours),
    (&["dilatation_temps"], dilatation_temps, Toujours),
    (&["contraction_longueur"], contraction_longueur, Toujours),
    (&["energie_masse", "énergie_masse"], energie_masse, Toujours),
    (&["energie_relativiste", "énergie_relativiste"], energie_relativiste, Toujours),
    (&["addition_vitesses"], addition_vitesses, Toujours),
    // Physique atomique
    (&["longueur_onde_de_broglie", "de_broglie"], de_broglie, Toujours),
    (&["niveau_hydrogene", "niveau_hydrogène"], niveau_hydrogene, Toujours),
    (&["raie_hydrogene", "raie_hydrogène"], raie_hydrogene, Toujours),
    (&["serie_hydrogene", "série_hydrogène"], serie_hydrogene, Toujours),
    // Simulations
    (&["simulation"], simulation_f, Toujours),
    (&["corps"], sim_corps, Si(premier_simulation)),
    (&["ressort"], sim_ressort, Si(premier_simulation)),
    (&["lien"], sim_lien, Si(premier_simulation)),
    (&["sol"], sim_sol, Si(premier_simulation)),
    (&["boite", "boîte"], sim_boite, Si(premier_simulation)),
    (&["force"], sim_force, Si(premier_simulation)),
    (&["avancer"], sim_avancer, Si(premier_simulation)),
    (&["animer"], sim_animer, Si(premier_simulation)),
    (&["energie", "énergie"], sim_energie, Si(premier_simulation)),
    (&["trajectoire"], sim_trajectoire, Si(premier_simulation_ou_corps)),
];

fn premier_simulation(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Science(s)) if matches!(**s, Valeur::Simulation(_)))
}

fn premier_simulation_ou_corps(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Science(s)) if matches!(**s, Valeur::Simulation(_) | Valeur::Corps(..)))
}

fn pas_simulation(a: &[Value]) -> bool {
    !premier_simulation(a)
}

// ─── Aides ───────────────────────────────────────────────────────────────

fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

fn gr(v: f64, unite: &str) -> Grandeur {
    Grandeur::new(v, u(unite))
}

fn r<T>(x: Result<T, String>) -> FariResult<T> {
    x.map_err(err)
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(Arc::new(Mutex::new(v))))
}

fn dict(paires: Vec<(String, Value)>) -> Value {
    Value::Dict(FariDict(Arc::new(Mutex::new(paires.into_iter().collect()))))
}

fn texte(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

fn nommer(i: usize) -> &'static str {
    ["premier", "deuxième", "troisième", "quatrième", "cinquième"].get(i).copied().unwrap_or("dernier")
}

fn g_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(v) => en_grandeur(v).ok_or_else(|| err(format!("{quoi} : le {} argument doit être un nombre ou une grandeur, pas {}", nommer(i), v.type_name()))),
        None => Err(err(format!("{quoi} : {} argument manquant", nommer(i)))),
    }
}

/// Grandeur de la dimension attendue ; un nombre seul est pris dans
/// l'unité SI indiquée.
fn dim_arg(a: &[Value], i: usize, quoi: &str, unite_si: &str, nature: &str) -> FariResult<Grandeur> {
    let g = g_arg(a, i, quoi)?;
    grandeur_de(&g, unite_si, nature, quoi)
}

fn grandeur_de(g: &Grandeur, unite_si: &str, nature: &str, quoi: &str) -> FariResult<Grandeur> {
    let cible = u(unite_si);
    if g.unite.est_vide() && g.dim().est_nulle() && !cible.dim().est_nulle() {
        return Ok(Grandeur { unite: cible, ..g.clone() });
    }
    if g.dim() != cible.dim() {
        return Err(err(format!("{quoi} : {nature} attendue, pas {}", g.afficher())));
    }
    Ok(g.clone())
}

fn si(g: &Grandeur, unite_si: &str) -> FariResult<f64> {
    r(g.convertir(&u(unite_si))).map(|g| g.v)
}

fn mul(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::multiplier(a, b))
}

fn div(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::diviser(a, b))
}

fn add(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::ajouter(a, b, 1.0))
}

fn sub(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::ajouter(a, b, -1.0))
}

fn nb(x: f64) -> Grandeur {
    Grandeur::nombre(x)
}

/// Racine carrée, en passant par les unités SI si l'unité n'en a pas
/// (`mH·µF`).
fn racine(g: &Grandeur) -> FariResult<Grandeur> {
    grandeur::puissance(g, 0.5).or_else(|_| {
        let s = g.convertir(&Unite::si(&g.dim()))?;
        grandeur::puissance(&s, 0.5)
    }).map_err(err)
}

fn conv(g: &Grandeur, unite: &str) -> FariResult<Grandeur> {
    r(g.convertir(&u(unite)))
}

fn sans_unite(g: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::sans_unite(g))
}

fn fonction(g: &Grandeur, f: fn(f64) -> f64, df: fn(f64) -> f64) -> FariResult<Grandeur> {
    r(grandeur::fonction(g, f, df))
}

fn constante(nom: &str) -> Grandeur {
    constantes::trouver(nom).map(constantes::valeur).unwrap_or_else(|| nb(f64::NAN))
}

fn opts(a: &[Value], i: usize, quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    let o = options(a, i);
    verifier_options(&o, quoi, &[admises])?;
    Ok(o)
}

/// Le dictionnaire d'options s'il est en dernier.
fn opts_fin(a: &[Value], quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    match a.last() {
        Some(Value::Dict(_)) => opts(a, a.len() - 1, quoi, admises),
        _ => Ok(IndexMap::new()),
    }
}

fn sans_opts(a: &[Value]) -> &[Value] {
    match a.last() {
        Some(Value::Dict(_)) => &a[..a.len() - 1],
        _ => a,
    }
}

fn opt_g(o: &IndexMap<String, Value>, noms: &[&str], unite_si: &str, nature: &str, quoi: &str) -> FariResult<Option<Grandeur>> {
    match opt(o, noms) {
        Some(v) => {
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : {nature} attendue pour « {} »", noms[0])))?;
            grandeur_de(&g, unite_si, nature, quoi).map(Some)
        }
        None => Ok(None),
    }
}

fn pesanteur(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<Grandeur> {
    Ok(opt_g(o, &["g", "pesanteur"], "m/s²", "accélération", quoi)?.unwrap_or_else(|| constante("g")))
}

/// Angle en radians : grandeur d'angle, ou nombre (en radians, comme
/// `45°` dans le code, qui vaut π/4).
fn angle_rad(g: &Grandeur) -> FariResult<f64> {
    if g.unite.est_vide() {
        return Ok(g.v);
    }
    si(g, "rad")
}

fn deg(x: f64) -> Grandeur {
    gr(arrondi_sig(x.to_degrees(), 12), "°")
}

fn arrondi_sig(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let e = x.abs().log10().floor() as i32;
    let k = 10f64.powi(n - 1 - e);
    (x * k).round() / k
}

fn propre(g: Grandeur) -> Grandeur {
    if g.inc.is_empty() {
        Grandeur { v: arrondi_sig(g.v, 12), ..g }
    } else {
        g
    }
}

fn sortie(g: Grandeur, unite: &str) -> FariResult<Value> {
    Ok(g_v(propre(conv(&g, unite)?)))
}

const L: Dim = Dim::de(1, 0, 0, 0, 0, 0, 0);

// ─── Mécanique ───────────────────────────────────────────────────────────

const G_OPT: Noms = &[&["g", "pesanteur"]];

fn poids(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts_fin(a, "poids", G_OPT)?;
    let m = dim_arg(a, 0, "poids", "kg", "masse")?;
    sortie(mul(&m, &pesanteur(&o, "poids")?)?, "N")
}

fn energie_cinetique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "energie_cinetique", "kg", "masse")?;
    let v = dim_arg(a, 1, "energie_cinetique", "m/s", "vitesse")?;
    sortie(mul(&nb(0.5), &mul(&m, &mul(&v, &v)?)?)?, "J")
}

fn energie_potentielle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts_fin(a, "energie_potentielle", G_OPT)?;
    let m = dim_arg(a, 0, "energie_potentielle", "kg", "masse")?;
    let h = dim_arg(a, 1, "energie_potentielle", "m", "hauteur")?;
    sortie(mul(&mul(&m, &pesanteur(&o, "energie_potentielle")?)?, &h)?, "J")
}

fn energie_elastique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = dim_arg(a, 0, "energie_elastique", "N/m", "raideur")?;
    let x = dim_arg(a, 1, "energie_elastique", "m", "allongement")?;
    sortie(mul(&nb(0.5), &mul(&k, &mul(&x, &x)?)?)?, "J")
}

fn quantite_mouvement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "quantite_mouvement", "kg", "masse")?;
    let v = dim_arg(a, 1, "quantite_mouvement", "m/s", "vitesse")?;
    sortie(mul(&m, &v)?, "kg·m/s")
}

const CHUTE: Noms = &[&["g", "pesanteur"], &["vitesse_initiale", "v0"]];

/// chute_libre(h) : durée et vitesse d'arrivée (sans frottement).
fn chute_libre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "chute_libre";
    let o = opts_fin(a, quoi, CHUTE)?;
    let h = dim_arg(a, 0, quoi, "m", "hauteur")?;
    let g = pesanteur(&o, quoi)?;
    let v0 = opt_g(&o, &["vitesse_initiale", "v0"], "m/s", "vitesse", quoi)?.unwrap_or_else(|| gr(0.0, "m/s"));
    // v² = v0² + 2gh ; t = (v − v0)/g
    let v = racine(&add(&mul(&v0, &v0)?, &mul(&nb(2.0), &mul(&g, &h)?)?)?)?;
    let t = div(&sub(&v, &v0)?, &g)?;
    Ok(dict(vec![("duree".into(), sortie(t, "s")?), ("vitesse".into(), sortie(v, "m/s")?)]))
}

const PROJECTILE: Noms = &[&["g", "pesanteur"], &["hauteur", "h0"]];

/// projectile(v0, angle, {"hauteur": h0}) : portée, flèche, durée.
fn projectile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "projectile";
    let o = opts_fin(a, quoi, PROJECTILE)?;
    let v0 = dim_arg(a, 0, quoi, "m/s", "vitesse")?;
    let ang = angle_rad(&g_arg(a, 1, quoi)?)?;
    let g = si(&pesanteur(&o, quoi)?, "m/s²")?;
    let h0 = opt_g(&o, &["hauteur", "h0"], "m", "hauteur", quoi)?.map(|h| si(&h, "m")).transpose()?.unwrap_or(0.0);
    let v = si(&v0, "m/s")?;
    let (vx, vy) = (v * ang.cos(), v * ang.sin());
    let t_sommet = (vy / g).max(0.0);
    let hmax = h0 + vy * t_sommet - 0.5 * g * t_sommet * t_sommet;
    // y(t) = h0 + vy t − g t²/2 = 0
    let disc = vy * vy + 2.0 * g * h0;
    if disc < 0.0 {
        return Err(err("projectile : le projectile ne retombe pas au niveau 0"));
    }
    let t = (vy + disc.sqrt()) / g;
    let vimpact = (vx * vx + (vy - g * t).powi(2)).sqrt();
    Ok(dict(vec![
        ("portee".into(), g_v(gr(arrondi_sig(vx * t, 12), "m"))),
        ("hauteur_max".into(), g_v(gr(arrondi_sig(hmax, 12), "m"))),
        ("duree".into(), g_v(gr(arrondi_sig(t, 12), "s"))),
        ("temps_sommet".into(), g_v(gr(arrondi_sig(t_sommet, 12), "s"))),
        ("vitesse_impact".into(), g_v(gr(arrondi_sig(vimpact, 12), "m/s"))),
    ]))
}

/// Moyenne arithmético-géométrique.
fn agm(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..60 {
        let (x, y) = ((a + b) / 2.0, (a * b).sqrt());
        a = x;
        b = y;
        if (a - b).abs() <= 1e-16 * a {
            break;
        }
    }
    a
}

const PENDULE: Noms = &[&["g", "pesanteur"], &["amplitude"]];

/// Période d'un pendule simple : exacte pour une amplitude donnée
/// (intégrale elliptique), 2π√(L/g) pour les petites oscillations.
fn periode_pendule(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "periode_pendule";
    let o = opts_fin(a, quoi, PENDULE)?;
    let l = dim_arg(a, 0, quoi, "m", "longueur")?;
    let g = pesanteur(&o, quoi)?;
    let t0 = mul(&nb(2.0 * PI), &racine(&div(&l, &g)?)?)?;
    let facteur = match opt(&o, &["amplitude"]) {
        Some(v) => {
            let th = angle_rad(&en_grandeur(v).ok_or_else(|| err("periode_pendule : amplitude attendue (angle)"))?)?;
            if !(0.0..PI).contains(&th.abs()) {
                return Err(err("periode_pendule : amplitude entre 0 et 180°"));
            }
            // T = T0 · (2/π) K(k), K(k) = π / (2 AGM(1, √(1−k²))), k = sin(θ/2)
            let k = (th / 2.0).sin();
            1.0 / agm(1.0, (1.0 - k * k).sqrt())
        }
        None => 1.0,
    };
    sortie(mul(&t0, &nb(facteur))?, "s")
}

fn periode_ressort(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "periode_ressort", "kg", "masse")?;
    let k = dim_arg(a, 1, "periode_ressort", "N/m", "raideur")?;
    sortie(mul(&nb(2.0 * PI), &racine(&div(&m, &k)?)?)?, "s")
}

fn force_gravitation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "force_gravitation";
    let m1 = dim_arg(a, 0, quoi, "kg", "masse")?;
    let m2 = dim_arg(a, 1, quoi, "kg", "masse")?;
    let d = dim_arg(a, 2, quoi, "m", "distance")?;
    sortie(div(&mul(&constante("G"), &mul(&m1, &m2)?)?, &mul(&d, &d)?)?, "N")
}

fn champ_gravitation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "champ_gravitation", "kg", "masse")?;
    let d = dim_arg(a, 1, "champ_gravitation", "m", "distance")?;
    sortie(div(&mul(&constante("G"), &m)?, &mul(&d, &d)?)?, "m/s²")
}

fn vitesse_orbitale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "vitesse_orbitale", "kg", "masse")?;
    let d = dim_arg(a, 1, "vitesse_orbitale", "m", "rayon")?;
    sortie(racine(&div(&mul(&constante("G"), &m)?, &d)?)?, "m/s")
}

/// Troisième loi de Kepler : T = 2π √(a³/GM).
fn periode_orbitale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "periode_orbitale", "kg", "masse")?;
    let d = dim_arg(a, 1, "periode_orbitale", "m", "demi-grand axe")?;
    let t = mul(&nb(2.0 * PI), &racine(&div(&mul(&d, &mul(&d, &d)?)?, &mul(&constante("G"), &m)?)?)?)?;
    let s = si(&t, "s")?;
    let unite = if s >= 2.0 * 86_400.0 * 365.25 { "a" } else if s >= 2.0 * 86_400.0 { "j" } else if s >= 2.0 * 3600.0 { "h" } else if s >= 120.0 { "min" } else { "s" };
    sortie(t, unite)
}

fn vitesse_liberation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "vitesse_liberation", "kg", "masse")?;
    let d = dim_arg(a, 1, "vitesse_liberation", "m", "rayon")?;
    sortie(racine(&div(&mul(&nb(2.0), &mul(&constante("G"), &m)?)?, &d)?)?, "m/s")
}

fn force_centripete(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "force_centripete", "kg", "masse")?;
    let v = dim_arg(a, 1, "force_centripete", "m/s", "vitesse")?;
    let d = dim_arg(a, 2, "force_centripete", "m", "rayon")?;
    sortie(div(&mul(&m, &mul(&v, &v)?)?, &d)?, "N")
}

/// choc(m1, v1, m2, v2, {"rebond": e}) : vitesses après un choc
/// frontal (e = 1 élastique, 0 mou).
fn collision(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "choc";
    let o = opts_fin(a, quoi, &[&["rebond", "restitution", "e"]])?;
    let m1 = si(&dim_arg(a, 0, quoi, "kg", "masse")?, "kg")?;
    let v1 = si(&dim_arg(a, 1, quoi, "m/s", "vitesse")?, "m/s")?;
    let m2 = si(&dim_arg(a, 2, quoi, "kg", "masse")?, "kg")?;
    let v2 = si(&dim_arg(a, 3, quoi, "m/s", "vitesse")?, "m/s")?;
    let e = opt(&o, &["rebond", "restitution", "e"]).and_then(Value::to_number).unwrap_or(1.0);
    let p = m1 * v1 + m2 * v2;
    let w1 = (p + m2 * e * (v2 - v1)) / (m1 + m2);
    let w2 = (p + m1 * e * (v1 - v2)) / (m1 + m2);
    Ok(liste(vec![g_v(gr(arrondi_sig(w1, 12), "m/s")), g_v(gr(arrondi_sig(w2, 12), "m/s"))]))
}

fn travail(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = dim_arg(a, 0, "travail", "N", "force")?;
    let d = dim_arg(a, 1, "travail", "m", "déplacement")?;
    let ang = match a.get(2) {
        Some(Value::Dict(_)) | None => 0.0,
        Some(_) => angle_rad(&g_arg(a, 2, "travail")?)?,
    };
    sortie(mul(&mul(&f, &d)?, &nb(ang.cos()))?, "J")
}

// ─── Fluides ─────────────────────────────────────────────────────────────

const FLUIDE: Noms = &[&["fluide", "masse_volumique", "rho"], &["g", "pesanteur"], &["pression_surface", "p0"]];

fn rho_fluide(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<Grandeur> {
    match opt(o, &["fluide", "masse_volumique", "rho"]) {
        None => Ok(gr(998.0, "kg/m³")),
        Some(Value::Str(s)) => {
            let m = materiau_de(s, quoi)?;
            m.masse_volumique.map(|x| gr(x, "kg/m³")).ok_or_else(|| err(format!("{quoi} : masse volumique de « {} » inconnue", m.nom)))
        }
        Some(v) => grandeur_de(&en_grandeur(v).ok_or_else(|| err(format!("{quoi} : masse volumique attendue")))?, "kg/m³", "masse volumique", quoi),
    }
}

/// Pression due à une hauteur de fluide (eau par défaut), plus la pression
/// à la surface si elle est donnée.
fn pression_hydrostatique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "pression_hydrostatique";
    let o = opts_fin(a, quoi, FLUIDE)?;
    let h = dim_arg(a, 0, quoi, "m", "profondeur")?;
    let mut p = mul(&mul(&rho_fluide(&o, quoi)?, &pesanteur(&o, quoi)?)?, &h)?;
    if let Some(p0) = opt_g(&o, &["pression_surface", "p0"], "Pa", "pression", quoi)? {
        p = add(&p, &p0)?;
    }
    let unite = if si(&p, "Pa")?.abs() >= 1e5 { "bar" } else if si(&p, "Pa")?.abs() >= 1e3 { "kPa" } else { "Pa" };
    sortie(p, unite)
}

fn poussee_archimede(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "poussee_archimede";
    let o = opts_fin(a, quoi, FLUIDE)?;
    let v = dim_arg(a, 0, quoi, "m³", "volume")?;
    sortie(mul(&mul(&rho_fluide(&o, quoi)?, &pesanteur(&o, quoi)?)?, &v)?, "N")
}

/// reynolds(ρ, v, L, μ) = ρvL/μ.
fn reynolds(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "reynolds";
    let rho = dim_arg(a, 0, quoi, "kg/m³", "masse volumique")?;
    let v = dim_arg(a, 1, quoi, "m/s", "vitesse")?;
    let l = dim_arg(a, 2, quoi, "m", "longueur")?;
    let mu = dim_arg(a, 3, quoi, "Pa·s", "viscosité dynamique")?;
    let re = sans_unite(&div(&mul(&mul(&rho, &v)?, &l)?, &mu)?)?;
    Ok(g_toujours(propre(re)))
}

// ─── Électricité ─────────────────────────────────────────────────────────

const TENSION: Dim = Dim::de(2, 1, -3, -1, 0, 0, 0);
const INTENSITE: Dim = Dim::de(0, 0, 0, 1, 0, 0, 0);
const RESISTANCE: Dim = Dim::de(2, 1, -3, -2, 0, 0, 0);
const CAPACITE: Dim = Dim::de(-2, -1, 4, 2, 0, 0, 0);

fn trouver_dim(g: &[Grandeur], d: Dim) -> Option<Grandeur> {
    g.iter().find(|x| x.dim() == d).cloned()
}

fn grandeurs(a: &[Value], quoi: &str) -> FariResult<Vec<Grandeur>> {
    sans_opts(a).iter().enumerate().map(|(i, _)| g_arg(a, i, quoi)).collect()
}

/// loi_ohm : deux grandeurs parmi U, R, I → la troisième.
fn loi_ohm(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = grandeurs(a, "loi_ohm")?;
    let (uu, rr, ii) = (trouver_dim(&g, TENSION), trouver_dim(&g, RESISTANCE), trouver_dim(&g, INTENSITE));
    match (uu, rr, ii) {
        (None, Some(r_), Some(i)) => sortie(mul(&r_, &i)?, "V"),
        (Some(u_), None, Some(i)) => sortie(div(&u_, &i)?, "Ω"),
        (Some(u_), Some(r_), None) => sortie(div(&u_, &r_)?, "A"),
        _ => Err(err("loi_ohm : deux grandeurs parmi une tension (V), une résistance (Ω) et une intensité (A)")),
    }
}

/// puissance_electrique : deux grandeurs parmi U, I, R → P.
fn puissance_electrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = grandeurs(a, "puissance_electrique")?;
    let (uu, rr, ii) = (trouver_dim(&g, TENSION), trouver_dim(&g, RESISTANCE), trouver_dim(&g, INTENSITE));
    let p = match (uu, rr, ii) {
        (Some(u_), _, Some(i)) => mul(&u_, &i)?,
        (Some(u_), Some(r_), None) => div(&mul(&u_, &u_)?, &r_)?,
        (None, Some(r_), Some(i)) => mul(&r_, &mul(&i, &i)?)?,
        _ => return Err(err("puissance_electrique : deux grandeurs parmi une tension, une intensité et une résistance")),
    };
    sortie(p, "W")
}

fn composants(a: &[Value], quoi: &str) -> FariResult<Vec<Grandeur>> {
    let valeurs: Vec<Value> = match a {
        [Value::List(l)] => l.0.verrou().clone(),
        _ => a.to_vec(),
    };
    if valeurs.is_empty() {
        return Err(err(format!("{quoi} : au moins un composant")));
    }
    let g: Vec<Grandeur> = valeurs.iter().map(|v| en_grandeur(v).ok_or_else(|| err(format!("{quoi} : grandeurs attendues")))).collect::<FariResult<_>>()?;
    let d = g[0].dim();
    if g.iter().any(|x| x.dim() != d) {
        return Err(err(format!("{quoi} : des composants de même sorte (résistances, condensateurs ou bobines)")));
    }
    Ok(g)
}

fn somme(g: &[Grandeur]) -> FariResult<Grandeur> {
    let mut s = g[0].clone();
    for x in &g[1..] {
        s = add(&s, x)?;
    }
    Ok(s)
}

fn inverse_somme_inverses(g: &[Grandeur]) -> FariResult<Grandeur> {
    let un = nb(1.0);
    let mut s = div(&un, &g[0])?;
    for x in &g[1..] {
        s = add(&s, &div(&un, x)?)?;
    }
    let res = div(&un, &s)?;
    r(res.convertir(&g[0].unite))
}

/// Association en série : résistances et bobines s'ajoutent, les inverses
/// des capacités s'ajoutent.
fn serie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = composants(a, "serie")?;
    Ok(g_v(propre(if g[0].dim() == CAPACITE { inverse_somme_inverses(&g)? } else { somme(&g)? })))
}

fn parallele(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = composants(a, "parallele")?;
    Ok(g_v(propre(if g[0].dim() == CAPACITE { somme(&g)? } else { inverse_somme_inverses(&g)? })))
}

fn materiau_de(nom: &str, quoi: &str) -> FariResult<&'static Materiau> {
    materiaux::trouver(nom).ok_or_else(|| {
        let mut e = err(format!("{quoi} : matériau « {nom} » inconnu"));
        if let Some(p) = materiaux::proposer(nom) {
            e = e.with_hint(p);
        }
        e
    })
}

/// resistance_fil(matériau, longueur, section, {"temperature": T}) = ρ L / S.
fn resistance_fil(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "resistance_fil";
    let o = opts_fin(a, quoi, &[&["temperature"]])?;
    let rho = match a.first() {
        Some(Value::Str(s)) => {
            let m = materiau_de(s, quoi)?;
            let mut rho = m.resistivite.ok_or_else(|| err(format!("{quoi} : résistivité de « {} » inconnue", m.nom)))?;
            if let Some(t) = opt(&o, &["temperature"]) {
                let t = en_grandeur(t).ok_or_else(|| err("resistance_fil : température attendue"))?;
                let tc = if t.unite.est_vide() { t.v } else { si(&t, "°C")? };
                rho *= 1.0 + m.coef_temperature.unwrap_or(0.0) * (tc - 20.0);
            }
            gr(rho, "Ω·m")
        }
        _ => dim_arg(a, 0, quoi, "Ω·m", "résistivité")?,
    };
    let l = dim_arg(a, 1, quoi, "m", "longueur")?;
    let s = dim_arg(a, 2, quoi, "m²", "section")?;
    sortie(div(&mul(&rho, &l)?, &s)?, "Ω")
}

/// Description d'un composant : liste `["R1", "a", "b", 100 Ω]` (phase en
/// cinquième pour une source alternative) ou ligne de texte `R1 a b 100 Ω`.
fn composant(v: &Value, quoi: &str) -> FariResult<Composant> {
    let elems: Vec<Value> = match v {
        Value::List(l) => l.0.verrou().clone(),
        Value::Str(s) => {
            let mots: Vec<&str> = s.split_whitespace().collect();
            if mots.len() < 4 {
                return Err(err(format!("{quoi} : « {s} » : nom, deux nœuds et une valeur attendus")));
            }
            let val = mots[3..].join(" ");
            let (val, phase) = match val.split_once('∠').or_else(|| val.split_once(" phase ")) {
                Some((x, p)) => (x.trim().to_string(), Some(p.trim().to_string())),
                None => (val, None),
            };
            let g = crate::science::api::lire_grandeur(&val).map_err(|e| err(format!("{quoi} : « {s} » : {e}")))?;
            let mut v = vec![texte(mots[0]), texte(mots[1]), texte(mots[2]), g_toujours(g)];
            if let Some(p) = phase {
                v.push(g_toujours(crate::science::api::lire_grandeur(&p).map_err(err)?));
            }
            v
        }
        _ => return Err(err(format!("{quoi} : composant attendu comme [\"R1\", \"a\", \"b\", 100 Ω] ou \"R1 a b 100 Ω\""))),
    };
    if elems.len() < 4 {
        return Err(err(format!("{quoi} : un composant s'écrit [nom, nœud, nœud, valeur]")));
    }
    let nom = elems[0].to_display();
    let sorte = circuit::sorte_de(&nom).ok_or_else(|| err(format!("{quoi} : « {nom} » : le nom commence par R, C, L, V (ou E, U) ou I (ou J)")))?;
    let (unite_si, nature) = match sorte {
        Sorte::Resistance => ("Ω", "résistance"),
        Sorte::Condensateur => ("F", "capacité"),
        Sorte::Bobine => ("H", "inductance"),
        Sorte::SourceTension => ("V", "tension"),
        Sorte::SourceCourant => ("A", "intensité"),
    };
    let g = grandeur_de(&en_grandeur(&elems[3]).ok_or_else(|| err(format!("{quoi} : valeur de {nom} attendue")))?, unite_si, nature, &format!("{quoi} ({nom})"))?;
    let phase = match elems.get(4) {
        Some(p) => angle_rad(&en_grandeur(p).ok_or_else(|| err(format!("{quoi} : phase de {nom} attendue")))?)?,
        None => 0.0,
    };
    Ok(Composant { nom, sorte, a: elems[1].to_display(), b: elems[2].to_display(), valeur: si(&g, unite_si)?, phase })
}

/// circuit(composants, {"frequence": f}) : potentiels des nœuds, tension,
/// courant et puissance de chaque composant.
fn circuit_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "circuit";
    let o = opts(a, 1, quoi, &[&["frequence", "fréquence", "f"]])?;
    let liste_c: Vec<Value> = match a.first() {
        Some(Value::List(l)) => l.0.verrou().clone(),
        Some(Value::Str(s)) => s.split(['\n', ';']).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('*')).map(texte).collect(),
        _ => return Err(err("circuit : liste de composants, ou texte d'une ligne par composant")),
    };
    let comps: Vec<Composant> = liste_c.iter().map(|c| composant(c, quoi)).collect::<FariResult<_>>()?;
    let mut noms: Vec<&str> = Vec::new();
    for c in &comps {
        if noms.contains(&c.nom.as_str()) {
            return Err(err(format!("{quoi} : deux composants s'appellent {}", c.nom)));
        }
        noms.push(&c.nom);
    }
    let f = opt_g(&o, &["frequence", "fréquence", "f"], "Hz", "fréquence", quoi)?.map(|g| si(&g, "Hz")).transpose()?.unwrap_or(0.0);
    let sol = r(circuit::resoudre(&comps, 2.0 * PI * f))?;
    let alternatif = f > 0.0;
    let phaseur = |z: num_complex::Complex64, unite: &str| -> Value {
        if alternatif {
            dict(vec![
                ("valeur".into(), g_toujours(gr(arrondi_sig(z.norm(), 12), unite))),
                ("phase".into(), g_toujours(deg(z.arg()))),
            ])
        } else {
            g_toujours(gr(arrondi_sig(z.re, 12), unite))
        }
    };
    let potentiels = dict(sol.potentiels.iter().map(|(n, v)| (n.clone(), phaseur(*v, "V"))).collect());
    let tensions = dict(sol.branches.iter().map(|(n, uu, _)| (n.clone(), phaseur(*uu, "V"))).collect());
    let courants = dict(sol.branches.iter().map(|(n, _, i)| (n.clone(), phaseur(*i, "A"))).collect());
    let puissances = dict(sol.branches.iter().map(|(n, uu, i)| {
        // Puissance reçue (moyenne en alternatif, valeurs efficaces) ; une
        // source qui fournit de l'énergie a une puissance négative.
        let c = comps.iter().find(|c| &c.nom == n);
        let signe = if c.is_some_and(|c| c.sorte == Sorte::SourceTension) { -1.0 } else { 1.0 };
        let p = signe * (uu * i.conj()).re;
        (n.clone(), g_toujours(gr(arrondi_sig(p, 12), "W")))
    }).collect());
    Ok(dict(vec![
        ("potentiels".into(), potentiels),
        ("tensions".into(), tensions),
        ("courants".into(), courants),
        ("puissances".into(), puissances),
    ]))
}

const RC: Noms = &[&["tension", "e"], &["temps", "t"], &["decharge", "décharge"]];

/// circuit_rc(R, C, {"tension": E, "temps": t, "decharge": vrai}).
fn circuit_rc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "circuit_rc";
    let o = opts_fin(a, quoi, RC)?;
    let rr = dim_arg(a, 0, quoi, "Ω", "résistance")?;
    let c = dim_arg(a, 1, quoi, "F", "capacité")?;
    let tau = conv(&mul(&rr, &c)?, "s")?;
    let mut v = vec![("constante_temps".to_string(), g_v(propre(tau.clone()))), ("frequence_coupure".to_string(), sortie(div(&nb(1.0 / (2.0 * PI)), &tau)?, "Hz")?)];
    if let (Some(e), Some(t)) = (opt_g(&o, &["tension", "e"], "V", "tension", quoi)?, opt_g(&o, &["temps", "t"], "s", "durée", quoi)?) {
        let x = sans_unite(&div(&t, &tau)?)?;
        let decharge = opt(&o, &["decharge", "décharge"]).is_some_and(Value::is_truthy);
        let f = if decharge { fonction(&x, |x| (-x).exp(), |x| -(-x).exp())? } else { fonction(&x, |x| 1.0 - (-x).exp(), |x| (-x).exp())? };
        let uc = mul(&e, &f)?;
        let i = div(&sub(&e, &uc)?, &rr)?;
        v.push(("tension_condensateur".into(), sortie(uc, "V")?));
        v.push(("intensite".into(), sortie(if decharge { div(&mul(&e, &fonction(&x, |x| (-x).exp(), |x| -(-x).exp())?)?, &rr)? } else { i }, "A")?));
    }
    Ok(dict(v))
}

fn circuit_rl(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "circuit_rl";
    let rr = dim_arg(a, 0, quoi, "Ω", "résistance")?;
    let l = dim_arg(a, 1, quoi, "H", "inductance")?;
    let tau = conv(&div(&l, &rr)?, "s")?;
    Ok(dict(vec![
        ("constante_temps".into(), g_v(propre(tau.clone()))),
        ("frequence_coupure".into(), sortie(div(&nb(1.0 / (2.0 * PI)), &tau)?, "Hz")?),
    ]))
}

/// circuit_rlc(R, L, C) : fréquence propre, facteur de qualité, régime.
fn circuit_rlc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "circuit_rlc";
    let rr = dim_arg(a, 0, quoi, "Ω", "résistance")?;
    let l = dim_arg(a, 1, quoi, "H", "inductance")?;
    let c = dim_arg(a, 2, quoi, "F", "capacité")?;
    let w0 = div(&nb(1.0), &racine(&mul(&l, &c)?)?)?;
    let f0 = conv(&div(&w0, &nb(2.0 * PI))?, "Hz")?;
    let q = sans_unite(&div(&racine(&div(&l, &c)?)?, &rr)?)?;
    let regime = if (q.v - 0.5).abs() < 1e-12 { "critique" } else if q.v > 0.5 { "pseudo-périodique" } else { "apériodique" };
    let mut v = vec![
        ("frequence_propre".to_string(), g_v(propre(f0))),
        ("pulsation_propre".to_string(), sortie(w0.clone(), "rad/s")?),
        ("facteur_qualite".to_string(), g_toujours(propre(q.clone()))),
        ("regime".to_string(), texte(regime)),
    ];
    if q.v > 0.5 {
        let w0v = si(&w0, "rad/s")?;
        let wp = w0v * (1.0 - 1.0 / (4.0 * q.v * q.v)).sqrt();
        v.push(("pseudo_periode".into(), g_v(gr(arrondi_sig(2.0 * PI / wp, 12), "s"))));
    }
    Ok(dict(v))
}

fn force_coulomb(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "force_coulomb";
    let q1 = dim_arg(a, 0, quoi, "C", "charge")?;
    let q2 = dim_arg(a, 1, quoi, "C", "charge")?;
    let d = dim_arg(a, 2, quoi, "m", "distance")?;
    let k = gr(simulation::K_COULOMB, "N·m²/C²");
    sortie(div(&mul(&k, &mul(&q1, &q2)?)?, &mul(&d, &d)?)?, "N")
}

fn champ_electrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = dim_arg(a, 0, "champ_electrique", "C", "charge")?;
    let d = dim_arg(a, 1, "champ_electrique", "m", "distance")?;
    let k = gr(simulation::K_COULOMB, "N·m²/C²");
    sortie(div(&mul(&k, &q)?, &mul(&d, &d)?)?, "V/m")
}

fn energie_condensateur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let c = dim_arg(a, 0, "energie_condensateur", "F", "capacité")?;
    let uu = dim_arg(a, 1, "energie_condensateur", "V", "tension")?;
    sortie(mul(&nb(0.5), &mul(&c, &mul(&uu, &uu)?)?)?, "J")
}

fn energie_bobine(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = dim_arg(a, 0, "energie_bobine", "H", "inductance")?;
    let i = dim_arg(a, 1, "energie_bobine", "A", "intensité")?;
    sortie(mul(&nb(0.5), &mul(&l, &mul(&i, &i)?)?)?, "J")
}

// ─── Optique ─────────────────────────────────────────────────────────────

/// lentille(f', OA) : image par une lentille mince (relation de
/// conjugaison 1/OA' − 1/OA = 1/f', distances algébriques, la lumière va
/// dans le sens positif : un objet réel a OA < 0).
fn lentille(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "lentille";
    let f = dim_arg(a, 0, quoi, "m", "distance focale")?;
    let oa = dim_arg(a, 1, quoi, "m", "position de l'objet")?;
    let unite = oa.unite.clone();
    let (fv, oav) = (si(&f, "m")?, si(&oa, "m")?);
    if fv == 0.0 {
        return Err(err("lentille : distance focale nulle"));
    }
    let inv = 1.0 / fv + 1.0 / oav;
    if inv.abs() < 1e-15 / fv.abs() || oav == 0.0 {
        return Err(err("lentille : objet dans le plan focal objet, l'image est à l'infini"));
    }
    let oa2 = 1.0 / inv;
    let gamma = oa2 / oav;
    let img = Grandeur::new(oa2, u("m"));
    let img = if unite.est_vide() { img } else { r(img.convertir(&unite))? };
    Ok(dict(vec![
        ("position_image".into(), g_v(propre(img))),
        ("grandissement".into(), Value::Float(arrondi_sig(gamma, 12))),
        ("image".into(), texte(if oa2 > 0.0 { "réelle" } else { "virtuelle" })),
        ("sens".into(), texte(if gamma > 0.0 { "droite" } else { "renversée" })),
        ("vergence".into(), g_v(gr(arrondi_sig(1.0 / fv, 12), "δ"))),
    ]))
}

fn vergence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = dim_arg(a, 0, "vergence", "m", "distance focale")?;
    Ok(g_v(gr(arrondi_sig(1.0 / si(&f, "m")?, 12), "δ")))
}

/// Indice : nombre, ou nom de milieu (« eau », « verre »).
fn indice_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<f64> {
    match a.get(i) {
        Some(Value::Str(s)) => {
            let m = materiau_de(s, quoi)?;
            m.indice.ok_or_else(|| err(format!("{quoi} : indice de réfraction de « {} » inconnu", m.nom)))
        }
        _ => Ok(r(grandeur::sans_unite(&g_arg(a, i, quoi)?))?.v),
    }
}

/// refraction(n1, i1, n2) : angle réfracté (loi de Snell-Descartes).
fn refraction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "refraction";
    let n1 = indice_arg(a, 0, quoi)?;
    let i1 = angle_rad(&g_arg(a, 1, quoi)?)?;
    let n2 = indice_arg(a, 2, quoi)?;
    let s = n1 * i1.sin() / n2;
    if s.abs() > 1.0 {
        return Err(err(format!("refraction : réflexion totale (l'angle limite est {})", deg((n2 / n1).asin()).afficher())));
    }
    Ok(g_toujours(deg(s.asin())))
}

fn angle_limite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n1 = indice_arg(a, 0, "angle_limite")?;
    let n2 = indice_arg(a, 1, "angle_limite")?;
    if n2 >= n1 {
        return Err(err("angle_limite : pas de réflexion totale quand n₁ ≤ n₂"));
    }
    Ok(g_toujours(deg((n2 / n1).asin())))
}

/// interfrange(λ, D, a) = λD/a (fentes d'Young).
fn interfrange(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "interfrange";
    let l = dim_arg(a, 0, quoi, "m", "longueur d'onde")?;
    let d = dim_arg(a, 1, quoi, "m", "distance à l'écran")?;
    let e = dim_arg(a, 2, quoi, "m", "écart des fentes")?;
    sortie(div(&mul(&l, &d)?, &e)?, "mm")
}

/// diffraction(λ, a) : demi-angle de la tache centrale, θ = λ/a.
fn diffraction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = dim_arg(a, 0, "diffraction", "m", "longueur d'onde")?;
    let e = dim_arg(a, 1, "diffraction", "m", "largeur de la fente")?;
    let t = sans_unite(&div(&l, &e)?)?;
    Ok(g_toujours(deg(t.v)))
}

/// reseau(λ, pas, ordre) : sin θ = kλ/a.
fn reseau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "reseau";
    let l = si(&dim_arg(a, 0, quoi, "m", "longueur d'onde")?, "m")?;
    let p = si(&dim_arg(a, 1, quoi, "m", "pas du réseau")?, "m")?;
    let k = match a.get(2) {
        Some(v) => v.to_number().unwrap_or(1.0),
        None => 1.0,
    };
    let s = k * l / p;
    if s.abs() > 1.0 {
        return Err(err(format!("reseau : pas d'ordre {k} pour ce réseau (sin θ = {} > 1)", fmt_nombre(s))));
    }
    Ok(g_toujours(deg(s.asin())))
}

/// Longueur d'onde ou fréquence d'une onde lumineuse dans le vide.
fn onde_lumineuse(a: &[Value], i: usize, quoi: &str) -> FariResult<f64> {
    let g = g_arg(a, i, quoi)?;
    let c = 299_792_458.0;
    if g.dim() == L {
        si(&g, "m")
    } else if g.dim() == Dim::de(0, 0, -1, 0, 0, 0, 0) {
        Ok(c / si(&g, "Hz")?)
    } else if g.dim() == Dim::de(2, 1, -2, 0, 0, 0, 0) {
        Ok(constante("h").v * c / si(&g, "J")?)
    } else {
        Err(err(format!("{quoi} : longueur d'onde, fréquence ou énergie attendue, pas {}", g.afficher())))
    }
}

fn energie_photon(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let lam = onde_lumineuse(a, 0, "energie_photon")?;
    let e = constante("h").v * 299_792_458.0 / lam;
    Ok(g_v(gr(arrondi_sig(e / constante("e").v, 10), "eV")))
}

/// Couleur perçue d'une lumière monochromatique : nom et teinte RVB
/// approchée (algorithme de Dan Bruton).
fn couleur_lumiere(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let lam = onde_lumineuse(a, 0, "couleur_lumiere")? * 1e9;
    let nom = match lam {
        x if x < 380.0 => "ultraviolet",
        x if x < 450.0 => "violet",
        x if x < 485.0 => "bleu",
        x if x < 500.0 => "cyan",
        x if x < 565.0 => "vert",
        x if x < 590.0 => "jaune",
        x if x < 625.0 => "orange",
        x if x <= 780.0 => "rouge",
        _ => "infrarouge",
    };
    let (r_, v, b) = match lam {
        x if (380.0..440.0).contains(&x) => (-(x - 440.0) / 60.0, 0.0, 1.0),
        x if (440.0..490.0).contains(&x) => (0.0, (x - 440.0) / 50.0, 1.0),
        x if (490.0..510.0).contains(&x) => (0.0, 1.0, -(x - 510.0) / 20.0),
        x if (510.0..580.0).contains(&x) => ((x - 510.0) / 70.0, 1.0, 0.0),
        x if (580.0..645.0).contains(&x) => (1.0, -(x - 645.0) / 65.0, 0.0),
        x if (645.0..=780.0).contains(&x) => (1.0, 0.0, 0.0),
        _ => (0.0, 0.0, 0.0),
    };
    let f = match lam {
        x if (380.0..420.0).contains(&x) => 0.3 + 0.7 * (x - 380.0) / 40.0,
        x if (420.0..=700.0).contains(&x) => 1.0,
        x if (700.0..=780.0).contains(&x) => 0.3 + 0.7 * (780.0 - x) / 80.0,
        _ => 0.0,
    };
    let c = |x: f64| ((x * f).powf(0.8) * 255.0).round() as u8;
    Ok(dict(vec![("nom".into(), texte(nom)), ("rvb".into(), texte(format!("#{:02x}{:02x}{:02x}", c(r_), c(v), c(b))))]))
}

/// Travaux d'extraction (eV) : Wikipédia, « Work function » (valeurs du
/// CRC Handbook).
const TRAVAUX_EXTRACTION: &[(&str, f64)] = &[
    ("Cs", 2.14), ("K", 2.29), ("Na", 2.36), ("Li", 2.9), ("Ca", 2.87), ("Ba", 2.7), ("Mg", 3.66), ("Al", 4.28),
    ("Zn", 4.33), ("Fe", 4.5), ("Ag", 4.52), ("Cu", 4.65), ("W", 4.55), ("Ni", 5.15), ("Au", 5.1), ("Pt", 5.65),
];

/// effet_photoelectrique(λ, métal ou travail d'extraction) : énergie
/// cinétique maximale des électrons, ou « aucun » sous le seuil.
fn effet_photoelectrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "effet_photoelectrique";
    let lam = onde_lumineuse(a, 0, quoi)?;
    let w = match a.get(1) {
        Some(Value::Str(s)) => {
            let e = crate::science::chimie::element::trouver(s).ok_or_else(|| err(format!("{quoi} : métal « {s} » inconnu")))?;
            TRAVAUX_EXTRACTION.iter().find(|(x, _)| *x == e.sym).map(|x| x.1).ok_or_else(|| err(format!("{quoi} : travail d'extraction de {} inconnu ; donnez-le en eV", e.nom)))?
        }
        _ => si(&dim_arg(a, 1, quoi, "eV", "énergie")?, "eV")?,
    };
    let e = constante("h").v * 299_792_458.0 / lam / constante("e").v;
    let seuil = constante("h").v * 299_792_458.0 / (w * constante("e").v);
    let mut v = vec![("seuil".to_string(), g_v(gr(arrondi_sig(seuil * 1e9, 8), "nm")))];
    if e > w {
        let ec = e - w;
        let vitesse = (2.0 * ec * constante("e").v / constante("me").v).sqrt();
        v.push(("energie_cinetique".into(), g_v(gr(arrondi_sig(ec, 10), "eV"))));
        v.push(("vitesse".into(), g_v(gr(arrondi_sig(vitesse, 8), "m/s"))));
    } else {
        v.push(("energie_cinetique".into(), Value::Null));
    }
    v.push(("emission".into(), Value::Bool(e > w)));
    Ok(dict(v))
}

// ─── Ondes et son ────────────────────────────────────────────────────────

/// vitesse_son(milieu) ; vitesse_son(T) dans l'air sec : 331,3·√(1 + θ/273,15).
fn vitesse_son(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a.first() {
        Some(Value::Str(s)) => {
            let m = materiau_de(s, "vitesse_son")?;
            m.vitesse_son.map(|v| g_v(gr(v, "m/s"))).ok_or_else(|| err(format!("vitesse_son : vitesse du son dans « {} » inconnue", m.nom)))
        }
        Some(_) => {
            let t = g_arg(a, 0, "vitesse_son")?;
            let tc = if t.unite.est_vide() { t.v } else { si(&t, "°C")? };
            Ok(g_v(gr(arrondi_sig(331.3 * (1.0 + tc / 273.15).sqrt(), 10), "m/s")))
        }
        None => Ok(g_v(gr(343.0, "m/s"))),
    }
}

const DOPPLER: Noms = &[&["source", "vitesse_source"], &["observateur", "vitesse_observateur"], &["celerite", "célérité", "vitesse_onde"]];

/// doppler(f, {"source": vs, "observateur": vo}) : vitesses positives quand
/// ils se rapprochent ; célérité du son dans l'air par défaut.
fn doppler(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "doppler";
    let o = opts_fin(a, quoi, DOPPLER)?;
    let f = dim_arg(a, 0, quoi, "Hz", "fréquence")?;
    let c = opt_g(&o, &["celerite", "célérité", "vitesse_onde"], "m/s", "vitesse", quoi)?.map(|g| si(&g, "m/s")).transpose()?.unwrap_or(343.0);
    let vs = opt_g(&o, &["source", "vitesse_source"], "m/s", "vitesse", quoi)?.map(|g| si(&g, "m/s")).transpose()?.unwrap_or(0.0);
    let vo = opt_g(&o, &["observateur", "vitesse_observateur"], "m/s", "vitesse", quoi)?.map(|g| si(&g, "m/s")).transpose()?.unwrap_or(0.0);
    if vs >= c {
        return Err(err("doppler : la source va plus vite que l'onde (mur du son)"));
    }
    sortie(mul(&f, &nb((c + vo) / (c - vs)))?, "Hz")
}

/// Niveau sonore L = 10 log(I/I₀), I₀ = 10⁻¹² W/m².
fn niveau_sonore(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let i = si(&dim_arg(a, 0, "niveau_sonore", "W/m²", "intensité sonore")?, "W/m²")?;
    if i <= 0.0 {
        return Err(err("niveau_sonore : intensité positive attendue"));
    }
    Ok(g_v(gr(arrondi_sig(10.0 * (i / 1e-12).log10(), 12), "dB")))
}

fn intensite_sonore(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = g_arg(a, 0, "intensite_sonore")?;
    let db = if l.unite.est_vide() { l.v } else { si(&l, "dB")? };
    Ok(g_v(gr(arrondi_sig(1e-12 * 10f64.powf(db / 10.0), 12), "W/m²")))
}

/// Niveau de plusieurs sources ensemble (les intensités s'ajoutent).
fn somme_niveaux(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = composants(a, "somme_niveaux")?;
    let s: f64 = g.iter().map(|x| {
        let db = if x.unite.est_vide() { x.v } else { si(x, "dB").unwrap_or(f64::NAN) };
        10f64.powf(db / 10.0)
    }).sum();
    Ok(g_v(gr(arrondi_sig(10.0 * s.log10(), 12), "dB")))
}

const CORDE: Noms = &[&["tension", "t"], &["masse_lineique", "mu"], &["celerite", "célérité"], &["harmoniques", "n"]];

/// frequences_corde(L, {"tension": T, "masse_lineique": µ}) : fréquences
/// propres fₙ = n·v/(2L), v = √(T/µ).
fn frequences_corde(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "frequences_corde";
    let o = opts_fin(a, quoi, CORDE)?;
    let l = dim_arg(a, 0, quoi, "m", "longueur")?;
    let v = match opt_g(&o, &["celerite", "célérité"], "m/s", "vitesse", quoi)? {
        Some(v) => v,
        None => {
            let t = opt_g(&o, &["tension", "t"], "N", "tension (force)", quoi)?.ok_or_else(|| err("frequences_corde : donnez la tension et la masse linéique, ou la célérité"))?;
            let mu = opt_g(&o, &["masse_lineique", "mu"], "kg/m", "masse linéique", quoi)?.ok_or_else(|| err("frequences_corde : masse linéique manquante"))?;
            racine(&div(&t, &mu)?)?
        }
    };
    let n = opt(&o, &["harmoniques", "n"]).and_then(Value::to_number).unwrap_or(5.0).clamp(1.0, 1000.0) as usize;
    let f1 = conv(&div(&v, &mul(&nb(2.0), &l)?)?, "Hz")?;
    Ok(liste((1..=n).map(|k| g_v(propre(Grandeur { v: f1.v * k as f64, ..f1.clone() }))).collect()))
}

fn battements(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f1 = dim_arg(a, 0, "battements", "Hz", "fréquence")?;
    let f2 = dim_arg(a, 1, "battements", "Hz", "fréquence")?;
    sortie(r(Ok(grandeur::absolu(&sub(&f1, &f2)?)))?, "Hz")
}

// ─── Thermique ───────────────────────────────────────────────────────────


/// Capacité thermique massique : grandeur, ou nom de matériau.
fn capacite_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(Value::Str(s)) => {
            let m = materiau_de(s, quoi)?;
            m.capacite_thermique.map(|c| gr(c, "J/(kg·K)")).ok_or_else(|| err(format!("{quoi} : capacité thermique de « {} » inconnue", m.nom)))
        }
        _ => dim_arg(a, i, quoi, "J/(kg·K)", "capacité thermique massique"),
    }
}

/// Écart de température (K) : une grandeur d'écart, ou deux températures.
fn ecart_temperature(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    let t1 = g_arg(a, i, quoi)?;
    if let Some(v) = a.get(i + 1).filter(|v| !matches!(v, Value::Dict(_))) {
        let t2 = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : température attendue")))?;
        let k = |t: &Grandeur| -> FariResult<f64> { if t.unite.est_vide() { Ok(t.v + 273.15) } else { si(t, "K") } };
        return Ok(gr(k(&t2)? - k(&t1)?, "K"));
    }
    if t1.unite.reperee().is_some() {
        return Err(err(format!("{quoi} : un écart de température (en K) ou deux températures, pas une seule température repérée")));
    }
    grandeur_de(&t1, "K", "écart de température", quoi)
}

/// chaleur(m, c ou matériau, ΔT) ou chaleur(m, matériau, T1, T2) = m·c·ΔT.
fn chaleur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "chaleur";
    let m = dim_arg(a, 0, quoi, "kg", "masse")?;
    let c = capacite_arg(a, 1, quoi)?;
    let dt = ecart_temperature(a, 2, quoi)?;
    let q = mul(&mul(&m, &c)?, &dt)?;
    let unite = if si(&q, "J")?.abs() >= 1e6 { "MJ" } else if si(&q, "J")?.abs() >= 1e3 { "kJ" } else { "J" };
    sortie(q, unite)
}

fn latente(m: &Materiau, sorte: &str, quoi: &str) -> FariResult<f64> {
    let n = normaliser(sorte);
    let x = if n.starts_with("fusion") || n.starts_with("solidification") {
        m.fusion.and_then(|f| f.1)
    } else if n.starts_with("vaporisation") || n.starts_with("ebullition") || n.starts_with("condensation") || n.starts_with("liquefaction") {
        m.ebullition.and_then(|f| f.1)
    } else {
        return Err(err(format!("{quoi} : « fusion » ou « vaporisation », pas « {sorte} »")));
    };
    x.ok_or_else(|| err(format!("{quoi} : chaleur latente de {sorte} de « {} » inconnue", m.nom)))
}

fn chaleur_latente(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "chaleur_latente";
    let m = match a.first() {
        Some(Value::Str(s)) => materiau_de(s, quoi)?,
        _ => return Err(err("chaleur_latente(matériau, \"fusion\" ou \"vaporisation\")")),
    };
    let sorte = a.get(1).map(Value::to_display).unwrap_or_else(|| "fusion".into());
    Ok(g_v(gr(latente(m, &sorte, quoi)?, "kJ/kg")))
}

/// changement_etat(m, matériau, "fusion") : énergie reçue (négative pour
/// la solidification et la condensation).
fn changement_etat(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "changement_etat";
    let masse = dim_arg(a, 0, quoi, "kg", "masse")?;
    let m = match a.get(1) {
        Some(Value::Str(s)) => materiau_de(s, quoi)?,
        _ => return Err(err("changement_etat(m, matériau, \"fusion\")")),
    };
    let sorte = a.get(2).map(Value::to_display).unwrap_or_else(|| "fusion".into());
    let l = latente(m, &sorte, quoi)?;
    let n = normaliser(&sorte);
    let signe = if n.starts_with("solidification") || n.starts_with("condensation") || n.starts_with("liquefaction") { -1.0 } else { 1.0 };
    sortie(mul(&masse, &gr(signe * l, "kJ/kg"))?, "kJ")
}

/// equilibre_thermique([[m, c ou matériau, T], …]) : température finale
/// d'un mélange sans changement d'état ni pertes.
fn equilibre_thermique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "equilibre_thermique";
    let corps: Vec<Value> = match a {
        [Value::List(l)] => l.0.verrou().clone(),
        _ => a.to_vec(),
    };
    if corps.len() < 2 {
        return Err(err("equilibre_thermique : au moins deux corps [masse, capacité ou matériau, température]"));
    }
    let (mut num, mut den) = (0.0, 0.0);
    for c in &corps {
        let Value::List(l) = c else { return Err(err("equilibre_thermique : chaque corps est une liste [masse, capacité ou matériau, température]")) };
        let l = l.0.verrou().clone();
        if l.len() != 3 {
            return Err(err("equilibre_thermique : chaque corps est une liste [masse, capacité ou matériau, température]"));
        }
        let m = si(&dim_arg(&l, 0, quoi, "kg", "masse")?, "kg")?;
        let cap = si(&capacite_arg(&l, 1, quoi)?, "J/(kg·K)")?;
        let t = g_arg(&l, 2, quoi)?;
        let tk = if t.unite.est_vide() { t.v + 273.15 } else { si(&t, "K")? };
        num += m * cap * tk;
        den += m * cap;
    }
    let tk = num / den;
    let celsius = corps.iter().any(|c| matches!(c, Value::List(l) if l.0.verrou().get(2).and_then(en_grandeur).is_some_and(|t| t.unite.est_vide() || t.unite.to_string() == "°C")));
    Ok(g_v(if celsius { gr(arrondi_sig(tk - 273.15, 12), "°C") } else { gr(arrondi_sig(tk, 12), "K") }))
}

fn kelvins(g: &Grandeur) -> FariResult<f64> {
    if g.unite.est_vide() { Ok(g.v) } else { si(g, "K") }
}

fn rendement_carnot(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let tc = kelvins(&g_arg(a, 0, "rendement_carnot")?)?;
    let tf = kelvins(&g_arg(a, 1, "rendement_carnot")?)?;
    if tc <= tf || tf <= 0.0 {
        return Err(err("rendement_carnot(T chaude, T froide) : T chaude > T froide > 0 K"));
    }
    let mut g = gr(100.0 * (1.0 - tf / tc), "%");
    g.v = arrondi_sig(g.v, 12);
    Ok(g_v(g))
}

/// flux_thermique(λ ou matériau, S, ΔT, e) = λ·S·ΔT/e (conduction).
fn flux_thermique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "flux_thermique";
    let lam = match a.first() {
        Some(Value::Str(s)) => {
            let m = materiau_de(s, quoi)?;
            gr(m.conductivite_thermique.ok_or_else(|| err(format!("{quoi} : conductivité thermique de « {} » inconnue", m.nom)))?, "W/(m·K)")
        }
        _ => dim_arg(a, 0, quoi, "W/(m·K)", "conductivité thermique")?,
    };
    let s = dim_arg(a, 1, quoi, "m²", "surface")?;
    let dt = grandeur_de(&g_arg(a, 2, quoi)?, "K", "écart de température", quoi)?;
    let e = dim_arg(a, 3, quoi, "m", "épaisseur")?;
    sortie(div(&mul(&mul(&lam, &s)?, &dt)?, &e)?, "W")
}

/// rayonnement(T, {"surface": S, "emissivite": ε}) : loi de Stefan-Boltzmann.
fn rayonnement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "rayonnement";
    let o = opts_fin(a, quoi, &[&["surface", "s"], &["emissivite", "émissivité"]])?;
    let t = kelvins(&g_arg(a, 0, quoi)?)?;
    let eps = opt(&o, &["emissivite", "émissivité"]).and_then(Value::to_number).unwrap_or(1.0);
    let flux = eps * constante("σ").v * t.powi(4);
    match opt_g(&o, &["surface", "s"], "m²", "surface", quoi)? {
        Some(s) => Ok(g_v(gr(arrondi_sig(flux * si(&s, "m²")?, 12), "W"))),
        None => Ok(g_v(gr(arrondi_sig(flux, 12), "W/m²"))),
    }
}

/// loi_wien(T) : longueur d'onde du maximum d'émission, λ = b/T.
fn loi_wien(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = kelvins(&g_arg(a, 0, "loi_wien")?)?;
    let l = constante("b").v / t;
    Ok(g_v(gr(arrondi_sig(l * 1e9, 10), "nm")))
}

// ─── Matériaux ───────────────────────────────────────────────────────────

fn materiau_arg(a: &[Value], quoi: &str) -> FariResult<&'static Materiau> {
    match a.first() {
        Some(Value::Str(s)) => materiau_de(s, quoi),
        _ => Err(err(format!("{quoi} : nom de matériau attendu (\"cuivre\", \"eau\"…)"))),
    }
}

fn fiche_materiau(m: &Materiau) -> Value {
    let mut v = vec![("nom".to_string(), texte(m.nom))];
    let ajout = |v: &mut Vec<(String, Value)>, n: &str, x: Option<f64>, unite: &str| {
        if let Some(x) = x {
            v.push((n.to_string(), g_v(gr(x, unite))));
        }
    };
    ajout(&mut v, "masse_volumique", m.masse_volumique, "kg/m³");
    ajout(&mut v, "capacite_thermique_massique", m.capacite_thermique, "J/(kg·K)");
    ajout(&mut v, "conductivite_thermique", m.conductivite_thermique, "W/(m·K)");
    ajout(&mut v, "resistivite", m.resistivite, "Ω·m");
    ajout(&mut v, "coefficient_temperature", m.coef_temperature, "K⁻¹");
    if let Some(n) = m.indice {
        v.push(("indice_refraction".into(), Value::Float(n)));
    }
    ajout(&mut v, "vitesse_son", m.vitesse_son, "m/s");
    if let Some((t, l)) = m.fusion {
        v.push(("temperature_fusion".into(), g_v(gr(t, "°C"))));
        if let Some(l) = l {
            v.push(("chaleur_latente_fusion".into(), g_v(gr(l, "kJ/kg"))));
        }
    }
    if let Some((t, l)) = m.ebullition {
        v.push(("temperature_ebullition".into(), g_v(gr(t, "°C"))));
        if let Some(l) = l {
            v.push(("chaleur_latente_vaporisation".into(), g_v(gr(l, "kJ/kg"))));
        }
    }
    dict(v)
}

fn materiau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(fiche_materiau(materiau_arg(a, "materiau")?))
}

fn materiaux_f(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(materiaux::MATERIAUX.iter().map(|m| texte(m.nom)).collect()))
}

fn propriete(a: &[Value], quoi: &str, nature: &str, x: fn(&Materiau) -> Option<f64>, unite: &str) -> FariResult<Value> {
    let m = materiau_arg(a, quoi)?;
    x(m).map(|v| if unite.is_empty() { Value::Float(v) } else { g_v(gr(v, unite)) }).ok_or_else(|| err(format!("{quoi} : {nature} de « {} » inconnue", m.nom)))
}

fn masse_volumique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // masse_volumique(m, V) : calcul ; masse_volumique("cuivre") : table.
    if !matches!(a.first(), Some(Value::Str(_))) {
        let m = dim_arg(a, 0, "masse_volumique", "kg", "masse")?;
        let v = dim_arg(a, 1, "masse_volumique", "m³", "volume")?;
        return sortie(div(&m, &v)?, "kg/m³");
    }
    propriete(a, "masse_volumique", "masse volumique", |m| m.masse_volumique, "kg/m³")
}

fn capacite_thermique_massique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    propriete(a, "capacite_thermique_massique", "capacité thermique massique", |m| m.capacite_thermique, "J/(kg·K)")
}

fn conductivite_thermique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    propriete(a, "conductivite_thermique", "conductivité thermique", |m| m.conductivite_thermique, "W/(m·K)")
}

fn resistivite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    propriete(a, "resistivite", "résistivité", |m| m.resistivite, "Ω·m")
}

fn indice_refraction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    propriete(a, "indice_refraction", "indice de réfraction", |m| m.indice, "")
}

// ─── Relativité ──────────────────────────────────────────────────────────

fn beta(a: &[Value], i: usize, quoi: &str) -> FariResult<f64> {
    let v = g_arg(a, i, quoi)?;
    let b = if v.dim().est_nulle() { r(grandeur::sans_unite(&v))?.v } else { si(&grandeur_de(&v, "m/s", "vitesse", quoi)?, "m/s")? / 299_792_458.0 };
    if b.abs() >= 1.0 {
        return Err(err(format!("{quoi} : vitesse inférieure à celle de la lumière attendue")));
    }
    Ok(b)
}

fn facteur_lorentz(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let b = beta(a, 0, "facteur_lorentz")?;
    Ok(g_toujours(nb(arrondi_sig(1.0 / (1.0 - b * b).sqrt(), 12))))
}

fn dilatation_temps(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t0 = dim_arg(a, 0, "dilatation_temps", "s", "durée propre")?;
    let b = beta(a, 1, "dilatation_temps")?;
    Ok(g_v(propre(mul(&t0, &nb(1.0 / (1.0 - b * b).sqrt()))?)))
}

fn contraction_longueur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l0 = dim_arg(a, 0, "contraction_longueur", "m", "longueur propre")?;
    let b = beta(a, 1, "contraction_longueur")?;
    Ok(g_v(propre(mul(&l0, &nb((1.0 - b * b).sqrt()))?)))
}

fn energie_masse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = dim_arg(a, 0, "energie_masse", "kg", "masse")?;
    let c = constante("c");
    sortie(mul(&m, &mul(&c, &c)?)?, "J")
}

fn energie_relativiste(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "energie_relativiste";
    let m = si(&dim_arg(a, 0, quoi, "kg", "masse")?, "kg")?;
    let b = beta(a, 1, quoi)?;
    let c = 299_792_458.0;
    let gamma = 1.0 / (1.0 - b * b).sqrt();
    let e0 = m * c * c;
    Ok(dict(vec![
        ("energie_totale".into(), g_v(gr(arrondi_sig(gamma * e0, 12), "J"))),
        ("energie_cinetique".into(), g_v(gr(arrondi_sig((gamma - 1.0) * e0, 12), "J"))),
        ("energie_masse".into(), g_v(gr(arrondi_sig(e0, 12), "J"))),
        ("quantite_mouvement".into(), g_v(gr(arrondi_sig(gamma * m * b * c, 12), "kg·m/s"))),
        ("facteur_lorentz".into(), Value::Float(arrondi_sig(gamma, 12))),
    ]))
}

fn addition_vitesses(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let b1 = beta(a, 0, "addition_vitesses")?;
    let b2 = beta(a, 1, "addition_vitesses")?;
    let b = (b1 + b2) / (1.0 + b1 * b2);
    let unite = g_arg(a, 0, "addition_vitesses")?.unite;
    if unite.est_vide() {
        return Ok(Value::Float(arrondi_sig(b, 12)));
    }
    Ok(g_v(propre(r(gr(b * 299_792_458.0, "m/s").convertir(&unite))?)))
}

// ─── Physique atomique ───────────────────────────────────────────────────

/// de_broglie(m, v) ou de_broglie(p) : λ = h/p.
fn de_broglie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "de_broglie";
    let p = if a.len() >= 2 {
        mul(&dim_arg(a, 0, quoi, "kg", "masse")?, &dim_arg(a, 1, quoi, "m/s", "vitesse")?)?
    } else {
        dim_arg(a, 0, quoi, "kg·m/s", "quantité de mouvement")?
    };
    let l = div(&constante("h"), &p)?;
    let m = si(&l, "m")?;
    let unite = if m < 1e-9 { "pm" } else if m < 1e-6 { "nm" } else { "m" };
    sortie(l, unite)
}

/// Constante de Rydberg de l'hydrogène (masse réduite), en m⁻¹.
fn rydberg_h() -> f64 {
    constante("R∞").v / (1.0 + constante("me").v / constante("mp").v)
}

fn niveau_hydrogene(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = a.first().and_then(Value::to_number).filter(|n| *n >= 1.0 && n.fract() == 0.0).ok_or_else(|| err("niveau_hydrogene(n) : n entier ≥ 1"))?;
    let e = -rydberg_h() * constante("h").v * 299_792_458.0 / constante("e").v / (n * n);
    Ok(g_v(gr(arrondi_sig(e, 10), "eV")))
}

/// raie_hydrogene(n_haut, n_bas) : longueur d'onde dans le vide.
fn raie_hydrogene(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let entier = |i: usize| a.get(i).and_then(Value::to_number).filter(|n| *n >= 1.0 && n.fract() == 0.0);
    let (n2, n1) = (entier(0).ok_or_else(|| err("raie_hydrogene(n_haut, n_bas)"))?, entier(1).ok_or_else(|| err("raie_hydrogene(n_haut, n_bas)"))?);
    if n2 <= n1 {
        return Err(err("raie_hydrogene : le niveau de départ est au-dessus du niveau d'arrivée"));
    }
    let inv = rydberg_h() * (1.0 / (n1 * n1) - 1.0 / (n2 * n2));
    Ok(g_v(gr(arrondi_sig(1e9 / inv, 8), "nm")))
}

fn serie_hydrogene(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let nom = a.first().map(|v| normaliser(&v.to_display())).unwrap_or_default();
    let n1 = match nom.as_str() {
        "lyman" => 1.0,
        "balmer" => 2.0,
        "paschen" => 3.0,
        "brackett" => 4.0,
        "pfund" => 5.0,
        "humphreys" => 6.0,
        _ => return Err(err("serie_hydrogene : « Lyman », « Balmer », « Paschen », « Brackett », « Pfund » ou « Humphreys »")),
    };
    let nb_raies = a.get(1).and_then(Value::to_number).unwrap_or(5.0).clamp(1.0, 50.0) as usize;
    Ok(liste((1..=nb_raies).map(|k| {
        let n2 = n1 + k as f64;
        let inv = rydberg_h() * (1.0 / (n1 * n1) - 1.0 / (n2 * n2));
        g_v(gr(arrondi_sig(1e9 / inv, 8), "nm"))
    }).collect()))
}

// ─── Simulations ─────────────────────────────────────────────────────────

pub type Sim = Arc<Mutex<Simulation>>;

fn sim_arg(a: &[Value], quoi: &str) -> FariResult<Sim> {
    match a.first() {
        Some(Value::Science(s)) => match &**s {
            Valeur::Simulation(x) => Ok(x.clone()),
            Valeur::Corps(x, _) => Ok(x.clone()),
            _ => Err(err(format!("{quoi} : simulation attendue"))),
        },
        _ => Err(err(format!("{quoi} : simulation attendue"))),
    }
}

fn verrou<'a>(s: &'a Sim, quoi: &str) -> FariResult<std::sync::MutexGuard<'a, Simulation>> {
    match s.try_lock() {
        Ok(g) => Ok(g),
        Err(std::sync::TryLockError::Poisoned(e)) => Ok(e.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => Err(err(format!("{quoi} : la simulation est en train d'avancer (dans une force ou une condition d'arrêt, utilisez l'état reçu)"))),
    }
}

fn v_sim(s: Sim) -> Value {
    Value::Science(Arc::new(Valeur::Simulation(s)))
}

fn v_corps(s: Sim, i: usize) -> Value {
    Value::Science(Arc::new(Valeur::Corps(s, i)))
}

/// Vecteur : liste de grandeurs (ou de nombres en unités SI).
fn vecteur(v: &Value, unite_si: &str, nature: &str, quoi: &str, dim: usize) -> FariResult<Vec3> {
    let elems: Vec<Value> = match v {
        Value::List(l) => l.0.verrou().clone(),
        Value::Matrice(_) => return Err(err(format!("{quoi} : {nature} attendue comme liste [x, y]"))),
        _ => {
            // Une seule grandeur : composante verticale (pesanteur) ou x.
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : {nature} attendue comme liste [x, y]")))?;
            return Ok([si(&grandeur_de(&g, unite_si, nature, quoi)?, unite_si)?, 0.0, 0.0]);
        }
    };
    if elems.len() != dim && !(dim == 3 && elems.len() == 2) {
        return Err(err(format!("{quoi} : {nature} à {dim} composantes attendue")));
    }
    let mut x = [0.0; 3];
    for (k, e) in elems.iter().enumerate() {
        let g = en_grandeur(e).ok_or_else(|| err(format!("{quoi} : composantes numériques attendues")))?;
        x[k] = si(&grandeur_de(&g, unite_si, nature, quoi)?, unite_si)?;
    }
    Ok(x)
}

fn v_vecteur(x: Vec3, unite: &str, dim: usize) -> Value {
    liste(x.iter().take(dim).map(|c| g_toujours(gr(arrondi_sig(*c, 12), unite))).collect())
}

const SIM_OPTS: Noms = &[
    &["dimensions", "dim"], &["gravite", "gravité", "pesanteur", "g"], &["gravitation"], &["electrique", "électrique"],
    &["champ_electrique", "champ_électrique"], &["champ_magnetique", "champ_magnétique"], &["collisions"],
    &["rebond", "restitution"], &["pas_max", "pas"], &["tolerance", "tolérance"],
];

/// simulation({options}) : un monde de corps qui avance par
/// `s.avancer(durée)`.
fn simulation_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "simulation";
    let o = opts(a, 0, quoi, SIM_OPTS)?;
    let dim = opt(&o, &["dimensions", "dim"]).and_then(Value::to_number).unwrap_or(2.0) as usize;
    if dim != 2 && dim != 3 {
        return Err(err("simulation : 2 ou 3 dimensions"));
    }
    let mut s = Simulation::new(dim);
    if let Some(g) = opt(&o, &["gravite", "gravité", "pesanteur", "g"]) {
        s.gravite = match g {
            Value::Bool(true) => [0.0, -constante("g").v, 0.0],
            Value::Bool(false) => [0.0; 3],
            Value::List(_) => vecteur(g, "m/s²", "accélération", quoi, dim)?,
            v => {
                let x = en_grandeur(v).ok_or_else(|| err("simulation : pesanteur attendue (9.81 m/s² ou [0, -9.81])"))?;
                [0.0, -si(&grandeur_de(&x, "m/s²", "accélération", quoi)?, "m/s²")?.abs(), 0.0]
            }
        };
    }
    s.gravitation = opt(&o, &["gravitation"]).is_some_and(Value::is_truthy);
    s.electrique = opt(&o, &["electrique", "électrique"]).is_some_and(Value::is_truthy);
    if let Some(e) = opt(&o, &["champ_electrique", "champ_électrique"]) {
        s.champ_e = vecteur(e, "V/m", "champ électrique", quoi, dim)?;
    }
    if let Some(b) = opt(&o, &["champ_magnetique", "champ_magnétique"]) {
        s.champ_b = match b {
            Value::List(_) => vecteur(b, "T", "champ magnétique", quoi, 3)?,
            v => {
                // Un nombre : champ perpendiculaire au plan (axe z).
                let x = en_grandeur(v).ok_or_else(|| err("simulation : champ magnétique attendu"))?;
                [0.0, 0.0, si(&grandeur_de(&x, "T", "champ magnétique", quoi)?, "T")?]
            }
        };
    }
    if let Some(c) = opt(&o, &["collisions"]) {
        s.collisions = c.is_truthy();
    }
    if let Some(e) = opt(&o, &["rebond", "restitution"]).and_then(Value::to_number) {
        s.rebond = e;
    }
    if let Some(p) = opt_g(&o, &["pas_max", "pas"], "s", "durée", quoi)? {
        s.pas_max = Some(si(&p, "s")?);
    }
    if let Some(t) = opt(&o, &["tolerance", "tolérance"]).and_then(Value::to_number) {
        s.tolerance = t;
    }
    Ok(v_sim(Arc::new(Mutex::new(s))))
}

const CORPS_OPTS: Noms = &[
    &["masse", "m"], &["position", "pos"], &["vitesse", "v"], &["rayon"], &["charge", "q"], &["couleur"], &["nom"],
    &["fixe"], &["frottement", "frottement_lineaire"], &["frottement_quadratique", "trainee"],
];

/// s.corps({"masse": …, "position": […], "vitesse": […], "rayon": …}).
fn sim_corps(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "corps";
    let s = sim_arg(a, quoi)?;
    let o = opts(a, 1, quoi, CORPS_OPTS)?;
    let mut sim = verrou(&s, quoi)?;
    let dim = sim.dim;
    let masse = opt_g(&o, &["masse", "m"], "kg", "masse", quoi)?.ok_or_else(|| err("corps : la masse est obligatoire ({\"masse\": 1 kg})"))?;
    let masse = si(&masse, "kg")?;
    if masse <= 0.0 {
        return Err(err("corps : masse positive attendue"));
    }
    let pos = match opt(&o, &["position", "pos"]) {
        Some(p) => vecteur(p, "m", "position", quoi, dim)?,
        None => [0.0; 3],
    };
    let vit = match opt(&o, &["vitesse", "v"]) {
        Some(p) => vecteur(p, "m/s", "vitesse", quoi, dim)?,
        None => [0.0; 3],
    };
    let rayon = opt_g(&o, &["rayon"], "m", "longueur", quoi)?.map(|g| si(&g, "m")).transpose()?.unwrap_or(0.0);
    let charge = opt_g(&o, &["charge", "q"], "C", "charge", quoi)?.map(|g| si(&g, "C")).transpose()?.unwrap_or(0.0);
    let kl = opt_g(&o, &["frottement", "frottement_lineaire"], "N·s/m", "coefficient de frottement (N·s/m)", quoi)?.map(|g| si(&g, "N·s/m")).transpose()?.unwrap_or(0.0);
    let kq = opt_g(&o, &["frottement_quadratique", "trainee"], "N·s²/m²", "coefficient de traînée (N·s²/m²)", quoi)?.map(|g| si(&g, "N·s²/m²")).transpose()?.unwrap_or(0.0);
    let n = sim.corps.len();
    let couleurs = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"];
    sim.corps.push(Corps {
        nom: opt(&o, &["nom"]).map(Value::to_display).unwrap_or_else(|| format!("corps {}", n + 1)),
        masse, charge, rayon, pos, vit,
        fixe: opt(&o, &["fixe"]).is_some_and(Value::is_truthy),
        couleur: opt(&o, &["couleur"]).map(Value::to_display).unwrap_or_else(|| couleurs[n % couleurs.len()].to_string()),
        frottement: (kl, kq),
        trace: Vec::new(),
    });
    drop(sim);
    Ok(v_corps(s, n))
}

/// Point d'attache : un corps de la simulation, ou une position fixe.
fn point_arg(v: &Value, s: &Sim, dim: usize, quoi: &str) -> FariResult<Point> {
    match v {
        Value::Science(x) => match &**x {
            Valeur::Corps(t, i) if Arc::ptr_eq(t, s) => Ok(Point::Corps(*i)),
            Valeur::Corps(..) => Err(err(format!("{quoi} : ce corps appartient à une autre simulation"))),
            _ => Err(err(format!("{quoi} : corps ou position attendus"))),
        },
        _ => Ok(Point::Fixe(vecteur(v, "m", "position", quoi, dim)?)),
    }
}

fn distance_points(sim: &Simulation, a: Point, b: Point) -> f64 {
    let p = |x: Point| match x {
        Point::Corps(i) => sim.corps[i].pos,
        Point::Fixe(v) => v,
    };
    simulation::norme([p(b)[0] - p(a)[0], p(b)[1] - p(a)[1], p(b)[2] - p(a)[2]])
}

/// s.ressort(a, b, {"raideur": k, "longueur": l0, "amortissement": c}).
fn sim_ressort(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ressort";
    let s = sim_arg(a, quoi)?;
    let o = opts(a, 3, quoi, &[&["raideur", "k"], &["longueur", "longueur_vide", "l0"], &["amortissement"]])?;
    let mut sim = verrou(&s, quoi)?;
    let dim = sim.dim;
    let pa = point_arg(a.get(1).ok_or_else(|| err("ressort(a, b, {…})"))?, &s, dim, quoi)?;
    let pb = point_arg(a.get(2).ok_or_else(|| err("ressort(a, b, {…})"))?, &s, dim, quoi)?;
    let k = opt_g(&o, &["raideur", "k"], "N/m", "raideur", quoi)?.ok_or_else(|| err("ressort : raideur obligatoire ({\"raideur\": 50 N/m})"))?;
    let l0 = match opt_g(&o, &["longueur", "longueur_vide", "l0"], "m", "longueur", quoi)? {
        Some(l) => si(&l, "m")?,
        None => distance_points(&sim, pa, pb),
    };
    let c = opt_g(&o, &["amortissement"], "N·s/m", "amortissement (N·s/m)", quoi)?.map(|g| si(&g, "N·s/m")).transpose()?.unwrap_or(0.0);
    sim.ressorts.push(Ressort { a: pa, b: pb, raideur: si(&k, "N/m")?, longueur: l0, amortissement: c });
    Ok(Value::Null)
}

/// s.lien(a, b, {"longueur": l}) : tige rigide sans masse (pendule).
fn sim_lien(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "lien";
    let s = sim_arg(a, quoi)?;
    let o = opts(a, 3, quoi, &[&["longueur"]])?;
    let mut sim = verrou(&s, quoi)?;
    let dim = sim.dim;
    let pa = point_arg(a.get(1).ok_or_else(|| err("lien(a, b)"))?, &s, dim, quoi)?;
    let pb = point_arg(a.get(2).ok_or_else(|| err("lien(a, b)"))?, &s, dim, quoi)?;
    let l = match opt_g(&o, &["longueur"], "m", "longueur", quoi)? {
        Some(l) => si(&l, "m")?,
        None => distance_points(&sim, pa, pb),
    };
    if l <= 0.0 {
        return Err(err("lien : longueur positive attendue"));
    }
    sim.liens.push(Lien { a: pa, b: pb, longueur: l });
    Ok(Value::Null)
}

/// s.sol(hauteur, {"rebond": e}) : sol horizontal (y = hauteur).
fn sim_sol(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "sol";
    let s = sim_arg(a, quoi)?;
    let o = opts_fin(a, quoi, &[&["rebond", "restitution"]])?;
    let h = match sans_opts(a).get(1) {
        Some(_) => si(&dim_arg(a, 1, quoi, "m", "hauteur")?, "m")?,
        None => 0.0,
    };
    let e = opt(&o, &["rebond", "restitution"]).and_then(Value::to_number).unwrap_or(1.0);
    verrou(&s, quoi)?.sol = Some((h, e));
    Ok(Value::Null)
}

/// s.boite([xmin, ymin], [xmax, ymax], {"rebond": e}).
fn sim_boite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "boite";
    let s = sim_arg(a, quoi)?;
    let o = opts_fin(a, quoi, &[&["rebond", "restitution"]])?;
    let mut sim = verrou(&s, quoi)?;
    let dim = sim.dim;
    let min = vecteur(a.get(1).ok_or_else(|| err("boite([xmin, ymin], [xmax, ymax])"))?, "m", "coin", quoi, dim)?;
    let max = vecteur(a.get(2).ok_or_else(|| err("boite([xmin, ymin], [xmax, ymax])"))?, "m", "coin", quoi, dim)?;
    let e = opt(&o, &["rebond", "restitution"]).and_then(Value::to_number).unwrap_or(1.0);
    sim.boite = Some(Paroi { min, max, rebond: e });
    Ok(Value::Null)
}

/// s.force(f) : f(etat, t) rend la force sur un corps ([Fx, Fy] en N) ;
/// `etat` donne "nom", "masse", "charge", "position", "vitesse".
fn sim_force(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "force";
    let s = sim_arg(a, quoi)?;
    match a.get(1) {
        Some(f @ Value::Func(_)) => {
            verrou(&s, quoi)?.forces.push(f.clone());
            Ok(Value::Null)
        }
        _ => Err(err("force(f) : f(etat, t) rend la force [Fx, Fy] sur le corps décrit par etat")),
    }
}

fn etat_corps(c: &Corps, pos: Vec3, vit: Vec3, dim: usize) -> Value {
    dict(vec![
        ("nom".into(), texte(c.nom.clone())),
        ("masse".into(), g_toujours(gr(c.masse, "kg"))),
        ("charge".into(), g_toujours(gr(c.charge, "C"))),
        ("position".into(), v_vecteur(pos, "m", dim)),
        ("vitesse".into(), v_vecteur(vit, "m/s", dim)),
    ])
}

const AVANCER: Noms = &[&["arret", "arrêt", "jusqua", "jusqu_a"], &["intervalle", "enregistrement"]];

/// s.avancer(durée, {"arret": f}) : f(s) dit quand s'arrêter ; rend la
/// durée réellement simulée.
fn sim_avancer(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "avancer";
    let s = sim_arg(a, quoi)?;
    let o = opts(a, 2, quoi, AVANCER)?;
    let d = si(&dim_arg(a, 1, quoi, "s", "durée")?, "s")?;
    if d <= 0.0 {
        return Err(err("avancer : durée positive attendue"));
    }
    let arret = opt(&o, &["arret", "arrêt", "jusqua", "jusqu_a"]).cloned();
    let intervalle = opt_g(&o, &["intervalle", "enregistrement"], "s", "durée", quoi)?.map(|g| si(&g, "s")).transpose()?.unwrap_or(d / 1000.0);
    avancer(interp, &s, d, intervalle, arret)
}

fn avancer(interp: &mut Interpreter, s: &Sim, d: f64, intervalle: f64, arret: Option<Value>) -> FariResult<Value> {
    let quoi = "avancer";
    let mut sim = verrou(s, quoi)?;
    let forces = sim.forces.clone();
    let dim = sim.dim;
    // Les forces et la condition d'arrêt appellent tour à tour le code Fari.
    let interp = std::cell::RefCell::new(interp);
    let mut perso = |sim: &Simulation, pos: &[Vec3], vit: &[Vec3], t: f64| -> Result<Vec<Vec3>, String> {
        let mut interp = interp.borrow_mut();
        let mut total = vec![[0.0; 3]; pos.len()];
        for f in &forces {
            for (i, c) in sim.corps.iter().enumerate() {
                let etat = etat_corps(c, pos[i], vit[i], dim);
                let v = interp.call_value(f.clone(), vec![etat, g_toujours(gr(t, "s"))], 0).map_err(|e| e.message)?;
                if matches!(v, Value::Null) {
                    continue;
                }
                let x = vecteur(&v, "N", "force", "force", dim).map_err(|e| e.message)?;
                for k in 0..3 {
                    total[i][k] += x[k];
                }
            }
        }
        Ok(total)
    };
    let mut arreter = |sim: &Simulation| -> Result<bool, String> {
        let Some(f) = &arret else { return Ok(false) };
        let mut interp = interp.borrow_mut();
        // La simulation est verrouillée : la fonction reçoit l'état des
        // corps (dictionnaires) et le temps.
        let etats = liste(sim.corps.iter().map(|c| etat_corps(c, c.pos, c.vit, dim)).collect());
        let v = interp.call_value(f.clone(), vec![etats, g_toujours(gr(sim.t, "s"))], 0).map_err(|e| e.message)?;
        Ok(v.is_truthy())
    };
    let fait = r(sim.avancer(d, intervalle, &mut perso, &mut arreter))?;
    Ok(g_v(gr(arrondi_sig(fait, 12), "s")))
}

fn sim_energie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = sim_arg(a, "energie")?;
    let sim = verrou(&s, "energie")?;
    let e = sim.energies();
    let j = |x: f64| g_toujours(gr(arrondi_sig(x, 12), "J"));
    Ok(dict(vec![
        ("cinetique".into(), j(e[0])),
        ("pesanteur".into(), j(e[1])),
        ("elastique".into(), j(e[2])),
        ("gravitation".into(), j(e[3])),
        ("electrique".into(), j(e[4])),
        ("totale".into(), j(e.iter().sum())),
    ]))
}

/// Trajectoire d'un corps : {"t": […], "x": […], "y": […], "vx": …}, en
/// nombres (unités SI), prêts pour `nuage`.
fn sim_trajectoire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (s, i) = match a.first() {
        Some(Value::Science(x)) => match &**x {
            Valeur::Corps(s, i) => (s.clone(), *i),
            Valeur::Simulation(s) => {
                let i = match a.get(1) {
                    Some(Value::Science(c)) => match &**c {
                        Valeur::Corps(_, i) => *i,
                        _ => return Err(err("trajectoire(corps)")),
                    },
                    _ => 0,
                };
                (s.clone(), i)
            }
            _ => return Err(err("trajectoire(corps)")),
        },
        _ => return Err(err("trajectoire(corps)")),
    };
    trajectoire_de(&s, i)
}

fn trajectoire_de(s: &Sim, i: usize) -> FariResult<Value> {
    let sim = verrou(s, "trajectoire")?;
    let c = sim.corps.get(i).ok_or_else(|| err("trajectoire : corps inconnu"))?;
    let col = |f: &dyn Fn(&(f64, Vec3, Vec3)) -> f64| liste(c.trace.iter().map(|p| Value::Float(f(p))).collect());
    let mut v = vec![("t".to_string(), col(&|p| p.0)), ("x".into(), col(&|p| p.1[0])), ("y".into(), col(&|p| p.1[1]))];
    if sim.dim == 3 {
        v.push(("z".into(), col(&|p| p.1[2])));
    }
    v.push(("vx".into(), col(&|p| p.2[0])));
    v.push(("vy".into(), col(&|p| p.2[1])));
    if sim.dim == 3 {
        v.push(("vz".into(), col(&|p| p.2[2])));
    }
    Ok(dict(v))
}

const ANIMER: Noms = &[
    &["duree", "durée"], &["vitesse", "accelere", "accéléré"], &["echelle", "échelle"], &["traces", "trace"],
    &["largeur"], &["hauteur"], &["titre"], &["centre"], &["axes", "plan"],
];

/// s.animer({options}) : ouvre une fenêtre et montre la simulation en
/// temps réel (ou accéléré). Espace : pause ; Échap : fin.
fn sim_animer(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "animer";
    let s = sim_arg(a, quoi)?;
    let o = opts(a, 1, quoi, ANIMER)?;
    let largeur = opt(&o, &["largeur"]).and_then(Value::to_number).unwrap_or(900.0);
    let hauteur = opt(&o, &["hauteur"]).and_then(Value::to_number).unwrap_or(600.0);
    let duree = opt_g(&o, &["duree", "durée"], "s", "durée", quoi)?.map(|g| si(&g, "s")).transpose()?;
    let vitesse = opt(&o, &["vitesse", "accelere", "accéléré"]).and_then(Value::to_number).unwrap_or(1.0);
    let traces = opt(&o, &["traces", "trace"]).is_none_or(Value::is_truthy);
    let titre = opt(&o, &["titre"]).map(Value::to_display).unwrap_or_else(|| "Simulation".into());
    let plan = match opt(&o, &["axes", "plan"]).map(|v| normaliser(&v.to_display())) {
        Some(p) if p == "xz" => (0usize, 2usize),
        Some(p) if p == "yz" => (1, 2),
        _ => (0, 1),
    };
    // Échelle : pixels par mètre, d'après l'étendue des corps.
    let (mut cx, mut cy, echelle) = {
        let sim = verrou(&s, quoi)?;
        let mut xs: Vec<f64> = sim.corps.iter().map(|c| c.pos[plan.0]).collect();
        let mut ys: Vec<f64> = sim.corps.iter().map(|c| c.pos[plan.1]).collect();
        for r in &sim.ressorts {
            for p in [r.a, r.b] {
                if let Point::Fixe(x) = p {
                    xs.push(x[plan.0]);
                    ys.push(x[plan.1]);
                }
            }
        }
        for l in &sim.liens {
            for p in [l.a, l.b] {
                if let Point::Fixe(x) = p {
                    xs.push(x[plan.0]);
                    ys.push(x[plan.1]);
                }
            }
        }
        if let Some(b) = &sim.boite {
            xs.extend([b.min[plan.0], b.max[plan.0]]);
            ys.extend([b.min[plan.1], b.max[plan.1]]);
        }
        if let Some((h, _)) = sim.sol {
            ys.push(h);
        }
        let (x0, x1) = (xs.iter().cloned().fold(f64::INFINITY, f64::min), xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let (y0, y1) = (ys.iter().cloned().fold(f64::INFINITY, f64::min), ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let etendue = (x1 - x0).max(y1 - y0).max(1e-9);
        let echelle = match opt(&o, &["echelle", "échelle"]).and_then(Value::to_number) {
            Some(e) => e,
            None => 0.6 * largeur.min(hauteur) / etendue,
        };
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0, echelle)
    };
    if let Some(Value::List(c)) = opt(&o, &["centre"]) {
        let c = c.0.verrou().clone();
        if c.len() >= 2 {
            cx = en_grandeur(&c[0]).map(|g| si(&g, "m")).transpose()?.unwrap_or(cx);
            cy = en_grandeur(&c[1]).map(|g| si(&g, "m")).transpose()?.unwrap_or(cy);
        }
    }
    let ecran = move |p: Vec3| -> (f64, f64) { (largeur / 2.0 + (p[plan.0] - cx) * echelle, hauteur / 2.0 - (p[plan.1] - cy) * echelle) };
    let appel = |interp: &mut Interpreter, nom: &str, args: Vec<Value>| crate::builtins::call(interp, nom, args, 0);
    let f = Value::Float;
    appel(interp, "jeu_ouvrir", vec![texte(titre), f(largeur), f(hauteur)])?;
    let debut = verrou(&s, quoi)?.t;
    let mut pause = false;
    while appel(interp, "jeu_image", vec![])?.is_truthy() {
        if appel(interp, "touche_appuyee", vec![texte("espace")])?.is_truthy() {
            pause = !pause;
        }
        if appel(interp, "touche_appuyee", vec![texte("echap")])?.is_truthy() {
            break;
        }
        let dt = appel(interp, "jeu_dt", vec![])?.to_number().unwrap_or(1.0 / 60.0) * vitesse;
        let t_actuel = verrou(&s, quoi)?.t;
        if let Some(d) = duree {
            if t_actuel - debut >= d - 1e-12 {
                break;
            }
        }
        if !pause && dt > 0.0 {
            let pas = match duree {
                Some(d) => dt.min(debut + d - t_actuel),
                None => dt,
            };
            if pas > 0.0 {
                avancer(interp, &s, pas, pas / 4.0, None)?;
            }
        }
        // Dessin
        appel(interp, "effacer", vec![texte("#fbfbfa")])?;
        let sim = verrou(&s, quoi)?;
        let corps = sim.corps.clone();
        let ressorts = sim.ressorts.clone();
        let liens = sim.liens.clone();
        let sol = sim.sol;
        let boite = sim.boite.clone();
        let t = sim.t;
        let energie: f64 = sim.energies().iter().sum();
        drop(sim);
        let point = |p: Point| match p {
            Point::Corps(i) => corps[i].pos,
            Point::Fixe(x) => x,
        };
        if let Some((h, _)) = sol {
            let (_, y) = ecran([0.0, h, 0.0]);
            appel(interp, "rectangle", vec![f(0.0), f(y), f(largeur), f(hauteur - y), texte("#d9d4c7")])?;
            appel(interp, "ligne", vec![f(0.0), f(y), f(largeur), f(y), texte("#8c8c8c"), f(2.0)])?;
        }
        if let Some(b) = boite {
            let (x0, y0) = ecran(b.min);
            let (x1, y1) = ecran(b.max);
            appel(interp, "rectangle_contour", vec![f(x0.min(x1)), f(y0.min(y1)), f((x1 - x0).abs()), f((y1 - y0).abs()), texte("#8c8c8c"), f(2.0)])?;
        }
        if traces {
            for c in &corps {
                if c.trace.len() >= 2 {
                    let pas = (c.trace.len() / 600).max(1);
                    let pts: Vec<Value> = c.trace.iter().step_by(pas).chain(std::iter::once(c.trace.last().unwrap_or(&c.trace[0]))).map(|p| {
                        let (x, y) = ecran(p.1);
                        liste(vec![f(x), f(y)])
                    }).collect();
                    appel(interp, "polyligne", vec![liste(pts), liste(vec![f(140.0), f(140.0), f(140.0), f(110.0)]), f(1.5)])?;
                }
            }
        }
        for rs in &ressorts {
            let (x0, y0) = ecran(point(rs.a));
            let (x1, y1) = ecran(point(rs.b));
            // Ressort en zigzag.
            let n = 14;
            let (dx, dy) = (x1 - x0, y1 - y0);
            let l = (dx * dx + dy * dy).sqrt().max(1e-9);
            let (nx, ny) = (-dy / l * 6.0, dx / l * 6.0);
            let pts: Vec<Value> = (0..=n).map(|k| {
                let t = k as f64 / n as f64;
                let s = if k == 0 || k == n { 0.0 } else if k % 2 == 1 { 1.0 } else { -1.0 };
                liste(vec![f(x0 + dx * t + nx * s), f(y0 + dy * t + ny * s)])
            }).collect();
            appel(interp, "polyligne", vec![liste(pts), texte("#555555"), f(2.0)])?;
        }
        for l in &liens {
            let (x0, y0) = ecran(point(l.a));
            let (x1, y1) = ecran(point(l.b));
            appel(interp, "ligne", vec![f(x0), f(y0), f(x1), f(y1), texte("#444444"), f(2.0)])?;
            for p in [l.a, l.b] {
                if let Point::Fixe(x) = p {
                    let (px, py) = ecran(x);
                    appel(interp, "cercle", vec![f(px), f(py), f(4.0), texte("#222222")])?;
                }
            }
        }
        for c in &corps {
            let (x, y) = ecran(c.pos);
            let r_px = (c.rayon * echelle).max(4.0);
            appel(interp, "cercle", vec![f(x), f(y), f(r_px), texte(c.couleur.clone())])?;
        }
        let info = format!("t = {}   E = {}   (espace : pause, Échap : fin)", gr(arrondi_sig(t, 4), "s").afficher(), gr(arrondi_sig(energie, 5), "J").afficher());
        appel(interp, "dessiner_texte", vec![texte(info), f(12.0), f(10.0), f(16.0), texte("#333333")])?;
        if pause {
            appel(interp, "dessiner_texte", vec![texte("pause"), f(largeur - 70.0), f(10.0), f(16.0), texte("#ec4647")])?;
        }
    }
    appel(interp, "jeu_fermer", vec![])?;
    Ok(Value::Null)
}

// ─── Attributs et affichage ──────────────────────────────────────────────

pub fn afficher(x: &Valeur) -> String {
    match x {
        Valeur::Simulation(s) => match s.try_lock() {
            Ok(sim) => format!("<simulation {}D : {} corps, t = {}>", sim.dim, sim.corps.len(), gr(arrondi_sig(sim.t, 6), "s").afficher()),
            Err(_) => "<simulation en cours>".into(),
        },
        Valeur::Corps(s, i) => match s.try_lock() {
            Ok(sim) => sim.corps.get(*i).map_or("<corps>".into(), |c| format!("<{}>", c.nom)),
            Err(_) => "<corps>".into(),
        },
        _ => String::new(),
    }
}

pub const ATTRIBUTS_SIM: &[&str] = &["temps", "corps", "dimensions", "energie", "quantite_mouvement"];
pub const ATTRIBUTS_CORPS: &[&str] = &["nom", "masse", "charge", "rayon", "position", "vitesse", "acceleration", "energie_cinetique", "quantite_mouvement", "trajectoire", "x", "y", "z", "vx", "vy", "vz"];

fn inconnu(nom: &str, quoi: &str, liste_: &[&str]) -> crate::error::FariError {
    let mut e = err(format!("Attribut '{nom}' introuvable sur {quoi}."));
    if let Some(p) = crate::error::suggest(nom, liste_.iter().copied()) {
        e = e.with_hint(p);
    }
    e
}

pub fn attribut(x: &Valeur, nom: &str) -> FariResult<Value> {
    let nom = normaliser(nom);
    match x {
        Valeur::Simulation(s) => {
            let sim = verrou(s, "simulation")?;
            Ok(match nom.as_str() {
                "temps" | "t" => g_toujours(gr(arrondi_sig(sim.t, 12), "s")),
                "corps" => liste((0..sim.corps.len()).map(|i| v_corps(s.clone(), i)).collect()),
                "dimensions" => Value::Int(sim.dim as i64),
                "energie" => g_toujours(gr(arrondi_sig(sim.energies().iter().sum(), 12), "J")),
                "quantite_mouvement" => v_vecteur(sim.quantite_mouvement(), "kg·m/s", sim.dim),
                autre => return Err(inconnu(autre, "une simulation", ATTRIBUTS_SIM)),
            })
        }
        Valeur::Corps(s, i) => {
            let sim = verrou(s, "corps")?;
            let c = sim.corps.get(*i).ok_or_else(|| err("corps inconnu"))?;
            let dim = sim.dim;
            Ok(match nom.as_str() {
                "nom" => texte(c.nom.clone()),
                "masse" => g_toujours(gr(c.masse, "kg")),
                "charge" => g_toujours(gr(c.charge, "C")),
                "rayon" => g_toujours(gr(c.rayon, "m")),
                "position" => v_vecteur(c.pos, "m", dim),
                "vitesse" => v_vecteur(c.vit, "m/s", dim),
                "x" => g_toujours(gr(arrondi_sig(c.pos[0], 12), "m")),
                "y" => g_toujours(gr(arrondi_sig(c.pos[1], 12), "m")),
                "z" => g_toujours(gr(arrondi_sig(c.pos[2], 12), "m")),
                "vx" => g_toujours(gr(arrondi_sig(c.vit[0], 12), "m/s")),
                "vy" => g_toujours(gr(arrondi_sig(c.vit[1], 12), "m/s")),
                "vz" => g_toujours(gr(arrondi_sig(c.vit[2], 12), "m/s")),
                "acceleration" => {
                    let pos: Vec<Vec3> = sim.corps.iter().map(|c| c.pos).collect();
                    let vit: Vec<Vec3> = sim.corps.iter().map(|c| c.vit).collect();
                    let f = sim.forces(&pos, &vit)[*i];
                    v_vecteur([f[0] / c.masse, f[1] / c.masse, f[2] / c.masse], "m/s²", dim)
                }
                "energie_cinetique" => g_toujours(gr(arrondi_sig(0.5 * c.masse * (c.vit[0].powi(2) + c.vit[1].powi(2) + c.vit[2].powi(2)), 12), "J")),
                "quantite_mouvement" => v_vecteur([c.vit[0] * c.masse, c.vit[1] * c.masse, c.vit[2] * c.masse], "kg·m/s", dim),
                "trajectoire" => {
                    drop(sim);
                    return trajectoire_de(s, *i);
                }
                autre => return Err(inconnu(autre, "un corps", ATTRIBUTS_CORPS)),
            })
        }
        _ => Err(err("attribut")),
    }
}
