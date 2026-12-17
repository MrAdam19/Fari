//! Harmonie tonale : degrés en chiffres romains (« V7 », « ii », « vii°7 »,
//! « V/V », « bVII », renversements « 6 », « 64 », « 65 », « 43 », « 42 »),
//! chiffrage d'un accord dans une tonalité, progressions.
//!
//! Conventions : majuscule = accord majeur, minuscule = mineur, `°` =
//! diminué, `ø` = demi-diminué, `+` = augmenté. « 7 » ajoute une septième
//! mineure (septième de dominante sur un degré majuscule), « maj7 » une
//! septième majeure. En mineur, les degrés sans altération suivent la gamme
//! mineure naturelle (III, VI, VII), sauf vii° / viiø bâtis sur la sensible.
//! `b` devant un degré l'abaisse par rapport à la gamme majeure de la
//! tonique (bVII, bVI, bIII : notes de la gamme mineure), `#` l'élève par
//! rapport à la gamme de la tonalité.

use super::accord::{self, Accord};
use super::gamme::{self, Gamme};
use super::hauteur::Hauteur;
use super::intervalle::{self, Intervalle};

const CHIFFRES: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

fn iv(s: &str) -> Intervalle {
    intervalle::lire(s).expect("intervalle")
}

/// Gammes de référence d'une tonalité : la sienne (7 notes) et la majeure.
fn echelles(ton: &Gamme) -> (Vec<Hauteur>, Vec<Hauteur>, bool) {
    let maj = Gamme::new(ton.tonique, gamme::type_par_nom("majeur").unwrap());
    let mineur = ton.mineure();
    let propre = if ton.intervalles.len() == 7 {
        ton.notes()
    } else if mineur {
        Gamme::new(ton.tonique, gamme::type_par_nom("mineur").unwrap()).notes()
    } else {
        maj.notes()
    };
    // Mineur harmonique / mélodique : les degrés « sans altération » restent
    // ceux de la mineure naturelle (la sensible vient de V et de vii°).
    let propre = if mineur && ton.intervalles.len() == 7 {
        Gamme::new(ton.tonique, gamme::type_par_nom("mineur").unwrap()).notes()
    } else {
        propre
    };
    (propre, maj.notes(), mineur)
}

fn decaler(h: Hauteur, demi_tons: i32) -> Hauteur {
    Hauteur { alteration: (h.alteration as i32 + demi_tons).clamp(-3, 3) as i8, ..h }
}

