//! Générateur de code Cranelift : IR de Fari (`fari-ir`) → fichier objet
//! relogeable (ELF), à insérer dans un socle par l'éditeur de liens de
//! `fari compiler`.
//!
//! Ce crate est le seul à connaître Cranelift : un autre générateur (C,
//! LLVM…) prendrait la même IR et rendrait le même genre de fichier objet.
//!
//! # Conventions du code produit
//!
//! - Toute fonction reçoit d'abord l'adresse du contexte (`fari-abi`), puis
//!   ses paramètres : `Entier` → i64, `Reel` → f64, `Bool` → i8, `Dyn` →
//!   deux i64 (étiquette, charge). Le résultat suit les mêmes règles.
//! - Les services de la runtime sont appelés à travers la table du contexte :
//!   aucune adresse extérieure, donc aucune relocation hors du fichier.
//! - Tout est adressé relativement au compteur ordinal (code indépendant de
//!   la position, sans GOT), comme le socle (exécutable statique « PIE ») :
//!   les seules relocations sont `R_X86_64_PC32` et `R_X86_64_PLT32`.
//! - Après chaque opération qui peut échouer, le code lit `contexte.erreur` ;
//!   une erreur fait noter sa ligne, puis libérer les valeurs de la fonction
//!   et rendre la main à l'appelante, qui fait de même.

use std::collections::HashMap;

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, MemFlagsData, Signature, UserFuncName};
use cranelift_codegen::isa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

use fari_abi::{erreur as code_erreur, etiquette, verification, Genre, Service};
use fari_ir as fir;

mod affichage_reel;
mod autonome;
mod fonctions_reelles;
mod modulo_reel;
mod structure;
pub use affichage_reel::TAILLE_REEL;
pub use autonome::{
    emplacement_windows, generer_autonome, generer_autonome_avec, Emplacements, Instrumentation, Options, ABANDON_WINDOWS, APPEL_SYSTEME,
    CODE_DOUBLE, CODE_FUITE, DEMARRAGE, KERNEL32, KERNEL32_TEXTES, PREFIXE_IMPORTATION, RESTAURATEUR, SUR_PILE,
};

/// Le service rend-il une valeur (par une adresse, voir `fari_abi::Genre`) ?
fn rend_valeur(s: Service) -> bool {
    s.resultats() == [Genre::Valeur]
}

/// Symbole du point d'entrée dans le fichier objet.
pub const SYMBOLE_ENTREE: &str = "fari_entree";

/// Produit le fichier objet du module pour la cible `triple`
/// (par exemple « x86_64-unknown-linux-musl »).
pub fn generer(m: &fir::Module, triple: &str) -> Result<Vec<u8>, String> {
    fir::verifier(m).map_err(|e| format!("IR invalide : {e}"))?;
    let triple: target_lexicon::Triple = triple.parse().map_err(|e| format!("cible « {triple} » : {e}"))?;
    let mut g = Generateur::nouveau(m, triple, None)?;
    g.declarer()?;
    g.definir_tout()?;
    g.module.finish().emit().map_err(|e| format!("écriture du fichier objet : {e}"))
}

/// Jeu d'instructions de la cible, avec les réglages du code produit.
fn jeu_instructions(triple: target_lexicon::Triple) -> Result<isa::OwnedTargetIsa, String> {
    let mut reglages = settings::builder();
    for (nom, valeur) in [
        ("opt_level", "speed"),
        // Symboles tous locaux : sans « pic », Cranelift les adresse
        // relativement au compteur ordinal (`lea`, `call` rel32), sans GOT.
        // Le code reste donc indépendant de la position.
        ("is_pic", "false"),
        ("preserve_frame_pointers", "true"),
        // Une trame de plus d'une page sonde la pile page par page : Windows
        // ne fait grandir la pile que page par page (page de garde), et
        // partout un débordement tombe sûrement sur la page de garde.
        ("enable_probestack", "true"),
        ("probestack_strategy", "inline"),
        // Aucune exception ne traverse le code produit.
        ("unwind_info", "false"),
    ] {
        reglages.set(nom, valeur).map_err(|e| format!("réglage Cranelift {nom} : {e}"))?;
    }
    isa::lookup(triple.clone())
        .map_err(|e| format!("cible « {triple} » non prise en charge par Cranelift : {e}"))?
        .finish(settings::Flags::new(reglages))
        .map_err(|e| format!("cible « {triple} » : {e}"))
}

struct Generateur<'m> {
    module: ObjectModule,
    m: &'m fir::Module,
    fonctions: Vec<FuncId>,
    textes: Vec<DataId>,
    /// Constantes de noms (« nom1\0nom2 ») déjà créées.
    noms: HashMap<String, DataId>,
    /// Sans runtime (niveau 4) : contexte et fonctions de soutien.
    soutien: Option<autonome::Soutien>,
}

/// Représentation d'un local dans le code produit.
#[derive(Clone, Copy)]
enum Rep {
    Un(Variable, ir::Type),
    /// Étiquette puis charge, dans deux mots sur la pile. En mémoire, pas en
    /// variables SSA : le bloc de sortie libère tous les locaux Dyn, et des
    /// variables lui seraient passées en arguments par chaque saut (un par
    /// ligne qui peut échouer), soit un code proportionnel au nombre de
    /// lignes multiplié par le nombre de locaux.
    Dyn(ir::StackSlot),
    /// Texte, liste ou dictionnaire sans runtime : l'adresse de son bloc,
    /// dans un mot sur la pile (pour la même raison) ; 0 tant que rien n'y
    /// est écrit.
    Ref(ir::StackSlot),
}

/// Sans runtime : retenir et relâcher un texte, une liste ou un
/// dictionnaire (fonctions de soutien).
#[derive(Clone)]
struct RefsTextes {
    retenir: ir::FuncRef,
    relacher: ir::FuncRef,
    /// Relâcher une liste, par espèce.
    relacher_listes: std::collections::BTreeMap<autonome::listes::Espece, ir::FuncRef>,
    /// Relâcher un dictionnaire, par espèce.
    relacher_dicts: std::collections::BTreeMap<autonome::dicts::Espece, ir::FuncRef>,
}

fn type_cl(t: fir::Type) -> Vec<ir::Type> {
    match t {
        fir::Type::Entier => vec![types::I64],
        fir::Type::Reel => vec![types::F64],
        fir::Type::Bool => vec![types::I8],
        fir::Type::Dyn => vec![types::I64, types::I64],
        fir::Type::Texte | fir::Type::Liste(_) | fir::Type::Dict(_) => vec![types::I64],
    }
}

/// Texte constant tel que la runtime le lit : en-tête immortel puis octets.
fn donnees_texte(s: &str) -> Vec<u8> {
    let mut d = Vec::with_capacity(16 + s.len());
    d.extend_from_slice(&(fari_abi::IMMORTEL as u64).to_le_bytes());
    d.extend_from_slice(&(s.len() as u64).to_le_bytes());
    d.extend_from_slice(s.as_bytes());
    d
}

impl<'m> Generateur<'m> {
    fn nouveau(m: &'m fir::Module, triple: target_lexicon::Triple, soutien: Option<autonome::Soutien>) -> Result<Generateur<'m>, String> {
        let isa = jeu_instructions(triple)?;
        let constructeur = ObjectBuilder::new(isa, "fari", cranelift_module::default_libcall_names())
            .map_err(|e| format!("fichier objet : {e}"))?;
        Ok(Generateur { module: ObjectModule::new(constructeur), m, fonctions: Vec::new(), textes: Vec::new(), noms: HashMap::new(), soutien })
    }

    /// Définit toutes les fonctions du module.
    fn definir_tout(&mut self) -> Result<(), String> {
        let mut ctx = self.module.make_context();
        let mut fctx = FunctionBuilderContext::new();
        for i in 0..self.m.fonctions.len() {
            self.definir(i, &mut ctx, &mut fctx)?;
        }
        Ok(())
    }

    fn signature(&self, f: &fir::Fonction) -> Signature {
        let mut sig = self.module.make_signature();
        sig.params.push(AbiParam::new(types::I64));
        for t in f.params() {
            sig.params.extend(type_cl(*t).into_iter().map(AbiParam::new));
        }
        if let Some(t) = f.retour {
            sig.returns.extend(type_cl(t).into_iter().map(AbiParam::new));
        }
        sig
    }

    fn declarer(&mut self) -> Result<(), String> {
        for (i, f) in self.m.fonctions.iter().enumerate() {
            let sig = self.signature(f);
            let principale = fir::FonctionId(i as u32) == self.m.principale;
            let (nom, liaison) = if principale && self.soutien.is_some() {
                (autonome::PRINCIPALE.to_string(), Linkage::Local)
            } else if principale {
                (SYMBOLE_ENTREE.to_string(), Linkage::Export)
            } else {
                (format!("fari_f{i}_{}", nom_symbole(&f.nom)), Linkage::Local)
            };
            let id = self.module.declare_function(&nom, liaison, &sig).map_err(|e| format!("{nom} : {e}"))?;
            self.fonctions.push(id);
        }
        for (i, t) in self.m.textes.iter().enumerate() {
            let id = self.donnee(&format!("fari_t{i}"), donnees_texte(t))?;
            self.textes.push(id);
        }
        Ok(())
    }

    fn donnee(&mut self, nom: &str, contenu: Vec<u8>) -> Result<DataId, String> {
        let id = self.module.declare_data(nom, Linkage::Local, false, false).map_err(|e| format!("{nom} : {e}"))?;
        let mut d = DataDescription::new();
        d.define(contenu.into_boxed_slice());
        d.set_align(8);
        self.module.define_data(id, &d).map_err(|e| format!("{nom} : {e}"))?;
        Ok(id)
    }

    /// Constante « nom1\0nom2 » d'une vérification.
    fn noms_lieu(&mut self, lieu: fir::Lieu) -> Result<(u64, DataId), String> {
        let t = |x: fir::Texte| self.m.textes[x.0 as usize].as_str();
        let (categorie, noms) = match lieu {
            fir::Lieu::Parametre { fonction, parametre } => (verification::PARAMETRE, format!("{}\0{}", t(fonction), t(parametre))),
            fir::Lieu::Variable { nom } => (verification::VARIABLE, t(nom).to_string()),
            fir::Lieu::Retour { fonction } => (verification::RETOUR, t(fonction).to_string()),
            fir::Lieu::Defaut { fonction, parametre } => (verification::DEFAUT, format!("{}\0{}", t(fonction), t(parametre))),
        };
        if let Some(id) = self.noms.get(&noms) {
            return Ok((categorie, *id));
        }
        let id = self.donnee(&format!("fari_n{}", self.noms.len()), donnees_texte(&noms))?;
        self.noms.insert(noms, id);
        Ok((categorie, id))
    }

    fn definir(&mut self, i: usize, ctx: &mut Context, fctx: &mut FunctionBuilderContext) -> Result<(), String> {
        let f = &self.m.fonctions[i];
        ctx.clear();
        ctx.func.signature = self.signature(f);
        ctx.func.name = UserFuncName::user(0, self.fonctions[i].as_u32());
        // Les noms des vérifications sont créés avant de construire la fonction.
        let mut noms = HashMap::new();
        for b in &f.blocs {
            for instr in &b.instrs {
                if let fir::Instr::Deballer { lieu, .. }
                | fir::Instr::Verifier { lieu, .. }
                | fir::Instr::NaitreListe { contexte: fir::ContexteListe::Connu { lieu, .. }, .. } = instr
                {
                    let n = self.noms_lieu(*lieu)?;
                    noms.insert(*lieu, n);
                }
            }
        }
        let config = self.module.isa().frontend_config();
        if self.soutien.is_none() && (f.locaux.iter().chain(&self.m.globales).any(|t| t.compte())) {
            return Err(format!("{} : texte, liste ou dictionnaire sans runtime dans un programme avec runtime", f.nom));
        }
        {
            let mut refs = Refs {
                module: &mut self.module,
                fonctions: &self.fonctions,
                textes: &self.textes,
                noms: &noms,
                soutien: self.soutien.as_ref(),
                cache_f: HashMap::new(),
                cache_d: HashMap::new(),
                cache_s: HashMap::new(),
            };
            let mut b = FunctionBuilder::new(&mut ctx.func, fctx);
            let textes = (self.soutien.as_ref().and_then(|s| s.textes.clone())).map(|t| {
                let relacher_listes = match t.listes.as_ref() {
                    Some(l) => l.relacher.iter().map(|(e, f)| (*e, refs.soutien_ref(&mut b, *f))).collect(),
                    None => Default::default(),
                };
                let relacher_dicts = match t.dicts.as_ref() {
                    Some(d) => d.relacher.iter().map(|(e, f)| (*e, refs.soutien_ref(&mut b, *f))).collect(),
                    None => Default::default(),
                };
                RefsTextes {
                    retenir: refs.soutien_ref(&mut b, t.retenir),
                    relacher: refs.soutien_ref(&mut b, t.relacher),
                    relacher_listes,
                    relacher_dicts,
                }
            });
            let mut corps = Corps::nouveau(&mut b, f, self.m, fir::FonctionId(i as u32) == self.m.principale, textes);
            corps.autonome = self.soutien.is_some();
            for (n, bloc) in f.blocs.iter().enumerate() {
                corps.bloc(&mut b, n, bloc, &mut refs)?;
            }
            corps.terminer(&mut b);
            b.seal_all_blocks();
            b.finalize(config);
        }
        self.module
            .define_function(self.fonctions[i], ctx)
            .map_err(|e| format!("{} : {}", f.nom, erreur_cranelift(&e, ctx)))?;
        Ok(())
    }
}

fn erreur_cranelift(e: &cranelift_module::ModuleError, ctx: &Context) -> String {
    match e {
        cranelift_module::ModuleError::Compilation(cranelift_codegen::CodegenError::Verifier(v)) => {
            format!("vérification Cranelift : {}", cranelift_codegen::print_errors::pretty_verifier_error(&ctx.func, None, v.clone()))
        }
        autre => format!("{autre:?}"),
    }
}

fn nom_symbole(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// Fonctions et constantes du module vues depuis la fonction en cours.
struct Refs<'a> {
    module: &'a mut ObjectModule,
    fonctions: &'a [FuncId],
    textes: &'a [DataId],
    noms: &'a HashMap<fir::Lieu, (u64, DataId)>,
    soutien: Option<&'a autonome::Soutien>,
    cache_f: HashMap<fir::FonctionId, ir::FuncRef>,
    cache_d: HashMap<DataId, ir::GlobalValue>,
    cache_s: HashMap<FuncId, ir::FuncRef>,
}

impl Refs<'_> {
    fn fonction(&mut self, b: &mut FunctionBuilder, f: fir::FonctionId) -> ir::FuncRef {
        if let Some(r) = self.cache_f.get(&f) {
            return *r;
        }
        let r = self.module.declare_func_in_func(self.fonctions[f.0 as usize], b.func);
        self.cache_f.insert(f, r);
        r
    }

