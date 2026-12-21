//! Formats de nombres et de textes : `formater(x, ".2f")` et `"{x:.2f}"`.
//!
//! Même mini-langage que Python (`format(x, spec)`) :
//! `[[remplissage]alignement][signe][z][#][0][largeur][groupes][.précision][type]`
//! — alignement `<` `>` `^` `=`, signe `+` `-` ou espace, `z` (pas de −0),
//! `#` (forme alternative), `0` (zéros après le signe), groupes `,` ou `_`,
//! types `d` `b` `o` `x` `X` `c` `n` pour les entiers, `e` `E` `f` `F` `g`
//! `G` `n` `%` pour les réels, `s` pour les textes. Sans type, un réel
//! s'écrit exactement, au plus court (`0.1`, `1e-05`,
//! `0.30000000000000004`) : il se relit à l'identique.

use crate::value::Value;

/// Un format analysé.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub remplissage: char,
    /// Remplissage écrit dans le format (sinon espace, ou `0`).
    remplissage_donne: bool,
    pub alignement: Option<char>,
    pub signe: char,
    pub z: bool,
    pub alterne: bool,
    pub zero: bool,
    pub largeur: usize,
    pub groupes: Option<char>,
    pub precision: Option<usize>,
    pub genre: Option<char>,
}

const TYPES: &str = "bcdeEfFgGnosxX%";

impl Spec {
    /// Lit un format ; `Err` avec la raison s'il n'est pas valide.
    pub fn lire(s: &str) -> Result<Spec, String> {
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        let mut spec = Spec { remplissage: ' ', remplissage_donne: false, alignement: None, signe: '-', z: false, alterne: false,
            zero: false, largeur: 0, groupes: None, precision: None, genre: None };
        let est_align = |x: char| "<>=^".contains(x);
        if c.len() >= 2 && est_align(c[1]) {
            spec.remplissage = c[0];
            spec.remplissage_donne = true;
            spec.alignement = Some(c[1]);
            i = 2;
        } else if c.first().is_some_and(|&x| est_align(x)) {
            spec.alignement = Some(c[0]);
            i = 1;
        }
        if let Some(&x) = c.get(i).filter(|x| "+- ".contains(**x)) {
            spec.signe = x;
            i += 1;
        }
        if c.get(i) == Some(&'z') {
            spec.z = true;
            i += 1;
        }
        if c.get(i) == Some(&'#') {
            spec.alterne = true;
            i += 1;
        }
        if c.get(i) == Some(&'0') {
            spec.zero = true;
            i += 1;
        }
        let debut = i;
        while c.get(i).is_some_and(char::is_ascii_digit) { i += 1; }
        if i > debut {
            spec.largeur = c[debut..i].iter().collect::<String>().parse().map_err(|_| format!("largeur trop grande dans « {s} »"))?;
        }
        if let Some(&g) = c.get(i).filter(|g| **g == ',' || **g == '_') {
            spec.groupes = Some(g);
            i += 1;
        }
        if c.get(i) == Some(&'.') {
            i += 1;
            let debut = i;
            while c.get(i).is_some_and(char::is_ascii_digit) { i += 1; }
            if i == debut {
                return Err(format!("précision attendue après « . » dans « {s} »"));
            }
            spec.precision = Some(c[debut..i].iter().collect::<String>().parse().map_err(|_| format!("précision trop grande dans « {s} »"))?);
        }
        if let Some(&t) = c.get(i) {
            if !TYPES.contains(t) {
                return Err(format!("« {s} » n'est pas un format (type « {t} » inconnu ; types : d b o x X c e E f F g G n % s)"));
            }
            spec.genre = Some(t);
            i += 1;
        }
        if i < c.len() {
            return Err(format!("« {s} » n'est pas un format (« {} » en trop)", c[i..].iter().collect::<String>()));
        }
        if spec.zero && !spec.remplissage_donne {
            spec.remplissage = '0';
            spec.remplissage_donne = true;
            if spec.alignement.is_none() {
                spec.alignement = Some('=');
            }
        }
        Ok(spec)
    }

