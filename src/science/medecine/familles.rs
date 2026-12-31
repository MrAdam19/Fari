//! Médecine, génétique des familles et des populations : LOD, distance
//! génétique, déséquilibre de liaison, héritabilité. Des nombres sur un
//! groupe, jamais sur une personne. Voir `GENETIQUE.md`.

use super::calculs;
use super::groupes::phrase;
use super::lecture::*;
use super::liaison::{self, Famille, Haplotypes};
use super::liens;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::maths::proba;
use crate::musique::valeur::montrer;
use crate::science::donnees::signal::student_quantile;
use crate::science::{en_grandeur, err};
use crate::science::grandeur::{fmt_nombre, Grandeur};
use crate::value::Value;

fn en_pourcent(x: f64) -> String {
    format!("{} %", cite_nombre(100.0 * x))
}

fn montrer_nombre(v: &Value) -> String {
    v.to_number().map_or_else(|| montrer(v), |x| fmt_nombre(arrondi_sig(x, 6)))
}

fn cite_nombre(x: f64) -> String {
    Grandeur { chiffres: Some(4), ..Grandeur::nombre(arrondi_sig(x, 4)) }.afficher()
}

/// Taux de recombinaison : de 0 à 50 %.
fn taux(v: &Value, quoi: &str) -> FariResult<Grandeur> {
    let p = proportion(v, quoi, "taux")?;
    if p.v > 0.5 {
        return Err(err(format!("{quoi} : « taux » : un taux de recombinaison va de 0 à 50 % (0.5, pas de liaison), reçu {}", montrer(v))));
    }
    Ok(p)
}

// ─── LOD ─────────────────────────────────────────────────────────────────

const USAGE_LOD: &str = "score_lod({\"recombinants\": 1, \"non_recombinants\": 5, \"phase\": \"connue\"}, {\"taux\": 10 %})";

fn famille(v: &Value, quoi: &str) -> FariResult<Famille> {
    let mut c = champs(Some(v), quoi, USAGE_LOD, &[&["recombinants"], &["non_recombinants"], &["phase"]])?;
    let phase = choix(&mut c[2], "phase", &["connue", "inconnue"], quoi)? == 0;
    let mut compte = |i: usize, nom: &str| match donnee(&mut c[i]) {
        Some(v) => effectif(&v, quoi, nom),
        None => Err(err(format!("{quoi} : « {nom} » manque — {USAGE_LOD}"))),
    };
    let f = Famille { recombinants: compte(0, "recombinants")?, non_recombinants: compte(1, "non_recombinants")?, phase };
    if f.meioses() == 0.0 {
        return Err(err(format!("{quoi} : aucun enfant compté")));
    }
    Ok(f)
}

