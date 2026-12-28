//! Abaissement : programme Fari (AST annoté, analysé) → IR (`fari-ir`).
//!
//! Chaque construction reproduit l'interpréteur : ordre d'évaluation,
//! erreurs (message et ligne), règles des valeurs. Les variables typées
//! (`entier`, `reel`, `bool`) vivent en registres ; les autres sont des
//! valeurs dynamiques gérées par la runtime.

use std::collections::HashMap;

use fari_ir as fir;
use fir::{Constante, Fin, Instr, Lieu, SiEchec, Type};

use super::analyse::{non_pris, Analyse, Erreur, Ou};
use crate::ast::{AssignTarget, BinOp, CatchHandler, Expr, Param, Stmt, UnOp};
use crate::typage::{est_statique, statique_de, Statique};
use fari_commun::types_liste::{TypeConteneur, TypeElement, TypeListe};

mod dicts;
mod ecrit;
mod listes;
use listes::SansType;

/// Ce qu'une valeur doit être à un endroit annoté.
#[derive(Clone, Copy)]
enum Cible<'a> {
    /// `entier`, `reel`, `bool`, `texte` : vérifié et représenté selon le type.
    Statique(Statique),
    /// Autre annotation (`nombre`, `quelconque`…) : vérifiée, dynamique.
    Annotation(&'a str),
    /// Sans annotation.
    Libre,
}

fn cible_de(annotation: Option<&str>) -> Cible<'_> {
    match annotation {
        Some(t) if est_statique(t) => Cible::Statique(statique_de(Some(t))),
        Some(t) => Cible::Annotation(t),
        None => Cible::Libre,
    }
}

/// Type IR d'une valeur selon sa cible. Un texte, une liste ou un
/// dictionnaire typé est une valeur de la runtime, sauf sans runtime
/// (`autonome`).
fn type_de_cible(c: Cible, autonome: bool) -> Type {
    match c {
        Cible::Statique(Statique::Entier) => Type::Entier,
        Cible::Statique(Statique::Reel) => Type::Reel,
        Cible::Statique(Statique::Bool) => Type::Bool,
        Cible::Statique(Statique::Texte) if autonome => Type::Texte,
        Cible::Annotation(a) if autonome => match TypeConteneur::de_annotation(a) {
            Some(TypeConteneur::Liste(t)) => listes::type_de(t),
            Some(TypeConteneur::Dict(t)) => dicts::type_de(t),
            None => Type::Dyn,
        },
        _ => Type::Dyn,
    }
}

/// Résultat d'une expression.
#[derive(Clone, Copy)]
struct Val {
    local: fir::Local,
    /// Local neuf (pas celui d'une variable) : peut devenir une variable.
    temporaire: bool,
    /// Entier écrit en chiffres, connu.
    entier: Option<i64>,
}

impl Val {
    fn temp(local: fir::Local) -> Val {
        Val { local, temporaire: true, entier: None }
    }
}

#[derive(Clone, Copy)]
struct Var {
    local: fir::Local,
    /// Type statique déclaré : chaque affectation est vérifiée.
    typee: Option<Statique>,
    /// Conteneur typé déclaré (`liste[entier]`, `liste[liste[entier]]`,
    /// `dict[texte, entier]`…) : chaque affectation est vérifiée, un
    /// conteneur neuf y naît typé.
    conteneur: Option<TypeConteneur>,
}

/// Type d'une annotation `liste[T]`, `liste[liste[T]]`, `dict[texte, V]`…
fn conteneur_de(annotation: Option<&str>) -> Option<TypeConteneur> {
    annotation.and_then(TypeConteneur::de_annotation)
}

/// Endroit `lieu` annoté du type `t`.
fn a_l_endroit(t: TypeConteneur, lieu: Lieu) -> fir::ContexteListe {
    fir::ContexteListe::Connu { type_conteneur: t.code(), lieu }
}

/// Ce qui crée une liste ou un dictionnaire neuf, à l'endroit où
/// l'interpréteur le ferait naître typé (`eval_attendu`).
#[derive(Clone, Copy)]
enum Creatrice {
    Non,
    /// `profonde` : `copie_profonde(u)`, dont toutes les listes sont neuves.
    Oui { profonde: bool },
    /// `nom(…)` d'une prédéfinie créatrice, que cache une variable visible :
    /// créatrice seulement si la variable ne contient pas une fonction.
    SaufVariable { variable: fir::Local, profonde: bool },
}

/// Ce que deviennent les branches d'un `?:`.
#[derive(Clone, Copy)]
enum Branches {
    Simples,
    /// Sans runtime : à un endroit annoté `liste[T]` ou `dict[texte, V]`.
    Liste(fir::ContexteListe),
    /// Avec runtime : en route vers une place qui peut être typée (voir
    /// [`Corps::expr_marquee`]).
    Marquees,
    /// Avec runtime : comme [`Branches::Marquees`], la place pouvant être un
    /// `dict[texte, V]` (voir [`Corps::expr_conteneur`]).
    Conteneurs,
}

/// Ce que produit une compréhension.
#[derive(Clone, Copy)]
enum Produit<'e> {
    Liste(&'e Expr),
    /// Liste en route vers une place qui peut être typée : ses éléments
    /// sont marqués (voir [`Corps::expr_marquee`]).
    ListeMarquee(&'e Expr),
    Dict(&'e Expr, &'e Expr),
    /// Dictionnaire en route vers une place qui peut être typée (voir
    /// [`Corps::expr_conteneur`]).
    DictMarque(&'e Expr, &'e Expr),
}

/// Parcours des éléments d'une valeur (`por cadhuna`, compréhension).
#[derive(Clone, Copy)]
struct Parcours {
    /// Les éléments, pris au départ.
    liste: fir::Local,
    /// Indice (à partir de 0) de l'élément du tour.
    k: fir::Local,
    element: fir::Local,
    test: fir::Bloc,
    suivant: fir::Bloc,
    sortie: fir::Bloc,
}

struct Boucle {
    continuer: fir::Bloc,
    sortie: fir::Bloc,
    /// Nombre de [`Final`] au début de la boucle : `cessar` et `avant`
    /// exécutent ceux d'au-dessus.
    finaux: usize,
}

/// Ce qu'une sortie anticipée (`rendre`, `cessar`, `avant`) doit faire en
/// traversant un `assaier`.
#[derive(Clone)]
enum Final<'p> {
    /// Le `finalement` d'un `assaier` englobant : son corps, et l'état au
    /// début de l'`assaier` (portées, boucles, où vont les erreurs).
    Corps { corps: &'p [Stmt], portees: usize, boucles: usize, cible: Option<fir::Bloc> },
    /// Une erreur mise de côté pendant un `finalement` : à libérer si l'on
    /// en sort autrement qu'en la remettant.
    Oubli(fir::Local),
}

/// Ce qui est commun à toutes les fonctions.
struct Partage<'a, 'p> {
    m: fir::Module,
    analyse: &'a Analyse<'p>,
    ids: Vec<fir::FonctionId>,
    /// Par fonction : les variables du niveau principal qu'elle copie, et la
    /// variable globale où le programme les dépose à sa définition.
    captures: Vec<Vec<(String, u32)>>,
    /// Par fonction employée comme valeur : sa porte d'entrée, et la
    /// variable globale de son objet fonction (créé à sa définition).
    objets: Vec<Option<(fir::FonctionId, u32)>>,
    /// Fermetures déjà abaissées : leur porte et les noms qu'elles copient
    /// (dans l'ordre de leurs copies).
    fermetures: HashMap<usize, (fir::FonctionId, Vec<String>)>,
    /// Sans runtime (niveau 4) : chaque construction qui en demande une est
    /// refusée ; la première (dans l'ordre des lignes) est gardée.
    autonome: bool,
    refus: Option<Erreur>,
    /// Précision du refus gardé : un plus précis de la même ligne le
    /// remplace.
    refus_generique: Precision,
    /// Par fonction, sans runtime : elle ne rend rien (aucun `rend`, aucun
    /// `rendre` d'une valeur) ; son résultat (nul) ne sert pas.
    procedures: Vec<bool>,
    /// Par fonction, sans runtime : le type des variables du niveau principal
    /// visibles à sa définition (relevé par un premier abaissement du niveau
    /// principal), pour typer les copies qu'elle en fait.
    types_avant: Vec<HashMap<String, Type>>,
    /// Premier abaissement du niveau principal : seulement relever
    /// `types_avant`.
    releve: bool,
}

impl Partage<'_, '_> {
    /// Sans runtime : note un refus à la ligne `ligne` (0 : sans ligne,
    /// gardé seulement faute d'autre).
    fn refuser(&mut self, ligne: usize, message: impl Into<String>) {
        self.noter_refus(ligne, message.into(), Precision::Precis);
    }

    fn noter_refus(&mut self, ligne: usize, message: String, generique: Precision) {
        if !self.autonome {
            return;
        }
        let rang = |l: usize| if l == 0 { usize::MAX } else { l };
        let remplace = match &self.refus {
            None => true,
            Some(r) => rang(ligne) < rang(r.ligne) || (ligne == r.ligne && generique < self.refus_generique),
        };
        if remplace {
            self.refus = Some(Erreur::nouvelle(ligne, message));
            self.refus_generique = generique;
        }
    }
}

/// Sans runtime, précision d'un refus : à la même ligne, un plus précis
/// remplace un moins précis.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precision {
    /// Une construction nommée, avec ce qu'il faudrait écrire.
    Precis,
    /// Selon l'instruction dynamique (`refus_generique`).
    Generique,
    /// Faute de mieux.
    Faible,
}

/// Fin des messages de refus du niveau 4.
const SANS_RUNTIME: &str = "pas encore pris en charge sans runtime (niveau 4)";

/// Types permis sans runtime, dans les indices des refus d'annotation.
const TYPES_SANS_RUNTIME: &str = "entier, reel, bool, texte, une liste typée (liste[entier], liste[liste[texte]]…) ou un \
                                  dictionnaire typé (dict[texte, entier]…)";

/// Les autres types permis sans runtime, après « écrivez « x: entier » ».
const AUTRES_TYPES: &str = "ou reel, bool, texte, une liste typée : liste[entier], liste[liste[texte]]…, ou un dictionnaire \
                            typé : dict[texte, entier]…";

/// Refus d'une instruction dynamique sans cas particulier. `None` pour les
/// conversions entre valeurs typées et dynamiques : l'instruction qui
/// produit ou emploie la valeur dynamique est refusée, plus précisément.
fn refus_generique(i: &Instr) -> Option<String> {
    use Instr::*;
    let quoi = match i {
        Emballer { .. } | Deballer { .. } | Verite { .. } => return None,
        NaitreListe { .. } | MarquerListe { .. } | EffacerMarques { .. } | ControlerMarques { .. } => "les listes typées",
        Constante { val: fir::Constante::Nul, .. } => "la valeur nul",
        Constante { .. } | EnTexte { .. } => "les textes (hors de ceux écrits dans « dist »)",
        GrandLitteral { .. } => "les entiers sans limite",
        Liste { .. } | Dict { .. } | DictPoser { .. } | DictNoterCle { .. } | Indexer { .. } | IndexerEcrire { .. } | Tranche { .. }
        | TrancheEcrire { .. } | Elements { .. } | Longueur { .. } | Element { .. } | Ajouter { .. } | Contient { .. } => {
            "les listes, les dictionnaires et les parcours"
        }
        Predefinie { .. } => "les fonctions prédéfinies",
        Methode { .. } => "les méthodes",
        LireGlobale { .. } | EcrireGlobale { .. } | Capture { .. } => "les copies des variables du niveau principal",
        Fermeture { .. } | AppelValeur { .. } | LireArgument { .. } | EcrireResultat { .. } => {
            "les fonctions employées comme valeurs"
        }
        PrendreErreur { .. } => "« assaier »",
        LeverValeur { .. } => "« lever » d'autre chose qu'un texte écrit",
        BorneDe { .. } => "une borne de « de » qui n'est pas un entier",
        _ => "une valeur sans type (variable, paramètre ou résultat sans annotation, ou mélange de types)",
    };
    Some(format!("{quoi} : {SANS_RUNTIME}."))
}

/// Fonctions prédéfinies des nombres prises en charge sans runtime.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Numerique {
    Abs,
    /// `min` (vrai) ou `max`.
    MinMax(bool),
    /// `plancher`, `plafond`, `troncature`.
    Arrondi(fir::FonctionReelle),
    Arrondir,
    Racine,
    Signe,
    Entier,
    Reel,
}

impl Numerique {
    /// Selon la table des prédéfinies de la runtime (mêmes noms et alias).
    fn de(nom: &str) -> Option<Numerique> {
        use fari_abi::predefinie::{numero, Fonction as F, NOMS};
        Some(match NOMS[numero(nom)? as usize].1 {
            F::Abs => Numerique::Abs,
            F::Min => Numerique::MinMax(true),
            F::Max => Numerique::MinMax(false),
            F::Troncature => Numerique::Arrondi(fir::FonctionReelle::Tronque),
            F::Arrondir => Numerique::Arrondir,
            F::Racine => Numerique::Racine,
            F::Entier => Numerique::Entier,
            F::Reel => Numerique::Reel,
            F::Usuelle => match nom {
                "plancher" | "floor" | "partie_entiere" => Numerique::Arrondi(fir::FonctionReelle::Plancher),
                "plafond" | "ceil" => Numerique::Arrondi(fir::FonctionReelle::Plafond),
                "signe" => Numerique::Signe,
                _ => return None,
            },
            _ => return None,
        })
    }
}

/// Une fonction rend-elle une valeur (`rendre expression`, hors des
/// fonctions qu'elle définit) ?
fn rend_une_valeur(corps: &[Stmt]) -> bool {
    corps.iter().any(|s| match s {
        Stmt::Return { value, .. } => value.is_some(),
        Stmt::If { branches, else_body, .. } => {
            branches.iter().any(|(_, b)| rend_une_valeur(b)) || else_body.as_deref().is_some_and(rend_une_valeur)
        }
        Stmt::While { body, .. } | Stmt::ForEach { body, .. } | Stmt::ForRange { body, .. } => rend_une_valeur(body),
        Stmt::Try { body, handlers, finally_body, .. } => {
            rend_une_valeur(body)
                || handlers.iter().any(|h| rend_une_valeur(&h.body))
                || finally_body.as_deref().is_some_and(rend_une_valeur)
        }
        _ => false,
    })
}

/// Nom d'un type IR dans les messages.
fn nom_type(t: Type) -> std::borrow::Cow<'static, str> {
    std::borrow::Cow::Borrowed(match t {
        Type::Entier => "entier",
        Type::Reel => "reel",
        Type::Bool => "bool",
        Type::Texte => "texte",
        Type::Liste(e) => return listes::annotation(e),
        Type::Dict(e) => return dicts::annotation(e),
        Type::Dyn => "sans type",
    })
}

/// Sans runtime : refus des paramètres et du résultat de la fonction `f`
/// qui ne sont pas des entiers, des réels, des booléens, des textes, des
/// listes typées (`liste[entier]`…) ou des dictionnaires typés.
fn refuser_signature(s: &mut Partage, f: &super::analyse::Fonction) {
    let nom = super::modules::sans_marques(f.nom);
    for p in f.params {
        let message = match (cible_de(p.type_ann.as_deref()), p.type_ann.as_deref()) {
            (Cible::Statique(_), _) => continue,
            (_, Some(a)) if TypeConteneur::de_annotation(a).is_some() => continue,
            (_, Some(a)) => format!(
                "le paramètre « {} » de « {nom} » est annoté « {a} » : sans runtime, écrivez {TYPES_SANS_RUNTIME}.", p.name),
            (_, None) => format!(
                "le paramètre « {} » de « {nom} » n'a pas de type : écrivez « {}: entier » ({AUTRES_TYPES}).", p.name, p.name),
        };
        s.refuser(f.ligne, message);
    }
    match f.ret_type {
        Some("entier" | "reel" | "bool" | "texte") => {}
        Some(a) if TypeConteneur::de_annotation(a).is_some() => {}
        Some(a) => s.refuser(f.ligne, format!(
            "« {nom} » rend « {a} » : sans runtime, écrivez « rend entier » ({AUTRES_TYPES}).")),
        None if rend_une_valeur(f.corps) => s.refuser(f.ligne, format!(
            "« {nom} » rend une valeur sans en déclarer le type : écrivez « rend entier » ({AUTRES_TYPES}).")),
        None => {}
    }
    if f.valeur_prise {
        s.refuser(f.ligne, format!("« {nom} » est employée comme valeur : les fonctions valeurs sont {SANS_RUNTIME}."));
    }
}

pub fn abaisser<'p>(programme: &'p [Stmt], analyse: &Analyse<'p>, fichier: &str) -> Result<fir::Module, Erreur> {
    abaisser_en(programme, analyse, fichier, false).map(|(m, _)| m)
}

/// Abaissement sans runtime (niveau 4). `Ok(Err(refus))` : le programme
/// demande la runtime ; le refus nomme sa première construction qui en
/// demande une, et ce qu'il faudrait écrire.
pub fn abaisser_autonome<'p>(programme: &'p [Stmt], analyse: &Analyse<'p>, fichier: &str) -> Result<Result<fir::Module, Erreur>, Erreur> {
    let (m, refus) = abaisser_en(programme, analyse, fichier, true)?;
    Ok(match refus {
        Some(r) => Err(r),
        None => Ok(m),
    })
}

fn abaisser_en<'p>(programme: &'p [Stmt], analyse: &Analyse<'p>, fichier: &str, autonome: bool) -> Result<(fir::Module, Option<Erreur>), Erreur> {
    let mut s = Partage {
        m: fir::Module::default(),
        analyse,
        ids: Vec::new(),
        captures: vec![Vec::new(); analyse.fonctions.len()],
        objets: vec![None; analyse.fonctions.len()],
        fermetures: HashMap::new(),
        autonome,
        refus: None,
        refus_generique: Precision::Precis,
        procedures: vec![false; analyse.fonctions.len()],
        types_avant: vec![HashMap::new(); analyse.fonctions.len()],
        releve: false,
    };
    s.m.fichier = s.m.texte(fichier);
    // Fonctions : d'abord leurs signatures (pour les appels), puis leurs corps.
    for f in &analyse.fonctions {
        let mut params: Vec<Type> = f.params.iter().map(|p| type_de_cible(cible_de(p.type_ann.as_deref()), autonome)).collect();
        // Avec des valeurs par défaut : un dernier paramètre caché, le
        // nombre d'arguments reçus.
        if a_des_defauts(f) {
            params.push(Type::Entier);
        }
        let mut retour = Some(type_de_cible(cible_de(f.ret_type), autonome));
        if autonome {
            refuser_signature(&mut s, f);
            if f.ret_type.is_none() && !rend_une_valeur(f.corps) {
                retour = None;
                s.procedures[s.ids.len()] = true;
            }
        }
        let id = s.m.ajouter(fir::Fonction::nouvelle(f.nom, &params, retour));
        s.ids.push(id);
    }
    // Fonctions employées comme valeurs : une porte d'entrée et une
    // variable globale pour leur objet.
    for (i, f) in analyse.fonctions.iter().enumerate() {
        if f.valeur_prise {
            let cible = s.ids[i];
            let porte = porte(&mut s, f.nom, f.params, cible, false)?;
            let globale = s.m.globales.len() as u32;
            s.m.globales.push(Type::Dyn);
            s.objets[i] = Some((porte, globale));
        }
    }
    // Sans runtime, une fonction qui lit une variable du niveau principal en
    // fait une copie typée : le type de la variable vient d'un premier
    // abaissement du niveau principal, aussitôt oublié (ses erreurs aussi :
    // le vrai les redonnera, dans l'ordre).
    if autonome && analyse.fonctions.iter().any(|f| !f.liees_avant.is_empty()) {
        let (m, refus, generique, fermetures) = (s.m.clone(), s.refus.clone(), s.refus_generique, s.fermetures.clone());
        s.releve = true;
        let _ = Corps::principale(&mut s, programme);
        s.releve = false;
        (s.m, s.refus, s.refus_generique, s.fermetures) = (m, refus, generique, fermetures);
    }
    for i in 0..analyse.fonctions.len() {
        let corps = Corps::fonction(&mut s, i)?;
        let id = s.ids[i];
        s.m.fonctions[id.0 as usize] = corps;
    }
    let principale = Corps::principale(&mut s, programme)?;
    s.m.principale = s.m.ajouter(principale);
    Ok((s.m, s.refus))
}

struct Corps<'s, 'a, 'p> {
    s: &'s mut Partage<'a, 'p>,
    f: fir::Fonction,
    bloc: fir::Bloc,
    portees: Vec<HashMap<String, Var>>,
    boucles: Vec<Boucle>,
    /// Ce qui est abaissé : le niveau principal, une fonction, une fermeture.
    ou: Ou,
    /// Dans une fermeture : les noms qu'elle copie, dans l'ordre de ses copies.
    copies: Vec<String>,
    /// Fin du corps sans `rendre` (et `cessar`/`avant` hors boucle).
    fin_implicite: Option<fir::Bloc>,
    /// Lectures des copies du niveau principal, placées en tête de la fonction.
    prologue: Vec<Instr>,
    /// Ligne de l'instruction en cours (celle des erreurs).
    ligne: usize,
    /// Où va une erreur : le bloc `si damno` (ou `finalement`) de
    /// l'`assaier` en cours ; `None` : elle remonte.
    cible_erreur: Option<fir::Bloc>,
    /// Les `finalement` traversés par une sortie anticipée, du plus
    /// extérieur au plus intérieur.
    finaux: Vec<Final<'p>>,
    /// Au niveau principal : position de l'instruction en cours parmi
    /// celles du niveau principal.
    position: usize,
    /// Sans runtime : entiers de 64 bits mais sans type (variables de boucle
    /// `de`, copies du niveau principal, résultats de fonctions
    /// prédéfinies), par local, pour le message qui refuse d'en calculer.
    libres: HashMap<fir::Local, Libre>,
    /// Sans runtime : entiers en attente (`plancher(x)` d'un réel,
    /// `abs(n)`…), par local (jamais écrit) donné à la conversion vers un
    /// `entier` typé, seule à savoir les prendre.
    attentes: HashMap<fir::Local, Attente>,
    /// Sans runtime : listes neuves sans type d'éléments (écrites hors d'un
    /// endroit annoté `liste[T]`), par local ; employées sur-le-champ, jamais
    /// rangées (voir `listes`).
    sans_type: HashMap<fir::Local, SansType>,
    /// Sans runtime : affectation `obj[index] <- valeur` dont la valeur est en
    /// cours, pour le message qui en refuse le calcul.
    ecriture: Option<(&'p Expr, &'p Expr, &'p Expr)>,
}

/// Origine d'un entier sans type, sans runtime.
#[derive(Clone, Debug)]
enum Libre {
    /// Variable d'une boucle `de` sans annotation.
    Boucle(String),
    /// Variable d'un parcours (`por cadhuna`).
    Parcours(String),
    /// Copie d'une variable du niveau principal dans une fonction.
    Copie { nom: String, fonction: String },
    /// Résultat d'une fonction prédéfinie.
    Resultat(String),
    /// Élément lu d'une liste (`l[i]`, `l.pop()`).
    Element,
    /// Valeur lue d'un dictionnaire (`d[k]`, `d.obtenir(k, …)`).
    Valeur,
}

/// Entier dont la valeur n'existe qu'une fois convertie en `entier` typé :
/// sans limite dans l'interpréteur, il donne à la conversion l'erreur
/// « entier trop grand » (ou, pour un réel infini ou NaN, « type 'entier'
/// attendu ») s'il ne tient pas en 64 bits.
#[derive(Clone, Copy, Debug)]
enum Attente {
    /// Réel déjà arrondi à un entier (`Reel`), ou infini, ou NaN.
    DeReel(fir::Local),
    /// `abs(n)` (`Entier`) : trop grand pour -2⁶³.
    Absolu(fir::Local),
}