    fn sans_mise_en_page(&self) -> Spec {
        Spec { remplissage: ' ', remplissage_donne: false, alignement: None, zero: false, largeur: 0, ..self.clone() }
    }
}

/// Met en forme `v` selon `spec`. `affichage` donne le texte d'une valeur
/// qui n'est ni un nombre ni un texte (et des booléens).
pub fn formater(v: &Value, spec: &str, affichage: &mut dyn FnMut(&Value) -> String) -> Result<String, String> {
    let sp = Spec::lire(spec).map_err(|e| format!("formater : {e}"))?;
    formater_spec(v, &sp, affichage).map_err(|e| format!("formater : {e}"))
}

fn formater_spec(v: &Value, sp: &Spec, affichage: &mut dyn FnMut(&Value) -> String) -> Result<String, String> {
    let reel_type = |t: Option<char>| t.is_some_and(|t| "eEfFgG%".contains(t));
    match v {
        Value::Int(n) => match sp.genre {
            t if reel_type(t) => reel(*n as f64, sp),
            _ => entier(&num_bigint::BigInt::from(*n), sp),
        },
        Value::Grand(n) => match sp.genre {
            t if reel_type(t) => reel(num_traits::ToPrimitive::to_f64(n.as_ref()).unwrap_or(f64::NAN), sp),
            _ => entier(n, sp),
        },
        Value::Bool(b) => match sp.genre {
            None | Some('s') => texte(&affichage(v), sp),
            t if reel_type(t) => reel(if *b { 1.0 } else { 0.0 }, sp),
            _ => entier(&num_bigint::BigInt::from(*b as i64), sp),
        },
        Value::Float(x) => match sp.genre {
            Some(t) if "bcdoxXs".contains(t) => Err(format!("le type « {t} » ne convient pas à un réel ({x})")),
            _ => reel(*x, sp),
        },
        Value::Fraction(_) | Value::Sym(_) if sp.genre.is_none() && sp.precision.is_none() && sp.signe == '-' && sp.groupes.is_none() => {
            texte(&affichage(v), &Spec { genre: None, ..sp.clone() })
        }
        Value::Fraction(_) | Value::Sym(_) => match (sp.genre, v.to_number()) {
            (Some(t), _) if "bcdoxXs".contains(t) => Err(format!("le type « {t} » ne convient pas à {}", v.type_name())),
            (_, Some(x)) => reel(x, sp),
            (_, None) => Err(format!("{} sans valeur numérique", v.type_name())),
        },
        Value::Str(s) => texte(s, sp),
        Value::Science(s) => match s.as_ref() {
            crate::science::Valeur::Grandeur(g) if sp.genre != Some('s') && (sp.genre.is_some() || sp.precision.is_some() || sp.signe != '-' || sp.groupes.is_some()) => {
                grandeur(g, sp)
            }
            _ => texte(&affichage(v), sp),
        },
        autre => match sp.genre {
            None | Some('s') => texte(&affichage(autre), sp),
            Some(t) => Err(format!("le type « {t} » attend un nombre, pas {}", autre.type_name())),
        },
    }
}

/// Grandeur : valeur et incertitude mises en forme, unité gardée.
fn grandeur(g: &crate::science::grandeur::Grandeur, sp: &Spec) -> Result<String, String> {
    let nu = sp.sans_mise_en_page();
    let v = reel(g.v, &nu)?;
    let u = g.u();
    let t = if u > 0.0 && u.is_finite() {
        let su = Spec { signe: '-', ..nu };
        crate::science::grandeur::avec_unite_mesure(&format!("{v} ± {}", reel(u, &su)?), &g.unite)
    } else {
        crate::science::grandeur::avec_unite(&v, &g.unite)
    };
    Ok(aligner(&t, sp, '>'))
}

// ─── Textes ──────────────────────────────────────────────────────────────

