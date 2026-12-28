//! Textes sans runtime (niveau 4) : allocateur, comptage des références et
//! opérations, produits par Cranelift comme le reste du soutien. Seulement
//! si le programme a des textes (un local, un paramètre, un résultat ou une
//! variable globale `Texte`).
//!
//! # Blocs
//!
//! Un texte est un bloc `{compte, longueur}` suivi de ses octets UTF-8 :
//! l'en-tête des textes de la runtime. Un texte écrit dans le programme est
//! une constante immortelle (bit de poids fort du compte), jamais comptée
//! ni libérée.
//!
//! # Allocateur
//!
//! - Un bloc de 64 Kio au plus (en-tête compris) prend la plus petite
//!   classe qui le contient (32, 64, …, 65 536 octets). Libéré, il va dans
//!   la liste de sa classe, d'où il sera repris ; ces blocs ne sont jamais
//!   rendus au système. Une classe vide coupe un bloc dans la réserve en
//!   cours (1 Mio, demandée au système quand elle ne suffit plus).
//! - Un plus grand bloc a ses propres pages, rendues au système dès qu'il
//!   est libéré.
//! - Les pages viennent de `mmap` (Linux) ou de `VirtualAlloc` (Windows).
//!   S'il n'y en a plus : le message de Rust (« memory allocation of N
//!   bytes failed », N étant la longueur du texte demandé) et l'arrêt du
//!   programme, comme le socle ; une répétition d'une taille impossible
//!   donne la panique de Rust (« capacity overflow »), aussi.
//!
//! # Mode instrumenté (tests)
//!
//! Les blocs vivants et leurs octets sont comptés ; un bloc libéré reçoit
//! un compte empoisonné, ses octets sont effacés, et il n'est jamais
//! réutilisé : le retenir ou le relâcher ensuite est une double libération,
//! signalée aussitôt (code 99). À la fin du programme, après la libération
//! des variables globales, un bloc encore vivant est une fuite (code 98).

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, MemFlagsData, Signature};
use cranelift_frontend::FunctionBuilder;
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module};

use super::{avorter_linux, Generateur, Ligne, Outils, Soutiens, CHIFFRES_MAX, DEBORDEMENT_DEBUT};
use crate::MEM;

/// Vérifications du mode instrumenté (réservé aux tests).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Instrumentation {
    /// Programme ordinaire.
    #[default]
    Aucune,
    /// Fuites et doubles libérations vérifiées.
    Verifiee,
    /// Comme `Verifiee`, avec une fuite voulue (aucun texte n'est jamais
    /// libéré) : pour vérifier que la fuite est vue.
    FuiteVoulue,
    /// Comme `Verifiee`, avec une double libération voulue (retenir ne
    /// compte rien) : pour vérifier qu'elle est vue.
    DoubleVoulue,
    /// Comme `Verifiee`, avec la même empreinte pour toutes les clés des
    /// dictionnaires : toutes entrent en collision.
    Collisions,
}

impl Instrumentation {
    pub fn active(self) -> bool {
        self != Instrumentation::Aucune
    }
}

/// Plus petit bloc (en-tête compris).
const PLUS_PETIT: i64 = 32;
/// Nombre de classes de petits blocs : 32 octets à 64 Kio.
const CLASSES: i32 = 12;
/// Plus grand des petits blocs.
const GRAND: i64 = 64 << 10;
/// Réserve découpée en petits blocs.
const RESERVE: i64 = 1 << 20;
const PAGE: i64 = 4096;
/// État de l'allocateur dans le contexte, à partir de `Textes::base` : la
/// tête de la liste de chaque classe, la réserve en cours (début libre,
/// fin), puis, en mode instrumenté, les blocs vivants et leurs octets.
const LISTES: i32 = 0;
const COURANT: i32 = 8 * CLASSES;
const FIN: i32 = COURANT + 8;
const VIVANTS: i32 = FIN + 8;
const OCTETS: i32 = VIVANTS + 8;
pub(super) const TAILLE_ETAT: usize = OCTETS as usize + 8;
/// Compte d'un bloc libéré, en mode instrumenté (bit de poids fort nul :
/// pas immortel).
const POISON: i64 = 0x5EAD_F4EE_DEAD_F4EE;
/// Octet des textes libérés, en mode instrumenté.
const EFFACE: i64 = 0xDD;
pub const CODE_FUITE: i64 = 98;
pub const CODE_DOUBLE: i64 = 99;
/// Windows : code de sortie d'un arrêt anormal du socle (`abort` de Rust,
/// `__fastfail`) : STATUS_STACK_BUFFER_OVERRUN.
pub const ABANDON_WINDOWS: u32 = 0xC000_0409;

const MEMOIRE_DEBUT: &str = "memory allocation of ";
const MEMOIRE_FIN: &str = " bytes failed\n";
const NOTE: &str = "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
const PANIQUE: &str = ") panicked at ";
const CAPACITE: &str = ":\ncapacity overflow\n";
const FUITE_DEBUT: &str = "fari (instrumenté) : fuite de mémoire : ";
const FUITE_MILIEU: &str = " bloc(s) jamais libéré(s), ";
const FUITE_FIN: &str = " octet(s).\n";
const DOUBLE: &str = "fari (instrumenté) : double libération d'un bloc.\n";

/// Emplacements (fichier:ligne:colonne) de la panique « capacity overflow »
/// de Rust dans `str::repeat` : quand la taille ne tient pas dans un mot,
/// puis quand elle dépasse `isize::MAX`. Ceux de la bibliothèque du `fari`
/// qui compile : ceux de l'interpréteur et du socle.
#[derive(Clone, Debug)]
pub struct Emplacements {
    pub produit: String,
    pub capacite: String,
}

impl Default for Emplacements {
    fn default() -> Self {
        Emplacements { produit: "library/alloc/src/slice.rs".into(), capacite: "library/alloc/src/raw_vec/mod.rs".into() }
    }
}

/// Sous Windows, la bibliothèque de Rust écrit le chemin d'un fichier
/// après `library/<crate>` avec des barres obliques inverses.
pub fn emplacement_windows(e: &str) -> String {
    match e.find("library/") {
        Some(i) => {
            let reste = &e[i + "library/".len()..];
            let (krate, apres) = reste.split_once('/').unwrap_or((reste, ""));
            let apres = if apres.is_empty() { String::new() } else { format!("\\{}", apres.replace('/', "\\")) };
            format!("{}library/{krate}{apres}", &e[..i])
        }
        None => e.to_string(),
    }
}

/// Fonctions de soutien des textes.
#[derive(Clone)]
pub(crate) struct Textes {
    /// `fari_allouer(ctx, n) -> bloc` : compte 1, longueur `n`.
    pub allouer: FuncId,
    /// `fari_liberer(ctx, bloc)` : rend le bloc à l'allocateur.
    pub(super) liberer: FuncId,
    /// `fari_retenir(ctx, t)` : une référence de plus (rien pour 0 ou une
    /// constante).
    pub retenir: FuncId,
    /// `fari_relacher(ctx, t)` : une de moins ; libère le bloc à zéro.
    pub relacher: FuncId,
    /// `fari_concatener(ctx, a, b) -> t`.
    pub concatener: FuncId,
    /// `fari_repeter(ctx, t, n) -> t`.
    pub repeter: FuncId,
    /// `fari_comparer(a, b) -> -1, 0 ou 1`, octet par octet.
    pub comparer: FuncId,
    /// `fari_longueur(t) -> caractères`.
    pub longueur: FuncId,
    /// `fari_memoire_epuisee(n)` : le message de Rust, puis l'arrêt.
    pub(super) epuisee: FuncId,
    capacite: FuncId,
    avorter: FuncId,
    /// `fari_bilan(ctx)` : en mode instrumenté seulement, les fuites.
    pub bilan: Option<FuncId>,
    /// `fari_double_liberation()` : en mode instrumenté seulement.
    double: Option<FuncId>,
    /// `fari_texte_entier(ctx, n) -> t` : `n` en décimal, comme `dist`
    /// l'écrit (si le programme met des entiers en texte).
    pub depuis_entier: Option<FuncId>,
    /// `fari_texte_reel(ctx, bits) -> t` : le réel comme `dist` l'écrit.
    pub depuis_reel: Option<FuncId>,
    /// « vrai » et « faux » (constantes immortelles).
    pub booleens: Option<[DataId; 2]>,
    /// `fari_position(t, i) -> octet` : début du caractère `i` (à partir
    /// de 1, négatif depuis la fin), -1 hors bornes.
    pub position: Option<FuncId>,
    /// `fari_caractere(ctx, t, octet) -> t` : le caractère qui commence à
    /// cet octet, un texte neuf.
    pub caractere: Option<FuncId>,
    /// `fari_remplacer(ctx, t, octet, v) -> t` : le caractère qui commence à
    /// cet octet remplacé par le texte `v`.
    pub remplacer: Option<FuncId>,
    /// `fari_tranche(ctx, t, debut, fin, pas, bornes) -> t` (`bornes` : 1 si
    /// le début est donné, 2 si la fin l'est).
    pub tranche: Option<FuncId>,
    /// `fari_contient(t, motif) -> 0 ou 1`.
    pub contient: Option<FuncId>,
    /// Le texte vide (constante immortelle).
    vide: DataId,
    /// Début de l'état de l'allocateur dans le contexte.
    base: i32,
    pub mode: Instrumentation,
    /// Listes (seulement si le programme en a).
    pub listes: Option<super::listes::Listes>,
    /// Dictionnaires (seulement si le programme en a).
    pub dicts: Option<super::dicts::Dicts>,
}

