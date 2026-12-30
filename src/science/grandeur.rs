//! Grandeur physique : valeur, unité, incertitude-type.
//!
//! L'incertitude est suivie par composantes (une par mesure d'origine), comme
//! le recommande le GUM : les corrélations sont exactes (`x - x` vaut 0 ± 0,
//! `x / x` vaut 1 ± 0), et l'incertitude d'un calcul est la propagation au
//! premier ordre, `u² = Σ (∂f/∂xᵢ · uᵢ)²`.

use std::cmp::Ordering;
use std::f64::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering as Ord_};

use super::dimension::Dim;
use super::unite::{self, Sorte, Unite};

static SOURCES: AtomicU64 = AtomicU64::new(1);

/// Identifiant d'une nouvelle mesure indépendante.
pub fn nouvelle_source() -> u64 {
    SOURCES.fetch_add(1, Ord_::Relaxed)
}

#[derive(Clone, Debug)]
pub struct Grandeur {
    /// Valeur dans `unite`.
    pub v: f64,
    pub unite: Unite,
    /// Composantes de l'incertitude-type (mesure d'origine, contribution),
    /// dans `unite`, triées par mesure.
    pub inc: Vec<(u64, f64)>,
    /// Chiffres significatifs à l'affichage (`.chiffres(3)`).
    pub chiffres: Option<u8>,
}

pub type R<T> = Result<T, String>;

impl Grandeur {
    pub fn new(v: f64, unite: Unite) -> Grandeur {
        Grandeur { v, unite, inc: Vec::new(), chiffres: None }
    }

    pub fn nombre(v: f64) -> Grandeur {
        Grandeur::new(v, Unite::vide())
    }

    /// `v ± u` : une nouvelle mesure, indépendante des autres.
    pub fn mesure(v: f64, u: f64, unite: Unite) -> Grandeur {
        let inc = if u != 0.0 { vec![(nouvelle_source(), u.abs())] } else { Vec::new() };
        Grandeur { v, unite, inc, chiffres: None }
    }

    /// Incertitude-type.
    pub fn u(&self) -> f64 {
        self.inc.iter().map(|(_, c)| c * c).sum::<f64>().sqrt()
    }

    pub fn dim(&self) -> Dim {
        self.unite.dim()
    }

    /// Valeur dans les unités de base du SI (température en kelvins).
    pub fn si(&self) -> f64 {
        let x = self.v * self.unite.facteur();
        x + self.unite.reperee().unwrap_or(0.0)
    }

    fn echelle(&self, k: f64) -> Grandeur {
        Grandeur {
            v: self.v * k,
            unite: self.unite.clone(),
            inc: self.inc.iter().map(|(i, c)| (*i, c * k)).collect(),
            chiffres: None,
        }
    }

    /// Même grandeur, sans chiffres significatifs imposés.
    pub fn brute(&self) -> Grandeur {
        Grandeur { chiffres: None, ..self.clone() }
    }

    /// Conversion dans une autre unité de même dimension.
    pub fn convertir(&self, cible: &Unite) -> R<Grandeur> {
        if self.dim() != cible.dim() {
            return Err(format!(
                "conversion impossible : {} ({}) en {} ({})",
                self.afficher(), nature_ou_dim(&self.dim()), unite_ou_nombre(cible), nature_ou_dim(&cible.dim())
            ));
        }
        let (mut fs, mut ft) = (self.unite.facteur(), cible.facteur());
        // Hertz : des cycles par seconde face à des angles par seconde
        // (50 Hz en rad/s donne 314,16 rad/s ; 60 tr/min en Hz donne 1 Hz).
        if self.unite.a_des_angles() && !cible.a_des_angles() {
            ft *= cycles(cible);
        } else if cible.a_des_angles() && !self.unite.a_des_angles() {
            fs *= cycles(&self.unite);
        }
        let si = self.v * fs + self.unite.reperee().unwrap_or(0.0);
        let v = (si - cible.reperee().unwrap_or(0.0)) / ft;
        let k = fs / ft;
        Ok(Grandeur { v, unite: cible.clone(), inc: self.inc.iter().map(|(i, c)| (*i, c * k)).collect(), chiffres: None })
    }

