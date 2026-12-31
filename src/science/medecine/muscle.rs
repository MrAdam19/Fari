//! Médecine, muscle : force d'après la section, équation de Hill, tension
//! d'un sarcomère. Voir `PHYSIOLOGIE.md`.

use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::err;
use crate::science::grandeur::{self, Grandeur};
use crate::value::Value;

const MASSE: Attendue = Attendue { nom: "la masse du muscle", exemple: "150 g", unite: "g", min: 0.001, max: 1e5, voisines: &["g", "mg", "kg"] };
const FIBRES: Attendue = Attendue { nom: "la longueur des fibres", exemple: "10 cm", unite: "cm", min: 0.01, max: 100.0, voisines: &["cm", "mm"] };
const MASSE_VOLUMIQUE: Attendue = Attendue { nom: "la masse volumique du muscle", exemple: "1.06 g/cm³", unite: "g/cm³", min: 0.5, max: 2.0, voisines: &["g/cm³", "kg/m³"] };
const SECTION: Attendue = Attendue { nom: "la section", exemple: "20 cm²", unite: "cm²", min: 1e-4, max: 1e4, voisines: &["cm²", "mm²"] };
const TENSION: Attendue = Attendue { nom: "la tension (force par surface)", exemple: "22.5 N/cm²", unite: "N/cm²", min: 0.01, max: 1000.0, voisines: &["N/cm²", "kPa"] };
const FORCE: Attendue = Attendue { nom: "la force", exemple: "300 N", unite: "N", min: 0.0, max: 1e5, voisines: &["N", "mN"] };
const FORCE_MAX: Attendue = Attendue { nom: "la force maximale", exemple: "1000 N", min: 1e-9, ..FORCE };
const FORCE_A: Attendue = Attendue { nom: "« a »", exemple: "250 N", ..FORCE_MAX };
const VITESSE: Attendue = Attendue { nom: "la vitesse de raccourcissement", exemple: "0.5 m/s", unite: "m/s", min: 0.0, max: 1000.0, voisines: &["m/s", "mm/s"] };
const VITESSE_MAX: Attendue = Attendue { nom: "la vitesse maximale", exemple: "2 m/s", min: 1e-9, ..VITESSE };
const VITESSE_B: Attendue = Attendue { nom: "« b »", exemple: "0.5 m/s", ..VITESSE_MAX };
const SARCOMERE: Attendue = Attendue { nom: "la longueur du sarcomère", exemple: "2.4 µm", unite: "µm", min: 0.1, max: 20.0, voisines: &["µm", "nm"] };
const EPAIS: Attendue = Attendue { nom: "la longueur du filament épais", exemple: "1.6 µm", ..SARCOMERE };
const FIN: Attendue = Attendue { nom: "la longueur du filament fin, depuis la ligne Z", exemple: "1.025 µm", ..SARCOMERE };
const ZONE_NUE: Attendue = Attendue { nom: "la zone nue", exemple: "0.15 µm", min: 0.0, ..SARCOMERE };

/// Masse volumique d'un muscle frais, en g/cm³ (Ward et Lieber, 2005).
const MUSCLE_FRAIS: f64 = 1.0597;

// ─── Section et force ────────────────────────────────────────────────────

const USAGE_FORCE: &str = "force_muscle({\"masse\": 150 g, \"longueur_fibres\": 10 cm, \"angle\": 15°, \"tension\": 22.5 N/cm²})";

