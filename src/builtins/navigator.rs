//! Fari-Navigator — pilote un vrai Chromium/Blink en **pur Rust** via le
//! Chrome DevTools Protocol (crate `headless_chrome`). Aucun Electron, aucun
//! Node, aucun programme JavaScript : le navigateur système est lancé et
//! contrôlé directement. Navigation, clics et saisies utilisent les commandes
//! CDP natives ; seules les lectures/écritures de DOM passent par un court
//! fragment JS *comme donnée* (inévitable : l'API DOM est en JavaScript).
//!
//! Une session (Browser + onglet) est ouverte paresseusement à la première
//! commande et conservée en thread-local ; `navigateur_fermer()` la relâche
//! (ce qui ferme Chromium).
//!
//! Variables d'environnement
//!   FARI_NAVIGATOR_CHROME    chemin du binaire Chromium (défaut /usr/bin/chromium)
//!   FARI_NAVIGATOR_HEADLESS  "0" → fenêtre visible (défaut : sans fenêtre)

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use headless_chrome::{Browser, LaunchOptions, Tab};
use headless_chrome::util::Wait;
use headless_chrome::types::PrintToPdfOptions;
use headless_chrome::protocol::cdp::Page::{CaptureScreenshotFormatOption, Viewport, CreateIsolatedWorld, StartScreencastFormatOption};
use headless_chrome::protocol::cdp::Runtime::Evaluate;
use headless_chrome::protocol::cdp::Emulation;
use headless_chrome::protocol::cdp::Browser::{GrantPermissions, PermissionType};
use headless_chrome::protocol::cdp::Fetch::events::RequestPausedEvent;
use headless_chrome::protocol::cdp::Fetch::{FailRequest, ContinueRequest, FulfillRequest, HeaderEntry};
use headless_chrome::protocol::cdp::Network::{CookieParam, ErrorReason, ResourceTiming};
use headless_chrome::protocol::cdp::types::Event;
use base64::Engine;
use headless_chrome::browser::tab::{RequestInterceptor, RequestPausedDecision, ResponseHandler, EventListener};
use headless_chrome::browser::transport::{Transport, SessionId};
use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::value::{Value, FariList, FariDict};
use super::io::json_to_value;

/// Session navigateur : le `Browser` maintient Chromium en vie ; on gère nous-
/// mêmes la liste des onglets et l'onglet actif (base-1 côté Fari).
struct Session {
    browser: Browser,
    tabs: Vec<Arc<Tab>>,
    active: usize,
    /// URL des requêtes observées (peuplé dès que l'interception est active).
    net_log: Arc<Mutex<Vec<String>>>,
    /// `reseau_ecouter()` a-t-il été appelé (observation demandée) ?
    logging: bool,
    /// Règles d'interception **modificatrice** (bloquer/rediriger/substituer),
    /// consultées par l'intercepteur dans l'ordre — la première qui matche gagne.
    rules: Arc<Mutex<Vec<Regle>>>,
    /// `target_id` (CDP) des onglets où l'interception Fetch est déjà
    /// installée. L'interception est strictement **par onglet** côté CDP
    /// (chaque `Tab` a son propre `session_id`) — un simple booléen de
    /// session ferait croire l'interception active sur tous les onglets
    /// alors qu'elle ne l'est que sur le premier où elle a été installée.
    intercept_on: std::collections::HashSet<String>,
    /// Requêtes observées `(méthode, url, en-têtes)` (peuplé par l'intercepteur Fetch).
    req_log: Arc<Mutex<Vec<CapturedReq>>>,
    /// Correspondance `(requestId, url)` (event `Network.responseReceived`).
    rid_url: Arc<Mutex<Vec<(String, String)>>>,
    /// Cookies de réponse `(requestId, [(nom, valeur)])` (event
    /// `Network.responseReceivedExtraInfo`, qui seul porte `Set-Cookie`).
    set_cookie_log: Arc<Mutex<Vec<(String, Vec<(String, String)>)>>>,
    /// Minutages de réception `(requestId, requestTime, receiveHeadersEnd)` (s / ms).
    resp_timing: Arc<Mutex<Vec<(String, f64, f64)>>>,
    /// Adresse serveur + connexion `(requestId, ip, connectionId)` (`responseReceived`).
    resp_net: Arc<Mutex<Vec<(String, String, String)>>>,
    /// Fin de chargement `(requestId, timestamp monotone en s)` (event `loadingFinished`),
    /// pour la phase HAR `receive`.
    loading_finished: Arc<Mutex<Vec<(String, f64)>>>,
    /// Réponses capturées (après `reponse_ecouter()`).
    resp_log: Option<Arc<Mutex<Vec<CapturedResp>>>>,
}

/// Une règle d'interception modificatrice, appliquée aux requêtes dont l'URL
/// contient le motif.
enum Regle {
    /// Avorte la requête (erreur réseau côté page).
    Bloquer(String),
    /// Redirige la requête vers une autre URL.
    Rediriger(String, String),
    /// Répond directement avec un corps synthétique `(motif, corps, type MIME)`.
    Substituer(String, String, String),
}

/// Une requête observée : (méthode, url, en-têtes).
type CapturedReq = (String, String, Vec<(String, String)>);

/// Une réponse capturée : (url, statut HTTP, type MIME, corps, corps en base64 ?,
/// en-têtes, minutages HAR `[blocked, dns, connect, ssl, send, wait]` en ms — `-1`
/// si inconnu, instant de capture en ms epoch).
type CapturedResp = (String, u32, String, String, bool, Vec<(String, String)>, [f64; 6], i64);

