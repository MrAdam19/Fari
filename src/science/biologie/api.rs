//! Fonctions Fari de la biologie : séquences (ADN, ARN, protéines),
//! alignements, génétique, populations, épidémies, enzymes.

use std::sync::Arc;

use indexmap::IndexMap;

use super::alignement::{self, Score};
use super::genetique;
use super::sequence::{self, Genre, Sequence};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::musique::api::{opt, options, verifier_options, Noms};
use crate::science::grandeur::{self, Grandeur};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_toujours, g_v, normaliser, Api, Quand, Valeur};
use crate::value::{FariDict, FariList, Value, Verrou as _};

use Quand::{Si, Toujours};

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Séquences
    (&["adn", "ADN"], adn, Toujours),
    (&["arn", "ARN"], arn, Toujours),
    (&["proteine", "protéine"], proteine, Toujours),
    (&["sequence", "séquence"], sequence_f, Toujours),
    (&["longueur"], longueur, Si(premier_sequence)),
    (&["complement", "complément"], complement, Toujours),
    (&["complement_inverse", "complément_inverse", "inverse_complement"], complement_inverse, Toujours),
    (&["transcrire", "transcription"], transcrire, Si(premier_nucleique)),
    (&["retrotranscrire", "rétrotranscrire", "transcription_inverse"], retrotranscrire, Toujours),
    (&["traduire", "traduction"], traduire, Toujours),
    (&["cadres_lecture"], cadres_lecture, Toujours),
    (&["orfs", "cadres_ouverts"], orfs, Toujours),
    (&["codons"], codons, Toujours),
    (&["code_genetique", "code_génétique"], code_genetique, Toujours),
    (&["gc", "taux_gc", "contenu_gc"], gc, Toujours),
    (&["temperature_fusion", "température_fusion", "tm"], temperature_fusion, Toujours),
    (&["chercher_motif", "motif"], chercher_motif, Toujours),
    (&["enzymes_restriction"], enzymes_restriction, Toujours),
    (&["sites_restriction"], sites_restriction, Toujours),
    (&["digerer", "digérer", "digestion"], digerer, Toujours),
    (&["mutations"], mutations, Toujours),
    (&["effet_mutation"], effet_mutation, Toujours),
    (&["aligner", "alignement"], aligner, Toujours),
    (&["lire_fasta"], lire_fasta, Toujours),
    (&["ecrire_fasta", "écrire_fasta"], ecrire_fasta, Toujours),
    // Protéines
    (&["acide_amine", "acide_aminé"], acide_amine, Toujours),
    (&["acides_amines", "acides_aminés"], acides_amines, Toujours),
    (&["point_isoelectrique", "point_isoélectrique", "pi_proteine"], point_isoelectrique, Toujours),
    (&["charge_proteine", "charge_protéine"], charge_proteine, Toujours),
    (&["hydropathie", "gravy"], hydropathie, Toujours),
    (&["profil_hydropathie"], profil_hydropathie, Toujours),
    (&["coefficient_extinction"], coefficient_extinction, Toujours),
    // Génétique
    (&["croisement"], croisement, Toujours),
    (&["echiquier", "échiquier", "punnett"], echiquier, Toujours),
    (&["hardy_weinberg"], hardy_weinberg, Toujours),
    (&["test_khi2", "khi2", "khi_deux"], test_khi2, Toujours),
    // Populations
    (&["croissance_exponentielle"], croissance_exponentielle, Toujours),
    (&["croissance_logistique"], croissance_logistique, Toujours),
    (&["temps_doublement"], temps_doublement, Toujours),
    (&["lotka_volterra", "proies_predateurs", "proies_prédateurs"], lotka_volterra, Toujours),
    (&["modele_sir", "modèle_sir", "epidemie", "épidémie"], modele_sir, Toujours),
    // Enzymes
    (&["michaelis_menten"], michaelis_menten, Toujours),
    (&["ajuster_michaelis_menten"], ajuster_michaelis_menten, Toujours),
];

/// Séquence, ou texte fait de bases : `transcrire` reste sinon la
/// transcription musicale d'un enregistrement.
fn premier_nucleique(a: &[Value]) -> bool {
    premier_sequence(a) || matches!(a.first(), Some(Value::Str(s)) if !s.trim().is_empty() && s.chars().all(|c| "ACGTUNacgtun \n\t".contains(c)))
}

fn premier_sequence(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Science(s)) if matches!(**s, Valeur::Sequence(_)))
}

// ─── Aides ───────────────────────────────────────────────────────────────

fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList::nouvelle(v))
}

fn dict(paires: Vec<(String, Value)>) -> Value {
    Value::Dict(FariDict::nouveau(paires.into_iter().collect()))
}

