//! Fonctions Fari de l'astronomie : temps, lieux, coordonnées, astres,
//! positions, levers et couchers, saisons, Lune, éclipses, almanach, carte
//! du ciel, astrophysique.

use std::f64::consts::PI;
use std::sync::{Arc, Mutex};

use indexmap::IndexMap;

use super::coord::{self, norm180, norm360};
use super::donnees::{self, CONSTELLATIONS, ETOILES, MESSIER, VILLES};
use super::evenements::{self, Eclipse};
use super::systeme::{self, Corps, Elements, Lieu, PLANETES, UA_KM};
use super::temps::{self, Zone};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::{opt, options, verifier_options, Noms};
use crate::science::grandeur::{self, Grandeur};
use crate::science::unite::{self, Unite};
use crate::science::{constantes, en_grandeur, err, g_toujours, normaliser, normaliser_espaces, Api, Quand};
use crate::value::{FariDict, FariList, Value, Verrou as _};

use Quand::Toujours;

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Temps
    (&["jour_julien"], jour_julien, Toujours),
    (&["date_julienne", "date_du_jour_julien"], date_julienne, Toujours),
    (&["delta_t"], delta_t, Toujours),
    (&["temps_sideral", "temps_sidéral"], temps_sideral, Toujours),
    (&["equation_du_temps", "équation_du_temps"], equation_du_temps, Toujours),
    // Lieux
    (&["lieu"], lieu, Toujours),
    (&["villes"], villes, Toujours),
    // Coordonnées
    (&["hms"], hms, Toujours),
    (&["dms"], dms, Toujours),
    (&["angle"], angle, Toujours),
    (&["vers_horizontales"], vers_horizontales, Toujours),
    (&["depuis_horizontales"], depuis_horizontales, Toujours),
    (&["vers_ecliptiques", "vers_écliptiques"], vers_ecliptiques, Toujours),
    (&["depuis_ecliptiques", "depuis_écliptiques"], depuis_ecliptiques, Toujours),
    (&["vers_galactiques"], vers_galactiques, Toujours),
    (&["depuis_galactiques"], depuis_galactiques, Toujours),
    (&["precession", "précession"], precession, Toujours),
    (&["separation_angulaire", "séparation_angulaire", "ecart_angulaire", "écart_angulaire"], separation_angulaire, Toujours),
    (&["refraction_atmospherique", "réfraction_atmosphérique"], refraction_atmospherique, Toujours),
    (&["masse_air", "masse_d_air"], masse_air, Toujours),
    // Astres
    (&["astre"], astre, Toujours),
    (&["planete", "planète"], planete, Toujours),
    (&["planetes", "planètes"], planetes, Toujours),
    (&["etoile", "étoile"], etoile, Toujours),
    (&["etoiles", "étoiles"], etoiles, Toujours),
    (&["messier", "objet_messier"], messier, Toujours),
    (&["objets_messier", "catalogue_messier"], objets_messier, Toujours),
    (&["constellation"], constellation, Toujours),
    (&["constellations"], constellations, Toujours),
    // Positions et événements
    (&["position"], position, Toujours),
    (&["ephemerides", "éphémérides"], ephemerides, Toujours),
    (&["heure_lever"], heure_lever, Toujours),
    (&["heure_coucher"], heure_coucher, Toujours),
    (&["heure_passage", "culmination"], heure_passage, Toujours),
    (&["crepuscules", "crépuscules"], crepuscules, Toujours),
    (&["duree_du_jour", "durée_du_jour"], duree_du_jour, Toujours),
    (&["saisons"], saisons, Toujours),
    (&["phase_lune", "phase_de_la_lune"], phase_lune, Toujours),
    (&["phases_lune", "phases_de_la_lune"], phases_lune, Toujours),
    (&["prochaine_phase"], prochaine_phase, Toujours),
    (&["eclipses", "éclipses"], eclipses, Toujours),
    (&["prochaine_eclipse", "prochaine_éclipse"], prochaine_eclipse, Toujours),
    (&["eclipse_locale", "éclipse_locale"], eclipse_locale, Toujours),
    (&["almanach"], almanach, Toujours),
    (&["carte_du_ciel"], carte_du_ciel, Toujours),
    // Astrophysique
    (&["magnitude_absolue"], magnitude_absolue, Toujours),
    (&["magnitude_apparente"], magnitude_apparente, Toujours),
    (&["distance_module", "distance_magnitudes"], distance_module, Toujours),
    (&["distance_parallaxe"], distance_parallaxe, Toujours),
    (&["somme_magnitudes"], somme_magnitudes, Toujours),
    (&["rapport_flux", "rapport_eclats", "rapport_éclats"], rapport_flux, Toujours),
    (&["luminosite_etoile", "luminosité_étoile"], luminosite_etoile, Toujours),
    (&["rayon_etoile", "rayon_étoile"], rayon_etoile, Toujours),
    (&["duree_vie_etoile", "durée_vie_étoile"], duree_vie_etoile, Toujours),
    (&["zone_habitable"], zone_habitable, Toujours),
    (&["temperature_equilibre", "température_équilibre"], temperature_equilibre, Toujours),
    (&["rayon_schwarzschild"], rayon_schwarzschild, Toujours),
    (&["limite_roche"], limite_roche, Toujours),
    (&["sphere_hill", "sphère_hill"], sphere_hill, Toujours),
    (&["demi_grand_axe"], demi_grand_axe, Toujours),
    (&["transfert_hohmann"], transfert_hohmann, Toujours),
    (&["equation_fusee", "équation_fusée", "tsiolkovski"], equation_fusee, Toujours),
    (&["decalage_spectral", "décalage_spectral", "redshift"], decalage_spectral, Toujours),
    (&["vitesse_radiale"], vitesse_radiale, Toujours),
    (&["loi_hubble"], loi_hubble, Toujours),
    (&["distance_hubble"], distance_hubble, Toujours),
    (&["cosmologie"], cosmologie, Toujours),
    (&["age_univers", "âge_univers"], age_univers, Toujours),
];

// ─── Aides ───────────────────────────────────────────────────────────────

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(Arc::new(Mutex::new(v))))
}

fn dict(paires: Vec<(&str, Value)>) -> Value {
    Value::Dict(FariDict(Arc::new(Mutex::new(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))))
}

fn texte(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

fn r<T>(x: Result<T, String>) -> FariResult<T> {
    x.map_err(err)
}

fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

fn gr(v: f64, unite: &str) -> Grandeur {
    Grandeur::new(v, u(unite))
}

fn arrondi(x: f64, decimales: i32) -> f64 {
    let k = 10f64.powi(decimales);
    (x * k).round() / k
}

fn arrondi_sig(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let e = x.abs().log10().floor() as i32;
    let k = 10f64.powi(n - 1 - e);
    (x * k).round() / k
}

/// Angle en degrés, arrondi (5 décimales : 0,04″).
fn deg_v(x: f64) -> Value {
    g_toujours(gr(arrondi(x, 5), "°"))
}

fn deg_v_n(x: f64, d: i32) -> Value {
    g_toujours(gr(arrondi(x, d), "°"))
}

/// Résultat d'astrophysique : six chiffres significatifs.
fn val(g: Grandeur) -> Value {
    g_toujours(Grandeur { v: arrondi_sig(g.v, 6), ..g })
}

fn nombre(x: f64, d: i32) -> Value {
    Value::Float(arrondi(x, d))
}

fn opts(a: &[Value], i: usize, quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    let o = options(a, i);
    verifier_options(&o, quoi, &[admises])?;
    Ok(o)
}

/// Le dictionnaire d'options s'il est en dernier (et n'est pas un lieu ni
/// une orbite).
fn opts_fin(a: &[Value], quoi: &str, admises: Noms) -> FariResult<(Vec<Value>, IndexMap<String, Value>)> {
    if let Some(Value::Dict(d)) = a.last() {
        let cles: Vec<String> = d.0.verrou().keys().cloned().collect();
        let est_donnee = cles.iter().any(|k| {
            matches!(normaliser(k).as_str(), "latitude" | "longitude" | "q" | "a" | "e" | "ascension_droite" | "declinaison" | "lat" | "lon" | "annee" | "jour" | "azimut" | "hauteur")
        });
        if !est_donnee {
            let o = opts(a, a.len() - 1, quoi, admises)?;
            return Ok((a[..a.len() - 1].to_vec(), o));
        }
    }
    Ok((a.to_vec(), IndexMap::new()))
}

fn nommer(i: usize) -> &'static str {
    ["premier", "deuxième", "troisième", "quatrième", "cinquième"].get(i).copied().unwrap_or("dernier")
}

/// Grandeur d'une valeur, avec message.
fn g_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(v) => en_grandeur(v).ok_or_else(|| err(format!("{quoi} : le {} argument doit être un nombre ou une grandeur, pas {}", nommer(i), v.type_name()))),
        None => Err(err(format!("{quoi} : {} argument manquant", nommer(i)))),
    }
}

/// Grandeur de la dimension de `unite_si` ; un nombre seul est pris dans
/// l'unité `defaut`.
fn dim_arg(a: &[Value], i: usize, quoi: &str, defaut: &str, nature: &str) -> FariResult<Grandeur> {
    let g = g_arg(a, i, quoi)?;
    grandeur_de(&g, defaut, nature, quoi)
}

fn grandeur_de(g: &Grandeur, defaut: &str, nature: &str, quoi: &str) -> FariResult<Grandeur> {
    let cible = u(defaut);
    if g.unite.est_vide() && g.dim().est_nulle() && !cible.dim().est_nulle() {
        return Ok(Grandeur { unite: cible, ..g.clone() });
    }
    if g.dim() != cible.dim() {
        return Err(err(format!("{quoi} : il faut {nature}, pas {}", g.afficher())));
    }
    Ok(g.clone())
}

fn si(g: &Grandeur, unite_cible: &str) -> FariResult<f64> {
    r(g.convertir(&u(unite_cible))).map(|g| g.v)
}

fn constante(nom: &str) -> Grandeur {
    constantes::trouver(nom).map(constantes::valeur).unwrap_or_else(|| Grandeur::nombre(f64::NAN))
}

/// Angle en degrés : grandeur d'angle, nombre (en degrés), texte
/// (« 6h45m08.9s », « −16°42′58″ ») ; `π/4` exact reste en radians.
fn angle_de(v: &Value, quoi: &str, heures: bool) -> FariResult<f64> {
    match v {
        Value::Str(s) => coord::lire_angle(s, heures).ok_or_else(|| err(format!("{quoi} : angle « {s} » illisible (exemples : \"6h45m08.9s\", \"-16°42′58″\", 101.287)"))),
        Value::Sym(_) => v.to_number().map(f64::to_degrees).ok_or_else(|| err(format!("{quoi} : angle attendu"))),
        _ => {
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : angle attendu, pas {}", v.type_name())))?;
            if g.unite.est_vide() {
                return Ok(g.v);
            }
            if !g.dim().est_nulle() {
                return Err(err(format!("{quoi} : angle attendu, pas {}", g.afficher())));
            }
            si(&g, "°")
        }
    }
}

fn angle_arg(a: &[Value], i: usize, quoi: &str, heures: bool) -> FariResult<f64> {
    match a.get(i) {
        Some(v) => angle_de(v, quoi, heures),
        None => Err(err(format!("{quoi} : {} argument manquant (un angle)", nommer(i)))),
    }
}

// ─── Lieux, zones, dates ─────────────────────────────────────────────────

fn est_nombre(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_))
}

fn lieu_de_ville(v: &donnees::Ville) -> Lieu {
    Lieu {
        nom: v.nom.to_string(),
        lat: v.latitude,
        lon: v.longitude,
        altitude: v.altitude as f64,
        zone: Zone::Nommee(temps::fuseau_nomme(v.fuseau).expect("fuseau connu")),
    }
}

