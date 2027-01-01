//! Dictionnaires typés sans runtime (niveau 4) : `dict[texte, V]`, V étant
//! `entier`, `reel`, `bool`, `texte` ou une liste typée.
//!
//! Comme pour les listes (voir `listes`), un dictionnaire du niveau 4 est
//! toujours un dictionnaire typé de l'interpréteur : né à un endroit annoté
//! `dict[texte, V]`, ou fait d'un tel dictionnaire (`copier()`,
//! `copie_profonde`). Un dictionnaire écrit ailleurs (`dist({"a": 1})`,
//! `d = {"a": 1}`) est sans type dans l'interpréteur : il n'est permis que
//! là où il sert sur-le-champ.
//!
//! Une clé qui n'est pas un texte est lue mise en texte (`d[1]` lit la clé
//! « 1 »), comme dans l'interpréteur ; écrite, il la refuse, avec un
//! message qui montre la clé : le refus est fait à la compilation. L'erreur
//! d'une clé absente (`d[k]`) est la sienne, à l'exécution.
//!
//! Un parcours prend les clés (et les valeurs) au départ : le corps peut
//! changer le dictionnaire.

use super::listes::{type_de as type_de_liste, type_liste_de, SansType};
use super::*;
use fari_commun::types_liste::TypeDict;
use std::borrow::Cow;

/// Type IR d'un dictionnaire typé.
pub(super) fn type_de(t: TypeDict) -> Type {
    match type_de_liste(t.valeurs()) {
        Type::Liste(e) => Type::Dict(e),
        autre => autre,
    }
}

/// Annotation d'un dictionnaire aux valeurs `e` (`dict[texte, entier]`…).
pub(super) fn annotation(e: fir::Element) -> Cow<'static, str> {
    TypeDict::nouveau(type_liste_de(e)).annotation()
}

/// `d.items()` et son nom français.
pub(super) fn est_paires(methode: &str) -> bool {
    matches!(methode, "items" | "paires")
}

impl<'s, 'a, 'p> Corps<'s, 'a, 'p> {
    /// Type des valeurs du dictionnaire `d`.
    fn valeur_du_dict(&self, d: fir::Local) -> fir::Element {
        match self.type_de(d) {
            Type::Dict(e) => e,
            autre => unreachable!("un dictionnaire, pas {autre:?}"),
        }
    }

    /// Une valeur à un endroit annoté `dict[texte, V]` : un dictionnaire de
    /// ce type dans l'interpréteur ; sinon l'erreur est sûre (refusée : son
    /// message montre la valeur).
    pub(super) fn convertir_dict(&mut self, v: Val, t: TypeDict) -> Val {
        let attendu = type_de(t);
        let source = self.type_de(v.local);
        if self.sans_type.contains_key(&v.local) {
            let quoi = if matches!(source, Type::Dict(_)) { "un dictionnaire sans type" } else { "une liste sans type d'éléments" };
            self.refuser(format!("{quoi} là où « {} » est attendu : {SANS_RUNTIME}.", t.annotation()));
            return self.valeur_morte(attendu);
        }
        if source == attendu {
            return v;
        }
        let article = if matches!(source, Type::Liste(_)) { "une" } else { "un" };
        self.refuser(format!("{article} « {} » là où « {} » est attendu : {SANS_RUNTIME}.", nom_type(source), t.annotation()));
        self.valeur_morte(attendu)
    }

