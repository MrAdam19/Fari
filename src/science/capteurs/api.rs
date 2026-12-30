//! Fonctions Fari des capteurs : ports série, cartes Arduino (Firmata),
//! capteurs de l'ordinateur, acquisition, conversions de capteurs usuels.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use indexmap::IndexMap;

use super::acquisition::{Acquisition, Broche, Reglages, Source, Trace};
use super::appareil::{CarteFari, CarteInterne, PortFari, PortInterne, PortSimule};
use super::firmata::{self, nom_mode};
use super::valeurs::{self, Champ};
use super::{serie, systeme};
use crate::error::{linux_seulement, FariResult};
use crate::interpreter::Interpreter;
use crate::musique::api::{opt, options, verifier_options, Noms};
use crate::science::grandeur::{self as gr, Grandeur};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_v, normaliser, Api, Quand, Valeur};
use crate::value::{FariDict, FariList, Value, Verrou as _};
use Quand::{Si, Toujours};

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Ports série
    (&["ports_serie", "ports_série", "ports"], ports_serie, Toujours),
    (&["trouver_arduino"], trouver_arduino, Toujours),
    (&["port_serie", "port_série", "ouvrir_port"], port_serie, Toujours),
    (&["lire_ligne"], lire_ligne, Toujours),
    (&["lire_lignes"], lire_lignes, Toujours),
    (&["lire_valeurs"], lire_valeurs, Toujours),
    (&["ecrire", "écrire"], ecrire, Si(premier_port)),
    (&["ecrire_ligne", "écrire_ligne"], ecrire_ligne, Si(premier_port)),
    (&["vider"], vider, Si(premier_port)),
    (&["fermer"], fermer, Si(premier_appareil)),
    // Cartes Arduino
    (&["arduino", "carte_arduino"], arduino, Toujours),
    (&["carte_simulee", "carte_simulée", "arduino_simule", "arduino_simulé"], carte_simulee, Toujours),
    (&["mode_broche"], mode_broche, Toujours),
    (&["ecrire_numerique", "écrire_numérique"], ecrire_numerique, Toujours),
    (&["allumer"], allumer, Toujours),
    (&["eteindre", "éteindre"], eteindre, Toujours),
    (&["lire_numerique", "lire_numérique"], lire_numerique, Toujours),
    (&["lire_analogique"], lire_analogique, Toujours),
    (&["lire_tension"], lire_tension, Toujours),
    (&["ecrire_pwm", "écrire_pwm"], ecrire_pwm, Toujours),
    (&["ecrire_tension", "écrire_tension"], ecrire_tension, Toujours),
    (&["servo", "servomoteur"], servo, Toujours),
    (&["i2c_ecrire", "i2c_écrire"], i2c_ecrire, Toujours),
    (&["i2c_lire"], i2c_lire, Toujours),
    (&["intervalle_echantillonnage", "intervalle_échantillonnage"], intervalle_echantillonnage, Toujours),
    (&["tension_reference", "tension_référence"], tension_reference, Toujours),
    (&["simuler"], simuler, Si(premier_carte)),
    (&["simuler_i2c"], simuler_i2c, Toujours),
    // Capteurs de l'ordinateur
    (&["capteurs_systeme", "capteurs_système"], capteurs_systeme, Toujours),
    (&["lire_capteur"], lire_capteur, Toujours),
    // Acquisition
    (&["acquerir", "acquérir", "acquisition"], acquerir, Toujours),
    // Capteurs usuels
    (&["thermistance", "ctn"], thermistance, Toujours),
    (&["resistance_diviseur", "résistance_diviseur"], resistance_diviseur, Toujours),
    (&["temperature_lm35", "température_lm35"], temperature_lm35, Toujours),
    (&["temperature_tmp36", "température_tmp36"], temperature_tmp36, Toujours),
];

// ─── Valeurs ─────────────────────────────────────────────────────────────

fn v_port(p: PortFari) -> Value {
    Value::Science(Arc::new(Valeur::Port(Arc::new(p))))
}

fn v_carte(c: CarteFari) -> Value {
    Value::Science(Arc::new(Valeur::Carte(Arc::new(c))))
}

