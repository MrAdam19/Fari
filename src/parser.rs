// Parser Fari — transforme des lignes source en AST
// Architecture : ligne par ligne, récursif pour les blocs imbriqués

use crate::ast::*;
use crate::error::{FariError, FariResult};
use crate::expr;
use crate::lexer::{lex_fragment, Tok};

pub struct Parser<'a> {
    lines: &'a [String],
    pos: usize,
    file: String,
    /// Index 0-based de `lines[0]` dans le fichier source d'origine.
    /// Permet aux sous-parsers (corps de blocs) de produire des numéros
    /// de ligne absolus pour les diagnostics.
    line_offset: usize,
    /// Imbrication déjà atteinte quand ce parser a été créé. Nulle, sauf pour
    /// les corps sur une ligne (`si a: si b: …`, lambdas) : sans elle, chacun
    /// repartirait de zéro et l'imbrication ne serait jamais bornée.
    depth: u32,
}

impl<'a> Parser<'a> {
    pub fn new(lines: &'a [String], file: &str) -> Self {
        Parser { lines, pos: 0, file: file.to_string(), line_offset: 0, depth: 0 }
    }

    /// Parser d'un corps sur une ligne, pour `expr::lambda`.
    pub(crate) fn inline(lines: &'a [String], file: &str, first_line: usize, depth: u32) -> Self {
        Parser { lines, pos: 0, file: file.to_string(), line_offset: first_line.saturating_sub(1), depth }
    }

    /// Numéro de ligne absolu (1-based) de la ligne à l'index relatif `rel`.
    fn abs(&self, rel: usize) -> usize { self.line_offset + rel + 1 }

