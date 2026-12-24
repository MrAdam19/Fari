use crate::value::Verrou as _;
use std::sync::Arc;
use std::sync::Mutex;
use indexmap::IndexMap;
use crate::error::{FariError, FariResult};
use crate::value::{Value, FariList, FariDict, FariSet};

pub fn list_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::List(l) = obj {
        match method {
            "ajouter" | "append" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                l.0.verrou().push(v);
                Ok(Value::Null)
            }
            "inserer" | "insert" => {
                let i = args.first().and_then(|v| v.to_int()).unwrap_or(1) - 1;
                let v = args.into_iter().nth(1).unwrap_or(Value::Null);
                let idx = (i.max(0)) as usize;
                let mut list = l.0.verrou();
                if idx >= list.len() { list.push(v); } else { list.insert(idx, v); }
                Ok(Value::Null)
            }
            "retirer" | "remove" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                // Cherché sur une copie (la liste peut se contenir), retiré
                // ensuite si la liste n'a pas changé entre-temps.
                let elements = l.elements();
                if let Some(pos) = position(&elements, &v)? {
                    let mut list = l.0.verrou();
                    if list.len() == elements.len() {
                        list.remove(pos);
                    }
                }
                Ok(Value::Null)
            }
            "pop" | "depiler" => {
                let i = args.first().and_then(|v| v.to_int());
                let mut list = l.0.verrou();
                if list.is_empty() { return Err(FariError::new("pop(): liste vide.")); }
                let idx = match i {
                    Some(n) => {
                        let idx = n - 1;
                        if idx < 0 || idx as usize >= list.len() {
                            return Err(FariError::new(format!(
                                "pop(): indice {} hors limites (liste de {} élément(s)).", n, list.len()
                            )));
                        }
                        idx as usize
                    }
                    None => list.len() - 1,
                };
                Ok(list.remove(idx))
            }
            "trier" | "sort" => {
                // Éléments incomparables : l'erreur de « < », et la liste
                // reste telle quelle.
                let triee = trier_valeurs(l.elements())?;
                *l.0.verrou() = triee;
                Ok(Value::Null)
            }
            "inverser" | "reverse" => { l.0.verrou().reverse(); Ok(Value::Null) }
            "longueur" | "len" => Ok(Value::Int(l.0.verrou().len() as i64)),
            "contient" | "contains" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                Ok(Value::Bool(position(&l.elements(), &v)?.is_some()))
            }
            "vider" | "clear" => { l.0.verrou().clear(); Ok(Value::Null) }
            "copier" | "copy" => {
                Ok(Value::List(FariList(Arc::new(Mutex::new(l.0.verrou().clone())))))
            }
            "index" | "trouver" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                match position(&l.elements(), &v)? {
                    Some(i) => Ok(Value::Int(i as i64 + 1)),
                    None => Ok(Value::Int(-1)),
                }
            }
            "compter" | "count" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                let mut n = 0;
                for x in l.elements() {
                    if x.egal(&v)? { n += 1; }
                }
                Ok(Value::Int(n))
            }
            "etendre" | "extend" => {
                if let Some(Value::List(other)) = args.into_iter().next() {
                    // Verrouille `other` puis relâche avant `l` (sûr même si l.etendre(l)).
                    let add = other.0.verrou().clone();
                    l.0.verrou().extend(add);
                }
                Ok(Value::Null)
            }
            "premier" | "head" => l.0.verrou().first().cloned().ok_or_else(|| FariError::new("premier(): liste vide.")),
            "dernier" | "last" => l.0.verrou().last().cloned().ok_or_else(|| FariError::new("dernier(): liste vide.")),
            "sous_liste" | "slice" => {
                let a = args.first().and_then(|v| v.to_int()).unwrap_or(1) as usize;
                let list = l.0.verrou();
                let b = args.get(1).and_then(|v| v.to_int()).unwrap_or(list.len() as i64) as usize;
                let start = (a.saturating_sub(1)).min(list.len());
                // `.max(start)` : sinon `list[start..end]` panique si `end < start`
                // (ex. `l.sous_liste(8, 3)`), au lieu de renvoyer une liste vide.
                let end = b.min(list.len()).max(start);
                Ok(Value::List(FariList(Arc::new(Mutex::new(list[start..end].to_vec())))))
            }
            "joindre" | "join" => {
                let sep = args.first().map(|v| v.to_display()).unwrap_or_default();
                let s = l.elements().iter().map(|v| v.to_display()).collect::<Vec<_>>().join(&sep);
                Ok(Value::Str(s))
            }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur liste.", method))),
        }
    } else {
        Err(FariError::new("list_method: pas une liste."))
    }
}

