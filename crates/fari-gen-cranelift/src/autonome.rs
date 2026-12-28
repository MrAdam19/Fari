//! Sans runtime (niveau 4) : le programme et tout ce qu'il lui faut pour
//! tourner seul sous Linux, produits par Cranelift.
//!
//! Seuls quatre petits morceaux de code machine ne peuvent pas l'être (un
//! appel système, un changement de pile, le point d'entrée) : ils sont
//! écrits à la main et ajoutés par l'éditeur de liens de `fari compiler`,
//! qui définit les symboles [`APPEL_SYSTEME`], [`SUR_PILE`] et
//! [`RESTAURATEUR`], et appelle [`DEMARRAGE`] depuis `_start`.
//!
//! # Déroulement
//!
//! 1. `fari_demarrage` ignore SIGPIPE (une écriture sur un tuyau fermé
//!    échoue alors avec EPIPE, comme dans un programme Rust), réserve une
//!    pile de 256 Mo précédée d'une zone de garde de 64 Ko (et, dessous, la
//!    pile de secours des signaux), installe le gestionnaire de SIGSEGV et
//!    SIGBUS, puis passe sur la grande pile. Si la réservation échoue, le
//!    programme tourne sur la pile du processus.
//! 2. `fari_lancer` appelle le programme ; à son retour : code 0, 141 si la
//!    sortie standard a été fermée, ou rapport d'erreur et code 1.
//! 3. Une faute dans la zone de garde (récursion trop profonde) écrit le
//!    message de Rust et arrête le programme par SIGABRT (code 134), comme
//!    la runtime et l'interpréteur.
//!
//! # Contexte
//!
//! Le premier paramètre de chaque fonction est l'adresse du contexte (en
//! `.data`, seule donnée modifiable) : erreur en cours (code, trois mots,
//! ligne), bornes de la zone de garde, puis les variables globales (copies
//! typées des variables du niveau principal, 8 octets chacune). L'erreur
//! est au même endroit qu'avec la runtime (`fari_abi::CONTEXTE_ERREUR`) :
//! le code qui la vérifie est le même.

use std::collections::{BTreeSet, HashMap};

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, MemFlagsData, Signature, UserFuncName};
use cranelift_codegen::Context;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module};

use fari_abi::{erreur as code_erreur, operation};
use fari_ir as fir;

use super::{affichage_reel, modulo_reel, Generateur, MEM};

pub(crate) mod dicts;
pub(crate) mod listes;
mod textes;
pub use textes::{emplacement_windows, Emplacements, Instrumentation, ABANDON_WINDOWS, CODE_DOUBLE, CODE_FUITE};

/// Code d'erreur (`CTX_CODE`), 0 : aucune.
pub const CTX_CODE: i32 = fari_abi::CONTEXTE_ERREUR;
/// Premier et second mots de l'erreur (opérandes, texte du message…).
pub const CTX_A: i32 = 16;
pub const CTX_B: i32 = 24;
/// Ligne de l'erreur (voir `fari_abi::BITS_LIGNE`), 0 : aucune.
pub const CTX_LIGNE: i32 = 32;
/// Zone de garde de la pile : [bas, haut[.
const CTX_GARDE_BAS: i32 = 40;
const CTX_GARDE_HAUT: i32 = 48;
/// Troisième mot de l'erreur (texte après la valeur de [`CODE_VALEUR`]).
pub const CTX_C: i32 = 56;
/// Première variable globale.
pub const CTX_GLOBALES: i32 = 64;

/// Erreur « sortie standard fermée » : arrêt sans rapport, code 141.
pub const CODE_SORTIE: u64 = 9;
/// Erreur au message fait d'un texte (`CTX_A`), d'une valeur (`CTX_B`) et
/// d'un texte (`CTX_C`) : `CODE_VALEUR | genre << 8`, le genre disant
/// comment écrire la valeur.
pub const CODE_VALEUR: u64 = 10;
pub const VALEUR_ENTIER: u64 = 0;
pub const VALEUR_REEL: u64 = 1;
/// Réel entier écrit sans « .0 ».
pub const VALEUR_REEL_SANS_DECIMALE: u64 = 2;
pub const SORTIE_FERMEE: &str = "Sortie standard fermée (tuyau rompu).";
/// Index d'un texte hors bornes (`CTX_A` : l'index) : « Index N hors
/// bornes. », comme l'interpréteur.
pub const CODE_INDEX: u64 = 11;
/// Écriture à un index d'un texte hors bornes (`CTX_A` : l'index, `CTX_B` :
/// la longueur) : « Index N hors bornes (longueur L). ».
pub const CODE_INDEX_LONGUEUR: u64 = 12;
/// `pop()` d'une liste vide : « pop(): liste vide. ».
pub const CODE_POP_VIDE: u64 = 13;
/// `pop(n)` hors bornes (`CTX_A` : `n`, `CTX_B` : la longueur) : « pop():
/// indice N hors limites (liste de L élément(s)). ».
pub const CODE_POP_INDICE: u64 = 14;
/// Lecture d'une clé absente d'un dictionnaire (`CTX_A` : la clé, un texte
/// que l'erreur possède) : « Clé 'k' introuvable. ». La clé n'a pas de
/// taille maximale : le rapport est écrit autour d'elle.
pub const CODE_CLE: u64 = 15;

/// Nombre de caractères le plus grand d'un entier de 64 bits écrit en
/// décimal (`-9223372036854775808`).
pub const CHIFFRES_MAX: u32 = 20;

/// Grande pile du programme, comme la runtime (`fari-runtime`, `PILE`).
const PILE: i64 = 256 << 20;
/// Zone de garde sous la pile : sans accès, une récursion trop profonde y
/// tombe (Cranelift sonde les grandes trames page par page).
const GARDE: i64 = 64 << 10;
/// Pile de secours du gestionnaire de signaux, sous la zone de garde.
const PILE_SIGNAL: i64 = 64 << 10;

/// Appel système : `fari_appel_systeme(numéro, a1, …, a6)`, écrit à la main.
pub const APPEL_SYSTEME: &str = "fari_appel_systeme";
/// `fari_sur_pile(fonction, haut)` : appelle `fonction` sur la pile qui
/// finit en `haut`, sans retour ; écrit à la main.
pub const SUR_PILE: &str = "fari_sur_pile";
/// Retour d'un gestionnaire de signal (`rt_sigreturn`), écrit à la main.
pub const RESTAURATEUR: &str = "fari_restaurateur";
/// Appelée par `_start`, sans paramètre ; ne revient pas.
pub const DEMARRAGE: &str = "fari_demarrage";
/// Le programme (fonction principale de l'IR).
pub const PRINCIPALE: &str = "fari_principale";

const SIGBUS: i64 = 7;
const SIGSEGV: i64 = 11;
const SIGPIPE: i64 = 13;
const SIGABRT: i64 = 6;
const SIG_IGN: i64 = 1;
const SIG_UNBLOCK: i64 = 1;
const SA_SIGINFO: i64 = 4;
const SA_ONSTACK: i64 = 0x0800_0000;
const SA_RESTORER: i64 = 0x0400_0000;
const PROT_LECTURE_ECRITURE: i64 = 3;
const MAP_PRIVATE_ANONYMOUS_NORESERVE: i64 = 0x02 | 0x20 | 0x4000;
const EINTR: i64 = 4;
const EPIPE: i64 = 32;
/// Décalage de `si_addr` dans `siginfo_t`.
const SI_ADDR: i32 = 16;

/// Numéros des appels système (Linux) d'une architecture.
struct Appels {
    write: i64,
    exit_group: i64,
    mmap: i64,
    munmap: i64,
    mprotect: i64,
    rt_sigaction: i64,
    rt_sigprocmask: i64,
    sigaltstack: i64,
    gettid: i64,
    getpid: i64,
    tgkill: i64,
}

fn appels(architecture: target_lexicon::Architecture) -> Result<Appels, String> {
    use target_lexicon::Architecture as A;
    match architecture {
        A::X86_64 => Ok(Appels {
            write: 1,
            exit_group: 231,
            mmap: 9,
            munmap: 11,
            mprotect: 10,
            rt_sigaction: 13,
            rt_sigprocmask: 14,
            sigaltstack: 131,
            gettid: 186,
            getpid: 39,
            tgkill: 234,
        }),
        A::Aarch64(_) => Ok(Appels {
            write: 64,
            exit_group: 94,
            mmap: 222,
            munmap: 215,
            mprotect: 226,
            rt_sigaction: 134,
            rt_sigprocmask: 135,
            sigaltstack: 132,
            gettid: 178,
            getpid: 172,
            tgkill: 131,
        }),
        autre => Err(format!("sans runtime : processeur {autre} non pris en charge")),
    }
}

/// Fonctions de kernel32 que le soutien appelle sous Windows : les seules
/// importations d'un programme sans runtime (l'éditeur de liens refuse les
/// autres, et n'importe que celles que le code désigne).
pub const KERNEL32: &[&str] = &[
    "AddVectoredExceptionHandler",
    "ExitProcess",
    "GetConsoleMode",
    "GetCurrentThreadId",
    "GetLastError",
    "GetStdHandle",
    "MultiByteToWideChar",
    "SetThreadStackGuarantee",
    "VirtualAlloc",
    "VirtualFree",
    "WriteConsoleW",
    "WriteFile",
];

/// Celles de [`KERNEL32`] qui ne servent qu'aux textes (l'allocateur) :
/// déclarées seulement si le programme a des textes.
pub const KERNEL32_TEXTES: &[&str] = &["VirtualAlloc", "VirtualFree"];

/// Préfixe du symbole de la case d'une fonction importée (table des
/// importations), comme dans les fichiers objets de Windows.
pub const PREFIXE_IMPORTATION: &str = "__imp_";

/// Erreurs de WriteFile qui disent la sortie fermée par le lecteur, comme
/// dans la runtime : ERROR_BROKEN_PIPE (109) et ERROR_NO_DATA (232), que
/// Rust range parmi les tuyaux rompus, et ERROR_PIPE_NOT_CONNECTED (233).
const TUYAU_ROMPU_WINDOWS: [i64; 3] = [109, 232, 233];
/// GetStdHandle(STD_OUTPUT_HANDLE) : -11 ; STD_ERROR_HANDLE : -12.
const STD_INPUT_HANDLE: i64 = -10;
/// Page de code UTF-8, pour MultiByteToWideChar.
const CP_UTF8: i64 = 65001;
/// Octets convertis en UTF-16 par appel, vers une console (un tampon de
/// 2 Ko sur la pile, assez petit pour le message de la pile épuisée).
const MORCEAU_CONSOLE: i64 = 1024;
/// EXCEPTION_STACK_OVERFLOW (STATUS_STACK_OVERFLOW).
const EXCEPTION_STACK_OVERFLOW: i64 = 0xC000_00FD;
/// Pile gardée pour le gestionnaire d'exceptions quand la pile déborde
/// (SetThreadStackGuarantee) : ce que réserve la bibliothèque de Rust pour
/// chacun de ses fils, celui du programme dans le socle compris.
const PILE_GARANTIE: i64 = 0x5000;

/// Système visé : Linux (appels système, par un morceau écrit à la main)
/// ou Windows (fonctions de kernel32, par la table des importations).
enum Systeme {
    Linux(Appels),
    Windows,
}

/// Contexte et fonctions de soutien, vus par le code du programme.
#[derive(Clone)]
pub(crate) struct Soutien {
    contexte: DataId,
    /// `fari_copier(destination, source, n)`.
    pub copier: FuncId,
    /// `fari_entier(destination, v) -> n` : `v` en décimal.
    pub entier: FuncId,
    /// `fari_ecrire_ligne(ctx, adresse, n)` : sur la sortie standard.
    pub ecrire_ligne: FuncId,
    /// `fari_puissance(ctx, a, b) -> a ** b`, vérifiée.
    pub puissance: FuncId,
    ecrire: FuncId,
    rapport: FuncId,
    lancer: FuncId,
    demarrage: FuncId,
    /// Linux : gestionnaire de signaux et morceaux écrits à la main.
    linux: Option<SoutienLinux>,
    /// Windows : cases des fonctions de kernel32 ([`KERNEL32`]).
    kernel32: HashMap<&'static str, DataId>,
    /// Windows : gestionnaire d'exceptions et écriture vers une console.
    windows: Option<SoutienWindows>,
    /// Affichage des réels (`affichage_reel`), seulement si le programme
    /// en affiche : `fari_reel(destination, bits) -> n`.
    pub reel: Option<Reels>,
    /// `fari_modulo_reel(x, y) -> reste` (`modulo_reel`, bits des réels),
    /// seulement si le programme en calcule.
    pub modulo_reel: Option<FuncId>,
    /// Textes (allocateur, références, opérations), seulement si le
    /// programme en a.
    pub textes: Option<textes::Textes>,
}

/// Ce qui n'existe que sous Windows.
#[derive(Clone)]
struct SoutienWindows {
    /// `fari_exception(pointeurs) -> 0` : pile épuisée.
    exception: FuncId,
    /// `fari_ecrire_console(poignee, adresse, n) -> 0 ou -code`.
    console: FuncId,
}

/// Ce qui n'existe que sous Linux.
#[derive(Clone)]
struct SoutienLinux {
    signal: FuncId,
    appel_systeme: FuncId,
    sur_pile: FuncId,
    restaurateur: FuncId,
}

/// Le programme calcule-t-il un reste entre réels ?
fn calcule_des_restes(m: &fir::Module) -> bool {
    m.fonctions.iter().flat_map(|f| &f.blocs).flat_map(|b| &b.instrs).any(|i| matches!(i, fir::Instr::OpReel { op: fir::OpReel::Modulo, .. }))
}

/// Fonctions de l'affichage des réels.
#[derive(Clone)]
pub(crate) struct Reels {
    pub reel: FuncId,
    naturel: FuncId,
    chiffres: FuncId,
}

/// Le programme affiche-t-il un réel ?
fn affiche_des_reels(m: &fir::Module) -> bool {
    m.fonctions.iter().any(|f| {
        f.blocs.iter().flat_map(|b| &b.instrs).any(|i| match i {
            fir::Instr::Ecrire { morceaux, .. } => {
                morceaux.iter().any(|m| matches!(m, fir::Morceau::Valeur(l) if f.type_de(*l) == fir::Type::Reel))
            }
            fir::Instr::LeverAvecValeur { valeur, .. } => f.type_de(*valeur) == fir::Type::Reel,
            fir::Instr::VersTexte { src, .. } => f.type_de(*src) == fir::Type::Reel,
            _ => false,
        })
    }) || listes::ecrit_des_reels(m)
        || dicts::ecrit_des_reels(m)
}

