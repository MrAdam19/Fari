//! Lexer Fari — découpe le texte source en jetons.
//!
//! Principes :
//!
//! - **Total** : `lex` n'échoue et ne panique jamais. Un caractère inconnu, un
//!   nombre mal formé ou une chaîne non fermée devient un jeton d'erreur
//!   (`Unknown`, `BadNumber`, `StrLit::terminated == false`) que le parser
//!   signalera avec sa position, s'il n'a pas une bonne raison de l'accepter
//!   (arguments « bareword » du navigateur : `visita https://…`).
//! - **Sans mots réservés** : `et`, `si`, `in`, `pas`… sont des `Ident`. En Fari
//!   ces mots sont contextuels (`pas <- 2` est une affectation valide, `obj.in`
//!   un attribut) : seul le parser connaît le contexte. Voir `Token::is_word`.
//! - **Lignes logiques** : `Newline` sépare des lignes *logiques*. Une ligne se
//!   prolonge si un crochet reste ouvert, si elle finit par un opérateur, si la
//!   suivante commence par un opérateur, ou avec `\`. Une commande « bareword »
//!   (`visita https://exemple.com/`) ne se prolonge qu'avec `\`.
//! - **Positions exactes** : chaque jeton porte ses bornes en octets dans la
//!   source et sa ligne physique. Les bornes tombent toujours sur des frontières
//!   de caractères.

use crate::ast::BinOp;

/// Verbes du navigateur utilisables sans parenthèses (`clic "#b"`).
pub(crate) const COMMANDS: &[&str] = &[
    "visita", "atende", "lit", "clic", "escriu", "captura", "depausa",
    "pdf", "glisser", "permetre", "bloquer", "rediriger", "substituer",
    "authentifier", "survoler", "focaliser", "selectionner", "cocher",
    "soumettre", "touche", "taper", "atende_url", "atende_texte", "atende_absent",
];

/// `word` suivi de `rest` a-t-il la forme d'une commande ? Le verbe, un blanc,
/// puis un argument — et non un opérateur (`lit <- 3`) ou un appel (`lit(x)`).
pub(crate) fn is_command(word: &str, rest: &str) -> bool {
    COMMANDS.contains(&word)
        && rest.starts_with(is_blank)
        && rest.trim_start_matches(is_blank).starts_with(|c: char| c == '"' || c == '.' || c.is_alphanumeric())
}

/// Imbrication maximale de chaînes interpolées (`"{f("{g("…")}")}"`).
const MAX_INTERP_DEPTH: usize = 16;

/// Nombre de chaînes mal formées au-delà duquel on ne cherche plus leurs
/// interpolations imbriquées.
const MAX_UNBALANCED: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    /// Entier hors de `i64` : le parser en fait un flottant, ou `i64::MIN` si
    /// la magnitude est 9223372036854775808 précédée d'un `-`.
    IntOverflow(String),
    Float(f64),
    /// `2x`, `0xFF`, `1_000`, `2e`…
    BadNumber(String),
    Str(StrLit),

    LParen, RParen,
    LBracket, RBracket,
    LBrace, RBrace,
    Comma, Colon, Dot, DotDot,

    Plus, Minus, Star, StarStar, Slash, SlashSlash, Percent,
    Eq, EqEq, NotEq, Lt, Le, Gt, Ge,

    /// `<-`
    Arrow,
    /// `+<-`, `-<-`, `*<-`, `/<-`, `%<-`, `**<-`, `//<-`
    OpArrow(BinOp),

    /// Fin de ligne logique.
    Newline,
    Eof,
    /// `$ commande` en début d'instruction : la commande (sans le `$`), qui
    /// se prolonge sur les lignes suivantes tant que le shell la juge
    /// incomplète (guillemet ouvert, `|` final, document `<<FIN`…).
    Shell(String),
    /// `$(commande)` ; `closed` vaut faux si le `)` manque.
    Capture { cmd: String, closed: bool },
    /// Caractère sans signification en Fari.
    Unknown(char),

    // ── Notation mathématique ──
    /// `×` : produit vectoriel entre deux vecteurs, produit sinon.
    Croix,
    /// `∈`, `∉`
    Dans, PasDans,
    /// `√`, `∛`, `∜` : indice de la racine.
    Racine(u8),
    /// Exposant en caractères surélevés (`²`, `⁻¹`, `ⁿ⁺¹`), en écriture ordinaire.
    Exposant(String),
    /// `ᵀ` : transposée.
    Transposee,
    /// `!` : factorielle (`!=` reste « différent de »).
    Bang,
    /// `°` : degrés.
    Degre,
    /// `|` : valeur absolue `|x|`.
    Barre,
    /// `⌊` `⌋` `⌈` `⌉`
    PlancherG, PlancherD, PlafondG, PlafondD,
    /// `±` (ou `+/-`) : mesure et son incertitude, `9.81 ± 0.02`.
    PlusMoins,
    /// Nombre exact écrit `½`, `2¾` : « n/d ».
    Exact(String),
}

/// Littéral de chaîne, échappements résolus et interpolations déjà découpées.
#[derive(Debug, Clone, PartialEq)]
pub struct StrLit {
    pub quote: char,
    pub parts: Vec<StrPart>,
    pub terminated: bool,
    /// `"""…"""` : texte sur plusieurs lignes.
    pub triple: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrPart {
    Text(String),
    /// `{expr}`. Les jetons se terminent par `Eof` et leurs positions sont
    /// celles du fichier complet. `closed` vaut faux si le `}` manque.
    Interp { tokens: Vec<Token>, closed: bool },
    /// Imbrication au-delà de `MAX_INTERP_DEPTH`.
    TooDeep,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: Tok,
    /// Bornes en octets dans la source : `src[start..end]` est le texte exact.
    pub start: usize,
    pub end: usize,
    /// Ligne physique, à partir de 1.
    pub line: usize,
    /// Précédé d'un blanc, d'un saut de ligne ou du début de la source.
    pub space_before: bool,
}

impl Token {
    /// Vrai si le jeton est le mot `w` (mot-clé contextuel ou identifiant).
    pub fn is_word(&self, w: &str) -> bool {
        matches!(&self.kind, Tok::Ident(s) if s == w)
    }

    /// Texte source exact du jeton.
    pub fn text<'s>(&self, src: &'s str) -> &'s str {
        &src[self.start..self.end]
    }

    /// Colonne (en caractères, à partir de 1) du début du jeton.
    pub fn column(&self, src: &str) -> usize {
        let line_start = src[..self.start].rfind('\n').map_or(0, |p| p + 1);
        src[line_start..self.start].chars().count() + 1
    }

    /// Le jeton peut-il terminer une valeur ? (`x`, `3`, `"s"`, `)`, `]`, `}`)
    pub(crate) fn ends_value(&self) -> bool {
        matches!(self.kind,
            Tok::Ident(_) | Tok::Int(_) | Tok::IntOverflow(_) | Tok::Float(_)
            | Tok::BadNumber(_) | Tok::Str(_) | Tok::Capture { .. }
            | Tok::RParen | Tok::RBracket | Tok::RBrace
            | Tok::Exact(_) | Tok::Exposant(_) | Tok::Transposee | Tok::Bang | Tok::Degre
            | Tok::PlancherD | Tok::PlafondD)
    }
}

/// Les derniers jetons sont-ils un nombre suivi de `%` (`5 %`, `5%`) ?
pub(crate) fn pourcentage_final(toks: &[Token]) -> bool {
    let n = toks.len();
    n >= 2 && toks[n - 1].kind == Tok::Percent
        && matches!(toks[n - 2].kind, Tok::Int(_) | Tok::Float(_) | Tok::IntOverflow(_) | Tok::Exact(_))
}

/// Découpe une source complète. Le résultat se termine toujours par `Eof`,
/// précédé d'un `Newline` si la source contient au moins un jeton.
pub fn lex(src: &str) -> Vec<Token> {
    Lexer::new(src, 0, src.len(), 1, 0).run()
}

