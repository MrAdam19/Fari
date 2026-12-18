//! Oxydoréduction : couples et potentiels standard, demi-équations (milieu
//! acide ou basique), équations d'oxydoréduction, piles, formule de Nernst,
//! nombres d'oxydation.

use std::sync::OnceLock;

use num_traits::{One, Signed, ToPrimitive, Zero};

use super::formule::{self, Etat, Formule};
use super::reaction::{self, Coef, Fleche, Reaction, Terme};
use super::tables::POTENTIELS;
use super::thermo::R;

/// Constante de Faraday (C/mol), exacte depuis 2019.
pub const F: f64 = 96_485.332_123_310_02;

fn table() -> &'static Vec<(Reaction, f64)> {
    static T: OnceLock<Vec<(Reaction, f64)>> = OnceLock::new();
    T.get_or_init(|| POTENTIELS.iter().filter_map(|(t, e)| reaction::lire(t).ok().map(|r| (r, *e))).collect())
}

#[derive(Clone, Debug)]
pub struct Couple {
    pub ox: Formule,
    pub red: Formule,
    /// Demi-équation « ox + n e⁻ (+ H⁺…) = red (+ H₂O…) ».
    pub demi: Reaction,
    pub n: i64,
    /// Potentiel standard (V), s'il est connu.
    pub e0: Option<f64>,
    pub basique: bool,
}

impl Couple {
    pub fn nom(&self) -> String {
        format!("{}/{}", self.ox.ecriture, self.red.ecriture)
    }
}

/// « Cu2+/Cu », « MnO4-/Mn2+ » → (oxydant, réducteur).
pub fn lire_couple(t: &str) -> Result<(Formule, Formule), String> {
    let (a, b) = t.split_once('/').ok_or_else(|| format!("« {t} » : couple attendu sous la forme « oxydant/réducteur », par exemple « Cu2+/Cu »"))?;
    Ok((formule::lire(a.trim())?, formule::lire(b.trim())?))
}

fn compatible(f: &Formule, cherche: &Formule) -> bool {
    f.meme_espece(cherche) && (cherche.etat.is_none() || f.etat == cherche.etat || f.etat.is_none() && cherche.etat == Some(Etat::Aqueux))
}

fn contient_oh(r: &Reaction) -> bool {
    let oh = formule::lire("OH^-").expect("OH-");
    r.termes().any(|t| t.espece.meme_espece(&oh))
}

fn electrons(r: &Reaction) -> Coef {
    r.reactifs.iter().filter(|t| t.espece.est_electron()).map(|t| t.coef).sum::<Coef>() - r.produits.iter().filter(|t| t.espece.est_electron()).map(|t| t.coef).sum::<Coef>()
}

/// Couple : demi-équation et potentiel de la table, sinon demi-équation
/// construite (potentiel inconnu).
pub fn couple(ox: &Formule, red: &Formule, basique: bool) -> Result<Couple, String> {
    let trouve = table().iter().filter(|(r, _)| {
        r.reactifs.iter().any(|t| compatible(&t.espece, ox)) && r.produits.iter().any(|t| compatible(&t.espece, red))
    });
    let candidats: Vec<&(Reaction, f64)> = trouve.collect();
    let acide: Option<&(Reaction, f64)> = candidats.iter().copied().find(|(r, _)| !contient_oh(r)).or_else(|| candidats.first().copied());
    let base: Option<&(Reaction, f64)> = candidats.iter().copied().find(|(r, _)| contient_oh(r));
    let ox_ = |r: &Reaction| r.reactifs.iter().find(|t| compatible(&t.espece, ox)).map(|t| t.espece.clone()).unwrap_or_else(|| ox.clone());
    let red_ = |r: &Reaction| r.produits.iter().find(|t| compatible(&t.espece, red)).map(|t| t.espece.clone()).unwrap_or_else(|| red.clone());
    let fait = |(r, e): &(Reaction, f64), basique: bool| Couple {
        ox: ox_(r), red: red_(r), demi: r.clone(), n: electrons(r).to_integer(), e0: Some(*e), basique,
    };
    if !basique {
        if let Some(x) = acide.filter(|(r, _)| !contient_oh(r)) {
            return Ok(fait(x, false));
        }
    } else if let Some(x) = base {
        return Ok(fait(x, true));
    }
    // Construite : ox, red, eau, H⁺ (ou OH⁻), électrons.
    let demi = construire(ox, red, basique)?;
    let n = electrons(&demi).to_integer();
    // Potentiel en milieu basique déduit de celui en milieu acide :
    // E°b = E°a − (RT·ln 10 / F)·(m/n)·pKe, m = nombre de H⁺.
    let e0 = match (basique, acide) {
        (true, Some((ra, ea))) if !contient_oh(ra) => {
            let h = formule::lire("H^+").expect("H+");
            let m: f64 = ra.reactifs.iter().filter(|t| t.espece.meme_espece(&h)).map(|t| t.coef.to_f64().unwrap_or(0.0)).sum::<f64>()
                - ra.produits.iter().filter(|t| t.espece.meme_espece(&h)).map(|t| t.coef.to_f64().unwrap_or(0.0)).sum::<f64>();
            let ne = electrons(ra).to_f64().unwrap_or(1.0);
            Some(ea - R * 298.15 * std::f64::consts::LN_10 / F * m / ne * 14.0)
        }
        _ => None,
    };
    Ok(Couple { ox: ox.clone(), red: red.clone(), demi, n, e0, basique })
}

