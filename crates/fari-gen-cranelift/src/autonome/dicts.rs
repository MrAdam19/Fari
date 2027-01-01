//! Dictionnaires sans runtime (niveau 4) : `dict[texte, V]`, V étant un
//! entier, un réel, un booléen, un texte ou une liste typée ; produits par
//! Cranelift comme le reste du soutien.
//!
//! # Blocs
//!
//! Un dictionnaire est un bloc de 40 octets de l'allocateur des textes :
//! `{compte, 40, clés, entrées employées, masque, entrées, table}`. Les
//! entrées sont dans un second bloc (0 tant qu'il n'y en a pas), remplacé
//! quand il est plein : l'adresse du dictionnaire ne change jamais, toutes
//! ses copies voient ses changements, comme dans l'interpréteur.
//!
//! Le bloc des entrées contient, à la suite :
//!
//! - les entrées, dans l'ordre où leurs clés ont été ajoutées (celui du
//!   parcours et de l'affichage) : `{empreinte, clé, valeur}`, 8 octets
//!   chacun. La clé est l'adresse d'un texte, la valeur un mot (comme
//!   l'élément d'une liste) ; le dictionnaire possède une référence sur
//!   l'un et, s'il est compté, sur l'autre. Une clé nulle : une entrée
//!   retirée, dont la place n'est pas reprise (la clé remise va donc à la
//!   fin, comme dans l'interpréteur) ;
//! - la table de hachage, de S cases de 4 octets (S est une puissance de
//!   deux) : 0 (libre), ou le numéro d'une entrée, à partir de 1. Une clé
//!   est cherchée depuis la case `empreinte mod S`, de case en case
//!   jusqu'à une case libre. Le bloc a S/2 - 1 entrées, employées ou
//!   retirées : plus de la moitié des cases sont toujours libres.
//!
//! Quand les entrées sont toutes employées, les vivantes sont déplacées,
//! dans l'ordre, dans un bloc neuf qui en contient au moins le double : il
//! grandit, ou se tasse si beaucoup de clés ont été retirées.
//!
//! # Empreinte
//!
//! 64 bits calculés sur la longueur et les octets de la clé, 8 par 8. Elle
//! est toujours la même d'une exécution à l'autre : un programme sans
//! runtime ne lit rien de l'extérieur, personne ne peut lui donner des clés
//! choisies pour se heurter. Deux clés de même empreinte sont de toute
//! façon distinguées par leurs octets ; le mode instrumenté `Collisions`
//! donne la même à toutes, pour le vérifier.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, Signature};
use cranelift_frontend::FunctionBuilder;
use cranelift_module::{FuncId, Linkage, Module};
use std::collections::{BTreeMap, BTreeSet};

use super::listes::{self, arg, egalite, poser as ecrire_octets, pour, Copie, Listes};
use super::textes::{self, Instrumentation, Textes};
use super::{Generateur, Ligne, Outils, Soutiens};
use crate::MEM;
use fari_ir as fir;

/// Champs d'un dictionnaire : nombre de clés, nombre d'entrées employées
/// (retirées comprises), S - 1 (0 sans entrées), bloc des entrées, adresse
/// de la table.
pub(crate) const LONGUEUR: i32 = 16;
const EMPLOYEES: i32 = 24;
const MASQUE: i32 = 32;
const ENTREES: i32 = 40;
const TABLE: i32 = 48;
/// Leur taille.
const CHAMPS: i64 = 40;
/// Champs d'une entrée, et sa taille.
const EMPREINTE: i32 = 0;
const CLE: i32 = 8;
pub(crate) const VALEUR: i32 = 16;
const TAILLE_ENTREE: i64 = 24;
/// Première entrée dans son bloc.
const DONNEES: i64 = 16;
/// Nombre d'entrées demandées le plus grand : les cases de la table ont
/// 32 bits. Au-delà, la mémoire est réputée épuisée.
const ENTREES_MAX: i64 = (1 << 31) - 1;
/// Multiplicateur de l'empreinte (2⁶⁴ / φ, impair).
const MULTIPLICATEUR: i64 = 0x9E37_79B9_7F4A_7C15_u64 as i64;

/// Espèce d'un dictionnaire selon ses valeurs : ce qu'il faut relâcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Espece {
    /// Entiers, réels, booléens : rien.
    Nombres,
    Textes,
    Listes(listes::Espece),
}

impl Espece {
    /// Espèce d'un dictionnaire aux valeurs de type `e`.
    pub(crate) fn de(e: fir::Element) -> Espece {
        match e {
            fir::Element::Entier | fir::Element::Reel | fir::Element::Bool => Espece::Nombres,
            fir::Element::Texte => Espece::Textes,
            fir::Element::Liste(l) => Espece::Listes(listes::Espece::de(l.element())),
        }
    }

    /// Nom d'une fonction de soutien pour cette espèce.
    fn nom(self, base: &str) -> String {
        match self {
            Espece::Nombres => base.to_string(),
            Espece::Textes => format!("{base}_textes"),
            Espece::Listes(e) => e.nom(&format!("{base}_listes")),
        }
    }

    /// Les valeurs sont des références comptées.
    fn comptes(self) -> bool {
        self != Espece::Nombres
    }

    /// Relâche une valeur, s'il le faut.
    fn relacher(self, t: &Textes) -> Option<FuncId> {
        match self {
            Espece::Nombres => None,
            Espece::Textes => Some(t.relacher),
            Espece::Listes(e) => Some(t.listes.as_ref().expect("listes déclarées").relacher[&e]),
        }
    }
}

/// Comparaison des valeurs de deux dictionnaires : leur profondeur (0 :
/// pas des listes) et leur mode (voir [`listes::comparaison`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Comparaison {
    profondeur: u8,
    mode: i64,
}

impl Comparaison {
    /// Celle de valeurs de types `a` et `b`, comme `Value::egal`.
    pub(crate) fn de(a: fir::Element, b: fir::Element) -> Comparaison {
        match (a, b) {
            (fir::Element::Liste(x), fir::Element::Liste(y)) => {
                let (profondeur, mode) = listes::comparaison(x.element(), y.element());
                Comparaison { profondeur, mode }
            }
            _ => Comparaison { profondeur: 0, mode: listes::mode_egalite(a.type_(), b.type_()).unwrap_or(egalite::JAMAIS) },
        }
    }

    fn nom(self) -> String {
        let mode = ["entiers", "reels", "entier_reel", "reel_entier", "textes", "jamais"][self.mode as usize];
        match self.profondeur {
            0 => format!("fari_dicts_egaux_{mode}"),
            1 => format!("fari_dicts_egaux_listes_{mode}"),
            p => format!("fari_dicts_egaux_listes_{mode}_p{p}"),
        }
    }
}

/// Fonctions de soutien des dictionnaires dont le programme a besoin.
#[derive(Clone, Default)]
pub(super) struct Besoins {
    /// Espèces des dictionnaires du programme.
    especes: BTreeSet<Espece>,
    /// Lecture, `in`, `obtenir`, `retirer`.
    chercher: bool,
    /// Écriture d'une clé, par espèce.
    poser: BTreeSet<Espece>,
    retirer: bool,
    vider: BTreeSet<Espece>,
    copier: bool,
    /// Copies profondes de dictionnaires de listes ; les autres se copient
    /// avec `copier`.
    copie_profonde: BTreeSet<listes::Espece>,
    mettre_a_jour: BTreeSet<Espece>,
    egaux: BTreeSet<Comparaison>,
    /// Codes des types des valeurs (voir [`code`]).
    en_texte: BTreeSet<u16>,
    /// `clefs()` ou `valeurs()`.
    colonne: bool,
}

