//! Fonctions de calcul symbolique exposées aux scripts : inconnues,
//! développer, factoriser, dériver, intégrer, limites, Taylor, résoudre…

use std::sync::Arc;

use num_integer::Integer;
use num_rational::BigRational;
use num_traits::Zero;

use super::api::{arg, dict, naturel, options, var_de};
use super::sym::calcul::{self, Ext, Point};
use super::sym::poly::{self, PolyQ};
use super::sym::{self, resoudre, Sym};
use super::{analyse, err, liste, nombre, Api, Fct, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::{Value, Verrou as _};

type Entree = (&'static [&'static str], Api, Quand);

pub(super) static TABLE: &[Entree] = &[
    (&["symbole", "symboles", "inconnue", "inconnues"], symboles, Quand::Toujours),
    (&["developper"], developper, Quand::Toujours),
    (&["factoriser"], factoriser, Quand::Toujours),
    (&["simplifier"], simplifier, Quand::Toujours),
    // `reduire(liste, f, départ)` reste le pliage de listes.
    (&["reduire"], reduire, Quand::Si(premier_sym)),
    (&["reduire_au_meme_denominateur"], reduire, Quand::Toujours),
    (&["deriver", "derivee", "derive"], deriver, Quand::Toujours),
    (&["integrer", "primitive"], integrer, Quand::Toujours),
    (&["integrale"], integrale, Quand::Toujours),
    (&["limite"], limite, Quand::Toujours),
    (&["taylor", "developpement_limite", "dl"], taylor, Quand::Toujours),
    (&["resoudre"], resoudre_fn, Quand::Toujours),
    (&["substituer"], substituer, Quand::Si(premier_sym)),
    (&["evaluer"], evaluer, Quand::Toujours),
    (&["latex"], latex, Quand::Toujours),
    (&["coefficients"], coefficients, Quand::Toujours),
    (&["degre"], degre, Quand::Toujours),
    (&["variables"], variables, Quand::Toujours),
    (&["division_euclidienne"], division_euclidienne, Quand::Toujours),
    (&["racines"], racines, Quand::Toujours),
    (&["elements_simples", "decomposer"], elements_simples, Quand::Toujours),
    (&["equation"], equation, Quand::Toujours),
    (&["membre_gauche"], membre_gauche, Quand::Toujours),
    (&["membre_droit"], membre_droit, Quand::Toujours),
    (&["interpolation", "lagrange"], interpolation, Quand::Toujours),
    (&["tangente_courbe"], tangente_courbe, Quand::Toujours),
];

fn premier_sym(a: &[Value]) -> bool { matches!(a.first(), Some(Value::Sym(_))) }

fn sv(s: Sym) -> Value { sym::vers_valeur(s) }

/// Expression d'un argument (nombre compris).
fn expr(a: &[Value], i: usize, quoi: &str) -> FariResult<Sym> {
    let v = arg(a, i, quoi)?;
    sym::depuis_valeur(v).ok_or_else(|| err(format!("expression attendue ({quoi}), reçu {}.", v.type_name())))
}

