//! Contrat binaire entre le code que produit `fari compiler` et la runtime
//! (`fari-runtime`) à laquelle il est lié.
//!
//! - Une valeur dynamique tient en deux mots de 64 bits ([`Valeur`]) : une
//!   étiquette et une charge (entier, bits d'un réel, booléen, ou adresse
//!   d'un objet de la runtime).
//! - Toute fonction générée reçoit en premier argument l'adresse du
//!   [`Contexte`] : table des services de la runtime, erreur en cours,
//!   variables globales.
//! - Le code généré appelle la runtime à travers la table des services : il
//!   ne connaît aucune adresse de la runtime. C'est ce qui permet de l'insérer
//!   dans un socle déjà compilé (la runtime précompilée, voir [`InfoSocle`])
//!   sans éditeur de liens.
//!
//! Un programme qui n'utilise que des valeurs typées (entiers, réels,
//! booléens) n'a presque pas besoin de ce contrat : c'est la porte du futur
//! « niveau 4 », sans runtime du tout.

#![no_std]

// Le contrat suppose des mots de 64 bits (x86_64, aarch64, riscv64).
const _: () = assert!(core::mem::size_of::<usize>() == 8);

/// Version du contrat : un socle ne reçoit que du code produit pour la même.
/// (2 : les valeurs rendues passent par une adresse, voir [`Genre`] ;
/// 3 : les listes ; 4 : `assaier`, erreurs avec suggestion, fonctions
/// comme valeurs ; 5 : listes typées, `liste[entier]`… ; 6 : listes
/// typées imbriquées, `liste[liste[entier]]`… ; 7 : dictionnaires typés,
/// `dict[texte, entier]`…, et `de i: entier`)
pub const VERSION: u32 = 7;

// ─── Valeurs ──────────────────────────────────────────────────────────────

/// Valeur dynamique : 16 octets, passée en deux mots (étiquette, charge).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Valeur {
    pub etiquette: u64,
    pub charge: u64,
}

/// Étiquettes des valeurs. À partir de [`etiquette::PREMIER_OBJET`], la charge
/// est l'adresse d'un objet compté par références.
pub mod etiquette {
    pub const NUL: u64 = 0;
    /// Charge 0 ou 1.
    pub const BOOL: u64 = 1;
    /// Charge : l'entier (i64).
    pub const ENTIER: u64 = 2;
    /// Charge : les bits du réel (f64).
    pub const REEL: u64 = 3;
    /// Charge : adresse d'un [`super::EnTeteTexte`].
    pub const TEXTE: u64 = 4;
    /// Charge : adresse d'un entier sans limite (disposition propre à la runtime).
    pub const GRAND: u64 = 5;
    /// Charge : adresse d'une liste (disposition propre à la runtime).
    pub const LISTE: u64 = 6;
    /// Charge : adresse d'un dictionnaire (disposition propre à la runtime).
    pub const DICT: u64 = 7;
    /// Charge : adresse d'une fonction (sa [`super::Porte`], son nom, ses
    /// copies des variables ; disposition propre à la runtime).
    pub const FONCTION: u64 = 8;
    pub const PREMIER_OBJET: u64 = TEXTE;
    // Les objets (comptés par références) viennent après les valeurs simples.
    const _: () = assert!(
        LISTE >= PREMIER_OBJET && GRAND >= PREMIER_OBJET && DICT >= PREMIER_OBJET && FONCTION >= PREMIER_OBJET
    );
}

/// Porte d'entrée d'une fonction employée comme valeur : le code généré en
/// produit une par fonction, et la runtime l'appelle pour un appel indirect
/// (`f(x)` où `f` est une variable, `filtrer(l, f)`…). Paramètres : le
/// contexte, la fonction (étiquette, charge), l'adresse des arguments
/// ([`Valeur`] consécutives, empruntées), leur nombre (au plus celui des
/// paramètres : la runtime a vérifié), la ligne de l'appel (notée sur les
/// erreurs de la porte elle-même : paramètre manquant, de mauvais type ;
/// 0 : aucune), l'adresse où écrire le résultat. En cas d'échec, l'erreur
/// est dans [`Contexte::erreur`] et rien n'est écrit.
pub type Porte = unsafe extern "C" fn(*mut Contexte, u64, u64, *const Valeur, u64, u64, *mut Valeur);

