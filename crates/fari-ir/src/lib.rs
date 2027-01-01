//! FIR : représentation intermédiaire de `fari compiler`.
//!
//! Elle se situe entre l'arbre du programme (front-end : analyse, types) et
//! un générateur de code (Cranelift aujourd'hui) : elle ne dépend d'aucun des
//! deux, si bien qu'on peut remplacer le générateur sans toucher ni à elle ni
//! au front-end.
//!
//! # Modèle
//!
//! - Un [`Module`] contient des fonctions, des textes constants et un nombre de
//!   variables globales.
//! - Une [`Fonction`] a des variables locales typées ([`Type`]) : ses
//!   paramètres sont les premières. Son corps est une suite de blocs ; chaque
//!   bloc est une suite d'instructions suivie d'une [`Fin`].
//! - Les valeurs typées (`Entier` 64 bits, `Reel`, `Bool`) se calculent sans
//!   runtime. Les valeurs `Dyn` (texte, entier sans limite, valeur de type
//!   inconnu…) passent par les services de la runtime.
//! - Sans runtime (niveau 4), un texte est de type `Texte` : l'adresse d'un
//!   bloc (compte de références, longueur, octets UTF-8), alloué par le code
//!   produit lui-même.
//! - Sans runtime, une liste `liste[T]` est de type `Liste` : l'adresse
//!   d'un bloc compté, dont les éléments sont dans un bloc à part. De même
//!   un dictionnaire `dict[texte, V]`, de type `Dict`, et ses entrées.
//! - Une variable `Dyn`, `Texte`, `Liste` ou `Dict` possède sa valeur : y écrire libère
//!   l'ancienne, et toutes sont libérées à la sortie de la fonction. Le
//!   générateur s'en charge ; l'IR n'a pas d'instruction de libération.
//! - Une instruction qui peut échouer porte un [`SiEchec`] : la ligne du
//!   programme à laquelle rattacher l'erreur et, éventuellement, le bloc où
//!   continuer. Sans bloc, la fonction s'arrête et l'erreur remonte à
//!   l'appelante : un appel peut donc échouer lui aussi.

use std::fmt;

/// Type d'une variable locale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// Entier de 64 bits signé.
    Entier,
    /// Réel IEEE 754 de 64 bits.
    Reel,
    Bool,
    /// Valeur dynamique (voir `fari-abi`).
    Dyn,
    /// Texte sans runtime (niveau 4 seulement) : l'adresse d'un bloc
    /// `{compte, longueur}` suivi des octets UTF-8 (l'en-tête des textes de
    /// la runtime). Un texte écrit dans le programme est une constante
    /// immortelle ; les autres sont alloués par le code produit et libérés
    /// quand leur compte tombe à zéro.
    Texte,
    /// Liste sans runtime (niveau 4 seulement) : l'adresse d'un bloc
    /// `{compte, 16, longueur, éléments}`, alloué comme un texte ; les
    /// éléments (8 octets chacun, du type donné, sans étiquette) sont dans
    /// un bloc à part, qui grandit. Une liste neuve a un compte de 1 ; elle
    /// est libérée (et ses textes relâchés) quand son compte tombe à zéro.
    Liste(Element),
    /// Dictionnaire sans runtime (niveau 4 seulement), aux clés textes et
    /// aux valeurs du type donné : l'adresse d'un bloc compté, dont les
    /// entrées (dans l'ordre où elles sont ajoutées) et leur table de
    /// hachage sont dans un bloc à part. Partagé comme une liste : ses
    /// copies voient ses changements. Aucun autre conteneur n'en contient.
    Dict(Element),
}

/// Type des éléments d'une liste (`liste[T]`), ou des valeurs d'un
/// dictionnaire (`dict[texte, V]`), sans runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Entier,
    Reel,
    /// 0 ou 1, sur 8 octets.
    Bool,
    /// Une référence comptée.
    Texte,
    /// Une liste (une référence comptée, partagée : ses copies voient ses
    /// changements), de type [`Ligne`] : une liste imbriquée.
    Liste(Ligne),
}

/// Type d'une liste élément d'une liste (une ligne d'une matrice) : le
/// code de son type (`TypeListe::code` de l'interpréteur, 1 à 252 :
/// `rang du type du bas + 1 + 4 × (profondeur − 1)`, les types du bas dans
/// l'ordre entier, réel, booléen, texte).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ligne(u8);

/// Code le plus grand d'un type de liste (profondeur 63).
const CODE_MAX: u8 = 252;

impl Ligne {
    /// Le code de son type (1 à 252).
    pub fn code(self) -> u8 {
        self.0
    }

    /// Type de ses éléments.
    pub fn element(self) -> Element {
        match self.0 {
            1 => Element::Entier,
            2 => Element::Reel,
            3 => Element::Bool,
            4 => Element::Texte,
            c => Element::Liste(Ligne(c - 4)),
        }
    }

    /// Type d'une liste de code `code` (1 à 252).
    pub fn de_code(code: u8) -> Option<Ligne> {
        (1..=CODE_MAX).contains(&code).then_some(Ligne(code))
    }
}

impl Element {
    /// Type d'un élément lu.
    pub fn type_(self) -> Type {
        match self {
            Element::Entier => Type::Entier,
            Element::Reel => Type::Reel,
            Element::Bool => Type::Bool,
            Element::Texte => Type::Texte,
            Element::Liste(l) => Type::Liste(l.element()),
        }
    }

    /// Type des éléments d'une liste dont les éléments sont de type `t`
    /// (`None` : sans runtime, une liste n'en contient pas, comme un
    /// dictionnaire ; ou une liste trop profonde).
    pub fn de(t: Type) -> Option<Element> {
        match t {
            Type::Entier => Some(Element::Entier),
            Type::Reel => Some(Element::Reel),
            Type::Bool => Some(Element::Bool),
            Type::Texte => Some(Element::Texte),
            Type::Liste(e) => e.code_liste().map(|c| Element::Liste(Ligne(c))),
            Type::Dyn | Type::Dict(_) => None,
        }
    }

    /// Code du type d'une liste d'éléments de ce type (`None` au-delà de la
    /// profondeur 63).
    pub fn code_liste(self) -> Option<u8> {
        match self {
            Element::Entier => Some(1),
            Element::Reel => Some(2),
            Element::Bool => Some(3),
            Element::Texte => Some(4),
            Element::Liste(l) => l.0.checked_add(4).filter(|c| *c <= CODE_MAX),
        }
    }

    /// Nombre de listes autour du type du bas : 0 pour un entier, un réel,
    /// un booléen ou un texte, 1 pour une `liste[T]`…
    pub fn profondeur(self) -> u8 {
        match self {
            Element::Liste(l) => (l.0 - 1) / 4 + 1,
            _ => 0,
        }
    }

    /// Type du bas (entier, réel, booléen ou texte).
    pub fn base(self) -> Element {
        match self {
            Element::Liste(l) => l.element().base(),
            e => e,
        }
    }

    /// Une référence comptée (texte, liste).
    pub fn compte(self) -> bool {
        matches!(self, Element::Texte | Element::Liste(_))
    }
}

impl Type {
    /// Une référence comptée sans runtime (texte, liste, dictionnaire) : un
    /// local de ce type possède sa valeur.
    pub fn compte(self) -> bool {
        matches!(self, Type::Texte | Type::Liste(_) | Type::Dict(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Local(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bloc(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FonctionId(pub u32);

/// Texte constant du module.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Texte(pub u32);

#[derive(Clone, Debug, Default)]
pub struct Module {
    pub fonctions: Vec<Fonction>,
    pub textes: Vec<String>,
    /// Types des variables globales : `Dyn` (nul au départ) avec la
    /// runtime ; `Entier`, `Reel` ou `Bool` sans runtime (niveau 4), où
    /// elles gardent la copie qu'une fonction fait d'une variable du niveau
    /// principal.
    pub globales: Vec<Type>,
    /// Nom du fichier source, pour les messages d'erreur.
    pub fichier: Texte,
    /// Point d'entrée : sans paramètre ni résultat.
    pub principale: FonctionId,
}

impl Module {
    /// Ajoute un texte constant (ou retrouve le même).
    pub fn texte(&mut self, s: &str) -> Texte {
        if let Some(i) = self.textes.iter().position(|t| t == s) {
            return Texte(i as u32);
        }
        self.textes.push(s.to_string());
        Texte(self.textes.len() as u32 - 1)
    }

    pub fn fonction(&self, f: FonctionId) -> &Fonction {
        &self.fonctions[f.0 as usize]
    }

    pub fn ajouter(&mut self, f: Fonction) -> FonctionId {
        self.fonctions.push(f);
        FonctionId(self.fonctions.len() as u32 - 1)
    }
}

#[derive(Clone, Debug)]
pub struct Fonction {
    /// Nom donné au symbole (unique dans le module).
    pub nom: String,
    /// Nombre de paramètres : ce sont les premiers locaux.
    pub nb_params: u32,
    /// Type du résultat ; `None` : la fonction ne rend rien.
    pub retour: Option<Type>,
    pub locaux: Vec<Type>,
    /// Le premier bloc est l'entrée.
    pub blocs: Vec<CorpsBloc>,
}

impl Fonction {
    pub fn nouvelle(nom: impl Into<String>, params: &[Type], retour: Option<Type>) -> Fonction {
        Fonction {
            nom: nom.into(),
            nb_params: params.len() as u32,
            retour,
            locaux: params.to_vec(),
            blocs: vec![CorpsBloc::default()],
        }
    }

    pub fn local(&mut self, t: Type) -> Local {
        self.locaux.push(t);
        Local(self.locaux.len() as u32 - 1)
    }

    pub fn bloc(&mut self) -> Bloc {
        self.blocs.push(CorpsBloc::default());
        Bloc(self.blocs.len() as u32 - 1)
    }

    pub fn type_de(&self, l: Local) -> Type {
        self.locaux[l.0 as usize]
    }

    pub fn params(&self) -> &[Type] {
        &self.locaux[..self.nb_params as usize]
    }
}

#[derive(Clone, Debug)]
pub struct CorpsBloc {
    pub instrs: Vec<Instr>,
    pub fin: Fin,
}

impl Default for CorpsBloc {
    fn default() -> Self {
        CorpsBloc { instrs: Vec::new(), fin: Fin::Inaccessible }
    }
}

/// Que faire si une instruction échoue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SiEchec {
    /// Ligne du programme, notée sur l'erreur si elle n'en a pas encore.
    pub ligne: u32,
    /// Bloc où continuer (l'erreur reste dans le contexte) ; `None` : la
    /// fonction s'arrête et l'erreur remonte.
    pub vers: Option<Bloc>,
}

impl SiEchec {
    pub fn remonter(ligne: u32) -> SiEchec {
        SiEchec { ligne, vers: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constante {
    Entier(i64),
    Reel(f64),
    Bool(bool),
    /// `nul` (local `Dyn`).
    Nul,
    /// Texte constant (local `Dyn`).
    Texte(Texte),
}

/// Opérations sur des entiers 64 bits : un dépassement est une erreur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpEntier {
    Ajouter,
    Soustraire,
    Multiplier,
    /// Division plancher (`//`) ; par zéro : erreur.
    DiviserPlancher,
    /// Reste plancher (`%`, du signe du diviseur) ; par zéro : erreur.
    Modulo,
    /// `a ** b` ; `b < 0` : erreur.
    Puissance,
}

/// Opérations sur des réels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpReel {
    Ajouter,
    Soustraire,
    Multiplier,
    /// Par zéro : erreur (pas d'infini).
    Diviser,
    /// Reste du signe du diviseur ; par zéro : erreur. Seulement sans
    /// runtime (avec la runtime, `%` entre réels est une opération
    /// dynamique).
    Modulo,
}

/// Fonctions d'un réel, sans bibliothèque ni runtime (niveau 4) : le
/// résultat est le seul possible (arrondis exacts, racine carrée correctement
/// arrondie), donc le même que dans l'interpréteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FonctionReelle {
    /// Plus grand entier inférieur ou égal (`floor`).
    Plancher,
    /// Plus petit entier supérieur ou égal (`ceil`).
    Plafond,
    /// Entier le plus proche, à mi-chemin loin de zéro (`round`).
    Proche,
    /// Partie entière, vers zéro (`trunc`).
    Tronque,
    /// Racine carrée (NaN pour un réel négatif).
    Racine,
    /// Valeur absolue.
    Absolu,
    /// 1.0, -1.0 ou 0.0 (NaN donne 0.0), comme `signe` d'un réel.
    Signe,
}

/// Fonctions d'un entier de 64 bits, sans runtime (niveau 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FonctionEntiere {
    /// Valeur absolue ; -2⁶³ reste -2⁶³ (l'appelant l'a écarté).
    Absolu,
    /// 1, -1 ou 0.
    Signe,
}

/// Opérations dynamiques (les règles complètes de Fari, dans la runtime).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpDyn {
    Ajouter,
    Soustraire,
    Multiplier,
    Diviser,
    DiviserPlancher,
    Modulo,
    Puissance,
}

/// Comparaisons, avec le sens qu'elles ont en Fari : `a > b` est `b < a`,
/// `a <= b` est « non (b < a) », `a >= b` est « non (a < b) » (ce qui
/// compte pour les réels NaN).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Egal,
    Different,
    Inferieur,
    Superieur,
    InferieurEgal,
    SuperieurEgal,
}

/// Type attendu par une vérification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Attendu {
    Entier,
    Reel,
    Bool,
    Texte,
    /// Autre annotation écrite dans le programme (« nombre », « quelconque »,
    /// un nom de type…), vérifiée par la runtime.
    Annotation(Texte),
}

/// Où se fait une vérification de type, pour le message d'erreur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lieu {
    Parametre { fonction: Texte, parametre: Texte },
    Variable { nom: Texte },
    Retour { fonction: Texte },
    /// Valeur par défaut d'un paramètre annoté.
    Defaut { fonction: Texte, parametre: Texte },
}