/// Inconnue : argument `i` s'il est donné, sinon la seule inconnue de `e`.
fn inconnue(e: &Sym, a: &[Value], i: usize, quoi: &str) -> FariResult<Sym> {
    if let Some(v) = a.get(i) {
        if let Some(x) = var_de(v) { return Ok(x); }
    }
    let vars = e.variables();
    match vars.len() {
        1 => Ok(Sym::Var(vars[0].clone())),
        0 => Ok(sym::var("x")),
        _ => Err(err(format!("{quoi} : préciser l'inconnue (l'expression contient {}).", vars.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")))),
    }
}

/// Expression d'une valeur expression ou fonction Fari (appelée sur des
/// inconnues portant le nom de ses paramètres).
/// Expression, ou fonction Fari mise en expression. `x` : l'inconnue que
/// l'appel désigne (`deriver(f, x)`) ; le paramètre de la fonction devient
/// cette inconnue (`savir f(t)` dérivée en x).
fn expr_ou_fonction(interp: &mut Interpreter, v: &Value, quoi: &str, x: Option<&Value>) -> FariResult<(Sym, Vec<Arc<str>>)> {
    match v {
        Value::Func(_) => {
            let f = Fct::depuis(v, None)?;
            let (s, vars) = f.symbolique(interp, 1).ok_or_else(|| err(format!("{quoi} : cette fonction ne se prête pas au calcul exact (utiliser la version numérique).")))?;
            match (x.and_then(var_de), vars.first()) {
                (Some(Sym::Var(nx)), Some(p)) if *p != nx => {
                    let s = s.substituer(&Sym::Var(p.clone()), &Sym::Var(nx.clone()));
                    Ok((s, vec![nx]))
                }
                _ => Ok((s, vars)),
            }
        }
        _ => {
            let s = sym::depuis_valeur(v).ok_or_else(|| err(format!("{quoi} : expression ou fonction attendue, reçu {}.", v.type_name())))?;
            let vars = s.variables();
            Ok((s, vars))
        }
    }
}

/// `symboles("x y z")`, `symboles("x", "y")`, `symbole("t")`.
fn symboles(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut noms = Vec::new();
    for v in a {
        match v {
            Value::Str(s) => noms.extend(s.split(|c: char| c.is_whitespace() || c == ',').filter(|n| !n.is_empty()).map(str::to_string)),
            Value::List(l) => noms.extend(l.elements().iter().map(|v| v.to_display())),
            autre => return Err(err(format!("nom d'inconnue (texte) attendu, reçu {}.", autre.type_name()))),
        }
    }
    for n in &noms {
        if !n.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') || !n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '\'') {
            return Err(err(format!("« {n} » n'est pas un nom d'inconnue valable.")));
        }
    }
    let vars: Vec<Value> = noms.iter().map(|n| Value::Sym(Arc::new(sym::var(n)))).collect();
    match vars.len() {
        0 => Err(err("au moins un nom d'inconnue attendu.")),
        1 => Ok(vars.into_iter().next().unwrap_or(Value::Null)),
        _ => Ok(liste(vars)),
    }
}

/// Applique une transformation à une expression, une liste ou une matrice.
fn sur_expr(v: &Value, f: &dyn Fn(&Sym) -> Sym) -> FariResult<Value> {
    match v {
        Value::List(l) => {
            let e = l.0.verrou().clone();
            Ok(liste(e.iter().map(|x| sur_expr(x, f)).collect::<FariResult<_>>()?))
        }
        Value::Matrice(m) => {
            let mut m = m.0.verrou().clone();
            for c in m.d.iter_mut() { *c = sur_expr(c, f)?; }
            Ok(m.en_valeur())
        }
        Value::Sym(s) => Ok(sv(match &**s {
            Sym::Egal(g, d) => Sym::Egal(Box::new(f(g)), Box::new(f(d))),
            autre => f(autre),
        })),
        autre if nombre::est_nombre(autre) => Ok(autre.clone()),
        autre => Err(err(format!("expression attendue, reçu {}.", autre.type_name()))),
    }
}

fn developper(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { sur_expr(arg(a, 0, "developper(e)")?, &calcul::developper) }
fn simplifier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { sur_expr(arg(a, 0, "simplifier(e)")?, &calcul::simplifier) }
fn reduire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { sur_expr(arg(a, 0, "reduire(e)")?, &calcul::reduire) }

fn factoriser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "factoriser(e)")?;
    match v {
        Value::Int(_) | Value::Grand(_) => Ok(super::api::factoriser_entier(&nombre::grand(v).unwrap_or_default())),
        Value::Fraction(q) => {
            let n = super::api::factoriser_entier(q.numer());
            let d = super::api::factoriser_entier(q.denom());
            let (n, d) = (sym::depuis_valeur(&n).unwrap_or_else(sym::un), sym::depuis_valeur(&d).unwrap_or_else(sym::un));
            Ok(Value::Sym(Arc::new(Sym::Produit(vec![n, Sym::Puiss(Box::new(d), Box::new(sym::n(-1)))]))))
        }
        _ => sur_expr(v, &calcul::factoriser),
    }
}

fn deriver(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "deriver(f)")?;
    if let Value::List(_) | Value::Matrice(_) = v {
        let e = super::elements(v).unwrap_or_default();
        let mut r = Vec::new();
        for x in e {
            let mut args = a.to_vec();
            args[0] = x;
            r.push(deriver(interp, &args)?);
        }
        return Ok(if let Value::Matrice(m) = v { let mut m = m.0.verrou().clone(); m.d = r; m.en_valeur() } else { liste(r) });
    }
    let (e, vars) = expr_ou_fonction(interp, v, "deriver", a.get(1))?;
    // deriver(e, x, n) ou deriver(e, n)
    let (x, n) = match (a.get(1), a.get(2)) {
        (Some(Value::Int(n)), None) => (inconnue_parmi(&e, &vars, None)?, *n),
        (Some(xv), n) => (var_de(xv).ok_or_else(|| err("deriver(e, x) : x doit être une inconnue."))?, n.and_then(|n| n.to_int()).unwrap_or(1)),
        (None, _) => (inconnue_parmi(&e, &vars, None)?, 1),
    };
    if !(0..=1000).contains(&n) { return Err(err("ordre de dérivation invalide.")); }
    let mut d = match &e { Sym::Egal(g, dr) => sym::moins((**g).clone(), (**dr).clone()), autre => autre.clone() };
    for _ in 0..n { d = calcul::deriver(&d, &x); }
    Ok(sv(calcul::simplifier(&d)))
}

