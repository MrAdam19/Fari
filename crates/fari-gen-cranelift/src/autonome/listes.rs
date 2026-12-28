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
//! Une liste de listes (`liste[liste[T]]`, une matrice) a pour éléments
//! les adresses de ses lignes, des références qu'elle possède : deux places
//! peuvent tenir la même ligne (`[[0] * 2] * 2`), et ses changements se
//! voient des deux. Une liste typée ne se contient jamais (son type le
//! refuse) : il n'y a pas de cycle, le comptage des références suffit.
//!
//! Ce qui dépend du type des éléments est produit pour chaque type présent :
//! la libération par [`Espece`] (profondeur, textes ou non), l'égalité par
//! profondeur de comparaison, la mise en texte par type.

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, MemFlagsData, Signature};
use cranelift_frontend::{FunctionBuilder, Variable};
use cranelift_module::{FuncId, Linkage, Module};
use std::collections::{BTreeMap, BTreeSet};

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

/// Espèce d'une liste, pour la libérer, la vider ou la copier en
/// profondeur : sa profondeur (1 pour `liste[T]`, 2 pour
/// `liste[liste[T]]`…) et si les éléments du bas sont des textes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Espece {
    pub profondeur: u8,
    pub textes: bool,
}

impl Espece {
    /// Espèce d'une liste d'éléments `e`.
    pub(crate) fn de(e: fir::Element) -> Espece {
        Espece { profondeur: e.profondeur() + 1, textes: e.base() == fir::Element::Texte }
    }

    /// Espèce de ses lignes (profondeur 2 ou plus).
    fn ligne(self) -> Espece {
        Espece { profondeur: self.profondeur - 1, textes: self.textes }
    }

    /// Elle et les espèces de ses lignes, de lignes en lignes.
    fn et_ses_lignes(self) -> impl Iterator<Item = Espece> {
        (1..=self.profondeur).rev().map(move |profondeur| Espece { profondeur, textes: self.textes })
    }

    /// Nom d'une fonction de soutien pour cette espèce : `base`, suivi de
    /// `_textes` si les éléments du bas sont des textes, puis de `_p2`…
    /// au-delà de la profondeur 1.
    pub(super) fn nom(self, base: &str) -> String {
        let mut n = base.to_string();
        if self.textes {
            n.push_str("_textes");
        }
        if self.profondeur > 1 {
            n.push_str(&format!("_p{}", self.profondeur));
        }
        n
    }
}

/// Comment se comparent les éléments du bas de listes triées : les
/// booléens (0 ou 1) comme des entiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Ordre {
    Entiers,
    Reels,
    Textes,
}

impl Ordre {
    /// Mode de leur égalité.
    fn egalite(self) -> i64 {
        match self {
            Ordre::Entiers => egalite::ENTIERS,
            Ordre::Reels => egalite::REELS,
            Ordre::Textes => egalite::TEXTES,
        }
    }
}

/// Tri (ou comparaison par « < ») de listes : l'ordre de leurs éléments du
/// bas, et leur profondeur (1 pour `liste[T]`, 2 pour `liste[liste[T]]`…).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Tri {
    ordre: Ordre,
    profondeur: u8,
}

impl Tri {
    /// Tri d'une liste d'éléments `e`.
    pub(crate) fn de(e: fir::Element) -> Tri {
        let ordre = match rang(e) {
            1 => Ordre::Reels,
            3 => Ordre::Textes,
            _ => Ordre::Entiers,
        };
        Tri { ordre, profondeur: e.profondeur() + 1 }
    }

    /// Celui de ses lignes (profondeur 2 ou plus).
    fn ligne(self) -> Tri {
        Tri { profondeur: self.profondeur - 1, ..self }
    }

    fn nom(self, base: &str) -> String {
        let ordre = match self.ordre {
            Ordre::Entiers => "entiers",
            Ordre::Reels => "reels",
            Ordre::Textes => "textes",
        };
        match self.profondeur {
            1 => format!("{base}_{ordre}"),
            p => format!("{base}_{ordre}_p{p}"),
        }
    }
}

/// Profondeur et mode de la comparaison de deux listes d'éléments `a` et
/// `b`, comme `Value::egal` : de même profondeur, leurs éléments du bas
/// comparés selon leurs types ; sinon, comparées à la plus petite
/// profondeur, où les éléments de l'une sont des listes et ceux de l'autre
/// non (jamais égaux : seules deux listes vides le sont).
pub(crate) fn comparaison(a: fir::Element, b: fir::Element) -> (u8, i64) {
    let (pa, pb) = (a.profondeur() + 1, b.profondeur() + 1);
    if pa == pb {
        (pa, mode_egalite(a.base().type_(), b.base().type_()).unwrap_or(egalite::JAMAIS))
    } else {
        (pa.min(pb), egalite::JAMAIS)
    }
}

/// Fonctions de soutien des listes dont le programme a besoin.
#[derive(Clone, Default)]
pub(super) struct Besoins {
    /// Espèces des listes du programme, et de leurs lignes.
    especes: BTreeSet<Espece>,
    ajouter: bool,
    inserer: bool,
    retirer: bool,
    /// `vider()` d'une liste de profondeur 1 ; d'une liste de listes, par
    /// espèce.
    vider: bool,
    vider_lignes: BTreeSet<Espece>,
    copier: bool,
    concatener: bool,
    repeter: bool,
    tranche: bool,
    trouver: bool,
    /// `v in m` d'une liste dans une liste de listes : profondeurs de
    /// comparaison.
    contient_lignes: BTreeSet<u8>,
    /// `=` de listes : profondeurs de comparaison (et celles d'en dessous).
    egales: BTreeSet<u8>,
    /// Codes des types des listes mises en texte (et de leurs lignes).
    en_texte: BTreeSet<u8>,
    /// Copies profondes de listes de listes, par espèce (et celles de leurs
    /// lignes) ; une liste de profondeur 1 se copie avec `copier`.
    copie_profonde: BTreeSet<Espece>,
    /// `trier` ; « < » de deux listes, pour trier des listes de listes (et
    /// celui de leurs lignes).
    trier: BTreeSet<Tri>,
    inferieures: BTreeSet<Tri>,
}

