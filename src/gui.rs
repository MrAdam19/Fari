//! GUI — pur Rust (`egui`/`eframe`, X11/Wayland via `winit`).
//!
//! **Tier 1** (`gui_message`/`gui_confirmer`/`gui_saisir`/`gui_formulaire`) :
//! modèle bloquant, chaque verbe ouvre une fenêtre, attend sa fermeture
//! (bouton ou croix), puis renvoie une valeur — aucun callback.
//!
//! **Tier 2** (`gui_fenetre`) : fenêtre réactive. Les widgets peuvent
//! déclarer des callbacks Fari (`on_clic`/`on_change`) rappelés en
//! **réentrance synchrone, sur le même thread** — `eframe::run_native`
//! (mode `run_and_return`, la valeur par défaut de `NativeOptions`) bloque le
//! thread appelant dans sa propre boucle d'événements, il n'y a jamais de
//! thread séparé, donc `FenetreApp` peut porter un simple emprunt
//! `&mut Interpreter` (aucun `unsafe`), exactement comme `filtrer`/
//! `cartographier` (`src/builtins/algo.rs`) reçoivent `interp: &mut
//! Interpreter` pour rappeler une lambda. L'état de la fenêtre (`etat`, un
//! dict Fari) est partagé par nature : `FariDict` est déjà `Arc<Mutex<...>>`
//! en interne, donc un thread Fari (`fil`) qui lit/écrit le même dict en
//! parallèle voit les mutations de la fenêtre et vice-versa, sans primitive
//! de partage supplémentaire.
//!
//! Nécessite un serveur d'affichage (X11/Wayland) : erreur claire si absent,
//! pas de panique.

use crate::value::Verrou as _;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{FariDict, FariFunc, Value};

fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument {} (texte) requis.", fname, i + 1), line))
}

#[derive(Clone)]
enum FieldKind {
    Texte,
    Entier,
    Reel,
    Case,
    Liste(Vec<String>),
}

#[derive(Clone)]
struct FieldSpec {
    nom: String,
    label: String,
    kind: FieldKind,
    defaut: String,
}

fn parse_field_specs(champs: &Value, line: usize) -> FariResult<Vec<FieldSpec>> {
    let Value::List(list) = champs else {
        return Err(FariError::at("gui_formulaire(): 'champs' doit être une liste de dicts.", line));
    };
    let items = list.0.verrou().clone();
    items.iter().map(|item| {
        let Value::Dict(d) = item else {
            return Err(FariError::at("gui_formulaire(): chaque champ doit être un dict {nom, label, type, defaut}.", line));
        };
        let d = d.0.verrou();
        let nom = d.get("nom").map(|v| v.to_display())
            .ok_or_else(|| FariError::at("gui_formulaire(): champ sans 'nom'.", line))?;
        let label = d.get("label").map(|v| v.to_display()).unwrap_or_else(|| nom.clone());
        let type_str = d.get("type").map(|v| v.to_display()).unwrap_or_else(|| "texte".to_string());
        let defaut = d.get("defaut").map(|v| v.to_display()).unwrap_or_default();
        let kind = match type_str.as_str() {
            "texte" => FieldKind::Texte,
            "entier" => FieldKind::Entier,
            "reel" => FieldKind::Reel,
            "case" => FieldKind::Case,
            "liste" => {
                let options: Vec<String> = match d.get("options") {
                    Some(Value::List(l)) => l.elements().iter().map(|v| v.to_display()).collect(),
                    _ => return Err(FariError::at(format!("gui_formulaire(): champ '{}' de type 'liste' requiert 'options'.", nom), line)),
                };
                FieldKind::Liste(options)
            }
            other => return Err(FariError::at(format!("gui_formulaire(): type de champ '{}' inconnu (texte/entier/reel/case/liste).", other), line)),
        };
        Ok(FieldSpec { nom, label, kind, defaut })
    }).collect()
}

enum DialogKind {
    Message { texte: String },
    Confirmer { texte: String },
    Saisir { label: String, defaut: String },
    Formulaire { champs: Vec<FieldSpec> },
}

enum Outcome {
    Annule,
    Ok,
    Bool(bool),
    Texte(String),
    Champs(IndexMap<String, String>),
}

/// État des widgets de saisie — vecteur parallèle à `champs` pour le
/// formulaire, une seule valeur pour la saisie simple.
struct DialogApp {
    kind: DialogKind,
    text_value: String,
    field_values: Vec<String>,
    field_bools: Vec<bool>,
    outcome: Arc<Mutex<Option<Outcome>>>,
    done: bool,
}

impl DialogApp {
    fn new(kind: DialogKind, outcome: Arc<Mutex<Option<Outcome>>>) -> Self {
        let (text_value, field_values, field_bools) = match &kind {
            DialogKind::Saisir { defaut, .. } => (defaut.clone(), vec![], vec![]),
            DialogKind::Formulaire { champs } => (
                String::new(),
                champs.iter().map(|f| f.defaut.clone()).collect(),
                champs.iter().map(|f| f.defaut == "vrai").collect(),
            ),
            _ => (String::new(), vec![], vec![]),
        };
        DialogApp { kind, text_value, field_values, field_bools, outcome, done: false }
    }

