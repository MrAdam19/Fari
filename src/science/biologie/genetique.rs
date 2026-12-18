//! Génétique mendélienne : croisements (gènes indépendants, dominance par
//! la majuscule, codominance, gènes portés par le chromosome X),
//! échiquier de croisement, équilibre de Hardy-Weinberg.

use std::collections::BTreeMap;

/// Allèle : lettre (la majuscule domine), ou chromosome sexuel (`X^A`, `Y`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Allele(pub String);

/// Génotype : un couple d'allèles par gène ; le gène lié à l'X a la clé
/// `X`.
#[derive(Clone, Debug, PartialEq)]
pub struct Genotype {
    pub genes: Vec<(String, [Allele; 2])>,
}

fn cle_lettre(c: char) -> String {
    c.to_lowercase().collect()
}

/// « AaBb », « Aa Bb », « X^A X^a Bb », « XᴬY ».
pub fn lire(t: &str) -> Result<Genotype, String> {
    let s: String = t.chars().filter(|c| !c.is_whitespace() && *c != '/' && *c != ';').collect();
    let mut genes: BTreeMap<String, Vec<Allele>> = BTreeMap::new();
    let mut ordre: Vec<String> = Vec::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let (cle, allele) = if c[i] == 'X' && (c.get(i + 1) == Some(&'^') || c.get(i + 1).is_some_and(|x| "ᴬᵃᴮᵇᴰᵈᴱᵉᴳᵍᴴʰᴵⁱᴶʲᴷᵏᴸˡᴹᵐᴺⁿᴼᵒᴾᵖᴿʳᵀᵗᵁᵘⱽᵛᵂʷ".contains(*x))) {
            // X^A ou Xᴬ
            let (a, saut) = if c[i + 1] == '^' { (c.get(i + 2).copied().ok_or("allèle manquant après X^")?, 3) } else { (exposant_vers_lettre(c[i + 1]), 2) };
            i += saut;
            ("X".to_string(), Allele(format!("X^{a}")))
        } else if c[i] == 'Y' && genes.contains_key("X") || c[i] == 'Y' && s.contains("X^") || c[i] == 'Y' && s.chars().any(|x| "ᴬᵃᴮᵇ".contains(x)) {
            i += 1;
            ("X".to_string(), Allele("Y".into()))
        } else if c[i].is_alphabetic() {
            let k = cle_lettre(c[i]);
            i += 1;
            (k, Allele(c[i - 1].to_string()))
        } else {
            return Err(format!("« {t} » : « {} » inattendu", c[i]));
        };
        if !ordre.contains(&cle) {
            ordre.push(cle.clone());
        }
        genes.entry(cle).or_default().push(allele);
    }
    let mut v = Vec::new();
    for k in ordre {
        let a = &genes[&k];
        if a.len() != 2 {
            return Err(format!("« {t} » : le gène {k} doit avoir deux allèles, pas {}", a.len()));
        }
        v.push((k, [a[0].clone(), a[1].clone()]));
    }
    if v.is_empty() {
        return Err("génotype vide".into());
    }
    Ok(Genotype { genes: v })
}

fn exposant_vers_lettre(c: char) -> char {
    let e = "ᴬᵃᴮᵇᴰᵈᴱᵉᴳᵍᴴʰᴵⁱᴶʲᴷᵏᴸˡᴹᵐᴺⁿᴼᵒᴾᵖᴿʳᵀᵗᵁᵘⱽᵛᵂʷ";
    let l = "AaBbDdEeGgHhIiJjKkLlMmNnOoPpRrTtUuVvWw";
    e.chars().position(|x| x == c).and_then(|i| l.chars().nth(i)).unwrap_or(c)
}

fn rang(a: &Allele) -> (u8, String) {
    // Dominant (majuscule) d'abord, X avant Y.
    let s = &a.0;
    let lettre = s.chars().last().unwrap_or(' ');
    (if s == "Y" { 2 } else if lettre.is_uppercase() { 0 } else { 1 }, s.clone())
}

fn ecrire_paire(p: &[Allele; 2]) -> String {
    let mut v = [p[0].clone(), p[1].clone()];
    v.sort_by_key(rang);
    format!("{}{}", v[0].0, v[1].0)
}

