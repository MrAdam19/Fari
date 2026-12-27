//! Listes typées sans runtime (niveau 4) : `liste[entier]`, `liste[reel]`,
//! `liste[bool]`, `liste[texte]`.
//!
//! Une liste du niveau 4 est toujours une liste typée de l'interpréteur :
//! née à un endroit annoté `liste[T]` (variable, paramètre, résultat,
//! valeur par défaut), ou faite d'une telle liste (`+`, `*`, tranche,
//! `copier()`). Une liste écrite ailleurs (`dist([1, 2])`, `x in [1, 2]`)
//! est sans type dans l'interpréteur : elle n'est permise que là où elle
//! sert sur-le-champ, jamais rangée dans une variable (où l'interpréteur la
//! laisserait recevoir n'importe quoi).
//!
//! Les erreurs dont le message dépend des valeurs (index hors bornes,
//! `pop()`) sont celles de l'interpréteur, à l'exécution ; un élément d'un
//! autre type, refusé à coup sûr par l'interpréteur avec sa valeur dans le
//! message, est refusé à la compilation (le mode automatique prend alors
//! le socle).

use super::*;

/// Type IR d'une `liste[T]`.
pub(super) fn type_liste(t: TypeElement) -> Type {
    Type::Liste(element(t))
}

/// Type IR des éléments d'une `liste[T]`.
fn element(t: TypeElement) -> fir::Element {
    match t {
        TypeElement::Entier => fir::Element::Entier,
        TypeElement::Reel => fir::Element::Reel,
        TypeElement::Bool => fir::Element::Bool,
        TypeElement::Texte => fir::Element::Texte,
    }
}

/// Annotation d'une liste d'éléments `e` (`liste[entier]`…).
pub(super) fn annotation(e: fir::Element) -> &'static str {
    match e {
        fir::Element::Entier => "liste[entier]",
        fir::Element::Reel => "liste[reel]",
        fir::Element::Bool => "liste[bool]",
        fir::Element::Texte => "liste[texte]",
    }
}

/// Liste neuve sans type d'éléments (écrite hors d'un endroit annoté).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SansType {
    /// Ses éléments ont tous le type de la liste.
    Homogene,
    /// `[]` : son type IR (`liste[entier]`) n'est qu'une convention.
    Vide,
}

impl<'s, 'a, 'p> Corps<'s, 'a, 'p> {
    /// Type des éléments de la liste `l`.
    fn element_de(&self, l: fir::Local) -> Option<fir::Element> {
        match self.type_de(l) {
            Type::Liste(e) => Some(e),
            _ => None,
        }
    }

    /// Refus de ranger dans la variable `nom` une liste sans type
    /// d'éléments : l'interpréteur l'y laisserait recevoir n'importe quoi.
    pub(super) fn refuser_rangement_sans_type(&mut self, nom: &str) {
        self.refuser(format!(
            "« {nom} » reçoit une liste sans type d'éléments (écrite hors d'un endroit annoté « liste[T] ») : \
             {SANS_RUNTIME}. Déclarez une variable annotée (« quet {nom}: liste[entier] <- … »)."));
    }

    /// `dst` (une branche de `a si c autrement b`, valant `a` ou `b`) est
    /// sans type si l'une d'elles l'est.
    pub(super) fn sans_type_de_l_une(&mut self, dst: fir::Local, a: fir::Local, b: fir::Local) {
        let (sa, sb) = (self.sans_type.get(&a).copied(), self.sans_type.get(&b).copied());
        let s = match (sa, sb) {
            (None, None) => return,
            (Some(SansType::Vide), Some(SansType::Vide)) => SansType::Vide,
            _ => SansType::Homogene,
        };
        self.sans_type.insert(dst, s);
    }

