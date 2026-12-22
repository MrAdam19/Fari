//! Maillages : primitives (cube, sphère, cylindre, cône, plan, tore),
//! fichiers OBJ (avec couleurs des matériaux MTL), maillages construits par le script.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use super::math::{self, V3};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sommet {
    pub pos: [f32; 3],
    pub normale: [f32; 3],
    pub uv: [f32; 2],
    /// Couleur linéaire (multipliée par celle de l'objet).
    pub couleur: [f32; 4],
}

#[derive(Debug)]
pub struct Maillage {
    /// Unique (sert de clé au cache GPU).
    pub id: u64,
    pub sommets: Vec<Sommet>,
    pub indices: Vec<u32>,
    /// Boîte englobante (min, max).
    pub boite: (V3, V3),
}

static PROCHAIN: AtomicU64 = AtomicU64::new(1);

impl Maillage {
    pub fn new(sommets: Vec<Sommet>, indices: Vec<u32>) -> Maillage {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for s in &sommets {
            for k in 0..3 {
                min[k] = min[k].min(s.pos[k]);
                max[k] = max[k].max(s.pos[k]);
            }
        }
        if sommets.is_empty() {
            min = [0.0; 3];
            max = [0.0; 3];
        }
        Maillage { id: PROCHAIN.fetch_add(1, Ordering::Relaxed), sommets, indices, boite: (min, max) }
    }

    pub fn octets_sommets(&self) -> &[u8] {
        // Sommet : 12 f32 sans remplissage (repr(C)).
        unsafe { std::slice::from_raw_parts(self.sommets.as_ptr().cast(), std::mem::size_of_val(self.sommets.as_slice())) }
    }

    pub fn octets_indices(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.indices.as_ptr().cast(), std::mem::size_of_val(self.indices.as_slice())) }
    }
}

fn s(pos: V3, normale: V3, uv: [f32; 2]) -> Sommet {
    Sommet { pos, normale, uv, couleur: [1.0; 4] }
}

