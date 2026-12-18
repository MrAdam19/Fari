//! Thermochimie : enthalpies standard de formation, entropies molaires,
//! grandeurs de réaction (loi de Hess), réaction de formation, enthalpie
//! libre et constante d'équilibre (approximation d'Ellingham : ΔrH° et
//! ΔrS° indépendants de la température).

use std::sync::OnceLock;

use num_traits::ToPrimitive;

use super::formule::{self, Etat, Formule};
use super::reaction::{Coef, Fleche, Reaction, Terme};
use super::tables::{Thermo, THERMO};
use crate::science::grandeur::{self, Grandeur};
use crate::science::unite::{self, Unite};

fn index() -> &'static Vec<(Formule, usize)> {
    static I: OnceLock<Vec<(Formule, usize)>> = OnceLock::new();
    I.get_or_init(|| THERMO.iter().enumerate().filter_map(|(i, t)| formule::lire(t.formule).ok().map(|f| (f, i))).collect())
}

/// Sources d'incertitude propres à chaque donnée de la table.
fn source(i: usize, entropie: bool) -> u64 {
    (1u64 << 60) + 2 * i as u64 + entropie as u64
}

/// Donnée d'une espèce : son état s'il est écrit, sinon l'état habituel à
/// 25 °C (état de référence d'un élément ; ions dissous).
pub fn chercher(f: &Formule) -> Result<(usize, &'static Thermo), String> {
    let candidats: Vec<(usize, &'static Thermo)> = index().iter().filter(|(x, _)| x.meme_espece(f)).map(|(_, i)| (*i, &THERMO[*i])).collect();
    if candidats.is_empty() {
        return Err(format!("pas de données thermodynamiques pour {}", f.afficher()));
    }
    let choix = match f.etat {
        Some(e) => candidats.iter().find(|(_, t)| t.etat == e.abrev()),
        None => candidats.iter().find(|(_, t)| t.defaut).or(candidats.first()),
    };
    choix.copied().ok_or_else(|| {
        let etats: Vec<String> = candidats.iter().map(|(_, t)| format!("({})", t.etat)).collect();
        format!("pas de données pour {} ; états connus : {}", f.afficher(), etats.join(", "))
    })
}

pub fn etat_de(t: &Thermo) -> Etat {
    Etat::lire(t.etat).unwrap_or(Etat::Solide)
}

fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

pub fn enthalpie_formation(f: &Formule, avec_inc: bool) -> Result<Grandeur, String> {
    let (i, t) = chercher(f)?;
    let mut g = Grandeur::new(t.dh.0, u("kJ/mol"));
    if avec_inc && t.dh.1 > 0.0 {
        g.inc = vec![(source(i, false), t.dh.1)];
    }
    Ok(g)
}

pub fn entropie(f: &Formule, avec_inc: bool) -> Result<Grandeur, String> {
    let (i, t) = chercher(f)?;
    let (s, us) = t.s.ok_or_else(|| format!("entropie molaire standard de {}({}) inconnue", f.ecriture, t.etat))?;
    let mut g = Grandeur::new(s, u("J/(K·mol)"));
    if avec_inc && us > 0.0 {
        g.inc = vec![(source(i, true), us)];
    }
    Ok(g)
}

/// Somme Σ νᵢ·Xᵢ (produits +, réactifs −).
fn somme(r: &Reaction, x: impl Fn(&Formule) -> Result<Grandeur, String>, unite_zero: &str) -> Result<Grandeur, String> {
    if r.termes().any(|t| t.espece.est_electron()) {
        return Err("une demi-équation (avec des électrons) n'a pas de grandeurs de réaction : combinez deux demi-équations".into());
    }
    let mut total = Grandeur::new(0.0, u(unite_zero));
    for (c, f) in r.signes() {
        let k = c.to_f64().unwrap_or(0.0);
        let terme = grandeur::multiplier(&x(f)?, &Grandeur::nombre(k))?;
        total = grandeur::ajouter(&total, &terme, 1.0)?;
    }
    Ok(total)
}

/// Enthalpie standard de réaction ΔrH° (kJ/mol).
pub fn enthalpie_reaction(r: &Reaction, inc: bool) -> Result<Grandeur, String> {
    somme(r, |f| enthalpie_formation(f, inc), "kJ/mol")
}

/// Entropie standard de réaction ΔrS° (J/(K·mol)).
pub fn entropie_reaction(r: &Reaction, inc: bool) -> Result<Grandeur, String> {
    somme(r, |f| entropie(f, inc), "J/(K·mol)")
}

/// ΔrG°(T) = ΔrH° − T·ΔrS° (kJ/mol).
pub fn enthalpie_libre_reaction(r: &Reaction, t: &Grandeur, inc: bool) -> Result<Grandeur, String> {
    let dh = enthalpie_reaction(r, inc)?;
    let ds = entropie_reaction(r, inc)?;
    let tds = grandeur::multiplier(t, &ds)?.convertir(&u("kJ/mol"))?;
    grandeur::ajouter(&dh, &tds, -1.0)
}

/// K°(T) = exp(−ΔrG°/(R·T)).
pub fn constante_equilibre(r: &Reaction, t: &Grandeur, inc: bool) -> Result<Grandeur, String> {
    let dg = enthalpie_libre_reaction(r, t, inc)?;
    let rt = grandeur::multiplier(&Grandeur::new(R, u("J/(K·mol)")), t)?;
    let x = grandeur::diviser(&dg, &rt)?;
    grandeur::fonction(&x, |x| (-x).exp(), |x| -(-x).exp())
}

/// Constante des gaz parfaits (J/(K·mol)), exacte depuis 2019.
pub const R: f64 = 8.314_462_618_153_24;

/// Réaction de formation : éléments dans leur état de référence → 1 mol
/// de l'espèce (`H2 + 1/2 O2 → H2O(l)`).
pub fn reaction_formation(f: &Formule) -> Result<Reaction, String> {
    if f.charge != 0 || f.est_electron() {
        return Err(format!("{} : réaction de formation d'un ion non définie (convention : celle de H⁺(aq) est nulle)", f.afficher()));
    }
    let (_, t) = chercher(f)?;
    let espece = f.avec_etat(Some(etat_de(t)));
    let mut reactifs = Vec::new();
    // Ordre de Hill : C, H, puis les autres par ordre alphabétique.
    let mut elements: Vec<(u8, i64)> = f.par_element().into_iter().collect();
    let a_carbone = elements.iter().any(|e| e.0 == 6);
    elements.sort_by_key(|(z, _)| {
        let s = super::element::par_z(*z as u32).map_or("", |e| e.sym);
        (if a_carbone && *z == 6 { 0 } else if a_carbone && *z == 1 { 1 } else { 2 }, s)
    });
    for (z, n) in elements {
        let e = super::element::par_z(z as u32).ok_or("élément inconnu")?;
        let diatomique = matches!(z, 1 | 7 | 8 | 9 | 17 | 35 | 53);
        let (texte, k) = if diatomique { (format!("{}2", e.sym), Coef::new(n, 2)) } else { (e.sym.to_string(), Coef::from_integer(n)) };
        let x = formule::lire(&texte)?;
        let (_, tx) = chercher(&x).map_err(|_| format!("état de référence de {} inconnu", e.sym))?;
        reactifs.push(Terme { coef: k, espece: x.avec_etat(Some(etat_de(tx))), ecrit: true });
    }
    Ok(Reaction { reactifs, produits: vec![Terme { coef: Coef::from_integer(1), espece, ecrit: true }], fleche: Fleche::Simple })
}

/// Toutes les espèces d'une réaction reçoivent leur état (écrit ou habituel).
pub fn avec_etats(r: &Reaction) -> Reaction {
    let fixe = |t: &Terme| {
        let mut t = t.clone();
        if t.espece.etat.is_none() && !t.espece.est_electron() {
            if let Ok((_, x)) = chercher(&t.espece) {
                t.espece.etat = Some(etat_de(x));
            }
        }
        t
    };
    Reaction { reactifs: r.reactifs.iter().map(fixe).collect(), produits: r.produits.iter().map(fixe).collect(), fleche: r.fleche }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::science::chimie::reaction;

    fn r(t: &str) -> Reaction {
        reaction::lire(t).unwrap()
    }

    #[test]
    fn hess() {
        let dh = enthalpie_reaction(&r("CH4 + 2 O2 -> CO2 + 2 H2O"), false).unwrap();
        // −393,51 − 2×285,83 + 74,87 = −890,30 kJ/mol
        assert!((dh.v + 890.30).abs() < 0.01, "{}", dh.v);
        let dh = enthalpie_reaction(&r("CH4 + 2 O2 -> CO2 + 2 H2O(g)"), false).unwrap();
        assert!((dh.v + 802.29).abs() < 0.01, "{}", dh.v);
        let dh = enthalpie_reaction(&r("H2 + 1/2 O2 -> H2O"), true).unwrap();
        assert!((dh.v + 285.83).abs() < 1e-9 && (dh.u() - 0.04).abs() < 1e-9);
        let ds = entropie_reaction(&r("H2 + 1/2 O2 -> H2O"), false).unwrap();
        assert!((ds.v + 163.306).abs() < 0.01, "{}", ds.v);
    }

    #[test]
    fn formation() {
        let f = formule::lire("H2O").unwrap();
        assert_eq!(reaction_formation(&f).unwrap().afficher(), "H₂(g) + 1/2 O₂(g) → H₂O(l)");
        let f = formule::lire("CaCO3").unwrap();
        assert_eq!(reaction_formation(&f).unwrap().afficher(), "C(s) + Ca(s) + 3/2 O₂(g) → CaCO₃(s)");
        // ΔfG°(H2O, l) = −237,14 kJ/mol
        let g = enthalpie_libre_reaction(&reaction_formation(&formule::lire("H2O").unwrap()).unwrap(), &Grandeur::new(298.15, u("K")), false).unwrap();
        assert!((g.v + 237.14).abs() < 0.01, "{}", g.v);
    }
}