fn texte(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

fn r<T>(x: Result<T, String>) -> FariResult<T> {
    x.map_err(err)
}

fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

fn gr(v: f64, unite: &str) -> Grandeur {
    Grandeur::new(v, u(unite))
}

fn pourcent(x: f64, chiffres: u8) -> Value {
    let mut g = gr(x, "%");
    g.chiffres = Some(chiffres);
    g_toujours(g)
}

fn arrondi_sig(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let e = x.abs().log10().floor() as i32;
    let k = 10f64.powi(n - 1 - e);
    (x * k).round() / k
}

fn opts(a: &[Value], i: usize, quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    let o = options(a, i);
    verifier_options(&o, quoi, &[admises])?;
    Ok(o)
}

fn opts_fin(a: &[Value], quoi: &str, admises: Noms) -> FariResult<IndexMap<String, Value>> {
    match a.last() {
        Some(Value::Dict(_)) => opts(a, a.len() - 1, quoi, admises),
        _ => Ok(IndexMap::new()),
    }
}

pub fn v_seq(s: Sequence) -> Value {
    Value::Science(Arc::new(Valeur::Sequence(s)))
}

/// Séquence : valeur, ou texte (nature devinée).
fn seq_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Sequence> {
    match a.get(i) {
        Some(Value::Science(s)) => match &**s {
            Valeur::Sequence(x) => Ok(x.clone()),
            _ => Err(err(format!("{quoi} : séquence attendue"))),
        },
        Some(Value::Str(s)) => r(Sequence::deviner(s)).map_err(|e| err(format!("{quoi} : {}", e.message))),
        Some(v) => Err(err(format!("{quoi} : séquence attendue (adn(\"ATG…\"), arn(…), proteine(…)), pas {}", v.type_name()))),
        None => Err(err(format!("{quoi} : séquence manquante"))),
    }
}

fn nucleique(s: &Sequence, quoi: &str) -> FariResult<()> {
    if s.genre == Genre::Proteine {
        return Err(err(format!("{quoi} : ADN ou ARN attendu, pas une protéine")));
    }
    Ok(())
}

fn proteique(s: &Sequence, quoi: &str) -> FariResult<()> {
    if s.genre != Genre::Proteine {
        return Err(err(format!("{quoi} : protéine attendue (traduire(…) donne la protéine d'un gène)")));
    }
    Ok(())
}

fn entier_opt(o: &IndexMap<String, Value>, noms: &[&str], defaut: i64) -> i64 {
    opt(o, noms).and_then(Value::to_number).map_or(defaut, |x| x as i64)
}

pub fn afficher(s: &Sequence) -> String {
    s.afficher()
}

// ─── Séquences ───────────────────────────────────────────────────────────

fn creer(a: &[Value], genre: Genre, quoi: &str) -> FariResult<Value> {
    let o = opts(a, 1, quoi, &[&["nom"]])?;
    let t = match a.first() {
        Some(Value::Str(s)) => s.clone(),
        Some(Value::Science(s)) => match &**s {
            Valeur::Sequence(x) => x.residus.clone(),
            _ => return Err(err(format!("{quoi} : texte de la séquence attendu"))),
        },
        _ => return Err(err(format!("{quoi} : texte de la séquence attendu, par exemple {quoi}(\"ATGC\")"))),
    };
    let mut s = r(Sequence::new(genre, &t))?;
    s.nom = opt(&o, &["nom"]).map(Value::to_display);
    Ok(v_seq(s))
}

fn adn(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    creer(a, Genre::Adn, "adn")
}

fn arn(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    creer(a, Genre::Arn, "arn")
}

fn proteine(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    creer(a, Genre::Proteine, "proteine")
}

fn sequence_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(v_seq(seq_arg(a, 0, "sequence")?))
}

fn longueur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Int(seq_arg(a, 0, "longueur")?.len() as i64))
}

fn complement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    r(sequence::complement(&seq_arg(a, 0, "complement")?)).map(v_seq)
}

fn complement_inverse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    r(sequence::complement_inverse(&seq_arg(a, 0, "complement_inverse")?)).map(v_seq)
}

fn transcrire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 1, "transcrire", &[&["brin"]])?;
    let matrice = opt(&o, &["brin"]).is_some_and(|b| {
        let n = normaliser(&b.to_display());
        n.starts_with("matrice") || n.starts_with("transcrit") || n.starts_with("non_codant")
    });
    r(sequence::transcrire(&seq_arg(a, 0, "transcrire")?, matrice)).map(v_seq)
}

fn retrotranscrire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    r(sequence::retrotranscrire(&seq_arg(a, 0, "retrotranscrire")?)).map(v_seq)
}

const TRADUIRE: Noms = &[&["table", "code"], &["cadre"], &["arret", "arrêt", "jusqu_au_stop"]];

fn decaler(s: &Sequence, cadre: i64) -> FariResult<Sequence> {
    if !(1..=3).contains(&cadre.abs()) {
        return Err(err("cadre de lecture : 1, 2, 3 (brin donné) ou -1, -2, -3 (brin complémentaire)"));
    }
    let base = if cadre < 0 { r(sequence::complement_inverse(s))? } else { s.clone() };
    let k = (cadre.unsigned_abs() - 1) as usize;
    Ok(Sequence { residus: base.residus.chars().skip(k).collect(), ..base })
}

fn traduire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "traduire";
    let o = opts(a, 1, quoi, TRADUIRE)?;
    let s = seq_arg(a, 0, quoi)?;
    nucleique(&s, quoi)?;
    let table = entier_opt(&o, &["table", "code"], 1) as u32;
    let cadre = entier_opt(&o, &["cadre"], 1);
    let arret = opt(&o, &["arret", "arrêt", "jusqu_au_stop"]).is_some_and(Value::is_truthy);
    r(sequence::traduire(&decaler(&s, cadre)?, table, arret)).map(v_seq)
}

fn cadres_lecture(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "cadres_lecture";
    let o = opts(a, 1, quoi, &[&["table", "code"]])?;
    let s = seq_arg(a, 0, quoi)?;
    nucleique(&s, quoi)?;
    let table = entier_opt(&o, &["table", "code"], 1) as u32;
    let mut v = Vec::new();
    for c in [1i64, 2, 3, -1, -2, -3] {
        let p = r(sequence::traduire(&decaler(&s, c)?, table, false))?;
        v.push((format!("{c:+}"), texte(p.residus)));
    }
    Ok(dict(v))
}

const ORFS: Noms = &[&["table", "code"], &["longueur_min", "min"], &["brins", "deux_brins"]];

fn orfs(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "orfs";
    let o = opts(a, 1, quoi, ORFS)?;
    let s = seq_arg(a, 0, quoi)?;
    nucleique(&s, quoi)?;
    let table = entier_opt(&o, &["table", "code"], 1) as u32;
    let min = entier_opt(&o, &["longueur_min", "min"], 30).max(1) as usize;
    let deux = opt(&o, &["brins", "deux_brins"]).is_none_or(|v| v.is_truthy() && !matches!(v, Value::Int(1)));
    let v = r(sequence::orfs(&s, table, min, deux))?;
    Ok(liste(v.into_iter().map(|x| dict(vec![
        ("debut".into(), Value::Int(x.debut as i64)),
        ("fin".into(), Value::Int(x.fin as i64)),
        ("brin".into(), texte(if x.brin > 0 { "+" } else { "-" })),
        ("cadre".into(), Value::Int(x.cadre as i64)),
        ("longueur".into(), Value::Int(x.proteine.len() as i64)),
        ("proteine".into(), v_seq(Sequence { genre: Genre::Proteine, residus: x.proteine, nom: None })),
    ])).collect()))
}

fn codons(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "codons")?;
    nucleique(&s, "codons")?;
    let c: Vec<char> = s.residus.chars().collect();
    Ok(liste(c.chunks(3).filter(|x| x.len() == 3).map(|x| texte(x.iter().collect::<String>())).collect()))
}

