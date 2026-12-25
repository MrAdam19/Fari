//! Affichage d'un réel sans runtime (niveau 4) : `fari_commun::reel::ecrire`
//! transcrit en IR de Cranelift, dans le même ordre et avec les mêmes noms,
//! pour qu'on puisse les lire côte à côte. Les tests de `fari compiler`
//! comparent l'affichage des programmes compilés sans runtime à celui de
//! l'interpréteur (qui emploie `fari_commun::reel`), sur des réels pris au
//! hasard dans tout l'intervalle et sur les cas limites.
//!
//! Trois fonctions :
//! - `fari_chiffres(destination, v, n)` : les `n` derniers chiffres de `v`,
//!   zéros devant compris (`Ecrivain::chiffres`) ;
//! - `fari_naturel(destination, v) -> n` : `v` sans signe, sans zéros
//!   devant (`Ecrivain::entier`) ;
//! - `fari_reel(destination, bits) -> n` : le réel de bits `bits`
//!   (`ecrire`), au plus [`TAILLE_REEL`] octets.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, types, InstBuilder};
use cranelift_frontend::{FunctionBuilder, Variable};

use crate::structure::{c128, c64, rendre, sans_faute, si, si_sinon, tant_que, un_si, var};

/// Octets écrits au plus pour un réel : `fari_commun::reel::TAILLE_MAX`
/// (`-` puis 309 chiffres et `.0`, avec de la marge).
pub const TAILLE_REEL: u32 = 320;

const DIX_PUISSANCE_10: i64 = 10_000_000_000;
const MILLIARD: i64 = 1_000_000_000;
/// Tranches de 9 chiffres d'un grand réel entier (309 chiffres au plus).
const TRANCHES: u32 = 36;

// ─── Chiffres ─────────────────────────────────────────────────────────────

/// `fari_chiffres(destination, v, n)` : de droite à gauche.
pub fn chiffres(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (dst, v, n) = (p[0], p[1], p[2]);
    let v = var(b, types::I64, v);
    let i = var(b, types::I64, n);
    tant_que(
        b,
        |b| {
            let i = b.use_var(i);
            b.ins().icmp_imm_s(IntCC::SignedGreaterThan, i, 0)
        },
        |b| {
            let x = b.use_var(i);
            let x = b.ins().iadd_imm_s(x, -1);
            b.def_var(i, x);
            let w = b.use_var(v);
            let q = b.ins().udiv_imm_u(w, 10);
            let dix_q = b.ins().imul_imm_s(q, 10);
            let chiffre = b.ins().isub(w, dix_q);
            let caractere = b.ins().iadd_imm_s(chiffre, i64::from(b'0'));
            let ou = b.ins().iadd(dst, x);
            b.ins().istore8(sans_faute(), caractere, ou, 0);
            b.def_var(v, q);
        },
    );
    b.ins().return_(&[]);
}

/// `fari_naturel(destination, v) -> n` : compte les chiffres, puis les écrit.
pub fn naturel(b: &mut FunctionBuilder, p: &[ir::Value], chiffres: ir::FuncRef) {
    let (dst, v) = (p[0], p[1]);
    let un = c64(b, 1);
    let k = var(b, types::I64, un);
    let t = var(b, types::I64, v);
    tant_que(
        b,
        |b| {
            let t = b.use_var(t);
            b.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, t, 10)
        },
        |b| {
            let x = b.use_var(t);
            let x = b.ins().udiv_imm_u(x, 10);
            b.def_var(t, x);
            let y = b.use_var(k);
            let y = b.ins().iadd_imm_s(y, 1);
            b.def_var(k, y);
        },
    );
    let n = b.use_var(k);
    b.ins().call(chiffres, &[dst, v, n]);
    b.ins().return_(&[n]);
}

// ─── Écriture ─────────────────────────────────────────────────────────────

/// `Ecrivain` : position dans la destination.
struct Ecrivain {
    dst: ir::Value,
    n: Variable,
    naturel: ir::FuncRef,
    chiffres: ir::FuncRef,
}

impl Ecrivain {
    fn ici(&self, b: &mut FunctionBuilder) -> ir::Value {
        let n = b.use_var(self.n);
        b.ins().iadd(self.dst, n)
    }