/// En-tête d'un texte, suivi de ses `longueur` octets UTF-8. Les textes écrits
/// dans le programme sont des constantes du code généré, en lecture seule :
/// leur compte vaut [`IMMORTEL`] et la runtime n'y touche jamais.
#[repr(C)]
#[derive(Debug)]
pub struct EnTeteTexte {
    pub compte: usize,
    pub longueur: usize,
}

/// Bit de poids fort du compte de références : objet constant, jamais libéré.
pub const IMMORTEL: usize = 1 << (usize::BITS - 1);

/// Numéros de ligne (erreurs, appels) : la ligne dans ses `BITS_LIGNE` bits
/// de poids faible, au-dessus le numéro de son fichier (0 : le programme,
/// puis ses modules `querre`), parmi les noms que reçoit `Initialiser`,
/// séparés par U+0000.
pub const BITS_LIGNE: u32 = 22;

// ─── Contexte ─────────────────────────────────────────────────────────────

/// Premier argument de toute fonction générée.
#[repr(C)]
#[derive(Debug)]
pub struct Contexte {
    /// Table des services, dans l'ordre de [`Service`].
    pub services: *const usize,
    /// Erreur en cours (adresse d'un objet de la runtime), 0 s'il n'y en a pas.
    /// Le code généré la lit après chaque opération qui peut échouer.
    pub erreur: usize,
    /// Variables globales du programme ([`Valeur`] consécutives).
    pub globales: *mut Valeur,
}

/// Décalages des champs de [`Contexte`], pour le code généré.
pub const CONTEXTE_SERVICES: i32 = 0;
pub const CONTEXTE_ERREUR: i32 = 8;
pub const CONTEXTE_GLOBALES: i32 = 16;

// ─── Socle ────────────────────────────────────────────────────────────────

/// Signature qui ouvre [`InfoSocle`].
pub const MAGIQUE_SOCLE: [u8; 16] = *b"\0FARI-SOCLE-v1\0\0";

/// Section du socle qui contient [`InfoSocle`].
pub const SECTION_SOCLE: &str = ".fari_socle";

/// Ce que le socle (la runtime précompilée) expose à `fari compiler` : il y
/// écrit où se trouve le point d'entrée du programme inséré.
#[repr(C)]
#[derive(Debug)]
pub struct InfoSocle {
    pub magique: [u8; 16],
    pub version: u32,
    pub reserve: u32,
    /// Adresse du point d'entrée du programme, relative à cette structure ;
    /// 0 tant qu'aucun programme n'a été inséré. Le point d'entrée est une
    /// fonction `extern "C" fn(*mut Contexte)`.
    pub entree: i64,
}

/// Décalage du champ `entree` dans [`InfoSocle`].
pub const INFO_SOCLE_ENTREE: usize = 24;

// ─── Services ─────────────────────────────────────────────────────────────

/// Sorte d'un paramètre ou d'un résultat de service, pour le générateur de
/// code. Une [`Valeur`] compte pour deux mots (étiquette puis charge).
///
/// Un service qui rend une [`Valeur`] ne la rend pas comme une structure :
/// il reçoit en **premier paramètre** l'adresse de deux mots où l'écrire.
/// Les conventions d'appel des systèmes ne rendent pas une structure de
/// 16 octets de la même façon (registres sous Linux, adresse cachée sous
/// Windows) ; ainsi, tous les paramètres sont de simples mots partout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    /// Adresse du [`Contexte`].
    Contexte,
    /// Mot de 64 bits (entier, code, booléen 0/1, adresse).
    Mot,
    /// Valeur dynamique : deux mots.
    Valeur,
}

