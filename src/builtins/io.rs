use crate::value::Verrou as _;
use std::io::{self, Write as IoWrite, Read};
use std::path::Path;
use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{Value, FariList, FariDict};

fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument texte requis.", fname), line))
}

/// Chemin d'un fichier à lire : dans un programme autonome (`fari
/// --empaqueter … --avec`), la copie d'un fichier embarqué.
fn chemin_lu(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    str_arg(args, i, fname, line).map(|c| crate::paquet::chemin(&c).into_owned())
}

// ─── I/O Basique ──────────────────────────────────────────────────────────────

pub fn builtin_entree(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    if let Some(prompt) = args.first() { print!("{}", prompt.to_display()); let _ = io::stdout().flush(); }
    let mut line = String::new();
    io::stdin().read_line(&mut line).map_err(|e| FariError::new(e.to_string()))?;
    Ok(Value::Str(line.trim_end_matches('\n').trim_end_matches('\r').to_string()))
}

/// Ce qu'écrivent `ecrire` et `ajouter_fichier` : le texte dans l'encodage
/// demandé (3e argument, UTF-8 par défaut), ou des octets tels quels.
fn contenu(args: &[Value], nom: &str, line: usize) -> FariResult<Vec<u8>> {
    let enc = super::encodage::encodage(args.get(2), nom, line)?;
    match args.get(1) {
        Some(Value::Bytes(b)) => Ok(b.clone()),
        v => {
            let texte = v.map(|v| v.to_display()).unwrap_or_default();
            super::encodage::encoder(&texte, enc).map_err(|c| super::encodage::erreur_caractere(nom, c, enc, line))
        }
    }
}

pub fn builtin_ecrire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "ecrire", line)?;
    let octets = contenu(&args, "ecrire", line)?;
    std::fs::write(&path, octets).map_err(|e| FariError::at(format!("ecrire '{}': {}", path, e), line))?;
    Ok(Value::Null)
}

/// `lire(chemin, encodage="utf-8")` : un octet qui n'a pas de sens dans
/// l'encodage est une erreur (rien n'est remplacé en silence).
pub fn builtin_lire_fichier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "lire", line)?;
    let enc = super::encodage::encodage(args.get(1), "lire", line)?;
    let octets = std::fs::read(&path).map_err(|e| FariError::at(format!("lire '{}': {}", path, e), line))?;
    super::encodage::decoder(&octets, enc, true).map(Value::Str).map_err(|position| {
        let e = FariError::at(format!("lire '{path}' : le fichier n'est pas en {} (octet {position} invalide).", enc.nom().to_uppercase()), line);
        if enc == super::encodage::Encodage::Utf8 {
            e.with_hint("lire(chemin, \"windows-1252\") ou lire(chemin, \"latin-1\") pour un fichier écrit sous Windows ou en latin-1, ou octets_vers_texte(lire_octets(chemin)) pour remplacer les octets invalides par « � ».")
        } else {
            e
        }
    })
}

pub fn builtin_ajouter_fichier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "ajouter_fichier", line)?;
    let octets = contenu(&args, "ajouter_fichier", line)?;
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(&path)
        .map_err(|e| FariError::at(e.to_string(), line))?;
    f.write_all(&octets).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}