/// Découpe un fragment d'une ligne (une expression) : ni `Newline`, ni
/// commentaires, seulement des jetons et `Eof`.
pub fn lex_fragment(src: &str) -> Vec<Token> {
    let mut lexer = Lexer::new(src, 0, src.len(), 1, 0);
    lexer.fragment = true;
    lexer.run()
}

struct Lexer<'s> {
    src: &'s str,
    pos: usize,
    end: usize,
    line: usize,
    /// Ouvrants moins fermants de la ligne logique. Signé : `)(` ne laisse rien
    /// d'ouvert.
    brackets: isize,
    /// 0 pour le fichier, > 0 à l'intérieur d'une interpolation.
    interp_depth: usize,
    /// Expression isolée ou interpolation : les sauts de ligne sont des blancs.
    fragment: bool,
    tokens: Vec<Token>,
    /// Saut de ligne en attente : annulé si le jeton suivant est une
    /// continuation (`.`, `+`, `et`…).
    pending_newline: Option<(usize, usize)>,
    /// Un `\` de fin de ligne a été vu depuis le dernier jeton.
    explicit_cont: bool,
    /// La ligne en cours est (ou finit par) une commande « bareword ».
    command: bool,
    /// Chaînes lues selon la règle simple, faute d'accolades équilibrées.
    unbalanced: usize,
}

impl<'s> Lexer<'s> {
    fn new(src: &'s str, start: usize, end: usize, line: usize, interp_depth: usize) -> Self {
        Lexer {
            src, pos: start, end, line,
            brackets: 0, interp_depth,
            fragment: interp_depth > 0,
            tokens: Vec::new(),
            pending_newline: None,
            explicit_cont: false,
            command: false,
            unbalanced: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..self.end].chars().next()
    }

