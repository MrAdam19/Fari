//! Parser d'expressions : jetons du lexer → `Expr`. Les instructions sont dans
//! `parser.rs`, sur la même structure `Parser`.
//!
//! Descente récursive, opérateurs binaires par priorité. Du plus faible au plus
//! fort :
//!
//! | Niveau       | Opérateurs                                 | Associativité |
//! |--------------|--------------------------------------------|---------------|
//! | ternaire     | `a si c autrement b`                       | droite        |
//! | `ou`         |                                            | gauche        |
//! | `et`         |                                            | gauche        |
//! | `non`        |                                            | préfixe       |
//! | comparaisons | `=` `==` `!=` `<` `<=` `>` `>=` `in` `non in` | aucune     |
//! | conversion   | `v en km/h`                                | gauche        |
//! | `+`          |                                            | gauche        |
//! | `-`          |                                            | gauche        |
//! | `±`          | `9.81 ± 0.02` (aussi `+/-`)                | gauche        |
//! | `* / // % ×` |                                            | gauche        |
//! | `-x`         |                                            | préfixe       |
//! | produit implicite | `2x`, `3(x + 1)`, `(a + b)(a - b)`    | gauche        |
//! | `**` `^` `²` `√` |                                        | droite        |
//! | postfixes    | `f(x)` `t[i]` `t[a..b pas c]` `o.m(x)` `o.a` `n!` `Aᵀ` `30°` | gauche |
//!
//! Le produit implicite (sans espace) lie plus fort que `/` : `1/2x` = 1/(2x).
//!
//! Une unité suit un nombre, séparée par une espace : `30 km/h`, `9.81 m/s²`,
//! `-5 °C` (aussi `20°C`). Ses jetons sont collés ; la plus longue suite qui
//! forme une unité connue est prise (`10 m/s*2` vaut (10 m/s)·2). Un nom
//! seul après un nombre n'avait pas de sens : rien d'existant ne change.
//!
//! `-` est volontairement plus fort que `+` : `"reste : " + n - 1` vaut
//! `"reste : " + (n - 1)`, ce sur quoi des programmes Fari reposent.

use crate::ast::*;
use crate::error::{FariError, FariResult};
use crate::lexer::{lex_fragment, StrLit, StrPart, Tok, Token};
use crate::parser::Parser;

/// Imbrication maximale à l'analyse : borne la pile d'appels du parser.
pub(crate) const MAX_DEPTH: u32 = 80;

/// Hauteur maximale de l'arbre produit : borne la pile de l'évaluation et de
/// la désallocation, y compris pour les longues chaînes `a + a + a…` ou
/// `a.b.c…`, construites sans récursion.
const MAX_HEIGHT: u32 = 250;

/// Au-delà, les morceaux d'une chaîne interpolée sont regroupés par paquets
/// pour que la hauteur de l'arbre ne croisse pas avec leur nombre.
const INTERP_CHUNK: usize = 64;

const OR: u8 = 1;
const AND: u8 = 2;
const NOT: u8 = 3;
const CMP: u8 = 4;
const EN: u8 = 5;
const ADD: u8 = 6;
const SUB: u8 = 7;
const PM: u8 = 8;
const MUL: u8 = 9;

/// Expression et hauteur de son arbre.
pub(crate) type Node = (Expr, u32);

/// Opérateur en attente de son opérande droit.
struct Pending {
    prec: u8,
    kind: PendingKind,
}

enum PendingKind {
    Not,
    Binary(BinOp, Node),
    /// Opérateur écrit comme un appel interne (`a ± b` → `#mesure(a, b)`).
    Call(&'static str, Node),
}

/// Opérateur binaire : un `BinOp`, ou un appel interne.
enum Op {
    Bin(BinOp),
    Call(&'static str),
}

/// Analyse `src` comme une expression complète. Une source vide vaut `nul`.
pub(crate) fn parse(src: &str, line: usize, depth: u32) -> FariResult<Expr> {
    let toks = lex_fragment(src);
    Ok(Parser::new(src, &toks, line, depth).full()?.0)
}

impl<'t> Parser<'t> {
    // ─── Navigation ────────────────────────────────────────────────────────

    pub(crate) fn at(&self, offset: usize) -> &'t Token {
        &self.toks[(self.pos + offset).min(self.toks.len() - 1)]
    }

    pub(crate) fn peek(&self) -> &'t Tok { &self.at(0).kind }

    pub(crate) fn is_word(&self, w: &str) -> bool { self.at(0).is_word(w) }

    pub(crate) fn eat(&mut self, kind: &Tok) -> bool {
        let hit = self.peek() == kind;
        if hit { self.pos += 1; }
        hit
    }

    fn expect(&mut self, kind: &Tok) -> FariResult<()> {
        if self.eat(kind) { Ok(()) } else { Err(self.unexpected()) }
    }

    /// Fin de la ligne logique.
    pub(crate) fn at_line_end(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Eof)
    }

    /// Fin d'un élément de liste : rien à lire ici.
    fn at_item_end(&self) -> bool {
        matches!(self.peek(),
            Tok::Newline | Tok::Eof | Tok::Comma | Tok::Colon | Tok::Arrow | Tok::RParen | Tok::RBracket | Tok::RBrace)
    }

    // ─── Erreurs et bornes ─────────────────────────────────────────────────

    pub(crate) fn err(&self, msg: impl Into<String>) -> FariError {
        FariError::at(msg, self.line)
    }

    pub(crate) fn unexpected(&self) -> FariError {
        let tok = self.at(0);
        let mut msg = format!("Expression non reconnue : '{}'", self.current_line());
        match &tok.kind {
            Tok::Newline | Tok::Eof => msg.push_str(" — fin inattendue"),
            Tok::BadNumber(n) => msg = format!("Nombre invalide : '{n}'"),
            Tok::Str(s) if !s.terminated && s.triple => msg = format!("Texte {q}{q}{q} non fermé : il manque les trois guillemets {q}{q}{q} qui le terminent", q = s.quote),
            Tok::Str(s) if !s.terminated => msg = format!("Chaîne non fermée : {}", tok.text(self.src)),
            Tok::Arrow => msg.push_str(" — « <- » affecte ; pour comparer à un négatif, écrire « x < -5 »"),
            _ => msg.push_str(&format!(" — « {} » inattendu", tok.text(self.src))),
        }
        // `"il dit "oui""`, `'l'eau'` : guillemet non échappé dans un texte.
        if let Some(Token { kind: Tok::Str(prev), .. }) = self.pos.checked_sub(1).map(|p| &self.toks[p]) {
            if tok.ends_value() {
                msg.push_str(&format!(" (guillemet dans un texte ? écrire \\{})", prev.quote));
            }
        }
        self.err(msg)
    }

    /// Texte de la ligne logique en cours, pour les messages (abrégé).
    fn current_line(&self) -> String {
        let pos = self.pos.min(self.toks.len() - 1);
        let is_end = |t: &Token| matches!(t.kind, Tok::Newline | Tok::Eof);
        let from = self.toks[..pos].iter().rposition(is_end).map_or(0, |i| i + 1);
        let to = pos + self.toks[pos..].iter().position(is_end).unwrap_or(0);
        let text = self.src[self.toks[from].start..self.toks[to].start.max(self.toks[from].start)].trim();
        match text.char_indices().nth(120) {
            Some((cut, _)) => format!("{}…", &text[..cut]),
            None => text.to_string(),
        }
    }

    fn too_deep(&self) -> FariError {
        self.err("Expression trop profondément imbriquée")
    }

