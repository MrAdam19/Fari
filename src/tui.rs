//! Interfaces plein écran dans le terminal : `tui_*`.
//!
//! Le script dessine dans un tampon (`tui_ecrire`, `tui_cadre`, `tui_barre`…)
//! puis `tui_rafraichir()` n'envoie au terminal que les cases qui ont changé :
//! pas de scintillement. Les coordonnées partent de 1 (colonne, ligne), comme
//! les index Fari.
//!
//! Le terminal est toujours rétabli : à `tui_fermer()`, à la fin du script ou
//! de la ligne tapée, sur erreur et sur Ctrl-C (qui reste un signal et
//! interrompt le script, même en mode brut).
//!
//! Un écran **virtuel** (`tui_ouvrir({"virtuel": vrai, …})`) dessine sans
//! terminal : `tui_contenu()` rend alors ce qui serait affiché (tests).

use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use crossterm::style::{Attribute, Color};
use crossterm::{cursor, queue, style, terminal};
use indexmap::IndexMap;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::error::{FariError, FariResult};
use crate::value::{FariDict, FariList, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Style {
    fg: Option<Color>,
    bg: Option<Color>,
    gras: bool,
    attenue: bool,
    italique: bool,
    souligne: bool,
    inverse: bool,
    barre: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Case {
    /// Graphème affiché ; vide pour la moitié droite d'un caractère large.
    texte: String,
    style: Style,
}

impl Case {
    fn vide(style: Style) -> Case {
        Case { texte: " ".to_string(), style }
    }
}

struct Ecran {
    largeur: u16,
    hauteur: u16,
    /// Ce que le script dessine.
    tampon: Vec<Case>,
    /// Ce que montre le terminal (`None` : tout redessiner).
    affiche: Option<Vec<Case>>,
    curseur: Option<(u16, u16)>,
    souris: bool,
    virtuel: bool,
}

impl Ecran {
    fn nouveau(largeur: u16, hauteur: u16, souris: bool, virtuel: bool) -> Ecran {
        let n = largeur as usize * hauteur as usize;
        Ecran { largeur, hauteur, tampon: vec![Case::vide(Style::default()); n], affiche: None, curseur: None, souris, virtuel }
    }

    fn redimensionner(&mut self, largeur: u16, hauteur: u16) {
        let mut nouveau = vec![Case::vide(Style::default()); largeur as usize * hauteur as usize];
        for y in 0..hauteur.min(self.hauteur) {
            for x in 0..largeur.min(self.largeur) {
                nouveau[y as usize * largeur as usize + x as usize] = self.tampon[y as usize * self.largeur as usize + x as usize].clone();
            }
        }
        self.largeur = largeur;
        self.hauteur = hauteur;
        self.tampon = nouveau;
        self.affiche = None;
    }

    fn case(&mut self, x: i64, y: i64) -> Option<&mut Case> {
        if x < 0 || y < 0 || x >= self.largeur as i64 || y >= self.hauteur as i64 { return None; }
        self.tampon.get_mut(y as usize * self.largeur as usize + x as usize)
    }

    /// Écrit du texte à partir de (x, y) (base 0), coupé au bord ; renvoie la
    /// colonne suivante.
    fn ecrire(&mut self, x: i64, y: i64, texte: &str, style: Style) -> i64 {
        let mut x = x;
        for g in texte.graphemes(true) {
            if g == "\n" || g == "\r\n" { break; }
            let g = if g == "\t" { " " } else { g };
            let l = UnicodeWidthStr::width(g) as i64;
            if l == 0 {
                // Combinant isolé : accolé à la case précédente.
                if let Some(c) = self.case(x - 1, y) { c.texte.push_str(g); }
                continue;
            }
            // Un caractère large coupé par le bord droit n'est pas dessiné.
            if x + l > self.largeur as i64 { break; }
            // Écraser la moitié d'un caractère large l'efface entièrement.
            self.nettoyer_large(x, y);
            if l == 2 { self.nettoyer_large(x + 1, y); }
            if let Some(c) = self.case(x, y) {
                *c = Case { texte: g.to_string(), style };
            }
            if l == 2 {
                if let Some(c) = self.case(x + 1, y) { *c = Case { texte: String::new(), style }; }
            }
            x += l;
        }
        x
    }

    /// Si (x, y) fait partie d'un caractère large, le remplace par des espaces.
    fn nettoyer_large(&mut self, x: i64, y: i64) {
        let moitie_droite = self.case(x, y).is_some_and(|c| c.texte.is_empty());
        if moitie_droite {
            if let Some(c) = self.case(x - 1, y) { c.texte = " ".to_string(); }
            if let Some(c) = self.case(x, y) { c.texte = " ".to_string(); }
        } else if self.case(x, y).is_some_and(|c| UnicodeWidthStr::width(c.texte.as_str()) == 2) {
            if let Some(c) = self.case(x + 1, y) { c.texte = " ".to_string(); }
        }
    }

    fn remplir(&mut self, x: i64, y: i64, l: i64, h: i64, car: &str, style: Style) {
        for yy in y.max(0)..(y + h).min(self.hauteur as i64) {
            let mut xx = x.max(0);
            while xx < (x + l).min(self.largeur as i64) {
                let suivant = self.ecrire(xx, yy, car, style);
                if suivant <= xx { break; }
                xx = suivant;
            }
        }
    }

    fn lignes(&self) -> Vec<String> {
        (0..self.hauteur as usize).map(|y| {
            let debut = y * self.largeur as usize;
            let ligne: String = self.tampon[debut..debut + self.largeur as usize].iter().map(|c| c.texte.as_str()).collect();
            ligne.trim_end().to_string()
        }).collect()
    }

    /// Envoie au terminal les cases changées depuis le dernier rafraîchissement.
    fn rafraichir(&mut self) -> std::io::Result<()> {
        if self.virtuel {
            self.affiche = Some(self.tampon.clone());
            return Ok(());
        }
        let mut out = std::io::stdout().lock();
        queue!(out, cursor::Hide)?;
        let mut style_courant: Option<Style> = None;
        let mut position: Option<(u16, u16)> = None;
        let tout = self.affiche.is_none();
        for y in 0..self.hauteur {
            for x in 0..self.largeur {
                let i = y as usize * self.largeur as usize + x as usize;
                let c = &self.tampon[i];
                if c.texte.is_empty() { continue; }
                if !tout {
                    let ancien = &self.affiche.as_ref().expect("affiche")[i];
                    // Un caractère large dont la moitié droite a changé est redessiné.
                    let droite_change = UnicodeWidthStr::width(c.texte.as_str()) == 2
                        && self.affiche.as_ref().expect("affiche").get(i + 1) != self.tampon.get(i + 1);
                    if ancien == c && !droite_change { continue; }
                }
                if position != Some((x, y)) { queue!(out, cursor::MoveTo(x, y))?; }
                if style_courant != Some(c.style) {
                    appliquer_style(&mut out, c.style)?;
                    style_courant = Some(c.style);
                }
                queue!(out, style::Print(&c.texte))?;
                let l = UnicodeWidthStr::width(c.texte.as_str()).max(1) as u16;
                position = Some((x + l, y));
            }
        }
        queue!(out, style::SetAttribute(Attribute::Reset), style::ResetColor)?;
        if let Some((x, y)) = self.curseur {
            queue!(out, cursor::MoveTo(x, y), cursor::Show)?;
        }
        out.flush()?;
        self.affiche = Some(self.tampon.clone());
        Ok(())
    }
}

fn appliquer_style(out: &mut impl Write, s: Style) -> std::io::Result<()> {
    queue!(out, style::SetAttribute(Attribute::Reset))?;
    queue!(out, style::SetForegroundColor(s.fg.unwrap_or(Color::Reset)), style::SetBackgroundColor(s.bg.unwrap_or(Color::Reset)))?;
    let attributs = [
        (s.gras, Attribute::Bold), (s.attenue, Attribute::Dim), (s.italique, Attribute::Italic),
        (s.souligne, Attribute::Underlined), (s.inverse, Attribute::Reverse), (s.barre, Attribute::CrossedOut),
    ];
    for (actif, a) in attributs {
        if actif { queue!(out, style::SetAttribute(a))?; }
    }
    Ok(())
}

static ECRAN: Mutex<Option<Ecran>> = Mutex::new(None);

fn avec<R>(nom: &str, line: usize, f: impl FnOnce(&mut Ecran) -> FariResult<R>) -> FariResult<R> {
    let mut garde = ECRAN.lock().unwrap_or_else(|e| e.into_inner());
    match garde.as_mut() {
        Some(e) => f(e),
        None => Err(FariError::at(format!("{nom} : l'écran n'est pas ouvert (appeler tui_ouvrir() d'abord)."), line)),
    }
}

fn err_io(nom: &str, line: usize) -> impl Fn(std::io::Error) -> FariError + '_ {
    move |e| FariError::at(format!("{nom} : {e}"), line)
}

/// Rétablit le terminal si un écran plein est ouvert (fin de script, erreur,
/// Ctrl-C, ligne suivante du REPL ou du shell).
pub fn restaurer() {
    let mut garde = ECRAN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = garde.take() {
        if !e.virtuel { fermer_terminal(e.souris); }
    }
}

fn fermer_terminal(souris: bool) {
    let mut out = std::io::stdout();
    if souris { let _ = crossterm::execute!(out, event::DisableMouseCapture); }
    let _ = crossterm::execute!(out, style::SetAttribute(Attribute::Reset), style::ResetColor, cursor::Show, terminal::LeaveAlternateScreen);
    let _ = terminal::disable_raw_mode();
}

// ─── Valeurs Fari ────────────────────────────────────────────────────────────

fn entier(v: Option<&Value>, nom: &str, quoi: &str, line: usize) -> FariResult<i64> {
    match v {
        Some(Value::Int(n)) => Ok(*n),
        Some(Value::Float(f)) if f.is_finite() => Ok(f.round() as i64),
        _ => Err(FariError::at(format!("{nom} : {quoi} doit être un nombre."), line)),
    }
}

fn texte(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::Str(s)) => s.clone(),
        Some(v) => v.to_display(),
    }
}

