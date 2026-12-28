//! Modules d'un programme compilé (`querre`). Chaque module est lu et
//! analysé pendant la compilation, puis intégré au programme à son premier
//! `querre`, au niveau principal : il s'exécute une seule fois, à ce moment,
//! comme dans l'interpréteur. Un module absent, une erreur de syntaxe dans
//! un module ou un import circulaire sont des erreurs de compilation.
//!
//! Les noms du niveau principal d'un module reçoivent une marque
//! (`nom` + U+0001 + numéro du module) : deux modules peuvent avoir chacun
//! leur `aide` ou leur `total`, et le programme qui les charge ne voit pas
//! leurs variables, sauf celles qu'il importe. La marque n'apparaît dans
//! aucun message (voir [`sans_marques`]).
//!
//! Règles, les mêmes dans l'interpréteur :
//! - `querre "m"` copie tous les noms du module dans le fichier qui l'importe,
//!   `querre a, b de "m"` ceux qu'il cite, `querre "m" comme M` donne le
//!   module lui-même (`M.x`, `M.f()`, `M.x <- v`) ;
//! - une fonction d'un module voit les variables de son module, quel que soit
//!   le fichier qui l'appelle, et les modifie pour tous ;
//! - un module ne voit pas les variables du fichier qui l'importe.
//!
//! Les lignes du code d'un module portent le numéro de son fichier dans leurs
//! bits de poids fort ([`BITS_LIGNE`]) : les erreurs citent le bon fichier.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use indexmap::IndexMap;

use super::analyse::{non_pris, Erreur};
use crate::ast::{AssignTarget, CatchHandler, Expr, Param, Stmt};

/// Bits de la ligne dans un numéro de ligne ; au-dessus : le fichier.
pub const BITS_LIGNE: u32 = fari_abi::BITS_LIGNE;
const MARQUE: char = '\u{1}';

/// Ligne dans son fichier.
pub fn ligne_vraie(ligne: usize) -> usize {
    ligne & ((1 << BITS_LIGNE) - 1)
}

/// Numéro du fichier d'une ligne (0 : le programme).
pub fn fichier_de(ligne: usize) -> usize {
    ligne >> BITS_LIGNE
}

/// Retire les marques de module d'un texte (message, nom de fonction…).
pub fn sans_marques(s: &str) -> String {
    if !s.contains(MARQUE) {
        return s.to_string();
    }
    let mut sortie = String::with_capacity(s.len());
    let mut car = s.chars().peekable();
    while let Some(c) = car.next() {
        if c == MARQUE {
            while car.peek().is_some_and(char::is_ascii_digit) {
                car.next();
            }
        } else {
            sortie.push(c);
        }
    }
    sortie
}

/// `nom` est-il une variable ou une fonction du niveau principal d'un
/// module ?
pub fn est_de_module(nom: &str) -> bool {
    nom.contains(MARQUE)
}

/// `nom` tel que le fichier numéro `fichier` l'écrit ; `None` pour un nom
/// d'un autre module (`M.x` ailleurs).
pub fn nom_dans_le_fichier(nom: &str, fichier: usize) -> Option<&str> {
    match nom.split_once(MARQUE) {
        None => Some(nom),
        Some((court, module)) => (module.parse() == Ok(fichier)).then_some(court),
    }
}

fn marquer(nom: &str, module: usize) -> String {
    format!("{nom}{MARQUE}{module}")
}

/// Ce qu'un nom désigne au niveau principal d'un fichier.
#[derive(Clone, Debug, PartialEq)]
enum Cible {
    /// Variable de ce fichier (nom marqué dans un module).
    Var(String),
    /// Fonction (définie dans ce fichier, ou importée : même nom marqué).
    Fonc(String),
    /// Module importé `comme`.
    Module(usize),
}

struct Unite {
    /// Chemin cité dans les messages (relatif au dossier courant de la
    /// compilation, comme dans l'interpréteur).
    chemin: String,
    /// Noms du niveau principal, après son exécution (dans l'ordre).
    ns: IndexMap<String, Cible>,
    /// Fonctions définies dans ce fichier (non importées).
    propres: HashSet<String>,
    /// Variables typées du niveau principal.
    typees: HashSet<String>,
    ast: Option<Vec<Stmt>>,
    emis: bool,
}

/// Programme dont les modules sont intégrés.
pub struct Integre {
    pub programme: Vec<Stmt>,
    /// Fichier de chaque numéro (0 : le programme).
    pub fichiers: Vec<String>,
}

/// Échec : l'erreur et les fichiers déjà numérotés (pour la citer).
pub struct Echec {
    pub erreur: Erreur,
    pub fichiers: Vec<String>,
}

struct Integrateur {
    unites: Vec<Unite>,
    index: HashMap<PathBuf, usize>,
    pile: Vec<usize>,
    /// Noms liés au niveau principal du programme (blocs compris) et ses
    /// fonctions : un module qui les emploie sans les définir ne les verrait
    /// pas dans l'interpréteur.
    lies_programme: HashSet<String>,
    /// Le programme ou un module définit-il `erreur` ?
    erreur_redefinie: bool,
}