    fn rest(&self) -> &'s str {
        &self.src[self.pos..self.end]
    }

    fn run(mut self) -> Vec<Token> {
        while let Some(c) = self.peek() {
            match c {
                '\n' => {
                    if self.fragment { self.line += 1 } else { self.newline() }
                    self.pos += 1;
                }
                c if is_blank(c) => self.pos += c.len_utf8(),
                '#' if !self.fragment => self.skip_comment(),
                '\\' if self.at_explicit_continuation() => {
                    self.explicit_cont = true;
                    self.pos += 1;
                }
                '"' | '\'' if self.rest().as_bytes().starts_with(&[c as u8; 3]) => {
                    let debut = self.pos;
                    self.triple_string(debut, debut, c, false);
                }
                '"' | '\'' => self.string(c),
                c if c.is_ascii_digit() => self.number(),
                '.' if self.at_leading_dot_number() => self.number(),
                c if exposant(c).is_some() => self.exposant(),
                c if fraction_vulgaire(c).is_some() => {
                    let (n, d) = fraction_vulgaire(c).unwrap_or((0, 1));
                    let start = self.pos;
                    self.pos += c.len_utf8();
                    self.push(Tok::Exact(format!("{n}/{d}")), start, self.line);
                }
                c if is_ident_start(c) => self.ident(),
                '$' => self.dollar(),
                _ => self.operator(c),
            }
        }
        self.finish()
    }

    fn finish(mut self) -> Vec<Token> {
        let (pos, line) = self.pending_newline.take().unwrap_or((self.end, self.line));
        if !self.fragment && !self.tokens.is_empty() {
            self.tokens.push(Token { kind: Tok::Newline, start: pos, end: pos, line, space_before: false });
        }
        self.tokens.push(Token {
            kind: Tok::Eof, start: self.end, end: self.end, line: self.line, space_before: false,
        });
        self.tokens
    }

    // ─── Lignes logiques ───────────────────────────────────────────────────

    fn newline(&mut self) {
        let line = self.line;
        self.line += 1;
        if self.pending_newline.is_some() || self.explicit_cont { return; }
        if self.brackets > 0 && !self.command { return; }
        match self.tokens.last() {
            None => {}
            Some(_) if self.command => self.pending_newline = Some((self.pos, line)),
            Some(t) if self.ends_with_continuation(t) => {}
            Some(_) => self.pending_newline = Some((self.pos, line)),
        }
    }

    /// La ligne se prolonge si son dernier jeton est un opérateur, une virgule
    /// ou `et` / `ou` / `non`.
    fn ends_with_continuation(&self, t: &Token) -> bool {
        match &t.kind {
            Tok::Str(_) | Tok::Shell(_) | Tok::Capture { .. } => false,
            // `quet taux <- 5 %` : un pourcentage, pas un modulo inachevé.
            Tok::Percent if pourcentage_final(&self.tokens) => false,
            Tok::Ident(w) => t.space_before && matches!(w.as_str(), "et" | "ou" | "non"),
            // `|` n'en est pas : `|x|` finit souvent une ligne.
            _ => t.text(self.src).ends_with(
                ['+', '-', '*', '/', '%', '<', '>', '=', ',', '&', '^',
                 '×', '·', '÷', '−', '≤', '≥', '≠', '∈', '∉']),
        }
    }

    /// Le jeton, en tête de ligne, prolonge-t-il la ligne précédente ?
    fn starts_with_continuation(&self, t: &Token) -> bool {
        match &t.kind {
            Tok::Str(_) | Tok::Shell(_) | Tok::Capture { .. } => false,
            Tok::Ident(w) => matches!(w.as_str(), "et" | "ou")
                && self.src[t.end..].chars().next().is_none_or(|c| c == '#' || c == '\n' || is_blank(c)),
            Tok::NotEq => true,
            _ => t.text(self.src).starts_with(
                ['.', '+', '-', '*', '/', '%', '<', '>', '=', '&', '^',
                 '×', '·', '÷', '−', '≤', '≥', '≠', '∈', '∉']),
        }
    }

    fn skip_comment(&mut self) {
        self.pos = self.rest().find('\n').map_or(self.end, |n| self.pos + n);
    }

    /// `\` suivi seulement de blancs (ou d'un commentaire) jusqu'à la fin de ligne.
    fn at_explicit_continuation(&self) -> bool {
        !self.fragment
            && matches!(
                self.rest()[1..].trim_start_matches(is_blank).chars().next(),
                None | Some('\n') | Some('#'))
    }

    fn push(&mut self, kind: Tok, start: usize, line: usize) {
        let space_before = self.src[..start].chars().next_back()
            .is_none_or(|c| c == '\n' || is_blank(c));
        let tok = Token { kind, start, end: self.pos, line, space_before };
        if let Some((pos, nl_line)) = self.pending_newline.take() {
            if self.command || !self.starts_with_continuation(&tok) {
                // `tok` peut être lui-même un crochet déjà compté.
                self.brackets = match tok.kind {
                    Tok::LParen | Tok::LBracket | Tok::LBrace => 1,
                    Tok::RParen | Tok::RBracket | Tok::RBrace => -1,
                    _ => 0,
                };
                self.tokens.push(Token {
                    kind: Tok::Newline, start: pos, end: pos + 1, line: nl_line, space_before: false,
                });
                self.command = false;
            }
        }
        // Début d'instruction : en tête de ligne, ou après le `:` d'un en-tête.
        if let Tok::Ident(w) = &tok.kind {
            let first = match self.tokens.last().map(|t| &t.kind) {
                None | Some(Tok::Newline) => true,
                Some(Tok::Colon) => self.brackets == 0,
                _ => false,
            };
            self.command |= first && !self.fragment && is_command(w, &self.src[tok.end..self.end]);
        }
        self.explicit_cont = false;
        self.tokens.push(tok);
    }

    // ─── Commandes du shell ──────────────────────────────────────────────

    /// `$(commande)` partout ; `$ commande` en début d'instruction ; sinon un
    /// `$` inconnu.
    fn dollar(&mut self) {
        let start = self.pos;
        let line = self.line;
        let apres = &self.src[start + 1..self.end];
        if apres.starts_with('(') {
            let debut = start + 2;
            let (cmd, closed, fin) = match crate::shell::syntaxe::fin_parenthese(&self.src[..self.end], debut) {
                Some(f) => (self.src[debut..f].to_string(), true, f + 1),
                None => (self.src[debut..self.end].to_string(), false, self.end),
            };
            self.line += self.src[start..fin].matches('\n').count();
            self.pos = fin;
            self.push(Tok::Capture { cmd, closed }, start, line);
            return;
        }
        if !self.fragment && self.at_statement_start() && apres.chars().next().is_none_or(|c| c == '\n' || is_blank(c)) {
            // Jusqu'au bout de la ligne, et au-delà tant que le shell trouve la
            // commande incomplète.
            let debut = start + 1;
            let mut fin = self.end_of_line(debut);
            while fin < self.end
                && crate::shell::syntaxe::analyser(&self.src[debut..fin]) == Err(crate::shell::syntaxe::Erreur::Incomplete)
            {
                fin = self.end_of_line(fin + 1);
            }
            let cmd = self.src[debut..fin].trim().to_string();
            self.line += self.src[start..fin].matches('\n').count();
            self.pos = fin;
            self.push(Tok::Shell(cmd), start, line);
            return;
        }
        self.pos += 1;
        self.push(Tok::Unknown('$'), start, line);
    }

    fn end_of_line(&self, from: usize) -> usize {
        self.src[from..self.end].find('\n').map_or(self.end, |n| from + n)
    }

    /// Le prochain jeton commence-t-il une instruction ?
    fn at_statement_start(&self) -> bool {
        self.pending_newline.is_some()
            || match self.tokens.last().map(|t| &t.kind) {
                None | Some(Tok::Newline) => true,
                Some(Tok::Colon) => self.brackets == 0,
                _ => false,
            }
    }

    // ─── Mots et opérateurs ────────────────────────────────────────────────

    fn ident(&mut self) {
        let start = self.pos;
        let len = self.rest().find(|c| !is_ident_char(c)).unwrap_or(self.rest().len());
        // `r"…"`, `r'…'` : texte brut, sans échappement ni interpolation.
        if len == 1 && self.rest().starts_with('r') {
            if let Some(quote) = self.rest()[1..].chars().next().filter(|&c| c == '"' || c == '\'') {
                if self.rest().as_bytes()[1..].starts_with(&[quote as u8; 3]) {
                    self.triple_string(start, start + 1, quote, true);
                } else {
                    self.raw_string(start, quote);
                }
                return;
            }
        }
        // `πr²` : π suivi d'un nom, comme en mathématiques (π·r²).
        let len = if self.rest().starts_with('π') && len > 'π'.len_utf8() { 'π'.len_utf8() } else { len };
        self.pos += len;
        self.push(Tok::Ident(self.src[start..self.pos].to_string()), start, self.line);
    }

    /// Suite de caractères surélevés : `²`, `⁻¹`, `ⁿ⁺¹`.
    fn exposant(&mut self) {
        let start = self.pos;
        let mut texte = String::new();
        while let Some(c) = self.peek().and_then(exposant) {
            texte.push(c);
            self.pos += self.peek().map_or(1, char::len_utf8);
        }
        self.push(Tok::Exposant(texte), start, self.line);
    }

    fn operator(&mut self, c: char) {
        // Symboles mathématiques qui sont des mots de Fari.
        let mot = match c {
            '∧' => Some("et"),
            '∨' => Some("ou"),
            '¬' => Some("non"),
            '∞' => Some("∞"),
            '∑' => Some("somme"),
            '∏' => Some("produit"),
            '∫' => Some("integrale"),
            _ => None,
        };
        if let Some(m) = mot {
            let start = self.pos;
            self.pos += c.len_utf8();
            self.push(Tok::Ident(m.to_string()), start, self.line);
            return;
        }
        // Du plus long au plus court : `**<-` avant `**`, `<-` avant `<`.
        const TABLE: &[(&str, Tok)] = &[
            ("**<-", Tok::OpArrow(BinOp::Pow)),
            ("+/-", Tok::PlusMoins),
            ("//<-", Tok::OpArrow(BinOp::FloorDiv)),
            ("+<-", Tok::OpArrow(BinOp::Add)),
            ("-<-", Tok::OpArrow(BinOp::Sub)),
            ("*<-", Tok::OpArrow(BinOp::Mul)),
            ("/<-", Tok::OpArrow(BinOp::Div)),
            ("%<-", Tok::OpArrow(BinOp::Mod)),
            ("<-", Tok::Arrow),
            ("**", Tok::StarStar),
            ("//", Tok::SlashSlash),
            ("<=", Tok::Le),
            (">=", Tok::Ge),
            ("==", Tok::EqEq),
            ("!=", Tok::NotEq),
            ("..", Tok::DotDot),
            ("×", Tok::Croix),
            ("±", Tok::PlusMoins),
            ("·", Tok::Star),
            ("⋅", Tok::Star),
            ("∙", Tok::Star),
            ("÷", Tok::Slash),
            ("−", Tok::Minus),
            ("≤", Tok::Le),
            ("≥", Tok::Ge),
            ("≠", Tok::NotEq),
            ("^", Tok::StarStar),
            ("∈", Tok::Dans),
            ("∉", Tok::PasDans),
            ("√", Tok::Racine(2)),
            ("∛", Tok::Racine(3)),
            ("∜", Tok::Racine(4)),
            ("!", Tok::Bang),
            ("°", Tok::Degre),
            ("|", Tok::Barre),
            ("⌊", Tok::PlancherG),
            ("⌋", Tok::PlancherD),
            ("⌈", Tok::PlafondG),
            ("⌉", Tok::PlafondD),
            ("ᵀ", Tok::Transposee),
            ("+", Tok::Plus),
            ("-", Tok::Minus),
            ("*", Tok::Star),
            ("/", Tok::Slash),
            ("%", Tok::Percent),
            ("<", Tok::Lt),
            (">", Tok::Gt),
            ("=", Tok::Eq),
            (".", Tok::Dot),
            (",", Tok::Comma),
            (":", Tok::Colon),
            ("(", Tok::LParen),
            (")", Tok::RParen),
            ("[", Tok::LBracket),
            ("]", Tok::RBracket),
            ("{", Tok::LBrace),
            ("}", Tok::RBrace),
        ];
        let start = self.pos;
        let (len, kind) = TABLE.iter()
            .find(|(s, _)| self.rest().starts_with(s))
            .map_or_else(|| (c.len_utf8(), Tok::Unknown(c)), |(s, k)| (s.len(), k.clone()));
        match kind {
            Tok::LParen | Tok::LBracket | Tok::LBrace => self.brackets += 1,
            Tok::RParen | Tok::RBracket | Tok::RBrace => self.brackets -= 1,
            _ => {}
        }
        self.pos += len;
        self.push(kind, start, self.line);
    }

    // ─── Nombres ───────────────────────────────────────────────────────────

    /// `.5` est un nombre, sauf collé à une valeur (`x.5`, `t[1].5`). L'espace
    /// compte : dans `non .5` ou `x et .5`, le mot qui précède est un opérateur.
    fn at_leading_dot_number(&self) -> bool {
        self.rest()[1..].starts_with(|c: char| c.is_ascii_digit())
            && !self.tokens.last().is_some_and(|t| t.end == self.pos && t.ends_value())
    }

    fn number(&mut self) {
        let start = self.pos;
        if self.prefixed_number(start) { return; }
        let b = &self.src.as_bytes()[..self.end];
        // Chiffres, avec `_` entre deux chiffres (`1_000_000`).
        let digits = |mut i: usize| {
            while i < b.len() && (b[i].is_ascii_digit()
                || (b[i] == b'_' && i > 0 && b[i - 1].is_ascii_digit() && b.get(i + 1).is_some_and(u8::is_ascii_digit))) { i += 1; }
            i
        };

        let mut i = digits(start);
        let mut float = false;

        if b.get(i) == Some(&b'.') {
            let next = self.src[i + 1..self.end].chars().next();
            let fraction = match next {
                Some(c) if c.is_ascii_digit() => true,
                Some('.') => false,                         // `1..5` : tranche
                // `5.texte()` : méthode ; mais `1.e5` est un flottant.
                Some(c) if is_ident_start(c) => exponent_end(b, i + 1).is_some_and(|e|
                    !self.src[e..self.end].starts_with(|c| is_ident_char(c) || c == '(')),
                _ => true,                                  // `5.`
            };
            if fraction {
                float = true;
                i = digits(i + 1);
            }
        }
        if let Some(e) = exponent_end(b, i) {
            float = true;
            i = e;
        }
        // Nombre mixte : `2½` vaut 5/2.
        if !float {
            if let Some((n, d)) = self.src[i..self.end].chars().next().and_then(fraction_vulgaire) {
                let entier: String = self.src[start..i].chars().filter(|c| *c != '_').collect();
                if let Ok(e) = entier.parse::<i64>() {
                    self.pos = i + self.src[i..].chars().next().map_or(1, char::len_utf8);
                    let num = e.checked_mul(d).and_then(|x| x.checked_add(n));
                    let kind = match num {
                        Some(num) => Tok::Exact(format!("{num}/{d}")),
                        None => Tok::BadNumber(self.src[start..self.pos].to_string()),
                    };
                    self.push(kind, start, self.line);
                    return;
                }
            }
        }
        // Lettre collée au nombre : produit implicite (`2x` = 2·x), lu par le
        // parser ; `_` ou chiffre surélevé mal placé : nombre invalide.
        let tail = if self.src[i..self.end].starts_with('_') {
            self.src[i..self.end].find(|c| !is_ident_char(c)).unwrap_or(self.end - i)
        } else { 0 };
        self.pos = i + tail;
        let text = &self.src[start..self.pos];
        let clean: String = text.chars().filter(|c| *c != '_').collect();
        let kind = if tail > 0 {
            Tok::BadNumber(text.to_string())
        } else if float {
            clean.parse().map_or_else(|_| Tok::BadNumber(text.to_string()), Tok::Float)
        } else {
            clean.parse().map_or_else(|_| Tok::IntOverflow(clean.clone()), Tok::Int)
        };
        self.push(kind, start, self.line);
    }

    /// `0x1F`, `0b1010`, `0o17` (avec `_` admis entre les chiffres). Faux si
    /// le nombre n'a pas cette forme (`0x` seul est 0·x).
    fn prefixed_number(&mut self, start: usize) -> bool {
        let r = &self.src[start..self.end];
        let base = match r.get(..2) {
            Some("0x" | "0X") => 16,
            Some("0b" | "0B") => 2,
            Some("0o" | "0O") => 8,
            _ => return false,
        };
        if !r[2..].starts_with(|c: char| c.is_digit(base)) { return false; }
        let corps = r[2..].find(|c: char| !(c.is_digit(base) || c == '_')).map_or(r.len(), |n| n + 2);
        let tail = r[corps..].find(|c| !is_ident_char(c)).unwrap_or(r.len() - corps);
        self.pos = start + corps + tail;
        let text = &self.src[start..self.pos];
        let chiffres: String = r[2..corps].chars().filter(|c| *c != '_').collect();
        let kind = if tail > 0 || r[2..corps].ends_with('_') || r[2..corps].contains("__") {
            Tok::BadNumber(text.to_string())
        } else {
            match i64::from_str_radix(&chiffres, base) {
                Ok(n) => Tok::Int(n),
                Err(_) => match num_bigint::BigInt::parse_bytes(chiffres.as_bytes(), base) {
                    Some(n) => Tok::IntOverflow(n.to_string()),
                    None => Tok::BadNumber(text.to_string()),
                },
            }
        };
        self.push(kind, start, self.line);
        true
    }

    // ─── Chaînes ───────────────────────────────────────────────────────────

    /// Une chaîne tient sur une ligne ; entre crochets elle peut en occuper
    /// plusieurs, recollées par une espace. Les guillemets placés dans une
    /// interpolation n'y mettent pas fin : `"{d["cle"]}"` est une seule chaîne.
    /// Si les accolades ne s'équilibrent pas, on retombe sur la règle simple :
    /// la chaîne s'arrête au premier guillemet non échappé.
    /// Texte brut `r"…"` : tout jusqu'au guillemet suivant, sur une ligne ;
    /// `\` et `{` y sont des caractères ordinaires (motifs de regex).
    fn raw_string(&mut self, start: usize, quote: char) {
        let debut = start + 2;
        let eol = self.src[debut..self.end].find('\n').map_or(self.end, |n| debut + n);
        let (fin, terminated) = match self.src[debut..eol].find(quote) {
            Some(n) => (debut + n + 1, true),
            None => (eol, false),
        };
        let texte = self.src[debut..if terminated { fin - 1 } else { fin }].to_string();
        self.pos = fin;
        let line = self.line;
        self.push(Tok::Str(StrLit { quote, parts: vec![StrPart::Text(texte)], terminated, triple: false }), start, line);
    }

    /// Texte sur plusieurs lignes `"""…"""` (ou `'''…'''`, brut avec `r"""…"""`) :
    /// les fins de ligne sont gardées ; une première ligne vide après les
    /// guillemets ouvrants et une dernière ligne vide avant les guillemets
    /// fermants ne comptent pas, et la marge commune aux lignes est retirée.
    /// `guillemets` : position des guillemets ouvrants (`start` est celle du
    /// `r` d'un texte brut).
    fn triple_string(&mut self, start: usize, guillemets: usize, quote: char, brut: bool) {
        let b = &self.src.as_bytes()[..self.end];
        let contenu = guillemets + 3;
        let (fin_contenu, end, terminated) = match scan_triple(b, contenu, quote as u8, brut) {
            Some(f) => (f, f + 3, true),
            None => (self.end, self.end, false),
        };
        let (debut, fin, marge) = mise_en_page_triple(&self.src[contenu..fin_contenu]);
        let (debut, fin) = (contenu + debut, contenu + fin);
        let parts = if brut {
            let mut texte = String::new();
            for (k, l) in self.src[debut..fin].split('\n').enumerate() {
                if k > 0 { texte.push('\n'); }
                let l = l.strip_suffix('\r').unwrap_or(l);
                texte.push_str(&l[marge_de(l, marge)..]);
            }
            vec![StrPart::Text(texte)]
        } else {
            self.string_parts_avec(debut + marge_de(&self.src[debut..fin], marge), fin, true, Some(marge))
        };
        let line = self.line;
        self.line += self.src[start..end].matches('\n').count();
        self.pos = end;
        self.push(Tok::Str(StrLit { quote, parts, terminated, triple: true }), start, line);
    }

    fn string(&mut self, quote: char) {
        let start = self.pos;
        let b = &self.src.as_bytes()[..self.end];
        let eol = self.rest().find('\n').map_or(self.end, |n| self.pos + n);
        let line_only = &b[..eol];
        let multi = self.brackets > 0 && !self.command;
        // Une chaîne aux accolades déséquilibrées est une erreur pour le parser :
        // après quelques-unes, inutile de rechercher (coût quadratique).
        let nested_allowed = self.unbalanced < MAX_UNBALANCED;
        let aware = |b| if nested_allowed { scan_string(b, start, 0) } else { None };
        let (end, terminated, nested) = if let Some(e) = aware(line_only) {
            (e, true, true)
        } else if let Some(e) = scan_string_simple(line_only, start) {
            (e, true, false)
        } else if let Some(e) = multi.then(|| aware(b)).flatten() {
            (e, true, true)
        } else if let Some(e) = multi.then(|| scan_string_simple(b, start)).flatten() {
            (e, true, false)
        } else {
            (eol, false, false)
        };
        if !nested { self.unbalanced += 1; }
        let parts = self.string_parts(start + 1, if terminated { end - 1 } else { end }, nested);
        let line = self.line;
        self.line += self.src[start..end].matches('\n').count();
        self.pos = end;
        self.push(Tok::Str(StrLit { quote, parts, terminated, triple: false }), start, line);
    }

    fn string_parts(&self, start: usize, end: usize, nested: bool) -> Vec<StrPart> {
        self.string_parts_avec(start, end, nested, None)
    }

    /// `marge` : texte sur plusieurs lignes, dont les fins de ligne sont
    /// gardées et la marge (en octets d'espaces ou de tabulations) retirée
    /// au début de chaque ligne ; `\` en fin de ligne y joint deux lignes.
    fn string_parts_avec(&self, start: usize, end: usize, nested: bool, marge: Option<usize>) -> Vec<StrPart> {
        let b = &self.src.as_bytes()[..end];
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut i = start;
        while let Some(c) = self.src[i..end].chars().next() {
            i += c.len_utf8();
            let next = self.src[i..end].chars().next();
            if let Some(m) = marge {
                // Fin de ligne gardée (« \r\n » compris), ou jointure par `\`.
                let joint = match (c, next) {
                    ('\r', Some('\n')) => Some(0),
                    ('\n', _) => {
                        text.push('\n');
                        Some(0)
                    }
                    ('\\', Some('\n')) => Some(1),
                    ('\\', Some('\r')) if self.src[i + 1..end].starts_with('\n') => Some(2),
                    _ => None,
                };
                if let Some(n) = joint {
                    i += n;
                    if c != '\r' { i += marge_de(&self.src[i..end], m); }
                    continue;
                }
            }
            match (c, next) {
                // Fin de ligne dans une chaîne (précédée ou non de `\`).
                ('\n', _) | ('\\', Some('\n')) => {
                    text.truncate(text.trim_end_matches(is_blank).len());
                    text.push(' ');
                    i = end - self.src[i..end].trim_start_matches(|c| c == '\n' || is_blank(c)).len();
                }
                ('\\', Some(n)) => {
                    i += n.len_utf8();
                    match n {
                        'n' => text.push('\n'),
                        't' => text.push('\t'),
                        'r' => text.push('\r'),
                        '"' | '\'' | '\\' => text.push(n),
                        // `\u{E9}` : le caractère de ce code (1 à 6 chiffres hexadécimaux).
                        'u' => match echappement_unicode(&self.src[i..end]) {
                            Some((c, lus)) => {
                                text.push(c);
                                i += lus;
                            }
                            None => text.push_str("\\u"),
                        },
                        _ => { text.push('\\'); text.push(n); }
                    }
                }
                ('\\', None) => {}
                ('{', Some('{')) | ('}', Some('}')) => {
                    text.push(c);
                    i += 1;
                }
                ('{', _) => {
                    let close = if nested { scan_interp(b, i, 0).map(|e| e - 1) } else { close_brace(b, i) };
                    let inner_end = close.unwrap_or(end);
                    if !text.is_empty() { parts.push(StrPart::Text(std::mem::take(&mut text))); }
                    parts.push(if self.interp_depth >= MAX_INTERP_DEPTH {
                        StrPart::TooDeep
                    } else {
                        let line = self.line + self.src[start..i].matches('\n').count();
                        let sub = Lexer::new(self.src, i, inner_end, line, self.interp_depth + 1);
                        StrPart::Interp { tokens: sub.run(), closed: close.is_some() }
                    });
                    i = close.map_or(end, |p| p + 1);
                }
                _ => text.push(c),
            }
        }
        if !text.is_empty() { parts.push(StrPart::Text(text)); }
        parts
    }
}

