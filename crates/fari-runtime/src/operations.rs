//! Opérations dynamiques : les règles de l'interpréteur (`Value::add`…,
//! `maths::nombre::operer`), reprises pour les types d'un programme compilé
//! (nul, booléens, entiers, entiers sans limite, réels, textes, listes).
//!
//! Chaque fonction rend une valeur dont l'appelant possède la référence, ou
//! le message d'erreur de l'interpréteur.

use std::cmp::Ordering;

use fari_abi::Valeur;
use fari_commun::nombres as reels;
use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::objets;
use crate::listes;
use crate::valeur::{self, grand_vers_reel, V};

pub type Resultat = Result<Valeur, String>;

/// Taille maximale (en bits) d'un entier calculé par `**` (`nombre::BITS_MAX`).
const BITS_MAX: u64 = 64_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Ajouter,
    Soustraire,
    Multiplier,
    Diviser,
    DiviserPlancher,
    Modulo,
    Puissance,
}

impl Op {
    pub fn depuis_code(code: u64) -> Option<Op> {
        use fari_abi::operation::*;
        Some(match code {
            AJOUTER => Op::Ajouter,
            SOUSTRAIRE => Op::Soustraire,
            MULTIPLIER => Op::Multiplier,
            DIVISER => Op::Diviser,
            DIVISER_ENTIER => Op::DiviserPlancher,
            MODULO => Op::Modulo,
            PUISSANCE => Op::Puissance,
            _ => return None,
        })
    }

    fn symbole(self) -> &'static str {
        match self {
            Op::Ajouter => "+",
            Op::Soustraire => "-",
            Op::Multiplier => "*",
            Op::Diviser => "/",
            Op::DiviserPlancher => "//",
            Op::Modulo => "%",
            Op::Puissance => "**",
        }
    }
}

pub fn operer(op: Op, a: V, b: V) -> Resultat {
    match op {
        Op::Ajouter => ajouter(a, b),
        Op::Soustraire => soustraire(a, b),
        Op::Multiplier => multiplier(a, b),
        Op::Diviser => diviser(a, b),
        Op::DiviserPlancher => diviser_plancher(a, b),
        Op::Modulo => modulo(a, b),
        Op::Puissance => puissance(a, b),
    }
}

fn invalide(op: Op, a: V, b: V) -> String {
    format!("Opération '{}' invalide entre {} et {}", op.symbole(), a.type_nom(), b.type_nom())
}

fn texte(s: String) -> Valeur {
    objets::texte(&s)
}

// ─── Tour des nombres (entiers, réels) ────────────────────────────────────

/// Rang dans la tour : 0 entier, 2 réel (pas de fractions ni de complexes ici).
fn rang(v: V) -> Option<u8> {
    match v {
        V::Entier(_) | V::Grand(_) => Some(0),
        V::Reel(_) => Some(2),
        _ => None,
    }
}

fn grand_de(v: V) -> BigInt {
    match v {
        V::Entier(n) => BigInt::from(n),
        V::Grand(n) => n.clone(),
        V::Bool(b) => BigInt::from(b as i64),
        _ => BigInt::zero(),
    }
}

fn reel_de(v: V) -> f64 {
    match v {
        V::Entier(n) => n as f64,
        V::Grand(n) => grand_vers_reel(n),
        V::Reel(f) => f,
        V::Bool(b) => b as i64 as f64,
        _ => 0.0,
    }
}

fn est_grand(v: V) -> bool {
    matches!(v, V::Grand(_))
}

/// `nombre::operer` ; `None` si l'un des deux n'est pas un nombre.
fn nombres(op: Op, a: V, b: V) -> Option<Resultat> {
    let (ra, rb) = (rang(a)?, rang(b)?);
    Some(if ra.max(rb) == 0 { entiers(op, a, b) } else { reels(op, reel_de(a), reel_de(b)) })
}

