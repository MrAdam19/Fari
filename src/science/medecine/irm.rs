//! Médecine, imagerie : fréquence de Larmor, signal des séquences d'IRM les
//! plus simples. Voir `IMAGERIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{err, normaliser};
use crate::value::Value;

const CHAMP: Attendue = Attendue { nom: "le champ magnétique", exemple: "1.5 T", unite: "T", min: 1e-6, max: 100.0, voisines: &["T", "mT", "µT"] };
const T1: Attendue = Attendue { nom: "T1", exemple: "790 ms", unite: "ms", min: 0.01, max: 1e5, voisines: &["ms", "s"] };
const T2: Attendue = Attendue { nom: "T2", exemple: "90 ms", ..T1 };
const T2_ETOILE: Attendue = Attendue { nom: "T2*", exemple: "45 ms", ..T1 };
const TR: Attendue = Attendue { nom: "le temps de répétition TR", exemple: "500 ms", unite: "ms", min: 0.01, max: 1e6, voisines: &["ms", "s"] };
const TE: Attendue = Attendue { nom: "le temps d'écho TE", exemple: "15 ms", min: 0.0, ..TR };
const TI: Attendue = Attendue { nom: "le temps d'inversion TI", exemple: "180 ms", min: 0.0, ..TR };

/// Rapports gyromagnétiques, en 10⁷ rad·s⁻¹·T⁻¹ (UICPA, 2001).
const NOYAUX: [(&str, f64); 7] = [("1H", 26.7522128), ("3He", -20.3801587), ("13C", 6.728284), ("19F", 25.18148), ("23Na", 7.0808493), ("31P", 10.8394), ("129Xe", -7.452103)];

/// f = |γ|·B / 2π, en MHz.
pub(super) fn frequence_larmor(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (quoi, usage) = ("frequence_larmor", "frequence_larmor(1.5 T, {\"noyau\": \"1H\"})");
    au_plus(a, 2, usage)?;
    let champ = CHAMP.lire(a.first(), quoi)?;
    let mut o = options(a.get(1), quoi, usage, &[&["noyau"]])?;
    let gamma = match donnee(&mut o[0]) {
        None => NOYAUX[0].1,
        Some(v) => {
            let lu = if let Value::Str(s) = &v { NOYAUX.iter().find(|(n, _)| normaliser(n) == normaliser(s)) } else { None };
            let Some((_, gamma)) = lu else {
                let noms: Vec<&str> = NOYAUX.iter().map(|(n, _)| *n).collect();
                return Err(err(format!("{quoi} : « noyau » : {} attendu, reçu {}", noms.join(", "), montrer(&v))));
            };
            *gamma
        }
    };
    let par_tesla = Grandeur::new(10.0 * gamma.abs() / (2.0 * std::f64::consts::PI), u("MHz/T"));
    Ok(chiffres(en(&fois(&par_tesla, &champ)?, "MHz")?, 6))
}

const USAGE_SIGNAL: &str = "signal_irm({\"t1\": 790 ms, \"t2\": 90 ms}, {\"sequence\": \"echo_de_spin\", \"tr\": 500 ms, \"te\": 15 ms})";
const USAGE_INVERSION: &str = "signal_irm({\"t1\": 260 ms, \"t2\": 80 ms}, {\"sequence\": \"inversion\", \"tr\": 4 s, \"te\": 15 ms, \"ti\": 180 ms})";
const USAGE_GRADIENT: &str = "signal_irm({\"t1\": 790 ms, \"t2_etoile\": 45 ms}, {\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": 15°})";

/// e^(−t/T).
fn declin(t: &Grandeur, constante: &Grandeur) -> FariResult<Grandeur> {
    image(&r(grandeur::sans_unite(&sur(t, constante)?))?, |x| (-x).exp(), |x| -(-x).exp())
}

/// a + k·b, sans unité.
fn cumul(a: &Grandeur, k: f64, b: &Grandeur) -> FariResult<Grandeur> {
    plus(a, &fois(&Grandeur::nombre(k), b)?)
}