    pub fn afficher(&self) -> String {
        let nombre = match (self.u(), self.chiffres) {
            (u, _) if u > 0.0 && u.is_finite() => return avec_unite_mesure(&fmt_mesure(self.v, u), &self.unite),
            (_, Some(n)) => fmt_chiffres(self.v, n as usize),
            _ => fmt_nombre(self.v),
        };
        avec_unite(&nombre, &self.unite)
    }
}

/// (2π)^p pour chaque hertz de l'unité : un hertz est un tour par seconde.
fn cycles(u: &Unite) -> f64 {
    u.parts.iter().filter(|(s, _)| unite::DEFS[s.def].sym == "Hz").map(|(_, p)| (2.0 * PI).powi(*p as i32)).product()
}

pub fn nature_ou_dim(d: &Dim) -> String {
    match d.nature() {
        Some(n) => n.to_string(),
        None if d.est_nulle() => "sans dimension".to_string(),
        None => format!("dimension {d}"),
    }
}

fn unite_ou_nombre(u: &Unite) -> String {
    if u.est_vide() { "nombre sans unité".to_string() } else { u.to_string() }
}

// ─── Incertitudes ────────────────────────────────────────────────────────

/// ka·a + kb·b, composante par composante.
fn combiner(a: &[(u64, f64)], ka: f64, b: &[(u64, f64)], kb: f64) -> Vec<(u64, f64)> {
    let mut r = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let x = match (a.get(i), b.get(j)) {
            (Some(x), Some(y)) if x.0 == y.0 => {
                i += 1;
                j += 1;
                (x.0, x.1 * ka + y.1 * kb)
            }
            (Some(x), Some(y)) if x.0 < y.0 => {
                i += 1;
                (x.0, x.1 * ka)
            }
            (Some(x), None) => {
                i += 1;
                (x.0, x.1 * ka)
            }
            (_, Some(y)) => {
                j += 1;
                (y.0, y.1 * kb)
            }
            (None, None) => break,
        };
        if x.1 != 0.0 {
            r.push(x);
        }
    }
    r
}

// ─── Opérations ──────────────────────────────────────────────────────────

fn reperee_err(g: &Grandeur) -> String {
    let u = g.unite.to_string();
    format!(
        "{} est une température repérée : dans un calcul, écrivez-la en kelvins ({} en K donne {}) ; pour un écart de température, utilisez des K (80 {u} - 20 {u} donne 60 K)",
        g.afficher(),
        g.afficher(),
        g.convertir(&Unite::de_simple(unite::simple("K").expect("K"))).map(|k| k.afficher()).unwrap_or_default()
    )
}

