//! Simulation de corps ponctuels (2D ou 3D) : pesanteur, gravitation
//! mutuelle, forces électriques (Coulomb) et de Lorentz, frottements
//! fluides, ressorts, liens rigides (pendules), forces écrites en Fari ;
//! chocs avec le sol, les parois d'une boîte et entre corps.
//!
//! Intégration : Runge-Kutta adaptatif de Dormand-Prince (ordre 5, erreur
//! estimée à l'ordre 4), pas réglé pour une erreur relative de 10⁻⁹ ; les
//! liens rigides sont rétablis après chaque pas (positions et vitesses).
//! Tout est en unités SI.

pub type Vec3 = [f64; 3];

pub const G: f64 = 6.674_30e-11;
/// 1/(4πε₀), CODATA 2022.
pub const K_COULOMB: f64 = 8.987_551_786_2e9;

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: Vec3, k: f64) -> Vec3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norme(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// Forces écrites en Fari : (simulation, positions, vitesses, temps) →
/// force sur chaque corps.
pub type ForcesPerso<'a> = dyn FnMut(&Simulation, &[Vec3], &[Vec3], f64) -> Result<Vec<Vec3>, String> + 'a;

#[derive(Clone, Debug)]
pub struct Corps {
    pub nom: String,
    pub masse: f64,
    pub charge: f64,
    pub rayon: f64,
    pub pos: Vec3,
    pub vit: Vec3,
    pub fixe: bool,
    pub couleur: String,
    /// Frottement fluide : (coefficient linéaire N·s/m, quadratique N·s²/m²).
    pub frottement: (f64, f64),
    /// Points enregistrés : (t, position, vitesse).
    pub trace: Vec<(f64, Vec3, Vec3)>,
}

#[derive(Clone, Copy, Debug)]
pub enum Point {
    Corps(usize),
    Fixe(Vec3),
}

#[derive(Clone, Debug)]
pub struct Ressort {
    pub a: Point,
    pub b: Point,
    pub raideur: f64,
    pub longueur: f64,
    pub amortissement: f64,
}

#[derive(Clone, Debug)]
pub struct Lien {
    pub a: Point,
    pub b: Point,
    pub longueur: f64,
}

#[derive(Clone, Debug)]
pub struct Paroi {
    pub min: Vec3,
    pub max: Vec3,
    pub rebond: f64,
}

#[derive(Debug)]
pub struct Simulation {
    pub dim: usize,
    pub t: f64,
    pub corps: Vec<Corps>,
    pub gravite: Vec3,
    pub gravitation: bool,
    pub electrique: bool,
    pub champ_e: Vec3,
    pub champ_b: Vec3,
    pub ressorts: Vec<Ressort>,
    pub liens: Vec<Lien>,
    /// Sol horizontal : (hauteur, coefficient de restitution).
    pub sol: Option<(f64, f64)>,
    pub boite: Option<Paroi>,
    pub collisions: bool,
    pub rebond: f64,
    /// Forces écrites en Fari (fonctions), appelées par l'interface.
    pub forces: Vec<crate::value::Value>,
    pub pas_max: Option<f64>,
    pub tolerance: f64,
}

impl Simulation {
    pub fn new(dim: usize) -> Simulation {
        Simulation {
            dim, t: 0.0, corps: Vec::new(), gravite: [0.0; 3], gravitation: false, electrique: false, champ_e: [0.0; 3],
            champ_b: [0.0; 3], ressorts: Vec::new(), liens: Vec::new(), sol: None, boite: None, collisions: true,
            rebond: 1.0, forces: Vec::new(), pas_max: None, tolerance: 1e-9,
        }
    }

    fn point(&self, p: Point, pos: &[Vec3]) -> Vec3 {
        match p {
            Point::Corps(i) => pos[i],
            Point::Fixe(x) => x,
        }
    }

    fn vitesse_point(&self, p: Point, vit: &[Vec3]) -> Vec3 {
        match p {
            Point::Corps(i) => vit[i],
            Point::Fixe(_) => [0.0; 3],
        }
    }

    /// Forces sur chaque corps (sans les forces écrites en Fari).
    pub fn forces(&self, pos: &[Vec3], vit: &[Vec3]) -> Vec<Vec3> {
        let n = self.corps.len();
        let mut f = vec![[0.0; 3]; n];
        for (i, c) in self.corps.iter().enumerate() {
            f[i] = add(f[i], mul(self.gravite, c.masse));
            if c.charge != 0.0 {
                f[i] = add(f[i], mul(add(self.champ_e, cross(vit[i], self.champ_b)), c.charge));
            }
            let (kl, kq) = c.frottement;
            if kl != 0.0 || kq != 0.0 {
                let v = norme(vit[i]);
                f[i] = sub(f[i], mul(vit[i], kl + kq * v));
            }
        }
        if self.gravitation || self.electrique {
            for i in 0..n {
                for j in i + 1..n {
                    let d = sub(pos[j], pos[i]);
                    let r = norme(d).max(1e-12);
                    let mut k = 0.0;
                    if self.gravitation {
                        k += G * self.corps[i].masse * self.corps[j].masse;
                    }
                    if self.electrique {
                        k -= K_COULOMB * self.corps[i].charge * self.corps[j].charge;
                    }
                    let fij = mul(d, k / (r * r * r));
                    f[i] = add(f[i], fij);
                    f[j] = sub(f[j], fij);
                }
            }
        }
        for r in &self.ressorts {
            let (pa, pb) = (self.point(r.a, pos), self.point(r.b, pos));
            let d = sub(pb, pa);
            let l = norme(d);
            if l == 0.0 {
                continue;
            }
            let u = mul(d, 1.0 / l);
            let vrel = sub(self.vitesse_point(r.b, vit), self.vitesse_point(r.a, vit));
            let t = r.raideur * (l - r.longueur) + r.amortissement * dot(vrel, u);
            let fa = mul(u, t);
            if let Point::Corps(i) = r.a {
                f[i] = add(f[i], fa);
            }
            if let Point::Corps(j) = r.b {
                f[j] = sub(f[j], fa);
            }
        }
        f
    }

    /// Dérivée de l'état (positions puis vitesses, à plat).
    fn derivee(&self, y: &[f64], perso: &[Vec3]) -> Vec<f64> {
        let n = self.corps.len();
        let pos: Vec<Vec3> = (0..n).map(|i| [y[3 * i], y[3 * i + 1], y[3 * i + 2]]).collect();
        let vit: Vec<Vec3> = (0..n).map(|i| [y[3 * (n + i)], y[3 * (n + i) + 1], y[3 * (n + i) + 2]]).collect();
        let mut f = self.forces(&pos, &vit);
        for (i, p) in perso.iter().enumerate().take(n) {
            f[i] = add(f[i], *p);
        }
        self.tensions(&pos, &vit, &mut f);
        let mut d = vec![0.0; 6 * n];
        for i in 0..n {
            if self.corps[i].fixe {
                continue;
            }
            let fi = f[i];
            for k in 0..3 {
                d[3 * i + k] = vit[i][k];
                d[3 * (n + i) + k] = fi[k] / self.corps[i].masse;
            }
        }
        if self.dim == 2 {
            for i in 0..n {
                d[3 * i + 2] = 0.0;
                d[3 * (n + i) + 2] = 0.0;
            }
        }
        d
    }

    /// Ajoute aux forces la tension de chaque lien rigide : multiplicateurs
    /// de Lagrange tels que la longueur de chaque lien reste constante
    /// (dérivée seconde nulle, avec un rappel de Baumgarte contre la
    /// dérive), système linéaire résolu pour les liens couplés.
    fn tensions(&self, pos: &[Vec3], vit: &[Vec3], f: &mut [Vec3]) {
        let nl = self.liens.len();
        if nl == 0 {
            return;
        }
        let w = |p: Point| match p {
            Point::Corps(i) if !self.corps[i].fixe => 1.0 / self.corps[i].masse,
            _ => 0.0,
        };
        let idx = |p: Point| match p {
            Point::Corps(i) => Some(i),
            Point::Fixe(_) => None,
        };
        let d: Vec<Vec3> = self.liens.iter().map(|l| sub(self.point(l.b, pos), self.point(l.a, pos))).collect();
        let dd: Vec<Vec3> = self.liens.iter().map(|l| sub(self.vitesse_point(l.b, vit), self.vitesse_point(l.a, vit))).collect();
        // Accélération libre d'un point.
        let acc = |p: Point| match p {
            Point::Corps(i) if !self.corps[i].fixe => mul(f[i], 1.0 / self.corps[i].masse),
            _ => [0.0; 3],
        };
        // Force du lien l sur le corps i : +λ d_l sur a_l, −λ d_l sur b_l.
        let coef = |l: usize, p: Point| -> f64 {
            let li = &self.liens[l];
            let mut c = 0.0;
            if idx(p).is_some() && idx(p) == idx(li.a) {
                c += 1.0;
            }
            if idx(p).is_some() && idx(p) == idx(li.b) {
                c -= 1.0;
            }
            c
        };
        let mut a = vec![vec![0.0; nl]; nl];
        let mut b = vec![0.0; nl];
        let (alpha, beta) = (2.0, 1.0);
        for k in 0..nl {
            let lk = &self.liens[k];
            let ecart = dot(d[k], d[k]) - lk.longueur * lk.longueur;
            b[k] = -dot(dd[k], dd[k]) - dot(d[k], sub(acc(lk.b), acc(lk.a))) - alpha * dot(d[k], dd[k]) - 0.5 * beta * ecart;
            for l in 0..nl {
                let effet = w(lk.b) * coef(l, lk.b) - w(lk.a) * coef(l, lk.a);
                a[k][l] = dot(d[k], d[l]) * effet;
            }
        }
        let Some(lambda) = resoudre(a, b) else { return };
        for (l, li) in self.liens.iter().enumerate() {
            if let Some(i) = idx(li.a) {
                f[i] = add(f[i], mul(d[l], lambda[l]));
            }
            if let Some(j) = idx(li.b) {
                f[j] = sub(f[j], mul(d[l], lambda[l]));
            }
        }
    }

    fn etat(&self) -> Vec<f64> {
        let n = self.corps.len();
        let mut y = vec![0.0; 6 * n];
        for (i, c) in self.corps.iter().enumerate() {
            y[3 * i..3 * i + 3].copy_from_slice(&c.pos);
            y[3 * (n + i)..3 * (n + i) + 3].copy_from_slice(&c.vit);
        }
        y
    }

    fn poser(&mut self, y: &[f64]) {
        let n = self.corps.len();
        for i in 0..n {
            self.corps[i].pos = [y[3 * i], y[3 * i + 1], y[3 * i + 2]];
            self.corps[i].vit = [y[3 * (n + i)], y[3 * (n + i) + 1], y[3 * (n + i) + 2]];
        }
    }

    pub fn enregistrer(&mut self) {
        let t = self.t;
        for c in &mut self.corps {
            if c.trace.last().is_none_or(|x| x.0 < t) {
                c.trace.push((t, c.pos, c.vit));
            }
        }
    }

    /// Avance de `duree`. `perso` donne les forces écrites en Fari pour
    /// l'état courant ; `arret` dit s'il faut s'arrêter (vérifié après
    /// chaque pas). Rend le temps réellement simulé.
    pub fn avancer(
        &mut self,
        duree: f64,
        intervalle: f64,
        perso: &mut ForcesPerso,
        arret: &mut dyn FnMut(&Simulation) -> Result<bool, String>,
    ) -> Result<f64, String> {
        if self.corps.is_empty() {
            return Err("la simulation n'a aucun corps".into());
        }
        let debut = self.t;
        let fin = self.t + duree;
        let mut h = self.pas_max.unwrap_or(duree / 100.0).min(duree / 10.0).max(duree * 1e-12);
        let mut dernier = self.t;
        self.enregistrer();
        let mut pas = 0usize;
        while self.t < fin - 1e-15 * fin.abs().max(1.0) {
            pas += 1;
            if pas > 20_000_000 {
                return Err("trop de pas : la simulation n'avance plus (pas trop petit)".into());
            }
            // Pas au plus égal à l'intervalle d'enregistrement : les
            // trajectoires restent assez fines pour être tracées.
            let mut hmax = (fin - self.t).min(self.pas_max.unwrap_or(f64::INFINITY)).min(intervalle.max(duree * 1e-9));
            // Chocs : pas assez petit pour ne rien traverser.
            if self.collisions || self.sol.is_some() || self.boite.is_some() {
                let vmax = self.corps.iter().map(|c| norme(c.vit)).fold(0.0f64, f64::max);
                let rmin = self.corps.iter().filter(|c| c.rayon > 0.0).map(|c| c.rayon).fold(f64::INFINITY, f64::min);
                if vmax > 0.0 && rmin.is_finite() {
                    hmax = hmax.min(0.5 * rmin / vmax);
                }
            }
            h = h.min(hmax);
            let y0 = self.etat();
            let (y5, erreur) = self.dormand_prince(&y0, h, perso)?;
            let echelle: f64 = y0.iter().zip(&y5).map(|(a, b)| a.abs().max(b.abs())).fold(0.0f64, f64::max).max(1e-30);
            let err_rel = erreur / (self.tolerance * echelle);
            if err_rel > 1.0 && h > duree * 1e-12 {
                h *= (0.9 * err_rel.powf(-0.2)).clamp(0.1, 0.9);
                continue;
            }
            let t0 = self.t;
            self.t += h;
            self.poser(&y5);
            self.contraindre();
            self.chocs();
            if arret(self)? {
                // Instant de l'événement : dichotomie dans le dernier pas.
                let (mut bas, mut haut) = (0.0, h);
                for _ in 0..60 {
                    if haut - bas <= 1e-13 * t0.abs().max(h) {
                        break;
                    }
                    let milieu = 0.5 * (bas + haut);
                    self.t = t0;
                    self.poser(&y0);
                    let (ym, _) = self.dormand_prince(&y0, milieu, perso)?;
                    self.t = t0 + milieu;
                    self.poser(&ym);
                    self.contraindre();
                    self.chocs();
                    if arret(self)? {
                        haut = milieu;
                    } else {
                        bas = milieu;
                    }
                }
                self.t = t0;
                self.poser(&y0);
                let (yh, _) = self.dormand_prince(&y0, haut, perso)?;
                self.t = t0 + haut;
                self.poser(&yh);
                self.contraindre();
                self.chocs();
                self.enregistrer();
                return Ok(self.t - debut);
            }
            h *= (0.9 * err_rel.max(1e-10).powf(-0.2)).clamp(1.0, 5.0);
            if self.t - dernier >= intervalle * 0.999 {
                self.enregistrer();
                dernier = self.t;
            }
        }
        self.t = fin;
        self.enregistrer();
        Ok(duree)
    }

    fn dormand_prince(
        &self,
        y: &[f64],
        h: f64,
        perso: &mut ForcesPerso,
    ) -> Result<(Vec<f64>, f64), String> {
        const A: [[f64; 6]; 6] = [
            [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
            [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
            [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
            [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
            [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
        ];
        const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
        const E: [f64; 7] = [71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0];
        let n = self.corps.len();
        let mut k: Vec<Vec<f64>> = Vec::with_capacity(7);
        let mut eval = |yy: &[f64], t: f64| -> Result<Vec<f64>, String> {
            let pf = if self.forces.is_empty() {
                Vec::new()
            } else {
                let pos: Vec<Vec3> = (0..n).map(|i| [yy[3 * i], yy[3 * i + 1], yy[3 * i + 2]]).collect();
                let vit: Vec<Vec3> = (0..n).map(|i| [yy[3 * (n + i)], yy[3 * (n + i) + 1], yy[3 * (n + i) + 2]]).collect();
                perso(self, &pos, &vit, t)?
            };
            Ok(self.derivee(yy, &pf))
        };
        k.push(eval(y, self.t)?);
        for s in 0..6 {
            let mut yi = y.to_vec();
            for (j, kj) in k.iter().enumerate() {
                let a = A[s][j];
                if a != 0.0 {
                    for (x, d) in yi.iter_mut().zip(kj) {
                        *x += h * a * d;
                    }
                }
            }
            k.push(eval(&yi, self.t + C[s + 1] * h)?);
        }
        // y5 = y + h Σ b_i k_i (b = dernière ligne de A, FSAL).
        let mut y5 = y.to_vec();
        for (j, kj) in k.iter().take(6).enumerate() {
            let b = A[5][j];
            if b != 0.0 {
                for (x, d) in y5.iter_mut().zip(kj) {
                    *x += h * b * d;
                }
            }
        }
        let erreur = (0..y.len())
            .map(|i| (k.iter().zip(E).map(|(kj, e)| e * kj[i]).sum::<f64>() * h).abs())
            .fold(0.0f64, f64::max);
        Ok((y5, erreur))
    }

    /// Rétablit les liens rigides (quelques passes de projection).
    fn contraindre(&mut self) {
        if self.liens.is_empty() {
            return;
        }
        for _ in 0..20 {
            for l in self.liens.clone() {
                let pos: Vec<Vec3> = self.corps.iter().map(|c| c.pos).collect();
                let (pa, pb) = (self.point(l.a, &pos), self.point(l.b, &pos));
                let d = sub(pb, pa);
                let r = norme(d);
                if r == 0.0 {
                    continue;
                }
                let u = mul(d, 1.0 / r);
                let ecart = r - l.longueur;
                let wa = match l.a { Point::Corps(i) if !self.corps[i].fixe => 1.0 / self.corps[i].masse, _ => 0.0 };
                let wb = match l.b { Point::Corps(i) if !self.corps[i].fixe => 1.0 / self.corps[i].masse, _ => 0.0 };
                if wa + wb == 0.0 {
                    continue;
                }
                if let Point::Corps(i) = l.a {
                    self.corps[i].pos = add(self.corps[i].pos, mul(u, ecart * wa / (wa + wb)));
                }
                if let Point::Corps(j) = l.b {
                    self.corps[j].pos = sub(self.corps[j].pos, mul(u, ecart * wb / (wa + wb)));
                }
                // Vitesse relative le long du lien : annulée.
                let vit: Vec<Vec3> = self.corps.iter().map(|c| c.vit).collect();
                let vrel = dot(sub(self.vitesse_point(l.b, &vit), self.vitesse_point(l.a, &vit)), u);
                if let Point::Corps(i) = l.a {
                    self.corps[i].vit = add(self.corps[i].vit, mul(u, vrel * wa / (wa + wb)));
                }
                if let Point::Corps(j) = l.b {
                    self.corps[j].vit = sub(self.corps[j].vit, mul(u, vrel * wb / (wa + wb)));
                }
            }
        }
    }

    fn chocs(&mut self) {
        if let Some((h, e)) = self.sol {
            for c in self.corps.iter_mut().filter(|c| !c.fixe) {
                if c.pos[1] - c.rayon < h {
                    c.pos[1] = h + c.rayon;
                    if c.vit[1] < 0.0 {
                        c.vit[1] *= -e;
                    }
                }
            }
        }
        if let Some(b) = self.boite.clone() {
            for c in self.corps.iter_mut().filter(|c| !c.fixe) {
                for k in 0..self.dim {
                    if c.pos[k] - c.rayon < b.min[k] {
                        c.pos[k] = b.min[k] + c.rayon;
                        if c.vit[k] < 0.0 {
                            c.vit[k] *= -b.rebond;
                        }
                    }
                    if c.pos[k] + c.rayon > b.max[k] {
                        c.pos[k] = b.max[k] - c.rayon;
                        if c.vit[k] > 0.0 {
                            c.vit[k] *= -b.rebond;
                        }
                    }
                }
            }
        }
        if self.collisions {
            let n = self.corps.len();
            for i in 0..n {
                for j in i + 1..n {
                    let (ci, cj) = (&self.corps[i], &self.corps[j]);
                    let somme = ci.rayon + cj.rayon;
                    if somme <= 0.0 {
                        continue;
                    }
                    let d = sub(cj.pos, ci.pos);
                    let r = norme(d);
                    if r >= somme || r == 0.0 {
                        continue;
                    }
                    let u = mul(d, 1.0 / r);
                    let wi = if ci.fixe { 0.0 } else { 1.0 / ci.masse };
                    let wj = if cj.fixe { 0.0 } else { 1.0 / cj.masse };
                    if wi + wj == 0.0 {
                        continue;
                    }
                    let recouvrement = somme - r;
                    let vn = dot(sub(cj.vit, ci.vit), u);
                    let e = self.rebond;
                    let (pi, pj) = (mul(u, -recouvrement * wi / (wi + wj)), mul(u, recouvrement * wj / (wi + wj)));
                    self.corps[i].pos = add(self.corps[i].pos, pi);
                    self.corps[j].pos = add(self.corps[j].pos, pj);
                    if vn < 0.0 {
                        let impulsion = -(1.0 + e) * vn / (wi + wj);
                        self.corps[i].vit = sub(self.corps[i].vit, mul(u, impulsion * wi));
                        self.corps[j].vit = add(self.corps[j].vit, mul(u, impulsion * wj));
                    }
                }
            }
        }
    }

    /// Énergies : (cinétique, pesanteur, élastique, gravitation, électrique).
    pub fn energies(&self) -> [f64; 5] {
        let pos: Vec<Vec3> = self.corps.iter().map(|c| c.pos).collect();
        let mut e = [0.0; 5];
        for c in &self.corps {
            e[0] += 0.5 * c.masse * dot(c.vit, c.vit);
            e[1] -= c.masse * dot(self.gravite, c.pos);
            e[4] -= c.charge * dot(self.champ_e, c.pos);
        }
        for r in &self.ressorts {
            let l = norme(sub(self.point(r.b, &pos), self.point(r.a, &pos)));
            e[2] += 0.5 * r.raideur * (l - r.longueur).powi(2);
        }
        let n = self.corps.len();
        for i in 0..n {
            for j in i + 1..n {
                let r = norme(sub(pos[j], pos[i])).max(1e-12);
                if self.gravitation {
                    e[3] -= G * self.corps[i].masse * self.corps[j].masse / r;
                }
                if self.electrique {
                    e[4] += K_COULOMB * self.corps[i].charge * self.corps[j].charge / r;
                }
            }
        }
        e
    }

    pub fn quantite_mouvement(&self) -> Vec3 {
        self.corps.iter().fold([0.0; 3], |p, c| add(p, mul(c.vit, c.masse)))
    }
}

/// Système linéaire dense (pivot partiel) ; `None` s'il est singulier.
fn resoudre(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let k = a[r][c] / a[c][c];
            for j in c..n {
                a[r][j] -= k * a[c][j];
            }
            b[r] -= k * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corps(m: f64, pos: Vec3, vit: Vec3) -> Corps {
        Corps { nom: String::new(), masse: m, charge: 0.0, rayon: 0.0, pos, vit, fixe: false, couleur: String::new(), frottement: (0.0, 0.0), trace: Vec::new() }
    }

    fn rien(_: &Simulation, _: &[Vec3], _: &[Vec3], _: f64) -> Result<Vec<Vec3>, String> {
        Ok(Vec::new())
    }

    #[test]
    fn chute_libre() {
        let mut s = Simulation::new(2);
        s.gravite = [0.0, -9.81, 0.0];
        s.corps.push(corps(1.0, [0.0, 0.0, 0.0], [10.0, 10.0, 0.0]));
        s.avancer(2.0, 0.01, &mut rien, &mut |_| Ok(false)).unwrap();
        let c = &s.corps[0];
        assert!((c.pos[0] - 20.0).abs() < 1e-9 && (c.pos[1] - (20.0 - 0.5 * 9.81 * 4.0)).abs() < 1e-9, "{:?}", c.pos);
    }

    #[test]
    fn ressort_harmonique() {
        // m = 1 kg, k = 4 N/m : période π s ; après une période, retour au départ.
        let mut s = Simulation::new(2);
        s.corps.push(corps(1.0, [1.5, 0.0, 0.0], [0.0; 3]));
        s.ressorts.push(Ressort { a: Point::Fixe([0.0; 3]), b: Point::Corps(0), raideur: 4.0, longueur: 1.0, amortissement: 0.0 });
        let e0: f64 = s.energies().iter().sum();
        s.avancer(std::f64::consts::PI, 0.01, &mut rien, &mut |_| Ok(false)).unwrap();
        assert!((s.corps[0].pos[0] - 1.5).abs() < 1e-7, "{:?}", s.corps[0].pos);
        let e1: f64 = s.energies().iter().sum();
        assert!((e1 - e0).abs() < 1e-8);
    }

    #[test]
    fn orbite_circulaire() {
        // Satellite léger autour d'une masse M : période 2π√(r³/GM).
        let mut s = Simulation::new(2);
        s.gravitation = true;
        let m = 5.972e24;
        let r = 7.0e6;
        let v = (G * m / r).sqrt();
        s.corps.push(corps(m, [0.0; 3], [0.0; 3]));
        s.corps[0].fixe = true;
        s.corps.push(corps(1.0, [r, 0.0, 0.0], [0.0, v, 0.0]));
        let t = 2.0 * std::f64::consts::PI * (r.powi(3) / (G * m)).sqrt();
        s.avancer(t, t / 100.0, &mut rien, &mut |_| Ok(false)).unwrap();
        let p = s.corps[1].pos;
        assert!((p[0] - r).abs() / r < 1e-6 && p[1].abs() / r < 1e-6, "{p:?}");
    }

    #[test]
    fn pendule_lie() {
        // Petites oscillations : période 2π√(L/g).
        let mut s = Simulation::new(2);
        s.gravite = [0.0, -9.81, 0.0];
        let l = 1.0;
        let a: f64 = 0.01;
        s.corps.push(corps(1.0, [l * a.sin(), -l * a.cos(), 0.0], [0.0; 3]));
        s.liens.push(Lien { a: Point::Fixe([0.0; 3]), b: Point::Corps(0), longueur: l });
        let t = 2.0 * std::f64::consts::PI * (l / 9.81).sqrt();
        s.pas_max = Some(1e-3);
        s.avancer(t, 0.01, &mut rien, &mut |_| Ok(false)).unwrap();
        assert!((s.corps[0].pos[0] - l * a.sin()).abs() < 1e-5, "{:?}", s.corps[0].pos);
    }

    #[test]
    fn pendule_energie_conservee() {
        let mut s = Simulation::new(2);
        s.gravite = [0.0, -9.81, 0.0];
        s.corps.push(corps(1.0, [1.0, 0.0, 0.0], [0.0; 3]));
        s.corps.push(corps(1.0, [2.0, 0.0, 0.0], [0.0; 3]));
        s.liens.push(Lien { a: Point::Fixe([0.0; 3]), b: Point::Corps(0), longueur: 1.0 });
        s.liens.push(Lien { a: Point::Corps(0), b: Point::Corps(1), longueur: 1.0 });
        let e0: f64 = s.energies().iter().sum();
        s.avancer(3.0, 0.01, &mut rien, &mut |_| Ok(false)).unwrap();
        let e1: f64 = s.energies().iter().sum();
        assert!((e1 - e0).abs() < 1e-4, "{e0} → {e1}");
        let l1 = norme(s.corps[0].pos);
        assert!((l1 - 1.0).abs() < 1e-8);
    }

    #[test]
    fn choc_elastique() {
        let mut s = Simulation::new(2);
        let mut a = corps(1.0, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        a.rayon = 0.1;
        let mut b = corps(1.0, [1.0, 0.0, 0.0], [0.0; 3]);
        b.rayon = 0.1;
        s.corps.push(a);
        s.corps.push(b);
        s.avancer(2.0, 0.01, &mut rien, &mut |_| Ok(false)).unwrap();
        assert!(s.corps[0].vit[0].abs() < 1e-9 && (s.corps[1].vit[0] - 1.0).abs() < 1e-9);
    }
}