/// Le programme a-t-il des textes, des listes ou des dictionnaires (qui en
/// emploient l'allocateur) ?
pub(super) fn utilise_des_textes(m: &fari_ir::Module) -> bool {
    m.globales.iter().chain(m.fonctions.iter().flat_map(|f| f.locaux.iter())).any(|t| t.compte())
}

/// Fonctions de soutien dont le programme a besoin, en plus de celles de
/// tous les programmes à textes : types des valeurs mises en texte
/// (`VersTexte`), index, tranches, `in`, parcours.
#[derive(Clone, Copy, Default)]
pub(super) struct Besoins {
    pub entier: bool,
    pub reel: bool,
    pub booleen: bool,
    pub position: bool,
    pub caractere: bool,
    pub remplacer: bool,
    pub tranche: bool,
    pub contient: bool,
}

pub(super) fn besoins(m: &fari_ir::Module) -> Besoins {
    use fari_ir::Instr as I;
    let mut r = Besoins::default();
    for f in &m.fonctions {
        for i in f.blocs.iter().flat_map(|b| &b.instrs) {
            match i {
                I::VersTexte { src, .. } => match f.type_de(*src) {
                    fari_ir::Type::Entier => r.entier = true,
                    fari_ir::Type::Reel => r.reel = true,
                    fari_ir::Type::Bool => r.booleen = true,
                    _ => {}
                },
                I::IndexTexte { .. } => {
                    r.position = true;
                    r.caractere = true;
                }
                I::CaractereA { .. } => r.caractere = true,
                I::RemplacerCaractere { .. } => {
                    r.position = true;
                    r.remplacer = true;
                }
                I::TrancheTexte { .. } => r.tranche = true,
                I::ContientTexte { .. } => r.contient = true,
                _ => {}
            }
        }
    }
    r
}

/// Texte constant immortel (en-tête de la runtime, puis les octets).
fn constante_immortelle(g: &mut Generateur, nom: &str, texte: &str) -> Result<DataId, String> {
    let id = g.module.declare_data(nom, Linkage::Local, false, false).map_err(|e| format!("{nom} : {e}"))?;
    let mut d = DataDescription::new();
    let mut octets = (fari_abi::IMMORTEL as u64).to_le_bytes().to_vec();
    octets.extend_from_slice(&(texte.len() as u64).to_le_bytes());
    octets.extend_from_slice(texte.as_bytes());
    d.define(octets.into_boxed_slice());
    d.set_align(8);
    g.module.define_data(id, &d).map_err(|e| format!("{nom} : {e}"))?;
    Ok(id)
}

pub(super) fn declarer(g: &mut Generateur, base: i32, mode: Instrumentation, mises: Besoins) -> Result<Textes, String> {
    let sig = |g: &Generateur, n: usize, rend: bool| {
        let mut s: Signature = g.module.make_signature();
        s.params.extend((0..n).map(|_| AbiParam::new(types::I64)));
        if rend {
            s.returns.push(AbiParam::new(types::I64));
        }
        s
    };
    let mut declarer = |nom: &str, n: usize, rend: bool| -> Result<FuncId, String> {
        let s = sig(g, n, rend);
        g.module.declare_function(nom, Linkage::Local, &s).map_err(|e| format!("{nom} : {e}"))
    };
    let allouer = declarer("fari_allouer", 2, true)?;
    let liberer = declarer("fari_liberer", 2, false)?;
    let retenir = declarer("fari_retenir", 2, false)?;
    let relacher = declarer("fari_relacher", 2, false)?;
    let concatener = declarer("fari_concatener", 3, true)?;
    let repeter = declarer("fari_repeter", 3, true)?;
    let comparer = declarer("fari_comparer", 2, true)?;
    let longueur = declarer("fari_longueur", 1, true)?;
    let epuisee = declarer("fari_memoire_epuisee", 1, false)?;
    let capacite = declarer("fari_capacite", 1, false)?;
    let avorter = declarer("fari_avorter", 0, false)?;
    let (bilan, double) = if mode.active() {
        (Some(declarer("fari_bilan", 1, false)?), Some(declarer("fari_double_liberation", 0, false)?))
    } else {
        (None, None)
    };
    let depuis_entier = if mises.entier { Some(declarer("fari_texte_entier", 2, true)?) } else { None };
    let depuis_reel = if mises.reel { Some(declarer("fari_texte_reel", 2, true)?) } else { None };
    let position = if mises.position { Some(declarer("fari_position", 2, true)?) } else { None };
    let caractere = if mises.caractere { Some(declarer("fari_caractere", 3, true)?) } else { None };
    let remplacer = if mises.remplacer { Some(declarer("fari_remplacer", 4, true)?) } else { None };
    let tranche = if mises.tranche { Some(declarer("fari_tranche", 6, true)?) } else { None };
    let contient = if mises.contient { Some(declarer("fari_contient", 2, true)?) } else { None };
    let listes = match super::listes::besoins(g.m) {
        Some(r) => Some(super::listes::declarer(g, r)?),
        None => None,
    };
    let dicts = match super::dicts::besoins(g.m) {
        Some(r) => Some(super::dicts::declarer(g, r)?),
        None => None,
    };
    let vide = constante_immortelle(g, "fari_texte_vide", "")?;
    let booleens = if mises.booleen {
        Some([constante_immortelle(g, "fari_texte_vrai", "vrai")?, constante_immortelle(g, "fari_texte_faux", "faux")?])
    } else {
        None
    };
    Ok(Textes {
        allouer,
        liberer,
        retenir,
        relacher,
        concatener,
        repeter,
        comparer,
        longueur,
        epuisee,
        capacite,
        avorter,
        bilan,
        double,
        depuis_entier,
        depuis_reel,
        booleens,
        position,
        caractere,
        remplacer,
        tranche,
        contient,
        vide,
        base,
        mode,
        listes,
        dicts,
    })
}

pub(super) fn definir(s: &mut Soutiens, t: &Textes, emplacements: &Emplacements) -> Result<(), String> {
    let windows = s.s.linux.is_none();
    let (produit, capacite) = if windows {
        (emplacement_windows(&emplacements.produit), emplacement_windows(&emplacements.capacite))
    } else {
        (emplacements.produit.clone(), emplacements.capacite.clone())
    };
    let c = |s: &mut Soutiens, texte: &str| s.constante(texte.as_bytes());
    let memoire = [c(s, MEMOIRE_DEBUT)?, c(s, MEMOIRE_FIN)?, c(s, NOTE)?];
    let panique = [c(s, DEBORDEMENT_DEBUT)?, c(s, PANIQUE)?, c(s, &produit)?, c(s, &capacite)?, c(s, CAPACITE)?, c(s, NOTE)?];
    let longueurs = [produit.len() as i64, capacite.len() as i64];
    s.fonction(t.allouer, |b, p, o| allouer(b, p, o, t))?;
    s.fonction(t.liberer, |b, p, o| liberer(b, p, o, t))?;
    s.fonction(t.retenir, |b, p, o| retenir(b, p, o, t, false, t.liberer))?;
    s.fonction(t.relacher, |b, p, o| retenir(b, p, o, t, true, t.liberer))?;
    s.fonction(t.concatener, |b, p, o| concatener(b, p, o, t))?;
    s.fonction(t.repeter, |b, p, o| repeter(b, p, o, t))?;
    s.fonction(t.comparer, |b, p, _| comparer(b, p))?;
    s.fonction(t.longueur, |b, p, _| longueur(b, p))?;
    if let Some(f) = t.depuis_entier {
        s.fonction(f, |b, p, o| {
            let zone = o.zone(b, CHIFFRES_MAX);
            let ecrire = o.s.entier;
            let n = o.appeler(b, ecrire, &[zone, p[1]])[0];
            nouveau_texte(b, o, t, p[0], zone, n);
        })?;
    }
    if let Some(f) = t.depuis_reel {
        s.fonction(f, |b, p, o| {
            let zone = o.zone(b, crate::affichage_reel::TAILLE_REEL);
            let ecrire = o.s.reel.as_ref().expect("affichage des réels déclaré").reel;
            let n = o.appeler(b, ecrire, &[zone, p[1]])[0];
            nouveau_texte(b, o, t, p[0], zone, n);
        })?;
    }
    if let Some(f) = t.position {
        s.fonction(f, |b, p, _| position(b, p))?;
    }
    if let Some(f) = t.caractere {
        s.fonction(f, |b, p, o| caractere(b, p, o, t))?;
    }
    if let Some(f) = t.remplacer {
        s.fonction(f, |b, p, o| remplacer(b, p, o, t))?;
    }
    if let Some(f) = t.tranche {
        s.fonction(f, |b, p, o| tranche(b, p, o, t))?;
    }
    if let Some(f) = t.contient {
        s.fonction(f, |b, p, _| contient(b, p))?;
    }
    if let Some(l) = &t.listes {
        super::listes::definir(s, t, l)?;
    }
    if let Some(d) = &t.dicts {
        super::dicts::definir(s, t, d)?;
    }
    s.fonction(t.epuisee, |b, p, o| memoire_epuisee(b, p, o, t, &memoire))?;
    s.fonction(t.capacite, |b, p, o| capacite_impossible(b, p, o, t, &panique, longueurs))?;
    s.fonction(t.avorter, |b, _, o| {
        if o.appels.is_some() {
            avorter_linux(b, o);
        } else {
            let code = b.ins().iconst(types::I32, i64::from(ABANDON_WINDOWS as i32));
            o.kernel32(b, "ExitProcess", &[types::I32], None, &[code]);
            b.ins().trap(ir::TrapCode::unwrap_user(1));
        }
    })?;
    if let (Some(f_bilan), Some(f_double)) = (t.bilan, t.double) {
        let fuite = [c(s, FUITE_DEBUT)?, c(s, FUITE_MILIEU)?, c(s, FUITE_FIN)?];
        let double = c(s, DOUBLE)?;
        s.fonction(f_bilan, |b, p, o| bilan(b, p, o, t, &fuite))?;
        s.fonction(f_double, |b, _, o| {
            let a = o.adresse(b, double);
            let n = b.ins().iconst(types::I64, DOUBLE.len() as i64);
            let deux = b.ins().iconst(types::I64, 2);
            let f = o.s.ecrire;
            o.appeler(b, f, &[deux, a, n]);
            o.sortir(b, CODE_DOUBLE);
        })?;
    }
    Ok(())
}