/// Début des guillemets fermants d'un texte `"""…"""` dont le contenu
/// commence en `i`. Plus de trois guillemets à la suite : les derniers
/// ferment, les premiers font partie du texte.
fn scan_triple(b: &[u8], mut i: usize, q: u8, brut: bool) -> Option<usize> {
    loop {
        match *b.get(i)? {
            c if c == q && b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q) => {
                while b.get(i + 3) == Some(&q) { i += 1; }
                return Some(i);
            }
            b'\\' if !brut => i = skip_escape(b, i)?,
            b'{' if !brut && b.get(i + 1) == Some(&b'{') => i += 2,
            b'{' if !brut => i = scan_interp(b, i + 1, 0).unwrap_or(i + 1),
            _ => i += 1,
        }
    }
}

/// Mise en page d'un texte `"""…"""` : (début, fin, marge) dans `c`, son
/// contenu brut. Une première ligne vide (juste après les guillemets) et
/// une dernière ligne vide (juste avant) sont retirées ; la marge est le
/// début blanc (espaces, tabulations) commun aux lignes non vides.
fn mise_en_page_triple(c: &str) -> (usize, usize, usize) {
    let vide = |l: &str| l.trim_matches([' ', '\t', '\r']).is_empty();
    let debut = match c.find('\n') {
        Some(n) if vide(&c[..n]) => n + 1,
        _ => 0,
    };
    let reste = &c[debut..];
    let mut fin = match reste.rfind('\n') {
        Some(n) if vide(&reste[n + 1..]) => debut + n,
        None if debut > 0 && vide(reste) => debut,
        _ => c.len(),
    };
    if fin > debut && c[..fin].ends_with('\r') { fin -= 1; }
    let marge = c[debut..fin].split('\n').filter(|l| !vide(l))
        .map(|l| &l[..l.len() - l.trim_start_matches([' ', '\t']).len()])
        .reduce(|a, b| &a[..a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count()])
        .map_or(0, str::len);
    (debut, fin, marge)
}

