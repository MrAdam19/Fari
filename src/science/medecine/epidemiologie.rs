//! Médecine, épidémiologie : prévalence, incidence, comparaison de risques
//! et de taux, mesures d'impact, strates.
//! Voir `EPIDEMIOLOGIE.md`.

use super::calculs;
use super::strates::{self, Strate};
use super::taux;
use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
use crate::science::grandeur::{self, fmt_nombre, nature_ou_dim, Grandeur};
use crate::science::{en_grandeur, err, g_toujours};
use crate::value::Value;

/// Cas existants / population, intervalle de Wilson.
pub(super) fn prevalence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "prevalence";
    au_plus(a, 3, "prevalence(cas, population, {\"niveau\": 0.95})")?;
    let vide = Value::Null;
    let cas = effectif(a.first().unwrap_or(&vide), quoi, "cas")?;
    let population = effectif(a.get(1).unwrap_or(&vide), quoi, "population")?;
    let niv = niveau(a.get(2), quoi)?;
    if population == 0.0 {
        return Err(err(format!("{quoi} : prévalence indéfinie : population vide (division par zéro)")));
    }
    if cas > population {
        return Err(err(format!("{quoi} : plus de cas ({}) que de personnes ({}) — prevalence(cas, population)", fmt_nombre(cas), fmt_nombre(population))));
    }
    Ok(dict(vec![
        ("prevalence", pourcent_de(cas / population)?),
        ("intervalle", pourcents(calculs::wilson(cas, population, calculs::z(niv)))?),
        ("niveau", niveau_v(niv)),
    ]))
}

