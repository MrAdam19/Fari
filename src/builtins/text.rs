use crate::value::Verrou as _;
use std::sync::Arc;
use std::sync::Mutex;
use crate::error::{FariError, FariResult};
use crate::value::{Value, FariList, FariDict};
use indexmap::IndexMap;

pub fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument texte requis.", fname), line))
}

// ─── Casse ────────────────────────────────────────────────────────────────────

pub fn majuscules(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Str(str_arg(&args, 0, "majuscules", line)?.to_uppercase()))
}
pub fn minuscules(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Str(str_arg(&args, 0, "minuscules", line)?.to_lowercase()))
}
pub fn capitaliser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "capitaliser", line)?;
    let mut c = s.chars();
    Ok(Value::Str(match c.next() { None => String::new(), Some(f) => f.to_uppercase().to_string() + c.as_str() }))
}

// ─── Jointure / Division ─────────────────────────────────────────────────────

pub fn joindre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_display()).collect::<Vec<_>>(),
        _ => return Err(FariError::at("joindre(): liste requise.", line)),
    };
    let sep = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    Ok(Value::Str(list.join(&sep)))
}

pub fn diviser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "diviser", line)?;
    let sep = args.get(1).map(|v| v.to_display());
    let maxn = args.get(2).and_then(|v| v.to_int());
    let parts: Vec<Value> = match (sep, maxn) {
        (None, _) => s.split_whitespace().map(|p| Value::Str(p.to_string())).collect(),
        (Some(ref d), None) => s.split(d.as_str()).map(|p| Value::Str(p.to_string())).collect(),
        (Some(ref d), Some(n)) => s.splitn(n as usize + 1, d.as_str()).map(|p| Value::Str(p.to_string())).collect(),
    };
    Ok(Value::List(FariList(Arc::new(Mutex::new(parts)))))
}

pub fn remplacer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "remplacer", line)?;
    let old = str_arg(&args, 1, "remplacer", line)?;
    let new = str_arg(&args, 2, "remplacer", line)?;
    let count = args.get(3).and_then(|v| v.to_int());
    Ok(Value::Str(match count {
        None => s.replace(&old, &new),
        Some(n) => {
            let mut result = s.clone();
            for _ in 0..n {
                if let Some(pos) = result.find(&old) {
                    result.replace_range(pos..pos + old.len(), &new);
                } else { break; }
            }
            result
        }
    }))
}

pub fn formater(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Str(args.first().map(|v| v.to_display()).unwrap_or_default()))
}

pub fn ord(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "ord", line)?;
    s.chars().next().map(|c| Value::Int(c as i64))
        .ok_or_else(|| FariError::at("ord(): texte vide.", line))
}

pub fn chr(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at("chr(): entier requis.", line))?;
    char::from_u32(n as u32).map(|c| Value::Str(c.to_string()))
        .ok_or_else(|| FariError::at(format!("chr(): {} invalide.", n), line))
}

// ─── Recherche ────────────────────────────────────────────────────────────────

