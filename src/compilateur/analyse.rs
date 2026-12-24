//! Analyse d'un programme avant sa compilation.
//!
//! Elle vérifie que le programme relève du sous-ensemble compilable et que la
//! portée **dynamique** de l'interpréteur ne peut pas s'y observer : le
//! programme compilé, à portée lexicale, se comporte alors exactement comme
//! l'interpréteur.
//!
//! Règles (voir COMPILATION.md) :
//! - les fonctions du niveau principal y sont définies une fois chacune, et
//!   aucune variable ne porte leur nom ;
//! - une fonction n'est appelée (ou employée comme valeur) qu'après sa
//!   définition (dans l'ordre du niveau principal, appels indirects compris) ;
//! - une fonction ne lit, hors de ses paramètres et de ses variables, que des
//!   variables définies avant elle au niveau principal (elle en reçoit une
//!   copie, comme dans l'interpréteur) ;
//! - une fonction définie dans un bloc ou une fonction, ou une fonction
//!   anonyme (une **fermeture**), ne lit hors des siens que des noms visibles
//!   à sa création (elle en reçoit une copie) ;
//! - une fonction n'affecte un nom qu'elle n'a pas lié que si ce nom n'est lié
//!   nulle part ailleurs et qu'elle ne peut pas être appelée pendant qu'elle
//!   s'exécute.

use std::collections::{HashMap, HashSet};

use crate::ast::{AssignTarget, BinOp, Expr, Param, Stmt};

/// Erreur de compilation : le programme sort du sous-ensemble compilable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erreur {
    /// 0 : sans ligne.
    pub ligne: usize,
    pub message: String,
}

impl Erreur {
    pub fn nouvelle(ligne: usize, message: impl Into<String>) -> Erreur {
        Erreur { ligne, message: message.into() }
    }
}

/// Construction pas encore compilable.
pub fn non_pris(ligne: usize, quoi: &str) -> Erreur {
    Erreur::nouvelle(
        ligne,
        format!("{quoi} : pas encore pris en charge par la compilation (l'interpréteur l'exécute : « fari programme.fari »)."),
    )
}

/// Fonctions prédéfinies d'affichage (`dist("a", 1)`) : leurs arguments,
/// séparés par une espace, puis un saut de ligne.
pub fn est_affichage(nom: &str) -> bool {
    matches!(nom, "dist" | "dire" | "afficher" | "imprimer" | "ecrire_ecran")
}

/// Nom d'une fonction prédéfinie de l'interpréteur (ou d'un de ses modules :
/// mathématiques, musique, science, jeux, terminal), ou nom interne produit
/// par une notation (`√x`, `n!`, `x°`, unités).
pub fn predefinie_connue(nom: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "numpy_", "tf_", "ml_", "cv_", "gpio_", "nltk_", "sym_", "aws_", "docker_", "k8s_", "graphique_", "rabbit_",
        "mqtt_", "ldap_", "mongo_", "modbus_", "wasm_", "pdf_", "tui_",
    ];
    !nom.chars().all(|c| c.is_alphanumeric() || c == '_')
        || PREFIXES.iter().any(|p| nom.starts_with(p))
        || crate::builtins::noms().contains(&nom)
        || crate::maths::noms().contains(&nom)
        || crate::musique::noms().contains(&nom)
        || crate::science::noms().contains(&nom)
        || crate::jeu::est_fonction(nom)
}

/// Où un nom est lié, où s'exécute une instruction.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ou {
    Principal,
    /// Dans la fonction `f` du niveau principal.
    Fonction(usize),
    /// Dans la fermeture `k`.
    Fermeture(usize),
}

/// Fonction définie dans un bloc ou une fonction (`savir nom(…)`), ou
/// fonction anonyme (`savir(x): …`) : une valeur créée à l'exécution, qui
/// copie les variables visibles qu'elle emploie.
pub struct Fermeture<'p> {
    /// Nom de ses messages : celui de `savir nom(…)`, ou `<lambda>`.
    pub nom: &'p str,
    /// Définie par `savir nom(…)` (son nom est alors une variable).
    pub nommee: bool,
    /// Variable qui la reçoit à sa création (`quet f <- savir(x): …`).
    pub variable: Option<&'p str>,
    pub params: &'p [Param],
    pub ret_type: Option<&'p str>,
    pub corps: &'p [Stmt],
    pub ligne: usize,
    /// Peut-elle être rappelée pendant qu'elle s'exécute (elle appelle une
    /// valeur, directement ou par une fonction) ?
    pub reentrante: bool,
}

