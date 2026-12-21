//! Fonctions Fari des grandeurs : création, conversions, incertitudes,
//! constantes, et fonctions mathématiques étendues aux unités.

use super::constantes;
use super::dimension::Dim;
use super::grandeur::{self, fmt_nombre, Grandeur};
use super::unite::{self, Unite};
use super::{en_grandeur, err, g_toujours, g_v, Api, Quand, Valeur};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::{FariDict, FariList, Value, Verrou as _};

use Quand::{AvecGrandeur, PasMusique, Toujours};

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Écritures du code : `30 km/h`, `9.81 ± 0.02`, `v en km/h`.
    (&["#grandeur"], interne_grandeur, Toujours),
    (&["#mesure"], interne_mesure, Toujours),
    (&["#en"], convertir, Toujours),
    // Création, conversions
    (&["grandeur"], grandeur_f, Toujours),
    (&["mesure"], mesure_f, PasMusique),
    (&["convertir"], convertir, Toujours),
    (&["en_si"], en_si, Toujours),
    (&["simplifier"], simplifier, AvecGrandeur),
    (&["prefixe", "prefixer"], prefixer, Toujours),
    (&["unite"], unite_f, Toujours),
    (&["unites"], unites, Toujours),
    (&["dimension"], dimension, Toujours),
    (&["nature"], nature, Toujours),
    (&["meme_dimension"], meme_dimension, Toujours),
    (&["est_grandeur"], est_grandeur, Toujours),
    (&["est_mesure"], est_mesure, Toujours),
    (&["valeur"], valeur, AvecGrandeur),
    (&["chiffres_significatifs"], chiffres_significatifs, Toujours),
    (&["chiffres"], chiffres_significatifs, AvecGrandeur),
    // Constantes
    (&["constante"], constante, Toujours),
    (&["constantes"], constantes_f, Toujours),
    // Incertitudes
    (&["incertitude"], incertitude, Toujours),
    (&["incertitude_relative"], incertitude_relative, Toujours),
    (&["incertitude_elargie"], incertitude_elargie, Toujours),
    (&["incertitude_type_a"], incertitude_type_a, Toujours),
    (&["incertitude_type_b"], incertitude_type_b, Toujours),
    (&["mesure_graduee"], mesure_graduee, Toujours),
    (&["ecart_normalise", "z_score"], ecart_normalise, Toujours),
    (&["compatibles"], compatibles, Toujours),
    (&["bilan_incertitudes", "bilan_incertitude"], bilan, Toujours),
    // Fonctions mathématiques, quand un argument a une unité ou une incertitude
    (&["racine", "sqrt", "√"], racine, AvecGrandeur),
    (&["cbrt", "racine_cubique", "∛"], racine_cubique, AvecGrandeur),
    (&["∜"], racine4, AvecGrandeur),
    (&["racine_n", "racine_nieme"], racine_n, AvecGrandeur),
    (&["puissance", "pow"], puissance, AvecGrandeur),
    (&["abs", "absolu"], absolu, AvecGrandeur),
    (&["signe"], signe, AvecGrandeur),
    (&["sin", "sinus"], f_sin, AvecGrandeur),
    (&["cos", "cosinus"], f_cos, AvecGrandeur),
    (&["tan", "tangente"], f_tan, AvecGrandeur),
    (&["asin", "arcsin"], f_asin, AvecGrandeur),
    (&["acos", "arccos"], f_acos, AvecGrandeur),
    (&["atan", "arctan"], f_atan, AvecGrandeur),
    (&["sinh"], f_sinh, AvecGrandeur),
    (&["cosh"], f_cosh, AvecGrandeur),
    (&["tanh"], f_tanh, AvecGrandeur),
    (&["exp"], f_exp, AvecGrandeur),
    (&["ln"], f_ln, AvecGrandeur),
    (&["log", "logarithme", "log10"], f_log10, AvecGrandeur),
    (&["log2"], f_log2, AvecGrandeur),
    (&["atan2"], atan2, AvecGrandeur),
    (&["hypot"], hypot, AvecGrandeur),
    (&["plancher", "floor", "partie_entiere"], plancher, AvecGrandeur),
    (&["plafond", "ceil"], plafond, AvecGrandeur),
    (&["arrondir", "round", "arrondi"], arrondir, AvecGrandeur),
    (&["troncature"], troncature, AvecGrandeur),
    (&["min", "minimum"], minimum, AvecGrandeur),
    (&["max", "maximum"], maximum, AvecGrandeur),
    (&["somme"], somme, AvecGrandeur),
    (&["moyenne"], moyenne, AvecGrandeur),
    (&["mediane"], mediane, AvecGrandeur),
    (&["ecart_type"], ecart_type, AvecGrandeur),
    (&["variance"], variance, AvecGrandeur),
    (&["entier", "int"], en_entier, AvecGrandeur),
    (&["reel", "float", "flottant", "nombre"], en_reel, AvecGrandeur),
    (&["attendre"], attendre, AvecGrandeur),
];

// ─── Arguments ───────────────────────────────────────────────────────────

fn nommer(i: usize) -> &'static str {
    ["premier", "deuxième", "troisième", "quatrième"].get(i).copied().unwrap_or("dernier")
}