pub fn builtin_existe(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "existe", line)?;
    Ok(Value::Bool(Path::new(&path).exists()))
}
pub fn builtin_est_dossier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "chemin_est_dossier", line)?;
    Ok(Value::Bool(Path::new(&path).is_dir()))
}
pub fn builtin_supprimer_fichier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "supprimer_fichier", line)?;
    std::fs::remove_file(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
pub fn builtin_supprimer_dossier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "supprimer_dossier", line)?;
    std::fs::remove_dir_all(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
pub fn builtin_lister_dossier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "lister_dossier", line)?;
    let entries: Vec<Value> = std::fs::read_dir(&path)
        .map_err(|e| FariError::at(e.to_string(), line))?
        .filter_map(|e| e.ok())
        .map(|e| Value::Str(e.file_name().to_string_lossy().to_string()))
        .collect();
    Ok(Value::List(FariList::nouvelle(entries)))
}
pub fn builtin_lister_recursif(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "chemin_lister_recursif", line)?;
    let mut results = Vec::new();
    fn walk(dir: &Path, results: &mut Vec<Value>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.filter_map(|e| e.ok()) {
                let p = e.path();
                results.push(Value::Str(p.to_string_lossy().to_string()));
                if p.is_dir() { walk(&p, results); }
            }
        }
    }
    walk(Path::new(&path), &mut results);
    Ok(Value::List(FariList::nouvelle(results)))
}
pub fn builtin_creer_dossier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "creer_dossier", line)?;
    std::fs::create_dir_all(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
pub fn builtin_copier_fichier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let src = chemin_lu(&args, 0, "copier_fichier", line)?;
    let dst = str_arg(&args, 1, "copier_fichier", line)?;
    std::fs::copy(&src, &dst).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
pub fn builtin_deplacer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let src = str_arg(&args, 0, "deplacer", line)?;
    let dst = str_arg(&args, 1, "deplacer", line)?;
    std::fs::rename(&src, &dst).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
pub fn builtin_taille_fichier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "taille_fichier", line)?;
    let meta = std::fs::metadata(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Int(meta.len() as i64))
}
pub fn builtin_taille_dossier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "taille_dossier", line)?;
    fn dir_size(p: &Path) -> u64 {
        std::fs::read_dir(p).into_iter().flatten()
            .filter_map(|e| e.ok())
            .map(|e| { let p2 = e.path(); if p2.is_dir() { dir_size(&p2) } else { std::fs::metadata(&p2).map(|m| m.len()).unwrap_or(0) } })
            .sum()
    }
    Ok(Value::Int(dir_size(Path::new(&path)) as i64))
}
pub fn builtin_espace_disque(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    // Simplified: return total free space
    Ok(Value::Null)
}

// ─── Chemins ──────────────────────────────────────────────────────────────────

pub fn builtin_chemin_joindre(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let mut p = std::path::PathBuf::new();
    for a in &args { p.push(a.to_display()); }
    Ok(Value::Str(p.to_string_lossy().to_string()))
}
pub fn builtin_chemin_parent(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "chemin_parent", line)?;
    Ok(Value::Str(Path::new(&path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()))
}
pub fn builtin_chemin_nom(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "chemin_nom", line)?;
    Ok(Value::Str(Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
}
pub fn builtin_chemin_extension(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "chemin_extension", line)?;
    Ok(Value::Str(Path::new(&path).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default()))
}
pub fn builtin_chemin_sans_extension(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "chemin_sans_extension", line)?;
    Ok(Value::Str(Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
}
pub fn builtin_chemin_absolu(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "chemin_absolu", line)?;
    std::fs::canonicalize(&path)
        .map(|p| Value::Str(p.to_string_lossy().to_string()))
        .or(Ok(Value::Str(path)))
}
pub fn builtin_chemin_courant(_args: Vec<Value>, line: usize) -> FariResult<Value> {
    std::env::current_dir()
        .map(|p| Value::Str(p.to_string_lossy().to_string()))
        .map_err(|e| FariError::at(e.to_string(), line))
}

// ─── Octets ───────────────────────────────────────────────────────────────────

pub fn builtin_lire_octets(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "lire_octets", line)?;
    std::fs::read(&path).map(Value::Bytes)
        .map_err(|e| FariError::at(format!("lire_octets '{}': {}", path, e), line))
}
pub fn builtin_ecrire_octets(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "ecrire_octets", line)?;
    let bytes = match args.get(1) {
        Some(Value::Bytes(b)) => b.clone(),
        Some(v) => v.to_display().into_bytes(),
        None => vec![],
    };
    std::fs::write(&path, &bytes).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}