/// Octets de marge (espaces, tabulations) au début de `s`, au plus `m`.
fn marge_de(s: &str, m: usize) -> usize {
    s.bytes().take(m).take_while(|&c| c == b' ' || c == b'\t').count()
}

/// `{E9}` au début de `s` (après `\u`) : le caractère et les octets lus.
fn echappement_unicode(s: &str) -> Option<(char, usize)> {
    let fin = s.strip_prefix('{')?.find('}')? + 1;
    let hexa = &s[1..fin];
    if hexa.is_empty() || hexa.len() > 6 || !hexa.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((char::from_u32(u32::from_str_radix(hexa, 16).ok()?)?, fin + 1))
}

// ─── Classes de caractères ─────────────────────────────────────────────────

fn is_blank(c: char) -> bool {
    c != '\n' && (c.is_whitespace() || c == '\u{feff}')
}

fn is_ident_start(c: char) -> bool {
    (c.is_alphabetic() || c == '_') && !is_math_char(c)
}

fn is_ident_char(c: char) -> bool {
    (c.is_alphanumeric() || c == '_') && !is_math_char(c)
}

/// Caractères qui sont des opérateurs bien qu'alphanumériques : exposants
/// (`x²`), `ᵀ`, fractions (`½`). Les indices (`x₁`) restent dans les noms.
fn is_math_char(c: char) -> bool {
    exposant(c).is_some() || c == 'ᵀ' || fraction_vulgaire(c).is_some()
}

/// Caractère surélevé → caractère ordinaire.
pub(crate) fn exposant(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0', '¹' => '1', '²' => '2', '³' => '3', '⁴' => '4',
        '⁵' => '5', '⁶' => '6', '⁷' => '7', '⁸' => '8', '⁹' => '9',
        '⁺' => '+', '⁻' => '-', '⁽' => '(', '⁾' => ')',
        'ⁿ' => 'n', 'ⁱ' => 'i', 'ᵃ' => 'a', 'ᵇ' => 'b', 'ᶜ' => 'c', 'ᵈ' => 'd',
        'ᵉ' => 'e', 'ᶠ' => 'f', 'ᵍ' => 'g', 'ʰ' => 'h', 'ʲ' => 'j', 'ᵏ' => 'k',
        'ˡ' => 'l', 'ᵐ' => 'm', 'ᵒ' => 'o', 'ᵖ' => 'p', 'ʳ' => 'r', 'ˢ' => 's',
        'ᵗ' => 't', 'ᵘ' => 'u', 'ᵛ' => 'v', 'ʷ' => 'w', 'ˣ' => 'x', 'ʸ' => 'y', 'ᶻ' => 'z',
        _ => return None,
    })
}

