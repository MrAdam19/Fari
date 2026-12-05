//! Expansion des mots d'une commande : accolades, tilde, variables, expressions
//! Fari, captures, découpage en champs, jokers.
//!
//! Règles de découpage (pensées pour éviter les pièges classiques du shell) :
//!
//! - une **valeur Fari** (`$x`, `${expr}`) n'est jamais découpée : un texte
//!   reste un seul argument, même avec des espaces ; une **liste** Fari donne
//!   un argument par élément ;
//! - une **variable d'environnement** et une **capture** `$(…)` hors guillemets
//!   sont découpées aux blancs, comme dans les autres shells ;
//! - entre `"…"`, rien n'est découpé (une liste est jointe par des espaces).
//!
//! Les jokers (`*`, `?`, `[…]`) ne viennent que du texte nu tapé : jamais d'une
//! valeur. Sans correspondance, le motif reste tel quel.

use std::path::Path;

use super::syntaxe::{Mot, Partie};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

/// Nombre maximal de mots produits par les accolades d'un seul mot.
const MAX_ACCOLADES: usize = 100_000;

/// Champ en construction : segments de texte, `actif` si leurs caractères
/// peuvent être des jokers.
#[derive(Clone, Default, Debug)]
struct Champ {
    segments: Vec<(String, bool)>,
    /// Le champ vient (au moins en partie) de guillemets : vide, il compte quand même.
    cite: bool,
}

impl Champ {
    fn pousser(&mut self, t: &str, actif: bool) {
        if t.is_empty() { return; }
        match self.segments.last_mut() {
            Some((s, a)) if *a == actif => s.push_str(t),
            _ => self.segments.push((t.to_string(), actif)),
        }
    }

    fn texte(&self) -> String {
        self.segments.iter().map(|(s, _)| s.as_str()).collect()
    }

    fn est_vide(&self) -> bool {
        self.segments.iter().all(|(s, _)| s.is_empty())
    }

    fn a_jokers(&self) -> bool {
        self.segments.iter().any(|(s, actif)| *actif && s.contains(['*', '?', '[']))
    }
}

/// Résultat d'une variable : valeur Fari, texte d'environnement, ou rien.
enum Valeur {
    Fari(Value),
    Texte(String),
    Rien,
}

/// Développe des mots en arguments.
pub fn mots(interp: &mut Interpreter, mots: &[Mot], ligne: usize) -> FariResult<Vec<String>> {
    let mut out = Vec::new();
    for mot in mots {
        for variante in accolades(mot) {
            out.extend(developper(interp, &variante, true, ligne)?);
        }
    }
    Ok(out)
}

/// Développe un mot en un seul texte (cible de redirection, affectation,
/// document) : ni accolades, ni découpage, ni jokers.
pub fn unique(interp: &mut Interpreter, mot: &Mot, ligne: usize) -> FariResult<String> {
    Ok(developper(interp, mot, false, ligne)?.join(" "))
}

/// Développe des parties citées (corps de document, contenu de `"…"`).
pub fn parties_citees(interp: &mut Interpreter, parties: &[Partie], ligne: usize) -> FariResult<String> {
    let mut s = String::new();
    for p in parties {
        s.push_str(&texte_cite(interp, p, ligne)?);
    }
    Ok(s)
}

