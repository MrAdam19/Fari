//! Services appelés par le code généré (table dans l'ordre de
//! `fari_abi::Service`). Les valeurs arrivent en deux mots (étiquette,
//! charge) ; une erreur est rangée dans le contexte.

use std::io::Write;
use std::sync::OnceLock;

use fari_abi::{erreur as code_erreur, verification, Contexte, Valeur};
use fari_commun::types_liste::TypeConteneur;

use crate::dicts;
use crate::entiers;
use crate::fonctionnelles;
use crate::listes::{self, Endroit};
use crate::messages::{self, Chemin, Lieu, OuElement};
use crate::objets;
use crate::operations;
use crate::predefinies;
use crate::valeur::{self, vue, V};

/// Erreur en cours d'un programme.
#[derive(Debug)]
pub struct Erreur {
    pub message: String,
    pub ligne: Option<u64>,
    /// Suggestion (« Vouliez-vous dire… ? »), affichée sous le message ;
    /// `si damno e` ne reçoit que le message, comme dans l'interpréteur.
    pub indice: Option<String>,
}

static FICHIER: OnceLock<String> = OnceLock::new();

/// Nom du fichier source du programme (donné par `initialiser`).
pub fn fichier() -> Option<&'static str> {
    FICHIER.get().map(|f| f.split('\0').next().unwrap_or(f))
}

/// Fichier (le programme ou l'un de ses modules) et ligne d'un numéro de
/// ligne (voir [`fari_abi::BITS_LIGNE`]).
pub fn fichier_et_ligne(ligne: Option<u64>) -> (Option<&'static str>, Option<u64>) {
    let Some(l) = ligne else { return (fichier(), None) };
    let k = (l >> fari_abi::BITS_LIGNE) as usize;
    let f = FICHIER.get().and_then(|t| t.split('\0').nth(k)).or_else(fichier);
    (f, Some(l & ((1 << fari_abi::BITS_LIGNE) - 1)))
}

fn val(etiquette: u64, charge: u64) -> Valeur {
    Valeur { etiquette, charge }
}

/// Range une erreur dans le contexte.
///
/// # Safety
/// `ctx` doit être le contexte du programme.
pub unsafe fn lever(ctx: *mut Contexte, message: String) {
    lever_avec_indice(ctx, message, None);
}

/// Range une erreur et sa suggestion dans le contexte.
///
/// # Safety
/// `ctx` doit être le contexte du programme.
pub unsafe fn lever_avec_indice(ctx: *mut Contexte, message: String, indice: Option<String>) {
    let ancienne = (*ctx).erreur;
    if ancienne != 0 {
        drop(Box::from_raw(ancienne as *mut Erreur));
    }
    (*ctx).erreur = Box::into_raw(Box::new(Erreur { message, ligne: None, indice })) as usize;
}

/// Range une erreur située à la ligne `ligne` (`FariError::at`).
///
/// # Safety
/// `ctx` doit être le contexte du programme.
pub unsafe fn lever_a_la_ligne(ctx: *mut Contexte, message: String, ligne: usize) {
    lever(ctx, message);
    ligne_erreur(ctx, ligne as u64);
}

/// Range l'échec d'une méthode ou d'une prédéfinie.
unsafe fn lever_echec(ctx: *mut Contexte, e: listes::Echec) {
    lever_avec_indice(ctx, e.message, e.indice);
    if let Some(l) = e.ligne {
        ligne_erreur(ctx, l as u64);
    }
}

/// Retire l'erreur en cours du contexte.
///
/// # Safety
/// `ctx` doit être le contexte du programme.
pub unsafe fn prendre_erreur(ctx: *mut Contexte) -> Option<Erreur> {
    let e = (*ctx).erreur;
    if e == 0 {
        return None;
    }
    (*ctx).erreur = 0;
    Some(*Box::from_raw(e as *mut Erreur))
}

unsafe fn texte_constant<'a>(adresse: u64) -> &'a str {
    objets::lire_texte(adresse)
}

/// Rend le résultat d'une opération : la valeur, ou nul et l'erreur.
unsafe fn rendre(ctx: *mut Contexte, r: Result<Valeur, String>) -> Valeur {
    match r {
        Ok(v) => v,
        Err(m) => {
            lever(ctx, m);
            valeur::NUL
        }
    }
}

