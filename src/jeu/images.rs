//! Images, feuilles de sprites, animations et polices des jeux.
//!
//! Une image est rangée ici (pixels en mémoire, par numéro) et le script en
//! reçoit une poignée : un dict `{"id", "largeur", "hauteur"}`, avec en plus
//! `"source": [x, y, l, h]` pour un morceau d'image (case d'une feuille de
//! sprites). Les textures egui sont créées au moment de peindre
//! (`dessin::CacheTextures`), dans la fenêtre comme dans le rendu sans
//! fenêtre. Formats lus : PNG, JPEG, GIF, BMP, WebP, QOI, TGA (tout en Rust).

use crate::value::Verrou as _;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, FontData, FontDefinitions, FontFamily, Rect, TextureOptions, Vec2};
use indexmap::IndexMap;

use super::{dict, liste, nombre, nombre_ou};
use crate::error::{FariError, FariResult};
use crate::value::Value;

pub const NOMS: &[&str] = &[
    "image_charger", "image_creer", "image_depuis_pixels", "image_pixel", "image_definir_pixel",
    "image_remplir", "image_decouper", "image_partie", "image_sauver", "image_lisse", "image_taille",
    "image_liberer", "image_copier",
    "animation", "animation_image", "animation_finie", "animation_relancer",
    "police_charger",
];

pub struct ImageJeu {
    pub pixels: Arc<ColorImage>,
    /// Augmente à chaque modification (la texture est alors renvoyée au GPU).
    pub version: u64,
    pub lisse: bool,
}

impl ImageJeu {
    pub fn options(&self) -> TextureOptions {
        if self.lisse { TextureOptions::LINEAR } else { TextureOptions::NEAREST }
    }
}

#[derive(Default)]
struct Magasin {
    images: HashMap<u64, ImageJeu>,
    prochain: u64,
    polices: Vec<(String, Arc<FontData>)>,
    polices_version: u64,
}

thread_local! {
    static MAGASIN: RefCell<Magasin> = RefCell::new(Magasin { prochain: 1, ..Default::default() });
}

pub fn avec_image<R>(id: u64, f: impl FnOnce(&ImageJeu) -> R) -> Option<R> {
    MAGASIN.with(|m| m.borrow().images.get(&id).map(f))
}

pub fn existe(id: u64) -> bool {
    MAGASIN.with(|m| m.borrow().images.contains_key(&id))
}

pub fn polices_version() -> u64 {
    MAGASIN.with(|m| m.borrow().polices_version)
}

pub fn police_existe(nom: &str) -> bool {
    MAGASIN.with(|m| m.borrow().polices.iter().any(|(n, _)| n == nom))
}

/// Polices par défaut d'egui, plus celles chargées par le script (chacune
/// dans sa famille, avec les polices par défaut en secours pour les
/// caractères manquants).
pub fn definitions_polices() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let secours = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    MAGASIN.with(|m| {
        for (nom, donnees) in &m.borrow().polices {
            defs.font_data.insert(nom.clone(), donnees.clone());
            let mut famille = vec![nom.clone()];
            famille.extend(secours.iter().cloned());
            defs.families.insert(FontFamily::Name(nom.as_str().into()), famille);
        }
    });
    defs
}

/// Range une image et renvoie sa poignée.
pub fn ranger(pixels: ColorImage, lisse: bool) -> Value {
    let [l, h] = pixels.size;
    let id = MAGASIN.with(|m| {
        let mut m = m.borrow_mut();
        let id = m.prochain;
        m.prochain += 1;
        m.images.insert(id, ImageJeu { pixels: Arc::new(pixels), version: 1, lisse });
        id
    });
    poignee(id, l, h, None)
}

fn poignee(id: u64, l: usize, h: usize, source: Option<Rect>) -> Value {
    let mut champs = vec![("id", Value::Int(id as i64))];
    match source {
        Some(s) => {
            champs.push(("largeur", Value::Float(s.width() as f64)));
            champs.push(("hauteur", Value::Float(s.height() as f64)));
            champs.push(("source", liste([s.min.x, s.min.y, s.width(), s.height()].iter().map(|v| Value::Float(*v as f64)).collect())));
        }
        None => {
            champs.push(("largeur", Value::Int(l as i64)));
            champs.push(("hauteur", Value::Int(h as i64)));
        }
    }
    dict(champs)
}

