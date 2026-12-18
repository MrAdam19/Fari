//! Éléments et nucléides : recherche (symbole, nom, numéro atomique), place
//! dans le tableau périodique, configuration électronique (règle de
//! Klechkowski et ses exceptions), énergie de liaison des noyaux.

pub use super::donnees::{DonneesElement, Nucleide, ELEMENTS, NUCLEIDES};
use crate::science::normaliser;

pub type Element = &'static DonneesElement;

pub fn par_z(z: u32) -> Option<Element> {
    ELEMENTS.get((z as usize).wrapping_sub(1))
}

pub fn par_symbole(s: &str) -> Option<Element> {
    ELEMENTS.iter().find(|e| e.sym == s)
}

/// Symbole exact (« Fe »), nom français ou anglais (« fer », « iron »),
/// numéro atomique (« 26 »), symbole sans majuscule (« fe »).
pub fn trouver(texte: &str) -> Option<Element> {
    let t = texte.trim();
    if let Some(e) = par_symbole(t) {
        return Some(e);
    }
    if let Ok(z) = t.parse::<u32>() {
        return par_z(z);
    }
    let n = normaliser(t);
    ELEMENTS.iter().find(|e| normaliser(e.nom) == n || normaliser(e.nom_en) == n)
        .or_else(|| ELEMENTS.iter().find(|e| e.sym.to_lowercase() == n))
}

/// Noms proches d'un nom inconnu, pour l'aide.
pub fn proposer(texte: &str) -> Option<String> {
    let n = normaliser(texte);
    crate::error::suggest(&n, ELEMENTS.iter().map(|e| e.nom))
}

pub fn periode(z: u8) -> u8 {
    match z {
        1..=2 => 1,
        3..=10 => 2,
        11..=18 => 3,
        19..=36 => 4,
        37..=54 => 5,
        55..=86 => 6,
        _ => 7,
    }
}

/// Lanthanides et actinides après le lanthane et l'actinium : rangées à part.
pub fn ligne_f(z: u8) -> bool {
    (58..=71).contains(&z) || (90..=103).contains(&z)
}

/// Groupe de 1 à 18 ; `None` pour les éléments des rangées du bas (Ce à Lu,
/// Th à Lr), le lanthane et l'actinium étant placés dans le groupe 3.
pub fn groupe(z: u8) -> Option<u8> {
    if ligne_f(z) {
        return None;
    }
    let p = periode(z);
    let k = z - [0u8, 1, 3, 11, 19, 37, 55, 87][p as usize];
    Some(match p {
        1 => if z == 1 { 1 } else { 18 },
        2 | 3 => if k < 2 { k + 1 } else { k + 11 },
        4 | 5 => k + 1,
        _ => if k < 3 { k + 1 } else { k - 13 },
    })
}

pub fn bloc(z: u8) -> char {
    match groupe(z) {
        None => 'f',
        Some(_) if z == 2 => 's',
        Some(1 | 2) => 's',
        Some(3..=12) => 'd',
        Some(_) => 'p',
    }
}

pub fn est_metal(e: &DonneesElement) -> bool {
    e.famille.starts_with("métal") || e.famille == "lanthanide" || e.famille == "actinide"
}

// ─── Configuration électronique ──────────────────────────────────────────