/// Refuse une valeur qui est ou contient des octets, pour `nom` qui l'écrit
/// dans un texte : il y aurait « Octets(4) » à la place du contenu.
pub(super) fn refuser_octets(v: &Value, nom: &str, line: usize) -> FariResult<()> {
    let Some((n, place)) = v.octets_contenus() else { return Ok(()) };
    let place = if place.is_empty() { place } else { format!(", à {place}") };
    Err(FariError::at(format!(
        "{nom}() : des octets ne s'écrivent pas dans un texte (Octets({n}){place}). Convertissez-les d'abord : \
         base64_encoder(o) garde leur contenu exact ; octets_vers_texte(o) convient si c'est du texte."), line))
}

// ─── CSV ──────────────────────────────────────────────────────────────────────

pub fn builtin_lire_csv(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "lire_csv", line)?;
    let has_header = args.get(1).map(|v| v.is_truthy()).unwrap_or(true);
    let sep = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| ",".to_string());
    let sep_char = sep.chars().next().unwrap_or(',');

    let content = std::fs::read_to_string(&path)
        .map_err(|e| FariError::at(format!("lire_csv '{}': {}", path, e), line))?;
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(has_header)
        .delimiter(sep_char as u8)
        .from_reader(content.as_bytes());

    let headers: Vec<String> = if has_header {
        rdr.headers().map_err(|e| FariError::at(e.to_string(), line))?
            .iter().map(|s| s.to_string()).collect()
    } else { vec![] };

    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| FariError::at(e.to_string(), line))?;
        if has_header {
            let mut m = IndexMap::new();
            for (h, v) in headers.iter().zip(rec.iter()) {
                m.insert(h.clone(), Value::Str(v.to_string()));
            }
            rows.push(Value::Dict(FariDict::nouveau(m)));
        } else {
            let row: Vec<Value> = rec.iter().map(|v| Value::Str(v.to_string())).collect();
            rows.push(Value::List(FariList::nouvelle(row)));
        }
    }
    Ok(Value::List(FariList::nouvelle(rows)))
}

pub fn builtin_ecrire_csv(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "ecrire_csv", line)?;
    let data = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().clone(),
        _ => return Err(FariError::at("ecrire_csv(): liste requise.", line)),
    };
    // Avant d'ouvrir le fichier, ce qui le vide.
    refuser_octets(&args[1], "ecrire_csv", line)?;
    let sep = args.get(2).map(|v| v.to_display()).unwrap_or_else(|| ",".to_string());
    let sep_char = sep.chars().next().unwrap_or(',');
    let mut wtr = csv::WriterBuilder::new().delimiter(sep_char as u8).from_path(&path)
        .map_err(|e| FariError::at(e.to_string(), line))?;
    let mut header_written = false;
    for row in &data {
        match row {
            Value::Dict(d) => {
                let b = d.0.verrou();
                if !header_written {
                    wtr.write_record(b.keys()).map_err(|e| FariError::at(e.to_string(), line))?;
                    header_written = true;
                }
                wtr.write_record(b.values().map(|v| v.to_display())).map_err(|e| FariError::at(e.to_string(), line))?;
            }
            Value::List(l) => {
                let record: Vec<String> = l.elements().iter().map(|v| v.to_display()).collect();
                wtr.write_record(&record).map_err(|e| FariError::at(e.to_string(), line))?;
            }
            _ => {}
        }
    }
    wtr.flush().map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}

// ─── JSON ─────────────────────────────────────────────────────────────────────

pub fn builtin_json_analyser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "json_analyser", line)?;
    let jv: serde_json::Value = serde_json::from_str(&s)
        .map_err(|e| FariError::at(format!("JSON invalide: {}", e), line))?;
    Ok(json_to_value(jv))
}

pub fn builtin_json_texte(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let pretty = args.get(1).map(|v| v.is_truthy()).unwrap_or(true);
    let v = args.into_iter().next().ok_or_else(|| FariError::at("json_texte(): argument requis.", line))?;
    let jv = value_to_json(v, "json_texte", line)?;
    let s = if pretty { serde_json::to_string_pretty(&jv) } else { serde_json::to_string(&jv) }
        .map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Str(s))
}
pub fn builtin_lire_json(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "lire_json", line)?;
    let content = std::fs::read_to_string(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    builtin_json_analyser(vec![Value::Str(content)], line)
}
pub fn builtin_ecrire_json(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "ecrire_json", line)?;
    let v = args.into_iter().nth(1).unwrap_or(Value::Null);
    let jv = value_to_json(v, "ecrire_json", line)?;
    let s = serde_json::to_string_pretty(&jv).map_err(|e| FariError::at(e.to_string(), line))?;
    std::fs::write(&path, s).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