/// Prévalence d'une maladie d'après un test imparfait.
pub(super) fn prevalence_corrigee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "prevalence_corrigee";
    let usage = "prevalence_corrigee(45, 150, {\"sensibilite\": 96 %, \"specificite\": 89 %}), ou l'essai du test : {\"vp\": 90, \"fn\": 10, \"vn\": 170, \"fp\": 30}";
    au_plus(a, 4, usage)?;
    let vide = Value::Null;
    let positifs = effectif(a.first().unwrap_or(&vide), quoi, "positifs")?;
    let testes = effectif(a.get(1).unwrap_or(&vide), quoi, "testés")?;
    let noms: Noms = &[&["sensibilite"], &["specificite"], &["vp", "vrais_positifs"], &["fn", "faux_negatifs"], &["vn", "vrais_negatifs"], &["fp", "faux_positifs"]];
    let c = champs(a.get(2), quoi, usage, noms)?;
    let niv = niveau(a.get(3), quoi)?;
    let z = calculs::z(niv);
    if testes == 0.0 {
        return Err(err(format!("{quoi} : prévalence indéfinie : personne n'est testé (division par zéro)")));
    }
    if positifs > testes {
        return Err(err(format!("{quoi} : plus de positifs ({}) que de personnes testées ({}) — prevalence_corrigee(positifs, testés, test)", fmt_nombre(positifs), fmt_nombre(testes))));
    }
    let requis = |i: usize| match &c[i] {
        Some(v) if !matches!(v, Value::Null) => Ok(v),
        _ => Err(err(format!("{quoi} : « {} » manque — {usage}", noms[i][0]))),
    };
    let essai = c[2..].iter().any(Option::is_some);
    if essai && c[..2].iter().any(Option::is_some) {
        return Err(err(format!("{quoi} : la sensibilité et la spécificité, ou les effectifs de l'essai du test : l'un ou l'autre")));
    }
    let (se, sp, effectifs) = if essai {
        let e = (2..6).map(|i| effectif(requis(i)?, quoi, noms[i][0])).collect::<FariResult<Vec<f64>>>()?;
        let (vp, malades, vn, sains) = (e[0], e[0] + e[1], e[2], e[2] + e[3]);
        for (n, nom, qui) in [(malades, "sensibilité", "aucun malade (vp + fn = 0)"), (sains, "spécificité", "aucun non-malade (vn + fp = 0)")] {
            if n == 0.0 {
                return Err(err(format!("{quoi} : {nom} indéfinie : {qui}")));
            }
        }
        (vp / malades, vn / sains, Some(((vp, malades), (vn, sains))))
    } else {
        let connue = |i: usize| {
            let g = proportion(requis(i)?, quoi, noms[i][0])?;
            if g.inc.is_empty() { Ok(g.v) } else { Err(err(format!("{quoi} : « {} » : sans incertitude ; pour en tenir compte, donner les effectifs de l'essai du test (vp, fn, vn, fp)", noms[i][0]))) }
        };
        (connue(0)?, connue(1)?, None)
    };
    if se + sp <= 1.0 {
        return Err(err(format!("{quoi} : prévalence indéfinie : sensibilité + spécificité = {}, le test ne fait pas mieux que le hasard", pourcent_de(se + sp)?.to_display())));
    }
    let (mut remarques, mut indefinis) = (Vec::new(), Vec::new());
    let apparente = positifs / testes;
    let intervalle_apparent = calculs::wilson(positifs, testes, z);
    let p = taux::rogan_gladen(apparente, se, sp);
    if !(0.0..=1.0).contains(&p) {
        let (borne, pourquoi) = if p < 0.0 { ("0", "moins de positifs que de faux positifs attendus") } else { ("100 %", "plus de positifs que la sensibilité n'en permet") };
        remarques.push(Value::Str(format!("prévalence arrêtée à {borne} : le calcul donne {}, {pourquoi} — le hasard, ou un test moins bon qu'on ne le croit", pourcent_de(p)?.to_display())));
    }
    let bornes = match effectifs {
        None => Some((taux::rogan_gladen(intervalle_apparent.0, se, sp), taux::rogan_gladen(intervalle_apparent.1, se, sp))),
        Some((malades, sains)) => {
            if se < 0.5 || sp < 0.5 {
                remarques.push(Value::Str("sensibilité ou spécificité sous 50 % : l'intervalle de Lang et Reiczigel n'a pas été essayé si bas".into()));
            }
            taux::intervalle_corrige((positifs, testes), malades, sains, z)
        }
    };
    let intervalle = match bornes {
        None => {
            indefinis.push(Value::Str("intervalle indéfini : avec si peu de personnes dans l'essai, le test ne se distingue pas du hasard".into()));
            Value::Null
        }
        Some((bas, haut)) if haut < 0.0 || bas > 1.0 => {
            indefinis.push(Value::Str(format!("intervalle indéfini : le calcul le donne tout entier {} ({} à {}) ; les données contredisent cette sensibilité ou cette spécificité", if haut < 0.0 { "sous 0" } else { "au-dessus de 100 %" }, pourcent_de(bas)?.to_display(), pourcent_de(haut)?.to_display())));
            Value::Null
        }
        Some(b) => pourcents(borner(b, (0.0, 1.0), "de la prévalence", &mut remarques))?,
    };
    Ok(dict(vec![
        ("prevalence", pourcent_de(p.clamp(0.0, 1.0))?),
        ("intervalle", intervalle),
        ("apparente", pourcent_de(apparente)?),
        ("intervalle_apparent", pourcents(intervalle_apparent)?),
        ("sensibilite", pourcent_de(se)?),
        ("specificite", pourcent_de(sp)?),
        ("niveau", niveau_v(niv)),
        ("remarques", liste(remarques)),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Nouveaux cas / personnes-temps, intervalle exact de Garwood.
pub(super) fn incidence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "incidence";
    au_plus(a, 3, "incidence(cas, personnes-temps, {\"niveau\": 0.95})")?;
    let vide = Value::Null;
    let cas = effectif(a.first().unwrap_or(&vide), quoi, "cas")?;
    let t = personnes_temps(a.get(1).unwrap_or(&vide), quoi, "personnes-temps")?;
    let niv = niveau(a.get(2), quoi)?;
    if t.v == 0.0 {
        return Err(err(format!("{quoi} : incidence indéfinie : aucune personne suivie (0 personne-temps, division par zéro)")));
    }
    let (bas, haut) = calculs::garwood(cas, niv);
    Ok(dict(vec![("taux", par_temps(cas, &t)?), ("intervalle", liste(vec![par_temps(bas, &t)?, par_temps(haut, &t)?])), ("niveau", niveau_v(niv))]))
}

/// Cas et total de deux groupes : `[cas exposés, exposés, cas non exposés,
/// non exposés]`. Un groupe vide est une erreur.
fn quatre_effectifs(v: Option<&Value>, quoi: &str, usage: &str) -> FariResult<[f64; 4]> {
    let e = effectifs_nommes(v, quoi, usage)?;
    for (total, groupe) in [(1, "exposés"), (3, "non exposés")] {
        if e[total] == 0.0 {
            return Err(err(format!("{quoi} : risque indéfini : groupe des {groupe} vide ({} = 0, division par zéro)", QUATRE[total][0])));
        }
    }
    Ok(e)
}

const QUATRE: Noms = &[&["cas_exposes"], &["total_exposes"], &["cas_non_exposes"], &["total_non_exposes"]];

/// Comme `quatre_effectifs`, mais un groupe peut être vide.
fn effectifs_nommes(v: Option<&Value>, quoi: &str, usage: &str) -> FariResult<[f64; 4]> {
    let c = champs_requis(v, quoi, usage, QUATRE)?;
    let mut e = [0.0; 4];
    for (i, x) in c.iter().enumerate() {
        e[i] = effectif(x, quoi, QUATRE[i][0])?;
    }
    for k in [0, 2] {
        if e[k] > e[k + 1] {
            return Err(err(format!("{quoi} : « {} » ({}) dépasse « {} » ({}) — le total compte les cas et les non-cas", QUATRE[k][0], fmt_nombre(e[k]), QUATRE[k + 1][0], fmt_nombre(e[k + 1]))));
        }
    }
    Ok(e)
}

/// Risque relatif (Katz), rapport de cotes (Woolf), différence de risques
/// (Newcombe, 1998, méthode 10).
pub(super) fn comparer_risques(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "comparer_risques";
    let usage = "comparer_risques({\"cas_exposes\": 30, \"total_exposes\": 200, \"cas_non_exposes\": 12, \"total_non_exposes\": 200})";
    au_plus(a, 2, usage)?;
    let [x1, n1, x2, n2] = quatre_effectifs(a.first(), quoi, usage)?;
    let niv = niveau(a.get(1), quoi)?;
    let z = calculs::z(niv);
    let mut indefinis = Vec::new();
    let (rr, irr) = mesure(calculs::risque_relatif(x1, n1, x2, n2, z), &mut indefinis);
    let (rc, irc) = mesure(calculs::rapport_cotes(x1, n1, x2, n2, z), &mut indefinis);
    Ok(dict(vec![
        ("risque_exposes", pourcent_de(x1 / n1)?),
        ("risque_non_exposes", pourcent_de(x2 / n2)?),
        ("difference_risques", pourcent_de(x1 / n1 - x2 / n2)?),
        ("intervalle_difference", pourcents(calculs::newcombe(x1, n1, x2, n2, z))?),
        ("risque_relatif", rr),
        ("intervalle_risque_relatif", irr),
        ("rapport_cotes", rc),
        ("intervalle_rapport_cotes", irc),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

/// Personnes-temps avec leur unité (`6400 an`).
pub(super) fn personnes_temps(v: &Value, quoi: &str, nom: &str) -> FariResult<Grandeur> {
    let exemple = "6400 an pour 6400 personnes-années";
    let Some(t) = (match v {
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    }) else {
        return Err(err(format!("{quoi} : {nom} attendues ({exemple}), reçu {}", montrer(v))));
    };
    if t.unite.est_vide() {
        return Err(err(format!("{quoi} : les {nom} n'ont pas d'unité (reçu {}) — écrire par exemple {exemple}", t.afficher())));
    }
    if t.dim() != u("s").dim() {
        return Err(err(format!("{quoi} : {nom} attendues ({exemple}), reçu {} ({})", t.afficher(), nature_ou_dim(&t.dim()))));
    }
    if !t.inc.is_empty() || !t.v.is_finite() || t.v < 0.0 {
        return Err(err(format!("{quoi} : {nom} positives et sans incertitude attendues, reçu {}", t.afficher())));
    }
    Ok(t)
}

/// `x` cas pour une unité de `temps`, à quatre chiffres.
pub(super) fn par_temps(x: f64, temps: &Grandeur) -> FariResult<Value> {
    let mut g = r(grandeur::diviser(&Grandeur::nombre(x), temps))?;
    g.chiffres = Some(4);
    Ok(g_toujours(g))
}

/// Comparer deux taux d'incidence.
pub(super) fn comparer_taux(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "comparer_taux";
    let usage = "comparer_taux({\"cas_exposes\": 11, \"temps_exposes\": 800 an, \"cas_non_exposes\": 21, \"temps_non_exposes\": 3011 an})";
    au_plus(a, 2, usage)?;
    let noms: Noms = &[&["cas_exposes"], &["temps_exposes"], &["cas_non_exposes"], &["temps_non_exposes"]];
    let c = champs_requis(a.first(), quoi, usage, noms)?;
    let niv = niveau(a.get(1), quoi)?;
    let (x1, x2) = (effectif(&c[0], quoi, noms[0][0])?, effectif(&c[2], quoi, noms[2][0])?);
    let t1 = personnes_temps(&c[1], quoi, "personnes-temps des exposés")?;
    let t2 = r(personnes_temps(&c[3], quoi, "personnes-temps des non exposés")?.convertir(&t1.unite))?;
    for (t, groupe) in [(&t1, "exposés"), (&t2, "non exposés")] {
        if t.v == 0.0 {
            return Err(err(format!("{quoi} : taux indéfini : aucune personne suivie chez les {groupe} (0 personne-temps, division par zéro)")));
        }
    }
    let k = taux::comparer((x1, t1.v), (x2, t2.v), niv);
    let un = Grandeur::new(1.0, t1.unite.clone());
    let mut indefinis = Vec::new();
    let (rapport, intervalle) = mesure(k.rapport, &mut indefinis);
    Ok(dict(vec![
        ("taux_exposes", par_temps(x1 / t1.v, &un)?),
        ("taux_non_exposes", par_temps(x2 / t2.v, &un)?),
        ("difference_taux", par_temps(x1 / t1.v - x2 / t2.v, &un)?),
        ("intervalle_difference", liste(vec![par_temps(k.difference.0, &un)?, par_temps(k.difference.1, &un)?])),
        ("rapport_taux", rapport),
        ("intervalle_rapport", intervalle),
        ("p_valeur", probabilite(k.p)),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
    ]))
}

const TEMOINS: &str = "cas-temoins";

/// Parts attribuables, et nombre de sujets à exposer pour un cas de plus ou
/// de moins.
pub(super) fn mesures_impact(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "mesures_impact";
    let usage = "mesures_impact({\"cas_exposes\": 30, \"total_exposes\": 74, \"cas_non_exposes\": 29, \"total_non_exposes\": 115}, {\"part_exposee\": 25 %})";
    au_plus(a, 2, usage)?;
    let [x1, n1, x2, n2] = quatre_effectifs(a.first(), quoi, usage)?;
    let o = options(a.get(1), quoi, "{\"part_exposee\": 25 %, \"etude\": \"cas-temoins\", \"niveau\": 0.95}", &[NIVEAU, &["part_exposee"], &["etude"]])?;
    let niv = niveau_lu(o[0].as_ref(), quoi)?;
    let z = calculs::z(niv);
    let exposes = o[1].as_ref().map(|v| {
        let p = proportion(v, quoi, "part_exposee")?;
        if p.inc.is_empty() { Ok(p.v) } else { Err(err(format!("{quoi} : « part_exposee » : proportion sans incertitude attendue, reçu {}", montrer(v)))) }
    }).transpose()?;
    let temoins = match &o[2] {
        None => false,
        Some(Value::Str(s)) if s == "cohorte" => false,
        Some(Value::Str(s)) if s == TEMOINS || s == "cas-témoins" => true,
        Some(v) => return Err(err(format!("{quoi} : « etude » : \"cohorte\" ou \"{TEMOINS}\", reçu {}", montrer(v)))),
    };
    let mut indefinis = Vec::new();
    // Tout part du risque relatif, ou du rapport de cotes en cas-témoins.
    let (nom, m) = if temoins { ("rapport de cotes", calculs::rapport_cotes(x1, n1, x2, n2, z)) } else { ("risque relatif", calculs::risque_relatif(x1, n1, x2, n2, z)) };
    let (association, bornes) = (m.valeur, m.intervalle);
    indefinis.extend(m.raison.map(Value::Str));
    let intervalle = |i: Option<(f64, f64)>| i.map_or(Ok(Value::Null), pourcents);
    let ou_nul = |x: Option<f64>| x.map_or(Ok(Value::Null), pourcent_de);
    let attribuable = |x: f64| 1.0 - 1.0 / x;
    if association == Some(0.0) {
        indefinis.push(Value::Str("part attribuable aux exposés indéfinie : aucun cas chez les exposés (division par zéro)".into()));
    }
    let fini = association.filter(|x| *x > 0.0);
    let cases = [x1, n1 - x1, x2, n2 - x2];
    let (population, bornes_population) = match (exposes, association) {
        (Some(p), Some(x)) => (Some(taux::part_levin(p, x)), bornes.map(|(b, h)| (taux::part_levin(p, b), taux::part_levin(p, h)))),
        (Some(_), None) => (None, None),
        (None, _) if x1 + x2 == 0.0 => {
            indefinis.push(Value::Str("part dans la population indéfinie : aucun cas (division par zéro)".into()));
            (None, None)
        }
        (None, _) if temoins && n2 == x2 => {
            indefinis.push(Value::Str("part dans la population indéfinie : aucun témoin non exposé (division par zéro)".into()));
            (None, None)
        }
        (None, _) => {
            let (v, i) = if temoins { taux::part_population_temoins(cases, z) } else { taux::part_population(cases, z) };
            if i.is_none() {
                indefinis.push(Value::Str("intervalle de la part dans la population indéfini : aucun cas chez les non exposés, ou erreur-type nulle".into()));
            }
            (Some(v), i)
        }
    };
    let mut paires = vec![
        ("mesure", Value::Str(nom.into())),
        ("part_attribuable", ou_nul(fini.map(attribuable))?),
        ("intervalle_attribuable", intervalle(bornes.map(|(b, h)| (attribuable(b), attribuable(h))))?),
        ("part_evitee", ou_nul(association.map(|x| 1.0 - x))?),
        ("intervalle_evitee", intervalle(bornes.map(|(b, h)| (1.0 - h, 1.0 - b)))?),
        ("part_population", ou_nul(population)?),
        ("intervalle_population", intervalle(bornes_population)?),
    ];
    // Un cas de plus (ou de moins) pour combien d'exposés ? L'inverse de la
    // différence de risques (Altman, 1998).
    let (mut sujets, mut sens, mut bornes_sujets) = (Value::Null, Value::Null, Value::Null);
    if temoins {
        indefinis.push(Value::Str("nombre de sujets indéfini : une étude cas-témoins ne donne pas les risques".into()));
    } else {
        let d = x1 / n1 - x2 / n2;
        let (bas, haut) = calculs::newcombe(x1, n1, x2, n2, z);
        if d == 0.0 {
            indefinis.push(Value::Str("nombre de sujets indéfini : les deux risques sont égaux (division par zéro)".into()));
        } else {
            sujets = rapport((1.0 / d).abs());
            sens = Value::Str(if d > 0.0 { "un cas de plus" } else { "un cas de moins" }.into());
            if bas > 0.0 || haut < 0.0 {
                let (p, g) = (bas.abs().min(haut.abs()), bas.abs().max(haut.abs()));
                bornes_sujets = liste(vec![rapport(1.0 / g), rapport(1.0 / p)]);
            } else {
                let cote = |x: f64, mot: &str| if x == 0.0 { "l'infini".to_string() } else { format!("un cas de {mot} pour {} exposés", fmt_nombre(arrondi_sig(1.0 / x.abs(), 4))) };
                indefinis.push(Value::Str(format!("intervalle du nombre de sujets indéfini : les deux risques sont peut-être égaux ; il va de {} à {}, en passant par l'infini (aucun effet)", cote(bas, "moins"), cote(haut, "plus"))));
            }
        }
    }
    paires.extend([("sujets_par_cas", sujets), ("sens", sens), ("intervalle_sujets", bornes_sujets), ("niveau", niveau_v(niv)), ("indefinis", liste(indefinis))]);
    Ok(dict(paires))
}

/// Une strate : tableau `[[cas, non-cas], [cas, non-cas]]`, exposés d'abord,
/// ou les quatre effectifs nommés de `comparer_risques`.
pub(super) fn strate(v: &Value, quoi: &str, usage: &str) -> FariResult<Strate> {
    if let Value::Dict(_) = v {
        let [x1, n1, x2, n2] = effectifs_nommes(Some(v), quoi, usage)?;
        return Ok([x1, n1 - x1, x2, n2 - x2]);
    }
    let t = tableau(v, quoi, false)?;
    match (&t[..], t[0].len()) {
        ([e, n], 2) => Ok([e[0], e[1], n[0], n[1]]),
        _ => Err(err(format!("{quoi} : tableau de 2 lignes (exposés, non exposés) et 2 colonnes (cas, non-cas) attendu, reçu {} × {}", t.len(), t[0].len()))),
    }
}

/// Mesures communes à plusieurs strates.
pub(super) fn mantel_haenszel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "mantel_haenszel";
    let usage = "mantel_haenszel({\"jeunes\": [[19, 33], [4, 40]], \"âgés\": [[6, 4], [5, 11]]})";
    au_plus(a, 2, usage)?;
    let bruts = groupes_bruts(a.first(), quoi, usage)?;
    let niv = niveau(a.get(1), quoi)?;
    let z = calculs::z(niv);
    let mut lues: Vec<Strate> = Vec::new();
    let (mut remarques, mut indefinis) = (Vec::new(), Vec::new());
    for (_, texte, v) in &bruts {
        // « groupe « X » » devient « strate « X » » : un groupe est exposé ou non.
        let texte = texte.replacen("groupe", "strate", 1);
        let s = strate(v, &format!("{quoi} : {texte}"), usage)?;
        if s.iter().sum::<f64>() == 0.0 {
            return Err(err(format!("{quoi} : {texte} : personne dans cette strate — la retirer")));
        }
        if !strates::utile(s) {
            remarques.push(Value::Str(format!("{texte} : sans exposés, sans non-exposés, sans cas ou sans non-cas, elle ne dit rien du rapport de cotes")));
        }
        lues.push(s);
    }
    let m = strates::mantel_haenszel(&lues, z);
    let totaux = lues.iter().fold([0.0; 4], |t, s| [t[0] + s[0], t[1] + s[1], t[2] + s[2], t[3] + s[3]]);
    let [ta, tb, tc, td] = totaux;
    for (n, groupe) in [(ta + tb, "exposés"), (tc + td, "non exposés")] {
        if n == 0.0 {
            return Err(err(format!("{quoi} : aucune personne dans le groupe des {groupe}, toutes strates réunies — rien à comparer")));
        }
    }
    let seule = |s: &Strate| calculs::rapport_cotes(s[0], s[0] + s[1], s[2], s[2] + s[3], z).valeur;
    let ou_nul = |x: Option<f64>| x.map_or(Value::Null, rapport);
    let (cotes, icotes) = mesure(m.rapport_cotes, &mut indefinis);
    let (risque, irisque) = mesure(m.risque_relatif, &mut indefinis);
    let (difference, idifference) = match m.difference {
        Some((d, i)) => {
            if i.is_none() {
                indefinis.push(Value::Str("intervalle de la différence de risques indéfini : erreur-type nulle".into()));
            }
            (pourcent_de(d)?, i.map_or(Ok(Value::Null), pourcents)?)
        }
        None => {
            indefinis.push(Value::Str("différence de risques indéfinie : aucune strate n'a les deux groupes".into()));
            (Value::Null, Value::Null)
        }
    };
    if m.khi2.is_none() {
        indefinis.push(Value::Str("test indéfini : aucune strate ne compare des cas et des non-cas dans les deux groupes".into()));
    }
    if m.homogeneite.is_none() {
        indefinis.push(Value::Str("test d'homogénéité indéfini : il faut un rapport de cotes commun et au moins 2 strates qui le renseignent".into()));
    }
    let p = |x: Option<f64>, ddl: f64| x.map_or(Value::Null, |k| probabilite(strates::p_khi2(k, ddl)));
    let (simple, corrige) = (m.khi2.map(|k| k.0), m.khi2.map(|k| k.1));
    let ddl = m.homogeneite.map(|h| h.1);
    Ok(dict(vec![
        ("strates", liste(bruts.iter().map(|b| b.0.clone()).collect())),
        ("rapport_cotes", cotes),
        ("intervalle_rapport_cotes", icotes),
        ("risque_relatif", risque),
        ("intervalle_risque_relatif", irisque),
        ("difference_risques", difference),
        ("intervalle_difference", idifference),
        ("khi2", ou_nul(simple)),
        ("p_valeur", p(simple, 1.0)),
        ("khi2_corrige", ou_nul(corrige)),
        ("p_corrigee", p(corrige, 1.0)),
        ("rapports_cotes_strates", liste(lues.iter().map(|s| ou_nul(seule(s))).collect())),
        ("homogeneite", ou_nul(m.homogeneite.map(|h| h.0))),
        ("ddl_homogeneite", ddl.map_or(Value::Null, |d| Value::Int(d as i64))),
        ("p_homogeneite", p(m.homogeneite.map(|h| h.0), ddl.unwrap_or(1.0))),
        ("rapport_cotes_brut", ou_nul(seule(&totaux))),
        ("risque_relatif_brut", ou_nul(calculs::risque_relatif(ta, ta + tb, tc, tc + td, z).valeur)),
        ("niveau", niveau_v(niv)),
        ("remarques", liste(remarques)),
        ("indefinis", liste(indefinis)),
    ]))
}
