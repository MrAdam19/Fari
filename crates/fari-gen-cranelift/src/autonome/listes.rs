//! Listes sans runtime (niveau 4) : `liste[T]` d'entiers, de réels, de
//! booléens ou de textes, produites par Cranelift comme le reste du soutien.
//!
//! # Blocs
//!
//! Une liste est un bloc de 16 octets de l'allocateur des textes :
//! `{compte, 16, longueur, éléments}`. `éléments` est l'adresse d'un second
//! bloc (0 si la liste n'en a jamais eu besoin) qui contient les éléments,
//! 8 octets chacun : un entier, les bits d'un réel, 0 ou 1, ou l'adresse d'un
//! texte (une référence que la liste possède). La taille de ce bloc donne sa
//! capacité ; quand il est plein, il est remplacé par un bloc deux fois plus
//! grand. L'adresse de la liste ne change donc jamais : toutes ses copies
//! voient ses changements, comme dans l'interpréteur.
//!
//! Au niveau 4, une liste ne contient pas de liste : il n'y a pas de cycle,
//! le comptage des références suffit.

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, MemFlagsData, Signature};
use cranelift_frontend::FunctionBuilder;
use cranelift_module::{FuncId, Linkage, Module};

use super::textes::{self, Textes};
use super::{Generateur, Ligne, Outils, Soutiens, CHIFFRES_MAX};
use crate::MEM;
use fari_ir as fir;

/// Champs d'une liste, et début des éléments dans leur bloc.
pub(crate) const LONGUEUR: i32 = 16;
pub(crate) const ELEMENTS: i32 = 24;
pub(crate) const DONNEES: i32 = 16;
/// Nombre d'éléments le plus grand : au-delà, la mémoire est réputée
/// épuisée (2⁵⁹ éléments, 2⁶² octets).
const ELEMENTS_MAX: i64 = 1 << 59;

/// Comparaisons d'un élément et d'une valeur (`in`) ou de deux éléments
/// (`=`), selon les types, comme `Value::egal`.
pub(crate) mod egalite {
    /// Deux mots entiers (entier, booléen 0 ou 1).
    pub const ENTIERS: i64 = 0;
    /// Deux réels.
    pub const REELS: i64 = 1;
    /// Un entier (à gauche, mis en réel) et un réel.
    pub const ENTIER_REEL: i64 = 2;
    /// Un réel et un entier (à droite, mis en réel).
    pub const REEL_ENTIER: i64 = 3;
    /// Deux textes (octet par octet).
    pub const TEXTES: i64 = 4;
    /// Types jamais égaux : seules deux listes vides le sont.
    pub const JAMAIS: i64 = 5;
}

/// Comparaison de deux éléments ou valeurs de types `a` et `b` (`None` :
/// jamais égaux), comme `Value::egal`.
pub(crate) fn mode_egalite(a: fir::Type, b: fir::Type) -> Option<i64> {
    use fir::Type::{Bool, Entier, Reel, Texte};
    Some(match (a, b) {
        (Entier | Bool, Entier | Bool) => egalite::ENTIERS,
        (Reel, Reel) => egalite::REELS,
        (Entier, Reel) => egalite::ENTIER_REEL,
        (Reel, Entier) => egalite::REEL_ENTIER,
        (Texte, Texte) => egalite::TEXTES,
        _ => return None,
    })
}

/// Fonctions de soutien des listes dont le programme a besoin.
#[derive(Clone, Copy, Default)]
pub(super) struct Besoins {
    /// Listes d'entiers, de réels ou de booléens ; listes de textes.
    nombres: bool,
    textes: bool,
    ajouter: bool,
    inserer: bool,
    retirer: bool,
    vider: bool,
    copier: bool,
    concatener: bool,
    repeter: bool,
    tranche: bool,
    trouver: bool,
    egales: bool,
    en_texte: [bool; 4],
}

/// Rang d'un type d'éléments (dans `Listes::en_texte`).
pub(crate) fn rang(e: fir::Element) -> usize {
    match e {
        fir::Element::Entier => 0,
        fir::Element::Reel => 1,
        fir::Element::Bool => 2,
        fir::Element::Texte => 3,
    }
}

/// Le programme a-t-il des listes ? Ce dont elles ont besoin.
pub(super) fn besoins(m: &fir::Module) -> Option<Besoins> {
    use fir::Instr as I;
    let mut r = Besoins::default();
    for t in m.globales.iter().chain(m.fonctions.iter().flat_map(|f| f.locaux.iter())) {
        match t {
            fir::Type::Liste(fir::Element::Texte) => r.textes = true,
            fir::Type::Liste(_) => r.nombres = true,
            _ => {}
        }
    }
    if !r.nombres && !r.textes {
        return None;
    }
    for f in &m.fonctions {
        for i in f.blocs.iter().flat_map(|b| &b.instrs) {
            match i {
                I::AjouterListe { .. } => r.ajouter = true,
                I::InsererListe { .. } => {
                    r.ajouter = true;
                    r.inserer = true;
                }
                I::RetirerListe { .. } => r.retirer = true,
                I::ViderListe { .. } => r.vider = true,
                I::CopierListe { .. } => r.copier = true,
                I::ConcatenerListes { .. } => r.concatener = true,
                I::RepeterListe { .. } => r.repeter = true,
                I::TrancheListe { .. } => r.tranche = true,
                I::ContientListe { .. } => r.trouver = true,
                I::ListesEgales { .. } => r.egales = true,
                I::ListeEnTexte { liste, .. } => {
                    if let fir::Type::Liste(e) = f.type_de(*liste) {
                        r.en_texte[rang(e)] = true;
                    }
                }
                _ => {}
            }
        }
    }
    Some(r)
}

/// Le programme écrit-il une liste de réels ?
pub(super) fn ecrit_des_reels(m: &fir::Module) -> bool {
    m.fonctions.iter().any(|f| {
        f.blocs.iter().flat_map(|b| &b.instrs).any(|i| {
            matches!(i, fir::Instr::ListeEnTexte { liste, .. } if f.type_de(*liste) == fir::Type::Liste(fir::Element::Reel))
        })
    })
}