pub fn contient(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let haystack = args.first().map(|v| v.to_display()).unwrap_or_default();
    let needle = str_arg(&args, 1, "contient", line)?;
    Ok(Value::Bool(haystack.contains(needle.as_str())))
}
pub fn commence_par(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "commence_par", line)?;
    let p = str_arg(&args, 1, "commence_par", line)?;
    Ok(Value::Bool(s.starts_with(p.as_str())))
}
pub fn finit_par(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "finit_par", line)?;
    let p = str_arg(&args, 1, "finit_par", line)?;
    Ok(Value::Bool(s.ends_with(p.as_str())))
}
pub fn sous_chaine(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "sous_chaine", line)?;
    let chars: Vec<char> = s.chars().collect();
    let a = (args.get(1).and_then(|v| v.to_int()).unwrap_or(1) - 1).max(0) as usize;
    let b = args.get(2).and_then(|v| v.to_int()).unwrap_or(chars.len() as i64) as usize;
    let start = a.min(chars.len());
    // `.max(start)` : sinon l'indexation panique si `end < start`
    // (ex. `sous_chaine("bonjour", 6, 2)`), au lieu de renvoyer "".
    let end = b.min(chars.len()).max(start);
    Ok(Value::Str(chars[start..end].iter().collect()))
}
pub fn chercher(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Sur une liste : index (base-1) du premier élément égal à la cible, sinon -1
    if let Some(Value::List(l)) = args.first() {
        let needle = args.get(1).cloned().unwrap_or(Value::Null);
        let pos = l.0.verrou().iter().position(|x| x.compare_eq(&needle));
        return Ok(Value::Int(pos.map_or(-1, |i| i as i64 + 1)));
    }
    let s = str_arg(&args, 0, "chercher", line)?;
    let p = str_arg(&args, 1, "chercher", line)?;
    Ok(match s.find(p.as_str()) {
        Some(i) => Value::Int(s[..i].chars().count() as i64 + 1),
        None => Value::Int(-1),
    })
}
pub fn compter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Sur une liste : nombre d'éléments égaux à la cible
    if let Some(Value::List(l)) = args.first() {
        let needle = args.get(1).cloned().unwrap_or(Value::Null);
        let c = l.0.verrou().iter().filter(|x| x.compare_eq(&needle)).count();
        return Ok(Value::Int(c as i64));
    }
    let s = str_arg(&args, 0, "compter", line)?;
    let p = str_arg(&args, 1, "compter", line)?;
    Ok(Value::Int(s.matches(p.as_str()).count() as i64))
}
pub fn compter_mots(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "compter_mots", line)?;
    Ok(Value::Int(s.split_whitespace().count() as i64))
}
pub fn compter_caracteres(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "compter_caracteres", line)?;
    Ok(Value::Int(s.chars().count() as i64))
}

// ─── Alignement ───────────────────────────────────────────────────────────────

pub fn aligner_droite(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "aligner_droite", line)?;
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as usize;
    let fill = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| " ".to_string());
    let fc = fill.chars().next().unwrap_or(' ');
    let len = s.chars().count();
    Ok(Value::Str(if len >= n { s } else { std::iter::repeat_n(fc, n - len).collect::<String>() + &s }))
}
pub fn aligner_gauche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "aligner_gauche", line)?;
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as usize;
    let fill = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| " ".to_string());
    let fc = fill.chars().next().unwrap_or(' ');
    let len = s.chars().count();
    Ok(Value::Str(if len >= n { s.clone() } else { s + &std::iter::repeat_n(fc, n - len).collect::<String>() }))
}
pub fn centrer_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "centrer_texte", line)?;
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(0) as usize;
    let fill = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| " ".to_string());
    let fc = fill.chars().next().unwrap_or(' ');
    let len = s.chars().count();
    if len >= n { return Ok(Value::Str(s)); }
    let left = (n - len) / 2;
    let right = n - len - left;
    Ok(Value::Str(std::iter::repeat_n(fc, left).collect::<String>() + &s + &std::iter::repeat_n(fc, right).collect::<String>()))
}
pub fn tronquer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "tronquer", line)?;
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(80) as usize;
    let suffix = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| "...".to_string());
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= n { return Ok(Value::Str(s)); }
    let trunc: String = chars[..n.saturating_sub(suffix.chars().count())].iter().collect();
    Ok(Value::Str(trunc + &suffix))
}
pub fn epurer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "epurer", line)?;
    Ok(Value::Str(s.trim().to_string()))
}

// ─── NLP simple ──────────────────────────────────────────────────────────────

pub fn sans_accents(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use unicode_normalization::UnicodeNormalization;
    let s = str_arg(&args, 0, "sans_accents", line)?;
    let normalized: String = s.nfd().filter(|c| c.is_ascii() || c.is_alphabetic() && !is_combining(*c)).collect();
    Ok(Value::Str(normalized))
}
fn is_combining(c: char) -> bool {
    ('\u{0300}'..='\u{036f}').contains(&c)
}

