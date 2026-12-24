use crate::value::Verrou as _;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use indexmap::IndexMap;
use rustc_hash::{FxHashMap, FxHashSet};

/// Table de portée : hachage rapide (FxHash) — la recherche de variables domine
/// le temps d'un interpréteur arborescent, le SipHash par défaut y est trop lent.
type Scope = FxHashMap<String, Value>;

use crate::ast::{Stmt, Expr, BinOp, UnOp, AssignTarget, MethodDef};
use crate::error::{FariError, FariResult, Signal};
use crate::value::{Value, FariList, FariDict, FariInstance, FariFunc};
use crate::builtins;
use fari_runtime::messages::{self, Lieu};

// ─── Environment ──────────────────────────────────────────────────────────────

pub struct Env {
    scopes: Vec<Scope>,
    /// Types déclarés (`quet x: entier <- …`, paramètre `n: entier`), parallèle
    /// à `scopes` : la valeur d'une variable typée est vérifiée à chaque
    /// affectation. Une nouvelle liaison (`set_local`) efface le type.
    types: Vec<FxHashMap<String, String>>,
    /// Une variable typée a-t-elle déjà été déclarée ? Sinon les affectations
    /// ne cherchent aucun type.
    types_utilises: bool,
    // Noms déclarés `global` — parallèle à `scopes`, un set par cadre
    global_marks: Vec<FxHashSet<String>>,
    // Index de cadre où commence chaque appel de fonction — les marques `global`
    // d'un appelant ne s'appliquent pas dans l'appelé
    fn_barriers: Vec<usize>,
    globals: Scope,
    pub classes: HashMap<String, ClassDef>,
}

#[derive(Clone, Debug)]
pub struct ClassDef {
    pub methods: Vec<MethodDef>,
    pub parent: Option<String>,
}

impl Default for Env {
    fn default() -> Self { Self::new() }
}

impl Env {
    pub fn new() -> Self {
        Env {
            scopes: vec![Scope::default()],
            types: vec![FxHashMap::default()],
            types_utilises: false,
            global_marks: vec![FxHashSet::default()],
            fn_barriers: vec![],
            globals: Scope::default(),
            classes: HashMap::new(),
        }
    }

    pub fn push(&mut self) {
        self.scopes.push(Scope::default());
        self.types.push(FxHashMap::default());
        self.global_marks.push(FxHashSet::default());
    }
    pub fn pop(&mut self) {
        self.scopes.pop();
        self.types.pop();
        self.global_marks.pop();
    }

    /// Vide le cadre courant **en conservant sa capacité allouée** — permet de
    /// réutiliser une seule table de portée sur toutes les itérations d'une boucle
    /// (au lieu d'allouer/libérer une `HashMap` par tour).
    pub fn clear_top(&mut self) {
        if let Some(s) = self.scopes.last_mut() { s.clear(); }
        if let Some(t) = self.types.last_mut() { if !t.is_empty() { t.clear(); } }
        if let Some(m) = self.global_marks.last_mut() { m.clear(); }
    }

    pub fn mark_global(&mut self, name: &str) {
        if let Some(marks) = self.global_marks.last_mut() {
            marks.insert(name.to_string());
        }
        // Retire toute copie locale (ex. capturée par closure) qui masquerait la globale
        if self.scopes.len() > 1 {
            self.scopes.last_mut().unwrap().remove(name);
            self.types.last_mut().unwrap().remove(name);
        }
    }

    pub fn push_fn(&mut self) {
        self.push();
        self.fn_barriers.push(self.scopes.len() - 1);
    }
    pub fn pop_fn(&mut self) {
        self.fn_barriers.pop();
        self.pop();
    }

    fn is_marked_global(&self, name: &str) -> bool {
        let floor = self.fn_barriers.last().copied().unwrap_or(1);
        self.global_marks[floor.min(self.global_marks.len())..]
            .iter().any(|m| m.contains(name))
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        if self.is_marked_global(name) {
            return self.scopes[0].get(name).cloned().or_else(|| self.globals.get(name).cloned());
        }
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) { return Some(v.clone()); }
        }
        self.globals.get(name).cloned()
    }

    pub fn set(&mut self, name: &str, val: Value) {
        if self.is_marked_global(name) {
            Self::assign(&mut self.scopes[0], name, val);
            return;
        }
        // Réaffectation sur place si la variable existe (évite d'allouer une String).
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) { *slot = val; return; }
        }
        self.scopes.last_mut().unwrap().insert(name.to_string(), val);
    }

    pub fn set_local(&mut self, name: &str, val: Value) {
        let i = if self.is_marked_global(name) { 0 } else { self.scopes.len() - 1 };
        Self::assign(&mut self.scopes[i], name, val);
        // Nouvelle liaison : sans type tant que `typer` n'en donne pas.
        let types = &mut self.types[i];
        if !types.is_empty() { types.remove(name); }
    }

    /// Donne le type `t` à la variable que `set_local` vient de lier.
    pub fn typer(&mut self, name: &str, t: &str) {
        let i = if self.is_marked_global(name) { 0 } else { self.scopes.len() - 1 };
        self.types[i].insert(name.to_string(), t.to_string());
        self.types_utilises = true;
    }

    /// Type déclaré de la variable que `set` modifierait (la plus proche).
    pub fn type_de(&self, name: &str) -> Option<&str> {
        if !self.types_utilises { return None; }
        if self.is_marked_global(name) {
            return self.types[0].get(name).map(String::as_str);
        }
        let i = self.scopes.iter().rposition(|s| s.contains_key(name))?;
        self.types[i].get(name).map(String::as_str)
    }

    /// Écrit sans réallouer la clé si elle existe déjà.
    #[inline]
    fn assign(scope: &mut Scope, name: &str, val: Value) {
        if let Some(slot) = scope.get_mut(name) { *slot = val; }
        else { scope.insert(name.to_string(), val); }
    }

    pub fn define_class(&mut self, name: &str, def: ClassDef) {
        self.classes.insert(name.to_string(), def);
    }

    pub fn scope_len(&self) -> usize {
        self.scopes.last().map(|s| s.len()).unwrap_or(0)
    }

    pub fn all_vars(&self) -> IndexMap<String, Value> {
        let mut m = IndexMap::new();
        for scope in &self.scopes { for (k, v) in scope { m.insert(k.clone(), v.clone()); } }
        m
    }

    /// Instantané de la **portée courante** (dernier cadre) — utilisé par `querre …
    /// comme M` pour capturer les définitions de tête d'un module importé.
    pub fn snapshot_top(&self) -> IndexMap<String, Value> {
        self.scopes.last()
            .map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default()
    }

    pub fn set_global(&mut self, name: &str, val: Value) {
        self.globals.insert(name.to_string(), val);
    }

    pub fn get_global(&self, name: &str) -> Option<Value> {
        self.globals.get(name).cloned()
    }

    pub fn remove_global(&mut self, name: &str) {
        self.globals.remove(name);
    }

    pub fn list_globals(&self) -> Vec<String> {
        self.globals.keys().cloned().collect()
    }
}

/// Message de l'erreur levée quand la sortie standard est un tuyau fermé
/// (`fari script.fari | head`) : le script s'arrête au lieu de paniquer.
pub const SORTIE_FERMEE: &str = "Sortie standard fermée (tuyau rompu).";

/// Sortie fermée par le lecteur (`programme | head`). Sous Windows, selon le
/// tuyau, l'erreur est ERROR_NO_DATA (232, que Rust range parmi les tuyaux
/// rompus) ou ERROR_PIPE_NOT_CONNECTED (233).
fn tuyau_rompu(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::BrokenPipe || (cfg!(windows) && e.raw_os_error() == Some(233))
}

/// Écrit une ligne sur la sortie standard ; un tuyau fermé devient une erreur.
pub fn ecrire_ligne(s: &str) -> FariResult<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    match writeln!(out, "{s}") {
        Err(e) if tuyau_rompu(&e) => Err(FariError::new(SORTIE_FERMEE)),
        _ => Ok(()),
    }
}

// ─── Interpreter ──────────────────────────────────────────────────────────────

