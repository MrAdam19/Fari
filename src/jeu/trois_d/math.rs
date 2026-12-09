//! Vecteurs et matrices 4×4 de la 3D (repère main droite, Y vers le haut,
//! matrices par colonnes comme WGSL, profondeur 0–1 comme wgpu).

pub type V3 = [f32; 3];

pub fn plus(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn moins(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn fois(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn scalaire(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vectoriel(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn longueur(a: V3) -> f32 {
    scalaire(a, a).sqrt()
}
pub fn normaliser(a: V3) -> V3 {
    let l = longueur(a);
    if l > 1e-12 { fois(a, 1.0 / l) } else { [0.0, 0.0, 0.0] }
}
pub fn melanger(a: V3, b: V3, t: f32) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Matrice 4×4 rangée par colonnes : `m[colonne * 4 + ligne]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub const IDENTITE: Mat4 = Mat4([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);

    pub fn get(&self, ligne: usize, col: usize) -> f32 {
        self.0[col * 4 + ligne]
    }

    pub fn mul(&self, o: &Mat4) -> Mat4 {
        let mut r = [0.0f32; 16];
        for c in 0..4 {
            for l in 0..4 {
                r[c * 4 + l] = (0..4).map(|k| self.get(l, k) * o.get(k, c)).sum();
            }
        }
        Mat4(r)
    }

    pub fn translation(t: V3) -> Mat4 {
        let mut m = Mat4::IDENTITE;
        m.0[12] = t[0];
        m.0[13] = t[1];
        m.0[14] = t[2];
        m
    }

    pub fn echelle(s: V3) -> Mat4 {
        let mut m = Mat4::IDENTITE;
        m.0[0] = s[0];
        m.0[5] = s[1];
        m.0[10] = s[2];
        m
    }

    pub fn rotation_x(a: f32) -> Mat4 {
        let (s, c) = a.sin_cos();
        Mat4([1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0])
    }
    pub fn rotation_y(a: f32) -> Mat4 {
        let (s, c) = a.sin_cos();
        Mat4([c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0])
    }
    pub fn rotation_z(a: f32) -> Mat4 {
        let (s, c) = a.sin_cos();
        Mat4([c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0])
    }

    /// Rotation en degrés : lacet (Y), puis tangage (X), puis roulis (Z).
    pub fn rotation_degres(r: V3) -> Mat4 {
        let k = std::f32::consts::PI / 180.0;
        Mat4::rotation_y(r[1] * k).mul(&Mat4::rotation_x(r[0] * k)).mul(&Mat4::rotation_z(r[2] * k))
    }

    /// Perspective (champ vertical en radians), profondeur 0 (proche) – 1 (loin).
    pub fn perspective(champ: f32, aspect: f32, proche: f32, loin: f32) -> Mat4 {
        let f = 1.0 / (champ / 2.0).tan();
        let mut m = [0.0f32; 16];
        m[0] = f / aspect;
        m[5] = f;
        m[10] = loin / (proche - loin);
        m[11] = -1.0;
        m[14] = proche * loin / (proche - loin);
        Mat4(m)
    }

    pub fn orthographique(demi_largeur: f32, demi_hauteur: f32, proche: f32, loin: f32) -> Mat4 {
        let mut m = Mat4::IDENTITE.0;
        m[0] = 1.0 / demi_largeur;
        m[5] = 1.0 / demi_hauteur;
        m[10] = 1.0 / (proche - loin);
        m[14] = proche / (proche - loin);
        Mat4(m)
    }

    /// Caméra en `oeil` regardant `cible`.
    pub fn regarder(oeil: V3, cible: V3, haut: V3) -> Mat4 {
        let f = normaliser(moins(cible, oeil));
        let mut s = normaliser(vectoriel(f, haut));
        if longueur(s) < 1e-6 {
            // Regard parallèle au « haut » : n'importe quel côté convient.
            s = normaliser(vectoriel(f, [0.0, 0.0, 1.0]));
        }
        let u = vectoriel(s, f);
        Mat4([
            s[0], u[0], -f[0], 0.0,
            s[1], u[1], -f[1], 0.0,
            s[2], u[2], -f[2], 0.0,
            -scalaire(s, oeil), -scalaire(u, oeil), scalaire(f, oeil), 1.0,
        ])
    }

    pub fn point4(&self, p: V3) -> [f32; 4] {
        let m = &self.0;
        [
            m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
            m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
            m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
            m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15],
        ]
    }

    pub fn point(&self, p: V3) -> V3 {
        let q = self.point4(p);
        let w = if q[3].abs() > 1e-12 { q[3] } else { 1.0 };
        [q[0] / w, q[1] / w, q[2] / w]
    }

    pub fn vecteur(&self, v: V3) -> V3 {
        let m = &self.0;
        [m[0] * v[0] + m[4] * v[1] + m[8] * v[2], m[1] * v[0] + m[5] * v[1] + m[9] * v[2], m[2] * v[0] + m[6] * v[1] + m[10] * v[2]]
    }

    pub fn transposee(&self) -> Mat4 {
        let mut r = [0.0f32; 16];
        for c in 0..4 {
            for l in 0..4 {
                r[l * 4 + c] = self.0[c * 4 + l];
            }
        }
        Mat4(r)
    }

    pub fn inverse(&self) -> Option<Mat4> {
        let m = &self.0;
        let mut inv = [0.0f32; 16];
        inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15] + m[9] * m[7] * m[14] + m[13] * m[6] * m[11] - m[13] * m[7] * m[10];
        inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15] - m[8] * m[7] * m[14] - m[12] * m[6] * m[11] + m[12] * m[7] * m[10];
        inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15] + m[8] * m[7] * m[13] + m[12] * m[5] * m[11] - m[12] * m[7] * m[9];
        inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14] - m[8] * m[6] * m[13] - m[12] * m[5] * m[10] + m[12] * m[6] * m[9];
        inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15] - m[9] * m[3] * m[14] - m[13] * m[2] * m[11] + m[13] * m[3] * m[10];
        inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15] + m[8] * m[3] * m[14] + m[12] * m[2] * m[11] - m[12] * m[3] * m[10];
        inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15] - m[8] * m[3] * m[13] - m[12] * m[1] * m[11] + m[12] * m[3] * m[9];
        inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14] + m[8] * m[2] * m[13] + m[12] * m[1] * m[10] - m[12] * m[2] * m[9];
        inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15] + m[5] * m[3] * m[14] + m[13] * m[2] * m[7] - m[13] * m[3] * m[6];
        inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15] - m[4] * m[3] * m[14] - m[12] * m[2] * m[7] + m[12] * m[3] * m[6];
        inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15] + m[4] * m[3] * m[13] + m[12] * m[1] * m[7] - m[12] * m[3] * m[5];
        inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14] - m[4] * m[2] * m[13] - m[12] * m[1] * m[6] + m[12] * m[2] * m[5];
        inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11] - m[5] * m[3] * m[10] - m[9] * m[2] * m[7] + m[9] * m[3] * m[6];
        inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11] + m[4] * m[3] * m[10] + m[8] * m[2] * m[7] - m[8] * m[3] * m[6];
        inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11] - m[4] * m[3] * m[9] - m[8] * m[1] * m[7] + m[8] * m[3] * m[5];
        inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10] + m[4] * m[2] * m[9] + m[8] * m[1] * m[6] - m[8] * m[2] * m[5];
        let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
        if det.abs() < 1e-20 {
            return None;
        }
        for x in &mut inv {
            *x /= det;
        }
        Some(Mat4(inv))
    }

    /// Matrice des normales : transposée de l'inverse (échelles non uniformes).
    pub fn normales(&self) -> Mat4 {
        self.inverse().map(|i| i.transposee()).unwrap_or(Mat4::IDENTITE)
    }
}

/// sRGB (0–255) → linéaire (0–1).
pub fn lineaire(c: u8) -> f32 {
    let x = c as f32 / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

/// Linéaire (0–1) → sRGB (0–255).
pub fn srgb(x: f32) -> u8 {
    let x = x.clamp(0.0, 1.0);
    let y = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (y * 255.0 + 0.5) as u8
}

/// Comme [`srgb`], sans puissance : la valeur se lit dans la table des
/// seuils où elle change (trouvés une fois pour toutes, par dichotomie sur
/// [`srgb`] lui-même : même résultat, bien plus vite).
pub fn srgb_rapide(x: f32) -> u8 {
    struct Tables {
        /// `seuils[v]` : plus petit x tel que `srgb(x) >= v`.
        seuils: [f32; 256],
        /// Valeur de départ pour x ∈ [i/1024, (i+1)/1024).
        depart: [u8; 1025],
    }
    static TABLES: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    let t = TABLES.get_or_init(|| {
        let mut seuils = [0.0f32; 256];
        for (v, seuil) in seuils.iter_mut().enumerate().skip(1) {
            // Dichotomie sur les flottants positifs (leur ordre est celui de leurs bits).
            let (mut bas, mut haut) = (0u32, 1.0f32.to_bits());
            while bas < haut {
                let milieu = bas + (haut - bas) / 2;
                if srgb(f32::from_bits(milieu)) as usize >= v { haut = milieu } else { bas = milieu + 1 }
            }
            *seuil = f32::from_bits(bas);
        }
        let depart = std::array::from_fn(|i| srgb(i as f32 / 1024.0));
        Tables { seuils, depart }
    });
    let x = x.clamp(0.0, 1.0);
    if x.is_nan() {
        return srgb(x);
    }
    let mut v = t.depart[(x * 1024.0) as usize] as usize;
    while v < 255 && x >= t.seuils[v + 1] {
        v += 1;
    }
    while v > 0 && x < t.seuils[v] {
        v -= 1;
    }
    v as u8
}

pub fn couleur_lineaire(c: egui::Color32) -> [f32; 4] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [lineaire(r), lineaire(g), lineaire(b), a as f32 / 255.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(a: V3, b: V3) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
    }

    #[test]
    fn inverse_et_produit() {
        let m = Mat4::translation([1.0, 2.0, 3.0]).mul(&Mat4::rotation_degres([30.0, 45.0, 10.0])).mul(&Mat4::echelle([2.0, 3.0, 0.5]));
        let i = m.inverse().unwrap();
        let p = [0.3, -1.2, 4.0];
        assert!(proche(i.point(m.point(p)), p));
        assert!(proche(m.mul(&i).point(p), p));
    }

    #[test]
    fn camera_et_projection() {
        let vue = Mat4::regarder([0.0, 0.0, 5.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(proche(vue.point([0.0, 0.0, 0.0]), [0.0, 0.0, -5.0]));
        let proj = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 1.0, 100.0);
        let pv = proj.mul(&vue);
        let c = pv.point([0.0, 0.0, 4.0]);
        assert!(c[2].abs() < 1e-5, "plan proche → profondeur 0 : {c:?}");
        let c = pv.point([0.0, 0.0, -95.0]);
        assert!((c[2] - 1.0).abs() < 1e-4, "plan lointain → 1 : {c:?}");
        // À 45° de demi-champ, un point à x = distance tombe au bord droit.
        let c = pv.point([5.0, 0.0, 0.0]);
        assert!((c[0] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn srgb_rapide_identique() {
        for i in 0..=(1 << 20) {
            let x = i as f32 / (1 << 20) as f32;
            assert_eq!(srgb_rapide(x), srgb(x), "x = {x}");
        }
        for x in [-1.0, 0.0031308, 2.0, f32::MIN_POSITIVE, 1.0 - f32::EPSILON] {
            assert_eq!(srgb_rapide(x), srgb(x), "x = {x}");
        }
    }

    #[test]
    fn srgb_aller_retour() {
        for c in [0u8, 1, 10, 100, 128, 200, 255] {
            assert_eq!(srgb(lineaire(c)), c);
        }
    }
}