fn dict(paires: Vec<(&str, Value)>) -> Value {
    let m: IndexMap<String, Value> = paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    Value::Dict(FariDict(std::sync::Arc::new(Mutex::new(m))))
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(std::sync::Arc::new(Mutex::new(v))))
}

fn options(v: Option<&Value>) -> IndexMap<String, Value> {
    match v {
        Some(Value::Dict(d)) => d.0.lock().map(|m| m.clone()).unwrap_or_default(),
        _ => IndexMap::new(),
    }
}

fn vrai(o: &IndexMap<String, Value>, cle: &str) -> bool {
    o.get(cle).is_some_and(Value::is_truthy)
}

/// Couleur : nom (`"rouge"`, `"bleu_clair"`, `"red"`), `"#rrggbb"`,
/// `[r, g, b]` ou numéro 0-255.
fn couleur(v: &Value, nom: &str, line: usize) -> FariResult<Option<Color>> {
    let c = match v {
        Value::Null => return Ok(None),
        Value::Int(n) if (0..=255).contains(n) => Color::AnsiValue(*n as u8),
        Value::List(l) => {
            let l = l.0.lock().map(|l| l.clone()).unwrap_or_default();
            let comp: Vec<u8> = l.iter().filter_map(|x| x.to_int()).map(|x| x.clamp(0, 255) as u8).collect();
            match comp.as_slice() {
                [r, g, b] => Color::Rgb { r: *r, g: *g, b: *b },
                _ => return Err(FariError::at(format!("{nom} : une couleur [r, g, b] a trois composantes."), line)),
            }
        }
        Value::Str(s) => {
            let s = s.trim().to_lowercase();
            if let Some(hex) = s.strip_prefix('#') {
                let n = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)
                    .ok_or_else(|| FariError::at(format!("{nom} : couleur « {s} » invalide (#rrggbb)."), line))?;
                Color::Rgb { r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8 }
            } else {
                match s.as_str() {
                    "noir" | "black" => Color::Black,
                    "rouge" | "red" => Color::DarkRed,
                    "vert" | "green" => Color::DarkGreen,
                    "jaune" | "yellow" => Color::DarkYellow,
                    "bleu" | "blue" => Color::DarkBlue,
                    "magenta" | "violet" => Color::DarkMagenta,
                    "cyan" => Color::DarkCyan,
                    "blanc" | "white" => Color::Grey,
                    "gris" | "grey" | "gray" => Color::DarkGrey,
                    "rouge_clair" | "light_red" => Color::Red,
                    "vert_clair" | "light_green" => Color::Green,
                    "jaune_clair" | "light_yellow" => Color::Yellow,
                    "bleu_clair" | "light_blue" => Color::Blue,
                    "magenta_clair" | "light_magenta" => Color::Magenta,
                    "cyan_clair" | "light_cyan" => Color::Cyan,
                    "blanc_vif" | "bright_white" => Color::White,
                    "defaut" | "default" | "" => return Ok(None),
                    _ => return Err(FariError::at(format!("{nom} : couleur « {s} » inconnue."), line)),
                }
            }
        }
        _ => return Err(FariError::at(format!("{nom} : couleur invalide ({}).", v.to_display()), line)),
    };
    Ok(Some(c))
}

