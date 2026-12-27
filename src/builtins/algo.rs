use crate::value::Verrou as _;
use std::sync::Arc;
use std::sync::Mutex;
use std::collections::{VecDeque, BinaryHeap};
use std::cmp::Reverse;
use indexmap::IndexMap;

use crate::hasard;
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{Value, FariList, FariDict, FariSet};
use fari_runtime::messages::OuElement;

fn int_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<i64> {
    args.get(i).and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at(format!("{}(): entier requis.", fname), line))
}

// ─── Collections ──────────────────────────────────────────────────────────────

pub fn intervalle(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (start, end, step) = match args.len() {
        1 => (0, int_arg(&args, 0, "intervalle", line)?, 1),
        2 => (int_arg(&args, 0, "intervalle", line)?, int_arg(&args, 1, "intervalle", line)?, 1),
        _ => (int_arg(&args, 0, "intervalle", line)?, int_arg(&args, 1, "intervalle", line)?, int_arg(&args, 2, "intervalle", line)?),
    };
    if step == 0 { return Err(FariError::at("intervalle(): pas ne peut pas être zéro.", line)); }
    let mut result = Vec::new();
    let mut i = start;
    loop {
        if step > 0 && i >= end { break; }
        if step < 0 && i <= end { break; }
        result.push(Value::Int(i));
        i += step;
    }
    Ok(Value::List(FariList::nouvelle(result)))
}

pub fn trier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("trier(): argument requis.", line))?;
    if let Value::List(l) = v {
        // Éléments incomparables : l'erreur de « < » (voir `trier_valeurs`).
        let items = super::methods::trier_valeurs(l.elements()).map_err(|e| e.with_line(line))?;
        Ok(Value::List(FariList::nouvelle(items)))
    } else { Err(FariError::at("trier(): liste requise.", line)) }
}

pub fn trier_par(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("trier_par(): liste requise.", line)) };
    let func = match args.get(1) { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("trier_par(): fonction requise.", line)) };
    let mut keyed: Vec<(Value, Value)> = Vec::new();
    for item in list {
        let key = interp.call_user_func(&func, vec![item.clone()], line)?;
        keyed.push((key, item));
    }
    // Clés incomparables : l'erreur de « < », comme `trier`.
    let keyed = fari_commun::tri::trier(keyed, &mut |(ka, _): &(Value, Value), (kb, _): &(Value, Value)| ka.compare_lt(kb))
        .map_err(|e| e.with_line(line))?;
    let reverse = args.get(2).map(|v| v.is_truthy()).unwrap_or(false);
    let mut result: Vec<Value> = keyed.into_iter().map(|(_, v)| v).collect();
    if reverse { result.reverse(); }
    Ok(Value::List(FariList::nouvelle(result)))
}

pub fn trier_nombres(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("trier_nombres(): argument requis.", line))?;
    if let Value::List(l) = v {
        let mut items: Vec<f64> = l.0.verrou().iter().filter_map(|v| v.to_number()).collect();
        items.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Ok(Value::List(FariList::nouvelle(items.into_iter().map(|n| {
            if n.fract() == 0.0 { Value::Int(n as i64) } else { Value::Float(n) }
        }).collect())))
    } else { Err(FariError::at("trier_nombres(): liste requise.", line)) }
}

pub fn inverser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.into_iter().next().ok_or_else(|| FariError::at("inverser(): argument requis.", line))? {
        Value::List(l) => { let mut items = l.0.verrou().clone(); items.reverse(); Ok(Value::List(FariList::nouvelle(items))) }
        Value::Str(s) => Ok(Value::Str(s.chars().rev().collect())),
        _ => Err(FariError::at("inverser(): liste ou texte requis.", line)),
    }
}

pub fn aplatir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("aplatir(): argument requis.", line))?;
    if let Value::List(l) = v {
        let mut result = Vec::new();
        fn flatten(v: &Value, result: &mut Vec<Value>) {
            match v { Value::List(l) => { for item in l.0.verrou().iter() { flatten(item, result); } } other => result.push(other.clone()) }
        }
        for item in l.0.verrou().iter() { flatten(item, &mut result); }
        Ok(Value::List(FariList::nouvelle(result)))
    } else { Err(FariError::at("aplatir(): liste requise.", line)) }
}

pub fn unique(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("unique(): argument requis.", line))?;
    if let Value::List(l) = v {
        let mut seen = IndexMap::new();
        for item in l.elements().iter() { seen.entry(item.to_display()).or_insert_with(|| item.clone()); }
        Ok(Value::List(FariList::nouvelle(seen.into_values().collect())))
    } else { Err(FariError::at("unique(): liste requise.", line)) }
}

pub fn enumerer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let start = args.get(1).and_then(|v| v.to_int()).unwrap_or(1);
    match args.into_iter().next().ok_or_else(|| FariError::at("enumerer(): argument requis.", line))? {
        Value::List(l) => {
            let result: Vec<Value> = l.0.verrou().iter().enumerate()
                .map(|(i, v)| Value::List(FariList::nouvelle(vec![Value::Int(i as i64 + start), v.clone()])))
                .collect();
            Ok(Value::List(FariList::nouvelle(result)))
        }
        _ => Err(FariError::at("enumerer(): liste requise.", line)),
    }
}

pub fn zip_listes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("zip(): listes requises.", line)) };
    let b = match args.get(1) { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("zip(): listes requises.", line)) };
    let result: Vec<Value> = a.into_iter().zip(b).map(|(x, y)| Value::List(FariList::nouvelle(vec![x, y]))).collect();
    Ok(Value::List(FariList::nouvelle(result)))
}

pub fn filtrer(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("filtrer(): liste requise.", line)) };
    let func = match args.get(1) { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("filtrer(): fonction requise.", line)) };
    let mut result = Vec::new();
    for item in list { if interp.call_user_func(&func, vec![item.clone()], line)?.is_truthy() { result.push(item); } }
    Ok(Value::List(FariList::nouvelle(result)))
}