macro_rules! services {
    ($( $(#[$doc:meta])* $nom:ident ( $($p:ident),* ) -> ( $($r:ident),* ) ; )*) => {
        /// Services de la runtime, dans l'ordre de leur table.
        ///
        /// Conventions : les valeurs reçues sont empruntées (la runtime ne les
        /// libère pas), les valeurs rendues appartiennent à l'appelant. Un
        /// service qui échoue range l'erreur dans [`Contexte::erreur`].
        #[repr(u32)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Service { $( $(#[$doc])* $nom ),* }

        impl Service {
            pub const TOUS: &'static [Service] = &[ $( Service::$nom ),* ];

            pub fn parametres(self) -> &'static [Genre] {
                match self { $( Service::$nom => &[ $( Genre::$p ),* ] ),* }
            }

            pub fn resultats(self) -> &'static [Genre] {
                match self { $( Service::$nom => &[ $( Genre::$r ),* ] ),* }
            }

            pub fn nom(self) -> &'static str {
                match self { $( Service::$nom => stringify!($nom) ),* }
            }
        }
    };
}

services! {
    /// Ajoute une référence à un objet.
    Retenir(Valeur) -> ();
    /// Retire une référence ; libère l'objet à la dernière.
    Relacher(Valeur) -> ();
    /// `dist v` : écrit la valeur puis un saut de ligne. Échoue si la sortie
    /// est un tuyau fermé.
    Afficher(Contexte, Valeur) -> ();
    /// Texte affiché d'une valeur (`"{v}"`).
    EnTexte(Contexte, Valeur) -> (Valeur);
    /// Opération dynamique ([`operation`]) entre deux valeurs.
    Operation(Contexte, Mot, Valeur, Valeur) -> (Valeur);
    /// Comparaison dynamique ([`comparaison`]) : 0 ou 1.
    Comparer(Contexte, Mot, Valeur, Valeur) -> (Mot);
    /// `-v`.
    Oppose(Contexte, Valeur) -> (Valeur);
    /// Valeur de vérité : 0 ou 1.
    Verite(Valeur) -> (Mot);
    /// Entier sans limite écrit en décimal dans un texte constant.
    GrandLitteral(Contexte, Mot) -> (Valeur);
    /// Valeur dynamique vers une valeur typée ([`verification`]) : rend
    /// l'entier, les bits du réel ou le booléen. Arguments : code, noms
    /// (texte constant « nom1\0nom2 »), valeur.
    Deballer(Contexte, Mot, Mot, Valeur) -> (Mot);
    /// Vérifie qu'une valeur correspond à une annotation de type écrite dans
    /// le programme (« nombre », « liste »…). Arguments : code
    /// ([`verification`]), noms, annotation (texte constant), valeur.
    Verifier(Contexte, Mot, Mot, Mot, Valeur) -> ();
    /// Lève une erreur décrite par un code ([`erreur`]) et deux mots.
    Lever(Contexte, Mot, Mot, Mot) -> ();
    /// `lever v`.
    LeverValeur(Contexte, Valeur) -> ();
    /// Note la ligne de l'erreur en cours si elle n'en a pas encore.
    LigneErreur(Contexte, Mot) -> ();
    /// `a ** b` entre entiers typés (64 bits).
    PuissanceEntiere(Contexte, Mot, Mot) -> (Mot);
    /// Début du programme : nom du fichier source (texte constant) et nombre
    /// de variables globales à préparer.
    Initialiser(Contexte, Mot, Mot) -> ();
    /// Borne d'une boucle `de … jusques a` ([`borne`]) en entier.
    BorneBoucle(Contexte, Mot, Valeur) -> (Mot);
    /// Liste vide ; argument : la place à prévoir (nombre d'éléments).
    ListeNouvelle(Mot) -> (Valeur);
    /// Ajoute une valeur à la fin d'une liste (qui en prend une référence).
    ListeAjouter(Valeur, Valeur) -> ();
    /// `objet[index]`.
    Indexer(Contexte, Valeur, Valeur) -> (Valeur);
    /// `objet[index] <- valeur`. Un texte ne change pas : le service rend le
    /// texte modifié, que le programme réaffecte à la cible ; sinon il rend
    /// nul. Arguments : objet, index, valeur.
    IndexerEcrire(Contexte, Valeur, Valeur, Valeur) -> (Valeur);
    /// `objet[debut..fin pas p]`. Une borne absente est nul (comme une borne
    /// qui n'est pas un entier). Arguments : objet, début, fin, pas.
    Tranche(Contexte, Valeur, Valeur, Valeur, Valeur) -> (Valeur);
    /// `objet[debut..fin pas p] <- elements` : `elements` est la liste rendue
    /// par [`Service::Elements`]. Rend nul, ou le texte modifié (comme
    /// [`Service::IndexerEcrire`]). Arguments : objet, début, fin, pas,
    /// éléments.
    TrancheEcrire(Contexte, Valeur, Valeur, Valeur, Valeur, Valeur) -> (Valeur);
    /// Éléments d'une valeur itérable, dans une liste neuve (`por cadhuna`,
    /// compréhension, affectation de tranche). Arguments : le genre de
    /// parcours ([`iteration`]), la valeur.
    Elements(Contexte, Mot, Valeur) -> (Valeur);
    /// Nombre d'éléments d'une liste.
    Longueur(Valeur) -> (Mot);
    /// Élément d'une liste (à partir de 0), avec une référence de plus ;
    /// nul au-delà de la fin.
    Element(Valeur, Mot) -> (Valeur);
    /// `objet.methode(args…)`. Arguments : objet, nom de la méthode (texte
    /// constant), adresse des arguments ([`Valeur`] consécutives), nombre
    /// d'arguments, ligne de l'appel.
    Methode(Contexte, Valeur, Mot, Mot, Mot, Mot) -> (Valeur);
    /// Dictionnaire vide ; argument : la place à prévoir (nombre d'entrées).
    DictNouveau(Mot) -> (Valeur);
    /// `dict[cle] <- valeur` : la clé est le texte affiché de `cle` (le
    /// dictionnaire prend une référence de la valeur).
    DictPoser(Valeur, Valeur, Valeur) -> ();
    /// Clé d'un dictionnaire en construction qui va à une place typée
    /// (`dict[texte, V]`), avant sa valeur : si elle n'est pas un texte, le
    /// dictionnaire la note, et sa naissance sera refusée. Arguments : le
    /// dictionnaire, la clé (avant d'être changée en texte).
    DictNoterCle(Valeur, Valeur) -> ();
    /// Fonction prédéfinie. Arguments : son numéro dans
    /// [`predefinie::NOMS`] (le nom appelé), l'adresse des arguments
    /// ([`Valeur`] consécutives, empruntées), leur nombre, la ligne de
    /// l'appel.
    Predefinie(Contexte, Mot, Mot, Mot, Mot) -> (Valeur);
    /// `x in collection` (0 ou 1) ; avec `nier` (1) : `x non in collection`,
    /// pour le message d'erreur. Arguments : nier, élément, collection.
    Contient(Contexte, Mot, Valeur, Valeur) -> (Mot);
    /// `si damno e` : retire l'erreur en cours du contexte, la libère et
    /// rend son message (sans ligne ni suggestion), comme l'interpréteur.
    PrendreErreur(Contexte) -> (Valeur);
    /// Libère une erreur mise de côté (son adresse, retirée du contexte par
    /// le code généré pendant un `finalement`).
    OublierErreur(Mot) -> ();
    /// Nouvelle fonction (valeur). Arguments : l'adresse de sa [`Porte`],
    /// son nom (texte constant : « <lambda> » ou celui de la fonction), son
    /// nombre de paramètres, l'adresse de ses copies des variables
    /// ([`Valeur`] consécutives, empruntées : la fonction en prend une
    /// référence), leur nombre, et ses paramètres `liste[T]` ou
    /// `dict[texte, V]` (texte constant : pour chacun, « code:nom », le code
    /// de son type (`TypeConteneur`) en décimal, 0 pour aucun, séparés par
    /// « \0 » ; 0 s'il n'y en a pas).
    Fermeture(Mot, Mot, Mot, Mot, Mot, Mot) -> (Valeur);
    /// Copie numéro `i` (à partir de 0) des variables d'une fonction, avec
    /// une référence de plus. Arguments : la fonction, `i`.
    Capture(Valeur, Mot) -> (Valeur);
    /// Appel d'une valeur. Arguments : la valeur, l'adresse des arguments
    /// ([`Valeur`] consécutives, empruntées), leur nombre, la ligne de
    /// l'appel (celle des erreurs de l'appel lui-même : valeur qui ne
    /// s'appelle pas, trop d'arguments, paramètre manquant ou de mauvais
    /// type ; 0 : aucune).
    AppelValeur(Contexte, Valeur, Mot, Mot, Mot) -> (Valeur);
    /// Valeur à un endroit annoté `liste[T]` ou `dict[texte, V]` : un
    /// conteneur marqué (créé par l'expression, voir
    /// [`Service::MarquerListe`]) y naît typé, ses éléments vérifiés, et ses
    /// listes marquées à chaque niveau ; toute autre valeur ne change pas.
    /// Arguments : code ([`verification`]) et noms de l'endroit (comme
    /// [`Service::Verifier`]), code du type
    /// (`fari_commun::types_liste::TypeConteneur` : 1 à 252 pour une liste,
    /// 256 de plus pour un dictionnaire), valeur.
    NaitreListe(Contexte, Mot, Mot, Mot, Valeur) -> ();
    /// Argument d'une fonction appelée comme valeur, qui crée une liste ou
    /// un dictionnaire : si le paramètre est annoté `liste[T]` ou
    /// `dict[texte, V]`, le conteneur marqué y naît typé ; sinon ses marques
    /// sont effacées.
    /// Arguments : la fonction, le numéro de l'argument (à partir de 0), la
    /// valeur.
    NaitreArgument(Contexte, Valeur, Mot, Valeur) -> ();
    /// Marque une liste ou un dictionnaire que l'expression vient de créer
    /// (sans type, que rien d'autre ne tient) : il prendra le type de la
    /// place où il arrive, ou redeviendra sans type. Toute autre valeur ne
    /// change pas.
    /// Arguments : la valeur, profonde (1 : `copie_profonde(u)`, toutes les
    /// listes sans type de la copie).
    MarquerListe(Valeur, Mot) -> ();
    /// Les listes marquées d'une valeur qui ne va pas à une place typée
    /// redeviennent sans type (`a + b` hors d'une place typée).
    EffacerMarques(Valeur) -> ();
    /// Contrôle des marques, réservé aux tests (`FARI_CONTROLE_MARQUES`) :
    /// aucune liste accessible par les variables données, les variables
    /// globales et ce qu'elles contiennent ne doit être marquée ; sinon, un
    /// message et la fin du programme (code 70). Arguments : l'adresse des
    /// variables ([`Valeur`] consécutives), leur nombre, la ligne.
    ControlerMarques(Contexte, Mot, Mot, Mot) -> ();
}