    /// Adresse d'une donnée du module (relative au compteur ordinal).
    fn adresse(&mut self, b: &mut FunctionBuilder, d: DataId) -> ir::Value {
        let gv = match self.cache_d.get(&d) {
            Some(gv) => *gv,
            None => {
                let gv = self.module.declare_data_in_func(d, b.func);
                self.cache_d.insert(d, gv);
                gv
            }
        };
        b.ins().symbol_value(types::I64, gv)
    }

    fn texte(&mut self, b: &mut FunctionBuilder, t: fir::Texte) -> ir::Value {
        let d = self.textes[t.0 as usize];
        self.adresse(b, d)
    }

    /// Catégorie et adresse des noms d'une vérification.
    fn lieu(&mut self, b: &mut FunctionBuilder, l: fir::Lieu) -> (u64, ir::Value) {
        let (categorie, d) = self.noms[&l];
        (categorie, self.adresse(b, d))
    }

    /// Sans runtime : le contexte et les fonctions de soutien.
    fn soutien(&self) -> Result<&autonome::Soutien, String> {
        self.soutien.ok_or_else(|| "instruction du niveau 4 dans un programme avec runtime".to_string())
    }

    /// Fonctions de soutien des listes.
    fn listes(&self) -> Result<autonome::listes::Listes, String> {
        let t = self.soutien()?.textes.as_ref().ok_or("listes sans soutien des textes")?;
        t.listes.clone().ok_or_else(|| "listes sans soutien".to_string())
    }

    /// Fonctions de soutien des dictionnaires.
    fn dicts(&self) -> Result<autonome::dicts::Dicts, String> {
        let t = self.soutien()?.textes.as_ref().ok_or("dictionnaires sans soutien des textes")?;
        t.dicts.clone().ok_or_else(|| "dictionnaires sans soutien".to_string())
    }

    /// Référence d'une fonction de soutien dans la fonction en cours.
    fn soutien_ref(&mut self, b: &mut FunctionBuilder, f: FuncId) -> ir::FuncRef {
        match self.cache_s.get(&f) {
            Some(r) => *r,
            None => {
                let r = self.module.declare_func_in_func(f, b.func);
                self.cache_s.insert(f, r);
                r
            }
        }
    }

    /// Appelle une fonction de soutien (définie dans le même fichier).
    fn appeler(&mut self, b: &mut FunctionBuilder, f: FuncId, args: &[ir::Value]) -> Vec<ir::Value> {
        let r = self.soutien_ref(b, f);
        let appel = b.ins().call(r, args);
        b.inst_results(appel).to_vec()
    }
}

/// Construction du corps d'une fonction.
struct Corps<'f> {
    f: &'f fir::Fonction,
    m: &'f fir::Module,
    ctx: ir::Value,
    reps: Vec<Rep>,
    blocs: Vec<ir::Block>,
    /// Bloc de sortie : libère les valeurs et rend ses paramètres.
    sortie: ir::Block,
    /// Blocs d'échec par (ligne, bloc de reprise).
    echecs: HashMap<(u32, Option<fir::Bloc>), ir::Block>,
    signatures: HashMap<Service, ir::SigRef>,
    /// Deux mots sur la pile où les services écrivent la valeur qu'ils
    /// rendent (créés au premier besoin).
    zone_rendue: Option<ir::StackSlot>,
    principale: bool,
    /// Sans runtime (niveau 4) : erreurs rangées dans le contexte par le
    /// code lui-même, écriture et puissance par les fonctions de soutien.
    autonome: bool,
    /// Sans runtime, si le programme a des textes.
    textes: Option<RefsTextes>,
}

const MEM: MemFlagsData = MemFlagsData::trusted();