fn entiers(op: Op, a: V, b: V) -> Resultat {
    if let (V::Entier(x), V::Entier(y)) = (a, b) {
        let rapide = match op {
            Op::Ajouter => x.checked_add(y),
            Op::Soustraire => x.checked_sub(y),
            Op::Multiplier => x.checked_mul(y),
            Op::Diviser => {
                if y == 0 {
                    return Err("Division par zéro.".into());
                }
                return Ok(valeur::reel(x as f64 / y as f64));
            }
            Op::DiviserPlancher => {
                if y == 0 {
                    return Err("Division entière par zéro.".into());
                }
                x.checked_div_euclid(y).map(|_| Integer::div_floor(&x, &y))
            }
            Op::Modulo => {
                if y == 0 {
                    return Err("Modulo par zéro.".into());
                }
                x.checked_rem_euclid(y).map(|_| x.mod_floor(&y))
            }
            Op::Puissance => {
                if y < 0 {
                    if x == 0 {
                        return Err("Division par zéro (0 à une puissance négative).".into());
                    }
                    return Ok(valeur::reel(reels::puissance(x as f64, y as f64)));
                }
                u32::try_from(y).ok().and_then(|e| x.checked_pow(e))
            }
        };
        if let Some(v) = rapide {
            return Ok(valeur::entier(v));
        }
    }
    let (x, y) = (grand_de(a), grand_de(b));
    Ok(match op {
        Op::Ajouter => objets::grand(x + y),
        Op::Soustraire => objets::grand(x - y),
        Op::Multiplier => objets::grand(x * y),
        Op::Diviser => {
            if y.is_zero() {
                return Err("Division par zéro.".into());
            }
            valeur::reel(rationnel_vers_reel(x, y))
        }
        Op::DiviserPlancher => {
            if y.is_zero() {
                return Err("Division entière par zéro.".into());
            }
            objets::grand(x.div_floor(&y))
        }
        Op::Modulo => {
            if y.is_zero() {
                return Err("Modulo par zéro.".into());
            }
            objets::grand(x.mod_floor(&y))
        }
        Op::Puissance => return puissance_entiere(&x, &y),
    })
}

/// `nombre::puissance_entiere`.
fn puissance_entiere(x: &BigInt, y: &BigInt) -> Resultat {
    if y.is_negative() {
        if x.is_zero() {
            return Err("Division par zéro (0 à une puissance négative).".into());
        }
        return Ok(valeur::reel(reels::puissance(grand_vers_reel(x), grand_vers_reel(y))));
    }
    if x.is_zero() {
        return Ok(valeur::entier(if y.is_zero() { 1 } else { 0 }));
    }
    if x.is_one() {
        return Ok(valeur::entier(1));
    }
    if *x == BigInt::from(-1) {
        return Ok(valeur::entier(if y.is_even() { 1 } else { -1 }));
    }
    let e = y.to_u64().filter(|e| e.saturating_mul(x.bits()) <= BITS_MAX).ok_or_else(|| {
        format!("Puissance trop grande : le résultat dépasserait {} chiffres.", BITS_MAX * 3 / 10)
    })?;
    Ok(objets::grand(num_traits::pow::Pow::pow(x, e)))
}

/// `nombre::rationnel_vers_f64` de la fraction réduite `x / y`.
fn rationnel_vers_reel(x: BigInt, y: BigInt) -> f64 {
    // Comme `BigRational::new` : fraction réduite, dénominateur positif.
    let g = x.gcd(&y);
    let (mut n, mut d) = if g.is_zero() { (x, y) } else { (x / &g, y / &g) };
    if n.is_zero() {
        d = BigInt::one();
    }
    if d.is_negative() {
        n = -n;
        d = -d;
    }
    if let (Some(nf), Some(df)) = (n.to_f64(), d.to_f64()) {
        if nf.is_finite() && df.is_finite() {
            return nf / df;
        }
    }
    let bn = n.bits() as i64;
    let bd = d.bits() as i64;
    let decal = bn - bd - 64;
    let (n, d) = if decal > 0 { (n, d << (decal as usize)) } else { (n << ((-decal) as usize), d) };
    let quotient = (n / d).to_f64().unwrap_or(f64::NAN);
    quotient * 2f64.powi(decal.clamp(-2000, 2000) as i32)
}

