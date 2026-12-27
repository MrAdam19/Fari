//! Objets comptés par références : textes, entiers sans limite, listes,
//! dictionnaires et fonctions.
//!
//! Le premier mot d'un objet est son compte de références. Un compte qui a le
//! bit [`IMMORTEL`] est celui d'une constante du code généré (en lecture
//! seule) : on n'y touche jamais.

use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::cell::{Cell, UnsafeCell};
use std::sync::atomic::{fence, AtomicUsize, Ordering};

use fari_abi::{etiquette, EnTeteTexte, Valeur, IMMORTEL};
use fari_commun::types_liste::{TypeConteneur, TypeDict, TypeListe, CODE_MARQUE};
use std::borrow::Cow;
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
    /// Type de la liste (`liste[entier]`, `liste[liste[entier]]`…) : 0 sans
    /// type, sinon le code de [`TypeListe`] ; [`CODE_MARQUE`] : liste que
    /// l'expression en cours vient de créer, qui prendra le type de sa place
    /// en y arrivant (ou redeviendra sans type). Un type posé ne change plus ;
    /// chaque élément ajouté est vérifié (voir `listes`).
    code: Cell<u8>,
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

    /// Type de la liste (`None` : sans type, ou marquée).
    pub fn type_liste(&self) -> Option<TypeListe> {
        TypeListe::de_code(self.code.get())
    }

    /// Annotation de la liste : « liste » ou « liste[entier] »…
    pub fn annotation(&self) -> Cow<'static, str> {
        self.type_liste().map_or(Cow::Borrowed("liste"), TypeListe::annotation)
    }

    /// Liste que l'expression en cours vient de créer, pas encore arrivée
    /// à sa place ?
    pub fn marquee(&self) -> bool {
        self.code.get() == CODE_MARQUE
    }

    /// Sans type et marquée seulement si rien d'autre ne la tient : une liste
    /// qui vient de naître.
    pub fn marquer(&self) {
        if self.code.get() == 0 && self.compte.load(Ordering::Relaxed) == 1 {
            self.code.set(CODE_MARQUE);
        }
    }

    /// Sans type (et pas marquée) ?
    pub(crate) fn sans_type(&self) -> bool {
        self.code.get() == 0
    }

    /// Marque une liste neuve d'une copie profonde, quel que soit son
    /// compte (une copie peut se contenir).
    pub(crate) fn marquer_copie(&self) {
        self.code.set(CODE_MARQUE);
    }

    /// Enlève la marque : la liste est arrivée à une place sans type.
    pub(crate) fn effacer(&self) {
        self.code.set(0);
    }

    /// Fixe le type d'une liste marquée qui arrive à sa place.
    pub(crate) fn typer(&self, t: TypeListe) {
        self.code.set(t.code());
    }

    /// Compte de références à la création ? (une liste neuve : 1)
    pub(crate) fn seule(&self) -> bool {
        self.compte.load(Ordering::Relaxed) == 1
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
    /// Type du dictionnaire (`dict[texte, entier]`…) : 0 sans type, sinon le
    /// code de [`TypeDict`] ; [`CODE_MARQUE`] : dictionnaire que
    /// l'expression en cours vient de créer, comme pour une liste.
    code: Cell<u8>,
    /// Pendant la construction d'un littéral ou d'une compréhension qui va à
    /// une place typée : la première clé qui n'était pas un texte (son type
    /// et son affichage).
    cle_refusee: Cell<Option<Box<(String, String)>>>,
}

impl ObjDict {
    /// Type du dictionnaire (`None` : sans type, ou marqué).
    pub fn type_dict(&self) -> Option<TypeDict> {
        TypeDict::de_code(self.code.get())
    }

    /// Annotation du dictionnaire : « dict » ou « dict[texte, entier] »…
    pub fn annotation(&self) -> Cow<'static, str> {
        self.type_dict().map_or(Cow::Borrowed("dict"), TypeDict::annotation)
    }

    /// Dictionnaire que l'expression en cours vient de créer, pas encore
    /// arrivé à sa place ?
    pub fn marque(&self) -> bool {
        self.code.get() == CODE_MARQUE
    }

    /// Marque un dictionnaire sans type que rien d'autre ne tient (il vient
    /// de naître) ; vrai s'il l'est.
    pub fn marquer(&self) -> bool {
        let neuf = self.code.get() == 0 && self.compte.load(Ordering::Relaxed) == 1;
        if neuf {
            self.code.set(CODE_MARQUE);
        }
        neuf
    }

    /// Enlève la marque : le dictionnaire est arrivé à une place sans type.
    pub(crate) fn effacer(&self) {
        self.code.set(0);
        self.cle_refusee.set(None);
    }

    /// Fixe le type d'un dictionnaire marqué qui arrive à sa place.
    pub(crate) fn typer(&self, t: TypeDict) {
        self.code.set(t.code());
    }

    /// Note la première clé qui n'est pas un texte.
    pub(crate) fn refuser_cle(&self, recu: String, cle: String) {
        let deja = self.cle_refusee.take();
        self.cle_refusee.set(deja.or_else(|| Some(Box::new((recu, cle)))));
    }

    /// Première clé refusée (oubliée ensuite : le dictionnaire ne sert à
    /// rien d'autre).
    pub(crate) fn cle_refusee(&self) -> Option<Box<(String, String)>> {
        self.cle_refusee.take()
    }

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