/// Fonctions prédéfinies des programmes compilés ([`Service::Predefinie`]).
pub mod predefinie {
    /// Ce que calcule une fonction prédéfinie.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Fonction {
        Longueur,
        Type,
        Texte,
        Entier,
        Reel,
        Abs,
        Min,
        Max,
        Somme,
        Trier,
        Inverser,
        Joindre,
        Diviser,
        Majuscules,
        Minuscules,
        Remplacer,
        Intervalle,
        CopieProfonde,
        EstNeant,
        EstEntier,
        EstReel,
        EstTexte,
        EstListe,
        EstDict,
        EstBool,
        EstNombre,
        EstPair,
        EstImpair,
        EstPositif,
        EstNegatif,
        EstMersenne,
        EstAnneeBissextile,
        /// `est_lettres`, `est_chiffres`… : le nom appelé dit lequel.
        EstGenreTexte,
        Entree,
        Lire,
        Ecrire,
        // Fonctions numériques (le module de mathématiques de l'interpréteur).
        /// `sin`, `cos`, `exp`, `signe`, `plancher`… : le nom appelé dit
        /// laquelle.
        Usuelle,
        Ln,
        /// `log` (base 10 ou donnée), `log10`, `log2`.
        Log,
        Racine,
        Arrondir,
        Troncature,
        PartieFractionnaire,
        Atan2,
        Puissance,
        Pi,
        E,
        Clamp,
        Modulo,
        Pgcd,
        Ppcm,
        EstPremier,
        Factorielle,
        Binomial,
        // Hasard (générateur commun de `fari-commun`).
        Aleatoire,
        AleatoireGraine,
        AleatoireEntier,
        Melanger,
        Choisir,
        ChoisirPondere,
        Echantillon,
        AleatoireUniforme,
        AleatoireGaussien,
        AleatoireExponentiel,
        AleaUniforme,
        AleaNormale,
        AleaExponentielle,
        // Système.
        Attendre,
        Arguments,
        Sortir,
        LeverErreur,
        VariableSysteme,
        EnvContient,
        EnvTout,
        EnvDefinir,
        EnvSupprimer,
        SystemeOs,
        SystemeMachine,
        FariVersion,
        Horodatage,
        // Fonctions qui en prennent une (elles la rappellent).
        Filtrer,
        Cartographier,
        Reduire,
        Partition,
        TrierPar,
        PrendreTantQue,
        GrouperPar,
        CompterSi,
        Tout,
        Aucun,
        Certains,
        Memoiser,
        SiAlors,
        RepeterAppliquer,
        /// `composer`, `currifier` : toujours une erreur (le message les
        /// remplace par des fonctions imbriquées).
        Composer,
        Currifier,
        EstSavir,
    }

    use Fonction::*;

    /// Noms (alias compris) des fonctions prédéfinies prises en charge ; le
    /// numéro passé à [`super::Service::Predefinie`] est la position du nom
    /// appelé (certains messages d'erreur le citent).
    pub const NOMS: &[(&str, Fonction)] = &[
        ("longueur", Longueur), ("len", Longueur),
        ("type", Type), ("type_de", Type),
        ("texte", Texte), ("str", Texte), ("en_chaine", Texte), ("chaine", Texte),
        ("entier", Entier), ("int", Entier), ("en_nombre", Entier),
        ("reel", Reel), ("float", Reel),
        ("absolu", Abs), ("abs", Abs),
        ("minimum", Min), ("min", Min),
        ("maximum", Max), ("max", Max),
        ("somme", Somme),
        ("trier", Trier), ("sort", Trier),
        ("inverser", Inverser), ("reverse", Inverser),
        ("joindre", Joindre),
        ("diviser", Diviser), ("split", Diviser), ("diviser_motif", Diviser),
        ("majuscules", Majuscules), ("majuscule", Majuscules),
        ("minuscules", Minuscules), ("minuscule", Minuscules),
        ("remplacer", Remplacer), ("remplacer_motif", Remplacer),
        ("intervalle", Intervalle), ("portee", Intervalle),
        ("copie_profonde", CopieProfonde), ("clone_profond", CopieProfonde),
        ("est_neant", EstNeant), ("est_noient", EstNeant), ("est_null", EstNeant),
        ("est_entier", EstEntier),
        ("est_reel", EstReel),
        ("est_chaine", EstTexte), ("est_texte", EstTexte),
        ("est_liste", EstListe),
        ("est_dict", EstDict),
        ("est_bool", EstBool),
        ("est_nombre", EstNombre),
        ("est_pair", EstPair),
        ("est_impair", EstImpair),
        ("est_positif", EstPositif),
        ("est_negatif", EstNegatif),
        ("est_mersenne", EstMersenne),
        ("est_annee_bissextile", EstAnneeBissextile),
        ("est_lettres", EstGenreTexte), ("est_chiffres", EstGenreTexte), ("est_alphanumerique", EstGenreTexte),
        ("est_espaces", EstGenreTexte), ("est_majuscules", EstGenreTexte), ("est_minuscules", EstGenreTexte),
        ("est_ascii", EstGenreTexte),
        ("entree", Entree), ("saisir", Entree),
        ("lire", Lire), ("lire_fichier", Lire),
        ("ecrire", Ecrire),
        ("sin", Usuelle), ("sinus", Usuelle), ("cos", Usuelle), ("cosinus", Usuelle), ("tan", Usuelle), ("tangente", Usuelle),
        ("asin", Usuelle), ("arcsin", Usuelle), ("acos", Usuelle), ("arccos", Usuelle), ("atan", Usuelle), ("arctan", Usuelle),
        ("sinh", Usuelle), ("cosh", Usuelle), ("tanh", Usuelle),
        ("asinh", Usuelle), ("argsh", Usuelle), ("acosh", Usuelle), ("argch", Usuelle), ("atanh", Usuelle), ("argth", Usuelle),
        ("exp", Usuelle), ("signe", Usuelle),
        ("plancher", Usuelle), ("floor", Usuelle), ("partie_entiere", Usuelle), ("plafond", Usuelle), ("ceil", Usuelle),
        ("ln", Ln),
        ("log", Log), ("logarithme", Log), ("log10", Log), ("log2", Log),
        ("racine", Racine), ("sqrt", Racine),
        ("arrondir", Arrondir), ("round", Arrondir),
        ("troncature", Troncature),
        ("partie_fractionnaire", PartieFractionnaire),
        ("atan2", Atan2),
        ("puissance", Puissance), ("pow", Puissance),
        ("pi", Pi),
        ("e", E),
        ("clamp", Clamp),
        ("modulo", Modulo),
        ("pgcd", Pgcd), ("gcd", Pgcd),
        ("ppcm", Ppcm), ("lcm", Ppcm),
        ("est_premier", EstPremier),
        ("factorielle", Factorielle), ("factorielle_math", Factorielle), ("!", Factorielle),
        ("binomial", Binomial), ("combinaisons", Binomial),
        ("aleatoire", Aleatoire), ("alea", Aleatoire), ("rand", Aleatoire), ("alea_decimal", Aleatoire),
        ("aleatoire_graine", AleatoireGraine),
        ("aleatoire_entier", AleatoireEntier), ("rand_int", AleatoireEntier),
        ("melanger", Melanger), ("shuffle", Melanger), ("aleatoire_permutation", Melanger),
        ("choisir", Choisir), ("choice", Choisir),
        ("aleatoire_choix_pondere", ChoisirPondere),
        ("aleatoire_echantillon", Echantillon),
        ("aleatoire_uniforme", AleatoireUniforme),
        ("aleatoire_gaussien", AleatoireGaussien),
        ("aleatoire_exponentiel", AleatoireExponentiel),
        ("alea_uniforme", AleaUniforme),
        ("alea_normale", AleaNormale),
        ("alea_exponentielle", AleaExponentielle),
        ("attendre", Attendre),
        ("arguments", Arguments), ("args_ligne", Arguments),
        ("sortir", Sortir), ("quitter", Sortir),
        ("erreur", LeverErreur), ("lever_erreur", LeverErreur),
        ("variable_systeme", VariableSysteme), ("env_var", VariableSysteme),
        ("env_contient", EnvContient),
        ("env_obtenir_tout", EnvTout),
        ("env_definir", EnvDefinir),
        ("env_supprimer", EnvSupprimer),
        ("systeme_os", SystemeOs),
        ("systeme_machine", SystemeMachine), ("systeme_processeur", SystemeMachine),
        ("fari_version", FariVersion),
        ("timestamp", Horodatage),
        ("filtrer", Filtrer),
        ("cartographier", Cartographier), ("mapper", Cartographier), ("appliquer", Cartographier),
        ("aplat_transformer", Cartographier),
        ("reduire", Reduire),
        ("partition", Partition),
        ("trier_par", TrierPar),
        ("prendre_tant_que", PrendreTantQue),
        ("grouper_par", GrouperPar),
        ("compter_si", CompterSi),
        ("tout", Tout), ("tous", Tout),
        ("aucun", Aucun),
        ("certains", Certains), ("quelques", Certains),
        ("memoiser_auto", Memoiser), ("appliquer_memo", Memoiser), ("cache_appeler", Memoiser),
        ("si_alors", SiAlors),
        ("repeter_appliquer", RepeterAppliquer),
        ("composer", Composer),
        ("currifier", Currifier),
        ("est_savir", EstSavir),
    ];

    /// Numéro du nom `nom`, s'il est pris en charge.
    pub fn numero(nom: &str) -> Option<u64> {
        NOMS.iter().position(|(n, _)| *n == nom).map(|i| i as u64)
    }
}