/// Code du type des valeurs d'un dictionnaire : 1 à 4 pour un entier, un
/// réel, un booléen ou un texte ; pour une liste, 4 de plus que son code.
pub(crate) fn code(e: fir::Element) -> u16 {
    match e {
        fir::Element::Liste(l) => u16::from(l.code()) + 4,
        _ => listes::rang(e) as u16 + 1,
    }
}

/// Le programme a-t-il des dictionnaires ? Ce dont ils ont besoin.
pub(super) fn besoins(m: &fir::Module) -> Option<Besoins> {
    use fir::Instr as I;
    let mut r = Besoins::default();
    for t in m.globales.iter().chain(m.fonctions.iter().flat_map(|f| f.locaux.iter())) {
        if let fir::Type::Dict(e) = t {
            r.especes.insert(Espece::de(*e));
        }
    }
    if r.especes.is_empty() {
        return None;
    }
    let valeurs = |f: &fir::Fonction, l: fir::Local| match f.type_de(l) {
        fir::Type::Dict(e) => e,
        autre => unreachable!("dictionnaire vérifié, {autre:?} trouvé"),
    };
    for f in &m.fonctions {
        for i in f.blocs.iter().flat_map(|b| &b.instrs) {
            match i {
                I::DictNeuf { dst, paires } if !paires.is_empty() => {
                    r.poser.insert(Espece::de(valeurs(f, *dst)));
                }
                I::PoserDict { dict, .. } => {
                    r.poser.insert(Espece::de(valeurs(f, *dict)));
                }
                I::LireDict { .. } | I::ContientDict { .. } | I::ObtenirDict { .. } => r.chercher = true,
                I::RetirerDict { .. } => {
                    r.chercher = true;
                    r.retirer = true;
                }
                I::ViderDict { dict } => {
                    r.vider.insert(Espece::de(valeurs(f, *dict)));
                }
                I::CopierDict { .. } => r.copier = true,
                I::CopieProfondeDict { dict, .. } => {
                    r.copier = true;
                    if let Espece::Listes(e) = Espece::de(valeurs(f, *dict)) {
                        r.copie_profonde.insert(e);
                    }
                }
                I::MettreAJourDict { dict, .. } => {
                    let e = Espece::de(valeurs(f, *dict));
                    r.poser.insert(e);
                    r.mettre_a_jour.insert(e);
                }
                I::DictsEgaux { a, b, .. } => {
                    r.egaux.insert(Comparaison::de(valeurs(f, *a), valeurs(f, *b)));
                }
                I::DictEnTexte { dict, .. } => {
                    r.en_texte.insert(code(valeurs(f, *dict)));
                }
                I::ClesDict { .. } | I::ValeursDict { .. } => r.colonne = true,
                _ => {}
            }
        }
    }
    Some(r)
}

/// Le programme écrit-il un dictionnaire de réels (ou de listes de réels) ?
pub(super) fn ecrit_des_reels(m: &fir::Module) -> bool {
    m.fonctions.iter().any(|f| {
        f.blocs.iter().flat_map(|b| &b.instrs).any(|i| {
            matches!(i, fir::Instr::DictEnTexte { dict, .. }
                if matches!(f.type_de(*dict), fir::Type::Dict(e) if e.base() == fir::Element::Reel))
        })
    })
}

/// Recherche et ajout d'une clé.
#[derive(Clone, Copy)]
struct Acces {
    /// `fari_empreinte(t) -> empreinte`.
    empreinte: FuncId,
    /// `fari_textes_egaux(a, b) -> 0 ou 1` (même empreinte, donc
    /// probablement égaux).
    egaux: FuncId,
    /// `fari_dict_trouver(d, clé, empreinte) -> entrée`, 0 si la clé est
    /// absente ; le dictionnaire a des entrées.
    trouver: FuncId,
}

/// Fonctions de soutien des dictionnaires.
#[derive(Clone)]
pub(crate) struct Dicts {
    /// `fari_dict_neuf(ctx, n) -> d` : vide, avec la place d'au moins `n`
    /// clés.
    pub neuf: FuncId,
    /// `fari_dict_entrees(ctx, d, n)` : un bloc neuf d'au moins `n`
    /// entrées (`n` > 0), toutes libres ; l'ancien n'est pas touché.
    entrees: FuncId,
    acces: Option<Acces>,
    /// `fari_dict_chercher(d, clé) -> entrée`, 0 si la clé est absente.
    pub chercher: Option<FuncId>,
    /// `fari_dict_place(ctx, d, clé) -> entrée` : celle de la clé, ajoutée
    /// à la fin s'il le faut (sa clé retenue, sa valeur 0).
    place: Option<FuncId>,
    /// `fari_dict_refaire(ctx, d)` : ses entrées vivantes dans un bloc neuf,
    /// avec la place d'en ajouter.
    refaire: Option<FuncId>,
    /// `fari_dict_poser(ctx, d, clé, mot)`, puis `…_textes`, `…_listes`… :
    /// par espèce. La référence de `mot` passe au dictionnaire ; l'ancienne
    /// valeur est relâchée.
    pub poser: BTreeMap<Espece, FuncId>,
    /// `fari_dict_retirer(ctx, d, clé) -> mot` : la valeur (sa référence
    /// passe à l'appelant), 0 si la clé est absente.
    pub retirer: Option<FuncId>,
    /// `fari_relacher_dict(ctx, d)`… : par espèce, une référence de moins ;
    /// à zéro, le dictionnaire est libéré.
    pub relacher: BTreeMap<Espece, FuncId>,
    liberer: BTreeMap<Espece, FuncId>,
    /// `fari_dict_lacher(ctx, entrées, n)`… : relâche les clés et les
    /// valeurs d'un bloc de `n` entrées employées, et le libère.
    lacher: BTreeMap<Espece, FuncId>,
    /// `fari_dict_vider(ctx, d)`…, par espèce.
    pub vider: BTreeMap<Espece, FuncId>,
    /// `fari_dict_copier(ctx, d, comptes) -> d` (`comptes` : les valeurs
    /// sont des références, retenues par la copie).
    pub copier: Option<FuncId>,
    /// `fari_dict_copie_profonde_listes(ctx, d) -> d`…, par espèce de
    /// listes.
    pub copie_profonde: BTreeMap<listes::Espece, FuncId>,
    /// `fari_dict_mettre_a_jour(ctx, d, autre)`…, par espèce.
    pub mettre_a_jour: BTreeMap<Espece, FuncId>,
    /// `fari_dicts_egaux_<mode>(ctx, a, b) -> 0 ou 1`.
    pub egaux: BTreeMap<Comparaison, FuncId>,
    /// `fari_dict_texte_<type>(ctx, d) -> t`, par code du type des valeurs.
    pub en_texte: BTreeMap<u16, FuncId>,
    /// `fari_dict_colonne(ctx, d, décalage, comptes) -> l` : la liste des
    /// clés (`décalage` : [`COLONNE_CLES`]) ou des valeurs
    /// ([`COLONNE_VALEURS`]), dans l'ordre, retenues si `comptes`.
    pub colonne: Option<FuncId>,
}

