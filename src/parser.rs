// Parser Fari — transforme des lignes source en AST
// Architecture : ligne par ligne, récursif pour les blocs imbriqués

use crate::ast::*;
use crate::error::{FariError, FariResult};

pub struct Parser<'a> {
    lines: &'a [String],
    pos: usize,
    file: String,
    /// Index 0-based de `lines[0]` dans le fichier source d'origine.
    /// Permet aux sous-parsers (corps de blocs) de produire des numéros
    /// de ligne absolus pour les diagnostics.
    line_offset: usize,
    /// Profondeur courante de récursion dans le parsing d'expression
    /// (`parse_primary`/`parse_unary`/`parse_mul`, qui s'auto-appellent
    /// directement sans repasser par `parse_expr`). `Cell` car ces méthodes
    /// prennent `&self` : un `Expr` du même flux immuable, pas un vrai état
    /// partagé entre parsers. Remise à 0 à chaque nouvelle instance de
    /// `Parser` (sous-parsers de bloc inclus) — la profondeur d'expression
    /// ne doit pas s'accumuler à travers des instructions ou blocs distincts.
    /// Sert aussi de borne pour `check_chain_len` (chaînes d'opérateurs
    /// `+`/`-`/`ou`/`et` construites itérativement, cf. plus bas).
    expr_depth: std::cell::Cell<u32>,
}

/// Empêche une expression très profondément imbriquée ou une très longue
/// chaîne d'opérateurs de même précédence de faire déborder la pile —
/// trouvé par cargo-fuzz (2026-07-26, run de 1h) : une chaîne de ~2000
/// points chaînés (`a.b.c...`) faisait paniquer `parse_primary` en stack
/// overflow ASAN pendant le parsing récursif ; une chaîne de ~1000 moins
/// unaires (`-----...5`) ne récursait pas côté parsing (elle est réécrite
/// en chaîne `- - - ...` par `normalize_expr_ops` puis dépliée en boucle
/// par `parse_sub`) mais produisait un `Expr` chaîné sur ~1000 niveaux dont
/// le `Drop` récursif débordait la pile à la désallocation — même symptôme,
/// deux causes distinctes, d'où la borne appliquée à la fois à la
/// récursion (`enter_expr_depth`) et à la longueur des chaînes construites
/// itérativement (`check_chain_len`). Large marge (aucune expression
/// légitime n'en approche) tout en bornant le pire cas.
const MAX_EXPR_DEPTH: u32 = 200;

/// RAII : décrémente `expr_depth` à la sortie de portée (y compris sur `?`
/// anticipé), pour que la profondeur reflète toujours la pile d'appels
/// réelle.
struct ExprDepthGuard<'p, 'a>(&'p Parser<'a>);

impl Drop for ExprDepthGuard<'_, '_> {
    fn drop(&mut self) {
        self.0.expr_depth.set(self.0.expr_depth.get() - 1);
    }
}

impl<'a> Parser<'a> {
    pub fn new(lines: &'a [String], file: &str) -> Self {
        Parser { lines, pos: 0, file: file.to_string(), line_offset: 0, expr_depth: std::cell::Cell::new(0) }
    }

    fn enter_expr_depth(&self, line: usize) -> FariResult<ExprDepthGuard<'_, 'a>> {
        let d = self.expr_depth.get() + 1;
        if d > MAX_EXPR_DEPTH {
            return Err(FariError::at("Expression trop profondément imbriquée", line));
        }
        self.expr_depth.set(d);
        Ok(ExprDepthGuard(self))
    }

