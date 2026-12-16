//! Fonctions d'algèbre linéaire exposées aux scripts.

#![allow(clippy::needless_range_loop)]

use super::api::{arg, naturel, reel};
use super::matrice::{self, Mat};
use super::sym;
use super::{err, liste, Api, Fct, Quand};
use crate::ast::BinOp;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::{Value, Verrou as _};

type Entree = (&'static [&'static str], Api, Quand);

pub(super) static TABLE: &[Entree] = &[
    (&["matrice"], creer, Quand::Toujours),
    // Anciens noms : listes de listes de réels, sauf avec une matrice ou des
    // nombres exacts / expressions.
    (&["matrice_creer", "matrice_depuis_listes"], creer, Quand::Si(nouveau_ou_matrice)),
    (&["vecteur"], vecteur, Quand::Toujours),
    (&["identite"], identite, Quand::Toujours),
    (&["matrice_nulle"], zeros, Quand::Toujours),
    (&["uns"], uns, Quand::Toujours),
    (&["diagonale", "matrice_diagonale"], diagonale, Quand::Toujours),
    (&["matrice_aleatoire"], aleatoire, Quand::Toujours),
    (&["transposee"], transposee, Quand::Toujours),
    (&["matrice_transposer", "matrice_transposee"], transposee, Quand::Si(nouveau_ou_matrice)),
    (&["det"], determinant, Quand::Toujours),
    (&["determinant"], determinant, Quand::Si(nouveau_ou_matrice)),
    (&["inverse"], inverse, Quand::Toujours),
    (&["inverse_matrice"], inverse, Quand::Si(nouveau_ou_matrice)),
    (&["rang"], rang, Quand::Toujours),
    (&["trace"], trace, Quand::Toujours),
    (&["noyau"], noyau, Quand::Toujours),
    (&["image"], image, Quand::Toujours),
    (&["echelonnee", "echelonner", "rref"], echelonnee, Quand::Toujours),
    (&["valeurs_propres"], valeurs_propres, Quand::Toujours),
    (&["vecteurs_propres", "elements_propres"], vecteurs_propres, Quand::Toujours),
    (&["polynome_caracteristique"], polynome_caracteristique, Quand::Toujours),
    (&["diagonaliser"], diagonaliser, Quand::Toujours),
    (&["est_diagonalisable"], est_diagonalisable, Quand::Toujours),
    (&["lu"], lu, Quand::Toujours),
    (&["qr"], qr, Quand::Toujours),
    (&["cholesky"], cholesky, Quand::Toujours),
    (&["svd", "decomp_svd"], svd, Quand::Toujours),
    (&["norme"], norme, Quand::Toujours),
    (&["norme_matrice"], norme, Quand::Si(nouveau_ou_matrice)),
    (&["produit_scalaire"], produit_scalaire, Quand::Si(nouveau_ou_matrice)),
    (&["produit_vectoriel", "vectoriel"], produit_vectoriel, Quand::Toujours),
    (&["comatrice"], comatrice, Quand::Toujours),
    (&["dimensions", "taille_matrice"], dimensions, Quand::Toujours),
    (&["colonne", "matrice_colonne"], colonne, Quand::Si(premier_matrice)),
    (&["matrice_ligne"], ligne, Quand::Si(premier_matrice)),
    (&["est_inversible"], est_inversible, Quand::Toujours),
    (&["est_symetrique"], est_symetrique, Quand::Toujours),
    (&["orthonormaliser", "gram_schmidt"], orthonormaliser, Quand::Toujours),
    (&["en_liste"], en_liste, Quand::Toujours),
    (&["appliquer"], appliquer, Quand::Si(premier_matrice)),
    (&["matrice_ajouter"], ajouter, Quand::Si(premier_matrice)),
    (&["matrice_multiplier", "matrice_mult"], multiplier, Quand::Si(premier_matrice)),
    (&["matrice_afficher"], afficher, Quand::Si(premier_matrice)),
    (&["exp_matrice"], exp_matrice, Quand::Toujours),
];

fn premier_matrice(a: &[Value]) -> bool { matches!(a.first(), Some(Value::Matrice(_))) }

/// Une matrice, ou un nombre exact / une expression jusque dans des listes
/// de listes : les anciennes fonctions (réels) n'en voudraient pas.
fn nouveau_ou_matrice(a: &[Value]) -> bool {
    fn dedans(v: &Value, profondeur: u8) -> bool {
        match v {
            Value::Matrice(_) => true,
            Value::List(l) if profondeur > 0 => l.0.verrou().iter().any(|x| dedans(x, profondeur - 1)),
            autre => super::nouveau_type(autre),
        }
    }
    a.iter().any(|v| dedans(v, 2))
}

