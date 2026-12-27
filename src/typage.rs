//! Sous-ensemble typé de Fari : types statiques des expressions.
//!
//! Annotations : `quet x: entier <- 5`, `savir f(n: entier) rend entier:`.
//! Les types `entier`, `reel`, `bool` et `texte` sont **statiques** : une
//! variable ou un paramètre ainsi annoté garde ce type (chaque affectation est
//! vérifiée à l'exécution), le résultat d'une fonction `rend T` aussi. Les
//! autres annotations (`nombre`, `quelconque`, un archet…) sont vérifiées
//! mais laissent la valeur dynamique.
//!
//! **Entiers typés (64 bits).** Une opération `+ - * // % **`, ou `-x`, dont
//! les deux opérandes sont des entiers typés — ou un entier typé et un entier
//! écrit en chiffres — se calcule sur 64 bits : un dépassement est une erreur
//! claire au lieu de donner un entier sans limite. [`annoter`] marque ces
//! opérations (`Expr::EntierBin`, `Expr::EntierNeg`) une fois pour toutes ;
//! l'interpréteur et le compilateur suivent les mêmes marques. Le code sans
//! annotation ne change pas.
//!
//! La portée suit celle de l'interpréteur : un bloc (`si`, boucle, `assaier`)
//! a sa portée ; une fonction ne voit pas les types des variables du dehors
//! (elle en reçoit des copies sans type) ; une nouvelle liaison (`quet x`,
//! variable de boucle…) efface le type d'un nom.

use std::collections::HashMap;

use crate::ast::{AssignTarget, BinOp, Expr, Param, Stmt, UnOp};

/// Type statique d'une expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Statique {
    /// Entier typé (variable, paramètre, résultat annotés `entier`, ou calcul
    /// entre eux) : tient sur 64 bits.
    Entier,
    /// Entier écrit en chiffres (`5`, `-3`).
    LitEntier,
    Reel,
    Bool,
    Texte,
    /// Inconnu avant l'exécution.
    Dyn,
}

/// Les annotations qui rendent une variable typée.
pub fn est_statique(annotation: &str) -> bool {
    matches!(annotation, "entier" | "reel" | "bool" | "texte")
}

/// Type statique d'une variable ou d'un résultat selon son annotation.
pub fn statique_de(annotation: Option<&str>) -> Statique {
    match annotation {
        Some("entier") => Statique::Entier,
        Some("reel") => Statique::Reel,
        Some("bool") => Statique::Bool,
        Some("texte") => Statique::Texte,
        _ => Statique::Dyn,
    }
}

/// Opération entière typée correspondant à un opérateur.
pub fn op_entier(op: &BinOp) -> Option<fari_runtime::entiers::Op> {
    use fari_runtime::entiers::Op;
    Some(match op {
        BinOp::Add => Op::Ajouter,
        BinOp::Sub => Op::Soustraire,
        BinOp::Mul => Op::Multiplier,
        BinOp::FloorDiv => Op::DiviserPlancher,
        BinOp::Mod => Op::Modulo,
        BinOp::Pow => Op::Puissance,
        _ => return None,
    })
}

fn entier_ou_chiffres(t: Statique) -> bool {
    matches!(t, Statique::Entier | Statique::LitEntier)
}

fn numerique(t: Statique) -> bool {
    matches!(t, Statique::Entier | Statique::LitEntier | Statique::Reel)
}

/// Une opération binaire est-elle entière typée ?
pub fn binop_entier(op: &BinOp, gauche: Statique, droite: Statique) -> bool {
    op_entier(op).is_some()
        && entier_ou_chiffres(gauche)
        && entier_ou_chiffres(droite)
        && (gauche == Statique::Entier || droite == Statique::Entier)
}

/// Type d'une opération binaire (une fois les entiers typés marqués).
pub fn type_binop(op: &BinOp, gauche: Statique, droite: Statique) -> Statique {
    use Statique::*;
    if binop_entier(op, gauche, droite) {
        return Entier;
    }
    match op {
        // Entiers (typés ou non) : `/` donne un réel.
        BinOp::Div if entier_ou_chiffres(gauche) && entier_ou_chiffres(droite) => Reel,
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div
            if numerique(gauche) && numerique(droite) && (gauche == Reel || droite == Reel) => Reel,
        // Texte + quoi que ce soit : concaténation (à gauche, une instance
        // pourrait redéfinir `+`, d'où la réserve).
        BinOp::Add if gauche == Texte || (droite == Texte && gauche != Dyn) => Texte,
        // Comparaison de valeurs connues : un booléen (une instance ou une
        // expression à inconnues pourraient rendre autre chose).
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
            if gauche != Dyn && droite != Dyn => Bool,
        BinOp::And | BinOp::Or => Bool,
        _ => Dyn,
    }
}