/// Z(θ) = log₁₀ L(θ)/L(½) ; les LOD des familles s'ajoutent.
pub(super) fn score_lod(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "score_lod";
    au_plus(a, 2, USAGE_LOD)?;
    let mut o = options(a.get(1), quoi, "{\"taux\": 10 %}", &[&["taux"]])?;
    let choisi = donnee(&mut o[0]).map(|v| taux(&v, quoi)).transpose()?;
    let familles: Vec<Famille> = match a.first() {
        Some(l @ Value::List(_)) => elements(Some(l), quoi, "familles")?.iter().enumerate().map(|(i, x)| famille(x, &format!("{quoi} : famille {}", i + 1))).collect::<FariResult<_>>()?,
        Some(v) => vec![famille(v, quoi)?],
        None => return Err(err(format!("{quoi} : familles attendues, reçu rien — {USAGE_LOD}"))),
    };
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let mut d = Vec::new();
    if familles.iter().any(Famille::instruit) {
        let (t, intervalle) = liaison::maximum(&familles);
        let (r, n) = familles.iter().filter(|f| f.phase).fold((0.0, 0.0), |(r, n), f| (r + f.recombinants, n + f.non_recombinants));
        if r > n && t == 0.5 {
            remarques.push(phrase(format!("{} de recombinants : plus que les 50 % de deux gènes sans liaison ; le taux est arrêté à 50 %", en_pourcent(r / (r + n)))));
        }
        d.extend([
            ("taux", pourcent_de(t)?),
            ("lod", rapport(liaison::lod(&familles, t))),
            ("intervalle", pourcents(intervalle)?),
            ("lod_familles", liste(familles.iter().map(|f| rapport(f.lod(t))).collect())),
        ]);
    } else {
        indefinis.push(phrase("taux : un seul enfant par famille, sans la phase : tous les taux se valent".into()));
        d.extend([
            ("taux", Value::Null),
            ("lod", rapport(0.0)),
            ("intervalle", Value::Null),
            ("lod_familles", liste(familles.iter().map(|_| rapport(0.0)).collect())),
        ]);
    }
    d.push(("meioses", Value::Int(familles.iter().map(Famille::meioses).sum::<f64>() as i64)));
    if let Some(t) = choisi {
        let lod = liaison::lod(&familles, t.v);
        if !lod.is_finite() {
            indefinis.push(phrase("lod_au_taux : une recombinaison a été vue, un taux de 0 est donc impossible (logarithme de zéro)".into()));
        }
        d.push(("lod_au_taux", if lod.is_finite() { rapport(lod) } else { Value::Null }));
    }
    d.extend([("indefinis", liste(indefinis)), ("remarques", liste(remarques))]);
    Ok(dict(d))
}

// ─── Distance génétique ──────────────────────────────────────────────────

const USAGE_DISTANCE: &str = "distance_genetique(10 %), distance_genetique({\"centimorgans\": 10})";
const DISTANCE_MAX: f64 = 1e4;

type Fonction = (fn(f64) -> f64, fn(f64) -> f64);

/// Distance en centimorgans pour un taux, et dérivée.
const DISTANCES: [Fonction; 2] = [
    (|r| -50.0 * (-2.0 * r).ln_1p(), |r| 100.0 / (1.0 - 2.0 * r)),
    (|r| 50.0 * (2.0 * r).atanh(), |r| 100.0 / (1.0 - 4.0 * r * r)),
];
/// Taux pour une distance en centimorgans, et dérivée.
const TAUX: [Fonction; 2] = [
    (|d| -0.5 * (-d / 50.0).exp_m1(), |d| (-d / 50.0).exp() / 100.0),
    (|d| 0.5 * (d / 50.0).tanh(), |d| (d / 50.0).cosh().powi(-2) / 100.0),
];

fn paire(v: [Value; 2]) -> Value {
    let [haldane, kosambi] = v;
    dict(vec![("haldane", haldane), ("kosambi", kosambi)])
}

