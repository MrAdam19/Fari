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

use std::cell::RefCell;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use headless_chrome::{Browser, LaunchOptions, Tab};
use headless_chrome::protocol::cdp::Page::{CaptureScreenshotFormatOption, Viewport};

use crate::error::{FariError, FariResult};
use crate::value::{Value, FariList};
use super::io::json_to_value;

/// Session navigateur : le `Browser` maintient Chromium en vie ; on gère nous-
/// mêmes la liste des onglets et l'onglet actif (base-1 côté Fari).
struct Session {
    browser: Browser,
    tabs: Vec<Arc<Tab>>,
    active: usize,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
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
        // `path` None + feature "fetch" → headless_chrome télécharge un
        // Chromium-for-Testing (révision figée) et le met en cache. Utile
        // quand le Chromium système est absent ou cassé (ex. Crostini).
        builder.path(None);
    } else {
        builder.path(Some(PathBuf::from(&want)));
    }
    let opts = builder.build()
        .map_err(|e| FariError::at(format!("Configuration du navigateur invalide : {e}"), line))?;
    let browser = Browser::new(opts).map_err(|e| FariError::at(
        format!("Impossible de lancer le navigateur Chromium ({want}) : {e}"), line))?;
    let tab = browser.new_tab().map_err(|e| FariError::at(
        format!("Impossible d'ouvrir un onglet : {e}"), line))?;
    Ok((browser, tab))
}

/// Exécute `f` avec la session (lancement paresseux de Chromium au 1er appel).
fn with_session<T>(line: usize, f: impl FnOnce(&mut Session) -> FariResult<T>) -> FariResult<T> {
    SESSION.with(|cell| {
        let mut guard = cell.borrow_mut();
        if guard.is_none() {
            let (browser, tab) = launch(line)?;
            *guard = Some(Session { browser, tabs: vec![tab], active: 0 });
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
        Ok(Value::List(FariList(Rc::new(RefCell::new(vals)))))
    })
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
    SESSION.with(|cell| { cell.borrow_mut().take(); }); // drop → ferme Chromium
    Ok(Value::Null)
}