pub fn rot13_ou_cesar(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "rot13", line)?;
    let shift = args.get(1).and_then(|v| v.to_int()).unwrap_or(13) as u8;
    let result: String = s.chars().map(|c| {
        if c.is_ascii_alphabetic() {
            let base = if c.is_uppercase() { b'A' } else { b'a' };
            (((c as u8 - base + shift) % 26) + base) as char
        } else { c }
    }).collect();
    Ok(Value::Str(result))
}

pub fn palindrome(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "palindrome", line)?.to_lowercase();
    let clean: String = s.chars().filter(|c| c.is_alphanumeric()).collect();
    let rev: String = clean.chars().rev().collect();
    Ok(Value::Bool(clean == rev))
}

pub fn anagramme(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a: String = str_arg(&args, 0, "anagramme", line)?.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    let b: String = str_arg(&args, 1, "anagramme", line)?.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    let mut ca: Vec<char> = a.chars().collect(); ca.sort();
    let mut cb: Vec<char> = b.chars().collect(); cb.sort();
    Ok(Value::Bool(ca == cb))
}

pub fn distance_levenshtein(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "distance_levenshtein", line)?;
    let t = str_arg(&args, 1, "distance_levenshtein", line)?;
    let s: Vec<char> = s.chars().collect();
    let t: Vec<char> = t.chars().collect();
    let (m, n) = (s.len(), t.len());
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 0..=m { dp[i][0] = i; }
    for j in 0..=n { dp[0][j] = j; }
    for i in 1..=m {
        for j in 1..=n {
            dp[i][j] = if s[i-1] == t[j-1] { dp[i-1][j-1] }
                else { 1 + dp[i-1][j].min(dp[i][j-1]).min(dp[i-1][j-1]) };
        }
    }
    Ok(Value::Int(dp[m][n] as i64))
}

pub fn similarite_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "similarite_texte", line)?;
    let t = str_arg(&args, 1, "similarite_texte", line)?;
    let (m, n) = (s.chars().count(), t.chars().count());
    if m == 0 && n == 0 { return Ok(Value::Float(1.0)); }
    if m == 0 || n == 0 { return Ok(Value::Float(0.0)); }
    let sv: Vec<char> = s.chars().collect();
    let tv: Vec<char> = t.chars().collect();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 0..=m { dp[i][0] = i; }
    for j in 0..=n { dp[0][j] = j; }
    for i in 1..=m {
        for j in 1..=n {
            dp[i][j] = if sv[i-1] == tv[j-1] { dp[i-1][j-1] }
                else { 1 + dp[i-1][j].min(dp[i][j-1]).min(dp[i-1][j-1]) };
        }
    }
    let dist = dp[m][n] as f64;
    Ok(Value::Float(1.0 - dist / m.max(n) as f64))
}

// ─── HTML / URL ───────────────────────────────────────────────────────────────

pub fn encoder_html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "encoder_html", line)?;
    Ok(Value::Str(s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        .replace('"', "&quot;").replace('\'', "&#x27;")))
}
pub fn decoder_html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "decoder_html", line)?;
    Ok(Value::Str(super::html::decoder(&s)))
}
pub fn encoder_url(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "encoder_url", line)?;
    Ok(Value::Str(s.chars().map(|c| {
        if c.is_alphanumeric() || "-_.~".contains(c) { c.to_string() }
        else { format!("%{:02X}", c as u32) }
    }).collect()))
}
pub fn decoder_url(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "decoder_url", line)?;
    let mut result = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i+1..i+3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    result.push(byte as char);
                    i += 3; continue;
                }
            }
        } else if bytes[i] == b'+' { result.push(' '); i += 1; continue; }
        result.push(bytes[i] as char); i += 1;
    }
    Ok(Value::Str(result))
}

// ─── Markdown basique ─────────────────────────────────────────────────────────

pub fn markdown_html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "markdown_vers_html_simple", line)?;
    let mut result = String::new();
    for line in s.lines() {
        let l = if line.starts_with("# ") { format!("<h1>{}</h1>", &line[2..]) }
            else if line.starts_with("## ") { format!("<h2>{}</h2>", &line[3..]) }
            else if line.starts_with("### ") { format!("<h3>{}</h3>", &line[4..]) }
            else if line.starts_with("- ") { format!("<li>{}</li>", &line[2..]) }
            else if line.is_empty() { "<br/>".to_string() }
            else { format!("<p>{}</p>", line) };
        result.push_str(&l); result.push('\n');
    }
    Ok(Value::Str(result))
}

