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
                l.0.lock().unwrap().push(v);
                Ok(Value::Null)
            }
            "inserer" | "insert" => {
                let i = args.first().and_then(|v| v.to_int()).unwrap_or(1) - 1;
                let v = args.into_iter().nth(1).unwrap_or(Value::Null);
                let idx = (i.max(0)) as usize;
                let mut list = l.0.lock().unwrap();
                if idx >= list.len() { list.push(v); } else { list.insert(idx, v); }
                Ok(Value::Null)
            }
            "retirer" | "remove" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                let mut list = l.0.lock().unwrap();
                if let Some(pos) = list.iter().position(|x| x.compare_eq(&v)) {
                    list.remove(pos);
                }
                Ok(Value::Null)
            }
            "pop" | "depiler" => {
                let i = args.first().and_then(|v| v.to_int());
                let mut list = l.0.lock().unwrap();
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
                let mut list = l.0.lock().unwrap();
                list.sort_by(|a, b| match a.compare_lt(b) {
                    Ok(true) => std::cmp::Ordering::Less,
                    _ => match b.compare_lt(a) {
                        Ok(true) => std::cmp::Ordering::Greater,
                        _ => std::cmp::Ordering::Equal,
                    }
                });
                Ok(Value::Null)
            }
            "inverser" | "reverse" => { l.0.lock().unwrap().reverse(); Ok(Value::Null) }
            "longueur" | "len" => Ok(Value::Int(l.0.lock().unwrap().len() as i64)),
            "contient" | "contains" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                Ok(Value::Bool(l.0.lock().unwrap().iter().any(|x| x.compare_eq(&v))))
            }
            "vider" | "clear" => { l.0.lock().unwrap().clear(); Ok(Value::Null) }
            "copier" | "copy" => {
                Ok(Value::List(FariList(Arc::new(Mutex::new(l.0.lock().unwrap().clone())))))
            }
            "index" | "trouver" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                match l.0.lock().unwrap().iter().position(|x| x.compare_eq(&v)) {
                    Some(i) => Ok(Value::Int(i as i64 + 1)),
                    None => Ok(Value::Int(-1)),
                }
            }
            "compter" | "count" => {
                let v = args.into_iter().next().unwrap_or(Value::Null);
                Ok(Value::Int(l.0.lock().unwrap().iter().filter(|x| x.compare_eq(&v)).count() as i64))
            }
            "etendre" | "extend" => {
                if let Some(Value::List(other)) = args.into_iter().next() {
                    // Verrouille `other` puis relâche avant `l` (sûr même si l.etendre(l)).
                    let add = other.0.lock().unwrap().clone();
                    l.0.lock().unwrap().extend(add);
                }
                Ok(Value::Null)
            }
            "premier" | "head" => l.0.lock().unwrap().first().cloned().ok_or_else(|| FariError::new("premier(): liste vide.")),
            "dernier" | "last" => l.0.lock().unwrap().last().cloned().ok_or_else(|| FariError::new("dernier(): liste vide.")),
            "sous_liste" | "slice" => {
                let a = args.first().and_then(|v| v.to_int()).unwrap_or(1) as usize;
                let list = l.0.lock().unwrap();
                let b = args.get(1).and_then(|v| v.to_int()).unwrap_or(list.len() as i64) as usize;
                let start = (a.saturating_sub(1)).min(list.len());
                // `.max(start)` : sinon `list[start..end]` panique si `end < start`
                // (ex. `l.sous_liste(8, 3)`), au lieu de renvoyer une liste vide.
                let end = b.min(list.len()).max(start);
                Ok(Value::List(FariList(Arc::new(Mutex::new(list[start..end].to_vec())))))
            }
            "joindre" | "join" => {
                let sep = args.first().map(|v| v.to_display()).unwrap_or_default();
                let s = l.0.lock().unwrap().iter().map(|v| v.to_display()).collect::<Vec<_>>().join(&sep);
                Ok(Value::Str(s))
            }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur liste.", method))),
        }
    } else {
        Err(FariError::new("list_method: pas une liste."))
    }
}