/// Réglages d'un programme sans runtime.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Mode instrumenté (tests) : fuites et doubles libérations des textes.
    pub instrumentation: Instrumentation,
    /// Emplacements de la panique « capacity overflow » à reproduire.
    pub emplacements: Emplacements,
}

/// Produit le fichier objet d'un programme sans runtime (niveau 4) pour
/// Linux (`triple` : « x86_64-unknown-linux-musl » ou
/// « aarch64-unknown-linux-musl » : ELF) ou Windows
/// (« x86_64-pc-windows-gnu » : COFF). Le module doit être autonome
/// (`fari_ir::autonome`).
pub fn generer_autonome(m: &fir::Module, triple: &str) -> Result<Vec<u8>, String> {
    generer_autonome_avec(m, triple, &Options::default())
}

/// Comme [`generer_autonome`], avec des réglages.
pub fn generer_autonome_avec(m: &fir::Module, triple: &str, options: &Options) -> Result<Vec<u8>, String> {
    fir::verifier(m).map_err(|e| format!("IR invalide : {e}"))?;
    fir::autonome(m).map_err(|e| format!("IR non autonome : {e}"))?;
    let triple: target_lexicon::Triple = triple.parse().map_err(|e| format!("cible « {triple} » : {e}"))?;
    use target_lexicon::{Architecture, OperatingSystem};
    let sys = match (triple.operating_system, triple.architecture) {
        (OperatingSystem::Linux, a) => Systeme::Linux(appels(a)?),
        (OperatingSystem::Windows, Architecture::X86_64) => Systeme::Windows,
        _ => return Err(format!("sans runtime : Linux (x86-64, ARM64) et Windows (x86-64) seulement (cible « {triple} »)")),
    };
    let mut g = Generateur::nouveau(m, triple, None)?;
    let soutien = declarer_soutien(&mut g, matches!(sys, Systeme::Linux(_)), options.instrumentation)?;
    g.soutien = Some(soutien.clone());
    g.declarer()?;
    g.definir_tout()?;
    let mut s = Soutiens { g: &mut g, s: soutien, sys, constantes: HashMap::new(), ctx: Context::new(), fctx: FunctionBuilderContext::new() };
    s.definir(options)?;
    g.module.finish().emit().map_err(|e| format!("écriture du fichier objet : {e}"))
}

fn declarer_soutien(g: &mut Generateur, linux: bool, instrumentation: Instrumentation) -> Result<Soutien, String> {
    let i64s = |n: usize, rend: bool| {
        let mut sig = g.module.make_signature();
        sig.params.extend((0..n).map(|_| AbiParam::new(types::I64)));
        if rend {
            sig.returns.push(AbiParam::new(types::I64));
        }
        sig
    };
    let (deux_rend, trois) = (i64s(2, true), i64s(3, false));
    let (sept_rend, deux, zero) = (i64s(7, true), i64s(2, false), i64s(0, false));
    let trois_rend = i64s(3, true);
    let fonctions: [(&str, Linkage, Signature); 8] = [
        ("fari_copier", Linkage::Local, i64s(3, false)),
        ("fari_entier", Linkage::Local, i64s(2, true)),
        ("fari_ecrire_ligne", Linkage::Local, i64s(3, false)),
        ("fari_puissance", Linkage::Local, i64s(3, true)),
        ("fari_ecrire", Linkage::Local, i64s(3, true)),
        ("fari_rapport", Linkage::Local, i64s(1, false)),
        ("fari_lancer", Linkage::Local, i64s(0, false)),
        (DEMARRAGE, Linkage::Export, i64s(0, false)),
    ];
    let mut ids = Vec::new();
    for (nom, liaison, sig) in fonctions {
        ids.push(g.module.declare_function(nom, liaison, &sig).map_err(|e| format!("{nom} : {e}"))?);
    }
    let linux = if linux {
        let mut signal = g.module.make_signature();
        signal.params.push(AbiParam::new(types::I32));
        signal.params.push(AbiParam::new(types::I64));
        signal.params.push(AbiParam::new(types::I64));
        let mut declarer = |nom: &str, liaison, sig: &Signature| g.module.declare_function(nom, liaison, sig).map_err(|e| format!("{nom} : {e}"));
        Some(SoutienLinux {
            signal: declarer("fari_signal", Linkage::Local, &signal)?,
            appel_systeme: declarer(APPEL_SYSTEME, Linkage::Import, &sept_rend)?,
            sur_pile: declarer(SUR_PILE, Linkage::Import, &deux)?,
            restaurateur: declarer(RESTAURATEUR, Linkage::Import, &zero)?,
        })
    } else {
        None
    };
    let avec_textes = textes::utilise_des_textes(g.m);
    // Windows : la case de chaque fonction importée, remplie au chargement.
    let mut kernel32 = HashMap::new();
    let mut windows = None;
    if linux.is_none() {
        for nom in KERNEL32 {
            if KERNEL32_TEXTES.contains(nom) && !avec_textes {
                continue;
            }
            let symbole = format!("{PREFIXE_IMPORTATION}{nom}");
            let id = g.module.declare_data(&symbole, Linkage::Import, false, false).map_err(|e| format!("{symbole} : {e}"))?;
            kernel32.insert(*nom, id);
        }
        let mut sig = g.module.make_signature();
        sig.params.push(AbiParam::new(types::I64));
        sig.returns.push(AbiParam::new(types::I32));
        let exception = g.module.declare_function("fari_exception", Linkage::Local, &sig).map_err(|e| format!("fari_exception : {e}"))?;
        let console = g.module.declare_function("fari_ecrire_console", Linkage::Local, &trois_rend).map_err(|e| format!("fari_ecrire_console : {e}"))?;
        windows = Some(SoutienWindows { exception, console });
    }
    let modulo_reel = if calcule_des_restes(g.m) {
        Some(g.module.declare_function("fari_modulo_reel", Linkage::Local, &deux_rend).map_err(|e| format!("fari_modulo_reel : {e}"))?)
    } else {
        None
    };
    let reel = if affiche_des_reels(g.m) {
        let mut declarer = |nom: &str, sig: &Signature| g.module.declare_function(nom, Linkage::Local, sig).map_err(|e| format!("{nom} : {e}"));
        Some(Reels {
            reel: declarer("fari_reel", &deux_rend)?,
            naturel: declarer("fari_naturel", &deux_rend)?,
            chiffres: declarer("fari_chiffres", &trois)?,
        })
    } else {
        None
    };
    // L'état de l'allocateur des textes suit les variables globales.
    let fin_globales = CTX_GLOBALES as usize + 8 * g.m.globales.len();
    let textes = if avec_textes {
        Some(textes::declarer(g, fin_globales as i32, instrumentation, textes::besoins(g.m))?)
    } else {
        None
    };
    // Des zéros écrits (pas de `.bss`) : un segment modifiable ordinaire.
    let nom = "fari_contexte";
    let contexte = g.module.declare_data(nom, Linkage::Local, true, false).map_err(|e| format!("{nom} : {e}"))?;
    let mut d = DataDescription::new();
    let taille = fin_globales + if avec_textes { textes::TAILLE_ETAT } else { 0 };
    d.define(vec![0; taille].into_boxed_slice());
    d.set_align(16);
    g.module.define_data(contexte, &d).map_err(|e| format!("{nom} : {e}"))?;
    Ok(Soutien {
        contexte,
        copier: ids[0],
        entier: ids[1],
        ecrire_ligne: ids[2],
        puissance: ids[3],
        ecrire: ids[4],
        rapport: ids[5],
        lancer: ids[6],
        demarrage: ids[7],
        linux,
        kernel32,
        windows,
        reel,
        modulo_reel,
        textes,
    })
}

/// Construction des fonctions de soutien.
struct Soutiens<'g, 'm> {
    g: &'g mut Generateur<'m>,
    s: Soutien,
    sys: Systeme,
    /// Octets constants (messages) déjà créés.
    constantes: HashMap<Vec<u8>, DataId>,
    ctx: Context,
    fctx: FunctionBuilderContext,
}

/// Références d'une fonction en construction.
struct Outils<'a, 'm> {
    g: &'a mut Generateur<'m>,
    s: &'a Soutien,
    /// Numéros des appels système (Linux) ; `None` sous Windows.
    appels: Option<&'a Appels>,
    fonctions: HashMap<FuncId, ir::FuncRef>,
    donnees: HashMap<DataId, ir::GlobalValue>,
}

impl<'a> Outils<'a, '_> {
    /// Numéros des appels système : seulement sous Linux.
    fn a(&self) -> &'a Appels {
        self.appels.expect("appel système hors de Linux")
    }

    fn linux(&self) -> &'a SoutienLinux {
        self.s.linux.as_ref().expect("soutien de Linux")
    }

    /// Fonction appelée ou dont on prend l'adresse ; toujours proche (les
    /// morceaux écrits à la main aussi) : relative au compteur ordinal.
    fn fonction(&mut self, b: &mut FunctionBuilder, f: FuncId) -> ir::FuncRef {
        if let Some(r) = self.fonctions.get(&f) {
            return *r;
        }
        let r = self.g.module.declare_func_in_func(f, b.func);
        b.func.dfg.ext_funcs[r].colocated = true;
        self.fonctions.insert(f, r);
        r
    }

    fn appeler(&mut self, b: &mut FunctionBuilder, f: FuncId, args: &[ir::Value]) -> Vec<ir::Value> {
        let r = self.fonction(b, f);
        let appel = b.ins().call(r, args);
        b.inst_results(appel).to_vec()
    }

    fn adresse_fonction(&mut self, b: &mut FunctionBuilder, f: FuncId) -> ir::Value {
        let r = self.fonction(b, f);
        b.ins().func_addr(types::I64, r)
    }

    fn adresse(&mut self, b: &mut FunctionBuilder, d: DataId) -> ir::Value {
        let gv = match self.donnees.get(&d) {
            Some(gv) => *gv,
            None => {
                let gv = self.g.module.declare_data_in_func(d, b.func);
                self.donnees.insert(d, gv);
                gv
            }
        };
        b.ins().symbol_value(types::I64, gv)
    }

    fn contexte(&mut self, b: &mut FunctionBuilder) -> ir::Value {
        let c = self.s.contexte;
        self.adresse(b, c)
    }

    /// Appel système `n` (arguments manquants : 0).
    fn sys(&mut self, b: &mut FunctionBuilder, n: i64, args: &[ir::Value]) -> ir::Value {
        let mut tous = vec![b.ins().iconst(types::I64, n)];
        tous.extend_from_slice(args);
        while tous.len() < 7 {
            tous.push(b.ins().iconst(types::I64, 0));
        }
        let f = self.linux().appel_systeme;
        self.appeler(b, f, &tous)[0]
    }

    /// Windows : appelle la fonction `nom` de kernel32 par sa case dans la
    /// table des importations (`__imp_nom`, remplie au chargement), adressée
    /// relativement au compteur ordinal comme le reste : aucune adresse
    /// absolue dans le code.
    fn kernel32(&mut self, b: &mut FunctionBuilder, nom: &str, params: &[ir::Type], retour: Option<ir::Type>, args: &[ir::Value]) -> Option<ir::Value> {
        let id = *self.s.kernel32.get(nom).unwrap_or_else(|| panic!("{nom} n'est pas dans KERNEL32"));
        let gv = match self.donnees.get(&id) {
            Some(gv) => *gv,
            None => {
                let gv = self.g.module.declare_data_in_func(id, b.func);
                // Proche (dans l'image), bien que définie par l'éditeur de liens.
                if let ir::GlobalValueData::Symbol { colocated, .. } = &mut b.func.global_values[gv] {
                    *colocated = true;
                }
                self.donnees.insert(id, gv);
                gv
            }
        };
        let case = b.ins().symbol_value(types::I64, gv);
        let f = b.ins().load(types::I64, MEM, case, 0);
        let mut sig = self.g.module.make_signature();
        sig.params.extend(params.iter().map(|t| AbiParam::new(*t)));
        sig.returns.extend(retour.map(AbiParam::new));
        let sig = b.import_signature(sig);
        let appel = b.ins().call_indirect(sig, f, args);
        b.inst_results(appel).first().copied()
    }

    /// Fin du programme avec le code `code` (ne revient pas).
    fn sortir(&mut self, b: &mut FunctionBuilder, code: i64) {
        match self.appels {
            Some(a) => {
                let c = b.ins().iconst(types::I64, code);
                self.sys(b, a.exit_group, &[c]);
            }
            None => {
                let c = b.ins().iconst(types::I32, code);
                self.kernel32(b, "ExitProcess", &[types::I32], None, &[c]);
            }
        }
        b.ins().trap(ir::TrapCode::unwrap_user(1));
    }

    /// Zone de `taille` octets sur la pile.
    fn zone(&mut self, b: &mut FunctionBuilder, taille: u32) -> ir::Value {
        let z = b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, taille, 4));
        b.ins().stack_addr(types::I64, z, 0)
    }
}

/// Ligne construite dans une zone de la pile.
struct Ligne {
    debut: ir::Value,
    pos: Variable,
}

impl Ligne {
    fn nouvelle(b: &mut FunctionBuilder, debut: ir::Value) -> Ligne {
        let pos = b.declare_var(types::I64);
        b.def_var(pos, debut);
        Ligne { debut, pos }
    }

    /// Ajoute `n` octets lus à `adresse`.
    fn octets(&self, b: &mut FunctionBuilder, o: &mut Outils, adresse: ir::Value, n: ir::Value) {
        let pos = b.use_var(self.pos);
        let f = o.s.copier;
        o.appeler(b, f, &[pos, adresse, n]);
        let suite = b.ins().iadd(pos, n);
        b.def_var(self.pos, suite);
    }

    fn entier(&self, b: &mut FunctionBuilder, o: &mut Outils, v: ir::Value) {
        let pos = b.use_var(self.pos);
        let f = o.s.entier;
        let n = o.appeler(b, f, &[pos, v])[0];
        let suite = b.ins().iadd(pos, n);
        b.def_var(self.pos, suite);
    }

