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
use crate::value::{Value, FariList, FariDict, FariInstance, FariFunc, ModuleNs};
use crate::builtins;
use fari_runtime::messages::{self, Borne, Chemin, Lieu, OuElement};
use crate::listes_typees::garde_son_type;
use crate::value::{Endroit, TypeConteneur, TypeDict};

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
    /// Parallèle à `scopes` : un cadre peut être le niveau principal d'un
    /// module (`querre`), dont les noms vivent dans le module (partagés).
    modules: Vec<Option<Arc<ModuleNs>>>,
    /// Nombre de cadres de module ouverts (0 : recherche directe).
    nb_modules: usize,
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
            modules: vec![None],
            nb_modules: 0,
        }
    }

    /// Environnement où s'exécute un module : son niveau principal est le
    /// module lui-même ; il ne voit pas les variables du fichier qui l'importe.
    pub fn pour_module(ns: Arc<ModuleNs>) -> Self {
        let mut env = Env::new();
        env.modules[0] = Some(ns);
        env.nb_modules = 1;
        env
    }

    pub fn push(&mut self) {
        self.scopes.push(Scope::default());
        self.types.push(FxHashMap::default());
        self.global_marks.push(FxHashSet::default());
        self.modules.push(None);
    }
    pub fn pop(&mut self) {
        self.scopes.pop();
        self.types.pop();
        self.global_marks.pop();
        if let Some(Some(_)) = self.modules.pop() {
            self.nb_modules -= 1;
        }
    }

    /// Ouvre le cadre du module d'une fonction appelée (sous son propre cadre) :
    /// elle y trouve les noms de son module.
    pub fn push_module(&mut self, ns: Arc<ModuleNs>) {
        self.push();
        *self.modules.last_mut().expect("cadre") = Some(ns);
        self.nb_modules += 1;
    }

    /// Vide le cadre courant **en conservant sa capacité allouée** — permet de
    /// réutiliser une seule table de portée sur toutes les itérations d'une boucle
    /// (au lieu d'allouer/libérer une `HashMap` par tour).
    pub fn clear_top(&mut self) {
        if let Some(s) = self.scopes.last_mut() { s.clear(); }
        if let Some(t) = self.types.last_mut() { if !t.is_empty() { t.clear(); } }
        if let Some(m) = self.global_marks.last_mut() { m.clear(); }
    }

    /// Toutes les variables : cadres, globales et modules ouverts (pour le
    /// contrôle des marques, voir `crate::listes_typees::controle`).
    pub fn variables(&self) -> Vec<(String, Value)> {
        let mut v: Vec<(String, Value)> = self.scopes.iter().chain(std::iter::once(&self.globals))
            .flat_map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())))
            .collect();
        for m in self.modules.iter().flatten() {
            if let Ok(valeurs) = m.valeurs.lock() {
                v.extend(valeurs.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        v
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
        if self.nb_modules > 0 {
            return self.get_avec_modules(name);
        }
        if self.is_marked_global(name) {
            return self.scopes[0].get(name).cloned().or_else(|| self.globals.get(name).cloned());
        }
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) { return Some(v.clone()); }
        }
        self.globals.get(name).cloned()
    }

    /// Valeur de `name` dans le cadre `i` (module compris).
    fn dans_cadre(&self, i: usize, name: &str) -> Option<Value> {
        if let Some(v) = self.scopes[i].get(name) { return Some(v.clone()); }
        self.modules[i].as_ref().and_then(|m| m.valeurs.verrou().get(name).cloned())
    }

    fn get_avec_modules(&self, name: &str) -> Option<Value> {
        if self.is_marked_global(name) {
            return self.dans_cadre(0, name).or_else(|| self.globals.get(name).cloned());
        }
        (0..self.scopes.len()).rev().find_map(|i| self.dans_cadre(i, name))
            .or_else(|| self.globals.get(name).cloned())
    }

    /// Le cadre `i` lie-t-il `name` ?
    fn lie(&self, i: usize, name: &str) -> bool {
        self.scopes[i].contains_key(name)
            || self.modules[i].as_ref().is_some_and(|m| m.valeurs.verrou().contains_key(name))
    }

    /// Écrit `name` dans le cadre `i` (dans son module s'il en est un).
    fn ecrire(&mut self, i: usize, name: &str, val: Value) {
        match &self.modules[i] {
            Some(m) => { m.valeurs.verrou().insert(name.to_string(), val); }
            None => Self::assign(&mut self.scopes[i], name, val),
        }
    }

    pub fn set(&mut self, name: &str, val: Value) {
        if self.nb_modules > 0 {
            let i = if self.is_marked_global(name) { 0 } else {
                (0..self.scopes.len()).rev().find(|&i| self.lie(i, name)).unwrap_or(self.scopes.len() - 1)
            };
            return self.ecrire(i, name, val);
        }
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
        if let Some(m) = &self.modules[i] {
            m.valeurs.verrou().insert(name.to_string(), val);
            m.types.verrou().remove(name);
            return;
        }
        Self::assign(&mut self.scopes[i], name, val);
        // Nouvelle liaison : sans type tant que `typer` n'en donne pas.
        let types = &mut self.types[i];
        if !types.is_empty() { types.remove(name); }
    }

    /// Donne le type `t` à la variable que `set_local` vient de lier.
    pub fn typer(&mut self, name: &str, t: &str) {
        let i = if self.is_marked_global(name) { 0 } else { self.scopes.len() - 1 };
        if let Some(m) = &self.modules[i] {
            m.types.verrou().insert(name.to_string(), t.to_string());
        } else {
            self.types[i].insert(name.to_string(), t.to_string());
        }
        self.types_utilises = true;
    }

    /// Type déclaré de la variable que `set` modifierait (la plus proche).
    pub fn type_de(&self, name: &str) -> Option<std::borrow::Cow<'_, str>> {
        use std::borrow::Cow;
        if self.nb_modules > 0 {
            let i = if self.is_marked_global(name) { 0 } else {
                (0..self.scopes.len()).rev().find(|&i| self.lie(i, name))?
            };
            if !self.scopes[i].contains_key(name) {
                let m = self.modules[i].as_ref()?;
                return m.types.verrou().get(name).cloned().map(Cow::Owned);
            }
            return self.types[i].get(name).map(|t| Cow::Borrowed(t.as_str()));
        }
        if !self.types_utilises { return None; }
        if self.is_marked_global(name) {
            return self.types[0].get(name).map(|t| Cow::Borrowed(t.as_str()));
        }
        let i = self.scopes.iter().rposition(|s| s.contains_key(name))?;
        self.types[i].get(name).map(|t| Cow::Borrowed(t.as_str()))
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
        for (i, scope) in self.scopes.iter().enumerate() {
            if let Some(ns) = &self.modules[i] {
                for (k, v) in ns.valeurs.verrou().iter() { m.insert(k.clone(), v.clone()); }
            }
            for (k, v) in scope { m.insert(k.clone(), v.clone()); }
        }
        m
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
    /// Script exécuté (tel qu'écrit sur la ligne de commande) : ses `querre`
    /// cherchent leurs modules dans son dossier. `None` (mode interactif) :
    /// le dossier courant.
    pub fichier_script: Option<String>,
    /// Modules déjà chargés (exécutés une seule fois), par chemin.
    modules: HashMap<std::path::PathBuf, Arc<ModuleNs>>,
    /// Modules en cours de chargement (imports circulaires) : clé, chemin.
    chargement: Vec<(std::path::PathBuf, String)>,
    /// Module du code qui s'exécute (`None` : le script).
    module_courant: Option<Arc<ModuleNs>>,
}