fn arg(v: ir::Value) -> ir::BlockArg {
    ir::BlockArg::Value(v)
}

/// Pages neuves (lecture et écriture) : leur adresse, et vrai en cas
/// d'échec.
fn pages(b: &mut FunctionBuilder, o: &mut Outils, taille: ir::Value) -> (ir::Value, ir::Value) {
    let (i32_, i64_) = (types::I32, types::I64);
    match o.appels {
        Some(a) => {
            let zero = b.ins().iconst(i64_, 0);
            let prot = b.ins().iconst(i64_, 3);
            // MAP_PRIVATE | MAP_ANONYMOUS, sans MAP_NORESERVE : une demande
            // démesurée échoue ici plutôt qu'à la première écriture.
            let drapeaux = b.ins().iconst(i64_, 0x22);
            let moins_un = b.ins().iconst(i64_, -1);
            let p = o.sys(b, a.mmap, &[zero, taille, prot, drapeaux, moins_un, zero]);
            let rate = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, p, -4096);
            (p, rate)
        }
        None => {
            let zero = b.ins().iconst(i64_, 0);
            // MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE.
            let genre = b.ins().iconst(i32_, 0x3000);
            let protection = b.ins().iconst(i32_, 4);
            let p = o.kernel32(b, "VirtualAlloc", &[i64_, i64_, i32_, i32_], Some(i64_), &[zero, taille, genre, protection]).expect("LPVOID");
            let rate = b.ins().icmp_imm_s(IntCC::Equal, p, 0);
            (p, rate)
        }
    }
}

/// Rend au système les pages d'un grand bloc.
fn rendre_pages(b: &mut FunctionBuilder, o: &mut Outils, p: ir::Value, taille: ir::Value) {
    match o.appels {
        Some(a) => {
            o.sys(b, a.munmap, &[p, taille]);
        }
        None => {
            let zero = b.ins().iconst(types::I64, 0);
            // MEM_RELEASE.
            let genre = b.ins().iconst(types::I32, 0x8000);
            o.kernel32(b, "VirtualFree", &[types::I64, types::I64, types::I32], Some(types::I32), &[p, zero, genre]);
        }
    }
}

/// Classe d'un petit bloc de `total` octets (en-tête compris) : son
/// numéro et sa taille.
fn classe(b: &mut FunctionBuilder, total: ir::Value) -> (ir::Value, ir::Value) {
    let min = b.ins().iconst(types::I64, PLUS_PETIT);
    let t = b.ins().umax(total, min);
    // ⌈log₂ t⌉ = 64 - clz(t - 1) ; la classe 0 est celle de 32 = 2⁵.
    let t1 = b.ins().iadd_imm_s(t, -1);
    let zeros = b.ins().clz(t1);
    let cinquante_neuf = b.ins().iconst(types::I64, 59);
    let c = b.ins().isub(cinquante_neuf, zeros);
    let trente_deux = b.ins().iconst(types::I64, PLUS_PETIT);
    let taille = b.ins().ishl(trente_deux, c);
    (c, taille)
}

/// Adresse de la tête de la liste de la classe `c`.
fn liste(b: &mut FunctionBuilder, ctx: ir::Value, c: ir::Value, t: &Textes) -> ir::Value {
    let decalage = b.ins().ishl_imm_u(c, 3);
    let base = b.ins().iadd_imm_s(ctx, i64::from(t.base + LISTES));
    b.ins().iadd(base, decalage)
}

/// Ajoute `v` au compteur d'instrumentation `champ`.
fn compter(b: &mut FunctionBuilder, ctx: ir::Value, t: &Textes, champ: i32, v: ir::Value) {
    let avant = b.ins().load(types::I64, MEM, ctx, t.base + champ);
    let apres = b.ins().iadd(avant, v);
    b.ins().store(MEM, apres, ctx, t.base + champ);
}

/// Taille arrondie aux pages.
fn en_pages(b: &mut FunctionBuilder, total: ir::Value) -> ir::Value {
    let plus = b.ins().iadd_imm_s(total, PAGE - 1);
    b.ins().band_imm_s(plus, !(PAGE - 1))
}

/// `fari_allouer(ctx, n) -> bloc` de `n` octets de texte, compte 1.
fn allouer(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, n) = (p[0], p[1]);
    let i64_ = types::I64;
    let total = b.ins().iadd_imm_s(n, 16);
    let (petit, grand, pret, epuisee) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(pret, i64_);
    let est_grand = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, total, GRAND);
    b.ins().brif(est_grand, grand, &[], petit, &[]);

    b.switch_to_block(petit);
    let (c, taille) = classe(b, total);
    let tete_liste = liste(b, ctx, c, t);
    let couper = b.create_block();
    if !t.mode.active() {
        // Un bloc libéré de la classe, s'il y en a.
        let reutiliser = b.create_block();
        let tete = b.ins().load(i64_, MEM, tete_liste, 0);
        b.ins().brif(tete, reutiliser, &[], couper, &[]);
        b.switch_to_block(reutiliser);
        let suivant = b.ins().load(i64_, MEM, tete, 0);
        b.ins().store(MEM, suivant, tete_liste, 0);
        b.ins().jump(pret, &[arg(tete)]);
    } else {
        // Instrumenté : un bloc libéré n'est jamais repris.
        b.ins().jump(couper, &[]);
    }
    b.switch_to_block(couper);
    let courant = b.ins().load(i64_, MEM, ctx, t.base + COURANT);
    let fin = b.ins().load(i64_, MEM, ctx, t.base + FIN);
    let reste = b.ins().isub(fin, courant);
    let assez = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, reste, taille);
    let (decouper, reserve, installer) = (b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(assez, decouper, &[], reserve, &[]);
    b.switch_to_block(decouper);
    let suite = b.ins().iadd(courant, taille);
    b.ins().store(MEM, suite, ctx, t.base + COURANT);
    b.ins().jump(pret, &[arg(courant)]);
    // Réserve neuve (le reste de l'ancienne est perdu : moins d'un bloc).
    b.switch_to_block(reserve);
    let r = b.ins().iconst(i64_, RESERVE);
    let (m, rate) = pages(b, o, r);
    b.ins().brif(rate, epuisee, &[], installer, &[]);
    b.switch_to_block(installer);
    let suite = b.ins().iadd(m, taille);
    b.ins().store(MEM, suite, ctx, t.base + COURANT);
    let fin = b.ins().iadd_imm_s(m, RESERVE);
    b.ins().store(MEM, fin, ctx, t.base + FIN);
    b.ins().jump(pret, &[arg(m)]);

    b.switch_to_block(grand);
    let arrondi = en_pages(b, total);
    let (m, rate) = pages(b, o, arrondi);
    b.ins().brif(rate, epuisee, &[], pret, &[arg(m)]);

    b.switch_to_block(epuisee);
    let f = t.epuisee;
    o.appeler(b, f, &[n]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));

    b.switch_to_block(pret);
    let q = b.block_params(pret)[0];
    let un = b.ins().iconst(i64_, 1);
    b.ins().store(MEM, un, q, 0);
    b.ins().store(MEM, n, q, 8);
    if t.mode.active() {
        compter(b, ctx, t, VIVANTS, un);
        compter(b, ctx, t, OCTETS, n);
    }
    b.ins().return_(&[q]);
}