/// Matrice d'un argument (liste de lignes acceptée).
fn mat(a: &[Value], i: usize, quoi: &str) -> FariResult<Mat> {
    let v = arg(a, i, quoi)?;
    match v {
        Value::Matrice(m) => Ok(m.0.verrou().clone()),
        Value::List(_) => matrice::depuis_liste(v),
        autre => Err(err(format!("matrice attendue ({quoi}), reçu {}.", autre.type_name()))),
    }
}

/// Vecteur d'un argument (liste de nombres acceptée).
fn vect(a: &[Value], i: usize, quoi: &str) -> FariResult<Mat> {
    let v = arg(a, i, quoi)?;
    match v {
        Value::Matrice(m) => Ok(m.0.verrou().clone()),
        autre => matrice::elements(autre).map(Mat::vecteur).ok_or_else(|| err(format!("vecteur attendu ({quoi}), reçu {}.", autre.type_name()))),
    }
}

fn mv(m: Mat) -> Value { m.en_valeur() }

/// `matrice([[1, 2], [3, 4]])`, `matrice(l, c)` (nulle), `matrice(l, c, f)` (f(i, j)).
fn creer(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    match a {
        [v] => Ok(mv(matrice::depuis_liste(v)?)),
        [l, c] | [l, c, _] if l.to_int().is_some() && c.to_int().is_some() && nombre_entier(l) => {
            let (l, c) = (naturel(a, 0, "lignes", 10_000)? as usize, naturel(a, 1, "colonnes", 10_000)? as usize);
            if l * c > 25_000_000 { return Err(err("matrice trop grande.")); }
            match a.get(2) {
                None => Ok(mv(Mat::zeros(l, c))),
                Some(f) => {
                    let f = Fct::depuis(f, None)?;
                    let mut d = Vec::with_capacity(l * c);
                    for i in 1..=l {
                        for j in 1..=c {
                            let v = f.appeler(interp, vec![Value::Int(i as i64), Value::Int(j as i64)])?;
                            if !matrice::coefficient_valide(&v) { return Err(err(format!("coefficient ({i}, {j}) invalide : {}.", v.type_name()))); }
                            d.push(v);
                        }
                    }
                    Ok(mv(Mat::new(l, c, d)))
                }
            }
        }
        _ => {
            // matrice([1, 2], [3, 4]) : lignes en arguments.
            Ok(mv(matrice::depuis_liste(&liste(a.to_vec()))?))
        }
    }
}

fn nombre_entier(v: &Value) -> bool { matches!(v, Value::Int(_)) }

fn vecteur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let elems = match a {
        [v @ (Value::List(_) | Value::Matrice(_))] => matrice::elements(v).ok_or_else(|| err("vecteur : nombres ou expressions attendus."))?,
        _ => a.to_vec(),
    };
    for e in &elems {
        if !matrice::coefficient_valide(e) { return Err(err(format!("vecteur : coefficient invalide ({}).", e.type_name()))); }
    }
    Ok(mv(Mat::vecteur(elems)))
}

fn identite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(mv(Mat::identite(naturel(a, 0, "taille", 5000)? as usize)))
}

pub(super) fn zeros(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = naturel(a, 0, "lignes", 10_000)? as usize;
    let c = if a.len() > 1 { naturel(a, 1, "colonnes", 10_000)? as usize } else { l };
    Ok(mv(Mat::zeros(l, c)))
}

fn uns(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = naturel(a, 0, "lignes", 10_000)? as usize;
    let c = if a.len() > 1 { naturel(a, 1, "colonnes", 10_000)? as usize } else { l };
    Ok(mv(Mat::new(l, c, vec![Value::Int(1); l * c])))
}

fn diagonale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "diagonale")?;
    if let Value::Matrice(m) = v {
        let m = m.0.verrou();
        if !m.vecteur {
            // Diagonale d'une matrice → vecteur.
            return Ok(mv(Mat::vecteur((0..m.l.min(m.c)).map(|i| m.get(i, i).clone()).collect())));
        }
    }
    let e = match a {
        [v @ (Value::List(_) | Value::Matrice(_))] => matrice::elements(v).unwrap_or_default(),
        _ => a.to_vec(),
    };
    let n = e.len();
    let mut m = Mat::zeros(n, n);
    for (i, x) in e.into_iter().enumerate() { m.set(i, i, x); }
    Ok(mv(m))
}