/// Fonction employée comme valeur : sa porte d'entrée (code généré), son
/// nom et ses copies des variables visibles à sa création (une référence
/// chacune). Deux fonctions ne sont égales que si c'est le même objet,
/// comme dans l'interpréteur.
#[repr(C)]
pub struct ObjFonction {
    compte: AtomicUsize,
    /// Adresse de sa `fari_abi::Porte`.
    pub code: usize,
    /// Nom (texte constant du code généré) : « <lambda> » ou le sien.
    nom: u64,
    pub nb_params: usize,
    pub captures: Vec<Valeur>,
    /// Paramètres annotés `liste[T]` ou `dict[texte, V]` (texte constant du
    /// code généré), 0 s'il n'y en a pas : pour chaque paramètre,
    /// « code:nom » (le code de son [`TypeConteneur`] en décimal, 0 :
    /// aucun), séparés par « \0 ».
    listes: u64,
}

impl ObjFonction {
    /// Nom, pour les messages (« '<lambda>' : trop d'arguments… »).
    pub fn nom(&self) -> &str {
        // SAFETY : un texte constant du code généré, jamais libéré.
        unsafe { lire_texte(self.nom) }
    }

    /// Type et nom du paramètre numéro `i` (à partir de 0) s'il est annoté
    /// `liste[T]` ou `dict[texte, V]`.
    pub fn parametre_type(&self, i: usize) -> Option<(TypeConteneur, &str)> {
        if self.listes == 0 {
            return None;
        }
        // SAFETY : un texte constant du code généré, jamais libéré.
        let p = unsafe { lire_texte(self.listes) }.split('\0').nth(i)?;
        let (code, nom) = p.split_once(':')?;
        Some((TypeConteneur::de_code(code.parse().ok()?)?, nom))
    }

    /// Identité de la fonction (son adresse).
    pub fn adresse(&self) -> usize {
        self as *const ObjFonction as usize
    }
}

impl std::fmt::Debug for ObjFonction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fonction {}@{:#x}", self.nom(), self.adresse())
    }
}

/// Nouvelle fonction (compte : 1), qui prend les références de `captures`.
/// `nom` : adresse d'un texte constant ; `listes` : celle du texte des
/// paramètres typés (voir [`ObjFonction::parametre_type`]), ou 0.
pub fn fonction(code: usize, nom: u64, nb_params: usize, captures: Vec<Valeur>, listes: u64) -> Valeur {
    let o = Box::new(ObjFonction { compte: AtomicUsize::new(1), code, nom, nb_params, captures, listes });
    Valeur { etiquette: etiquette::FONCTION, charge: Box::into_raw(o) as u64 }
}

/// # Safety
/// `charge` doit être l'adresse d'une fonction vivante.
pub unsafe fn lire_fonction<'a>(charge: u64) -> &'a ObjFonction {
    &*(charge as *const ObjFonction)
}

/// Nouveau dictionnaire sans type (compte : 1), qui prend les références des
/// valeurs.
pub fn dict(entrees: IndexMap<String, Valeur>) -> Valeur {
    dict_type(entrees, None)
}

/// Nouveau dictionnaire (compte : 1) de type `t` (`None` : sans type), dont
/// les valeurs sont déjà vérifiées.
pub fn dict_type(entrees: IndexMap<String, Valeur>, t: Option<TypeDict>) -> Valeur {
    let o = Box::new(ObjDict {
        compte: AtomicUsize::new(1),
        entrees: UnsafeCell::new(entrees),
        code: Cell::new(t.map_or(0, TypeDict::code)),
        cle_refusee: Cell::new(None),
    });
    Valeur { etiquette: etiquette::DICT, charge: Box::into_raw(o) as u64 }
}

/// # Safety
/// `charge` doit être l'adresse d'un dictionnaire vivant.
pub unsafe fn lire_dict<'a>(charge: u64) -> &'a ObjDict {
    &*(charge as *const ObjDict)
}

/// Nouvelle liste sans type (compte : 1), qui prend les références de
/// `elements`.
pub fn liste(elements: Vec<Valeur>) -> Valeur {
    liste_typee(elements, None)
}

/// Nouvelle liste (compte : 1) de type `t` (`None` : sans type), dont les
/// éléments sont déjà vérifiés.
pub fn liste_typee(elements: Vec<Valeur>, t: Option<TypeListe>) -> Valeur {
    let o = Box::new(ObjListe {
        compte: AtomicUsize::new(1),
        elements: UnsafeCell::new(elements),
        code: Cell::new(t.map_or(0, TypeListe::code)),
    });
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

/// Objet qui garde d'autres valeurs (libérées avec lui, sans récursion).
fn est_conteneur(v: Valeur) -> bool {
    matches!(v.etiquette, etiquette::LISTE | etiquette::DICT | etiquette::FONCTION)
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

/// Libère une liste, un dictionnaire ou une fonction sans référence et rend
/// son contenu (à relâcher).
unsafe fn prendre_contenu(v: Valeur) -> Vec<Valeur> {
    if v.etiquette == etiquette::DICT {
        let o = Box::from_raw(v.charge as *mut ObjDict);
        return o.entrees.into_inner().into_values().collect();
    }
    if v.etiquette == etiquette::FONCTION {
        return Box::from_raw(v.charge as *mut ObjFonction).captures;
    }
    let o = Box::from_raw(v.charge as *mut ObjListe);
    o.elements.into_inner()
}

/// Libère un objet qui n'est pas un conteneur et n'a plus de référence.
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