/// `fari_liberer(ctx, bloc)`.
fn liberer(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, 8);
    if t.mode.active() {
        // Empoisonné, effacé, gardé de côté.
        let poison = b.ins().iconst(i64_, POISON);
        b.ins().store(MEM, poison, q, 0);
        let (boucle, corps, fin) = (b.create_block(), b.create_block(), b.create_block());
        b.append_block_param(boucle, i64_);
        let zero = b.ins().iconst(i64_, 0);
        b.ins().jump(boucle, &[arg(zero)]);
        b.switch_to_block(boucle);
        let i = b.block_params(boucle)[0];
        let reste = b.ins().icmp(IntCC::UnsignedLessThan, i, n);
        b.ins().brif(reste, corps, &[], fin, &[]);
        b.switch_to_block(corps);
        let ou = b.ins().iadd(q, i);
        let efface = b.ins().iconst(types::I32, EFFACE);
        b.ins().istore8(MEM, efface, ou, 16);
        let suivant = b.ins().iadd_imm_s(i, 1);
        b.ins().jump(boucle, &[arg(suivant)]);
        b.switch_to_block(fin);
        let moins_un = b.ins().iconst(i64_, -1);
        compter(b, ctx, t, VIVANTS, moins_un);
        let moins_n = b.ins().ineg(n);
        compter(b, ctx, t, OCTETS, moins_n);
        b.ins().return_(&[]);
        return;
    }
    let total = b.ins().iadd_imm_s(n, 16);
    let (petit, grand) = (b.create_block(), b.create_block());
    let est_grand = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, total, GRAND);
    b.ins().brif(est_grand, grand, &[], petit, &[]);
    b.switch_to_block(grand);
    let arrondi = en_pages(b, total);
    rendre_pages(b, o, q, arrondi);
    b.ins().return_(&[]);
    b.switch_to_block(petit);
    let (c, _) = classe(b, total);
    let tete_liste = liste(b, ctx, c, t);
    let tete = b.ins().load(i64_, MEM, tete_liste, 0);
    b.ins().store(MEM, tete, q, 0);
    b.ins().store(MEM, q, tete_liste, 0);
    b.ins().return_(&[]);
}

/// `fari_retenir(ctx, t)` ou, avec `relacher`, `fari_relacher(ctx, t)` :
/// rien pour 0 ou une constante. À zéro, `liberer(ctx, t)` (pour une liste :
/// ses éléments aussi).
pub(super) fn retenir(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, relacher: bool, liberer: FuncId) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let (lire, compter_ref, fin) = (b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(q, lire, &[], fin, &[]);
    b.switch_to_block(lire);
    let compte = b.ins().load(i64_, MEM, q, 0);
    let immortel = b.ins().icmp_imm_s(IntCC::SignedLessThan, compte, 0);
    b.ins().brif(immortel, fin, &[], compter_ref, &[]);
    b.switch_to_block(compter_ref);
    if let Some(f) = t.double {
        let (double, vivant) = (b.create_block(), b.create_block());
        let empoisonne = b.ins().icmp_imm_s(IntCC::Equal, compte, POISON);
        b.ins().brif(empoisonne, double, &[], vivant, &[]);
        b.switch_to_block(double);
        o.appeler(b, f, &[]);
        b.ins().trap(ir::TrapCode::unwrap_user(1));
        b.switch_to_block(vivant);
    }
    match (relacher, t.mode) {
        // Les fautes voulues : rien n'est jamais libéré, ou rien retenu.
        (true, Instrumentation::FuiteVoulue) | (false, Instrumentation::DoubleVoulue) => {
            b.ins().jump(fin, &[]);
        }
        (false, _) => {
            let plus = b.ins().iadd_imm_s(compte, 1);
            b.ins().store(MEM, plus, q, 0);
            b.ins().jump(fin, &[]);
        }
        (true, _) => {
            let (garder, liberer_b) = (b.create_block(), b.create_block());
            let moins = b.ins().iadd_imm_s(compte, -1);
            b.ins().brif(moins, garder, &[], liberer_b, &[]);
            b.switch_to_block(garder);
            b.ins().store(MEM, moins, q, 0);
            b.ins().jump(fin, &[]);
            b.switch_to_block(liberer_b);
            o.appeler(b, liberer, &[ctx, q]);
            b.ins().jump(fin, &[]);
        }
    }
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// Rend un texte neuf : les `n` octets écrits à `zone` (jamais vide).
fn nouveau_texte(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes, ctx: ir::Value, zone: ir::Value, n: ir::Value) {
    let f = t.allouer;
    let q = o.appeler(b, f, &[ctx, n])[0];
    let d = b.ins().iadd_imm_s(q, 16);
    let copier = o.s.copier;
    o.appeler(b, copier, &[d, zone, n]);
    b.ins().return_(&[q]);
}

/// `fari_concatener(ctx, a, b) -> a + b`. Avec un texte vide, l'autre
/// texte lui-même (une référence de plus).
fn concatener(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, x, y) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let lx = b.ins().load(i64_, MEM, x, 8);
    let ly = b.ins().load(i64_, MEM, y, 8);
    let (rendre_y, x_plein, rendre_x, les_deux) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(lx, x_plein, &[], rendre_y, &[]);
    b.switch_to_block(rendre_y);
    let f = t.retenir;
    o.appeler(b, f, &[ctx, y]);
    b.ins().return_(&[y]);
    b.switch_to_block(x_plein);
    b.ins().brif(ly, les_deux, &[], rendre_x, &[]);
    b.switch_to_block(rendre_x);
    o.appeler(b, f, &[ctx, x]);
    b.ins().return_(&[x]);
    b.switch_to_block(les_deux);
    let n = b.ins().iadd(lx, ly);
    let f = t.allouer;
    let q = o.appeler(b, f, &[ctx, n])[0];
    let d = b.ins().iadd_imm_s(q, 16);
    let sx = b.ins().iadd_imm_s(x, 16);
    let sy = b.ins().iadd_imm_s(y, 16);
    let copier = o.s.copier;
    o.appeler(b, copier, &[d, sx, lx]);
    let d2 = b.ins().iadd(d, lx);
    o.appeler(b, copier, &[d2, sy, ly]);
    b.ins().return_(&[q]);
}

/// `fari_repeter(ctx, t, n) -> t * n`, comme `str::repeat` : vide pour
/// `n <= 0` ; une taille qui ne tient pas dans un mot, ou au-delà de
/// `isize::MAX`, est la panique de Rust.
fn repeter(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, x, k) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let l = b.ins().load(i64_, MEM, x, 8);
    let rien = b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, k, 0);
    let vide_l = b.ins().icmp_imm_s(IntCC::Equal, l, 0);
    let vide = b.ins().bor(rien, vide_l);
    let (rendre_vide, suite, une_fois, plusieurs) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(vide, rendre_vide, &[], suite, &[]);
    b.switch_to_block(rendre_vide);
    let v = o.adresse(b, t.vide);
    b.ins().return_(&[v]);
    b.switch_to_block(suite);
    let un = b.ins().icmp_imm_s(IntCC::Equal, k, 1);
    b.ins().brif(un, une_fois, &[], plusieurs, &[]);
    b.switch_to_block(une_fois);
    let f = t.retenir;
    o.appeler(b, f, &[ctx, x]);
    b.ins().return_(&[x]);

    b.switch_to_block(plusieurs);
    let (produit_ok, taille_ok, produit_trop, taille_trop) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let haut = b.ins().umulhi(l, k);
    b.ins().brif(haut, produit_trop, &[], produit_ok, &[]);
    b.switch_to_block(produit_trop);
    let zero = b.ins().iconst(i64_, 0);
    let f = t.capacite;
    o.appeler(b, f, &[zero]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
    b.switch_to_block(produit_ok);
    let n = b.ins().imul(l, k);
    let trop = b.ins().icmp_imm_s(IntCC::SignedLessThan, n, 0);
    b.ins().brif(trop, taille_trop, &[], taille_ok, &[]);
    b.switch_to_block(taille_trop);
    let un = b.ins().iconst(i64_, 1);
    o.appeler(b, f, &[un]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));

    b.switch_to_block(taille_ok);
    let f = t.allouer;
    let q = o.appeler(b, f, &[ctx, n])[0];
    let d = b.ins().iadd_imm_s(q, 16);
    let s = b.ins().iadd_imm_s(x, 16);
    let copier = o.s.copier;
    o.appeler(b, copier, &[d, s, l]);
    // Puis ce qui est déjà écrit, recopié à la suite (doublé à chaque tour).
    let (boucle, corps, fin) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(boucle, i64_);
    b.ins().jump(boucle, &[arg(l)]);
    b.switch_to_block(boucle);
    let fait = b.block_params(boucle)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, fait, n);
    b.ins().brif(reste, corps, &[], fin, &[]);
    b.switch_to_block(corps);
    let manque = b.ins().isub(n, fait);
    let m = b.ins().umin(fait, manque);
    let vers = b.ins().iadd(d, fait);
    o.appeler(b, copier, &[vers, d, m]);
    let fait = b.ins().iadd(fait, m);
    b.ins().jump(boucle, &[arg(fait)]);
    b.switch_to_block(fin);
    b.ins().return_(&[q]);
}