/// Une image prête à dessiner : numéro, partie source (pixels), taille totale.
#[derive(Clone, Copy, Debug)]
pub struct Vue {
    pub id: u64,
    pub source: Rect,
    pub taille: Vec2,
}

impl Vue {
    /// Coordonnées de texture (0–1) de la partie source.
    pub fn uv(&self) -> Rect {
        Rect::from_min_max((self.source.min.to_vec2() / self.taille).to_pos2(), (self.source.max.to_vec2() / self.taille).to_pos2())
    }
}

fn champ(d: &IndexMap<String, Value>, k: &str) -> Option<Value> {
    d.get(k).cloned()
}

/// Lit une poignée d'image (ou l'image courante d'une animation).
pub fn vue(v: &Value, fonction: &str, line: usize) -> FariResult<Vue> {
    let erreur = || FariError::at(format!("{fonction} : image attendue (résultat de image_charger, image_decouper, animation…)."), line);
    let Value::Dict(d) = v else { return Err(erreur()) };
    let d = d.0.verrou().clone();
    if matches!(d.get("type"), Some(Value::Str(t)) if t == "animation") {
        let image = image_animation(&d).ok_or_else(|| FariError::at(format!("{fonction} : animation sans images."), line))?;
        return vue(&image, fonction, line);
    }
    let id = champ(&d, "id").and_then(|v| v.to_int()).ok_or_else(erreur)? as u64;
    let taille = avec_image(id, |img| Vec2::new(img.pixels.size[0] as f32, img.pixels.size[1] as f32))
        .ok_or_else(|| FariError::at(format!("{fonction} : cette image a été libérée."), line))?;
    let source = match champ(&d, "source") {
        Some(Value::List(l)) => {
            let s: Vec<f32> = l.0.verrou().iter().filter_map(Value::to_number).map(|x| x as f32).collect();
            match s.as_slice() {
                [x, y, l, h] => Rect::from_min_size(egui::pos2(*x, *y), Vec2::new(*l, *h)),
                _ => return Err(erreur()),
            }
        }
        _ => Rect::from_min_size(egui::Pos2::ZERO, taille),
    };
    Ok(Vue { id, source, taille })
}

fn image_animation(d: &IndexMap<String, Value>) -> Option<Value> {
    let images = match d.get("images") {
        Some(Value::List(l)) => l.0.verrou().clone(),
        _ => return None,
    };
    if images.is_empty() {
        return None;
    }
    let ips = d.get("ips").and_then(Value::to_number).unwrap_or(10.0);
    let debut = d.get("debut").and_then(Value::to_number).unwrap_or(0.0);
    let boucle = d.get("boucle").is_none_or(Value::is_truthy);
    let n = images.len();
    let pas = ((super::temps() - debut) * ips).floor().max(0.0) as usize;
    let i = if boucle { pas % n } else { pas.min(n - 1) };
    Some(images[i].clone())
}

fn chemin(args: &[Value], fonction: &str, line: usize) -> FariResult<String> {
    match args.first() {
        Some(Value::Str(s)) if !s.is_empty() => Ok(s.clone()),
        _ => Err(FariError::at(format!("{fonction} : chemin de fichier attendu."), line)),
    }
}

