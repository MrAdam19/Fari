use std::sync::Mutex;
use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use indexmap::IndexMap;
pub use fari_commun::types_liste::{TypeConteneur, TypeDict, TypeElement, TypeListe, CODE_MARQUE};
use fari_runtime::messages::{self as msg, Chemin, OuElement};
use std::borrow::Cow;

use crate::ast::{BinOp, Expr, Stmt};
use crate::error::FariError;

/// Verrouille sans paniquer si un autre thread a paniqué en tenant le verrou.
pub trait Verrou<T> {
    fn verrou(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Verrou<T> for Mutex<T> {
    fn verrou(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

thread_local! {
    /// Cellules dont ce thread exécute `modifier` (verrou tenu).
    static EN_MODIFICATION: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Vrai si ce thread tient la cellule dans un `modifier` en cours : son verrou
/// n'est pas réentrant, il ne faut pas le reprendre.
pub fn en_modification(cell: &Arc<Mutex<Value>>) -> bool {
    let id = Arc::as_ptr(cell) as usize;
    EN_MODIFICATION.with(|m| m.borrow().contains(&id))
}

/// Marque la cellule « en modification » pour ce thread jusqu'à la fin de la garde.
pub struct GardeModification(());

impl GardeModification {
    pub fn new(cell: &Arc<Mutex<Value>>) -> Self {
        EN_MODIFICATION.with(|m| m.borrow_mut().push(Arc::as_ptr(cell) as usize));
        GardeModification(())
    }
}

impl Drop for GardeModification {
    fn drop(&mut self) {
        EN_MODIFICATION.with(|m| { m.borrow_mut().pop(); });
    }
}

thread_local! {
    /// Conteneurs (adresse de leur verrou) dont ce thread construit l'affichage.
    static AFFICHAGES: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Paires de conteneurs que ce thread compare (égalité ou ordre).
    static COMPARAISONS: std::cell::RefCell<Vec<(usize, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Message d'une comparaison qui ne finirait pas (deux structures
/// circulaires distinctes).
pub const STRUCTURE_CIRCULAIRE: &str = "Comparaison impossible : structure circulaire";

/// Retire `x` de la pile `pile` du thread à la fin de la garde (même si le
/// code panique entre-temps).
struct Garde<T: PartialEq + Copy + 'static> {
    pile: &'static std::thread::LocalKey<std::cell::RefCell<Vec<T>>>,
    x: T,
}

impl<T: PartialEq + Copy + 'static> Drop for Garde<T> {
    fn drop(&mut self) {
        self.pile.with(|p| {
            let mut p = p.borrow_mut();
            if let Some(i) = p.iter().rposition(|y| *y == self.x) {
                p.remove(i);
            }
        });
    }
}

/// Affichage d'un conteneur : s'il est déjà en cours d'affichage plus haut
/// (il se contient lui-même), `recursif` le remplace (`[...]`), sinon
/// `afficher` le construit.
fn afficher_conteneur(id: usize, recursif: &str, afficher: impl FnOnce() -> String) -> String {
    if AFFICHAGES.with(|a| a.borrow().contains(&id)) {
        return recursif.to_string();
    }
    AFFICHAGES.with(|a| a.borrow_mut().push(id));
    let _garde = Garde { pile: &AFFICHAGES, x: id };
    afficher()
}

/// Comparaison de deux conteneurs distincts : si la même paire est déjà en
/// cours de comparaison plus haut, la comparaison tournerait sans fin (les
/// deux structures sont circulaires) : erreur.
fn comparer_conteneurs<R>(a: usize, b: usize, comparer: impl FnOnce() -> Result<R, FariError>) -> Result<R, FariError> {
    let paire = (a, b);
    if COMPARAISONS.with(|c| c.borrow().contains(&paire)) {
        return Err(FariError::new(STRUCTURE_CIRCULAIRE));
    }
    COMPARAISONS.with(|c| c.borrow_mut().push(paire));
    let _garde = Garde { pile: &COMPARAISONS, x: paire };
    comparer()
}

fn adresse<T>(a: &Arc<T>) -> usize {
    Arc::as_ptr(a) as *const u8 as usize
}

/// Contenu d'une liste : ses éléments et, pour une liste typée
/// (`liste[entier]`, `liste[liste[entier]]`…), son type.
#[derive(Debug)]
pub struct Liste {
    elements: Mutex<Vec<Value>>,
    /// 0 : liste sans type ; 1 à 252 : code du type ([`TypeListe::code`]) ;
    /// [`CODE_MARQUE`] : liste que l'expression en cours vient de créer, qui
    /// prendra son type en arrivant à sa place (ou redeviendra sans type).
    /// Un type posé ne change plus.
    code: AtomicU8,
}

impl Verrou<Vec<Value>> for Liste {
    fn verrou(&self) -> std::sync::MutexGuard<'_, Vec<Value>> {
        self.elements.verrou()
    }
}

#[derive(Clone, Debug)]
pub struct FariList(pub Arc<Liste>);

impl FariList {
    /// Nouvelle liste sans type.
    pub fn nouvelle(elements: Vec<Value>) -> FariList {
        FariList(Arc::new(Liste { elements: Mutex::new(elements), code: AtomicU8::new(0) }))
    }

    /// Nouvelle liste de type `t`, sans vérification (éléments déjà sûrs).
    pub fn typee(elements: Vec<Value>, t: Option<TypeListe>) -> FariList {
        let code = t.map_or(0, TypeListe::code);
        FariList(Arc::new(Liste { elements: Mutex::new(elements), code: AtomicU8::new(code) }))
    }

    fn code(&self) -> u8 {
        self.0.code.load(Ordering::Relaxed)
    }

    /// Type de la liste (`None` : liste sans type, ou marquée).
    pub fn type_liste(&self) -> Option<TypeListe> {
        TypeListe::de_code(self.code())
    }

    /// Liste créée par l'expression en cours, pas encore arrivée à sa place ?
    pub fn marquee(&self) -> bool {
        self.code() == CODE_MARQUE
    }

    /// Marque une liste que l'expression vient de créer, si rien d'autre ne
    /// la tient et qu'elle n'a pas de type : elle prendra le type de sa place.
    pub fn marquer(&self) {
        if self.code() == 0 && Arc::strong_count(&self.0) == 1 {
            self.0.code.store(CODE_MARQUE, Ordering::Relaxed);
        }
    }

    /// Annotation de la liste : `liste` ou `liste[T]`, `liste[liste[T]]`…
    pub fn annotation(&self) -> Cow<'static, str> {
        self.type_liste().map_or(Cow::Borrowed("liste"), TypeListe::annotation)
    }

    /// Copie des éléments, prise sous le verrou puis relâchée : on peut
    /// ensuite les afficher, les comparer ou rappeler du code Fari sans
    /// tenir le verrou (une liste peut se contenir elle-même, et son verrou
    /// n'est pas réentrant).
    pub fn elements(&self) -> Vec<Value> {
        self.0.verrou().clone()
    }

    /// Listes marquées parmi les éléments (prises sous le verrou, relâché
    /// ensuite).
    fn elements_marques(&self) -> Vec<FariList> {
        self.0.verrou().iter().filter_map(|v| match v {
            Value::List(l) if l.marquee() => Some(l.clone()),
            _ => None,
        }).collect()
    }
}

/// Endroit où des éléments entrent dans un conteneur typé, pour les
/// messages : `ou`, et le type de la liste ou du dictionnaire qui reçoit là.
#[derive(Clone, Copy, Debug)]
pub struct Endroit<'a> {
    pub ou: OuElement<'a>,
    pub conteneur: TypeConteneur,
}

impl<'a> Endroit<'a> {
    pub fn new(ou: OuElement<'a>, conteneur: impl Into<TypeConteneur>) -> Self {
        Endroit { ou, conteneur: conteneur.into() }
    }
}

/// Une liste marquée prend le type `t`, chacun de ses éléments vérifié (les
/// listes marquées qu'elle contient prennent à leur tour le type de leur
/// niveau). `chemin` : où elle est, à partir de l'endroit ; ses éléments
/// sont numérotés à partir de là. Seules des listes marquées (neuves) changent.
pub fn naitre(l: &FariList, t: TypeListe, endroit: Endroit, chemin: &Chemin) -> Result<(), FariError> {
    if t.interieur().is_none() {
        // Un seul niveau : des valeurs simples, vérifiées sous le verrou ;
        // le message d'un refus est écrit verrou relâché (l'élément refusé
        // peut être la liste elle-même, dans une copie circulaire).
        let refus = {
            let elements = l.0.verrou();
            elements.iter().position(|v| !convient(t.base(), v)).map(|i| (i, elements[i].clone()))
        };
        if let Some((i, v)) = refus {
            return verifier_element(t, &v, endroit, &Chemin::Dans(chemin, i + 1));
        }
    } else {
        // Les éléments peuvent naître à leur tour (et une copie circulaire
        // peut se contenir) : le verrou n'est pas tenu pendant ce temps.
        for (i, v) in l.elements().iter().enumerate() {
            verifier_element(t, v, endroit, &Chemin::Dans(chemin, i + 1))?;
        }
    }
    l.0.code.store(t.code(), Ordering::Relaxed);
    Ok(())
}

/// Les éléments conviennent-ils à une liste de type `t` ? Voir
/// [`verifier_element`] ; chaque élément est au chemin de départ.
pub fn verifier_elements(t: TypeListe, elements: &[Value], endroit: Endroit) -> Result<(), FariError> {
    elements.iter().try_for_each(|v| verifier_element(t, v, endroit, &Chemin::Racine))
}

/// Un élément convient-il à une liste de type `t` ? Au dernier niveau,
/// mêmes règles que les annotations `entier`, `reel`, `bool` et `texte`, sans
/// conversion (un entier n'entre pas dans une `liste[reel]`) ; un entier
/// sans limite n'entre pas dans une `liste[entier]` (64 bits). Au-dessus,
/// une liste du type des éléments ; une liste marquée (neuve) prend ce type,
/// une liste existante sans type est refusée.
pub fn verifier_element(t: TypeListe, v: &Value, endroit: Endroit, chemin: &Chemin) -> Result<(), FariError> {
    let refus = |attendu: &str, recu: &str| {
        FariError::new(msg::element_mauvais_type(endroit.ou, &endroit.conteneur.annotation(), chemin, attendu, recu, &v.to_display()))
    };
    match t.interieur() {
        None => match (t.base(), v) {
            (base, v) if convient(base, v) => Ok(()),
            (TypeElement::Entier, Value::Grand(_)) => {
                Err(FariError::new(msg::element_trop_grand(endroit.ou, &endroit.conteneur.annotation(), chemin, &v.to_display())))
            }
            (base, _) => Err(refus(base.nom(), &v.annotation())),
        },
        Some(interieur) => match v {
            Value::List(l) if l.marquee() => naitre(l, interieur, endroit, chemin),
            Value::List(l) if l.type_liste() == Some(interieur) => Ok(()),
            _ => Err(refus(&interieur.annotation(), &v.annotation())),
        },
    }
}

/// Une valeur simple convient-elle au dernier niveau d'une liste typée ?
fn convient(base: TypeElement, v: &Value) -> bool {
    matches!((base, v), (TypeElement::Entier, Value::Int(_)) | (TypeElement::Reel, Value::Float(_))
        | (TypeElement::Bool, Value::Bool(_)) | (TypeElement::Texte, Value::Str(_)))
}

/// Une valeur partie à une place sans type : ses listes marquées
/// redeviennent sans type (une liste marquée n'est jamais tenue que par
/// d'autres listes marquées de la même expression).
pub fn effacer(v: &Value) {
    if let Value::List(l) = v {
        effacer_liste(l);
    }
}

fn effacer_liste(l: &FariList) {
    if l.marquee() {
        l.0.code.store(0, Ordering::Relaxed);
    }
    for m in l.elements_marques() {
        effacer_liste(&m);
    }
}

/// Marque toutes les listes sans type d'une copie profonde neuve (elles sont
/// toutes neuves) : `copie_profonde(u)` à une place typée crée des listes
/// typées à tous les niveaux.
pub fn marquer_copie(l: &FariList) {
    if l.code() != 0 || Arc::strong_count(&l.0) != 1 {
        return;
    }
    marquer_toutes(vec![l.clone()]);
}

fn marquer_toutes(mut pile: Vec<FariList>) {
    while let Some(l) = pile.pop() {
        if l.code() != 0 {
            continue;
        }
        l.0.code.store(CODE_MARQUE, Ordering::Relaxed);
        pile.extend(l.0.verrou().iter().filter_map(|v| match v {
            Value::List(m) if m.code() == 0 => Some(m.clone()),
            _ => None,
        }));
    }
}

/// Contenu d'un dictionnaire : ses paires et, pour un dictionnaire typé
/// (`dict[texte, entier]`…), son type.
#[derive(Debug)]
pub struct Dict {
    paires: Mutex<IndexMap<String, Value>>,
    /// 0 : dictionnaire sans type ; 1 à 252 : code du type
    /// ([`TypeDict::code`]). Un type posé ne change plus.
    code: AtomicU8,
}

/// Paires d'un dictionnaire, lues sous son verrou. En lecture seule : tout
/// ce qui ajoute une valeur passe par une méthode de [`FariDict`], qui
/// vérifie le type.
pub struct LectureDict<'a>(std::sync::MutexGuard<'a, IndexMap<String, Value>>);

impl std::ops::Deref for LectureDict<'_> {
    type Target = IndexMap<String, Value>;