/// Fonction du programme.
pub struct Fonction<'p> {
    pub nom: &'p str,
    /// Position de sa définition parmi les instructions du niveau principal.
    pub indice: usize,
    pub params: &'p [Param],
    pub ret_type: Option<&'p str>,
    pub corps: &'p [Stmt],
    pub ligne: usize,
    /// Peut-elle être rappelée pendant qu'elle s'exécute (directement ou
    /// non, appels de valeurs compris) ?
    pub recursive: bool,
    /// Noms liés au niveau principal avant sa définition : elle en reçoit une
    /// copie à chaque appel.
    pub liees_avant: HashSet<&'p str>,
    /// Employée comme valeur (`quet g <- f`, `filtrer(l, f)`…) : son objet
    /// fonction est créé à sa définition.
    pub valeur_prise: bool,
}

pub struct Analyse<'p> {
    /// Dans l'ordre de définition.
    pub fonctions: Vec<Fonction<'p>>,
    pub index: HashMap<&'p str, usize>,
    pub fermetures: Vec<Fermeture<'p>>,
    /// Fermeture de chaque nœud `Expr::Lambda` ou `Stmt::FuncDef` imbriqué
    /// (par son adresse dans l'arbre du programme).
    index_fermetures: HashMap<usize, usize>,
    /// Le programme crée-t-il des valeurs fonctions ? Sinon, aucune variable
    /// ne peut en contenir une.
    pub valeurs_fonctions: bool,
    /// Pour chaque nom : où il est lié.
    liaisons: HashMap<&'p str, HashSet<Ou>>,
}

impl Analyse<'_> {
    /// Fermeture du nœud d'adresse `adresse`.
    pub fn fermeture(&self, adresse: usize) -> Option<usize> {
        self.index_fermetures.get(&adresse).copied()
    }

    /// Nom de la fonction qui s'exécute en `ou` (dans ses messages).
    pub fn nom_de(&self, ou: Ou) -> &str {
        match ou {
            Ou::Principal => "",
            Ou::Fonction(f) => self.fonctions[f].nom,
            Ou::Fermeture(k) => self.fermetures[k].nom,
        }
    }

    /// `nom` est-il une variable liée quelque part dans le programme ?
    pub fn est_liee(&self, nom: &str) -> bool {
        self.liaisons.contains_key(nom)
    }

    /// Noms de toutes les variables liées dans le programme.
    pub fn noms_lies(&self) -> impl Iterator<Item = &str> + '_ {
        self.liaisons.keys().copied()
    }

    /// La fonction qui s'exécute en `ou` peut-elle affecter `nom` sans l'avoir
    /// lié (la variable est alors créée dans son bloc) ? Dans l'interpréteur,
    /// l'affectation irait à la variable d'une fonction appelante qui
    /// porterait ce nom, ou d'une exécution en cours de la même fonction.
    pub fn ecriture_libre_permise(&self, ou: Ou, nom: &str) -> bool {
        let reentrante = match ou {
            Ou::Principal => false,
            Ou::Fonction(f) => self.fonctions[f].recursive,
            Ou::Fermeture(k) => self.fermetures[k].reentrante,
        };
        !reentrante && self.liaisons.get(nom).is_none_or(|lieux| lieux.iter().all(|x| *x == ou))
    }
}

/// D'où vient un appel : une fonction ou une instruction du niveau principal
/// (les appels d'une fermeture sont comptés pour celle où elle est créée).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Appelant {
    Fonction(usize),
    Principal(usize),
}

/// Appel d'une fonction du niveau principal, ou emploi comme valeur.
#[derive(Clone, Copy)]
struct Appel {
    fonction: usize,
    ligne: usize,
    valeur: bool,
}