fn lieu_de(v: &Value, quoi: &str) -> FariResult<Lieu> {
    match v {
        Value::Str(s) => temps::ville(s).map(lieu_de_ville).ok_or_else(|| {
            err(format!("{quoi} : ville « {s} » inconnue (villes() en donne la liste ; sinon lieu(latitude, longitude))"))
        }),
        Value::Dict(d) => {
            let m = d.0.verrou().clone();
            let cle = |noms: &[&str]| m.iter().find(|(k, _)| noms.contains(&normaliser(k).as_str())).map(|(_, v)| v.clone());
            let lat = cle(&["latitude", "lat"]).ok_or_else(|| err(format!("{quoi} : « latitude » manquante dans le lieu")))?;
            let lon = cle(&["longitude", "lon"]).ok_or_else(|| err(format!("{quoi} : « longitude » manquante dans le lieu")))?;
            let lat = angle_de(&lat, quoi, false)?;
            let lon = angle_de(&lon, quoi, false)?;
            verifier_lat_lon(lat, lon, quoi)?;
            let altitude = match cle(&["altitude"]) {
                Some(x) => si(&grandeur_de(&en_grandeur(&x).ok_or_else(|| err(format!("{quoi} : altitude attendue")))?, "m", "une longueur", quoi)?, "m")?,
                None => 0.0,
            };
            let zone = match cle(&["fuseau"]) {
                Some(z) => r(temps::zone(&z.to_display()))?,
                None => Zone::Utc,
            };
            let nom = cle(&["nom"]).map(|x| x.to_display()).unwrap_or_default();
            Ok(Lieu { nom, lat, lon, altitude, zone })
        }
        Value::List(l) => {
            let v = l.0.verrou().clone();
            if v.len() < 2 {
                return Err(err(format!("{quoi} : lieu [latitude, longitude] attendu")));
            }
            let lat = angle_de(&v[0], quoi, false)?;
            let lon = angle_de(&v[1], quoi, false)?;
            verifier_lat_lon(lat, lon, quoi)?;
            Ok(Lieu { nom: String::new(), lat, lon, altitude: 0.0, zone: Zone::Utc })
        }
        _ => Err(err(format!("{quoi} : lieu attendu (\"Paris\", lieu(48.85, 2.35) ou [latitude, longitude]), pas {}", v.type_name()))),
    }
}

fn verifier_lat_lon(lat: f64, lon: f64, quoi: &str) -> FariResult<()> {
    if !(-90.0..=90.0).contains(&lat) {
        return Err(err(format!("{quoi} : latitude {lat}° hors de −90°…90°")));
    }
    if !(-360.0..=360.0).contains(&lon) {
        return Err(err(format!("{quoi} : longitude {lon}° hors de −180°…180°")));
    }
    Ok(())
}

fn lieu_en_valeur(l: &Lieu) -> Value {
    let mut p = vec![];
    if !l.nom.is_empty() {
        p.push(("nom", texte(l.nom.clone())));
    }
    p.push(("latitude", deg_v(l.lat)));
    p.push(("longitude", deg_v(l.lon)));
    p.push(("altitude", g_toujours(gr(l.altitude, "m"))));
    p.push(("fuseau", texte(match l.zone {
        Zone::Nommee(f) => f.nom.to_string(),
        z => z.nom(temps::maintenant()),
    })));
    dict(p)
}

/// Zone de l'affichage : option « fuseau », sinon celle du lieu, sinon UTC.
fn zone_de(o: &IndexMap<String, Value>, lieu: Option<&Lieu>) -> FariResult<Zone> {
    match opt(o, &["fuseau"]) {
        Some(z) => r(temps::zone(&z.to_display())),
        None => Ok(lieu.map_or(Zone::Utc, |l| l.zone)),
    }
}

/// Instant (UT) : texte, jour julien, dictionnaire de maintenant(), ou
/// rien (maintenant). Renvoie aussi si une heure était donnée.
fn date_de(v: Option<&Value>, zone: &Zone, quoi: &str) -> FariResult<(f64, bool)> {
    match v {
        None | Some(Value::Null) => Ok((temps::maintenant(), true)),
        Some(Value::Str(s)) => {
            let n = normaliser_espaces(s);
            if n == "maintenant" {
                return Ok((temps::maintenant(), true));
            }
            if n == "aujourd hui" || n == "aujourdhui" {
                return Ok((temps::minuit_local(temps::maintenant(), zone), false));
            }
            r(temps::lire_date(s, zone)).map_err(|e| err(format!("{quoi} : {}", e.message)))
        }
        Some(Value::Dict(d)) => {
            let m = d.0.verrou().clone();
            let n = |k: &str| m.get(k).and_then(Value::to_number);
            match (n("annee"), n("mois"), n("jour")) {
                (Some(a), Some(mo), Some(j)) => {
                    let h = n("heure").unwrap_or(0.0) + n("minute").unwrap_or(0.0) / 60.0 + n("seconde").unwrap_or(0.0) / 3600.0;
                    let local = temps::jour_julien(a as i64, mo as u32, j + h / 24.0);
                    // maintenant() donne l'heure de l'ordinateur ; un
                    // dictionnaire écrit à la main suit le fuseau demandé.
                    let z = if m.contains_key("texte") { Zone::Locale } else { *zone };
                    Ok((z.vers_ut(local), true))
                }
                _ => Err(err(format!("{quoi} : date attendue (texte \"2026-08-12 21:30\", jour julien ou maintenant())"))),
            }
        }
        Some(v) => match v.to_number() {
            Some(jd) if est_nombre(v) => Ok((jd, true)),
            _ => Err(err(format!("{quoi} : date attendue (\"2026-08-12 21:30\"), pas {}", v.type_name()))),
        },
    }
}

fn date_v(jd: f64, zone: &Zone) -> Value {
    texte(temps::ecrire_date(jd, zone, false))
}

fn date_v_min(jd: f64, zone: &Zone) -> Value {
    texte(temps::ecrire_date(jd, zone, true))
}

fn opt_date(jd: Option<f64>, zone: &Zone) -> Value {
    jd.map_or(Value::Null, |t| date_v_min(t, zone))
}

fn annee_ou_periode(a: &[Value], zone: &Zone, quoi: &str) -> FariResult<(f64, f64)> {
    match (a.first(), a.get(1)) {
        (Some(v), None) if matches!(v, Value::Int(_)) || matches!(v, Value::Float(x) if x.fract() == 0.0) => {
            let y = v.to_number().unwrap_or(2000.0) as i64;
            Ok((zone.vers_ut(temps::jour_julien(y, 1, 1.0)), zone.vers_ut(temps::jour_julien(y + 1, 1, 1.0))))
        }
        (Some(d), Some(f)) => {
            let (t0, _) = date_de(Some(d), zone, quoi)?;
            let (t1, h) = date_de(Some(f), zone, quoi)?;
            let t1 = if h { t1 } else { t1 + 1.0 };
            if t1 <= t0 {
                return Err(err(format!("{quoi} : la fin doit suivre le début")));
            }
            Ok((t0, t1))
        }
        (Some(d), None) => {
            let (t0, _) = date_de(Some(d), zone, quoi)?;
            Ok((t0, t0 + 365.25))
        }
        _ => Err(err(format!("{quoi} : année (2026) ou période (début, fin) attendue"))),
    }
}

// ─── Astres ──────────────────────────────────────────────────────────────

const LETTRES: [(&str, &str); 24] = [
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("zeta", "ζ"), ("eta", "η"),
    ("theta", "θ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"),
    ("omicron", "ο"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "φ"),
    ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"),
];

fn planete_de(n: &str) -> Option<usize> {
    match n {
        "mercure" | "mercury" => Some(0),
        "venus" => Some(1),
        "terre" | "earth" => Some(2),
        "mars" => Some(3),
        "jupiter" => Some(4),
        "saturne" | "saturn" => Some(5),
        "uranus" => Some(6),
        "neptune" => Some(7),
        "pluton" | "pluto" => Some(8),
        _ => None,
    }
}

fn constellation_de(n: &str) -> Option<usize> {
    let ne = normaliser_espaces(n);
    CONSTELLATIONS.iter().position(|c| {
        c.abr.to_lowercase() == ne || normaliser_espaces(c.nom) == ne || normaliser_espaces(c.latin) == ne || normaliser_espaces(c.genitif) == ne
            || normaliser_espaces(&format!("{} {}", articles(c.nom), c.nom)) == ne
    })
}

fn articles(nom: &str) -> &'static str {
    let premier = nom.chars().next().unwrap_or('a');
    if "AEÉIOUY".contains(premier) { "l'" } else { "la" }
}

/// Étoile par nom propre (français ou de l'UAI), désignation (« α Ori »,
/// « alpha Orionis », « 61 Cyg ») ou numéro HR.
pub fn trouver_etoile(t: &str) -> Option<&'static donnees::Etoile> {
    let n = normaliser_espaces(t);
    if n.is_empty() {
        return None;
    }
    if let Some(e) = ETOILES.iter().find(|e| normaliser_espaces(e.nom) == n || e.alias.split('|').any(|a| normaliser_espaces(a) == n)) {
        return Some(e);
    }
    if let Some(hr) = n.strip_prefix("hr ").and_then(|x| x.trim().parse::<u16>().ok()) {
        return ETOILES.iter().find(|e| e.hr == hr);
    }
    // Désignation : lettre grecque (symbole ou nom) ou numéro, puis constellation.
    let mots: Vec<&str> = t.split_whitespace().collect();
    if mots.len() >= 2 {
        let tete = mots[0];
        let reste = mots[1..].join(" ");
        let c = constellation_de(&reste)?;
        let abr = CONSTELLATIONS[c].abr;
        let tete_n = normaliser_espaces(tete);
        let (lettre, exposant) = {
            let chiffres: String = tete_n.chars().filter(|c| c.is_ascii_digit()).collect();
            let lettres: String = tete_n.chars().filter(|c| !c.is_ascii_digit()).collect();
            (lettres, chiffres)
        };
        let grec = LETTRES.iter().find(|(nom, sym)| *nom == lettre || *sym == lettre).map(|(_, s)| *s);
        let candidats: Vec<&donnees::Etoile> = ETOILES.iter().filter(|e| e.constellation as usize == c).collect();
        if let Some(g) = grec {
            let exp: String = exposant.chars().map(|d| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(d.to_digit(10).unwrap_or(0) as usize).unwrap_or('⁰')).collect();
            let voulu = format!("{g}{exp} {abr}");
            return candidats.iter().find(|e| e.designation == voulu)
                .or_else(|| candidats.iter().filter(|e| e.designation.starts_with(g)).min_by(|a, b| a.mag.total_cmp(&b.mag)))
                .copied();
        }
        if let Ok(num) = tete_n.parse::<u32>() {
            let voulu = format!("{num} {abr}");
            return candidats.iter().find(|e| e.designation == voulu).copied();
        }
    }
    None
}

fn trouver_messier(t: &str) -> Option<&'static donnees::Messier> {
    let n = normaliser_espaces(t).replace(' ', "");
    let num = n.strip_prefix("messier").or_else(|| n.strip_prefix('m')).and_then(|x| x.parse::<u8>().ok());
    if let Some(k) = num {
        return MESSIER.iter().find(|m| m.numero == k);
    }
    let ne = normaliser_espaces(t);
    MESSIER.iter().find(|m| !m.nom.is_empty() && (normaliser_espaces(m.nom) == ne || normaliser_espaces(m.nom).ends_with(&ne) && ne.len() > 5))
        .or_else(|| MESSIER.iter().find(|m| !m.ngc.is_empty() && normaliser_espaces(m.ngc).replace(' ', "") == n))
}