    /// `parse_or`/`parse_and`/`parse_add`/`parse_sub` construisent leur arbre
    /// `BinOp` dans une boucle *itérative* (un seul niveau d'appel récursif,
    /// via `split_outside_string` qui coupe toutes les occurrences d'un
    /// coup) — `enter_expr_depth` ne les protège donc pas : une chaîne de
    /// milliers d'opérateurs de même précédence (`1 + 1 + 1 + ...`) ne fait
    /// jamais grandir la pile *au parsing*, mais produit un `Expr` chaîné
    /// sur des milliers de niveaux, dont le `Drop` récursif (dérivé) déborde
    /// la pile à la désallocation. Même borne que `enter_expr_depth` : un
    /// script légitime n'approche jamais ce nombre d'opérateurs chaînés.
    fn check_chain_len(&self, len: usize, line: usize) -> FariResult<()> {
        if len as u32 > MAX_EXPR_DEPTH {
            return Err(FariError::at("Expression trop profondément imbriquée", line));
        }
        Ok(())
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
            expr_depth: std::cell::Cell::new(0),
        }
    }

    /// Comme `sub_parser`, mais pour un corps synthétique (inline) dont on
    /// connaît directement le numéro de ligne absolu de la première ligne.
    fn sub_parser_abs<'b>(&self, body: &'b [String], first_line: usize) -> Parser<'b> {
        Parser {
            lines: body,
            pos: 0,
            file: self.file.clone(),
            line_offset: first_line.saturating_sub(1),
            expr_depth: std::cell::Cell::new(0),
        }
    }

    fn sub_parse(&self, body: &[String], rel_start: usize) -> FariResult<Vec<Stmt>> {
        self.sub_parser(body, rel_start).parse_program()
    }

    fn sub_parse_abs(&self, body: &[String], first_line: usize) -> FariResult<Vec<Stmt>> {
        self.sub_parser_abs(body, first_line).parse_program()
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
            let params = parse_param_list(&rhs[6..close], line_num, &self.file)?;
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

        // ── instanciation : var <- nouveau Classe(args) ──
        if let Some(new_stmt) = self.try_parse_new(l, line_num)? {
            self.pos = end_pos;
            return Ok(Some(new_stmt));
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
        // Opération postfixe la plus externe = indexation si la cible finit par `]`.
        if lhs.ends_with(']') {
            if let Some(lb) = find_last_bracket_open(lhs) {
                if lb > 0 {
                    let idx_str = lhs[lb + 1..lhs.len() - 1].trim();
                    let obj = self.parse_primary(lhs[..lb].trim(), line)?;
                    // Tranche : `obj[start..end] <- …` (avec `pas` optionnel).
                    // Mêmes bornes que la lecture (cf. parse_primary).
                    if let Some(dd) = find_str_outside_string(idx_str, "..") {
                        let start_str = idx_str[..dd].trim();
                        let after = idx_str[dd + 2..].trim();
                        let (end_str, step_str) = if let Some(pp) = find_str_outside_string(after, " pas ") {
                            (after[..pp].trim(), Some(after[pp + 5..].trim()))
                        } else {
                            (after, None)
                        };
                        let start = if start_str.is_empty() { None } else { Some(self.parse_expr(start_str, line)?) };
                        let end   = if end_str.is_empty()   { None } else { Some(self.parse_expr(end_str, line)?) };
                        let step  = step_str.map(|ss| self.parse_expr(ss, line)).transpose()?;
                        return Ok(Some(AssignTarget::Slice { obj, start, end, step }));
                    }
                    let index = self.parse_expr(idx_str, line)?;
                    return Ok(Some(AssignTarget::Index { obj, index }));
                }
            }
            return Ok(None);
        }
        // Sinon : accès d'attribut sur le dernier point de niveau 0.
        if let Some(dot) = find_last_dot_outside(lhs) {
            if dot > 0 {
                let attr = lhs[dot + 1..].trim();
                if is_valid_ident(attr) {
                    let obj = self.parse_primary(lhs[..dot].trim(), line)?;
                    return Ok(Some(AssignTarget::Attribute { obj, attr: attr.to_string() }));
                }
            }
        }
        Ok(None)
    }

    fn try_parse_augmented_assign(&self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        for (op_sym, binop) in &[
            (" **<- ", BinOp::Pow),
            (" //<- ", BinOp::FloorDiv),
            (" +<- ",  BinOp::Add),
            (" -<- ",  BinOp::Sub),
            (" *<- ",  BinOp::Mul),
            (" /<- ",  BinOp::Div),
            (" %<- ",  BinOp::Mod),
        ] {
            if let Some(pos) = find_str_outside_string(l, op_sym) {
                let lhs = l[..pos].trim();
                let rhs_str = l[pos + op_sym.len()..].trim();

                // Cible quelconque (var, obj.attr, obj[i], obj.attr[i], arr[i][j]…).
                if let Some(target) = self.assign_target(lhs, line_num)? {
                    // `lhs op<- rhs`  ≡  `lhs <- (lhs op rhs)` : on relit la
                    // valeur courante via l'expression lvalue elle-même.
                    let left = self.parse_expr(lhs, line_num)?;
                    let right = self.parse_expr(rhs_str, line_num)?;
                    return Ok(Some(Stmt::Assign {
                        target,
                        value: Expr::BinOp {
                            left:  Box::new(left),
                            op:    binop.clone(),
                            right: Box::new(right),
                        },
                        line: line_num,
                    }));
                }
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
        let params = parse_param_list(params_str, line_num, &self.file)?;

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

    fn try_parse_new(&self, l: &str, line_num: usize) -> FariResult<Option<Stmt>> {
        // nom <- nouveau Classe(args)
        if !l.contains("<-") || !l.contains("nouveau") { return Ok(None); }
        let arrow_pos = match find_arrow(l) {
            Some(p) => p,
            None => return Ok(None),
        };
        let var_name = l[..arrow_pos].trim();
        let rhs = l[arrow_pos + 2..].trim();
        if !rhs.starts_with("nouveau ") { return Ok(None); }
        let rest = rhs[8..].trim();
        let lparen = match rest.find('(') { Some(p) => p, None => return Ok(None) };
        let rparen = match rest.rfind(')') { Some(p) => p, None => return Ok(None) };
        if rparen < lparen { return Ok(None); }
        let class_name = rest[..lparen].trim().to_string();
        let args_str = rest[lparen + 1..rparen].trim();
        let args = parse_call_args(args_str, line_num)?
            .into_iter()
            .map(|s| self.parse_expr(&s, line_num))
            .collect::<FariResult<Vec<_>>>()?;

        // Cible quelconque : `var <- nouveau …` mais aussi `obj.attr <- nouveau …`.
        let target = self.assign_target(var_name, line_num)?
            .unwrap_or_else(|| AssignTarget::Variable(var_name.to_string()));
        Ok(Some(Stmt::Assign {
            target,
            value: Expr::New { class: class_name, args, line: line_num },
            line: line_num,
        }))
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
        let normalized = normalize_expr_ops(src);
        let s = normalized.trim();
        if s.is_empty() {
            return Ok(Expr::Null);
        }
        // Lambda shortcut: savir(params): body — parse before any operator splitting
        if s.starts_with("savir(") {
            if let Ok(Expr::Lambda { params, body }) = self.parse_primary(s, line) {
                return Ok(Expr::Lambda { params, body });
            }
        }
        // Ternary: THEN si COND autrement ELSE  (right-associative, first autrement)
        if let Some(aut_pos) = find_str_outside_string(s, " autrement ") {
            let left = s[..aut_pos].trim();
            let else_str = s[aut_pos + 11..].trim();
            if let Some(si_pos) = find_str_outside_string(left, " si ") {
                let then_str = left[..si_pos].trim();
                let cond_str = left[si_pos + 4..].trim();
                return Ok(Expr::Ternary {
                    cond:     Box::new(self.parse_or(cond_str, line)?),
                    then_val: Box::new(self.parse_or(then_str, line)?),
                    else_val: Box::new(self.parse_expr(else_str, line)?),
                });
            }
        }
        self.parse_or(s, line)
    }

    fn parse_or(&self, s: &str, line: usize) -> FariResult<Expr> {
        let parts = split_outside_string(s, " ou ");
        if parts.len() > 1 {
            self.check_chain_len(parts.len(), line)?;
            let mut result = self.parse_and(parts[0].trim(), line)?;
            for p in &parts[1..] {
                result = Expr::BinOp {
                    left: Box::new(result),
                    op: BinOp::Or,
                    right: Box::new(self.parse_and(p.trim(), line)?),
                };
            }
            return Ok(result);
        }
        self.parse_and(s, line)
    }

    fn parse_and(&self, s: &str, line: usize) -> FariResult<Expr> {
        let parts = split_outside_string(s, " et ");
        if parts.len() > 1 {
            self.check_chain_len(parts.len(), line)?;
            let mut result = self.parse_not(parts[0].trim(), line)?;
            for p in &parts[1..] {
                result = Expr::BinOp {
                    left: Box::new(result),
                    op: BinOp::And,
                    right: Box::new(self.parse_not(p.trim(), line)?),
                };
            }
            return Ok(result);
        }
        self.parse_not(s, line)
    }

    fn parse_not(&self, s: &str, line: usize) -> FariResult<Expr> {
        if s.starts_with("non ") {
            return Ok(Expr::UnaryOp {
                op: UnOp::Not,
                expr: Box::new(self.parse_not(s[4..].trim(), line)?),
            });
        }
        self.parse_compare(s, line)
    }

    fn parse_compare(&self, s: &str, line: usize) -> FariResult<Expr> {
        for (op_str, op) in &[
            (" non in ", BinOp::NotIn),
            (" in ",     BinOp::In),
            ("!=", BinOp::Ne), ("<=", BinOp::Le), (">=", BinOp::Ge),
            ("==", BinOp::Eq),
            ("=", BinOp::Eq), ("<", BinOp::Lt), (">", BinOp::Gt),
        ] {
            let parts = split_outside_string(s, op_str);
            if parts.len() == 2 {
                let l_part = parts[0].trim();
                let r_part = parts[1].trim();
                // Distingue `x < -5` (comparaison, RHS négatif) d'un `<-`
                // collé (flèche d'affectation) : `normalize_expr_ops` insère
                // un espace après `<` uniquement dans le premier cas — signal
                // fiable UNIQUEMENT sur `parts[1]` non trimé (un `.trim()`
                // ici effacerait justement cet espace distinctif et ferait
                // échouer TOUT `<` suivi d'un négatif, pas seulement `<-`).
                if *op_str == "<" && parts[1].starts_with('-') { continue; }
                return Ok(Expr::BinOp {
                    left: Box::new(self.parse_add(l_part, line)?),
                    op: op.clone(),
                    right: Box::new(self.parse_add(r_part, line)?),
                });
            }
        }
        self.parse_add(s, line)
    }

    fn parse_add(&self, s: &str, line: usize) -> FariResult<Expr> {
        let parts = split_outside_string(s, " + ");
        if parts.len() > 1 {
            self.check_chain_len(parts.len(), line)?;
            let mut result = self.parse_sub(parts[0].trim(), line)?;
            for p in &parts[1..] {
                result = Expr::BinOp {
                    left: Box::new(result),
                    op: BinOp::Add,
                    right: Box::new(self.parse_sub(p.trim(), line)?),
                };
            }
            return Ok(result);
        }
        self.parse_sub(s, line)
    }

    fn parse_sub(&self, s: &str, line: usize) -> FariResult<Expr> {
        let parts = split_outside_string(s, " - ");
        if parts.len() > 1 {
            self.check_chain_len(parts.len(), line)?;
            let mut result = self.parse_mul(parts[0].trim(), line)?;
            for p in &parts[1..] {
                result = Expr::BinOp {
                    left: Box::new(result),
                    op: BinOp::Sub,
                    right: Box::new(self.parse_mul(p.trim(), line)?),
                };
            }
            return Ok(result);
        }
        self.parse_mul(s, line)
    }

    fn parse_mul(&self, s: &str, line: usize) -> FariResult<Expr> {
        let _depth_guard = self.enter_expr_depth(line)?;
        // Left-associative: find LAST occurrence of lowest-precedence operator first
        for (op_str, op) in &[
            (" % ", BinOp::Mod), (" / ", BinOp::Div), (" * ", BinOp::Mul),
            (" // ", BinOp::FloorDiv),
        ] {
            if let Some(pos) = rfind_outside_string(s, op_str) {
                let left = s[..pos].trim();
                let right = s[pos + op_str.len()..].trim();
                return Ok(Expr::BinOp {
                    left: Box::new(self.parse_mul(left, line)?),
                    op: op.clone(),
                    right: Box::new(self.parse_unary(right, line)?),
                });
            }
        }
        self.parse_unary(s, line)
    }

    // Unaire au-dessus de la puissance : `-2 ** 2` == `-(2 ** 2)` == -4
    // (convention mathématique / Python). Le signe s'applique au résultat de la
    // puissance, pas à sa base. Le côté droit de `**` autorise un signe
    // (`2 ** -1`) car `parse_pow` y rappelle `parse_unary`.
    fn parse_unary(&self, s: &str, line: usize) -> FariResult<Expr> {
        let _depth_guard = self.enter_expr_depth(line)?;
        if let Some(inner) = s.strip_prefix('-') {
            let inner = inner.trim();
            // Littéral numérique négatif (accélération, préserve les types).
            if let Ok(n) = inner.parse::<i64>() { return Ok(Expr::Int(-n)); }
            // Repli pour `i64::MIN` (-9223372036854775808) : sa magnitude
            // positive (9223372036854775808) dépasse `i64::MAX`, donc le
            // parse ci-dessus échoue toujours pour cette seule valeur —
            // sans ce repli, elle se rabattait silencieusement sur `Float`
            // (perte de type, et de précision pour d'autres valeurs proches
            // de MIN). Parser le littéral complet signe inclus gère ce cas.
            if let Ok(n) = format!("-{}", inner).parse::<i64>() { return Ok(Expr::Int(n)); }
            if let Ok(f) = inner.parse::<f64>() { return Ok(Expr::Float(-f)); }
            return Ok(Expr::UnaryOp {
                op: UnOp::Neg,
                expr: Box::new(self.parse_unary(inner, line)?),
            });
        }
        self.parse_pow(s, line)
    }

    fn parse_pow(&self, s: &str, line: usize) -> FariResult<Expr> {
        // Associatif à droite : première occurrence. La base (`left`) est
        // postfixe pure (sans signe) ; l'exposant (`right`) passe par
        // `parse_unary` → autorise `2 ** -1` et `2 ** -3 ** 2`.
        if let Some(pos) = find_str_outside_string(s, " ** ") {
            let left = s[..pos].trim();
            let right = s[pos + 4..].trim();
            return Ok(Expr::BinOp {
                left: Box::new(self.parse_postfix(left, line)?),
                op: BinOp::Pow,
                right: Box::new(self.parse_unary(right, line)?),
            });
        }
        self.parse_postfix(s, line)
    }

    fn parse_postfix(&self, s: &str, line: usize) -> FariResult<Expr> {
        // Parse primary then handle . and [] postfix
        let expr = self.parse_primary(s, line)?;
        // Note: for simplicity, primary handles chained . and [] directly
        // since we're working on the full string
        Ok(expr)
    }

    // Parse "var in iter [si cond]" pour les compréhensions
    fn parse_comp_clause(&self, rest: &str, line: usize) -> FariResult<(String, Expr, Option<Expr>)> {
        let in_pos = find_keyword_in(rest)
            .ok_or_else(|| FariError::at("Compréhension : 'por cadhuna <var> in <collection>' attendu.", line))?;
        let var = rest[..in_pos].trim().to_string();
        if !is_valid_ident(&var) {
            return Err(FariError::at(format!("Compréhension : '{}' n'est pas un nom valide.", var), line));
        }
        let after_in = rest[in_pos + 4..].trim();
        let (iter_str, cond_str) = match find_str_outside_string(after_in, " si ") {
            Some(p) => (after_in[..p].trim(), Some(after_in[p+4..].trim())),
            None => (after_in, None),
        };
        let iter_e = self.parse_expr(iter_str, line)?;
        let cond_e = cond_str.map(|c| self.parse_expr(c, line)).transpose()?;
        Ok((var, iter_e, cond_e))
    }

    fn parse_primary(&self, s: &str, line: usize) -> FariResult<Expr> {
        let _depth_guard = self.enter_expr_depth(line)?;
        if s.is_empty() { return Ok(Expr::Null); }

        // Lambda: savir(params): expr  OR  savir(params): corps multi-lignes
        if s.starts_with("savir(") {
            if let Some(_rp) = matching_close(s, '(', ')').checked_sub(0).filter(|&p| p < s.len()) {
                let rp = matching_close(s, '(', ')');
                if rp < s.len() {
                    let params_str = &s[6..rp];
                    let after = s[rp+1..].trim();
                    if after.starts_with(':') {
                        let body_str = after[1..].trim();
                        let params = parse_param_list(params_str, line, &self.file)?;
                        let body = if body_str.is_empty() {
                            vec![]
                        } else {
                            let lines = vec![body_str.to_string()];
                            let mut sub = self.sub_parser_abs(&lines, line);
                            // If it's a statement keyword, parse as stmt; otherwise as return expr
                            
                            if body_str.starts_with("returnar ")
                                || body_str.starts_with("rendre ")
                                || body_str.starts_with("dist")
                                || body_str.starts_with("cessar")
                                || body_str.starts_with("avant")
                            {
                                sub.parse_program()?
                            } else {
                                let expr = self.parse_expr(body_str, line)?;
                                vec![Stmt::Return { value: Some(expr), line }]
                            }
                        };
                        return Ok(Expr::Lambda { params, body });
                    }
                }
            }
        }

        // Null / Bool
        if matches!(s, "NOIENT" | "nul" | "nulz") { return Ok(Expr::Null); }
        if matches!(s, "VRAI" | "vrai") { return Ok(Expr::Bool(true)); }
        if matches!(s, "FAUX" | "faux") { return Ok(Expr::Bool(false)); }

        // nouveau Classe(args)
        if s.starts_with("nouveau ") {
            let rest = s[8..].trim();
            let lparen = rest.find('(')
                .ok_or_else(|| FariError::at("Syntaxe: nouveau Classe(args)", line))?;
            let rparen = rest.rfind(')')
                .ok_or_else(|| FariError::at("Syntaxe: nouveau Classe(args)", line))?;
            if rparen < lparen {
                return Err(FariError::at("Syntaxe: nouveau Classe(args)", line));
            }
            let class_name = rest[..lparen].trim().to_string();
            let args_str = rest[lparen+1..rparen].trim();
            let args = if args_str.is_empty() { vec![] } else {
                parse_call_args(args_str, line)?
                    .into_iter()
                    .map(|a| self.parse_expr(&a, line))
                    .collect::<FariResult<Vec<_>>>()?
            };
            return Ok(Expr::New { class: class_name, args, line });
        }

        // Integer
        if let Ok(n) = s.parse::<i64>() { return Ok(Expr::Int(n)); }

        // Float
        if let Ok(f) = s.parse::<f64>() { return Ok(Expr::Float(f)); }

        // String literal (with interpolation)
        if (s.starts_with('"') && s.ends_with('"') && s.len() >= 2) ||
           (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2) {
            let quote = s.chars().next().unwrap();
            let raw = &s[1..s.len() - 1];
            return self.process_string(raw, quote, line);
        }

        // List literal [ ... ] (pas un index sur littéral comme [1,2][5])
        if s.starts_with('[') && s.ends_with(']') && matching_close(s, '[', ']') == s.len() - 1 {
            let inner = s[1..s.len()-1].trim();
            if inner.is_empty() { return Ok(Expr::List(vec![])); }
            // Compréhension : [expr por cadhuna var in iter si cond]
            if let Some(pc) = find_str_outside_string(inner, " por cadhuna ") {
                let expr_str = inner[..pc].trim();
                let rest = inner[pc + 13..].trim();
                let (var, iter_e, cond_e) = self.parse_comp_clause(rest, line)?;
                return Ok(Expr::ListComp {
                    expr: Box::new(self.parse_expr(expr_str, line)?),
                    var, iter: Box::new(iter_e), cond: cond_e.map(Box::new),
                });
            }
            let parts = split_outside_string_delim(inner, ',');
            let elems = parts.iter()
                .map(|p| self.parse_expr(p.trim(), line))
                .collect::<FariResult<Vec<_>>>()?;
            return Ok(Expr::List(elems));
        }

        // Dict literal { ... }
        if s.starts_with('{') && s.ends_with('}') {
            let inner = s[1..s.len()-1].trim();
            if inner.is_empty() { return Ok(Expr::Dict(vec![])); }
            // Compréhension : {clé: val por cadhuna var in iter si cond}
            if let Some(pc) = find_str_outside_string(inner, " por cadhuna ") {
                let kv_str = inner[..pc].trim();
                let rest = inner[pc + 13..].trim();
                let colon = find_colon_outside_string(kv_str)
                    .ok_or_else(|| FariError::at("Compréhension de dict : 'clé: valeur' attendu.", line))?;
                let (var, iter_e, cond_e) = self.parse_comp_clause(rest, line)?;
                return Ok(Expr::DictComp {
                    key: Box::new(self.parse_expr(kv_str[..colon].trim(), line)?),
                    val: Box::new(self.parse_expr(kv_str[colon+1..].trim(), line)?),
                    var, iter: Box::new(iter_e), cond: cond_e.map(Box::new),
                });
            }
            let pairs_str = split_outside_string_delim(inner, ',');
            let mut pairs = Vec::new();
            for pair in pairs_str {
                let pair = pair.trim();
                // Try : separator first, then <-
                if let Some(colon) = find_colon_outside_string(pair) {
                    let k = pair[..colon].trim();
                    let v = pair[colon+1..].trim();
                    pairs.push((self.parse_expr(k, line)?, self.parse_expr(v, line)?));
                } else if let Some(arrow) = find_arrow(pair) {
                    let k = pair[..arrow].trim();
                    let v = pair[arrow+2..].trim();
                    pairs.push((self.parse_expr(k, line)?, self.parse_expr(v, line)?));
                }
            }
            return Ok(Expr::Dict(pairs));
        }

        // Parenthesized expression
        if s.starts_with('(') && s.ends_with(')') && matching_close(s, '(', ')') == s.len() - 1 {
            return self.parse_expr(&s[1..s.len()-1], line);
        }

        // Index / Slice : se termine par `[...]`. Doit passer AVANT le bloc
        // point car l'indexation est l'opération postfixe la plus externe :
        // `obj.attr[i]` = `(obj.attr)[i]`, pas `obj.(attr[i])`.
        if s.ends_with(']') {
            if let Some(lb) = find_last_bracket_open(s) {
                if lb > 0 {
                    let obj_str = &s[..lb];
                    let idx_str = &s[lb+1..s.len()-1];
                    // Slice: obj[start..end] or obj[start..end pas step]
                    if let Some(dd) = find_str_outside_string(idx_str, "..") {
                        let start_str = idx_str[..dd].trim();
                        let after = idx_str[dd+2..].trim();
                        let (end_str, step_str) = if let Some(pp) = find_str_outside_string(after, " pas ") {
                            (after[..pp].trim(), Some(after[pp+5..].trim()))
                        } else {
                            (after, None)
                        };
                        let start_e = if start_str.is_empty() { None } else { Some(Box::new(self.parse_expr(start_str, line)?)) };
                        let end_e   = if end_str.is_empty()   { None } else { Some(Box::new(self.parse_expr(end_str, line)?)) };
                        let step_e  = step_str.map(|ss| self.parse_expr(ss, line).map(Box::new)).transpose()?;
                        return Ok(Expr::Slice {
                            obj:   Box::new(self.parse_primary(obj_str, line)?),
                            start: start_e,
                            end:   end_e,
                            step:  step_e,
                        });
                    }
                    return Ok(Expr::Index {
                        obj: Box::new(self.parse_primary(obj_str, line)?),
                        index: Box::new(self.parse_expr(idx_str, line)?),
                    });
                }
            }
        }

        // Method call / attribute access: find LAST unquoted dot (enables chaining)
        if let Some(dot_pos) = find_last_dot_outside(s) {
            if dot_pos > 0 {
                let obj_str = &s[..dot_pos];
                let rest = &s[dot_pos+1..];
                let obj = self.parse_primary(obj_str, line)?;
                // Method call: rest = methode(args)
                if let Some(lp) = rest.find('(') {
                    if rest.ends_with(')') {
                        let method = rest[..lp].trim().to_string();
                        let args_str = rest[lp+1..rest.len()-1].trim();
                        let args = if args_str.is_empty() { vec![] } else {
                            parse_call_args(args_str, line)?
                                .into_iter()
                                .map(|s| self.parse_expr(&s, line))
                                .collect::<FariResult<Vec<_>>>()?
                        };
                        return Ok(Expr::MethodCall { obj: Box::new(obj), method, args, line });
                    }
                }
                // Attribute
                return Ok(Expr::Attr { obj: Box::new(obj), attr: rest.trim().to_string() });
            }
        }

        // Function call: name(args)
        if s.ends_with(')') {
            if let Some(lp) = find_lparen_for_call(s) {
                let callee_str = s[..lp].trim();
                let args_str = s[lp+1..s.len()-1].trim();
                let args = if args_str.is_empty() { vec![] } else {
                    parse_call_args(args_str, line)?
                        .into_iter()
                        .map(|a| self.parse_expr(&a, line))
                        .collect::<FariResult<Vec<_>>>()?
                };
                // Nom simple → Call (résolution builtin / fonction par nom).
                // Sinon (ex. f(a)(b), (lambda)(x), tab[i](y)) → appel sur expression.
                if is_valid_ident(callee_str) {
                    return Ok(Expr::Call { name: callee_str.to_string(), args, line });
                }
                return Ok(Expr::CallExpr {
                    callee: Box::new(self.parse_primary(callee_str, line)?),
                    args,
                    line,
                });
            }
        }

        // Variable
        if is_valid_ident(s) {
            return Ok(Expr::Ident(s.to_string()));
        }

        Err(FariError::at(format!("Expression non reconnue : '{}'", s), line))
    }

    fn process_string(&self, raw: &str, _quote: char, line: usize) -> FariResult<Expr> {
        // Process escape sequences and {expr} interpolation
        let _result = String::new();
        let mut parts: Vec<Expr> = Vec::new();
        let mut current = String::new();
        let mut chars = raw.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => current.push('\n'),
                    Some('t') => current.push('\t'),
                    Some('r') => current.push('\r'),
                    Some('"') => current.push('"'),
                    Some('\'') => current.push('\''),
                    Some('\\') => current.push('\\'),
                    Some(c) => { current.push('\\'); current.push(c); }
                    None => {}
                }
            } else if c == '{' {
                // `{{` → accolade littérale (échappement), pas une interpolation.
                if chars.peek() == Some(&'{') {
                    chars.next();
                    current.push('{');
                    continue;
                }
                // Start of interpolation
                let mut depth = 1;
                let mut inner = String::new();
                for ic in chars.by_ref() {
                    if ic == '{' { depth += 1; inner.push(ic); }
                    else if ic == '}' {
                        depth -= 1;
                        if depth == 0 { break; }
                        inner.push(ic);
                    } else {
                        inner.push(ic);
                    }
                }
                // We have interpolated content
                if !current.is_empty() {
                    parts.push(Expr::Str(current.clone()));
                    current.clear();
                }
                parts.push(self.parse_expr(&inner, line)?);
            } else if c == '}' {
                // `}}` → accolade littérale ; `}` seul → `}` littéral.
                if chars.peek() == Some(&'}') { chars.next(); }
                current.push('}');
            } else {
                current.push(c);
            }
        }

        if parts.is_empty() {
            return Ok(Expr::Str(current));
        }

        if !current.is_empty() {
            parts.push(Expr::Str(current));
        }

        // Base texte vide : une interpolation produit toujours une chaîne,
        // même seule (« {x} » → texte de x, jamais la valeur brute).
        let mut result_expr = Expr::Str(String::new());
        for part in parts {
            result_expr = Expr::BinOp {
                left: Box::new(result_expr),
                op: BinOp::Add,
                right: Box::new(part),
            };
        }
        Ok(result_expr)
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

fn find_arrow(s: &str) -> Option<usize> {
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == '(' || c == '[' || c == '{' { depth += 1; }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; }
            else if c == '<' && i + 1 < bytes.len() && bytes[i+1] == b'-' && depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn has_arrow_outside_string(s: &str) -> bool {
    find_arrow(s).is_some()
}

fn find_keyword_in(s: &str) -> Option<usize> {
    // Find " in " as a keyword separator in "var in collection"
    let mut in_str = false;
    let mut quote = ' ';
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if s.is_char_boundary(i) && s.is_char_boundary(i + 4) && &s[i..i+4] == " in " {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn rfind_outside_string(s: &str, pat: &str) -> Option<usize> {
    let mut last = None;
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let pb = pat.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == '(' || c == '[' || c == '{' { depth += 1; }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; }
            else if depth == 0 && i + pb.len() <= bytes.len() && &bytes[i..i+pb.len()] == pb {
                last = Some(i);
            }
        }
        i += 1;
    }
    last
}

fn find_str_outside_string(s: &str, pat: &str) -> Option<usize> {
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let pb = pat.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == '(' || c == '[' || c == '{' { depth += 1; }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; }
            else if depth == 0 && i + pb.len() <= bytes.len() && &bytes[i..i+pb.len()] == pb {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Normalise l'espacement des opérateurs dans une expression : `2*10` → `2 * 10`.
///
/// Le parser d'expressions découpe sur des opérateurs entourés d'espaces ; cette
/// passe insère ces espaces de façon sûre, sans toucher :
/// - au contenu des chaînes (copié verbatim) ;
/// - aux séquences `..` (slice) et `<-` (affectation) ;
/// - aux `.` (décimaux / accès méthode) ;
/// - aux signes d'exposant scientifique (`1e-10`) ;
/// - au `-`/`+` unaire (collé à son opérande).
fn normalize_expr_ops(s: &str) -> String {
    // Itération par *caractères* (et non octets) : un contenu non-ASCII
    // (accents, etc.) doit traverser la normalisation sans être altéré.
    // Une version octet-par-octet (`bytes[i] as char`) double-encodait l'UTF-8
    // (`é` → `Ã©`), corrompant chaînes et identifiants accentués.
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(s.len() + 16);

    fn sep_before(out: &mut String) {
        if !out.is_empty() && !out.ends_with(' ') { out.push(' '); }
    }

    let mut i = 0;
    while i < n {
        let c = chars[i];

        // Chaîne littérale : copier verbatim (guillemets simples ou doubles)
        if c == '"' || c == '\'' {
            let quote = c;
            out.push(c);
            i += 1;
            while i < n {
                let d = chars[i];
                out.push(d);
                if d == '\\' && i + 1 < n {
                    out.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                i += 1;
                if d == quote { break; }
            }
            continue;
        }

        // Espaces : on les normalise à un seul (hors chaînes l'espacement n'est pas signifiant)
        if c == ' ' || c == '\t' {
            sep_before(&mut out);
            i += 1;
            continue;
        }

        let c1 = if i + 1 < n { chars[i + 1] } else { '\0' };

        // Séquences préservées telles quelles (pas d'espaces ajoutés)
        if (c, c1) == ('.', '.') || (c, c1) == ('<', '-') {
            out.push(c);
            out.push(c1);
            i += 2;
            continue;
        }

        // Opérateurs binaires à deux caractères
        if matches!((c, c1),
            ('*', '*') | ('/', '/') | ('<', '=') | ('>', '=') | ('=', '=') | ('!', '=')) {
            sep_before(&mut out);
            out.push(c);
            out.push(c1);
            out.push(' ');
            i += 2;
            continue;
        }

        // '+' / '-' : distinguer unaire de binaire
        if c == '-' || c == '+' {
            let prev = out.trim_end().chars().last();
            // Signe d'exposant scientifique : <chiffre>e<signe>  →  collé
            let exp_sign = matches!(prev, Some('e') | Some('E'))
                && out.trim_end().chars().rev().nth(1).is_some_and(|d| d.is_ascii_digit());
            let binary = matches!(prev,
                Some(ch) if ch.is_alphanumeric() || ch == '_' || ch == ')' || ch == ']' || ch == '}' || ch == '"' || ch == '\'' || ch == '.');
            if exp_sign {
                out.push(c); // partie du littéral, collé
            } else if binary {
                sep_before(&mut out);
                out.push(c);
                out.push(' ');
            } else {
                // Unaire : séparé du token précédent mais collé à l'opérande
                sep_before(&mut out);
                out.push(c);
            }
            i += 1;
            continue;
        }

        // Opérateurs binaires à un caractère
        if matches!(c, '*' | '/' | '%' | '<' | '>' | '=') {
            sep_before(&mut out);
            out.push(c);
            out.push(' ');
            i += 1;
            continue;
        }

        // Caractère ordinaire
        out.push(c);
        i += 1;
    }

    out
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

fn split_outside_string(s: &str, sep: &str) -> Vec<String> {
    // Itération par caractères : `current` doit conserver l'UTF-8 verbatim.
    // (Une version octet-par-octet corrompait le contenu non-ASCII des chaînes
    // opérandes, ex. `"é" + "!"` → `Ã©!`.) Les séparateurs visés sont ASCII,
    // donc `s[i..].starts_with(sep)` est correct au niveau caractère.
    let mut parts = Vec::new();
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let mut current = String::new();
    let sep_len = sep.chars().count();
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if in_str {
            if c == '\\' {
                current.push(c);
                if let Some((_, d)) = it.next() { current.push(d); }
                continue;
            }
            if c == quote { in_str = false; }
            current.push(c);
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; current.push(c); }
            else if c == '(' || c == '[' || c == '{' { depth += 1; current.push(c); }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; current.push(c); }
            else if depth == 0 && s[i..].starts_with(sep) {
                parts.push(current.clone());
                current.clear();
                // `c` (1er caractère de `sep`) déjà consommé : avaler le reste.
                for _ in 0..sep_len - 1 { it.next(); }
                continue;
            } else {
                current.push(c);
            }
        }
    }
    parts.push(current);
    parts
}

fn split_outside_string_delim(s: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let mut current = String::new();
    for c in s.chars() {
        if in_str {
            if c == quote { in_str = false; }
            current.push(c);
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; current.push(c); }
            else if c == '(' || c == '[' || c == '{' { depth += 1; current.push(c); }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; current.push(c); }
            else if c == sep && depth == 0 {
                parts.push(current.clone());
                current.clear();
            } else {
                current.push(c);
            }
        }
    }
    if !current.trim().is_empty() { parts.push(current); }
    parts
}