fn code_genetique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = opts(a, 0, "code_genetique", &[&["table", "code"], &["arn"]])?;
    let t = r(sequence::table_code(entier_opt(&o, &["table", "code"], 1) as u32))?;
    let arn = opt(&o, &["arn"]).is_some_and(Value::is_truthy);
    let b = ['T', 'C', 'A', 'G'];
    let mut v = Vec::new();
    for (i, aa) in t.chars().enumerate() {
        let c: String = [b[i / 16], b[(i / 4) % 4], b[i % 4]].iter().collect();
        v.push((if arn { c.replace('T', "U") } else { c }, texte(aa.to_string())));
    }
    Ok(dict(v))
}

fn gc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "gc")?;
    nucleique(&s, "gc")?;
    let n = s.residus.chars().filter(|c| "ACGTU".contains(*c)).count();
    if n == 0 {
        return Err(err("gc : séquence vide"));
    }
    let g = s.residus.chars().filter(|c| *c == 'G' || *c == 'C').count();
    Ok(pourcent(100.0 * g as f64 / n as f64, 4))
}

const TM: Noms = &[&["methode", "méthode"], &["sel", "na", "sodium"], &["concentration", "amorce"]];

/// Température de fusion d'une amorce : plus proches voisins (SantaLucia
/// 1998) ou règle de Wallace.
fn temperature_fusion(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "temperature_fusion";
    let o = opts(a, 1, quoi, TM)?;
    let s = seq_arg(a, 0, quoi)?;
    nucleique(&s, quoi)?;
    let methode = opt(&o, &["methode", "méthode"]).map(|v| normaliser(&v.to_display())).unwrap_or_default();
    let molaire = |noms: &[&str], defaut: f64| -> FariResult<f64> {
        match opt(&o, noms) {
            Some(v) => {
                let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : concentration attendue")))?;
                if g.unite.est_vide() { Ok(g.v) } else { r(g.convertir(&u("mol/L"))).map(|g| g.v) }
            }
            None => Ok(defaut),
        }
    };
    let t = if methode.starts_with("wallace") {
        sequence::tm_wallace(&s.residus)
    } else {
        r(sequence::tm_voisins(&s.residus, molaire(&["sel", "na", "sodium"], 0.05)?, molaire(&["concentration", "amorce"], 250e-9)?))?
    };
    Ok(g_v(gr((t * 10.0).round() / 10.0, "°C")))
}

fn chercher_motif(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "chercher_motif")?;
    let m = match a.get(1) {
        Some(Value::Str(m)) => m.clone(),
        Some(Value::Science(x)) => match &**x {
            Valeur::Sequence(q) => q.residus.clone(),
            _ => return Err(err("chercher_motif(séquence, motif)")),
        },
        _ => return Err(err("chercher_motif(séquence, motif)")),
    };
    Ok(liste(sequence::chercher(&s, &m).into_iter().map(|p| Value::Int(p as i64)).collect()))
}

fn enzymes_restriction(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(dict(sequence::ENZYMES.iter().map(|(n, site, c)| {
        let coupe = format!("{}^{}", &site[..*c], &site[*c..]);
        ((*n).to_string(), texte(coupe))
    }).collect()))
}

fn liste_enzymes(v: Option<&Value>) -> FariResult<Vec<&'static (&'static str, &'static str, usize)>> {
    match v {
        None | Some(Value::Dict(_)) => Ok(sequence::ENZYMES.iter().collect()),
        Some(Value::Str(s)) => sequence::enzyme(s).map(|e| vec![e]).ok_or_else(|| err(format!("enzyme « {s} » inconnue (enzymes_restriction() les liste)"))),
        Some(Value::List(l)) => l.0.verrou().iter().map(|x| {
            let n = x.to_display();
            sequence::enzyme(&n).ok_or_else(|| err(format!("enzyme « {n} » inconnue (enzymes_restriction() les liste)")))
        }).collect(),
        Some(v) => Err(err(format!("nom d'enzyme ou liste de noms attendus, pas {}", v.type_name()))),
    }
}

/// Sites de coupure de chaque enzyme (position : la coupure suit ce
/// nucléotide).
fn sites_restriction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "sites_restriction")?;
    nucleique(&s, "sites_restriction")?;
    let enz = liste_enzymes(a.get(1))?;
    let mut v = Vec::new();
    for e in enz {
        let c = sequence::coupures(&s, &[e]);
        if !c.is_empty() || a.get(1).is_some() {
            v.push((e.0.to_string(), liste(c.into_iter().map(|(p, _)| Value::Int(p as i64)).collect())));
        }
    }
    Ok(dict(v))
}

/// Longueurs des fragments d'une digestion (molécule linéaire, ou
/// circulaire avec {"circulaire": vrai}).
fn digerer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "digerer";
    let o = opts_fin(a, quoi, &[&["circulaire"]])?;
    let s = seq_arg(a, 0, quoi)?;
    nucleique(&s, quoi)?;
    let enz = liste_enzymes(a.get(1))?;
    let n = s.len();
    let mut cuts: Vec<usize> = sequence::coupures(&s, &enz).into_iter().map(|(p, _)| p).filter(|p| *p > 0 && *p < n).collect();
    cuts.dedup();
    let circulaire = opt(&o, &["circulaire"]).is_some_and(Value::is_truthy);
    let mut frag = Vec::new();
    if circulaire {
        if cuts.is_empty() {
            frag.push(n);
        } else {
            for w in cuts.windows(2) {
                frag.push(w[1] - w[0]);
            }
            frag.push(n - cuts[cuts.len() - 1] + cuts[0]);
        }
    } else {
        let mut prec = 0;
        for c in &cuts {
            frag.push(c - prec);
            prec = *c;
        }
        frag.push(n - prec);
    }
    frag.sort_by(|a, b| b.cmp(a));
    Ok(liste(frag.into_iter().map(|x| Value::Int(x as i64)).collect()))
}

/// Différences entre deux séquences de même longueur.
fn mutations(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "mutations";
    let x = seq_arg(a, 0, quoi)?;
    let y = seq_arg(a, 1, quoi)?;
    if x.len() != y.len() {
        return Err(err("mutations : séquences de même longueur attendues (pour des insertions ou délétions : aligner(…))"));
    }
    Ok(liste(x.residus.chars().zip(y.residus.chars()).enumerate().filter(|(_, (p, q))| p != q).map(|(i, (p, q))| {
        let mut v = vec![("position".to_string(), Value::Int(i as i64 + 1)), ("avant".into(), texte(p.to_string())), ("apres".into(), texte(q.to_string()))];
        if x.genre != Genre::Proteine {
            v.push(("type".into(), texte(if sequence::est_transition(p, q) { "transition" } else { "transversion" })));
        }
        dict(v)
    }).collect()))
}