fn elements_de(m: &IndexMap<String, Value>, quoi: &str) -> FariResult<Elements> {
    let cle = |noms: &[&str]| m.iter().find(|(k, _)| noms.contains(&normaliser(k).as_str())).map(|(_, v)| v.clone());
    let num = |noms: &[&str]| -> FariResult<Option<f64>> {
        match cle(noms) {
            Some(v) => {
                let g = en_grandeur(&v).ok_or_else(|| err(format!("{quoi} : nombre attendu pour « {} »", noms[0])))?;
                if g.unite.est_vide() {
                    Ok(Some(g.v))
                } else if g.dim() == u("ua").dim() {
                    si(&g, "ua").map(Some)
                } else {
                    si(&g, "°").map(Some)
                }
            }
            None => Ok(None),
        }
    };
    let e = num(&["e", "excentricite"])?.ok_or_else(|| err(format!("{quoi} : excentricité « e » manquante")))?;
    let q = match (num(&["q", "perihelie_distance", "distance_perihelie"])?, num(&["a", "demi_grand_axe"])?) {
        (Some(q), _) => q,
        (None, Some(a)) => a * (1.0 - e),
        _ => return Err(err(format!("{quoi} : « q » (distance au périhélie) ou « a » (demi-grand axe) manquant"))),
    };
    let i = num(&["i", "inclinaison"])?.ok_or_else(|| err(format!("{quoi} : inclinaison « i » manquante")))?;
    let noeud = num(&["noeud", "nœud", "omega_majuscule", "Ω"])?.ok_or_else(|| err(format!("{quoi} : longitude du nœud « noeud » manquante")))?;
    let perihelie = num(&["perihelie", "argument_perihelie", "ω", "omega"])?.ok_or_else(|| err(format!("{quoi} : argument du périhélie « perihelie » manquant")))?;
    let t_peri = match cle(&["t", "passage", "passage_perihelie"]) {
        Some(v) => temps::jde(date_de(Some(&v), &Zone::Utc, quoi)?.0),
        None => {
            let mm = num(&["m", "anomalie_moyenne"])?.ok_or_else(|| err(format!("{quoi} : « T » (passage au périhélie) ou « M » et « epoque » manquants")))?;
            let ep = cle(&["epoque", "époque"]).ok_or_else(|| err(format!("{quoi} : « epoque » de l'anomalie moyenne manquante")))?;
            let ep = temps::jde(date_de(Some(&ep), &Zone::Utc, quoi)?.0);
            if e >= 1.0 {
                return Err(err(format!("{quoi} : anomalie moyenne pour une orbite elliptique seulement")));
            }
            let a = q / (1.0 - e);
            let n = 0.985_607_668_6 / a.powf(1.5);
            ep - mm / n
        }
    };
    let nom = cle(&["nom"]).map(|v| v.to_display()).unwrap_or_else(|| "orbite".into());
    Ok(Elements { nom, q, e, i, noeud, perihelie, t_peri, h: num(&["h"])?, g: num(&["g"])?.unwrap_or(0.15), m1: num(&["m1"])?, k1: num(&["k1"])?.unwrap_or(10.0) })
}

fn corps_de(v: &Value, quoi: &str) -> FariResult<Corps> {
    match v {
        Value::Str(s) => {
            let n = normaliser_espaces(s);
            match n.as_str() {
                "soleil" | "sun" => return Ok(Corps::Soleil),
                "lune" | "moon" => return Ok(Corps::Lune),
                _ => {}
            }
            if let Some(p) = planete_de(&n) {
                if p == 2 {
                    return Err(err(format!("{quoi} : la Terre est le lieu d'observation")));
                }
                return Ok(Corps::Planete(p));
            }
            if let Some(m) = trouver_messier(s) {
                return Ok(Corps::Messier(m));
            }
            if let Some(e) = trouver_etoile(s) {
                return Ok(Corps::Etoile(e));
            }
            Err(err(format!("{quoi} : astre « {s} » inconnu (Soleil, Lune, planètes, Pluton, étoiles par nom ou désignation comme \"α Ori\", objets de Messier \"M31\")")))
        }
        Value::Dict(d) => {
            let m = d.0.verrou().clone();
            let a = m.iter().find(|(k, _)| matches!(normaliser(k).as_str(), "ascension_droite" | "ad")).map(|(_, v)| v.clone());
            let dd = m.iter().find(|(k, _)| matches!(normaliser(k).as_str(), "declinaison" | "dec")).map(|(_, v)| v.clone());
            if let (Some(a), Some(dd)) = (a, dd) {
                let nom = m.get("nom").map(|v| v.to_display()).unwrap_or_else(|| "objet".into());
                return Ok(Corps::Fixe { nom, ra: angle_de(&a, quoi, true)?, dec: angle_de(&dd, quoi, false)? });
            }
            Ok(Corps::Orbite(Box::new(elements_de(&m, quoi)?)))
        }
        _ => Err(err(format!("{quoi} : astre attendu (\"Mars\", \"Sirius\", \"M31\", orbite {{\"a\": …}}), pas {}", v.type_name()))),
    }
}

fn corps_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Corps> {
    match a.get(i) {
        Some(v) => corps_de(v, quoi),
        None => Err(err(format!("{quoi} : astre manquant"))),
    }
}

fn lieu_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Lieu> {
    match a.get(i) {
        Some(v) => lieu_de(v, quoi),
        None => Err(err(format!("{quoi} : lieu manquant (\"Paris\", lieu(48.85, 2.35)…)"))),
    }
}

// ─── Temps ───────────────────────────────────────────────────────────────

fn jour_julien(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "jour_julien", &[&["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let (jd, _) = date_de(a.first(), &z, "jour_julien")?;
    Ok(nombre(jd, 6))
}

fn date_julienne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "date_julienne", &[&["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let jd = a.first().and_then(Value::to_number).ok_or_else(|| err("date_julienne : jour julien attendu"))?;
    Ok(date_v(jd, &z))
}

fn delta_t(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (jd, _) = date_de(a.first(), &Zone::Utc, "delta_t")?;
    Ok(g_toujours(gr(arrondi(temps::delta_t(jd), 2), "s")))
}

fn temps_sideral(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "temps_sideral", &[&["fuseau"], &["moyen"]])?;
    let lieu = a.get(1).map(|v| lieu_de(v, "temps_sideral")).transpose()?;
    let z = zone_de(&o, lieu.as_ref())?;
    let (jd, _) = date_de(a.first(), &z, "temps_sideral")?;
    let moyen = opt(&o, &["moyen"]).is_some_and(Value::is_truthy);
    let g = if moyen { temps::sideral_moyen(jd) } else { temps::sideral_apparent(jd) };
    Ok(deg_v(norm360(g + lieu.map_or(0.0, |l| l.lon))))
}

fn equation_du_temps(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (jd, _) = date_de(a.first(), &Zone::Utc, "equation_du_temps")?;
    Ok(g_toujours(gr(arrondi(evenements::equation_du_temps(temps::jde(jd)), 2), "min")))
}

// ─── Lieux ───────────────────────────────────────────────────────────────

fn lieu(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "lieu", &[&["altitude"], &["fuseau"], &["nom"]])?;
    let mut l = match a.len() {
        1 => lieu_de(&a[0], "lieu")?,
        2 => {
            let lat = angle_de(&a[0], "lieu", false)?;
            let lon = angle_de(&a[1], "lieu", false)?;
            verifier_lat_lon(lat, lon, "lieu")?;
            Lieu { nom: String::new(), lat, lon, altitude: 0.0, zone: Zone::Utc }
        }
        _ => return Err(err("lieu : ville (\"Paris\") ou latitude et longitude attendues")),
    };
    if let Some(h) = opt(&o, &["altitude"]) {
        let g = en_grandeur(h).ok_or_else(|| err("lieu : altitude attendue"))?;
        l.altitude = si(&grandeur_de(&g, "m", "une longueur", "lieu")?, "m")?;
    }
    if let Some(z) = opt(&o, &["fuseau"]) {
        l.zone = r(temps::zone(&z.to_display()))?;
    }
    if let Some(n) = opt(&o, &["nom"]) {
        l.nom = n.to_display();
    }
    Ok(lieu_en_valeur(&l))
}

fn villes(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(VILLES.iter().map(|v| texte(v.nom)).collect()))
}

// ─── Coordonnées ─────────────────────────────────────────────────────────

fn decimales(o: &IndexMap<String, Value>, defaut: usize) -> usize {
    opt(o, &["decimales", "décimales"]).and_then(Value::to_number).map_or(defaut, |x| x.clamp(0.0, 6.0) as usize)
}

fn hms(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "hms", &[&["decimales", "décimales"]])?;
    let x = angle_arg(a, 0, "hms", true)?;
    Ok(texte(coord::hms(x, decimales(&o, 1))))
}

fn dms(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "dms", &[&["decimales", "décimales"], &["signe"]])?;
    let x = angle_arg(a, 0, "dms", false)?;
    let signe = opt(&o, &["signe"]).is_none_or(Value::is_truthy);
    Ok(texte(coord::dms(x, decimales(&o, 0), signe)))
}

fn angle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(deg_v_n(angle_arg(a, 0, "angle", false)?, 7))
}

/// (AD, déc.) : deux angles, ou un dictionnaire, ou un astre.
fn equatoriales_args(a: &[Value], quoi: &str) -> FariResult<((f64, f64), usize)> {
    match a.first() {
        Some(Value::Dict(d)) => {
            let m = d.0.verrou().clone();
            let ra = m.get("ascension_droite").ok_or_else(|| err(format!("{quoi} : « ascension_droite » manquante")))?;
            let de = m.get("declinaison").ok_or_else(|| err(format!("{quoi} : « declinaison » manquante")))?;
            Ok(((angle_de(ra, quoi, true)?, angle_de(de, quoi, false)?), 1))
        }
        _ => Ok(((angle_arg(a, 0, quoi, true)?, angle_arg(a, 1, quoi, false)?), 2)),
    }
}

fn vers_horizontales(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "vers_horizontales", &[&["fuseau"], &["refraction", "réfraction"]])?;
    let ((ra, dec), n) = equatoriales_args(&a, "vers_horizontales")?;
    let lieu = lieu_arg(&a, n + 1, "vers_horizontales")?;
    let z = zone_de(&o, Some(&lieu))?;
    let (jd, _) = date_de(a.get(n), &z, "vers_horizontales")?;
    let tsl = temps::sideral_apparent(jd) + lieu.lon;
    let (az, h) = coord::eq_vers_hor(norm180(tsl - ra), dec, lieu.lat);
    let refr = opt(&o, &["refraction", "réfraction"]).is_some_and(Value::is_truthy);
    let h = if refr { h + coord::refraction_vraie(h, 1010.0, 10.0) } else { h };
    Ok(dict(vec![("azimut", deg_v(az)), ("hauteur", deg_v(h))]))
}

fn depuis_horizontales(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "depuis_horizontales", &[&["fuseau"]])?;
    let (az, h, n) = match a.first() {
        Some(Value::Dict(d)) => {
            let m = d.0.verrou().clone();
            let az = m.get("azimut").ok_or_else(|| err("depuis_horizontales : « azimut » manquant"))?;
            let h = m.get("hauteur").ok_or_else(|| err("depuis_horizontales : « hauteur » manquante"))?;
            (angle_de(az, "depuis_horizontales", false)?, angle_de(h, "depuis_horizontales", false)?, 1)
        }
        _ => (angle_arg(&a, 0, "depuis_horizontales", false)?, angle_arg(&a, 1, "depuis_horizontales", false)?, 2),
    };
    let lieu = lieu_arg(&a, n + 1, "depuis_horizontales")?;
    let z = zone_de(&o, Some(&lieu))?;
    let (jd, _) = date_de(a.get(n), &z, "depuis_horizontales")?;
    let (ha, dec) = coord::hor_vers_eq(az, h, lieu.lat);
    let ra = norm360(temps::sideral_apparent(jd) + lieu.lon - ha);
    Ok(dict(vec![("ascension_droite", deg_v(ra)), ("declinaison", deg_v(dec))]))
}

