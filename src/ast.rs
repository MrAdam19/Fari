/// Nœuds de l'AST Fari

#[derive(Debug, Clone)]
pub enum Stmt {
    Print { expr: Expr, line: usize },
    /// `quet x <- v`, `quet x`, ou `quet x: type <- v` (variable typée : sa
    /// valeur est vérifiée à chaque affectation, voir `typage`).
    VarDecl { name: String, type_ann: Option<String>, value: Option<Expr>, line: usize },
    Assign { target: AssignTarget, value: Expr, line: usize },
    If { branches: Vec<(Expr, Vec<Stmt>)>, else_body: Option<Vec<Stmt>>, line: usize },
    While { cond: Expr, body: Vec<Stmt>, line: usize },
    ForEach { vars: Vec<String>, iter_expr: Expr, body: Vec<Stmt>, line: usize },
    /// `typee` : `de i: entier <- …`, la variable est un entier typé.
    ForRange { var: String, typee: bool, start: Expr, end: Expr, step: Option<Expr>, body: Vec<Stmt>, line: usize },
    /// `savir nom(params) [rend type]:` — `ret_type` : type du résultat,
    /// vérifié à chaque `rendre` (et à la fin du corps).
    FuncDef { name: String, params: Vec<Param>, ret_type: Option<String>, body: Vec<Stmt>, line: usize },
    ClassDef { name: String, methods: Vec<MethodDef>, line: usize },
    Return { value: Option<Expr>, line: usize },
    Break { line: usize },
    Continue { line: usize },
    Try { body: Vec<Stmt>, handlers: Vec<CatchHandler>, finally_body: Option<Vec<Stmt>>, line: usize },
    /// `querre "mod"` (plat), `querre "mod" comme M` (espace de noms `alias`),
    /// `querre a, b de "mod"` (import sélectif `only`).
    Import { module: String, alias: Option<String>, only: Option<Vec<String>>, line: usize },
    Unpack { names: Vec<String>, value: Expr, line: usize },
    Raise { expr: Expr, line: usize },
    Global { names: Vec<String>, line: usize },
    Expr { expr: Expr, line: usize },
    /// `$ commande` : ligne de commande du shell, analysée à l'exécution (les
    /// alias peuvent changer entre-temps).
    Shell { cmd: String, line: usize },
}

impl Stmt {
    /// Numéro de ligne source associé à cette instruction.
    pub fn line(&self) -> usize {
        match self {
            Stmt::Print { line, .. }
            | Stmt::VarDecl { line, .. }
            | Stmt::Assign { line, .. }
            | Stmt::If { line, .. }
            | Stmt::While { line, .. }
            | Stmt::ForEach { line, .. }
            | Stmt::ForRange { line, .. }
            | Stmt::FuncDef { line, .. }
            | Stmt::ClassDef { line, .. }
            | Stmt::Return { line, .. }
            | Stmt::Break { line, .. }
            | Stmt::Continue { line, .. }
            | Stmt::Try { line, .. }
            | Stmt::Import { line, .. }
            | Stmt::Unpack { line, .. }
            | Stmt::Raise { line, .. }
            | Stmt::Global { line, .. }
            | Stmt::Expr { line, .. }
            | Stmt::Shell { line, .. } => *line,
        }
    }
}

#[derive(Debug, Clone)]
pub enum AssignTarget {
    Variable(String),
    /// `obj[index] <- val` — `obj` est une expression quelconque (variable,
    /// accès d'attribut, indexation imbriquée…), évaluée pour obtenir le
    /// conteneur (partagé par Rc) à muter.
    Index { obj: Expr, index: Expr },
    /// `obj.attr <- val` — `obj` est une expression quelconque évaluée pour
    /// obtenir l'instance à muter.
    Attribute { obj: Expr, attr: String },
    /// `obj[start..end] <- val` (avec `pas` optionnel) — remplace la tranche par
    /// les éléments de `val` (itérable). Bornes en base-1 comme la lecture ; pas
    /// == 1 → splice (longueur libre), pas ≠ 1 → remplacement 1-à-1 (longueurs
    /// égales exigées). `obj` doit s'évaluer en liste mutable.
    Slice { obj: Expr, start: Option<Expr>, end: Option<Expr>, step: Option<Expr> },
}