/// Accord d'un degré chiffré dans une tonalité : `accord_de_degre("V7", do majeur)` = Sol7.
pub fn accord_de_degre(texte: &str, ton: &Gamme) -> Option<Accord> {
    let t = texte.trim();
    // Accord secondaire : « V7/V », « vii°7/ii ».
    if let Some(i) = t.find('/') {
        let (a, b) = (&t[..i], &t[i + 1..]);
        if b.trim_start_matches(['b', '#', '♭', '♯']).starts_with(['I', 'V', 'i', 'v', 'N']) {
            let cible = accord_de_degre(b, ton)?;
            let mineur = cible.intervalles.iter().any(|x| *x == iv("3m"));
            let ton2 = Gamme::new(cible.fondamentale, gamme::type_par_nom(if mineur { "mineur" } else { "majeur" })?);
            return accord_de_degre(a, &ton2);
        }
    }
    let t = t.replace('♭', "b").replace('♯', "#");
    let mut reste: &str = &t;
    let mut alteration = 0i32;
    loop {
        if let Some(r) = reste.strip_prefix('b') {
            alteration -= 1;
            reste = r;
        } else if let Some(r) = reste.strip_prefix('#') {
            alteration += 1;
            reste = r;
        } else {
            break;
        }
    }
    let (propre, maj, mineur) = echelles(ton);
    // Napolitaine (bII majeur) et sixtes augmentées.
    for (nom, ivs, suffixe) in [
        ("It", &["1", "3M", "6A"][..], "6+(it)"),
        ("Fr", &["1", "3M", "4A", "6A"][..], "6+(fr)"),
        ("Ger", &["1", "3M", "5J", "6A"][..], "6+(al)"),
        ("Al", &["1", "3M", "5J", "6A"][..], "6+(al)"),
    ] {
        if let Some(r) = reste.strip_prefix(nom) {
            if !(r.is_empty() || r == "6" || r == "+6") {
                return None;
            }
            let racine = decaler(maj[5], -1);
            let mut a = Accord::depuis_intervalles(racine, ivs.iter().map(|s| iv(s)).collect());
            a.suffixe = suffixe.to_string();
            return Some(a);
        }
    }
    if let Some(r) = reste.strip_prefix('N') {
        let a = accord::lire(&decaler(maj[1], -1).nom_majuscule(true).to_string())?;
        return match r {
            "" => Some(a),
            "6" => Some(a.renverser(1)),
            _ => None,
        };
    }
    // Chiffre romain.
    let haut = reste.to_uppercase();
    let (degre, n) = CHIFFRES.iter().enumerate().rev().filter(|(_, c)| haut.starts_with(*c)).max_by_key(|(_, c)| c.len()).map(|(i, c)| (i, c.len()))?;
    let numeral = &reste[..n];
    let majuscule = numeral.chars().all(|c| c.is_uppercase());
    if !majuscule && !numeral.chars().all(|c| c.is_lowercase()) {
        return None;
    }
    let mut r = &reste[n..];
    let mut qualite = if majuscule { "maj" } else { "min" };
    for (p, q) in [("dim", "dim"), ("°", "dim"), ("o", "dim"), ("ø", "demi"), ("Ø", "demi"), ("aug", "aug"), ("+", "aug")] {
        if let Some(x) = r.strip_prefix(p) {
            qualite = q;
            r = x;
            break;
        }
    }
    // Fondamentale.
    let racine = if alteration < 0 {
        decaler(maj[degre], alteration)
    } else if alteration > 0 {
        decaler(propre[degre], alteration)
    } else if mineur && degre == 6 && matches!(qualite, "dim" | "demi") {
        maj[6]
    } else {
        propre[degre]
    };
    // Chiffrage : renversements et septième.
    let (septieme, renv, ext) = match r {
        "" => (false, 0, ""),
        "6" => (false, 1, ""),
        "64" | "6/4" => (false, 2, ""),
        "7" => (true, 0, ""),
        "65" | "6/5" => (true, 1, ""),
        "43" | "4/3" => (true, 2, ""),
        "42" | "4/2" | "2" => (true, 3, ""),
        autre => (false, 0, autre),
    };
    let ext_maj7 = matches!(ext, "maj7" | "M7" | "Δ" | "Δ7" | "7M");
    let suffixe = match qualite {
        "maj" => {
            if ext_maj7 { "maj7".to_string() } else if septieme { "7".into() } else { ext.to_string() }
        }
        "min" => {
            if ext_maj7 { "m(maj7)".into() } else if septieme { "m7".into() } else { format!("m{ext}") }
        }
        "dim" => if septieme || ext == "7" { "dim7".into() } else { format!("dim{ext}") },
        "demi" => "m7b5".into(),
        _ => if septieme || ext == "7" { "aug7".into() } else { format!("aug{ext}") },
    };
    let mut a = accord::lire(&format!("{}{}", racine.nom_majuscule(true), suffixe))?;
    a.fondamentale = racine;
    if renv > 0 {
        a = a.renverser(renv);
    }
    Some(a)
}

fn chiffre(degre: usize, majuscule: bool) -> String {
    if majuscule { CHIFFRES[degre].to_string() } else { CHIFFRES[degre].to_lowercase() }
}