fn reels(op: Op, x: f64, y: f64) -> Resultat {
    Ok(valeur::reel(match op {
        Op::Ajouter => x + y,
        Op::Soustraire => x - y,
        Op::Multiplier => x * y,
        Op::Diviser => {
            if y == 0.0 {
                return Err("Division par zéro.".into());
            }
            x / y
        }
        Op::DiviserPlancher => {
            if y == 0.0 {
                return Err("Division entière par zéro.".into());
            }
            let q = (x / y).floor();
            return Ok(if q.abs() < 9.2e18 { valeur::entier(q as i64) } else { valeur::reel(q) });
        }
        Op::Modulo => {
            if y == 0.0 {
                return Err("Modulo par zéro.".into());
            }
            let r = x % y;
            if r != 0.0 && (r < 0.0) != (y < 0.0) { r + y } else { r }
        }
        Op::Puissance => {
            if x == 0.0 && y < 0.0 {
                return Err("Division par zéro (0 à une puissance négative).".into());
            }
            if x < 0.0 && y.fract() != 0.0 && y.is_finite() {
                // L'interpréteur rend un nombre complexe, que les programmes
                // compilés ne connaissent pas encore.
                return Err(format!(
                    "Puissance : {} ** {} est un nombre complexe, pas encore pris en charge par les programmes compilés.",
                    valeur::afficher_reel(x), valeur::afficher_reel(y)));
            }
            reels::puissance(x, y)
        }
    }))
}

// ─── Opérations (Value::add, sub…) ────────────────────────────────────────

pub fn ajouter(a: V, b: V) -> Resultat {
    match (a, b) {
        (V::Entier(x), V::Entier(y)) if x.checked_add(y).is_some() => Ok(valeur::entier(x + y)),
        (V::Reel(x), V::Reel(y)) => Ok(valeur::reel(x + y)),
        (V::Entier(x), V::Reel(y)) => Ok(valeur::reel(x as f64 + y)),
        (V::Reel(x), V::Entier(y)) => Ok(valeur::reel(x + y as f64)),
        (V::Texte(x), V::Texte(y)) => Ok(texte(format!("{x}{y}"))),
        (V::Texte(x), _) => Ok(texte(format!("{x}{}", b.afficher()))),
        (_, V::Texte(y)) => Ok(texte(format!("{}{y}", a.afficher()))),
        (V::Liste(x), V::Liste(y)) => unsafe {
            let mut v = objets::copies(x.elements());
            v.extend(objets::copies(y.elements()));
            Ok(objets::liste(v))
        },
        _ => nombres(Op::Ajouter, a, b).unwrap_or_else(|| Err(invalide(Op::Ajouter, a, b))),
    }
}

pub fn soustraire(a: V, b: V) -> Resultat {
    match (a, b) {
        (V::Entier(x), V::Entier(y)) if x.checked_sub(y).is_some() => Ok(valeur::entier(x - y)),
        (V::Reel(x), V::Reel(y)) => Ok(valeur::reel(x - y)),
        (V::Entier(x), V::Reel(y)) => Ok(valeur::reel(x as f64 - y)),
        (V::Reel(x), V::Entier(y)) => Ok(valeur::reel(x - y as f64)),
        _ => nombres(Op::Soustraire, a, b).unwrap_or_else(|| Err(invalide(Op::Soustraire, a, b))),
    }
}