/// Intègre les modules de `programme` (lu dans `fichier`).
pub fn integrer(programme: Vec<Stmt>, fichier: &str) -> Result<Integre, Echec> {
    let mut it = Integrateur {
        unites: Vec::new(),
        index: HashMap::new(),
        pile: Vec::new(),
        lies_programme: HashSet::new(),
        erreur_redefinie: false,
    };
    if !programme.iter().any(contient_import) {
        return Ok(Integre { programme, fichiers: vec![fichier.to_string()] });
    }
    let r = it.tout(programme, fichier);
    let fichiers = it.unites.iter().map(|u| u.chemin.clone()).collect();
    match r {
        Ok(programme) => Ok(Integre { programme, fichiers }),
        Err(erreur) => Err(Echec { erreur, fichiers }),
    }
}

fn contient_import(s: &Stmt) -> bool {
    let mut trouve = false;
    parcourir_stmt(s, &mut |s| trouve |= matches!(s, Stmt::Import { .. }));
    trouve
}

impl Integrateur {
    fn tout(&mut self, programme: Vec<Stmt>, fichier: &str) -> Result<Vec<Stmt>, Erreur> {
        for s in &programme {
            noms_niveau(s, &mut self.lies_programme);
        }
        self.unites.push(Unite {
            chemin: fichier.to_string(),
            ns: IndexMap::new(),
            propres: HashSet::new(),
            typees: HashSet::new(),
            ast: Some(programme),
            emis: true,
        });
        self.index.insert(cle(fichier), 0);
        self.pile.push(0);
        self.scanner(0)?;
        self.pile.pop();
        self.erreur_redefinie = self.unites.iter().any(|u| u.ns.contains_key("erreur"));
        let mut sortie = Vec::new();
        self.emettre(0, &mut sortie)?;
        Ok(sortie)
    }

    fn decalage(k: usize, ligne: usize) -> usize {
        ligne | (k << BITS_LIGNE)
    }

    /// Module `nom` importé par l'unité `k` (ligne `ligne`, déjà décalée) :
    /// lu et scanné à son premier import.
    fn module(&mut self, k: usize, nom: &str, ligne: usize) -> Result<usize, Erreur> {
        let chemin = crate::paquet::chemin_depuis(Some(&self.unites[k].chemin), nom);
        let c = cle(&chemin);
        if let Some(&j) = self.index.get(&c) {
            if self.pile.contains(&j) {
                let debut = self.pile.iter().position(|&x| x == j).unwrap_or(0);
                let mut chaine: Vec<&str> = self.pile[debut..].iter().map(|&x| self.unites[x].chemin.as_str()).collect();
                chaine.push(&self.unites[j].chemin);
                return Err(Erreur::nouvelle(ligne, crate::paquet::message_circulaire(&chaine)));
            }
            return Ok(j);
        }
        let source = std::fs::read_to_string(&chemin)
            .map_err(|_| Erreur::nouvelle(ligne, format!("'querre': impossible de lire '{chemin}'.")))?;
        let j = self.unites.len();
        if j >= 1 << (usize::BITS - BITS_LIGNE).min(10) {
            return Err(non_pris(ligne, "plus de 1023 modules"));
        }
        self.unites.push(Unite {
            chemin: chemin.clone(),
            ns: IndexMap::new(),
            propres: HashSet::new(),
            typees: HashSet::new(),
            ast: None,
            emis: false,
        });
        self.index.insert(c, j);
        let mut ast = crate::parser::parse(&source)
            .map_err(|e| Erreur::nouvelle(Self::decalage(j, e.line.unwrap_or(0)), e.message))?;
        let mut trop = None;
        for s in &mut ast {
            decaler_stmt(s, j, &mut trop);
        }
        if let Some(l) = trop {
            return Err(non_pris(Self::decalage(j, 0), &format!("un module de plus de {} lignes (ligne {l})", (1 << BITS_LIGNE) - 1)));
        }
        self.unites[j].ast = Some(ast);
        self.pile.push(j);
        self.scanner(j)?;
        self.pile.pop();
        Ok(j)
    }

    /// Noms du niveau principal de l'unité `k`, modules importés compris.
    fn scanner(&mut self, k: usize) -> Result<(), Erreur> {
        let ast = self.unites[k].ast.take().unwrap_or_default();
        let r = self.scanner_stmts(k, &ast);
        self.unites[k].ast = Some(ast);
        r
    }