/// a + b (signe 1) ou a − b (signe −1).
pub fn ajouter(a: &Grandeur, b: &Grandeur, signe: f64) -> R<Grandeur> {
    let op = if signe > 0.0 { "+" } else { "-" };
    if a.dim() != b.dim() {
        return Err(format!(
            "{} {op} {} : impossible, les dimensions diffèrent ({} et {})",
            a.afficher(), b.afficher(), nature_ou_dim(&a.dim()), nature_ou_dim(&b.dim())
        ));
    }
    let (ra, rb) = (a.unite.reperee(), b.unite.reperee());
    // Températures repérées : un repère plus ou moins un écart est un repère ;
    // la différence de deux repères est un écart, en kelvins.
    match (ra.is_some(), rb.is_some(), signe > 0.0) {
        (true, true, true) => {
            return Err(format!(
                "{} + {} : on n'additionne pas deux températures repérées ; pour une hausse de {}, écrivez {} + {} K",
                a.afficher(), b.afficher(), b.afficher(), a.afficher(), fmt_nombre(b.v * b.unite.facteur())
            ))
        }
        (true, true, false) => {
            let k = unite::simple("K").expect("K");
            let (fa, fb) = (a.unite.facteur(), b.unite.facteur());
            return Ok(Grandeur {
                v: a.si() - b.si(),
                unite: Unite::de_simple(k),
                inc: combiner(&a.inc, fa, &b.inc, -fb),
                chiffres: None,
            });
        }
        (false, true, false) => {
            return Err(format!("{} - {} : on ne retranche pas une température repérée d'un écart", a.afficher(), b.afficher()));
        }
        (false, true, true) => return ajouter(b, a, 1.0),
        _ => {}
    }
    // Le résultat garde l'unité du premier terme (celle du second si le
    // premier est un nombre sans unité).
    if a.unite.est_vide() && !b.unite.est_vide() {
        let k = 1.0 / b.unite.facteur();
        let a2 = a.echelle(k);
        let a2 = Grandeur { unite: b.unite.clone(), ..a2 };
        return ajouter(&a2, b, signe);
    }
    let k = b.unite.facteur() / a.unite.facteur();
    Ok(Grandeur {
        v: a.v + signe * b.v * k,
        unite: a.unite.clone(),
        inc: combiner(&a.inc, 1.0, &b.inc, signe * k),
        chiffres: None,
    })
}

/// Unité d'un produit ou d'un quotient, avec les unités sans dimension
/// (Hz·s, J/(N·m)) ramenées à un nombre.
fn unite_produit(a: &Unite, b: &Unite, signe: i8) -> (Unite, f64) {
    let (mut u, mut k) = Unite::produit_physique(a, b, signe);
    let normales = |u: &Unite| Unite { parts: u.parts.iter().filter(|(s, _)| s.sorte == Sorte::Normale).cloned().collect() };
    let n = normales(&u);
    if !n.est_vide() && n.dim().est_nulle() {
        k *= n.facteur();
        u.parts.retain(|(s, _)| s.sorte != Sorte::Normale);
    }
    (u, k)
}

pub fn multiplier(a: &Grandeur, b: &Grandeur) -> R<Grandeur> {
    for g in [a, b] {
        if g.unite.reperee().is_some() {
            return Err(reperee_err(g));
        }
    }
    let (u, k) = unite_produit(&a.unite, &b.unite, 1);
    Ok(Grandeur { v: a.v * b.v * k, unite: u, inc: combiner(&a.inc, b.v * k, &b.inc, a.v * k), chiffres: None })
}

pub fn diviser(a: &Grandeur, b: &Grandeur) -> R<Grandeur> {
    for g in [a, b] {
        if g.unite.reperee().is_some() {
            return Err(reperee_err(g));
        }
    }
    if b.v == 0.0 {
        return Err("division par zéro".into());
    }
    let (u, k) = unite_produit(&a.unite, &b.unite, -1);
    Ok(Grandeur {
        v: a.v / b.v * k,
        unite: u,
        inc: combiner(&a.inc, k / b.v, &b.inc, -a.v * k / (b.v * b.v)),
        chiffres: None,
    })
}

/// Fraction p/q simple proche de x (exposants ½, ⅓, 3/2…).
fn fraction(x: f64) -> Option<(i64, i64)> {
    (1..=12).find_map(|q| {
        let p = x * q as f64;
        ((p - p.round()).abs() < 1e-9).then_some((p.round() as i64, q))
    })
}