/// Sous-couches dans l'ordre de remplissage (règle de Klechkowski).
const ORDRE: [(u8, u8); 19] = [
    (1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (4, 0), (3, 2), (4, 1), (5, 0), (4, 2),
    (5, 1), (6, 0), (4, 3), (5, 2), (6, 1), (7, 0), (5, 3), (6, 2), (7, 1),
];

/// Atomes dont l'état fondamental s'écarte de la règle (NIST) : électrons
/// déplacés d'une sous-couche (n, l) à une autre.
/// Électrons déplacés : (n, l, nombre ajouté ou retiré).
type Deplacements = &'static [(u8, u8, i8)];

const EXCEPTIONS: &[(u8, Deplacements)] = &[
    (24, &[(4, 0, -1), (3, 2, 1)]),  // Cr : 4s¹ 3d⁵
    (29, &[(4, 0, -1), (3, 2, 1)]),  // Cu : 4s¹ 3d¹⁰
    (41, &[(5, 0, -1), (4, 2, 1)]),  // Nb
    (42, &[(5, 0, -1), (4, 2, 1)]),  // Mo
    (44, &[(5, 0, -1), (4, 2, 1)]),  // Ru
    (45, &[(5, 0, -1), (4, 2, 1)]),  // Rh
    (46, &[(5, 0, -2), (4, 2, 2)]),  // Pd : 4d¹⁰
    (47, &[(5, 0, -1), (4, 2, 1)]),  // Ag
    (57, &[(4, 3, -1), (5, 2, 1)]),  // La
    (58, &[(4, 3, -1), (5, 2, 1)]),  // Ce
    (64, &[(4, 3, -1), (5, 2, 1)]),  // Gd
    (78, &[(6, 0, -1), (5, 2, 1)]),  // Pt
    (79, &[(6, 0, -1), (5, 2, 1)]),  // Au
    (89, &[(5, 3, -1), (6, 2, 1)]),  // Ac
    (90, &[(5, 3, -2), (6, 2, 2)]),  // Th
    (91, &[(5, 3, -1), (6, 2, 1)]),  // Pa
    (92, &[(5, 3, -1), (6, 2, 1)]),  // U
    (93, &[(5, 3, -1), (6, 2, 1)]),  // Np
    (96, &[(5, 3, -1), (6, 2, 1)]),  // Cm
    (103, &[(6, 2, -1), (7, 1, 1)]), // Lr : 7p¹
];

/// Occupation des sous-couches, dans l'ordre de remplissage.
pub type Configuration = Vec<(u8, u8, u8)>;

fn remplir(electrons: u32) -> Configuration {
    let mut reste = electrons;
    let mut c = Vec::new();
    for (n, l) in ORDRE {
        if reste == 0 {
            break;
        }
        let k = reste.min(2 * (2 * l as u32 + 1));
        c.push((n, l, k as u8));
        reste -= k;
    }
    c
}

/// Configuration d'un atome (Z) portant une charge : les cations perdent
/// d'abord les électrons de n le plus grand (4s avant 3d), les anions
/// complètent les sous-couches suivantes.
pub fn configuration(z: u8, charge: i32) -> Result<Configuration, String> {
    let electrons = z as i32 - charge;
    if electrons < 0 {
        return Err(format!("un atome de numéro atomique {z} ne peut pas perdre {charge} électrons"));
    }
    if charge < 0 {
        return Ok(remplir(electrons as u32));
    }
    let mut c = remplir(z as u32);
    if let Some((_, deplaces)) = EXCEPTIONS.iter().find(|(x, _)| *x == z) {
        for &(n, l, d) in *deplaces {
            match c.iter_mut().find(|s| s.0 == n && s.1 == l) {
                Some(s) => s.2 = (s.2 as i8 + d) as u8,
                None => {
                    let pos = ORDRE.iter().position(|o| *o == (n, l)).unwrap_or(0);
                    let i = c.iter().position(|s| ORDRE.iter().position(|o| *o == (s.0, s.1)).unwrap_or(0) > pos).unwrap_or(c.len());
                    c.insert(i, (n, l, d as u8));
                }
            }
        }
        c.retain(|s| s.2 > 0);
    }
    for _ in 0..charge {
        // n le plus grand, puis l le plus grand.
        let i = (0..c.len()).max_by_key(|&i| (c[i].0, c[i].1)).expect("électron à retirer");
        c[i].2 -= 1;
        if c[i].2 == 0 {
            c.remove(i);
        }
    }
    Ok(c)
}

/// Chiffres en exposant (`235` → `²³⁵`, `-2` → `⁻²`).
pub fn exposant(k: i64) -> String {
    k.to_string().chars().map(|c| match c {
        '-' => '⁻',
        d => "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(d.to_digit(10).unwrap_or(0) as usize).unwrap_or(d),
    }).collect()
}

/// Chiffres en indice (`4` → `₄`).
pub fn indice(k: u64) -> String {
    k.to_string().chars().map(|d| "₀₁₂₃₄₅₆₇₈₉".chars().nth(d.to_digit(10).unwrap_or(0) as usize).unwrap_or(d)).collect()
}

fn sous_couche(n: u8, l: u8, k: u8) -> String {
    format!("{n}{}{}", ['s', 'p', 'd', 'f'][l as usize], exposant(k as i64))
}

pub fn ecrire(c: &Configuration) -> String {
    c.iter().map(|&(n, l, k)| sous_couche(n, l, k)).collect::<Vec<_>>().join(" ")
}

const GAZ_NOBLES: [(u32, &str); 6] = [(86, "Rn"), (54, "Xe"), (36, "Kr"), (18, "Ar"), (10, "Ne"), (2, "He")];

/// Forme abrégée : cœur de gaz noble entre crochets (`[Ar] 4s² 3d⁶`). Un
/// atome de gaz noble garde le cœur précédent (`[Ne] 3s² 3p⁶`) ; un ion
/// qui a la structure d'un gaz noble s'écrit `[Ne]`.
pub fn ecrire_abregee(c: &Configuration, neutre: bool) -> String {
    let total: u32 = c.iter().map(|s| s.2 as u32).sum();
    let coeur = GAZ_NOBLES.iter().find(|(z, _)| if neutre { *z < total } else { *z <= total });
    let Some(&(zc, sym)) = coeur else { return ecrire(c) };
    let interne = remplir(zc);
    let reste: Configuration = c.iter().filter(|s| !interne.iter().any(|i| i.0 == s.0 && i.1 == s.1 && i.2 == s.2)).copied().collect();
    if reste.is_empty() {
        format!("[{sym}]")
    } else {
        format!("[{sym}] {}", ecrire(&reste))
    }
}

/// Électrons de la couche externe (n le plus grand) : (n, nombre).
pub fn couche_externe(c: &Configuration) -> (u8, u32) {
    let n = c.iter().map(|s| s.0).max().unwrap_or(0);
    (n, c.iter().filter(|s| s.0 == n).map(|s| s.2 as u32).sum())
}

/// Électrons de valence : couche externe pour les blocs s et p ; ns + (n−1)d
/// pour le bloc d ; ns + (n−1)d + (n−2)f pour le bloc f.
pub fn electrons_valence(z: u8) -> u32 {
    let c = configuration(z, 0).unwrap_or_default();
    let (n, externe) = couche_externe(&c);
    let en_plus = |nn: u8, l: u8| c.iter().filter(|s| s.0 == nn && s.1 == l).map(|s| s.2 as u32).sum::<u32>();
    match bloc(z) {
        'd' => externe + en_plus(n - 1, 2),
        'f' => externe + en_plus(n - 1, 2) + en_plus(n.saturating_sub(2), 3),
        _ => externe,
    }
}

// ─── Nucléides ───────────────────────────────────────────────────────────

pub fn nucleide(z: u8, a: u16) -> Option<&'static Nucleide> {
    NUCLEIDES.binary_search_by_key(&(z, a), |n| (n.z, n.a)).ok().map(|i| &NUCLEIDES[i])
}