/// Endroit annoté `liste[T]` ou `dict[texte, V]` où un conteneur marqué
/// naît typé ([`Instr::NaitreListe`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContexteListe {
    /// Type du conteneur (code de `TypeConteneur` : 1 à 252 pour une liste,
    /// 257 à 508 pour un dictionnaire) et endroit connus à la compilation.
    Connu { type_conteneur: u16, lieu: Lieu },
    /// Argument numéro `indice` (à partir de 0) d'une fonction appelée comme
    /// valeur : son paramètre dira, à l'exécution, s'il est typé.
    Argument { fonction: Local, indice: u32 },
}

/// Erreurs levées directement par le programme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Erreur {
    CessarHorsBoucle,
    AvantHorsBoucle,
    /// Message connu à la compilation, avec sa suggestion éventuelle
    /// (« Vouliez-vous dire… ? »), affichée sous le message mais absente de
    /// ce que reçoit `si damno e`.
    Message { message: Texte, indice: Option<Texte> },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Instr {
    Constante { dst: Local, val: Constante },
    /// Entier sans limite écrit en décimal (local `Dyn`).
    GrandLitteral { dst: Local, texte: Texte },
    /// Copie entre deux locaux du même type.
    Copier { dst: Local, src: Local },
    /// Valeur typée → `Dyn`.
    Emballer { dst: Local, src: Local },
    /// `Dyn` → valeur typée (`dst` : `Entier`, `Reel` ou `Bool`), ou
    /// vérification d'un texte (`dst` : `Dyn`, attendu `Texte`). Un entier
    /// trop grand pour 64 bits est une erreur.
    Deballer { dst: Local, src: Local, attendu: Attendu, lieu: Lieu, echec: SiEchec },
    /// Vérifie qu'un `Dyn` correspond à une annotation.
    Verifier { src: Local, attendu: Attendu, lieu: Lieu, echec: SiEchec },
    /// Un conteneur marqué ([`Instr::MarquerListe`]) à un endroit annoté
    /// `liste[T]` ou `dict[texte, V]` y naît typé, ses éléments vérifiés (et
    /// ses listes marquées à chaque niveau) ; toute autre valeur ne change
    /// pas.
    NaitreListe { src: Local, contexte: ContexteListe, echec: SiEchec },
    /// Une liste ou un dictionnaire que l'expression vient de créer, en
    /// route vers une place qui peut être typée, est marqué si rien d'autre
    /// ne le tient : il prendra le type de sa place, ou redeviendra sans
    /// type. `profonde` : `copie_profonde(u)`, toutes les listes sans type
    /// de la copie.
    MarquerListe { src: Local, profonde: bool },
    /// Les listes marquées d'une valeur qui ne va pas à une place typée
    /// redeviennent sans type.
    EffacerMarques { src: Local },
    /// Contrôle des marques (tests seulement) : aucune liste accessible par
    /// ces variables (`Dyn`) ni par les variables globales n'est marquée.
    ControlerMarques { valeurs: Vec<Local>, ligne: u32 },
    /// `Entier` → `Reel`.
    EntierVersReel { dst: Local, src: Local },
    OpEntier { dst: Local, op: OpEntier, a: Local, b: Local, echec: SiEchec },
    /// `-a` ; dépassement (le plus petit entier) : erreur.
    NegEntier { dst: Local, src: Local, echec: SiEchec },
    /// `a / b` entre entiers : un réel ; par zéro : erreur.
    DivEntiers { dst: Local, a: Local, b: Local, echec: SiEchec },
    OpReel { dst: Local, op: OpReel, a: Local, b: Local, echec: SiEchec },
    NegReel { dst: Local, src: Local },
    /// Comparaison de deux locaux du même type typé (`dst` : `Bool`) ; deux
    /// `Texte` se comparent octet par octet (l'ordre des points de code),
    /// comme dans l'interpréteur.
    Comparer { dst: Local, op: Cmp, a: Local, b: Local },
    Non { dst: Local, src: Local },
    /// Valeur de vérité d'un `Dyn`.
    Verite { dst: Local, src: Local },
    OpDyn { dst: Local, op: OpDyn, a: Local, b: Local, echec: SiEchec },
    ComparerDyn { dst: Local, op: Cmp, a: Local, b: Local, echec: SiEchec },
    NegDyn { dst: Local, src: Local, echec: SiEchec },
    /// Texte affiché d'un `Dyn`.
    EnTexte { dst: Local, src: Local },
    /// `dist` d'un `Dyn`.
    Afficher { src: Local, echec: SiEchec },
    /// Appel d'une fonction du module. Les arguments ont les types des
    /// paramètres ; `dst` celui du résultat.
    Appel { dst: Option<Local>, fonction: FonctionId, args: Vec<Local>, echec: SiEchec },
    LireGlobale { dst: Local, globale: u32 },
    EcrireGlobale { globale: u32, src: Local },
    /// Lève une erreur ; le bloc se termine ensuite par [`Fin::Inaccessible`].
    Lever { erreur: Erreur, echec: SiEchec },
    /// `lever v` : erreur dont le message est le texte de la valeur.
    LeverValeur { src: Local, echec: SiEchec },
    /// `si damno e` : l'erreur en cours (atteinte par un [`SiEchec`] vers ce
    /// bloc) devient son message, un texte (`dst` : `Dyn`) ; le contexte n'a
    /// plus d'erreur.
    PrendreErreur { dst: Local },
    /// Retire l'erreur en cours du contexte sans la libérer ; `dst`
    /// (`Entier`) reçoit son adresse (`finalement` après une erreur).
    MettreDeCote { dst: Local },
    /// Remet l'erreur mise de côté dans `src` et échoue : elle suit `echec`.
    Remettre { src: Local, echec: SiEchec },
    /// Libère l'erreur mise de côté dans `src` (une autre erreur, un
    /// `rendre` ou un `cessar` du `finalement` la remplace).
    Oublier { src: Local },
    /// L'erreur déjà dans le contexte suit `echec` ; le bloc se termine
    /// ensuite par [`Fin::Inaccessible`].
    Echouer { echec: SiEchec },
    /// `dst = a + b` sur 64 bits, et `deborde` (Bool) : vrai si la somme ne
    /// tient pas (`dst` est alors sans valeur utile). Sans erreur : sert aux
    /// boucles `de … jusques a`, qui s'arrêtent sur un débordement.
    AjouterVerifie { dst: Local, deborde: Local, a: Local, b: Local },
    /// Borne d'une boucle `de … jusques a` en entier (`Value::to_int` de
    /// l'interpréteur : réel tronqué, texte lu, booléen 0 ou 1) ; une valeur
    /// qui ne s'y prête pas est une erreur propre à la borne.
    /// `stricte` (`de i: entier <- …`) : un entier de 64 bits, sans
    /// conversion.
    BorneDe { dst: Local, src: Local, borne: Borne, stricte: bool, echec: SiEchec },
    /// Liste neuve des valeurs (`Dyn`) données, dans l'ordre.
    Liste { dst: Local, elements: Vec<Local> },
    /// `objet[index]`.
    Indexer { dst: Local, objet: Local, index: Local, echec: SiEchec },
    /// `objet[index] <- valeur`. Un texte ne change pas : `texte` reçoit le
    /// texte modifié, à réaffecter à la cible ; sinon nul.
    IndexerEcrire { texte: Local, objet: Local, index: Local, valeur: Local, echec: SiEchec },
    /// `objet[debut..fin pas p]` ; une borne absente est nul.
    Tranche { dst: Local, objet: Local, debut: Local, fin: Local, pas: Local, echec: SiEchec },
    /// `objet[debut..fin pas p] <- …` ; `elements` : la liste rendue par
    /// [`Instr::Elements`]. `texte` : comme pour [`Instr::IndexerEcrire`].
    TrancheEcrire { texte: Local, objet: Local, debut: Local, fin: Local, pas: Local, elements: Local, echec: SiEchec },
    /// Éléments d'une valeur itérable, dans une liste neuve.
    Elements { dst: Local, src: Local, genre: Iteration, echec: SiEchec },
    /// Nombre d'éléments d'une liste (`dst` : `Entier`).
    Longueur { dst: Local, liste: Local },
    /// Élément `indice` (`Entier`, à partir de 0) d'une liste ; nul au-delà.
    Element { dst: Local, liste: Local, indice: Local },
    /// Ajoute `valeur` à la fin de `liste`.
    Ajouter { liste: Local, valeur: Local },
    /// Fonction prédéfinie (`fonction` : son numéro dans
    /// `fari_abi::predefinie::NOMS`) ; arguments `Dyn`.
    Predefinie { dst: Local, fonction: u32, args: Vec<Local>, ligne: u32, echec: SiEchec },
    /// Dictionnaire `{cle: valeur, …}` (clés et valeurs `Dyn`, dans l'ordre).
    Dict { dst: Local, paires: Vec<(Local, Local)> },
    /// `dict[cle] <- valeur` sur un dictionnaire (compréhension).
    DictPoser { dict: Local, cle: Local, valeur: Local },
    /// Clé (`Dyn`, avant d'être changée en texte) d'un dictionnaire en
    /// construction qui va à une place typée : il note la première qui n'est
    /// pas un texte (voir `fari_abi::Service::DictNoterCle`).
    DictNoterCle { dict: Local, cle: Local },
    /// `objet.nom(args…)` ; `ligne` : celle de l'appel (pour l'erreur d'une
    /// méthode indisponible).
    Methode { dst: Local, objet: Local, nom: Texte, args: Vec<Local>, ligne: u32, echec: SiEchec },
    /// `src` (`Dyn`) est-il nul ? (`dst` : `Bool`).
    EstNul { dst: Local, src: Local },
    /// `element in collection` (`dst` : `Bool`) ; `nier` : `non in`.
    Contient { dst: Local, element: Local, collection: Local, nier: bool, echec: SiEchec },
    /// Fonction (valeur `Dyn`) : sa porte d'entrée (une fonction du module
    /// de signature `(Dyn, Entier, Entier, Entier, Entier)` — la fonction,
    /// l'adresse des arguments, leur nombre, la ligne de l'appel, l'adresse
    /// du résultat —, sans résultat : voir `fari_abi::Porte`), son nom, son
    /// nombre de paramètres et ses copies
    /// des variables (`Dyn`, dans l'ordre de [`Instr::Capture`]).
    Fermeture { dst: Local, porte: FonctionId, nom: Texte, nb_params: u32, captures: Vec<Local>, listes: Option<Texte> },
    /// Copie numéro `indice` des variables de la fonction `fonction` (`Dyn`).
    Capture { dst: Local, fonction: Local, indice: u32 },
    /// Appel d'une valeur (`Dyn`) avec des arguments `Dyn` ; `ligne` : celle
    /// des erreurs de l'appel lui-même (voir `fari_abi::Service::AppelValeur`).
    AppelValeur { dst: Local, fonction: Local, args: Vec<Local>, ligne: u32, echec: SiEchec },
    /// Note la ligne `ligne` (`Entier`, connue à l'exécution) sur l'erreur
    /// en cours si elle n'en a pas (dans une porte : celle de l'appel).
    NoterLigne { ligne: Local },
    /// Dans une porte d'entrée : argument numéro `indice` (`Dyn`), lu à
    /// l'adresse `adresse` (`Entier`).
    LireArgument { dst: Local, adresse: Local, indice: u32 },
    /// Dans une porte d'entrée : écrit le résultat `src` (`Dyn`) à
    /// l'adresse `adresse` (`Entier`), avec une référence pour l'appelant.
    EcrireResultat { adresse: Local, src: Local },
    /// Fonction d'un réel (`dst`, `src` : `Reel`), sans runtime.
    FonctionReelle { dst: Local, f: FonctionReelle, src: Local },
    /// Fonction d'un entier (`dst`, `src` : `Entier`), sans runtime.
    FonctionEntiere { dst: Local, f: FonctionEntiere, src: Local },
    /// Réel → entier comme `as` en Rust (`entier(x)`) : vers zéro, borné à
    /// [-2⁶³, 2⁶³ - 1], NaN donne 0.
    ReelVersEntier { dst: Local, src: Local },
    /// Erreur au message fait de deux textes constants et d'une valeur
    /// (`Entier` ou `Reel`) écrite entre eux comme par `dist` ; avec
    /// `sans_decimale`, un réel entier est écrit sans « .0 » (la valeur d'un
    /// entier trop grand venu d'un réel). Sans runtime seulement.
    LeverAvecValeur { avant: Texte, valeur: Local, apres: Texte, sans_decimale: bool, echec: SiEchec },
    /// `dist` de valeurs typées (`Entier`, `Reel`, `Bool`, `Texte`) et de
    /// textes écrits dans le programme : les morceaux bout à bout puis un
    /// saut de ligne, sur la sortie standard, sans runtime (niveau 4).
    /// Échoue si la sortie est fermée.
    Ecrire { morceaux: Vec<Morceau>, echec: SiEchec },
    /// Texte constant du module dans un local `Texte` (niveau 4).
    TexteConstant { dst: Local, texte: Texte },
    /// `a + b` entre deux `Texte` : un texte neuf (niveau 4). La mémoire
    /// épuisée arrête le programme, comme dans la runtime.
    Concatener { dst: Local, a: Local, b: Local },
    /// `texte * fois` (`fois` : `Entier`) : le texte répété, vide si
    /// `fois <= 0` (niveau 4). Une taille impossible ou la mémoire épuisée
    /// arrête le programme, comme dans la runtime.
    Repeter { dst: Local, texte: Local, fois: Local },
    /// Nombre de caractères d'un `Texte` (`dst` : `Entier`, niveau 4).
    LongueurTexte { dst: Local, texte: Local },
    /// Un `Entier`, un `Reel` ou un `Bool` écrit en texte, comme `dist`
    /// l'écrit (`dst` : `Texte`, niveau 4). La mémoire épuisée arrête le
    /// programme, comme dans la runtime.
    VersTexte { dst: Local, src: Local },
    /// `texte[indice]` (`indice` : `Entier`, à partir de 1, négatif depuis
    /// la fin) : le caractère, un texte neuf ; hors bornes, l'erreur de
    /// l'interpréteur (niveau 4).
    IndexTexte { dst: Local, texte: Local, indice: Local, echec: SiEchec },
    /// `texte[debut..fin pas pas]` : bornes `Entier` ou absentes, `pas`
    /// `Entier` non nul (vérifié avant), comme `fari_commun::tranche`
    /// (niveau 4).
    TrancheTexte { dst: Local, texte: Local, debut: Option<Local>, fin: Option<Local>, pas: Local },
    /// `motif in texte` (deux `Texte`) : `dst` (`Bool`) (niveau 4).
    ContientTexte { dst: Local, texte: Local, motif: Local },
    /// Nombre d'octets d'un `Texte` (`dst` : `Entier`, niveau 4).
    OctetsTexte { dst: Local, texte: Local },
    /// Le caractère qui commence à l'octet `position` (`Entier`, un début
    /// de caractère avant la fin) d'un `Texte` : `dst` (`Texte`), et
    /// `suite` (`Entier`), l'octet qui le suit (niveau 4).
    CaractereA { dst: Local, suite: Local, texte: Local, position: Local },
    /// `texte[indice] <- valeur` (`valeur` : `Texte`) : le texte où le
    /// caractère `indice` est remplacé par `valeur`, un texte neuf ; hors
    /// bornes, l'erreur de l'interpréteur (niveau 4).
    RemplacerCaractere { dst: Local, texte: Local, indice: Local, valeur: Local, echec: SiEchec },
    /// Liste neuve faite des `elements`, dans l'ordre, chacun du type de ses
    /// éléments (niveau 4). La mémoire épuisée arrête le programme.
    ListeNeuve { dst: Local, elements: Vec<Local> },
    /// Nombre d'éléments d'une liste (`dst` : `Entier`, niveau 4).
    LongueurListe { dst: Local, liste: Local },
    /// `liste[indice]` (`indice` : `Entier`, à partir de 1, négatif depuis
    /// la fin) ; hors bornes, « Index N hors bornes. » (niveau 4).
    LireListe { dst: Local, liste: Local, indice: Local, echec: SiEchec },
    /// L'élément numéro `position` (`Entier`, à partir de 0, dans les
    /// bornes : un parcours) d'une liste (niveau 4).
    ElementListe { dst: Local, liste: Local, position: Local },
    /// `liste[indice] <- valeur` (du type des éléments) ; hors bornes,
    /// « Index N hors bornes (longueur L). », la liste intacte (niveau 4).
    EcrireListe { liste: Local, indice: Local, valeur: Local, echec: SiEchec },
    /// `liste.ajouter(valeur)` (niveau 4).
    AjouterListe { liste: Local, valeur: Local },
    /// `liste.inserer(indice, valeur)` comme l'interpréteur : à la place
    /// `indice - 1` bornée à 0, ou à la fin au-delà (niveau 4).
    InsererListe { liste: Local, indice: Local, valeur: Local },
    /// `liste.pop()` (le dernier élément) ou `liste.pop(indice)` (à partir
    /// de 1) : l'élément retiré ; les erreurs de l'interpréteur (« pop():
    /// liste vide. », « pop(): indice N hors limites (liste de L
    /// élément(s)). »), la liste intacte (niveau 4).
    RetirerListe { dst: Local, liste: Local, indice: Option<Local>, echec: SiEchec },
    /// `liste.vider()` (niveau 4).
    ViderListe { liste: Local },
    /// `liste.trier()` : la liste triée sur place selon « < », les
    /// comparaisons dans l'ordre de `fari_commun::tri` (niveau 4). Ses
    /// éléments sont du même type : aucune ne peut échouer.
    TrierListe { liste: Local },
    /// Copie superficielle d'une liste : une liste neuve du même type
    /// (niveau 4).
    CopierListe { dst: Local, liste: Local },
    /// `copie_profonde(liste)` : une liste neuve du même type, et à chaque
    /// niveau des listes neuves (deux lignes partagées deviennent deux
    /// copies), comme l'interpréteur (niveau 4).
    CopieProfondeListe { dst: Local, liste: Local },
    /// `a + b`, deux listes du même type d'éléments : une liste neuve
    /// (niveau 4).
    ConcatenerListes { dst: Local, a: Local, b: Local },
    /// `liste * fois` (`fois` : `Entier`) : une liste neuve, vide si
    /// `fois <= 0` (niveau 4). Une taille impossible ou la mémoire épuisée
    /// arrête le programme.
    RepeterListe { dst: Local, liste: Local, fois: Local },
    /// `liste[debut..fin pas pas]` : bornes `Entier` ou absentes, `pas`
    /// `Entier` non nul (vérifié avant), comme `fari_commun::tranche` : une
    /// liste neuve (niveau 4).
    TrancheListe { dst: Local, liste: Local, debut: Option<Local>, fin: Option<Local>, pas: Local },
    /// `valeur in liste` (`dst` : `Bool`) : un élément égal à `valeur`
    /// selon le `=` de Fari (entier et réel comparés en réels, booléen et
    /// entier comme 0 et 1 ; autres types : jamais égaux) (niveau 4).
    ContientListe { dst: Local, liste: Local, valeur: Local },
    /// `a = b` entre deux listes (`dst` : `Bool`) : la même liste, ou les
    /// mêmes longueurs et des éléments égaux deux à deux (comme
    /// `ContientListe`) (niveau 4).
    ListesEgales { dst: Local, a: Local, b: Local },
    /// La liste écrite comme `dist` l'écrit (`dst` : `Texte`) : `[1, 2.5,
    /// vrai, "a"]`, les `"` d'un texte précédés de `\` (niveau 4).
    ListeEnTexte { dst: Local, liste: Local },
    /// Dictionnaire neuf fait des `paires` (clé `Texte`, valeur du type de
    /// ses valeurs), dans l'ordre : une clé déjà donnée garde sa place et
    /// prend la dernière valeur (niveau 4). La mémoire épuisée arrête le
    /// programme.
    DictNeuf { dst: Local, paires: Vec<(Local, Local)> },
    /// Nombre de clés d'un dictionnaire (`dst` : `Entier`, niveau 4).
    LongueurDict { dst: Local, dict: Local },
    /// `dict[cle]` (`cle` : `Texte`) ; sans cette clé, « Clé 'k'
    /// introuvable. » (niveau 4).
    LireDict { dst: Local, dict: Local, cle: Local, echec: SiEchec },
    /// `dict[cle] <- valeur` : une clé neuve va à la fin, une clé présente
    /// garde sa place (niveau 4).
    PoserDict { dict: Local, cle: Local, valeur: Local },
    /// `cle in dict` (`dst` : `Bool`) (niveau 4).
    ContientDict { dst: Local, dict: Local, cle: Local },
    /// `dict.obtenir(cle, defaut)` (`defaut` : du type des valeurs)
    /// (niveau 4).
    ObtenirDict { dst: Local, dict: Local, cle: Local, defaut: Local },
    /// `dict.retirer(cle)`, sans sa valeur : les autres clés gardent leur
    /// ordre ; rien si la clé est absente (niveau 4).
    RetirerDict { dict: Local, cle: Local },
    /// `dict.vider()` (niveau 4).
    ViderDict { dict: Local },
    /// `dict.copier()` : un dictionnaire neuf du même type (niveau 4).
    CopierDict { dst: Local, dict: Local },
    /// `copie_profonde(dict)` : un dictionnaire neuf du même type, ses
    /// listes copiées en profondeur (niveau 4).
    CopieProfondeDict { dst: Local, dict: Local },
    /// `dict.mettre_a_jour(autre)`, deux dictionnaires du même type (le même
    /// peut-être) : chaque clé d'`autre` posée, dans l'ordre (niveau 4).
    MettreAJourDict { dict: Local, autre: Local },
    /// `a = b` entre deux dictionnaires (`dst` : `Bool`) : le même, ou
    /// autant de clés, les mêmes, aux valeurs égales (comme
    /// `ContientListe`), dans n'importe quel ordre (niveau 4).
    DictsEgaux { dst: Local, a: Local, b: Local },
    /// Le dictionnaire écrit comme `dist` l'écrit (`dst` : `Texte`) :
    /// `{a: 1, b: 2}`, les valeurs comme dans une liste (niveau 4).
    DictEnTexte { dst: Local, dict: Local },
    /// `dict.clefs()` (`dst` : une liste de textes neuve), dans l'ordre
    /// (niveau 4).
    ClesDict { dst: Local, dict: Local },
    /// `dict.valeurs()` (`dst` : une liste neuve du type des valeurs), dans
    /// l'ordre des clés (niveau 4).
    ValeursDict { dst: Local, dict: Local },
}