pub fn cartographier(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("cartographier(): liste requise.", line)) };
    let func = match args.get(1) { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("cartographier(): fonction requise.", line)) };
    let mut result = Vec::new();
    for item in list { result.push(interp.call_user_func(&func, vec![item], line)?); }
    Ok(Value::List(FariList::nouvelle(result)))
}

pub fn reduire(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("reduire(): liste requise.", line)) };
    let func = match args.get(1) { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("reduire(): fonction requise.", line)) };
    let mut acc = args.get(2).cloned().or_else(|| list.first().cloned())
        .ok_or_else(|| FariError::at("reduire(): liste vide.", line))?;
    let items = if args.get(2).is_some() { &list[..] } else { &list[1..] };
    for item in items { acc = interp.call_user_func(&func, vec![acc, item.clone()], line)?; }
    Ok(acc)
}

pub fn partition(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("partition(): liste requise.", line)) };
    let func = match args.get(1) { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("partition(): fonction requise.", line)) };
    let mut yes = Vec::new(); let mut no = Vec::new();
    for item in list {
        if interp.call_user_func(&func, vec![item.clone()], line)?.is_truthy() { yes.push(item); } else { no.push(item); }
    }
    let result = vec![
        Value::List(FariList::nouvelle(yes)),
        Value::List(FariList::nouvelle(no)),
    ];
    Ok(Value::List(FariList::nouvelle(result)))
}

// ─── Ensembles ────────────────────────────────────────────────────────────────

pub fn ensemble(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let mut map = IndexMap::new();
    if let Some(Value::List(l)) = args.first() {
        for item in l.elements().iter() { map.insert(item.to_display(), item.clone()); }
    }
    Ok(Value::Set(FariSet(Arc::new(Mutex::new(map)))))
}
pub fn ensemble_ajouter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Set(s)) = args.first() {
        let v = args.get(1).cloned().unwrap_or(Value::Null);
        s.0.verrou().insert(v.to_display(), v);
        Ok(Value::Null)
    } else { Err(FariError::at("ensemble_ajouter(): ensemble requis.", line)) }
}
pub fn ensemble_retirer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Set(s)) = args.first() {
        let k = args.get(1).map(|v| v.to_display()).unwrap_or_default();
        s.0.verrou().shift_remove(&k);
        Ok(Value::Null)
    } else { Err(FariError::at("ensemble_retirer(): ensemble requis.", line)) }
}
pub fn ensemble_contient(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Set(s)) = args.first() {
        let k = args.get(1).map(|v| v.to_display()).unwrap_or_default();
        Ok(Value::Bool(s.0.verrou().contains_key(&k)))
    } else { Err(FariError::at("ensemble_contient(): ensemble requis.", line)) }
}
pub fn ensemble_liste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Set(s)) = args.first() {
        Ok(Value::List(FariList::nouvelle(s.0.verrou().values().cloned().collect())))
    } else { Err(FariError::at("ensemble_liste(): ensemble requis.", line)) }
}

// ─── File / Pile ──────────────────────────────────────────────────────────────

pub fn file_taille(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Queue(q)) = args.first() { Ok(Value::Int(q.0.verrou().len() as i64)) }
    else { Err(FariError::at("file_taille(): file requise.", line)) }
}
pub fn file_vide(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Queue(q)) = args.first() { Ok(Value::Bool(q.0.verrou().is_empty())) }
    else { Err(FariError::at("file_vide(): file requise.", line)) }
}
pub fn pile_taille(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Stack(s)) = args.first() { Ok(Value::Int(s.0.verrou().len() as i64)) }
    else { Err(FariError::at("pile_taille(): pile requise.", line)) }
}
pub fn pile_vide(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Stack(s)) = args.first() { Ok(Value::Bool(s.0.verrou().is_empty())) }
    else { Err(FariError::at("pile_vide(): pile requise.", line)) }
}
pub fn empiler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Stack(s)) = args.first() { s.0.verrou().push(args.get(1).cloned().unwrap_or(Value::Null)); Ok(Value::Null) }
    else { Err(FariError::at("empiler(): pile requise.", line)) }
}
pub fn depiler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Stack(s)) = args.first() { s.0.verrou().pop().ok_or_else(|| FariError::at("depiler(): pile vide.", line)) }
    else { Err(FariError::at("depiler(): pile requise.", line)) }
}
pub fn enfiler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Queue(q)) = args.first() { q.0.verrou().push_back(args.get(1).cloned().unwrap_or(Value::Null)); Ok(Value::Null) }
    else { Err(FariError::at("enfiler(): file requise.", line)) }
}
pub fn defiler(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Queue(q)) = args.first() { q.0.verrou().pop_front().ok_or_else(|| FariError::at("defiler(): file vide.", line)) }
    else { Err(FariError::at("defiler(): file requise.", line)) }
}

// ─── Utilitaires listes ───────────────────────────────────────────────────────

pub fn inserer_trie(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.get(1).cloned().ok_or_else(|| FariError::at("inserer_trie(): valeur requise.", line))?;
    if let Some(Value::List(l)) = args.first() {
        let mut items = l.0.verrou().clone();
        let pos = items.partition_point(|x| matches!(x.compare_lt(&v), Ok(true)));
        items.insert(pos, v);
        Ok(Value::List(FariList::nouvelle(items)))
    } else { Err(FariError::at("inserer_trie(): liste requise.", line)) }
}