fn g_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(v) => en_grandeur(v).ok_or_else(|| err(format!("{quoi} : le {} argument doit être un nombre ou une grandeur, pas {}", nommer(i), v.type_name()))),
        None => Err(err(format!("{quoi} : {} argument manquant", nommer(i)))),
    }
}

fn texte_arg<'a>(a: &'a [Value], i: usize, quoi: &str) -> FariResult<&'a str> {
    match a.get(i) {
        Some(Value::Str(s)) => Ok(s),
        Some(v) => Err(err(format!("{quoi} : texte attendu en {} argument, pas {}", nommer(i), v.type_name()))),
        None => Err(err(format!("{quoi} : {} argument manquant", nommer(i)))),
    }
}

fn lire_unite(texte: &str) -> FariResult<Unite> {
    // Les unités écrites dans le code reviennent à chaque passage d'une
    // boucle : elles sont gardées une fois lues.
    thread_local! {
        static LUES: std::cell::RefCell<std::collections::HashMap<String, Unite>> = Default::default();
    }
    if let Some(u) = LUES.with(|c| c.borrow().get(texte).cloned()) {
        return Ok(u);
    }
    let u = lire_unite_sans_cache(texte)?;
    LUES.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 512 {
            c.clear();
        }
        c.insert(texte.to_string(), u.clone());
    });
    Ok(u)
}

fn lire_unite_sans_cache(texte: &str) -> FariResult<Unite> {
    unite::lire(texte).map_err(|e| {
        let mut x = err(format!("« {texte} » : {e}"));
        let noms = unite::DEFS.iter().map(|d| d.sym);
        if let Some(p) = crate::error::suggest(texte, noms) {
            x = x.with_hint(p);
        }
        x
    })
}

/// Unité donnée par un texte (« km/h ») ou par une grandeur (son unité).
fn unite_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Unite> {
    match a.get(i) {
        Some(Value::Str(s)) => lire_unite(s),
        Some(Value::Science(s)) => match &**s {
            Valeur::Grandeur(g) => Ok(g.unite.clone()),
            autre => Err(err(format!("{quoi} : unité attendue, pas {}", super::type_nom(autre)))),
        },
        Some(v) => Err(err(format!("{quoi} : unité attendue (texte comme \"km/h\"), pas {}", v.type_name()))),
        None => Err(err(format!("{quoi} : unité manquante"))),
    }
}

fn r(x: Result<Grandeur, String>) -> FariResult<Value> {
    x.map(g_v).map_err(err)
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(std::sync::Arc::new(std::sync::Mutex::new(v))))
}

fn dict(paires: Vec<(String, Value)>) -> Value {
    Value::Dict(FariDict(std::sync::Arc::new(std::sync::Mutex::new(paires.into_iter().collect()))))
}

/// Éléments : une liste en seul argument, ou les arguments eux-mêmes.
fn elements(a: &[Value], quoi: &str) -> FariResult<Vec<Grandeur>> {
    let valeurs: Vec<Value> = match a {
        [Value::List(l)] => l.0.verrou().clone(),
        _ => a.to_vec(),
    };
    if valeurs.is_empty() {
        return Err(err(format!("{quoi} : liste vide")));
    }
    valeurs.iter().map(|v| en_grandeur(v).ok_or_else(|| err(format!("{quoi} : {} n'est ni un nombre ni une grandeur", v.to_repr())))).collect()
}

// ─── Lecture d'un texte « 9.81 ± 0.02 m/s² » ─────────────────────────────

/// Nombre en tête d'un texte : `-1.5e3`, `9,81`, `6.02×10²³`, `6.02x10^23`.
fn lire_nombre(t: &str) -> Option<(f64, &str)> {
    let t = t.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let debut_chiffres = i;
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
        i += 1;
    }
    if i < b.len() && (b[i] == b'.' || b[i] == b',') && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i == debut_chiffres {
        return None;
    }
    let mut n: f64 = t[..i].replace(',', ".").replace('_', "").parse().ok()?;
    let mut reste = &t[i..];
    // Exposant : e3, E-5
    if let Some(r) = reste.strip_prefix(['e', 'E']) {
        let fin = r.char_indices().take_while(|(k, c)| c.is_ascii_digit() || (*k == 0 && (*c == '-' || *c == '+'))).count();
        if fin > 0 && r[..fin].chars().any(|c| c.is_ascii_digit()) {
            n = format!("{}e{}", n, &r[..fin]).parse().ok()?;
            reste = &r[fin..];
        }
    }
    // ×10²³, x10^23, *10^-3
    let r2 = reste.trim_start();
    for marque in ["×10", "x10", "*10", "·10"] {
        if let Some(r) = r2.strip_prefix(marque) {
            let (e, apres) = if let Some(r) = r.strip_prefix('^') {
                let fin = r.char_indices().take_while(|(k, c)| c.is_ascii_digit() || (*k == 0 && (*c == '-' || *c == '+'))).count();
                (r[..fin].parse::<i32>().ok(), &r[fin..])
            } else {
                let fin: usize = r.chars().take_while(|c| "⁰¹²³⁴⁵⁶⁷⁸⁹⁻".contains(*c)).map(char::len_utf8).sum();
                let s: String = r[..fin].chars().map(|c| match c {
                    '⁻' => '-',
                    c => char::from_digit("⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|x| x == c).unwrap_or(0) as u32, 10).unwrap_or('0'),
                }).collect();
                (s.parse::<i32>().ok(), &r[fin..])
            };
            if let Some(e) = e {
                n = format!("{}e{}", n, e).parse().ok()?;
                reste = apres;
            }
            break;
        }
    }
    Some((n, reste))
}