/// Lit un fichier image en pixels RGBA.
pub fn lire_fichier(chemin: &str) -> Result<ColorImage, String> {
    let img = image::ImageReader::open(crate::paquet::chemin(chemin).as_ref())
        .map_err(|e| format!("« {chemin} » : {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("« {chemin} » : {e}"))?
        .decode()
        .map_err(|e| format!("« {chemin} » : {e}"))?
        .to_rgba8();
    let (l, h) = img.dimensions();
    Ok(ColorImage::from_rgba_unmultiplied([l as usize, h as usize], img.as_raw()))
}

fn modifier(id: u64, f: impl FnOnce(&mut ColorImage)) -> bool {
    MAGASIN.with(|m| {
        let mut m = m.borrow_mut();
        match m.images.get_mut(&id) {
            Some(img) => {
                f(Arc::make_mut(&mut img.pixels));
                img.version += 1;
                true
            }
            None => false,
        }
    })
}

fn coord(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<i64> {
    Ok(nombre(args, i, fonction, line)?.floor() as i64)
}

pub fn appeler(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    let arg = |i: usize| args.get(i).ok_or_else(|| FariError::at(format!("{nom} : argument n°{} manquant.", i + 1), line));
    match nom {
        "image_charger" => {
            let c = chemin(args, nom, line)?;
            let pixels = lire_fichier(&c).map_err(|e| FariError::at(format!("{nom} : {e}"), line))?;
            let lisse = args.get(1).is_none_or(Value::is_truthy);
            Ok(ranger(pixels, lisse))
        }
        "image_creer" => {
            let (l, h) = (nombre(args, 0, nom, line)?, nombre(args, 1, nom, line)?);
            if !(1.0..=16384.0).contains(&l) || !(1.0..=16384.0).contains(&h) {
                return Err(FariError::at(format!("{nom} : taille entre 1 et 16384 pixels attendue."), line));
            }
            let fond = super::couleur::couleur_ou(args, 2, Color32::TRANSPARENT, nom, line)?;
            Ok(ranger(ColorImage::filled([l as usize, h as usize], fond), false))
        }
        "image_depuis_pixels" => {
            let (l, h) = (nombre(args, 0, nom, line)? as usize, nombre(args, 1, nom, line)? as usize);
            let pixels = match arg(2)? {
                Value::List(p) => p.0.verrou().clone(),
                _ => return Err(FariError::at(format!("{nom}(l, h, pixels) : liste de couleurs attendue."), line)),
            };
            // Liste à plat (l·h couleurs) ou liste de lignes.
            let plats: Vec<Value> = if pixels.iter().all(|p| matches!(p, Value::List(r) if r.0.verrou().len() == l)) && pixels.len() == h {
                pixels.iter().flat_map(|r| match r { Value::List(r) => r.0.verrou().clone(), _ => vec![] }).collect()
            } else {
                pixels
            };
            if plats.len() != l * h || l == 0 || h == 0 {
                return Err(FariError::at(format!("{nom} : {} couleurs attendues ({l}×{h}), {} reçues.", l * h, plats.len()), line));
            }
            let couleurs = plats.iter().map(|c| super::couleur::couleur(c, nom, line)).collect::<FariResult<Vec<_>>>()?;
            Ok(ranger(ColorImage::new([l, h], couleurs), false))
        }
        "image_pixel" => {
            let v = vue(arg(0)?, nom, line)?;
            let (x, y) = (coord(args, 1, nom, line)?, coord(args, 2, nom, line)?);
            let (sx, sy) = (v.source.min.x as i64 + x, v.source.min.y as i64 + y);
            if x < 0 || y < 0 || x >= v.source.width() as i64 || y >= v.source.height() as i64 {
                return Ok(Value::Null);
            }
            let c = avec_image(v.id, |img| img.pixels.pixels[sy as usize * img.pixels.size[0] + sx as usize]).unwrap_or_default();
            Ok(super::couleur::vers_valeur(c))
        }
        "image_definir_pixel" => {
            let v = vue(arg(0)?, nom, line)?;
            let (x, y) = (coord(args, 1, nom, line)?, coord(args, 2, nom, line)?);
            let c = super::couleur::couleur(arg(3)?, nom, line)?;
            if x >= 0 && y >= 0 && x < v.source.width() as i64 && y < v.source.height() as i64 {
                let (sx, sy) = ((v.source.min.x as i64 + x) as usize, (v.source.min.y as i64 + y) as usize);
                modifier(v.id, |img| {
                    let l = img.size[0];
                    img.pixels[sy * l + sx] = c;
                });
            }
            Ok(Value::Null)
        }
        "image_remplir" => {
            let v = vue(arg(0)?, nom, line)?;
            let c = super::couleur::couleur(arg(1)?, nom, line)?;
            modifier(v.id, |img| {
                let l = img.size[0];
                for y in v.source.min.y as usize..v.source.max.y as usize {
                    for x in v.source.min.x as usize..v.source.max.x as usize {
                        img.pixels[y * l + x] = c;
                    }
                }
            });
            Ok(Value::Null)
        }
        "image_decouper" => {
            let v = vue(arg(0)?, nom, line)?;
            let (cl, ch) = (nombre(args, 1, nom, line)? as f32, nombre_ou(args, 2, nombre(args, 1, nom, line)?) as f32);
            let marge = nombre_ou(args, 3, 0.0) as f32;
            let espace = nombre_ou(args, 4, 0.0) as f32;
            if cl < 1.0 || ch < 1.0 {
                return Err(FariError::at(format!("{nom}(image, l_case, h_case) : taille de case d'au moins 1 pixel."), line));
            }
            let mut cases = Vec::new();
            let mut y = v.source.min.y + marge;
            while y + ch <= v.source.max.y + 1e-3 {
                let mut x = v.source.min.x + marge;
                while x + cl <= v.source.max.x + 1e-3 {
                    cases.push(poignee(v.id, 0, 0, Some(Rect::from_min_size(egui::pos2(x, y), Vec2::new(cl, ch)))));
                    x += cl + espace;
                }
                y += ch + espace;
            }
            Ok(liste(cases))
        }
        "image_partie" => {
            let v = vue(arg(0)?, nom, line)?;
            let (x, y, l, h) = (nombre(args, 1, nom, line)? as f32, nombre(args, 2, nom, line)? as f32, nombre(args, 3, nom, line)? as f32, nombre(args, 4, nom, line)? as f32);
            let r = Rect::from_min_size(v.source.min + Vec2::new(x, y), Vec2::new(l, h)).intersect(v.source);
            if r.width() <= 0.0 || r.height() <= 0.0 {
                return Err(FariError::at(format!("{nom} : la partie demandée est hors de l'image."), line));
            }
            Ok(poignee(v.id, 0, 0, Some(r)))
        }
        "image_copier" => {
            let v = vue(arg(0)?, nom, line)?;
            let (pixels, lisse) = avec_image(v.id, |img| (extraire(&img.pixels, v.source), img.lisse)).unwrap();
            Ok(ranger(pixels, lisse))
        }
        "image_sauver" => {
            let v = vue(arg(0)?, nom, line)?;
            let c = match args.get(1) {
                Some(Value::Str(s)) => s.clone(),
                _ => return Err(FariError::at(format!("{nom}(image, chemin) : chemin attendu."), line)),
            };
            let pixels = avec_image(v.id, |img| extraire(&img.pixels, v.source)).unwrap();
            sauver_png(&pixels, &c).map_err(|e| FariError::at(format!("{nom} : {e}"), line))?;
            Ok(Value::Null)
        }
        "image_lisse" => {
            let v = vue(arg(0)?, nom, line)?;
            let lisse = args.get(1).is_none_or(Value::is_truthy);
            MAGASIN.with(|m| {
                if let Some(img) = m.borrow_mut().images.get_mut(&v.id) {
                    img.lisse = lisse;
                    img.version += 1;
                }
            });
            Ok(Value::Null)
        }
        "image_taille" => {
            let v = vue(arg(0)?, nom, line)?;
            Ok(liste(vec![Value::Int(v.source.width().round() as i64), Value::Int(v.source.height().round() as i64)]))
        }
        "image_liberer" => {
            let v = vue(arg(0)?, nom, line)?;
            MAGASIN.with(|m| m.borrow_mut().images.remove(&v.id));
            Ok(Value::Null)
        }
        "animation" => {
            let images = match arg(0)? {
                Value::List(l) if !l.0.verrou().is_empty() => l.0.verrou().clone(),
                _ => return Err(FariError::at(format!("{nom}(images, ips, boucle) : liste d'images non vide attendue."), line)),
            };
            for img in &images {
                vue(img, nom, line)?;
            }
            let ips = nombre_ou(args, 1, 10.0);
            let boucle = args.get(2).is_none_or(Value::is_truthy);
            Ok(dict(vec![
                ("type", Value::Str("animation".into())),
                ("images", liste(images)),
                ("ips", Value::Float(ips)),
                ("boucle", Value::Bool(boucle)),
                ("debut", Value::Float(super::temps())),
            ]))
        }
        "animation_image" => {
            let Value::Dict(d) = arg(0)? else { return Err(FariError::at(format!("{nom} : animation attendue."), line)) };
            let d = d.0.verrou().clone();
            Ok(image_animation(&d).unwrap_or(Value::Null))
        }
        "animation_finie" => {
            let Value::Dict(d) = arg(0)? else { return Err(FariError::at(format!("{nom} : animation attendue."), line)) };
            let d = d.0.verrou().clone();
            let n = match d.get("images") { Some(Value::List(l)) => l.0.verrou().len(), _ => 0 } as f64;
            let ips = d.get("ips").and_then(Value::to_number).unwrap_or(10.0);
            let debut = d.get("debut").and_then(Value::to_number).unwrap_or(0.0);
            let boucle = d.get("boucle").is_none_or(Value::is_truthy);
            Ok(Value::Bool(!boucle && (super::temps() - debut) * ips >= n))
        }
        "animation_relancer" => {
            let Value::Dict(d) = arg(0)? else { return Err(FariError::at(format!("{nom} : animation attendue."), line)) };
            d.poser(nom, "debut", Value::Float(super::temps())).map_err(|e| e.with_line(line))?;
            Ok(Value::Null)
        }
        "police_charger" => {
            let c = chemin(args, nom, line)?;
            let octets = std::fs::read(crate::paquet::chemin(&c).as_ref()).map_err(|e| FariError::at(format!("{nom} : « {c} » : {e}"), line))?;
            let nom_police = match args.get(1) {
                Some(Value::Str(s)) if !s.is_empty() => s.clone(),
                _ => std::path::Path::new(&c).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "police".into()),
            };
            // Vérifie que c'est une vraie police avant de l'installer (sinon egui paniquerait au rendu).
            if !(octets.starts_with(&[0, 1, 0, 0]) || octets.starts_with(b"OTTO") || octets.starts_with(b"true") || octets.starts_with(b"ttcf")) {
                return Err(FariError::at(format!("{nom} : « {c} » n'est pas une police TrueType/OpenType (.ttf, .otf)."), line));
            }
            MAGASIN.with(|m| {
                let mut m = m.borrow_mut();
                m.polices.retain(|(n, _)| n != &nom_police);
                m.polices.push((nom_police.clone(), Arc::new(FontData::from_owned(octets))));
                m.polices_version += 1;
            });
            Ok(Value::Str(nom_police))
        }
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}

/// Copie d'une partie d'image.
pub fn extraire(img: &ColorImage, r: Rect) -> ColorImage {
    let (x0, y0) = (r.min.x.max(0.0) as usize, r.min.y.max(0.0) as usize);
    let (l, h) = ((r.width() as usize).min(img.size[0] - x0), (r.height() as usize).min(img.size[1] - y0));
    let mut pixels = Vec::with_capacity(l * h);
    for y in y0..y0 + h {
        pixels.extend_from_slice(&img.pixels[y * img.size[0] + x0..y * img.size[0] + x0 + l]);
    }
    ColorImage::new([l, h], pixels)
}

/// Enregistre une image en PNG (couleurs non prémultipliées).
pub fn sauver_png(img: &ColorImage, chemin: &str) -> Result<(), String> {
    let octets: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let tampon = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, octets).ok_or("taille d'image incohérente")?;
    tampon.save_with_format(chemin, image::ImageFormat::Png).map_err(|e| format!("« {chemin} » : {e}"))
}