/// Effet d'une mutation sur la protéine codée (gène à partir de son
/// codon d'initiation) : silencieuse, faux-sens, non-sens, décalage.
fn effet_mutation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "effet_mutation";
    let o = opts(a, 2, quoi, &[&["table", "code"]])?;
    let x = seq_arg(a, 0, quoi)?;
    let y = seq_arg(a, 1, quoi)?;
    nucleique(&x, quoi)?;
    nucleique(&y, quoi)?;
    let table = entier_opt(&o, &["table", "code"], 1) as u32;
    let px = r(sequence::traduire(&x, table, true))?.residus;
    let py = r(sequence::traduire(&y, table, true))?.residus;
    let decalage = x.len() != y.len() && (x.len() as i64 - y.len() as i64) % 3 != 0;
    let nature = if decalage {
        "décalage du cadre de lecture"
    } else if px == py {
        if x.residus == y.residus { "aucune" } else { "silencieuse" }
    } else if py.len() < px.len() && px.starts_with(&py) {
        "non-sens"
    } else if x.len() != y.len() {
        if y.len() > x.len() { "insertion sans décalage" } else { "délétion sans décalage" }
    } else {
        "faux-sens"
    };
    let mut v = vec![("type".to_string(), texte(nature)), ("proteine_avant".into(), texte(px.clone())), ("proteine_apres".into(), texte(py.clone()))];
    if nature == "faux-sens" {
        let ch: Vec<Value> = px.chars().zip(py.chars()).enumerate().filter(|(_, (p, q))| p != q).map(|(i, (p, q))| {
            let nom = |c: char| sequence::acide_amine(c).map_or(c.to_string(), |a| a.abrev.to_string());
            texte(format!("{}{}{}", nom(p), i + 1, nom(q)))
        }).collect();
        v.push(("changements".into(), liste(ch)));
    }
    Ok(dict(v))
}

const ALIGNER: Noms = &[&["mode"], &["ouverture", "ouverture_trou"], &["extension", "extension_trou"], &["identique", "correspondance"], &["different", "différent", "mesappariement"]];

/// aligner(a, b, {"mode": "global" ou "local", …}).
fn aligner(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "aligner";
    let o = opts(a, 2, quoi, ALIGNER)?;
    let x = seq_arg(a, 0, quoi)?;
    let y = seq_arg(a, 1, quoi)?;
    if (x.genre == Genre::Proteine) != (y.genre == Genre::Proteine) {
        return Err(err("aligner : deux protéines, ou deux acides nucléiques"));
    }
    let local = opt(&o, &["mode"]).is_some_and(|m| normaliser(&m.to_display()) == "local");
    let prot = x.genre == Genre::Proteine;
    let score = if prot {
        Score::Blosum62
    } else {
        Score::Identite { identique: entier_opt(&o, &["identique", "correspondance"], 1) as i32, different: entier_opt(&o, &["different", "différent", "mesappariement"], -1) as i32 }
    };
    let ouv = entier_opt(&o, &["ouverture", "ouverture_trou"], if prot { 11 } else { 2 }).unsigned_abs() as i32;
    let ext = entier_opt(&o, &["extension", "extension_trou"], 1).unsigned_abs() as i32;
    let al = alignement::aligner(&x.residus, &y.residus, &score, ouv, ext, local);
    Ok(dict(vec![
        ("score".into(), Value::Int(al.score as i64)),
        ("identite".into(), pourcent(al.identite(), 4)),
        ("trous".into(), Value::Int(al.trous() as i64)),
        ("alignement".into(), texte(al.texte(&score))),
        ("a".into(), texte(al.a.clone())),
        ("b".into(), texte(al.b.clone())),
        ("debut_a".into(), Value::Int(al.debut_a as i64)),
        ("debut_b".into(), Value::Int(al.debut_b as i64)),
    ]))
}

/// lire_fasta(texte ou chemin de fichier) : liste de séquences.
fn lire_fasta(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = match a.first() {
        Some(Value::Str(s)) if s.trim_start().starts_with('>') || s.contains('\n') => s.clone(),
        Some(Value::Str(chemin)) => std::fs::read_to_string(crate::paquet::chemin(chemin).as_ref()).map_err(|e| err(format!("lire_fasta : « {chemin} » : {e}")))?,
        _ => return Err(err("lire_fasta(texte FASTA ou chemin du fichier)")),
    };
    Ok(liste(r(sequence::lire_fasta(&t))?.into_iter().map(v_seq).collect()))
}

/// ecrire_fasta(séquences, chemin?) : texte FASTA (écrit dans le fichier
/// si un chemin est donné).
fn ecrire_fasta(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let seqs: Vec<Sequence> = match a.first() {
        Some(Value::List(l)) => {
            let l = l.0.verrou().clone();
            (0..l.len()).map(|i| seq_arg(&l, i, "ecrire_fasta")).collect::<FariResult<_>>()?
        }
        Some(_) => vec![seq_arg(a, 0, "ecrire_fasta")?],
        None => return Err(err("ecrire_fasta(séquences, chemin)")),
    };
    let t = sequence::ecrire_fasta(&seqs);
    if let Some(Value::Str(chemin)) = a.get(1) {
        std::fs::write(chemin, &t).map_err(|e| err(format!("ecrire_fasta : « {chemin} » : {e}")))?;
    }
    Ok(texte(t))
}

// ─── Protéines ───────────────────────────────────────────────────────────