/// Position du premier élément égal à `v` (comparaison de `==`).
fn position(elements: &[Value], v: &Value) -> FariResult<Option<usize>> {
    for (i, x) in elements.iter().enumerate() {
        if x.egal(v)? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

/// Tri stable selon « < » (`trier`, `.trier()`). Deux éléments
/// incomparables : l'erreur de « < ». L'ordre des comparaisons est celui de
/// `fari_commun::tri`, le même dans un programme compilé.
pub fn trier_valeurs(v: Vec<Value>) -> FariResult<Vec<Value>> {
    fari_commun::tri::trier(v, &mut |a: &Value, b: &Value| a.compare_lt(b))
}

// ─── Méthodes sur Dict ────────────────────────────────────────────────────────

pub fn dict_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Dict(d) = obj {
        match method {
            "cles" | "keys" => {
                let keys: Vec<Value> = d.0.verrou().keys().cloned().map(Value::Str).collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(keys)))))
            }
            "valeurs" | "values" => {
                let vals: Vec<Value> = d.0.verrou().values().cloned().collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
            }
            "items" | "paires" => {
                let pairs: Vec<Value> = d.0.verrou().iter().map(|(k, v)| {
                    Value::List(FariList(Arc::new(Mutex::new(vec![Value::Str(k.clone()), v.clone()]))))
                }).collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(pairs)))))
            }
            "contient" | "contains" | "a_cle" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(d.0.verrou().contains_key(&k)))
            }
            "retirer" | "supprimer" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(d.0.verrou().shift_remove(&k).unwrap_or(Value::Null))
            }
            "obtenir" | "get" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                let default = args.into_iter().nth(1).unwrap_or(Value::Null);
                Ok(d.0.verrou().get(&k).cloned().unwrap_or(default))
            }
            "mettre_a_jour" | "update" => {
                if let Some(Value::Dict(other)) = args.into_iter().next() {
                    // Copie d'abord : `d.mettre_a_jour(d)` ne reprend pas le verrou.
                    let paires = other.paires();
                    let mut d = d.0.verrou();
                    for (k, v) in paires {
                        d.insert(k, v);
                    }
                }
                Ok(Value::Null)
            }
            "vider" | "clear" => { d.0.verrou().clear(); Ok(Value::Null) }
            "copier" | "copy" => {
                Ok(Value::Dict(FariDict(Arc::new(Mutex::new(d.0.verrou().clone())))))
            }
            "longueur" | "len" => Ok(Value::Int(d.0.verrou().len() as i64)),
            "definir" | "set" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                let v = args.into_iter().nth(1).unwrap_or(Value::Null);
                d.0.verrou().insert(k, v);
                Ok(Value::Null)
            }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur dict.", method))),
        }
    } else {
        Err(FariError::new("dict_method: pas un dict."))
    }
}

// ─── Méthodes sur Str ─────────────────────────────────────────────────────────