// ─── Enveloppement ────────────────────────────────────────────────────────────

pub fn envelopper_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "envelopper_texte", line)?;
    let width = args.get(1).and_then(|v| v.to_int()).unwrap_or(80) as usize;
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in s.split_whitespace() {
        if current.is_empty() { current.push_str(word); }
        else if current.len() + 1 + word.len() <= width { current.push(' '); current.push_str(word); }
        else { lines.push(std::mem::take(&mut current)); current.push_str(word); }
    }
    if !current.is_empty() { lines.push(current); }
    Ok(Value::Str(lines.join("\n")))
}

pub fn indenter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "indenter", line)?;
    let prefix = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| "    ".to_string());
    Ok(Value::Str(s.lines().map(|l| format!("{}{}", prefix, l)).collect::<Vec<_>>().join("\n")))
}

// ─── Unicode ──────────────────────────────────────────────────────────────────

pub fn unicode_normaliser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use unicode_normalization::UnicodeNormalization;
    let s = str_arg(&args, 0, "unicode_normaliser", line)?;
    let form = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| "NFC".to_string());
    let result = match form.as_str() {
        "NFD" => s.nfd().collect::<String>(),
        "NFKC" => s.nfkc().collect::<String>(),
        "NFKD" => s.nfkd().collect::<String>(),
        _ => s.nfc().collect::<String>(),
    };
    Ok(Value::Str(result))
}

pub fn unicode_nom(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "unicode_nom", line)?;
    let c = s.chars().next().unwrap_or('\0');
    Ok(Value::Str(format!("U+{:04X}", c as u32)))
}

pub fn unicode_categorie(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "unicode_categorie", line)?;
    let c = s.chars().next().unwrap_or('\0');
    let cat = if c.is_alphabetic() { "L" }
        else if c.is_numeric() { "N" }
        else if c.is_whitespace() { "Z" }
        else if c.is_ascii_punctuation() { "P" }
        else { "C" };
    Ok(Value::Str(cat.to_string()))
}

// ─── Email parsing ────────────────────────────────────────────────────────────

pub fn email_analyser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "email_analyser", line)?;
    let mut m = IndexMap::new();
    if let Some(at) = s.rfind('@') {
        m.insert("utilisateur".to_string(), Value::Str(s[..at].to_string()));
        m.insert("domaine".to_string(), Value::Str(s[at+1..].to_string()));
        m.insert("valide".to_string(), Value::Bool(true));
    } else {
        m.insert("valide".to_string(), Value::Bool(false));
    }
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

pub fn email_extraire_adresses(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "email_extraire_adresses", line)?;
    let re = regex::Regex::new(r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}").unwrap();
    let addrs: Vec<Value> = re.find_iter(&s).map(|m| Value::Str(m.as_str().to_string())).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(addrs)))))
}

pub fn valider_carte_bancaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s: String = str_arg(&args, 0, "valider_carte_bancaire", line)?.chars().filter(|c| c.is_numeric()).collect();
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() < 13 { return Ok(Value::Bool(false)); }
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let n = if double { let x = d * 2; if x > 9 { x - 9 } else { x } } else { d };
        sum += n;
        double = !double;
    }
    Ok(Value::Bool(sum.is_multiple_of(10)))
}

// ─── Regex ────────────────────────────────────────────────────────────────────

