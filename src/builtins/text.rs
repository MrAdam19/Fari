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
        Some(Value::List(l)) => l.elements().iter().map(|v| v.to_display()).collect::<Vec<_>>(),
        _ => return Err(FariError::at("joindre(): liste requise.", line)),
    };
    let sep = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    Ok(Value::Str(list.join(&sep)))
}

pub fn diviser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "diviser", line)?;
    let sep = args.get(1).filter(|v| !matches!(v, Value::Null)).map(|v| v.to_display());
    let maxn = args.get(2).and_then(|v| v.to_int());
    Ok(liste(morceaux(&s, sep.as_deref(), maxn)))
}

/// `diviser(texte, séparateur, n)` : sans séparateur, les mots ; avec `""`,
/// les caractères ; avec `n`, au plus `n` coupures.
pub fn morceaux(s: &str, sep: Option<&str>, maxn: Option<i64>) -> Vec<Value> {
    let texte = |p: &str| Value::Str(p.to_string());
    match (sep, maxn) {
        (None, None) => s.split_whitespace().map(texte).collect(),
        (None, Some(n)) => {
            // Comme Python : les n premiers mots, puis le reste tel quel.
            let mut v = Vec::new();
            let mut reste = s.trim_start();
            while !reste.is_empty() && (v.len() as i64) < n.max(0) {
                let fin = reste.find(char::is_whitespace).unwrap_or(reste.len());
                v.push(texte(&reste[..fin]));
                reste = reste[fin..].trim_start();
            }
            if !reste.is_empty() { v.push(texte(reste)); }
            v
        }
        (Some(""), n) => {
            let c: Vec<char> = s.chars().collect();
            let n = n.map_or(c.len(), |n| (n.max(0) as usize).min(c.len()));
            let mut v: Vec<Value> = c[..n].iter().map(|c| Value::Str(c.to_string())).collect();
            if n < c.len() { v.push(Value::Str(c[n..].iter().collect())); }
            v
        }
        (Some(d), None) => s.split(d).map(texte).collect(),
        (Some(d), Some(n)) => s.splitn(n.max(0) as usize + 1, d).map(texte).collect(),
    }
}

/// `remplacer(texte, ancien, nouveau, n)` : au plus `n` remplacements, de
/// gauche à droite (le texte mis à la place n'est pas relu).
pub fn remplacer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "remplacer", line)?;
    let old = str_arg(&args, 1, "remplacer", line)?;
    let new = str_arg(&args, 2, "remplacer", line)?;
    let count = args.get(3).filter(|v| !matches!(v, Value::Null)).and_then(|v| v.to_int());
    Ok(Value::Str(match count {
        None => s.replace(&old, &new),
        Some(n) if old.is_empty() => {
            // Comme Python : le nouveau texte avant chacun des n premiers caractères.
            let mut r = String::new();
            let mut c = s.chars();
            for _ in 0..n.max(0) {
                r.push_str(&new);
                match c.next() { Some(x) => r.push(x), None => break }
            }
            r.push_str(c.as_str());
            r
        }
        Some(n) => s.replacen(&old, &new, n.max(0) as usize),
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
        let mut pos = None;
        for (i, x) in l.elements().iter().enumerate() {
            if x.egal(&needle).map_err(|e| e.with_line(line))? { pos = Some(i); break; }
        }
        return Ok(Value::Int(pos.map_or(-1, |i| i as i64 + 1)));
    }
    let s = str_arg(&args, 0, "chercher", line)?;
    let p = str_arg(&args, 1, "chercher", line)?;
    Ok(Value::Int(s.find(p.as_str()).map_or(-1, |i| s[..i].chars().count() as i64 + 1)))
}
/// `chercher_dernier(texte, motif)` : position (à partir de 1) de la
/// dernière occurrence, -1 s'il n'y en a pas ; sur une liste, du dernier
/// élément égal.
pub fn chercher_dernier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::List(l)) = args.first() {
        let needle = args.get(1).cloned().unwrap_or(Value::Null);
        let mut pos = None;
        for (i, x) in l.elements().iter().enumerate().rev() {
            if x.egal(&needle).map_err(|e| e.with_line(line))? { pos = Some(i); break; }
        }
        return Ok(Value::Int(pos.map_or(-1, |i| i as i64 + 1)));
    }
    let s = str_arg(&args, 0, "chercher_dernier", line)?;
    let p = str_arg(&args, 1, "chercher_dernier", line)?;
    Ok(Value::Int(s.rfind(p.as_str()).map_or(-1, |i| s[..i].chars().count() as i64 + 1)))
}
pub fn compter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Sur une liste : nombre d'éléments égaux à la cible
    if let Some(Value::List(l)) = args.first() {
        let needle = args.get(1).cloned().unwrap_or(Value::Null);
        let mut c = 0;
        for x in l.elements() {
            if x.egal(&needle).map_err(|e| e.with_line(line))? { c += 1; }
        }
        return Ok(Value::Int(c));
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

/// `supprimer_prefixe(texte, début)` : le texte sans ce début s'il commence
/// par lui, sinon le texte tel quel.
pub fn supprimer_prefixe(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "supprimer_prefixe", line)?;
    let p = str_arg(&args, 1, "supprimer_prefixe", line)?;
    Ok(Value::Str(s.strip_prefix(p.as_str()).map_or(s.clone(), str::to_string)))
}
/// `supprimer_suffixe(texte, fin)`.
pub fn supprimer_suffixe(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "supprimer_suffixe", line)?;
    let p = str_arg(&args, 1, "supprimer_suffixe", line)?;
    Ok(Value::Str(s.strip_suffix(p.as_str()).map_or(s.clone(), str::to_string)))
}