    fn finish(&mut self, ctx: &egui::Context, outcome: Outcome) {
        *self.outcome.verrou() = Some(outcome);
        self.done = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for DialogApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.done {
            *self.outcome.verrou() = Some(Outcome::Annule);
            self.done = true;
        }

        egui::CentralPanel::default().show(ui, |ui| {
            match &self.kind {
                DialogKind::Message { texte } => {
                    ui.label(texte.as_str());
                    ui.add_space(8.0);
                    if ui.button("OK").clicked() {
                        self.finish(&ctx, Outcome::Ok);
                    }
                }
                DialogKind::Confirmer { texte } => {
                    ui.label(texte.as_str());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() { self.finish(&ctx, Outcome::Bool(true)); }
                        if ui.button("Annuler").clicked() { self.finish(&ctx, Outcome::Bool(false)); }
                    });
                }
                DialogKind::Saisir { label, .. } => {
                    ui.label(label.as_str());
                    ui.text_edit_singleline(&mut self.text_value);
                    ui.add_space(8.0);
                    let text = self.text_value.clone();
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() { self.finish(&ctx, Outcome::Texte(text)); }
                        if ui.button("Annuler").clicked() { self.finish(&ctx, Outcome::Annule); }
                    });
                }
                DialogKind::Formulaire { champs } => {
                    let champs = champs.clone();
                    for (i, f) in champs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(&f.label);
                            match &f.kind {
                                FieldKind::Case => {
                                    ui.checkbox(&mut self.field_bools[i], "");
                                }
                                FieldKind::Liste(options) => {
                                    let current = self.field_values[i].clone();
                                    egui::ComboBox::from_id_salt(format!("champ_{}", f.nom))
                                        .selected_text(if current.is_empty() { options.first().cloned().unwrap_or_default() } else { current })
                                        .show_ui(ui, |ui| {
                                            for opt in options {
                                                ui.selectable_value(&mut self.field_values[i], opt.clone(), opt);
                                            }
                                        });
                                }
                                _ => {
                                    ui.text_edit_singleline(&mut self.field_values[i]);
                                }
                            }
                        });
                    }
                    ui.add_space(8.0);
                    let mut ok_clicked = false;
                    let mut cancel_clicked = false;
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() { ok_clicked = true; }
                        if ui.button("Annuler").clicked() { cancel_clicked = true; }
                    });
                    if ok_clicked {
                        let mut map = IndexMap::new();
                        for (i, f) in champs.iter().enumerate() {
                            let val = match &f.kind {
                                FieldKind::Case => if self.field_bools[i] { "vrai" } else { "faux" }.to_string(),
                                FieldKind::Liste(options) => {
                                    let v = &self.field_values[i];
                                    if v.is_empty() { options.first().cloned().unwrap_or_default() } else { v.clone() }
                                }
                                _ => self.field_values[i].clone(),
                            };
                            map.insert(f.nom.clone(), val);
                        }
                        self.finish(&ctx, Outcome::Champs(map));
                    } else if cancel_clicked {
                        self.finish(&ctx, Outcome::Annule);
                    }
                }
            }
        });
    }
}

fn run_dialog(titre: &str, kind: DialogKind) -> Result<Outcome, String> {
    let outcome = Arc::new(Mutex::new(None));
    let app = DialogApp::new(kind, outcome.clone());
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([420.0, 220.0]),
        ..Default::default()
    };
    crate::fenetres::Fenetre::ouvrir(titre, native_options, move |_cc| Ok(app))
        .and_then(crate::fenetres::Fenetre::executer)
        .map_err(|e| format!("fenêtre GUI : {e}"))?;
    let result = outcome.verrou().take().unwrap_or(Outcome::Annule);
    Ok(result)
}

pub fn gui_message(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let titre = str_arg(&args, 0, "gui_message", line)?;
    let texte = str_arg(&args, 1, "gui_message", line)?;
    run_dialog(&titre, DialogKind::Message { texte }).map_err(|e| FariError::at(e, line))?;
    Ok(Value::Null)
}

pub fn gui_confirmer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let titre = str_arg(&args, 0, "gui_confirmer", line)?;
    let texte = str_arg(&args, 1, "gui_confirmer", line)?;
    let outcome = run_dialog(&titre, DialogKind::Confirmer { texte }).map_err(|e| FariError::at(e, line))?;
    Ok(Value::Bool(matches!(outcome, Outcome::Bool(true))))
}

pub fn gui_saisir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let titre = str_arg(&args, 0, "gui_saisir", line)?;
    let label = str_arg(&args, 1, "gui_saisir", line)?;
    let defaut = args.get(2).map(|v| v.to_display()).unwrap_or_default();
    let outcome = run_dialog(&titre, DialogKind::Saisir { label, defaut }).map_err(|e| FariError::at(e, line))?;
    match outcome {
        Outcome::Texte(s) => Ok(Value::Str(s)),
        _ => Ok(Value::Null),
    }
}

/// Convertit les valeurs brutes (texte) saisies dans le formulaire vers les
/// `Value` Fari typées selon la déclaration des champs — pure et testable
/// indépendamment de l'affichage réel de la fenêtre (aucun widget ici).
fn build_result_dict(field_kinds: &[(String, FieldKind)], raw: &IndexMap<String, String>) -> Value {
    let mut map = IndexMap::new();
    for (nom, kind) in field_kinds {
        let raw_val = raw.get(nom).cloned().unwrap_or_default();
        let v = match kind {
            FieldKind::Case => Value::Bool(raw_val == "vrai"),
            FieldKind::Entier => raw_val.trim().parse::<i64>().map(Value::Int).unwrap_or(Value::Null),
            FieldKind::Reel => raw_val.trim().parse::<f64>().map(Value::Float).unwrap_or(Value::Null),
            FieldKind::Texte | FieldKind::Liste(_) => Value::Str(raw_val),
        };
        map.insert(nom.clone(), v);
    }
    Value::Dict(FariDict::nouveau(map))
}