fn fiche_aa(x: &sequence::AcideAmine) -> Value {
    let f = crate::science::chimie::formule::lire(x.residu).ok().map(|mut f| {
        // L'acide aminé libre : résidu + H2O.
        *f.atomes.entry((1, 0)).or_insert(0) += 2;
        *f.atomes.entry((8, 0)).or_insert(0) += 1;
        f.ecriture = f.brute();
        f
    });
    let mut v = vec![
        ("code".to_string(), texte(x.code.to_string())),
        ("abreviation".into(), texte(x.abrev)),
        ("nom".into(), texte(x.nom)),
        ("classe".into(), texte(x.classe)),
        ("essentiel".into(), Value::Bool(x.essentiel)),
        ("hydropathie".into(), Value::Float(x.hydropathie)),
        ("pka_chaine".into(), x.pka.map_or(Value::Null, Value::Float)),
    ];
    if let Some(f) = f {
        let m = crate::science::chimie::api::masse_molaire_de(&f, false).ok();
        v.push(("formule".into(), texte(f.ecriture.clone())));
        if let Some(m) = m {
            v.push(("masse_molaire".into(), g_toujours(m)));
        }
    }
    dict(v)
}

fn acide_amine(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let t = a.first().map(Value::to_display).unwrap_or_default();
    sequence::trouver_acide_amine(&t).map(fiche_aa).ok_or_else(|| err(format!("acide_amine : « {t} » inconnu (code à une lettre, à trois lettres ou nom)")))
}

fn acides_amines(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(sequence::ACIDES_AMINES.iter().take(20).map(fiche_aa).collect()))
}

fn point_isoelectrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "point_isoelectrique")?;
    proteique(&s, "point_isoelectrique")?;
    Ok(Value::Float((sequence::point_isoelectrique(&s.residus) * 100.0).round() / 100.0))
}

fn charge_proteine(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "charge_proteine")?;
    proteique(&s, "charge_proteine")?;
    let ph = a.get(1).and_then(Value::to_number).unwrap_or(7.0);
    Ok(Value::Float((sequence::charge(&s.residus, ph) * 100.0).round() / 100.0))
}

fn hydropathie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "hydropathie")?;
    proteique(&s, "hydropathie")?;
    Ok(Value::Float((sequence::gravy(&s.residus) * 1000.0).round() / 1000.0))
}

fn profil_hydropathie(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "profil_hydropathie")?;
    proteique(&s, "profil_hydropathie")?;
    let f = a.get(1).and_then(Value::to_number).unwrap_or(9.0).max(1.0) as usize;
    Ok(liste(sequence::profil_hydropathie(&s.residus, f).into_iter().map(|x| Value::Float((x * 1000.0).round() / 1000.0)).collect()))
}

fn coefficient_extinction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let s = seq_arg(a, 0, "coefficient_extinction")?;
    proteique(&s, "coefficient_extinction")?;
    let (reduit, cystines) = sequence::extinction(&s.residus);
    Ok(dict(vec![
        ("cysteines_reduites".into(), g_toujours(gr(reduit, "L/(mol·cm)"))),
        ("cystines".into(), g_toujours(gr(cystines, "L/(mol·cm)"))),
    ]))
}

// ─── Génétique ───────────────────────────────────────────────────────────

fn genotype_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<genetique::Genotype> {
    match a.get(i) {
        Some(Value::Str(s)) => r(genetique::lire(s)).map_err(|e| err(format!("{quoi} : {}", e.message))),
        _ => Err(err(format!("{quoi} : génotype attendu en texte (\"Aa\", \"AaBb\", \"X^A X^a\")"))),
    }
}

fn codominants(o: &IndexMap<String, Value>) -> Vec<String> {
    match opt(o, &["codominance", "codominants"]) {
        Some(Value::List(l)) => l.elements().iter().map(|v| v.to_display().to_lowercase()).collect(),
        Some(Value::Str(s)) => s.chars().filter(|c| c.is_alphabetic()).map(|c| c.to_lowercase().collect()).collect(),
        Some(Value::Bool(true)) => "abcdefghijklmnopqrstuvwxyz".chars().map(|c| c.to_string()).collect(),
        _ => Vec::new(),
    }
}

/// croisement("AaBb", "AaBb") : génotypes et phénotypes des descendants.
fn croisement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "croisement";
    let o = opts(a, 2, quoi, &[&["codominance", "codominants"]])?;
    let g1 = genotype_arg(a, 0, quoi)?;
    let g2 = genotype_arg(a, 1, quoi)?;
    let res = r(genetique::croiser(&g1, &g2, &codominants(&o)))?;
    let props = |v: &[(String, f64)]| dict(v.iter().map(|(k, x)| (k.clone(), pourcent(100.0 * x, 4))).collect());
    let p: Vec<f64> = res.phenotypes.iter().map(|x| x.1).collect();
    Ok(dict(vec![
        ("genotypes".into(), props(&res.genotypes)),
        ("phenotypes".into(), props(&res.phenotypes)),
        ("rapport".into(), texte(genetique::rapport(&p))),
        ("gametes_1".into(), liste(res.gametes_1.into_iter().map(texte).collect())),
        ("gametes_2".into(), liste(res.gametes_2.into_iter().map(texte).collect())),
    ]))
}

fn echiquier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let g1 = genotype_arg(a, 0, "echiquier")?;
    let g2 = genotype_arg(a, 1, "echiquier")?;
    Ok(texte(genetique::echiquier(&g1, &g2)))
}

fn khi2(obs: &[f64], att: &[f64], ddl: f64) -> (f64, f64) {
    let k: f64 = obs.iter().zip(att).map(|(o, e)| (o - e).powi(2) / e).sum();
    (k, 1.0 - crate::maths::proba::khi2_repartition(k, ddl))
}