fn developper(interp: &mut Interpreter, mot: &Mot, champs_multiples: bool, ligne: usize) -> FariResult<Vec<String>> {
    let mut champs = vec![Champ::default()];
    // Le prochain texte commence un nouveau champ (découpage en cours).
    let mut coupe = false;
    for (i, partie) in mot.parties.iter().enumerate() {
        match partie {
            Partie::Nu(t) => {
                let (tilde, reste) = if i == 0 { tilde(t) } else { (None, t.as_str()) };
                let champ = courant(&mut champs, &mut coupe);
                if let Some(maison) = tilde {
                    champ.pousser(&maison, false);
                    champ.cite = true;
                }
                champ.pousser(reste, champs_multiples);
            }
            Partie::Protege(t) => {
                let champ = courant(&mut champs, &mut coupe);
                champ.pousser(t, false);
                champ.cite = true;
            }
            Partie::Guillemets(ps) => {
                let mut t = String::new();
                for p in ps { t.push_str(&texte_cite(interp, p, ligne)?); }
                let champ = courant(&mut champs, &mut coupe);
                champ.pousser(&t, false);
                champ.cite = true;
            }
            Partie::Variable(nom) => {
                let v = variable(interp, nom);
                inserer(interp, &mut champs, &mut coupe, v, champs_multiples);
            }
            Partie::Expression(e) => {
                let v = Valeur::Fari(expression(interp, e, ligne)?);
                inserer(interp, &mut champs, &mut coupe, v, champs_multiples);
            }
            Partie::Capture(c) => {
                let v = Valeur::Texte(super::capturer(interp, c, ligne)?);
                inserer(interp, &mut champs, &mut coupe, v, champs_multiples);
            }
        }
    }
    let mut out = Vec::new();
    for champ in champs {
        if champ.est_vide() && !champ.cite { continue; }
        if champs_multiples && champ.a_jokers() {
            if let Some(trouves) = jokers(&champ.segments) {
                out.extend(trouves);
                continue;
            }
        }
        out.push(champ.texte());
    }
    Ok(out)
}

/// Champ en cours, en en ouvrant un nouveau si une coupure est en attente.
fn courant<'c>(champs: &'c mut Vec<Champ>, coupe: &mut bool) -> &'c mut Champ {
    if std::mem::take(coupe) { champs.push(Champ::default()); }
    champs.last_mut().expect("au moins un champ")
}

/// Insère une valeur développée hors guillemets.
fn inserer(interp: &mut Interpreter, champs: &mut Vec<Champ>, coupe: &mut bool, v: Valeur, multiples: bool) {
    match v {
        Valeur::Rien => {}
        Valeur::Fari(Value::List(l)) if multiples => {
            let elements: Vec<Value> = l.0.lock().map(|l| l.clone()).unwrap_or_default();
            for (k, e) in elements.iter().enumerate() {
                if k > 0 { *coupe = true; }
                let t = interp.display_value(e);
                let champ = courant(champs, coupe);
                champ.pousser(&t, false);
                champ.cite = true;
            }
        }
        Valeur::Fari(v) => {
            let t = texte_valeur(interp, &v);
            let champ = courant(champs, coupe);
            champ.pousser(&t, false);
            champ.cite |= !t.is_empty();
        }
        Valeur::Texte(t) if !multiples => courant(champs, coupe).pousser(&t, false),
        Valeur::Texte(t) => {
            let blanc = |c: char| c == ' ' || c == '\t' || c == '\n';
            if t.starts_with(blanc) && !champs.last().is_some_and(Champ::est_vide) { *coupe = true; }
            for (k, morceau) in t.split(blanc).filter(|m| !m.is_empty()).enumerate() {
                if k > 0 { *coupe = true; }
                courant(champs, coupe).pousser(morceau, false);
            }
            if t.ends_with(blanc) && !t.trim().is_empty() { *coupe = true; }
        }
    }
}

/// Texte d'une partie entre guillemets.
fn texte_cite(interp: &mut Interpreter, p: &Partie, ligne: usize) -> FariResult<String> {
    Ok(match p {
        Partie::Nu(t) | Partie::Protege(t) => t.clone(),
        Partie::Guillemets(ps) => parties_citees(interp, ps, ligne)?,
        Partie::Variable(nom) => match variable(interp, nom) {
            Valeur::Fari(v) => texte_valeur(interp, &v),
            Valeur::Texte(t) => t,
            Valeur::Rien => String::new(),
        },
        Partie::Expression(e) => {
            let v = expression(interp, e, ligne)?;
            texte_valeur(interp, &v)
        }
        Partie::Capture(c) => super::capturer(interp, c, ligne)?,
    })
}