impl Besoins {
    /// Une liste d'éléments `e` mise en texte, et ses lignes.
    fn mettre_en_texte(&mut self, e: fir::Element) {
        let mut c = code(e);
        self.en_texte.insert(c);
        while c > 4 {
            c -= 4;
            self.en_texte.insert(c);
        }
    }
}

/// Rang d'un type d'éléments du bas (entier, réel, booléen, texte) : 0 à 3.
pub(crate) fn rang(e: fir::Element) -> usize {
    match e.base() {
        fir::Element::Entier => 0,
        fir::Element::Reel => 1,
        fir::Element::Bool => 2,
        fir::Element::Texte => 3,
        fir::Element::Liste(_) => unreachable!("le type du bas n'est pas une liste"),
    }
}

/// Code du type d'une liste d'éléments `e` (`TypeListe::code`).
pub(crate) fn code(e: fir::Element) -> u8 {
    e.code_liste().expect("une liste d'une profondeur permise")
}

/// Type des éléments d'une liste de code `c`.
fn element_du_code(c: u8) -> fir::Element {
    fir::Ligne::de_code(c).expect("un code de liste").element()
}

/// Le programme a-t-il des listes ? Ce dont elles ont besoin.
pub(super) fn besoins(m: &fir::Module) -> Option<Besoins> {
    use fir::Instr as I;
    let mut r = Besoins::default();
    for t in m.globales.iter().chain(m.fonctions.iter().flat_map(|f| f.locaux.iter())) {
        match t {
            fir::Type::Liste(e) => r.especes.extend(Espece::de(*e).et_ses_lignes()),
            // Les listes d'un dictionnaire de listes.
            fir::Type::Dict(fir::Element::Liste(l)) => r.especes.extend(Espece::de(l.element()).et_ses_lignes()),
            _ => {}
        }
    }
    if r.especes.is_empty() {
        return None;
    }
    let element = |f: &fir::Fonction, l: fir::Local| match f.type_de(l) {
        fir::Type::Liste(e) => Some(e),
        _ => None,
    };
    // Listes d'un dictionnaire de listes : le type de leurs éléments.
    let valeurs = |f: &fir::Fonction, l: fir::Local| match f.type_de(l) {
        fir::Type::Dict(fir::Element::Liste(l)) => Some(l.element()),
        _ => None,
    };
    for f in &m.fonctions {
        for i in f.blocs.iter().flat_map(|b| &b.instrs) {
            match i {
                I::AjouterListe { .. } => r.ajouter = true,
                I::InsererListe { .. } => {
                    r.ajouter = true;
                    r.inserer = true;
                }
                I::RetirerListe { .. } => r.retirer = true,
                I::ViderListe { liste } => match element(f, *liste).map(Espece::de) {
                    Some(s) if s.profondeur > 1 => {
                        r.vider_lignes.insert(s);
                    }
                    _ => r.vider = true,
                },
                I::TrierListe { liste } => {
                    if let Some(tri) = element(f, *liste).map(Tri::de) {
                        r.trier.insert(tri);
                        r.inferieures.extend((1..tri.profondeur).map(|profondeur| Tri { profondeur, ..tri }));
                        // « < » de deux listes saute leurs lignes égales.
                        r.egales.extend(1..tri.profondeur.saturating_sub(1));
                    }
                }
                I::CopierListe { .. } => r.copier = true,
                I::CopieProfondeListe { liste, .. } => {
                    r.copier = true;
                    if let Some(s) = element(f, *liste).map(Espece::de) {
                        r.copie_profonde.extend(s.et_ses_lignes().filter(|s| s.profondeur > 1));
                    }
                }
                I::ConcatenerListes { .. } => r.concatener = true,
                I::RepeterListe { .. } => r.repeter = true,
                I::TrancheListe { .. } => r.tranche = true,
                I::ContientListe { liste, valeur, .. } => match (element(f, *liste), f.type_de(*valeur)) {
                    (Some(fir::Element::Liste(ligne)), fir::Type::Liste(v)) => {
                        let (d, _) = comparaison(ligne.element(), v);
                        r.contient_lignes.insert(d);
                        r.egales.extend(1..=d);
                    }
                    _ => r.trouver = true,
                },
                I::ListesEgales { a, b, .. } => {
                    if let (Some(x), Some(y)) = (element(f, *a), element(f, *b)) {
                        r.egales.extend(1..=comparaison(x, y).0);
                    }
                }
                I::ListeEnTexte { liste, .. } => {
                    if let Some(e) = element(f, *liste) {
                        r.mettre_en_texte(e);
                    }
                }
                I::DictEnTexte { dict, .. } => {
                    if let Some(e) = valeurs(f, *dict) {
                        r.mettre_en_texte(e);
                    }
                }
                I::DictsEgaux { a, b, .. } => {
                    if let (Some(x), Some(y)) = (valeurs(f, *a), valeurs(f, *b)) {
                        r.egales.extend(1..=comparaison(x, y).0);
                    }
                }
                I::CopieProfondeDict { dict, .. } => {
                    if let Some(s) = valeurs(f, *dict).map(Espece::de) {
                        r.copier = true;
                        r.copie_profonde.extend(s.et_ses_lignes().filter(|s| s.profondeur > 1));
                    }
                }
                _ => {}
            }
        }
    }
    Some(r)
}

