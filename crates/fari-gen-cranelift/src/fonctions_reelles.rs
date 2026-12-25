//! Fonctions d'un réel et d'un entier sans bibliothèque (niveau 4) :
//! `plancher`, `plafond`, `troncature`, `arrondir`, `racine`, `abs`,
//! `signe`, `entier`.
//!
//! Chaque résultat est le seul possible (arrondi exact à un entier, racine
//! carrée correctement arrondie par l'instruction du processeur), donc le
//! même que celui de l'interpréteur (`f64::floor`… de Rust). Cranelift sait
//! arrondir (`floor`, `ceil`, `trunc`, `nearest`), mais sur x86-64 sans
//! SSE4.1 il en fait des appels à la bibliothèque C, qu'un programme sans
//! runtime n'a pas ; et `nearest` arrondit les moitiés au pair, pas loin de
//! zéro. D'où le calcul ci-dessous, fait d'instructions de base (SSE2 ou
//! ARM64) :
//!
//! - au-delà de 2⁵² en valeur absolue (et pour l'infini, NaN), un réel est
//!   déjà entier : il est rendu tel quel ;
//! - en deçà, sa conversion vers un entier de 64 bits puis retour est sa
//!   partie entière exacte `t` ; le plancher retire 1 si `t > x`, le plafond
//!   ajoute 1 si `t < x`, l'arrondi ajoute 1 à la partie entière de `|x|` si
//!   la partie fractionnaire (exacte, `|x| - t`) vaut au moins 1/2 ;
//! - un arrondi à un entier garde le signe de `x` ou donne zéro, qui prend
//!   le signe de `x` (`plafond(-0.5)` vaut `-0.0`) : le signe de `x` est
//!   copié sur le résultat.

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, InstBuilder};
use cranelift_frontend::FunctionBuilder;

use fari_ir as fir;

/// 2⁵² : à partir d'ici, tout réel est entier.
const DEUX_52: f64 = 4503599627370496.0;

pub fn fonction_reelle(b: &mut FunctionBuilder, f: fir::FonctionReelle, x: ir::Value) -> ir::Value {
    use fir::FonctionReelle as F;
    match f {
        F::Racine => b.ins().sqrt(x),
        F::Absolu => b.ins().fabs(x),
        F::Signe => {
            let zero = b.ins().f64const(0.0);
            let un = b.ins().f64const(1.0);
            let moins_un = b.ins().f64const(-1.0);
            let positif = b.ins().fcmp(FloatCC::GreaterThan, x, zero);
            let negatif = b.ins().fcmp(FloatCC::LessThan, x, zero);
            let s = b.ins().select(negatif, moins_un, zero);
            b.ins().select(positif, un, s)
        }
        F::Plancher | F::Plafond | F::Tronque | F::Proche => arrondi(b, f, x),
    }
}

/// Arrondi exact à un entier (voir le module).
fn arrondi(b: &mut FunctionBuilder, f: fir::FonctionReelle, x: ir::Value) -> ir::Value {
    use fir::FonctionReelle as F;
    let ax = b.ins().fabs(x);
    let limite = b.ins().f64const(DEUX_52);
    // Faux pour NaN : rendu tel quel, comme l'infini.
    let petit = b.ins().fcmp(FloatCC::LessThan, ax, limite);
    let un = b.ins().f64const(1.0);
    let zero = b.ins().f64const(0.0);
    // Partie entière (vers zéro), exacte en deçà de 2⁵² ; la conversion
    // bornée ne s'arrête sur aucune valeur (NaN, infini), écartées ensuite.
    let tronque = |b: &mut FunctionBuilder, v: ir::Value| {
        let n = b.ins().fcvt_to_sint_sat(types::I64, v);
        b.ins().fcvt_from_sint(types::F64, n)
    };
    let r = match f {
        F::Tronque => tronque(b, x),
        F::Plancher => {
            let t = tronque(b, x);
            let au_dessus = b.ins().fcmp(FloatCC::GreaterThan, t, x);
            let moins = b.ins().select(au_dessus, un, zero);
            b.ins().fsub(t, moins)
        }
        F::Plafond => {
            let t = tronque(b, x);
            let au_dessous = b.ins().fcmp(FloatCC::LessThan, t, x);
            let plus = b.ins().select(au_dessous, un, zero);
            b.ins().fadd(t, plus)
        }
        _ => {
            // À mi-chemin : loin de zéro.
            let t = tronque(b, ax);
            let fraction = b.ins().fsub(ax, t);
            let moitie = b.ins().f64const(0.5);
            let haut = b.ins().fcmp(FloatCC::GreaterThanOrEqual, fraction, moitie);
            let plus = b.ins().select(haut, un, zero);
            b.ins().fadd(t, plus)
        }
    };
    let r = b.ins().fcopysign(r, x);
    b.ins().select(petit, r, x)
}

pub fn fonction_entiere(b: &mut FunctionBuilder, f: fir::FonctionEntiere, x: ir::Value) -> ir::Value {
    match f {
        fir::FonctionEntiere::Absolu => {
            let oppose = b.ins().ineg(x);
            let negatif = b.ins().icmp_imm_s(IntCC::SignedLessThan, x, 0);
            b.ins().select(negatif, oppose, x)
        }
        fir::FonctionEntiere::Signe => {
            let positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, x, 0);
            let negatif = b.ins().icmp_imm_s(IntCC::SignedLessThan, x, 0);
            let p = b.ins().uextend(types::I64, positif);
            let n = b.ins().uextend(types::I64, negatif);
            b.ins().isub(p, n)
        }
    }
}