struct Analyseur<'p> {
    index: HashMap<&'p str, usize>,
    liaisons: HashMap<&'p str, HashSet<Ou>>,
    appels: HashMap<Appelant, Vec<Appel>>,
    /// Où s'exécute ce qui est analysé, et à qui ses appels sont comptés.
    ou: Ou,
    appelant: Appelant,
    fermetures: Vec<Fermeture<'p>>,
    index_fermetures: HashMap<usize, usize>,
    /// Fonctions du niveau principal appelées par chaque corps (`ou`).
    appels_directs: HashMap<Ou, Vec<usize>>,
    /// Corps qui appellent une valeur (`f(x)` où `f` peut être une variable,
    /// `(expr)(x)`, prédéfinie qui rappelle une fonction).
    indirects: HashSet<Ou>,
    /// Noms appelés comme des fonctions (ni du programme ni rappelant une
    /// fonction) : appels de valeurs s'ils sont des variables.
    appels_de_noms: Vec<(Ou, &'p str, usize)>,
    valeurs_fonctions: bool,
    valeurs_prises: HashSet<usize>,
}

/// Prédéfinie qui rappelle une fonction passée en argument.
fn rappelle_une_fonction(nom: &str, nb_args: usize) -> bool {
    use fari_abi::predefinie::Fonction as P;
    match fari_abi::predefinie::numero(nom).map(|n| fari_abi::predefinie::NOMS[n as usize].1) {
        Some(P::Trier) => nb_args >= 2,
        Some(
            P::Filtrer | P::Cartographier | P::Reduire | P::Partition | P::TrierPar | P::PrendreTantQue | P::GrouperPar
            | P::CompterSi | P::Tout | P::Aucun | P::Certains | P::Memoiser | P::SiAlors | P::RepeterAppliquer,
        ) => true,
        _ => false,
    }
}

/// Paramètres d'une fonction : valeurs par défaut en dernier et compilables,
/// noms distincts.
fn verifier_params(params: &[Param], ligne: usize) -> Result<(), Erreur> {
    let mut vus = HashSet::new();
    let mut avec_defaut: Option<&str> = None;
    for p in params {
        match &p.default {
            Some(d) => {
                avec_defaut = Some(&p.name);
                defaut_compilable(p, d, ligne)?;
            }
            None => {
                if let Some(autre) = avec_defaut {
                    return Err(non_pris(ligne, &format!(
                        "le paramètre « {} », sans valeur par défaut, après « {autre} », qui en a une", p.name)));
                }
            }
        }
        if !vus.insert(p.name.as_str()) {
            return Err(Erreur::nouvelle(ligne, format!("le paramètre « {} » apparaît deux fois.", p.name)));
        }
    }
    Ok(())
}