pub fn gui_formulaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let titre = str_arg(&args, 0, "gui_formulaire", line)?;
    let champs_val = args.get(1)
        .ok_or_else(|| FariError::at("gui_formulaire(): 'champs' (liste de dicts) requis.", line))?;
    let champs = parse_field_specs(champs_val, line)?;
    let field_kinds: Vec<(String, FieldKind)> = champs.iter().map(|f| (f.nom.clone(), f.kind.clone())).collect();
    let outcome = run_dialog(&titre, DialogKind::Formulaire { champs }).map_err(|e| FariError::at(e, line))?;
    match outcome {
        Outcome::Champs(raw) => Ok(build_result_dict(&field_kinds, &raw)),
        _ => Ok(Value::Null),
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tier 2 — fenêtre réactive avec callbacks Fari (`gui_fenetre`)
// ═══════════════════════════════════════════════════════════════════════

#[derive(Clone)]
enum WidgetKind {
    Etiquette { texte: Option<String>, cle: Option<String>, gros: bool },
    Bouton { texte: String, on_clic: Option<Arc<FariFunc>>, ferme: bool },
    Case { cle: String, label: String, on_change: Option<Arc<FariFunc>> },
    ChampTexte { cle: String, label: String, on_change: Option<Arc<FariFunc>> },
    Curseur { cle: String, label: String, min: f64, max: f64, entier: bool, on_change: Option<Arc<FariFunc>> },
    Liste { cle: String, label: String, options: Vec<String>, on_change: Option<Arc<FariFunc>> },
    Separateur,
    /// Ligne horizontale — les `enfants` se disposent côte à côte.
    Ligne(Vec<WidgetKind>),
    /// Colonne verticale — les `enfants` s'empilent (utile imbriquée dans
    /// une `Ligne`, puisque le niveau racine de `gui_fenetre` est déjà
    /// implicitement une colonne).
    Colonne(Vec<WidgetKind>),
    /// Regroupement visuel encadré (`egui::Ui::group`), avec titre optionnel.
    Groupe { titre: Option<String>, enfants: Vec<WidgetKind> },
}

fn opt_func(d: &IndexMap<String, Value>, key: &str) -> Option<Arc<FariFunc>> {
    match d.get(key) {
        Some(Value::Func(f)) => Some(f.clone()),
        _ => None,
    }
}

fn opt_bool(d: &IndexMap<String, Value>, key: &str) -> bool {
    matches!(d.get(key), Some(v) if v.is_truthy())
}

fn opt_f64(d: &IndexMap<String, Value>, key: &str) -> Option<f64> {
    match d.get(key) {
        Some(Value::Int(i)) => Some(*i as f64),
        Some(Value::Float(f)) => Some(*f),
        _ => None,
    }
}

/// Parsing déclaratif liste-de-dicts → widgets typés — pur, testable sans
/// afficher de fenêtre, sur le modèle de `parse_field_specs`.
fn parse_widget_specs(widgets: &Value, line: usize) -> FariResult<Vec<WidgetKind>> {
    let Value::List(list) = widgets else {
        return Err(FariError::at("gui_fenetre(): 'widgets' doit être une liste de dicts.", line));
    };
    let items = list.0.verrou().clone();
    items.iter().map(|item| {
        let Value::Dict(d) = item else {
            return Err(FariError::at("gui_fenetre(): chaque widget doit être un dict {type, ...}.", line));
        };
        let d = d.0.verrou();
        let type_str = d.get("type").map(|v| v.to_display()).unwrap_or_default();
        // « clef », ou « cle », son ancien nom (qui l'emporte si un programme
        // d'avant donne aussi un champ « clef », ignoré jusque-là).
        let cle = d.get("cle").or_else(|| d.get("clef")).map(|v| v.to_display());
        let label = d.get("label").map(|v| v.to_display()).unwrap_or_else(|| cle.clone().unwrap_or_default());
        let texte = d.get("texte").map(|v| v.to_display());
        let on_clic = opt_func(&d, "on_clic");
        let on_change = opt_func(&d, "on_change");
        let ferme = opt_bool(&d, "ferme");
        let gros = opt_bool(&d, "gros");
        match type_str.as_str() {
            "etiquette" => Ok(WidgetKind::Etiquette { texte, cle, gros }),
            "bouton" => Ok(WidgetKind::Bouton {
                texte: texte.ok_or_else(|| FariError::at("gui_fenetre(): widget 'bouton' requiert 'texte'.", line))?,
                on_clic, ferme,
            }),
            "case" => Ok(WidgetKind::Case {
                cle: cle.ok_or_else(|| FariError::at("gui_fenetre(): widget 'case' requiert 'clef'.", line))?,
                label, on_change,
            }),
            "champ_texte" => Ok(WidgetKind::ChampTexte {
                cle: cle.ok_or_else(|| FariError::at("gui_fenetre(): widget 'champ_texte' requiert 'clef'.", line))?,
                label, on_change,
            }),
            "curseur" => {
                let cle = cle.ok_or_else(|| FariError::at("gui_fenetre(): widget 'curseur' requiert 'clef'.", line))?;
                let min = opt_f64(&d, "min")
                    .ok_or_else(|| FariError::at("gui_fenetre(): widget 'curseur' requiert 'min'.", line))?;
                let max = opt_f64(&d, "max")
                    .ok_or_else(|| FariError::at("gui_fenetre(): widget 'curseur' requiert 'max'.", line))?;
                Ok(WidgetKind::Curseur { cle, label, min, max, entier: opt_bool(&d, "entier"), on_change })
            }
            "liste" => {
                let cle = cle.ok_or_else(|| FariError::at("gui_fenetre(): widget 'liste' requiert 'clef'.", line))?;
                let options: Vec<String> = match d.get("options") {
                    Some(Value::List(l)) => l.elements().iter().map(|v| v.to_display()).collect(),
                    _ => return Err(FariError::at("gui_fenetre(): widget 'liste' requiert 'options'.", line)),
                };
                Ok(WidgetKind::Liste { cle, label, options, on_change })
            }
            "separateur" => Ok(WidgetKind::Separateur),
            "ligne" | "colonne" | "groupe" => {
                let enfants_val = d.get("enfants")
                    .ok_or_else(|| FariError::at(format!("gui_fenetre(): widget '{}' requiert 'enfants' (liste de dicts).", type_str), line))?;
                let enfants = parse_widget_specs(enfants_val, line)?;
                match type_str.as_str() {
                    "ligne" => Ok(WidgetKind::Ligne(enfants)),
                    "colonne" => Ok(WidgetKind::Colonne(enfants)),
                    _ => Ok(WidgetKind::Groupe { titre: d.get("titre").map(|v| v.to_display()), enfants }),
                }
            }
            other => Err(FariError::at(
                format!("gui_fenetre(): type de widget '{}' inconnu (etiquette/bouton/case/champ_texte/curseur/liste/separateur/ligne/colonne/groupe).", other),
                line,
            )),
        }
    }).collect()
}

/// Valeur par défaut à insérer dans `etat` pour un widget dont la `cle` est
/// absente — pur, testable, ne s'applique qu'aux widgets porteurs d'état.
fn default_for(w: &WidgetKind) -> Option<(String, Value)> {
    match w {
        WidgetKind::Case { cle, .. } => Some((cle.clone(), Value::Bool(false))),
        WidgetKind::ChampTexte { cle, .. } => Some((cle.clone(), Value::Str(String::new()))),
        WidgetKind::Curseur { cle, min, entier, .. } => {
            Some((cle.clone(), if *entier { Value::Int(*min as i64) } else { Value::Float(*min) }))
        }
        WidgetKind::Liste { cle, options, .. } => {
            Some((cle.clone(), Value::Str(options.first().cloned().unwrap_or_default())))
        }
        WidgetKind::Etiquette { .. } | WidgetKind::Bouton { .. } | WidgetKind::Separateur => None,
        // Les conteneurs n'ont pas de valeur propre — leurs enfants sont
        // visités séparément par `seed_defaults`/`collecter_champs_texte`.
        WidgetKind::Ligne(_) | WidgetKind::Colonne(_) | WidgetKind::Groupe { .. } => None,
    }
}

/// N'écrase jamais une valeur déjà présente dans `etat` (le script a pu la
/// préremplir avant d'ouvrir la fenêtre). Traverse récursivement les
/// conteneurs (`ligne`/`colonne`/`groupe`).
///
/// Un `etat` typé (`dict[texte, bool]`…) vérifie tous les défauts avant le
/// premier : un refus le laisse intact.
fn seed_defaults(etat: &FariDict, widgets: &[WidgetKind]) -> FariResult<()> {
    let mut defauts = IndexMap::new();
    defauts_recursif(&mut defauts, widgets);
    defauts.retain(|cle, _| !etat.0.verrou().contains_key(cle));
    etat.poser_toutes("gui_fenetre", defauts)
}

fn defauts_recursif(map: &mut IndexMap<String, Value>, widgets: &[WidgetKind]) {
    for w in widgets {
        match w {
            WidgetKind::Ligne(enfants) | WidgetKind::Colonne(enfants) => defauts_recursif(map, enfants),
            WidgetKind::Groupe { enfants, .. } => defauts_recursif(map, enfants),
            _ => {
                if let Some((cle, defaut)) = default_for(w) {
                    map.entry(cle).or_insert(defaut);
                }
            }
        }
    }
}

/// Rassemble récursivement les `cle` de tous les `champ_texte` (y compris
/// imbriqués dans des conteneurs) avec leur valeur initiale depuis `etat`.
fn collecter_champs_texte(widgets: &[WidgetKind], etat: &FariDict, buffers: &mut HashMap<String, String>) {
    for w in widgets {
        match w {
            WidgetKind::ChampTexte { cle, .. } => {
                let val = etat.0.verrou().get(cle).map(|v| v.to_display()).unwrap_or_default();
                buffers.insert(cle.clone(), val);
            }
            WidgetKind::Ligne(enfants) | WidgetKind::Colonne(enfants) => collecter_champs_texte(enfants, etat, buffers),
            WidgetKind::Groupe { enfants, .. } => collecter_champs_texte(enfants, etat, buffers),
            _ => {}
        }
    }
}

/// Fenêtre réactive : `interp` est un emprunt normal (aucun `unsafe`), valide
/// car `eframe::run_native` (mode `run_and_return`, par défaut) bloque le
/// thread appelant dans sa propre boucle d'événements — les rappels vers les
/// callbacks Fari (`on_clic`/`on_change`) sont donc une réentrance synchrone
/// sur ce même thread, exactement comme `filtrer`/`cartographier`
/// (`src/builtins/algo.rs`) reçoivent `&mut Interpreter` pour rappeler une
/// lambda.
struct FenetreApp<'a> {
    interp: &'a mut Interpreter,
    widgets: Vec<WidgetKind>,
    etat: FariDict,
    /// Indexé par `cle` (pas par position — les widgets peuvent être
    /// imbriqués dans des conteneurs). Initialisé une fois depuis `etat` par
    /// `champ_texte`, puis source de vérité pour la session (pas de re-sync
    /// depuis `etat` à chaque frame, pour ne pas perturber la frappe si un
    /// thread Fari parallèle mute `etat`).
    text_buffers: HashMap<String, String>,
    close_requested: bool,
    error: Arc<Mutex<Option<FariError>>>,
    line: usize,
}