fn aleatoire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = naturel(a, 0, "lignes", 10_000)? as usize;
    let c = if a.len() > 1 { naturel(a, 1, "colonnes", 10_000)? as usize } else { l };
    let (lo, hi) = (a.get(2).and_then(|v| v.to_int()).unwrap_or(-9), a.get(3).and_then(|v| v.to_int()).unwrap_or(9));
    if hi < lo { return Err(err("bornes invalides.")); }
    use rand::Rng;
    let mut r = rand::thread_rng();
    Ok(mv(Mat::new(l, c, (0..l * c).map(|_| Value::Int(r.gen_range(lo..=hi))).collect())))
}

fn transposee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "transposee(M)")?;
    if m.vecteur {
        // Vecteur colonne → matrice ligne.
        return Ok(mv(Mat::new(1, m.l, m.d)));
    }
    let t = m.transposee();
    Ok(if matches!(a[0], Value::List(_)) { matrice::vers_liste(&t) } else { mv(t) })
}

fn determinant(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { matrice::determinant(&mat(a, 0, "det(M)")?) }

fn inverse(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "inverse(x)")?;
    match v {
        Value::Matrice(_) | Value::List(_) => {
            let r = matrice::inverse(&mat(a, 0, "inverse(M)")?)?;
            Ok(if matches!(v, Value::List(_)) { matrice::lire(&r).map(|m| matrice::vers_liste(&m)).unwrap_or(r) } else { r })
        }
        autre => super::arith(&BinOp::Div, &Value::Int(1), autre).or_else(|_| super::arith(&BinOp::Pow, autre, &Value::Int(-1))),
    }
}

fn rang(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(Value::Int(matrice::rang(&mat(a, 0, "rang(M)")?)? as i64)) }
fn trace(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { matrice::trace(&mat(a, 0, "trace(M)")?) }

fn base(v: Vec<Mat>) -> Value { liste(v.into_iter().map(mv).collect()) }
fn noyau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(base(matrice::noyau(&mat(a, 0, "noyau(M)")?)?)) }
fn image(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(base(matrice::image(&mat(a, 0, "image(M)")?)?)) }
fn echelonnee(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(mv(matrice::echelonnee(&mat(a, 0, "echelonnee(M)")?)?.0)) }

fn valeurs_propres(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(liste(matrice::valeurs_propres(&mat(a, 0, "valeurs_propres(M)")?)?))
}

/// `[[λ, [vecteurs]], …]`
fn vecteurs_propres(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = matrice::elements_propres(&mat(a, 0, "vecteurs_propres(M)")?)?;
    Ok(liste(e.into_iter().map(|(l, b)| liste(vec![l, base(b)])).collect()))
}

fn polynome_caracteristique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "polynome_caracteristique(M)")?;
    let x = a.get(1).and_then(super::api::var_de).unwrap_or_else(|| sym::var("λ"));
    Ok(sym::vers_valeur(matrice::polynome_caracteristique(&m, &x)?))
}

/// `diagonaliser(M)` → [P, D] avec M = P·D·P⁻¹.
fn diagonaliser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "diagonaliser(M)")?;
    if !m.carree() { return Err(err("matrice carrée attendue.")); }
    let e = matrice::elements_propres(&m)?;
    let mut colonnes: Vec<Mat> = Vec::new();
    let mut valeurs = Vec::new();
    for (l, b) in e {
        for v in b { colonnes.push(v); valeurs.push(l.clone()); }
    }
    if colonnes.len() < m.l { return Err(err("matrice non diagonalisable (pas assez de vecteurs propres indépendants).")); }
    let n = m.l;
    let mut p = Mat::zeros(n, n);
    for (j, c) in colonnes.iter().enumerate() {
        for i in 0..n { p.set(i, j, c.d[i].clone()); }
    }
    let mut d = Mat::zeros(n, n);
    for (i, l) in valeurs.into_iter().enumerate() { d.set(i, i, l); }
    Ok(liste(vec![mv(p), mv(d)]))
}

fn est_diagonalisable(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(diagonaliser(i, a).is_ok()))
}

fn lu(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (p, l, u) = matrice::lu(&mat(a, 0, "lu(M)")?)?;
    Ok(liste(vec![mv(p), mv(l), mv(u)]))
}