/// hardy_weinberg(p) : fréquences attendues ; hardy_weinberg({"AA": …,
/// "Aa": …, "aa": …}) : fréquences alléliques et test du khi-deux.
fn hardy_weinberg(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "hardy_weinberg";
    match a.first() {
        Some(Value::Dict(d)) => {
            let d = d.0.verrou().clone();
            if d.len() != 3 {
                return Err(err(format!("{quoi} : trois effectifs attendus, homozygote dominant, hétérozygote, homozygote récessif")));
            }
            let n: Vec<(String, f64)> = d.iter().map(|(k, v)| Ok((k.clone(), v.to_number().ok_or_else(|| err(format!("{quoi} : effectif attendu pour {k}")))?))).collect::<FariResult<_>>()?;
            // Homozygotes : deux lettres identiques (AA, aa, MM, NN) ; le
            // premier homozygote donne l'allèle de fréquence p.
            let lettres = |k: &str| -> Vec<char> { k.chars().filter(|c| c.is_alphanumeric()).collect() };
            for (k, _) in &n {
                if lettres(k).len() != 2 {
                    return Err(err(format!("{quoi} : « {k} » n'est pas un génotype à deux allèles")));
                }
            }
            let homo: Vec<&String> = n.iter().map(|(k, _)| k).filter(|k| { let l = lettres(k); l[0] == l[1] }).collect();
            if homo.len() != 2 {
                return Err(err(format!("{quoi} : deux homozygotes (AA, aa) et un hétérozygote (Aa) attendus")));
            }
            let classe = |k: &String| if k == homo[0] { 0 } else if k == homo[1] { 2 } else { 1 };
            let mut c = [0.0; 3];
            let mut noms = [String::new(), String::new(), String::new()];
            for (k, x) in &n {
                c[classe(k)] += x;
                noms[classe(k)] = k.clone();
            }
            let total: f64 = c.iter().sum();
            if total <= 0.0 {
                return Err(err(format!("{quoi} : effectifs positifs attendus")));
            }
            let p = (2.0 * c[0] + c[1]) / (2.0 * total);
            let q = 1.0 - p;
            let att = [p * p * total, 2.0 * p * q * total, q * q * total];
            let (k, pv) = khi2(&c, &att, 1.0);
            Ok(dict(vec![
                ("p".into(), Value::Float(arrondi_sig(p, 6))),
                ("q".into(), Value::Float(arrondi_sig(q, 6))),
                ("attendus".into(), dict((0..3).map(|i| (noms[i].clone(), Value::Float(arrondi_sig(att[i], 6)))).collect())),
                ("khi2".into(), Value::Float(arrondi_sig(k, 6))),
                ("p_valeur".into(), Value::Float(arrondi_sig(pv, 4))),
                ("equilibre".into(), Value::Bool(pv > 0.05)),
            ]))
        }
        Some(v) => {
            let g = en_grandeur(v).ok_or_else(|| err(format!("{quoi} : fréquence p attendue")))?;
            let p = r(grandeur::sans_unite(&g))?.v;
            if !(0.0..=1.0).contains(&p) {
                return Err(err(format!("{quoi} : fréquence entre 0 et 1 attendue")));
            }
            let q = 1.0 - p;
            Ok(dict(vec![
                ("p".into(), Value::Float(p)),
                ("q".into(), Value::Float(arrondi_sig(q, 12))),
                ("homozygotes_dominants".into(), pourcent(100.0 * p * p, 4)),
                ("heterozygotes".into(), pourcent(100.0 * 2.0 * p * q, 4)),
                ("homozygotes_recessifs".into(), pourcent(100.0 * q * q, 4)),
            ]))
        }
        None => Err(err(format!("{quoi}(p) ou {quoi}({{\"AA\": n1, \"Aa\": n2, \"aa\": n3}})"))),
    }
}

fn nombres(v: &Value, quoi: &str) -> FariResult<Vec<f64>> {
    match v {
        Value::List(l) => l.0.verrou().iter().map(|x| en_grandeur(x).map(|g| g.v).ok_or_else(|| err(format!("{quoi} : nombres attendus")))).collect(),
        Value::Dict(d) => d.0.verrou().values().map(|x| x.to_number().ok_or_else(|| err(format!("{quoi} : nombres attendus")))).collect(),
        _ => Err(err(format!("{quoi} : liste de nombres attendue"))),
    }
}

/// `test_khi2(observés, attendus ou proportions)` : conformité.
/// `test_khi2(tableau)` : indépendance des lignes et des colonnes.
fn test_khi2(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "test_khi2";
    let tableau = match a.first() {
        Some(Value::Matrice(_)) => true,
        Some(Value::List(l)) => matches!(l.0.verrou().first(), Some(Value::List(_))),
        _ => false,
    };
    if tableau {
        return crate::science::medecine::groupes::khi2_independance(a);
    }
    let obs = nombres(a.first().ok_or_else(|| err("test_khi2(observés, attendus)"))?, quoi)?;
    let mut att = nombres(a.get(1).ok_or_else(|| err("test_khi2(observés, attendus)"))?, quoi)?;
    if obs.len() != att.len() || obs.len() < 2 {
        return Err(err(format!("{quoi} : autant d'attendus que d'observés (au moins deux classes)")));
    }
    let total: f64 = obs.iter().sum();
    let somme_att: f64 = att.iter().sum();
    if (somme_att - total).abs() > 1e-9 * total.max(1.0) {
        // Proportions ou rapport (9:3:3:1) : ramenés à l'effectif total.
        att.iter_mut().for_each(|x| *x *= total / somme_att);
    }
    if att.iter().any(|x| *x <= 0.0) {
        return Err(err(format!("{quoi} : effectifs attendus positifs")));
    }
    let ddl = (obs.len() - 1) as f64;
    let (k, pv) = khi2(&obs, &att, ddl);
    Ok(dict(vec![
        ("khi2".into(), Value::Float(arrondi_sig(k, 6))),
        ("ddl".into(), Value::Int(ddl as i64)),
        ("p_valeur".into(), Value::Float(arrondi_sig(pv, 4))),
        ("conforme".into(), Value::Bool(pv > 0.05)),
        ("attendus".into(), liste(att.iter().map(|x| Value::Float(arrondi_sig(*x, 6))).collect())),
    ]))
}

// ─── Populations ─────────────────────────────────────────────────────────

fn g_arg(a: &[Value], i: usize, quoi: &str) -> FariResult<Grandeur> {
    match a.get(i) {
        Some(v) => en_grandeur(v).ok_or_else(|| err(format!("{quoi} : nombre ou grandeur attendu, pas {}", v.type_name()))),
        None => Err(err(format!("{quoi} : argument manquant"))),
    }
}

/// r·t sans dimension (taux en 1/durée, durée).
fn rt(rr: &Grandeur, t: &Grandeur, quoi: &str) -> FariResult<Grandeur> {
    let x = r(grandeur::multiplier(rr, t))?;
    r(grandeur::sans_unite(&x)).map_err(|_| err(format!("{quoi} : un taux (par exemple 0.1 /j) et une durée (en jours) attendus")))
}

fn croissance_exponentielle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "croissance_exponentielle";
    let n0 = g_arg(a, 0, quoi)?;
    let x = rt(&g_arg(a, 1, quoi)?, &g_arg(a, 2, quoi)?, quoi)?;
    let f = r(grandeur::fonction(&x, f64::exp, f64::exp))?;
    Ok(g_v(r(grandeur::multiplier(&n0, &f))?))
}