/// Obliquité : de la date donnée en option, sinon J2000.
fn obliquite_opt(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<f64> {
    match opt(o, &["date"]) {
        Some(d) => Ok(coord::obliquite_moyenne(temps::jde(date_de(Some(d), &Zone::Utc, quoi)?.0))),
        None => Ok(coord::obliquite_moyenne(temps::J2000)),
    }
}

fn vers_ecliptiques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "vers_ecliptiques", &[&["date"]])?;
    let ((ra, dec), _) = equatoriales_args(&a, "vers_ecliptiques")?;
    let (l, b) = coord::eq_vers_ecl(ra, dec, obliquite_opt(&o, "vers_ecliptiques")?);
    Ok(dict(vec![("longitude", deg_v(l)), ("latitude", deg_v(b))]))
}

fn depuis_ecliptiques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "depuis_ecliptiques", &[&["date"]])?;
    let l = angle_arg(&a, 0, "depuis_ecliptiques", false)?;
    let b = angle_arg(&a, 1, "depuis_ecliptiques", false)?;
    let (ra, dec) = coord::ecl_vers_eq(l, b, obliquite_opt(&o, "depuis_ecliptiques")?);
    Ok(dict(vec![("ascension_droite", deg_v(ra)), ("declinaison", deg_v(dec))]))
}

fn vers_galactiques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let ((ra, dec), _) = equatoriales_args(a, "vers_galactiques")?;
    let (l, b) = coord::eq_vers_gal(ra, dec);
    Ok(dict(vec![("longitude", deg_v(l)), ("latitude", deg_v(b))]))
}

fn depuis_galactiques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = angle_arg(a, 0, "depuis_galactiques", false)?;
    let b = angle_arg(a, 1, "depuis_galactiques", false)?;
    let (ra, dec) = coord::gal_vers_eq(l, b);
    Ok(dict(vec![("ascension_droite", deg_v(ra)), ("declinaison", deg_v(dec))]))
}

/// Époque : « J2000 », année (2050), date.
fn epoque(v: &Value, quoi: &str) -> FariResult<f64> {
    if let Value::Str(s) = v {
        let t = s.trim();
        if let Some(y) = t.strip_prefix('J').or_else(|| t.strip_prefix('j')).and_then(|x| x.parse::<f64>().ok()) {
            return Ok(temps::J2000 + (y - 2000.0) * 365.25);
        }
        if let Some(y) = t.strip_prefix('B').and_then(|x| x.parse::<f64>().ok()) {
            return Ok(2_415_020.313_5 + (y - 1900.0) * 365.242_198_781);
        }
    }
    if let Some(y) = v.to_number().filter(|_| est_nombre(v)) {
        if y < 10_000.0 {
            return Ok(temps::J2000 + (y - 2000.0) * 365.25);
        }
        return Ok(y);
    }
    Ok(temps::jde(date_de(Some(v), &Zone::Utc, quoi)?.0))
}

fn precession(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let ((ra, dec), n) = equatoriales_args(a, "precession")?;
    let de = epoque(a.get(n).ok_or_else(|| err("precession : époque de départ manquante (\"J2000\")"))?, "precession")?;
    let vers = epoque(a.get(n + 1).ok_or_else(|| err("precession : époque d'arrivée manquante (2050, \"2050-01-01\")"))?, "precession")?;
    let (r2, d2) = coord::precesser(ra, dec, de, vers);
    Ok(dict(vec![("ascension_droite", deg_v(r2)), ("declinaison", deg_v(d2))]))
}

fn coords_ou_astre(v: &Value, jde: f64, quoi: &str) -> FariResult<(f64, f64)> {
    if let Value::Dict(d) = v {
        let m = d.0.verrou().clone();
        if let (Some(ra), Some(de)) = (m.get("ascension_droite"), m.get("declinaison")) {
            return Ok((angle_de(ra, quoi, true)?, angle_de(de, quoi, false)?));
        }
    }
    let c = corps_de(v, quoi)?;
    let e = systeme::position(&c, jde);
    Ok((e.ra, e.dec))
}

fn separation_angulaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "separation_angulaire", &[&["date"]])?;
    let jde = temps::jde(date_de(opt(&o, &["date"]), &Zone::Utc, "separation_angulaire")?.0);
    let ((r1, d1), (r2, d2)) = if a.len() >= 4 {
        (
            (angle_arg(&a, 0, "separation_angulaire", true)?, angle_arg(&a, 1, "separation_angulaire", false)?),
            (angle_arg(&a, 2, "separation_angulaire", true)?, angle_arg(&a, 3, "separation_angulaire", false)?),
        )
    } else if a.len() == 2 {
        (coords_ou_astre(&a[0], jde, "separation_angulaire")?, coords_ou_astre(&a[1], jde, "separation_angulaire")?)
    } else {
        return Err(err("separation_angulaire : deux astres, deux positions ou quatre angles attendus"));
    };
    Ok(deg_v(coord::separation(r1, d1, r2, d2)))
}

fn refraction_atmospherique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "refraction_atmospherique", &[&["pression"], &["temperature", "température"], &["apparente"]])?;
    let h = angle_arg(a, 0, "refraction_atmospherique", false)?;
    let p = match opt(&o, &["pression"]) {
        Some(v) => si(&grandeur_de(&en_grandeur(v).ok_or_else(|| err("refraction_atmospherique : pression attendue"))?, "hPa", "une pression", "refraction_atmospherique")?, "hPa")?,
        None => 1010.0,
    };
    let t = match opt(&o, &["temperature", "température"]) {
        Some(v) => {
            let g = en_grandeur(v).ok_or_else(|| err("refraction_atmospherique : température attendue"))?;
            if g.unite.est_vide() { g.v } else { si(&g, "°C")? }
        }
        None => 10.0,
    };
    let apparente = opt(&o, &["apparente"]).is_some_and(Value::is_truthy);
    let rr = if apparente { coord::refraction_apparente(h, p, t) } else { coord::refraction_vraie(h, p, t) };
    Ok(g_toujours(gr(arrondi(rr * 60.0, 2), "′")))
}

fn masse_air(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let h = angle_arg(a, 0, "masse_air", false)?;
    let m = coord::masse_air(h);
    Ok(if m.is_finite() { nombre(m, 3) } else { Value::Null })
}

// ─── Fiches ──────────────────────────────────────────────────────────────

fn fiche_planete(p: &systeme::Physique) -> Value {
    let mut v = vec![
        ("nom", texte(p.nom)),
        ("sorte", texte(p.sorte)),
        ("rayon", g_toujours(gr(p.rayon, "km"))),
        ("rayon_equatorial", g_toujours(gr(p.rayon_eq, "km"))),
        ("masse", val(gr(p.masse, "kg"))),
        ("masse_volumique", g_toujours(gr(p.densite, "g/cm³"))),
        ("gravite", g_toujours(gr(p.gravite, "m/s²"))),
        ("vitesse_liberation", g_toujours(gr(p.liberation, "km/s"))),
        ("rotation", g_toujours(gr(p.rotation, "j"))),
    ];
    if p.nom == "Lune" {
        v.push(("revolution", g_toujours(gr(27.321_661, "j"))));
    } else if p.revolution > 0.0 {
        v.push(("revolution", g_toujours(gr(p.revolution, "a"))));
    }
    if p.a > 0.0 {
        if p.nom == "Lune" {
            v.push(("distance_moyenne", g_toujours(gr(384_400.0, "km"))));
        } else {
            v.push(("demi_grand_axe", g_toujours(gr(p.a, "ua"))));
        }
        v.push(("excentricite", Value::Float(p.e)));
        v.push(("inclinaison", g_toujours(gr(p.i, "°"))));
    }
    if p.albedo > 0.0 {
        v.push(("albedo", Value::Float(p.albedo)));
    }
    if p.nom != "Soleil" {
        v.push(("satellites", Value::Int(p.satellites as i64)));
        v.push(("anneaux", Value::Bool(p.anneaux)));
    } else {
        v.push(("planetes", Value::Int(8)));
        v.push(("temperature_surface", g_toujours(gr(5772.0, "K"))));
        v.push(("luminosite", g_toujours(gr(3.828e26, "W"))));
    }
    dict(v)
}

fn fiche_etoile(e: &donnees::Etoile) -> Value {
    let c = &CONSTELLATIONS[e.constellation as usize];
    let mut v = vec![("nom", texte(if e.nom.is_empty() { e.designation } else { e.nom }))];
    if !e.designation.is_empty() {
        v.push(("designation", texte(e.designation)));
    }
    v.push(("hr", Value::Int(e.hr as i64)));
    v.push(("constellation", texte(c.nom)));
    v.push(("ascension_droite", deg_v(e.ad)));
    v.push(("declinaison", deg_v(e.dec)));
    v.push(("magnitude", nombre(e.mag as f64, 2)));
    if e.bv.is_finite() {
        v.push(("indice_couleur", nombre(e.bv as f64, 2)));
    }
    v.push(("type_spectral", texte(e.spectre)));
    if e.parallaxe.is_finite() && e.parallaxe > 0.0 {
        let pc = 1.0 / e.parallaxe as f64;
        v.push(("parallaxe", g_toujours(gr(arrondi(e.parallaxe as f64 * 1000.0, 0), "mas"))));
        v.push(("distance", g_toujours(gr(arrondi_sig(pc * 3.261_563_777, 3), "al"))));
        v.push(("magnitude_absolue", nombre(e.mag as f64 - 5.0 * (pc / 10.0).log10(), 2)));
    }
    v.push(("mouvement_propre", liste(vec![g_toujours(gr(arrondi(e.pm_ad as f64, 4), "″/a")), g_toujours(gr(arrondi(e.pm_dec as f64, 4), "″/a"))])));
    if e.vr.is_finite() {
        v.push(("vitesse_radiale", g_toujours(gr(e.vr as f64, "km/s"))));
    }
    dict(v)
}

fn fiche_messier(m: &donnees::Messier) -> Value {
    let mut v = vec![("nom", texte(format!("M{}", m.numero)))];
    if !m.nom.is_empty() {
        v.push(("nom_usuel", texte(m.nom)));
    }
    if !m.ngc.is_empty() {
        v.push(("ngc", texte(m.ngc)));
    }
    v.push(("sorte", texte(m.sorte)));
    v.push(("constellation", texte(CONSTELLATIONS[m.constellation as usize].nom)));
    v.push(("ascension_droite", deg_v(m.ad)));
    v.push(("declinaison", deg_v(m.dec)));
    if m.mag.is_finite() {
        v.push(("magnitude", nombre(m.mag as f64, 1)));
    }
    if m.taille.is_finite() {
        v.push(("taille", g_toujours(gr(m.taille as f64, "′"))));
    }
    dict(v)
}

fn fiche_constellation(i: usize) -> Value {
    let c = &CONSTELLATIONS[i];
    let mut brillantes: Vec<&donnees::Etoile> = ETOILES.iter().filter(|e| e.constellation as usize == i).collect();
    brillantes.sort_by(|a, b| a.mag.total_cmp(&b.mag));
    let noms: Vec<Value> = brillantes.iter().take(5).map(|e| texte(if e.nom.is_empty() { e.designation } else { e.nom })).collect();
    let messiers: Vec<Value> = MESSIER.iter().filter(|m| m.constellation as usize == i).map(|m| texte(format!("M{}", m.numero))).collect();
    dict(vec![
        ("nom", texte(c.nom)),
        ("latin", texte(c.latin)),
        ("genitif", texte(c.genitif)),
        ("abreviation", texte(c.abr)),
        ("etoiles_brillantes", liste(noms)),
        ("objets_messier", liste(messiers)),
    ])
}