pub(crate) const COLONNE_CLES: i64 = CLE as i64;
pub(crate) const COLONNE_VALEURS: i64 = VALEUR as i64;

/// Nom de la mise en texte d'un dictionnaire, selon le code de ses valeurs.
fn nom_en_texte(c: u16) -> String {
    let base = ["entiers", "reels", "booleens", "textes"][usize::from((c - 1) % 4)];
    match (c - 1) / 4 {
        0 => format!("fari_dict_texte_{base}"),
        1 => format!("fari_dict_texte_listes_{base}"),
        p => format!("fari_dict_texte_listes_{base}_p{p}"),
    }
}

pub(super) fn declarer(g: &mut Generateur, r: Besoins) -> Result<Dicts, String> {
    let mut declarer = |nom: &str, n: usize, rend: bool| -> Result<FuncId, String> {
        let mut s: Signature = g.module.make_signature();
        s.params.extend((0..n).map(|_| AbiParam::new(types::I64)));
        if rend {
            s.returns.push(AbiParam::new(types::I64));
        }
        g.module.declare_function(nom, Linkage::Local, &s).map_err(|e| format!("{nom} : {e}"))
    };
    let mut par_espece = |especes: &BTreeSet<Espece>, base: &str, n: usize| -> Result<BTreeMap<Espece, FuncId>, String> {
        especes.iter().map(|e| Ok((*e, declarer(&e.nom(base), n, false)?))).collect()
    };
    let relacher = par_espece(&r.especes, "fari_relacher_dict", 2)?;
    let liberer = par_espece(&r.especes, "fari_liberer_dict", 2)?;
    let lacher = par_espece(&r.especes, "fari_dict_lacher", 3)?;
    let poser = par_espece(&r.poser, "fari_dict_poser", 4)?;
    let vider = par_espece(&r.vider, "fari_dict_vider", 2)?;
    let mettre_a_jour = par_espece(&r.mettre_a_jour, "fari_dict_mettre_a_jour", 3)?;
    let mut copie_profonde = BTreeMap::new();
    for e in &r.copie_profonde {
        copie_profonde.insert(*e, declarer(&e.nom("fari_dict_copie_profonde_listes"), 2, true)?);
    }
    let mut egaux = BTreeMap::new();
    for c in &r.egaux {
        egaux.insert(*c, declarer(&c.nom(), 3, true)?);
    }
    let mut en_texte = BTreeMap::new();
    for c in &r.en_texte {
        en_texte.insert(*c, declarer(&nom_en_texte(*c), 2, true)?);
    }
    let mut si = |oui: bool, nom: &str, n: usize, rend: bool| -> Result<Option<FuncId>, String> {
        if oui { declarer(nom, n, rend).map(Some) } else { Ok(None) }
    };
    let ajoute = !r.poser.is_empty();
    let acces = if r.chercher || ajoute || !r.egaux.is_empty() {
        Some(Acces {
            empreinte: si(true, "fari_empreinte", 1, true)?.expect("demandée"),
            egaux: si(true, "fari_textes_egaux", 2, true)?.expect("demandée"),
            trouver: si(true, "fari_dict_trouver", 3, true)?.expect("demandée"),
        })
    } else {
        None
    };
    Ok(Dicts {
        neuf: si(true, "fari_dict_neuf", 2, true)?.expect("toujours"),
        entrees: si(true, "fari_dict_entrees", 3, false)?.expect("toujours"),
        acces,
        chercher: si(r.chercher, "fari_dict_chercher", 2, true)?,
        place: si(ajoute, "fari_dict_place", 3, true)?,
        refaire: si(ajoute, "fari_dict_refaire", 2, false)?,
        poser,
        retirer: si(r.retirer, "fari_dict_retirer", 3, true)?,
        relacher,
        liberer,
        lacher,
        vider,
        copier: si(r.copier, "fari_dict_copier", 3, true)?,
        copie_profonde,
        mettre_a_jour,
        egaux,
        en_texte,
        colonne: si(r.colonne, "fari_dict_colonne", 4, true)?,
    })
}

pub(super) fn definir(s: &mut Soutiens, t: &Textes, d: &Dicts) -> Result<(), String> {
    s.fonction(d.neuf, |b, p, o| neuf(b, p, o, t, d))?;
    s.fonction(d.entrees, |b, p, o| entrees(b, p, o, t))?;
    if let Some(a) = d.acces {
        s.fonction(a.empreinte, |b, p, _| empreinte(b, p, t))?;
        s.fonction(a.egaux, |b, p, _| textes_egaux(b, p))?;
        s.fonction(a.trouver, |b, p, o| trouver(b, p, o, a))?;
        if let Some(f) = d.chercher {
            s.fonction(f, |b, p, o| chercher(b, p, o, a))?;
        }
        if let (Some(f), Some(refaire)) = (d.place, d.refaire) {
            s.fonction(f, |b, p, o| place(b, p, o, t, a, refaire))?;
        }
    }
    if let Some(f) = d.refaire {
        s.fonction(f, |b, p, o| refaire(b, p, o, t, d))?;
    }
    for (e, f) in &d.poser {
        let place = d.place.expect("place déclarée");
        let relacher = e.relacher(t);
        s.fonction(*f, |b, p, o| poser(b, p, o, place, relacher))?;
    }
    if let (Some(f), Some(chercher)) = (d.retirer, d.chercher) {
        s.fonction(f, |b, p, o| retirer(b, p, o, t, chercher))?;
    }
    for (e, f) in &d.relacher {
        let (liberer, lacher) = (d.liberer[e], d.lacher[e]);
        let relacher = e.relacher(t);
        s.fonction(lacher, |b, p, o| lacher_entrees(b, p, o, t, relacher))?;
        s.fonction(liberer, |b, p, o| liberer_dict(b, p, o, t, lacher))?;
        s.fonction(*f, |b, p, o| textes::retenir(b, p, o, t, true, liberer))?;
    }
    for (e, f) in &d.vider {
        let lacher = d.lacher[e];
        s.fonction(*f, |b, p, o| vider(b, p, o, lacher))?;
    }
    if let Some(f) = d.copier {
        s.fonction(f, |b, p, o| copier(b, p, o, t, d))?;
    }
    for (e, f) in &d.copie_profonde {
        let copier = d.copier.expect("copier déclarée");
        let copie = t.listes.as_ref().expect("listes déclarées").copie(*e);
        s.fonction(*f, |b, p, o| copie_profonde(b, p, o, copier, copie))?;
    }
    for (e, f) in &d.mettre_a_jour {
        let poser = d.poser[e];
        let retenir = e.comptes().then_some(t.retenir);
        s.fonction(*f, |b, p, o| mettre_a_jour(b, p, o, poser, retenir))?;
    }
    for (c, f) in &d.egaux {
        let a = d.acces.expect("recherche déclarée");
        let listes = (c.profondeur > 0).then(|| t.listes.as_ref().expect("listes déclarées").egales[&c.profondeur]);
        s.fonction(*f, |b, p, o| egaux(b, p, o, t, a, c.mode, listes))?;
    }
    for (c, f) in &d.en_texte {
        // Les listes : leur propre mise en texte.
        let valeurs = match *c {
            1..=4 => Ecriture::Simple(usize::from(c - 1)),
            _ => Ecriture::Liste(t.listes.as_ref().expect("listes déclarées").en_texte[&((c - 4) as u8)]),
        };
        s.fonction(*f, |b, p, o| en_texte(b, p, o, t, valeurs))?;
    }
    if let Some(f) = d.colonne {
        let l = t.listes.as_ref().expect("listes déclarées");
        s.fonction(f, |b, p, o| colonne(b, p, o, t, l))?;
    }
    Ok(())
}