/// « 30 km/h », « 9.81 ± 0.02 m/s² », « (9.81 ± 0.02) m/s² », « 20 °C ».
pub fn lire_grandeur(texte: &str) -> Result<Grandeur, String> {
    let t = texte.trim();
    let (paren, t) = match t.strip_prefix('(') {
        Some(r) => (true, r),
        None => (false, t),
    };
    let (v, reste) = lire_nombre(t).ok_or_else(|| format!("« {texte} » : nombre attendu au début"))?;
    let mut reste = reste.trim_start();
    let mut u = None;
    for pm in ["±", "+/-", "+-"] {
        if let Some(r) = reste.strip_prefix(pm) {
            let (x, r) = lire_nombre(r).ok_or_else(|| format!("« {texte} » : incertitude attendue après « {pm} »"))?;
            u = Some(x);
            reste = r.trim_start();
            break;
        }
    }
    if paren {
        reste = reste.strip_prefix(')').ok_or_else(|| format!("« {texte} » : « ) » manquante"))?.trim_start();
        // (6.67 ± 0.01)×10⁻¹¹
        if let Some((k, r)) = lire_nombre(&format!("1{reste}")).filter(|(_, r)| r.len() < reste.len() + 1) {
            if k != 1.0 {
                let unite = unite::lire(r.trim())?;
                return Ok(Grandeur::mesure(v * k, u.unwrap_or(0.0) * k, unite));
            }
        }
    }
    let unite = unite::lire(reste)?;
    Ok(match u {
        Some(u) => Grandeur::mesure(v, u, unite),
        None => Grandeur::new(v, unite),
    })
}

// ─── Création, conversions ───────────────────────────────────────────────

fn interne_grandeur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = a.first().and_then(|v| v.to_number()).ok_or_else(|| err("nombre attendu"))?;
    let u = lire_unite(texte_arg(a, 1, "unité")?)?;
    Ok(g_toujours(Grandeur::new(v, u)))
}

/// `a ± b`
fn interne_mesure(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = g_arg(a, 0, "±")?;
    let y = g_arg(a, 1, "±")?;
    plus_moins(&x, &y).map(g_toujours).map_err(err)
}

fn plus_moins(x: &Grandeur, y: &Grandeur) -> Result<Grandeur, String> {
    // Valeur sans unité, incertitude avec : la valeur prend l'unité.
    let x = if x.unite.est_vide() && !y.unite.est_vide() && x.dim().est_nulle() {
        Grandeur { unite: y.unite.clone(), ..x.clone() }
    } else {
        x.clone()
    };
    let y = if y.unite.est_vide() && !x.unite.est_vide() {
        Grandeur::new(y.v, x.unite.clone())
    } else {
        y.convertir(&x.unite).map_err(|_| format!(
            "{} ± {} : l'incertitude doit avoir la même dimension que la valeur", x.afficher(), y.afficher()
        ))?
    };
    if y.v < 0.0 {
        return Err(format!("{} ± {} : une incertitude est positive", x.afficher(), y.afficher()));
    }
    let mut g = x.brute();
    if y.v > 0.0 {
        g.inc.push((grandeur::nouvelle_source(), y.v));
        g.inc.sort_by_key(|(i, _)| *i);
    }
    Ok(g)
}

/// grandeur(30, "km/h"), grandeur("9.81 ± 0.02 m/s²"), grandeur(5 m, "cm").
fn grandeur_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a {
        [Value::Str(s)] => lire_grandeur(s).map(g_toujours).map_err(err),
        [v, Value::Str(u)] => {
            let unite = lire_unite(u)?;
            let g = en_grandeur(v).ok_or_else(|| err(format!("grandeur : nombre attendu, pas {}", v.type_name())))?;
            if g.unite.est_vide() && g.dim().est_nulle() {
                Ok(g_toujours(Grandeur { unite, ..g }))
            } else {
                g.convertir(&unite).map(g_toujours).map_err(err)
            }
        }
        [v] => en_grandeur(v).map(g_toujours).ok_or_else(|| err(format!("grandeur : nombre ou texte attendu, pas {}", v.type_name()))),
        _ => Err(err("grandeur(valeur, \"unité\") ou grandeur(\"30 km/h\")")),
    }
}