pub fn multiplier(a: V, b: V) -> Resultat {
    match (a, b) {
        (V::Entier(x), V::Entier(y)) if x.checked_mul(y).is_some() => Ok(valeur::entier(x * y)),
        (V::Reel(x), V::Reel(y)) => Ok(valeur::reel(x * y)),
        (V::Entier(x), V::Reel(y)) => Ok(valeur::reel(x as f64 * y)),
        (V::Reel(x), V::Entier(y)) => Ok(valeur::reel(x * y as f64)),
        (V::Texte(s), V::Entier(n)) | (V::Entier(n), V::Texte(s)) => Ok(texte(s.repeat(n.max(0) as usize))),
        // `liste * n` (pas `n * liste`) : n fois les éléments, rien si n ≤ 0.
        (V::Liste(l), V::Entier(n)) => unsafe {
            let elements = l.elements();
            let mut v = Vec::new();
            for _ in 0..n {
                for e in elements {
                    objets::retenir(*e);
                    v.push(*e);
                }
            }
            Ok(objets::liste(v))
        },
        _ => nombres(Op::Multiplier, a, b).unwrap_or_else(|| Err(invalide(Op::Multiplier, a, b))),
    }
}

pub fn diviser(a: V, b: V) -> Resultat {
    if let Some(r) = nombres(Op::Diviser, a, b) {
        return r;
    }
    let y = b.en_nombre().ok_or("Division: nombre requis")?;
    if y == 0.0 {
        return Err("Division par zéro.".into());
    }
    let x = a.en_nombre().ok_or("Division: nombre requis")?;
    Ok(valeur::reel(x / y))
}

pub fn diviser_plancher(a: V, b: V) -> Resultat {
    if est_grand(a) || est_grand(b) {
        if let Some(r) = nombres(Op::DiviserPlancher, a, b) {
            return r;
        }
    }
    match (a, b) {
        (V::Entier(i64::MIN), V::Entier(-1)) => entiers(Op::DiviserPlancher, a, b),
        (V::Entier(x), V::Entier(y)) => {
            if y == 0 {
                return Err("Division entière par zéro.".into());
            }
            let q = x / y;
            let r = x % y;
            Ok(valeur::entier(if r != 0 && (r < 0) != (y < 0) { q - 1 } else { q }))
        }
        _ => {
            let y = b.en_nombre().ok_or("//: nombre requis")?;
            if y == 0.0 {
                return Err("Division entière par zéro.".into());
            }
            let x = a.en_nombre().ok_or("//: nombre requis")?;
            Ok(valeur::entier((x / y).floor() as i64))
        }
    }
}

pub fn modulo(a: V, b: V) -> Resultat {
    if est_grand(a) || est_grand(b) {
        if let Some(r) = nombres(Op::Modulo, a, b) {
            return r;
        }
    }
    match (a, b) {
        (V::Entier(_), V::Entier(-1)) => Ok(valeur::entier(0)),
        (V::Entier(x), V::Entier(y)) => {
            if y == 0 {
                return Err("Modulo par zéro.".into());
            }
            let r = x % y;
            Ok(valeur::entier(if r != 0 && (r < 0) != (y < 0) { r + y } else { r }))
        }
        _ => {
            let y = b.en_nombre().ok_or("%: nombre requis")?;
            if y == 0.0 {
                return Err("Modulo par zéro.".into());
            }
            let x = a.en_nombre().ok_or("%: nombre requis")?;
            let r = x % y;
            Ok(valeur::reel(if r != 0.0 && (r < 0.0) != (y < 0.0) { r + y } else { r }))
        }
    }
}

pub fn puissance(a: V, b: V) -> Resultat {
    if let Some(r) = nombres(Op::Puissance, a, b) {
        return r;
    }
    let x = a.en_nombre().ok_or("**: nombre requis")?;
    let y = b.en_nombre().ok_or("**: nombre requis")?;
    Ok(valeur::reel(reels::puissance(x, y)))
}

