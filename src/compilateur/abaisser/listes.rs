//! Listes typées sans runtime (niveau 4) : `liste[entier]`, `liste[reel]`,
//! `liste[bool]`, `liste[texte]`, et les listes de listes
//! (`liste[liste[entier]]`…), dont les lignes sont partagées comme dans
//! l'interpréteur.
//!
//! Une liste du niveau 4 est toujours une liste typée de l'interpréteur :
//! née à un endroit annoté `liste[T]` (variable, paramètre, résultat,
//! valeur par défaut), ou faite d'une telle liste (`+`, `*`, tranche,
//! `copier()`). Une liste écrite ailleurs (`dist([1, 2])`, `x in [1, 2]`)
//! est sans type dans l'interpréteur : elle n'est permise que là où elle
//! sert sur-le-champ, jamais rangée dans une variable (où l'interpréteur la
//! laisserait recevoir n'importe quoi).
//!
//! Une liste de listes à une place typée y naît typée à chaque niveau où
//! l'interpréteur la marque (`eval_marque`) : un littéral, ses lignes
//! littérales, `+` et `*`, une copie profonde. Une tranche ou une copie
//! d'une liste de listes sans type n'est neuve qu'au premier niveau : ses
//! lignes restent sans type, et l'interpréteur les refuse (voir
//! [`SansType`]).
//!
//! Les erreurs dont le message dépend des valeurs (index hors bornes,
//! `pop()`) sont celles de l'interpréteur, à l'exécution ; un élément d'un
//! autre type, refusé à coup sûr par l'interpréteur avec sa valeur dans le
//! message, est refusé à la compilation (le mode automatique prend alors
//! le socle).

use super::*;
use std::borrow::Cow;

/// Type IR d'une liste typée (de toute profondeur).
pub(super) fn type_de(t: TypeListe) -> Type {
    Type::Liste(fir::Ligne::de_code(t.code()).expect("un code de liste").element())
}

/// Type IR d'une `liste[T]`.
pub(super) fn type_liste(t: TypeElement) -> Type {
    type_de(TypeListe::simple(t))
}

/// Type (`TypeListe`) d'une liste d'éléments `e`.
pub(super) fn type_liste_de(e: fir::Element) -> TypeListe {
    e.code_liste().and_then(TypeListe::de_code).expect("une liste d'une profondeur permise")
}

/// Annotation d'une liste d'éléments `e` (`liste[entier]`,
/// `liste[liste[reel]]`…).
pub(super) fn annotation(e: fir::Element) -> Cow<'static, str> {
    type_liste_de(e).annotation()
}

/// Liste sans type d'éléments (écrite hors d'un endroit annoté, ou prise
/// dans une telle liste) : ce qu'elle deviendrait à une place typée, où
/// l'interpréteur ferait naître typées les listes marquées.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SansType {
    /// Ses éléments ont tous le type de la liste ; neuve à chaque niveau
    /// (un littéral et ses lignes littérales, `+` ou `*` de telles listes,
    /// une copie profonde) : elle naîtrait typée.
    Homogene,
    /// `[]` : son type IR (`liste[entier]`) n'est qu'une convention.
    Vide,
    /// Liste de listes neuve dont les lignes sont déjà typées (`trier(m)`
    /// d'une liste de listes typée) : elle naîtrait typée, et ses lignes se
    /// prennent telles quelles.
    Lignes,
    /// Liste de listes neuve, dont les lignes ne le sont pas (tranche,
    /// `copier()` d'une liste sans type) : ses lignes resteraient sans type
    /// (l'interpréteur les refuse).
    Exterieure,
    /// Liste qui existe déjà, sans type (une ligne d'une liste sans type) :
    /// l'interpréteur la refuse à une place typée.
    Inerte,
}

impl SansType {
    /// Gravité : `Vide`, `Lignes` et `Homogene` naissent, les autres non.
    fn rang(self) -> u8 {
        match self {
            SansType::Vide => 0,
            SansType::Lignes => 1,
            SansType::Homogene => 2,
            SansType::Exterieure => 3,
            SansType::Inerte => 4,
        }
    }