/// `est_lettres`, `est_chiffres`… : vrai si le texte n'est pas vide et que
/// chacun de ses caractères est du genre demandé.
pub fn est_genre(nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, nom, line)?;
    let tous = |f: fn(char) -> bool| !s.is_empty() && s.chars().all(f);
    let casse = |f: fn(char) -> bool| {
        // Au moins une lettre qui a une casse, et toutes dans la bonne.
        let lettres: Vec<char> = s.chars().filter(|c| c.is_uppercase() || c.is_lowercase()).collect();
        !lettres.is_empty() && lettres.into_iter().all(f)
    };
    Ok(Value::Bool(match nom {
        "est_lettres" => tous(char::is_alphabetic),
        "est_chiffres" => tous(|c| c.is_ascii_digit()),
        "est_alphanumerique" => tous(char::is_alphanumeric),
        "est_espaces" => tous(char::is_whitespace),
        "est_majuscules" => casse(char::is_uppercase),
        "est_minuscules" => casse(char::is_lowercase),
        "est_ascii" => s.is_ascii(),
        _ => unreachable!("est_genre({nom})"),
    }))
}

// ─── Alignement ───────────────────────────────────────────────────────────────

/// Largeur demandée en `args[i]` : un nombre négatif compte pour 0.
fn largeur(args: &[Value], i: usize, defaut: usize) -> usize {
    args.get(i).and_then(|v| v.to_int()).map_or(defaut, |n| n.max(0) as usize)
}

/// Caractère de remplissage en `args[i]` (espace par défaut).
fn remplissage(args: &[Value], i: usize) -> char {
    args.get(i).and_then(|v| v.to_display().chars().next()).unwrap_or(' ')
}

pub fn aligner_droite(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "aligner_droite", line)?;
    let (n, fc) = (largeur(&args, 1, 0), remplissage(&args, 2));
    let len = s.chars().count();
    Ok(Value::Str(if len >= n { s } else { std::iter::repeat_n(fc, n - len).collect::<String>() + &s }))
}
pub fn aligner_gauche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "aligner_gauche", line)?;
    let (n, fc) = (largeur(&args, 1, 0), remplissage(&args, 2));
    let len = s.chars().count();
    Ok(Value::Str(if len >= n { s } else { s + &std::iter::repeat_n(fc, n - len).collect::<String>() }))
}
pub fn centrer_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "centrer_texte", line)?;
    let (n, fc) = (largeur(&args, 1, 0), remplissage(&args, 2));
    let len = s.chars().count();
    if len >= n { return Ok(Value::Str(s)); }
    let left = (n - len) / 2;
    let right = n - len - left;
    Ok(Value::Str(std::iter::repeat_n(fc, left).collect::<String>() + &s + &std::iter::repeat_n(fc, right).collect::<String>()))
}
/// `tronquer(texte, n=80, suite="...")` : au plus `n` caractères, `suite`
/// comprise.
pub fn tronquer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "tronquer", line)?;
    let n = largeur(&args, 1, 80);
    let suffix = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| "...".to_string());
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= n { return Ok(Value::Str(s)); }
    let place = suffix.chars().count();
    if n <= place { return Ok(Value::Str(chars[..n].iter().collect())); }
    let trunc: String = chars[..n - place].iter().collect();
    Ok(Value::Str(trunc + &suffix))
}
pub fn epurer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "epurer", line)?;
    Ok(Value::Str(s.trim().to_string()))
}