pub fn analyser(programme: &[Stmt]) -> Result<Analyse<'_>, Erreur> {
    // Fonctions du niveau principal.
    let mut fonctions = Vec::new();
    let mut index = HashMap::new();
    for (i, s) in programme.iter().enumerate() {
        if let Stmt::FuncDef { name, params, ret_type, body, line } = s {
            if let Some(&j) = index.get(name.as_str()) {
                let autre: &Fonction = &fonctions[j];
                return Err(Erreur::nouvelle(*line, format!(
                    "la fonction « {name} » est déjà définie (ligne {}) : la compilation demande un seul « savir {name} ».",
                    autre.ligne)));
            }
            verifier_params(params, *line)?;
            index.insert(name.as_str(), fonctions.len());
            fonctions.push(Fonction {
                nom: name,
                indice: i,
                params,
                ret_type: ret_type.as_deref(),
                corps: body,
                ligne: *line,
                recursive: false,
                liees_avant: HashSet::new(),
                valeur_prise: false,
            });
        }
    }

    let mut a = Analyseur {
        index,
        liaisons: HashMap::new(),
        appels: HashMap::new(),
        ou: Ou::Principal,
        appelant: Appelant::Principal(0),
        fermetures: Vec::new(),
        index_fermetures: HashMap::new(),
        appels_directs: HashMap::new(),
        indirects: HashSet::new(),
        appels_de_noms: Vec::new(),
        valeurs_fonctions: false,
        valeurs_prises: HashSet::new(),
    };
    for (i, s) in programme.iter().enumerate() {
        match s {
            Stmt::FuncDef { body, params, .. } => {
                let f = a.index[s_nom(s)];
                (a.ou, a.appelant) = (Ou::Fonction(f), Appelant::Fonction(f));
                for p in params {
                    if let Some(d) = &p.default {
                        a.expr(d, s.line())?;
                    }
                    a.lier(&p.name, s.line())?;
                }
                a.bloc(body)?;
            }
            _ => {
                (a.ou, a.appelant) = (Ou::Principal, Appelant::Principal(i));
                a.stmt(s)?;
            }
        }
    }
    // Un nom appelé qui est une variable quelque part peut contenir une
    // fonction (s'il y en a dans le programme).
    for (ou, nom, ligne) in std::mem::take(&mut a.appels_de_noms) {
        if a.valeurs_fonctions && a.liaisons.contains_key(nom) {
            a.indirects.insert(ou);
        } else if !est_affichage(nom) && fari_abi::predefinie::numero(nom).is_none() && predefinie_connue(nom) {
            return Err(non_pris(ligne, &format!("la fonction prédéfinie « {nom} »")));
        }
    }

    // Appels : fermeture, récursion, appel avant définition.
    let fermeture = |depart: &[usize]| -> HashSet<usize> {
        let mut vus = HashSet::new();
        let mut pile: Vec<usize> = depart.to_vec();
        while let Some(f) = pile.pop() {
            if vus.insert(f) {
                if let Some(suivants) = a.appels.get(&Appelant::Fonction(f)) {
                    pile.extend(suivants.iter().map(|x| x.fonction));
                }
            }
        }
        vus
    };
    // Corps qui appellent une valeur, directement ou par les fonctions qu'ils
    // appellent : s'il y a des valeurs fonctions, n'importe quelle fonction
    // peut être rappelée pendant qu'il s'exécute.
    let atteint_indirect = |ou: Ou| -> bool {
        if !a.valeurs_fonctions {
            return false;
        }
        let directs = a.appels_directs.get(&ou).cloned().unwrap_or_default();
        a.indirects.contains(&ou) || fermeture(&directs).iter().any(|g| a.indirects.contains(&Ou::Fonction(*g)))
    };
    for (f, fonction) in fonctions.iter_mut().enumerate() {
        let directs: Vec<usize> = a.appels.get(&Appelant::Fonction(f)).map(|v| v.iter().map(|x| x.fonction).collect()).unwrap_or_default();
        fonction.recursive = fermeture(&directs).contains(&f) || atteint_indirect(Ou::Fonction(f));
        fonction.valeur_prise = a.valeurs_prises.contains(&f);
    }
    for k in 0..a.fermetures.len() {
        a.fermetures[k].reentrante = atteint_indirect(Ou::Fermeture(k));
    }
    for (i, s) in programme.iter().enumerate() {
        let Some(directs) = a.appels.get(&Appelant::Principal(i)) else { continue };
        for appel in directs {
            let (f, ligne) = (appel.fonction, appel.ligne);
            for g in fermeture(&[f]) {
                if fonctions[g].indice > i {
                    let par = if g == f { String::new() } else { format!(" (par « {} »)", fonctions[f].nom) };
                    let verbe = if g == f && appel.valeur { "employée comme valeur" } else { "appelée" };
                    return Err(Erreur::nouvelle(
                        if ligne > 0 { ligne } else { s.line() },
                        format!("« {} » est {verbe}{par} avant sa définition (ligne {}) : la compilation demande de définir une fonction avant de l'employer.",
                            fonctions[g].nom, fonctions[g].ligne)));
                }
            }
        }
    }

    // Noms liés au niveau principal avant chaque fonction.
    let mut liees: HashSet<&str> = HashSet::new();
    let mut prochaine = 0;
    for (i, s) in programme.iter().enumerate() {
        while prochaine < fonctions.len() && fonctions[prochaine].indice == i {
            fonctions[prochaine].liees_avant = liees.clone();
            prochaine += 1;
        }
        match s {
            Stmt::VarDecl { name, .. } | Stmt::Assign { target: AssignTarget::Variable(name), .. } => {
                liees.insert(name);
            }
            _ => {}
        }
    }

    Ok(Analyse {
        fonctions,
        index: a.index,
        fermetures: a.fermetures,
        index_fermetures: a.index_fermetures,
        valeurs_fonctions: a.valeurs_fonctions,
        liaisons: a.liaisons,
    })
}