    /// Sans runtime, valeur d'une expression à un endroit annoté `t`
    /// (`contexte`, à `lieu`) : un dictionnaire qu'elle crée y naît typé,
    /// comme `eval_attendu` dans l'interpréteur.
    pub(super) fn expr_dict_autonome(&mut self, e: &'p Expr, t: TypeDict, contexte: fir::ContexteListe, lieu: Lieu) -> Result<Val, Erreur> {
        match e {
            Expr::Ternary { cond, then_val, else_val } => self.ternaire(cond, then_val, else_val, Branches::Liste(contexte)),
            Expr::Dict(paires) => self.dict_type(paires, t, lieu),
            Expr::MethodCall { method, .. } if crate::listes_typees::methode_copie(method) => {
                let v = self.expr(e)?;
                Ok(self.naitre_dict(v, t))
            }
            Expr::Call { .. } if matches!(self.creatrice(e), Creatrice::Oui { .. }) => {
                let v = self.expr(e)?;
                Ok(self.naitre_dict(v, t))
            }
            _ => self.expr(e),
        }
    }

    /// `{cle: valeur, …}` à un endroit annoté `t` : les clés et les valeurs
    /// dans l'ordre, chaque valeur à une place du type des valeurs (une
    /// liste écrite y naît typée).
    fn dict_type(&mut self, paires: &'p [(Expr, Expr)], t: TypeDict, lieu: Lieu) -> Result<Val, Erreur> {
        let valeur = type_de(t);
        let Type::Dict(e) = valeur else { unreachable!("un type de dictionnaire") };
        let mut locaux = Vec::with_capacity(paires.len());
        let mut permis = true;
        for (k, v) in paires {
            let k = self.expr(k)?;
            let v = self.valeur_a_sa_place(v, e, lieu)?;
            permis &= self.cle_ecrite(k, e) && self.valeur_permise(v, e);
            locaux.push((k.local, v.local));
        }
        if !permis {
            return Ok(self.valeur_morte(valeur));
        }
        let dst = self.f.local(valeur);
        self.emettre(Instr::DictNeuf { dst, paires: locaux });
        Ok(Val::temp(dst))
    }

    /// Valeur d'une expression qui entre dans un dictionnaire typé aux
    /// valeurs `e` : une liste qu'elle crée y naît du type des valeurs.
    fn valeur_a_sa_place(&mut self, v: &'p Expr, e: fir::Element, lieu: Lieu) -> Result<Val, Erreur> {
        match e {
            fir::Element::Liste(ligne) => self.expr_place(v, a_l_endroit(type_liste_de(ligne.element()).into(), lieu)),
            _ => self.expr(v),
        }
    }

    /// Une clé écrite dans un dictionnaire typé aux valeurs `e` est-elle un
    /// texte ? Sinon, l'interpréteur la refuse (son message montre la clé).
    fn cle_ecrite(&mut self, k: Val, e: fir::Element) -> bool {
        let t = self.type_de(k.local);
        if t != Type::Texte {
            self.refuser(format!(
                "une clé « {} » dans un « {} » (l'interpréteur la refuse : les clés sont des textes) : {SANS_RUNTIME}. \
                 Écrivez « texte(k) ».", nom_type(t), annotation(e)));
        }
        t == Type::Texte
    }

    /// La valeur `v` peut-elle entrer dans un dictionnaire typé aux valeurs
    /// `e` ? Sinon, l'interpréteur la refuse (son message la montre).
    fn valeur_permise(&mut self, v: Val, e: fir::Element) -> bool {
        let t = self.type_de(v.local);
        if self.sans_type.contains_key(&v.local) {
            self.refuser(format!(
                "une valeur sans type (écrite hors d'un endroit annoté, ou prise dans un conteneur sans type) dans un « {} » \
                 (l'interpréteur la refuse) : {SANS_RUNTIME}.", annotation(e)));
            return false;
        }
        if t != e.type_() {
            let article = if matches!(t, Type::Liste(_)) { "une" } else { "un" };
            self.refuser(format!(
                "{article} « {} » parmi les valeurs d'un « {} » (l'interpréteur refuse cette valeur) : {SANS_RUNTIME}.",
                nom_type(t), annotation(e)));
        }
        t == e.type_()
    }

