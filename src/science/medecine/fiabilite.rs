//! Médecine, biostatistique : fiabilité des mesures. Plusieurs juges,
//! corrélation intraclasse, alpha de Cronbach. Voir `BIOSTATISTIQUE.md`.

use super::biostatistique::{avis_lu, avis_v, categories_lues, poids_accord, poids_lus, poids_v, Avis};
use super::calculs;
use super::groupes::phrase;
use super::juges::{self, Coefficient, Modele};
use super::lecture::*;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::valeur::montrer;
use crate::science::donnees::signal::student_quantile;
use crate::science::err;
use crate::science::grandeur::{fmt_nombre, Grandeur};
use crate::value::{Value, Verrou as _};

/// Ce que sont les lignes et les colonnes d'un tableau.
struct Sorte {
    ligne: &'static str,
    colonne: &'static str,
}

const JUGES: Sorte = Sorte { ligne: "sujet", colonne: "juge" };
const QUESTIONS: Sorte = Sorte { ligne: "personne", colonne: "question" };

/// Une colonne : son nom (ou son numéro), le même pour un message, ses cases.
type Colonne = (Value, String, Vec<Value>);

/// Tableau sans trou, lu en colonnes : une liste par ligne, ou un
/// dictionnaire d'une liste par colonne. Au moins 2 × 2.
fn colonnes(v: Option<&Value>, quoi: &str, usage: &str, s: &Sorte) -> FariResult<Vec<Colonne>> {
    let (ligne, colonne) = (s.ligne, s.colonne);
    let cases = |x: &Value, nom: &str| crate::maths::elements(x).ok_or_else(|| err(format!("{quoi} : {nom} : liste attendue, reçu {} — {usage}", montrer(x))));
    let lues: Vec<Colonne> = match v {
        Some(Value::Dict(d)) => d.0.verrou().iter().map(|(k, x)| {
            let nom = format!("{colonne} « {k} »");
            let c = cases(x, &nom)?;
            Ok((Value::Str(k.to_string()), nom, c))
        }).collect::<FariResult<_>>()?,
        Some(l @ (Value::List(_) | Value::Matrice(_))) => {
            let lignes: Vec<Vec<Value>> = match l {
                Value::Matrice(m) => m.0.verrou().lignes(),
                _ => elements(Some(l), quoi, "tableau")?.iter().enumerate().map(|(i, x)| cases(x, &format!("{ligne} {}", i + 1))).collect::<FariResult<_>>()?,
            };
            let k = lignes[0].len();
            if let Some(i) = lignes.iter().position(|l| l.len() != k) {
                return Err(err(format!("{quoi} : {ligne} {} : {} cases, et {k} pour le premier — une case par {colonne}, la même place pour chacun", i + 1, lignes[i].len())));
            }
            (0..k).map(|j| (Value::Int(j as i64 + 1), format!("{colonne} {}", j + 1), lignes.iter().map(|l| l[j].clone()).collect())).collect()
        }
        _ => return Err(err(format!("{quoi} : tableau attendu, reçu {} — {usage}", v.map_or("rien".into(), montrer)))),
    };
    if lues.len() < 2 {
        return Err(err(format!("{quoi} : au moins 2 {colonne}s — {usage}")));
    }
    let n = lues[0].2.len();
    if let Some((_, nom, c)) = lues.iter().find(|c| c.2.len() != n) {
        return Err(err(format!("{quoi} : {nom} : {} valeurs, et {n} pour {} — une par {ligne}, dans le même ordre", c.len(), lues[0].1)));
    }
    if n < 2 {
        return Err(err(format!("{quoi} : au moins 2 {ligne}s — {usage}")));
    }
    Ok(lues)
}

/// Les mêmes colonnes, en mesures de la même sorte.
fn mesures(v: Option<&Value>, quoi: &str, usage: &str, s: &Sorte) -> FariResult<(Vec<String>, Vec<Vec<Grandeur>>)> {
    let (mut noms, mut series) = (Vec::new(), Vec::<Vec<Grandeur>>::new());
    for (_, nom, c) in colonnes(v, quoi, usage, s)? {
        let modele = series.first().map(|s| s[0].clone());
        series.push(serie(Some(&liste(c)), quoi, &nom, modele.as_ref())?);
        noms.push(nom);
    }
    Ok((noms, series))
}

/// Écart dû à l'arrondi de mesures de cette taille.
fn bruit(v: &[Vec<f64>]) -> f64 {
    1e-13 * v.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()))
}

fn entre((b, h): (f64, f64)) -> Value {
    liste(vec![rapport(b), rapport(h)])
}

// ─── Plusieurs juges ─────────────────────────────────────────────────────