/// mesure(9.81, 0.02, "m/s²"), mesure(5 m, 1 cm), mesure("9.81 ± 0.02 m/s²"),
/// mesure([valeurs répétées]).
fn mesure_f(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a {
        [Value::Str(s)] => lire_grandeur(s).map(g_toujours).map_err(err),
        [Value::List(_)] => incertitude_type_a(i, a),
        [v, u] => plus_moins(&g_arg(std::slice::from_ref(v), 0, "mesure")?, &g_arg(std::slice::from_ref(u), 0, "mesure")?).map(g_toujours).map_err(err),
        [_, u, Value::Str(un)] => {
            let unite = lire_unite(un)?;
            let x = g_arg(a, 0, "mesure")?;
            let x = if x.unite.est_vide() { Grandeur { unite, ..x } } else { x.convertir(&unite).map_err(err)? };
            plus_moins(&x, &g_arg(std::slice::from_ref(u), 0, "mesure")?).map(g_toujours).map_err(err)
        }
        _ => Err(err("mesure(valeur, incertitude, \"unité\")")),
    }
}

fn convertir(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "convertir")?;
    let u = unite_arg(a, 1, "convertir")?;
    g.convertir(&u).map(g_toujours).map_err(err)
}

fn en_si(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "en_si")?;
    let cible = if g.unite.reperee().is_some() { Unite::de_simple(unite::simple("K").expect("K")) } else { Unite::si(&g.dim()) };
    g.convertir(&cible).map(g_v).map_err(err)
}

/// kg·m/s² → N ; J/N → m ; km/h reste km/h.
fn simplifier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "simplifier")?;
    let d = g.dim();
    if g.unite.parts.len() < 2 || g.unite.a_des_angles() {
        return Ok(g_v(g));
    }
    let cible = match Unite::nommee(&d) {
        Some(u) => u,
        None if d.0.iter().filter(|x| **x != 0).count() <= 1 => Unite::si(&d),
        None => return Ok(g_v(g)),
    };
    g.convertir(&cible).map(g_v).map_err(err)
}

/// Préfixe qui met la valeur entre 1 et 1000 : 0.0047 F → 4.7 mF.
fn prefixer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "prefixe")?;
    let Some(k) = g.unite.parts.iter().position(|(s, p)| s.prefixable() && *p != 0) else { return Ok(g_v(g)) };
    if g.v == 0.0 || !g.v.is_finite() {
        return Ok(g_v(g));
    }
    let (s, p) = g.unite.parts[k].clone();
    // Valeur sans préfixe, puis exposant multiple de 3.
    let base = s.reprefixer(0).ok_or_else(|| err("prefixe : unité sans préfixe introuvable"))?;
    let v0 = g.v * (s.facteur / base.facteur).powi(p as i32);
    // La valeur dans l'unité préfixée vaut v0 / 10^(e·p) : entre 1 et 1000.
    let x = v0.abs().log10() / (3.0 * p as f64);
    let e = if p > 0 { x.floor() } else { x.ceil() } as i32 * 3;
    let e = e.clamp(-30, 30);
    let choisie = base.reprefixer(e).or_else(|| s.reprefixer(0)).unwrap_or(s);
    let mut parts = g.unite.parts.clone();
    parts[k].0 = choisie;
    g.convertir(&Unite { parts }).map(g_v).map_err(err)
}

fn unite_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a.first() {
        // unite("km") : une unité, à multiplier (x * unite("km")).
        Some(Value::Str(s)) => Ok(g_toujours(Grandeur::new(1.0, lire_unite(s)?))),
        Some(v) => Ok(Value::Str(en_grandeur(v).map(|g| g.unite.to_string()).unwrap_or_default())),
        None => Err(err("unite(grandeur) ou unite(\"km\")")),
    }
}

/// Symboles des unités connues, de toutes ou d'une dimension
/// (`unites("longueur")`, `unites(5 m)`).
fn unites(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let dim = match a.first() {
        None => None,
        Some(Value::Str(s)) => Some(dim_de_texte(s)?),
        Some(v) => Some(g_arg(std::slice::from_ref(v), 0, "unites")?.dim()),
    };
    Ok(liste(unite::liste(dim).into_iter().map(Value::Str).collect()))
}

/// Dimension d'un texte : nom de grandeur (« vitesse »), unité (« km/h »,
/// « N » : le newton), ou lettre d'une grandeur de base (« Θ »).
fn dim_de_texte(s: &str) -> FariResult<Dim> {
    if let Some(d) = super::dimension::par_grandeur(s) {
        return Ok(d);
    }
    lire_unite(s).map(|u| u.dim()).or_else(|e| super::dimension::par_symbole(s).ok_or(e))
}

fn dim_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Dim> {
    match a.get(i) {
        Some(Value::Str(s)) => dim_de_texte(s),
        _ => Ok(g_arg(a, i, quoi)?.dim()),
    }
}

fn dimension(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Str(dim_arg(a, 0, "dimension")?.to_string()))
}

fn nature(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let d = dim_arg(a, 0, "nature")?;
    Ok(match d.nature() {
        Some(n) => Value::Str(n.to_string()),
        None if d.est_nulle() => Value::Str("sans dimension".into()),
        None => Value::Null,
    })
}

fn meme_dimension(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(dim_arg(a, 0, "meme_dimension")? == dim_arg(a, 1, "meme_dimension")?))
}

fn est_grandeur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(a.first().is_some_and(super::est_grandeur)))
}

fn est_mesure(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(a.first().and_then(en_grandeur).is_some_and(|g| !g.inc.is_empty())))
}

