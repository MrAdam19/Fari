//! Objets comptés par références : textes, entiers sans limite, listes et
//! dictionnaires.
//!
//! Le premier mot d'un objet est son compte de références. Un compte qui a le
//! bit [`IMMORTEL`] est celui d'une constante du code généré (en lecture
//! seule) : on n'y touche jamais.

use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::cell::UnsafeCell;
use std::sync::atomic::{fence, AtomicUsize, Ordering};

use fari_abi::{etiquette, EnTeteTexte, Valeur, IMMORTEL};
use indexmap::IndexMap;
use num_bigint::BigInt;
use num_traits::ToPrimitive;

/// Entier sans limite (hors de `i64`).
#[repr(C)]
struct ObjGrand {
    compte: AtomicUsize,
    n: BigInt,
}

/// Liste : chacun de ses éléments lui appartient (une référence chacun).
///
/// Un programme compilé n'a qu'un fil : les éléments se lisent et se
/// modifient sans verrou. Une liste peut se contenir elle-même ; elle reste
/// alors en mémoire (comptage de références seul, voir COMPILATION.md).
#[repr(C)]
pub struct ObjListe {
    compte: AtomicUsize,
    elements: UnsafeCell<Vec<Valeur>>,
}

impl ObjListe {
    /// Éléments (empruntés).
    ///
    /// # Safety
    /// Aucune modification de la liste pendant l'emprunt.
    pub unsafe fn elements(&self) -> &Vec<Valeur> {
        &*self.elements.get()
    }

    /// Éléments, à modifier : les valeurs retirées sont à relâcher, les
    /// valeurs ajoutées à retenir.
    ///
    /// # Safety
    /// Aucun autre emprunt des éléments pendant celui-ci.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn elements_mut(&self) -> &mut Vec<Valeur> {
        &mut *self.elements.get()
    }

    /// Identité de la liste (son adresse).
    pub fn adresse(&self) -> usize {
        self as *const ObjListe as usize
    }
}

impl std::fmt::Debug for ObjListe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "liste@{:#x}", self.adresse())
    }
}

/// Dictionnaire : clés (le texte affiché de la clé donnée, comme dans
/// l'interpréteur) dans l'ordre d'insertion ; chaque valeur lui appartient.
/// Comme une liste, il se lit et se modifie sans verrou, et peut se contenir.
#[repr(C)]
pub struct ObjDict {
    compte: AtomicUsize,
    entrees: UnsafeCell<IndexMap<String, Valeur>>,
}

impl ObjDict {
    /// Entrées (empruntées).
    ///
    /// # Safety
    /// Aucune modification du dictionnaire pendant l'emprunt.
    pub unsafe fn entrees(&self) -> &IndexMap<String, Valeur> {
        &*self.entrees.get()
    }

    /// Entrées, à modifier : les valeurs retirées sont à relâcher, les
    /// valeurs ajoutées à retenir.
    ///
    /// # Safety
    /// Aucun autre emprunt des entrées pendant celui-ci.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn entrees_mut(&self) -> &mut IndexMap<String, Valeur> {
        &mut *self.entrees.get()
    }

    /// Pose `cle` (déjà en texte) : prend la référence de `valeur`, relâche
    /// l'ancienne. Une clé déjà là garde sa place.
    ///
    /// # Safety
    /// Une valeur valide, dont la référence est donnée.
    pub unsafe fn poser(&self, cle: String, valeur: Valeur) {
        if let Some(ancienne) = self.entrees_mut().insert(cle, valeur) {
            relacher(ancienne);
        }
    }

    /// Identité du dictionnaire (son adresse).
    pub fn adresse(&self) -> usize {
        self as *const ObjDict as usize
    }
}

impl std::fmt::Debug for ObjDict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "dict@{:#x}", self.adresse())
    }
}

/// Nouveau dictionnaire (compte : 1), qui prend les références des valeurs.
pub fn dict(entrees: IndexMap<String, Valeur>) -> Valeur {
    let o = Box::new(ObjDict { compte: AtomicUsize::new(1), entrees: UnsafeCell::new(entrees) });
    Valeur { etiquette: etiquette::DICT, charge: Box::into_raw(o) as u64 }
}

/// # Safety
/// `charge` doit être l'adresse d'un dictionnaire vivant.
pub unsafe fn lire_dict<'a>(charge: u64) -> &'a ObjDict {
    &*(charge as *const ObjDict)
}

/// Nouvelle liste (compte : 1), qui prend les références de `elements`.
pub fn liste(elements: Vec<Valeur>) -> Valeur {
    let o = Box::new(ObjListe { compte: AtomicUsize::new(1), elements: UnsafeCell::new(elements) });
    Valeur { etiquette: etiquette::LISTE, charge: Box::into_raw(o) as u64 }
}