// ─── Services ─────────────────────────────────────────────────────────────

unsafe extern "C" fn retenir(e: u64, c: u64) {
    objets::retenir(val(e, c));
}

unsafe extern "C" fn relacher(e: u64, c: u64) {
    objets::relacher(val(e, c));
}

/// Sortie fermée par le lecteur (`programme | head`). Sous Windows, selon le
/// tuyau, l'erreur est ERROR_NO_DATA (232, que Rust range parmi les tuyaux
/// rompus) ou ERROR_PIPE_NOT_CONNECTED (233). Comme l'interpréteur.
fn tuyau_rompu(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::BrokenPipe || (cfg!(windows) && e.raw_os_error() == Some(233))
}

/// `ecrire_ligne` de l'interpréteur : un tuyau fermé est une erreur.
unsafe extern "C" fn afficher(ctx: *mut Contexte, e: u64, c: u64) {
    let s = vue(val(e, c)).afficher();
    let mut sortie = std::io::stdout().lock();
    if let Err(err) = writeln!(sortie, "{s}") {
        if tuyau_rompu(&err) {
            lever(ctx, messages::SORTIE_FERMEE.to_string());
        }
    }
}

unsafe extern "C" fn en_texte(sortie: *mut Valeur, _ctx: *mut Contexte, e: u64, c: u64) {
    let v = match vue(val(e, c)) {
        V::Texte(_) => {
            let v = val(e, c);
            objets::retenir(v);
            v
        }
        autre => objets::texte(&autre.afficher()),
    };
    sortie.write(v);
}

unsafe extern "C" fn operation(sortie: *mut Valeur, ctx: *mut Contexte, op: u64, ae: u64, ac: u64, be: u64, bc: u64) {
    let r = match operations::Op::depuis_code(op) {
        Some(op) => operations::operer(op, vue(val(ae, ac)), vue(val(be, bc))),
        None => Err(format!("opération inconnue ({op})")),
    };
    sortie.write(rendre(ctx, r));
}

unsafe extern "C" fn comparer(ctx: *mut Contexte, op: u64, ae: u64, ac: u64, be: u64, bc: u64) -> u64 {
    match operations::comparer(op, vue(val(ae, ac)), vue(val(be, bc))) {
        Ok(b) => b as u64,
        Err(m) => {
            lever(ctx, m);
            0
        }
    }
}

/// `si damno e` : le message de l'erreur en cours (sans ligne ni
/// suggestion), qui est libérée.
unsafe extern "C" fn prendre_erreur_service(sortie: *mut Valeur, ctx: *mut Contexte) {
    let message = prendre_erreur(ctx).map(|e| e.message).unwrap_or_default();
    sortie.write(objets::texte(&message));
}

/// Libère une erreur mise de côté par le code généré.
unsafe extern "C" fn oublier_erreur(erreur: u64) {
    if erreur != 0 {
        drop(Box::from_raw(erreur as *mut Erreur));
    }
}

unsafe extern "C" fn contient(ctx: *mut Contexte, nier: u64, ee: u64, ec: u64, ce: u64, cc: u64) -> u64 {
    match listes::contient(val(ee, ec), val(ce, cc), nier != 0) {
        Ok(b) => (b != (nier != 0)) as u64,
        Err(m) => {
            lever(ctx, m);
            0
        }
    }
}

unsafe extern "C" fn oppose(sortie: *mut Valeur, ctx: *mut Contexte, e: u64, c: u64) {
    sortie.write(rendre(ctx, operations::oppose(vue(val(e, c)))));
}

unsafe extern "C" fn verite(e: u64, c: u64) -> u64 {
    vue(val(e, c)).vrai() as u64
}

unsafe extern "C" fn grand_litteral(sortie: *mut Valeur, ctx: *mut Contexte, texte: u64) {
    let s = texte_constant(texte);
    let v = match s.parse::<num_bigint::BigInt>() {
        Ok(n) => objets::grand(n),
        Err(_) => {
            lever(ctx, format!("Nombre invalide : « {s} »"));
            valeur::NUL
        }
    };
    sortie.write(v);
}