/// a^n, n sans dimension (sans incertitude : exposant exact).
pub fn puissance(a: &Grandeur, n: f64) -> R<Grandeur> {
    if a.unite.reperee().is_some() {
        return Err(reperee_err(a));
    }
    let unite = if a.unite.est_vide() {
        Unite::vide()
    } else {
        let (p, q) = fraction(n).ok_or_else(|| format!("({})^{} : l'unité n'aurait pas d'exposant entier", a.afficher(), fmt_nombre(n)))?;
        let r = a.unite.racine(q as i8).ok_or_else(|| format!("({})^{} : l'unité {} n'a pas de racine d'ordre {q}", a.afficher(), fmt_nombre(n), a.unite))?;
        if p.abs() > 60 {
            return Err(format!("({})^{} : exposant trop grand pour une unité", a.afficher(), fmt_nombre(n)));
        }
        r.puissance(p as i8)
    };
    let v = a.v.powf(n);
    if !v.is_finite() && a.v.is_finite() {
        return Err(format!("({})^{} : résultat non défini", a.afficher(), fmt_nombre(n)));
    }
    let d = if n == 0.0 { 0.0 } else { n * a.v.powf(n - 1.0) };
    Ok(Grandeur { v, unite, inc: combiner(&a.inc, d, &[], 0.0), chiffres: None })
}

/// a^b avec b une mesure (sans dimension) : a doit être sans dimension.
pub fn puissance_mesure(a: &Grandeur, b: &Grandeur) -> R<Grandeur> {
    if b.inc.is_empty() && b.unite.est_vide() {
        return puissance(a, b.v);
    }
    let (a, b) = (sans_unite(a)?, sans_unite(b)?);
    let v = a.v.powf(b.v);
    let da = if b.v == 0.0 { 0.0 } else { b.v * a.v.powf(b.v - 1.0) };
    let db = if a.v > 0.0 { v * a.v.ln() } else { 0.0 };
    Ok(Grandeur { v, unite: Unite::vide(), inc: combiner(&a.inc, da, &b.inc, db), chiffres: None })
}

/// Grandeur sans dimension ramenée à un nombre (angles en radians, % en
/// fraction) ; erreur sinon.
pub fn sans_unite(a: &Grandeur) -> R<Grandeur> {
    if !a.dim().est_nulle() {
        return Err(format!("{} : un nombre sans unité est attendu ({})", a.afficher(), nature_ou_dim(&a.dim())));
    }
    if a.unite.est_vide() {
        return Ok(a.brute());
    }
    let k = a.unite.facteur();
    let mut g = a.echelle(k);
    g.unite = Unite::vide();
    Ok(g)
}

/// f(a) pour a sans dimension, avec sa dérivée.
pub fn fonction(a: &Grandeur, f: fn(f64) -> f64, df: fn(f64) -> f64) -> R<Grandeur> {
    let a = sans_unite(a)?;
    let v = f(a.v);
    Ok(Grandeur { v, unite: Unite::vide(), inc: combiner(&a.inc, df(a.v), &[], 0.0), chiffres: None })
}

/// |a|
pub fn absolu(a: &Grandeur) -> Grandeur {
    if a.v < 0.0 { a.echelle(-1.0) } else { a.brute() }
}

pub fn oppose(a: &Grandeur) -> Grandeur {
    a.echelle(-1.0)
}

/// Comparaison de deux grandeurs de même dimension.
pub fn comparer(a: &Grandeur, b: &Grandeur) -> R<Ordering> {
    if a.dim() != b.dim() {
        return Err(format!(
            "comparaison impossible : {} ({}) et {} ({})",
            a.afficher(), nature_ou_dim(&a.dim()), b.afficher(), nature_ou_dim(&b.dim())
        ));
    }
    a.si().partial_cmp(&b.si()).ok_or_else(|| "comparaison impossible avec une valeur non définie".into())
}

/// Égalité de valeur (à 10⁻¹² près en relatif), unités converties.
pub fn egales(a: &Grandeur, b: &Grandeur) -> bool {
    if a.dim() != b.dim() {
        return false;
    }
    let (x, y) = (a.si(), b.si());
    x == y || (x - y).abs() <= 1e-12 * x.abs().max(y.abs())
}

// ─── Affichage ───────────────────────────────────────────────────────────