/// Type de `-x` ; `Some(true)` dans le second membre : négation entière typée.
pub fn type_neg(t: Statique) -> (Statique, bool) {
    match t {
        Statique::Entier => (Statique::Entier, true),
        Statique::LitEntier => (Statique::LitEntier, false),
        Statique::Reel => (Statique::Reel, false),
        _ => (Statique::Dyn, false),
    }
}

/// Type commun aux deux branches d'un `? :`.
pub fn joindre(a: Statique, b: Statique) -> Statique {
    use Statique::*;
    match (a, b) {
        _ if a == b => a,
        (Entier, LitEntier) | (LitEntier, Entier) => Entier,
        _ => Dyn,
    }
}

// ─── Fonctions au résultat sûr ────────────────────────────────────────────

/// Types des résultats des fonctions dont l'appel par leur nom est sûr : une
/// seule liaison du nom dans tout le programme, par un `savir … rend T`.
#[derive(Debug, Default, Clone)]
pub struct Signatures {
    resultats: HashMap<String, Statique>,
}

impl Signatures {
    pub fn de(programme: &[Stmt]) -> Signatures {
        let mut r = Recensement::default();
        r.bloc(programme);
        Signatures::du_recensement(&r)
    }

    fn du_recensement(r: &Recensement) -> Signatures {
        let mut resultats = HashMap::new();
        if !r.importe {
            for (nom, t) in &r.fonctions {
                if r.liaisons.get(nom) == Some(&1) && *t != Statique::Dyn {
                    resultats.insert(nom.clone(), *t);
                }
            }
        }
        Signatures { resultats }
    }

    /// Type du résultat de `nom(...)`.
    pub fn resultat(&self, nom: &str) -> Statique {
        self.resultats.get(nom).copied().unwrap_or(Statique::Dyn)
    }
}

/// Compte les liaisons de chaque nom dans un programme.
#[derive(Default, Clone, Debug)]
struct Recensement {
    liaisons: HashMap<String, usize>,
    fonctions: Vec<(String, Statique)>,
    importe: bool,
}

impl Recensement {
    fn lier(&mut self, nom: &str) {
        *self.liaisons.entry(nom.to_string()).or_default() += 1;
    }

    fn params(&mut self, params: &[Param]) {
        for p in params {
            self.lier(&p.name);
            if let Some(d) = &p.default {
                self.expr(d);
            }
        }
    }