/// Valeur par défaut d'un paramètre d'un type statique (`entier`, `reel`,
/// `bool`, `texte`) : l'interpréteur ne la vérifie pas, et la variable
/// garderait une valeur d'un autre type. La compilation demande donc un
/// littéral de ce type exactement.
fn defaut_compilable(p: &Param, d: &Expr, ligne: usize) -> Result<(), Erreur> {
    let Some(t) = p.type_ann.as_deref().filter(|t| crate::typage::est_statique(t)) else { return Ok(()) };
    let litteral = |e: &Expr| match e {
        Expr::Int(_) => Some("entier"),
        Expr::Float(_) => Some("reel"),
        Expr::Bool(_) => Some("bool"),
        _ => None,
    };
    // `"x{n}"` est `"x" + n` : un texte plus n'importe quelle valeur
    // donne un texte.
    fn texte_en_tete(e: &Expr) -> bool {
        match e {
            Expr::Str(_) => true,
            Expr::BinOp { op: BinOp::Add, left, .. } => texte_en_tete(left),
            _ => false,
        }
    }
    let (signe, nu) = match d {
        Expr::UnaryOp { op: crate::ast::UnOp::Neg, expr } | Expr::EntierNeg(expr) => (true, &**expr),
        e => (false, e),
    };
    let genre = match nu {
        _ if !signe && texte_en_tete(nu) => Some("texte"),
        e => litteral(e).filter(|g| !signe || matches!(*g, "entier" | "reel")),
    };
    if t == "entier" && matches!(nu, Expr::Exact(n) if !n.contains('/')) {
        return Err(non_pris(ligne, &format!(
            "pour le paramètre « {} », typé « entier » (64 bits), une valeur par défaut trop grande", p.name)));
    }
    match genre {
        Some(g) if g == t => Ok(()),
        _ => Err(non_pris(ligne, &format!(
            "pour le paramètre typé « {} », une valeur par défaut autre qu'un littéral de type « {t} » \
             (l'interpréteur ne la vérifie pas)", p.name))),
    }
}

fn s_nom(s: &Stmt) -> &str {
    match s {
        Stmt::FuncDef { name, .. } => name,
        _ => "",
    }
}

impl<'p> Analyseur<'p> {
    fn lier(&mut self, nom: &'p str, ligne: usize) -> Result<(), Erreur> {
        if self.index.contains_key(nom) {
            return Err(Erreur::nouvelle(ligne, format!(
                "« {nom} » est le nom d'une fonction : la compilation demande un autre nom pour la variable.")));
        }
        self.liaisons.entry(nom).or_default().insert(self.ou);
        Ok(())
    }

    /// Appel de la fonction `f` du niveau principal (ou emploi comme valeur).
    fn appel(&mut self, f: usize, ligne: usize, valeur: bool) {
        self.appels.entry(self.appelant).or_default().push(Appel { fonction: f, ligne, valeur });
        self.appels_directs.entry(self.ou).or_default().push(f);
    }

    /// Fonction créée à l'exécution : `savir nom(…)` dans un bloc ou une
    /// fonction, ou `savir(x): …`. Son corps est analysé là où elle est
    /// créée (ses appels y sont comptés), ses noms liés « dans la fermeture ».
    #[allow(clippy::too_many_arguments)]
    fn fermeture(
        &mut self,
        adresse: usize,
        nom: &'p str,
        nommee: bool,
        params: &'p [Param],
        ret_type: Option<&'p str>,
        corps: &'p [Stmt],
        ligne: usize,
    ) -> Result<(), Erreur> {
        verifier_params(params, ligne)?;
        self.valeurs_fonctions = true;
        let k = self.fermetures.len();
        self.fermetures.push(Fermeture { nom, nommee, variable: None, params, ret_type, corps, ligne, reentrante: false });
        self.index_fermetures.insert(adresse, k);
        let dehors = std::mem::replace(&mut self.ou, Ou::Fermeture(k));
        let r = (|| {
            for p in params {
                if let Some(d) = &p.default {
                    self.expr(d, ligne)?;
                }
                self.lier(&p.name, ligne)?;
            }
            self.bloc(corps)
        })();
        self.ou = dehors;
        r
    }