fn find_colon_outside_string(s: &str) -> Option<usize> {
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == '(' || c == '[' || c == '{' { depth += 1; }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; }
            else if c == ':' && depth == 0 { return Some(i); }
        }
        i += 1;
    }
    None
}

fn find_last_dot_outside(s: &str) -> Option<usize> {
    let mut last = None;
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == '(' || c == '[' || c == '{' { depth += 1; }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; }
            else if c == '.' && depth == 0 && i > 0 {
                last = Some(i);
            }
        }
        i += 1;
    }
    last
}

fn find_last_bracket_open(s: &str) -> Option<usize> {
    // Find the '[' that matches the last ']'
    if !s.ends_with(']') { return None; }
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut i = bytes.len() - 1;
    loop {
        let c = bytes[i] as char;
        if c == ']' { depth += 1; }
        else if c == '[' {
            depth -= 1;
            if depth == 0 { return Some(i); }
        }
        if i == 0 { break; }
        i -= 1;
    }
    None
}

fn find_lparen_for_call(s: &str) -> Option<usize> {
    if !s.ends_with(')') { return None; }
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut i = bytes.len() - 1;
    let in_str = false;
    let _quote = ' ';
    // Track from end
    loop {
        let c = bytes[i] as char;
        if !in_str {
            if c == ')' { depth += 1; }
            else if c == '(' {
                depth -= 1;
                if depth == 0 {
                    // Préfixe non vide = appelable (nom simple → Call ;
                    // expression → CallExpr). Vide = simple parenthésage, pas un appel.
                    let name_part = s[..i].trim();
                    if name_part.is_empty() { return None; }
                    return Some(i);
                }
            }
        }
        if i == 0 { break; }
        i -= 1;
    }
    None
}