/// S = m·cos θ / (ρ·Lf) ; F = S·σ.
pub(super) fn force_muscle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "force_muscle";
    au_plus(a, 1, USAGE_FORCE)?;
    let mut o = champs(a.first(), quoi, USAGE_FORCE, &[&["masse"], &["longueur_fibres"], &["angle"], &["masse_volumique"], &["section"], &["tension"], &["force"]])?;
    let ensemble = |x: &str| err(format!("{quoi} : {x} : l'un ou l'autre"));
    let (masse, fibres) = (lue(&mut o[0], &MASSE, quoi)?, lue(&mut o[1], &FIBRES, quoi)?);
    let theta = donnee(&mut o[2]).map(|v| angle(&v, quoi)).transpose()?;
    if let Some(t) = theta.as_ref().filter(|t| t.v >= std::f64::consts::FRAC_PI_2 * (1.0 - 1e-12)) {
        return Err(err(format!("{quoi} : « angle » : moins de 90° attendu entre les fibres et le tendon, reçu {}°", grandeur::fmt_nombre(arrondi_sig(t.v.to_degrees(), 6)))));
    }
    let rho = lue(&mut o[3], &MASSE_VOLUMIQUE, quoi)?;
    let donnee_section = lue(&mut o[4], &SECTION, quoi)?;
    let (tension, force) = (lue(&mut o[5], &TENSION, quoi)?, lue(&mut o[6], &FORCE, quoi)?);
    if tension.is_some() && force.is_some() {
        return Err(ensemble("« tension » et « force »"));
    }
    let (montree, section) = match (donnee_section, masse, fibres) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => return Err(ensemble("« section », ou « masse » et « longueur_fibres »")),
        (Some(_), ..) if theta.is_some() || rho.is_some() => return Err(err(format!("{quoi} : « angle » et « masse_volumique » servent à calculer la section : ils sont déjà dans celle qui est donnée"))),
        (Some(_), ..) if tension.is_none() && force.is_none() => return Err(err(format!("{quoi} : avec « section », donner « tension » (pour la force) ou « force » (pour la tension)"))),
        (Some(s), ..) => (resultat(s.clone()), s),
        (None, Some(m), Some(l)) => {
            let rho = rho.unwrap_or_else(|| Grandeur::new(MUSCLE_FRAIS, u("g/cm³")));
            let cos = image(&theta.unwrap_or_else(|| Grandeur::nombre(0.0)), f64::cos, |x| -x.sin())?;
            let s = en(&sur(&fois(&m, &cos)?, &fois(&rho, &l)?)?, "cm²")?;
            (chiffres(s.clone(), 4), s)
        }
        (None, Some(_), None) => return Err(err(format!("{quoi} : « longueur_fibres » manque — {USAGE_FORCE}"))),
        (None, None, Some(_)) => return Err(err(format!("{quoi} : « masse » manque — {USAGE_FORCE}"))),
        (None, None, None) => return Err(err(format!("{quoi} : « section », ou « masse » et « longueur_fibres », attendue — {USAGE_FORCE}"))),
    };
    let mut d = vec![("section", montree)];
    match (tension, force) {
        (Some(t), _) => d.extend([("force", chiffres(en(&fois(&section, &t)?, "N")?, 4)), ("tension", resultat(t))]),
        (None, Some(f)) => {
            let t = en(&sur(&f, &section)?, "N/cm²")?;
            d.extend([("force", resultat(f)), ("tension", chiffres(t, 4))]);
        }
        (None, None) => {}
    }
    Ok(dict(d))
}

// ─── Équation de Hill ────────────────────────────────────────────────────

const USAGE_HILL: &str = "force_vitesse_muscle({\"force_max\": 1000 N, \"vitesse_max\": 2 m/s, \"courbure\": 0.25}, 0.5 m/s)";

/// (F + a)·(V + b) = (F₀ + a)·b, avec a = K·F₀ et b = K·Vmax. En fractions du
/// maximum, y = K·(1 − x)/(K + x), dans un sens comme dans l'autre.
pub(super) fn force_vitesse_muscle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "force_vitesse_muscle";
    au_plus(a, 2, USAGE_HILL)?;
    let mut o = champs(a.first(), quoi, USAGE_HILL, &[&["force_max"], &["vitesse_max"], &["courbure"], &["a"], &["b"]])?;
    let manque = |nom: &str| err(format!("{quoi} : « {nom} » manque — {USAGE_HILL}"));
    let f0 = lue(&mut o[0], &FORCE_MAX, quoi)?.ok_or_else(|| manque("force_max"))?;
    let v_max = lue(&mut o[1], &VITESSE_MAX, quoi)?;
    let courbure = donnee(&mut o[2]).map(|v| nombre_ou(&mut Some(v), "« courbure »", 0.0, (0.01, 100.0), quoi)).transpose()?;
    let (fa, vb) = (lue(&mut o[3], &FORCE_A, quoi)?, lue(&mut o[4], &VITESSE_B, quoi)?);
    if (v_max.is_some() || courbure.is_some()) && (fa.is_some() || vb.is_some()) {
        return Err(err(format!("{quoi} : « vitesse_max » et « courbure », ou « a » et « b » : l'un ou l'autre")));
    }
    let un = Grandeur::nombre(1.0);
    let (v_max, v_montree, k) = if fa.is_some() || vb.is_some() {
        let (fa, vb) = (fa.ok_or_else(|| manque("a"))?, vb.ok_or_else(|| manque("b"))?);
        let k = r(grandeur::sans_unite(&sur(&fa, &f0)?))?;
        let v = r(sur(&vb, &k)?.convertir(&vb.unite))?;
        (v.clone(), chiffres(v, 4), k)
    } else {
        let v = v_max.ok_or_else(|| manque("vitesse_max"))?;
        (v.clone(), resultat(v), courbure.ok_or_else(|| manque("courbure"))?)
    };
    let hill = |x: &Grandeur| sur(&fois(&k, &moins(&un, x)?)?, &plus(&k, x)?);
    let fraction = |g: &Grandeur, max: &Grandeur| r(grandeur::sans_unite(&sur(g, max)?));
    let de = |part: &Grandeur, max: &Grandeur| r(fois(part, max)?.convertir(&max.unite));

    let mut d = Vec::new();
    if let Some(valeur) = a.get(1) {
        let (part, force, vitesse, f, v) = if est(Some(valeur), &VITESSE) {
            let v = VITESSE.lire(Some(valeur), quoi)?;
            if v.si() > v_max.si() * (1.0 + 1e-12) {
                return Err(err(format!("{quoi} : {} dépasse la vitesse maximale ({})", v.afficher(), v_max.afficher())));
            }
            let part = hill(&fraction(&v, &v_max)?)?;
            let f = de(&part, &f0)?;
            (part, chiffres(f.clone(), 4), resultat(v.clone()), f, v)
        } else if est(Some(valeur), &FORCE) {
            let f = FORCE.lire(Some(valeur), quoi)?;
            if f.si() > f0.si() * (1.0 + 1e-12) {
                return Err(err(format!("{quoi} : {} dépasse la force maximale ({}) — l'équation de Hill ne vaut que pour un muscle qui se raccourcit", f.afficher(), f0.afficher())));
            }
            let part = fraction(&f, &f0)?;
            let v = de(&hill(&part)?, &v_max)?;
            (part, resultat(f.clone()), chiffres(v.clone(), 4), f, v)
        } else {
            return Err(err(format!("{quoi} : vitesse (0.5 m/s) ou force (300 N) attendue, avec son unité, reçu {} — {USAGE_HILL}", montrer(valeur))));
        };
        let mut remarques = Vec::new();
        if !(0.05 - 1e-12..=0.8 + 1e-12).contains(&part.v) {
            remarques.push(Value::Str(format!("force à {} de la force maximale : l'équation de Hill s'écarte des mesures au-dessous de 5 % et au-dessus de 80 %", cite(&en(&part, "%")?))));
        }
        d.extend([("force", force), ("vitesse", vitesse), ("puissance", chiffres(en(&fois(&f, &v)?, "W")?, 4)), ("remarques", liste(remarques))]);
    }
    // La puissance culmine à la même fraction des deux maximums : √(K² + K) − K.
    let mieux = image(&k, |k| (k * k + k).sqrt() - k, |k| (2.0 * k + 1.0) / (2.0 * (k * k + k).sqrt()) - 1.0)?;
    let (force, vitesse) = (de(&mieux, &f0)?, de(&mieux, &v_max)?);
    d.extend([
        ("force_max", resultat(f0)),
        ("vitesse_max", v_montree),
        ("courbure", nombre(k.clone())),
        ("puissance_max", chiffres(en(&fois(&force, &vitesse)?, "W")?, 4)),
        ("force_optimale", chiffres(force, 4)),
        ("vitesse_optimale", chiffres(vitesse, 4)),
    ]);
    Ok(dict(d))
}