    /// Crée un sous-parser pour un corps de bloc dont la première ligne se
    /// trouve à l'index relatif `rel_start` dans `self.lines`.
    fn sub_parser<'b>(&self, body: &'b [String], rel_start: usize) -> Parser<'b> {
        Parser {
            lines: body,
            pos: 0,
            file: self.file.clone(),
            line_offset: self.line_offset + rel_start,
            depth: self.depth,
        }
    }

    fn sub_parse(&self, body: &[String], rel_start: usize) -> FariResult<Vec<Stmt>> {
        self.sub_parser(body, rel_start).parse_program()
    }

    /// Comme `sub_parse`, mais pour un corps synthétique (inline) dont on
    /// connaît directement le numéro de ligne absolu de la première ligne.
    fn sub_parse_abs(&self, body: &[String], first_line: usize) -> FariResult<Vec<Stmt>> {
        if self.depth >= expr::MAX_DEPTH {
            return Err(FariError::at("Instruction trop profondément imbriquée", first_line));
        }
        Parser::inline(body, &self.file, first_line, self.depth + 1).parse_program()
    }

    #[allow(dead_code)]
    fn err(&self, msg: &str) -> FariError {
        FariError::at(msg, self.abs(self.pos)).with_file(&self.file)
    }

    #[allow(dead_code)]
    fn current_line(&self) -> usize { self.abs(self.pos) }

    // Strip optional trailing ':' from block-opener lines (Python-style syntax)
    fn strip_colon(l: &str) -> &str {
        if l.ends_with(':') { l[..l.len()-1].trim_end() } else { l }
    }

    // Determine if a line opens a new block (altresi/altresi si/si damno are NOT new blocks)
    fn opens_block(l: &str) -> bool {
        if l.contains(':') && !l.ends_with(':') { return false; }
        let ends_colon = l.ends_with(':');
        let l = Self::strip_colon(l);
        (l.starts_with("si ") && !l.starts_with("si damno")) || l.starts_with("in quant ")
        || l.starts_with("por cadhuna ") || l.starts_with("de ") || l.starts_with("savir ")
        || l == "assaier" || l.starts_with("archet ") || l.starts_with("selon ")
        // En-tête de lambda anonyme multi-ligne : `<cible> <- savir(params):`
        || (ends_colon && is_lambda_assign_header(l))
    }

    fn is_block_end(l: &str) -> bool {
        matches!(l, "ci fine" | "fin" | "ci fine." | "fin.")
    }

    // Find the matching end of a block starting at `start_pos` (already consumed)
    // Returns position AFTER the ci fine
    fn collect_block(&self, start: usize) -> (Vec<String>, usize) {
        let mut depth = 1usize;
        let mut body = Vec::new();
        let mut i = start;
        while i < self.lines.len() {
            let l = self.lines[i].trim();
            if !l.is_empty() && !l.starts_with('#') {
                if Self::opens_block(l) { depth += 1; }
                if Self::is_block_end(l) {
                    depth -= 1;
                    if depth == 0 { return (body, i + 1); }
                }
                if depth > 0 { body.push(self.lines[i].to_string()); }
            } else {
                if depth > 0 { body.push(self.lines[i].to_string()); }
            }
            i += 1;
        }
        (body, self.lines.len())
    }

    pub fn parse_program(&mut self) -> FariResult<Vec<Stmt>> {
        let mut stmts = Vec::new();
        while self.pos < self.lines.len() {
            let l = self.lines[self.pos].trim();
            if l.is_empty() || l.starts_with('#') {
                self.pos += 1;
                continue;
            }
            if let Some(stmt) = self.parse_stmt()? {
                stmts.push(stmt);
            }
        }
        Ok(stmts)
    }

    fn collect_logical_line(&self, start: usize) -> (String, usize) {
        let base = self.lines[start].trim().to_string();
        // Block openers and si-branches are never merged — they manage pos themselves
        if Self::opens_block(&base)
            || base.starts_with("si ")
            || base.starts_with("altresi")
        {
            return (base, start + 1);
        }
        let mut combined = base;
        let mut end = start + 1;
        while bracket_depth_str(&combined) > 0 && end < self.lines.len() {
            let next = self.lines[end].trim();
            if !next.is_empty() && !next.starts_with('#') {
                combined.push(' ');
                combined.push_str(next);
            }
            end += 1;
        }
        (combined, end)
    }

    fn parse_stmt(&mut self) -> FariResult<Option<Stmt>> {
        let line_num = self.abs(self.pos);
        let raw = self.lines[self.pos].trim().to_string();

        if raw.is_empty() || raw.starts_with('#') {
            self.pos += 1;
            return Ok(None);
        }
        if Self::is_block_end(&raw) {
            self.pos += 1;
            return Ok(None);
        }

        // Collect continuation lines when brackets are unclosed
        let (merged, end_pos) = self.collect_logical_line(self.pos);
        let l = Self::strip_colon(merged.trim());

        // ── lambda anonyme multi-ligne : <cible> <- savir(params): <bloc> ci fine ──
        if merged.trim_end().ends_with(':') && is_lambda_assign_header(l) {
            let ap = find_arrow(l).unwrap();
            let target = l[..ap].trim();
            let rhs = l[ap + 2..].trim();
            let close = matching_close(rhs, '(', ')');
            let params = parse_param_list(&rhs[6..close], line_num, &self.file, self.depth)?;
            let (body_lines, after) = self.collect_block(end_pos);
            let body = self.sub_parse(&body_lines, end_pos)?;
            self.pos = after;
            let lambda = Expr::Lambda { params, body };

            // `quet` / `que` / `soit` → déclaration ; sinon affectation (var / attribut / index)
            for kw in &["quet ", "que ", "soit "] {
                if let Some(rest) = target.strip_prefix(kw) {
                    return Ok(Some(Stmt::VarDecl {
                        name: rest.trim().to_string(),
                        value: Some(lambda),
                        line: line_num,
                    }));
                }
            }
            // Cible quelconque : var, obj.attr, obj[idx], obj.attr[i]…
            let tgt = self.assign_target(target, line_num)?
                .unwrap_or_else(|| AssignTarget::Variable(target.to_string()));
            return Ok(Some(Stmt::Assign {
                target: tgt,
                value: lambda,
                line: line_num,
            }));
        }

        // ── dist / dire ──────────────────────────────────
        if l.starts_with("dist ") || l.starts_with("dire ") {
            let expr_str = l.split_once(' ').map(|x| x.1).unwrap_or("").trim();
            self.pos = end_pos;
            return Ok(Some(Stmt::Print {
                expr: self.parse_expr(expr_str, line_num)?,
                line: line_num,
            }));
        }
        if l.starts_with("dist(") || l.starts_with("dire(") {
            self.pos = end_pos;
            return Ok(Some(Stmt::Expr {
                expr: self.parse_expr(l, line_num)?,
                line: line_num,
            }));
        }

        // ── quet / que / soit ────────────────────────────
        for kw in &["quet ", "que ", "soit "] {
            if l.starts_with(kw) {
                let body = l[kw.len()..].trim();
                self.pos = end_pos;
                if let Some(arrow_pos) = find_arrow(body) {
                    let names_str = body[..arrow_pos].trim();
                    let val_str = body[arrow_pos + 2..].trim();
                    // Multi-variable unpack: quet a, b, c <- expr
                    let comma_parts = split_outside_string_delim(names_str, ',');
                    if comma_parts.len() > 1 {
                        let all_idents = comma_parts.iter().all(|n| is_valid_ident(n.trim()));
                        if all_idents {
                            let names = comma_parts.iter().map(|n| n.trim().to_string()).collect();
                            return Ok(Some(Stmt::Unpack {
                                names,
                                value: self.parse_expr(val_str, line_num)?,
                                line: line_num,
                            }));
                        }
                    }
                    return Ok(Some(Stmt::VarDecl {
                        name: names_str.to_string(),
                        value: Some(self.parse_expr(val_str, line_num)?),
                        line: line_num,
                    }));
                } else {
                    return Ok(Some(Stmt::VarDecl {
                        name: body.to_string(),
                        value: None,
                        line: line_num,
                    }));
                }
            }
        }

        // ── returnar / rendre ────────────────────────────
        if l.starts_with("returnar ") || l.starts_with("rendre ") {
            let expr_str = l.split_once(' ').map(|x| x.1).unwrap_or("").trim();
            self.pos = end_pos;
            return Ok(Some(Stmt::Return {
                value: Some(self.parse_expr(expr_str, line_num)?),
                line: line_num,
            }));
        }
        if l == "returnar" || l == "rendre" {
            self.pos = end_pos;
            return Ok(Some(Stmt::Return { value: None, line: line_num }));
        }

        // ── lever (raise) ────────────────────────────────
        if l.starts_with("lever ") {
            let expr_str = l[6..].trim();
            self.pos = end_pos;
            return Ok(Some(Stmt::Raise {
                expr: self.parse_expr(expr_str, line_num)?,
                line: line_num,
            }));
        }
        if l == "lever" {
            self.pos = end_pos;
            return Ok(Some(Stmt::Raise { expr: Expr::Str("Erreur levée.".to_string()), line: line_num }));
        }

        // ── cessar ──────────────────────────────────────
        if l == "cessar" || l == "cessar." {
            self.pos = end_pos;
            return Ok(Some(Stmt::Break { line: line_num }));
        }

        // ── avant ────────────────────────────────────────
        if l == "avant" || l == "avant." {
            self.pos = end_pos;
            return Ok(Some(Stmt::Continue { line: line_num }));
        }

        // ── global / partout ─────────────────────────────
        if l.starts_with("global ") || l.starts_with("partout ") {
            let rest = l.split_once(' ').map(|x| x.1).unwrap_or("").trim();
            let names: Vec<String> = rest.split(',').map(|n| n.trim().to_string()).collect();
            if names.is_empty() || !names.iter().all(|n| is_valid_ident(n)) {
                return Err(FariError::at("Syntaxe : global <nom>[, <nom>...]", line_num));
            }
            self.pos = end_pos;
            return Ok(Some(Stmt::Global { names, line: line_num }));
        }

        // ── querre ───────────────────────────────────────
        //   querre "mod"            → import plat (dans la portée courante)
        //   querre "mod" comme M    → espace de noms : M.fonction / M.variable
        //   querre a, b de "mod"    → import sélectif de a, b
        if l.starts_with("querre ") {
            let rest = l[7..].trim();
            self.pos = end_pos;
            let unquote = |s: &str| s.trim().trim_matches('"').trim_matches('\'').to_string();
            if let Some(idx) = rest.find(" de ") {
                let only: Vec<String> = rest[..idx].split(',')
                    .map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                return Ok(Some(Stmt::Import {
                    module: unquote(&rest[idx + 4..]), alias: None, only: Some(only), line: line_num }));
            }
            if let Some(idx) = rest.find(" comme ") {
                return Ok(Some(Stmt::Import {
                    module: unquote(&rest[..idx]),
                    alias: Some(rest[idx + 7..].trim().to_string()), only: None, line: line_num }));
            }
            return Ok(Some(Stmt::Import { module: unquote(rest), alias: None, only: None, line: line_num }));
        }

        // ── si (condition) ───────────────────────────────
        if l.starts_with("si ") && !l.starts_with("si damno") {
            return self.parse_if(line_num);
        }

        // ── in quant (while) ─────────────────────────────
        if l.starts_with("in quant ") {
            let cond_str = l[9..].trim().to_string();
            self.pos = end_pos;
            let (body_lines, end) = self.collect_block(self.pos);
            self.pos = end;
            let body = self.sub_parse(&body_lines, end_pos)?;
            return Ok(Some(Stmt::While {
                cond: self.parse_expr(&cond_str, line_num)?,
                body,
                line: line_num,
            }));
        }

        // ── por cadhuna (foreach) ────────────────────────
        if l.starts_with("por cadhuna ") {
            let rest = l[12..].trim().to_string();
            if let Some(in_pos) = find_keyword_in(&rest) {
                let vars: Vec<String> = rest[..in_pos].split(',').map(|v| v.trim().to_string()).collect();
                if vars.is_empty() || !vars.iter().all(|v| is_valid_ident(v)) {
                    return Err(FariError::at("Syntaxe : por cadhuna <var>[, <var>...] in <collection>", line_num));
                }
                let iter_str = rest[in_pos + 3..].trim().to_string();
                self.pos = end_pos;
                let (body_lines, end) = self.collect_block(self.pos);
                self.pos = end;
                let body = self.sub_parse(&body_lines, end_pos)?;
                return Ok(Some(Stmt::ForEach {
                    vars,
                    iter_expr: self.parse_expr(&iter_str, line_num)?,
                    body,
                    line: line_num,
                }));
            }
            return Err(FariError::at("Syntaxe : por cadhuna <var> in <collection>", line_num));
        }

        // ── de...jusques a (range) ───────────────────────
        if l.starts_with("de ") {
            let l_owned = l.to_string();
            return self.parse_de(&l_owned, line_num);
        }

        // ── savir (function def) ─────────────────────────
        if l.starts_with("savir ") {
            let l_owned = l.to_string();
            return self.parse_savir(&l_owned, line_num);
        }

        // ── archet (class def) ───────────────────────────
        if l.starts_with("archet ") {
            let l_owned = l.to_string();
            return self.parse_archet(&l_owned, line_num);
        }

        // ── selon / cas (switch) ─────────────────────────
        if l.starts_with("selon ") {
            let l_owned = l.to_string();
            return self.parse_selon(&l_owned, line_num);
        }

        // ── assaier / try ────────────────────────────────
        if l == "assaier" {
            return self.parse_try(line_num);
        }

        // ── affectation augmentée : x +<- val ────────────
        if let Some(stmt) = self.try_parse_augmented_assign(l, line_num)? {
            self.pos = end_pos;
            return Ok(Some(stmt));
        }

        // ── affectation : var <- val, var[idx] <- val, var.attr <- val ──
        if has_arrow_outside_string(l) && !l.starts_with("si ") && !l.starts_with("de ") {
            if let Some(stmt) = self.try_parse_assign(l, line_num)? {
                self.pos = end_pos;
                return Ok(Some(stmt));
            }
        }

        // ── Navigateur : sucre bareword (visita "url" / atende cargament /
        //    lit titre / clic "#b" / escriu "#c" "txt") ─────────────────────
        //    Placé après l'affectation pour ne jamais capturer `lit <- v`.
        //    Statement-only : pour récupérer une valeur, forme fonction
        //    `quet t <- lit("titre")`. Argument : token guillemeté → expression
        //    (chaîne + interpolation) ; bareword nu → littéral chaîne.
        for kw in &["visita", "atende", "lit", "clic", "escriu", "captura", "depausa",
                    "pdf", "glisser", "permetre", "bloquer", "rediriger", "substituer",
                    "authentifier", "survoler", "focaliser", "selectionner", "cocher",
                    "soumettre", "touche", "taper", "atende_url", "atende_texte", "atende_absent"] {
            if let Some(rest) = l.strip_prefix(kw).and_then(|r| r.strip_prefix(' ')) {
                let rest = rest.trim();
                // On n'intercepte que si ça ressemble à une commande (pas le
                // mot-clé utilisé comme variable dans une expression).
                let looks_cmd = matches!(rest.chars().next(),
                    Some(c) if c == '"' || c == '#' || c == '.' || c.is_alphanumeric());
                if !rest.is_empty() && looks_cmd {
                    let args = split_bareword_args(rest).into_iter()
                        .map(|tok| if tok.starts_with('"') {
                            self.parse_expr(&tok, line_num)
                        } else {
                            Ok(Expr::Str(tok))
                        })
                        .collect::<FariResult<Vec<_>>>()?;
                    self.pos = end_pos;
                    let call = Expr::Call { name: (*kw).to_string(), args, line: line_num };
                    // `lit` est un verbe de requête : la forme bareword « lit et
                    // affiche ». Les verbes d'action agissent en silence. (La
                    // forme fonction `lit("titre")` garde sa valeur composable.)
                    return Ok(Some(if *kw == "lit" {
                        Stmt::Print { expr: call, line: line_num }
                    } else {
                        Stmt::Expr { expr: call, line: line_num }
                    }));
                }
            }
        }

        // ── expression seule ─────────────────────────────
        self.pos = end_pos;
        Ok(Some(Stmt::Expr {
            expr: self.parse_expr(l, line_num)?,
            line: line_num,
        }))
    }

    /// Analyse une *cible d'affectation* (lvalue) à partir de son texte.
    /// Gère `var`, `obj.attr`, `obj[index]` et toute composition imbriquée
    /// (`obj.attr[i]`, `arr[i][j]`, `obj.a.b`, `d[k][i]`…). Renvoie `None` si
    /// `lhs` n'est pas une lvalue valide (l'appelant retombe alors sur une
    /// instruction-expression).
    fn assign_target(&self, lhs: &str, line: usize) -> FariResult<Option<AssignTarget>> {
        let lhs = lhs.trim();
        if lhs.is_empty() { return Ok(None); }
        if is_valid_ident(lhs) {
            return Ok(Some(AssignTarget::Variable(lhs.to_string())));
        }
        Ok(match self.parse_expr(lhs, line) {
            Ok(Expr::Index { obj, index }) => Some(AssignTarget::Index { obj: *obj, index: *index }),
            Ok(Expr::Attr { obj, attr }) => Some(AssignTarget::Attribute { obj: *obj, attr }),
            Ok(Expr::Slice { obj, start, end, step }) => Some(AssignTarget::Slice {
                obj: *obj,
                start: start.map(|e| *e),
                end: end.map(|e| *e),
                step: step.map(|e| *e),
            }),
            _ => None,
        })
    }

    fn try_parse_augmented_assign(&self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        let mut depth = 0i32;
        for t in lex_fragment(l) {
            match t.kind {
                Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
                Tok::RParen | Tok::RBracket | Tok::RBrace => depth -= 1,
                Tok::Arrow if depth == 0 => break,
                Tok::OpArrow(op) if depth == 0 => {
                    let lhs = l[..t.start].trim();
                    // Cible quelconque (var, obj.attr, obj[i], obj.attr[i], arr[i][j]…).
                    let Some(target) = self.assign_target(lhs, line_num)? else { break };
                    // `lhs op<- rhs`  ≡  `lhs <- (lhs op rhs)` : on relit la
                    // valeur courante via l'expression lvalue elle-même.
                    let left = self.parse_expr(lhs, line_num)?;
                    let right = self.parse_expr(&l[t.end..], line_num)?;
                    return Ok(Some(Stmt::Assign {
                        target,
                        value: Expr::BinOp { left: Box::new(left), op, right: Box::new(right) },
                        line: line_num,
                    }));
                }
                _ => {}
            }
        }
        Ok(None)
    }

    fn parse_if(&mut self, line_num: usize) -> FariResult<Option<Stmt>> {
        let mut branches: Vec<(Expr, Vec<Stmt>)> = Vec::new();
        let mut else_body: Option<Vec<Stmt>> = None;

        // First branch: current line is "si <cond>" or "si <cond>: <inline_body>"
        let first_line = self.lines[self.pos].trim().to_string();
        let rest_after_si = first_line[3..].trim(); // after "si "

        // Detect inline body: "si cond: body" vs block form "si cond:"
        let (cond_str, inline_body) = if let Some(cp) = find_colon_outside_string(rest_after_si) {
            let cond = rest_after_si[..cp].trim();
            let body_part = rest_after_si[cp+1..].trim();
            (cond, if body_part.is_empty() { None } else { Some(body_part.to_string()) })
        } else {
            (Self::strip_colon(rest_after_si), None)
        };

        self.pos += 1;

        // Collect body: inline (same line) or block (next lines)
        let then_rel = self.pos;
        let (then_body, branch_end) = if let Some(ref inl) = inline_body {
            (self.sub_parse_abs(std::slice::from_ref(inl), line_num)?, self.pos)
        } else {
            let (lines, end, _) = self.collect_if_branch();
            (self.sub_parse(&lines, then_rel)?, end)
        };
        branches.push((self.parse_expr(cond_str, line_num)?, then_body));

        // For inline body, skip branch loop (no altresi after inline si)
        // unless explicitly present on next lines
        self.pos = branch_end;

        // Process altresi si / altresi branches
        loop {
            if self.pos >= self.lines.len() { break; }
            let bl = Self::strip_colon(self.lines[self.pos].trim()).to_string();
            if bl.starts_with("altresi si ") {
                let cond_str = Self::strip_colon(bl[11..].trim()).to_string();
                let bl_line = self.abs(self.pos);
                self.pos += 1;
                let body_rel = self.pos;
                let (body_lines, end, _) = self.collect_if_branch();
                let body = self.sub_parse(&body_lines, body_rel)?;
                branches.push((self.parse_expr(&cond_str, bl_line)?, body));
                self.pos = end;
            } else if bl == "altresi" {
                self.pos += 1;
                let body_rel = self.pos;
                let (body_lines, end, _) = self.collect_if_branch();
                else_body = Some(self.sub_parse(&body_lines, body_rel)?);
                self.pos = end;
                break;
            } else {
                break;
            }
        }

        // Consume ci fine if present
        if self.pos < self.lines.len() {
            let cl = self.lines[self.pos].trim();
            if Self::is_block_end(cl) { self.pos += 1; }
        }

        Ok(Some(Stmt::If { branches, else_body, line: line_num }))
    }

    // Collect body lines until altresi si / altresi / ci fine (at depth 1)
    // Returns (lines, next_pos, type: 0=ci fine, 1=altresi si, 2=altresi)
    fn collect_if_branch(&self) -> (Vec<String>, usize, u8) {
        let mut depth = 0usize;
        let mut body = Vec::new();
        let mut i = self.pos;
        while i < self.lines.len() {
            let l = self.lines[i].trim();
            if l.is_empty() || l.starts_with('#') {
                body.push(self.lines[i].to_string());
                i += 1;
                continue;
            }
            if Self::opens_block(l) { depth += 1; }
            if Self::is_block_end(l) {
                if depth == 0 { return (body, i, 0); }
                depth -= 1;
            }
            if depth == 0 {
                let lc = Self::strip_colon(l);
                if lc.starts_with("altresi si ") { return (body, i, 1); }
                if lc == "altresi" { return (body, i, 2); }
            }
            body.push(self.lines[i].to_string());
            i += 1;
        }
        (body, i, 0)
    }

    fn parse_de(&mut self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        // de <var> <- <start> jusques a <end> [pas <step>]
        let rest = &l[3..]; // strip "de "
        let arrow_pos = find_arrow(rest)
            .ok_or_else(|| FariError::at("Syntaxe : de <var> <- <debut> jusques a <fin>", line_num))?;
        let var = rest[..arrow_pos].trim().to_string();
        let after_arrow = rest[arrow_pos + 2..].trim();

        // Find "jusques a"
        let ja_pos = find_str_outside_string(after_arrow, "jusques a")
            .ok_or_else(|| FariError::at("Syntaxe : de <var> <- <debut> jusques a <fin>", line_num))?;
        let start_str = after_arrow[..ja_pos].trim();
        let rest2 = after_arrow[ja_pos + 9..].trim(); // skip "jusques a"

        let (end_str, step_str) = if let Some(pas_pos) = find_str_outside_string(rest2, " pas ") {
            (&rest2[..pas_pos], Some(rest2[pas_pos + 5..].trim()))
        } else {
            (rest2, None)
        };

        self.pos += 1;
        let body_rel = self.pos;
        let (body_lines, end) = self.collect_block(self.pos);
        self.pos = end;
        let body = self.sub_parse(&body_lines, body_rel)?;

        Ok(Some(Stmt::ForRange {
            var,
            start: self.parse_expr(start_str, line_num)?,
            end: self.parse_expr(end_str, line_num)?,
            step: step_str.map(|s| self.parse_expr(s, line_num)).transpose()?,
            body,
            line: line_num,
        }))
    }

    fn parse_savir(&mut self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        let rest = l[6..].trim(); // strip "savir "
        let lparen = rest.find('(')
            .ok_or_else(|| FariError::at("Syntaxe savir invalide", line_num))?;
        // Parenthèse fermante CORRESPONDANTE (pas la dernière du corps inline)
        let rparen = lparen + matching_close(&rest[lparen..], '(', ')');
        if rparen >= rest.len() {
            return Err(FariError::at("Syntaxe savir invalide : parenthèses non équilibrées", line_num));
        }
        let name = rest[..lparen].trim().to_string();
        let params_str = rest[lparen + 1..rparen].trim();
        let params = parse_param_list(params_str, line_num, &self.file, self.depth)?;

        // Corps inline : `savir nom(params): corps` (une seule ligne, sans ci fine)
        let after = rest[rparen + 1..].trim();
        if let Some(inline) = after.strip_prefix(':').map(str::trim).filter(|b| !b.is_empty()) {
            self.pos += 1;
            let mut body = self.sub_parse_abs(&[inline.to_string()], line_num)?;
            // Harmonisation avec les lambdas `savir(x): expr` : si le corps inline est
            // une simple **expression**, la fonction la retourne implicitement. Les
            // vraies instructions (dist, affectation, si, boucle…) restent inchangées.
            if let [Stmt::Expr { expr, line }] = body.as_slice() {
                body = vec![Stmt::Return { value: Some(expr.clone()), line: *line }];
            }
            return Ok(Some(Stmt::FuncDef { name, params, body, line: line_num }));
        }

        self.pos += 1;
        let body_rel = self.pos;
        let (body_lines, end) = self.collect_block(self.pos);
        self.pos = end;
        let body = self.sub_parse(&body_lines, body_rel)?;

        Ok(Some(Stmt::FuncDef { name, params, body, line: line_num }))
    }

    fn parse_archet(&mut self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        let name = l[7..].trim().trim_end_matches(':').to_string();
        self.pos += 1;
        let body_rel = self.pos;
        let (body_lines, end) = self.collect_block(self.pos);
        self.pos = end;

        let mut methods = Vec::new();
        let mut sub = self.sub_parser(&body_lines, body_rel);
        while sub.pos < body_lines.len() {
            let ml = body_lines[sub.pos].trim();
            if ml.is_empty() || ml.starts_with('#') { sub.pos += 1; continue; }
            if ml.starts_with("savir ") {
                let ml_line = sub.abs(sub.pos);
                if let Some(Stmt::FuncDef { name: mn, params, body, .. }) = sub.parse_savir(ml, ml_line)? {
                    methods.push(MethodDef { name: mn, params, body });
                    continue;
                }
            }
            sub.pos += 1;
        }

        Ok(Some(Stmt::ClassDef { name, methods, line: line_num }))
    }

    fn parse_selon(&mut self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        let expr_str = Self::strip_colon(l[6..].trim());
        let switch_expr = self.parse_expr(expr_str, line_num)?;
        self.pos += 1; // skip selon header

        let mut branches: Vec<(Expr, Vec<Stmt>)> = Vec::new();
        let mut else_body: Option<Vec<Stmt>> = None;

        loop {
            if self.pos >= self.lines.len() { break; }
            let bl_raw = self.lines[self.pos].trim().to_string();
            if bl_raw.is_empty() || bl_raw.starts_with('#') { self.pos += 1; continue; }

            if Self::is_block_end(&bl_raw) { self.pos += 1; break; }

            let bl_norm = Self::strip_colon(&bl_raw).to_string();

            if bl_norm.starts_with("cas ") {
                let cas_line = self.abs(self.pos);
                let (vals_str, inline_body) = if let Some(cp) = find_colon_outside_string(&bl_raw) {
                    let vs = bl_raw[4..cp].trim().to_string();
                    let ib = bl_raw[cp+1..].trim().to_string();
                    (vs, if ib.is_empty() { None } else { Some(ib) })
                } else {
                    (bl_norm[4..].trim().to_string(), None)
                };
                let values: Vec<Expr> = split_outside_string_delim(&vals_str, ',').iter()
                    .map(|v| self.parse_expr(v.trim(), cas_line))
                    .collect::<FariResult<_>>()?;
                self.pos += 1;
                let body = if let Some(inl) = inline_body {
                    self.sub_parse_abs(&[inl], cas_line)?
                } else {
                    let body_rel = self.pos;
                    let (blines, end, _) = self.collect_selon_branch();
                    self.pos = end;
                    self.sub_parse(&blines, body_rel)?
                };
                branches.push((selon_cond(&switch_expr, values), body));
            } else if bl_norm == "autrement" || bl_norm == "sinon" || bl_norm == "defaut"
                || bl_norm.starts_with("autrement:") || bl_norm.starts_with("sinon:") || bl_norm.starts_with("defaut:") {
                // Corps inline éventuel : « autrement: body »
                let aut_line = self.abs(self.pos);
                let inline_body = find_colon_outside_string(&bl_raw)
                    .map(|cp| bl_raw[cp + 1..].trim().to_string())
                    .filter(|ib| !ib.is_empty());
                self.pos += 1;
                else_body = Some(if let Some(inl) = inline_body {
                    self.sub_parse_abs(&[inl], aut_line)?
                } else {
                    let body_rel = self.pos;
                    let (blines, end, _) = self.collect_selon_branch();
                    self.pos = end;
                    self.sub_parse(&blines, body_rel)?
                });
                break;
            } else {
                self.pos += 1;
            }
        }
        Ok(Some(Stmt::If { branches, else_body, line: line_num }))
    }

    fn collect_selon_branch(&self) -> (Vec<String>, usize, u8) {
        let mut depth = 0usize;
        let mut body = Vec::new();
        let mut i = self.pos;
        while i < self.lines.len() {
            let l = self.lines[i].trim();
            if l.is_empty() || l.starts_with('#') { body.push(self.lines[i].to_string()); i += 1; continue; }
            if Self::opens_block(l) { depth += 1; }
            if Self::is_block_end(l) {
                if depth == 0 { return (body, i, 0); }
                depth -= 1;
            }
            if depth == 0 {
                let lc = Self::strip_colon(l);
                if lc.starts_with("cas ") { return (body, i, 1); }
                if matches!(lc, "autrement" | "sinon" | "defaut") { return (body, i, 2); }
            }
            body.push(self.lines[i].to_string());
            i += 1;
        }
        (body, i, 0)
    }

    fn parse_try(&mut self, line_num: usize) -> FariResult<Option<Stmt>> {
        self.pos += 1;
        let body_rel = self.pos;
        let mut try_body_lines = Vec::new();
        let mut handlers = Vec::new();
        let mut finally_lines: Option<Vec<String>> = None;
        let mut finally_rel = 0usize;
        let mut depth = 0usize;

        // Collect try body until si damno or ci fine
        while self.pos < self.lines.len() {
            let l = self.lines[self.pos].trim().to_string();
            if l.is_empty() || l.starts_with('#') {
                try_body_lines.push(self.lines[self.pos].to_string());
                self.pos += 1;
                continue;
            }
            if Self::opens_block(&l) { depth += 1; }
            if Self::is_block_end(&l) {
                if depth == 0 {
                    self.pos += 1;
                    break;
                }
                depth -= 1;
            }
            if depth == 0 && Self::is_finalement(&l) {
                self.pos += 1;
                finally_rel = self.pos;
                finally_lines = Some(self.collect_finalement());
                break;
            }
            if depth == 0 && l.starts_with("si damno") {
                // Parse handler(s): loop until ci fine or end of file
                loop {
                    let hl = self.lines[self.pos].trim().to_string();
                    // Strip trailing ':' and extract err variable
                    let hl_norm = Self::strip_colon(&hl).to_string();
                    let rest = hl_norm[8..].trim(); // strip "si damno"
                    let err_var = rest.split_whitespace().next()
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string());
                    self.pos += 1;
                    let handler_rel = self.pos;

                    // Collect handler body until next "si damno", "finalement" or "ci fine"
                    let mut handler_lines = Vec::new();
                    let mut hdepth = 0usize;
                    let mut next_is_ci_fine = false;
                    let mut next_is_finalement = false;
                    while self.pos < self.lines.len() {
                        let ln = self.lines[self.pos].trim().to_string();
                        if ln.is_empty() || ln.starts_with('#') {
                            handler_lines.push(self.lines[self.pos].to_string());
                            self.pos += 1;
                            continue;
                        }
                        if Self::opens_block(&ln) { hdepth += 1; }
                        if Self::is_block_end(&ln) {
                            if hdepth == 0 { self.pos += 1; next_is_ci_fine = true; break; }
                            hdepth -= 1;
                        }
                        if hdepth == 0 && Self::is_finalement(&ln) {
                            self.pos += 1;
                            next_is_finalement = true;
                            break;
                        }
                        if hdepth == 0 && ln.starts_with("si damno") { break; }
                        handler_lines.push(self.lines[self.pos].to_string());
                        self.pos += 1;
                    }
                    let hbody = self.sub_parse(&handler_lines, handler_rel)?;
                    handlers.push(CatchHandler { err_var, body: hbody });
                    if next_is_finalement {
                        finally_rel = self.pos;
                        finally_lines = Some(self.collect_finalement());
                        break;
                    }
                    if next_is_ci_fine || self.pos >= self.lines.len() { break; }
                    // More si damno handlers follow — continue loop
                }
                break; // ci fine was consumed, exit outer try-body loop
            }
            try_body_lines.push(self.lines[self.pos].to_string());
            self.pos += 1;
        }

        let body = self.sub_parse(&try_body_lines, body_rel)?;
        let finally_body = finally_lines
            .map(|ls| self.sub_parse(&ls, finally_rel))
            .transpose()?;
        Ok(Some(Stmt::Try { body, handlers, finally_body, line: line_num }))
    }

    fn is_finalement(l: &str) -> bool {
        matches!(Self::strip_colon(l), "finalement" | "en fin")
    }

    // Collect lines after "finalement:" until the try's closing ci fine (consumed)
    fn collect_finalement(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut depth = 0usize;
        while self.pos < self.lines.len() {
            let ln = self.lines[self.pos].trim().to_string();
            if !ln.is_empty() && !ln.starts_with('#') {
                if Self::opens_block(&ln) { depth += 1; }
                if Self::is_block_end(&ln) {
                    if depth == 0 { self.pos += 1; break; }
                    depth -= 1;
                }
            }
            lines.push(self.lines[self.pos].to_string());
            self.pos += 1;
        }
        lines
    }

    fn try_parse_assign(&self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        // `<lvalue> <- <expr>` : la lvalue peut être var, obj.attr, obj[i],
        // ou toute composition imbriquée (obj.attr[i], arr[i][j], d[k][i]…).
        if let Some(arrow_pos) = find_arrow(l) {
            let lhs = l[..arrow_pos].trim();
            let val_str = l[arrow_pos + 2..].trim();
            if let Some(target) = self.assign_target(lhs, line_num)? {
                return Ok(Some(Stmt::Assign {
                    target,
                    value: self.parse_expr(val_str, line_num)?,
                    line: line_num,
                }));
            }
        }
        Ok(None)
    }

    // ─── Expression parser ─────────────────────────────────────────────────

    pub fn parse_expr(&self, src: &str, line: usize) -> FariResult<Expr> {
        expr::parse(src, line, &self.file, self.depth)
    }
}

