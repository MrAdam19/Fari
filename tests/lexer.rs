//! Le lexer face aux vraies sources Fari du dépôt et à l'ancien découpage en
//! lignes logiques (`preprocess_lines`, conservé en fin de fichier comme
//! référence), qui doit donner le même résultat.

use fari::lexer::{lex, StrPart, Tok, Token};

/// Ligne physique de début de chaque ligne logique, selon le lexer.
fn lignes_lexer(src: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut debut = true;
    for t in lex(src) {
        match t.kind {
            Tok::Newline => debut = true,
            Tok::Eof => {}
            _ if debut => { out.push(t.line); debut = false; }
            _ => {}
        }
    }
    out
}

/// La même chose, selon l'ancien pré-traitement.
fn lignes_preprocess(src: &str) -> Vec<usize> {
    let raw: Vec<String> = src.lines().map(str::to_string).collect();
    preprocess_lines(&raw).iter().enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, _)| i + 1)
        .collect()
}

fn sources() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for dir in ["exemples", "tests/fari"] {
        for e in std::fs::read_dir(root.join(dir)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "fari") {
                out.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    assert!(out.len() >= 6, "sources Fari introuvables");
    out
}

fn verifie_sans_erreur(fichier: &str, jetons: &[Token]) {
    for t in jetons {
        match &t.kind {
            Tok::Unknown(_) | Tok::BadNumber(_) => panic!("{fichier}:{} : {:?}", t.line, t.kind),
            Tok::Str(s) => {
                assert!(s.terminated, "{fichier}:{} : chaîne non fermée", t.line);
                for p in &s.parts {
                    match p {
                        StrPart::Text(_) => {}
                        StrPart::Interp { tokens, closed } => {
                            assert!(closed, "{fichier}:{} : interpolation non fermée", t.line);
                            verifie_sans_erreur(fichier, tokens);
                        }
                        StrPart::TooDeep => panic!("{fichier}:{} : trop imbriqué", t.line),
                    }
                }
            }
            _ => {}
        }
    }
}

#[test]
fn sources_reelles_sans_jeton_derreur() {
    for (f, src) in sources() { verifie_sans_erreur(&f, &lex(&src)); }
}

#[test]
fn sources_reelles_memes_lignes_logiques() {
    for (f, src) in sources() {
        assert_eq!(lignes_lexer(&src), lignes_preprocess(&src), "{f}");
    }
}

#[test]
fn sources_aleatoires_memes_lignes_logiques() {
    // Sans guillemets ni `\` : là, les deux découpages diffèrent volontairement.
    const PIECES: &[&str] = &[
        "\n", "\n", "\r\n", " ", "\t", "# c", "(", ")", "[", "]", "{", "}", ".", "..", "<-", "<", ">=",
        "-", "+<-", "**", "//", "=", "!=", "!", ",", ":", "1", "2.5", "x", "été", "劀", "et", "ou",
        " et ", " ou ", " non ", "savir(", "ci fine", "\u{a0}", "@", "&", "|", "^",
    ];
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed as usize };
    for _ in 0..20_000 {
        let n = rnd() % 30;
        let src: String = (0..n).map(|_| PIECES[rnd() % PIECES.len()]).collect();
        assert_eq!(lignes_lexer(&src), lignes_preprocess(&src), "{src:?}");
    }
}

// ─── Référence : découpage en lignes logiques d'avant le lexer ─────────────