/// Méthodes de texte qui sont des fonctions prédéfinies : `t.methode(a, b)`
/// appelle `fonction(t, a, b)`, ou `fonction(a, t, b)` pour les regex, dont
/// le motif vient d'abord (`t.regex_teste(r"\d+")` = `regex_teste(r"\d+", t)`).
const METHODES_FONCTIONS: &[(&str, &str)] = &[
    ("majuscules", "majuscules"), ("minuscules", "minuscules"), ("titre", "titre"),
    ("remplacer", "remplacer"), ("replace", "remplacer"), ("diviser", "diviser"), ("split", "diviser"),
    ("lignes", "lignes"), ("chercher", "chercher"), ("chercher_dernier", "chercher_dernier"),
    ("compter_mots", "compter_mots"), ("compter_caracteres", "compter_caracteres"),
    ("aligner_droite", "aligner_droite"), ("aligner_gauche", "aligner_gauche"),
    ("centrer", "centrer_texte"), ("centrer_texte", "centrer_texte"), ("tronquer", "tronquer"), ("epurer", "epurer"),
    ("sans_accents", "sans_accents"), ("chiffre_cesar", "chiffre_cesar"), ("rot13", "rot13"),
    ("palindrome", "palindrome"), ("anagramme", "anagramme"),
    ("distance_levenshtein", "distance_levenshtein"), ("similarite_texte", "similarite_texte"),
    ("comparer_textes", "comparer_textes"),
    ("encoder_html", "encoder_html"), ("decoder_html", "decoder_html"),
    ("encoder_url", "encoder_url"), ("decoder_url", "decoder_url"),
    ("markdown_vers_html_simple", "markdown_vers_html_simple"),
    ("envelopper", "envelopper_texte"), ("envelopper_texte", "envelopper_texte"), ("envelopper_lignes", "envelopper_lignes"),
    ("indenter", "texte_indenter"), ("dedenter", "texte_dedenter"),
    ("supprimer_prefixe", "supprimer_prefixe"), ("supprimer_suffixe", "supprimer_suffixe"),
    ("est_lettres", "est_lettres"), ("est_chiffres", "est_chiffres"), ("est_alphanumerique", "est_alphanumerique"),
    ("est_espaces", "est_espaces"), ("est_majuscules", "est_majuscules"), ("est_minuscules", "est_minuscules"),
    ("est_ascii", "est_ascii"),
    ("graphemes", "graphemes"), ("largeur_affichage", "largeur_affichage"),
    ("unicode_normaliser", "unicode_normaliser"), ("normaliser", "unicode_normaliser"),
    ("octets", "octets"), ("formater", "formater"),
    ("email_analyser", "email_analyser"),
];

/// Méthodes regex : le motif est le premier argument de la fonction.
const METHODES_REGEX: &[(&str, &str)] = &[
    ("regex_teste", "regex_teste"), ("correspond_motif", "regex_teste"),
    ("regex_chercher", "regex_chercher"), ("regex_trouver_tout", "regex_trouver_tout"),
    ("regex_groupes", "regex_groupes"), ("regex_groupes_tous", "regex_groupes_tous"),
    ("regex_groupes_nommes", "regex_groupes_nommes"),
    ("regex_diviser", "regex_diviser"), ("regex_remplacer", "regex_remplacer"),
];

/// Méthodes propres au texte (voir `str_method`), pour les suggestions.
const METHODES_TEXTE: &[&str] = &[
    "majuscule", "upper", "minuscule", "lower", "capitaliser", "capitalize", "commence_par", "starts_with",
    "finit_par", "ends_with", "contient", "contains", "supprimer_espaces", "strip", "trim",
    "supprimer_espaces_debut", "lstrip", "supprimer_espaces_fin", "rstrip", "longueur", "len",
    "trouver", "find", "index", "compter", "count", "repeter", "repeat", "rembourrer", "pad_left", "zfill",
    "sous_chaine", "substring", "slice", "est_numerique", "is_numeric", "est_vide", "is_empty",
    "inverser", "reverse",
];

/// `Some((fonction, motif_d_abord))` si `t.methode(…)` est une fonction
/// prédéfinie appelée avec le texte.
pub fn fonction_de_methode_texte(methode: &str) -> Option<(&'static str, bool)> {
    METHODES_FONCTIONS.iter().find(|(m, _)| *m == methode).map(|(_, f)| (*f, false))
        .or_else(|| METHODES_REGEX.iter().find(|(m, _)| *m == methode).map(|(_, f)| (*f, true)))
}

