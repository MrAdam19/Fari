//! Fonctions numériques des programmes compilés : celles du module de
//! mathématiques de l'interpréteur (`sin`, `ln`, `log`, `racine`,
//! `arrondir`, `pgcd`, `factorielle`…), qui passe avant les fonctions plus
//! anciennes de même nom, et quelques-unes de ces dernières (`puissance`,
//! `clamp`, `modulo`, `pi()`). Les règles sont celles de l'interpréteur pour
//! les valeurs d'un programme compilé : une liste est traitée terme à terme,
//! un booléen ou un texte numérique compte comme un nombre, les arguments en
//! trop sont ignorés. Les calculs délicats (primalité, factorielle, Γ,
//! logarithme des entiers sans limite, arrondi) sont ceux de
//! `fari_commun::nombres`, partagés avec l'interpréteur.
//!
//! Un résultat complexe (`racine(-4)`, `ln(-1)`, `asin(2)`) n'est pas encore
//! pris en charge : un message le dit à l'exécution.

use fari_abi::predefinie::Fonction;
use fari_abi::Valeur;
use fari_commun::nombres;
use num_bigint::BigInt;
use num_complex::Complex64;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::listes::Echec;
use crate::objets;
use crate::operations;
use crate::predefinies::{a_la_ligne, maths};
use crate::valeur::{self, vue, V};

type Resultat = Result<Valeur, Echec>;
/// Résultat d'un calcul, avant d'être situé à la ligne de l'appel.
type Calcul = Result<Valeur, String>;

/// Fonctions élémentaires (`sym::Fonc` de l'interpréteur).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fonc {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
    Exp,
    Ln,
    Signe,
    Plancher,
    Plafond,
}

impl Fonc {
    fn depuis_nom(nom: &str) -> Option<Fonc> {
        Some(match nom {
            "sin" | "sinus" => Fonc::Sin,
            "cos" | "cosinus" => Fonc::Cos,
            "tan" | "tangente" => Fonc::Tan,
            "asin" | "arcsin" => Fonc::Asin,
            "acos" | "arccos" => Fonc::Acos,
            "atan" | "arctan" => Fonc::Atan,
            "sinh" => Fonc::Sinh,
            "cosh" => Fonc::Cosh,
            "tanh" => Fonc::Tanh,
            "asinh" | "argsh" => Fonc::Asinh,
            "acosh" | "argch" => Fonc::Acosh,
            "atanh" | "argth" => Fonc::Atanh,
            "exp" => Fonc::Exp,
            "signe" => Fonc::Signe,
            "plancher" | "floor" | "partie_entiere" => Fonc::Plancher,
            "plafond" | "ceil" => Fonc::Plafond,
            _ => return None,
        })
    }

    /// Nom cité par les messages d'erreur (le nom principal, pas l'alias
    /// appelé).
    fn nom(self) -> &'static str {
        match self {
            Fonc::Sin => "sin",
            Fonc::Cos => "cos",
            Fonc::Tan => "tan",
            Fonc::Asin => "asin",
            Fonc::Acos => "acos",
            Fonc::Atan => "atan",
            Fonc::Sinh => "sinh",
            Fonc::Cosh => "cosh",
            Fonc::Tanh => "tanh",
            Fonc::Asinh => "asinh",
            Fonc::Acosh => "acosh",
            Fonc::Atanh => "atanh",
            Fonc::Exp => "exp",
            Fonc::Ln => "ln",
            Fonc::Signe => "signe",
            Fonc::Plancher => "plancher",
            Fonc::Plafond => "plafond",
        }
    }

    fn reel(self, x: f64) -> f64 {
        match self {
            // Les mêmes que l'interpréteur (voir fari_commun::nombres).
            Fonc::Sin => nombres::sin(x),
            Fonc::Cos => nombres::cos(x),
            Fonc::Tan => nombres::tan(x),
            Fonc::Asin => nombres::asin(x),
            Fonc::Acos => nombres::acos(x),
            Fonc::Atan => nombres::atan(x),
            Fonc::Sinh => nombres::sinh(x),
            Fonc::Cosh => nombres::cosh(x),
            Fonc::Tanh => nombres::tanh(x),
            Fonc::Asinh => nombres::asinh(x),
            Fonc::Acosh => nombres::acosh(x),
            Fonc::Atanh => nombres::atanh(x),
            Fonc::Exp => nombres::exp(x),
            Fonc::Ln => nombres::ln(x),
            Fonc::Signe => {
                if x > 0.0 {
                    1.0
                } else if x < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }
            Fonc::Plancher => nombres::plancher(x),
            Fonc::Plafond => nombres::plafond(x),
        }
    }

    /// Valeur complexe de la fonction en `x` (`Fonc::complexe` de
    /// l'interpréteur, même bibliothèque).
    fn complexe(self, x: f64) -> Complex64 {
        let z = Complex64::new(x, 0.0);
        match self {
            Fonc::Sin => z.sin(),
            Fonc::Cos => z.cos(),
            Fonc::Tan => z.tan(),
            Fonc::Asin => z.asin(),
            Fonc::Acos => z.acos(),
            Fonc::Atan => z.atan(),
            Fonc::Sinh => z.sinh(),
            Fonc::Cosh => z.cosh(),
            Fonc::Tanh => z.tanh(),
            Fonc::Asinh => z.asinh(),
            Fonc::Acosh => z.acosh(),
            Fonc::Atanh => z.atanh(),
            Fonc::Exp => z.exp(),
            Fonc::Ln => z.ln(),
            Fonc::Signe | Fonc::Plancher | Fonc::Plafond => z,
        }
    }
}

