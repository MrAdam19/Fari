//! Le lexer face aux vraies sources Fari du dépôt et à l'ancien découpage en
//! lignes logiques (`preprocess_lines`), qui doit donner le même résultat.

use fari::lexer::{lex, StrPart, Tok, Token};
use fari::parser::preprocess_lines;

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