/// Pour chacune des `n` entrées employées du bloc `e` (0 : aucune) qui
/// n'est pas retirée, dans l'ordre : `corps(b, o, entrée, clé)`.
fn vivantes(
    b: &mut FunctionBuilder,
    o: &mut Outils,
    e: ir::Value,
    n: ir::Value,
    mut corps: impl FnMut(&mut FunctionBuilder, &mut Outils, ir::Value, ir::Value),
) {
    let i64_ = types::I64;
    let debut = b.ins().iadd_imm_s(e, DONNEES);
    let taille = b.ins().imul_imm_s(n, TAILLE_ENTREE);
    let fin = b.ins().iadd(debut, taille);
    let (tete, lire, vivante, suivante, apres) = (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    b.ins().jump(tete, &[arg(debut)]);
    b.switch_to_block(tete);
    let x = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, x, fin);
    b.ins().brif(reste, lire, &[], apres, &[]);
    b.switch_to_block(lire);
    let cle = b.ins().load(i64_, MEM, x, CLE);
    b.ins().brif(cle, vivante, &[], suivante, &[]);
    b.switch_to_block(vivante);
    corps(b, o, x, cle);
    b.ins().jump(suivante, &[]);
    b.switch_to_block(suivante);
    let y = b.ins().iadd_imm_s(x, TAILLE_ENTREE);
    b.ins().jump(tete, &[arg(y)]);
    b.switch_to_block(apres);
}

/// `fari_dict_neuf(ctx, n) -> d`.
fn neuf(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, d: &Dicts) {
    let (ctx, n) = (p[0], p[1]);
    let taille = b.ins().iconst(types::I64, CHAMPS);
    let q = o.appeler(b, t.allouer, &[ctx, taille])[0];
    sans_entrees(b, q);
    let (avec, fin) = (b.create_block(), b.create_block());
    b.ins().brif(n, avec, &[], fin, &[]);
    b.switch_to_block(avec);
    o.appeler(b, d.entrees, &[ctx, q, n]);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[q]);
}

/// Le dictionnaire `q` devient vide et sans entrées (les siennes ne sont
/// pas touchées).
fn sans_entrees(b: &mut FunctionBuilder, q: ir::Value) {
    let zero = b.ins().iconst(types::I64, 0);
    for champ in [LONGUEUR, EMPLOYEES, MASQUE, ENTREES, TABLE] {
        b.ins().store(MEM, zero, q, champ);
    }
}

/// `fari_dict_entrees(ctx, d, n)` : S/2 = la puissance de deux qui dépasse
/// `n`, au moins 4 ; S/2 - 1 entrées et S cases tiennent dans 16 S - 24
/// octets, soit, avec l'en-tête, presque tout un bloc de 16 S octets.
fn entrees(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes) {
    let (ctx, q, n) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let (possible, impossible) = (b.create_block(), b.create_block());
    let trop = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, n, ENTREES_MAX);
    b.ins().brif(trop, impossible, &[], possible, &[]);
    b.switch_to_block(impossible);
    listes::trop_grande(b, o, t);
    b.switch_to_block(possible);
    // Puissance de deux ≥ n + 1 : 2 ^ (64 - clz(n)), n ≥ 3.
    let trois = b.ins().iconst(i64_, 3);
    let m = b.ins().umax(n, trois);
    let zeros = b.ins().clz(m);
    let soixante_quatre = b.ins().iconst(i64_, 64);
    let rang = b.ins().isub(soixante_quatre, zeros);
    let un = b.ins().iconst(i64_, 1);
    let moitie = b.ins().ishl(un, rang);
    let octets = b.ins().ishl_imm_u(moitie, 5);
    let octets = b.ins().iadd_imm_s(octets, -24);
    let e = o.appeler(b, t.allouer, &[ctx, octets])[0];
    let capacite = b.ins().iadd_imm_s(moitie, -1);
    let taille = b.ins().imul_imm_s(capacite, TAILLE_ENTREE);
    let table = b.ins().iadd(e, taille);
    let table = b.ins().iadd_imm_s(table, DONNEES);
    // Les cases à zéro, deux par deux (S/2 mots).
    let zero = b.ins().iconst(i64_, 0);
    pour(b, o, zero, moitie, |b, _, k| {
        let decalage = b.ins().ishl_imm_u(k, 3);
        let a = b.ins().iadd(table, decalage);
        b.ins().store(MEM, zero, a, 0);
    });
    let s = b.ins().ishl_imm_u(moitie, 1);
    let masque = b.ins().iadd_imm_s(s, -1);
    b.ins().store(MEM, zero, q, EMPLOYEES);
    b.ins().store(MEM, masque, q, MASQUE);
    b.ins().store(MEM, e, q, ENTREES);
    b.ins().store(MEM, table, q, TABLE);
    b.ins().return_(&[]);
}

/// `fari_empreinte(t) -> empreinte` : h = n × K, puis pour chaque mot de
/// 8 octets (le dernier complété par des zéros) h = (h ⊕ mot) × K et
/// h ⊕= h >> 32.
fn empreinte(b: &mut FunctionBuilder, p: &[ir::Value], t: &Textes) {
    let i64_ = types::I64;
    if t.mode == Instrumentation::Collisions {
        let meme = b.ins().iconst(i64_, 5);
        b.ins().return_(&[meme]);
        return;
    }
    let x = p[0];
    let k = b.ins().iconst(i64_, MULTIPLICATEUR);
    let n = b.ins().load(i64_, MEM, x, 8);
    let h = b.ins().imul(n, k);
    let meler = |b: &mut FunctionBuilder, h: ir::Value, mot: ir::Value| {
        let h = b.ins().bxor(h, mot);
        let h = b.ins().imul(h, k);
        let haut = b.ins().ushr_imm_u(h, 32);
        b.ins().bxor(h, haut)
    };
    let (tete, corps, dernier, reste_b, fin) = (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    for _ in 0..3 {
        b.append_block_param(tete, i64_);
    }
    b.append_block_param(fin, i64_);
    let depart = b.ins().iadd_imm_s(x, 16);
    b.ins().jump(tete, &[arg(depart), arg(n), arg(h)]);
    b.switch_to_block(tete);
    let (a, reste, h) = (b.block_params(tete)[0], b.block_params(tete)[1], b.block_params(tete)[2]);
    let entier = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThanOrEqual, reste, 8);
    b.ins().brif(entier, corps, &[], dernier, &[]);
    b.switch_to_block(corps);
    let mot = b.ins().load(i64_, MEM, a, 0);
    let h1 = meler(b, h, mot);
    let a1 = b.ins().iadd_imm_s(a, 8);
    let reste1 = b.ins().iadd_imm_s(reste, -8);
    b.ins().jump(tete, &[arg(a1), arg(reste1), arg(h1)]);
    b.switch_to_block(dernier);
    b.ins().brif(reste, reste_b, &[], fin, &[arg(h)]);
    b.switch_to_block(reste_b);
    let mot = b.ins().load(i64_, MEM, a, 0);
    let masque = masque_octets(b, reste);
    let mot = b.ins().band(mot, masque);
    let h1 = meler(b, h, mot);
    b.ins().jump(fin, &[arg(h1)]);
    b.switch_to_block(fin);
    let h = b.block_params(fin)[0];
    b.ins().return_(&[h]);
}