/// Noms d'une vérification : « nom1\0nom2 ».
unsafe fn lieu<'a>(code: u64, noms: u64) -> Lieu<'a> {
    let noms = texte_constant(noms);
    let (a, b) = noms.split_once('\0').unwrap_or((noms, ""));
    match code & !0xff {
        verification::PARAMETRE => Lieu::Parametre { fonction: a, parametre: b },
        verification::RETOUR => Lieu::Retour { fonction: a },
        verification::DEFAUT => Lieu::Defaut { fonction: a, parametre: b },
        _ => Lieu::Variable { nom: a },
    }
}

fn nom_attendu(attendu: u64) -> &'static str {
    match attendu {
        verification::ATTENDU_BOOL => "bool",
        verification::ATTENDU_ENTIER => "entier",
        verification::ATTENDU_REEL => "reel",
        _ => "texte",
    }
}

unsafe extern "C" fn deballer(ctx: *mut Contexte, code: u64, noms: u64, e: u64, c: u64) -> u64 {
    let attendu = code & 0xff;
    let v = vue(val(e, c));
    match (attendu, v) {
        (verification::ATTENDU_ENTIER, V::Entier(n)) => return n as u64,
        (verification::ATTENDU_REEL, V::Reel(x)) => return x.to_bits(),
        (verification::ATTENDU_BOOL, V::Bool(b)) => return b as u64,
        (verification::ATTENDU_TEXTE, V::Texte(_)) => return 0,
        (verification::ATTENDU_ENTIER, V::Grand(_)) => {
            lever(ctx, messages::entier_trop_grand(lieu(code, noms), &v.afficher()));
        }
        _ => lever(ctx, messages::mauvais_type(lieu(code, noms), nom_attendu(attendu), v.type_nom(), &v.afficher())),
    }
    0
}

/// `Interpreter::type_matches` pour les valeurs d'un programme compilé.
fn correspond(annotation: &str, v: V) -> bool {
    match annotation {
        "quelconque" | "any" => true,
        "nombre" => matches!(v, V::Entier(_) | V::Reel(_) | V::Grand(_)),
        _ => match TypeConteneur::de_annotation(annotation) {
            Some(TypeConteneur::Liste(t)) => matches!(v, V::Liste(l) if l.type_liste() == Some(t)),
            Some(TypeConteneur::Dict(t)) => matches!(v, V::Dict(d) if d.type_dict() == Some(t)),
            None => v.type_nom() == annotation,
        },
    }
}

unsafe extern "C" fn verifier(ctx: *mut Contexte, code: u64, noms: u64, annotation: u64, e: u64, c: u64) {
    let annotation = texte_constant(annotation);
    let v = vue(val(e, c));
    if !correspond(annotation, v) {
        // Un conteneur typé est nommé avec son type.
        lever(ctx, messages::mauvais_type(lieu(code, noms), annotation, &v.annotation(), &v.afficher()));
    }
}

/// Un conteneur marqué, du genre de `t`, y naît typé à l'endroit `lieu` ;
/// `None` : `v` n'en est pas un, elle ne change pas.
unsafe fn naitre(v: Valeur, t: TypeConteneur, lieu: Lieu) -> Option<Result<(), String>> {
    let ou = OuElement::Lieu(lieu);
    match (vue(v), t) {
        (V::Liste(l), TypeConteneur::Liste(t)) if l.marquee() => Some(listes::naitre(l, t, Endroit::new(ou, t), &Chemin::Racine)),
        (V::Dict(d), TypeConteneur::Dict(t)) if d.marque() => Some(dicts::naitre(d, t, ou)),
        _ => None,
    }
}

/// Valeur à un endroit annoté `liste[T]` ou `dict[texte, V]` (code et noms
/// comme pour [`verifier`], `type_conteneur` : le code du type) : un
/// conteneur marqué y naît typé ; toute autre valeur ne change pas
/// (`Verifier` la juge ensuite).
unsafe extern "C" fn naitre_liste(ctx: *mut Contexte, code: u64, noms: u64, type_conteneur: u64, e: u64, c: u64) {
    let Some(t) = TypeConteneur::de_code(type_conteneur as u16) else { return };
    if let Some(Err(m)) = naitre(val(e, c), t, lieu(code, noms)) {
        lever(ctx, m);
    }
}