/// Fonctions de soutien des listes.
#[derive(Clone)]
pub(crate) struct Listes {
    /// `fari_liste_neuve(ctx, n) -> l` : longueur et capacité `n`, les
    /// éléments à écrire.
    pub neuve: FuncId,
    /// `fari_relacher_liste(ctx, l)` (listes d'entiers, de réels ou de
    /// booléens) et `fari_relacher_liste_textes(ctx, l)` : une référence de
    /// moins ; à zéro, la liste est libérée (et ses textes relâchés).
    pub relacher: Option<FuncId>,
    pub relacher_textes: Option<FuncId>,
    liberer: Option<FuncId>,
    liberer_textes: Option<FuncId>,
    /// `fari_liste_agrandir(ctx, l, besoin)` : une capacité d'au moins
    /// `besoin` éléments.
    agrandir: Option<FuncId>,
    /// `fari_liste_ajouter(ctx, l, mot)`.
    pub ajouter: Option<FuncId>,
    /// `fari_liste_inserer(ctx, l, indice, mot)`.
    pub inserer: Option<FuncId>,
    /// `fari_liste_retirer(ctx, l, position) -> mot` (position dans les
    /// bornes, à partir de 0).
    pub retirer: Option<FuncId>,
    /// `fari_liste_vider(ctx, l, textes)`.
    pub vider: Option<FuncId>,
    /// `fari_liste_copier(ctx, l, textes) -> l`.
    pub copier: Option<FuncId>,
    /// `fari_listes_concatener(ctx, a, b, textes) -> l`.
    pub concatener: Option<FuncId>,
    /// `fari_liste_repeter(ctx, l, n, textes) -> l`.
    pub repeter: Option<FuncId>,
    /// `fari_liste_tranche(ctx, l, debut, fin, pas, bornes, textes) -> l`.
    pub tranche: Option<FuncId>,
    /// `fari_liste_contient(ctx, l, mot, mode) -> 0 ou 1` (voir [`egalite`]).
    pub trouver: Option<FuncId>,
    /// `fari_listes_egales(ctx, a, b, mode) -> 0 ou 1`.
    pub egales: Option<FuncId>,
    /// `fari_liste_texte_<type>(ctx, l) -> t` : la liste écrite comme
    /// `dist` l'écrit (par [`rang`] du type des éléments).
    pub en_texte: [Option<FuncId>; 4],
}

pub(super) fn declarer(g: &mut Generateur, r: Besoins) -> Result<Listes, String> {
    let mut declarer = |nom: &str, n: usize, rend: bool| -> Result<FuncId, String> {
        let mut s: Signature = g.module.make_signature();
        s.params.extend((0..n).map(|_| AbiParam::new(types::I64)));
        if rend {
            s.returns.push(AbiParam::new(types::I64));
        }
        g.module.declare_function(nom, Linkage::Local, &s).map_err(|e| format!("{nom} : {e}"))
    };
    let mut si = |oui: bool, nom: &str, n: usize, rend: bool| -> Result<Option<FuncId>, String> {
        if oui { declarer(nom, n, rend).map(Some) } else { Ok(None) }
    };
    let neuve = si(true, "fari_liste_neuve", 2, true)?.expect("toujours");
    let relacher = si(r.nombres, "fari_relacher_liste", 2, false)?;
    let relacher_textes = si(r.textes, "fari_relacher_liste_textes", 2, false)?;
    let liberer = si(r.nombres, "fari_liberer_liste", 2, false)?;
    let liberer_textes = si(r.textes, "fari_liberer_liste_textes", 2, false)?;
    let agrandir = si(r.ajouter || r.inserer, "fari_liste_agrandir", 3, false)?;
    let ajouter = si(r.ajouter, "fari_liste_ajouter", 3, false)?;
    let inserer = si(r.inserer, "fari_liste_inserer", 4, false)?;
    let retirer = si(r.retirer, "fari_liste_retirer", 3, true)?;
    let vider = si(r.vider, "fari_liste_vider", 3, false)?;
    let copier = si(r.copier, "fari_liste_copier", 3, true)?;
    let concatener = si(r.concatener, "fari_listes_concatener", 4, true)?;
    let repeter = si(r.repeter, "fari_liste_repeter", 4, true)?;
    let tranche = si(r.tranche, "fari_liste_tranche", 7, true)?;
    let trouver = si(r.trouver, "fari_liste_contient", 4, true)?;
    let egales = si(r.egales, "fari_listes_egales", 4, true)?;
    let noms = ["fari_liste_texte_entiers", "fari_liste_texte_reels", "fari_liste_texte_booleens", "fari_liste_texte_textes"];
    let mut en_texte = [None; 4];
    for (k, nom) in noms.iter().enumerate() {
        en_texte[k] = si(r.en_texte[k], nom, 2, true)?;
    }
    Ok(Listes {
        neuve,
        relacher,
        relacher_textes,
        liberer,
        liberer_textes,
        agrandir,
        ajouter,
        inserer,
        retirer,
        vider,
        copier,
        concatener,
        repeter,
        tranche,
        trouver,
        egales,
        en_texte,
    })
}