fn texte(s: &str, sp: &Spec) -> Result<String, String> {
    if let Some(t) = sp.genre.filter(|t| *t != 's') {
        return Err(format!("le type « {t} » attend un nombre, pas un texte (« {s} »)"));
    }
    if sp.signe != '-' {
        return Err("pas de signe pour un texte".into());
    }
    if sp.alterne {
        return Err("pas de « # » pour un texte".into());
    }
    if sp.z {
        return Err("pas de « z » pour un texte".into());
    }
    if sp.groupes.is_some() {
        return Err("pas de groupes de chiffres pour un texte".into());
    }
    if sp.alignement == Some('=') && !sp.zero {
        return Err("l'alignement « = » ne vaut que pour les nombres".into());
    }
    let s: String = match sp.precision {
        Some(p) => s.chars().take(p).collect(),
        None => s.to_string(),
    };
    let sp = if sp.alignement == Some('=') { Spec { alignement: Some('<'), ..sp.clone() } } else { sp.clone() };
    Ok(aligner(&s, &sp, '<'))
}

/// Complète `s` jusqu'à la largeur demandée.
fn aligner(s: &str, sp: &Spec, defaut: char) -> String {
    let n = s.chars().count();
    if n >= sp.largeur {
        return s.to_string();
    }
    let manque = sp.largeur - n;
    let r = |k: usize| sp.remplissage.to_string().repeat(k);
    match sp.alignement.unwrap_or(defaut) {
        '<' => format!("{s}{}", r(manque)),
        '^' => format!("{}{s}{}", r(manque / 2), r(manque - manque / 2)),
        _ => format!("{}{s}", r(manque)),
    }
}

// ─── Nombres ─────────────────────────────────────────────────────────────

/// Signe, préfixe (`0x`…), chiffres de la partie entière, reste (virgule,
/// décimales, exposant, `%`) : assemblés avec groupes et largeur.
fn assembler(negatif: bool, prefixe: &str, entiers: &str, reste: &str, sp: &Spec, pas: usize) -> String {
    let signe = if negatif { "-" } else {
        match sp.signe { '+' => "+", ' ' => " ", _ => "" }
    };
    let mut entiers = entiers.to_string();
    // Zéros de remplissage : ils prennent leurs séparateurs (« 00,001,234 »).
    if let Some(g) = sp.groupes {
        if sp.remplissage == '0' && sp.alignement == Some('=') {
            let fixe = signe.chars().count() + prefixe.chars().count() + reste.chars().count();
            let groupee = |k: usize| if k == 0 { 0 } else { k + (k - 1) / pas };
            let mut k = entiers.chars().count();
            while groupee(k) + fixe < sp.largeur { k += 1; }
            entiers = format!("{}{entiers}", "0".repeat(k - entiers.chars().count()));
        }
        entiers = grouper(&entiers, g, pas);
    }
    let tete = format!("{signe}{prefixe}");
    let corps = format!("{entiers}{reste}");
    let n = tete.chars().count() + corps.chars().count();
    if n >= sp.largeur {
        return format!("{tete}{corps}");
    }
    let manque = sp.largeur - n;
    let r = |k: usize| sp.remplissage.to_string().repeat(k);
    match sp.alignement.unwrap_or('>') {
        '<' => format!("{tete}{corps}{}", r(manque)),
        '^' => format!("{}{tete}{corps}{}", r(manque / 2), r(manque - manque / 2)),
        // Remplissage entre le signe (et le préfixe) et les chiffres.
        '=' => format!("{tete}{}{corps}", r(manque)),
        _ => format!("{}{tete}{corps}", r(manque)),
    }
}

fn grouper(chiffres: &str, sep: char, pas: usize) -> String {
    let c: Vec<char> = chiffres.chars().collect();
    let mut out = String::new();
    for (i, ch) in c.iter().enumerate() {
        if i > 0 && (c.len() - i).is_multiple_of(pas) {
            out.push(sep);
        }
        out.push(*ch);
    }
    out
}