/// `fari_comparer(a, b) -> -1, 0 ou 1` : octet par octet, puis par la
/// longueur (l'ordre des points de code, comme `str::cmp`).
fn comparer(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (x, y) = (p[0], p[1]);
    let i64_ = types::I64;
    let lx = b.ins().load(i64_, MEM, x, 8);
    let ly = b.ins().load(i64_, MEM, y, 8);
    let m = b.ins().umin(lx, ly);
    let (boucle, octet, difference, longueurs) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(boucle, i64_);
    b.append_block_param(difference, types::I32);
    b.append_block_param(difference, types::I32);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(boucle, &[arg(zero)]);
    b.switch_to_block(boucle);
    let i = b.block_params(boucle)[0];
    let fini = b.ins().icmp(IntCC::Equal, i, m);
    b.ins().brif(fini, longueurs, &[], octet, &[]);
    b.switch_to_block(octet);
    let ax = b.ins().iadd(x, i);
    let ay = b.ins().iadd(y, i);
    let ox = b.ins().uload8(types::I32, MEM, ax, 16);
    let oy = b.ins().uload8(types::I32, MEM, ay, 16);
    let diff = b.ins().icmp(IntCC::NotEqual, ox, oy);
    let suivant = b.ins().iadd_imm_s(i, 1);
    b.ins().brif(diff, difference, &[arg(ox), arg(oy)], boucle, &[arg(suivant)]);
    b.switch_to_block(difference);
    let (ox, oy) = (b.block_params(difference)[0], b.block_params(difference)[1]);
    let inf = b.ins().icmp(IntCC::UnsignedLessThan, ox, oy);
    let moins = b.ins().iconst(i64_, -1);
    let plus = b.ins().iconst(i64_, 1);
    let r = b.ins().select(inf, moins, plus);
    b.ins().return_(&[r]);
    b.switch_to_block(longueurs);
    let inf = b.ins().icmp(IntCC::UnsignedLessThan, lx, ly);
    let sup = b.ins().icmp(IntCC::UnsignedGreaterThan, lx, ly);
    let moins = b.ins().iconst(i64_, -1);
    let plus = b.ins().iconst(i64_, 1);
    let zero = b.ins().iconst(i64_, 0);
    let r = b.ins().select(sup, plus, zero);
    let r = b.ins().select(inf, moins, r);
    b.ins().return_(&[r]);
}

/// `fari_longueur(t) -> caractères` : les octets qui ne continuent pas un
/// caractère (10xxxxxx).
fn longueur(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let x = p[0];
    let i64_ = types::I64;
    let l = b.ins().load(i64_, MEM, x, 8);
    let (boucle, corps, fin) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(boucle, i64_);
    b.append_block_param(boucle, i64_);
    b.append_block_param(fin, i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(boucle, &[arg(zero), arg(zero)]);
    b.switch_to_block(boucle);
    let (i, n) = (b.block_params(boucle)[0], b.block_params(boucle)[1]);
    let fini = b.ins().icmp(IntCC::Equal, i, l);
    b.ins().brif(fini, fin, &[arg(n)], corps, &[]);
    b.switch_to_block(corps);
    let a = b.ins().iadd(x, i);
    let o8 = b.ins().uload8(types::I32, MemFlagsData::trusted(), a, 16);
    let haut = b.ins().band_imm_u(o8, 0xC0);
    let debut = b.ins().icmp_imm_u(IntCC::NotEqual, haut, 0x80);
    let debut = b.ins().uextend(i64_, debut);
    let n = b.ins().iadd(n, debut);
    let i = b.ins().iadd_imm_s(i, 1);
    b.ins().jump(boucle, &[arg(i), arg(n)]);
    b.switch_to_block(fin);
    let n = b.block_params(fin)[0];
    b.ins().return_(&[n]);
}

/// Octet `i` (à partir de 0, après l'en-tête) du texte `x` (I32).
fn octet(b: &mut FunctionBuilder, x: ir::Value, i: ir::Value) -> ir::Value {
    let a = b.ins().iadd(x, i);
    b.ins().uload8(types::I32, MemFlagsData::trusted(), a, 16)
}

/// L'octet `o` commence-t-il un caractère (il n'est pas 10xxxxxx) ?
fn commence(b: &mut FunctionBuilder, o: ir::Value) -> ir::Value {
    let haut = b.ins().band_imm_u(o, 0xC0);
    b.ins().icmp_imm_u(IntCC::NotEqual, haut, 0x80)
}

/// Nombre d'octets (I64) du caractère dont `o` est le premier octet.
fn largeur(b: &mut FunctionBuilder, o: ir::Value) -> ir::Value {
    let mut n = b.ins().iconst(types::I64, 1);
    for seuil in [0xC0, 0xE0, 0xF0] {
        let plus = b.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, o, seuil);
        let plus = b.ins().uextend(types::I64, plus);
        n = b.ins().iadd(n, plus);
    }
    n
}

/// `fari_position(t, i) -> octet` : début du caractère `i`, à partir de 1
/// (vers l'avant) ou négatif depuis la fin (vers l'arrière) ; -1 hors
/// bornes (et pour 0). Le temps est celui du chemin jusqu'au caractère.
fn position(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (x, i) = (p[0], p[1]);
    let i64_ = types::I64;
    let l = b.ins().load(i64_, MEM, x, 8);
    let (avant, autre, arriere_debut, hors, trouve) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let (boucle, corps, arriere, recul) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(trouve, i64_);
    let positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, i, 0);
    b.ins().brif(positif, avant, &[], autre, &[]);
    // Vers l'avant : le i-ième début de caractère.
    b.switch_to_block(avant);
    b.append_block_param(boucle, i64_);
    b.append_block_param(boucle, i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(boucle, &[arg(zero), arg(zero)]);
    b.switch_to_block(boucle);
    let (pos, c) = (b.block_params(boucle)[0], b.block_params(boucle)[1]);
    let fini = b.ins().icmp(IntCC::Equal, pos, l);
    b.ins().brif(fini, hors, &[], corps, &[]);
    b.switch_to_block(corps);
    let o8 = octet(b, x, pos);
    let debut = commence(b, o8);
    let un = b.ins().uextend(i64_, debut);
    let c = b.ins().iadd(c, un);
    let egal = b.ins().icmp(IntCC::Equal, c, i);
    let ici = b.ins().band(debut, egal);
    let suivant = b.ins().iadd_imm_s(pos, 1);
    b.ins().brif(ici, trouve, &[arg(pos)], boucle, &[arg(suivant), arg(c)]);
    // 0 : hors bornes ; négatif : vers l'arrière, |i| débuts de caractère.
    b.switch_to_block(autre);
    let nul = b.ins().icmp_imm_s(IntCC::Equal, i, 0);
    b.ins().brif(nul, hors, &[], arriere_debut, &[]);
    b.switch_to_block(arriere_debut);
    b.append_block_param(arriere, i64_);
    b.append_block_param(arriere, i64_);
    // -i sans signe : 2⁶³ pour i64::MIN.
    let k = b.ins().ineg(i);
    b.ins().jump(arriere, &[arg(l), arg(k)]);
    b.switch_to_block(arriere);
    let (pos, k) = (b.block_params(arriere)[0], b.block_params(arriere)[1]);
    let au_debut = b.ins().icmp_imm_s(IntCC::Equal, pos, 0);
    b.ins().brif(au_debut, hors, &[], recul, &[]);
    b.switch_to_block(recul);
    let pos = b.ins().iadd_imm_s(pos, -1);
    let o8 = octet(b, x, pos);
    let debut = commence(b, o8);
    let un = b.ins().uextend(i64_, debut);
    let k = b.ins().isub(k, un);
    let dernier = b.ins().icmp_imm_s(IntCC::Equal, k, 0);
    let ici = b.ins().band(debut, dernier);
    b.ins().brif(ici, trouve, &[arg(pos)], arriere, &[arg(pos), arg(k)]);
    b.switch_to_block(hors);
    let moins = b.ins().iconst(i64_, -1);
    b.ins().return_(&[moins]);
    b.switch_to_block(trouve);
    let r = b.block_params(trouve)[0];
    b.ins().return_(&[r]);
}