fn valeur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(g_arg(a, 0, "valeur")?.v))
}

/// Arrondi à n chiffres significatifs, affichés même s'ils sont des zéros.
fn chiffres_significatifs(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "chiffres_significatifs")?;
    let n = a.get(1).and_then(|v| v.to_int()).ok_or_else(|| err("chiffres_significatifs(x, n) : n entier attendu"))?;
    if !(1..=17).contains(&n) {
        return Err(err("chiffres_significatifs : entre 1 et 17 chiffres"));
    }
    let v = if g.v == 0.0 { 0.0 } else { format!("{:.*e}", (n - 1) as usize, g.v).parse().unwrap_or(g.v) };
    Ok(g_toujours(Grandeur { v, chiffres: Some(n as u8), ..g }))
}

// ─── Constantes ──────────────────────────────────────────────────────────

fn constante(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let nom = texte_arg(a, 0, "constante")?;
    match constantes::trouver(nom) {
        Some(c) => Ok(g_v(constantes::valeur(c))),
        None => {
            let mut e = err(format!("constante : « {nom} » inconnue (liste : constantes())"));
            let noms = constantes::CONSTANTES.iter().flat_map(|c| c.noms.iter().copied().chain([c.sym]).chain(c.alias.iter().copied()));
            if let Some(p) = crate::error::suggest(&super::normaliser_espaces(nom), noms) {
                e = e.with_hint(p);
            }
            Err(e)
        }
    }
}

/// { symbole : { valeur, description } }
fn constantes_f(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(dict(constantes::CONSTANTES.iter().map(|c| {
        (c.sym.to_string(), dict(vec![
            ("valeur".into(), g_v(constantes::valeur(c))),
            ("description".into(), Value::Str(c.description.to_string())),
        ]))
    }).collect()))
}

// ─── Incertitudes ────────────────────────────────────────────────────────

fn incertitude(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "incertitude")?;
    Ok(g_v(Grandeur::new(g.u(), g.unite.clone())))
}

fn incertitude_relative(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "incertitude_relative")?;
    if g.v == 0.0 {
        return Err(err("incertitude_relative : valeur nulle"));
    }
    Ok(Value::Float(g.u() / g.v.abs()))
}

/// Incertitude élargie U = k·u (k = 2 par défaut : environ 95 %).
fn incertitude_elargie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "incertitude_elargie")?;
    let k = a.get(1).and_then(|v| v.to_number()).unwrap_or(2.0);
    Ok(g_v(Grandeur::new(k * g.u(), g.unite.clone())))
}

/// Mesures répétées : moyenne ± s/√n (incertitude-type de type A).
fn incertitude_type_a(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = elements(a, "incertitude_type_a")?;
    if xs.len() < 2 {
        return Err(err("incertitude_type_a : au moins deux mesures"));
    }
    let unite = xs[0].unite.clone();
    let vs: Vec<f64> = xs.iter().map(|x| x.convertir(&unite).map(|g| g.v)).collect::<Result<_, _>>().map_err(err)?;
    let n = vs.len() as f64;
    let m = vs.iter().sum::<f64>() / n;
    let s = (vs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    Ok(g_toujours(Grandeur::mesure(m, s / n.sqrt(), unite)))
}

/// Incertitude-type de type B à partir d'une demi-étendue a : a/√3 (loi
/// uniforme, par défaut), a/√6 (triangulaire), a/2 (normale, à 95 %).
fn incertitude_type_b(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "incertitude_type_b")?;
    let loi = match a.get(1) {
        Some(Value::Str(s)) => super::normaliser(s),
        None => "uniforme".into(),
        Some(v) => return Err(err(format!("incertitude_type_b : loi attendue (\"uniforme\", \"triangulaire\", \"normale\"), pas {}", v.type_name()))),
    };
    let k = match loi.as_str() {
        "uniforme" | "rectangulaire" => 3f64.sqrt(),
        "triangulaire" => 6f64.sqrt(),
        "normale" | "gaussienne" => 2.0,
        autre => return Err(err(format!("incertitude_type_b : loi « {autre} » inconnue (uniforme, triangulaire, normale)"))),
    };
    Ok(g_v(Grandeur::new(g.v.abs() / k, g.unite.clone())))
}

/// Lecture sur un appareil gradué : valeur ± graduation/√12.
fn mesure_graduee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = g_arg(a, 0, "mesure_graduee")?;
    let grad = g_arg(a, 1, "mesure_graduee")?;
    let grad = if grad.unite.est_vide() { Grandeur::new(grad.v, v.unite.clone()) } else { grad };
    let u = Grandeur::new(grad.v.abs() / 12f64.sqrt(), grad.unite.clone());
    plus_moins(&v, &u).map(g_toujours).map_err(err)
}

/// |a − b| / √(u(a)² + u(b)²) : compatibles si ≤ 2.
fn z(a: &[Value], quoi: &str) -> FariResult<f64> {
    let x = g_arg(a, 0, quoi)?;
    let y = g_arg(a, 1, quoi)?;
    let y = y.convertir(&x.unite).map_err(err)?;
    let u = (x.u().powi(2) + y.u().powi(2)).sqrt();
    if u == 0.0 {
        return Err(err(format!("{quoi} : il faut au moins une incertitude")));
    }
    Ok((x.v - y.v).abs() / u)
}