fn inconnue_parmi(e: &Sym, vars: &[Arc<str>], defaut: Option<Sym>) -> FariResult<Sym> {
    if vars.len() == 1 { return Ok(Sym::Var(vars[0].clone())); }
    let vs = e.variables();
    match vs.len() {
        1 => Ok(Sym::Var(vs[0].clone())),
        0 => Ok(defaut.unwrap_or_else(|| sym::var("x"))),
        _ => Err(err(format!("préciser l'inconnue (l'expression contient {}).", vs.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")))),
    }
}

/// Borne d'intégration ou point de limite : nombre, expression ou ±∞.
fn point(v: &Value) -> FariResult<Point> {
    match v {
        Value::Float(f) if f.is_infinite() => Ok(if *f > 0.0 { Point::PlusInf } else { Point::MoinsInf }),
        autre => Ok(Point::Fini(sym::depuis_valeur(autre).ok_or_else(|| err(format!("borne invalide ({}).", autre.type_name())))?)),
    }
}

fn integrer(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (e, vars) = expr_ou_fonction(interp, arg(a, 0, "integrer(f)")?, "integrer", a.get(1))?;
    let x = match a.get(1) { Some(v) if var_de(v).is_some() => var_de(v).unwrap_or_else(|| sym::var("x")), _ => inconnue_parmi(&e, &vars, None)? };
    let decal = if a.get(1).is_some_and(|v| var_de(v).is_some()) { 2 } else { 1 };
    if a.len() >= decal + 2 {
        // Intégrale définie.
        let mut args = vec![Value::Sym(Arc::new(e)), Value::Sym(Arc::new(x))];
        args.extend_from_slice(&a[decal..decal + 2]);
        return integrale(interp, &args);
    }
    let p = sym::integrer::integrer(&e, &x).ok_or_else(|| err(format!("primitive de {} introuvable par les méthodes exactes (integrale_numerique pour une valeur approchée).", sym::affichage::afficher(&e))))?;
    Ok(sv(p))
}

/// `integrale(f, a, b)` ou `integrale(e, x, a, b)` : exacte si possible,
/// approchée sinon.
fn integrale(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = arg(a, 0, "integrale(f, a, b)")?;
    let (bornes, x_donne) = match a.get(1).and_then(var_de) {
        Some(x) if a.len() >= 4 => ((1 + 1, 1 + 2), Some(x)),
        _ => ((1, 2), None),
    };
    let (va, vb) = (arg(a, bornes.0, "borne a")?, arg(a, bornes.1, "borne b")?);
    // Exacte
    let exacte = match f {
        Value::Func(_) => Fct::depuis(f, None)?.symbolique(interp, 1),
        autre => sym::depuis_valeur(autre).map(|s| { let v = s.variables(); (s, v) }),
    };
    if let Some((e, vars)) = &exacte {
        let x = match &x_donne { Some(x) => x.clone(), None => inconnue_parmi(e, vars, None)? };
        let (pa, pb) = (point(va)?, point(vb)?);
        let numeriques = |p: &Point| match p { Point::Fini(s) => s.variables().is_empty(), _ => true };
        if !e.contient_flottant() || !numeriques(&pa) {
            if let Some(r) = sym::integrer::integrale_definie(e, &x, &pa, &pb) {
                match r {
                    Ok(v) => return Ok(sv(v)),
                    Err(m) if m.contains("diverge") || m.contains("pas défini") => return Err(err(m)),
                    Err(_) => {}
                }
            }
        }
        if !(numeriques(&pa) && numeriques(&pb)) {
            return Err(err("intégrale exacte introuvable avec des bornes non numériques."));
        }
        if e.variables().len() > 1 { return Err(err("intégrale numérique : l'intégrande ne doit dépendre que de la variable d'intégration.")); }
        let fct = Fct::Expr(e.clone(), vec![match &x { Sym::Var(n) => n.clone(), _ => Arc::from("x") }]);
        let (a0, b0) = (super::valeur_reelle(va)?, super::valeur_reelle(vb)?);
        return Ok(Value::Float(analyse::integrale(&mut |t| fct.reel(interp, t), a0, b0, 1e-12)?));
    }
    let fct = super::api::fonction_reelle(f)?;
    let (a0, b0) = (super::valeur_reelle(va)?, super::valeur_reelle(vb)?);
    Ok(Value::Float(analyse::integrale(&mut |t| fct.reel(interp, t), a0, b0, 1e-12)?))
}

/// `limite(e, x, a, côté)` ; côté : "+"/"droite", "-"/"gauche".
fn limite(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (e, vars) = expr_ou_fonction(interp, arg(a, 0, "limite(e, x, a)")?, "limite", a.get(1))?;
    let (x, ia) = match a.get(1).and_then(var_de) {
        Some(x) if a.len() >= 3 => (x, 2),
        _ => (inconnue_parmi(&e, &vars, None)?, 1),
    };
    let p = point(arg(a, ia, "point a")?)?;
    let cote = match a.get(ia + 1) {
        Some(Value::Str(s)) => match s.as_str() {
            "+" | "droite" | "d" | "sup" => 1,
            "-" | "gauche" | "g" | "inf" => -1,
            autre => return Err(err(format!("côté « {autre} » inconnu : \"+\" (droite) ou \"-\" (gauche)."))),
        },
        Some(v) => v.to_int().map(|n| n.signum() as i8).unwrap_or(0),
        None => 0,
    };
    let r = calcul::limite(&e, &x, &p, cote);
    match r {
        Ext::Fini(v) => Ok(sv(calcul::simplifier(&v))),
        Ext::PlusInf => Ok(Value::Float(f64::INFINITY)),
        Ext::MoinsInf => Ok(Value::Float(f64::NEG_INFINITY)),
        Ext::Aucune => Err(err(if cote == 0 { "pas de limite (limites à gauche et à droite différentes ou inexistantes)." } else { "pas de limite." })),
    }
}

/// `taylor(e, x, a, n)` ou `taylor(e, n)` (en 0).
fn taylor(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (e, vars) = expr_ou_fonction(interp, arg(a, 0, "taylor(e, x, a, n)")?, "taylor", a.get(1))?;
    let (x, centre, ordre) = match (a.get(1), a.get(2), a.get(3)) {
        (Some(v), c, n) if var_de(v).is_some() => {
            let x = var_de(v).unwrap_or_else(|| sym::var("x"));
            match (c, n) {
                (Some(c), Some(_)) => (x, sym::depuis_valeur(c).ok_or_else(|| err("centre invalide"))?, naturel(a, 3, "ordre", 200)?),
                (Some(_), None) => (x, sym::zero(), naturel(a, 2, "ordre", 200)?),
                _ => (x, sym::zero(), 5),
            }
        }
        (Some(_), Some(_), None) => (inconnue_parmi(&e, &vars, None)?, expr(a, 1, "centre")?, naturel(a, 2, "ordre", 200)?),
        (Some(_), None, None) => (inconnue_parmi(&e, &vars, None)?, sym::zero(), naturel(a, 1, "ordre", 200)?),
        _ => (inconnue_parmi(&e, &vars, None)?, sym::zero(), 5),
    };
    let t = calcul::taylor(&e, &x, &centre, ordre as usize).ok_or_else(|| err("développement impossible (la fonction n'est pas assez dérivable en ce point)."))?;
    Ok(sv(t))
}

/// `resoudre(équation, x)`, `resoudre([équations], [inconnues])`,
/// `resoudre(A, b)` (matrices). Option `{"complexes": vrai}`.
fn resoudre_fn(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let premier = arg(a, 0, "resoudre(équation, x)")?;
    if let Value::Matrice(m) = premier {
        let am = m.0.verrou().clone();
        let b = super::matrice::lire(arg(a, 1, "second membre b")?)
            .or_else(|| super::elements(&a[1]).map(super::matrice::Mat::vecteur))
            .ok_or_else(|| err("resoudre(A, b) : b doit être un vecteur ou une matrice."))?;
        return super::matrice::resoudre(&am, &b);
    }
    let opts = a.iter().rev().find_map(|v| if let Value::Dict(_) = v { Some(()) } else { None }).map(|_| options(a, a.len() - 1)).unwrap_or_default();
    let complexes = opts.get("complexes").is_some_and(Value::is_truthy);
    // Inéquation(s) : un ensemble de réels (intersection pour un système).
    let ineg = |v: &Value| matches!(v, Value::Sym(s) if matches!(**s, Sym::Ineg(..)));
    let inegs: Option<Vec<Value>> = match premier {
        v if ineg(v) => Some(vec![v.clone()]),
        Value::List(_) => super::elements(premier).filter(|l| !l.is_empty() && l.iter().all(ineg)),
        _ => None,
    };
    if let Some(inegs) = inegs {
        let toutes: Vec<Sym> = inegs.iter().filter_map(sym::depuis_valeur).collect();
        let x = match a.get(1).and_then(var_de) {
            Some(x) => x,
            None => {
                let mut vs: Vec<Arc<str>> = toutes.iter().flat_map(|e| e.variables()).collect();
                vs.sort();
                vs.dedup();
                if vs.len() != 1 { return Err(err("resoudre(inéquation, x) : préciser l'inconnue x.")); }
                Sym::Var(vs[0].clone())
            }
        };
        let mut res = super::intervalle::Ensemble::reels();
        for e in &toutes {
            let Sym::Ineg(r, g, d) = e else { continue };
            res = res.intersection(&super::intervalle::resoudre_inequation(*r, g, d, &x).map_err(err)?);
        }
        return Ok(super::intervalle::valeur(res));
    }
    match premier {
        Value::List(_) => {
            let eqs: Vec<Sym> = super::elements(premier).unwrap_or_default().iter()
                .map(|v| sym::depuis_valeur(v).ok_or_else(|| err("équation attendue dans la liste.")))
                .collect::<FariResult<_>>()?;
            let vars: Vec<Sym> = match a.get(1) {
                Some(v @ Value::List(_)) => super::elements(v).unwrap_or_default().iter().map(|v| var_de(v).ok_or_else(|| err("inconnue attendue."))).collect::<FariResult<_>>()?,
                _ => {
                    let mut vs: Vec<Arc<str>> = eqs.iter().flat_map(|e| e.variables()).collect();
                    vs.sort();
                    vs.dedup();
                    vs.into_iter().map(Sym::Var).collect()
                }
            };
            let noms: Vec<String> = vars.iter().map(sym::affichage::afficher).collect();
            let sol = resoudre::resoudre_systeme(&eqs, &vars).map_err(err)?;
            let lignes = match sol {
                resoudre::SolSysteme::Solutions(s) => s,
                resoudre::SolSysteme::Infinite(s) => vec![s],
            };
            Ok(liste(lignes.into_iter().map(|l| {
                dict(noms.iter().zip(l).map(|(n, v)| (n.as_str(), sv(v))).collect())
            }).collect()))
        }
        _ => {
            let (e, vars) = expr_ou_fonction(interp, premier, "resoudre", a.get(1))?;
            let x = match a.get(1).and_then(var_de) { Some(x) => x, None => inconnue_parmi(&e, &vars, None)? };
            let r = resoudre::resoudre(&e, &x, complexes).map_err(err)?;
            Ok(liste(r.into_iter().map(sv).collect()))
        }
    }
}

/// `substituer(e, x, valeur)` ou `substituer(e, {"x": valeur, …})`.
fn substituer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "substituer(e, x, v)")?;
    let Value::Sym(s) = v else { return Ok(v.clone()) };
    if let Some(Value::Dict(_)) = a.get(1) { return super::appeler_expression(s, vec![a[1].clone()]); }
    let x = sym::depuis_valeur(arg(a, 1, "x")?).ok_or_else(|| err("inconnue ou expression à remplacer attendue."))?;
    let par = sym::depuis_valeur(arg(a, 2, "valeur")?).ok_or_else(|| err("valeur de remplacement invalide."))?;
    let r = s.substituer(&x, &par);
    if r.contient_indef() { return Err(err("valeur non définie (division par zéro).")); }
    Ok(sv(r))
}

/// `evaluer(e, {"x": 2})` ou `evaluer(e, x, 2)` : valeur approchée.
fn evaluer(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = if a.len() > 1 { substituer(i, a)? } else { arg(a, 0, "evaluer(e)")?.clone() };
    super::api::approx_valeur(&v)
}

fn latex(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "latex(e)")?;
    Ok(Value::Str(match v {
        Value::Matrice(m) => {
            let m = m.0.verrou();
            let lignes: Vec<String> = m.lignes().iter().map(|l| l.iter().map(|c| sym::depuis_valeur(c).map(|s| sym::affichage::latex(&s)).unwrap_or_else(|| c.to_display())).collect::<Vec<_>>().join(" & ")).collect();
            format!("\\begin{{pmatrix}} {} \\end{{pmatrix}}", lignes.join(" \\\\ "))
        }
        autre => sym::depuis_valeur(autre).map(|s| sym::affichage::latex(&s)).ok_or_else(|| err("expression attendue."))?,
    }))
}