/// Texte d'une valeur Fari : `nul` est vide, une liste est jointe par des espaces.
fn texte_valeur(interp: &mut Interpreter, v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::List(l) => {
            let elements: Vec<Value> = l.0.lock().map(|l| l.clone()).unwrap_or_default();
            elements.iter().map(|e| interp.display_value(e)).collect::<Vec<_>>().join(" ")
        }
        v => interp.display_value(v),
    }
}

fn variable(interp: &mut Interpreter, nom: &str) -> Valeur {
    let etat = &interp.shell;
    match nom {
        "?" => Valeur::Texte(etat.statut.to_string()),
        "$" => Valeur::Texte(std::process::id().to_string()),
        "!" => etat.dernier_fond.map_or(Valeur::Rien, |p| Valeur::Texte(p.to_string())),
        "#" => Valeur::Texte(etat.arguments.len().saturating_sub(1).to_string()),
        n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => {
            let i = (n.as_bytes()[0] - b'0') as usize;
            etat.arguments.get(i).map_or(Valeur::Rien, |a| Valeur::Fari(Value::Str(a.clone())))
        }
        n => match interp.env.get(n) {
            Some(v) => Valeur::Fari(v),
            None => std::env::var(n).map_or(Valeur::Rien, Valeur::Texte),
        },
    }
}

/// Évalue `${expression}`.
fn expression(interp: &mut Interpreter, e: &str, ligne: usize) -> FariResult<Value> {
    let place = |mut err: FariError| { err.line = Some(ligne); err.message = format!("${{{}}} : {}", e, err.message); err };
    let prog = crate::parser::parse(e).map_err(place)?;
    match prog.as_slice() {
        [crate::ast::Stmt::Expr { expr, .. }] => interp.eval_expr(expr).map_err(place),
        _ => Err(FariError::at(format!("${{{}}} : une expression Fari est attendue", e), ligne)),
    }
}

// ─── Tilde ──────────────────────────────────────────────────────────────────

/// `~`, `~/x`, `~+`, `~-`, `~utilisateur` en tête de mot : (dossier, reste).
fn tilde(t: &str) -> (Option<String>, &str) {
    let Some(apres) = t.strip_prefix('~') else { return (None, t) };
    let fin = apres.find('/').unwrap_or(apres.len());
    let (nom, reste) = apres.split_at(fin);
    let dossier = match nom {
        "" => std::env::var("HOME").ok(),
        "+" => std::env::current_dir().ok().map(|d| d.display().to_string()),
        "-" => std::env::var("OLDPWD").ok(),
        n => dossier_utilisateur(n),
    };
    match dossier {
        Some(d) => (Some(d), reste),
        None => (None, t),
    }
}

/// Dossier personnel d'un utilisateur, d'après `/etc/passwd`.
pub fn dossier_utilisateur(nom: &str) -> Option<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|l| {
        let champs: Vec<&str> = l.split(':').collect();
        (champs.len() >= 6 && champs[0] == nom).then(|| champs[5].to_string())
    })
}

// ─── Accolades ──────────────────────────────────────────────────────────────

/// `a{b,c}d` → `abd acd` ; `{1..3}` → `1 2 3` ; `{a..e..2}` → `a c e`.
/// Seul le texte nu est concerné ; `{}` et `{x}` restent tels quels.
pub fn accolades(mot: &Mot) -> Vec<Mot> {
    let mut out = Vec::new();
    developper_accolades(mot, &mut out);
    out
}

fn developper_accolades(mot: &Mot, out: &mut Vec<Mot>) {
    for (i, p) in mot.parties.iter().enumerate() {
        let Partie::Nu(t) = p else { continue };
        let Some((avant, alternatives, apres)) = premier_groupe(t) else { continue };
        for alt in alternatives {
            if out.len() >= MAX_ACCOLADES { return; }
            let mut parties = mot.parties[..i].to_vec();
            parties.push(Partie::Nu(format!("{avant}{alt}{apres}")));
            parties.extend_from_slice(&mot.parties[i + 1..]);
            developper_accolades(&Mot { parties }, out);
        }
        return;
    }
    out.push(mot.clone());
}