fn astre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = a.first().ok_or_else(|| err("astre : nom manquant"))?;
    if let Value::Str(s) = v {
        let n = normaliser_espaces(s);
        if let Some(p) = planete_de(&n) {
            return Ok(fiche_planete(&PLANETES[p]));
        }
        if let Some(p) = systeme::AUTRES.iter().find(|p| normaliser_espaces(p.nom) == n) {
            return Ok(fiche_planete(p));
        }
        if let Some(c) = constellation_de(s) {
            return Ok(fiche_constellation(c));
        }
    }
    match corps_de(v, "astre")? {
        Corps::Etoile(e) => Ok(fiche_etoile(e)),
        Corps::Messier(m) => Ok(fiche_messier(m)),
        Corps::Orbite(el) => Ok(dict(vec![
            ("nom", texte(el.nom.clone())),
            ("perihelie", g_toujours(gr(arrondi_sig(el.q, 8), "ua"))),
            ("excentricite", Value::Float(el.e)),
            ("periode", if el.e < 1.0 { g_toujours(gr(arrondi_sig((el.q / (1.0 - el.e)).powf(1.5), 6), "a")) } else { Value::Null }),
        ])),
        c => Err(err(format!("astre : pas de fiche pour {}", c.nom()))),
    }
}

fn planete(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = a.first().map(Value::to_display).unwrap_or_default();
    let p = planete_de(&normaliser_espaces(&n)).ok_or_else(|| err(format!("planete : « {n} » n'est pas une planète (Mercure … Neptune, Pluton)")))?;
    Ok(fiche_planete(&PLANETES[p]))
}

fn planetes(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(PLANETES[..8].iter().map(|p| texte(p.nom)).collect()))
}

fn etoile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = a.first().map(Value::to_display).unwrap_or_default();
    let e = trouver_etoile(&n).ok_or_else(|| err(format!("etoile : « {n} » inconnue (nom comme \"Véga\", désignation \"α Lyr\" ou \"alpha Lyrae\", \"HR 7001\")")))?;
    Ok(fiche_etoile(e))
}

fn etoiles(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "etoiles", &[&["magnitude_max", "magnitude"], &["constellation"], &["nommees", "nommées"]])?;
    let mmax = opt(&o, &["magnitude_max", "magnitude"]).and_then(Value::to_number).unwrap_or(1.5);
    let c = match opt(&o, &["constellation"]) {
        Some(v) => Some(constellation_de(&v.to_display()).ok_or_else(|| err(format!("etoiles : constellation « {} » inconnue", v.to_display())))?),
        None => None,
    };
    let nommees = opt(&o, &["nommees", "nommées"]).is_some_and(Value::is_truthy);
    let mut v: Vec<&donnees::Etoile> = ETOILES.iter()
        .filter(|e| (e.mag as f64) <= mmax && c.is_none_or(|c| e.constellation as usize == c) && (!nommees || !e.nom.is_empty()))
        .collect();
    v.sort_by(|a, b| a.mag.total_cmp(&b.mag));
    Ok(liste(v.iter().map(|e| texte(if e.nom.is_empty() { e.designation } else { e.nom })).collect()))
}

fn messier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = a.first().ok_or_else(|| err("messier : numéro manquant"))?;
    let t = match v {
        Value::Int(n) => format!("M{n}"),
        _ => v.to_display(),
    };
    let m = trouver_messier(&t).ok_or_else(|| err(format!("messier : objet « {t} » inconnu (M1 à M110)")))?;
    Ok(fiche_messier(m))
}

fn objets_messier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "objets_messier", &[&["sorte"], &["constellation"], &["magnitude_max", "magnitude"]])?;
    let sorte = opt(&o, &["sorte"]).map(|v| normaliser_espaces(&v.to_display()));
    let c = match opt(&o, &["constellation"]) {
        Some(v) => Some(constellation_de(&v.to_display()).ok_or_else(|| err(format!("objets_messier : constellation « {} » inconnue", v.to_display())))?),
        None => None,
    };
    let mmax = opt(&o, &["magnitude_max", "magnitude"]).and_then(Value::to_number).unwrap_or(99.0);
    Ok(liste(MESSIER.iter()
        .filter(|m| sorte.as_ref().is_none_or(|s| normaliser_espaces(m.sorte).starts_with(s.as_str()) || normaliser_espaces(m.sorte).contains(s.as_str())))
        .filter(|m| c.is_none_or(|c| m.constellation as usize == c))
        .filter(|m| !m.mag.is_finite() || (m.mag as f64) <= mmax)
        .map(|m| texte(format!("M{}", m.numero)))
        .collect()))
}

fn constellation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a.first() {
        Some(Value::Str(s)) if a.len() == 1 => {
            if let Some(c) = constellation_de(s) {
                return Ok(fiche_constellation(c));
            }
            let c = corps_de(&a[0], "constellation")?;
            let e = systeme::position(&c, temps::jde(temps::maintenant()));
            let (ra, dec) = coord::precesser(e.ra, e.dec, temps::jde(temps::maintenant()), temps::J2000);
            Ok(texte(CONSTELLATIONS[coord::constellation(ra, dec)].nom))
        }
        _ => {
            let ((ra, dec), _) = equatoriales_args(a, "constellation")?;
            Ok(texte(CONSTELLATIONS[coord::constellation(ra, dec)].nom))
        }
    }
}

fn constellations(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(CONSTELLATIONS.iter().map(|c| texte(c.nom)).collect()))
}

// ─── Positions ───────────────────────────────────────────────────────────

const POS_OPTS: Noms = &[&["fuseau"], &["refraction", "réfraction"]];

fn position(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "position", POS_OPTS)?;
    let c = corps_arg(&a, 0, "position")?;
    let lieu = a.get(2).map(|v| lieu_de(v, "position")).transpose()?;
    let z = zone_de(&o, lieu.as_ref())?;
    let (jd, _) = date_de(a.get(1), &z, "position")?;
    let jde = temps::jde(jd);
    let e = systeme::position(&c, jde);
    let mut v = vec![("nom", texte(c.nom())), ("date", date_v(jd, &z)), ("ascension_droite", deg_v(e.ra)), ("declinaison", deg_v(e.dec))];
    let (ra2000, dec2000) = coord::precesser(e.ra, e.dec, jde, temps::J2000);
    v.push(("constellation", texte(CONSTELLATIONS[coord::constellation(ra2000, dec2000)].nom)));
    v.push(("longitude_ecliptique", deg_v(e.lambda)));
    v.push(("latitude_ecliptique", deg_v(e.beta)));
    if e.distance.is_finite() {
        if matches!(c, Corps::Lune) {
            v.push(("distance", g_toujours(gr(arrondi(e.distance * UA_KM, 0), "km"))));
        } else {
            v.push(("distance", g_toujours(gr(arrondi(e.distance, 7), "ua"))));
        }
    } else if let Some(pc) = e.parsecs {
        v.push(("distance", g_toujours(gr(arrondi_sig(pc * 3.261_563_777, 3), "al"))));
    }
    if let Some(m) = e.magnitude {
        v.push(("magnitude", nombre(m, 2)));
    }
    if let Some(el) = e.elongation {
        v.push(("elongation", deg_v_n(el, 3)));
    }
    if let Some(f) = e.fraction {
        let mut g = gr(arrondi(f * 100.0, 1), "%");
        g.chiffres = None;
        v.push(("illumination", g_toujours(g)));
    }
    if let Some(d) = e.diametre {
        v.push(("diametre", g_toujours(gr(arrondi_sig(d, 4), "″"))));
    }
    if let Some(l) = &lieu {
        let h = systeme::vu_de(&e, jd, l);
        let refr = opt(&o, &["refraction", "réfraction"]).is_none_or(Value::is_truthy);
        let haut = if refr { h.hauteur + coord::refraction_vraie(h.hauteur, 1010.0, 10.0) } else { h.hauteur };
        v.push(("azimut", deg_v_n(h.azimut, 3)));
        v.push(("hauteur", deg_v_n(haut, 3)));
        v.push(("visible", Value::Bool(haut > 0.0)));
    }
    Ok(dict(v))
}

fn debut_du_jour(a: &[Value], quoi: &str) -> FariResult<(Lieu, Zone, f64, IndexMap<String, Value>)> {
    let (a, o) = opts_fin(a, quoi, &[&["fuseau"]])?;
    let lieu = lieu_arg(&a, 2, quoi)?;
    let z = zone_de(&o, Some(&lieu))?;
    let (jd, _) = date_de(a.get(1), &z, quoi)?;
    Ok((lieu, z, temps::minuit_local(jd, &z), o))
}

fn ephemerides(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let c = corps_arg(a, 0, "ephemerides")?;
    let (lieu, z, debut, _) = debut_du_jour(a, "ephemerides")?;
    let e = evenements::ephemeride(&c, debut, &lieu, None);
    let mut v = vec![
        ("nom", texte(c.nom())),
        ("jour", texte(temps::ecrire_jour(debut + 0.5, &z))),
        ("lever", opt_date(e.lever, &z)),
        ("passage", opt_date(e.passage, &z)),
        ("coucher", opt_date(e.coucher, &z)),
    ];
    if let Some(h) = e.hauteur_passage {
        v.push(("hauteur_passage", deg_v_n(h + coord::refraction_vraie(h, 1010.0, 10.0), 2)));
    }
    if let Some(az) = e.azimut_lever {
        v.push(("azimut_lever", deg_v_n(az, 1)));
    }
    if let Some(az) = e.azimut_coucher {
        v.push(("azimut_coucher", deg_v_n(az, 1)));
    }
    if let Some(p) = e.permanent {
        v.push((if p { "toujours_leve" } else { "jamais_leve" }, Value::Bool(true)));
    }
    Ok(dict(v))
}

fn un_evenement(a: &[Value], quoi: &str, k: usize) -> FariResult<Value> {
    let c = corps_arg(a, 0, quoi)?;
    let (lieu, z, debut, _) = debut_du_jour(a, quoi)?;
    let e = evenements::ephemeride(&c, debut, &lieu, None);
    Ok(opt_date([e.lever, e.passage, e.coucher][k], &z))
}

fn heure_lever(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    un_evenement(a, "heure_lever", 0)
}

fn heure_passage(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    un_evenement(a, "heure_passage", 1)
}

fn heure_coucher(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    un_evenement(a, "heure_coucher", 2)
}

/// Le Soleil : `crepuscules(date, lieu)`.
fn soleil_jour(a: &[Value], quoi: &str) -> FariResult<(Lieu, Zone, f64)> {
    let (a, o) = opts_fin(a, quoi, &[&["fuseau"]])?;
    let lieu = lieu_arg(&a, 1, quoi)?;
    let z = zone_de(&o, Some(&lieu))?;
    let (jd, _) = date_de(a.first(), &z, quoi)?;
    Ok((lieu, z, temps::minuit_local(jd, &z)))
}

fn crepuscules(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (lieu, z, debut) = soleil_jour(a, "crepuscules")?;
    let mut v = vec![];
    for (nom, h) in [("civil", -6.0), ("nautique", -12.0), ("astronomique", -18.0)] {
        let e = evenements::ephemeride(&Corps::Soleil, debut, &lieu, Some(h));
        v.push((nom, dict(vec![("aube", opt_date(e.lever, &z)), ("crepuscule", opt_date(e.coucher, &z))])));
    }
    Ok(dict(v))
}