    #[inline]
    fn deref(&self) -> &IndexMap<String, Value> {
        &self.0
    }
}

impl Dict {
    /// Verrouille les paires, pour les lire.
    #[inline]
    pub fn verrou(&self) -> LectureDict<'_> {
        LectureDict(self.paires.verrou())
    }
}

#[derive(Clone, Debug)]
pub struct FariDict(pub Arc<Dict>);

impl FariDict {
    /// Nouveau dictionnaire sans type.
    pub fn nouveau(paires: IndexMap<String, Value>) -> FariDict {
        FariDict::type_sur(paires, None)
    }

    /// Nouveau dictionnaire de type `t`, sans vérification (paires déjà
    /// sûres).
    fn type_sur(paires: IndexMap<String, Value>, t: Option<TypeDict>) -> FariDict {
        FariDict(Arc::new(Dict { paires: Mutex::new(paires), code: AtomicU8::new(t.map_or(0, TypeDict::code)) }))
    }

    /// Type du dictionnaire (`None` : sans type).
    #[inline]
    pub fn type_dict(&self) -> Option<TypeDict> {
        match self.0.code.load(Ordering::Relaxed) {
            0 => None,
            code => TypeDict::de_code(code),
        }
    }

    /// Annotation du dictionnaire : `dict` ou `dict[texte, entier]`…
    pub fn annotation(&self) -> Cow<'static, str> {
        self.type_dict().map_or(Cow::Borrowed("dict"), TypeDict::annotation)
    }

    /// Copie des paires, prise sous le verrou puis relâchée (voir
    /// [`FariList::elements`]).
    pub fn paires(&self) -> IndexMap<String, Value> {
        self.0.verrou().clone()
    }

    /// Copie (`copier()`) : du même type, elle partage les valeurs.
    pub fn copie(&self) -> FariDict {
        FariDict::type_sur(self.paires(), self.type_dict())
    }

    /// Un dictionnaire sans type que rien d'autre ne tient (il vient de
    /// naître) prend le type `t`, chaque valeur vérifiée (une liste marquée
    /// prend le type de sa place) ; refusé, il ne sert à rien d'autre. Un
    /// dictionnaire qui existait déjà n'est pas touché.
    pub fn naitre(&self, t: TypeDict, ou: OuElement) -> Result<(), FariError> {
        if self.type_dict().is_some() || Arc::strong_count(&self.0) != 1 {
            return Ok(());
        }
        verifier_paires(t, &self.paires(), ou)?;
        self.0.code.store(t.code(), Ordering::Relaxed);
        Ok(())
    }

    /// `d[idx] <- v`. Dans un dictionnaire typé, la clé doit être un texte et
    /// la valeur du bon type (une liste marquée prend ce type) ; un refus
    /// laisse le dictionnaire intact.
    fn poser_indice(&self, idx: &Value, v: Value) -> Result<(), FariError> {
        self.poser_verifie(idx, v, None)
    }

    /// `d.definir(idx, v)` : comme `d[idx] <- v`.
    pub fn definir(&self, idx: &Value, v: Value) -> Result<(), FariError> {
        self.poser_verifie(idx, v, Some("definir"))
    }

    fn poser_verifie(&self, idx: &Value, v: Value, methode: Option<&str>) -> Result<(), FariError> {
        let cle = idx.clef();
        if let Some(t) = self.type_dict() {
            if !matches!(idx, Value::Str(_)) {
                return Err(FariError::new(msg::cle_pas_texte(&t.annotation(), &idx.annotation(), &idx.to_display())));
            }
            let (ou, chemin) = match methode {
                Some(m) => (OuElement::Methode(m), Chemin::Cle(&Chemin::Racine, &cle)),
                None => (OuElement::Cle(&cle), Chemin::Racine),
            };
            verifier_element(t.valeurs(), &v, Endroit::new(ou, t), &chemin)?;
        }
        self.0.paires.verrou().insert(cle, v);
        Ok(())
    }

    /// Une prédéfinie (`fonction`, citée par le message) pose `v` sous la
    /// clé `cle`, vérifiée si le dictionnaire est typé.
    pub fn poser(&self, fonction: &str, cle: impl Into<String>, v: Value) -> Result<(), FariError> {
        let cle = cle.into();
        self.verifier(fonction, &cle, &v)?;
        self.0.paires.verrou().insert(cle, v);
        Ok(())
    }

    /// `v` peut-elle entrer sous la clé `cle` ? (voir [`FariDict::poser`] ;
    /// pour qui vérifie tout avant de modifier.)
    pub fn verifier(&self, fonction: &str, cle: &str, v: &Value) -> Result<(), FariError> {
        match self.type_dict() {
            Some(t) => verifier_element(t.valeurs(), v, Endroit::new(OuElement::Methode(fonction), t), &Chemin::Cle(&Chemin::Racine, cle)),
            None => Ok(()),
        }
    }

    /// Comme [`FariDict::poser`], si la clé n'y est pas. `v` : une valeur
    /// neuve (une liste y prend le type des valeurs).
    pub fn poser_si_absente(&self, fonction: &str, cle: &str, v: Value) -> Result<(), FariError> {
        if self.0.verrou().contains_key(cle) {
            return Ok(());
        }
        if self.type_dict().is_some() {
            if let Value::List(l) = &v {
                l.marquer();
            }
            self.verifier(fonction, cle, &v)?;
        }
        self.0.paires.verrou().entry(cle.to_string()).or_insert(v);
        Ok(())
    }

    /// Une prédéfinie pose plusieurs champs d'un coup, tous vérifiés avant
    /// le premier.
    pub fn poser_champs(&self, fonction: &str, champs: Vec<(&str, Value)>) -> Result<(), FariError> {
        if self.type_dict().is_some() {
            champs.iter().try_for_each(|(k, v)| self.verifier(fonction, k, v))?;
        }
        self.0.paires.verrou().extend(champs.into_iter().map(|(k, v)| (k.to_string(), v)));
        Ok(())
    }

    /// Ajoute toutes les paires (`d.mettre_a_jour(autre)`), vérifiées avant
    /// la première : un refus laisse le dictionnaire intact.
    pub fn poser_toutes(&self, fonction: &str, paires: IndexMap<String, Value>) -> Result<(), FariError> {
        if let Some(t) = self.type_dict() {
            verifier_paires(t, &paires, OuElement::Methode(fonction))?;
        }
        self.0.paires.verrou().extend(paires);
        Ok(())
    }

    /// Retire une clé (les autres gardent leur ordre) et rend sa valeur.
    pub fn retirer(&self, cle: &str) -> Option<Value> {
        self.0.paires.verrou().shift_remove(cle)
    }

    /// Retire toutes les clés.
    pub fn vider(&self) {
        self.0.paires.verrou().clear();
    }
}