/// Appelle une fonction numérique.
///
/// # Safety
/// Des arguments valides.
pub unsafe fn appeler(fonction: Fonction, nom: &str, args: &[Valeur], ligne: usize) -> Resultat {
    // Fonctions plus anciennes (`builtins`) : leurs propres messages, sous
    // leur nom principal.
    let nombre = |i: usize, f: &str| {
        args.get(i)
            .and_then(|v| vue(*v).en_nombre())
            .ok_or_else(|| a_la_ligne(format!("{f}(): argument numérique requis."), ligne))
    };
    match fonction {
        // Avec un entier sans limite (même dans une liste), le module de
        // mathématiques la prend : c'est alors `a ** b` exact, entre nombres
        // seulement (`maths::arith`).
        Fonction::Puissance if args.iter().any(|v| contient_grand(*v)) => {
            let a = arg(args, 0, "puissance(a, b)").map_err(|m| maths(nom, m, ligne))?;
            let b = arg(args, 1, "puissance(a, b)").map_err(|m| maths(nom, m, ligne))?;
            return arith("**", a, b, operations::puissance).map_err(|m| maths(nom, m, ligne));
        }
        Fonction::Puissance => {
            let (a, b) = (nombre(0, "puissance")?, nombre(1, "puissance")?);
            return Ok(valeur::reel(nombres::puissance(a, b)));
        }
        Fonction::Pi => return Ok(valeur::reel(std::f64::consts::PI)),
        Fonction::E => return Ok(valeur::reel(std::f64::consts::E)),
        Fonction::Clamp => {
            let (v, bas, haut) = (nombre(0, "clamp")?, nombre(1, "clamp")?, nombre(2, "clamp")?);
            return Ok(valeur::reel(v.max(bas).min(haut)));
        }
        Fonction::Modulo => {
            let (a, b) = (nombre(0, "modulo")?, nombre(1, "modulo")?);
            if b == 0.0 {
                return Err(a_la_ligne("modulo(): division par zéro.", ligne));
            }
            return Ok(valeur::reel(a.rem_euclid(b)));
        }
        _ => {}
    }
    // Module de mathématiques : message situé comme par `maths::intercepter`.
    calcul(fonction, nom, args).map_err(|m| maths(nom, m, ligne))
}