    fn bloc(&mut self, b: &[Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Print { expr, .. } | Stmt::Raise { expr, .. } | Stmt::Expr { expr, .. } => self.expr(expr),
            Stmt::VarDecl { name, value, .. } => {
                self.lier(name);
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(value);
                match target {
                    AssignTarget::Variable(n) => self.lier(n),
                    AssignTarget::Index { obj, index } => {
                        self.expr(obj);
                        self.expr(index);
                    }
                    AssignTarget::Attribute { obj, .. } => self.expr(obj),
                    AssignTarget::Slice { obj, start, end, step } => {
                        self.expr(obj);
                        for e in [start, end, step].into_iter().flatten() {
                            self.expr(e);
                        }
                    }
                }
            }
            Stmt::If { branches, else_body, .. } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.bloc(b);
                }
                if let Some(b) = else_body {
                    self.bloc(b);
                }
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond);
                self.bloc(body);
            }
            Stmt::ForEach { vars, iter_expr, body, .. } => {
                self.expr(iter_expr);
                for v in vars {
                    self.lier(v);
                }
                self.bloc(body);
            }
            Stmt::ForRange { var, start, end, step, body, .. } => {
                self.expr(start);
                self.expr(end);
                if let Some(p) = step {
                    self.expr(p);
                }
                self.lier(var);
                self.bloc(body);
            }
            Stmt::FuncDef { name, params, ret_type, body, .. } => {
                self.lier(name);
                self.fonctions.push((name.clone(), statique_de(ret_type.as_deref())));
                self.params(params);
                self.bloc(body);
            }
            Stmt::ClassDef { methods, .. } => {
                for m in methods {
                    self.params(&m.params);
                    self.bloc(&m.body);
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Shell { .. } => {}
            Stmt::Try { body, handlers, finally_body, .. } => {
                self.bloc(body);
                for h in handlers {
                    if let Some(v) = &h.err_var {
                        self.lier(v);
                    }
                    self.bloc(&h.body);
                }
                if let Some(b) = finally_body {
                    self.bloc(b);
                }
            }
            Stmt::Import { .. } => self.importe = true,
            Stmt::Unpack { names, value, .. } => {
                self.expr(value);
                for n in names {
                    self.lier(n);
                }
            }
            Stmt::Global { names, .. } => {
                for n in names {
                    self.lier(n);
                }
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        if let Expr::ListComp { var, .. } | Expr::DictComp { var, .. } = e {
            self.lier(var);
        }
        let mut enfants = Vec::new();
        let mut lambdas = Vec::new();
        pour_sous_expressions(e, &mut |x| enfants.push(x), &mut |p, b| lambdas.push((p, b)));
        for x in enfants {
            self.expr(x);
        }
        for (params, body) in lambdas {
            self.params(params);
            self.bloc(body);
        }
    }
}

/// Appelle `f` sur chaque sous-expression directe de `e`, et `lambda` sur
/// les paramètres et le corps d'une lambda.
fn pour_sous_expressions<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr), lambda: &mut dyn FnMut(&'a [Param], &'a [Stmt])) {
    match e {
        Expr::Null | Expr::Bool(_) | Expr::Int(_) | Expr::Float(_) | Expr::Exact(_) | Expr::Str(_)
        | Expr::Ident(_) | Expr::Capture { .. } => {}
        Expr::List(l) => l.iter().for_each(f),
        Expr::Dict(d) => d.iter().for_each(|(k, v)| {
            f(k);
            f(v);
        }),
        Expr::BinOp { left, right, .. } | Expr::EntierBin { left, right, .. } => {
            f(left);
            f(right);
        }
        Expr::UnaryOp { expr, .. } | Expr::EntierNeg(expr) | Expr::Format { expr, .. } => f(expr),
        Expr::Call { args, .. } | Expr::New { args, .. } => args.iter().for_each(f),
        Expr::CallExpr { callee, args, .. } => {
            f(callee);
            args.iter().for_each(f);
        }
        Expr::MethodCall { obj, args, .. } => {
            f(obj);
            args.iter().for_each(f);
        }
        Expr::Index { obj, index } => {
            f(obj);
            f(index);
        }
        Expr::Attr { obj, .. } => f(obj),
        Expr::Lambda { params, body, .. } => lambda(params, body),
        Expr::Ternary { cond, then_val, else_val } => {
            f(cond);
            f(then_val);
            f(else_val);
        }
        Expr::Slice { obj, start, end, step } => {
            f(obj);
            for x in [start, end, step].into_iter().flatten() {
                f(x);
            }
        }
        Expr::ListComp { expr, iter, cond, .. } => {
            f(iter);
            f(expr);
            if let Some(c) = cond {
                f(c);
            }
        }
        Expr::DictComp { key, val, iter, cond, .. } => {
            f(iter);
            f(key);
            f(val);
            if let Some(c) = cond {
                f(c);
            }
        }
    }
}

// ─── Portées ──────────────────────────────────────────────────────────────

#[derive(Default, Clone, Debug)]
struct Bloc {
    noms: HashMap<String, Statique>,
    /// Après un `querre` sans espace de noms : le module a pu lier n'importe
    /// quel nom ici, les noms des blocs englobants ne sont plus sûrs.
    opaque: bool,
}

/// Portées vues pendant l'analyse : une pile de fonctions, chacune une pile
/// de blocs. Un nom absent de la fonction en cours est dynamique.
#[derive(Default)]
pub struct Portees {
    fonctions: Vec<Vec<Bloc>>,
}

impl Portees {
    pub fn nouvelle() -> Portees {
        Portees { fonctions: vec![vec![Bloc::default()]] }
    }

    fn blocs(&mut self) -> &mut Vec<Bloc> {
        self.fonctions.last_mut().expect("portée")
    }