// ─── NLP simple ──────────────────────────────────────────────────────────────

/// Le texte sans ses signes diacritiques : décomposé (NFD), sans les marques
/// qui s'ajoutent à la lettre (catégorie Mn), puis recomposé.
pub fn sans_diacritiques(s: &str) -> String {
    use icu_properties::{CodePointMapData, props::GeneralCategory};
    use unicode_normalization::UnicodeNormalization;
    let gc = CodePointMapData::<GeneralCategory>::new();
    s.nfd().filter(|&c| gc.get(c) != GeneralCategory::NonspacingMark).nfc().collect()
}

pub fn sans_accents(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Str(sans_diacritiques(&str_arg(&args, 0, "sans_accents", line)?)))
}

/// `chiffre_cesar(texte, décalage=13)` : chaque lettre de A à Z décalée
/// dans l'alphabet (un décalage négatif déchiffre).
pub fn rot13_ou_cesar(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "chiffre_cesar", line)?;
    let shift = args.get(1).and_then(|v| v.to_int()).unwrap_or(13).rem_euclid(26) as u8;
    let result: String = s.chars().map(|c| {
        if c.is_ascii_alphabetic() {
            let base = if c.is_ascii_uppercase() { b'A' } else { b'a' };
            ((c as u8 - base + shift) % 26 + base) as char
        } else { c }
    }).collect();
    Ok(Value::Str(result))
}

/// Lettres et chiffres d'un texte, en minuscules et sans accents : ce que
/// comparent `palindrome` et `anagramme`.
fn lettres_simples(s: &str, chiffres: bool) -> Vec<char> {
    sans_diacritiques(&s.to_lowercase()).chars().filter(|c| c.is_alphabetic() || chiffres && c.is_numeric()).collect()
}

pub fn palindrome(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let clean = lettres_simples(&str_arg(&args, 0, "palindrome", line)?, true);
    Ok(Value::Bool(clean.iter().eq(clean.iter().rev())))
}

pub fn anagramme(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mut ca = lettres_simples(&str_arg(&args, 0, "anagramme", line)?, false);
    let mut cb = lettres_simples(&str_arg(&args, 1, "anagramme", line)?, false);
    ca.sort_unstable();
    cb.sort_unstable();
    Ok(Value::Bool(ca == cb))
}

/// Distance d'édition entre deux suites de caractères : insertions,
/// suppressions et substitutions (deux lignes du tableau suffisent).
fn levenshtein(s: &[char], t: &[char]) -> usize {
    let mut prec: Vec<usize> = (0..=t.len()).collect();
    for (i, cs) in s.iter().enumerate() {
        let mut cour = Vec::with_capacity(t.len() + 1);
        cour.push(i + 1);
        for (j, ct) in t.iter().enumerate() {
            cour.push(if cs == ct { prec[j] } else { 1 + prec[j + 1].min(cour[j]).min(prec[j]) });
        }
        prec = cour;
    }
    prec[t.len()]
}

pub fn distance_levenshtein(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s: Vec<char> = str_arg(&args, 0, "distance_levenshtein", line)?.chars().collect();
    let t: Vec<char> = str_arg(&args, 1, "distance_levenshtein", line)?.chars().collect();
    Ok(Value::Int(levenshtein(&s, &t) as i64))
}

/// `similarite_texte(a, b)` : 1 − distance / longueur du plus long.
pub fn similarite_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s: Vec<char> = str_arg(&args, 0, "similarite_texte", line)?.chars().collect();
    let t: Vec<char> = str_arg(&args, 1, "similarite_texte", line)?.chars().collect();
    let plus_long = s.len().max(t.len());
    if plus_long == 0 { return Ok(Value::Float(1.0)); }
    Ok(Value::Float(1.0 - levenshtein(&s, &t) as f64 / plus_long as f64))
}

// ─── HTML / URL ───────────────────────────────────────────────────────────────

/// `&`, `<`, `>`, `"` et `'` remplacés par leurs entités.
pub fn echapper_html(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            '"' => r.push_str("&quot;"),
            '\'' => r.push_str("&#x27;"),
            _ => r.push(c),
        }
    }
    r
}

pub fn encoder_html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Str(echapper_html(&str_arg(&args, 0, "encoder_html", line)?)))
}
pub fn decoder_html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "decoder_html", line)?;
    Ok(Value::Str(super::html::decoder(&s)))
}