pub fn oppose(a: V) -> Resultat {
    match a {
        V::Entier(n) if n != i64::MIN => Ok(valeur::entier(-n)),
        V::Reel(f) => Ok(valeur::reel(-f)),
        V::Entier(n) => Ok(objets::grand(-BigInt::from(n))),
        V::Grand(n) => Ok(objets::grand(-n.clone())),
        _ => Err(format!("Négation impossible sur {}", a.type_nom())),
    }
}

// ─── Comparaisons (Value::egal, compare_lt) ───────────────────────────────

/// `a == b`. Deux structures circulaires distinctes dont la comparaison ne
/// finirait pas : erreur (voir [`listes::egal`]).
pub fn egal(a: V, b: V) -> Result<bool, String> {
    if est_grand(a) || est_grand(b) {
        if let (Some(ra), Some(rb)) = (rang(a), rang(b)) {
            return Ok(if ra.max(rb) == 0 { grand_de(a) == grand_de(b) } else { reel_de(a) == reel_de(b) });
        }
    }
    match (a, b) {
        (V::Liste(x), V::Liste(y)) => return listes::egal(x, y),
        (V::Dict(x), V::Dict(y)) => return crate::dicts::egal(x, y),
        _ => {}
    }
    Ok(match (a, b) {
        (V::Nul, V::Nul) => true,
        (V::Bool(x), V::Bool(y)) => x == y,
        (V::Entier(x), V::Entier(y)) => x == y,
        (V::Reel(x), V::Reel(y)) => x == y,
        (V::Entier(x), V::Reel(y)) => (x as f64) == y,
        (V::Reel(x), V::Entier(y)) => x == (y as f64),
        (V::Texte(x), V::Texte(y)) => x == y,
        (V::Bool(x), V::Entier(y)) => (x as i64) == y,
        (V::Entier(x), V::Bool(y)) => x == (y as i64),
        // Fonctions : la même, comme dans l'interpréteur.
        (V::Fonction(x), V::Fonction(y)) => x.adresse() == y.adresse(),
        _ => false,
    })
}

/// `a < b`.
pub fn inferieur(a: V, b: V) -> Result<bool, String> {
    if est_grand(a) || est_grand(b) {
        if let (Some(ra), Some(rb)) = (rang(a), rang(b)) {
            return Ok(comparer_nombres(a, ra, b, rb) == Ordering::Less);
        }
    }
    match (a, b) {
        (V::Entier(x), V::Entier(y)) => Ok(x < y),
        (V::Reel(x), V::Reel(y)) => Ok(x < y),
        (V::Entier(x), V::Reel(y)) => Ok((x as f64) < y),
        (V::Reel(x), V::Entier(y)) => Ok(x < (y as f64)),
        (V::Bool(x), V::Bool(y)) => Ok(!x & y),
        (V::Texte(x), V::Texte(y)) => Ok(x < y),
        (V::Liste(x), V::Liste(y)) => listes::inferieur(x, y),
        _ => Err(format!("Comparaison '<' invalide entre {} et {}", a.type_nom(), b.type_nom())),
    }
}

/// `nombre::comparer` pour des entiers (dont au moins un sans limite) et des réels.
fn comparer_nombres(a: V, ra: u8, b: V, rb: u8) -> Ordering {
    if ra.max(rb) == 0 {
        return grand_de(a).cmp(&grand_de(b));
    }
    let (x, y) = (reel_de(a), reel_de(b));
    match (ra, rb, x.is_finite() && y.is_finite()) {
        (0, 2, true) => comparer_exact(&grand_de(a), y),
        (2, 0, true) => comparer_exact(&grand_de(b), x).reverse(),
        _ => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
    }
}