/// Motif compilé, gardé en mémoire : une boucle qui applique le même motif
/// à chaque ligne d'un fichier ne le recompile pas à chaque tour.
pub(crate) fn motif(nom: &str, p: &str, line: usize) -> FariResult<regex::Regex> {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<String, regex::Regex>> = Default::default();
    }
    if let Some(re) = CACHE.with(|c| c.borrow().get(p).cloned()) {
        return Ok(re);
    }
    let re = regex::Regex::new(p).map_err(|e| {
        let detail = e.to_string();
        let detail = detail.lines().last().unwrap_or("").trim().trim_start_matches("error: ").to_string();
        FariError::at(format!("{nom} : motif « {p} » invalide ({detail})."), line)
    })?;
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 256 { c.clear(); }
        c.insert(p.to_string(), re.clone());
    });
    Ok(re)
}

fn motif_et_texte(args: &[Value], nom: &str, line: usize) -> FariResult<(regex::Regex, String)> {
    let p = str_arg(args, 0, nom, line)?;
    let texte = str_arg(args, 1, nom, line)?;
    Ok((motif(nom, &p, line)?, texte))
}

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList(Arc::new(Mutex::new(v))))
}

fn texte_ou_nul(m: Option<regex::Match>) -> Value {
    m.map_or(Value::Null, |m| Value::Str(m.as_str().to_string()))
}

/// Groupes d'une correspondance (`nul` pour un groupe qui n'a rien pris) ;
/// sans groupe dans le motif, la correspondance entière.
fn groupes(re: &regex::Regex, c: &regex::Captures) -> Value {
    if re.captures_len() == 1 {
        return liste(vec![texte_ou_nul(c.get(0))]);
    }
    liste((1..re.captures_len()).map(|i| texte_ou_nul(c.get(i))).collect())
}

pub fn regex_chercher(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_chercher", line)?;
    Ok(texte_ou_nul(re.find(&texte)))
}

/// `regex_groupes(motif, texte)` : groupes de la première correspondance.
pub fn regex_groupes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_groupes", line)?;
    Ok(re.captures(&texte).map_or(Value::Null, |c| groupes(&re, &c)))
}

/// `regex_groupes_tous(motif, texte)` : groupes de chaque correspondance.
pub fn regex_groupes_tous(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_groupes_tous", line)?;
    Ok(liste(re.captures_iter(&texte).map(|c| groupes(&re, &c)).collect()))
}

pub fn regex_findall(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_trouver_tout", line)?;
    Ok(liste(re.find_iter(&texte).map(|m| Value::Str(m.as_str().to_string())).collect()))
}

/// `regex_diviser(motif, texte)` : morceaux entre les correspondances.
pub fn regex_diviser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_diviser", line)?;
    Ok(liste(re.split(&texte).map(|s| Value::Str(s.to_string())).collect()))
}

/// `regex_remplacer(motif, texte, remplacement)` : `remplacement` est un
/// texte (`$1`, `${nom}` pour les groupes) ou une fonction, qui reçoit la
/// correspondance puis ses groupes (autant que de paramètres) et rend le
/// texte à mettre à la place.
pub fn regex_remplacer(interp: &mut crate::interpreter::Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_remplacer", line)?;
    match args.get(2) {
        Some(Value::Func(f)) => {
            let f = f.clone();
            let n = f.params.len().max(1);
            let possibles = re.captures_len();
            let obligatoires = f.params.iter().filter(|p| !f.defaults.contains_key(*p)).count();
            if obligatoires > possibles {
                return Err(FariError::at(format!(
                    "regex_remplacer : la fonction attend {obligatoires} paramètres, mais elle ne reçoit que la correspondance et {} groupe(s) du motif.",
                    possibles - 1), line));
            }
            let mut sortie = String::with_capacity(texte.len());
            let mut fin = 0;
            for c in re.captures_iter(&texte) {
                let m = c.get(0).expect("correspondance");
                sortie.push_str(&texte[fin..m.start()]);
                let valeurs: Vec<Value> = (0..n.min(possibles)).map(|i| texte_ou_nul(c.get(i))).collect();
                let r = interp.call_user_func(&f, valeurs, line)?;
                sortie.push_str(&interp.display_value(&r));
                fin = m.end();
            }
            sortie.push_str(&texte[fin..]);
            Ok(Value::Str(sortie))
        }
        Some(Value::Str(r)) => Ok(Value::Str(re.replace_all(&texte, r.as_str()).to_string())),
        Some(autre) => Err(FariError::at(format!("regex_remplacer : le remplacement est un texte ou une fonction, pas {}.", autre.type_name()), line)),
        None => Err(FariError::at("regex_remplacer(motif, texte, remplacement) : remplacement manquant.", line)),
    }
}