pub(super) fn definir(s: &mut Soutiens, t: &Textes, l: &Listes) -> Result<(), String> {
    s.fonction(l.neuve, |b, p, o| neuve(b, p, o, t))?;
    for (relacher, liberer, textes) in [(l.relacher, l.liberer, false), (l.relacher_textes, l.liberer_textes, true)] {
        if let (Some(relacher), Some(liberer)) = (relacher, liberer) {
            s.fonction(liberer, |b, p, o| liberer_liste(b, p, o, t, textes))?;
            s.fonction(relacher, |b, p, o| textes::retenir(b, p, o, t, true, liberer))?;
        }
    }
    if let Some(f) = l.agrandir {
        s.fonction(f, |b, p, o| agrandir(b, p, o, t))?;
    }
    if let Some(f) = l.ajouter {
        s.fonction(f, |b, p, o| ajouter(b, p, o, l))?;
    }
    if let Some(f) = l.inserer {
        s.fonction(f, |b, p, o| inserer(b, p, o, l))?;
    }
    if let Some(f) = l.retirer {
        s.fonction(f, |b, p, _| retirer(b, p))?;
    }
    if let Some(f) = l.vider {
        s.fonction(f, |b, p, o| vider(b, p, o, t))?;
    }
    if let Some(f) = l.copier {
        s.fonction(f, |b, p, o| copier(b, p, o, t, l))?;
    }
    if let Some(f) = l.concatener {
        s.fonction(f, |b, p, o| concatener(b, p, o, t, l))?;
    }
    if let Some(f) = l.repeter {
        s.fonction(f, |b, p, o| repeter(b, p, o, t, l))?;
    }
    if let Some(f) = l.tranche {
        s.fonction(f, |b, p, o| tranche(b, p, o, t, l))?;
    }
    if let Some(f) = l.trouver {
        s.fonction(f, |b, p, o| trouver(b, p, o, t))?;
    }
    if let Some(f) = l.egales {
        s.fonction(f, |b, p, o| egales(b, p, o, t))?;
    }
    for (k, f) in l.en_texte.iter().enumerate() {
        if let Some(f) = f {
            s.fonction(*f, |b, p, o| en_texte(b, p, o, t, k))?;
        }
    }
    Ok(())
}

fn arg(v: ir::Value) -> ir::BlockArg {
    ir::BlockArg::Value(v)
}

/// Adresse de l'élément `k` (à partir de 0) dans le bloc d'éléments `e`.
fn place(b: &mut FunctionBuilder, e: ir::Value, k: ir::Value) -> ir::Value {
    let d = b.ins().ishl_imm_u(k, 3);
    let a = b.ins().iadd(e, d);
    b.ins().iadd_imm_s(a, i64::from(DONNEES))
}

/// Pour `k` de `debut` à `fin` (exclue, sans signe) : `corps(b, o, k)`.
fn pour(
    b: &mut FunctionBuilder,
    o: &mut Outils,
    debut: ir::Value,
    fin: ir::Value,
    mut corps: impl FnMut(&mut FunctionBuilder, &mut Outils, ir::Value),
) {
    let (tete, dedans, apres) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, types::I64);
    b.ins().jump(tete, &[arg(debut)]);
    b.switch_to_block(tete);
    let k = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, fin);
    b.ins().brif(reste, dedans, &[], apres, &[]);
    b.switch_to_block(dedans);
    corps(b, o, k);
    let suivant = b.ins().iadd_imm_s(k, 1);
    b.ins().jump(tete, &[arg(suivant)]);
    b.switch_to_block(apres);
}

/// Une référence de plus sur chacun des `n` premiers textes du bloc `e`.
fn retenir_tous(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes, ctx: ir::Value, e: ir::Value, n: ir::Value) {
    let zero = b.ins().iconst(types::I64, 0);
    pour(b, o, zero, n, |b, o, k| {
        let a = place(b, e, k);
        let x = b.ins().load(types::I64, MEM, a, 0);
        o.appeler(b, t.retenir, &[ctx, x]);
    });
}

/// Si `textes` (non nul) : une référence de plus sur chacun des `n`
/// premiers textes du bloc `e`.
fn retenir_si(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes, ctx: ir::Value, textes: ir::Value, e: ir::Value, n: ir::Value) {
    let (oui, suite) = (b.create_block(), b.create_block());
    b.ins().brif(textes, oui, &[], suite, &[]);
    b.switch_to_block(oui);
    retenir_tous(b, o, t, ctx, e, n);
    b.ins().jump(suite, &[]);
    b.switch_to_block(suite);
}

/// Mémoire épuisée pour une taille impossible (le message de Rust, sa
/// taille étant celle d'une liste qui ne peut pas exister).
fn trop_grande(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes) {
    let n = b.ins().iconst(types::I64, i64::MAX);
    o.appeler(b, t.epuisee, &[n]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
}

/// `fari_liste_neuve(ctx, n) -> l` : longueur `n`, et un bloc de `n`
/// éléments (aucun pour une liste vide).
fn neuve(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, n) = (p[0], p[1]);
    let i64_ = types::I64;
    let seize = b.ins().iconst(i64_, 16);
    let l = o.appeler(b, t.allouer, &[ctx, seize])[0];
    b.ins().store(MEM, n, l, LONGUEUR);
    let (vide, plein, possible, impossible, fin) = (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(fin, i64_);
    b.ins().brif(n, plein, &[], vide, &[]);
    b.switch_to_block(vide);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(fin, &[arg(zero)]);
    b.switch_to_block(plein);
    let trop = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, n, ELEMENTS_MAX);
    b.ins().brif(trop, impossible, &[], possible, &[]);
    b.switch_to_block(impossible);
    trop_grande(b, o, t);
    b.switch_to_block(possible);
    let octets = b.ins().ishl_imm_u(n, 3);
    let e = o.appeler(b, t.allouer, &[ctx, octets])[0];
    b.ins().jump(fin, &[arg(e)]);
    b.switch_to_block(fin);
    let e = b.block_params(fin)[0];
    b.ins().store(MEM, e, l, ELEMENTS);
    b.ins().return_(&[l]);
}

