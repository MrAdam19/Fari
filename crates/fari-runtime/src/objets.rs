//! Objets comptés par références : textes et entiers sans limite.
//!
//! Le premier mot d'un objet est son compte de références. Un compte qui a le
//! bit [`IMMORTEL`] est celui d'une constante du code généré (en lecture
//! seule) : on n'y touche jamais.

use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::sync::atomic::{fence, AtomicUsize, Ordering};

use fari_abi::{etiquette, EnTeteTexte, Valeur, IMMORTEL};
use num_bigint::BigInt;
use num_traits::ToPrimitive;

/// Entier sans limite (hors de `i64`).
#[repr(C)]
struct ObjGrand {
    compte: AtomicUsize,
    n: BigInt,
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