fn qr(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (q, r) = matrice::qr(&mat(a, 0, "qr(M)")?)?;
    Ok(liste(vec![mv(q), mv(r)]))
}

fn cholesky(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(mv(matrice::cholesky(&mat(a, 0, "cholesky(M)")?)?)) }

/// SVD (flottants) : [U, valeurs singulières, V] avec M = U·diag(s)·Vᵀ.
fn svd(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "svd(M)")?;
    let x = m.f64s().ok_or_else(|| err("coefficients réels attendus."))?;
    let (l, c) = (m.l, m.c);
    // MᵀM = V Σ² Vᵀ (Jacobi), puis U = M V Σ⁻¹.
    let mut mtm = vec![vec![0.0; c]; c];
    for i in 0..c { for j in 0..c { mtm[i][j] = (0..l).map(|k| x[k][i] * x[k][j]).sum(); } }
    let (vals, vecs) = matrice::jacobi(&mtm);
    let mut ordre: Vec<usize> = (0..c).collect();
    ordre.sort_by(|&p, &q| vals[q].partial_cmp(&vals[p]).unwrap_or(std::cmp::Ordering::Equal));
    let s: Vec<f64> = ordre.iter().map(|&k| vals[k].max(0.0).sqrt()).collect();
    let v: Vec<Vec<f64>> = (0..c).map(|i| ordre.iter().map(|&k| vecs[i][k]).collect()).collect();
    let r = l.min(c);
    let mut u = vec![vec![0.0; r]; l];
    for j in 0..r {
        if s[j] > 1e-300 {
            for i in 0..l { u[i][j] = (0..c).map(|k| x[i][k] * v[k][j]).sum::<f64>() / s[j]; }
        }
    }
    let vers = |t: Vec<Vec<f64>>| Mat::depuis_lignes(t.into_iter().map(|l| l.into_iter().map(Value::Float).collect()).collect());
    Ok(liste(vec![mv(vers(u)), mv(Mat::vecteur(s.into_iter().take(r).map(Value::Float).collect())), mv(vers(v))]))
}

fn norme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "norme(v)")?;
    let m = match v {
        Value::Matrice(m) => m.0.verrou().clone(),
        autre => Mat::vecteur(super::elements(autre).ok_or_else(|| err("vecteur, liste ou matrice attendu."))?),
    };
    let p = match a.get(1) {
        Some(Value::Float(f)) if f.is_infinite() => Some(f64::INFINITY),
        Some(_) => Some(reel(a, 1, "p")?),
        None => None,
    };
    matrice::norme(&m, p)
}

fn produit_scalaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    matrice::produit_scalaire(&vect(a, 0, "u")?, &vect(a, 1, "v")?)
}

fn produit_vectoriel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    matrice::vectoriel(&vect(a, 0, "u")?, &vect(a, 1, "v")?)
}

fn comatrice(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(mv(matrice::comatrice(&mat(a, 0, "comatrice(M)")?)?)) }

fn dimensions(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "dimensions(M)")?;
    Ok(liste(vec![Value::Int(m.l as i64), Value::Int(m.c as i64)]))
}

fn colonne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "colonne(M, j)")?;
    let j = super::api::petit(a, 1, "j")?;
    let j = if j < 0 { m.c as i64 + j } else { j - 1 };
    if j < 0 || j as usize >= m.c { return Err(err("indice de colonne hors bornes.")); }
    Ok(mv(Mat::vecteur((0..m.l).map(|i| m.get(i, j as usize).clone()).collect())))
}

fn ligne(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let Value::Matrice(m) = arg(a, 0, "M")? else { return Err(err("matrice attendue.")) };
    matrice::index_get(m, arg(a, 1, "i")?)
}

fn est_inversible(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "M")?;
    Ok(Value::Bool(m.carree() && matrice::rang(&m)? == m.l))
}

fn est_symetrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "M")?;
    Ok(Value::Bool(m.carree() && matrice::egales(&m, &m.transposee())))
}

