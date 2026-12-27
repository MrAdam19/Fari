//! Parser d'instructions : jetons du lexer → `Stmt`. Les expressions sont dans
//! `expr.rs`, sur la même structure `Parser`.
//!
//! Un en-tête (`si`, `in quant`, `por cadhuna`, `de`, `savir`, `archet`,
//! `selon`, `assaier`) est suivi soit d'une instruction sur la même ligne après
//! `:`, soit d'un bloc terminé par `ci fine`. Les mots-clés sont contextuels :
//! suivis de `<-`, ce sont des variables comme les autres.

use crate::ast::*;
use crate::error::{FariError, FariResult};
use crate::expr;
use crate::lexer::{is_command, lex, Tok, Token};

/// Analyse une source complète.
pub fn parse(src: &str) -> FariResult<Vec<Stmt>> {
    parse_dans(src, &mut crate::typage::Session::default())
}

/// Analyse une entrée qui suit celles que `session` a déjà vues (REPL,
/// shell interactif) : une variable typée dans une entrée l'est encore dans
/// les suivantes.
pub fn parse_dans(src: &str, session: &mut crate::typage::Session) -> FariResult<Vec<Stmt>> {
    let toks = lex(src);
    let mut programme = Parser::new(src, &toks, 1, 0).program()?;
    // Entiers typés : opérations sur 64 bits (voir `typage`).
    crate::typage::annoter_dans(&mut programme, session);
    Ok(programme)
}

/// La source s'arrête-t-elle au milieu d'un bloc (`ci fine` manquant) ? Pour le
/// mode interactif, qui doit alors attendre la suite.
pub fn block_left_open(src: &str) -> FariResult<bool> {
    let toks = lex(src);
    let mut parser = Parser::new(src, &toks, 1, 0);
    match parser.program() {
        Ok(_) => Ok(false),
        Err(_) if parser.left_open => Ok(true),
        Err(e) => Err(e),
    }
}

/// Le mode interactif doit-il lire une ligne de plus ? Bloc sans `ci fine`,
/// crochet ouvert, ligne qui finit par un opérateur, `$(` sans `)`, commande
/// `$ …` incomplète. `None` si la source ne se laisse pas analyser.
pub fn wants_more(src: &str) -> Option<bool> {
    let toks = lex(src);
    let mut depth = 0i64;
    for t in &toks {
        match &t.kind {
            Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBracket | Tok::RBrace => depth -= 1,
            _ => {}
        }
    }
    if depth > 0 { return Some(true); }
    let fin = toks.iter().rposition(|t| !matches!(t.kind, Tok::Newline | Tok::Eof)).map_or(0, |p| p + 1);
    let last = toks[..fin].last();
    let open_end = match last.map(|t| &t.kind) {
        Some(Tok::Percent) if crate::lexer::pourcentage_final(&toks[..fin]) => false,
        Some(Tok::Capture { closed, .. }) => !closed,
        // Texte `"""…` pas encore fermé : la suite est sur les lignes suivantes.
        Some(Tok::Str(s)) => s.triple && !s.terminated,
        Some(Tok::Shell(cmd)) => crate::shell::syntaxe::analyser(cmd) == Err(crate::shell::syntaxe::Erreur::Incomplete),
        Some(Tok::Plus | Tok::Minus | Tok::Star | Tok::StarStar | Tok::Slash | Tok::SlashSlash | Tok::Percent | Tok::PlusMoins
            | Tok::Eq | Tok::EqEq | Tok::NotEq | Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge
            | Tok::Arrow | Tok::OpArrow(_) | Tok::Comma | Tok::DotDot) => true,
        Some(Tok::Ident(w)) => matches!(w.as_str(), "et" | "ou" | "non"),
        _ => false,
    };
    if open_end { return Some(true); }
    block_left_open(src).ok()
}

pub(crate) struct Parser<'t> {
    pub(crate) src: &'t str,
    /// Se termine toujours par `Eof`.
    pub(crate) toks: &'t [Token],
    pub(crate) pos: usize,
    /// Ligne donnée aux nœuds créés : celle où commence l'instruction.
    pub(crate) line: usize,
    /// Imbrication courante, blocs et expressions confondus.
    pub(crate) depth: u32,
    /// Ce qui, en plus de `ci fine`, termine le bloc en cours.
    stop: Stop,
    /// Un bloc s'est terminé par la fin du fichier au lieu de `ci fine`.
    left_open: bool,
}

/// Mot qui ouvre la section suivante d'une instruction à plusieurs blocs.
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    Nothing,
    Altresi,
    Selon,
    Assaier,
}

impl<'t> Parser<'t> {
    pub(crate) fn new(src: &'t str, toks: &'t [Token], line: usize, depth: u32) -> Self {
        Parser { src, toks, pos: 0, line, depth, stop: Stop::Nothing, left_open: false }
    }

    // ─── Reconnaissance ────────────────────────────────────────────────────

    /// Le jeton courant est le mot-clé `w`, et non une variable de ce nom.
    fn keyword(&self, w: &str) -> bool {
        self.is_word(w) && !matches!(self.at(1).kind, Tok::Arrow | Tok::OpArrow(_))
    }

    /// Mot-clé suivi d'un blanc puis d'autre chose sur la ligne (`dist x`, mais
    /// ni `dist(x)` ni `dist` seul).
    fn keyword_then(&self, w: &str) -> bool {
        let next = self.at(1);
        self.keyword(w) && next.space_before && !matches!(next.kind, Tok::Newline | Tok::Eof)
    }

    fn words(&self, ws: &[&str]) -> bool {
        ws.iter().enumerate().all(|(i, w)| self.at(i).is_word(w))
    }

    /// Le mot courant est seul dans son en-tête : `assaier`, `autrement:`.
    fn header_alone(&self, width: usize) -> bool {
        matches!(self.at(width).kind, Tok::Colon | Tok::Newline | Tok::Eof)
    }

    /// Nombre de jetons de `ci fine` / `fin` (point final admis), seul sur sa ligne.
    fn block_end(&self) -> Option<usize> {
        let words = if self.words(&["ci", "fine"]) { 2 } else if self.is_word("fin") { 1 } else { return None };
        let width = words + usize::from(self.at(words).kind == Tok::Dot);
        matches!(self.at(width).kind, Tok::Newline | Tok::Eof).then_some(width)
    }

    /// Mot seul sur sa ligne, point final admis (`cessar`, `avant.`).
    fn lone_word(&self, w: &str) -> Option<usize> {
        if !self.is_word(w) { return None; }
        let width = 1 + usize::from(self.at(1).kind == Tok::Dot);
        matches!(self.at(width).kind, Tok::Newline | Tok::Eof).then_some(width)
    }

    fn at_stop(&self, stop: Stop) -> bool {
        match stop {
            Stop::Nothing => false,
            Stop::Altresi => self.keyword("altresi") && (self.header_alone(1) || self.at(1).is_word("si")),
            Stop::Selon => self.keyword_then("cas") || self.at_default(),
            Stop::Assaier => self.words(&["si", "damno"]) || self.finally_width().is_some(),
        }
    }

    fn at_default(&self) -> bool {
        ["autrement", "sinon", "defaut"].iter().any(|w| self.is_word(w)) && self.header_alone(1)
    }

    fn finally_width(&self) -> Option<usize> {
        let width = if self.is_word("finalement") { 1 } else if self.words(&["en", "fin"]) { 2 } else { return None };
        self.header_alone(width).then_some(width)
    }

    fn name(&mut self, syntax: &str) -> FariResult<String> {
        match self.peek() {
            Tok::Ident(n) => { self.pos += 1; Ok(n.clone()) }
            _ => Err(self.err(syntax)),
        }
    }