fn duree_du_jour(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (lieu, _, debut) = soleil_jour(a, "duree_du_jour")?;
    let e = evenements::ephemeride(&Corps::Soleil, debut, &lieu, None);
    let h = match (e.lever, e.coucher, e.permanent) {
        (Some(l), Some(c), _) if c > l => (c - l) * 24.0,
        (Some(l), Some(c), _) => 24.0 - (l - c) * 24.0,
        (_, _, Some(true)) => 24.0,
        (_, _, Some(false)) => 0.0,
        (Some(l), None, _) => (debut + 1.0 - l) * 24.0,
        (None, Some(c), _) => (c - debut) * 24.0,
        _ => 0.0,
    };
    Ok(g_toujours(gr(arrondi(h, 4), "h")))
}

fn saisons(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "saisons", &[&["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let y = match a.first() {
        Some(v) if est_nombre(v) => v.to_number().unwrap_or(2000.0) as i64,
        Some(v) => temps::calendrier(date_de(Some(v), &z, "saisons")?.0).0,
        None => temps::calendrier(temps::maintenant()).0,
    };
    let noms = ["equinoxe_mars", "solstice_juin", "equinoxe_septembre", "solstice_decembre"];
    Ok(dict(noms.iter().enumerate().map(|(k, n)| (*n, date_v_min(temps::ut_de_tt(evenements::saison(y, k)), &z))).collect()))
}

fn phase_lune(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "phase_lune", &[&["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let (jd, _) = date_de(a.first(), &z, "phase_lune")?;
    let jde = temps::jde(jd);
    let l = systeme::lune(jde);
    let s = systeme::soleil(jde);
    let elong = norm360(l.lambda - s.lambda);
    let k = evenements::lunaison(jde).floor() + 1.0;
    let mut nl = evenements::phase(k, 0);
    while nl > jde {
        nl = evenements::phase(nl_k(nl) - 1.0, 0);
    }
    let age = jde - nl;
    let mut ill = gr(arrondi(l.fraction.unwrap_or(0.0) * 100.0, 1), "%");
    ill.chiffres = None;
    Ok(dict(vec![
        ("phase", texte(evenements::nom_phase(elong))),
        ("illumination", g_toujours(ill)),
        ("age", g_toujours(gr(arrondi(age, 2), "j"))),
        ("elongation", deg_v_n(elong, 2)),
        ("distance", g_toujours(gr(arrondi(l.distance * UA_KM, 0), "km"))),
    ]))
}

fn nl_k(jde: f64) -> f64 {
    evenements::lunaison(jde).round()
}

fn phases_lune(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "phases_lune", &[&["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let (t0, t1) = annee_ou_periode(&a, &z, "phases_lune")?;
    let v = evenements::phases_entre(temps::jde(t0), temps::jde(t1));
    Ok(liste(v.iter().map(|(t, q)| dict(vec![("phase", texte(evenements::PHASES[*q])), ("date", date_v_min(temps::ut_de_tt(*t), &z))])).collect()))
}

fn prochaine_phase(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "prochaine_phase", &[&["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let n = a.first().map(|v| normaliser_espaces(&v.to_display())).unwrap_or_default();
    let q = evenements::PHASES.iter().position(|p| normaliser_espaces(p) == n)
        .ok_or_else(|| err(format!("prochaine_phase : phase « {n} » inconnue (\"nouvelle lune\", \"premier quartier\", \"pleine lune\", \"dernier quartier\")")))?;
    let (jd, _) = date_de(a.get(1), &z, "prochaine_phase")?;
    let jde = temps::jde(jd);
    let v = evenements::phases_entre(jde, jde + 31.0);
    let t = v.iter().find(|(_, p)| *p == q).map(|(t, _)| *t).ok_or_else(|| err("prochaine_phase : phase introuvable"))?;
    Ok(date_v_min(temps::ut_de_tt(t), &z))
}

fn eclipse_en_valeur(e: &Eclipse, z: &Zone) -> Value {
    let ut = temps::ut_de_tt(e.maximum);
    // Éclipse pénombrale : la grandeur est celle de la pénombre (celle de
    // l'ombre, négative, reste dans « grandeur_ombre »).
    let penombrale = !e.solaire && e.partielle.is_none();
    let mut v = vec![
        ("sorte", texte(format!("{} {}", if e.solaire { "de Soleil" } else { "de Lune" }, e.sorte))),
        ("maximum", date_v(ut, z)),
        ("grandeur", nombre(if penombrale { e.magnitude_penombre } else { e.magnitude }, 3)),
        ("gamma", nombre(e.gamma, 4)),
    ];
    if !e.solaire {
        if penombrale {
            v.push(("grandeur_ombre", nombre(e.magnitude, 3)));
        } else {
            v.push(("grandeur_penombre", nombre(e.magnitude_penombre, 3)));
        }
        let duree = |p: Option<(f64, f64)>| p.map(|(a, b)| texte(format!("{} h {:02} min", ((b - a) * 24.0).floor() as i64, (((b - a) * 1440.0).round() as i64) % 60)));
        if let Some(d) = duree(e.partielle) {
            v.push(("duree_partielle", d));
        }
        if let Some(d) = duree(e.totalite) {
            v.push(("duree_totalite", d));
        }
        for (nom, p) in [("penombre", e.penombre), ("ombre", e.partielle), ("totalite", e.totalite)] {
            if let Some((d, f)) = p {
                v.push((nom, liste(vec![date_v_min(temps::ut_de_tt(d), z), date_v_min(temps::ut_de_tt(f), z)])));
            }
        }
    }
    dict(v)
}

fn filtre_sorte(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<(bool, bool)> {
    match opt(o, &["sorte"]).map(|v| normaliser_espaces(&v.to_display())) {
        None => Ok((true, true)),
        Some(s) if s.contains("sol") => Ok((true, false)),
        Some(s) if s.contains("lun") => Ok((false, true)),
        Some(s) => Err(err(format!("{quoi} : sorte « {s} » inconnue (\"solaire\" ou \"lunaire\")"))),
    }
}

fn eclipses(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "eclipses", &[&["sorte"], &["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let (sol, lun) = filtre_sorte(&o, "eclipses")?;
    let (t0, t1) = annee_ou_periode(&a, &z, "eclipses")?;
    let v = evenements::eclipses_entre(temps::jde(t0), temps::jde(t1), sol, lun);
    Ok(liste(v.iter().map(|e| eclipse_en_valeur(e, &z)).collect()))
}

fn prochaine_eclipse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "prochaine_eclipse", &[&["sorte"], &["fuseau"]])?;
    let z = zone_de(&o, None)?;
    let (sol, lun) = filtre_sorte(&o, "prochaine_eclipse")?;
    let (jd, _) = date_de(a.first(), &z, "prochaine_eclipse")?;
    let jde = temps::jde(jd);
    let v = evenements::eclipses_entre(jde, jde + 400.0, sol, lun);
    v.first().map(|e| eclipse_en_valeur(e, &z)).ok_or_else(|| err("prochaine_eclipse : aucune éclipse trouvée"))
}

fn eclipse_locale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "eclipse_locale", &[&["fuseau"]])?;
    let lieu = lieu_arg(&a, 1, "eclipse_locale")?;
    let z = zone_de(&o, Some(&lieu))?;
    let (jd, _) = date_de(a.first(), &z, "eclipse_locale")?;
    let jde = temps::jde(jd);
    let v = evenements::eclipses_entre(jde - 1.5, jde + 2.0, true, true);
    let e = v.first().ok_or_else(|| err(format!("eclipse_locale : pas d'éclipse autour du {}", temps::ecrire_jour(jd, &z))))?;
    if !e.solaire {
        let mut d = match eclipse_en_valeur(e, &z) {
            Value::Dict(d) => d.0.verrou().clone(),
            _ => IndexMap::new(),
        };
        // Hauteur de la Lune (réfraction comprise) au maximum, et visibilité :
        // la Lune au-dessus de l'horizon pendant une partie de l'éclipse
        // (dans l'ombre, ou la pénombre pour une éclipse pénombrale).
        let hauteur = |tt: f64| {
            let h = systeme::vu_de(&systeme::lune(tt), temps::ut_de_tt(tt), &lieu).hauteur;
            h + coord::refraction_vraie(h, 1010.0, 10.0)
        };
        d.insert("hauteur_lune".into(), deg_v_n(hauteur(e.maximum), 1));
        let (debut, fin) = e.partielle.or(e.penombre).unwrap_or((e.maximum, e.maximum));
        let n = ((fin - debut) * 720.0).ceil().max(1.0) as usize;
        let visible = (0..=n).any(|k| hauteur(debut + (fin - debut) * k as f64 / n as f64) > 0.0);
        d.insert("visible".into(), Value::Bool(visible));
        return Ok(Value::Dict(FariDict(Arc::new(Mutex::new(d)))));
    }
    let loc = match evenements::eclipse_locale(e.maximum, &lieu) {
        Some(l) => l,
        None => return Ok(dict(vec![("sorte", texte("invisible d'ici")), ("visible", Value::Bool(false))])),
    };
    let sorte = match loc.centrale {
        Some(_) if loc.annulaire => "annulaire",
        Some(_) => "totale",
        None => "partielle",
    };
    // Une éclipse partielle ne cache jamais tout : 99.9 % au plus affiché.
    let part = if loc.centrale.is_some() { loc.obscuration * 100.0 } else { (loc.obscuration * 100.0).min(99.9) };
    let mut ob = gr(arrondi(part, 1), "%");
    ob.chiffres = None;
    let mut v = vec![
        ("sorte", texte(sorte)),
        ("debut", opt_date(loc.debut, &z)),
        ("maximum", date_v_min(loc.maximum, &z)),
        ("fin", opt_date(loc.fin, &z)),
        ("grandeur", nombre(loc.magnitude, 3)),
        ("obscuration", g_toujours(ob)),
        ("hauteur_soleil", deg_v_n(loc.hauteur_soleil, 1)),
        ("azimut_soleil", deg_v_n(loc.azimut_soleil, 1)),
        ("visible", Value::Bool(loc.hauteur_soleil > -0.5)),
    ];
    if let Some((d, f)) = loc.centrale {
        v.push((if loc.annulaire { "duree_anneau" } else { "duree_totalite" }, texte(format!("{} min {:02} s", ((f - d) * 1440.0).floor() as i64, (((f - d) * 86_400.0).round() as i64) % 60))));
    }
    Ok(dict(v))
}

fn almanach(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "almanach", &[&["fuseau"], &["lune"]])?;
    let z = zone_de(&o, None)?;
    let (t0, t1) = annee_ou_periode(&a, &z, "almanach")?;
    let (j0, j1) = (temps::jde(t0), temps::jde(t1));
    let avec_lune = opt(&o, &["lune"]).is_none_or(Value::is_truthy);
    let mut ev: Vec<(f64, String)> = Vec::new();
    let (y0, _, _) = temps::calendrier(t0);
    let (y1, _, _) = temps::calendrier(t1);
    for y in y0..=y1 {
        for (k, nom) in ["équinoxe de mars", "solstice de juin", "équinoxe de septembre", "solstice de décembre"].iter().enumerate() {
            let t = evenements::saison(y, k);
            if t >= j0 && t < j1 {
                ev.push((t, nom.to_string()));
            }
        }
    }
    if avec_lune {
        for (t, q) in evenements::phases_entre(j0, j1) {
            ev.push((t, evenements::PHASES[q].to_string()));
        }
        for (t, d, min) in evenements::apsides(true, j0, j1) {
            ev.push((t, format!("Lune {} ({} km)", if min { "au périgée" } else { "à l'apogée" }, d.round())));
        }
    }
    for e in evenements::eclipses_entre(j0, j1, true, true) {
        ev.push((e.maximum, format!("éclipse {} {}", if e.solaire { "de Soleil" } else { "de Lune" }, e.sorte)));
    }
    for (t, d, min) in evenements::apsides(false, j0, j1) {
        ev.push((t, format!("Terre {} ({:.6} ua)", if min { "au périhélie" } else { "à l'aphélie" }, d)));
    }
    for p in [0usize, 1] {
        for t in evenements::conjonctions(p, j0, j1, 0.0) {
            let d = systeme::planete(&Corps::Planete(p), t).distance;
            let sorte = if d < systeme::soleil(t).distance { "inférieure" } else { "supérieure" };
            ev.push((t, format!("{} en conjonction {sorte}", PLANETES[p].nom)));
        }
        for (t, e) in evenements::elongations_max(p, j0, j1) {
            ev.push((t, format!("{} à sa plus grande élongation {} ({:.1}°)", PLANETES[p].nom, if e > 0.0 { "est" } else { "ouest" }, e.abs())));
        }
    }
    for (p, planete) in PLANETES.iter().enumerate().take(8).skip(3) {
        for t in evenements::conjonctions(p, j0, j1, 180.0) {
            ev.push((t, format!("{} à l'opposition", planete.nom)));
        }
        for t in evenements::conjonctions(p, j0, j1, 0.0) {
            ev.push((t, format!("{} en conjonction avec le Soleil", planete.nom)));
        }
    }
    ev.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(liste(ev.into_iter().map(|(t, n)| dict(vec![("date", date_v_min(temps::ut_de_tt(t), &z)), ("evenement", texte(n))])).collect()))
}

// ─── Carte du ciel ───────────────────────────────────────────────────────

fn couleur_etoile(bv: f32) -> &'static str {
    match bv {
        x if !x.is_finite() => "#ffffff",
        x if x < -0.1 => "#a9c4ff",
        x if x < 0.15 => "#d4e0ff",
        x if x < 0.45 => "#ffffff",
        x if x < 0.7 => "#fff4d6",
        x if x < 1.1 => "#ffdca8",
        x if x < 1.5 => "#ffc184",
        _ => "#ff9f6b",
    }
}

fn echapper(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn carte_du_ciel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (a, o) = opts_fin(a, "carte_du_ciel", &[&["fichier"], &["magnitude_max", "magnitude"], &["taille"], &["fuseau"], &["noms"], &["constellations"], &["messier"]])?;
    let lieu = lieu_arg(&a, 1, "carte_du_ciel")?;
    let z = zone_de(&o, Some(&lieu))?;
    let (jd, _) = date_de(a.first(), &z, "carte_du_ciel")?;
    let jde = temps::jde(jd);
    let mmax = opt(&o, &["magnitude_max", "magnitude"]).and_then(Value::to_number).unwrap_or(4.5);
    let taille = opt(&o, &["taille"]).and_then(Value::to_number).unwrap_or(800.0).clamp(200.0, 4000.0);
    let fichier = opt(&o, &["fichier"]).map(Value::to_display).unwrap_or_else(|| "ciel.svg".into());
    let noms = opt(&o, &["noms"]).is_none_or(Value::is_truthy);
    let avec_const = opt(&o, &["constellations"]).is_none_or(Value::is_truthy);
    let avec_messier = opt(&o, &["messier"]).is_some_and(Value::is_truthy);
    let marge = taille * 0.06;
    let rayon = taille / 2.0 - marge;
    let (cx, cy) = (taille / 2.0, taille / 2.0);
    // Projection azimutale équidistante : nord en haut, est à gauche.
    let projeter = |az: f64, h: f64| -> (f64, f64) {
        let rr = rayon * (90.0 - h) / 90.0;
        let t = az.to_radians();
        (cx - rr * t.sin(), cy - rr * t.cos())
    };
    let tsl = temps::sideral_apparent(jd) + lieu.lon;
    let (ls, _, _) = systeme::soleil_vrai(jde);
    let horizontales = |ra: f64, dec: f64| -> (f64, f64) {
        let (az, h) = coord::eq_vers_hor(norm180(tsl - ra), dec, lieu.lat);
        (az, h + coord::refraction_vraie(h, 1010.0, 10.0))
    };
    let mut s = String::new();
    s.push_str(&format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{taille}\" height=\"{taille}\" viewBox=\"0 0 {taille} {taille}\" font-family=\"sans-serif\">\n"));
    s.push_str(&format!("<rect width=\"{taille}\" height=\"{taille}\" fill=\"#05070f\"/>\n<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{rayon}\" fill=\"#0b1430\" stroke=\"#3a4a7a\" stroke-width=\"2\"/>\n"));
    for h in [30.0, 60.0] {
        s.push_str(&format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{:.1}\" fill=\"none\" stroke=\"#1c2a55\" stroke-dasharray=\"4 6\"/>\n", rayon * (90.0 - h) / 90.0));
    }
    let fs = taille / 45.0;
    for (az, n) in [(0.0f64, "N"), (90.0, "E"), (180.0, "S"), (270.0, "O")] {
        let rr = rayon + marge * 0.5;
        let t = az.to_radians();
        s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#c8d0f0\" font-size=\"{:.1}\" text-anchor=\"middle\" dominant-baseline=\"middle\">{n}</text>\n", cx - rr * t.sin(), cy - rr * t.cos(), fs * 1.3));
    }
    // Étoiles
    let mut sommes = vec![(0.0f64, 0.0f64, 0usize); 88];
    for e in ETOILES.iter() {
        if e.mag as f64 > mmax {
            continue;
        }
        let ans = (jde - temps::J2000) / 365.25;
        let (ra, dec) = coord::precesser(e.ad + e.pm_ad as f64 * ans / 3600.0 / e.dec.to_radians().cos().max(1e-6), e.dec + e.pm_dec as f64 * ans / 3600.0, temps::J2000, jde);
        let (ra, dec) = coord::apparente_etoile(ra, dec, jde, ls);
        let (az, h) = horizontales(ra, dec);
        if h < 0.0 {
            continue;
        }
        let (x, y) = projeter(az, h);
        let r_px = (taille / 500.0) * (1.0 + (mmax - e.mag as f64).max(0.0) * 0.6);
        s.push_str(&format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r_px:.2}\" fill=\"{}\"/>\n", couleur_etoile(e.bv)));
        if noms && !e.nom.is_empty() && e.mag < 1.6 {
            s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#9fb0e0\" font-size=\"{:.1}\">{}</text>\n", x + r_px + 2.0, y + fs * 0.35, fs * 0.8, echapper(e.nom)));
        }
        if e.mag < 4.5 {
            let k = &mut sommes[e.constellation as usize];
            k.0 += x;
            k.1 += y;
            k.2 += 1;
        }
    }
    if avec_const {
        for (i, (sx, sy, n)) in sommes.iter().enumerate() {
            if *n >= 2 {
                s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#5f7bd0\" font-size=\"{:.1}\" text-anchor=\"middle\" opacity=\"0.85\">{}</text>\n", sx / *n as f64, sy / *n as f64, fs * 0.75, echapper(&CONSTELLATIONS[i].nom.to_uppercase())));
            }
        }
    }
    if avec_messier {
        for m in MESSIER.iter() {
            let p = systeme::fixe(m.ad, m.dec, 0.0, 0.0, jde);
            let (az, h) = horizontales(p.ra, p.dec);
            if h < 0.0 {
                continue;
            }
            let (x, y) = projeter(az, h);
            s.push_str(&format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"5\" height=\"5\" fill=\"none\" stroke=\"#7fd39b\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"#7fd39b\" font-size=\"{:.1}\">M{}</text>\n", x - 2.5, y - 2.5, x + 5.0, y - 3.0, fs * 0.6, m.numero));
        }
    }
    // Soleil, Lune, planètes
    let mut corps = vec![(Corps::Soleil, "#ffd75e"), (Corps::Lune, "#e8e8e8")];
    for (p, c) in [(0, "#c8b8a0"), (1, "#fff2c0"), (3, "#ff7a50"), (4, "#f5d7a8"), (5, "#e8d48a"), (6, "#9fe3e8"), (7, "#7ea6ff")] {
        corps.push((Corps::Planete(p), c));
    }
    for (c, couleur) in corps.iter() {
        let e = systeme::position(c, jde);
        let h = systeme::vu_de(&e, jd, &lieu);
        let haut = h.hauteur + coord::refraction_vraie(h.hauteur, 1010.0, 10.0);
        if haut < 0.0 {
            continue;
        }
        let (x, y) = projeter(h.azimut, haut);
        let r_px = match c {
            Corps::Soleil | Corps::Lune => taille / 90.0,
            _ => taille / 200.0,
        };
        s.push_str(&format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r_px:.1}\" fill=\"{couleur}\" stroke=\"#000\" stroke-width=\"0.5\"/>\n"));
        s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" fill=\"{couleur}\" font-size=\"{:.1}\" font-weight=\"bold\">{}</text>\n", x + r_px + 3.0, y - r_px, fs * 0.9, echapper(&c.nom())));
    }
    let titre = format!("{} — {}", if lieu.nom.is_empty() { format!("{:.2}°, {:.2}°", lieu.lat, lieu.lon) } else { lieu.nom.clone() }, temps::ecrire_date(jd, &z, true));
    s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#c8d0f0\" font-size=\"{:.1}\">{}</text>\n</svg>\n", marge * 0.3, taille - marge * 0.3, fs, echapper(&titre)));
    std::fs::write(&fichier, s).map_err(|e| err(format!("carte_du_ciel : « {fichier} » : {e}")))?;
    Ok(texte(fichier))
}