impl Default for Interpreter {
    fn default() -> Self { Self::new() }
}

/// Première clé d'un littéral ou d'une compréhension de dictionnaire qui
/// n'est pas un texte : son type et son affichage.
type CleRefusee = Option<(std::borrow::Cow<'static, str>, String)>;

/// Fonction appelée par un appel, cherchée pour le type de ses paramètres
/// (listes nées typées) : voir `Interpreter::args_types`.
enum Appele<'a> {
    /// `f(…)`
    Nom(&'a str),
    /// `expr(…)` : la valeur appelée.
    Valeur(&'a Value),
    /// `novel C(…)`
    Classe(&'a str),
    /// `o.m(…)` : l'objet et le nom de la méthode.
    Methode(&'a Value, &'a str),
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
            fichier_script: None,
            modules: HashMap::new(),
            chargement: Vec::new(),
            module_courant: None,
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
        if crate::listes_typees::controle() {
            let r = self.exec_stmt_brut(stmt, line);
            if r.is_ok() {
                self.controler_marques(line);
            }
            return r;
        }
        self.exec_stmt_brut(stmt, line)
    }

    /// Contrôle des marques (réservé aux tests) : aucune liste accessible
    /// par une variable ne doit être en cours de naissance.
    #[cold]
    fn controler_marques(&self, line: usize) {
        if let Some(nom) = crate::listes_typees::variable_marquee(self.env.variables().iter().map(|(k, v)| (k.as_str(), v))) {
            eprintln!("Contrôle des marques : une liste marquée est accessible par « {nom} » (ligne {line}).");
            std::process::exit(70);
        }
    }

    #[inline(always)]
    fn exec_stmt_brut(&mut self, stmt: &Stmt, line: usize) -> FariResult<Option<Signal>> {
        self.exec_stmt_inner(stmt).map_err(|mut e| {
            if e.line.is_none() {
                e.line = Some(line);
            }
            // Code d'un module : l'erreur cite son fichier.
            if e.file.is_none() {
                if let Some(m) = &self.module_courant {
                    e.file = Some(m.fichier.clone());
                }
            }
            e
        })
    }

    /// Borne ou pas d'une boucle `de` : converti en entier ; si la variable
    /// est annotée (`typee`), un entier de 64 bits, sans conversion.
    fn borne(&mut self, expr: &Expr, borne: Borne, typee: bool, line: usize) -> FariResult<i64> {
        let v = self.eval_expr(expr)?;
        if !typee {
            return v.to_int().ok_or_else(|| FariError::at(borne.pas_un_entier(), line));
        }
        match v {
            Value::Int(n) => Ok(n),
            Value::Grand(_) => Err(FariError::at(messages::borne_trop_grande(borne, &v.to_display()), line)),
            _ => Err(FariError::at(messages::borne_mauvais_type(borne, &v.annotation(), &v.to_display()), line)),
        }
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
                    Some(expr) => match type_ann.as_deref().and_then(TypeConteneur::de_annotation) {
                        Some(t) => self.eval_attendu(expr, t, Lieu::Variable { nom: name })?,
                        None => self.eval_expr(expr)?,
                    },
                    None => Value::Null,
                };
                if let Some(t) = type_ann {
                    self.verifier_type(Lieu::Variable { nom: name }, t, &val)?;
                }
                self.env.set_local(name, val);
                if let Some(t) = type_ann.as_deref().filter(|t| garde_son_type(t)) {
                    self.env.typer(name, t);
                }
                Ok(None)
            }

            Stmt::Assign { target, value, line } => {
                // Variable `liste[T]` ou `dict[texte, V]` : ce que la droite
                // crée naît typé.
                let attendu = match target {
                    AssignTarget::Variable(name) if crate::listes_typees::vues() => {
                        self.env.type_de(name).and_then(|t| TypeConteneur::de_annotation(&t)).map(|t| (t, name))
                    }
                    _ => None,
                };
                // `m[i] <- …`, `m[a..b] <- …` : les listes que la valeur crée
                // sont marquées, et prennent leur type une fois `m` et
                // l'indice connus (la valeur est évaluée avant eux).
                let marquee = matches!(target, AssignTarget::Index { .. } | AssignTarget::Slice { .. })
                    && crate::listes_typees::imbriquees_vues()
                    && crate::listes_typees::cree_une_liste(value, &|n| self.predefinie(n));
                let val = match attendu {
                    Some((t, name)) => self.eval_attendu(value, t, Lieu::Variable { nom: name })?,
                    None if marquee => self.eval_marque(value)?,
                    None => self.eval_expr(value)?,
                };
                self.affecter(target, val, *line, marquee)?;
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
                            .map(|(k, v)| Value::List(FariList::nouvelle(
                                vec![Value::Str(k.clone()), v.clone()]
                            )))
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

            Stmt::ForRange { var, typee, start, end, step, body, line } => {
                let s = self.borne(start, Borne::Debut, *typee, *line)?;
                let e = self.borne(end, Borne::Fin, *typee, *line)?;
                let st = match step {
                    Some(expr) => self.borne(expr, Borne::Pas, *typee, *line)?,
                    None => 1,
                };
                if st == 0 { return Err(FariError::at("Le pas ne peut pas être zéro.", *line)); }
                self.env.push(); // portée réutilisée sur toutes les itérations
                let mut i = s;
                let outcome = loop {
                    if (st > 0 && i > e) || (st < 0 && i < e) { break Ok(None); }
                    self.env.clear_top();
                    self.env.set_local(var, Value::Int(i));
                    if *typee { self.env.typer(var, "entier"); }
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
                    module: self.module_courant.as_ref().map(Arc::downgrade),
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
                // `rend liste[T]`, `rend dict[texte, V]` : ce que `rendre`
                // crée naît typé.
                let attendu = match self.retours.last() {
                    Some(Some((f, t))) if crate::listes_typees::vues() => TypeConteneur::de_annotation(t).map(|t| (t, f.clone())),
                    _ => None,
                };
                let val = match (value, &attendu) {
                    (Some(expr), Some((t, f))) => self.eval_attendu(expr, *t, Lieu::Retour { fonction: f })?,
                    (Some(expr), None) => self.eval_expr(expr)?,
                    (None, _) => Value::Null,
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
                                if crate::listes_typees::controle() {
                                    self.controler_marques(err.line.unwrap_or(0));
                                }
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
                // Autant de valeurs que de noms, sinon une erreur (une valeur
                // manquante ne devient pas `nul`, une valeur en trop n'est
                // pas ignorée).
                let val = self.eval_expr(value)?;
                let items = self.elements_iterables(val, *line)
                    .map_err(|e| FariError::at(format!("Déballage : {}", e.message), *line))?;
                if items.len() != names.len() {
                    let valeurs = match items.len() {
                        0 => "aucune valeur".to_string(),
                        1 => "1 valeur".to_string(),
                        n => format!("{n} valeurs"),
                    };
                    return Err(FariError::at(format!("Déballage : {} noms pour {valeurs}.", names.len()), *line));
                }
                for (name, v) in names.iter().zip(items) {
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
                let ns = self.charger_module(module, *line)?;
                if let Some(name) = alias {
                    // Le module lui-même : `M.fonction(...)`, `M.variable`.
                    let m = Value::Instance(FariInstance {
                        class_name: "module".to_string(),
                        attrs: ns.valeurs.clone(),
                    });
                    self.env.set_local(name, m);
                    return Ok(None);
                }
                // Copie de ses noms (tous, ou ceux de `de`).
                let copies: Vec<(String, Value)> = {
                    let valeurs = ns.valeurs.verrou();
                    match only {
                        None => valeurs.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                        Some(names) => names.iter().map(|n| {
                            valeurs.get(n).map(|v| (n.clone(), v.clone())).ok_or_else(|| FariError::at(
                                format!("'querre': '{}' introuvable dans '{}'.", n, ns.fichier), *line))
                        }).collect::<FariResult<_>>()?,
                    }
                };
                for (k, v) in copies {
                    self.env.set_local(&k, v);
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

    /// Module de `querre "nom"` : cherché à côté du fichier qui l'importe
    /// (en mode interactif : dans le dossier courant), exécuté une seule fois
    /// dans son propre environnement (il ne voit pas les variables de celui
    /// qui l'importe). Un import circulaire est une erreur.
    fn charger_module(&mut self, nom: &str, line: usize) -> FariResult<Arc<ModuleNs>> {
        let importeur = match &self.module_courant {
            Some(m) => Some(m.fichier.clone()),
            None => self.fichier_script.clone(),
        };
        let chemin = crate::paquet::chemin_depuis(importeur.as_deref(), nom);
        let embarque = crate::paquet::module(&chemin);
        let cle = if embarque.is_some() { std::path::PathBuf::from(&chemin) } else {
            std::fs::canonicalize(&chemin).unwrap_or_else(|_| std::path::PathBuf::from(&chemin))
        };
        if let Some(debut) = self.chargement.iter().position(|(c, _)| *c == cle) {
            let mut chaine: Vec<&str> = self.chargement[debut..].iter().map(|(_, n)| n.as_str()).collect();
            chaine.push(&chemin);
            return Err(FariError::at(crate::paquet::message_circulaire(&chaine), line));
        }
        if let Some(ns) = self.modules.get(&cle) {
            return Ok(ns.clone());
        }
        let source = match embarque {
            Some(s) => s.to_string(),
            None => std::fs::read_to_string(&chemin)
                .map_err(|_| FariError::at(format!("'querre': impossible de lire '{}'.", chemin), line))?,
        };
        // Erreur de syntaxe : citée dans le fichier du module, à sa ligne.
        let ast = crate::parser::parse(&source).map_err(|e| e.with_file_si_absent(&chemin))?;
        let ns = Arc::new(ModuleNs {
            valeurs: Arc::new(Mutex::new(IndexMap::new())),
            types: Mutex::new(HashMap::new()),
            fichier: chemin.clone(),
        });
        let mut env = Env::pour_module(ns.clone());
        std::mem::swap(&mut env.classes, &mut self.env.classes);
        std::mem::swap(&mut env.globals, &mut self.env.globals);
        let importeur_env = std::mem::replace(&mut self.env, env);
        let importeur_module = self.module_courant.replace(ns.clone());
        let retours = std::mem::take(&mut self.retours);
        self.chargement.push((cle.clone(), chemin.clone()));
        let r = self.exec_program(&ast);
        self.chargement.pop();
        self.retours = retours;
        self.module_courant = importeur_module;
        let mut env = std::mem::replace(&mut self.env, importeur_env);
        std::mem::swap(&mut env.classes, &mut self.env.classes);
        std::mem::swap(&mut env.globals, &mut self.env.globals);
        r.map_err(|e| e.with_file_si_absent(&chemin))?;
        self.modules.insert(cle, ns.clone());
        Ok(ns)
    }

    fn do_assign(&mut self, target: &AssignTarget, val: Value, line: usize) -> FariResult<()> {
        self.affecter(target, val, line, false)
    }

    /// Affecte `val` à la cible. `marquee` : la valeur peut contenir des
    /// listes marquées (créées par l'expression) ; dans une liste ou un
    /// dictionnaire typés, elles prennent leur type, sinon elles
    /// redeviennent sans type.
    fn affecter(&mut self, target: &AssignTarget, val: Value, line: usize, marquee: bool) -> FariResult<()> {
        match target {
            AssignTarget::Variable(name) => {
                if let Some(t) = self.env.type_de(name) {
                    self.verifier_type(Lieu::Variable { nom: name }, &t, &val)?;
                }
                self.env.set(name, val);
            }
            AssignTarget::Index { obj, index } => {
                let idx = self.eval_expr(index)?;
                // `obj` évalué donne le conteneur (List/Dict… partagé par Rc),
                // donc `index_set` mute la donnée partagée et la mutation
                // remonte jusqu'à la variable/attribut d'origine.
                let container = self.eval_expr(obj)?;
                let typee = match &container {
                    Value::List(l) => l.type_liste().is_some(),
                    Value::Dict(d) => d.type_dict().is_some(),
                    _ => false,
                };
                if marquee && !typee {
                    self.effacer(&val);
                }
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
                if marquee && !matches!(&container, Value::List(l) if l.type_liste().is_some()) {
                    repl.iter().for_each(|v| self.effacer(v));
                }
                match container {
                    Value::List(l) => {
                        // Liste typée : tout est vérifié avant de modifier (un
                        // refus laisse la liste intacte).
                        if let Some(t) = l.type_liste() {
                            crate::value::verifier_elements(t, &repl, Endroit::new(OuElement::Tranche, t)).map_err(|e| e.with_line(line))?;
                        }
                        let mut list = l.0.verrou();
                        // Bornes identiques à la lecture (base-1 positif, fin
                        // inclusive ; négatif standard).
                        let (si, ei) = fari_commun::tranche::bornes_affectation(
                            list.len(), sv.as_ref().and_then(|v| v.to_int()), ev.as_ref().and_then(|v| v.to_int()));
                        if st == 1 {
                            // Splice simple : le remplacement peut changer la taille.
                            let lo = si.min(list.len());
                            let hi = ei.min(list.len()).max(lo);
                            list.splice(lo..hi, repl);
                        } else {
                            // Tranche étendue : indices ciblés dans le même ordre
                            // que la lecture ; taille du remplacement imposée.
                            let indices = fari_commun::tranche::indices_affectation(list.len(), si, ei, st);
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
                        let (si, ei) = fari_commun::tranche::bornes_affectation(
                            new_chars.len(), sv.as_ref().and_then(|v| v.to_int()), ev.as_ref().and_then(|v| v.to_int()));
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
                            let indices = fari_commun::tranche::indices_affectation(new_chars.len(), si, ei, st);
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
                Ok(Value::List(FariList::nouvelle(vals?)))
            }

            Expr::Dict(pairs) => {
                let mut map = IndexMap::new();
                for (k, v) in pairs {
                    let key = self.eval_expr(k)?.to_display();
                    let val = self.eval_expr(v)?;
                    map.insert(key, val);
                }
                Ok(Value::Dict(FariDict::nouveau(map)))
            }

            Expr::BinOp { left, op, right } => {
                if matches!(op, BinOp::Add | BinOp::Mul) && crate::listes_typees::imbriquees_vues() {
                    return self.binop_entrante(expr, left, right);
                }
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
                let arg_vals = match self.listes_a_typer(args) {
                    true => self.args_types(Appele::Nom(name), args)?,
                    false => args.iter().map(|a| self.eval_expr(a)).collect::<FariResult<Vec<Value>>>()?,
                };
                self.call_function(name, arg_vals, *line)
            }

            Expr::CallExpr { callee, args, line } => {
                let callee_val = self.eval_expr(callee)?;
                let arg_vals = match self.listes_a_typer(args) {
                    true => self.args_types(Appele::Valeur(&callee_val), args)?,
                    false => args.iter().map(|a| self.eval_expr(a)).collect::<FariResult<Vec<Value>>>()?,
                };
                self.call_value(callee_val, arg_vals, *line)
            }

            Expr::New { class, args, line } => {
                let arg_vals = match self.listes_a_typer(args) {
                    true => self.args_types(Appele::Classe(class), args)?,
                    false => args.iter().map(|a| self.eval_expr(a)).collect::<FariResult<Vec<Value>>>()?,
                };
                self.instantiate(class, arg_vals, *line)
            }

            Expr::MethodCall { obj, method, args, line } => {
                let obj_val = self.eval_expr(obj)?;
                if let Some(i) = Self::argument_entrant(&obj_val, method) {
                    let mut arg_vals = Vec::with_capacity(args.len());
                    for (j, a) in args.iter().enumerate() {
                        arg_vals.push(if j == i { self.eval_entrant(a)? } else { self.eval_expr(a)? });
                    }
                    return self.call_method(obj_val, method, arg_vals, *line);
                }
                let arg_vals = match self.listes_a_typer(args) {
                    true => self.args_types(Appele::Methode(&obj_val, method), args)?,
                    false => args.iter().map(|a| self.eval_expr(a)).collect::<FariResult<Vec<Value>>>()?,
                };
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
                        Ok(Value::List(FariList::typee(result, l.type_liste())))
                    }
                    Value::Str(s) => {
                        let chars: Vec<char> = s.chars().collect();
                        Ok(Value::Str(bornes(chars.len()).into_iter().map(|i| chars[i]).collect()))
                    }
                    Value::Bytes(b) => Ok(Value::Bytes(bornes(b.len()).into_iter().map(|i| b[i]).collect())),
                    _ => Err(FariError::new(format!("'{}' ne supporte pas le slicing [..].", o.type_name()))),
                }
            }

            Expr::ListComp { expr, var, iter, cond } => self.comprehension(expr, var, iter, cond.as_deref(), false),

            Expr::DictComp { key, val, var, iter, cond } => {
                self.comprehension_dict(key, val, var, iter, cond.as_deref(), false).map(|(map, _)| Value::Dict(FariDict::nouveau(map)))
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
                    module: self.module_courant.as_ref().map(Arc::downgrade),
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

    /// `[expr pour var dans iter si cond]`. `marquer` : la liste va à une
    /// place qui peut être typée (voir [`Interpreter::eval_marque`]) ; ses
    /// éléments aussi.
    fn comprehension(&mut self, expr: &Expr, var: &str, iter: &Expr, cond: Option<&Expr>, marquer: bool) -> FariResult<Value> {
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
                Ok(true) if marquer => self.eval_marque(expr).map(Some),
                Ok(true) => self.eval_expr(expr).map(Some),
                Ok(false) => Ok(None),
                Err(e) => Err(e),
            };
            self.env.pop();
            if let Some(v) = r? { result.push(v); }
        }
        Ok(Value::List(FariList::nouvelle(result)))
    }

    /// `{cle: val pour var dans iter si cond}`. `marquer` : les listes que
    /// ses valeurs créent vont dans un dictionnaire typé (voir
    /// [`Interpreter::paires_marquees`]). Rend aussi la première clé qui
    /// n'est pas un texte.
    fn comprehension_dict(&mut self, key: &Expr, val: &Expr, var: &str, iter: &Expr, cond: Option<&Expr>, marquer: bool) -> FariResult<(IndexMap<String, Value>, CleRefusee)> {
        let iterable = self.eval_expr(iter)?;
        let items = self.elements_iterables(iterable, 0)?;
        let mut map = IndexMap::new();
        let mut refusee = None;
        for item in items {
            self.env.push();
            self.env.set_local(var, item);
            let keep = match cond {
                Some(c) => self.eval_expr(c).and_then(|v| Self::verite(&v)),
                None => Ok(true),
            };
            let r = match keep {
                Ok(true) if marquer => self.paire_marquee(key, val, &mut refusee).map(Some),
                Ok(true) => match self.eval_expr(key).map(|v| v.to_display()) {
                    Ok(k) => self.eval_expr(val).map(|v| Some((k, v))),
                    Err(e) => Err(e),
                },
                Ok(false) => Ok(None),
                Err(e) => Err(e),
            };
            self.env.pop();
            if let Some((k, v)) = r? { map.insert(k, v); }
        }
        Ok((map, refusee))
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
        self.appliquer_binop(op, l, r)
    }

    /// Opération binaire (hors `et` et `ou`) entre deux valeurs calculées.
    fn appliquer_binop(&mut self, op: &BinOp, l: Value, r: Value) -> FariResult<Value> {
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
                    // Le code du programme reçoit la valeur : elle n'est plus
                    // marquée (voir `eval_marque`).
                    self.effacer(&r);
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
                match TypeConteneur::de_annotation(expected) {
                    Some(TypeConteneur::Liste(t)) => return matches!(val, Value::List(l) if l.type_liste() == Some(t)),
                    Some(TypeConteneur::Dict(t)) => return matches!(val, Value::Dict(d) if d.type_dict() == Some(t)),
                    None => {}
                }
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
        Err(FariError::new(messages::mauvais_type(lieu, attendu, &val.annotation(), &val.to_display())))
    }

    /// Évalue `expr` là où le programme attend une `liste[T]` ou un
    /// `dict[texte, V]` (variable, argument, valeur par défaut ou résultat
    /// annotés) : ce qu'elle crée, à chaque niveau, y arrive et prend son
    /// type, chaque élément vérifié (voir `crate::listes_typees`) ; un
    /// conteneur qui existe déjà reste tel quel (l'annotation est vérifiée
    /// ensuite).
    fn eval_attendu(&mut self, expr: &Expr, t: TypeConteneur, lieu: Lieu) -> FariResult<Value> {
        let t = match t {
            TypeConteneur::Liste(t) => t,
            TypeConteneur::Dict(t) => return self.eval_dict_attendu(expr, t, lieu),
        };
        let v = self.eval_marque(expr)?;
        if let Value::List(l) = &v {
            if l.marquee() {
                crate::value::naitre(l, t, Endroit::new(OuElement::Lieu(lieu), t), &Chemin::Racine)?;
            }
        }
        Ok(v)
    }

    /// Comme [`Interpreter::eval_attendu`], là où un `dict[texte, V]` est
    /// attendu.
    fn eval_dict_attendu(&mut self, expr: &Expr, t: TypeDict, lieu: Lieu) -> FariResult<Value> {
        if let Expr::Ternary { cond, then_val, else_val } = expr {
            let c = self.eval_expr(cond)?;
            let branche = if Self::verite(&c)? { then_val } else { else_val };
            return self.eval_dict_attendu(branche, t, lieu);
        }
        let ou = OuElement::Lieu(lieu);
        if let Some((paires, cle_refusee)) = self.paires_marquees(expr)? {
            return crate::value::dict_neuf(paires, cle_refusee, t, ou).map(Value::Dict);
        }
        let cree = crate::listes_typees::cree_un_dict(expr, &|n| self.predefinie(n));
        let v = self.eval_expr(expr)?;
        if let (true, Value::Dict(d)) = (cree, &v) {
            if matches!(expr, Expr::Call { name, args, .. } if crate::listes_typees::copie_profonde(name, args)) {
                crate::value::marquer_copie_dict(d);
            }
            d.naitre(t, ou)?;
        }
        Ok(v)
    }

    /// Paires d'un littéral ou d'une compréhension de dictionnaire (`None` :
    /// `expr` est autre chose, pas évaluée), dont les listes créées par les
    /// valeurs sont marquées : elles vont dans un dictionnaire typé. Avec
    /// elles, la première clé qui n'est pas un texte.
    fn paires_marquees(&mut self, expr: &Expr) -> FariResult<Option<(IndexMap<String, Value>, CleRefusee)>> {
        match expr {
            Expr::Dict(pairs) => {
                let mut map = IndexMap::with_capacity(pairs.len());
                let mut refusee = None;
                for (k, v) in pairs {
                    let (k, v) = self.paire_marquee(k, v, &mut refusee)?;
                    map.insert(k, v);
                }
                Ok(Some((map, refusee)))
            }
            Expr::DictComp { key, val, var, iter, cond } => self.comprehension_dict(key, val, var, iter, cond.as_deref(), true).map(Some),
            _ => Ok(None),
        }
    }

    /// Une paire de [`Interpreter::paires_marquees`].
    fn paire_marquee(&mut self, cle: &Expr, val: &Expr, refusee: &mut CleRefusee) -> FariResult<(String, Value)> {
        let k = self.eval_expr(cle)?;
        let texte = k.to_display();
        if refusee.is_none() && !matches!(k, Value::Str(_)) {
            *refusee = Some((k.annotation(), texte.clone()));
        }
        Ok((texte, self.eval_marque(val)?))
    }

    /// Évalue l'argument d'une méthode qui entre dans un conteneur typé
    /// (voir [`Interpreter::argument_entrant`]). Pour `d.mettre_a_jour({…})`,
    /// ce sont les listes du dictionnaire donné qui sont marquées : la
    /// méthode les vérifie toutes, puis elles entrent dans `d`.
    fn eval_entrant(&mut self, expr: &Expr) -> FariResult<Value> {
        if let Expr::Ternary { cond, then_val, else_val } = expr {
            let c = self.eval_expr(cond)?;
            let branche = if Self::verite(&c)? { then_val } else { else_val };
            return self.eval_entrant(branche);
        }
        if let Some((paires, _)) = self.paires_marquees(expr)? {
            return Ok(Value::Dict(FariDict::nouveau(paires)));
        }
        let v = self.eval_marque(expr)?;
        if let Value::Dict(d) = &v {
            if matches!(expr, Expr::Call { name, args, .. } if crate::listes_typees::copie_profonde(name, args) && self.predefinie(name)) {
                crate::value::marquer_copie_dict(d);
            }
        }
        Ok(v)
    }

    /// Évalue une expression dont la valeur va à une place qui peut être
    /// typée : chaque liste qu'elle crée (littéral, compréhension, `+`, `*`,
    /// tranche, méthode ou prédéfinie créatrice), à chaque niveau, est
    /// marquée si rien d'autre ne la tient ; elle prendra le type de sa
    /// place en y arrivant (ou redeviendra sans type). `copie_profonde(u)`
    /// marque toutes les listes de sa copie.
    fn eval_marque(&mut self, expr: &Expr) -> FariResult<Value> {
        let v = match expr {
            Expr::Ternary { cond, then_val, else_val } => {
                let c = self.eval_expr(cond)?;
                let branche = if Self::verite(&c)? { then_val } else { else_val };
                return self.eval_marque(branche);
            }
            Expr::BinOp { left, op: op @ (BinOp::Add | BinOp::Mul), right } => {
                let l = self.eval_marque(left)?;
                let r = self.eval_marque(right)?;
                self.appliquer_binop(op, l, r)?
            }
            Expr::List(elems) => {
                let vals: FariResult<Vec<Value>> = elems.iter().map(|e| self.eval_marque(e)).collect();
                Value::List(FariList::nouvelle(vals?))
            }
            Expr::ListComp { expr: e, var, iter, cond } => self.comprehension(e, var, iter, cond.as_deref(), true)?,
            Expr::Call { name, args, .. } if crate::listes_typees::copie_profonde(name, args) && self.predefinie(name) => {
                let v = self.eval_expr(expr)?;
                if let Value::List(l) = &v {
                    crate::value::marquer_copie(l);
                }
                return Ok(v);
            }
            Expr::Call { name, .. } if crate::listes_typees::fonction_creatrice(name) && self.predefinie(name) => self.eval_expr(expr)?,
            Expr::MethodCall { method, .. } if crate::listes_typees::methode_creatrice(method) => self.eval_expr(expr)?,
            Expr::Slice { .. } => self.eval_expr(expr)?,
            _ => return self.eval_expr(expr),
        };
        if let Value::List(l) = &v {
            l.marquer();
        }
        Ok(v)
    }

    /// `a + b`, `a * b` hors d'une place typée, dans un programme qui écrit
    /// une liste imbriquée : si un opérande crée des listes, elles sont
    /// marquées, et naissent du type de l'autre opérande s'il est une liste
    /// typée (`m + [[3]]`, comme `m.ajouter([3])`) ; celles qui restent
    /// marquées redeviennent sans type.
    #[cold]
    #[inline(never)]
    fn binop_entrante(&mut self, expr: &Expr, left: &Expr, right: &Expr) -> FariResult<Value> {
        let predefinie = |n: &str| self.predefinie(n);
        if !crate::listes_typees::cree_une_liste(left, &predefinie) && !crate::listes_typees::cree_une_liste(right, &predefinie) {
            let Expr::BinOp { op, .. } = expr else { unreachable!() };
            return self.eval_binop(left, op, right);
        }
        let v = self.eval_marque(expr)?;
        self.effacer(&v);
        Ok(v)
    }

    /// Une valeur partie à une place sans type : ses listes marquées
    /// redeviennent sans type (sauf pour éprouver le contrôle des marques,
    /// voir `crate::listes_typees::controle`).
    fn effacer(&self, v: &Value) {
        if !crate::listes_typees::controle_oubli() {
            crate::value::effacer(v);
        }
    }

    /// Numéro de l'argument d'un appel de méthode qui entre dans une liste
    /// typée imbriquée (`m.ajouter(…)`, `m.inserer(i, …)`, `m.etendre(…)`)
    /// ou dans un dictionnaire typé de listes (`d.definir(cle, …)`,
    /// `d.mettre_a_jour(…)`) : les listes qu'il crée y prennent leur type.
    #[inline]
    fn argument_entrant(obj: &Value, method: &str) -> Option<usize> {
        if !crate::listes_typees::imbriquees_vues() {
            return None;
        }
        match obj {
            Value::List(l) if l.type_liste().is_some_and(|t| t.profondeur() > 1) => match method {
                "ajouter" | "append" | "etendre" | "extend" => Some(0),
                "inserer" | "insert" => Some(1),
                _ => None,
            },
            Value::Dict(d) if d.type_dict().is_some_and(|t| t.valeurs().profondeur() > 1) => {
                crate::listes_typees::argument_entrant_dict(method)
            }
            _ => None,
        }
    }

    /// `nom(…)` appelle-t-il la fonction prédéfinie (et non une fonction du
    /// programme) ?
    fn predefinie(&self, nom: &str) -> bool {
        !matches!(self.env.get(nom), Some(Value::Func(_) | Value::Instance(_)))
    }

    /// Faut-il chercher les types des paramètres de la fonction appelée ?
    /// Seulement si le programme écrit `liste[T]` ou `dict[texte, V]` et
    /// qu'un argument crée une liste ou un dictionnaire. Sans conteneur typé,
    /// une seule lecture : le reste est hors ligne, pour que le chemin des
    /// appels reste celui d'avant.
    #[inline(always)]
    fn listes_a_typer(&self, args: &[Expr]) -> bool {
        crate::listes_typees::vues() && self.un_argument_cree_un_conteneur(args)
    }

    #[inline(never)]
    fn un_argument_cree_un_conteneur(&self, args: &[Expr]) -> bool {
        args.iter().any(|a| crate::listes_typees::cree_un_conteneur(a, &|n| self.predefinie(n)))
    }

    /// Arguments d'un appel dont un argument crée une liste ou un
    /// dictionnaire, dans un programme qui écrit un conteneur typé : la
    /// fonction appelée est cherchée avant les arguments, seulement pour le
    /// type de ses paramètres (ce qu'un argument d'un paramètre `liste[T]` ou
    /// `dict[texte, V]` crée naît typé) ; l'appel la cherche de nouveau après
    /// les arguments, comme toujours.
    #[cold]
    #[inline(never)]
    fn args_types(&mut self, appele: Appele, args: &[Expr]) -> FariResult<Vec<Value>> {
        let cible: Option<(Arc<FariFunc>, bool)> = match appele {
            Appele::Nom(name) => match self.env.get(name) {
                Some(Value::Func(f)) => Some((f, false)),
                Some(Value::Instance(inst)) => self.find_method(&inst.class_name, "__appel__").map(|f| (Arc::new(f), true)),
                _ => None,
            },
            Appele::Valeur(Value::Func(f)) => Some((f.clone(), false)),
            Appele::Valeur(Value::Instance(inst)) => self.find_method(&inst.class_name, "__appel__").map(|f| (Arc::new(f), true)),
            Appele::Valeur(_) => None,
            Appele::Classe(class) => ["__init__", "creer"].iter().find_map(|n| self.find_method(class, n)).map(|f| (Arc::new(f), true)),
            Appele::Methode(Value::Instance(inst), method) => self.find_method(&inst.class_name, method).map(|f| (Arc::new(f), true)),
            Appele::Methode(..) => None,
        };
        let Some((f, methode)) = cible else {
            return args.iter().map(|a| self.eval_expr(a)).collect();
        };
        let params: Vec<usize> = (0..f.params.len()).filter(|&j| !(methode && f.params[j] == "soi")).collect();
        let mut vals = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let attendu = params.get(i).and_then(|&j| {
                Some((j, TypeConteneur::de_annotation(f.param_types.get(j)?.as_deref()?)?))
            });
            vals.push(match attendu {
                Some((j, t)) => self.eval_attendu(a, t, Lieu::Parametre { fonction: &f.name, parametre: &f.params[j] })?,
                None => self.eval_expr(a)?,
            });
        }
        Ok(vals)
    }

    /// Valeur par défaut du paramètre numéro `i`, calculée dans le cadre de
    /// la fonction appelée, et vérifiée comme un argument si le paramètre
    /// est annoté (erreur à la ligne de l'appel).
    fn valeur_par_defaut(&mut self, func: &FariFunc, i: usize, expr: &Expr, line: usize) -> FariResult<Value> {
        let v = match func.param_types.get(i).and_then(|t| t.as_deref()).and_then(TypeConteneur::de_annotation) {
            Some(t) => {
                let lieu = Lieu::Defaut { fonction: &func.name, parametre: &func.params[i] };
                self.eval_attendu(expr, t, lieu).map_err(|e| e.with_line(line))?
            }
            None => self.eval_expr(expr)?,
        };
        if let Some(Some(t)) = func.param_types.get(i) {
            let lieu = Lieu::Defaut { fonction: &func.name, parametre: &func.params[i] };
            self.verifier_type(lieu, t, &v).map_err(|e| e.with_line(line))?;
        }
        Ok(v)
    }

    /// Valeur par défaut du paramètre d'une méthode. Annoté `liste[T]` ou
    /// `dict[texte, V]`, elle y naît typée et elle est vérifiée, comme pour
    /// une fonction ; les autres annotations ne la vérifient pas.
    fn defaut_de_methode(&mut self, fonction: &str, parametre: &str, annotation: Option<&str>, expr: &Expr, line: usize) -> FariResult<Value> {
        let Some((a, t)) = annotation.and_then(|a| Some((a, TypeConteneur::de_annotation(a)?))) else {
            return self.eval_expr(expr);
        };
        let lieu = Lieu::Defaut { fonction, parametre };
        let v = self.eval_attendu(expr, t, lieu).map_err(|e| e.with_line(line))?;
        self.verifier_type(lieu, a, &v).map_err(|e| e.with_line(line))?;
        Ok(v)
    }

    /// Lie un paramètre dans le cadre de la fonction ; typé s'il est annoté
    /// d'un type statique (`entier`, `reel`, `bool`, `texte`).
    fn lier_parametre(&mut self, param: &str, t: Option<&str>, val: Value) {
        self.env.set_local(param, val);
        if let Some(t) = t.filter(|t| garde_son_type(t)) {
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
        // Fonction d'un module : sous son cadre, celui de son module (ses noms,
        // y compris ceux définis après elle : récursion mutuelle…).
        let module = func.module.as_ref().and_then(std::sync::Weak::upgrade);
        let dans_module = module.is_some();
        if let Some(ns) = &module {
            self.env.push_module(ns.clone());
        }
        let appelant = std::mem::replace(&mut self.module_courant, module);
        self.env.push_fn();
        let result = self.appel_dans_cadre(func, args, line);
        self.env.pop_fn();
        self.module_courant = appelant;
        if dans_module {
            self.env.pop();
        }
        result
    }

    /// Lie les variables capturées et les paramètres de `func` dans le cadre
    /// ouvert, puis exécute son corps.
    fn appel_dans_cadre(&mut self, func: &Arc<FariFunc>, args: Vec<Value>, line: usize) -> FariResult<Value> {
        // Restore captured closure environment (free variables)
        for (k, v) in &func.captured {
            self.env.set_local(k, v.clone());
        }

        // Bind parameters (override any captured vars with same name)
        for (i, param) in func.params.iter().enumerate() {
            let val = if i < args.len() {
                let v = args[i].clone();
                if let Some(Some(t)) = func.param_types.get(i) {
                    self.check_arg_type(&func.name, param, t, &v, line)?;
                }
                v
            } else if let Some(default_expr) = func.defaults.get(param) {
                let expr = default_expr.clone();
                self.valeur_par_defaut(func, i, &expr, line)?
            } else {
                return Err(Self::err_at(
                    format!("'{}' : paramètre '{}' manquant (attendu {}, reçu {}).",
                        func.name, param, func.params.len(), args.len()), line
                ));
            };
            let t = func.param_types.get(i).and_then(|t| t.as_deref());
            self.lier_parametre(param, t, val);
        }

        self.executer_corps(func)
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
        let fichier_script = self.fichier_script.clone();
        let modules = self.modules.clone();
        // Hasard du fil : tiré du générateur du parent (reproductible après
        // `aleatoire_graine`).
        let graine = crate::hasard::avec(|h| h.suivant());
        let handle = std::thread::spawn(move || {
            crate::hasard::semer(graine);
            let mut sub = Interpreter::new();
            sub.shell.arguments = arguments;
            sub.fichier_script = fichier_script;
            sub.modules = modules;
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
                        match self.defaut_de_methode(&func.name, param, ptype.as_deref(), &expr, line) {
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
                // Une fonction de module voit son module (voir `call_user_func`).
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
                        ret_type: m.ret_type.clone(), module: None,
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

    /// Éléments parcourus par `por cadhuna` ou une compréhension. `line` :
    /// celle de l'erreur ; 0 (compréhension) : celle de l'instruction.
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
            Value::Musique(ref m) => crate::musique::valeur::parcourir(m).map_err(|e| e.with_line(line)),
            Value::Science(ref s) => crate::science::parcourir(s).map_err(|e| e.with_line(line)),
            Value::Instance(ref inst) => {
                let class_name = inst.class_name.clone();
                if self.find_method(&class_name, "__iter__").is_some() {
                    let result = self.call_instance_method(val, "__iter__", vec![], line)?;
                    self.elements_iterables(result, line)
                } else {
                    Err(FariError::new(
                        format!("'{}' n'est pas itérable (manque __iter__).", inst.class_name)
                    ).with_line(line))
                }
            }
            _ => Err(FariError::new(format!("'{}' n'est pas itérable.", val.type_name())).with_line(line)),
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

/// Positions (à partir de 0) prises par la tranche `[debut..fin]` (voir
/// `fari_commun::tranche`, commun avec les programmes compilés).
fn indices_tranche(len: usize, debut: Option<i64>, fin: Option<i64>, pas: i64) -> Vec<usize> {
    fari_commun::tranche::indices(len, debut, fin, pas)
}
