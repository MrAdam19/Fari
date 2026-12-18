//! SMILES (« Simplified Molecular Input Line Entry System ») : formule
//! brute et charge d'une molécule écrite en SMILES (`CCO` : éthanol,
//! `c1ccccc1` : benzène, `CC(=O)O` : acide éthanoïque, `[NH4+]`). Les
//! hydrogènes implicites suivent les valences usuelles ; la stéréochimie
//! (`@`, `/`, `\`) est lue puis ignorée.

use std::collections::BTreeMap;

use super::element;
use super::formule::{self, Atome, Formule};

struct Atome_ {
    z: u8,
    a: u16,
    aromatique: bool,
    /// Hydrogènes écrits entre crochets (`None` : implicites).
    h: Option<u32>,
    charge: i32,
    liaisons: u32,
    aromatiques: u32,
}

fn valences(z: u8) -> &'static [u32] {
    match z {
        5 => &[3],
        6 => &[4],
        7 | 15 => &[3, 5],
        8 => &[2],
        16 => &[2, 4, 6],
        9 | 17 | 35 | 53 => &[1],
        _ => &[],
    }
}

pub fn lire(texte: &str) -> Result<Formule, String> {
    let t: Vec<char> = texte.trim().chars().collect();
    if t.is_empty() {
        return Err("SMILES vide".into());
    }
    let mut atomes: Vec<Atome_> = Vec::new();
    let mut pile: Vec<Option<usize>> = Vec::new();
    let mut precedent: Option<usize> = None;
    let mut ordre_lien: Option<u32> = None;
    let mut cycles: BTreeMap<u32, (usize, Option<u32>)> = BTreeMap::new();
    let mut i = 0;
    let lier = |atomes: &mut Vec<Atome_>, a: usize, b: usize, ordre: Option<u32>| {
        let arom = ordre.is_none() && atomes[a].aromatique && atomes[b].aromatique;
        let o = ordre.unwrap_or(1);
        for x in [a, b] {
            atomes[x].liaisons += o;
            if arom {
                atomes[x].aromatiques += 1;
            }
        }
    };
    while i < t.len() {
        let c = t[i];
        match c {
            '(' => {
                pile.push(precedent);
                i += 1;
            }
            ')' => {
                precedent = pile.pop().ok_or_else(|| format!("SMILES « {texte} » : « ) » sans « ( »"))?;
                i += 1;
            }
            '-' | '=' | '#' | '$' | ':' | '/' | '\\' => {
                ordre_lien = match c {
                    '=' => Some(2),
                    '#' => Some(3),
                    '$' => Some(4),
                    ':' => None,
                    _ => Some(1),
                };
                if c == '/' || c == '\\' {
                    ordre_lien = None;
                }
                i += 1;
            }
            '.' => {
                precedent = None;
                i += 1;
            }
            '0'..='9' | '%' => {
                let n = if c == '%' {
                    let s: String = t.get(i + 1..i + 3).unwrap_or(&[]).iter().collect();
                    i += 3;
                    s.parse::<u32>().map_err(|_| format!("SMILES « {texte} » : numéro de cycle après %"))?
                } else {
                    i += 1;
                    c.to_digit(10).unwrap_or(0)
                };
                let p = precedent.ok_or_else(|| format!("SMILES « {texte} » : numéro de cycle sans atome"))?;
                match cycles.remove(&n) {
                    Some((q, o)) => lier(&mut atomes, p, q, ordre_lien.or(o)),
                    None => {
                        cycles.insert(n, (p, ordre_lien));
                    }
                }
                ordre_lien = None;
            }
            '[' => {
                let fin = t[i..].iter().position(|&x| x == ']').ok_or_else(|| format!("SMILES « {texte} » : « ] » manquant"))? + i;
                let dedans: String = t[i + 1..fin].iter().collect();
                let at = crochet(&dedans).map_err(|e| format!("SMILES « {texte} » : {e}"))?;
                atomes.push(at);
                let n = atomes.len() - 1;
                if let Some(p) = precedent {
                    lier(&mut atomes, p, n, ordre_lien);
                }
                precedent = Some(n);
                ordre_lien = None;
                i = fin + 1;
            }
            c if c.is_alphabetic() => {
                // Sous-ensemble organique : B C N O P S F Cl Br I, b c n o p s.
                let (sym, long) = if c == 'C' && t.get(i + 1) == Some(&'l') {
                    ("Cl", 2)
                } else if c == 'B' && t.get(i + 1) == Some(&'r') {
                    ("Br", 2)
                } else {
                    match c {
                        'B' => ("B", 1), 'C' => ("C", 1), 'N' => ("N", 1), 'O' => ("O", 1), 'P' => ("P", 1), 'S' => ("S", 1),
                        'F' => ("F", 1), 'I' => ("I", 1), 'b' => ("b", 1), 'c' => ("c", 1), 'n' => ("n", 1), 'o' => ("o", 1),
                        'p' => ("p", 1), 's' => ("s", 1),
                        _ => return Err(format!("SMILES « {texte} » : « {c} » hors du sous-ensemble organique (écrivez [{c}…])")),
                    }
                };
                let aromatique = sym.chars().all(char::is_lowercase);
                let maj = if aromatique { sym.to_uppercase() } else { sym.to_string() };
                let z = element::par_symbole(&maj).ok_or("élément")?.z;
                atomes.push(Atome_ { z, a: 0, aromatique, h: None, charge: 0, liaisons: 0, aromatiques: 0 });
                let n = atomes.len() - 1;
                if let Some(p) = precedent {
                    lier(&mut atomes, p, n, ordre_lien);
                }
                precedent = Some(n);
                ordre_lien = None;
                i += long;
            }
            c if c.is_whitespace() => break,
            c => return Err(format!("SMILES « {texte} » : « {c} » inattendu")),
        }
    }
    if !pile.is_empty() {
        return Err(format!("SMILES « {texte} » : « ( » non fermée"));
    }
    if let Some(n) = cycles.keys().next() {
        return Err(format!("SMILES « {texte} » : cycle {n} non fermé"));
    }
    let mut compo: BTreeMap<Atome, i64> = BTreeMap::new();
    let mut charge = 0;
    for a in &atomes {
        *compo.entry((a.z, a.a)).or_insert(0) += 1;
        charge += a.charge;
        let h = match a.h {
            Some(h) => h,
            // Atome aromatique : sa plus petite valence, moins ses liaisons
            // et l'électron mis en commun dans le cycle.
            None if a.aromatique => match valences(a.z).first() {
                Some(&v) if a.liaisons < v => v.saturating_sub(a.liaisons + u32::from(a.aromatiques > 0)),
                _ => 0,
            },
            None => valences(a.z).iter().find(|&&v| v >= a.liaisons).map_or(0, |v| v - a.liaisons),
        };
        if h > 0 {
            *compo.entry((1, 0)).or_insert(0) += h as i64;
        }
    }
    let mut f = Formule { atomes: compo, charge, etat: None, ecriture: String::new() };
    f.ecriture = f.brute();
    Ok(f)
}

