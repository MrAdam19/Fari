//! 3D des jeux : caméra, lumières, brouillard, primitives, modèles OBJ.
//!
//! Comme la 2D, la 3D se dessine à chaque image (`cube(...)`, `sphere(...)`…).
//! Caméra, lumières, ciel et brouillard, eux, restent réglés jusqu'au
//! prochain changement. Les objets 3D d'une image forment une scène, rendue
//! avec un tampon de profondeur à l'endroit où elle est dessinée : la 2D
//! dessinée avant est derrière, celle dessinée après (interface) devant.
//!
//! Dans la fenêtre, la scène est rendue par la carte graphique (wgpu,
//! anticrénelage 4×) ; sans fenêtre, par un rastériseur logiciel qui suit
//! les mêmes formules (captures d'écran, tests).

pub mod gpu;
pub mod logiciel;
pub mod maillage;
pub mod math;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Vec2};
use indexmap::IndexMap;

pub use gpu::Rendu;
use maillage::{Maillage, Sommet};
use math::{Mat4, V3};

use super::{couleur, dict, liste, nombre_ou, options, opt, opt_bool, opt_nombre};
use crate::error::{FariError, FariResult};
use crate::value::Value;

pub const NOMS: &[&str] = &[
    "camera3d", "lumiere_ambiante", "lumiere_directionnelle", "lumiere_point", "lumiere_modifier",
    "lumiere_retirer", "lumieres_vider", "brouillard", "ciel", "scene3d_zone",
    "cube", "pave", "sphere", "cylindre", "cone", "plan", "tore", "panneau3d",
    "ligne3d", "grille3d", "axes3d",
    "maillage_charger", "maillage_creer", "maillage_dessiner",
    "monde3d_vers_ecran", "ecran_vers_rayon3d", "ecran_vers_sol",
];

/// Texture d'un objet 3D : image (ou partie d'image) du script.
#[derive(Clone, Debug)]
pub struct Texture3d {
    pub id: u64,
    /// Partie de l'image : décalage (u, v) et taille (du, dv), en 0–1.
    pub uv: [f32; 4],
    pub repetition: [f32; 2],
    pub lisse: bool,
}

#[derive(Clone, Debug)]
pub struct Objet3d {
    pub maillage: Arc<Maillage>,
    pub modele: Mat4,
    pub normales: Mat4,
    /// Couleur linéaire, opacité comprise.
    pub couleur: [f32; 4],
    pub texture: Option<Texture3d>,
    pub sans_lumiere: bool,
    pub brillance: f32,
    /// Distance à la caméra (tri des objets transparents).
    pub distance: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Lumiere {
    /// Directionnelle : direction *vers* la lumière, w = 0. Ponctuelle : position, w = 1.
    pub position: [f32; 4],
    /// Couleur linéaire × intensité ; w = portée (ponctuelle).
    pub couleur: [f32; 4],
}

/// Scène 3D d'une image, prête à rendre.
#[derive(Debug)]
pub struct Scene {
    /// Zone de l'écran logique où la scène est rendue.
    pub zone: Rect,
    pub vue_proj: Mat4,
    pub camera: V3,
    pub ambiante: [f32; 3],
    pub lumieres: Vec<Lumiere>,
    /// Couleur linéaire, début, fin.
    pub brouillard: Option<([f32; 3], f32, f32)>,
    /// Fond linéaire prémultiplié (sinon transparent : la 2D d'avant se voit).
    pub ciel: Option<[f32; 4]>,
    /// Opaques d'abord, puis transparents du plus loin au plus proche.
    pub objets: Vec<Objet3d>,
    pub nb_opaques: usize,
    /// Segments (paires de sommets), sans éclairage.
    pub lignes: Vec<Sommet>,
}

pub const LUMIERES_MAX: usize = 8;

#[derive(Clone, Copy)]
struct Camera3d {
    position: V3,
    cible: V3,
    haut: V3,
    champ: f32,
    proche: f32,
    loin: f32,
    ortho: Option<f32>,
}

#[derive(Clone, Copy)]
struct LumiereDef {
    ponctuelle: bool,
    vecteur: V3,
    couleur: Color32,
    intensite: f32,
    portee: f32,
}

struct Etat3d {
    camera: Camera3d,
    lumieres: Vec<Option<LumiereDef>>,
    ambiante: (Color32, f32),
    brouillard: Option<(Color32, f32, f32)>,
    ciel: Option<Color32>,
    zone: Option<Rect>,
    objets: Vec<Objet3d>,
    lignes: Vec<Sommet>,
    maillages: HashMap<u64, Arc<Maillage>>,
}

impl Default for Etat3d {
    fn default() -> Self {
        Etat3d {
            camera: Camera3d { position: [0.0, 3.0, 8.0], cible: [0.0; 3], haut: [0.0, 1.0, 0.0], champ: 60.0, proche: 0.1, loin: 1000.0, ortho: None },
            lumieres: Vec::new(),
            ambiante: (Color32::WHITE, 0.25),
            brouillard: None,
            ciel: None,
            zone: None,
            objets: Vec::new(),
            lignes: Vec::new(),
            maillages: HashMap::new(),
        }
    }
}

thread_local! {
    static ETAT: RefCell<Etat3d> = RefCell::new(Etat3d::default());
}

fn avec<R>(f: impl FnOnce(&mut Etat3d) -> R) -> R {
    ETAT.with(|e| f(&mut e.borrow_mut()))
}

/// Nouveau jeu : tout est remis à zéro (les maillages chargés restent).
pub fn reinitialiser() {
    avec(|e| {
        let maillages = std::mem::take(&mut e.maillages);
        *e = Etat3d::default();
        e.maillages = maillages;
    });
}

impl Etat3d {
    fn zone(&self, logique: Vec2) -> Rect {
        self.zone.unwrap_or(Rect::from_min_size(Pos2::ZERO, logique))
    }