// ─── Helper functions ─────────────────────────────────────────────────────────

/// Vrai si `l` (colon retiré) est un en-tête de lambda anonyme assignée :
/// `<cible> <- savir(params)`, le `savir(...)` couvrant toute la partie droite.
fn is_lambda_assign_header(l: &str) -> bool {
    if let Some(ap) = find_arrow(l) {
        let rhs = l[ap + 2..].trim();
        rhs.starts_with("savir(")
            && rhs.ends_with(')')
            && matching_close(rhs, '(', ')') == rhs.len() - 1
    } else {
        false
    }
}

/// Octets de `s`, contenu des chaînes masqué : les recherches de délimiteurs
/// qui suivent ne voient que du code, avec les mêmes positions que dans `s`.
fn mask_strings(s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    for t in lex_fragment(s) {
        if matches!(t.kind, Tok::Str(_)) { b[t.start..t.end].fill(b'"'); }
    }
    b
}

/// Positions de `pat` hors chaînes et hors crochets.
fn find_outside(s: &str, pat: &str) -> impl Iterator<Item = usize> {
    let b = mask_strings(s);
    let pat = pat.as_bytes().to_vec();
    let mut depth = 0i32;
    (0..b.len()).filter(move |&i| {
        match b[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ => return depth == 0 && b[i..].starts_with(&pat),
        }
        false
    })
}