unsafe fn calcul(fonction: Fonction, nom: &str, args: &[Valeur]) -> Calcul {
    match fonction {
        Fonction::Usuelle => {
            let fonc = Fonc::depuis_nom(nom).ok_or_else(|| format!("incohérence interne : « {nom} »."))?;
            appliquer(fonc, nom, arg(args, 0, "x")?)
        }
        Fonction::Ln => ln(nom, arg(args, 0, "x")?),
        Fonction::Log => log(nom, args),
        Fonction::Racine => racine(nom, arg(args, 0, "x")?),
        Fonction::Arrondir => {
            let chiffres = args.get(1).and_then(|v| vue(*v).en_entier()).unwrap_or(0);
            arrondir(arg(args, 0, "x")?, chiffres)
        }
        Fonction::Troncature => terme_a_terme(arg(args, 0, "x")?, &|v| match vue(v) {
            V::Entier(_) | V::Grand(_) => Ok(copie(v)),
            V::Reel(f) => Ok(arrondi(nombres::troncature(f))),
            _ => Err("nombre réel attendu.".to_string()),
        }),
        Fonction::PartieFractionnaire => terme_a_terme(arg(args, 0, "x")?, &|v| {
            let p = appliquer(Fonc::Plancher, nom, v)?;
            let r = arith("-", v, p, operations::soustraire);
            objets::relacher(p);
            r
        }),
        Fonction::Atan2 => {
            let (y, x) = (reel_arg(args, 0, "y")?, reel_arg(args, 1, "x")?);
            Ok(valeur::reel(nombres::atan2(y, x)))
        }
        Fonction::Pgcd => {
            let v = tous(args);
            let mut g = BigInt::zero();
            for i in 0..v.len() {
                g = g.gcd(&grand_arg(&v, i, "pgcd")?);
            }
            Ok(objets::grand(g))
        }
        Fonction::Ppcm => {
            let v = tous(args);
            let mut l = BigInt::one();
            for i in 0..v.len() {
                let x = grand_arg(&v, i, "ppcm")?;
                if x.is_zero() {
                    return Ok(valeur::entier(0));
                }
                l = l.lcm(&x);
            }
            Ok(objets::grand(l))
        }
        Fonction::EstPremier => {
            Ok(valeur::booleen(nombres::est_premier(&grand_arg(args, 0, "est_premier(n)")?)))
        }
        Fonction::Factorielle => factorielle(arg(args, 0, "factorielle(n)")?),
        Fonction::Binomial => {
            let (n, k) = (arg(args, 0, "n")?, arg(args, 1, "k")?);
            match (vue(n), vue(k)) {
                (V::Entier(_) | V::Grand(_), V::Entier(_) | V::Grand(_)) => {
                    Ok(objets::grand(nombres::binomial(&grand_de(vue(n)), &grand_de(vue(k)))))
                }
                _ => {
                    let (x, y) = (reel_arg(args, 0, "n")?, reel_arg(args, 1, "k")?);
                    Ok(valeur::reel(nombres::binomial_reel(x, y)))
                }
            }
        }
        autre => Err(format!("incohérence interne : {autre:?} n'est pas une fonction numérique.")),
    }
}

// ─── Arguments ───────────────────────────────────────────────────────────

/// Un entier sans limite, ou une liste qui en contient un
/// (`maths::contient_nouveau_type` pour les valeurs d'un programme compilé).
unsafe fn contient_grand(v: Valeur) -> bool {
    match vue(v) {
        V::Grand(_) => true,
        V::Liste(l) => l.elements().iter().any(|e| matches!(vue(*e), V::Grand(_))),
        _ => false,
    }
}

/// `api::arg`.
fn arg(args: &[Valeur], i: usize, quoi: &str) -> Result<Valeur, String> {
    args.get(i).copied().ok_or_else(|| format!("argument {} manquant ({quoi}).", i + 1))
}

/// `api::reel` : `nul` vaut NaN.
unsafe fn reel_arg(args: &[Valeur], i: usize, quoi: &str) -> Result<f64, String> {
    let v = vue(arg(args, i, quoi)?);
    match v {
        V::Nul => Ok(f64::NAN),
        autre => autre
            .en_nombre()
            .ok_or_else(|| format!("argument {} : nombre réel attendu ({quoi}), reçu {}.", i + 1, autre.type_nom())),
    }
}

/// `api::grand` : un entier, ou un réel sans partie décimale (tronqué à
/// 64 bits) ; pas un booléen.
unsafe fn grand_arg(args: &[Valeur], i: usize, quoi: &str) -> Result<BigInt, String> {
    match vue(arg(args, i, quoi)?) {
        V::Reel(f) if f.fract() == 0.0 && f.is_finite() => Ok(BigInt::from(f as i64)),
        V::Entier(n) => Ok(BigInt::from(n)),
        V::Grand(n) => Ok(n.clone()),
        autre => Err(format!("argument {} : entier attendu ({quoi}), reçu {}.", i + 1, autre.type_nom())),
    }
}

fn grand_de(v: V) -> BigInt {
    match v {
        V::Entier(n) => BigInt::from(n),
        V::Grand(n) => n.clone(),
        _ => BigInt::zero(),
    }
}

/// `api::tous` : les éléments d'une liste donnée seule, sinon les arguments.
unsafe fn tous(args: &[Valeur]) -> Vec<Valeur> {
    match args {
        [v] => match vue(*v) {
            V::Liste(l) => l.elements().clone(),
            _ => args.to_vec(),
        },
        _ => args.to_vec(),
    }
}

// ─── Calculs ─────────────────────────────────────────────────────────────