pub fn isotopes(z: u8) -> &'static [Nucleide] {
    let debut = NUCLEIDES.partition_point(|n| n.z < z);
    let fin = NUCLEIDES.partition_point(|n| n.z <= z);
    &NUCLEIDES[debut..fin]
}

/// Masse du neutron (u), CODATA 2022.
pub const MASSE_NEUTRON_U: f64 = 1.00866491606;
/// Énergie d'une unité de masse atomique (MeV), CODATA 2022.
pub const MEV_PAR_U: f64 = 931.49410372;

/// Énergie de liaison du noyau (MeV) : défaut de masse × c², calculé avec
/// les masses atomiques (les électrons se compensent avec ceux de ¹H).
pub fn energie_liaison(n: &Nucleide) -> f64 {
    let h = nucleide(1, 1).map_or(1.00782503223, |h| h.masse);
    let neutrons = n.a as f64 - n.z as f64;
    (n.z as f64 * h + neutrons * MASSE_NEUTRON_U - n.masse) * MEV_PAR_U
}

/// « C-14 », « C14 », « 14C », « ¹⁴C », « carbone 14 », « uranium-235 »,
/// « D » (deutérium), « T » (tritium).
pub fn lire_nucleide(texte: &str) -> Option<(Element, u16)> {
    let t: String = texte.trim().chars().map(|c| match "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|x| x == c) {
        Some(i) => char::from(b'0' + i as u8),
        None => c,
    }).collect();
    let t = t.trim();
    match t {
        "D" | "deuterium" | "deutérium" => return Some((par_z(1)?, 2)),
        "T" | "tritium" => return Some((par_z(1)?, 3)),
        _ => {}
    }
    // Nombre devant (« 14C ») ou derrière (« C-14 », « carbone 14 »).
    let chiffres_debut: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !chiffres_debut.is_empty() {
        let reste = t[chiffres_debut.len()..].trim_start_matches(['-', ' ']);
        return Some((trouver(reste)?, chiffres_debut.parse().ok()?));
    }
    let chiffres_fin: String = t.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
    if chiffres_fin.is_empty() {
        return None;
    }
    let nom = t[..t.len() - chiffres_fin.len()].trim_end_matches(['-', ' ']);
    Some((trouver(nom)?, chiffres_fin.parse().ok()?))
}