fn find_str_outside_string(s: &str, pat: &str) -> Option<usize> {
    find_outside(s, pat).next()
}

fn find_arrow(s: &str) -> Option<usize> {
    find_str_outside_string(s, "<-")
}

fn has_arrow_outside_string(s: &str) -> bool {
    find_arrow(s).is_some()
}

fn find_colon_outside_string(s: &str) -> Option<usize> {
    find_str_outside_string(s, ":")
}

/// Position de " in " (séparateur de `var in collection`) hors chaînes.
fn find_keyword_in(s: &str) -> Option<usize> {
    mask_strings(s).windows(4).position(|w| w == b" in ")
}

/// Découpe les arguments d'une commande bareword (`visita "url"`, `escriu "#c" "t"`)
/// en tokens séparés par des espaces, mais **sans couper à l'intérieur des
/// guillemets**. Les tokens guillemetés conservent leurs guillemets (l'appelant
/// les repasse à `parse_expr` → chaîne + interpolation) ; les barewords sont nus.
fn split_bareword_args(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut has_content = false;
    for c in s.chars() {
        if c == '"' {
            in_quote = !in_quote;
            cur.push(c);
            has_content = true;
        } else if c.is_whitespace() && !in_quote {
            if has_content {
                tokens.push(std::mem::take(&mut cur));
                has_content = false;
            }
        } else {
            cur.push(c);
            has_content = true;
        }
    }
    if has_content {
        tokens.push(cur);
    }
    tokens
}