    /// Une liste neuve faite de listes sans type : une liste de profondeur 1
    /// est neuve à son seul niveau (`Homogene`) ; au-delà, elle l'est à chaque
    /// niveau si chacune l'était.
    pub(super) fn neuve(profondeur: u8, pire: SansType) -> SansType {
        match pire {
            SansType::Vide | SansType::Lignes | SansType::Homogene => pire,
            _ if profondeur == 1 => SansType::Homogene,
            _ => SansType::Exterieure,
        }
    }

    /// Copie au premier niveau (tranche, `copier()`, `trier(…)`) d'une
    /// liste sans type de profondeur `profondeur`.
    fn copie(self, profondeur: u8) -> SansType {
        match self {
            SansType::Vide | SansType::Lignes => self,
            SansType::Homogene if profondeur == 1 => SansType::Homogene,
            SansType::Homogene => SansType::Exterieure,
            autre => SansType::neuve(profondeur, autre),
        }
    }

    /// Une valeur qui vaut l'une ou l'autre de deux (`None` : typée) : sans
    /// type si l'une l'est (la plus grave des deux).
    pub(super) fn reunir(a: Option<SansType>, b: Option<SansType>) -> Option<SansType> {
        match (a, b) {
            (None, None) => None,
            (Some(SansType::Vide), Some(SansType::Vide)) => Some(SansType::Vide),
            (x, y) if SansType::lignes_typees(x, y) => Some(SansType::Lignes),
            (x, y) => [x, y].into_iter().flatten().chain([SansType::Homogene]).max_by_key(|s| s.rang()),
        }
    }

    /// Deux listes vides ou aux lignes typées, dont une au moins de celles-ci :
    /// ce qui les réunit (`+`, une branche ou l'autre) a des lignes typées.
    fn lignes_typees(a: Option<SansType>, b: Option<SansType>) -> bool {
        let sure = |s| matches!(s, None | Some(SansType::Vide | SansType::Lignes));
        sure(a) && sure(b) && [a, b].contains(&Some(SansType::Lignes))
    }
}

/// `trier(l)` et son nom anglais.
pub(super) fn est_trier(nom: &str) -> bool {
    matches!(nom, "trier" | "sort")
}

/// Profondeur d'une liste de type `t`, ou d'un dictionnaire (1 de plus que
/// ses valeurs) ; 0 pour une valeur qui n'en est pas une.
pub(super) fn profondeur(t: Type) -> u8 {
    match t {
        Type::Liste(e) | Type::Dict(e) => e.profondeur() + 1,
        _ => 0,
    }
}

impl<'s, 'a, 'p> Corps<'s, 'a, 'p> {
    /// Type des éléments de la liste `l`.
    fn element_de(&self, l: fir::Local) -> Option<fir::Element> {
        match self.type_de(l) {
            Type::Liste(e) => Some(e),
            _ => None,
        }
    }

    /// Refus de ranger dans la variable `nom` une liste ou un dictionnaire
    /// sans type (de type IR `t`) : l'interpréteur l'y laisserait recevoir
    /// n'importe quoi.
    pub(super) fn refuser_rangement_sans_type(&mut self, nom: &str, t: Type) {
        if let Type::Dict(_) = t {
            self.refuser(format!(
                "« {nom} » reçoit un dictionnaire sans type (écrit hors d'un endroit annoté « dict[texte, V] ») : \
                 {SANS_RUNTIME}. Déclarez une variable annotée (« quet {nom}: {} <- … »).", nom_type(t)));
            return;
        }
        self.refuser(format!(
            "« {nom} » reçoit une liste sans type d'éléments (écrite hors d'un endroit annoté « liste[T] ») : \
             {SANS_RUNTIME}. Déclarez une variable annotée (« quet {nom}: liste[entier] <- … »)."));
    }