fn coefficients(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = expr(a, 0, "coefficients(p, x)")?;
    let x = inconnue(&e, a, 1, "coefficients")?;
    let c = poly::coefficients(&calcul::developper(&e), &x).ok_or_else(|| err(format!("{} n'est pas un polynôme en {}.", sym::affichage::afficher(&e), sym::affichage::afficher(&x))))?;
    Ok(liste(c.into_iter().map(sv).collect()))
}

fn degre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = expr(a, 0, "degre(p, x)")?;
    let x = inconnue(&e, a, 1, "degre")?;
    if e.est_zero() { return Ok(Value::Float(f64::NEG_INFINITY)); }
    poly::degre(&calcul::developper(&e), &x).map(|d| Value::Int(d as i64)).ok_or_else(|| err("ce n'est pas un polynôme."))
}

fn variables(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = expr(a, 0, "variables(e)")?;
    Ok(liste(e.variables().into_iter().map(|v| Value::Sym(Arc::new(Sym::Var(v)))).collect()))
}

/// Polynômes à coefficients rationnels d'une même inconnue.
fn polys(a: &Sym, b: &Sym, x: &Sym) -> FariResult<(PolyQ, PolyQ)> {
    let pa = PolyQ::depuis_sym(&calcul::developper(a), x).ok_or_else(|| err("polynôme à coefficients rationnels attendu."))?;
    let pb = PolyQ::depuis_sym(&calcul::developper(b), x).ok_or_else(|| err("polynôme à coefficients rationnels attendu."))?;
    Ok((pa, pb))
}