    /// Le dictionnaire neuf `v` naît du type `t` : sans type, il le devient
    /// si ses valeurs sont de son type et, pour des listes, neuves
    /// (l'interpréteur refuserait sinon la première) ; typé, il reste tel
    /// quel.
    fn naitre_dict(&mut self, v: Val, t: TypeDict) -> Val {
        let attendu = type_de(t);
        let source = self.type_de(v.local);
        if !matches!(source, Type::Dict(_)) {
            return v;
        }
        match self.sans_type.remove(&v.local) {
            None => v,
            Some(SansType::Vide) if source != attendu => {
                let dst = self.f.local(attendu);
                self.emettre(Instr::DictNeuf { dst, paires: Vec::new() });
                Val::temp(dst)
            }
            Some(SansType::Vide | SansType::Homogene | SansType::Lignes) if source == attendu => v,
            Some(SansType::Vide | SansType::Homogene | SansType::Lignes) => {
                self.refuser(format!(
                    "un dictionnaire de valeurs « {} » là où « {} » est attendu (l'interpréteur refuse ses valeurs) : \
                     {SANS_RUNTIME}.", nom_type(self.valeur_du_dict(v.local).type_()), t.annotation()));
                self.valeur_morte(attendu)
            }
            Some(SansType::Exterieure | SansType::Inerte) => {
                self.refuser(format!(
                    "un dictionnaire dont les listes sont sans type là où « {} » est attendu (l'interpréteur les refuse) : \
                     {SANS_RUNTIME}. Écrivez « copie_profonde(…) ».", t.annotation()));
                self.valeur_morte(attendu)
            }
        }
    }

    /// `{cle: valeur, …}` hors d'un endroit annoté : un dictionnaire sans
    /// type. Ses clés sont mises en texte à mesure, comme dans
    /// l'interpréteur ; ses valeurs doivent être d'un même type.
    pub(super) fn dict_litteral(&mut self, paires: &'p [(Expr, Expr)]) -> Result<Val, Erreur> {
        let mut cles = Vec::with_capacity(paires.len());
        let mut valeurs = Vec::with_capacity(paires.len());
        for (k, v) in paires {
            let k = self.expr(k)?;
            cles.push(self.cle_lue(k).local);
            valeurs.push(self.expr(v)?);
        }
        let Some((e, valeurs, pire)) = self.accorder_elements(
            valeurs, "un dictionnaire", "Un dictionnaire typé (« dict[texte, entier] »…) n'a qu'un type de valeurs.")
        else {
            return Ok(self.valeur_morte(Type::Dict(fir::Element::Entier)));
        };
        let t = Type::Dict(e);
        let dst = self.f.local(t);
        self.emettre(Instr::DictNeuf { dst, paires: cles.into_iter().zip(valeurs).collect() });
        let s = if paires.is_empty() { SansType::Vide } else { SansType::neuve(listes::profondeur(t), pire) };
        self.sans_type.insert(dst, s);
        Ok(Val::temp(dst))
    }

    /// Une clé lue (`d[k]`, `k in d`, `d.obtenir(k, …)`, `d.retirer(k)`) :
    /// mise en texte, comme `dist` l'écrit.
    fn cle_lue(&mut self, k: Val) -> Val {
        if self.type_de(k.local) == Type::Dyn {
            self.refuser(format!("une clé sans type : {SANS_RUNTIME}."));
            return self.valeur_morte(Type::Texte);
        }
        self.vers_texte(k)
    }

    /// Une valeur `dst` lue dans le dictionnaire `d`.
    fn valeur_lue(&mut self, dst: fir::Local, d: fir::Local) -> Val {
        if self.type_de(dst) == Type::Entier {
            self.libres.insert(dst, Libre::Valeur);
        }
        self.sans_type_de_la_ligne(dst, d);
        Val::temp(dst)
    }