fn entier(n: &num_bigint::BigInt, sp: &Spec) -> Result<String, String> {
    use num_traits::Signed;
    if sp.precision.is_some() {
        return Err("pas de précision pour un entier".into());
    }
    if sp.z {
        return Err("pas de « z » pour un entier".into());
    }
    let genre = sp.genre.unwrap_or('d');
    let a = n.abs();
    let (prefixe, chiffres, pas) = match genre {
        'd' | 'n' => ("", a.to_str_radix(10), 3),
        'b' => ("0b", a.to_str_radix(2), 4),
        'o' => ("0o", a.to_str_radix(8), 4),
        'x' => ("0x", a.to_str_radix(16), 4),
        'X' => ("0X", a.to_str_radix(16).to_uppercase(), 4),
        'c' => {
            let code = num_traits::ToPrimitive::to_u32(n).and_then(char::from_u32).ok_or_else(|| format!("{n} n'est pas un code de caractère"))?;
            if sp.signe != '-' || sp.alterne || sp.groupes.is_some() {
                return Err("le type « c » ne prend ni signe, ni « # », ni groupes".into());
            }
            return Ok(aligner(&code.to_string(), sp, '>'));
        }
        t => return Err(format!("le type « {t} » ne convient pas à un entier")),
    };
    if genre == 'n' && sp.groupes.is_some() {
        return Err("pas de groupes avec le type « n »".into());
    }
    if sp.groupes == Some(',') && pas == 4 {
        return Err(format!("groupes « , » impossibles avec le type « {genre} » (prendre « _ »)"));
    }
    let prefixe = if sp.alterne { prefixe } else { "" };
    Ok(assembler(n.is_negative(), prefixe, &chiffres, "", sp, pas))
}

fn reel(x: f64, sp: &Spec) -> Result<String, String> {
    if sp.genre == Some('n') && sp.groupes.is_some() {
        return Err("pas de groupes avec le type « n »".into());
    }
    let genre = match sp.genre { Some('n') => Some('g'), g => g };
    let majuscule = matches!(genre, Some('E' | 'F' | 'G'));
    let mut negatif = x.is_sign_negative() && !x.is_nan();
    let (x, pourcent) = if genre == Some('%') { (x * 100.0, true) } else { (x, false) };
    let a = x.abs();
    let mut corps = if !a.is_finite() {
        let t = if a.is_nan() { "nan" } else { "inf" };
        if majuscule { t.to_uppercase() } else { t.to_string() }
    } else {
        match genre {
            Some('f' | 'F' | '%') => {
                let p = sp.precision.unwrap_or(6);
                let mut s = format!("{a:.p$}");
                if sp.alterne && p == 0 { s.push('.'); }
                s
            }
            Some('e' | 'E') => scientifique(a, sp.precision.unwrap_or(6), sp.alterne, majuscule),
            Some('g' | 'G') => general(a, sp.precision.unwrap_or(6), sp.alterne, false, majuscule),
            None => match sp.precision {
                Some(p) => general(a, p, sp.alterne, true, false),
                None => exact(a),
            },
            Some(t) => return Err(format!("le type « {t} » ne convient pas à un réel")),
        }
    };
    if pourcent { corps.push('%'); }
    // « z » : un zéro négatif (après arrondi) s'écrit sans signe.
    if negatif && sp.z && corps.chars().all(|c| !c.is_ascii_digit() || c == '0') && a.is_finite() {
        negatif = false;
    }
    let fin = corps.find(|c: char| !c.is_ascii_digit()).unwrap_or(corps.len());
    let (entiers, reste) = corps.split_at(fin);
    Ok(assembler(negatif, "", entiers, reste, sp, 3))
}

/// Chiffres significatifs et exposant décimal de `a` (≥ 0, fini) : au plus
/// court qui se relit (`p = None`), ou arrondis à `p` chiffres.
fn chiffres(a: f64, p: Option<usize>) -> (String, i32) {
    let s = match p {
        Some(p) => format!("{a:.prec$e}", prec = p.saturating_sub(1)),
        None => format!("{a:e}"),
    };
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    (m.replace('.', ""), e.parse().unwrap_or(0))
}

