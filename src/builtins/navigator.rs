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
use std::sync::Arc;
use std::time::Duration;

use headless_chrome::{Browser, LaunchOptions, Tab};
use headless_chrome::protocol::cdp::Page::CaptureScreenshotFormatOption;

use crate::error::{FariError, FariResult};
use crate::value::Value;

thread_local! {
    /// Session courante : le `Browser` maintient le process Chromium en vie.
    static SESSION: RefCell<Option<(Browser, Arc<Tab>)>> = const { RefCell::new(None) };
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

/// Exécute `f` avec l'onglet courant, en lançant Chromium au premier appel.
fn with_tab<T>(line: usize, f: impl FnOnce(&Arc<Tab>) -> FariResult<T>) -> FariResult<T> {
    SESSION.with(|cell| {
        let mut guard = cell.borrow_mut();
        if guard.is_none() {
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
            *guard = Some((browser, tab));
        }
        let (_browser, tab) = guard.as_ref().unwrap();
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
        // Affectation nette + dispatch d'événements (fragment JS exécuté sur l'élément).
        el.call_js_fn(
            "function(v){ if ('value' in this) this.value = v; else this.textContent = v; \
             this.dispatchEvent(new Event('input',  { bubbles: true })); \
             this.dispatchEvent(new Event('change', { bubbles: true })); return true; }",
            vec![serde_json::Value::String(txt.clone())],
            false,
        ).map_err(|e| FariError::at(
            format!("Navigateur : saisie échouée sur {sel} : {e}"), line))?;
        Ok(Value::Bool(true))
    })
}

/// `captura(chemin)` — enregistre une capture d'écran de la page dans `chemin`
/// (PNG, ou JPEG si le chemin finit par `.jpg`/`.jpeg`) ; renvoie le chemin écrit.
pub fn captura(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let chemin = arg_str(&args, 0, "captura(chemin)", line)?;
    let bas = chemin.to_lowercase();
    let format = if bas.ends_with(".jpg") || bas.ends_with(".jpeg") {
        CaptureScreenshotFormatOption::Jpeg
    } else {
        CaptureScreenshotFormatOption::Png
    };
    with_tab(line, |tab| {
        let data = tab.capture_screenshot(format, None, None, true)
            .map_err(|e| FariError::at(format!("Navigateur : capture échouée : {e}"), line))?;
        std::fs::write(&chemin, &data).map_err(|e| FariError::at(
            format!("Navigateur : écriture de la capture '{chemin}' échouée : {e}"), line))?;
        Ok(Value::Str(chemin.clone()))
    })
}

/// `navigateur_fermer()` — ferme l'onglet et le navigateur (relâche la session).
pub fn fermer(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    SESSION.with(|cell| { cell.borrow_mut().take(); }); // drop → ferme Chromium
    Ok(Value::Null)
}