pub fn ecrire(g: &Genotype) -> String {
    g.genes.iter().map(|(_, p)| ecrire_paire(p)).collect::<Vec<_>>().join("")
}

/// Gamètes équiprobables (gènes indépendants).
pub fn gametes(g: &Genotype) -> Vec<Vec<Allele>> {
    let mut v: Vec<Vec<Allele>> = vec![Vec::new()];
    for (_, p) in &g.genes {
        let mut w = Vec::new();
        for prefixe in &v {
            for a in p {
                let mut x = prefixe.clone();
                x.push(a.clone());
                w.push(x);
            }
        }
        v = w;
    }
    v
}

pub fn ecrire_gamete(g: &[Allele]) -> String {
    g.iter().map(|a| a.0.clone()).collect()
}

/// Phénotype : `[A]` si un allèle dominant est présent, `[a]` sinon ;
/// codominance : les deux allèles (`[AB]`) ; gène lié à l'X : sexe et
/// allèle(s) exprimé(s).
pub fn phenotype(genes: &[(String, [Allele; 2])], codominants: &[String]) -> String {
    let mut parts = Vec::new();
    for (k, p) in genes {
        if k == "X" {
            let y = p.iter().any(|a| a.0 == "Y");
            let alleles: Vec<char> = p.iter().filter(|a| a.0 != "Y").map(|a| a.0.chars().last().unwrap_or('?')).collect();
            let exprime = if alleles.iter().any(|c| c.is_uppercase()) {
                alleles.iter().find(|c| c.is_uppercase()).copied()
            } else {
                alleles.first().copied()
            };
            parts.push(format!("{} [{}]", if y { "♂" } else { "♀" }, exprime.unwrap_or('?')));
            continue;
        }
        let lettres: Vec<char> = p.iter().map(|a| a.0.chars().last().unwrap_or('?')).collect();
        if codominants.contains(k) {
            let mut l = lettres.clone();
            l.sort();
            l.dedup();
            parts.push(format!("[{}]", l.iter().collect::<String>()));
        } else if let Some(d) = lettres.iter().find(|c| c.is_uppercase()) {
            parts.push(format!("[{d}]"));
        } else {
            parts.push(format!("[{}]", lettres[0]));
        }
    }
    parts.join(" ")
}

pub struct Resultat {
    pub genotypes: Vec<(String, f64)>,
    pub phenotypes: Vec<(String, f64)>,
    pub gametes_1: Vec<String>,
    pub gametes_2: Vec<String>,
}

pub fn croiser(g1: &Genotype, g2: &Genotype, codominants: &[String]) -> Result<Resultat, String> {
    let k1: Vec<&String> = g1.genes.iter().map(|g| &g.0).collect();
    let k2: Vec<&String> = g2.genes.iter().map(|g| &g.0).collect();
    if k1 != k2 {
        return Err("les deux parents doivent porter les mêmes gènes, dans le même ordre".into());
    }
    let (ga, gb) = (gametes(g1), gametes(g2));
    let total = (ga.len() * gb.len()) as f64;
    let mut genos: Vec<(String, f64)> = Vec::new();
    let mut phenos: Vec<(String, f64)> = Vec::new();
    for a in &ga {
        for b in &gb {
            let genes: Vec<(String, [Allele; 2])> = g1.genes.iter().enumerate().map(|(i, (k, _))| (k.clone(), [a[i].clone(), b[i].clone()])).collect();
            if genes.iter().any(|(k, p)| k == "X" && p.iter().all(|x| x.0 == "Y")) {
                return Err("deux chromosomes Y : un des parents doit être une femelle (XX)".into());
            }
            let g = ecrire(&Genotype { genes: genes.clone() });
            let ph = phenotype(&genes, codominants);
            match genos.iter_mut().find(|x| x.0 == g) {
                Some(x) => x.1 += 1.0,
                None => genos.push((g, 1.0)),
            }
            match phenos.iter_mut().find(|x| x.0 == ph) {
                Some(x) => x.1 += 1.0,
                None => phenos.push((ph, 1.0)),
            }
        }
    }
    for x in genos.iter_mut().chain(phenos.iter_mut()) {
        x.1 /= total;
    }
    genos.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    phenos.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let uniques = |v: Vec<Vec<Allele>>| {
        let mut s: Vec<String> = v.iter().map(|g| ecrire_gamete(g)).collect();
        s.dedup();
        let mut u: Vec<String> = Vec::new();
        for x in s {
            if !u.contains(&x) {
                u.push(x);
            }
        }
        u
    };
    Ok(Resultat { genotypes: genos, phenotypes: phenos, gametes_1: uniques(ga), gametes_2: uniques(gb) })
}