    /// `dst` (une branche de `a si c autrement b`, valant `a` ou `b`) est
    /// sans type si l'une d'elles l'est (la plus grave des deux).
    pub(super) fn sans_type_de_l_une(&mut self, dst: fir::Local, a: fir::Local, b: fir::Local) {
        if let Some(s) = SansType::reunir(self.sans_type.get(&a).copied(), self.sans_type.get(&b).copied()) {
            self.sans_type.insert(dst, s);
        }
    }

    /// Une valeur à un endroit annoté `liste[T]` (ou `liste[liste[T]]`…) :
    /// une liste de ce type dans l'interpréteur ; sinon l'erreur est sûre
    /// (refusée : son message montre la valeur).
    pub(super) fn convertir_liste(&mut self, v: Val, t: TypeListe) -> Val {
        let attendu = type_de(t);
        let source = self.type_de(v.local);
        if self.sans_type.contains_key(&v.local) {
            self.refuser(format!("une liste sans type d'éléments là où « {} » est attendue : {SANS_RUNTIME}.", t.annotation()));
            return self.valeur_morte(attendu);
        }
        if source == attendu {
            return v;
        }
        let article = if matches!(source, Type::Liste(_)) { "une" } else { "un" };
        self.refuser(format!("{article} « {} » là où « {} » est attendue : {SANS_RUNTIME}.", nom_type(source), t.annotation()));
        self.valeur_morte(attendu)
    }

    /// Sans runtime, valeur d'une expression à un endroit annoté
    /// `liste[T]` : une liste qu'elle crée y naît typée, comme
    /// `eval_attendu` dans l'interpréteur (pour `dict[texte, V]`, voir
    /// `dicts`).
    pub(super) fn expr_liste_autonome(&mut self, e: &'p Expr, contexte: fir::ContexteListe) -> Result<Val, Erreur> {
        let fir::ContexteListe::Connu { type_conteneur, lieu } = contexte else { return self.expr(e) };
        let t = match TypeConteneur::de_code(type_conteneur) {
            Some(TypeConteneur::Liste(t)) => t,
            Some(TypeConteneur::Dict(t)) => return self.expr_dict_autonome(e, t, contexte, lieu),
            None => return self.expr(e),
        };
        match e {
            Expr::Ternary { cond, then_val, else_val } => self.ternaire(cond, then_val, else_val, Branches::Liste(contexte)),
            Expr::BinOp { left, op: op @ (BinOp::Add | BinOp::Mul), right } => {
                let a = self.expr_place(left, contexte)?;
                let b = self.expr_place(right, contexte)?;
                let v = self.binop(op, a, b, [left, right])?;
                Ok(self.naitre_autonome(v, t))
            }
            // Ses lignes vont à une place de leur type : un littéral y naît.
            Expr::List(elements) if t.profondeur() > 1 => self.liste_de_lignes(elements, t, lieu),
            Expr::List(_) | Expr::ListComp { .. } | Expr::Slice { .. } => {
                let v = self.expr(e)?;
                Ok(self.naitre_autonome(v, t))
            }
            Expr::MethodCall { method, .. } if crate::listes_typees::methode_creatrice(method) => {
                let v = self.expr(e)?;
                Ok(self.naitre_autonome(v, t))
            }
            Expr::Call { name, .. }
                if matches!(self.creatrice(e), Creatrice::Oui { profonde } if profonde || est_trier(name)) =>
            {
                let v = self.expr(e)?;
                Ok(self.naitre_autonome(v, t))
            }
            // Les autres prédéfinies créatrices sont refusées sans runtime.
            _ => self.expr(e),
        }
    }