    /// `quet nom <- savir(x): …` : la fermeture reçue par la variable `nom`.
    fn noter_variable(&mut self, valeur: &'p Expr, nom: &'p str) {
        if let Expr::Lambda { .. } = valeur {
            if let Some(&k) = self.index_fermetures.get(&(valeur as *const Expr as usize)) {
                self.fermetures[k].variable = Some(nom);
            }
        }
    }

    fn bloc(&mut self, b: &'p [Stmt]) -> Result<(), Erreur> {
        for s in b {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'p Stmt) -> Result<(), Erreur> {
        let ligne = s.line();
        match s {
            Stmt::Print { expr, .. } | Stmt::Raise { expr, .. } | Stmt::Expr { expr, .. } => self.expr(expr, ligne),
            Stmt::VarDecl { name, value, .. } => {
                if let Some(v) = value {
                    self.expr(v, ligne)?;
                    self.noter_variable(v, name);
                }
                self.lier(name, ligne)
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(value, ligne)?;
                if let AssignTarget::Variable(n) = target {
                    self.noter_variable(value, n);
                }
                match target {
                    AssignTarget::Variable(n) => self.lier(n, ligne),
                    AssignTarget::Index { obj, index } => {
                        self.expr(index, ligne)?;
                        self.expr(obj, ligne)
                    }
                    AssignTarget::Slice { obj, start, end, step } => {
                        self.expr(obj, ligne)?;
                        for e in [start, end, step].into_iter().flatten() {
                            self.expr(e, ligne)?;
                        }
                        Ok(())
                    }
                    AssignTarget::Attribute { attr, .. } => Err(non_pris(ligne, &format!("l'affectation à l'attribut « .{attr} »"))),
                }
            }
            Stmt::If { branches, else_body, .. } => {
                for (c, b) in branches {
                    self.expr(c, ligne)?;
                    self.bloc(b)?;
                }
                if let Some(b) = else_body {
                    self.bloc(b)?;
                }
                Ok(())
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond, ligne)?;
                self.bloc(body)
            }
            Stmt::ForRange { var, start, end, step, body, .. } => {
                self.expr(start, ligne)?;
                self.expr(end, ligne)?;
                if let Some(p) = step {
                    self.expr(p, ligne)?;
                }
                self.lier(var, ligne)?;
                self.bloc(body)
            }
            // Dans un bloc ou une fonction : une fermeture, liée à son nom.
            Stmt::FuncDef { name, params, ret_type, body, line } => {
                self.fermeture(s as *const Stmt as usize, name, true, params, ret_type.as_deref(), body, *line)?;
                self.lier(name, ligne)
            }
            Stmt::Return { value, .. } => match value {
                Some(v) => self.expr(v, ligne),
                None => Ok(()),
            },
            Stmt::Break { .. } | Stmt::Continue { .. } => Ok(()),
            Stmt::ForEach { vars, iter_expr, body, .. } => {
                self.expr(iter_expr, ligne)?;
                for v in vars {
                    self.lier(v, ligne)?;
                }
                self.bloc(body)
            }
            Stmt::Try { body, handlers, finally_body, .. } => {
                self.bloc(body)?;
                for h in handlers {
                    if let Some(e) = &h.err_var {
                        self.lier(e, ligne)?;
                    }
                    self.bloc(&h.body)?;
                }
                match finally_body {
                    Some(b) => self.bloc(b),
                    None => Ok(()),
                }
            }
            Stmt::Import { .. } => Err(non_pris(ligne, "« querre »")),
            Stmt::ClassDef { .. } => Err(non_pris(ligne, "« archet »")),
            Stmt::Unpack { .. } => Err(non_pris(ligne, "la déclaration de plusieurs variables à la fois")),
            Stmt::Global { .. } => Err(non_pris(ligne, "« global »")),
            Stmt::Shell { .. } => Err(non_pris(ligne, "une commande du shell (« $ … »)")),
        }
    }