/// Argument numéro `indice` d'une fonction appelée comme valeur : si son
/// paramètre est annoté `liste[T]` ou `dict[texte, V]`, un conteneur marqué
/// y naît typé ; sinon ses marques sont effacées.
unsafe extern "C" fn naitre_argument(ctx: *mut Contexte, fe: u64, fc: u64, indice: u64, e: u64, c: u64) {
    let v = val(e, c);
    let parametre = match vue(val(fe, fc)) {
        V::Fonction(f) => f.parametre_type(indice as usize).map(|(t, p)| (t, p, f.nom())),
        _ => None,
    };
    match parametre.and_then(|(t, parametre, fonction)| naitre(v, t, Lieu::Parametre { fonction, parametre })) {
        Some(Err(m)) => lever(ctx, m),
        Some(Ok(())) => {}
        None => listes::effacer(v),
    }
}

/// Marque un conteneur que l'expression vient de créer (voir
/// `Service::MarquerListe`).
unsafe extern "C" fn marquer_liste(e: u64, c: u64, profonde: u64) {
    let v = val(e, c);
    if profonde != 0 {
        listes::marquer_copie(v);
        return;
    }
    match vue(v) {
        V::Liste(l) => l.marquer(),
        V::Dict(d) => {
            d.marquer();
        }
        _ => {}
    }
}

/// Les listes marquées d'une valeur qui ne va pas à une place typée
/// redeviennent sans type.
unsafe extern "C" fn effacer_marques(e: u64, c: u64) {
    listes::effacer(val(e, c));
}

/// Contrôle des marques (réservé aux tests, voir `crate::controle`).
unsafe extern "C" fn controler_marques(ctx: *mut Contexte, adresse: u64, nb: u64, ligne: u64) {
    let racines: &[Valeur] = if nb == 0 { &[] } else { std::slice::from_raw_parts(adresse as *const Valeur, nb as usize) };
    if let Some(i) = crate::controle::valeur_marquee(racines, (*ctx).globales) {
        let quoi = if i < racines.len() { format!("la variable n° {}", i + 1) } else { "une variable globale".to_string() };
        eprintln!("Contrôle des marques : une liste marquée est accessible par {quoi} (ligne {ligne}).");
        std::process::exit(70);
    }
}

unsafe extern "C" fn lever_code(ctx: *mut Contexte, code: u64, a: u64, b: u64) {
    let (a, b) = (a as i64, b as i64);
    let detail = code >> 8;
    let message = match code & 0xff {
        code_erreur::DEPASSEMENT if detail == code_erreur::NEGATION => entiers::Erreur::DepassementNegation(a).message(),
        code_erreur::DEPASSEMENT => match entiers::Op::depuis_code(detail) {
            Some(op) => entiers::Erreur::Depassement(op, a, b).message(),
            None => format!("dépassement ({detail})"),
        },
        code_erreur::DIVISION_PAR_ZERO => entiers::Erreur::DivisionParZero.message(),
        code_erreur::DIVISION_ENTIERE_PAR_ZERO => entiers::Erreur::DivisionEntiereParZero.message(),
        code_erreur::MODULO_PAR_ZERO => entiers::Erreur::ModuloParZero.message(),
        code_erreur::EXPOSANT_NEGATIF => entiers::Erreur::ExposantNegatif(a).message(),
        code_erreur::CESSAR_HORS_BOUCLE => messages::CESSAR_HORS_BOUCLE.to_string(),
        code_erreur::AVANT_HORS_BOUCLE => messages::AVANT_HORS_BOUCLE.to_string(),
        code_erreur::MESSAGE => {
            let indice = (b != 0).then(|| texte_constant(b as u64).to_string());
            lever_avec_indice(ctx, texte_constant(a as u64).to_string(), indice);
            return;
        }
        autre => format!("erreur inconnue ({autre})"),
    };
    lever(ctx, message);
}

unsafe extern "C" fn lever_valeur(ctx: *mut Contexte, e: u64, c: u64) {
    lever(ctx, vue(val(e, c)).afficher());
}

