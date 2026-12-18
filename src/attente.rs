//! Détection des interblocages entre fils et cellules.
//!
//! `modifier()` tient le verrou de sa cellule pendant l'appel de la fonction.
//! Si cette fonction attend un fil qui veut la même cellule (ou une chaîne de
//! fils et de cellules qui revient au premier), personne ne peut plus avancer.
//!
//! Le registre note qui tient quelle cellule dans `modifier()`, et ce que
//! chaque fil attend (une cellule ou un autre fil). Avant de se mettre à
//! attendre, un fil suit la chaîne : si elle revient à lui, l'attente ne
//! finirait jamais, et il reçoit une erreur à la place.
//!
//! Chaque arête est ajoutée sous le verrou du registre, et un fil note la
//! cellule qu'il tient avant toute attente de sa part : le fil qui ferme un
//! cycle le voit donc toujours.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, TryLockError};
use std::thread::{self, ThreadId};

use crate::error::FariError;
use crate::value::{Value, Verrou};

#[derive(Clone, Copy)]
enum Attente {
    Cellule(usize),
    Fil(ThreadId),
}

#[derive(Default)]
struct Registre {
    /// Cellule → fil qui la tient dans `modifier()`.
    tenues: HashMap<usize, ThreadId>,
    /// Fil → ce qu'il attend en ce moment.
    attentes: HashMap<ThreadId, Attente>,
}

fn registre() -> MutexGuard<'static, Registre> {
    static R: OnceLock<Mutex<Registre>> = OnceLock::new();
    R.get_or_init(Default::default).verrou()
}

fn id_cellule(cell: &Arc<Mutex<Value>>) -> usize {
    Arc::as_ptr(cell) as usize
}

/// Vrai si attendre `depart` reviendrait à attendre `moi`.
fn ferme_un_cycle(r: &Registre, depart: Attente, moi: ThreadId) -> bool {
    let mut cur = depart;
    // Chaque pas passe par un fil différent : la chaîne est bornée.
    for _ in 0..=r.attentes.len() {
        let fil = match cur {
            Attente::Cellule(id) => match r.tenues.get(&id) {
                Some(&t) => t,
                None => return false,
            },
            Attente::Fil(t) => t,
        };
        if fil == moi { return true; }
        match r.attentes.get(&fil) {
            Some(&a) => cur = a,
            None => return false,
        }
    }
    false
}

/// Attente enregistrée ; retirée du registre à la fin de la garde.
struct GardeAttente(ThreadId);

impl GardeAttente {
    fn new(quoi: Attente) -> Option<Self> {
        let moi = thread::current().id();
        let mut r = registre();
        if ferme_un_cycle(&r, quoi, moi) { return None; }
        r.attentes.insert(moi, quoi);
        Some(GardeAttente(moi))
    }
}

impl Drop for GardeAttente {
    fn drop(&mut self) {
        registre().attentes.remove(&self.0);
    }
}

/// Verrouille une cellule, ou renvoie `None` si l'attente ne finirait jamais.
pub fn verrouiller_cellule(cell: &Arc<Mutex<Value>>) -> Option<MutexGuard<'_, Value>> {
    match cell.try_lock() {
        Ok(g) => return Some(g),
        Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => {}
    }
    let _attente = GardeAttente::new(Attente::Cellule(id_cellule(cell)))?;
    Some(cell.verrou())
}

/// Verrouille une cellule pour l'afficher, ou renvoie `None` si celui qui la
/// tient dans `modifier()` attend (directement ou par d'autres) le fil
/// courant. L'affichage ne s'inscrit pas comme une attente : il réessaie, si
/// bien que le fil qui tient la cellule peut toujours se mettre à l'attendre,
/// et l'issue ne dépend pas de l'ordre des fils (sinon, c'est `attendre_fil`
/// qui échouerait quand l'affichage s'est inscrit le premier).
pub fn verrouiller_cellule_pour_afficher(cell: &Arc<Mutex<Value>>) -> Option<MutexGuard<'_, Value>> {
    let moi = thread::current().id();
    let id = id_cellule(cell);
    loop {
        match cell.try_lock() {
            Ok(g) => return Some(g),
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => {}
        }
        if ferme_un_cycle(&registre(), Attente::Cellule(id), moi) {
            return None;
        }
        thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// Marque la cellule comme tenue par ce fil dans `modifier()`, jusqu'à la fin
/// de la garde. À créer juste après avoir pris le verrou, à lâcher avant lui.
pub struct GardeTenue(usize);

impl GardeTenue {
    pub fn new(cell: &Arc<Mutex<Value>>) -> Self {
        let id = id_cellule(cell);
        registre().tenues.insert(id, thread::current().id());
        GardeTenue(id)
    }
}

impl Drop for GardeTenue {
    fn drop(&mut self) {
        let moi = thread::current().id();
        let mut r = registre();
        if r.tenues.get(&self.0) == Some(&moi) { r.tenues.remove(&self.0); }
    }
}

/// Joint un fil, ou renvoie une erreur si ce fil attend (directement ou par
/// d'autres) une cellule que tient le fil courant. Le fil reste alors joignable.
pub fn joindre_fil<T>(
    h: &Mutex<Option<thread::JoinHandle<T>>>,
) -> Result<thread::Result<T>, FariError> {
    let cible = h.verrou().as_ref().map(|jh| jh.thread().id())
        .ok_or_else(|| FariError::new("attendre: ce fil a déjà été attendu."))?;
    let _attente = GardeAttente::new(Attente::Fil(cible)).ok_or_else(|| FariError::new(
        "attendre: interblocage — ce fil attend une cellule que tu tiens dans modifier() ; \
         attends-le après modifier().",
    ))?;
    let jh = h.verrou().take()
        .ok_or_else(|| FariError::new("attendre: ce fil a déjà été attendu."))?;
    Ok(jh.join())
}