/// N(t) = K / (1 + (K/N0 − 1)·e^(−rt)).
fn croissance_logistique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "croissance_logistique";
    let n0 = g_arg(a, 0, quoi)?;
    let rr = g_arg(a, 1, quoi)?;
    let k = g_arg(a, 2, quoi)?;
    let t = g_arg(a, 3, quoi)?;
    let x = rt(&rr, &t, quoi)?.v;
    let k_n0 = r(grandeur::sans_unite(&r(grandeur::diviser(&k, &n0))?))?.v;
    let n = r(grandeur::multiplier(&k, &Grandeur::nombre(1.0 / (1.0 + (k_n0 - 1.0) * (-x).exp()))))?;
    Ok(g_v(Grandeur { v: arrondi_sig(n.v, 12), ..n }))
}

fn temps_doublement(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let rr = g_arg(a, 0, "temps_doublement")?;
    let t = r(grandeur::diviser(&Grandeur::nombre(std::f64::consts::LN_2), &rr))?;
    Ok(g_v(Grandeur { v: arrondi_sig(t.v, 12), ..t }))
}

/// Intègre y' = f(y) par Runge-Kutta d'ordre 4, `n` pas sur `duree`.
fn rk4(y0: Vec<f64>, duree: f64, n: usize, f: impl Fn(&[f64]) -> Vec<f64>) -> Vec<(f64, Vec<f64>)> {
    let h = duree / n as f64;
    let mut y = y0;
    let mut v = vec![(0.0, y.clone())];
    for k in 1..=n {
        let k1 = f(&y);
        let y2: Vec<f64> = y.iter().zip(&k1).map(|(a, b)| a + h / 2.0 * b).collect();
        let k2 = f(&y2);
        let y3: Vec<f64> = y.iter().zip(&k2).map(|(a, b)| a + h / 2.0 * b).collect();
        let k3 = f(&y3);
        let y4: Vec<f64> = y.iter().zip(&k3).map(|(a, b)| a + h * b).collect();
        let k4 = f(&y4);
        y = (0..y.len()).map(|i| y[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])).collect();
        v.push((k as f64 * h, y.clone()));
    }
    v
}

fn nombre_opt(o: &IndexMap<String, Value>, noms: &[&str], quoi: &str) -> FariResult<f64> {
    opt(o, noms).and_then(en_grandeur).map(|g| g.v).ok_or_else(|| err(format!("{quoi} : paramètre « {} » manquant", noms[0])))
}

fn serie(v: &[(f64, Vec<f64>)], k: usize) -> Value {
    liste(v.iter().map(|p| Value::Float(arrondi_sig(p.1[k], 10))).collect())
}

const LV: Noms = &[&["alpha", "a"], &["beta", "b"], &["gamma", "c"], &["delta", "d"], &["duree", "durée"], &["pas", "points"]];

/// Modèle proies-prédateurs : x' = αx − βxy, y' = δxy − γy.
fn lotka_volterra(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "lotka_volterra";
    let o = opts(a, 2, quoi, LV)?;
    let x0 = a.first().and_then(Value::to_number).ok_or_else(|| err("lotka_volterra(proies, prédateurs, {…})"))?;
    let y0 = a.get(1).and_then(Value::to_number).ok_or_else(|| err("lotka_volterra(proies, prédateurs, {…})"))?;
    let (al, be, ga, de) = (nombre_opt(&o, &["alpha", "a"], quoi)?, nombre_opt(&o, &["beta", "b"], quoi)?, nombre_opt(&o, &["gamma", "c"], quoi)?, nombre_opt(&o, &["delta", "d"], quoi)?);
    let duree = nombre_opt(&o, &["duree", "durée"], quoi)?;
    let n = opt(&o, &["pas", "points"]).and_then(Value::to_number).unwrap_or(1000.0).clamp(10.0, 1e6) as usize;
    let v = rk4(vec![x0, y0], duree, n, |y| vec![al * y[0] - be * y[0] * y[1], de * y[0] * y[1] - ga * y[1]]);
    Ok(dict(vec![
        ("t".into(), liste(v.iter().map(|p| Value::Float(arrondi_sig(p.0, 10))).collect())),
        ("proies".into(), serie(&v, 0)),
        ("predateurs".into(), serie(&v, 1)),
    ]))
}

const SIR: Noms = &[&["beta", "transmission"], &["gamma", "guerison", "guérison"], &["duree", "durée"], &["pas", "points"], &["gueris", "guéris", "r0_initial"]];

/// Épidémie SIR : S' = −βSI/N, I' = βSI/N − γI, R' = γI.
fn modele_sir(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "modele_sir";
    let o = opts(a, 2, quoi, SIR)?;
    let s0 = a.first().and_then(Value::to_number).ok_or_else(|| err("modele_sir(sains, infectés, {\"beta\": …, \"gamma\": …, \"duree\": …})"))?;
    let i0 = a.get(1).and_then(Value::to_number).ok_or_else(|| err("modele_sir(sains, infectés, {…})"))?;
    let r0 = opt(&o, &["gueris", "guéris", "r0_initial"]).and_then(Value::to_number).unwrap_or(0.0);
    let (beta, gamma) = (nombre_opt(&o, &["beta", "transmission"], quoi)?, nombre_opt(&o, &["gamma", "guerison", "guérison"], quoi)?);
    let duree = nombre_opt(&o, &["duree", "durée"], quoi)?;
    let n = opt(&o, &["pas", "points"]).and_then(Value::to_number).unwrap_or(1000.0).clamp(10.0, 1e6) as usize;
    let total = s0 + i0 + r0;
    let v = rk4(vec![s0, i0, r0], duree, n, |y| {
        let inf = beta * y[0] * y[1] / total;
        vec![-inf, inf - gamma * y[1], gamma * y[1]]
    });
    let (t_pic, i_pic) = v.iter().map(|p| (p.0, p.1[1])).fold((0.0, f64::NEG_INFINITY), |m, x| if x.1 > m.1 { x } else { m });
    Ok(dict(vec![
        ("t".into(), liste(v.iter().map(|p| Value::Float(arrondi_sig(p.0, 10))).collect())),
        ("sains".into(), serie(&v, 0)),
        ("infectes".into(), serie(&v, 1)),
        ("gueris".into(), serie(&v, 2)),
        ("r0".into(), Value::Float(arrondi_sig(beta / gamma, 10))),
        ("pic".into(), dict(vec![("t".into(), Value::Float(arrondi_sig(t_pic, 6))), ("infectes".into(), Value::Float(arrondi_sig(i_pic, 6)))])),
        ("touches".into(), Value::Float(arrondi_sig(v.last().map_or(0.0, |p| p.1[2] + p.1[1]), 6))),
    ]))
}