/// Gram–Schmidt exact : base orthonormée de la famille de vecteurs donnée.
fn orthonormaliser(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let familles: Vec<Mat> = match arg(a, 0, "vecteurs")? {
        Value::List(l) => l.0.verrou().iter().map(|v| match v {
            Value::Matrice(m) => Ok(m.0.verrou().clone()),
            autre => matrice::elements(autre).map(Mat::vecteur).ok_or_else(|| err("liste de vecteurs attendue.")),
        }).collect::<FariResult<_>>()?,
        Value::Matrice(m) => {
            let m = m.0.verrou().clone();
            (0..m.c).map(|j| Mat::vecteur((0..m.l).map(|i| m.get(i, j).clone()).collect())).collect()
        }
        _ => return Err(err("liste de vecteurs attendue.")),
    };
    let mut base: Vec<Mat> = Vec::new();
    for v in familles {
        let mut w = v.clone();
        for e in &base {
            let p = matrice::produit_scalaire(e, &v)?;
            let pe = matrice::lire(&super::arith(&BinOp::Mul, &p, &e.clone().en_valeur())?).unwrap_or_else(|| e.clone());
            let difference = super::arith(&BinOp::Sub, &w.clone().en_valeur(), &pe.en_valeur())?;
            w = matrice::lire(&difference).unwrap_or(w);
        }
        let n = matrice::norme(&w, None)?;
        if matrice::est_nul(&n) { continue; }
        let u = matrice::lire(&super::arith(&BinOp::Div, &w.en_valeur(), &n)?).ok_or_else(|| err("normalisation"))?;
        base.push(u);
    }
    Ok(liste(base.into_iter().map(mv).collect()))
}

fn en_liste(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "M")?;
    match v {
        Value::Matrice(m) => Ok(matrice::vers_liste(&m.0.verrou())),
        autre => Ok(autre.clone()),
    }
}

/// `M.appliquer(f)` : f appliquée à chaque coefficient.
fn appliquer(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut m = mat(a, 0, "M")?;
    let f = Fct::depuis(arg(a, 1, "f")?, None)?;
    for c in m.d.iter_mut() { *c = f.appeler(interp, vec![c.clone()])?; }
    Ok(mv(m))
}

fn ajouter(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { super::arith(&BinOp::Add, arg(a, 0, "A")?, arg(a, 1, "B")?) }
fn multiplier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { super::arith(&BinOp::Mul, arg(a, 0, "A")?, arg(a, 1, "B")?) }
fn afficher(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    println!("{}", arg(a, 0, "M")?.to_display());
    Ok(Value::Null)
}

/// exp(M) : série de Taylor avec mise à l'échelle et quadrature (flottants),
/// exacte quand M est nilpotente.
fn exp_matrice(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let m = mat(a, 0, "exp_matrice(M)")?;
    if !m.carree() { return Err(err("matrice carrée attendue.")); }
    let n = m.l;
    // Nilpotente : la série s'arrête, résultat exact.
    let mut puissance = Mat::identite(n);
    let mut somme = Mat::identite(n);
    let mut fact = Value::Int(1);
    for k in 1..=n {
        puissance = matrice::lire(&matrice::produit(&puissance, &m)?).ok_or_else(|| err("produit"))?;
        fact = super::arith(&BinOp::Mul, &fact, &Value::Int(k as i64))?;
        let terme = super::arith(&BinOp::Div, &puissance.clone().en_valeur(), &fact)?;
        somme = matrice::lire(&super::arith(&BinOp::Add, &somme.en_valeur(), &terme)?).ok_or_else(|| err("somme"))?;
    }
    if puissance.d.iter().all(matrice::est_nul) { return Ok(mv(somme)); }
    let x = m.f64s().ok_or_else(|| err("coefficients numériques attendus."))?;
    let norme: f64 = x.iter().map(|l| l.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0, f64::max);
    let s = if norme > 0.5 { (norme / 0.5).log2().ceil() as i32 } else { 0 };
    let echelle = 2f64.powi(-s);
    let a0: Vec<Vec<f64>> = x.iter().map(|l| l.iter().map(|v| v * echelle).collect()).collect();
    let mul = |p: &Vec<Vec<f64>>, q: &Vec<Vec<f64>>| -> Vec<Vec<f64>> {
        (0..n).map(|i| (0..n).map(|j| (0..n).map(|k| p[i][k] * q[k][j]).sum()).collect()).collect()
    };
    let mut r: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    let mut t = r.clone();
    for k in 1..30 {
        t = mul(&t, &a0);
        for row in t.iter_mut() { for v in row.iter_mut() { *v /= k as f64; } }
        for i in 0..n { for j in 0..n { r[i][j] += t[i][j]; } }
    }
    for _ in 0..s { r = mul(&r, &r); }
    Ok(mv(Mat::depuis_lignes(r.into_iter().map(|l| l.into_iter().map(Value::Float).collect()).collect())))
}