    /// Une valeur à un endroit annoté `liste[T]` : une `liste[T]` de
    /// l'interpréteur ; sinon l'erreur est sûre (refusée : son message
    /// montre la valeur).
    pub(super) fn convertir_liste(&mut self, v: Val, t: TypeElement) -> Val {
        let attendu = type_liste(t);
        let source = self.type_de(v.local);
        if self.sans_type.contains_key(&v.local) {
            self.refuser(format!(
                "une liste sans type d'éléments là où « {} » est attendue : {SANS_RUNTIME}.", TypeListe::simple(t).annotation()));
            return self.valeur_morte(attendu);
        }
        if source == attendu {
            return v;
        }
        let article = if matches!(source, Type::Liste(_)) { "une" } else { "un" };
        self.refuser(format!(
            "{article} « {} » là où « {} » est attendue : {SANS_RUNTIME}.", nom_type(source), TypeListe::simple(t).annotation()));
        self.valeur_morte(attendu)
    }

    /// Sans runtime, valeur d'une expression à un endroit annoté
    /// `liste[T]` : une liste qu'elle crée y naît typée, comme
    /// `eval_attendu` dans l'interpréteur.
    pub(super) fn expr_liste_autonome(&mut self, e: &'p Expr, contexte: fir::ContexteListe) -> Result<Val, Erreur> {
        let fir::ContexteListe::Connu { type_liste, .. } = contexte else { return self.expr(e) };
        // Une liste imbriquée est refusée sans runtime (voir `imbriquee`).
        let Some(t) = TypeListe::de_code(type_liste).filter(|t| t.profondeur() == 1).map(TypeListe::base) else { return self.expr(e) };
        match e {
            Expr::Ternary { cond, then_val, else_val } => self.ternaire(cond, then_val, else_val, Branches::Liste(contexte)),
            Expr::BinOp { left, op: op @ (BinOp::Add | BinOp::Mul), right } => {
                let a = self.expr_liste(left, contexte)?;
                let b = self.expr_liste(right, contexte)?;
                let v = self.binop(op, a, b)?;
                Ok(self.naitre_autonome(v, t))
            }
            Expr::List(_) | Expr::ListComp { .. } | Expr::Slice { .. } => {
                let v = self.expr(e)?;
                Ok(self.naitre_autonome(v, t))
            }
            Expr::MethodCall { method, .. } if crate::listes_typees::methode_creatrice(method) => {
                let v = self.expr(e)?;
                Ok(self.naitre_autonome(v, t))
            }
            // Les prédéfinies créatrices sont refusées sans runtime.
            _ => self.expr(e),
        }
    }

    /// La liste neuve `v` naît `liste[T]` : sans type, elle le devient si
    /// ses éléments sont de type `T` (l'interpréteur refuserait sinon le
    /// premier, avec sa valeur) ; typée, elle reste telle quelle.
    fn naitre_autonome(&mut self, v: Val, t: TypeElement) -> Val {
        let attendu = type_liste(t);
        match self.sans_type.remove(&v.local) {
            None => v,
            Some(SansType::Vide) if self.type_de(v.local) == attendu => v,
            Some(SansType::Vide) => {
                let dst = self.f.local(attendu);
                self.emettre(Instr::ListeNeuve { dst, elements: Vec::new() });
                Val::temp(dst)
            }
            Some(SansType::Homogene) if self.type_de(v.local) == attendu => v,
            Some(SansType::Homogene) => {
                let e = self.element_de(v.local).map_or("sans type", |e| nom_type(e.type_()));
                self.refuser(format!(
                    "une liste d'éléments « {e} » là où « {} » est attendue (l'interpréteur refuse ses éléments) : \
                     {SANS_RUNTIME}.", TypeListe::simple(t).annotation()));
                self.valeur_morte(attendu)
            }
        }
    }