fn ecart_normalise(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(z(a, "ecart_normalise")?))
}

fn compatibles(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = a.get(2).and_then(|v| v.to_number()).unwrap_or(2.0);
    Ok(Value::Bool(z(a, "compatibles")? <= k))
}

/// Part de chaque mesure d'origine dans l'incertitude (en %), de la plus
/// grande à la plus petite.
fn bilan(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "bilan_incertitudes")?;
    let total: f64 = g.inc.iter().map(|(_, c)| c * c).sum();
    let mut parts: Vec<(usize, f64, f64)> = g.inc.iter().enumerate().map(|(k, (_, c))| (k + 1, c.abs(), if total > 0.0 { 100.0 * c * c / total } else { 0.0 })).collect();
    parts.sort_by(|x, y| y.2.total_cmp(&x.2));
    Ok(liste(parts.into_iter().map(|(k, c, p)| dict(vec![
        ("source".into(), Value::Int(k as i64)),
        ("contribution".into(), g_v(Grandeur::new(c, g.unite.clone()))),
        ("part".into(), Value::Float((p * 10.0).round() / 10.0)),
    ])).collect()))
}

// ─── Fonctions mathématiques ─────────────────────────────────────────────

fn racine_k(a: &[Value], k: i8, quoi: &str) -> FariResult<Value> {
    let g = g_arg(a, 0, quoi)?;
    if g.v < 0.0 && k % 2 == 0 {
        return Err(err(format!("{quoi} : racine d'une valeur négative ({})", g.afficher())));
    }
    if !g.unite.est_vide() && g.unite.racine(k).is_none() {
        // m³ → m^1.5 n'est pas une unité : les unités de base du SI y aident
        // parfois (L → dm³).
        let si = g.convertir(&Unite::si(&g.dim())).map_err(err)?;
        if si.unite.racine(k).is_some() {
            return racine_k(&[g_v(si)], k, quoi);
        }
    }
    let v = g.v.abs().powf(1.0 / k as f64) * g.v.signum();
    if g.unite.est_vide() {
        let d = if v == 0.0 { 0.0 } else { 1.0 / (k as f64 * v.abs().powi(k as i32 - 1)) };
        return Ok(g_v(Grandeur { v, unite: Unite::vide(), inc: g.inc.iter().map(|(i, c)| (*i, c * d)).collect(), chiffres: None }));
    }
    r(grandeur::puissance(&g, 1.0 / k as f64))
}

fn racine(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    racine_k(a, 2, "racine")
}

fn racine_cubique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    racine_k(a, 3, "racine_cubique")
}

fn racine4(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    racine_k(a, 4, "∜")
}

fn racine_n(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = a.get(1).and_then(|v| v.to_int()).filter(|n| (1..=60).contains(n)).ok_or_else(|| err("racine_n(x, n) : n entier entre 1 et 60"))?;
    racine_k(a, n as i8, "racine_n")
}

fn puissance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    r(grandeur::puissance_mesure(&g_arg(a, 0, "puissance")?, &g_arg(a, 1, "puissance")?))
}

fn absolu(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(g_v(grandeur::absolu(&g_arg(a, 0, "abs")?)))
}

fn signe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "signe")?;
    Ok(Value::Int(if g.si() > 0.0 { 1 } else if g.si() < 0.0 { -1 } else { 0 }))
}

/// Angle en radians (nombre, rad, °, tr…).
fn angle(a: &[Value], quoi: &str) -> FariResult<Grandeur> {
    let g = g_arg(a, 0, quoi)?;
    grandeur::sans_unite(&g).map_err(|_| err(format!("{quoi} : un angle est attendu (rad, °, tr…), pas {} ({})", g.afficher(), grandeur::nature_ou_dim(&g.dim()))))
}

fn trigo(a: &[Value], quoi: &str, f: fn(f64) -> f64, df: fn(f64) -> f64) -> FariResult<Value> {
    r(grandeur::fonction(&angle(a, quoi)?, f, df))
}

fn f_sin(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    trigo(a, "sin", f64::sin, f64::cos)
}

fn f_cos(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    trigo(a, "cos", f64::cos, |x| -x.sin())
}

fn f_tan(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    trigo(a, "tan", f64::tan, |x| 1.0 / x.cos().powi(2))
}

/// Fonction réciproque : le résultat est un angle en radians.
fn reciproque(a: &[Value], quoi: &str, f: fn(f64) -> f64, df: fn(f64) -> f64) -> FariResult<Value> {
    let g = grandeur::sans_unite(&g_arg(a, 0, quoi)?).map_err(err)?;
    let mut x = grandeur::fonction(&g, f, df).map_err(err)?;
    if !x.v.is_finite() {
        return Err(err(format!("{quoi} : valeur hors du domaine ({})", g.afficher())));
    }
    x.unite = Unite::de_simple(unite::simple("rad").expect("rad"));
    Ok(g_v(x))
}

fn f_asin(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    reciproque(a, "asin", f64::asin, |x| 1.0 / (1.0 - x * x).sqrt())
}