fn division_euclidienne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (u, v) = (arg(a, 0, "a")?, arg(a, 1, "b")?);
    if nombre::est_entier(u) && nombre::est_entier(v) {
        let (p, q) = (nombre::grand(u).unwrap_or_default(), nombre::grand(v).unwrap_or_default());
        if q.is_zero() { return Err(err("division par zéro.")); }
        let (d, r) = p.div_mod_floor(&q);
        return Ok(liste(vec![nombre::entier(d), nombre::entier(r)]));
    }
    let (ea, eb) = (expr(a, 0, "a")?, expr(a, 1, "b")?);
    let x = inconnue(&sym::plus(ea.clone(), eb.clone()), a, 2, "division_euclidienne")?;
    if let Ok((pa, pb)) = polys(&ea, &eb, &x) {
        if pb.est_zero() { return Err(err("division par le polynôme nul.")); }
        let (q, r) = pa.divrem(&pb);
        return Ok(liste(vec![sv(q.vers_sym(&x)), sv(r.vers_sym(&x))]));
    }
    // Coefficients symboliques : division par le terme dominant.
    let ca = poly::coefficients(&calcul::developper(&ea), &x).ok_or_else(|| err("polynôme attendu."))?;
    let cb = poly::coefficients(&calcul::developper(&eb), &x).ok_or_else(|| err("polynôme attendu."))?;
    let mut reste = ca;
    let db = cb.len() - 1;
    let mut quot = vec![sym::zero(); reste.len().saturating_sub(db).max(1)];
    while reste.len() > db && !reste.is_empty() {
        let k = reste.len() - 1 - db;
        let c = calcul::simplifier(&sym::divise(reste[reste.len() - 1].clone(), cb[db].clone()));
        quot[k] = c.clone();
        for (j, bj) in cb.iter().enumerate() {
            reste[k + j] = calcul::simplifier(&sym::moins(reste[k + j].clone(), sym::fois(c.clone(), bj.clone())));
        }
        reste.pop();
        while reste.last().is_some_and(Sym::est_zero) { reste.pop(); }
    }
    let p = |c: &[Sym]| sym::somme(c.iter().enumerate().map(|(i, ci)| sym::fois(ci.clone(), sym::puissance(x.clone(), sym::n(i as i64)))).collect());
    Ok(liste(vec![sv(p(&quot)), sv(p(&reste))]))
}