/// Style : `{"couleur": …, "fond": …, "gras": vrai, "souligne": vrai, …}`.
fn style_de(v: Option<&Value>, nom: &str, line: usize) -> FariResult<Style> {
    let o = options(v);
    let mut s = Style::default();
    for (k, val) in &o {
        match k.as_str() {
            "couleur" | "fg" | "color" => s.fg = couleur(val, nom, line)?,
            "fond" | "bg" | "background" => s.bg = couleur(val, nom, line)?,
            "gras" | "bold" => s.gras = val.is_truthy(),
            "attenue" | "dim" => s.attenue = val.is_truthy(),
            "italique" | "italic" => s.italique = val.is_truthy(),
            "souligne" | "underline" => s.souligne = val.is_truthy(),
            "inverse" | "reverse" => s.inverse = val.is_truthy(),
            "barre" | "strike" => s.barre = val.is_truthy(),
            "bordure" | "titre_style" => {}
            autre => return Err(FariError::at(format!("{nom} : style « {autre} » inconnu."), line)),
        }
    }
    Ok(s)
}

// ─── Événements ──────────────────────────────────────────────────────────────

fn nom_touche(k: &KeyEvent) -> Option<String> {
    let base = match k.code {
        KeyCode::Char(c) => {
            if k.modifiers.contains(KeyModifiers::CONTROL) || k.modifiers.contains(KeyModifiers::ALT) {
                c.to_lowercase().to_string()
            } else {
                return Some(c.to_string());
            }
        }
        KeyCode::Enter => "entree".into(),
        KeyCode::Esc => "echap".into(),
        KeyCode::Backspace => "retour".into(),
        KeyCode::Tab => "tab".into(),
        KeyCode::BackTab => return Some("maj+tab".into()),
        KeyCode::Up => "haut".into(),
        KeyCode::Down => "bas".into(),
        KeyCode::Left => "gauche".into(),
        KeyCode::Right => "droite".into(),
        KeyCode::Home => "debut".into(),
        KeyCode::End => "fin".into(),
        KeyCode::PageUp => "page_haut".into(),
        KeyCode::PageDown => "page_bas".into(),
        KeyCode::Delete => "suppr".into(),
        KeyCode::Insert => "inser".into(),
        KeyCode::F(n) => format!("f{n}"),
        _ => return None,
    };
    let mut nom = String::new();
    if k.modifiers.contains(KeyModifiers::CONTROL) { nom.push_str("ctrl+"); }
    if k.modifiers.contains(KeyModifiers::ALT) { nom.push_str("alt+"); }
    if k.modifiers.contains(KeyModifiers::SHIFT) && !matches!(k.code, KeyCode::Char(_)) { nom.push_str("maj+"); }
    nom.push_str(&base);
    Some(nom)
}