pub fn prendre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(1) as usize;
    match args.into_iter().next() {
        Some(Value::List(l)) => {
            let g = l.0.verrou();
            let m = n.min(g.len());
            Ok(Value::List(FariList::nouvelle(g[..m].to_vec())))
        }
        Some(Value::Str(s)) => Ok(Value::Str(s.chars().take(n).collect())),
        _ => Err(FariError::at("prendre(): liste ou texte requis.", line)),
    }
}
pub fn prendre_tant_que(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("prendre_tant_que(): liste requise.", line)) };
    let func = match args.get(1) { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("prendre_tant_que(): fonction requise.", line)) };
    let mut result = Vec::new();
    for item in list { if interp.call_user_func(&func, vec![item.clone()], line)?.is_truthy() { result.push(item); } else { break; } }
    Ok(Value::List(FariList::nouvelle(result)))
}
pub fn sauter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(1) as usize;
    match args.into_iter().next() {
        Some(Value::List(l)) => { let b = l.0.verrou(); Ok(Value::List(FariList::nouvelle(b[n.min(b.len())..].to_vec()))) }
        _ => Err(FariError::at("sauter(): liste requise.", line)),
    }
}
pub fn transposer_liste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lists = match args.first() {
        Some(Value::List(l)) => l.0.verrou().clone(),
        _ => return Err(FariError::at("transposer_liste(): liste de listes requise.", line)),
    };
    let cols = lists.iter().filter_map(|v| if let Value::List(l) = v { Some(l.0.verrou().len()) } else { None }).max().unwrap_or(0);
    let mut result = vec![Vec::new(); cols];
    for row in &lists {
        if let Value::List(l) = row {
            for (j, v) in l.0.verrou().iter().enumerate() { result[j].push(v.clone()); }
        }
    }
    Ok(Value::List(FariList::nouvelle(result.into_iter().map(|r| Value::List(FariList::nouvelle(r))).collect())))
}
pub fn fenetre_glissante(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 1, "fenetre_glissante", line)? as usize;
    if let Some(Value::List(l)) = args.first() {
        let b = l.0.verrou();
        let windows: Vec<Value> = b.windows(n)
            .map(|w| Value::List(FariList::nouvelle(w.to_vec())))
            .collect();
        Ok(Value::List(FariList::nouvelle(windows)))
    } else { Err(FariError::at("fenetre_glissante(): liste requise.", line)) }
}
pub fn recherche_binaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("recherche_binaire(): liste requise.", line)) };
    let target = args.get(1).cloned().ok_or_else(|| FariError::at("recherche_binaire(): cible requise.", line))?;
    let pos = list.binary_search_by(|x| match x.compare_lt(&target) {
        Ok(true) => std::cmp::Ordering::Less,
        _ => match target.compare_lt(x) { Ok(true) => std::cmp::Ordering::Greater, _ => std::cmp::Ordering::Equal }
    });
    Ok(match pos { Ok(i) => Value::Int(i as i64 + 1), Err(_) => Value::Int(-1) })
}
pub fn tranche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = args.get(1).and_then(|v| v.to_int()).unwrap_or(1) as usize;
    let b_opt = args.get(2).and_then(|v| v.to_int());
    if let Some(Value::List(l)) = args.first() {
        let b = l.0.verrou();
        let end = b_opt.map(|n| n as usize).unwrap_or(b.len());
        let start = (a.saturating_sub(1)).min(b.len());
        Ok(Value::List(FariList::nouvelle(b[start..end.min(b.len())].to_vec())))
    } else { Err(FariError::at("tranche(): liste requise.", line)) }
}
pub fn cycle(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 1, "cycle", line)? as usize;
    if let Some(Value::List(l)) = args.first() {
        let b = l.0.verrou();
        if b.is_empty() { return Ok(Value::List(FariList::nouvelle(vec![]))); }
        let result: Vec<Value> = (0..n).map(|i| b[i % b.len()].clone()).collect();
        Ok(Value::List(FariList::nouvelle(result)))
    } else { Err(FariError::at("cycle_iterateur(): liste requise.", line)) }
}
pub fn repeter_liste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 1, "repeter_liste", line)? as usize;
    if let Some(Value::List(l)) = args.first() {
        let b = l.0.verrou();
        let result: Vec<Value> = b.iter().cloned().cycle().take(b.len() * n).collect();
        Ok(Value::List(FariList::nouvelle(result)))
    } else { Err(FariError::at("repeter_liste(): liste requise.", line)) }
}
pub fn bisect_gauche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("bisect_gauche(): liste requise.", line)) };
    let target = args.get(1).cloned().ok_or_else(|| FariError::at("bisect_gauche(): cible requise.", line))?;
    let pos = list.partition_point(|x| matches!(x.compare_lt(&target), Ok(true)));
    Ok(Value::Int(pos as i64))
}

// ─── Aléatoire ────────────────────────────────────────────────────────────────

pub fn rand_int(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = args.first().and_then(|v| v.to_int()).ok_or_else(|| FariError::at("aleatoire_entier(): entiers requis.", line))?;
    let b = args.get(1).and_then(|v| v.to_int()).ok_or_else(|| FariError::at("aleatoire_entier(): entiers requis.", line))?;
    if a > b { return Err(FariError::at("aleatoire_entier(): a <= b requis.", line)); }
    Ok(Value::Int(hasard::avec(|h| h.entre(a, b))))
}
pub fn melanger(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.into_iter().next().ok_or_else(|| FariError::at("melanger(): argument requis.", line))? {
        Value::List(l) => {
            let mut items = l.0.verrou().clone();
            hasard::avec(|h| h.melanger(&mut items));
            Ok(Value::List(FariList::nouvelle(items)))
        }
        _ => Err(FariError::at("melanger(): liste requise.", line)),
    }
}
pub fn choisir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.into_iter().next().ok_or_else(|| FariError::at("choisir(): argument requis.", line))? {
        Value::List(l) => {
            let b = l.0.verrou();
            if b.is_empty() { return Err(FariError::at("choisir(): liste vide.", line)); }
            Ok(b[hasard::avec(|h| h.sous(b.len() as u64)) as usize].clone())
        }
        _ => Err(FariError::at("choisir(): liste requise.", line)),
    }
}
pub fn choisir_pondere(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let items = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("aleatoire_choix_pondere(): liste requise.", line)) };
    let weights: Vec<f64> = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().filter_map(|v| v.to_number()).collect(),
        _ => return choisir(vec![args.into_iter().next().unwrap_or(Value::Null)], line),
    };
    let total: f64 = weights.iter().sum();
    let mut r = hasard::reel() * total;
    for (item, &w) in items.iter().zip(weights.iter()) { r -= w; if r <= 0.0 { return Ok(item.clone()); } }
    Ok(items.last().cloned().unwrap_or(Value::Null))
}
pub fn echantillon(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let list = match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => return Err(FariError::at("aleatoire_echantillon(): liste requise.", line)) };
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(1).max(0) as usize;
    let sample = hasard::avec(|h| h.echantillon(&list, n));
    Ok(Value::List(FariList::nouvelle(sample)))
}
pub fn rand_uniforme(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let a = args.first().and_then(|v| v.to_number()).unwrap_or(0.0);
    let b = args.get(1).and_then(|v| v.to_number()).unwrap_or(1.0);
    Ok(Value::Float(a + (b - a) * hasard::reel()))
}
pub fn rand_gaussien(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    // Box-Muller transform
    let mu = args.first().and_then(|v| v.to_number()).unwrap_or(0.0);
    let sigma = args.get(1).and_then(|v| v.to_number()).unwrap_or(1.0);
    Ok(Value::Float(hasard::avec(|h| h.gaussien(mu, sigma))))
}
pub fn rand_exponentiel(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let lambda = args.first().and_then(|v| v.to_number()).unwrap_or(1.0);
    Ok(Value::Float(hasard::avec(|h| h.exponentielle(lambda))))
}