/// `fari_caractere(ctx, t, octet) -> t` : le caractère qui commence à cet
/// octet, un texte neuf.
fn caractere(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, x, pos) = (p[0], p[1], p[2]);
    let o8 = octet(b, x, pos);
    let w = largeur(b, o8);
    let source = b.ins().iadd(x, pos);
    let source = b.ins().iadd_imm_s(source, 16);
    nouveau_texte(b, o, t, ctx, source, w);
}

/// `fari_remplacer(ctx, t, octet, v) -> t` : le caractère qui commence à
/// cet octet remplacé par tout le texte `v` (vide : le caractère ôté), un
/// texte neuf (le texte vide constant si rien ne reste).
fn remplacer(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, x, pos, v) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let l = b.ins().load(i64_, MEM, x, 8);
    let lv = b.ins().load(i64_, MEM, v, 8);
    let o8 = octet(b, x, pos);
    let w = largeur(b, o8);
    let reste = b.ins().iadd(pos, w);
    let apres = b.ins().isub(l, reste);
    let sans = b.ins().isub(l, w);
    let n = b.ins().iadd(sans, lv);
    let (rendre_vide, plein) = (b.create_block(), b.create_block());
    let vide = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
    b.ins().brif(vide, rendre_vide, &[], plein, &[]);
    b.switch_to_block(rendre_vide);
    let a = o.adresse(b, t.vide);
    b.ins().return_(&[a]);
    b.switch_to_block(plein);
    let f = t.allouer;
    let q = o.appeler(b, f, &[ctx, n])[0];
    let d = b.ins().iadd_imm_s(q, 16);
    let sx = b.ins().iadd_imm_s(x, 16);
    let sv = b.ins().iadd_imm_s(v, 16);
    let copier = o.s.copier;
    o.appeler(b, copier, &[d, sx, pos]);
    let d2 = b.ins().iadd(d, pos);
    o.appeler(b, copier, &[d2, sv, lv]);
    let d3 = b.ins().iadd(d2, lv);
    let s3 = b.ins().iadd(sx, reste);
    o.appeler(b, copier, &[d3, s3, apres]);
    b.ins().return_(&[q]);
}

/// Octet où commence le caractère `cible` (à partir de 0, au plus le nombre
/// de caractères : la fin), depuis le caractère `c` qui commence à `pos`.
fn avancer(b: &mut FunctionBuilder, x: ir::Value, pos: ir::Value, c: ir::Value, cible: ir::Value) -> ir::Value {
    let i64_ = types::I64;
    let (boucle, corps, fin) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(boucle, i64_);
    b.append_block_param(boucle, i64_);
    b.append_block_param(fin, i64_);
    b.ins().jump(boucle, &[arg(pos), arg(c)]);
    b.switch_to_block(boucle);
    let (pos, c) = (b.block_params(boucle)[0], b.block_params(boucle)[1]);
    let la = b.ins().icmp(IntCC::Equal, c, cible);
    b.ins().brif(la, fin, &[arg(pos)], corps, &[]);
    b.switch_to_block(corps);
    let o8 = octet(b, x, pos);
    let w = largeur(b, o8);
    let pos = b.ins().iadd(pos, w);
    let c = b.ins().iadd_imm_s(c, 1);
    b.ins().jump(boucle, &[arg(pos), arg(c)]);
    b.switch_to_block(fin);
    b.block_params(fin)[0]
}

/// Parcours des caractères d'une tranche, octets [`debut`, `fin`[, vers
/// l'avant ou (`arriere`) vers l'arrière, en en prenant un tous les `pas`
/// (sans signe, au moins 1), le premier compris. Rend le nombre d'octets
/// pris ; avec `vers`, les y copie à la suite.
#[allow(clippy::too_many_arguments)]
fn parcourir_tranche(
    b: &mut FunctionBuilder,
    o: &mut Outils,
    x: ir::Value,
    debut: ir::Value,
    fin: ir::Value,
    pas: ir::Value,
    arriere: bool,
    vers: Option<ir::Value>,
) -> ir::Value {
    let i64_ = types::I64;
    let (boucle, caractere, prendre, sauter, suite, fini) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    // Paramètres : position (vers l'avant, début du caractère suivant ;
    // vers l'arrière, fin du précédent), caractères à sauter, octets pris.
    for _ in 0..3 {
        b.append_block_param(boucle, i64_);
    }
    b.append_block_param(fini, i64_);
    let zero = b.ins().iconst(i64_, 0);
    let depart = if arriere { fin } else { debut };
    b.ins().jump(boucle, &[arg(depart), arg(zero), arg(zero)]);
    b.switch_to_block(boucle);
    let (pos, reste, pris) = (b.block_params(boucle)[0], b.block_params(boucle)[1], b.block_params(boucle)[2]);
    let borne = if arriere { debut } else { fin };
    let au_bout = b.ins().icmp(IntCC::Equal, pos, borne);
    b.ins().brif(au_bout, fini, &[arg(pris)], caractere, &[]);
    b.switch_to_block(caractere);
    // Le caractère : son début et sa largeur.
    let (debut_c, w) = if arriere {
        let (recul, trouve) = (b.create_block(), b.create_block());
        b.append_block_param(recul, i64_);
        b.append_block_param(trouve, i64_);
        let p = b.ins().iadd_imm_s(pos, -1);
        b.ins().jump(recul, &[arg(p)]);
        b.switch_to_block(recul);
        let p = b.block_params(recul)[0];
        let o8 = octet(b, x, p);
        let d = commence(b, o8);
        let avant = b.ins().iadd_imm_s(p, -1);
        b.ins().brif(d, trouve, &[arg(p)], recul, &[arg(avant)]);
        b.switch_to_block(trouve);
        let p = b.block_params(trouve)[0];
        let w = b.ins().isub(pos, p);
        (p, w)
    } else {
        let o8 = octet(b, x, pos);
        (pos, largeur(b, o8))
    };
    let suivante = if arriere { debut_c } else { b.ins().iadd(pos, w) };
    b.append_block_param(suite, i64_);
    b.append_block_param(suite, i64_);
    let maintenant = b.ins().icmp_imm_s(IntCC::Equal, reste, 0);
    b.ins().brif(maintenant, prendre, &[], sauter, &[]);
    b.switch_to_block(prendre);
    if let Some(vers) = vers {
        let d = b.ins().iadd(vers, pris);
        let s = b.ins().iadd(x, debut_c);
        let s = b.ins().iadd_imm_s(s, 16);
        let copier = o.s.copier;
        o.appeler(b, copier, &[d, s, w]);
    }
    let pris2 = b.ins().iadd(pris, w);
    let reste2 = b.ins().iadd_imm_s(pas, -1);
    b.ins().jump(suite, &[arg(reste2), arg(pris2)]);
    b.switch_to_block(sauter);
    let reste3 = b.ins().iadd_imm_s(reste, -1);
    b.ins().jump(suite, &[arg(reste3), arg(pris)]);
    b.switch_to_block(suite);
    let (reste, pris) = (b.block_params(suite)[0], b.block_params(suite)[1]);
    b.ins().jump(boucle, &[arg(suivante), arg(reste), arg(pris)]);
    b.switch_to_block(fini);
    b.block_params(fini)[0]
}

/// `fari_tranche(ctx, t, debut, fin, pas, bornes) -> t` : comme
/// `fari_commun::tranche::indices` (bornes à partir de 1, fin comprise,
/// négatives depuis la fin ; `pas` non nul), en temps linéaire. Tout le
/// texte : lui-même (une référence de plus) ; rien : le texte vide.
fn tranche(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, x, debut, fin, pas, bornes) = (p[0], p[1], p[2], p[3], p[4], p[5]);
    let i64_ = types::I64;
    let f = t.longueur;
    let n = o.appeler(b, f, &[x])[0];
    let zero = b.ins().iconst(i64_, 0);
    // Premier caractère : (d - 1).max(0) ou (n + d).max(0), 0 sans début ;
    // au plus n.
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
    let v = o.adresse(b, t.vide);
    b.ins().return_(&[v]);
    b.switch_to_block(quelque_chose);
    // Octets des deux bornes, en un passage.
    let bsi = avancer(b, x, zero, zero, si);
    let bei = avancer(b, x, bsi, si, ei);
    let (un, autre, tout, morceau_b, montant, descendant) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let pas_un = b.ins().icmp_imm_s(IntCC::Equal, pas, 1);
    b.ins().brif(pas_un, un, &[], autre, &[]);
    // Pas 1 : les octets d'un seul tenant.
    b.switch_to_block(un);
    let l = b.ins().load(i64_, MEM, x, 8);
    let depuis_debut = b.ins().icmp_imm_s(IntCC::Equal, bsi, 0);
    let jusqu_a_fin = b.ins().icmp(IntCC::Equal, bei, l);
    let entier = b.ins().band(depuis_debut, jusqu_a_fin);
    b.ins().brif(entier, tout, &[], morceau_b, &[]);
    b.switch_to_block(tout);
    let f = t.retenir;
    o.appeler(b, f, &[ctx, x]);
    b.ins().return_(&[x]);
    b.switch_to_block(morceau_b);
    let m = b.ins().isub(bei, bsi);
    let source = b.ins().iadd(x, bsi);
    let source = b.ins().iadd_imm_s(source, 16);
    let f = t.allouer;
    let q = o.appeler(b, f, &[ctx, m])[0];
    let d = b.ins().iadd_imm_s(q, 16);
    let copier = o.s.copier;
    o.appeler(b, copier, &[d, source, m]);
    b.ins().return_(&[q]);
    // Autre pas : la taille d'abord (un passage), puis la copie.
    b.switch_to_block(autre);
    let positif = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, pas, 0);
    b.ins().brif(positif, montant, &[], descendant, &[]);
    for (bloc, arriere) in [(montant, false), (descendant, true)] {
        b.switch_to_block(bloc);
        // |pas| sans signe (2⁶³ pour i64::MIN).
        let k = if arriere { b.ins().ineg(pas) } else { pas };
        let taille = parcourir_tranche(b, o, x, bsi, bei, k, arriere, None);
        let f = t.allouer;
        let q = o.appeler(b, f, &[ctx, taille])[0];
        let d = b.ins().iadd_imm_s(q, 16);
        parcourir_tranche(b, o, x, bsi, bei, k, arriere, Some(d));
        b.ins().return_(&[q]);
    }
}