    /// `[a, b, …]` hors d'un endroit annoté : une liste sans type, dont les
    /// éléments (évalués dans l'ordre) doivent être d'un même type entier,
    /// réel, booléen ou texte.
    pub(super) fn liste_litterale(&mut self, elements: &'p [Expr]) -> Result<Val, Erreur> {
        let mut locaux = Vec::with_capacity(elements.len());
        let mut genre: Option<Type> = None;
        for e in elements {
            let v = self.expr(e)?;
            let t = self.type_de(v.local);
            if fir::Element::de(t).is_none() {
                let quoi = match t {
                    Type::Liste(_) => "les listes imbriquées (une liste dans une liste)".to_string(),
                    _ => format!("une liste qui contient une valeur « {} »", nom_type(t)),
                };
                self.refuser(format!("{quoi} : {SANS_RUNTIME}."));
                return Ok(self.valeur_morte(type_liste(TypeElement::Entier)));
            }
            match genre {
                Some(g) if g != t => {
                    self.refuser(format!(
                        "une liste qui mêle des « {} » et des « {} » : {SANS_RUNTIME}. Une liste typée (« liste[entier] »…) \
                         n'a qu'un type d'éléments.", nom_type(g), nom_type(t)));
                    return Ok(self.valeur_morte(type_liste(TypeElement::Entier)));
                }
                _ => genre = Some(t),
            }
            // La liste garde sa propre valeur (un texte est retenu).
            locaux.push(v.local);
        }
        let e = genre.and_then(fir::Element::de).unwrap_or(fir::Element::Entier);
        let dst = self.f.local(Type::Liste(e));
        self.emettre(Instr::ListeNeuve { dst, elements: locaux });
        let s = if elements.is_empty() { SansType::Vide } else { SansType::Homogene };
        self.sans_type.insert(dst, s);
        Ok(Val::temp(dst))
    }

    /// L'index d'une liste est-il un entier ? Sinon, refus : l'interpréteur
    /// convertit un réel, un booléen ou un texte de chiffres.
    fn index_de_liste(&mut self, i: Val) -> bool {
        let t = self.type_de(i.local);
        if t != Type::Entier {
            self.refuser(format!(
                "l'index d'une liste par un « {} » (l'interpréteur le convertit en entier) : {SANS_RUNTIME}. \
                 Écrivez un entier.", nom_type(t)));
        }
        t == Type::Entier
    }

    /// `l[i]` : l'élément (à partir de 1, négatif depuis la fin) ; hors
    /// bornes, l'erreur de l'interpréteur.
    pub(super) fn index_liste(&mut self, o: Val, index: &'p Expr) -> Result<Val, Erreur> {
        let e = self.element_de(o.local).expect("une liste");
        let i = self.expr(index)?;
        if !self.index_de_liste(i) {
            return Ok(self.valeur_morte(e.type_()));
        }
        let dst = self.f.local(e.type_());
        let echec = self.echec();
        self.emettre(Instr::LireListe { dst, liste: o.local, indice: i.local, echec });
        if e == fir::Element::Entier {
            self.libres.insert(dst, Libre::Element);
        }
        Ok(Val::temp(dst))
    }