pub fn builtin_valider_json(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = str_arg(&args, 0, "valider_json", line)?;
    Ok(Value::Bool(serde_json::from_str::<serde_json::Value>(&s).is_ok()))
}

pub fn json_to_value(jv: serde_json::Value) -> Value {
    match jv {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() { Value::Int(i) }
            else { Value::Float(n.as_f64().unwrap_or(0.0)) }
        }
        serde_json::Value::String(s) => Value::Str(s),
        serde_json::Value::Array(arr) => {
            Value::List(FariList::nouvelle(arr.into_iter().map(json_to_value).collect()))
        }
        serde_json::Value::Object(obj) => {
            let mut map = IndexMap::new();
            for (k, v) in obj { map.insert(k, json_to_value(v)); }
            Value::Dict(FariDict::nouveau(map))
        }
    }
}

/// La valeur en JSON, pour la fonction `nom`. Des octets sont refusés (voir
/// [`refuser_octets`]).
pub fn value_to_json(v: Value, nom: &str, line: usize) -> FariResult<serde_json::Value> {
    refuser_octets(&v, nom, line)?;
    Ok(vers_json(v))
}

fn vers_json(v: Value) -> serde_json::Value {
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Bool(b) => serde_json::Value::Bool(b),
        Value::Int(n) => serde_json::json!(n),
        Value::Float(f) => serde_json::json!(f),
        Value::Str(s) => serde_json::Value::String(s),
        Value::List(l) => serde_json::Value::Array(l.0.verrou().iter().cloned().map(vers_json).collect()),
        Value::Dict(d) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in d.0.verrou().iter() { obj.insert(k.clone(), vers_json(v.clone())); }
            serde_json::Value::Object(obj)
        }
        Value::Matrice(m) => {
            let m = m.0.verrou().clone();
            vers_json(crate::maths::matrice::vers_liste(&m))
        }
        Value::Grand(n) => serde_json::from_str(&n.to_string()).unwrap_or_else(|_| serde_json::Value::String(n.to_string())),
        other => serde_json::Value::String(other.to_display()),
    }
}

// ─── YAML ─────────────────────────────────────────────────────────────────────

pub fn builtin_lire_yaml(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = if Path::new(crate::paquet::chemin(&args.first().map(|v| v.to_display()).unwrap_or_default()).as_ref()).exists() {
        let path = chemin_lu(&args, 0, "lire_yaml", line)?;
        std::fs::read_to_string(&path).map_err(|e| FariError::at(e.to_string(), line))?
    } else {
        chemin_lu(&args, 0, "lire_yaml", line)?
    };
    let jv: serde_json::Value = serde_yaml::from_str(&s)
        .map_err(|e| FariError::at(format!("YAML invalide: {}", e), line))?;
    Ok(json_to_value(jv))
}

pub fn builtin_ecrire_yaml(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("ecrire_yaml(): argument requis.", line))?;
    let jv = value_to_json(v, "ecrire_yaml", line)?;
    let s = serde_yaml::to_string(&jv).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Str(s))
}

// ─── XML (simple) ─────────────────────────────────────────────────────────────

pub fn builtin_lire_xml(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let s = if args.first().map(|v| Path::new(crate::paquet::chemin(&v.to_display()).as_ref()).exists()).unwrap_or(false) {
        let path = chemin_lu(&args, 0, "lire_xml", line)?;
        std::fs::read_to_string(&path).map_err(|e| FariError::at(e.to_string(), line))?
    } else {
        chemin_lu(&args, 0, "lire_xml", line)?
    };
    // Simple XML to dict representation
    parse_xml_simple(&s, line)
}