impl<'f> Corps<'f> {
    fn nouveau(b: &mut FunctionBuilder, f: &'f fir::Fonction, m: &'f fir::Module, principale: bool, textes: Option<RefsTextes>) -> Corps<'f> {
        let entree = b.create_block();
        b.append_block_params_for_function_params(entree);
        b.switch_to_block(entree);
        let params: Vec<ir::Value> = b.block_params(entree).to_vec();
        let ctx = params[0];
        let mut reps = Vec::with_capacity(f.locaux.len());
        for t in &f.locaux {
            reps.push(match t {
                fir::Type::Dyn => Rep::Dyn(b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, 16, 3))),
                t if t.compte() => Rep::Ref(b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, 8, 3))),
                autre => {
                    let ty = type_cl(*autre)[0];
                    Rep::Un(b.declare_var(ty), ty)
                }
            });
        }
        let blocs: Vec<ir::Block> = f.blocs.iter().map(|_| b.create_block()).collect();
        let sortie = b.create_block();
        if let Some(t) = f.retour {
            for ty in type_cl(t) {
                b.append_block_param(sortie, ty);
            }
        }
        let mut corps = Corps {
            f,
            m,
            ctx,
            reps,
            blocs,
            sortie,
            echecs: HashMap::new(),
            signatures: HashMap::new(),
            zone_rendue: None,
            principale,
            autonome: false,
            textes,
        };
        // Paramètres, puis valeurs initiales (nul, zéro).
        let mut p = 1;
        for (n, rep) in corps.reps.clone().iter().enumerate() {
            if n < f.nb_params as usize {
                match rep {
                    Rep::Un(v, _) => b.def_var(*v, params[p]),
                    Rep::Dyn(zone) => {
                        b.ins().stack_store(types::I64, params[p], *zone, 0);
                        b.ins().stack_store(types::I64, params[p + 1], *zone, 8);
                        // La fonction possède sa copie de l'argument.
                        corps.retenir(b, params[p], params[p + 1]);
                        p += 1;
                    }
                    Rep::Ref(zone) => {
                        b.ins().stack_store(types::I64, params[p], *zone, 0);
                        corps.retenir_texte(b, params[p]);
                    }
                }
                p += 1;
            } else {
                match rep {
                    Rep::Un(v, ty) => {
                        let z = zero(b, *ty);
                        b.def_var(*v, z);
                    }
                    Rep::Dyn(zone) => {
                        let z = b.ins().iconst(types::I64, 0);
                        b.ins().stack_store(types::I64, z, *zone, 0);
                        b.ins().stack_store(types::I64, z, *zone, 8);
                    }
                    Rep::Ref(zone) => {
                        let z = b.ins().iconst(types::I64, 0);
                        b.ins().stack_store(types::I64, z, *zone, 0);
                    }
                }
            }
        }
        b.ins().jump(corps.blocs[0], &[]);
        corps
    }

    fn val(&self, b: &mut FunctionBuilder, l: fir::Local) -> Vec<ir::Value> {
        match self.reps[l.0 as usize] {
            Rep::Un(v, _) => vec![b.use_var(v)],
            Rep::Dyn(zone) => vec![b.ins().stack_load(types::I64, types::I64, zone, 0), b.ins().stack_load(types::I64, types::I64, zone, 8)],
            Rep::Ref(zone) => vec![b.ins().stack_load(types::I64, types::I64, zone, 0)],
        }
    }

    fn un(&self, b: &mut FunctionBuilder, l: fir::Local) -> ir::Value {
        self.val(b, l)[0]
    }

    fn dyn_(&self, b: &mut FunctionBuilder, l: fir::Local) -> (ir::Value, ir::Value) {
        let v = self.val(b, l);
        (v[0], v[1])
    }

    /// Écrit un local typé.
    fn ecrire(&self, b: &mut FunctionBuilder, l: fir::Local, v: ir::Value) {
        match self.reps[l.0 as usize] {
            Rep::Un(var, _) => b.def_var(var, v),
            Rep::Dyn(..) => unreachable!("local Dyn écrit comme typé"),
            Rep::Ref(..) => unreachable!("local Texte, Liste ou Dict écrit comme typé"),
        }
    }

    /// Sans runtime : une référence de plus sur le texte, la liste ou le
    /// dictionnaire `v` (le compte est au même endroit).
    fn retenir_texte(&mut self, b: &mut FunctionBuilder, v: ir::Value) {
        let retenir = self.textes.as_ref().expect("soutien des textes").retenir;
        b.ins().call(retenir, &[self.ctx, v]);
    }

    /// Sans runtime : une référence de moins sur le texte `v`.
    fn relacher_texte(&mut self, b: &mut FunctionBuilder, v: ir::Value) {
        self.relacher_ref(b, fir::Type::Texte, v);
    }

    /// Sans runtime : une référence de moins sur `v`, de type `t` (texte,
    /// liste ou dictionnaire) ; à zéro, une liste relâche ses textes et ses
    /// lignes, un dictionnaire ses clés et ses valeurs.
    fn relacher_ref(&mut self, b: &mut FunctionBuilder, t: fir::Type, v: ir::Value) {
        let r = self.textes.as_ref().expect("soutien des textes");
        let f = match t {
            fir::Type::Liste(e) => *r.relacher_listes.get(&autonome::listes::Espece::de(e)).expect("soutien de cette espèce de listes"),
            fir::Type::Dict(e) => *r.relacher_dicts.get(&autonome::dicts::Espece::de(e)).expect("soutien de cette espèce de dictionnaires"),
            _ => r.relacher,
        };
        b.ins().call(f, &[self.ctx, v]);
    }

    /// Écrit un local Texte, Liste ou Dict avec une valeur dont on possède la
    /// référence : l'ancienne est relâchée (après, pour le cas où c'est la
    /// même).
    fn ecrire_texte(&mut self, b: &mut FunctionBuilder, l: fir::Local, v: ir::Value) {
        let Rep::Ref(zone) = self.reps[l.0 as usize] else { unreachable!("local non texte écrit comme texte") };
        let ancien = b.ins().stack_load(types::I64, types::I64, zone, 0);
        b.ins().stack_store(types::I64, v, zone, 0);
        let t = self.f.type_de(l);
        self.relacher_ref(b, t, ancien);
    }

    /// Écrit dans `dst` l'élément de liste ou la valeur de dictionnaire `w`
    /// (un mot) : un texte ou une liste est retenu (le conteneur garde le
    /// sien).
    fn ecrire_element(&mut self, b: &mut FunctionBuilder, dst: fir::Local, w: ir::Value) {
        match self.f.type_de(dst) {
            t if t.compte() => {
                self.retenir_texte(b, w);
                self.ecrire_texte(b, dst, w);
            }
            t => {
                let v = depuis_mot(b, t, w);
                self.ecrire(b, dst, v);
            }
        }
    }

    /// La valeur `l` en élément de liste ou en valeur de dictionnaire ; un
    /// texte ou une liste retenu (pour le conteneur).
    fn mot_retenu(&mut self, b: &mut FunctionBuilder, l: fir::Local) -> ir::Value {
        let t = self.f.type_de(l);
        let v = self.un(b, l);
        if t.compte() {
            self.retenir_texte(b, v);
        }
        en_mot(b, t, v)
    }

    /// Fonction qui écrit une clé du dictionnaire `dict`.
    fn poser_dict(&self, d: &autonome::dicts::Dicts, dict: fir::Local) -> Result<FuncId, String> {
        let e = autonome::dicts::Espece::de(valeur_de(self.f.type_de(dict))?);
        d.poser.get(&e).copied().ok_or_else(|| "écriture d'une clé non déclarée".to_string())
    }

    /// 1 si les éléments de `liste` sont des références comptées (textes,
    /// lignes), 0 sinon.
    fn drapeau_comptes(&mut self, b: &mut FunctionBuilder, liste: fir::Local) -> Result<ir::Value, String> {
        let e = element_de(self.f.type_de(liste))?;
        Ok(b.ins().iconst(types::I64, i64::from(e.compte())))
    }

    /// Écrit un local Dyn avec une valeur dont on possède la référence :
    /// l'ancienne est libérée.
    fn ecrire_dyn(&mut self, b: &mut FunctionBuilder, l: fir::Local, e: ir::Value, c: ir::Value) {
        let (ae, ac) = self.dyn_(b, l);
        self.relacher(b, ae, ac);
        match self.reps[l.0 as usize] {
            Rep::Dyn(zone) => {
                b.ins().stack_store(types::I64, e, zone, 0);
                b.ins().stack_store(types::I64, c, zone, 8);
            }
            Rep::Un(..) | Rep::Ref(..) => unreachable!("local typé écrit comme Dyn"),
        }
    }

    fn signature_service(&mut self, b: &mut FunctionBuilder, s: Service) -> ir::SigRef {
        if let Some(sig) = self.signatures.get(&s) {
            return *sig;
        }
        let mut sig = Signature::new(b.func.signature.call_conv);
        let ajouter = |liste: &mut Vec<AbiParam>, g: &Genre| match g {
            Genre::Contexte | Genre::Mot => liste.push(AbiParam::new(types::I64)),
            Genre::Valeur => {
                liste.push(AbiParam::new(types::I64));
                liste.push(AbiParam::new(types::I64));
            }
        };
        // Une valeur rendue passe par une adresse, en premier paramètre
        // (voir `fari_abi::Genre`).
        if rend_valeur(s) {
            sig.params.push(AbiParam::new(types::I64));
        }
        for g in s.parametres() {
            ajouter(&mut sig.params, g);
        }
        if !rend_valeur(s) {
            for g in s.resultats() {
                ajouter(&mut sig.returns, g);
            }
        }
        let r = b.import_signature(sig);
        self.signatures.insert(s, r);
        r
    }

    /// Appelle un service ; les arguments sont déjà aplatis (une valeur =
    /// deux mots), sans le contexte, que l'on ajoute s'il le faut.
    fn service(&mut self, b: &mut FunctionBuilder, s: Service, args: &[ir::Value]) -> Vec<ir::Value> {
        let sig = self.signature_service(b, s);
        let table = b.ins().load(types::I64, MEM, self.ctx, fari_abi::CONTEXTE_SERVICES);
        let adresse = b.ins().load(types::I64, MEM, table, fari_abi::decalage_service(s));
        let mut tous = Vec::with_capacity(args.len() + 2);
        let zone = rend_valeur(s).then(|| {
            let zone = *self.zone_rendue.get_or_insert_with(|| {
                b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, 16, 3))
            });
            tous.push(b.ins().stack_addr(types::I64, zone, 0));
            zone
        });
        if s.parametres().first() == Some(&Genre::Contexte) {
            tous.push(self.ctx);
        }
        tous.extend_from_slice(args);
        let appel = b.ins().call_indirect(sig, adresse, &tous);
        match zone {
            Some(zone) => vec![b.ins().stack_load(types::I64, types::I64, zone, 0), b.ins().stack_load(types::I64, types::I64, zone, 8)],
            None => b.inst_results(appel).to_vec(),
        }
    }

    /// Ajoute une référence si la valeur est un objet.
    fn retenir(&mut self, b: &mut FunctionBuilder, e: ir::Value, c: ir::Value) {
        self.si_objet(b, e, c, Service::Retenir);
    }

    /// Retire une référence si la valeur est un objet.
    fn relacher(&mut self, b: &mut FunctionBuilder, e: ir::Value, c: ir::Value) {
        self.si_objet(b, e, c, Service::Relacher);
    }

    fn si_objet(&mut self, b: &mut FunctionBuilder, e: ir::Value, c: ir::Value, s: Service) {
        let objet = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThanOrEqual, e, etiquette::PREMIER_OBJET as i64);
        let appel = b.create_block();
        let suite = b.create_block();
        b.ins().brif(objet, appel, &[], suite, &[]);
        b.switch_to_block(appel);
        self.service(b, s, &[e, c]);
        b.ins().jump(suite, &[]);
        b.switch_to_block(suite);
    }

    /// Bloc d'échec pour une ligne : note la ligne et sort (ou reprend).
    fn bloc_echec(&mut self, b: &mut FunctionBuilder, echec: fir::SiEchec) -> ir::Block {
        let cle = (echec.ligne, echec.vers);
        if let Some(bloc) = self.echecs.get(&cle) {
            return *bloc;
        }
        let bloc = b.create_block();
        self.echecs.insert(cle, bloc);
        bloc
    }

    /// Après une opération qui peut échouer : erreur → bloc d'échec.
    fn verifier_erreur(&mut self, b: &mut FunctionBuilder, echec: fir::SiEchec) {
        let erreur = b.ins().load(types::I64, MEM, self.ctx, fari_abi::CONTEXTE_ERREUR);
        let bloc = self.bloc_echec(b, echec);
        let suite = b.create_block();
        b.ins().brif(erreur, bloc, &[], suite, &[]);
        b.switch_to_block(suite);
    }

    /// Si `cond`, lève l'erreur `code` (avec deux mots) et échoue.
    fn lever_si(&mut self, b: &mut FunctionBuilder, cond: ir::Value, code: u64, a: ir::Value, x: ir::Value, echec: fir::SiEchec) {
        let lever = b.create_block();
        let suite = b.create_block();
        b.ins().brif(cond, lever, &[], suite, &[]);
        b.switch_to_block(lever);
        self.lever(b, code, a, x);
        let bloc = self.bloc_echec(b, echec);
        b.ins().jump(bloc, &[]);
        b.switch_to_block(suite);
    }

    /// Range l'erreur `code` (avec deux mots) : par la runtime, ou sans
    /// runtime directement dans le contexte.
    fn lever(&mut self, b: &mut FunctionBuilder, code: u64, a: ir::Value, x: ir::Value) {
        let code = b.ins().iconst(types::I64, code as i64);
        if self.autonome {
            b.ins().store(MEM, code, self.ctx, autonome::CTX_CODE);
            b.ins().store(MEM, a, self.ctx, autonome::CTX_A);
            b.ins().store(MEM, x, self.ctx, autonome::CTX_B);
        } else {
            self.service(b, Service::Lever, &[code, a, x]);
        }
    }

    fn bloc(
        &mut self,
        b: &mut FunctionBuilder,
        n: usize,
        bloc: &fir::CorpsBloc,
        r: &mut Refs,
    ) -> Result<(), String> {
        b.switch_to_block(self.blocs[n]);
        if n == 0 && self.principale && !self.autonome {
            // Début du programme : fichier source, variables globales.
            let fichier = r.texte(b, self.m.fichier);
            if self.m.globales.iter().any(|t| *t != fir::Type::Dyn) {
                return Err("variable globale typée : seulement sans runtime".into());
            }
            let globales = b.ins().iconst(types::I64, self.m.globales.len() as i64);
            self.service(b, Service::Initialiser, &[fichier, globales]);
        }
        for instr in &bloc.instrs {
            self.instr(b, instr, r)?;
        }
        match bloc.fin {
            fir::Fin::Saut(c) => {
                b.ins().jump(self.blocs[c.0 as usize], &[]);
            }
            fir::Fin::Si { cond, alors, sinon } => {
                let c = self.un(b, cond);
                b.ins().brif(c, self.blocs[alors.0 as usize], &[], self.blocs[sinon.0 as usize], &[]);
            }
            fir::Fin::Rendre(v) => {
                let vals = match v {
                    Some(l) => {
                        let vals = self.val(b, l);
                        match self.f.type_de(l) {
                            fir::Type::Dyn => self.retenir(b, vals[0], vals[1]),
                            t if t.compte() => self.retenir_texte(b, vals[0]),
                            _ => {}
                        }
                        vals
                    }
                    None => Vec::new(),
                };
                let args: Vec<ir::BlockArg> = vals.into_iter().map(ir::BlockArg::Value).collect();
                b.ins().jump(self.sortie, &args);
            }
            fir::Fin::Inaccessible => self.sortir_a_vide(b),
        }
        Ok(())
    }

    /// Sortie sans résultat utile (erreur, code inaccessible).
    fn sortir_a_vide(&mut self, b: &mut FunctionBuilder) {
        let zeros: Vec<ir::BlockArg> = match self.f.retour {
            Some(t) => type_cl(t).into_iter().map(|ty| ir::BlockArg::Value(zero(b, ty))).collect(),
            None => Vec::new(),
        };
        b.ins().jump(self.sortie, &zeros);
    }

    fn instr(
        &mut self,
        b: &mut FunctionBuilder,
        instr: &fir::Instr,
        r: &mut Refs,
    ) -> Result<(), String> {
        use fir::Instr as I;
        if self.autonome
            && matches!(instr, I::MettreDeCote { .. } | I::Remettre { .. } | I::Oublier { .. } | I::Echouer { .. } | I::NoterLigne { .. })
        {
            return Err(format!("« {} » n'existe pas sans runtime (niveau 4)", fir::AffInstr(instr)));
        }
        match instr {
            I::Constante { dst, val } => match val {
                fir::Constante::Entier(n) => {
                    let v = b.ins().iconst(types::I64, *n);
                    self.ecrire(b, *dst, v);
                }
                fir::Constante::Reel(x) => {
                    let v = b.ins().f64const(*x);
                    self.ecrire(b, *dst, v);
                }
                fir::Constante::Bool(x) => {
                    let v = b.ins().iconst(types::I8, *x as i64);
                    self.ecrire(b, *dst, v);
                }
                fir::Constante::Nul => {
                    let z = b.ins().iconst(types::I64, 0);
                    self.ecrire_dyn(b, *dst, z, z);
                }
                fir::Constante::Texte(t) => {
                    let e = b.ins().iconst(types::I64, etiquette::TEXTE as i64);
                    let c = r.texte(b, *t);
                    self.ecrire_dyn(b, *dst, e, c);
                }
            },
            I::GrandLitteral { dst, texte } => {
                let adresse = r.texte(b, *texte);
                let v = self.service(b, Service::GrandLitteral, &[adresse]);
                self.ecrire_dyn(b, *dst, v[0], v[1]);
            }
            I::Copier { dst, src } => {
                if self.f.type_de(*src) == fir::Type::Dyn {
                    let (e, c) = self.dyn_(b, *src);
                    self.retenir(b, e, c);
                    self.ecrire_dyn(b, *dst, e, c);
                } else if self.f.type_de(*src).compte() {
                    let v = self.un(b, *src);
                    self.retenir_texte(b, v);
                    self.ecrire_texte(b, *dst, v);
                } else {
                    let v = self.un(b, *src);
                    self.ecrire(b, *dst, v);
                }
            }
            I::Emballer { dst, src } => {
                let v = self.un(b, *src);
                let (e, c) = match self.f.type_de(*src) {
                    fir::Type::Entier => (etiquette::ENTIER, v),
                    fir::Type::Reel => (etiquette::REEL, b.ins().bitcast(types::I64, MemFlagsData::new(), v)),
                    _ => (etiquette::BOOL, b.ins().uextend(types::I64, v)),
                };
                let e = b.ins().iconst(types::I64, e as i64);
                self.ecrire_dyn(b, *dst, e, c);
            }
            I::Deballer { dst, src, attendu, lieu, echec } => {
                let (e, c) = self.dyn_(b, *src);
                let (code, etiq) = match attendu {
                    fir::Attendu::Entier => (verification::ATTENDU_ENTIER, etiquette::ENTIER),
                    fir::Attendu::Reel => (verification::ATTENDU_REEL, etiquette::REEL),
                    fir::Attendu::Bool => (verification::ATTENDU_BOOL, etiquette::BOOL),
                    fir::Attendu::Texte => (verification::ATTENDU_TEXTE, etiquette::TEXTE),
                    fir::Attendu::Annotation(_) => return Err("déballer vers une annotation".into()),
                };
                // Bon type : la charge directement ; sinon la runtime lève l'erreur.
                let bon = b.ins().icmp_imm_s(IntCC::Equal, e, etiq as i64);
                let mauvais = b.create_block();
                let suite = b.create_block();
                b.ins().brif(bon, suite, &[], mauvais, &[]);
                b.switch_to_block(mauvais);
                let (categorie, adresse) = r.lieu(b, *lieu);
                let code = b.ins().iconst(types::I64, (code | categorie) as i64);
                self.service(b, Service::Deballer, &[code, adresse, e, c]);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                b.switch_to_block(suite);
                match attendu {
                    fir::Attendu::Entier => self.ecrire(b, *dst, c),
                    fir::Attendu::Reel => {
                        let x = b.ins().bitcast(types::F64, MemFlagsData::new(), c);
                        self.ecrire(b, *dst, x);
                    }
                    fir::Attendu::Bool => {
                        let x = b.ins().ireduce(types::I8, c);
                        self.ecrire(b, *dst, x);
                    }
                    _ => {
                        self.retenir(b, e, c);
                        self.ecrire_dyn(b, *dst, e, c);
                    }
                }
            }
            I::Verifier { src, attendu, lieu, echec } => {
                let fir::Attendu::Annotation(annotation) = attendu else {
                    return Err("vérifier : annotation attendue".into());
                };
                let (e, c) = self.dyn_(b, *src);
                let (categorie, adresse) = r.lieu(b, *lieu);
                let code = b.ins().iconst(types::I64, categorie as i64);
                let annotation = r.texte(b, *annotation);
                self.service(b, Service::Verifier, &[code, adresse, annotation, e, c]);
                self.verifier_erreur(b, *echec);
            }
            I::NaitreListe { src, contexte, echec } => {
                let (e, c) = self.dyn_(b, *src);
                match contexte {
                    fir::ContexteListe::Connu { type_conteneur, lieu } => {
                        let (categorie, adresse) = r.lieu(b, *lieu);
                        let code = b.ins().iconst(types::I64, categorie as i64);
                        let type_conteneur = b.ins().iconst(types::I64, i64::from(*type_conteneur));
                        self.service(b, Service::NaitreListe, &[code, adresse, type_conteneur, e, c]);
                    }
                    fir::ContexteListe::Argument { fonction, indice } => {
                        let (fe, fc) = self.dyn_(b, *fonction);
                        let indice = b.ins().iconst(types::I64, i64::from(*indice));
                        self.service(b, Service::NaitreArgument, &[fe, fc, indice, e, c]);
                    }
                }
                self.verifier_erreur(b, *echec);
            }
            I::EntierVersReel { dst, src } => {
                let v = self.un(b, *src);
                let x = b.ins().fcvt_from_sint(types::F64, v);
                self.ecrire(b, *dst, x);
            }
            I::OpEntier { dst, op, a, b: rhs, echec } => {
                let x = self.un(b, *a);
                let y = self.un(b, *rhs);
                let v = self.op_entier(b, *op, x, y, *echec, r);
                self.ecrire(b, *dst, v);
            }
            I::NegEntier { dst, src, echec } => {
                let x = self.un(b, *src);
                let min = b.ins().icmp_imm_s(IntCC::Equal, x, i64::MIN);
                let zero = b.ins().iconst(types::I64, 0);
                self.lever_si(b, min, code_erreur::DEPASSEMENT | code_erreur::NEGATION << 8, x, zero, *echec);
                let r = b.ins().ineg(x);
                self.ecrire(b, *dst, r);
            }
            I::DivEntiers { dst, a, b: rhs, echec } => {
                let x = self.un(b, *a);
                let y = self.un(b, *rhs);
                let nul = b.ins().icmp_imm_s(IntCC::Equal, y, 0);
                self.lever_si(b, nul, code_erreur::DIVISION_PAR_ZERO, x, y, *echec);
                let fx = b.ins().fcvt_from_sint(types::F64, x);
                let fy = b.ins().fcvt_from_sint(types::F64, y);
                let r = b.ins().fdiv(fx, fy);
                self.ecrire(b, *dst, r);
            }
            I::OpReel { dst, op, a, b: rhs, echec } => {
                let x = self.un(b, *a);
                let y = self.un(b, *rhs);
                let v = match op {
                    fir::OpReel::Ajouter => b.ins().fadd(x, y),
                    fir::OpReel::Soustraire => b.ins().fsub(x, y),
                    fir::OpReel::Multiplier => b.ins().fmul(x, y),
                    fir::OpReel::Diviser => {
                        let zero = b.ins().f64const(0.0);
                        let nul = b.ins().fcmp(FloatCC::Equal, y, zero);
                        let z = b.ins().iconst(types::I64, 0);
                        self.lever_si(b, nul, code_erreur::DIVISION_PAR_ZERO, z, z, *echec);
                        b.ins().fdiv(x, y)
                    }
                    fir::OpReel::Modulo => {
                        let f = r.soutien()?.modulo_reel.ok_or("modulo de réels : seulement sans runtime")?;
                        let zero = b.ins().f64const(0.0);
                        let nul = b.ins().fcmp(FloatCC::Equal, y, zero);
                        let z = b.ins().iconst(types::I64, 0);
                        self.lever_si(b, nul, code_erreur::MODULO_PAR_ZERO, z, z, *echec);
                        // fmod (exact), puis le reste prend le signe du
                        // diviseur : r ≠ 0 et de signe contraire → r + y.
                        let (xb, yb) = (b.ins().bitcast(types::I64, MemFlagsData::new(), x), b.ins().bitcast(types::I64, MemFlagsData::new(), y));
                        let rb = r.appeler(b, f, &[xb, yb])[0];
                        let reste = b.ins().bitcast(types::F64, MemFlagsData::new(), rb);
                        let non_nul = b.ins().fcmp(FloatCC::NotEqual, reste, zero);
                        let r_negatif = b.ins().fcmp(FloatCC::LessThan, reste, zero);
                        let y_negatif = b.ins().fcmp(FloatCC::LessThan, y, zero);
                        let contraire = b.ins().bxor(r_negatif, y_negatif);
                        let ajuster = b.ins().band(non_nul, contraire);
                        let somme = b.ins().fadd(reste, y);
                        b.ins().select(ajuster, somme, reste)
                    }
                };
                self.ecrire(b, *dst, v);
            }
            I::NegReel { dst, src } => {
                let x = self.un(b, *src);
                let r = b.ins().fneg(x);
                self.ecrire(b, *dst, r);
            }
            I::Comparer { dst, op, a, b: rhs } => {
                let x = self.un(b, *a);
                let y = self.un(b, *rhs);
                let v = match self.f.type_de(*a) {
                    fir::Type::Reel => comparer_reels(b, *op, x, y),
                    fir::Type::Texte => {
                        let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.comparer;
                        let ordre = r.appeler(b, f, &[x, y])[0];
                        let zero = b.ins().iconst(types::I64, 0);
                        comparer_entiers(b, *op, ordre, zero)
                    }
                    _ => comparer_entiers(b, *op, x, y),
                };
                self.ecrire(b, *dst, v);
            }
            I::Non { dst, src } => {
                let x = self.un(b, *src);
                let v = b.ins().icmp_imm_s(IntCC::Equal, x, 0);
                self.ecrire(b, *dst, v);
            }
            I::Verite { dst, src } => {
                let (e, c) = self.dyn_(b, *src);
                let res = self.service(b, Service::Verite, &[e, c]);
                let v = b.ins().icmp_imm_s(IntCC::NotEqual, res[0], 0);
                self.ecrire(b, *dst, v);
            }
            I::OpDyn { dst, op, a, b: rhs, echec } => {
                let (ae, ac) = self.dyn_(b, *a);
                let (be, bc) = self.dyn_(b, *rhs);
                let (e, c) = self.op_dyn(b, *op, (ae, ac), (be, bc));
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, e, c);
            }
            I::ComparerDyn { dst, op, a, b: rhs, echec } => {
                let (ae, ac) = self.dyn_(b, *a);
                let (be, bc) = self.dyn_(b, *rhs);
                let code = b.ins().iconst(types::I64, code_comparaison(*op) as i64);
                let res = self.service(b, Service::Comparer, &[code, ae, ac, be, bc]);
                // L'égalité aussi peut échouer (deux listes circulaires).
                self.verifier_erreur(b, *echec);
                let v = b.ins().icmp_imm_s(IntCC::NotEqual, res[0], 0);
                self.ecrire(b, *dst, v);
            }
            I::NegDyn { dst, src, echec } => {
                let (e, c) = self.dyn_(b, *src);
                let res = self.service(b, Service::Oppose, &[e, c]);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::EnTexte { dst, src } => {
                let (e, c) = self.dyn_(b, *src);
                let res = self.service(b, Service::EnTexte, &[e, c]);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::Afficher { src, echec } => {
                let (e, c) = self.dyn_(b, *src);
                self.service(b, Service::Afficher, &[e, c]);
                self.verifier_erreur(b, *echec);
            }
            I::Appel { dst, fonction, args, echec } => {
                let cible = r.fonction(b, *fonction);
                let mut valeurs = vec![self.ctx];
                for a in args {
                    valeurs.extend(self.val(b, *a));
                }
                let appel = b.ins().call(cible, &valeurs);
                let resultats = b.inst_results(appel).to_vec();
                // En cas d'erreur, le résultat (zéros) n'est pas à libérer.
                self.verifier_erreur(b, *echec);
                if let Some(d) = dst {
                    match self.f.type_de(*d) {
                        fir::Type::Dyn => self.ecrire_dyn(b, *d, resultats[0], resultats[1]),
                        t if t.compte() => self.ecrire_texte(b, *d, resultats[0]),
                        _ => self.ecrire(b, *d, resultats[0]),
                    }
                } else if self.m.fonction(*fonction).retour == Some(fir::Type::Dyn) {
                    self.relacher(b, resultats[0], resultats[1]);
                } else if let Some(t) = self.m.fonction(*fonction).retour.filter(|t| t.compte()) {
                    self.relacher_ref(b, t, resultats[0]);
                }
            }
            // Sans runtime : un texte ou une liste, dans le contexte (la
            // globale garde sa référence).
            I::LireGlobale { dst, globale } if self.autonome && self.f.type_de(*dst).compte() => {
                let v = b.ins().load(types::I64, MEM, self.ctx, autonome::CTX_GLOBALES + 8 * *globale as i32);
                self.retenir_texte(b, v);
                self.ecrire_texte(b, *dst, v);
            }
            I::EcrireGlobale { globale, src } if self.autonome && self.f.type_de(*src).compte() => {
                let v = self.un(b, *src);
                self.retenir_texte(b, v);
                let d = autonome::CTX_GLOBALES + 8 * *globale as i32;
                let ancien = b.ins().load(types::I64, MEM, self.ctx, d);
                b.ins().store(MEM, v, self.ctx, d);
                let t = self.f.type_de(*src);
                self.relacher_ref(b, t, ancien);
            }
            // Sans runtime : une valeur typée, dans le contexte.
            I::LireGlobale { dst, globale } if self.autonome => {
                let t = match self.f.type_de(*dst) {
                    fir::Type::Reel => types::F64,
                    fir::Type::Bool => types::I8,
                    _ => types::I64,
                };
                let v = b.ins().load(t, MEM, self.ctx, autonome::CTX_GLOBALES + 8 * *globale as i32);
                self.ecrire(b, *dst, v);
            }
            I::EcrireGlobale { globale, src } if self.autonome => {
                let v = self.un(b, *src);
                b.ins().store(MEM, v, self.ctx, autonome::CTX_GLOBALES + 8 * *globale as i32);
            }
            I::LireGlobale { dst, globale } => {
                let base = b.ins().load(types::I64, MEM, self.ctx, fari_abi::CONTEXTE_GLOBALES);
                let d = (*globale as i32) * 16;
                let e = b.ins().load(types::I64, MEM, base, d);
                let c = b.ins().load(types::I64, MEM, base, d + 8);
                self.retenir(b, e, c);
                self.ecrire_dyn(b, *dst, e, c);
            }
            I::EcrireGlobale { globale, src } => {
                let (e, c) = self.dyn_(b, *src);
                self.retenir(b, e, c);
                let base = b.ins().load(types::I64, MEM, self.ctx, fari_abi::CONTEXTE_GLOBALES);
                let d = (*globale as i32) * 16;
                let ae = b.ins().load(types::I64, MEM, base, d);
                let ac = b.ins().load(types::I64, MEM, base, d + 8);
                b.ins().store(MEM, e, base, d);
                b.ins().store(MEM, c, base, d + 8);
                self.relacher(b, ae, ac);
            }
            I::Lever { erreur, echec } => {
                let z = b.ins().iconst(types::I64, 0);
                let (code, a, x) = match erreur {
                    fir::Erreur::CessarHorsBoucle => (code_erreur::CESSAR_HORS_BOUCLE, z, z),
                    fir::Erreur::AvantHorsBoucle => (code_erreur::AVANT_HORS_BOUCLE, z, z),
                    // Sans runtime, ce message arrête le programme en silence
                    // (code 141), comme la runtime, qui le reconnaît à son texte.
                    fir::Erreur::Message { message, .. }
                        if self.autonome && self.m.textes[message.0 as usize] == autonome::SORTIE_FERMEE =>
                    {
                        (autonome::CODE_SORTIE, z, z)
                    }
                    fir::Erreur::Message { message, indice } => {
                        let m = r.texte(b, *message);
                        let i = match indice {
                            Some(t) => r.texte(b, *t),
                            None => z,
                        };
                        (code_erreur::MESSAGE, m, i)
                    }
                };
                self.lever(b, code, a, x);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                // Le reste du bloc (inaccessible) se construit dans un bloc neuf.
                let suite = b.create_block();
                b.switch_to_block(suite);
            }
            I::AjouterVerifie { dst, deborde, a, b: rhs } => {
                let x = self.un(b, *a);
                let y = self.un(b, *rhs);
                let (somme, d) = b.ins().sadd_overflow(x, y);
                self.ecrire(b, *dst, somme);
                self.ecrire(b, *deborde, d);
            }
            I::BorneDe { dst, src, borne, stricte, echec } => {
                let (e, c) = self.dyn_(b, *src);
                let quelle = match borne {
                    fir::Borne::Debut => fari_abi::borne::DEBUT,
                    fir::Borne::Fin => fari_abi::borne::FIN,
                    fir::Borne::Pas => fari_abi::borne::PAS,
                };
                let quelle = quelle | if *stricte { fari_abi::borne::STRICTE } else { 0 };
                let quelle = b.ins().iconst(types::I64, quelle as i64);
                let res = self.service(b, Service::BorneBoucle, &[quelle, e, c]);
                self.verifier_erreur(b, *echec);
                self.ecrire(b, *dst, res[0]);
            }
            I::LeverValeur { src, echec } => {
                let (e, c) = self.dyn_(b, *src);
                self.service(b, Service::LeverValeur, &[e, c]);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                let suite = b.create_block();
                b.switch_to_block(suite);
            }
            I::Liste { dst, elements } => {
                let place = b.ins().iconst(types::I64, elements.len() as i64);
                let l = self.service(b, Service::ListeNouvelle, &[place]);
                for el in elements {
                    let (e, c) = self.dyn_(b, *el);
                    self.service(b, Service::ListeAjouter, &[l[0], l[1], e, c]);
                }
                self.ecrire_dyn(b, *dst, l[0], l[1]);
            }
            I::Indexer { dst, objet, index, echec } => {
                let args = self.dyns(b, &[*objet, *index]);
                let res = self.service(b, Service::Indexer, &args);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::IndexerEcrire { texte, objet, index, valeur, echec } => {
                let args = self.dyns(b, &[*objet, *index, *valeur]);
                let res = self.service(b, Service::IndexerEcrire, &args);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *texte, res[0], res[1]);
            }
            I::Tranche { dst, objet, debut, fin, pas, echec } => {
                let args = self.dyns(b, &[*objet, *debut, *fin, *pas]);
                let res = self.service(b, Service::Tranche, &args);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::TrancheEcrire { texte, objet, debut, fin, pas, elements, echec } => {
                let args = self.dyns(b, &[*objet, *debut, *fin, *pas, *elements]);
                let res = self.service(b, Service::TrancheEcrire, &args);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *texte, res[0], res[1]);
            }
            I::Elements { dst, src, genre, echec } => {
                let (e, c) = self.dyn_(b, *src);
                let genre = match genre {
                    fir::Iteration::Simple => fari_abi::iteration::SIMPLE,
                    fir::Iteration::Paires => fari_abi::iteration::PAIRES,
                    fir::Iteration::Parties => fari_abi::iteration::PARTIES,
                };
                let genre = b.ins().iconst(types::I64, genre as i64);
                let res = self.service(b, Service::Elements, &[genre, e, c]);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::Longueur { dst, liste } => {
                let (e, c) = self.dyn_(b, *liste);
                let res = self.service(b, Service::Longueur, &[e, c]);
                self.ecrire(b, *dst, res[0]);
            }
            I::Element { dst, liste, indice } => {
                let (e, c) = self.dyn_(b, *liste);
                let i = self.un(b, *indice);
                let res = self.service(b, Service::Element, &[e, c, i]);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::Ajouter { liste, valeur } => {
                let args = self.dyns(b, &[*liste, *valeur]);
                self.service(b, Service::ListeAjouter, &args);
            }
            I::MarquerListe { src, profonde } => {
                let (e, c) = self.dyn_(b, *src);
                let profonde = b.ins().iconst(types::I64, i64::from(*profonde));
                self.service(b, Service::MarquerListe, &[e, c, profonde]);
            }
            I::EffacerMarques { src } => {
                let (e, c) = self.dyn_(b, *src);
                self.service(b, Service::EffacerMarques, &[e, c]);
            }
            I::ControlerMarques { valeurs, ligne } => {
                let adresse = self.zone_arguments(b, valeurs);
                let nb = b.ins().iconst(types::I64, valeurs.len() as i64);
                let ligne = b.ins().iconst(types::I64, i64::from(*ligne));
                self.service(b, Service::ControlerMarques, &[adresse, nb, ligne]);
            }
            I::Dict { dst, paires } => {
                let place = b.ins().iconst(types::I64, paires.len() as i64);
                let d = self.service(b, Service::DictNouveau, &[place]);
                for (k, v) in paires {
                    let mut args = vec![d[0], d[1]];
                    args.extend(self.dyns(b, &[*k, *v]));
                    self.service(b, Service::DictPoser, &args);
                }
                self.ecrire_dyn(b, *dst, d[0], d[1]);
            }
            I::DictNoterCle { dict, cle } => {
                let args = self.dyns(b, &[*dict, *cle]);
                self.service(b, Service::DictNoterCle, &args);
            }
            I::DictPoser { dict, cle, valeur } => {
                let args = self.dyns(b, &[*dict, *cle, *valeur]);
                self.service(b, Service::DictPoser, &args);
            }
            I::Methode { dst, objet, nom, args, ligne, echec } => {
                let adresse = self.zone_arguments(b, args);
                let (oe, oc) = self.dyn_(b, *objet);
                let nom = r.texte(b, *nom);
                let nb = b.ins().iconst(types::I64, args.len() as i64);
                let ligne = b.ins().iconst(types::I64, *ligne as i64);
                let res = self.service(b, Service::Methode, &[oe, oc, nom, adresse, nb, ligne]);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::Predefinie { dst, fonction, args, ligne, echec } => {
                let adresse = self.zone_arguments(b, args);
                let fonction = b.ins().iconst(types::I64, *fonction as i64);
                let nb = b.ins().iconst(types::I64, args.len() as i64);
                let ligne = b.ins().iconst(types::I64, *ligne as i64);
                let res = self.service(b, Service::Predefinie, &[fonction, adresse, nb, ligne]);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::EstNul { dst, src } => {
                let (e, _) = self.dyn_(b, *src);
                let v = b.ins().icmp_imm_s(IntCC::Equal, e, etiquette::NUL as i64);
                self.ecrire(b, *dst, v);
            }
            I::PrendreErreur { dst } => {
                let res = self.service(b, Service::PrendreErreur, &[]);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::MettreDeCote { dst } => {
                let erreur = b.ins().load(types::I64, MEM, self.ctx, fari_abi::CONTEXTE_ERREUR);
                let z = b.ins().iconst(types::I64, 0);
                b.ins().store(MEM, z, self.ctx, fari_abi::CONTEXTE_ERREUR);
                self.ecrire(b, *dst, erreur);
            }
            I::Remettre { src, echec } => {
                let erreur = self.un(b, *src);
                b.ins().store(MEM, erreur, self.ctx, fari_abi::CONTEXTE_ERREUR);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                let suite = b.create_block();
                b.switch_to_block(suite);
            }
            I::Oublier { src } => {
                let erreur = self.un(b, *src);
                self.service(b, Service::OublierErreur, &[erreur]);
            }
            I::Echouer { echec } => {
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                let suite = b.create_block();
                b.switch_to_block(suite);
            }
            I::Contient { dst, element, collection, nier, echec } => {
                let (ee, ec) = self.dyn_(b, *element);
                let (ce, cc) = self.dyn_(b, *collection);
                let nier = b.ins().iconst(types::I64, *nier as i64);
                let res = self.service(b, Service::Contient, &[nier, ee, ec, ce, cc]);
                self.verifier_erreur(b, *echec);
                let v = b.ins().icmp_imm_s(IntCC::NotEqual, res[0], 0);
                self.ecrire(b, *dst, v);
            }
            I::Fermeture { dst, porte, nom, nb_params, captures, listes } => {
                let f = r.fonction(b, *porte);
                let code = b.ins().func_addr(types::I64, f);
                let nom = r.texte(b, *nom);
                let nb_params = b.ins().iconst(types::I64, *nb_params as i64);
                let adresse = self.zone_arguments(b, captures);
                let nb = b.ins().iconst(types::I64, captures.len() as i64);
                let listes = match listes {
                    Some(t) => r.texte(b, *t),
                    None => b.ins().iconst(types::I64, 0),
                };
                let res = self.service(b, Service::Fermeture, &[code, nom, nb_params, adresse, nb, listes]);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::Capture { dst, fonction, indice } => {
                let (e, c) = self.dyn_(b, *fonction);
                let i = b.ins().iconst(types::I64, *indice as i64);
                let res = self.service(b, Service::Capture, &[e, c, i]);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::AppelValeur { dst, fonction, args, ligne, echec } => {
                let adresse = self.zone_arguments(b, args);
                let (e, c) = self.dyn_(b, *fonction);
                let nb = b.ins().iconst(types::I64, args.len() as i64);
                let ligne = b.ins().iconst(types::I64, *ligne as i64);
                let res = self.service(b, Service::AppelValeur, &[e, c, adresse, nb, ligne]);
                self.verifier_erreur(b, *echec);
                self.ecrire_dyn(b, *dst, res[0], res[1]);
            }
            I::NoterLigne { ligne } => {
                let l = self.un(b, *ligne);
                self.service(b, Service::LigneErreur, &[l]);
            }
            I::LireArgument { dst, adresse, indice } => {
                // Emprunté à l'appelant : le local en prend une référence.
                let a = self.un(b, *adresse);
                let e = b.ins().load(types::I64, MEM, a, 16 * *indice as i32);
                let c = b.ins().load(types::I64, MEM, a, 16 * *indice as i32 + 8);
                self.retenir(b, e, c);
                self.ecrire_dyn(b, *dst, e, c);
            }
            I::EcrireResultat { adresse, src } => {
                // Le local garde sa référence (libérée à la sortie) : une de
                // plus pour l'appelant.
                let a = self.un(b, *adresse);
                let (e, c) = self.dyn_(b, *src);
                self.retenir(b, e, c);
                b.ins().store(MEM, e, a, 0);
                b.ins().store(MEM, c, a, 8);
            }
            I::Ecrire { morceaux, echec } => {
                let s = r.soutien()?.clone();
                self.ecrire_ligne(b, morceaux, *echec, &s, r)?;
            }
            I::TexteConstant { dst, texte } => {
                let v = r.texte(b, *texte);
                self.ecrire_texte(b, *dst, v);
            }
            I::Concatener { dst, a, b: rhs } => {
                let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.concatener;
                let (x, y) = (self.un(b, *a), self.un(b, *rhs));
                let v = r.appeler(b, f, &[self.ctx, x, y])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::Repeter { dst, texte, fois } => {
                let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.repeter;
                let (x, n) = (self.un(b, *texte), self.un(b, *fois));
                let v = r.appeler(b, f, &[self.ctx, x, n])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::LongueurTexte { dst, texte } => {
                let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.longueur;
                let x = self.un(b, *texte);
                let n = r.appeler(b, f, &[x])[0];
                self.ecrire(b, *dst, n);
            }
            I::VersTexte { dst, src } => {
                let t = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?;
                let (entier, reel, booleens) = (t.depuis_entier, t.depuis_reel, t.booleens);
                let x = self.un(b, *src);
                let v = match self.f.type_de(*src) {
                    fir::Type::Entier => {
                        let f = entier.ok_or("mise en texte des entiers non déclarée")?;
                        r.appeler(b, f, &[self.ctx, x])[0]
                    }
                    fir::Type::Reel => {
                        let f = reel.ok_or("mise en texte des réels non déclarée")?;
                        let bits = b.ins().bitcast(types::I64, MemFlagsData::new(), x);
                        r.appeler(b, f, &[self.ctx, bits])[0]
                    }
                    fir::Type::Bool => {
                        // Une des deux constantes : rien à allouer.
                        let [vrai, faux] = booleens.ok_or("mise en texte des booléens non déclarée")?;
                        let (a, c) = (r.adresse(b, vrai), r.adresse(b, faux));
                        b.ins().select(x, a, c)
                    }
                    autre => return Err(format!("mettre en texte une valeur de type {autre:?}")),
                };
                self.ecrire_texte(b, *dst, v);
            }
            I::IndexTexte { dst, texte, indice, echec } => {
                let t = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?;
                let position = t.position.ok_or("position dans un texte non déclarée")?;
                let caractere = t.caractere.ok_or("caractère d'un texte non déclaré")?;
                let (x, i) = (self.un(b, *texte), self.un(b, *indice));
                let p = r.appeler(b, position, &[x, i])[0];
                let hors = b.ins().icmp_imm_s(IntCC::SignedLessThan, p, 0);
                let zero = b.ins().iconst(types::I64, 0);
                self.lever_si(b, hors, autonome::CODE_INDEX, i, zero, *echec);
                let v = r.appeler(b, caractere, &[self.ctx, x, p])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::TrancheTexte { dst, texte, debut, fin, pas } => {
                let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.tranche.ok_or("tranche non déclarée")?;
                let x = self.un(b, *texte);
                let zero = b.ins().iconst(types::I64, 0);
                let d = match debut { Some(l) => self.un(b, *l), None => zero };
                let e = match fin { Some(l) => self.un(b, *l), None => zero };
                let k = self.un(b, *pas);
                let bornes = b.ins().iconst(types::I64, i64::from(debut.is_some()) | i64::from(fin.is_some()) << 1);
                let v = r.appeler(b, f, &[self.ctx, x, d, e, k, bornes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::ContientTexte { dst, texte, motif } => {
                let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.contient.ok_or("« in » non déclaré")?;
                let (x, m) = (self.un(b, *texte), self.un(b, *motif));
                let oui = r.appeler(b, f, &[x, m])[0];
                let v = b.ins().ireduce(types::I8, oui);
                self.ecrire(b, *dst, v);
            }
            I::OctetsTexte { dst, texte } => {
                let x = self.un(b, *texte);
                let n = b.ins().load(types::I64, MEM, x, 8);
                self.ecrire(b, *dst, n);
            }
            I::CaractereA { dst, suite, texte, position } => {
                let f = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?.caractere.ok_or("caractère non déclaré")?;
                let (x, p) = (self.un(b, *texte), self.un(b, *position));
                let v = r.appeler(b, f, &[self.ctx, x, p])[0];
                let w = b.ins().load(types::I64, MEM, v, 8);
                let apres = b.ins().iadd(p, w);
                self.ecrire_texte(b, *dst, v);
                self.ecrire(b, *suite, apres);
            }
            I::RemplacerCaractere { dst, texte, indice, valeur, echec } => {
                let t = r.soutien()?.textes.as_ref().ok_or("textes sans soutien")?;
                let position = t.position.ok_or("position dans un texte non déclarée")?;
                let remplacer = t.remplacer.ok_or("remplacement dans un texte non déclaré")?;
                let longueur = t.longueur;
                let (x, i, v) = (self.un(b, *texte), self.un(b, *indice), self.un(b, *valeur));
                let p = r.appeler(b, position, &[x, i])[0];
                // Hors bornes : l'erreur, avec la longueur (comptée alors seulement).
                let (hors_b, dedans) = (b.create_block(), b.create_block());
                let hors = b.ins().icmp_imm_s(IntCC::SignedLessThan, p, 0);
                b.ins().brif(hors, hors_b, &[], dedans, &[]);
                b.switch_to_block(hors_b);
                let n = r.appeler(b, longueur, &[x])[0];
                self.lever(b, autonome::CODE_INDEX_LONGUEUR, i, n);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                b.switch_to_block(dedans);
                let q = r.appeler(b, remplacer, &[self.ctx, x, p, v])[0];
                self.ecrire_texte(b, *dst, q);
            }
            I::ListeNeuve { dst, elements } => {
                let l = r.listes()?;
                let n = b.ins().iconst(types::I64, elements.len() as i64);
                let q = r.appeler(b, l.neuve, &[self.ctx, n])[0];
                if !elements.is_empty() {
                    let e = b.ins().load(types::I64, MEM, q, autonome::listes::ELEMENTS);
                    for (k, x) in elements.iter().enumerate() {
                        let t = self.f.type_de(*x);
                        let v = self.un(b, *x);
                        if t.compte() {
                            self.retenir_texte(b, v);
                        }
                        let w = en_mot(b, t, v);
                        b.ins().store(MEM, w, e, autonome::listes::DONNEES + 8 * k as i32);
                    }
                }
                self.ecrire_texte(b, *dst, q);
            }
            I::LongueurListe { dst, liste } => {
                let q = self.un(b, *liste);
                let n = b.ins().load(types::I64, MEM, q, autonome::listes::LONGUEUR);
                self.ecrire(b, *dst, n);
            }
            I::LireListe { dst, liste, indice, echec } => {
                let (q, i) = (self.un(b, *liste), self.un(b, *indice));
                let n = b.ins().load(types::I64, MEM, q, autonome::listes::LONGUEUR);
                let pos = position_liste(b, i, n);
                let hors = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, pos, n);
                let zero = b.ins().iconst(types::I64, 0);
                self.lever_si(b, hors, autonome::CODE_INDEX, i, zero, *echec);
                let w = lire_element(b, q, pos);
                self.ecrire_element(b, *dst, w);
            }
            I::ElementListe { dst, liste, position } => {
                let (q, pos) = (self.un(b, *liste), self.un(b, *position));
                let w = lire_element(b, q, pos);
                self.ecrire_element(b, *dst, w);
            }
            I::EcrireListe { liste, indice, valeur, echec } => {
                let (q, i) = (self.un(b, *liste), self.un(b, *indice));
                let n = b.ins().load(types::I64, MEM, q, autonome::listes::LONGUEUR);
                let pos = position_liste(b, i, n);
                let hors = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, pos, n);
                self.lever_si(b, hors, autonome::CODE_INDEX_LONGUEUR, i, n, *echec);
                let e = b.ins().load(types::I64, MEM, q, autonome::listes::ELEMENTS);
                let d = b.ins().ishl_imm_u(pos, 3);
                let a = b.ins().iadd(e, d);
                let t = self.f.type_de(*valeur);
                let v = self.un(b, *valeur);
                let w = en_mot(b, t, v);
                if t.compte() {
                    // La nouvelle valeur retenue avant que l'ancienne parte.
                    self.retenir_texte(b, v);
                    let ancien = b.ins().load(types::I64, MEM, a, autonome::listes::DONNEES);
                    b.ins().store(MEM, w, a, autonome::listes::DONNEES);
                    self.relacher_ref(b, t, ancien);
                } else {
                    b.ins().store(MEM, w, a, autonome::listes::DONNEES);
                }
            }
            I::AjouterListe { liste, valeur } => {
                let f = r.listes()?.ajouter.ok_or("« ajouter » non déclarée")?;
                let w = self.mot_retenu(b, *valeur);
                let q = self.un(b, *liste);
                r.appeler(b, f, &[self.ctx, q, w]);
            }
            I::InsererListe { liste, indice, valeur } => {
                let f = r.listes()?.inserer.ok_or("« inserer » non déclarée")?;
                let w = self.mot_retenu(b, *valeur);
                let (q, i) = (self.un(b, *liste), self.un(b, *indice));
                r.appeler(b, f, &[self.ctx, q, i, w]);
            }
            I::RetirerListe { dst, liste, indice, echec } => {
                let f = r.listes()?.retirer.ok_or("« pop » non déclarée")?;
                let q = self.un(b, *liste);
                let n = b.ins().load(types::I64, MEM, q, autonome::listes::LONGUEUR);
                let vide = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
                let zero = b.ins().iconst(types::I64, 0);
                self.lever_si(b, vide, autonome::CODE_POP_VIDE, zero, zero, *echec);
                let pos = match indice {
                    Some(i) => {
                        let i = self.un(b, *i);
                        let p = b.ins().iadd_imm_s(i, -1);
                        let hors = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, p, n);
                        self.lever_si(b, hors, autonome::CODE_POP_INDICE, i, n, *echec);
                        p
                    }
                    None => b.ins().iadd_imm_s(n, -1),
                };
                let w = r.appeler(b, f, &[self.ctx, q, pos])[0];
                // Un texte ou une ligne retiré : sa référence passe de la liste
                // à `dst`.
                match self.f.type_de(*dst) {
                    t if t.compte() => self.ecrire_texte(b, *dst, w),
                    t => {
                        let v = depuis_mot(b, t, w);
                        self.ecrire(b, *dst, v);
                    }
                }
            }
            I::ViderListe { liste } => {
                let e = element_de(self.f.type_de(*liste))?;
                let espece = autonome::listes::Espece::de(e);
                let q = self.un(b, *liste);
                if espece.profondeur > 1 {
                    let f = *r.listes()?.vider_lignes.get(&espece).ok_or("« vider » de lignes non déclarée")?;
                    r.appeler(b, f, &[self.ctx, q]);
                } else {
                    let f = r.listes()?.vider.ok_or("« vider » non déclarée")?;
                    let textes = b.ins().iconst(types::I64, i64::from(e == fir::Element::Texte));
                    r.appeler(b, f, &[self.ctx, q, textes]);
                }
            }
            I::TrierListe { liste } => {
                let tri = autonome::listes::Tri::de(element_de(self.f.type_de(*liste))?);
                let f = *r.listes()?.trier.get(&tri).ok_or("« trier » non déclarée")?;
                let q = self.un(b, *liste);
                r.appeler(b, f, &[self.ctx, q]);
            }
            I::CopieProfondeListe { dst, liste } => {
                let e = element_de(self.f.type_de(*liste))?;
                let espece = autonome::listes::Espece::de(e);
                let q = self.un(b, *liste);
                let v = if espece.profondeur > 1 {
                    let f = *r.listes()?.copie_profonde.get(&espece).ok_or("copie profonde non déclarée")?;
                    r.appeler(b, f, &[self.ctx, q])[0]
                } else {
                    let f = r.listes()?.copier.ok_or("« copier » non déclarée")?;
                    let textes = b.ins().iconst(types::I64, i64::from(e.compte()));
                    r.appeler(b, f, &[self.ctx, q, textes])[0]
                };
                self.ecrire_texte(b, *dst, v);
            }
            I::CopierListe { dst, liste } => {
                let f = r.listes()?.copier.ok_or("« copier » non déclarée")?;
                let q = self.un(b, *liste);
                let textes = self.drapeau_comptes(b, *liste)?;
                let v = r.appeler(b, f, &[self.ctx, q, textes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::ConcatenerListes { dst, a, b: rhs } => {
                let f = r.listes()?.concatener.ok_or("« + » de listes non déclaré")?;
                let (x, y) = (self.un(b, *a), self.un(b, *rhs));
                let textes = self.drapeau_comptes(b, *a)?;
                let v = r.appeler(b, f, &[self.ctx, x, y, textes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::RepeterListe { dst, liste, fois } => {
                let f = r.listes()?.repeter.ok_or("« * » de listes non déclaré")?;
                let (q, k) = (self.un(b, *liste), self.un(b, *fois));
                let textes = self.drapeau_comptes(b, *liste)?;
                let v = r.appeler(b, f, &[self.ctx, q, k, textes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::TrancheListe { dst, liste, debut, fin, pas } => {
                let f = r.listes()?.tranche.ok_or("tranche de liste non déclarée")?;
                let q = self.un(b, *liste);
                let zero = b.ins().iconst(types::I64, 0);
                let d = match debut { Some(l) => self.un(b, *l), None => zero };
                let e = match fin { Some(l) => self.un(b, *l), None => zero };
                let k = self.un(b, *pas);
                let bornes = b.ins().iconst(types::I64, i64::from(debut.is_some()) | i64::from(fin.is_some()) << 1);
                let textes = self.drapeau_comptes(b, *liste)?;
                let v = r.appeler(b, f, &[self.ctx, q, d, e, k, bornes, textes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::ContientListe { dst, liste, valeur } => {
                let el = element_de(self.f.type_de(*liste))?;
                let tv = self.f.type_de(*valeur);
                let v = self.un(b, *valeur);
                if let (fir::Element::Liste(ligne), fir::Type::Liste(ev)) = (el, tv) {
                    // Une liste parmi des lignes : comparée à chacune.
                    let (d, mode) = autonome::listes::comparaison(ligne.element(), ev);
                    let f = *r.listes()?.contient_lignes.get(&d).ok_or("« in » de lignes non déclaré")?;
                    let q = self.un(b, *liste);
                    let m = b.ins().iconst(types::I64, mode);
                    let res = r.appeler(b, f, &[self.ctx, q, v, m])[0];
                    let oui = b.ins().ireduce(types::I8, res);
                    self.ecrire(b, *dst, oui);
                    return Ok(());
                }
                let el = el.type_();
                let oui = match autonome::listes::mode_egalite(el, tv) {
                    None => b.ins().iconst(types::I8, 0),
                    Some(mode) => {
                        let f = r.listes()?.trouver.ok_or("« in » de liste non déclaré")?;
                        // Un entier cherché parmi des réels : mis en réel.
                        let (mode, w) = if mode == autonome::listes::egalite::REEL_ENTIER {
                            let x = b.ins().fcvt_from_sint(types::F64, v);
                            (autonome::listes::egalite::REELS, en_mot(b, fir::Type::Reel, x))
                        } else {
                            (mode, en_mot(b, tv, v))
                        };
                        let q = self.un(b, *liste);
                        let m = b.ins().iconst(types::I64, mode);
                        let res = r.appeler(b, f, &[self.ctx, q, w, m])[0];
                        b.ins().ireduce(types::I8, res)
                    }
                };
                self.ecrire(b, *dst, oui);
            }
            I::ListesEgales { dst, a, b: rhs } => {
                let ea = element_de(self.f.type_de(*a))?;
                let eb = element_de(self.f.type_de(*rhs))?;
                let (d, mode) = autonome::listes::comparaison(ea, eb);
                let f = *r.listes()?.egales.get(&d).ok_or("« = » de listes non déclaré")?;
                let (x, y) = (self.un(b, *a), self.un(b, *rhs));
                let m = b.ins().iconst(types::I64, mode);
                let res = r.appeler(b, f, &[self.ctx, x, y, m])[0];
                let v = b.ins().ireduce(types::I8, res);
                self.ecrire(b, *dst, v);
            }
            I::ListeEnTexte { dst, liste } => {
                let e = element_de(self.f.type_de(*liste))?;
                let f = *r.listes()?.en_texte.get(&autonome::listes::code(e)).ok_or("liste mise en texte non déclarée")?;
                let q = self.un(b, *liste);
                let v = r.appeler(b, f, &[self.ctx, q])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::DictNeuf { dst, paires } => {
                let d = r.dicts()?;
                let n = b.ins().iconst(types::I64, paires.len() as i64);
                let q = r.appeler(b, d.neuf, &[self.ctx, n])[0];
                if !paires.is_empty() {
                    let poser = self.poser_dict(&d, *dst)?;
                    for (k, v) in paires {
                        let w = self.mot_retenu(b, *v);
                        let cle = self.un(b, *k);
                        r.appeler(b, poser, &[self.ctx, q, cle, w]);
                    }
                }
                self.ecrire_texte(b, *dst, q);
            }
            I::LongueurDict { dst, dict } => {
                let q = self.un(b, *dict);
                let n = b.ins().load(types::I64, MEM, q, autonome::dicts::LONGUEUR);
                self.ecrire(b, *dst, n);
            }
            I::LireDict { dst, dict, cle, echec } => {
                let f = r.dicts()?.chercher.ok_or("recherche d'une clé non déclarée")?;
                let (q, k) = (self.un(b, *dict), self.un(b, *cle));
                let x = r.appeler(b, f, &[q, k])[0];
                let (absente, presente) = (b.create_block(), b.create_block());
                b.ins().brif(x, presente, &[], absente, &[]);
                b.switch_to_block(absente);
                // L'erreur garde la clé (`autonome::CODE_CLE`).
                self.retenir_texte(b, k);
                let zero = b.ins().iconst(types::I64, 0);
                self.lever(b, autonome::CODE_CLE, k, zero);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                b.switch_to_block(presente);
                let w = b.ins().load(types::I64, MEM, x, autonome::dicts::VALEUR);
                self.ecrire_element(b, *dst, w);
            }
            I::PoserDict { dict, cle, valeur } => {
                let poser = self.poser_dict(&r.dicts()?, *dict)?;
                let w = self.mot_retenu(b, *valeur);
                let (q, k) = (self.un(b, *dict), self.un(b, *cle));
                r.appeler(b, poser, &[self.ctx, q, k, w]);
            }
            I::ContientDict { dst, dict, cle } => {
                let f = r.dicts()?.chercher.ok_or("recherche d'une clé non déclarée")?;
                let (q, k) = (self.un(b, *dict), self.un(b, *cle));
                let x = r.appeler(b, f, &[q, k])[0];
                let oui = b.ins().icmp_imm_s(IntCC::NotEqual, x, 0);
                self.ecrire(b, *dst, oui);
            }
            I::ObtenirDict { dst, dict, cle, defaut } => {
                let f = r.dicts()?.chercher.ok_or("recherche d'une clé non déclarée")?;
                let (q, k) = (self.un(b, *dict), self.un(b, *cle));
                let x = r.appeler(b, f, &[q, k])[0];
                let v = self.un(b, *defaut);
                let d = en_mot(b, self.f.type_de(*defaut), v);
                let (presente, suite) = (b.create_block(), b.create_block());
                b.append_block_param(suite, types::I64);
                b.ins().brif(x, presente, &[], suite, &[ir::BlockArg::Value(d)]);
                b.switch_to_block(presente);
                let w = b.ins().load(types::I64, MEM, x, autonome::dicts::VALEUR);
                b.ins().jump(suite, &[ir::BlockArg::Value(w)]);
                b.switch_to_block(suite);
                let w = b.block_params(suite)[0];
                self.ecrire_element(b, *dst, w);
            }
            I::RetirerDict { dict, cle } => {
                let f = r.dicts()?.retirer.ok_or("« retirer » non déclarée")?;
                let (q, k) = (self.un(b, *dict), self.un(b, *cle));
                let w = r.appeler(b, f, &[self.ctx, q, k])[0];
                let t = valeur_de(self.f.type_de(*dict))?.type_();
                if t.compte() {
                    self.relacher_ref(b, t, w);
                }
            }
            I::ViderDict { dict } => {
                let e = autonome::dicts::Espece::de(valeur_de(self.f.type_de(*dict))?);
                let f = *r.dicts()?.vider.get(&e).ok_or("« vider » d'un dictionnaire non déclarée")?;
                let q = self.un(b, *dict);
                r.appeler(b, f, &[self.ctx, q]);
            }
            I::CopierDict { dst, dict } => {
                let f = r.dicts()?.copier.ok_or("« copier » d'un dictionnaire non déclarée")?;
                let e = valeur_de(self.f.type_de(*dict))?;
                let q = self.un(b, *dict);
                let comptes = b.ins().iconst(types::I64, i64::from(e.compte()));
                let v = r.appeler(b, f, &[self.ctx, q, comptes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::CopieProfondeDict { dst, dict } => {
                let e = valeur_de(self.f.type_de(*dict))?;
                let q = self.un(b, *dict);
                let v = if let autonome::dicts::Espece::Listes(l) = autonome::dicts::Espece::de(e) {
                    let f = *r.dicts()?.copie_profonde.get(&l).ok_or("copie profonde d'un dictionnaire non déclarée")?;
                    r.appeler(b, f, &[self.ctx, q])[0]
                } else {
                    let f = r.dicts()?.copier.ok_or("« copier » d'un dictionnaire non déclarée")?;
                    let comptes = b.ins().iconst(types::I64, i64::from(e.compte()));
                    r.appeler(b, f, &[self.ctx, q, comptes])[0]
                };
                self.ecrire_texte(b, *dst, v);
            }
            I::MettreAJourDict { dict, autre } => {
                let e = autonome::dicts::Espece::de(valeur_de(self.f.type_de(*dict))?);
                let f = *r.dicts()?.mettre_a_jour.get(&e).ok_or("« mettre_a_jour » non déclarée")?;
                let (q, x) = (self.un(b, *dict), self.un(b, *autre));
                r.appeler(b, f, &[self.ctx, q, x]);
            }
            I::DictsEgaux { dst, a, b: rhs } => {
                let c = autonome::dicts::Comparaison::de(valeur_de(self.f.type_de(*a))?, valeur_de(self.f.type_de(*rhs))?);
                let f = *r.dicts()?.egaux.get(&c).ok_or("« = » de dictionnaires non déclaré")?;
                let (x, y) = (self.un(b, *a), self.un(b, *rhs));
                let res = r.appeler(b, f, &[self.ctx, x, y])[0];
                let v = b.ins().ireduce(types::I8, res);
                self.ecrire(b, *dst, v);
            }
            I::DictEnTexte { dst, dict } => {
                let e = valeur_de(self.f.type_de(*dict))?;
                let f = *r.dicts()?.en_texte.get(&autonome::dicts::code(e)).ok_or("dictionnaire mis en texte non déclaré")?;
                let q = self.un(b, *dict);
                let v = r.appeler(b, f, &[self.ctx, q])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::ClesDict { dst, dict } | I::ValeursDict { dst, dict } => {
                let f = r.dicts()?.colonne.ok_or("liste des clés ou des valeurs non déclarée")?;
                let (colonne, comptes) = match instr {
                    I::ClesDict { .. } => (autonome::dicts::COLONNE_CLES, true),
                    _ => (autonome::dicts::COLONNE_VALEURS, valeur_de(self.f.type_de(*dict))?.compte()),
                };
                let q = self.un(b, *dict);
                let colonne = b.ins().iconst(types::I64, colonne);
                let comptes = b.ins().iconst(types::I64, i64::from(comptes));
                let v = r.appeler(b, f, &[self.ctx, q, colonne, comptes])[0];
                self.ecrire_texte(b, *dst, v);
            }
            I::FonctionReelle { dst, f, src } => {
                let x = self.un(b, *src);
                let v = fonctions_reelles::fonction_reelle(b, *f, x);
                self.ecrire(b, *dst, v);
            }
            I::FonctionEntiere { dst, f, src } => {
                let x = self.un(b, *src);
                let v = fonctions_reelles::fonction_entiere(b, *f, x);
                self.ecrire(b, *dst, v);
            }
            I::ReelVersEntier { dst, src } => {
                let x = self.un(b, *src);
                let v = b.ins().fcvt_to_sint_sat(types::I64, x);
                self.ecrire(b, *dst, v);
            }
            I::LeverAvecValeur { avant, valeur, apres, sans_decimale, echec } => {
                if !self.autonome {
                    return Err("erreur avec une valeur : seulement sans runtime".into());
                }
                let a = r.texte(b, *avant);
                let c = r.texte(b, *apres);
                let v = self.un(b, *valeur);
                let (genre, mot) = if self.f.type_de(*valeur) == fir::Type::Reel {
                    let genre = if *sans_decimale { autonome::VALEUR_REEL_SANS_DECIMALE } else { autonome::VALEUR_REEL };
                    (genre, b.ins().bitcast(types::I64, MemFlagsData::new(), v))
                } else {
                    (autonome::VALEUR_ENTIER, v)
                };
                b.ins().store(MEM, c, self.ctx, autonome::CTX_C);
                self.lever(b, autonome::CODE_VALEUR | genre << 8, a, mot);
                let bloc = self.bloc_echec(b, *echec);
                b.ins().jump(bloc, &[]);
                let suite = b.create_block();
                b.switch_to_block(suite);
            }
        }
        Ok(())
    }

    /// Adresse d'arguments `Dyn` consécutifs sur la pile (deux mots
    /// chacun) ; 0 s'il n'y en a pas.
    /// Sans runtime : `dist` de valeurs typées et de textes. La ligne est
    /// construite sur la pile (sa taille la plus grande est connue) ou, avec
    /// des textes calculés, dans un bloc de leur allocateur ; puis écrite
    /// d'un seul appel système.
    fn ecrire_ligne(&mut self, b: &mut FunctionBuilder, morceaux: &[fir::Morceau], echec: fir::SiEchec, s: &autonome::Soutien, r: &mut Refs) -> Result<(), String> {
        let mut taille = 1u32;
        let mut textes = Vec::new();
        for m in morceaux {
            taille += match m {
                fir::Morceau::Texte(t) => self.m.textes[t.0 as usize].len() as u32,
                fir::Morceau::Valeur(l) => match self.f.type_de(*l) {
                    fir::Type::Entier => autonome::CHIFFRES_MAX,
                    fir::Type::Bool => 4,
                    fir::Type::Reel => affichage_reel::TAILLE_REEL,
                    fir::Type::Texte => {
                        textes.push(*l);
                        0
                    }
                    autre => return Err(format!("écrire une valeur de type {autre:?} : pas encore sans runtime")),
                },
            };
        }
        let (debut, bloc) = if textes.is_empty() {
            let zone = b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, taille, 0));
            (b.ins().stack_addr(types::I64, zone, 0), None)
        } else {
            let t = s.textes.as_ref().ok_or("textes sans soutien")?;
            let mut total = b.ins().iconst(types::I64, i64::from(taille));
            for l in &textes {
                let v = self.un(b, *l);
                let n = b.ins().load(types::I64, MEM, v, 8);
                total = b.ins().iadd(total, n);
            }
            let q = r.appeler(b, t.allouer, &[self.ctx, total])[0];
            (b.ins().iadd_imm_s(q, 16), Some(q))
        };
        let mut pos = debut;
        for m in morceaux {
            match m {
                fir::Morceau::Valeur(l) if self.f.type_de(*l) == fir::Type::Texte => {
                    let v = self.un(b, *l);
                    let n = b.ins().load(types::I64, MEM, v, 8);
                    let octets = b.ins().iadd_imm_s(v, 16);
                    r.appeler(b, s.copier, &[pos, octets, n]);
                    pos = b.ins().iadd(pos, n);
                }
                fir::Morceau::Texte(t) => {
                    let n = self.m.textes[t.0 as usize].len() as i64;
                    if n == 0 {
                        continue;
                    }
                    // Les octets suivent l'en-tête (voir `donnees_texte`).
                    let adresse = r.texte(b, *t);
                    let octets = b.ins().iadd_imm_s(adresse, 16);
                    let n = b.ins().iconst(types::I64, n);
                    r.appeler(b, s.copier, &[pos, octets, n]);
                    pos = b.ins().iadd(pos, n);
                }
                fir::Morceau::Valeur(l) if self.f.type_de(*l) == fir::Type::Bool => {
                    // « vrai » ou « faux » : quatre octets (petit-boutiste).
                    let v = self.un(b, *l);
                    let vrai = b.ins().iconst(types::I32, i64::from(u32::from_le_bytes(*b"vrai")));
                    let faux = b.ins().iconst(types::I32, i64::from(u32::from_le_bytes(*b"faux")));
                    let mot = b.ins().select(v, vrai, faux);
                    b.ins().store(MemFlagsData::new().with_notrap(), mot, pos, 0);
                    pos = b.ins().iadd_imm_s(pos, 4);
                }
                fir::Morceau::Valeur(l) if self.f.type_de(*l) == fir::Type::Reel => {
                    let v = self.un(b, *l);
                    let bits = b.ins().bitcast(types::I64, MemFlagsData::new(), v);
                    let f = s.reel.as_ref().ok_or("affichage des réels non déclaré")?.reel;
                    let n = r.appeler(b, f, &[pos, bits])[0];
                    pos = b.ins().iadd(pos, n);
                }
                fir::Morceau::Valeur(l) => {
                    let v = self.un(b, *l);
                    let n = r.appeler(b, s.entier, &[pos, v])[0];
                    pos = b.ins().iadd(pos, n);
                }
            }
        }
        let saut = b.ins().iconst(types::I8, i64::from(b'\n'));
        b.ins().store(MemFlagsData::new().with_notrap(), saut, pos, 0);
        let fin = b.ins().iadd_imm_s(pos, 1);
        let n = b.ins().isub(fin, debut);
        r.appeler(b, s.ecrire_ligne, &[self.ctx, debut, n]);
        if let Some(q) = bloc {
            self.relacher_texte(b, q);
        }
        self.verifier_erreur(b, echec);
        Ok(())
    }

    fn zone_arguments(&self, b: &mut FunctionBuilder, args: &[fir::Local]) -> ir::Value {
        if args.is_empty() {
            return b.ins().iconst(types::I64, 0);
        }
        let zone = b.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot, 16 * args.len() as u32, 3));
        for (i, a) in args.iter().enumerate() {
            let (e, c) = self.dyn_(b, *a);
            b.ins().stack_store(types::I64, e, zone, 16 * i as i32);
            b.ins().stack_store(types::I64, c, zone, 16 * i as i32 + 8);
        }
        b.ins().stack_addr(types::I64, zone, 0)
    }

    /// Locaux `Dyn` aplatis en mots (étiquette, charge), dans l'ordre.
    fn dyns(&self, b: &mut FunctionBuilder, locaux: &[fir::Local]) -> Vec<ir::Value> {
        let mut mots = Vec::with_capacity(2 * locaux.len());
        for l in locaux {
            let (e, c) = self.dyn_(b, *l);
            mots.push(e);
            mots.push(c);
        }
        mots
    }

    /// Opération entière vérifiée.
    fn op_entier(&mut self, b: &mut FunctionBuilder, op: fir::OpEntier, x: ir::Value, y: ir::Value, echec: fir::SiEchec, r: &mut Refs) -> ir::Value {
        use fari_abi::operation as o;
        let depasse = |op: u64| code_erreur::DEPASSEMENT | op << 8;
        match op {
            fir::OpEntier::Ajouter | fir::OpEntier::Soustraire | fir::OpEntier::Multiplier => {
                let (r, debord, code) = match op {
                    fir::OpEntier::Ajouter => { let (r, d) = b.ins().sadd_overflow(x, y); (r, d, o::AJOUTER) }
                    fir::OpEntier::Soustraire => { let (r, d) = b.ins().ssub_overflow(x, y); (r, d, o::SOUSTRAIRE) }
                    _ => { let (r, d) = b.ins().smul_overflow(x, y); (r, d, o::MULTIPLIER) }
                };
                self.lever_si(b, debord, depasse(code), x, y, echec);
                r
            }
            fir::OpEntier::DiviserPlancher => {
                let nul = b.ins().icmp_imm_s(IntCC::Equal, y, 0);
                self.lever_si(b, nul, code_erreur::DIVISION_ENTIERE_PAR_ZERO, x, y, echec);
                let min = b.ins().icmp_imm_s(IntCC::Equal, x, i64::MIN);
                let moins_un = b.ins().icmp_imm_s(IntCC::Equal, y, -1);
                let debord = b.ins().band(min, moins_un);
                self.lever_si(b, debord, depasse(o::DIVISER_ENTIER), x, y, echec);
                let q = b.ins().sdiv(x, y);
                let r = b.ins().srem(x, y);
                // floor : q - 1 si le reste est non nul et de signe opposé au diviseur.
                let reste = b.ins().icmp_imm_s(IntCC::NotEqual, r, 0);
                let signes = b.ins().bxor(r, y);
                let opposes = b.ins().icmp_imm_s(IntCC::SignedLessThan, signes, 0);
                let ajuster = b.ins().band(reste, opposes);
                let un = b.ins().uextend(types::I64, ajuster);
                b.ins().isub(q, un)
            }
            fir::OpEntier::Modulo => {
                let nul = b.ins().icmp_imm_s(IntCC::Equal, y, 0);
                self.lever_si(b, nul, code_erreur::MODULO_PAR_ZERO, x, y, echec);
                // a % -1 vaut 0 (et le processeur refuserait le plus petit entier).
                let moins_un = b.ins().icmp_imm_s(IntCC::Equal, y, -1);
                let un = b.ins().iconst(types::I64, 1);
                let diviseur = b.ins().select(moins_un, un, y);
                let r = b.ins().srem(x, diviseur);
                let reste = b.ins().icmp_imm_s(IntCC::NotEqual, r, 0);
                let signes = b.ins().bxor(r, y);
                let opposes = b.ins().icmp_imm_s(IntCC::SignedLessThan, signes, 0);
                let ajuster = b.ins().band(reste, opposes);
                let plus = b.ins().iadd(r, y);
                b.ins().select(ajuster, plus, r)
            }
            fir::OpEntier::Puissance if self.autonome => {
                let f = r.soutien().expect("niveau 4").puissance;
                let v = r.appeler(b, f, &[self.ctx, x, y]);
                self.verifier_erreur(b, echec);
                v[0]
            }
            fir::OpEntier::Puissance => {
                let r = self.service(b, Service::PuissanceEntiere, &[x, y]);
                self.verifier_erreur(b, echec);
                r[0]
            }
        }
    }

    /// Opération dynamique ; entiers 64 bits sans débordement : sur place.
    fn op_dyn(&mut self, b: &mut FunctionBuilder, op: fir::OpDyn, (ae, ac): (ir::Value, ir::Value), (be, bc): (ir::Value, ir::Value)) -> (ir::Value, ir::Value) {
        use fari_abi::operation as o;
        let code = match op {
            fir::OpDyn::Ajouter => o::AJOUTER,
            fir::OpDyn::Soustraire => o::SOUSTRAIRE,
            fir::OpDyn::Multiplier => o::MULTIPLIER,
            fir::OpDyn::Diviser => o::DIVISER,
            fir::OpDyn::DiviserPlancher => o::DIVISER_ENTIER,
            fir::OpDyn::Modulo => o::MODULO,
            fir::OpDyn::Puissance => o::PUISSANCE,
        };
        let rapide = matches!(op, fir::OpDyn::Ajouter | fir::OpDyn::Soustraire | fir::OpDyn::Multiplier);
        if !rapide {
            let code = b.ins().iconst(types::I64, code as i64);
            let r = self.service(b, Service::Operation, &[code, ae, ac, be, bc]);
            return (r[0], r[1]);
        }
        let fin = b.create_block();
        b.append_block_param(fin, types::I64);
        b.append_block_param(fin, types::I64);
        let lent = b.create_block();
        let deux_entiers = b.create_block();
        let ea = b.ins().icmp_imm_s(IntCC::Equal, ae, etiquette::ENTIER as i64);
        let eb = b.ins().icmp_imm_s(IntCC::Equal, be, etiquette::ENTIER as i64);
        let entiers = b.ins().band(ea, eb);
        b.ins().brif(entiers, deux_entiers, &[], lent, &[]);
        b.switch_to_block(deux_entiers);
        let (r, debord) = match op {
            fir::OpDyn::Ajouter => b.ins().sadd_overflow(ac, bc),
            fir::OpDyn::Soustraire => b.ins().ssub_overflow(ac, bc),
            _ => b.ins().smul_overflow(ac, bc),
        };
        let etiq = b.ins().iconst(types::I64, etiquette::ENTIER as i64);
        b.ins().brif(debord, lent, &[], fin, &[ir::BlockArg::Value(etiq), ir::BlockArg::Value(r)]);
        b.switch_to_block(lent);
        let code = b.ins().iconst(types::I64, code as i64);
        let r = self.service(b, Service::Operation, &[code, ae, ac, be, bc]);
        b.ins().jump(fin, &[ir::BlockArg::Value(r[0]), ir::BlockArg::Value(r[1])]);
        b.switch_to_block(fin);
        let p = b.block_params(fin);
        (p[0], p[1])
    }

    /// Construit les blocs d'échec et la sortie.
    fn terminer(&mut self, b: &mut FunctionBuilder) {
        let mut echecs: Vec<_> = self.echecs.iter().map(|(k, v)| (*k, *v)).collect();
        echecs.sort_by_key(|((ligne, vers), _)| (*ligne, vers.map(|v| v.0)));
        for ((ligne, vers), bloc) in echecs {
            b.switch_to_block(bloc);
            if self.autonome {
                // La ligne de l'erreur : la première notée (la plus profonde).
                if ligne > 0 {
                    let avant = b.ins().load(types::I64, MEM, self.ctx, autonome::CTX_LIGNE);
                    let l = b.ins().iconst(types::I64, ligne as i64);
                    let aucune = b.ins().icmp_imm_s(IntCC::Equal, avant, 0);
                    let nouvelle = b.ins().select(aucune, l, avant);
                    b.ins().store(MEM, nouvelle, self.ctx, autonome::CTX_LIGNE);
                }
            } else {
                let l = b.ins().iconst(types::I64, ligne as i64);
                self.service(b, Service::LigneErreur, &[l]);
            }
            match vers {
                Some(v) => {
                    b.ins().jump(self.blocs[v.0 as usize], &[]);
                }
                None => self.sortir_a_vide(b),
            }
        }
        b.switch_to_block(self.sortie);
        let resultats = b.block_params(self.sortie).to_vec();
        for (n, t) in self.f.locaux.iter().enumerate() {
            if *t == fir::Type::Dyn {
                let (e, c) = self.dyn_(b, fir::Local(n as u32));
                self.relacher(b, e, c);
            } else if t.compte() {
                let v = self.un(b, fir::Local(n as u32));
                self.relacher_ref(b, *t, v);
            }
        }
        b.ins().return_(&resultats);
    }
}

/// Sans runtime : place (à partir de 0) de l'élément d'indice `i` (à partir
/// de 1, négatif depuis la fin) d'une liste de longueur `n`, comme
/// `Value::index_get` ; hors bornes : une place au moins égale à `n` (sans
/// signe).
fn position_liste(b: &mut FunctionBuilder, i: ir::Value, n: ir::Value) -> ir::Value {
    let negatif = b.ins().icmp_imm_s(IntCC::SignedLessThan, i, 0);
    let depuis_fin = b.ins().iadd(n, i);
    let depuis_debut = b.ins().iadd_imm_s(i, -1);
    b.ins().select(negatif, depuis_fin, depuis_debut)
}

/// Sans runtime : l'élément à la place `pos` (dans les bornes) de la liste
/// `q`, un mot.
fn lire_element(b: &mut FunctionBuilder, q: ir::Value, pos: ir::Value) -> ir::Value {
    let e = b.ins().load(types::I64, MEM, q, autonome::listes::ELEMENTS);
    let d = b.ins().ishl_imm_u(pos, 3);
    let a = b.ins().iadd(e, d);
    b.ins().load(types::I64, MEM, a, autonome::listes::DONNEES)
}

/// Sans runtime : une valeur de type `t` en élément de liste (un mot).
fn en_mot(b: &mut FunctionBuilder, t: fir::Type, v: ir::Value) -> ir::Value {
    match t {
        fir::Type::Reel => b.ins().bitcast(types::I64, MemFlagsData::new(), v),
        fir::Type::Bool => b.ins().uextend(types::I64, v),
        _ => v,
    }
}

/// Sans runtime : un élément de liste (un mot) en valeur de type `t`.
fn depuis_mot(b: &mut FunctionBuilder, t: fir::Type, w: ir::Value) -> ir::Value {
    match t {
        fir::Type::Reel => b.ins().bitcast(types::F64, MemFlagsData::new(), w),
        fir::Type::Bool => b.ins().ireduce(types::I8, w),
        _ => w,
    }
}

/// Type des éléments d'un local liste.
fn element_de(t: fir::Type) -> Result<fir::Element, String> {
    match t {
        fir::Type::Liste(e) => Ok(e),
        autre => Err(format!("liste attendue, {autre:?} trouvé")),
    }
}

/// Type des valeurs d'un local dictionnaire.
fn valeur_de(t: fir::Type) -> Result<fir::Element, String> {
    match t {
        fir::Type::Dict(e) => Ok(e),
        autre => Err(format!("dictionnaire attendu, {autre:?} trouvé")),
    }
}

fn zero(b: &mut FunctionBuilder, ty: ir::Type) -> ir::Value {
    if ty == types::F64 { b.ins().f64const(0.0) } else { b.ins().iconst(ty, 0) }
}

fn code_comparaison(op: fir::Cmp) -> u64 {
    use fari_abi::comparaison::*;
    match op {
        fir::Cmp::Egal => EGAL,
        fir::Cmp::Different => DIFFERENT,
        fir::Cmp::Inferieur => INFERIEUR,
        fir::Cmp::Superieur => SUPERIEUR,
        fir::Cmp::InferieurEgal => INFERIEUR_EGAL,
        fir::Cmp::SuperieurEgal => SUPERIEUR_EGAL,
    }
}

fn comparer_entiers(b: &mut FunctionBuilder, op: fir::Cmp, x: ir::Value, y: ir::Value) -> ir::Value {
    let cc = match op {
        fir::Cmp::Egal => IntCC::Equal,
        fir::Cmp::Different => IntCC::NotEqual,
        fir::Cmp::Inferieur => IntCC::SignedLessThan,
        fir::Cmp::Superieur => IntCC::SignedGreaterThan,
        fir::Cmp::InferieurEgal => IntCC::SignedLessThanOrEqual,
        fir::Cmp::SuperieurEgal => IntCC::SignedGreaterThanOrEqual,
    };
    b.ins().icmp(cc, x, y)
}

/// Comparaisons de réels au sens de Fari (voir `fir::Cmp`).
fn comparer_reels(b: &mut FunctionBuilder, op: fir::Cmp, x: ir::Value, y: ir::Value) -> ir::Value {
    match op {
        fir::Cmp::Egal => b.ins().fcmp(FloatCC::Equal, x, y),
        fir::Cmp::Different => {
            let e = b.ins().fcmp(FloatCC::Equal, x, y);
            b.ins().icmp_imm_s(IntCC::Equal, e, 0)
        }
        fir::Cmp::Inferieur => b.ins().fcmp(FloatCC::LessThan, x, y),
        fir::Cmp::Superieur => b.ins().fcmp(FloatCC::LessThan, y, x),
        fir::Cmp::InferieurEgal => {
            let r = b.ins().fcmp(FloatCC::LessThan, y, x);
            b.ins().icmp_imm_s(IntCC::Equal, r, 0)
        }
        fir::Cmp::SuperieurEgal => {
            let r = b.ins().fcmp(FloatCC::LessThan, x, y);
            b.ins().icmp_imm_s(IntCC::Equal, r, 0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fir::{Constante, Fin, Instr, SiEchec, Type};
    use std::path::Path;

    /// `dist 40 + 2` puis une fonction `carre(n: entier) rend entier`.
    fn module_exemple() -> fir::Module {
        let mut m = fir::Module::default();
        m.fichier = m.texte("exemple.fari");
        let mut carre = fir::Fonction::nouvelle("carre", &[Type::Entier], Some(Type::Entier));
        let r = carre.local(Type::Entier);
        carre.blocs[0].instrs.push(Instr::OpEntier {
            dst: r,
            op: fir::OpEntier::Multiplier,
            a: fir::Local(0),
            b: fir::Local(0),
            echec: SiEchec::remonter(2),
        });
        carre.blocs[0].fin = Fin::Rendre(Some(r));
        let carre = m.ajouter(carre);
        // Porte d'entrée (fonction employée comme valeur) : son adresse est
        // prise par `Fermeture`, une relocation de plus dans chaque format.
        let mut porte = fir::Fonction::nouvelle("porte", &[Type::Dyn, Type::Entier, Type::Entier, Type::Entier, Type::Entier], None);
        porte.blocs[0].fin = Fin::Rendre(None);
        let porte = m.ajouter(porte);
        let mut p = fir::Fonction::nouvelle("principale", &[], None);
        let (a, b, c, d, t) = (p.local(Type::Entier), p.local(Type::Entier), p.local(Type::Entier), p.local(Type::Dyn), p.local(Type::Dyn));
        let f = p.local(Type::Dyn);
        let texte = m.texte("bonjour");
        let nom = m.texte("porte");
        let i = &mut p.blocs[0].instrs;
        i.push(Instr::Fermeture { dst: f, porte, nom, nb_params: 0, captures: vec![], listes: None });
        i.push(Instr::Afficher { src: f, echec: SiEchec::remonter(1) });
        i.push(Instr::Constante { dst: a, val: Constante::Entier(40) });
        i.push(Instr::Constante { dst: b, val: Constante::Entier(2) });
        i.push(Instr::OpEntier { dst: c, op: fir::OpEntier::Ajouter, a, b, echec: SiEchec::remonter(1) });
        i.push(Instr::Appel { dst: Some(c), fonction: carre, args: vec![c], echec: SiEchec::remonter(3) });
        i.push(Instr::Emballer { dst: d, src: c });
        i.push(Instr::Afficher { src: d, echec: SiEchec::remonter(3) });
        i.push(Instr::Constante { dst: t, val: Constante::Texte(texte) });
        i.push(Instr::OpDyn { dst: t, op: fir::OpDyn::Ajouter, a: t, b: d, echec: SiEchec::remonter(4) });
        i.push(Instr::Afficher { src: t, echec: SiEchec::remonter(4) });
        p.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(p);
        m
    }

    #[test]
    fn objet_elf_x86_64() {
        let objet = generer(&module_exemple(), "x86_64-unknown-linux-musl").unwrap();
        assert_eq!(&objet[..4], b"\x7fELF");
        assert_eq!(u16::from_le_bytes([objet[18], objet[19]]), 62, "EM_X86_64");
        if let Ok(chemin) = std::env::var("FARI_GEN_OBJET") {
            std::fs::write(chemin, &objet).unwrap();
        }
    }

    #[test]
    fn objet_elf_aarch64() {
        let objet = generer(&module_exemple(), "aarch64-unknown-linux-musl").unwrap();
        assert_eq!(&objet[..4], b"\x7fELF");
        assert_eq!(u16::from_le_bytes([objet[18], objet[19]]), 183, "EM_AARCH64");
    }

    /// Mach-O 64 bits (macOS) : signature, processeur, fichier objet ; les
    /// noms y prennent un « _ » devant (convention d'Apple).
    #[test]
    fn objet_macho() {
        for (triple, processeur) in [("aarch64-apple-darwin", 0x0100_000C_u32), ("x86_64-apple-darwin", 0x0100_0007)] {
            let objet = generer(&module_exemple(), triple).unwrap();
            let mot = |a: usize| u32::from_le_bytes(objet[a..a + 4].try_into().unwrap());
            assert_eq!(mot(0), 0xFEED_FACF, "{triple}");
            assert_eq!(mot(4), processeur, "{triple}");
            assert_eq!(mot(12), 1, "{triple} : MH_OBJECT");
            assert!(objet.windows(12).any(|w| w == b"_fari_entree"), "{triple}");
            if let Ok(dossier) = std::env::var("FARI_GEN_OBJET_MACHO") {
                std::fs::write(Path::new(&dossier).join(format!("{triple}.o")), &objet).unwrap();
            }
        }
    }

    #[test]
    fn cible_inconnue() {
        let e = generer(&module_exemple(), "pdp11-inconnu").unwrap_err();
        assert!(e.contains("pdp11"), "{e}");
    }
}