/// Attend un événement (au plus `delai`), en restant interruptible par Ctrl-C.
fn attendre_evenement(delai: Option<Duration>, line: usize) -> FariResult<Option<Value>> {
    let fin = delai.map(|d| Instant::now() + d);
    loop {
        crate::interruption::verifier().map_err(|e| FariError::at(e.message, line))?;
        let tranche = match fin {
            Some(f) => {
                let reste = f.saturating_duration_since(Instant::now());
                if reste.is_zero() { return Ok(None); }
                reste.min(Duration::from_millis(50))
            }
            None => Duration::from_millis(50),
        };
        if !event::poll(tranche).map_err(err_io("tui", line))? { continue; }
        let ev = event::read().map_err(err_io("tui", line))?;
        let v = match ev {
            Event::Key(k) if k.kind != KeyEventKind::Release => match nom_touche(&k) {
                Some(n) => dict(vec![("type", Value::Str("touche".into())), ("touche", Value::Str(n))]),
                None => continue,
            },
            Event::Mouse(m) => {
                let (genre, bouton) = match m.kind {
                    MouseEventKind::Down(b) => ("clic", Some(b)),
                    MouseEventKind::Up(b) => ("relache", Some(b)),
                    MouseEventKind::Drag(b) => ("glisse", Some(b)),
                    MouseEventKind::Moved => ("survol", None),
                    MouseEventKind::ScrollUp => ("molette_haut", None),
                    MouseEventKind::ScrollDown => ("molette_bas", None),
                    _ => continue,
                };
                let bouton = match bouton {
                    Some(MouseButton::Left) => "gauche",
                    Some(MouseButton::Right) => "droit",
                    Some(MouseButton::Middle) => "milieu",
                    None => "",
                };
                dict(vec![
                    ("type", Value::Str("souris".into())), ("action", Value::Str(genre.into())),
                    ("bouton", Value::Str(bouton.into())),
                    ("x", Value::Int(m.column as i64 + 1)), ("y", Value::Int(m.row as i64 + 1)),
                ])
            }
            Event::Resize(l, h) => {
                if let Some(e) = ECRAN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { e.redimensionner(l, h); }
                dict(vec![("type", Value::Str("redimension".into())), ("largeur", Value::Int(l as i64)), ("hauteur", Value::Int(h as i64))])
            }
            Event::Paste(t) => dict(vec![("type", Value::Str("collage".into())), ("texte", Value::Str(t))]),
            _ => continue,
        };
        return Ok(Some(v));
    }
}

fn delai_de(v: Option<&Value>, nom: &str, line: usize) -> FariResult<Option<Duration>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        v => Ok(Some(Duration::from_millis(entier(v, nom, "le délai (ms)", line)?.max(0) as u64))),
    }
}

fn virtuel() -> bool {
    ECRAN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|e| e.virtuel)
}

/// Prochaine touche (nom), en ignorant les autres événements ; `None` si le
/// délai passe.
fn touche(delai: Option<Duration>, line: usize) -> FariResult<Option<String>> {
    if virtuel() { return Ok(None); }
    let fin = delai.map(|d| Instant::now() + d);
    loop {
        let reste = fin.map(|f| f.saturating_duration_since(Instant::now()));
        if reste.is_some_and(|r| r.is_zero()) { return Ok(None); }
        let Some(ev) = attendre_evenement(reste, line)? else { return Ok(None) };
        let Value::Dict(d) = ev else { continue };
        let d = d.0.lock().map(|m| m.clone()).unwrap_or_default();
        match d.get("type") {
            Some(Value::Str(t)) if t == "touche" => return Ok(d.get("touche").map(|v| v.to_display())),
            Some(Value::Str(t)) if t == "redimension" => return Ok(Some("redimension".into())),
            _ => {}
        }
    }
}