/// Morceau d'une ligne écrite par [`Instr::Ecrire`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Morceau {
    Texte(Texte),
    /// Un local `Entier`, `Reel`, `Bool` ou `Texte`, affiché comme par
    /// `dist`.
    Valeur(Local),
}

/// Genre de parcours de [`Instr::Elements`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Iteration {
    /// Les éléments (les clés d'un dictionnaire).
    Simple,
    /// Ce que parcourt `por cadhuna a, b in …` : les paires `[clé, valeur]`
    /// d'un dictionnaire.
    Paires,
    /// Les parties d'un élément parcouru par `por cadhuna a, b in …` (autre
    /// message d'erreur).
    Parties,
}

/// Quelle borne d'une boucle `de … jusques a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Borne {
    Debut,
    Fin,
    Pas,
}

impl Instr {
    /// Local écrit par l'instruction.
    pub fn destination(&self) -> Option<Local> {
        use Instr::*;
        match self {
            Constante { dst, .. } | GrandLitteral { dst, .. } | Copier { dst, .. } | Emballer { dst, .. }
            | Deballer { dst, .. } | EntierVersReel { dst, .. } | OpEntier { dst, .. } | NegEntier { dst, .. }
            | DivEntiers { dst, .. } | OpReel { dst, .. } | NegReel { dst, .. } | Comparer { dst, .. }
            | Non { dst, .. } | Verite { dst, .. } | OpDyn { dst, .. } | ComparerDyn { dst, .. }
            | NegDyn { dst, .. } | EnTexte { dst, .. } | LireGlobale { dst, .. } | AjouterVerifie { dst, .. }
            | BorneDe { dst, .. } | Liste { dst, .. } | Indexer { dst, .. } | Tranche { dst, .. } | Elements { dst, .. }
            | Methode { dst, .. } | EstNul { dst, .. } | Contient { dst, .. } | Longueur { dst, .. }
            | Element { dst, .. } | Dict { dst, .. } | Predefinie { dst, .. } | PrendreErreur { dst }
            | MettreDeCote { dst } | Fermeture { dst, .. } | Capture { dst, .. } | AppelValeur { dst, .. }
            | LireArgument { dst, .. } | FonctionReelle { dst, .. } | FonctionEntiere { dst, .. }
            | ReelVersEntier { dst, .. } | TexteConstant { dst, .. } | Concatener { dst, .. } | Repeter { dst, .. }
            | LongueurTexte { dst, .. } | VersTexte { dst, .. } | IndexTexte { dst, .. } | TrancheTexte { dst, .. }
            | ContientTexte { dst, .. } | OctetsTexte { dst, .. } | CaractereA { dst, .. }
            | RemplacerCaractere { dst, .. } | ListeNeuve { dst, .. } | LongueurListe { dst, .. }
            | LireListe { dst, .. } | ElementListe { dst, .. } | RetirerListe { dst, .. } | CopierListe { dst, .. }
            | CopieProfondeListe { dst, .. } | ConcatenerListes { dst, .. } | RepeterListe { dst, .. } | TrancheListe { dst, .. }
            | ContientListe { dst, .. } | ListesEgales { dst, .. } | ListeEnTexte { dst, .. }
            | DictNeuf { dst, .. } | LongueurDict { dst, .. } | LireDict { dst, .. } | ContientDict { dst, .. }
            | ObtenirDict { dst, .. } | CopierDict { dst, .. } | CopieProfondeDict { dst, .. } | DictsEgaux { dst, .. }
            | DictEnTexte { dst, .. } | ClesDict { dst, .. } | ValeursDict { dst, .. } => Some(*dst),
            IndexerEcrire { texte, .. } | TrancheEcrire { texte, .. } => Some(*texte),
            Appel { dst, .. } => *dst,
            Verifier { .. } | NaitreListe { .. } | MarquerListe { .. } | EffacerMarques { .. } | ControlerMarques { .. } | Afficher { .. } | EcrireGlobale { .. } | Lever { .. } | LeverValeur { .. } | Ajouter { .. }
            | DictPoser { .. } | DictNoterCle { .. } | Remettre { .. } | Oublier { .. } | Echouer { .. } | EcrireResultat { .. }
            | NoterLigne { .. } | Ecrire { .. } | LeverAvecValeur { .. } | EcrireListe { .. } | AjouterListe { .. }
            | InsererListe { .. } | ViderListe { .. } | TrierListe { .. } | PoserDict { .. } | RetirerDict { .. }
            | ViderDict { .. } | MettreAJourDict { .. } => None,
        }
    }