/// Suffixe maximal du motif (`m` octets, `m` ≥ 1) pour l'ordre des octets
/// (`plus_grand` faux) ou l'ordre inverse : son début et sa période (exacte,
/// ou trop courte quand la période du motif est longue). Transcrit
/// `TwoWaySearcher::maximal_suffix` de la bibliothèque de Rust (Crochemore et
/// Perrin), sans branchement dans la boucle.
fn suffixe_maximal(b: &mut FunctionBuilder, motif: ir::Value, m: ir::Value, plus_grand: bool) -> (ir::Value, ir::Value) {
    let i64_ = types::I64;
    let (boucle, corps, sortie) = (b.create_block(), b.create_block(), b.create_block());
    for _ in 0..4 {
        b.append_block_param(boucle, i64_);
    }
    b.append_block_param(sortie, i64_);
    b.append_block_param(sortie, i64_);
    let zero = b.ins().iconst(i64_, 0);
    let un = b.ins().iconst(i64_, 1);
    // gauche (i de l'article), droite (j), decalage (k, depuis 0), periode (p).
    b.ins().jump(boucle, &[arg(zero), arg(un), arg(zero), arg(un)]);
    b.switch_to_block(boucle);
    let [gauche, droite, decalage, periode] = [0, 1, 2, 3].map(|k| b.block_params(boucle)[k]);
    let j = b.ins().iadd(droite, decalage);
    let fini = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, j, m);
    b.ins().brif(fini, sortie, &[arg(gauche), arg(periode)], corps, &[]);
    b.switch_to_block(corps);
    let a = octet(b, motif, j);
    let i = b.ins().iadd(gauche, decalage);
    let o = octet(b, motif, i);
    let petit = b.ins().icmp(if plus_grand { IntCC::UnsignedGreaterThan } else { IntCC::UnsignedLessThan }, a, o);
    let egal = b.ins().icmp(IntCC::Equal, a, o);
    let zero = b.ins().iconst(i64_, 0);
    let un = b.ins().iconst(i64_, 1);
    let d1 = b.ins().iadd_imm_s(decalage, 1);
    let r1 = b.ins().iadd(droite, d1);
    // Égaux : on avance dans la répétition de la période.
    let bout = b.ins().icmp(IntCC::Equal, d1, periode);
    let e_droite = b.ins().select(bout, r1, droite);
    let e_decalage = b.ins().select(bout, zero, d1);
    // Suffixe plus petit : la période est tout le préfixe vu ; plus grand :
    // on repart d'ici.
    let r_plus = b.ins().iadd_imm_s(droite, 1);
    let p_petit = b.ins().isub(r1, gauche);
    let n_gauche = b.ins().select(petit, gauche, droite);
    let n_droite = b.ins().select(petit, r1, r_plus);
    let n_periode = b.ins().select(petit, p_petit, un);
    let gauche1 = b.ins().select(egal, gauche, n_gauche);
    let droite1 = b.ins().select(egal, e_droite, n_droite);
    let decalage1 = b.ins().select(egal, e_decalage, zero);
    let periode1 = b.ins().select(egal, periode, n_periode);
    b.ins().jump(boucle, &[arg(gauche1), arg(droite1), arg(decalage1), arg(periode1)]);
    b.switch_to_block(sortie);
    (b.block_params(sortie)[0], b.block_params(sortie)[1])
}

/// `fari_contient(t, motif) -> 0 ou 1` : comme `str::contains` (le motif
/// vide est partout), par l'algorithme « Two-Way » de Crochemore et Perrin,
/// celui de la bibliothèque de Rust (`TwoWaySearcher`) : une factorisation
/// critique du motif, puis une recherche en temps linéaire au pire (au plus
/// 2n comparaisons d'octets), sans mémoire de plus. Comme Rust, un octet
/// absent du motif (par ses 6 bits de poids faible) au bout de la fenêtre
/// la fait sauter tout entière.
fn contient(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (x, motif) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, x, 8);
    let m = b.ins().load(i64_, MEM, motif, 8);
    let (oui, non, possible, preparer) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let vide = b.ins().icmp_imm_s(IntCC::Equal, m, 0);
    b.ins().brif(vide, oui, &[], possible, &[]);
    b.switch_to_block(possible);
    let trop_long = b.ins().icmp(IntCC::UnsignedGreaterThan, m, n);
    b.ins().brif(trop_long, non, &[], preparer, &[]);
    b.switch_to_block(preparer);
    // Factorisation critique : celui des deux suffixes maximaux qui commence
    // le plus loin.
    let (c0, p0) = suffixe_maximal(b, motif, m, false);
    let (c1, p1) = suffixe_maximal(b, motif, m, true);
    let premier = b.ins().icmp(IntCC::UnsignedGreaterThan, c0, c1);
    let critique = b.ins().select(premier, c0, c1);
    let periode = b.ins().select(premier, p0, p1);
    // Période courte (exacte) si motif[..critique] = motif[periode..periode
    // + critique] ; sinon, période approchée par max(critique, m -
    // critique) + 1, et pas de mémoire.
    let (comparer, comparer_corps, comparer_fin) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(comparer, i64_);
    b.append_block_param(comparer_fin, types::I8);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(comparer, &[arg(zero)]);
    b.switch_to_block(comparer);
    let k = b.block_params(comparer)[0];
    let tout = b.ins().icmp(IntCC::Equal, k, critique);
    let vrai = b.ins().iconst(types::I8, 1);
    b.ins().brif(tout, comparer_fin, &[arg(vrai)], comparer_corps, &[]);
    b.switch_to_block(comparer_corps);
    let o = octet(b, motif, k);
    let kp = b.ins().iadd(k, periode);
    let q = octet(b, motif, kp);
    let meme = b.ins().icmp(IntCC::Equal, o, q);
    let k1 = b.ins().iadd_imm_s(k, 1);
    let faux = b.ins().iconst(types::I8, 0);
    b.ins().brif(meme, comparer, &[arg(k1)], comparer_fin, &[arg(faux)]);
    b.switch_to_block(comparer_fin);
    let courte = b.block_params(comparer_fin)[0];
    let reste = b.ins().isub(m, critique);
    let plus = b.ins().umax(critique, reste);
    let approchee = b.ins().iadd_imm_s(plus, 1);
    let periode = b.ins().select(courte, periode, approchee);
    // Ce que la fenêtre suivante sait déjà de sa gauche, après un échec à
    // gauche (période courte seulement).
    let connu = b.ins().isub(m, periode);
    let zero = b.ins().iconst(i64_, 0);
    let apres_gauche = b.ins().select(courte, connu, zero);
    // Octets du motif, par leurs 6 bits de poids faible.
    let (ensemble, ensemble_corps, chercher) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(ensemble, i64_);
    b.append_block_param(ensemble, i64_);
    b.append_block_param(chercher, i64_);
    b.ins().jump(ensemble, &[arg(zero), arg(zero)]);
    b.switch_to_block(ensemble);
    let (k, bits) = (b.block_params(ensemble)[0], b.block_params(ensemble)[1]);
    let tout = b.ins().icmp(IntCC::Equal, k, m);
    b.ins().brif(tout, chercher, &[arg(bits)], ensemble_corps, &[]);
    b.switch_to_block(ensemble_corps);
    let o = octet(b, motif, k);
    let o = b.ins().uextend(i64_, o);
    let un = b.ins().iconst(i64_, 1);
    let bit = b.ins().ishl(un, o);
    let bits = b.ins().bor(bits, bit);
    let k = b.ins().iadd_imm_s(k, 1);
    b.ins().jump(ensemble, &[arg(k), arg(bits)]);
    // Recherche : fenêtre à `pos`, `memoire` octets de sa gauche déjà
    // vérifiés.
    b.switch_to_block(chercher);
    let bits = b.block_params(chercher)[0];
    let dernier = b.ins().isub(n, m);
    let (fenetre, fenetre_corps, droite_b, droite_corps, gauche_b, gauche_corps) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let sauter = b.create_block();
    b.append_block_param(fenetre, i64_);
    b.append_block_param(fenetre, i64_);
    b.append_block_param(droite_b, i64_);
    b.append_block_param(gauche_b, i64_);
    b.ins().jump(fenetre, &[arg(zero), arg(zero)]);
    b.switch_to_block(fenetre);
    let (pos, memoire) = (b.block_params(fenetre)[0], b.block_params(fenetre)[1]);
    let dehors = b.ins().icmp(IntCC::UnsignedGreaterThan, pos, dernier);
    b.ins().brif(dehors, non, &[], fenetre_corps, &[]);
    b.switch_to_block(fenetre_corps);
    let bout = b.ins().iadd(pos, m);
    let bout = b.ins().iadd_imm_s(bout, -1);
    let o = octet(b, x, bout);
    let o = b.ins().uextend(i64_, o);
    let present = b.ins().ushr(bits, o);
    let present = b.ins().band_imm_u(present, 1);
    let debut = b.ins().umax(critique, memoire);
    b.ins().brif(present, droite_b, &[arg(debut)], sauter, &[]);
    // L'octet du bout n'est pas dans le motif : aucune fenêtre qui le
    // contient ne peut convenir.
    b.switch_to_block(sauter);
    let pos1 = b.ins().iadd(pos, m);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(fenetre, &[arg(pos1), arg(zero)]);
    // Partie droite du motif, de gauche à droite.
    b.switch_to_block(droite_b);
    let i = b.block_params(droite_b)[0];
    let fin_droite = b.ins().icmp(IntCC::Equal, i, m);
    b.ins().brif(fin_droite, gauche_b, &[arg(critique)], droite_corps, &[]);
    b.switch_to_block(droite_corps);
    let a = octet(b, motif, i);
    let ip = b.ins().iadd(pos, i);
    let t = octet(b, x, ip);
    let meme = b.ins().icmp(IntCC::Equal, a, t);
    let i1 = b.ins().iadd_imm_s(i, 1);
    let decaler = b.create_block();
    b.ins().brif(meme, droite_b, &[arg(i1)], decaler, &[]);
    b.switch_to_block(decaler);
    let avance = b.ins().isub(i1, critique);
    let pos1 = b.ins().iadd(pos, avance);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(fenetre, &[arg(pos1), arg(zero)]);
    // Partie gauche, de droite à gauche, jusqu'à ce qui est déjà vérifié.
    b.switch_to_block(gauche_b);
    let i = b.block_params(gauche_b)[0];
    let fin_gauche = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, i, memoire);
    b.ins().brif(fin_gauche, oui, &[], gauche_corps, &[]);
    b.switch_to_block(gauche_corps);
    let j = b.ins().iadd_imm_s(i, -1);
    let a = octet(b, motif, j);
    let jp = b.ins().iadd(pos, j);
    let t = octet(b, x, jp);
    let meme = b.ins().icmp(IntCC::Equal, a, t);
    let periode_b = b.create_block();
    b.ins().brif(meme, gauche_b, &[arg(j)], periode_b, &[]);
    b.switch_to_block(periode_b);
    let pos1 = b.ins().iadd(pos, periode);
    b.ins().jump(fenetre, &[arg(pos1), arg(apres_gauche)]);
    b.switch_to_block(oui);
    let r = b.ins().iconst(i64_, 1);
    b.ins().return_(&[r]);
    b.switch_to_block(non);
    let r = b.ins().iconst(i64_, 0);
    b.ins().return_(&[r]);
}