/// Chiffres et exposant décimal de |x| arrondi à `n` chiffres significatifs.
fn decomposer(x: f64, n: usize) -> (String, i32) {
    let s = format!("{:.*e}", n.saturating_sub(1), x.abs());
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    (m.replace('.', ""), e.parse().unwrap_or(0))
}

/// Chiffres placés en écriture décimale : (« 123 », 0) → « 1.23 ».
fn placer(chiffres: &str, e: i32, garder_zeros: bool) -> String {
    let mut s = if e >= 0 {
        let e = e as usize;
        let mut c = chiffres.to_string();
        while c.len() < e + 1 {
            c.push('0');
        }
        let (ent, frac) = c.split_at(e + 1);
        if frac.is_empty() { ent.to_string() } else { format!("{ent}.{frac}") }
    } else {
        format!("0.{}{}", "0".repeat((-e - 1) as usize), chiffres)
    };
    if !garder_zeros && s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    s
}

fn signe(x: f64) -> &'static str {
    if x < 0.0 { "-" } else { "" }
}

fn non_fini(x: f64) -> Option<String> {
    if x.is_nan() {
        Some("indéfini".into())
    } else if x.is_infinite() {
        Some(if x > 0.0 { "∞".into() } else { "-∞".into() })
    } else {
        None
    }
}

/// `x` arrondi à `n` chiffres significatifs.
pub fn arrondi_sig(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let p = n - 1 - x.abs().log10().floor() as i32;
    // 10²² est la dernière puissance de dix exacte en virgule flottante :
    // plus loin, multiplier fausserait le dernier chiffre (ou déborderait).
    if p.abs() > 22 {
        return format!("{:.*e}", (n - 1).max(0) as usize, x).parse().unwrap_or(x);
    }
    let facteur = 10f64.powi(p.abs());
    if p < 0 { (x / facteur).round() * facteur } else { (x * facteur).round() / facteur }
}

/// Nombre à 12 chiffres significatifs au plus ; notation scientifique hors
/// de [10⁻⁴, 10⁹[ : 6.02214076×10²³.
pub fn fmt_nombre(x: f64) -> String {
    if let Some(s) = non_fini(x) {
        return s;
    }
    if x == 0.0 {
        return "0".into();
    }
    let (c, e) = decomposer(x, 12);
    if (-4..9).contains(&e) {
        format!("{}{}", signe(x), placer(&c, e, false))
    } else {
        format!("{}{}×10{}", signe(x), placer(&c, 0, false), unite::exposant(e))
    }
}

/// Nombre à exactement `n` chiffres significatifs (9.80, 1.2×10³).
pub fn fmt_chiffres(x: f64, n: usize) -> String {
    if let Some(s) = non_fini(x) {
        return s;
    }
    let n = n.clamp(1, 17);
    if x == 0.0 {
        return if n > 1 { format!("0.{}", "0".repeat(n - 1)) } else { "0".into() };
    }
    let (c, e) = decomposer(x, n);
    if e >= n as i32 || !(-4..9).contains(&e) {
        format!("{}{}×10{}", signe(x), placer(&c, 0, true), unite::exposant(e))
    } else {
        format!("{}{}", signe(x), placer(&c, e, true))
    }
}

/// x arrondi au multiple de 10^pos, écrit avec max(0, −pos) décimales.
fn arrondi_a(x: f64, pos: i32) -> String {
    if pos >= 0 {
        let p = 10f64.powi(pos);
        format!("{:.0}", (x / p).round() * p)
    } else {
        let d = (-pos) as usize;
        let s = format!("{:.*}", d, x);
        if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') { format!("{:.*}", d, 0.0) } else { s }
    }
}