/// `½` → (1, 2)…
pub(crate) fn fraction_vulgaire(c: char) -> Option<(i64, i64)> {
    Some(match c {
        '½' => (1, 2), '⅓' => (1, 3), '⅔' => (2, 3), '¼' => (1, 4), '¾' => (3, 4),
        '⅕' => (1, 5), '⅖' => (2, 5), '⅗' => (3, 5), '⅘' => (4, 5), '⅙' => (1, 6),
        '⅚' => (5, 6), '⅐' => (1, 7), '⅛' => (1, 8), '⅜' => (3, 8), '⅝' => (5, 8),
        '⅞' => (7, 8), '⅑' => (1, 9), '⅒' => (1, 10),
        _ => return None,
    })
}

// ─── Balayages (octets : tous les délimiteurs sont ASCII) ──────────────────

/// Fin d'un exposant `e10` / `E-3` commençant en `i`, s'il y en a un.
fn exponent_end(b: &[u8], i: usize) -> Option<usize> {
    if !matches!(b.get(i), Some(b'e' | b'E')) { return None; }
    let mut j = i + 1;
    if matches!(b.get(j), Some(b'+' | b'-')) { j += 1; }
    let first = j;
    while b.get(j).is_some_and(u8::is_ascii_digit) { j += 1; }
    (j > first).then_some(j)
}

/// Position suivant le guillemet fermant, en tenant compte des interpolations.
fn scan_string(b: &[u8], start: usize, depth: usize) -> Option<usize> {
    if depth > MAX_INTERP_DEPTH { return None; }
    let quote = b[start];
    let mut i = start + 1;
    loop {
        match *b.get(i)? {
            b'\\' => i = skip_escape(b, i)?,
            b'{' if b.get(i + 1) == Some(&b'{') => i += 2,
            b'{' => i = scan_interp(b, i + 1, depth)?,
            c if c == quote => return Some(i + 1),
            _ => i += 1,
        }
    }
}

/// Position suivant le `}` qui ferme l'interpolation dont le contenu commence en `i`.
fn scan_interp(b: &[u8], mut i: usize, depth: usize) -> Option<usize> {
    let mut level = 1usize;
    loop {
        match *b.get(i)? {
            b'"' | b'\'' => { i = scan_string(b, i, depth + 1)?; continue; }
            b'{' => level += 1,
            b'}' => {
                level -= 1;
                if level == 0 { return Some(i + 1); }
            }
            _ => {}
        }
        i += 1;
    }
}

/// Position suivant le premier guillemet non échappé.
fn scan_string_simple(b: &[u8], start: usize) -> Option<usize> {
    let quote = b[start];
    let mut i = start + 1;
    loop {
        match *b.get(i)? {
            b'\\' => i = skip_escape(b, i)?,
            c if c == quote => return Some(i + 1),
            _ => i += 1,
        }
    }
}

/// Saute `\x`. Si `x` est multi-octet on ne saute que son premier octet : les
/// suivants ne sont jamais des délimiteurs ASCII.
fn skip_escape(b: &[u8], i: usize) -> Option<usize> {
    b.get(i + 1).map(|_| i + 2)
}