    pub fn ouvrir_bloc(&mut self) {
        self.blocs().push(Bloc::default());
    }

    pub fn fermer_bloc(&mut self) {
        self.blocs().pop();
    }

    /// Entre dans une fonction : ses paramètres sont ses seuls noms connus.
    pub fn ouvrir_fonction(&mut self, params: &[Param]) {
        let mut b = Bloc::default();
        for p in params {
            b.noms.insert(p.name.clone(), statique_de(p.type_ann.as_deref()));
        }
        self.fonctions.push(vec![b]);
    }

    pub fn fermer_fonction(&mut self) {
        self.fonctions.pop();
    }

    /// Nouvelle liaison dans le bloc courant (`quet`, variable de boucle…).
    pub fn lier(&mut self, nom: &str, t: Statique) {
        self.blocs().last_mut().expect("bloc").noms.insert(nom.to_string(), t);
    }

    /// Affectation : un nom inconnu est lié dans le bloc courant (sans type).
    pub fn affecter(&mut self, nom: &str) {
        if !self.blocs().iter().any(|b| b.noms.contains_key(nom)) {
            self.lier(nom, Statique::Dyn);
        }
    }

    fn rendre_opaque(&mut self) {
        let b = self.blocs().last_mut().expect("bloc");
        for t in b.noms.values_mut() {
            *t = Statique::Dyn;
        }
        b.opaque = true;
    }

    pub fn type_de(&self, nom: &str) -> Statique {
        let Some(blocs) = self.fonctions.last() else { return Statique::Dyn };
        for b in blocs.iter().rev() {
            if let Some(t) = b.noms.get(nom) {
                return *t;
            }
            if b.opaque {
                return Statique::Dyn;
            }
        }
        Statique::Dyn
    }
}

/// Noms liés directement dans un bloc (pas dans ses sous-blocs) : ceux qu'une
/// condition de `in quant` peut voir encore liés par le tour précédent.
pub fn noms_lies(corps: &[Stmt]) -> Vec<&str> {
    let mut noms = Vec::new();
    for s in corps {
        match s {
            Stmt::VarDecl { name, .. } | Stmt::FuncDef { name, .. } => noms.push(name.as_str()),
            Stmt::Unpack { names, .. } | Stmt::Global { names, .. } => noms.extend(names.iter().map(String::as_str)),
            Stmt::Assign { target: AssignTarget::Variable(n), .. } => noms.push(n.as_str()),
            _ => {}
        }
    }
    noms
}

// ─── Annotation ───────────────────────────────────────────────────────────

/// Marque les opérations entières typées d'un programme.
pub fn annoter(programme: &mut [Stmt]) {
    annoter_dans(programme, &mut Session::default());
}

/// Ce que le typage sait d'une suite d'entrées (REPL, shell interactif) :
/// les noms du niveau principal et les fonctions déjà vues. Une entrée
/// n'est retenue que si elle s'est exécutée sans erreur
/// ([`Session::confirmer`]). Sinon ([`Session::echouer`]), les noms qu'elle
/// lie au niveau principal perdent leur type : on ne sait pas jusqu'où elle
/// est allée.
#[derive(Default, Clone, Debug)]
pub struct Session {
    principal: Bloc,
    recensement: Recensement,
    /// État du niveau principal après la dernière entrée analysée.
    essai: Option<Bloc>,
}

impl Session {
    /// La dernière entrée analysée s'est exécutée sans erreur.
    pub fn confirmer(&mut self) {
        if let Some(b) = self.essai.take() {
            self.principal = b;
        }
    }

    /// La dernière entrée analysée a échoué en route.
    pub fn echouer(&mut self, programme: &[Stmt]) {
        self.essai = None;
        for nom in noms_lies(programme) {
            self.principal.noms.insert(nom.to_string(), Statique::Dyn);
        }
    }
}

/// Comme [`annoter`], à la suite des entrées déjà vues par `session`.
pub fn annoter_dans(programme: &mut [Stmt], session: &mut Session) {
    // Toutes les liaisons comptent, même celles d'une entrée qui échouera :
    // une fonction redéfinie n'a plus de résultat sûr.
    session.recensement.bloc(programme);
    let signatures = Signatures::du_recensement(&session.recensement);
    let portees = Portees { fonctions: vec![vec![session.principal.clone()]] };
    let mut a = Annotateur { portees, signatures: &signatures };
    a.bloc(programme);
    session.essai = a.portees.fonctions.pop().and_then(|mut blocs| blocs.pop());
}

