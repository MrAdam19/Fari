//! Syntaxe des commandes du shell Fari : texte → `Liste`.
//!
//! Une ligne de commande est une suite de chaînes `&&` / `||` (séparées par `;`,
//! `&` ou un saut de ligne) de tuyaux `|` de commandes simples. Une commande
//! simple : des affectations `NOM=valeur`, des mots, des redirections.
//!
//! - **Total** : `analyser` ne panique jamais. Une entrée qui s'arrête au milieu
//!   d'une construction (guillemet non fermé, `|` ou `&&` final, `\` final,
//!   `$(` sans `)`, document `<<FIN` sans sa ligne `FIN`) donne
//!   `Erreur::Incomplete` : le mode interactif et le lexer Fari lisent alors la
//!   ligne suivante.
//! - **Expansions Fari** : `$nom` est une variable Fari (sinon d'environnement),
//!   `${expression}` une expression Fari, `$(commande)` une capture.
//! - **Alias** : remplacés dans le texte quand ils sont en position de commande,
//!   jamais deux fois le même dans une commande (`alias ls='ls --color'`).

/// Morceau d'un mot, avant expansion.
#[derive(Debug, Clone, PartialEq)]
pub enum Partie {
    /// Texte nu : soumis au tilde (en tête de mot), aux accolades et aux jokers.
    Nu(String),
    /// Texte protégé (`'…'`, `\x`, texte entre `"…"`) : pris tel quel.
    Protege(String),
    /// `"…"` : variables et captures développées, sans découpage ni jokers.
    Guillemets(Vec<Partie>),
    /// `$nom`, `${nom}`, `$?`, `$$`, `$!`, `$#`, `$0`…`$9`.
    Variable(String),
    /// `${expression}` : expression Fari.
    Expression(String),
    /// `$(commande)` ou `` `commande` `` : sortie standard de la commande.
    Capture(String),
}

/// Un mot de la ligne de commande.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mot {
    pub parties: Vec<Partie>,
}

impl Mot {
    /// Texte du mot s'il ne contient aucune expansion (`ls`, `'a b'`, `\$x`).
    pub fn litteral(&self) -> Option<String> {
        fn ajouter(s: &mut String, p: &Partie) -> bool {
            match p {
                Partie::Nu(t) | Partie::Protege(t) => { s.push_str(t); true }
                Partie::Guillemets(ps) => ps.iter().all(|q| ajouter(s, q)),
                _ => false,
            }
        }
        let mut s = String::new();
        self.parties.iter().all(|p| ajouter(&mut s, p)).then_some(s)
    }

    /// Mot entièrement nu (ni guillemets ni expansion) : candidat alias.
    pub fn nu(&self) -> Option<&str> {
        match self.parties.as_slice() {
            [Partie::Nu(t)] => Some(t),
            _ => None,
        }
    }
}

/// Redirection d'un descripteur.
#[derive(Debug, Clone, PartialEq)]
pub struct Redirection {
    pub fd: i32,
    pub genre: GenreRedir,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GenreRedir {
    /// `< fichier`
    Lire(Mot),
    /// `> fichier`, `>| fichier`
    Ecrire(Mot),
    /// `>> fichier`
    Ajouter(Mot),
    /// `>&2`, `2>&1`, `<&3`
    Dupliquer(i32),
    /// `>&-`, `2>&-`
    Fermer,
    /// `<<< texte`
    Texte(Mot),
    /// `<<FIN` … `FIN` : le corps, développé à l'exécution sauf `<<'FIN'`.
    Document(Vec<Partie>),
}

/// Commande simple : `NOM=v cmd arg1 arg2 > f`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Commande {
    pub affectations: Vec<(String, Mot)>,
    pub mots: Vec<Mot>,
    pub redirections: Vec<Redirection>,
}

/// `cmd1 | cmd2 | …`, éventuellement nié par `!`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pipeline {
    pub commandes: Vec<Commande>,
    pub negation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lien {
    Et,
    Ou,
}