/// Kappa de Fleiss et alpha de Krippendorff.
pub(super) fn accord_juges(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "accord_juges";
    let usage = "accord_juges([[\"oui\", \"oui\", \"non\"], [\"non\", \"non\", \"non\"]])";
    au_plus(a, 2, usage)?;
    let mut o = options(a.get(1), quoi, "{\"poids\": \"lineaire\", \"niveau\": 0.95}", &[&["donnees"], &["poids"], &["categories"], NIVEAU])?;
    let en_effectifs = choix(&mut o[0], "donnees", &["avis", "effectifs"], quoi)? == 1;
    let puissance = poids_lus(o[1].as_ref(), quoi)?;
    let niv = niveau_lu(o[3].as_ref(), quoi)?;
    let donnees = donnee(&mut o[2]);
    let (n, categories, juges) = if en_effectifs { par_effectifs(a.first(), donnees.as_ref(), quoi)? } else { par_avis(a.first(), donnees.as_ref(), puissance.is_some(), quoi, usage)? };

    let avis: Vec<f64> = n.iter().map(|l| l.iter().sum()).collect();
    if let Some(i) = avis.iter().position(|r| *r == 0.0) {
        return Err(err(format!("{quoi} : sujet {} : aucun avis — le retirer soi-même : rien n'est écarté en silence", i + 1)));
    }
    if avis.iter().all(|r| *r < 2.0) {
        return Err(err(format!("{quoi} : accord indéfini : aucun sujet n'a au moins deux avis")));
    }
    let r = juges::accord(&n, &poids_accord(&categories, puissance));
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let mut lire = |c: Option<Coefficient>, nom: &str, de: &str| match c {
        None => {
            indefinis.push(phrase(format!("{nom} indéfini : tous les avis vont dans une seule catégorie, le hasard suffit à les mettre d'accord (division par zéro)")));
            (Value::Null, Value::Null)
        }
        Some(c) if c.erreur < 1e-12 => {
            let cause = if c.valeur > 1.0 - 1e-12 { "accord parfait" } else { "tous les sujets donnent le même accord" };
            indefinis.push(phrase(format!("intervalle {de} indéfini : {cause} (erreur-type nulle)")));
            (rapport(c.valeur), Value::Null)
        }
        Some(c) => {
            let marge = student_quantile((1.0 + niv) / 2.0, n.len() as f64 - 1.0) * c.erreur;
            (rapport(c.valeur), entre(borner((c.valeur - marge, c.valeur + marge), (-1.0, 1.0), de, &mut remarques)))
        }
    };
    let (kappa, intervalle) = lire(r.kappa, "kappa", "de kappa");
    let (alpha, intervalle_alpha) = lire(r.alpha, "alpha", "d'alpha");
    let total: f64 = avis.iter().sum();
    if let Some(k) = juges {
        let manquants = (k * n.len()) as f64 - total;
        if manquants > 0.0 {
            remarques.push(phrase(format!("{} : chaque sujet est jugé sur les avis donnés, ce qui suppose que les manques sont dus au hasard", if manquants == 1.0 { "1 avis manque".into() } else { format!("{manquants} avis manquent") })));
        }
    }
    let seuls = avis.iter().filter(|r| **r < 2.0).count();
    if seuls > 0 {
        remarques.push(phrase(format!("{} : compté dans la part de chaque catégorie pour kappa, pas pour alpha", if seuls == 1 { "1 sujet n'a qu'un avis".into() } else { format!("{seuls} sujets n'ont qu'un avis") })));
    }
    let (moins, plus) = avis.iter().fold((f64::INFINITY, 0.0_f64), |(m, p), r| (m.min(*r), p.max(*r)));
    let mut paires = vec![("sujets", Value::Int(n.len() as i64))];
    paires.extend(juges.map(|k| ("juges", Value::Int(k as i64))));
    paires.extend(vec![
        ("avis", Value::Int(total as i64)),
        ("avis_par_sujet", liste(vec![Value::Int(moins as i64), Value::Int(plus as i64)])),
        ("categories", liste(categories.iter().map(avis_v).collect())),
        ("parts", liste(r.parts.iter().map(|p| pourcent_de(*p)).collect::<FariResult<_>>()?)),
        ("accord_observe", pourcent_de(r.observe)?),
        ("accord_hasard", pourcent_de(r.hasard)?),
        ("kappa", kappa),
        ("intervalle", intervalle),
        ("alpha", alpha),
        ("intervalle_alpha", intervalle_alpha),
        ("poids", poids_v(puissance)),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]);
    Ok(dict(paires))
}

/// Nombre d'avis par sujet et par catégorie, catégories, juges.
type Repartition = (Vec<Vec<f64>>, Vec<Avis>, Option<usize>);