/// Cube d'arête 1 centré sur l'origine (une texture entière par face).
pub fn cube() -> Maillage {
    let faces: [(V3, V3, V3); 6] = [
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ];
    let mut v = Vec::new();
    let mut i = Vec::new();
    for (n, d, h) in faces {
        let base = v.len() as u32;
        for (a, b, uv) in [(-0.5, -0.5, [0.0, 1.0]), (0.5, -0.5, [1.0, 1.0]), (0.5, 0.5, [1.0, 0.0]), (-0.5, 0.5, [0.0, 0.0])] {
            let p = math::plus(math::plus(math::fois(n, 0.5), math::fois(d, a)), math::fois(h, b));
            v.push(s(p, n, uv));
        }
        i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Maillage::new(v, i)
}

/// Sphère de rayon 0,5.
pub fn sphere(segments: u32, anneaux: u32) -> Maillage {
    let mut v = Vec::new();
    let mut i = Vec::new();
    for a in 0..=anneaux {
        let phi = std::f32::consts::PI * a as f32 / anneaux as f32;
        for g in 0..=segments {
            let theta = 2.0 * std::f32::consts::PI * g as f32 / segments as f32;
            let n = [phi.sin() * theta.cos(), phi.cos(), -phi.sin() * theta.sin()];
            v.push(s(math::fois(n, 0.5), n, [g as f32 / segments as f32, a as f32 / anneaux as f32]));
        }
    }
    let ligne = segments + 1;
    for a in 0..anneaux {
        for g in 0..segments {
            let p = a * ligne + g;
            let q = p + ligne;
            if a > 0 {
                i.extend_from_slice(&[p, q, p + 1]);
            }
            if a + 1 < anneaux {
                i.extend_from_slice(&[p + 1, q, q + 1]);
            }
        }
    }
    Maillage::new(v, i)
}

/// Cylindre (rayon_haut = 0 : cône) de hauteur 1 centré sur l'origine, avec ses disques.
pub fn cylindre(segments: u32, rayon_haut: f32) -> Maillage {
    let r0 = 0.5;
    let r1 = rayon_haut;
    let mut v = Vec::new();
    let mut i = Vec::new();
    // Pente de la normale du flanc (cône).
    let pente = (r0 - r1) / 1.0;
    for g in 0..=segments {
        let t = 2.0 * std::f32::consts::PI * g as f32 / segments as f32;
        let (c, sn) = (t.cos(), -t.sin());
        let n = math::normaliser([c, pente, sn]);
        let u = g as f32 / segments as f32;
        v.push(s([c * r0, -0.5, sn * r0], n, [u, 1.0]));
        v.push(s([c * r1, 0.5, sn * r1], n, [u, 0.0]));
    }
    for g in 0..segments {
        let b = 2 * g;
        i.extend_from_slice(&[b, b + 2, b + 1, b + 1, b + 2, b + 3]);
    }
    for (y, r, n) in [(-0.5f32, r0, -1.0f32), (0.5, r1, 1.0)] {
        if r <= 0.0 {
            continue;
        }
        let centre = v.len() as u32;
        v.push(s([0.0, y, 0.0], [0.0, n, 0.0], [0.5, 0.5]));
        for g in 0..=segments {
            let t = 2.0 * std::f32::consts::PI * g as f32 / segments as f32;
            let (c, sn) = (t.cos(), -t.sin());
            v.push(s([c * r, y, sn * r], [0.0, n, 0.0], [0.5 + c * 0.5, 0.5 - sn * 0.5]));
        }
        for g in 0..segments {
            let (a, b) = (centre + 1 + g, centre + 2 + g);
            if n > 0.0 { i.extend_from_slice(&[centre, a, b]) } else { i.extend_from_slice(&[centre, b, a]) }
        }
    }
    Maillage::new(v, i)
}

/// Carré 1×1 horizontal (normale vers le haut), centré sur l'origine.
pub fn plan() -> Maillage {
    let n = [0.0, 1.0, 0.0];
    Maillage::new(
        vec![s([-0.5, 0.0, 0.5], n, [0.0, 1.0]), s([0.5, 0.0, 0.5], n, [1.0, 1.0]), s([0.5, 0.0, -0.5], n, [1.0, 0.0]), s([-0.5, 0.0, -0.5], n, [0.0, 0.0])],
        vec![0, 1, 2, 0, 2, 3],
    )
}

/// Carré 1×1 vertical face à +Z (panneaux tournés vers la caméra).
pub fn panneau() -> Maillage {
    let n = [0.0, 0.0, 1.0];
    Maillage::new(
        vec![s([-0.5, -0.5, 0.0], n, [0.0, 1.0]), s([0.5, -0.5, 0.0], n, [1.0, 1.0]), s([0.5, 0.5, 0.0], n, [1.0, 0.0]), s([-0.5, 0.5, 0.0], n, [0.0, 0.0])],
        vec![0, 1, 2, 0, 2, 3],
    )
}

/// Tore couché (axe Y) : `epaisseur` = rayon du tube, rapporté au rayon 0,5.
pub fn tore(epaisseur: f32, segments: u32, cotes: u32) -> Maillage {
    let grand = 0.5;
    let mut v = Vec::new();
    let mut i = Vec::new();
    for a in 0..=segments {
        let u = 2.0 * std::f32::consts::PI * a as f32 / segments as f32;
        let centre = [u.cos() * grand, 0.0, -u.sin() * grand];
        for b in 0..=cotes {
            let w = 2.0 * std::f32::consts::PI * b as f32 / cotes as f32;
            let n = [u.cos() * w.cos(), w.sin(), -u.sin() * w.cos()];
            v.push(s(math::plus(centre, math::fois(n, epaisseur)), n, [a as f32 / segments as f32, b as f32 / cotes as f32]));
        }
    }
    let ligne = cotes + 1;
    for a in 0..segments {
        for b in 0..cotes {
            let p = a * ligne + b;
            let q = p + ligne;
            i.extend_from_slice(&[p, q, p + 1, p + 1, q, q + 1]);
        }
    }
    Maillage::new(v, i)
}

/// Primitives partagées (une seule copie par processus).
pub fn primitive(nom: &str) -> Arc<Maillage> {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<&'static str, Arc<Maillage>>> = Default::default();
    }
    let (cle, fabrique): (&'static str, fn() -> Maillage) = match nom {
        "cube" => ("cube", cube),
        "sphere" => ("sphere", || sphere(32, 16)),
        "cylindre" => ("cylindre", || cylindre(32, 0.5)),
        "cone" => ("cone", || cylindre(32, 0.0)),
        "plan" => ("plan", plan),
        "panneau" => ("panneau", panneau),
        _ => ("tore", || tore(0.2, 32, 16)),
    };
    CACHE.with(|c| c.borrow_mut().entry(cle).or_insert_with(|| Arc::new(fabrique())).clone())
}

/// Tore de rapport tube/rayon donné, gardé en cache (au millième près) : un
/// tore dessiné à chaque image ne refabrique ni ne renvoie son maillage.
pub fn tore_rapport(rapport: f32) -> Arc<Maillage> {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<u32, Arc<Maillage>>> = Default::default();
    }
    let cle = (rapport.clamp(0.001, 1.0) * 1000.0).round() as u32;
    CACHE.with(|c| c.borrow_mut().entry(cle).or_insert_with(|| Arc::new(tore(cle as f32 / 1000.0, 32, 16))).clone())
}