    /// Que faire en cas d'échec ; `None` si l'instruction ne peut pas échouer.
    pub fn echec(&self) -> Option<SiEchec> {
        use Instr::*;
        match self {
            Deballer { echec, .. } | Verifier { echec, .. } | NaitreListe { echec, .. } | OpEntier { echec, .. } | NegEntier { echec, .. }
            | DivEntiers { echec, .. } | OpReel { echec, .. } | OpDyn { echec, .. } | ComparerDyn { echec, .. }
            | NegDyn { echec, .. } | Afficher { echec, .. } | Appel { echec, .. } | Lever { echec, .. }
            | LeverValeur { echec, .. } | BorneDe { echec, .. } | Indexer { echec, .. } | IndexerEcrire { echec, .. }
            | Tranche { echec, .. } | TrancheEcrire { echec, .. } | Elements { echec, .. } | Methode { echec, .. }
            | Contient { echec, .. } | Predefinie { echec, .. } | Remettre { echec, .. } | Echouer { echec }
            | AppelValeur { echec, .. } | Ecrire { echec, .. } | LeverAvecValeur { echec, .. }
            | IndexTexte { echec, .. } | RemplacerCaractere { echec, .. } | LireListe { echec, .. }
            | EcrireListe { echec, .. } | RetirerListe { echec, .. } | LireDict { echec, .. } => Some(*echec),
            _ => None,
        }
    }