// ─── Tris ─────────────────────────────────────────────────────────────────────

pub fn tri_bulles(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("tri_bulles(): liste requise.", line))?;
    if let Value::List(l) = v {
        let mut items = l.0.verrou().clone();
        let n = items.len();
        for i in 0..n {
            for j in 0..n-i-1 {
                if matches!(items[j+1].compare_lt(&items[j]), Ok(true)) { items.swap(j, j+1); }
            }
        }
        Ok(Value::List(FariList::nouvelle(items)))
    } else { Err(FariError::at("tri_bulles(): liste requise.", line)) }
}

pub fn tri_fusion(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("tri_fusion(): liste requise.", line))?;
    if let Value::List(l) = v {
        let items = l.0.verrou().clone();
        fn merge_sort(arr: Vec<Value>) -> Vec<Value> {
            let n = arr.len();
            if n <= 1 { return arr; }
            let mid = n / 2;
            let left = merge_sort(arr[..mid].to_vec());
            let right = merge_sort(arr[mid..].to_vec());
            let mut result = Vec::with_capacity(n);
            let (mut i, mut j) = (0, 0);
            while i < left.len() && j < right.len() {
                if matches!(left[i].compare_lt(&right[j]), Ok(true)) { result.push(left[i].clone()); i += 1; }
                else { result.push(right[j].clone()); j += 1; }
            }
            result.extend_from_slice(&left[i..]);
            result.extend_from_slice(&right[j..]);
            result
        }
        Ok(Value::List(FariList::nouvelle(merge_sort(items))))
    } else { Err(FariError::at("tri_fusion(): liste requise.", line)) }
}

pub fn tri_rapide(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("tri_rapide(): liste requise.", line))?;
    if let Value::List(l) = v {
        let items = l.0.verrou().clone();
        fn qsort(arr: Vec<Value>) -> Vec<Value> {
            if arr.len() <= 1 { return arr; }
            let pivot = arr[arr.len() / 2].clone();
            let left: Vec<_> = arr.iter().filter(|x| matches!(x.compare_lt(&pivot), Ok(true))).cloned().collect();
            let mid: Vec<_> = arr.iter().filter(|x| x.compare_eq(&pivot)).cloned().collect();
            let right: Vec<_> = arr.iter().filter(|x| matches!(pivot.compare_lt(x), Ok(true))).cloned().collect();
            [qsort(left), mid, qsort(right)].concat()
        }
        Ok(Value::List(FariList::nouvelle(qsort(items))))
    } else { Err(FariError::at("tri_rapide(): liste requise.", line)) }
}

pub fn tri_par_comptage(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("tri_par_comptage(): liste requise.", line))?;
    if let Value::List(l) = v {
        let items: Vec<i64> = l.0.verrou().iter().filter_map(|v| v.to_int()).collect();
        if items.is_empty() { return Ok(Value::List(FariList::nouvelle(vec![]))); }
        let min = *items.iter().min().unwrap();
        let max = *items.iter().max().unwrap();
        let range = (max - min + 1) as usize;
        let mut count = vec![0usize; range];
        for &n in &items { count[(n - min) as usize] += 1; }
        let mut result = Vec::new();
        for (i, &c) in count.iter().enumerate() {
            for _ in 0..c { result.push(Value::Int(min + i as i64)); }
        }
        Ok(Value::List(FariList::nouvelle(result)))
    } else { Err(FariError::at("tri_par_comptage(): liste d'entiers requise.", line)) }
}

// ─── Graphes ──────────────────────────────────────────────────────────────────

fn make_graph(oriented: bool) -> Value {
    let mut m = IndexMap::new();
    m.insert("noeuds".to_string(), Value::List(FariList::nouvelle(vec![])));
    m.insert("aretes".to_string(), Value::Dict(FariDict::nouveau(IndexMap::new())));
    m.insert("oriente".to_string(), Value::Bool(oriented));
    Value::Dict(FariDict::nouveau(m))
}

pub fn graphe_creer(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let oriented = args.first().map(|v| v.is_truthy()).unwrap_or(false);
    Ok(make_graph(oriented))
}

/// `v` peut-il entrer dans `liste` ? Une liste typée mise dans un graphe par
/// le programme garde son type.
fn verifier_ajout(liste: &FariList, v: &Value, fonction: &str, line: usize) -> FariResult<()> {
    use crate::value::{verifier_element, Endroit};
    match liste.type_liste() {
        Some(t) => verifier_element(t, v, Endroit::new(OuElement::Methode(fonction), t), &fari_runtime::messages::Chemin::Racine).map_err(|e| e.with_line(line)),
        None => Ok(()),
    }
}