pub fn str_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Str(s) = obj {
        match method {
            "majuscule" | "upper" => Ok(Value::Str(s.to_uppercase())),
            "minuscule" | "lower" => Ok(Value::Str(s.to_lowercase())),
            "capitaliser" | "capitalize" => {
                let mut c = s.chars();
                Ok(Value::Str(match c.next() {
                    None => String::new(),
                    Some(f) => f.to_uppercase().to_string() + c.as_str(),
                }))
            }
            "commence_par" | "starts_with" => {
                let p = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(s.starts_with(p.as_str())))
            }
            "finit_par" | "ends_with" => {
                let p = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(s.ends_with(p.as_str())))
            }
            "contient" | "contains" => {
                let p = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(s.contains(p.as_str())))
            }
            "supprimer_espaces" | "strip" | "trim" => Ok(Value::Str(s.trim().to_string())),
            "supprimer_espaces_debut" | "lstrip" => Ok(Value::Str(s.trim_start().to_string())),
            "supprimer_espaces_fin" | "rstrip" => Ok(Value::Str(s.trim_end().to_string())),
            "longueur" | "len" => Ok(Value::Int(s.chars().count() as i64)),
            "trouver" | "find" | "index" => {
                let p = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(match s.find(p.as_str()) {
                    Some(i) => Value::Int(s[..i].chars().count() as i64 + 1),
                    None => Value::Int(-1),
                })
            }
            "compter" | "count" => {
                let p = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Int(s.matches(p.as_str()).count() as i64))
            }
            "repeter" | "repeat" => {
                let n = args.first().and_then(|v| v.to_int()).unwrap_or(1);
                Ok(Value::Str(s.repeat(n.max(0) as usize)))
            }
            "rembourrer" | "pad_left" | "zfill" => {
                let n = args.first().and_then(|v| v.to_int()).unwrap_or(0).max(0) as usize;
                let c = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| " ".to_string());
                let pad_char = c.chars().next().unwrap_or(' ');
                let len = s.chars().count();
                if len >= n { Ok(Value::Str(s)) }
                else { Ok(Value::Str(std::iter::repeat_n(pad_char, n - len).collect::<String>() + &s)) }
            }
            "sous_chaine" | "substring" | "slice" => {
                let chars: Vec<char> = s.chars().collect();
                let a = (args.first().and_then(|v| v.to_int()).unwrap_or(1) - 1).max(0) as usize;
                let b = args.get(1).and_then(|v| v.to_int()).unwrap_or(chars.len() as i64) as usize;
                let start = a.min(chars.len());
                // `.max(start)` : sinon l'indexation panique si `end < start`
                // (ex. `"bonjour".sous_chaine(6, 2)`), au lieu de renvoyer "".
                let end = b.min(chars.len()).max(start);
                Ok(Value::Str(chars[start..end].iter().collect()))
            }
            // Un nombre écrit en chiffres (« 12 », « -3.5 », « 1e3 ») ; pas
            // « inf » ni « NaN », que `parse` accepterait.
            "est_numerique" | "is_numeric" => {
                let t = s.trim();
                Ok(Value::Bool(t.parse::<f64>().is_ok() && !t.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E')))
            }
            "est_vide" | "is_empty" => Ok(Value::Bool(s.trim().is_empty())),
            "inverser" | "reverse" => Ok(Value::Str(s.chars().rev().collect())),
            _ => {
                let e = FariError::new(format!("Méthode '{}' inconnue sur texte.", method));
                let noms = METHODES_TEXTE.iter().chain(METHODES_FONCTIONS.iter().chain(METHODES_REGEX).map(|(m, _)| m));
                Err(match crate::error::suggest(method, noms.copied()) {
                    Some(h) => e.with_hint(h),
                    None => e,
                })
            }
        }
    } else {
        Err(FariError::new("str_method: pas un texte."))
    }
}

// ─── Méthodes sur Set ─────────────────────────────────────────────────────────

pub fn set_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Set(s) = obj {
        match method {
            "ajouter" | "add" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                s.0.verrou().insert(v.to_display(), v);
                Ok(Value::Null)
            }
            "retirer" | "remove" | "supprimer" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                s.0.verrou().shift_remove(&k);
                Ok(Value::Null)
            }
            "contient" | "contains" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(s.0.verrou().contains_key(&k)))
            }
            "longueur" | "len" => Ok(Value::Int(s.0.verrou().len() as i64)),
            "union" => {
                if let Some(Value::Set(other)) = args.into_iter().next() {
                    let mut map = s.0.verrou().clone();
                    for (k, v) in other.0.verrou().iter() { map.insert(k.clone(), v.clone()); }
                    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
                } else { Err(FariError::new("union(): ensemble requis.")) }
            }
            "intersection" => {
                if let Some(Value::Set(other)) = args.into_iter().next() {
                    let ob = other.0.verrou();
                    let map: IndexMap<String, Value> = s.0.verrou().iter()
                        .filter(|(k, _)| ob.contains_key(k.as_str()))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
                } else { Err(FariError::new("intersection(): ensemble requis.")) }
            }
            "difference" => {
                if let Some(Value::Set(other)) = args.into_iter().next() {
                    let ob = other.0.verrou();
                    let map: IndexMap<String, Value> = s.0.verrou().iter()
                        .filter(|(k, _)| !ob.contains_key(k.as_str()))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
                } else { Err(FariError::new("difference(): ensemble requis.")) }
            }
            "liste" | "to_list" => {
                let vals: Vec<Value> = s.0.verrou().values().cloned().collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
            }
            "vider" => { s.0.verrou().clear(); Ok(Value::Null) }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur ensemble.", method))),
        }
    } else { Err(FariError::new("set_method: pas un ensemble.")) }
}