// ─── Astrophysique ───────────────────────────────────────────────────────

fn magnitude_absolue(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = g_arg(a, 0, "magnitude_absolue")?.v;
    let d = si(&dim_arg(a, 1, "magnitude_absolue", "pc", "une distance")?, "pc")?;
    Ok(nombre(m - 5.0 * (d / 10.0).log10(), 3))
}

fn magnitude_apparente(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mm = g_arg(a, 0, "magnitude_apparente")?.v;
    let d = si(&dim_arg(a, 1, "magnitude_apparente", "pc", "une distance")?, "pc")?;
    Ok(nombre(mm + 5.0 * (d / 10.0).log10(), 3))
}

fn distance_module(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = g_arg(a, 0, "distance_module")?.v;
    let mm = g_arg(a, 1, "distance_module")?.v;
    Ok(val(gr(10f64.powf((m - mm + 5.0) / 5.0), "pc")))
}

fn distance_parallaxe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let p = dim_arg(a, 0, "distance_parallaxe", "″", "un angle")?;
    let p = si(&p, "″")?;
    if p <= 0.0 {
        return Err(err("distance_parallaxe : parallaxe positive attendue"));
    }
    Ok(val(gr(1.0 / p, "pc")))
}

fn somme_magnitudes(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v: Vec<f64> = match a.first() {
        Some(Value::List(l)) => l.0.verrou().iter().filter_map(Value::to_number).collect(),
        _ => a.iter().filter_map(Value::to_number).collect(),
    };
    if v.is_empty() {
        return Err(err("somme_magnitudes : liste de magnitudes attendue"));
    }
    let f: f64 = v.iter().map(|m| 10f64.powf(-0.4 * m)).sum();
    Ok(nombre(-2.5 * f.log10(), 3))
}

fn rapport_flux(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m1 = g_arg(a, 0, "rapport_flux")?.v;
    let m2 = g_arg(a, 1, "rapport_flux")?.v;
    Ok(Value::Float(arrondi_sig(10f64.powf(0.4 * (m2 - m1)), 10)))
}

const SIGMA: f64 = 5.670_374_419e-8;