unsafe extern "C" fn ligne_erreur(ctx: *mut Contexte, ligne: u64) {
    let e = (*ctx).erreur as *mut Erreur;
    if !e.is_null() && (*e).ligne.is_none() && ligne > 0 {
        (*e).ligne = Some(ligne);
    }
}

unsafe extern "C" fn puissance_entiere(ctx: *mut Contexte, a: u64, b: u64) -> u64 {
    match entiers::puissance(a as i64, b as i64) {
        Ok(n) => n as u64,
        Err(e) => {
            lever(ctx, e.message());
            0
        }
    }
}

unsafe extern "C" fn borne_boucle(ctx: *mut Contexte, quelle: u64, e: u64, c: u64) -> u64 {
    use fari_abi::borne;
    let v = vue(val(e, c));
    let stricte = quelle & borne::STRICTE != 0;
    let n = match v {
        V::Entier(n) => Some(n),
        _ if stricte => None,
        _ => v.en_entier(),
    };
    if let Some(n) = n {
        return n as u64;
    }
    let quelle = match quelle & !borne::STRICTE {
        borne::DEBUT => messages::Borne::Debut,
        borne::FIN => messages::Borne::Fin,
        _ => messages::Borne::Pas,
    };
    lever(ctx, match v {
        _ if !stricte => quelle.pas_un_entier().to_string(),
        V::Grand(_) => messages::borne_trop_grande(quelle, &v.afficher()),
        _ => messages::borne_mauvais_type(quelle, &v.annotation(), &v.afficher()),
    });
    0
}

unsafe extern "C" fn initialiser(ctx: *mut Contexte, fichier: u64, nb_globales: u64) {
    let _ = FICHIER.set(texte_constant(fichier).to_string());
    crate::controle::NB_GLOBALES.store(nb_globales as usize, std::sync::atomic::Ordering::Relaxed);
    if nb_globales > 0 {
        let globales = vec![valeur::NUL; nb_globales as usize].into_boxed_slice();
        (*ctx).globales = Box::leak(globales).as_mut_ptr();
    }
}

// ─── Listes ───────────────────────────────────────────────────────────────

unsafe extern "C" fn liste_nouvelle(sortie: *mut Valeur, place: u64) {
    sortie.write(objets::liste(Vec::with_capacity(place.min(1 << 20) as usize)));
}

unsafe extern "C" fn liste_ajouter(le: u64, lc: u64, e: u64, c: u64) {
    let v = val(e, c);
    objets::retenir(v);
    objets::lire_liste(val(le, lc).charge).elements_mut().push(v);
}

unsafe extern "C" fn indexer(sortie: *mut Valeur, ctx: *mut Contexte, oe: u64, oc: u64, ie: u64, ic: u64) {
    sortie.write(rendre(ctx, listes::indexer(val(oe, oc), val(ie, ic))));
}