// ─── Composants ──────────────────────────────────────────────────────────────

const BORDURES: &[(&str, [&str; 6])] = &[
    ("simple", ["┌", "┐", "└", "┘", "─", "│"]),
    ("double", ["╔", "╗", "╚", "╝", "═", "║"]),
    ("arrondi", ["╭", "╮", "╰", "╯", "─", "│"]),
    ("epais", ["┏", "┓", "┗", "┛", "━", "┃"]),
    ("ascii", ["+", "+", "+", "+", "-", "|"]),
];

/// Cadre de `zone` = (x, y, largeur, hauteur), base 0.
fn cadre(e: &mut Ecran, zone: (i64, i64, i64, i64), titre: &str, style: Style, bordure: &str) {
    let (x, y, l, h) = zone;
    if l < 2 || h < 2 { return; }
    let b = BORDURES.iter().find(|(n, _)| *n == bordure).map_or(BORDURES[0].1, |(_, b)| *b);
    e.ecrire(x, y, b[0], style);
    e.ecrire(x + l - 1, y, b[1], style);
    e.ecrire(x, y + h - 1, b[2], style);
    e.ecrire(x + l - 1, y + h - 1, b[3], style);
    for i in 1..l - 1 {
        e.ecrire(x + i, y, b[4], style);
        e.ecrire(x + i, y + h - 1, b[4], style);
    }
    for j in 1..h - 1 {
        e.ecrire(x, y + j, b[5], style);
        e.ecrire(x + l - 1, y + j, b[5], style);
    }
    if !titre.is_empty() && l > 4 {
        let place = (l - 4) as usize;
        let t: String = tronquer(titre, place);
        e.ecrire(x + 2, y, &format!(" {t} "), Style { gras: true, ..style });
    }
}

/// Coupe un texte à `largeur` colonnes (avec « … » s'il dépasse).
fn tronquer(t: &str, largeur: usize) -> String {
    if UnicodeWidthStr::width(t) <= largeur { return t.to_string(); }
    let mut out = String::new();
    let mut l = 0;
    for g in t.graphemes(true) {
        let w = UnicodeWidthStr::width(g);
        if l + w + 1 > largeur { break; }
        out.push_str(g);
        l += w;
    }
    out.push('…');
    out
}

fn barre(e: &mut Ecran, x: i64, y: i64, l: i64, fraction: f64, style: Style) {
    if l <= 0 { return; }
    let f = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    let huitiemes = (f * l as f64 * 8.0).round() as i64;
    const PARTIELS: [&str; 8] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    for i in 0..l {
        let reste = huitiemes - i * 8;
        let c = if reste >= 8 { "█" } else if reste <= 0 { "░" } else { PARTIELS[reste as usize] };
        e.ecrire(x + i, y, c, style);
    }
}

/// Menu centré : flèches, Entrée (index base 1), Échap (nul). Les lettres
/// sautent à l'option qui commence par elles.
fn menu(options: &[String], titre: &str, style: Style, line: usize) -> FariResult<Option<i64>> {
    if options.is_empty() { return Err(FariError::at("tui_menu : la liste d'options est vide.", line)); }
    let mut choix = 0usize;
    let mut haut = 0usize;
    let fond = avec("tui_menu", line, |e| Ok(e.tampon.clone()))?;
    loop {
        avec("tui_menu", line, |e| {
            e.tampon = fond.clone();
            let largeur_max = options.iter().map(|o| UnicodeWidthStr::width(o.as_str())).max().unwrap_or(0)
                .max(UnicodeWidthStr::width(titre) + 2) as i64 + 6;
            let l = largeur_max.min(e.largeur as i64 - 2).max(8);
            let visibles = (options.len() as i64).min(e.hauteur as i64 - 4).max(1) as usize;
            if choix < haut { haut = choix; }
            if choix >= haut + visibles { haut = choix + 1 - visibles; }
            let h = visibles as i64 + 2;
            let x = (e.largeur as i64 - l) / 2;
            let y = (e.hauteur as i64 - h) / 2;
            e.remplir(x, y, l, h, " ", style);
            cadre(e, (x, y, l, h), titre, style, "arrondi");
            for (i, o) in options.iter().enumerate().skip(haut).take(visibles) {
                let ligne = y + 1 + (i - haut) as i64;
                let t = tronquer(o, (l - 4) as usize);
                let s = if i == choix { Style { inverse: !style.inverse, gras: true, ..style } } else { style };
                let marge = ((l - 4) as usize).saturating_sub(UnicodeWidthStr::width(t.as_str()));
                let rempli = format!(" {t}{} ", " ".repeat(marge));
                e.ecrire(x + 1, ligne, &rempli, s);
            }
            if haut > 0 { e.ecrire(x + l - 2, y + 1, "▲", style); }
            if haut + visibles < options.len() { e.ecrire(x + l - 2, y + h - 2, "▼", style); }
            e.rafraichir().map_err(err_io("tui_menu", line))
        })?;
        let Some(k) = touche(None, line)? else { return Ok(None) };
        match k.as_str() {
            "haut" | "maj+tab" => choix = if choix == 0 { options.len() - 1 } else { choix - 1 },
            "bas" | "tab" => choix = (choix + 1) % options.len(),
            "debut" | "page_haut" => choix = 0,
            "fin" | "page_bas" => choix = options.len() - 1,
            "entree" | " " => {
                avec("tui_menu", line, |e| { e.tampon = fond.clone(); Ok(()) })?;
                return Ok(Some(choix as i64 + 1));
            }
            "echap" | "q" => {
                avec("tui_menu", line, |e| { e.tampon = fond.clone(); Ok(()) })?;
                return Ok(None);
            }
            k if k.chars().count() == 1 => {
                let lettre = k.to_lowercase();
                let n = options.len();
                if let Some(i) = (1..=n).map(|d| (choix + d) % n).find(|&i| options[i].to_lowercase().starts_with(&lettre)) {
                    choix = i;
                }
            }
            _ => {}
        }
    }
}