/// Chiffrage d'un accord dans une tonalité : Sol7 en do majeur → « V7 »,
/// Ré7 → « V7/V », Sib → « bVII », Sol7/Si → « V65 ».
pub fn chiffrage(a: &Accord, ton: &Gamme) -> String {
    let (propre, _, mineur) = echelles(ton);
    let r = a.fondamentale;
    let degre = (r.lettre as i32 - ton.tonique.lettre as i32).rem_euclid(7) as usize;
    let a_ = |s: &str| a.intervalles.contains(&iv(s));
    let tierce_min = a_("3m") && !a_("3M");
    let dim = tierce_min && a_("5d");
    let demi = dim && a_("7m");
    let aug = a_("3M") && a_("5A");
    let sept = a_("7m") || a_("7M") || a_("7d");
    let mut ecart = (r.classe() - propre[degre].classe() + 6).rem_euclid(12) - 6;
    if mineur && degre == 6 && ecart == 1 && dim {
        ecart = 0;
    }
    let mut s = if ecart > 0 { "#".repeat(ecart as usize) } else { "b".repeat((-ecart) as usize) };
    s.push_str(&chiffre(degre, !tierce_min));
    if demi {
        s.push('ø');
    } else if dim {
        s.push('°');
    } else if aug {
        s.push('+');
    }
    // Renversement d'après la basse.
    let renv = match a.basse {
        Some(b) => {
            let racine_notes: Vec<Hauteur> = a.intervalles.iter().map(|i| i.appliquer(&a.fondamentale.placee())).collect();
            racine_notes.iter().position(|h| h.classe() == b.classe()).unwrap_or(0)
        }
        None => 0,
    };
    if sept {
        if a_("7M") && !tierce_min && renv == 0 {
            s.push_str("maj7");
        } else if a_("7M") && tierce_min && renv == 0 {
            s.push_str("(maj7)");
        } else {
            s.push_str(["7", "65", "43", "42"][renv.min(3)]);
        }
        for (x, txt) in [("9M", "9"), ("9m", "b9"), ("9A", "#9"), ("11J", "11"), ("11A", "#11"), ("13M", "13"), ("13m", "b13")] {
            if a_(x) && renv == 0 {
                if s.ends_with('7') && matches!(txt, "9" | "11" | "13") && !s.ends_with("maj7") {
                    s.pop();
                    s.push_str(txt);
                } else {
                    s.push_str(txt);
                }
            }
        }
    } else {
        match renv {
            1 => s.push('6'),
            2 => s.push_str("64"),
            _ => {}
        }
    }
    if a_("4J") && !a_("3M") && !a_("3m") {
        s.push_str("sus4");
    }
    // Dominante secondaire : accord majeur (ou de septième de dominante) non
    // diatonique dont la fondamentale est la quinte d'un degré de la gamme.
    let diatonique = ton.intervalles.len() == 7 && {
        let accords = ton.accords(if sept { 4 } else { 3 });
        accords.get(degre).is_some_and(|d| d.fondamentale.classe() == r.classe() && d.intervalles == a.intervalles)
    };
    let dominante = a.intervalles == vec![Intervalle::UNISSON, iv("3M"), iv("5J")] || a.intervalles == vec![Intervalle::UNISSON, iv("3M"), iv("5J"), iv("7m")];
    let sensible = dim && (a.intervalles.len() == 3 || a_("7d") || demi);
    if !diatonique && (dominante || sensible) {
        let cible = if dominante { iv("-5J").appliquer(&r) } else { iv("2m").appliquer(&r) };
        let d = (cible.lettre as i32 - ton.tonique.lettre as i32).rem_euclid(7) as usize;
        if d != 0 && propre[d].classe() == cible.classe() {
            let triade = ton.accords(3).get(d).cloned();
            if let Some(t) = triade {
                let tmin = t.intervalles.contains(&iv("3m"));
                let tdim = tmin && t.intervalles.contains(&iv("5d"));
                if !tdim {
                    let fig = if sept { ["7", "65", "43", "42"][renv.min(3)] } else { ["", "6", "64"][renv.min(2)] };
                    let tete = if dominante {
                        format!("V{fig}")
                    } else if demi {
                        format!("viiø{fig}")
                    } else {
                        format!("vii°{fig}")
                    };
                    return format!("{tete}/{}", chiffre(d, !tmin));
                }
            }
        }
    }
    s
}

/// Progressions nommées.
pub fn progression_nommee(nom: &str) -> Option<&'static str> {
    Some(match crate::jeu::couleur::normaliser_nom(nom).as_str() {
        "pop" | "axe" | "axis" => "I V vi IV",
        "annees_50" | "50s" | "doo_wop" => "I vi IV V",
        "blues" | "blues_12" | "douze_mesures" => "I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7",
        "blues_rapide" | "quick_change" => "I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7",
        "jazz" | "ii_v_i" | "2_5_1" | "deux_cinq_un" => "ii7 V7 Imaj7",
        "anatole" | "rythm_changes" | "turnaround" => "I vi ii V",
        "canon" | "pachelbel" => "I V vi iii IV I IV V",
        "andalouse" | "andalusian" => "i bVII bVI V",
        "cadence_parfaite" | "parfaite" | "authentique" => "V I",
        "cadence_plagale" | "plagale" => "IV I",
        "cadence_rompue" | "rompue" | "evitee" => "V vi",
        "demi_cadence" | "cadence_suspendue" | "suspendue" => "I V",
        "cadence_complete" | "cadence" => "I IV V7 I",
        "anglaise" | "cadence_anglaise" => "ii6 V7 I",
        "folia" | "la_folia" => "i V i bVII bIII bVII i V",
        "romanesca" => "III VII i V III VII i V",
        "montee_chromatique" => "I #i° ii #ii° iii IV",
        _ => return None,
    })
}

pub const PROGRESSIONS: &str = "pop, annees_50, blues, blues_rapide, jazz, anatole, canon, andalouse, folia, romanesca, cadence_parfaite, cadence_plagale, cadence_rompue, demi_cadence, cadence_complete, anglaise";