/// Premier groupe d'accolades développable de `t`.
fn premier_groupe(t: &str) -> Option<(String, Vec<String>, String)> {
    let b = t.as_bytes();
    let mut depart = 0;
    while let Some(ouvre) = t[depart..].find('{').map(|n| depart + n) {
        let mut niveau = 0;
        let mut virgules = Vec::new();
        let mut ferme = None;
        for (i, &c) in b.iter().enumerate().skip(ouvre) {
            match c {
                b'{' => niveau += 1,
                b'}' => {
                    niveau -= 1;
                    if niveau == 0 { ferme = Some(i); break; }
                }
                b',' if niveau == 1 => virgules.push(i),
                _ => {}
            }
        }
        let ferme = ferme?;
        let interieur = &t[ouvre + 1..ferme];
        let avant = t[..ouvre].to_string();
        let apres = t[ferme + 1..].to_string();
        if !virgules.is_empty() {
            let mut alts = Vec::new();
            let mut debut = ouvre + 1;
            for v in virgules.into_iter().chain([ferme]) {
                alts.push(t[debut..v].to_string());
                debut = v + 1;
            }
            return Some((avant, alts, apres));
        }
        if let Some(seq) = sequence(interieur) {
            return Some((avant, seq, apres));
        }
        depart = ouvre + 1;
    }
    None
}

/// `1..5`, `5..1`, `01..10`, `1..10..3`, `a..e`.
fn sequence(s: &str) -> Option<Vec<String>> {
    let morceaux: Vec<&str> = s.split("..").collect();
    if !(2..=3).contains(&morceaux.len()) { return None; }
    let pas: i64 = match morceaux.get(2) {
        Some(p) => p.parse::<i64>().ok()?.checked_abs()?.max(1),
        None => 1,
    };
    let (a, b) = (morceaux[0], morceaux[1]);
    if let (Ok(x), Ok(y)) = (a.parse::<i64>(), b.parse::<i64>()) {
        let largeur = if (a.trim_start_matches('-').starts_with('0') && a.trim_start_matches('-').len() > 1)
            || (b.trim_start_matches('-').starts_with('0') && b.trim_start_matches('-').len() > 1) {
            a.len().max(b.len())
        } else { 0 };
        let n = (x.abs_diff(y) / pas as u64) as usize + 1;
        if n > MAX_ACCOLADES { return None; }
        let sens = if y >= x { 1 } else { -1 };
        return Some((0..n as i64).map(|k| {
            let v = x + sens * k * pas;
            if largeur > 0 {
                if v < 0 { format!("-{:0w$}", -v, w = largeur - 1) } else { format!("{:0w$}", v, w = largeur) }
            } else { v.to_string() }
        }).collect());
    }
    let (mut ca, mut cb) = (a.chars(), b.chars());
    let (Some(x), None, Some(y), None) = (ca.next(), ca.next(), cb.next(), cb.next()) else { return None };
    if !x.is_ascii_alphabetic() || !y.is_ascii_alphabetic() { return None; }
    let (x, y) = (x as i64, y as i64);
    let sens = if y >= x { 1 } else { -1 };
    let n = x.abs_diff(y) / pas as u64 + 1;
    Some((0..n as i64).filter_map(|k| char::from_u32((x + sens * k * pas) as u32).map(String::from)).collect())
}

// ─── Jokers ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum Elem {
    Car(char),
    Etoile,
    Un,
    Classe { plages: Vec<(char, char)>, negation: bool },
}