/// `v ± u` : u à deux chiffres significatifs (un seul s'il finit par 0),
/// v arrondie à la même décimale.
pub fn fmt_mesure(v: f64, u: f64) -> String {
    if let Some(s) = non_fini(v) {
        return s;
    }
    let (cu, eu) = decomposer(u, 2);
    let pos = if cu.ends_with('0') { eu } else { eu - 1 };
    let ev = if v != 0.0 { decomposer(v, 12).1 } else { eu };
    let e = ev.max(eu);
    if (-4..9).contains(&e) {
        return format!("{} ± {}", arrondi_a(v, pos), arrondi_a(u, pos));
    }
    // Notation scientifique, exposant commun.
    let p = 10f64.powi(e);
    let d = (e - pos).max(0) as usize;
    format!("({:.*} ± {:.*})×10{}", d, v / p, d, u / p, unite::exposant(e))
}

fn colle(u: &Unite) -> bool {
    matches!(u.to_string().as_str(), "°" | "′" | "″")
}

pub fn avec_unite(nombre: &str, u: &Unite) -> String {
    if u.est_vide() {
        nombre.to_string()
    } else if colle(u) {
        format!("{nombre}{u}")
    } else {
        format!("{nombre} {u}")
    }
}

/// `(9.81 ± 0.02) m/s²` ; sans unité : `9.81 ± 0.02`.
pub fn avec_unite_mesure(mesure: &str, u: &Unite) -> String {
    if u.est_vide() {
        mesure.to_string()
    } else if colle(u) {
        if mesure.starts_with('(') { format!("{mesure}{u}") } else { format!("({mesure}){u}") }
    } else if mesure.starts_with('(') {
        format!("{mesure} {u}")
    } else {
        format!("({mesure}) {u}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(v: f64, u: &str) -> Grandeur {
        Grandeur::new(v, unite::lire(u).unwrap())
    }

    #[test]
    fn nombres() {
        assert_eq!(fmt_nombre(30.0), "30");
        assert_eq!(fmt_nombre(8.333333333333334), "8.33333333333");
        assert_eq!(fmt_nombre(299_792_458.0), "299792458");
        assert_eq!(fmt_nombre(6.02214076e23), "6.02214076×10²³");
        assert_eq!(fmt_nombre(6.6743e-11), "6.6743×10⁻¹¹");
        assert_eq!(fmt_nombre(-0.000_15), "-0.00015");
        assert_eq!(fmt_nombre(0.1 + 0.2), "0.3");
        assert_eq!(fmt_chiffres(9.8, 3), "9.80");
        assert_eq!(fmt_chiffres(1234.0, 2), "1.2×10³");
        assert_eq!(fmt_chiffres(1234.0, 4), "1234");
        assert_eq!(fmt_chiffres(0.004_567, 2), "0.0046");
    }

    #[test]
    fn exposants_a_trois_chiffres() {
        assert_eq!(fmt_nombre(1e200), "1×10²⁰⁰");
        assert_eq!(fmt_nombre(-2.5e-200), "-2.5×10⁻²⁰⁰");
        assert_eq!(fmt_nombre(1e128), "1×10¹²⁸");
        assert_eq!(fmt_nombre(1.5e-129), "1.5×10⁻¹²⁹");
        assert_eq!(fmt_nombre(f64::MAX), "1.79769313486×10³⁰⁸");
        assert_eq!(fmt_chiffres(1.234e-187, 3), "1.23×10⁻¹⁸⁷");
        assert_eq!(fmt_mesure(3e150, 2e149), "(3.0 ± 0.2)×10¹⁵⁰");
    }

    #[test]
    fn arrondi_pres_de_zero() {
        assert_eq!(arrondi_sig(1.234_567e-305, 4), 1.235e-305);
        assert_eq!(arrondi_sig(-9.876_54e-320, 3), -9.88e-320);
        assert_eq!(arrondi_sig(1.234_567e308, 3), 1.23e308);
        // 10²³ n'est déjà plus exact : multiplier par lui fausserait le dernier chiffre.
        assert_eq!(arrondi_sig(1.234_567_8e-200, 6), 1.23457e-200);
        assert_eq!(arrondi_sig(-7.006_442_226e-255, 6), -7.00644e-255);
        assert_eq!(arrondi_sig(9.876_543_2e280, 5), 9.8765e280);
        assert_eq!(arrondi_sig(7_654_321_987.0, 3), 7_650_000_000.0);
        assert_eq!(arrondi_sig(1234.5678, 6), 1234.57);
        assert_eq!(arrondi_sig(0.0, 6), 0.0);
    }

    #[test]
    fn mesures() {
        assert_eq!(fmt_mesure(9.81, 0.02), "9.81 ± 0.02");
        assert_eq!(fmt_mesure(9.8123, 0.0234), "9.812 ± 0.023");
        assert_eq!(fmt_mesure(9.8123, 0.1), "9.8 ± 0.1");
        assert_eq!(fmt_mesure(1234.0, 23.0), "1234 ± 23");
        assert_eq!(fmt_mesure(12345.0, 230.0), "12350 ± 230");
        assert_eq!(fmt_mesure(6.6743e-11, 1.5e-15), "(6.67430 ± 0.00015)×10⁻¹¹");
        assert_eq!(fmt_mesure(0.0, 0.05), "0.00 ± 0.05");
    }

    #[test]
    fn conversions() {
        let v = g(30.0, "km/h").convertir(&unite::lire("m/s").unwrap()).unwrap();
        assert_eq!(v.afficher(), "8.33333333333 m/s");
        let t = g(20.0, "°C").convertir(&unite::lire("K").unwrap()).unwrap();
        assert_eq!(t.afficher(), "293.15 K");
        let f = g(100.0, "°C").convertir(&unite::lire("°F").unwrap()).unwrap();
        assert_eq!(f.afficher(), "212 °F");
        let w = g(50.0, "Hz").convertir(&unite::lire("rad/s").unwrap()).unwrap();
        assert!((w.v - 100.0 * PI).abs() < 1e-9);
        let f = g(60.0, "tr/min").convertir(&unite::lire("Hz").unwrap()).unwrap();
        assert!((f.v - 1.0).abs() < 1e-12);
        assert!(g(5.0, "m").convertir(&unite::lire("s").unwrap()).is_err());
    }

    #[test]
    fn correlations() {
        let x = Grandeur::mesure(10.0, 0.5, unite::lire("m").unwrap());
        let d = ajouter(&x, &x, -1.0).unwrap();
        assert_eq!(d.u(), 0.0);
        let q = diviser(&x, &x).unwrap();
        assert!(q.u() < 1e-15 && q.unite.est_vide());
        let y = Grandeur::mesure(20.0, 1.2, unite::lire("m").unwrap());
        let s = ajouter(&x, &y, 1.0).unwrap();
        assert!((s.u() - 1.3).abs() < 1e-12);
        let a = multiplier(&x, &y).unwrap();
        let attendu = 200.0 * ((0.5f64 / 10.0).powi(2) + (1.2f64 / 20.0).powi(2)).sqrt();
        assert!((a.u() - attendu).abs() < 1e-9);
    }

    #[test]
    fn temperatures() {
        let a = g(30.0, "°C");
        let b = g(20.0, "°C");
        assert_eq!(ajouter(&a, &b, -1.0).unwrap().afficher(), "10 K");
        assert!(ajouter(&a, &b, 1.0).is_err());
        assert_eq!(ajouter(&a, &g(5.0, "K"), 1.0).unwrap().afficher(), "35 °C");
        assert!(multiplier(&a, &g(2.0, "")).is_err());
        let c = g(4186.0, "J/(kg·°C)");
        let q = multiplier(&multiplier(&g(1.0, "kg"), &c).unwrap(), &ajouter(&a, &b, -1.0).unwrap()).unwrap();
        assert_eq!(q.afficher(), "41860 J");
    }
}