    /// `l[debut..fin pas p]` : bornes entières ou absentes, comme
    /// l'interpréteur (évaluées dans l'ordre, puis le pas vérifié) ; une
    /// liste neuve, du même type que `l` (sans type si `l` l'est).
    pub(super) fn tranche_liste(&mut self, o: Val, bornes: [Option<&'p Expr>; 3]) -> Result<Val, Erreur> {
        let t = self.type_de(o.local);
        let mut valeurs = [None; 3];
        for (k, e) in bornes.into_iter().enumerate() {
            let Some(e) = e else { continue };
            let v = self.expr(e)?;
            let tv = self.type_de(v.local);
            if tv != Type::Entier {
                let quoi = ["le début", "la fin", "le pas"][k];
                self.refuser(format!(
                    "{quoi} d'une tranche d'une liste de type « {} » (l'interpréteur le convertit en entier, ou l'ignore) : \
                     {SANS_RUNTIME}. Écrivez un entier.", nom_type(tv)));
                return Ok(self.valeur_morte(t));
            }
            valeurs[k] = Some(v);
        }
        let pas = match valeurs[2] {
            None => self.constante(Constante::Entier(1), Type::Entier),
            Some(pas) => {
                let zero = self.constante(Constante::Entier(0), Type::Entier);
                let nul = self.f.local(Type::Bool);
                self.emettre(Instr::Comparer { dst: nul, op: fir::Cmp::Egal, a: pas.local, b: zero.local });
                let (erreur, suite) = (self.f.bloc(), self.f.bloc());
                self.terminer(Fin::Si { cond: nul, alors: erreur, sinon: suite });
                self.aller(erreur);
                let echec = self.echec();
                self.lever_message("Tranche: le pas ne peut pas être zéro.", echec);
                self.aller(suite);
                pas
            }
        };
        let dst = self.f.local(t);
        self.emettre(Instr::TrancheListe {
            dst,
            liste: o.local,
            debut: valeurs[0].map(|v| v.local),
            fin: valeurs[1].map(|v| v.local),
            pas: pas.local,
        });
        if let Some(s) = self.sans_type.get(&o.local).copied() {
            self.sans_type.insert(dst, s);
        }
        Ok(Val::temp(dst))
    }

    /// La valeur `v` peut-elle entrer dans la liste `l` (`quoi` : par quelle
    /// opération) ? Une liste typée refuse un autre type (l'interpréteur le
    /// refuserait, avec sa valeur dans le message) ; une liste sans type
    /// l'accepterait, mais deviendrait mêlée.
    fn element_permis(&mut self, l: fir::Local, v: Val, quoi: &str) -> bool {
        let e = self.element_de(l).expect("une liste");
        let t = self.type_de(v.local);
        if t == e.type_() && !(self.sans_type.get(&l) == Some(&SansType::Vide)) {
            return true;
        }
        if self.sans_type.contains_key(&l) {
            self.refuser(format!(
                "« {quoi} » d'une valeur « {} » dans une liste sans type d'éléments : {SANS_RUNTIME}. \
                 Rangez d'abord la liste dans une variable annotée (« quet l: liste[entier] <- … »).", nom_type(t)));
        } else {
            self.refuser(format!(
                "« {quoi} » d'une valeur « {} » dans une « {} » (l'interpréteur la refuse) : {SANS_RUNTIME}.",
                nom_type(t), annotation(e)));
        }
        false
    }

    /// `l[i] <- v` (`v`, puis `i`, puis `l` déjà évalués) : l'élément
    /// remplacé, la liste changée sur place ; hors bornes, l'erreur de
    /// l'interpréteur, la liste intacte.
    pub(super) fn ecrire_liste(&mut self, o: Val, i: Val, v: Val) {
        if !self.element_permis(o.local, v, "l[i] <- …") || !self.index_de_liste(i) {
            return;
        }
        let echec = self.echec();
        self.emettre(Instr::EcrireListe { liste: o.local, indice: i.local, valeur: v.local, echec });
    }

    /// Une liste sans type `[]` mise au type d'éléments `e` (une autre liste
    /// vide) ; toute autre liste reste elle-même.
    fn accorder_vide(&mut self, v: Val, e: fir::Element) -> Val {
        if self.sans_type.get(&v.local) != Some(&SansType::Vide) || self.element_de(v.local) == Some(e) {
            return v;
        }
        let dst = self.f.local(Type::Liste(e));
        self.emettre(Instr::ListeNeuve { dst, elements: Vec::new() });
        self.sans_type.insert(dst, SansType::Vide);
        Val::temp(dst)
    }

    /// Sans runtime, `a op b` avec une liste : `+` de deux listes, ou avec
    /// un texte (la liste écrite comme `dist` l'écrit) ; `*` d'une liste et
    /// d'un entier ; `=`, `!=` ; `in`, `non in`. Le reste est refusé.
    pub(super) fn binop_liste(&mut self, op: &BinOp, a: Val, b: Val) -> Val {
        let (ta, tb) = (self.type_de(a.local), self.type_de(b.local));
        let (la, lb) = (matches!(ta, Type::Liste(_)), matches!(tb, Type::Liste(_)));
        match op {
            BinOp::Add if ta == Type::Texte || tb == Type::Texte => {
                let (x, y) = (self.vers_texte(a), self.vers_texte(b));
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::Concatener { dst, a: x.local, b: y.local });
                Val::temp(dst)
            }
            BinOp::Add if la && lb => self.concatener_listes(a, b),
            BinOp::Mul if la && tb == Type::Entier => {
                let dst = self.f.local(ta);
                self.emettre(Instr::RepeterListe { dst, liste: a.local, fois: b.local });
                if let Some(s) = self.sans_type.get(&a.local).copied() {
                    self.sans_type.insert(dst, s);
                }
                Val::temp(dst)
            }
            BinOp::Eq | BinOp::Ne if la && lb => {
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ListesEgales { dst, a: a.local, b: b.local });
                self.nier_si(dst, *op == BinOp::Ne)
            }
            // Une liste et une autre valeur ne sont jamais égales.
            BinOp::Eq | BinOp::Ne if ta != Type::Dyn && tb != Type::Dyn => {
                self.constante(Constante::Bool(*op == BinOp::Ne), Type::Bool)
            }
            BinOp::In | BinOp::NotIn if lb && fir::Element::de(ta).is_some() => {
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ContientListe { dst, liste: b.local, valeur: a.local });
                self.nier_si(dst, *op == BinOp::NotIn)
            }
            // Une liste n'est jamais l'élément d'une liste de nombres, de
            // booléens ou de textes.
            BinOp::In | BinOp::NotIn if la && lb => self.constante(Constante::Bool(*op == BinOp::NotIn), Type::Bool),
            BinOp::In | BinOp::NotIn if la && tb == Type::Texte => {
                // Comme l'interpréteur : la liste écrite en texte, cherchée.
                let motif = self.vers_texte(a);
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ContientTexte { dst, texte: b.local, motif: motif.local });
                self.nier_si(dst, *op == BinOp::NotIn)
            }
            BinOp::In | BinOp::NotIn => {
                let quoi = if lb { format!("une valeur « {} »", nom_type(ta)) } else { format!("un « {} »", nom_type(tb)) };
                self.refuser(format!("« in » avec une liste et {quoi} : {SANS_RUNTIME}."));
                self.valeur_morte(Type::Bool)
            }
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                self.refuser(format!("comparer (<, >) une liste : {SANS_RUNTIME}."));
                self.valeur_morte(Type::Bool)
            }
            BinOp::Mul if lb && ta == Type::Entier => {
                self.refuser(format!("« n * l » (un entier, puis une liste) : {SANS_RUNTIME}. Écrivez « l * n »."));
                self.valeur_morte(tb)
            }
            _ => {
                let (l, autre) = if la { (ta, tb) } else { (tb, ta) };
                self.refuser(format!(
                    "ce calcul avec une liste et une valeur « {} » (seuls + de deux listes et * par un entier en font une \
                     liste) : {SANS_RUNTIME}.", nom_type(autre)));
                self.valeur_morte(l)
            }
        }
    }

    /// `dst`, nié si `nier`.
    fn nier_si(&mut self, dst: fir::Local, nier: bool) -> Val {
        if !nier {
            return Val::temp(dst);
        }
        let non = self.f.local(Type::Bool);
        self.emettre(Instr::Non { dst: non, src: dst });
        Val::temp(non)
    }

    /// `a + b`, deux listes : comme l'interpréteur, une liste typée
    /// l'emporte (les éléments d'une liste sans type y entrent s'ils sont de
    /// son type) ; deux listes typées de types différents, l'erreur
    /// « Opération '+' invalide ».
    fn concatener_listes(&mut self, a: Val, b: Val) -> Val {
        let eb = self.element_de(b.local).expect("une liste");
        let a = self.accorder_vide(a, eb);
        let ea = self.element_de(a.local).expect("une liste");
        let b = self.accorder_vide(b, ea);
        let (ta, tb) = (self.type_de(a.local), self.type_de(b.local));
        let (sa, sb) = (self.sans_type.get(&a.local).copied(), self.sans_type.get(&b.local).copied());
        if ta != tb {
            let (ea, eb) = (self.element_de(a.local).expect("une liste"), self.element_de(b.local).expect("une liste"));
            match (sa, sb) {
                (None, None) => {
                    // Deux listes typées : l'erreur sûre, au message connu.
                    let message = fari_runtime::messages::listes_incompatibles("+", annotation(ea), annotation(eb));
                    let echec = self.echec();
                    self.lever_message(&message, echec);
                }
                (None, Some(_)) | (Some(_), None) => {
                    let (typee, autre) = if sa.is_none() { (ea, eb) } else { (eb, ea) };
                    self.refuser(format!(
                        "« + » d'une « {} » et d'une liste sans type d'éléments « {} » (l'interpréteur les refuse) : \
                         {SANS_RUNTIME}.", annotation(typee), nom_type(autre.type_())));
                }
                (Some(_), Some(_)) => {
                    self.refuser(format!(
                        "« + » de deux listes sans type, d'éléments « {} » et « {} » (une liste mêlée) : {SANS_RUNTIME}.",
                        nom_type(ea.type_()), nom_type(eb.type_())));
                }
            }
            return self.valeur_morte(if sa.is_none() { ta } else { tb });
        }
        let dst = self.f.local(ta);
        self.emettre(Instr::ConcatenerListes { dst, a: a.local, b: b.local });
        match (sa, sb) {
            (Some(SansType::Vide), Some(SansType::Vide)) => {
                self.sans_type.insert(dst, SansType::Vide);
            }
            (Some(_), Some(_)) => {
                self.sans_type.insert(dst, SansType::Homogene);
            }
            _ => {}
        }
        Val::temp(dst)
    }

    /// `l.methode(args…)` d'une liste : `ajouter`, `inserer`, `pop`,
    /// `vider`, `copier` (et leurs noms anglais) ; `utilise` : la valeur
    /// sert (`ajouter`, `inserer` et `vider` ne rendent rien).
    pub(super) fn methode_liste(&mut self, o: Val, methode: &str, args: &'p [Expr], utilise: bool) -> Result<Val, Erreur> {
        let e = self.element_de(o.local).expect("une liste");
        let (nom, permis): (&str, &[usize]) = match methode {
            "ajouter" | "append" => ("ajouter", &[1]),
            "inserer" | "insert" => ("inserer", &[2]),
            "pop" | "depiler" => ("pop", &[0, 1]),
            "vider" | "clear" => ("vider", &[0]),
            "copier" | "copy" => ("copier", &[0]),
            _ => {
                self.refuser(format!("la méthode « {methode} » d'une liste : {SANS_RUNTIME}."));
                return Ok(self.valeur_morte(Type::Dyn));
            }
        };
        if !permis.contains(&args.len()) {
            let n = args.len();
            let il_faut = match permis {
                [0] => "il n'en faut aucun",
                [1] => "il en faut un seul",
                [2] => "il en faut deux (la place, puis la valeur)",
                _ => "il en faut zéro ou un (la place)",
            };
            let s = if n > 1 { "s" } else { "" };
            self.refuser(format!("« {methode} » avec {n} argument{s} : sans runtime, {il_faut}."));
            return Ok(self.valeur_morte(Type::Dyn));
        }
        let mut valeurs = Vec::with_capacity(args.len());
        for a in args {
            valeurs.push(self.expr(a)?);
        }
        let rien = matches!(nom, "ajouter" | "inserer" | "vider");
        if rien && utilise {
            self.refuser(format!("la valeur de « {methode} », qui ne rend rien (nul) : {SANS_RUNTIME}."));
        }
        match (nom, valeurs.as_slice()) {
            ("ajouter", [v]) => {
                if self.element_permis(o.local, *v, methode) {
                    self.emettre(Instr::AjouterListe { liste: o.local, valeur: v.local });
                }
            }
            ("inserer", [i, v]) => {
                let i_entier = self.type_de(i.local) == Type::Entier;
                if !i_entier {
                    self.refuser(format!(
                        "la place de « {methode} » de type « {} » (l'interpréteur la convertit en entier) : {SANS_RUNTIME}. \
                         Écrivez un entier.", nom_type(self.type_de(i.local))));
                } else if self.element_permis(o.local, *v, methode) {
                    self.emettre(Instr::InsererListe { liste: o.local, indice: i.local, valeur: v.local });
                }
            }
            ("vider", []) => self.emettre(Instr::ViderListe { liste: o.local }),
            ("pop", indice) => {
                if let [i] = indice {
                    if self.type_de(i.local) != Type::Entier {
                        self.refuser(format!(
                            "la place de « {methode} » de type « {} » (l'interpréteur la convertit en entier) : \
                             {SANS_RUNTIME}. Écrivez un entier.", nom_type(self.type_de(i.local))));
                        return Ok(self.valeur_morte(e.type_()));
                    }
                }
                let dst = self.f.local(e.type_());
                let echec = self.echec();
                self.emettre(Instr::RetirerListe { dst, liste: o.local, indice: indice.first().map(|i| i.local), echec });
                if e == fir::Element::Entier {
                    self.libres.insert(dst, Libre::Element);
                }
                return Ok(Val::temp(dst));
            }
            ("copier", []) => {
                let dst = self.f.local(Type::Liste(e));
                self.emettre(Instr::CopierListe { dst, liste: o.local });
                if let Some(s) = self.sans_type.get(&o.local).copied() {
                    self.sans_type.insert(dst, s);
                }
                return Ok(Val::temp(dst));
            }
            _ => unreachable!("arité vérifiée"),
        }
        Ok(self.valeur_morte(Type::Bool))
    }

    /// Sans runtime, `por cadhuna x in l` : les éléments de la liste pris
    /// au départ (une copie : le corps peut changer la liste), un par tour ;
    /// la variable est neuve à chaque tour.
    pub(super) fn por_cadhuna_liste(&mut self, vars: &[String], v: Val, corps: &'p [Stmt]) -> Result<(), Erreur> {
        let [var] = vars else {
            self.refuser(format!("« por cadhuna » à plusieurs variables sur une liste : {SANS_RUNTIME}."));
            return Ok(());
        };
        let t = self.type_de(v.local);
        let e = self.element_de(v.local).expect("une liste");
        let source = self.f.local(t);
        self.emettre(Instr::CopierListe { dst: source, liste: v.local });
        let n = self.f.local(Type::Entier);
        self.emettre(Instr::LongueurListe { dst: n, liste: source });
        let pos = self.constante(Constante::Entier(0), Type::Entier).local;
        let (test, corps_b, suivant, sortie) = (self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Saut(test));
        self.aller(test);
        let encore = self.f.local(Type::Bool);
        self.emettre(Instr::Comparer { dst: encore, op: fir::Cmp::Inferieur, a: pos, b: n });
        self.terminer(Fin::Si { cond: encore, alors: corps_b, sinon: sortie });
        self.aller(corps_b);
        let x = self.f.local(e.type_());
        self.emettre(Instr::ElementListe { dst: x, liste: source, position: pos });
        if e == fir::Element::Entier {
            self.libres.insert(x, Libre::Boucle(super::super::modules::sans_marques(var)));
        }
        self.portees.push(HashMap::new());
        self.lier(var, Var { local: x, typee: None, liste: None });
        self.boucles.push(Boucle { continuer: suivant, sortie, finaux: self.finaux.len() });
        let r = self.bloc_ast(corps);
        self.boucles.pop();
        self.portees.pop();
        r?;
        self.terminer(Fin::Saut(suivant));
        self.aller(suivant);
        let un = self.constante(Constante::Entier(1), Type::Entier);
        let (somme, deborde) = (self.f.local(Type::Entier), self.f.local(Type::Bool));
        self.emettre(Instr::AjouterVerifie { dst: somme, deborde, a: pos, b: un.local });
        self.emettre(Instr::Copier { dst: pos, src: somme });
        self.terminer(Fin::Saut(test));
        // Après le parcours, la copie et le dernier élément sont rendus.
        self.aller(sortie);
        self.emettre(Instr::ListeNeuve { dst: source, elements: Vec::new() });
        if e == fir::Element::Texte {
            let vide = self.texte("");
            self.emettre(Instr::TexteConstant { dst: x, texte: vide });
        }
        Ok(())
    }
}
