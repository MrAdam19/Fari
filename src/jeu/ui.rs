//! Petits widgets d'interface pour les menus de jeu (mode immédiat) :
//! `si ui_bouton("Jouer", 300, 200): …`. Dessinés par le moteur du jeu, en
//! coordonnées d'écran logiques (hors caméra et transformations), à la souris
//! comme au clavier (Tab / flèches pour choisir, Entrée ou Espace pour valider)
//! et à la manette (croix, bouton A).

use crate::value::Verrou as _;
use std::cell::RefCell;

use egui::{Color32, Pos2, Rect, Vec2};

use super::dessin::Trans;
use super::{couleur, dict, nombre_ou, options, opt, opt_nombre};
use crate::error::{FariError, FariResult};
use crate::value::Value;

pub const NOMS: &[&str] = &["ui_bouton", "ui_case", "ui_curseur", "ui_style", "ui_survol"];

struct Style {
    fond: Color32,
    survol: Color32,
    appui: Color32,
    texte: Color32,
    accent: Color32,
    taille: f32,
    arrondi: f32,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fond: Color32::from_rgb(52, 58, 84),
            survol: Color32::from_rgb(72, 80, 116),
            appui: Color32::from_rgb(36, 40, 60),
            texte: Color32::WHITE,
            accent: Color32::from_rgb(255, 196, 0),
            taille: 20.0,
            arrondi: 8.0,
        }
    }
}

#[derive(Default)]
struct EtatUi {
    style: Style,
    /// Widget sous le doigt (bouton de souris enfoncé dessus).
    actif: Option<u64>,
    /// Widget choisi au clavier/à la manette (indice dans l'ordre des appels).
    focus: Option<usize>,
    /// Widgets vus à l'image précédente, puis à celle-ci.
    vus_avant: usize,
    vus: usize,
    image: u64,
    survol: bool,
}

thread_local! {
    static UI: RefCell<EtatUi> = RefCell::new(EtatUi::default());
}

pub fn reinitialiser() {
    UI.with(|u| *u.borrow_mut() = EtatUi::default());
}

fn ident(genre: &str, r: Rect) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    genre.hash(&mut h);
    [r.min.x, r.min.y, r.max.x, r.max.y].map(f32::to_bits).hash(&mut h);
    h.finish()
}

/// Entrées utiles aux widgets pour cette image.
struct Saisie {
    souris: Pos2,
    enfonce: bool,
    appuye: bool,
    relache: bool,
    suivant: bool,
    precedent: bool,
    valider: bool,
    gauche: bool,
    droite: bool,
}

fn saisie() -> Saisie {
    use super::entrees::{touche, Touche};
    let t = |n: &str| touche(n).unwrap_or(Touche::Maj);
    let manette = |b: &str| super::manettes::appeler("manette_appuye", &[Value::Str(b.into())], 0).map(|v| v.is_truthy()).unwrap_or(false);
    super::avec(|e| {
        let en = &e.entrees;
        let maj = en.enfoncee(Touche::Maj);
        Saisie {
            souris: en.souris,
            enfonce: en.bouton_enfonce(0),
            appuye: en.bouton_appuye(0),
            relache: en.bouton_relache(0),
            suivant: (en.appuyee(t("tab")) && !maj) || en.repetee(t("bas")) || en.appuyee(t("bas")) || manette("bas"),
            precedent: (en.appuyee(t("tab")) && maj) || en.repetee(t("haut")) || en.appuyee(t("haut")) || manette("haut"),
            valider: en.appuyee(t("entree")) || en.appuyee(t("espace")) || manette("a"),
            gauche: en.appuyee(t("gauche")) || en.repetee(t("gauche")) || manette("gauche"),
            droite: en.appuyee(t("droite")) || en.repetee(t("droite")) || manette("droite"),
        }
    })
}