    fn expr(&mut self, e: &'p Expr, ligne: usize) -> Result<(), Erreur> {
        match e {
            Expr::Null | Expr::Bool(_) | Expr::Int(_) | Expr::Float(_) | Expr::Str(_) => Ok(()),
            Expr::Exact(n) if n.contains('/') => Err(non_pris(ligne, "une fraction exacte")),
            Expr::Exact(_) => Ok(()),
            Expr::Ident(n) => {
                // Une fonction du niveau principal employée comme valeur.
                if let Some(&f) = self.index.get(n.as_str()) {
                    self.valeurs_fonctions = true;
                    self.valeurs_prises.insert(f);
                    self.appel(f, ligne, true);
                }
                Ok(())
            }
            Expr::BinOp { left, op, right } | Expr::EntierBin { left, op, right } => {
                if *op == BinOp::Croix {
                    return Err(non_pris(ligne, "« × »"));
                }
                self.expr(left, ligne)?;
                self.expr(right, ligne)
            }
            Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) => self.expr(expr, ligne),
            Expr::Ternary { cond, then_val, else_val } => {
                self.expr(cond, ligne)?;
                self.expr(then_val, ligne)?;
                self.expr(else_val, ligne)
            }
            Expr::Call { name, args, line } => {
                let ligne_appel = if *line > 0 { *line } else { ligne };
                match self.index.get(name.as_str()) {
                    Some(&f) => self.appel(f, ligne_appel, false),
                    None if rappelle_une_fonction(name, args.len()) => {
                        self.indirects.insert(self.ou);
                    }
                    // Prédéfinie, variable (qui peut contenir une fonction), ou
                    // nom inconnu (erreur à l'exécution de l'appel, comme dans
                    // l'interpréteur) : vu après l'analyse.
                    None => self.appels_de_noms.push((self.ou, name, ligne_appel)),
                }
                for a in args {
                    self.expr(a, ligne)?;
                }
                Ok(())
            }
            Expr::CallExpr { callee, args, .. } => {
                self.indirects.insert(self.ou);
                self.expr(callee, ligne)?;
                for a in args {
                    self.expr(a, ligne)?;
                }
                Ok(())
            }
            Expr::Lambda { params, ret_type, body } => {
                self.fermeture(e as *const Expr as usize, "<lambda>", false, params, ret_type.as_deref().map(String::as_str), body, ligne)
            }
            Expr::List(elements) => {
                for e in elements {
                    self.expr(e, ligne)?;
                }
                Ok(())
            }
            Expr::Index { obj, index } => {
                self.expr(obj, ligne)?;
                self.expr(index, ligne)
            }
            Expr::Slice { obj, start, end, step } => {
                self.expr(obj, ligne)?;
                for e in [start, end, step].into_iter().flatten() {
                    self.expr(e, ligne)?;
                }
                Ok(())
            }
            Expr::MethodCall { obj, args, .. } => {
                self.expr(obj, ligne)?;
                for a in args {
                    self.expr(a, ligne)?;
                }
                Ok(())
            }
            Expr::Dict(paires) => {
                for (k, v) in paires {
                    self.expr(k, ligne)?;
                    self.expr(v, ligne)?;
                }
                Ok(())
            }
            Expr::New { .. } => Err(non_pris(ligne, "« nouveau »")),
            Expr::Attr { attr, .. } => Err(non_pris(ligne, &format!("l'attribut « .{attr} »"))),
            Expr::ListComp { expr, var, iter, cond } => {
                self.expr(iter, ligne)?;
                self.lier(var, ligne)?;
                if let Some(c) = cond {
                    self.expr(c, ligne)?;
                }
                self.expr(expr, ligne)
            }
            Expr::DictComp { key, val, var, iter, cond } => {
                self.expr(iter, ligne)?;
                self.lier(var, ligne)?;
                if let Some(c) = cond {
                    self.expr(c, ligne)?;
                }
                self.expr(key, ligne)?;
                self.expr(val, ligne)
            }
            Expr::Capture { .. } => Err(non_pris(ligne, "« $(…) »")),
            Expr::Format { spec, .. } => Err(non_pris(ligne, &format!("la mise en forme « {{…:{spec}}} »"))),
        }
    }
}