/// Compare exactement un entier et un réel fini.
fn comparer_exact(n: &BigInt, f: f64) -> Ordering {
    if f == 0.0 {
        return match n.sign() {
            Sign::Minus => Ordering::Less,
            Sign::NoSign => Ordering::Equal,
            Sign::Plus => Ordering::Greater,
        };
    }
    // f = (-1)^s × m × 2^e, m entier.
    let bits = f.to_bits();
    let negatif = bits >> 63 != 0;
    let exposant = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1 << 52) - 1);
    let (m, e) = if exposant == 0 { (fraction, -1074) } else { (fraction | (1 << 52), exposant - 1075) };
    let mut m = BigInt::from(m);
    if negatif {
        m = -m;
    }
    if e >= 0 {
        n.cmp(&(m << (e as usize)))
    } else {
        (n << ((-e) as usize)).cmp(&m)
    }
}

/// Comparaison selon le code `fari_abi::comparaison`.
pub fn comparer(code: u64, a: V, b: V) -> Result<bool, String> {
    use fari_abi::comparaison::*;
    match code {
        EGAL => egal(a, b),
        DIFFERENT => egal(a, b).map(|r| !r),
        INFERIEUR => inferieur(a, b),
        SUPERIEUR => inferieur(b, a),
        INFERIEUR_EGAL => inferieur(b, a).map(|r| !r),
        SUPERIEUR_EGAL => inferieur(a, b).map(|r| !r),
        _ => Err(format!("comparaison inconnue ({code})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valeur::vue;

    fn aff(r: Resultat) -> String {
        match r {
            Ok(v) => unsafe {
                let s = vue(v).afficher();
                objets::relacher(v);
                s
            },
            Err(e) => format!("Erreur : {e}"),
        }
    }

    #[test]
    fn entiers_qui_grandissent() {
        assert_eq!(aff(ajouter(V::Entier(i64::MAX), V::Entier(1))), "9223372036854775808");
        assert_eq!(aff(multiplier(V::Entier(1 << 40), V::Entier(1 << 40))), "1208925819614629174706176");
        assert_eq!(aff(puissance(V::Entier(2), V::Entier(100))), "1267650600228229401496703205376");
        assert_eq!(aff(puissance(V::Entier(2), V::Entier(-1))), "0.5");
        assert_eq!(aff(oppose(V::Entier(i64::MIN))), "9223372036854775808");
        assert_eq!(aff(diviser_plancher(V::Entier(i64::MIN), V::Entier(-1))), "9223372036854775808");
    }

    #[test]
    fn textes_et_erreurs() {
        assert_eq!(aff(ajouter(V::Texte("a"), V::Entier(1))), "a1");
        assert_eq!(aff(ajouter(V::Nul, V::Texte("x"))), "nulx");
        assert_eq!(aff(multiplier(V::Texte("ab"), V::Entier(3))), "ababab");
        assert_eq!(aff(ajouter(V::Bool(true), V::Entier(1))), "Erreur : Opération '+' invalide entre bool et entier");
        assert_eq!(aff(diviser(V::Entier(1), V::Entier(0))), "Erreur : Division par zéro.");
        assert_eq!(aff(diviser(V::Texte("6"), V::Entier(4))), "1.5");
        assert_eq!(aff(diviser_plancher(V::Reel(7.5), V::Entier(2))), "3");
        assert_eq!(aff(modulo(V::Entier(-7), V::Entier(3))), "2");
    }

    #[test]
    fn comparaisons() {
        let g = BigInt::from(1) << 70;
        assert!(inferieur(V::Entier(5), V::Grand(&g)).unwrap());
        assert!(inferieur(V::Grand(&g), V::Reel(1e30)).unwrap());
        assert!(!inferieur(V::Grand(&g), V::Reel(1e20)).unwrap());
        assert!(egal(V::Grand(&g), V::Reel(2f64.powi(70))).unwrap());
        assert!(egal(V::Bool(true), V::Entier(1)).unwrap());
        assert!(comparer(fari_abi::comparaison::INFERIEUR_EGAL, V::Reel(1.0), V::Reel(f64::NAN)).unwrap());
        assert_eq!(inferieur(V::Texte("a"), V::Entier(1)).unwrap_err(), "Comparaison '<' invalide entre texte et entier");
    }
}