#[derive(Debug, Clone)]
pub struct MethodDef {
    pub name: String,
    pub params: Vec<Param>,
    pub ret_type: Option<String>,
    pub body: Vec<Stmt>,
}

/// Paramètre de fonction/méthode/lambda : `nom`, `nom: type`, `nom = défaut`
/// ou `nom: type = défaut`. Le type est un nom (« entier », « texte », un nom
/// d'archet…) résolu et vérifié à l'appel, pas au parsing (permet les classes
/// définies plus loin dans le fichier).
#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub type_ann: Option<String>,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct CatchHandler {
    pub err_var: Option<String>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// Nombre exact hors de `i64` ou fraction écrite `½` : « n » ou « n/d ».
    Exact(String),
    Str(String),
    Ident(String),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    BinOp { left: Box<Expr>, op: BinOp, right: Box<Expr> },
    UnaryOp { op: UnOp, expr: Box<Expr> },
    Call { name: String, args: Vec<Expr>, line: usize },
    /// Appel sur une expression appelable (lambda, valeur de retour, etc.) : `f(a)(b)`
    CallExpr { callee: Box<Expr>, args: Vec<Expr>, line: usize },
    New { class: String, args: Vec<Expr>, line: usize },
    MethodCall { obj: Box<Expr>, method: String, args: Vec<Expr>, line: usize },
    Index { obj: Box<Expr>, index: Box<Expr> },
    Attr { obj: Box<Expr>, attr: String },
    /// `ret_type` (`savir(x) rend entier:`) en boîte fine (8 octets ; `Box<str>`
    /// en ferait 16) : `Expr` reste à 64 octets, ce que paie chaque cadre du
    /// parseur récursif (test `taille_des_expressions`).
    Lambda { params: Vec<Param>, ret_type: Option<Box<String>>, body: Vec<Stmt> },
    Ternary { cond: Box<Expr>, then_val: Box<Expr>, else_val: Box<Expr> },
    Slice { obj: Box<Expr>, start: Option<Box<Expr>>, end: Option<Box<Expr>>, step: Option<Box<Expr>> },
    ListComp { expr: Box<Expr>, var: String, iter: Box<Expr>, cond: Option<Box<Expr>> },
    DictComp { key: Box<Expr>, val: Box<Expr>, var: String, iter: Box<Expr>, cond: Option<Box<Expr>> },
    /// `$(commande)` : sortie standard de la commande.
    Capture { cmd: String, line: usize },
    /// `"{x:.2f}"` : valeur mise en forme (mêmes formats que `formater`).
    Format { expr: Box<Expr>, spec: String },
    /// Opération entre entiers typés (`+ - * // % **`) : sur 64 bits, un
    /// dépassement est une erreur. Placée par `typage::annoter`, jamais écrite
    /// par le parseur.
    EntierBin { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    /// `-x` sur un entier typé (même règle).
    EntierNeg(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinOp {
    Add, Sub, Mul, Div, FloorDiv, Mod, Pow,
    Eq, Ne, Lt, Gt, Le, Ge,
    And, Or,
    In, NotIn,
    /// `×` : produit vectoriel de deux vecteurs de dimension 3, produit sinon.
    Croix,
}

#[derive(Debug, Clone)]
pub enum UnOp {
    Neg,
    Not,
}

#[cfg(test)]
mod tests {
    /// Le parseur des expressions est récursif : chaque octet de `Expr` se
    /// paie dans tous ses cadres de pile (« entrées énormes » des tests).
    #[test]
    fn taille_des_expressions() {
        assert!(std::mem::size_of::<super::Expr>() <= 64, "Expr fait {} octets", std::mem::size_of::<super::Expr>());
    }
}