/// Champ de saisie sur une ligne : Entrée valide, Échap annule (nul).
fn saisie(x: i64, y: i64, l: i64, initial: &str, style: Style, line: usize) -> FariResult<Option<String>> {
    let mut texte: Vec<String> = initial.graphemes(true).map(String::from).collect();
    let mut pos = texte.len();
    let mut decalage = 0usize;
    loop {
        avec("tui_saisie", line, |e| {
            let l = l.max(1);
            // Garder le curseur visible dans le champ.
            if pos < decalage { decalage = pos; }
            while UnicodeWidthStr::width(texte[decalage..pos].concat().as_str()) as i64 >= l { decalage += 1; }
            let visible = texte[decalage..].concat();
            let s = Style { souligne: true, ..style };
            e.remplir(x, y, l, 1, " ", s);
            e.ecrire(x, y, &tronquer_net(&visible, l as usize), s);
            let cx = x + UnicodeWidthStr::width(texte[decalage..pos].concat().as_str()) as i64;
            e.curseur = Some((cx.clamp(0, e.largeur as i64 - 1) as u16, y.clamp(0, e.hauteur as i64 - 1) as u16));
            e.rafraichir().map_err(err_io("tui_saisie", line))
        })?;
        let Some(k) = touche(None, line)? else { return Ok(None) };
        match k.as_str() {
            "entree" => break,
            "echap" => {
                avec("tui_saisie", line, |e| { e.curseur = None; Ok(()) })?;
                return Ok(None);
            }
            "retour" if pos > 0 => { pos -= 1; texte.remove(pos); }
            "suppr" if pos < texte.len() => { texte.remove(pos); }
            "gauche" if pos > 0 => pos -= 1,
            "droite" if pos < texte.len() => pos += 1,
            "debut" | "ctrl+a" => pos = 0,
            "fin" | "ctrl+e" => pos = texte.len(),
            "ctrl+u" => { texte.drain(..pos); pos = 0; }
            "ctrl+k" => { texte.truncate(pos); }
            k if k.chars().count() == 1 && !k.chars().all(char::is_control) => {
                texte.insert(pos, k.to_string());
                pos += 1;
            }
            _ => {}
        }
    }
    avec("tui_saisie", line, |e| { e.curseur = None; Ok(()) })?;
    Ok(Some(texte.concat()))
}

/// Coupe à `largeur` colonnes sans marque.
fn tronquer_net(t: &str, largeur: usize) -> String {
    let mut out = String::new();
    let mut l = 0;
    for g in t.graphemes(true) {
        let w = UnicodeWidthStr::width(g);
        if l + w > largeur { break; }
        out.push_str(g);
        l += w;
    }
    out
}

// ─── Fonctions Fari ──────────────────────────────────────────────────────────