pub struct Interpreter {
    pub env: Env,
    /// Fonctions en cours : nom et type du résultat (`rend …`) de chacune,
    /// pour vérifier les `rendre`.
    retours: Vec<Option<(String, String)>>,
    pub db_connections: HashMap<i64, crate::bd::Connexion>,
    /// Compteur d'identifiants partagé entre toutes les ressources à poignée
    /// (connexions SQL, sockets TCP/UDP…) — chaque catégorie a sa propre table,
    /// donc un compteur commun évite juste la confusion « id 3 : lequel ? ».
    pub handle_next_id: i64,
    pub tcp_streams: HashMap<i64, std::net::TcpStream>,
    pub tcp_listeners: HashMap<i64, std::net::TcpListener>,
    pub udp_sockets: HashMap<i64, std::net::UdpSocket>,
    /// Agents IA persistants (`ia_creer_agent`/`ia_envoyer`) — même schéma de
    /// poignée que les ressources ci-dessus.
    pub ia_agents: HashMap<i64, crate::ia::EtatAgent>,
    /// État du shell : statut `$?`, alias, tâches (`$ commande`, `fari --shell`).
    pub shell: crate::shell::Etat,
    /// Typage des entrées successives (REPL, shell interactif).
    pub typage: crate::typage::Session,
}

impl Default for Interpreter {
    fn default() -> Self { Self::new() }
}

impl Interpreter {
    pub fn new() -> Self {
        Interpreter {
            env: Env::new(),
            retours: Vec::new(),
            typage: crate::typage::Session::default(),
            db_connections: HashMap::new(),
            handle_next_id: 1,
            tcp_streams: HashMap::new(),
            tcp_listeners: HashMap::new(),
            udp_sockets: HashMap::new(),
            ia_agents: HashMap::new(),
            shell: crate::shell::Etat::default(),
        }
    }

    /// Analyse une entrée du REPL ou du shell interactif, à la suite des
    /// précédentes (types des variables compris).
    pub fn analyser_entree(&mut self, src: &str) -> FariResult<Vec<Stmt>> {
        crate::parser::parse_dans(src, &mut self.typage)
    }

    /// Exécute une entrée analysée par [`Self::analyser_entree`] ; le
    /// typage ne retient ses variables que si elle réussit.
    pub fn executer_entree(&mut self, stmts: &[Stmt]) -> FariResult<()> {
        let r = self.exec_program(stmts);
        match &r {
            Ok(()) => self.typage.confirmer(),
            Err(_) => self.typage.echouer(stmts),
        }
        r
    }