    // ─── Blocs ─────────────────────────────────────────────────────────────

    fn program(&mut self) -> FariResult<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            while self.eat(&Tok::Newline) {}
            if *self.peek() == Tok::Eof { return Ok(out); }
            // `ci fine` en trop : toléré.
            if let Some(width) = self.block_end() { self.pos += width; continue; }
            out.push(self.statement()?);
            self.end_line()?;
        }
    }

    /// Fin d'instruction. Un `:` final superflu est toléré.
    fn end_line(&mut self) -> FariResult<()> {
        if *self.peek() == Tok::Colon && matches!(self.at(1).kind, Tok::Newline | Tok::Eof) { self.pos += 1; }
        if self.at_line_end() { Ok(()) } else { Err(self.unexpected()) }
    }

    /// Instructions jusqu'à `ci fine` ou `stop` (laissés en place). La fin du
    /// fichier avant `ci fine` est une erreur : le bloc avalerait toute la
    /// suite du fichier.
    fn block(&mut self, stop: Stop) -> FariResult<Vec<Stmt>> {
        let outer = std::mem::replace(&mut self.stop, stop);
        // Ligne de l'en-tête (le jeton avant la fin de ligne).
        let debut = self.toks[self.pos.saturating_sub(1)].line;
        let body = self.nested(|p| {
            let mut out = Vec::new();
            loop {
                while p.eat(&Tok::Newline) {}
                if *p.peek() == Tok::Eof {
                    return Err(p.non_ferme(debut));
                }
                if p.block_end().is_some() || p.at_stop(stop) {
                    return Ok(out);
                }
                out.push(p.statement()?);
                p.end_line()?;
            }
        });
        self.stop = outer;
        body
    }

    /// Suite d'un en-tête : `: instruction` sur la même ligne (→ vrai), ou bloc.
    fn body(&mut self, stop: Stop) -> FariResult<(Vec<Stmt>, bool)> {
        let colon = self.eat(&Tok::Colon);
        if self.at_line_end() { return Ok((self.block(stop)?, false)); }
        if !colon { return Err(self.unexpected()); }
        Ok((vec![self.nested(Self::statement)?], true))
    }

    /// `body`, puis le `ci fine` du bloc.
    fn closed_body(&mut self) -> FariResult<Vec<Stmt>> {
        let (body, inline) = self.body(Stop::Nothing)?;
        if !inline { self.close(); }
        Ok(body)
    }

    /// Bloc ouvert ligne `debut` que la fin du fichier atteint avant son
    /// `ci fine` (le mode interactif attend alors la suite).
    fn non_ferme(&mut self, debut: usize) -> FariError {
        self.left_open = true;
        FariError::at("bloc sans « ci fine » : il irait jusqu'à la fin du fichier. Fermez-le par « ci fine ».", debut)
    }

    fn close(&mut self) {
        if let Some(width) = self.block_end() { self.pos += width; }
    }

    // ─── Instructions ──────────────────────────────────────────────────────

    /// Une instruction ; laisse la fin de ligne en place.
    fn statement(&mut self) -> FariResult<Stmt> {
        self.line = self.at(0).line;
        if let Tok::Shell(cmd) = self.peek() {
            let cmd = cmd.clone();
            if cmd.is_empty() { return Err(self.err("« $ » seul : une commande est attendue")); }
            crate::shell::verifier_syntaxe(&cmd).map_err(|m| self.err(format!("$ {cmd} : {m}")))?;
            self.pos += 1;
            return Ok(Stmt::Shell { cmd, line: self.line });
        }
        let Tok::Ident(word) = self.peek() else { return self.assignment_or_expr() };
        match word.as_str() {
            "dist" | "dire" if self.keyword_then(word) => self.print(),
            "quet" | "que" | "soit" if self.keyword_then(word) => self.declaration(),
            "returnar" | "rendre" if self.lone_word(word) == Some(1) => {
                self.pos += 1;
                Ok(Stmt::Return { value: None, line: self.line })
            }
            "returnar" | "rendre" if self.keyword_then(word) => {
                let line = self.line;
                self.pos += 1;
                Ok(Stmt::Return { value: Some(self.value()?), line })
            }
            "lever" if self.lone_word(word) == Some(1) => {
                self.pos += 1;
                Ok(Stmt::Raise { expr: Expr::Str("Erreur levée.".to_string()), line: self.line })
            }
            "lever" if self.keyword_then(word) => {
                let line = self.line;
                self.pos += 1;
                Ok(Stmt::Raise { expr: self.expr()?.0, line })
            }
            "cessar" if self.lone_word(word).is_some() => {
                self.pos += self.lone_word(word).unwrap_or(1);
                Ok(Stmt::Break { line: self.line })
            }
            "avant" if self.lone_word(word).is_some() => {
                self.pos += self.lone_word(word).unwrap_or(1);
                Ok(Stmt::Continue { line: self.line })
            }
            "global" | "partout" if self.keyword_then(word) => self.global(),
            "querre" if self.keyword_then(word) => self.import(),
            "si" if self.words(&["si", "damno"]) => Err(self.err("« si damno » sans « assaier »")),
            "si" if self.keyword_then(word) || self.at(1).kind == Tok::LParen => self.if_stmt(),
            "altresi" if self.at_stop(Stop::Altresi) => Err(self.err("« altresi » sans « si »")),
            "in" if self.at(1).is_word("quant") => self.while_stmt(),
            "por" if self.at(1).is_word("cadhuna") => self.foreach(),
            "de" if self.keyword_then(word) && matches!(self.at(1).kind, Tok::Ident(_)) => self.range(),
            "savir" if self.keyword_then(word) && matches!(self.at(1).kind, Tok::Ident(_)) => self.function(),
            "archet" if self.keyword_then(word) => self.class(),
            "selon" if self.keyword_then(word) => self.switch(),
            "assaier" if self.header_alone(1) => self.try_stmt(),
            "symboles" | "symbole" | "inconnues" | "inconnue"
                if self.keyword_then(word) && matches!(self.at(1).kind, Tok::Ident(_))
                    && matches!(self.at(2).kind, Tok::Comma | Tok::Newline | Tok::Eof) => self.symbols(),
            _ => self.assignment_or_expr(),
        }
    }

    /// `symboles x, y` : `quet x, y <- symboles("x y")`.
    fn symbols(&mut self) -> FariResult<Stmt> {
        const SYNTAX: &str = "Syntaxe : symboles <nom>[, <nom>...]";
        let line = self.line;
        self.pos += 1;
        let mut names = vec![self.name(SYNTAX)?];
        while self.eat(&Tok::Comma) { names.push(self.name(SYNTAX)?); }
        if !self.at_line_end() { return Err(self.err(SYNTAX)); }
        let value = Expr::Call { name: "symboles".to_string(), args: vec![Expr::Str(names.join(" "))], line };
        Ok(if names.len() > 1 {
            Stmt::Unpack { names, value, line }
        } else {
            Stmt::VarDecl { name: names.swap_remove(0), type_ann: None, value: Some(value), line }
        })
    }

    fn print(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        Ok(Stmt::Print { expr: self.expr()?.0, line })
    }

    /// Valeur affectée ou renvoyée : une expression, une lambda à bloc
    /// (`savir(x):` … `ci fine`), ou rien (`nul`).
    fn value(&mut self) -> FariResult<Expr> {
        if self.at_line_end() { return Ok(Expr::Null); }
        if !self.at_block_lambda() { return Ok(self.expr()?.0); }
        self.pos += 1;
        let params = self.params()?;
        let ret_type = self.ret_type()?.map(Box::new);
        let body = self.closed_body()?;
        Ok(Expr::Lambda { params, ret_type, body })
    }

    fn at_block_lambda(&self) -> bool {
        self.lambda_colon().is_some_and(|c| matches!(self.toks[c + 1].kind, Tok::Newline | Tok::Eof))
    }

    /// `quet x <- v`, `quet x`, `quet a, b <- v`, `quet x: type <- v`
    fn declaration(&mut self) -> FariResult<Stmt> {
        const SYNTAX: &str = "Syntaxe : quet <nom>[, <nom>...] <- <valeur>";
        const SYNTAX_TYPE: &str = "Syntaxe : quet <nom>: <type> <- <valeur> (une variable typée a une valeur de départ)";
        let line = self.line;
        self.pos += 1;
        let mut names = vec![self.name(SYNTAX)?];
        if self.eat(&Tok::Colon) {
            let type_ann = self.type_text().map_err(|_| self.err(SYNTAX_TYPE))?;
            let type_ann = self.type_parametre(type_ann)?;
            if type_ann.is_empty() || !self.eat(&Tok::Arrow) || self.at_line_end() {
                return Err(self.err(SYNTAX_TYPE));
            }
            let value = self.value()?;
            return Ok(Stmt::VarDecl { name: names.swap_remove(0), type_ann: Some(type_ann), value: Some(value), line });
        }
        while self.eat(&Tok::Comma) { names.push(self.name(SYNTAX)?); }
        if !self.eat(&Tok::Arrow) {
            if names.len() > 1 || !self.at_line_end() { return Err(self.err(SYNTAX)); }
            return Ok(Stmt::VarDecl { name: names.swap_remove(0), type_ann: None, value: None, line });
        }
        let value = self.value()?;
        Ok(if names.len() > 1 {
            Stmt::Unpack { names, value, line }
        } else {
            Stmt::VarDecl { name: names.swap_remove(0), type_ann: None, value: Some(value), line }
        })
    }

    fn global(&mut self) -> FariResult<Stmt> {
        const SYNTAX: &str = "Syntaxe : global <nom>[, <nom>...]";
        self.pos += 1;
        let mut names = vec![self.name(SYNTAX)?];
        while self.eat(&Tok::Comma) { names.push(self.name(SYNTAX)?); }
        Ok(Stmt::Global { names, line: self.line })
    }

    /// `querre "mod"`, `querre "mod" comme M`, `querre a, b de "mod"`. Le nom du
    /// module est pris tel quel, avec ou sans guillemets.
    fn import(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        let from = self.pos;
        while !self.at_line_end() { self.pos += 1; }
        let rest = &self.toks[from..self.pos];
        let raw = |toks: &[Token]| match (toks.first(), toks.last()) {
            (Some(a), Some(b)) => self.src[a.start..b.end].trim_matches('"').trim_matches('\'').to_string(),
            _ => String::new(),
        };
        let split = |w: &str| rest.iter().position(|t| t.is_word(w)).filter(|&i| i > 0);
        // Nom sans guillemets : les morceaux doivent se toucher (`a/b.fari`).
        let joined = |toks: &[Token]| !toks.is_empty() && toks.windows(2).all(|w| w[0].end == w[1].start);
        let bad = "Syntaxe : querre \"mod\" [comme M]  ou  querre a, b de \"mod\"";
        if let Some(i) = split("de") {
            let mut only = Vec::new();
            for (k, t) in rest[..i].iter().enumerate() {
                match &t.kind {
                    Tok::Ident(n) if k % 2 == 0 => only.push(n.clone()),
                    Tok::Comma if k % 2 == 1 => {}
                    _ => return Err(self.err(bad)),
                }
            }
            if i % 2 == 0 || !joined(&rest[i + 1..]) { return Err(self.err(bad)); }
            return Ok(Stmt::Import { module: raw(&rest[i + 1..]), alias: None, only: Some(only), line });
        }
        if let Some(i) = split("comme") {
            if !joined(&rest[..i]) || !joined(&rest[i + 1..]) { return Err(self.err(bad)); }
            return Ok(Stmt::Import { module: raw(&rest[..i]), alias: Some(raw(&rest[i + 1..])), only: None, line });
        }
        if !joined(rest) { return Err(self.err(bad)); }
        Ok(Stmt::Import { module: raw(rest), alias: None, only: None, line })
    }

    fn if_stmt(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        let cond = self.expr()?.0;
        let (body, mut inline) = self.body(Stop::Altresi)?;
        let mut branches = vec![(cond, body)];
        let mut else_body = None;
        loop {
            // Après `si x: y` sur une ligne, `altresi` peut suivre à la ligne —
            // sauf s'il revient au bloc `si` qui nous contient.
            let here = self.pos;
            if inline { while self.eat(&Tok::Newline) {} }
            if !self.at_stop(Stop::Altresi) || (inline && self.stop == Stop::Altresi) {
                self.pos = here;
                break;
            }
            if else_body.is_some() { return Err(self.err("« altresi » après « altresi »")); }
            self.line = self.at(0).line;
            self.pos += 1;
            if self.is_word("si") {
                self.pos += 1;
                let cond = self.expr()?.0;
                let (body, one_line) = self.body(Stop::Altresi)?;
                branches.push((cond, body));
                inline = one_line;
            } else {
                let (body, one_line) = self.body(Stop::Altresi)?;
                else_body = Some(body);
                inline = one_line;
            }
        }
        if !inline { self.close(); }
        Ok(Stmt::If { branches, else_body, line })
    }

    fn while_stmt(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 2;
        let cond = self.expr()?.0;
        Ok(Stmt::While { cond, body: self.closed_body()?, line })
    }

    fn foreach(&mut self) -> FariResult<Stmt> {
        const SYNTAX: &str = "Syntaxe : por cadhuna <var>[, <var>...] in <collection>";
        let line = self.line;
        self.pos += 2;
        let mut vars = vec![self.name(SYNTAX)?];
        while self.eat(&Tok::Comma) { vars.push(self.name(SYNTAX)?); }
        if !self.is_word("in") { return Err(self.err(SYNTAX)); }
        self.pos += 1;
        let iter_expr = self.expr()?.0;
        Ok(Stmt::ForEach { vars, iter_expr, body: self.closed_body()?, line })
    }

    fn range(&mut self) -> FariResult<Stmt> {
        const SYNTAX: &str = "Syntaxe : de <var> <- <debut> jusques a <fin>";
        let line = self.line;
        self.pos += 1;
        let var = self.name(SYNTAX)?;
        // `de i: entier <- …` : un entier typé, seule annotation permise.
        let typee = self.eat(&Tok::Colon);
        if typee {
            let t = self.type_text()?;
            if t != "entier" {
                return Err(self.err(format!(
                    "La variable d'une boucle « de » ne s'annote que « entier » : de {var}: entier <- <debut> jusques a <fin> (reçu « {t} »).")));
            }
        }
        if !self.eat(&Tok::Arrow) { return Err(self.err(SYNTAX)); }
        let start = self.expr()?.0;
        if !self.words(&["jusques", "a"]) { return Err(self.err(SYNTAX)); }
        self.pos += 2;
        let end = self.expr()?.0;
        let step = if self.is_word("pas") {
            self.pos += 1;
            Some(self.expr()?.0)
        } else {
            None
        };
        Ok(Stmt::ForRange { var, typee, start, end, step, body: self.closed_body()?, line })
    }

    /// `savir nom(params):` et son corps. Un corps sur une ligne qui n'est
    /// qu'une expression est la valeur renvoyée, comme pour une lambda.
    fn function(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        let name = self.name("Syntaxe savir invalide")?;
        if *self.peek() != Tok::LParen { return Err(self.err("Syntaxe savir invalide")); }
        let params = self.params()?;
        let ret_type = self.ret_type()?;
        let (mut body, inline) = self.body(Stop::Nothing)?;
        if !inline {
            self.close();
        } else if let [Stmt::Expr { .. }] = body.as_slice() {
            if let Some(Stmt::Expr { expr, line }) = body.pop() {
                body.push(Stmt::Return { value: Some(expr), line });
            }
        }
        Ok(Stmt::FuncDef { name, params, ret_type, body, line })
    }

    /// `rend <type>` après les paramètres : type du résultat d'une fonction.
    pub(crate) fn ret_type(&mut self) -> FariResult<Option<String>> {
        if !self.is_word("rend") { return Ok(None); }
        let Tok::Ident(t) = &self.at(1).kind else {
            return Err(self.err("Syntaxe : savir <nom>(<paramètres>) rend <type>:"));
        };
        let t = t.clone();
        let debut = self.at(1).start;
        self.pos += 2;
        if *self.peek() == Tok::LBracket {
            // `rend liste[entier]` : le texte entier, jusqu'au crochet fermant.
            let mut fin = self.at(0).end;
            let mut profondeur = 0usize;
            while !self.at_line_end() {
                match self.peek() {
                    Tok::LBracket => profondeur += 1,
                    Tok::RBracket => profondeur = profondeur.saturating_sub(1),
                    _ => {}
                }
                fin = self.at(0).end;
                self.pos += 1;
                if profondeur == 0 { break; }
            }
            return Ok(Some(self.type_parametre(self.src[debut..fin].to_string())?));
        }
        Ok(Some(t))
    }

    /// `(nom[: type][= défaut], …)`, parenthèses comprises.
    pub(crate) fn params(&mut self) -> FariResult<Vec<Param>> {
        self.pos += 1;
        let mut params = Vec::new();
        while !self.eat(&Tok::RParen) {
            let Tok::Ident(name) = self.peek() else {
                return Err(self.err(format!("Paramètre invalide : '{}'.", self.at(0).text(self.src))));
            };
            self.pos += 1;
            let type_ann = match self.eat(&Tok::Colon) {
                true => {
                    let t = self.type_text()?;
                    Some(self.type_parametre(t)?)
                }
                false => None,
            };
            let default = if self.eat(&Tok::Eq) || self.eat(&Tok::Arrow) { Some(self.item()?.0) } else { None };
            params.push(Param { name: name.clone(), type_ann, default });
            if !self.eat(&Tok::Comma) && *self.peek() != Tok::RParen { return Err(self.unexpected()); }
        }
        Ok(params)
    }

    /// Annotation de type : le texte jusqu'à `,`, `=`, `<-` ou `)`.
    fn type_text(&mut self) -> FariResult<String> {
        let start = self.at(0).start;
        let mut end = start;
        // Entre crochets (`dict[texte, entier]`), la virgule fait partie du type.
        let mut crochets = 0usize;
        while crochets > 0 || !matches!(self.peek(), Tok::Comma | Tok::Eq | Tok::Arrow | Tok::RParen) {
            if self.at_line_end() { return Err(self.unexpected()); }
            match self.peek() {
                Tok::LBracket => crochets += 1,
                Tok::RBracket => crochets = crochets.saturating_sub(1),
                _ => {}
            }
            end = self.at(0).end;
            self.pos += 1;
        }
        Ok(self.src[start..end].to_string())
    }

    /// Annotation à crochets : `liste[T]` et les listes imbriquées
    /// (`liste[liste[T]]`…, 63 niveaux au plus), T = `entier`, `reel`,
    /// `bool` ou `texte`, et `dict[texte, V]`, V = T ou une liste typée,
    /// sont rangées sous une forme fixe ; les autres types paramétrés
    /// (`liste[nombre]`, `liste[liste]`, `dict[entier, texte]`) ne sont pas
    /// pris en charge : refus clair, au lieu d'une annotation qu'aucune
    /// valeur ne pourrait satisfaire.
    fn type_parametre(&self, t: String) -> FariResult<String> {
        use fari_commun::types_liste::{RefusType, TypeConteneur, TypeListe};
        let Some(i) = t.find('[') else { return Ok(t) };
        let range: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        let quoi = t[..i].trim_end();
        Err(self.err(match TypeConteneur::lire(&range) {
            Ok(Some(type_conteneur)) => {
                crate::listes_typees::noter(type_conteneur);
                return Ok(type_conteneur.annotation().into_owned());
            }
            Err(RefusType::SansElements) if quoi == "dict" => format!(
                "Le type « {t} » n'est pas pris en charge : écrivez le type des éléments (dict[texte, liste[entier]]…), ou « dict »."),
            Err(RefusType::SansElements) => format!(
                "Le type « {t} » n'est pas pris en charge : écrivez le type des éléments (liste[liste[entier]]…), ou « liste »."),
            Err(RefusType::TropDeNiveaux) => format!(
                "Le type « {t} » a trop de niveaux ({} au plus).", TypeListe::PROFONDEUR_MAX),
            Err(RefusType::SansValeurs) => format!(
                "Le type « {t} » n'est pas pris en charge : écrivez le type des clés et celui des valeurs (dict[texte, entier]…), ou « dict »."),
            Err(RefusType::ClesPasTextes) => format!(
                "Le type « {t} » n'est pas pris en charge : les clés sont des textes, écrivez « dict[texte, {} ».",
                t.split_once(',').map_or("", |(_, v)| v.trim_start())),
            Err(RefusType::DictDansDict) => format!(
                "Le type « {t} » n'est pas pris en charge : un dictionnaire typé ne contient pas de dictionnaire ; annotez « dict »."),
            Err(RefusType::NonPrisEnCharge) | Ok(None) => format!(
                "Le type « {t} » n'est pas encore pris en charge : annotez « {quoi} », sans le type des éléments."),
        }))
    }

    /// Seules les méthodes comptent dans le corps d'un archet.
    fn class(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        let name = self.name("Syntaxe : archet <Nom>")?;
        self.eat(&Tok::Colon);
        if !self.at_line_end() { return Err(self.unexpected()); }
        let methods = self.block(Stop::Nothing)?.into_iter()
            .filter_map(|s| match s {
                Stmt::FuncDef { name, params, ret_type, body, .. } => Some(MethodDef { name, params, ret_type, body }),
                _ => None,
            })
            .collect();
        self.close();
        Ok(Stmt::ClassDef { name, methods, line })
    }

    fn switch(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        let subject = self.expr()?.0;
        self.end_line()?;
        let mut branches = Vec::new();
        let mut else_body = None;
        loop {
            while self.eat(&Tok::Newline) {}
            self.line = self.at(0).line;
            let is_case = self.keyword_then("cas");
            if *self.peek() == Tok::Eof || self.block_end().is_some() { break; }
            if !is_case && !self.at_default() || else_body.is_some() {
                return Err(self.err("selon : « cas », « autrement » (en dernier) ou « ci fine » attendu"));
            }
            self.pos += 1;
            let mut values = Vec::new();
            while is_case && *self.peek() != Tok::Colon && !self.at_line_end() {
                values.push(self.item()?.0);
                if !self.eat(&Tok::Comma) { break; }
            }
            let (body, inline) = self.body(Stop::Selon)?;
            if inline { self.end_line()?; }
            if is_case {
                branches.push((selon_cond(&subject, values), body));
            } else {
                else_body = Some(body);
            }
        }
        if self.block_end().is_none() {
            return Err(self.non_ferme(line));
        }
        self.close();
        Ok(Stmt::If { branches, else_body, line })
    }

    fn try_stmt(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        self.pos += 1;
        self.end_line()?;
        let body = self.block(Stop::Assaier)?;
        let mut handlers = Vec::new();
        let mut finally_body = None;
        loop {
            while self.eat(&Tok::Newline) {}
            self.line = self.at(0).line;
            if finally_body.is_none() && self.words(&["si", "damno"]) {
                // Le premier attrape toute erreur : un second ne serait
                // jamais exécuté.
                if !handlers.is_empty() {
                    return Err(self.err("assaier : un seul « si damno » par bloc (le premier attrape toutes les erreurs)"));
                }
                self.pos += 2;
                let err_var = match self.peek() {
                    Tok::Ident(n) => { self.pos += 1; Some(n.clone()) }
                    _ => None,
                };
                let (body, inline) = self.body(Stop::Assaier)?;
                if inline { self.end_line()?; }
                handlers.push(CatchHandler { err_var, body });
            } else if let (None, Some(width)) = (&finally_body, self.finally_width()) {
                self.pos += width;
                let (body, inline) = self.body(Stop::Nothing)?;
                if inline { self.end_line()?; }
                finally_body = Some(body);
            } else {
                break;
            }
        }
        if *self.peek() == Tok::Eof {
            return Err(self.non_ferme(line));
        }
        if self.block_end().is_none() {
            return Err(self.err("assaier : « ci fine » attendu"));
        }
        self.close();
        Ok(Stmt::Try { body, handlers, finally_body, line })
    }

    /// `cible <- v`, `cible op<- v`, une commande du navigateur, ou une expression.
    fn assignment_or_expr(&mut self) -> FariResult<Stmt> {
        let line = self.line;
        if let Some(stmt) = self.command()? { return Ok(stmt); }
        // Un nom nu est toujours une cible, même si c'est un mot-clé.
        let left = match (self.peek(), &self.at(1).kind) {
            (Tok::Ident(n), Tok::Arrow | Tok::OpArrow(_)) => { self.pos += 1; Expr::Ident(n.clone()) }
            _ => self.expr()?.0,
        };
        let op = match self.peek() {
            Tok::Arrow => None,
            Tok::OpArrow(op) => Some(op.clone()),
            _ => return Ok(Stmt::Expr { expr: left, line }),
        };
        // `cible op<- v` ≡ `cible <- (cible op v)` : la cible est relue.
        let current = op.is_some().then(|| left.clone());
        let Some(target) = assign_target(left) else { return Err(self.err("Cible d'affectation invalide")) };
        self.pos += 1;
        let mut value = self.value()?;
        if let (Some(op), Some(current)) = (op, current) {
            value = Expr::BinOp { left: Box::new(current), op, right: Box::new(value) };
        }
        Ok(Stmt::Assign { target, value, line })
    }

    /// Sucre du navigateur : `visita "url"`, `clic "#b"`, `lit titre`. Argument
    /// guillemeté → expression (chaîne, interpolation) ; nu → texte tel quel.
    /// Pour une valeur, utiliser la forme fonction (`quet t <- lit("titre")`).
    fn command(&mut self) -> FariResult<Option<Stmt>> {
        let Tok::Ident(verb) = self.peek() else { return Ok(None) };
        if !is_command(verb, &self.src[self.at(0).end..]) { return Ok(None); }
        let line = self.line;
        self.pos += 1;
        let start = self.at(0).start;
        let mut end = start;
        while !self.at_line_end() {
            end = self.at(0).end;
            self.pos += 1;
        }
        // Une commande prolongée par `\` garde ce `\` dans son texte.
        let text = self.src[start..end].replace("\\\r\n", " ").replace("\\\n", " ");
        let args = split_bareword_args(&text).into_iter()
            .map(|arg| if arg.starts_with('"') { expr::parse(&arg, line, self.depth) } else { Ok(Expr::Str(arg)) })
            .collect::<FariResult<Vec<_>>>()?;
        let call = Expr::Call { name: verb.clone(), args, line };
        // `lit` est un verbe de requête : sa forme bareword lit et affiche.
        Ok(Some(if verb == "lit" { Stmt::Print { expr: call, line } } else { Stmt::Expr { expr: call, line } }))
    }
}