pub fn appeler(nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = |i: usize| args.get(i);
    // Coordonnées base 1 → base 0.
    let xy = |i: usize| -> FariResult<(i64, i64)> {
        Ok((entier(a(i), nom, "x", line)? - 1, entier(a(i + 1), nom, "y", line)? - 1))
    };
    match nom {
        "tui_ouvrir" => {
            let o = options(a(0));
            let mut garde = ECRAN.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(e) = garde.take() {
                if !e.virtuel { fermer_terminal(e.souris); }
            }
            let virtuel = vrai(&o, "virtuel");
            let souris = vrai(&o, "souris");
            let e = if virtuel {
                let l = o.get("largeur").and_then(Value::to_int).unwrap_or(80).clamp(1, 1000) as u16;
                let h = o.get("hauteur").and_then(Value::to_int).unwrap_or(24).clamp(1, 1000) as u16;
                Ecran::nouveau(l, h, false, true)
            } else {
                use std::io::IsTerminal;
                if !std::io::stdout().is_terminal() {
                    return Err(FariError::at("tui_ouvrir : la sortie n'est pas un terminal.", line));
                }
                // Ctrl-C doit rester un signal : il interrompt le script, qui
                // rétablit alors le terminal.
                crate::interruption::installer();
                terminal::enable_raw_mode().map_err(err_io(nom, line))?;
                garder_isig();
                let mut out = std::io::stdout();
                crossterm::execute!(out, terminal::EnterAlternateScreen, cursor::Hide, terminal::Clear(terminal::ClearType::All))
                    .map_err(err_io(nom, line))?;
                if souris { let _ = crossterm::execute!(out, event::EnableMouseCapture); }
                let (l, h) = terminal::size().map_err(err_io(nom, line))?;
                Ecran::nouveau(l.max(1), h.max(1), souris, false)
            };
            let taille = liste(vec![Value::Int(e.largeur as i64), Value::Int(e.hauteur as i64)]);
            *garde = Some(e);
            Ok(taille)
        }
        "tui_fermer" => { restaurer(); Ok(Value::Null) }
        "tui_ouvert" => Ok(Value::Bool(ECRAN.lock().unwrap_or_else(|e| e.into_inner()).is_some())),
        "tui_taille" => avec(nom, line, |e| Ok(liste(vec![Value::Int(e.largeur as i64), Value::Int(e.hauteur as i64)]))),
        "tui_effacer" => {
            let s = style_de(a(0), nom, line)?;
            avec(nom, line, |e| { e.tampon.iter_mut().for_each(|c| *c = Case::vide(s)); Ok(Value::Null) })
        }
        "tui_ecrire" => {
            let (x, y) = xy(0)?;
            let t = texte(a(2));
            let s = style_de(a(3), nom, line)?;
            avec(nom, line, |e| Ok(Value::Int(e.ecrire(x, y, &t, s) + 1)))
        }
        "tui_remplir" => {
            let (x, y) = xy(0)?;
            let l = entier(a(2), nom, "la largeur", line)?;
            let h = entier(a(3), nom, "la hauteur", line)?;
            let car = match texte(a(4)) { t if t.is_empty() => " ".to_string(), t => t };
            let s = style_de(a(5), nom, line)?;
            avec(nom, line, |e| { e.remplir(x, y, l, h, &car, s); Ok(Value::Null) })
        }
        "tui_cadre" => {
            let (x, y) = xy(0)?;
            let l = entier(a(2), nom, "la largeur", line)?;
            let h = entier(a(3), nom, "la hauteur", line)?;
            let titre = texte(a(4));
            let s = style_de(a(5), nom, line)?;
            let bordure = options(a(5)).get("bordure").map(|v| v.to_display()).unwrap_or_else(|| "simple".into());
            if !BORDURES.iter().any(|(n, _)| *n == bordure) {
                return Err(FariError::at(format!("{nom} : bordure « {bordure} » inconnue (simple, double, arrondi, epais, ascii)."), line));
            }
            avec(nom, line, |e| { cadre(e, (x, y, l, h), &titre, s, &bordure); Ok(Value::Null) })
        }
        "tui_barre" => {
            let (x, y) = xy(0)?;
            let l = entier(a(2), nom, "la largeur", line)?;
            let f = match a(3) {
                Some(Value::Int(n)) => *n as f64,
                Some(Value::Float(f)) => *f,
                _ => return Err(FariError::at(format!("{nom} : la fraction (0 à 1) doit être un nombre."), line)),
            };
            let s = style_de(a(4), nom, line)?;
            avec(nom, line, |e| { barre(e, x, y, l, f, s); Ok(Value::Null) })
        }
        "tui_rafraichir" => avec(nom, line, |e| e.rafraichir().map(|_| Value::Null).map_err(err_io(nom, line))),
        "tui_curseur" => {
            let pos = if a(0).is_some_and(|v| !matches!(v, Value::Null)) { Some(xy(0)?) } else { None };
            avec(nom, line, |e| {
                e.curseur = pos.map(|(x, y)| (x.clamp(0, e.largeur as i64 - 1) as u16, y.clamp(0, e.hauteur as i64 - 1) as u16));
                if e.curseur.is_none() && !e.virtuel { let _ = crossterm::execute!(std::io::stdout(), cursor::Hide); }
                Ok(Value::Null)
            })
        }
        "tui_touche" => {
            avec(nom, line, |_| Ok(()))?;
            let d = delai_de(a(0), nom, line)?;
            Ok(touche(d, line)?.map_or(Value::Null, Value::Str))
        }
        "tui_evenement" => {
            let virt = avec(nom, line, |e| Ok(e.virtuel))?;
            if virt { return Ok(Value::Null); }
            let d = delai_de(a(0), nom, line)?;
            Ok(attendre_evenement(d, line)?.unwrap_or(Value::Null))
        }
        "tui_menu" => {
            let opts: Vec<String> = match a(0) {
                Some(Value::List(l)) => l.0.lock().map(|l| l.iter().map(|v| v.to_display()).collect()).unwrap_or_default(),
                _ => return Err(FariError::at("tui_menu : une liste d'options est attendue.", line)),
            };
            let titre = texte(a(1));
            let s = style_de(a(2), nom, line)?;
            if avec(nom, line, |e| Ok(e.virtuel))? { return Ok(Value::Null); }
            Ok(menu(&opts, &titre, s, line)?.map_or(Value::Null, Value::Int))
        }
        "tui_saisie" => {
            let (x, y) = xy(0)?;
            let l = entier(a(2), nom, "la largeur", line)?;
            let initial = texte(a(3));
            let s = style_de(a(4), nom, line)?;
            if avec(nom, line, |e| Ok(e.virtuel))? { return Ok(Value::Null); }
            Ok(saisie(x, y, l, &initial, s, line)?.map_or(Value::Null, Value::Str))
        }
        "tui_contenu" => avec(nom, line, |e| Ok(liste(e.lignes().into_iter().map(Value::Str).collect()))),
        "tui_largeur_texte" => Ok(Value::Int(UnicodeWidthStr::width(texte(a(0)).as_str()) as i64)),
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}

/// Garde Ctrl-C (et Ctrl-\) comme signaux en mode brut.
fn garder_isig() {
    // SAFETY : termios lu puis réécrit sur le descripteur 0, s'il est un terminal.
    unsafe {
        if libc::isatty(0) == 0 { return; }
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut t) == 0 {
            t.c_lflag |= libc::ISIG;
            libc::tcsetattr(0, libc::TCSANOW, &t);
        }
    }
}