/// Découpe sur `sep` hors chaînes et crochets ; un dernier morceau blanc
/// (virgule finale) est ignoré.
fn split_outside_string_delim(s: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut from = 0;
    for i in find_outside(s, sep.encode_utf8(&mut [0; 4])) {
        parts.push(s[from..i].to_string());
        from = i + sep.len_utf8();
    }
    if !s[from..].trim().is_empty() { parts.push(s[from..].to_string()); }
    parts
}

/// Position du `close` qui ferme le premier `open`, ou `s.len()`.
fn matching_close(s: &str, open: char, close: char) -> usize {
    let mut depth = 0i32;
    for (i, &c) in mask_strings(s).iter().enumerate() {
        if c == open as u8 {
            depth += 1;
        } else if c == close as u8 {
            depth -= 1;
            if depth <= 0 { return if depth == 0 { i } else { s.len() }; }
        }
    }
    s.len()
}

pub(crate) fn is_valid_ident(s: &str) -> bool {
    if s.is_empty() { return false; }
    let mut chars = s.chars();
    let first = chars.next().unwrap();
    (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn find_eq_default(s: &str) -> Option<usize> {
    let b = mask_strings(s);
    find_outside(s, "=").find(|&i| {
        let prev = if i > 0 { b[i - 1] } else { b' ' };
        !matches!(prev, b'!' | b'<' | b'>' | b'=') && b.get(i + 1) != Some(&b'=')
    })
}

pub(crate) fn parse_param_list(s: &str, line: usize, file: &str, depth: u32) -> FariResult<Vec<Param>> {
    if s.trim().is_empty() { return Ok(vec![]); }
    let parts = split_outside_string_delim(s, ',');
    let mut params = Vec::new();
    for p in parts {
        let p = p.trim();
        // Support both '=' and '<-' as default separators
        let sep = find_eq_default(p).map(|i| (i, 1usize))
            .or_else(|| find_arrow(p).map(|i| (i, 2usize)));
        let (head, default) = if let Some((pos, len)) = sep {
            let default_str = p[pos+len..].trim();
            let default_expr = expr::parse(default_str, line, file, depth)?;
            (p[..pos].trim(), Some(default_expr))
        } else {
            (p, None)
        };
        // Annotation de type optionnelle : `nom: type` (avant un éventuel défaut).
        let (name, type_ann) = match head.find(':') {
            Some(ci) => (head[..ci].trim().to_string(), Some(head[ci+1..].trim().to_string())),
            None => (head.to_string(), None),
        };
        if name.is_empty() || !is_valid_ident(&name) {
            return Err(FariError::at(format!("Paramètre invalide : '{}'.", p), line));
        }
        params.push(Param { name, type_ann, default });
    }
    Ok(params)
}

fn selon_cond(switch_expr: &Expr, values: Vec<Expr>) -> Expr {
    if values.is_empty() { return Expr::Bool(false); }
    let mut cond = Expr::BinOp {
        left:  Box::new(switch_expr.clone()),
        op:    BinOp::Eq,
        right: Box::new(values[0].clone()),
    };
    for v in &values[1..] {
        cond = Expr::BinOp {
            left: Box::new(cond),
            op: BinOp::Or,
            right: Box::new(Expr::BinOp {
                left:  Box::new(switch_expr.clone()),
                op:    BinOp::Eq,
                right: Box::new(v.clone()),
            }),
        };
    }
    cond
}

/// Pré-traitement des lignes source AVANT le parsing.
///
/// 1. Supprime les commentaires en fin de ligne (`#` hors chaîne) — ce qui
///    ajoute le support des commentaires *inline*.
/// 2. Fusionne les *lignes logiques* étalées sur plusieurs lignes physiques :
///    crochets/parenthèses/accolades non fermés, opérateur de continuation en
///    fin de ligne (`et`, `ou`, `non`, symbolique), opérateur de continuation
///    en tête de la ligne suivante (`et`, `ou`, `.`, ou un opérateur binaire
///    symbolique `+ - * / % < > = …`), ou `\` explicite. Permet
///    notamment les en-têtes de blocs multi-lignes (`si x > 1 et\n  x < 10:`)
///    et les littéraux/appels multi-lignes dans un en-tête de bloc.
///
/// La **numérotation des lignes est préservée** : le contenu fusionné est placé
/// sur la première ligne physique de la ligne logique, et les lignes consommées
/// sont *blanchies* (chaîne vide). Les diagnostics gardent ainsi des numéros de
/// ligne corrects (cf. Fari 2.7).
pub fn preprocess_lines(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = lines.iter().map(|l| strip_inline_comment(l)).collect();
    let n = out.len();
    let mut i = 0;
    while i < n {
        if out[i].trim().is_empty() { i += 1; continue; }
        let mut combined = out[i].clone();
        let mut last = i; // dernier index physique consommé par cette ligne logique
        loop {
            // index de la prochaine ligne non vide
            let mut k = last + 1;
            while k < n && out[k].trim().is_empty() { k += 1; }
            let cont = bracket_depth_str(&combined) > 0
                || ends_with_cont_op(&combined)
                || (k < n && starts_with_cont_op(out[k].trim()));
            if !cont || k >= n { break; }
            // retirer un éventuel `\` de continuation explicite
            let mut base = combined.trim_end().to_string();
            if base.ends_with('\\') { base.pop(); }
            let next = out[k].trim();
            // chaînage de méthodes : `recepteur` + `.methode()` se joignent sans
            // espace pour former `recepteur.methode()`.
            let sep = if next.starts_with('.') { "" } else { " " };
            combined = format!("{}{}{}", base.trim_end(), sep, next);
            last = k;
        }
        if last > i {
            out[i] = combined;
            for m in (i + 1)..=last { out[m] = String::new(); }
        }
        i = last + 1;
    }
    out
}

/// Supprime le commentaire `#…` en fin de ligne (hors chaîne). Une ligne
/// entièrement commentée devient vide.
fn strip_inline_comment(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut quote = ' ';
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            match c {
                '"' | '\'' => { in_str = true; quote = c; }
                '#' => return line[..i].trim_end().to_string(),
                _ => {}
            }
        }
        i += 1;
    }
    line.to_string()
}