    pub(crate) fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> FariResult<T>) -> FariResult<T> {
        if self.depth >= MAX_DEPTH { return Err(self.too_deep()); }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    /// Nœud dont l'enfant le plus haut a la hauteur `child`.
    fn node(&self, expr: Expr, child: u32) -> FariResult<Node> {
        if child >= MAX_HEIGHT { return Err(self.too_deep()); }
        Ok((expr, child + 1))
    }

    fn binop(&self, op: BinOp, (l, lh): Node, (r, rh): Node) -> FariResult<Node> {
        self.node(Expr::BinOp { left: Box::new(l), op, right: Box::new(r) }, lh.max(rh))
    }

    // ─── Expressions ───────────────────────────────────────────────────────

    fn full(&mut self) -> FariResult<Node> {
        if *self.peek() == Tok::Eof { return Ok((Expr::Null, 1)); }
        let n = self.expr()?;
        if *self.peek() != Tok::Eof { return Err(self.unexpected()); }
        Ok(n)
    }

    pub(crate) fn expr(&mut self) -> FariResult<Node> {
        self.nested(Self::ternary)
    }

    fn ternary(&mut self) -> FariResult<Node> {
        let then = self.operators()?;
        if !self.is_word("si") { return Ok(then); }
        self.pos += 1;
        let cond = self.operators()?;
        if !self.is_word("autrement") { return Err(self.unexpected()); }
        self.pos += 1;
        let other = self.expr()?;
        let h = then.1.max(cond.1).max(other.1);
        self.node(Expr::Ternary {
            cond: Box::new(cond.0),
            then_val: Box::new(then.0),
            else_val: Box::new(other.0),
        }, h)
    }

    /// Opérateur binaire à la position courante : priorité, opérateur, jetons.
    fn binary_op(&self) -> Option<(u8, Op, usize)> {
        if *self.peek() == Tok::PlusMoins {
            return Some((PM, Op::Call("#mesure"), 1));
        }
        let (prec, op, width) = self.binary_bin()?;
        Some((prec, Op::Bin(op), width))
    }

    fn binary_bin(&self) -> Option<(u8, BinOp, usize)> {
        Some(match self.peek() {
            Tok::Ident(w) => match w.as_str() {
                "ou" => (OR, BinOp::Or, 1),
                "et" => (AND, BinOp::And, 1),
                "in" => (CMP, BinOp::In, 1),
                "non" if self.at(1).is_word("in") => (CMP, BinOp::NotIn, 2),
                _ => return None,
            },
            Tok::Eq | Tok::EqEq => (CMP, BinOp::Eq, 1),
            Tok::NotEq => (CMP, BinOp::Ne, 1),
            Tok::Lt => (CMP, BinOp::Lt, 1),
            Tok::Le => (CMP, BinOp::Le, 1),
            Tok::Gt => (CMP, BinOp::Gt, 1),
            Tok::Ge => (CMP, BinOp::Ge, 1),
            Tok::Plus => (ADD, BinOp::Add, 1),
            Tok::Minus => (SUB, BinOp::Sub, 1),
            Tok::Star => (MUL, BinOp::Mul, 1),
            Tok::Slash => (MUL, BinOp::Div, 1),
            Tok::SlashSlash => (MUL, BinOp::FloorDiv, 1),
            Tok::Percent => (MUL, BinOp::Mod, 1),
            Tok::Croix => (MUL, BinOp::Croix, 1),
            Tok::Dans => (CMP, BinOp::In, 1),
            Tok::PasDans => (CMP, BinOp::NotIn, 1),
            _ => return None,
        })
    }

    /// Tous les opérateurs de `ou` à `*`, par réduction sur une pile explicite :
    /// un seul appel quel que soit le nombre de niveaux de priorité en jeu.
    fn operators(&mut self) -> FariResult<Node> {
        let mut pending: Vec<Pending> = Vec::new();
        loop {
            // `non` n'est un préfixe qu'en tête ou après `ou` / `et` / `non`.
            while self.at_not() && pending.last().is_none_or(|p| p.prec <= NOT) {
                self.pos += 1;
                pending.push(Pending { prec: NOT, kind: PendingKind::Not });
            }
            let mut value = self.unary()?;
            // `v en km/h` : conversion, appliquée à tout ce qui précède
            // jusqu'aux comparaisons.
            while let Some((unit, width)) = self.conversion_here() {
                value = self.reduce(&mut pending, value, EN)?;
                self.pos += 1 + width;
                let h = value.1;
                value = self.node(Expr::Call { name: "#en".into(), args: vec![value.0, Expr::Str(unit)], line: self.line }, h)?;
            }
            let next = self.binary_op();
            let next_prec = next.as_ref().map_or(0, |n| n.0);
            value = self.reduce(&mut pending, value, next_prec)?;
            let Some((prec, op, width)) = next else { return Ok(value) };
            self.pos += width;
            let kind = match op {
                Op::Bin(op) => PendingKind::Binary(op, value),
                Op::Call(name) => PendingKind::Call(name, value),
            };
            pending.push(Pending { prec, kind });
        }
    }

    /// Applique les opérateurs en attente de priorité ≥ `next_prec`.
    fn reduce(&self, pending: &mut Vec<Pending>, mut value: Node, next_prec: u8) -> FariResult<Node> {
        while let Some(top) = pending.pop_if(|top| top.prec >= next_prec) {
            value = match top.kind {
                PendingKind::Not => self.node(Expr::UnaryOp { op: UnOp::Not, expr: Box::new(value.0) }, value.1)?,
                PendingKind::Binary(..) if top.prec == CMP && next_prec == CMP => return Err(self.err(
                    "Comparaisons enchaînées : relier les deux par « et » (1 < x et x < 10)")),
                PendingKind::Binary(op, left) => self.binop(op, left, value)?,
                PendingKind::Call(name, left) => {
                    let h = left.1.max(value.1);
                    self.node(Expr::Call { name: name.into(), args: vec![left.0, value.0], line: self.line }, h)?
                }
            };
        }
        Ok(value)
    }

    /// `en km/h` après une valeur : (texte de l'unité, nombre de jetons).
    fn conversion_here(&self) -> Option<(String, usize)> {
        if !self.is_word("en") || !self.at(0).space_before || !self.at(1).space_before { return None; }
        self.unit_at(1, true)
    }

    /// Unité écrite à partir du jeton `self.pos + k` : jetons collés, la plus
    /// longue suite qui forme une unité connue. (texte, nombre de jetons)
    fn unit_at(&self, k: usize, after_en: bool) -> Option<(String, usize)> {
        let first = self.at(k);
        let ok = match &first.kind {
            Tok::Ident(w) => !is_keyword(w) && !matches!(w.as_str(), "en" | "jusques" | "de"),
            Tok::Degre => true,
            // ‰, ‱, ′ (minute d'arc), ″ (seconde d'arc) : signes sans autre sens.
            Tok::Unknown('‰' | '‱' | '′' | '″') => true,
            // `50 %` : un pourcentage quand rien ne peut suivre un modulo
            // (`reel(50 %)`, `[5 %, 20 %]`, `50 % en ‰`) ; `a % b` reste un modulo.
            Tok::Percent => after_en || {
                let next = self.at(k + 1);
                matches!(next.kind, Tok::RParen | Tok::RBracket | Tok::RBrace | Tok::Comma | Tok::Colon
                    | Tok::Newline | Tok::Eof | Tok::Eq | Tok::EqEq | Tok::NotEq | Tok::Lt | Tok::Le
                    | Tok::Gt | Tok::Ge | Tok::Star | Tok::Slash | Tok::PlusMoins)
                    || next.is_word("en") || next.is_word("et") || next.is_word("ou")
            },
            _ => false,
        };
        if !ok { return None; }
        let mut n = 1;
        while n < 24 {
            let t = self.at(k + n);
            if t.space_before || !matches!(t.kind, Tok::Ident(_) | Tok::Exposant(_) | Tok::Slash | Tok::Star
                | Tok::StarStar | Tok::Int(_) | Tok::Minus | Tok::LParen | Tok::RParen | Tok::Degre
                | Tok::Unknown('‰' | '‱' | '′' | '″')) { break; }
            n += 1;
        }
        (1..=n).rev().find_map(|m| {
            let text = &self.src[first.start..self.at(k + m - 1).end];
            crate::science::unite::lire_code(text).then(|| (text.to_string(), m))
        })
    }

    /// Nombre suivi d'une unité (`30 km/h`, `20 °C`, `20°C`) : grandeur.
    fn with_unit(&mut self, num: Node) -> FariResult<Node> {
        let t = self.at(0);
        let degre = t.kind == Tok::Degre;
        let signe = matches!(t.kind, Tok::Percent | Tok::Unknown('‰' | '‱' | '′' | '″'));
        if !t.space_before && !degre && !signe { return Ok(num); }
        let Some((unit, width)) = self.unit_at(0, false) else { return Ok(num) };
        // `30°`, `30 °` : degrés des mathématiques ; `°C`, `°F` : températures.
        if degre && !(unit.starts_with("°C") || unit.starts_with("°F")) { return Ok(num); }
        self.pos += width;
        self.node(Expr::Call { name: "#grandeur".into(), args: vec![num.0, Expr::Str(unit)], line: self.line }, num.1)
    }

    /// `non` est un opérateur s'il est suivi d'un opérande ; sinon c'est un nom.
    fn at_not(&self) -> bool {
        let next = self.at(1);
        self.is_word("non") && match next.kind {
            Tok::Ident(_) | Tok::Int(_) | Tok::IntOverflow(_) | Tok::Float(_) | Tok::BadNumber(_)
            | Tok::Str(_) | Tok::Capture { .. } | Tok::LParen | Tok::Exact(_) | Tok::Racine(_)
            | Tok::PlancherG | Tok::PlafondG => true,
            Tok::LBracket | Tok::LBrace | Tok::Minus | Tok::Plus | Tok::Barre => next.space_before,
            _ => false,
        }
    }

    fn unary(&mut self) -> FariResult<Node> {
        match self.peek() {
            Tok::Minus => {
                self.pos += 1;
                if let Some(lit) = self.negated_literal() {
                    self.pos += 1;
                    return self.with_unit((lit, 1));
                }
                let (e, h) = self.nested(Self::unary)?;
                self.node(Expr::UnaryOp { op: UnOp::Neg, expr: Box::new(e) }, h)
            }
            // `+5` : seulement collé à un nombre.
            Tok::Plus if !self.at(1).space_before
                && matches!(self.at(1).kind, Tok::Int(_) | Tok::IntOverflow(_) | Tok::Float(_) | Tok::Exact(_)) => {
                self.pos += 1;
                self.implicit()
            }
            _ => self.implicit(),
        }
    }

    /// Nombre nu juste après un `-` (`-5`, mais ni `-5 ** 2` ni `-5.texte()`,
    /// ni `-2x` ou `-3!`, qui sont des opérations).
    fn negated_literal(&self) -> Option<Expr> {
        let next = self.at(1);
        if matches!(next.kind, Tok::StarStar | Tok::Dot | Tok::LBracket | Tok::LParen
            | Tok::Exposant(_) | Tok::Bang | Tok::Degre | Tok::Transposee) { return None; }
        if !next.space_before && matches!(next.kind, Tok::Ident(_) | Tok::Racine(_) | Tok::PlancherG | Tok::PlafondG) { return None; }
        match self.peek() {
            Tok::Int(n) => Some(n.checked_neg().map_or_else(|| Expr::Exact(format!("-{n}")), Expr::Int)),
            Tok::IntOverflow(s) => Some(match format!("-{s}").parse() {
                Ok(n) => Expr::Int(n),
                Err(_) => Expr::Exact(format!("-{s}")),
            }),
            Tok::Exact(s) => Some(Expr::Exact(format!("-{s}"))),
            Tok::Float(f) => Some(Expr::Float(-f)),
            Tok::Ident(w) => float_word(w).map(|f| Expr::Float(-f)),
            _ => None,
        }
    }

    /// Produit implicite : facteurs collés (`2x`, `3(x + 1)`, `2√2`, `x²y`).
    fn implicit(&mut self) -> FariResult<Node> {
        let mut left = self.power()?;
        while self.at_implicit_factor() {
            let right = self.power()?;
            left = self.binop(BinOp::Mul, left, right)?;
        }
        Ok(left)
    }

    /// Le jeton courant, collé au précédent, commence-t-il un facteur ?
    fn at_implicit_factor(&self) -> bool {
        let cur = self.at(0);
        if cur.space_before || self.pos == 0 { return false; }
        let prev = &self.toks[self.pos - 1].kind;
        let after_value = matches!(prev,
            Tok::Int(_) | Tok::IntOverflow(_) | Tok::Float(_) | Tok::Exact(_) | Tok::RParen
            | Tok::Exposant(_) | Tok::Transposee | Tok::Bang | Tok::PlancherD | Tok::PlafondD);
        match &cur.kind {
            Tok::Ident(w) => (after_value || matches!(prev, Tok::Ident(_))) && !is_keyword(w),
            Tok::LParen | Tok::PlancherG | Tok::PlafondG => after_value,
            Tok::Racine(_) => after_value || matches!(prev, Tok::Ident(_)),
            _ => false,
        }
    }

    // Les fonctions de la descente récursive gardent de petits cadres de
    // pile : les cas rares (notation mathématique) sont dans des fonctions à part.
    fn power(&mut self) -> FariResult<Node> {
        if matches!(self.peek(), Tok::Racine(_)) { return self.root(); }
        let mut base = self.postfix()?;
        if matches!(self.peek(), Tok::Exposant(_)) { base = self.superscripts(base)?; }
        if !self.eat(&Tok::StarStar) { return Ok(base); }
        let exp = self.nested(Self::unary)?;
        self.binop(BinOp::Pow, base, exp)
    }

    /// `√x`, `∛x`, `∜x` : la racine porte sur une puissance (`√x²` = √(x²)).
    #[inline(never)]
    fn root(&mut self) -> FariResult<Node> {
        let name = match self.peek() { Tok::Racine(3) => "∛", Tok::Racine(4) => "∜", _ => "√" };
        self.pos += 1;
        let (arg, h) = if *self.peek() == Tok::Minus { self.nested(Self::unary)? } else { self.nested(Self::power)? };
        self.node(Expr::Call { name: name.to_string(), args: vec![arg], line: self.line }, h)
    }

    /// Exposants surélevés : `x²`, `x⁻¹`, `xⁿ⁺¹`.
    #[inline(never)]
    fn superscripts(&mut self, mut base: Node) -> FariResult<Node> {
        while let Tok::Exposant(e) = self.peek() {
            if self.at(0).space_before { break; }
            let exp = self.superscript(e)?;
            self.pos += 1;
            base = self.binop(BinOp::Pow, base, exp)?;
        }
        Ok(base)
    }

    /// Expression d'un exposant surélevé (`⁻¹` → -1, `ⁿ⁺¹` → n + 1).
    fn superscript(&self, text: &str) -> FariResult<Node> {
        if let Ok(n) = text.parse::<i64>() { return Ok((Expr::Int(n), 1)); }
        let e = parse(text, self.line, self.depth + 1)
            .map_err(|_| self.err(format!("Exposant invalide : « {text} »")))?;
        Ok((e, 2))
    }

    // ─── Postfixes ─────────────────────────────────────────────────────────

    fn postfix(&mut self) -> FariResult<Node> {
        // `sin²(x)` = sin(x)², `sin⁻¹(x)` = arcsin(x).
        if matches!(self.at(1).kind, Tok::Exposant(_)) && self.at_function_power() {
            return self.function_power();
        }
        let group = matches!(self.peek(), Tok::LParen);
        // Un nom nu suivi de `(` est un appel par nom (builtin ou fonction).
        let mut left = if let (Tok::Ident(name), Tok::LParen) = (self.peek(), &self.at(1).kind) {
            if self.at_lambda() { return self.lambda(); }
            self.pos += 2;
            let (args, h) = self.items(&Tok::RParen)?;
            self.node(Expr::Call { name: name.clone(), args, line: self.line }, h)?
        } else {
            self.primary()?
        };
        // `2(x + 1)`, `(a + b)(a - b)` : produits, pas des appels.
        let mut first = true;
        loop {
            let stop_call = first && *self.peek() == Tok::LParen
                && (is_number(&left.0) || (group && is_arithmetic(&left.0)));
            first = false;
            if stop_call { return Ok(left); }
            left = match self.peek() {
                Tok::Bang | Tok::Degre | Tok::Transposee if !self.at(0).space_before || *self.peek() == Tok::Degre => {
                    self.math_postfix(left)?
                }
                Tok::Dot => {
                    self.pos += 1;
                    let Tok::Ident(attr) = self.peek() else { return Err(self.unexpected()) };
                    self.pos += 1;
                    let (obj, h) = (Box::new(left.0), left.1);
                    if self.eat(&Tok::LParen) {
                        let (args, ah) = self.items(&Tok::RParen)?;
                        self.node(Expr::MethodCall { obj, method: attr.clone(), args, line: self.line }, h.max(ah))?
                    } else {
                        self.node(Expr::Attr { obj, attr: attr.clone() }, h)?
                    }
                }
                Tok::LBracket => {
                    self.pos += 1;
                    self.subscript(left)?
                }
                Tok::LParen => {
                    self.pos += 1;
                    let (args, ah) = self.items(&Tok::RParen)?;
                    self.node(Expr::CallExpr { callee: Box::new(left.0), args, line: self.line }, left.1.max(ah))?
                }
                _ => return Ok(left),
            };
        }
    }

    /// `n!`, `30°`, `Aᵀ`
    #[inline(never)]
    fn math_postfix(&mut self, left: Node) -> FariResult<Node> {
        let name = match self.peek() { Tok::Bang => "!", Tok::Degre => "°", _ => "transposee" };
        self.pos += 1;
        self.node(Expr::Call { name: name.to_string(), args: vec![left.0], line: self.line }, left.1)
    }

    fn at_function_power(&self) -> bool {
        matches!((self.peek(), &self.at(1).kind, &self.at(2).kind), (Tok::Ident(_), Tok::Exposant(_), Tok::LParen))
            && !self.at(1).space_before && !self.at(2).space_before
    }

    /// `f²(x)` : puissance d'un appel ; `sin⁻¹(x)` : fonction réciproque.
    #[inline(never)]
    fn function_power(&mut self) -> FariResult<Node> {
        let (Tok::Ident(name), Tok::Exposant(e)) = (self.peek(), &self.at(1).kind) else { return Err(self.unexpected()) };
        let (name, e) = (name.as_str(), e.as_str());
        self.pos += 3;
        let (args, h) = self.items(&Tok::RParen)?;
        if e == "-1" {
            let inverse = match name {
                "sin" => "asin", "cos" => "acos", "tan" => "atan",
                "sinh" => "asinh", "cosh" => "acosh", "tanh" => "atanh",
                "exp" => "ln",
                _ => return Err(self.err(format!(
                    "« {name}⁻¹(…) » : réciproque inconnue ; pour l'inverse, écrire 1/{name}(…) ou ({name}(…))⁻¹"))),
            };
            return self.node(Expr::Call { name: inverse.to_string(), args, line: self.line }, h);
        }
        let call = self.node(Expr::Call { name: name.to_string(), args, line: self.line }, h)?;
        let exp = self.superscript(e)?;
        self.binop(BinOp::Pow, call, exp)
    }

    /// `[` déjà consommé : `i]`, `i, j]`, `a..b]`, `..b]`, `a..]`, `a..b pas c]`.
    fn subscript(&mut self, (obj, oh): Node) -> FariResult<Node> {
        let obj = Box::new(obj);
        let start = if *self.peek() == Tok::DotDot { None } else { Some(self.item()?) };
        // `m[i, j]` : plusieurs indices (matrices).
        if let (Some(first), Tok::Comma) = (&start, self.peek()) {
            let mut all = vec![first.0.clone()];
            let mut h = first.1;
            while self.eat(&Tok::Comma) {
                if *self.peek() == Tok::RBracket { break; }
                let (e, eh) = self.expr()?;
                all.push(e);
                h = h.max(eh);
            }
            self.expect(&Tok::RBracket)?;
            return self.node(Expr::Index { obj, index: Box::new(Expr::List(all)) }, oh.max(h + 1));
        }
        if !self.eat(&Tok::DotDot) {
            self.expect(&Tok::RBracket)?;
            let (index, h) = start.unwrap_or((Expr::Null, 1));
            return self.node(Expr::Index { obj, index: Box::new(index) }, oh.max(h));
        }
        let end = if *self.peek() == Tok::RBracket || self.at_step_keyword() { None } else { Some(self.expr()?) };
        let step = if self.is_word("pas") {
            self.pos += 1;
            Some(self.expr()?)
        } else {
            None
        };
        self.expect(&Tok::RBracket)?;
        let h = [&start, &end, &step].into_iter().flatten().map(|n| n.1).max().unwrap_or(0).max(oh);
        let boxed = |n: Option<Node>| n.map(|n| Box::new(n.0));
        self.node(Expr::Slice { obj, start: boxed(start), end: boxed(end), step: boxed(step) }, h)
    }

    /// Juste après `..` : `pas` est-il le mot-clé (`t[1.. pas 2]`) ou une
    /// variable (`t[1..pas]`, `t[1..pas - 1]`) ?
    fn at_step_keyword(&self) -> bool {
        self.is_word("pas")
            && match &self.at(1).kind {
                Tok::Ident(w) => !matches!(w.as_str(), "pas" | "et" | "ou" | "in" | "non" | "si"),
                Tok::Int(_) | Tok::IntOverflow(_) | Tok::Float(_) | Tok::BadNumber(_) | Tok::Str(_) | Tok::Capture { .. } => true,
                _ => false,
            }
    }

    // ─── Primaires ─────────────────────────────────────────────────────────

    fn primary(&mut self) -> FariResult<Node> {
        let leaf = match self.peek() {
            Tok::Int(_) | Tok::IntOverflow(_) | Tok::Exact(_) | Tok::Float(_) => {
                let leaf = match self.peek() {
                    Tok::Int(n) => Expr::Int(*n),
                    // Entier hors de i64 : exact (entier sans limite).
                    Tok::IntOverflow(s) | Tok::Exact(s) => Expr::Exact(s.clone()),
                    Tok::Float(f) => Expr::Float(*f),
                    _ => return Err(self.unexpected()),
                };
                self.pos += 1;
                return self.with_unit((leaf, 1));
            }
            Tok::Barre | Tok::PlancherG | Tok::PlafondG => return self.delimited(),
            Tok::Str(s) if s.terminated => {
                let n = self.string(s)?;
                self.pos += 1;
                return Ok(n);
            }
            Tok::LParen => {
                self.pos += 1;
                let n = if *self.peek() == Tok::RParen { (Expr::Null, 1) } else { self.expr()? };
                self.expect(&Tok::RParen)?;
                return Ok(n);
            }
            Tok::Capture { cmd, closed } => {
                if !closed { return Err(self.err("« $( » sans « ) »")); }
                if cmd.trim().is_empty() { return Err(self.err("« $() » : commande attendue")); }
                crate::shell::verifier_syntaxe(cmd)
                    .map_err(|m| self.err(format!("$({}) : {}", cmd.trim(), m)))?;
                Expr::Capture { cmd: cmd.clone(), line: self.line }
            }
            Tok::LBracket => { self.pos += 1; return self.list(); }
            Tok::LBrace => { self.pos += 1; return self.dict(); }
            Tok::Ident(w) => match w.as_str() {
                "NOIENT" | "nul" | "nulz" => Expr::Null,
                "VRAI" | "vrai" => Expr::Bool(true),
                "FAUX" | "faux" => Expr::Bool(false),
                "nouveau" if matches!(self.at(1).kind, Tok::Ident(_)) => return self.instance(),
                _ => match float_word(w) {
                    Some(f) => Expr::Float(f),
                    None => Expr::Ident(w.clone()),
                },
            },
            _ => return Err(self.unexpected()),
        };
        self.pos += 1;
        Ok((leaf, 1))
    }

    /// `|x|`, `⌊x⌋`, `⌈x⌉`
    #[inline(never)]
    fn delimited(&mut self) -> FariResult<Node> {
        let (name, close) = match self.peek() {
            Tok::Barre => ("abs", Tok::Barre),
            Tok::PlancherG => ("plancher", Tok::PlancherD),
            _ => ("plafond", Tok::PlafondD),
        };
        self.pos += 1;
        let (e, h) = self.expr()?;
        self.expect(&close)?;
        self.node(Expr::Call { name: name.to_string(), args: vec![e], line: self.line }, h)
    }

    /// `nouveau Classe(args)`
    fn instance(&mut self) -> FariResult<Node> {
        self.pos += 1;
        let start = self.at(0).start;
        while !matches!(self.peek(), Tok::LParen | Tok::Eof) { self.pos += 1; }
        let class = self.src[start..self.at(0).start].trim().to_string();
        let valid = class.split('.').all(is_ident);
        if !valid || !self.eat(&Tok::LParen) {
            return Err(self.err("Syntaxe: nouveau Classe(args)"));
        }
        let (args, h) = self.items(&Tok::RParen)?;
        self.node(Expr::New { class, args, line: self.line }, h)
    }

    /// Un élément, `nul` s'il est vide (`f(, 1)`).
    pub(crate) fn item(&mut self) -> FariResult<Node> {
        if self.at_item_end() { Ok((Expr::Null, 1)) } else { self.expr() }
    }

    /// Éléments séparés par des virgules jusqu'à `close` inclus ; virgule finale
    /// admise. L'ouvrant est déjà consommé. Renvoie aussi la hauteur maximale.
    fn items(&mut self, close: &Tok) -> FariResult<(Vec<Expr>, u32)> {
        let mut out = Vec::new();
        let mut h = 0;
        while !self.eat(close) {
            let (e, eh) = self.item()?;
            out.push(e);
            h = h.max(eh);
            self.separator(close)?;
        }
        Ok((out, h))
    }

    /// Après un élément : `,` (consommée) ou `close` (laissé en place).
    fn separator(&mut self, close: &Tok) -> FariResult<()> {
        if self.eat(&Tok::Comma) || self.peek() == close { Ok(()) } else { Err(self.unexpected()) }
    }

    fn at_comprehension(&self) -> bool {
        self.is_word("por") && self.at(1).is_word("cadhuna")
    }

    fn list(&mut self) -> FariResult<Node> {
        let open = self.pos;
        if !self.at_item_end() {
            let (expr, eh) = self.expr()?;
            if self.at_comprehension() {
                let (var, iter, cond, h) = self.comprehension(&Tok::RBracket)?;
                return self.node(Expr::ListComp { expr: Box::new(expr), var, iter, cond }, h.max(eh));
            }
            // Pas une compréhension : on garde ce premier élément.
            self.separator(&Tok::RBracket)?;
            let (rest, rh) = self.items(&Tok::RBracket)?;
            let mut all = Vec::with_capacity(rest.len() + 1);
            all.push(expr);
            all.extend(rest);
            return self.node(Expr::List(all), eh.max(rh));
        }
        self.pos = open;
        let (all, h) = self.items(&Tok::RBracket)?;
        self.node(Expr::List(all), h)
    }

    fn dict(&mut self) -> FariResult<Node> {
        let mut pairs = Vec::new();
        let mut h = 0;
        while !self.eat(&Tok::RBrace) {
            if self.eat(&Tok::Comma) { continue; }
            let (key, kh) = self.item()?;
            if !self.eat(&Tok::Colon) && !self.eat(&Tok::Arrow) {
                return Err(self.err("Dictionnaire : « clé: valeur » attendu"));
            }
            let (val, vh) = self.item()?;
            h = h.max(kh).max(vh);
            if pairs.is_empty() && self.at_comprehension() {
                let (var, iter, cond, ch) = self.comprehension(&Tok::RBrace)?;
                return self.node(Expr::DictComp {
                    key: Box::new(key), val: Box::new(val), var, iter, cond,
                }, h.max(ch));
            }
            pairs.push((key, val));
            self.separator(&Tok::RBrace)?;
        }
        self.node(Expr::Dict(pairs), h)
    }

    /// `por cadhuna var in iter [si cond]` et le fermant.
    #[allow(clippy::type_complexity)]
    fn comprehension(&mut self, close: &Tok) -> FariResult<(String, Box<Expr>, Option<Box<Expr>>, u32)> {
        self.pos += 2;
        let var = match self.peek() {
            Tok::Ident(v) if self.at(1).is_word("in") => v.clone(),
            Tok::Ident(_) | Tok::Eof => {
                return Err(self.err("Compréhension : 'por cadhuna <var> in <collection>' attendu."));
            }
            _ => return Err(self.err(format!(
                "Compréhension : '{}' n'est pas un nom valide.", self.at(0).text(self.src)))),
        };
        self.pos += 2;
        let (iter, ih) = self.nested(Self::operators)?;
        let cond = if self.is_word("si") {
            self.pos += 1;
            Some(self.expr()?)
        } else {
            None
        };
        self.expect(close)?;
        let h = cond.as_ref().map_or(0, |c| c.1).max(ih);
        Ok((var, Box::new(iter), cond.map(|c| Box::new(c.0)), h))
    }

    // ─── Lambdas ───────────────────────────────────────────────────────────

    /// Indice du `)` qui ferme le `(` d'indice `open`.
    fn closing_paren(&self, open: usize) -> Option<usize> {
        let mut level = 0usize;
        for (i, t) in self.toks.iter().enumerate().skip(open) {
            match t.kind {
                Tok::LParen => level += 1,
                Tok::RParen => {
                    level -= 1;
                    if level == 0 { return Some(i); }
                }
                _ => {}
            }
        }
        None
    }

    /// `savir(params):` — sans le `:`, c'est un appel à une fonction `savir`.
    fn at_lambda(&self) -> bool {
        self.lambda_colon().is_some()
    }

    /// Indice du `:` de la lambda qui commence ici.
    pub(crate) fn lambda_colon(&self) -> Option<usize> {
        if !self.is_word("savir") || self.at(1).kind != Tok::LParen { return None; }
        let mut colon = self.closing_paren(self.pos + 1)? + 1;
        // `savir(x) rend entier:` : type du résultat.
        if self.toks[colon].is_word("rend") && matches!(self.toks.get(colon + 1).map(|t| &t.kind), Some(Tok::Ident(_))) {
            colon += 2;
            // `savir(x) rend liste[entier]:` : jusqu'au crochet fermant.
            if self.toks.get(colon).map(|t| &t.kind) == Some(&Tok::LBracket) {
                let mut profondeur = 0usize;
                while let Some(t) = self.toks.get(colon) {
                    match t.kind {
                        Tok::LBracket => profondeur += 1,
                        Tok::RBracket => profondeur = profondeur.saturating_sub(1),
                        Tok::Newline | Tok::Eof => return None,
                        _ => {}
                    }
                    colon += 1;
                    if profondeur == 0 { break; }
                }
            }
        }
        (self.toks.get(colon).map(|t| &t.kind) == Some(&Tok::Colon)).then_some(colon)
    }

    /// En-tête d'une lambda : paramètres et type du résultat. À part, pour
    /// que les valeurs temporaires de son analyse n'alourdissent pas le cadre
    /// de `lambda`, sur le chemin récursif des expressions imbriquées. Le type
    /// est rendu déjà en boîte, comme le garde `Expr::Lambda` (voir `ast.rs`).
    #[inline(never)]
    #[allow(clippy::box_collection)]
    fn lambda_entete(&mut self) -> FariResult<(Vec<Param>, Option<Box<String>>)> {
        self.pos += 1;
        let params = self.params()?;
        let ret_type = self.ret_type()?.map(Box::new);
        self.expect(&Tok::Colon)?;
        Ok((params, ret_type))
    }

    fn lambda(&mut self) -> FariResult<Node> {
        let (params, ret_type) = self.lambda_entete()?;
        let line = self.line;
        let (stmt, h) = match self.peek() {
            _ if self.at_item_end() => return self.node(Expr::Lambda { params, ret_type, body: vec![] }, 1),
            Tok::Ident(w) => self.lambda_statement(w)?,
            _ => None,
        }.map_or_else(|| {
            self.expr().map(|(value, h)| (Stmt::Return { value: Some(value), line }, h))
        }, Ok)?;
        self.node(Expr::Lambda { params, ret_type, body: vec![stmt] }, h)
    }

    /// Corps de lambda qui est une instruction : `returnar x`, `dist(x)`,
    /// `dist x`, `cessar`, `avant`.
    fn lambda_statement(&mut self, word: &str) -> FariResult<Option<(Stmt, u32)>> {
        let line = self.line;
        let next = self.at(1);
        let alone = matches!(next.kind,
            Tok::Newline | Tok::Eof | Tok::Comma | Tok::RParen | Tok::RBracket | Tok::RBrace);
        Ok(Some(match word {
            "cessar" if alone => { self.pos += 1; (Stmt::Break { line }, 0) }
            "avant" if alone => { self.pos += 1; (Stmt::Continue { line }, 0) }
            "returnar" | "rendre" if alone => { self.pos += 1; (Stmt::Return { value: None, line }, 0) }
            "returnar" | "rendre" if next.space_before => {
                self.pos += 1;
                let (value, h) = self.expr()?;
                (Stmt::Return { value: Some(value), line }, h)
            }
            "dist" if next.kind == Tok::LParen && !next.space_before => {
                let (expr, h) = self.expr()?;
                (Stmt::Expr { expr, line }, h)
            }
            "dist" if !alone && next.space_before => {
                self.pos += 1;
                let (expr, h) = self.expr()?;
                (Stmt::Print { expr, line }, h)
            }
            _ => return Ok(None),
        }))
    }

    // ─── Chaînes ───────────────────────────────────────────────────────────

    /// Sans interpolation : un texte. Sinon une concaténation qui part d'un
    /// texte vide, pour que le résultat soit toujours un texte.
    fn string(&mut self, lit: &StrLit) -> FariResult<Node> {
        if let [] | [StrPart::Text(_)] = lit.parts.as_slice() {
            let text = match lit.parts.first() { Some(StrPart::Text(t)) => t.clone(), _ => String::new() };
            return Ok((Expr::Str(text), 1));
        }
        let mut parts = Vec::with_capacity(lit.parts.len());
        for part in &lit.parts {
            parts.push(match part {
                StrPart::Text(t) => (Expr::Str(t.clone()), 1),
                StrPart::Interp { closed: false, .. } => return Err(self.err(
                    "Interpolation « { » non fermée (pour une accolade littérale, écrire « {{ »)")),
                StrPart::Interp { tokens, .. } => self.nested(|p| p.interpolation(tokens)).map_err(in_interpolation)?,
                StrPart::TooDeep => return Err(self.too_deep()),
            });
        }
        let empty = || (Expr::Str(String::new()), 1);
        if parts.len() <= INTERP_CHUNK {
            return parts.into_iter().try_fold(empty(), |acc, p| self.binop(BinOp::Add, acc, p));
        }
        let mut result = empty();
        let mut parts = parts.into_iter().peekable();
        while parts.peek().is_some() {
            let chunk = parts.by_ref().take(INTERP_CHUNK)
                .try_fold(empty(), |acc, p| self.binop(BinOp::Add, acc, p))?;
            result = self.binop(BinOp::Add, result, chunk)?;
        }
        Ok(result)
    }
}