fn f_acos(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    reciproque(a, "acos", f64::acos, |x| -1.0 / (1.0 - x * x).sqrt())
}

fn f_atan(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    reciproque(a, "atan", f64::atan, |x| 1.0 / (1.0 + x * x))
}

fn sans_dim(a: &[Value], quoi: &str, f: fn(f64) -> f64, df: fn(f64) -> f64) -> FariResult<Value> {
    let g = g_arg(a, 0, quoi)?;
    let x = grandeur::fonction(&g, f, df).map_err(|e| err(format!("{e} ; {quoi}() s'applique à un nombre sans unité (rapport de deux grandeurs)")))?;
    if !x.v.is_finite() {
        return Err(err(format!("{quoi} : valeur hors du domaine ({})", g.afficher())));
    }
    Ok(g_v(x))
}

fn f_sinh(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "sinh", f64::sinh, f64::cosh)
}

fn f_cosh(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "cosh", f64::cosh, f64::sinh)
}

fn f_tanh(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "tanh", f64::tanh, |x| 1.0 / x.cosh().powi(2))
}

fn f_exp(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "exp", f64::exp, f64::exp)
}

fn f_ln(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "ln", f64::ln, |x| 1.0 / x)
}

fn f_log10(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "log", f64::log10, |x| 1.0 / (x * std::f64::consts::LN_10))
}

fn f_log2(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    sans_dim(a, "log2", f64::log2, |x| 1.0 / (x * std::f64::consts::LN_2))
}

/// Deux grandeurs de même dimension, la seconde dans l'unité de la première.
fn paire(a: &[Value], quoi: &str) -> FariResult<(Grandeur, Grandeur)> {
    let x = g_arg(a, 0, quoi)?;
    let y = g_arg(a, 1, quoi)?;
    let y = if y.unite.est_vide() && y.dim() != x.dim() { y } else { y.convertir(&x.unite).map_err(err)? };
    if x.dim() != y.dim() {
        return Err(err(format!("{quoi} : {} et {} n'ont pas la même dimension", x.afficher(), y.afficher())));
    }
    Ok((x, y))
}

fn atan2(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (y, x) = paire(a, "atan2")?;
    let v = y.v.atan2(x.v);
    let n = x.v * x.v + y.v * y.v;
    let (dy, dx) = if n == 0.0 { (0.0, 0.0) } else { (x.v / n, -y.v / n) };
    let mut g = grandeur::ajouter(&Grandeur { v: 0.0, unite: y.unite.clone(), inc: y.inc.iter().map(|(i, c)| (*i, c * dy)).collect(), chiffres: None },
        &Grandeur { v: 0.0, unite: y.unite.clone(), inc: x.inc.iter().map(|(i, c)| (*i, c * dx)).collect(), chiffres: None }, 1.0).map_err(err)?;
    g.v = v;
    g.unite = Unite::de_simple(unite::simple("rad").expect("rad"));
    Ok(g_v(g))
}

fn hypot(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (x, y) = paire(a, "hypot")?;
    let s = grandeur::ajouter(&grandeur::multiplier(&x, &x).map_err(err)?, &grandeur::multiplier(&y, &y).map_err(err)?, 1.0).map_err(err)?;
    racine_k(&[g_toujours(s)], 2, "hypot")
}

/// Arrondis dans l'unité de la grandeur (l'incertitude est gardée).
fn arrondi_avec(a: &[Value], quoi: &str, f: fn(f64) -> f64) -> FariResult<Value> {
    let g = g_arg(a, 0, quoi)?;
    let n = a.get(1).and_then(|v| v.to_int()).unwrap_or(0).clamp(-15, 15) as i32;
    let p = 10f64.powi(n);
    let v = if n >= 0 { f(g.v * p) / p } else { f(g.v / 10f64.powi(-n)) * 10f64.powi(-n) };
    Ok(g_v(Grandeur { v, chiffres: None, ..g }))
}

fn plancher(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    arrondi_avec(a, "plancher", f64::floor)
}

fn plafond(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    arrondi_avec(a, "plafond", f64::ceil)
}

fn arrondir(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    arrondi_avec(a, "arrondir", f64::round)
}

fn troncature(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    arrondi_avec(a, "troncature", f64::trunc)
}

/// Éléments ramenés à l'unité du premier.
fn dans_l_unite(a: &[Value], quoi: &str) -> FariResult<Vec<Grandeur>> {
    let xs = elements(a, quoi)?;
    let u = xs[0].unite.clone();
    let d = xs[0].dim();
    xs.iter().map(|x| {
        if x.dim() != d {
            return Err(err(format!("{quoi} : {} et {} n'ont pas la même dimension", xs[0].afficher(), x.afficher())));
        }
        x.convertir(&u).map_err(err)
    }).collect()
}

fn extremum(a: &[Value], quoi: &str, plus_grand: bool) -> FariResult<Value> {
    let xs = elements(a, quoi)?;
    let mut m = xs[0].clone();
    for x in &xs[1..] {
        let o = grandeur::comparer(x, &m).map_err(err)?;
        if (plus_grand && o.is_gt()) || (!plus_grand && o.is_lt()) {
            m = x.clone();
        }
    }
    Ok(g_v(m))
}