/// Découpe le motif en composants de chemin.
fn compiler(segments: &[(String, bool)]) -> Vec<Vec<Elem>> {
    let mut composants = vec![Vec::new()];
    for (texte, actif) in segments {
        let cs: Vec<char> = texte.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            let elem = match c {
                '/' => { composants.push(Vec::new()); i += 1; continue; }
                '*' if *actif => Elem::Etoile,
                '?' if *actif => Elem::Un,
                '[' if *actif => match classe(&cs[i + 1..]) {
                    Some((e, long)) => { i += long; e }
                    None => Elem::Car('['),
                },
                c => Elem::Car(c),
            };
            if let Some(dernier) = composants.last_mut() { dernier.push(elem); }
            i += 1;
        }
    }
    composants
}

/// `[abc]`, `[a-z]`, `[!x]`, `[^x]` : (classe, caractères lus après `[`).
fn classe(cs: &[char]) -> Option<(Elem, usize)> {
    let mut i = 0;
    let negation = matches!(cs.first(), Some('!' | '^'));
    if negation { i += 1; }
    let mut plages = Vec::new();
    let mut premier = true;
    while i < cs.len() {
        let c = cs[i];
        if c == ']' && !premier {
            return Some((Elem::Classe { plages, negation }, i + 1));
        }
        if c == '/' { return None; }
        if i + 2 < cs.len() && cs[i + 1] == '-' && cs[i + 2] != ']' {
            plages.push((c, cs[i + 2]));
            i += 3;
        } else {
            plages.push((c, c));
            i += 1;
        }
        premier = false;
    }
    None
}

fn accepte(e: &Elem, c: char) -> bool {
    match e {
        Elem::Car(x) => *x == c,
        Elem::Un => true,
        Elem::Classe { plages, negation } => plages.iter().any(|&(a, b)| a <= c && c <= b) != *negation,
        Elem::Etoile => false,
    }
}

/// Correspondance d'un nom avec un composant de motif (retour arrière sur `*`).
fn correspond(motif: &[Elem], nom: &[char]) -> bool {
    let (mut p, mut n) = (0, 0);
    let mut reprise: Option<(usize, usize)> = None;
    while n < nom.len() {
        if p < motif.len() && !matches!(motif[p], Elem::Etoile) && accepte(&motif[p], nom[n]) {
            p += 1;
            n += 1;
        } else if p < motif.len() && matches!(motif[p], Elem::Etoile) {
            reprise = Some((p, n));
            p += 1;
        } else if let Some((rp, rn)) = reprise {
            p = rp + 1;
            n = rn + 1;
            reprise = Some((rp, rn + 1));
        } else {
            return false;
        }
    }
    motif[p..].iter().all(|e| matches!(e, Elem::Etoile))
}

fn litteral(composant: &[Elem]) -> Option<String> {
    composant.iter().map(|e| match e { Elem::Car(c) => Some(*c), _ => None }).collect()
}