/// Encodage « pourcent » des adresses (RFC 3986) : les octets UTF-8 de tout
/// caractère autre qu'une lettre ou un chiffre ASCII, `-`, `_`, `.`, `~` ou
/// un caractère de `garder` deviennent `%XX`.
pub fn pourcent(s: &str, garder: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || "-_.~".contains(c) || garder.contains(c) {
            r.push(c);
        } else {
            let mut b = [0; 4];
            for o in c.encode_utf8(&mut b).bytes() {
                r.push_str(&format!("%{o:02X}"));
            }
        }
    }
    r
}

/// `encoder_url(texte, garder="")` : `encoder_url("a b/c", "/")` →
/// `a%20b/c`.
pub fn encoder_url(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "encoder_url", line)?;
    let garder = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    Ok(Value::Str(pourcent(&s, &garder)))
}

/// `decoder_url(texte)` : `%XX` redonne l'octet, les octets sont lus en
/// UTF-8, et `+` redevient une espace (formulaires).
pub fn decoder_url(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "decoder_url", line)?;
    let b = s.as_bytes();
    let hexa = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1).copied().and_then(hexa), b.get(i + 2).copied().and_then(hexa)) {
            (b'%', Some(h), Some(l)) => {
                o.push(h * 16 + l);
                i += 3;
            }
            (b'+', _, _) => {
                o.push(b' ');
                i += 1;
            }
            (c, _, _) => {
                o.push(c);
                i += 1;
            }
        }
    }
    Ok(Value::Str(String::from_utf8_lossy(&o).into_owned()))
}

// ─── Markdown ─────────────────────────────────────────────────────────────────

/// `markdown_vers_html_simple(texte)` : titres (`#` à `######`), paragraphes,
/// listes (`-`, `*`, `1.`), blocs de code (```), citations (`>`), lignes
/// horizontales (`---`) ; dans le texte, `**gras**`, `*italique*`,
/// `` `code` `` et `[lien](adresse)`. Le reste du texte est échappé.
pub fn markdown_html(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "markdown_vers_html_simple", line)?;
    let mut html = String::new();
    let mut paragraphe: Vec<&str> = Vec::new();
    let mut liste: Option<&str> = None;
    let mut code: Option<String> = None;
    let fermer = |html: &mut String, paragraphe: &mut Vec<&str>, liste: &mut Option<&str>| {
        if !paragraphe.is_empty() {
            html.push_str(&format!("<p>{}</p>\n", markdown_ligne(&paragraphe.join(" "))));
            paragraphe.clear();
        }
        if let Some(l) = liste.take() { html.push_str(&format!("</{l}>\n")); }
    };
    for l in s.lines() {
        let t = l.trim();
        if let Some(c) = &mut code {
            if t.starts_with("```") {
                html.push_str(&format!("<pre><code>{}</code></pre>\n", echapper_html(c)));
                code = None;
            } else {
                c.push_str(l);
                c.push('\n');
            }
            continue;
        }
        let titre = t.chars().take_while(|&c| c == '#').count();
        let numero = t.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if t.starts_with("```") {
            fermer(&mut html, &mut paragraphe, &mut liste);
            code = Some(String::new());
        } else if t.is_empty() {
            fermer(&mut html, &mut paragraphe, &mut liste);
        } else if (1..=6).contains(&titre) && t[titre..].starts_with(' ') {
            fermer(&mut html, &mut paragraphe, &mut liste);
            html.push_str(&format!("<h{titre}>{}</h{titre}>\n", markdown_ligne(t[titre..].trim())));
        } else if t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*')) {
            fermer(&mut html, &mut paragraphe, &mut liste);
            html.push_str("<hr>\n");
        } else if let Some(c) = t.strip_prefix("> ").or((t == ">").then_some("")) {
            fermer(&mut html, &mut paragraphe, &mut liste);
            html.push_str(&format!("<blockquote>{}</blockquote>\n", markdown_ligne(c)));
        } else if let Some((genre, element)) = t.strip_prefix("- ").or(t.strip_prefix("* ")).map(|e| ("ul", e))
            .or(numero.map(|(_, e)| ("ol", e))) {
            if !paragraphe.is_empty() || liste.is_some_and(|l| l != genre) {
                fermer(&mut html, &mut paragraphe, &mut liste);
            }
            if liste.is_none() {
                html.push_str(&format!("<{genre}>\n"));
                liste = Some(genre);
            }
            html.push_str(&format!("<li>{}</li>\n", markdown_ligne(element)));
        } else {
            if liste.is_some() { fermer(&mut html, &mut paragraphe, &mut liste); }
            paragraphe.push(t);
        }
    }
    if let Some(c) = code { html.push_str(&format!("<pre><code>{}</code></pre>\n", echapper_html(&c))); }
    fermer(&mut html, &mut paragraphe, &mut liste);
    if html.ends_with('\n') { html.pop(); }
    Ok(Value::Str(html))
}