impl<'s, 'a, 'p> Corps<'s, 'a, 'p> {
    fn fonction(s: &'s mut Partage<'a, 'p>, i: usize) -> Result<fir::Fonction, Erreur> {
        let info = &s.analyse.fonctions[i];
        let f = s.m.fonctions[s.ids[i].0 as usize].clone();
        let mut params = HashMap::new();
        for (n, p) in info.params.iter().enumerate() {
            let typee = p.type_ann.as_deref().filter(|t| est_statique(t)).map(|t| statique_de(Some(t)));
            params.insert(p.name.clone(), Var { local: fir::Local(n as u32), typee, conteneur: conteneur_de(p.type_ann.as_deref()) });
        }
        let corps_ast = info.corps;
        let info_ligne = info.ligne;
        let c = Corps {
            s,
            f,
            bloc: fir::Bloc(0),
            portees: vec![params],
            boucles: Vec::new(),
            ou: Ou::Fonction(i),
            copies: Vec::new(),
            fin_implicite: None,
            prologue: Vec::new(),
            ligne: info.ligne,
            cible_erreur: None,
            finaux: Vec::new(),
            position: 0,
            libres: HashMap::new(),
            attentes: HashMap::new(),
            sans_type: HashMap::new(),
            ecriture: None,
        };
        c.corps_de_fonction(corps_ast, info_ligne)
    }

    /// Fermeture `k`, qui copie les variables `copies` : son premier
    /// paramètre (caché) est la fonction elle-même, d'où elle lit ses copies.
    fn fermeture(s: &'s mut Partage<'a, 'p>, k: usize, id: fir::FonctionId, copies: Vec<String>) -> Result<fir::Fonction, Erreur> {
        let info = &s.analyse.fermetures[k];
        let f = s.m.fonctions[id.0 as usize].clone();
        let mut params = HashMap::new();
        for (n, p) in info.params.iter().enumerate() {
            let typee = p.type_ann.as_deref().filter(|t| est_statique(t)).map(|t| statique_de(Some(t)));
            params.insert(p.name.clone(), Var { local: fir::Local(n as u32 + 1), typee, conteneur: conteneur_de(p.type_ann.as_deref()) });
        }
        let (corps_ast, ligne) = (info.corps, info.ligne);
        let c = Corps {
            s,
            f,
            bloc: fir::Bloc(0),
            portees: vec![params],
            boucles: Vec::new(),
            ou: Ou::Fermeture(k),
            copies,
            fin_implicite: None,
            prologue: Vec::new(),
            ligne,
            cible_erreur: None,
            finaux: Vec::new(),
            position: 0,
            libres: HashMap::new(),
            attentes: HashMap::new(),
            sans_type: HashMap::new(),
            ecriture: None,
        };
        c.corps_de_fonction(corps_ast, ligne)
    }

    /// Corps d'une fonction ou d'une fermeture : valeurs par défaut,
    /// instructions, fin sans `rendre`.
    fn corps_de_fonction(self, corps_ast: &'p [Stmt], ligne: usize) -> Result<fir::Fonction, Erreur> {
        let mut c = self;
        let fin = c.f.bloc();
        c.fin_implicite = Some(fin);
        if c.params().iter().any(|p| p.default.is_some()) {
            c.valeurs_par_defaut()?;
        }
        c.ligne = ligne;
        c.bloc_ast(corps_ast)?;
        c.terminer(Fin::Saut(fin));
        // Fin sans `rendre` : nul, vérifié si la fonction est typée (erreur
        // sans ligne : celle de l'appel sera notée).
        c.aller(fin);
        c.ligne = 0;
        c.rendre_nul()?;
        c.sans_attente()?;
        let mut f = c.f;
        let prologue = std::mem::take(&mut c.prologue);
        f.blocs[0].instrs.splice(0..0, prologue);
        Ok(f)
    }

    fn principale(s: &'s mut Partage<'a, 'p>, programme: &'p [Stmt]) -> Result<fir::Fonction, Erreur> {
        let mut c = Corps {
            s,
            f: fir::Fonction::nouvelle("principale", &[], None),
            bloc: fir::Bloc(0),
            portees: vec![HashMap::new()],
            boucles: Vec::new(),
            ou: Ou::Principal,
            copies: Vec::new(),
            fin_implicite: None,
            prologue: Vec::new(),
            ligne: 0,
            cible_erreur: None,
            finaux: Vec::new(),
            position: 0,
            libres: HashMap::new(),
            attentes: HashMap::new(),
            sans_type: HashMap::new(),
            ecriture: None,
        };
        for (position, st) in programme.iter().enumerate() {
            c.position = position;
            if let Stmt::FuncDef { name, line, .. } = st {
                // Définition : les variables que la fonction copie sont
                // déposées dans ses variables globales.
                c.ligne = *line;
                let f = c.s.analyse.index[name.as_str()];
                if c.s.releve {
                    // Premier abaissement : le type des variables visibles.
                    let mut types = HashMap::new();
                    for p in &c.portees {
                        for (nom, var) in p {
                            types.insert(nom.clone(), c.type_de(var.local));
                        }
                    }
                    c.s.types_avant[f] = types;
                }
                for (nom, g) in c.s.captures[f].clone() {
                    let var = c.lexical(&nom).ok_or_else(|| Erreur::nouvelle(*line, format!(
                        "incohérence interne : « {nom} », copiée par « {name} », est introuvable")))?;
                    let typee = c.s.m.globales[g as usize];
                    if typee == Type::Dyn {
                        let d = c.en_dyn(Val { local: var.local, temporaire: false, entier: None });
                        c.emettre(Instr::EcrireGlobale { globale: g, src: d.local });
                    } else if c.type_de(var.local) == typee {
                        // Sans runtime : la copie typée, faite à la définition.
                        c.emettre(Instr::EcrireGlobale { globale: g, src: var.local });
                    } else {
                        return Err(Erreur::nouvelle(*line, format!(
                            "incohérence interne : « {nom} », copiée par « {name} », a changé de type")));
                    }
                }
                // Employée comme valeur : son objet fonction (un seul : `f == f`).
                if let Some((porte, g)) = c.s.objets[f] {
                    let info = &c.s.analyse.fonctions[f];
                    let (nom, params) = (info.nom, info.params);
                    let nom = c.texte(nom);
                    let listes = c.texte_listes(params);
                    let dst = c.f.local(Type::Dyn);
                    c.emettre(Instr::Fermeture { dst, porte, nom, nb_params: params.len() as u32, captures: Vec::new(), listes });
                    c.emettre(Instr::EcrireGlobale { globale: g, src: dst });
                }
            } else {
                c.stmt(st)?;
                c.controler_marques();
            }
        }
        c.terminer(Fin::Rendre(None));
        c.sans_attente()?;
        Ok(c.f)
    }

    /// Tout entier en attente a été converti (sinon son local, jamais écrit,
    /// serait lu).
    fn sans_attente(&self) -> Result<(), Erreur> {
        if self.attentes.is_empty() {
            return Ok(());
        }
        Err(Erreur::nouvelle(self.ligne, "incohérence interne (entier en attente non converti) : merci de signaler ce programme."))
    }

    // ─── Blocs et instructions IR ─────────────────────────────────────────

    fn emettre(&mut self, i: Instr) {
        let globale_dyn = matches!(&i, Instr::LireGlobale { globale, .. } | Instr::EcrireGlobale { globale, .. }
            if self.s.m.globales[*globale as usize] == Type::Dyn);
        if self.s.autonome && (i.dynamique() || globale_dyn) {
            if let Some(m) = refus_generique(&i) {
                self.s.noter_refus(self.ligne, m, Precision::Generique);
            }
        }
        self.f.blocs[self.bloc.0 as usize].instrs.push(i);
    }

    /// Sans runtime : refuse la construction de la ligne en cours.
    fn refuser(&mut self, message: impl Into<String>) {
        self.s.refuser(self.ligne, message);
    }

    /// `rendre` sans valeur, ou fin du corps : nul, vérifié si la fonction
    /// est typée. Sans runtime, l'erreur d'une fonction typée est connue
    /// dès la compilation (le message de la runtime, sans valeur à afficher).
    fn rendre_nul(&mut self) -> Result<(), Erreur> {
        if self.s.autonome {
            if let Ou::Fonction(f) = self.ou {
                if self.s.procedures[f] {
                    self.terminer(Fin::Rendre(None));
                    return Ok(());
                }
                let ret = self.s.analyse.fonctions[f].ret_type;
                if let Some(attendu) = ret.filter(|a| matches!(*a, "entier" | "reel" | "bool" | "texte") || TypeConteneur::de_annotation(a).is_some()) {
                    let fonction = super::modules::sans_marques(self.s.analyse.fonctions[f].nom);
                    let message = fari_runtime::messages::mauvais_type(
                        fari_runtime::messages::Lieu::Retour { fonction: &fonction }, attendu, "noient", "nul");
                    let echec = self.echec();
                    self.lever_message(&message, echec);
                    return Ok(());
                }
            }
        }
        let nul = self.constante(Constante::Nul, Type::Dyn);
        let r = self.retour(nul)?;
        self.terminer(Fin::Rendre(Some(r.local)));
        Ok(())
    }

    /// Termine le bloc courant ; la suite (inaccessible) va dans un bloc neuf.
    fn terminer(&mut self, fin: Fin) {
        self.f.blocs[self.bloc.0 as usize].fin = fin;
        self.bloc = self.f.bloc();
    }

    fn aller(&mut self, b: fir::Bloc) {
        self.bloc = b;
    }

    fn echec(&self) -> SiEchec {
        self.echec_a(self.ligne)
    }

    /// Échec noté à la ligne `ligne`, vers le `si damno` en cours s'il y en a un.
    fn echec_a(&self, ligne: usize) -> SiEchec {
        SiEchec { ligne: ligne as u32, vers: self.cible_erreur }
    }

    fn type_de(&self, l: fir::Local) -> Type {
        self.f.type_de(l)
    }

    fn constante(&mut self, c: Constante, t: Type) -> Val {
        let l = self.f.local(t);
        let entier = if let Constante::Entier(n) = c { Some(n) } else { None };
        self.emettre(Instr::Constante { dst: l, val: c });
        Val { local: l, temporaire: true, entier }
    }