    fn avancer(&self, b: &mut FunctionBuilder, k: ir::Value) {
        let n = b.use_var(self.n);
        let n = b.ins().iadd(n, k);
        b.def_var(self.n, n);
    }

    fn octets(&self, b: &mut FunctionBuilder, o: &[u8]) {
        let ici = self.ici(b);
        for (i, x) in o.iter().enumerate() {
            let x = b.ins().iconst(types::I32, i64::from(*x));
            b.ins().istore8(sans_faute(), x, ici, i as i32);
        }
        let k = c64(b, o.len() as i64);
        self.avancer(b, k);
    }

    fn octet(&self, b: &mut FunctionBuilder, o: u8) {
        self.octets(b, &[o]);
    }

    fn entier(&self, b: &mut FunctionBuilder, v: ir::Value) {
        let ici = self.ici(b);
        let appel = b.ins().call(self.naturel, &[ici, v]);
        let k = b.inst_results(appel)[0];
        self.avancer(b, k);
    }

    fn chiffres(&self, b: &mut FunctionBuilder, v: ir::Value, k: ir::Value) {
        let ici = self.ici(b);
        b.ins().call(self.chiffres, &[ici, v, k]);
        self.avancer(b, k);
    }

    fn signe(&self, b: &mut FunctionBuilder, negatif: ir::Value) {
        si(b, negatif, |b| self.octet(b, b'-'));
    }

    fn rendre(&self, b: &mut FunctionBuilder) {
        let n = b.use_var(self.n);
        rendre(b, n);
    }

    /// `grand_entier(m, q)` : m × 2^q en base 10⁹.
    fn grand_entier(&self, b: &mut FunctionBuilder, m: ir::Value, q: ir::Value) {
        let zone = b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, 8 * TRANCHES, 3));
        let tranches = b.ins().stack_addr(types::I64, zone, 0);
        let tranche = |b: &mut FunctionBuilder, i: ir::Value| {
            let decalage = b.ins().ishl_imm_s(i, 3);
            b.ins().iadd(tranches, decalage)
        };
        let t0 = b.ins().urem_imm_u(m, MILLIARD);
        let t1 = b.ins().udiv_imm_u(m, MILLIARD);
        b.ins().store(sans_faute(), t0, tranches, 0);
        b.ins().store(sans_faute(), t1, tranches, 8);
        let t1_nul = b.ins().icmp_imm_s(IntCC::Equal, t1, 0);
        let (un, deux) = (c64(b, 1), c64(b, 2));
        let n0 = b.ins().select(t1_nul, un, deux);
        let n = var(b, types::I64, n0);
        let q = var(b, types::I64, q);
        tant_que(
            b,
            |b| {
                let q = b.use_var(q);
                b.ins().icmp_imm_s(IntCC::SignedGreaterThan, q, 0)
            },
            |b| {
                // Une tranche (< 2³⁰) fois 2²⁹, plus la retenue : moins de 2⁶⁰.
                let reste = b.use_var(q);
                let plafond = c64(b, 29);
                let grand = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, reste, 29);
                let s = b.ins().select(grand, plafond, reste);
                let reste = b.ins().isub(reste, s);
                b.def_var(q, reste);
                let zero = c64(b, 0);
                let retenue = var(b, types::I64, zero);
                let i = var(b, types::I64, zero);
                tant_que(
                    b,
                    |b| {
                        let (i, n) = (b.use_var(i), b.use_var(n));
                        b.ins().icmp(IntCC::SignedLessThan, i, n)
                    },
                    |b| {
                        let x = b.use_var(i);
                        let ou = tranche(b, x);
                        let t = b.ins().load(types::I64, sans_faute(), ou, 0);
                        let decale = b.ins().ishl(t, s);
                        let r = b.use_var(retenue);
                        let v = b.ins().iadd(decale, r);
                        let bas = b.ins().urem_imm_u(v, MILLIARD);
                        b.ins().store(sans_faute(), bas, ou, 0);
                        let haut = b.ins().udiv_imm_u(v, MILLIARD);
                        b.def_var(retenue, haut);
                        let x = b.ins().iadd_imm_s(x, 1);
                        b.def_var(i, x);
                    },
                );
                tant_que(
                    b,
                    |b| {
                        let r = b.use_var(retenue);
                        b.ins().icmp_imm_s(IntCC::NotEqual, r, 0)
                    },
                    |b| {
                        let r = b.use_var(retenue);
                        let k = b.use_var(n);
                        let ou = tranche(b, k);
                        let bas = b.ins().urem_imm_u(r, MILLIARD);
                        b.ins().store(sans_faute(), bas, ou, 0);
                        let haut = b.ins().udiv_imm_u(r, MILLIARD);
                        b.def_var(retenue, haut);
                        let k = b.ins().iadd_imm_s(k, 1);
                        b.def_var(n, k);
                    },
                );
            },
        );
        let k = b.use_var(n);
        let dernier = b.ins().iadd_imm_s(k, -1);
        let ou = tranche(b, dernier);
        let t = b.ins().load(types::I64, sans_faute(), ou, 0);
        self.entier(b, t);
        let i = var(b, types::I64, dernier);
        tant_que(
            b,
            |b| {
                let i = b.use_var(i);
                b.ins().icmp_imm_s(IntCC::SignedGreaterThan, i, 0)
            },
            |b| {
                let x = b.use_var(i);
                let x = b.ins().iadd_imm_s(x, -1);
                b.def_var(i, x);
                let ou = tranche(b, x);
                let t = b.ins().load(types::I64, sans_faute(), ou, 0);
                let neuf = c64(b, 9);
                self.chiffres(b, t, neuf);
            },
        );
    }
}