/// `maths::arith` : l'opération entre deux nombres, sinon l'erreur du
/// module de mathématiques (avec un point, à la différence de celle de
/// l'opérateur).
unsafe fn arith(symbole: &str, a: Valeur, b: Valeur, op: fn(V, V) -> Result<Valeur, String>) -> Calcul {
    let nombre = |v: V| matches!(v, V::Entier(_) | V::Grand(_) | V::Reel(_));
    let (x, y) = (vue(a), vue(b));
    if !nombre(x) || !nombre(y) {
        return Err(format!("Opération '{symbole}' invalide entre {} et {}.", x.type_nom(), y.type_nom()));
    }
    op(x, y)
}

/// Une copie de `v` (retenue) : la valeur rendue appartient à l'appelant.
unsafe fn copie(v: Valeur) -> Valeur {
    objets::retenir(v);
    v
}

/// Entier d'un réel arrondi (`nombre::arrondi_entier`) : le réel lui-même
/// s'il est infini ou NaN.
fn arrondi(r: f64) -> Valeur {
    if !r.is_finite() {
        return valeur::reel(r);
    }
    match nombres::entier_de_reel(r) {
        Ok(n) => valeur::entier(n),
        Err(n) => objets::grand(n),
    }
}

/// Message d'un résultat complexe.
unsafe fn complexe(nom: &str, v: Valeur) -> String {
    format!(
        "le résultat complexe de « {nom} » pour {} : pas encore pris en charge par les programmes compilés \
         (l'interpréteur l'exécute : « fari programme.fari »).",
        vue(v).repr()
    )
}

/// `fonctions::terme_a_terme` : `f` appliquée à chaque élément d'une liste
/// (récursivement), sinon à la valeur.
unsafe fn terme_a_terme(v: Valeur, f: &dyn Fn(Valeur) -> Calcul) -> Calcul {
    match vue(v) {
        V::Liste(l) => {
            let elements = l.elements().clone();
            let mut resultat = Vec::with_capacity(elements.len());
            for e in elements {
                match terme_a_terme(e, f) {
                    Ok(r) => resultat.push(r),
                    Err(m) => {
                        for r in resultat {
                            objets::relacher(r);
                        }
                        return Err(m);
                    }
                }
            }
            Ok(objets::liste(resultat))
        }
        _ => f(v),
    }
}

/// `fonctions::appliquer`.
unsafe fn appliquer(fonc: Fonc, nom: &str, v: Valeur) -> Calcul {
    terme_a_terme(v, &|v| appliquer_un(fonc, nom, v))
}

unsafe fn appliquer_un(fonc: Fonc, nom: &str, v: Valeur) -> Calcul {
    match vue(v) {
        V::Entier(_) | V::Grand(_) => match fonc {
            // Exactes sur un entier.
            Fonc::Signe => Ok(valeur::entier(match vue(v) {
                V::Entier(n) => n.signum(),
                V::Grand(n) => {
                    if n.is_negative() {
                        -1
                    } else {
                        1
                    }
                }
                _ => 0,
            })),
            Fonc::Plancher | Fonc::Plafond => Ok(copie(v)),
            _ => {
                let x = vue(v).en_nombre().unwrap_or(f64::NAN);
                reel_ou_complexe(fonc, nom, x, v)
            }
        },
        V::Reel(x) => match fonc {
            Fonc::Plancher | Fonc::Plafond => Ok(arrondi(fonc.reel(x))),
            Fonc::Signe => Ok(valeur::entier(fonc.reel(x) as i64)),
            _ => reel_ou_complexe(fonc, nom, x, v),
        },
        V::Bool(b) => appliquer_un(fonc, nom, valeur::entier(b as i64)),
        autre => match autre.en_nombre() {
            Some(x) => appliquer_un(fonc, nom, valeur::reel(x)),
            None => Err(format!("{}() : nombre attendu, reçu {}.", fonc.nom(), autre.type_nom())),
        },
    }
}

/// Réel, ou résultat complexe pas encore pris en charge : là où
/// l'interpréteur rend la valeur principale complexe, c'est-à-dire hors du
/// domaine réel quand sa partie réelle est définie (`asin(2)`, `ln(-∞)`).
/// Sinon NaN, comme lui (`sin(∞)`, et `asin(1e300)`, où la bibliothèque des
/// complexes perd toute précision).
unsafe fn reel_ou_complexe(fonc: Fonc, nom: &str, x: f64, v: Valeur) -> Calcul {
    let r = fonc.reel(x);
    if r.is_nan() && !x.is_nan() && !fonc.complexe(x).re.is_nan() {
        return Err(complexe(nom, v));
    }
    Ok(valeur::reel(r))
}