fn minimum(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    extremum(a, "min", false)
}

fn maximum(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    extremum(a, "max", true)
}

fn somme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = elements(a, "somme")?;
    let mut s = xs[0].clone();
    for x in &xs[1..] {
        s = grandeur::ajouter(&s, x, 1.0).map_err(err)?;
    }
    Ok(g_v(s))
}

/// Moyenne (incertitude propagée) ; marche aussi pour des températures en °C.
fn moyenne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = dans_l_unite(a, "moyenne")?;
    let n = xs.len() as f64;
    let mut inc: std::collections::BTreeMap<u64, f64> = std::collections::BTreeMap::new();
    for x in &xs {
        for (i, c) in &x.inc {
            *inc.entry(*i).or_insert(0.0) += c / n;
        }
    }
    let v = xs.iter().map(|x| x.v).sum::<f64>() / n;
    Ok(g_v(Grandeur { v, unite: xs[0].unite.clone(), inc: inc.into_iter().filter(|(_, c)| *c != 0.0).collect(), chiffres: None }))
}

fn valeurs(a: &[Value], quoi: &str) -> FariResult<(Vec<f64>, Unite)> {
    let xs = dans_l_unite(a, quoi)?;
    let u = xs[0].unite.clone();
    Ok((xs.into_iter().map(|x| x.v).collect(), u))
}

fn mediane(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (mut v, u) = valeurs(a, "mediane")?;
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let m = if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 };
    Ok(g_v(Grandeur::new(m, u)))
}

/// Écart-type d'échantillon (n − 1), comme `ecart_type` des nombres.
fn ecart(a: &[Value], quoi: &str) -> FariResult<(f64, Unite)> {
    let (v, u) = valeurs(a, quoi)?;
    if v.len() < 2 {
        return Err(err(format!("{quoi} : au moins deux valeurs")));
    }
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    Ok((v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0), u))
}

fn ecart_type(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (var, u) = ecart(a, "ecart_type")?;
    // Un écart de températures repérées est en kelvins.
    if u.reperee().is_some() {
        return Ok(g_v(Grandeur::new(var.sqrt() * u.facteur(), Unite::de_simple(unite::simple("K").expect("K")))));
    }
    Ok(g_v(Grandeur::new(var.sqrt(), u)))
}

fn variance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (var, u) = ecart(a, "variance")?;
    if u.reperee().is_some() {
        return Err(err("variance : convertissez d'abord les températures en K"));
    }
    Ok(g_v(Grandeur::new(var, u.puissance(2))))
}

fn sans_dimension_ou(a: &[Value], quoi: &str) -> FariResult<f64> {
    let g = g_arg(a, 0, quoi)?;
    grandeur::sans_unite(&g).map(|g| g.v).map_err(|_| {
        err(format!("{quoi} : {} a une unité ; prenez sa valeur ({}.valeur donne {}) ou convertissez-la d'abord", g.afficher(), g.afficher(), fmt_nombre(g.v)))
    })
}

fn en_entier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Int(sans_dimension_ou(a, "entier")?.trunc() as i64))
}

fn en_reel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(sans_dimension_ou(a, "reel")?))
}

/// attendre(0.5 s) : une durée (en millisecondes si c'est un nombre).
fn attendre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g = g_arg(a, 0, "attendre")?;
    let s = g.convertir(&Unite::de_simple(unite::simple("s").expect("s"))).map_err(|_| err(format!("attendre : une durée est attendue, pas {}", g.afficher())))?;
    let ms = (s.v * 1000.0).round().max(0.0) as u64;
    crate::interruption::dormir(ms)?;
    Ok(Value::Null)
}

// ─── Attributs ───────────────────────────────────────────────────────────

pub const ATTRIBUTS: &[&str] = &["valeur", "unite", "incertitude", "incertitude_relative", "dimension", "nature", "si", "chiffres"];

pub fn attribut(g: &Grandeur, nom: &str) -> FariResult<Value> {
    Ok(match nom {
        "valeur" => Value::Float(g.v),
        "unite" => Value::Str(g.unite.to_string()),
        "incertitude" => g_v(Grandeur::new(g.u(), g.unite.clone())),
        "incertitude_relative" => Value::Float(if g.v == 0.0 { 0.0 } else { g.u() / g.v.abs() }),
        "dimension" => Value::Str(g.dim().to_string()),
        "nature" => match g.dim().nature() {
            Some(n) => Value::Str(n.into()),
            None if g.dim().est_nulle() => Value::Str("sans dimension".into()),
            None => Value::Null,
        },
        "si" => {
            let cible = if g.unite.reperee().is_some() { Unite::de_simple(unite::simple("K").expect("K")) } else { Unite::si(&g.dim()) };
            g.convertir(&cible).map(g_v).map_err(err)?
        }
        "chiffres" => g.chiffres.map_or(Value::Null, |n| Value::Int(n as i64)),
        autre => {
            let mut e = err(format!("Attribut '{autre}' introuvable sur une grandeur."));
            if let Some(p) = crate::error::suggest(autre, ATTRIBUTS.iter().copied()) {
                e = e.with_hint(p);
            }
            return Err(e);
        }
    })
}