fn luminosite_etoile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let rr = si(&dim_arg(a, 0, "luminosite_etoile", "m", "un rayon")?, "m")?;
    let t = si(&dim_arg(a, 1, "luminosite_etoile", "K", "une température")?, "K")?;
    Ok(val(gr(4.0 * PI * rr * rr * SIGMA * t.powi(4), "W")))
}

fn rayon_etoile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = si(&dim_arg(a, 0, "rayon_etoile", "W", "une puissance")?, "W")?;
    let t = si(&dim_arg(a, 1, "rayon_etoile", "K", "une température")?, "K")?;
    Ok(val(gr((l / (4.0 * PI * SIGMA * t.powi(4))).sqrt() / 1000.0, "km")))
}

fn duree_vie_etoile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = si(&dim_arg(a, 0, "duree_vie_etoile", "kg", "une masse")?, "kg")? / constante("M☉").v;
    Ok(val(gr(1e10 * m.powf(-2.5), "a")))
}

fn zone_habitable(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = si(&dim_arg(a, 0, "zone_habitable", "W", "une puissance")?, "W")? / 3.828e26;
    Ok(dict(vec![
        ("interieur", g_toujours(gr(arrondi_sig((l / 1.1).sqrt(), 4), "ua"))),
        ("exterieur", g_toujours(gr(arrondi_sig((l / 0.53).sqrt(), 4), "ua"))),
    ]))
}

fn temperature_equilibre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 2, "temperature_equilibre", &[&["albedo", "albédo"]])?;
    let l = si(&dim_arg(a, 0, "temperature_equilibre", "W", "une puissance")?, "W")?;
    let d = si(&dim_arg(a, 1, "temperature_equilibre", "m", "une distance")?, "m")?;
    let alb = opt(&o, &["albedo", "albédo"]).and_then(Value::to_number).unwrap_or(0.3);
    Ok(val(gr((l * (1.0 - alb) / (16.0 * PI * SIGMA * d * d)).powf(0.25), "K")))
}

fn rayon_schwarzschild(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = si(&dim_arg(a, 0, "rayon_schwarzschild", "kg", "une masse")?, "kg")?;
    let rs = 2.0 * constante("G").v * m / constante("c").v.powi(2);
    Ok(val(if rs < 1e4 { gr(rs, "m") } else { gr(rs / 1000.0, "km") }))
}

fn limite_roche(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 3, "limite_roche", &[&["fluide"]])?;
    let rr = dim_arg(a, 0, "limite_roche", "m", "un rayon")?;
    let rho_p = si(&dim_arg(a, 1, "limite_roche", "kg/m³", "une masse volumique")?, "kg/m³")?;
    let rho_s = si(&dim_arg(a, 2, "limite_roche", "kg/m³", "une masse volumique")?, "kg/m³")?;
    let k = if opt(&o, &["fluide"]).is_none_or(Value::is_truthy) { 2.44 } else { 1.26 };
    let unite = rr.unite.clone();
    let v = rr.v * k * (rho_p / rho_s).cbrt();
    Ok(val(Grandeur::new(v, unite)))
}

fn sphere_hill(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 3, "sphere_hill", &[&["excentricite", "excentricité", "e"]])?;
    let ax = dim_arg(a, 0, "sphere_hill", "m", "un demi-grand axe")?;
    let m = si(&dim_arg(a, 1, "sphere_hill", "kg", "une masse")?, "kg")?;
    let mm = si(&dim_arg(a, 2, "sphere_hill", "kg", "une masse")?, "kg")?;
    let e = opt(&o, &["excentricite", "excentricité", "e"]).and_then(Value::to_number).unwrap_or(0.0);
    let km = si(&ax, "km")? * (1.0 - e) * (m / (3.0 * mm)).cbrt();
    Ok(val(gr(km, "km")))
}

fn demi_grand_axe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = si(&dim_arg(a, 0, "demi_grand_axe", "s", "une durée")?, "s")?;
    let m = si(&dim_arg(a, 1, "demi_grand_axe", "kg", "une masse")?, "kg")?;
    let ax = (constante("G").v * m * t * t / (4.0 * PI * PI)).cbrt();
    Ok(val(if ax > 0.01 * 1.495_978_707e11 { gr(ax / 1.495_978_707e11, "ua") } else { gr(ax / 1000.0, "km") }))
}

fn transfert_hohmann(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 2, "transfert_hohmann", &[&["masse"]])?;
    let r1 = si(&dim_arg(a, 0, "transfert_hohmann", "m", "un rayon")?, "m")?;
    let r2 = si(&dim_arg(a, 1, "transfert_hohmann", "m", "un rayon")?, "m")?;
    let m = match opt(&o, &["masse"]) {
        Some(v) => si(&grandeur_de(&en_grandeur(v).ok_or_else(|| err("transfert_hohmann : masse attendue"))?, "kg", "une masse", "transfert_hohmann")?, "kg")?,
        None => constante("M☉").v,
    };
    let mu = constante("G").v * m;
    let at = (r1 + r2) / 2.0;
    let dv1 = (mu / r1).sqrt() * ((2.0 * r2 / (r1 + r2)).sqrt() - 1.0);
    let dv2 = (mu / r2).sqrt() * (1.0 - (2.0 * r1 / (r1 + r2)).sqrt());
    let duree = PI * (at.powi(3) / mu).sqrt();
    let d = if duree > 2.0 * 86_400.0 { gr(duree / 86_400.0, "j") } else { gr(duree / 3600.0, "h") };
    Ok(dict(vec![
        ("dv_depart", val(gr(dv1.abs() / 1000.0, "km/s"))),
        ("dv_arrivee", val(gr(dv2.abs() / 1000.0, "km/s"))),
        ("dv_total", val(gr((dv1.abs() + dv2.abs()) / 1000.0, "km/s"))),
        ("duree", val(d)),
    ]))
}

fn equation_fusee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let ve = dim_arg(a, 0, "equation_fusee", "m/s", "une vitesse d'éjection")?;
    let m0 = g_arg(a, 1, "equation_fusee")?;
    let mf = g_arg(a, 2, "equation_fusee")?;
    let rapport = r(grandeur::diviser(&m0, &mf))?;
    let rap = r(grandeur::sans_unite(&rapport))?.v;
    if rap <= 1.0 {
        return Err(err("equation_fusee : la masse initiale doit dépasser la masse finale"));
    }
    let unite = ve.unite.clone();
    Ok(val(Grandeur::new(ve.v * rap.ln(), unite)))
}

fn decalage_spectral(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let obs = g_arg(a, 0, "decalage_spectral")?;
    let emis = g_arg(a, 1, "decalage_spectral")?;
    let rap = r(grandeur::sans_unite(&r(grandeur::diviser(&obs, &emis))?))?.v;
    Ok(Value::Float(arrondi_sig(rap - 1.0, 10)))
}

fn vitesse_radiale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let z = g_arg(a, 0, "vitesse_radiale")?.v;
    let c = constante("c").v;
    let k = (1.0 + z).powi(2);
    Ok(val(gr(c * (k - 1.0) / (k + 1.0) / 1000.0, "km/s")))
}

fn h0(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<f64> {
    match opt(o, &["h0", "H0", "hubble"]) {
        Some(v) => {
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : H0 attendue")))?;
            if g.unite.est_vide() { Ok(g.v) } else { si(&g, "km/(s·Mpc)") }
        }
        None => Ok(67.4),
    }
}

fn loi_hubble(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "loi_hubble", &[&["h0", "H0", "hubble"]])?;
    let d = si(&dim_arg(a, 0, "loi_hubble", "Mpc", "une distance")?, "Mpc")?;
    Ok(val(gr(h0(&o, "loi_hubble")? * d, "km/s")))
}

fn distance_hubble(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "distance_hubble", &[&["h0", "H0", "hubble"]])?;
    let v = si(&dim_arg(a, 0, "distance_hubble", "km/s", "une vitesse")?, "km/s")?;
    Ok(val(gr(v / h0(&o, "distance_hubble")?, "Mpc")))
}

/// Univers de Friedmann (Planck 2018 par défaut) : H(z)/H0.
struct Univers {
    h0: f64,
    m: f64,
    l: f64,
    r: f64,
}

impl Univers {
    fn de(o: &IndexMap<String, Value>, quoi: &str) -> FariResult<Univers> {
        let h = h0(o, quoi)?;
        let m = opt(o, &["omega_m", "matiere", "matière"]).and_then(Value::to_number).unwrap_or(0.315);
        let rr = 9.0e-5;
        let l = opt(o, &["omega_l", "omega_lambda", "energie_noire", "énergie_noire"]).and_then(Value::to_number).unwrap_or(1.0 - m - rr);
        Ok(Univers { h0: h, m, l, r: rr })
    }

    fn e(&self, z: f64) -> f64 {
        let k = 1.0 - self.m - self.l - self.r;
        (self.r * (1.0 + z).powi(4) + self.m * (1.0 + z).powi(3) + k * (1.0 + z).powi(2) + self.l).sqrt()
    }

    /// ∫ f sur [a, b] (Simpson composite).
    fn integrer(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> f64 {
        let n = 2000;
        let h = (b - a) / n as f64;
        let mut s = f(a) + f(b);
        for i in 1..n {
            s += f(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 };
        }
        s * h / 3.0
    }

    /// Distance de Hubble (Mpc) et temps de Hubble (milliards d'années).
    fn dh(&self) -> f64 {
        299_792.458 / self.h0
    }

    fn th(&self) -> f64 {
        977.792_221_5 / self.h0
    }

    /// Âge à z (Ga), en intégrant en a = 1/(1+z).
    fn age(&self, z: f64) -> f64 {
        let amax = 1.0 / (1.0 + z);
        let f = |a: f64| if a <= 0.0 { 0.0 } else { 1.0 / (a * self.e(1.0 / a - 1.0)) };
        self.th() * Univers::integrer(&f, 0.0, amax)
    }
}

fn cosmologie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "cosmologie", &[&["h0", "H0", "hubble"], &["omega_m", "matiere", "matière"], &["omega_l", "omega_lambda", "energie_noire", "énergie_noire"]])?;
    let z = g_arg(a, 0, "cosmologie")?.v;
    if z < 0.0 {
        return Err(err("cosmologie : décalage z positif attendu"));
    }
    let u = Univers::de(&o, "cosmologie")?;
    let dc = u.dh() * Univers::integrer(&|x| 1.0 / u.e(x), 0.0, z);
    let k = 1.0 - u.m - u.l - u.r;
    let dm = if k.abs() < 1e-6 {
        dc
    } else if k > 0.0 {
        u.dh() / k.sqrt() * (k.sqrt() * dc / u.dh()).sinh()
    } else {
        u.dh() / (-k).sqrt() * ((-k).sqrt() * dc / u.dh()).sin()
    };
    let age0 = u.age(0.0);
    let age_z = u.age(z);
    Ok(dict(vec![
        ("distance_comobile", val(gr(arrondi_sig(dm, 6), "Mpc"))),
        ("distance_luminosite", val(gr(arrondi_sig(dm * (1.0 + z), 6), "Mpc"))),
        ("distance_angulaire", val(gr(arrondi_sig(dm / (1.0 + z), 6), "Mpc"))),
        ("temps_de_regard", val(gr(arrondi_sig((age0 - age_z) * 1e9, 5), "a"))),
        ("age_a_z", val(gr(arrondi_sig(age_z * 1e9, 5), "a"))),
        ("age_univers", val(gr(arrondi_sig(age0 * 1e9, 5), "a"))),
    ]))
}

fn age_univers(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "age_univers", &[&["h0", "H0", "hubble"], &["omega_m", "matiere", "matière"], &["omega_l", "omega_lambda", "energie_noire", "énergie_noire"]])?;
    let u = Univers::de(&o, "age_univers")?;
    Ok(val(gr(arrondi_sig(u.age(0.0) * 1e9, 5), "a")))
}