/// Mise en forme dans une ligne de Markdown.
fn markdown_ligne(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut r = String::new();
    let mut i = 0;
    // Position de `motif` après `debut`, s'il y a du texte entre les deux.
    let fin = |motif: &str, debut: usize| -> Option<usize> {
        let m: Vec<char> = motif.chars().collect();
        (debut + 1..=c.len().saturating_sub(m.len())).find(|&j| c[j..j + m.len()] == m[..])
    };
    // `*` ou `_` ouvrant (n fois) : suivi d'un caractère visible ; `_` pas
    // au milieu d'un mot (`nom_de_variable`).
    let ouvre = |i: usize, n: usize| {
        c.get(i + n).is_some_and(|x| !x.is_whitespace())
            && (c[i] == '*' || i == 0 || !c[i - 1].is_alphanumeric())
    };
    while i < c.len() {
        let reste: String = c[i..i + 2.min(c.len() - i)].iter().collect();
        if c[i] == '`' {
            if let Some(j) = fin("`", i) {
                r.push_str(&format!("<code>{}</code>", echapper_html(&c[i + 1..j].iter().collect::<String>())));
                i = j + 1;
                continue;
            }
        } else if (reste == "**" || reste == "__") && ouvre(i, 2) {
            if let Some(j) = fin(&reste, i + 2) {
                r.push_str(&format!("<strong>{}</strong>", markdown_ligne(&c[i + 2..j].iter().collect::<String>())));
                i = j + 2;
                continue;
            }
        } else if (c[i] == '*' || c[i] == '_') && ouvre(i, 1) {
            if let Some(j) = fin(&c[i].to_string(), i + 1) {
                r.push_str(&format!("<em>{}</em>", markdown_ligne(&c[i + 1..j].iter().collect::<String>())));
                i = j + 1;
                continue;
            }
        } else if c[i] == '[' {
            if let Some(j) = fin("](", i) {
                if let Some(k) = fin(")", j + 1) {
                    let texte: String = c[i + 1..j].iter().collect();
                    let adresse: String = c[j + 2..k].iter().collect();
                    r.push_str(&format!("<a href=\"{}\">{}</a>", echapper_html(&adresse), markdown_ligne(&texte)));
                    i = k + 1;
                    continue;
                }
            }
        }
        r.push_str(&echapper_html(&c[i].to_string()));
        i += 1;
    }
    r
}

// ─── Mise en page ─────────────────────────────────────────────────────────────

/// Lignes d'au plus `largeur` caractères, coupées entre les mots (un mot
/// plus long reste entier) ; une ligne vide sépare les paragraphes, qui sont
/// gardés.
fn lignes_enveloppees(s: &str, largeur: usize) -> Vec<String> {
    let mut lignes = Vec::new();
    let mut paragraphe_vide = true;
    for (k, paragraphe) in s.split('\n').collect::<Vec<_>>().split(|l| l.trim().is_empty()).enumerate() {
        if paragraphe.is_empty() { continue; }
        if k > 0 && !paragraphe_vide { lignes.push(String::new()); }
        let mut courante = String::new();
        let mut n = 0;
        for mot in paragraphe.iter().flat_map(|l| l.split_whitespace()) {
            let m = mot.chars().count();
            if n > 0 && n + 1 + m > largeur {
                lignes.push(std::mem::take(&mut courante));
                n = 0;
            }
            if n > 0 {
                courante.push(' ');
                n += 1;
            }
            courante.push_str(mot);
            n += m;
        }
        if n > 0 {
            lignes.push(courante);
            paragraphe_vide = false;
        }
    }
    lignes
}

/// `envelopper_texte(texte, largeur=80)` : le texte coupé en lignes.
pub fn envelopper_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "envelopper_texte", line)?;
    Ok(Value::Str(lignes_enveloppees(&s, largeur(&args, 1, 80)).join("\n")))
}

/// `texte_envelopper_lignes(texte, largeur=80)` : la liste des lignes.
pub fn envelopper_lignes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "texte_envelopper_lignes", line)?;
    Ok(liste(lignes_enveloppees(&s, largeur(&args, 1, 80)).into_iter().map(Value::Str).collect()))
}

/// `texte_indenter(texte, préfixe="    ")` : le préfixe au début de chaque
/// ligne qui n'est pas vide.
pub fn indenter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "texte_indenter", line)?;
    let prefix = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| "    ".to_string());
    Ok(Value::Str(s.split('\n').map(|l| if l.trim().is_empty() { l.to_string() } else { format!("{prefix}{l}") })
        .collect::<Vec<_>>().join("\n")))
}