/// `fari_liberer_liste(ctx, l)` (avec `textes` : `fari_liberer_liste_textes`) :
/// le compte de la liste est tombé à zéro.
fn liberer_liste(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, textes: bool) {
    let (ctx, l) = (p[0], p[1]);
    let e = b.ins().load(types::I64, MEM, l, ELEMENTS);
    let (avec, fin) = (b.create_block(), b.create_block());
    b.ins().brif(e, avec, &[], fin, &[]);
    b.switch_to_block(avec);
    if textes {
        let n = b.ins().load(types::I64, MEM, l, LONGUEUR);
        let zero = b.ins().iconst(types::I64, 0);
        pour(b, o, zero, n, |b, o, k| {
            let a = place(b, e, k);
            let x = b.ins().load(types::I64, MEM, a, 0);
            o.appeler(b, t.relacher, &[ctx, x]);
        });
    }
    o.appeler(b, t.liberer, &[ctx, e]);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    o.appeler(b, t.liberer, &[ctx, l]);
    b.ins().return_(&[]);
}

/// `fari_liste_agrandir(ctx, l, besoin)` : un bloc d'éléments neuf, de
/// capacité au moins `besoin`, double de l'ancienne et 4 au moins ; les
/// éléments y sont déplacés.
fn agrandir(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, l, besoin) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let e = b.ins().load(i64_, MEM, l, ELEMENTS);
    let n = b.ins().load(i64_, MEM, l, LONGUEUR);
    let (avec, sans, calcul, possible, impossible, deplacer, poser) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(calcul, i64_);
    b.ins().brif(e, avec, &[], sans, &[]);
    b.switch_to_block(avec);
    let octets = b.ins().load(i64_, MEM, e, 8);
    let cap = b.ins().ushr_imm_u(octets, 3);
    b.ins().jump(calcul, &[arg(cap)]);
    b.switch_to_block(sans);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(calcul, &[arg(zero)]);
    b.switch_to_block(calcul);
    let cap = b.block_params(calcul)[0];
    let double = b.ins().ishl_imm_u(cap, 1);
    let quatre = b.ins().iconst(i64_, 4);
    let c = b.ins().umax(besoin, double);
    let c = b.ins().umax(c, quatre);
    let trop = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, c, ELEMENTS_MAX);
    b.ins().brif(trop, impossible, &[], possible, &[]);
    b.switch_to_block(impossible);
    trop_grande(b, o, t);
    b.switch_to_block(possible);
    let octets = b.ins().ishl_imm_u(c, 3);
    let neuf = o.appeler(b, t.allouer, &[ctx, octets])[0];
    b.ins().brif(e, deplacer, &[], poser, &[]);
    b.switch_to_block(deplacer);
    let vers = b.ins().iadd_imm_s(neuf, i64::from(DONNEES));
    let depuis = b.ins().iadd_imm_s(e, i64::from(DONNEES));
    let taille = b.ins().ishl_imm_u(n, 3);
    let f = o.s.copier;
    o.appeler(b, f, &[vers, depuis, taille]);
    o.appeler(b, t.liberer, &[ctx, e]);
    b.ins().jump(poser, &[]);
    b.switch_to_block(poser);
    b.ins().store(MEM, neuf, l, ELEMENTS);
    b.ins().return_(&[]);
}

/// Bloc d'éléments de `l` (longueur `n`) avec une place pour un de plus.
fn place_libre(b: &mut FunctionBuilder, o: &mut Outils, agrandir: FuncId, ctx: ir::Value, l: ir::Value, n: ir::Value) -> ir::Value {
    let i64_ = types::I64;
    let e = b.ins().load(i64_, MEM, l, ELEMENTS);
    let (lire, grandir, pret) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(pret, i64_);
    b.ins().brif(e, lire, &[], grandir, &[]);
    b.switch_to_block(lire);
    let octets = b.ins().load(i64_, MEM, e, 8);
    let cap = b.ins().ushr_imm_u(octets, 3);
    let plein = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, n, cap);
    b.ins().brif(plein, grandir, &[], pret, &[arg(e)]);
    b.switch_to_block(grandir);
    let besoin = b.ins().iadd_imm_s(n, 1);
    o.appeler(b, agrandir, &[ctx, l, besoin]);
    let e2 = b.ins().load(i64_, MEM, l, ELEMENTS);
    b.ins().jump(pret, &[arg(e2)]);
    b.switch_to_block(pret);
    b.block_params(pret)[0]
}

/// `fari_liste_ajouter(ctx, l, mot)`.
fn ajouter(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, l: &Listes) {
    let (ctx, q, mot) = (p[0], p[1], p[2]);
    let n = b.ins().load(types::I64, MEM, q, LONGUEUR);
    let e = place_libre(b, o, l.agrandir.expect("agrandir déclarée"), ctx, q, n);
    let a = place(b, e, n);
    b.ins().store(MEM, mot, a, 0);
    let n1 = b.ins().iadd_imm_s(n, 1);
    b.ins().store(MEM, n1, q, LONGUEUR);
    b.ins().return_(&[]);
}

/// `fari_liste_inserer(ctx, l, indice, mot)`, comme l'interpréteur : à la
/// place `indice - 1` (au moins 0), à la fin au-delà.
fn inserer(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, l: &Listes) {
    let (ctx, q, indice, mot) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let pos = b.ins().iadd_imm_s(indice, -1);
    let zero = b.ins().iconst(i64_, 0);
    let pos = b.ins().smax(pos, zero);
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let (a_la_fin, milieu) = (b.create_block(), b.create_block());
    let au_dela = b.ins().icmp(IntCC::SignedGreaterThanOrEqual, pos, n);
    b.ins().brif(au_dela, a_la_fin, &[], milieu, &[]);
    b.switch_to_block(a_la_fin);
    let f = l.ajouter.expect("ajouter déclarée");
    o.appeler(b, f, &[ctx, q, mot]);
    b.ins().return_(&[]);
    b.switch_to_block(milieu);
    let e = place_libre(b, o, l.agrandir.expect("agrandir déclarée"), ctx, q, n);
    // Les éléments de `pos` à la fin, décalés d'une place (depuis la fin).
    let (tete, decaler, poser) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    b.ins().jump(tete, &[arg(n)]);
    b.switch_to_block(tete);
    let k = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::SignedGreaterThan, k, pos);
    b.ins().brif(reste, decaler, &[], poser, &[]);
    b.switch_to_block(decaler);
    let avant = b.ins().iadd_imm_s(k, -1);
    let a = place(b, e, avant);
    let x = b.ins().load(i64_, MEM, a, 0);
    b.ins().store(MEM, x, a, 8);
    b.ins().jump(tete, &[arg(avant)]);
    b.switch_to_block(poser);
    let a = place(b, e, pos);
    b.ins().store(MEM, mot, a, 0);
    let n1 = b.ins().iadd_imm_s(n, 1);
    b.ins().store(MEM, n1, q, LONGUEUR);
    b.ins().return_(&[]);
}