/// `p1 && p2 || p3`, lancée en arrière-plan si suivie de `&`.
#[derive(Debug, Clone, PartialEq)]
pub struct EtOu {
    pub premier: Pipeline,
    pub suite: Vec<(Lien, Pipeline)>,
    pub fond: bool,
    /// Texte source (alias développés), pour la liste des tâches.
    pub texte: String,
}

pub type Liste = Vec<EtOu>;

#[derive(Debug, Clone, PartialEq)]
pub enum Erreur {
    /// L'entrée s'arrête au milieu d'une construction : lire la suite.
    Incomplete,
    Invalide(String),
}

impl Erreur {
    pub fn message(&self) -> String {
        match self {
            Erreur::Incomplete => "commande incomplète".to_string(),
            Erreur::Invalide(m) => m.clone(),
        }
    }
}

type Res<T> = Result<T, Erreur>;

/// Nombre maximal d'alias développés dans une même commande.
const MAX_ALIAS: usize = 32;
/// Imbrication maximale de `$(…)` et `"…"` lors de l'analyse.
const MAX_PROFONDEUR: u32 = 64;

/// Analyse sans alias.
pub fn analyser(src: &str) -> Res<Liste> {
    analyser_avec(src, &|_| None)
}

/// Analyse en développant les alias donnés par `alias`.
pub fn analyser_avec(src: &str, alias: &dyn Fn(&str) -> Option<String>) -> Res<Liste> {
    Analyseur { src: src.to_string(), pos: 0, alias, alias_vus: Vec::new(), profondeur: 0 }.liste()
}

/// `c` sépare-t-il les mots ?
pub fn est_meta(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\r' || matches!(c, '\n' | ';' | '|' | '&' | '<' | '>' | '(' | ')')
}

/// Nom de variable valide (`NOM=…`, `${nom}`) : lettre ou `_`, puis lettres,
/// chiffres ou `_`.
pub fn est_nom(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && cs.all(|c| c.is_alphanumeric() || c == '_')
}