/// Retire la marge commune à toutes les lignes qui ne sont pas vides (les
/// lignes faites d'espaces deviennent vides).
pub fn dedenter_texte(s: &str) -> String {
    let marge = s.split('\n').filter(|l| !l.trim().is_empty())
        .map(|l| &l[..l.len() - l.trim_start_matches([' ', '\t']).len()])
        .reduce(|a, b| {
            let n = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
            &a[..n]
        })
        .unwrap_or("");
    s.split('\n').map(|l| if l.trim().is_empty() { "" } else { &l[marge.len()..] }).collect::<Vec<_>>().join("\n")
}

/// `texte_dedenter(texte)`.
pub fn dedenter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Str(dedenter_texte(&str_arg(&args, 0, "texte_dedenter", line)?)))
}

/// `titre(texte)` : une majuscule au début de chaque mot (après une espace
/// ou un trait d'union), le reste en minuscules : « Jean-Pierre De L'isle ».
pub fn titre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "titre", line)?;
    let mut r = String::with_capacity(s.len());
    let mut debut = true;
    for c in s.chars() {
        if debut { r.extend(c.to_uppercase()); } else { r.extend(c.to_lowercase()); }
        debut = c.is_whitespace() || c == '-' || (debut && !c.is_alphanumeric());
    }
    Ok(Value::Str(r))
}

// ─── Unicode ──────────────────────────────────────────────────────────────────

/// Le seul caractère de `s`.
fn un_caractere(s: &str, nom: &str, line: usize) -> FariResult<char> {
    let mut c = s.chars();
    match (c.next(), c.next()) {
        (Some(x), None) => Ok(x),
        (None, _) => Err(FariError::at(format!("{nom} : un caractère est attendu, pas un texte vide."), line)),
        (Some(_), Some(_)) => {
            use unicode_normalization::UnicodeNormalization;
            let e = FariError::at(format!("{nom} : un seul caractère est attendu, pas « {s} » ({} caractères).", s.chars().count()), line);
            Err(if s.nfc().count() == 1 {
                e.with_hint("ce caractère est écrit en plusieurs morceaux : unicode_normaliser(c) le rassemble.")
            } else {
                e.with_hint("pour un texte : [unicode_nom(c) por cadhuna c in texte]")
            })
        }
    }
}

pub fn unicode_normaliser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use unicode_normalization::UnicodeNormalization;
    let s = str_arg(&args, 0, "unicode_normaliser", line)?;
    let form = args.get(1).map(|v| v.to_display().to_uppercase()).unwrap_or_else(|| "NFC".to_string());
    Ok(Value::Str(match form.as_str() {
        "NFC" => s.nfc().collect(),
        "NFD" => s.nfd().collect(),
        "NFKC" => s.nfkc().collect(),
        "NFKD" => s.nfkd().collect(),
        _ => return Err(FariError::at(format!("unicode_normaliser : forme « {form} » inconnue (NFC, NFD, NFKC ou NFKD)."), line)),
    }))
}

/// `unicode_nom("é")` → `LATIN SMALL LETTER E WITH ACUTE` (Unicode 17) ;
/// `nul` pour un caractère sans nom (caractère de contrôle, non attribué).
pub fn unicode_nom(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let c = un_caractere(&str_arg(&args, 0, "unicode_nom", line)?, "unicode_nom", line)?;
    Ok(unicode_names2::name(c).map_or(Value::Null, |n| Value::Str(n.to_string())))
}

/// `unicode_caractere("snowman")` → `☃` : majuscules, espaces, `-` et `_`
/// indifférents.
pub fn unicode_caractere(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "unicode_caractere", line)?;
    unicode_names2::character(&nom).map(|c| Value::Str(c.to_string()))
        .ok_or_else(|| FariError::at(format!("unicode_caractere : aucun caractère ne s'appelle « {nom} »."), line))
}

/// `unicode_point("é")` → `U+00E9`.
pub fn unicode_point(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let c = un_caractere(&str_arg(&args, 0, "unicode_point", line)?, "unicode_point", line)?;
    Ok(Value::Str(format!("U+{:04X}", c as u32)))
}

/// `unicode_categorie("é")` → `Ll` : catégorie générale (Lu, Ll, Nd, Po,
/// Zs, Sm…).
pub fn unicode_categorie(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use icu_properties::{CodePointMapData, PropertyNamesShort, props::GeneralCategory};
    let c = un_caractere(&str_arg(&args, 0, "unicode_categorie", line)?, "unicode_categorie", line)?;
    let gc = CodePointMapData::<GeneralCategory>::new().get(c);
    Ok(Value::Str(PropertyNamesShort::<GeneralCategory>::new().get(gc).unwrap_or("Cn").to_string()))
}