    fn vue(&self) -> Mat4 {
        Mat4::regarder(self.camera.position, self.camera.cible, self.camera.haut)
    }

    fn proj(&self, zone: Rect) -> Mat4 {
        let c = &self.camera;
        let aspect = (zone.width() / zone.height().max(1e-3)).max(1e-3);
        match c.ortho {
            Some(demi) => Mat4::orthographique(demi * aspect, demi, c.proche, c.loin),
            None => Mat4::perspective(c.champ.clamp(1.0, 179.0).to_radians(), aspect, c.proche.max(1e-4), c.loin.max(c.proche + 1e-3)),
        }
    }
}

/// Termine la scène de l'image en cours (s'il y a quelque chose à rendre).
pub fn prendre(logique: Vec2) -> Option<Scene> {
    avec(|e| {
        if e.objets.is_empty() && e.lignes.is_empty() {
            return None;
        }
        let zone = e.zone(logique);
        let vue_proj = e.proj(zone).mul(&e.vue());
        let lin = |c: Color32, k: f32| {
            let l = math::couleur_lineaire(c);
            [l[0] * k, l[1] * k, l[2] * k]
        };
        let a = lin(e.ambiante.0, e.ambiante.1);
        let mut lumieres: Vec<Lumiere> = e.lumieres.iter().flatten().take(LUMIERES_MAX).map(|l| {
            let c = lin(l.couleur, l.intensite);
            if l.ponctuelle {
                Lumiere { position: [l.vecteur[0], l.vecteur[1], l.vecteur[2], 1.0], couleur: [c[0], c[1], c[2], l.portee] }
            } else {
                let d = math::normaliser(math::fois(l.vecteur, -1.0));
                Lumiere { position: [d[0], d[1], d[2], 0.0], couleur: [c[0], c[1], c[2], 0.0] }
            }
        }).collect();
        if e.lumieres.iter().all(Option::is_none) {
            // Soleil par défaut, venant d'en haut, un peu de face et de gauche.
            let d = math::normaliser([0.4, 1.0, 0.6]);
            lumieres.push(Lumiere { position: [d[0], d[1], d[2], 0.0], couleur: [0.9, 0.9, 0.88, 0.0] });
        }
        let mut objets = std::mem::take(&mut e.objets);
        let (mut opaques, mut transparents): (Vec<_>, Vec<_>) = objets.drain(..).partition(|o| o.couleur[3] >= 0.999);
        transparents.sort_by(|a, b| b.distance.total_cmp(&a.distance));
        let nb_opaques = opaques.len();
        opaques.extend(transparents);
        Some(Scene {
            zone,
            vue_proj,
            camera: e.camera.position,
            ambiante: a,
            lumieres,
            brouillard: e.brouillard.map(|(c, d, f)| (lin(c, 1.0), d, f)),
            ciel: e.ciel.map(|c| {
                let l = math::couleur_lineaire(c);
                [l[0] * l[3], l[1] * l[3], l[2] * l[3], l[3]]
            }),
            objets: opaques,
            nb_opaques,
            lignes: std::mem::take(&mut e.lignes),
        })
    })
}

// ─── Arguments ───────────────────────────────────────────────────────────

/// Point ou vecteur 3D : `[x, y, z]` ou dict/objet avec `x`, `y`, `z`.
pub fn v3(v: &Value) -> Option<V3> {
    match v {
        Value::List(l) => {
            let l = l.0.lock().unwrap();
            match l.as_slice() {
                [x, y, z] | [x, y, z, _] => Some([x.to_number()? as f32, y.to_number()? as f32, z.to_number()? as f32]),
                [x, y] => Some([x.to_number()? as f32, y.to_number()? as f32, 0.0]),
                _ => None,
            }
        }
        Value::Dict(_) | Value::Instance(_) => Some([
            super::geometrie::champ_nombre(v, &["x"])? as f32,
            super::geometrie::champ_nombre(v, &["y"])? as f32,
            super::geometrie::champ_nombre(v, &["z"]).unwrap_or(0.0) as f32,
        ]),
        _ => None,
    }
}

fn v3_arg(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<V3> {
    let v = args.get(i).ok_or_else(|| FariError::at(format!("{fonction} : argument n°{} (point [x, y, z]) manquant.", i + 1), line))?;
    v3(v).ok_or_else(|| FariError::at(format!("{fonction} : argument n°{} — point [x, y, z] attendu, reçu {}.", i + 1, v.to_display()), line))
}

fn v3_val(p: V3) -> Value {
    liste(p.iter().map(|x| Value::Float(*x as f64)).collect())
}

/// Couleur directe ou dict d'options en position `i` (puis options en `i + 1`).
fn couleur_et_options(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<(Option<Color32>, IndexMap<String, Value>)> {
    match args.get(i) {
        None | Some(Value::Null) => Ok((None, options(args, i + 1, fonction, line)?)),
        Some(Value::Dict(d)) if !d.0.lock().unwrap().contains_key("r") => Ok((None, options(args, i, fonction, line)?)),
        Some(v) => Ok((Some(couleur::couleur(v, fonction, line)?), options(args, i + 1, fonction, line)?)),
    }
}

/// Ajoute un objet : `base` (taille, orientation propre) puis options
/// `rotation`, `echelle` ; position `p`.
fn objet(maillage: Arc<Maillage>, p: V3, base: Mat4, c: Option<Color32>, o: &IndexMap<String, Value>, fonction: &str, line: usize) -> FariResult<()> {
    let couleur_v = match (c, opt(o, &["couleur"])) {
        (Some(c), _) => c,
        (None, Some(v)) => couleur::couleur(v, fonction, line)?,
        (None, None) => Color32::WHITE,
    };
    let rotation = match opt(o, &["rotation"]) {
        None => [0.0; 3],
        Some(v) => match v.to_number() {
            Some(y) => [0.0, y as f32, 0.0],
            None => v3(v).ok_or_else(|| FariError::at(format!("{fonction} : rotation [x, y, z] (degrés) ou nombre (autour de y) attendue."), line))?,
        },
    };
    let echelle = match opt(o, &["echelle"]) {
        None => [1.0; 3],
        Some(v) => match v.to_number() {
            Some(k) => [k as f32; 3],
            None => v3(v).ok_or_else(|| FariError::at(format!("{fonction} : échelle nombre ou [x, y, z] attendue."), line))?,
        },
    };
    let texture = match opt(o, &["texture", "image"]) {
        None | Some(Value::Null) => None,
        Some(v) => {
            let vue = super::images::vue(v, fonction, line)?;
            let uv = vue.uv();
            let lisse = match opt(o, &["lisse"]) {
                Some(l) => l.is_truthy(),
                None => super::images::avec_image(vue.id, |i| i.lisse).unwrap_or(true),
            };
            let rep = match opt(o, &["repetition", "repeter"]) {
                None => [1.0, 1.0],
                Some(v) => match v.to_number() {
                    Some(k) => [k as f32; 2],
                    None => {
                        let p = super::pt(v, fonction, line)?;
                        [p.x, p.y]
                    }
                },
            };
            Some(Texture3d { id: vue.id, uv: [uv.min.x, uv.min.y, uv.width(), uv.height()], repetition: rep, lisse })
        }
    };
    let mut lin = math::couleur_lineaire(couleur_v);
    lin[3] *= opt_nombre(o, &["opacite"], 1.0).clamp(0.0, 1.0) as f32;
    let modele = Mat4::translation(p).mul(&Mat4::rotation_degres(rotation)).mul(&Mat4::echelle(echelle)).mul(&base);
    avec(|e| {
        let distance = math::longueur(math::moins(p, e.camera.position));
        e.objets.push(Objet3d {
            normales: modele.normales(),
            maillage,
            modele,
            couleur: lin,
            texture,
            sans_lumiere: opt_bool(o, &["sans_lumiere", "emission", "lumineux"], false),
            brillance: opt_nombre(o, &["brillance"], 0.25).clamp(0.0, 1.0) as f32,
            distance,
        });
    });
    Ok(())
}

fn ligne(a: V3, b: V3, c: Color32) {
    let l = math::couleur_lineaire(c);
    avec(|e| {
        for p in [a, b] {
            e.lignes.push(Sommet { pos: p, normale: [0.0, 1.0, 0.0], uv: [0.0; 2], couleur: l });
        }
    });
}

fn maillage_de(v: &Value, fonction: &str, line: usize) -> FariResult<Arc<Maillage>> {
    let id = match v {
        Value::Dict(d) => {
            let d = d.0.lock().unwrap();
            if matches!(d.get("type"), Some(Value::Str(t)) if t == "maillage") { d.get("id").and_then(Value::to_number) } else { None }
        }
        _ => None,
    };
    let id = id.ok_or_else(|| FariError::at(format!("{fonction} : maillage attendu (résultat de maillage_charger ou maillage_creer)."), line))? as u64;
    avec(|e| e.maillages.get(&id).cloned()).ok_or_else(|| FariError::at(format!("{fonction} : maillage inconnu."), line))
}

fn ranger_maillage(m: Maillage) -> Value {
    let (min, max) = m.boite;
    let infos = vec![
        ("type", Value::Str("maillage".into())),
        ("id", Value::Int(m.id as i64)),
        ("sommets", Value::Int(m.sommets.len() as i64)),
        ("triangles", Value::Int((m.indices.len() / 3) as i64)),
        ("min", v3_val(min)),
        ("max", v3_val(max)),
    ];
    let id = m.id;
    avec(|e| e.maillages.insert(id, Arc::new(m)));
    dict(infos)
}

/// Maillage depuis des listes Fari : sommets [[x,y,z]…], faces [[1,2,3]…] (numérotées depuis 1).
fn creer_maillage(args: &[Value], fonction: &str, line: usize) -> FariResult<Maillage> {
    let lst = |v: Option<&Value>, quoi: &str| -> FariResult<Vec<Value>> {
        match v {
            Some(Value::List(l)) => Ok(l.0.lock().unwrap().clone()),
            _ => Err(FariError::at(format!("{fonction} : liste de {quoi} attendue."), line)),
        }
    };
    let pos: Vec<V3> = lst(args.first(), "sommets [x, y, z]")?.iter().map(|v| v3(v).ok_or_else(|| FariError::at(format!("{fonction} : sommet [x, y, z] attendu, reçu {}.", v.to_display()), line))).collect::<FariResult<_>>()?;
    let faces = lst(args.get(1), "faces [a, b, c]")?;
    let o = options(args, 2, fonction, line)?;
    let couleurs: Option<Vec<Color32>> = match opt(&o, &["couleurs"]) {
        Some(Value::List(l)) => Some(l.0.lock().unwrap().iter().map(|c| couleur::couleur(c, fonction, line)).collect::<FariResult<_>>()?),
        _ => None,
    };
    let uvs: Option<Vec<Pos2>> = match opt(&o, &["uv", "uvs"]) {
        Some(Value::List(l)) => Some(l.0.lock().unwrap().iter().map(|p| super::pt(p, fonction, line)).collect::<FariResult<_>>()?),
        _ => None,
    };
    let lisse = opt_bool(&o, &["lisse", "normales_lisses"], false);
    let mut sommets: Vec<Sommet> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let sommet = |i: usize| Sommet {
        pos: pos[i],
        normale: [0.0; 3],
        uv: uvs.as_ref().and_then(|u| u.get(i)).map(|p| [p.x, p.y]).unwrap_or([0.0; 2]),
        couleur: couleurs.as_ref().and_then(|c| c.get(i)).map(|c| math::couleur_lineaire(*c)).unwrap_or([1.0; 4]),
    };
    if lisse {
        sommets = (0..pos.len()).map(sommet).collect();
    }
    for f in &faces {
        let ix: Vec<usize> = match f {
            Value::List(l) => l.0.lock().unwrap().iter().map(|x| x.to_number().map(|n| n as i64 - 1)).collect::<Option<Vec<i64>>>()
                .filter(|v| v.len() >= 3 && v.iter().all(|i| *i >= 0 && (*i as usize) < pos.len()))
                .map(|v| v.into_iter().map(|i| i as usize).collect())
                .ok_or_else(|| FariError::at(format!("{fonction} : face {} invalide (au moins 3 numéros de sommets, à partir de 1).", f.to_display()), line))?,
            _ => return Err(FariError::at(format!("{fonction} : face [a, b, c] attendue, reçu {}.", f.to_display()), line)),
        };
        if lisse {
            for j in 1..ix.len() - 1 {
                indices.extend_from_slice(&[ix[0] as u32, ix[j] as u32, ix[j + 1] as u32]);
            }
        } else {
            // Faces à plat : sommets propres à chaque face.
            let base = sommets.len() as u32;
            for &i in &ix {
                sommets.push(sommet(i));
            }
            for j in 1..ix.len() as u32 - 1 {
                indices.extend_from_slice(&[base, base + j, base + j + 1]);
            }
        }
    }
    maillage::calculer_normales(&mut sommets, &indices);
    Ok(Maillage::new(sommets, indices))
}

/// Rayon (origine, direction) passant par le point `p` de l'écran logique.
fn rayon(e: &Etat3d, p: Pos2, logique: Vec2) -> Option<(V3, V3)> {
    let zone = e.zone(logique);
    let inv = e.proj(zone).mul(&e.vue()).inverse()?;
    let nx = (p.x - zone.min.x) / zone.width() * 2.0 - 1.0;
    let ny = 1.0 - (p.y - zone.min.y) / zone.height() * 2.0;
    let a = inv.point([nx, ny, 0.0]);
    let b = inv.point([nx, ny, 1.0]);
    Some((a, math::normaliser(math::moins(b, a))))
}

pub fn appeler(nom: &str, args: &[Value], line: usize, logique: Vec2) -> FariResult<Value> {
    let err = |m: String| FariError::at(format!("{nom} : {m}"), line);
    match nom {
        "camera3d" => {
            if args.is_empty() {
                return Ok(avec(|e| dict(vec![
                    ("position", v3_val(e.camera.position)),
                    ("cible", v3_val(e.camera.cible)),
                    ("champ", Value::Float(e.camera.champ as f64)),
                ])));
            }
            let position = v3_arg(args, 0, nom, line)?;
            let cible = match args.get(1) {
                None | Some(Value::Null) => [0.0; 3],
                Some(v) => v3(v).ok_or_else(|| err("cible [x, y, z] attendue.".into()))?,
            };
            let o = options(args, 2, nom, line)?;
            avec(|e| {
                let c = &mut e.camera;
                c.position = position;
                c.cible = cible;
                if let Some(h) = opt(&o, &["haut"]).and_then(v3) {
                    c.haut = h;
                }
                c.champ = opt_nombre(&o, &["champ", "fov", "angle"], c.champ as f64) as f32;
                c.proche = opt_nombre(&o, &["proche"], c.proche as f64) as f32;
                c.loin = opt_nombre(&o, &["loin"], c.loin as f64) as f32;
                if let Some(v) = opt(&o, &["orthographique", "ortho"]) {
                    c.ortho = if v.is_truthy() { Some(opt_nombre(&o, &["taille"], 5.0) as f32) } else { None };
                } else if let Some(t) = opt(&o, &["taille"]).and_then(Value::to_number) {
                    if c.ortho.is_some() {
                        c.ortho = Some(t as f32);
                    }
                }
            });
            Ok(Value::Null)
        }
        "lumiere_ambiante" => {
            let c = couleur::couleur_ou(args, 0, Color32::WHITE, nom, line)?;
            let k = nombre_ou(args, 1, 0.25) as f32;
            avec(|e| e.ambiante = (c, k.max(0.0)));
            Ok(Value::Null)
        }
        "lumiere_directionnelle" | "lumiere_point" => {
            let ponctuelle = nom == "lumiere_point";
            let vecteur = v3_arg(args, 0, nom, line)?;
            let def = LumiereDef {
                ponctuelle,
                vecteur,
                couleur: couleur::couleur_ou(args, 1, Color32::WHITE, nom, line)?,
                intensite: nombre_ou(args, 2, 1.0).max(0.0) as f32,
                portee: nombre_ou(args, 3, 10.0).max(0.001) as f32,
            };
            let id = avec(|e| {
                if e.lumieres.iter().flatten().count() >= LUMIERES_MAX {
                    return Err(err(format!("{LUMIERES_MAX} lumières au plus (lumiere_retirer pour en enlever).")));
                }
                match e.lumieres.iter().position(Option::is_none) {
                    Some(i) => {
                        e.lumieres[i] = Some(def);
                        Ok(i)
                    }
                    None => {
                        e.lumieres.push(Some(def));
                        Ok(e.lumieres.len() - 1)
                    }
                }
            })?;
            Ok(Value::Int(id as i64 + 1))
        }
        "lumiere_modifier" => {
            let id = super::nombre(args, 0, nom, line)? as i64 - 1;
            let o = options(args, 1, nom, line)?;
            let c = match opt(&o, &["couleur"]) {
                Some(v) => Some(couleur::couleur(v, nom, line)?),
                None => None,
            };
            avec(|e| {
                let Some(Some(l)) = e.lumieres.get_mut(id.max(0) as usize).filter(|_| id >= 0) else {
                    return Err(err("lumière inconnue.".into()));
                };
                if let Some(p) = opt(&o, &["position", "direction"]).and_then(v3) {
                    l.vecteur = p;
                }
                if let Some(c) = c {
                    l.couleur = c;
                }
                l.intensite = opt_nombre(&o, &["intensite"], l.intensite as f64) as f32;
                l.portee = opt_nombre(&o, &["portee"], l.portee as f64) as f32;
                Ok(())
            })?;
            Ok(Value::Null)
        }
        "lumiere_retirer" => {
            let id = super::nombre(args, 0, nom, line)? as i64 - 1;
            avec(|e| {
                if id >= 0 {
                    if let Some(l) = e.lumieres.get_mut(id as usize) {
                        *l = None;
                    }
                }
            });
            Ok(Value::Null)
        }
        "lumieres_vider" => {
            avec(|e| e.lumieres.clear());
            Ok(Value::Null)
        }
        "brouillard" => {
            let b = match args.first() {
                None | Some(Value::Null) => None,
                Some(v) => Some((couleur::couleur(v, nom, line)?, nombre_ou(args, 1, 10.0) as f32, nombre_ou(args, 2, 50.0) as f32)),
            };
            avec(|e| e.brouillard = b);
            Ok(Value::Null)
        }
        "ciel" => {
            let c = match args.first() {
                None | Some(Value::Null) => None,
                Some(v) => Some(couleur::couleur(v, nom, line)?),
            };
            avec(|e| e.ciel = c);
            Ok(Value::Null)
        }
        "scene3d_zone" => {
            let z = match args.first() {
                None | Some(Value::Null) => None,
                _ => {
                    let x = super::nombre(args, 0, nom, line)? as f32;
                    let y = super::nombre(args, 1, nom, line)? as f32;
                    let l = super::nombre(args, 2, nom, line)? as f32;
                    let h = super::nombre(args, 3, nom, line)? as f32;
                    Some(Rect::from_min_size(Pos2::new(x, y), Vec2::new(l.max(1.0), h.max(1.0))))
                }
            };
            avec(|e| e.zone = z);
            Ok(Value::Null)
        }
        "cube" => {
            let p = v3_arg(args, 0, nom, line)?;
            let t = nombre_ou(args, 1, 1.0) as f32;
            let (c, o) = couleur_et_options(args, 2, nom, line)?;
            objet(maillage::primitive("cube"), p, Mat4::echelle([t; 3]), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "pave" => {
            let p = v3_arg(args, 0, nom, line)?;
            let t = match args.get(1) {
                Some(v) => v3(v).ok_or_else(|| err("taille [largeur, hauteur, profondeur] attendue.".into()))?,
                None => [1.0; 3],
            };
            let (c, o) = couleur_et_options(args, 2, nom, line)?;
            objet(maillage::primitive("cube"), p, Mat4::echelle(t), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "sphere" => {
            let p = v3_arg(args, 0, nom, line)?;
            let r = nombre_ou(args, 1, 0.5) as f32;
            let (c, o) = couleur_et_options(args, 2, nom, line)?;
            objet(maillage::primitive("sphere"), p, Mat4::echelle([r * 2.0; 3]), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "cylindre" | "cone" => {
            let p = v3_arg(args, 0, nom, line)?;
            let r = nombre_ou(args, 1, 0.5) as f32;
            let h = nombre_ou(args, 2, 1.0) as f32;
            let (c, o) = couleur_et_options(args, 3, nom, line)?;
            objet(maillage::primitive(nom), p, Mat4::echelle([r * 2.0, h, r * 2.0]), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "plan" => {
            let p = v3_arg(args, 0, nom, line)?;
            let (l, pr) = match args.get(1) {
                None | Some(Value::Null) => (10.0, 10.0),
                Some(v) => match v.to_number() {
                    Some(k) => (k as f32, k as f32),
                    None => {
                        let q = super::pt(v, nom, line)?;
                        (q.x, q.y)
                    }
                },
            };
            let (c, o) = couleur_et_options(args, 2, nom, line)?;
            objet(maillage::primitive("plan"), p, Mat4::echelle([l, 1.0, pr]), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "tore" => {
            let p = v3_arg(args, 0, nom, line)?;
            let r = nombre_ou(args, 1, 0.5) as f32;
            let ep = nombre_ou(args, 2, 0.15) as f32;
            let (c, o) = couleur_et_options(args, 3, nom, line)?;
            // Le tore de base a un tube de 0,2 pour un rayon de 0,5 : un tube
            // d'une autre épaisseur demande un maillage à lui.
            let rapport = ep / r.max(1e-6) * 0.5;
            let m = if (rapport - 0.2).abs() < 1e-3 { maillage::primitive("tore") } else { maillage::tore_rapport(rapport) };
            objet(m, p, Mat4::echelle([r * 2.0; 3]), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "panneau3d" => {
            // panneau3d(image | couleur, position, taille, options {vertical})
            let quoi = args.first().cloned().unwrap_or(Value::Null);
            let p = v3_arg(args, 1, nom, line)?;
            let mut o = options(args, 3, nom, line)?;
            let (l, h) = match args.get(2) {
                None | Some(Value::Null) => {
                    // Par défaut, 1 de haut et les proportions de l'image.
                    match super::images::vue(&quoi, nom, line) {
                        Ok(v) => (v.taille.x / v.taille.y.max(1.0), 1.0),
                        Err(_) => (1.0, 1.0),
                    }
                }
                Some(v) => match v.to_number() {
                    Some(k) => match super::images::vue(&quoi, nom, line) {
                        Ok(vue) => (k as f32 * vue.taille.x / vue.taille.y.max(1.0), k as f32),
                        Err(_) => (k as f32, k as f32),
                    },
                    None => {
                        let q = super::pt(v, nom, line)?;
                        (q.x, q.y)
                    }
                },
            };
            let c = if super::images::vue(&quoi, nom, line).is_ok() {
                o.entry("texture".into()).or_insert(quoi);
                None
            } else {
                Some(couleur::couleur(&quoi, nom, line)?)
            };
            o.entry("sans_lumiere".into()).or_insert(Value::Bool(true));
            // Tourné vers la caméra (seulement autour de Y avec « vertical »).
            let cam = avec(|e| e.camera.position);
            let d = math::moins(cam, p);
            let lacet = d[0].atan2(d[2]).to_degrees();
            let tangage = if opt_bool(&o, &["vertical", "axe_y"], false) { 0.0 } else { -(d[1].atan2((d[0] * d[0] + d[2] * d[2]).sqrt())).to_degrees() };
            o.insert("rotation".into(), v3_val([tangage, lacet, 0.0]));
            objet(maillage::primitive("panneau"), p, Mat4::echelle([l, h, 1.0]), c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "ligne3d" => {
            let a = v3_arg(args, 0, nom, line)?;
            let b = v3_arg(args, 1, nom, line)?;
            ligne(a, b, couleur::couleur_ou(args, 2, Color32::WHITE, nom, line)?);
            Ok(Value::Null)
        }
        "grille3d" => {
            let taille = nombre_ou(args, 0, 10.0) as f32;
            let pas = nombre_ou(args, 1, 1.0).max(1e-3) as f32;
            let c = couleur::couleur_ou(args, 2, Color32::from_gray(110), nom, line)?;
            let n = (taille / pas).floor() as i32;
            let demi = n as f32 * pas;
            for i in -n..=n {
                let x = i as f32 * pas;
                ligne([x, 0.0, -demi], [x, 0.0, demi], c);
                ligne([-demi, 0.0, x], [demi, 0.0, x], c);
            }
            Ok(Value::Null)
        }
        "axes3d" => {
            let l = nombre_ou(args, 0, 1.0) as f32;
            ligne([0.0; 3], [l, 0.0, 0.0], Color32::from_rgb(230, 41, 55));
            ligne([0.0; 3], [0.0, l, 0.0], Color32::from_rgb(0, 200, 80));
            ligne([0.0; 3], [0.0, 0.0, l], Color32::from_rgb(40, 110, 255));
            Ok(Value::Null)
        }
        "maillage_charger" => {
            let chemin = super::texte_arg(args, 0, nom, line)?;
            Ok(ranger_maillage(maillage::charger_obj(&chemin).map_err(err)?))
        }
        "maillage_creer" => Ok(ranger_maillage(creer_maillage(args, nom, line)?)),
        "maillage_dessiner" => {
            let m = maillage_de(&args.first().cloned().unwrap_or(Value::Null), nom, line)?;
            let p = match args.get(1) {
                None | Some(Value::Null) => [0.0; 3],
                Some(v) => v3(v).ok_or_else(|| err("position [x, y, z] attendue.".into()))?,
            };
            let (c, o) = couleur_et_options(args, 2, nom, line)?;
            objet(m, p, Mat4::IDENTITE, c, &o, nom, line)?;
            Ok(Value::Null)
        }
        "monde3d_vers_ecran" => {
            let p = v3_arg(args, 0, nom, line)?;
            Ok(avec(|e| {
                let zone = e.zone(logique);
                let q = e.proj(zone).mul(&e.vue()).point4(p);
                if q[3] <= 1e-6 {
                    return Value::Null;
                }
                let (x, y) = (q[0] / q[3], q[1] / q[3]);
                liste(vec![
                    Value::Float((zone.min.x + (x + 1.0) / 2.0 * zone.width()) as f64),
                    Value::Float((zone.min.y + (1.0 - y) / 2.0 * zone.height()) as f64),
                ])
            }))
        }
        "ecran_vers_rayon3d" => {
            let p = Pos2::new(super::nombre(args, 0, nom, line)? as f32, super::nombre(args, 1, nom, line)? as f32);
            Ok(match avec(|e| rayon(e, p, logique)) {
                Some((o, d)) => dict(vec![("origine", v3_val(o)), ("direction", v3_val(d))]),
                None => Value::Null,
            })
        }
        "ecran_vers_sol" => {
            // Point du plan horizontal y = hauteur visé par le point d'écran (x, y).
            let p = Pos2::new(super::nombre(args, 0, nom, line)? as f32, super::nombre(args, 1, nom, line)? as f32);
            let h = nombre_ou(args, 2, 0.0) as f32;
            Ok(match avec(|e| rayon(e, p, logique)) {
                Some((o, d)) if d[1].abs() > 1e-6 => {
                    let t = (h - o[1]) / d[1];
                    if t < 0.0 { Value::Null } else { v3_val(math::plus(o, math::fois(d, t))) }
                }
                _ => Value::Null,
            })
        }
        _ => Err(err("fonction inconnue.".into())),
    }
}

/// Éclairage d'un point (le même que le nuanceur GPU), en linéaire.
pub fn eclairer(scene: &Scene, o: &Objet3d, monde: V3, normale: V3, base: [f32; 3]) -> [f32; 3] {
    let mut c = base;
    if !o.sans_lumiere {
        let n = math::normaliser(normale);
        let v = math::normaliser(math::moins(scene.camera, monde));
        let mut diffuse = scene.ambiante;
        let mut spec = [0.0f32; 3];
        for l in &scene.lumieres {
            let (dir, att) = if l.position[3] > 0.5 {
                let d = math::moins([l.position[0], l.position[1], l.position[2]], monde);
                let dist = math::longueur(d);
                let x = (1.0 - dist / l.couleur[3].max(1e-4)).clamp(0.0, 1.0);
                (math::fois(d, 1.0 / dist.max(1e-4)), x * x)
            } else {
                ([l.position[0], l.position[1], l.position[2]], 1.0)
            };
            // Hors de portée : la lumière n'ajoute rien (exactement zéro).
            if att <= 0.0 {
                continue;
            }
            let nl = math::scalaire(n, dir).max(0.0);
            for k in 0..3 {
                diffuse[k] += l.couleur[k] * nl * att;
            }
            if nl > 0.0 && o.brillance > 0.0 {
                let h = math::normaliser(math::plus(dir, v));
                let s = math::scalaire(n, h).max(0.0).powf(8.0 + 120.0 * o.brillance) * o.brillance * att;
                for k in 0..3 {
                    spec[k] += l.couleur[k] * s;
                }
            }
        }
        for k in 0..3 {
            c[k] = c[k] * diffuse[k] + spec[k];
        }
    }
    if let Some((bc, debut, fin)) = scene.brouillard {
        let d = math::longueur(math::moins(scene.camera, monde));
        let f = ((d - debut) / (fin - debut).max(1e-4)).clamp(0.0, 1.0);
        for k in 0..3 {
            c[k] += (bc[k] - c[k]) * f;
        }
    }
    c
}