impl FenetreApp<'_> {
    /// Range la nouvelle valeur d'un widget, puis appelle `on_change`. Un
    /// `etat` typé peut la refuser : l'erreur ferme la fenêtre, comme celle
    /// d'un rappel.
    fn changer(&mut self, cle: &str, v: Value, on_change: &Option<Arc<FariFunc>>) {
        if let Err(e) = self.etat.poser("gui_fenetre", cle, v.clone()) {
            *self.error.verrou() = Some(e.with_line(self.line));
            self.close_requested = true;
            return;
        }
        if let Some(f) = on_change {
            self.appeler(f, vec![v]);
        }
    }

    fn appeler(&mut self, f: &Arc<FariFunc>, args: Vec<Value>) -> Option<Value> {
        match self.interp.call_user_func(f, args, self.line) {
            Ok(v) => Some(v),
            Err(e) => {
                *self.error.verrou() = Some(e);
                self.close_requested = true;
                None
            }
        }
    }
}

impl FenetreApp<'_> {
    /// Rendu récursif d'un widget — appelé pour chaque widget de niveau
    /// racine, et récursivement pour les enfants d'un conteneur
    /// (`ligne`/`colonne`/`groupe`).
    fn rendre_widget(&mut self, ui: &mut egui::Ui, w: &WidgetKind) {
        if self.close_requested {
            return;
        }
        match w {
            WidgetKind::Etiquette { texte, cle, gros } => {
                let affiche = match cle {
                    Some(cle) => self.etat.0.verrou().get(cle).map(|v| v.to_display()).unwrap_or_default(),
                    None => texte.clone().unwrap_or_default(),
                };
                if *gros { ui.heading(affiche); } else { ui.label(affiche); }
            }
            WidgetKind::Separateur => {
                ui.separator();
            }
            WidgetKind::Bouton { texte, on_clic, ferme } => {
                if ui.button(texte).clicked() {
                    let mut doit_fermer = *ferme;
                    if let Some(f) = on_clic {
                        if let Some(Value::Bool(false)) = self.appeler(f, vec![]) {
                            doit_fermer = false;
                        }
                    }
                    if doit_fermer {
                        self.close_requested = true;
                    }
                }
            }
            WidgetKind::Case { cle, label, on_change } => {
                let mut val = matches!(self.etat.0.verrou().get(cle), Some(v) if v.is_truthy());
                let response = ui.checkbox(&mut val, label.as_str());
                if response.changed() {
                    self.changer(cle, Value::Bool(val), on_change);
                }
            }
            WidgetKind::ChampTexte { cle, label, on_change } => {
                ui.label(label.as_str());
                let buf = self.text_buffers.entry(cle.clone()).or_default();
                // Largeur bornée plutôt que la largeur disponible par défaut
                // (comportement par défaut d'egui) : sans ça, un seul champ
                // texte dans une `ligne` avale tout l'espace horizontal et
                // pousse les widgets suivants visuellement hors de la fenêtre.
                let response = ui.add(egui::TextEdit::singleline(buf).desired_width(150.0));
                if response.changed() {
                    let nouveau = buf.clone();
                    self.changer(cle, Value::Str(nouveau), on_change);
                }
            }
            WidgetKind::Curseur { cle, label, min, max, entier, on_change } => {
                let courant = match self.etat.0.verrou().get(cle) {
                    Some(Value::Int(n)) => *n as f64,
                    Some(Value::Float(f)) => *f,
                    _ => *min,
                };
                let mut val = courant;
                let response = ui.add(egui::Slider::new(&mut val, *min..=*max).text(label.as_str()));
                if response.changed() {
                    let nouveau = if *entier { Value::Int(val.round() as i64) } else { Value::Float(val) };
                    self.changer(cle, nouveau, on_change);
                }
            }
            WidgetKind::Liste { cle, label, options, on_change } => {
                let courant = self.etat.0.verrou().get(cle).map(|v| v.to_display())
                    .unwrap_or_else(|| options.first().cloned().unwrap_or_default());
                let mut selection = courant.clone();
                ui.horizontal(|ui| {
                    ui.label(label.as_str());
                    egui::ComboBox::from_id_salt(format!("gui_fenetre_{}", cle))
                        .selected_text(selection.clone())
                        .show_ui(ui, |ui| {
                            for opt in options {
                                ui.selectable_value(&mut selection, opt.clone(), opt);
                            }
                        });
                });
                if selection != courant {
                    self.changer(cle, Value::Str(selection), on_change);
                }
            }
            WidgetKind::Ligne(enfants) => {
                let enfants = enfants.clone();
                ui.horizontal(|ui| {
                    for enfant in &enfants {
                        if self.close_requested { break; }
                        self.rendre_widget(ui, enfant);
                    }
                });
            }
            WidgetKind::Colonne(enfants) => {
                let enfants = enfants.clone();
                ui.vertical(|ui| {
                    for enfant in &enfants {
                        if self.close_requested { break; }
                        self.rendre_widget(ui, enfant);
                    }
                });
            }
            WidgetKind::Groupe { titre, enfants } => {
                let titre = titre.clone();
                let enfants = enfants.clone();
                ui.group(|ui| {
                    if let Some(t) = &titre {
                        ui.label(egui::RichText::new(t).strong());
                    }
                    for enfant in &enfants {
                        if self.close_requested { break; }
                        self.rendre_widget(ui, enfant);
                    }
                });
            }
        }
    }
}