fn parse_xml_simple(s: &str, _line: usize) -> FariResult<Value> {
    use quick_xml::events::Event;
    use quick_xml::Reader;
    let mut reader = Reader::from_str(s);
    let mut stack: Vec<(String, IndexMap<String, Value>)> = Vec::new();
    let mut current_text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = IndexMap::new();
                for attr in e.attributes().filter_map(|a| a.ok()) {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let v = String::from_utf8_lossy(&attr.value).to_string();
                    attrs.insert(format!("@{}", k), Value::Str(v));
                }
                stack.push((name, attrs));
                current_text.clear();
            }
            Ok(Event::Text(e)) => {
                current_text.push_str(&String::from_utf8_lossy(&e));
            }
            Ok(Event::End(_)) => {
                if let Some((name, mut attrs)) = stack.pop() {
                    if !current_text.trim().is_empty() {
                        attrs.insert("#text".to_string(), Value::Str(current_text.trim().to_string()));
                    }
                    current_text.clear();
                    let node = Value::Dict(FariDict::nouveau(attrs));
                    if let Some((_, parent_attrs)) = stack.last_mut() {
                        match parent_attrs.get_mut(&name) {
                            Some(Value::List(l)) => { l.0.verrou().push(node); }
                            Some(existing) => {
                                let prev = existing.clone();
                                *existing = Value::List(FariList::nouvelle(vec![prev, node]));
                            }
                            None => { parent_attrs.insert(name, node); }
                        }
                    } else {
                        let mut root = IndexMap::new();
                        root.insert("raison".to_string(), node);
                        return Ok(Value::Dict(FariDict::nouveau(root)));
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = IndexMap::new();
                for attr in e.attributes().filter_map(|a| a.ok()) {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let v = String::from_utf8_lossy(&attr.value).to_string();
                    attrs.insert(format!("@{}", k), Value::Str(v));
                }
                let node = Value::Dict(FariDict::nouveau(attrs));
                if let Some((_, parent_attrs)) = stack.last_mut() {
                    parent_attrs.insert(name, node);
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    Ok(Value::Dict(FariDict::nouveau(IndexMap::new())))
}

pub fn builtin_creer_xml(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let _s = str_arg(&args, 0, "creer_xml", line)?;
    builtin_lire_xml(args, line)
}

pub fn builtin_xml_vers_chaine(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("xml_vers_chaine(): argument requis.", line))?;
    Ok(Value::Str(v.to_display().to_string()))
}

// ─── Compression ──────────────────────────────────────────────────────────────

pub fn builtin_compresser_gzip(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use flate2::{Compression, write::GzEncoder};
    let data = match args.first() {
        Some(Value::Bytes(b)) => b.clone(),
        Some(v) => v.to_display().into_bytes(),
        None => return Err(FariError::at("compresser_gzip(): données requises.", line)),
    };
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&data).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Bytes(encoder.finish().map_err(|e| FariError::at(e.to_string(), line))?))
}

pub fn builtin_decompresser_gzip(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use flate2::read::GzDecoder;
    let data = match args.first() {
        Some(Value::Bytes(b)) => b.clone(),
        _ => return Err(FariError::at("decompresser_gzip(): octets requis.", line)),
    };
    let mut decoder = GzDecoder::new(&data[..]);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Bytes(out))
}

pub fn builtin_creer_zip(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "creer_zip", line)?;
    let files = match args.get(1) {
        Some(Value::List(l)) => l.elements().iter().map(|v| v.to_display()).collect::<Vec<_>>(),
        _ => return Err(FariError::at("creer_zip(): liste de fichiers requise.", line)),
    };
    let file = std::fs::File::create(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    for f in &files {
        zip.start_file(Path::new(f).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), opts)
            .map_err(|e| FariError::at(e.to_string(), line))?;
        let data = std::fs::read(f).map_err(|e| FariError::at(format!("creer_zip '{}': {}", f, e), line))?;
        zip.write_all(&data).map_err(|e| FariError::at(e.to_string(), line))?;
    }
    zip.finish().map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}

pub fn builtin_extraire_zip(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "extraire_zip", line)?;
    let dest = str_arg(&args, 1, "extraire_zip", line).unwrap_or_else(|_| ".".to_string());
    let file = std::fs::File::open(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| FariError::at(e.to_string(), line))?;
    archive.extract(&dest).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}