/// Les `reste` (1 à 7) premiers octets d'un mot. Le mot entier peut être
/// lu : un bloc est aligné sur 8 octets, et ce mot est dans la même page.
fn masque_octets(b: &mut FunctionBuilder, reste: ir::Value) -> ir::Value {
    let bits = b.ins().ishl_imm_u(reste, 3);
    let un = b.ins().iconst(types::I64, 1);
    let m = b.ins().ishl(un, bits);
    b.ins().iadd_imm_s(m, -1)
}

/// `fari_textes_egaux(a, b) -> 0 ou 1`, 8 octets à la fois.
fn textes_egaux(b: &mut FunctionBuilder, p: &[ir::Value]) {
    let (x, y) = (p[0], p[1]);
    let i64_ = types::I64;
    let (oui, non, tete, corps, dernier, reste_b) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let n = b.ins().load(i64_, MEM, x, 8);
    let m = b.ins().load(i64_, MEM, y, 8);
    for _ in 0..3 {
        b.append_block_param(tete, i64_);
    }
    let (a, c) = (b.ins().iadd_imm_s(x, 16), b.ins().iadd_imm_s(y, 16));
    let memes = b.ins().icmp(IntCC::Equal, n, m);
    b.ins().brif(memes, tete, &[arg(a), arg(c), arg(n)], non, &[]);
    b.switch_to_block(tete);
    let (a, c, reste) = (b.block_params(tete)[0], b.block_params(tete)[1], b.block_params(tete)[2]);
    let entier = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThanOrEqual, reste, 8);
    b.ins().brif(entier, corps, &[], dernier, &[]);
    b.switch_to_block(corps);
    let (u, v) = (b.ins().load(i64_, MEM, a, 0), b.ins().load(i64_, MEM, c, 0));
    let egaux = b.ins().icmp(IntCC::Equal, u, v);
    let (a1, c1) = (b.ins().iadd_imm_s(a, 8), b.ins().iadd_imm_s(c, 8));
    let reste1 = b.ins().iadd_imm_s(reste, -8);
    b.ins().brif(egaux, tete, &[arg(a1), arg(c1), arg(reste1)], non, &[]);
    b.switch_to_block(dernier);
    b.ins().brif(reste, reste_b, &[], oui, &[]);
    b.switch_to_block(reste_b);
    let (u, v) = (b.ins().load(i64_, MEM, a, 0), b.ins().load(i64_, MEM, c, 0));
    let ecart = b.ins().bxor(u, v);
    let masque = masque_octets(b, reste);
    let ecart = b.ins().band(ecart, masque);
    b.ins().brif(ecart, non, &[], oui, &[]);
    b.switch_to_block(oui);
    let un = b.ins().iconst(i64_, 1);
    b.ins().return_(&[un]);
    b.switch_to_block(non);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// Parcourt les cases de la table `table` (S = `masque` + 1) depuis celle
/// de l'empreinte `h`, jusqu'à une case libre : `corps(b, o, contenu,
/// suivante)` pour chaque case prise, qui saute à `suivante` pour continuer.
/// Rend l'adresse de la case libre.
fn sonder(
    b: &mut FunctionBuilder,
    o: &mut Outils,
    table: ir::Value,
    masque: ir::Value,
    h: ir::Value,
    corps: impl FnOnce(&mut FunctionBuilder, &mut Outils, ir::Value, ir::Block),
) -> ir::Value {
    let (tete, prise, suivante, libre) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, types::I64);
    let i0 = b.ins().band(h, masque);
    b.ins().jump(tete, &[arg(i0)]);
    b.switch_to_block(tete);
    let i = b.block_params(tete)[0];
    let decalage = b.ins().ishl_imm_u(i, 2);
    let case = b.ins().iadd(table, decalage);
    let contenu = b.ins().uload32(MEM, case, 0);
    b.ins().brif(contenu, prise, &[], libre, &[]);
    b.switch_to_block(prise);
    corps(b, o, contenu, suivante);
    b.switch_to_block(suivante);
    let i1 = b.ins().iadd_imm_s(i, 1);
    let i1 = b.ins().band(i1, masque);
    b.ins().jump(tete, &[arg(i1)]);
    b.switch_to_block(libre);
    case
}

/// Range l'entrée numéro `numero` (à partir de 0) d'empreinte `h` dans la
/// première case libre.
fn ranger(b: &mut FunctionBuilder, o: &mut Outils, table: ir::Value, masque: ir::Value, h: ir::Value, numero: ir::Value) {
    let case = sonder(b, o, table, masque, h, |b, _, _, suivante| {
        b.ins().jump(suivante, &[]);
    });
    let contenu = b.ins().iadd_imm_s(numero, 1);
    b.ins().istore32(MEM, contenu, case, 0);
}