/// pgcd / ppcm de polynômes (une inconnue, coefficients rationnels).
pub(super) fn pgcd_polynomes(v: &[Value], ppcm: bool) -> FariResult<Value> {
    let es: Vec<Sym> = v.iter().map(|x| sym::depuis_valeur(x).ok_or_else(|| err("polynôme attendu."))).collect::<FariResult<_>>()?;
    let mut vars: Vec<Arc<str>> = es.iter().flat_map(|e| e.variables()).collect();
    vars.sort();
    vars.dedup();
    if vars.len() != 1 { return Err(err("pgcd de polynômes d'une seule inconnue.")); }
    let x = Sym::Var(vars[0].clone());
    let ps: Vec<PolyQ> = es.iter().map(|e| PolyQ::depuis_sym(&calcul::developper(e), &x).ok_or_else(|| err("polynôme à coefficients rationnels attendu."))).collect::<FariResult<_>>()?;
    let mut acc = ps[0].clone();
    for p in &ps[1..] {
        acc = if ppcm {
            let g = PolyQ::pgcd(&acc, p);
            if g.est_zero() { PolyQ::zero() } else { acc.fois(p).divrem(&g).0 }
        } else {
            PolyQ::pgcd(&acc, p)
        };
    }
    Ok(sv(calcul::factoriser(&acc.unitaire().vers_sym(&x))))
}