/// `fari_liste_retirer(ctx, l, position) -> mot` : l'élément (sa référence,
/// pour un texte, passe à l'appelant), les suivants avancés d'une place.
fn retirer(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (q, pos) = (p[1], p[2]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let a = place(b, e, pos);
    let mot = b.ins().load(i64_, MEM, a, 0);
    let dernier = b.ins().iadd_imm_s(n, -1);
    let (tete, avancer, fin) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    b.ins().jump(tete, &[arg(pos)]);
    b.switch_to_block(tete);
    let k = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, dernier);
    b.ins().brif(reste, avancer, &[], fin, &[]);
    b.switch_to_block(avancer);
    let a = place(b, e, k);
    let x = b.ins().load(i64_, MEM, a, 8);
    b.ins().store(MEM, x, a, 0);
    let suivant = b.ins().iadd_imm_s(k, 1);
    b.ins().jump(tete, &[arg(suivant)]);
    b.switch_to_block(fin);
    b.ins().store(MEM, dernier, q, LONGUEUR);
    b.ins().return_(&[mot]);
}

/// `fari_liste_vider(ctx, l, textes)` : longueur 0 (le bloc d'éléments est
/// gardé, comme `Vec::clear`) ; ses textes relâchés.
fn vider(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, q, textes) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let (relacher, fin) = (b.create_block(), b.create_block());
    b.ins().brif(textes, relacher, &[], fin, &[]);
    b.switch_to_block(relacher);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    // Longueur 0 d'abord : la liste est déjà vide quand ses textes partent.
    let zero = b.ins().iconst(i64_, 0);
    b.ins().store(MEM, zero, q, LONGUEUR);
    pour(b, o, zero, n, |b, o, k| {
        let a = place(b, e, k);
        let x = b.ins().load(i64_, MEM, a, 0);
        o.appeler(b, t.relacher, &[ctx, x]);
    });
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().store(MEM, zero, q, LONGUEUR);
    b.ins().return_(&[]);
}

/// Copie `n` éléments (mots) de `depuis` (bloc d'éléments) vers `vers`
/// (bloc d'éléments, à la place `decalage`).
fn copier_mots(b: &mut FunctionBuilder, o: &mut Outils, vers: ir::Value, decalage: ir::Value, depuis: ir::Value, n: ir::Value) {
    let v = place(b, vers, decalage);
    let d = b.ins().iadd_imm_s(depuis, i64::from(DONNEES));
    let taille = b.ins().ishl_imm_u(n, 3);
    let f = o.s.copier;
    o.appeler(b, f, &[v, d, taille]);
}

/// `fari_liste_copier(ctx, l, textes) -> l` : une liste neuve, mêmes
/// éléments.
fn copier(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes) {
    let (ctx, q, textes) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let r = o.appeler(b, l.neuve, &[ctx, n])[0];
    let (remplir, fin) = (b.create_block(), b.create_block());
    b.ins().brif(n, remplir, &[], fin, &[]);
    b.switch_to_block(remplir);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let er = b.ins().load(i64_, MEM, r, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    copier_mots(b, o, er, zero, e, n);
    retenir_si(b, o, t, ctx, textes, er, n);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[r]);
}

/// `fari_listes_concatener(ctx, a, b, textes) -> l` : une liste neuve.
fn concatener(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes) {
    let (ctx, x, y, textes) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let nx = b.ins().load(i64_, MEM, x, LONGUEUR);
    let ny = b.ins().load(i64_, MEM, y, LONGUEUR);
    let n = b.ins().iadd(nx, ny);
    let r = o.appeler(b, l.neuve, &[ctx, n])[0];
    let (remplir, fin) = (b.create_block(), b.create_block());
    b.ins().brif(n, remplir, &[], fin, &[]);
    b.switch_to_block(remplir);
    let er = b.ins().load(i64_, MEM, r, ELEMENTS);
    // Un bloc absent (liste vide) : 0 octet copié, rien n'est lu.
    let ex = b.ins().load(i64_, MEM, x, ELEMENTS);
    let ey = b.ins().load(i64_, MEM, y, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    copier_mots(b, o, er, zero, ex, nx);
    copier_mots(b, o, er, nx, ey, ny);
    retenir_si(b, o, t, ctx, textes, er, n);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[r]);
}