    /// `d[k]` : la valeur ; absente, l'erreur de l'interpréteur.
    pub(super) fn index_dict(&mut self, o: Val, index: &'p Expr) -> Result<Val, Erreur> {
        let k = self.expr(index)?;
        let k = self.cle_lue(k);
        let dst = self.f.local(self.valeur_du_dict(o.local).type_());
        let echec = self.echec();
        self.emettre(Instr::LireDict { dst, dict: o.local, cle: k.local, echec });
        Ok(self.valeur_lue(dst, o.local))
    }

    /// Un dictionnaire sans type peut-il être changé par `quoi` ? Non : il
    /// accepterait n'importe quelle valeur.
    fn dict_modifiable(&mut self, d: fir::Local, quoi: &str) -> bool {
        let permis = !self.sans_type.contains_key(&d);
        if !permis {
            self.refuser(format!(
                "« {quoi} » d'un dictionnaire sans type : {SANS_RUNTIME}. Rangez-le d'abord dans une variable annotée \
                 (« quet d: dict[texte, entier] <- … »)."));
        }
        permis
    }

    /// `d[k] <- v` et `d.definir(k, v)` (déjà évalués) : la clé garde sa
    /// place si elle y est, sinon elle est ajoutée à la fin.
    pub(super) fn ecrire_dict(&mut self, o: Val, k: Val, v: Val, quoi: &str) {
        if !self.dict_modifiable(o.local, quoi) {
            return;
        }
        let e = self.valeur_du_dict(o.local);
        // Une liste neuve (marquée par l'interpréteur) naît du type des
        // valeurs, une fois le dictionnaire connu.
        let v = match e {
            fir::Element::Liste(ligne) if self.sans_type.contains_key(&v.local) => {
                self.naitre_autonome(v, type_liste_de(ligne.element()))
            }
            _ => v,
        };
        if self.cle_ecrite(k, e) && self.valeur_permise(v, e) {
            self.emettre(Instr::PoserDict { dict: o.local, cle: k.local, valeur: v.local });
        }
    }

