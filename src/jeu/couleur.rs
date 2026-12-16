//! Couleurs des jeux : noms français (et anglais), `#rgb`, `#rrggbb`,
//! `#rrggbbaa`, listes `[r, g, b]` / `[r, g, b, a]` (0–255), entier `0xRRGGBB`,
//! dict `{"r":…, "g":…, "b":…, "a":…}`. Suffixes `_clair` et `_fonce` sur
//! n'importe quel nom (`"bleu_clair"`, `"vert_fonce"`).

use crate::value::Verrou as _;
use egui::Color32;

use crate::error::{FariError, FariResult};
use crate::value::Value;

/// Couleurs nommées : (noms, r, g, b).
const NOMMEES: &[(&[&str], u8, u8, u8)] = &[
    (&["noir", "black"], 0, 0, 0),
    (&["blanc", "white"], 255, 255, 255),
    (&["rouge", "red"], 230, 41, 55),
    (&["vert", "green"], 0, 168, 68),
    (&["bleu", "blue"], 0, 121, 241),
    (&["jaune", "yellow"], 253, 224, 30),
    (&["orange"], 255, 161, 0),
    (&["violet", "purple"], 135, 60, 190),
    (&["rose", "pink"], 255, 109, 194),
    (&["magenta", "fuchsia"], 255, 0, 255),
    (&["cyan", "aqua"], 0, 220, 230),
    (&["gris", "gray", "grey"], 130, 130, 130),
    (&["marron", "brun", "brown"], 127, 86, 50),
    (&["beige"], 211, 176, 131),
    (&["or", "dore", "gold"], 255, 203, 0),
    (&["argent", "argente", "silver"], 192, 192, 192),
    (&["ciel", "bleu_ciel", "sky"], 102, 191, 255),
    (&["marine", "bleu_marine", "navy"], 0, 32, 96),
    (&["turquoise"], 64, 224, 208),
    (&["olive"], 128, 128, 0),
    (&["bordeaux", "maroon"], 128, 0, 32),
    (&["lavande", "lavender"], 181, 160, 230),
    (&["citron", "vert_citron", "lime"], 0, 228, 48),
    (&["saumon", "salmon"], 250, 128, 114),
    (&["corail", "coral"], 255, 127, 80),
    (&["indigo"], 75, 0, 130),
    (&["menthe", "mint"], 152, 255, 152),
    (&["chocolat", "chocolate"], 123, 63, 0),
    (&["pourpre", "crimson"], 190, 33, 55),
    (&["ardoise", "slate"], 47, 79, 79),
    (&["sable", "sand"], 230, 200, 140),
    (&["foret", "vert_foret", "forest"], 34, 100, 34),
    (&["nuit", "night"], 20, 24, 40),
    (&["herbe", "grass"], 86, 170, 60),
    (&["eau", "water"], 40, 120, 200),
];

/// Sans accents, en minuscules, espaces et tirets en `_`.
pub fn normaliser_nom(s: &str) -> String {
    s.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            ' ' | '-' => '_',
            c => c,
        })
        .collect()
}

fn par_nom(nom: &str) -> Option<Color32> {
    if matches!(nom, "transparent" | "aucune" | "rien" | "none") {
        return Some(Color32::TRANSPARENT);
    }
    if let Some(&(_, r, g, b)) = NOMMEES.iter().find(|(noms, ..)| noms.contains(&nom)) {
        return Some(Color32::from_rgb(r, g, b));
    }
    for (suffixe, vers, t) in [("_clair", Color32::WHITE, 0.45), ("_fonce", Color32::BLACK, 0.45), ("_light", Color32::WHITE, 0.45), ("_dark", Color32::BLACK, 0.45)] {
        if let Some(base) = nom.strip_suffix(suffixe) {
            return par_nom(base).map(|c| melanger(c, vers, t));
        }
    }
    None
}

fn hex(s: &str) -> Option<Color32> {
    let chiffres: Vec<u8> = s.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    let double = |d: u8| d * 17;
    let paire = |i: usize| chiffres[i] * 16 + chiffres[i + 1];
    match chiffres.len() {
        3 => Some(Color32::from_rgb(double(chiffres[0]), double(chiffres[1]), double(chiffres[2]))),
        4 => Some(Color32::from_rgba_unmultiplied(double(chiffres[0]), double(chiffres[1]), double(chiffres[2]), double(chiffres[3]))),
        6 => Some(Color32::from_rgb(paire(0), paire(2), paire(4))),
        8 => Some(Color32::from_rgba_unmultiplied(paire(0), paire(2), paire(4), paire(6))),
        _ => None,
    }
}

fn composante(v: &Value) -> Option<u8> {
    v.to_number().map(|x| x.round().clamp(0.0, 255.0) as u8)
}