/// `fari_liste_repeter(ctx, l, k, textes) -> l` : une liste neuve, vide pour
/// `k <= 0`.
fn repeter(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes) {
    let (ctx, q, k, textes) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let rien = b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, k, 0);
    let vide_l = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
    let vide = b.ins().bor(rien, vide_l);
    let (rendre_vide, calcul, possible, impossible) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(vide, rendre_vide, &[], calcul, &[]);
    b.switch_to_block(rendre_vide);
    let zero = b.ins().iconst(i64_, 0);
    let r = o.appeler(b, l.neuve, &[ctx, zero])[0];
    b.ins().return_(&[r]);
    b.switch_to_block(calcul);
    let haut = b.ins().umulhi(n, k);
    let total = b.ins().imul(n, k);
    let deborde = b.ins().icmp_imm_s(IntCC::NotEqual, haut, 0);
    let trop = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, total, ELEMENTS_MAX);
    let impossible_c = b.ins().bor(deborde, trop);
    b.ins().brif(impossible_c, impossible, &[], possible, &[]);
    b.switch_to_block(impossible);
    trop_grande(b, o, t);
    b.switch_to_block(possible);
    let r = o.appeler(b, l.neuve, &[ctx, total])[0];
    let er = b.ins().load(i64_, MEM, r, ELEMENTS);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    copier_mots(b, o, er, zero, e, n);
    // Puis ce qui est déjà écrit, recopié à la suite (doublé à chaque tour).
    let (tete, corps, fin) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    b.ins().jump(tete, &[arg(n)]);
    b.switch_to_block(tete);
    let fait = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, fait, total);
    b.ins().brif(reste, corps, &[], fin, &[]);
    b.switch_to_block(corps);
    let manque = b.ins().isub(total, fait);
    let m = b.ins().umin(fait, manque);
    copier_mots(b, o, er, fait, er, m);
    let fait = b.ins().iadd(fait, m);
    b.ins().jump(tete, &[arg(fait)]);
    b.switch_to_block(fin);
    retenir_si(b, o, t, ctx, textes, er, total);
    b.ins().return_(&[r]);
}

/// `fari_liste_tranche(ctx, l, debut, fin, pas, bornes, textes) -> l` :
/// comme `fari_commun::tranche::indices` (bornes à partir de 1, fin
/// comprise, négatives depuis la fin ; `pas` non nul ; `bornes` : 1 si le
/// début est donné, 2 si la fin l'est) ; une liste neuve.
fn tranche(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes) {
    let (ctx, q, debut, fin, pas, bornes, textes) = (p[0], p[1], p[2], p[3], p[4], p[5], p[6]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let zero = b.ins().iconst(i64_, 0);
    // Premier élément : (d - 1).max(0) ou (n + d).max(0), 0 sans début ; au
    // plus n.
    let d_positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, debut, 0);
    let a = b.ins().iadd_imm_s(debut, -1);
    let a = b.ins().smax(a, zero);
    let c = b.ins().iadd(n, debut);
    let c = b.ins().smax(c, zero);
    let si = b.ins().select(d_positif, a, c);
    let avec_debut = b.ins().band_imm_u(bornes, 1);
    let si = b.ins().select(avec_debut, si, zero);
    let si = b.ins().smin(si, n);
    // Fin exclue : f.min(n) ou (n + f + 1).max(0), n sans fin.
    let f_positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, fin, 0);
    let a = b.ins().smin(fin, n);
    let c = b.ins().iadd(n, fin);
    let c = b.ins().iadd_imm_s(c, 1);
    let c = b.ins().smax(c, zero);
    let ei = b.ins().select(f_positif, a, c);
    let avec_fin = b.ins().band_imm_u(bornes, 2);
    let ei = b.ins().select(avec_fin, ei, n);
    let (rendre_vide, quelque_chose) = (b.create_block(), b.create_block());
    let rien = b.ins().icmp(IntCC::SignedGreaterThanOrEqual, si, ei);
    b.ins().brif(rien, rendre_vide, &[], quelque_chose, &[]);
    b.switch_to_block(rendre_vide);
    let r = o.appeler(b, l.neuve, &[ctx, zero])[0];
    b.ins().return_(&[r]);
    b.switch_to_block(quelque_chose);
    // |pas| sans signe (2⁶³ pour i64::MIN) ; ⌈(ei - si) / |pas|⌉ éléments,
    // depuis si (pas positif) ou ei - 1.
    let positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, pas, 0);
    let oppose = b.ins().ineg(pas);
    let k = b.ins().select(positif, pas, oppose);
    let d = b.ins().isub(ei, si);
    let d1 = b.ins().iadd_imm_s(d, -1);
    let quotient = b.ins().udiv(d1, k);
    let compte = b.ins().iadd_imm_s(quotient, 1);
    let dernier = b.ins().iadd_imm_s(ei, -1);
    let depart = b.ins().select(positif, si, dernier);
    let r = o.appeler(b, l.neuve, &[ctx, compte])[0];
    let er = b.ins().load(i64_, MEM, r, ELEMENTS);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let (tete, corps, apres) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    b.append_block_param(tete, i64_);
    b.ins().jump(tete, &[arg(zero), arg(depart)]);
    b.switch_to_block(tete);
    let (j, pos) = (b.block_params(tete)[0], b.block_params(tete)[1]);
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, j, compte);
    b.ins().brif(reste, corps, &[], apres, &[]);
    b.switch_to_block(corps);
    let a = place(b, e, pos);
    let x = b.ins().load(i64_, MEM, a, 0);
    let ar = place(b, er, j);
    b.ins().store(MEM, x, ar, 0);
    let j1 = b.ins().iadd_imm_s(j, 1);
    let pos1 = b.ins().iadd(pos, pas);
    b.ins().jump(tete, &[arg(j1), arg(pos1)]);
    b.switch_to_block(apres);
    retenir_si(b, o, t, ctx, textes, er, compte);
    b.ins().return_(&[r]);
}