    /// Valeur de type `t` placée après une erreur certaine (jamais lue).
    fn valeur_morte(&mut self, t: Type) -> Val {
        let c = match t {
            Type::Entier => Constante::Entier(0),
            Type::Reel => Constante::Reel(0.0),
            Type::Bool => Constante::Bool(false),
            Type::Dyn => Constante::Nul,
            Type::Texte => {
                let texte = self.texte("");
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::TexteConstant { dst, texte });
                return Val::temp(dst);
            }
            Type::Liste(_) => {
                let dst = self.f.local(t);
                self.emettre(Instr::ListeNeuve { dst, elements: Vec::new() });
                return Val::temp(dst);
            }
            Type::Dict(_) => {
                let dst = self.f.local(t);
                self.emettre(Instr::DictNeuf { dst, paires: Vec::new() });
                return Val::temp(dst);
            }
        };
        self.constante(c, t)
    }

    /// Texte du programme. Les noms marqués d'un module (voir `modules`)
    /// y perdent leur marque : un littéral ne peut en contenir une que s'il
    /// contient le caractère de contrôle U+0001.
    fn texte(&mut self, s: &str) -> fir::Texte {
        self.s.m.texte(&super::modules::sans_marques(s))
    }

    /// Erreur dont le message est connu à la compilation.
    fn lever_message(&mut self, message: &str, echec: SiEchec) {
        let t = self.texte(message);
        if self.s.autonome {
            self.emettre(Instr::Lever { erreur: fir::Erreur::Message { message: t, indice: None }, echec });
            self.terminer(Fin::Inaccessible);
            return;
        }
        let v = self.constante(Constante::Texte(t), Type::Dyn);
        self.emettre(Instr::LeverValeur { src: v.local, echec });
        self.terminer(Fin::Inaccessible);
    }

    fn en_dyn(&mut self, v: Val) -> Val {
        if self.type_de(v.local) == Type::Dyn {
            return v;
        }
        // Sans runtime, un texte ne devient jamais une valeur de la runtime :
        // refus (remplacé par un plus précis de la même ligne, s'il y en a).
        if self.type_de(v.local) == Type::Texte {
            self.s.noter_refus(self.ligne, format!(
                "un texte employé avec une valeur sans type (liste, dictionnaire, méthode, conversion…) : {SANS_RUNTIME}."), Precision::Faible);
        }
        if let Type::Liste(e) = self.type_de(v.local) {
            self.s.noter_refus(self.ligne, format!(
                "une « {} » employée avec une valeur sans type (dictionnaire, méthode, conversion…) : {SANS_RUNTIME}.",
                listes::annotation(e)), Precision::Faible);
        }
        if let Type::Dict(e) = self.type_de(v.local) {
            self.s.noter_refus(self.ligne, format!(
                "un « {} » employé avec une valeur sans type (méthode, conversion…) : {SANS_RUNTIME}.", dicts::annotation(e)),
                Precision::Faible);
        }
        let d = self.f.local(Type::Dyn);
        self.emettre(Instr::Emballer { dst: d, src: v.local });
        Val::temp(d)
    }

    fn en_reel(&mut self, v: Val) -> Val {
        match (self.type_de(v.local), v.entier) {
            (Type::Reel, _) => v,
            (Type::Entier, Some(n)) => self.constante(Constante::Reel(n as f64), Type::Reel),
            _ => {
                let r = self.f.local(Type::Reel);
                self.emettre(Instr::EntierVersReel { dst: r, src: v.local });
                Val::temp(r)
            }
        }
    }

    /// Valeur de vérité (`si`, `in quant`, `et`, `ou`, `non`).
    fn verite(&mut self, v: Val) -> Val {
        if self.type_de(v.local) == Type::Bool {
            return v;
        }
        // Sans runtime : un nombre est vrai s'il n'est pas nul (NaN compris).
        let t = self.type_de(v.local);
        if self.s.autonome && t == Type::Texte {
            self.refuser(format!(
                "la valeur de vérité d'un texte (vrai s'il n'est pas vide) : {SANS_RUNTIME}. Écrivez « longueur(t) > 0 »."));
            return self.valeur_morte(Type::Bool);
        }
        if self.s.autonome && matches!(t, Type::Liste(_)) {
            self.refuser(format!(
                "la valeur de vérité d'une liste (vrai si elle n'est pas vide) : {SANS_RUNTIME}. Écrivez « longueur(l) > 0 »."));
            return self.valeur_morte(Type::Bool);
        }
        if self.s.autonome && matches!(t, Type::Dict(_)) {
            self.refuser(format!(
                "la valeur de vérité d'un dictionnaire (vrai s'il n'est pas vide) : {SANS_RUNTIME}. Écrivez « longueur(d) > 0 »."));
            return self.valeur_morte(Type::Bool);
        }
        if self.s.autonome && matches!(t, Type::Entier | Type::Reel) {
            let zero = if t == Type::Entier { Constante::Entier(0) } else { Constante::Reel(0.0) };
            let zero = self.constante(zero, t);
            let b = self.f.local(Type::Bool);
            self.emettre(Instr::Comparer { dst: b, op: fir::Cmp::Different, a: v.local, b: zero.local });
            return Val::temp(b);
        }
        let d = self.en_dyn(v);
        let b = self.f.local(Type::Bool);
        self.emettre(Instr::Verite { dst: b, src: d.local });
        Val::temp(b)
    }

    /// Met une valeur au type demandé par une annotation (avec vérification).
    fn convertir(&mut self, v: Val, cible: Cible, lieu: Lieu, echec: SiEchec) -> Val {
        if let Some(a) = self.attentes.remove(&v.local) {
            return self.entier_en_attente(a, cible, lieu, echec);
        }
        if let (true, Cible::Annotation(a)) = (self.s.autonome, cible) {
            match TypeConteneur::de_annotation(a) {
                Some(TypeConteneur::Liste(t)) => return self.convertir_liste(v, t),
                Some(TypeConteneur::Dict(t)) => return self.convertir_dict(v, t),
                None => {}
            }
        }
        let attendu = match cible {
            Cible::Libre => return self.en_dyn(v),
            Cible::Annotation(a) => {
                let d = self.en_dyn(v);
                let a = self.texte(a);
                self.emettre(Instr::Verifier { src: d.local, attendu: fir::Attendu::Annotation(a), lieu, echec });
                return d;
            }
            Cible::Statique(Statique::Entier) => fir::Attendu::Entier,
            Cible::Statique(Statique::Reel) => fir::Attendu::Reel,
            Cible::Statique(Statique::Bool) => fir::Attendu::Bool,
            Cible::Statique(_) => fir::Attendu::Texte,
        };
        let t = type_de_cible(cible, self.s.autonome);
        let source = self.type_de(v.local);
        if t != Type::Dyn && source == t {
            return v;
        }
        // Sans runtime : deux types connus et différents, l'erreur est sûre ;
        // son message montre la valeur, que seule la runtime sait afficher.
        if self.s.autonome && t != Type::Dyn && source != Type::Dyn {
            let article = if matches!(source, Type::Liste(_)) { "une" } else { "un" };
            self.refuser(format!(
                "{article} « {} » là où « {} » est attendu : {SANS_RUNTIME}.", nom_type(source), nom_type(t)));
            return self.valeur_morte(t);
        }
        let d = self.en_dyn(v);
        let dst = self.f.local(t);
        self.emettre(Instr::Deballer { dst, src: d.local, attendu, lieu, echec });
        Val::temp(dst)
    }

    /// Conversion vers `entier` d'un entier en attente (sans runtime), avec
    /// les erreurs de l'interpréteur s'il ne tient pas en 64 bits.
    fn entier_en_attente(&mut self, a: Attente, cible: Cible, lieu: Lieu, echec: SiEchec) -> Val {
        if !matches!(cible, Cible::Statique(Statique::Entier)) {
            self.refuser("incohérence interne (entier en attente hors d'un « entier » typé) : merci de signaler ce programme.");
            return self.valeur_morte(type_de_cible(cible, self.s.autonome));
        }
        match a {
            Attente::Absolu(n) => {
                // abs(-2⁶³) = 2⁶³ ne tient pas.
                let min = self.constante(Constante::Entier(i64::MIN), Type::Entier);
                let egal = self.f.local(Type::Bool);
                self.emettre(Instr::Comparer { dst: egal, op: fir::Cmp::Egal, a: n, b: min.local });
                let (trop, suite) = (self.f.bloc(), self.f.bloc());
                self.terminer(Fin::Si { cond: egal, alors: trop, sinon: suite });
                self.aller(trop);
                let (avant, apres) = self.message_conversion(lieu, true);
                self.lever_message(&format!("{avant}9223372036854775808{apres}"), echec);
                self.aller(suite);
                let dst = self.f.local(Type::Entier);
                self.emettre(Instr::FonctionEntiere { dst, f: fir::FonctionEntiere::Absolu, src: n });
                Val::temp(dst)
            }
            Attente::DeReel(r) => {
                // Infini ou NaN (r - r n'y vaut pas 0) : un réel, pas un entier.
                let zero = self.constante(Constante::Reel(0.0), Type::Reel);
                let difference = self.f.local(Type::Reel);
                let e = self.echec();
                self.emettre(Instr::OpReel { dst: difference, op: fir::OpReel::Soustraire, a: r, b: r, echec: e });
                let fini = self.f.local(Type::Bool);
                self.emettre(Instr::Comparer { dst: fini, op: fir::Cmp::Egal, a: difference, b: zero.local });
                let (suite, pas_fini) = (self.f.bloc(), self.f.bloc());
                self.terminer(Fin::Si { cond: fini, alors: suite, sinon: pas_fini });
                self.aller(pas_fini);
                let (avant, apres) = self.message_conversion(lieu, false);
                let (avant, apres) = (self.s.m.texte(&avant), self.s.m.texte(&apres));
                self.emettre(Instr::LeverAvecValeur { avant, valeur: r, apres, sans_decimale: false, echec });
                self.terminer(Fin::Inaccessible);
                // Hors de [-2⁶³, 2⁶³[ : un entier trop grand.
                self.aller(suite);
                let (avant, apres) = self.message_conversion(lieu, true);
                let (avant, apres) = (self.s.m.texte(&avant), self.s.m.texte(&apres));
                for (borne, op) in [(9223372036854775808.0, fir::Cmp::SuperieurEgal), (-9223372036854775808.0, fir::Cmp::Inferieur)] {
                    let borne = self.constante(Constante::Reel(borne), Type::Reel);
                    let dehors = self.f.local(Type::Bool);
                    self.emettre(Instr::Comparer { dst: dehors, op, a: r, b: borne.local });
                    let (trop, dedans) = (self.f.bloc(), self.f.bloc());
                    self.terminer(Fin::Si { cond: dehors, alors: trop, sinon: dedans });
                    self.aller(trop);
                    self.emettre(Instr::LeverAvecValeur { avant, valeur: r, apres, sans_decimale: true, echec });
                    self.terminer(Fin::Inaccessible);
                    self.aller(dedans);
                }
                let dst = self.f.local(Type::Entier);
                self.emettre(Instr::ReelVersEntier { dst, src: r });
                Val::temp(dst)
            }
        }
    }

    /// Message d'une conversion vers `entier` qui échoue à `lieu`, coupé
    /// autour de la valeur : entier trop grand, ou réel (`mauvais_type`).
    fn message_conversion(&self, lieu: Lieu, trop_grand: bool) -> (String, String) {
        use fari_runtime::messages::{self, Lieu as L};
        let t = |x: fir::Texte| self.s.m.textes[x.0 as usize].clone();
        let (a, b) = match lieu {
            Lieu::Parametre { fonction, parametre } | Lieu::Defaut { fonction, parametre } => (t(fonction), t(parametre)),
            Lieu::Variable { nom: x } | Lieu::Retour { fonction: x } => (t(x), String::new()),
        };
        let l = match lieu {
            Lieu::Parametre { .. } => L::Parametre { fonction: &a, parametre: &b },
            Lieu::Defaut { .. } => L::Defaut { fonction: &a, parametre: &b },
            Lieu::Variable { .. } => L::Variable { nom: &a },
            Lieu::Retour { .. } => L::Retour { fonction: &a },
        };
        const MARQUE: &str = "\u{1}";
        let m = if trop_grand { messages::entier_trop_grand(l, MARQUE) } else { messages::mauvais_type(l, "entier", "reel", MARQUE) };
        let (avant, apres) = m.split_once(MARQUE).unwrap_or((&m, ""));
        (avant.to_string(), apres.to_string())
    }

    /// Paramètres de la fonction (ou fermeture) en cours.
    fn params(&self) -> &'p [Param] {
        match self.ou {
            Ou::Fonction(f) => self.s.analyse.fonctions[f].params,
            Ou::Fermeture(k) => self.s.analyse.fermetures[k].params,
            Ou::Principal => &[],
        }
    }

    /// Premier local des paramètres : 1 dans une fermeture (après la
    /// fonction elle-même).
    fn premier_parametre(&self) -> u32 {
        matches!(self.ou, Ou::Fermeture(_)) as u32
    }

    /// Résultat rendu par la fonction en cours, vérifié selon `rend …`.
    fn retour(&mut self, v: Val) -> Result<Val, Erreur> {
        let ret = match self.ou {
            Ou::Fonction(f) => self.s.analyse.fonctions[f].ret_type,
            Ou::Fermeture(k) => self.s.analyse.fermetures[k].ret_type,
            Ou::Principal => None,
        };
        let nom = self.s.analyse.nom_de(self.ou).to_string();
        let lieu = Lieu::Retour { fonction: self.texte(&nom) };
        let echec = self.echec();
        Ok(self.convertir(v, cible_de(ret), lieu, echec))
    }

    // ─── Portées ──────────────────────────────────────────────────────────

    fn lexical(&self, nom: &str) -> Option<Var> {
        self.portees.iter().rev().find_map(|p| p.get(nom).copied())
    }

    /// Variable lue ou affectée : liée dans la fonction ; ou copie d'une
    /// variable du niveau principal définie avant la fonction ; ou, dans une
    /// fermeture, copie d'une variable visible à sa création.
    fn chercher(&mut self, nom: &str) -> Option<Var> {
        if let Some(v) = self.lexical(nom) {
            return Some(v);
        }
        let indice = match self.ou {
            Ou::Principal => return None,
            Ou::Fonction(f) => {
                if !self.s.analyse.fonctions[f].liees_avant.contains(nom) {
                    return None;
                }
                return Some(self.copie_du_principal(f, nom));
            }
            Ou::Fermeture(_) => self.copies.iter().position(|c| c == nom)? as u32,
        };
        let local = self.f.local(Type::Dyn);
        self.prologue.push(Instr::Capture { dst: local, fonction: fir::Local(0), indice });
        let var = Var { local, typee: None, conteneur: None };
        self.portees[0].insert(nom.to_string(), var);
        Some(var)
    }

    /// Dans la fonction `f`, copie de la variable `nom` du niveau principal,
    /// déposée dans une variable globale à la définition de `f` et lue à
    /// chaque appel. Sans runtime, la copie a le type de la variable ; un
    /// entier y est sans type, comme dans l'interpréteur (aucun calcul ne
    /// peut le prendre).
    fn copie_du_principal(&mut self, f: usize, nom: &str) -> Var {
        let typee = match self.s.types_avant[f].get(nom) {
            Some(t) if self.s.autonome && *t != Type::Dyn => *t,
            _ => {
                if self.s.autonome {
                    let fonction = super::modules::sans_marques(self.s.analyse.fonctions[f].nom);
                    let n = super::modules::sans_marques(nom);
                    self.refuser(format!(
                        "« {fonction} » lit « {n} », variable du niveau principal sans type connu : sans runtime, passez-la \
                         en paramètre typé (« {n}: entier »)."));
                }
                Type::Dyn
            }
        };
        let g = self.s.m.globales.len() as u32;
        self.s.m.globales.push(typee);
        self.s.captures[f].push((nom.to_string(), g));
        let local = self.f.local(typee);
        self.prologue.push(Instr::LireGlobale { dst: local, globale: g });
        if typee == Type::Entier {
            let fonction = super::modules::sans_marques(self.s.analyse.fonctions[f].nom);
            self.libres.insert(local, Libre::Copie { nom: super::modules::sans_marques(nom), fonction });
        }
        let var = Var { local, typee: None, conteneur: None };
        self.portees[0].insert(nom.to_string(), var);
        var
    }

    fn lier(&mut self, nom: &str, var: Var) {
        self.portees.last_mut().expect("portée").insert(nom.to_string(), var);
    }

    /// Local d'une nouvelle variable initialisée par `v`.
    fn local_variable(&mut self, v: Val) -> fir::Local {
        if v.temporaire {
            return v.local;
        }
        let l = self.f.local(self.type_de(v.local));
        self.emettre(Instr::Copier { dst: l, src: v.local });
        l
    }

    // ─── Valeurs par défaut ───────────────────────────────────────────────

    /// En tête d'une fonction à valeurs par défaut : celles des paramètres
    /// sans argument, dans l'ordre, comme l'interpréteur (dans le cadre de
    /// la fonction, les paramètres précédents liés ; une erreur sans ligne
    /// prend celle de l'appel). Le dernier paramètre (caché) est le nombre
    /// d'arguments reçus.
    fn valeurs_par_defaut(&mut self) -> Result<(), Erreur> {
        let params = self.params();
        let recus = fir::Local(params.len() as u32 + self.premier_parametre());
        self.ligne = 0;
        for (i, p) in params.iter().enumerate() {
            let (nom, Some(defaut)) = (&p.name, &p.default) else { continue };
            let rang = self.constante(Constante::Entier(i as i64), Type::Entier);
            let donne = self.f.local(Type::Bool);
            self.emettre(Instr::Comparer { dst: donne, op: fir::Cmp::Inferieur, a: rang.local, b: recus });
            let (calculer, suite) = (self.f.bloc(), self.f.bloc());
            self.terminer(Fin::Si { cond: donne, alors: suite, sinon: calculer });
            self.aller(calculer);
            // Ce paramètre et les suivants ne sont pas encore liés : un tel
            // nom est la copie d'une variable du niveau principal (ou, dans
            // une fermeture, d'une variable visible à sa création).
            let caches: Vec<(String, Var)> =
                params[i..].iter().filter_map(|q| self.portees[0].remove(&q.name).map(|v| (q.name.clone(), v))).collect();
            let r = match conteneur_de(p.type_ann.as_deref()) {
                Some(t) => {
                    let a = self.s.analyse;
                    let lieu = Lieu::Defaut { fonction: self.texte(a.nom_de(self.ou)), parametre: self.texte(nom) };
                    self.expr_place(defaut, a_l_endroit(t, lieu))
                }
                None => self.expr(defaut),
            };
            for (n, v) in caches {
                self.portees[0].insert(n, v);
            }
            let v = r?;
            let var = self.portees[0][nom.as_str()];
            // Vérifiée comme un argument si le paramètre est annoté (erreur à
            // la ligne de l'appel, comme dans l'interpréteur).
            let a = self.s.analyse;
            let lieu = Lieu::Defaut { fonction: self.texte(a.nom_de(self.ou)), parametre: self.texte(nom) };
            let echec = self.echec();
            let v = self.convertir(v, cible_de(p.type_ann.as_deref()), lieu, echec);
            if self.type_de(v.local) != self.type_de(var.local) {
                return Err(self.incoherence());
            }
            self.emettre(Instr::Copier { dst: var.local, src: v.local });
            self.terminer(Fin::Saut(suite));
            self.aller(suite);
        }
        Ok(())
    }

    // ─── assaier ──────────────────────────────────────────────────────────

    /// `assaier: corps [si damno e: traitement] [finalement: fin] ci fine`,
    /// comme l'interpréteur : le corps a sa portée ; toute erreur va au
    /// premier `si damno`, où `e` est son message (sans ligne ni
    /// suggestion) ; `finalement` s'exécute à toute sortie, et une erreur,
    /// un `rendre` ou un `cessar` venus de lui l'emportent.
    fn assaier(&mut self, corps: &'p [Stmt], traitement: Option<&'p CatchHandler>, fin: Option<&'p [Stmt]>, ligne: usize) -> Result<(), Erreur> {
        let exterieure = self.cible_erreur;
        let (capture, suite) = (self.f.bloc(), self.f.bloc());
        let profondeur = self.finaux.len();
        if let Some(fin) = fin {
            self.finaux.push(Final::Corps {
                corps: fin,
                portees: self.portees.len(),
                boucles: self.boucles.len(),
                cible: exterieure,
            });
        }
        self.cible_erreur = Some(capture);
        let r = self.sous_bloc(corps);
        self.cible_erreur = exterieure;
        r?;
        if fin.is_some() {
            self.copie_finale(profondeur, None)?;
        }
        self.terminer(Fin::Saut(suite));

        self.aller(capture);
        match traitement {
            Some(t) => {
                let message = self.f.local(Type::Dyn);
                self.emettre(Instr::PrendreErreur { dst: message });
                self.controler_marques();
                // Une erreur du traitement passe par le `finalement`.
                let apres_erreur = if fin.is_some() { Some(self.f.bloc()) } else { exterieure };
                self.cible_erreur = apres_erreur;
                self.portees.push(HashMap::new());
                if let Some(nom) = &t.err_var {
                    self.lier(nom, Var { local: message, typee: None, conteneur: None });
                }
                let r = self.bloc_ast(&t.body);
                self.portees.pop();
                self.cible_erreur = exterieure;
                r?;
                if fin.is_some() {
                    self.copie_finale(profondeur, None)?;
                }
                self.terminer(Fin::Saut(suite));
                if let (Some(_), Some(bloc)) = (fin, apres_erreur) {
                    self.aller(bloc);
                    self.finale_apres_erreur(profondeur, exterieure, ligne)?;
                }
            }
            None if fin.is_some() => self.finale_apres_erreur(profondeur, exterieure, ligne)?,
            None => {
                self.emettre(Instr::Echouer { echec: SiEchec { ligne: ligne as u32, vers: exterieure } });
                self.terminer(Fin::Inaccessible);
            }
        }
        self.finaux.truncate(profondeur);
        self.aller(suite);
        Ok(())
    }

    /// Une copie du `finalement` de `self.finaux[k]`, dans l'état du début de
    /// son `assaier` : ses portées et ses boucles, sans les `finalement`
    /// plus intérieurs (ni le sien). `erreur` : une erreur mise de côté
    /// (libérée par une sortie anticipée de la copie) et le bloc où vont
    /// les erreurs de la copie ; sinon, celui d'avant l'`assaier`.
    fn copie_finale(&mut self, k: usize, erreur: Option<(fir::Local, fir::Bloc)>) -> Result<(), Erreur> {
        let Final::Corps { corps, portees, boucles, cible } = self.finaux[k].clone() else {
            return Err(Erreur::nouvelle(self.ligne, "incohérence interne : finalement attendu"));
        };
        let finaux = self.finaux.split_off(k);
        let cible = match erreur {
            Some((mise, bloc)) => {
                self.finaux.push(Final::Oubli(mise));
                Some(bloc)
            }
            None => cible,
        };
        let portees = self.portees.split_off(portees);
        let boucles = self.boucles.split_off(boucles);
        let cible = std::mem::replace(&mut self.cible_erreur, cible);
        let ligne = self.ligne;
        let r = self.sous_bloc(corps);
        self.ligne = ligne;
        self.cible_erreur = cible;
        self.boucles.extend(boucles);
        self.portees.extend(portees);
        self.finaux.truncate(k);
        self.finaux.extend(finaux);
        r
    }

    /// Bloc courant atteint par une erreur : elle est mise de côté, le
    /// `finalement` s'exécute, puis elle repart (vers `exterieure`). Une
    /// erreur du `finalement` la remplace.
    fn finale_apres_erreur(&mut self, k: usize, exterieure: Option<fir::Bloc>, ligne: usize) -> Result<(), Erreur> {
        let mise = self.f.local(Type::Entier);
        self.emettre(Instr::MettreDeCote { dst: mise });
        let remplacee = self.f.bloc();
        self.copie_finale(k, Some((mise, remplacee)))?;
        let echec = SiEchec { ligne: ligne as u32, vers: exterieure };
        self.emettre(Instr::Remettre { src: mise, echec });
        self.terminer(Fin::Inaccessible);
        self.aller(remplacee);
        self.emettre(Instr::Oublier { src: mise });
        self.emettre(Instr::Echouer { echec });
        self.terminer(Fin::Inaccessible);
        Ok(())
    }

    /// Avant une sortie anticipée qui quitte les `assaier` au-dessus de
    /// `jusqua` : leurs `finalement`, du plus intérieur au plus extérieur.
    fn sortir_des_assaier(&mut self, jusqua: usize) -> Result<(), Erreur> {
        for k in (jusqua..self.finaux.len()).rev() {
            match self.finaux[k] {
                Final::Oubli(mise) => self.emettre(Instr::Oublier { src: mise }),
                Final::Corps { .. } => self.copie_finale(k, None)?,
            }
        }
        Ok(())
    }

    fn sous_bloc(&mut self, b: &'p [Stmt]) -> Result<(), Erreur> {
        self.portees.push(HashMap::new());
        let r = self.bloc_ast(b);
        self.portees.pop();
        r
    }

    fn bloc_ast(&mut self, b: &'p [Stmt]) -> Result<(), Erreur> {
        for s in b {
            self.stmt(s)?;
            self.controler_marques();
        }
        Ok(())
    }

    /// Contrôle des marques (réservé aux tests, voir
    /// `crate::listes_typees::controle`) : après chaque instruction et au
    /// début de chaque `si damno`, aucune liste accessible par une variable
    /// ne doit être marquée.
    fn controler_marques(&mut self) {
        if self.s.autonome || !crate::listes_typees::controle() {
            return;
        }
        let mut valeurs: Vec<fir::Local> = self.portees.iter()
            .flat_map(|p| p.values().map(|v| v.local))
            .filter(|l| self.f.type_de(*l) == Type::Dyn)
            .collect();
        valeurs.sort_by_key(|l| l.0);
        valeurs.dedup();
        let ligne = self.ligne as u32;
        self.emettre(Instr::ControlerMarques { valeurs, ligne });
    }

    // ─── Instructions ─────────────────────────────────────────────────────

    fn stmt(&mut self, s: &'p Stmt) -> Result<(), Erreur> {
        self.ligne = s.line();
        match s {
            Stmt::Print { expr, .. } if self.s.autonome => self.ecrire(std::slice::from_ref(expr))?,
            Stmt::Expr { expr: Expr::Call { name, args, line }, .. } if self.s.autonome => {
                let ligne_appel = if *line > 0 { *line } else { self.ligne };
                self.appel(name, args, ligne_appel, false)?;
            }
            Stmt::Expr { expr: Expr::MethodCall { obj, method, args, line }, .. } if self.s.autonome => {
                self.methode(obj, method, args, *line, false)?;
            }
            Stmt::Raise { expr: Expr::Str(message), .. } if self.s.autonome => {
                let echec = self.echec();
                self.lever_message(message, echec);
            }
            Stmt::Try { .. } if self.s.autonome => {
                self.refuser(format!("« assaier » : {SANS_RUNTIME}."));
                if let Stmt::Try { body, handlers, finally_body, line } = s {
                    self.assaier(body, handlers.first(), finally_body.as_deref(), *line)?
                }
            }
            Stmt::Print { expr, .. } => {
                let v = self.expr(expr)?;
                let d = self.en_dyn(v);
                let echec = self.echec();
                self.emettre(Instr::Afficher { src: d.local, echec });
            }
            Stmt::Expr { expr, .. } => {
                self.expr(expr)?;
            }
            Stmt::Raise { expr, .. } => {
                let v = self.expr(expr)?;
                self.refuser_texte(v, "« lever » d'un texte calculé (seul un texte écrit l'est)");
                let d = self.en_dyn(v);
                let echec = self.echec();
                self.emettre(Instr::LeverValeur { src: d.local, echec });
                self.terminer(Fin::Inaccessible);
            }
            Stmt::VarDecl { name, type_ann, value, .. } => {
                let cible = cible_de(type_ann.as_deref());
                let conteneur = conteneur_de(type_ann.as_deref());
                let v = match value {
                    Some(e) if matches!(cible, Cible::Statique(Statique::Entier)) => self.expr_vers_entier(e)?,
                    Some(e) => match conteneur {
                        Some(t) => {
                            let lieu = Lieu::Variable { nom: self.texte(name) };
                            self.expr_place(e, a_l_endroit(t, lieu))?
                        }
                        None => self.expr(e)?,
                    },
                    None => self.constante(Constante::Nul, Type::Dyn),
                };
                if self.s.autonome {
                    if let Some(local) = self.variable_deduite(name, v, cible, value.is_none()) {
                        self.lier(name, Var { local, typee: None, conteneur: None });
                        return Ok(());
                    }
                }
                let lieu = Lieu::Variable { nom: self.texte(name) };
                let echec = self.echec();
                let v = self.convertir(v, cible, lieu, echec);
                let local = self.local_variable(v);
                let typee = match cible {
                    Cible::Statique(t) => Some(t),
                    _ => None,
                };
                self.lier(name, Var { local, typee, conteneur });
            }
            Stmt::Assign { target: AssignTarget::Variable(name), value, .. } => {
                let var = self.lexical(name);
                let v = if var.is_some_and(|v| matches!(v.typee, Some(Statique::Entier))) {
                    self.expr_vers_entier(value)?
                } else if let Some(t) = var.and_then(|v| v.conteneur) {
                    let lieu = Lieu::Variable { nom: self.texte(name) };
                    self.expr_place(value, a_l_endroit(t, lieu))?
                } else {
                    self.expr(value)?
                };
                self.affecter(name, v)?;
            }
            Stmt::Assign { target: AssignTarget::Index { obj, index }, value, .. } => {
                // Comme l'interpréteur : la valeur, puis l'index, puis l'objet.
                self.ecriture = self.s.autonome.then_some((obj, index, value));
                let v = self.expr_entrante(value)?;
                self.ecriture = None;
                if self.s.autonome {
                    self.affecter_index_autonome(obj, index, v)?;
                } else {
                    let v = self.en_dyn(v);
                    self.affecter_index(obj, index, v)?;
                }
            }
            Stmt::Assign { target: AssignTarget::Slice { obj, start, end, step }, value, .. } => {
                // La valeur, mise en éléments avant tout le reste ; puis
                // l'objet et les bornes.
                let v = self.expr_entrante(value)?;
                let v = self.en_dyn(v);
                let echec = self.echec();
                let elements = self.f.local(Type::Dyn);
                self.emettre(Instr::Elements { dst: elements, src: v.local, genre: fir::Iteration::Simple, echec });
                let o = self.expr(obj)?;
                self.refuser_texte(o, "l'affectation d'une tranche d'un texte (« t[a..b] <- … »)");
                if self.s.autonome && matches!(self.type_de(o.local), Type::Liste(_)) {
                    self.refuser(format!("l'affectation d'une tranche d'une liste (« l[a..b] <- … ») : {SANS_RUNTIME}."));
                }
                if self.s.autonome && matches!(self.type_de(o.local), Type::Dict(_)) {
                    self.refuser(format!("une tranche d'un dictionnaire (« d[a..b] <- … ») : {SANS_RUNTIME}."));
                }
                let o = self.en_dyn(o);
                let debut = self.borne_tranche(start.as_ref())?;
                let fin = self.borne_tranche(end.as_ref())?;
                let pas = self.borne_tranche(step.as_ref())?;
                let texte = self.f.local(Type::Dyn);
                self.emettre(Instr::TrancheEcrire { texte, objet: o.local, debut, fin, pas, elements, echec });
                self.reaffecter_texte(obj, texte,
                    "Affectation de tranche sur texte : cible non réassignable (variable, index ou attribut attendu).")?;
            }
            Stmt::If { branches, else_body, line } => {
                let fin = self.f.bloc();
                for (cond, corps) in branches {
                    self.ligne = *line;
                    let c = self.expr(cond)?;
                    let c = self.verite(c);
                    let (alors, sinon) = (self.f.bloc(), self.f.bloc());
                    self.terminer(Fin::Si { cond: c.local, alors, sinon });
                    self.aller(alors);
                    self.sous_bloc(corps)?;
                    self.terminer(Fin::Saut(fin));
                    self.aller(sinon);
                }
                if let Some(corps) = else_body {
                    self.sous_bloc(corps)?;
                }
                self.terminer(Fin::Saut(fin));
                self.aller(fin);
            }
            Stmt::While { cond, body, line } => {
                self.verifier_condition(cond, body, *line)?;
                let (test, corps, sortie) = (self.f.bloc(), self.f.bloc(), self.f.bloc());
                self.terminer(Fin::Saut(test));
                self.aller(test);
                let c = self.expr(cond)?;
                let c = self.verite(c);
                self.terminer(Fin::Si { cond: c.local, alors: corps, sinon: sortie });
                self.aller(corps);
                self.boucles.push(Boucle { continuer: test, sortie, finaux: self.finaux.len() });
                let r = self.sous_bloc(body);
                self.boucles.pop();
                r?;
                self.terminer(Fin::Saut(test));
                self.aller(sortie);
            }
            Stmt::ForRange { var, typee, start, end, step, body, line } => {
                self.de((var, *typee), start, end, step.as_ref(), body, *line)?
            }
            Stmt::Try { body, handlers, finally_body, line } => {
                self.assaier(body, handlers.first(), finally_body.as_deref(), *line)?
            }
            Stmt::ForEach { vars, iter_expr, body, line } => self.por_cadhuna(vars, iter_expr, body, *line)?,
            Stmt::Return { value, .. } => {
                let ret = match self.ou {
                    Ou::Fonction(f) => self.s.analyse.fonctions[f].ret_type,
                    Ou::Fermeture(k) => self.s.analyse.fermetures[k].ret_type,
                    Ou::Principal => None,
                };
                let v = match value {
                    Some(e) if matches!(cible_de(ret), Cible::Statique(Statique::Entier)) => Some(self.expr_vers_entier(e)?),
                    Some(e) => match conteneur_de(ret) {
                        Some(t) if self.ou != Ou::Principal => {
                            let nom = self.s.analyse.nom_de(self.ou).to_string();
                            let lieu = Lieu::Retour { fonction: self.texte(&nom) };
                            Some(self.expr_place(e, a_l_endroit(t, lieu))?)
                        }
                        _ => Some(self.expr(e)?),
                    },
                    None => None,
                };
                if self.ou == Ou::Principal {
                    // `rendre` au niveau principal : fin du programme.
                    self.sortir_des_assaier(0)?;
                    self.terminer(Fin::Rendre(None));
                } else if self.s.autonome && v.is_none() {
                    self.sortir_des_assaier(0)?;
                    self.rendre_nul()?;
                } else {
                    let v = match v {
                        Some(v) => v,
                        None => self.constante(Constante::Nul, Type::Dyn),
                    };
                    // Vérifiée ici, comme dans l'interpréteur ; prise avant
                    // les `finalement`, qui ne la changent pas.
                    let mut r = self.retour(v)?;
                    if !self.finaux.is_empty() && !r.temporaire {
                        let l = self.f.local(self.type_de(r.local));
                        self.emettre(Instr::Copier { dst: l, src: r.local });
                        r = Val::temp(l);
                    }
                    self.sortir_des_assaier(0)?;
                    self.terminer(Fin::Rendre(Some(r.local)));
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {
                let cessar = matches!(s, Stmt::Break { .. });
                // Les `finalement` traversés s'exécutent d'abord ; ce n'est
                // pas une erreur, aucun `si damno` ne l'attrape.
                match (self.boucles.last().map(|b| (b.sortie, b.continuer, b.finaux)), self.fin_implicite) {
                    (Some((sortie, continuer, finaux)), _) => {
                        self.sortir_des_assaier(finaux)?;
                        self.terminer(Fin::Saut(if cessar { sortie } else { continuer }));
                    }
                    // Hors boucle, dans une fonction : elle rend nul.
                    (None, Some(fin)) => {
                        self.sortir_des_assaier(0)?;
                        self.terminer(Fin::Saut(fin));
                    }
                    // Au niveau principal : erreur (sans ligne, comme
                    // l'interpréteur), qui arrête le programme.
                    (None, None) => {
                        self.sortir_des_assaier(0)?;
                        let erreur = if cessar { fir::Erreur::CessarHorsBoucle } else { fir::Erreur::AvantHorsBoucle };
                        self.emettre(Instr::Lever { erreur, echec: SiEchec::remonter(0) });
                        self.terminer(Fin::Inaccessible);
                    }
                }
            }
            // Dans un bloc ou une fonction (celles du niveau principal sont
            // traitées par `principale`) : une fermeture, liée à son nom dans
            // la portée en cours, comme `set_local` dans l'interpréteur.
            Stmt::FuncDef { name, .. } => {
                if self.portees.last().and_then(|p| p.get(name.as_str())).is_some_and(|v| v.typee.is_some() || v.conteneur.is_some()) {
                    return Err(non_pris(self.ligne, &format!("la fonction « {name} » qui remplace une variable typée")));
                }
                let v = self.creer_fermeture(s as *const Stmt as usize)?;
                self.lier(name, Var { local: v.local, typee: None, conteneur: None });
            }
            autre => {
                return Err(Erreur::nouvelle(autre.line(), "incohérence interne : instruction non vérifiée par l'analyse"));
            }
        }
        Ok(())
    }

    /// `x <- v`.
    fn affecter(&mut self, nom: &str, v: Val) -> Result<(), Erreur> {
        match self.chercher(nom) {
            Some(var) => {
                let v = match (var.typee, var.conteneur) {
                    (Some(t), _) => {
                        let lieu = Lieu::Variable { nom: self.texte(nom) };
                        let echec = self.echec();
                        self.convertir(v, Cible::Statique(t), lieu, echec)
                    }
                    (None, Some(t)) => {
                        let lieu = Lieu::Variable { nom: self.texte(nom) };
                        let echec = self.echec();
                        self.convertir(v, Cible::Annotation(&t.annotation()), lieu, echec)
                    }
                    (None, None) if self.type_de(var.local) == Type::Dyn => self.en_dyn(v),
                    (None, None) => {
                        // Sans runtime : variable au type déduit, ou de boucle.
                        let (avant, apres) = (self.type_de(var.local), self.type_de(v.local));
                        if avant != apres {
                            let n = super::modules::sans_marques(nom);
                            self.refuser(format!(
                                "« {n} » change de type ({} puis {}) : sans runtime, une variable garde son type ; \
                                 employez-en une autre.", nom_type(avant), nom_type(apres)));
                            return Ok(());
                        }
                        if self.sans_type.contains_key(&v.local) {
                            self.refuser_rangement_sans_type(&super::modules::sans_marques(nom), apres);
                            return Ok(());
                        }
                        v
                    }
                };
                self.emettre(Instr::Copier { dst: var.local, src: v.local });
            }
            None => {
                // Nom inconnu : nouvelle variable dans le bloc courant.
                if self.ou != Ou::Principal && super::modules::est_de_module(nom) {
                    let fonction = self.s.analyse.nom_de(self.ou);
                    return Err(non_pris(self.ligne, &format!(
                        "« {fonction} » affecte « {nom} », variable de son module définie après elle (définissez-la avant la fonction)")));
                }
                if self.ou != Ou::Principal && !self.s.analyse.ecriture_libre_permise(self.ou, nom) {
                    let fonction = self.s.analyse.nom_de(self.ou);
                    return Err(Erreur::nouvelle(self.ligne, format!(
                        "« {fonction} » affecte « {nom} » sans l'avoir déclarée : dans l'interpréteur, cela peut modifier \
                         la variable d'une fonction appelante. Déclarez-la dans la fonction (« quet {nom} <- … »).")));
                }
                if self.s.autonome {
                    if let Some(local) = self.variable_deduite(nom, v, Cible::Libre, false) {
                        self.lier(nom, Var { local, typee: None, conteneur: None });
                        return Ok(());
                    }
                }
                let d = self.en_dyn(v);
                let local = self.local_variable(d);
                self.lier(nom, Var { local, typee: None, conteneur: None });
            }
        }
        Ok(())
    }

    /// Sans runtime, nouvelle variable `nom` sans annotation : un réel ou un
    /// booléen garde son type (vérifié à chaque affectation) ; un entier sans
    /// annotation (sans limite), une autre annotation ou une valeur sans type
    /// sont refusés. Rend le local de la variable, ou `None` (refus).
    fn variable_deduite(&mut self, nom: &str, v: Val, cible: Cible, sans_valeur: bool) -> Option<fir::Local> {
        let n = super::modules::sans_marques(nom);
        match cible {
            Cible::Statique(_) => return None,
            // `liste[T]`, `dict[texte, V]` : vérifiée par la conversion.
            Cible::Annotation(a) if TypeConteneur::de_annotation(a).is_some() => return None,
            Cible::Annotation(a) => {
                self.refuser(format!("« {n} » est annotée « {a} » : sans runtime, écrivez {TYPES_SANS_RUNTIME}."));
                return None;
            }
            Cible::Libre => {}
        }
        match self.type_de(v.local) {
            Type::Reel | Type::Bool | Type::Texte => Some(self.local_variable(v)),
            t @ (Type::Liste(_) | Type::Dict(_)) if self.sans_type.contains_key(&v.local) => {
                self.refuser_rangement_sans_type(&n, t);
                None
            }
            Type::Liste(_) | Type::Dict(_) => Some(self.local_variable(v)),
            Type::Entier => {
                self.refuser(format!(
                    "« {n} » n'a pas de type : sans annotation, un entier est sans limite. Écrivez « quet {n}: entier <- … » \
                     (entier de 64 bits)."));
                None
            }
            Type::Dyn => {
                if sans_valeur {
                    self.refuser(format!(
                        "« {n} » est déclarée sans valeur (nul) : sans runtime, donnez-lui un type et une valeur \
                         (« quet {n}: entier <- 0 »)."));
                }
                None
            }
        }
    }

    /// `obj[index] <- v` (`v` déjà évaluée) : l'index, puis l'objet.
    fn affecter_index(&mut self, obj: &'p Expr, index: &'p Expr, v: Val) -> Result<(), Erreur> {
        let i = self.expr(index)?;
        let i = self.en_dyn(i);
        let o = self.expr(obj)?;
        let o = self.en_dyn(o);
        let texte = self.f.local(Type::Dyn);
        let echec = self.echec();
        self.emettre(Instr::IndexerEcrire { texte, objet: o.local, index: i.local, valeur: v.local, echec });
        self.reaffecter_texte(obj, texte, "Affectation dans un texte : cible non réassignable (variable, index ou attribut attendu).")
    }

    /// Après une écriture dans un texte (qui ne change pas) : le texte
    /// modifié, s'il y en a un (`texte` n'est pas nul), est réaffecté à la
    /// cible `obj`, comme dans l'interpréteur (qui en réévalue l'index).
    fn reaffecter_texte(&mut self, obj: &'p Expr, texte: fir::Local, message: &str) -> Result<(), Erreur> {
        let nul = self.f.local(Type::Bool);
        self.emettre(Instr::EstNul { dst: nul, src: texte });
        let (reaffecter, suite) = (self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Si { cond: nul, alors: suite, sinon: reaffecter });
        self.aller(reaffecter);
        let t = Val { local: texte, temporaire: false, entier: None };
        match obj {
            Expr::Ident(nom) => self.affecter(nom, t)?,
            Expr::Index { obj, index } => self.affecter_index(obj, index, t)?,
            _ => {
                let echec = self.echec();
                self.lever_message(message, echec);
            }
        }
        self.terminer(Fin::Saut(suite));
        self.aller(suite);
        Ok(())
    }

    /// Borne d'une tranche ; absente : nul.
    fn borne_tranche(&mut self, e: Option<&'p Expr>) -> Result<fir::Local, Erreur> {
        Ok(match e {
            Some(e) => {
                let v = self.expr(e)?;
                self.en_dyn(v).local
            }
            None => self.constante(Constante::Nul, Type::Dyn).local,
        })
    }

    /// La condition d'un `in quant` est évaluée avant que la portée de la
    /// boucle ne soit vidée : elle ne doit pas lire un nom que le corps lie.
    fn verifier_condition(&mut self, cond: &'p Expr, corps: &'p [Stmt], ligne: usize) -> Result<(), Erreur> {
        let mut lus = Vec::new();
        noms_lus(cond, &mut lus);
        for s in corps {
            let nom = match s {
                Stmt::VarDecl { name, .. } => name,
                Stmt::Assign { target: AssignTarget::Variable(n), .. } if self.lexical(n).is_none() => n,
                _ => continue,
            };
            if lus.contains(&nom.as_str()) {
                return Err(Erreur::nouvelle(ligne, format!(
                    "« {nom} » est lue par la condition de « in quant » et déclarée dans la boucle : au tour suivant, la \
                     condition verrait la variable de la boucle. Déclarez « {nom} » avant la boucle et affectez-la dedans.")));
            }
        }
        Ok(())
    }

    /// `de var <- debut jusques a fin [pas p]` ; `typee` : `de var: entier`.
    fn de(
        &mut self, (var, typee): (&str, bool), debut: &'p Expr, fin: &'p Expr, pas: Option<&'p Expr>, corps: &'p [Stmt], ligne: usize,
    ) -> Result<(), Erreur> {
        let d = self.borne(debut, fir::Borne::Debut, typee, ligne)?;
        let f = self.borne(fin, fir::Borne::Fin, typee, ligne)?;
        let p = match pas {
            Some(e) => self.borne(e, fir::Borne::Pas, typee, ligne)?,
            None => self.constante(Constante::Entier(1), Type::Entier),
        };
        self.ligne = ligne;
        let zero = self.constante(Constante::Entier(0), Type::Entier);
        let nul = self.f.local(Type::Bool);
        self.emettre(Instr::Comparer { dst: nul, op: fir::Cmp::Egal, a: p.local, b: zero.local });
        let (erreur, depart) = (self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Si { cond: nul, alors: erreur, sinon: depart });
        self.aller(erreur);
        let echec = self.echec();
        self.lever_message("Le pas ne peut pas être zéro.", echec);
        self.aller(depart);

        let i = self.f.local(Type::Entier);
        self.emettre(Instr::Copier { dst: i, src: d.local });
        let (test, montant, descendant, corps_b, suivant, avance, sortie) =
            (self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Saut(test));
        // Arrêt quand `i` dépasse la fin, dans le sens du pas.
        self.aller(test);
        let positif = self.f.local(Type::Bool);
        self.emettre(Instr::Comparer { dst: positif, op: fir::Cmp::Superieur, a: p.local, b: zero.local });
        self.terminer(Fin::Si { cond: positif, alors: montant, sinon: descendant });
        for (bloc, op) in [(montant, fir::Cmp::Superieur), (descendant, fir::Cmp::Inferieur)] {
            self.aller(bloc);
            let fini = self.f.local(Type::Bool);
            self.emettre(Instr::Comparer { dst: fini, op, a: i, b: f.local });
            self.terminer(Fin::Si { cond: fini, alors: sortie, sinon: corps_b });
        }
        // Corps : la variable, neuve à chaque tour, est un entier de 64 bits
        // si elle est annotée, sinon un entier ordinaire (sans type).
        self.aller(corps_b);
        self.portees.push(HashMap::new());
        if typee {
            let v = self.f.local(Type::Entier);
            self.emettre(Instr::Copier { dst: v, src: i });
            self.lier(var, Var { local: v, typee: Some(Statique::Entier), conteneur: None });
        } else if self.s.autonome {
            // Sans runtime : un entier de 64 bits, mais sans type (aucun
            // calcul ne peut le prendre : il serait sans limite).
            let v = self.f.local(Type::Entier);
            self.emettre(Instr::Copier { dst: v, src: i });
            self.libres.insert(v, Libre::Boucle(super::modules::sans_marques(var)));
            self.lier(var, Var { local: v, typee: None, conteneur: None });
        } else {
            let v = self.f.local(Type::Dyn);
            self.emettre(Instr::Emballer { dst: v, src: i });
            self.lier(var, Var { local: v, typee: None, conteneur: None });
        }
        self.boucles.push(Boucle { continuer: suivant, sortie, finaux: self.finaux.len() });
        let r = self.bloc_ast(corps);
        self.boucles.pop();
        self.portees.pop();
        r?;
        self.terminer(Fin::Saut(suivant));
        // Pas suivant ; un dépassement de 64 bits arrête la boucle.
        self.aller(suivant);
        let (somme, deborde) = (self.f.local(Type::Entier), self.f.local(Type::Bool));
        self.emettre(Instr::AjouterVerifie { dst: somme, deborde, a: i, b: p.local });
        self.terminer(Fin::Si { cond: deborde, alors: sortie, sinon: avance });
        self.aller(avance);
        self.emettre(Instr::Copier { dst: i, src: somme });
        self.terminer(Fin::Saut(test));
        self.aller(sortie);
        Ok(())
    }

    /// `por cadhuna a[, b…] in valeur:` — comme l'interpréteur : sur les
    /// éléments pris au départ, variables neuves à chaque tour.
    fn por_cadhuna(&mut self, vars: &[String], iterable: &'p Expr, corps: &'p [Stmt], ligne: usize) -> Result<(), Erreur> {
        self.ligne = ligne;
        let v = match iterable {
            // Sans runtime, `k, v in d.items()` : comme `k, v in d`.
            Expr::MethodCall { obj, method, args, line }
                if self.s.autonome && vars.len() == 2 && args.is_empty() && dicts::est_paires(method) =>
            {
                let o = self.expr(obj)?;
                if matches!(self.type_de(o.local), Type::Dict(_)) { o } else { self.methode_de(o, method, args, *line, true)? }
            }
            _ => self.expr(iterable)?,
        };
        self.ligne = ligne;
        if self.s.autonome && matches!(self.type_de(v.local), Type::Dict(_)) {
            return self.por_cadhuna_dict(vars, v, corps);
        }
        if self.s.autonome && self.type_de(v.local) == Type::Texte {
            return self.por_cadhuna_texte(vars, v, corps);
        }
        if self.s.autonome && matches!(self.type_de(v.local), Type::Liste(_)) {
            return self.por_cadhuna_liste(vars, v, corps);
        }
        // Plusieurs variables : les paires `[clé, valeur]` d'un dictionnaire.
        let genre = if vars.len() > 1 { fir::Iteration::Paires } else { fir::Iteration::Simple };
        let p = self.parcours_valeur(v, genre);
        self.portees.push(HashMap::new());
        let mut a_vider = vec![p.element];
        if let [var] = vars {
            self.lier(var, Var { local: p.element, typee: None, conteneur: None });
        } else {
            // Plusieurs variables : les éléments de chaque élément (nul pour
            // celles qui n'en ont pas).
            let parties = self.f.local(Type::Dyn);
            let echec = self.echec();
            self.emettre(Instr::Elements { dst: parties, src: p.element, genre: fir::Iteration::Parties, echec });
            a_vider.push(parties);
            for (i, var) in vars.iter().enumerate() {
                let indice = self.constante(Constante::Entier(i as i64), Type::Entier);
                let v = self.f.local(Type::Dyn);
                self.emettre(Instr::Element { dst: v, liste: parties, indice: indice.local });
                self.lier(var, Var { local: v, typee: None, conteneur: None });
                a_vider.push(v);
            }
        }
        self.boucles.push(Boucle { continuer: p.suivant, sortie: p.sortie, finaux: self.finaux.len() });
        let r = self.bloc_ast(corps);
        self.boucles.pop();
        self.portees.pop();
        r?;
        self.parcours_fermer(p, &a_vider);
        Ok(())
    }

    /// `[expr por cadhuna var in valeur si cond]` ou
    /// `{cle: valeur por cadhuna var in valeur si cond}`.
    fn comprehension(&mut self, produit: Produit<'p>, var: &str, iterable: &'p Expr, cond: Option<&'p Expr>) -> Result<Val, Erreur> {
        if self.s.autonome {
            self.refuser(format!("les compréhensions (« [x por cadhuna x in l] ») : {SANS_RUNTIME}."));
        }
        // Le résultat, avant le parcours (rien ne l'observe).
        let resultat = self.f.local(Type::Dyn);
        match produit {
            Produit::Liste(_) | Produit::ListeMarquee(_) => self.emettre(Instr::Liste { dst: resultat, elements: Vec::new() }),
            Produit::Dict(..) | Produit::DictMarque(..) => self.emettre(Instr::Dict { dst: resultat, paires: Vec::new() }),
        }
        let p = self.parcours_ouvrir(iterable, fir::Iteration::Simple)?;
        self.portees.push(HashMap::new());
        self.lier(var, Var { local: p.element, typee: None, conteneur: None });
        let r = self.comprehension_tour(produit, cond, resultat, p.suivant);
        self.portees.pop();
        r?;
        self.parcours_fermer(p, &[p.element]);
        Ok(Val::temp(resultat))
    }

    fn comprehension_tour(&mut self, produit: Produit<'p>, cond: Option<&'p Expr>, resultat: fir::Local, suivant: fir::Bloc) -> Result<(), Erreur> {
        if let Some(c) = cond {
            let c = self.expr(c)?;
            let garder = self.verite(c);
            let ajout = self.f.bloc();
            self.terminer(Fin::Si { cond: garder.local, alors: ajout, sinon: suivant });
            self.aller(ajout);
        }
        match produit {
            Produit::Liste(expr) => {
                let v = self.expr(expr)?;
                let v = self.en_dyn(v);
                self.emettre(Instr::Ajouter { liste: resultat, valeur: v.local });
            }
            Produit::ListeMarquee(expr) => {
                let v = self.expr_marquee(expr)?;
                let v = self.en_dyn(v);
                self.emettre(Instr::Ajouter { liste: resultat, valeur: v.local });
            }
            Produit::Dict(cle, valeur) => {
                let (k, v) = self.paire(cle, valeur)?;
                self.emettre(Instr::DictPoser { dict: resultat, cle: k, valeur: v });
            }
            Produit::DictMarque(cle, valeur) => self.poser_paire_marquee(resultat, cle, valeur)?,
        }
        Ok(())
    }

    /// Clé et valeur d'une entrée de dictionnaire : la clé est mise en
    /// texte aussitôt, avant la valeur (comme l'interpréteur).
    fn paire(&mut self, cle: &'p Expr, valeur: &'p Expr) -> Result<(fir::Local, fir::Local), Erreur> {
        let k = self.expr(cle)?;
        let k = self.en_dyn(k);
        let k = self.cle_en_texte(cle, k);
        let v = self.expr(valeur)?;
        Ok((k, self.en_dyn(v).local))
    }

    fn cle_en_texte(&mut self, cle: &Expr, k: Val) -> fir::Local {
        if matches!(cle, Expr::Str(_)) {
            return k.local;
        }
        let t = self.f.local(Type::Dyn);
        self.emettre(Instr::EnTexte { dst: t, src: k.local });
        t
    }

    /// Une paire d'un dictionnaire en route vers une place qui peut être
    /// typée : une clé qui n'est pas un texte est notée (sa naissance sera
    /// refusée), les listes que crée la valeur sont marquées.
    fn poser_paire_marquee(&mut self, dict: fir::Local, cle: &'p Expr, valeur: &'p Expr) -> Result<(), Erreur> {
        let k = self.expr(cle)?;
        let k = self.en_dyn(k);
        if !matches!(cle, Expr::Str(_)) {
            self.emettre(Instr::DictNoterCle { dict, cle: k.local });
        }
        let k = self.cle_en_texte(cle, k);
        let v = self.expr_marquee(valeur)?;
        let v = self.en_dyn(v);
        self.emettre(Instr::DictPoser { dict, cle: k, valeur: v.local });
        Ok(())
    }

    /// Début d'un parcours : la valeur, ses éléments (une liste neuve, comme
    /// l'interpréteur qui les copie au départ), puis le test de chaque tour.
    /// Le bloc courant devient le corps d'un tour, où `element` est l'élément.
    fn parcours_ouvrir(&mut self, iterable: &'p Expr, genre: fir::Iteration) -> Result<Parcours, Erreur> {
        let ligne = self.ligne;
        let v = self.expr(iterable)?;
        self.ligne = ligne;
        Ok(self.parcours_valeur(v, genre))
    }

    /// Comme `parcours_ouvrir`, la valeur déjà évaluée.
    fn parcours_valeur(&mut self, v: Val, genre: fir::Iteration) -> Parcours {
        let v = self.en_dyn(v);
        let liste = self.f.local(Type::Dyn);
        let echec = self.echec();
        self.emettre(Instr::Elements { dst: liste, src: v.local, genre, echec });
        let n = self.f.local(Type::Entier);
        self.emettre(Instr::Longueur { dst: n, liste });
        let k = self.f.local(Type::Entier);
        self.emettre(Instr::Constante { dst: k, val: Constante::Entier(0) });
        let (test, corps, suivant, sortie) = (self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Saut(test));
        self.aller(test);
        let encore = self.f.local(Type::Bool);
        self.emettre(Instr::Comparer { dst: encore, op: fir::Cmp::Inferieur, a: k, b: n });
        self.terminer(Fin::Si { cond: encore, alors: corps, sinon: sortie });
        self.aller(corps);
        let element = self.f.local(Type::Dyn);
        self.emettre(Instr::Element { dst: element, liste, indice: k });
        Parcours { liste, k, element, test, suivant, sortie }
    }

    /// Fin d'un tour, élément suivant ; après le parcours, les éléments et
    /// les locaux `a_vider` sont rendus (nul).
    fn parcours_fermer(&mut self, p: Parcours, a_vider: &[fir::Local]) {
        self.terminer(Fin::Saut(p.suivant));
        self.aller(p.suivant);
        let un = self.constante(Constante::Entier(1), Type::Entier);
        let (somme, deborde) = (self.f.local(Type::Entier), self.f.local(Type::Bool));
        self.emettre(Instr::AjouterVerifie { dst: somme, deborde, a: p.k, b: un.local });
        self.emettre(Instr::Copier { dst: p.k, src: somme });
        self.terminer(Fin::Saut(p.test));
        self.aller(p.sortie);
        for l in std::iter::once(&p.liste).chain(a_vider) {
            self.emettre(Instr::Constante { dst: *l, val: Constante::Nul });
        }
    }

    /// Borne de boucle en entier ; `stricte` (variable annotée) : sans
    /// conversion.
    fn borne(&mut self, e: &'p Expr, borne: fir::Borne, stricte: bool, ligne: usize) -> Result<Val, Erreur> {
        self.ligne = ligne;
        let v = self.expr(e)?;
        if self.type_de(v.local) == Type::Entier {
            return Ok(v);
        }
        let d = self.en_dyn(v);
        let dst = self.f.local(Type::Entier);
        let echec = self.echec_a(ligne);
        self.emettre(Instr::BorneDe { dst, src: d.local, borne, stricte, echec });
        Ok(Val::temp(dst))
    }

    // ─── Expressions ──────────────────────────────────────────────────────

    fn expr(&mut self, e: &'p Expr) -> Result<Val, Erreur> {
        Ok(match e {
            Expr::Null => self.constante(Constante::Nul, Type::Dyn),
            Expr::Bool(b) => self.constante(Constante::Bool(*b), Type::Bool),
            Expr::Int(n) => self.constante(Constante::Entier(*n), Type::Entier),
            Expr::Float(x) => self.constante(Constante::Reel(*x), Type::Reel),
            Expr::Str(s) if self.s.autonome => {
                let texte = self.texte(s);
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::TexteConstant { dst, texte });
                Val::temp(dst)
            }
            Expr::Str(s) => {
                let t = self.texte(s);
                self.constante(Constante::Texte(t), Type::Dyn)
            }
            Expr::Exact(n) => {
                let texte = self.texte(n);
                let dst = self.f.local(Type::Dyn);
                self.emettre(Instr::GrandLitteral { dst, texte });
                Val::temp(dst)
            }
            Expr::Ident(nom) => {
                // Fonction du niveau principal : son objet, créé à sa définition.
                if let Some(&f) = self.s.analyse.index.get(nom.as_str()) {
                    let (_, g) = self.s.objets[f].ok_or_else(|| self.incoherence())?;
                    let dst = self.f.local(Type::Dyn);
                    self.emettre(Instr::LireGlobale { dst, globale: g });
                    return Ok(Val::temp(dst));
                }
                match self.chercher(nom) {
                    Some(var) => Val { local: var.local, temporaire: false, entier: None },
                    None => return self.nom_absent(nom),
                }
            }
            Expr::Lambda { .. } => self.creer_fermeture(e as *const Expr as usize)?,
            Expr::CallExpr { callee, args, line } => {
                // Comme l'interpréteur : la valeur, puis les arguments.
                let ligne_appel = if *line > 0 { *line } else { self.ligne };
                let f = self.expr(callee)?;
                let f = self.en_dyn(f);
                let typer = self.listes_a_typer(args).then_some(f.local);
                let valeurs = self.arguments_de(args, typer)?;
                self.appel_valeur(f.local, valeurs, ligne_appel)
            }
            Expr::EntierBin { op, left, right } => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                if self.type_de(a.local) != Type::Entier || self.type_de(b.local) != Type::Entier {
                    return Err(self.incoherence());
                }
                let op = match op {
                    BinOp::Add => fir::OpEntier::Ajouter,
                    BinOp::Sub => fir::OpEntier::Soustraire,
                    BinOp::Mul => fir::OpEntier::Multiplier,
                    BinOp::FloorDiv => fir::OpEntier::DiviserPlancher,
                    BinOp::Mod => fir::OpEntier::Modulo,
                    BinOp::Pow => fir::OpEntier::Puissance,
                    _ => return Err(self.incoherence()),
                };
                let dst = self.f.local(Type::Entier);
                let echec = self.echec();
                self.emettre(Instr::OpEntier { dst, op, a: a.local, b: b.local, echec });
                Val::temp(dst)
            }
            Expr::EntierNeg(x) => {
                let v = self.expr(x)?;
                if self.type_de(v.local) != Type::Entier {
                    return Err(self.incoherence());
                }
                let dst = self.f.local(Type::Entier);
                let echec = self.echec();
                self.emettre(Instr::NegEntier { dst, src: v.local, echec });
                Val::temp(dst)
            }
            Expr::BinOp { left, op: op @ (BinOp::And | BinOp::Or), right } => self.et_ou(*op == BinOp::And, left, right)?,
            Expr::BinOp { left, op: BinOp::Add | BinOp::Mul, right }
                if !self.s.autonome
                    && crate::listes_typees::imbriquees_vues()
                    && (self.cree_une_liste(left) || self.cree_une_liste(right)) =>
            {
                // Comme `binop_entrante` dans l'interpréteur : les listes
                // créées naissent du type de l'autre opérande (`m + [[3]]`) ;
                // celles qui restent marquées redeviennent sans type.
                let v = self.expr_marquee(e)?;
                if self.type_de(v.local) == Type::Dyn {
                    self.emettre(Instr::EffacerMarques { src: v.local });
                }
                v
            }
            Expr::BinOp { left, op: BinOp::Add, right } if self.s.autonome && crate::listes_typees::imbriquees_vues() => {
                // Comme `binop_entrante` : une liste créée naît du type de
                // l'autre opérande s'il est typé (`m + [[]]`, `[[1]] + m`).
                let contexte = |c: &mut Self, t: TypeListe| a_l_endroit(t.into(), Lieu::Variable { nom: c.texte("+") });
                let droite = match &**right {
                    Expr::Ident(n) if self.cree_une_liste(left) => self.chercher(n).and_then(|v| v.conteneur).and_then(TypeConteneur::liste),
                    _ => None,
                };
                let a = match droite {
                    Some(t) => {
                        let c = contexte(self, t);
                        self.expr_place(left, c)?
                    }
                    None => self.expr(left)?,
                };
                let b = match self.type_de(a.local) {
                    Type::Liste(e) if !self.sans_type.contains_key(&a.local) && self.cree_une_liste(right) => {
                        let c = contexte(self, listes::type_liste_de(e));
                        self.expr_place(right, c)?
                    }
                    _ => self.expr(right)?,
                };
                self.binop(&BinOp::Add, a, b, [left, right])?
            }
            Expr::BinOp { left, op, right } => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                self.binop(op, a, b, [left, right])?
            }
            Expr::UnaryOp { op: UnOp::Not, expr } => {
                let v = self.expr(expr)?;
                let b = self.verite(v);
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::Non { dst, src: b.local });
                Val::temp(dst)
            }
            Expr::UnaryOp { op: UnOp::Neg, expr } => {
                let v = self.expr(expr)?;
                match (self.type_de(v.local), v.entier) {
                    (Type::Entier, Some(n)) if n != i64::MIN => self.constante(Constante::Entier(-n), Type::Entier),
                    (Type::Reel, _) => {
                        let dst = self.f.local(Type::Reel);
                        self.emettre(Instr::NegReel { dst, src: v.local });
                        Val::temp(dst)
                    }
                    (Type::Texte, _) => {
                        self.refuser(format!("« - » devant un texte : {SANS_RUNTIME}."));
                        self.valeur_morte(Type::Texte)
                    }
                    (Type::Liste(_), _) => {
                        self.refuser(format!("« - » devant une liste : {SANS_RUNTIME}."));
                        self.valeur_morte(Type::Entier)
                    }
                    (Type::Dict(_), _) => {
                        self.refuser(format!("« - » devant un dictionnaire : {SANS_RUNTIME}."));
                        self.valeur_morte(Type::Entier)
                    }
                    _ => {
                        if self.s.autonome && self.type_de(v.local) == Type::Entier {
                            self.refuser_calcul_libre(&[(v.local, expr)]);
                        }
                        let d = self.en_dyn(v);
                        let dst = self.f.local(Type::Dyn);
                        let echec = self.echec();
                        self.emettre(Instr::NegDyn { dst, src: d.local, echec });
                        Val::temp(dst)
                    }
                }
            }
            Expr::Ternary { cond, then_val, else_val } => self.ternaire(cond, then_val, else_val, Branches::Simples)?,
            Expr::Call { name, args, line } => {
                let ligne_appel = if *line > 0 { *line } else { self.ligne };
                self.appel(name, args, ligne_appel, true)?
            }
            Expr::ListComp { expr, var, iter, cond } => self.comprehension(Produit::Liste(expr), var, iter, cond.as_deref())?,
            Expr::DictComp { key, val, var, iter, cond } => {
                self.comprehension(Produit::Dict(key, val), var, iter, cond.as_deref())?
            }
            Expr::Dict(paires) if self.s.autonome => self.dict_litteral(paires)?,
            Expr::Dict(paires) => {
                let mut locaux = Vec::with_capacity(paires.len());
                for (k, v) in paires {
                    locaux.push(self.paire(k, v)?);
                }
                let dst = self.f.local(Type::Dyn);
                self.emettre(Instr::Dict { dst, paires: locaux });
                Val::temp(dst)
            }
            Expr::List(elements) if self.s.autonome => self.liste_litterale(elements)?,
            Expr::List(elements) => {
                let mut locaux = Vec::with_capacity(elements.len());
                for e in elements {
                    let v = self.expr(e)?;
                    locaux.push(self.en_dyn(v).local);
                }
                let dst = self.f.local(Type::Dyn);
                self.emettre(Instr::Liste { dst, elements: locaux });
                Val::temp(dst)
            }
            Expr::Index { obj, index } => {
                let o = self.expr(obj)?;
                if self.s.autonome && self.type_de(o.local) == Type::Texte {
                    return self.index_texte(o, index);
                }
                if self.s.autonome && matches!(self.type_de(o.local), Type::Liste(_)) {
                    return self.index_liste(o, index);
                }
                if self.s.autonome && matches!(self.type_de(o.local), Type::Dict(_)) {
                    return self.index_dict(o, index);
                }
                let o = self.en_dyn(o);
                let i = self.expr(index)?;
                let i = self.en_dyn(i);
                let dst = self.f.local(Type::Dyn);
                let echec = self.echec();
                self.emettre(Instr::Indexer { dst, objet: o.local, index: i.local, echec });
                Val::temp(dst)
            }
            Expr::Slice { obj, start, end, step } => {
                let o = self.expr(obj)?;
                if self.s.autonome && self.type_de(o.local) == Type::Texte {
                    return self.tranche_texte(o, [start.as_deref(), end.as_deref(), step.as_deref()]);
                }
                if self.s.autonome && matches!(self.type_de(o.local), Type::Liste(_)) {
                    return self.tranche_liste(o, [start.as_deref(), end.as_deref(), step.as_deref()]);
                }
                if self.s.autonome && matches!(self.type_de(o.local), Type::Dict(_)) {
                    self.refuser(format!("une tranche d'un dictionnaire (« d[a..b] ») : {SANS_RUNTIME}."));
                }
                let o = self.en_dyn(o);
                let debut = self.borne_tranche(start.as_deref())?;
                let fin = self.borne_tranche(end.as_deref())?;
                let pas = self.borne_tranche(step.as_deref())?;
                let dst = self.f.local(Type::Dyn);
                let echec = self.echec();
                self.emettre(Instr::Tranche { dst, objet: o.local, debut, fin, pas, echec });
                Val::temp(dst)
            }
            Expr::MethodCall { obj, method, args, line } => self.methode(obj, method, args, *line, true)?,
            _ => return Err(Erreur::nouvelle(self.ligne, "incohérence interne : expression non vérifiée par l'analyse")),
        })
    }

    /// `obj.methode(args…)` ; `utilise` : sa valeur sert.
    fn methode(&mut self, obj: &'p Expr, method: &str, args: &'p [Expr], line: usize, utilise: bool) -> Result<Val, Erreur> {
        let o = self.expr(obj)?;
        self.methode_de(o, method, args, line, utilise)
    }

    /// `o.methode(args…)`, `o` déjà évalué.
    fn methode_de(&mut self, o: Val, method: &str, args: &'p [Expr], line: usize, utilise: bool) -> Result<Val, Erreur> {
        if self.s.autonome && matches!(self.type_de(o.local), Type::Liste(_)) {
            return self.methode_liste(o, method, args, utilise);
        }
        if self.s.autonome && matches!(self.type_de(o.local), Type::Dict(_)) {
            return self.methode_dict(o, method, args, utilise);
        }
        self.refuser_texte(o, &format!("la méthode « {method} » d'un texte"));
        let o = self.en_dyn(o);
        // L'argument qui entre dans la liste (`m.ajouter(…)`, `m.inserer(i,
        // …)`, `m.etendre(…)`) : marqué s'il crée des listes, qui naissent
        // du type des éléments si `m` est une liste typée (voir
        // `Corps::expr_entrante`) ; de même pour un dictionnaire
        // (`d.definir(cle, …)`, `d.mettre_a_jour(…)`).
        let entrant = match method {
            "ajouter" | "append" | "etendre" | "extend" => Some(0),
            "inserer" | "insert" => Some(1),
            _ => crate::listes_typees::argument_entrant_dict(method),
        };
        let mut valeurs = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let v = match entrant == Some(i) {
                true if matches!(method, "mettre_a_jour" | "update") => self.expr_entrante_dict(a)?,
                true => self.expr_entrante(a)?,
                false => self.expr(a)?,
            };
            valeurs.push(self.en_dyn(v).local);
        }
        let nom = self.texte(method);
        let dst = self.f.local(Type::Dyn);
        let echec = self.echec();
        self.emettre(Instr::Methode { dst, objet: o.local, nom, args: valeurs, ligne: line as u32, echec });
        Ok(Val::temp(dst))
    }

    /// Sans runtime : refus de `quoi` si `v` est un texte.
    fn refuser_texte(&mut self, v: Val, quoi: &str) {
        if self.s.autonome && self.type_de(v.local) == Type::Texte {
            self.refuser(format!("{quoi} : {SANS_RUNTIME}."));
        }
    }

    /// Sans runtime, l'index d'un texte : un entier (à partir de 1, négatif
    /// depuis la fin) ; le caractère, un texte neuf.
    fn index_texte(&mut self, o: Val, index: &'p Expr) -> Result<Val, Erreur> {
        let i = self.expr(index)?;
        if !self.index_entier(i) {
            return Ok(self.valeur_morte(Type::Texte));
        }
        let dst = self.f.local(Type::Texte);
        let echec = self.echec();
        self.emettre(Instr::IndexTexte { dst, texte: o.local, indice: i.local, echec });
        Ok(Val::temp(dst))
    }

    /// L'index d'un texte est-il un entier ? Sinon, refus : l'interpréteur
    /// convertit un réel, un booléen ou un texte de chiffres.
    fn index_entier(&mut self, i: Val) -> bool {
        let t = self.type_de(i.local);
        if t != Type::Entier {
            self.refuser(format!(
                "l'index d'un texte par un « {} » (l'interpréteur le convertit en entier) : {SANS_RUNTIME}. \
                 Écrivez un entier.", nom_type(t)));
        }
        t == Type::Entier
    }

    /// Sans runtime, `t[debut..fin pas p]` : bornes entières ou absentes,
    /// comme l'interpréteur (évaluées dans l'ordre, puis le pas vérifié).
    fn tranche_texte(&mut self, o: Val, bornes: [Option<&'p Expr>; 3]) -> Result<Val, Erreur> {
        let mut valeurs = [None; 3];
        for (k, e) in bornes.into_iter().enumerate() {
            let Some(e) = e else { continue };
            let v = self.expr(e)?;
            let t = self.type_de(v.local);
            if t != Type::Entier {
                let quoi = ["le début", "la fin", "le pas"][k];
                self.refuser(format!(
                    "{quoi} d'une tranche d'un texte de type « {} » (l'interpréteur le convertit en entier, ou l'ignore) : \
                     {SANS_RUNTIME}. Écrivez un entier.", nom_type(t)));
                return Ok(self.valeur_morte(Type::Texte));
            }
            valeurs[k] = Some(v);
        }
        let pas = match valeurs[2] {
            Some(v) => v,
            None => self.constante(Constante::Entier(1), Type::Entier),
        };
        if pas.entier.is_none_or(|n| n == 0) {
            let zero = self.constante(Constante::Entier(0), Type::Entier);
            let nul = self.f.local(Type::Bool);
            self.emettre(Instr::Comparer { dst: nul, op: fir::Cmp::Egal, a: pas.local, b: zero.local });
            let (erreur, suite) = (self.f.bloc(), self.f.bloc());
            self.terminer(Fin::Si { cond: nul, alors: erreur, sinon: suite });
            self.aller(erreur);
            let echec = self.echec();
            self.lever_message("Tranche: le pas ne peut pas être zéro.", echec);
            self.aller(suite);
        }
        let dst = self.f.local(Type::Texte);
        self.emettre(Instr::TrancheTexte {
            dst,
            texte: o.local,
            debut: valeurs[0].map(|v| v.local),
            fin: valeurs[1].map(|v| v.local),
            pas: pas.local,
        });
        Ok(Val::temp(dst))
    }

    /// Sans runtime, `obj[index] <- v` (`v` déjà évaluée) : l'index, puis
    /// l'objet. Un texte est reconstruit (le caractère remplacé par `v` mise
    /// en texte, un texte neuf : les copies du texte ne changent pas) et
    /// réaffecté à la cible, comme l'interpréteur.
    fn affecter_index_autonome(&mut self, obj: &'p Expr, index: &'p Expr, v: Val) -> Result<(), Erreur> {
        let i = self.expr(index)?;
        let o = self.expr(obj)?;
        if matches!(self.type_de(o.local), Type::Liste(_)) {
            self.ecrire_liste(o, i, v);
            return Ok(());
        }
        if matches!(self.type_de(o.local), Type::Dict(_)) {
            self.ecrire_dict(o, i, v, "d[k] <- …");
            return Ok(());
        }
        if self.type_de(o.local) != Type::Texte {
            // Les autres valeurs sont celles de la runtime (refusées).
            let (v, i, o) = (self.en_dyn(v), self.en_dyn(i), self.en_dyn(o));
            let texte = self.f.local(Type::Dyn);
            let echec = self.echec();
            self.emettre(Instr::IndexerEcrire { texte, objet: o.local, index: i.local, valeur: v.local, echec });
            return Ok(());
        }
        let tv = self.type_de(v.local);
        if !matches!(tv, Type::Texte | Type::Entier | Type::Reel | Type::Bool) {
            self.refuser(format!(
                "« t[i] <- … » d'une valeur « {} » dans un texte (la valeur mise en texte) : {SANS_RUNTIME}.", nom_type(tv)));
            return Ok(());
        }
        if !self.index_entier(i) {
            return Ok(());
        }
        let v = self.vers_texte(v);
        let dst = self.f.local(Type::Texte);
        let echec = self.echec();
        self.emettre(Instr::RemplacerCaractere { dst, texte: o.local, indice: i.local, valeur: v.local, echec });
        let t = Val::temp(dst);
        match obj {
            Expr::Ident(nom) => self.affecter(nom, t),
            Expr::Index { obj, index } => self.affecter_index_autonome(obj, index, t),
            _ => {
                let echec = self.echec();
                self.lever_message("Affectation dans un texte : cible non réassignable (variable, index ou attribut attendu).", echec);
                Ok(())
            }
        }
    }

    /// Sans runtime, `por cadhuna c in t` : les caractères du texte pris au
    /// départ (retenu pendant le parcours : le corps peut changer la
    /// variable), un par tour, en temps linéaire ; la variable est neuve à
    /// chaque tour.
    fn por_cadhuna_texte(&mut self, vars: &[String], v: Val, corps: &'p [Stmt]) -> Result<(), Erreur> {
        let [var] = vars else {
            self.refuser(format!("« por cadhuna » à plusieurs variables sur un texte : {SANS_RUNTIME}."));
            return Ok(());
        };
        let source = self.local_variable(v);
        let n = self.f.local(Type::Entier);
        self.emettre(Instr::OctetsTexte { dst: n, texte: source });
        let pos = self.f.local(Type::Entier);
        self.emettre(Instr::Constante { dst: pos, val: Constante::Entier(0) });
        let (test, corps_b, suivant, sortie) = (self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Saut(test));
        self.aller(test);
        let encore = self.f.local(Type::Bool);
        self.emettre(Instr::Comparer { dst: encore, op: fir::Cmp::Inferieur, a: pos, b: n });
        self.terminer(Fin::Si { cond: encore, alors: corps_b, sinon: sortie });
        self.aller(corps_b);
        let c = self.f.local(Type::Texte);
        self.emettre(Instr::CaractereA { dst: c, suite: pos, texte: source, position: pos });
        self.portees.push(HashMap::new());
        self.lier(var, Var { local: c, typee: None, conteneur: None });
        self.boucles.push(Boucle { continuer: suivant, sortie, finaux: self.finaux.len() });
        let r = self.bloc_ast(corps);
        self.boucles.pop();
        self.portees.pop();
        r?;
        self.terminer(Fin::Saut(suivant));
        self.aller(suivant);
        self.terminer(Fin::Saut(test));
        // Après le parcours, le texte et le dernier caractère sont rendus.
        self.aller(sortie);
        let vide = self.texte("");
        for l in [source, c] {
            self.emettre(Instr::TexteConstant { dst: l, texte: vide });
        }
        Ok(())
    }

    /// Sans runtime : refus d'un calcul sur des entiers sans type (variable
    /// de boucle, entiers écrits en chiffres), qui seraient sans limite.
    /// `operandes` : chaque valeur, et l'expression qui l'a donnée. Le
    /// message propose la variable typée à écrire, avec le code du programme
    /// et un nom qu'il n'emploie pas.
    fn refuser_calcul_libre(&mut self, operandes: &[(fir::Local, &Expr)]) {
        // Une variable `entier` garde le registre de la valeur qu'elle a reçue
        // (`quet n: entier <- d[k]`) : elle n'est pas en cause.
        let typee = |e: &Expr| matches!(e, Expr::Ident(n) if self.lexical(n).is_some_and(|v| matches!(v.typee, Some(Statique::Entier))));
        let trouve = operandes.iter().filter(|(_, e)| !typee(e)).find_map(|(l, e)| Some((self.libres.get(l)?, *e)));
        let message = match trouve {
            Some((Libre::Parcours(n), _)) => format!(
                "calcul sur « {n} », variable de boucle : c'est un entier sans type (sans limite). Copiez-la dans une \
                 variable typée (« quet {k}: entier <- {n} ») et calculez avec elle.", k = self.nom_libre("k")),
            Some((Libre::Boucle(n), _)) => format!(
                "calcul sur « {n} », variable de boucle : c'est un entier sans type (sans limite). Écrivez \
                 « de {n}: entier <- … » et calculez avec elle."),
            Some((Libre::Copie { nom: n, fonction }, _)) => format!(
                "calcul sur « {n} », variable du niveau principal lue par « {fonction} » : dans la fonction, sa copie est \
                 un entier sans type (sans limite). Copiez-la dans une variable typée (« quet {k}: entier <- {n} ») et \
                 calculez avec elle.", k = self.nom_libre("k")),
            Some((Libre::Resultat(f), _)) => format!(
                "calcul sur le résultat de « {f} » : c'est un entier sans type (sans limite). Mettez-le dans une variable \
                 typée (« quet {k}: entier <- {f}(…) ») et calculez avec elle.", k = self.nom_libre("k")),
            Some((Libre::Element, e)) => self.conseil_lecture(e, "élément d'une liste", "un élément de liste (« l[i] », « l.pop() »)", "l[i]"),
            Some((Libre::Valeur, e)) => self.conseil_lecture(
                e, "valeur d'un dictionnaire", "une valeur de dictionnaire (« d[k] », « d.obtenir(k, …) »)", "d[k]"),
            None => "calcul entre entiers écrits en chiffres : sans type, ils sont sans limite. Écrivez le résultat, ou \
                     mettez l'un d'eux dans une variable typée (« quet n: entier <- … »)."
                .to_string(),
        };
        self.refuser(message);
    }

    /// Message qui refuse un calcul sur l'entier lu par `e` dans une liste
    /// ou un dictionnaire : la variable typée à écrire, puis le calcul (en
    /// entier pour `d[k] +<- 1`, qui range aussi son résultat). Si `e` est
    /// trop compliquée pour être récrite, `sorte` et `exemple`.
    fn conseil_lecture(&self, e: &Expr, role: &str, sorte: &str, exemple: &str) -> String {
        let fichier = super::modules::fichier_de(self.ligne);
        let n = self.nom_libre("n");
        let ecrite = ecrit::ecrire(e, fichier);
        let sujet = ecrite.as_ref().map_or_else(|| sorte.to_string(), |t| format!("« {t} », {role}"));
        // `d[k] <- d[k] + 1` : la valeur calculée doit revenir dans `d[k]`.
        let rangee = self.ecriture.filter(|(obj, index, _)| ecrite.is_some() && ecrit::ecrire_index(obj, index, fichier) == ecrite);
        let suite = match (&ecrite, rangee) {
            (Some(lue), Some((.., valeur))) => match ecrit::ecrire_calcul_avec(valeur, lue, &n, fichier) {
                Some(calcul) => format!("écrivez « {lue} <- {calcul} »"),
                None => format!("calculez avec « {n} » et rangez le résultat (« {lue} <- … »)"),
            },
            _ => format!("calculez avec « {n} »"),
        };
        format!(
            "calcul sur {sujet} : c'est un entier sans type (sans limite). Passez par une variable typée : \
             « quet {n}: entier <- {} », puis {suite}.", ecrite.as_deref().unwrap_or(exemple))
    }

    /// Un nom de variable que le programme n'emploie pas, `prefere` si
    /// possible.
    fn nom_libre(&self, prefere: &str) -> String {
        let a = self.s.analyse;
        let pris = |nom: &str| {
            let meme = |n: &str| super::modules::sans_marques(n) == nom;
            a.noms_lies().any(meme) || a.fonctions.iter().any(|f| meme(f.nom))
        };
        let lettres = [prefere, "n", "k", "m", "x", "y", "z"].into_iter().map(str::to_string);
        lettres.chain((2..).map(|i| format!("{prefere}{i}"))).find(|nom| !pris(nom)).expect("une suite sans fin")
    }

    fn incoherence(&self) -> Erreur {
        Erreur::nouvelle(self.ligne, "incohérence interne du typage (opération entière typée sur une valeur dynamique) : \
                                      merci de signaler ce programme.")
    }

    /// Lecture d'un nom qu'aucune variable visible ne porte.
    fn nom_absent(&mut self, nom: &str) -> Result<Val, Erreur> {
        // Liée ailleurs dans le programme : selon l'exécution, l'interpréteur
        // la trouverait peut-être (portée dynamique).
        if self.s.analyse.est_liee(nom) {
            return Err(self.nom_inconnu(nom));
        }
        // Constantes et fonctions usuelles que l'interpréteur donne à un nom
        // libre (`maths::constante`, `maths::fonction_valeur`).
        match nom {
            "∞" | "infini" => return Ok(self.constante(Constante::Reel(f64::INFINITY), Type::Reel)),
            "π" | "pi" | "e" | "τ" | "tau" | "φ" | "phi" => {
                return Err(non_pris(self.ligne, &format!("la constante exacte « {nom} » (module de mathématiques)")))
            }
            "i" => return Err(non_pris(self.ligne, "le nombre complexe « i »")),
            _ => {}
        }
        if crate::maths::fonction_valeur(nom).is_some() {
            return Err(non_pris(self.ligne, &format!("la fonction « {nom} » employée comme valeur")));
        }
        // Définie nulle part : l'erreur de l'interpréteur, à l'exécution.
        let indice = self.suggestion_variable(nom)?.map(|s| self.texte(&s));
        let message = self.texte(&format!("Variable '{nom}' inconnue."));
        let echec = self.echec();
        self.emettre(Instr::Lever { erreur: fir::Erreur::Message { message, indice }, echec });
        self.terminer(Fin::Inaccessible);
        Ok(self.valeur_morte(Type::Dyn))
    }

    /// Suggestion de l'interpréteur pour une variable inconnue : le nom le
    /// plus proche parmi les variables visibles, celles des fonctions
    /// appelantes comprises (portée dynamique). Dans une fonction, ces
    /// dernières dépendent de l'appel : si elles pouvaient changer la
    /// suggestion, la compilation refuse le programme.
    fn suggestion_variable(&self, nom: &str) -> Result<Option<String>, Erreur> {
        let a = self.s.analyse;
        // Sûrement visibles : les variables de la portée, les fonctions déjà
        // définies (et, dans une fonction, les variables du niveau principal
        // liées avant elle).
        let mut sures: Vec<&str> = self.portees.iter().flat_map(|p| p.keys().map(String::as_str)).collect();
        match self.ou {
            Ou::Principal => {
                sures.extend(a.fonctions.iter().filter(|g| g.indice < self.position).map(|g| g.nom));
                return Ok(crate::error::suggest(nom, sures));
            }
            Ou::Fonction(f) => {
                let limite = a.fonctions[f].indice + 1;
                sures.extend(a.fonctions.iter().filter(|g| g.indice < limite).map(|g| g.nom));
                sures.extend(a.fonctions[f].liees_avant.iter().copied());
            }
            // Ses copies sont visibles ; les fonctions, selon l'appel.
            Ou::Fermeture(_) => sures.extend(self.copies.iter().map(String::as_str)),
        }
        let sure = crate::error::suggest(nom, sures.iter().copied());
        let possibles = sures.iter().copied().chain(a.noms_lies()).chain(a.fonctions.iter().map(|g| g.nom));
        if crate::error::suggest(nom, possibles) != sure {
            let fonction = a.nom_de(self.ou);
            return Err(Erreur::nouvelle(self.ligne, format!(
                "« {fonction} » lit « {nom} », qui n'est définie nulle part : l'interpréteur s'arrêterait sur « Variable \
                 '{nom}' inconnue. », avec une suggestion qui dépend des variables de la fonction appelante (portée \
                 dynamique). Vérifiez ce nom.")));
        }
        Ok(sure)
    }

    fn nom_inconnu(&self, nom: &str) -> Erreur {
        match self.ou {
            Ou::Fonction(f) if super::modules::est_de_module(nom) => {
                let fonction = self.s.analyse.fonctions[f].nom;
                non_pris(self.ligne, &format!(
                    "« {fonction} » lit « {nom} », variable de son module définie après elle (définissez-la avant la fonction)"))
            }
            Ou::Fonction(f) => {
                let fonction = self.s.analyse.fonctions[f].nom;
                Erreur::nouvelle(self.ligne, format!(
                    "« {fonction} » lit « {nom} », qui n'est ni un de ses paramètres, ni une de ses variables, ni une variable \
                     définie avant elle au niveau principal : dans l'interpréteur, elle prendrait celle d'une fonction \
                     appelante. Passez « {nom} » en paramètre."))
            }
            Ou::Fermeture(k) => {
                if let Some(e) = self.elle_meme(nom) {
                    return e;
                }
                Erreur::nouvelle(self.ligne, format!(
                    "« {} » lit « {nom} », qui n'est ni un de ses paramètres, ni une de ses variables, ni une variable \
                     visible là où elle est créée : dans l'interpréteur, elle prendrait celle d'une fonction appelante \
                     (portée dynamique). Définissez « {nom} » avant de créer la fonction, ou passez-la en paramètre.",
                    self.s.analyse.fermetures[k].nom))
            }
            Ou::Principal => Erreur::nouvelle(self.ligne, format!("« {nom} » n'est pas définie à cet endroit.")),
        }
    }

    /// Dans une fermeture, `nom` est-il son propre nom (`savir nom(…)` dans un
    /// bloc, ou variable qui la reçoit) ? Il n'est pas visible dans son corps.
    fn elle_meme(&self, nom: &str) -> Option<Erreur> {
        let Ou::Fermeture(k) = self.ou else { return None };
        let info = &self.s.analyse.fermetures[k];
        ((info.nommee && info.nom == nom) || info.variable == Some(nom)).then(|| Erreur::nouvelle(self.ligne, format!(
            "« {nom} » s'emploie elle-même : définie dans un bloc, dans une fonction ou comme valeur d'une variable, son \
             nom n'est trouvé par l'interpréteur que si le bloc qui la crée est encore en cours (portée dynamique). \
             Définissez-la au niveau principal (« savir {nom}(…) »).")))
    }

    /// `a op b`, dont les opérandes s'écrivent `ecrits` dans le programme.
    fn binop(&mut self, op: &BinOp, a: Val, b: Val, ecrits: [&Expr; 2]) -> Result<Val, Erreur> {
        let (ta, tb) = (self.type_de(a.local), self.type_de(b.local));
        if self.s.autonome && (matches!(ta, Type::Dict(_)) || matches!(tb, Type::Dict(_))) {
            return Ok(self.binop_dict(op, a, b));
        }
        if self.s.autonome && (matches!(ta, Type::Liste(_)) || matches!(tb, Type::Liste(_))) {
            return Ok(self.binop_liste(op, a, b));
        }
        if self.s.autonome && (ta == Type::Texte || tb == Type::Texte) {
            return Ok(self.binop_texte(op, a, b));
        }
        let numerique = |t: Type| matches!(t, Type::Entier | Type::Reel);
        let cmp = match op {
            BinOp::Eq => Some(fir::Cmp::Egal),
            BinOp::Ne => Some(fir::Cmp::Different),
            BinOp::Lt => Some(fir::Cmp::Inferieur),
            BinOp::Gt => Some(fir::Cmp::Superieur),
            BinOp::Le => Some(fir::Cmp::InferieurEgal),
            BinOp::Ge => Some(fir::Cmp::SuperieurEgal),
            _ => None,
        };
        if matches!(op, BinOp::In | BinOp::NotIn) {
            let (x, c) = (self.en_dyn(a), self.en_dyn(b));
            let dst = self.f.local(Type::Bool);
            let echec = self.echec();
            self.emettre(Instr::Contient { dst, element: x.local, collection: c.local, nier: *op == BinOp::NotIn, echec });
            return Ok(Val::temp(dst));
        }
        if let Some(cmp) = cmp {
            let dst = self.f.local(Type::Bool);
            if (ta == Type::Entier && tb == Type::Entier) || (ta == Type::Bool && tb == Type::Bool) {
                self.emettre(Instr::Comparer { dst, op: cmp, a: a.local, b: b.local });
            } else if numerique(ta) && numerique(tb) {
                let (x, y) = (self.en_reel(a), self.en_reel(b));
                self.emettre(Instr::Comparer { dst, op: cmp, a: x.local, b: y.local });
            } else {
                let (x, y) = (self.en_dyn(a), self.en_dyn(b));
                let echec = self.echec();
                self.emettre(Instr::ComparerDyn { dst, op: cmp, a: x.local, b: y.local, echec });
            }
            return Ok(Val::temp(dst));
        }
        let reel = match op {
            BinOp::Add => Some(fir::OpReel::Ajouter),
            BinOp::Sub => Some(fir::OpReel::Soustraire),
            BinOp::Mul => Some(fir::OpReel::Multiplier),
            BinOp::Div => Some(fir::OpReel::Diviser),
            BinOp::Mod if self.s.autonome => Some(fir::OpReel::Modulo),
            _ => None,
        };
        if let Some(r) = reel.filter(|_| numerique(ta) && numerique(tb) && (ta == Type::Reel || tb == Type::Reel)) {
            // Réel et nombre : même calcul que la règle dynamique.
            let (x, y) = (self.en_reel(a), self.en_reel(b));
            let dst = self.f.local(Type::Reel);
            let echec = self.echec();
            self.emettre(Instr::OpReel { dst, op: r, a: x.local, b: y.local, echec });
            return Ok(Val::temp(dst));
        }
        if *op == BinOp::Div && ta == Type::Entier && tb == Type::Entier {
            let dst = self.f.local(Type::Reel);
            let echec = self.echec();
            self.emettre(Instr::DivEntiers { dst, a: a.local, b: b.local, echec });
            return Ok(Val::temp(dst));
        }
        if self.s.autonome {
            if ta == Type::Entier && tb == Type::Entier {
                self.refuser_calcul_libre(&[(a.local, ecrits[0]), (b.local, ecrits[1])]);
            } else if numerique(ta) && numerique(tb) && *op == BinOp::FloorDiv {
                self.refuser(format!(
                    "« // » avec un réel : son résultat est un entier ou un réel selon sa taille ; {SANS_RUNTIME}. \
                     Écrivez « quet k: entier <- plancher(a / b) »"
                ));
            } else if numerique(ta) && numerique(tb) {
                self.refuser(format!("« ** » avec un réel (puissance réelle) : {SANS_RUNTIME}."));
            } else if ta == Type::Bool || tb == Type::Bool {
                self.refuser("calcul avec un booléen : sans runtime, il faut des nombres (écrivez « 1 si b autrement 0 »).");
            }
        }
        let dyn_op = match op {
            BinOp::Add => fir::OpDyn::Ajouter,
            BinOp::Sub => fir::OpDyn::Soustraire,
            BinOp::Mul => fir::OpDyn::Multiplier,
            BinOp::Div => fir::OpDyn::Diviser,
            BinOp::FloorDiv => fir::OpDyn::DiviserPlancher,
            BinOp::Mod => fir::OpDyn::Modulo,
            BinOp::Pow => fir::OpDyn::Puissance,
            _ => return Err(Erreur::nouvelle(self.ligne, "incohérence interne : opérateur non vérifié par l'analyse")),
        };
        let (x, y) = (self.en_dyn(a), self.en_dyn(b));
        let dst = self.f.local(Type::Dyn);
        let echec = self.echec();
        self.emettre(Instr::OpDyn { dst, op: dyn_op, a: x.local, b: y.local, echec });
        Ok(Val::temp(dst))
    }

    /// Sans runtime, `a op b` avec un texte : deux textes comparés ou mis
    /// bout à bout, un texte et un nombre ou un booléen mis bout à bout (la
    /// valeur écrite comme `dist` l'écrit, ce qui fait aussi les textes
    /// interpolés), un texte répété un nombre (entier) de fois ; le reste
    /// est refusé.
    fn binop_texte(&mut self, op: &BinOp, a: Val, b: Val) -> Val {
        let (ta, tb) = (self.type_de(a.local), self.type_de(b.local));
        // L'autre opérande, s'il n'est pas un texte.
        let autre = if ta == Type::Texte { tb } else { ta };
        let cmp = match op {
            BinOp::Eq => Some(fir::Cmp::Egal),
            BinOp::Ne => Some(fir::Cmp::Different),
            BinOp::Lt => Some(fir::Cmp::Inferieur),
            BinOp::Gt => Some(fir::Cmp::Superieur),
            BinOp::Le => Some(fir::Cmp::InferieurEgal),
            BinOp::Ge => Some(fir::Cmp::SuperieurEgal),
            _ => None,
        };
        if let Some(cmp) = cmp {
            if ta == tb {
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::Comparer { dst, op: cmp, a: a.local, b: b.local });
                return Val::temp(dst);
            }
            self.refuser(format!("comparer un texte et un « {} » : {SANS_RUNTIME}.", nom_type(autre)));
            return self.valeur_morte(Type::Bool);
        }
        match op {
            BinOp::Add if ta == tb => {
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::Concatener { dst, a: a.local, b: b.local });
                Val::temp(dst)
            }
            BinOp::Add if matches!(autre, Type::Entier | Type::Reel | Type::Bool) => {
                let (x, y) = (self.vers_texte(a), self.vers_texte(b));
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::Concatener { dst, a: x.local, b: y.local });
                Val::temp(dst)
            }
            BinOp::Add => {
                self.refuser(format!(
                    "« + » d'un texte et d'une valeur « {} » (la valeur mise en texte) : {SANS_RUNTIME}.", nom_type(autre)));
                self.valeur_morte(Type::Texte)
            }
            BinOp::Mul if autre == Type::Entier => {
                let (texte, fois) = if ta == Type::Texte { (a, b) } else { (b, a) };
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::Repeter { dst, texte: texte.local, fois: fois.local });
                Val::temp(dst)
            }
            BinOp::Mul => {
                self.refuser(format!(
                    "« * » d'un texte et d'un « {} » : sans runtime, un texte se répète un nombre entier de fois ; \
                     l'erreur de ce calcul est {SANS_RUNTIME}.", nom_type(autre)));
                self.valeur_morte(Type::Texte)
            }
            BinOp::In | BinOp::NotIn if tb == Type::Texte && matches!(ta, Type::Texte | Type::Entier | Type::Reel | Type::Bool) => {
                // Comme l'interpréteur : la valeur de gauche mise en texte.
                let motif = self.vers_texte(a);
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ContientTexte { dst, texte: b.local, motif: motif.local });
                if *op == BinOp::In {
                    return Val::temp(dst);
                }
                let non = self.f.local(Type::Bool);
                self.emettre(Instr::Non { dst: non, src: dst });
                Val::temp(non)
            }
            BinOp::In | BinOp::NotIn if tb == Type::Texte => {
                self.refuser(format!("« in » d'une valeur « {} » dans un texte (la valeur mise en texte) : {SANS_RUNTIME}.", nom_type(ta)));
                self.valeur_morte(Type::Bool)
            }
            BinOp::In | BinOp::NotIn => {
                self.refuser(format!("« in » dans un « {} » (ce n'est pas une collection) : {SANS_RUNTIME}.", nom_type(tb)));
                self.valeur_morte(Type::Bool)
            }
            _ => {
                self.refuser(format!("ce calcul avec un texte (seuls + et * en font un texte) : {SANS_RUNTIME}."));
                self.valeur_morte(Type::Texte)
            }
        }
    }

    /// Sans runtime, un entier, un réel, un booléen, une liste ou un
    /// dictionnaire écrit en texte, comme `dist` l'écrit ; un texte reste
    /// lui-même. Un entier écrit en chiffres devient un texte constant.
    fn vers_texte(&mut self, v: Val) -> Val {
        let t = self.type_de(v.local);
        if t == Type::Texte {
            return v;
        }
        let dst = self.f.local(Type::Texte);
        if let Type::Liste(_) = t {
            self.emettre(Instr::ListeEnTexte { dst, liste: v.local });
        } else if let Type::Dict(_) = t {
            self.emettre(Instr::DictEnTexte { dst, dict: v.local });
        } else if let (Type::Entier, Some(n)) = (t, v.entier) {
            let texte = self.texte(&n.to_string());
            self.emettre(Instr::TexteConstant { dst, texte });
        } else {
            self.emettre(Instr::VersTexte { dst, src: v.local });
        }
        Val::temp(dst)
    }

    /// `a et b`, `a ou b` : court-circuit, résultat booléen.
    fn et_ou(&mut self, et: bool, gauche: &'p Expr, droite: &'p Expr) -> Result<Val, Erreur> {
        let dst = self.f.local(Type::Bool);
        let a = self.expr(gauche)?;
        let a = self.verite(a);
        let (evaluer, court, fin) = (self.f.bloc(), self.f.bloc(), self.f.bloc());
        let (alors, sinon) = if et { (evaluer, court) } else { (court, evaluer) };
        self.terminer(Fin::Si { cond: a.local, alors, sinon });
        self.aller(court);
        self.emettre(Instr::Constante { dst, val: Constante::Bool(!et) });
        self.terminer(Fin::Saut(fin));
        self.aller(evaluer);
        let b = self.expr(droite)?;
        let b = self.verite(b);
        self.emettre(Instr::Copier { dst, src: b.local });
        self.terminer(Fin::Saut(fin));
        self.aller(fin);
        Ok(Val::temp(dst))
    }

    /// `c ? a : b` (`a si c autrement b`).
    /// `a si cond autrement b` ; `contexte` : à un endroit annoté
    /// `liste[T]`, celui de chaque branche.
    fn ternaire(&mut self, cond: &'p Expr, a: &'p Expr, b: &'p Expr, branches: Branches) -> Result<Val, Erreur> {
        let c = self.expr(cond)?;
        let c = self.verite(c);
        let (ba, bb, fin) = (self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Si { cond: c.local, alors: ba, sinon: bb });
        self.aller(ba);
        let va = self.branche(a, branches)?;
        let fin_a = self.bloc;
        self.aller(bb);
        let vb = self.branche(b, branches)?;
        let fin_b = self.bloc;
        // Même type des deux côtés : gardé ; sinon valeur dynamique.
        let (ta, tb) = (self.type_de(va.local), self.type_de(vb.local));
        let t = if ta == tb { ta } else { Type::Dyn };
        let dst = self.f.local(t);
        self.sans_type_de_l_une(dst, va.local, vb.local);
        for (bloc, v) in [(fin_a, va), (fin_b, vb)] {
            self.aller(bloc);
            let v = if t == Type::Dyn { self.en_dyn(v) } else { v };
            self.emettre(Instr::Copier { dst, src: v.local });
            self.terminer(Fin::Saut(fin));
        }
        self.aller(fin);
        Ok(Val::temp(dst))
    }

    fn branche(&mut self, e: &'p Expr, branches: Branches) -> Result<Val, Erreur> {
        match branches {
            Branches::Simples => self.expr(e),
            Branches::Liste(ctx) => self.expr_place(e, ctx),
            Branches::Marquees => self.expr_marquee(e),
            Branches::Conteneurs => self.expr_conteneur(e),
        }
    }

    // ─── Conteneurs typés ─────────────────────────────────────────────────

    /// Valeur d'une expression à un endroit annoté `liste[T]` ou
    /// `dict[texte, V]` : les conteneurs qu'elle crée (littéral,
    /// compréhension, tranche, `+`, `*`, méthode ou prédéfinie créatrice,
    /// `copie_profonde`), à chaque niveau, sont marqués, puis y naissent
    /// typés, comme `eval_attendu` dans l'interpréteur. Sans runtime, voir
    /// [`Corps::expr_liste_autonome`].
    fn expr_place(&mut self, e: &'p Expr, contexte: fir::ContexteListe) -> Result<Val, Erreur> {
        if self.s.autonome {
            return self.expr_liste_autonome(e, contexte);
        }
        let genre = match contexte {
            fir::ContexteListe::Connu { type_conteneur, .. } => TypeConteneur::de_code(type_conteneur),
            fir::ContexteListe::Argument { .. } => None,
        };
        let index = &self.s.analyse.index;
        let predefinie = |n: &str| !index.contains_key(n);
        let v = match genre {
            Some(TypeConteneur::Liste(_)) if crate::listes_typees::cree_une_liste(e, &predefinie) => self.expr_marquee(e)?,
            Some(TypeConteneur::Dict(_)) if crate::listes_typees::cree_un_dict(e, &predefinie) => self.expr_conteneur(e)?,
            // Le paramètre dira, à l'exécution, s'il attend l'un ou l'autre.
            None if crate::listes_typees::cree_un_conteneur(e, &predefinie) => self.expr_conteneur(e)?,
            _ => return self.expr(e),
        };
        Ok(self.naitre(v, contexte))
    }

    /// Comme [`Corps::expr_marquee`], là où un `dict[texte, V]` peut être
    /// attendu : un dictionnaire que l'expression crée est marqué, lui et
    /// les listes de ses valeurs. (Ailleurs, un dictionnaire ne prend pas de
    /// type : il n'en existe pas dans un autre conteneur typé.)
    fn expr_conteneur(&mut self, e: &'p Expr) -> Result<Val, Erreur> {
        match e {
            Expr::Ternary { cond, then_val, else_val } => self.ternaire(cond, then_val, else_val, Branches::Conteneurs),
            Expr::Dict(paires) => {
                let dst = self.f.local(Type::Dyn);
                self.emettre(Instr::Dict { dst, paires: Vec::new() });
                for (k, v) in paires {
                    self.poser_paire_marquee(dst, k, v)?;
                }
                Ok(self.marquer(Val::temp(dst), false))
            }
            Expr::DictComp { key, val, var, iter, cond } => {
                let v = self.comprehension(Produit::DictMarque(key, val), var, iter, cond.as_deref())?;
                Ok(self.marquer(v, false))
            }
            _ => self.expr_marquee(e),
        }
    }

    /// L'expression crée-t-elle une liste neuve (voir
    /// `crate::listes_typees::cree_une_liste`) ?
    fn cree_une_liste(&self, e: &'p Expr) -> bool {
        let index = &self.s.analyse.index;
        crate::listes_typees::cree_une_liste(e, &|n| !index.contains_key(n))
    }

    /// Valeur d'une expression en route vers une place qui peut être typée
    /// (`eval_marque` dans l'interpréteur) : chaque liste qu'elle crée, à
    /// chaque niveau, est marquée si rien d'autre ne la tient ; elle prendra
    /// le type de sa place en y arrivant (`NaitreListe`, ou les services
    /// qui écrivent dans une liste), ou redeviendra sans type.
    fn expr_marquee(&mut self, e: &'p Expr) -> Result<Val, Erreur> {
        match e {
            Expr::Ternary { cond, then_val, else_val } => self.ternaire(cond, then_val, else_val, Branches::Marquees),
            Expr::BinOp { left, op: op @ (BinOp::Add | BinOp::Mul), right } => {
                let a = self.expr_marquee(left)?;
                let b = self.expr_marquee(right)?;
                let v = self.binop(op, a, b, [left, right])?;
                Ok(self.marquer(v, false))
            }
            Expr::List(elements) => {
                let mut locaux = Vec::with_capacity(elements.len());
                for e in elements {
                    let v = self.expr_marquee(e)?;
                    locaux.push(self.en_dyn(v).local);
                }
                let dst = self.f.local(Type::Dyn);
                self.emettre(Instr::Liste { dst, elements: locaux });
                Ok(self.marquer(Val::temp(dst), false))
            }
            Expr::ListComp { expr, var, iter, cond } => {
                let v = self.comprehension(Produit::ListeMarquee(expr), var, iter, cond.as_deref())?;
                Ok(self.marquer(v, false))
            }
            _ => match self.creatrice(e) {
                Creatrice::Non => self.expr(e),
                Creatrice::Oui { profonde } => {
                    let v = self.expr(e)?;
                    Ok(self.marquer(v, profonde))
                }
                Creatrice::SaufVariable { variable, profonde } => {
                    // Lue avant l'appel, comme l'interpréteur choisit avant.
                    let est_savir = fari_abi::predefinie::numero("est_savir").expect("« est_savir » est prédéfinie") as u32;
                    let ligne = self.ligne;
                    let d = self.en_dyn(Val { local: variable, temporaire: false, entier: None });
                    let t = self.predefinie_numero(est_savir, vec![d.local], ligne);
                    let savir = self.verite(t);
                    let v = self.expr(e)?;
                    let v = self.en_dyn(v);
                    let (marquer, fin) = (self.f.bloc(), self.f.bloc());
                    self.terminer(Fin::Si { cond: savir.local, alors: fin, sinon: marquer });
                    self.aller(marquer);
                    self.marquer(v, profonde);
                    self.terminer(Fin::Saut(fin));
                    self.aller(fin);
                    Ok(v)
                }
            },
        }
    }

    /// Marque la liste que l'expression vient de créer (voir
    /// [`Corps::expr_marquee`]) ; une valeur typée (entier…) n'en est pas une.
    fn marquer(&mut self, v: Val, profonde: bool) -> Val {
        if self.type_de(v.local) != Type::Dyn {
            return v;
        }
        self.emettre(Instr::MarquerListe { src: v.local, profonde });
        v
    }

    /// Valeur qui va entrer dans une liste (`m[i] <- v`, `m.ajouter(v)`…) :
    /// si le programme écrit une liste imbriquée et que la valeur crée une
    /// liste, ses listes sont marquées ; le service qui écrit les fait
    /// naître du type des éléments de `m`, ou leur rend leur état sans type.
    fn expr_entrante(&mut self, e: &'p Expr) -> Result<Val, Erreur> {
        if !self.s.autonome && crate::listes_typees::imbriquees_vues() && self.cree_une_liste(e) {
            self.expr_marquee(e)
        } else {
            self.expr(e)
        }
    }

    /// Comme [`Corps::expr_entrante`], pour `d.mettre_a_jour(e)` : ce sont
    /// les listes du dictionnaire donné qui entrent dans `d`.
    fn expr_entrante_dict(&mut self, e: &'p Expr) -> Result<Val, Erreur> {
        let index = &self.s.analyse.index;
        if !self.s.autonome
            && crate::listes_typees::imbriquees_vues()
            && crate::listes_typees::cree_un_conteneur(e, &|n| !index.contains_key(n))
        {
            self.expr_conteneur(e)
        } else {
            self.expr(e)
        }
    }

    /// Une expression crée-t-elle un conteneur neuf ? `nom(…)` d'une
    /// prédéfinie créatrice seulement si aucune fonction du programme ne
    /// porte ce nom (et, pour une variable de ce nom, selon sa valeur).
    fn creatrice(&mut self, e: &'p Expr) -> Creatrice {
        match e {
            Expr::List(_) | Expr::ListComp { .. } | Expr::Slice { .. } => Creatrice::Oui { profonde: false },
            Expr::MethodCall { method, .. } if crate::listes_typees::methode_creatrice(method) => Creatrice::Oui { profonde: false },
            Expr::Call { name, args, .. }
                if crate::listes_typees::fonction_creatrice(name)
                    || crate::listes_typees::fonction_creatrice_de_dict(name)
                    || crate::listes_typees::copie_profonde(name, args) =>
            {
                let profonde = crate::listes_typees::copie_profonde(name, args);
                if self.s.analyse.index.contains_key(name.as_str()) {
                    return Creatrice::Non;
                }
                match self.chercher(name) {
                    Some(var) => Creatrice::SaufVariable { variable: var.local, profonde },
                    None => Creatrice::Oui { profonde },
                }
            }
            _ => Creatrice::Non,
        }
    }

    /// Fait naître typé, à l'endroit `contexte`, le conteneur marqué `v`.
    fn naitre(&mut self, v: Val, contexte: fir::ContexteListe) -> Val {
        let d = self.en_dyn(v);
        let echec = self.echec();
        self.emettre(Instr::NaitreListe { src: d.local, contexte, echec });
        d
    }

    /// Faut-il, pour un appel de valeur, lire la fonction avant ses
    /// arguments (les types de ses paramètres) ? Seulement si le programme
    /// écrit `liste[T]` ou `dict[texte, V]` et qu'un argument crée une liste
    /// ou un dictionnaire.
    fn listes_a_typer(&self, args: &'p [Expr]) -> bool {
        let index = &self.s.analyse.index;
        !self.s.autonome
            && crate::listes_typees::vues()
            && args.iter().any(|a| crate::listes_typees::cree_un_conteneur(a, &|n| !index.contains_key(n)))
    }

    /// Texte des paramètres `liste[T]` et `dict[texte, V]` d'une fonction
    /// employée comme valeur (voir `Service::Fermeture`) ; `None` s'il n'y
    /// en a pas.
    fn texte_listes(&mut self, params: &[Param]) -> Option<fir::Texte> {
        let types: Vec<Option<TypeConteneur>> = params.iter().map(|p| conteneur_de(p.type_ann.as_deref())).collect();
        if types.iter().all(Option::is_none) {
            return None;
        }
        let texte: Vec<String> =
            params.iter().zip(types).map(|(p, t)| format!("{}:{}", t.map_or(0, TypeConteneur::code), p.name)).collect();
        Some(self.texte(&texte.join("\0")))
    }

    /// Arguments d'un appel de valeur ; `fonction` : la valeur appelée, lue
    /// avant eux, si un conteneur créé par un argument doit naître typé
    /// selon le paramètre (voir [`Corps::listes_a_typer`]).
    fn arguments_de(&mut self, args: &'p [Expr], fonction: Option<fir::Local>) -> Result<Vec<fir::Local>, Erreur> {
        let Some(fonction) = fonction else {
            return self.arguments(args);
        };
        let index = &self.s.analyse.index;
        let creent: Vec<bool> = args.iter().map(|a| crate::listes_typees::cree_un_conteneur(a, &|n| !index.contains_key(n))).collect();
        let mut valeurs = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let v = match creent[i] {
                true => self.expr_place(a, fir::ContexteListe::Argument { fonction, indice: i as u32 })?,
                false => self.expr(a)?,
            };
            valeurs.push(self.en_dyn(v).local);
        }
        Ok(valeurs)
    }

    /// Arguments d'un appel, dans l'ordre, en valeurs dynamiques.
    fn arguments(&mut self, args: &'p [Expr]) -> Result<Vec<fir::Local>, Erreur> {
        let mut valeurs = Vec::with_capacity(args.len());
        for a in args {
            let v = self.expr(a)?;
            valeurs.push(self.en_dyn(v).local);
        }
        Ok(valeurs)
    }

    /// Valeur d'une expression dont la destination est un `entier` typé
    /// (variable, paramètre, résultat). Sans runtime, `plancher(x)` d'un réel
    /// (et `plafond`, `troncature`, `arrondir`) ou `abs(n)` d'un entier y est
    /// permis : son résultat, sans limite dans l'interpréteur, reste en
    /// attente de la conversion, qui donne la même erreur que lui s'il ne
    /// tient pas en 64 bits.
    fn expr_vers_entier(&mut self, e: &'p Expr) -> Result<Val, Erreur> {
        if self.s.autonome {
            if let Expr::Call { name, args, line } = e {
                let a = self.s.analyse;
                if !a.index.contains_key(name.as_str())
                    && self.lexical(name).is_none()
                    && !a.est_liee(name)
                    && !super::analyse::est_affichage(name)
                {
                    let ligne_appel = if *line > 0 { *line } else { self.ligne };
                    if let Some(v) = self.predefinie_autonome(name, args, ligne_appel, true)? {
                        return Ok(v);
                    }
                }
            }
        }
        self.expr(e)
    }

    /// Fonctions prédéfinies sans runtime (niveau 4) : celles des nombres
    /// dont le résultat a un type connu. `None` : une autre (refusée par
    /// l'appelant), sans avoir rien abaissé. Avec `vers_entier` (destination
    /// `entier` typée), un résultat entier sans limite est permis, en
    /// attente de la conversion.
    fn predefinie_autonome(&mut self, nom: &str, args: &'p [Expr], ligne_appel: usize, vers_entier: bool) -> Result<Option<Val>, Erreur> {
        if matches!(nom, "longueur" | "len") {
            return self.longueur_autonome(nom, args).map(Some);
        }
        if matches!(nom, "texte" | "str" | "en_chaine" | "chaine") {
            return self.texte_autonome(nom, args).map(Some);
        }
        if listes::est_trier(nom) {
            return self.trier_autonome(nom, args).map(Some);
        }
        if crate::listes_typees::copie_profonde(nom, args) {
            let v = self.expr(&args[0])?;
            return Ok(Some(self.copie_profonde_autonome(v)));
        }
        let Some(genre) = Numerique::de(nom) else { return Ok(None) };
        let mut valeurs = Vec::with_capacity(args.len());
        for a in args {
            valeurs.push(self.expr(a)?);
        }
        let n = valeurs.len();
        let (moins, plus, il_faut) = match genre {
            Numerique::MinMax(_) => (1, usize::MAX, "au moins un"),
            Numerique::Arrondir => (1, 2, "un ou deux (le nombre, puis ses chiffres après la virgule)"),
            _ => (1, 1, "un seul"),
        };
        if n < moins || n > plus {
            let s = if n > 1 { "s" } else { "" };
            self.refuser(format!("« {nom} » avec {n} argument{s} : sans runtime, il en faut {il_faut}."));
            return Ok(Some(self.valeur_morte(Type::Entier)));
        }
        let types: Vec<Type> = valeurs.iter().map(|v| self.type_de(v.local)).collect();
        // Les chiffres de `arrondir` sont lus plus bas.
        let nombres = if genre == Numerique::Arrondir { &types[..1] } else { &types[..] };
        if nombres.contains(&Type::Dyn) {
            self.refuser(format!("« {nom} » d'une valeur sans type : {SANS_RUNTIME}."));
            return Ok(Some(self.valeur_morte(Type::Entier)));
        }
        if nombres.contains(&Type::Bool) {
            self.refuser(format!(
                "« {nom} » d'un booléen : sans runtime, il faut un nombre (écrivez « 1 si b autrement 0 »)."));
            return Ok(Some(self.valeur_morte(Type::Entier)));
        }
        if types.contains(&Type::Texte) {
            self.refuser(format!("« {nom} » d'un texte : {SANS_RUNTIME}."));
            return Ok(Some(self.valeur_morte(Type::Entier)));
        }
        if types.iter().any(|t| matches!(t, Type::Liste(_))) {
            self.refuser(format!("« {nom} » d'une liste : {SANS_RUNTIME}."));
            return Ok(Some(self.valeur_morte(Type::Entier)));
        }
        if types.iter().any(|t| matches!(t, Type::Dict(_))) {
            self.refuser(format!("« {nom} » d'un dictionnaire : {SANS_RUNTIME}."));
            return Ok(Some(self.valeur_morte(Type::Entier)));
        }
        let (x, t) = (valeurs[0], types[0]);
        let reel = t == Type::Reel;
        let v = match genre {
            Numerique::Abs if reel => Val::temp(self.fonction_reelle(fir::FonctionReelle::Absolu, x.local)),
            Numerique::Abs => {
                if vers_entier {
                    return Ok(Some(self.en_attente(Attente::Absolu(x.local))));
                }
                self.refuser(format!(
                    "« {nom} » d'un entier : son résultat est sans limite (celui de -9223372036854775808 ne tient pas en \
                     64 bits) ; sans runtime, mettez-le dans une variable typée (« quet a: entier <- {nom}(…) »)."));
                self.valeur_morte(Type::Entier)
            }
            Numerique::Signe => {
                let dst = self.f.local(Type::Entier);
                if reel {
                    let s = self.fonction_reelle(fir::FonctionReelle::Signe, x.local);
                    self.emettre(Instr::ReelVersEntier { dst, src: s });
                } else {
                    self.emettre(Instr::FonctionEntiere { dst, f: fir::FonctionEntiere::Signe, src: x.local });
                }
                self.libre(dst, nom)
            }
            Numerique::Entier => {
                let dst = self.f.local(Type::Entier);
                if reel {
                    self.emettre(Instr::ReelVersEntier { dst, src: x.local });
                } else {
                    self.emettre(Instr::Copier { dst, src: x.local });
                }
                self.libre(dst, nom)
            }
            Numerique::Reel => self.en_reel(x),
            Numerique::Racine => {
                let r = self.en_reel(x);
                // Négatif : un résultat complexe, comme avec la runtime.
                let zero = self.constante(Constante::Reel(0.0), Type::Reel);
                let negatif = self.f.local(Type::Bool);
                self.emettre(Instr::Comparer { dst: negatif, op: fir::Cmp::Inferieur, a: r.local, b: zero.local });
                let (complexe, suite) = (self.f.bloc(), self.f.bloc());
                self.terminer(Fin::Si { cond: negatif, alors: complexe, sinon: suite });
                self.aller(complexe);
                let avant = self.s.m.texte(&format!("le résultat complexe de « {nom} » pour "));
                let apres = self.s.m.texte(
                    " : pas encore pris en charge par les programmes compilés (l'interpréteur l'exécute : « fari \
                     programme.fari »).");
                let echec = self.echec_a(ligne_appel);
                self.emettre(Instr::LeverAvecValeur { avant, valeur: x.local, apres, sans_decimale: false, echec });
                self.terminer(Fin::Inaccessible);
                self.aller(suite);
                Val::temp(self.fonction_reelle(fir::FonctionReelle::Racine, r.local))
            }
            Numerique::Arrondi(_) | Numerique::Arrondir if !reel => {
                // Un entier reste lui-même (les chiffres de `arrondir` ne
                // comptent pas).
                let dst = self.f.local(Type::Entier);
                self.emettre(Instr::Copier { dst, src: x.local });
                self.libre(dst, nom)
            }
            Numerique::Arrondi(f) => self.arrondi_entier(nom, f, x.local, vers_entier),
            Numerique::Arrondir => {
                let chiffres = match valeurs.get(1) {
                    None => Some(0),
                    Some(c) => c.entier.filter(|_| types[1] == Type::Entier),
                };
                match chiffres {
                    Some(0) => self.arrondi_entier(nom, fir::FonctionReelle::Proche, x.local, vers_entier),
                    Some(k) => {
                        // `nombres::arrondir`, le même calcul que l'interpréteur.
                        let f = 10f64.powi(k as i32);
                        if f == 0.0 || f.is_infinite() {
                            // (x × 0).round() / 0 et (x × ∞).round() / ∞ : NaN.
                            self.constante(Constante::Reel(f64::NAN), Type::Reel)
                        } else {
                            let f = self.constante(Constante::Reel(f), Type::Reel);
                            let echec = self.echec_a(ligne_appel);
                            let produit = self.f.local(Type::Reel);
                            self.emettre(Instr::OpReel { dst: produit, op: fir::OpReel::Multiplier, a: x.local, b: f.local, echec });
                            let proche = self.fonction_reelle(fir::FonctionReelle::Proche, produit);
                            let dst = self.f.local(Type::Reel);
                            self.emettre(Instr::OpReel { dst, op: fir::OpReel::Diviser, a: proche, b: f.local, echec });
                            Val::temp(dst)
                        }
                    }
                    None => {
                        self.refuser(format!(
                            "les chiffres de « {nom} » : sans runtime, écrivez-les en chiffres (le résultat est un entier \
                             pour 0 chiffre après la virgule, un réel sinon)."));
                        self.valeur_morte(Type::Reel)
                    }
                }
            }
            Numerique::MinMax(est_min) => {
                if types.iter().any(|u| *u != t) {
                    self.refuser(format!(
                        "« {nom} » d'entiers et de réels : son résultat est l'un ou l'autre selon les valeurs ; sans \
                         runtime, convertissez les entiers (« reel(n) »)."));
                    return Ok(Some(self.valeur_morte(t)));
                }
                // Comme l'interpréteur : `min` garde le premier s'il est plus
                // petit, `max` s'il est plus grand ; sinon (NaN compris) le
                // suivant.
                let res = self.f.local(t);
                self.emettre(Instr::Copier { dst: res, src: x.local });
                for v in &valeurs[1..] {
                    let garde = self.f.local(Type::Bool);
                    let (a, b) = if est_min { (res, v.local) } else { (v.local, res) };
                    self.emettre(Instr::Comparer { dst: garde, op: fir::Cmp::Inferieur, a, b });
                    let (prendre, suite) = (self.f.bloc(), self.f.bloc());
                    self.terminer(Fin::Si { cond: garde, alors: suite, sinon: prendre });
                    self.aller(prendre);
                    self.emettre(Instr::Copier { dst: res, src: v.local });
                    self.terminer(Fin::Saut(suite));
                    self.aller(suite);
                }
                if reel { Val::temp(res) } else { self.libre(res, nom) }
            }
        };
        Ok(Some(v))
    }

    /// `plancher(x)`, `plafond(x)`, `troncature(x)`, `arrondir(x)` d'un réel :
    /// un entier sans limite, ou le réel s'il est infini ou NaN. Sans
    /// runtime, seulement vers un `entier` typé.
    fn arrondi_entier(&mut self, nom: &str, f: fir::FonctionReelle, x: fir::Local, vers_entier: bool) -> Val {
        let r = self.fonction_reelle(f, x);
        if vers_entier {
            return self.en_attente(Attente::DeReel(r));
        }
        self.refuser(format!(
            "« {nom} » d'un réel : son résultat est un entier sans limite, ou un réel s'il est infini ; sans runtime, \
             mettez-le dans une variable typée (« quet k: entier <- {nom}(…) »)."));
        self.valeur_morte(Type::Entier)
    }

    fn fonction_reelle(&mut self, f: fir::FonctionReelle, src: fir::Local) -> fir::Local {
        let dst = self.f.local(Type::Reel);
        self.emettre(Instr::FonctionReelle { dst, f, src });
        dst
    }

    /// Résultat entier sans type d'une fonction prédéfinie (sans runtime).
    /// Sans runtime, `longueur(t)` d'un texte : son nombre de caractères
    /// (un entier sans type, comme le résultat des autres prédéfinies).
    fn longueur_autonome(&mut self, nom: &str, args: &'p [Expr]) -> Result<Val, Erreur> {
        let mut valeurs = Vec::with_capacity(args.len());
        for a in args {
            valeurs.push(self.expr(a)?);
        }
        let texte = match valeurs.as_slice() {
            [v] if self.type_de(v.local) == Type::Texte => *v,
            [v] if matches!(self.type_de(v.local), Type::Liste(_)) => {
                let dst = self.f.local(Type::Entier);
                self.emettre(Instr::LongueurListe { dst, liste: v.local });
                return Ok(self.libre(dst, nom));
            }
            [v] if matches!(self.type_de(v.local), Type::Dict(_)) => return Ok(self.longueur_dict(*v, nom)),
            [v] => {
                let t = self.type_de(v.local);
                self.refuser(format!(
                    "« {nom} » d'un « {} » (seuls les textes, les listes et les dictionnaires en ont une) : {SANS_RUNTIME}.", nom_type(t)));
                return Ok(self.valeur_morte(Type::Entier));
            }
            _ => {
                let n = valeurs.len();
                let s = if n > 1 { "s" } else { "" };
                self.refuser(format!("« {nom} » avec {n} argument{s} : sans runtime, il en faut un seul."));
                return Ok(self.valeur_morte(Type::Entier));
            }
        };
        let dst = self.f.local(Type::Entier);
        self.emettre(Instr::LongueurTexte { dst, texte: texte.local });
        Ok(self.libre(dst, nom))
    }

    /// Sans runtime, `texte(x)` d'un entier, d'un réel, d'un booléen ou d'un
    /// texte : la valeur écrite comme `dist` l'écrit.
    fn texte_autonome(&mut self, nom: &str, args: &'p [Expr]) -> Result<Val, Erreur> {
        let mut valeurs = Vec::with_capacity(args.len());
        for a in args {
            valeurs.push(self.expr(a)?);
        }
        match valeurs.as_slice() {
            [v] if self.type_de(v.local) != Type::Dyn => Ok(self.vers_texte(*v)),
            [_] => {
                self.refuser(format!("« {nom} » d'une valeur sans type : {SANS_RUNTIME}."));
                Ok(self.valeur_morte(Type::Texte))
            }
            _ => {
                let n = valeurs.len();
                let s = if n > 1 { "s" } else { "" };
                self.refuser(format!("« {nom} » avec {n} argument{s} : sans runtime, il en faut un seul."));
                Ok(self.valeur_morte(Type::Texte))
            }
        }
    }

    fn libre(&mut self, l: fir::Local, nom: &str) -> Val {
        self.libres.insert(l, Libre::Resultat(nom.to_string()));
        Val::temp(l)
    }

    /// Entier en attente de sa conversion vers un `entier` typé : un local
    /// jamais écrit, que seule `convertir` sait prendre.
    fn en_attente(&mut self, a: Attente) -> Val {
        let l = self.f.local(Type::Entier);
        self.attentes.insert(l, a);
        Val::temp(l)
    }

    /// Fonction prédéfinie (nom sans variable visible) : ses arguments, dans
    /// l'ordre, puis l'appel à la runtime. Un nom inconnu (ni du programme
    /// ni prédéfini, voir l'analyse) est l'erreur de l'interpréteur, avec la
    /// même suggestion.
    fn predefinie(&mut self, nom: &str, args: &'p [Expr], ligne_appel: usize) -> Result<Val, Erreur> {
        let valeurs = self.arguments(args)?;
        let Some(fonction) = fari_abi::predefinie::numero(nom) else {
            // Liée ailleurs dans le programme : selon l'exécution,
            // l'interpréteur la trouverait ou non (portée dynamique).
            if self.s.analyse.est_liee(nom) {
                return Err(Erreur::nouvelle(self.ligne, format!(
                    "« {nom} » est appelée comme une fonction, mais c'est une variable du programme qui n'est pas définie \
                     à cet endroit.")));
            }
            if super::analyse::predefinie_connue(nom) {
                return Err(non_pris(ligne_appel, &format!("la fonction prédéfinie « {nom} »")));
            }
            let message = self.texte(&format!("Fonction '{nom}' inconnue."));
            let siennes = self.s.analyse.fonctions.iter().map(|f| f.nom);
            let candidats: Vec<&str> = crate::builtins::noms().iter().copied().chain(siennes).collect();
            let suggestion = crate::error::suggest(nom, candidats.iter().copied());
            // Les variables qui contiennent des fonctions sont aussi candidates.
            if self.s.analyse.valeurs_fonctions
                && crate::error::suggest(nom, candidats.iter().copied().chain(self.s.analyse.noms_lies())) != suggestion
            {
                return Err(Erreur::nouvelle(ligne_appel, format!(
                    "« {nom} » n'est ni une fonction du programme ni une prédéfinie : l'interpréteur s'arrêterait sur \
                     « Fonction '{nom}' inconnue. », avec une suggestion qui dépend des variables qui contiennent des \
                     fonctions. Vérifiez ce nom.")));
            }
            let indice = suggestion.map(|s| self.texte(&s));
            let echec = self.echec_a(ligne_appel);
            self.emettre(Instr::Lever { erreur: fir::Erreur::Message { message, indice }, echec });
            self.terminer(Fin::Inaccessible);
            return Ok(self.valeur_morte(Type::Dyn));
        };
        Ok(self.predefinie_numero(fonction as u32, valeurs, ligne_appel))
    }

    fn predefinie_numero(&mut self, fonction: u32, args: Vec<fir::Local>, ligne_appel: usize) -> Val {
        let dst = self.f.local(Type::Dyn);
        let echec = self.echec();
        self.emettre(Instr::Predefinie { dst, fonction, args, ligne: ligne_appel as u32, echec });
        Val::temp(dst)
    }

    /// Appel d'une valeur : une erreur de l'appel lui-même est notée à la
    /// ligne de l'appel ; une erreur sans ligne venue du corps, à celle de
    /// l'instruction (comme `call_user_func`).
    fn appel_valeur(&mut self, fonction: fir::Local, args: Vec<fir::Local>, ligne_appel: usize) -> Val {
        let dst = self.f.local(Type::Dyn);
        let echec = self.echec();
        self.emettre(Instr::AppelValeur { dst, fonction, args, ligne: ligne_appel as u32, echec });
        Val::temp(dst)
    }

    /// Fermeture créée ici (`savir(x): …`, ou `savir nom(…)` dans un bloc) :
    /// ses copies des variables visibles qu'elle emploie, prises maintenant.
    fn creer_fermeture(&mut self, adresse: usize) -> Result<Val, Erreur> {
        let k = self.s.analyse.fermeture(adresse)
            .ok_or_else(|| Erreur::nouvelle(self.ligne, "incohérence interne : fonction non vue par l'analyse"))?;
        let info = &self.s.analyse.fermetures[k];
        let (nom, params, corps) = (info.nom, info.params, info.corps);
        // Abaissée une seule fois (un `finalement` est copié à chaque sortie).
        let deja = self.s.fermetures.get(&k).cloned();
        let copies = match &deja {
            Some((_, copies)) => copies.clone(),
            None => {
                let mut noms = Vec::new();
                noms_employes(params, corps, &mut noms);
                noms.into_iter().filter(|n| self.chercher(n).is_some()).collect()
            }
        };
        let mut valeurs = Vec::with_capacity(copies.len());
        for n in &copies {
            let var = self.chercher(n)
                .ok_or_else(|| Erreur::nouvelle(self.ligne, format!("incohérence interne : « {n} » n'est plus visible")))?;
            valeurs.push(self.en_dyn(Val { local: var.local, temporaire: false, entier: None }).local);
        }
        let porte = match deja {
            Some((porte, _)) => porte,
            None => {
                let porte = abaisser_fermeture(&mut *self.s, k, copies.clone())?;
                self.s.fermetures.insert(k, (porte, copies));
                porte
            }
        };
        let nom = self.texte(nom);
        let listes = self.texte_listes(params);
        let dst = self.f.local(Type::Dyn);
        self.emettre(Instr::Fermeture { dst, porte, nom, nb_params: params.len() as u32, captures: valeurs, listes });
        Ok(Val::temp(dst))
    }

    /// `dist(a, b…)` (et ses synonymes) : les textes des valeurs séparés par
    /// une espace, puis un saut de ligne ; rend nul.
    fn affichage(&mut self, args: &'p [Expr], utilise: bool) -> Result<Val, Erreur> {
        if self.s.autonome {
            self.ecrire(args)?;
            if utilise {
                self.refuser(format!("la valeur de « dist » (nul) : {SANS_RUNTIME}."));
            }
            return Ok(self.valeur_morte(Type::Bool));
        }
        let valeurs = self.arguments(args)?;
        Ok(self.affichage_de(valeurs))
    }

    /// Sans runtime : `dist` de valeurs typées et de textes écrits, séparés
    /// par une espace (les valeurs calculées d'abord, dans l'ordre).
    fn ecrire(&mut self, args: &'p [Expr]) -> Result<(), Erreur> {
        let mut morceaux = Vec::new();
        let mut texte = String::new();
        for (k, a) in args.iter().enumerate() {
            if k > 0 {
                texte.push(' ');
            }
            if let Expr::Str(s) = a {
                texte.push_str(s);
                continue;
            }
            let v = self.expr(a)?;
            if self.type_de(v.local) == Type::Dyn {
                self.refuser(format!("afficher une valeur sans type : {SANS_RUNTIME}."));
            }
            if !texte.is_empty() {
                morceaux.push(fir::Morceau::Texte(self.texte(&std::mem::take(&mut texte))));
            }
            morceaux.push(fir::Morceau::Valeur(v.local));
        }
        if !texte.is_empty() {
            morceaux.push(fir::Morceau::Texte(self.texte(&texte)));
        }
        // Une liste ou un dictionnaire est écrit tel qu'il est après
        // l'évaluation de toutes les valeurs (`dist(l, l.pop())`), comme
        // l'interpréteur.
        for m in &mut morceaux {
            if let fir::Morceau::Valeur(l) = *m {
                if let Type::Liste(_) | Type::Dict(_) = self.type_de(l) {
                    *m = fir::Morceau::Valeur(self.vers_texte(Val::temp(l)).local);
                }
            }
        }
        let echec = self.echec();
        self.emettre(Instr::Ecrire { morceaux, echec });
        Ok(())
    }

    fn affichage_de(&mut self, valeurs: Vec<fir::Local>) -> Val {
        let valeurs: Vec<Val> = valeurs.into_iter().map(|local| Val { local, temporaire: false, entier: None }).collect();
        let ligne = match valeurs.len() {
            0 => {
                let t = self.texte("");
                self.constante(Constante::Texte(t), Type::Dyn)
            }
            1 => valeurs[0],
            _ => {
                let espace = self.texte(" ");
                let espace = self.constante(Constante::Texte(espace), Type::Dyn);
                let mut texte: Option<Val> = None;
                for v in valeurs {
                    let t = self.f.local(Type::Dyn);
                    self.emettre(Instr::EnTexte { dst: t, src: v.local });
                    texte = Some(match texte {
                        None => Val::temp(t),
                        Some(avant) => {
                            let echec = self.echec();
                            let avec = self.f.local(Type::Dyn);
                            self.emettre(Instr::OpDyn { dst: avec, op: fir::OpDyn::Ajouter, a: avant.local, b: espace.local, echec });
                            let suite = self.f.local(Type::Dyn);
                            self.emettre(Instr::OpDyn { dst: suite, op: fir::OpDyn::Ajouter, a: avec, b: t, echec });
                            Val::temp(suite)
                        }
                    });
                }
                texte.expect("au moins deux valeurs")
            }
        };
        let echec = self.echec();
        self.emettre(Instr::Afficher { src: ligne.local, echec });
        self.constante(Constante::Nul, Type::Dyn)
    }

    /// `nom(args…)` où `nom` est une variable visible et une prédéfinie :
    /// la valeur de la variable si c'est une fonction, sinon la prédéfinie.
    fn appel_variable_ou_predefinie(&mut self, nom: &str, fonction: fir::Local, valeurs: Vec<fir::Local>, ligne_appel: usize) -> Val {
        let est_savir = fari_abi::predefinie::numero("est_savir").expect("« est_savir » est prédéfinie") as u32;
        let t = self.predefinie_numero(est_savir, vec![fonction], ligne_appel);
        let oui = self.verite(t);
        let dst = self.f.local(Type::Dyn);
        let (appeler, sinon, fin) = (self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Si { cond: oui.local, alors: appeler, sinon });
        self.aller(appeler);
        let r = self.appel_valeur(fonction, valeurs.clone(), ligne_appel);
        self.emettre(Instr::Copier { dst, src: r.local });
        self.terminer(Fin::Saut(fin));
        self.aller(sinon);
        if super::analyse::est_affichage(nom) {
            let r = self.affichage_de(valeurs);
            self.emettre(Instr::Copier { dst, src: r.local });
        } else if let Some(n) = fari_abi::predefinie::numero(nom) {
            let r = self.predefinie_numero(n as u32, valeurs, ligne_appel);
            self.emettre(Instr::Copier { dst, src: r.local });
        } else {
            let echec = self.echec_a(ligne_appel);
            self.lever_message(&format!(
                "la fonction prédéfinie « {nom} » : pas encore prise en charge par les programmes compilés (l'interpréteur \
                 l'exécute : « fari programme.fari »)."), echec);
        }
        self.terminer(Fin::Saut(fin));
        self.aller(fin);
        Val::temp(dst)
    }

    /// `nom(args…)`, comme `call_function` dans l'interpréteur : une
    /// fonction du programme ; une variable dont la valeur est une fonction ;
    /// sinon, une prédéfinie.
    fn appel(&mut self, nom: &str, args: &'p [Expr], ligne_appel: usize, utilise: bool) -> Result<Val, Erreur> {
        let Some(&f) = self.s.analyse.index.get(nom) else {
            let affichage = super::analyse::est_affichage(nom);
            let numero = fari_abi::predefinie::numero(nom);
            if let Some(var) = self.chercher(nom) {
                // Pour les listes typées, la fonction est lue avant les
                // arguments ; l'appel la relit après, comme l'interpréteur.
                let typer = match self.listes_a_typer(args) {
                    true => {
                        let d = self.f.local(Type::Dyn);
                        let v = self.en_dyn(Val { local: var.local, temporaire: false, entier: None });
                        self.emettre(Instr::Copier { dst: d, src: v.local });
                        Some(d)
                    }
                    false => None,
                };
                let valeurs = self.arguments_de(args, typer)?;
                let fonction = self.en_dyn(Val { local: var.local, temporaire: false, entier: None }).local;
                if !affichage && numero.is_none() && !super::analyse::predefinie_connue(nom) {
                    return Ok(self.appel_valeur(fonction, valeurs, ligne_appel));
                }
                return Ok(self.appel_variable_ou_predefinie(nom, fonction, valeurs, ligne_appel));
            }
            // Dans une fonction, l'interpréteur prendrait la variable de ce
            // nom d'une fonction appelante, qui peut contenir une fonction.
            if self.ou != Ou::Principal && self.s.analyse.valeurs_fonctions && self.s.analyse.est_liee(nom) {
                if let Some(e) = self.elle_meme(nom) {
                    return Err(e);
                }
                let fonction = self.s.analyse.nom_de(self.ou);
                return Err(Erreur::nouvelle(ligne_appel, format!(
                    "« {fonction} » appelle « {nom} », qui est aussi une variable du programme, invisible ici : dans \
                     l'interpréteur, si une fonction appelante en a une qui contient une fonction, c'est elle qui serait \
                     appelée (portée dynamique). Renommez la variable.")));
            }
            if affichage {
                return self.affichage(args, utilise);
            }
            if self.s.autonome {
                if let Some(v) = self.predefinie_autonome(nom, args, ligne_appel, false)? {
                    return Ok(v);
                }
                let n = super::modules::sans_marques(nom);
                self.refuser(format!("la fonction prédéfinie « {n} » : {SANS_RUNTIME}."));
            }
            return self.predefinie(nom, args, ligne_appel);
        };
        let entiers: Vec<bool> = self.s.analyse.fonctions[f]
            .params
            .iter()
            .map(|p| matches!(cible_de(p.type_ann.as_deref()), Cible::Statique(Statique::Entier)))
            .collect();
        let conteneurs: Vec<Option<(TypeConteneur, &'p str)>> = self.s.analyse.fonctions[f]
            .params
            .iter()
            .map(|p| conteneur_de(p.type_ann.as_deref()).map(|t| (t, p.name.as_str())))
            .collect();
        let mut valeurs = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            valeurs.push(match (entiers.get(i), conteneurs.get(i).copied().flatten()) {
                (Some(true), _) => self.expr_vers_entier(a)?,
                (_, Some((t, parametre))) => {
                    let lieu = Lieu::Parametre { fonction: self.texte(nom), parametre: self.texte(parametre) };
                    self.expr_place(a, a_l_endroit(t, lieu))?
                }
                _ => self.expr(a)?,
            });
        }
        let info = &self.s.analyse.fonctions[f];
        let params: Vec<(String, Option<String>)> = info.params.iter().map(|p| (p.name.clone(), p.type_ann.clone())).collect();
        let procedure = self.s.procedures[f];
        // Valeur sans emploi d'une procédure (sans runtime) : un booléen mort.
        let retour = if procedure { Type::Bool } else { type_de_cible(cible_de(info.ret_type), self.s.autonome) };
        if procedure && utilise {
            let n = super::modules::sans_marques(nom);
            self.refuser(format!("la valeur de « {n} », qui ne rend rien (nul) : {SANS_RUNTIME}."));
        }
        let (n, m) = (params.len(), valeurs.len());
        let echec_appel = self.echec_a(ligne_appel);
        if m > n {
            for v in &valeurs {
                self.attentes.remove(&v.local);
            }
            self.lever_message(&format!("'{nom}' : trop d'arguments (attendu {n}, reçu {m})."), echec_appel);
            return Ok(self.valeur_morte(retour));
        }
        let defauts: Vec<bool> = info.params.iter().map(|p| p.default.is_some()).collect();
        let mut arguments = Vec::with_capacity(n + 1);
        let fonction = self.texte(nom);
        for (i, (p, annotation)) in params.iter().enumerate() {
            if i >= m {
                // Valeur par défaut : calculée par la fonction appelée.
                if defauts[i] {
                    let t = type_de_cible(cible_de(annotation.as_deref()), self.s.autonome);
                    arguments.push(self.valeur_morte(t).local);
                    continue;
                }
                self.lever_message(&format!("'{nom}' : paramètre '{p}' manquant (attendu {n}, reçu {m})."), echec_appel);
                return Ok(self.valeur_morte(retour));
            }
            let lieu = Lieu::Parametre { fonction, parametre: self.texte(p) };
            let v = self.convertir(valeurs[i], cible_de(annotation.as_deref()), lieu, echec_appel);
            arguments.push(v.local);
        }
        if defauts.contains(&true) {
            arguments.push(self.constante(Constante::Entier(m as i64), Type::Entier).local);
        }
        let echec = self.echec();
        if procedure {
            self.emettre(Instr::Appel { dst: None, fonction: self.s.ids[f], args: arguments, echec });
            return Ok(self.valeur_morte(retour));
        }
        let dst = self.f.local(retour);
        self.emettre(Instr::Appel { dst: Some(dst), fonction: self.s.ids[f], args: arguments, echec });
        Ok(Val::temp(dst))
    }
}