/// Progression : degrés (« I V vi IV ») ou symboles (« Do Sol Lam Fa »),
/// séparés par des espaces, des « | » ou des virgules.
pub fn progression(texte: &str, ton: &Gamme) -> Result<Vec<Accord>, String> {
    // Un nom (« jazz », « ii_v_i ») est un seul mot ; « ii V I » s'écrit en degrés.
    let texte = if texte.split_whitespace().count() == 1 { progression_nommee(texte).unwrap_or(texte) } else { texte };
    let mut v = Vec::new();
    for mot in texte.split(|c: char| c.is_whitespace() || c == '|' || c == ',' || c == '–').filter(|m| !m.is_empty() && *m != "-") {
        let un = |m: &str| accord_de_degre(m, ton).or_else(|| accord::lire(m));
        if let Some(a) = un(mot) {
            v.push(a);
            continue;
        }
        // « I-V-vi-IV » : degrés (ou accords) liés par des tirets.
        let parts: Vec<Option<Accord>> = mot.split('-').filter(|m| !m.is_empty()).map(un).collect();
        if parts.len() > 1 && parts.iter().all(Option::is_some) {
            v.extend(parts.into_iter().flatten());
            continue;
        }
        return Err(format!("« {mot} » n'est ni un degré (I, ii, V7, vii°…) ni un accord (Do, Rém7…)."));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ton(s: &str) -> Gamme {
        gamme::lire(s).unwrap()
    }

    fn sym(t: &str, k: &str) -> String {
        accord_de_degre(t, &ton(k)).map(|a| a.symbole(false)).unwrap_or_else(|| "?".into())
    }

    #[test]
    fn degres_vers_accords() {
        assert_eq!(sym("I", "do majeur"), "Do");
        assert_eq!(sym("ii", "do majeur"), "Rém");
        assert_eq!(sym("V7", "do majeur"), "Sol7");
        assert_eq!(sym("vii°", "do majeur"), "Sidim");
        assert_eq!(sym("viiø7", "do majeur"), "Sim7b5");
        assert_eq!(sym("Imaj7", "do majeur"), "Domaj7");
        assert_eq!(sym("V/V", "do majeur"), "Ré");
        let p: Vec<String> = progression("I-V-vi-IV", &ton("sol majeur")).unwrap().iter().map(|a| a.symbole(false)).collect();
        assert_eq!(p, ["Sol", "Ré", "Mim", "Do"]);
        assert_eq!(sym("V7/ii", "do majeur"), "La7");
        assert_eq!(sym("bVII", "do majeur"), "Sib");
        assert_eq!(sym("V65", "do majeur"), "Sol7/Si");
        assert_eq!(sym("I6", "do majeur"), "Do/Mi");
        assert_eq!(sym("i", "la mineur"), "Lam");
        assert_eq!(sym("V7", "la mineur"), "Mi7");
        assert_eq!(sym("VII", "la mineur"), "Sol");
        assert_eq!(sym("vii°7", "la mineur"), "Sol#dim7");
        assert_eq!(sym("bVI", "la mineur"), "Fa");
        assert_eq!(sym("N6", "do majeur"), "Réb/Fa");
        assert_eq!(sym("ii7", "sib majeur"), "Dom7");
        assert_eq!(sym("V9", "do majeur"), "Sol9");
    }

    #[test]
    fn chiffrages() {
        let c = |s: &str, k: &str| chiffrage(&accord::lire(s).unwrap(), &ton(k));
        assert_eq!(c("Sol7", "do majeur"), "V7");
        assert_eq!(c("Rém7", "do majeur"), "ii7");
        assert_eq!(c("Domaj7", "do majeur"), "Imaj7");
        assert_eq!(c("Ré7", "do majeur"), "V7/V");
        assert_eq!(c("La", "do majeur"), "V/ii");
        assert_eq!(c("Sib", "do majeur"), "bVII");
        assert_eq!(c("Sol7/Si", "do majeur"), "V65");
        assert_eq!(c("Do/Mi", "do majeur"), "I6");
        assert_eq!(c("Sidim", "do majeur"), "vii°");
        assert_eq!(c("Sol#dim7", "la mineur"), "vii°7");
        assert_eq!(c("Mi7", "la mineur"), "V7");
        assert_eq!(c("Fa", "la mineur"), "VI");
        assert_eq!(c("Sol9", "do majeur"), "V9");
        assert_eq!(c("Fa#dim7", "do majeur"), "vii°7/V");
    }

    #[test]
    fn progressions() {
        let p: Vec<String> = progression("pop", &ton("sol majeur")).unwrap().iter().map(|a| a.symbole(false)).collect();
        assert_eq!(p.join(" "), "Sol Ré Mim Do");
        let p: Vec<String> = progression("Do | Lam | Fa | Sol7", &ton("do majeur")).unwrap().iter().map(|a| a.symbole(false)).collect();
        assert_eq!(p.join(" "), "Do Lam Fa Sol7");
        assert!(progression("I X", &ton("do majeur")).is_err());
    }
}