fn exposant(e: i32, majuscule: bool) -> String {
    format!("{}{}{:02}", if majuscule { 'E' } else { 'e' }, if e < 0 { '-' } else { '+' }, e.abs())
}

fn scientifique(a: f64, p: usize, alterne: bool, majuscule: bool) -> String {
    let (d, e) = chiffres(a, Some(p + 1));
    let mut m = d[..1].to_string();
    if p > 0 || alterne { m.push('.'); }
    m.push_str(&d[1..]);
    m + &exposant(e, majuscule)
}

/// Type `g` (et sans type, avec une précision : `point` = au moins un
/// chiffre après la virgule).
fn general(a: f64, p: usize, alterne: bool, point: bool, majuscule: bool) -> String {
    let p = p.max(1);
    let (mut d, e) = if a == 0.0 { ("0".repeat(p), 0) } else { chiffres(a, Some(p)) };
    if !alterne {
        let t = d.trim_end_matches('0').len().max(1);
        d.truncate(t);
    }
    if e < -4 || e >= p as i32 {
        let mut m = d[..1].to_string();
        if d.len() > 1 || alterne { m.push('.'); }
        m.push_str(&d[1..]);
        return m + &exposant(e, majuscule);
    }
    let s = placer(&d, e);
    if point && !s.contains('.') { s + ".0" } else if alterne && !s.contains('.') { s + "." } else { s }
}

/// Chiffres `d` (le premier de rang 10^e) en écriture décimale.
fn placer(d: &str, e: i32) -> String {
    if e < 0 {
        format!("0.{}{d}", "0".repeat((-e - 1) as usize))
    } else {
        let e = e as usize;
        if d.len() > e + 1 {
            format!("{}.{}", &d[..e + 1], &d[e + 1..])
        } else {
            format!("{d}{}", "0".repeat(e + 1 - d.len()))
        }
    }
}