    /// Sans runtime, `a op b` avec un dictionnaire : `=`, `!=` ; `in`,
    /// `non in` ; `+` avec un texte (le dictionnaire écrit comme `dist`
    /// l'écrit). Le reste est refusé.
    pub(super) fn binop_dict(&mut self, op: &BinOp, a: Val, b: Val) -> Val {
        let (ta, tb) = (self.type_de(a.local), self.type_de(b.local));
        let (da, db) = (matches!(ta, Type::Dict(_)), matches!(tb, Type::Dict(_)));
        match op {
            BinOp::Add if ta == Type::Texte || tb == Type::Texte => {
                let (x, y) = (self.vers_texte(a), self.vers_texte(b));
                let dst = self.f.local(Type::Texte);
                self.emettre(Instr::Concatener { dst, a: x.local, b: y.local });
                Val::temp(dst)
            }
            BinOp::Eq | BinOp::Ne if da && db => {
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::DictsEgaux { dst, a: a.local, b: b.local });
                self.nier_si(dst, *op == BinOp::Ne)
            }
            // Un dictionnaire et une autre valeur ne sont jamais égaux.
            BinOp::Eq | BinOp::Ne if ta != Type::Dyn && tb != Type::Dyn => {
                self.constante(Constante::Bool(*op == BinOp::Ne), Type::Bool)
            }
            BinOp::In | BinOp::NotIn if db => {
                let k = self.cle_lue(a);
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ContientDict { dst, dict: b.local, cle: k.local });
                self.nier_si(dst, *op == BinOp::NotIn)
            }
            // Sans runtime, une liste ne contient pas de dictionnaire.
            BinOp::In | BinOp::NotIn if matches!(tb, Type::Liste(_)) => {
                self.constante(Constante::Bool(*op == BinOp::NotIn), Type::Bool)
            }
            BinOp::In | BinOp::NotIn if tb == Type::Texte => {
                // Comme l'interpréteur : le dictionnaire mis en texte, cherché.
                let motif = self.vers_texte(a);
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ContientTexte { dst, texte: b.local, motif: motif.local });
                self.nier_si(dst, *op == BinOp::NotIn)
            }
            BinOp::In | BinOp::NotIn => {
                self.refuser(format!("« in » dans un « {} » (ce n'est pas une collection) : {SANS_RUNTIME}.", nom_type(tb)));
                self.valeur_morte(Type::Bool)
            }
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                self.refuser(format!("comparer (<, >) un dictionnaire : {SANS_RUNTIME}."));
                self.valeur_morte(Type::Bool)
            }
            _ => {
                let (d, autre) = if da { (ta, tb) } else { (tb, ta) };
                let indice = if da && db { " Écrivez « a.mettre_a_jour(b) »." } else { "" };
                self.refuser(format!(
                    "ce calcul avec un dictionnaire et une valeur « {} » : {SANS_RUNTIME}.{indice}", nom_type(autre)));
                self.valeur_morte(d)
            }
        }
    }

    /// `copie_profonde(d)` : un dictionnaire neuf, ses listes aussi, du même
    /// type (sans type si `d` l'est, comme pour une liste).
    pub(super) fn copie_profonde_dict(&mut self, v: Val) -> Val {
        let dst = self.f.local(self.type_de(v.local));
        self.emettre(Instr::CopieProfondeDict { dst, dict: v.local });
        if let Some(s) = self.sans_type.get(&v.local).copied() {
            self.sans_type.insert(dst, if s == SansType::Vide { SansType::Vide } else { SansType::Homogene });
        }
        Val::temp(dst)
    }

    /// `longueur(d)` et `d.longueur()` : un entier sans type.
    pub(super) fn longueur_dict(&mut self, d: Val, nom: &str) -> Val {
        let dst = self.f.local(Type::Entier);
        self.emettre(Instr::LongueurDict { dst, dict: d.local });
        self.libre(dst, nom)
    }

    /// `d.methode(args…)` d'un dictionnaire ; `utilise` : la valeur sert
    /// (`definir`, `mettre_a_jour` et `vider` ne rendent rien, `retirer`
    /// rend la valeur, ou nul).
    pub(super) fn methode_dict(&mut self, o: Val, methode: &str, args: &'p [Expr], utilise: bool) -> Result<Val, Erreur> {
        let e = self.valeur_du_dict(o.local);
        let (nom, permis): (&str, &[usize]) = match methode {
            "clefs" | "cles" | "keys" => ("clefs", &[0]),
            "valeurs" | "values" => ("valeurs", &[0]),
            "contient" | "contains" | "a_clef" | "a_cle" => ("contient", &[1]),
            "obtenir" | "get" => ("obtenir", &[1, 2]),
            "retirer" | "supprimer" => ("retirer", &[1]),
            "definir" | "set" => ("definir", &[2]),
            "mettre_a_jour" | "update" => ("mettre_a_jour", &[1]),
            "vider" | "clear" => ("vider", &[0]),
            "copier" | "copy" => ("copier", &[0]),
            "longueur" | "len" => ("longueur", &[0]),
            _ if est_paires(methode) => {
                self.refuser(format!(
                    "« {methode} » d'un dictionnaire hors d'un parcours à deux variables (des paires qui mêlent textes et \
                     valeurs) : {SANS_RUNTIME}. Écrivez « por cadhuna k, v in d »."));
                return Ok(self.valeur_morte(Type::Dyn));
            }
            _ => {
                self.refuser(format!("la méthode « {methode} » d'un dictionnaire : {SANS_RUNTIME}."));
                return Ok(self.valeur_morte(Type::Dyn));
            }
        };
        if !permis.contains(&args.len()) {
            let n = args.len();
            let il_faut = match (nom, permis) {
                (_, [0]) => "il n'en faut aucun",
                (_, [1]) if nom == "mettre_a_jour" => "il en faut un seul (un dictionnaire)",
                (_, [1]) => "il en faut un seul (la clé)",
                (_, [2]) => "il en faut deux (la clé, puis la valeur)",
                _ => "il en faut deux (la clé, puis la valeur par défaut)",
            };
            let s = if n > 1 { "s" } else { "" };
            self.refuser(format!("« {methode} » avec {n} argument{s} : sans runtime, {il_faut}."));
            return Ok(self.valeur_morte(Type::Dyn));
        }
        if utilise && matches!(nom, "definir" | "mettre_a_jour" | "vider") {
            self.refuser(format!("la valeur de « {methode} », qui ne rend rien (nul) : {SANS_RUNTIME}."));
        }
        if utilise && nom == "retirer" {
            self.refuser(format!(
                "la valeur de « {methode} » (nul si la clé est absente) : {SANS_RUNTIME}. Lisez-la d'abord (« d[k] »)."));
        }
        let lieu = Lieu::Variable { nom: self.texte(methode) };
        match (nom, args) {
            ("clefs", []) => {
                let dst = self.f.local(Type::Liste(fir::Element::Texte));
                self.emettre(Instr::ClesDict { dst, dict: o.local });
                self.sans_type.insert(dst, SansType::Homogene);
                Ok(Val::temp(dst))
            }
            ("valeurs", []) => {
                let dst = self.f.local(Type::Liste(e));
                self.emettre(Instr::ValeursDict { dst, dict: o.local });
                // Une liste neuve ; ses lignes sont celles du dictionnaire.
                let s = match (e, self.sans_type.get(&o.local)) {
                    (_, Some(SansType::Vide)) => SansType::Vide,
                    (fir::Element::Liste(_), None) => SansType::Lignes,
                    (fir::Element::Liste(_), Some(_)) => SansType::Exterieure,
                    _ => SansType::Homogene,
                };
                self.sans_type.insert(dst, s);
                Ok(Val::temp(dst))
            }
            ("contient", [k]) => {
                let k = self.expr(k)?;
                let k = self.cle_lue(k);
                let dst = self.f.local(Type::Bool);
                self.emettre(Instr::ContientDict { dst, dict: o.local, cle: k.local });
                Ok(Val::temp(dst))
            }
            ("obtenir", [k, defaut]) => self.obtenir_dict(o, methode, k, defaut),
            ("obtenir", _) => {
                self.refuser(format!(
                    "« {methode} » sans valeur par défaut (nul si la clé est absente) : {SANS_RUNTIME}. Écrivez \
                     « d.{methode}(k, défaut) »."));
                Ok(self.valeur_morte(e.type_()))
            }
            ("retirer", [k]) => {
                let k = self.expr(k)?;
                let k = self.cle_lue(k);
                if self.dict_modifiable(o.local, methode) {
                    self.emettre(Instr::RetirerDict { dict: o.local, cle: k.local });
                }
                Ok(self.valeur_morte(Type::Bool))
            }
            ("definir", [k, v]) => {
                let k = self.expr(k)?;
                let v = self.valeur_a_sa_place(v, e, lieu)?;
                self.ecrire_dict(o, k, v, methode);
                Ok(self.valeur_morte(Type::Bool))
            }
            ("mettre_a_jour", [autre]) => {
                let t = TypeDict::nouveau(type_liste_de(e));
                let v = self.expr_place(autre, a_l_endroit(t.into(), lieu))?;
                if !self.dict_modifiable(o.local, methode) {
                    return Ok(self.valeur_morte(Type::Bool));
                }
                let tv = self.type_de(v.local);
                if tv != Type::Dict(e) || self.sans_type.contains_key(&v.local) {
                    self.refuser(format!(
                        "« {methode} » d'un « {} » avec {} « {} » : {SANS_RUNTIME}. Il faut un dictionnaire du même type.",
                        annotation(e), if matches!(tv, Type::Liste(_)) { "une" } else { "un" }, nom_type(tv)));
                } else {
                    self.emettre(Instr::MettreAJourDict { dict: o.local, autre: v.local });
                }
                Ok(self.valeur_morte(Type::Bool))
            }
            ("vider", []) => {
                if self.dict_modifiable(o.local, methode) {
                    self.emettre(Instr::ViderDict { dict: o.local });
                }
                Ok(self.valeur_morte(Type::Bool))
            }
            ("copier", []) => {
                let dst = self.f.local(Type::Dict(e));
                self.emettre(Instr::CopierDict { dst, dict: o.local });
                self.sans_type_de_la_copie(dst, o.local);
                Ok(Val::temp(dst))
            }
            ("longueur", []) => Ok(self.longueur_dict(o, methode)),
            _ => unreachable!("arité vérifiée"),
        }
    }

    /// `d.obtenir(k, defaut)` : la valeur, ou `defaut`, qui doit être du même
    /// type (le résultat n'en a qu'un) ; une liste écrite là est sans type,
    /// et le résultat aussi, comme dans l'interpréteur.
    fn obtenir_dict(&mut self, o: Val, methode: &str, k: &'p Expr, defaut: &'p Expr) -> Result<Val, Erreur> {
        let e = self.valeur_du_dict(o.local);
        let k = self.expr(k)?;
        let v = self.expr(defaut)?;
        // La clé est mise en texte après le calcul du défaut, qui peut la
        // changer (`d.obtenir(l, l.pop())`), comme dans l'interpréteur.
        let k = self.cle_lue(k);
        let v = match e {
            fir::Element::Liste(ligne) => self.accorder_vide(v, ligne.element()),
            _ => v,
        };
        let t = self.type_de(v.local);
        if t != e.type_() {
            self.refuser(format!(
                "« {methode} » d'un « {} » avec un défaut « {} » (le résultat serait de l'un ou l'autre type) : {SANS_RUNTIME}.",
                annotation(e), nom_type(t)));
            return Ok(self.valeur_morte(e.type_()));
        }
        let dst = self.f.local(t);
        self.emettre(Instr::ObtenirDict { dst, dict: o.local, cle: k.local, defaut: v.local });
        let lue = self.valeur_lue(dst, o.local);
        if let Some(s) = SansType::reunir(self.sans_type.get(&dst).copied(), self.sans_type.get(&v.local).copied()) {
            self.sans_type.insert(dst, s);
        }
        Ok(lue)
    }

    /// `por cadhuna k in d`, ou `por cadhuna k, v in d` (et `in d.items()`) :
    /// les clés et les valeurs prises au départ.
    pub(super) fn por_cadhuna_dict(&mut self, vars: &[String], d: Val, corps: &'p [Stmt]) -> Result<(), Erreur> {
        if vars.len() > 2 {
            self.refuser(format!("« por cadhuna » à plus de deux variables sur un dictionnaire : {SANS_RUNTIME}."));
            return Ok(());
        }
        let e = self.valeur_du_dict(d.local);
        if let (Some(v), fir::Element::Liste(_), true) = (vars.get(1), e, self.sans_type.contains_key(&d.local)) {
            // Chaque tour rangerait une liste sans type dans la variable.
            self.refuser_rangement_sans_type(&super::super::modules::sans_marques(v), e.type_());
            return Ok(());
        }
        let cles = self.f.local(Type::Liste(fir::Element::Texte));
        self.emettre(Instr::ClesDict { dst: cles, dict: d.local });
        let mut colonnes = vec![(&vars[0], cles)];
        if let Some(v) = vars.get(1) {
            let valeurs = self.f.local(Type::Liste(e));
            self.emettre(Instr::ValeursDict { dst: valeurs, dict: d.local });
            colonnes.push((v, valeurs));
        }
        self.parcourir(&colonnes, corps)
    }
}
