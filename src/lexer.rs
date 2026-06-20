/// Lexer Fari — tokenise une ligne source
/// Gère les mots-clefs multi-mots (ci fine, in quant, por cadhuna, etc.)

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Mots-clefs de déclaration
    Que,        // quet / que / soit
    Dist,       // dist / dire
    Si,         // si
    Altresi,    // altresi
    AltresiSi,  // altresi si
    CiFine,     // ci fine / fin
    InQuant,    // in quant
    PorCadhuna, // por cadhuna
    De,         // de
    JusquesA,   // jusques a
    Pas,        // pas (dans de...jusques a)
    Savir,      // savir
    Returnar,   // returnar / rendre
    Cessar,     // cessar
    Avant,      // avant
    Assaier,    // assaier
    SiDamno,    // si damno
    Querre,     // querre
    Archet,     // archet
    Nouveau,    // nouveau
    In,         // in (dans por cadhuna)
    Et,         // et
    Ou,         // ou
    Non,        // non

    // Litéraux
    LitInt(i64),
    LitFloat(f64),
    LitStr(String),
    LitBool(bool),
    Null,       // NOIENT

    // Identifiant
    Ident(String),

    // Opérateurs
    Arrow,      // <-
    Plus,       // +
    Minus,      // -
    Star,       // *
    Slash,      // /
    SlashSlash, // //
    Percent,    // %
    StarStar,   // **
    Eq,         // =
    Ne,         // !=
    Lt,         // <
    Gt,         // >
    Le,         // <=
    Ge,         // >=
    Dot,        // .
    Comma,      // ,
    Colon,      // :

    // Délimiteurs
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
}