    /// `[a, b, …]` à un endroit annoté `t` d'une liste de listes : chaque
    /// élément, dans l'ordre, à une place du type de ses lignes (un littéral
    /// y naît typé, comme `eval_marque` marque chaque niveau d'un littéral).
    fn liste_de_lignes(&mut self, elements: &'p [Expr], t: TypeListe, lieu: Lieu) -> Result<Val, Erreur> {
        let ligne = t.interieur().expect("une liste de listes");
        let contexte = a_l_endroit(ligne.into(), lieu);
        let mut locaux = Vec::with_capacity(elements.len());
        for e in elements {
            let v = self.expr_place(e, contexte)?;
            locaux.push(self.convertir_liste(v, ligne).local);
        }
        let dst = self.f.local(type_de(t));
        self.emettre(Instr::ListeNeuve { dst, elements: locaux });
        Ok(Val::temp(dst))
    }

    /// La liste neuve `v` naît du type `t` : sans type, elle le devient si
    /// ses éléments (à chaque niveau) sont de son type et neufs
    /// (l'interpréteur refuserait sinon le premier, avec sa valeur) ; typée,
    /// elle reste telle quelle.
    pub(super) fn naitre_autonome(&mut self, v: Val, t: TypeListe) -> Val {
        let attendu = type_de(t);
        match self.sans_type.remove(&v.local) {
            None => v,
            Some(SansType::Vide) if self.type_de(v.local) == attendu => v,
            Some(SansType::Vide) => {
                let dst = self.f.local(attendu);
                self.emettre(Instr::ListeNeuve { dst, elements: Vec::new() });
                Val::temp(dst)
            }
            Some(SansType::Homogene | SansType::Lignes) if self.type_de(v.local) == attendu => v,
            Some(SansType::Homogene | SansType::Lignes) => {
                let e = self.element_de(v.local).map_or(Cow::Borrowed("sans type"), |e| nom_type(e.type_()));
                self.refuser(format!(
                    "une liste d'éléments « {e} » là où « {} » est attendue (l'interpréteur refuse ses éléments) : \
                     {SANS_RUNTIME}.", t.annotation()));
                self.valeur_morte(attendu)
            }
            Some(SansType::Exterieure) => {
                self.refuser(format!(
                    "une liste de listes neuve dont les lignes ne le sont pas (tranche, « copier() » ou « trier » d'une \
                     liste sans type) là où « {} » est attendue : ses lignes restent sans type (l'interpréteur les refuse) : \
                     {SANS_RUNTIME}. Écrivez « copie_profonde(…) ».", t.annotation()));
                self.valeur_morte(attendu)
            }
            Some(SansType::Inerte) => {
                self.refuser(format!(
                    "une liste sans type d'éléments (prise dans une liste sans type) là où « {} » est attendue \
                     (l'interpréteur la refuse) : {SANS_RUNTIME}. Écrivez « copie_profonde(…) ».", t.annotation()));
                self.valeur_morte(attendu)
            }
        }
    }

    /// `[a, b, …]` hors d'un endroit annoté : une liste sans type, dont les
    /// éléments (évalués dans l'ordre) doivent être d'un même type entier,
    /// réel, booléen, texte, ou d'un même type de liste (les `[]` s'y
    /// accordent).
    pub(super) fn liste_litterale(&mut self, elements: &'p [Expr]) -> Result<Val, Erreur> {
        let mut valeurs = Vec::with_capacity(elements.len());
        for e in elements {
            valeurs.push(self.expr(e)?);
        }
        let Some((e, locaux, pire)) = self.accorder_elements(
            valeurs, "une liste", "Une liste typée (« liste[entier] »…) n'a qu'un type d'éléments.")
        else {
            return Ok(self.valeur_morte(type_liste(TypeElement::Entier)));
        };
        let dst = self.f.local(Type::Liste(e));
        self.emettre(Instr::ListeNeuve { dst, elements: locaux });
        let s = if elements.is_empty() { SansType::Vide } else { SansType::neuve(profondeur(Type::Liste(e)), pire) };
        self.sans_type.insert(dst, s);
        Ok(Val::temp(dst))
    }