pub fn graphe_ajouter_noeud(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Dict(g)) = args.first() {
        const NOM: &str = "graphe_ajouter_noeud";
        let node = args.get(1).cloned().ok_or_else(|| FariError::at("graphe_ajouter_noeud(): nœud requis.", line))?;
        // Verrou relâché : un message affiche la valeur refusée.
        let champ = |k: &str| g.0.verrou().get(k).cloned();
        let noeuds = champ("noeuds");
        if let Some(Value::List(noeuds)) = &noeuds {
            verifier_ajout(noeuds, &node, NOM, line)?;
        }
        // Un dictionnaire d'arêtes typé mis là par le programme garde son
        // type : s'il refuse, le graphe reste intact.
        if let Some(Value::Dict(aretes)) = champ("aretes") {
            aretes.poser_si_absente(NOM, &node.to_display(), Value::List(FariList::nouvelle(vec![]))).map_err(|e| e.with_line(line))?;
        }
        if let Some(Value::List(noeuds)) = noeuds {
            noeuds.0.verrou().push(node);
        }
        Ok(Value::Null)
    } else { Err(FariError::at("graphe_ajouter_noeud(): graphe requis.", line)) }
}

pub fn graphe_ajouter_arete(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Dict(g)) = args.first() {
        let u = args.get(1).map(|v| v.to_display()).ok_or_else(|| FariError::at("graphe_ajouter_arete(): nœuds requis.", line))?;
        let v = args.get(2).map(|v| v.to_display()).ok_or_else(|| FariError::at("graphe_ajouter_arete(): nœuds requis.", line))?;
        let poids = args.get(3).cloned().unwrap_or(Value::Int(1));
        const NOM: &str = "graphe_ajouter_arete";
        // Verrou relâché : un message affiche la valeur refusée.
        let champ = |k: &str| g.0.verrou().get(k).cloned();
        let oriented = champ("oriente").map(|v| v.is_truthy()).unwrap_or(false);
        if let Some(Value::Dict(aretes)) = champ("aretes") {
            let arete = |vers: &str| {
                let mut pair = IndexMap::new();
                pair.insert("a".to_string(), Value::Str(vers.to_string()));
                pair.insert("poids".to_string(), poids.clone());
                Value::Dict(FariDict::nouveau(pair))
            };
            let mut ajouts = vec![(&u, arete(&v))];
            if !oriented { ajouts.push((&v, arete(&u))); }
            // Un dictionnaire d'arêtes ou une liste typés mis là par le
            // programme gardent leur type : tout est vérifié avant le
            // premier ajout, un refus laisse le graphe intact.
            for (de, arete) in &ajouts {
                let voisins = aretes.0.verrou().get(*de).cloned();
                match (voisins, aretes.type_dict()) {
                    (Some(Value::List(voisins)), _) => verifier_ajout(&voisins, arete, NOM, line)?,
                    (None, Some(_)) => {
                        // La liste neuve de ce nœud, avec sa première arête.
                        let voisins = FariList::nouvelle(vec![arete.clone()]);
                        voisins.marquer();
                        aretes.verifier(NOM, de, &Value::List(voisins)).map_err(|e| e.with_line(line))?;
                    }
                    _ => {}
                }
            }
            for (de, arete) in ajouts {
                aretes.poser_si_absente(NOM, de, Value::List(FariList::nouvelle(vec![]))).map_err(|e| e.with_line(line))?;
                let voisins = aretes.0.verrou().get(de).cloned();
                if let Some(Value::List(voisins)) = voisins {
                    voisins.0.verrou().push(arete);
                }
            }
        }
        Ok(Value::Null)
    } else { Err(FariError::at("graphe_ajouter_arete(): graphe requis.", line)) }
}

pub fn graphe_noeuds(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Dict(g)) = args.first() {
        Ok(g.0.verrou().get("noeuds").cloned().unwrap_or(Value::Null))
    } else { Err(FariError::at("graphe_noeuds(): graphe requis.", line)) }
}

pub fn graphe_voisins(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Dict(g)) = args.first() {
        let node = args.get(1).map(|v| v.to_display()).ok_or_else(|| FariError::at("graphe_voisins(): nœud requis.", line))?;
        let gd = g.0.verrou();
        if let Some(Value::Dict(aretes)) = gd.get("aretes") {
            return Ok(aretes.0.verrou().get(&node).cloned().unwrap_or(Value::List(FariList::nouvelle(vec![]))));
        }
        Ok(Value::List(FariList::nouvelle(vec![])))
    } else { Err(FariError::at("graphe_voisins(): graphe requis.", line)) }
}

pub fn graphe_degre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let voisins = graphe_voisins(args, line)?;
    match voisins { Value::List(l) => Ok(Value::Int(l.0.verrou().len() as i64)), _ => Ok(Value::Int(0)) }
}

fn get_adjacency(g: &Value) -> IndexMap<String, Vec<(String, f64)>> {
    let mut adj: IndexMap<String, Vec<(String, f64)>> = IndexMap::new();
    if let Value::Dict(gd) = g {
        if let Some(Value::Dict(aretes)) = gd.0.verrou().get("aretes") {
            for (node, neighbors) in aretes.0.verrou().iter() {
                if let Value::List(l) = neighbors {
                    for n in l.0.verrou().iter() {
                        if let Value::Dict(nd) = n {
                            let nb = nd.0.verrou();
                            let to = nb.get("a").map(|v| v.to_display()).unwrap_or_default();
                            let w = nb.get("poids").and_then(|v| v.to_number()).unwrap_or(1.0);
                            adj.entry(node.clone()).or_default().push((to, w));
                        }
                    }
                }
            }
        }
    }
    adj
}

pub fn graphe_bfs(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let adj = get_adjacency(args.first().unwrap_or(&Value::Null));
    let start = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    let mut visited = Vec::new();
    let mut queue = VecDeque::new();
    let mut seen = std::collections::HashSet::new();
    queue.push_back(start.clone()); seen.insert(start);
    while let Some(node) = queue.pop_front() {
        visited.push(Value::Str(node.clone()));
        for (neighbor, _) in adj.get(&node).unwrap_or(&vec![]) {
            if !seen.contains(neighbor) { seen.insert(neighbor.clone()); queue.push_back(neighbor.clone()); }
        }
    }
    Ok(Value::List(FariList::nouvelle(visited)))
}