/// # Safety
/// `charge` doit être l'adresse d'une liste vivante.
pub unsafe fn lire_liste<'a>(charge: u64) -> &'a ObjListe {
    &*(charge as *const ObjListe)
}

/// Copies des valeurs, chacune retenue.
///
/// # Safety
/// Des valeurs valides.
pub unsafe fn copies(valeurs: &[Valeur]) -> Vec<Valeur> {
    for v in valeurs {
        retenir(*v);
    }
    valeurs.to_vec()
}

const TAILLE_EN_TETE: usize = std::mem::size_of::<EnTeteTexte>();

fn disposition_texte(longueur: usize) -> Layout {
    match Layout::from_size_align(TAILLE_EN_TETE + longueur, 8) {
        Ok(l) => l,
        Err(_) => handle_alloc_error(Layout::new::<EnTeteTexte>()),
    }
}

/// Nouveau texte (compte : 1).
pub fn texte(s: &str) -> Valeur {
    let disposition = disposition_texte(s.len());
    // SAFETY : la zone allouée a la taille de l'en-tête plus celle du texte.
    unsafe {
        let p = alloc(disposition);
        if p.is_null() {
            handle_alloc_error(disposition);
        }
        p.cast::<EnTeteTexte>().write(EnTeteTexte { compte: 1, longueur: s.len() });
        std::ptr::copy_nonoverlapping(s.as_ptr(), p.add(TAILLE_EN_TETE), s.len());
        Valeur { etiquette: etiquette::TEXTE, charge: p as u64 }
    }
}

/// Texte d'un objet texte (vivant tant que la valeur l'est).
///
/// # Safety
/// `charge` doit être l'adresse d'un texte vivant (constante ou alloué ici).
pub unsafe fn lire_texte<'a>(charge: u64) -> &'a str {
    let t = charge as *const EnTeteTexte;
    let octets = std::slice::from_raw_parts((t as *const u8).add(TAILLE_EN_TETE), (*t).longueur);
    // Les textes viennent de chaînes Rust ou du compilateur : UTF-8 valide.
    std::str::from_utf8_unchecked(octets)
}

/// Entier : `ENTIER` s'il tient dans 64 bits, sinon un objet `GRAND`.
pub fn grand(n: BigInt) -> Valeur {
    match n.to_i64() {
        Some(i) => Valeur { etiquette: etiquette::ENTIER, charge: i as u64 },
        None => {
            let o = Box::new(ObjGrand { compte: AtomicUsize::new(1), n });
            Valeur { etiquette: etiquette::GRAND, charge: Box::into_raw(o) as u64 }
        }
    }
}

/// # Safety
/// `charge` doit être l'adresse d'un entier sans limite vivant.
pub unsafe fn lire_grand<'a>(charge: u64) -> &'a BigInt {
    &(*(charge as *const ObjGrand)).n
}

fn est_objet(v: Valeur) -> bool {
    v.etiquette >= etiquette::PREMIER_OBJET && v.charge != 0
}

/// # Safety
/// `v` doit être une valeur valide.
unsafe fn compte<'a>(v: Valeur) -> &'a AtomicUsize {
    &*(v.charge as *const AtomicUsize)
}

/// Ajoute une référence.
///
/// # Safety
/// `v` doit être une valeur valide.
pub unsafe fn retenir(v: Valeur) {
    if !est_objet(v) {
        return;
    }
    let c = compte(v);
    if c.load(Ordering::Relaxed) & IMMORTEL != 0 {
        return;
    }
    c.fetch_add(1, Ordering::Relaxed);
}

/// Retire une référence, libère l'objet à la dernière.
///
/// # Safety
/// `v` doit être une valeur valide dont l'appelant possède une référence.
pub unsafe fn relacher(v: Valeur) {
    if !est_objet(v) {
        return;
    }
    let c = compte(v);
    if c.load(Ordering::Relaxed) & IMMORTEL != 0 {
        return;
    }
    if c.fetch_sub(1, Ordering::Release) != 1 {
        return;
    }
    fence(Ordering::Acquire);
    if !est_conteneur(v) {
        liberer(v);
        return;
    }
    // Une liste (ou un dictionnaire) libérée relâche son contenu sans
    // récursion : une liste imbriquée très profondément ne fait pas déborder
    // la pile.
    let mut a_relacher = prendre_contenu(v);
    while let Some(e) = a_relacher.pop() {
        if !dernier_relachement(e) {
            continue;
        }
        if est_conteneur(e) {
            a_relacher.append(&mut prendre_contenu(e));
        } else {
            liberer(e);
        }
    }
}