/// Signal après de nombreuses répétitions, l'aimantation transversale étant
/// détruite entre deux. Avec E(t) = e^(−t/T1) :
/// écho de spin : 1 − 2·E(TR − TE/2) + E(TR) ;
/// inversion : 1 − 2·E(TI) + 2·E(TR − TE/2) − E(TR) ;
/// écho de gradient : sin α · (1 − E(TR)) / (1 − cos α · E(TR)) ;
/// le tout fois la densité et e^(−TE/T2), ou e^(−TE/T2*) pour le gradient.
pub(super) fn signal_irm(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "signal_irm";
    au_plus(a, 2, USAGE_SIGNAL)?;
    let mut tissu = champs(a.first(), quoi, USAGE_SIGNAL, &[&["t1"], &["t2"], &["t2_etoile", "t2*"], &["densite"]])?;
    let mut o = champs(a.get(1), quoi, USAGE_SIGNAL, &[&["sequence"], &["tr"], &["te"], &["ti"], &["angle"], &["formule"]])?;
    let sequence = choix(&mut o[0], "sequence", &["echo_de_spin", "inversion", "echo_de_gradient"], quoi)?;
    let (inversion, gradient) = (sequence == 1, sequence == 2);
    let manque = |nom: &str| err(format!("{quoi} : « {nom} » manque — {}", [USAGE_SIGNAL, USAGE_INVERSION, USAGE_GRADIENT][sequence]));

    let t1 = T1.lire(Some(&donnee(&mut tissu[0]).ok_or_else(|| manque("t1"))?), quoi)?;
    let t2 = donnee(&mut tissu[1]).map(|v| T2.lire(Some(&v), quoi)).transpose()?;
    let t2_etoile = donnee(&mut tissu[2]).map(|v| T2_ETOILE.lire(Some(&v), quoi)).transpose()?;
    let densite = nombre_ou(&mut tissu[3], "densite", 1.0, (0.0, 1000.0), quoi)?;
    if let Some(t2) = t2.as_ref().filter(|t2| t2.si() > 2.0 * t1.si()) {
        return Err(err(format!("{quoi} : T2 ({}) ne peut pas dépasser 2 × T1 ({})", t2.afficher(), t1.afficher())));
    }
    if let (Some(t2), Some(e)) = (&t2, &t2_etoile) {
        if e.si() > t2.si() {
            return Err(err(format!("{quoi} : T2* ({}) ne peut pas dépasser T2 ({})", e.afficher(), t2.afficher())));
        }
    }

    let tr = TR.lire(Some(&donnee(&mut o[1]).ok_or_else(|| manque("tr"))?), quoi)?;
    let te = TE.lire(Some(&donnee(&mut o[2]).ok_or_else(|| manque("te"))?), quoi)?;
    let (ti, alpha) = (donnee(&mut o[3]), donnee(&mut o[4]));
    if ti.is_some() && !inversion {
        return Err(err(format!("{quoi} : « ti » ne sert qu'à la séquence « inversion »")));
    }
    if alpha.is_some() && !gradient {
        return Err(err(format!("{quoi} : « angle » ne sert qu'à l'écho de gradient ; ici, l'impulsion fait 90°")));
    }
    if gradient && o[5].is_some() {
        return Err(err(format!("{quoi} : « formule » ne sert à rien pour l'écho de gradient : il n'y a qu'une formule")));
    }
    let simple = choix(&mut o[5], "formule", &["complete", "simple"], quoi)? == 1;
    if te.si() >= tr.si() {
        return Err(err(format!("{quoi} : TE ({}) doit être plus court que TR ({})", te.afficher(), tr.afficher())));
    }

    let un = Grandeur::nombre(1.0);
    let e_tr = declin(&tr, &t1)?;
    // Repousse après l'impulsion de 180° de l'écho : E(TR − TE/2).
    let e_echo = declin(&moins(&tr, &fois(&Grandeur::nombre(0.5), &te)?)?, &t1)?;
    let (mut suite, mut remarques) = (Vec::new(), Vec::new());
    let (aimantation, bascule, decroissance) = if gradient {
        let t2_etoile = t2_etoile.ok_or_else(|| manque("t2_etoile"))?;
        let alpha = angle(&alpha.ok_or_else(|| manque("angle"))?, quoi)?;
        let cos = image(&alpha, f64::cos, |x| -x.sin())?;
        let m = sur(&moins(&un, &e_tr)?, &moins(&un, &fois(&cos, &e_tr)?)?)?;
        // Angle d'Ernst : cos θ = E(TR).
        let ernst = image(&e_tr, f64::acos, |x| -1.0 / (1.0 - x * x).sqrt())?;
        suite.push(("angle_ernst", chiffres(en(&Grandeur { unite: u("rad"), ..ernst }, "°")?, 4)));
        // sin 180° vaut 0, pas 1.2×10⁻¹⁶.
        (m, image(&alpha, |x| if x.sin().abs() < 1e-15 { 0.0 } else { x.sin() }, f64::cos)?, declin(&te, &t2_etoile)?)
    } else {
        let t2 = t2.ok_or_else(|| manque("t2"))?;
        let m = if inversion {
            let ti = TI.lire(Some(&ti.ok_or_else(|| manque("ti"))?), quoi)?;
            let duree = plus(&ti, &te)?;
            if duree.si() > tr.si() * (1.0 + 1e-12) {
                return Err(err(format!("{quoi} : TI + TE ({}) dépasse TR ({})", duree.afficher(), tr.afficher())));
            }
            // Mz(TI) = K − 2·E(TI) : nulle quand E(TI) = K/2.
            let k = if simple { cumul(&un, 1.0, &e_tr)? } else { cumul(&cumul(&un, 2.0, &e_echo)?, -1.0, &e_tr)? };
            let nul = en(&fois(&t1, &image(&k, |k| (2.0 / k).ln(), |k| -1.0 / k)?)?, "ms")?;
            let place = moins(&tr, &te)?;
            if nul.si() > place.si() {
                remarques.push(Value::Str(format!("le temps d'annulation ne tient pas dans cette séquence : TR − TE ne laisse que {}", place.afficher())));
            }
            suite.push(("ti_annulation", chiffres(nul, 4)));
            cumul(&k, -2.0, &declin(&ti, &t1)?)?
        } else if simple {
            moins(&un, &e_tr)?
        } else {
            cumul(&cumul(&un, -2.0, &e_echo)?, 1.0, &e_tr)?
        };
        (m, un, declin(&te, &t2)?)
    };
    let signal = fois(&fois(&densite, &aimantation)?, &fois(&bascule, &decroissance)?)?;
    let mut d = vec![("signal", nombre(signal)), ("aimantation", nombre(aimantation)), ("decroissance", nombre(decroissance))];
    d.append(&mut suite);
    if inversion {
        d.push(("remarques", liste(remarques)));
    }
    Ok(dict(d))
}