/// Abaisse la fermeture `k` (qui copie les variables `copies`) ; rend sa
/// porte d'entrée.
fn abaisser_fermeture(s: &mut Partage<'_, '_>, k: usize, copies: Vec<String>) -> Result<fir::FonctionId, Erreur> {
    let info = &s.analyse.fermetures[k];
    let (nom, params) = (info.nom, info.params);
    let mut types = vec![Type::Dyn];
    types.extend(params.iter().map(|p| type_de_cible(cible_de(p.type_ann.as_deref()), s.autonome)));
    if params.iter().any(|p| p.default.is_some()) {
        types.push(Type::Entier);
    }
    let retour = type_de_cible(cible_de(info.ret_type), s.autonome);
    let id = s.m.ajouter(fir::Fonction::nouvelle(nom, &types, Some(retour)));
    let corps = Corps::fermeture(s, k, id, copies)?;
    s.m.fonctions[id.0 as usize] = corps;
    porte(s, nom, params, id, true)
}

/// Porte d'entrée d'une fonction employée comme valeur (`fari_abi::Porte`) :
/// elle lit les arguments reçus et les vérifie comme `call_user_func`
/// (paramètre manquant, de mauvais type : erreur à la ligne de l'appel),
/// appelle la fonction `cible` (avec, pour une fermeture, la fonction
/// elle-même), et écrit son résultat. « Trop d'arguments » est vérifié par
/// la runtime avant.
fn porte<'p>(s: &mut Partage<'_, 'p>, nom: &str, params: &'p [Param], cible: fir::FonctionId, fermeture: bool) -> Result<fir::FonctionId, Erreur> {
    let types = [Type::Dyn, Type::Entier, Type::Entier, Type::Entier, Type::Entier];
    let (fonction, args, recus, ligne, sortie) = (fir::Local(0), fir::Local(1), fir::Local(2), fir::Local(3), fir::Local(4));
    let retour = s.m.fonctions[cible.0 as usize].retour.unwrap_or(Type::Dyn);
    let mut c = Corps {
        s,
        f: fir::Fonction::nouvelle(format!("porte {nom}"), &types, None),
        bloc: fir::Bloc(0),
        portees: vec![HashMap::new()],
        boucles: Vec::new(),
        ou: Ou::Principal,
        copies: Vec::new(),
        fin_implicite: None,
        prologue: Vec::new(),
        ligne: 0,
        cible_erreur: None,
        finaux: Vec::new(),
        position: 0,
        libres: HashMap::new(),
        attentes: HashMap::new(),
        sans_type: HashMap::new(),
        ecriture: None,
    };
    // Les erreurs de la porte prennent la ligne de l'appel.
    let erreur = c.f.bloc();
    let echec = SiEchec { ligne: 0, vers: Some(erreur) };
    let nom_texte = c.texte(nom);
    let mut arguments = Vec::with_capacity(params.len() + 2);
    if fermeture {
        arguments.push(fonction);
    }
    for (i, p) in params.iter().enumerate() {
        let cible_p = cible_de(p.type_ann.as_deref());
        let local = c.f.local(type_de_cible(cible_p, c.s.autonome));
        let rang = c.constante(Constante::Entier(i as i64), Type::Entier);
        let donne = c.f.local(Type::Bool);
        c.emettre(Instr::Comparer { dst: donne, op: fir::Cmp::Inferieur, a: rang.local, b: recus });
        let (lire, absent, suite) = (c.f.bloc(), c.f.bloc(), c.f.bloc());
        c.terminer(Fin::Si { cond: donne, alors: lire, sinon: absent });
        c.aller(lire);
        let v = c.f.local(Type::Dyn);
        c.emettre(Instr::LireArgument { dst: v, adresse: args, indice: i as u32 });
        let lieu = Lieu::Parametre { fonction: nom_texte, parametre: c.texte(&p.name) };
        let v = c.convertir(Val::temp(v), cible_p, lieu, echec);
        c.emettre(Instr::Copier { dst: local, src: v.local });
        c.terminer(Fin::Saut(suite));
        c.aller(absent);
        if p.default.is_some() {
            // Calculée par la fonction (les suivantes en ont aussi une).
            let morte = c.valeur_morte(type_de_cible(cible_p, c.s.autonome));
            c.emettre(Instr::Copier { dst: local, src: morte.local });
            c.terminer(Fin::Saut(suite));
        } else {
            // Les paramètres d'avant ont un argument : `i` en ont reçu un.
            c.lever_message(&format!("'{nom}' : paramètre '{}' manquant (attendu {}, reçu {i}).", p.name, params.len()), echec);
        }
        c.aller(suite);
        arguments.push(local);
    }
    if params.iter().any(|p| p.default.is_some()) {
        arguments.push(recus);
    }
    let r = c.f.local(retour);
    c.emettre(Instr::Appel { dst: Some(r), fonction: cible, args: arguments, echec: SiEchec::remonter(0) });
    let d = c.en_dyn(Val::temp(r));
    c.emettre(Instr::EcrireResultat { adresse: sortie, src: d.local });
    c.terminer(Fin::Rendre(None));
    c.aller(erreur);
    c.emettre(Instr::NoterLigne { ligne });
    c.emettre(Instr::Echouer { echec: SiEchec::remonter(0) });
    c.terminer(Fin::Inaccessible);
    let f = c.f;
    Ok(s.m.ajouter(f))
}