impl eframe::App for FenetreApp<'_> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // ~10Hz : réactivité live si un thread Fari parallèle mute `etat`,
        // sans imposer un rendu continu (mode par défaut : sur événement seul).
        ctx.request_repaint_after(Duration::from_millis(100));
        if ctx.input(|i| i.viewport().close_requested()) {
            self.close_requested = true;
        }
        if self.close_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let widgets = self.widgets.clone();
        egui::CentralPanel::default().show(ui, |ui| {
            for w in &widgets {
                if self.close_requested {
                    break;
                }
                self.rendre_widget(ui, w);
            }
        });
    }
}

fn run_fenetre(titre: &str, app: FenetreApp<'_>) -> Result<(), String> {
    let native_options = eframe::NativeOptions {
        // Plus large que le tier 1 (fenêtre simple) : les conteneurs
        // `ligne`/`colonne` juxtaposent des widgets côte à côte, qui ont
        // besoin de plus de place horizontale.
        viewport: egui::ViewportBuilder::default().with_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    crate::fenetres::Fenetre::ouvrir(titre, native_options, move |_cc| Ok(app))
        .and_then(crate::fenetres::Fenetre::executer)
        .map_err(|e| format!("fenêtre GUI : {e}"))
}

pub fn gui_fenetre(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let titre = str_arg(&args, 0, "gui_fenetre", line)?;
    let widgets_val = args.get(1)
        .ok_or_else(|| FariError::at("gui_fenetre(): 'widgets' (liste de dicts) requis.", line))?;
    let widgets = parse_widget_specs(widgets_val, line)?;
    let etat = match args.get(2) {
        Some(Value::Dict(d)) => d.clone(),
        None => FariDict::nouveau(IndexMap::new()),
        _ => return Err(FariError::at("gui_fenetre(): 'etat' doit être un dict.", line)),
    };
    seed_defaults(&etat, &widgets).map_err(|e| e.with_line(line))?;

    let mut text_buffers = HashMap::new();
    collecter_champs_texte(&widgets, &etat, &mut text_buffers);

    let error = Arc::new(Mutex::new(None));
    let app = FenetreApp {
        interp,
        widgets,
        etat: etat.clone(),
        text_buffers,
        close_requested: false,
        error: error.clone(),
        line,
    };

    run_fenetre(&titre, app).map_err(|e| FariError::at(e, line))?;

    if let Some(e) = error.verrou().take() {
        return Err(e);
    }
    Ok(Value::Dict(etat))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::FariList;

    fn dict_field(pairs: &[(&str, Value)]) -> Value {
        let mut m = IndexMap::new();
        for (k, v) in pairs { m.insert(k.to_string(), v.clone()); }
        Value::Dict(FariDict::nouveau(m))
    }

    #[test]
    fn parse_field_specs_types_et_defauts() {
        let champs = Value::List(FariList::nouvelle(vec![
            dict_field(&[("nom", Value::Str("age".into())), ("type", Value::Str("entier".into())), ("defaut", Value::Str("18".into()))]),
            dict_field(&[("nom", Value::Str("actif".into())), ("type", Value::Str("case".into())), ("defaut", Value::Str("vrai".into()))]),
            dict_field(&[("nom", Value::Str("role".into())), ("type", Value::Str("liste".into())),
                ("options", Value::List(FariList::nouvelle(vec![Value::Str("admin".into()), Value::Str("invite".into())])))]),
            dict_field(&[("nom", Value::Str("bio".into()))]), // type par défaut : texte
        ]));
        let specs = parse_field_specs(&champs, 0).expect("parsing valide");
        assert_eq!(specs.len(), 4);
        assert_eq!(specs[0].nom, "age");
        assert!(matches!(specs[0].kind, FieldKind::Entier));
        assert_eq!(specs[0].defaut, "18");
        assert!(matches!(specs[1].kind, FieldKind::Case));
        match &specs[2].kind {
            FieldKind::Liste(opts) => assert_eq!(opts, &vec!["admin".to_string(), "invite".to_string()]),
            _ => panic!("attendu FieldKind::Liste"),
        }
        assert!(matches!(specs[3].kind, FieldKind::Texte));
        assert_eq!(specs[3].label, "bio", "label par défaut = nom si absent");
    }

    #[test]
    fn parse_field_specs_type_inconnu_erreur() {
        let champs = Value::List(FariList::nouvelle(vec![
            dict_field(&[("nom", Value::Str("x".into())), ("type", Value::Str("bidule".into()))]),
        ]));
        assert!(parse_field_specs(&champs, 0).is_err());
    }

    #[test]
    fn parse_field_specs_liste_sans_options_erreur() {
        let champs = Value::List(FariList::nouvelle(vec![
            dict_field(&[("nom", Value::Str("x".into())), ("type", Value::Str("liste".into()))]),
        ]));
        assert!(parse_field_specs(&champs, 0).is_err());
    }

    #[test]
    fn parse_field_specs_champ_sans_nom_erreur() {
        let champs = Value::List(FariList::nouvelle(vec![
            dict_field(&[("label", Value::Str("Sans nom".into()))]),
        ]));
        assert!(parse_field_specs(&champs, 0).is_err());
    }

    #[test]
    fn build_result_dict_convertit_les_types() {
        let field_kinds = vec![
            ("age".to_string(), FieldKind::Entier),
            ("taille".to_string(), FieldKind::Reel),
            ("actif".to_string(), FieldKind::Case),
            ("nom".to_string(), FieldKind::Texte),
            ("role".to_string(), FieldKind::Liste(vec!["admin".to_string()])),
        ];
        let mut raw = IndexMap::new();
        raw.insert("age".to_string(), "42".to_string());
        raw.insert("taille".to_string(), "1.75".to_string());
        raw.insert("actif".to_string(), "vrai".to_string());
        raw.insert("nom".to_string(), "Alice".to_string());
        raw.insert("role".to_string(), "admin".to_string());

        let result = build_result_dict(&field_kinds, &raw);
        let Value::Dict(d) = result else { panic!("attendu un dict") };
        let map = d.0.verrou();
        assert!(matches!(map.get("age"), Some(Value::Int(42))));
        assert!(matches!(map.get("taille"), Some(Value::Float(f)) if (*f - 1.75).abs() < 1e-9));
        assert!(matches!(map.get("actif"), Some(Value::Bool(true))));
        assert!(matches!(map.get("nom"), Some(Value::Str(s)) if s == "Alice"));
        assert!(matches!(map.get("role"), Some(Value::Str(s)) if s == "admin"));
    }

    #[test]
    fn build_result_dict_entier_invalide_devient_null() {
        let field_kinds = vec![("age".to_string(), FieldKind::Entier)];
        let mut raw = IndexMap::new();
        raw.insert("age".to_string(), "pas_un_nombre".to_string());
        let result = build_result_dict(&field_kinds, &raw);
        let Value::Dict(d) = result else { panic!("attendu un dict") };
        let map = d.0.verrou();
        assert!(matches!(map.get("age"), Some(Value::Null)));
    }

    // ── Tier 2 : gui_fenetre ──────────────────────────────────────────

    fn dummy_func() -> Value {
        Value::Func(Arc::new(FariFunc {
            name: "f".to_string(),
            params: vec![],
            param_types: vec![],
            defaults: IndexMap::new(),
            body: vec![],
            captured: IndexMap::new(),
            ret_type: None,
            module: None,
        }))
    }

    fn widgets_list(items: Vec<Value>) -> Value {
        Value::List(FariList::nouvelle(items))
    }

    #[test]
    fn parse_widget_specs_tous_types_valides() {
        let widgets = widgets_list(vec![
            dict_field(&[("type", Value::Str("etiquette".into())), ("texte", Value::Str("Salut".into()))]),
            dict_field(&[("type", Value::Str("bouton".into())), ("texte", Value::Str("OK".into())), ("on_clic", dummy_func())]),
            dict_field(&[("type", Value::Str("case".into())), ("cle", Value::Str("actif".into()))]),
            dict_field(&[("type", Value::Str("champ_texte".into())), ("cle", Value::Str("nom".into()))]),
            dict_field(&[("type", Value::Str("curseur".into())), ("cle", Value::Str("vol".into())), ("min", Value::Int(0)), ("max", Value::Int(100))]),
            dict_field(&[("type", Value::Str("liste".into())), ("cle", Value::Str("role".into())),
                ("options", Value::List(FariList::nouvelle(vec![Value::Str("admin".into()), Value::Str("invite".into())])))]),
            dict_field(&[("type", Value::Str("separateur".into()))]),
        ]);
        let specs = parse_widget_specs(&widgets, 0).expect("parsing valide");
        assert_eq!(specs.len(), 7);
        assert!(matches!(&specs[0], WidgetKind::Etiquette { texte: Some(t), cle: None, .. } if t == "Salut"));
        assert!(matches!(&specs[1], WidgetKind::Bouton { on_clic: Some(_), .. }));
        assert!(matches!(&specs[2], WidgetKind::Case { cle, .. } if cle == "actif"));
        assert!(matches!(&specs[3], WidgetKind::ChampTexte { cle, on_change: None, .. } if cle == "nom"));
        assert!(matches!(&specs[4], WidgetKind::Curseur { min, max, .. } if *min == 0.0 && *max == 100.0));
        assert!(matches!(&specs[5], WidgetKind::Liste { options, .. } if options.len() == 2));
        assert!(matches!(&specs[6], WidgetKind::Separateur));
    }

    /// « clef » est le nom principal du champ, « cle » reste accepté : chaque
    /// widget qui le prend se lit pareil avec l'un ou l'autre.
    #[test]
    fn parse_widget_specs_clef_et_cle() {
        let lire = |nom: &str| {
            let champ = (nom, Value::Str("x".into()));
            let widgets = widgets_list(vec![
                dict_field(&[("type", Value::Str("etiquette".into())), champ.clone()]),
                dict_field(&[("type", Value::Str("case".into())), champ.clone()]),
                dict_field(&[("type", Value::Str("champ_texte".into())), champ.clone()]),
                dict_field(&[("type", Value::Str("curseur".into())), champ.clone(), ("min", Value::Int(0)), ("max", Value::Int(9))]),
                dict_field(&[("type", Value::Str("liste".into())), champ,
                    ("options", Value::List(FariList::nouvelle(vec![Value::Str("a".into())])))]),
            ]);
            parse_widget_specs(&widgets, 0).map_err(|e| e.message)
        };
        for nom in ["clef", "cle"] {
            let specs = lire(nom).unwrap_or_else(|e| panic!("« {nom} » refusé : {e}"));
            assert!(matches!(&specs[0], WidgetKind::Etiquette { cle: Some(c), .. } if c == "x"), "{nom}");
            assert!(matches!(&specs[1], WidgetKind::Case { cle, label, .. } if cle == "x" && label == "x"), "{nom}");
            assert!(matches!(&specs[2], WidgetKind::ChampTexte { cle, .. } if cle == "x"), "{nom}");
            assert!(matches!(&specs[3], WidgetKind::Curseur { cle, .. } if cle == "x"), "{nom}");
            assert!(matches!(&specs[4], WidgetKind::Liste { cle, .. } if cle == "x"), "{nom}");
        }
        // Le champ manquant est demandé par son nom principal.
        let sans = parse_widget_specs(&widgets_list(vec![dict_field(&[("type", Value::Str("case".into()))])]), 0);
        assert_eq!(sans.err().map(|e| e.message), Some("gui_fenetre(): widget 'case' requiert 'clef'.".to_string()));
        // Les deux à la fois : « cle », comme avant que « clef » existe.
        let deux = widgets_list(vec![dict_field(&[("type", Value::Str("case".into())), ("clef", Value::Str("n".into())), ("cle", Value::Str("a".into()))])]);
        assert!(matches!(&parse_widget_specs(&deux, 0).unwrap()[0], WidgetKind::Case { cle, .. } if cle == "a"));
    }

    #[test]
    fn parse_widget_specs_type_inconnu_erreur() {
        let widgets = widgets_list(vec![dict_field(&[("type", Value::Str("bidule".into()))])]);
        assert!(parse_widget_specs(&widgets, 0).is_err());
    }

    #[test]
    fn parse_widget_specs_case_sans_cle_erreur() {
        let widgets = widgets_list(vec![dict_field(&[("type", Value::Str("case".into()))])]);
        assert!(parse_widget_specs(&widgets, 0).is_err());
    }

    #[test]
    fn parse_widget_specs_curseur_sans_min_max_erreur() {
        let widgets = widgets_list(vec![dict_field(&[("type", Value::Str("curseur".into())), ("cle", Value::Str("x".into()))])]);
        assert!(parse_widget_specs(&widgets, 0).is_err());
    }

    #[test]
    fn parse_widget_specs_liste_sans_options_erreur() {
        let widgets = widgets_list(vec![dict_field(&[("type", Value::Str("liste".into())), ("cle", Value::Str("x".into()))])]);
        assert!(parse_widget_specs(&widgets, 0).is_err());
    }

    #[test]
    fn default_for_case_bool_faux() {
        let w = WidgetKind::Case { cle: "actif".to_string(), label: "Actif".to_string(), on_change: None };
        assert!(matches!(default_for(&w), Some((cle, Value::Bool(false))) if cle == "actif"));
    }

    #[test]
    fn default_for_curseur_entier_vs_reel() {
        let entier = WidgetKind::Curseur { cle: "n".to_string(), label: "N".to_string(), min: 3.0, max: 9.0, entier: true, on_change: None };
        assert!(matches!(default_for(&entier), Some((_, Value::Int(3)))));
        let reel = WidgetKind::Curseur { cle: "n".to_string(), label: "N".to_string(), min: 3.0, max: 9.0, entier: false, on_change: None };
        assert!(matches!(default_for(&reel), Some((_, Value::Float(f))) if (f - 3.0).abs() < 1e-9));
    }

    #[test]
    fn default_for_liste_premiere_option() {
        let w = WidgetKind::Liste { cle: "role".to_string(), label: "Rôle".to_string(), options: vec!["admin".to_string(), "invite".to_string()], on_change: None };
        assert!(matches!(default_for(&w), Some((_, Value::Str(s))) if s == "admin"));
    }

    #[test]
    fn default_for_champ_texte_chaine_vide() {
        let w = WidgetKind::ChampTexte { cle: "nom".to_string(), label: "Nom".to_string(), on_change: None };
        assert!(matches!(default_for(&w), Some((_, Value::Str(s))) if s.is_empty()));
    }

    #[test]
    fn default_for_etiquette_bouton_separateur_retourne_none() {
        assert!(default_for(&WidgetKind::Etiquette { texte: Some("x".to_string()), cle: None, gros: false }).is_none());
        assert!(default_for(&WidgetKind::Bouton { texte: "x".to_string(), on_clic: None, ferme: false }).is_none());
        assert!(default_for(&WidgetKind::Separateur).is_none());
    }

    #[test]
    fn seed_defaults_ne_ecrase_pas_valeur_existante() {
        let etat = FariDict::nouveau(IndexMap::new());
        etat.poser("gui_fenetre", "actif", Value::Bool(true)).unwrap();
        let widgets = vec![
            WidgetKind::Case { cle: "actif".to_string(), label: "Actif".to_string(), on_change: None },
            WidgetKind::ChampTexte { cle: "nom".to_string(), label: "Nom".to_string(), on_change: None },
        ];
        seed_defaults(&etat, &widgets).unwrap();
        let map = etat.0.verrou();
        assert!(matches!(map.get("actif"), Some(Value::Bool(true))), "valeur préexistante non écrasée");
        assert!(matches!(map.get("nom"), Some(Value::Str(s)) if s.is_empty()), "défaut inséré pour la clé absente");
    }

    /// Un `etat` typé (`dict[texte, bool]`).
    fn etat_de_cases() -> FariDict {
        let etat = FariDict::nouveau(IndexMap::from([("actif".to_string(), Value::Bool(true))]));
        let t = crate::value::TypeDict::lire("dict[texte, bool]").ok().flatten().unwrap();
        etat.naitre(t, fari_runtime::messages::OuElement::Methode("gui_fenetre")).unwrap();
        etat
    }

    #[test]
    fn etat_type_refuse_un_defaut_sans_rien_changer() {
        let etat = etat_de_cases();
        let widgets = vec![
            WidgetKind::Case { cle: "nouvelle".to_string(), label: "Nouvelle".to_string(), on_change: None },
            WidgetKind::ChampTexte { cle: "nom".to_string(), label: "Nom".to_string(), on_change: None },
        ];
        let e = seed_defaults(&etat, &widgets).unwrap_err();
        assert_eq!(e.message, "gui_fenetre(): valeur de dict[texte, bool], clé 'nom' — type 'bool' attendu, reçu 'texte' (valeur : ).");
        assert_eq!(Value::Dict(etat.clone()).to_display(), "{actif: vrai}");
        seed_defaults(&etat, &widgets[..1]).unwrap();
        assert_eq!(Value::Dict(etat).to_display(), "{actif: vrai, nouvelle: faux}");
    }

    #[test]
    fn etat_type_refuse_le_changement_d_un_widget() {
        let mut interp = Interpreter::new();
        let etat = etat_de_cases();
        let error = Arc::new(Mutex::new(None));
        let mut app = FenetreApp {
            interp: &mut interp,
            widgets: vec![],
            etat: etat.clone(),
            text_buffers: HashMap::new(),
            close_requested: false,
            error: error.clone(),
            line: 7,
        };
        app.changer("actif", Value::Bool(false), &None);
        assert!(!app.close_requested);
        app.changer("actif", Value::Str("oui".into()), &None);
        assert!(app.close_requested);
        let e = error.verrou().take().unwrap();
        assert_eq!((e.message.as_str(), e.line), ("gui_fenetre(): valeur de dict[texte, bool], clé 'actif' — type 'bool' attendu, reçu 'texte' (valeur : oui).", Some(7)));
        assert_eq!(Value::Dict(etat).to_display(), "{actif: faux}");
    }

    // ── Layout imbriqué : ligne/colonne/groupe ──────────────────────────

    #[test]
    fn parse_widget_specs_ligne_colonne_groupe_recursif() {
        let widgets = widgets_list(vec![
            dict_field(&[("type", Value::Str("ligne".into())), ("enfants", widgets_list(vec![
                dict_field(&[("type", Value::Str("bouton".into())), ("texte", Value::Str("A".into()))]),
                dict_field(&[("type", Value::Str("case".into())), ("cle", Value::Str("actif".into()))]),
            ]))]),
            dict_field(&[("type", Value::Str("groupe".into())), ("titre", Value::Str("Section".into())), ("enfants", widgets_list(vec![
                dict_field(&[("type", Value::Str("colonne".into())), ("enfants", widgets_list(vec![
                    dict_field(&[("type", Value::Str("separateur".into()))]),
                ]))]),
            ]))]),
        ]);
        let specs = parse_widget_specs(&widgets, 0).expect("parsing valide");
        assert_eq!(specs.len(), 2);
        match &specs[0] {
            WidgetKind::Ligne(enfants) => {
                assert_eq!(enfants.len(), 2);
                assert!(matches!(&enfants[0], WidgetKind::Bouton { .. }));
                assert!(matches!(&enfants[1], WidgetKind::Case { .. }));
            }
            _ => panic!("attendu WidgetKind::Ligne"),
        }
        match &specs[1] {
            WidgetKind::Groupe { titre, enfants } => {
                assert_eq!(titre.as_deref(), Some("Section"));
                assert_eq!(enfants.len(), 1);
                match &enfants[0] {
                    WidgetKind::Colonne(petits_enfants) => assert_eq!(petits_enfants.len(), 1),
                    _ => panic!("attendu WidgetKind::Colonne imbriquée"),
                }
            }
            _ => panic!("attendu WidgetKind::Groupe"),
        }
    }

    #[test]
    fn parse_widget_specs_ligne_sans_enfants_erreur() {
        let widgets = widgets_list(vec![dict_field(&[("type", Value::Str("ligne".into()))])]);
        assert!(parse_widget_specs(&widgets, 0).is_err());
    }

    #[test]
    fn default_for_conteneurs_retourne_none() {
        assert!(default_for(&WidgetKind::Ligne(vec![])).is_none());
        assert!(default_for(&WidgetKind::Colonne(vec![])).is_none());
        assert!(default_for(&WidgetKind::Groupe { titre: None, enfants: vec![] }).is_none());
    }

    #[test]
    fn seed_defaults_traverse_les_conteneurs() {
        let etat = FariDict::nouveau(IndexMap::new());
        let widgets = vec![
            WidgetKind::Groupe {
                titre: None,
                enfants: vec![
                    WidgetKind::Ligne(vec![
                        WidgetKind::Case { cle: "actif".to_string(), label: "Actif".to_string(), on_change: None },
                        WidgetKind::ChampTexte { cle: "nom".to_string(), label: "Nom".to_string(), on_change: None },
                    ]),
                ],
            },
        ];
        seed_defaults(&etat, &widgets).unwrap();
        let map = etat.0.verrou();
        assert!(matches!(map.get("actif"), Some(Value::Bool(false))), "défaut inséré malgré l'imbrication ligne/groupe");
        assert!(matches!(map.get("nom"), Some(Value::Str(s)) if s.is_empty()));
    }

    #[test]
    fn collecter_champs_texte_traverse_les_conteneurs() {
        let etat = FariDict::nouveau(IndexMap::new());
        etat.poser("gui_fenetre", "nom", Value::Str("Alice".to_string())).unwrap();
        let widgets = vec![
            WidgetKind::Colonne(vec![
                WidgetKind::ChampTexte { cle: "nom".to_string(), label: "Nom".to_string(), on_change: None },
            ]),
        ];
        let mut buffers = HashMap::new();
        collecter_champs_texte(&widgets, &etat, &mut buffers);
        assert_eq!(buffers.get("nom").map(String::as_str), Some("Alice"));
    }
}
