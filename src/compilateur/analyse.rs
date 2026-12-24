//! Analyse d'un programme avant sa compilation.
//!
//! Elle vérifie que le programme relève du sous-ensemble compilable et que la
//! portée **dynamique** de l'interpréteur ne peut pas s'y observer : le
//! programme compilé, à portée lexicale, se comporte alors exactement comme
//! l'interpréteur.
//!
//! Règles (voir COMPILATION.md) :
//! - les fonctions sont définies au niveau principal, une fois chacune, sans
//!   valeur par défaut, et aucune variable ne porte leur nom ;
//! - une fonction n'est appelée qu'après sa définition (dans l'ordre du
//!   niveau principal, appels indirects compris) ;
//! - une fonction ne lit, hors de ses paramètres et de ses variables, que des
//!   variables définies avant elle au niveau principal (elle en reçoit une
//!   copie, comme dans l'interpréteur) ;
//! - une fonction n'affecte un nom qu'elle n'a pas lié que si ce nom n'est lié
//!   nulle part ailleurs et qu'elle n'est pas récursive.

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

/// Fonction du programme.
pub struct Fonction<'p> {
    pub nom: &'p str,
    /// Position de sa définition parmi les instructions du niveau principal.
    pub indice: usize,
    pub params: &'p [Param],
    pub ret_type: Option<&'p str>,
    pub corps: &'p [Stmt],
    pub ligne: usize,
    /// Peut-elle s'appeler elle-même (directement ou non) ?
    pub recursive: bool,
    /// Noms liés au niveau principal avant sa définition : elle en reçoit une
    /// copie à chaque appel.
    pub liees_avant: HashSet<&'p str>,
}

pub struct Analyse<'p> {
    /// Dans l'ordre de définition.
    pub fonctions: Vec<Fonction<'p>>,
    pub index: HashMap<&'p str, usize>,
    /// Pour chaque nom : où il est lié (`None` : niveau principal, `Some(f)` :
    /// dans la fonction `f`).
    liaisons: HashMap<&'p str, HashSet<Option<usize>>>,
}

impl Analyse<'_> {
    /// `nom` est-il une variable liée quelque part dans le programme ?
    pub fn est_liee(&self, nom: &str) -> bool {
        self.liaisons.contains_key(nom)
    }

    /// Noms de toutes les variables liées dans le programme.
    pub fn noms_lies(&self) -> impl Iterator<Item = &str> + '_ {
        self.liaisons.keys().copied()
    }

    /// La fonction `f` peut-elle affecter `nom` sans l'avoir lié (la variable
    /// est alors créée dans son bloc) ?
    pub fn ecriture_libre_permise(&self, f: usize, nom: &str) -> bool {
        !self.fonctions[f].recursive && self.liaisons.get(nom).is_none_or(|ou| ou.iter().all(|x| *x == Some(f)))
    }
}

/// D'où vient un appel : une fonction ou une instruction du niveau principal.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Appelant {
    Fonction(usize),
    Principal(usize),
}