/// `graphemes(texte)` : les caractères tels qu'on les voit (une lettre et
/// ses accents, un drapeau, une famille d'émojis…).
pub fn graphemes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use unicode_segmentation::UnicodeSegmentation;
    let s = str_arg(&args, 0, "graphemes", line)?;
    Ok(liste(s.graphemes(true).map(|g| Value::Str(g.to_string())).collect()))
}

/// `largeur_affichage(texte)` : colonnes occupées dans un terminal (2 pour
/// un idéogramme ou un émoji, 0 pour un accent qui se combine).
pub fn largeur_affichage(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use unicode_width::UnicodeWidthStr;
    Ok(Value::Int(str_arg(&args, 0, "largeur_affichage", line)?.width() as i64))
}

// ─── Ordre alphabétique ───────────────────────────────────────────────────────

/// Comparateur ICU de la langue (`"fr"`, `"de"`, `"sv"`…), gardé en mémoire.
fn collateur(langue: &str, line: usize) -> FariResult<std::sync::Arc<icu_collator::CollatorBorrowed<'static>>> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<HashMap<String, std::sync::Arc<icu_collator::CollatorBorrowed<'static>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(c) = cache.verrou().get(langue) { return Ok(c.clone()); }
    let locale: icu_locale_core::Locale = langue.parse()
        .map_err(|_| FariError::at(format!("ordre alphabétique : langue « {langue} » inconnue (\"fr\", \"en\", \"de\"…)."), line))?;
    let c = icu_collator::Collator::try_new((&locale).into(), Default::default())
        .map_err(|_| FariError::at(format!("ordre alphabétique : pas de règles pour « {langue} »."), line))?;
    let c = std::sync::Arc::new(c);
    cache.verrou().insert(langue.to_string(), c.clone());
    Ok(c)
}

fn langue(args: &[Value], i: usize) -> String {
    args.get(i).filter(|v| !matches!(v, Value::Null)).map_or_else(|| "fr".to_string(), |v| v.to_display())
}

/// `comparer_textes(a, b, langue="fr")` : -1, 0 ou 1 selon l'ordre du
/// dictionnaire (accents et majuscules ne départagent qu'à égalité).
pub fn comparer_textes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = str_arg(&args, 0, "comparer_textes", line)?;
    let b = str_arg(&args, 1, "comparer_textes", line)?;
    Ok(Value::Int(collateur(&langue(&args, 2), line)?.compare(&a, &b) as i64))
}

/// `trier_alphabetique(liste, langue="fr")` : `["eau", "été", "Zèbre"]`
/// plutôt que l'ordre des codes (`["Zèbre", "eau", "été"]`).
pub fn trier_alphabetique(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let Some(Value::List(l)) = args.first() else {
        return Err(FariError::at("trier_alphabetique(liste, langue) : une liste est attendue.", line));
    };
    let c = collateur(&langue(&args, 1), line)?;
    let mut v: Vec<(String, Value)> = l.elements().iter().map(|x| (x.to_display(), x.clone())).collect();
    v.sort_by(|(a, _), (b, _)| c.compare(a, b));
    Ok(liste(v.into_iter().map(|(_, x)| x).collect()))
}

// ─── Adresses électroniques ───────────────────────────────────────────────────

/// Règle des formulaires HTML (WHATWG) pour une adresse valide.
const ADRESSE_VALIDE: &str = r"^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$";

/// `email_analyser(adresse)` : `{utilisateur, domaine, valide}`.
pub fn email_analyser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "email_analyser", line)?;
    let s = s.trim();
    let mut m = IndexMap::new();
    if let Some((u, d)) = s.rsplit_once('@') {
        m.insert("utilisateur".to_string(), Value::Str(u.to_string()));
        m.insert("domaine".to_string(), Value::Str(d.to_string()));
    }
    m.insert("valide".to_string(), Value::Bool(motif("email_analyser", ADRESSE_VALIDE, line)?.is_match(s)));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

pub fn email_extraire_adresses(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "email_extraire_adresses", line)?;
    let re = motif("email_extraire_adresses", r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}", line)?;
    Ok(liste(re.find_iter(&s).map(|m| Value::Str(m.as_str().to_string())).collect()))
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

