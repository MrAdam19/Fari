//! Médecine, œil : l'œil réduit à une seule surface. Ni verre, ni acuité.
//! Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, Grandeur};
use crate::science::{err, normaliser};
use crate::value::Value;

const DISTANCE: Attendue = Attendue { nom: "la distance de l'objet", exemple: "25 cm, ou \"infini\"", unite: "cm", min: 0.1, max: 1e14, voisines: &["cm", "mm", "m"] };
const PUISSANCE: Attendue = Attendue { nom: "la puissance de l'œil", exemple: "60 δ", unite: "δ", min: 1.0, max: 1000.0, voisines: &["δ"] };
const ACCOMMODATION: Attendue = Attendue { nom: "l'accommodation", exemple: "4 δ", min: 0.0, max: 100.0, ..PUISSANCE };
const LONGUEUR: Attendue = Attendue { nom: "la longueur de l'œil", exemple: "24 mm", unite: "mm", min: 1.0, max: 200.0, voisines: &["mm", "cm"] };
const TAILLE: Attendue = Attendue { nom: "la taille de l'objet", exemple: "5 mm", unite: "mm", min: 1e-6, max: 1e10, voisines: &["mm", "cm"] };
const PUPILLE: Attendue = Attendue { nom: "le diamètre de la pupille", exemple: "4 mm", unite: "mm", min: 0.01, max: 50.0, voisines: &["mm"] };

const PUISSANCE_USUELLE: f64 = 60.0;
const INDICE_USUEL: f64 = 4.0 / 3.0;

const USAGE: &str = "oeil_reduit(25 cm, {\"taille\": 5 mm, \"pupille\": 4 mm})";

/// Zéro, au bruit d'arrondi près : 60 δ − 1.3333/22.222 mm.
fn net(mut g: Grandeur, echelle: &Grandeur) -> Grandeur {
    if g.v.abs() < 1e-9 * echelle.v {
        g.v = 0.0;
    }
    g
}

/// Accommodation requise : n/L + 1/d − P ; image : h·L/(n·d) ; tache de flou :
/// pupille × défaut × L/n.
pub(super) fn oeil_reduit(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "oeil_reduit";
    au_plus(a, 2, USAGE)?;
    let distance = match a.first() {
        None => return Err(err(format!("{quoi} : distance de l'objet attendue — {USAGE}"))),
        Some(Value::Str(s)) if normaliser(s) == "infini" => None,
        Some(v @ Value::Str(_)) => return Err(err(format!("{quoi} : distance (25 cm) ou \"infini\" attendue, reçu {}", montrer(v)))),
        v => Some(DISTANCE.lire(v, quoi)?),
    };
    let mut o = options(a.get(1), quoi, USAGE, &[&["puissance"], &["indice"], &["longueur"], &["taille"], &["angle"], &["pupille"], &["accommodation"]])?;
    let un = Grandeur::nombre(1.0);
    let p = en(&ou_defaut(&mut o[0], &PUISSANCE, PUISSANCE_USUELLE, quoi)?, "δ")?;
    let n = nombre_ou(&mut o[1], "« indice »", INDICE_USUEL, (1.0, 2.0), quoi)?;
    let longueur = match lue(&mut o[2], &LONGUEUR, quoi)? {
        Some(l) => l,
        None => en(&sur(&n, &p)?, "mm")?,
    };
    let taille = lue(&mut o[3], &TAILLE, quoi)?;
    let vu = donnee(&mut o[4]).map(|v| angle(&v, quoi)).transpose()?;
    let pupille = lue(&mut o[5], &PUPILLE, quoi)?;
    let accommodation = ou_defaut(&mut o[6], &ACCOMMODATION, 0.0, quoi)?;
    if let Some(t) = vu.as_ref().filter(|t| t.v > 20f64.to_radians() * (1.0 + 1e-12)) {
        return Err(err(format!("{quoi} : « angle » : 20° au plus, reçu {}° — le calcul ne vaut que près de l'axe", grandeur::fmt_nombre(arrondi_sig(t.v.to_degrees(), 6)))));
    }

    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    // Ce qu'il faut de vergence pour atteindre la rétine.
    let retine = en(&sur(&n, &longueur)?, "δ")?;
    let surplus = net(moins(&p, &retine)?, &p);
    let requise = match &distance {
        None => fois(&Grandeur::nombre(-1.0), &surplus)?,
        Some(d) => net(moins(&en(&sur(&un, d)?, "δ")?, &surplus)?, &p),
    };
    let rayon = if n.v > 1.0 {
        chiffres(en(&sur(&moins(&n, &un)?, &p)?, "mm")?, 4)
    } else {
        indefinis.push(Value::Str("rayon_courbure : avec un indice de 1, une surface ne dévie pas la lumière".into()));
        Value::Null
    };
    let eloigne = if surplus.v == 0.0 {
        Value::Str("infini".into())
    } else if surplus.v > 0.0 {
        let loin = en(&sur(&un, &surplus)?, "cm")?;
        if requise.v < 0.0 {
            remarques.push(Value::Str(format!("objet plus loin que {}, le point le plus éloigné vu net : accommoder éloignerait encore l'image de la rétine", cite(&loin))));
        }
        chiffres(loin, 4)
    } else {
        indefinis.push(Value::Str("point_eloigne : au repos, même l'image d'un objet à l'infini se formerait derrière la rétine ; aucun point n'est vu net sans accommoder".into()));
        Value::Null
    };
    let defaut = net(moins(&requise, &accommodation)?, &p);
    let mut d = vec![
        ("puissance", resultat(p)),
        ("longueur", chiffres(en(&longueur, "mm")?, 4)),
        ("rayon_courbure", rayon),
        ("point_eloigne", eloigne),
        ("accommodation_requise", chiffres(requise, 4)),
        ("defaut", chiffres(defaut.clone(), 4)),
    ];
    // Un rayon qui passe par le milieu de la surface : angle divisé par n.
    let bras = sur(&longueur, &n)?;
    let pente = match (taille, vu, &distance) {
        (Some(_), Some(_), _) => return Err(err(format!("{quoi} : « taille » et « angle » : l'un ou l'autre"))),
        (Some(_), None, None) => return Err(err(format!("{quoi} : à l'infini, « taille » ne suffit pas : donner « angle », l'angle sous lequel l'objet est vu"))),
        (Some(h), None, Some(d)) => Some(r(grandeur::sans_unite(&sur(&h, d)?))?),
        (None, Some(t), _) => Some(image(&t, f64::tan, |x| 1.0 / (x.cos() * x.cos()))?),
        (None, None, _) => None,
    };
    if let Some(x) = pente {
        d.push(("image", chiffres(en(&fois(&x, &bras)?, "µm")?, 4)));
    }
    if let Some(pupille) = pupille {
        let flou = r(grandeur::sans_unite(&fois(&pupille, &grandeur::absolu(&defaut))?))?;
        d.push(("tache", chiffres(en(&fois(&flou, &bras)?, "µm")?, 4)));
        d.push(("angle_tache", chiffres(en(&Grandeur { unite: u("rad"), ..flou }, "°")?, 4)));
    }
    d.extend([("indefinis", liste(indefinis)), ("remarques", liste(remarques))]);
    Ok(dict(d))
}