/// Écriture exacte au plus court, comme `repr` de Python : `0.1`, `2.0`,
/// `1e-05`, `1.5e+16`.
pub fn exact(a: f64) -> String {
    if a.is_nan() { return "nan".into(); }
    if a.is_infinite() { return if a < 0.0 { "-inf".into() } else { "inf".into() }; }
    let signe = if a.is_sign_negative() { "-" } else { "" };
    let a = a.abs();
    if a == 0.0 { return format!("{signe}0.0"); }
    let (d, e) = chiffres(a, None);
    if !(-4..16).contains(&e) {
        let mut m = d[..1].to_string();
        if d.len() > 1 { m.push('.'); m.push_str(&d[1..]); }
        return format!("{signe}{m}{}", exposant(e, false));
    }
    let s = placer(&d, e);
    format!("{signe}{}", if s.contains('.') { s } else { s + ".0" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(v: Value, spec: &str) -> String {
        formater(&v, spec, &mut |v| v.to_display()).unwrap_or_else(|e| format!("ERREUR {e}"))
    }

    #[test]
    fn comme_python() {
        // (valeur, format, ce que donne Python)
        let reels: &[(f64, &str, &str)] = &[
            (0.1, "", "0.1"), (1e-5, "", "1e-05"), (1.5e16, "", "1.5e+16"), (1e16, "", "1e+16"),
            (123.0, "", "123.0"), (0.30000000000000004, "", "0.30000000000000004"), (1e22, "", "1e+22"),
            (0.0001, "", "0.0001"), (-0.0, "", "-0.0"), (f64::INFINITY, "", "inf"), (f64::NAN, "", "nan"),
            (1.23456789, ".2f", "1.23"), (2.5, ".0f", "2"), (3.5, ".0f", "4"), (0.125, ".2f", "0.12"),
            (1234567.891, ",.2f", "1,234,567.89"), (1234567.891, "_.1f", "1_234_567.9"),
            (0.00012345, "e", "1.234500e-04"), (123456.0, ".2e", "1.23e+05"), (1.0, ".0e", "1e+00"),
            (1.0, "#.0e", "1.e+00"), (0.000123456, ".3g", "0.000123"), (0.0000123456, ".3g", "1.23e-05"),
            (123456.0, ".3g", "1.23e+05"), (100.0, ".3g", "100"), (9.9996, ".4g", "10"), (1.0, "g", "1"),
            (1.0, "#g", "1.00000"), (0.0, "g", "0"), (0.0, ".3", "0.0"), (1234.5, ".3", "1.23e+03"),
            (100.0, ".3", "100.0"), (10.0, ".1", "1e+01"), (0.256, ".1%", "25.6%"), (1.0, "%", "100.000000%"),
            (3.0, "+.1f", "+3.0"), (3.0, " .1f", " 3.0"), (-3.0, "08.2f", "-0003.00"), (3.0, "*^9.1f", "***3.0***"),
            (-0.0001, ".2f", "-0.00"), (-0.0001, "z.2f", "0.00"), (1234.5, "010,.1f", "0,001,234.5"),
            (f64::INFINITY, "F", "INF"), (-f64::INFINITY, "+", "-inf"), (1e-7, "G", "1E-07"), (2.5e-5, ".2E", "2.50E-05"),
            (1.0, "n", "1"), (12345.678, "<12.2f", "12345.68    "), (5.0, "=+6", "+  5.0"),
        ];
        for (x, spec, attendu) in reels {
            assert_eq!(f(Value::Float(*x), spec), *attendu, "format({x}, {spec:?})");
        }
        let entiers: &[(i64, &str, &str)] = &[
            (42, "", "42"), (42, "5", "   42"), (42, "<5", "42   "), (42, "^6", "  42  "), (42, "05", "00042"),
            (-42, "05", "-0042"), (1234567, ",", "1,234,567"), (1234, "010,", "00,001,234"), (1234, "08,", "0,001,234"),
            (255, "x", "ff"), (255, "#X", "0XFF"), (5, "b", "101"), (5, "#010b", "0b00000101"), (8, "o", "10"),
            (65, "c", "A"), (42, "+d", "+42"), (42, ".2f", "42.00"), (3, "e", "3.000000e+00"), (-255, "#x", "-0xff"),
            (123456789, "_x", "75b_cd15"), (42, "%", "4200.000000%"),
        ];
        for (n, spec, attendu) in entiers {
            assert_eq!(f(Value::Int(*n), spec), *attendu, "format({n}, {spec:?})");
        }
        let textes: &[(&str, &str, &str)] = &[
            ("ab", "5", "ab   "), ("ab", ">5", "   ab"), ("ab", "^6", "  ab  "), ("abcdef", ".3", "abc"),
            ("ab", "*<4", "ab**"), ("ab", "05", "ab000"), ("é", "3", "é  "),
        ];
        for (s, spec, attendu) in textes {
            assert_eq!(f(Value::Str(s.to_string()), spec), *attendu, "format({s:?}, {spec:?})");
        }
    }

    #[test]
    fn formats_refuses() {
        for (v, spec) in [(Value::Float(1.5), "d"), (Value::Int(3), ".2"), (Value::Str("a".into()), "+"), (Value::Str("a".into()), "d"),
            (Value::Int(3), ",x"), (Value::Float(1.0), ".f"), (Value::Float(1.0), "k"), (Value::Float(1.0), ".2fx")] {
            assert!(f(v.clone(), spec).starts_with("ERREUR formater : "), "{v:?} {spec}");
        }
    }

    #[test]
    fn exact_se_relit() {
        let mut x = 1.0e-300_f64;
        while x < 1.0e300 {
            for y in [x, x * 1.234_567_890_123_456_7, x / 3.0] {
                let s = exact(y);
                assert_eq!(s.parse::<f64>().unwrap(), y, "{s}");
            }
            x *= 7.3;
        }
    }
}