pub struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer { src, pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek2(&self) -> Option<char> {
        let mut chars = self.src[self.pos..].chars();
        chars.next();
        chars.next()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if c == ' ' || c == '\t' || c == '\r' { self.advance(); } else { break; }
        }
    }

    fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    fn starts_with_word(&self, kw: &str) -> bool {
        let rest = self.rest();
        if !rest.starts_with(kw) { return false; }
        let after = &rest[kw.len()..];
        // Must be followed by space, punct, or end
        after.is_empty() || !after.chars().next().map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false)
    }

    fn consume_word(&mut self, kw: &str) {
        self.pos += kw.len();
    }

    fn read_string(&mut self, quote: char) -> String {
        let mut s = String::new();
        loop {
            match self.advance() {
                None | Some('\n') => break,
                Some('\\') => {
                    match self.advance() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('r') => s.push('\r'),
                        Some('"') => s.push('"'),
                        Some('\'') => s.push('\''),
                        Some('\\') => s.push('\\'),
                        Some(c) => { s.push('\\'); s.push(c); }
                        None => break,
                    }
                }
                Some(c) if c == quote => break,
                Some(c) => s.push(c),
            }
        }
        s
    }

    fn read_number(&mut self, first: char) -> Token {
        let mut num = String::from(first);
        let mut is_float = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() { num.push(c); self.advance(); }
            else if c == '.' && !is_float && self.peek2().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                is_float = true;
                num.push(c);
                self.advance();
            }
            else { break; }
        }
        if is_float {
            Token::LitFloat(num.parse().unwrap_or(0.0))
        } else {
            Token::LitInt(num.parse().unwrap_or(0))
        }
    }

    fn read_ident(&mut self, first: char) -> String {
        let mut s = String::from(first);
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' { s.push(c); self.advance(); }
            else { break; }
        }
        s
    }

    pub fn tokenize(src: &str) -> Vec<Token> {
        let mut lexer = Lexer::new(src);
        let mut tokens = Vec::new();

        loop {
            lexer.skip_whitespace();

            // End of input
            if lexer.pos >= lexer.src.len() { break; }

            // Comment
            if lexer.peek() == Some('#') { break; }

            // Multi-word keywords (must check before single-word idents)
            // ci fine
            if lexer.rest().starts_with("ci fine") {
                let after = &lexer.rest()[7..];
                if after.is_empty() || !after.chars().next().map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
                    lexer.pos += 7;
                    tokens.push(Token::CiFine);
                    continue;
                }
            }
            // ci fine.
            if lexer.rest().starts_with("ci fine.") {
                lexer.pos += 8;
                tokens.push(Token::CiFine);
                continue;
            }
            // altresi si (must come before altresi)
            if lexer.rest().starts_with("altresi si") {
                let after = &lexer.rest()[10..];
                if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                    lexer.pos += 10;
                    tokens.push(Token::AltresiSi);
                    continue;
                }
            }
            // in quant
            if lexer.rest().starts_with("in quant") {
                let after = &lexer.rest()[8..];
                if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                    lexer.pos += 8;
                    tokens.push(Token::InQuant);
                    continue;
                }
            }
            // por cadhuna
            if lexer.rest().starts_with("por cadhuna") {
                let after = &lexer.rest()[11..];
                if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                    lexer.pos += 11;
                    tokens.push(Token::PorCadhuna);
                    continue;
                }
            }
            // jusques a
            if lexer.rest().starts_with("jusques a") {
                let after = &lexer.rest()[9..];
                if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                    lexer.pos += 9;
                    tokens.push(Token::JusquesA);
                    continue;
                }
            }
            // si damno
            if lexer.rest().starts_with("si damno") {
                let after = &lexer.rest()[8..];
                if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                    lexer.pos += 8;
                    tokens.push(Token::SiDamno);
                    continue;
                }
            }

            let c = lexer.advance().unwrap();

            // String literals
            if c == '"' || c == '\'' {
                let s = lexer.read_string(c);
                tokens.push(Token::LitStr(s));
                continue;
            }

            // Numbers
            if c.is_ascii_digit() {
                tokens.push(lexer.read_number(c));
                continue;
            }

            // Minus (could be negative number in expression context)
            if c == '-' {
                if lexer.peek() == Some('>') { lexer.advance(); } // ignore ->
                else { tokens.push(Token::Minus); }
                continue;
            }

            // Two-char operators
            if c == '<' {
                if lexer.peek() == Some('-') { lexer.advance(); tokens.push(Token::Arrow); }
                else if lexer.peek() == Some('=') { lexer.advance(); tokens.push(Token::Le); }
                else { tokens.push(Token::Lt); }
                continue;
            }
            if c == '>' {
                if lexer.peek() == Some('=') { lexer.advance(); tokens.push(Token::Ge); }
                else { tokens.push(Token::Gt); }
                continue;
            }
            if c == '!' && lexer.peek() == Some('=') {
                lexer.advance(); tokens.push(Token::Ne);
                continue;
            }
            if c == '*' {
                if lexer.peek() == Some('*') { lexer.advance(); tokens.push(Token::StarStar); }
                else { tokens.push(Token::Star); }
                continue;
            }
            if c == '/' {
                if lexer.peek() == Some('/') { lexer.advance(); tokens.push(Token::SlashSlash); }
                else { tokens.push(Token::Slash); }
                continue;
            }

            // Single char operators/punctuation
            match c {
                '+' => tokens.push(Token::Plus),
                '%' => tokens.push(Token::Percent),
                '=' => tokens.push(Token::Eq),
                '.' => tokens.push(Token::Dot),
                ',' => tokens.push(Token::Comma),
                ':' => tokens.push(Token::Colon),
                '(' => tokens.push(Token::LParen),
                ')' => tokens.push(Token::RParen),
                '[' => tokens.push(Token::LBracket),
                ']' => tokens.push(Token::RBracket),
                '{' => tokens.push(Token::LBrace),
                '}' => tokens.push(Token::RBrace),
                _ if c.is_alphabetic() || c == '_' => {
                    let ident = lexer.read_ident(c);
                    let tok = match ident.as_str() {
                        "quet" | "que" | "soit" => Token::Que,
                        "dist" | "dire" => Token::Dist,
                        "si" => Token::Si,
                        "altresi" => Token::Altresi,
                        "fin" | "fin." => Token::CiFine,
                        "savir" => Token::Savir,
                        "returnar" | "rendre" => Token::Returnar,
                        "cessar" => Token::Cessar,
                        "avant" => Token::Avant,
                        "assaier" => Token::Assaier,
                        "querre" => Token::Querre,
                        "archet" => Token::Archet,
                        "nouveau" => Token::Nouveau,
                        "in" => Token::In,
                        "de" => Token::De,
                        "pas" => Token::Pas,
                        "et" => Token::Et,
                        "ou" => Token::Ou,
                        "non" => Token::Non,
                        "vrai" | "VRAI" => Token::LitBool(true),
                        "faux" | "FAUX" => Token::LitBool(false),
                        "nul" | "nulz" | "NOIENT" => Token::Null,
                        _ => Token::Ident(ident),
                    };
                    tokens.push(tok);
                }
                _ => {} // ignore unknown chars
            }
        }
        tokens
    }
}