/// « ¹⁴C » : nombre de masse en exposant devant le symbole.
pub fn nom_nucleide(z: u8, a: u16) -> String {
    let sym = par_z(z as u32).map_or("?", |e| e.sym);
    format!("{}{sym}", exposant(a as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tableau() {
        let g = |s: &str| groupe(par_symbole(s).unwrap().z);
        assert_eq!((g("H"), g("He"), g("B"), g("Ne"), g("K"), g("Kr")), (Some(1), Some(18), Some(13), Some(18), Some(1), Some(18)));
        assert_eq!((g("La"), g("Ce"), g("Lu"), g("Hf"), g("Au"), g("Rn"), g("Ac"), g("Rf"), g("Og")), (Some(3), None, None, Some(4), Some(11), Some(18), Some(3), Some(4), Some(18)));
        assert_eq!((bloc(2), bloc(26), bloc(17), bloc(64)), ('s', 'd', 'p', 'f'));
        assert_eq!(trouver("fer").unwrap().sym, "Fe");
        assert_eq!(trouver("Iron").unwrap().sym, "Fe");
        assert_eq!(trouver("26").unwrap().sym, "Fe");
        assert_eq!(trouver("Hélium").unwrap().z, 2);
        assert_eq!(trouver("co").unwrap().sym, "Co");
    }

    #[test]
    fn configurations() {
        let c = |z: u8, q: i32| ecrire(&configuration(z, q).unwrap());
        let a = |z: u8, q: i32| ecrire_abregee(&configuration(z, q).unwrap(), q == 0);
        assert_eq!(c(26, 0), "1s² 2s² 2p⁶ 3s² 3p⁶ 4s² 3d⁶");
        assert_eq!(a(26, 0), "[Ar] 4s² 3d⁶");
        assert_eq!(a(24, 0), "[Ar] 4s¹ 3d⁵");
        assert_eq!(a(29, 0), "[Ar] 4s¹ 3d¹⁰");
        assert_eq!(a(46, 0), "[Kr] 4d¹⁰");
        assert_eq!(a(18, 0), "[Ne] 3s² 3p⁶");
        assert_eq!(a(26, 2), "[Ar] 3d⁶");
        assert_eq!(a(26, 3), "[Ar] 3d⁵");
        assert_eq!(a(11, 1), "[Ne]");
        assert_eq!(a(8, -2), "[Ne]");
        assert_eq!(a(17, -1), "[Ar]");
        assert_eq!(a(103, 0), "[Rn] 7s² 5f¹⁴ 7p¹");
        assert_eq!(a(90, 0), "[Rn] 7s² 6d²");
        assert_eq!(a(64, 0), "[Xe] 6s² 4f⁷ 5d¹");
        assert_eq!(c(1, 0), "1s¹");
        assert_eq!(electrons_valence(8), 6);
        assert_eq!(electrons_valence(26), 8);
        assert_eq!(electrons_valence(17), 7);
        assert!(configuration(2, 3).is_err());
    }

    #[test]
    fn nucleides() {
        let fe = nucleide(26, 56).unwrap();
        // ≈ 492,25 MeV, soit 8,79 MeV par nucléon.
        assert!((energie_liaison(fe) - 492.25).abs() < 0.01, "{}", energie_liaison(fe));
        assert_eq!(isotopes(6).iter().filter(|n| n.abondance >= 0.0).count(), 2);
        assert_eq!(lire_nucleide("C-14").map(|(e, a)| (e.z, a)), Some((6, 14)));
        assert_eq!(lire_nucleide("¹⁴C").map(|(e, a)| (e.z, a)), Some((6, 14)));
        assert_eq!(lire_nucleide("uranium 235").map(|(e, a)| (e.z, a)), Some((92, 235)));
        assert_eq!(lire_nucleide("D").map(|(e, a)| (e.z, a)), Some((1, 2)));
        assert_eq!(nom_nucleide(92, 235), "²³⁵U");
    }
}