/// Le programme écrit-il une liste de réels (ou de lignes de réels) ?
pub(super) fn ecrit_des_reels(m: &fir::Module) -> bool {
    m.fonctions.iter().any(|f| {
        f.blocs.iter().flat_map(|b| &b.instrs).any(|i| {
            matches!(i, fir::Instr::ListeEnTexte { liste, .. }
                if matches!(f.type_de(*liste), fir::Type::Liste(e) if e.base() == fir::Element::Reel))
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
    /// booléens), `fari_relacher_liste_textes(ctx, l)`, puis
    /// `fari_relacher_liste_p2`… (listes de listes), par espèce : une
    /// référence de moins ; à zéro, la liste est libérée (ses textes et ses
    /// lignes relâchés).
    pub relacher: BTreeMap<Espece, FuncId>,
    liberer: BTreeMap<Espece, FuncId>,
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
    /// `fari_liste_vider(ctx, l, textes)` (profondeur 1) ; par espèce,
    /// `fari_liste_vider_p2(ctx, l)`… (listes de listes).
    pub vider: Option<FuncId>,
    pub vider_lignes: BTreeMap<Espece, FuncId>,
    /// `fari_liste_copier(ctx, l, comptes) -> l` (`comptes` : les éléments
    /// sont des références, retenues par la copie).
    pub copier: Option<FuncId>,
    /// `fari_listes_concatener(ctx, a, b, comptes) -> l`.
    pub concatener: Option<FuncId>,
    /// `fari_liste_repeter(ctx, l, n, comptes) -> l`.
    pub repeter: Option<FuncId>,
    /// `fari_liste_tranche(ctx, l, debut, fin, pas, bornes, comptes) -> l`.
    pub tranche: Option<FuncId>,
    /// `fari_liste_contient(ctx, l, mot, mode) -> 0 ou 1` (voir [`egalite`]).
    pub trouver: Option<FuncId>,
    /// `fari_liste_contient_listes_p<d>(ctx, l, v, mode) -> 0 ou 1` : une
    /// ligne de `l` égale à la liste `v` (comparées à la profondeur `d`,
    /// voir [`comparaison`]).
    pub contient_lignes: BTreeMap<u8, FuncId>,
    /// `fari_listes_egales(ctx, a, b, mode) -> 0 ou 1`, puis
    /// `fari_listes_egales_p2`… : par profondeur de comparaison.
    pub egales: BTreeMap<u8, FuncId>,
    /// `fari_liste_texte_<type>(ctx, l) -> t` : la liste écrite comme
    /// `dist` l'écrit, par code du type de la liste.
    pub en_texte: BTreeMap<u8, FuncId>,
    /// `fari_liste_copie_profonde_p2(ctx, l) -> l`… : par espèce (listes de
    /// listes).
    pub copie_profonde: BTreeMap<Espece, FuncId>,
    /// `fari_liste_trier_<ordre>(ctx, l)`, puis `…_p2`… : la liste triée sur
    /// place, par tri.
    pub trier: BTreeMap<Tri, FuncId>,
    /// `fari_trier_zone_<ordre>(ctx, e, tampon, n)` : `n` mots triés sur
    /// place à l'adresse `e`, avec un tampon de `n / 2` mots.
    trier_zone: BTreeMap<Tri, FuncId>,
    /// `fari_liste_inferieure_<ordre>(ctx, a, b) -> 0 ou 1` : `a < b`.
    inferieures: BTreeMap<Tri, FuncId>,
}

/// Nom de la mise en texte d'une liste d'éléments `e`.
fn nom_en_texte(e: fir::Element) -> String {
    let base = ["fari_liste_texte_entiers", "fari_liste_texte_reels", "fari_liste_texte_booleens", "fari_liste_texte_textes"][rang(e)];
    match e.profondeur() {
        0 => base.to_string(),
        p => format!("{base}_p{}", p + 1),
    }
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
    let mut relacher = BTreeMap::new();
    let mut liberer = BTreeMap::new();
    for e in &r.especes {
        relacher.insert(*e, declarer(&e.nom("fari_relacher_liste"), 2, false)?);
        liberer.insert(*e, declarer(&e.nom("fari_liberer_liste"), 2, false)?);
    }
    let mut vider_lignes = BTreeMap::new();
    for e in &r.vider_lignes {
        vider_lignes.insert(*e, declarer(&e.nom("fari_liste_vider"), 2, false)?);
    }
    let mut contient_lignes = BTreeMap::new();
    for d in &r.contient_lignes {
        contient_lignes.insert(*d, declarer(&format!("fari_liste_contient_listes_p{d}"), 4, true)?);
    }
    let mut egales = BTreeMap::new();
    for d in &r.egales {
        let nom = if *d == 1 { "fari_listes_egales".to_string() } else { format!("fari_listes_egales_p{d}") };
        egales.insert(*d, declarer(&nom, 4, true)?);
    }
    let mut en_texte = BTreeMap::new();
    for c in &r.en_texte {
        en_texte.insert(*c, declarer(&nom_en_texte(element_du_code(*c)), 2, true)?);
    }
    let mut copie_profonde = BTreeMap::new();
    for e in &r.copie_profonde {
        copie_profonde.insert(*e, declarer(&e.nom("fari_liste_copie_profonde"), 2, true)?);
    }
    let (mut trier, mut trier_zone, mut inferieures) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for tri in &r.trier {
        trier.insert(*tri, declarer(&tri.nom("fari_liste_trier"), 2, false)?);
        trier_zone.insert(*tri, declarer(&tri.nom("fari_trier_zone"), 4, false)?);
    }
    for tri in &r.inferieures {
        inferieures.insert(*tri, declarer(&tri.nom("fari_liste_inferieure"), 3, true)?);
    }
    let mut si = |oui: bool, nom: &str, n: usize, rend: bool| -> Result<Option<FuncId>, String> {
        if oui { declarer(nom, n, rend).map(Some) } else { Ok(None) }
    };
    let neuve = si(true, "fari_liste_neuve", 2, true)?.expect("toujours");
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
    Ok(Listes {
        neuve,
        relacher,
        liberer,
        agrandir,
        ajouter,
        inserer,
        retirer,
        vider,
        vider_lignes,
        copier,
        concatener,
        repeter,
        tranche,
        trouver,
        contient_lignes,
        egales,
        en_texte,
        copie_profonde,
        trier,
        trier_zone,
        inferieures,
    })
}

pub(super) fn definir(s: &mut Soutiens, t: &Textes, l: &Listes) -> Result<(), String> {
    s.fonction(l.neuve, |b, p, o| neuve(b, p, o, t))?;
    for (e, relacher) in &l.relacher {
        let liberer = l.liberer[e];
        // Les éléments relâchés : rien (nombres), les textes, ou les lignes.
        let element = match e.profondeur {
            1 if e.textes => Some(t.relacher),
            1 => None,
            _ => Some(l.relacher[&e.ligne()]),
        };
        s.fonction(liberer, |b, p, o| liberer_liste(b, p, o, t, element))?;
        s.fonction(*relacher, |b, p, o| textes::retenir(b, p, o, t, true, liberer))?;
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
    for (e, f) in &l.vider_lignes {
        let ligne = l.relacher[&e.ligne()];
        s.fonction(*f, |b, p, o| vider_lignes(b, p, o, ligne))?;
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
    for (d, f) in &l.contient_lignes {
        let egales = l.egales[d];
        s.fonction(*f, |b, p, o| contient_lignes(b, p, o, egales))?;
    }
    for (d, f) in &l.egales {
        match *d {
            1 => s.fonction(*f, |b, p, o| egales(b, p, o, t))?,
            _ => {
                let dessous = l.egales[&(d - 1)];
                s.fonction(*f, |b, p, o| egales_lignes(b, p, o, dessous))?;
            }
        }
    }
    for (c, f) in &l.en_texte {
        match *c {
            1..=4 => s.fonction(*f, |b, p, o| en_texte(b, p, o, t, usize::from(c - 1)))?,
            _ => {
                let ligne = l.en_texte[&(c - 4)];
                s.fonction(*f, |b, p, o| en_texte_lignes(b, p, o, t, ligne))?;
            }
        }
    }
    for (e, f) in &l.copie_profonde {
        let copie = l.copie(e.ligne());
        s.fonction(*f, |b, p, o| copie_profonde(b, p, o, l, copie))?;
    }
    for (tri, f) in &l.trier {
        let zone = l.trier_zone[tri];
        s.fonction(*f, |b, p, o| trier(b, p, o, t, zone))?;
        s.fonction(zone, |b, p, o| trier_zone(b, p, o, t, l, *tri))?;
    }
    for (tri, f) in &l.inferieures {
        s.fonction(*f, |b, p, o| inferieure(b, p, o, t, l, *tri))?;
    }
    Ok(())
}

impl Listes {
    /// La copie profonde d'une liste de l'espèce `e`.
    pub(super) fn copie(&self, e: Espece) -> Copie {
        match e.profondeur {
            1 => Copie::Surface(self.copier.expect("copier déclarée"), e.textes),
            _ => Copie::Profonde(self.copie_profonde[&e]),
        }
    }
}

/// Copie d'une ligne (ou d'une liste valeur d'un dictionnaire) dans une
/// copie profonde.
#[derive(Clone, Copy)]
pub(super) enum Copie {
    /// `fari_liste_copier(ctx, ligne, textes)` : une ligne de profondeur 1.
    Surface(FuncId, bool),
    /// Une ligne de listes : sa copie profonde.
    Profonde(FuncId),
}

impl Copie {
    /// La copie de la liste `x`.
    pub(super) fn de(self, b: &mut FunctionBuilder, o: &mut Outils, ctx: ir::Value, x: ir::Value) -> ir::Value {
        match self {
            Copie::Surface(copier, textes) => {
                let textes = b.ins().iconst(types::I64, i64::from(textes));
                o.appeler(b, copier, &[ctx, x, textes])[0]
            }
            Copie::Profonde(f) => o.appeler(b, f, &[ctx, x])[0],
        }
    }
}

pub(super) fn arg(v: ir::Value) -> ir::BlockArg {
    ir::BlockArg::Value(v)
}

/// Adresse de l'élément `k` (à partir de 0) dans le bloc d'éléments `e`.
pub(super) fn place(b: &mut FunctionBuilder, e: ir::Value, k: ir::Value) -> ir::Value {
    let d = b.ins().ishl_imm_u(k, 3);
    let a = b.ins().iadd(e, d);
    b.ins().iadd_imm_s(a, i64::from(DONNEES))
}

/// Pour `k` de `debut` à `fin` (exclue, sans signe) : `corps(b, o, k)`.
pub(super) fn pour(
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
pub(super) fn trop_grande(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes) {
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

/// `fari_liberer_liste…(ctx, l)` : le compte de la liste est tombé à zéro ;
/// chaque élément relâché par `element` (un texte, une ligne), s'il y en a.
fn liberer_liste(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, element: Option<FuncId>) {
    let (ctx, l) = (p[0], p[1]);
    let e = b.ins().load(types::I64, MEM, l, ELEMENTS);
    let (avec, fin) = (b.create_block(), b.create_block());
    b.ins().brif(e, avec, &[], fin, &[]);
    b.switch_to_block(avec);
    if let Some(relacher) = element {
        let n = b.ins().load(types::I64, MEM, l, LONGUEUR);
        let zero = b.ins().iconst(types::I64, 0);
        pour(b, o, zero, n, |b, o, k| {
            let a = place(b, e, k);
            let x = b.ins().load(types::I64, MEM, a, 0);
            o.appeler(b, relacher, &[ctx, x]);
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

/// `fari_liste_vider_p2(ctx, l)`… : longueur 0 (le bloc d'éléments
/// gardé), puis ses lignes relâchées par `ligne`.
fn vider_lignes(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, ligne: FuncId) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().store(MEM, zero, q, LONGUEUR);
    pour(b, o, zero, n, |b, o, k| {
        let a = place(b, e, k);
        let x = b.ins().load(i64_, MEM, a, 0);
        o.appeler(b, ligne, &[ctx, x]);
    });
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
pub(super) fn mots_egaux(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes, mode: i64, x: ir::Value, y: ir::Value) -> ir::Value {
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

/// `fari_listes_egales_p<k>(ctx, a, b, mode) -> 0 ou 1` (profondeur 2 ou
/// plus) : la même liste, ou les mêmes longueurs et des lignes égales deux
/// à deux selon `dessous` (la comparaison de la profondeur d'en dessous),
/// comme `Value::egal`.
fn egales_lignes(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, dessous: FuncId) {
    let (ctx, x, y, mode) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let (oui, non, longueurs, lignes) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let meme = b.ins().icmp(IntCC::Equal, x, y);
    b.ins().brif(meme, oui, &[], longueurs, &[]);
    b.switch_to_block(longueurs);
    let nx = b.ins().load(i64_, MEM, x, LONGUEUR);
    let ny = b.ins().load(i64_, MEM, y, LONGUEUR);
    let differentes = b.ins().icmp(IntCC::NotEqual, nx, ny);
    b.ins().brif(differentes, non, &[], lignes, &[]);
    b.switch_to_block(lignes);
    let ex = b.ins().load(i64_, MEM, x, ELEMENTS);
    let ey = b.ins().load(i64_, MEM, y, ELEMENTS);
    let (tete, corps) = (b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(tete, &[arg(zero)]);
    b.switch_to_block(tete);
    let k = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, nx);
    b.ins().brif(reste, corps, &[], oui, &[]);
    b.switch_to_block(corps);
    let u = {
        let a = place(b, ex, k);
        b.ins().load(i64_, MEM, a, 0)
    };
    let v = {
        let a = place(b, ey, k);
        b.ins().load(i64_, MEM, a, 0)
    };
    let egal = o.appeler(b, dessous, &[ctx, u, v, mode])[0];
    let suivant = b.ins().iadd_imm_s(k, 1);
    b.ins().brif(egal, tete, &[arg(suivant)], non, &[]);
    b.switch_to_block(oui);
    let un = b.ins().iconst(i64_, 1);
    b.ins().return_(&[un]);
    b.switch_to_block(non);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_liste_contient_listes_p<d>(ctx, l, v, mode) -> 0 ou 1` : une ligne
/// de `l` égale à la liste `v` selon `egales` (la comparaison de profondeur
/// `d`).
fn contient_lignes(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, egales: FuncId) {
    let (ctx, q, v, mode) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let (tete, corps, trouve, absent) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(tete, i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(tete, &[arg(zero)]);
    b.switch_to_block(tete);
    let k = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, n);
    b.ins().brif(reste, corps, &[], absent, &[]);
    b.switch_to_block(corps);
    let a = place(b, e, k);
    let ligne = b.ins().load(i64_, MEM, a, 0);
    let egal = o.appeler(b, egales, &[ctx, ligne, v, mode])[0];
    let suivant = b.ins().iadd_imm_s(k, 1);
    b.ins().brif(egal, trouve, &[], tete, &[arg(suivant)]);
    b.switch_to_block(trouve);
    let un = b.ins().iconst(i64_, 1);
    b.ins().return_(&[un]);
    b.switch_to_block(absent);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_liste_copie_profonde_p<k>(ctx, l) -> l` (profondeur 2 ou plus) :
/// une liste neuve dont chaque ligne est une copie (profonde) de la ligne
/// de `l`, comme `copie_profonde` de l'interpréteur (une ligne partagée est
/// copiée à chaque place).
fn copie_profonde(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, l: &Listes, ligne: Copie) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let r = o.appeler(b, l.neuve, &[ctx, n])[0];
    let (remplir, fin) = (b.create_block(), b.create_block());
    b.ins().brif(n, remplir, &[], fin, &[]);
    b.switch_to_block(remplir);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let er = b.ins().load(i64_, MEM, r, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    pour(b, o, zero, n, |b, o, k| {
        let a = place(b, e, k);
        let x = b.ins().load(i64_, MEM, a, 0);
        let c = ligne.de(b, o, ctx, x);
        let ar = place(b, er, k);
        b.ins().store(MEM, c, ar, 0);
    });
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[r]);
}

/// `fari_liste_trier_…(ctx, l)` : la liste triée sur place. Seuls ses mots
/// changent de place : aucun compte de références ne bouge.
fn trier(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, zone: FuncId) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let (plusieurs, fin) = (b.create_block(), b.create_block());
    let deux = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, n, 1);
    b.ins().brif(deux, plusieurs, &[], fin, &[]);
    b.switch_to_block(plusieurs);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let e = b.ins().iadd_imm_s(e, i64::from(DONNEES));
    let moitie = b.ins().ushr_imm_u(n, 1);
    let octets = b.ins().ishl_imm_u(moitie, 3);
    let bloc = o.appeler(b, t.allouer, &[ctx, octets])[0];
    let tampon = b.ins().iadd_imm_s(bloc, i64::from(DONNEES));
    o.appeler(b, zone, &[ctx, e, tampon, n]);
    o.appeler(b, t.liberer, &[ctx, bloc]);
    b.ins().jump(fin, &[]);
    b.switch_to_block(fin);
    b.ins().return_(&[]);
}

/// `fari_trier_zone_…(ctx, e, tampon, n)` : le tri par fusion de
/// `fari_commun::tri`, avec les mêmes comparaisons dans le même ordre (un
/// NaN rend « < » incohérent : le résultat en dépend). `n / 2` éléments à
/// gauche, triés d'abord, puis le reste ; la fusion prend l'élément de
/// droite seulement s'il est strictement inférieur à celui de gauche.
///
/// La moitié gauche est mise dans le tampon ; la fusion écrit depuis le
/// début, sans jamais rattraper la moitié droite.
fn trier_zone(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes, tri: Tri) {
    let (ctx, e, tampon, n) = (p[0], p[1], p[2], p[3]);
    let i64_ = types::I64;
    let (couper, fini) = (b.create_block(), b.create_block());
    let deux = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, n, 1);
    b.ins().brif(deux, couper, &[], fini, &[]);
    b.switch_to_block(couper);
    let zone = l.trier_zone[&tri];
    let gauche = b.ins().ushr_imm_u(n, 1);
    o.appeler(b, zone, &[ctx, e, tampon, gauche]);
    let octets_gauche = b.ins().ishl_imm_u(gauche, 3);
    let milieu = b.ins().iadd(e, octets_gauche);
    let droite = b.ins().isub(n, gauche);
    o.appeler(b, zone, &[ctx, milieu, tampon, droite]);
    let copier = o.s.copier;
    o.appeler(b, copier, &[tampon, e, octets_gauche]);
    let fin_gauche = b.ins().iadd(tampon, octets_gauche);
    let octets = b.ins().ishl_imm_u(n, 3);
    let fin_droite = b.ins().iadd(e, octets);
    // Fusion : l'élément de gauche, celui de droite, la place à écrire
    // (des adresses) ; il en reste toujours un de chaque côté.
    let (fusion, de_droite, de_gauche, reste) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    for _ in 0..3 {
        b.append_block_param(fusion, i64_);
    }
    b.ins().jump(fusion, &[arg(tampon), arg(milieu), arg(e)]);
    b.switch_to_block(fusion);
    let (g, d, place) = (b.block_params(fusion)[0], b.block_params(fusion)[1], b.block_params(fusion)[2]);
    let x = b.ins().load(i64_, MEM, d, 0);
    let y = b.ins().load(i64_, MEM, g, 0);
    let apres = b.ins().iadd_imm_s(place, 8);
    let inferieur = mots_inferieurs(b, o, t, l, tri, ctx, x, y);
    b.ins().brif(inferieur, de_droite, &[], de_gauche, &[]);
    b.switch_to_block(de_droite);
    b.ins().store(MEM, x, place, 0);
    let d1 = b.ins().iadd_imm_s(d, 8);
    let vide = b.ins().icmp(IntCC::Equal, d1, fin_droite);
    b.ins().brif(vide, reste, &[], fusion, &[arg(g), arg(d1), arg(apres)]);
    b.switch_to_block(de_gauche);
    b.ins().store(MEM, y, place, 0);
    let g1 = b.ins().iadd_imm_s(g, 8);
    // Le reste de la moitié droite est déjà à sa place.
    let vide = b.ins().icmp(IntCC::Equal, g1, fin_gauche);
    b.ins().brif(vide, fini, &[], fusion, &[arg(g1), arg(d), arg(apres)]);
    b.switch_to_block(reste);
    let octets = b.ins().isub(fin_gauche, g);
    o.appeler(b, copier, &[apres, g, octets]);
    b.ins().jump(fini, &[]);
    b.switch_to_block(fini);
    b.ins().return_(&[]);
}

/// `x < y`, deux éléments d'une liste triée selon `tri`, comme
/// `Value::compare_lt` : un booléen.
#[allow(clippy::too_many_arguments)]
fn mots_inferieurs(b: &mut FunctionBuilder, o: &mut Outils, t: &Textes, l: &Listes, tri: Tri, ctx: ir::Value, x: ir::Value, y: ir::Value) -> ir::Value {
    if tri.profondeur > 1 {
        let r = o.appeler(b, l.inferieures[&tri.ligne()], &[ctx, x, y])[0];
        return b.ins().icmp_imm_s(IntCC::NotEqual, r, 0);
    }
    match tri.ordre {
        Ordre::Entiers => b.ins().icmp(IntCC::SignedLessThan, x, y),
        Ordre::Reels => {
            let x = b.ins().bitcast(types::F64, MemFlagsData::new(), x);
            let y = b.ins().bitcast(types::F64, MemFlagsData::new(), y);
            b.ins().fcmp(FloatCC::LessThan, x, y)
        }
        Ordre::Textes => {
            let ordre = o.appeler(b, t.comparer, &[x, y])[0];
            b.ins().icmp_imm_s(IntCC::SignedLessThan, ordre, 0)
        }
    }
}

/// `fari_liste_inferieure_…(ctx, a, b) -> 0 ou 1` : `a < b` comme
/// l'interpréteur (`seq_lt`) : la même liste, non ; sinon le « < » des
/// premiers éléments qui ne sont pas égaux ; sinon, la plus courte.
fn inferieure(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, l: &Listes, tri: Tri) {
    let (ctx, x, y) = (p[0], p[1], p[2]);
    let i64_ = types::I64;
    let (non, comparer, tete, corps, different, longueurs) =
        (b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block(), b.create_block());
    let meme = b.ins().icmp(IntCC::Equal, x, y);
    b.ins().brif(meme, non, &[], comparer, &[]);
    b.switch_to_block(comparer);
    let nx = b.ins().load(i64_, MEM, x, LONGUEUR);
    let ny = b.ins().load(i64_, MEM, y, LONGUEUR);
    let n = b.ins().umin(nx, ny);
    let ex = b.ins().load(i64_, MEM, x, ELEMENTS);
    let ey = b.ins().load(i64_, MEM, y, ELEMENTS);
    b.append_block_param(tete, i64_);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().jump(tete, &[arg(zero)]);
    b.switch_to_block(tete);
    let k = b.block_params(tete)[0];
    let reste = b.ins().icmp(IntCC::UnsignedLessThan, k, n);
    b.ins().brif(reste, corps, &[], longueurs, &[]);
    b.switch_to_block(corps);
    let (ax, ay) = (place(b, ex, k), place(b, ey, k));
    let u = b.ins().load(i64_, MEM, ax, 0);
    let v = b.ins().load(i64_, MEM, ay, 0);
    let mode = tri.ordre.egalite();
    let egaux = if tri.profondeur > 1 {
        let m = b.ins().iconst(i64_, mode);
        o.appeler(b, l.egales[&(tri.profondeur - 1)], &[ctx, u, v, m])[0]
    } else {
        mots_egaux(b, o, t, mode, u, v)
    };
    let suivant = b.ins().iadd_imm_s(k, 1);
    b.ins().brif(egaux, tete, &[arg(suivant)], different, &[]);
    b.switch_to_block(different);
    let r = mots_inferieurs(b, o, t, l, tri, ctx, u, v);
    let r = b.ins().uextend(i64_, r);
    b.ins().return_(&[r]);
    b.switch_to_block(longueurs);
    let r = b.ins().icmp(IntCC::UnsignedLessThan, nx, ny);
    let r = b.ins().uextend(i64_, r);
    b.ins().return_(&[r]);
    b.switch_to_block(non);
    let zero = b.ins().iconst(i64_, 0);
    b.ins().return_(&[zero]);
}

/// `fari_liste_texte_<type>_p<k>(ctx, l) -> t` (profondeur 2 ou plus) :
/// `[a, b, …]`, chaque ligne écrite par `ligne`. Les textes des lignes sont
/// gardés dans un bloc de travail, mesurés, puis copiés dans un texte de la
/// taille exacte.
fn en_texte_lignes(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, ligne: FuncId) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
    let n = b.ins().load(i64_, MEM, q, LONGUEUR);
    let e = b.ins().load(i64_, MEM, q, ELEMENTS);
    let zero = b.ins().iconst(i64_, 0);
    let octets = b.ins().ishl_imm_u(n, 3);
    let travail = o.appeler(b, t.allouer, &[ctx, octets])[0];
    // Crochets et séparateurs : 2 × n octets (2 pour aucune ligne).
    let taille = b.declare_var(i64_);
    let separateurs = b.ins().ishl_imm_u(n, 1);
    let deux = b.ins().iconst(i64_, 2);
    let vide = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
    let s0 = b.ins().select(vide, deux, separateurs);
    b.def_var(taille, s0);
    pour(b, o, zero, n, |b, o, k| {
        let a = place(b, e, k);
        let x = b.ins().load(i64_, MEM, a, 0);
        let texte = o.appeler(b, ligne, &[ctx, x])[0];
        let at = place(b, travail, k);
        b.ins().store(MEM, texte, at, 0);
        let l = b.ins().load(i64_, MEM, texte, 8);
        let s = b.use_var(taille);
        let s = b.ins().iadd(s, l);
        b.def_var(taille, s);
    });
    let total = b.use_var(taille);
    let r = o.appeler(b, t.allouer, &[ctx, total])[0];
    let debut = b.ins().iadd_imm_s(r, 16);
    let sortie = Ligne::nouvelle(b, debut);
    poser(b, &sortie, b"[");
    pour(b, o, zero, n, |b, o, k| {
        let (separer, ecrire) = (b.create_block(), b.create_block());
        b.ins().brif(k, separer, &[], ecrire, &[]);
        b.switch_to_block(separer);
        poser(b, &sortie, b", ");
        b.ins().jump(ecrire, &[]);
        b.switch_to_block(ecrire);
        let at = place(b, travail, k);
        let texte = b.ins().load(i64_, MEM, at, 0);
        let l = b.ins().load(i64_, MEM, texte, 8);
        let depuis = b.ins().iadd_imm_s(texte, 16);
        let pos = b.use_var(sortie.pos);
        let f = o.s.copier;
        o.appeler(b, f, &[pos, depuis, l]);
        let suite = b.ins().iadd(pos, l);
        b.def_var(sortie.pos, suite);
        o.appeler(b, t.relacher, &[ctx, texte]);
    });
    poser(b, &sortie, b"]");
    o.appeler(b, t.liberer, &[ctx, travail]);
    b.ins().return_(&[r]);
}

/// Écrit les octets `octets` à la suite de la ligne.
pub(super) fn poser(b: &mut FunctionBuilder, ligne: &Ligne, octets: &[u8]) {
    let drapeaux = MemFlagsData::new().with_notrap();
    let pos = b.use_var(ligne.pos);
    for (i, o) in octets.iter().enumerate() {
        let c = b.ins().iconst(types::I32, i64::from(*o));
        b.ins().istore8(drapeaux, c, pos, i as i32);
    }
    let suite = b.ins().iadd_imm_s(pos, octets.len() as i64);
    b.def_var(ligne.pos, suite);
}

/// Ajoute à `taille` la longueur du texte `x` écrit entre guillemets, sans
/// eux (ses octets, et une barre par « " »), et `plus`.
pub(super) fn mesurer_cite(b: &mut FunctionBuilder, o: &mut Outils, x: ir::Value, taille: Variable, plus: i64) {
    let i64_ = types::I64;
    let l = b.ins().load(i64_, MEM, x, 8);
    let s = b.use_var(taille);
    let s = b.ins().iadd(s, l);
    let s = b.ins().iadd_imm_s(s, plus);
    b.def_var(taille, s);
    let z = b.ins().iconst(i64_, 0);
    pour(b, o, z, l, |b, _, i| {
        let ou = b.ins().iadd(x, i);
        let c = b.ins().uload8(types::I32, MemFlagsData::new().with_notrap(), ou, 16);
        let guillemet = b.ins().icmp_imm_s(IntCC::Equal, c, i64::from(b'"'));
        let plus = b.ins().uextend(i64_, guillemet);
        let s = b.use_var(taille);
        let s = b.ins().iadd(s, plus);
        b.def_var(taille, s);
    });
}

/// Écrit à la suite de la ligne le texte `x` entre guillemets, ses `"`
/// précédés de `\`.
pub(super) fn poser_cite(b: &mut FunctionBuilder, o: &mut Outils, ligne: &Ligne, x: ir::Value) {
    let i64_ = types::I64;
    let drapeaux = MemFlagsData::new().with_notrap();
    poser(b, ligne, b"\"");
    let l = b.ins().load(i64_, MEM, x, 8);
    let z = b.ins().iconst(i64_, 0);
    pour(b, o, z, l, |b, _, i| {
        let ou = b.ins().iadd(x, i);
        let c = b.ins().uload8(types::I32, drapeaux, ou, 16);
        let guillemet = b.ins().icmp_imm_s(IntCC::Equal, c, i64::from(b'"'));
        let (barre, octet) = (b.create_block(), b.create_block());
        b.ins().brif(guillemet, barre, &[], octet, &[]);
        b.switch_to_block(barre);
        poser(b, ligne, b"\\");
        b.ins().jump(octet, &[]);
        b.switch_to_block(octet);
        let pos = b.use_var(ligne.pos);
        b.ins().istore8(drapeaux, c, pos, 0);
        let suite = b.ins().iadd_imm_s(pos, 1);
        b.def_var(ligne.pos, suite);
    });
    poser(b, ligne, b"\"");
}

/// Écrit « vrai » ou « faux » (le mot `x`) à la suite de la ligne.
pub(super) fn poser_booleen(b: &mut FunctionBuilder, ligne: &Ligne, x: ir::Value) {
    let (vrai, faux, suite) = (b.create_block(), b.create_block(), b.create_block());
    b.ins().brif(x, vrai, &[], faux, &[]);
    b.switch_to_block(vrai);
    poser(b, ligne, b"vrai");
    b.ins().jump(suite, &[]);
    b.switch_to_block(faux);
    poser(b, ligne, b"faux");
    b.ins().jump(suite, &[]);
    b.switch_to_block(suite);
}

/// Taille la plus grande d'un nombre ou d'un booléen écrit (son rang : 0 à
/// 2).
pub(super) fn largeur_max(rang_type: usize) -> i64 {
    match rang_type {
        0 => CHIFFRES_MAX as i64,
        1 => crate::affichage_reel::TAILLE_REEL as i64,
        _ => 4,
    }
}

/// `fari_liste_texte_<type>(ctx, l) -> t` : `[a, b, …]`, chaque élément
/// écrit comme par `dist` dans une liste (un texte entre guillemets, ses
/// `"` précédés de `\`). Les nombres et les booléens sont écrits dans un
/// bloc de la plus grande taille possible, puis copiés dans un texte de
/// leur taille ; les textes, mesurés d'abord, directement dans le leur.
fn en_texte(b: &mut FunctionBuilder, p: &[ir::Value], o: &mut Outils, t: &Textes, rang_type: usize) {
    let (ctx, q) = (p[0], p[1]);
    let i64_ = types::I64;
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
            mesurer_cite(b, o, x, taille, 4);
        });
        // Sans séparateur après le dernier (n ≥ 1) ; « [] » pour aucun.
        let s = b.use_var(taille);
        let vide = b.ins().icmp_imm_s(IntCC::Equal, n, 0);
        let moins = b.ins().iadd_imm_s(s, -2);
        let s = b.ins().select(vide, zero, moins);
        let total = b.ins().iadd_imm_s(s, 2);
        o.appeler(b, t.allouer, &[ctx, total])[0]
    } else {
        let m = b.ins().imul_imm_s(n, largeur_max(rang_type) + 2);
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
            2 => poser_booleen(b, &ligne, x),
            _ => poser_cite(b, o, &ligne, x),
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