/// Genres de parcours de [`Service::Elements`].
pub mod iteration {
    /// Les éléments (les clés d'un dictionnaire).
    pub const SIMPLE: u64 = 0;
    /// Ce que parcourt `por cadhuna a, b in …` : comme [`SIMPLE`], mais les
    /// paires `[clé, valeur]` d'un dictionnaire.
    pub const PAIRES: u64 = 1;
    /// Les parties d'un élément parcouru par `por cadhuna a, b in …` : comme
    /// [`SIMPLE`], avec un autre message d'erreur.
    pub const PARTIES: u64 = 2;
}

/// Bornes de [`Service::BorneBoucle`].
pub mod borne {
    pub const DEBUT: u64 = 0;
    pub const FIN: u64 = 1;
    pub const PAS: u64 = 2;
    /// À ajouter pour `de i: entier <- …` : un entier de 64 bits, sans
    /// conversion.
    pub const STRICTE: u64 = 1 << 8;
}

/// Codes d'opération de [`Service::Operation`].
pub mod operation {
    pub const AJOUTER: u64 = 0;
    pub const SOUSTRAIRE: u64 = 1;
    pub const MULTIPLIER: u64 = 2;
    pub const DIVISER: u64 = 3;
    pub const DIVISER_ENTIER: u64 = 4;
    pub const MODULO: u64 = 5;
    pub const PUISSANCE: u64 = 6;
}