/// `octets(texte, encodage="utf-8")`.
pub fn vers_octets(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "octets", line)?;
    let enc = super::encodage::encodage(args.get(1), "octets", line)?;
    super::encodage::encoder(&s, enc).map(Value::Bytes)
        .map_err(|c| super::encodage::erreur_caractere("octets", c, enc, line))
}

/// `octets_vers_texte(octets, encodage="utf-8")` : un octet qui n'a pas de
/// sens dans l'encodage devient « � ».
pub fn octets_vers_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let enc = super::encodage::encodage(args.get(1), "octets_vers_texte", line)?;
    match args.first() {
        Some(Value::Bytes(b)) => Ok(Value::Str(super::encodage::decoder(b, enc, false).unwrap_or_default())),
        _ => Err(FariError::at("octets_vers_texte(octets, encodage) : octets requis.", line)),
    }
}

// ─── Format numérique ─────────────────────────────────────────────────────────

/// `en_binaire(n)`, `en_octal(n)`, `en_hexadecimal(n)` : chiffres de
/// l'entier dans la base, `-` devant s'il est négatif, sans limite de taille.
fn en_base(args: &[Value], nom: &str, base: u32, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(crate::maths::nombre::grand)
        .ok_or_else(|| FariError::at(format!("{nom}(n) : un entier est attendu."), line))?;
    Ok(Value::Str(n.to_str_radix(base)))
}
pub fn en_binaire(args: Vec<Value>, line: usize) -> FariResult<Value> { en_base(&args, "en_binaire", 2, line) }
pub fn en_hexadecimal(args: Vec<Value>, line: usize) -> FariResult<Value> { en_base(&args, "en_hexadecimal", 16, line) }
pub fn en_octal(args: Vec<Value>, line: usize) -> FariResult<Value> { en_base(&args, "en_octal", 8, line) }

/// `depuis_binaire("-0b1010")`… : espaces autour, signe, préfixe (`0b`,
/// `0o`, `0x`) et `_` entre les chiffres admis ; entier sans limite.
fn depuis_base(args: &[Value], nom: &str, base: u32, prefixe: &str, line: usize) -> FariResult<Value> {
    let s = str_arg(args, 0, nom, line)?;
    let t = s.trim();
    let (negatif, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let t = if t.get(..2).is_some_and(|p| p.eq_ignore_ascii_case(prefixe)) { &t[2..] } else { t };
    let chiffres: String = t.chars().filter(|&c| c != '_').collect();
    let n = (!chiffres.is_empty() && chiffres.chars().all(|c| c.is_digit(base)) && !t.starts_with('_') && !t.ends_with('_'))
        .then(|| num_bigint::BigInt::parse_bytes(chiffres.as_bytes(), base)).flatten()
        .ok_or_else(|| FariError::at(format!("{nom} : « {s} » n'est pas un nombre en base {base}."), line))?;
    Ok(crate::maths::nombre::entier(if negatif { -n } else { n }))
}
pub fn depuis_binaire(args: Vec<Value>, line: usize) -> FariResult<Value> { depuis_base(&args, "depuis_binaire", 2, "0b", line) }
pub fn depuis_hexadecimal(args: Vec<Value>, line: usize) -> FariResult<Value> { depuis_base(&args, "depuis_hexadecimal", 16, "0x", line) }
pub fn depuis_octal(args: Vec<Value>, line: usize) -> FariResult<Value> { depuis_base(&args, "depuis_octal", 8, "0o", line) }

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

/// `formater_duree(secondes)` : `3725` → `1h 02m 05s` (secondes arrondies).
pub fn formater_duree(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let x = match args.first() {
        Some(Value::Int(n)) => *n as f64,
        Some(v) => v.to_number().filter(|x| x.is_finite())
            .ok_or_else(|| FariError::at(format!("formater_duree(secondes) : un nombre est attendu, pas {}.", v.type_name()), line))?,
        None => return Err(FariError::at("formater_duree(secondes) : nombre de secondes manquant.", line)),
    };
    let signe = if x.round() < 0.0 { "-" } else { "" };
    let secs = x.abs().round() as u64;
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    Ok(Value::Str(if h > 0 { format!("{signe}{h}h {m:02}m {s:02}s") }
        else if m > 0 { format!("{signe}{m}m {s:02}s") }
        else { format!("{signe}{s}s") }))
}

/// `compter_bits(n)` : nombre de bits à 1 dans l'écriture binaire de |n|.
pub fn compter_bits(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(crate::maths::nombre::grand)
        .ok_or_else(|| FariError::at("compter_bits(n) : un entier est attendu.", line))?;
    Ok(Value::Int(n.magnitude().count_ones() as i64))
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