    /// L'instruction a-t-elle besoin de la runtime (valeurs dynamiques) ?
    /// Une fonction dont aucune instruction n'en a besoin pourra, au niveau 4,
    /// être produite sans runtime.
    pub fn dynamique(&self) -> bool {
        use Instr::*;
        match self {
            Constante { val, .. } => matches!(val, self::Constante::Nul | self::Constante::Texte(_)),
            GrandLitteral { .. } | Emballer { .. } | Deballer { .. } | Verifier { .. } | NaitreListe { .. } | MarquerListe { .. }
            | EffacerMarques { .. } | ControlerMarques { .. } | Verite { .. }
            | OpDyn { .. } | ComparerDyn { .. } | NegDyn { .. } | EnTexte { .. } | Afficher { .. }
            | LeverValeur { .. } | BorneDe { .. } | Liste { .. }
            | Indexer { .. } | IndexerEcrire { .. } | Tranche { .. } | TrancheEcrire { .. } | Elements { .. }
            | Methode { .. } | EstNul { .. } | Contient { .. } | Longueur { .. } | Element { .. } | Ajouter { .. }
            | Dict { .. } | DictPoser { .. } | DictNoterCle { .. } | Predefinie { .. } | PrendreErreur { .. } | Fermeture { .. }
            | Capture { .. } | AppelValeur { .. } | LireArgument { .. } | EcrireResultat { .. } => true,
            // Copier un Dyn compte une référence ; les erreurs passent par la
            // runtime. Une variable globale `Dyn` demande la runtime : son
            // local `Dyn` le dit déjà (comme pour `Copier`).
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fin {
    Saut(Bloc),
    Si { cond: Local, alors: Bloc, sinon: Bloc },
    /// Rend le local (du type du résultat), ou rien.
    Rendre(Option<Local>),
    /// Après une erreur levée : on n'arrive jamais ici.
    Inaccessible,
}

// ─── Vérification ─────────────────────────────────────────────────────────

/// Vérifie la cohérence d'un module : types des opérandes, blocs et locaux
/// existants. Une erreur ici est une faute du front-end, pas du programme.
pub fn verifier(m: &Module) -> Result<(), String> {
    if m.fonctions.is_empty() {
        return Err("module sans fonction".into());
    }
    let principale = m.fonctions.get(m.principale.0 as usize).ok_or("fonction principale absente")?;
    if principale.nb_params != 0 || principale.retour.is_some() {
        return Err("la fonction principale ne prend ni ne rend rien".into());
    }
    if m.fichier.0 as usize >= m.textes.len() {
        return Err("nom de fichier absent des textes".into());
    }
    for f in &m.fonctions {
        verifier_fonction(m, f).map_err(|e| format!("{} : {e}", f.nom))?;
    }
    Ok(())
}

fn verifier_fonction(m: &Module, f: &Fonction) -> Result<(), String> {
    use Type::*;
    if f.blocs.is_empty() {
        return Err("aucun bloc".into());
    }
    let local = |l: Local| f.locaux.get(l.0 as usize).copied().ok_or_else(|| format!("local {} inconnu", l.0));
    let bloc = |b: Bloc| if (b.0 as usize) < f.blocs.len() { Ok(()) } else { Err(format!("bloc {} inconnu", b.0)) };
    let texte = |t: crate::Texte| if (t.0 as usize) < m.textes.len() { Ok(()) } else { Err(format!("texte {} inconnu", t.0)) };
    let est = |l: Local, t: Type, quoi: &str| -> Result<(), String> {
        let lt = local(l)?;
        if lt == t { Ok(()) } else { Err(format!("{quoi} : local {} de type {lt:?}, {t:?} attendu", l.0)) }
    };
    let liste = |l: Local, quoi: &str| -> Result<Element, String> {
        match local(l)? {
            Liste(e) => Ok(e),
            t => Err(format!("{quoi} : local {} de type {t:?}, liste attendue", l.0)),
        }
    };
    let dict = |l: Local, quoi: &str| -> Result<Element, String> {
        match local(l)? {
            Dict(e) => Ok(e),
            t => Err(format!("{quoi} : local {} de type {t:?}, dictionnaire attendu", l.0)),
        }
    };
    let attendu = |a: Attendu| match a {
        Attendu::Annotation(t) => texte(t),
        _ => Ok(()),
    };
    let lieu = |l: Lieu| match l {
        Lieu::Parametre { fonction, parametre } | Lieu::Defaut { fonction, parametre } => texte(fonction).and(texte(parametre)),
        Lieu::Variable { nom } => texte(nom),
        Lieu::Retour { fonction } => texte(fonction),
    };
    for (n, b) in f.blocs.iter().enumerate() {
        let ctx = |e: String| format!("bloc {n} : {e}");
        for i in &b.instrs {
            if let Some(SiEchec { vers: Some(v), .. }) = i.echec() {
                bloc(v).map_err(ctx)?;
            }
            let r: Result<(), String> = (|| {
                match i {
                    Instr::Constante { dst, val } => {
                        let t = match val {
                            Constante::Entier(_) => Entier,
                            Constante::Reel(_) => Reel,
                            Constante::Bool(_) => Bool,
                            Constante::Nul => Dyn,
                            Constante::Texte(t) => { texte(*t)?; Dyn }
                        };
                        est(*dst, t, "constante")
                    }
                    Instr::GrandLitteral { dst, texte: t } => { texte(*t)?; est(*dst, Dyn, "grand littéral") }
                    Instr::Copier { dst, src } => {
                        if local(*dst)? != local(*src)? { return Err("copie entre types différents".into()); }
                        Ok(())
                    }
                    Instr::Emballer { dst, src } => {
                        est(*dst, Dyn, "emballer")?;
                        if local(*src)? == Dyn { return Err("emballer un Dyn".into()); }
                        Ok(())
                    }
                    Instr::Deballer { dst, src, attendu: a, lieu: l, .. } => {
                        est(*src, Dyn, "déballer")?;
                        attendu(*a)?;
                        lieu(*l)?;
                        let t = match a {
                            Attendu::Entier => Entier,
                            Attendu::Reel => Reel,
                            Attendu::Bool => Bool,
                            Attendu::Texte => Dyn,
                            Attendu::Annotation(_) => return Err("déballer vers une annotation : utiliser Verifier".into()),
                        };
                        est(*dst, t, "déballer")
                    }
                    Instr::Verifier { src, attendu: a, lieu: l, .. } => { est(*src, Dyn, "vérifier")?; attendu(*a)?; lieu(*l) }
                    Instr::NaitreListe { src, contexte, .. } => {
                        est(*src, Dyn, "naître")?;
                        match contexte {
                            ContexteListe::Connu { type_conteneur, lieu: l } => {
                                // 256 de plus : un dictionnaire.
                                if !(1..=u16::from(CODE_MAX)).contains(&(type_conteneur & !0x100)) {
                                    return Err(format!("type de conteneur inconnu : {type_conteneur}"));
                                }
                                lieu(*l)
                            }
                            ContexteListe::Argument { fonction, .. } => est(*fonction, Dyn, "naître"),
                        }
                    }
                    Instr::EntierVersReel { dst, src } => { est(*src, Entier, "conversion")?; est(*dst, Reel, "conversion") }
                    Instr::OpEntier { dst, a, b, .. } => { est(*a, Entier, "op entière")?; est(*b, Entier, "op entière")?; est(*dst, Entier, "op entière") }
                    Instr::NegEntier { dst, src, .. } => { est(*src, Entier, "négation")?; est(*dst, Entier, "négation") }
                    Instr::DivEntiers { dst, a, b, .. } => { est(*a, Entier, "division")?; est(*b, Entier, "division")?; est(*dst, Reel, "division") }
                    Instr::OpReel { dst, a, b, .. } => { est(*a, Reel, "op réelle")?; est(*b, Reel, "op réelle")?; est(*dst, Reel, "op réelle") }
                    Instr::NegReel { dst, src } => { est(*src, Reel, "négation")?; est(*dst, Reel, "négation") }
                    Instr::Comparer { dst, a, b, .. } => {
                        let (ta, tb) = (local(*a)?, local(*b)?);
                        if ta != tb || ta == Dyn { return Err(format!("comparaison {ta:?} / {tb:?}")); }
                        est(*dst, Bool, "comparaison")
                    }
                    Instr::Non { dst, src } => { est(*src, Bool, "non")?; est(*dst, Bool, "non") }
                    Instr::Verite { dst, src } => { est(*src, Dyn, "vérité")?; est(*dst, Bool, "vérité") }
                    Instr::OpDyn { dst, a, b, .. } => { est(*a, Dyn, "op dyn")?; est(*b, Dyn, "op dyn")?; est(*dst, Dyn, "op dyn") }
                    Instr::ComparerDyn { dst, a, b, .. } => { est(*a, Dyn, "cmp dyn")?; est(*b, Dyn, "cmp dyn")?; est(*dst, Bool, "cmp dyn") }
                    Instr::NegDyn { dst, src, .. } => { est(*src, Dyn, "nég dyn")?; est(*dst, Dyn, "nég dyn") }
                    Instr::EnTexte { dst, src } => { est(*src, Dyn, "en texte")?; est(*dst, Dyn, "en texte") }
                    Instr::Afficher { src, .. } => est(*src, Dyn, "afficher"),
                    Instr::Appel { dst, fonction, args, .. } => {
                        let g = m.fonctions.get(fonction.0 as usize).ok_or("fonction appelée inconnue")?;
                        if args.len() != g.nb_params as usize { return Err(format!("appel de {} : nombre d'arguments", g.nom)); }
                        for (a, t) in args.iter().zip(g.params()) { est(*a, *t, "argument")?; }
                        match (dst, g.retour) {
                            (Some(d), Some(t)) => est(*d, t, "résultat"),
                            (None, _) => Ok(()),
                            (Some(_), None) => Err(format!("{} ne rend rien", g.nom)),
                        }
                    }
                    Instr::LireGlobale { dst, globale } | Instr::EcrireGlobale { src: dst, globale } => {
                        let t = m.globales.get(*globale as usize).ok_or_else(|| format!("globale {globale} inconnue"))?;
                        est(*dst, *t, "globale")
                    }
                    Instr::FonctionReelle { dst, src, .. } => { est(*src, Reel, "fonction réelle")?; est(*dst, Reel, "fonction réelle") }
                    Instr::FonctionEntiere { dst, src, .. } => { est(*src, Entier, "fonction entière")?; est(*dst, Entier, "fonction entière") }
                    Instr::ReelVersEntier { dst, src } => { est(*src, Reel, "conversion")?; est(*dst, Entier, "conversion") }
                    Instr::LeverAvecValeur { avant, valeur, apres, sans_decimale, .. } => {
                        texte(*avant)?;
                        texte(*apres)?;
                        match (local(*valeur)?, sans_decimale) {
                            (Reel, _) | (Entier, false) => Ok(()),
                            (t, _) => Err(format!("valeur d'erreur {t:?}")),
                        }
                    }
                    Instr::Lever { erreur, .. } => match erreur {
                        Erreur::Message { message, indice } => {
                            texte(*message)?;
                            indice.map_or(Ok(()), texte)
                        }
                        _ => Ok(()),
                    },
                    Instr::PrendreErreur { dst } => est(*dst, Dyn, "prendre l'erreur"),
                    Instr::MettreDeCote { dst } => est(*dst, Entier, "mettre de côté"),
                    Instr::Remettre { src, .. } | Instr::Oublier { src } => est(*src, Entier, "erreur mise de côté"),
                    Instr::Echouer { .. } => Ok(()),
                    Instr::LeverValeur { src, .. } => est(*src, Dyn, "lever"),
                    Instr::AjouterVerifie { dst, deborde, a, b } => {
                        est(*a, Entier, "addition vérifiée")?;
                        est(*b, Entier, "addition vérifiée")?;
                        est(*dst, Entier, "addition vérifiée")?;
                        est(*deborde, Bool, "addition vérifiée")
                    }
                    Instr::BorneDe { dst, src, .. } => { est(*src, Dyn, "borne")?; est(*dst, Entier, "borne") }
                    Instr::Liste { dst, elements } => {
                        for e in elements { est(*e, Dyn, "élément de liste")?; }
                        est(*dst, Dyn, "liste")
                    }
                    Instr::Indexer { dst, objet, index, .. } => {
                        est(*objet, Dyn, "indexer")?; est(*index, Dyn, "indexer")?; est(*dst, Dyn, "indexer")
                    }
                    Instr::IndexerEcrire { texte: t, objet, index, valeur, .. } => {
                        est(*objet, Dyn, "indexer")?; est(*index, Dyn, "indexer")?; est(*valeur, Dyn, "indexer")?;
                        est(*t, Dyn, "indexer")
                    }
                    Instr::Tranche { dst, objet, debut, fin, pas, .. } => {
                        for l in [objet, debut, fin, pas, dst] { est(*l, Dyn, "tranche")?; }
                        Ok(())
                    }
                    Instr::TrancheEcrire { texte: t, objet, debut, fin, pas, elements, .. } => {
                        for l in [objet, debut, fin, pas, elements, t] { est(*l, Dyn, "tranche")?; }
                        Ok(())
                    }
                    Instr::Elements { dst, src, .. } => { est(*src, Dyn, "éléments")?; est(*dst, Dyn, "éléments") }
                    Instr::Longueur { dst, liste } => { est(*liste, Dyn, "longueur")?; est(*dst, Entier, "longueur") }
                    Instr::Element { dst, liste, indice } => {
                        est(*liste, Dyn, "élément")?;
                        est(*indice, Entier, "élément")?;
                        est(*dst, Dyn, "élément")
                    }
                    Instr::Ajouter { liste, valeur } => { est(*liste, Dyn, "ajouter")?; est(*valeur, Dyn, "ajouter") }
                    Instr::MarquerListe { src, .. } => est(*src, Dyn, "marquer"),
                    Instr::EffacerMarques { src } => est(*src, Dyn, "effacer"),
                    Instr::ControlerMarques { valeurs, .. } => valeurs.iter().try_for_each(|v| est(*v, Dyn, "contrôler")),
                    Instr::Predefinie { dst, args, .. } => {
                        for a in args {
                            est(*a, Dyn, "prédéfinie")?;
                        }
                        est(*dst, Dyn, "prédéfinie")
                    }
                    Instr::Dict { dst, paires } => {
                        for (k, v) in paires {
                            est(*k, Dyn, "dict")?;
                            est(*v, Dyn, "dict")?;
                        }
                        est(*dst, Dyn, "dict")
                    }
                    Instr::DictNoterCle { dict, cle } => { est(*dict, Dyn, "dict")?; est(*cle, Dyn, "dict") }
                    Instr::DictPoser { dict, cle, valeur } => {
                        est(*dict, Dyn, "dict")?;
                        est(*cle, Dyn, "dict")?;
                        est(*valeur, Dyn, "dict")
                    }
                    Instr::Methode { dst, objet, nom, args, .. } => {
                        texte(*nom)?;
                        est(*objet, Dyn, "méthode")?;
                        for a in args { est(*a, Dyn, "argument de méthode")?; }
                        est(*dst, Dyn, "méthode")
                    }
                    Instr::EstNul { dst, src } => { est(*src, Dyn, "est nul")?; est(*dst, Bool, "est nul") }
                    Instr::Contient { dst, element, collection, .. } => {
                        est(*element, Dyn, "in")?;
                        est(*collection, Dyn, "in")?;
                        est(*dst, Bool, "in")
                    }
                    Instr::Fermeture { dst, porte, nom, captures, listes, .. } => {
                        texte(*nom)?;
                        if let Some(l) = listes {
                            texte(*l)?;
                        }
                        let p = m.fonctions.get(porte.0 as usize).ok_or("porte inconnue")?;
                        if p.params() != [Dyn, Entier, Entier, Entier, Entier] || p.retour.is_some() {
                            return Err(format!("{} n'a pas la signature d'une porte", p.nom));
                        }
                        for c in captures { est(*c, Dyn, "copie")?; }
                        est(*dst, Dyn, "fermeture")
                    }
                    Instr::Capture { dst, fonction, .. } => { est(*fonction, Dyn, "copie")?; est(*dst, Dyn, "copie") }
                    Instr::AppelValeur { dst, fonction, args, .. } => {
                        est(*fonction, Dyn, "appel de valeur")?;
                        for a in args { est(*a, Dyn, "argument")?; }
                        est(*dst, Dyn, "appel de valeur")
                    }
                    Instr::LireArgument { dst, adresse, .. } => { est(*adresse, Entier, "argument")?; est(*dst, Dyn, "argument") }
                    Instr::NoterLigne { ligne } => est(*ligne, Entier, "ligne"),
                    Instr::EcrireResultat { adresse, src } => { est(*adresse, Entier, "résultat")?; est(*src, Dyn, "résultat") }
                    Instr::TexteConstant { dst, texte: t } => { texte(*t)?; est(*dst, Texte, "texte constant") }
                    Instr::Concatener { dst, a, b } => {
                        est(*a, Texte, "concaténer")?; est(*b, Texte, "concaténer")?; est(*dst, Texte, "concaténer")
                    }
                    Instr::Repeter { dst, texte: t, fois } => {
                        est(*t, Texte, "répéter")?; est(*fois, Entier, "répéter")?; est(*dst, Texte, "répéter")
                    }
                    Instr::LongueurTexte { dst, texte: t } => { est(*t, Texte, "longueur")?; est(*dst, Entier, "longueur") }
                    Instr::VersTexte { dst, src } => {
                        let t = local(*src)?;
                        if !matches!(t, Entier | Reel | Bool) {
                            return Err(format!("mise en texte d'une valeur de type {t:?}"));
                        }
                        est(*dst, Texte, "mise en texte")
                    }
                    Instr::IndexTexte { dst, texte: t, indice, .. } => {
                        est(*t, Texte, "index")?; est(*indice, Entier, "index")?; est(*dst, Texte, "index")
                    }
                    Instr::TrancheTexte { dst, texte: t, debut, fin, pas } => {
                        est(*t, Texte, "tranche")?;
                        for borne in [debut, fin].into_iter().flatten() {
                            est(*borne, Entier, "tranche")?;
                        }
                        est(*pas, Entier, "tranche")?; est(*dst, Texte, "tranche")
                    }
                    Instr::ContientTexte { dst, texte: t, motif } => {
                        est(*t, Texte, "in")?; est(*motif, Texte, "in")?; est(*dst, Bool, "in")
                    }
                    Instr::OctetsTexte { dst, texte: t } => { est(*t, Texte, "octets")?; est(*dst, Entier, "octets") }
                    Instr::CaractereA { dst, suite, texte: t, position } => {
                        est(*t, Texte, "caractère")?; est(*position, Entier, "caractère")?;
                        est(*suite, Entier, "caractère")?; est(*dst, Texte, "caractère")
                    }
                    Instr::RemplacerCaractere { dst, texte: t, indice, valeur, .. } => {
                        est(*t, Texte, "remplacer")?; est(*indice, Entier, "remplacer")?;
                        est(*valeur, Texte, "remplacer")?; est(*dst, Texte, "remplacer")
                    }
                    Instr::ListeNeuve { dst, elements } => {
                        let e = liste(*dst, "liste neuve")?;
                        for x in elements { est(*x, e.type_(), "élément")?; }
                        Ok(())
                    }
                    Instr::LongueurListe { dst, liste: l } => { liste(*l, "longueur")?; est(*dst, Entier, "longueur") }
                    Instr::LireListe { dst, liste: l, indice, .. } => {
                        let e = liste(*l, "lire")?;
                        est(*indice, Entier, "lire")?; est(*dst, e.type_(), "lire")
                    }
                    Instr::ElementListe { dst, liste: l, position } => {
                        let e = liste(*l, "élément")?;
                        est(*position, Entier, "élément")?; est(*dst, e.type_(), "élément")
                    }
                    Instr::EcrireListe { liste: l, indice, valeur, .. } => {
                        let e = liste(*l, "écrire")?;
                        est(*indice, Entier, "écrire")?; est(*valeur, e.type_(), "écrire")
                    }
                    Instr::AjouterListe { liste: l, valeur } => { let e = liste(*l, "ajouter")?; est(*valeur, e.type_(), "ajouter") }
                    Instr::InsererListe { liste: l, indice, valeur } => {
                        let e = liste(*l, "insérer")?;
                        est(*indice, Entier, "insérer")?; est(*valeur, e.type_(), "insérer")
                    }
                    Instr::RetirerListe { dst, liste: l, indice, .. } => {
                        let e = liste(*l, "pop")?;
                        if let Some(i) = indice { est(*i, Entier, "pop")?; }
                        est(*dst, e.type_(), "pop")
                    }
                    Instr::ViderListe { liste: l } => liste(*l, "vider").map(|_| ()),
                    Instr::TrierListe { liste: l } => liste(*l, "trier").map(|_| ()),
                    Instr::CopierListe { dst, liste: l } => { let e = liste(*l, "copier")?; est(*dst, Liste(e), "copier") }
                    Instr::CopieProfondeListe { dst, liste: l } => {
                        let e = liste(*l, "copie profonde")?;
                        est(*dst, Liste(e), "copie profonde")
                    }
                    Instr::ConcatenerListes { dst, a, b } => {
                        let e = liste(*a, "concaténer")?;
                        est(*b, Liste(e), "concaténer")?; est(*dst, Liste(e), "concaténer")
                    }
                    Instr::RepeterListe { dst, liste: l, fois } => {
                        let e = liste(*l, "répéter")?;
                        est(*fois, Entier, "répéter")?; est(*dst, Liste(e), "répéter")
                    }
                    Instr::TrancheListe { dst, liste: l, debut, fin, pas } => {
                        let e = liste(*l, "tranche")?;
                        for borne in [debut, fin].into_iter().flatten() {
                            est(*borne, Entier, "tranche")?;
                        }
                        est(*pas, Entier, "tranche")?; est(*dst, Liste(e), "tranche")
                    }
                    Instr::ContientListe { dst, liste: l, valeur } => {
                        liste(*l, "in")?;
                        let t = local(*valeur)?;
                        if Element::de(t).is_none() {
                            return Err(format!("in : valeur de type {t:?}"));
                        }
                        est(*dst, Bool, "in")
                    }
                    Instr::ListesEgales { dst, a, b } => { liste(*a, "=")?; liste(*b, "=")?; est(*dst, Bool, "=") }
                    Instr::ListeEnTexte { dst, liste: l } => { liste(*l, "en texte")?; est(*dst, Texte, "en texte") }
                    Instr::DictNeuf { dst, paires } => {
                        let e = dict(*dst, "dictionnaire neuf")?;
                        for (k, v) in paires { est(*k, Texte, "clé")?; est(*v, e.type_(), "valeur")?; }
                        Ok(())
                    }
                    Instr::LongueurDict { dst, dict: d } => { dict(*d, "longueur")?; est(*dst, Entier, "longueur") }
                    Instr::LireDict { dst, dict: d, cle, .. } => {
                        let e = dict(*d, "lire")?;
                        est(*cle, Texte, "lire")?; est(*dst, e.type_(), "lire")
                    }
                    Instr::PoserDict { dict: d, cle, valeur } => {
                        let e = dict(*d, "poser")?;
                        est(*cle, Texte, "poser")?; est(*valeur, e.type_(), "poser")
                    }
                    Instr::ContientDict { dst, dict: d, cle } => {
                        dict(*d, "in")?;
                        est(*cle, Texte, "in")?; est(*dst, Bool, "in")
                    }
                    Instr::ObtenirDict { dst, dict: d, cle, defaut } => {
                        let e = dict(*d, "obtenir")?;
                        est(*cle, Texte, "obtenir")?; est(*defaut, e.type_(), "obtenir")?; est(*dst, e.type_(), "obtenir")
                    }
                    Instr::RetirerDict { dict: d, cle } => { dict(*d, "retirer")?; est(*cle, Texte, "retirer") }
                    Instr::ViderDict { dict: d } => dict(*d, "vider").map(|_| ()),
                    Instr::CopierDict { dst, dict: d } => { let e = dict(*d, "copier")?; est(*dst, Dict(e), "copier") }
                    Instr::CopieProfondeDict { dst, dict: d } => {
                        let e = dict(*d, "copie profonde")?;
                        est(*dst, Dict(e), "copie profonde")
                    }
                    Instr::MettreAJourDict { dict: d, autre } => {
                        let e = dict(*d, "mettre à jour")?;
                        est(*autre, Dict(e), "mettre à jour")
                    }
                    Instr::DictsEgaux { dst, a, b } => { dict(*a, "=")?; dict(*b, "=")?; est(*dst, Bool, "=") }
                    Instr::DictEnTexte { dst, dict: d } => { dict(*d, "en texte")?; est(*dst, Texte, "en texte") }
                    Instr::ClesDict { dst, dict: d } => { dict(*d, "clés")?; est(*dst, Liste(Element::Texte), "clés") }
                    Instr::ValeursDict { dst, dict: d } => { let e = dict(*d, "valeurs")?; est(*dst, Liste(e), "valeurs") }
                    Instr::Ecrire { morceaux, .. } => {
                        for m in morceaux {
                            match m {
                                Morceau::Texte(t) => texte(*t)?,
                                Morceau::Valeur(l) => {
                                    let t = local(*l)?;
                                    if !matches!(t, Entier | Reel | Bool | Texte) { return Err(format!("écrire : local {} {t:?}", l.0)); }
                                }
                            }
                        }
                        Ok(())
                    }
                }
            })();
            r.map_err(ctx)?;
        }
        match b.fin {
            Fin::Saut(c) => bloc(c).map_err(ctx)?,
            Fin::Si { cond, alors, sinon } => {
                est(cond, Bool, "condition").map_err(ctx)?;
                bloc(alors).map_err(ctx)?;
                bloc(sinon).map_err(ctx)?;
            }
            Fin::Rendre(v) => match (v, f.retour) {
                (Some(l), Some(t)) => est(l, t, "rendre").map_err(ctx)?,
                (None, None) => {}
                _ => return Err(ctx("rendre : ne correspond pas au type du résultat".into())),
            },
            Fin::Inaccessible => {}
        }
    }
    Ok(())
}

/// Le module se passe-t-il de la runtime (niveau 4) ? Aucune instruction
/// dynamique, aucune variable globale ou locale `Dyn`. Rend la première
/// raison du contraire (une faute du front-end en mode autonome).
pub fn autonome(m: &Module) -> Result<(), String> {
    if let Some(g) = m.globales.iter().position(|t| *t == Type::Dyn) {
        return Err(format!("variable globale g{g} Dyn"));
    }
    for f in &m.fonctions {
        if let Some(n) = f.locaux.iter().position(|t| *t == Type::Dyn) {
            return Err(format!("{} : local v{n} Dyn", f.nom));
        }
        if f.retour == Some(Type::Dyn) {
            return Err(format!("{} : résultat Dyn", f.nom));
        }
        for (n, b) in f.blocs.iter().enumerate() {
            if let Some(i) = b.instrs.iter().find(|i| i.dynamique()) {
                return Err(format!("{} : bloc {n} : instruction dynamique {}", f.nom, AffInstr(i)));
            }
        }
    }
    Ok(())
}

// ─── Affichage (fari compiler --ir) ───────────────────────────────────────

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "; fichier : {:?}, {} globale(s)", self.textes[self.fichier.0 as usize], self.globales.len())?;
        for (i, t) in self.textes.iter().enumerate() {
            writeln!(f, "t{i} = {t:?}")?;
        }
        for (i, g) in self.fonctions.iter().enumerate() {
            writeln!(f)?;
            let params: Vec<String> = g.params().iter().enumerate().map(|(n, t)| format!("v{n}: {t:?}")).collect();
            let retour = g.retour.map_or(String::new(), |t| format!(" -> {t:?}"));
            let marque = if FonctionId(i as u32) == self.principale { " ; entrée" } else { "" };
            writeln!(f, "f{i} {}({}){retour}{marque}", g.nom, params.join(", "))?;
            for (n, t) in g.locaux.iter().enumerate().skip(g.nb_params as usize) {
                writeln!(f, "  v{n}: {t:?}")?;
            }
            for (n, b) in g.blocs.iter().enumerate() {
                writeln!(f, " b{n}:")?;
                for instr in &b.instrs {
                    writeln!(f, "    {}", AffInstr(instr))?;
                }
                match b.fin {
                    Fin::Saut(c) => writeln!(f, "    saut b{}", c.0)?,
                    Fin::Si { cond, alors, sinon } => writeln!(f, "    si v{} b{} sinon b{}", cond.0, alors.0, sinon.0)?,
                    Fin::Rendre(Some(l)) => writeln!(f, "    rendre v{}", l.0)?,
                    Fin::Rendre(None) => writeln!(f, "    rendre")?,
                    Fin::Inaccessible => writeln!(f, "    inaccessible")?,
                }
            }
        }
        Ok(())
    }
}