/// Pré-traitement des lignes source AVANT le parsing.
///
/// 1. Supprime les commentaires en fin de ligne (`#` hors chaîne) — ce qui
///    ajoute le support des commentaires *inline*.
/// 2. Fusionne les *lignes logiques* étalées sur plusieurs lignes physiques :
///    crochets/parenthèses/accolades non fermés, opérateur de continuation en
///    fin de ligne (`et`, `ou`, `non`, symbolique), opérateur de continuation
///    en tête de la ligne suivante (`et`, `ou`, `.`, ou un opérateur binaire
///    symbolique `+ - * / % < > = …`), ou `\` explicite. Permet
///    notamment les en-têtes de blocs multi-lignes (`si x > 1 et\n  x < 10:`)
///    et les littéraux/appels multi-lignes dans un en-tête de bloc.
///
/// La **numérotation des lignes est préservée** : le contenu fusionné est placé
/// sur la première ligne physique de la ligne logique, et les lignes consommées
/// sont *blanchies* (chaîne vide). Les diagnostics gardent ainsi des numéros de
/// ligne corrects (cf. Fari 2.7).
fn preprocess_lines(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = lines.iter().map(|l| strip_inline_comment(l)).collect();
    let n = out.len();
    let mut i = 0;
    while i < n {
        if out[i].trim().is_empty() { i += 1; continue; }
        let mut combined = out[i].clone();
        let mut last = i; // dernier index physique consommé par cette ligne logique
        loop {
            // index de la prochaine ligne non vide
            let mut k = last + 1;
            while k < n && out[k].trim().is_empty() { k += 1; }
            let cont = bracket_depth_str(&combined) > 0
                || ends_with_cont_op(&combined)
                || (k < n && starts_with_cont_op(out[k].trim()));
            if !cont || k >= n { break; }
            // retirer un éventuel `\` de continuation explicite
            let mut base = combined.trim_end().to_string();
            if base.ends_with('\\') { base.pop(); }
            let next = out[k].trim();
            // chaînage de méthodes : `recepteur` + `.methode()` se joignent sans
            // espace pour former `recepteur.methode()`.
            let sep = if next.starts_with('.') { "" } else { " " };
            combined = format!("{}{}{}", base.trim_end(), sep, next);
            last = k;
        }
        if last > i {
            out[i] = combined;
            for case in &mut out[(i + 1)..=last] { case.clear(); }
        }
        i = last + 1;
    }
    out
}

/// Supprime le commentaire `#…` en fin de ligne (hors chaîne). Une ligne
/// entièrement commentée devient vide.
fn strip_inline_comment(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut quote = ' ';
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            match c {
                '"' | '\'' => { in_str = true; quote = c; }
                '#' => return line[..i].trim_end().to_string(),
                _ => {}
            }
        }
        i += 1;
    }
    line.to_string()
}

/// Vrai si la ligne (code, déjà sans commentaire) se termine par un opérateur
/// impliquant une continuation sur la ligne suivante. Le `:` final (terminateur
/// d'en-tête de bloc) n'en fait volontairement pas partie.
fn ends_with_cont_op(line: &str) -> bool {
    let t = line.trim_end();
    if t.is_empty() { return false; }
    if t.ends_with('\\') { return true; }
    let last_word = t.rsplit(|c: char| c.is_whitespace()).next().unwrap_or("");
    if matches!(last_word, "et" | "ou" | "non") { return true; }
    // `|` n'en est pas : `|x|` (valeur absolue) finit souvent une ligne.
    matches!(t.chars().last().unwrap(),
        '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | ',' | '&' | '^'
        | '×' | '·' | '÷' | '−' | '≤' | '≥' | '≠' | '∈' | '∉')
}

/// Vrai si la ligne *suivante* débute par un opérateur de continuation à
/// rattacher à la ligne précédente : mots-clefs logiques `et`/`ou`, point de
/// chaînage de méthodes, ou opérateur binaire symbolique
/// (`+ - * / % < > = & ^ × · ÷ ≤ ≥ ≠ ∈ ∉`, y compris les formes deux-caractères `<=`, `==`,
/// `!=`…). Aucun de ces jetons ne peut commencer une instruction valide : une
/// ligne qui débute ainsi prolonge donc l'expression précédente
/// (ex. `total\n  + remise`, `s\n  .trim()`).
fn starts_with_cont_op(line: &str) -> bool {
    let t = line.trim_start();
    if t.is_empty() { return false; }
    let first_word = t.split(|c: char| c.is_whitespace()).next().unwrap_or("");
    if matches!(first_word, "et" | "ou") { return true; }
    let mut cs = t.chars();
    let c0 = cs.next().unwrap();
    // `!` n'est un opérateur que sous la forme `!=`.
    if c0 == '!' { return cs.next() == Some('='); }
    matches!(c0, '.' | '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '&' | '^'
        | '×' | '·' | '÷' | '−' | '≤' | '≥' | '≠' | '∈' | '∉')
}

fn bracket_depth_str(s: &str) -> i32 {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut quote = ' ';
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            match c {
                '"' | '\'' => { in_str = true; quote = c; }
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        i += 1;
    }
    depth
}