/// `fonctions::ln` : aussi pour les entiers au-delà des réels.
unsafe fn ln(nom: &str, v: Valeur) -> Calcul {
    terme_a_terme(v, &|v| match vue(v) {
        V::Grand(n) => match nombres::ln_grand(n) {
            Some(r) if !r.is_nan() => Ok(valeur::reel(r)),
            _ => appliquer_un(Fonc::Ln, nom, v),
        },
        _ => appliquer_un(Fonc::Ln, nom, v),
    })
}

/// ln d'un nombre réel, aussi pour les très grands entiers (NaN pour un
/// négatif).
fn grand_ln(v: V) -> Option<f64> {
    match v {
        V::Grand(n) if n.is_positive() => nombres::ln_grand(n),
        autre => {
            let x = autre.en_nombre()?;
            Some(if x < 0.0 { f64::NAN } else { nombres::ln(x) })
        }
    }
}

/// `fonctions::logarithme` : `log(x, base)`, base 10 par défaut ; exact
/// entre entiers (`log(1000)` vaut 3).
unsafe fn log(nom: &str, args: &[Valeur]) -> Calcul {
    let x = arg(args, 0, "x")?;
    let base = match nom {
        "log10" => valeur::entier(10),
        "log2" => valeur::entier(2),
        _ => args.get(1).copied().unwrap_or(valeur::entier(10)),
    };
    let entier = |v: V| match v {
        V::Entier(n) => Some(BigInt::from(n)),
        V::Grand(n) => Some(n.clone()),
        _ => None,
    };
    terme_a_terme(x, &|v| {
        if let (Some(xg), Some(bg)) = (entier(vue(v)), entier(vue(base))) {
            if let Some(k) = nombres::log_exact(&xg, &bg) {
                return Ok(valeur::reel(k as f64));
            }
        }
        let lx = grand_ln(vue(v)).ok_or_else(|| format!("log : nombre attendu, reçu {}.", vue(v).type_nom()))?;
        let lb = grand_ln(vue(base)).ok_or_else(|| "log : base invalide".to_string())?;
        if lx.is_nan() {
            return Err(complexe(nom, v));
        }
        // Deux réels ordinaires : log10 et log2 exacts sur les puissances
        // (même calcul que l'interpréteur).
        let ordinaire = |v: V| match v {
            V::Entier(_) | V::Reel(_) | V::Bool(_) => v.en_nombre(),
            _ => None,
        };
        if let (Some(xr), Some(br)) = (ordinaire(vue(v)), ordinaire(vue(base))) {
            return Ok(valeur::reel(nombres::logarithme(xr, br)));
        }
        Ok(valeur::reel(lx / lb))
    })
}

/// `fonctions::racine` : réel pour un nombre positif.
unsafe fn racine(nom: &str, v: Valeur) -> Calcul {
    terme_a_terme(v, &|v| {
        let x = vue(v).en_nombre().ok_or_else(|| format!("racine() : nombre attendu, reçu {}.", vue(v).type_nom()))?;
        if x < 0.0 {
            return Err(complexe(nom, v));
        }
        Ok(valeur::reel(x.sqrt()))
    })
}

/// `fonctions::arrondir` : entier pour 0 chiffre après la virgule.
unsafe fn arrondir(v: Valeur, chiffres: i64) -> Calcul {
    terme_a_terme(v, &|v| match vue(v) {
        V::Entier(_) | V::Grand(_) => Ok(copie(v)),
        autre => {
            let x = autre.en_nombre().ok_or_else(|| format!("arrondir : nombre attendu, reçu {}.", autre.type_nom()))?;
            if chiffres == 0 {
                return Ok(arrondi(nombres::arrondi(x)));
            }
            Ok(valeur::reel(nombres::arrondir(x, chiffres)))
        }
    })
}

/// `fonctions::factorielle` : exacte pour un entier naturel, Γ(x + 1)
/// sinon.
unsafe fn factorielle(v: Valeur) -> Calcul {
    terme_a_terme(v, &|v| match vue(v) {
        V::Entier(_) | V::Grand(_) => {
            let n = grand_de(vue(v));
            if n.is_negative() {
                return Err("Factorielle d'un entier négatif.".to_string());
            }
            let n = n.to_u64().filter(|n| *n <= 20_000_000).ok_or_else(|| "Factorielle trop grande.".to_string())?;
            Ok(objets::grand(nombres::factorielle(n)))
        }
        autre => {
            let x = autre.en_nombre().ok_or_else(|| format!("Factorielle : nombre attendu, reçu {}.", autre.type_nom()))?;
            if x < 0.0 && x.fract() == 0.0 {
                return Err("Factorielle d'un entier négatif.".to_string());
            }
            Ok(valeur::reel(nombres::gamma(x + 1.0)))
        }
    })
}