pub fn regex_teste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "regex_teste", line)?;
    Ok(Value::Bool(re.is_match(&texte)))
}

pub fn regex_groupes_nommes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, texte) = motif_et_texte(&args, "chercher_groupes_nommes", line)?;
    let mut map = IndexMap::new();
    if let Some(caps) = re.captures(&texte) {
        for name in re.capture_names().flatten() {
            if let Some(m) = caps.name(name) {
                map.insert(name.to_string(), Value::Str(m.as_str().to_string()));
            }
        }
    }
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(map)))))
}

// ─── Conversions octets ───────────────────────────────────────────────────────

/// Encodage nommé dans `octets(texte, enc)` et `octets_vers_texte(o, enc)`.
#[derive(Clone, Copy, PartialEq)]
pub enum Encodage { Utf8, Latin1 }

pub fn encodage(v: Option<&Value>, nom: &str, line: usize) -> FariResult<Encodage> {
    let Some(v) = v else { return Ok(Encodage::Utf8) };
    let Value::Str(s) = v else {
        return Err(FariError::at(format!("{nom} : l'encodage est un texte (\"utf-8\" ou \"latin-1\"), pas {}.", v.type_name()), line));
    };
    match s.to_lowercase().replace(['_', ' '], "-").as_str() {
        "utf-8" | "utf8" => Ok(Encodage::Utf8),
        "latin-1" | "latin1" | "iso-8859-1" | "iso8859-1" => Ok(Encodage::Latin1),
        _ => Err(FariError::at(format!("{nom} : encodage « {s} » inconnu (\"utf-8\" ou \"latin-1\")."), line)),
    }
}

/// Octets → texte : UTF-8 (une suite invalide devient « � ») ou latin-1
/// (chaque octet est le caractère de même code).
pub fn decoder_octets(b: &[u8], enc: Encodage) -> String {
    match enc {
        Encodage::Utf8 => String::from_utf8_lossy(b).into_owned(),
        Encodage::Latin1 => b.iter().map(|&o| o as char).collect(),
    }
}

pub fn vers_octets(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "octets", line)?;
    match encodage(args.get(1), "octets", line)? {
        Encodage::Utf8 => Ok(Value::Bytes(s.into_bytes())),
        Encodage::Latin1 => s.chars().map(|c| u8::try_from(c as u32).map_err(|_| {
            FariError::at(format!("octets : « {c} » n'existe pas en latin-1."), line)
        })).collect::<FariResult<Vec<u8>>>().map(Value::Bytes),
    }
}
pub fn octets_vers_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let enc = encodage(args.get(1), "octets_vers_texte", line)?;
    match args.first() {
        Some(Value::Bytes(b)) => Ok(Value::Str(decoder_octets(b, enc))),
        _ => Err(FariError::at("octets_vers_texte(octets, encodage) : octets requis.", line)),
    }
}

// ─── Format numérique ─────────────────────────────────────────────────────────

pub fn en_binaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at("en_binaire(): entier requis.", line))?;
    Ok(Value::Str(format!("{:b}", n)))
}
pub fn en_hexadecimal(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at("en_hexadecimal(): entier requis.", line))?;
    Ok(Value::Str(format!("{:x}", n)))
}
pub fn en_octal(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at("en_octal(): entier requis.", line))?;
    Ok(Value::Str(format!("{:o}", n)))
}
pub fn depuis_binaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "depuis_binaire", line)?;
    i64::from_str_radix(s.trim(), 2).map(Value::Int)
        .map_err(|_| FariError::at(format!("depuis_binaire(): '{}' invalide.", s), line))
}
pub fn depuis_hexadecimal(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "depuis_hexadecimal", line)?.trim_start_matches("0x").to_string();
    i64::from_str_radix(&s, 16).map(Value::Int)
        .map_err(|_| FariError::at(format!("depuis_hexadecimal(): '{}' invalide.", s), line))
}
pub fn depuis_octal(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "depuis_octal", line)?;
    i64::from_str_radix(s.trim(), 8).map(Value::Int)
        .map_err(|_| FariError::at(format!("depuis_octal(): '{}' invalide.", s), line))
}