struct Analyseur<'p> {
    index: HashMap<&'p str, usize>,
    liaisons: HashMap<&'p str, HashSet<Option<usize>>>,
    appels: HashMap<Appelant, Vec<(usize, usize)>>,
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
            let mut vus = HashSet::new();
            let mut avec_defaut: Option<&str> = None;
            for p in params {
                match &p.default {
                    Some(d) => {
                        avec_defaut = Some(&p.name);
                        defaut_compilable(p, d, *line)?;
                    }
                    None => {
                        if let Some(autre) = avec_defaut {
                            return Err(non_pris(*line, &format!(
                                "le paramètre « {} », sans valeur par défaut, après « {autre} », qui en a une", p.name)));
                        }
                    }
                }
                if !vus.insert(p.name.as_str()) {
                    return Err(Erreur::nouvelle(*line, format!("le paramètre « {} » apparaît deux fois.", p.name)));
                }
            }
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
            });
        }
    }

    let mut a = Analyseur { index, liaisons: HashMap::new(), appels: HashMap::new() };
    for (i, s) in programme.iter().enumerate() {
        match s {
            Stmt::FuncDef { body, params, .. } => {
                let f = a.index[s_nom(s)];
                for p in params {
                    if let Some(d) = &p.default {
                        a.expr(d, s.line(), Appelant::Fonction(f))?;
                    }
                    a.lier(&p.name, Some(f), s.line())?;
                }
                for x in body {
                    a.stmt(x, Some(f), Appelant::Fonction(f))?;
                }
            }
            _ => a.stmt(s, None, Appelant::Principal(i))?,
        }
    }

    // Appels : fermeture, récursion, appel avant définition.
    let fermeture = |depart: &[(usize, usize)]| -> HashSet<usize> {
        let mut vus = HashSet::new();
        let mut pile: Vec<usize> = depart.iter().map(|(f, _)| *f).collect();
        while let Some(f) = pile.pop() {
            if vus.insert(f) {
                if let Some(suivants) = a.appels.get(&Appelant::Fonction(f)) {
                    pile.extend(suivants.iter().map(|(g, _)| *g));
                }
            }
        }
        vus
    };
    for (f, fonction) in fonctions.iter_mut().enumerate() {
        let directs = a.appels.get(&Appelant::Fonction(f)).cloned().unwrap_or_default();
        fonction.recursive = fermeture(&directs).contains(&f);
    }
    for (i, s) in programme.iter().enumerate() {
        let Some(directs) = a.appels.get(&Appelant::Principal(i)) else { continue };
        for (f, ligne) in directs {
            for g in fermeture(&[(*f, *ligne)]) {
                if fonctions[g].indice > i {
                    let par = if g == *f { String::new() } else { format!(" (par « {} »)", fonctions[*f].nom) };
                    return Err(Erreur::nouvelle(
                        if *ligne > 0 { *ligne } else { s.line() },
                        format!("« {} » est appelée{par} avant sa définition (ligne {}) : la compilation demande de définir une fonction avant de l'appeler.",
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

    Ok(Analyse { fonctions, index: a.index, liaisons: a.liaisons })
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
    fn lier(&mut self, nom: &'p str, ou: Option<usize>, ligne: usize) -> Result<(), Erreur> {
        if self.index.contains_key(nom) {
            return Err(Erreur::nouvelle(ligne, format!(
                "« {nom} » est le nom d'une fonction : la compilation demande un autre nom pour la variable.")));
        }
        self.liaisons.entry(nom).or_default().insert(ou);
        Ok(())
    }

    fn bloc(&mut self, b: &'p [Stmt], ou: Option<usize>, appelant: Appelant) -> Result<(), Erreur> {
        for s in b {
            self.stmt(s, ou, appelant)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'p Stmt, ou: Option<usize>, appelant: Appelant) -> Result<(), Erreur> {
        let ligne = s.line();
        match s {
            Stmt::Print { expr, .. } | Stmt::Raise { expr, .. } | Stmt::Expr { expr, .. } => self.expr(expr, ligne, appelant),
            Stmt::VarDecl { name, value, .. } => {
                if let Some(v) = value {
                    self.expr(v, ligne, appelant)?;
                }
                self.lier(name, ou, ligne)
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(value, ligne, appelant)?;
                match target {
                    AssignTarget::Variable(n) => self.lier(n, ou, ligne),
                    AssignTarget::Index { obj, index } => {
                        self.expr(index, ligne, appelant)?;
                        self.expr(obj, ligne, appelant)
                    }
                    AssignTarget::Slice { obj, start, end, step } => {
                        self.expr(obj, ligne, appelant)?;
                        for e in [start, end, step].into_iter().flatten() {
                            self.expr(e, ligne, appelant)?;
                        }
                        Ok(())
                    }
                    AssignTarget::Attribute { attr, .. } => Err(non_pris(ligne, &format!("l'affectation à l'attribut « .{attr} »"))),
                }
            }
            Stmt::If { branches, else_body, .. } => {
                for (c, b) in branches {
                    self.expr(c, ligne, appelant)?;
                    self.bloc(b, ou, appelant)?;
                }
                if let Some(b) = else_body {
                    self.bloc(b, ou, appelant)?;
                }
                Ok(())
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond, ligne, appelant)?;
                self.bloc(body, ou, appelant)
            }
            Stmt::ForRange { var, start, end, step, body, .. } => {
                self.expr(start, ligne, appelant)?;
                self.expr(end, ligne, appelant)?;
                if let Some(p) = step {
                    self.expr(p, ligne, appelant)?;
                }
                self.lier(var, ou, ligne)?;
                self.bloc(body, ou, appelant)
            }
            Stmt::FuncDef { name, .. } => Err(Erreur::nouvelle(ligne, format!(
                "la fonction « {name} » est définie dans un bloc ou une fonction : la compilation demande de la définir au niveau principal."))),
            Stmt::Return { value, .. } => match value {
                Some(v) => self.expr(v, ligne, appelant),
                None => Ok(()),
            },
            Stmt::Break { .. } | Stmt::Continue { .. } => Ok(()),
            Stmt::ForEach { vars, iter_expr, body, .. } => {
                self.expr(iter_expr, ligne, appelant)?;
                for v in vars {
                    self.lier(v, ou, ligne)?;
                }
                self.bloc(body, ou, appelant)
            }
            Stmt::Try { body, handlers, finally_body, .. } => {
                self.bloc(body, ou, appelant)?;
                for h in handlers {
                    if let Some(e) = &h.err_var {
                        self.lier(e, ou, ligne)?;
                    }
                    self.bloc(&h.body, ou, appelant)?;
                }
                match finally_body {
                    Some(b) => self.bloc(b, ou, appelant),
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

    fn expr(&mut self, e: &'p Expr, ligne: usize, appelant: Appelant) -> Result<(), Erreur> {
        match e {
            Expr::Null | Expr::Bool(_) | Expr::Int(_) | Expr::Float(_) | Expr::Str(_) => Ok(()),
            Expr::Exact(n) if n.contains('/') => Err(non_pris(ligne, "une fraction exacte")),
            Expr::Exact(_) => Ok(()),
            Expr::Ident(n) => {
                if self.index.contains_key(n.as_str()) {
                    return Err(non_pris(ligne, &format!("la fonction « {n} » employée comme valeur")));
                }
                Ok(())
            }
            Expr::BinOp { left, op, right } | Expr::EntierBin { left, op, right } => {
                if *op == BinOp::Croix {
                    return Err(non_pris(ligne, "« × »"));
                }
                self.expr(left, ligne, appelant)?;
                self.expr(right, ligne, appelant)
            }
            Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) => self.expr(expr, ligne, appelant),
            Expr::Ternary { cond, then_val, else_val } => {
                self.expr(cond, ligne, appelant)?;
                self.expr(then_val, ligne, appelant)?;
                self.expr(else_val, ligne, appelant)
            }
            Expr::Call { name, args, line } => {
                let ligne_appel = if *line > 0 { *line } else { ligne };
                match self.index.get(name.as_str()) {
                    Some(&f) => self.appels.entry(appelant).or_default().push((f, ligne_appel)),
                    None if est_affichage(name) || fari_abi::predefinie::numero(name).is_some() => {}
                    None if predefinie_connue(name) => {
                        return Err(non_pris(ligne_appel, &format!("la fonction prédéfinie « {name} »")))
                    }
                    // Ni du programme ni prédéfinie : erreur à l'exécution de
                    // l'appel, comme dans l'interpréteur.
                    None => {}
                }
                for a in args {
                    self.expr(a, ligne, appelant)?;
                }
                Ok(())
            }
            Expr::List(elements) => {
                for e in elements {
                    self.expr(e, ligne, appelant)?;
                }
                Ok(())
            }
            Expr::Index { obj, index } => {
                self.expr(obj, ligne, appelant)?;
                self.expr(index, ligne, appelant)
            }
            Expr::Slice { obj, start, end, step } => {
                self.expr(obj, ligne, appelant)?;
                for e in [start, end, step].into_iter().flatten() {
                    self.expr(e, ligne, appelant)?;
                }
                Ok(())
            }
            Expr::MethodCall { obj, args, .. } => {
                self.expr(obj, ligne, appelant)?;
                for a in args {
                    self.expr(a, ligne, appelant)?;
                }
                Ok(())
            }
            Expr::Dict(paires) => {
                for (k, v) in paires {
                    self.expr(k, ligne, appelant)?;
                    self.expr(v, ligne, appelant)?;
                }
                Ok(())
            }
            Expr::CallExpr { .. } => Err(non_pris(ligne, "l'appel d'une valeur")),
            Expr::New { .. } => Err(non_pris(ligne, "« nouveau »")),
            Expr::Attr { attr, .. } => Err(non_pris(ligne, &format!("l'attribut « .{attr} »"))),
            Expr::Lambda { .. } => Err(non_pris(ligne, "les fonctions anonymes")),
            Expr::ListComp { expr, var, iter, cond } => {
                self.expr(iter, ligne, appelant)?;
                let ou = match appelant {
                    Appelant::Fonction(f) => Some(f),
                    Appelant::Principal(_) => None,
                };
                self.lier(var, ou, ligne)?;
                if let Some(c) = cond {
                    self.expr(c, ligne, appelant)?;
                }
                self.expr(expr, ligne, appelant)
            }
            Expr::DictComp { key, val, var, iter, cond } => {
                self.expr(iter, ligne, appelant)?;
                let ou = match appelant {
                    Appelant::Fonction(f) => Some(f),
                    Appelant::Principal(_) => None,
                };
                self.lier(var, ou, ligne)?;
                if let Some(c) = cond {
                    self.expr(c, ligne, appelant)?;
                }
                self.expr(key, ligne, appelant)?;
                self.expr(val, ligne, appelant)
            }
            Expr::Capture { .. } => Err(non_pris(ligne, "« $(…) »")),
            Expr::Format { spec, .. } => Err(non_pris(ligne, &format!("la mise en forme « {{…:{spec}}} »"))),
        }
    }
}