/// `fari_dict_trouver(d, clé, empreinte) -> entrée`, 0 si la clé est
/// absente.
fn trouver(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, a: Acces) {
    let (q, cle, h) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let table = b.ins().load(i64_, MEM, q, TABLE);
    let masque = b.ins().load(i64_, MEM, q, MASQUE);
    let e = b.ins().load(i64_, MEM, q, ENTREES);
    sonder(b, o, table, masque, h, |b, o, contenu, suivante| {
        let (candidate, autre, comparer, trouvee) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
        // Entrée numéro `contenu - 1`.
        let decalage = b.ins().imul_imm_s(contenu, TAILLE_ENTREE);
        let x = b.ins().iadd(e, decalage);
        let x = b.ins().iadd_imm_s(x, DONNEES - TAILLE_ENTREE);
        let hx = b.ins().load(i64_, MEM, x, EMPREINTE);
        let meme = b.ins().icmp(IntCC::Equal, hx, h);
        b.ins().brif(meme, candidate, &[], suivante, &[]);
        b.switch_to_block(candidate);
        let c = b.ins().load(i64_, MEM, x, CLE);
        let identique = b.ins().icmp(IntCC::Equal, c, cle);
        b.ins().brif(identique, trouvee, &[], autre, &[]);
        b.switch_to_block(autre);
        // Une entrée retirée n'a plus de clé.
        b.ins().brif(c, comparer, &[], suivante, &[]);
        b.switch_to_block(comparer);
        let egaux = o.appeler(b, a.egaux, &[c, cle])[0];
        b.ins().brif(egaux, trouvee, &[], suivante, &[]);
        b.switch_to_block(trouvee);
        b.ins().return_(&[x]);
    });
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_dict_chercher(d, clé) -> entrée`, 0 si la clé est absente.
fn chercher(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, a: Acces) {
    let (q, cle) = (p[0], p[1]);
    let n = b.ins().load(types::I64, MEM, q, LONGUEUR);
    let (plein, vide) = (b.create_block(), b.create_block());
    b.ins().brif(n, plein, &[], vide, &[]);
    b.switch_to_block(vide);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().return_(&[zero]);
    b.switch_to_block(plein);
    let h = o.appeler(b, a.empreinte, &[cle])[0];
    let x = o.appeler(b, a.trouver, &[q, cle, h])[0];
    b.ins().return_(&[x]);
}

/// `fari_dict_place(ctx, d, clé) -> entrée`.
fn place(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, a: Acces, refaire: FuncId) {
    let (ctx, q, cle) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let h = o.appeler(b, a.empreinte, &[cle])[0];
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let (chercher, trouvee, ajouter, agrandir, ecrire) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(n, chercher, &[], ajouter, &[]);
    b.switch_to_block(chercher);
    let x = o.appeler(b, a.trouver, &[q, cle, h])[0];
    b.ins().brif(x, trouvee, &[], ajouter, &[]);
    b.switch_to_block(trouvee);
    b.ins().return_(&[x]);
    b.switch_to_block(ajouter);
    // Capacité : S/2 - 1 (0 sans entrées, où le masque est 0).
    let masque = b.ins().load(i64_, MEM, q, MASQUE);
    let capacite = b.ins().ushr_imm_u(masque, 1);
    let employees = b.ins().load(i64_, MEM, q, EMPLOYEES);
    let plein = b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, employees, capacite);
    b.ins().brif(plein, agrandir, &[], ecrire, &[]);
    b.switch_to_block(agrandir);
    o.appeler(b, refaire, &[ctx, q]);
    b.ins().jump(ecrire, &[]);
    b.switch_to_block(ecrire);
    let table = b.ins().load(i64_, MEM, q, TABLE);
    let masque = b.ins().load(i64_, MEM, q, MASQUE);
    let employees = b.ins().load(i64_, MEM, q, EMPLOYEES);
    ranger(b, o, table, masque, h, employees);
    let e = b.ins().load(i64_, MEM, q, ENTREES);
    let decalage = b.ins().imul_imm_s(employees, TAILLE_ENTREE);
    let x = b.ins().iadd(e, decalage);
    let x = b.ins().iadd_imm_s(x, DONNEES);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().store(MEM, h, x, EMPREINTE);
    b.ins().store(MEM, cle, x, CLE);
    b.ins().store(MEM, zero, x, VALEUR);
    let employees = b.ins().iadd_imm_s(employees, 1);
    b.ins().store(MEM, employees, q, EMPLOYEES);
    let n = b.ins().iadd_imm_s(n, 1);
    b.ins().store(MEM, n, q, LONGUEUR);
    o.appeler(b, t.retenir, &[ctx, cle]);
    b.ins().return_(&[x]);
}

/// `fari_dict_refaire(ctx, d)` : ses entrées vivantes déplacées, dans
/// l'ordre, dans un bloc neuf où elles tiennent au moins deux fois.
fn refaire(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, d: &Dicts) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let e = b.ins().load(i64_, MEM, q, ENTREES);
    let employees = b.ins().load(i64_, MEM, q, EMPLOYEES);
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let double = b.ins().ishl_imm_u(n, 1);
    let plus = b.ins().iadd_imm_s(n, 1);
    let besoin = b.ins().umax(double, plus);
    o.appeler(b, d.entrees, &[ctx, q, besoin]);
    recopier(b, o, q, e, employees, |_, _, _, _| {});
    b.ins().store(MEM, n, q, EMPLOYEES);
    let (avec, fin) = (b.create_block(), b.create_block());
    b.ins().brif(e, avec, &[], fin, &[]);
    b.switch_to_block(avec);
    o.appeler(b, t.liberer, &[ctx, e]);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// Écrit dans `q` (des entrées libres en nombre suffisant) les entrées
/// vivantes parmi les `n` employées du bloc `e`, dans l'ordre ; pour
/// chacune, `retenir(b, o, clé, valeur)`.
fn recopier(
    b: &mut FunctionBuilder,
    o: &mut Outils,
    q: ir::Value,
    e: ir::Value,
    n: ir::Value,
    mut retenir: impl FnMut(&mut FunctionBuilder, &mut Outils, ir::Value, ir::Value),
) {
    let i64_ = types::I64;
    let table = b.ins().load(i64_, MEM, q, TABLE);
    let masque = b.ins().load(i64_, MEM, q, MASQUE);
    let neuves = b.ins().load(i64_, MEM, q, ENTREES);
    let numero = b.declare_var(i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.def_var(numero, zero);
    vivantes(b, o, e, n, |b, o, x, cle| {
        let h = b.ins().load(i64_, MEM, x, EMPREINTE);
        let v = b.ins().load(i64_, MEM, x, VALEUR);
        let k = b.use_var(numero);
        ranger(b, o, table, masque, h, k);
        let decalage = b.ins().imul_imm_s(k, TAILLE_ENTREE);
        let y = b.ins().iadd(neuves, decalage);
        let y = b.ins().iadd_imm_s(y, DONNEES);
        b.ins().store(MEM, h, y, EMPREINTE);
        b.ins().store(MEM, cle, y, CLE);
        b.ins().store(MEM, v, y, VALEUR);
        let k = b.ins().iadd_imm_s(k, 1);
        b.def_var(numero, k);
        retenir(b, o, cle, v);
    });
}

/// `fari_dict_poser…(ctx, d, clé, mot)`.
fn poser(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, place: FuncId, relacher: Option<FuncId>) {
    let (ctx, q, cle, mot) = (p[0], p[1], p[2], p[3]);
    let x = o.appeler(b, place, &[ctx, q, cle])[0];
    let ancien = relacher.map(|f| (f, b.ins().load(types::I64, MEM, x, VALEUR)));
    b.ins().store(MEM, mot, x, VALEUR);
    if let Some((f, ancien)) = ancien {
        // Après, pour le cas où c'est la même ; 0 (clé neuve) : rien.
        o.appeler(b, f, &[ctx, ancien]);
    }
    b.ins().return_(&[]);
}

/// `fari_dict_retirer(ctx, d, clé) -> mot`.
fn retirer(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, chercher: FuncId) {
    let (ctx, q, cle) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let x = o.appeler(b, chercher, &[q, cle])[0];
    let (presente, absente) = (b.create_block(), b.create_block());
    let zero = b.ins().iconst(i64_, 0);
    b.ins().brif(x, presente, &[], absente, &[]);
    b.switch_to_block(absente);
    b.ins().return_(&[zero]);
    b.switch_to_block(presente);
    let k = b.ins().load(i64_, MEM, x, CLE);
    let v = b.ins().load(i64_, MEM, x, VALEUR);
    b.ins().store(MEM, zero, x, CLE);
    b.ins().store(MEM, zero, x, VALEUR);
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let n = b.ins().iadd_imm_s(n, -1);
    b.ins().store(MEM, n, q, LONGUEUR);
    o.appeler(b, t.relacher, &[ctx, k]);
    b.ins().return_(&[v]);
}

/// `fari_dict_lacher…(ctx, entrées, n)` : chaque clé relâchée, et chaque
/// valeur par `valeur`, s'il le faut ; puis le bloc libéré.
fn lacher_entrees(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, valeur: Option<FuncId>) {
    let (ctx, e, n) = (p[0], p[1], p[2]);
    let (avec, fin) = (b.create_block(), b.create_block());
    b.ins().brif(e, avec, &[], fin, &[]);
    b.switch_to_block(avec);
    vivantes(b, o, e, n, |b, o, x, cle| {
        o.appeler(b, t.relacher, &[ctx, cle]);
        if let Some(f) = valeur {
            let v = b.ins().load(types::I64, MEM, x, VALEUR);
            o.appeler(b, f, &[ctx, v]);
        }
    });
    o.appeler(b, t.liberer, &[ctx, e]);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// `fari_liberer_dict…(ctx, d)` : son compte est tombé à zéro.
fn liberer_dict(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, lacher: FuncId) {
    let (ctx, q) = (p[0], p[1]);
    let e = b.ins().load(types::I64, MEM, q, ENTREES);
    let n = b.ins().load(types::I64, MEM, q, EMPLOYEES);
    o.appeler(b, lacher, &[ctx, e, n]);
    o.appeler(b, t.liberer, &[ctx, q]);
    b.ins().return_(&[]);
}

/// `fari_dict_vider…(ctx, d)` : vide d'abord, puis ses entrées relâchées.
fn vider(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, lacher: FuncId) {
    let (ctx, q) = (p[0], p[1]);
    let e = b.ins().load(types::I64, MEM, q, ENTREES);
    let n = b.ins().load(types::I64, MEM, q, EMPLOYEES);
    sans_entrees(b, q);
    o.appeler(b, lacher, &[ctx, e, n]);
    b.ins().return_(&[]);
}

/// `fari_dict_copier(ctx, d, comptes) -> d` : un dictionnaire neuf, mêmes
/// clés et mêmes valeurs, dans l'ordre.
fn copier(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, d: &Dicts) {
    let (ctx, q, comptes) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let r = o.appeler(b, d.neuf, &[ctx, n])[0];
    let (remplir, fin) = (b.create_block(), b.create_block());
    b.ins().brif(n, remplir, &[], fin, &[]);
    b.switch_to_block(remplir);
    let e = b.ins().load(i64_, MEM, q, ENTREES);
    let employees = b.ins().load(i64_, MEM, q, EMPLOYEES);
    recopier(b, o, r, e, employees, |b, o, cle, v| {
        o.appeler(b, t.retenir, &[ctx, cle]);
        let (oui, suite) = (b.create_block(), b.create_block());
        b.ins().brif(comptes, oui, &[], suite, &[]);
        b.switch_to_block(oui);
        o.appeler(b, t.retenir, &[ctx, v]);
        b.ins().jump(suite, &[]);
        b.switch_to_block(suite);
    });
    b.ins().store(MEM, n, r, EMPLOYEES);
    b.ins().store(MEM, n, r, LONGUEUR);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[r]);
}

/// `fari_dict_copie_profonde_listes…(ctx, d) -> d` : une copie, puis
/// chaque liste remplacée par sa copie (profonde).
fn copie_profonde(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, copier: FuncId, liste: Copie) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    // Les listes de `d` ne sont pas retenues : leurs places dans la copie
    // sont réécrites aussitôt.
    let zero = b.ins().iconst(i64_, 0);
    let r = o.appeler(b, copier, &[ctx, q, zero])[0];
    let e = b.ins().load(i64_, MEM, r, ENTREES);
    let n = b.ins().load(i64_, MEM, r, EMPLOYEES);
    vivantes(b, o, e, n, |b, o, x, _| {
        let v = b.ins().load(i64_, MEM, x, VALEUR);
        let c = liste.de(b, o, ctx, v);
        b.ins().store(MEM, c, x, VALEUR);
    });
    b.ins().return_(&[r]);
}

/// `fari_dict_mettre_a_jour…(ctx, d, autre)` : chaque clé d'`autre` posée
/// dans `d`, dans l'ordre ; rien si c'est le même.
fn mettre_a_jour(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, poser: FuncId, retenir: Option<FuncId>) {
    let (ctx, q, autre) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let (differents, fin) = (b.create_block(), b.create_block());
    let meme = b.ins().icmp(IntCC::Equal, q, autre);
    b.ins().brif(meme, fin, &[], differents, &[]);
    b.switch_to_block(differents);
    let e = b.ins().load(i64_, MEM, autre, ENTREES);
    let n = b.ins().load(i64_, MEM, autre, EMPLOYEES);
    vivantes(b, o, e, n, |b, o, x, cle| {
        let v = b.ins().load(i64_, MEM, x, VALEUR);
        if let Some(f) = retenir {
            o.appeler(b, f, &[ctx, v]);
        }
        o.appeler(b, poser, &[ctx, q, cle, v]);
    });
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// `fari_dicts_egaux_…(ctx, a, b) -> 0 ou 1` : le même, ou autant de clés
/// et chaque clé de `a` dans `b` avec une valeur égale (selon `mode`, ou
/// par `listes` pour des listes).
fn egaux(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, a: Acces, mode: i64, listes: Option<FuncId>) {
    let (ctx, x, y) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let (oui, non, longueurs, cles, comparer) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let meme = b.ins().icmp(IntCC::Equal, x, y);
    b.ins().brif(meme, oui, &[], longueurs, &[]);
    b.switch_to_block(longueurs);
    let nx = b.ins().load(i64_, MEM, x, LONGUEUR);
    let ny = b.ins().load(i64_, MEM, y, LONGUEUR);
    let autant = b.ins().icmp(IntCC::Equal, nx, ny);
    b.ins().brif(autant, cles, &[], non, &[]);
    b.switch_to_block(cles);
    // Deux dictionnaires vides sont égaux, quels que soient leurs types.
    let jamais = listes.is_none() && mode == egalite::JAMAIS;
    b.ins().brif(nx, if jamais { non } else { comparer }, &[], oui, &[]);
    b.switch_to_block(comparer);
    if jamais {
        b.ins().jump(non, &[]);
    } else {
        let e = b.ins().load(i64_, MEM, x, ENTREES);
        let n = b.ins().load(i64_, MEM, x, EMPLOYEES);
        vivantes(b, o, e, n, |b, o, u, cle| {
            let h = b.ins().load(i64_, MEM, u, EMPREINTE);
            let w = o.appeler(b, a.trouver, &[y, cle, h])[0];
            let (presente, suite) = (b.create_block(), b.create_block());
            b.ins().brif(w, presente, &[], non, &[]);
            b.switch_to_block(presente);
            let vx = b.ins().load(i64_, MEM, u, VALEUR);
            let vy = b.ins().load(i64_, MEM, w, VALEUR);
            let egales = match listes {
                Some(f) => {
                    let m = b.ins().iconst(i64_, mode);
                    o.appeler(b, f, &[ctx, vx, vy, m])[0]
                }
                None => listes::mots_egaux(b, o, t, mode, vx, vy),
            };
            b.ins().brif(egales, suite, &[], non, &[]);
            b.switch_to_block(suite);
        });
        b.ins().jump(oui, &[]);
    }
    b.switch_to_block(oui);
    let un = b.ins().iconst(i64_, 1);
    b.ins().return_(&[un]);
    b.switch_to_block(non);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_dict_colonne(ctx, d, décalage, comptes) -> l` : une liste neuve.
fn colonne(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes) {
    let (ctx, q, decalage, comptes) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let r = o.appeler(b, l.neuve, &[ctx, n])[0];
    let elements = b.ins().load(i64_, MEM, r, listes::ELEMENTS);
    let vers = b.declare_var(i64_);
    b.def_var(vers, elements);
    let e = b.ins().load(i64_, MEM, q, ENTREES);
    let employees = b.ins().load(i64_, MEM, q, EMPLOYEES);
    vivantes(b, o, e, employees, |b, o, x, _| {
        let a = b.ins().iadd(x, decalage);
        let v = b.ins().load(i64_, MEM, a, 0);
        let w = b.use_var(vers);
        b.ins().store(MEM, v, w, listes::DONNEES);
        let w = b.ins().iadd_imm_s(w, 8);
        b.def_var(vers, w);
        let (oui, suite) = (b.create_block(), b.create_block());
        b.ins().brif(comptes, oui, &[], suite, &[]);
        b.switch_to_block(oui);
        o.appeler(b, t.retenir, &[ctx, v]);
        b.ins().jump(suite, &[]);
        b.switch_to_block(suite);
    });
    b.ins().return_(&[r]);
}

/// Écriture des valeurs d'un dictionnaire mis en texte.
#[derive(Clone, Copy)]
enum Ecriture {
    /// Un entier, un réel, un booléen ou un texte (son rang, 0 à 3).
    Simple(usize),
    /// Une liste, par sa mise en texte.
    Liste(FuncId),
}

/// `fari_dict_texte_<type>(ctx, d) -> t` : `{a: 1, b: 2}`, les clés telles
/// quelles, les valeurs écrites comme dans une liste. Avec des nombres ou
/// des booléens, écrit dans un bloc de la plus grande taille possible, puis
/// copié dans un texte de sa taille ; avec des textes ou des listes,
/// mesurés d'abord, directement dans le sien.
fn en_texte(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, valeurs: Ecriture) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let e = b.ins().load(i64_, MEM, q, ENTREES);
    let employees = b.ins().load(i64_, MEM, q, EMPLOYEES);
    // Les textes des listes, dans l'ordre, relâchés une fois écrits.
    let travail = match valeurs {
        Ecriture::Liste(_) => {
            let octets = b.ins().ishl_imm_u(n, 3);
            Some(o.appeler(b, t.allouer, &[ctx, octets])[0])
        }
        Ecriture::Simple(_) => None,
    };
    let rang = b.declare_var(i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.def_var(rang, zero);
    let suivant = |b: &mut FunctionBuilder| {
        let k = b.use_var(rang);
        let k1 = b.ins().iadd_imm_s(k, 1);
        b.def_var(rang, k1);
        k
    };
    // Accolades et séparateurs : 2 + 2 par clé (« : »), 2 entre deux
    // (« , ») : 4 n, ou 2 pour aucune.
    let taille = b.declare_var(i64_);
    let deux = b.ins().iconst(i64_, 2);
    let quatre_n = b.ins().ishl_imm_u(n, 2);
    let vide = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
    let depart = b.ins().select(vide, deux, quatre_n);
    b.def_var(taille, depart);
    vivantes(b, o, e, employees, |b, o, x, cle| {
        let l = b.ins().load(i64_, MEM, cle, 8);
        let s = b.use_var(taille);
        let s = b.ins().iadd(s, l);
        b.def_var(taille, s);
        match valeurs {
            Ecriture::Simple(3) => {
                let v = b.ins().load(i64_, MEM, x, VALEUR);
                listes::mesurer_cite(b, o, v, taille, 2);
            }
            Ecriture::Simple(r) => {
                let s = b.ins().iadd_imm_s(s, listes::largeur_max(r));
                b.def_var(taille, s);
            }
            Ecriture::Liste(f) => {
                let v = b.ins().load(i64_, MEM, x, VALEUR);
                let texte = o.appeler(b, f, &[ctx, v])[0];
                let k = suivant(b);
                let a = listes::place(b, travail.expect("bloc de travail"), k);
                b.ins().store(MEM, texte, a, 0);
                let l = b.ins().load(i64_, MEM, texte, 8);
                let s = b.use_var(taille);
                let s = b.ins().iadd(s, l);
                b.def_var(taille, s);
            }
        }
    });
    let total = b.use_var(taille);
    let zone = o.appeler(b, t.allouer, &[ctx, total])[0];
    let debut = b.ins().iadd_imm_s(zone, 16);
    let ligne = Ligne::nouvelle(b, debut);
    b.def_var(rang, zero);
    ecrire_octets(b, &ligne, b"{");
    vivantes(b, o, e, employees, |b, o, x, cle| {
        let k = suivant(b);
        let (separer, ecrire) = (b.create_block(), b.create_block());
        b.ins().brif(k, separer, &[], ecrire, &[]);
        b.switch_to_block(separer);
        ecrire_octets(b, &ligne, b", ");
        b.ins().jump(ecrire, &[]);
        b.switch_to_block(ecrire);
        ligne.texte(b, o, cle);
        ecrire_octets(b, &ligne, b": ");
        match valeurs {
            Ecriture::Simple(r) => {
                let v = b.ins().load(i64_, MEM, x, VALEUR);
                match r {
                    0 => ligne.entier(b, o, v),
                    1 => ligne.reel(b, o, v, false),
                    2 => listes::poser_booleen(b, &ligne, v),
                    _ => listes::poser_cite(b, o, &ligne, v),
                }
            }
            Ecriture::Liste(_) => {
                let a = listes::place(b, travail.expect("bloc de travail"), k);
                let texte = b.ins().load(i64_, MEM, a, 0);
                ligne.texte(b, o, texte);
                o.appeler(b, t.relacher, &[ctx, texte]);
            }
        }
    });
    ecrire_octets(b, &ligne, b"}");
    match valeurs {
        Ecriture::Simple(3) => {
            b.ins().return_(&[zone]);
        }
        Ecriture::Simple(_) => {
            // Copié dans un texte de sa taille ; le bloc de travail est libéré.
            let l = ligne.longueur(b);
            let r = o.appeler(b, t.allouer, &[ctx, l])[0];
            let vers = b.ins().iadd_imm_s(r, 16);
            let f = o.s.copier;
            o.appeler(b, f, &[vers, debut, l]);
            o.appeler(b, t.liberer, &[ctx, zone]);
            b.ins().return_(&[r]);
        }
        Ecriture::Liste(_) => {
            o.appeler(b, t.liberer, &[ctx, travail.expect("bloc de travail")]);
            b.ins().return_(&[zone]);
        }
    }
}