pub fn builtin_lister_zip(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "lister_zip", line)?;
    let file = std::fs::File::open(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| FariError::at(e.to_string(), line))?;
    let names: Vec<Value> = (0..archive.len())
        .filter_map(|i| archive.by_index_raw(i).ok().map(|f| Value::Str(f.name().to_string())))
        .collect();
    Ok(Value::List(FariList::nouvelle(names)))
}

// ─── HTTP ─────────────────────────────────────────────────────────────────────

/// Fichiers enregistrés par `telecharger(url, chemin)` : au plus 4 Gio.
const LIMITE_FICHIER: u64 = 4 * 1024 * 1024 * 1024;
/// Octets rendus par `telecharger_octets` : au plus 1 Gio (ils sont en mémoire).
const LIMITE_OCTETS: u64 = 1024 * 1024 * 1024;

/// Erreur d'une requête HTTP, dite en français avec l'adresse.
fn erreur_http(nom: &str, url: &str, e: ureq::Error, line: usize) -> FariError {
    let message = match e {
        ureq::Error::StatusCode(code) => {
            let sens = match code {
                400 => " (demande mal formée)",
                401 | 403 => " (accès refusé)",
                404 | 410 => " (introuvable)",
                429 => " (trop de demandes : réessayer plus tard)",
                500..=599 => " (erreur du serveur)",
                _ => "",
            };
            format!("{nom} : le serveur a répondu {code}{sens} pour {url}")
        }
        ureq::Error::BodyExceedsLimit(n) => format!("{nom} : la réponse de {url} dépasse {n} octets"),
        e => format!("{nom} : impossible de joindre {url} ({e})"),
    };
    FariError::at(message, line)
}

/// Texte de la page (`http_get(url)`, `telecharger(url)`).
fn page_en_texte(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    let url = str_arg(args, 0, nom, line)?;
    let response = crate::web::get(&url).call().map_err(|e| erreur_http(nom, &url, e, line))?;
    let body = crate::web::texte(response).map_err(|e| erreur_http(nom, &url, e, line))?;
    Ok(Value::Str(body))
}

pub fn builtin_http_get(args: Vec<Value>, line: usize) -> FariResult<Value> {
    page_en_texte("http_get", &args, line)
}

/// `telecharger(url)` rend le texte de la page (comme `http_get`) ;
/// `telecharger(url, chemin)` enregistre la réponse telle quelle, octet pour
/// octet, dans le fichier `chemin` et rend le nombre d'octets écrits. Le
/// fichier n'apparaît qu'une fois complet : un téléchargement interrompu ne
/// laisse pas de fichier tronqué.
pub fn builtin_telecharger(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if args.len() < 2 || matches!(args.get(1), Some(Value::Null)) {
        return page_en_texte("telecharger", &args, line);
    }
    let url = str_arg(&args, 0, "telecharger", line)?;
    let chemin = str_arg(&args, 1, "telecharger", line)?;
    let reponse = crate::web::get(&url).call().map_err(|e| erreur_http("telecharger", &url, e, line))?;
    let partiel = format!("{chemin}.partiel");
    let erreur_fichier = |e: std::io::Error| {
        let _ = std::fs::remove_file(&partiel);
        FariError::at(format!("telecharger : impossible d'écrire « {chemin} » ({e})"), line)
    };
    let mut fichier = std::fs::File::create(&partiel).map_err(erreur_fichier)?;
    let mut corps = reponse.into_body().into_with_config().limit(LIMITE_FICHIER).reader();
    let n = match std::io::copy(&mut corps, &mut fichier) {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&partiel);
            return Err(FariError::at(format!("telecharger : téléchargement de {url} interrompu ({e})"), line));
        }
    };
    fichier.sync_all().map_err(erreur_fichier)?;
    drop(fichier);
    std::fs::rename(&partiel, &chemin).map_err(erreur_fichier)?;
    Ok(Value::Int(n as i64))
}