fn racines(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = expr(a, 0, "racines(p, x)")?;
    let x = inconnue(&e, a, 1, "racines")?;
    let r = resoudre::resoudre(&e, &x, true).map_err(err)?;
    Ok(liste(r.into_iter().map(sv).collect()))
}

fn elements_simples(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = expr(a, 0, "elements_simples(f, x)")?;
    let x = inconnue(&e, a, 1, "elements_simples")?;
    sym::integrer::elements_simples(&e, &x).map(|s| Value::Sym(Arc::new(s))).ok_or_else(|| err("fraction rationnelle à coefficients rationnels attendue."))
}

fn equation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Sym(Arc::new(Sym::Egal(Box::new(expr(a, 0, "membre gauche")?), Box::new(expr(a, 1, "membre droit")?)))))
}

fn membre(a: &[Value], gauche: bool) -> FariResult<Value> {
    let e = expr(a, 0, "équation")?;
    match e {
        Sym::Egal(g, d) | Sym::Ineg(_, g, d) => Ok(sv(if gauche { *g } else { *d })),
        autre => Ok(if gauche { sv(autre) } else { Value::Int(0) }),
    }
}
fn membre_gauche(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { membre(a, true) }
fn membre_droit(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { membre(a, false) }

/// `interpolation(xs, ys)` : polynôme de Lagrange (exact si les données le sont).
fn interpolation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = super::elements(arg(a, 0, "xs")?).ok_or_else(|| err("liste des abscisses attendue."))?;
    let ys = super::elements(arg(a, 1, "ys")?).ok_or_else(|| err("liste des ordonnées attendue."))?;
    if xs.len() != ys.len() || xs.is_empty() { return Err(err("xs et ys de même longueur attendus.")); }
    let x = a.get(2).and_then(var_de).unwrap_or_else(|| sym::var("x"));
    if xs.iter().chain(&ys).all(nombre::est_exact) {
        let qx: Vec<BigRational> = xs.iter().map(|v| nombre::exact(v).unwrap_or_default()).collect();
        let qy: Vec<BigRational> = ys.iter().map(|v| nombre::exact(v).unwrap_or_default()).collect();
        let mut tri = qx.clone();
        tri.sort();
        tri.dedup();
        if tri.len() != qx.len() { return Err(err("abscisses distinctes attendues.")); }
        return Ok(sv(poly::interpoler(&qx, &qy).vers_sym(&x)));
    }
    // Lagrange symbolique / flottant.
    let sx: Vec<Sym> = xs.iter().map(|v| sym::depuis_valeur(v).ok_or_else(|| err("nombre attendu."))).collect::<FariResult<_>>()?;
    let sy: Vec<Sym> = ys.iter().map(|v| sym::depuis_valeur(v).ok_or_else(|| err("nombre attendu."))).collect::<FariResult<_>>()?;
    let mut termes = Vec::new();
    for i in 0..sx.len() {
        let mut t = sy[i].clone();
        for j in 0..sx.len() {
            if i != j { t = sym::fois(t, sym::divise(sym::moins(x.clone(), sx[j].clone()), sym::moins(sx[i].clone(), sx[j].clone()))); }
        }
        termes.push(t);
    }
    Ok(sv(calcul::developper(&sym::somme(termes))))
}

/// `tangente_courbe(f, a)` : équation réduite y = f'(a)(x − a) + f(a), en x.
fn tangente_courbe(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // tangente_courbe(f, a) ou tangente_courbe(f, x, a)
    let (e, vars) = expr_ou_fonction(interp, arg(a, 0, "f")?, "tangente_courbe", a.get(1))?;
    let (x, p) = if a.len() >= 3 {
        (inconnue(&e, a, 1, "inconnue")?, expr(a, 2, "point a")?)
    } else {
        (inconnue_parmi(&e, &vars, None)?, expr(a, 1, "point a")?)
    };
    let fa = e.substituer(&x, &p);
    let d = calcul::deriver(&e, &x).substituer(&x, &p);
    if fa.contient_indef() || d.contient_indef() { return Err(err("la fonction n'est pas dérivable en ce point.")); }
    Ok(sv(calcul::simplifier(&calcul::developper(&sym::plus(sym::fois(d, sym::moins(x, p)), fa)))))
}