unsafe extern "C" fn indexer_ecrire(sortie: *mut Valeur, ctx: *mut Contexte, oe: u64, oc: u64, ie: u64, ic: u64, ve: u64, vc: u64) {
    sortie.write(rendre(ctx, listes::indexer_ecrire(val(oe, oc), val(ie, ic), val(ve, vc))));
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn tranche(sortie: *mut Valeur, ctx: *mut Contexte, oe: u64, oc: u64, de: u64, dc: u64, fe: u64, fc: u64, pe: u64, pc: u64) {
    sortie.write(rendre(ctx, listes::tranche(val(oe, oc), val(de, dc), val(fe, fc), val(pe, pc))));
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn tranche_ecrire(
    sortie: *mut Valeur, ctx: *mut Contexte, oe: u64, oc: u64, de: u64, dc: u64, fe: u64, fc: u64, pe: u64, pc: u64, re: u64, rc: u64,
) {
    sortie.write(rendre(ctx, listes::tranche_ecrire(val(oe, oc), val(de, dc), val(fe, fc), val(pe, pc), val(re, rc))));
}

unsafe extern "C" fn elements(sortie: *mut Valeur, ctx: *mut Contexte, genre: u64, e: u64, c: u64) {
    sortie.write(rendre(ctx, listes::elements(val(e, c), genre)));
}

unsafe extern "C" fn predefinie(sortie: *mut Valeur, ctx: *mut Contexte, numero: u64, args: u64, nb: u64, ligne: u64) {
    let args: &[Valeur] = if nb == 0 { &[] } else { std::slice::from_raw_parts(args as *const Valeur, nb as usize) };
    // Celles qui rappellent une fonction ont besoin du contexte.
    if let Some(f) = predefinies::fonctionnelle(numero, args) {
        sortie.write(fonctionnelles::predefinie(ctx, f, args, ligne as usize).unwrap_or(valeur::NUL));
        return;
    }
    let v = match predefinies::appeler(numero, args, ligne as usize) {
        Ok(v) => v,
        Err(e) => {
            lever_echec(ctx, e);
            valeur::NUL
        }
    };
    sortie.write(v);
}

unsafe extern "C" fn dict_nouveau(sortie: *mut Valeur, place: u64) {
    sortie.write(objets::dict(indexmap::IndexMap::with_capacity(place.min(1 << 20) as usize)));
}

unsafe extern "C" fn dict_poser(de: u64, dc: u64, ke: u64, kc: u64, ve: u64, vc: u64) {
    dicts::poser(objets::lire_dict(val(de, dc).charge), val(ke, kc), val(ve, vc));
}

unsafe extern "C" fn dict_noter_cle(de: u64, dc: u64, ke: u64, kc: u64) {
    dicts::noter_cle(objets::lire_dict(val(de, dc).charge), val(ke, kc));
}

unsafe extern "C" fn longueur(e: u64, c: u64) -> u64 {
    objets::lire_liste(val(e, c).charge).elements().len() as u64
}

unsafe extern "C" fn element(sortie: *mut Valeur, e: u64, c: u64, i: u64) {
    let v = objets::lire_liste(val(e, c).charge).elements().get(i as usize).copied().unwrap_or(crate::valeur::NUL);
    objets::retenir(v);
    sortie.write(v);
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn methode(sortie: *mut Valeur, ctx: *mut Contexte, oe: u64, oc: u64, nom: u64, args: u64, nb: u64, ligne: u64) {
    let args: &[Valeur] = if nb == 0 { &[] } else { std::slice::from_raw_parts(args as *const Valeur, nb as usize) };
    let v = match listes::methode(val(oe, oc), texte_constant(nom), args, ligne as usize) {
        Ok(v) => v,
        Err(e) => {
            lever_echec(ctx, e);
            valeur::NUL
        }
    };
    sortie.write(v);
}

unsafe extern "C" fn fermeture(sortie: *mut Valeur, code: u64, nom: u64, nb_params: u64, captures: u64, nb: u64, listes: u64) {
    let captures: &[Valeur] = if nb == 0 { &[] } else { std::slice::from_raw_parts(captures as *const Valeur, nb as usize) };
    sortie.write(objets::fonction(code as usize, nom, nb_params as usize, objets::copies(captures), listes));
}

unsafe extern "C" fn capture(sortie: *mut Valeur, e: u64, c: u64, i: u64) {
    let v = objets::lire_fonction(val(e, c).charge).captures[i as usize];
    objets::retenir(v);
    sortie.write(v);
}

unsafe extern "C" fn appel_valeur(sortie: *mut Valeur, ctx: *mut Contexte, e: u64, c: u64, args: u64, nb: u64, ligne: u64) {
    let args: &[Valeur] = if nb == 0 { &[] } else { std::slice::from_raw_parts(args as *const Valeur, nb as usize) };
    sortie.write(fonctionnelles::appeler(ctx, val(e, c), args, ligne as usize).unwrap_or(valeur::NUL));
}

// ─── Table ────────────────────────────────────────────────────────────────

/// Table des services, dans l'ordre de `fari_abi::Service`.
#[repr(C)]
pub struct Table {
    pub retenir: unsafe extern "C" fn(u64, u64),
    pub relacher: unsafe extern "C" fn(u64, u64),
    pub afficher: unsafe extern "C" fn(*mut Contexte, u64, u64),
    pub en_texte: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64),
    pub operation: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64, u64),
    pub comparer: unsafe extern "C" fn(*mut Contexte, u64, u64, u64, u64, u64) -> u64,
    pub oppose: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64),
    pub verite: unsafe extern "C" fn(u64, u64) -> u64,
    pub grand_litteral: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64),
    pub deballer: unsafe extern "C" fn(*mut Contexte, u64, u64, u64, u64) -> u64,
    pub verifier: unsafe extern "C" fn(*mut Contexte, u64, u64, u64, u64, u64),
    pub lever: unsafe extern "C" fn(*mut Contexte, u64, u64, u64),
    pub lever_valeur: unsafe extern "C" fn(*mut Contexte, u64, u64),
    pub ligne_erreur: unsafe extern "C" fn(*mut Contexte, u64),
    pub puissance_entiere: unsafe extern "C" fn(*mut Contexte, u64, u64) -> u64,
    pub initialiser: unsafe extern "C" fn(*mut Contexte, u64, u64),
    pub borne_boucle: unsafe extern "C" fn(*mut Contexte, u64, u64, u64) -> u64,
    pub liste_nouvelle: unsafe extern "C" fn(*mut Valeur, u64),
    pub liste_ajouter: unsafe extern "C" fn(u64, u64, u64, u64),
    pub indexer: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64),
    pub indexer_ecrire: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64, u64, u64),
    pub tranche: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64, u64, u64, u64, u64),
    pub tranche_ecrire: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64),
    pub elements: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64),
    pub longueur: unsafe extern "C" fn(u64, u64) -> u64,
    pub element: unsafe extern "C" fn(*mut Valeur, u64, u64, u64),
    pub methode: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64, u64, u64),
    pub dict_nouveau: unsafe extern "C" fn(*mut Valeur, u64),
    pub dict_poser: unsafe extern "C" fn(u64, u64, u64, u64, u64, u64),
    pub dict_noter_cle: unsafe extern "C" fn(u64, u64, u64, u64),
    pub predefinie: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64),
    pub contient: unsafe extern "C" fn(*mut Contexte, u64, u64, u64, u64, u64) -> u64,
    pub prendre_erreur: unsafe extern "C" fn(*mut Valeur, *mut Contexte),
    pub oublier_erreur: unsafe extern "C" fn(u64),
    pub fermeture: unsafe extern "C" fn(*mut Valeur, u64, u64, u64, u64, u64, u64),
    pub capture: unsafe extern "C" fn(*mut Valeur, u64, u64, u64),
    pub appel_valeur: unsafe extern "C" fn(*mut Valeur, *mut Contexte, u64, u64, u64, u64, u64),
    pub naitre_liste: unsafe extern "C" fn(*mut Contexte, u64, u64, u64, u64, u64),
    pub naitre_argument: unsafe extern "C" fn(*mut Contexte, u64, u64, u64, u64, u64),
    pub marquer_liste: unsafe extern "C" fn(u64, u64, u64),
    pub effacer_marques: unsafe extern "C" fn(u64, u64),
    pub controler_marques: unsafe extern "C" fn(*mut Contexte, u64, u64, u64),
}