/// `telecharger_octets(url)` : la réponse telle quelle, en octets (fichier
/// compressé, image, texte dans un autre encodage que l'UTF-8…).
pub fn builtin_telecharger_octets(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let url = str_arg(&args, 0, "telecharger_octets", line)?;
    let reponse = crate::web::get(&url).call().map_err(|e| erreur_http("telecharger_octets", &url, e, line))?;
    let octets = reponse.into_body().into_with_config().limit(LIMITE_OCTETS).read_to_vec()
        .map_err(|e| erreur_http("telecharger_octets", &url, e, line))?;
    Ok(Value::Bytes(octets))
}

pub fn builtin_http_post(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let url = str_arg(&args, 0, "http_post", line)?;
    // Des octets partent tels quels, toute autre valeur comme son affichage.
    let data = match args.get(1) {
        Some(Value::Bytes(b)) => b.clone(),
        Some(v) => {
            refuser_octets(v, "http_post", line)?;
            v.to_display().into_bytes()
        }
        None => Vec::new(),
    };
    let content_type = args.get(2).map(|v| v.to_display())
        .unwrap_or_else(|| "application/json".to_string());
    let response = crate::web::post(&url)
        .header("Content-Type", &content_type)
        .send(data.as_slice())
        .map_err(|e| erreur_http("http_post", &url, e, line))?;
    let body = crate::web::texte(response).map_err(|e| erreur_http("http_post", &url, e, line))?;
    Ok(Value::Str(body))
}

pub fn builtin_telecharger_json(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let url = str_arg(&args, 0, "telecharger_json", line)?;
    let response = crate::web::get(&url).call().map_err(|e| erreur_http("telecharger_json", &url, e, line))?;
    let body = crate::web::texte(response).map_err(|e| erreur_http("telecharger_json", &url, e, line))?;
    builtin_json_analyser(vec![Value::Str(body)], line)
}

// ─── SQL (base compatible SQLite, moteur Turso en Rust — voir crate::bd) ───────

pub fn builtin_ouvrir_bd(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = args.first().map(|v| v.to_display()).unwrap_or_else(|| ":memory:".to_string());
    let conn = crate::bd::ouvrir(&path)
        .map_err(|e| FariError::at(format!("ouvrir_bd '{}': {}", path, e), line))?;
    let id = interp.handle_next_id;
    interp.handle_next_id += 1;
    interp.db_connections.insert(id, conn);
    Ok(Value::Int(id))
}

pub fn builtin_fermer_bd(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let id = args.first().and_then(|v| v.to_int()).unwrap_or(0);
    interp.db_connections.remove(&id);
    Ok(Value::Null)
}

/// Paramètres SQL (`?1`, `?2`…) depuis des valeurs Fari.
fn params_sql(params: Vec<Value>) -> Vec<crate::bd::Valeur> {
    use crate::bd::Valeur;
    params.into_iter().map(|v| match v {
        Value::Int(n) => Valeur::Integer(n),
        Value::Float(f) => Valeur::Real(f),
        Value::Null => Valeur::Null,
        Value::Bytes(b) => Valeur::Blob(b),
        other => Valeur::Text(other.to_display()),
    }).collect()
}

pub fn builtin_executer_sql(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = args.first().and_then(|v| v.to_int()).unwrap_or(0);
    let sql = args.get(1).map(|v| v.to_display())
        .ok_or_else(|| FariError::at("executer_sql(): SQL requis.", line))?;
    let params = params_sql(args.into_iter().skip(2).collect());
    let conn = interp.db_connections.get(&id)
        .ok_or_else(|| FariError::at("executer_sql(): connexion invalide.", line))?;
    conn.executer(&sql, params)
        .map_err(|e| FariError::at(format!("SQL: {}", e), line))?;
    Ok(Value::Null)
}