/// Les valeurs de `paires` conviennent-elles à un dictionnaire de type `t`
/// (dans l'ordre ; les listes marquées y prennent leur type) ?
fn verifier_paires(t: TypeDict, paires: &IndexMap<String, Value>, ou: OuElement) -> Result<(), FariError> {
    let endroit = Endroit::new(ou, t);
    paires.iter().try_for_each(|(k, v)| verifier_element(t.valeurs(), v, endroit, &Chemin::Cle(&Chemin::Racine, k)))
}

/// Nouveau dictionnaire de type `t`, fait des paires d'un littéral ou d'une
/// compréhension arrivés à l'endroit `ou`, chaque valeur vérifiée.
/// `cle_refusee` : la première clé qui n'était pas un texte (son type et son
/// affichage).
pub fn dict_neuf(
    paires: IndexMap<String, Value>, cle_refusee: Option<(Cow<'static, str>, String)>, t: TypeDict, ou: OuElement,
) -> Result<FariDict, FariError> {
    if let Some((recu, cle)) = cle_refusee {
        return Err(FariError::new(msg::cle_pas_texte(&t.annotation(), &recu, &cle)));
    }
    verifier_paires(t, &paires, ou)?;
    Ok(FariDict::type_sur(paires, Some(t)))
}

/// Marque toutes les listes sans type de `copie`, copie profonde neuve d'un
/// dictionnaire (comme [`marquer_copie`] pour une liste).
pub fn marquer_copie_dict(copie: &FariDict) {
    if copie.type_dict().is_some() || Arc::strong_count(&copie.0) != 1 {
        return;
    }
    marquer_toutes(copie.0.verrou().values().filter_map(|v| match v {
        Value::List(l) => Some(l.clone()),
        _ => None,
    }).collect());
}

#[derive(Clone, Debug)]
pub struct FariSet(pub Arc<Mutex<IndexMap<String, Value>>>); // clef : `Value::clef`, valeur : l'originale

#[derive(Clone, Debug)]
pub struct FariQueue(pub Arc<Mutex<VecDeque<Value>>>);

#[derive(Clone, Debug)]
pub struct FariStack(pub Arc<Mutex<Vec<Value>>>);

#[derive(Clone, Debug)]
pub struct FariInstance {
    pub class_name: String,
    pub attrs: Arc<Mutex<IndexMap<String, Value>>>,
}

#[derive(Clone, Debug)]
pub struct FariFunc {
    pub name: String,
    pub params: Vec<String>,
    /// Annotation de type optionnelle par paramètre (même index que `params`).
    pub param_types: Vec<Option<String>>,
    pub defaults: IndexMap<String, Expr>,
    pub body: Vec<Stmt>,
    pub captured: IndexMap<String, Value>, // closure environment
    /// Type du résultat (`savir f() rend entier`), vérifié par l'interpréteur.
    pub ret_type: Option<String>,
    /// Module où la fonction est définie (`querre`) : à chaque appel, elle
    /// voit les noms de son module, quel que soit le fichier qui l'appelle.
    /// Faible : le module contient la fonction.
    pub module: Option<std::sync::Weak<ModuleNs>>,
}

/// Module chargé par `querre` (exécuté une seule fois) : ses noms, partagés
/// par `querre … comme M` et par ses fonctions, les types de ses variables
/// typées et son fichier (cité par les erreurs de son code).
#[derive(Debug)]
pub struct ModuleNs {
    pub valeurs: Arc<Mutex<IndexMap<String, Value>>>,
    pub types: Mutex<std::collections::HashMap<String, String>>,
    pub fichier: String,
}

/// Poignée d'un thread lancé par `fil(...)` : `JoinHandle` récupérable une fois
/// (mis à `None` par `attendre`). `Arc<Mutex<Option<…>>>` pour rester `Clone` + `Send`.
pub type FariFil = Arc<Mutex<Option<std::thread::JoinHandle<Result<Value, FariError>>>>>;

#[derive(Clone, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(FariList),
    Dict(FariDict),
    Set(FariSet),
    Queue(FariQueue),
    Stack(FariStack),
    Instance(FariInstance),
    Func(Arc<FariFunc>),
    Bytes(Vec<u8>),
    /// Cellule mutable **partagée entre threads** (`partage(v)`).
    Cellule(Arc<Mutex<Value>>),
    /// Poignée de thread (`fil(...)`), attendue par `attendre(...)`.
    Fil(FariFil),
    /// Entier hors de `i64` (type « entier », comme `Int`).
    Grand(Arc<num_bigint::BigInt>),
    /// Rationnel exact non entier (`fraction(1, 3)`).
    Fraction(Arc<num_rational::BigRational>),
    Complexe(num_complex::Complex64),
    /// Expression symbolique (`x² + 1`, `π/4`, équation…).
    Sym(Arc<crate::maths::sym::Sym>),
    /// Matrice ou vecteur, partagé par référence comme une liste.
    Matrice(crate::maths::matrice::FariMatrice),
    /// Partie de ℝ : union d'intervalles (solutions d'une inéquation).
    Intervalle(Arc<crate::maths::intervalle::Ensemble>),
    /// Valeur musicale : note, intervalle, accord, gamme, morceau,
    /// instrument, instrument joué en direct (voir `musique::valeur`).
    Musique(Arc<crate::musique::Valeur>),
    /// Valeur scientifique : grandeur avec unité et incertitude (`30 km/h`,
    /// `9.81 ± 0.02 m/s²`), voir `science`.
    Science(Arc<crate::science::Valeur>),
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.0.verrou().is_empty(),
            Value::Dict(d) => !d.0.verrou().is_empty(),
            Value::Set(s) => !s.0.verrou().is_empty(),
            Value::Queue(q) => !q.0.verrou().is_empty(),
            Value::Stack(s) => !s.0.verrou().is_empty(),
            Value::Bytes(b) => !b.is_empty(),
            Value::Complexe(c) => c.re != 0.0 || c.im != 0.0,
            // Une équation est vraie si ses deux membres sont égaux.
            Value::Sym(e) => match &**e {
                crate::maths::sym::Sym::Egal(g, d) => crate::maths::sym::egales(g, d),
                autre => !autre.est_zero(),
            },
            Value::Matrice(m) => !m.0.verrou().d.is_empty(),
            Value::Intervalle(e) => !e.0.is_empty(),
            Value::Science(s) => crate::science::verite(s),
            _ => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "noient",
            Value::Bool(_) => "bool",
            Value::Int(_) => "entier",
            Value::Float(_) => "reel",
            Value::Str(_) => "texte",
            Value::List(_) => "liste",
            Value::Dict(_) => "dict",
            Value::Set(_) => "ensemble",
            Value::Queue(_) => "file",
            Value::Stack(_) => "pile",
            Value::Instance(_) => "instance",
            Value::Func(_) => "savir",
            Value::Bytes(_) => "octets",
            Value::Cellule(_) => "cellule",
            Value::Fil(_) => "fil",
            Value::Grand(_) => "entier",
            Value::Fraction(_) => "fraction",
            Value::Complexe(_) => "complexe",
            Value::Sym(e) => match **e {
                crate::maths::sym::Sym::Egal(..) => "equation",
                crate::maths::sym::Sym::Ineg(..) => "inequation",
                _ => "expression",
            },
            Value::Matrice(m) => if m.0.verrou().vecteur { "vecteur" } else { "matrice" },
            Value::Intervalle(_) => "intervalle",
            Value::Musique(m) => crate::musique::valeur::type_nom(m),
            Value::Science(s) => crate::science::type_nom(s),
        }
    }

    /// Type d'une valeur dans un message : celui d'une liste ou d'un
    /// dictionnaire typés en entier (`liste[entier]`), sinon
    /// [`Value::type_name`].
    pub fn annotation(&self) -> Cow<'static, str> {
        match self {
            Value::List(l) => l.annotation(),
            Value::Dict(d) => d.annotation(),
            _ => Cow::Borrowed(self.type_name()),
        }
    }

    /// Ce que `dist` affiche.
    pub fn to_display(&self) -> String {
        self.afficher(false)
    }

    /// La clef de la valeur dans un dictionnaire, un ensemble ou `unique` : son
    /// affichage, mais avec tous les octets en hexadécimal, à l'intérieur d'une
    /// liste aussi. « Octets(4) » serait la même pour tous ceux de même taille.
    pub fn clef(&self) -> String {
        self.afficher(true)
    }

    fn afficher(&self, octets_entiers: bool) -> String {
        match self {
            Value::Null => "nul".to_string(),
            Value::Bool(true) => "vrai".to_string(),
            Value::Bool(false) => "faux".to_string(),
            Value::Int(n) => n.to_string(),
            // Règle commune aux deux modes et au niveau 4 (`fari_commun::reel`).
            Value::Float(f) => fari_commun::reel::afficher(*f),
            Value::Str(s) => s.clone(),
            // Conteneurs : leurs éléments sont copiés puis affichés sans
            // tenir le verrou ; un conteneur qui se contient s'affiche
            // « [...] » à l'intérieur de lui-même.
            Value::List(l) => afficher_conteneur(adresse(&l.0), "[...]", || {
                let items: Vec<String> = l.elements().iter().map(|v| v.representer(octets_entiers)).collect();
                format!("[{}]", items.join(", "))
            }),
            Value::Dict(d) => afficher_conteneur(adresse(&d.0), "{...}", || {
                let items: Vec<String> = d.paires().iter()
                    .map(|(k, v)| format!("{}: {}", k, v.representer(octets_entiers)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }),
            Value::Set(s) => afficher_conteneur(adresse(&s.0), "Ensemble([...])", || {
                let valeurs: Vec<Value> = s.0.verrou().values().cloned().collect();
                let items: Vec<String> = valeurs.iter().map(|v| v.representer(octets_entiers)).collect();
                format!("Ensemble([{}])", items.join(", "))
            }),
            Value::Queue(q) => afficher_conteneur(adresse(&q.0), "File([...])", || {
                let valeurs: Vec<Value> = q.0.verrou().iter().cloned().collect();
                let items: Vec<String> = valeurs.iter().map(|v| v.representer(octets_entiers)).collect();
                format!("File([{}])", items.join(", "))
            }),
            Value::Stack(s) => afficher_conteneur(adresse(&s.0), "Pile([...])", || {
                let valeurs: Vec<Value> = s.0.verrou().clone();
                let items: Vec<String> = valeurs.iter().map(|v| v.representer(octets_entiers)).collect();
                format!("Pile([{}])", items.join(", "))
            }),
            Value::Instance(inst) => afficher_conteneur(adresse(&inst.attrs), &format!("<{} ...>", inst.class_name), || {
                let attributs = inst.attrs.verrou().clone();
                let attrs: Vec<String> = attributs.iter()
                    .filter(|(k, _)| !matches!(k.as_str(), "creer" | "soi"))
                    .map(|(k, v)| format!("{}={}", k, v.representer(octets_entiers)))
                    .collect();
                format!("<{} {}>", inst.class_name, attrs.join(", "))
            }),
            Value::Func(_) => "<savir>".to_string(),
            Value::Bytes(b) if octets_entiers => {
                use fmt::Write as _;
                let mut t = String::with_capacity(2 * b.len() + 16);
                let _ = write!(t, "Octets({}, ", b.len());
                for o in b { let _ = write!(t, "{o:02x}"); }
                t + ")"
            }
            Value::Bytes(b) => format!("Octets({})", b.len()),
            // Dans sa propre `modifier`, la cellule est verrouillée par ce thread.
            Value::Cellule(c) if en_modification(c) => "Cellule(<en modification>)".to_string(),
            // Tenue par un fil qui attend celui-ci : même affichage.
            Value::Cellule(c) => match crate::attente::verrouiller_cellule_pour_afficher(c) {
                Some(v) => format!("Cellule({})", v.representer(octets_entiers)),
                None => "Cellule(<en modification>)".to_string(),
            },
            Value::Fil(_) => "<fil>".to_string(),
            Value::Grand(n) => n.to_string(),
            Value::Fraction(q) => crate::maths::nombre::fmt_fraction(q),
            Value::Complexe(c) => crate::maths::nombre::fmt_complexe(c),
            Value::Sym(e) => crate::maths::sym::affichage::afficher(e),
            Value::Matrice(m) => {
                let m = m.0.verrou().clone();
                crate::maths::matrice::afficher(&m)
            }
            Value::Intervalle(e) => e.to_string(),
            Value::Musique(m) => crate::musique::valeur::afficher(m),
            Value::Science(s) => crate::science::afficher(s),
        }
    }

    pub fn to_repr(&self) -> String {
        self.representer(false)
    }

    fn representer(&self, octets_entiers: bool) -> String {
        match self {
            Value::Str(s) => format!("\"{}\"", s.replace('"', "\\\"")),
            // Dans une liste : sur une ligne.
            Value::Matrice(m) => {
                let m = m.0.verrou().clone();
                crate::maths::matrice::repr(&m)
            }
            _ => self.afficher(octets_entiers),
        }
    }

    /// Les premiers octets que la valeur contient : combien il y en a, et leur
    /// place, écrite comme en Fari (`["photos"][2]`, vide pour la valeur
    /// elle-même).
    pub fn octets_contenus(&self) -> Option<(usize, String)> {
        fn chercher(v: &Value, ancetres: &mut Vec<usize>) -> Option<(usize, String)> {
            let id = match v {
                Value::Bytes(b) => return Some((b.len(), String::new())),
                Value::List(l) => adresse(&l.0),
                Value::Dict(d) => adresse(&d.0),
                Value::Set(s) => adresse(&s.0),
                Value::Queue(q) => adresse(&q.0),
                Value::Stack(s) => adresse(&s.0),
                Value::Instance(i) => adresse(&i.attrs),
                Value::Cellule(c) => adresse(c),
                _ => return None,
            };
            // Un conteneur qui se contient est déjà en cours de lecture.
            if ancetres.contains(&id) { return None; }
            ancetres.push(id);
            // Les éléments sont copiés : la recherche ne tient aucun verrou.
            let parmi = |valeurs: Vec<Value>, a: &mut Vec<usize>| valeurs.iter().find_map(|v| chercher(v, a));
            let trouve = match v {
                Value::List(l) => l.elements().iter().enumerate()
                    .find_map(|(i, v)| chercher(v, ancetres).map(|(n, suite)| (n, format!("[{}]{suite}", i + 1)))),
                Value::Dict(d) => d.paires().iter()
                    .find_map(|(k, v)| chercher(v, ancetres).map(|(n, suite)| (n, format!("[{}]{suite}", Value::Str(k.clone()).to_repr())))),
                Value::Set(s) => parmi(s.0.verrou().values().cloned().collect(), ancetres),
                Value::Queue(q) => parmi(q.0.verrou().iter().cloned().collect(), ancetres),
                Value::Stack(s) => parmi(s.0.verrou().clone(), ancetres),
                Value::Instance(i) => parmi(i.attrs.verrou().values().cloned().collect(), ancetres),
                Value::Cellule(c) if !en_modification(c) => {
                    let contenu = crate::attente::verrouiller_cellule_pour_afficher(c).map(|v| v.clone());
                    parmi(contenu.into_iter().collect(), ancetres)
                }
                _ => None,
            };
            ancetres.pop();
            trouve
        }
        chercher(self, &mut Vec::new())
    }

    pub fn to_number(&self) -> Option<f64> {
        match self {
            Value::Int(n) => Some(*n as f64),
            Value::Float(f) => Some(*f),
            Value::Str(s) => s.trim().parse::<f64>().ok(),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Value::Grand(_) | Value::Fraction(_) => crate::maths::nombre::reel(self),
            Value::Complexe(c) => (c.im == 0.0).then_some(c.re),
            Value::Sym(e) => e.constante().filter(|c| c.im == 0.0).map(|c| c.re),
            Value::Science(s) => crate::science::en_nombre(s),
            _ => None,
        }
    }

    pub fn to_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            Value::Float(f) => Some(*f as i64),
            Value::Str(s) => s.trim().parse::<i64>().ok()
                .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
            Value::Bool(b) => Some(if *b { 1 } else { 0 }),
            Value::Grand(n) => num_traits::ToPrimitive::to_i64(&**n),
            Value::Fraction(q) => num_traits::ToPrimitive::to_i64(&q.trunc().to_integer()),
            Value::Complexe(c) if c.im == 0.0 => Some(c.re as i64),
            Value::Sym(_) => self.to_number().map(|f| f as i64),
            _ => None,
        }
    }

    pub fn add(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::Add, self, other) { return r; }
        if matches!(self, Value::Musique(_)) || matches!(other, Value::Musique(_)) {
            if let Some(r) = crate::musique::operer(&BinOp::Add, self, other) { return r; }
        }
        match (self, other) {
            (Value::Int(a), Value::Int(b)) if a.checked_add(*b).is_some() => Ok(Value::Int(a + b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 + b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + *b as f64)),
            (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{}{}", a, b))),
            (Value::Str(a), b) => Ok(Value::Str(format!("{}{}", a, b.to_display()))),
            (a, Value::Str(b)) => Ok(Value::Str(format!("{}{}", a.to_display(), b))),
            (Value::List(a), Value::List(b)) => {
                // Une liste typée l'emporte : les éléments de l'autre, sans
                // type, sont vérifiés ; deux types différents : refus.
                let mut result = a.0.verrou().clone();
                let ajout = b.0.verrou().clone();
                // Une liste marquée de l'autre côté (créée par l'expression)
                // prend ici le type de la liste typée.
                let t = match (a.type_liste(), b.type_liste()) {
                    (Some(ta), Some(tb)) if ta != tb => {
                        return Err(FariError::new(msg::listes_incompatibles("+", &ta.annotation(), &tb.annotation())));
                    }
                    (Some(t), None) => { verifier_elements(t, &ajout, Endroit::new(OuElement::Operation("+"), t))?; Some(t) }
                    (None, Some(t)) => { verifier_elements(t, &result, Endroit::new(OuElement::Operation("+"), t))?; Some(t) }
                    (t, _) => t,
                };
                result.extend(ajout);
                Ok(Value::List(FariList::typee(result, t)))
            }
            _ => crate::maths::operer(&BinOp::Add, self, other).unwrap_or_else(|| Err(FariError::new(format!("Opération '+' invalide entre {} et {}", self.type_name(), other.type_name())))),
        }
    }

    pub fn sub(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::Sub, self, other) { return r; }
        if matches!(self, Value::Musique(_)) || matches!(other, Value::Musique(_)) {
            if let Some(r) = crate::musique::operer(&BinOp::Sub, self, other) { return r; }
        }
        match (self, other) {
            (Value::Int(a), Value::Int(b)) if a.checked_sub(*b).is_some() => Ok(Value::Int(a - b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 - b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a - *b as f64)),
            _ => crate::maths::operer(&BinOp::Sub, self, other).unwrap_or_else(|| Err(FariError::new(format!("Opération '-' invalide entre {} et {}", self.type_name(), other.type_name())))),
        }
    }

    pub fn mul(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::Mul, self, other) { return r; }
        if matches!(self, Value::Musique(_)) || matches!(other, Value::Musique(_)) {
            if let Some(r) = crate::musique::operer(&BinOp::Mul, self, other) { return r; }
        }
        match (self, other) {
            (Value::Int(a), Value::Int(b)) if a.checked_mul(*b).is_some() => Ok(Value::Int(a * b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 * b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a * *b as f64)),
            (Value::Str(s), Value::Int(n)) | (Value::Int(n), Value::Str(s)) => {
                // `n` négatif casté brut en `usize` explosait `String::repeat`
                // (« capacity overflow », ex. `"ab" * -1`) — cohérent avec la
                // méthode `.repeter()` (`methods.rs`) qui borne déjà à `.max(0)`.
                Ok(Value::Str(s.repeat((*n).max(0) as usize)))
            }
            (Value::List(l), Value::Int(n)) => {
                let orig = l.0.verrou().clone();
                let mut result = Vec::new();
                for _ in 0..*n { result.extend(orig.clone()); }
                Ok(Value::List(FariList::typee(result, l.type_liste())))
            }
            _ => crate::maths::operer(&BinOp::Mul, self, other).unwrap_or_else(|| Err(FariError::new(format!("Opération '*' invalide entre {} et {}", self.type_name(), other.type_name())))),
        }
    }

    pub fn div(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::Div, self, other) { return r; }
        if let Some(r) = crate::maths::operer(&BinOp::Div, self, other) { return r; }
        let b = other.to_number().ok_or_else(|| FariError::new("Division: nombre requis"))?;
        if b == 0.0 { return Err(FariError::new("Division par zéro.")); }
        let a = self.to_number().ok_or_else(|| FariError::new("Division: nombre requis"))?;
        Ok(Value::Float(a / b))
    }

    pub fn floor_div(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::FloorDiv, self, other) { return r; }
        if crate::maths::nouveau_type(self) || crate::maths::nouveau_type(other) {
            if let Some(r) = crate::maths::operer(&BinOp::FloorDiv, self, other) { return r; }
        }
        match (self, other) {
            (Value::Int(i64::MIN), Value::Int(-1)) => crate::maths::arith(&BinOp::FloorDiv, self, other),
            (Value::Int(a), Value::Int(b)) => {
                let (a, b) = (*a, *b);
                if b == 0 { return Err(FariError::new("Division entière par zéro.")); }
                // Division plancher : quotient tronqué, ajusté de -1 quand la
                // division n'est pas exacte et que les signes diffèrent
                // (floor(a/b)). Cohérente avec `modulo` ci-dessous.
                let q = a / b;
                let r = a % b;
                let q = if r != 0 && (r < 0) != (b < 0) { q - 1 } else { q };
                Ok(Value::Int(q))
            }
            _ => {
                let b = other.to_number().ok_or_else(|| FariError::new("//: nombre requis"))?;
                if b == 0.0 { return Err(FariError::new("Division entière par zéro.")); }
                let a = self.to_number().ok_or_else(|| FariError::new("//: nombre requis"))?;
                Ok(Value::Int((a / b).floor() as i64))
            }
        }
    }

    pub fn modulo(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::Mod, self, other) { return r; }
        if crate::maths::nouveau_type(self) || crate::maths::nouveau_type(other) {
            if let Some(r) = crate::maths::operer(&BinOp::Mod, self, other) { return r; }
        }
        match (self, other) {
            (Value::Int(_), Value::Int(-1)) => Ok(Value::Int(0)),
            (Value::Int(a), Value::Int(b)) => {
                let (a, b) = (*a, *b);
                if b == 0 { return Err(FariError::new("Modulo par zéro.")); }
                // Modulo plancher : le reste a le signe du diviseur, de sorte
                // que `a == (a // b) * b + (a % b)`.
                let r = a % b;
                let r = if r != 0 && (r < 0) != (b < 0) { r + b } else { r };
                Ok(Value::Int(r))
            }
            _ => {
                let b = other.to_number().ok_or_else(|| FariError::new("%: nombre requis"))?;
                if b == 0.0 { return Err(FariError::new("Modulo par zéro.")); }
                let a = self.to_number().ok_or_else(|| FariError::new("%: nombre requis"))?;
                let r = a % b;
                let r = if r != 0.0 && (r < 0.0) != (b < 0.0) { r + b } else { r };
                Ok(Value::Float(r))
            }
        }
    }

    pub fn pow(&self, other: &Value) -> Result<Value, FariError> {
        if let Some(r) = crate::science::operer(&BinOp::Pow, self, other) { return r; }
        if let Some(r) = crate::maths::operer(&BinOp::Pow, self, other) { return r; }
        let a = self.to_number().ok_or_else(|| FariError::new("**: nombre requis"))?;
        let b = other.to_number().ok_or_else(|| FariError::new("**: nombre requis"))?;
        Ok(Value::Float(fari_commun::nombres::puissance(a, b)))
    }

    pub fn neg(&self) -> Result<Value, FariError> {
        match self {
            Value::Int(n) if *n != i64::MIN => Ok(Value::Int(-n)),
            Value::Float(f) => Ok(Value::Float(-f)),
            Value::Int(_) | Value::Grand(_) | Value::Fraction(_) | Value::Complexe(_) => {
                crate::maths::nombre::oppose(self).ok_or_else(|| FariError::new("Négation impossible."))
            }
            Value::Sym(_) | Value::Matrice(_) => crate::maths::arith(&BinOp::Mul, &Value::Int(-1), self),
            Value::Musique(m) => crate::musique::valeur::oppose(m).unwrap_or_else(|| Err(FariError::new(format!("Négation impossible sur {}", self.type_name())))),
            Value::Science(s) => crate::science::oppose(s),
            _ => Err(FariError::new(format!("Négation impossible sur {}", self.type_name()))),
        }
    }

    /// Égalité, `faux` si elle est impossible à établir (structures
    /// circulaires) : pour les usages internes. `==` passe par [`Value::egal`].
    pub fn compare_eq(&self, other: &Value) -> bool {
        self.egal(other).unwrap_or(false)
    }

    /// Égalité de Fari (`==`). Structurelle pour les séquences et les dicts ;
    /// le même objet est toujours égal à lui-même. Deux structures
    /// circulaires distinctes dont la comparaison ne finirait pas : erreur
    /// [`STRUCTURE_CIRCULAIRE`].
    pub fn egal(&self, other: &Value) -> Result<bool, FariError> {
        if let Some(r) = crate::science::egal(self, other) { return Ok(r); }
        if matches!(self, Value::Musique(_)) || matches!(other, Value::Musique(_)) {
            return Ok(crate::musique::egal(self, other).or_else(|| crate::musique::egal(other, self)).unwrap_or(false));
        }
        if crate::maths::nouveau_type(self) || crate::maths::nouveau_type(other) {
            if let Some(r) = crate::maths::egal(self, other) { return Ok(r); }
        }
        // Séquences et dicts : éléments copiés sous le verrou, comparés sans
        // le tenir (`Arc::ptr_eq` : même objet → égal, sans rien parcourir).
        match (self, other) {
            (Value::List(a), Value::List(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) { return Ok(true); }
                return comparer_conteneurs(adresse(&a.0), adresse(&b.0), || seq_eq(&a.elements(), &b.elements()));
            }
            (Value::Stack(a), Value::Stack(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) { return Ok(true); }
                return comparer_conteneurs(adresse(&a.0), adresse(&b.0), || {
                    let (x, y) = (a.0.verrou().clone(), b.0.verrou().clone());
                    seq_eq(&x, &y)
                });
            }
            (Value::Queue(a), Value::Queue(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) { return Ok(true); }
                return comparer_conteneurs(adresse(&a.0), adresse(&b.0), || {
                    let x: Vec<Value> = a.0.verrou().iter().cloned().collect();
                    let y: Vec<Value> = b.0.verrou().iter().cloned().collect();
                    seq_eq(&x, &y)
                });
            }
            // Mêmes clés, mêmes valeurs (ordre indifférent).
            (Value::Dict(a), Value::Dict(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) { return Ok(true); }
                return comparer_conteneurs(adresse(&a.0), adresse(&b.0), || {
                    let (x, y) = (a.paires(), b.paires());
                    if x.len() != y.len() { return Ok(false); }
                    for (k, v) in &x {
                        match y.get(k) {
                            Some(w) if v.egal(w)? => {}
                            _ => return Ok(false),
                        }
                    }
                    Ok(true)
                });
            }
            _ => {}
        }
        Ok(match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
            (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Int(b)) => (*a as i64) == *b,
            (Value::Int(a), Value::Bool(b)) => *a == (*b as i64),
            (Value::Bytes(a), Value::Bytes(b)) => a == b,
            (Value::Intervalle(a), Value::Intervalle(b)) => a == b,
            // Égalité d'ensembles : mêmes éléments (les clés encodent str(val)).
            (Value::Set(a), Value::Set(b)) => Arc::ptr_eq(&a.0, &b.0) || {
                let x: Vec<String> = a.0.verrou().keys().cloned().collect();
                let b = b.0.verrou();
                x.len() == b.len() && x.iter().all(|k| b.contains_key(k))
            },
            // Instances sans __egal__ : égalité d'identité (même objet)
            (Value::Instance(a), Value::Instance(b)) => Arc::ptr_eq(&a.attrs, &b.attrs),
            // Fonctions : égalité d'identité
            (Value::Func(a), Value::Func(b)) => Arc::ptr_eq(a, b),
            // Cellules partagées / fils : égalité d'identité (même objet)
            (Value::Cellule(a), Value::Cellule(b)) => Arc::ptr_eq(a, b),
            (Value::Fil(a), Value::Fil(b)) => Arc::ptr_eq(a, b),
            _ => false,
        })
    }

    pub fn compare_lt(&self, other: &Value) -> Result<bool, FariError> {
        if let Some(r) = crate::science::inferieur(self, other) { return r; }
        if matches!(self, Value::Musique(_)) || matches!(other, Value::Musique(_)) {
            if let Some(r) = crate::musique::inferieur(self, other) { return r; }
        }
        if crate::maths::nouveau_type(self) || crate::maths::nouveau_type(other) {
            if let Some(r) = crate::maths::inferieur(self, other) { return r; }
        }
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Ok(a < b),
            (Value::Float(a), Value::Float(b)) => Ok(a < b),
            (Value::Int(a), Value::Float(b)) => Ok((*a as f64) < *b),
            (Value::Float(a), Value::Int(b)) => Ok(*a < (*b as f64)),
            (Value::Bool(a), Value::Bool(b)) => Ok(!a & b),
            (Value::Str(a), Value::Str(b)) => Ok(a < b),
            // Comparaison lexicographique des séquences (comme Python), sur
            // des copies des éléments. Même objet → pas « < ».
            (Value::List(a), Value::List(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) { return Ok(false); }
                comparer_conteneurs(adresse(&a.0), adresse(&b.0), || seq_lt(&a.elements(), &b.elements()))
            }
            (Value::Stack(a), Value::Stack(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) { return Ok(false); }
                comparer_conteneurs(adresse(&a.0), adresse(&b.0), || {
                    let (x, y) = (a.0.verrou().clone(), b.0.verrou().clone());
                    seq_lt(&x, &y)
                })
            }
            _ => Err(FariError::new(format!("Comparaison '<' invalide entre {} et {}", self.type_name(), other.type_name()))),
        }
    }

    pub fn index_get(&self, idx: &Value) -> Result<Value, FariError> {
        match self {
            Value::List(l) => {
                let list = l.0.verrou();
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let real_i = if raw < 0 { list.len() as i64 + raw } else { raw - 1 };
                list.get(real_i as usize).cloned()
                    .ok_or_else(|| FariError::new(format!("Index {} hors bornes.", idx.to_display())))
            }
            Value::Str(s) => {
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let chars: Vec<char> = s.chars().collect();
                let real_i = if raw < 0 { chars.len() as i64 + raw } else { raw - 1 };
                chars.get(real_i as usize)
                    .map(|c| Value::Str(c.to_string()))
                    .ok_or_else(|| FariError::new(format!("Index {} hors bornes.", idx.to_display())))
            }
            Value::Bytes(b) => {
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let real_i = if raw < 0 { b.len() as i64 + raw } else { raw - 1 };
                usize::try_from(real_i).ok().and_then(|i| b.get(i))
                    .map(|o| Value::Int(*o as i64))
                    .ok_or_else(|| FariError::new(format!("Index {} hors bornes ({} octets).", idx.to_display(), b.len())))
            }
            Value::Dict(d) => {
                d.0.verrou().get(&idx.clef()).cloned()
                    .ok_or_else(|| FariError::new(format!("Clé '{}' introuvable.", idx.to_display())))
            }
            Value::Matrice(m) => crate::maths::matrice::index_get(m, idx),
            // Comme l'ancien dict `fraction()` : f["num"], f["den"].
            Value::Fraction(q) => match idx {
                Value::Str(k) if matches!(k.as_str(), "num" | "numerateur") => Ok(crate::maths::nombre::entier(q.numer().clone())),
                Value::Str(k) if matches!(k.as_str(), "den" | "denominateur") => Ok(crate::maths::nombre::entier(q.denom().clone())),
                _ => Err(FariError::new("Une fraction n'a que f[\"num\"] et f[\"den\"] (ou numerateur(f), denominateur(f)).")),
            },
            Value::Musique(m) => crate::musique::valeur::indexer(m, idx),
            Value::Science(s) => crate::science::indexer(s, idx),
            _ => Err(FariError::new(format!("'{}' n'est pas indexable.", self.type_name()))),
        }
    }

    pub fn index_set(&self, idx: &Value, val: Value) -> Result<(), FariError> {
        match self {
            Value::List(l) => {
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let hors_bornes = |len: usize| FariError::new(format!("Index {} hors bornes (longueur {}).", idx.to_display(), len));
                let place = |len: usize| {
                    let i = if raw < 0 { len as i64 + raw } else { raw - 1 };
                    usize::try_from(i).ok().filter(|&i| i < len)
                };
                // L'indice d'abord, puis le type, verrou relâché : la valeur
                // peut être la liste elle-même (`l[1] <- l`), affichée dans
                // le message.
                if let Some(t) = l.type_liste() {
                    let len = l.0.verrou().len();
                    place(len).ok_or_else(|| hors_bornes(len))?;
                    verifier_element(t, &val, Endroit::new(OuElement::Index(&idx.to_display()), t), &Chemin::Racine)?;
                }
                let mut list = l.0.verrou();
                let len = list.len();
                let i = place(len).ok_or_else(|| hors_bornes(len))?;
                list[i] = val;
                Ok(())
            }
            Value::Dict(d) => d.poser_indice(idx, val),
            Value::Matrice(m) => crate::maths::matrice::index_set(m, idx, val),
            Value::Science(s) => crate::science::indexer_poser(s, idx, val),
            _ => Err(FariError::new(format!("'{}' n'est pas indexable.", self.type_name()))),
        }
    }

    pub fn deep_clone(&self) -> Value {
        self.copie_profonde(&mut Vec::new())
    }

    /// Copie profonde. `ancetres` : conteneurs en cours de copie (de la
    /// racine jusqu'ici) et leur copie. Un conteneur qui se contient renvoie
    /// à sa copie : la copie est circulaire de la même façon (sans cela, la
    /// copie ne finirait pas). Un conteneur seulement partagé (pas un
    /// ancêtre) est copié à chaque fois, comme avant.
    fn copie_profonde(&self, ancetres: &mut Vec<(usize, Value)>) -> Value {
        let deja = |id: usize, ancetres: &Vec<(usize, Value)>| {
            ancetres.iter().find(|(a, _)| *a == id).map(|(_, copie)| copie.clone())
        };
        match self {
            Value::List(l) => {
                let id = adresse(&l.0);
                if let Some(copie) = deja(id, ancetres) { return copie; }
                let copie = FariList::typee(Vec::new(), l.type_liste());
                ancetres.push((id, Value::List(copie.clone())));
                let items: Vec<Value> = l.elements().iter().map(|v| v.copie_profonde(ancetres)).collect();
                ancetres.pop();
                *copie.0.verrou() = items;
                Value::List(copie)
            }
            Value::Dict(d) => {
                let id = adresse(&d.0);
                if let Some(copie) = deja(id, ancetres) { return copie; }
                let copie = FariDict::type_sur(IndexMap::new(), d.type_dict());
                ancetres.push((id, Value::Dict(copie.clone())));
                let paires: IndexMap<String, Value> = d.paires().iter().map(|(k, v)| (k.clone(), v.copie_profonde(ancetres))).collect();
                ancetres.pop();
                *copie.0.paires.verrou() = paires;
                Value::Dict(copie)
            }
            Value::Set(s) => {
                let id = adresse(&s.0);
                if let Some(copie) = deja(id, ancetres) { return copie; }
                let copie = FariSet(Arc::new(Mutex::new(IndexMap::new())));
                ancetres.push((id, Value::Set(copie.clone())));
                let source = s.0.verrou().clone();
                let paires: IndexMap<String, Value> = source.iter().map(|(k, v)| (k.clone(), v.copie_profonde(ancetres))).collect();
                ancetres.pop();
                *copie.0.verrou() = paires;
                Value::Set(copie)
            }
            Value::Instance(inst) => {
                let id = adresse(&inst.attrs);
                if let Some(copie) = deja(id, ancetres) { return copie; }
                let copie = FariInstance { class_name: inst.class_name.clone(), attrs: Arc::new(Mutex::new(IndexMap::new())) };
                ancetres.push((id, Value::Instance(copie.clone())));
                let source = inst.attrs.verrou().clone();
                let attrs: IndexMap<String, Value> = source.iter().map(|(k, v)| (k.clone(), v.copie_profonde(ancetres))).collect();
                ancetres.pop();
                *copie.attrs.verrou() = attrs;
                Value::Instance(copie)
            }
            Value::Matrice(m) => {
                let copie = m.0.verrou().clone();
                copie.en_valeur()
            }
            Value::Musique(m) => crate::musique::valeur::copie(m),
            Value::Science(s) => crate::science::copie(s),
            other => other.clone(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_display())
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.compare_eq(other)
    }
}