fn matching_close(s: &str, open: char, close: char) -> usize {
    let mut depth = 0usize;
    let mut in_str = false;
    let mut quote = ' ';
    for (i, c) in s.char_indices() {
        if in_str {
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == open { depth += 1; }
            else if c == close {
                depth -= 1;
                if depth == 0 { return i; }
            }
        }
    }
    s.len()
}

fn is_valid_ident(s: &str) -> bool {
    if s.is_empty() { return false; }
    let mut chars = s.chars();
    let first = chars.next().unwrap();
    (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn find_eq_default(s: &str) -> Option<usize> {
    let mut in_str = false;
    let mut quote = ' ';
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if c == '\\' { i += 2; continue; }
            if c == quote { in_str = false; }
        } else {
            if c == '"' || c == '\'' { in_str = true; quote = c; }
            else if c == '(' || c == '[' || c == '{' { depth += 1; }
            else if c == ')' || c == ']' || c == '}' { depth -= 1; }
            else if c == '=' && depth == 0 {
                let prev = if i > 0 { bytes[i-1] as char } else { ' ' };
                let next = if i + 1 < bytes.len() { bytes[i+1] as char } else { ' ' };
                if prev != '!' && prev != '<' && prev != '>' && prev != '=' && next != '=' {
                    return Some(i);
                }
            }
        }
        i += 1;
    }
    None
}

fn parse_param_list(s: &str, line: usize, file: &str) -> FariResult<Vec<Param>> {
    if s.trim().is_empty() { return Ok(vec![]); }
    let parts = split_outside_string_delim(s, ',');
    let empty: Vec<String> = vec![];
    let temp_parser = Parser::new(&empty, file);
    let mut params = Vec::new();
    for p in parts {
        let p = p.trim();
        // Support both '=' and '<-' as default separators
        let sep = find_eq_default(p).map(|i| (i, 1usize))
            .or_else(|| find_arrow(p).map(|i| (i, 2usize)));
        let (head, default) = if let Some((pos, len)) = sep {
            let default_str = p[pos+len..].trim();
            let default_expr = temp_parser.parse_expr(default_str, line)?;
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

pub fn parse_call_args(s: &str, _line: usize) -> FariResult<Vec<String>> {
    if s.trim().is_empty() { return Ok(vec![]); }
    Ok(split_outside_string_delim(s, ',')
        .into_iter()
        .map(|s| s.trim().to_string())
        .collect())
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