/// Convertit des en-têtes CDP (`Headers`, objet JSON) en paires nom/valeur.
fn entetes_paires(h: &Option<serde_json::Value>) -> Vec<(String, String)> {
    match h {
        Some(serde_json::Value::Object(m)) => m.iter()
            .map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

/// Minutages HAR `[blocked, dns, connect, ssl, send, wait]` (ms) depuis un
/// `ResourceTiming` (offsets déjà en ms relatifs à `requestTime`). `-1` si absent.
/// `blocked` = attente en file avant le 1er travail réseau (1er offset ≥ 0).
fn timings_har(t: &Option<ResourceTiming>) -> [f64; 6] {
    match t {
        Some(t) => {
            let d = |a: f64, b: f64| if a >= 0.0 && b >= a { b - a } else { -1.0 };
            let blocked = [t.dns_start, t.connect_start, t.send_start].into_iter()
                .find(|x| *x >= 0.0).unwrap_or(-1.0);
            [ blocked, d(t.dns_start, t.dns_end), d(t.connect_start, t.connect_end),
              d(t.ssl_start, t.ssl_end), d(t.send_start, t.send_end),
              d(t.send_end, t.receive_headers_end) ]
        }
        None => [-1.0; 6],
    }
}

/// Instant courant en millisecondes depuis l'epoch Unix.
fn epoch_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Cookies posés par une réponse : en-têtes `Set-Cookie` (multiples joints par `\n`)
/// → paires `(nom, valeur)` (attributs ignorés).
fn set_cookies_depuis_entetes(entetes: &[(String, String)]) -> Vec<(String, String)> {
    entetes.iter().find(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
        .map(|(_, v)| v.split('\n').filter_map(|ligne|
            ligne.split(';').next().and_then(|nv| nv.trim().split_once('='))
                .map(|(n, val)| (n.to_string(), val.to_string()))).collect())
        .unwrap_or_default()
}

thread_local! {
    static SESSION: Mutex<Option<Session>> = const { Mutex::new(None) };
}

fn chrome_path() -> String {
    std::env::var("FARI_NAVIGATOR_CHROME").unwrap_or_else(|_| "/usr/bin/chromium".to_string())
}

fn headless() -> bool {
    std::env::var("FARI_NAVIGATOR_HEADLESS").map(|v| v != "0").unwrap_or(true)
}

fn arg_str(args: &[Value], i: usize, verbe: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{verbe}: argument requis."), line))
}

/// Évalue une expression JS renvoyant un nombre (0.0 si échec).
fn eval_num(tab: &Tab, expr: &str) -> f64 {
    tab.evaluate(expr, false).ok()
        .and_then(|r| r.value)
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// Révision de Chromium téléchargée par `FARI_NAVIGATOR_CHROME=auto` : la même
/// que celle de la fonction « fetch » de headless_chrome, avec le même dossier
/// de cache, pour réutiliser un Chromium déjà téléchargé par l'ancienne voie.
const CHROMIUM_REVISION: &str = "1095492";

/// Dossier de cache : `$XDG_DATA_HOME/headless-chrome` ou
/// `~/.local/share/headless-chrome`.
fn dossier_chromium() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("headless-chrome"))
}

/// Chemin du Chromium en cache ; le télécharge (≈ 150 Mo, HTTPS en Rust) et le
/// décompresse (zip en Rust) au premier appel.
fn chromium_auto(line: usize) -> FariResult<PathBuf> {
    use std::io::{BufWriter, Write};
    let erreur = |m: String| FariError::at(format!("Téléchargement de Chromium : {m}"), line);
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err(erreur("seul Linux x86_64 est pris en charge ; indiquez un Chromium avec FARI_NAVIGATOR_CHROME.".into()));
    }
    let racine = dossier_chromium().ok_or_else(|| erreur("dossier personnel introuvable (HOME).".into()))?;
    let dossier = racine.join(format!("linux-{CHROMIUM_REVISION}"));
    let chrome = dossier.join("chrome-linux").join("chrome");
    if chrome.is_file() {
        return Ok(chrome);
    }
    std::fs::create_dir_all(&racine).map_err(|e| erreur(format!("{}: {e}", racine.display())))?;
    let url = format!("https://storage.googleapis.com/chromium-browser-snapshots/Linux_x64/{CHROMIUM_REVISION}/chrome-linux.zip");
    eprintln!("Fari-Navigator : téléchargement de Chromium {CHROMIUM_REVISION} (≈ 150 Mo, une seule fois)…");
    let reponse = crate::web::get(&url).call().map_err(|e| erreur(format!("{url}: {e}")))?;
    // Téléchargé à côté puis renommé : un téléchargement interrompu ne laisse
    // jamais une archive tronquée prise pour bonne.
    let partiel = racine.join(format!("linux-{CHROMIUM_REVISION}.zip.partiel"));
    let archive = racine.join(format!("linux-{CHROMIUM_REVISION}.zip"));
    {
        let mut sortie = BufWriter::new(std::fs::File::create(&partiel).map_err(|e| erreur(format!("{}: {e}", partiel.display())))?);
        std::io::copy(&mut reponse.into_body().into_reader(), &mut sortie).map_err(|e| erreur(e.to_string()))?;
        sortie.flush().map_err(|e| erreur(e.to_string()))?;
    }
    std::fs::rename(&partiel, &archive).map_err(|e| erreur(e.to_string()))?;
    let fichier = std::fs::File::open(&archive).map_err(|e| erreur(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(fichier).map_err(|e| erreur(format!("archive invalide : {e}")))?;
    // `extract` refuse les chemins qui sortiraient du dossier et rétablit les
    // droits Unix (exécutable de chrome compris).
    zip.extract(&dossier).map_err(|e| erreur(format!("décompression : {e}")))?;
    let _ = std::fs::remove_file(&archive);
    if !chrome.is_file() {
        return Err(erreur(format!("{} absent après décompression.", chrome.display())));
    }
    Ok(chrome)
}

/// Lance Chromium et ouvre un premier onglet.
fn launch(line: usize) -> FariResult<(Browser, Arc<Tab>)> {
    let want = chrome_path();
    // Drapeaux utiles en conteneur (Crostini/CI).
    let flags = [OsStr::new("--disable-gpu"), OsStr::new("--disable-dev-shm-usage")];
    let mut builder = LaunchOptions::default_builder();
    builder.headless(headless()).sandbox(false)
        .window_size(Some((1280, 900)))
        .args(flags.to_vec());
    if want == "auto" {
        // Chromium téléchargé et mis en cache par Fari (révision figée). Utile
        // quand le Chromium système est absent ou cassé (ex. Crostini).
        builder.path(Some(chromium_auto(line)?));
    } else {
        builder.path(Some(PathBuf::from(&want)));
    }
    let opts = builder.build()
        .map_err(|e| FariError::at(format!("Configuration du navigateur invalide : {e}"), line))?;
    let browser = Browser::new(opts).map_err(|e| FariError::at(
        format!("Impossible de lancer le navigateur Chromium ({want}) : {e}"), line))?;
    // Réutilise l'onglet que Chromium ouvre lui-même au démarrage (page
    // « nouvel onglet ») au lieu d'en créer un second via `new_tab()` :
    // les deux onglets finissaient dans des fenêtres distinctes à l'écran,
    // Fari pilotant l'une pendant que l'autre (non pilotée) restait visible
    // — `bring_to_front()` n'y changeait rien, ce sont deux fenêtres, pas
    // deux onglets d'une même fenêtre. Avec un seul onglet, la question ne
    // se pose plus.
    let existing = Wait::with_timeout(Duration::from_millis(500))
        .until(|| browser.get_tabs().lock().unwrap().first().cloned());
    let tab = match existing {
        Ok(tab) => tab,
        Err(_) => browser.new_tab().map_err(|e| FariError::at(
            format!("Impossible d'ouvrir un onglet : {e}"), line))?,
    };
    Ok((browser, tab))
}

/// Exécute `f` avec la session (lancement paresseux de Chromium au 1er appel).
fn with_session<T>(line: usize, f: impl FnOnce(&mut Session) -> FariResult<T>) -> FariResult<T> {
    SESSION.with(|cell| {
        let mut guard = cell.lock().unwrap();
        if guard.is_none() {
            let (browser, tab) = launch(line)?;
            *guard = Some(Session {
                browser, tabs: vec![tab], active: 0,
                net_log: Arc::new(Mutex::new(Vec::new())), logging: false,
                rules: Arc::new(Mutex::new(Vec::new())), intercept_on: std::collections::HashSet::new(),
                req_log: Arc::new(Mutex::new(Vec::new())),
                rid_url: Arc::new(Mutex::new(Vec::new())),
                set_cookie_log: Arc::new(Mutex::new(Vec::new())),
                resp_timing: Arc::new(Mutex::new(Vec::new())),
                resp_net: Arc::new(Mutex::new(Vec::new())),
                loading_finished: Arc::new(Mutex::new(Vec::new())),
                resp_log: None,
            });
        }
        f(guard.as_mut().unwrap())
    })
}

/// Exécute `f` avec l'onglet actif.
fn with_tab<T>(line: usize, f: impl FnOnce(&Arc<Tab>) -> FariResult<T>) -> FariResult<T> {
    with_session(line, |s| {
        let tab = s.tabs.get(s.active)
            .ok_or_else(|| FariError::at("Navigateur : aucun onglet actif.", line))?;
        f(tab)
    })
}

// ─── Verbes exposés à Fari ──────────────────────────────────────────────────

/// `visita(url)` — navigue vers l'URL et attend le chargement ; renvoie l'URL finale.
pub fn visita(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let url = arg_str(&args, 0, "visita(url)", line)?;
    with_tab(line, |tab| {
        tab.navigate_to(&url).map_err(|e| FariError::at(
            format!("Navigateur : échec de navigation vers {url} : {e}"), line))?;
        tab.wait_until_navigated().map_err(|e| FariError::at(
            format!("Navigateur : chargement échoué : {e}"), line))?;
        // Reasserte le premier plan une fois la page chargée : l'appel fait
        // au lancement (`launch`) peut être doublé par Chromium qui reprend
        // le focus sur son propre onglet initial pendant le démarrage —
        // constaté en pratique (fenêtre restée sur « Google » malgré le
        // premier appel). Sans effet visible en mode headless.
        let _ = tab.bring_to_front();
        Ok(Value::Str(tab.get_url()))
    })
}

/// `atende(quoi[, ms])` — « cargament »/« chargement » (défaut) attend la fin du
/// chargement ; sinon `quoi` est un sélecteur CSS à voir apparaître (délai `ms`,
/// défaut 10 000 ; lève si dépassé).
pub fn atende(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let quoi = args.first().map(|v| v.to_display()).unwrap_or_else(|| "cargament".to_string());
    with_tab(line, |tab| {
        if quoi == "cargament" || quoi == "chargement" {
            tab.wait_until_navigated().map_err(|e| FariError::at(
                format!("Navigateur : attente de chargement échouée : {e}"), line))?;
        } else {
            let ms = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
            tab.wait_for_element_with_custom_timeout(&quoi, Duration::from_millis(ms))
                .map_err(|_| FariError::at(
                    format!("Navigateur : délai dépassé ({ms} ms) en attendant le sélecteur : {quoi}"), line))?;
        }
        Ok(Value::Bool(true))
    })
}

/// `lit(quoi)` — « titre » → titre, « url » → URL, « texte » → corps ; sinon
/// `quoi` est un sélecteur CSS et renvoie le texte du premier élément (ou nul).
pub fn lit(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let quoi = args.first().map(|v| v.to_display()).unwrap_or_else(|| "titre".to_string());
    with_tab(line, |tab| {
        let out = match quoi.as_str() {
            "titre" | "title" => tab.get_title().map_err(|e|
                FariError::at(format!("Navigateur : {e}"), line))?,
            "url" => tab.get_url(),
            "texte" | "corps" | "body" => tab.find_element("body")
                .ok().and_then(|el| el.get_inner_text().ok()).unwrap_or_default(),
            sel => match tab.find_element(sel) {
                Ok(el) => el.get_inner_text().map_err(|e|
                    FariError::at(format!("Navigateur : {e}"), line))?,
                Err(_) => return Ok(Value::Null), // sélecteur absent → nul
            },
        };
        Ok(Value::Str(out))
    })
}

/// `clic(selecteur)` — clique (événement natif) le premier élément correspondant.
pub fn clic(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "clic(selecteur)", line)?;
    with_tab(line, |tab| {
        let el = tab.find_element(&sel).map_err(|_| FariError::at(
            format!("Navigateur : élément introuvable : {sel}"), line))?;
        el.click().map_err(|e| FariError::at(
            format!("Navigateur : clic échoué sur {sel} : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `escriu(selecteur, texte)` — renseigne le champ ciblé (input/textarea) et
/// déclenche les événements `input`/`change`.
pub fn escriu(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "escriu(selecteur, texte)", line)?;
    let txt = arg_str(&args, 1, "escriu(selecteur, texte)", line)?;
    with_tab(line, |tab| {
        let el = tab.find_element(&sel).map_err(|_| FariError::at(
            format!("Navigateur : élément introuvable : {sel}"), line))?;
        // Effacement préalable + affectation via le setter natif (contourne les
        // setters interceptés par React/Vue…) + dispatch d'événements.
        el.call_js_fn(
            "function(v){ \
               this.focus(); \
               const proto = this instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype \
                           : this instanceof HTMLInputElement    ? HTMLInputElement.prototype : null; \
               const setter = proto && Object.getOwnPropertyDescriptor(proto, 'value') && \
                              Object.getOwnPropertyDescriptor(proto, 'value').set; \
               if (setter) { setter.call(this, ''); setter.call(this, v); } \
               else if ('value' in this) { this.value = ''; this.value = v; } \
               else { this.textContent = v; } \
               this.dispatchEvent(new Event('input',  { bubbles: true })); \
               this.dispatchEvent(new Event('change', { bubbles: true })); return true; }",
            vec![serde_json::Value::String(txt.clone())],
            false,
        ).map_err(|e| FariError::at(
            format!("Navigateur : saisie échouée sur {sel} : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

// ─── Interaction, requêtes et attentes (complétude) ──────────────────────────

/// Évalue une expression JS et renvoie sa valeur (aller-retour JSON), ou `nul`.
fn eval_json(tab: &Arc<Tab>, expr: &str, line: usize) -> FariResult<Value> {
    let r = tab.evaluate(&format!("JSON.stringify(({}))", expr), true).map_err(|e| FariError::at(
        format!("Navigateur : évaluation JS échouée : {e}"), line))?;
    match r.value {
        Some(serde_json::Value::String(s)) =>
            Ok(json_to_value(serde_json::from_str(&s).unwrap_or(serde_json::Value::Null))),
        _ => Ok(Value::Null),
    }
}

/// Construit une expression JS depuis un gabarit en substituant `__SEL__`/`__VAL__`
/// par les littéraux JS correspondants (échappés).
fn js_expr(tmpl: &str, sel: &str, val: Option<&str>) -> String {
    let mut s = tmpl.replace("__SEL__", &js_str(sel));
    if let Some(v) = val { s = s.replace("__VAL__", &js_str(v)); }
    s
}

/// `survoler(selecteur)` — passe la souris sur l'élément (événement `mouseover`).
pub fn survoler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "survoler(selecteur)", line)?;
    with_tab(line, |tab| {
        tab.find_element(&sel).map_err(|_| FariError::at(
            format!("Navigateur : élément introuvable : {sel}"), line))?
            .move_mouse_over().map_err(|e| FariError::at(
                format!("Navigateur : survol de {sel} échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `focaliser(selecteur)` — donne le focus à l'élément.
pub fn focaliser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "focaliser(selecteur)", line)?;
    with_tab(line, |tab| {
        tab.find_element(&sel).map_err(|_| FariError::at(
            format!("Navigateur : élément introuvable : {sel}"), line))?
            .focus().map_err(|e| FariError::at(
                format!("Navigateur : focus sur {sel} échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `choisir(selecteur, valeur)` — sélectionne l'option `valeur` d'un `<select>`
/// (et déclenche `change`). Renvoie `vrai`.
pub fn choisir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "choisir(selecteur, valeur)", line)?;
    let val = arg_str(&args, 1, "choisir(selecteur, valeur)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); if(!e) return false; \
        e.value=__VAL__; e.dispatchEvent(new Event('change',{bubbles:true})); return true;})()",
        &sel, Some(&val));
    with_tab(line, |tab| match eval_json(tab, &code, line)? {
        Value::Bool(true) => Ok(Value::Bool(true)),
        _ => Err(FariError::at(format!("Navigateur : élément introuvable : {sel}"), line)),
    })
}

/// `cocher(selecteur[, etat])` — coche/décoche une case ou un bouton radio (défaut
/// coché) et déclenche `change`. Renvoie `vrai`.
pub fn cocher(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "cocher(selecteur)", line)?;
    let etat = args.get(1).map(|v| v.is_truthy()).unwrap_or(true);
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); if(!e) return false; \
        e.checked=__VAL__; e.dispatchEvent(new Event('change',{bubbles:true})); return true;})()",
        &sel, Some(if etat { "true" } else { "false" }));
    // __VAL__ est un booléen JS, pas une chaîne : on le réinsère sans guillemets.
    let code = code.replace("\"true\"", "true").replace("\"false\"", "false");
    with_tab(line, |tab| match eval_json(tab, &code, line)? {
        Value::Bool(true) => Ok(Value::Bool(true)),
        _ => Err(FariError::at(format!("Navigateur : élément introuvable : {sel}"), line)),
    })
}

/// `soumettre(selecteur)` — soumet le formulaire de l'élément (ou l'élément s'il est
/// un `<form>`). Renvoie `vrai`.
pub fn soumettre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "soumettre(selecteur)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); if(!e) return false; \
        var f=e.form||(e.closest&&e.closest('form'))||(e.tagName==='FORM'?e:null); \
        if(!f) return false; f.submit(); return true;})()", &sel, None);
    with_tab(line, |tab| match eval_json(tab, &code, line)? {
        Value::Bool(true) => Ok(Value::Bool(true)),
        _ => Err(FariError::at(format!("Navigateur : formulaire introuvable pour : {sel}"), line)),
    })
}

/// `touche(nom[, selecteur])` — presse une touche du clavier (« Enter », « Tab »,
/// « Escape », « ArrowDown »…). Si `selecteur` est donné, l'élément est focalisé
/// d'abord. Renvoie `vrai`.
pub fn touche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = arg_str(&args, 0, "touche(nom)", line)?;
    let sel = args.get(1).map(|v| v.to_display()).filter(|s| !s.is_empty());
    with_tab(line, |tab| {
        if let Some(s) = &sel {
            tab.find_element(s).map_err(|_| FariError::at(
                format!("Navigateur : élément introuvable : {s}"), line))?
                .focus().map_err(|e| FariError::at(format!("Navigateur : focus échoué : {e}"), line))?;
        }
        tab.press_key(&nom).map_err(|e| FariError::at(
            format!("Navigateur : touche « {nom} » échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `taper(texte)` — tape `texte` au clavier dans l'élément actuellement focalisé
/// (émet de vraies frappes). Renvoie `vrai`.
pub fn taper(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let texte = arg_str(&args, 0, "taper(texte)", line)?;
    with_tab(line, |tab| {
        tab.type_str(&texte).map_err(|e| FariError::at(
            format!("Navigateur : saisie clavier échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `retour()` — revient à la page précédente de l'historique. Renvoie l'URL.
pub fn retour(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        tab.evaluate("history.back()", false).ok();
        let _ = tab.wait_until_navigated();
        Ok(Value::Str(tab.get_url()))
    })
}

/// `avancer()` — avance à la page suivante de l'historique. Renvoie l'URL.
pub fn avancer(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        tab.evaluate("history.forward()", false).ok();
        let _ = tab.wait_until_navigated();
        Ok(Value::Str(tab.get_url()))
    })
}

/// `recharger([ignorer_cache])` — recharge la page (cache ignoré si `ignorer_cache`).
pub fn recharger(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let ignore = args.first().map(|v| v.is_truthy()).unwrap_or(false);
    with_tab(line, |tab| {
        tab.reload(ignore, None).map_err(|e| FariError::at(
            format!("Navigateur : rechargement échoué : {e}"), line))?;
        Ok(Value::Str(tab.get_url()))
    })
}

/// `existe(selecteur)` — `vrai` si au moins un élément correspond.
pub fn existe(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "existe(selecteur)", line)?;
    let code = js_expr("document.querySelector(__SEL__) !== null", &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `compter(selecteur)` — nombre d'éléments correspondants.
pub fn compter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "compter(selecteur)", line)?;
    let code = js_expr("document.querySelectorAll(__SEL__).length", &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `visible(selecteur)` — `vrai` si l'élément est présent et visible.
pub fn visible(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "visible(selecteur)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); if(!e) return false; \
        var r=e.getBoundingClientRect(); \
        return (e.offsetParent!==null||getComputedStyle(e).position==='fixed') && r.width>0 && r.height>0;})()",
        &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `valeur(selecteur)` — valeur d'un champ (`input`/`select`/`textarea`), ou `nul`.
pub fn valeur(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "valeur(selecteur)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); \
        return (e && e.value!==undefined) ? e.value : null;})()", &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `html(selecteur)` — `outerHTML` du premier élément, ou `nul`.
pub fn html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "html(selecteur)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); return e ? e.outerHTML : null;})()",
        &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `attribut(selecteur, nom)` — valeur d'un attribut, ou `nul`.
pub fn attribut(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "attribut(selecteur, nom)", line)?;
    let nom = arg_str(&args, 1, "attribut(selecteur, nom)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); \
        return e ? e.getAttribute(__VAL__) : null;})()", &sel, Some(&nom));
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `attributs(selecteur)` — dict de tous les attributs du premier élément, ou `nul`.
pub fn attributs(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "attributs(selecteur)", line)?;
    let code = js_expr("(function(){var e=document.querySelector(__SEL__); if(!e) return null; \
        var o={}; for(var i=0;i<e.attributes.length;i++){var a=e.attributes[i]; o[a.name]=a.value;} return o;})()",
        &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// `textes(selecteur)` — liste des textes (`innerText`) de tous les éléments correspondants.
pub fn textes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "textes(selecteur)", line)?;
    let code = js_expr("Array.from(document.querySelectorAll(__SEL__)).map(function(e){return e.innerText;})",
        &sel, None);
    with_tab(line, |tab| eval_json(tab, &code, line))
}

/// Boucle d'attente : évalue `expr` (booléen JS) toutes les 100 ms jusqu'à `vrai`
/// ou `ms` (défaut 10 000).
fn attendre_js(tab: &Arc<Tab>, expr: &str, ms: u64, desc: &str, line: usize) -> FariResult<Value> {
    let deadline = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Ok(Value::Bool(true)) = eval_json(tab, expr, line) { return Ok(Value::Bool(true)); }
        if Instant::now() >= deadline {
            return Err(FariError::at(format!("Navigateur : délai dépassé ({ms} ms), {desc}"), line));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// `atende_url(motif[, ms])` — attend que l'URL courante contienne `motif`.
pub fn atende_url(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = arg_str(&args, 0, "atende_url(motif)", line)?;
    let ms = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
    let code = js_expr("location.href.indexOf(__SEL__) >= 0", &motif, None);
    with_tab(line, |tab| attendre_js(tab, &code, ms, &format!("URL ne contient pas : {motif}"), line))
}

/// `atende_texte(texte[, ms])` — attend que le texte de la page contienne `texte`.
pub fn atende_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let txt = arg_str(&args, 0, "atende_texte(texte)", line)?;
    let ms = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
    let code = js_expr("document.body && document.body.innerText.indexOf(__SEL__) >= 0", &txt, None);
    with_tab(line, |tab| attendre_js(tab, &code, ms, &format!("texte absent : {txt}"), line))
}

/// `atende_absent(selecteur[, ms])` — attend que plus aucun élément ne corresponde.
pub fn atende_absent(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "atende_absent(selecteur)", line)?;
    let ms = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
    let code = js_expr("document.querySelector(__SEL__) === null", &sel, None);
    with_tab(line, |tab| attendre_js(tab, &code, ms, &format!("élément toujours présent : {sel}"), line))
}

/// `dialogue(action[, texte])` — répond au prochain dialogue JS ouvert (`alert`/
/// `confirm`/`prompt`) : `action` « accepter » (défaut, avec `texte` pour un prompt)
/// ou « rejeter ». Renvoie `vrai`.
pub fn dialogue(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let action = args.first().map(|v| v.to_display()).unwrap_or_else(|| "accepter".to_string());
    let texte = args.get(1).map(|v| v.to_display());
    let accepter = !matches!(action.to_lowercase().as_str(),
        "rejeter" | "refuser" | "annuler" | "dismiss" | "cancel" | "non");
    with_tab(line, |tab| {
        let d = tab.get_dialog();
        if accepter {
            d.accept(texte.clone()).map_err(|e| FariError::at(
                format!("Navigateur : acceptation du dialogue échouée : {e}"), line))?;
        } else {
            d.dismiss().map_err(|e| FariError::at(
                format!("Navigateur : rejet du dialogue échoué : {e}"), line))?;
        }
        Ok(Value::Bool(true))
    })
}

/// `captura(chemin[, pleine])` — enregistre une capture d'écran de la page dans
/// `chemin` (PNG, ou JPEG si le chemin finit par `.jpg`/`.jpeg`). Si `pleine` est
/// vrai (ou « complet »/« pleine »/« full »), capture toute la page (pas seulement
/// la zone visible). Renvoie le chemin écrit.
pub fn captura(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let chemin = arg_str(&args, 0, "captura(chemin)", line)?;
    let bas = chemin.to_lowercase();
    let format = if bas.ends_with(".jpg") || bas.ends_with(".jpeg") {
        CaptureScreenshotFormatOption::Jpeg
    } else {
        CaptureScreenshotFormatOption::Png
    };
    let pleine = match args.get(1) {
        Some(Value::Bool(b)) => *b,
        Some(v) => matches!(v.to_display().to_lowercase().as_str(),
            "complet" | "complète" | "complete" | "pleine" | "full" | "vrai"),
        None => false,
    };
    with_tab(line, |tab| {
        // Pleine page : clip aux dimensions du contenu.
        let clip = if pleine {
            let w = eval_num(tab, "document.documentElement.scrollWidth").max(1.0);
            let h = eval_num(tab, "document.documentElement.scrollHeight").max(1.0);
            Some(Viewport { x: 0.0, y: 0.0, width: w, height: h, scale: 1.0 })
        } else {
            None
        };
        let data = tab.capture_screenshot(format, None, clip, true)
            .map_err(|e| FariError::at(format!("Navigateur : capture échouée : {e}"), line))?;
        std::fs::write(&chemin, &data).map_err(|e| FariError::at(
            format!("Navigateur : écriture de la capture '{chemin}' échouée : {e}"), line))?;
        Ok(Value::Str(chemin.clone()))
    })
}

/// `depausa(selecteur, chemin[, chemin2…])` — dépose un ou plusieurs fichiers
/// dans un `<input type="file">` (téléversement). Renvoie `vrai`.
pub fn depausa(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "depausa(selecteur, chemin)", line)?;
    if args.len() < 2 {
        return Err(FariError::at("depausa(selecteur, chemin): au moins un fichier requis.", line));
    }
    let paths: Vec<String> = args[1..].iter().map(|v| v.to_display()).collect();
    with_tab(line, |tab| {
        let el = tab.find_element(&sel).map_err(|_| FariError::at(
            format!("Navigateur : élément introuvable : {sel}"), line))?;
        let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
        el.set_input_files(&refs).map_err(|e| FariError::at(
            format!("Navigateur : dépôt de fichier(s) sur {sel} échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `executa(code)` — évalue une **expression** JavaScript dans la page et renvoie
/// sa valeur (nombre/texte/booléen/liste/dict via un aller-retour JSON), ou `nul`.
pub fn executa(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let code = arg_str(&args, 0, "executa(code)", line)?;
    with_tab(line, |tab| {
        // Aller-retour JSON : gère uniformément primitives, listes et objets
        // (l'API `evaluate` ne renvoie `.value` que pour les primitives).
        let wrapped = format!("JSON.stringify(({code}))");
        let r = tab.evaluate(&wrapped, true).map_err(|e| FariError::at(
            format!("Navigateur : exécution JS échouée : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::String(s)) => {
                let jv = serde_json::from_str(&s).unwrap_or(serde_json::Value::Null);
                Ok(json_to_value(jv))
            }
            _ => Ok(Value::Null),
        }
    })
}

/// `requetes([filtre])` — liste les URL des ressources chargées par la page
/// (Resource Timing API), éventuellement filtrées par sous-chaîne.
pub fn requetes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let filtre = args.first().map(|v| v.to_display());
    with_tab(line, |tab| {
        let r = tab.evaluate(
            "JSON.stringify(performance.getEntriesByType('resource').map(e => e.name))", false)
            .map_err(|e| FariError::at(format!("Navigateur : lecture réseau échouée : {e}"), line))?;
        let urls: Vec<String> = match r.value {
            Some(serde_json::Value::String(s)) => serde_json::from_str(&s).unwrap_or_default(),
            _ => vec![],
        };
        let vals: Vec<Value> = urls.into_iter()
            .filter(|u| filtre.as_ref().map(|f| u.contains(f.as_str())).unwrap_or(true))
            .map(Value::Str)
            .collect();
        Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
    })
}

/// Encode une chaîne Rust en littéral JS (via JSON).
fn js_str(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

// ─── Réseau : interception CDP (observation + modification) ─────────────────

/// Installe l'interception Fetch sur l'onglet **actif**, si ce n'est pas déjà
/// fait sur CET onglet précis (l'interception CDP est par onglet, pas par
/// session — voir le commentaire sur `Session.intercept_on`). L'intercepteur
/// (thread transport) enregistre chaque URL dans `net_log` puis consulte
/// `rules` : la première règle dont le motif matche l'URL décide
/// (bloquer/rediriger/substituer) ; sinon la requête passe inchangée.
fn ensure_interception(s: &mut Session, line: usize) -> FariResult<()> {
    let tab = s.tabs.get(s.active)
        .ok_or_else(|| FariError::at("Navigateur : aucun onglet actif.", line))?;
    let target_id = tab.get_target_id().clone();
    if s.intercept_on.contains(&target_id) { return Ok(()); }
    let log = s.net_log.clone();
    let reqs = s.req_log.clone();
    let rules = s.rules.clone();
    let interceptor: Arc<dyn RequestInterceptor + Send + Sync> = Arc::new(
        move |_t: Arc<Transport>, _s: SessionId, event: RequestPausedEvent| {
            let req = &event.params.request;
            let url = req.url.clone();
            let rid = event.params.request_id.clone();
            if let Ok(mut v) = log.lock() { v.push(url.clone()); }
            if let Ok(mut v) = reqs.lock() {
                v.push((req.method.clone(), url.clone(), entetes_paires(&req.headers.0)));
            }
            if let Ok(rs) = rules.lock() {
                for r in rs.iter() {
                    match r {
                        Regle::Bloquer(m) if url.contains(m) =>
                            return RequestPausedDecision::Fail(FailRequest {
                                request_id: rid.clone(),
                                error_reason: ErrorReason::BlockedByClient,
                            }),
                        Regle::Rediriger(m, to) if url.contains(m) =>
                            return RequestPausedDecision::Continue(Some(ContinueRequest {
                                request_id: rid.clone(), url: Some(to.clone()),
                                method: None, post_data: None, headers: None,
                                intercept_response: None,
                            })),
                        Regle::Substituer(m, corps, mime) if url.contains(m) =>
                            return RequestPausedDecision::Fulfill(FulfillRequest {
                                request_id: rid.clone(), response_code: 200,
                                response_headers: Some(vec![HeaderEntry {
                                    name: "Content-Type".to_string(), value: mime.clone(),
                                }]),
                                binary_response_headers: None,
                                body: Some(base64::engine::general_purpose::STANDARD
                                    .encode(corps.as_bytes())),
                                response_phrase: None,
                            }),
                        _ => {}
                    }
                }
            }
            RequestPausedDecision::Continue(None)
        });
    tab.enable_request_interception(interceptor).map_err(|e| FariError::at(
        format!("Navigateur : interception réseau échouée : {e}"), line))?;
    // `Some(true)` : gérer aussi les défis d'authentification HTTP (`Fetch.authRequired`),
    // que la crate route vers le gestionnaire posé par `tab.authenticate(...)`.
    tab.enable_fetch(None, Some(true)).map_err(|e| FariError::at(
        format!("Navigateur : activation de Fetch échouée : {e}"), line))?;
    s.intercept_on.insert(target_id);
    Ok(())
}

/// Ajoute une règle d'interception (installe l'interception au besoin).
fn ajouter_regle(line: usize, regle: Regle) -> FariResult<Value> {
    with_session(line, |s| {
        ensure_interception(s, line)?;
        if let Ok(mut rs) = s.rules.lock() { rs.push(regle); }
        Ok(Value::Bool(true))
    })
}

/// `reseau_ecouter()` — démarre l'observation des requêtes réseau (interception CDP
/// Fetch). Les requêtes continuent normalement ; leurs URL sont enregistrées.
pub fn reseau_ecouter(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_session(line, |s| {
        ensure_interception(s, line)?;
        if let Ok(mut v) = s.net_log.lock() { v.clear(); }
        if let Ok(mut v) = s.req_log.lock() { v.clear(); }
        s.logging = true;
        Ok(Value::Bool(true))
    })
}

/// `bloquer(motif)` — avorte toute requête dont l'URL contient `motif`.
pub fn bloquer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = arg_str(&args, 0, "bloquer(motif)", line)?;
    ajouter_regle(line, Regle::Bloquer(motif))
}

/// `rediriger(motif, url)` — redirige toute requête dont l'URL contient `motif`
/// vers `url`.
pub fn rediriger(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = arg_str(&args, 0, "rediriger(motif, url)", line)?;
    let url = arg_str(&args, 1, "rediriger(motif, url)", line)?;
    ajouter_regle(line, Regle::Rediriger(motif, url))
}

/// `substituer(motif, corps[, type])` — répond directement aux requêtes dont l'URL
/// contient `motif` avec `corps` (type MIME `type`, défaut `text/html`).
pub fn substituer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = arg_str(&args, 0, "substituer(motif, corps)", line)?;
    let corps = arg_str(&args, 1, "substituer(motif, corps)", line)?;
    let mime = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| "text/html".to_string());
    ajouter_regle(line, Regle::Substituer(motif, corps, mime))
}

/// `authentifier(utilisateur, motdepasse)` — fournit des identifiants aux défis
/// d'**authentification HTTP** (Basic/Digest) via CDP (`Fetch.authRequired` →
/// `continueWithAuth`). Valable pour les requêtes suivantes. Renvoie `vrai`.
pub fn authentifier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let utilisateur = arg_str(&args, 0, "authentifier(utilisateur, motdepasse)", line)?;
    let motdepasse = arg_str(&args, 1, "authentifier(utilisateur, motdepasse)", line)?;
    with_session(line, |s| {
        // L'interception Fetch (avec gestion d'auth) doit être active.
        ensure_interception(s, line)?;
        let tab = s.tabs.get(s.active)
            .ok_or_else(|| FariError::at("Navigateur : aucun onglet actif.", line))?;
        tab.authenticate(Some(utilisateur.clone()), Some(motdepasse.clone())).map_err(|e| FariError::at(
            format!("Navigateur : authentification échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `atende_requete(motif[, ms])` — attend qu'une requête réseau dont l'URL contient
/// `motif` soit observée (après `reseau_ecouter()`), jusqu'à `ms` (défaut 10 000).
/// Renvoie l'URL correspondante, ou lève si le délai est dépassé.
pub fn atende_requete(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = arg_str(&args, 0, "atende_requete(motif)", line)?;
    let ms = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
    let log = with_session(line, |s| {
        if !s.logging {
            return Err(FariError::at("atende_requete: appelez d'abord reseau_ecouter().", line));
        }
        Ok(s.net_log.clone())
    })?;
    let deadline = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Ok(v) = log.lock() {
            if let Some(u) = v.iter().find(|u| u.contains(&motif)) {
                return Ok(Value::Str(u.clone()));
            }
        }
        if Instant::now() >= deadline {
            return Err(FariError::at(
                format!("Navigateur : délai dépassé ({ms} ms), aucune requête ne contient : {motif}"), line));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Construit le dict Fari d'une réponse capturée.
fn resp_dict(r: &CapturedResp) -> Value {
    let (url, statut, mime, corps, b64, entetes, _timings, _capture) = r;
    let mut m = IndexMap::new();
    m.insert("url".to_string(), Value::Str(url.clone()));
    m.insert("statut".to_string(), Value::Int(*statut as i64));
    m.insert("type".to_string(), Value::Str(mime.clone()));
    m.insert("corps".to_string(), Value::Str(corps.clone()));
    m.insert("base64".to_string(), Value::Bool(*b64));
    let mut he = IndexMap::new();
    for (k, v) in entetes { he.insert(k.clone(), Value::Str(v.clone())); }
    m.insert("entetes".to_string(), Value::Dict(FariDict(Arc::new(Mutex::new(he)))));
    Value::Dict(FariDict(Arc::new(Mutex::new(m))))
}

/// `reponse_ecouter([motif])` — capture les **réponses** réseau (url, statut, type,
/// corps). Si `motif` est fourni, ne garde que les URL le contenant. Le corps est
/// récupéré via `Network.getResponseBody`.
pub fn reponse_ecouter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = args.first().map(|v| v.to_display()).filter(|m| !m.is_empty());
    with_session(line, |s| {
        let log = Arc::new(Mutex::new(Vec::<CapturedResp>::new()));
        let log_bg = log.clone();
        let tab = s.tabs.get(s.active)
            .ok_or_else(|| FariError::at("Navigateur : aucun onglet actif.", line))?;
        // Handler exécuté sur le thread transport à la fin du chargement de chaque
        // réponse ; `fetch_body` récupère le corps de façon synchrone (le thread
        // listener route la réponse, donc pas d'interblocage).
        let handler: ResponseHandler = Box::new(move |params, fetch_body| {
            let url = params.response.url.clone();
            if let Some(m) = &motif {
                if !url.contains(m.as_str()) { return; }
            }
            let (corps, b64) = match fetch_body() {
                Ok(b) => (b.body, b.base_64_encoded),
                Err(_) => (String::new(), false),
            };
            let entetes = entetes_paires(&params.response.headers.0);
            let timings = timings_har(&params.response.timing);
            if let Ok(mut v) = log_bg.lock() {
                v.push((url, params.response.status, params.response.mime_type.clone(),
                        corps, b64, entetes, timings, epoch_ms()));
            }
        });
        tab.register_response_handling("fari", handler).map_err(|e| FariError::at(
            format!("Navigateur : capture des réponses échouée : {e}"), line))?;
        // Les cookies de réponse (`Set-Cookie`) ne figurent que dans l'event
        // `responseReceivedExtraInfo` ; `responseReceived` donne le lien requestId↔url.
        let ru = s.rid_url.clone();
        let sc = s.set_cookie_log.clone();
        let rt = s.resp_timing.clone();
        let rn = s.resp_net.clone();
        let lf = s.loading_finished.clone();
        let cookie_listener: Arc<dyn EventListener<Event> + Send + Sync> = Arc::new(move |ev: &Event| {
            match ev {
                Event::NetworkResponseReceived(e) => {
                    let rid = e.params.request_id.clone();
                    let r = &e.params.response;
                    if let Ok(mut v) = ru.lock() { v.push((rid.clone(), r.url.clone())); }
                    // Base de temps pour la phase `receive` (requestTime + receiveHeadersEnd).
                    if let Some(t) = &r.timing {
                        if let Ok(mut v) = rt.lock() {
                            v.push((rid.clone(), t.request_time, t.receive_headers_end));
                        }
                    }
                    // Adresse serveur + identifiant de connexion.
                    if let Ok(mut v) = rn.lock() {
                        v.push((rid, r.remote_ip_address.clone().unwrap_or_default(),
                                format!("{}", r.connection_id as i64)));
                    }
                }
                Event::NetworkResponseReceivedExtraInfo(e) => {
                    let cookies = set_cookies_depuis_entetes(&entetes_paires(&e.params.headers.0));
                    if !cookies.is_empty() {
                        if let Ok(mut v) = sc.lock() { v.push((e.params.request_id.clone(), cookies)); }
                    }
                }
                Event::NetworkLoadingFinished(e) => {
                    if let Ok(mut v) = lf.lock() { v.push((e.params.request_id.clone(), e.params.timestamp)); }
                }
                _ => {}
            }
        });
        tab.add_event_listener(cookie_listener).map_err(|e| FariError::at(
            format!("Navigateur : écoute des cookies de réponse échouée : {e}"), line))?;
        s.resp_log = Some(log);
        Ok(Value::Bool(true))
    })
}

/// `atende_reponse(motif[, ms])` — attend une réponse dont l'URL contient `motif`
/// (après `reponse_ecouter()`), jusqu'à `ms` (défaut 10 000). Renvoie un dict
/// `{url, statut, type, corps, base64}`, ou lève si délai dépassé.
pub fn atende_reponse(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = arg_str(&args, 0, "atende_reponse(motif)", line)?;
    let ms = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
    let log = with_session(line, |s| s.resp_log.clone()
        .ok_or_else(|| FariError::at("atende_reponse: appelez d'abord reponse_ecouter().", line)))?;
    let deadline = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Ok(v) = log.lock() {
            if let Some(r) = v.iter().find(|(u, ..)| u.contains(&motif)) {
                return Ok(resp_dict(r));
            }
        }
        if Instant::now() >= deadline {
            return Err(FariError::at(
                format!("Navigateur : délai dépassé ({ms} ms), aucune réponse ne contient : {motif}"), line));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `reponses([motif])` — liste des réponses capturées (dicts), filtrées par sous-chaîne.
pub fn reponses(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let motif = args.first().map(|v| v.to_display());
    let log = with_session(line, |s| s.resp_log.clone()
        .ok_or_else(|| FariError::at("reponses: appelez d'abord reponse_ecouter().", line)))?;
    let guard = log.lock().map_err(|_| FariError::at("Navigateur : verrou des réponses corrompu.", line))?;
    let vals: Vec<Value> = guard.iter()
        .filter(|(u, ..)| motif.as_ref().map(|m| u.contains(m.as_str())).unwrap_or(true))
        .map(resp_dict)
        .collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
}

/// Sérialise des en-têtes (paires) au format HAR (`[{name, value}]`).
fn har_headers(paires: &[(String, String)]) -> serde_json::Value {
    serde_json::Value::Array(paires.iter()
        .map(|(n, v)| serde_json::json!({ "name": n, "value": v }))
        .collect())
}

/// Cookies de requête depuis l'en-tête `Cookie` (`a=1; b=2`).
fn cookies_requete(entetes: &[(String, String)]) -> serde_json::Value {
    let brut = entetes.iter().find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        .map(|(_, v)| v.clone()).unwrap_or_default();
    let liste: Vec<serde_json::Value> = brut.split(';').filter_map(|p| {
        let p = p.trim();
        p.split_once('=').map(|(n, v)| serde_json::json!({ "name": n, "value": v }))
    }).collect();
    serde_json::Value::Array(liste)
}

/// Cookies de réponse depuis l'en-tête `Set-Cookie` (multiple → joints par `\n`).
fn cookies_reponse(entetes: &[(String, String)]) -> serde_json::Value {
    let brut = entetes.iter().find(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
        .map(|(_, v)| v.clone()).unwrap_or_default();
    let liste: Vec<serde_json::Value> = brut.split('\n').filter_map(|ligne| {
        // Premier segment « nom=valeur », le reste = attributs (ignorés ici).
        ligne.split(';').next().and_then(|nv| nv.trim().split_once('='))
            .map(|(n, v)| serde_json::json!({ "name": n, "value": v }))
    }).collect();
    serde_json::Value::Array(liste)
}

/// `har(chemin)` — écrit le trafic réseau capturé dans un fichier **HAR 1.2** (HTTP
/// Archive, importable dans les DevTools ou des analyseurs). Chaque réponse (après
/// `reponse_ecouter()`) est **corrélée** à sa requête (après `reseau_ecouter()`) par
/// URL → méthode, en-têtes et cookies des deux côtés, plus les **minutages réels**
/// (`ResourceTiming` : dns/connect/ssl/send/wait). Renvoie le chemin écrit.
pub fn har(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let chemin = arg_str(&args, 0, "har(chemin)", line)?;
    let (resp, req, rid_url, setck, rtim, lfin, rnet) = with_session(line, |s| {
        let resp = s.resp_log.clone()
            .ok_or_else(|| FariError::at("har: appelez d'abord reponse_ecouter().", line))?;
        Ok((resp, s.req_log.clone(), s.rid_url.clone(), s.set_cookie_log.clone(),
            s.resp_timing.clone(), s.loading_finished.clone(), s.resp_net.clone()))
    })?;
    let resp = resp.lock().map_err(|_| FariError::at("Navigateur : verrou des réponses corrompu.", line))?;
    // Requêtes / correspondances requestId↔url, consommées à mesure qu'on apparie.
    let mut reqs = req.lock().map(|g| g.clone()).unwrap_or_default();
    let mut rids = rid_url.lock().map(|g| g.clone()).unwrap_or_default();
    let setck = setck.lock().map(|g| g.clone()).unwrap_or_default();
    let rtim = rtim.lock().map(|g| g.clone()).unwrap_or_default();
    let lfin = lfin.lock().map(|g| g.clone()).unwrap_or_default();
    let rnet = rnet.lock().map(|g| g.clone()).unwrap_or_default();
    let mut entries = Vec::new();
    let mut pages: Vec<serde_json::Value> = Vec::new();
    // Une page HAR par document HTML (regroupement des sous-ressources).
    let mut page_ref: Option<String> = None;
    for (url, statut, mime, corps, b64, entetes, tim, capture_ms) in resp.iter() {
        let taille = corps.len() as i64;
        let mut content = serde_json::json!({ "size": taille, "mimeType": mime, "text": corps });
        if *b64 { content["encoding"] = serde_json::Value::String("base64".to_string()); }
        // Apparie la 1re requête observée de même URL (puis la retire).
        let (methode, req_entetes) = match reqs.iter().position(|(_, u, _)| u == url) {
            Some(i) => { let (m, _, h) = reqs.remove(i); (m, h) }
            None => ("GET".to_string(), Vec::new()),
        };
        // Corrèle l'entrée à son requestId (via l'URL), pour cookies + phase `receive`.
        let rid = rids.iter().position(|(_, u)| u == url).map(|i| rids.remove(i).0);
        // Cookies de réponse : via `responseReceivedExtraInfo`, sinon en-têtes standard.
        let resp_cookies = rid.as_ref()
            .and_then(|r| setck.iter().find(|(id, _)| id == r).map(|(_, c)| c.clone()))
            .filter(|c| !c.is_empty())
            .map(|c| har_headers(&c))
            .unwrap_or_else(|| cookies_reponse(entetes));
        // Phase `receive` : (loadingFinished − requestTime)·1000 − receiveHeadersEnd.
        let receive = rid.as_ref().and_then(|r| {
            let (_, rq, rhe) = rtim.iter().find(|(id, ..)| id == r)?;
            let (_, fin) = lfin.iter().find(|(id, _)| id == r)?;
            Some(((fin - rq) * 1000.0 - rhe).max(0.0))
        }).unwrap_or(0.0);
        // Adresse serveur + connexion (via requestId).
        let (ip, conn) = rid.as_ref()
            .and_then(|r| rnet.iter().find(|(id, ..)| id == r))
            .map(|(_, ip, c)| (ip.clone(), c.clone()))
            .unwrap_or_default();
        // Minutages : total = somme des phases ≥ 0 (ssl exclu car inclus dans connect).
        let [blocked, dns, connect, ssl, send, wait] = *tim;
        let total: f64 = [blocked, dns, connect, send, wait].iter().filter(|x| **x >= 0.0).sum::<f64>() + receive;
        let started = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(capture_ms - total as i64)
            .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
            .unwrap_or_else(|| "1970-01-01T00:00:00.000Z".to_string());
        // Nouvelle page à chaque document HTML (et pour la toute 1re entrée).
        if mime.contains("html") || page_ref.is_none() {
            let id = format!("page_{}", pages.len() + 1);
            pages.push(serde_json::json!({
                "id": id, "startedDateTime": started, "title": url,
                "pageTimings": { "onContentLoad": -1.0, "onLoad": -1.0 },
            }));
            page_ref = Some(id);
        }
        entries.push(serde_json::json!({
            "pageref": page_ref.clone().unwrap(),
            "startedDateTime": started,
            "time": if total > 0.0 { total } else { -1.0 },
            "serverIPAddress": ip,
            "connection": conn,
            "request": { "method": methode, "url": url, "httpVersion": "HTTP/1.1",
                "headers": har_headers(&req_entetes), "queryString": [],
                "cookies": cookies_requete(&req_entetes), "headersSize": -1, "bodySize": 0 },
            "response": { "status": statut, "statusText": "", "httpVersion": "HTTP/1.1",
                "headers": har_headers(entetes), "cookies": resp_cookies,
                "content": content, "redirectURL": "", "headersSize": -1, "bodySize": taille },
            "cache": {},
            "timings": { "blocked": blocked, "dns": dns, "connect": connect, "ssl": ssl,
                "send": send.max(0.0), "wait": wait.max(0.0), "receive": receive },
        }));
    }
    let har = serde_json::json!({
        "log": {
            "version": "1.2",
            "creator": { "name": "Fari-Navigator", "version": "2.14" },
            "pages": pages,
            "entries": entries,
        }
    });
    let texte = serde_json::to_string_pretty(&har).map_err(|e| FariError::at(
        format!("Navigateur : sérialisation HAR échouée : {e}"), line))?;
    std::fs::write(&chemin, texte).map_err(|e| FariError::at(
        format!("Navigateur : écriture du HAR '{chemin}' échouée : {e}"), line))?;
    Ok(Value::Str(chemin))
}

// ─── Cookies ────────────────────────────────────────────────────────────────

/// `cookies()` — liste des cookies (dicts `{nom, valor, domeni}`).
pub fn cookies(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        let cs = tab.get_cookies().map_err(|e| FariError::at(
            format!("Navigateur : lecture des cookies échouée : {e}"), line))?;
        let vals: Vec<Value> = cs.into_iter().map(|c| {
            let mut m = IndexMap::new();
            m.insert("nom".to_string(), Value::Str(c.name));
            m.insert("valor".to_string(), Value::Str(c.value));
            m.insert("domeni".to_string(), Value::Str(c.domain));
            Value::Dict(FariDict(Arc::new(Mutex::new(m))))
        }).collect();
        Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
    })
}

/// `cookie(nom)` — valeur du cookie `nom`, ou `nul`.
pub fn cookie(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = arg_str(&args, 0, "cookie(nom)", line)?;
    with_tab(line, |tab| {
        let cs = tab.get_cookies().map_err(|e| FariError::at(
            format!("Navigateur : lecture des cookies échouée : {e}"), line))?;
        Ok(cs.into_iter().find(|c| c.name == nom)
            .map(|c| Value::Str(c.value)).unwrap_or(Value::Null))
    })
}

/// `cookie_mettre(nom, valor)` — définit un cookie sur l'URL courante.
pub fn cookie_mettre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = arg_str(&args, 0, "cookie_mettre(nom, valor)", line)?;
    let valor = arg_str(&args, 1, "cookie_mettre(nom, valor)", line)?;
    with_tab(line, |tab| {
        let url = tab.get_url();
        let param = CookieParam {
            name: nom, value: valor, url: Some(url),
            domain: None, path: None, secure: None, http_only: None, same_site: None,
            expires: None, priority: None, same_party: None, source_scheme: None, source_port: None,
            partition_key: None,
        };
        tab.set_cookies(vec![param]).map_err(|e| FariError::at(
            format!("Navigateur : écriture du cookie échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

// ─── localStorage ───────────────────────────────────────────────────────────

/// `stockage(cle)` — lit `localStorage[cle]` (ou `nul`).
pub fn stockage(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let cle = arg_str(&args, 0, "stockage(cle)", line)?;
    with_tab(line, |tab| {
        let r = tab.evaluate(&format!("localStorage.getItem({})", js_str(&cle)), false)
            .map_err(|e| FariError::at(format!("Navigateur : lecture localStorage échouée : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::String(s)) => Ok(Value::Str(s)),
            _ => Ok(Value::Null),
        }
    })
}

/// `stockage_mettre(cle, valor)` — écrit `localStorage[cle] = valor`.
pub fn stockage_mettre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let cle = arg_str(&args, 0, "stockage_mettre(cle, valor)", line)?;
    let valor = arg_str(&args, 1, "stockage_mettre(cle, valor)", line)?;
    with_tab(line, |tab| {
        tab.evaluate(&format!("localStorage.setItem({}, {})", js_str(&cle), js_str(&valor)), false)
            .map_err(|e| FariError::at(format!("Navigateur : écriture localStorage échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

// ─── Défilement ─────────────────────────────────────────────────────────────

/// `defiler(x, y)` — fait défiler la fenêtre jusqu'à (x, y).
pub fn defiler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let x = args.first().and_then(|v| v.to_int()).unwrap_or(0);
    let y = args.get(1).and_then(|v| v.to_int()).unwrap_or(0);
    with_tab(line, |tab| {
        tab.evaluate(&format!("window.scrollTo({x}, {y})"), false)
            .map_err(|e| FariError::at(format!("Navigateur : défilement échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `defiler_vers(selecteur)` — fait défiler jusqu'à l'élément (scrollIntoView).
pub fn defiler_vers(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "defiler_vers(selecteur)", line)?;
    with_tab(line, |tab| {
        let el = tab.find_element(&sel).map_err(|_| FariError::at(
            format!("Navigateur : élément introuvable : {sel}"), line))?;
        el.scroll_into_view().map_err(|e| FariError::at(
            format!("Navigateur : défilement vers {sel} échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

// ─── Impression PDF ─────────────────────────────────────────────────────────

/// Dimensions (largeur, hauteur) en pouces d'un format papier normalisé.
fn format_papier(nom: &str) -> Option<(f64, f64)> {
    Some(match nom.trim().to_lowercase().as_str() {
        "a3" => (11.69, 16.54),
        "a4" => (8.27, 11.69),
        "a5" => (5.83, 8.27),
        "letter" | "lettre" => (8.5, 11.0),
        "legal" => (8.5, 14.0),
        "tabloid" => (11.0, 17.0),
        _ => return None,
    })
}

/// Construit les options d'impression à partir du 2e argument de `pdf` : soit un
/// booléen/mot (paysage), soit un **dict** `{paysage, format, marge[_haut/bas/…],
/// echelle, arriere_plan}`.
fn options_pdf(arg: Option<&Value>, line: usize) -> FariResult<PrintToPdfOptions> {
    let mut o = PrintToPdfOptions {
        landscape: Some(false), print_background: Some(true), ..Default::default()
    };
    match arg {
        None => {}
        Some(Value::Bool(b)) => o.landscape = Some(*b),
        Some(Value::Dict(d)) => {
            let m = d.0.lock().unwrap();
            if let Some(v) = m.get("paysage") { o.landscape = Some(v.is_truthy()); }
            if let Some(v) = m.get("arriere_plan") { o.print_background = Some(v.is_truthy()); }
            if let Some(v) = m.get("echelle").and_then(|v| v.to_number()) { o.scale = Some(v); }
            // En-tête/pied de page : gabarits HTML (classes CDP `.title`, `.url`,
            // `.pageNumber`, `.totalPages`, `.date`). Requiert display_header_footer.
            if let Some(v) = m.get("entete") {
                o.header_template = Some(v.to_display()); o.display_header_footer = Some(true);
            }
            if let Some(v) = m.get("pied") {
                o.footer_template = Some(v.to_display()); o.display_header_footer = Some(true);
            }
            if let Some(v) = m.get("format") {
                let nom = v.to_display();
                let (w, h) = format_papier(&nom).ok_or_else(|| FariError::at(
                    format!("pdf: format papier inconnu « {nom} » (A3, A4, A5, Letter, Legal, Tabloid)."), line))?;
                o.paper_width = Some(w); o.paper_height = Some(h);
            }
            let marge = m.get("marge").and_then(|v| v.to_number());
            o.margin_top    = m.get("marge_haut").and_then(|v| v.to_number()).or(marge);
            o.margin_bottom = m.get("marge_bas").and_then(|v| v.to_number()).or(marge);
            o.margin_left   = m.get("marge_gauche").and_then(|v| v.to_number()).or(marge);
            o.margin_right  = m.get("marge_droite").and_then(|v| v.to_number()).or(marge);
        }
        Some(v) => o.landscape = Some(matches!(v.to_display().to_lowercase().as_str(),
            "paysage" | "landscape" | "vrai" | "horizontal")),
    }
    Ok(o)
}

/// `pdf(chemin[, options])` — imprime la page courante en PDF (CDP `Page.printToPDF`)
/// et l'écrit dans `chemin`. `options` : soit `vrai` (paysage), soit un dict
/// `{paysage, format:"A4", marge:0.4, marge_haut:…, echelle:1, arriere_plan:vrai}`
/// (marges en pouces). Arrière-plans rendus par défaut. **Nécessite le mode sans
/// fenêtre** (headless) : Chromium ne sait imprimer qu'ainsi. Renvoie le chemin écrit.
pub fn pdf(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let chemin = arg_str(&args, 0, "pdf(chemin)", line)?;
    let opts = options_pdf(args.get(1), line)?;
    if !headless() {
        return Err(FariError::at(
            "pdf: l'impression PDF exige le mode sans fenêtre (FARI_NAVIGATOR_HEADLESS≠0).", line));
    }
    with_tab(line, |tab| {
        let data = tab.print_to_pdf(Some(opts)).map_err(|e| FariError::at(
            format!("Navigateur : impression PDF échouée : {e}"), line))?;
        std::fs::write(&chemin, &data).map_err(|e| FariError::at(
            format!("Navigateur : écriture du PDF '{chemin}' échouée : {e}"), line))?;
        Ok(Value::Str(chemin.clone()))
    })
}

// ─── Géolocalisation & permissions ──────────────────────────────────────────

/// `geolocaliser(lat, lng[, precision])` — force la position renvoyée par l'API
/// Geolocation de la page (CDP `Emulation.setGeolocationOverride`). `precision`
/// en mètres (défaut 1). Accordez d'abord l'accès via
/// `permetre("geolocalisation")`, sinon la page reçoit un refus. Renvoie `vrai`.
pub fn geolocaliser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lat = args.first().and_then(|v| v.to_number())
        .ok_or_else(|| FariError::at("geolocaliser(lat, lng): latitude requise.", line))?;
    let lng = args.get(1).and_then(|v| v.to_number())
        .ok_or_else(|| FariError::at("geolocaliser(lat, lng): longitude requise.", line))?;
    let precision = args.get(2).and_then(|v| v.to_number()).unwrap_or(1.0);
    with_tab(line, |tab| {
        tab.call_method(Emulation::SetGeolocationOverride {
            latitude: Some(lat), longitude: Some(lng), accuracy: Some(precision),
            altitude: None, altitude_accuracy: None, heading: None, speed: None,
        }).map_err(|e| FariError::at(
            format!("Navigateur : géolocalisation échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// Traduit un nom de permission (français/générique) en `PermissionType` CDP.
fn permission_type(nom: &str) -> Option<PermissionType> {
    Some(match nom.trim().to_lowercase().as_str() {
        "geolocalisation" | "géolocalisation" | "geolocation" | "position" | "localisation"
            => PermissionType::Geolocation,
        "camera" | "camèra" | "caméra" | "video" | "vidéo"
            => PermissionType::VideoCapture,
        "micro" | "microphone" | "audio"
            => PermissionType::AudioCapture,
        "notifications" | "notification"
            => PermissionType::Notifications,
        "presse-papier" | "presse-papiers" | "pressepapier" | "clipboard"
            => PermissionType::ClipboardReadWrite,
        "midi" => PermissionType::Midi,
        "capteurs" | "sensors" => PermissionType::Sensors,
        _ => return None,
    })
}

/// `permetre(nom[, nom2…])` — accorde une ou plusieurs permissions à la page
/// (CDP `Browser.grantPermissions`), pour toutes les origines du contexte.
/// Noms reconnus : « geolocalisation », « camera », « micro », « notifications »,
/// « presse-papier », « midi », « capteurs ». Renvoie `vrai`.
pub fn permetre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if args.is_empty() {
        return Err(FariError::at("permetre(nom): au moins une permission requise.", line));
    }
    let mut perms = Vec::with_capacity(args.len());
    for a in &args {
        let nom = a.to_display();
        perms.push(permission_type(&nom).ok_or_else(|| FariError::at(
            format!("permetre: permission inconnue « {nom} » (geolocalisation, camera, micro, \
                     notifications, presse-papier, midi, capteurs)."), line))?);
    }
    with_tab(line, |tab| {
        tab.call_method(GrantPermissions {
            permissions: perms.clone(), origin: None, browser_context_id: None,
        }).map_err(|e| FariError::at(
            format!("Navigateur : octroi de permission échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

// ─── Émulation d'appareil ────────────────────────────────────────────────────

/// User-agents utilisés par les presets et le mode `mobile`.
const UA_MOBILE: &str = "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36";
const UA_IOS: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) \
    AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";
const UA_IPAD: &str = "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) \
    AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";
const UA_ANDROID: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36";

/// Un profil d'appareil : viewport, densité de pixels, tactile/mobile, user-agent.
struct Appareil { largeur: u32, hauteur: u32, echelle: f64, mobile: bool, ua: &'static str }

/// Preset d'appareil nommé (sous-chaîne insensible à la casse), ou `None`.
/// Les variantes les plus spécifiques sont testées avant les génériques.
fn preset_appareil(nom: &str) -> Option<Appareil> {
    let n = nom.trim().to_lowercase();
    Some(if n.contains("pro max") || n.contains("15 pro") || n.contains("14 pro") {
        Appareil { largeur: 430, hauteur: 932, echelle: 3.0, mobile: true, ua: UA_IOS }
    } else if n.contains("iphone se") {
        Appareil { largeur: 375, hauteur: 667, echelle: 2.0, mobile: true, ua: UA_IOS }
    } else if n.contains("iphone") {
        Appareil { largeur: 393, hauteur: 852, echelle: 3.0, mobile: true, ua: UA_IOS }
    } else if n.contains("ipad pro") {
        Appareil { largeur: 1024, hauteur: 1366, echelle: 2.0, mobile: true, ua: UA_IPAD }
    } else if n.contains("ipad mini") {
        Appareil { largeur: 768, hauteur: 1024, echelle: 2.0, mobile: true, ua: UA_IPAD }
    } else if n.contains("ipad") {
        Appareil { largeur: 820, hauteur: 1180, echelle: 2.0, mobile: true, ua: UA_IPAD }
    } else if n.contains("pixel") {
        Appareil { largeur: 412, hauteur: 915, echelle: 2.625, mobile: true, ua: UA_ANDROID }
    } else if n.contains("galaxy") {
        Appareil { largeur: 360, hauteur: 780, echelle: 3.0, mobile: true, ua: UA_ANDROID }
    } else if n.contains("nexus") {
        Appareil { largeur: 360, hauteur: 640, echelle: 3.0, mobile: true, ua: UA_ANDROID }
    } else if n.contains("surface") {
        Appareil { largeur: 912, hauteur: 1368, echelle: 2.0, mobile: true, ua: UA_ANDROID }
    } else if n.contains("bureau") || n.contains("desktop") || n.contains("ordinateur") {
        Appareil { largeur: 1280, hauteur: 800, echelle: 1.0, mobile: false, ua: UA_MOBILE }
    } else {
        return None;
    })
}

/// Applique un profil d'émulation à l'onglet (métriques + tactile + UA si mobile).
fn appliquer_emulation(tab: &Arc<Tab>, a: &Appareil, line: usize) -> FariResult<Value> {
    tab.call_method(Emulation::SetDeviceMetricsOverride {
        width: a.largeur, height: a.hauteur,
        device_scale_factor: a.echelle, mobile: a.mobile,
        scale: None, screen_width: None, screen_height: None,
        position_x: None, position_y: None, dont_set_visible_size: None,
        screen_orientation: None, viewport: None, display_feature: None,
        device_posture: None,
    }).map_err(|e| FariError::at(format!("Navigateur : émulation d'appareil échouée : {e}"), line))?;
    tab.call_method(Emulation::SetTouchEmulationEnabled {
        enabled: a.mobile, max_touch_points: if a.mobile { Some(5) } else { None },
    }).map_err(|e| FariError::at(format!("Navigateur : émulation tactile échouée : {e}"), line))?;
    if a.mobile {
        tab.call_method(Emulation::SetUserAgentOverride {
            user_agent: a.ua.to_string(), accept_language: None, platform: None, user_agent_metadata: None,
        }).map_err(|e| FariError::at(format!("Navigateur : user-agent mobile échoué : {e}"), line))?;
    }
    Ok(Value::Bool(true))
}

/// `emuler(appareil)` ou `emuler(largeur, hauteur[, mobile[, echelle]])` — émule un
/// appareil (CDP `Emulation.setDeviceMetricsOverride`). Forme **preset** : un nom
/// (« iPhone 15 », « iPhone SE », « iPad », « Pixel », « Galaxy », « Bureau ») fixe
/// taille + densité + tactile + user-agent. Forme **manuelle** : dimensions ; `mobile`
/// active tactile + UA mobile ; `echelle` = densité de pixels (défaut 3 mobile, 1 sinon).
pub fn emuler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Preset nommé si le 1er argument est un texte non numérique.
    if let Some(v) = args.first() {
        let s = v.to_display();
        if s.trim().parse::<f64>().is_err() {
            let bas = s.to_lowercase();
            let paysage = bas.contains("paysage") || bas.contains("landscape") || bas.contains("horizontal");
            let mut a = preset_appareil(&s).ok_or_else(|| FariError::at(
                format!("emuler: appareil inconnu « {s} » (iPhone, iPad, Pixel, Galaxy, Surface, Bureau ; suffixe « paysage » possible)."), line))?;
            // Orientation paysage : échange largeur ↔ hauteur.
            if paysage { std::mem::swap(&mut a.largeur, &mut a.hauteur); }
            return with_tab(line, |tab| appliquer_emulation(tab, &a, line));
        }
    }
    let largeur = args.first().and_then(|v| v.to_int())
        .filter(|n| *n > 0).ok_or_else(|| FariError::at("emuler(largeur, hauteur): largeur requise.", line))?;
    let hauteur = args.get(1).and_then(|v| v.to_int())
        .filter(|n| *n > 0).ok_or_else(|| FariError::at("emuler(largeur, hauteur): hauteur requise.", line))?;
    let mobile = args.get(2).map(|v| v.is_truthy()).unwrap_or(false);
    let echelle = args.get(3).and_then(|v| v.to_number()).unwrap_or(if mobile { 3.0 } else { 1.0 });
    let a = Appareil {
        largeur: largeur as u32, hauteur: hauteur as u32, echelle, mobile, ua: UA_MOBILE,
    };
    with_tab(line, |tab| appliquer_emulation(tab, &a, line))
}

/// `emuler_reinit()` — annule l'émulation d'appareil (taille, tactile). Renvoie `vrai`.
pub fn emuler_reinit(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        tab.call_method(Emulation::ClearDeviceMetricsOverride(None)).map_err(|e| FariError::at(
            format!("Navigateur : réinitialisation de l'émulation échouée : {e}"), line))?;
        tab.call_method(Emulation::SetTouchEmulationEnabled { enabled: false, max_touch_points: None })
            .map_err(|e| FariError::at(
                format!("Navigateur : réinitialisation tactile échouée : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

// ─── Enregistrement de session (screencast) ──────────────────────────────────

/// Capture un flux d'images (CDP `Page.startScreencast`) au format donné pendant
/// `duree_ms` en invoquant `on_frame` sur **chaque** image décodée, dans l'ordre —
/// sans jamais toutes les garder en mémoire (streaming ; convient aux longs
/// enregistrements). Les images arrivent sur le thread transport ; la boucle les
/// draine et les **acquitte** (Chrome n'envoie la suivante qu'après acquittement).
/// Renvoie le nombre d'images.
fn capturer_flux(tab: &Arc<Tab>, format: StartScreencastFormatOption, duree_ms: u64,
                 max_l: Option<u32>, line: usize, mut on_frame: impl FnMut(&[u8])) -> FariResult<usize> {
    let buf = Arc::new(Mutex::new(Vec::<(u32, String)>::new()));
    let fb = buf.clone();
    let listener: Arc<dyn EventListener<Event> + Send + Sync> = Arc::new(move |event: &Event| {
        if let Event::PageScreencastFrame(e) = event {
            if let Ok(mut v) = fb.lock() { v.push((e.params.session_id, e.params.data.clone())); }
        }
    });
    let handle = tab.add_event_listener(listener).map_err(|e| FariError::at(
        format!("Navigateur : écoute du flux échouée : {e}"), line))?;
    // Si `start_screencast` échoue, retirer l'écouteur déjà posé avant de
    // propager l'erreur — sinon il reste attaché à l'onglet indéfiniment
    // (fuite) et continuerait à consommer des frames en silence si un futur
    // enregistrement réussissait sur ce même onglet.
    if let Err(e) = tab.start_screencast(Some(format), Some(80), max_l, None, Some(1)) {
        let _ = tab.remove_event_listener(&handle);
        return Err(FariError::at(format!("Navigateur : démarrage de l'enregistrement échoué : {e}"), line));
    }
    let mut n = 0usize;
    let deadline = Instant::now() + Duration::from_millis(duree_ms);
    loop {
        let fini = Instant::now() >= deadline;
        let lot: Vec<(u32, String)> = buf.lock().map(|mut v| v.drain(..).collect()).unwrap_or_default();
        for (sid, data) in lot {
            let _ = tab.ack_screencast(sid);
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data.as_bytes()) {
                on_frame(&bytes); n += 1;
            }
        }
        if fini { break; }
        std::thread::sleep(Duration::from_millis(30));
    }
    let _ = tab.stop_screencast();
    let _ = tab.remove_event_listener(&handle);
    Ok(n)
}

/// `enregistrer(dossier, duree_ms[, max_largeur])` — enregistre la session : capture
/// un flux d'images JPEG pendant `duree_ms` et écrit **au fil de l'eau** chaque image
/// dans `dossier` (`frame_00001.jpg`, …) — mémoire constante, adapté aux longs
/// enregistrements. Renvoie le nombre d'images. À assembler avec `video(...)`.
pub fn enregistrer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let dossier = arg_str(&args, 0, "enregistrer(dossier, duree_ms)", line)?;
    let duree = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(3000) as u64;
    let max_l = args.get(2).and_then(|v| v.to_int()).filter(|n| *n > 0).map(|n| n as u32);
    std::fs::create_dir_all(&dossier).map_err(|e| FariError::at(
        format!("Navigateur : création du dossier '{dossier}' échouée : {e}"), line))?;
    with_tab(line, |tab| {
        let mut i = 0usize;
        let n = capturer_flux(tab, StartScreencastFormatOption::Jpeg, duree, max_l, line, |bytes| {
            i += 1;
            let _ = std::fs::write(format!("{dossier}/frame_{i:05}.jpg"), bytes);
        })?;
        Ok(Value::Int(n as i64))
    })
}

/// `anime(sortie, duree_ms[, max_largeur[, ips]])` — enregistre la session en un
/// **APNG animé** (PNG animé) `sortie`. Capture un flux d'images PNG et assemble un
/// APNG **sans ré-encodage** (chirurgie de chunks : `acTL`/`fcTL`/`fdAT`). Pur Rust.
/// `ips` = images/s (défaut 10). Renvoie le chemin écrit.
pub fn anime(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sortie = arg_str(&args, 0, "anime(sortie, duree_ms)", line)?;
    let duree = args.get(1).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(3000) as u64;
    let max_l = args.get(2).and_then(|v| v.to_int()).filter(|n| *n > 0).map(|n| n as u32);
    let ips = args.get(3).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10) as u16;
    with_tab(line, |tab| {
        let mut frames: Vec<Vec<u8>> = Vec::new();
        capturer_flux(tab, StartScreencastFormatOption::Png, duree, max_l, line,
            |bytes| frames.push(bytes.to_vec()))?;
        if frames.is_empty() {
            return Err(FariError::at("anime: aucune image capturée.", line));
        }
        let apng = assembler_apng(&frames, 1, ips).ok_or_else(|| FariError::at(
            "anime: assemblage APNG échoué (PNG invalide ?).", line))?;
        std::fs::write(&sortie, &apng).map_err(|e| FariError::at(
            format!("anime: écriture de '{sortie}' échouée : {e}"), line))?;
        Ok(Value::Str(sortie))
    })
}

/// Dimensions (largeur, hauteur) d'une image JPEG, lues au marqueur SOF.
fn jpeg_dims(data: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2; // saute SOI (FF D8)
    while i + 9 < data.len() {
        if data[i] != 0xFF { i += 1; continue; }
        let m = data[i + 1];
        // Marqueurs sans segment de longueur.
        if (0xD0..=0xD9).contains(&m) || m == 0x01 { i += 2; continue; }
        let len = ((data[i + 2] as usize) << 8) | data[i + 3] as usize;
        // SOF0..SOF15 (sauf DHT=C4, JPG=C8, DAC=CC) portent les dimensions.
        if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            let h = ((data[i + 5] as u32) << 8) | data[i + 6] as u32;
            let w = ((data[i + 7] as u32) << 8) | data[i + 8] as u32;
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

/// Emballe des données en chunk RIFF (`fourcc` + taille + données + padding pair).
fn riff_chunk(fourcc: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + data.len() + 1);
    v.extend_from_slice(fourcc);
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v.extend_from_slice(data);
    if data.len() % 2 == 1 { v.push(0); }
    v
}

/// Emballe un contenu en LIST RIFF de type `list_type`.
fn riff_list(list_type: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let mut inner = Vec::with_capacity(4 + content.len());
    inner.extend_from_slice(list_type);
    inner.extend_from_slice(content);
    riff_chunk(b"LIST", &inner)
}

/// Assemble des images JPEG en une vidéo AVI/MJPEG (sans ré-encodage : les images
/// JPEG sont embarquées telles quelles). Format lisible par VLC/mpv/ffmpeg.
fn construire_avi(frames: &[Vec<u8>], largeur: u32, hauteur: u32, ips: u32) -> Vec<u8> {
    let n = frames.len() as u32;
    let max_frame = frames.iter().map(|f| f.len()).max().unwrap_or(0) as u32;
    let ips = ips.max(1);

    // movi : chunks '00dc' + index idx1 (offsets relatifs au fourcc 'movi').
    let mut movi_chunks = Vec::new();
    let mut idx = Vec::new();
    let mut offset: u32 = 4; // le 1er chunk suit le fourcc 'movi'
    for f in frames {
        let chunk = riff_chunk(b"00dc", f);
        idx.extend_from_slice(b"00dc");
        idx.extend_from_slice(&0x10u32.to_le_bytes());           // AVIIF_KEYFRAME
        idx.extend_from_slice(&offset.to_le_bytes());
        idx.extend_from_slice(&(f.len() as u32).to_le_bytes());
        offset += chunk.len() as u32;
        movi_chunks.extend_from_slice(&chunk);
    }

    // strf : BITMAPINFOHEADER (40 o).
    let mut strf = Vec::new();
    strf.extend_from_slice(&40u32.to_le_bytes());
    strf.extend_from_slice(&(largeur as i32).to_le_bytes());
    strf.extend_from_slice(&(hauteur as i32).to_le_bytes());
    strf.extend_from_slice(&1u16.to_le_bytes());   // planes
    strf.extend_from_slice(&24u16.to_le_bytes());  // bits
    strf.extend_from_slice(b"MJPG");               // compression
    strf.extend_from_slice(&(largeur * hauteur * 3).to_le_bytes());
    strf.extend_from_slice(&[0u8; 16]);            // pels/clr

    // strh : en-tête de flux vidéo (56 o).
    let mut strh = Vec::new();
    strh.extend_from_slice(b"vids");
    strh.extend_from_slice(b"MJPG");
    strh.extend_from_slice(&0u32.to_le_bytes());   // flags
    strh.extend_from_slice(&0u16.to_le_bytes());   // priority
    strh.extend_from_slice(&0u16.to_le_bytes());   // language
    strh.extend_from_slice(&0u32.to_le_bytes());   // initial frames
    strh.extend_from_slice(&1u32.to_le_bytes());   // scale
    strh.extend_from_slice(&ips.to_le_bytes());    // rate → ips = rate/scale
    strh.extend_from_slice(&0u32.to_le_bytes());   // start
    strh.extend_from_slice(&n.to_le_bytes());      // length
    strh.extend_from_slice(&max_frame.to_le_bytes());
    strh.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // quality
    strh.extend_from_slice(&0u32.to_le_bytes());   // sample size
    strh.extend_from_slice(&0i16.to_le_bytes());   // rcFrame l,t,r,b
    strh.extend_from_slice(&0i16.to_le_bytes());
    strh.extend_from_slice(&(largeur as i16).to_le_bytes());
    strh.extend_from_slice(&(hauteur as i16).to_le_bytes());

    // avih : en-tête principal (56 o).
    let mut avih = Vec::new();
    avih.extend_from_slice(&(1_000_000u32 / ips).to_le_bytes()); // µs/frame
    avih.extend_from_slice(&0u32.to_le_bytes());   // max bytes/sec
    avih.extend_from_slice(&0u32.to_le_bytes());   // padding
    avih.extend_from_slice(&0x10u32.to_le_bytes()); // AVIF_HASINDEX
    avih.extend_from_slice(&n.to_le_bytes());       // total frames
    avih.extend_from_slice(&0u32.to_le_bytes());    // initial frames
    avih.extend_from_slice(&1u32.to_le_bytes());    // streams
    avih.extend_from_slice(&max_frame.to_le_bytes());
    avih.extend_from_slice(&largeur.to_le_bytes());
    avih.extend_from_slice(&hauteur.to_le_bytes());
    avih.extend_from_slice(&[0u8; 16]);             // reserved[4]

    let mut strl = Vec::new();
    strl.extend_from_slice(&riff_chunk(b"strh", &strh));
    strl.extend_from_slice(&riff_chunk(b"strf", &strf));
    let mut hdrl = Vec::new();
    hdrl.extend_from_slice(&riff_chunk(b"avih", &avih));
    hdrl.extend_from_slice(&riff_list(b"strl", &strl));

    let mut body = Vec::new();
    body.extend_from_slice(&riff_list(b"hdrl", &hdrl));
    body.extend_from_slice(&riff_list(b"movi", &movi_chunks));
    body.extend_from_slice(&riff_chunk(b"idx1", &idx));

    let mut avi = Vec::new();
    let mut content = Vec::with_capacity(4 + body.len());
    content.extend_from_slice(b"AVI ");
    content.extend_from_slice(&body);
    avi.extend_from_slice(b"RIFF");
    avi.extend_from_slice(&(content.len() as u32).to_le_bytes());
    avi.extend_from_slice(&content);
    avi
}

// ─── APNG (PNG animé) ─────────────────────────────────────────────────────────

/// CRC-32 (IEEE, polynôme 0xEDB88320) — requis par les chunks PNG.
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Écrit un chunk PNG : longueur + type + données + CRC (type+données).
fn png_chunk(typ: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(12 + data.len());
    v.extend_from_slice(&(data.len() as u32).to_be_bytes());
    v.extend_from_slice(typ);
    v.extend_from_slice(data);
    let mut crc_in = Vec::with_capacity(4 + data.len());
    crc_in.extend_from_slice(typ);
    crc_in.extend_from_slice(data);
    v.extend_from_slice(&crc32(&crc_in).to_be_bytes());
    v
}

/// Découpe une image PNG en chunks `(type, données)` (signature ignorée).
fn png_chunks(data: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut out = Vec::new();
    let mut i = 8; // signature PNG
    while i + 8 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let typ = [data[i + 4], data[i + 5], data[i + 6], data[i + 7]];
        let start = i + 8;
        if start + len + 4 > data.len() { break; }
        out.push((typ, data[start..start + len].to_vec()));
        i = start + len + 4; // données + CRC
    }
    out
}

/// Assemble des images **PNG** en un **APNG** (PNG animé), sans ré-encodage : reprend
/// l'`IHDR` (et palettes) de la 1re image, ajoute `acTL`, puis pour chaque image un
/// `fcTL` + les données (`IDAT` pour la 1re, `fdAT` ensuite). Délai `num/den` s.
fn assembler_apng(frames: &[Vec<u8>], delay_num: u16, delay_den: u16) -> Option<Vec<u8>> {
    let first = png_chunks(frames.first()?);
    let ihdr = &first.iter().find(|(t, _)| t == b"IHDR")?.1;
    if ihdr.len() < 8 { return None; }
    let w = u32::from_be_bytes([ihdr[0], ihdr[1], ihdr[2], ihdr[3]]);
    let h = u32::from_be_bytes([ihdr[4], ihdr[5], ihdr[6], ihdr[7]]);

    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    out.extend_from_slice(&png_chunk(b"IHDR", ihdr));
    let mut actl = Vec::new();
    actl.extend_from_slice(&(frames.len() as u32).to_be_bytes()); // num_frames
    actl.extend_from_slice(&0u32.to_be_bytes());                  // num_plays = infini
    out.extend_from_slice(&png_chunk(b"acTL", &actl));
    // Palettes/transparence éventuelles de la 1re image.
    for (t, d) in &first {
        if t == b"PLTE" || t == b"tRNS" { out.extend_from_slice(&png_chunk(t, d)); }
    }

    let mut seq: u32 = 0;
    for (fi, frame) in frames.iter().enumerate() {
        let mut fctl = Vec::new();
        fctl.extend_from_slice(&seq.to_be_bytes()); seq += 1;
        fctl.extend_from_slice(&w.to_be_bytes());
        fctl.extend_from_slice(&h.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());          // x_offset
        fctl.extend_from_slice(&0u32.to_be_bytes());          // y_offset
        fctl.extend_from_slice(&delay_num.to_be_bytes());
        fctl.extend_from_slice(&delay_den.to_be_bytes());
        fctl.push(0);                                         // dispose_op = NONE
        fctl.push(0);                                         // blend_op = SOURCE
        out.extend_from_slice(&png_chunk(b"fcTL", &fctl));

        let idat: Vec<u8> = png_chunks(frame).into_iter()
            .filter(|(t, _)| t == b"IDAT").flat_map(|(_, d)| d).collect();
        if fi == 0 {
            out.extend_from_slice(&png_chunk(b"IDAT", &idat));
        } else {
            let mut fdat = Vec::with_capacity(4 + idat.len());
            fdat.extend_from_slice(&seq.to_be_bytes()); seq += 1;
            fdat.extend_from_slice(&idat);
            out.extend_from_slice(&png_chunk(b"fdAT", &fdat));
        }
    }
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    Some(out)
}

// ─── Codec PNG (décodage/encodage 8 bits) et diff visuel ─────────────────────

/// Prédicteur Paeth (filtre PNG type 4).
fn paeth(a: i32, b: i32, c: i32) -> i32 {
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
}

/// Décompresse un flux zlib (données `IDAT`).
fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut d = flate2::read::ZlibDecoder::new(data);
    let mut out = Vec::new();
    d.read_to_end(&mut out).ok()?;
    Some(out)
}

/// Compresse en zlib (pour `IDAT`).
fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let _ = e.write_all(data);
    e.finish().unwrap_or_default()
}

/// Décode un PNG **8 bits, non entrelacé** (gris/GA/RGB/RGBA) en `(largeur, hauteur,
/// canaux, pixels)`. Renvoie `None` sinon.
fn png_decode(data: &[u8]) -> Option<(u32, u32, u8, Vec<u8>)> {
    if data.get(..8)? != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] { return None; }
    let chunks = png_chunks(data);
    let ihdr = &chunks.iter().find(|(t, _)| t == b"IHDR")?.1;
    if ihdr.len() < 13 { return None; }
    let w = u32::from_be_bytes([ihdr[0], ihdr[1], ihdr[2], ihdr[3]]);
    let h = u32::from_be_bytes([ihdr[4], ihdr[5], ihdr[6], ihdr[7]]);
    let (bit_depth, color_type, interlace) = (ihdr[8], ihdr[9], ihdr[12]);
    if bit_depth != 8 || interlace != 0 { return None; }
    let channels: u8 = match color_type { 0 => 1, 4 => 2, 2 => 3, 6 => 4, _ => return None };
    let idat: Vec<u8> = chunks.iter().filter(|(t, _)| t == b"IDAT").flat_map(|(_, d)| d.clone()).collect();
    let raw = inflate(&idat)?;
    let bpp = channels as usize;
    let stride = w as usize * bpp;
    let mut out = vec![0u8; h as usize * stride];
    let mut prev = vec![0u8; stride];
    let mut pos = 0usize;
    for y in 0..h as usize {
        if pos + 1 + stride > raw.len() { return None; }
        let filter = raw[pos]; pos += 1;
        let base = y * stride;
        for x in 0..stride {
            let cur = raw[pos + x] as i32;
            let a = if x >= bpp { out[base + x - bpp] as i32 } else { 0 };
            let b = prev[x] as i32;
            let c = if x >= bpp { prev[x - bpp] as i32 } else { 0 };
            let recon = match filter {
                0 => cur,
                1 => cur + a,
                2 => cur + b,
                3 => cur + (a + b) / 2,
                4 => cur + paeth(a, b, c),
                _ => return None,
            } & 0xFF;
            out[base + x] = recon as u8;
        }
        pos += stride;
        prev.copy_from_slice(&out[base..base + stride]);
    }
    Some((w, h, channels, out))
}

/// Encode des pixels en PNG 8 bits (filtre None sur chaque ligne).
fn png_encode(w: u32, h: u32, channels: u8, pixels: &[u8]) -> Vec<u8> {
    let stride = w as usize * channels as usize;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0); // filtre None
        raw.extend_from_slice(&pixels[y * stride..(y + 1) * stride]);
    }
    let color_type: u8 = match channels { 1 => 0, 2 => 4, 3 => 2, _ => 6 };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &deflate(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// Analyse une zone rectangulaire `[x, y, largeur, hauteur]` (liste) ou
/// `{x, y, largeur, hauteur}` (dict).
fn parse_zone(v: &Value) -> Option<(i64, i64, i64, i64)> {
    match v {
        Value::List(l) => {
            let l = l.0.lock().unwrap();
            if l.len() < 4 { return None; }
            Some((l[0].to_int()?, l[1].to_int()?, l[2].to_int()?, l[3].to_int()?))
        }
        Value::Dict(d) => {
            let m = d.0.lock().unwrap();
            let g = |ks: &[&str]| ks.iter().find_map(|k| m.get(*k)).and_then(|v| v.to_int());
            Some((g(&["x"])?, g(&["y"])?, g(&["largeur", "l", "w"])?, g(&["hauteur", "h"])?))
        }
        _ => None,
    }
}

/// Liste de zones à ignorer depuis une valeur Fari (liste de rectangles).
fn parse_zones(v: &Value) -> Vec<(i64, i64, i64, i64)> {
    match v {
        Value::List(l) => l.0.lock().unwrap().iter().filter_map(parse_zone).collect(),
        _ => Vec::new(),
    }
}

/// Compare deux PNG (octets) pixel à pixel et construit l'**image de diff** (RGB :
/// écarts en rouge, zones ignorées en bleu, fond grisé). Renvoie
/// `(largeur, hauteur, differents, ignores, image_rgb)`.
fn comparer_png(da: &[u8], db: &[u8], tolerance: i32, zones: &[(i64, i64, i64, i64)],
                verbe: &str, line: usize) -> FariResult<(u32, u32, u64, u64, Vec<u8>)> {
    let (wa, ha, ca, pa) = png_decode(da).ok_or_else(|| FariError::at(
        format!("{verbe}: PNG A non pris en charge (8 bits, non entrelacé requis)."), line))?;
    let (wb, hb, cb, pb) = png_decode(db).ok_or_else(|| FariError::at(
        format!("{verbe}: PNG B non pris en charge (8 bits, non entrelacé requis)."), line))?;
    if wa != wb || ha != hb {
        return Err(FariError::at(
            format!("{verbe}: dimensions différentes ({wa}×{ha} vs {wb}×{hb})."), line));
    }
    let (w, h) = (wa, ha);
    let dans_zone = |x: i64, y: i64| zones.iter()
        .any(|&(zx, zy, zw, zh)| x >= zx && x < zx + zw && y >= zy && y < zy + zh);
    let mut out = vec![0u8; w as usize * h as usize * 3];
    let nc = ca.min(cb) as usize; // canaux comparés (au moins RGB)
    let (mut differents, mut ignores) = (0u64, 0u64);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let ia = (y * wa as usize + x) * ca as usize;
            let ib = (y * wb as usize + x) * cb as usize;
            let ignore = dans_zone(x as i64, y as i64);
            let different = !ignore && (0..nc).any(|k|
                (pa[ia + k] as i32 - pb[ib + k] as i32).abs() > tolerance);
            if ignore { ignores += 1; } else if different { differents += 1; }
            let o = (y * w as usize + x) * 3;
            if ignore {
                out[o] = 0; out[o + 1] = 0; out[o + 2] = 120; // zone ignorée : bleu
            } else if different {
                out[o] = 255; out[o + 1] = 0; out[o + 2] = 0; // écart : rouge
            } else {
                let gris = (pa[ia] as u32 + pa[ia + 1] as u32 + pa[ia + 2] as u32) / 3;
                let att = (gris * 3 / 10) as u8; // 30 % de luminosité
                out[o] = att; out[o + 1] = att; out[o + 2] = att;
            }
        }
    }
    Ok((w, h, differents, ignores, out))
}

/// `diff(image_a, image_b[, options])` — compare deux captures **PNG** pixel à pixel.
/// `options` : soit un chemin `sortie` (chaîne), soit un dict `{sortie, tolerance,
/// ignorer}` — `tolerance` (0-255) = écart par canal toléré ; `ignorer` = liste de
/// zones `[x, y, largeur, hauteur]` exclues. Renvoie `{largeur, hauteur, differents,
/// ignores, total, pourcentage}`. `sortie` → PNG (écarts en **rouge**, zones ignorées
/// en **bleu**, fond grisé). PNG 8 bits non entrelacés (captures Chrome).
pub fn diff(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = arg_str(&args, 0, "diff(image_a, image_b)", line)?;
    let b = arg_str(&args, 1, "diff(image_a, image_b)", line)?;
    // 3e argument : chemin de sortie (chaîne) ou dict d'options.
    let (sortie, tolerance, zones) = match args.get(2) {
        Some(Value::Dict(d)) => {
            let m = d.0.lock().unwrap();
            let sortie = m.get("sortie").map(|v| v.to_display()).filter(|s| !s.is_empty());
            let tol = m.get("tolerance").and_then(|v| v.to_int()).unwrap_or(0).clamp(0, 255) as i32;
            let zones = m.get("ignorer").map(parse_zones).unwrap_or_default();
            (sortie, tol, zones)
        }
        Some(v) => (Some(v.to_display()).filter(|s| !s.is_empty()), 0, Vec::new()),
        None => (None, 0, Vec::new()),
    };
    let da = std::fs::read(&a).map_err(|e| FariError::at(format!("diff: lecture de '{a}' échouée : {e}"), line))?;
    let db = std::fs::read(&b).map_err(|e| FariError::at(format!("diff: lecture de '{b}' échouée : {e}"), line))?;
    let (w, h, differents, ignores, out) = comparer_png(&da, &db, tolerance, &zones, "diff", line)?;
    if let Some(s) = &sortie {
        std::fs::write(s, png_encode(w, h, 3, &out)).map_err(|e| FariError::at(
            format!("diff: écriture de '{s}' échouée : {e}"), line))?;
    }
    let total = w as u64 * h as u64;
    let compares = total.saturating_sub(ignores);
    let pct = if compares > 0 { differents as f64 / compares as f64 * 100.0 } else { 0.0 };
    let mut m = IndexMap::new();
    m.insert("largeur".to_string(), Value::Int(w as i64));
    m.insert("hauteur".to_string(), Value::Int(h as i64));
    m.insert("differents".to_string(), Value::Int(differents as i64));
    m.insert("ignores".to_string(), Value::Int(ignores as i64));
    m.insert("total".to_string(), Value::Int(total as i64));
    m.insert("pourcentage".to_string(), Value::Float(pct));
    if let Some(s) = sortie { m.insert("sortie".to_string(), Value::Str(s)); }
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

/// Échappe le texte pour insertion dans du HTML.
fn echapper_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `rapport(sortie_html, avant, apres[, options])` — génère un **rapport HTML autonome**
/// (images encodées en base64, aucune ressource externe) comparant deux captures PNG
/// `avant`/`apres` : images côte à côte, image de diff, statistiques, et — si `options`
/// contient `dom_avant`/`dom_apres` (empreintes `dom_structure`) — la liste des
/// changements DOM. `options` : dict `{tolerance, ignorer, dom_avant, dom_apres, titre}`.
/// Renvoie le chemin écrit.
pub fn rapport(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sortie = arg_str(&args, 0, "rapport(sortie, avant, apres)", line)?;
    let avant = arg_str(&args, 1, "rapport(sortie, avant, apres)", line)?;
    let apres = arg_str(&args, 2, "rapport(sortie, avant, apres)", line)?;
    let opts = match args.get(3) { Some(Value::Dict(d)) => Some(d.0.lock().unwrap().clone()), _ => None };
    let getv = |k: &str| opts.as_ref().and_then(|m| m.get(k).cloned());
    let tolerance = getv("tolerance").and_then(|v| v.to_int()).unwrap_or(0).clamp(0, 255) as i32;
    let zones = getv("ignorer").map(|v| parse_zones(&v)).unwrap_or_default();
    let titre = getv("titre").map(|v| v.to_display()).unwrap_or_else(|| "Rapport de comparaison".to_string());

    let da = std::fs::read(&avant).map_err(|e| FariError::at(format!("rapport: lecture de '{avant}' échouée : {e}"), line))?;
    let db = std::fs::read(&apres).map_err(|e| FariError::at(format!("rapport: lecture de '{apres}' échouée : {e}"), line))?;
    let (w, h, differents, ignores, out) = comparer_png(&da, &db, tolerance, &zones, "rapport", line)?;
    let diff_png = png_encode(w, h, 3, &out);
    let total = w as u64 * h as u64;
    let compares = total.saturating_sub(ignores);
    let pct = if compares > 0 { differents as f64 / compares as f64 * 100.0 } else { 0.0 };

    let b64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    let img = |t: &str, bytes: &[u8]| format!(
        "<figure><figcaption>{t}</figcaption><img src=\"data:image/png;base64,{}\"></figure>",
        b64(bytes));

    // Section DOM optionnelle (à partir de deux empreintes dom_structure).
    let dom_section = match (getv("dom_avant"), getv("dom_apres")) {
        (Some(Value::List(a)), Some(Value::List(b))) => {
            let la: Vec<String> = a.0.lock().unwrap().iter().map(|v| v.to_display()).collect();
            let lb: Vec<String> = b.0.lock().unwrap().iter().map(|v| v.to_display()).collect();
            let mut net: IndexMap<String, i64> = IndexMap::new();
            for s in &la { *net.entry(s.clone()).or_insert(0) -= 1; }
            for s in &lb { *net.entry(s.clone()).or_insert(0) += 1; }
            let li = |cls: &str, items: &[(&String, i64)]| -> String {
                items.iter().flat_map(|(k, n)| std::iter::repeat_n(k, n.unsigned_abs() as usize))
                    .map(|k| format!("<li class=\"{cls}\">{}</li>", echapper_html(k)))
                    .collect::<String>()
            };
            let ajouts: Vec<_> = net.iter().filter(|(_, n)| **n > 0).map(|(k, n)| (k, *n)).collect();
            let retraits: Vec<_> = net.iter().filter(|(_, n)| **n < 0).map(|(k, n)| (k, *n)).collect();
            format!("<h2>Changements DOM</h2><ul class=\"dom\">{}{}</ul>",
                li("ajout", &ajouts), li("retrait", &retraits))
        }
        _ => String::new(),
    };

    let corps = format!(
        "<h1>{titre}</h1>\
         <p class=\"stat\">Dimensions {w}×{h} — <b>{differents}</b> pixels différents \
         ({pct:.2} %{})</p>\
         <div class=\"grille\">{}{}{}</div>{dom_section}",
        if ignores > 0 { format!(", {ignores} ignorés") } else { String::new() },
        img("Avant", &da), img("Après", &db), img("Différences", &diff_png));
    let html = format!("<!doctype html><meta charset=utf-8><title>{titre}</title>\
        <style>body{{font-family:system-ui,sans-serif;margin:2rem;color:#222}}\
        .grille{{display:flex;gap:1rem;flex-wrap:wrap}}figure{{margin:0}}\
        img{{max-width:32vw;border:1px solid #ccc}}figcaption{{font-weight:600;margin-bottom:.3rem}}\
        .stat{{font-size:1.1rem}}.dom li{{font-family:monospace}}\
        .ajout{{color:#0a0}}.ajout::before{{content:'+ '}}\
        .retrait{{color:#c00}}.retrait::before{{content:'− '}}</style>{corps}");
    std::fs::write(&sortie, html.as_bytes()).map_err(|e| FariError::at(
        format!("rapport: écriture de '{sortie}' échouée : {e}"), line))?;
    Ok(Value::Str(sortie))
}

// ─── Conteneur ISO-BMFF (MP4/MOV) MJPEG ──────────────────────────────────────

/// Emballe un contenu en box ISO-BMFF (`taille` gros-boutiste + type + contenu).
fn mp4_box(typ: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + content.len());
    v.extend_from_slice(&((8 + content.len()) as u32).to_be_bytes());
    v.extend_from_slice(typ);
    v.extend_from_slice(content);
    v
}

/// Matrice d'identité QuickTime (9 × 16.16, sauf dernière colonne 2.30).
const MP4_MATRICE: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

/// Assemble des images JPEG en un conteneur **ISO-BMFF (MOV/MP4) MJPEG** (piste
/// vidéo `jpeg`), sans ré-encodage. Gros-boutiste. Pur Rust.
fn construire_mov(frames: &[Vec<u8>], largeur: u32, hauteur: u32, ips: u32) -> Vec<u8> {
    let ts: u32 = 1000;                 // échelle de temps
    let delta: u32 = ts / ips.max(1);   // durée d'une image
    let n = frames.len() as u32;
    let duree = delta * n;
    let be = |x: u32| x.to_be_bytes();

    // ftyp (marque QuickTime 'qt  ').
    let mut ftyp = Vec::new();
    ftyp.extend_from_slice(b"qt  ");
    ftyp.extend_from_slice(&be(0x0000_0200)); // minor version
    ftyp.extend_from_slice(b"qt  ");
    let ftyp = mp4_box(b"ftyp", &ftyp);

    // mdat : toutes les images concaténées ; on note tailles + offsets.
    let mut mdat_data = Vec::new();
    let mut tailles = Vec::new();
    for f in frames { tailles.push(f.len() as u32); mdat_data.extend_from_slice(f); }
    let mdat = mp4_box(b"mdat", &mdat_data);
    // Offset absolu du 1er échantillon = ftyp + en-tête mdat (8).
    let chunk_offset = (ftyp.len() + 8) as u32;

    // stsd → entrée 'jpeg' (VisualSampleEntry).
    let mut vse = Vec::new();
    vse.extend_from_slice(&[0u8; 6]);          // reserved
    vse.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index
    vse.extend_from_slice(&[0u8; 2]);          // pre_defined
    vse.extend_from_slice(&[0u8; 2]);          // reserved
    vse.extend_from_slice(&[0u8; 12]);         // pre_defined[3]
    vse.extend_from_slice(&(largeur as u16).to_be_bytes());
    vse.extend_from_slice(&(hauteur as u16).to_be_bytes());
    vse.extend_from_slice(&be(0x0048_0000));   // horizresolution 72dpi
    vse.extend_from_slice(&be(0x0048_0000));   // vertresolution
    vse.extend_from_slice(&[0u8; 4]);          // reserved
    vse.extend_from_slice(&1u16.to_be_bytes()); // frame_count
    vse.extend_from_slice(&[0u8; 32]);         // compressorname (pascal, vide)
    vse.extend_from_slice(&0x0018u16.to_be_bytes()); // depth
    vse.extend_from_slice(&0xFFFFu16.to_be_bytes()); // pre_defined -1
    let jpeg_entry = mp4_box(b"jpeg", &vse);
    let mut stsd = vec![0u8; 4];               // version+flags
    stsd.extend_from_slice(&1u32.to_be_bytes()); // entry_count
    stsd.extend_from_slice(&jpeg_entry);
    let stsd = mp4_box(b"stsd", &stsd);

    // stts / stsc / stsz / stco.
    let mut stts = vec![0u8; 4];
    stts.extend_from_slice(&1u32.to_be_bytes());
    stts.extend_from_slice(&be(n)); stts.extend_from_slice(&be(delta));
    let stts = mp4_box(b"stts", &stts);

    let mut stsc = vec![0u8; 4];
    stsc.extend_from_slice(&1u32.to_be_bytes());
    stsc.extend_from_slice(&be(1)); stsc.extend_from_slice(&be(n)); stsc.extend_from_slice(&be(1));
    let stsc = mp4_box(b"stsc", &stsc);

    let mut stsz = vec![0u8; 4];
    stsz.extend_from_slice(&be(0)); stsz.extend_from_slice(&be(n));
    for t in &tailles { stsz.extend_from_slice(&be(*t)); }
    let stsz = mp4_box(b"stsz", &stsz);

    let mut stco = vec![0u8; 4];
    stco.extend_from_slice(&1u32.to_be_bytes());
    stco.extend_from_slice(&be(chunk_offset));
    let stco = mp4_box(b"stco", &stco);

    let stbl = mp4_box(b"stbl", &[stsd, stts, stsc, stsz, stco].concat());

    // vmhd + dinf(dref) + stbl → minf.
    let mut vmhd = vec![0, 0, 0, 1];           // flags = 1
    vmhd.extend_from_slice(&[0u8; 8]);         // graphicsmode + opcolor[3]
    let vmhd = mp4_box(b"vmhd", &vmhd);
    let url = mp4_box(b"url ", &[0u8, 0, 0, 1]); // flags = 1 (self-contained)
    let mut dref = vec![0u8; 4];
    dref.extend_from_slice(&1u32.to_be_bytes());
    dref.extend_from_slice(&url);
    let dref = mp4_box(b"dref", &dref);
    let dinf = mp4_box(b"dinf", &dref);
    let minf = mp4_box(b"minf", &[vmhd, dinf, stbl].concat());

    // mdhd + hdlr + minf → mdia.
    let mut mdhd = vec![0u8; 4];
    mdhd.extend_from_slice(&[0u8; 8]);         // creation + modification
    mdhd.extend_from_slice(&be(ts));
    mdhd.extend_from_slice(&be(duree));
    mdhd.extend_from_slice(&0x55C4u16.to_be_bytes()); // langue 'und'
    mdhd.extend_from_slice(&[0u8; 2]);
    let mdhd = mp4_box(b"mdhd", &mdhd);
    let mut hdlr = vec![0u8; 4];
    hdlr.extend_from_slice(&[0u8; 4]);         // pre_defined
    hdlr.extend_from_slice(b"vide");           // handler = vidéo
    hdlr.extend_from_slice(&[0u8; 12]);        // reserved
    hdlr.extend_from_slice(b"VideoHandler\0");
    let hdlr = mp4_box(b"hdlr", &hdlr);
    let mdia = mp4_box(b"mdia", &[mdhd, hdlr, minf].concat());

    // tkhd.
    let mut tkhd = vec![0, 0, 0, 0x07];        // flags: enabled|in movie|in preview
    tkhd.extend_from_slice(&[0u8; 8]);         // creation + modification
    tkhd.extend_from_slice(&be(1));            // track_id
    tkhd.extend_from_slice(&[0u8; 4]);         // reserved
    tkhd.extend_from_slice(&be(duree));
    tkhd.extend_from_slice(&[0u8; 8]);         // reserved
    tkhd.extend_from_slice(&[0u8; 8]);         // layer + alt_group + volume + reserved
    for m in MP4_MATRICE { tkhd.extend_from_slice(&be(m)); }
    tkhd.extend_from_slice(&be(largeur << 16)); // width 16.16
    tkhd.extend_from_slice(&be(hauteur << 16)); // height 16.16
    let tkhd = mp4_box(b"tkhd", &tkhd);
    let trak = mp4_box(b"trak", &[tkhd, mdia].concat());

    // mvhd.
    let mut mvhd = vec![0u8; 4];
    mvhd.extend_from_slice(&[0u8; 8]);         // creation + modification
    mvhd.extend_from_slice(&be(ts));
    mvhd.extend_from_slice(&be(duree));
    mvhd.extend_from_slice(&be(0x0001_0000));  // rate 1.0
    mvhd.extend_from_slice(&0x0100u16.to_be_bytes()); // volume 1.0
    mvhd.extend_from_slice(&[0u8; 10]);        // reserved (2 + 8)
    for m in MP4_MATRICE { mvhd.extend_from_slice(&be(m)); }
    mvhd.extend_from_slice(&[0u8; 24]);        // pre_defined[6]
    mvhd.extend_from_slice(&be(2));            // next_track_id
    let mvhd = mp4_box(b"mvhd", &mvhd);
    let moov = mp4_box(b"moov", &[mvhd, trak].concat());

    [ftyp, mdat, moov].concat()
}

/// Chemins triés des `frame_*.jpg`/`.jpeg` d'un dossier.
fn frames_dossier(dossier: &str, verbe: &str, line: usize) -> FariResult<Vec<PathBuf>> {
    let mut chemins: Vec<PathBuf> = std::fs::read_dir(dossier)
        .map_err(|e| FariError::at(format!("{verbe}: lecture du dossier '{dossier}' échouée : {e}"), line))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str())
            .map(|n| n.starts_with("frame_") && (n.ends_with(".jpg") || n.ends_with(".jpeg")))
            .unwrap_or(false))
        .collect();
    chemins.sort();
    Ok(chemins)
}

/// Encode des images JPEG en vidéo et écrit `sortie` (`.mp4`/`.mov` → ISO-BMFF,
/// sinon AVI). Sans ré-encodage.
fn ecrire_video(frames: &[Vec<u8>], sortie: &str, ips: u32, verbe: &str, line: usize) -> FariResult<Value> {
    let (largeur, hauteur) = jpeg_dims(&frames[0]).ok_or_else(|| FariError::at(
        format!("{verbe}: dimensions JPEG illisibles (première image)."), line))?;
    let bas = sortie.to_lowercase();
    let data = if bas.ends_with(".mp4") || bas.ends_with(".mov") {
        construire_mov(frames, largeur, hauteur, ips)
    } else {
        construire_avi(frames, largeur, hauteur, ips)
    };
    std::fs::write(sortie, &data).map_err(|e| FariError::at(
        format!("{verbe}: écriture de '{sortie}' échouée : {e}"), line))?;
    Ok(Value::Str(sortie.to_string()))
}

/// `video(dossier, sortie[, ips])` — assemble les images `frame_*.jpg` de `dossier`
/// (produites par `enregistrer`) en une vidéo `sortie`, à `ips` images/s (défaut 12).
/// **Pur Rust**, sans ré-encodage : les JPEG sont embarqués tels quels dans un
/// conteneur **AVI/MJPEG** (`.avi`) ou **ISO-BMFF/MJPEG** (`.mp4`/`.mov`). Renvoie le
/// chemin écrit. (Pour du H.264, réencoder les images via un outil externe.)
pub fn video(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let dossier = arg_str(&args, 0, "video(dossier, sortie)", line)?;
    let sortie = arg_str(&args, 1, "video(dossier, sortie)", line)?;
    let ips = args.get(2).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(12) as u32;
    let chemins = frames_dossier(&dossier, "video", line)?;
    if chemins.is_empty() {
        return Err(FariError::at(format!("video: aucune image « frame_*.jpg » dans '{dossier}'."), line));
    }
    let frames: Vec<Vec<u8>> = chemins.iter().filter_map(|p| std::fs::read(p).ok()).collect();
    ecrire_video(&frames, &sortie, ips, "video", line)
}

/// `montage(sortie, sources[, ips])` — **coupe/concatène** plusieurs séquences d'images
/// en une vidéo. `sources` = liste ; chaque source est un dossier (chaîne, toutes les
/// images) ou `[dossier, debut, fin[, repeter]]` (plage base-1 inclusive ; `fin` omis =
/// jusqu'au bout ; `repeter` = chaque image dupliquée N fois → **pauses/ralenti/hold**).
/// Les images sont concaténées dans l'ordre. Renvoie le chemin écrit. (Les fondus/
/// crossfades mélangeraient des pixels JPEG — un codec JPEG, hors « pur Rust ».)
pub fn montage(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sortie = arg_str(&args, 0, "montage(sortie, sources)", line)?;
    let sources = match args.get(1) {
        Some(Value::List(l)) => l.0.lock().unwrap().clone(),
        _ => return Err(FariError::at("montage(sortie, sources): sources doit être une liste.", line)),
    };
    let ips = args.get(2).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(12) as u32;
    let mut frames: Vec<Vec<u8>> = Vec::new();
    for src in &sources {
        // Résout (dossier, debut, fin, repeter) — chaîne = dossier entier.
        let (dossier, debut, fin, repeter) = match src {
            Value::Str(s) => (s.clone(), 1i64, i64::MAX, 1i64),
            Value::List(l) => {
                let l = l.0.lock().unwrap();
                let d = l.first().map(|v| v.to_display()).ok_or_else(|| FariError::at(
                    "montage: chaque source liste doit commencer par un dossier.", line))?;
                let debut = l.get(1).and_then(|v| v.to_int()).unwrap_or(1);
                let fin = l.get(2).and_then(|v| v.to_int()).unwrap_or(i64::MAX);
                let repeter = l.get(3).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(1);
                (d, debut, fin, repeter)
            }
            _ => return Err(FariError::at(
                "montage: source invalide (dossier ou [dossier, debut, fin, repeter]).", line)),
        };
        let chemins = frames_dossier(&dossier, "montage", line)?;
        for (i, p) in chemins.iter().enumerate() {
            let idx = (i + 1) as i64; // base-1
            if idx >= debut && idx <= fin {
                if let Ok(bytes) = std::fs::read(p) {
                    for _ in 0..repeter { frames.push(bytes.clone()); }
                }
            }
        }
    }
    if frames.is_empty() {
        return Err(FariError::at("montage: aucune image sélectionnée.", line));
    }
    ecrire_video(&frames, &sortie, ips, "montage", line)
}

// ─── Glisser-déposer (drag & drop HTML5) ─────────────────────────────────────

/// `glisser(source, cible)` — synthétise un glisser-déposer HTML5 de l'élément
/// `source` vers `cible` (deux sélecteurs CSS) : séquence d'événements
/// `dragstart`/`dragenter`/`dragover`/`drop`/`dragend` partageant un même
/// `DataTransfer`. Renvoie `vrai` (lève si un sélecteur est introuvable).
pub fn glisser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let source = arg_str(&args, 0, "glisser(source, cible)", line)?;
    let cible = arg_str(&args, 1, "glisser(source, cible)", line)?;
    with_tab(line, |tab| {
        // Synthèse pur JS : l'API DnD n'est pas exposée par CDP. On dispatche la
        // séquence complète avec un `DataTransfer` partagé et des coordonnées
        // plausibles (centre de chaque élément).
        let code = format!(
            "(function(){{ \
               const s = document.querySelector({src}), d = document.querySelector({dst}); \
               if (!s || !d) return false; \
               const dt = new DataTransfer(); \
               const fire = (el, type) => {{ \
                 const r = el.getBoundingClientRect(); \
                 el.dispatchEvent(new DragEvent(type, {{ bubbles: true, cancelable: true, \
                   composed: true, dataTransfer: dt, \
                   clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 }})); \
               }}; \
               fire(s, 'dragstart'); fire(d, 'dragenter'); fire(d, 'dragover'); \
               fire(d, 'drop'); fire(s, 'dragend'); \
               return true; }})()",
            src = js_str(&source), dst = js_str(&cible));
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : glisser-déposer échoué : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::Bool(true)) => Ok(Value::Bool(true)),
            _ => Err(FariError::at(
                format!("Navigateur : glisser-déposer impossible (source « {source} » ou cible « {cible} » introuvable)."), line)),
        }
    })
}

// ─── Curseur visible (pour les enregistrements) ──────────────────────────────

/// JS (idempotent) définissant `window.__fariCurseur(x, y)` (marqueur de curseur) et
/// `window.__fariClic(x, y, r, o)` (anneau de clic de rayon `r`, opacité `o` ; `o<=0`
/// le retire) — tous deux en position fixe, visibles dans le screencast.
const CURSEUR_JS: &str = "window.__fariCurseur=function(x,y){\
var id='__fari_curseur',c=document.getElementById(id);\
if(!c){c=document.createElement('div');c.id=id;\
c.style.cssText='position:fixed;z-index:2147483647;pointer-events:none;width:16px;height:16px;\
margin:-8px 0 0 -8px;border-radius:50%;background:rgba(255,60,60,.55);\
box-shadow:0 0 0 2px rgba(255,60,60,.9),0 0 6px 2px rgba(0,0,0,.4)';\
(document.body||document.documentElement).appendChild(c);}\
c.style.left=x+'px';c.style.top=y+'px';return true;};\
window.__fariClic=function(x,y,r,o){var id='__fari_clic',c=document.getElementById(id);\
if(o<=0){if(c)c.remove();return true;}\
if(!c){c=document.createElement('div');c.id=id;\
c.style.cssText='position:fixed;z-index:2147483646;pointer-events:none;border:3px solid rgba(255,60,60,1);border-radius:50%';\
(document.body||document.documentElement).appendChild(c);}\
c.style.width=(2*r)+'px';c.style.height=(2*r)+'px';c.style.left=(x-r)+'px';c.style.top=(y-r)+'px';\
c.style.opacity=o;return true;};";

/// `curseur(x, y)` ou `curseur(selecteur)` — affiche un marqueur de curseur (rouge)
/// à la position donnée (coordonnées viewport) ou au centre de l'élément visé, pour
/// qu'il apparaisse dans les captures/enregistrements. Renvoie `vrai`.
pub fn curseur(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Deux nombres → (x, y) ; sinon un sélecteur CSS.
    let numerique = args.len() >= 2 && args[0].to_number().is_some() && args[1].to_number().is_some();
    with_tab(line, |tab| {
        let code = if numerique {
            let x = args[0].to_number().unwrap();
            let y = args[1].to_number().unwrap();
            format!("{CURSEUR_JS} window.__fariCurseur({x}, {y})")
        } else {
            let sel = arg_str(&args, 0, "curseur(selecteur) ou curseur(x, y)", line)?;
            format!("{CURSEUR_JS} (function(){{ var e = document.querySelector({}); \
                if (!e) return false; var r = e.getBoundingClientRect(); \
                return window.__fariCurseur(r.left + r.width / 2, r.top + r.height / 2); }})()",
                js_str(&sel))
        };
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : affichage du curseur échoué : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::Bool(true)) => Ok(Value::Bool(true)),
            _ => Err(FariError::at("Navigateur : élément introuvable pour le curseur.", line)),
        }
    })
}

/// `curseur_cacher()` — retire le marqueur de curseur. Renvoie `vrai`.
pub fn curseur_cacher(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        tab.evaluate("(function(){ var c = document.getElementById('__fari_curseur'); \
            if (c) c.remove(); return true; })()", false).map_err(|e| FariError::at(
            format!("Navigateur : retrait du curseur échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// Résout un point de trajet en coordonnées viewport : `[x, y]` (liste) ou centre
/// d'un élément (sélecteur CSS).
fn resoudre_point(tab: &Arc<Tab>, v: &Value, line: usize) -> FariResult<(f64, f64)> {
    if let Value::List(l) = v {
        let l = l.0.lock().unwrap();
        if let (Some(x), Some(y)) = (l.first().and_then(|v| v.to_number()),
                                     l.get(1).and_then(|v| v.to_number())) {
            return Ok((x, y));
        }
        return Err(FariError::at("curseur_trajet: point [x, y] invalide.", line));
    }
    let sel = v.to_display();
    let code = format!("JSON.stringify((function(){{ var e = document.querySelector({}); \
        if (!e) return null; var r = e.getBoundingClientRect(); \
        return [r.left + r.width / 2, r.top + r.height / 2]; }})())", js_str(&sel));
    let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
        format!("curseur_trajet: résolution de « {sel} » échouée : {e}"), line))?;
    if let Some(serde_json::Value::String(s)) = r.value {
        if let Ok(serde_json::Value::Array(a)) = serde_json::from_str::<serde_json::Value>(&s) {
            if a.len() == 2 {
                return Ok((a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0)));
            }
        }
    }
    Err(FariError::at(format!("curseur_trajet: élément « {sel} » introuvable."), line))
}

/// Une étape scénarisée du trajet : point d'arrivée, images d'attente, clic éventuel.
struct Etape { point: (f64, f64), pause: usize, clic: bool }

/// Analyse une étape : `[x, y]`/sélecteur, ou dict `{point|selecteur, pause, clic}`.
fn parse_etape(tab: &Arc<Tab>, v: &Value, line: usize) -> FariResult<Etape> {
    if let Value::Dict(d) = v {
        let m = d.0.lock().unwrap();
        let pv = m.get("point").or_else(|| m.get("selecteur")).or_else(|| m.get("element"))
            .ok_or_else(|| FariError::at("curseur_trajet: étape sans « point » ni « selecteur ».", line))?;
        let point = resoudre_point(tab, pv, line)?;
        let pause = m.get("pause").and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(0) as usize;
        let clic = m.get("clic").map(|v| v.is_truthy()).unwrap_or(false);
        Ok(Etape { point, pause, clic })
    } else {
        Ok(Etape { point: resoudre_point(tab, v, line)?, pause: 0, clic: false })
    }
}

/// `curseur_trajet(etapes, dossier[, images_segment])` — anime le curseur le long d'un
/// trajet **scénarisé** et capture les images dans `dossier` (`frame_NNNNN.jpg`).
/// Chaque étape est `[x, y]`, un sélecteur, ou un dict `{point|selecteur, pause, clic}` :
/// `pause` = images d'attente au point ; `clic` = anneau de clic animé. Déplacement à
/// vitesse constante sur `images_segment` images/segment (défaut 8). Renvoie le total.
pub fn curseur_trajet(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let etapes_v = match args.first() {
        Some(Value::List(l)) => l.0.lock().unwrap().clone(),
        _ => return Err(FariError::at("curseur_trajet(etapes, dossier): etapes doit être une liste.", line)),
    };
    let dossier = arg_str(&args, 1, "curseur_trajet(etapes, dossier)", line)?;
    let seg = args.get(2).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(8) as usize;
    if etapes_v.is_empty() {
        return Err(FariError::at("curseur_trajet: au moins une étape requise.", line));
    }
    std::fs::create_dir_all(&dossier).map_err(|e| FariError::at(
        format!("curseur_trajet: création du dossier '{dossier}' échouée : {e}"), line))?;
    with_tab(line, |tab| {
        let mut etapes = Vec::with_capacity(etapes_v.len());
        for v in &etapes_v { etapes.push(parse_etape(tab, v, line)?); }
        let mut n = 0usize;
        // Émet une image : exécute `js` (placement curseur/clic) puis capture.
        let emettre = |js: String, n: &mut usize| -> FariResult<()> {
            let _ = tab.evaluate(&js, false);
            let data = tab.capture_screenshot(CaptureScreenshotFormatOption::Jpeg, Some(80), None, true)
                .map_err(|e| FariError::at(format!("curseur_trajet: capture échouée : {e}"), line))?;
            *n += 1;
            let _ = std::fs::write(format!("{dossier}/frame_{:05}.jpg", *n), &data);
            Ok(())
        };
        let mut prev: Option<(f64, f64)> = None;
        for e in &etapes {
            let (x, y) = e.point;
            match prev {
                Some((x0, y0)) => for k in 1..=seg {
                    let f = k as f64 / seg as f64;
                    let (px, py) = (x0 + (x - x0) * f, y0 + (y - y0) * f);
                    emettre(format!("{CURSEUR_JS} window.__fariCurseur({px}, {py})"), &mut n)?;
                },
                None => emettre(format!("{CURSEUR_JS} window.__fariCurseur({x}, {y})"), &mut n)?,
            }
            for _ in 0..e.pause {
                emettre(format!("{CURSEUR_JS} window.__fariCurseur({x}, {y})"), &mut n)?;
            }
            if e.clic {
                for k in 0..6 {
                    let t = k as f64 / 5.0;
                    let (r, o) = (8.0 + t * 28.0, 1.0 - t);
                    emettre(format!("{CURSEUR_JS} window.__fariCurseur({x}, {y}); window.__fariClic({x}, {y}, {r}, {o})"), &mut n)?;
                }
                let _ = tab.evaluate("window.__fariClic(0, 0, 0, 0)", false); // retire l'anneau
            }
            prev = Some(e.point);
        }
        Ok(Value::Int(n as i64))
    })
}

// ─── Cadres (iframes) ─────────────────────────────────────────────────────────

/// `cadres()` — liste les `<iframe>` de la page : dicts `{src, nom, id}`.
/// (L'exécution de JS dans le contexte d'une frame donnée relève de contextes
/// d'exécution CDP séparés et n'est pas encore exposée.)
pub fn cadres(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        let r = tab.evaluate(
            "JSON.stringify(Array.from(document.querySelectorAll('iframe')).map(f => \
               ({ src: f.src || '', nom: f.name || '', id: f.id || '' })))", false)
            .map_err(|e| FariError::at(format!("Navigateur : lecture des cadres échouée : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::String(s)) => {
                let jv = serde_json::from_str(&s).unwrap_or(serde_json::Value::Null);
                Ok(json_to_value(jv))
            }
            _ => Ok(Value::List(FariList(Arc::new(Mutex::new(vec![]))))),
        }
    })
}

/// `dom_structure([selecteur])` — empreinte **structurelle** de l'arbre DOM (ou du
/// sous-arbre `selecteur`) : liste de descripteurs `"profondeur:balise#id.classes"`
/// en ordre document. À capturer avant/après une action puis comparer via `dom_diff`.
pub fn dom_structure(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = args.first().map(|v| v.to_display()).filter(|s| !s.is_empty());
    with_tab(line, |tab| {
        let racine = match &sel {
            Some(s) => format!("document.querySelector({})", js_str(s)),
            None => "document.body".to_string(),
        };
        let code = format!("JSON.stringify((function(root){{ if(!root) return []; var out=[]; \
            function walk(el, d){{ var s=el.tagName.toLowerCase(); if(el.id) s+='#'+el.id; \
              if(el.className && typeof el.className==='string'){{ \
                var c=el.className.trim().split(/\\s+/).filter(Boolean); if(c.length) s+='.'+c.join('.'); }} \
              out.push(d+':'+s); \
              for(var i=0;i<el.children.length;i++) walk(el.children[i], d+1); }} \
            walk(root, 0); return out; }})({racine}))");
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : lecture de la structure DOM échouée : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::String(s)) => {
                Ok(json_to_value(serde_json::from_str(&s).unwrap_or(serde_json::Value::Null)))
            }
            _ => Ok(Value::List(FariList(Arc::new(Mutex::new(vec![]))))),
        }
    })
}

/// `dom_diff(structure_a, structure_b)` — compare deux empreintes `dom_structure`
/// (multi-ensembles de descripteurs) et renvoie `{ajouts, retraits, identique}`
/// (éléments apparus / disparus). Opération pure (sans navigateur).
pub fn dom_diff(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let liste = |i: usize| -> FariResult<Vec<String>> {
        match args.get(i) {
            Some(Value::List(l)) => Ok(l.0.lock().unwrap().iter().map(|v| v.to_display()).collect()),
            _ => Err(FariError::at("dom_diff(a, b): deux listes (dom_structure) attendues.", line)),
        }
    };
    let (a, b) = (liste(0)?, liste(1)?);
    // Multi-ensemble : compte net (b − a) par descripteur, en préservant l'ordre.
    let mut net: IndexMap<String, i64> = IndexMap::new();
    for s in &a { *net.entry(s.clone()).or_insert(0) -= 1; }
    for s in &b { *net.entry(s.clone()).or_insert(0) += 1; }
    let mut ajouts = Vec::new();
    let mut retraits = Vec::new();
    for (k, n) in &net {
        for _ in 0..n.unsigned_abs() {
            if *n > 0 { ajouts.push(Value::Str(k.clone())); }
            else if *n < 0 { retraits.push(Value::Str(k.clone())); }
        }
    }
    let mut m = IndexMap::new();
    let identique = ajouts.is_empty() && retraits.is_empty();
    m.insert("ajouts".to_string(), Value::List(FariList(Arc::new(Mutex::new(ajouts)))));
    m.insert("retraits".to_string(), Value::List(FariList(Arc::new(Mutex::new(retraits)))));
    m.insert("identique".to_string(), Value::Bool(identique));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

/// `dom_surligner(empreinte_avant[, couleur])` — compare la structure **actuelle** du
/// DOM à l'empreinte `dom_structure` `empreinte_avant`, et **surligne dans la page**
/// (contour, `couleur` par défaut « red ») les éléments **apparus** depuis. Utile pour
/// visualiser un changement avant une capture. Renvoie le nombre d'éléments surlignés.
pub fn dom_surligner(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let avant: Vec<String> = match args.first() {
        Some(Value::List(l)) => l.0.lock().unwrap().iter().map(|v| v.to_display()).collect(),
        _ => return Err(FariError::at("dom_surligner(empreinte_avant): liste attendue.", line)),
    };
    let couleur = args.get(1).map(|v| v.to_display()).filter(|s| !s.is_empty())
        .unwrap_or_else(|| "red".to_string());
    let avant_json = serde_json::to_string(&avant).unwrap_or_else(|_| "[]".to_string());
    let couleur = couleur.replace(['\'', '\\', ';'], ""); // hygiène CSS minimale
    with_tab(line, |tab| {
        // Re-parcourt le DOM, calcule les descripteurs, et contoure le surplus (net
        // b−a) par descripteur, dans l'ordre document.
        let code = format!("JSON.stringify((function(avant){{ \
            var ca={{}}; avant.forEach(function(s){{ca[s]=(ca[s]||0)+1;}}); \
            function desc(el){{ var s=el.tagName.toLowerCase(); if(el.id) s+='#'+el.id; \
              if(el.className && typeof el.className==='string'){{ \
                var c=el.className.trim().split(/\\s+/).filter(Boolean); if(c.length) s+='.'+c.join('.'); }} return s; }} \
            var items=[]; function walk(el,d){{ items.push([d+':'+desc(el), el]); \
              for(var i=0;i<el.children.length;i++) walk(el.children[i],d+1); }} \
            walk(document.body,0); \
            var cc={{}}; items.forEach(function(it){{cc[it[0]]=(cc[it[0]]||0)+1;}}); \
            var used={{}}, n=0; \
            items.forEach(function(it){{ var s=it[0], surplus=(cc[s]||0)-(ca[s]||0); \
              if(surplus>0){{ var u=used[s]||0; if(u<surplus){{ \
                it[1].style.outline='3px solid {couleur}'; it[1].style.outlineOffset='1px'; \
                used[s]=u+1; n++; }} }} }}); \
            return n; }})({avant_json}))");
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : surlignage DOM échoué : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::String(s)) => Ok(Value::Int(s.trim().parse().unwrap_or(0))),
            _ => Ok(Value::Int(0)),
        }
    })
}

/// JS (fragment) définissant `desc(el)` = descripteur `balise#id.classes`.
const DESC_JS: &str = "function desc(el){ var s=el.tagName.toLowerCase(); if(el.id) s+='#'+el.id; \
    if(el.className && typeof el.className==='string'){ \
      var c=el.className.trim().split(/\\s+/).filter(Boolean); if(c.length) s+='.'+c.join('.'); } return s; }";

/// `dom_instantane([selecteur])` — instantané **positionnel** du DOM : liste de dicts
/// `{cle, x, y, l, h}` (descripteur `"profondeur:balise#id.classes"` + rectangle en
/// coordonnées viewport) en ordre document. À comparer via `dom_fantomes`.
pub fn dom_instantane(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = args.first().map(|v| v.to_display()).filter(|s| !s.is_empty());
    with_tab(line, |tab| {
        let racine = match &sel {
            Some(s) => format!("document.querySelector({})", js_str(s)),
            None => "document.body".to_string(),
        };
        let code = format!("JSON.stringify((function(root){{ if(!root) return []; var out=[]; {DESC_JS} \
            function walk(el,d){{ var r=el.getBoundingClientRect(); \
              out.push({{cle:d+':'+desc(el), x:Math.round(r.left), y:Math.round(r.top), \
                l:Math.round(r.width), h:Math.round(r.height)}}); \
              for(var i=0;i<el.children.length;i++) walk(el.children[i], d+1); }} \
            walk(root, 0); return out; }})({racine}))");
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : instantané DOM échoué : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::String(s)) =>
                Ok(json_to_value(serde_json::from_str(&s).unwrap_or(serde_json::Value::Null))),
            _ => Ok(Value::List(FariList(Arc::new(Mutex::new(vec![]))))),
        }
    })
}

/// `dom_fantomes(instantane_avant[, couleur])` — compare le DOM **actuel** à l'instantané
/// positionnel `instantane_avant` (`dom_instantane`) et dessine des **marqueurs fantômes**
/// (rectangles en pointillés, `couleur` défaut « red ») à l'ancienne place des éléments
/// **retirés**. Renvoie le nombre de fantômes. (`dom_effacer_marques()` les retire.)
pub fn dom_fantomes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let avant = match args.first() {
        Some(Value::List(l)) => l.0.lock().unwrap().clone(),
        _ => return Err(FariError::at("dom_fantomes(instantane_avant): liste attendue.", line)),
    };
    let couleur = args.get(1).map(|v| v.to_display()).filter(|s| !s.is_empty())
        .unwrap_or_else(|| "red".to_string()).replace(['\'', '\\', ';'], "");
    // Instantané précédent : (cle, x, y, l, h).
    let mut instants: Vec<(String, i64, i64, i64, i64)> = Vec::new();
    for v in &avant {
        if let Value::Dict(d) = v {
            let m = d.0.lock().unwrap();
            let gi = |k: &str| m.get(k).and_then(|v| v.to_int()).unwrap_or(0);
            instants.push((m.get("cle").map(|v| v.to_display()).unwrap_or_default(),
                           gi("x"), gi("y"), gi("l"), gi("h")));
        }
    }
    with_tab(line, |tab| {
        // Descripteurs actuels (multi-ensemble).
        let code = format!("JSON.stringify((function(root){{ if(!root) return []; var out=[]; {DESC_JS} \
            function walk(el,d){{ out.push(d+':'+desc(el)); \
              for(var i=0;i<el.children.length;i++) walk(el.children[i], d+1); }} \
            walk(root, 0); return out; }})(document.body))");
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : lecture du DOM échouée : {e}"), line))?;
        let actuels: Vec<String> = match r.value {
            Some(serde_json::Value::String(s)) => serde_json::from_str(&s).unwrap_or_default(),
            _ => Vec::new(),
        };
        // Budget de retraits par descripteur = max(0, avant − actuel).
        let mut budget: IndexMap<String, i64> = IndexMap::new();
        for (cle, ..) in &instants { *budget.entry(cle.clone()).or_insert(0) += 1; }
        for k in &actuels { if let Some(n) = budget.get_mut(k) { *n -= 1; } }
        // Rectangles des instances retirées (dans l'ordre de l'instantané).
        let mut rects: Vec<[i64; 4]> = Vec::new();
        for (cle, x, y, l, h) in &instants {
            if let Some(n) = budget.get_mut(cle) {
                if *n > 0 { rects.push([*x, *y, *l, *h]); *n -= 1; }
            }
        }
        let rects_json = serde_json::to_string(&rects).unwrap_or_else(|_| "[]".to_string());
        let inject = format!("JSON.stringify((function(rs){{ rs.forEach(function(r){{ \
            var g=document.createElement('div'); g.className='__fari_fantome'; \
            g.style.cssText='position:fixed;z-index:2147483645;pointer-events:none;border:2px dashed {couleur};\
background:rgba(200,0,0,.08);left:'+r[0]+'px;top:'+r[1]+'px;width:'+r[2]+'px;height:'+r[3]+'px'; \
            (document.body||document.documentElement).appendChild(g); }}); return rs.length; }})({rects_json}))");
        let _ = tab.evaluate(&inject, false);
        Ok(Value::Int(rects.len() as i64))
    })
}

/// `dom_effacer_marques()` — retire les marqueurs fantômes et les contours de surlignage.
pub fn dom_effacer_marques(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_tab(line, |tab| {
        tab.evaluate("(function(){ document.querySelectorAll('.__fari_fantome').forEach(function(e){e.remove();}); \
            document.querySelectorAll('[style]').forEach(function(e){ if(e.style.outline) e.style.outline=''; }); \
            return true; })()", false).map_err(|e| FariError::at(
            format!("Navigateur : effacement des marques échoué : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// Évalue une expression JS **dans le contexte d'un cadre** (`<iframe>`) désigné
/// par un sélecteur CSS : localise le cadre (`DOM.describeNode` → frameId), crée
/// un monde isolé dedans (`Page.createIsolatedWorld`, partageant le DOM du cadre),
/// puis évalue (`Runtime.evaluate`, valeur par référence JSON). Gère les cadres
/// same-origin comme cross-origin (OOPIF), le monde isolé contournant les
/// restrictions same-origin d'un accès via `contentWindow`.
fn eval_in_frame(tab: &Arc<Tab>, sel: &str, code: &str, line: usize) -> FariResult<Value> {
    let el = tab.find_element(sel).map_err(|_| FariError::at(
        format!("Navigateur : cadre introuvable : {sel}"), line))?;
    let frame_id = el.get_description().map_err(|e| FariError::at(
        format!("Navigateur : description du cadre « {sel} » échouée : {e}"), line))?
        .frame_id.ok_or_else(|| FariError::at(
            format!("Navigateur : « {sel} » n'est pas un cadre (<iframe>)."), line))?;
    let world = tab.call_method(CreateIsolatedWorld {
        frame_id, world_name: Some("fari".to_string()), grant_univeral_access: Some(true),
    }).map_err(|e| FariError::at(
        format!("Navigateur : accès au cadre « {sel} » impossible : {e}"), line))?;
    let r = tab.call_method(Evaluate {
        expression: code.to_string(),
        context_id: Some(world.execution_context_id),
        return_by_value: Some(true),
        await_promise: Some(true),
        object_group: None, include_command_line_api: None, silent: None,
        generate_preview: None, user_gesture: None, throw_on_side_effect: None,
        timeout: None, disable_breaks: None, repl_mode: None,
        allow_unsafe_eval_blocked_by_csp: None, unique_context_id: None,
        serialization_options: None,
    }).map_err(|e| FariError::at(
        format!("Navigateur : exécution dans le cadre « {sel} » échouée : {e}"), line))?;
    if let Some(exc) = r.exception_details {
        return Err(FariError::at(
            format!("Navigateur : erreur JS dans le cadre « {sel} » : {}", exc.text), line));
    }
    Ok(r.result.value.map(json_to_value).unwrap_or(Value::Null))
}

/// `cadre_executa(cadre, code)` — évalue une **expression** JS dans le contexte
/// du `<iframe>` désigné par le sélecteur `cadre`, et renvoie sa valeur (JSON).
/// Équivalent d'`executa` mais porté sur un cadre (y compris cross-origin).
pub fn cadre_executa(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "cadre_executa(cadre, code)", line)?;
    let code = arg_str(&args, 1, "cadre_executa(cadre, code)", line)?;
    with_tab(line, |tab| eval_in_frame(tab, &sel, &code, line))
}

/// `cadre_lit(cadre, sous_selecteur)` — texte du premier élément correspondant à
/// `sous_selecteur` **à l'intérieur** du `<iframe>` `cadre` (ou `nul` si absent).
pub fn cadre_lit(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "cadre_lit(cadre, sous_selecteur)", line)?;
    let sous = arg_str(&args, 1, "cadre_lit(cadre, sous_selecteur)", line)?;
    with_tab(line, |tab| {
        let code = format!(
            "(function(){{ const e = document.querySelector({}); return e ? e.innerText : null; }})()",
            js_str(&sous));
        eval_in_frame(tab, &sel, &code, line)
    })
}

/// `cadre_visita(cadre, url)` — charge `url` **dans** le `<iframe>` `cadre` (en
/// affectant son `src` depuis le contexte parent — autorisé même cross-origin).
/// Renvoie `vrai` (lève si le cadre est introuvable). Faire suivre d'un
/// `atende_cadre` si le contenu se charge de façon asynchrone.
pub fn cadre_visita(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "cadre_visita(cadre, url)", line)?;
    let url = arg_str(&args, 1, "cadre_visita(cadre, url)", line)?;
    with_tab(line, |tab| {
        let code = format!(
            "(function(){{ const f = document.querySelector({}); \
               if (!f || f.tagName !== 'IFRAME') return false; f.src = {}; return true; }})()",
            js_str(&sel), js_str(&url));
        let r = tab.evaluate(&code, false).map_err(|e| FariError::at(
            format!("Navigateur : navigation du cadre « {sel} » échouée : {e}"), line))?;
        match r.value {
            Some(serde_json::Value::Bool(true)) => Ok(Value::Bool(true)),
            _ => Err(FariError::at(
                format!("Navigateur : « {sel} » n'est pas un cadre (<iframe>)."), line)),
        }
    })
}

/// `atende_cadre(cadre, sous_selecteur[, ms])` — attend qu'un élément
/// `sous_selecteur` apparaisse **à l'intérieur** du `<iframe>` `cadre` (défaut
/// 10 000 ms). Renvoie `vrai`, ou lève si le délai est dépassé. Utile quand le
/// contenu d'un cadre se charge de façon asynchrone.
pub fn atende_cadre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let sel = arg_str(&args, 0, "atende_cadre(cadre, sous_selecteur)", line)?;
    let sous = arg_str(&args, 1, "atende_cadre(cadre, sous_selecteur)", line)?;
    let ms = args.get(2).and_then(|v| v.to_int()).filter(|n| *n > 0).unwrap_or(10_000) as u64;
    let code = format!("document.querySelector({}) !== null", js_str(&sous));
    let deadline = Instant::now() + Duration::from_millis(ms);
    loop {
        // Chaque tour recrée un monde isolé : le cadre peut ne pas être prêt aux
        // premiers essais (erreur tolérée jusqu'au délai).
        match with_tab(line, |tab| eval_in_frame(tab, &sel, &code, line)) {
            Ok(Value::Bool(true)) => return Ok(Value::Bool(true)),
            Ok(_) => {}
            Err(e) => if Instant::now() >= deadline { return Err(e); },
        }
        if Instant::now() >= deadline {
            return Err(FariError::at(
                format!("Navigateur : délai dépassé ({ms} ms), « {sous} » absent du cadre « {sel} »."), line));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ─── Onglets multiples ──────────────────────────────────────────────────────

/// `onglet_nouveau([url])` — ouvre un nouvel onglet (et y navigue si `url` est
/// donnée), le rend actif ; renvoie son numéro (base-1).
pub fn onglet_nouveau(args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_session(line, |s| {
        let tab = s.browser.new_tab().map_err(|e| FariError::at(
            format!("Navigateur : ouverture d'un onglet échouée : {e}"), line))?;
        s.tabs.push(tab);
        s.active = s.tabs.len() - 1;
        let _ = s.tabs[s.active].bring_to_front();
        if let Some(u) = args.first().map(|v| v.to_display()).filter(|u| !u.is_empty()) {
            let t = &s.tabs[s.active];
            t.navigate_to(&u).and_then(|t| t.wait_until_navigated()).map_err(|e| FariError::at(
                format!("Navigateur : navigation vers {u} échouée : {e}"), line))?;
        }
        Ok(Value::Int(s.tabs.len() as i64))
    })
}

/// `onglet(n)` — bascule sur l'onglet n (base-1) et l'amène au premier plan.
pub fn onglet(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at("onglet(n): numéro d'onglet requis.", line))?;
    with_session(line, |s| {
        if n < 1 || n as usize > s.tabs.len() {
            return Err(FariError::at(
                format!("onglet({n}): il y a {} onglet(s) ouvert(s).", s.tabs.len()), line));
        }
        s.active = (n - 1) as usize;
        let _ = s.tabs[s.active].bring_to_front();
        Ok(Value::Bool(true))
    })
}

/// `onglets()` — nombre d'onglets ouverts.
pub fn onglets(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_session(line, |s| Ok(Value::Int(s.tabs.len() as i64)))
}

/// `onglet_fermer()` — ferme l'onglet actif ; renvoie le nombre d'onglets restants.
pub fn onglet_fermer(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    with_session(line, |s| {
        if s.tabs.is_empty() { return Ok(Value::Int(0)); }
        let t = s.tabs.remove(s.active);
        let _ = t.close(false);
        if s.active >= s.tabs.len() {
            s.active = s.tabs.len().saturating_sub(1);
        }
        Ok(Value::Int(s.tabs.len() as i64))
    })
}

/// `navigateur_fermer()` — ferme tous les onglets et le navigateur (relâche la session).
pub fn fermer(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    SESSION.with(|cell| { cell.lock().unwrap().take(); }); // drop → ferme Chromium
    Ok(Value::Null)
}