fn port_de(v: &Value) -> Option<Arc<PortFari>> {
    match v {
        Value::Science(s) => match &**s {
            Valeur::Port(p) => Some(p.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn carte_de(v: &Value) -> Option<Arc<CarteFari>> {
    match v {
        Value::Science(s) => match &**s {
            Valeur::Carte(c) => Some(c.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn premier_port(a: &[Value]) -> bool {
    a.first().and_then(port_de).is_some()
}

fn premier_carte(a: &[Value]) -> bool {
    a.first().and_then(carte_de).is_some()
}

fn premier_appareil(a: &[Value]) -> bool {
    premier_port(a) || premier_carte(a)
}

fn port_arg(a: &[Value], q: &str) -> FariResult<Arc<PortFari>> {
    a.first().and_then(port_de).ok_or_else(|| err(format!("{q} : port série attendu en premier argument (port_serie(…))")))
}

fn carte_arg(a: &[Value], q: &str) -> FariResult<Arc<CarteFari>> {
    a.first().and_then(carte_de).ok_or_else(|| err(format!("{q} : carte attendue en premier argument (arduino(…) ou carte_simulee())")))
}

fn texte(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

fn dict(paires: Vec<(&str, Value)>) -> Value {
    Value::Dict(FariDict::nouveau(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList::nouvelle(v))
}

/// « ecrire_pwm : la broche 2 n'a pas de PWM… ».
fn nomme(q: &str, mut e: crate::error::FariError) -> crate::error::FariError {
    if !e.message.starts_with(q) {
        e.message = format!("{q} : {}", e.message);
    }
    e
}

fn opts(a: &[Value], i: usize, quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    if let Some(v) = a.get(i) {
        if !matches!(v, Value::Dict(_)) {
            return Err(err(format!("{quoi} : options attendues (dictionnaire) en dernier argument, pas {}", v.type_name())));
        }
    }
    if a.len() > i + 1 {
        return Err(err(format!("{quoi} : trop d'arguments")));
    }
    let o = options(a, i);
    verifier_options(&o, quoi, &[admises])?;
    Ok(o)
}

/// Position des options : premier dictionnaire à partir de `i`.
fn pos_options(a: &[Value], i: usize) -> usize {
    (i..a.len()).find(|k| matches!(a[*k], Value::Dict(_))).unwrap_or(a.len())
}

fn unite(s: &str) -> Unite {
    unite::lire(s).unwrap_or_default()
}

/// Durée en secondes : grandeur de temps, ou nombre de secondes.
fn secondes(v: &Value, quoi: &str) -> FariResult<f64> {
    if let Some(g) = en_grandeur(v) {
        if g.unite.est_vide() {
            return Ok(g.v);
        }
        return g.convertir(&unite("s")).map(|g| g.v).map_err(|_| err(format!("{quoi} : durée attendue, reçu {}", g.afficher())));
    }
    v.to_number().ok_or_else(|| err(format!("{quoi} : durée attendue (2 s, 500 ms…), reçu {}", v.to_display())))
}

/// Tension en volts : grandeur ou nombre de volts.
fn volts(v: &Value, quoi: &str) -> FariResult<f64> {
    if let Some(g) = en_grandeur(v) {
        if g.unite.est_vide() {
            return Ok(g.v);
        }
        return g.convertir(&unite("V")).map(|g| g.v).map_err(|_| err(format!("{quoi} : tension attendue, reçu {}", g.afficher())));
    }
    v.to_number().ok_or_else(|| err(format!("{quoi} : tension attendue (3.3 V…), reçu {}", v.to_display())))
}

fn delai(a: &[Value], i: usize, defaut: f64, q: &str) -> FariResult<Duration> {
    let s = match a.get(i) {
        Some(v) if !matches!(v, Value::Dict(_)) => secondes(v, q)?,
        _ => defaut,
    };
    Ok(Duration::from_secs_f64(s.max(0.0)))
}

// ─── Ports série ─────────────────────────────────────────────────────────

fn info_port(p: &serie::InfoPort) -> Value {
    let hex = |x: Option<u16>| x.map_or(Value::Null, |v| Value::Str(format!("{v:04x}")));
    dict(vec![
        ("chemin", Value::Str(p.chemin.clone())),
        ("description", Value::Str(p.description())),
        ("arduino", Value::Bool(p.arduino())),
        ("usb", Value::Bool(p.usb)),
        ("vid", hex(p.vid)),
        ("pid", hex(p.pid)),
        ("fabricant", Value::Str(p.fabricant.clone())),
        ("produit", Value::Str(p.produit.clone())),
        ("numero_serie", Value::Str(p.numero_serie.clone())),
    ])
}

/// Ports série ; les ports intégrés `ttyS` (souvent fictifs) seulement
/// avec `{"tous": vrai}`.
fn ports_serie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "ports_serie", &[&["tous"]])?;
    let tous = opt(&o, &["tous"]).is_some_and(Value::is_truthy);
    Ok(liste(serie::ports().iter().filter(|p| tous || !p.chemin.starts_with("/dev/ttyS")).map(info_port).collect()))
}

/// Chemin du port de la carte Arduino branchée (ou du seul port USB).
fn port_probable() -> Option<String> {
    let ports = serie::ports();
    ports.iter().find(|p| p.arduino()).or_else(|| ports.iter().find(|p| p.usb)).map(|p| p.chemin.clone())
}

const AIDE_PORT: &str = "aucun port série USB trouvé — carte branchée ? Sous ChromeOS, partager d'abord l'appareil USB avec Linux (paramètres de ChromeOS, section Linux) ; sous Linux, l'utilisateur doit être dans le groupe « dialout »";

/// Le port à ouvrir quand le script n'en nomme pas. `suite` complète le message
/// d'erreur.
fn port_par_defaut(q: &str, suite: &str) -> FariResult<String> {
    linux_seulement().map_err(|e| err(format!("{q} : {e}{suite}")))?;
    port_probable().ok_or_else(|| err(format!("{q} : {AIDE_PORT}{suite}")))
}

fn trouver_arduino(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if !a.is_empty() {
        return Err(err("trouver_arduino : pas d'argument"));
    }
    Ok(serie::ports().into_iter().find(|p| p.arduino()).map_or(Value::Null, |p| Value::Str(p.chemin)))
}

fn est_simule(s: &str) -> bool {
    matches!(normaliser(s).as_str(), "simule" | "simulee" | "simulation" | "simulé" | "simulée")
}

const OPTIONS_PORT: Noms = &[&["vitesse", "bauds"], &["attente"], &["lignes", "generateur"], &["periode"]];

fn port_serie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "port_serie";
    let k = pos_options(a, 0);
    let o = opts(a, k, q, OPTIONS_PORT)?;
    let chemin = match a.first() {
        Some(Value::Str(s)) if k > 0 => s.clone(),
        Some(v) if k > 0 => return Err(err(format!("{q} : chemin du port attendu (\"/dev/ttyACM0\"), reçu {}", v.to_display()))),
        _ => port_par_defaut(q, "")?,
    };
    if est_simule(&chemin) {
        let f = opt(&o, &["lignes", "generateur"]).cloned();
        let periode = match opt(&o, &["periode"]) {
            Some(v) => secondes(v, q)?,
            None => 1.0,
        };
        if periode <= 0.0 {
            return Err(err(format!("{q} : la période doit être positive")));
        }
        return Ok(v_port(PortFari { chemin: "simulé".into(), vitesse: 0, interne: std::sync::Mutex::new(Some(PortInterne::Simule(PortSimule::nouveau(f, periode)))) }));
    }
    let vitesse = match (a.get(1).filter(|_| k > 1), opt(&o, &["vitesse", "bauds"])) {
        (Some(v), _) | (None, Some(v)) => v.to_number().ok_or_else(|| err(format!("{q} : vitesse en bauds attendue (9600, 115200…)")))? as u32,
        (None, None) => 9600,
    };
    let p = serie::Port::ouvrir(&chemin, vitesse).map_err(|e| err(format!("{q} : {e}")))?;
    if let Some(v) = opt(&o, &["attente"]) {
        // Une carte Arduino redémarre quand le port s'ouvre.
        crate::interruption::dormir((secondes(v, q)? * 1000.0) as u64)?;
    }
    Ok(v_port(PortFari { chemin, vitesse, interne: std::sync::Mutex::new(Some(PortInterne::Reel(p))) }))
}

fn lire_ligne(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_ligne";
    let p = port_arg(a, q)?;
    let d = delai(a, 1, 1.0, q)?;
    Ok(p.lire_ligne(i, d).map_err(|e| nomme(q, e))?.map_or(Value::Null, Value::Str))
}

fn lire_lignes(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_lignes";
    let p = port_arg(a, q)?;
    let d = delai(a, 1, 0.1, q)?;
    Ok(liste(p.lignes(i, d).map_err(|e| nomme(q, e))?.into_iter().map(Value::Str).collect()))
}

fn valeur_champ(c: &Champ) -> Value {
    match c {
        Champ::Entier(n) => Value::Int(*n),
        Champ::Reel(x) if x.is_nan() => Value::Null,
        Champ::Reel(x) => Value::Float(*x),
        Champ::Grandeur(g) => g_v(g.clone()),
        Champ::Texte(t) => Value::Str(t.clone()),
    }
}

/// Liste des valeurs, ou dictionnaire si la ligne nomme ses valeurs.
fn valeurs_ligne(champs: &[(Option<String>, Champ)], noms: &[String]) -> Value {
    if champs.iter().all(|c| c.0.is_none()) && noms.is_empty() {
        return liste(champs.iter().map(|c| valeur_champ(&c.1)).collect());
    }
    let mut d: IndexMap<String, Value> = IndexMap::new();
    let mut k = 0;
    for (nom, c) in champs {
        let n = match nom {
            Some(n) => n.clone(),
            None => {
                k += 1;
                noms.get(k - 1).cloned().unwrap_or_else(|| format!("v{k}"))
            }
        };
        d.insert(n, valeur_champ(c));
    }
    Value::Dict(FariDict::nouveau(d))
}

const OPTIONS_VALEURS: Noms = &[&["delai", "attente"], &["noms"]];

fn noms_opt(o: &IndexMap<String, Value>, q: &str) -> FariResult<Vec<String>> {
    match opt(o, &["noms"]) {
        None => Ok(Vec::new()),
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| texte(v).ok_or_else(|| err(format!("{q} : noms : liste de textes attendue")))).collect(),
        Some(Value::Str(s)) => Ok(s.split([',', ';']).map(|x| x.trim().to_string()).collect()),
        Some(_) => Err(err(format!("{q} : noms : liste de textes attendue"))),
    }
}

fn lire_valeurs(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_valeurs";
    let o = opts(a, 1, q, OPTIONS_VALEURS)?;
    let noms = noms_opt(&o, q)?;
    let ligne = match a.first() {
        Some(Value::Str(s)) => s.clone(),
        Some(v) if port_de(v).is_some() => {
            let p = port_de(v).unwrap();
            let d = match opt(&o, &["delai", "attente"]) {
                Some(v) => secondes(v, q)?,
                None => 2.0,
            };
            // Les lignes vides (ou de texte seul, en tête) sont passées.
            let fin = std::time::Instant::now() + Duration::from_secs_f64(d);
            loop {
                let reste = fin.saturating_duration_since(std::time::Instant::now());
                match p.lire_ligne(i, reste).map_err(|e| nomme(q, e))? {
                    Some(l) if !valeurs::analyser(&l).is_empty() => break l,
                    Some(_) => continue,
                    None => return Ok(Value::Null),
                }
            }
        }
        _ => return Err(err(format!("{q} : port série ou ligne de texte attendu"))),
    };
    Ok(valeurs_ligne(&valeurs::analyser(&ligne), &noms))
}

fn texte_arg(a: &[Value], i: usize, q: &str) -> FariResult<String> {
    match a.get(i) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(Value::Null) | None => Err(err(format!("{q} : texte attendu"))),
        Some(v) => Ok(v.to_display()),
    }
}

fn ecrire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ecrire";
    let p = port_arg(a, q)?;
    if a.len() != 2 {
        return Err(err(format!("{q} : ecrire(port, texte)")));
    }
    p.ecrire(&texte_arg(a, 1, q)?).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn ecrire_ligne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ecrire_ligne";
    let p = port_arg(a, q)?;
    if a.len() != 2 {
        return Err(err(format!("{q} : ecrire_ligne(port, texte)")));
    }
    p.ecrire(&format!("{}\n", texte_arg(a, 1, q)?)).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn vider(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    port_arg(a, "vider")?.vider()?;
    Ok(Value::Null)
}

fn fermer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Some(p) = a.first().and_then(port_de) {
        p.fermer();
    } else if let Some(c) = a.first().and_then(carte_de) {
        c.fermer();
    }
    Ok(Value::Null)
}

// ─── Cartes ──────────────────────────────────────────────────────────────

const OPTIONS_CARTE: Noms = &[&["vitesse", "bauds"], &["attente"], &["reference", "tension_reference"]];

fn arduino(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "arduino";
    let k = pos_options(a, 0);
    let o = opts(a, k, q, OPTIONS_CARTE)?;
    let chemin = match a.first() {
        Some(Value::Str(s)) if k > 0 => s.clone(),
        Some(v) if k > 0 => return Err(err(format!("{q} : chemin du port attendu (\"/dev/ttyACM0\"), reçu {}", v.to_display()))),
        _ => port_par_defaut(q, " (ou arduino(\"simulee\") pour une carte simulée)")?,
    };
    let carte = if est_simule(&chemin) {
        CarteFari::simulee()
    } else {
        let vitesse = opt(&o, &["vitesse", "bauds"]).and_then(Value::to_number).unwrap_or(57600.0) as u32;
        let attente = match opt(&o, &["attente"]) {
            Some(v) => secondes(v, q)?,
            None => 2.0,
        };
        let c = firmata::Carte::connecter(&chemin, vitesse, Duration::from_secs_f64(attente.max(0.0))).map_err(|e| err(format!("{q} : {e}")))?;
        CarteFari::nouvelle(&chemin, CarteInterne::Reelle(c))
    };
    if let Some(v) = opt(&o, &["reference", "tension_reference"]) {
        *carte.reference.verrou() = volts(v, q)?;
    }
    Ok(v_carte(carte))
}

fn carte_simulee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "carte_simulee", &[&["reference", "tension_reference"]])?;
    let c = CarteFari::simulee();
    if let Some(v) = opt(&o, &["reference", "tension_reference"]) {
        *c.reference.verrou() = volts(v, "carte_simulee")?;
    }
    Ok(v_carte(c))
}

fn broche_arg(c: &CarteFari, a: &[Value], i: usize, q: &str) -> FariResult<usize> {
    let v = a.get(i).ok_or_else(|| err(format!("{q} : broche attendue (13, \"A0\"…)")))?;
    c.broche(v).map_err(|e| err(format!("{q} : {}", e.message)))
}

fn mode_broche(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "mode_broche";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let m = texte(a.get(2).unwrap_or(&Value::Null)).ok_or_else(|| err(format!("{q} : mode attendu (\"entree\", \"sortie\", \"pwm\", \"servo\", \"analogique\", \"entree_pullup\")")))?;
    let mode = firmata::mode_depuis_nom(&normaliser(&m)).ok_or_else(|| err(format!("{q} : mode « {m} » inconnu (\"entree\", \"sortie\", \"pwm\", \"servo\", \"analogique\", \"entree_pullup\")")))?;
    c.regler_mode(b, mode).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn niveau(v: &Value) -> bool {
    match v {
        Value::Str(s) => matches!(normaliser(s).as_str(), "haut" | "high" | "1" | "vrai" | "allume"),
        autre => autre.is_truthy(),
    }
}

fn ecrire_numerique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ecrire_numerique";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let v = a.get(2).ok_or_else(|| err(format!("{q} : valeur attendue (vrai/faux, 1/0, \"haut\"/\"bas\")")))?;
    c.ecrire_numerique(b, niveau(v)).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn allumer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "allumer";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    c.ecrire_numerique(b, true).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn eteindre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "eteindre";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    c.ecrire_numerique(b, false).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn lire_numerique(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_numerique";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let o = opts(a, 2, q, &[&["pullup", "tirage"]])?;
    let pullup = opt(&o, &["pullup", "tirage"]).map(Value::is_truthy);
    Ok(Value::Bool(c.lire_numerique(i, b, pullup).map_err(|e| nomme(q, e))?))
}

fn lire_analogique(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_analogique";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    opts(a, 2, q, &[])?;
    Ok(Value::Int(c.lire_analogique(i, b).map_err(|e| nomme(q, e))?.0 as i64))
}

const OPTIONS_TENSION: Noms = &[&["moyenne", "mesures"], &["reference", "tension_reference"]];

/// Tension d'une entrée analogique, avec son incertitude : quantification
/// (q/√12) et, sur plusieurs mesures, dispersion de la moyenne.
fn lire_tension(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_tension";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let o = opts(a, 2, q, OPTIONS_TENSION)?;
    let n = opt(&o, &["moyenne", "mesures"]).and_then(Value::to_number).unwrap_or(1.0).max(1.0) as usize;
    let reference = match opt(&o, &["reference", "tension_reference"]) {
        Some(v) => volts(v, q)?,
        None => *c.reference.verrou(),
    };
    let (brutes, bits) = c.echantillons(i, b, n).map_err(|e| nomme(q, e))?;
    let pas = reference / ((1u32 << bits) - 1) as f64;
    let v: Vec<f64> = brutes.iter().map(|x| *x as f64 * pas).collect();
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let mut u2 = pas * pas / 12.0;
    if v.len() > 1 {
        let s2 = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64;
        u2 += s2 / v.len() as f64;
    }
    Ok(g_v(Grandeur::mesure(m, u2.sqrt(), unite("V"))))
}

/// Rapport cyclique : nombre de 0 à 1, ou pourcentage (`50 %`).
fn rapport(v: &Value, q: &str) -> FariResult<f64> {
    if let Some(g) = en_grandeur(v) {
        let s = gr::sans_unite(&g).map_err(|_| err(format!("{q} : rapport cyclique attendu (0.5 ou 50 %), reçu {}", g.afficher())))?;
        return Ok(s.v);
    }
    v.to_number().ok_or_else(|| err(format!("{q} : rapport cyclique attendu (0.5 ou 50 %)")))
}

fn ecrire_pwm(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ecrire_pwm";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let r = rapport(a.get(2).ok_or_else(|| err(format!("{q} : rapport cyclique attendu (0.5 ou 50 %)")))?, q)?;
    if !(0.0..=1.0).contains(&r) {
        return Err(err(format!("{q} : rapport cyclique entre 0 et 1 (0 % et 100 %), pas {r}")));
    }
    c.ecrire_pwm(b, r).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

/// Tension moyenne d'une sortie PWM (U = rapport × tension de référence).
fn ecrire_tension(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "ecrire_tension";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let u = volts(a.get(2).ok_or_else(|| err(format!("{q} : tension attendue")))?, q)?;
    let reference = *c.reference.verrou();
    if !(0.0..=reference + 1e-12).contains(&u) {
        return Err(err(format!("{q} : tension entre 0 V et {} V", gr::fmt_nombre(reference))));
    }
    c.ecrire_pwm(b, u / reference).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

/// Angle en degrés : un nombre seul est en degrés (comme `servo.write`
/// d'Arduino) ; un angle écrit `90°` ou en radians (expression) est converti.
fn degres(v: &Value, q: &str) -> FariResult<f64> {
    match v {
        Value::Int(n) => Ok(*n as f64),
        Value::Float(x) => Ok(*x),
        Value::Sym(_) => v.to_number().map(f64::to_degrees).ok_or_else(|| err(format!("{q} : angle attendu"))),
        autre => {
            let g = en_grandeur(autre).ok_or_else(|| err(format!("{q} : angle attendu (90 ou 90°)")))?;
            if g.unite.est_vide() {
                return Ok(g.v);
            }
            g.convertir(&unite("°")).map(|g| g.v).map_err(|_| err(format!("{q} : angle attendu, reçu {}", g.afficher())))
        }
    }
}

fn servo(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "servo";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let angle = degres(a.get(2).ok_or_else(|| err(format!("{q} : angle attendu (0 à 180)")))?, q)?;
    if !(0.0..=180.0).contains(&angle) {
        return Err(err(format!("{q} : angle entre 0 et 180°, pas {}", gr::fmt_nombre(angle))));
    }
    c.servo(b, angle).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn entier(v: Option<&Value>, q: &str, quoi: &str) -> FariResult<i64> {
    v.and_then(Value::to_number).filter(|x| x.fract() == 0.0).map(|x| x as i64).ok_or_else(|| err(format!("{q} : {quoi} attendu (entier)")))
}

fn octets(v: Option<&Value>, q: &str) -> FariResult<Vec<u8>> {
    let l: Vec<Value> = match v {
        Some(Value::List(l)) => l.0.verrou().clone(),
        Some(x) => vec![x.clone()],
        None => return Err(err(format!("{q} : octets attendus ([0x20, 0x01])"))),
    };
    l.iter().map(|x| entier(Some(x), q, "octet").and_then(|n| u8::try_from(n).map_err(|_| err(format!("{q} : octet entre 0 et 255, pas {n}"))))).collect()
}

fn i2c_ecrire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "i2c_ecrire";
    let c = carte_arg(a, q)?;
    let adresse = entier(a.get(1), q, "adresse")?;
    c.i2c_ecrire(adresse as u16, &octets(a.get(2), q)?).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

/// `i2c_lire(carte, adresse, n)` ou `i2c_lire(carte, adresse, registre, n)`.
fn i2c_lire(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "i2c_lire";
    let c = carte_arg(a, q)?;
    let adresse = entier(a.get(1), q, "adresse")? as u16;
    let (registre, n) = match a.len() {
        3 => (None, entier(a.get(2), q, "nombre d'octets")?),
        4 => (Some(entier(a.get(2), q, "registre")? as u16), entier(a.get(3), q, "nombre d'octets")?),
        _ => return Err(err(format!("{q} : i2c_lire(carte, adresse, n) ou i2c_lire(carte, adresse, registre, n)"))),
    };
    let r = c.i2c_lire(i, adresse, registre, n.max(0) as usize).map_err(|e| nomme(q, e))?;
    Ok(liste(r.into_iter().map(|o| Value::Int(o as i64)).collect()))
}

fn intervalle_echantillonnage(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "intervalle_echantillonnage";
    let c = carte_arg(a, q)?;
    let s = secondes(a.get(1).ok_or_else(|| err(format!("{q} : durée attendue (10 ms)")))?, q)?;
    c.intervalle((s * 1000.0).round().clamp(1.0, 16383.0) as u32).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn tension_reference(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "tension_reference";
    let c = carte_arg(a, q)?;
    if let Some(v) = a.get(1) {
        let u = volts(v, q)?;
        if u <= 0.0 {
            return Err(err(format!("{q} : tension positive attendue")));
        }
        *c.reference.verrou() = u;
    }
    let u = *c.reference.verrou();
    Ok(g_v(Grandeur::new(u, unite("V"))))
}

fn simuler(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "simuler";
    let c = carte_arg(a, q)?;
    let b = broche_arg(&c, a, 1, q)?;
    let f = a.get(2).cloned().ok_or_else(|| err(format!("{q} : fonction du temps (ou valeur) attendue")))?;
    c.simuler(b, f).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

fn simuler_i2c(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "simuler_i2c";
    let c = carte_arg(a, q)?;
    let adresse = entier(a.get(1), q, "adresse")?;
    let f = a.get(2).cloned().ok_or_else(|| err(format!("{q} : fonction(registre, n) attendue")))?;
    c.simuler_i2c(adresse as u16, f).map_err(|e| nomme(q, e))?;
    Ok(Value::Null)
}

// ─── Affichage et attributs ──────────────────────────────────────────────

pub fn afficher_port(p: &PortFari) -> String {
    match p.interne.verrou().as_ref() {
        None => format!("port série {} (fermé)", p.chemin),
        Some(PortInterne::Simule(s)) if s.generateur.is_some() => format!("port série simulé (une ligne toutes les {} s)", gr::fmt_nombre(s.periode)),
        Some(PortInterne::Simule(_)) => "port série simulé (en boucle)".to_string(),
        Some(PortInterne::Reel(_)) => format!("port série {} ({} bauds)", p.chemin, p.vitesse),
    }
}

pub fn afficher_carte(c: &CarteFari) -> String {
    let Ok(e) = c.etat() else { return format!("carte Arduino {} (fermée)", c.chemin) };
    let n = e.nb_broches();
    if c.est_simulee() {
        return format!("carte Arduino simulée (Uno, {n} broches)");
    }
    let logiciel = e.firmware.as_ref().map(|(nom, a, b)| format!("{} {a}.{b}", nom.trim_end_matches(".ino"))).unwrap_or_else(|| "Firmata".into());
    format!("carte Arduino {} ({logiciel}, {n} broches)", c.chemin)
}

fn broches_carte(c: &CarteFari) -> FariResult<Value> {
    let e = c.etat()?;
    let mut v = Vec::new();
    for b in 0..e.nb_broches() {
        let modes = e.modes(b);
        if modes.is_empty() {
            continue;
        }
        v.push(dict(vec![
            ("broche", Value::Str(e.nom_broche(b))),
            ("numero", Value::Int(b as i64)),
            ("modes", liste(modes.iter().map(|m| Value::Str(nom_mode(*m))).collect())),
            ("mode", c.mode(b).map_or(Value::Null, |m| Value::Str(nom_mode(m)))),
            ("sortie", c.sortie(b).map_or(Value::Null, Value::Float)),
        ]));
    }
    Ok(liste(v))
}

/// Sorties écrites, en tableau : t (s), broche, mode, valeur.
fn journal_carte(c: &CarteFari) -> FariResult<Value> {
    use crate::science::donnees::tableau::{Colonne, Tableau};
    let e = c.etat()?;
    let j = c.journal.verrou().clone();
    let t = Tableau {
        colonnes: vec![
            Colonne::nombres("t", unite("s"), j.iter().map(|x| x.0).collect(), None),
            Colonne::textes("broche", j.iter().map(|x| e.nom_broche(x.1)).collect()),
            Colonne::textes("mode", j.iter().map(|x| nom_mode(x.2)).collect()),
            Colonne::nombres("valeur", Unite::vide(), j.iter().map(|x| x.3).collect(), None),
        ],
    };
    Ok(crate::science::donnees::api::v_tableau(t))
}

pub fn attribut_port(p: &PortFari, nom: &str) -> FariResult<Value> {
    Ok(match normaliser(nom).as_str() {
        "chemin" => Value::Str(p.chemin.clone()),
        "vitesse" => Value::Int(p.vitesse as i64),
        "simule" => Value::Bool(p.simule()),
        "ouvert" => Value::Bool(p.ouvert()),
        "recu" | "ecrit" => match p.interne.verrou().as_ref() {
            Some(PortInterne::Simule(s)) => liste(s.recu.iter().cloned().map(Value::Str).collect()),
            _ => return Err(err(".recu : seulement sur un port simulé (ce que le programme lui a écrit)")),
        },
        _ => return Err(err(format!("un port série n'a pas d'attribut « {nom} » (chemin, vitesse, simule, ouvert, recu)"))),
    })
}

pub fn attribut_carte(c: &CarteFari, nom: &str) -> FariResult<Value> {
    Ok(match normaliser(nom).as_str() {
        "chemin" => Value::Str(c.chemin.clone()),
        "simulee" | "simule" => Value::Bool(c.est_simulee()),
        "ouverte" | "ouvert" => Value::Bool(c.ouverte()),
        "broches" => broches_carte(c)?,
        "journal" => journal_carte(c)?,
        "reference" | "tension_reference" => g_v(Grandeur::new(*c.reference.verrou(), unite("V"))),
        "firmware" | "logiciel" => c.etat()?.firmware.map_or(Value::Null, |(n, a, b)| Value::Str(format!("{n} {a}.{b}"))),
        "nb_broches" => Value::Int(c.etat()?.nb_broches() as i64),
        _ => return Err(err(format!("une carte n'a pas d'attribut « {nom} » (chemin, simulee, ouverte, broches, journal, reference, firmware, nb_broches)"))),
    })
}

// ─── Capteurs de l'ordinateur ────────────────────────────────────────────

fn mesure_systeme(c: &systeme::Capteur) -> Value {
    match c.lire() {
        Some(x) if c.unite.is_empty() && x.fract() == 0.0 => Value::Int(x as i64),
        Some(x) => g_v(Grandeur::new(x, unite(c.unite))),
        None => Value::Null,
    }
}

fn capteurs_systeme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if !a.is_empty() {
        return Err(err("capteurs_systeme : pas d'argument"));
    }
    Ok(liste(
        systeme::liste()
            .iter()
            .map(|c| dict(vec![("nom", Value::Str(c.nom.clone())), ("description", Value::Str(c.description.clone())), ("valeur", mesure_systeme(c))]))
            .collect(),
    ))
}

fn capteur_nomme(nom: &str, q: &str) -> FariResult<systeme::Capteur> {
    let tous = systeme::liste();
    let n = nom.trim().to_lowercase();
    if let Some(c) = tous.iter().find(|c| c.nom == n) {
        return Ok(c.clone());
    }
    let mut e = err(format!(
        "{q} : pas de capteur « {nom} » sur cet ordinateur{}",
        if tous.is_empty() { " (aucun capteur lisible)".to_string() } else { format!(" — capteurs : {}", tous.iter().map(|c| c.nom.as_str()).collect::<Vec<_>>().join(", ")) }
    ));
    if let Some(p) = crate::error::suggest(&n, tous.iter().map(|c| c.nom.as_str())) {
        e = e.with_hint(p);
    }
    Err(e)
}

fn lire_capteur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "lire_capteur";
    let nom = texte(a.first().unwrap_or(&Value::Null)).ok_or_else(|| err(format!("{q} : nom du capteur attendu (voir capteurs_systeme())")))?;
    let c = capteur_nomme(&nom, q)?;
    match mesure_systeme(&c) {
        Value::Null => Err(err(format!("{q} : « {nom} » ne se lit plus"))),
        v => Ok(v),
    }
}

// ─── Acquisition ─────────────────────────────────────────────────────────

const OPTIONS_ACQUISITION: Noms = &[
    &["duree"], &["periode"], &["frequence"], &["nombre", "mesures"], &["arreter_si", "jusqua", "arret"],
    &["temps"], &["noms"], &["unites"], &["fichier"], &["tracer", "courbe"], &["fenetre"], &["titre"],
    &["broches", "broche"], &["en"], &["reference", "tension_reference"], &["incertitude", "incertitudes"], &["pullup", "tirage"],
    &["taille", "largeur", "hauteur"], &["grille"], &["legende"], &["y", "ymin", "ymax"], &["etiquette_y", "nom_y"],
];

fn acquerir(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "acquerir";
    let o = opts(a, 1, q, OPTIONS_ACQUISITION)?;
    let src = a.first().ok_or_else(|| err(format!("{q} : source attendue (fonction, carte, port série, nom de capteur)")))?;
    let mut noms = noms_opt(&o, q)?;
    let source = if let Some(p) = port_de(src) {
        Source::Port(p)
    } else if let Some(c) = carte_de(src) {
        let liste_broches: Vec<Value> = match opt(&o, &["broches", "broche"]) {
            None => vec![Value::Str("A0".into())],
            Some(Value::List(l)) => l.0.verrou().clone(),
            Some(v) => vec![v.clone()],
        };
        let e = c.etat()?;
        let mut broches = Vec::new();
        for (k, v) in liste_broches.iter().enumerate() {
            let b = c.broche(v).map_err(|e| err(format!("{q} : {}", e.message)))?;
            let analogique = e.canal(b).is_some() && !matches!(v, Value::Int(_)) || c.mode(b) == Some(firmata::ANALOGIQUE);
            let nom = noms.get(k).cloned().unwrap_or_else(|| e.nom_broche(b));
            broches.push(Broche { numero: b, nom, analogique });
        }
        noms.clear();
        let brut = match opt(&o, &["en"]).and_then(texte).map(|s| normaliser(&s)) {
            None => false,
            Some(s) if s == "tension" || s == "volts" => false,
            Some(s) if s == "brut" || s == "brute" || s == "valeur_brute" => true,
            Some(s) => return Err(err(format!("{q} : « en » vaut \"tension\" ou \"brut\", pas « {s} »"))),
        };
        Source::Carte { carte: c, broches, brut }
    } else if let Some(nom) = texte(src) {
        Source::Systeme(vec![capteur_nomme(&nom, q)?])
    } else if let Value::List(l) = src {
        let mut v = Vec::new();
        for x in l.0.verrou().iter() {
            let n = texte(x).ok_or_else(|| err(format!("{q} : liste de noms de capteurs attendue")))?;
            v.push(capteur_nomme(&n, q)?);
        }
        Source::Systeme(v)
    } else if matches!(src, Value::Func(_) | Value::Instance(_) | Value::Sym(_)) {
        Source::Fonction(src.clone())
    } else {
        return Err(err(format!("{q} : source attendue (fonction, carte, port série, nom de capteur), reçu {}", src.type_name())));
    };
    let periode = match (opt(&o, &["periode"]), opt(&o, &["frequence"])) {
        (Some(_), Some(_)) => return Err(err(format!("{q} : donner la période ou la fréquence, pas les deux"))),
        (Some(p), None) => secondes(p, q)?,
        (None, Some(f)) => {
            let f = match en_grandeur(f) {
                Some(g) if !g.unite.est_vide() => g.convertir(&unite("Hz")).map(|g| g.v).map_err(|_| err(format!("{q} : fréquence attendue, reçu {}", g.afficher())))?,
                _ => f.to_number().ok_or_else(|| err(format!("{q} : fréquence attendue (10 Hz)")))?,
            };
            if f <= 0.0 {
                return Err(err(format!("{q} : la fréquence doit être positive")));
            }
            1.0 / f
        }
        (None, None) => 0.1,
    };
    let duree = opt(&o, &["duree"]).map(|v| secondes(v, q)).transpose()?;
    let nombre = opt(&o, &["nombre", "mesures"]).map(|v| entier(Some(v), q, "nombre de mesures").map(|n| n.max(0) as usize)).transpose()?;
    let simule = match opt(&o, &["temps"]).and_then(texte).map(|s| normaliser(&s)) {
        None => false,
        Some(s) if s == "reel" => false,
        Some(s) if est_simule(&s) => true,
        Some(s) => return Err(err(format!("{q} : « temps » vaut \"reel\" ou \"simule\", pas « {s} »"))),
    };
    let (mut unites_liste, mut unites_noms) = (Vec::new(), HashMap::new());
    match opt(&o, &["unites"]) {
        None => {}
        Some(Value::List(l)) => {
            for v in l.0.verrou().iter() {
                unites_liste.push(match v {
                    Value::Null => None,
                    v => Some(unite::lire(&texte(v).ok_or_else(|| err(format!("{q} : unites : textes attendus (\"°C\")")))?).map_err(|e| err(format!("{q} : {e}")))?),
                });
            }
        }
        Some(Value::Dict(d)) => {
            for (k, v) in d.0.verrou().iter() {
                let u = unite::lire(&texte(v).ok_or_else(|| err(format!("{q} : unites : textes attendus (\"°C\")")))?).map_err(|e| err(format!("{q} : {e}")))?;
                unites_noms.insert(k.clone(), u);
            }
        }
        Some(_) => return Err(err(format!("{q} : unites : liste ou dictionnaire d'unités attendu"))),
    }
    let trace = match opt(&o, &["tracer", "courbe"]) {
        None => Trace::Aucun,
        Some(Value::Str(f)) => Trace::Fichier(f.clone()),
        Some(v) if v.is_truthy() => Trace::Fenetre,
        Some(_) => Trace::Aucun,
    };
    let options_figure: IndexMap<String, Value> = o
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "taille" | "largeur" | "hauteur" | "grille" | "legende" | "y" | "ymin" | "ymax" | "etiquette_y" | "nom_y"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let reference = match opt(&o, &["reference", "tension_reference"]) {
        Some(v) => volts(v, q)?,
        None => match &source {
            Source::Carte { carte, .. } => *carte.reference.verrou(),
            _ => 5.0,
        },
    };
    let r = Reglages {
        periode,
        duree,
        nombre,
        arret: opt(&o, &["arreter_si", "jusqua", "arret"]).cloned(),
        simule,
        noms,
        unites_liste,
        unites_noms,
        fichier: opt(&o, &["fichier"]).and_then(texte),
        trace,
        fenetre: opt(&o, &["fenetre"]).map(|v| secondes(v, q)).transpose()?,
        titre: opt(&o, &["titre"]).and_then(texte),
        options_figure,
        reference,
        incertitude: opt(&o, &["incertitude", "incertitudes"]).is_none_or(Value::is_truthy),
        pullup: opt(&o, &["pullup", "tirage"]).map(Value::is_truthy),
    };
    let acq = Acquisition::nouvelle(source, r).map_err(|e| err(format!("{q} : {}", e.message)))?;
    let t = acq.lancer(i)?;
    Ok(crate::science::donnees::api::v_tableau(t))
}

// ─── Capteurs usuels ─────────────────────────────────────────────────────

fn grandeur_arg(a: &[Value], i: usize, q: &str, quoi: &str) -> FariResult<Grandeur> {
    let v = a.get(i).ok_or_else(|| err(format!("{q} : {quoi} attendue")))?;
    en_grandeur(v).ok_or_else(|| err(format!("{q} : {quoi} attendue, reçu {}", v.to_display())))
}

/// Grandeur d'une option, un nombre seul étant pris dans `unite_defaut`.
fn grandeur_opt(o: &IndexMap<String, Value>, noms: &[&str], defaut: Grandeur, unite_defaut: &str, q: &str) -> FariResult<Grandeur> {
    let Some(v) = opt(o, noms) else { return Ok(defaut) };
    let g = en_grandeur(v).ok_or_else(|| err(format!("{q} : {} : grandeur attendue", noms[0])))?;
    if g.unite.est_vide() && !unite_defaut.is_empty() {
        return Ok(Grandeur { unite: unite(unite_defaut), ..g });
    }
    Ok(g)
}

/// En unité `u` (un nombre seul est déjà dans cette unité).
fn dans(g: &Grandeur, u: &str, q: &str) -> FariResult<Grandeur> {
    if g.unite.est_vide() {
        return Ok(Grandeur { unite: unite(u), ..g.clone() });
    }
    g.convertir(&unite(u)).map_err(|_| err(format!("{q} : {} ne se convertit pas en {u}", g.afficher())))
}

fn r_err(e: String) -> crate::error::FariError {
    err(e)
}

const OPTIONS_CTN: Noms = &[&["beta", "b"], &["r0", "r25"], &["t0", "t25"], &["a"], &["b_sh", "coef_b"], &["c"]];

/// Température d'une thermistance CTN : modèle β (1/T = 1/T₀ + ln(R/R₀)/β)
/// ou Steinhart-Hart (1/T = A + B ln R + C ln³ R, R en Ω).
fn thermistance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "thermistance";
    let r = dans(&grandeur_arg(a, 0, q, "résistance")?, "Ω", q)?;
    let o = opts(a, 1, q, OPTIONS_CTN)?;
    let un = Grandeur::nombre(1.0);
    let inv_t = if opt(&o, &["a"]).is_some() {
        let coef = |n: &[&str]| -> FariResult<f64> { opt(&o, n).and_then(Value::to_number).ok_or_else(|| err(format!("{q} : coefficients a, b_sh et c de Steinhart-Hart attendus"))) };
        let (ca, cb, cc) = (coef(&["a"])?, coef(&["b_sh", "coef_b"])?, coef(&["c"])?);
        let ln_r = gr::fonction(&Grandeur { unite: Unite::vide(), ..r.clone() }, f64::ln, |x| 1.0 / x).map_err(r_err)?;
        let l3 = gr::puissance(&ln_r, 3.0).map_err(r_err)?;
        let somme = gr::ajouter(&Grandeur::nombre(ca), &gr::multiplier(&Grandeur::nombre(cb), &ln_r).map_err(r_err)?, 1.0).map_err(r_err)?;
        let somme = gr::ajouter(&somme, &gr::multiplier(&Grandeur::nombre(cc), &l3).map_err(r_err)?, 1.0).map_err(r_err)?;
        Grandeur { unite: unite("K").puissance(-1), ..somme }
    } else {
        let beta = dans(&grandeur_opt(&o, &["beta", "b"], Grandeur::new(3950.0, unite("K")), "K", q)?, "K", q)?;
        let r0 = dans(&grandeur_opt(&o, &["r0", "r25"], Grandeur::new(10e3, unite("Ω")), "Ω", q)?, "Ω", q)?;
        let t0 = dans(&grandeur_opt(&o, &["t0", "t25"], Grandeur::new(25.0, unite("°C")), "°C", q)?, "K", q)?;
        let rapport = gr::diviser(&r, &r0).map_err(r_err)?;
        let ln = gr::fonction(&gr::sans_unite(&rapport).map_err(r_err)?, f64::ln, |x| 1.0 / x).map_err(r_err)?;
        gr::ajouter(&gr::diviser(&un, &t0).map_err(r_err)?, &gr::diviser(&ln, &beta).map_err(r_err)?, 1.0).map_err(r_err)?
    };
    let t = gr::diviser(&un, &inv_t).map_err(r_err)?;
    let t = dans(&t, "K", q)?;
    Ok(g_v(t.convertir(&unite("°C")).map_err(r_err)?))
}

const OPTIONS_DIVISEUR: Noms = &[&["alimentation", "e", "tension_alimentation"], &["r_fixe", "resistance_fixe", "r"], &["capteur", "position"]];

/// Résistance d'un capteur résistif dans un pont diviseur, d'après la
/// tension mesurée au point milieu. Capteur « en bas » (entre le point
/// milieu et la masse) : R = R_fixe·U/(E − U) ; « en haut » : R = R_fixe·(E − U)/U.
fn resistance_diviseur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let q = "resistance_diviseur";
    let u = dans(&grandeur_arg(a, 0, q, "tension")?, "V", q)?;
    let o = opts(a, 1, q, OPTIONS_DIVISEUR)?;
    let e = dans(&grandeur_opt(&o, &["alimentation", "e", "tension_alimentation"], Grandeur::new(5.0, unite("V")), "V", q)?, "V", q)?;
    let rf = dans(&grandeur_opt(&o, &["r_fixe", "resistance_fixe", "r"], Grandeur::new(10e3, unite("Ω")), "Ω", q)?, "Ω", q)?;
    let bas = match opt(&o, &["capteur", "position"]).and_then(texte).map(|s| normaliser(&s)) {
        None => true,
        Some(s) if s == "bas" => true,
        Some(s) if s == "haut" => false,
        Some(s) => return Err(err(format!("{q} : « capteur » vaut \"bas\" ou \"haut\", pas « {s} »"))),
    };
    if !(u.v > 0.0 && u.v < e.v) {
        return Err(err(format!("{q} : la tension mesurée doit être entre 0 V et l'alimentation ({})", e.afficher())));
    }
    let reste = gr::ajouter(&e, &u, -1.0).map_err(r_err)?;
    let k = if bas { gr::diviser(&u, &reste) } else { gr::diviser(&reste, &u) }.map_err(r_err)?;
    let r = gr::multiplier(&rf, &gr::sans_unite(&k).map_err(r_err)?).map_err(r_err)?;
    Ok(g_v(dans(&r, "Ω", q)?))
}

/// Capteur de température à sortie linéaire : T = (U − U₀) / s.
fn lineaire(a: &[Value], q: &str, u0: f64) -> FariResult<Value> {
    let u = dans(&grandeur_arg(a, 0, q, "tension")?, "V", q)?;
    opts(a, 1, q, &[])?;
    let ecart = gr::ajouter(&u, &Grandeur::new(u0, unite("V")), -1.0).map_err(r_err)?;
    let t = gr::diviser(&ecart, &Grandeur::new(0.010, unite("V").produit(&unite("K"), -1).0)).map_err(r_err)?;
    let t = dans(&t, "K", q)?;
    // Une différence de température : 0 V ↔ 0 °C (LM35) ou 0,5 V ↔ 0 °C (TMP36).
    Ok(g_v(Grandeur { unite: unite("°C"), ..t }))
}

fn temperature_lm35(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    lineaire(a, "temperature_lm35", 0.0)
}

fn temperature_tmp36(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    lineaire(a, "temperature_tmp36", 0.5)
}