// ─── Méthodes sur Dict ────────────────────────────────────────────────────────

pub fn dict_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Dict(d) = obj {
        match method {
            "cles" | "keys" => {
                let keys: Vec<Value> = d.0.lock().unwrap().keys().cloned().map(Value::Str).collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(keys)))))
            }
            "valeurs" | "values" => {
                let vals: Vec<Value> = d.0.lock().unwrap().values().cloned().collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
            }
            "items" | "paires" => {
                let pairs: Vec<Value> = d.0.lock().unwrap().iter().map(|(k, v)| {
                    Value::List(FariList(Arc::new(Mutex::new(vec![Value::Str(k.clone()), v.clone()]))))
                }).collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(pairs)))))
            }
            "contient" | "contains" | "a_cle" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(d.0.lock().unwrap().contains_key(&k)))
            }
            "retirer" | "supprimer" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(d.0.lock().unwrap().shift_remove(&k).unwrap_or(Value::Null))
            }
            "obtenir" | "get" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                let default = args.into_iter().nth(1).unwrap_or(Value::Null);
                Ok(d.0.lock().unwrap().get(&k).cloned().unwrap_or(default))
            }
            "mettre_a_jour" | "update" => {
                if let Some(Value::Dict(other)) = args.into_iter().next() {
                    for (k, v) in other.0.lock().unwrap().iter() {
                        d.0.lock().unwrap().insert(k.clone(), v.clone());
                    }
                }
                Ok(Value::Null)
            }
            "vider" | "clear" => { d.0.lock().unwrap().clear(); Ok(Value::Null) }
            "copier" | "copy" => {
                Ok(Value::Dict(FariDict(Arc::new(Mutex::new(d.0.lock().unwrap().clone())))))
            }
            "longueur" | "len" => Ok(Value::Int(d.0.lock().unwrap().len() as i64)),
            "definir" | "set" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                let v = args.into_iter().nth(1).unwrap_or(Value::Null);
                d.0.lock().unwrap().insert(k, v);
                Ok(Value::Null)
            }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur dict.", method))),
        }
    } else {
        Err(FariError::new("dict_method: pas un dict."))
    }
}

// ─── Méthodes sur Str ─────────────────────────────────────────────────────────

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
            "remplacer" | "replace" => {
                let old = args.first().map(|v| v.to_display()).unwrap_or_default();
                let new = args.get(1).map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Str(s.replace(&old, &new)))
            }
            "diviser" | "split" => {
                let sep = args.first().map(|v| v.to_display());
                let parts: Vec<Value> = match sep {
                    None => s.split_whitespace().map(|p| Value::Str(p.to_string())).collect(),
                    Some(ref d) => s.split(d.as_str()).map(|p| Value::Str(p.to_string())).collect(),
                };
                Ok(Value::List(FariList(Arc::new(Mutex::new(parts)))))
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
                let n = args.first().and_then(|v| v.to_int()).unwrap_or(0) as usize;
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
            "est_numerique" | "is_numeric" => Ok(Value::Bool(s.trim().parse::<f64>().is_ok())),
            "est_vide" | "is_empty" => Ok(Value::Bool(s.trim().is_empty())),
            "inverser" | "reverse" => Ok(Value::Str(s.chars().rev().collect())),
            "encoder_url" => Ok(Value::Str(
                s.chars().map(|c| if c.is_alphanumeric() || "-_.~".contains(c) {
                    c.to_string()
                } else {
                    format!("%{:02X}", c as u32)
                }).collect()
            )),
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur texte.", method))),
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
                s.0.lock().unwrap().insert(v.to_display(), v);
                Ok(Value::Null)
            }
            "retirer" | "remove" | "supprimer" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                s.0.lock().unwrap().shift_remove(&k);
                Ok(Value::Null)
            }
            "contient" | "contains" => {
                let k = args.first().map(|v| v.to_display()).unwrap_or_default();
                Ok(Value::Bool(s.0.lock().unwrap().contains_key(&k)))
            }
            "longueur" | "len" => Ok(Value::Int(s.0.lock().unwrap().len() as i64)),
            "union" => {
                if let Some(Value::Set(other)) = args.into_iter().next() {
                    let mut map = s.0.lock().unwrap().clone();
                    for (k, v) in other.0.lock().unwrap().iter() { map.insert(k.clone(), v.clone()); }
                    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
                } else { Err(FariError::new("union(): ensemble requis.")) }
            }
            "intersection" => {
                if let Some(Value::Set(other)) = args.into_iter().next() {
                    let ob = other.0.lock().unwrap();
                    let map: IndexMap<String, Value> = s.0.lock().unwrap().iter()
                        .filter(|(k, _)| ob.contains_key(k.as_str()))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
                } else { Err(FariError::new("intersection(): ensemble requis.")) }
            }
            "difference" => {
                if let Some(Value::Set(other)) = args.into_iter().next() {
                    let ob = other.0.lock().unwrap();
                    let map: IndexMap<String, Value> = s.0.lock().unwrap().iter()
                        .filter(|(k, _)| !ob.contains_key(k.as_str()))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
                } else { Err(FariError::new("difference(): ensemble requis.")) }
            }
            "liste" | "to_list" => {
                let vals: Vec<Value> = s.0.lock().unwrap().values().cloned().collect();
                Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
            }
            "vider" => { s.0.lock().unwrap().clear(); Ok(Value::Null) }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur ensemble.", method))),
        }
    } else { Err(FariError::new("set_method: pas un ensemble.")) }
}