impl Parser<'_> {
    /// Contenu d'un `{…}` : une expression, suivie ou non d'un format
    /// (`{x:.2f}`, `{nom:>10}`) après un `:` hors de toute parenthèse.
    fn interpolation(&mut self, tokens: &[Token]) -> FariResult<Node> {
        if let Some((avant, spec)) = format_interpole(self.src, tokens) {
            if let Ok((e, n)) = Parser::new(self.src, &avant, self.line, self.depth).full() {
                return Ok((Expr::Format { expr: Box::new(e), spec }, n + 1));
            }
        }
        Parser::new(self.src, tokens, self.line, self.depth).full()
    }
}

/// Jetons de l'expression et texte du format, si `{…}` en a un valide.
/// Un lambda (`{savir(x): x}`) n'est pas un format.
fn format_interpole(src: &str, tokens: &[Token]) -> Option<(Vec<Token>, String)> {
    if tokens.first().is_some_and(|t| matches!(&t.kind, Tok::Ident(w) if w == "savir")) {
        return None;
    }
    let mut prof = 0i32;
    let mut deux_points = None;
    for (i, t) in tokens.iter().enumerate() {
        match t.kind {
            Tok::LParen | Tok::LBracket | Tok::LBrace => prof += 1,
            Tok::RParen | Tok::RBracket | Tok::RBrace => prof -= 1,
            Tok::Colon if prof == 0 => { deux_points = Some(i); break; }
            _ => {}
        }
    }
    let i = deux_points?;
    // `{"cle": 1}` est du JSON écrit sans `{{` : formater un texte constant
    // n'aurait pas de sens, on garde l'erreur qui l'explique.
    if i == 1 && matches!(tokens[0].kind, Tok::Str(_)) {
        return None;
    }
    let fin = tokens.last().filter(|t| t.kind == Tok::Eof)?;
    let spec = src.get(tokens[i].end..fin.start)?.to_string();
    crate::builtins::format::Spec::lire(&spec).ok()?;
    let mut avant = tokens[..i].to_vec();
    avant.push(Token { kind: Tok::Eof, start: tokens[i].start, end: tokens[i].start, line: tokens[i].line, space_before: false });
    Some((avant, spec))
}