/// `fari_reel(destination, bits) -> n` : `ecrire` de `fari_commun::reel`.
pub fn reel(b: &mut FunctionBuilder, p: &[ir::Value], naturel: ir::FuncRef, chiffres: ir::FuncRef) {
    let (dst, bits) = (p[0], p[1]);
    let zero = c64(b, 0);
    let e = Ecrivain { dst, n: var(b, types::I64, zero), naturel, chiffres };
    let signe = b.ins().ushr_imm_u(bits, 63);
    let negatif = b.ins().icmp_imm_s(IntCC::NotEqual, signe, 0);
    let exposant = b.ins().ushr_imm_u(bits, 52);
    let exposant = b.ins().band_imm_u(exposant, 0x7ff);
    let fraction = b.ins().band_imm_u(bits, (1i64 << 52) - 1);

    let special = b.ins().icmp_imm_s(IntCC::Equal, exposant, 0x7ff);
    si(b, special, |b| {
        let nan = b.ins().icmp_imm_s(IntCC::NotEqual, fraction, 0);
        si_sinon(
            b,
            nan,
            |b| e.octets(b, b"NaN"),
            |b| {
                e.signe(b, negatif);
                e.octets(b, "∞".as_bytes());
            },
        );
        e.rendre(b);
    });

    // Valeur exacte : m × 2^q, m entier de 53 bits au plus.
    let sous_normal = b.ins().icmp_imm_s(IntCC::Equal, exposant, 0);
    let implicite = b.ins().bor_imm_u(fraction, 1i64 << 52);
    let m = b.ins().select(sous_normal, fraction, implicite);
    let moins_1074 = c64(b, -1074);
    let biais = b.ins().iadd_imm_s(exposant, -1075);
    let q = b.ins().select(sous_normal, moins_1074, biais);

    // Réel entier (zéro compris) : tous ses chiffres, puis « .0 ».
    let oppose = b.ins().ineg(q);
    let un = c64(b, 1);
    let masque = b.ins().ishl(un, oppose);
    let masque = b.ins().iadd_imm_s(masque, -1);
    let bas = b.ins().band(m, masque);
    let bas_nul = b.ins().icmp_imm_s(IntCC::Equal, bas, 0);
    let court = b.ins().icmp_imm_s(IntCC::SignedLessThan, oppose, 64);
    let divisible = b.ins().band(court, bas_nul);
    let m_nul = b.ins().icmp_imm_s(IntCC::Equal, m, 0);
    let q_positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, q, 0);
    let entier_exact = b.ins().bor(m_nul, q_positif);
    let entier_exact = b.ins().bor(entier_exact, divisible);
    si(b, entier_exact, |b| {
        e.signe(b, negatif);
        si_sinon(
            b,
            m_nul,
            |b| e.octet(b, b'0'),
            |b| {
                let q_negatif = b.ins().icmp_imm_s(IntCC::SignedLessThan, q, 0);
                si_sinon(
                    b,
                    q_negatif,
                    |b| {
                        let v = b.ins().ushr(m, oppose);
                        e.entier(b, v);
                    },
                    |b| {
                        let petit = b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, q, 11);
                        si_sinon(
                            b,
                            petit,
                            |b| {
                                let v = b.ins().ishl(m, q);
                                e.entier(b, v);
                            },
                            |b| e.grand_entier(b, m, q),
                        );
                    },
                );
            },
        );
        e.octets(b, b".0");
        e.rendre(b);
    });

    // Réel non entier : p ≥ 1 chiffres binaires après la virgule.
    let p = oppose;
    let p_court = b.ins().icmp_imm_s(IntCC::SignedLessThan, p, 64);
    let ent_court = b.ins().ushr(m, p);
    let ent0 = b.ins().select(p_court, ent_court, zero);
    let masque_p = b.ins().ishl(un, p);
    let masque_p = b.ins().iadd_imm_s(masque_p, -1);
    let frac_court = b.ins().band(m, masque_p);
    let frac = b.ins().select(p_court, frac_court, m);
    let ent = var(b, types::I64, ent0);

    // Arrondi exact à 10 décimales, égalité vers le pair :
    // d = arrondi(frac × 10¹⁰ / 2^p) ; au-delà de p = 88, il vaut 0.
    let d = var(b, types::I64, zero);
    let calculable = b.ins().icmp_imm_s(IntCC::SignedLessThan, p, 88);
    si(b, calculable, |b| {
        let frac128 = b.ins().uextend(types::I128, frac);
        let dix10 = c128(b, DIX_PUISSANCE_10 as u64);
        let produit = b.ins().imul(frac128, dix10);
        let quotient = b.ins().ushr(produit, p);
        let quotient = b.ins().ireduce(types::I64, quotient);
        let un128 = c128(b, 1);
        let echelle = b.ins().ishl(un128, p);
        let masque = b.ins().isub(echelle, un128);
        let reste = b.ins().band(produit, masque);
        let p_moins_1 = b.ins().iadd_imm_s(p, -1);
        let moitie = b.ins().ishl(un128, p_moins_1);
        let au_dessus = b.ins().icmp(IntCC::UnsignedGreaterThan, reste, moitie);
        let egal = b.ins().icmp(IntCC::Equal, reste, moitie);
        let impair = b.ins().band_imm_u(quotient, 1);
        let impair = b.ins().icmp_imm_s(IntCC::NotEqual, impair, 0);
        let pair_vers_haut = b.ins().band(egal, impair);
        let haut = b.ins().bor(au_dessus, pair_vers_haut);
        let plus = un_si(b, haut);
        let v = b.ins().iadd(quotient, plus);
        b.def_var(d, v);
    });
    let dv = b.use_var(d);
    let deborde = b.ins().icmp_imm_s(IntCC::Equal, dv, DIX_PUISSANCE_10);
    si(b, deborde, |b| {
        let x = b.use_var(ent);
        let x = b.ins().iadd_imm_s(x, 1);
        b.def_var(ent, x);
        let zero = c64(b, 0);
        b.def_var(d, zero);
    });
    // Nombre de décimales après le retrait des zéros de fin.
    let dix = c64(b, 10);
    let decimales = var(b, types::I64, dix);
    tant_que(
        b,
        |b| {
            let (k, v) = (b.use_var(decimales), b.use_var(d));
            let reste = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, k, 0);
            let r = b.ins().urem_imm_u(v, 10);
            let multiple = b.ins().icmp_imm_s(IntCC::Equal, r, 0);
            b.ins().band(reste, multiple)
        },
        |b| {
            let v = b.use_var(d);
            let v = b.ins().udiv_imm_u(v, 10);
            b.def_var(d, v);
            let k = b.use_var(decimales);
            let k = b.ins().iadd_imm_s(k, -1);
            b.def_var(decimales, k);
        },
    );

    let k = b.use_var(decimales);
    let aucune = b.ins().icmp_imm_s(IntCC::Equal, k, 0);
    si(b, aucune, |b| {
        // « 0 » et « -0 » s'affichent « 0.0 » ; un entier reçoit « .0 ».
        let x = b.use_var(ent);
        let nul = b.ins().icmp_imm_s(IntCC::Equal, x, 0);
        si_sinon(
            b,
            nul,
            |b| e.octets(b, b"0.0"),
            |b| {
                e.signe(b, negatif);
                e.entier(b, x);
                e.octets(b, b".0");
            },
        );
        e.rendre(b);
    });

    // L'écriture la plus courte, si elle a moins de décimales
    // (`plus_courte` : unités de 2^-(p+2)).
    let max = b.use_var(decimales);
    let assez = b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, max, 2);
    let p_petit = b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, p, 60);
    let cherchable = b.ins().band(assez, p_petit);
    si(b, cherchable, |b| {
        let frac128 = b.ins().uextend(types::I128, frac);
        let x = b.ins().ishl_imm_s(frac128, 2);
        let debut_puissance = b.ins().icmp_imm_s(IntCC::Equal, m, 1i64 << 52);
        let (un64, deux64) = (c64(b, 1), c64(b, 2));
        let moins = b.ins().select(debut_puissance, un64, deux64);
        let moins = b.ins().uextend(types::I128, moins);
        let plus = c128(b, 2);
        let pair = b.ins().band_imm_u(m, 1);
        let inclus = b.ins().icmp_imm_s(IntCC::Equal, pair, 0);
        let p2 = b.ins().iadd_imm_s(p, 2);
        let un128 = c128(b, 1);
        let echelle = b.ins().ishl(un128, p2);
        let masque = b.ins().isub(echelle, un128);
        let puissance = var(b, types::I128, un128);
        let k = var(b, types::I64, un64);
        let zero = c64(b, 0);
        let trouve = var(b, types::I64, zero);
        tant_que(
            b,
            |b| {
                let (kv, t) = (b.use_var(k), b.use_var(trouve));
                let encore = b.ins().icmp(IntCC::SignedLessThan, kv, max);
                let pas_trouve = b.ins().icmp_imm_s(IntCC::Equal, t, 0);
                b.ins().band(encore, pas_trouve)
            },
            |b| {
                let pu = b.use_var(puissance);
                let dix = c128(b, 10);
                let pu = b.ins().imul(pu, dix);
                b.def_var(puissance, pu);
                let a = b.ins().imul(x, pu);
                let c = b.ins().ushr(a, p2);
                let c = b.ins().ireduce(types::I64, c);
                let r = b.ins().band(a, masque);
                let mm = b.ins().imul(moins, pu);
                let pp = b.ins().imul(plus, pu);
                let bas_large = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, r, mm);
                let bas_strict = b.ins().icmp(IntCC::UnsignedLessThan, r, mm);
                let bas = b.ins().select(inclus, bas_large, bas_strict);
                let ecart = b.ins().isub(echelle, r);
                let haut_large = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, ecart, pp);
                let haut_strict = b.ins().icmp(IntCC::UnsignedLessThan, ecart, pp);
                let haut = b.ins().select(inclus, haut_large, haut_strict);
                let proche = b.ins().bor(bas, haut);
                si(b, proche, |b| {
                    // Vers le haut si seul le haut convient, ou à égale
                    // distance ou plus près du haut.
                    let deux_r = b.ins().ishl_imm_s(r, 1);
                    let moitie_passee = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, deux_r, echelle);
                    let pas_bas = b.ins().bxor_imm_u(bas, 1);
                    let choix = b.ins().bor(pas_bas, moitie_passee);
                    let monter = b.ins().band(haut, choix);
                    let plus = un_si(b, monter);
                    let c = b.ins().iadd(c, plus);
                    b.def_var(d, c);
                    let kv = b.use_var(k);
                    b.def_var(decimales, kv);
                    let un = c64(b, 1);
                    b.def_var(trouve, un);
                });
                let kv = b.use_var(k);
                let kv = b.ins().iadd_imm_s(kv, 1);
                b.def_var(k, kv);
            },
        );
    });
    e.signe(b, negatif);
    let x = b.use_var(ent);
    e.entier(b, x);
    e.octet(b, b'.');
    let (dv, k) = (b.use_var(d), b.use_var(decimales));
    e.chiffres(b, dv, k);
    let n = b.use_var(e.n);
    b.ins().return_(&[n]);
}