fn par_avis(v: Option<&Value>, donnees: Option<&Value>, ordonnees: bool, quoi: &str, usage: &str) -> FariResult<Repartition> {
    let colonnes = colonnes(v, quoi, usage, &JUGES)?;
    let sujets = colonnes[0].2.len();
    // Lus sujet par sujet : c'est l'ordre des catégories rencontrées.
    let mut lus: Vec<Vec<Option<Avis>>> = Vec::new();
    for i in 0..sujets {
        lus.push(colonnes.iter().map(|(_, nom, c)| match &c[i] {
            Value::Null => Ok(None),
            x => avis_lu(x, quoi, &format!("sujet {}, {nom}", i + 1)).map(Some),
        }).collect::<FariResult<_>>()?);
    }
    let categories = categories_lues(lus.iter().flatten().flatten(), donnees, ordonnees, quoi)?;
    let mut n = vec![vec![0.0; categories.len()]; sujets];
    for (i, l) in lus.iter().enumerate() {
        for (x, (_, nom, c)) in l.iter().zip(&colonnes) {
            let Some(x) = x else { continue };
            let Some(j) = categories.iter().position(|c| c == x) else {
                return Err(err(format!("{quoi} : sujet {}, {nom} : {} absent de « categories »", i + 1, montrer(&c[i]))));
            };
            n[i][j] += 1.0;
        }
    }
    Ok((n, categories, Some(colonnes.len())))
}

fn par_effectifs(v: Option<&Value>, donnees: Option<&Value>, quoi: &str) -> FariResult<Repartition> {
    let Some(v) = v else {
        return Err(err(format!("{quoi} : tableau attendu, reçu rien — accord_juges([[3, 0], [1, 2]], {{\"donnees\": \"effectifs\"}})")));
    };
    let n = tableau(v, quoi, false)?;
    let q = n[0].len();
    let categories = match donnees {
        None => (1..=q).map(|j| Avis::Nombre(j as f64)).collect(),
        Some(d) => categories_lues([].iter(), Some(d), true, quoi)?,
    };
    if categories.len() != q {
        return Err(err(format!("{quoi} : {} catégories données, et {q} colonnes — une par colonne, dans le même ordre", categories.len())));
    }
    Ok((n, categories, None))
}

// ─── Corrélation intraclasse ─────────────────────────────────────────────

const MODELES: &[&str] = &["accord", "coherence", "un_facteur"];