/// Ajoute à `ligne` la constante `d` de `n` octets.
fn morceau(b: &mut FunctionBuilder, o: &mut Outils, ligne: &Ligne, d: DataId, n: usize) {
    let a = o.adresse(b, d);
    let n = b.ins().iconst(types::I64, n as i64);
    ligne.octets(b, o, a, n);
}

/// Écrit la ligne sur la sortie d'erreur.
fn ecrire_erreur(b: &mut FunctionBuilder, o: &mut Outils, zone: ir::Value, ligne: &Ligne) {
    let n = ligne.longueur(b);
    let deux = b.ins().iconst(types::I64, 2);
    let f = o.s.ecrire;
    o.appeler(b, f, &[deux, zone, n]);
}

/// `fari_memoire_epuisee(n)` : le message de Rust, puis l'arrêt.
fn memoire_epuisee(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, c: &[DataId; 3]) {
    let taille = MEMOIRE_DEBUT.len() + CHIFFRES_MAX as usize + MEMOIRE_FIN.len() + NOTE.len();
    let zone = o.zone(b, taille as u32);
    let ligne = Ligne::nouvelle(b, zone);
    morceau(b, o, &ligne, c[0], MEMOIRE_DEBUT.len());
    ligne.entier(b, o, p[0]);
    morceau(b, o, &ligne, c[1], MEMOIRE_FIN.len());
    morceau(b, o, &ligne, c[2], NOTE.len());
    ecrire_erreur(b, o, zone, &ligne);
    let f = t.avorter;
    o.appeler(b, f, &[]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
}

/// `fari_capacite(v)` : la panique de Rust « capacity overflow » (`v` : 0
/// pour une taille qui ne tient pas dans un mot, 1 pour une taille au-delà
/// de `isize::MAX`), puis l'arrêt.
fn capacite_impossible(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, c: &[DataId; 6], longueurs: [i64; 2]) {
    let i64_ = types::I64;
    let lieu = longueurs[0].max(longueurs[1]) as usize;
    let taille = DEBORDEMENT_DEBUT.len() + CHIFFRES_MAX as usize + PANIQUE.len() + lieu + CAPACITE.len() + NOTE.len();
    let zone = o.zone(b, taille as u32);
    let ligne = Ligne::nouvelle(b, zone);
    let fil = match o.appels {
        Some(a) => o.sys(b, a.gettid, &[]),
        None => {
            let fil = o.kernel32(b, "GetCurrentThreadId", &[], Some(types::I32), &[]).expect("DWORD");
            b.ins().uextend(i64_, fil)
        }
    };
    morceau(b, o, &ligne, c[0], DEBORDEMENT_DEBUT.len());
    ligne.entier(b, o, fil);
    morceau(b, o, &ligne, c[1], PANIQUE.len());
    let produit = o.adresse(b, c[2]);
    let capacite = o.adresse(b, c[3]);
    let a = b.ins().select(p[0], capacite, produit);
    let n0 = b.ins().iconst(i64_, longueurs[0]);
    let n1 = b.ins().iconst(i64_, longueurs[1]);
    let n = b.ins().select(p[0], n1, n0);
    ligne.octets(b, o, a, n);
    morceau(b, o, &ligne, c[4], CAPACITE.len());
    morceau(b, o, &ligne, c[5], NOTE.len());
    ecrire_erreur(b, o, zone, &ligne);
    let f = t.avorter;
    o.appeler(b, f, &[]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
}

/// `fari_bilan(ctx)`, en mode instrumenté : un bloc encore vivant est une
/// fuite (message et code 98).
fn bilan(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, c: &[DataId; 3]) {
    let ctx = p[0];
    let (fuite, fin) = (b.create_block(), b.create_block());
    let vivants = b.ins().load(types::I64, MEM, ctx, t.base + VIVANTS);
    b.ins().brif(vivants, fuite, &[], fin, &[]);
    b.switch_to_block(fuite);
    let octets = b.ins().load(types::I64, MEM, ctx, t.base + OCTETS);
    let taille = FUITE_DEBUT.len() + FUITE_MILIEU.len() + FUITE_FIN.len() + 2 * CHIFFRES_MAX as usize;
    let zone = o.zone(b, taille as u32);
    let ligne = Ligne::nouvelle(b, zone);
    morceau(b, o, &ligne, c[0], FUITE_DEBUT.len());
    ligne.entier(b, o, vivants);
    morceau(b, o, &ligne, c[1], FUITE_MILIEU.len());
    ligne.entier(b, o, octets);
    morceau(b, o, &ligne, c[2], FUITE_FIN.len());
    ecrire_erreur(b, o, zone, &ligne);
    o.sortir(b, CODE_FUITE);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emplacements_sous_windows() {
        assert_eq!(
            emplacement_windows("/rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/alloc/src/raw_vec/mod.rs:29:5"),
            "/rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/alloc\\src\\raw_vec\\mod.rs:29:5"
        );
        assert_eq!(emplacement_windows("ailleurs/x.rs:1:2"), "ailleurs/x.rs:1:2");
    }
}
