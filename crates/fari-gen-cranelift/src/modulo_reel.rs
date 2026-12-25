//! Reste de la division de deux réels sans runtime (niveau 4) : `fmod` de
//! musl (`src/math/fmod.c`) transcrit en IR de Cranelift, qui n'a pas
//! d'instruction pour lui. Le calcul est exact (aucun arrondi) : le résultat
//! est celui de `x % y` en Rust, sur toute machine. La règle de Fari (reste
//! du signe du diviseur) s'applique ensuite, dans le code du programme.
//!
//! `fari_modulo_reel(x, y) -> reste`, en bits de réels (`f64::to_bits`).

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, types, InstBuilder};
use cranelift_frontend::{FunctionBuilder, Variable};

use crate::structure::{c64, rendre, si, si_sinon, tant_que, var};

/// Un NaN (son signe et sa charge ne se voient pas : Fari écrit `NaN`).
const NAN: i64 = 0x7ff8_0000_0000_0000;
const UN_52: i64 = 1 << 52;

/// `ex--` : décrémente la variable `v`.
fn moins_un(b: &mut FunctionBuilder, v: Variable) {
    let x = b.use_var(v);
    let x = b.ins().iadd_imm_s(x, -1);
    b.def_var(v, x);
}

/// Normalise la mantisse `u` d'exposant `e` (C : bloc « normalize x and y »).
fn normaliser(b: &mut FunctionBuilder, u: Variable, e: Variable) {
    let ev = b.use_var(e);
    let sous_normal = b.ins().icmp_imm_s(IntCC::Equal, ev, 0);
    si_sinon(
        b,
        sous_normal,
        |b| {
            // for (i = u<<12; i>>63 == 0; e--, i <<= 1);
            let uv = b.use_var(u);
            let i0 = b.ins().ishl_imm_s(uv, 12);
            let i = var(b, types::I64, i0);
            tant_que(
                b,
                |b| {
                    let iv = b.use_var(i);
                    let haut = b.ins().ushr_imm_u(iv, 63);
                    b.ins().icmp_imm_s(IntCC::Equal, haut, 0)
                },
                |b| {
                    moins_un(b, e);
                    let iv = b.use_var(i);
                    let iv = b.ins().ishl_imm_s(iv, 1);
                    b.def_var(i, iv);
                },
            );
            // u <<= -e + 1;
            let ev = b.use_var(e);
            let decalage = b.ins().ineg(ev);
            let decalage = b.ins().iadd_imm_s(decalage, 1);
            let uv = b.use_var(u);
            let uv = b.ins().ishl(uv, decalage);
            b.def_var(u, uv);
        },
        |b| {
            // u &= -1ULL >> 12; u |= 1ULL << 52;
            let uv = b.use_var(u);
            let uv = b.ins().band_imm_u(uv, (-1i64 as u64 >> 12) as i64);
            let uv = b.ins().bor_imm_u(uv, UN_52);
            b.def_var(u, uv);
        },
    );
}

/// `i = ux - uy ; si i ≥ 0 : (i = 0 : zéro du signe de x) ux = i`.
fn soustraire(b: &mut FunctionBuilder, ux: Variable, uy: Variable, zero_signe: ir::Value) {
    let (x, y) = (b.use_var(ux), b.use_var(uy));
    let i = b.ins().isub(x, y);
    let positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, i, 0);
    si(b, positif, |b| {
        let nul = b.ins().icmp_imm_s(IntCC::Equal, i, 0);
        si(b, nul, |b| rendre(b, zero_signe));
        b.def_var(ux, i);
    });
}

pub fn modulo_reel(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (x, y) = (p[0], p[1]);
    let ex0 = b.ins().ushr_imm_u(x, 52);
    let ex0 = b.ins().band_imm_u(ex0, 0x7ff);
    let ey0 = b.ins().ushr_imm_u(y, 52);
    let ey0 = b.ins().band_imm_u(ey0, 0x7ff);
    let sx = b.ins().ushr_imm_u(x, 63);
    // 0*x : zéro du signe de x.
    let zero_signe = b.ins().ishl_imm_s(sx, 63);

    // if (uy.i<<1 == 0 || isnan(y) || ex == 0x7ff) return (x*y)/(x*y);
    let y2 = b.ins().ishl_imm_s(y, 1);
    let y_nul = b.ins().icmp_imm_s(IntCC::Equal, y2, 0);
    let y_abs = b.ins().band_imm_u(y, i64::MAX);
    let y_nan = b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, y_abs, 0x7ff0_0000_0000_0000);
    let x_special = b.ins().icmp_imm_s(IntCC::Equal, ex0, 0x7ff);
    let special = b.ins().bor(y_nul, y_nan);
    let special = b.ins().bor(special, x_special);
    si(b, special, |b| {
        let nan = c64(b, NAN);
        rendre(b, nan);
    });
    // if (uxi<<1 <= uy.i<<1) { if (uxi<<1 == uy.i<<1) return 0*x; return x; }
    let x2 = b.ins().ishl_imm_s(x, 1);
    let petit = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, x2, y2);
    si(b, petit, |b| {
        let egal = b.ins().icmp(IntCC::Equal, x2, y2);
        si(b, egal, |b| rendre(b, zero_signe));
        rendre(b, x);
    });

    let ux = var(b, types::I64, x);
    let uy = var(b, types::I64, y);
    let ex = var(b, types::I64, ex0);
    let ey = var(b, types::I64, ey0);
    normaliser(b, ux, ex);
    normaliser(b, uy, ey);

    // for (; ex > ey; ex--) { i = uxi - uy.i; if (i >> 63 == 0) { if (i == 0) return 0*x; uxi = i; } uxi <<= 1; }
    tant_que(
        b,
        |b| {
            let (a, c) = (b.use_var(ex), b.use_var(ey));
            b.ins().icmp(IntCC::SignedGreaterThan, a, c)
        },
        |b| {
            soustraire(b, ux, uy, zero_signe);
            let u = b.use_var(ux);
            let u = b.ins().ishl_imm_s(u, 1);
            b.def_var(ux, u);
            moins_un(b, ex);
        },
    );
    soustraire(b, ux, uy, zero_signe);
    // for (; uxi>>52 == 0; uxi <<= 1, ex--);
    tant_que(
        b,
        |b| {
            let u = b.use_var(ux);
            let haut = b.ins().ushr_imm_u(u, 52);
            b.ins().icmp_imm_s(IntCC::Equal, haut, 0)
        },
        |b| {
            let u = b.use_var(ux);
            let u = b.ins().ishl_imm_s(u, 1);
            b.def_var(ux, u);
            moins_un(b, ex);
        },
    );
    // scale result
    let ev = b.use_var(ex);
    let normal = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, ev, 0);
    si_sinon(
        b,
        normal,
        |b| {
            let u = b.use_var(ux);
            let u = b.ins().iadd_imm_s(u, -UN_52);
            let e = b.ins().ishl_imm_s(ev, 52);
            let u = b.ins().bor(u, e);
            b.def_var(ux, u);
        },
        |b| {
            let decalage = b.ins().ineg(ev);
            let decalage = b.ins().iadd_imm_s(decalage, 1);
            let u = b.use_var(ux);
            let u = b.ins().ushr(u, decalage);
            b.def_var(ux, u);
        },
    );
    let u = b.use_var(ux);
    let u = b.ins().bor(u, zero_signe);
    b.ins().return_(&[u]);
}