/// Noms qu'une fonction emploie (lus, affectés, appelés), dans ses valeurs
/// par défaut, son corps et les fonctions qu'elle crée : ceux qui sont
/// visibles à sa création sont copiés.
fn noms_employes(params: &[Param], corps: &[Stmt], sortie: &mut Vec<String>) {
    for p in params {
        if let Some(d) = &p.default {
            noms_employes_expr(d, sortie);
        }
    }
    for s in corps {
        noms_employes_stmt(s, sortie);
    }
}

fn ajouter_nom(nom: &str, sortie: &mut Vec<String>) {
    if !sortie.iter().any(|n| n == nom) {
        sortie.push(nom.to_string());
    }
}

fn noms_employes_stmt(s: &Stmt, sortie: &mut Vec<String>) {
    let bloc = |b: &[Stmt], sortie: &mut Vec<String>| b.iter().for_each(|s| noms_employes_stmt(s, sortie));
    match s {
        Stmt::Print { expr, .. } | Stmt::Raise { expr, .. } | Stmt::Expr { expr, .. } => noms_employes_expr(expr, sortie),
        Stmt::VarDecl { value: Some(v), .. } => noms_employes_expr(v, sortie),
        Stmt::Assign { target, value, .. } => {
            noms_employes_expr(value, sortie);
            match target {
                AssignTarget::Variable(n) => ajouter_nom(n, sortie),
                AssignTarget::Index { obj, index } => {
                    noms_employes_expr(obj, sortie);
                    noms_employes_expr(index, sortie);
                }
                AssignTarget::Slice { obj, start, end, step } => {
                    noms_employes_expr(obj, sortie);
                    for e in [start, end, step].into_iter().flatten() {
                        noms_employes_expr(e, sortie);
                    }
                }
                AssignTarget::Attribute { obj, .. } => noms_employes_expr(obj, sortie),
            }
        }
        Stmt::If { branches, else_body, .. } => {
            for (c, b) in branches {
                noms_employes_expr(c, sortie);
                bloc(b, sortie);
            }
            if let Some(b) = else_body {
                bloc(b, sortie);
            }
        }
        Stmt::While { cond, body, .. } => {
            noms_employes_expr(cond, sortie);
            bloc(body, sortie);
        }
        Stmt::ForRange { start, end, step, body, .. } => {
            noms_employes_expr(start, sortie);
            noms_employes_expr(end, sortie);
            if let Some(p) = step {
                noms_employes_expr(p, sortie);
            }
            bloc(body, sortie);
        }
        Stmt::ForEach { iter_expr, body, .. } => {
            noms_employes_expr(iter_expr, sortie);
            bloc(body, sortie);
        }
        Stmt::FuncDef { params, body, .. } => noms_employes(params, body, sortie),
        Stmt::Return { value: Some(v), .. } => noms_employes_expr(v, sortie),
        Stmt::Try { body, handlers, finally_body, .. } => {
            bloc(body, sortie);
            for h in handlers {
                bloc(&h.body, sortie);
            }
            if let Some(b) = finally_body {
                bloc(b, sortie);
            }
        }
        _ => {}
    }
}