// ─── Sarcomère ───────────────────────────────────────────────────────────

const USAGE_SARCOMERE: &str = "tension_sarcomere(2.4 µm, {\"filament_epais\": 1.6 µm, \"filament_fin\": 1.025 µm, \"zone_nue\": 0.15 µm})";

/// Part des têtes de myosine en face d'un filament fin.
pub(super) fn tension_sarcomere(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "tension_sarcomere";
    au_plus(a, 2, USAGE_SARCOMERE)?;
    let s = SARCOMERE.lire(a.first(), quoi)?;
    let c = champs_requis(a.get(1), quoi, USAGE_SARCOMERE, &[&["filament_epais"], &["filament_fin"], &["zone_nue"]])?;
    let (epais, fin, nue) = (EPAIS.lire(Some(&c[0]), quoi)?, FIN.lire(Some(&c[1]), quoi)?, ZONE_NUE.lire(Some(&c[2]), quoi)?);
    if nue.si() >= epais.si() {
        return Err(err(format!("{quoi} : « zone_nue » ({}) doit être plus courte que « filament_epais » ({})", nue.afficher(), epais.afficher())));
    }
    let deux = Grandeur::nombre(2.0);
    let debut = en(&fois(&deux, &fin)?, "µm")?;
    let fin_plateau = en(&plus(&debut, &nue)?, "µm")?;
    let zero = en(&plus(&debut, &epais)?, "µm")?;
    let garnie = moins(&epais, &nue)?;
    let mut indefinis = Vec::new();
    let (tension, chevauchement) = if s.si() < debut.si() * (1.0 - 1e-12) {
        indefinis.push(Value::Str(format!("tension et chevauchement : plus court que {}, les filaments fins se croisent, et le chevauchement ne suffit plus à donner la tension", debut.brute().afficher())));
        (Value::Null, Value::Null)
    } else {
        let part = if s.si() <= fin_plateau.si() * (1.0 + 1e-12) {
            Grandeur::nombre(1.0)
        } else if s.si() >= zero.si() * (1.0 - 1e-12) {
            Grandeur::nombre(0.0)
        } else {
            r(grandeur::sans_unite(&sur(&moins(&zero, &s)?, &garnie)?))?
        };
        (pourcent(&part)?, chiffres(en(&sur(&fois(&part, &garnie)?, &deux)?, "µm")?, 4))
    };
    Ok(dict(vec![
        ("tension", tension),
        ("chevauchement", chevauchement),
        ("plateau", liste(vec![resultat(debut), resultat(fin_plateau)])),
        ("longueur_sans_tension", resultat(zero)),
        ("indefinis", liste(indefinis)),
    ]))
}