/// Deux mots égaux selon `mode` ([`egalite`], sauf `JAMAIS`) : un booléen.
fn mots_egaux(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes, mode: i64, x: ir::Value, y: ir::Value) -> ir::Value {
    let f64_ = types::F64;
    let reel = |b: &mut FunctionBuilder, v: ir::Value| b.ins().bitcast(f64_, MemFlagsData::new(), v);
    match mode {
        egalite::ENTIERS => b.ins().icmp(IntCC::Equal, x, y),
        egalite::REELS => {
            let (a, c) = (reel(b, x), reel(b, y));
            b.ins().fcmp(FloatCC::Equal, a, c)
        }
        egalite::ENTIER_REEL => {
            let a = b.ins().fcvt_from_sint(f64_, x);
            let c = reel(b, y);
            b.ins().fcmp(FloatCC::Equal, a, c)
        }
        egalite::REEL_ENTIER => {
            let a = reel(b, x);
            let c = b.ins().fcvt_from_sint(f64_, y);
            b.ins().fcmp(FloatCC::Equal, a, c)
        }
        _ => {
            // Deux textes : le même, ou les mêmes octets.
            let (meme, autre, fin) = (b.create_block(), b.create_block(), b.create_block());
            b.append_block_param(fin, types::I8);
            let identique = b.ins().icmp(IntCC::Equal, x, y);
            b.ins().brif(identique, meme, &[], autre, &[]);
            b.switch_to_block(meme);
            let oui = b.ins().iconst(types::I8, 1);
            b.ins().jump(fin, &[arg(oui)]);
            b.switch_to_block(autre);
            let ordre = o.appeler(b, t.comparer, &[x, y])[0];
            let egal = b.ins().icmp_imm_s(IntCC::Equal, ordre, 0);
            b.ins().jump(fin, &[arg(egal)]);
            b.switch_to_block(fin);
            b.block_params(fin)[0]
        }
    }
}

/// Aiguille sur `mode` (un des modes de [`egalite`] sauf `JAMAIS`) :
/// `corps(b, o, mode)` dans un bloc par mode.
fn selon_mode(b: &mut FunctionBuilder, o: &mut Outils, mode: ir::Value, mut corps: impl FnMut(&mut FunctionBuilder, &mut Outils, i64)) {
    let modes = [egalite::ENTIERS, egalite::REELS, egalite::ENTIER_REEL, egalite::REEL_ENTIER, egalite::TEXTES];
    for (k, m) in modes.iter().enumerate() {
        if k + 1 == modes.len() {
            corps(b, o, *m);
            return;
        }
        let (ici, suivant) = (b.create_block(), b.create_block());
        let egal = b.ins().icmp_imm_s(IntCC::Equal, mode, *m);
        b.ins().brif(egal, ici, &[], suivant, &[]);
        b.switch_to_block(ici);
        corps(b, o, *m);
        b.switch_to_block(suivant);
    }
}