struct Annotateur<'s> {
    portees: Portees,
    signatures: &'s Signatures,
}

impl Annotateur<'_> {
    fn bloc(&mut self, b: &mut [Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn sous_bloc(&mut self, b: &mut [Stmt]) {
        self.portees.ouvrir_bloc();
        self.bloc(b);
        self.portees.fermer_bloc();
    }

    fn fonction(&mut self, params: &mut [Param], body: &mut [Stmt]) {
        for p in params.iter_mut() {
            if let Some(d) = &mut p.default {
                self.expr(d);
            }
        }
        self.portees.ouvrir_fonction(params);
        self.bloc(body);
        self.portees.fermer_fonction();
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match s {
            Stmt::Print { expr, .. } | Stmt::Raise { expr, .. } | Stmt::Expr { expr, .. } => {
                self.expr(expr);
            }
            Stmt::VarDecl { name, type_ann, value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
                self.portees.lier(name, statique_de(type_ann.as_deref()));
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(value);
                match target {
                    AssignTarget::Variable(n) => self.portees.affecter(n),
                    AssignTarget::Index { obj, index } => {
                        self.expr(obj);
                        self.expr(index);
                    }
                    AssignTarget::Attribute { obj, .. } => {
                        self.expr(obj);
                    }
                    AssignTarget::Slice { obj, start, end, step } => {
                        self.expr(obj);
                        for e in [start, end, step].into_iter().flatten() {
                            self.expr(e);
                        }
                    }
                }
            }
            Stmt::If { branches, else_body, .. } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.sous_bloc(b);
                }
                if let Some(b) = else_body {
                    self.sous_bloc(b);
                }
            }
            Stmt::While { cond, body, .. } => {
                // La condition est évaluée dans la portée de la boucle, avant
                // qu'elle ne soit vidée : les noms liés par le corps y sont
                // peut-être encore (sans type).
                self.portees.ouvrir_bloc();
                for n in noms_lies(body) {
                    self.portees.lier(n, Statique::Dyn);
                }
                self.expr(cond);
                self.portees.fermer_bloc();
                self.sous_bloc(body);
            }
            Stmt::ForEach { vars, iter_expr, body, .. } => {
                self.expr(iter_expr);
                self.portees.ouvrir_bloc();
                for v in vars.iter() {
                    self.portees.lier(v, Statique::Dyn);
                }
                self.bloc(body);
                self.portees.fermer_bloc();
            }
            Stmt::ForRange { var, typee, start, end, step, body, .. } => {
                self.expr(start);
                self.expr(end);
                if let Some(p) = step {
                    self.expr(p);
                }
                self.portees.ouvrir_bloc();
                self.portees.lier(var, if *typee { Statique::Entier } else { Statique::Dyn });
                self.bloc(body);
                self.portees.fermer_bloc();
            }
            Stmt::FuncDef { name, params, body, .. } => {
                self.fonction(params, body);
                self.portees.lier(name, Statique::Dyn);
            }
            Stmt::ClassDef { methods, .. } => {
                for m in methods.iter_mut() {
                    self.fonction(&mut m.params, &mut m.body);
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Shell { .. } => {}
            Stmt::Try { body, handlers, finally_body, .. } => {
                self.sous_bloc(body);
                for h in handlers.iter_mut() {
                    self.portees.ouvrir_bloc();
                    if let Some(v) = &h.err_var {
                        self.portees.lier(v, Statique::Dyn);
                    }
                    self.bloc(&mut h.body);
                    self.portees.fermer_bloc();
                }
                if let Some(b) = finally_body {
                    self.sous_bloc(b);
                }
            }
            Stmt::Import { alias, only, .. } => match (alias, only) {
                (Some(a), _) => self.portees.lier(a, Statique::Dyn),
                (None, Some(noms)) => {
                    for n in noms.iter() {
                        self.portees.lier(n, Statique::Dyn);
                    }
                }
                (None, None) => self.portees.rendre_opaque(),
            },
            Stmt::Unpack { names, value, .. } => {
                self.expr(value);
                for n in names.iter() {
                    self.portees.lier(n, Statique::Dyn);
                }
            }
            Stmt::Global { names, .. } => {
                for n in names.iter() {
                    self.portees.lier(n, Statique::Dyn);
                }
            }
        }
    }

    fn expr(&mut self, e: &mut Expr) -> Statique {
        use Statique::*;
        match e {
            Expr::Int(_) => LitEntier,
            Expr::Float(_) => Reel,
            Expr::Bool(_) => Bool,
            Expr::Str(_) => Texte,
            Expr::Null | Expr::Exact(_) | Expr::Capture { .. } => Dyn,
            Expr::Ident(n) => self.portees.type_de(n),
            Expr::EntierBin { left, right, .. } => {
                self.expr(left);
                self.expr(right);
                Entier
            }
            Expr::EntierNeg(x) => {
                self.expr(x);
                Entier
            }
            Expr::BinOp { left, op, right } => {
                let g = self.expr(left);
                let d = self.expr(right);
                let t = type_binop(op, g, d);
                if binop_entier(op, g, d) {
                    if let Expr::BinOp { left, op, right } = std::mem::replace(e, Expr::Null) {
                        *e = Expr::EntierBin { op, left, right };
                    }
                }
                t
            }
            Expr::UnaryOp { op: UnOp::Neg, expr } => {
                let (t, entier) = type_neg(self.expr(expr));
                if entier {
                    if let Expr::UnaryOp { expr, .. } = std::mem::replace(e, Expr::Null) {
                        *e = Expr::EntierNeg(expr);
                    }
                }
                t
            }
            Expr::UnaryOp { op: UnOp::Not, expr } => {
                self.expr(expr);
                Bool
            }
            Expr::Call { name, args, .. } => {
                for a in args.iter_mut() {
                    self.expr(a);
                }
                self.signatures.resultat(name)
            }
            Expr::Ternary { cond, then_val, else_val } => {
                self.expr(cond);
                let a = self.expr(then_val);
                let b = self.expr(else_val);
                joindre(a, b)
            }
            Expr::Format { expr, .. } => {
                self.expr(expr);
                Texte
            }
            Expr::Lambda { params, body, .. } => {
                self.fonction(params, body);
                Dyn
            }
            Expr::ListComp { expr, var, iter, cond } => {
                self.expr(iter);
                self.portees.ouvrir_bloc();
                self.portees.lier(var, Dyn);
                if let Some(c) = cond {
                    self.expr(c);
                }
                self.expr(expr);
                self.portees.fermer_bloc();
                Dyn
            }
            Expr::DictComp { key, val, var, iter, cond } => {
                self.expr(iter);
                self.portees.ouvrir_bloc();
                self.portees.lier(var, Dyn);
                if let Some(c) = cond {
                    self.expr(c);
                }
                self.expr(key);
                self.expr(val);
                self.portees.fermer_bloc();
                Dyn
            }
            Expr::List(l) => {
                for x in l.iter_mut() {
                    self.expr(x);
                }
                Dyn
            }
            Expr::Dict(d) => {
                for (k, v) in d.iter_mut() {
                    self.expr(k);
                    self.expr(v);
                }
                Dyn
            }
            Expr::CallExpr { callee, args, .. } => {
                self.expr(callee);
                for a in args.iter_mut() {
                    self.expr(a);
                }
                Dyn
            }
            Expr::New { args, .. } => {
                for a in args.iter_mut() {
                    self.expr(a);
                }
                Dyn
            }
            Expr::MethodCall { obj, args, .. } => {
                self.expr(obj);
                for a in args.iter_mut() {
                    self.expr(a);
                }
                Dyn
            }
            Expr::Index { obj, index } => {
                self.expr(obj);
                self.expr(index);
                Dyn
            }
            Expr::Attr { obj, .. } => {
                self.expr(obj);
                Dyn
            }
            Expr::Slice { obj, start, end, step } => {
                self.expr(obj);
                for x in [start, end, step].into_iter().flatten() {
                    self.expr(x);
                }
                Dyn
            }
        }
    }
}

/// Type statique d'une expression déjà annotée, les noms étant typés par
/// `type_de` (utilisé par le compilateur, avec ses propres portées).
pub fn type_expr(e: &Expr, type_de: &dyn Fn(&str) -> Statique, signatures: &Signatures) -> Statique {
    use Statique::*;
    let t = |x: &Expr| type_expr(x, type_de, signatures);
    match e {
        Expr::Int(_) => LitEntier,
        Expr::Float(_) => Reel,
        Expr::Bool(_) => Bool,
        Expr::Str(_) | Expr::Format { .. } => Texte,
        Expr::Ident(n) => type_de(n),
        Expr::EntierBin { .. } | Expr::EntierNeg(_) => Entier,
        Expr::BinOp { left, op, right } => type_binop(op, t(left), t(right)),
        Expr::UnaryOp { op: UnOp::Neg, expr } => type_neg(t(expr)).0,
        Expr::UnaryOp { op: UnOp::Not, .. } => Bool,
        Expr::Call { name, .. } => signatures.resultat(name),
        Expr::Ternary { then_val, else_val, .. } => joindre(t(then_val), t(else_val)),
        _ => Dyn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annote(src: &str) -> Vec<Stmt> {
        crate::parser::parse(src).unwrap_or_else(|e| panic!("{}", e.message))
    }

    /// Expressions affichées par les `dist` du programme.
    fn dists(src: &str) -> Vec<String> {
        fn tous(b: &[Stmt], sortie: &mut Vec<String>) {
            for s in b {
                match s {
                    Stmt::Print { expr, .. } => sortie.push(crate::expr::tests_montrer(expr)),
                    Stmt::FuncDef { body, .. } | Stmt::While { body, .. } | Stmt::ForRange { body, .. } => tous(body, sortie),
                    Stmt::If { branches, else_body, .. } => {
                        for (_, b) in branches {
                            tous(b, sortie);
                        }
                        if let Some(b) = else_body {
                            tous(b, sortie);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut sortie = Vec::new();
        tous(&annote(src), &mut sortie);
        sortie
    }

    #[test]
    fn entiers_types_marques() {
        assert_eq!(dists("quet n: entier <- 5\ndist n * 2\ndist n + n\ndist -n\ndist n / 2"),
                   ["(entier Mul n 2)", "(entier Add n n)", "(entier Neg n)", "(Div n 2)"]);
        // Sans annotation, rien ne change.
        assert_eq!(dists("quet n <- 5\ndist n * 2\ndist 2 * 3"), ["(Mul n 2)", "(Mul 2 3)"]);
        // Un réel typé n'est pas un entier typé.
        assert_eq!(dists("quet x: reel <- 1.5\ndist x * 2"), ["(Mul x 2)"]);
    }

    #[test]
    fn fonctions_et_parametres() {
        assert_eq!(dists("savir f(n: entier) rend entier:\n dist n * n\n rendre n\nci fine\ndist f(3) + 1"),
                   ["(entier Mul n n)", "(entier Add f(3) 1)"]);
        // Dans une fonction, les variables du dehors n'ont pas de type.
        assert_eq!(dists("quet n: entier <- 5\nsavir f():\n dist n * 2\nci fine"), ["(Mul n 2)"]);
        // Nom lié deux fois : le résultat n'est pas sûr.
        assert_eq!(dists("savir f() rend entier: 1\nquet f <- 2\ndist f() + 1"), ["(Add f() 1)"]);
    }

    #[test]
    fn portees() {
        // Une nouvelle liaison efface le type ; la sortie du bloc le rend.
        assert_eq!(dists("quet n: entier <- 1\nsi vrai:\n quet n <- 2\n dist n * 2\nci fine\ndist n * 2"),
                   ["(Mul n 2)", "(entier Mul n 2)"]);
        // Variable de boucle : sans type.
        assert_eq!(dists("quet i: entier <- 1\nde i <- 1 jusques a 3:\n dist i * 2\nci fine\ndist i * 2"),
                   ["(Mul i 2)", "(entier Mul i 2)"]);
        // Annotée : un entier typé, dans la boucle seulement.
        assert_eq!(dists("quet i <- 1\nde i: entier <- 1 jusques a 3:\n dist i * 2\nci fine\ndist i * 2"),
                   ["(entier Mul i 2)", "(Mul i 2)"]);
        // Condition de boucle : un nom redéclaré dans le corps n'est pas sûr.
        let p = annote("quet x: entier <- 1\nin quant x * 2 < 10:\n quet x <- 3\nci fine");
        let Stmt::While { cond, .. } = &p[1] else { panic!() };
        assert_eq!(crate::expr::tests_montrer(cond), "(Lt (Mul x 2) 10)");
    }
}