    /// Ajoute le réel aux bits `v`, écrit comme par `dist` ; sans son « .0 »
    /// final avec `sans_decimale` (réel entier).
    fn reel(&self, b: &mut FunctionBuilder, o: &mut Outils, v: ir::Value, sans_decimale: bool) {
        let pos = b.use_var(self.pos);
        let f = o.s.reel.as_ref().expect("réels affichés").reel;
        let mut n = o.appeler(b, f, &[pos, v])[0];
        if sans_decimale {
            n = b.ins().iadd_imm_s(n, -2);
        }
        let suite = b.ins().iadd(pos, n);
        b.def_var(self.pos, suite);
    }

    /// Ajoute un texte constant du module (en-tête, longueur, octets) dont
    /// l'adresse est `t`.
    fn texte(&self, b: &mut FunctionBuilder, o: &mut Outils, t: ir::Value) {
        let n = b.ins().load(types::I64, MEM, t, 8);
        let octets = b.ins().iadd_imm_s(t, 16);
        self.octets(b, o, octets, n);
    }

    /// Longueur de la ligne.
    fn longueur(&self, b: &mut FunctionBuilder) -> ir::Value {
        let pos = b.use_var(self.pos);
        b.ins().isub(pos, self.debut)
    }
}

impl Soutiens<'_, '_> {
    fn definir(&mut self, options: &Options) -> Result<(), String> {
        let s = self.s.clone();
        self.fonction(s.copier, |b, p, _| copier(b, p))?;
        self.fonction(s.entier, entier)?;
        self.fonction(s.ecrire, ecrire)?;
        self.fonction(s.ecrire_ligne, ecrire_ligne)?;
        self.fonction(s.puissance, |b, p, _| puissance(b, p))?;
        if let Some(f) = s.modulo_reel {
            self.fonction(f, |b, p, _| modulo_reel::modulo_reel(b, p))?;
        }
        if let Some(r) = &s.reel {
            self.fonction(r.chiffres, |b, p, _| affichage_reel::chiffres(b, p))?;
            self.fonction(r.naturel, |b, p, o| {
                let c = o.fonction(b, r.chiffres);
                affichage_reel::naturel(b, p, c)
            })?;
            self.fonction(r.reel, |b, p, o| {
                let (n, c) = (o.fonction(b, r.naturel), o.fonction(b, r.chiffres));
                affichage_reel::reel(b, p, n, c)
            })?;
        }
        let rapport = Rapport::pour(self.g.m)?;
        let constantes = rapport.constantes(self)?;
        self.fonction(s.rapport, |b, p, o| rapport.construire(b, p, o, &constantes))?;
        if let Some(t) = &s.textes {
            textes::definir(self, t, &options.emplacements)?;
        }
        let principale = self.g.fonctions[self.g.m.principale.0 as usize];
        // Textes, listes et dictionnaires des variables globales, avec leur
        // fonction de relâchement.
        let mut globales_textes: Vec<(i32, FuncId)> = Vec::new();
        if let Some(t) = &s.textes {
            for (i, ty) in self.g.m.globales.iter().enumerate() {
                let f = match ty {
                    fir::Type::Texte => t.relacher,
                    fir::Type::Liste(e) => t
                        .listes
                        .as_ref()
                        .and_then(|l| l.relacher.get(&listes::Espece::de(*e)).copied())
                        .ok_or("listes sans soutien")?,
                    fir::Type::Dict(e) => t
                        .dicts
                        .as_ref()
                        .and_then(|d| d.relacher.get(&dicts::Espece::de(*e)).copied())
                        .ok_or("dictionnaires sans soutien")?,
                    _ => continue,
                };
                globales_textes.push((CTX_GLOBALES + 8 * i as i32, f));
            }
        }
        let lit_des_cles = rapport.codes.contains(&CODE_CLE);
        self.fonction(s.lancer, |b, _, o| lancer(b, o, principale, &globales_textes, lit_des_cles))?;
        match &s.linux {
            Some(l) => {
                let pile = self.constante(DEBORDEMENT_DEBUT.as_bytes())?;
                let pile_fin = self.constante(DEBORDEMENT_FIN.as_bytes())?;
                self.fonction(l.signal, |b, p, o| signal(b, p, o, pile, pile_fin))?;
                self.fonction(s.demarrage, |b, _, o| demarrage(b, o))?;
            }
            None => {
                let pile = self.constante(DEBORDEMENT_DEBUT.as_bytes())?;
                let pile_fin = self.constante(DEBORDEMENT_FIN_WINDOWS.as_bytes())?;
                let w = s.windows.clone().expect("soutien de Windows");
                self.fonction(w.exception, |b, p, o| exception_windows(b, p, o, pile, pile_fin))?;
                self.fonction(w.console, ecrire_console)?;
                self.fonction(s.demarrage, |b, _, o| demarrage_windows(b, o))?;
            }
        }
        Ok(())
    }

    /// Octets constants (lecture seule), partagés.
    fn constante(&mut self, octets: &[u8]) -> Result<DataId, String> {
        if let Some(id) = self.constantes.get(octets) {
            return Ok(*id);
        }
        let nom = format!("fari_c{}", self.constantes.len());
        let id = self.g.module.declare_data(&nom, Linkage::Local, false, false).map_err(|e| format!("{nom} : {e}"))?;
        let mut d = DataDescription::new();
        d.define(octets.to_vec().into_boxed_slice());
        self.g.module.define_data(id, &d).map_err(|e| format!("{nom} : {e}"))?;
        self.constantes.insert(octets.to_vec(), id);
        Ok(id)
    }

    /// Définit la fonction `id` : `corps` reçoit ses paramètres.
    fn fonction(&mut self, id: FuncId, corps: impl FnOnce(&mut FunctionBuilder, &[ir::Value], &mut Outils)) -> Result<(), String> {
        self.ctx.clear();
        let decl = self.g.module.declarations().get_function_decl(id);
        let nom = decl.linkage_name(id).into_owned();
        self.ctx.func.signature = decl.signature.clone();
        self.ctx.func.name = UserFuncName::user(0, id.as_u32());
        {
            let mut b = FunctionBuilder::new(&mut self.ctx.func, &mut self.fctx);
            let entree = b.create_block();
            b.append_block_params_for_function_params(entree);
            b.switch_to_block(entree);
            let params = b.block_params(entree).to_vec();
            let appels = match &self.sys {
                Systeme::Linux(a) => Some(a),
                Systeme::Windows => None,
            };
            let mut o = Outils { g: &mut *self.g, s: &self.s, appels, fonctions: HashMap::new(), donnees: HashMap::new() };
            corps(&mut b, &params, &mut o);
            b.seal_all_blocks();
            b.finalize(self.g.module.isa().frontend_config());
        }
        self.g
            .module
            .define_function(id, &mut self.ctx)
            .map_err(|e| format!("{nom} : {}", super::erreur_cranelift(&e, &self.ctx)))?;
        Ok(())
    }
}