fn is_ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Une erreur dans « {…} » vient souvent d'une accolade voulue littérale
/// (`'{"cle": 1}'`) : le rappeler.
fn in_interpolation(mut e: FariError) -> FariError {
    if !e.message.contains("{{") {
        e.message.push_str(" (dans « {…} » d'un texte ; accolade littérale : écrire « {{ » et « }} »)");
    }
    e
}

/// `inf`, `nan`, `infinity` (toutes casses) sont des flottants.
fn float_word(w: &str) -> Option<f64> {
    w.parse().ok()
}

/// Mots que le produit implicite ne prend pas pour un facteur (`2et`…).
fn is_keyword(w: &str) -> bool {
    matches!(w, "et" | "ou" | "non" | "in" | "si" | "autrement" | "sinon" | "pas" | "por" | "cadhuna" | "altresi" | "cas")
}

fn is_number(e: &Expr) -> bool {
    matches!(e, Expr::Int(_) | Expr::Float(_) | Expr::Exact(_))
}

/// Calcul entre parenthèses (`(a + b)`) : suivi de `(`, c'est un produit.
fn is_arithmetic(e: &Expr) -> bool {
    match e {
        Expr::BinOp { op, .. } => matches!(op,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::FloorDiv | BinOp::Mod | BinOp::Pow | BinOp::Croix),
        Expr::UnaryOp { op: UnOp::Neg, .. } => true,
        other => is_number(other),
    }
}