/// Lit une couleur Fari (voir l'en-tête du module).
pub fn couleur(v: &Value, fonction: &str, line: usize) -> FariResult<Color32> {
    let erreur = |detail: String| FariError::at(format!("{fonction} : {detail}"), line);
    match v {
        Value::Str(s) => {
            let nom = normaliser_nom(s);
            if let Some(h) = nom.strip_prefix('#') {
                return hex(h).ok_or_else(|| erreur(format!("couleur « {s} » invalide (#rgb, #rrggbb ou #rrggbbaa).")));
            }
            par_nom(&nom).ok_or_else(|| erreur(format!("couleur « {s} » inconnue (ex. \"rouge\", \"bleu_clair\", \"#ff8800\", [255, 136, 0]).")))
        }
        Value::Int(n) if (0..=0xFF_FF_FF).contains(n) => {
            let n = *n as u32;
            Ok(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
        }
        Value::List(l) => {
            let l = l.0.verrou();
            let c: Option<Vec<u8>> = l.iter().map(composante).collect();
            match c.as_deref() {
                Some([r, g, b]) => Ok(Color32::from_rgb(*r, *g, *b)),
                Some([r, g, b, a]) => Ok(Color32::from_rgba_unmultiplied(*r, *g, *b, *a)),
                _ => Err(erreur("une couleur en liste s'écrit [r, g, b] ou [r, g, b, a] (0 à 255).".into())),
            }
        }
        Value::Dict(d) => {
            let d = d.0.verrou();
            let lire = |k: &str, defaut: u8| d.get(k).and_then(composante).unwrap_or(defaut);
            Ok(Color32::from_rgba_unmultiplied(lire("r", 0), lire("g", 0), lire("b", 0), lire("a", 255)))
        }
        Value::Null => Ok(Color32::TRANSPARENT),
        autre => Err(erreur(format!("couleur attendue, reçu {}.", autre.type_name()))),
    }
}

/// Couleur optionnelle : absente → `defaut`.
pub fn couleur_ou(args: &[Value], i: usize, defaut: Color32, fonction: &str, line: usize) -> FariResult<Color32> {
    match args.get(i) {
        None => Ok(defaut),
        Some(v) => couleur(v, fonction, line),
    }
}

/// `[r, g, b, a]` non prémultiplié (ce que voit le script).
pub fn vers_valeur(c: Color32) -> Value {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    super::liste(vec![Value::Int(r as i64), Value::Int(g as i64), Value::Int(b as i64), Value::Int(a as i64)])
}

/// Mélange linéaire composante par composante (non prémultipliées).
pub fn melanger(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let (ca, cb) = (a.to_srgba_unmultiplied(), b.to_srgba_unmultiplied());
    let m = |i: usize| (ca[i] as f32 + (cb[i] as f32 - ca[i] as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(0), m(1), m(2), m(3))
}

/// Teinte (0–360), saturation et luminosité (0–100) → couleur.
/// Saturation et luminosité en pour cent (0–100, comme en CSS) ou, si les deux
/// sont entre 0 et 1, en fractions : `couleur_tsl(120, 80, 60)` = `couleur_tsl(120, 0.8, 0.6)`.
pub fn depuis_tsl(teinte: f64, sat: f64, lum: f64, alpha: u8) -> Color32 {
    let h = teinte.rem_euclid(360.0) / 60.0;
    let k = if sat <= 1.0 && lum <= 1.0 { 1.0 } else { 100.0 };
    let s = (sat / k).clamp(0.0, 1.0);
    let l = (lum / k).clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let o = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(o(r), o(g), o(b), alpha)
}

/// Même couleur, opacité multipliée par `facteur` (0–1).
pub fn avec_opacite(c: Color32, facteur: f32) -> Color32 {
    if facteur >= 1.0 {
        return c;
    }
    c.gamma_multiply(facteur.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsl_pour_cent_ou_fraction() {
        assert_eq!(depuis_tsl(120.0, 80.0, 60.0, 255), depuis_tsl(120.0, 0.8, 0.6, 255));
        assert_eq!(depuis_tsl(0.0, 100.0, 50.0, 255), Color32::from_rgb(255, 0, 0));
        assert_eq!(depuis_tsl(240.0, 1.0, 0.5, 255), Color32::from_rgb(0, 0, 255));
    }

    fn s(t: &str) -> Value { Value::Str(t.into()) }

    #[test]
    fn noms_hex_listes() {
        assert_eq!(couleur(&s("noir"), "t", 1).unwrap(), Color32::BLACK);
        assert_eq!(couleur(&s("Blanc"), "t", 1).unwrap(), Color32::WHITE);
        assert_eq!(couleur(&s("#f00"), "t", 1).unwrap(), Color32::from_rgb(255, 0, 0));
        assert_eq!(couleur(&s("#00ff0080"), "t", 1).unwrap(), Color32::from_rgba_unmultiplied(0, 255, 0, 128));
        let l = super::super::liste(vec![Value::Int(1), Value::Int(2), Value::Float(3.4)]);
        assert_eq!(couleur(&l, "t", 1).unwrap(), Color32::from_rgb(1, 2, 3));
        assert_eq!(couleur(&Value::Int(0x102030), "t", 1).unwrap(), Color32::from_rgb(16, 32, 48));
        assert_eq!(couleur(&s("transparent"), "t", 1).unwrap(), Color32::TRANSPARENT);
        assert_eq!(couleur(&s("vert foncé"), "t", 1).unwrap(), couleur(&s("vert_fonce"), "t", 1).unwrap());
        assert!(couleur(&s("plop"), "t", 1).is_err());
        assert!(couleur(&s("#12"), "t", 1).is_err());
    }

    #[test]
    fn clair_et_fonce() {
        let bleu = couleur(&s("bleu"), "t", 1).unwrap();
        let clair = couleur(&s("bleu_clair"), "t", 1).unwrap();
        let fonce = couleur(&s("bleu_fonce"), "t", 1).unwrap();
        assert!(clair.r() > bleu.r() && clair.g() > bleu.g());
        assert!(fonce.b() < bleu.b());
    }

    #[test]
    fn tsl() {
        assert_eq!(depuis_tsl(0.0, 100.0, 50.0, 255), Color32::from_rgb(255, 0, 0));
        assert_eq!(depuis_tsl(120.0, 100.0, 50.0, 255), Color32::from_rgb(0, 255, 0));
        assert_eq!(depuis_tsl(240.0, 100.0, 50.0, 255), Color32::from_rgb(0, 0, 255));
        assert_eq!(depuis_tsl(0.0, 0.0, 100.0, 255), Color32::WHITE);
    }
}