/// Plus petits entiers dans les mêmes rapports (`9:3:3:1`).
pub fn rapport(v: &[f64]) -> String {
    let min = v.iter().cloned().fold(f64::INFINITY, f64::min);
    for k in 1..=64 {
        let r: Vec<f64> = v.iter().map(|x| x / min * k as f64).collect();
        if r.iter().all(|x| (x - x.round()).abs() < 1e-9) {
            return r.iter().map(|x| format!("{}", x.round() as i64)).collect::<Vec<_>>().join(":");
        }
    }
    v.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(":")
}

/// Échiquier de croisement en texte.
pub fn echiquier(g1: &Genotype, g2: &Genotype) -> String {
    let ga: Vec<String> = gametes(g1).iter().map(|g| ecrire_gamete(g)).collect();
    let gb: Vec<Vec<Allele>> = gametes(g2);
    let ga_al = gametes(g1);
    let mut lignes: Vec<Vec<String>> = Vec::new();
    let mut entete = vec!["♀ \\ ♂".to_string()];
    entete.extend(gb.iter().map(|g| ecrire_gamete(g)));
    lignes.push(entete);
    for (i, a) in ga_al.iter().enumerate() {
        let mut l = vec![ga[i].clone()];
        for b in &gb {
            let genes: Vec<(String, [Allele; 2])> = g1.genes.iter().enumerate().map(|(k, (c, _))| (c.clone(), [a[k].clone(), b[k].clone()])).collect();
            l.push(ecrire(&Genotype { genes }));
        }
        lignes.push(l);
    }
    let n = lignes[0].len();
    let largeurs: Vec<usize> = (0..n).map(|j| lignes.iter().map(|l| l[j].chars().count()).max().unwrap_or(0)).collect();
    lignes.iter().map(|l| l.iter().enumerate().map(|(j, c)| format!("{c}{}", " ".repeat(largeurs[j] - c.chars().count()))).collect::<Vec<_>>().join(" │ ").trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pheno(r: &Resultat) -> Vec<f64> {
        r.phenotypes.iter().map(|p| p.1).collect()
    }

    #[test]
    fn monohybride() {
        let r = croiser(&lire("Aa").unwrap(), &lire("Aa").unwrap(), &[]).unwrap();
        assert_eq!(r.genotypes.iter().map(|g| (g.0.as_str(), g.1)).collect::<Vec<_>>(), vec![("Aa", 0.5), ("AA", 0.25), ("aa", 0.25)]);
        assert_eq!(rapport(&pheno(&r)), "3:1");
    }

    #[test]
    fn dihybride() {
        let r = croiser(&lire("AaBb").unwrap(), &lire("AaBb").unwrap(), &[]).unwrap();
        assert_eq!(rapport(&pheno(&r)), "9:3:3:1");
        assert_eq!(r.phenotypes[0].0, "[A] [B]");
        let r = croiser(&lire("AaBb").unwrap(), &lire("aabb").unwrap(), &[]).unwrap();
        assert_eq!(rapport(&pheno(&r)), "1:1:1:1");
    }

    #[test]
    fn codominance_et_x() {
        let r = croiser(&lire("Rr").unwrap(), &lire("Rr").unwrap(), &["r".into()]).unwrap();
        assert_eq!(rapport(&pheno(&r)), "2:1:1");
        let r = croiser(&lire("X^A X^a").unwrap(), &lire("X^a Y").unwrap(), &[]).unwrap();
        assert_eq!(r.phenotypes.len(), 4);
        assert!(r.phenotypes.iter().all(|p| (p.1 - 0.25).abs() < 1e-12));
        assert!(lire("Aab").is_err());
    }

    #[test]
    fn tableau() {
        let t = echiquier(&lire("Aa").unwrap(), &lire("Aa").unwrap());
        assert!(t.contains("AA") && t.contains("aa"), "{t}");
    }
}