/// Demi-équation équilibrée avec l'eau, H⁺ (ou OH⁻) et les électrons.
pub fn construire(ox: &Formule, red: &Formule, basique: bool) -> Result<Reaction, String> {
    let eau = formule::lire("H2O")?;
    let ion = formule::lire(if basique { "OH^-" } else { "H^+" })?;
    let especes = vec![ox.clone(), red.clone(), eau, ion, Formule::electron()];
    let r = reaction::equation_libre(&especes, Fleche::Egal)
        .map_err(|_| format!("pas de demi-équation entre {} et {}", ox.afficher(), red.afficher()))?;
    let e = electrons(&r);
    if !r.produits.iter().any(|t| t.espece == *red) || e.is_zero() {
        return Err(format!("{} et {} ne forment pas un couple oxydant/réducteur", ox.afficher(), red.afficher()));
    }
    if e.is_negative() {
        return Err(format!("dans « {}/{} », l'oxydant s'écrit en premier : « {}/{} »", ox.ecriture, red.ecriture, red.ecriture, ox.ecriture));
    }
    Ok(r)
}

/// Divise tous les coefficients par leur PGCD (et chasse les fractions).
pub fn simplifier(r: &Reaction) -> Reaction {
    let coefs: Vec<Coef> = r.termes().map(|t| t.coef).collect();
    let ppcm = coefs.iter().fold(1i64, |a, c| num_integer::lcm(a, *c.denom()));
    let ent: Vec<i64> = coefs.iter().map(|c| (c * Coef::from_integer(ppcm)).to_integer()).collect();
    let g = ent.iter().fold(0i64, |a, &b| num_integer::gcd(a, b)).max(1);
    r.multiplier(Coef::new(ppcm, g))
}

/// Équation d'oxydoréduction entre deux couples : l'oxydant du couple de
/// plus haut potentiel réagit sur le réducteur de l'autre (sans potentiels
/// connus : l'oxydant du premier couple sur le réducteur du second).
pub fn equation(c1: &Couple, c2: &Couple) -> Result<(Reaction, bool), String> {
    let premier_oxydant = match (c1.e0, c2.e0) {
        (Some(a), Some(b)) => a >= b,
        _ => true,
    };
    let (o, r) = if premier_oxydant { (c1, c2) } else { (c2, c1) };
    let (no, nr) = (Coef::from_integer(o.n), Coef::from_integer(r.n));
    let tout = reaction::combiner(&[(nr, &o.demi), (-no, &r.demi)]);
    let mut eq = simplifier(&tout);
    eq.fleche = Fleche::Simple;
    if eq.termes().any(|t| t.espece.est_electron()) {
        return Err("les électrons ne se compensent pas".into());
    }
    Ok((eq, premier_oxydant))
}

/// Facteur RT·ln(10)/F à la température T (≈ 0,0592 V à 25 °C).
pub fn pente(t: f64) -> f64 {
    R * t * std::f64::consts::LN_10 / F
}