// ─── Méthodes sur Queue ───────────────────────────────────────────────────────

pub fn queue_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Queue(q) = obj {
        match method {
            "enfiler" | "enqueue" | "ajouter" => {
                q.0.verrou().push_back(args.into_iter().next().unwrap_or(Value::Null));
                Ok(Value::Null)
            }
            "defiler" | "dequeue" | "retirer" => {
                q.0.verrou().pop_front().ok_or_else(|| FariError::new("defiler(): file vide."))
            }
            "peek" | "premier" => {
                q.0.verrou().front().cloned().ok_or_else(|| FariError::new("peek(): file vide."))
            }
            "vide" | "est_vide" => Ok(Value::Bool(q.0.verrou().is_empty())),
            "longueur" | "len" => Ok(Value::Int(q.0.verrou().len() as i64)),
            "vider" => { q.0.verrou().clear(); Ok(Value::Null) }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur file.", method))),
        }
    } else { Err(FariError::new("queue_method: pas une file.")) }
}

// ─── Méthodes sur Stack ───────────────────────────────────────────────────────

pub fn stack_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Stack(s) = obj {
        match method {
            "empiler" | "push" | "ajouter" => {
                s.0.verrou().push(args.into_iter().next().unwrap_or(Value::Null));
                Ok(Value::Null)
            }
            "depiler" | "pop" | "retirer" => {
                s.0.verrou().pop().ok_or_else(|| FariError::new("depiler(): pile vide."))
            }
            "peek" | "sommet" => {
                s.0.verrou().last().cloned().ok_or_else(|| FariError::new("peek(): pile vide."))
            }
            "vide" | "est_vide" => Ok(Value::Bool(s.0.verrou().is_empty())),
            "longueur" | "len" => Ok(Value::Int(s.0.verrou().len() as i64)),
            "vider" => { s.0.verrou().clear(); Ok(Value::Null) }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur pile.", method))),
        }
    } else { Err(FariError::new("stack_method: pas une pile.")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn liste(vals: Vec<Value>) -> Value {
        Value::List(FariList(Arc::new(Mutex::new(vals))))
    }

    #[test]
    fn pop_indice_hors_limites_erreur_pas_panic() {
        let l = liste(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
        let r = list_method(l, "pop", vec![Value::Int(10)]);
        assert!(r.is_err(), "un indice hors limites doit renvoyer une erreur Fari, pas paniquer");
    }

    #[test]
    fn pop_indice_valide_retire_le_bon_element() {
        let l = liste(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
        let r = list_method(l, "pop", vec![Value::Int(2)]).expect("indice valide");
        assert!(matches!(r, Value::Int(2)));
    }

    #[test]
    fn sous_liste_bornes_inversees_ne_panique_pas() {
        let l = liste((1..=10).map(Value::Int).collect());
        let r = list_method(l, "sous_liste", vec![Value::Int(8), Value::Int(3)])
            .expect("ne doit pas paniquer");
        let Value::List(res) = r else { panic!("attendu une liste") };
        assert!(res.0.verrou().is_empty(), "bornes inversées → liste vide, pas de panic");
    }

    #[test]
    fn sous_chaine_bornes_inversees_ne_panique_pas() {
        let s = Value::Str("bonjour".to_string());
        let r = str_method(s, "sous_chaine", vec![Value::Int(6), Value::Int(2)])
            .expect("ne doit pas paniquer");
        assert!(matches!(r, Value::Str(ref s) if s.is_empty()));
    }
}
