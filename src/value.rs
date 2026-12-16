use std::sync::Mutex;
use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use indexmap::IndexMap;

use crate::ast::{Expr, Stmt};
use crate::error::FariError;

/// Verrouille sans paniquer si un autre thread a paniqué en tenant le verrou.
pub trait Verrou<T> {
    fn verrou(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Verrou<T> for Mutex<T> {
    fn verrou(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

thread_local! {
    /// Cellules dont ce thread exécute `modifier` (verrou tenu).
    static EN_MODIFICATION: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Vrai si ce thread tient la cellule dans un `modifier` en cours : son verrou
/// n'est pas réentrant, il ne faut pas le reprendre.
pub fn en_modification(cell: &Arc<Mutex<Value>>) -> bool {
    let id = Arc::as_ptr(cell) as usize;
    EN_MODIFICATION.with(|m| m.borrow().contains(&id))
}

/// Marque la cellule « en modification » pour ce thread jusqu'à la fin de la garde.
pub struct GardeModification(());

impl GardeModification {
    pub fn new(cell: &Arc<Mutex<Value>>) -> Self {
        EN_MODIFICATION.with(|m| m.borrow_mut().push(Arc::as_ptr(cell) as usize));
        GardeModification(())
    }
}

impl Drop for GardeModification {
    fn drop(&mut self) {
        EN_MODIFICATION.with(|m| { m.borrow_mut().pop(); });
    }
}

#[derive(Clone, Debug)]
pub struct FariList(pub Arc<Mutex<Vec<Value>>>);

#[derive(Clone, Debug)]
pub struct FariDict(pub Arc<Mutex<IndexMap<String, Value>>>);

#[derive(Clone, Debug)]
pub struct FariSet(pub Arc<Mutex<IndexMap<String, Value>>>); // key=str(val), val=original

#[derive(Clone, Debug)]
pub struct FariQueue(pub Arc<Mutex<VecDeque<Value>>>);

#[derive(Clone, Debug)]
pub struct FariStack(pub Arc<Mutex<Vec<Value>>>);

#[derive(Clone, Debug)]
pub struct FariInstance {
    pub class_name: String,
    pub attrs: Arc<Mutex<IndexMap<String, Value>>>,
}

#[derive(Clone, Debug)]
pub struct FariFunc {
    pub name: String,
    pub params: Vec<String>,
    /// Annotation de type optionnelle par paramètre (même index que `params`).
    pub param_types: Vec<Option<String>>,
    pub defaults: IndexMap<String, Expr>,
    pub body: Vec<Stmt>,
    pub captured: IndexMap<String, Value>, // closure environment
}

/// Poignée d'un thread lancé par `fil(...)` : `JoinHandle` récupérable une fois
/// (mis à `None` par `attendre`). `Arc<Mutex<Option<…>>>` pour rester `Clone` + `Send`.
pub type FariFil = Arc<Mutex<Option<std::thread::JoinHandle<Result<Value, FariError>>>>>;

#[derive(Clone, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(FariList),
    Dict(FariDict),
    Set(FariSet),
    Queue(FariQueue),
    Stack(FariStack),
    Instance(FariInstance),
    Func(Arc<FariFunc>),
    Bytes(Vec<u8>),
    /// Cellule mutable **partagée entre threads** (`partage(v)`).
    Cellule(Arc<Mutex<Value>>),
    /// Poignée de thread (`fil(...)`), attendue par `attendre(...)`.
    Fil(FariFil),
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.0.verrou().is_empty(),
            Value::Dict(d) => !d.0.verrou().is_empty(),
            Value::Set(s) => !s.0.verrou().is_empty(),
            Value::Queue(q) => !q.0.verrou().is_empty(),
            Value::Stack(s) => !s.0.verrou().is_empty(),
            Value::Bytes(b) => !b.is_empty(),
            _ => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "noient",
            Value::Bool(_) => "bool",
            Value::Int(_) => "entier",
            Value::Float(_) => "reel",
            Value::Str(_) => "texte",
            Value::List(_) => "liste",
            Value::Dict(_) => "dict",
            Value::Set(_) => "ensemble",
            Value::Queue(_) => "file",
            Value::Stack(_) => "pile",
            Value::Instance(_) => "instance",
            Value::Func(_) => "savir",
            Value::Bytes(_) => "octets",
            Value::Cellule(_) => "cellule",
            Value::Fil(_) => "fil",
        }
    }

    pub fn to_display(&self) -> String {
        match self {
            Value::Null => "nul".to_string(),
            Value::Bool(true) => "vrai".to_string(),
            Value::Bool(false) => "faux".to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => {
                if !f.is_finite() { return format!("{}", f); }
                if f.fract() == 0.0 { return format!("{:.1}", f); }
                // Limit to 10 significant digits and trim trailing zeros
                let s = format!("{:.10}", f);
                let s = s.trim_end_matches('0');
                let s = s.trim_end_matches('.');
                if s.is_empty() || s == "-" { "0.0".to_string() } else { s.to_string() }
            }
            Value::Str(s) => s.clone(),
            Value::List(l) => {
                let items: Vec<String> = l.0.verrou().iter().map(|v| v.to_repr()).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Dict(d) => {
                let items: Vec<String> = d.0.verrou().iter()
                    .map(|(k, v)| format!("{}: {}", k, v.to_repr()))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Set(s) => {
                let items: Vec<String> = s.0.verrou().values().map(|v| v.to_repr()).collect();
                format!("Ensemble([{}])", items.join(", "))
            }
            Value::Queue(q) => {
                let items: Vec<String> = q.0.verrou().iter().map(|v| v.to_repr()).collect();
                format!("File([{}])", items.join(", "))
            }
            Value::Stack(s) => {
                let items: Vec<String> = s.0.verrou().iter().map(|v| v.to_repr()).collect();
                format!("Pile([{}])", items.join(", "))
            }
            Value::Instance(inst) => {
                let attrs: Vec<String> = inst.attrs.verrou().iter()
                    .filter(|(k, _)| !matches!(k.as_str(), "creer" | "soi"))
                    .map(|(k, v)| format!("{}={}", k, v.to_repr()))
                    .collect();
                format!("<{} {}>", inst.class_name, attrs.join(", "))
            }
            Value::Func(_) => "<savir>".to_string(),
            Value::Bytes(b) => format!("Octets({})", b.len()),
            // Dans sa propre `modifier`, la cellule est verrouillée par ce thread.
            Value::Cellule(c) if en_modification(c) => "Cellule(<en modification>)".to_string(),
            // Tenue par un fil qui attend celui-ci : même affichage.
            Value::Cellule(c) => match crate::attente::verrouiller_cellule(c) {
                Some(v) => format!("Cellule({})", v.to_repr()),
                None => "Cellule(<en modification>)".to_string(),
            },
            Value::Fil(_) => "<fil>".to_string(),
        }
    }

    pub fn to_repr(&self) -> String {
        match self {
            Value::Str(s) => format!("\"{}\"", s.replace('"', "\\\"")),
            _ => self.to_display(),
        }
    }

    pub fn to_number(&self) -> Option<f64> {
        match self {
            Value::Int(n) => Some(*n as f64),
            Value::Float(f) => Some(*f),
            Value::Str(s) => s.trim().parse::<f64>().ok(),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            _ => None,
        }
    }

    pub fn to_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            Value::Float(f) => Some(*f as i64),
            Value::Str(s) => s.trim().parse::<i64>().ok()
                .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
            Value::Bool(b) => Some(if *b { 1 } else { 0 }),
            _ => None,
        }
    }

    pub fn add(&self, other: &Value) -> Result<Value, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 + b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + *b as f64)),
            (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{}{}", a, b))),
            (Value::Str(a), b) => Ok(Value::Str(format!("{}{}", a, b.to_display()))),
            (a, Value::Str(b)) => Ok(Value::Str(format!("{}{}", a.to_display(), b))),
            (Value::List(a), Value::List(b)) => {
                let mut result = a.0.verrou().clone();
                result.extend(b.0.verrou().clone());
                Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
            }
            _ => Err(FariError::new(format!("Opération '+' invalide entre {} et {}", self.type_name(), other.type_name()))),
        }
    }

    pub fn sub(&self, other: &Value) -> Result<Value, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a - b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 - b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a - *b as f64)),
            _ => Err(FariError::new(format!("Opération '-' invalide entre {} et {}", self.type_name(), other.type_name()))),
        }
    }

    pub fn mul(&self, other: &Value) -> Result<Value, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a * b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(*a as f64 * b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a * *b as f64)),
            (Value::Str(s), Value::Int(n)) | (Value::Int(n), Value::Str(s)) => {
                // `n` négatif casté brut en `usize` explosait `String::repeat`
                // (« capacity overflow », ex. `"ab" * -1`) — cohérent avec la
                // méthode `.repeter()` (`methods.rs`) qui borne déjà à `.max(0)`.
                Ok(Value::Str(s.repeat((*n).max(0) as usize)))
            }
            (Value::List(l), Value::Int(n)) => {
                let orig = l.0.verrou().clone();
                let mut result = Vec::new();
                for _ in 0..*n { result.extend(orig.clone()); }
                Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
            }
            _ => Err(FariError::new(format!("Opération '*' invalide entre {} et {}", self.type_name(), other.type_name()))),
        }
    }

    pub fn div(&self, other: &Value) -> Result<Value, FariError> {
        let b = other.to_number().ok_or_else(|| FariError::new("Division: nombre requis"))?;
        if b == 0.0 { return Err(FariError::new("Division par zéro.")); }
        let a = self.to_number().ok_or_else(|| FariError::new("Division: nombre requis"))?;
        Ok(Value::Float(a / b))
    }

    pub fn floor_div(&self, other: &Value) -> Result<Value, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => {
                let (a, b) = (*a, *b);
                if b == 0 { return Err(FariError::new("Division entière par zéro.")); }
                // Division plancher : quotient tronqué, ajusté de -1 quand la
                // division n'est pas exacte et que les signes diffèrent
                // (floor(a/b)). Cohérente avec `modulo` ci-dessous.
                let q = a / b;
                let r = a % b;
                let q = if r != 0 && (r < 0) != (b < 0) { q - 1 } else { q };
                Ok(Value::Int(q))
            }
            _ => {
                let b = other.to_number().ok_or_else(|| FariError::new("//: nombre requis"))?;
                if b == 0.0 { return Err(FariError::new("Division entière par zéro.")); }
                let a = self.to_number().ok_or_else(|| FariError::new("//: nombre requis"))?;
                Ok(Value::Int((a / b).floor() as i64))
            }
        }
    }

    pub fn modulo(&self, other: &Value) -> Result<Value, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => {
                let (a, b) = (*a, *b);
                if b == 0 { return Err(FariError::new("Modulo par zéro.")); }
                // Modulo plancher : le reste a le signe du diviseur, de sorte
                // que `a == (a // b) * b + (a % b)`.
                let r = a % b;
                let r = if r != 0 && (r < 0) != (b < 0) { r + b } else { r };
                Ok(Value::Int(r))
            }
            _ => {
                let b = other.to_number().ok_or_else(|| FariError::new("%: nombre requis"))?;
                if b == 0.0 { return Err(FariError::new("Modulo par zéro.")); }
                let a = self.to_number().ok_or_else(|| FariError::new("%: nombre requis"))?;
                let r = a % b;
                let r = if r != 0.0 && (r < 0.0) != (b < 0.0) { r + b } else { r };
                Ok(Value::Float(r))
            }
        }
    }

    pub fn pow(&self, other: &Value) -> Result<Value, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) if *b >= 0 => Ok(Value::Int(a.pow(*b as u32))),
            _ => {
                let a = self.to_number().ok_or_else(|| FariError::new("**: nombre requis"))?;
                let b = other.to_number().ok_or_else(|| FariError::new("**: nombre requis"))?;
                Ok(Value::Float(a.powf(b)))
            }
        }
    }

    pub fn neg(&self) -> Result<Value, FariError> {
        match self {
            Value::Int(n) => Ok(Value::Int(-n)),
            Value::Float(f) => Ok(Value::Float(-f)),
            _ => Err(FariError::new(format!("Négation impossible sur {}", self.type_name()))),
        }
    }

    pub fn compare_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
            (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Int(b)) => (*a as i64) == *b,
            (Value::Int(a), Value::Bool(b)) => *a == (*b as i64),
            (Value::Bytes(a), Value::Bytes(b)) => a == b,
            // Égalité structurelle des séquences (liste / file / pile, comparables entre elles).
            // `Arc::ptr_eq` : même objet → égal, ET évite un double-verrou (Mutex non ré-entrant).
            (Value::List(a), Value::List(b)) => Arc::ptr_eq(&a.0, &b.0) || seq_eq(&a.0.verrou(), &b.0.verrou()),
            (Value::Stack(a), Value::Stack(b)) => Arc::ptr_eq(&a.0, &b.0) || seq_eq(&a.0.verrou(), &b.0.verrou()),
            (Value::Queue(a), Value::Queue(b)) => Arc::ptr_eq(&a.0, &b.0) || {
                let (a, b) = (a.0.verrou(), b.0.verrou());
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.compare_eq(y))
            },
            // Égalité structurelle des dicts : mêmes clés, mêmes valeurs (ordre indifférent)
            (Value::Dict(a), Value::Dict(b)) => Arc::ptr_eq(&a.0, &b.0) || {
                let (a, b) = (a.0.verrou(), b.0.verrou());
                a.len() == b.len()
                    && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| v.compare_eq(w)))
            },
            // Égalité d'ensembles : mêmes éléments (les clés encodent str(val))
            (Value::Set(a), Value::Set(b)) => Arc::ptr_eq(&a.0, &b.0) || {
                let (a, b) = (a.0.verrou(), b.0.verrou());
                a.len() == b.len() && a.keys().all(|k| b.contains_key(k))
            },
            // Instances sans __egal__ : égalité d'identité (même objet)
            (Value::Instance(a), Value::Instance(b)) => Arc::ptr_eq(&a.attrs, &b.attrs),
            // Fonctions : égalité d'identité
            (Value::Func(a), Value::Func(b)) => Arc::ptr_eq(a, b),
            // Cellules partagées / fils : égalité d'identité (même objet)
            (Value::Cellule(a), Value::Cellule(b)) => Arc::ptr_eq(a, b),
            (Value::Fil(a), Value::Fil(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    pub fn compare_lt(&self, other: &Value) -> Result<bool, FariError> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Ok(a < b),
            (Value::Float(a), Value::Float(b)) => Ok(a < b),
            (Value::Int(a), Value::Float(b)) => Ok((*a as f64) < *b),
            (Value::Float(a), Value::Int(b)) => Ok(*a < (*b as f64)),
            (Value::Bool(a), Value::Bool(b)) => Ok(!a & b),
            (Value::Str(a), Value::Str(b)) => Ok(a < b),
            // Comparaison lexicographique des séquences (comme Python).
            // Même objet → pas « < » (et évite un double-verrou non ré-entrant).
            (Value::List(a), Value::List(b)) => if Arc::ptr_eq(&a.0, &b.0) { Ok(false) } else { seq_lt(&a.0.verrou(), &b.0.verrou()) },
            (Value::Stack(a), Value::Stack(b)) => if Arc::ptr_eq(&a.0, &b.0) { Ok(false) } else { seq_lt(&a.0.verrou(), &b.0.verrou()) },
            _ => Err(FariError::new(format!("Comparaison '<' invalide entre {} et {}", self.type_name(), other.type_name()))),
        }
    }

    pub fn index_get(&self, idx: &Value) -> Result<Value, FariError> {
        match self {
            Value::List(l) => {
                let list = l.0.verrou();
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let real_i = if raw < 0 { list.len() as i64 + raw } else { raw - 1 };
                list.get(real_i as usize).cloned()
                    .ok_or_else(|| FariError::new(format!("Index {} hors bornes.", idx.to_display())))
            }
            Value::Str(s) => {
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let chars: Vec<char> = s.chars().collect();
                let real_i = if raw < 0 { chars.len() as i64 + raw } else { raw - 1 };
                chars.get(real_i as usize)
                    .map(|c| Value::Str(c.to_string()))
                    .ok_or_else(|| FariError::new(format!("Index {} hors bornes.", idx.to_display())))
            }
            Value::Dict(d) => {
                let key = idx.to_display();
                d.0.verrou().get(&key).cloned()
                    .ok_or_else(|| FariError::new(format!("Clé '{}' introuvable.", key)))
            }
            _ => Err(FariError::new(format!("'{}' n'est pas indexable.", self.type_name()))),
        }
    }

    pub fn index_set(&self, idx: &Value, val: Value) -> Result<(), FariError> {
        match self {
            Value::List(l) => {
                let mut list = l.0.verrou();
                let raw = idx.to_int().ok_or_else(|| FariError::new("Index doit être un entier"))?;
                let real_i = if raw < 0 { list.len() as i64 + raw } else { raw - 1 };
                let len = list.len();
                *list.get_mut(real_i as usize)
                    .ok_or_else(|| FariError::new(format!("Index {} hors bornes (longueur {}).", idx.to_display(), len)))? = val;
                Ok(())
            }
            Value::Dict(d) => {
                d.0.verrou().insert(idx.to_display(), val);
                Ok(())
            }
            _ => Err(FariError::new(format!("'{}' n'est pas indexable.", self.type_name()))),
        }
    }

    pub fn deep_clone(&self) -> Value {
        match self {
            Value::List(l) => Value::List(FariList(Arc::new(Mutex::new(
                l.0.verrou().iter().map(|v| v.deep_clone()).collect()
            )))),
            Value::Dict(d) => Value::Dict(FariDict(Arc::new(Mutex::new(
                d.0.verrou().iter().map(|(k, v)| (k.clone(), v.deep_clone())).collect()
            )))),
            Value::Set(s) => Value::Set(FariSet(Arc::new(Mutex::new(
                s.0.verrou().iter().map(|(k, v)| (k.clone(), v.deep_clone())).collect()
            )))),
            Value::Instance(inst) => Value::Instance(FariInstance {
                class_name: inst.class_name.clone(),
                attrs: Arc::new(Mutex::new(
                    inst.attrs.verrou().iter().map(|(k, v)| (k.clone(), v.deep_clone())).collect()
                )),
            }),
            other => other.clone(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_display())
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.compare_eq(other)
    }
}

/// Égalité élément par élément de deux séquences.
fn seq_eq(a: &[Value], b: &[Value]) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.compare_eq(y))
}

/// Comparaison lexicographique « a < b » de deux séquences (sémantique Python).
fn seq_lt(a: &[Value], b: &[Value]) -> Result<bool, FariError> {
    for (x, y) in a.iter().zip(b.iter()) {
        if x.compare_eq(y) { continue; }
        return x.compare_lt(y);
    }
    // Préfixe commun : la plus courte est « inférieure »
    Ok(a.len() < b.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_texte_multiplicateur_negatif_ne_panique_pas() {
        // Panique avant correction (« capacity overflow » dans String::repeat).
        let r = Value::Str("ab".to_string()).mul(&Value::Int(-1)).expect("ne doit pas paniquer");
        assert!(matches!(r, Value::Str(ref s) if s.is_empty()));
    }

    #[test]
    fn mul_texte_multiplicateur_positif_ok() {
        let r = Value::Str("ab".to_string()).mul(&Value::Int(3)).expect("valide");
        assert!(matches!(r, Value::Str(ref s) if s == "ababab"));
    }
}