    fn scanner_stmts(&mut self, k: usize, ast: &[Stmt]) -> Result<(), Erreur> {
        for s in ast {
            // Pas de `querre` hors du niveau principal.
            if !matches!(s, Stmt::Import { .. }) {
                let mut imbrique = None;
                parcourir_stmt(s, &mut |s| {
                    if let Stmt::Import { line, .. } = s {
                        imbrique.get_or_insert(*line);
                    }
                });
                if let Some(l) = imbrique {
                    return Err(non_pris(l, "« querre » dans un bloc ou une fonction (la compilation le demande au niveau principal du fichier)"));
                }
            }
            match s {
                Stmt::VarDecl { name, type_ann, line, .. } => {
                    self.lier(k, name, false, *line)?;
                    if type_ann.is_some() {
                        self.unites[k].typees.insert(name.clone());
                    }
                }
                Stmt::Assign { target: AssignTarget::Variable(n), line, .. } => self.lier(k, n, false, *line)?,
                Stmt::Unpack { names, line, .. } => {
                    for n in names {
                        self.lier(k, n, false, *line)?;
                    }
                }
                Stmt::FuncDef { name, line, .. } => {
                    self.lier(k, name, true, *line)?;
                    self.unites[k].propres.insert(name.clone());
                }
                Stmt::Import { module, alias, only, line } => {
                    let j = self.module(k, module, *line)?;
                    let noms: Vec<(String, Cible)> = match (alias, only) {
                        (Some(m), _) => vec![(m.clone(), Cible::Module(j))],
                        (None, Some(choisis)) => {
                            let mut v = Vec::new();
                            for n in choisis {
                                let c = self.unites[j].ns.get(n).cloned().ok_or_else(|| Erreur::nouvelle(
                                    *line, format!("'querre': '{n}' introuvable dans '{}'.", self.unites[j].chemin)))?;
                                v.push((n.clone(), c));
                            }
                            v
                        }
                        (None, None) => self.unites[j].ns.iter().map(|(n, c)| (n.clone(), c.clone())).collect(),
                    };
                    for (n, c) in noms {
                        let c = match c {
                            // Variable : copiée dans ce fichier.
                            Cible::Var(_) => Cible::Var(self.nom_propre(k, &n)),
                            autre => autre,
                        };
                        match self.unites[k].ns.get(&n) {
                            Some(ancienne) if *ancienne != c && !matches!((ancienne, &c), (Cible::Var(_), Cible::Var(_))) => {
                                return Err(non_pris(*line, &format!(
                                    "« {n} » défini deux fois au niveau principal de « {} », par « querre » et autrement",
                                    self.unites[k].chemin)));
                            }
                            _ => {}
                        }
                        self.unites[k].ns.insert(n, c);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Nom d'une variable ou fonction propre à l'unité `k`.
    fn nom_propre(&self, k: usize, nom: &str) -> String {
        if k == 0 { nom.to_string() } else { marquer(nom, k) }
    }

    /// `nom` lié au niveau principal de `k` (variable ou fonction).
    fn lier(&mut self, k: usize, nom: &str, fonction: bool, ligne: usize) -> Result<(), Erreur> {
        let propre = self.nom_propre(k, nom);
        match self.unites[k].ns.get(nom) {
            Some(Cible::Var(_)) | None => {}
            Some(Cible::Fonc(s)) if *s == propre => {}
            Some(_) => {
                return Err(non_pris(ligne, &format!(
                    "redéfinir « {nom} », importé par « querre », au niveau principal de « {} »",
                    self.unites[k].chemin)));
            }
        }
        let c = if fonction { Cible::Fonc(propre) } else {
            match self.unites[k].ns.get(nom) {
                Some(Cible::Fonc(s)) => Cible::Fonc(s.clone()),
                _ => Cible::Var(propre),
            }
        };
        self.unites[k].ns.insert(nom.to_string(), c);
        Ok(())
    }

    /// Code de l'unité `k`, renommé, ses modules intégrés à leur premier
    /// `querre`.
    fn emettre(&mut self, k: usize, sortie: &mut Vec<Stmt>) -> Result<(), Erreur> {
        self.unites[k].emis = true;
        let ast = self.unites[k].ast.take().unwrap_or_default();
        for mut s in ast {
            if let Stmt::Import { module, alias, only, line } = &s {
                let j = self.module(k, module, *line)?;
                if !self.unites[j].emis {
                    self.emettre(j, sortie)?;
                }
                if alias.is_none() {
                    // Copie des variables importées.
                    let noms: Vec<String> = match only {
                        Some(choisis) => choisis.clone(),
                        None => self.unites[j].ns.keys().cloned().collect(),
                    };
                    for n in noms {
                        if let Some(Cible::Var(source)) = self.unites[j].ns.get(&n) {
                            sortie.push(Stmt::VarDecl {
                                name: self.nom_propre(k, &n),
                                type_ann: None,
                                value: Some(Expr::Ident(source.clone())),
                                line: *line,
                            });
                        }
                    }
                }
                continue;
            }
            let mut r = Renommeur { it: self, k, portees: Vec::new(), fonctions: 0, ligne: s.line() };
            r.stmt(&mut s)?;
            sortie.push(s);
        }
        Ok(())
    }
}

fn cle(chemin: &str) -> PathBuf {
    std::fs::canonicalize(chemin).unwrap_or_else(|_| PathBuf::from(chemin))
}

/// Renommage du code d'une unité.
struct Renommeur<'a> {
    it: &'a Integrateur,
    k: usize,
    /// Noms liés dans les blocs ouverts (fonctions, boucles, blocs du niveau
    /// principal), du plus extérieur au plus intérieur.
    portees: Vec<HashSet<String>>,
    /// Profondeur de fonctions (0 : niveau principal du fichier).
    fonctions: usize,
    ligne: usize,
}

enum Nom {
    /// Inchangé (variable locale, nom libre, fonction prédéfinie).
    Garde,
    Renomme(String),
    Module(usize),
}

impl Renommeur<'_> {
    fn unite(&self) -> &Unite {
        &self.it.unites[self.k]
    }

    fn resoudre(&self, n: &str) -> Result<Nom, Erreur> {
        if self.portees.iter().any(|p| p.contains(n)) {
            // Local : marqué au niveau principal d'un module (bloc), gardé
            // dans une fonction.
            return Ok(if self.fonctions == 0 && self.k > 0 { Nom::Renomme(marquer(n, self.k)) } else { Nom::Garde });
        }
        match self.unite().ns.get(n) {
            Some(Cible::Var(s) | Cible::Fonc(s)) => Ok(if s == n { Nom::Garde } else { Nom::Renomme(s.clone()) }),
            Some(Cible::Module(j)) => Ok(Nom::Module(*j)),
            None if self.k > 0 && self.fonctions == 0 => {
                let mut lies = HashSet::new();
                for s in self.unite().ast.iter().flatten() {
                    noms_niveau(s, &mut lies);
                }
                if lies.contains(n) {
                    Ok(Nom::Renomme(marquer(n, self.k)))
                } else if self.it.lies_programme.contains(n) {
                    Err(Erreur::nouvelle(self.ligne, format!(
                        "« {n} » n'est pas défini dans « {} » : un module ne voit pas les variables du programme qui le charge.",
                        self.unite().chemin)))
                } else {
                    Ok(Nom::Garde)
                }
            }
            None => Ok(Nom::Garde),
        }
    }

    fn module_comme_valeur(&self, n: &str) -> Erreur {
        non_pris(self.ligne, &format!("le module « {n} » employé comme une valeur (seuls « {n}.nom » et « {n}.fonction(…) » se compilent)"))
    }

    /// Référence à une variable ou une fonction.
    fn nom(&self, n: &mut String) -> Result<(), Erreur> {
        match self.resoudre(n)? {
            Nom::Garde => Ok(()),
            Nom::Renomme(s) => { *n = s; Ok(()) }
            Nom::Module(_) => Err(self.module_comme_valeur(n)),
        }
    }

    /// Liaison locale (`quet`, boucle, `si damno e`…) : au niveau principal
    /// d'un fichier, hors bloc, c'est une variable du fichier.
    fn lier(&mut self, n: &mut String) -> Result<(), Erreur> {
        if let Some(p) = self.portees.last_mut() {
            p.insert(n.clone());
        }
        self.nom(n)
    }

    /// Affectation d'une variable existante (ou création).
    fn affecter(&self, n: &mut String) -> Result<(), Erreur> {
        if !self.portees.iter().any(|p| p.contains(n.as_str())) {
            if let Some(Cible::Fonc(s)) = self.unite().ns.get(n.as_str()) {
                if !self.unite().propres.contains(n.as_str()) {
                    return Err(non_pris(self.ligne, &format!("réaffecter « {n} », fonction importée par « querre » ({})", nom_affiche(s))));
                }
            }
        }
        self.nom(n)
    }

    fn bloc(&mut self, b: &mut [Stmt]) -> Result<(), Erreur> {
        self.portees.push(HashSet::new());
        let r = b.iter_mut().try_for_each(|s| self.stmt(s));
        self.portees.pop();
        r
    }

    fn fonction(&mut self, params: &mut [Param], corps: &mut [Stmt]) -> Result<(), Erreur> {
        self.fonctions += 1;
        self.portees.push(HashSet::new());
        let mut r = Ok(());
        for p in params.iter_mut() {
            if let Some(d) = &mut p.default {
                r = r.and_then(|_| self.expr(d));
            }
            self.portees.last_mut().expect("portée").insert(p.name.clone());
        }
        let r = r.and_then(|_| corps.iter_mut().try_for_each(|s| self.stmt(s)));
        self.portees.pop();
        self.fonctions -= 1;
        r
    }

    fn stmt(&mut self, s: &mut Stmt) -> Result<(), Erreur> {
        let ancienne = self.ligne;
        self.ligne = s.line();
        let r = self.stmt_sans_ligne(s);
        self.ligne = ancienne;
        r
    }

    fn stmt_sans_ligne(&mut self, s: &mut Stmt) -> Result<(), Erreur> {
        match s {
            Stmt::Print { expr, .. } | Stmt::Expr { expr, .. } | Stmt::Raise { expr, .. } => self.expr(expr),
            Stmt::VarDecl { name, value, .. } => {
                if let Some(v) = value {
                    self.expr(v)?;
                }
                self.lier(name)
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(value)?;
                match target {
                    AssignTarget::Variable(n) => self.affecter(n),
                    AssignTarget::Index { obj, index } => {
                        self.expr(obj)?;
                        self.expr(index)
                    }
                    AssignTarget::Attribute { obj, attr } => {
                        if let Some(j) = self.module_de(obj)? {
                            let u = &self.it.unites[j];
                            match u.ns.get(attr.as_str()) {
                                Some(Cible::Var(v)) if !u.typees.contains(attr.as_str()) => {
                                    *target = AssignTarget::Variable(v.clone());
                                    Ok(())
                                }
                                Some(Cible::Var(_)) => Err(non_pris(self.ligne, &format!(
                                    "l'affectation « .{attr} » d'une variable typée de module"))),
                                Some(_) => Err(non_pris(self.ligne, &format!("l'affectation « .{attr} » d'une fonction de module"))),
                                None => Err(non_pris(self.ligne, &format!(
                                    "l'affectation « .{attr} » : « {attr} » n'est pas défini dans « {} »", u.chemin))),
                            }
                        } else {
                            self.expr(obj)
                        }
                    }
                    AssignTarget::Slice { obj, start, end, step } => {
                        self.expr(obj)?;
                        for e in [start, end, step].into_iter().flatten() {
                            self.expr(e)?;
                        }
                        Ok(())
                    }
                }
            }
            Stmt::If { branches, else_body, .. } => {
                for (c, b) in branches {
                    self.expr(c)?;
                    self.bloc(b)?;
                }
                if let Some(b) = else_body {
                    self.bloc(b)?;
                }
                Ok(())
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond)?;
                self.bloc(body)
            }
            Stmt::ForEach { vars, iter_expr, body, .. } => {
                self.expr(iter_expr)?;
                self.portees.push(HashSet::new());
                let mut r = vars.iter_mut().try_for_each(|v| self.lier(v));
                r = r.and_then(|_| body.iter_mut().try_for_each(|s| self.stmt(s)));
                self.portees.pop();
                r
            }
            Stmt::ForRange { var, start, end, step, body, .. } => {
                self.expr(start)?;
                self.expr(end)?;
                if let Some(p) = step {
                    self.expr(p)?;
                }
                self.portees.push(HashSet::new());
                let mut r = self.lier(var);
                r = r.and_then(|_| body.iter_mut().try_for_each(|s| self.stmt(s)));
                self.portees.pop();
                r
            }
            Stmt::FuncDef { name, params, body, .. } => {
                self.lier(name)?;
                self.fonction(params, body)
            }
            Stmt::ClassDef { .. } | Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Shell { .. } => Ok(()),
            Stmt::Return { value, .. } => value.as_mut().map_or(Ok(()), |v| self.expr(v)),
            Stmt::Try { body, handlers, finally_body, .. } => {
                self.bloc(body)?;
                for CatchHandler { err_var, body } in handlers {
                    self.portees.push(HashSet::new());
                    let mut r = err_var.as_mut().map_or(Ok(()), |v| self.lier(v));
                    r = r.and_then(|_| body.iter_mut().try_for_each(|s| self.stmt(s)));
                    self.portees.pop();
                    r?;
                }
                finally_body.as_mut().map_or(Ok(()), |b| self.bloc(b))
            }
            Stmt::Import { line, .. } => Err(non_pris(*line, "« querre » ici")),
            Stmt::Unpack { names, value, .. } => {
                self.expr(value)?;
                names.iter_mut().try_for_each(|n| self.lier(n))
            }
            Stmt::Global { names, .. } => names.iter_mut().try_for_each(|n| self.nom(n)),
        }
    }

    /// Module que désigne `e` (`M`, `M.N`), s'il en désigne un.
    fn module_de(&self, e: &Expr) -> Result<Option<usize>, Erreur> {
        match e {
            Expr::Ident(n) => match self.resoudre(n)? {
                Nom::Module(j) => Ok(Some(j)),
                _ => Ok(None),
            },
            Expr::Attr { obj, attr } => match self.module_de(obj)? {
                Some(j) => match self.it.unites[j].ns.get(attr.as_str()) {
                    Some(Cible::Module(i)) => Ok(Some(*i)),
                    _ => Ok(None),
                },
                None => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// Erreur à l'exécution, à la ligne en cours, comme l'interpréteur.
    fn erreur_executee(&self, message: String, ligne: usize) -> Result<Expr, Erreur> {
        if self.it.erreur_redefinie {
            return Err(non_pris(ligne, &format!("« {message} » dans un programme qui définit « erreur »")));
        }
        Ok(Expr::Call { name: "erreur".into(), args: vec![Expr::Str(message)], line: ligne })
    }

    fn expr(&mut self, e: &mut Expr) -> Result<(), Erreur> {
        match e {
            Expr::Null | Expr::Bool(_) | Expr::Int(_) | Expr::Float(_) | Expr::Exact(_) | Expr::Str(_) | Expr::Capture { .. } => Ok(()),
            Expr::Ident(n) => self.nom(n),
            Expr::List(l) => l.iter_mut().try_for_each(|x| self.expr(x)),
            Expr::Dict(d) => d.iter_mut().try_for_each(|(a, b)| { self.expr(a)?; self.expr(b) }),
            Expr::BinOp { left, right, .. } | Expr::EntierBin { left, right, .. } => {
                self.expr(left)?;
                self.expr(right)
            }
            Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) | Expr::Format { expr, .. } => self.expr(expr),
            Expr::Call { name, args, line } => {
                args.iter_mut().try_for_each(|a| self.expr(a))?;
                let ancienne = std::mem::replace(&mut self.ligne, *line);
                let r = self.nom(name);
                self.ligne = ancienne;
                r
            }
            Expr::CallExpr { callee, args, .. } => {
                self.expr(callee)?;
                args.iter_mut().try_for_each(|a| self.expr(a))
            }
            Expr::New { args, .. } => args.iter_mut().try_for_each(|a| self.expr(a)),
            Expr::MethodCall { obj, method, args, line } => {
                args.iter_mut().try_for_each(|a| self.expr(a))?;
                let Some(j) = self.module_de(obj)? else { return self.expr(obj) };
                let line = *line;
                let u = &self.it.unites[j];
                *e = match u.ns.get(method.as_str()) {
                    Some(Cible::Fonc(f)) => Expr::Call { name: f.clone(), args: std::mem::take(args), line },
                    Some(Cible::Var(_)) => return Err(non_pris(line, &format!(
                        "l'appel « .{method}(…) » d'une variable de module (seules ses fonctions s'appellent ainsi)"))),
                    Some(Cible::Module(_)) => return Err(non_pris(line, &format!("l'appel « .{method}(…) » d'un module"))),
                    None => {
                        if !u.ns.is_empty() && crate::error::suggest(method, u.ns.keys().map(String::as_str)).is_some() {
                            return Err(Erreur::nouvelle(line, format!(
                                "« {method} » n'est pas défini dans « {} ».", u.chemin)));
                        }
                        self.erreur_executee(format!("Méthode ou attribut '{method}' introuvable sur 'module'."), line)?
                    }
                };
                Ok(())
            }
            Expr::Index { obj, index } => {
                self.expr(obj)?;
                self.expr(index)
            }
            Expr::Attr { obj, attr } => {
                let Some(j) = self.module_de(obj)? else { return self.expr(obj) };
                let u = &self.it.unites[j];
                *e = match u.ns.get(attr.as_str()) {
                    Some(Cible::Var(v) | Cible::Fonc(v)) => Expr::Ident(v.clone()),
                    Some(Cible::Module(_)) => return Err(self.module_comme_valeur(attr)),
                    None => self.erreur_executee(format!("Attribut '{attr}' introuvable."), self.ligne)?,
                };
                Ok(())
            }
            Expr::Lambda { params, body, .. } => self.fonction(params, body),
            Expr::Ternary { cond, then_val, else_val } => {
                self.expr(cond)?;
                self.expr(then_val)?;
                self.expr(else_val)
            }
            Expr::Slice { obj, start, end, step } => {
                self.expr(obj)?;
                for b in [start, end, step].into_iter().flatten() {
                    self.expr(b)?;
                }
                Ok(())
            }
            Expr::ListComp { expr, var, iter, cond } => {
                self.expr(iter)?;
                self.portees.push(HashSet::from([var.clone()]));
                let mut r = self.lier(var);
                r = r.and_then(|_| self.expr(expr));
                if let Some(c) = cond {
                    r = r.and_then(|_| self.expr(c));
                }
                self.portees.pop();
                r
            }
            Expr::DictComp { key, val, var, iter, cond } => {
                self.expr(iter)?;
                self.portees.push(HashSet::from([var.clone()]));
                let mut r = self.lier(var);
                r = r.and_then(|_| self.expr(key)).and_then(|_| self.expr(val));
                if let Some(c) = cond {
                    r = r.and_then(|_| self.expr(c));
                }
                self.portees.pop();
                r
            }
        }
    }
}

fn nom_affiche(nom: &str) -> String {
    sans_marques(nom)
}

/// Noms liés par le code du niveau principal d'un fichier (blocs compris,
/// corps de fonctions exclus), noms des fonctions compris.
fn noms_niveau(s: &Stmt, sortie: &mut HashSet<String>) {
    match s {
        Stmt::VarDecl { name, .. } | Stmt::FuncDef { name, .. } => { sortie.insert(name.clone()); }
        Stmt::Assign { target: AssignTarget::Variable(n), .. } => { sortie.insert(n.clone()); }
        Stmt::Unpack { names, .. } => sortie.extend(names.iter().cloned()),
        Stmt::ForEach { vars, body, .. } => {
            sortie.extend(vars.iter().cloned());
            body.iter().for_each(|s| noms_niveau(s, sortie));
        }
        Stmt::ForRange { var, body, .. } => {
            sortie.insert(var.clone());
            body.iter().for_each(|s| noms_niveau(s, sortie));
        }
        Stmt::If { branches, else_body, .. } => {
            branches.iter().flat_map(|(_, b)| b).chain(else_body.iter().flatten()).for_each(|s| noms_niveau(s, sortie));
        }
        Stmt::While { body, .. } => body.iter().for_each(|s| noms_niveau(s, sortie)),
        Stmt::Try { body, handlers, finally_body, .. } => {
            body.iter().for_each(|s| noms_niveau(s, sortie));
            for h in handlers {
                if let Some(v) = &h.err_var {
                    sortie.insert(v.clone());
                }
                h.body.iter().for_each(|s| noms_niveau(s, sortie));
            }
            finally_body.iter().flatten().for_each(|s| noms_niveau(s, sortie));
        }
        Stmt::Import { alias: Some(m), .. } => { sortie.insert(m.clone()); }
        Stmt::Import { only: Some(n), .. } => sortie.extend(n.iter().cloned()),
        _ => {}
    }
}

/// Appelle `f` sur `s` et toutes les instructions qu'il contient (corps de
/// fonctions et de fonctions anonymes compris).
fn parcourir_stmt(s: &Stmt, f: &mut dyn FnMut(&Stmt)) {
    f(s);
    let bloc = |b: &[Stmt], f: &mut dyn FnMut(&Stmt)| {
        for s in b {
            parcourir_stmt(s, f);
        }
    };
    match s {
        Stmt::If { branches, else_body, .. } => {
            for (c, b) in branches {
                parcourir_expr(c, f);
                bloc(b, f);
            }
            if let Some(b) = else_body {
                bloc(b, f);
            }
        }
        Stmt::While { cond, body, .. } => {
            parcourir_expr(cond, f);
            bloc(body, f);
        }
        Stmt::ForEach { iter_expr, body, .. } => {
            parcourir_expr(iter_expr, f);
            bloc(body, f);
        }
        Stmt::ForRange { start, end, step, body, .. } => {
            parcourir_expr(start, f);
            parcourir_expr(end, f);
            if let Some(p) = step {
                parcourir_expr(p, f);
            }
            bloc(body, f);
        }
        Stmt::FuncDef { params, body, .. } => {
            params.iter().filter_map(|p| p.default.as_ref()).for_each(|d| parcourir_expr(d, f));
            bloc(body, f);
        }
        Stmt::ClassDef { methods, .. } => methods.iter().for_each(|m| bloc(&m.body, f)),
        Stmt::Try { body, handlers, finally_body, .. } => {
            bloc(body, f);
            handlers.iter().for_each(|h| bloc(&h.body, f));
            if let Some(b) = finally_body {
                bloc(b, f);
            }
        }
        Stmt::Print { expr, .. } | Stmt::Expr { expr, .. } | Stmt::Raise { expr, .. } => parcourir_expr(expr, f),
        Stmt::VarDecl { value: Some(v), .. } | Stmt::Return { value: Some(v), .. } => parcourir_expr(v, f),
        Stmt::Assign { value, .. } | Stmt::Unpack { value, .. } => parcourir_expr(value, f),
        _ => {}
    }
}

/// Instructions contenues dans les fonctions anonymes de `e`.
fn parcourir_expr(e: &Expr, f: &mut dyn FnMut(&Stmt)) {
    let sous = |x: &Expr, f: &mut dyn FnMut(&Stmt)| parcourir_expr(x, f);
    match e {
        Expr::Lambda { params, body, .. } => {
            params.iter().filter_map(|p| p.default.as_ref()).for_each(|d| sous(d, f));
            for s in body {
                parcourir_stmt(s, f);
            }
        }
        Expr::List(l) => l.iter().for_each(|x| sous(x, f)),
        Expr::Dict(d) => d.iter().for_each(|(a, b)| { sous(a, f); sous(b, f) }),
        Expr::BinOp { left, right, .. } | Expr::EntierBin { left, right, .. } => { sous(left, f); sous(right, f) }
        Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) | Expr::Format { expr, .. } => sous(expr, f),
        Expr::Call { args, .. } | Expr::New { args, .. } => args.iter().for_each(|a| sous(a, f)),
        Expr::CallExpr { callee, args, .. } => { sous(callee, f); args.iter().for_each(|a| sous(a, f)) }
        Expr::MethodCall { obj, args, .. } => { sous(obj, f); args.iter().for_each(|a| sous(a, f)) }
        Expr::Index { obj, index } => { sous(obj, f); sous(index, f) }
        Expr::Attr { obj, .. } => sous(obj, f),
        Expr::Ternary { cond, then_val, else_val } => { sous(cond, f); sous(then_val, f); sous(else_val, f) }
        Expr::Slice { obj, start, end, step } => {
            sous(obj, f);
            [start, end, step].into_iter().flatten().for_each(|b| sous(b, f));
        }
        Expr::ListComp { expr, iter, cond, .. } => {
            sous(expr, f);
            sous(iter, f);
            if let Some(c) = cond { sous(c, f) }
        }
        Expr::DictComp { key, val, iter, cond, .. } => {
            sous(key, f);
            sous(val, f);
            sous(iter, f);
            if let Some(c) = cond { sous(c, f) }
        }
        _ => {}
    }
}

/// Décale les lignes du code du module `k` ; `trop` : première ligne trop
/// grande.
fn decaler_stmt(s: &mut Stmt, k: usize, trop: &mut Option<usize>) {
    let mut d = |l: &mut usize| {
        if *l >= 1 << BITS_LIGNE {
            trop.get_or_insert(*l);
        }
        *l = ligne_vraie(*l) | (k << BITS_LIGNE);
    };
    decaler_stmt_avec(s, &mut d);
}

fn decaler_stmt_avec(s: &mut Stmt, d: &mut dyn FnMut(&mut usize)) {
    let bloc = |b: &mut Vec<Stmt>, d: &mut dyn FnMut(&mut usize)| b.iter_mut().for_each(|s| decaler_stmt_avec(s, d));
    match s {
        Stmt::Print { expr, line } | Stmt::Expr { expr, line } | Stmt::Raise { expr, line } => {
            d(line);
            decaler_expr(expr, d);
        }
        Stmt::VarDecl { value, line, .. } | Stmt::Return { value, line } => {
            d(line);
            if let Some(v) = value {
                decaler_expr(v, d);
            }
        }
        Stmt::Assign { target, value, line } => {
            d(line);
            decaler_expr(value, d);
            match target {
                AssignTarget::Variable(_) => {}
                AssignTarget::Index { obj, index } => { decaler_expr(obj, d); decaler_expr(index, d) }
                AssignTarget::Attribute { obj, .. } => decaler_expr(obj, d),
                AssignTarget::Slice { obj, start, end, step } => {
                    decaler_expr(obj, d);
                    [start, end, step].into_iter().flatten().for_each(|e| decaler_expr(e, d));
                }
            }
        }
        Stmt::If { branches, else_body, line } => {
            d(line);
            for (c, b) in branches {
                decaler_expr(c, d);
                bloc(b, d);
            }
            if let Some(b) = else_body {
                bloc(b, d);
            }
        }
        Stmt::While { cond, body, line } => {
            d(line);
            decaler_expr(cond, d);
            bloc(body, d);
        }
        Stmt::ForEach { iter_expr, body, line, .. } => {
            d(line);
            decaler_expr(iter_expr, d);
            bloc(body, d);
        }
        Stmt::ForRange { start, end, step, body, line, .. } => {
            d(line);
            decaler_expr(start, d);
            decaler_expr(end, d);
            if let Some(p) = step {
                decaler_expr(p, d);
            }
            bloc(body, d);
        }
        Stmt::FuncDef { params, body, line, .. } => {
            d(line);
            params.iter_mut().filter_map(|p| p.default.as_mut()).for_each(|e| decaler_expr(e, d));
            bloc(body, d);
        }
        Stmt::ClassDef { methods, line, .. } => {
            d(line);
            for m in methods {
                m.params.iter_mut().filter_map(|p| p.default.as_mut()).for_each(|e| decaler_expr(e, d));
                bloc(&mut m.body, d);
            }
        }
        Stmt::Try { body, handlers, finally_body, line } => {
            d(line);
            bloc(body, d);
            handlers.iter_mut().for_each(|h| bloc(&mut h.body, d));
            if let Some(b) = finally_body {
                bloc(b, d);
            }
        }
        Stmt::Unpack { value, line, .. } => {
            d(line);
            decaler_expr(value, d);
        }
        Stmt::Break { line } | Stmt::Continue { line } | Stmt::Import { line, .. } | Stmt::Global { line, .. } | Stmt::Shell { line, .. } => d(line),
    }
}

fn decaler_expr(e: &mut Expr, d: &mut dyn FnMut(&mut usize)) {
    match e {
        Expr::Call { args, line, .. } | Expr::New { args, line, .. } => {
            d(line);
            args.iter_mut().for_each(|a| decaler_expr(a, d));
        }
        Expr::CallExpr { callee, args, line } => {
            d(line);
            decaler_expr(callee, d);
            args.iter_mut().for_each(|a| decaler_expr(a, d));
        }
        Expr::MethodCall { obj, args, line, .. } => {
            d(line);
            decaler_expr(obj, d);
            args.iter_mut().for_each(|a| decaler_expr(a, d));
        }
        Expr::Capture { line, .. } => d(line),
        Expr::Lambda { params, body, .. } => {
            params.iter_mut().filter_map(|p| p.default.as_mut()).for_each(|e| decaler_expr(e, d));
            body.iter_mut().for_each(|s| decaler_stmt_avec(s, d));
        }
        Expr::List(l) => l.iter_mut().for_each(|x| decaler_expr(x, d)),
        Expr::Dict(p) => p.iter_mut().for_each(|(a, b)| { decaler_expr(a, d); decaler_expr(b, d) }),
        Expr::BinOp { left, right, .. } | Expr::EntierBin { left, right, .. } => { decaler_expr(left, d); decaler_expr(right, d) }
        Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) | Expr::Format { expr, .. } => decaler_expr(expr, d),
        Expr::Index { obj, index } => { decaler_expr(obj, d); decaler_expr(index, d) }
        Expr::Attr { obj, .. } => decaler_expr(obj, d),
        Expr::Ternary { cond, then_val, else_val } => {
            decaler_expr(cond, d);
            decaler_expr(then_val, d);
            decaler_expr(else_val, d);
        }
        Expr::Slice { obj, start, end, step } => {
            decaler_expr(obj, d);
            [start, end, step].into_iter().flatten().for_each(|b| decaler_expr(b, d));
        }
        Expr::ListComp { expr, iter, cond, .. } => {
            decaler_expr(expr, d);
            decaler_expr(iter, d);
            if let Some(c) = cond {
                decaler_expr(c, d);
            }
        }
        Expr::DictComp { key, val, iter, cond, .. } => {
            decaler_expr(key, d);
            decaler_expr(val, d);
            decaler_expr(iter, d);
            if let Some(c) = cond {
                decaler_expr(c, d);
            }
        }
        _ => {}
    }
}