// ─── Méthodes sur Queue ───────────────────────────────────────────────────────

pub fn queue_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Queue(q) = obj {
        match method {
            "enfiler" | "enqueue" | "ajouter" => {
                q.0.lock().unwrap().push_back(args.into_iter().next().unwrap_or(Value::Null));
                Ok(Value::Null)
            }
            "defiler" | "dequeue" | "retirer" => {
                q.0.lock().unwrap().pop_front().ok_or_else(|| FariError::new("defiler(): file vide."))
            }
            "peek" | "premier" => {
                q.0.lock().unwrap().front().cloned().ok_or_else(|| FariError::new("peek(): file vide."))
            }
            "vide" | "est_vide" => Ok(Value::Bool(q.0.lock().unwrap().is_empty())),
            "longueur" | "len" => Ok(Value::Int(q.0.lock().unwrap().len() as i64)),
            "vider" => { q.0.lock().unwrap().clear(); Ok(Value::Null) }
            _ => Err(FariError::new(format!("Méthode '{}' inconnue sur file.", method))),
        }
    } else { Err(FariError::new("queue_method: pas une file.")) }
}

// ─── Méthodes sur Stack ───────────────────────────────────────────────────────

pub fn stack_method(obj: Value, method: &str, args: Vec<Value>) -> FariResult<Value> {
    if let Value::Stack(s) = obj {
        match method {
            "empiler" | "push" | "ajouter" => {
                s.0.lock().unwrap().push(args.into_iter().next().unwrap_or(Value::Null));
                Ok(Value::Null)
            }
            "depiler" | "pop" | "retirer" => {
                s.0.lock().unwrap().pop().ok_or_else(|| FariError::new("depiler(): pile vide."))
            }
            "peek" | "sommet" => {
                s.0.lock().unwrap().last().cloned().ok_or_else(|| FariError::new("peek(): pile vide."))
            }
            "vide" | "est_vide" => Ok(Value::Bool(s.0.lock().unwrap().is_empty())),
            "longueur" | "len" => Ok(Value::Int(s.0.lock().unwrap().len() as i64)),
            "vider" => { s.0.lock().unwrap().clear(); Ok(Value::Null) }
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
        assert!(res.0.lock().unwrap().is_empty(), "bornes inversées → liste vide, pas de panic");
    }

    #[test]
    fn sous_chaine_bornes_inversees_ne_panique_pas() {
        let s = Value::Str("bonjour".to_string());
        let r = str_method(s, "sous_chaine", vec![Value::Int(6), Value::Int(2)])
            .expect("ne doit pas paniquer");
        assert!(matches!(r, Value::Str(ref s) if s.is_empty()));
    }
}