/// Position du `)` qui ferme un `$(` dont le contenu commence à `debut`, en
/// sautant les guillemets, les échappements et les parenthèses imbriquées.
pub fn fin_parenthese(src: &str, debut: usize) -> Option<usize> {
    let b = src.as_bytes();
    let mut i = debut;
    let mut niveau = 1usize;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'\'' => i = src[i + 1..].find('\'').map(|n| i + 1 + n)?,
            b'"' => i = fin_guillemets(src, i + 1)?,
            b'(' => niveau += 1,
            b')' => {
                niveau -= 1;
                if niveau == 0 { return Some(i); }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Position du `"` fermant (le contenu commence à `debut`).
fn fin_guillemets(src: &str, debut: usize) -> Option<usize> {
    let b = src.as_bytes();
    let mut i = debut;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'"' => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Position du `}` qui ferme un `${` dont le contenu commence à `debut`. Le
/// contenu est du Fari : ses chaînes (`"…"`, `'…'`) peuvent contenir `}`.
pub fn fin_accolade(src: &str, debut: usize) -> Option<usize> {
    let b = src.as_bytes();
    let mut i = debut;
    let mut niveau = 1usize;
    while i < b.len() {
        match b[i] {
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    if b[i] == b'\\' { i += 1; }
                    i += 1;
                }
                if i >= b.len() { return None; }
            }
            b'{' => niveau += 1,
            b'}' => {
                niveau -= 1;
                if niveau == 0 { return Some(i); }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

struct Analyseur<'a> {
    /// Possédé : les alias réécrivent le texte en place.
    src: String,
    pos: usize,
    alias: &'a dyn Fn(&str) -> Option<String>,
    alias_vus: Vec<String>,
    profondeur: u32,
}

impl Analyseur<'_> {
    fn car(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn car_a(&self, decalage: usize) -> Option<char> {
        self.src.get(self.pos + decalage..).and_then(|s| s.chars().next())
    }

    fn commence(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    fn fin(&self) -> bool {
        self.pos >= self.src.len()
    }

    /// Blancs et `\` + saut de ligne (continuation).
    fn blancs(&mut self) {
        loop {
            match self.car() {
                Some(' ' | '\t' | '\r') => self.pos += 1,
                Some('\\') if self.car_a(1) == Some('\n') => self.pos += 2,
                _ => return,
            }
        }
    }

    /// Blancs, sauts de ligne et commentaires.
    fn blancs_et_lignes(&mut self) {
        loop {
            self.blancs();
            match self.car() {
                Some('\n') => self.pos += 1,
                Some('#') => self.commentaire(),
                _ => return,
            }
        }
    }

    fn commentaire(&mut self) {
        self.pos = self.src[self.pos..].find('\n').map_or(self.src.len(), |n| self.pos + n);
    }

    fn inattendu(&self) -> Erreur {
        match self.car() {
            None => Erreur::Incomplete,
            Some('\n') => Erreur::Invalide("fin de ligne inattendue".to_string()),
            Some(c) => {
                let op: String = self.src[self.pos..].chars().take_while(|&c| matches!(c, ';' | '|' | '&' | '<' | '>' | '(' | ')')).collect();
                let op = if op.is_empty() { c.to_string() } else { op };
                Erreur::Invalide(format!("« {} » inattendu", op))
            }
        }
    }

    // ─── Listes, chaînes, tuyaux ─────────────────────────────────────────

    fn liste(&mut self) -> Res<Liste> {
        let mut out = Vec::new();
        loop {
            self.blancs_et_lignes();
            if self.fin() { return Ok(out); }
            if matches!(self.car(), Some(';' | '&' | '|' | ')')) { return Err(self.inattendu()); }
            let debut = self.pos;
            let mut etou = self.etou()?;
            etou.texte = self.src[debut..self.pos].trim().to_string();
            self.blancs();
            match self.car() {
                None => {}
                Some(';' | '\n') => self.pos += 1,
                Some('&') => { self.pos += 1; etou.fond = true; }
                Some('#') => self.commentaire(),
                _ => return Err(self.inattendu()),
            }
            out.push(etou);
        }
    }

    fn etou(&mut self) -> Res<EtOu> {
        let premier = self.pipeline()?;
        let mut suite = Vec::new();
        loop {
            self.blancs();
            let lien = if self.commence("&&") { Lien::Et } else if self.commence("||") { Lien::Ou } else { break };
            self.pos += 2;
            self.blancs_et_lignes();
            if self.fin() { return Err(Erreur::Incomplete); }
            suite.push((lien, self.pipeline()?));
        }
        Ok(EtOu { premier, suite, fond: false, texte: String::new() })
    }

    fn pipeline(&mut self) -> Res<Pipeline> {
        self.blancs();
        let negation = self.car() == Some('!') && self.car_a(1).is_none_or(|c| c == ' ' || c == '\t');
        if negation { self.pos += 1; }
        let mut commandes = vec![self.commande()?];
        loop {
            self.blancs();
            if self.commence("||") || !self.commence("|") { break; }
            self.pos += 1;
            // `|&` : la sortie d'erreur suit la sortie standard.
            if self.car() == Some('&') {
                self.pos += 1;
                if let Some(c) = commandes.last_mut() {
                    c.redirections.push(Redirection { fd: 2, genre: GenreRedir::Dupliquer(1) });
                }
            }
            self.blancs_et_lignes();
            if self.fin() { return Err(Erreur::Incomplete); }
            commandes.push(self.commande()?);
        }
        Ok(Pipeline { commandes, negation })
    }

    // ─── Commandes ────────────────────────────────────────────────────────

    fn commande(&mut self) -> Res<Commande> {
        let mut cmd = Commande::default();
        self.alias_vus.clear();
        loop {
            self.blancs();
            match self.car() {
                None | Some('\n' | ';' | '|') => break,
                Some('&') if !self.commence("&>") => break,
                Some('(' | ')') => {
                    return Err(Erreur::Invalide(
                        "« ( » : pas de sous-shell ici — utiliser $(…) ou un bloc Fari".to_string()));
                }
                Some('#') => { self.commentaire(); break; }
                _ => {}
            }
            if let Some(r) = self.redirection()? {
                cmd.redirections.extend(r);
                continue;
            }
            let debut = self.pos;
            let mot = self.mot()?;
            if cmd.mots.is_empty() {
                if let Some(aff) = affectation(&mot) {
                    cmd.affectations.push(aff);
                    continue;
                }
                if let Some(nom) = mot.nu() {
                    if self.alias_vus.len() < MAX_ALIAS && !self.alias_vus.iter().any(|a| a == nom) {
                        if let Some(valeur) = (self.alias)(nom) {
                            self.alias_vus.push(nom.to_string());
                            self.src.replace_range(debut..self.pos, &valeur);
                            self.pos = debut;
                            continue;
                        }
                    }
                }
            }
            cmd.mots.push(mot);
        }
        if cmd.mots.is_empty() && cmd.affectations.is_empty() && cmd.redirections.is_empty() {
            return Err(self.inattendu());
        }
        Ok(cmd)
    }

    /// Redirection en tête de mot, s'il y en a une. `&>f` donne deux
    /// redirections (sortie standard, puis erreur vers la sortie).
    fn redirection(&mut self) -> Res<Option<Vec<Redirection>>> {
        let reste = &self.src[self.pos..];
        let chiffres = reste.bytes().take_while(u8::is_ascii_digit).count();
        let (fd, op) = if chiffres > 0 && reste[chiffres..].starts_with(['<', '>']) {
            match reste[..chiffres].parse::<i32>() {
                Ok(n) if n < 1024 => (Some(n), &reste[chiffres..]),
                _ => return Err(Erreur::Invalide(format!("descripteur invalide : {}", &reste[..chiffres]))),
            }
        } else {
            (None, reste)
        };
        #[derive(Clone, Copy, PartialEq)]
        enum Op { Lire, Ecrire, Ajouter, Tout, ToutAjouter, DupSortie, DupEntree, Texte, Doc, DocTab }
        let table: &[(&str, Op)] = &[
            ("&>>", Op::ToutAjouter), ("&>", Op::Tout), ("<<<", Op::Texte), ("<<-", Op::DocTab),
            ("<<", Op::Doc), ("<&", Op::DupEntree), (">>", Op::Ajouter), (">&", Op::DupSortie),
            (">|", Op::Ecrire), ("<", Op::Lire), (">", Op::Ecrire),
        ];
        let Some(&(texte_op, op)) = table.iter().find(|(s, _)| op.starts_with(s)) else { return Ok(None) };
        if fd.is_some() && matches!(op, Op::Tout | Op::ToutAjouter) { return Ok(None); }
        self.pos += chiffres + texte_op.len();
        self.blancs();
        if matches!(self.car(), None | Some('\n' | ';' | '|' | '&' | '<' | '>' | '(' | ')')) {
            return Err(Erreur::Invalide(format!("« {} » sans cible", texte_op)));
        }
        let entree = matches!(op, Op::Lire | Op::DupEntree | Op::Texte | Op::Doc | Op::DocTab);
        let fd = fd.unwrap_or(if entree { 0 } else { 1 });
        let un = |genre| Ok(Some(vec![Redirection { fd, genre }]));
        let tout = |genre| Ok(Some(vec![
            Redirection { fd: 1, genre },
            Redirection { fd: 2, genre: GenreRedir::Dupliquer(1) },
        ]));
        match op {
            Op::Lire => un(GenreRedir::Lire(self.mot()?)),
            Op::Ecrire => un(GenreRedir::Ecrire(self.mot()?)),
            Op::Ajouter => un(GenreRedir::Ajouter(self.mot()?)),
            Op::Texte => un(GenreRedir::Texte(self.mot()?)),
            Op::Tout => tout(GenreRedir::Ecrire(self.mot()?)),
            Op::ToutAjouter => tout(GenreRedir::Ajouter(self.mot()?)),
            Op::DupSortie | Op::DupEntree => {
                let mot = self.mot()?;
                match mot.litteral() {
                    Some(t) if t == "-" => un(GenreRedir::Fermer),
                    Some(t) if !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit()) => match t.parse() {
                        Ok(n) if n < 1024 => un(GenreRedir::Dupliquer(n)),
                        _ => Err(Erreur::Invalide(format!("descripteur invalide : {}", t))),
                    },
                    // `>& fichier` : comme `&> fichier`.
                    _ if op == Op::DupSortie && fd == 1 => tout(GenreRedir::Ecrire(mot)),
                    _ => Err(Erreur::Invalide(format!("« {} » attend un descripteur", texte_op))),
                }
            }
            Op::Doc | Op::DocTab => {
                let delim = self.mot()?;
                let developper = delim.parties.iter().all(|p| matches!(p, Partie::Nu(_)));
                let Some(fin) = delim.litteral() else {
                    return Err(Erreur::Invalide("délimiteur de document invalide".to_string()));
                };
                let corps = self.document(&fin, op == Op::DocTab)?;
                let parties = if developper { self.parties_document(&corps)? } else { vec![Partie::Protege(corps)] };
                un(GenreRedir::Document(parties))
            }
        }
    }

    /// Corps d'un document `<<FIN` : les lignes qui suivent la ligne en cours,
    /// jusqu'à `FIN` seul sur sa ligne. Le corps est retiré du texte, pour que
    /// l'analyse reprenne normalement après la redirection.
    fn document(&mut self, fin: &str, retirer_tabs: bool) -> Res<String> {
        let Some(nl) = self.src[self.pos..].find('\n') else { return Err(Erreur::Incomplete) };
        let debut_corps = self.pos + nl + 1;
        let mut corps = String::new();
        let mut i = debut_corps;
        loop {
            if i > self.src.len() || (i == self.src.len() && !self.src.ends_with('\n')) {
                return Err(Erreur::Incomplete);
            }
            let fin_ligne = self.src[i..].find('\n').map_or(self.src.len(), |n| i + n);
            let ligne = &self.src[i..fin_ligne];
            let ligne = if retirer_tabs { ligne.trim_start_matches('\t') } else { ligne };
            if ligne == fin {
                let fin_retrait = (fin_ligne + 1).min(self.src.len());
                self.src.replace_range(debut_corps..fin_retrait, "");
                return Ok(corps);
            }
            if i == self.src.len() { return Err(Erreur::Incomplete); }
            corps.push_str(ligne);
            corps.push('\n');
            i = fin_ligne + 1;
        }
    }

    /// Corps d'un document à développer : `$…` et `\$`, `\\`, `` \` ``.
    fn parties_document(&mut self, corps: &str) -> Res<Vec<Partie>> {
        let mut sous = Analyseur { src: corps.to_string(), pos: 0, alias: self.alias, alias_vus: Vec::new(), profondeur: self.profondeur + 1 };
        sous.texte_developpe(None)
    }

    // ─── Mots ───────────────────────────────────────────────────────────

    fn mot(&mut self) -> Res<Mot> {
        let mut parties = Vec::new();
        let mut nu = String::new();
        let vider = |nu: &mut String, parties: &mut Vec<Partie>| {
            if !nu.is_empty() { parties.push(Partie::Nu(std::mem::take(nu))); }
        };
        while let Some(c) = self.car() {
            match c {
                c if est_meta(c) => break,
                '\\' => {
                    self.pos += 1;
                    match self.car() {
                        None => return Err(Erreur::Incomplete),
                        Some('\n') => self.pos += 1,
                        Some(c) => {
                            vider(&mut nu, &mut parties);
                            parties.push(Partie::Protege(c.to_string()));
                            self.pos += c.len_utf8();
                        }
                    }
                }
                '\'' => {
                    let Some(n) = self.src[self.pos + 1..].find('\'') else { return Err(Erreur::Incomplete) };
                    vider(&mut nu, &mut parties);
                    parties.push(Partie::Protege(self.src[self.pos + 1..self.pos + 1 + n].to_string()));
                    self.pos += n + 2;
                }
                '"' => {
                    vider(&mut nu, &mut parties);
                    self.pos += 1;
                    let interieur = self.texte_developpe(Some('"'))?;
                    parties.push(Partie::Guillemets(interieur));
                }
                '$' | '`' => match self.dollar()? {
                    Some(p) => {
                        vider(&mut nu, &mut parties);
                        parties.push(p);
                    }
                    None => {
                        nu.push('$');
                        self.pos += 1;
                    }
                },
                c => {
                    nu.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
        vider(&mut nu, &mut parties);
        Ok(Mot { parties })
    }

    /// Texte entre `"…"` (si `fin` est `"`, déjà ouvert) ou corps de document
    /// (`fin` absent : jusqu'au bout). Le `"` fermant est consommé.
    fn texte_developpe(&mut self, fin: Option<char>) -> Res<Vec<Partie>> {
        if self.profondeur > MAX_PROFONDEUR { return Err(Erreur::Invalide("imbrication trop profonde".to_string())); }
        let mut parties = Vec::new();
        let mut texte = String::new();
        loop {
            let Some(c) = self.car() else {
                if fin.is_some() { return Err(Erreur::Incomplete); }
                break;
            };
            match c {
                c if Some(c) == fin => {
                    self.pos += 1;
                    break;
                }
                '\\' => {
                    match self.car_a(1) {
                        None if fin.is_some() => return Err(Erreur::Incomplete),
                        Some('\n') => {}
                        Some(n @ ('$' | '`' | '"' | '\\')) if n != '"' || fin.is_some() => texte.push(n),
                        Some(n) => { texte.push('\\'); texte.push(n); }
                        None => texte.push('\\'),
                    }
                    self.pos += 1 + self.car_a(1).map_or(0, char::len_utf8);
                }
                '$' | '`' => match self.dollar()? {
                    Some(p) => {
                        if !texte.is_empty() { parties.push(Partie::Protege(std::mem::take(&mut texte))); }
                        parties.push(p);
                    }
                    None => {
                        texte.push('$');
                        self.pos += 1;
                    }
                },
                c => {
                    texte.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
        if !texte.is_empty() || parties.is_empty() { parties.push(Partie::Protege(texte)); }
        Ok(parties)
    }

    /// `$…` ou `` `…` `` à la position courante. `None` : un `$` ordinaire.
    fn dollar(&mut self) -> Res<Option<Partie>> {
        if self.car() == Some('`') {
            let debut = self.pos + 1;
            let b = self.src.as_bytes();
            let mut i = debut;
            while i < b.len() && b[i] != b'`' {
                if b[i] == b'\\' { i += 1; }
                i += 1;
            }
            if i >= b.len() { return Err(Erreur::Incomplete); }
            let cmd = self.src[debut..i].replace("\\`", "`");
            self.pos = i + 1;
            return Ok(Some(Partie::Capture(cmd)));
        }
        match self.car_a(1) {
            Some('(') => {
                let debut = self.pos + 2;
                let Some(fin) = fin_parenthese(&self.src, debut) else { return Err(Erreur::Incomplete) };
                let cmd = self.src[debut..fin].to_string();
                self.pos = fin + 1;
                Ok(Some(Partie::Capture(cmd)))
            }
            Some('{') => {
                let debut = self.pos + 2;
                let Some(fin) = fin_accolade(&self.src, debut) else { return Err(Erreur::Incomplete) };
                let interieur = self.src[debut..fin].trim().to_string();
                self.pos = fin + 1;
                if interieur.is_empty() { return Err(Erreur::Invalide("« ${} » vide".to_string())); }
                Ok(Some(if est_nom(&interieur) { Partie::Variable(interieur) } else { Partie::Expression(interieur) }))
            }
            Some(c @ ('?' | '$' | '!' | '#' | '0'..='9')) => {
                self.pos += 2;
                Ok(Some(Partie::Variable(c.to_string())))
            }
            Some(c) if c.is_alphabetic() || c == '_' => {
                let debut = self.pos + 1;
                let long = self.src[debut..].find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(self.src.len() - debut);
                self.pos = debut + long;
                Ok(Some(Partie::Variable(self.src[debut..self.pos].to_string())))
            }
            _ => Ok(None),
        }
    }
}

/// `NOM=valeur` en tête de commande : le `=` doit être dans le texte nu initial.
fn affectation(mot: &Mot) -> Option<(String, Mot)> {
    let Some(Partie::Nu(premier)) = mot.parties.first() else { return None };
    let (nom, reste) = premier.split_once('=')?;
    if !est_nom(nom) || !nom.is_ascii() { return None; }
    let mut parties = Vec::with_capacity(mot.parties.len());
    if !reste.is_empty() { parties.push(Partie::Nu(reste.to_string())); }
    parties.extend(mot.parties[1..].iter().cloned());
    Some((nom.to_string(), Mot { parties }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nu(s: &str) -> Mot { Mot { parties: vec![Partie::Nu(s.to_string())] } }

    fn une(src: &str) -> Commande {
        let l = analyser(src).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].premier.commandes.len(), 1);
        l[0].premier.commandes[0].clone()
    }

    #[test]
    fn mots_simples() {
        assert_eq!(une("ls -la  /tmp").mots, vec![nu("ls"), nu("-la"), nu("/tmp")]);
    }

    #[test]
    fn guillemets_et_echappements() {
        let c = une(r#"echo 'a b' "c $x d" e\ f"#);
        assert_eq!(c.mots[1].parties, vec![Partie::Protege("a b".into())]);
        assert_eq!(c.mots[2].parties, vec![Partie::Guillemets(vec![
            Partie::Protege("c ".into()), Partie::Variable("x".into()), Partie::Protege(" d".into()),
        ])]);
        assert_eq!(c.mots[3].litteral().as_deref(), Some("e f"));
    }

    #[test]
    fn expansions() {
        let c = une("echo $HOME ${n * 2} ${nom} $(ls -a | wc -l) `date` $? $ fin");
        assert_eq!(c.mots[1].parties, vec![Partie::Variable("HOME".into())]);
        assert_eq!(c.mots[2].parties, vec![Partie::Expression("n * 2".into())]);
        assert_eq!(c.mots[3].parties, vec![Partie::Variable("nom".into())]);
        assert_eq!(c.mots[4].parties, vec![Partie::Capture("ls -a | wc -l".into())]);
        assert_eq!(c.mots[5].parties, vec![Partie::Capture("date".into())]);
        assert_eq!(c.mots[6].parties, vec![Partie::Variable("?".into())]);
        assert_eq!(c.mots[7], nu("$"));
    }

    #[test]
    fn accolade_avec_chaine_fari() {
        let c = une(r#"echo ${"}" + x}"#);
        assert_eq!(c.mots[1].parties, vec![Partie::Expression(r#""}" + x"#.into())]);
    }

    #[test]
    fn tuyaux_et_chaines() {
        let l = analyser("a | b && c || d ; e & f").unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].premier.commandes.len(), 2);
        assert_eq!(l[0].suite.len(), 2);
        assert_eq!(l[0].suite[0].0, Lien::Et);
        assert_eq!(l[0].suite[1].0, Lien::Ou);
        assert!(!l[0].fond);
        assert!(l[1].fond);
        assert_eq!(l[1].texte, "e");
        assert!(!l[2].fond);
    }

    #[test]
    fn redirections() {
        let c = une("cmd <in >out 2>&1 >>log 2>/dev/null &>tout <<<texte 3<&0 >&-");
        let g: Vec<_> = c.redirections.iter().map(|r| (r.fd, r.genre.clone())).collect();
        assert_eq!(g, vec![
            (0, GenreRedir::Lire(nu("in"))),
            (1, GenreRedir::Ecrire(nu("out"))),
            (2, GenreRedir::Dupliquer(1)),
            (1, GenreRedir::Ajouter(nu("log"))),
            (2, GenreRedir::Ecrire(nu("/dev/null"))),
            (1, GenreRedir::Ecrire(nu("tout"))),
            (2, GenreRedir::Dupliquer(1)),
            (0, GenreRedir::Texte(nu("texte"))),
            (3, GenreRedir::Dupliquer(0)),
            (1, GenreRedir::Fermer),
        ]);
        assert_eq!(c.mots, vec![nu("cmd")]);
    }

    #[test]
    fn affectations() {
        let c = une("A=1 B='x y' cmd C=2");
        assert_eq!(c.affectations[0], ("A".into(), nu("1")));
        assert_eq!(c.affectations[1].1.litteral().as_deref(), Some("x y"));
        assert_eq!(c.mots, vec![nu("cmd"), nu("C=2")]);
    }

    #[test]
    fn incompletes() {
        for src in ["echo 'a", "echo \"a", "ls |", "a &&", "a ||", "echo \\", "echo $(ls", "echo ${x", "cat <<FIN\nligne", "echo `date"] {
            assert_eq!(analyser(src), Err(Erreur::Incomplete), "{src:?}");
        }
    }

    #[test]
    fn invalides() {
        for src in ["| ls", "ls ; ; ls", "ls >", "(ls)", "ls && ; x", "&"] {
            assert!(matches!(analyser(src), Err(Erreur::Invalide(_))), "{src:?}");
        }
    }

    #[test]
    fn documents() {
        let l = analyser("cat <<FIN | wc -l\nun $x\ndeux\nFIN\necho fini").unwrap();
        assert_eq!(l.len(), 2);
        let r = &l[0].premier.commandes[0].redirections[0];
        assert_eq!(r.genre, GenreRedir::Document(vec![
            Partie::Protege("un ".into()), Partie::Variable("x".into()), Partie::Protege("\ndeux\n".into()),
        ]));
        assert_eq!(l[0].premier.commandes.len(), 2);
        let l = analyser("cat <<'FIN'\n$x\nFIN").unwrap();
        assert_eq!(l[0].premier.commandes[0].redirections[0].genre, GenreRedir::Document(vec![Partie::Protege("$x\n".into())]));
        let l = analyser("cat <<-FIN\n\tA\n\tFIN\n").unwrap();
        assert_eq!(l[0].premier.commandes[0].redirections[0].genre, GenreRedir::Document(vec![Partie::Protege("A\n".into())]));
    }

    #[test]
    fn alias() {
        let alias = |n: &str| match n {
            "ll" => Some("ls -la".to_string()),
            "ls" => Some("ls --color".to_string()),
            "p" => Some("ps | grep x".to_string()),
            _ => None,
        };
        let l = analyser_avec("ll /tmp", &alias).unwrap();
        assert_eq!(l[0].premier.commandes[0].mots, vec![nu("ls"), nu("--color"), nu("-la"), nu("/tmp")]);
        let l = analyser_avec("p; echo ls", &alias).unwrap();
        assert_eq!(l[0].premier.commandes.len(), 2);
        assert_eq!(l[1].premier.commandes[0].mots, vec![nu("echo"), nu("ls")]);
    }

    #[test]
    fn commentaires_et_negation() {
        let l = analyser("! grep x f # cherche\n# rien\necho a#b").unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].premier.negation);
        assert_eq!(l[0].premier.commandes[0].mots.len(), 3);
        assert_eq!(l[1].premier.commandes[0].mots[1], nu("a#b"));
    }

    #[test]
    fn ne_panique_jamais() {
        for src in ["$", "${", "$(", "`", "\\", "'", "\"", "<<", "2>&", "é$é", "a\u{0}b", "${\"}", "$((", "<<<", "cat <<\n", "x=", "=x", "!", "|&", "a |& b", "\"\\", "${'"] {
            let _ = analyser(src);
        }
    }
}