/// Noms des fonctions `tui_*`.
pub const NOMS: &[&str] = &[
    "tui_ouvrir", "tui_fermer", "tui_ouvert", "tui_taille", "tui_effacer", "tui_ecrire", "tui_remplir",
    "tui_cadre", "tui_barre", "tui_rafraichir", "tui_curseur", "tui_touche", "tui_evenement", "tui_menu",
    "tui_saisie", "tui_contenu", "tui_largeur_texte",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecriture_et_bords() {
        let mut e = Ecran::nouveau(10, 3, false, true);
        assert_eq!(e.ecrire(0, 0, "bonjour le monde", Style::default()), 10);
        assert_eq!(e.ecrire(-2, 1, "abcd", Style::default()), 2);
        e.ecrire(8, 2, "日本", Style::default());
        assert_eq!(e.lignes(), ["bonjour le", "cd", "        日"]);
    }

    #[test]
    fn caracteres_larges_ecrases() {
        let mut e = Ecran::nouveau(6, 1, false, true);
        e.ecrire(0, 0, "日本語", Style::default());
        e.ecrire(1, 0, "x", Style::default());
        assert_eq!(e.lignes(), [" x本語"]);
    }

    #[test]
    fn cadre_barre_remplir() {
        let mut e = Ecran::nouveau(12, 4, false, true);
        cadre(&mut e, (0, 0, 12, 4), "Titre", Style::default(), "arrondi");
        barre(&mut e, 1, 1, 10, 0.5, Style::default());
        e.remplir(1, 2, 3, 1, "#", Style::default());
        assert_eq!(e.lignes(), ["╭─ Titre ──╮", "│█████░░░░░│", "│###       │", "╰──────────╯"]);
        let mut e = Ecran::nouveau(4, 1, false, true);
        barre(&mut e, 0, 0, 4, 0.3, Style::default());
        assert_eq!(e.lignes(), ["█▎░░"]); // 0,3 × 4 cases = 1 case + 2/8
    }

    #[test]
    fn couleurs_et_styles() {
        assert_eq!(couleur(&Value::Str("rouge".into()), "t", 1).unwrap(), Some(Color::DarkRed));
        assert_eq!(couleur(&Value::Str("#ff8000".into()), "t", 1).unwrap(), Some(Color::Rgb { r: 255, g: 128, b: 0 }));
        assert_eq!(couleur(&Value::Int(208), "t", 1).unwrap(), Some(Color::AnsiValue(208)));
        assert!(couleur(&Value::Str("fuchsia".into()), "t", 1).is_err());
    }

    #[test]
    fn troncature() {
        assert_eq!(tronquer("bonjour", 4), "bon…");
        assert_eq!(tronquer("oui", 4), "oui");
        assert_eq!(tronquer_net("日本語", 5), "日本");
    }
}