/// Codes de comparaison de [`Service::Comparer`].
pub mod comparaison {
    pub const EGAL: u64 = 0;
    pub const DIFFERENT: u64 = 1;
    pub const INFERIEUR: u64 = 2;
    pub const SUPERIEUR: u64 = 3;
    pub const INFERIEUR_EGAL: u64 = 4;
    pub const SUPERIEUR_EGAL: u64 = 5;
}

/// Codes de [`Service::Deballer`] et [`Service::Verifier`] :
/// `attendu | categorie << 8`.
pub mod verification {
    /// Type attendu (pour `Deballer`) : une étiquette de valeur.
    pub const ATTENDU_BOOL: u64 = super::etiquette::BOOL;
    pub const ATTENDU_ENTIER: u64 = super::etiquette::ENTIER;
    pub const ATTENDU_REEL: u64 = super::etiquette::REEL;
    pub const ATTENDU_TEXTE: u64 = super::etiquette::TEXTE;
    /// Argument d'un paramètre annoté (noms : fonction, paramètre).
    pub const PARAMETRE: u64 = 1 << 8;
    /// Variable typée (nom : la variable).
    pub const VARIABLE: u64 = 2 << 8;
    /// Valeur rendue par une fonction typée (nom : la fonction).
    pub const RETOUR: u64 = 3 << 8;
    /// Valeur par défaut d'un paramètre annoté (noms : fonction, paramètre).
    pub const DEFAUT: u64 = 4 << 8;
}