/// Affichage d'une instruction, comme dans `fari compiler --ir`.
pub struct AffInstr<'a>(pub &'a Instr);

impl fmt::Display for AffInstr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = |l: &Local| format!("v{}", l.0);
        let e = |s: &SiEchec| match s.vers {
            Some(b) => format!(" [ligne {} → b{}]", s.ligne, b.0),
            None => format!(" [ligne {}]", s.ligne),
        };
        match self.0 {
            Instr::Constante { dst, val } => write!(f, "{} = {val:?}", v(dst)),
            Instr::GrandLitteral { dst, texte } => write!(f, "{} = grand t{}", v(dst), texte.0),
            Instr::Copier { dst, src } => write!(f, "{} = {}", v(dst), v(src)),
            Instr::Emballer { dst, src } => write!(f, "{} = emballer {}", v(dst), v(src)),
            Instr::Deballer { dst, src, attendu, lieu, echec } => write!(f, "{} = déballer {} {attendu:?} {lieu:?}{}", v(dst), v(src), e(echec)),
            Instr::Verifier { src, attendu, lieu, echec } => write!(f, "vérifier {} {attendu:?} {lieu:?}{}", v(src), e(echec)),
            Instr::NaitreListe { src, contexte, echec } => match contexte {
                ContexteListe::Connu { type_conteneur, lieu } => write!(f, "naître {} type#{type_conteneur} {lieu:?}{}", v(src), e(echec)),
                ContexteListe::Argument { fonction, indice } => {
                    write!(f, "naître {} argument#{indice} de {}{}", v(src), v(fonction), e(echec))
                }
            },
            Instr::EntierVersReel { dst, src } => write!(f, "{} = reel {}", v(dst), v(src)),
            Instr::OpEntier { dst, op, a, b, echec } => write!(f, "{} = {op:?}.e {} {}{}", v(dst), v(a), v(b), e(echec)),
            Instr::NegEntier { dst, src, echec } => write!(f, "{} = -.e {}{}", v(dst), v(src), e(echec)),
            Instr::DivEntiers { dst, a, b, echec } => write!(f, "{} = {} /.e {}{}", v(dst), v(a), v(b), e(echec)),
            Instr::OpReel { dst, op, a, b, echec } => write!(f, "{} = {op:?}.r {} {}{}", v(dst), v(a), v(b), e(echec)),
            Instr::NegReel { dst, src } => write!(f, "{} = -.r {}", v(dst), v(src)),
            Instr::Comparer { dst, op, a, b } => write!(f, "{} = {op:?} {} {}", v(dst), v(a), v(b)),
            Instr::Non { dst, src } => write!(f, "{} = non {}", v(dst), v(src)),
            Instr::Verite { dst, src } => write!(f, "{} = vérité {}", v(dst), v(src)),
            Instr::OpDyn { dst, op, a, b, echec } => write!(f, "{} = {op:?}.dyn {} {}{}", v(dst), v(a), v(b), e(echec)),
            Instr::ComparerDyn { dst, op, a, b, echec } => write!(f, "{} = {op:?}.dyn {} {}{}", v(dst), v(a), v(b), e(echec)),
            Instr::NegDyn { dst, src, echec } => write!(f, "{} = -.dyn {}{}", v(dst), v(src), e(echec)),
            Instr::EnTexte { dst, src } => write!(f, "{} = texte {}", v(dst), v(src)),
            Instr::Afficher { src, echec } => write!(f, "afficher {}{}", v(src), e(echec)),
            Instr::Appel { dst, fonction, args, echec } => {
                let args: Vec<String> = args.iter().map(v).collect();
                match dst {
                    Some(d) => write!(f, "{} = f{}({}){}", v(d), fonction.0, args.join(", "), e(echec)),
                    None => write!(f, "f{}({}){}", fonction.0, args.join(", "), e(echec)),
                }
            }
            Instr::LireGlobale { dst, globale } => write!(f, "{} = g{globale}", v(dst)),
            Instr::EcrireGlobale { globale, src } => write!(f, "g{globale} = {}", v(src)),
            Instr::Lever { erreur, echec } => write!(f, "lever {erreur:?}{}", e(echec)),
            Instr::LeverValeur { src, echec } => write!(f, "lever {}{}", v(src), e(echec)),
            Instr::PrendreErreur { dst } => write!(f, "{} = prendre l'erreur", v(dst)),
            Instr::MettreDeCote { dst } => write!(f, "{} = mettre l'erreur de côté", v(dst)),
            Instr::Remettre { src, echec } => write!(f, "remettre l'erreur {}{}", v(src), e(echec)),
            Instr::Oublier { src } => write!(f, "oublier l'erreur {}", v(src)),
            Instr::Echouer { echec } => write!(f, "échouer{}", e(echec)),
            Instr::AjouterVerifie { dst, deborde, a, b } => write!(f, "{}, {} = {} +? {}", v(dst), v(deborde), v(a), v(b)),
            Instr::BorneDe { dst, src, borne, stricte, echec } => {
                write!(f, "{} = borne {borne:?}{} {}{}", v(dst), if *stricte { " stricte" } else { "" }, v(src), e(echec))
            }
            Instr::Liste { dst, elements } => {
                let el: Vec<String> = elements.iter().map(v).collect();
                write!(f, "{} = [{}]", v(dst), el.join(", "))
            }
            Instr::Indexer { dst, objet, index, echec } => write!(f, "{} = {}[{}]{}", v(dst), v(objet), v(index), e(echec)),
            Instr::IndexerEcrire { texte, objet, index, valeur, echec } => {
                write!(f, "{} = {}[{}] <- {}{}", v(texte), v(objet), v(index), v(valeur), e(echec))
            }
            Instr::Tranche { dst, objet, debut, fin, pas, echec } => {
                write!(f, "{} = {}[{}..{} pas {}]{}", v(dst), v(objet), v(debut), v(fin), v(pas), e(echec))
            }
            Instr::TrancheEcrire { texte, objet, debut, fin, pas, elements, echec } => {
                write!(f, "{} = {}[{}..{} pas {}] <- {}{}", v(texte), v(objet), v(debut), v(fin), v(pas), v(elements), e(echec))
            }
            Instr::Elements { dst, src, genre, echec } => write!(f, "{} = éléments.{genre:?} {}{}", v(dst), v(src), e(echec)),
            Instr::Longueur { dst, liste } => write!(f, "{} = longueur {}", v(dst), v(liste)),
            Instr::Element { dst, liste, indice } => write!(f, "{} = {}[{}]", v(dst), v(liste), v(indice)),
            Instr::Ajouter { liste, valeur } => write!(f, "{}.ajouter({})", v(liste), v(valeur)),
            Instr::MarquerListe { src, profonde } => write!(f, "marquer {}{}", v(src), if *profonde { " profonde" } else { "" }),
            Instr::EffacerMarques { src } => write!(f, "effacer {}", v(src)),
            Instr::ControlerMarques { valeurs, ligne } => {
                let vs: Vec<String> = valeurs.iter().map(&v).collect();
                write!(f, "contrôler [{}] ligne {ligne}", vs.join(", "))
            }
            Instr::Predefinie { dst, fonction, args, ligne, echec } => {
                let a: Vec<String> = args.iter().map(v).collect();
                write!(f, "{} = prédéfinie#{fonction}({}) ligne {ligne}{}", v(dst), a.join(", "), e(echec))
            }
            Instr::Dict { dst, paires } => {
                let p: Vec<String> = paires.iter().map(|(k, x)| format!("{}: {}", v(k), v(x))).collect();
                write!(f, "{} = {{{}}}", v(dst), p.join(", "))
            }
            Instr::DictNoterCle { dict, cle } => write!(f, "noter {}[{}]", v(dict), v(cle)),
            Instr::DictPoser { dict, cle, valeur } => write!(f, "{}[{}] <- {}", v(dict), v(cle), v(valeur)),
            Instr::Methode { dst, objet, nom, args, ligne, echec } => {
                let args: Vec<String> = args.iter().map(v).collect();
                write!(f, "{} = {}.t{}({}) ligne {ligne}{}", v(dst), v(objet), nom.0, args.join(", "), e(echec))
            }
            Instr::EstNul { dst, src } => write!(f, "{} = est_nul {}", v(dst), v(src)),
            Instr::Contient { dst, element, collection, nier, echec } => {
                let op = if *nier { "non in" } else { "in" };
                write!(f, "{} = {} {op} {}{}", v(dst), v(element), v(collection), e(echec))
            }
            Instr::Fermeture { dst, porte, nom, nb_params, captures, listes } => {
                let c: Vec<String> = captures.iter().map(v).collect();
                write!(f, "{} = fermeture f{} t{} ({nb_params} param.) [{}]", v(dst), porte.0, nom.0, c.join(", "))?;
                match listes {
                    Some(l) => write!(f, " listes t{}", l.0),
                    None => Ok(()),
                }
            }
            Instr::Capture { dst, fonction, indice } => write!(f, "{} = copie#{indice} de {}", v(dst), v(fonction)),
            Instr::ListeNeuve { dst, elements } => {
                let el: Vec<String> = elements.iter().map(v).collect();
                write!(f, "{} = liste [{}]", v(dst), el.join(", "))
            }
            Instr::LongueurListe { dst, liste } => write!(f, "{} = longueur.l {}", v(dst), v(liste)),
            Instr::LireListe { dst, liste, indice, echec } => write!(f, "{} = {}[{}].l{}", v(dst), v(liste), v(indice), e(echec)),
            Instr::ElementListe { dst, liste, position } => write!(f, "{} = {}[#{}].l", v(dst), v(liste), v(position)),
            Instr::EcrireListe { liste, indice, valeur, echec } => {
                write!(f, "{}[{}].l <- {}{}", v(liste), v(indice), v(valeur), e(echec))
            }
            Instr::AjouterListe { liste, valeur } => write!(f, "{}.ajouter.l({})", v(liste), v(valeur)),
            Instr::InsererListe { liste, indice, valeur } => write!(f, "{}.inserer.l({}, {})", v(liste), v(indice), v(valeur)),
            Instr::RetirerListe { dst, liste, indice, echec } => {
                let i = indice.as_ref().map_or(String::new(), v);
                write!(f, "{} = {}.pop.l({}){}", v(dst), v(liste), i, e(echec))
            }
            Instr::ViderListe { liste } => write!(f, "{}.vider.l()", v(liste)),
            Instr::TrierListe { liste } => write!(f, "{}.trier.l()", v(liste)),
            Instr::CopierListe { dst, liste } => write!(f, "{} = copie.l {}", v(dst), v(liste)),
            Instr::CopieProfondeListe { dst, liste } => write!(f, "{} = copie_profonde.l {}", v(dst), v(liste)),
            Instr::ConcatenerListes { dst, a, b } => write!(f, "{} = {} +.l {}", v(dst), v(a), v(b)),
            Instr::RepeterListe { dst, liste, fois } => write!(f, "{} = {} *.l {}", v(dst), v(liste), v(fois)),
            Instr::TrancheListe { dst, liste, debut, fin, pas } => {
                let b = |x: &Option<Local>| x.as_ref().map_or(String::new(), v);
                write!(f, "{} = {}[{}..{} pas {}].l", v(dst), v(liste), b(debut), b(fin), v(pas))
            }
            Instr::ContientListe { dst, liste, valeur } => write!(f, "{} = {} in.l {}", v(dst), v(valeur), v(liste)),
            Instr::ListesEgales { dst, a, b } => write!(f, "{} = {} =.l {}", v(dst), v(a), v(b)),
            Instr::ListeEnTexte { dst, liste } => write!(f, "{} = texte.l {}", v(dst), v(liste)),
            Instr::DictNeuf { dst, paires } => {
                let p: Vec<String> = paires.iter().map(|(k, x)| format!("{}: {}", v(k), v(x))).collect();
                write!(f, "{} = dict.d {{{}}}", v(dst), p.join(", "))
            }
            Instr::LongueurDict { dst, dict } => write!(f, "{} = longueur.d {}", v(dst), v(dict)),
            Instr::LireDict { dst, dict, cle, echec } => write!(f, "{} = {}[{}].d{}", v(dst), v(dict), v(cle), e(echec)),
            Instr::PoserDict { dict, cle, valeur } => write!(f, "{}[{}].d <- {}", v(dict), v(cle), v(valeur)),
            Instr::ContientDict { dst, dict, cle } => write!(f, "{} = {} in.d {}", v(dst), v(cle), v(dict)),
            Instr::ObtenirDict { dst, dict, cle, defaut } => {
                write!(f, "{} = {}.obtenir.d({}, {})", v(dst), v(dict), v(cle), v(defaut))
            }
            Instr::RetirerDict { dict, cle } => write!(f, "{}.retirer.d({})", v(dict), v(cle)),
            Instr::ViderDict { dict } => write!(f, "{}.vider.d()", v(dict)),
            Instr::CopierDict { dst, dict } => write!(f, "{} = copie.d {}", v(dst), v(dict)),
            Instr::CopieProfondeDict { dst, dict } => write!(f, "{} = copie_profonde.d {}", v(dst), v(dict)),
            Instr::MettreAJourDict { dict, autre } => write!(f, "{}.mettre_a_jour.d({})", v(dict), v(autre)),
            Instr::DictsEgaux { dst, a, b } => write!(f, "{} = {} =.d {}", v(dst), v(a), v(b)),
            Instr::DictEnTexte { dst, dict } => write!(f, "{} = texte.d {}", v(dst), v(dict)),
            Instr::ClesDict { dst, dict } => write!(f, "{} = clés.d {}", v(dst), v(dict)),
            Instr::ValeursDict { dst, dict } => write!(f, "{} = valeurs.d {}", v(dst), v(dict)),
            Instr::AppelValeur { dst, fonction, args, ligne, echec } => {
                let a: Vec<String> = args.iter().map(v).collect();
                write!(f, "{} = {}({}) ligne {ligne}{}", v(dst), v(fonction), a.join(", "), e(echec))
            }
            Instr::NoterLigne { ligne } => write!(f, "noter la ligne {}", v(ligne)),
            Instr::LireArgument { dst, adresse, indice } => write!(f, "{} = argument#{indice} de {}", v(dst), v(adresse)),
            Instr::EcrireResultat { adresse, src } => write!(f, "*{} = {}", v(adresse), v(src)),
            Instr::Ecrire { morceaux, echec } => {
                let m: Vec<String> = morceaux.iter().map(|m| match m {
                    Morceau::Texte(t) => format!("t{}", t.0),
                    Morceau::Valeur(l) => v(l),
                }).collect();
                write!(f, "écrire {}{}", m.join(" "), e(echec))
            }
            Instr::FonctionReelle { dst, f: g, src } => write!(f, "{} = {g:?}({})", v(dst), v(src)),
            Instr::FonctionEntiere { dst, f: g, src } => write!(f, "{} = {g:?}({})", v(dst), v(src)),
            Instr::ReelVersEntier { dst, src } => write!(f, "{} = entier({})", v(dst), v(src)),
            Instr::LeverAvecValeur { avant, valeur, apres, sans_decimale, echec } => {
                let s = if *sans_decimale { " sans décimale" } else { "" };
                write!(f, "lever t{} {}{s} t{}{}", avant.0, v(valeur), apres.0, e(echec))
            }
            Instr::TexteConstant { dst, texte } => write!(f, "{} = texte t{}", v(dst), texte.0),
            Instr::Concatener { dst, a, b } => write!(f, "{} = {} +.t {}", v(dst), v(a), v(b)),
            Instr::Repeter { dst, texte, fois } => write!(f, "{} = {} *.t {}", v(dst), v(texte), v(fois)),
            Instr::LongueurTexte { dst, texte } => write!(f, "{} = longueur.t {}", v(dst), v(texte)),
            Instr::VersTexte { dst, src } => write!(f, "{} = en_texte {}", v(dst), v(src)),
            Instr::IndexTexte { dst, texte, indice, echec } => write!(f, "{} = {}[{}].t{}", v(dst), v(texte), v(indice), e(echec)),
            Instr::TrancheTexte { dst, texte, debut, fin, pas } => {
                let borne = |b: &Option<Local>| b.map(|l| v(&l)).unwrap_or_default();
                write!(f, "{} = {}[{}..{} pas {}].t", v(dst), v(texte), borne(debut), borne(fin), v(pas))
            }
            Instr::ContientTexte { dst, texte, motif } => write!(f, "{} = {} in.t {}", v(dst), v(motif), v(texte)),
            Instr::OctetsTexte { dst, texte } => write!(f, "{} = octets.t {}", v(dst), v(texte)),
            Instr::CaractereA { dst, suite, texte, position } => write!(f, "{}, {} = caractère.t {} @ {}", v(dst), v(suite), v(texte), v(position)),
            Instr::RemplacerCaractere { dst, texte, indice, valeur, echec } => {
                write!(f, "{} = {}[{}] <- {}.t{}", v(dst), v(texte), v(indice), v(valeur), e(echec))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module_simple() -> Module {
        let mut m = Module::default();
        m.fichier = m.texte("essai.fari");
        let mut f = Fonction::nouvelle("principal", &[], None);
        let a = f.local(Type::Entier);
        let b = f.local(Type::Entier);
        let c = f.local(Type::Entier);
        let d = f.local(Type::Dyn);
        f.blocs[0].instrs = vec![
            Instr::Constante { dst: a, val: Constante::Entier(2) },
            Instr::Constante { dst: b, val: Constante::Entier(3) },
            Instr::OpEntier { dst: c, op: OpEntier::Multiplier, a, b, echec: SiEchec::remonter(1) },
            Instr::Emballer { dst: d, src: c },
            Instr::Afficher { src: d, echec: SiEchec::remonter(1) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        m
    }

    #[test]
    fn module_valide() {
        let m = module_simple();
        verifier(&m).unwrap();
        let texte = m.to_string();
        assert!(texte.contains("Multiplier.e v0 v1 [ligne 1]"), "{texte}");
    }

    #[test]
    fn types_verifies() {
        let mut m = module_simple();
        m.fonctions[0].blocs[0].instrs.push(Instr::Afficher { src: Local(0), echec: SiEchec::remonter(2) });
        let e = verifier(&m).unwrap_err();
        assert!(e.contains("afficher"), "{e}");
        let mut m = module_simple();
        m.fonctions[0].blocs[0].fin = Fin::Saut(Bloc(7));
        assert!(verifier(&m).unwrap_err().contains("bloc 7"));
    }

    #[test]
    fn module_autonome() {
        let mut m = module_simple();
        assert!(autonome(&m).unwrap_err().contains("v3 Dyn"));
        let f = &mut m.fonctions[0];
        let mot = m.textes.len() as u32;
        f.locaux[3] = Type::Bool;
        f.blocs[0].instrs.truncate(3);
        f.blocs[0].instrs.push(Instr::Ecrire {
            morceaux: vec![Morceau::Texte(Texte(mot)), Morceau::Valeur(Local(2))],
            echec: SiEchec::remonter(1),
        });
        m.textes.push("résultat :".into());
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        assert!(m.to_string().contains("écrire t1 v2 [ligne 1]"), "{m}");
    }

    #[test]
    fn textes_sans_runtime() {
        let mut m = Module::default();
        m.fichier = m.texte("essai.fari");
        let ab = m.texte("ab");
        let mut f = Fonction::nouvelle("principal", &[], None);
        let (a, b, n, k, c) = (f.local(Type::Texte), f.local(Type::Texte), f.local(Type::Entier), f.local(Type::Entier), f.local(Type::Bool));
        f.blocs[0].instrs = vec![
            Instr::TexteConstant { dst: a, texte: ab },
            Instr::Constante { dst: n, val: Constante::Entier(3) },
            Instr::Repeter { dst: b, texte: a, fois: n },
            Instr::Concatener { dst: b, a: b, b: a },
            Instr::LongueurTexte { dst: k, texte: b },
            Instr::Comparer { dst: c, op: Cmp::Inferieur, a, b },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(b), Morceau::Valeur(k), Morceau::Valeur(c)], echec: SiEchec::remonter(1) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        let texte = m.to_string();
        assert!(texte.contains("v1 = v0 *.t v2") && texte.contains("v1 = v1 +.t v0") && texte.contains("v3 = longueur.t v1"), "{texte}");
        // Une longueur de texte n'est pas un texte.
        m.fonctions[0].blocs[0].instrs.push(Instr::LongueurTexte { dst: a, texte: b });
        assert!(verifier(&m).unwrap_err().contains("longueur"));
        // Un entier, un réel ou un booléen se met en texte ; pas un texte.
        m.fonctions[0].blocs[0].instrs.pop();
        let r = m.fonctions[0].local(Type::Reel);
        m.fonctions[0].blocs[0].instrs.extend([
            Instr::Constante { dst: r, val: Constante::Reel(2.5) },
            Instr::VersTexte { dst: a, src: k },
            Instr::VersTexte { dst: a, src: r },
            Instr::VersTexte { dst: b, src: c },
        ]);
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        assert!(m.to_string().contains("v0 = en_texte v5"), "{m}");
        m.fonctions[0].blocs[0].instrs.push(Instr::VersTexte { dst: a, src: b });
        assert!(verifier(&m).unwrap_err().contains("mise en texte"));
        // Index, tranche, in, parcours et remplacement d'un caractère.
        m.fonctions[0].blocs[0].instrs.pop();
        let (p, q) = (m.fonctions[0].local(Type::Entier), m.fonctions[0].local(Type::Entier));
        m.fonctions[0].blocs[0].instrs.extend([
            Instr::IndexTexte { dst: a, texte: b, indice: n, echec: SiEchec::remonter(2) },
            Instr::TrancheTexte { dst: a, texte: b, debut: Some(n), fin: None, pas: k },
            Instr::ContientTexte { dst: c, texte: b, motif: a },
            Instr::OctetsTexte { dst: p, texte: b },
            Instr::CaractereA { dst: a, suite: q, texte: b, position: p },
            Instr::RemplacerCaractere { dst: b, texte: b, indice: n, valeur: a, echec: SiEchec::remonter(3) },
        ]);
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        let texte = m.to_string();
        assert!(texte.contains("v0 = v1[v2.. pas v3].t"), "{texte}");
        assert!(texte.contains("v4 = v0 in.t v1") && texte.contains("caractère.t v1 @ v6"), "{texte}");
        // Une tranche a des bornes entières.
        m.fonctions[0].blocs[0].instrs.push(Instr::TrancheTexte { dst: a, texte: b, debut: Some(r), fin: None, pas: k });
        assert!(verifier(&m).unwrap_err().contains("tranche"));
    }

    #[test]
    fn listes_sans_runtime() {
        let mut m = Module::default();
        m.fichier = m.texte("essai.fari");
        let ab = m.texte("ab");
        let mut f = Fonction::nouvelle("principal", &[], None);
        let le = Type::Liste(Element::Entier);
        let (l, k, n, x, t, lt, s, c, r) = (f.local(le), f.local(le), f.local(Type::Entier), f.local(Type::Entier),
            f.local(Type::Texte), f.local(Type::Liste(Element::Texte)), f.local(Type::Texte), f.local(Type::Bool), f.local(Type::Reel));
        f.blocs[0].instrs = vec![
            Instr::Constante { dst: n, val: Constante::Entier(2) },
            Instr::ListeNeuve { dst: l, elements: vec![n, n] },
            Instr::LongueurListe { dst: x, liste: l },
            Instr::LireListe { dst: x, liste: l, indice: n, echec: SiEchec::remonter(1) },
            Instr::ElementListe { dst: x, liste: l, position: n },
            Instr::EcrireListe { liste: l, indice: n, valeur: x, echec: SiEchec::remonter(2) },
            Instr::AjouterListe { liste: l, valeur: x },
            Instr::InsererListe { liste: l, indice: n, valeur: x },
            Instr::RetirerListe { dst: x, liste: l, indice: None, echec: SiEchec::remonter(3) },
            Instr::RetirerListe { dst: x, liste: l, indice: Some(n), echec: SiEchec::remonter(3) },
            Instr::CopierListe { dst: k, liste: l },
            Instr::ConcatenerListes { dst: k, a: l, b: k },
            Instr::RepeterListe { dst: k, liste: l, fois: n },
            Instr::TrancheListe { dst: k, liste: l, debut: Some(n), fin: None, pas: n },
            Instr::ViderListe { liste: k },
            Instr::Constante { dst: r, val: Constante::Reel(2.0) },
            Instr::ContientListe { dst: c, liste: l, valeur: r },
            Instr::ListesEgales { dst: c, a: l, b: lt },
            Instr::TexteConstant { dst: t, texte: ab },
            Instr::ListeNeuve { dst: lt, elements: vec![t] },
            Instr::ListeEnTexte { dst: s, liste: lt },
            Instr::Ecrire { morceaux: vec![Morceau::Valeur(s), Morceau::Valeur(c)], echec: SiEchec::remonter(4) },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        let texte = m.to_string();
        assert!(texte.contains("v0 = liste [v2, v2]") && texte.contains("v1 = v0 +.l v1") && texte.contains("v7 = v8 in.l v0"), "{texte}");
        assert!(texte.contains("v1 = v0[v2.. pas v2].l") && texte.contains("v3 = v0.pop.l()") && texte.contains("v6 = texte.l v5"), "{texte}");
        assert!(Type::Liste(Element::Texte).compte() && Type::Texte.compte() && !Type::Entier.compte());
        let refus = |i: Instr, quoi: &str| {
            let mut m = m.clone();
            m.fonctions[0].blocs[0].instrs.push(i);
            let e = verifier(&m).unwrap_err();
            assert!(e.contains(quoi), "{e}");
        };
        // Un élément du type de la liste ; deux listes du même type pour
        // « + » ; une liste ne s'écrit pas directement.
        refus(Instr::AjouterListe { liste: l, valeur: t }, "ajouter");
        refus(Instr::ListeNeuve { dst: l, elements: vec![r] }, "élément");
        refus(Instr::ConcatenerListes { dst: k, a: l, b: lt }, "concaténer");
        refus(Instr::LireListe { dst: t, liste: l, indice: n, echec: SiEchec::remonter(1) }, "lire");
        refus(Instr::LongueurListe { dst: x, liste: n }, "liste attendue");
        refus(Instr::Ecrire { morceaux: vec![Morceau::Valeur(l)], echec: SiEchec::remonter(1) }, "écrire");
    }

    /// Listes imbriquées : les codes de `TypeListe`, la profondeur, le type
    /// du bas ; au-delà de la profondeur 63, pas de type.
    #[test]
    fn listes_imbriquees() {
        let ligne = Element::de(Type::Liste(Element::Entier)).unwrap();
        assert_eq!(ligne, Element::Liste(Ligne::de_code(1).unwrap()));
        assert_eq!(ligne.type_(), Type::Liste(Element::Entier));
        assert_eq!((ligne.profondeur(), ligne.base(), ligne.code_liste()), (1, Element::Entier, Some(5)));
        let cube = Element::de(Type::Liste(Element::de(Type::Liste(Element::Texte)).unwrap())).unwrap();
        assert_eq!((cube.profondeur(), cube.base(), cube.code_liste()), (2, Element::Texte, Some(12)));
        assert!(cube.compte() && ligne.compte() && Element::Texte.compte() && !Element::Reel.compte());
        // Profondeur 63 (code 252) : la plus grande.
        let mut e = Element::Bool;
        for _ in 0..62 {
            e = Element::de(Type::Liste(e)).unwrap();
        }
        assert_eq!((e.profondeur(), e.code_liste()), (62, Some(251)));
        assert_eq!(Element::de(Type::Liste(e)).map(Element::profondeur), Some(63));
        assert_eq!(Element::de(Type::Liste(Element::de(Type::Liste(e)).unwrap())), None);
        assert_eq!((Ligne::de_code(0), Ligne::de_code(253)), (None, None));
        // Une matrice : ses lignes lues, écrites, ajoutées ; sa copie
        // profonde du même type.
        let mut m = Module::default();
        m.fichier = m.texte("essai.fari");
        let mut f = Fonction::nouvelle("principal", &[], None);
        let lignes = Type::Liste(ligne);
        let (mat, r, i, autre) = (f.local(lignes), f.local(Type::Liste(Element::Entier)), f.local(Type::Entier), f.local(Type::Liste(Element::Reel)));
        let dedans = f.local(Type::Bool);
        f.blocs[0].instrs = vec![
            Instr::ListeNeuve { dst: r, elements: vec![] },
            Instr::ListeNeuve { dst: mat, elements: vec![r, r] },
            Instr::Constante { dst: i, val: Constante::Entier(1) },
            Instr::LireListe { dst: r, liste: mat, indice: i, echec: SiEchec::remonter(1) },
            Instr::EcrireListe { liste: mat, indice: i, valeur: r, echec: SiEchec::remonter(1) },
            Instr::AjouterListe { liste: mat, valeur: r },
            Instr::CopieProfondeListe { dst: mat, liste: mat },
            Instr::TrierListe { liste: mat },
            Instr::ContientListe { dst: dedans, liste: mat, valeur: r },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        assert!(m.to_string().contains("copie_profonde.l") && m.to_string().contains(".trier.l()"), "{m}");
        let refus = |i: Instr, quoi: &str| {
            let mut m = m.clone();
            m.fonctions[0].blocs[0].instrs.push(i);
            let e = verifier(&m).unwrap_err();
            assert!(e.contains(quoi), "{e}");
        };
        refus(Instr::AjouterListe { liste: mat, valeur: autre }, "ajouter");
        refus(Instr::CopieProfondeListe { dst: r, liste: mat }, "copie profonde");
        refus(Instr::TrierListe { liste: i }, "trier");
        refus(Instr::Ecrire { morceaux: vec![Morceau::Valeur(r)], echec: SiEchec::remonter(1) }, "écrire");
    }

    #[test]
    fn dicts_sans_runtime() {
        let mut m = Module::default();
        m.fichier = m.texte("essai.fari");
        let ab = m.texte("ab");
        let mut f = Fonction::nouvelle("principal", &[], None);
        let ligne = Element::de(Type::Liste(Element::Entier)).unwrap();
        let (de, dl) = (Type::Dict(Element::Entier), Type::Dict(ligne));
        let (d, a, n, k, l, c) = (f.local(de), f.local(de), f.local(Type::Entier), f.local(Type::Texte), f.local(dl), f.local(Type::Bool));
        let (li, cles, vals, lignes, r) = (f.local(Type::Liste(Element::Entier)), f.local(Type::Liste(Element::Texte)),
            f.local(Type::Liste(Element::Entier)), f.local(Type::Liste(ligne)), f.local(Type::Reel));
        f.blocs[0].instrs = vec![
            Instr::Constante { dst: n, val: Constante::Entier(2) },
            Instr::Constante { dst: r, val: Constante::Reel(2.0) },
            Instr::TexteConstant { dst: k, texte: ab },
            Instr::DictNeuf { dst: d, paires: vec![(k, n), (k, n)] },
            Instr::DictNeuf { dst: a, paires: vec![] },
            Instr::LongueurDict { dst: n, dict: d },
            Instr::LireDict { dst: n, dict: d, cle: k, echec: SiEchec::remonter(1) },
            Instr::PoserDict { dict: a, cle: k, valeur: n },
            Instr::ContientDict { dst: c, dict: d, cle: k },
            Instr::ObtenirDict { dst: n, dict: d, cle: k, defaut: n },
            Instr::RetirerDict { dict: d, cle: k },
            Instr::CopierDict { dst: a, dict: d },
            Instr::MettreAJourDict { dict: d, autre: a },
            Instr::DictsEgaux { dst: c, a: d, b: l },
            Instr::DictEnTexte { dst: k, dict: d },
            Instr::ClesDict { dst: cles, dict: d },
            Instr::ValeursDict { dst: vals, dict: d },
            Instr::ListeNeuve { dst: li, elements: vec![] },
            Instr::DictNeuf { dst: l, paires: vec![(k, li)] },
            Instr::LireDict { dst: li, dict: l, cle: k, echec: SiEchec::remonter(2) },
            Instr::ValeursDict { dst: lignes, dict: l },
            Instr::CopieProfondeDict { dst: l, dict: l },
            Instr::ViderDict { dict: l },
        ];
        f.blocs[0].fin = Fin::Rendre(None);
        m.principale = m.ajouter(f);
        verifier(&m).unwrap();
        autonome(&m).unwrap();
        let texte = m.to_string();
        for attendu in ["v0 = dict.d {v3: v2, v3: v2}", "v2 = v0[v3].d", "v1[v3].d <- v2", "v5 = v3 in.d v0", "v2 = v0.obtenir.d(v3, v2)",
            "v0.retirer.d(v3)", "v0.mettre_a_jour.d(v1)", "v5 = v0 =.d v4", "v7 = clés.d v0", "v9 = valeurs.d v4", "v4 = copie_profonde.d v4", "v4.vider.d()"]
        {
            assert!(texte.contains(attendu), "{attendu} : {texte}");
        }
        assert!(de.compte() && dl.compte());
        // Aucun autre conteneur ne contient de dictionnaire.
        assert_eq!(Element::de(de), None);
        assert!(Instr::LireDict { dst: n, dict: d, cle: k, echec: SiEchec::remonter(7) }.echec().is_some());
        assert_eq!(Instr::PoserDict { dict: d, cle: k, valeur: n }.destination(), None);
        let refus = |i: Instr, quoi: &str| {
            let mut m = m.clone();
            m.fonctions[0].blocs[0].instrs.push(i);
            let e = verifier(&m).unwrap_err();
            assert!(e.contains(quoi), "{e}");
        };
        // Une clé est un texte, une valeur du type de ses valeurs ; deux
        // dictionnaires du même type pour mettre à jour ; un dictionnaire
        // ne s'écrit pas directement.
        refus(Instr::PoserDict { dict: d, cle: n, valeur: n }, "poser");
        refus(Instr::PoserDict { dict: d, cle: k, valeur: r }, "poser");
        refus(Instr::DictNeuf { dst: d, paires: vec![(k, r)] }, "valeur");
        refus(Instr::DictNeuf { dst: d, paires: vec![(n, n)] }, "clé");
        refus(Instr::ObtenirDict { dst: n, dict: d, cle: k, defaut: r }, "obtenir");
        refus(Instr::LireDict { dst: k, dict: d, cle: k, echec: SiEchec::remonter(1) }, "lire");
        refus(Instr::MettreAJourDict { dict: d, autre: l }, "mettre à jour");
        refus(Instr::ClesDict { dst: vals, dict: d }, "clés");
        refus(Instr::ValeursDict { dst: vals, dict: l }, "valeurs");
        refus(Instr::LongueurDict { dst: n, dict: cles }, "dictionnaire attendu");
        refus(Instr::Ecrire { morceaux: vec![Morceau::Valeur(d)], echec: SiEchec::remonter(1) }, "écrire");
    }

    #[test]
    fn textes_partages() {
        let mut m = Module::default();
        let a = m.texte("x");
        let b = m.texte("y");
        assert_eq!(m.texte("x"), a);
        assert_ne!(a, b);
    }
}