/// Haldane : d = −50·ln(1 − 2r) cM ; Kosambi : d = 25·ln((1 + 2r)/(1 − 2r)) cM.
pub(super) fn distance_genetique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "distance_genetique";
    au_plus(a, 1, USAGE_DISTANCE)?;
    let Some(donne) = a.first() else { return Err(err(format!("{quoi} : taux attendu, reçu rien — {USAGE_DISTANCE}"))) };
    let (en_taux, v) = match donne {
        Value::Dict(_) => {
            let mut c = champs(Some(donne), quoi, USAGE_DISTANCE, &[&["taux"], &["centimorgans"]])?;
            match (donnee(&mut c[0]), donnee(&mut c[1])) {
                (Some(t), None) => (true, t),
                (None, Some(d)) => (false, d),
                _ => return Err(err(format!("{quoi} : « taux » ou « centimorgans » : l'un ou l'autre — {USAGE_DISTANCE}"))),
            }
        }
        v => (true, v.clone()),
    };
    let intervalles = match &v {
        Value::List(_) => elements(Some(&v), quoi, "intervalles")?,
        _ => vec![v],
    };
    let mole = u("mol/L");
    let lus = intervalles.iter().map(|x| {
        if en_taux {
            if let Some(g) = en_grandeur(x).filter(|g| g.dim() == mole.dim()) {
                return Err(err(format!("{quoi} : pour Fari, « cM » est la centimolaire, une concentration : écrire {{\"centimorgans\": {}}}", fmt_nombre(arrondi_sig(g.v, 6)))));
            }
            match x {
                Value::Int(_) | Value::Float(_) if x.to_number().is_some_and(|x| x > 1.0) => {
                    let x = montrer_nombre(x);
                    Err(err(format!("{quoi} : un taux va de 0 à 50 % : écrire {x} %, ou {{\"centimorgans\": {x}}} pour une distance")))
                }
                x => taux(x, quoi),
            }
        } else {
            nombre_ou(&mut Some(x.clone()), "« centimorgans »", 0.0, (0.0, DISTANCE_MAX), quoi)
        }
    }).collect::<FariResult<Vec<Grandeur>>>()?;

    let sans_limite = en_taux && lus.iter().any(|t| t.v == 0.5);
    let mut distances = [Value::Null, Value::Null];
    let mut total = [pourcent_de(0.5)?, pourcent_de(0.5)?];
    if !sans_limite {
        for k in 0..2 {
            let mut d = Grandeur::nombre(0.0);
            for x in &lus {
                d = plus(&d, &if en_taux { image(x, DISTANCES[k].0, DISTANCES[k].1)? } else { x.clone() })?;
            }
            total[k] = pourcent(&image(&d, TAUX[k].0, TAUX[k].1)?)?;
            distances[k] = nombre(d);
        }
    }
    let indefinis = if sans_limite { vec![phrase("centimorgans : à 50 %, la distance n'a plus de limite ; elle ne peut pas être calculée".into())] } else { Vec::new() };
    Ok(dict(vec![("centimorgans", paire(distances)), ("taux", paire(total)), ("indefinis", liste(indefinis))]))
}

// ─── Déséquilibre de liaison ─────────────────────────────────────────────

const USAGE_LIAISON: &str = "desequilibre_liaison([[40, 10], [10, 40]])";