/// Des mesures répétées des mêmes sujets : part de la variance qui vient des
/// sujets, et erreur d'une mesure.
pub(super) fn correlation_intraclasse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "correlation_intraclasse";
    let usage = "correlation_intraclasse([[7.1, 7.4], [5.0, 5.3], [8.2, 7.9]])";
    au_plus(a, 2, usage)?;
    let mut o = options(a.get(1), quoi, "{\"modele\": \"accord\", \"niveau\": 0.95}", &[&["modele"], NIVEAU])?;
    let m = choix(&mut o[0], "modele", MODELES, quoi)?;
    let modele = [Modele::Accord, Modele::Coherence, Modele::UnFacteur][m];
    let niv = niveau_lu(o[1].as_ref(), quoi)?;
    let (_, series) = mesures(a.first(), quoi, usage, &JUGES)?;
    let v: Vec<Vec<f64>> = series.iter().map(|s| nombres(s)).collect();
    let (n, k) = (v[0].len(), v.len());
    let lignes: Vec<Vec<f64>> = (0..n).map(|i| v.iter().map(|c| c[i]).collect()).collect();
    let c = juges::carres(&lignes, bruit(&v));
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let r = c.icc(modele, niv);
    let f = c.f(modele);
    match &r {
        None => indefinis.push(phrase("icc indéfini : toutes les mesures sont égales (division par zéro)".into())),
        Some(r) => {
            if f.is_none() {
                indefinis.push(phrase(format!("intervalles et test F indéfinis : aucune erreur de mesure{} (division par zéro)", if m == 2 { ", chaque sujet a toujours la même mesure" } else { ", chaque juge garde le même écart avec les autres" })));
            }
            if r.moyenne.is_none() {
                indefinis.push(phrase("icc_moyenne indéfini : la moyenne des mesures est la même pour tous les sujets (division par zéro)".into()));
            } else if f.is_some() && r.intervalle_moyenne.is_none() {
                indefinis.push(phrase("intervalle d'icc_moyenne indéfini : la borne basse d'icc est trop basse pour cette formule".into()));
            }
            if r.un < 0.0 {
                remarques.push(phrase("icc négatif : les mesures d'un même sujet diffèrent plus que les sujets entre eux ; une part de variance ne peut pas être négative, c'est une estimation très imprécise de 0, laissée telle quelle".into()));
            }
            if modele == Modele::Accord && c.variance_juges() < 0.0 {
                remarques.push(phrase("variance des juges estimée négative, comptée pour 0 dans erreur_mesure : les juges diffèrent moins entre eux que le hasard ne le ferait attendre".into()));
            }
        }
    }
    let unite = unite_ecart(&series[0])?;
    let modele_mesure = &series[0][0];
    let erreur = c.erreur_mesure(modele);
    let moyenne = |s: &Vec<f64>| court(s.iter().sum::<f64>() / n as f64, &modele_mesure.unite);
    let nombre = |x: Option<f64>| x.map_or(Value::Null, rapport);
    let ddl = |x: f64| Value::Int(x as i64);
    Ok(dict(vec![
        ("sujets", Value::Int(n as i64)),
        ("juges", Value::Int(k as i64)),
        ("modele", phrase(MODELES[m].into())),
        ("moyennes", liste(v.iter().map(moyenne).collect())),
        ("icc", nombre(r.as_ref().map(|r| r.un))),
        ("intervalle", r.as_ref().and_then(|r| r.intervalle_un).map_or(Value::Null, entre)),
        ("icc_moyenne", nombre(r.as_ref().and_then(|r| r.moyenne))),
        ("intervalle_moyenne", r.as_ref().and_then(|r| r.intervalle_moyenne).map_or(Value::Null, entre)),
        ("erreur_mesure", court(erreur, &unite)),
        ("changement_detectable", court(calculs::z(niv) * std::f64::consts::SQRT_2 * erreur, &unite)),
        ("f", nombre(f.map(|f| f.0))),
        ("ddl", f.map_or(Value::Null, |f| liste(vec![ddl(f.1 .0), ddl(f.1 .1)]))),
        ("p_valeur", f.map_or(Value::Null, |f| probabilite(f.2))),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}

// ─── Questionnaire ───────────────────────────────────────────────────────

/// Les questions d'un questionnaire varient-elles ensemble ?
pub(super) fn alpha_cronbach(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "alpha_cronbach";
    let usage = "alpha_cronbach([[4, 5, 3], [2, 3, 2], [5, 5, 4]])";
    au_plus(a, 2, usage)?;
    let niv = niveau(a.get(1), quoi)?;
    let (noms, series) = mesures(a.first(), quoi, usage, &QUESTIONS)?;
    let v: Vec<Vec<f64>> = series.iter().map(|s| nombres(s)).collect();
    let (n, k) = (v[0].len(), v.len());
    let bruit = bruit(&v) * k as f64;
    let (mut indefinis, mut remarques) = (Vec::new(), Vec::new());
    let alpha = juges::cronbach(&v, bruit);
    let intervalle = match alpha {
        None => {
            indefinis.push(phrase("alpha indéfini : toutes les personnes ont le même total (division par zéro)".into()));
            Value::Null
        }
        Some(a) if a > 1.0 - 1e-12 => {
            indefinis.push(phrase("intervalle d'alpha indéfini : les questions varient exactement ensemble (alpha = 1)".into()));
            Value::Null
        }
        Some(a) => entre(juges::intervalle_feldt(a, n as f64, k as f64, niv)),
    };
    let (mut sans, mut correlations) = (Vec::new(), Vec::new());
    for (j, nom) in noms.iter().enumerate() {
        let reste: Vec<Vec<f64>> = v.iter().enumerate().filter(|(i, _)| *i != j).map(|(_, q)| q.clone()).collect();
        if k > 2 {
            sans.push(juges::cronbach(&reste, bruit).map_or(Value::Null, rapport));
        }
        let r = super::liens::pearson(&v[j], &juges::totaux(&reste)).map(|l| l.r);
        match r {
            None => indefinis.push(phrase(format!("{nom} : corrélation avec le reste indéfinie, l'une des deux séries ne varie pas"))),
            Some(r) if r < 0.0 => remarques.push(phrase(format!("{nom} : varie en sens inverse du total des autres (corrélation {}) — vérifier que toutes les questions sont notées dans le même sens", fmt_nombre(arrondi_sig(r, 3))))),
            _ => {}
        }
        correlations.push(r.map_or(Value::Null, rapport));
    }
    Ok(dict(vec![
        ("personnes", Value::Int(n as i64)),
        ("questions", Value::Int(k as i64)),
        ("alpha", alpha.map_or(Value::Null, rapport)),
        ("intervalle", intervalle),
        ("alpha_sans", if k > 2 { liste(sans) } else { Value::Null }),
        ("correlations_reste", liste(correlations)),
        ("niveau", niveau_v(niv)),
        ("indefinis", liste(indefinis)),
        ("remarques", liste(remarques)),
    ]))
}