    /// Les `valeurs` écrites dans un conteneur sans type (`conteneur` :
    /// « une liste » ou « un dictionnaire »), mises d'accord : leur type
    /// commun (`entier` s'il n'y en a aucune), leurs locaux, et la plus
    /// grave de celles sans type. Refus (`None`) si elles n'ont pas un même
    /// type, avec `indice`.
    pub(super) fn accorder_elements(&mut self, valeurs: Vec<Val>, conteneur: &str, indice: &str) -> Option<(fir::Element, Vec<fir::Local>, SansType)> {
        let mut genre: Option<Type> = None;
        for v in &valeurs {
            let t = self.type_de(v.local);
            if fir::Element::de(t).is_none() {
                let quoi = match t {
                    Type::Liste(_) => "les listes trop profondes (plus de 63 niveaux)".to_string(),
                    _ => format!("{conteneur} qui contient une valeur « {} »", nom_type(t)),
                };
                self.refuser(format!("{quoi} : {SANS_RUNTIME}."));
                return None;
            }
            // Une ligne `[]` prend le type des autres.
            if self.sans_type.get(&v.local) == Some(&SansType::Vide) {
                continue;
            }
            match genre {
                Some(g) if g != t => {
                    self.refuser(format!(
                        "{conteneur} qui mêle des « {} » et des « {} » : {SANS_RUNTIME}. {indice}", nom_type(g), nom_type(t)));
                    return None;
                }
                _ => genre = Some(t),
            }
        }
        let genre = genre.or_else(|| valeurs.first().map(|v| self.type_de(v.local)));
        let e = genre.and_then(fir::Element::de).unwrap_or(fir::Element::Entier);
        // Le conteneur garde sa propre valeur (un texte, une ligne, est retenu).
        let mut locaux = Vec::with_capacity(valeurs.len());
        let mut pire = SansType::Homogene;
        for v in valeurs {
            let v = match genre {
                Some(Type::Liste(ligne)) => self.accorder_vide(v, ligne),
                _ => v,
            };
            if let Some(s) = self.sans_type.get(&v.local) {
                pire = [pire, *s].into_iter().max_by_key(|s| s.rang()).expect("deux");
            }
            locaux.push(v.local);
        }
        Some((e, locaux, pire))
    }

    /// Une copie au premier niveau (`dst`, du type de `source`) d'une liste
    /// sans type le reste (voir [`SansType::copie`]).
    pub(super) fn sans_type_de_la_copie(&mut self, dst: fir::Local, source: fir::Local) {
        if let Some(s) = self.sans_type.get(&source).copied() {
            let p = profondeur(self.type_de(source));
            self.sans_type.insert(dst, s.copie(p));
        }
    }

    /// Un élément `dst` lu dans la liste (ou le dictionnaire) `liste` : une
    /// ligne d'une liste sans type est elle-même sans type (sauf
    /// [`SansType::Lignes`]).
    pub(super) fn sans_type_de_la_ligne(&mut self, dst: fir::Local, liste: fir::Local) {
        let s = self.sans_type.get(&liste);
        if matches!(self.type_de(dst), Type::Liste(_)) && s.is_some_and(|s| *s != SansType::Lignes) {
            self.sans_type.insert(dst, SansType::Inerte);
        }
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
        self.sans_type_de_la_ligne(dst, o.local);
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
        self.sans_type_de_la_copie(dst, o.local);
        Ok(Val::temp(dst))
    }