/// `fari_copier(destination, source, n)` : `n` octets, de zones disjointes.
fn copier(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (dst, src, n) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let drapeaux = MemFlagsData::new().with_notrap();
    // Par mots de 8 octets (les deux zones ne se chevauchent jamais), puis
    // le reste octet par octet.
    let (mots, mot, octets, octet, fin) = (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(mots, i64_);
    b.append_block_param(octets, i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(mots, &[ir::BlockArg::Value(zero)]);
    b.switch_to_block(mots);
    let i = b.block_params(mots)[0];
    let apres = b.ins().iadd_imm_s(i, 8);
    let plein = b.ins().icmp(IntCC::SignedLessThanOrEqual, apres, n);
    b.ins().brif(plein, mot, &[], octets, &[ir::BlockArg::Value(i)]);
    b.switch_to_block(mot);
    let de = b.ins().iadd(src, i);
    let vers = b.ins().iadd(dst, i);
    let v = b.ins().load(i64_, drapeaux, de, 0);
    b.ins().store(drapeaux, v, vers, 0);
    b.ins().jump(mots, &[ir::BlockArg::Value(apres)]);
    b.switch_to_block(octets);
    let i = b.block_params(octets)[0];
    let reste = b.ins().icmp(IntCC::SignedLessThan, i, n);
    b.ins().brif(reste, octet, &[], fin, &[]);
    b.switch_to_block(octet);
    let de = b.ins().iadd(src, i);
    let vers = b.ins().iadd(dst, i);
    let o = b.ins().uload8(types::I32, drapeaux, de, 0);
    b.ins().istore8(drapeaux, o, vers, 0);
    let suivant = b.ins().iadd_imm_s(i, 1);
    b.ins().jump(octets, &[ir::BlockArg::Value(suivant)]);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// `fari_entier(destination, v) -> n` : `v` en décimal (`-` compris),
/// chiffres écrits à l'envers dans une zone, puis copiés.
fn entier(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils) {
    let (dst, v) = (p[0], p[1]);
    let tampon = o.zone(b, CHIFFRES_MAX);
    let negatif = b.ins().icmp_imm_s(IntCC::SignedLessThan, v, 0);
    // Valeur absolue, sans signe : -i64::MIN reste 2^63 en non signé.
    let oppose = b.ins().ineg(v);
    let u = b.ins().select(negatif, oppose, v);
    let boucle = b.create_block();
    b.append_block_param(boucle, types::I64);
    b.append_block_param(boucle, types::I64);
    let apres = b.create_block();
    b.append_block_param(apres, types::I64);
    let signe = b.create_block();
    let copie = b.create_block();
    b.append_block_param(copie, types::I64);
    let fin = b.ins().iconst(types::I64, i64::from(CHIFFRES_MAX));
    b.ins().jump(boucle, &[ir::BlockArg::Value(u), ir::BlockArg::Value(fin)]);

    b.switch_to_block(boucle);
    let (u, i) = (b.block_params(boucle)[0], b.block_params(boucle)[1]);
    let i = b.ins().iadd_imm_s(i, -1);
    let q = b.ins().udiv_imm_u(u, 10);
    let dix_q = b.ins().imul_imm_s(q, 10);
    let chiffre = b.ins().isub(u, dix_q);
    let caractere = b.ins().iadd_imm_s(chiffre, i64::from(b'0'));
    let ou = b.ins().iadd(tampon, i);
    b.ins().istore8(MemFlagsData::new().with_notrap(), caractere, ou, 0);
    let encore = b.ins().icmp_imm_s(IntCC::NotEqual, q, 0);
    b.ins().brif(encore, boucle, &[ir::BlockArg::Value(q), ir::BlockArg::Value(i)], apres, &[ir::BlockArg::Value(i)]);

    b.switch_to_block(apres);
    let i = b.block_params(apres)[0];
    b.ins().brif(negatif, signe, &[], copie, &[ir::BlockArg::Value(i)]);

    b.switch_to_block(signe);
    let j = b.ins().iadd_imm_s(i, -1);
    let ou = b.ins().iadd(tampon, j);
    let moins = b.ins().iconst(types::I32, i64::from(b'-'));
    b.ins().istore8(MemFlagsData::new().with_notrap(), moins, ou, 0);
    b.ins().jump(copie, &[ir::BlockArg::Value(j)]);

    b.switch_to_block(copie);
    let i = b.block_params(copie)[0];
    let debut = b.ins().iadd(tampon, i);
    let fin = b.ins().iconst(types::I64, i64::from(CHIFFRES_MAX));
    let n = b.ins().isub(fin, i);
    let f = o.s.copier;
    o.appeler(b, f, &[dst, debut, n]);
    b.ins().return_(&[n]);
}

/// `fari_ecrire(fd, adresse, n) -> 0 ou -errno` : tout écrire, en
/// reprenant après une interruption (EINTR) ou une écriture partielle.
fn ecrire(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils) {
    if o.appels.is_none() {
        return ecrire_windows(b, p, o);
    }
    let fd = p[0];
    let boucle = b.create_block();
    b.append_block_param(boucle, types::I64);
    b.append_block_param(boucle, types::I64);
    let suite = b.create_block();
    let avance = b.create_block();
    let echec = b.create_block();
    let fin = b.create_block();
    b.ins().jump(boucle, &[ir::BlockArg::Value(p[1]), ir::BlockArg::Value(p[2])]);

    b.switch_to_block(boucle);
    let (adresse, n) = (b.block_params(boucle)[0], b.block_params(boucle)[1]);
    let w = o.a().write;
    let r = o.sys(b, w, &[fd, adresse, n]);
    let interrompu = b.ins().icmp_imm_s(IntCC::Equal, r, -EINTR);
    b.ins().brif(interrompu, boucle, &[ir::BlockArg::Value(adresse), ir::BlockArg::Value(n)], suite, &[]);

    b.switch_to_block(suite);
    // Une erreur, ou rien d'écrit (ignoré, comme une erreur autre que EPIPE).
    let rate = b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, r, 0);
    b.ins().brif(rate, echec, &[], avance, &[]);

    b.switch_to_block(avance);
    let adresse = b.ins().iadd(adresse, r);
    let n = b.ins().isub(n, r);
    let reste = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, n, 0);
    b.ins().brif(reste, boucle, &[ir::BlockArg::Value(adresse), ir::BlockArg::Value(n)], fin, &[]);

    b.switch_to_block(echec);
    b.ins().return_(&[r]);
    b.switch_to_block(fin);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().return_(&[zero]);
}

/// Windows : `fari_ecrire(fd, adresse, n) -> 0 ou -code` sur la sortie
/// standard (fd 1) ou d'erreur (fd 2), comme la bibliothèque de Rust (donc
/// le socle) : vers une console (GetConsoleMode réussit), le texte UTF-8
/// devient de l'UTF-16 (MultiByteToWideChar) écrit par WriteConsoleW, sans
/// toucher à la page de code ; ailleurs (fichier, tuyau), les octets tels
/// quels par WriteFile. Jusqu'à tout écrire ; un échec rend l'opposé du
/// code de GetLastError.
fn ecrire_windows(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils) {
    let (fd, adresse, n) = (p[0], p[1], p[2]);
    let (i32_, i64_) = (types::I32, types::I64);
    let moins_fd = b.ins().ineg(fd);
    let quelle = b.ins().iadd_imm_s(moins_fd, STD_INPUT_HANDLE);
    let quelle = b.ins().ireduce(i32_, quelle);
    let poignee = o.kernel32(b, "GetStdHandle", &[i32_], Some(i64_), &[quelle]).expect("HANDLE");
    let ecrits = o.zone(b, 4);
    let echec = b.create_block();
    let fin = b.create_block();
    let mode = o.zone(b, 4);
    let console = o.kernel32(b, "GetConsoleMode", &[i64_, i64_], Some(i32_), &[poignee, mode]).expect("BOOL");
    let (vers_console, boucle) = (b.create_block(), b.create_block());
    b.append_block_param(boucle, i64_);
    b.append_block_param(boucle, i64_);
    b.ins().brif(console, vers_console, &[], boucle, &[ir::BlockArg::Value(adresse), ir::BlockArg::Value(n)]);

    // Fichier ou tuyau.
    let (reussi, avance) = (b.create_block(), b.create_block());
    b.switch_to_block(boucle);
    let (adresse_f, n_f) = (b.block_params(boucle)[0], b.block_params(boucle)[1]);
    // Au plus 1 Gio par appel (le nombre d'octets est un DWORD).
    let plafond = b.ins().iconst(i64_, 1 << 30);
    let morceau = b.ins().umin(n_f, plafond);
    let morceau = b.ins().ireduce(i32_, morceau);
    let nul = b.ins().iconst(i64_, 0);
    let ok = o.kernel32(b, "WriteFile", &[i64_, i64_, i32_, i64_, i64_], Some(i32_), &[poignee, adresse_f, morceau, ecrits, nul]).expect("BOOL");
    b.ins().brif(ok, reussi, &[], echec, &[]);
    // Rien d'écrit sans erreur : arrêt (ignoré, comme une erreur autre que
    // le tuyau rompu).
    b.switch_to_block(reussi);
    let w = b.ins().uload32(MEM, ecrits, 0);
    let rien = b.ins().icmp_imm_s(IntCC::Equal, w, 0);
    b.ins().brif(rien, fin, &[], avance, &[]);
    b.switch_to_block(avance);
    let adresse_f = b.ins().iadd(adresse_f, w);
    let n_f = b.ins().isub(n_f, w);
    let reste = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, n_f, 0);
    b.ins().brif(reste, boucle, &[ir::BlockArg::Value(adresse_f), ir::BlockArg::Value(n_f)], fin, &[]);

    // Console : à part, pour que le tampon de la conversion ne pèse pas sur
    // la pile des autres écritures (le message de la pile épuisée a peu de
    // place).
    b.switch_to_block(vers_console);
    let console = o.s.windows.as_ref().expect("soutien de Windows").console;
    let r = o.appeler(b, console, &[poignee, adresse, n])[0];
    b.ins().return_(&[r]);

    b.switch_to_block(echec);
    let code = o.kernel32(b, "GetLastError", &[], Some(i32_), &[]).expect("DWORD");
    let code = b.ins().uextend(i64_, code);
    let r = b.ins().ineg(code);
    b.ins().return_(&[r]);

    b.switch_to_block(fin);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// Windows : `fari_ecrire_console(poignee, adresse, n) -> 0 ou -code`,
/// vers une console : le texte UTF-8 en UTF-16 (MultiByteToWideChar, sans
/// toucher à la page de code), écrit par WriteConsoleW, par morceaux d'au
/// plus MORCEAU_CONSOLE octets coupés entre deux caractères (chaque octet
/// donne au plus une unité UTF-16).
fn ecrire_console(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils) {
    let (poignee, adresse, n) = (p[0], p[1], p[2]);
    let (i8_, i32_, i64_) = (types::I8, types::I32, types::I64);
    let ecrits = o.zone(b, 4);
    let (echec, fin) = (b.create_block(), b.create_block());
    let tampon = o.zone(b, 2 * MORCEAU_CONSOLE as u32);
    let morceaux = b.create_block();
    b.append_block_param(morceaux, i64_);
    b.append_block_param(morceaux, i64_);
    b.ins().jump(morceaux, &[ir::BlockArg::Value(adresse), ir::BlockArg::Value(n)]);

    b.switch_to_block(morceaux);
    let (adresse_c, n_c) = (b.block_params(morceaux)[0], b.block_params(morceaux)[1]);
    let (couper, recul, convertir) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(recul, i64_);
    b.append_block_param(convertir, i64_);
    let vide = b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, n_c, 0);
    b.ins().brif(vide, fin, &[], couper, &[]);

    b.switch_to_block(couper);
    let plafond = b.ins().iconst(i64_, MORCEAU_CONSOLE);
    let m = b.ins().umin(n_c, plafond);
    b.ins().jump(recul, &[ir::BlockArg::Value(m)]);
    // Tant que l'octet qui suit le morceau continue un caractère
    // (10xxxxxx), le morceau recule d'un octet.
    b.switch_to_block(recul);
    let m = b.block_params(recul)[0];
    let (lire_suivant, reculer) = (b.create_block(), b.create_block());
    let coupe = b.ins().icmp(IntCC::UnsignedLessThan, m, n_c);
    b.ins().brif(coupe, lire_suivant, &[], convertir, &[ir::BlockArg::Value(m)]);
    b.switch_to_block(lire_suivant);
    let ou = b.ins().iadd(adresse_c, m);
    let octet = b.ins().load(i8_, MEM, ou, 0);
    let haut = b.ins().band_imm_u(octet, 0xC0);
    let suite = b.ins().icmp_imm_u(IntCC::Equal, haut, 0x80);
    b.ins().brif(suite, reculer, &[], convertir, &[ir::BlockArg::Value(m)]);
    b.switch_to_block(reculer);
    let m1 = b.ins().iadd_imm_s(m, -1);
    b.ins().jump(recul, &[ir::BlockArg::Value(m1)]);

    b.switch_to_block(convertir);
    let m = b.block_params(convertir)[0];
    let cp_utf8 = b.ins().iconst(i32_, CP_UTF8);
    let zero32 = b.ins().iconst(i32_, 0);
    let m32 = b.ins().ireduce(i32_, m);
    let place = b.ins().iconst(i32_, MORCEAU_CONSOLE);
    let k = o
        .kernel32(b, "MultiByteToWideChar", &[i32_, i32_, i64_, i32_, i64_, i32_], Some(i32_), &[cp_utf8, zero32, adresse_c, m32, tampon, place])
        .expect("int");
    let (unites, fin_morceau) = (b.create_block(), b.create_block());
    b.append_block_param(unites, i64_);
    b.append_block_param(unites, i64_);
    let k64 = b.ins().uextend(i64_, k);
    let rate = b.ins().icmp_imm_s(IntCC::Equal, k64, 0);
    b.ins().brif(rate, echec, &[], unites, &[ir::BlockArg::Value(tampon), ir::BlockArg::Value(k64)]);
    // WriteConsoleW jusqu'à toutes les unités.
    b.switch_to_block(unites);
    let (ptr, reste_u) = (b.block_params(unites)[0], b.block_params(unites)[1]);
    let reste32 = b.ins().ireduce(i32_, reste_u);
    let nul = b.ins().iconst(i64_, 0);
    let ok = o.kernel32(b, "WriteConsoleW", &[i64_, i64_, i32_, i64_, i64_], Some(i32_), &[poignee, ptr, reste32, ecrits, nul]).expect("BOOL");
    let (reussi_c, avance_c) = (b.create_block(), b.create_block());
    b.ins().brif(ok, reussi_c, &[], echec, &[]);
    b.switch_to_block(reussi_c);
    let w = b.ins().uload32(MEM, ecrits, 0);
    let rien = b.ins().icmp_imm_s(IntCC::Equal, w, 0);
    b.ins().brif(rien, fin, &[], avance_c, &[]);
    b.switch_to_block(avance_c);
    let deux_w = b.ins().ishl_imm_u(w, 1);
    let ptr = b.ins().iadd(ptr, deux_w);
    let reste_u = b.ins().isub(reste_u, w);
    let encore = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, reste_u, 0);
    b.ins().brif(encore, unites, &[ir::BlockArg::Value(ptr), ir::BlockArg::Value(reste_u)], fin_morceau, &[]);
    b.switch_to_block(fin_morceau);
    let adresse_c = b.ins().iadd(adresse_c, m);
    let n_c = b.ins().isub(n_c, m);
    b.ins().jump(morceaux, &[ir::BlockArg::Value(adresse_c), ir::BlockArg::Value(n_c)]);

    b.switch_to_block(echec);
    let code = o.kernel32(b, "GetLastError", &[], Some(i32_), &[]).expect("DWORD");
    let code = b.ins().uextend(i64_, code);
    let r = b.ins().ineg(code);
    b.ins().return_(&[r]);

    b.switch_to_block(fin);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_ecrire_ligne(ctx, adresse, n)` : sur la sortie standard. Un tuyau
/// fermé (EPIPE ; sous Windows, les codes de [`TUYAU_ROMPU_WINDOWS`]) lève
/// l'erreur « sortie fermée » ; les autres erreurs sont ignorées, comme
/// dans la runtime.
fn ecrire_ligne(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils) {
    let (ctx, adresse, n) = (p[0], p[1], p[2]);
    let un = b.ins().iconst(types::I64, 1);
    let f = o.s.ecrire;
    let r = o.appeler(b, f, &[un, adresse, n])[0];
    let ferme = if o.appels.is_some() {
        b.ins().icmp_imm_s(IntCC::Equal, r, -EPIPE)
    } else {
        let mut ferme = b.ins().iconst(types::I8, 0);
        for code in TUYAU_ROMPU_WINDOWS {
            let egal = b.ins().icmp_imm_s(IntCC::Equal, r, -code);
            ferme = b.ins().bor(ferme, egal);
        }
        ferme
    };
    let lever = b.create_block();
    let fin = b.create_block();
    b.ins().brif(ferme, lever, &[], fin, &[]);
    b.switch_to_block(lever);
    let code = b.ins().iconst(types::I64, CODE_SORTIE as i64);
    b.ins().store(MEM, code, ctx, CTX_CODE);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// `fari_puissance(ctx, a, b) -> a ** b` entre entiers typés, comme
/// `fari_runtime::entiers::puissance` (et `i64::checked_pow`, transcrit).
fn puissance(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (ctx, a, e) = (p[0], p[1], p[2]);
    let negatif = b.create_block();
    let b0 = b.create_block();
    let b1 = b.create_block();
    let b2 = b.create_block();
    let b3 = b.create_block();
    let b4 = b.create_block();
    let un_seul = b.create_block();
    let boucle = b.create_block();
    let impair = b.create_block();
    let impair_fin = b.create_block();
    let pair = b.create_block();
    let fin = b.create_block();
    let depasse = b.create_block();
    for bloc in [boucle, impair, impair_fin, pair] {
        for _ in 0..3 {
            b.append_block_param(bloc, types::I64);
        }
    }
    b.append_block_param(fin, types::I64);
    let arg = |v: &[ir::Value]| v.iter().map(|x| ir::BlockArg::Value(*x)).collect::<Vec<_>>();

    let lt0 = b.ins().icmp_imm_s(IntCC::SignedLessThan, e, 0);
    b.ins().brif(lt0, negatif, &[], b0, &[]);

    b.switch_to_block(negatif);
    let code = b.ins().iconst(types::I64, code_erreur::EXPOSANT_NEGATIF as i64);
    b.ins().store(MEM, code, ctx, CTX_CODE);
    b.ins().store(MEM, e, ctx, CTX_A);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().return_(&[zero]);

    // a = 0 : 1 si b = 0, sinon 0.
    b.switch_to_block(b0);
    let a0 = b.ins().icmp_imm_s(IntCC::Equal, a, 0);
    let zero_b = b.create_block();
    b.ins().brif(a0, zero_b, &[], b1, &[]);
    b.switch_to_block(zero_b);
    let e0 = b.ins().icmp_imm_s(IntCC::Equal, e, 0);
    let r = b.ins().uextend(types::I64, e0);
    b.ins().return_(&[r]);

    // a = 1 : 1.
    b.switch_to_block(b1);
    let a1 = b.ins().icmp_imm_s(IntCC::Equal, a, 1);
    b.ins().brif(a1, un_seul, &[], b2, &[]);
    b.switch_to_block(un_seul);
    let un = b.ins().iconst(types::I64, 1);
    b.ins().return_(&[un]);

    // a = -1 : ±1 selon la parité.
    b.switch_to_block(b2);
    let am1 = b.ins().icmp_imm_s(IntCC::Equal, a, -1);
    let moins_un = b.create_block();
    b.ins().brif(am1, moins_un, &[], b3, &[]);
    b.switch_to_block(moins_un);
    let parite = b.ins().band_imm_s(e, 1);
    let impair_v = b.ins().icmp_imm_s(IntCC::NotEqual, parite, 0);
    let m1 = b.ins().iconst(types::I64, -1);
    let p1 = b.ins().iconst(types::I64, 1);
    let r = b.ins().select(impair_v, m1, p1);
    b.ins().return_(&[r]);

    // Exposant hors de u32 : dépassement.
    b.switch_to_block(b3);
    let trop = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, e, i64::from(u32::MAX));
    b.ins().brif(trop, depasse, &[], b4, &[]);

    // checked_pow : exposant nul → 1 ; sinon carrés successifs.
    b.switch_to_block(b4);
    let e0 = b.ins().icmp_imm_s(IntCC::Equal, e, 0);
    let un = b.ins().iconst(types::I64, 1);
    b.ins().brif(e0, fin, &[ir::BlockArg::Value(un)], boucle, &arg(&[a, un, e]));

    b.switch_to_block(boucle);
    let (base, acc, exp) = (b.block_params(boucle)[0], b.block_params(boucle)[1], b.block_params(boucle)[2]);
    let bit = b.ins().band_imm_s(exp, 1);
    b.ins().brif(bit, impair, &arg(&[base, acc, exp]), pair, &arg(&[base, acc, exp]));

    b.switch_to_block(impair);
    let (base, acc, exp) = (b.block_params(impair)[0], b.block_params(impair)[1], b.block_params(impair)[2]);
    let (acc, deborde) = b.ins().smul_overflow(acc, base);
    b.ins().brif(deborde, depasse, &[], impair_fin, &arg(&[base, acc, exp]));

    b.switch_to_block(impair_fin);
    let (base, acc, exp) = (b.block_params(impair_fin)[0], b.block_params(impair_fin)[1], b.block_params(impair_fin)[2]);
    let dernier = b.ins().icmp_imm_s(IntCC::Equal, exp, 1);
    b.ins().brif(dernier, fin, &[ir::BlockArg::Value(acc)], pair, &arg(&[base, acc, exp]));

    b.switch_to_block(pair);
    let (base, acc, exp) = (b.block_params(pair)[0], b.block_params(pair)[1], b.block_params(pair)[2]);
    let exp = b.ins().ushr_imm_u(exp, 1);
    let (base, deborde) = b.ins().smul_overflow(base, base);
    b.ins().brif(deborde, depasse, &[], boucle, &arg(&[base, acc, exp]));

    b.switch_to_block(fin);
    let r = b.block_params(fin)[0];
    b.ins().return_(&[r]);

    b.switch_to_block(depasse);
    let code = b.ins().iconst(types::I64, (code_erreur::DEPASSEMENT | operation::PUISSANCE << 8) as i64);
    b.ins().store(MEM, code, ctx, CTX_CODE);
    b.ins().store(MEM, a, ctx, CTX_A);
    b.ins().store(MEM, e, ctx, CTX_B);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().return_(&[zero]);
}

/// `fari_lancer()` : le programme, puis la fin (code 0, 141 ou 1).
/// `lit_des_cles` : il peut lever [`CODE_CLE`].
fn lancer(b: &mut FunctionBuilder, o: &mut Outils, principale: FuncId, globales_textes: &[(i32, FuncId)], lit_des_cles: bool) {
    let ctx = o.contexte(b);
    o.appeler(b, principale, &[ctx]);
    if lit_des_cles {
        // Clé absente : le rapport d'abord, puis la clé est relâchée (avant
        // le bilan des fuites).
        let (absente, suite) = (b.create_block(), b.create_block());
        let code = b.ins().load(types::I64, MEM, ctx, CTX_CODE);
        let oui = b.ins().icmp_imm_s(IntCC::Equal, code, CODE_CLE as i64);
        b.ins().brif(oui, absente, &[], suite, &[]);
        b.switch_to_block(absente);
        let f = o.s.rapport;
        o.appeler(b, f, &[ctx]);
        let cle = b.ins().load(types::I64, MEM, ctx, CTX_A);
        let f = o.s.textes.as_ref().expect("une clé est un texte").relacher;
        o.appeler(b, f, &[ctx, cle]);
        b.ins().jump(suite, &[]);
        b.switch_to_block(suite);
    }
    // Les textes des variables globales, puis (mode instrumenté) le bilan
    // des fuites : quelle que soit la fin du programme.
    if let Some(t) = o.s.textes.clone() {
        for (d, relacher) in globales_textes {
            let v = b.ins().load(types::I64, MEM, ctx, *d);
            o.appeler(b, *relacher, &[ctx, v]);
        }
        if let Some(f) = t.bilan {
            o.appeler(b, f, &[ctx]);
        }
    }
    let code = b.ins().load(types::I64, MEM, ctx, CTX_CODE);
    let (ok, autre, sortie, erreur) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let rien = b.ins().icmp_imm_s(IntCC::Equal, code, 0);
    b.ins().brif(rien, ok, &[], autre, &[]);
    b.switch_to_block(ok);
    o.sortir(b, 0);
    b.switch_to_block(autre);
    let ferme = b.ins().icmp_imm_s(IntCC::Equal, code, CODE_SORTIE as i64);
    b.ins().brif(ferme, sortie, &[], erreur, &[]);
    b.switch_to_block(sortie);
    o.sortir(b, 141);
    b.switch_to_block(erreur);
    if lit_des_cles {
        // Son rapport est déjà fait.
        let (rapporter, fini) = (b.create_block(), b.create_block());
        let absente = b.ins().icmp_imm_s(IntCC::Equal, code, CODE_CLE as i64);
        b.ins().brif(absente, fini, &[], rapporter, &[]);
        b.switch_to_block(fini);
        o.sortir(b, 1);
        b.switch_to_block(rapporter);
    }
    let f = o.s.rapport;
    o.appeler(b, f, &[ctx]);
    o.sortir(b, 1);
}

/// Message de Rust quand la pile est épuisée, autour du numéro du fil.
const DEBORDEMENT_DEBUT: &str = "\nthread 'main' (";
const DEBORDEMENT_FIN: &str = ") has overflowed its stack\nfatal runtime error: stack overflow, aborting\n";
/// Sous Windows, la bibliothèque de Rust n'écrit que la première ligne.
const DEBORDEMENT_FIN_WINDOWS: &str = ") has overflowed its stack\n";

/// `fari_signal(signal, info, contexte)` : SIGSEGV ou SIGBUS. Dans la zone
/// de garde : message de Rust et arrêt par SIGABRT (code 134). Ailleurs :
/// action par défaut rétablie, la faute se reproduit au retour (comme le
/// gestionnaire de Rust).
fn signal(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, debut: DataId, fin: DataId) {
    let sig = b.ins().uextend(types::I64, p[0]);
    let info = p[1];
    let ctx = o.contexte(b);
    let adresse = b.ins().load(types::I64, MEM, info, SI_ADDR);
    let bas = b.ins().load(types::I64, MEM, ctx, CTX_GARDE_BAS);
    let haut = b.ins().load(types::I64, MEM, ctx, CTX_GARDE_HAUT);
    let apres_bas = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, adresse, bas);
    let avant_haut = b.ins().icmp(IntCC::UnsignedLessThan, adresse, haut);
    let dedans = b.ins().band(apres_bas, avant_haut);
    let (debordement, autre) = (b.create_block(), b.create_block());
    // Action par défaut : tout à zéro (SIG_DFL).
    let action = o.zone(b, 32);
    let zero = b.ins().iconst(types::I64, 0);
    for d in [0, 8, 16, 24] {
        b.ins().store(MEM, zero, action, d);
    }
    let huit = b.ins().iconst(types::I64, 8);
    b.ins().brif(dedans, debordement, &[], autre, &[]);

    b.switch_to_block(autre);
    let n = o.a().rt_sigaction;
    o.sys(b, n, &[sig, action, zero, huit]);
    b.ins().return_(&[]);

    b.switch_to_block(debordement);
    let taille = (DEBORDEMENT_DEBUT.len() + DEBORDEMENT_FIN.len()) as u32 + CHIFFRES_MAX;
    let zone = o.zone(b, taille);
    let ligne = Ligne::nouvelle(b, zone);
    let n = o.a().gettid;
    let fil = o.sys(b, n, &[]);
    let a = o.adresse(b, debut);
    let l = b.ins().iconst(types::I64, DEBORDEMENT_DEBUT.len() as i64);
    ligne.octets(b, o, a, l);
    ligne.entier(b, o, fil);
    let a = o.adresse(b, fin);
    let l = b.ins().iconst(types::I64, DEBORDEMENT_FIN.len() as i64);
    ligne.octets(b, o, a, l);
    let n = ligne.longueur(b);
    let deux = b.ins().iconst(types::I64, 2);
    let f = o.s.ecrire;
    o.appeler(b, f, &[deux, zone, n]);
    avorter_linux(b, o);
}

/// Linux : `abort()` de Rust — SIGABRT à l'action par défaut, débloqué,
/// envoyé à ce fil (code 134 vu du parent) ; ne revient pas.
fn avorter_linux(b: &mut FunctionBuilder, o: &mut Outils) {
    let action = o.zone(b, 32);
    let zero = b.ins().iconst(types::I64, 0);
    for d in [0, 8, 16, 24] {
        b.ins().store(MEM, zero, action, d);
    }
    let huit = b.ins().iconst(types::I64, 8);
    let abrt = b.ins().iconst(types::I64, SIGABRT);
    let n = o.a().rt_sigaction;
    o.sys(b, n, &[abrt, action, zero, huit]);
    let masque = o.zone(b, 8);
    let bit = b.ins().iconst(types::I64, 1 << (SIGABRT - 1));
    b.ins().store(MEM, bit, masque, 0);
    let debloquer = b.ins().iconst(types::I64, SIG_UNBLOCK);
    let n = o.a().rt_sigprocmask;
    o.sys(b, n, &[debloquer, masque, zero, huit]);
    let n = o.a().getpid;
    let processus = o.sys(b, n, &[]);
    let n = o.a().gettid;
    let fil = o.sys(b, n, &[]);
    let n = o.a().tgkill;
    o.sys(b, n, &[processus, fil, abrt]);
    o.sortir(b, 134);
}

/// `fari_demarrage()`, appelée par `_start`.
fn demarrage(b: &mut FunctionBuilder, o: &mut Outils) {
    let ctx = o.contexte(b);
    let zero = b.ins().iconst(types::I64, 0);
    let huit = b.ins().iconst(types::I64, 8);
    let restaurateur = o.linux().restaurateur;
    let restaurateur = o.adresse_fonction(b, restaurateur);
    let action = o.zone(b, 32);
    let poser = |b: &mut FunctionBuilder, gestionnaire: ir::Value, drapeaux: i64| {
        let drapeaux = b.ins().iconst(types::I64, drapeaux);
        b.ins().store(MEM, gestionnaire, action, 0);
        b.ins().store(MEM, drapeaux, action, 8);
        b.ins().store(MEM, restaurateur, action, 16);
        b.ins().store(MEM, zero, action, 24);
    };
    // SIGPIPE ignoré : un tuyau fermé fait échouer l'écriture (EPIPE).
    let ignorer = b.ins().iconst(types::I64, SIG_IGN);
    poser(b, ignorer, SA_RESTORER);
    let pipe = b.ins().iconst(types::I64, SIGPIPE);
    let n = o.a().rt_sigaction;
    o.sys(b, n, &[pipe, action, zero, huit]);

    // Pile de secours, zone de garde (sans accès), puis la grande pile.
    let taille = b.ins().iconst(types::I64, PILE_SIGNAL + GARDE + PILE);
    let prot = b.ins().iconst(types::I64, PROT_LECTURE_ECRITURE);
    let drapeaux = b.ins().iconst(types::I64, MAP_PRIVATE_ANONYMOUS_NORESERVE);
    let moins_un = b.ins().iconst(types::I64, -1);
    let n = o.a().mmap;
    let base = o.sys(b, n, &[zero, taille, prot, drapeaux, moins_un, zero]);
    let (garde, pile, signaux) = (b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(signaux, types::I64);
    let sans_pile = b.ins().iconst(types::I64, 0);
    // Échec : une adresse parmi les 4095 dernières (-errno).
    let rate = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, base, -4096);
    b.ins().brif(rate, signaux, &[ir::BlockArg::Value(sans_pile)], garde, &[]);

    b.switch_to_block(garde);
    let bas = b.ins().iadd_imm_s(base, PILE_SIGNAL);
    let taille_garde = b.ins().iconst(types::I64, GARDE);
    let n = o.a().mprotect;
    let r = o.sys(b, n, &[bas, taille_garde, zero]);
    // Sans zone de garde, pas de grande pile : celle du processus.
    b.ins().brif(r, signaux, &[ir::BlockArg::Value(sans_pile)], pile, &[]);

    b.switch_to_block(pile);
    let haut_garde = b.ins().iadd_imm_s(bas, GARDE);
    b.ins().store(MEM, bas, ctx, CTX_GARDE_BAS);
    b.ins().store(MEM, haut_garde, ctx, CTX_GARDE_HAUT);
    let secours = o.zone(b, 24);
    let taille_secours = b.ins().iconst(types::I64, PILE_SIGNAL);
    b.ins().store(MEM, base, secours, 0);
    b.ins().store(MEM, zero, secours, 8);
    b.ins().store(MEM, taille_secours, secours, 16);
    let n = o.a().sigaltstack;
    o.sys(b, n, &[secours, zero]);
    let haut = b.ins().iadd_imm_s(haut_garde, PILE);
    b.ins().jump(signaux, &[ir::BlockArg::Value(haut)]);

    // Gestionnaire de SIGSEGV et SIGBUS.
    b.switch_to_block(signaux);
    let haut = b.block_params(signaux)[0];
    let signal = o.linux().signal;
    let gestionnaire = o.adresse_fonction(b, signal);
    poser(b, gestionnaire, SA_SIGINFO | SA_ONSTACK | SA_RESTORER);
    for s in [SIGSEGV, SIGBUS] {
        let s = b.ins().iconst(types::I64, s);
        let n = o.a().rt_sigaction;
        o.sys(b, n, &[s, action, zero, huit]);
    }
    let lancer = o.s.lancer;
    let (grande, directe) = (b.create_block(), b.create_block());
    b.ins().brif(haut, grande, &[], directe, &[]);
    b.switch_to_block(grande);
    let f = o.adresse_fonction(b, lancer);
    let sur_pile = o.linux().sur_pile;
    o.appeler(b, sur_pile, &[f, haut]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
    b.switch_to_block(directe);
    o.appeler(b, lancer, &[]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
}

/// Windows : `fari_demarrage()`, point d'entrée de l'image. Le programme
/// tourne sur la pile du fil principal, réservée à 256 Mo par l'en-tête de
/// l'exécutable (comme le fil du socle). Comme la bibliothèque de Rust : un
/// gestionnaire d'exceptions pour la pile épuisée, et de la pile gardée
/// pour lui.
fn demarrage_windows(b: &mut FunctionBuilder, o: &mut Outils) {
    let (i32_, i64_) = (types::I32, types::I64);
    let exception = o.s.windows.as_ref().expect("soutien de Windows").exception;
    let gestionnaire = o.adresse_fonction(b, exception);
    // Appelé en dernier (premier argument nul), comme celui de Rust.
    let dernier = b.ins().iconst(i32_, 0);
    o.kernel32(b, "AddVectoredExceptionHandler", &[i32_, i64_], Some(i64_), &[dernier, gestionnaire]);
    let garantie = o.zone(b, 4);
    let taille = b.ins().iconst(i32_, PILE_GARANTIE);
    b.ins().store(MEM, taille, garantie, 0);
    o.kernel32(b, "SetThreadStackGuarantee", &[i64_], Some(i32_), &[garantie]);
    let lancer = o.s.lancer;
    o.appeler(b, lancer, &[]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
}

/// Windows : `fari_exception(pointeurs) -> EXCEPTION_CONTINUE_SEARCH (0)`,
/// le gestionnaire de la bibliothèque de Rust transcrit : pour une pile
/// épuisée, le message (`thread 'main' (fil) has overflowed its stack`) ;
/// puis la main au suivant, et Windows arrête le processus avec le code de
/// l'exception (0xC00000FD).
fn exception_windows(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, debut: DataId, fin: DataId) {
    let (i32_, i64_) = (types::I32, types::I64);
    // EXCEPTION_POINTERS { ExceptionRecord, ContextRecord } ;
    // EXCEPTION_RECORD { ExceptionCode : DWORD, … }.
    let enregistrement = b.ins().load(i64_, MEM, p[0], 0);
    let code = b.ins().uload32(MEM, enregistrement, 0);
    let debordement = b.ins().icmp_imm_u(IntCC::Equal, code, EXCEPTION_STACK_OVERFLOW);
    let (message, suite) = (b.create_block(), b.create_block());
    b.ins().brif(debordement, message, &[], suite, &[]);

    b.switch_to_block(message);
    let taille = (DEBORDEMENT_DEBUT.len() + DEBORDEMENT_FIN_WINDOWS.len()) as u32 + CHIFFRES_MAX;
    let zone = o.zone(b, taille);
    let ligne = Ligne::nouvelle(b, zone);
    let fil = o.kernel32(b, "GetCurrentThreadId", &[], Some(i32_), &[]).expect("DWORD");
    let fil = b.ins().uextend(i64_, fil);
    let a = o.adresse(b, debut);
    let l = b.ins().iconst(i64_, DEBORDEMENT_DEBUT.len() as i64);
    ligne.octets(b, o, a, l);
    ligne.entier(b, o, fil);
    let a = o.adresse(b, fin);
    let l = b.ins().iconst(i64_, DEBORDEMENT_FIN_WINDOWS.len() as i64);
    ligne.octets(b, o, a, l);
    let n = ligne.longueur(b);
    let deux = b.ins().iconst(i64_, 2);
    let f = o.s.ecrire;
    o.appeler(b, f, &[deux, zone, n]);
    b.ins().jump(suite, &[]);

    b.switch_to_block(suite);
    let continuer = b.ins().iconst(i32_, 0);
    b.ins().return_(&[continuer]);
}

/// Rapport d'erreur (`✦ Sagrament rompu — [fichier] Ligne N — message`),
/// réduit aux erreurs que le programme peut lever.
struct Rapport {
    /// Fichiers (programme, modules) : leurs noms bout à bout, et pour
    /// chacun (début, longueur).
    noms: Vec<u8>,
    fichiers: Vec<(u32, u32)>,
    /// Codes d'erreur possibles (dépassements : avec l'opération).
    codes: BTreeSet<u64>,
    /// Longueur du plus long message texte (avec sa suggestion).
    texte_max: usize,
    /// Longueur des deux textes les plus longs d'un message avec une valeur
    /// ([`CODE_VALEUR`]).
    valeur_max: usize,
}

const RAPPORT_DEBUT: &str = "✦ Sagrament rompu — [";
const DEPASSEMENT: &str = "Dépassement : ";
const DEPASSEMENT_FIN: &str = " ne tient pas dans un entier de 64 bits (entier typé).";
const EXPOSANT: &str = "Puissance d'entiers typés : l'exposant ";
const EXPOSANT_FIN: &str = " est négatif (écrire des réels pour un résultat fractionnaire).";
const INDEX: &str = "Index ";
const INDEX_FIN: &str = " hors bornes.";
const INDEX_LONGUEUR: &str = " hors bornes (longueur ";
const INDEX_LONGUEUR_FIN: &str = ").";
const POP_INDICE: &str = "pop(): indice ";
const POP_INDICE_MILIEU: &str = " hors limites (liste de ";
const POP_INDICE_FIN: &str = " élément(s)).";
const CLE: &str = "Clé '";
const CLE_FIN: &str = "' introuvable.";
const INDICE: &str = "\n  ↳ Vouliez-vous dire « ";
const INDICE_FIN: &str = " » ?";

/// Symbole d'une opération dans un message de dépassement.
fn symbole(op: u64) -> &'static str {
    match op {
        operation::AJOUTER => "+",
        operation::SOUSTRAIRE => "-",
        operation::MULTIPLIER => "*",
        operation::DIVISER_ENTIER => "//",
        operation::MODULO => "%",
        _ => "**",
    }
}

/// Message fixe d'un code d'erreur.
fn message_fixe(code: u64) -> Option<&'static str> {
    match code {
        code_erreur::DIVISION_PAR_ZERO => Some("Division par zéro."),
        code_erreur::DIVISION_ENTIERE_PAR_ZERO => Some("Division entière par zéro."),
        code_erreur::MODULO_PAR_ZERO => Some("Modulo par zéro."),
        code_erreur::CESSAR_HORS_BOUCLE => Some("'cessar' en dehors d'une boucle."),
        code_erreur::AVANT_HORS_BOUCLE => Some("'avant' en dehors d'une boucle."),
        CODE_POP_VIDE => Some("pop(): liste vide."),
        _ => None,
    }
}

/// Constantes du rapport, créées avant de construire la fonction.
struct Constantes {
    debut: DataId,
    noms: DataId,
    fichiers: DataId,
    morceaux: HashMap<&'static str, DataId>,
}

impl Rapport {
    fn pour(m: &fir::Module) -> Result<Rapport, String> {
        let mut noms = Vec::new();
        let mut fichiers = Vec::new();
        for f in m.textes[m.fichier.0 as usize].split('\0') {
            fichiers.push((noms.len() as u32, f.len() as u32));
            noms.extend_from_slice(f.as_bytes());
        }
        let mut codes = BTreeSet::new();
        let mut texte_max = 0;
        let mut valeur_max = 0;
        let depasse = |op: u64| code_erreur::DEPASSEMENT | op << 8;
        for f in &m.fonctions {
            for b in &f.blocs {
                for i in &b.instrs {
                    match i {
                        fir::Instr::OpEntier { op, .. } => match op {
                            fir::OpEntier::Ajouter => { codes.insert(depasse(operation::AJOUTER)); }
                            fir::OpEntier::Soustraire => { codes.insert(depasse(operation::SOUSTRAIRE)); }
                            fir::OpEntier::Multiplier => { codes.insert(depasse(operation::MULTIPLIER)); }
                            fir::OpEntier::DiviserPlancher => {
                                codes.insert(depasse(operation::DIVISER_ENTIER));
                                codes.insert(code_erreur::DIVISION_ENTIERE_PAR_ZERO);
                            }
                            fir::OpEntier::Modulo => { codes.insert(code_erreur::MODULO_PAR_ZERO); }
                            fir::OpEntier::Puissance => {
                                codes.insert(depasse(operation::PUISSANCE));
                                codes.insert(code_erreur::EXPOSANT_NEGATIF);
                            }
                        },
                        fir::Instr::NegEntier { .. } => { codes.insert(depasse(code_erreur::NEGATION)); }
                        fir::Instr::DivEntiers { .. } | fir::Instr::OpReel { op: fir::OpReel::Diviser, .. } => {
                            codes.insert(code_erreur::DIVISION_PAR_ZERO);
                        }
                        fir::Instr::OpReel { op: fir::OpReel::Modulo, .. } => {
                            codes.insert(code_erreur::MODULO_PAR_ZERO);
                        }
                        fir::Instr::IndexTexte { .. } => { codes.insert(CODE_INDEX); }
                        fir::Instr::RemplacerCaractere { .. } | fir::Instr::EcrireListe { .. } => {
                            codes.insert(CODE_INDEX_LONGUEUR);
                        }
                        fir::Instr::LireListe { .. } => { codes.insert(CODE_INDEX); }
                        fir::Instr::LireDict { .. } => { codes.insert(CODE_CLE); }
                        fir::Instr::RetirerListe { indice, .. } => {
                            codes.insert(CODE_POP_VIDE);
                            if indice.is_some() {
                                codes.insert(CODE_POP_INDICE);
                            }
                        }
                        fir::Instr::LeverAvecValeur { avant, valeur, apres, sans_decimale, .. } => {
                            let t = |x: &fir::Texte| m.textes[x.0 as usize].len();
                            let genre = match (f.type_de(*valeur), sans_decimale) {
                                (fir::Type::Reel, true) => VALEUR_REEL_SANS_DECIMALE,
                                (fir::Type::Reel, false) => VALEUR_REEL,
                                _ => VALEUR_ENTIER,
                            };
                            codes.insert(CODE_VALEUR | genre << 8);
                            valeur_max = valeur_max.max(t(avant) + t(apres));
                        }
                        fir::Instr::Lever { erreur, .. } => match erreur {
                            fir::Erreur::CessarHorsBoucle => { codes.insert(code_erreur::CESSAR_HORS_BOUCLE); }
                            fir::Erreur::AvantHorsBoucle => { codes.insert(code_erreur::AVANT_HORS_BOUCLE); }
                            fir::Erreur::Message { message, indice } => {
                                let t = |x: &fir::Texte| m.textes[x.0 as usize].len();
                                codes.insert(code_erreur::MESSAGE);
                                let indice = indice.as_ref().map_or(0, |x| INDICE.len() + t(x) + INDICE_FIN.len());
                                texte_max = texte_max.max(t(message) + indice);
                            }
                        },
                        _ => {}
                    }
                }
            }
        }
        Ok(Rapport { noms, fichiers, codes, texte_max, valeur_max })
    }

    /// Taille la plus grande du rapport (saut de ligne final compris).
    fn taille(&self) -> u32 {
        let nom = self.fichiers.iter().map(|f| f.1 as usize).max().unwrap_or(0);
        let chiffres = CHIFFRES_MAX as usize;
        let message = self
            .codes
            .iter()
            .map(|c| match *c {
                code_erreur::MESSAGE => self.texte_max,
                c if c & 0xFF == CODE_VALEUR => {
                    self.valeur_max + if c >> 8 == VALEUR_ENTIER { chiffres } else { affichage_reel::TAILLE_REEL as usize }
                }
                code_erreur::EXPOSANT_NEGATIF => EXPOSANT.len() + chiffres + EXPOSANT_FIN.len(),
                CODE_INDEX => INDEX.len() + chiffres + INDEX_FIN.len(),
                CODE_INDEX_LONGUEUR => INDEX.len() + 2 * chiffres + INDEX_LONGUEUR.len() + INDEX_LONGUEUR_FIN.len(),
                CODE_POP_INDICE => POP_INDICE.len() + 2 * chiffres + POP_INDICE_MILIEU.len() + POP_INDICE_FIN.len(),
                // La clé n'y est pas : elle est écrite à part.
                CODE_CLE => CLE.len() + CLE_FIN.len(),
                c if c & 0xFF == code_erreur::DEPASSEMENT => DEPASSEMENT.len() + 2 * chiffres + 6 + DEPASSEMENT_FIN.len(),
                c => message_fixe(c).map_or(0, str::len),
            })
            .max()
            .unwrap_or(0);
        (RAPPORT_DEBUT.len() + nom + "] Ligne ".len() + chiffres + " — ".len() + message + 1) as u32
    }

    fn constantes(&self, s: &mut Soutiens) -> Result<Constantes, String> {
        let debut = s.constante(RAPPORT_DEBUT.as_bytes())?;
        let noms = s.constante(&self.noms)?;
        let mut table = Vec::with_capacity(8 * self.fichiers.len());
        for (debut, longueur) in &self.fichiers {
            table.extend_from_slice(&debut.to_le_bytes());
            table.extend_from_slice(&longueur.to_le_bytes());
        }
        let fichiers = s.constante(&table)?;
        let mut morceaux = HashMap::new();
        let mut ajouter = |t: &'static str| -> Result<(), String> {
            morceaux.insert(t, s.constante(t.as_bytes())?);
            Ok(())
        };
        for t in ["] ", "Ligne ", " — ", "\n"] {
            ajouter(t)?;
        }
        for c in &self.codes {
            match *c {
                code_erreur::MESSAGE => {
                    ajouter(INDICE)?;
                    ajouter(INDICE_FIN)?;
                }
                code_erreur::EXPOSANT_NEGATIF => {
                    ajouter(EXPOSANT)?;
                    ajouter(EXPOSANT_FIN)?;
                }
                CODE_INDEX => {
                    ajouter(INDEX)?;
                    ajouter(INDEX_FIN)?;
                }
                CODE_INDEX_LONGUEUR => {
                    ajouter(INDEX)?;
                    ajouter(INDEX_LONGUEUR)?;
                    ajouter(INDEX_LONGUEUR_FIN)?;
                }
                CODE_POP_INDICE => {
                    ajouter(POP_INDICE)?;
                    ajouter(POP_INDICE_MILIEU)?;
                    ajouter(POP_INDICE_FIN)?;
                }
                CODE_CLE => {
                    ajouter(CLE)?;
                    ajouter(CLE_FIN)?;
                }
                c if c & 0xFF == code_erreur::DEPASSEMENT => {
                    ajouter(DEPASSEMENT)?;
                    ajouter(DEPASSEMENT_FIN)?;
                    if c >> 8 == code_erreur::NEGATION {
                        ajouter("-(")?;
                        ajouter(")")?;
                    } else {
                        ajouter(" ")?;
                        ajouter(symbole(c >> 8))?;
                    }
                }
                c => {
                    if let Some(t) = message_fixe(c) {
                        ajouter(t)?;
                    }
                }
            }
        }
        Ok(Constantes { debut, noms, fichiers, morceaux })
    }

    /// `fari_rapport(ctx)` : le rapport, sur la sortie d'erreur.
    fn construire(&self, b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, c: &Constantes) {
        let ctx = p[0];
        let zone = o.zone(b, self.taille());
        let ligne = Ligne::nouvelle(b, zone);
        let constante = |b: &mut FunctionBuilder, o: &mut Outils, t: &'static str| {
            let a = o.adresse(b, c.morceaux[t]);
            let n = b.ins().iconst(types::I64, t.len() as i64);
            ligne.octets(b, o, a, n);
        };
        // « ✦ Sagrament rompu — [fichier] »
        let a = o.adresse(b, c.debut);
        let n = b.ins().iconst(types::I64, RAPPORT_DEBUT.len() as i64);
        ligne.octets(b, o, a, n);
        let numero = b.ins().load(types::I64, MEM, ctx, CTX_LIGNE);
        let k = b.ins().ushr_imm_u(numero, i64::from(fari_abi::BITS_LIGNE));
        let connu = b.ins().icmp_imm_s(IntCC::UnsignedLessThan, k, self.fichiers.len() as i64);
        let zero = b.ins().iconst(types::I64, 0);
        let k = b.ins().select(connu, k, zero);
        let table = o.adresse(b, c.fichiers);
        let decalage = b.ins().ishl_imm_u(k, 3);
        let entree = b.ins().iadd(table, decalage);
        let debut = b.ins().uload32(MemFlagsData::new().with_notrap(), entree, 0);
        let longueur = b.ins().uload32(MemFlagsData::new().with_notrap(), entree, 4);
        let noms = o.adresse(b, c.noms);
        let nom = b.ins().iadd(noms, debut);
        ligne.octets(b, o, nom, longueur);
        constante(b, o, "] ");
        // « Ligne N — », si la ligne est connue.
        let l = b.ins().band_imm_s(numero, (1i64 << fari_abi::BITS_LIGNE) - 1);
        let (avec, message) = (b.create_block(), b.create_block());
        b.ins().brif(l, avec, &[], message, &[]);
        b.switch_to_block(avec);
        constante(b, o, "Ligne ");
        ligne.entier(b, o, l);
        constante(b, o, " — ");
        b.ins().jump(message, &[]);
        b.switch_to_block(message);
        let code = b.ins().load(types::I64, MEM, ctx, CTX_CODE);
        let x = b.ins().load(types::I64, MEM, ctx, CTX_A);
        let y = b.ins().load(types::I64, MEM, ctx, CTX_B);
        let fin = b.create_block();
        for code_possible in &self.codes {
            let (ici, suivant) = (b.create_block(), b.create_block());
            let egal = b.ins().icmp_imm_s(IntCC::Equal, code, *code_possible as i64);
            b.ins().brif(egal, ici, &[], suivant, &[]);
            b.switch_to_block(ici);
            match *code_possible {
                code_erreur::MESSAGE => {
                    // Textes constants : en-tête (8 octets), longueur, octets.
                    ligne.texte(b, o, x);
                    let (indice, sans) = (b.create_block(), b.create_block());
                    b.ins().brif(y, indice, &[], sans, &[]);
                    b.switch_to_block(indice);
                    constante(b, o, INDICE);
                    ligne.texte(b, o, y);
                    constante(b, o, INDICE_FIN);
                    b.ins().jump(sans, &[]);
                    b.switch_to_block(sans);
                }
                code_erreur::EXPOSANT_NEGATIF => {
                    constante(b, o, EXPOSANT);
                    ligne.entier(b, o, x);
                    constante(b, o, EXPOSANT_FIN);
                }
                CODE_INDEX => {
                    constante(b, o, INDEX);
                    ligne.entier(b, o, x);
                    constante(b, o, INDEX_FIN);
                }
                CODE_INDEX_LONGUEUR => {
                    constante(b, o, INDEX);
                    ligne.entier(b, o, x);
                    constante(b, o, INDEX_LONGUEUR);
                    ligne.entier(b, o, y);
                    constante(b, o, INDEX_LONGUEUR_FIN);
                }
                CODE_POP_INDICE => {
                    constante(b, o, POP_INDICE);
                    ligne.entier(b, o, x);
                    constante(b, o, POP_INDICE_MILIEU);
                    ligne.entier(b, o, y);
                    constante(b, o, POP_INDICE_FIN);
                }
                CODE_CLE => {
                    // Ce qui précède la clé, puis ses octets, écrits depuis
                    // son bloc ; la suite repart du début de la zone.
                    constante(b, o, CLE);
                    let deux = b.ins().iconst(types::I64, 2);
                    let f = o.s.ecrire;
                    let n = ligne.longueur(b);
                    o.appeler(b, f, &[deux, zone, n]);
                    let n = b.ins().load(types::I64, MEM, x, 8);
                    let octets = b.ins().iadd_imm_s(x, 16);
                    o.appeler(b, f, &[deux, octets, n]);
                    b.def_var(ligne.pos, zone);
                    constante(b, o, CLE_FIN);
                }
                c if c & 0xFF == CODE_VALEUR => {
                    ligne.texte(b, o, x);
                    match c >> 8 {
                        VALEUR_ENTIER => ligne.entier(b, o, y),
                        genre => ligne.reel(b, o, y, genre == VALEUR_REEL_SANS_DECIMALE),
                    }
                    let apres = b.ins().load(types::I64, MEM, ctx, CTX_C);
                    ligne.texte(b, o, apres);
                }
                c if c & 0xFF == code_erreur::DEPASSEMENT && c >> 8 == code_erreur::NEGATION => {
                    constante(b, o, DEPASSEMENT);
                    constante(b, o, "-(");
                    ligne.entier(b, o, x);
                    constante(b, o, ")");
                    constante(b, o, DEPASSEMENT_FIN);
                }
                c if c & 0xFF == code_erreur::DEPASSEMENT => {
                    constante(b, o, DEPASSEMENT);
                    ligne.entier(b, o, x);
                    constante(b, o, " ");
                    constante(b, o, symbole(c >> 8));
                    constante(b, o, " ");
                    ligne.entier(b, o, y);
                    constante(b, o, DEPASSEMENT_FIN);
                }
                c => {
                    if let Some(t) = message_fixe(c) {
                        constante(b, o, t);
                    }
                }
            }
            b.ins().jump(fin, &[]);
            b.switch_to_block(suivant);
        }
        b.ins().jump(fin, &[]);
        b.switch_to_block(fin);
        constante(b, o, "\n");
        let n = ligne.longueur(b);
        let deux = b.ins().iconst(types::I64, 2);
        let f = o.s.ecrire;
        o.appeler(b, f, &[deux, zone, n]);
        b.ins().return_(&[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fir::{Constante, Fin, Instr, Morceau, SiEchec, Type};

    /// `dist(n ** 3, vrai)` puis `lever "oups"`.
    fn module_autonome() -> fir::Module {
        let mut m = fir::Module { textes: vec!["essai.fari".into(), "x = ".into(), "oups".into()], ..Default::default() };
        let mut f = fir::Fonction::nouvelle("principale", &[], None);
        let n = f.local(Type::Entier);
        let trois = f.local(Type::Entier);
        let cube = f.local(Type::Entier);
        let vrai = f.local(Type::Bool);
        f.blocs[0].instrs = vec![
            Instr::Constante { dst: n, val: Constante::Entier(-7) },
            Instr::Constante { dst: trois, val: Constante::Entier(3) },
            Instr::OpEntier { dst: cube, op: fir::OpEntier::Puissance, a: n, b: trois, echec: SiEchec::remonter(1) },
            Instr::Constante { dst: vrai, val: Constante::Bool(true) },
            Instr::Ecrire {
                morceaux: vec![Morceau::Texte(fir::Texte(1)), Morceau::Valeur(cube), Morceau::Valeur(vrai)],
                echec: SiEchec::remonter(1),
            },
            Instr::Lever { erreur: fir::Erreur::Message { message: fir::Texte(2), indice: None }, echec: SiEchec::remonter(2) },
        ];
        f.blocs[0].fin = Fin::Inaccessible;
        m.principale = m.ajouter(f);
        m
    }

    #[test]
    fn objets_autonomes() {
        let m = module_autonome();
        for triple in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"] {
            let objet = generer_autonome(&m, triple).unwrap();
            assert_eq!(&objet[..4], b"\x7fELF", "{triple}");
            let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
            for symbole in [DEMARRAGE, APPEL_SYSTEME, SUR_PILE, RESTAURATEUR, PRINCIPALE, "fari_contexte"] {
                assert!(contient(symbole), "{triple} : {symbole}");
            }
            // Messages réduits aux erreurs possibles : ni division ni modulo.
            assert!(contient("Puissance d'entiers typés") && !contient("Modulo par zéro."), "{triple}");
        }
    }

    #[test]
    fn autonome_pour_windows() {
        // Un fichier objet COFF x86-64 : les fonctions de kernel32 par leurs
        // cases (`__imp_…`), aucun morceau écrit à la main de Linux.
        let m = module_autonome();
        let objet = generer_autonome(&m, "x86_64-pc-windows-gnu").unwrap();
        assert_eq!(&objet[..2], &[0x64, 0x86]);
        let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
        // Sans texte, pas d'allocateur : ni VirtualAlloc ni VirtualFree.
        for nom in KERNEL32 {
            assert_eq!(contient(&format!("{PREFIXE_IMPORTATION}{nom}")), !KERNEL32_TEXTES.contains(nom), "{nom}");
        }
        for symbole in [DEMARRAGE, PRINCIPALE, "fari_contexte"] {
            assert!(contient(symbole), "{symbole}");
        }
        for symbole in [APPEL_SYSTEME, SUR_PILE, RESTAURATEUR, "fari_signal"] {
            assert!(!contient(symbole), "{symbole}");
        }
    }

    /// Textes : constante, répétition, concaténation, longueur, comparaison,
    /// `dist`, une fonction `(Texte) -> Texte` et une variable globale.
    fn module_textes() -> fir::Module {
        let mut m = fir::Module { textes: vec!["essai.fari".into(), "ab".into()], globales: vec![Type::Texte], ..Default::default() };
        let mut double = fir::Fonction::nouvelle("double", &[Type::Texte], Some(Type::Texte));
        let (t, d, g) = (fir::Local(0), double.local(Type::Texte), double.local(Type::Texte));
        double.blocs[0].instrs = vec![
            Instr::LireGlobale { dst: g, globale: 0 },
            Instr::Concatener { dst: d, a: t, b: g },
        ];
        double.blocs[0].fin = Fin::Rendre(Some(d));
        let double = m.ajouter(double);
        let mut f = fir::Fonction::nouvelle("principale", &[], None);
        let (a, n, r, c, k, x) = (f.local(Type::Texte), f.local(Type::Entier), f.local(Type::Texte), f.local(Type::Texte), f.local(Type::Entier), f.local(Type::Bool));
        let (y, e) = (f.local(Type::Reel), f.local(Type::Texte));
        let (z, w) = (f.local(Type::Entier), f.local(Type::Texte));
        f.blocs[0].instrs = vec![
            Instr::TexteConstant { dst: a, texte: fir::Texte(1) },
            Instr::EcrireGlobale { globale: 0, src: a },
            Instr::Constante { dst: n, val: Constante::Entier(3) },
            Instr::Repeter { dst: r, texte: a, fois: n },
            Instr::Appel { dst: Some(c), fonction: double, args: vec![r], echec: SiEchec::remonter(1) },
            Instr::Copier { dst: r, src: c },
            Instr::LongueurTexte { dst: k, texte: c },
            Instr::Comparer { dst: x, op: fir::Cmp::Inferieur, a, b: c },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(c), Morceau::Texte(fir::Texte(1)), Morceau::Valeur(k), Morceau::Valeur(x)], echec: SiEchec::remonter(2) },
            // Mises en texte d'un entier, d'un réel et d'un booléen.
            Instr::Constante { dst: y, val: Constante::Reel(2.5) },
            Instr::VersTexte { dst: e, src: k },
            Instr::VersTexte { dst: e, src: y },
            Instr::VersTexte { dst: e, src: x },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(e)], echec: SiEchec::remonter(3) },
            // Caractère à un octet, index, tranches, in, octets, remplacement.
            Instr::Constante { dst: z, val: Constante::Entier(0) },
            Instr::CaractereA { dst: w, suite: z, texte: c, position: z },
            Instr::IndexTexte { dst: e, texte: c, indice: n, echec: SiEchec::remonter(4) },
            Instr::TrancheTexte { dst: e, texte: c, debut: Some(n), fin: None, pas: k },
            Instr::TrancheTexte { dst: e, texte: c, debut: None, fin: Some(n), pas: n },
            Instr::ContientTexte { dst: x, texte: c, motif: w },
            Instr::OctetsTexte { dst: z, texte: c },
            Instr::RemplacerCaractere { dst: c, texte: c, indice: n, valeur: w, echec: SiEchec::remonter(5) },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(c), Morceau::Valeur(e), Morceau::Valeur(x), Morceau::Valeur(z)], echec: SiEchec::remonter(6) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        m
    }

    #[test]
    fn textes_sur_chaque_systeme() {
        let m = module_textes();
        fir::verifier(&m).unwrap();
        for triple in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-pc-windows-gnu"] {
            for instrumentation in [Instrumentation::Aucune, Instrumentation::Verifiee, Instrumentation::Collisions,
                Instrumentation::FuiteVoulue, Instrumentation::DoubleVoulue] {
                let options = Options { instrumentation, ..Options::default() };
                let objet = generer_autonome_avec(&m, triple, &options).unwrap_or_else(|e| panic!("{triple} {instrumentation:?} : {e}"));
                let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
                assert!(contient("fari_allouer") && contient("memory allocation of ") && contient("capacity overflow"), "{triple}");
                assert!(contient("fari_texte_entier") && contient("fari_texte_reel") && contient("fari_texte_vrai"), "{triple}");
                for nom in ["fari_position", "fari_caractere", "fari_remplacer", "fari_tranche", "fari_contient", " hors bornes (longueur "] {
                    assert!(contient(nom), "{triple} {nom}");
                }
                assert_eq!(contient("fuite de mémoire"), instrumentation.active(), "{triple} {instrumentation:?}");
                if triple.contains("windows") {
                    for nom in KERNEL32_TEXTES {
                        assert!(contient(&format!("{PREFIXE_IMPORTATION}{nom}")), "{nom}");
                    }
                }
            }
        }
        // Sans mise en texte, ni ses fonctions ni ses constantes.
        let mut sans = module_textes();
        let principale = sans.principale.0 as usize;
        sans.fonctions[principale].blocs[0].instrs.truncate(9);
        let objet = generer_autonome(&sans, "x86_64-unknown-linux-musl").unwrap();
        let contient = |s: &[u8]| objet.windows(s.len()).any(|w| w == s);
        assert!(!contient(b"fari_texte_entier") && !contient(b"fari_texte_reel") && !contient(b"fari_texte_vrai"));
        for nom in ["fari_position", "fari_caractere", "fari_remplacer", "fari_tranche", "fari_contient", " hors bornes"] {
            assert!(!contient(nom.as_bytes()), "{nom}");
        }
        // Sans texte, rien de tout cela.
        let objet = generer_autonome(&module_autonome(), "x86_64-unknown-linux-musl").unwrap();
        assert!(!objet.windows(12).any(|w| w == b"fari_allouer"));
    }

    /// Toutes les instructions des listes, une liste globale de textes et
    /// une fonction qui prend et rend une liste de réels.
    fn module_listes() -> fir::Module {
        use fir::Element as E;
        let mut m = fir::Module {
            textes: vec!["essai.fari".into(), "a\"b".into()],
            globales: vec![Type::Liste(E::Texte)],
            ..Default::default()
        };
        let lr = Type::Liste(E::Reel);
        let mut double = fir::Fonction::nouvelle("double", &[lr], Some(lr));
        let (l, d) = (fir::Local(0), double.local(lr));
        double.blocs[0].instrs = vec![Instr::ConcatenerListes { dst: d, a: l, b: l }];
        double.blocs[0].fin = Fin::Rendre(Some(d));
        let double = m.ajouter(double);
        let mut f = fir::Fonction::nouvelle("principale", &[], None);
        let (le, lt, n, x, t, s, c) = (f.local(Type::Liste(E::Entier)), f.local(Type::Liste(E::Texte)), f.local(Type::Entier),
            f.local(Type::Entier), f.local(Type::Texte), f.local(Type::Texte), f.local(Type::Bool));
        let (r, lr1, lr2, lb) = (f.local(Type::Reel), f.local(lr), f.local(lr), f.local(Type::Liste(E::Bool)));
        let lignes = Type::Liste(E::de(lr).expect("des lignes de réels"));
        let cube = f.local(Type::Liste(E::de(lignes).expect("des lignes de lignes")));
        f.blocs[0].instrs = vec![
            Instr::Constante { dst: n, val: Constante::Entier(2) },
            Instr::ListeNeuve { dst: le, elements: vec![n, n] },
            Instr::AjouterListe { liste: le, valeur: n },
            Instr::InsererListe { liste: le, indice: n, valeur: n },
            Instr::LireListe { dst: x, liste: le, indice: n, echec: SiEchec::remonter(1) },
            Instr::EcrireListe { liste: le, indice: n, valeur: x, echec: SiEchec::remonter(2) },
            Instr::RetirerListe { dst: x, liste: le, indice: None, echec: SiEchec::remonter(3) },
            Instr::RetirerListe { dst: x, liste: le, indice: Some(n), echec: SiEchec::remonter(3) },
            Instr::ElementListe { dst: x, liste: le, position: n },
            Instr::LongueurListe { dst: x, liste: le },
            Instr::RepeterListe { dst: le, liste: le, fois: n },
            Instr::TrancheListe { dst: le, liste: le, debut: Some(n), fin: None, pas: n },
            Instr::ContientListe { dst: c, liste: le, valeur: x },
            Instr::TexteConstant { dst: t, texte: fir::Texte(1) },
            Instr::ListeNeuve { dst: lt, elements: vec![t, t] },
            Instr::EcrireGlobale { globale: 0, src: lt },
            Instr::CopierListe { dst: lt, liste: lt },
            Instr::ContientListe { dst: c, liste: lt, valeur: t },
            Instr::ListeEnTexte { dst: s, liste: lt },
            Instr::TrierListe { liste: lt },
            Instr::TrierListe { liste: le },
            Instr::ViderListe { liste: lt },
            Instr::Constante { dst: r, val: Constante::Reel(2.5) },
            Instr::ListeNeuve { dst: lr1, elements: vec![r] },
            Instr::ListeNeuve { dst: cube, elements: vec![] },
            Instr::TrierListe { liste: cube },
            Instr::Appel { dst: Some(lr2), fonction: double, args: vec![lr1], echec: SiEchec::remonter(4) },
            Instr::ListesEgales { dst: c, a: lr1, b: le },
            Instr::ListeEnTexte { dst: t, liste: lr2 },
            Instr::ListeNeuve { dst: lb, elements: vec![c] },
            Instr::ListeEnTexte { dst: t, liste: lb },
            Instr::ListeEnTexte { dst: t, liste: le },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(s), Morceau::Valeur(t), Morceau::Valeur(c)], echec: SiEchec::remonter(5) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        m
    }

    #[test]
    fn listes_sur_chaque_systeme() {
        let m = module_listes();
        fir::verifier(&m).unwrap();
        fir::autonome(&m).unwrap();
        for triple in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-pc-windows-gnu"] {
            for instrumentation in [Instrumentation::Aucune, Instrumentation::Verifiee, Instrumentation::Collisions,
                Instrumentation::FuiteVoulue, Instrumentation::DoubleVoulue] {
                let options = Options { instrumentation, ..Options::default() };
                let objet = generer_autonome_avec(&m, triple, &options).unwrap_or_else(|e| panic!("{triple} {instrumentation:?} : {e}"));
                let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
                for nom in ["fari_liste_neuve", "fari_relacher_liste", "fari_relacher_liste_textes", "fari_liste_ajouter",
                    "fari_liste_inserer", "fari_liste_retirer", "fari_liste_vider", "fari_liste_copier", "fari_listes_concatener",
                    "fari_liste_repeter", "fari_liste_tranche", "fari_liste_contient", "fari_listes_egales",
                    "fari_liste_texte_entiers", "fari_liste_texte_reels", "fari_liste_texte_booleens", "fari_liste_texte_textes",
                    "fari_liste_trier_entiers", "fari_trier_zone_textes", "fari_liste_trier_reels_p3",
                    "fari_liste_inferieure_reels_p2",
                    "pop(): liste vide.", "pop(): indice ", " hors bornes (longueur "] {
                    assert!(contient(nom), "{triple} {nom}");
                }
            }
        }
        // Seulement ce qui sert : une liste d'entiers écrite, rien d'autre.
        let mut peu = fir::Module { textes: vec!["essai.fari".into()], ..Default::default() };
        let mut f = fir::Fonction::nouvelle("principale", &[], None);
        let (l, n, t) = (f.local(Type::Liste(fir::Element::Entier)), f.local(Type::Entier), f.local(Type::Texte));
        f.blocs[0].instrs = vec![
            Instr::Constante { dst: n, val: Constante::Entier(2) },
            Instr::ListeNeuve { dst: l, elements: vec![n] },
            Instr::ListeEnTexte { dst: t, liste: l },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(t)], echec: SiEchec::remonter(1) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        peu.principale = peu.ajouter(f);
        let objet = generer_autonome(&peu, "x86_64-unknown-linux-musl").unwrap_or_else(|e| panic!("{e}"));
        let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
        assert!(contient("fari_liste_texte_entiers") && contient("fari_relacher_liste"));
        for nom in ["fari_liste_ajouter", "fari_liste_tranche", "fari_liste_texte_reels", "fari_relacher_liste_textes", "trier", "pop():"] {
            assert!(!contient(nom), "{nom}");
        }
    }

    /// Dictionnaires de chaque espèce de valeurs, et toutes leurs
    /// instructions.
    fn module_dicts() -> fir::Module {
        use fir::Element as E;
        let ligne = |t: Type| E::de(t).expect("un élément");
        let lignes = Type::Liste(ligne(Type::Liste(E::Reel)));
        let mut m = fir::Module {
            textes: vec!["essai.fari".into(), "clé".into()],
            globales: vec![Type::Dict(E::Texte)],
            ..Default::default()
        };
        let de = Type::Dict(E::Entier);
        let mut double = fir::Fonction::nouvelle("double", &[de], Some(de));
        let (d, r) = (fir::Local(0), double.local(de));
        double.blocs[0].instrs = vec![Instr::CopierDict { dst: r, dict: d }];
        double.blocs[0].fin = Fin::Rendre(Some(r));
        let double = m.ajouter(double);
        let mut f = fir::Fonction::nouvelle("principale", &[], None);
        let (k, n, x, c, t, r) = (f.local(Type::Texte), f.local(Type::Entier), f.local(Type::Entier), f.local(Type::Bool),
            f.local(Type::Texte), f.local(Type::Reel));
        let (e1, e2, dt, dr, db) = (f.local(de), f.local(de), f.local(Type::Dict(E::Texte)), f.local(Type::Dict(E::Reel)),
            f.local(Type::Dict(E::Bool)));
        let (l, ll) = (f.local(Type::Liste(E::Reel)), f.local(lignes));
        let (dl, dll) = (f.local(Type::Dict(ligne(Type::Liste(E::Reel)))), f.local(Type::Dict(ligne(lignes))));
        let (cles, valeurs) = (f.local(Type::Liste(E::Texte)), f.local(Type::Liste(E::Entier)));
        f.blocs[0].instrs = vec![
            Instr::TexteConstant { dst: k, texte: fir::Texte(1) },
            Instr::Constante { dst: n, val: Constante::Entier(2) },
            Instr::DictNeuf { dst: e1, paires: vec![(k, n)] },
            Instr::PoserDict { dict: e1, cle: k, valeur: n },
            Instr::LireDict { dst: x, dict: e1, cle: k, echec: SiEchec::remonter(1) },
            Instr::ObtenirDict { dst: x, dict: e1, cle: k, defaut: n },
            Instr::ContientDict { dst: c, dict: e1, cle: k },
            Instr::Appel { dst: Some(e2), fonction: double, args: vec![e1], echec: SiEchec::remonter(2) },
            Instr::MettreAJourDict { dict: e2, autre: e1 },
            Instr::RetirerDict { dict: e1, cle: k },
            Instr::LongueurDict { dst: x, dict: e1 },
            Instr::ClesDict { dst: cles, dict: e1 },
            Instr::ValeursDict { dst: valeurs, dict: e1 },
            Instr::DictNeuf { dst: dt, paires: vec![(k, k), (k, k)] },
            Instr::EcrireGlobale { globale: 0, src: dt },
            Instr::ViderDict { dict: dt },
            Instr::Constante { dst: r, val: Constante::Reel(2.5) },
            Instr::DictNeuf { dst: dr, paires: vec![(k, r)] },
            Instr::DictsEgaux { dst: c, a: e1, b: dr },
            Instr::DictsEgaux { dst: c, a: e1, b: dt },
            Instr::DictNeuf { dst: db, paires: vec![(k, c)] },
            Instr::ListeNeuve { dst: l, elements: vec![r] },
            Instr::ListeNeuve { dst: ll, elements: vec![l, l] },
            Instr::DictNeuf { dst: dl, paires: vec![(k, l)] },
            Instr::DictNeuf { dst: dll, paires: vec![(k, ll)] },
            Instr::CopieProfondeDict { dst: dll, dict: dll },
            Instr::DictsEgaux { dst: c, a: dll, b: dll },
            Instr::DictEnTexte { dst: t, dict: e1 },
            Instr::DictEnTexte { dst: t, dict: dr },
            Instr::DictEnTexte { dst: t, dict: db },
            Instr::DictEnTexte { dst: t, dict: dt },
            Instr::DictEnTexte { dst: t, dict: dl },
            Instr::DictEnTexte { dst: t, dict: dll },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(t), Morceau::Valeur(c)], echec: SiEchec::remonter(5) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        m
    }

    #[test]
    fn dicts_sur_chaque_systeme() {
        let m = module_dicts();
        fir::verifier(&m).unwrap();
        fir::autonome(&m).unwrap();
        for triple in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-pc-windows-gnu"] {
            for instrumentation in [Instrumentation::Aucune, Instrumentation::Verifiee, Instrumentation::Collisions,
                Instrumentation::FuiteVoulue, Instrumentation::DoubleVoulue] {
                let options = Options { instrumentation, ..Options::default() };
                let objet = generer_autonome_avec(&m, triple, &options).unwrap_or_else(|e| panic!("{triple} {instrumentation:?} : {e}"));
                let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
                for nom in ["fari_dict_neuf", "fari_dict_poser", "fari_dict_poser_textes", "fari_dict_chercher", "fari_dict_retirer",
                    "fari_dict_vider_textes", "fari_dict_copier", "fari_dict_copie_profonde_listes", "fari_dict_mettre_a_jour",
                    "fari_dicts_egaux_entier_reel", "fari_dicts_egaux_jamais", "fari_dicts_egaux_listes_reels_p2",
                    "fari_relacher_dict", "fari_relacher_dict_textes", "fari_relacher_dict_listes", "fari_dict_colonne",
                    "fari_dict_texte_entiers", "fari_dict_texte_reels", "fari_dict_texte_booleens", "fari_dict_texte_textes",
                    "fari_dict_texte_listes_reels", "fari_dict_texte_listes_reels_p2", "Clé '", "' introuvable."] {
                    assert!(contient(nom), "{triple} {nom}");
                }
            }
        }
        // Seulement ce qui sert : un dictionnaire d'entiers, et sa longueur.
        let mut peu = fir::Module { textes: vec!["essai.fari".into(), "a".into()], ..Default::default() };
        let mut f = fir::Fonction::nouvelle("principale", &[], None);
        let (d, k, n) = (f.local(Type::Dict(fir::Element::Entier)), f.local(Type::Texte), f.local(Type::Entier));
        f.blocs[0].instrs = vec![
            Instr::TexteConstant { dst: k, texte: fir::Texte(1) },
            Instr::Constante { dst: n, val: Constante::Entier(2) },
            Instr::DictNeuf { dst: d, paires: vec![(k, n)] },
            Instr::LongueurDict { dst: n, dict: d },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(n)], echec: SiEchec::remonter(1) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        peu.principale = peu.ajouter(f);
        let objet = generer_autonome(&peu, "x86_64-unknown-linux-musl").unwrap_or_else(|e| panic!("{e}"));
        let contient = |s: &str| objet.windows(s.len()).any(|w| w == s.as_bytes());
        assert!(contient("fari_dict_poser") && contient("fari_relacher_dict"));
        for nom in ["fari_liste", "fari_dict_chercher", "fari_dict_retirer", "fari_dict_texte", "fari_dict_copier", "fari_dicts_egaux",
            "fari_dict_colonne", "fari_relacher_dict_textes", "introuvable"] {
            assert!(!contient(nom), "{nom}");
        }
    }

    #[test]
    fn autonome_ni_macos_ni_windows_arm64() {
        let m = module_autonome();
        for triple in ["aarch64-apple-darwin", "x86_64-apple-darwin", "aarch64-pc-windows-msvc"] {
            assert!(generer_autonome(&m, triple).unwrap_err().contains("Linux (x86-64, ARM64) et Windows (x86-64) seulement"), "{triple}");
        }
    }

    #[test]
    fn module_non_autonome_refuse() {
        let mut m = module_autonome();
        m.fonctions[0].locaux.push(Type::Dyn);
        assert!(generer_autonome(&m, "x86_64-unknown-linux-musl").unwrap_err().contains("non autonome"));
    }
}