/// Numéro d'ordre du widget dans l'image, et s'il a le focus clavier.
fn enregistrer(s: &Saisie) -> (usize, bool) {
    let image = super::avec(|e| e.horloge.images);
    UI.with(|u| {
        let mut u = u.borrow_mut();
        if u.image != image {
            u.image = image;
            u.vus_avant = u.vus;
            u.vus = 0;
            u.survol = false;
            let n = u.vus_avant.max(1);
            if s.suivant {
                u.focus = Some(u.focus.map(|f| (f + 1) % n).unwrap_or(0));
            } else if s.precedent {
                u.focus = Some(u.focus.map(|f| (f + n - 1) % n).unwrap_or(n - 1));
            }
            if s.appuye {
                // La souris reprend la main.
                u.focus = None;
            }
        }
        let i = u.vus;
        u.vus += 1;
        (i, u.focus == Some(i))
    })
}

/// Dessine hors caméra et transformations (l'interface reste fixe à l'écran).
fn dessiner_ecran(f: impl FnOnce() -> FariResult<()>) -> FariResult<()> {
    let (camera, trans) = super::avec(|e| (e.camera.take(), std::mem::replace(&mut e.trans, Trans::IDENTITE)));
    let r = f();
    super::avec(|e| {
        e.camera = camera;
        e.trans = trans;
    });
    r
}

fn rect_arrondi(r: Rect, c: Color32, arrondi: f32, line: usize) -> FariResult<()> {
    super::base("rectangle", &[Value::Float(r.min.x as f64), Value::Float(r.min.y as f64), Value::Float(r.width() as f64), Value::Float(r.height() as f64), super::couleur::vers_valeur(c), Value::Float(arrondi as f64)], line).map(|_| ())
}

fn contour(r: Rect, c: Color32, arrondi: f32, line: usize) -> FariResult<()> {
    super::base("rectangle_contour", &[Value::Float(r.min.x as f64), Value::Float(r.min.y as f64), Value::Float(r.width() as f64), Value::Float(r.height() as f64), super::couleur::vers_valeur(c), Value::Float(2.0), Value::Float(arrondi as f64)], line).map(|_| ())
}

fn texte(t: &str, p: Pos2, taille: f32, c: Color32, ancre: &str, line: usize) -> FariResult<()> {
    super::base("dessiner_texte", &[Value::Str(t.into()), Value::Float(p.x as f64), Value::Float(p.y as f64), Value::Float(taille as f64), super::couleur::vers_valeur(c), dict(vec![("ancre", Value::Str(ancre.into()))])], line).map(|_| ())
}

fn mesurer(t: &str, taille: f32, line: usize) -> Vec2 {
    super::base("texte_mesurer", &[Value::Str(t.into()), Value::Float(taille as f64)], line)
        .ok()
        .and_then(|v| match v {
            Value::List(l) => {
                let l = l.0.verrou();
                Some(Vec2::new(l.first()?.to_number()? as f32, l.get(1)?.to_number()? as f32))
            }
            _ => None,
        })
        .unwrap_or(Vec2::new(taille * 0.6 * t.chars().count() as f32, taille * 1.2))
}