    pub fn exec_program(&mut self, stmts: &[Stmt]) -> FariResult<()> {
        match self.exec_block(stmts)? {
            Some(Signal::Return(_)) | None => Ok(()),
            Some(Signal::Break) => Err(FariError::new("'cessar' en dehors d'une boucle.")),
            Some(Signal::Continue) => Err(FariError::new("'avant' en dehors d'une boucle.")),
        }
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> FariResult<Option<Signal>> {
        for stmt in stmts {
            if let Some(sig) = self.exec_stmt(stmt)? {
                return Ok(Some(sig));
            }
        }
        Ok(None)
    }

    fn exec_stmt(&mut self, stmt: &Stmt) -> FariResult<Option<Signal>> {
        let line = stmt.line();
        crate::interruption::verifier().map_err(|e| FariError::at(e.message, line))?;
        self.exec_stmt_inner(stmt).map_err(|mut e| {
            if e.line.is_none() {
                e.line = Some(line);
            }
            e
        })
    }

    fn exec_stmt_inner(&mut self, stmt: &Stmt) -> FariResult<Option<Signal>> {
        match stmt {
            Stmt::Print { expr, .. } => {
                let val = self.eval_expr(expr)?;
                let s = self.display_value(&val);
                ecrire_ligne(&s)?;
                Ok(None)
            }

            Stmt::VarDecl { name, type_ann, value, .. } => {
                let val = match value {
                    Some(expr) => self.eval_expr(expr)?,
                    None => Value::Null,
                };
                if let Some(t) = type_ann {
                    self.verifier_type(Lieu::Variable { nom: name }, t, &val)?;
                }
                self.env.set_local(name, val);
                if let Some(t) = type_ann.as_deref().filter(|t| crate::typage::est_statique(t)) {
                    self.env.typer(name, t);
                }
                Ok(None)
            }

            Stmt::Assign { target, value, line } => {
                let val = self.eval_expr(value)?;
                self.do_assign(target, val, *line)?;
                Ok(None)
            }

            Stmt::If { branches, else_body, .. } => {
                for (cond, body) in branches {
                    let c = self.eval_expr(cond)?;
                    if Self::verite(&c)? {
                        self.env.push();
                        let sig = self.exec_block(body)?;
                        self.env.pop();
                        return Ok(sig);
                    }
                }
                if let Some(body) = else_body {
                    self.env.push();
                    let sig = self.exec_block(body)?;
                    self.env.pop();
                    return Ok(sig);
                }
                Ok(None)
            }

            Stmt::While { cond, body, .. } => {
                self.env.push(); // une seule portée réutilisée pour toutes les itérations
                let outcome = loop {
                    let c = match self.eval_expr(cond) { Ok(v) => v, Err(e) => break Err(e) };
                    match Self::verite(&c) { Ok(true) => {} Ok(false) => break Ok(None), Err(e) => break Err(e) }
                    self.env.clear_top();
                    match self.exec_block(body) {
                        Ok(Some(Signal::Break)) => break Ok(None),
                        Ok(Some(Signal::Continue)) | Ok(None) => {}
                        Ok(Some(sig)) => break Ok(Some(sig)),
                        Err(e) => break Err(e),
                    }
                };
                self.env.pop();
                outcome
            }

            Stmt::ForEach { vars, iter_expr, body, line } => {
                let iterable = self.eval_expr(iter_expr)?;
                // Multi-variables sur un dict : itère sur les paires (clé, valeur)
                let items = if vars.len() > 1 {
                    if let Value::Dict(d) = &iterable {
                        d.0.verrou().iter()
                            .map(|(k, v)| Value::List(FariList(Arc::new(Mutex::new(
                                vec![Value::Str(k.clone()), v.clone()]
                            )))))
                            .collect()
                    } else {
                        self.elements_iterables(iterable, *line)?
                    }
                } else {
                    self.elements_iterables(iterable, *line)?
                };
                self.env.push(); // portée réutilisée sur toutes les itérations
                let mut outcome = Ok(None);
                for item in items {
                    self.env.clear_top();
                    if vars.len() == 1 {
                        self.env.set_local(&vars[0], item);
                    } else {
                        match self.elements_iterables(item, *line) {
                            Ok(parts) => for (i, v) in vars.iter().enumerate() {
                                self.env.set_local(v, parts.get(i).cloned().unwrap_or(Value::Null));
                            },
                            Err(_) => { outcome = Err(FariError::at(
                                "por cadhuna multi-variables : chaque élément doit être une collection.", *line)); break; }
                        }
                    }
                    match self.exec_block(body) {
                        Ok(Some(Signal::Break)) => break,
                        Ok(Some(Signal::Continue)) | Ok(None) => {}
                        Ok(Some(sig)) => { outcome = Ok(Some(sig)); break; }
                        Err(e) => { outcome = Err(e); break; }
                    }
                }
                self.env.pop();
                outcome
            }

            Stmt::ForRange { var, start, end, step, body, line } => {
                let s = self.eval_expr(start)?
                    .to_int().ok_or_else(|| FariError::at("Début du 'de' doit être un entier.", *line))?;
                let e = self.eval_expr(end)?
                    .to_int().ok_or_else(|| FariError::at("Fin du 'de' doit être un entier.", *line))?;
                let st = match step {
                    Some(expr) => self.eval_expr(expr)?
                        .to_int().ok_or_else(|| FariError::at("Le pas doit être un entier.", *line))?,
                    None => 1,
                };
                if st == 0 { return Err(FariError::at("Le pas ne peut pas être zéro.", *line)); }
                self.env.push(); // portée réutilisée sur toutes les itérations
                let mut i = s;
                let outcome = loop {
                    if (st > 0 && i > e) || (st < 0 && i < e) { break Ok(None); }
                    self.env.clear_top();
                    self.env.set_local(var, Value::Int(i));
                    match self.exec_block(body) {
                        Ok(Some(Signal::Break)) => break Ok(None),
                        Ok(Some(Signal::Continue)) | Ok(None) => {}
                        Ok(Some(sig)) => break Ok(Some(sig)),
                        Err(e) => break Err(e),
                    }
                    match i.checked_add(st) { Some(n) => i = n, None => break Ok(None) }
                };
                self.env.pop();
                outcome
            }

            Stmt::FuncDef { name, params, ret_type, body, .. } => {
                let mut defaults = IndexMap::new();
                let mut param_types = Vec::new();
                let param_names: Vec<String> = params.iter().map(|p| {
                    if let Some(def_expr) = &p.default {
                        defaults.insert(p.name.clone(), def_expr.clone());
                    }
                    param_types.push(p.type_ann.clone());
                    p.name.clone()
                }).collect();
                let captured = self.env.all_vars();
                let func = Value::Func(Arc::new(FariFunc {
                    name: name.clone(),
                    params: param_names,
                    param_types,
                    defaults,
                    body: body.clone(),
                    captured,
                    ret_type: ret_type.clone(),
                }));
                self.env.set_local(name, func);
                Ok(None)
            }

            Stmt::ClassDef { name, methods, .. } => {
                let def = ClassDef { methods: methods.clone(), parent: None };
                self.env.define_class(name, def);
                Ok(None)
            }

            Stmt::Return { value, .. } => {
                let val = match value {
                    Some(expr) => self.eval_expr(expr)?,
                    None => Value::Null,
                };
                if let Some(Some((f, t))) = self.retours.last() {
                    self.verifier_type(Lieu::Retour { fonction: f }, t, &val)?;
                }
                Ok(Some(Signal::Return(val)))
            }

            Stmt::Break { .. } => Ok(Some(Signal::Break)),
            Stmt::Continue { .. } => Ok(Some(Signal::Continue)),

            Stmt::Try { body, handlers, finally_body, .. } => {
                let result = {
                    self.env.push();
                    let r = self.exec_block(body);
                    self.env.pop();
                    r
                };
                let outcome = match result {
                    Ok(sig) => Ok(sig),
                    // Ctrl-C traverse les `assaier` : rien ne doit l'attraper.
                    Err(err) if crate::interruption::demandee() => Err(err),
                    Err(err) => {
                        // `si damno` ne filtre pas : le premier attrape tout.
                        match handlers.first() {
                            Some(handler) => {
                                self.env.push();
                                if let Some(var) = &handler.err_var {
                                    self.env.set_local(var, Value::Str(err.message.clone()));
                                }
                                let r = self.exec_block(&handler.body);
                                self.env.pop();
                                r
                            }
                            None => Err(err),
                        }
                    }
                };
                // finalement s'exécute toujours ; son erreur/signal éventuel prime
                if let Some(fin) = finally_body {
                    self.env.push();
                    let fin_result = self.exec_block(fin);
                    self.env.pop();
                    if let Some(sig) = fin_result? { return Ok(Some(sig)) }
                }
                outcome
            }

            Stmt::Unpack { names, value, line } => {
                let val = self.eval_expr(value)?;
                let items = self.elements_iterables(val, *line).unwrap_or_default();
                for (i, name) in names.iter().enumerate() {
                    let v = items.get(i).cloned().unwrap_or(Value::Null);
                    self.env.set_local(name, v);
                }
                Ok(None)
            }

            Stmt::Global { names, .. } => {
                for name in names {
                    self.env.mark_global(name);
                }
                Ok(None)
            }

            Stmt::Raise { expr, .. } => {
                let val = self.eval_expr(expr)?;
                Err(FariError::new(val.to_display()))
            }

            Stmt::Import { module, alias, only, line } => {
                let path = crate::paquet::chemin_module(module);
                // Programme autonome (`fari --empaqueter`) : ses modules sont
                // dans l'exécutable.
                let source = match crate::paquet::module(&path) {
                    Some(s) => s.to_string(),
                    None => std::fs::read_to_string(&path)
                        .map_err(|_| FariError::at(format!("'querre': impossible de lire '{}'.", path), *line))?,
                };
                let ast = crate::parser::parse(&source)
                    .map_err(|e| FariError::at(format!("'querre' erreur dans '{}': {}", path, e.message), *line))?;

                if alias.is_none() && only.is_none() {
                    // Import plat : les définitions du module entrent dans la portée courante.
                    self.exec_block(&ast)?;
                    return Ok(None);
                }
                // Espace de noms / sélectif : exécute le module dans une portée isolée
                // et capture ses définitions de tête.
                self.env.push();
                let r = self.exec_block(&ast);
                let bindings = self.env.snapshot_top();
                self.env.pop();
                r?;

                if let Some(name) = alias {
                    // Module = instance « module » : `M.fonction(...)` / `M.variable`.
                    let m = Value::Instance(FariInstance {
                        class_name: "module".to_string(),
                        attrs: Arc::new(Mutex::new(bindings)),
                    });
                    self.env.set_local(name, m);
                } else if let Some(names) = only {
                    for n in names {
                        let v = bindings.get(n).cloned().ok_or_else(|| FariError::at(
                            format!("'querre': '{}' introuvable dans '{}'.", n, path), *line))?;
                        self.env.set_local(n, v);
                    }
                }
                Ok(None)
            }

            Stmt::Expr { expr, .. } => {
                self.eval_expr(expr)?;
                Ok(None)
            }

            Stmt::Shell { cmd, line } => {
                crate::shell::executer(self, cmd, *line)?;
                Ok(None)
            }
        }
    }

    fn do_assign(&mut self, target: &AssignTarget, val: Value, line: usize) -> FariResult<()> {
        match target {
            AssignTarget::Variable(name) => {
                if let Some(t) = self.env.type_de(name) {
                    self.verifier_type(Lieu::Variable { nom: name }, t, &val)?;
                }
                self.env.set(name, val);
            }
            AssignTarget::Index { obj, index } => {
                let idx = self.eval_expr(index)?;
                // `obj` évalué donne le conteneur (List/Dict… partagé par Rc),
                // donc `index_set` mute la donnée partagée et la mutation
                // remonte jusqu'à la variable/attribut d'origine.
                let container = self.eval_expr(obj)?;
                if let Value::Str(s) = &container {
                    // Texte immuable : `t[i] <- "x"` reconstruit le texte (le
                    // caractère i remplacé par tout le texte donné) et le
                    // réaffecte, comme l'affectation de tranche.
                    let mut c: Vec<char> = s.chars().collect();
                    let n = idx.to_int().ok_or_else(|| FariError::at("Index doit être un entier", line))?;
                    let i = if n < 0 { c.len() as i64 + n } else { n - 1 };
                    if i < 0 || i >= c.len() as i64 {
                        return Err(FariError::at(format!("Index {n} hors bornes (longueur {}).", c.len()), line));
                    }
                    let i = i as usize;
                    c.splice(i..=i, self.display_value(&val).chars());
                    let cible = Self::expr_to_assign_target(obj).ok_or_else(|| FariError::at(
                        "Affectation dans un texte : cible non réassignable (variable, index ou attribut attendu).", line))?;
                    return self.do_assign(&cible, Value::Str(c.into_iter().collect()), line);
                }
                container.index_set(&idx, val).map_err(|mut e| {
                    if e.line.is_none() { e.line = Some(line); }
                    e
                })?;
            }
            AssignTarget::Attribute { obj, attr } => {
                let container = self.eval_expr(obj)?;
                if let Value::Instance(inst) = container {
                    inst.attrs.verrou().insert(attr.clone(), val);
                } else if let Value::Musique(m) = &container {
                    crate::musique::valeur::regler_attribut(m, attr, val).map_err(|mut e| {
                        if e.line.is_none() { e.line = Some(line); }
                        e
                    })?;
                } else {
                    return Err(FariError::at(
                        format!("Affectation d'attribut '.{}' sur une valeur qui n'est pas une instance.", attr),
                        line,
                    ));
                }
            }
            AssignTarget::Slice { obj, start, end, step } => {
                // `val` (RHS) est aplati en éléments via le même mécanisme
                // d'itération que `por cadhuna` (liste, texte, ensemble…) AVANT
                // d'emprunter la liste cible → pas d'auto-emprunt sur `l[..] <- l`.
                let repl = self.elements_iterables(val, line)?;
                let container = self.eval_expr(obj)?;
                let sv  = start.as_ref().map(|e| self.eval_expr(e)).transpose()?;
                let ev  = end.as_ref().map(|e| self.eval_expr(e)).transpose()?;
                let stv = step.as_ref().map(|e| self.eval_expr(e)).transpose()?;
                let st  = stv.as_ref().and_then(|v| v.to_int()).unwrap_or(1);
                if st == 0 {
                    return Err(FariError::at("Tranche: le pas ne peut pas être zéro.", line));
                }
                match container {
                    Value::List(l) => {
                        let mut list = l.0.verrou();
                        let len = list.len() as i64;
                        // Bornes identiques à la lecture (base-1 positif, fin
                        // inclusive ; négatif standard).
                        let si = sv.as_ref().and_then(|v| v.to_int())
                            .map(|n| if n >= 0 { (n - 1).max(0) } else { (len + n).max(0) } as usize)
                            .unwrap_or(0);
                        let ei = ev.as_ref().and_then(|v| v.to_int())
                            .map(|n| if n >= 0 { n.min(len) } else { (len + n + 1).max(0) } as usize)
                            .unwrap_or(len as usize);
                        if st == 1 {
                            // Splice simple : le remplacement peut changer la taille.
                            let lo = si.min(list.len());
                            let hi = ei.min(list.len()).max(lo);
                            list.splice(lo..hi, repl);
                        } else {
                            // Tranche étendue : indices ciblés dans le même ordre
                            // que la lecture ; taille du remplacement imposée.
                            let indices: Vec<usize> = if st > 0 {
                                (si..ei.min(len as usize)).step_by(st as usize).collect()
                            } else {
                                let hi = ei.saturating_sub(1);
                                (si..=hi).rev().step_by((-st) as usize).collect()
                            };
                            if indices.len() != repl.len() {
                                return Err(FariError::at(
                                    format!("Affectation de tranche étendue (pas {}): {} élément(s) attendu(s), {} fourni(s).",
                                        st, indices.len(), repl.len()),
                                    line,
                                ));
                            }
                            for (i, v) in indices.into_iter().zip(repl) {
                                if i < list.len() { list[i] = v; }
                            }
                        }
                    }
                    Value::Str(s) => {
                        // Texte immuable : impossible de muter en place comme une liste
                        // (pas de conteneur partagé). On reconstruit la chaîne entière
                        // puis on la **réaffecte** à la cible via le même chemin que
                        // `s <- val` / `l[i] <- val` / `obj.attr <- val` — ce qui gère
                        // gratuitement les cibles imbriquées (`noms[i][a..b] <- v`,
                        // `obj.champ[a..b] <- v`) puisque `do_assign` s'appelle
                        // récursivement sur la cible de `obj`.
                        let mut new_chars: Vec<char> = s.chars().collect();
                        let len = new_chars.len() as i64;
                        let si = sv.as_ref().and_then(|v| v.to_int())
                            .map(|n| if n >= 0 { (n - 1).max(0) } else { (len + n).max(0) } as usize)
                            .unwrap_or(0);
                        let ei = ev.as_ref().and_then(|v| v.to_int())
                            .map(|n| if n >= 0 { n.min(len) } else { (len + n + 1).max(0) } as usize)
                            .unwrap_or(len as usize);
                        if st == 1 {
                            // Splice simple : le remplacement (aplati en caractères,
                            // comme la lecture d'une tranche texte) peut changer la
                            // longueur — `s[2..5] <- "xyz"` ou `<- ["x","y","z"]`.
                            let repl_chars: Vec<char> = repl.iter()
                                .flat_map(|v| v.to_display().chars().collect::<Vec<_>>())
                                .collect();
                            let lo = si.min(new_chars.len());
                            let hi = ei.min(new_chars.len()).max(lo);
                            new_chars.splice(lo..hi, repl_chars);
                        } else {
                            // Tranche étendue : un caractère par indice ciblé, taille imposée.
                            let indices: Vec<usize> = if st > 0 {
                                (si..ei.min(len as usize)).step_by(st as usize).collect()
                            } else {
                                let hi = ei.saturating_sub(1);
                                (si..=hi).rev().step_by((-st) as usize).collect()
                            };
                            if indices.len() != repl.len() {
                                return Err(FariError::at(
                                    format!("Affectation de tranche étendue sur texte (pas {}): {} caractère(s) attendu(s), {} fourni(s).",
                                        st, indices.len(), repl.len()),
                                    line,
                                ));
                            }
                            for (i, v) in indices.into_iter().zip(repl.iter()) {
                                let ch = v.to_display().chars().next().unwrap_or('\0');
                                if i < new_chars.len() { new_chars[i] = ch; }
                            }
                        }
                        let new_s: String = new_chars.into_iter().collect();
                        let write_target = Self::expr_to_assign_target(obj).ok_or_else(|| FariError::at(
                            "Affectation de tranche sur texte : cible non réassignable (variable, index ou attribut attendu).".to_string(),
                            line,
                        ))?;
                        self.do_assign(&write_target, Value::Str(new_s), line)?;
                    }
                    other => {
                        return Err(FariError::at(
                            format!("Affectation de tranche non supportée sur '{}' (listes et texte sont assignables).", other.type_name()),
                            line,
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Convertit une expression-cible de tranche (`obj` dans `obj[a..b] <- v`) en
    /// `AssignTarget` classique — utilisé pour réaffecter un **texte** reconstruit
    /// (immuable, donc pas de mutation en place possible comme pour les listes).
    fn expr_to_assign_target(expr: &Expr) -> Option<AssignTarget> {
        match expr {
            Expr::Ident(name) => Some(AssignTarget::Variable(name.clone())),
            Expr::Index { obj, index } => Some(AssignTarget::Index {
                obj: (**obj).clone(), index: (**index).clone(),
            }),
            Expr::Attr { obj, attr } => Some(AssignTarget::Attribute {
                obj: (**obj).clone(), attr: attr.clone(),
            }),
            _ => None,
        }
    }

    // ─── Expression evaluation ────────────────────────────────────────────────

    pub fn eval_expr(&mut self, expr: &Expr) -> FariResult<Value> {
        match expr {
            Expr::Null => Ok(Value::Null),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Float(f) => Ok(Value::Float(*f)),
            Expr::Exact(s) => crate::maths::nombre::litteral(s),
            Expr::Str(s) => Ok(Value::Str(s.clone())),

            Expr::Capture { cmd, line } => crate::shell::capturer(self, cmd, *line).map(Value::Str),
            Expr::Format { expr, spec } => {
                let v = self.eval_expr(expr)?;
                crate::builtins::format::formater(&v, spec, &mut |v| self.display_value(v)).map(Value::Str).map_err(FariError::new)
            }

            Expr::Ident(name) => {
                if let Some(v) = self.env.get(name) { return Ok(v); }
                // π, e, i, ∞… et les fonctions usuelles (sin, ln…) comme valeurs.
                if let Some(v) = crate::maths::constante(name).or_else(|| crate::maths::fonction_valeur(name)) {
                    return Ok(v);
                }
                self.env.get(name).ok_or_else(|| {
                    let vars = self.env.all_vars();
                    let hint = crate::error::suggest(name, vars.keys().map(|s| s.as_str()));
                    let e = FariError::new(format!("Variable '{}' inconnue.", name));
                    match hint { Some(h) => e.with_hint(h), None => e }
                })
            }

            Expr::List(elems) => {
                let vals: FariResult<Vec<Value>> = elems.iter().map(|e| self.eval_expr(e)).collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(vals?)))))
            }

            Expr::Dict(pairs) => {
                let mut map = IndexMap::new();
                for (k, v) in pairs {
                    let key = self.eval_expr(k)?.to_display();
                    let val = self.eval_expr(v)?;
                    map.insert(key, val);
                }
                Ok(Value::Dict(FariDict(Arc::new(Mutex::new(map)))))
            }

            Expr::BinOp { left, op, right } => {
                self.eval_binop(left, op, right)
            }

            Expr::UnaryOp { op, expr } => {
                let val = self.eval_expr(expr)?;
                match op {
                    UnOp::Neg => val.neg(),
                    UnOp::Not => Ok(Value::Bool(!Self::verite(&val)?)),
                }
            }

            Expr::Call { name, args, line } => {
                let arg_vals: FariResult<Vec<Value>> = args.iter().map(|a| self.eval_expr(a)).collect();
                let arg_vals = arg_vals?;
                self.call_function(name, arg_vals, *line)
            }

            Expr::CallExpr { callee, args, line } => {
                let callee_val = self.eval_expr(callee)?;
                let arg_vals: FariResult<Vec<Value>> = args.iter().map(|a| self.eval_expr(a)).collect();
                self.call_value(callee_val, arg_vals?, *line)
            }

            Expr::New { class, args, line } => {
                let arg_vals: FariResult<Vec<Value>> = args.iter().map(|a| self.eval_expr(a)).collect();
                self.instantiate(class, arg_vals?, *line)
            }

            Expr::MethodCall { obj, method, args, line } => {
                let obj_val = self.eval_expr(obj)?;
                let arg_vals: FariResult<Vec<Value>> = args.iter().map(|a| self.eval_expr(a)).collect();
                let arg_vals = arg_vals?;
                self.call_method(obj_val, method, arg_vals, *line)
            }

            Expr::Index { obj, index } => {
                let obj_val = self.eval_expr(obj)?;
                let idx_val = self.eval_expr(index)?;
                obj_val.index_get(&idx_val)
            }

            Expr::Attr { obj, attr } => {
                let obj_val = self.eval_expr(obj)?;
                if let Value::Instance(inst) = &obj_val {
                    let attrs = inst.attrs.verrou();
                    attrs.get(attr).cloned().ok_or_else(|| {
                        let hint = crate::error::suggest(attr, attrs.keys().map(|s| s.as_str()));
                        let e = FariError::new(format!("Attribut '{}' introuvable.", attr));
                        match hint { Some(h) => e.with_hint(h), None => e }
                    })
                } else if let Value::Musique(m) = &obj_val {
                    crate::musique::valeur::attribut(m, attr)
                } else if let Value::Science(s) = &obj_val {
                    crate::science::attribut(s, attr)
                } else {
                    Err(FariError::new(format!("'{}' n'est pas une instance.", obj_val.type_name())))
                }
            }

            Expr::Ternary { cond, then_val, else_val } => {
                let c = self.eval_expr(cond)?;
                if Self::verite(&c)? { self.eval_expr(then_val) } else { self.eval_expr(else_val) }
            }

            Expr::Slice { obj, start, end, step } => {
                let o  = self.eval_expr(obj)?;
                let sv = start.as_ref().map(|e| self.eval_expr(e)).transpose()?;
                let ev = end.as_ref().map(|e| self.eval_expr(e)).transpose()?;
                let stv = step.as_ref().map(|e| self.eval_expr(e)).transpose()?;
                let st = stv.as_ref().and_then(|v| v.to_int()).unwrap_or(1);
                if st == 0 { return Err(FariError::new("Tranche: le pas ne peut pas être zéro.")); }
                let bornes = |n: usize| indices_tranche(n, sv.as_ref().and_then(|v| v.to_int()), ev.as_ref().and_then(|v| v.to_int()), st);
                match o {
                    Value::List(l) => {
                        let list = l.0.verrou();
                        let result: Vec<Value> = bornes(list.len()).into_iter().map(|i| list[i].clone()).collect();
                        Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
                    }
                    Value::Str(s) => {
                        let chars: Vec<char> = s.chars().collect();
                        Ok(Value::Str(bornes(chars.len()).into_iter().map(|i| chars[i]).collect()))
                    }
                    Value::Bytes(b) => Ok(Value::Bytes(bornes(b.len()).into_iter().map(|i| b[i]).collect())),
                    _ => Err(FariError::new(format!("'{}' ne supporte pas le slicing [..].", o.type_name()))),
                }
            }

            Expr::ListComp { expr, var, iter, cond } => {
                let iterable = self.eval_expr(iter)?;
                let items = self.elements_iterables(iterable, 0)?;
                let mut result = Vec::new();
                for item in items {
                    self.env.push();
                    self.env.set_local(var, item);
                    let keep = match cond {
                        Some(c) => self.eval_expr(c).and_then(|v| Self::verite(&v)),
                        None => Ok(true),
                    };
                    let r = match keep {
                        Ok(true) => self.eval_expr(expr).map(Some),
                        Ok(false) => Ok(None),
                        Err(e) => Err(e),
                    };
                    self.env.pop();
                    if let Some(v) = r? { result.push(v); }
                }
                Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
            }

            Expr::DictComp { key, val, var, iter, cond } => {
                let iterable = self.eval_expr(iter)?;
                let items = self.elements_iterables(iterable, 0)?;
                let mut map = IndexMap::new();
                for item in items {
                    self.env.push();
                    self.env.set_local(var, item);
                    let keep = match cond {
                        Some(c) => self.eval_expr(c).and_then(|v| Self::verite(&v)),
                        None => Ok(true),
                    };
                    let r = match keep {
                        Ok(true) => {
                            let k = self.eval_expr(key).map(|v| v.to_display());
                            match k {
                                Ok(k) => self.eval_expr(val).map(|v| Some((k, v))),
                                Err(e) => Err(e),
                            }
                        }
                        Ok(false) => Ok(None),
                        Err(e) => Err(e),
                    };
                    self.env.pop();
                    if let Some((k, v)) = r? { map.insert(k, v); }
                }
                Ok(Value::Dict(FariDict(Arc::new(Mutex::new(map)))))
            }

            Expr::Lambda { params, ret_type, body } => {
                let mut defaults = IndexMap::new();
                let mut param_types = Vec::new();
                let param_names: Vec<String> = params.iter().map(|p| {
                    if let Some(de) = &p.default { defaults.insert(p.name.clone(), de.clone()); }
                    param_types.push(p.type_ann.clone());
                    p.name.clone()
                }).collect();
                let captured = self.env.all_vars();
                Ok(Value::Func(Arc::new(FariFunc {
                    name: "<lambda>".to_string(),
                    params: param_names,
                    param_types,
                    defaults,
                    body: body.clone(),
                    captured,
                    ret_type: ret_type.as_deref().cloned(),
                })))
            }

            Expr::EntierBin { op, left, right } => {
                let l = self.eval_expr(left)?;
                let r = self.eval_expr(right)?;
                match (&l, &r, crate::typage::op_entier(op)) {
                    (Value::Int(a), Value::Int(b), Some(o)) => fari_runtime::entiers::operer(o, *a, *b)
                        .map(Value::Int)
                        .map_err(|e| FariError::new(e.message())),
                    // Ne devrait pas arriver (`typage` ne marque que des
                    // entiers typés) : règle ordinaire.
                    _ => match op {
                        BinOp::Add => l.add(&r),
                        BinOp::Sub => l.sub(&r),
                        BinOp::Mul => l.mul(&r),
                        BinOp::FloorDiv => l.floor_div(&r),
                        BinOp::Mod => l.modulo(&r),
                        BinOp::Pow => l.pow(&r),
                        _ => Err(FariError::new(format!("opération entière typée inconnue : {op:?}"))),
                    },
                }
            }

            Expr::EntierNeg(e) => {
                let v = self.eval_expr(e)?;
                match v {
                    Value::Int(a) => fari_runtime::entiers::oppose(a).map(Value::Int).map_err(|e| FariError::new(e.message())),
                    autre => autre.neg(),
                }
            }
        }
    }

    fn eval_binop(&mut self, left: &Expr, op: &BinOp, right: &Expr) -> FariResult<Value> {
        // Short-circuit for logical ops
        if *op == BinOp::And {
            let l = self.eval_expr(left)?;
            if !Self::verite(&l)? { return Ok(Value::Bool(false)); }
            let r = self.eval_expr(right)?;
            return Ok(Value::Bool(Self::verite(&r)?));
        }
        if *op == BinOp::Or {
            let l = self.eval_expr(left)?;
            if Self::verite(&l)? { return Ok(Value::Bool(true)); }
            let r = self.eval_expr(right)?;
            return Ok(Value::Bool(Self::verite(&r)?));
        }

        let l = self.eval_expr(left)?;
        let r = self.eval_expr(right)?;

        // Operator overloading for instances
        if let Value::Instance(inst) = &l {
            let class_name = inst.class_name.clone();
            let method_opt = match op {
                BinOp::Add      => Some("__ajouter__"),
                BinOp::Sub      => Some("__soustraire__"),
                BinOp::Mul      => Some("__multiplier__"),
                BinOp::Div      => Some("__diviser__"),
                BinOp::Mod      => Some("__modulo__"),
                BinOp::Pow      => Some("__puissance__"),
                BinOp::FloorDiv => Some("__div_entier__"),
                BinOp::Eq       => Some("__egal__"),
                BinOp::Ne       => Some("__different__"),
                BinOp::Lt       => Some("__lt__"),
                BinOp::Gt       => Some("__gt__"),
                BinOp::Le       => Some("__le__"),
                BinOp::Ge       => Some("__ge__"),
                BinOp::Croix    => Some("__multiplier__"),
                _ => None,
            };
            if let Some(m) = method_opt {
                if self.find_method(&class_name, m).is_some() {
                    return self.call_instance_method(l, m, vec![r], 0);
                }
            }
        }

        match op {
            BinOp::Add => match (&l, &r) {
                // Concaténation texte ↔ instance : respecte __texte__ (couvre l'interpolation)
                (Value::Str(s), Value::Instance(_)) => Ok(Value::Str(format!("{}{}", s, self.display_value(&r)))),
                (Value::Instance(_), Value::Str(s)) => Ok(Value::Str(format!("{}{}", self.display_value(&l), s))),
                _ => l.add(&r),
            },
            BinOp::Sub => l.sub(&r),
            BinOp::Mul => l.mul(&r),
            BinOp::Div => l.div(&r),
            BinOp::FloorDiv => l.floor_div(&r),
            BinOp::Mod => l.modulo(&r),
            BinOp::Pow => l.pow(&r),
            BinOp::Croix => crate::maths::matrice::croix(&l, &r),
            // Avec une expression à inconnues : une équation (`x² - 1 == 0`),
            // vraie ou fausse dans un test selon que ses membres sont égaux.
            BinOp::Eq if crate::maths::equation_possible(&l, &r) => crate::maths::arith(&BinOp::Eq, &l, &r),
            BinOp::Eq => Ok(Value::Bool(l.egal(&r)?)),
            BinOp::Ne => Ok(Value::Bool(!l.egal(&r)?)),
            // Avec une expression à inconnues : une inéquation (`x² < 4`).
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge if crate::maths::equation_possible(&l, &r) => crate::maths::arith(op, &l, &r),
            BinOp::Lt => Ok(Value::Bool(l.compare_lt(&r)?)),
            BinOp::Gt => Ok(Value::Bool(r.compare_lt(&l)?)),
            BinOp::Le => Ok(Value::Bool(!r.compare_lt(&l)?)),
            BinOp::Ge => Ok(Value::Bool(!l.compare_lt(&r)?)),
            BinOp::In => {
                match &r {
                    Value::List(lst) => Ok(Value::Bool(contient(&lst.elements(), &l)?)),
                    Value::Dict(d)   => Ok(Value::Bool(d.0.verrou().contains_key(&l.to_display()))),
                    Value::Str(s)    => Ok(Value::Bool(s.contains(l.to_display().as_str()))),
                    Value::Set(set)  => Ok(Value::Bool(set.0.verrou().contains_key(&l.to_display()))),
                    Value::Intervalle(e) => Ok(Value::Bool(e.contient(&l)?)),
                    Value::Musique(m) => Ok(Value::Bool(crate::musique::valeur::contient(m, &l)?)),
                    _ => Err(FariError::new(format!("'in': '{}' n'est pas une collection.", r.type_name()))),
                }
            }
            BinOp::NotIn => {
                match &r {
                    Value::List(lst) => Ok(Value::Bool(!contient(&lst.elements(), &l)?)),
                    Value::Dict(d)   => Ok(Value::Bool(!d.0.verrou().contains_key(&l.to_display()))),
                    Value::Str(s)    => Ok(Value::Bool(!s.contains(l.to_display().as_str()))),
                    Value::Set(set)  => Ok(Value::Bool(!set.0.verrou().contains_key(&l.to_display()))),
                    Value::Intervalle(e) => Ok(Value::Bool(!e.contient(&l)?)),
                    Value::Musique(m) => Ok(Value::Bool(!crate::musique::valeur::contient(m, &l)?)),
                    _ => Err(FariError::new(format!("'non in': '{}' n'est pas une collection.", r.type_name()))),
                }
            }
            BinOp::And | BinOp::Or => unreachable!(),
        }
    }

    // Display using __texte__ if available
    pub fn display_value(&mut self, v: &Value) -> String {
        if let Value::Instance(inst) = v {
            let class_name = inst.class_name.clone();
            if self.find_method(&class_name, "__texte__").is_some() {
                if let Ok(result) = self.call_instance_method(v.clone(), "__texte__", vec![], 0) {
                    return result.to_display();
                }
            }
        }
        v.to_display()
    }

    // ─── Function calls ───────────────────────────────────────────────────────

    pub fn call_function(&mut self, name: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
        if let Some(val) = self.env.get(name) {
            match &val {
                Value::Func(func) => {
                    let func = func.clone();
                    return self.call_user_func(&func, args, line);
                }
                Value::Instance(inst) => {
                    let class_name = inst.class_name.clone();
                    if self.find_method(&class_name, "__appel__").is_some() {
                        return self.call_instance_method(val, "__appel__", args, line);
                    }
                }
                // f = x² + 1 ; f(2) → 5
                Value::Sym(e) => return crate::maths::appeler_expression(e, args).map_err(|e| e.with_line(line)),
                _ => {}
            }
        }
        builtins::call(self, name, args, line)
    }

    /// Invoque une valeur appelable : lambda (`savir`) ou instance avec `__appel__`.
    pub fn call_value(&mut self, callee: Value, args: Vec<Value>, line: usize) -> FariResult<Value> {
        match callee {
            Value::Func(func) => self.call_user_func(&func, args, line),
            Value::Instance(inst) if self.find_method(&inst.class_name, "__appel__").is_some() => {
                self.call_instance_method(Value::Instance(inst), "__appel__", args, line)
            }
            Value::Sym(e) => crate::maths::appeler_expression(&e, args).map_err(|e| e.with_line(line)),
            other => Err(FariError::at(format!("'{}' n'est pas appelable.", other.type_name()), line)),
        }
    }

    /// Erreur avec ligne si elle est connue (`line > 0`), sinon sans — pour que
    /// `exec_stmt` puisse la compléter avec la ligne de l'instruction englobante.
    fn err_at(msg: String, line: usize) -> FariError {
        if line > 0 { FariError::at(msg, line) } else { FariError::new(msg) }
    }

    /// Un type de valeur correspond-il à l'annotation `expected` (« entier »,
    /// « nombre » = entier ou réel, « quelconque » = tout, ou un nom d'archet —
    /// une instance de sous-classe est acceptée pour une annotation parente) ?
    fn type_matches(&self, expected: &str, val: &Value) -> bool {
        match expected {
            "quelconque" | "any" => true,
            "nombre" => matches!(val, Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Complexe(_))
                || matches!(val, Value::Sym(e) if e.variables().is_empty()),
            "expression" => matches!(val, Value::Sym(_)),
            "matrice" => matches!(val, Value::Matrice(_)),
            _ => {
                if val.type_name() == expected { return true; }
                if let Value::Instance(inst) = val {
                    let mut cur = inst.class_name.clone();
                    loop {
                        if cur == expected { return true; }
                        match self.env.classes.get(&cur).and_then(|d| d.parent.clone()) {
                            Some(p) => cur = p,
                            None => return false,
                        }
                    }
                }
                false
            }
        }
    }

    fn check_arg_type(&self, func_name: &str, param: &str, expected: &str, val: &Value, line: usize) -> FariResult<()> {
        self.verifier_type(Lieu::Parametre { fonction: func_name, parametre: param }, expected, val)
            .map_err(|e| e.with_line(line))
    }

    /// La valeur a-t-elle le type annoté ? Un `entier` typé tient sur 64 bits :
    /// un entier sans limite y est refusé (mêmes messages que les programmes
    /// compilés, voir `fari_runtime::messages`).
    fn verifier_type(&self, lieu: Lieu, attendu: &str, val: &Value) -> FariResult<()> {
        if attendu == "entier" {
            if let Value::Grand(_) = val {
                return Err(FariError::new(messages::entier_trop_grand(lieu, &val.to_display())));
            }
        }
        if self.type_matches(attendu, val) { return Ok(()); }
        Err(FariError::new(messages::mauvais_type(lieu, attendu, val.type_name(), &val.to_display())))
    }

    /// Lie un paramètre dans le cadre de la fonction ; typé s'il est annoté
    /// d'un type statique (`entier`, `reel`, `bool`, `texte`).
    fn lier_parametre(&mut self, param: &str, t: Option<&str>, val: Value) {
        self.env.set_local(param, val);
        if let Some(t) = t.filter(|t| crate::typage::est_statique(t)) {
            self.env.typer(param, t);
        }
    }

    /// Exécute le corps d'une fonction (cadre et paramètres déjà en place) et
    /// rend son résultat, vérifié s'il est typé (`rend …`). Sans `rendre`, le
    /// résultat est nul ; l'erreur éventuelle n'a pas de ligne : c'est celle
    /// de l'appel qui sera notée.
    fn executer_corps(&mut self, func: &FariFunc) -> FariResult<Value> {
        self.retours.push(func.ret_type.as_ref().map(|t| (func.name.clone(), t.clone())));
        let resultat = self.exec_block(&func.body);
        self.retours.pop();
        if let Some(Signal::Return(v)) = resultat? {
            return Ok(v);
        }
        if let Some(t) = &func.ret_type {
            self.verifier_type(Lieu::Retour { fonction: &func.name }, t, &Value::Null)?;
        }
        Ok(Value::Null)
    }

    pub fn call_user_func(&mut self, func: &Arc<FariFunc>, args: Vec<Value>, line: usize) -> FariResult<Value> {
        if args.len() > func.params.len() {
            return Err(Self::err_at(format!(
                "'{}' : trop d'arguments (attendu {}, reçu {}).",
                func.name, func.params.len(), args.len()
            ), line));
        }

        self.env.push_fn();

        // Restore captured closure environment (free variables)
        for (k, v) in &func.captured {
            self.env.set_local(k, v.clone());
        }

        // Bind parameters (override any captured vars with same name)
        for (i, param) in func.params.iter().enumerate() {
            let val = if i < args.len() {
                let v = args[i].clone();
                if let Some(Some(t)) = func.param_types.get(i) {
                    if let Err(e) = self.check_arg_type(&func.name, param, t, &v, line) {
                        self.env.pop_fn();
                        return Err(e);
                    }
                }
                v
            } else if let Some(default_expr) = func.defaults.get(param) {
                let expr = default_expr.clone();
                match self.eval_expr(&expr) {
                    Ok(v) => v,
                    Err(e) => {
                        self.env.pop_fn();
                        return Err(e);
                    }
                }
            } else {
                self.env.pop_fn();
                return Err(Self::err_at(
                    format!("'{}' : paramètre '{}' manquant (attendu {}, reçu {}).",
                        func.name, param, func.params.len(), args.len()), line
                ));
            };
            let t = func.param_types.get(i).and_then(|t| t.as_deref());
            self.lier_parametre(param, t, val);
        }

        let result = self.executer_corps(func);
        self.env.pop_fn();
        result
    }

    /// Appelle une fonction d'un **module** (`querre … comme M`) en rendant tout le
    /// namespace du module visible dans son corps → résout les références entre
    /// fonctions du module (y compris la **récursion mutuelle**).
    fn call_module_func(&mut self, ns: &Arc<Mutex<IndexMap<String, Value>>>,
                        func: &Arc<FariFunc>, args: Vec<Value>, line: usize) -> FariResult<Value> {
        if args.len() > func.params.len() {
            return Err(Self::err_at(format!(
                "'{}' : trop d'arguments (attendu {}, reçu {}).",
                func.name, func.params.len(), args.len()
            ), line));
        }
        self.env.push_fn();
        for (k, v) in ns.verrou().iter() { self.env.set_local(k, v.clone()); }
        for (k, v) in &func.captured { self.env.set_local(k, v.clone()); }
        for (i, param) in func.params.iter().enumerate() {
            let val = if i < args.len() {
                let v = args[i].clone();
                if let Some(Some(t)) = func.param_types.get(i) {
                    if let Err(e) = self.check_arg_type(&func.name, param, t, &v, line) {
                        self.env.pop_fn();
                        return Err(e);
                    }
                }
                v
            }
                else if let Some(d) = func.defaults.get(param) {
                    let e = d.clone();
                    match self.eval_expr(&e) {
                        Ok(v) => v,
                        Err(err) => {
                            self.env.pop_fn();
                            return Err(err);
                        }
                    }
                }
                else {
                    self.env.pop_fn();
                    return Err(Self::err_at(format!("'{}' : paramètre '{}' manquant.", func.name, param), line));
                };
            let t = func.param_types.get(i).and_then(|t| t.as_deref());
            self.lier_parametre(param, t, val);
        }
        let result = self.executer_corps(func);
        self.env.pop_fn();
        result
    }

    // ─── Concurrence (vrais threads) ────────────────────────────────────────────

    /// `fil(fonction[, args…])` — lance un **vrai thread** exécutant `fonction(args)`
    /// dans un interpréteur neuf, ensemencé avec l'environnement courant. Les listes/
    /// dicts et les cellules `partage` restent **réellement partagés** (même `Arc`),
    /// d'où la mémoire commune. Renvoie une poignée `fil` (à passer à `attendre`).
    pub fn fil_spawn(&mut self, args: Vec<Value>) -> FariResult<Value> {
        let mut it = args.into_iter();
        let func = match it.next() {
            Some(Value::Func(f)) => f,
            _ => return Err(FariError::new("fil: le premier argument doit être une fonction (savir).")),
        };
        let rest: Vec<Value> = it.collect();
        let vars = self.env.all_vars();          // Arcs partagés → mémoire commune
        let classes = self.env.classes.clone();
        let arguments = self.shell.arguments.clone();
        let handle = std::thread::spawn(move || {
            let mut sub = Interpreter::new();
            sub.shell.arguments = arguments;
            for (k, v) in vars { sub.env.set_global(&k, v); }
            for (k, c) in classes { sub.env.define_class(&k, c); }
            sub.call_user_func(&func, rest, 0)
        });
        Ok(Value::Fil(Arc::new(Mutex::new(Some(handle)))))
    }

    /// Méthodes d'une cellule partagée : `lire()`, `ecrire(v)`, `modifier(fonction)`.
    pub fn cellule_method(&mut self, cell: Arc<Mutex<Value>>, method: &str, args: Vec<Value>) -> FariResult<Value> {
        // Le verrou n'est pas réentrant : toucher la cellule depuis sa propre
        // `modifier` figerait le programme.
        if crate::value::en_modification(&cell) {
            return Err(FariError::new(format!(
                "cellule.{method}(): cellule en cours de modification ; utilise la valeur reçue en argument."
            )));
        }
        // Un autre fil peut tenir la cellule dans `modifier` en attendant
        // celui-ci : l'attente ne finirait jamais.
        let verrouiller = |cell| crate::attente::verrouiller_cellule(cell).ok_or_else(|| FariError::new(format!(
            "cellule.{method}(): interblocage — un fil tient cette cellule dans modifier() en attendant celui-ci."
        )));
        match method {
            "lire" | "valeur" | "get" => Ok(verrouiller(&cell)?.clone()),
            "ecrire" | "definir" | "set" => {
                *verrouiller(&cell)? = args.into_iter().next().unwrap_or(Value::Null);
                Ok(Value::Null)
            }
            // Lecture-modification-écriture **atomique** : le verrou est tenu pendant
            // l'appel de `fonction(valeur_courante)` → pas de course entre threads.
            "modifier" | "muter" | "update" => {
                let f = args.into_iter().next()
                    .ok_or_else(|| FariError::new("modifier(fonction): fonction requise."))?;
                let mut g = verrouiller(&cell)?;
                // Déclarée après `g` : lâchée avant le verrou.
                let _tenue = crate::attente::GardeTenue::new(&cell);
                let cur = g.clone();
                let garde = crate::value::GardeModification::new(&cell);
                let res = self.call_value(f, vec![cur], 0);
                drop(garde);
                let new = res?;
                *g = new.clone();
                Ok(new)
            }
            _ => Err(FariError::new(format!("cellule : méthode inconnue « {method} » (lire, ecrire, modifier)."))),
        }
    }

    // ─── Method calls ─────────────────────────────────────────────────────────

    pub fn call_method(&mut self, obj: Value, method: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
        match &obj {
            Value::Instance(_) => self.call_instance_method(obj, method, args, line),
            Value::List(_) => builtins::list_method(obj, method, args),
            Value::Dict(_) => builtins::dict_method(obj, method, args),
            Value::Str(_) => match builtins::methods::fonction_de_methode_texte(method) {
                // `t.majuscules()` = `majuscules(t)` ; `t.regex_teste(m)` = `regex_teste(m, t)`.
                Some((fonction, motif_d_abord)) => {
                    let mut a = Vec::with_capacity(args.len() + 1);
                    let mut args = args.into_iter();
                    if motif_d_abord {
                        a.extend(args.next());
                    }
                    a.push(obj);
                    a.extend(args);
                    builtins::call(self, fonction, a, line)
                }
                None => builtins::str_method(obj, method, args),
            },
            Value::Set(_) => builtins::set_method(obj, method, args),
            Value::Queue(_) => builtins::queue_method(obj, method, args),
            Value::Stack(_) => builtins::stack_method(obj, method, args),
            Value::Cellule(c) => { let c = c.clone(); self.cellule_method(c, method, args) }
            Value::Matrice(_) | Value::Sym(_) | Value::Grand(_) | Value::Fraction(_) | Value::Complexe(_) => {
                crate::maths::methode(self, obj, method, args, line)
            }
            Value::Musique(_) => crate::musique::methode(self, obj, method, args, line),
            Value::Science(_) => crate::science::methode(self, obj, method, args, line),
            _ => Err(Self::err_at(format!(
                "Méthode '.{}()' indisponible sur '{}'.", method, obj.type_name()
            ), line)),
        }
    }

    /// Noms de méthodes disponibles sur `class_name`, en remontant la hiérarchie —
    /// utilisé pour les suggestions « vouliez-vous dire… ? » sur méthode inconnue.
    fn method_names(&self, class_name: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut cur = class_name.to_string();
        while let Some(def) = self.env.classes.get(&cur) {
            names.extend(def.methods.iter().map(|m| m.name.clone()));
            match &def.parent { Some(p) => cur = p.clone(), None => break }
        }
        names
    }

    pub fn call_instance_method(&mut self, obj: Value, method: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
        if let Value::Instance(inst) = &obj {
            let class_name = inst.class_name.clone();

            // Look up method in class hierarchy
            let func_opt = self.find_method(&class_name, method);

            if let Some(func) = func_opt {
                self.env.push_fn();
                self.env.set_local("soi", obj.clone());

                // Bind parameters (skip first 'soi' param), en gardant les
                // annotations de type alignées après le filtrage.
                let params: Vec<(String, Option<String>)> = func.params.iter().cloned()
                    .zip(func.param_types.iter().cloned())
                    .filter(|(p, _)| p != "soi")
                    .collect();
                for (i, (param, ptype)) in params.iter().enumerate() {
                    let val = if i < args.len() {
                        let v = args[i].clone();
                        if let Some(t) = ptype {
                            if let Err(e) = self.check_arg_type(&func.name, param, t, &v, line) {
                                self.env.pop_fn();
                                return Err(e);
                            }
                        }
                        v
                    } else if let Some(default_expr) = func.defaults.get(param) {
                        let expr = default_expr.clone();
                        match self.eval_expr(&expr) {
                            Ok(v) => v,
                            Err(e) => {
                                self.env.pop_fn();
                                return Err(e);
                            }
                        }
                    } else {
                        Value::Null
                    };
                    self.lier_parametre(param, ptype.as_deref(), val);
                }

                let result = self.executer_corps(&func);
                // Attrs are shared via Rc — no sync needed
                self.env.pop_fn();
                return result;
            }

            // Pas de méthode : repli sur un attribut. S'il est appelable, l'invoquer
            // avec les arguments (lambda stockée en attribut : `obj.f(args)`).
            let attr_val = inst.attrs.verrou().get(method).cloned();
            match attr_val {
                // Fonction d'un module : le namespace du module est rendu visible.
                Some(Value::Func(func)) if class_name == "module" => {
                    let ns = inst.attrs.clone();
                    self.call_module_func(&ns, &func, args, line)
                }
                Some(Value::Func(func)) => self.call_user_func(&func, args, line),
                Some(Value::Instance(ai)) if self.find_method(&ai.class_name, "__appel__").is_some() => {
                    self.call_instance_method(Value::Instance(ai), "__appel__", args, line)
                }
                Some(v) => Ok(v),
                None => {
                    let mut candidates = self.method_names(&class_name);
                    candidates.extend(inst.attrs.verrou().keys().cloned());
                    let hint = crate::error::suggest(method, candidates.iter().map(|s| s.as_str()));
                    let e = Self::err_at(format!(
                        "Méthode ou attribut '{}' introuvable sur '{}'.", method, class_name
                    ), line);
                    Err(match hint { Some(h) => e.with_hint(h), None => e })
                }
            }
        } else {
            unreachable!()
        }
    }

    /// L'archet `class_name` (ou un parent) a-t-il la méthode `method` ? Sans
    /// recopier son corps, contrairement à [`Self::find_method`] : sert aux jeux,
    /// qui le demandent pour chaque objet à chaque image.
    pub fn a_methode(&self, class_name: &str, method: &str) -> bool {
        let mut current = class_name;
        loop {
            let Some(def) = self.env.classes.get(current) else { return false };
            if def.methods.iter().any(|m| m.name == method) {
                return true;
            }
            match &def.parent {
                Some(p) => current = p,
                None => return false,
            }
        }
    }

    /// Nombre de paramètres de la méthode (sans `soi`), si elle existe.
    pub fn arite_methode(&self, class_name: &str, method: &str) -> Option<usize> {
        let mut current = class_name;
        loop {
            let def = self.env.classes.get(current)?;
            if let Some(m) = def.methods.iter().find(|m| m.name == method) {
                return Some(m.params.iter().filter(|p| p.name != "soi").count());
            }
            current = def.parent.as_deref()?;
        }
    }

    pub fn find_method(&self, class_name: &str, method: &str) -> Option<FariFunc> {
        let mut current = class_name.to_string();
        loop {
            let def = self.env.classes.get(&current)?;
            for m in &def.methods {
                if m.name == method {
                    let mut defaults = IndexMap::new();
                    let mut param_types = Vec::new();
                    let params: Vec<String> = m.params.iter().map(|p| {
                        if let Some(de) = &p.default { defaults.insert(p.name.clone(), de.clone()); }
                        param_types.push(p.type_ann.clone());
                        p.name.clone()
                    }).collect();
                    return Some(FariFunc {
                        name: m.name.clone(), params, param_types, defaults,
                        body: m.body.clone(), captured: IndexMap::new(),
                        ret_type: m.ret_type.clone(),
                    });
                }
            }
            let parent = def.parent.clone()?;
            current = parent;
        }
    }

    // ─── Class instantiation ──────────────────────────────────────────────────

    pub fn instantiate(&mut self, class_name: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
        if !self.env.classes.contains_key(class_name) {
            let hint = crate::error::suggest(class_name, self.env.classes.keys().map(|s| s.as_str()));
            let e = Self::err_at(format!("Archet '{}' inconnu.", class_name), line);
            return Err(match hint { Some(h) => e.with_hint(h), None => e });
        }

        let inst = FariInstance {
            class_name: class_name.to_string(),
            attrs: Arc::new(Mutex::new(IndexMap::new())),
        };
        let val = Value::Instance(inst);

        // Call constructor (__init__ or creer)
        let ctor = ["__init__", "creer"].iter().find(|n| self.find_method(class_name, n).is_some()).copied();
        if let Some(ctor_name) = ctor {
            self.call_instance_method(val.clone(), ctor_name, args, line)?;
        }

        Ok(val)
    }

    /// Valeur de vérité d'une condition. Une inéquation à inconnues
    /// (`x < 3`, x symbole) n'est ni vraie ni faux : erreur explicite.
    fn verite(v: &Value) -> FariResult<bool> {
        if let Value::Sym(s) = v {
            if let crate::maths::sym::Sym::Ineg(..) = **s {
                return Err(FariError::new(format!(
                    "« {} » n'est ni vrai ni faux tant que ses inconnues n'ont pas de valeur : resoudre(…) en donne les solutions.",
                    v.to_display())));
            }
        }
        Ok(v.is_truthy())
    }

    // ─── Iteration helper ─────────────────────────────────────────────────────

    fn elements_iterables(&mut self, val: Value, line: usize) -> FariResult<Vec<Value>> {
        match val {
            Value::List(l) => Ok(l.0.verrou().clone()),
            Value::Str(s) => Ok(s.chars().map(|c| Value::Str(c.to_string())).collect()),
            Value::Bytes(b) => Ok(b.iter().map(|o| Value::Int(*o as i64)).collect()),
            Value::Dict(d) => Ok(d.0.verrou().keys().cloned().map(Value::Str).collect()),
            Value::Set(s) => Ok(s.0.verrou().values().cloned().collect()),
            Value::Queue(q) => Ok(q.0.verrou().iter().cloned().collect()),
            Value::Stack(s) => Ok(s.0.verrou().iter().cloned().collect()),
            Value::Matrice(ref m) => Ok(crate::maths::matrice::parcours(m)),
            Value::Musique(ref m) => crate::musique::valeur::parcourir(m).map_err(|mut e| {
                if e.line.is_none() { e.line = Some(line); }
                e
            }),
            Value::Science(ref s) => crate::science::parcourir(s).map_err(|mut e| {
                if e.line.is_none() { e.line = Some(line); }
                e
            }),
            Value::Instance(ref inst) => {
                let class_name = inst.class_name.clone();
                if self.find_method(&class_name, "__iter__").is_some() {
                    let result = self.call_instance_method(val, "__iter__", vec![], line)?;
                    self.elements_iterables(result, line)
                } else {
                    Err(FariError::at(
                        format!("'{}' n'est pas itérable (manque __iter__).", inst.class_name), line
                    ))
                }
            }
            _ => Err(FariError::at(
                format!("'{}' n'est pas itérable.", val.type_name()), line
            )),
        }
    }
}

/// `x in elements` : un élément égal à `x` (comparaison de `==`). Sur une
/// copie des éléments : la liste peut se contenir elle-même.
pub fn contient(elements: &[Value], x: &Value) -> FariResult<bool> {
    for e in elements {
        if e.egal(x)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Positions (à partir de 0) prises par la tranche `[debut..fin]` (bornes
/// comprises, à partir de 1, négatives depuis la fin) avec le pas `pas`
/// (non nul ; négatif : de la fin vers le début).
fn indices_tranche(len: usize, debut: Option<i64>, fin: Option<i64>, pas: i64) -> Vec<usize> {
    let n = len as i64;
    let si = debut.map(|d| if d >= 0 { (d - 1).max(0) } else { (n + d).max(0) }).unwrap_or(0).min(n) as usize;
    let ei = fin.map(|f| if f >= 0 { f.min(n) } else { (n + f + 1).max(0) }).unwrap_or(n) as usize;
    if si >= ei {
        return Vec::new();
    }
    if pas > 0 {
        (si..ei).step_by(pas as usize).collect()
    } else {
        (si..ei).rev().step_by(pas.unsigned_abs() as usize).collect()
    }
}