/// Normales lisses calculées (moyenne des faces) quand le fichier n'en donne pas.
pub fn calculer_normales(sommets: &mut [Sommet], indices: &[u32]) {
    for s in sommets.iter_mut() {
        s.normale = [0.0; 3];
    }
    for t in indices.as_chunks::<3>().0 {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let n = math::vectoriel(math::moins(sommets[b].pos, sommets[a].pos), math::moins(sommets[c].pos, sommets[a].pos));
        for k in [a, b, c] {
            sommets[k].normale = math::plus(sommets[k].normale, n);
        }
    }
    for s in sommets.iter_mut() {
        s.normale = math::normaliser(s.normale);
    }
}

/// Lit un fichier Wavefront OBJ (v, vt, vn, f, usemtl, mtllib → couleur Kd).
pub fn charger_obj(chemin: &str) -> Result<Maillage, String> {
    // Programme autonome : le modèle et ses matériaux (.mtl, à côté) sont
    // lus dans la copie extraite.
    let reel = crate::paquet::chemin(chemin);
    let texte = std::fs::read_to_string(reel.as_ref()).map_err(|e| format!("impossible de lire « {chemin} » : {e}"))?;
    let dossier = std::path::Path::new(reel.as_ref()).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut pos: Vec<V3> = Vec::new();
    let mut couleurs_sommets: Vec<Option<[f32; 3]>> = Vec::new();
    let mut uv: Vec<[f32; 2]> = Vec::new();
    let mut nor: Vec<V3> = Vec::new();
    let mut materiaux: HashMap<String, [f32; 4]> = HashMap::new();
    let mut couleur = [1.0f32; 4];
    let mut sommets: Vec<Sommet> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut deja: HashMap<(i64, i64, i64, u32), u32> = HashMap::new();
    let mut mat_courant = 0u32;
    let mut sans_normales = false;
    let nombre = |x: Option<&str>, ligne: usize| -> Result<f32, String> {
        x.and_then(|t| t.parse::<f32>().ok()).ok_or_else(|| format!("« {chemin} », ligne {ligne} : nombre attendu"))
    };
    for (n, ligne) in texte.lines().enumerate() {
        let n = n + 1;
        let ligne = ligne.split('#').next().unwrap_or("").trim();
        let mut mots = ligne.split_whitespace();
        match mots.next() {
            Some("v") => {
                let p = [nombre(mots.next(), n)?, nombre(mots.next(), n)?, nombre(mots.next(), n)?];
                pos.push(p);
                // Extension courante : « v x y z r g b ».
                let reste: Vec<f32> = mots.filter_map(|t| t.parse().ok()).collect();
                couleurs_sommets.push(if reste.len() >= 3 { Some([reste[0], reste[1], reste[2]]) } else { None });
            }
            Some("vt") => uv.push([nombre(mots.next(), n)?, 1.0 - mots.next().and_then(|t| t.parse::<f32>().ok()).unwrap_or(0.0)]),
            Some("vn") => nor.push([nombre(mots.next(), n)?, nombre(mots.next(), n)?, nombre(mots.next(), n)?]),
            Some("mtllib") => {
                let nom = mots.collect::<Vec<_>>().join(" ");
                if let Ok(mtl) = std::fs::read_to_string(dossier.join(&nom)) {
                    let mut courant = String::new();
                    for l in mtl.lines() {
                        let mut m = l.split_whitespace();
                        match m.next() {
                            Some("newmtl") => courant = m.collect::<Vec<_>>().join(" "),
                            Some("Kd") => {
                                let c: Vec<f32> = m.filter_map(|t| t.parse().ok()).collect();
                                if c.len() >= 3 {
                                    let e = materiaux.entry(courant.clone()).or_insert([1.0; 4]);
                                    e[..3].copy_from_slice(&c[..3]);
                                }
                            }
                            Some("d") => {
                                if let Some(a) = m.next().and_then(|t| t.parse::<f32>().ok()) {
                                    materiaux.entry(courant.clone()).or_insert([1.0; 4])[3] = a;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Some("usemtl") => {
                let nom = mots.collect::<Vec<_>>().join(" ");
                couleur = materiaux.get(&nom).copied().unwrap_or([1.0; 4]);
                mat_courant += 1;
            }
            Some("f") => {
                let mut coin: Vec<u32> = Vec::new();
                for m in mots {
                    let mut p = m.split('/');
                    let resoudre = |t: Option<&str>, total: usize| -> Option<i64> {
                        let x: i64 = t.filter(|s| !s.is_empty())?.parse().ok()?;
                        Some(if x < 0 { total as i64 + x } else { x - 1 })
                    };
                    let ip = resoudre(p.next(), pos.len()).ok_or_else(|| format!("« {chemin} », ligne {n} : face illisible « {m} »"))?;
                    let it = resoudre(p.next(), uv.len()).unwrap_or(-1);
                    let inorm = resoudre(p.next(), nor.len()).unwrap_or(-1);
                    if ip < 0 || ip as usize >= pos.len() {
                        return Err(format!("« {chemin} », ligne {n} : sommet {m} inexistant"));
                    }
                    if inorm < 0 {
                        sans_normales = true;
                    }
                    let cle = (ip, it, inorm, mat_courant);
                    let k = *deja.entry(cle).or_insert_with(|| {
                        let c = couleurs_sommets[ip as usize].map(|c| [c[0] * couleur[0], c[1] * couleur[1], c[2] * couleur[2], couleur[3]]).unwrap_or(couleur);
                        // Couleurs du fichier données en sRGB 0–1 : en linéaire pour l'éclairage.
                        let lin = |x: f32| math::lineaire((x.clamp(0.0, 1.0) * 255.0).round() as u8);
                        sommets.push(Sommet {
                            pos: pos[ip as usize],
                            normale: if inorm >= 0 { nor.get(inorm as usize).copied().unwrap_or([0.0, 1.0, 0.0]) } else { [0.0; 3] },
                            uv: if it >= 0 { uv.get(it as usize).copied().unwrap_or([0.0; 2]) } else { [0.0; 2] },
                            couleur: [lin(c[0]), lin(c[1]), lin(c[2]), c[3]],
                        });
                        (sommets.len() - 1) as u32
                    });
                    coin.push(k);
                }
                // Polygone en éventail.
                for j in 1..coin.len().saturating_sub(1) {
                    indices.extend_from_slice(&[coin[0], coin[j], coin[j + 1]]);
                }
            }
            _ => {}
        }
    }
    if indices.is_empty() {
        return Err(format!("« {chemin} » : aucune face (f) trouvée"));
    }
    if sans_normales {
        // Pas de normales dans le fichier : faces à plat (le cas des modèles
        // « low poly »), chaque triangle avec ses propres sommets.
        let mut plats = Vec::with_capacity(indices.len());
        for t in indices.as_chunks::<3>().0 {
            let (a, b, c) = (sommets[t[0] as usize], sommets[t[1] as usize], sommets[t[2] as usize]);
            let n = math::normaliser(math::vectoriel(math::moins(b.pos, a.pos), math::moins(c.pos, a.pos)));
            for mut v in [a, b, c] {
                v.normale = n;
                plats.push(v);
            }
        }
        let n = plats.len() as u32;
        return Ok(Maillage::new(plats, (0..n).collect()));
    }
    Ok(Maillage::new(sommets, indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_bien_formees() {
        for m in [cube(), sphere(16, 8), cylindre(12, 0.5), cylindre(12, 0.0), plan(), tore(0.2, 12, 8), panneau()] {
            assert!(!m.indices.is_empty());
            assert_eq!(m.indices.len() % 3, 0);
            assert!(m.indices.iter().all(|i| (*i as usize) < m.sommets.len()));
            assert!(m.sommets.iter().all(|s| (math::longueur(s.normale) - 1.0).abs() < 1e-3));
        }
        let c = cube();
        assert_eq!(c.boite, ([-0.5; 3], [0.5; 3]));
        // Faces du cube tournées vers l'extérieur (ordre anti-horaire vu de dehors).
        for t in c.indices.as_chunks::<3>().0 {
            let (a, b, d) = (c.sommets[t[0] as usize], c.sommets[t[1] as usize], c.sommets[t[2] as usize]);
            let n = math::vectoriel(math::moins(b.pos, a.pos), math::moins(d.pos, a.pos));
            assert!(math::scalaire(n, a.normale) > 0.0);
        }
    }

    #[test]
    fn obj_simple() {
        let dir = std::env::temp_dir().join(format!("fari_obj_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.mtl"), "newmtl rouge\nKd 1 0 0\n").unwrap();
        std::fs::write(dir.join("t.obj"), "mtllib m.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nusemtl rouge\nf 1 2 3 4\n").unwrap();
        let m = charger_obj(dir.join("t.obj").to_str().unwrap()).unwrap();
        assert_eq!(m.indices.len(), 6);
        assert_eq!(m.sommets[0].couleur, [1.0, 0.0, 0.0, 1.0]);
        assert!((m.sommets[0].normale[2] - 1.0).abs() < 1e-5);
        std::fs::remove_dir_all(dir).ok();
    }
}