/// `formater_nombre(n, décimales=2, séparateur=" ", virgule=".")` :
/// `formater_nombre(1234567.891, 2, " ", ",")` → `1 234 567,89`.
pub fn formater_nombre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let decimales = match args.get(1) {
        None | Some(Value::Null) => 2,
        Some(v) => match v.to_int() {
            Some(d) if (0..=100).contains(&d) => d as usize,
            _ => return Err(FariError::at(format!("formater_nombre : nombre de décimales entre 0 et 100 attendu, pas {}.", v.to_display()), line)),
        },
    };
    let texte = |i: usize, defaut: &str| match args.get(i) {
        None | Some(Value::Null) => Ok(defaut.to_string()),
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(v) => Err(FariError::at(format!("formater_nombre : séparateur texte attendu, pas {}.", v.type_name()), line)),
    };
    let sep = texte(2, " ")?;
    let virgule = texte(3, ".")?;
    let (negatif, chiffres) = match args.first() {
        Some(Value::Int(n)) => (*n < 0, format!("{}{}", n.unsigned_abs(), if decimales > 0 { format!(".{}", "0".repeat(decimales)) } else { String::new() })),
        Some(Value::Grand(n)) => (num_traits::Signed::is_negative(n.as_ref()), format!("{}{}", num_traits::Signed::abs(n.as_ref()),
            if decimales > 0 { format!(".{}", "0".repeat(decimales)) } else { String::new() })),
        Some(v) => match v.to_number() {
            Some(x) if x.is_finite() => (x.is_sign_negative(), format!("{:.decimales$}", x.abs())),
            Some(x) => return Ok(Value::Str(x.to_string())),
            None => return Err(FariError::at(format!("formater_nombre : nombre attendu, pas {}.", v.type_name()), line)),
        },
        None => return Err(FariError::at("formater_nombre(n, décimales, séparateur, virgule) : nombre requis.", line)),
    };
    let (entiers, fraction) = chiffres.split_once('.').map_or((chiffres.as_str(), None), |(e, f)| (e, Some(f)));
    let mut s = String::new();
    // « -0.00 » : un nombre arrondi à zéro s'écrit sans signe.
    if negatif && chiffres.bytes().any(|c| c.is_ascii_digit() && c != b'0') { s.push('-'); }
    for (i, c) in entiers.chars().enumerate() {
        if i > 0 && (entiers.len() - i) % 3 == 0 { s.push_str(&sep); }
        s.push(c);
    }
    if let Some(f) = fraction {
        s.push_str(&virgule);
        s.push_str(f);
    }
    Ok(Value::Str(s))
}

pub fn formater_duree(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let secs = args.first().and_then(|v| v.to_int()).unwrap_or(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    Ok(Value::Str(if h > 0 { format!("{}h {:02}m {:02}s", h, m, s) }
        else if m > 0 { format!("{}m {:02}s", m, s) }
        else { format!("{}s", s) }))
}

pub fn compter_bits(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at("compter_bits(): entier requis.", line))?;
    Ok(Value::Int(n.count_ones() as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sous_chaine_bornes_inversees_ne_panique_pas() {
        let args = vec![Value::Str("bonjour".to_string()), Value::Int(6), Value::Int(2)];
        let r = sous_chaine(args, 0).expect("ne doit pas paniquer");
        assert!(matches!(r, Value::Str(ref s) if s.is_empty()));
    }

    #[test]
    fn sous_chaine_bornes_normales_ok() {
        let args = vec![Value::Str("bonjour".to_string()), Value::Int(1), Value::Int(3)];
        let r = sous_chaine(args, 0).expect("valide");
        assert!(matches!(r, Value::Str(ref s) if s == "bon"));
    }
}