/// Vrai si la ligne (code, déjà sans commentaire) se termine par un opérateur
/// impliquant une continuation sur la ligne suivante. Le `:` final (terminateur
/// d'en-tête de bloc) n'en fait volontairement pas partie.
fn ends_with_cont_op(line: &str) -> bool {
    let t = line.trim_end();
    if t.is_empty() { return false; }
    if t.ends_with('\\') { return true; }
    let last_word = t.rsplit(|c: char| c.is_whitespace()).next().unwrap_or("");
    if matches!(last_word, "et" | "ou" | "non") { return true; }
    matches!(t.chars().last().unwrap(),
        '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | ',' | '&' | '|' | '^')
}

/// Vrai si la ligne *suivante* débute par un opérateur de continuation à
/// rattacher à la ligne précédente : mots-clefs logiques `et`/`ou`, point de
/// chaînage de méthodes, ou opérateur binaire symbolique
/// (`+ - * / % < > = & | ^`, y compris les formes deux-caractères `<=`, `==`,
/// `!=`…). Aucun de ces jetons ne peut commencer une instruction valide : une
/// ligne qui débute ainsi prolonge donc l'expression précédente
/// (ex. `total\n  + remise`, `s\n  .trim()`).
fn starts_with_cont_op(line: &str) -> bool {
    let t = line.trim_start();
    if t.is_empty() { return false; }
    let first_word = t.split(|c: char| c.is_whitespace()).next().unwrap_or("");
    if matches!(first_word, "et" | "ou") { return true; }
    let mut cs = t.chars();
    let c0 = cs.next().unwrap();
    // `!` n'est un opérateur que sous la forme `!=`.
    if c0 == '!' { return cs.next() == Some('='); }
    matches!(c0, '.' | '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '&' | '|' | '^')
}

fn bracket_depth_str(s: &str) -> i32 {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut quote = ' ';
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            match c {
                '"' | '\'' => { in_str = true; quote = c; }
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        i += 1;
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> FariResult<Expr> {
        let lines: Vec<String> = Vec::new();
        Parser::new(&lines, "<test>").parse_expr(src, 0)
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
        let lines: Vec<String> = vec!["x <- nouveau )(".to_string()];
        let result = Parser::new(&lines, "<test>").parse_program();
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
        let lines: Vec<String> = vec!["por cadhuna ('\0劀".to_string()];
        let result = Parser::new(&lines, "<test>").parse_program();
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
        let lines: Vec<String> = vec!["por cadhuna \u{19659}k".to_string()];
        let result = Parser::new(&lines, "<test>").parse_program();
        assert!(result.is_err(), "doit renvoyer une erreur de syntaxe, pas paniquer");
    }

    #[test]
    fn por_cadhuna_avec_caractere_multioctet_avant_in_toujours_ok() {
        // Même zone de code, cas valide : un caractère multi-octet avant le
        // " in " doit toujours être détecté correctement (pas de faux
        // négatif introduit par le correctif).
        let lines: Vec<String> = vec![
            "por cadhuna é in [1, 2]:".to_string(),
            "ci fine".to_string(),
        ];
        let result = Parser::new(&lines, "<test>").parse_program();
        assert!(result.is_ok(), "attendu Ok, obtenu {:?}", result.map(|_| ()));
    }
}