pub fn graphe_dfs(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let adj = get_adjacency(args.first().unwrap_or(&Value::Null));
    let start = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    let mut visited = Vec::new();
    let mut seen = std::collections::HashSet::new();
    fn dfs(node: &str, adj: &IndexMap<String, Vec<(String, f64)>>, seen: &mut std::collections::HashSet<String>, visited: &mut Vec<Value>) {
        if seen.contains(node) { return; }
        seen.insert(node.to_string());
        visited.push(Value::Str(node.to_string()));
        for (n, _) in adj.get(node).unwrap_or(&vec![]) { dfs(n, adj, seen, visited); }
    }
    dfs(&start, &adj, &mut seen, &mut visited);
    Ok(Value::List(FariList::nouvelle(visited)))
}

pub fn graphe_dijkstra(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let adj = get_adjacency(args.first().unwrap_or(&Value::Null));
    let start = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    let end_opt = args.get(2).map(|v| v.to_display());
    let mut dist: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    let mut prev: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut heap: BinaryHeap<(Reverse<i64>, String)> = BinaryHeap::new();
    dist.insert(start.clone(), 0.0);
    heap.push((Reverse(0), start.clone()));
    while let Some((Reverse(d), u)) = heap.pop() {
        let du = *dist.get(&u).unwrap_or(&f64::INFINITY);
        if d as f64 > du { continue; }
        for (v, w) in adj.get(&u).unwrap_or(&vec![]) {
            let nd = du + w;
            if nd < *dist.get(v).unwrap_or(&f64::INFINITY) {
                dist.insert(v.clone(), nd);
                prev.insert(v.clone(), u.clone());
                heap.push((Reverse(nd as i64), v.clone()));
            }
        }
    }
    if let Some(end) = end_opt {
        let d = dist.get(&end).cloned().unwrap_or(f64::INFINITY);
        let mut path = Vec::new(); let mut current = end.clone();
        while let Some(p) = prev.get(&current) { path.push(Value::Str(current.clone())); current = p.clone(); }
        path.push(Value::Str(start)); path.reverse();
        let mut m = IndexMap::new();
        m.insert("distance".to_string(), Value::Float(d));
        m.insert("chemin".to_string(), Value::List(FariList::nouvelle(path)));
        Ok(Value::Dict(FariDict::nouveau(m)))
    } else {
        let m: IndexMap<String, Value> = dist.into_iter().map(|(k, v)| (k, Value::Float(v))).collect();
        Ok(Value::Dict(FariDict::nouveau(m)))
    }
}

pub fn graphe_bellman_ford(args: Vec<Value>, line: usize) -> FariResult<Value> {
    graphe_dijkstra(args, line) // simplified
}

pub fn graphe_composantes(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let adj = get_adjacency(args.first().unwrap_or(&Value::Null));
    let nodes: Vec<String> = adj.keys().cloned().collect();
    let mut seen = std::collections::HashSet::new();
    let mut comps = Vec::new();
    for node in &nodes {
        if seen.contains(node) { continue; }
        let mut comp = Vec::new();
        let mut stack = vec![node.clone()];
        while let Some(n) = stack.pop() {
            if seen.contains(&n) { continue; }
            seen.insert(n.clone());
            comp.push(Value::Str(n.clone()));
            for (neighbor, _) in adj.get(&n).unwrap_or(&vec![]) { stack.push(neighbor.clone()); }
        }
        comps.push(Value::List(FariList::nouvelle(comp)));
    }
    Ok(Value::List(FariList::nouvelle(comps)))
}

pub fn graphe_est_biparti(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let adj = get_adjacency(args.first().unwrap_or(&Value::Null));
    let mut color: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    for start in adj.keys() {
        if color.contains_key(start) { continue; }
        let mut queue = VecDeque::new();
        queue.push_back(start.clone()); color.insert(start.clone(), 0);
        while let Some(u) = queue.pop_front() {
            let cu = *color.get(&u).unwrap();
            for (v, _) in adj.get(&u).unwrap_or(&vec![]) {
                if let Some(&cv) = color.get(v) { if cv == cu { return Ok(Value::Bool(false)); } }
                else { color.insert(v.clone(), 1 - cu); queue.push_back(v.clone()); }
            }
        }
    }
    Ok(Value::Bool(true))
}

pub fn graphe_colorer(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let adj = get_adjacency(args.first().unwrap_or(&Value::Null));
    let mut colors: IndexMap<String, i64> = IndexMap::new();
    for node in adj.keys() {
        let neighbor_colors: std::collections::HashSet<i64> = adj.get(node).unwrap_or(&vec![])
            .iter().filter_map(|(n, _)| colors.get(n).copied()).collect();
        let mut c = 0i64;
        while neighbor_colors.contains(&c) { c += 1; }
        colors.insert(node.clone(), c);
    }
    let m: IndexMap<String, Value> = colors.into_iter().map(|(k, v)| (k, Value::Int(v))).collect();
    Ok(Value::Dict(FariDict::nouveau(m)))
}

pub fn graphe_nb_couleurs(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let coloring = graphe_colorer(args, line)?;
    if let Value::Dict(d) = coloring {
        let max = d.0.verrou().values().filter_map(|v| v.to_int()).max().unwrap_or(-1);
        Ok(Value::Int(max + 1))
    } else { Ok(Value::Int(0)) }
}

// ─── Matrices ─────────────────────────────────────────────────────────────────

pub fn matrice_creer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.into_iter().next() {
        Some(v @ Value::List(_)) => Ok(v),
        Some(Value::Int(rows)) => {
            let cols = 0;
            let m: Vec<Value> = (0..rows).map(|_| Value::List(FariList::nouvelle(vec![Value::Float(0.0); cols]))).collect();
            Ok(Value::List(FariList::nouvelle(m)))
        }
        _ => Err(FariError::at("matrice(): liste de listes requise.", line)),
    }
}

pub fn matrice_afficher(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    if let Some(Value::List(m)) = args.first() {
        for row in m.0.verrou().iter() {
            if let Value::List(r) = row {
                let s: Vec<String> = r.0.verrou().iter().map(|v| format!("{:8.3}", v.to_number().unwrap_or(0.0))).collect();
                println!("[{}]", s.join(", "));
            }
        }
    }
    Ok(Value::Null)
}

