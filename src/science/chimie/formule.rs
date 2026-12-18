//! Formules chimiques : lecture (`H2SO4`, `Ca(OH)2`, `CuSO4·5H2O`,
//! `[Fe(CN)6]3-`, `SO4^2-`, `Fe³⁺`, `D2O`, `¹³CO2`, `H2O(l)`), affichage
//! (`H₂SO₄`), composition, masse molaire, formule brute (notation de Hill).
//!
//! Charges écrites sans `^` : `Fe3+`, `Cu2+`, `S2-` (un seul élément : le
//! chiffre est la charge) ; `NH4+`, `NO3-`, `MnO4-` (plusieurs éléments : un
//! chiffre seul est un indice, la charge vaut 1) ; `SO42-`, `PO43-`,
//! `Cr2O72-` (deux chiffres ou plus : le dernier est la charge). `Fe+3`,
//! `SO4-2`, `SO4^2-`, `SO4 2-`, `SO₄²⁻` lèvent toute ambiguïté.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::element::{self, exposant, indice};

/// Atome : (Z, A) ; A = 0 pour l'élément de composition isotopique
/// naturelle, sinon un nucléide précis (`D` = (1, 2), `¹³C` = (6, 13)).
pub type Atome = (u8, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Etat {
    Solide,
    Liquide,
    Gaz,
    Aqueux,
}

impl Etat {
    pub fn abrev(self) -> &'static str {
        match self {
            Etat::Solide => "s",
            Etat::Liquide => "l",
            Etat::Gaz => "g",
            Etat::Aqueux => "aq",
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            Etat::Solide => "solide",
            Etat::Liquide => "liquide",
            Etat::Gaz => "gaz",
            Etat::Aqueux => "dissous dans l'eau",
        }
    }

    pub fn lire(s: &str) -> Option<Etat> {
        Some(match crate::science::normaliser(s).as_str() {
            "s" | "cr" | "sol" | "solide" | "c" => Etat::Solide,
            "l" | "liq" | "liquide" => Etat::Liquide,
            "g" | "gaz" | "v" | "vap" | "vapeur" => Etat::Gaz,
            "aq" | "aqueux" | "aqueuse" | "dissous" => Etat::Aqueux,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Formule {
    pub atomes: BTreeMap<Atome, i64>,
    pub charge: i32,
    pub etat: Option<Etat>,
    /// Écriture affichée, sans l'état : `H₂SO₄`, `CuSO₄·5H₂O`, `SO₄²⁻`.
    pub ecriture: String,
}

impl PartialEq for Formule {
    fn eq(&self, o: &Formule) -> bool {
        self.atomes == o.atomes && self.charge == o.charge && self.etat == o.etat
    }
}

impl Formule {
    pub fn electron() -> Formule {
        Formule { atomes: BTreeMap::new(), charge: -1, etat: None, ecriture: "e⁻".into() }
    }

    pub fn est_electron(&self) -> bool {
        self.atomes.is_empty() && self.charge == -1
    }

    /// Même espèce, quel que soit son état.
    pub fn meme_espece(&self, o: &Formule) -> bool {
        self.atomes == o.atomes && self.charge == o.charge
    }

    /// Écriture avec l'état : `H₂O(l)`, `Na⁺(aq)`.
    pub fn afficher(&self) -> String {
        match self.etat {
            Some(e) => format!("{}({})", self.ecriture, e.abrev()),
            None => self.ecriture.clone(),
        }
    }

    pub fn avec_etat(&self, etat: Option<Etat>) -> Formule {
        Formule { etat, ..self.clone() }
    }

    /// Nombre d'atomes de chaque élément, isotopes confondus.
    pub fn par_element(&self) -> BTreeMap<u8, i64> {
        let mut m = BTreeMap::new();
        for (&(z, _), &k) in &self.atomes {
            *m.entry(z).or_insert(0) += k;
        }
        m
    }

    pub fn nombre_atomes(&self) -> i64 {
        self.atomes.values().sum()
    }

    pub fn contient(&self, z: u8) -> bool {
        self.atomes.keys().any(|a| a.0 == z)
    }

    /// Électrons de l'espèce : somme des Z moins la charge.
    pub fn electrons(&self) -> i64 {
        self.atomes.iter().map(|(a, k)| a.0 as i64 * k).sum::<i64>() - self.charge as i64
    }

    /// Clé de recherche dans les tables : formule de Hill en ASCII, puis la
    /// charge (`H2O`, `SO4-2`, `Na+1`).
    pub fn cle(&self) -> String {
        let mut s = hill(self, false);
        if self.charge != 0 {
            let _ = write!(s, "{:+}", self.charge);
        }
        s
    }

    /// Formule brute (Hill) : C, puis H, puis les autres par ordre
    /// alphabétique ; sans carbone, tout par ordre alphabétique.
    pub fn brute(&self) -> String {
        let mut s = hill(self, true);
        s.push_str(&texte_charge(self.charge));
        s
    }

    /// Formule semblable dont les indices sont divisés par leur PGCD
    /// (`C6H12O6` → `CH2O`).
    pub fn empirique(&self) -> Formule {
        let g = self.atomes.values().fold(0i64, |a, &b| num_integer::gcd(a, b)).max(1);
        let atomes: BTreeMap<Atome, i64> = self.atomes.iter().map(|(&a, &k)| (a, k / g)).collect();
        let mut f = Formule { atomes, charge: 0, etat: None, ecriture: String::new() };
        f.ecriture = hill(&f, true);
        f
    }
}

/// Symbole d'un atome : `Fe`, `D`, `T`, `¹³C`.
pub fn symbole(a: Atome) -> String {
    let sym = element::par_z(a.0 as u32).map_or("?", |e| e.sym);
    match a {
        (1, 2) => "D".into(),
        (1, 3) => "T".into(),
        (_, 0) => sym.into(),
        (_, m) => format!("{}{sym}", exposant(m as i64)),
    }
}

fn hill(f: &Formule, joli: bool) -> String {
    let a_carbone = f.atomes.keys().any(|a| a.0 == 6);
    let mut cles: Vec<&Atome> = f.atomes.keys().collect();
    let rang = |a: &Atome| -> (u8, String, u16) {
        let s = element::par_z(a.0 as u32).map_or("?", |e| e.sym).to_string();
        let r = if a_carbone && a.0 == 6 { 0 } else if a_carbone && a.0 == 1 { 1 } else { 2 };
        (r, s, a.1)
    };
    cles.sort_by_key(|a| rang(a));
    let mut s = String::new();
    for a in cles {
        let k = f.atomes[a];
        if joli {
            s.push_str(&symbole(*a));
            if k != 1 {
                s.push_str(&indice(k as u64));
            }
        } else {
            match a {
                (1, 2) => s.push('D'),
                (1, 3) => s.push('T'),
                (z, 0) => s.push_str(element::par_z(*z as u32).map_or("?", |e| e.sym)),
                (z, m) => {
                    let _ = write!(s, "[{m}{}]", element::par_z(*z as u32).map_or("?", |e| e.sym));
                }
            }
            if k != 1 {
                let _ = write!(s, "{k}");
            }
        }
    }
    s
}

/// `+` → `⁺`, `-2` → `²⁻`.
pub fn texte_charge(q: i32) -> String {
    match q {
        0 => String::new(),
        1 => "⁺".into(),
        -1 => "⁻".into(),
        q if q > 0 => format!("{}⁺", exposant(q as i64)),
        q => format!("{}⁻", exposant(-q as i64)),
    }
}

// ─── Lecture ─────────────────────────────────────────────────────────────

const EXPOSANTS: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";
const INDICES: &str = "₀₁₂₃₄₅₆₇₈₉";

fn chiffre_exposant(c: char) -> Option<u32> {
    EXPOSANTS.chars().position(|x| x == c).map(|i| i as u32)
}

fn chiffre_indice(c: char) -> Option<u32> {
    INDICES.chars().position(|x| x == c).map(|i| i as u32)
}

/// Sépare l'état final : `H2O(l)` → (`H2O`, liquide). Une parenthèse finale
/// qui n'est pas un état (`Ca(OH)2`, `Fe(OH)3`) reste dans la formule.
pub fn separer_etat(t: &str) -> (&str, Option<Etat>) {
    let t = t.trim();
    if let Some(debut) = t.strip_suffix(')').and_then(|r| r.rfind('(')) {
        let dedans = &t[debut + 1..t.len() - 1];
        if !dedans.is_empty() && dedans.chars().all(|c| c.is_lowercase() || c == ' ') {
            if let Some(e) = Etat::lire(dedans) {
                return (t[..debut].trim_end(), Some(e));
            }
        }
    }
    // H2O_{(l)}, H2O_(l)
    for (suffixe, e) in [("_(s)", Etat::Solide), ("_(l)", Etat::Liquide), ("_(g)", Etat::Gaz), ("_(aq)", Etat::Aqueux)] {
        if let Some(r) = t.strip_suffix(suffixe) {
            return (r, Some(e));
        }
    }
    (t, None)
}

fn est_electron(t: &str) -> bool {
    matches!(t, "e" | "e-" | "e⁻" | "e^-" | "é" | "electron" | "électron" | "e−")
}

/// Signe de charge : `+`, `-`, `−` (moins typographique), `⁺`, `⁻`.
fn signe(c: char) -> Option<i32> {
    match c {
        '+' | '⁺' => Some(1),
        '-' | '−' | '⁻' | '–' => Some(-1),
        _ => None,
    }
}

/// Charge écrite seule : `2-`, `-2`, `+`, `3+`, `++`, `²⁻`, `{2-}`.
fn lire_charge(t: &str) -> Option<i32> {
    let t = t.trim().trim_start_matches('{').trim_end_matches('}').trim();
    if t.is_empty() {
        return None;
    }
    let chiffres: String = t.chars().filter_map(|c| c.to_digit(10).or_else(|| chiffre_exposant(c))).map(|d| char::from_digit(d, 10).unwrap_or('0')).collect();
    let signes: Vec<i32> = t.chars().filter_map(signe).collect();
    let autres = t.chars().any(|c| !(c.is_ascii_digit() || chiffre_exposant(c).is_some() || signe(c).is_some()));
    if autres || signes.is_empty() {
        return None;
    }
    let s = signes[0];
    if signes.iter().any(|&x| x != s) {
        return None;
    }
    if chiffres.is_empty() {
        return Some(s * signes.len() as i32);
    }
    if signes.len() > 1 {
        return None;
    }
    chiffres.parse::<i32>().ok().map(|n| s * n)
}

/// Sépare la charge du reste : (corps, charge).
fn separer_charge(t: &str) -> Result<(String, i32), String> {
    // SO4^2-, Fe^{3+}
    if let Some(p) = t.rfind('^') {
        let q = lire_charge(&t[p + 1..]).ok_or_else(|| format!("« {} » : charge illisible", &t[p + 1..]))?;
        return Ok((t[..p].to_string(), q));
    }
    // SO4 2-
    if let Some(p) = t.rfind(' ') {
        if let Some(q) = lire_charge(&t[p + 1..]) {
            return Ok((t[..p].trim_end().to_string(), q));
        }
    }
    // SO₄²⁻, Fe³⁺, NH₄⁺ : exposants à la fin.
    let fin_exposants: String = t.chars().rev().take_while(|&c| chiffre_exposant(c).is_some() || c == '⁺' || c == '⁻').collect::<Vec<_>>().into_iter().rev().collect();
    if !fin_exposants.is_empty() && fin_exposants.chars().any(|c| c == '⁺' || c == '⁻') {
        let q = lire_charge(&fin_exposants).ok_or_else(|| format!("« {t} » : charge illisible"))?;
        return Ok((t[..t.len() - fin_exposants.len()].to_string(), q));
    }
    // {2-} à la fin
    if t.ends_with('}') {
        if let Some(p) = t.rfind('{') {
            let q = lire_charge(&t[p..]).ok_or_else(|| format!("« {t} » : charge illisible"))?;
            return Ok((t[..p].to_string(), q));
        }
    }
    let car: Vec<char> = t.chars().collect();
    let n = car.len();
    // Signes finaux : Fe+++, Na+, Cl-, SO4--
    let nb_signes = car.iter().rev().take_while(|&&c| signe(c).is_some()).count();
    if nb_signes > 0 {
        let s = signe(car[n - 1]).unwrap_or(1);
        if car[n - nb_signes..].iter().any(|&c| signe(c) != Some(s)) {
            return Err(format!("« {t} » : charge illisible"));
        }
        let avant: String = car[..n - nb_signes].iter().collect();
        if nb_signes > 1 {
            return Ok((avant, s * nb_signes as i32));
        }
        // Chiffres juste avant le signe.
        let k = avant.chars().rev().take_while(|c| c.is_ascii_digit()).count();
        if k == 0 {
            return Ok((avant, s));
        }
        let (corps, chiffres) = avant.split_at(avant.len() - k);
        if corps.ends_with(']') {
            // [Fe(CN)6]3- : charge du complexe.
            return Ok((corps.to_string(), s * chiffres.parse::<i32>().map_err(|e| e.to_string())?));
        }
        if corps.is_empty() {
            return Err(format!("« {t} » : formule attendue"));
        }
        let un_element = corps.chars().filter(|c| c.is_uppercase()).count() == 1 && corps.chars().all(char::is_alphabetic);
        return Ok(if chiffres.len() == 1 {
            if un_element { (corps.to_string(), s * chiffres.parse::<i32>().unwrap_or(1)) } else { (avant.clone(), s) }
        } else {
            let (indice, q) = chiffres.split_at(chiffres.len() - 1);
            (format!("{corps}{indice}"), s * q.parse::<i32>().unwrap_or(1))
        });
    }
    // Fe+3, SO4-2 : signe puis chiffres à la fin.
    let k = car.iter().rev().take_while(|c| c.is_ascii_digit()).count();
    if k > 0 && k < n {
        if let Some(s) = signe(car[n - k - 1]) {
            let corps: String = car[..n - k - 1].iter().collect();
            if !corps.is_empty() && !corps.ends_with(|c: char| signe(c).is_some()) {
                let q: String = car[n - k..].iter().collect();
                return Ok((corps, s * q.parse::<i32>().map_err(|e| e.to_string())?));
            }
        }
    }
    Ok((t.to_string(), 0))
}

struct Lecteur<'a> {
    car: Vec<char>,
    i: usize,
    texte: &'a str,
}

impl Lecteur<'_> {
    fn voir(&self) -> Option<char> {
        self.car.get(self.i).copied()
    }

    fn nombre(&mut self, ecrit: &mut String, en_indice: bool) -> Option<i64> {
        let debut = self.i;
        let mut n: i64 = 0;
        while let Some(c) = self.voir() {
            let d = c.to_digit(10).or_else(|| chiffre_indice(c));
            match d {
                Some(d) => {
                    n = n.checked_mul(10)?.checked_add(d as i64)?;
                    self.i += 1;
                }
                None => break,
            }
        }
        if self.i == debut {
            return None;
        }
        if en_indice {
            ecrit.push_str(&indice(n as u64));
        } else {
            let _ = write!(ecrit, "{n}");
        }
        Some(n)
    }

    /// Suite de groupes jusqu'à `)`/`]` ou la fin.
    fn groupes(&mut self, ecrit: &mut String, prof: usize) -> Result<BTreeMap<Atome, i64>, String> {
        if prof > 32 {
            return Err(format!("« {} » : trop de parenthèses imbriquées", self.texte));
        }
        let mut total: BTreeMap<Atome, i64> = BTreeMap::new();
        while let Some(c) = self.voir() {
            let mut morceau: BTreeMap<Atome, i64> = BTreeMap::new();
            match c {
                '(' | '[' => {
                    let fermante = if c == '(' { ')' } else { ']' };
                    ecrit.push(c);
                    self.i += 1;
                    morceau = self.groupes(ecrit, prof + 1)?;
                    if self.voir() != Some(fermante) {
                        return Err(format!("« {} » : « {fermante} » manquante", self.texte));
                    }
                    ecrit.push(fermante);
                    self.i += 1;
                    if morceau.is_empty() {
                        return Err(format!("« {} » : parenthèses vides", self.texte));
                    }
                }
                ')' | ']' => break,
                c if c.is_uppercase() || chiffre_exposant(c).is_some() => {
                    // Nombre de masse en exposant : ¹³C
                    let mut a: u16 = 0;
                    let mut prefixe = String::new();
                    while let Some(d) = self.voir().and_then(chiffre_exposant) {
                        a = a.saturating_mul(10).saturating_add(d as u16);
                        prefixe.push(self.car[self.i]);
                        self.i += 1;
                    }
                    let Some(m) = self.voir().filter(|c| c.is_uppercase()) else {
                        return Err(format!("« {} » : symbole d'élément attendu après « {prefixe} »", self.texte));
                    };
                    self.i += 1;
                    let mut sym = m.to_string();
                    if let Some(min) = self.voir().filter(|c| c.is_lowercase()) {
                        let deux = format!("{m}{min}");
                        if element::par_symbole(&deux).is_some() {
                            sym = deux;
                            self.i += 1;
                        } else if element::par_symbole(&sym).is_none() || self.car.get(self.i + 1).is_some_and(|c| c.is_lowercase()) {
                            return Err(inconnu(&deux, self.texte));
                        }
                    }
                    let atome = match (sym.as_str(), a) {
                        ("D", 0) => (1, 2),
                        ("T", 0) => (1, 3),
                        _ => {
                            let e = element::par_symbole(&sym).ok_or_else(|| inconnu(&sym, self.texte))?;
                            if a > 0 && element::nucleide(e.z, a).is_none() {
                                return Err(format!("« {} » : le nucléide {}{sym} n'existe pas", self.texte, exposant(a as i64)));
                            }
                            (e.z, a)
                        }
                    };
                    ecrit.push_str(&prefixe);
                    ecrit.push_str(&sym);
                    morceau.insert(atome, 1);
                }
                c => {
                    return Err(if c.is_lowercase() {
                        format!("« {} » : « {c} » inattendu (les symboles commencent par une majuscule : Co, et non co)", self.texte)
                    } else {
                        format!("« {} » : « {c} » inattendu", self.texte)
                    });
                }
            }
            let k = self.nombre(ecrit, true).unwrap_or(1);
            if k == 0 {
                return Err(format!("« {} » : indice nul", self.texte));
            }
            for (a, n) in morceau {
                let x = total.entry(a).or_insert(0);
                *x = x.checked_add(n.checked_mul(k).ok_or("indice trop grand")?).ok_or("indice trop grand")?;
            }
        }
        Ok(total)
    }
}

fn inconnu(sym: &str, texte: &str) -> String {
    format!("« {texte} » : l'élément « {sym} » n'existe pas")
}

/// Lit une formule (avec charge et état éventuels).
pub fn lire(texte: &str) -> Result<Formule, String> {
    let (t, etat) = separer_etat(texte);
    if est_electron(t) {
        return Ok(Formule { etat, ..Formule::electron() });
    }
    if t.is_empty() {
        return Err("formule vide".into());
    }
    let (corps, charge) = separer_charge(t)?;
    let corps = corps.trim();
    if corps.is_empty() {
        return Err(format!("« {texte} » : formule attendue"));
    }
    let mut atomes: BTreeMap<Atome, i64> = BTreeMap::new();
    let mut ecriture = String::new();
    // Hydrates : CuSO4·5H2O, CuSO4.5H2O, CuSO4*5H2O
    for (k, partie) in corps.split(['·', '•', '.', '*', '∙']).enumerate() {
        let partie = partie.trim();
        if partie.is_empty() {
            return Err(format!("« {texte} » : formule incomplète"));
        }
        if k > 0 {
            ecriture.push('·');
        }
        let mut l = Lecteur { car: partie.chars().collect(), i: 0, texte };
        let mult = l.nombre(&mut ecriture, false).unwrap_or(1);
        if mult == 0 {
            return Err(format!("« {texte} » : coefficient nul"));
        }
        let groupes = l.groupes(&mut ecriture, 0)?;
        if l.i < l.car.len() {
            return Err(format!("« {texte} » : « {} » sans parenthèse ouvrante", l.car[l.i]));
        }
        if groupes.is_empty() {
            return Err(format!("« {texte} » : formule attendue"));
        }
        for (a, n) in groupes {
            *atomes.entry(a).or_insert(0) += n * mult;
        }
    }
    ecriture.push_str(&texte_charge(charge));
    let electrons: i64 = atomes.iter().map(|(a, k)| a.0 as i64 * k).sum();
    if charge as i64 > electrons {
        return Err(format!("« {texte} » : charge {charge:+} impossible, il n'y a que {electrons} électrons"));
    }
    Ok(Formule { atomes, charge, etat, ecriture })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(t: &str) -> Formule {
        lire(t).unwrap_or_else(|e| panic!("{t} : {e}"))
    }

    #[test]
    fn ecritures() {
        assert_eq!(f("H2SO4").ecriture, "H₂SO₄");
        assert_eq!(f("Ca(OH)2").ecriture, "Ca(OH)₂");
        assert_eq!(f("Ca(OH)2").cle(), "CaH2O2");
        assert_eq!(f("CuSO4·5H2O").ecriture, "CuSO₄·5H₂O");
        assert_eq!(f("CuSO4.5H2O").cle(), "CuH10O9S");
        assert_eq!(f("CH3COOH").brute(), "C₂H₄O₂");
        assert_eq!(f("C6H12O6").empirique().ecriture, "CH₂O");
        assert_eq!(f("H2O(l)").afficher(), "H₂O(l)");
        assert_eq!(f("NaCl(s)").etat, Some(Etat::Solide));
        assert_eq!(f("Fe(OH)3").etat, None);
        assert_eq!(f("D2O").cle(), "D2O");
        assert_eq!(f("¹³CO2").ecriture, "¹³CO₂");
        assert_eq!(f("H₂O").cle(), "H2O");
        assert_eq!(f("Co").cle(), "Co");
        assert_eq!(f("CO").cle(), "CO");
        assert!(lire("Xy").is_err());
        assert!(lire("co").is_err());
        assert!(lire("H2O)").is_err());
        assert!(lire("(H2O").is_err());
    }

    #[test]
    fn charges() {
        let q = |t: &str| {
            let x = f(t);
            (x.cle(), x.ecriture)
        };
        assert_eq!(q("Fe3+"), ("Fe+3".into(), "Fe³⁺".into()));
        assert_eq!(q("Cu2+"), ("Cu+2".into(), "Cu²⁺".into()));
        assert_eq!(q("NH4+"), ("H4N+1".into(), "NH₄⁺".into()));
        assert_eq!(q("SO42-"), ("O4S-2".into(), "SO₄²⁻".into()));
        assert_eq!(q("SO4^2-"), ("O4S-2".into(), "SO₄²⁻".into()));
        assert_eq!(q("SO4 2-"), ("O4S-2".into(), "SO₄²⁻".into()));
        assert_eq!(q("SO4-2"), ("O4S-2".into(), "SO₄²⁻".into()));
        assert_eq!(q("SO₄²⁻"), ("O4S-2".into(), "SO₄²⁻".into()));
        assert_eq!(q("Fe+3"), ("Fe+3".into(), "Fe³⁺".into()));
        assert_eq!(q("Fe+++"), ("Fe+3".into(), "Fe³⁺".into()));
        assert_eq!(q("Cr2O72-"), ("Cr2O7-2".into(), "Cr₂O₇²⁻".into()));
        assert_eq!(q("MnO4-"), ("MnO4-1".into(), "MnO₄⁻".into()));
        assert_eq!(q("H3O+"), ("H3O+1".into(), "H₃O⁺".into()));
        assert_eq!(q("[Fe(CN)6]3-"), ("C6FeN6-3".into(), "[Fe(CN)₆]³⁻".into()));
        assert_eq!(q("S2-"), ("S-2".into(), "S²⁻".into()));
        assert_eq!(q("O22-"), ("O2-2".into(), "O₂²⁻".into()));
        assert_eq!(q("Cl-"), ("Cl-1".into(), "Cl⁻".into()));
        assert_eq!(q("PO43-"), ("O4P-3".into(), "PO₄³⁻".into()));
        assert_eq!(q("Fe^{3+}"), ("Fe+3".into(), "Fe³⁺".into()));
        assert_eq!(f("Na+(aq)").afficher(), "Na⁺(aq)");
        assert!(f("e-").est_electron());
        assert!(lire("H5+").is_err());
    }
}