/// Codes de [`Service::Lever`] : `genre | detail << 8`.
pub mod erreur {
    /// Dépassement d'un entier typé ; détail : l'opération
    /// ([`super::operation`], ou [`NEGATION`]) ; mots : les opérandes.
    pub const DEPASSEMENT: u64 = 1;
    pub const DIVISION_PAR_ZERO: u64 = 2;
    pub const DIVISION_ENTIERE_PAR_ZERO: u64 = 3;
    pub const MODULO_PAR_ZERO: u64 = 4;
    /// `a ** b` entre entiers typés avec `b < 0` ; mot : `b`.
    pub const EXPOSANT_NEGATIF: u64 = 5;
    pub const CESSAR_HORS_BOUCLE: u64 = 6;
    pub const AVANT_HORS_BOUCLE: u64 = 7;
    /// Message connu à la compilation ; mots : le message et la suggestion
    /// (« Vouliez-vous dire… ? », 0 s'il n'y en a pas), textes constants.
    pub const MESSAGE: u64 = 8;
    /// Détail de [`DEPASSEMENT`] pour `-a`.
    pub const NEGATION: u64 = 0xFF;
}

/// Décalage d'un service dans sa table.
pub const fn decalage_service(s: Service) -> i32 {
    s as i32 * 8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispositions() {
        assert_eq!(core::mem::size_of::<Valeur>(), 16);
        assert_eq!(core::mem::offset_of!(Contexte, services) as i32, CONTEXTE_SERVICES);
        assert_eq!(core::mem::offset_of!(Contexte, erreur) as i32, CONTEXTE_ERREUR);
        assert_eq!(core::mem::offset_of!(Contexte, globales) as i32, CONTEXTE_GLOBALES);
        assert_eq!(core::mem::offset_of!(InfoSocle, entree), INFO_SOCLE_ENTREE);
        assert_eq!(core::mem::size_of::<EnTeteTexte>(), 16);
    }

    #[test]
    fn services_numerotes_dans_l_ordre() {
        for (i, s) in Service::TOUS.iter().enumerate() {
            assert_eq!(*s as usize, i, "{}", s.nom());
        }
    }
}