fn assign_target(e: Expr) -> Option<AssignTarget> {
    Some(match e {
        Expr::Ident(n) => AssignTarget::Variable(n),
        Expr::Index { obj, index } => AssignTarget::Index { obj: *obj, index: *index },
        Expr::Attr { obj, attr } => AssignTarget::Attribute { obj: *obj, attr },
        Expr::Slice { obj, start, end, step } => AssignTarget::Slice {
            obj: *obj,
            start: start.map(|e| *e),
            end: end.map(|e| *e),
            step: step.map(|e| *e),
        },
        _ => return None,
    })
}

/// Arguments d'une commande, séparés par des blancs hors guillemets doubles
/// (conservés : l'appelant les lit comme des expressions).
fn split_bareword_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c.is_whitespace() && !quoted {
            if !cur.is_empty() { args.push(std::mem::take(&mut cur)); }
            continue;
        }
        cur.push(c);
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => cur.extend(chars.next()),
            _ => {}
        }
    }
    if !cur.is_empty() { args.push(cur); }
    args
}

/// `cas a, b` → `sujet = a ou sujet = b`.
fn selon_cond(subject: &Expr, values: Vec<Expr>) -> Expr {
    values.into_iter()
        .map(|v| Expr::BinOp { left: Box::new(subject.clone()), op: BinOp::Eq, right: Box::new(v) })
        .reduce(|a, b| Expr::BinOp { left: Box::new(a), op: BinOp::Or, right: Box::new(b) })
        .unwrap_or(Expr::Bool(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> FariResult<Expr> {
        crate::expr::parse(src, 0, 0)
    }

    fn program(src: &str) -> FariResult<Vec<Stmt>> {
        super::parse(src)
    }

    #[test]
    fn comparaison_inferieur_avec_rhs_negatif() {
        // Avant correction : `.trim()` sur `parts[1]` effaçait l'espace qui
        // distingue `x < -5` (comparaison) de `x<-5` (flèche `<-` collée),
        // donc TOUT `<` suivi d'un négatif échouait, pas seulement `<-`.
        assert!(matches!(parse("x < -5"), Ok(Expr::BinOp { op: BinOp::Lt, .. })),
            "x < -5 doit parser comme une comparaison BinOp::Lt");
    }

    #[test]
    fn comparaison_superieur_avec_rhs_negatif_toujours_ok() {
        assert!(parse("x > -5").is_ok());
    }

    #[test]
    fn comparaison_inferieur_egal_avec_rhs_negatif_toujours_ok() {
        assert!(parse("x <= -5").is_ok());
    }

    #[test]
    fn litteral_i64_min_reste_entier() {
        // Avant correction : la magnitude positive (9223372036854775808)
        // dépasse i64::MAX, le parse "magnitude puis négation" échouait
        // silencieusement et repliait sur Expr::Float (perte de type).
        match parse("-9223372036854775808") {
            Ok(Expr::Int(n)) => assert_eq!(n, i64::MIN),
            other => panic!("attendu Expr::Int(i64::MIN), obtenu {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn expression_profondement_imbriquee_erreur_propre_pas_de_panique() {
        // parse_primary (chaîne d'attributs "a.b.c...") et parse_unary
        // (chaîne de moins unaires "----...5") s'auto-appellent directement,
        // hors du chemin normal parse_expr → parse_unary → … → parse_primary
        // — donc sans la garde de profondeur (MAX_EXPR_DEPTH), rien ne
        // bornait cette récursion. Une entrée assez longue faisait déborder
        // la pile (stack overflow ASAN, process aborted) au lieu de
        // renvoyer une FariError. Trouvé par cargo-fuzz (run d'1h),
        // minimisé avec `cargo fuzz tmin` : une chaîne de ~2000 points
        // chaînés.
        let dots = "a".to_string() + &".b".repeat(1000);
        assert!(parse(&dots).is_err(), "chaîne de points trop profonde doit renvoyer une erreur, pas paniquer");

        let minuses = "-".repeat(1000) + "5";
        assert!(parse(&minuses).is_err(), "chaîne de moins unaires trop profonde doit renvoyer une erreur, pas paniquer");
    }

    #[test]
    fn expression_moderement_imbriquee_toujours_ok() {
        // Pas de faux négatif introduit par la garde de profondeur : une
        // imbrication raisonnable (bien au-delà de ce qu'un script réel
        // écrirait à la main) doit toujours parser normalement.
        let dots = "a".to_string() + &".b".repeat(50);
        assert!(parse(&dots).is_ok());

        let minuses = "-".repeat(50) + "5";
        assert!(parse(&minuses).is_ok());

        let parens = "(".repeat(50) + "5" + &")".repeat(50);
        assert!(parse(&parens).is_ok());
    }

    #[test]
    fn nouveau_avec_parentheses_inversees_erreur_propre() {
        // Trouvé par cargo-fuzz (cible `fuzz/fuzz_targets/parser.rs`) dès la
        // première minute : "nouveau )(" a un ')' AVANT le '(' — `find('(')`
        // et `rfind(')')` trouvaient donc lparen > rparen, et
        // `rest[lparen+1..rparen]` paniquait ("byte range starts at X but
        // ends at Y") au lieu de renvoyer une FariError.
        assert!(parse("nouveau )(").is_err());
    }

    #[test]
    fn nouveau_affectation_avec_parentheses_inversees_pas_de_panique() {
        // Même bug que ci-dessus, mais dans `try_parse_new` (forme
        // instruction `var <- nouveau Classe(args)`, code dupliqué avec le
        // même défaut) — trouvé par un run de fuzzing plus long (30 min),
        // cas minimisé par `cargo fuzz tmin` : "x <- nouveau )(".
        let result = program("x <- nouveau )(");
        assert!(result.is_err(), "doit renvoyer une erreur, pas paniquer");
    }

    #[test]
    fn por_cadhuna_avec_caractere_multioctet_borne_fin_pas_de_panique() {
        // Même bug que ci-dessous, correctif incomplet la première fois :
        // vérifier `s.is_char_boundary(i)` seul ne suffit pas, il faut
        // aussi `s.is_char_boundary(i+4)` — sinon c'est la borne de FIN de
        // la slice `&s[i..i+4]` qui tombe au milieu d'un caractère
        // multi-octet et panique ("end byte index 4 is not a char
        // boundary"). Trouvé par une 2e passe de fuzzing (15 min) juste
        // après le premier correctif, minimisé avec `cargo fuzz tmin` :
        // "por cadhuna ('\0劀" (guillemet non fermé + octet nul + caractère
        // multi-octet, dans la branche `in_str` du scan).
        let result = program("por cadhuna ('\0劀");
        assert!(result.is_err(), "doit renvoyer une erreur de syntaxe, pas paniquer");
    }

    #[test]
    fn por_cadhuna_avec_caractere_multioctet_avant_in_pas_de_panique() {
        // find_keyword_in avançait octet par octet (bytes[i] as char) mais
        // testait ensuite `&s[i..i+4] == " in "` — une vraie slice `&str`,
        // qui exige des frontières de caractère valides. Un caractère
        // multi-octet (UTF-8) dans la ligne fait tomber `i` au milieu d'un
        // caractère → panique "byte index X is not a char boundary". Trouvé
        // par cargo-fuzz (run 30 min), minimisé avec `cargo fuzz tmin` :
        // "por cadhuna \u{19659}k" (pas de " in ", mais crash avant même
        // d'atteindre l'erreur de syntaxe attendue).
        let result = program("por cadhuna \u{19659}k");
        assert!(result.is_err(), "doit renvoyer une erreur de syntaxe, pas paniquer");
    }

    #[test]
    fn por_cadhuna_avec_caractere_multioctet_avant_in_toujours_ok() {
        // Même zone de code, cas valide : un caractère multi-octet avant le
        // " in " doit toujours être détecté correctement (pas de faux
        // négatif introduit par le correctif).
        let result = program("por cadhuna é in [1, 2]:\nci fine");
        assert!(result.is_ok(), "attendu Ok, obtenu {:?}", result.map(|_| ()));
    }

    // ── instructions ──

    #[track_caller]
    fn shape(src: &str, want: &str) {
        match program(src) {
            Ok(p) => assert_eq!(p.iter().map(show).collect::<Vec<_>>().join(" "), want, "source :\n{src}"),
            Err(e) => panic!("{} (ligne {:?})\nsource :\n{src}", e.message, e.line),
        }
    }

    /// Structure d'une instruction, sans le détail des expressions.
    fn show(s: &Stmt) -> String {
        let all = |b: &[Stmt]| b.iter().map(show).collect::<Vec<_>>().join(" ");
        match s {
            Stmt::Print { .. } => "dist".into(),
            Stmt::VarDecl { name, type_ann: Some(t), .. } => format!("quet {name}:{t}"),
            Stmt::VarDecl { name, value, .. } => match value {
                Some(Expr::Lambda { body, ret_type, .. }) => format!("quet {name} λ{}[{}]",
                    ret_type.as_deref().map(|t| format!("→{t}")).unwrap_or_default(), all(body)),
                Some(_) => format!("quet {name}"),
                None => format!("quet {name} _"),
            },
            Stmt::Assign { target, value, .. } => {
                let t = match target {
                    AssignTarget::Variable(n) => n.clone(),
                    AssignTarget::Index { .. } => "[]".into(),
                    AssignTarget::Attribute { attr, .. } => format!(".{attr}"),
                    AssignTarget::Slice { .. } => "[..]".into(),
                };
                match value {
                    Expr::Lambda { body, .. } => format!("{t}<-λ[{}]", all(body)),
                    Expr::BinOp { op, .. } => format!("{t}<-{op:?}"),
                    _ => format!("{t}<-"),
                }
            }
            Stmt::If { branches, else_body, .. } => format!("si{}{}",
                branches.iter().map(|(_, b)| format!("[{}]", all(b))).collect::<String>(),
                else_body.as_ref().map_or(String::new(), |b| format!("autre[{}]", all(b)))),
            Stmt::While { body, .. } => format!("quant[{}]", all(body)),
            Stmt::ForEach { vars, body, .. } => format!("por {}[{}]", vars.join(","), all(body)),
            Stmt::ForRange { var, step, body, .. } =>
                format!("de {var}{}[{}]", if step.is_some() { " pas" } else { "" }, all(body)),
            Stmt::FuncDef { name, params, ret_type, body, .. } => format!("savir {name}({}){}[{}]",
                params.iter().map(|p| p.name.clone() + p.type_ann.as_deref().map(|t| format!(":{t}")).as_deref().unwrap_or("")
                    + if p.default.is_some() { "=" } else { "" }).collect::<Vec<_>>().join(","),
                ret_type.as_deref().map(|t| format!("→{t}")).unwrap_or_default(), all(body)),
            Stmt::ClassDef { name, methods, .. } => format!("archet {name}[{}]",
                methods.iter().map(|m| format!("{}{}[{}]", m.name,
                    m.ret_type.as_deref().map(|t| format!("→{t}")).unwrap_or_default(), all(&m.body))).collect::<Vec<_>>().join(" ")),
            Stmt::Return { value, .. } => if value.is_some() { "rendre".into() } else { "rendre _".into() },
            Stmt::Break { .. } => "cessar".into(),
            Stmt::Continue { .. } => "avant".into(),
            Stmt::Try { body, handlers, finally_body, .. } => format!("assaier[{}]{}{}", all(body),
                handlers.iter().map(|h| format!("damno {}[{}]", h.err_var.as_deref().unwrap_or("_"), all(&h.body))).collect::<String>(),
                finally_body.as_ref().map_or(String::new(), |b| format!("enfin[{}]", all(b)))),
            Stmt::Import { module, alias, only, .. } => format!("querre {module}{}{}",
                alias.as_ref().map_or(String::new(), |a| format!(" comme {a}")),
                only.as_ref().map_or(String::new(), |o| format!(" seul {}", o.join(",")))),
            Stmt::Unpack { names, .. } => format!("quet {}", names.join(",")),
            Stmt::Raise { .. } => "lever".into(),
            Stmt::Global { names, .. } => format!("global {}", names.join(",")),
            Stmt::Expr { expr: Expr::Call { name, args, .. }, .. } => format!("{name}/{}", args.len()),
            Stmt::Expr { .. } => "expr".into(),
            Stmt::Shell { cmd, .. } => format!("$[{cmd}]"),
        }
    }

    #[track_caller]
    fn refuse(src: &str, needle: &str) {
        match program(src) {
            Ok(p) => panic!("aurait dû échouer : {:?}\nsource :\n{src}", p.iter().map(show).collect::<Vec<_>>()),
            Err(e) => assert!(e.message.contains(needle), "{}\nsource :\n{src}", e.message),
        }
    }

    #[test]
    fn conditions() {
        shape("si a:\n dist 1\naltresi si b:\n dist 2\naltresi:\n dist 3\n dist 4\nci fine\ndist 5", "si[dist][dist]autre[dist dist] dist");
        shape("si a\n dist 1\nfin.", "si[dist]");
        shape("si a: dist 1\ndist 2", "si[dist] dist");
        shape("si(a):\n dist 1\nci fine", "si[dist]");
        shape("si a == \":\"\n dist 1\nci fine\ndist 2", "si[dist] dist");
    }

    #[test]
    fn si_sur_une_ligne_et_altresi() {
        shape("si a: dist 1\naltresi si b: dist 2\naltresi: dist 3\ndist 4", "si[dist][dist]autre[dist] dist");
        // Dans une fonction, le `ci fine` de l'`altresi` ne ferme plus la fonction.
        shape("savir f():\n si a: dist 1\n altresi:\n  dist 2\n ci fine\n dist 3\nci fine\ndist 4",
              "savir f()[si[dist]autre[dist] dist] dist");
        // L'`altresi` du bloc extérieur n'est pas volé par le `si` sur une ligne.
        shape("si a:\n si b: dist 1\naltresi:\n dist 2\nci fine", "si[si[dist]]autre[dist]");
        shape("in quant x:\n si a: cessar\nci fine\ndist 1", "quant[si[cessar]] dist");
        shape("si a: si b:\n dist 1\nci fine\ndist 2", "si[si[dist]] dist");
    }

    #[test]
    fn boucles() {
        shape("in quant x < 3:\n x +<- 1\nci fine", "quant[x<-Add]");
        shape("por cadhuna k, v in d:\n avant\nci fine", "por k,v[avant]");
        shape("de i <- 1 jusques a 10 pas 2:\n dist i\nci fine", "de i pas[dist]");
        shape("de i <- 10 jusques a -1 pas -1: dist i\ndist 2", "de i pas[dist] dist");
        shape("por cadhuna x in [1, 2]: dist x\nin quant a: cessar", "por x[dist] quant[cessar]");
        refuse("por cadhuna in l:\nci fine", "Syntaxe : por cadhuna");
        refuse("de i jusques a 3:\nci fine", "Syntaxe : de");
    }

    #[test]
    fn fonctions_et_classes() {
        shape("savir f(a, b: entier = 2, c <- \"x, y\"):\n returnar a\nci fine", "savir f(a,b:entier=,c=)[rendre]");
        shape("savir f(x): x + 1\nsavir g(): dist 1", "savir f(x)[rendre] savir g()[dist]");
        shape("savir f(x: entier)\n returnar x\nci fine\ndist 1", "savir f(x:entier)[rendre] dist");
        shape("archet A:\n savir m(soi):\n  si x: returnar\n ci fine\n savir n(soi): 1\nci fine\ndist 1",
              "archet A[m[si[rendre _]] n[rendre]] dist");
        shape("quet f <- savir(x):\n dist x\n returnar x\nci fine\no.f <- savir():\n dist 1\nci fine",
              "quet f λ[dist rendre] .f<-λ[dist]");
        shape("savir f():\n returnar savir(x):\n  dist x\n ci fine\nci fine", "savir f()[rendre]");
        // Type du résultat : `rend <type>` (fonctions, méthodes, lambdas).
        shape("savir f(n: entier) rend entier:\n returnar n\nci fine", "savir f(n:entier)→entier[rendre]");
        shape("savir f(x) rend reel: x / 2\ndist 1", "savir f(x)→reel[rendre] dist");
        shape("archet A:\n savir m(soi) rend texte: \"a\"\nci fine", "archet A[m→texte[rendre]]");
        shape("quet f <- savir(x) rend entier:\n returnar x\nci fine", "quet f λ→entier[rendre]");
        shape("quet g <- savir(x) rend entier: x + 1", "quet g λ→entier[rendre]");
        refuse("savir f() rend:\nci fine", "rend <type>");
        refuse("savir f(1):\nci fine", "Paramètre invalide : '1'");
        refuse("savir f:\nci fine", "Syntaxe savir invalide");
        refuse("archet A(B):\nci fine", "inattendu");
    }

    #[test]
    fn selon() {
        shape("selon x:\n cas 1, 2: dist 1\n cas 3:\n  dist 2\n  dist 3\n autrement: dist 4\nci fine\ndist 5",
              "si[dist][dist dist]autre[dist] dist");
        shape("savir f():\n selon x:\n  cas 1:\n   dist 1\n  sinon:\n   dist 2\n ci fine\n dist 3\nci fine",
              "savir f()[si[dist]autre[dist] dist]");
        refuse("selon x:\n dist 1\nci fine", "« cas »");
        refuse("selon x:\n autrement: dist 1\n cas 2: dist 2\nci fine", "en dernier");
    }

    #[test]
    fn essais() {
        shape("assaier:\n dist 1\nsi damno: dist 3\nfinalement:\n dist 4\nci fine\ndist 5",
              "assaier[dist]damno _[dist]enfin[dist] dist");
        refuse("assaier:\n dist 1\nsi damno e:\n dist 2\nsi damno: dist 3\nci fine", "un seul « si damno »");
        shape("assaier\n si a:\n  dist 1\n ci fine\nsi damno e\n dist 2\nen fin\n dist 3\nci fine", "assaier[si[dist]]damno e[dist]enfin[dist]");
        refuse("si damno e:\n dist 1\nci fine", "sans « assaier »");
        refuse("altresi:\n dist 1\nci fine", "sans « si »");
        // Une variable dont le nom commence par « damno ».
        shape("si damnoiselle:\n dist 1\nci fine", "si[dist]");
    }

    #[test]
    fn declarations_et_affectations() {
        shape("quet x <- 1\nque y\nsoit a, b <- [1, 2]", "quet x quet y _ quet a,b");
        shape("x <- 1\nl[1] <- 2\no.a.b <- 3\nl[1..2] <- [3]\nx **<- 2\no.n +<- nouveau A()", "x<- []<- .b<- [..]<- x<-Pow .n<-Add");
        shape("pas <- 2\nsi <- 3\nde <- 4\ndist <- 5\nselon +<- 1", "pas<- si<- de<- dist<- selon<-Add");
        // Variables typées : une seule, avec une valeur de départ.
        shape("quet x: entier <- 5\nquet t: texte <- \"a\"\nquet n: nombre <- 1.5", "quet x:entier quet t:texte quet n:nombre");
        refuse("quet x: entier", "Syntaxe : quet <nom>: <type> <- <valeur>");
        refuse("quet x: entier <-", "Syntaxe : quet <nom>: <type> <- <valeur>");
        refuse("quet x: <- 5", "Syntaxe : quet <nom>: <type> <- <valeur>");
        refuse("quet x: entier, y <- 5", "Syntaxe : quet <nom>: <type> <- <valeur>");
        refuse("f(x) <- 3", "Cible d'affectation invalide");
        refuse("x <- 1 2", "« 2 » inattendu");
    }

    #[test]
    fn imports() {
        shape("querre \"m\"\nquerre \"a/b.fari\" comme M\nquerre x, y de \"m\"\nquerre lib", "querre m querre a/b.fari comme M querre m seul x,y querre lib");
        shape("querre \"pas de ça\"", "querre pas de ça");
    }

    #[test]
    fn commandes() {
        shape("visita https://exemple.com/\ndist 1", "visita/1 dist");
        shape("escriu \"#c\" \"a b\"\nlit titre\nsi x: clic .b", "escriu/2 dist si[clic/1]");
        shape("escriu \"#c\" \\\n  \"a\"\ndist 1", "escriu/2 dist");
        shape("taper \"dit \\\"a b\\\"\" c", "taper/2");
        shape("lit <- 3\nlit(\"x\")", "lit<- lit/1");
    }

    #[test]
    fn ci_fine_en_trop_tolere() {
        shape("dist 1\nci fine\nfin\ndist 2", "dist dist");
    }

    /// Un bloc que la fin du fichier atteint avant son `ci fine` avalerait
    /// toute la suite : erreur, à la ligne de son en-tête.
    #[test]
    fn ci_fine_manquant_refuse() {
        for (src, ligne) in [
            ("si a:\n dist 1", 1),
            ("dist 0\nsavir f():\n si a:\n  dist 1\n ci fine\n dist 2\ndist 3", 2),
            ("si a:\n dist 1\naltresi:\n dist 2", 3),
            ("selon a:\n cas 1: dist 1", 1),
            ("dist 0\nassaier:\n dist 1\nsi damno e: dist 2", 2),
            ("quet f <- savir(x):\n rendre x", 1),
            ("archet A:\n savir m(soi): 1", 1),
            ("in quant x:\n por cadhuna y in l:\n  dist y\nci fine", 1),
        ] {
            let e = program(src).expect_err(src);
            assert!(e.message.contains("bloc sans « ci fine »"), "{src} : {}", e.message);
            assert_eq!(e.line, Some(ligne), "{src}");
        }
    }

    #[test]
    fn bloc_reste_ouvert() {
        for src in ["si a:", "si a\n dist 1", "si a: si b:", "selon a:", "selon a:\n cas 1: dist 1", "assaier:\n dist 1",
                    "assaier:\n dist 1\nsi damno e: dist 2", "savir f():\n si a:\n ci fine", "x <- savir():",
                    "archet A:", "si d[\"a:b\"]", "si a: dist 1\naltresi:"] {
            assert_eq!(block_left_open(src).ok(), Some(true), "{src}");
            let closed = format!("{src}\nci fine");
            assert_eq!(block_left_open(&closed).ok(), Some(false), "{closed}");
        }
        for src in ["dist 1", "si a: dist 1", "savir f(x): x", "por cadhuna x in l: dist x", "", "ci fine"] {
            assert_eq!(block_left_open(src).ok(), Some(false), "{src}");
        }
    }

    #[test]
    fn lignes_des_instructions() {
        let p = program("\n\nsi a:\n\n  x <- [1,\n 2]\n  dist x\nci fine\ndist 1").unwrap();
        assert_eq!(p.iter().map(Stmt::line).collect::<Vec<_>>(), [3, 9]);
        let Stmt::If { branches, .. } = &p[0] else { panic!() };
        assert_eq!(branches[0].1.iter().map(Stmt::line).collect::<Vec<_>>(), [5, 7]);
        assert_eq!(program("dist 1\n\nsi a:\n dist (2\nci fine").unwrap_err().line, Some(4));
    }

    #[test]
    fn blocs_tres_imbriques_bornes() {
        for head in ["si a:\n", "si a: ", "in quant a:\n", "savir f():\n", "archet A:\n", "assaier:\n",
                     "selon a:\ncas 1:\n", "selon a:\ncas 1: ", "assaier:\nsi damno e:\n", "x <- savir():\n",
                     "si a:\nsi damno", "por cadhuna x in l: ", "si a:\naltresi:\n"] {
            let _ = program(&head.repeat(3000));
        }
        let ferme = |n: usize| format!("{}{}", "si a:\n".repeat(n), "ci fine\n".repeat(n));
        assert!(program(&ferme(3000)).is_err());
        assert!(program(&ferme(50)).is_ok());
        // Beaucoup d'`altresi si` à la suite n'est pas une imbrication.
        assert!(program(&format!("si a:\n dist 1\n{}ci fine", "altresi si b:\n dist 2\n".repeat(2000))).is_ok());
    }

    #[test]
    fn commandes_du_shell() {
        shape("$ ls -la", "$[ls -la]");
        shape("$ ls | wc -l\ndist 1", "$[ls | wc -l] dist");
        shape("si a: $ echo oui", "si[$[echo oui]]");
        shape("por cadhuna f in l:\n    $ cp $f /tmp\nci fine", "por f[$[cp $f /tmp]]");
        // Continuation : guillemet ouvert, `|` final, `\`, document <<FIN.
        shape("$ echo 'a\nb'\ndist 1", "$[echo 'a\nb'] dist");
        shape("$ ls |\n  wc -l\ndist 1", "$[ls |\n  wc -l] dist");
        shape("$ echo a \\\n b\ndist 1", "$[echo a \\\n b] dist");
        shape("$ cat <<FIN\nun\nFIN\ndist 1", "$[cat <<FIN\nun\nFIN] dist");
        // `#` appartient à la commande.
        shape("$ ls # liste", "$[ls # liste]");
        // `$x` hors début d'instruction : toujours une erreur.
        refuse("x <- $ y", "« $ » inattendu");
        refuse("$", "une commande est attendue");
        refuse("$ ls |", "incomplète");
        refuse("$ ls ; ; ls", "inattendu");
        refuse("$ (ls)", "sous-shell");
    }

    #[test]
    fn captures_du_shell() {
        shape("quet x <- $(ls -a)", "quet x");
        shape("dist $(date).majuscules()", "dist");
        shape("x <- $(echo \"(\")", "x<-");
        refuse("x <- $(ls", "sans « ) »");
        refuse("x <- $()", "commande attendue");
        refuse("x <- $(echo 'a)", "sans « ) »");
        let p = program("dist 1\nquet x <- $(echo a\necho b)\ndist 2\n$ ls\ndist 3").unwrap();
        assert_eq!(p.iter().map(Stmt::line).collect::<Vec<_>>(), [1, 2, 4, 5, 6]);
        let p = program("$ ls |\nwc\ndist 3").unwrap();
        assert_eq!(p.iter().map(Stmt::line).collect::<Vec<_>>(), [1, 3]);
    }

    #[test]
    fn lignes_attendues() {
        for src in ["quet x <- [1, 2", "x <- 1 +", "f(a,", "si a:\n dist 1", "quet x <- $(ls", "$ ls |", "x <- vrai et", "d <- {\"a\": 1,"] {
            assert_eq!(wants_more(src), Some(true), "{src:?}");
        }
        for src in ["quet x <- [1, 2]", "x <- 1 + 2", "si a: dist 1", "si a:\n dist 1\nfin.", "cessar.", "$ ls | wc", "dist \"(\""] {
            assert_eq!(wants_more(src), Some(false), "{src:?}");
        }
    }
}