    /// La valeur `v` peut-elle entrer dans la liste `l` (`quoi` : par quelle
    /// opération) ? Une liste typée refuse un autre type (l'interpréteur le
    /// refuserait, avec sa valeur dans le message) ; une liste sans type
    /// l'accepterait, mais deviendrait mêlée.
    fn element_permis(&mut self, l: fir::Local, v: Val, quoi: &str) -> bool {
        let e = self.element_de(l).expect("une liste");
        let t = self.type_de(v.local);
        let ligne_sans_type = self.sans_type.contains_key(&v.local);
        if t == e.type_() && !ligne_sans_type && !(self.sans_type.get(&l) == Some(&SansType::Vide)) {
            return true;
        }
        if ligne_sans_type && !self.sans_type.contains_key(&l) {
            self.refuser(format!(
                "« {quoi} » d'une liste sans type d'éléments dans une « {} » (l'interpréteur la refuse) : {SANS_RUNTIME}. \
                 Écrivez « copie_profonde(…) ».", annotation(e)));
        } else if self.sans_type.contains_key(&l) {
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
        // Une ligne neuve (marquée par l'interpréteur) naît du type des
        // lignes, une fois la liste connue.
        let v = match self.element_de(o.local) {
            Some(fir::Element::Liste(ligne)) if self.sans_type.contains_key(&v.local) && !self.sans_type.contains_key(&o.local) => {
                self.naitre_autonome(v, type_liste_de(ligne.element()))
            }
            _ => v,
        };
        if !self.element_permis(o.local, v, "l[i] <- …") || !self.index_de_liste(i) {
            return;
        }
        let echec = self.echec();
        self.emettre(Instr::EcrireListe { liste: o.local, indice: i.local, valeur: v.local, echec });
    }

    /// Une liste sans type `[]` mise au type d'éléments `e` (une autre liste
    /// vide) ; toute autre liste reste elle-même.
    pub(super) fn accorder_vide(&mut self, v: Val, e: fir::Element) -> Val {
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
                // `*` (marqué par l'interpréteur) garde ses lignes : neuves si
                // elles l'étaient.
                if let Some(s) = self.sans_type.get(&a.local).copied() {
                    let s = match s {
                        SansType::Vide | SansType::Lignes | SansType::Homogene => s,
                        autre => SansType::neuve(profondeur(ta), autre),
                    };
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

    /// `copie_profonde(v)` d'une liste : une liste neuve à chaque niveau, du
    /// même type ; d'une liste sans type, neuve à chaque niveau (elle naîtrait
    /// typée à une place typée, comme `marquer_copie`).
    pub(super) fn copie_profonde_autonome(&mut self, v: Val) -> Val {
        let t = self.type_de(v.local);
        if let Type::Dict(_) = t {
            return self.copie_profonde_dict(v);
        }
        if !matches!(t, Type::Liste(_)) {
            self.refuser(format!(
                "« copie_profonde » d'une valeur « {} » (seuls les listes et les dictionnaires y sont pris) : {SANS_RUNTIME}.",
                nom_type(t)));
            return self.valeur_morte(Type::Dyn);
        }
        let dst = self.f.local(t);
        self.emettre(Instr::CopieProfondeListe { dst, liste: v.local });
        if let Some(s) = self.sans_type.get(&v.local).copied() {
            let s = if s == SansType::Vide { SansType::Vide } else { SansType::Homogene };
            self.sans_type.insert(dst, s);
        }
        Val::temp(dst)
    }

    /// Sans runtime, `trier(l)` (ou `sort(l)`) : une liste neuve, triée ;
    /// sans type, comme dans l'interpréteur, elle naît typée à une place
    /// typée. Elle garde les lignes d'une liste de listes : typées si `l`
    /// l'est, sinon elles restent sans type.
    pub(super) fn trier_autonome(&mut self, nom: &str, args: &'p [Expr]) -> Result<Val, Erreur> {
        let [l] = args else {
            let n = args.len();
            let s = if n > 1 { "s" } else { "" };
            self.refuser(format!("« {nom} » avec {n} argument{s} : sans runtime, il en faut un seul (la liste)."));
            return Ok(self.valeur_morte(type_liste(TypeElement::Entier)));
        };
        let l = self.expr(l)?;
        let t = self.type_de(l.local);
        if !matches!(t, Type::Liste(_)) {
            self.refuser(format!("« {nom} » d'un « {} » (seule une liste se trie) : {SANS_RUNTIME}.", nom_type(t)));
            return Ok(self.valeur_morte(type_liste(TypeElement::Entier)));
        }
        let dst = self.f.local(t);
        self.emettre(Instr::CopierListe { dst, liste: l.local });
        self.emettre(Instr::TrierListe { liste: dst });
        let p = profondeur(t);
        let s = match self.sans_type.get(&l.local) {
            Some(s) => s.copie(p),
            None if p > 1 => SansType::Lignes,
            None => SansType::Homogene,
        };
        self.sans_type.insert(dst, s);
        Ok(Val::temp(dst))
    }

    /// `dst`, nié si `nier`.
    pub(super) fn nier_si(&mut self, dst: fir::Local, nier: bool) -> Val {
        if !nier {
            return Val::temp(dst);
        }
        let non = self.f.local(Type::Bool);
        self.emettre(Instr::Non { dst: non, src: dst });
        Val::temp(non)
    }

    /// `a + b`, deux listes : comme l'interpréteur, une liste typée
    /// l'emporte (les éléments d'une liste sans type y entrent s'ils sont de
    /// son type ; pour une liste de listes, ses lignes neuves naissent du
    /// type des lignes, comme `binop_entrante`) ; deux listes typées de types
    /// différents, l'erreur « Opération '+' invalide ».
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
                    let message = fari_runtime::messages::listes_incompatibles("+", &annotation(ea), &annotation(eb));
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
        // Une liste de listes typée et une sans type dont les lignes ne sont
        // pas neuves : l'interpréteur refuse ses lignes (sans type).
        let p = profondeur(ta);
        if p > 1 {
            let typee = if sa.is_none() { sb } else { sa };
            if (sa.is_none() || sb.is_none()) && typee.is_some_and(|s| matches!(s, SansType::Exterieure | SansType::Inerte)) {
                let e = self.element_de(a.local).expect("une liste");
                self.refuser(format!(
                    "« + » d'une « {} » et d'une liste de listes sans type dont les lignes ne sont pas neuves (l'interpréteur \
                     refuse ses lignes) : {SANS_RUNTIME}. Écrivez « copie_profonde(…) ».", annotation(e)));
                return self.valeur_morte(ta);
            }
        }
        let dst = self.f.local(ta);
        self.emettre(Instr::ConcatenerListes { dst, a: a.local, b: b.local });
        match (sa, sb) {
            (Some(SansType::Vide), Some(SansType::Vide)) => {
                self.sans_type.insert(dst, SansType::Vide);
            }
            (Some(_), Some(_)) if SansType::lignes_typees(sa, sb) => {
                self.sans_type.insert(dst, SansType::Lignes);
            }
            (Some(x), Some(y)) => {
                let pire = [x, y, SansType::Homogene].into_iter().max_by_key(|s| s.rang()).expect("trois");
                self.sans_type.insert(dst, SansType::neuve(p, pire));
            }
            _ => {}
        }
        Val::temp(dst)
    }

    /// `l.methode(args…)` d'une liste : `ajouter`, `inserer`, `pop`,
    /// `vider`, `trier`, `copier` (et leurs noms anglais) ; `utilise` : la
    /// valeur sert (`ajouter`, `inserer`, `vider` et `trier` ne rendent rien).
    pub(super) fn methode_liste(&mut self, o: Val, methode: &str, args: &'p [Expr], utilise: bool) -> Result<Val, Erreur> {
        let e = self.element_de(o.local).expect("une liste");
        let (nom, permis): (&str, &[usize]) = match methode {
            "ajouter" | "append" => ("ajouter", &[1]),
            "inserer" | "insert" => ("inserer", &[2]),
            "pop" | "depiler" => ("pop", &[0, 1]),
            "vider" | "clear" => ("vider", &[0]),
            "trier" | "sort" => ("trier", &[0]),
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
        // L'élément d'une liste de listes typée (`m.ajouter([3])`) y va à
        // une place du type de ses lignes, comme `argument_entrant`.
        let entrant = match (nom, e) {
            ("ajouter", fir::Element::Liste(_)) => Some(0),
            ("inserer", fir::Element::Liste(_)) => Some(1),
            _ => None,
        }
        .filter(|_| !self.sans_type.contains_key(&o.local));
        let mut valeurs = Vec::with_capacity(args.len());
        for (k, a) in args.iter().enumerate() {
            let v = match (entrant, e) {
                (Some(i), fir::Element::Liste(ligne)) if i == k => {
                    let lieu = Lieu::Variable { nom: self.texte(methode) };
                    let t = type_liste_de(ligne.element());
                    self.expr_place(a, a_l_endroit(t.into(), lieu))?
                }
                _ => self.expr(a)?,
            };
            valeurs.push(v);
        }
        let rien = matches!(nom, "ajouter" | "inserer" | "vider" | "trier");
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
            ("trier", []) => self.emettre(Instr::TrierListe { liste: o.local }),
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
                self.sans_type_de_la_ligne(dst, o.local);
                return Ok(Val::temp(dst));
            }
            ("copier", []) => {
                let dst = self.f.local(Type::Liste(e));
                self.emettre(Instr::CopierListe { dst, liste: o.local });
                self.sans_type_de_la_copie(dst, o.local);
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
        if matches!(e, fir::Element::Liste(_)) && self.sans_type.get(&v.local).is_some_and(|s| *s != SansType::Lignes) {
            // Chaque tour rangerait une ligne sans type dans la variable.
            self.refuser_rangement_sans_type(&super::super::modules::sans_marques(var), e.type_());
            return Ok(());
        }
        let source = self.f.local(t);
        self.emettre(Instr::CopierListe { dst: source, liste: v.local });
        self.parcourir(&[(var, source)], corps)
    }

    /// Un tour par élément des listes `colonnes`, d'une même longueur et que
    /// rien d'autre ne change : chaque variable y reçoit l'élément de la
    /// sienne.
    pub(super) fn parcourir(&mut self, colonnes: &[(&String, fir::Local)], corps: &'p [Stmt]) -> Result<(), Erreur> {
        let n = self.f.local(Type::Entier);
        self.emettre(Instr::LongueurListe { dst: n, liste: colonnes[0].1 });
        let pos = self.constante(Constante::Entier(0), Type::Entier).local;
        let (test, corps_b, suivant, sortie) = (self.f.bloc(), self.f.bloc(), self.f.bloc(), self.f.bloc());
        self.terminer(Fin::Saut(test));
        self.aller(test);
        let encore = self.f.local(Type::Bool);
        self.emettre(Instr::Comparer { dst: encore, op: fir::Cmp::Inferieur, a: pos, b: n });
        self.terminer(Fin::Si { cond: encore, alors: corps_b, sinon: sortie });
        self.aller(corps_b);
        let mut elements = Vec::with_capacity(colonnes.len());
        for (var, source) in colonnes {
            let e = self.element_de(*source).expect("une liste");
            let x = self.f.local(e.type_());
            self.emettre(Instr::ElementListe { dst: x, liste: *source, position: pos });
            if e == fir::Element::Entier {
                self.libres.insert(x, Libre::Parcours(super::super::modules::sans_marques(var)));
            }
            elements.push((x, e));
        }
        self.portees.push(HashMap::new());
        for ((var, _), (x, _)) in colonnes.iter().zip(&elements) {
            self.lier(var, Var { local: *x, typee: None, conteneur: None });
        }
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
        // Après le parcours, les listes et les derniers éléments sont rendus.
        self.aller(sortie);
        for ((_, source), (x, e)) in colonnes.iter().zip(elements) {
            self.emettre(Instr::ListeNeuve { dst: *source, elements: Vec::new() });
            match e {
                fir::Element::Texte => {
                    let vide = self.texte("");
                    self.emettre(Instr::TexteConstant { dst: x, texte: vide });
                }
                fir::Element::Liste(_) => self.emettre(Instr::ListeNeuve { dst: x, elements: Vec::new() }),
                _ => {}
            }
        }
        Ok(())
    }
}