fn noms_employes_expr(e: &Expr, sortie: &mut Vec<String>) {
    let tous = |v: &[Expr], sortie: &mut Vec<String>| v.iter().for_each(|e| noms_employes_expr(e, sortie));
    match e {
        Expr::Ident(n) => ajouter_nom(n, sortie),
        Expr::Call { name, args, .. } => {
            ajouter_nom(name, sortie);
            tous(args, sortie);
        }
        Expr::CallExpr { callee, args, .. } => {
            noms_employes_expr(callee, sortie);
            tous(args, sortie);
        }
        Expr::Lambda { params, body, .. } => noms_employes(params, body, sortie),
        Expr::BinOp { left, right, .. } | Expr::EntierBin { left, right, .. } => {
            noms_employes_expr(left, sortie);
            noms_employes_expr(right, sortie);
        }
        Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) => noms_employes_expr(expr, sortie),
        Expr::Ternary { cond, then_val, else_val } => {
            noms_employes_expr(cond, sortie);
            noms_employes_expr(then_val, sortie);
            noms_employes_expr(else_val, sortie);
        }
        Expr::List(v) => tous(v, sortie),
        Expr::Index { obj, index } => {
            noms_employes_expr(obj, sortie);
            noms_employes_expr(index, sortie);
        }
        Expr::Slice { obj, start, end, step } => {
            noms_employes_expr(obj, sortie);
            for e in [start, end, step].into_iter().flatten() {
                noms_employes_expr(e, sortie);
            }
        }
        Expr::MethodCall { obj, args, .. } => {
            noms_employes_expr(obj, sortie);
            tous(args, sortie);
        }
        Expr::Dict(paires) => {
            for (k, v) in paires {
                noms_employes_expr(k, sortie);
                noms_employes_expr(v, sortie);
            }
        }
        Expr::ListComp { expr, iter, cond, .. } => {
            noms_employes_expr(iter, sortie);
            noms_employes_expr(expr, sortie);
            if let Some(c) = cond {
                noms_employes_expr(c, sortie);
            }
        }
        Expr::DictComp { key, val, iter, cond, .. } => {
            noms_employes_expr(iter, sortie);
            noms_employes_expr(key, sortie);
            noms_employes_expr(val, sortie);
            if let Some(c) = cond {
                noms_employes_expr(c, sortie);
            }
        }
        _ => {}
    }
}