/// Égalité élément par élément de deux séquences.
fn seq_eq(a: &[Value], b: &[Value]) -> Result<bool, FariError> {
    if a.len() != b.len() { return Ok(false); }
    for (x, y) in a.iter().zip(b.iter()) {
        if !x.egal(y)? { return Ok(false); }
    }
    Ok(true)
}

/// Comparaison lexicographique « a < b » de deux séquences (sémantique Python).
fn seq_lt(a: &[Value], b: &[Value]) -> Result<bool, FariError> {
    for (x, y) in a.iter().zip(b.iter()) {
        if x.egal(y)? { continue; }
        return x.compare_lt(y);
    }
    // Préfixe commun : la plus courte est « inférieure »
    Ok(a.len() < b.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_texte_multiplicateur_negatif_ne_panique_pas() {
        // Panique avant correction (« capacity overflow » dans String::repeat).
        let r = Value::Str("ab".to_string()).mul(&Value::Int(-1)).expect("ne doit pas paniquer");
        assert!(matches!(r, Value::Str(ref s) if s.is_empty()));
    }

    #[test]
    fn mul_texte_multiplicateur_positif_ok() {
        let r = Value::Str("ab".to_string()).mul(&Value::Int(3)).expect("valide");
        assert!(matches!(r, Value::Str(ref s) if s == "ababab"));
    }
}