/// Potentiel de Nernst : E = E° − (RT/nF)·ln Q, Q = Π a(réducteur côté)^ν /
/// Π a(oxydant côté)^ν, sans les électrons, l'eau ni les solides et
/// liquides purs. `activite` donne l'activité d'une espèce (concentration en
/// mol/L, pression en bar).
pub fn nernst(c: &Couple, t: f64, activite: &dyn Fn(&Formule) -> Result<Option<f64>, String>) -> Result<f64, String> {
    let e0 = c.e0.ok_or_else(|| format!("potentiel standard du couple {} inconnu", c.nom()))?;
    let mut ln_q = 0.0;
    for (k, f) in c.demi.signes() {
        if f.est_electron() || f.etat == Some(Etat::Solide) || f.etat == Some(Etat::Liquide) || f.cle() == "H2O" {
            continue;
        }
        let Some(a) = activite(f)? else { continue };
        if a <= 0.0 {
            return Err(format!("activité de {} nulle ou négative", f.afficher()));
        }
        ln_q += k.to_f64().unwrap_or(0.0) * a.ln();
    }
    Ok(e0 - R * t / (c.n as f64 * F) * ln_q)
}

// ─── Nombres d'oxydation ─────────────────────────────────────────────────

/// Nombre d'oxydation (moyen) de chaque élément, par les règles usuelles :
/// F −1 ; alcalins +1 ; alcalino-terreux +2 ; H +1 (−1 dans un hydrure
/// métallique) ; O −2 ; halogènes −1 ; puis l'élément restant par la
/// charge totale.
pub fn nombres_oxydation(f: &Formule) -> Result<Vec<(u8, Coef)>, String> {
    let pe = f.par_element();
    if pe.is_empty() {
        return Err("pas d'atomes".into());
    }
    let mut connus: Vec<(u8, Coef)> = Vec::new();
    let mut inconnus: Vec<u8> = pe.keys().copied().collect();
    let charge = Coef::from_integer(f.charge as i64);
    let metal = |z: u8| super::element::par_z(z as u32).is_some_and(super::element::est_metal);
    let non_metaux_autres_que_h = pe.keys().any(|&z| z != 1 && !metal(z));
    let poser = |connus: &mut Vec<(u8, Coef)>, inconnus: &mut Vec<u8>, z: u8, n: i64| {
        if inconnus.len() > 1 {
            if let Some(i) = inconnus.iter().position(|&x| x == z) {
                inconnus.remove(i);
                connus.push((z, Coef::from_integer(n)));
            }
        }
    };
    // Cyanure : C +2, N −3.
    if pe.get(&6) == pe.get(&7) && pe.contains_key(&6) && !pe.contains_key(&8) && !pe.contains_key(&16) {
        poser(&mut connus, &mut inconnus, 7, -3);
        poser(&mut connus, &mut inconnus, 6, 2);
    }
    poser(&mut connus, &mut inconnus, 9, -1);
    for z in [3u8, 11, 19, 37, 55, 87] {
        poser(&mut connus, &mut inconnus, z, 1);
    }
    for z in [4u8, 12, 20, 38, 56, 88] {
        poser(&mut connus, &mut inconnus, z, 2);
    }
    poser(&mut connus, &mut inconnus, 1, if non_metaux_autres_que_h { 1 } else { -1 });
    poser(&mut connus, &mut inconnus, 8, -2);
    for z in [17u8, 35, 53] {
        poser(&mut connus, &mut inconnus, z, -1);
    }
    // Ensuite : le plus électronégatif prend son nombre le plus négatif.
    while inconnus.len() > 1 {
        let z = *inconnus.iter().max_by(|a, b| {
            let x = super::element::par_z(**a as u32).and_then(|e| e.electronegativite).unwrap_or(0.0);
            let y = super::element::par_z(**b as u32).and_then(|e| e.electronegativite).unwrap_or(0.0);
            x.total_cmp(&y)
        }).ok_or("élément")?;
        let e = super::element::par_z(z as u32).ok_or("élément")?;
        let n = e.oxydation.iter().copied().min().unwrap_or(0).min(0) as i64;
        if n == 0 {
            return Err(format!("nombres d'oxydation de {} : les règles simples ne suffisent pas", f.afficher()));
        }
        poser(&mut connus, &mut inconnus, z, n);
    }
    let reste: Coef = charge - connus.iter().map(|(z, n)| *n * Coef::from_integer(pe[z])).sum::<Coef>();
    if let Some(&z) = inconnus.first() {
        connus.push((z, reste / Coef::from_integer(pe[&z])));
    } else if !reste.is_zero() {
        return Err(format!("nombres d'oxydation de {} incohérents", f.afficher()));
    }
    if connus.iter().any(|(_, n)| n.abs() > Coef::from_integer(8)) {
        return Err(format!("nombres d'oxydation de {} : les règles simples ne suffisent pas", f.afficher()));
    }
    let ordre: Vec<u8> = pe.keys().copied().collect();
    connus.sort_by_key(|(z, _)| ordre.iter().position(|x| x == z));
    Ok(connus)
}