/// D = p(AB) − p(A)·p(B), depuis les haplotypes (2 × 2) ou les génotypes
/// (3 × 3 : AA, Aa, aa en lignes ; BB, Bb, bb en colonnes).
pub(super) fn desequilibre_liaison(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "desequilibre_liaison";
    au_plus(a, 1, USAGE_LIAISON)?;
    let Some(v) = a.first() else { return Err(err(format!("{quoi} : tableau attendu, reçu rien — {USAGE_LIAISON}"))) };
    let t = tableau(v, quoi, false)?;
    let connue = match (t.len(), t[0].len()) {
        (2, 2) => true,
        (3, 3) => false,
        (l, c) => return Err(err(format!("{quoi} : tableau 2 × 2 (haplotypes) ou 3 × 3 (génotypes) attendu, reçu {l} × {c}"))),
    };
    if t.iter().flatten().all(|x| *x == 0.0) {
        return Err(err(format!("{quoi} : aucun effectif : toutes les cases sont à zéro")));
    }
    let (c, doubles) = if connue {
        ([t[0][0], t[0][1], t[1][0], t[1][1]], 0.0)
    } else {
        ([
            2.0 * t[0][0] + t[0][1] + t[1][0],
            2.0 * t[0][2] + t[0][1] + t[1][2],
            2.0 * t[2][0] + t[1][0] + t[2][1],
            2.0 * t[2][2] + t[1][2] + t[2][1],
        ], t[1][1])
    };
    let n = c.iter().sum::<f64>() + 2.0 * doubles;
    let (pa, pb) = ((c[0] + c[1] + doubles) / n, (c[0] + c[2] + doubles) / n);
    let fixe = |p: f64| p == 0.0 || p == 1.0;
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let h: Option<Haplotypes> = if connue || fixe(pa) || fixe(pb) {
        Some(liaison::phase_connue([c[0] + if fixe(pa) || fixe(pb) { doubles } else { 0.0 }, c[1], c[2], c[3]]))
    } else {
        liaison::phase_inconnue(c, doubles)
    };
    let haplotypes = match &h {
        Some(h) => dict(["AB", "Ab", "aB", "ab"].into_iter().zip(h.p).map(|(nom, p)| Ok((nom, pourcent_de(p)?))).collect::<FariResult<_>>()?),
        None => Value::Null,
    };
    let mut mesures = [Value::Null, Value::Null, Value::Null, Value::Null];
    match &h {
        None => indefinis.push(phrase("haplotypes, d, d_prime, r2 : trop de doubles hétérozygotes (AaBb) : deux répartitions sont aussi vraisemblables l'une que l'autre".into())),
        Some(_) if fixe(pa) || fixe(pb) => {
            let noms = [(pa, "le premier gène"), (pb, "le second gène")].iter().filter(|(p, _)| fixe(*p)).map(|(_, n)| *n).collect::<Vec<_>>().join(" ni ");
            indefinis.push(phrase(format!("d_prime, r2, khi2, p_valeur : {noms} ne varie pas : aucun lien ne peut être mesuré (division par zéro)")));
        }
        Some(h) => {
            let khi2 = if connue { h.n * h.r2() } else { h.gain };
            mesures = [reel(h.d_prime()), reel(h.r2()), reel(khi2), probabilite(proba::khi2_survie(khi2, 1.0))];
            let petit = [pa * pb, pa * (1.0 - pb), (1.0 - pa) * pb, (1.0 - pa) * (1.0 - pb)].into_iter().fold(1.0, f64::min) * n;
            if petit < 5.0 {
                let suite = if connue { " ; test_fisher en donne une exacte" } else { "" };
                remarques.push(phrase(format!("un effectif attendu de {} seulement (moins de 5) : valeur p peu sûre{suite}", cite_nombre(petit))));
            }
        }
    }
    let [d_prime, r2, khi2, p] = mesures;
    Ok(dict(vec![
        ("phase", phrase(if connue { "connue" } else { "estimée" }.into())),
        ("chromosomes", Value::Int(n as i64)),
        ("alleles", dict(vec![("A", pourcent_de(pa)?), ("B", pourcent_de(pb)?)])),
        ("haplotypes", haplotypes),
        ("d", h.as_ref().map_or(Value::Null, |h| reel(h.d()))),
        ("d_prime", d_prime),
        ("r2", r2),
        ("khi2", khi2),
        ("p_valeur", p),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}

// ─── Héritabilité ────────────────────────────────────────────────────────

/// Une part de la variation va de 0 à 100 % ; ce qui en sort est dit.
fn hors_bornes(nom: &str, x: f64, pourquoi: &str) -> Option<Value> {
    (!(-1e-12..=1.0 + 1e-12).contains(&x)).then(|| phrase(format!("« {nom} » de {}, hors de 0 à 100 % : {pourquoi}", en_pourcent(x))))
}

const USAGE_JUMEAUX: &str = "heritabilite_jumeaux({\"monozygotes\": 0.8, \"dizygotes\": 0.5, \"paires_monozygotes\": 200, \"paires_dizygotes\": 200})";

/// Falconer : h² = 2(r₁ − r₂), c² = 2r₂ − r₁, e² = 1 − r₁.
pub(super) fn heritabilite_jumeaux(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "heritabilite_jumeaux";
    au_plus(a, 1, USAGE_JUMEAUX)?;
    let mut o = champs(a.first(), quoi, USAGE_JUMEAUX, &[&["monozygotes", "mz"], &["dizygotes", "dz"], &["paires_monozygotes", "paires_mz"], &["paires_dizygotes", "paires_dz"], NIVEAU])?;
    let mut correlation = |i: usize, nom: &str| match donnee(&mut o[i]) {
        Some(v) => Ok(nombre_ou(&mut Some(v), &format!("« {nom} » (une corrélation)"), 0.0, (-1.0, 1.0), quoi)?.v),
        None => Err(err(format!("{quoi} : « {nom} » manque — {USAGE_JUMEAUX}"))),
    };
    let (mz, dz) = (correlation(0, "monozygotes")?, correlation(1, "dizygotes")?);
    let mut paires = |i: usize, nom: &str| donnee(&mut o[i]).map(|v| {
        let n = effectif(&v, quoi, nom)?;
        if n < 4.0 { Err(err(format!("{quoi} : « {nom} » : au moins 4 paires, reçu {}", fmt_nombre(n)))) } else { Ok(n) }
    }).transpose();
    let paires = match (paires(2, "paires_monozygotes")?, paires(3, "paires_dizygotes")?) {
        (Some(m), Some(d)) => Some((m, d)),
        (None, None) => None,
        (Some(_), None) => return Err(err(format!("{quoi} : « paires_dizygotes » manque : il faut les deux nombres de paires, ou aucun"))),
        (None, Some(_)) => return Err(err(format!("{quoi} : « paires_monozygotes » manque : il faut les deux nombres de paires, ou aucun"))),
    };
    let niv = niveau_lu(o[4].as_ref(), quoi)?;
    let (h, c, e) = (net(2.0 * (mz - dz)), net(2.0 * dz - mz), net(1.0 - mz));
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    remarques.extend(hors_bornes("heritabilite", h, "hasard de l'échantillon, ou modèle qui ne convient pas"));
    remarques.extend(hors_bornes("milieu_commun", c, if c < 0.0 { "les vrais jumeaux se ressemblent plus de deux fois plus que les faux, ce que des effets de gènes qui s'ajoutent n'expliquent pas" } else { "hasard de l'échantillon, ou modèle qui ne convient pas" }));
    let mut d = vec![("heritabilite", pourcent_de(h)?)];
    let (mut ih, mut ic) = (Value::Null, Value::Null);
    if let Some((nm, nd)) = paires {
        if mz.abs() == 1.0 || dz.abs() == 1.0 {
            indefinis.push(phrase("intervalle_heritabilite, intervalle_milieu_commun : une corrélation de 1 ou de -1 annule l'erreur type".into()));
        } else {
            let variance = |r: f64, n: f64| (1.0 - r * r).powi(2) / n;
            let (vm, vd, z) = (variance(mz, nm), variance(dz, nd), calculs::z(niv));
            let autour = |x: f64, v: f64| pourcents((x - z * v.sqrt(), x + z * v.sqrt()));
            (ih, ic) = (autour(h, 4.0 * (vm + vd))?, autour(c, vm + 4.0 * vd)?);
            if nm.min(nd) < 50.0 {
                remarques.push(phrase("moins de 50 paires d'une sorte : intervalles un peu moins sûrs que leur niveau".into()));
            }
        }
        d.push(("intervalle_heritabilite", ih));
    }
    d.push(("milieu_commun", pourcent_de(c)?));
    if paires.is_some() {
        d.push(("intervalle_milieu_commun", ic));
    }
    d.push(("milieu_propre", pourcent_de(e)?));
    if paires.is_some() {
        d.push(("niveau", niveau_v(niv)));
    }
    d.extend([("indefinis", liste(indefinis)), ("remarques", liste(remarques))]);
    Ok(dict(d))
}

/// Sans le bruit de 2 × (0.7 − 0.6).
fn net(x: f64) -> f64 {
    if x.abs() < 1e-12 { 0.0 } else { x }
}

const USAGE_PARENTS: &str = "heritabilite_parents({\"pere\": [178 cm, 172 cm, 181 cm], \"mere\": [165 cm, 160 cm, 170 cm], \"enfant\": [172 cm, 169 cm, 174 cm]})";

/// Pente de la droite des enfants selon les parents : h² pour la moyenne
/// des deux parents, h²/2 pour un seul.
pub(super) fn heritabilite_parents(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "heritabilite_parents";
    au_plus(a, 1, USAGE_PARENTS)?;
    let mut o = champs(a.first(), quoi, USAGE_PARENTS, &[&["pere"], &["mere"], &["enfant"], NIVEAU])?;
    let niv = niveau_lu(o[3].as_ref(), quoi)?;
    let (pere, mere, enfant) = (donnee(&mut o[0]), donnee(&mut o[1]), donnee(&mut o[2]));
    let Some(enfant) = enfant else { return Err(err(format!("{quoi} : « enfant » manque — {USAGE_PARENTS}"))) };
    if pere.is_none() && mere.is_none() {
        return Err(err(format!("{quoi} : « pere », « mere » ou les deux — {USAGE_PARENTS}")));
    }
    let y = serie(Some(&enfant), quoi, "« enfant »", None)?;
    let lue = |v: &Option<Value>, nom: &str| v.as_ref().map(|v| {
        let s = serie(Some(v), quoi, nom, y.first())?;
        if s.len() != y.len() {
            return Err(err(format!("{quoi} : {nom} : {} valeurs, et {} pour « enfant » — une par famille, dans le même ordre", s.len(), y.len())));
        }
        Ok(nombres(&s))
    }).transpose();
    let (pere, mere) = (lue(&pere, "« pere »")?, lue(&mere, "« mere »")?);
    let (x, parents, facteur) = match (pere, mere) {
        (Some(p), Some(m)) => (p.iter().zip(&m).map(|(p, m)| 0.5 * (p + m)).collect::<Vec<f64>>(), "père et mère", 1.0),
        (Some(p), None) => (p, "père", 2.0),
        (None, m) => (m.unwrap_or_default(), "mère", 2.0),
    };
    let y = nombres(&y);
    let n = x.len();
    if n < 3 {
        return Err(err(format!("{quoi} : au moins 3 familles, reçu {n} — deux points sont toujours alignés")));
    }
    let ecart = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        let s = v.iter().map(|x| (x - m).powi(2)).sum::<f64>().sqrt();
        if s <= 1e-13 * m.abs() * (v.len() as f64).sqrt() { 0.0 } else { s }
    };
    let (sx, sy) = (ecart(&x), ecart(&y));
    let lien = if sx > 0.0 && sy > 0.0 { liens::pearson(&x, &y) } else { None };
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let (mut pente, mut h, mut intervalle) = (Value::Null, Value::Null, Value::Null);
    if sx == 0.0 {
        indefinis.push(phrase("pente, heritabilite, intervalle, r, p_valeur : la mesure des parents ne varie pas (division par zéro)".into()));
    } else {
        let r = lien.as_ref().map_or(0.0, |l| l.r);
        let b = r * sy / sx;
        (pente, h) = (rapport(b), pourcent_de(facteur * b)?);
        remarques.extend(hors_bornes("heritabilite", facteur * b, "hasard de l'échantillon, ou enfants et parents qui se ressemblent pour une autre raison"));
        if sy == 0.0 {
            indefinis.push(phrase("intervalle, r, p_valeur : la mesure des enfants ne varie pas".into()));
        } else if r.abs() == 1.0 {
            indefinis.push(phrase("intervalle : les points sont exactement alignés, l'erreur type est nulle".into()));
        } else {
            let ddl = n as f64 - 2.0;
            let marge = student_quantile(1.0 - (1.0 - niv) / 2.0, ddl) * ((1.0 - r) * (1.0 + r) / ddl).sqrt() * sy / sx;
            intervalle = pourcents((facteur * (b - marge), facteur * (b + marge)))?;
        }
    }
    Ok(dict(vec![
        ("parents", phrase(parents.into())),
        ("familles", Value::Int(n as i64)),
        ("pente", pente),
        ("heritabilite", h),
        ("intervalle", intervalle),
        ("r", lien.as_ref().map_or(Value::Null, |l| rapport(l.r))),
        ("p_valeur", lien.as_ref().map_or(Value::Null, |l| probabilite(l.p))),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}