/// `fari_liste_contient(ctx, l, mot, mode) -> 0 ou 1`.
fn trouver(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (q, mot, mode) = (p[1], p[2], p[3]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let (chercher, absent) = (b.create_block(), b.create_block());
    b.ins().brif(n, chercher, &[], absent, &[]);
    b.switch_to_block(chercher);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    selon_mode(b, o, mode, |b, o, m| {
        let (tete, corps, trouve) = (b.create_block(), b.create_block(), b.create_block());
        b.append_block_param(tete, i64_);
        let zero = b.ins().iconst(i64_, 0);
        b.ins().jump(tete, &[arg(zero)]);
        b.switch_to_block(tete);
        let k = b.block_params(tete)[0];
        let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, n);
        b.ins().brif(reste, corps, &[], absent, &[]);
        b.switch_to_block(corps);
        let a = place(b, e, k);
        let x = b.ins().load(i64_, MEM, a, 0);
        let egal = mots_egaux(b, o, t, m, x, mot);
        let suivant = b.ins().iadd_imm_s(k, 1);
        b.ins().brif(egal, trouve, &[], tete, &[arg(suivant)]);
        b.switch_to_block(trouve);
        let un = b.ins().iconst(i64_, 1);
        b.ins().return_(&[un]);
    });
    b.switch_to_block(absent);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_listes_egales(ctx, a, b, mode) -> 0 ou 1` : la même liste, ou les
/// mêmes longueurs et des éléments égaux deux à deux.
fn egales(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (x, y, mode) = (p[1], p[2], p[3]);
    let i64_ = types::I64;
    let (oui, non, longueurs, comparer, elements) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let meme = b.ins().icmp(IntCC::Equal, x, y);
    b.ins().brif(meme, oui, &[], longueurs, &[]);
    b.switch_to_block(longueurs);
    let nx = b.ins().load(i64_, MEM, x, LONGUEUR);
    let ny = b.ins().load(i64_, MEM, y, LONGUEUR);
    let differentes = b.ins().icmp(IntCC::NotEqual, nx, ny);
    b.ins().brif(differentes, non, &[], comparer, &[]);
    b.switch_to_block(comparer);
    // Deux listes vides sont égales, quels que soient leurs types.
    let jamais = b.ins().icmp_imm_s(IntCC::Equal, mode, egalite::JAMAIS);
    let vides = b.ins().icmp_imm_s(IntCC::Equal, nx, 0);
    let (selon_vides, suite) = (b.create_block(), b.create_block());
    b.ins().brif(vides, oui, &[], selon_vides, &[]);
    b.switch_to_block(selon_vides);
    b.ins().brif(jamais, non, &[], suite, &[]);
    b.switch_to_block(suite);
    b.ins().jump(elements, &[]);
    b.switch_to_block(elements);
    let ex = b.ins().load(i64_, MEM, x, ELEMENTS);
    let ey = b.ins().load(i64_, MEM, y, ELEMENTS);
    selon_mode(b, o, mode, |b, o, m| {
        let (tete, corps) = (b.create_block(), b.create_block());
        b.append_block_param(tete, i64_);
        let zero = b.ins().iconst(i64_, 0);
        b.ins().jump(tete, &[arg(zero)]);
        b.switch_to_block(tete);
        let k = b.block_params(tete)[0];
        let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, nx);
        b.ins().brif(reste, corps, &[], oui, &[]);
        b.switch_to_block(corps);
        let ax = place(b, ex, k);
        let ay = place(b, ey, k);
        let u = b.ins().load(i64_, MEM, ax, 0);
        let v = b.ins().load(i64_, MEM, ay, 0);
        let egal = mots_egaux(b, o, t, m, u, v);
        let suivant = b.ins().iadd_imm_s(k, 1);
        b.ins().brif(egal, tete, &[arg(suivant)], non, &[]);
    });
    b.switch_to_block(oui);
    let un = b.ins().iconst(i64_, 1);
    b.ins().return_(&[un]);
    b.switch_to_block(non);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// Écrit les octets `octets` à la suite de la ligne.
fn poser(b: &mut FunctionBuilder, ligne: &Ligne, octets: &[u8]) {
    let drapeaux = MemFlagsData::new().with_notrap();
    let pos = b.use_var(ligne.pos);
    for (i, o) in octets.iter().enumerate() {
        let c = b.ins().iconst(types::I32, i64::from(*o));
        b.ins().istore8(drapeaux, c, pos, i as i32);
    }
    let suite = b.ins().iadd_imm_s(pos, octets.len() as i64);
    b.def_var(ligne.pos, suite);
}

/// `fari_liste_texte_<type>(ctx, l) -> t` : `[a, b, …]`, chaque élément
/// écrit comme par `dist` dans une liste (un texte entre guillemets, ses
/// `"` précédés de `\`). Les nombres et les booléens sont écrits dans un
/// bloc de la plus grande taille possible, puis copiés dans un texte de
/// leur taille ; les textes, mesurés d'abord, directement dans le leur.
fn en_texte(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, rang_type: usize) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let drapeaux = MemFlagsData::new().with_notrap();
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    let textes = rang_type == rang(fir::Element::Texte);
    let zone = if textes {
        // Taille exacte : crochets, séparateurs, et pour chaque texte ses
        // guillemets, ses octets et une barre par « " ».
        let taille = b.declare_var(i64_);
        b.def_var(taille, zero);
        pour(b, o, zero, n, |b, o, k| {
            let a = place(b, e, k);
            let x = b.ins().load(i64_, MEM, a, 0);
            let l = b.ins().load(i64_, MEM, x, 8);
            let s = b.use_var(taille);
            let s = b.ins().iadd(s, l);
            let s = b.ins().iadd_imm_s(s, 4);
            b.def_var(taille, s);
            let z = b.ins().iconst(i64_, 0);
            pour(b, o, z, l, |b, _, i| {
                let ou = b.ins().iadd(x, i);
                let c = b.ins().uload8(types::I32, drapeaux, ou, 16);
                let guillemet = b.ins().icmp_imm_s(IntCC::Equal, c, i64::from(b'"'));
                let plus = b.ins().uextend(i64_, guillemet);
                let s = b.use_var(taille);
                let s = b.ins().iadd(s, plus);
                b.def_var(taille, s);
            });
        });
        // Sans séparateur après le dernier (n ≥ 1) ; « [] » pour aucun.
        let s = b.use_var(taille);
        let vide = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
        let moins = b.ins().iadd_imm_s(s, -2);
        let s = b.ins().select(vide, zero, moins);
        let total = b.ins().iadd_imm_s(s, 2);
        o.appeler(b, t.allouer, &[ctx, total])[0]
    } else {
        let largeur = match rang_type {
            0 => CHIFFRES_MAX as i64,
            1 => crate::affichage_reel::TAILLE_REEL as i64,
            _ => 4,
        } + 2;
        let m = b.ins().imul_imm_s(n, largeur);
        let total = b.ins().iadd_imm_s(m, 2);
        o.appeler(b, t.allouer, &[ctx, total])[0]
    };
    let debut = b.ins().iadd_imm_s(zone, 16);
    let ligne = Ligne::nouvelle(b, debut);
    poser(b, &ligne, b"[");
    pour(b, o, zero, n, |b, o, k| {
        let (separer, element) = (b.create_block(), b.create_block());
        b.ins().brif(k, separer, &[], element, &[]);
        b.switch_to_block(separer);
        poser(b, &ligne, b", ");
        b.ins().jump(element, &[]);
        b.switch_to_block(element);
        let a = place(b, e, k);
        let x = b.ins().load(i64_, MEM, a, 0);
        match rang_type {
            0 => ligne.entier(b, o, x),
            1 => ligne.reel(b, o, x, false),
            2 => {
                let (vrai, faux, suite) = (b.create_block(), b.create_block(), b.create_block());
                b.ins().brif(x, vrai, &[], faux, &[]);
                b.switch_to_block(vrai);
                poser(b, &ligne, b"vrai");
                b.ins().jump(suite, &[]);
                b.switch_to_block(faux);
                poser(b, &ligne, b"faux");
                b.ins().jump(suite, &[]);
                b.switch_to_block(suite);
            }
            _ => {
                poser(b, &ligne, b"\"");
                let l = b.ins().load(i64_, MEM, x, 8);
                let z = b.ins().iconst(i64_, 0);
                pour(b, o, z, l, |b, _, i| {
                    let ou = b.ins().iadd(x, i);
                    let c = b.ins().uload8(types::I32, drapeaux, ou, 16);
                    let guillemet = b.ins().icmp_imm_s(IntCC::Equal, c, i64::from(b'"'));
                    let (barre, octet) = (b.create_block(), b.create_block());
                    b.ins().brif(guillemet, barre, &[], octet, &[]);
                    b.switch_to_block(barre);
                    poser(b, &ligne, b"\\");
                    b.ins().jump(octet, &[]);
                    b.switch_to_block(octet);
                    let pos = b.use_var(ligne.pos);
                    b.ins().istore8(drapeaux, c, pos, 0);
                    let suite = b.ins().iadd_imm_s(pos, 1);
                    b.def_var(ligne.pos, suite);
                });
                poser(b, &ligne, b"\"");
            }
        }
    });
    poser(b, &ligne, b"]");
    if textes {
        b.ins().return_(&[zone]);
        return;
    }
    // Copié dans un texte de sa taille ; le bloc de travail est libéré.
    let taille = ligne.longueur(b);
    let r = o.appeler(b, t.allouer, &[ctx, taille])[0];
    let vers = b.ins().iadd_imm_s(r, 16);
    let f = o.s.copier;
    o.appeler(b, f, &[vers, debut, taille]);
    o.appeler(b, t.liberer, &[ctx, zone]);
    b.ins().return_(&[r]);
}