fn get_matrix(v: &Value) -> Vec<Vec<f64>> {
    if let Value::List(m) = v {
        m.0.verrou().iter().map(|row| {
            if let Value::List(r) = row { r.0.verrou().iter().map(|x| x.to_number().unwrap_or(0.0)).collect() }
            else { vec![] }
        }).collect()
    } else { vec![] }
}

fn matrix_to_value(m: Vec<Vec<f64>>) -> Value {
    Value::List(FariList::nouvelle(m.into_iter().map(|row| {
        Value::List(FariList::nouvelle(row.into_iter().map(Value::Float).collect()))
    }).collect()))
}

pub fn matrice_ajouter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = get_matrix(args.first().unwrap_or(&Value::Null));
    let b = get_matrix(args.get(1).unwrap_or(&Value::Null));
    if a.len() != b.len() || a.first().map(|r| r.len()) != b.first().map(|r| r.len()) {
        return Err(FariError::at("matrice_ajouter(): dimensions incompatibles.", line));
    }
    let result: Vec<Vec<f64>> = a.iter().zip(b.iter()).map(|(ra, rb)| ra.iter().zip(rb.iter()).map(|(x, y)| x + y).collect()).collect();
    Ok(matrix_to_value(result))
}

pub fn matrice_multiplier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = get_matrix(args.first().unwrap_or(&Value::Null));
    let b = get_matrix(args.get(1).unwrap_or(&Value::Null));
    if a.is_empty() || b.is_empty() { return Err(FariError::at("matrice_multiplier(): matrices vides.", line)); }
    let (m, n, p) = (a.len(), a[0].len(), b[0].len());
    if n != b.len() { return Err(FariError::at("matrice_multiplier(): dimensions incompatibles.", line)); }
    let mut result = vec![vec![0.0f64; p]; m];
    for i in 0..m { for k in 0..n { for j in 0..p { result[i][j] += a[i][k] * b[k][j]; } } }
    Ok(matrix_to_value(result))
}

pub fn matrice_transposer(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let a = get_matrix(args.first().unwrap_or(&Value::Null));
    if a.is_empty() { return Ok(Value::List(FariList::nouvelle(vec![]))); }
    let (m, n) = (a.len(), a[0].len());
    let result: Vec<Vec<f64>> = (0..n).map(|j| (0..m).map(|i| a[i][j]).collect()).collect();
    Ok(matrix_to_value(result))
}

pub fn matrice_identite(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = args.first().and_then(|v| v.to_int()).ok_or_else(|| FariError::at("matrice_identite(): entier requis.", line))? as usize;
    let result: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    Ok(matrix_to_value(result))
}

pub fn matrice_ligne(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let a = get_matrix(args.first().unwrap_or(&Value::Null));
    let i = (args.get(1).and_then(|v| v.to_int()).unwrap_or(1) - 1) as usize;
    Ok(a.get(i).map(|row| Value::List(FariList::nouvelle(row.iter().map(|&x| Value::Float(x)).collect())))
        .unwrap_or(Value::Null))
}

pub fn matrice_colonne(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let a = get_matrix(args.first().unwrap_or(&Value::Null));
    let j = (args.get(1).and_then(|v| v.to_int()).unwrap_or(1) - 1) as usize;
    let col: Vec<Value> = a.iter().filter_map(|row| row.get(j).map(|&x| Value::Float(x))).collect();
    Ok(Value::List(FariList::nouvelle(col)))
}

pub fn determinant(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Float(det_laplace(&get_matrix(args.first().unwrap_or(&Value::Null)))))
}

/// Déterminant par développement de Laplace selon la première ligne.
fn det_laplace(a: &[Vec<f64>]) -> f64 {
    let n = a.len();
    match n {
        0 => 1.0,
        1 => a[0][0],
        2 => a[0][0] * a[1][1] - a[0][1] * a[1][0],
        _ => (0..n).map(|j| {
            let minor: Vec<Vec<f64>> = (1..n).map(|i| (0..n).filter(|&k| k != j).map(|k| a[i][k]).collect()).collect();
            let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
            sign * a[0][j] * det_laplace(&minor)
        }).sum(),
    }
}

pub fn inverse_matrice(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = get_matrix(args.first().unwrap_or(&Value::Null));
    let n = a.len();
    if n == 0 { return Err(FariError::at("inverse_matrice(): matrice vide.", line)); }
    // Gauss-Jordan
    let mut m: Vec<Vec<f64>> = a.into_iter().enumerate().map(|(i, mut row)| {
        row.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
        row
    }).collect();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| m[i][col].abs().partial_cmp(&m[j][col].abs()).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
        m.swap(col, pivot);
        let d = m[col][col];
        if d.abs() < 1e-10 { return Err(FariError::at("inverse_matrice(): matrice singulière.", line)); }
        for v in m[col].iter_mut() { *v /= d; }
        for i in 0..n {
            if i != col { let f = m[i][col]; for j in 0..2*n { let v = m[col][j]; m[i][j] -= f * v; } }
        }
    }
    let result: Vec<Vec<f64>> = m.into_iter().map(|row| row[n..].to_vec()).collect();
    Ok(matrix_to_value(result))
}

pub fn decomp_svd_stub(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    Err(FariError::at("decomp_svd(): non disponible — utilisez une bibliothèque numérique.", line))
}

// ─── Fonctionnel ──────────────────────────────────────────────────────────────

pub fn composer(_interp: &mut Interpreter, _args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Retourne une fonction qui compose f(g(x))
    Err(FariError::at("composer(): utilisez des fonctions imbriquées en Fari.", line))
}

pub fn currifier(_interp: &mut Interpreter, _args: Vec<Value>, line: usize) -> FariResult<Value> {
    Err(FariError::at("currifier(): utilisez des closures en Fari.", line))
}