pub fn builtin_requete_sql(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    use crate::bd::Valeur;
    let id = args.first().and_then(|v| v.to_int()).unwrap_or(0);
    let sql = args.get(1).map(|v| v.to_display())
        .ok_or_else(|| FariError::at("requete_sql(): SQL requis.", line))?;
    let params = params_sql(args.into_iter().skip(2).collect());
    let conn = interp.db_connections.get(&id)
        .ok_or_else(|| FariError::at("requete_sql(): connexion invalide.", line))?;
    let (noms, lignes) = conn.requete(&sql, params)
        .map_err(|e| FariError::at(format!("SQL: {}", e), line))?;
    let rows: Vec<Value> = lignes.into_iter().map(|ligne| {
        let m: IndexMap<String, Value> = noms.iter().cloned().zip(ligne.into_iter().map(|v| match v {
            Valeur::Null => Value::Null,
            Valeur::Integer(n) => Value::Int(n),
            Valeur::Real(f) => Value::Float(f),
            Valeur::Text(s) => Value::Str(s),
            Valeur::Blob(b) => Value::Bytes(b),
        })).collect();
        Value::Dict(FariDict::nouveau(m))
    }).collect();
    Ok(Value::List(FariList::nouvelle(rows)))
}

pub fn builtin_requete_une_sql(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let result = builtin_requete_sql(interp, args, line)?;
    match result {
        Value::List(l) => Ok(l.0.verrou().first().cloned().unwrap_or(Value::Null)),
        v => Ok(v),
    }
}

// ─── Config (TOML/JSON) ───────────────────────────────────────────────────────

pub fn builtin_config_creer(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Dict(FariDict::nouveau(IndexMap::new())))
}
pub fn builtin_config_charger(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = chemin_lu(&args, 0, "config_charger", line)?;
    let content = std::fs::read_to_string(&path).map_err(|e| FariError::at(e.to_string(), line))?;
    if path.ends_with(".toml") {
        let v: toml::Value = toml::from_str(&content).map_err(|e| FariError::at(e.to_string(), line))?;
        let jv: serde_json::Value = serde_json::to_value(&v).map_err(|e| FariError::at(e.to_string(), line))?;
        Ok(json_to_value(jv))
    } else {
        builtin_json_analyser(vec![Value::Str(content)], line)
    }
}
pub fn builtin_config_sauvegarder(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let path = str_arg(&args, 0, "config_sauvegarder", line)?;
    let v = args.into_iter().nth(1).unwrap_or(Value::Null);
    let jv = value_to_json(v, "config_sauvegarder", line)?;
    let s = serde_json::to_string_pretty(&jv).map_err(|e| FariError::at(e.to_string(), line))?;
    std::fs::write(&path, s).map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}
/// La clef d'un réglage, comme celle d'un dictionnaire (voir [`Value::clef`]).
fn clef_arg(args: &[Value], nom: &str, line: usize) -> FariResult<String> {
    args.get(1).map(Value::clef).ok_or_else(|| FariError::at(format!("{nom}(): argument texte requis."), line))
}

pub fn builtin_config_definir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let d = match args.first() {
        Some(Value::Dict(d)) => d.clone(),
        _ => return Err(FariError::at("config_definir(): config (dict) requise.", line)),
    };
    let key = clef_arg(&args, "config_definir", line)?;
    let val = args.into_iter().nth(2).unwrap_or(Value::Null);
    d.poser("config_definir", key, val).map_err(|e| e.with_line(line))?;
    Ok(Value::Null)
}
pub fn builtin_config_obtenir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let d = match args.first() {
        Some(Value::Dict(d)) => d.clone(),
        _ => return Err(FariError::at("config_obtenir(): config (dict) requise.", line)),
    };
    let key = clef_arg(&args, "config_obtenir", line)?;
    let default = args.into_iter().nth(2).unwrap_or(Value::Null);
    let found = d.0.verrou().get(&key).cloned();
    Ok(found.unwrap_or(default))
}
/// `nom` : `config_clefs`, ou `config_cles`, son ancien nom.
pub fn builtin_config_clefs(nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Some(Value::Dict(d)) = args.first() {
        let keys: Vec<Value> = d.0.verrou().keys().cloned().map(Value::Str).collect();
        Ok(Value::List(FariList::nouvelle(keys)))
    } else { Err(FariError::at(format!("{nom}(): config (dict) requise."), line)) }
}