/// `}` fermant, sans tenir compte des guillemets (règle simple).
fn close_brace(b: &[u8], mut i: usize) -> Option<usize> {
    let mut level = 1usize;
    loop {
        match *b.get(i)? {
            b'{' => level += 1,
            b'}' => {
                level -= 1;
                if level == 0 { return Some(i); }
            }
            _ => {}
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<Tok> {
        lex(src).into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn texte_brut() {
        let brut = |t: &str| Tok::Str(StrLit { quote: '"', parts: vec![StrPart::Text(t.into())], terminated: true, triple: false });
        assert_eq!(kinds(r#"r"a\d{2}""#)[0], brut(r"a\d{2}"));
        assert_eq!(kinds(r#"r"""#)[0], brut(""));
        assert!(matches!(&kinds(r#"r"abc"#)[0], Tok::Str(s) if !s.terminated));
        assert!(matches!(&kinds("r <- 1")[0], Tok::Ident(w) if w == "r"));
        assert!(matches!(&kinds(r#"pour"x""#)[0], Tok::Ident(w) if w == "pour"));
    }

    /// Jetons d'une seule ligne, sans `Newline` ni `Eof`.
    fn line(src: &str) -> Vec<Tok> {
        let mut k = kinds(src);
        assert_eq!(k.pop(), Some(Tok::Eof));
        if !k.is_empty() { assert_eq!(k.pop(), Some(Tok::Newline)); }
        k
    }

    fn id(s: &str) -> Tok { Tok::Ident(s.to_string()) }

    fn text(s: &str) -> Vec<StrPart> { vec![StrPart::Text(s.to_string())] }

    fn only_str(src: &str) -> StrLit {
        match line(src).as_slice() {
            [Tok::Str(s)] => s.clone(),
            other => panic!("une seule chaîne attendue pour {src:?}, obtenu {other:?}"),
        }
    }

    fn interp(part: &StrPart) -> Vec<Tok> {
        match part {
            StrPart::Interp { tokens, closed: true } => {
                let mut k: Vec<Tok> = tokens.iter().map(|t| t.kind.clone()).collect();
                assert_eq!(k.pop(), Some(Tok::Eof));
                k
            }
            other => panic!("interpolation fermée attendue, obtenu {other:?}"),
        }
    }

    // ── base ──

    #[test]
    fn source_vide() {
        assert_eq!(kinds(""), [Tok::Eof]);
        assert_eq!(kinds("\n\n   # rien\n"), [Tok::Eof]);
    }

    #[test]
    fn declaration_simple() {
        assert_eq!(line("quet x <- 42"), [id("quet"), id("x"), Tok::Arrow, Tok::Int(42)]);
    }

    #[test]
    fn espaces_facultatifs() {
        assert_eq!(line("2*10+x"), line("2 * 10 + x"));
        assert_eq!(line("a<=b"), line("a <= b"));
        assert_eq!(line("x**-1"), line("x ** - 1"));
    }

    #[test]
    fn mots_cles_sont_des_identifiants() {
        assert_eq!(line("pas <- 2"), [id("pas"), Tok::Arrow, Tok::Int(2)]);
        assert!(lex("si")[0].is_word("si"));
        // `si` n'est pas reconnu au milieu d'un mot.
        assert_eq!(line("sinon"), [id("sinon")]);
    }

    #[test]
    fn identifiants_accentues() {
        assert_eq!(line("été_2 <- é"), [id("été_2"), Tok::Arrow, id("é")]);
    }

    // ── opérateurs ──

    #[test]
    fn fleche_ou_comparaison() {
        assert_eq!(line("x < -5"), [id("x"), Tok::Lt, Tok::Minus, Tok::Int(5)]);
        assert_eq!(line("x <- 5"), [id("x"), Tok::Arrow, Tok::Int(5)]);
        assert_eq!(line("x <- -5"), [id("x"), Tok::Arrow, Tok::Minus, Tok::Int(5)]);
        assert_eq!(line("x <= -5"), [id("x"), Tok::Le, Tok::Minus, Tok::Int(5)]);
    }

    #[test]
    fn affectations_augmentees() {
        for (s, op) in [("+", BinOp::Add), ("-", BinOp::Sub), ("*", BinOp::Mul), ("/", BinOp::Div),
                        ("%", BinOp::Mod), ("**", BinOp::Pow), ("//", BinOp::FloorDiv)] {
            let want = vec![id("x"), Tok::OpArrow(op), Tok::Int(1)];
            assert_eq!(line(&format!("x {s}<- 1")), want);
            assert_eq!(line(&format!("x{s}<-1")), want);
        }
    }

    #[test]
    fn plus_long_operateur_dabord() {
        assert_eq!(line("a // b"), [id("a"), Tok::SlashSlash, id("b")]);
        assert_eq!(line("a ** b"), [id("a"), Tok::StarStar, id("b")]);
        assert_eq!(line("a != b == c"), [id("a"), Tok::NotEq, id("b"), Tok::EqEq, id("c")]);
    }

    #[test]
    fn caractere_inconnu_ne_bloque_pas() {
        assert_eq!(line("a @ b"), [id("a"), Tok::Unknown('@'), id("b")]);
        assert_eq!(line("!"), [Tok::Bang]);
        assert_eq!(line("a ~ b"), [id("a"), Tok::Unknown('~'), id("b")]);
    }

    // ── nombres ──

    #[test]
    fn nombres() {
        assert_eq!(line("3.25"), [Tok::Float(3.25)]);
        assert_eq!(line(".5"), [Tok::Float(0.5)]);
        assert_eq!(line("5."), [Tok::Float(5.0)]);
        assert_eq!(line("1e-10"), [Tok::Float(1e-10)]);
        assert_eq!(line("1.5E+3"), [Tok::Float(1500.0)]);
        assert_eq!(line("1.e5"), [Tok::Float(1e5)]);
    }

    #[test]
    fn moins_apres_identifiant_finissant_par_e() {
        // L'ancienne normalisation prenait `x1e-5` pour un exposant.
        assert_eq!(line("x1e-5"), [id("x1e"), Tok::Minus, Tok::Int(5)]);
    }

    #[test]
    fn point_initial_apres_un_mot() {
        assert_eq!(line("non .5"), [id("non"), Tok::Float(0.5)]);
        assert_eq!(line("x et .5"), [id("x"), id("et"), Tok::Float(0.5)]);
        assert_eq!(line("x.5"), [id("x"), Tok::Dot, Tok::Int(5)]);
    }

    #[test]
    fn entiers_limites() {
        assert_eq!(line("9223372036854775807"), [Tok::Int(i64::MAX)]);
        assert_eq!(line("9223372036854775808"), [Tok::IntOverflow("9223372036854775808".into())]);
    }

    #[test]
    fn nombres_invalides() {
        for s in ["1_", "1__0", "0xFG", "0b102"] {
            assert_eq!(line(s)[0], Tok::BadNumber(s.to_string()), "{s}");
        }
    }

    #[test]
    fn nombres_ecritures() {
        assert_eq!(line("0xFF"), [Tok::Int(255)]);
        assert_eq!(line("0b1010"), [Tok::Int(10)]);
        assert_eq!(line("0o17"), [Tok::Int(15)]);
        assert_eq!(line("1_000_000"), [Tok::Int(1_000_000)]);
        assert_eq!(line("0x1_0000_0000_0000_0000"), [Tok::IntOverflow("18446744073709551616".into())]);
        assert_eq!(line("½"), [Tok::Exact("1/2".into())]);
        assert_eq!(line("2¾"), [Tok::Exact("11/4".into())]);
    }

    #[test]
    fn notation_mathematique() {
        // Produit implicite : le nombre et le nom restent deux jetons.
        assert_eq!(line("2x"), [Tok::Int(2), id("x")]);
        assert_eq!(line("2e"), [Tok::Int(2), id("e")]);
        assert_eq!(line("1.5abc"), [Tok::Float(1.5), id("abc")]);
        assert_eq!(line("0x"), [Tok::Int(0), id("x")]);
        assert_eq!(line("x²"), [id("x"), Tok::Exposant("2".into())]);
        assert_eq!(line("x⁻¹"), [id("x"), Tok::Exposant("-1".into())]);
        assert_eq!(line("x₁²"), [id("x₁"), Tok::Exposant("2".into())]);
        assert_eq!(line("πr²"), [id("π"), id("r"), Tok::Exposant("2".into())]);
        assert_eq!(line("√2 × 3 ≤ 5"), [Tok::Racine(2), Tok::Int(2), Tok::Croix, Tok::Int(3), Tok::Le, Tok::Int(5)]);
        assert_eq!(line("n! != 3"), [id("n"), Tok::Bang, Tok::NotEq, Tok::Int(3)]);
        assert_eq!(line("|x| ∈ A"), [Tok::Barre, id("x"), Tok::Barre, Tok::Dans, id("A")]);
        assert_eq!(line("a ∧ ¬b"), [id("a"), id("et"), id("non"), id("b")]);
        assert_eq!(line("Aᵀ"), [id("A"), Tok::Transposee]);
        assert_eq!(line("2^x"), [Tok::Int(2), Tok::StarStar, id("x")]);
    }

    #[test]
    fn point_tranche_methode() {
        assert_eq!(line("l[2..5]"),
            [id("l"), Tok::LBracket, Tok::Int(2), Tok::DotDot, Tok::Int(5), Tok::RBracket]);
        assert_eq!(line("l[..3]"), [id("l"), Tok::LBracket, Tok::DotDot, Tok::Int(3), Tok::RBracket]);
        assert_eq!(line("1.5..2.5"), [Tok::Float(1.5), Tok::DotDot, Tok::Float(2.5)]);
        assert_eq!(line("5.texte()"), [Tok::Int(5), Tok::Dot, id("texte"), Tok::LParen, Tok::RParen]);
        assert_eq!(line("1.e5()"), [Tok::Int(1), Tok::Dot, id("e5"), Tok::LParen, Tok::RParen]);
        assert_eq!(line("[1, .5]"),
            [Tok::LBracket, Tok::Int(1), Tok::Comma, Tok::Float(0.5), Tok::RBracket]);
    }

    // ── chaînes ──

    #[test]
    fn chaines_simples() {
        assert_eq!(only_str("\"bonjour\"").parts, text("bonjour"));
        assert_eq!(only_str("'l\"eau'").parts, text("l\"eau"));
        assert_eq!(only_str("\"l'eau\"").parts, text("l'eau"));
        assert_eq!(only_str("\"\"").parts, vec![]);
    }

    #[test]
    fn echappements() {
        assert_eq!(only_str(r#""a\n\t\r\"\'\\b""#).parts, text("a\n\t\r\"'\\b"));
        // Échappement inconnu : la barre est conservée, et `\{` n'interpole pas.
        assert_eq!(only_str(r#""\d \{x}""#).parts, text(r"\d \{x}"));
        assert_eq!(only_str(r#""caf\u{E9} \u{1F600}""#).parts, text("café 😀"));
        // Sans code entre accolades, `\u` reste tel quel.
        assert_eq!(only_str(r#""\u""#).parts, text(r"\u"));
        assert_eq!(only_str("\"\\é\"").parts, text("\\é"));
    }

    #[test]
    fn delimiteurs_dans_une_chaine() {
        for s in ["(", ")", "[", "]", "}", ",", ":", "#", "<-", " et ", "\\\"", "é—œ"] {
            let src = format!("dist(\"{s}\")");
            let k = line(&src);
            assert_eq!(k.len(), 4, "{src} → {k:?}");
            assert!(matches!(&k[2], Tok::Str(l) if l.terminated), "{src}");
        }
    }

    #[test]
    fn interpolation() {
        let s = only_str("\"a {x + 1} b\"");
        assert_eq!(s.parts.len(), 3);
        assert_eq!(s.parts[0], StrPart::Text("a ".into()));
        assert_eq!(interp(&s.parts[1]), [id("x"), Tok::Plus, Tok::Int(1)]);
        assert_eq!(s.parts[2], StrPart::Text(" b".into()));
    }

    #[test]
    fn accolades_doublees() {
        assert_eq!(only_str("\"{{a}}\"").parts, text("{a}"));
        // `{{` n'ouvre rien : ce sont bien deux chaînes, pas une interpolation.
        let k = line("f(\"{{\", \"}}\")");
        assert_eq!(k.len(), 6, "{k:?}");
        assert!(matches!(&k[2], Tok::Str(s) if s.parts == text("{")));
        assert!(matches!(&k[4], Tok::Str(s) if s.parts == text("}")));
        let s = only_str("\"{{{x}}}\"");
        assert_eq!(s.parts[0], StrPart::Text("{".into()));
        assert_eq!(interp(&s.parts[1]), [id("x")]);
        assert_eq!(s.parts[2], StrPart::Text("}".into()));
    }

    #[test]
    fn guillemets_dans_une_interpolation() {
        for src in ["\"{d[\"k\"]}\"", "\"{d['k']}\"", "'{d[\"k\"]}'"] {
            let s = only_str(src);
            let k = interp(&s.parts[0]);
            assert_eq!(k[..2], [id("d"), Tok::LBracket], "{src}");
            assert!(matches!(&k[2], Tok::Str(l) if l.parts == text("k")), "{src}");
        }
    }

    #[test]
    fn accolade_dans_une_chaine_interpolee() {
        let s = only_str("\"{f(\"}\")}!\"");
        assert_eq!(interp(&s.parts[0]).len(), 4);
        assert_eq!(s.parts[1], StrPart::Text("!".into()));
    }

    #[test]
    fn interpolation_non_fermee_retombe_sur_la_regle_simple() {
        let k = line("f(\"{\", x)");
        assert_eq!(k.len(), 6, "{k:?}");
        assert!(matches!(&k[2], Tok::Str(StrLit { terminated: true, parts, .. })
            if matches!(parts.as_slice(), [StrPart::Interp { closed: false, .. }])));
    }

    #[test]
    fn chaine_non_fermee_sarrete_en_fin_de_ligne() {
        let k = kinds("x <- \"abc\ny <- 1");
        assert!(matches!(&k[2], Tok::Str(StrLit { terminated: false, .. })));
        assert_eq!(k[3..], [Tok::Newline, id("y"), Tok::Arrow, Tok::Int(1), Tok::Newline, Tok::Eof]);
    }

    #[test]
    fn chaine_sur_plusieurs_lignes_entre_crochets() {
        let k = kinds("f(\"un  \n\n   deux {x +\n 1}\", \"a \\\n b\")\ny");
        let Tok::Str(s) = &k[2] else { panic!("{k:?}") };
        assert_eq!(s.parts[0], StrPart::Text("un deux ".into()));
        assert_eq!(interp(&s.parts[1]), [id("x"), Tok::Plus, Tok::Int(1)]);
        assert!(matches!(&k[4], Tok::Str(s) if s.parts == text("a b")), "{k:?}");
        assert_eq!(lex("f(\"a\nb\")\ny").iter().find(|t| t.is_word("y")).unwrap().line, 3);
        // Hors crochets, la chaîne s'arrête en fin de ligne.
        assert!(matches!(&kinds("x <- \"a\nb\"")[2], Tok::Str(StrLit { terminated: false, .. })));
    }

    #[test]
    fn interpolations_tres_imbriquees_bornees() {
        let src = "\"{".repeat(500) + &"}\"".repeat(500);
        lex(&src);
        lex(&"\"{".repeat(2000));
    }

    // ── lignes ──

    fn logical_lines(src: &str) -> usize {
        kinds(src).iter().filter(|k| **k == Tok::Newline).count()
    }

    #[test]
    fn continuation_par_crochets() {
        assert_eq!(logical_lines("x <- [\n 1,\n\n 2 # deux\n]\ny <- 1"), 2);
    }

    #[test]
    fn continuation_par_operateur() {
        assert_eq!(logical_lines("x <- 1 +\n 2"), 1);
        assert_eq!(logical_lines("x <- 1\n + 2"), 1);
        assert_eq!(logical_lines("si a et\n b:"), 1);
        assert_eq!(logical_lines("si a\n et b:"), 1);
        assert_eq!(logical_lines("s\n # note\n .trim()"), 1);
        assert_eq!(logical_lines("a\n != b"), 1);
    }

    #[test]
    fn commandes_sans_continuation_implicite() {
        assert_eq!(logical_lines("visita https://exemple.com/\ndist(1)"), 2);
        assert_eq!(logical_lines("clic (a\n)"), 1);
        assert_eq!(logical_lines("clic div>\nx"), 2);
        assert_eq!(logical_lines("visita a(b\nx"), 2);
        assert_eq!(logical_lines("si a: visita b/\nx"), 2);
        assert_eq!(logical_lines("clic \"a\" \\\n \"b\"\nx"), 2);
        // Pas une commande : `lit` est ici une variable.
        assert_eq!(logical_lines("lit <- 1 +\n2"), 1);
    }

    #[test]
    fn continuation_explicite() {
        assert_eq!(logical_lines("x <- 1 \\\n\n  si y"), 1);
        assert_eq!(logical_lines("x <- a \\ # note\n b"), 1);
    }

    #[test]
    fn pas_de_continuation() {
        assert_eq!(logical_lines("a\nb"), 2);
        assert_eq!(logical_lines("si x:\ny"), 2);
        assert_eq!(logical_lines("a\nou(b)"), 2);
        assert_eq!(logical_lines("dist(\"x +\")\ny"), 2);
        assert_eq!(logical_lines("a)\nb"), 2);
        assert_eq!(logical_lines("a)(\nb"), 2);
        assert_eq!(logical_lines("a)\n(b\nc)\nd"), 3);
    }

    #[test]
    fn numeros_de_ligne_et_colonnes() {
        let src = "a\n\n  été + b\r\nc";
        let t = lex(src);
        let b = t.iter().find(|t| t.is_word("b")).unwrap();
        assert_eq!((b.line, b.column(src), b.text(src)), (3, 9, "b"));
        assert_eq!(t.iter().find(|t| t.is_word("c")).unwrap().line, 4);
    }

    #[test]
    fn commentaires() {
        assert_eq!(line("x # y \"z"), [id("x")]);
        assert_eq!(only_str("\"#pas un commentaire\"").parts, text("#pas un commentaire"));
    }

    // ── invariants ──

    /// Jetons ordonnés, bornes valides, et rien d'autre que des blancs,
    /// commentaires et `\` de continuation entre deux jetons.
    fn check_invariants(src: &str) {
        let toks = lex(src);
        assert_eq!(toks.last().map(|t| &t.kind), Some(&Tok::Eof));
        let mut pos = 0;
        for t in &toks {
            assert!(t.start <= t.end && t.end <= src.len(), "{src:?} {t:?}");
            assert!(src.is_char_boundary(t.start) && src.is_char_boundary(t.end), "{src:?} {t:?}");
            if t.kind == Tok::Newline { continue; }
            assert!(t.start >= pos, "chevauchement dans {src:?} : {t:?}");
            for l in src[pos..t.start].split('\n') {
                let code = l.split('#').next().unwrap();
                assert!(code.chars().all(|c| is_blank(c) || c == '\\'), "texte perdu dans {src:?} : {l:?}");
            }
            if t.kind != Tok::Eof { assert!(t.end > t.start, "jeton vide dans {src:?} : {t:?}"); }
            let want = 1 + src[..t.start].matches('\n').count();
            assert_eq!(t.line, want, "ligne fausse dans {src:?} : {t:?}");
            pos = t.end;
        }
    }

    #[test]
    fn invariants_sur_entrees_aleatoires() {
        // Générateur déterministe : un échec est reproductible.
        const PIECES: &[&str] = &[
            "\"", "'", "{", "}", "{{", "}}", "\\", "\n", "\r\n", " ", "\t", "#", "(", ")", "[", "]",
            ".", "..", "<-", "<", "-", "+<-", "**", "//", "=", "!", ",", ":", "1", "2.5", "1e", "e5",
            "x", "été", "劀", "\u{19659}", "\0", "et", "ou", "non", "nouveau", "savir(", "ci fine",
            "\u{feff}", "\u{a0}", "e\u{301}", "٣", "@",
        ];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed as usize };
        for _ in 0..20_000 {
            let n = rnd() % 24;
            let src: String = (0..n).map(|_| PIECES[rnd() % PIECES.len()]).collect();
            check_invariants(&src);
        }
    }
}