pub fn memoiser(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let func = match args.first() { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("memoiser(): fonction requise.", line)) };
    let arg = args.get(1).cloned().ok_or_else(|| FariError::at("memoiser(): argument requis.", line))?;
    interp.call_user_func(&func, vec![arg], line)
}

pub fn si_alors(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let cond = args.first().cloned().unwrap_or(Value::Null);
    if cond.is_truthy() {
        if let Some(Value::Func(f)) = args.get(1) { return interp.call_user_func(f, vec![], line); }
    } else if let Some(Value::Func(f)) = args.get(2) { return interp.call_user_func(f, vec![], line); }
    Ok(Value::Null)
}

pub fn repeter_appliquer(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let func = match args.first() { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("repeter_appliquer(): fonction requise.", line)) };
    let mut val = args.get(1).cloned().unwrap_or(Value::Null);
    let n = args.get(2).and_then(|v| v.to_int()).unwrap_or(1);
    for _ in 0..n { val = interp.call_user_func(&func, vec![val], line)?; }
    Ok(val)
}

// ─── Nouvelles builtins 2.3 ───────────────────────────────────────────────────

pub fn grouper_par(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("grouper_par(): liste requise.", line)),
    };
    let func = match args.get(1) {
        Some(Value::Func(f)) => f.clone(),
        _ => return Err(FariError::at("grouper_par(): fonction requise.", line)),
    };
    // Cloné puis verrou relâché avant d'appeler la lambda Fari : sinon un
    // rappel qui referme sur la même liste (ex. appel récursif) deadlock,
    // `Mutex` n'étant pas réentrant.
    let items = lst.0.verrou().clone();
    let mut groups: IndexMap<String, Vec<Value>> = IndexMap::new();
    for item in &items {
        let key = interp.call_user_func(&func, vec![item.clone()], line)?.to_display();
        groups.entry(key).or_default().push(item.clone());
    }
    let result: IndexMap<String, Value> = groups.into_iter()
        .map(|(k, v)| (k, Value::List(FariList::nouvelle(v))))
        .collect();
    Ok(Value::Dict(FariDict::nouveau(result)))
}

pub fn frequences(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("frequences(): liste requise.", line)),
    };
    let mut counts: IndexMap<String, Value> = IndexMap::new();
    for item in lst.0.verrou().iter() {
        let key = item.to_display();
        let entry = counts.entry(key).or_insert(Value::Int(0));
        if let Value::Int(n) = entry { *n += 1; }
    }
    Ok(Value::Dict(FariDict::nouveau(counts)))
}

pub fn zip_dict(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let keys = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("zip_dict(): liste de clés requise.", line)),
    };
    let vals = match args.get(1) {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("zip_dict(): liste de valeurs requise.", line)),
    };
    let kb = keys.0.verrou();
    let vb = vals.0.verrou();
    let map: IndexMap<String, Value> = kb.iter().zip(vb.iter())
        .map(|(k, v)| (k.to_display(), v.clone()))
        .collect();
    Ok(Value::Dict(FariDict::nouveau(map)))
}

pub fn decouper(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("decouper(): liste requise.", line)),
    };
    let n = args.get(1).and_then(|v| v.to_int()).unwrap_or(1).max(1) as usize;
    let chunks: Vec<Value> = lst.0.verrou().chunks(n)
        .map(|c| Value::List(FariList::nouvelle(c.to_vec())))
        .collect();
    Ok(Value::List(FariList::nouvelle(chunks)))
}

pub fn pivoter_dict(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let d = match args.first() {
        Some(Value::Dict(d)) => d.clone(),
        _ => return Err(FariError::at("pivoter_dict(): dict requis.", line)),
    };
    let result: IndexMap<String, Value> = d.0.verrou().iter()
        .map(|(k, v)| (v.to_display(), Value::Str(k.clone())))
        .collect();
    Ok(Value::Dict(FariDict::nouveau(result)))
}

pub fn compter_si(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("compter_si(): liste requise.", line)),
    };
    let func = match args.get(1) {
        Some(Value::Func(f)) => f.clone(),
        _ => return Err(FariError::at("compter_si(): fonction requise.", line)),
    };
    // Cloné avant d'itérer : voir le commentaire de `grouper_par`.
    let items = lst.0.verrou().clone();
    let mut count = 0i64;
    for item in &items {
        if interp.call_user_func(&func, vec![item.clone()], line)?.is_truthy() {
            count += 1;
        }
    }
    Ok(Value::Int(count))
}

pub fn tout(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("tout(): liste requise.", line)),
    };
    match args.get(1) {
        Some(Value::Func(f)) => {
            let f = f.clone();
            // Cloné avant d'itérer : voir le commentaire de `grouper_par`.
            let items = lst.0.verrou().clone();
            for item in &items {
                if !interp.call_user_func(&f, vec![item.clone()], line)?.is_truthy() {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }
        _ => Ok(Value::Bool(lst.0.verrou().iter().all(|v| v.is_truthy()))),
    }
}

pub fn aucun(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("aucun(): liste requise.", line)),
    };
    match args.get(1) {
        Some(Value::Func(f)) => {
            let f = f.clone();
            // Cloné avant d'itérer : voir le commentaire de `grouper_par`.
            let items = lst.0.verrou().clone();
            for item in &items {
                if interp.call_user_func(&f, vec![item.clone()], line)?.is_truthy() {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }
        _ => Ok(Value::Bool(lst.0.verrou().iter().all(|v| !v.is_truthy()))),
    }
}

pub fn certains(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let lst = match args.first() {
        Some(Value::List(l)) => l.clone(),
        _ => return Err(FariError::at("certains(): liste requise.", line)),
    };
    match args.get(1) {
        Some(Value::Func(f)) => {
            let f = f.clone();
            // Cloné avant d'itérer : voir le commentaire de `grouper_par`.
            let items = lst.0.verrou().clone();
            for item in &items {
                if interp.call_user_func(&f, vec![item.clone()], line)?.is_truthy() {
                    return Ok(Value::Bool(true));
                }
            }
            Ok(Value::Bool(false))
        }
        _ => Ok(Value::Bool(lst.0.verrou().iter().any(|v| v.is_truthy()))),
    }
}
