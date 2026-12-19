//! Décodage des entités HTML (`decoder_html`), comme le prévoit la norme
//! HTML : les 2 231 entités nommées (`&eacute;`, `&plusmn;`, `&nbsp;`…),
//! les anciennes sans point-virgule (`&eacute`, `&amp`), les numériques
//! (`&#233;`, `&#xE9;`) avec les corrections de la norme (`&#128;` → `€`,
//! codes interdits). Une entité inconnue reste telle quelle. Même résultat
//! que `html.unescape` de Python.

use super::entites_html::ENTITES;

fn entite(nom: &str) -> Option<&'static str> {
    ENTITES.binary_search_by(|(n, _)| n.as_bytes().cmp(nom.as_bytes())).ok().map(|i| ENTITES[i].1)
}

/// Codes 0x80 à 0x9F lus comme Windows-1252, 0 et CR : ce que la norme met
/// à leur place.
fn remplacement(n: u32) -> Option<char> {
    const W1252: [u32; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F,
        0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    match n {
        0 => Some('\u{FFFD}'),
        0x0D => Some('\r'),
        0x80..=0x9F => char::from_u32(W1252[(n - 0x80) as usize]),
        _ => None,
    }
}

/// Codes que la norme supprime : contrôles et non-caractères.
fn interdit(n: u32) -> bool {
    matches!(n, 0x01..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F..=0x9F | 0xFDD0..=0xFDEF) || (n & 0xFFFE) == 0xFFFE
}

fn numerique(chiffres: &str, base: u32) -> String {
    // Au-delà de 0x10FFFF, la valeur exacte importe peu : U+FFFD.
    let n = chiffres.chars().fold(0u32, |n, c| n.saturating_mul(base).saturating_add(c.to_digit(base).unwrap_or(0)).min(0x110000));
    if let Some(c) = remplacement(n) {
        return c.to_string();
    }
    if (0xD800..=0xDFFF).contains(&n) || n > 0x10FFFF {
        return '\u{FFFD}'.to_string();
    }
    if interdit(n) {
        return String::new();
    }
    char::from_u32(n).map(String::from).unwrap_or_default()
}

/// `&nom;` (ou `&nom`) : la valeur, la plus longue entité ancienne en
/// tête suivie du reste, ou le texte d'origine.
fn nommee(nom: &str) -> String {
    if let Some(v) = entite(nom) {
        return v.to_string();
    }
    let bornes: Vec<usize> = nom.char_indices().map(|(i, _)| i).collect();
    for k in (2..bornes.len()).rev() {
        if let Some(v) = entite(&nom[..bornes[k]]) {
            return format!("{v}{}", &nom[bornes[k]..]);
        }
    }
    format!("&{nom}")
}

pub fn decoder(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut sortie = String::with_capacity(s.len());
    let mut reste = s;
    while let Some(i) = reste.find('&') {
        sortie.push_str(&reste[..i]);
        let apres = &reste[i + 1..];
        let (texte, lu) = reference(apres);
        match texte {
            Some(t) => {
                sortie.push_str(&t);
                reste = &apres[lu..];
            }
            None => {
                sortie.push('&');
                reste = apres;
            }
        }
    }
    sortie.push_str(reste);
    sortie
}

/// Référence qui suit un `&` : son texte et sa longueur, s'il y en a une.
fn reference(t: &str) -> (Option<String>, usize) {
    let b = t.as_bytes();
    let fin_pv = |j: usize| if b.get(j) == Some(&b';') { j + 1 } else { j };
    if b.first() == Some(&b'#') {
        let (base, debut) = if matches!(b.get(1), Some(b'x' | b'X')) && b.get(2).is_some_and(u8::is_ascii_hexdigit) { (16, 2) } else { (10, 1) };
        let mut j = debut;
        while b.get(j).is_some_and(|c| if base == 16 { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }) { j += 1; }
        if j == debut {
            return (None, 0);
        }
        return (Some(numerique(&t[debut..j], base)), fin_pv(j));
    }
    let mut fin = 0;
    for (n, (i, c)) in t.char_indices().enumerate() {
        if n == 32 || matches!(c, '\t' | '\n' | '\u{0C}' | ' ' | '<' | '&' | '#' | ';') {
            break;
        }
        fin = i + c.len_utf8();
    }
    if fin == 0 {
        return (None, 0);
    }
    let lu = fin_pv(fin);
    (Some(nommee(&t[..lu])), lu)
}

#[cfg(test)]
mod tests {
    use super::decoder;

    #[test]
    fn comme_la_norme() {
        // Résultats de `html.unescape` (Python 3).
        let cas = [
            ("a &amp; b", "a & b"), ("&lt;p&gt;", "<p>"), ("&eacute;t&eacute;", "été"), ("12 &plusmn; 3", "12 ± 3"),
            ("&nbsp;", "\u{a0}"), ("&#233;&#xE9;&#Xe9;", "ééé"), ("&#128;", "€"), ("&#0;", "\u{fffd}"), ("&#13;", "\r"),
            ("&#1;x", "x"), ("&#xD800;", "\u{fffd}"), ("&#99999999999999;", "\u{fffd}"), ("&#xFFFF;", ""), ("&#65", "A"),
            ("&amp", "&"), ("&ampfoo", "&foo"), ("&notit;", "¬it;"), ("&notin;", "∉"), ("&inconnu;", "&inconnu;"),
            ("&", "&"), ("& b", "& b"), ("&#", "&#"), ("&#x;", "&#x;"), ("&#xg", "&#xg"), ("a&&amp;", "a&&"),
            ("&ThickSpace;", "\u{205f}\u{200a}"), ("&minus;", "−"), ("&copy2019", "©2019"), ("&AMP;", "&"),
            ("&aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;", "&aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;"), ("é&eacute", "éé"),
        ];
        for (t, attendu) in cas {
            assert_eq!(decoder(t), attendu, "{t:?}");
        }
    }
}