fn est_conteneur(v: Valeur) -> bool {
    matches!(v.etiquette, etiquette::LISTE | etiquette::DICT)
}

/// Retire une référence ; vrai si c'était la dernière (l'objet est à libérer).
unsafe fn dernier_relachement(v: Valeur) -> bool {
    if !est_objet(v) {
        return false;
    }
    let c = compte(v);
    if c.load(Ordering::Relaxed) & IMMORTEL != 0 || c.fetch_sub(1, Ordering::Release) != 1 {
        return false;
    }
    fence(Ordering::Acquire);
    true
}

/// Libère une liste ou un dictionnaire sans référence et rend son contenu
/// (à relâcher).
unsafe fn prendre_contenu(v: Valeur) -> Vec<Valeur> {
    if v.etiquette == etiquette::DICT {
        let o = Box::from_raw(v.charge as *mut ObjDict);
        return o.entrees.into_inner().into_values().collect();
    }
    let o = Box::from_raw(v.charge as *mut ObjListe);
    o.elements.into_inner()
}

/// Libère un objet qui n'est ni une liste ni un dictionnaire et n'a plus de
/// référence.
unsafe fn liberer(v: Valeur) {
    match v.etiquette {
        etiquette::TEXTE => {
            let t = v.charge as *mut EnTeteTexte;
            dealloc(t.cast(), disposition_texte((*t).longueur));
        }
        etiquette::GRAND => drop(Box::from_raw(v.charge as *mut ObjGrand)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_compte() {
        let v = texte("héllo");
        unsafe {
            assert_eq!(lire_texte(v.charge), "héllo");
            retenir(v);
            relacher(v);
            assert_eq!(lire_texte(v.charge), "héllo");
            relacher(v);
        }
    }

    #[test]
    fn constante_immortelle() {
        #[repr(C)]
        struct Constante {
            t: EnTeteTexte,
            o: [u8; 3],
        }
        static C: Constante = Constante { t: EnTeteTexte { compte: IMMORTEL, longueur: 3 }, o: *b"abc" };
        let v = Valeur { etiquette: etiquette::TEXTE, charge: &C as *const Constante as u64 };
        unsafe {
            retenir(v);
            relacher(v);
            relacher(v);
            assert_eq!(lire_texte(v.charge), "abc");
        }
    }

    #[test]
    fn liste_profonde_liberee_sans_recursion() {
        // Un million de niveaux : une libération récursive déborderait la pile.
        let mut v = liste(vec![texte("fond")]);
        for _ in 0..1_000_000 {
            v = liste(vec![v, grand(BigInt::from(i64::MAX) * 2)]);
        }
        unsafe { relacher(v) };
    }

    #[test]
    fn dict_profond_libere_sans_recursion() {
        // Dictionnaires et listes alternés, un million de niveaux.
        let mut v = dict(IndexMap::from([("fond".to_string(), texte("x"))]));
        for i in 0..1_000_000 {
            v = if i % 2 == 0 { liste(vec![v]) } else { dict(IndexMap::from([("k".to_string(), v)])) };
        }
        unsafe { relacher(v) };
    }

    #[test]
    fn dict_remplace_et_relache() {
        let t = texte("ancienne");
        let d = dict(IndexMap::new());
        unsafe {
            let o = lire_dict(d.charge);
            retenir(t);
            o.poser("a".into(), t);
            o.poser("b".into(), texte("b"));
            o.poser("a".into(), texte("nouvelle"));
            // La clé remplacée garde sa place ; l'ancienne valeur est relâchée.
            let cles: Vec<&String> = o.entrees().keys().collect();
            assert_eq!(cles, ["a", "b"]);
            assert_eq!(lire_texte(o.entrees()["a"].charge), "nouvelle");
            assert_eq!(lire_texte(t.charge), "ancienne");
            relacher(t);
            relacher(d);
        }
    }

    #[test]
    fn liste_partagee() {
        let t = texte("x");
        let l = liste(vec![t]);
        unsafe {
            retenir(t);
            relacher(l);
            assert_eq!(lire_texte(t.charge), "x");
            relacher(t);
        }
    }

    #[test]
    fn grand_ou_entier() {
        assert_eq!(grand(BigInt::from(5)).etiquette, etiquette::ENTIER);
        let g = grand(BigInt::from(i64::MAX) * 4);
        assert_eq!(g.etiquette, etiquette::GRAND);
        unsafe {
            assert_eq!(lire_grand(g.charge).to_string(), "36893488147419103228");
            relacher(g);
        }
    }
}