/// `[13CH4]`, `[NH4+]`, `[O-]`, `[Fe+2]`, `[nH]`, `[C@@H]`.
fn crochet(s: &str) -> Result<Atome_, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut a: u16 = 0;
    while i < c.len() && c[i].is_ascii_digit() {
        a = a * 10 + c[i].to_digit(10).unwrap_or(0) as u16;
        i += 1;
    }
    let debut = i;
    if i < c.len() && c[i].is_alphabetic() {
        i += 1;
        if i < c.len() && c[i].is_lowercase() && c[debut].is_uppercase() {
            let deux: String = c[debut..=i].iter().collect();
            if element::par_symbole(&deux).is_some() {
                i += 1;
            }
        }
    }
    let sym: String = c[debut..i].iter().collect();
    let aromatique = sym.chars().next().is_some_and(char::is_lowercase);
    let maj: String = if aromatique { sym[..1].to_uppercase() + &sym[1..] } else { sym.clone() };
    let z = element::par_symbole(&maj).ok_or_else(|| format!("élément « {sym} » inconnu"))?.z;
    while i < c.len() && c[i] == '@' {
        i += 1;
    }
    let mut h = 0;
    if i < c.len() && c[i] == 'H' {
        i += 1;
        h = 1;
        let mut n = String::new();
        while i < c.len() && c[i].is_ascii_digit() {
            n.push(c[i]);
            i += 1;
        }
        if !n.is_empty() {
            h = n.parse().unwrap_or(1);
        }
    }
    let mut charge = 0;
    while i < c.len() && (c[i] == '+' || c[i] == '-') {
        let s = if c[i] == '+' { 1 } else { -1 };
        i += 1;
        let mut n = String::new();
        while i < c.len() && c[i].is_ascii_digit() {
            n.push(c[i]);
            i += 1;
        }
        charge += s * if n.is_empty() { 1 } else { n.parse::<i32>().unwrap_or(1) };
    }
    if i < c.len() && c[i] == ':' {
        i = c.len();
    }
    if i != c.len() {
        return Err(format!("« [{s}] » illisible"));
    }
    if a > 0 && element::nucleide(z, a).is_none() {
        return Err(format!("le nucléide {}{} n'existe pas", formule::symbole((z, a)), ""));
    }
    Ok(Atome_ { z, a, aromatique, h: Some(h), charge, liaisons: 0, aromatiques: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(s: &str) -> String {
        lire(s).unwrap_or_else(|e| panic!("{s} : {e}")).brute()
    }

    #[test]
    fn formules() {
        assert_eq!(b("CCO"), "C₂H₆O");
        assert_eq!(b("c1ccccc1"), "C₆H₆");
        assert_eq!(b("CC(=O)O"), "C₂H₄O₂");
        assert_eq!(b("CC(=O)Oc1ccccc1C(=O)O"), "C₉H₈O₄");
        assert_eq!(b("Cn1cnc2c1c(=O)n(C)c(=O)n2C"), "C₈H₁₀N₄O₂");
        assert_eq!(b("[NH4+]"), "H₄N⁺");
        assert_eq!(b("[Na+].[Cl-]"), "ClNa");
        assert_eq!(b("C#N"), "CHN");
        assert_eq!(b("c1ccncc1"), "C₅H₅N");
        assert_eq!(b("c1cc[nH]c1"), "C₄H₅N");
        assert_eq!(b("O=C=O"), "CO₂");
        assert_eq!(b("C1CCCCC1"), "C₆H₁₂");
        assert_eq!(b("[13CH4]"), "¹³CH₄");
        assert_eq!(b("OS(=O)(=O)O"), "H₂O₄S");
        assert!(lire("C(C").is_err());
        assert!(lire("C1CC").is_err());
    }
}