// ─── Enzymes ─────────────────────────────────────────────────────────────

/// v = Vmax·[S]/(Km + [S]).
fn michaelis_menten(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "michaelis_menten";
    let vmax = g_arg(a, 0, quoi)?;
    let km = g_arg(a, 1, quoi)?;
    let s = g_arg(a, 2, quoi)?;
    let somme = r(grandeur::ajouter(&km, &s, 1.0))?;
    let v = r(grandeur::multiplier(&vmax, &r(grandeur::sans_unite(&r(grandeur::diviser(&s, &somme))?))?))?;
    Ok(g_v(Grandeur { v: arrondi_sig(v.v, 12), ..v }))
}

/// Ajuste Vmax et Km aux mesures (moindres carrés non linéaires, départ
/// par la droite de Lineweaver-Burk).
fn ajuster_michaelis_menten(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let quoi = "ajuster_michaelis_menten";
    let lire = |i: usize| -> FariResult<(Vec<f64>, Option<Unite>)> {
        let Some(Value::List(l)) = a.get(i) else { return Err(err(format!("{quoi}(concentrations, vitesses)"))) };
        let l = l.0.verrou().clone();
        let mut unite = None;
        let mut v = Vec::new();
        for x in &l {
            let g = en_grandeur(x).ok_or_else(|| err(format!("{quoi} : nombres ou grandeurs attendus")))?;
            let g = match &unite {
                None => {
                    unite = Some(g.unite.clone());
                    g
                }
                Some(u_) => r(g.convertir(u_))?,
            };
            v.push(g.v);
        }
        Ok((v, unite))
    };
    let (s, us) = lire(0)?;
    let (v, uv) = lire(1)?;
    if s.len() != v.len() || s.len() < 3 {
        return Err(err(format!("{quoi} : au moins trois mesures, autant de concentrations que de vitesses")));
    }
    if s.iter().chain(&v).any(|x| *x <= 0.0) {
        return Err(err(format!("{quoi} : concentrations et vitesses positives attendues")));
    }
    // Départ : 1/v = (Km/Vmax)·(1/S) + 1/Vmax.
    let xs: Vec<f64> = s.iter().map(|x| 1.0 / x).collect();
    let ys: Vec<f64> = v.iter().map(|x| 1.0 / x).collect();
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let pente = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>() / xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();
    let ord = my - pente * mx;
    let mut vmax = if ord > 0.0 { 1.0 / ord } else { v.iter().cloned().fold(0.0, f64::max) * 1.5 };
    let mut km = if ord > 0.0 { pente / ord } else { s[s.len() / 2] };
    // Gauss-Newton
    for _ in 0..100 {
        let (mut a11, mut a12, mut a22, mut b1, mut b2) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (si, vi) in s.iter().zip(&v) {
            let d = km + si;
            let f = vmax * si / d;
            let (jv, jk) = (si / d, -vmax * si / (d * d));
            let e = vi - f;
            a11 += jv * jv;
            a12 += jv * jk;
            a22 += jk * jk;
            b1 += jv * e;
            b2 += jk * e;
        }
        let det = a11 * a22 - a12 * a12;
        if det.abs() < 1e-300 {
            break;
        }
        let (dv, dk) = ((a22 * b1 - a12 * b2) / det, (a11 * b2 - a12 * b1) / det);
        vmax += dv;
        km = (km + dk).max(1e-300);
        if dv.abs() < 1e-12 * vmax.abs() && dk.abs() < 1e-12 * km.abs() {
            break;
        }
    }
    let moy = v.iter().sum::<f64>() / n;
    let ss_tot: f64 = v.iter().map(|x| (x - moy).powi(2)).sum();
    let ss_res: f64 = s.iter().zip(&v).map(|(si, vi)| (vi - vmax * si / (km + si)).powi(2)).sum();
    let avec = |x: f64, u_: &Option<Unite>| match u_ {
        Some(u_) if !u_.est_vide() => g_toujours(Grandeur::new(arrondi_sig(x, 8), u_.clone())),
        _ => Value::Float(arrondi_sig(x, 8)),
    };
    Ok(dict(vec![
        ("vmax".into(), avec(vmax, &uv)),
        ("km".into(), avec(km, &us)),
        ("r2".into(), Value::Float(arrondi_sig(1.0 - ss_res / ss_tot, 6))),
    ]))
}

// ─── Attributs ───────────────────────────────────────────────────────────

pub const ATTRIBUTS: &[&str] = &["sorte", "texte", "longueur", "nom", "gc", "masse_molaire", "formule", "complement", "complement_inverse"];

pub fn attribut(s: &Sequence, nom: &str) -> FariResult<Value> {
    Ok(match normaliser(nom).as_str() {
        "sorte" | "genre" | "nature" => texte(s.genre.nom()),
        "texte" | "residus" | "sequence" => texte(s.residus.clone()),
        "longueur" => Value::Int(s.len() as i64),
        "nom" => s.nom.clone().map_or(Value::Null, texte),
        "gc" if s.genre != Genre::Proteine => {
            let n = s.residus.chars().filter(|c| "ACGTU".contains(*c)).count().max(1);
            pourcent(100.0 * s.residus.chars().filter(|c| *c == 'G' || *c == 'C').count() as f64 / n as f64, 4)
        }
        "formule" => texte(r(sequence::formule(s))?),
        "masse_molaire" => {
            let f = r(crate::science::chimie::formule::lire(&r(sequence::formule(s))?))?;
            g_toujours(crate::science::chimie::api::masse_molaire_de(&f, false)?)
        }
        "complement" => r(sequence::complement(s)).map(v_seq)?,
        "complement_inverse" => r(sequence::complement_inverse(s)).map(v_seq)?,
        autre => {
            let mut e = err(format!("Attribut '{autre}' introuvable sur une séquence."));
            if let Some(p) = crate::error::suggest(autre, ATTRIBUTS.iter().copied()) {
                e = e.with_hint(p);
            }
            return Err(e);
        }
    })
}