/// Chemins correspondant au motif, triés ; `None` s'il n'y en a aucun.
fn jokers(segments: &[(String, bool)]) -> Option<Vec<String>> {
    let composants = compiler(segments);
    let absolu = composants.first().is_some_and(|c| c.is_empty()) && composants.len() > 1;
    let mut chemins = vec![if absolu { "/".to_string() } else { String::new() }];
    let debut = usize::from(absolu);
    let dernier = composants.len() - 1;
    for (k, composant) in composants.iter().enumerate().skip(debut) {
        let fin = k == dernier;
        let mut suivants = Vec::new();
        if let Some(nom) = litteral(composant) {
            for c in &chemins {
                suivants.push(if fin { format!("{c}{nom}") } else { format!("{c}{nom}/") });
            }
        } else {
            let cache = matches!(composant.first(), Some(Elem::Car('.')));
            for c in &chemins {
                let dossier = if c.is_empty() { Path::new(".") } else { Path::new(c.as_str()) };
                let Ok(entrees) = std::fs::read_dir(dossier) else { continue };
                let mut noms: Vec<String> = entrees.filter_map(|e| e.ok())
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|n| cache || !n.starts_with('.'))
                    .filter(|n| correspond(composant, &n.chars().collect::<Vec<_>>()))
                    .collect();
                noms.sort();
                for n in noms {
                    let chemin = format!("{c}{n}");
                    if fin {
                        suivants.push(chemin);
                    } else if Path::new(&chemin).is_dir() {
                        suivants.push(chemin + "/");
                    }
                }
            }
        }
        chemins = suivants;
        if chemins.is_empty() { return None; }
    }
    let mut trouves: Vec<String> = chemins.into_iter()
        .filter(|c| Path::new(c).symlink_metadata().is_ok())
        .collect();
    trouves.sort();
    (!trouves.is_empty()).then_some(trouves)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nus(t: &str) -> Mot { Mot { parties: vec![Partie::Nu(t.to_string())] } }

    fn textes(t: &str) -> Vec<String> {
        accolades(&nus(t)).into_iter().map(|m| m.litteral().unwrap()).collect()
    }

    #[test]
    fn accolades_listes_et_sequences() {
        assert_eq!(textes("a{b,c}d"), ["abd", "acd"]);
        assert_eq!(textes("{1..3}"), ["1", "2", "3"]);
        assert_eq!(textes("{3..1}"), ["3", "2", "1"]);
        assert_eq!(textes("{01..03}"), ["01", "02", "03"]);
        assert_eq!(textes("{1..10..4}"), ["1", "5", "9"]);
        assert_eq!(textes("{a..c}"), ["a", "b", "c"]);
        assert_eq!(textes("{a,b}{1,2}"), ["a1", "a2", "b1", "b2"]);
        assert_eq!(textes("x{a,{b,c}}"), ["xa", "xb", "xc"]);
        assert_eq!(textes("{}"), ["{}"]);
        assert_eq!(textes("{x}"), ["{x}"]);
        assert_eq!(textes("{a,b"), ["{a,b"]);
    }

    #[test]
    fn motifs() {
        let m = |p: &str, n: &str| {
            let c = compiler(&[(p.to_string(), true)]);
            correspond(&c[0], &n.chars().collect::<Vec<_>>())
        };
        assert!(m("*.rs", "main.rs"));
        assert!(!m("*.rs", "main.rsx"));
        assert!(m("a*b*c", "aXbYc"));
        assert!(m("?a", "ba"));
        assert!(m("[a-c]x", "bx"));
        assert!(!m("[!a-c]x", "bx"));
        assert!(m("*", ""));
        assert!(m("é*", "été"));
    }

    #[test]
    fn jokers_sur_le_disque() {
        let dossier = std::env::temp_dir().join(format!("fari_jokers_{}", std::process::id()));
        std::fs::create_dir_all(dossier.join("sous")).unwrap();
        for f in ["a.rs", "b.rs", "c.txt", ".cache.rs", "sous/d.rs"] {
            std::fs::write(dossier.join(f), "").unwrap();
        }
        let base = dossier.display().to_string();
        let j = |p: &str| jokers(&[(format!("{base}/{p}"), true)]).map(|v| v.into_iter().map(|s| s[base.len() + 1..].to_string()).collect::<Vec<_>>());
        assert_eq!(j("*.rs"), Some(vec!["a.rs".to_string(), "b.rs".to_string()]));
        assert_eq!(j(".*.rs"), Some(vec![".cache.rs".to_string()]));
        assert_eq!(j("*/*.rs"), Some(vec!["sous/d.rs".to_string()]));
        assert_eq!(j("*.zip"), None);
        // Un joker protégé (entre guillemets) ne développe rien.
        assert_eq!(jokers(&[(format!("{base}/*.rs"), false)]), None);
        std::fs::remove_dir_all(&dossier).unwrap();
    }

    #[test]
    fn tilde_maison() {
        let maison = std::env::var("HOME").unwrap();
        assert_eq!(tilde("~/x"), (Some(maison.clone()), "/x"));
        assert_eq!(tilde("~"), (Some(maison), ""));
        assert_eq!(tilde("a~"), (None, "a~"));
        assert_eq!(tilde("~personne_inconnue_xyz/a").0, None);
    }
}