pub static TABLE: Table = Table {
    retenir,
    relacher,
    afficher,
    en_texte,
    operation,
    comparer,
    oppose,
    verite,
    grand_litteral,
    deballer,
    verifier,
    lever: lever_code,
    lever_valeur,
    ligne_erreur,
    puissance_entiere,
    initialiser,
    borne_boucle,
    liste_nouvelle,
    liste_ajouter,
    indexer,
    indexer_ecrire,
    tranche,
    tranche_ecrire,
    elements,
    longueur,
    element,
    methode,
    dict_nouveau,
    dict_poser,
    dict_noter_cle,
    predefinie,
    contient,
    prendre_erreur: prendre_erreur_service,
    oublier_erreur,
    fermeture,
    capture,
    appel_valeur,
    naitre_liste,
    naitre_argument,
    marquer_liste,
    effacer_marques,
    controler_marques,
};

/// Contexte neuf pour lancer un programme.
pub fn contexte() -> Contexte {
    Contexte { services: &TABLE as *const Table as *const usize, erreur: 0, globales: std::ptr::null_mut() }
}


#[cfg(test)]
mod tests {
    use super::*;
    use fari_abi::{etiquette, Service};

    #[test]
    fn table_dans_l_ordre_du_contrat() {
        use std::mem::offset_of;
        let decalages = [
            (Service::Retenir, offset_of!(Table, retenir)),
            (Service::Relacher, offset_of!(Table, relacher)),
            (Service::Afficher, offset_of!(Table, afficher)),
            (Service::EnTexte, offset_of!(Table, en_texte)),
            (Service::Operation, offset_of!(Table, operation)),
            (Service::Comparer, offset_of!(Table, comparer)),
            (Service::Oppose, offset_of!(Table, oppose)),
            (Service::Verite, offset_of!(Table, verite)),
            (Service::GrandLitteral, offset_of!(Table, grand_litteral)),
            (Service::Deballer, offset_of!(Table, deballer)),
            (Service::Verifier, offset_of!(Table, verifier)),
            (Service::Lever, offset_of!(Table, lever)),
            (Service::LeverValeur, offset_of!(Table, lever_valeur)),
            (Service::LigneErreur, offset_of!(Table, ligne_erreur)),
            (Service::PuissanceEntiere, offset_of!(Table, puissance_entiere)),
            (Service::Initialiser, offset_of!(Table, initialiser)),
            (Service::BorneBoucle, offset_of!(Table, borne_boucle)),
            (Service::ListeNouvelle, offset_of!(Table, liste_nouvelle)),
            (Service::ListeAjouter, offset_of!(Table, liste_ajouter)),
            (Service::Indexer, offset_of!(Table, indexer)),
            (Service::IndexerEcrire, offset_of!(Table, indexer_ecrire)),
            (Service::Tranche, offset_of!(Table, tranche)),
            (Service::TrancheEcrire, offset_of!(Table, tranche_ecrire)),
            (Service::Elements, offset_of!(Table, elements)),
            (Service::Longueur, offset_of!(Table, longueur)),
            (Service::Element, offset_of!(Table, element)),
            (Service::Methode, offset_of!(Table, methode)),
            (Service::DictNouveau, offset_of!(Table, dict_nouveau)),
            (Service::DictPoser, offset_of!(Table, dict_poser)),
            (Service::DictNoterCle, offset_of!(Table, dict_noter_cle)),
            (Service::Predefinie, offset_of!(Table, predefinie)),
            (Service::Contient, offset_of!(Table, contient)),
            (Service::PrendreErreur, offset_of!(Table, prendre_erreur)),
            (Service::OublierErreur, offset_of!(Table, oublier_erreur)),
            (Service::Fermeture, offset_of!(Table, fermeture)),
            (Service::Capture, offset_of!(Table, capture)),
            (Service::AppelValeur, offset_of!(Table, appel_valeur)),
            (Service::NaitreListe, offset_of!(Table, naitre_liste)),
            (Service::NaitreArgument, offset_of!(Table, naitre_argument)),
            (Service::MarquerListe, offset_of!(Table, marquer_liste)),
            (Service::EffacerMarques, offset_of!(Table, effacer_marques)),
            (Service::ControlerMarques, offset_of!(Table, controler_marques)),
        ];
        assert_eq!(decalages.len(), Service::TOUS.len());
        assert_eq!(std::mem::size_of::<Table>(), Service::TOUS.len() * 8);
        for (s, d) in decalages {
            assert_eq!(fari_abi::decalage_service(s) as usize, d, "{}", s.nom());
        }
    }

    #[test]
    fn verifications() {
        let mut ctx = contexte();
        let noms = objets::texte("f\0n");
        unsafe {
            let code = verification::ATTENDU_ENTIER | verification::PARAMETRE;
            assert_eq!(deballer(&mut ctx, code, noms.charge, etiquette::ENTIER, 7), 7);
            assert!(prendre_erreur(&mut ctx).is_none());
            let t = objets::texte("x");
            deballer(&mut ctx, code, noms.charge, t.etiquette, t.charge);
            assert_eq!(
                prendre_erreur(&mut ctx).unwrap().message,
                "'f' : argument 'n' — type 'entier' attendu, reçu 'texte' (valeur : x)."
            );
            objets::relacher(t);
            objets::relacher(noms);
        }
    }
}