/// Noms lus par une expression.
fn noms_lus<'e>(e: &'e Expr, sortie: &mut Vec<&'e str>) {
    match e {
        Expr::Ident(n) => sortie.push(n),
        Expr::BinOp { left, right, .. } | Expr::EntierBin { left, right, .. } => {
            noms_lus(left, sortie);
            noms_lus(right, sortie);
        }
        Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) => noms_lus(expr, sortie),
        Expr::Ternary { cond, then_val, else_val } => {
            noms_lus(cond, sortie);
            noms_lus(then_val, sortie);
            noms_lus(else_val, sortie);
        }
        Expr::Call { args, .. } | Expr::List(args) => args.iter().for_each(|a| noms_lus(a, sortie)),
        Expr::Index { obj, index } => {
            noms_lus(obj, sortie);
            noms_lus(index, sortie);
        }
        Expr::Slice { obj, start, end, step } => {
            noms_lus(obj, sortie);
            for e in [start, end, step].into_iter().flatten() {
                noms_lus(e, sortie);
            }
        }
        Expr::MethodCall { obj, args, .. } => {
            noms_lus(obj, sortie);
            args.iter().for_each(|a| noms_lus(a, sortie));
        }
        Expr::ListComp { expr, var, iter, cond } => {
            noms_lus(iter, sortie);
            // La variable de la compréhension n'est pas celle de dehors.
            let mut dedans = Vec::new();
            noms_lus(expr, &mut dedans);
            if let Some(c) = cond {
                noms_lus(c, &mut dedans);
            }
            sortie.extend(dedans.into_iter().filter(|n| n != var));
        }
        Expr::DictComp { key, val, var, iter, cond } => {
            noms_lus(iter, sortie);
            let mut dedans = Vec::new();
            noms_lus(key, &mut dedans);
            noms_lus(val, &mut dedans);
            if let Some(c) = cond {
                noms_lus(c, &mut dedans);
            }
            sortie.extend(dedans.into_iter().filter(|n| n != var));
        }
        Expr::Dict(paires) => {
            for (k, v) in paires {
                noms_lus(k, sortie);
                noms_lus(v, sortie);
            }
        }
        _ => {}
    }
}

/// La fonction a-t-elle des paramètres à valeur par défaut ?
fn a_des_defauts(f: &super::analyse::Fonction) -> bool {
    f.params.iter().any(|p| p.default.is_some())
}