/// Forme compacte d'une expression, pour les tests (`typage`).
#[cfg(test)]
pub(crate) fn tests_montrer(e: &Expr) -> String {
    tests::show(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(src: &str) -> FariResult<Expr> { parse(src, 1, 0) }

    /// Forme préfixée lisible, pour vérifier l'arbre obtenu.
    pub(super) fn show(e: &Expr) -> String {
        let list = |v: &[Expr]| v.iter().map(show).collect::<Vec<_>>().join(" ");
        let opt = |v: &Option<Box<Expr>>| v.as_ref().map_or("_".into(), |e| show(e));
        match e {
            Expr::Null => "nul".into(),
            Expr::Bool(b) => b.to_string(),
            Expr::Int(n) => n.to_string(),
            Expr::Float(f) => format!("{f:?}"),
            Expr::Exact(s) => format!("#{s}"),
            Expr::Str(s) => format!("{s:?}"),
            Expr::Ident(s) => s.clone(),
            Expr::List(v) => format!("[{}]", list(v)),
            Expr::Dict(v) => format!("{{{}}}", v.iter()
                .map(|(k, v)| format!("{}:{}", show(k), show(v))).collect::<Vec<_>>().join(" ")),
            Expr::BinOp { left, op, right } => format!("({op:?} {} {})", show(left), show(right)),
            Expr::UnaryOp { op, expr } => format!("({op:?} {})", show(expr)),
            Expr::Call { name, args, .. } => format!("{name}({})", list(args)),
            Expr::CallExpr { callee, args, .. } => format!("<{}>({})", show(callee), list(args)),
            Expr::New { class, args, .. } => format!("new {class}({})", list(args)),
            Expr::MethodCall { obj, method, args, .. } => format!("{}.{method}({})", show(obj), list(args)),
            Expr::Index { obj, index } => format!("{}[{}]", show(obj), show(index)),
            Expr::Attr { obj, attr } => format!("{}.{attr}", show(obj)),
            Expr::Lambda { params, body, .. } => format!("λ{}:{}",
                params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(","),
                body.iter().map(|s| match s {
                    Stmt::Return { value: Some(e), .. } => show(e),
                    other => format!("{other:?}"),
                }).collect::<Vec<_>>().join(";")),
            Expr::Ternary { cond, then_val, else_val } =>
                format!("({} ? {} : {})", show(cond), show(then_val), show(else_val)),
            Expr::Slice { obj, start, end, step } =>
                format!("{}[{}..{}/{}]", show(obj), opt(start), opt(end), opt(step)),
            Expr::ListComp { expr, var, iter, cond } =>
                format!("[{} | {var} {} {}]", show(expr), show(iter), opt(cond)),
            Expr::DictComp { key, val, var, iter, cond } =>
                format!("{{{}:{} | {var} {} {}}}", show(key), show(val), show(iter), opt(cond)),
            Expr::Capture { cmd, .. } => format!("$({cmd})"),
            Expr::Format { expr, spec } => format!("{{{}:{spec}}}", show(expr)),
            Expr::EntierBin { left, op, right } => format!("(entier {op:?} {} {})", show(left), show(right)),
            Expr::EntierNeg(e) => format!("(entier Neg {})", show(e)),
        }
    }

    #[track_caller]
    fn ok(src: &str, want: &str) {
        match p(src) {
            Ok(e) => assert_eq!(show(&e), want, "source : {src}"),
            Err(e) => panic!("{src} : {}", e.message),
        }
    }

    #[track_caller]
    fn err(src: &str, needle: &str) {
        match p(src) {
            Ok(e) => panic!("{src} aurait dû échouer, obtenu {}", show(&e)),
            Err(e) => assert!(e.message.contains(needle), "{src} : {}", e.message),
        }
    }

    // ── bugs de l'ancien parser ──

    #[test]
    fn multiplications_et_divisions_de_gauche_a_droite() {
        ok("10 / 2 * 5", "(Mul (Div 10 2) 5)");
        ok("10 % 3 * 2", "(Mul (Mod 10 3) 2)");
        ok("2 * 7 // 2", "(FloorDiv (Mul 2 7) 2)");
        ok("a / b // c % d * e", "(Mul (Mod (FloorDiv (Div a b) c) d) e)");
    }

    #[test]
    fn delimiteurs_dans_un_texte() {
        ok(r#"f(")")"#, r#"f(")")"#);
        ok(r#"f("(")"#, r#"f("(")"#);
        ok(r#"d["]"]"#, r#"d["]"]"#);
        ok(r#"d["["].m("a)b")"#, r#"d["["].m("a)b")"#);
        ok(r#"f("dit \"a, b\"", 2)"#, r#"f("dit \"a, b\"" 2)"#);
    }

    #[test]
    fn moins_apres_un_nom_finissant_par_e() {
        ok("x1e-5", "(Sub x1e 5)");
    }

    #[test]
    fn expression_apres_nouveau() {
        ok("nouveau A(1).m(2)", "new A(1).m(2)");
        ok("nouveau A(1) + nouveau B()", "(Add new A(1) new B())");
    }

    #[test]
    fn appel_du_resultat_dune_methode() {
        ok("o.m(1)(2)", "<o.m(1)>(2)");
    }

    #[test]
    fn lambda_dont_le_corps_commence_comme_un_mot_cle() {
        ok("savir(d): distance * d", "λd:(Mul distance d)");
        ok("savir(avant): avant + 1", "λavant:(Add avant 1)");
    }

    // ── priorités ──

    #[test]
    fn priorites() {
        ok("a ou b et non c = d + e * f", "(Or a (And b (Not (Eq c (Add d (Mul e f))))))");
        ok("a + b - c", "(Add a (Sub b c))");
        ok("a - b + c - d", "(Add (Sub a b) (Sub c d))");
        ok("a - b - c", "(Sub (Sub a b) c)");
        ok("-2 ** 2", "(Neg (Pow 2 2))");
        ok("2 ** -1", "(Pow 2 -1)");
        ok("2 ** 3 ** 2", "(Pow 2 (Pow 3 2))");
        ok("-a * b", "(Mul (Neg a) b)");
        ok("(a + b) * c", "(Mul (Add a b) c)");
    }

    #[test]
    fn comparaisons() {
        ok("x < -5", "(Lt x -5)");
        ok("a in b et c non in d", "(And (In a b) (NotIn c d))");
        ok("non a in b", "(Not (In a b))");
        ok("non(a) ou b", "(Or (Not a) b)");
        ok("a < b ou c < d", "(Or (Lt a b) (Lt c d))");
        err("1 < x < 10", "enchaînées");
        err("a = b = c", "enchaînées");
        err("x <-5", "affecte");
    }

    #[test]
    fn ternaire() {
        ok("a si c autrement b", "(c ? a : b)");
        ok("a si c autrement b si d autrement e", "(c ? a : (d ? b : e))");
        err("a si b", "fin inattendue");
    }

    // ── littéraux ──

    #[test]
    fn nombres() {
        ok("-9223372036854775808", "-9223372036854775808");
        ok("9223372036854775808", "#9223372036854775808");
        ok("+5", "5");
        ok("-inf", "-inf");
        ok("inf()", "inf()");
        ok("5.texte()", "5.texte()");
        ok("-5.abs()", "(Neg 5.abs())");
        err("1_", "Nombre invalide");
    }

    #[test]
    fn listes_et_dictionnaires() {
        ok("[1, 2,]", "[1 2]");
        ok("[]", "[]");
        ok("[[1], [2, 3]][1][2]", "[[1] [2 3]][1][2]");
        ok("{\"a\": 1, b <- 2,}", "{\"a\":1 b:2}");
        ok("{}", "{}");
        ok("{\"f\": savir(x): x + 1, \"g\": 2}", "{\"f\":λx:(Add x 1) \"g\":2}");
        err("{1, 2}", "clé: valeur");
        err("[1 2]", "« 2 » inattendu");
        err("(1, 2)", "« , » inattendu");
        err("[1", "fin inattendue");
    }

    #[test]
    fn elements_vides_valent_nul() {
        ok("", "nul");
        ok("()", "nul");
        ok("f(, 1)", "f(nul 1)");
        ok("[1,,2]", "[1 nul 2]");
    }

    #[test]
    fn comprehensions() {
        ok("[x * 2 por cadhuna x in l si x > 0]", "[(Mul x 2) | x l (Gt x 0)]");
        ok("[a si a autrement b por cadhuna a in f(1, 2)]", "[(a ? a : b) | a f(1 2) _]");
        ok("{k: v por cadhuna k in l}", "{k:v | k l _}");
        err("[x por cadhuna 1 in l]", "n'est pas un nom valide");
        err("[x por cadhuna x]", "attendu");
    }

    #[test]
    fn tranches() {
        ok("l[2..5]", "l[2..5/_]");
        ok("l[..3]", "l[_..3/_]");
        ok("l[4..]", "l[4.._/_]");
        ok("l[1..7 pas 2]", "l[1..7/2]");
        ok("l[1.. pas 2]", "l[1.._/2]");
        ok("l[1..pas]", "l[1..pas/_]");
        ok("l[1..pas - 1]", "l[1..(Sub pas 1)/_]");
        ok("l[1..pas pas 2]", "l[1..pas/2]");
        ok("l[-3..-1]", "l[-3..-1/_]");
    }

    // ── postfixes et mots contextuels ──

    #[test]
    fn postfixes() {
        ok("a.b.c(1)[2].d", "a.b.c(1)[2].d");
        ok("f(a)(b)", "<f(a)>(b)");
        ok("(f)(x)", "<f>(x)");
        ok("(savir(x): x)(3)", "<λx:x>(3)");
        ok("t[i](y)", "<t[i]>(y)");
        ok("obj.in + obj.si", "(Add obj.in obj.si)");
        err("x.", "fin inattendue");
    }

    #[test]
    fn mots_cles_utilisables_comme_noms() {
        ok("pas + si", "(Add pas si)");
        ok("et et et", "(And et et)");
        ok("non", "non");
    }

    #[test]
    fn lambdas() {
        ok("savir(): 1", "λ:1");
        ok("savir(a, b=2): a + b", "λa,b:(Add a b)");
        ok("f(savir(x): x, 2)", "f(λx:x 2)");
        ok("savir(x): savir(y): x + y", "λx:λy:(Add x y)");
        ok("savir(x): returnar x + 1", "λx:(Add x 1)");
        ok("savir(x)", "savir(x)");
        ok("savir(x): a si x autrement b", "λx:(x ? a : b)");
        assert!(matches!(p("f(savir(x): dist(x), 2)"), Ok(Expr::Call { args, .. }) if args.len() == 2));
    }

    // ── chaînes ──

    #[test]
    fn interpolation() {
        ok("\"a{x}b\"", "(Add (Add (Add \"\" \"a\") x) \"b\")");
        ok("\"{x}\"", "(Add \"\" x)");
        ok("\"{}\"", "(Add \"\" nul)");
        ok("\"{d[\"k\"]}\"", "(Add \"\" d[\"k\"])");
        ok("\"{{x}}\"", "\"{x}\"");
        err("\"{\"", "non fermée");
        err("\"{x +}\"", "fin inattendue");
        err("'{\"cle\": 1}'", "écrire « {{ »");
    }

    #[test]
    fn chaines_fautives() {
        err("\"abc", "Chaîne non fermée");
        err("\"il dit \"oui\" fort\"", "écrire \\\"");
        err("'l'eau'", "écrire \\'");
        err("a @ b", "« @ » inattendu");
    }

    #[test]
    fn beaucoup_dinterpolations() {
        let src = format!("\"{}\"", "{x} ".repeat(5000));
        assert!(p(&src).is_ok());
    }

    // ── bornes ──

    /// La pile que prend l'analyse dépend du processeur et du mode de
    /// compilation : sans optimisation, ces cas prennent 1,9 Mio sur x86-64,
    /// et plus que les 2 Mio d'un fil de test sur ARM64 (Linux et Mac). Ils ont
    /// donc leur propre fil, avec la moitié de la pile d'un programme (8 Mio).
    /// Compilé pour de bon, `fari` se contente de moins de 0,5 Mio.
    #[test]
    fn entrees_enormes_sans_debordement() {
        std::thread::Builder::new().stack_size(4 << 20).spawn(entrees_enormes).unwrap().join().unwrap();
    }

    fn entrees_enormes() {
        for (unit, tail) in [
            ("(", ""), ("[", ""), ("{", ""), ("-", "5"), ("non ", "x"), ("2 ** ", "2"), ("a.", "b"),
            ("a + ", "a"), ("a - ", "a"), ("a * ", "a"), ("a ou ", "a"), ("a et ", "a"), ("f(", ""),
            ("a si b autrement ", "c"), ("savir(x): ", "1"), ("savir(x): returnar ", "1"),
            ("savir(a=", ""), ("\"{", ""), ("x[", ""), ("nouveau A(", ""),
            ("[x por cadhuna x in ", ""), ("{1: ", ""),
            // Le pire cas : tous les niveaux de priorité à chaque parenthèse.
            ("a ou a et a = a + a - a * -a ** (", "1"),
            ("non a ou \"{f(", ""),
        ] {
            let src = unit.repeat(3000) + tail;
            assert!(p(&src).is_err(), "{unit} aurait dû être refusé");
        }
        for post in ["[1]", "(1)", ".a", ".m()"] {
            assert!(p(&("x".to_string() + &post.repeat(3000))).is_err(), "{post}");
        }
        // Équilibré et juste sous la borne : accepté, sans déborder.
        let n = MAX_DEPTH as usize - 1;
        let worst = "a ou a et a = a + a - a * (".repeat(n) + "1" + &")".repeat(n);
        let _ = p(&worst);
        assert!(p(&("(".repeat(n) + "1" + &")".repeat(n))).is_ok());
    }

    #[test]
    fn notation_mathematique() {
        ok("2x", "(Mul 2 x)");
        ok("2x²", "(Mul 2 (Pow x 2))");
        ok("1/2x", "(Div 1 (Mul 2 x))");
        ok("3x + 1", "(Add (Mul 3 x) 1)");
        ok("-2x", "(Neg (Mul 2 x))");
        ok("2(x + 1)", "(Mul 2 (Add x 1))");
        ok("(x + 1)(x - 1)", "(Mul (Add x 1) (Sub x 1))");
        ok("f(x)(y)", "<f(x)>(y)");
        ok("sin(x)cos(x)", "(Mul sin(x) cos(x))");
        ok("x²y", "(Mul (Pow x 2) y)");
        ok("x⁻¹", "(Pow x -1)");
        ok("xⁿ⁺¹", "(Pow x (Add n 1))");
        ok("2^3^2", "(Pow 2 (Pow 3 2))");
        ok("√2", "√(2)");
        ok("2√2", "(Mul 2 √(2))");
        ok("√x²", "√((Pow x 2))");
        ok("∛8", "∛(8)");
        ok("|x - 1|", "abs((Sub x 1))");
        ok("|a - |b||", "abs((Sub a abs(b)))");
        ok("⌊x⌋ + ⌈y⌉", "(Add plancher(x) plafond(y))");
        ok("n!", "!(n)");
        ok("-3!", "(Neg !(3))");
        ok("30°", "°(30)");
        ok("Aᵀ", "transposee(A)");
        ok("a × b", "(Croix a b)");
        ok("a · b ÷ c", "(Div (Mul a b) c)");
        ok("x ≤ 2", "(Le x 2)");
        ok("x ≠ 2", "(Ne x 2)");
        ok("x ∈ A", "(In x A)");
        ok("x ∉ A", "(NotIn x A)");
        ok("½", "#1/2");
        ok("-¾", "#-3/4");
        ok("123456789012345678901234567890", "#123456789012345678901234567890");
        ok("sin²(x)", "(Pow sin(x) 2)");
        ok("sin⁻¹(x)", "asin(x)");
        ok("m[1, 2]", "m[[1 2]]");
        ok("2πr", "(Mul (Mul 2 π) r)");
        ok("πr²", "(Mul π (Pow r 2))");
        ok("e^x", "(Pow e x)");
        assert!(p("2 x").is_err());
    }
}