/// Écriture d'un nombre d'oxydation : `+7`, `-2`, `+8/3`, `0`.
pub fn texte_no(n: Coef) -> String {
    let s = if n.is_positive() { "+" } else { "" };
    if n.is_integer() {
        format!("{s}{}", n.numer())
    } else {
        format!("{s}{}/{}", n.numer(), n.denom())
    }
}

/// Chiffres romains (pour les noms) : 3 → « III ».
pub fn romain(n: i64) -> String {
    let n = n.unsigned_abs() as usize;
    ["0", "I", "II", "III", "IV", "V", "VI", "VII", "VIII"].get(n).map(|s| s.to_string()).unwrap_or_else(|| n.to_string())
}

pub fn terme(coef: i64, espece: Formule) -> Terme {
    Terme { coef: Coef::from_integer(coef), espece, ecrit: true }
}

pub fn un() -> Coef {
    Coef::one()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(t: &str) -> Couple {
        let (o, r) = lire_couple(t).unwrap();
        couple(&o, &r, false).unwrap_or_else(|e| panic!("{t} : {e}"))
    }

    #[test]
    fn couples() {
        let x = c("Cu2+/Cu");
        assert_eq!((x.n, x.e0), (2, Some(0.337)));
        let x = c("MnO4-/Mn2+");
        assert_eq!(x.demi.afficher(), "MnO₄⁻ + 8 H⁺ + 5 e⁻ = Mn²⁺ + 4 H₂O");
        // Construite : SO4 2-/SO2
        let (o, r) = lire_couple("SO42-/SO2").unwrap();
        let x = construire(&o, &r, false).unwrap();
        assert_eq!(x.afficher(), "SO₄²⁻ + 4 H⁺ + 2 e⁻ = SO₂ + 2 H₂O");
        let x = construire(&o, &r, true).unwrap();
        assert_eq!(x.afficher(), "SO₄²⁻ + 2 H₂O + 2 e⁻ = SO₂ + 4 OH⁻");
        let (o, r) = lire_couple("Cu/Cu2+").unwrap();
        assert!(construire(&o, &r, false).unwrap_err().contains("l'oxydant s'écrit en premier"));
    }

    #[test]
    fn equations() {
        let (eq, _) = equation(&c("MnO4-/Mn2+"), &c("Fe3+/Fe2+")).unwrap();
        assert_eq!(eq.afficher(), "MnO₄⁻ + 8 H⁺ + 5 Fe²⁺ → Mn²⁺ + 4 H₂O + 5 Fe³⁺");
        let (eq, premier) = equation(&c("Zn2+/Zn"), &c("Cu2+/Cu")).unwrap();
        assert!(!premier);
        assert_eq!(eq.afficher(), "Cu²⁺ + Zn(s) → Cu(s) + Zn²⁺");
    }

    #[test]
    fn nernst_cuivre() {
        let x = c("Cu2+/Cu");
        let e = nernst(&x, 298.15, &|_| Ok(Some(0.01))).unwrap();
        assert!((e - (0.337 - 0.05916 / 2.0 * 2.0)).abs() < 1e-3, "{e}");
    }

    #[test]
    fn oxydation() {
        let no = |t: &str| nombres_oxydation(&formule::lire(t).unwrap()).unwrap().into_iter().map(|(z, n)| format!("{}{}", super::super::element::par_z(z as u32).unwrap().sym, texte_no(n))).collect::<Vec<_>>().join(" ");
        assert_eq!(no("KMnO4"), "O-2 K+1 Mn+7");
        assert_eq!(no("H2O2"), "H+1 O-1");
        assert_eq!(no("Cr2O72-"), "O-2 Cr+6");
        assert_eq!(no("Fe3O4"), "O-2 Fe+8/3");
        assert_eq!(no("NaH"), "H-1 Na+1");
        assert_eq!(no("OF2"), "O+2 F-1");
        assert_eq!(no("C2H5OH"), "H+1 C-2 O-2");
        assert_eq!(no("K4[Fe(CN)6]"), "C+2 N-3 K+1 Fe+2");
        assert_eq!(no("NH4+"), "H+1 N-3");
        assert_eq!(no("SO42-"), "O-2 S+6");
    }
}