pub fn appeler(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    match nom {
        "ui_style" => {
            let o = options(args, 0, nom, line)?;
            let mut erreur = None;
            UI.with(|u| {
                let st = &mut u.borrow_mut().style;
                let mut c = |cles: &[&str], cible: &mut Color32| {
                    if let Some(v) = opt(&o, cles) {
                        match couleur::couleur(v, nom, line) {
                            Ok(x) => *cible = x,
                            Err(e) => erreur = Some(e),
                        }
                    }
                };
                c(&["fond"], &mut st.fond);
                c(&["survol"], &mut st.survol);
                c(&["appui"], &mut st.appui);
                c(&["texte", "couleur_texte"], &mut st.texte);
                c(&["accent"], &mut st.accent);
                st.taille = opt_nombre(&o, &["taille", "taille_texte"], st.taille as f64) as f32;
                st.arrondi = opt_nombre(&o, &["arrondi"], st.arrondi as f64) as f32;
            });
            erreur.map_or(Ok(Value::Null), Err)
        }
        "ui_survol" => Ok(Value::Bool(UI.with(|u| u.borrow().survol))),
        "ui_bouton" => {
            // ui_bouton(texte, x, y, largeur=auto, hauteur=auto) → vrai quand on clique.
            let t = args.first().map(Value::to_display).unwrap_or_default();
            let x = super::nombre(args, 1, nom, line)? as f32;
            let y = super::nombre(args, 2, nom, line)? as f32;
            let (taille, arrondi, st) = UI.with(|u| {
                let s = &u.borrow().style;
                (s.taille, s.arrondi, (s.fond, s.survol, s.appui, s.texte, s.accent))
            });
            let m = mesurer(&t, taille, line);
            let l = nombre_ou(args, 3, (m.x + taille * 1.6) as f64) as f32;
            let h = nombre_ou(args, 4, (m.y + taille * 0.8) as f64) as f32;
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(l, h));
            let s = saisie();
            let (_, focus) = enregistrer(&s);
            let id = ident("bouton", r);
            let dessus = r.contains(s.souris);
            let clic = UI.with(|u| {
                let mut u = u.borrow_mut();
                if dessus {
                    u.survol = true;
                }
                if s.appuye && dessus {
                    u.actif = Some(id);
                }
                let clic = s.relache && dessus && u.actif == Some(id);
                if !s.enfonce && u.actif == Some(id) {
                    u.actif = None;
                }
                clic || (focus && s.valider)
            });
            let enfonce = UI.with(|u| u.borrow().actif == Some(id)) && dessus && s.enfonce;
            let fond = if enfonce { st.2 } else if dessus || focus { st.1 } else { st.0 };
            dessiner_ecran(|| {
                rect_arrondi(r, fond, arrondi, line)?;
                if focus {
                    contour(r.expand(2.0), st.4, arrondi + 2.0, line)?;
                }
                let decal = if enfonce { 1.0 } else { 0.0 };
                texte(&t, r.center() + Vec2::splat(decal), taille, st.3, "centre", line)
            })?;
            Ok(Value::Bool(clic))
        }
        "ui_case" => {
            // ui_case(coche, texte, x, y) → nouvel état.
            let coche = args.first().is_some_and(Value::is_truthy);
            let t = args.get(1).map(Value::to_display).unwrap_or_default();
            let x = super::nombre(args, 2, nom, line)? as f32;
            let y = super::nombre(args, 3, nom, line)? as f32;
            let (taille, st) = UI.with(|u| {
                let s = &u.borrow().style;
                (s.taille, (s.fond, s.survol, s.texte, s.accent))
            });
            let cote = taille * 1.1;
            let m = mesurer(&t, taille, line);
            let boite = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(cote));
            let zone = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cote + taille * 0.5 + m.x, cote.max(m.y)));
            let s = saisie();
            let (_, focus) = enregistrer(&s);
            let id = ident("case", zone);
            let dessus = zone.contains(s.souris);
            let bascule = UI.with(|u| {
                let mut u = u.borrow_mut();
                if dessus {
                    u.survol = true;
                }
                if s.appuye && dessus {
                    u.actif = Some(id);
                }
                let clic = s.relache && dessus && u.actif == Some(id);
                if !s.enfonce && u.actif == Some(id) {
                    u.actif = None;
                }
                clic || (focus && s.valider)
            });
            let nouveau = coche != bascule;
            dessiner_ecran(|| {
                rect_arrondi(boite, if dessus || focus { st.1 } else { st.0 }, 4.0, line)?;
                if focus {
                    contour(boite.expand(2.0), st.3, 6.0, line)?;
                }
                if nouveau {
                    let a = boite.shrink(cote * 0.22);
                    let pts = [Pos2::new(a.min.x, a.center().y), Pos2::new(a.min.x + a.width() * 0.4, a.max.y), Pos2::new(a.max.x, a.min.y)];
                    super::base("polyligne", &[super::liste(pts.iter().map(|p| super::point_val(*p)).collect()), super::couleur::vers_valeur(st.3), Value::Float((cote * 0.14) as f64)], line)?;
                }
                texte(&t, Pos2::new(boite.max.x + taille * 0.5, boite.center().y), taille, st.2, "gauche", line)
            })?;
            Ok(Value::Bool(nouveau))
        }
        "ui_curseur" => {
            // ui_curseur(valeur, min, max, x, y, largeur=200, options {pas, texte}) → nouvelle valeur.
            let v = super::nombre(args, 0, nom, line)?;
            let min = nombre_ou(args, 1, 0.0);
            let max = nombre_ou(args, 2, 1.0);
            let x = super::nombre(args, 3, nom, line)? as f32;
            let y = super::nombre(args, 4, nom, line)? as f32;
            let l = nombre_ou(args, 5, 200.0) as f32;
            let o = options(args, 6, nom, line)?;
            let pas = opt_nombre(&o, &["pas"], 0.0);
            let (taille, st) = UI.with(|u| {
                let s = &u.borrow().style;
                (s.taille, (s.fond, s.survol, s.texte, s.accent))
            });
            let h = taille * 1.1;
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(l, h));
            let s = saisie();
            let (_, focus) = enregistrer(&s);
            let id = ident("curseur", r);
            let dessus = r.expand(4.0).contains(s.souris);
            let etendue = (max - min).abs().max(1e-12);
            let mut nv = v;
            UI.with(|u| {
                let mut u = u.borrow_mut();
                if dessus {
                    u.survol = true;
                }
                if s.appuye && dessus {
                    u.actif = Some(id);
                }
                if u.actif == Some(id) {
                    if s.enfonce {
                        let t = ((s.souris.x - r.min.x) / r.width()).clamp(0.0, 1.0) as f64;
                        nv = min + t * (max - min);
                    } else {
                        u.actif = None;
                    }
                }
            });
            if focus {
                let cran = if pas > 0.0 { pas } else { etendue / 20.0 };
                if s.gauche {
                    nv -= cran * (max - min).signum();
                }
                if s.droite {
                    nv += cran * (max - min).signum();
                }
            }
            if pas > 0.0 {
                nv = min + ((nv - min) / pas).round() * pas;
            }
            nv = nv.clamp(min.min(max), min.max(max));
            let t = ((nv - min) / (max - min)).clamp(0.0, 1.0) as f32;
            let rail = Rect::from_center_size(r.center(), Vec2::new(l, h * 0.25));
            let bouton = Pos2::new(r.min.x + t * l, r.center().y);
            dessiner_ecran(|| {
                rect_arrondi(rail, st.0, h * 0.125, line)?;
                rect_arrondi(Rect::from_min_max(rail.min, Pos2::new(bouton.x, rail.max.y)), st.3, h * 0.125, line)?;
                let rayon = h * 0.45;
                super::base("cercle", &[Value::Float(bouton.x as f64), Value::Float(bouton.y as f64), Value::Float(rayon as f64), super::couleur::vers_valeur(if dessus || focus { st.2 } else { st.1 })], line)?;
                if focus {
                    super::base("cercle_contour", &[Value::Float(bouton.x as f64), Value::Float(bouton.y as f64), Value::Float((rayon + 3.0) as f64), super::couleur::vers_valeur(st.3), Value::Float(2.0)], line)?;
                }
                if let Some(e) = opt(&o, &["texte", "etiquette"]) {
                    let valeur = if pas >= 1.0 || pas == 0.0 && etendue >= 20.0 { format!("{}", nv.round()) } else { format!("{nv:.2}") };
                    texte(&format!("{} : {valeur}", e.to_display()), Pos2::new(r.max.x + taille * 0.8, r.center().y), taille * 0.9, st.2, "gauche", line)?;
                }
                Ok(())
            })?;
            Ok(if pas >= 1.0 && pas.fract() == 0.0 && min.fract() == 0.0 { Value::Int(nv.round() as i64) } else { Value::Float(nv) })
        }
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}
