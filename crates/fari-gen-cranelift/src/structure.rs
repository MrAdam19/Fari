//! Contrôle structuré au-dessus de `FunctionBuilder` (si, tant que,
//! variables), pour écrire les fonctions de soutien du niveau 4 comme on
//! écrirait leur modèle en Rust.

use cranelift_codegen::ir::{self, types, InstBuilder, MemFlagsData};
use cranelift_frontend::{FunctionBuilder, Variable};

pub(crate) fn sans_faute() -> MemFlagsData {
    MemFlagsData::new().with_notrap()
}

// ─── Contrôle structuré ───────────────────────────────────────────────────

/// `si cond { alors }`.
pub(crate) fn si(b: &mut FunctionBuilder, cond: ir::Value, alors: impl FnOnce(&mut FunctionBuilder)) {
    let bloc = b.create_block();
    let suite = b.create_block();
    b.ins().brif(cond, bloc, &[], suite, &[]);
    b.switch_to_block(bloc);
    alors(b);
    b.ins().jump(suite, &[]);
    b.switch_to_block(suite);
}

/// `si cond { alors } sinon { sinon }`.
pub(crate) fn si_sinon(b: &mut FunctionBuilder, cond: ir::Value, alors: impl FnOnce(&mut FunctionBuilder), sinon: impl FnOnce(&mut FunctionBuilder)) {
    let (oui, non, suite) = (b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(cond, oui, &[], non, &[]);
    b.switch_to_block(oui);
    alors(b);
    b.ins().jump(suite, &[]);
    b.switch_to_block(non);
    sinon(b);
    b.ins().jump(suite, &[]);
    b.switch_to_block(suite);
}

/// `tant que cond { corps }`.
pub(crate) fn tant_que(b: &mut FunctionBuilder, cond: impl FnOnce(&mut FunctionBuilder) -> ir::Value, corps: impl FnOnce(&mut FunctionBuilder)) {
    let (tete, bloc, suite) = (b.create_block(), b.create_block(), b.create_block());
    b.ins().jump(tete, &[]);
    b.switch_to_block(tete);
    let c = cond(b);
    b.ins().brif(c, bloc, &[], suite, &[]);
    b.switch_to_block(bloc);
    corps(b);
    b.ins().jump(tete, &[]);
    b.switch_to_block(suite);
}

/// `return v` ; la suite (inaccessible) va dans un nouveau bloc.
pub(crate) fn rendre(b: &mut FunctionBuilder, v: ir::Value) {
    b.ins().return_(&[v]);
    let mort = b.create_block();
    b.switch_to_block(mort);
}

pub(crate) fn var(b: &mut FunctionBuilder, t: ir::Type, v: ir::Value) -> Variable {
    let x = b.declare_var(t);
    b.def_var(x, v);
    x
}

pub(crate) fn c64(b: &mut FunctionBuilder, v: i64) -> ir::Value {
    b.ins().iconst(types::I64, v)
}

/// Constante de 128 bits (`iconst` ne les connaît pas).
pub(crate) fn c128(b: &mut FunctionBuilder, v: u64) -> ir::Value {
    let x = b.ins().iconst(types::I64, v as i64);
    b.ins().uextend(types::I128, x)
}

/// 1 si `c`, sinon 0 (64 bits).
pub(crate) fn un_si(b: &mut FunctionBuilder, c: ir::Value) -> ir::Value {
    b.ins().uextend(types::I64, c)
}
