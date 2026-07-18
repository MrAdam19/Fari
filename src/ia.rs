//! Agents IA — appel du modèle Claude (Anthropic Messages API) depuis un
//! script Fari, en HTTP brut via `ureq` (pas de SDK officiel Rust, déjà la
//! dépendance HTTP unique du projet — cf. `src/activitypub/delivery.rs`).
//!
//! **Tier 1** (`ia_demander`) : un appel simple, retourne le texte de la
//! réponse.
//!
//! **Tier 2** (`ia_agent`) : boucle agentique (tool use). Les « outils »
//! sont des fonctions Fari ordinaires, rappelées depuis Rust via
//! `Interpreter::call_user_func` — exactement le même pattern que
//! `filtrer`/`cartographier` (`src/builtins/algo.rs`) et `gui_fenetre`
//! (`src/gui.rs`), aucun mécanisme nouveau.

use std::env;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value as Json};

use crate::builtins::io::{json_to_value, value_to_json};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{FariFunc, Value};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";
const MODELE_DEFAUT: &str = "claude-opus-4-8";
const MAX_JETONS_DEFAUT: i64 = 4096;
const MAX_ITERATIONS_DEFAUT: i64 = 10;
/// Les réponses LLM peuvent prendre du temps — bien plus que le timeout de
/// 8s utilisé pour les requêtes ActivityPub (`delivery.rs`).
const TIMEOUT: Duration = Duration::from_secs(120);

fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument {} (texte) requis.", fname, i + 1), line))
}

fn cle_api(line: usize) -> FariResult<String> {
    env::var("ANTHROPIC_API_KEY").map_err(|_| FariError::at(
        "ANTHROPIC_API_KEY : variable d'environnement manquante (clé API Anthropic requise pour ia_demander/ia_agent).",
        line,
    ))
}

/// Lit les options communes (`systeme`, `modele`, `max_jetons`, `reflexion`)
/// depuis un dict Fari optionnel — pur, sans effet de bord.
struct Options {
    systeme: Option<String>,
    modele: String,
    max_jetons: i64,
    reflexion: bool,
    max_iterations: i64,
}

fn lire_options(args: &[Value], idx: usize) -> Options {
    let dict = match args.get(idx) {
        Some(Value::Dict(d)) => Some(d.0.lock().unwrap().clone()),
        _ => None,
    };
    let get = |cle: &str| dict.as_ref().and_then(|d| d.get(cle).cloned());
    Options {
        systeme: get("systeme").map(|v| v.to_display()),
        modele: get("modele").map(|v| v.to_display()).unwrap_or_else(|| MODELE_DEFAUT.to_string()),
        max_jetons: match get("max_jetons") { Some(Value::Int(n)) => n, _ => MAX_JETONS_DEFAUT },
        reflexion: matches!(get("reflexion"), Some(v) if v.is_truthy()),
        max_iterations: match get("max_iterations") { Some(Value::Int(n)) => n, _ => MAX_ITERATIONS_DEFAUT },
    }
}

fn corps_base(opts: &Options, messages: Json, tools: Option<Json>) -> Json {
    let mut corps = json!({
        "model": opts.modele,
        "max_tokens": opts.max_jetons,
        "messages": messages,
    });
    if let Some(s) = &opts.systeme {
        corps["system"] = json!(s);
    }
    if opts.reflexion {
        corps["thinking"] = json!({"type": "adaptive"});
    }
    if let Some(t) = tools {
        corps["tools"] = t;
    }
    corps
}

/// POST vers l'API Messages, avec parsing d'un éventuel corps d'erreur JSON
/// pour un message clair plutôt que l'erreur `ureq` brute.
fn appeler_api(corps: &Json, line: usize) -> FariResult<Json> {
    let cle = cle_api(line)?;
    let corps_str = serde_json::to_string(corps).map_err(|e| FariError::at(e.to_string(), line))?;
    let requete = ureq::post(API_URL)
        .set("x-api-key", &cle)
        .set("anthropic-version", ANTHROPIC_VERSION)
        .set("Content-Type", "application/json")
        .timeout(TIMEOUT)
        .send_string(&corps_str);
    let reponse = match requete {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => {
            let corps_erreur: Json = r.into_json().unwrap_or(Json::Null);
            let message = corps_erreur["error"]["message"].as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "requête refusée par l'API Anthropic.".to_string());
            return Err(FariError::at(format!("ia_demander/ia_agent : {}", message), line));
        }
        Err(e) => return Err(FariError::at(format!("appel API Anthropic : {}", e), line)),
    };
    reponse.into_json::<Json>().map_err(|e| FariError::at(e.to_string(), line))
}

fn verifier_refus(reponse: &Json, line: usize) -> FariResult<()> {
    if reponse["stop_reason"].as_str() == Some("refusal") {
        let categorie = reponse["stop_details"]["category"].as_str().unwrap_or("inconnue");
        let explication = reponse["stop_details"]["explanation"].as_str().unwrap_or("");
        return Err(FariError::at(
            format!("le modèle a refusé la requête (catégorie : {}). {}", categorie, explication),
            line,
        ));
    }
    Ok(())
}

fn extraire_texte(reponse: &Json) -> String {
    reponse["content"].as_array()
        .map(|blocs| blocs.iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"))
        .unwrap_or_default()
}

pub fn ia_demander(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let prompt = str_arg(&args, 0, "ia_demander", line)?;
    let opts = lire_options(&args, 1);
    let messages = json!([{"role": "user", "content": prompt}]);
    let corps = corps_base(&opts, messages, None);
    let reponse = appeler_api(&corps, line)?;
    verifier_refus(&reponse, line)?;
    Ok(Value::Str(extraire_texte(&reponse)))
}

struct ToolSpec {
    nom: String,
    description: String,
    schema: Json,
    fonction: Arc<FariFunc>,
}

/// Parsing déclaratif liste-de-dicts → outils typés — pur, testable sans
/// appel réseau, sur le modèle de `parse_field_specs`/`parse_widget_specs`
/// (`src/gui.rs`).
fn parse_outils(outils: &Value, line: usize) -> FariResult<Vec<ToolSpec>> {
    let Value::List(list) = outils else {
        return Err(FariError::at("ia_agent(): 'outils' doit être une liste de dicts.", line));
    };
    let items = list.0.lock().unwrap().clone();
    items.iter().map(|item| {
        let Value::Dict(d) = item else {
            return Err(FariError::at("ia_agent(): chaque outil doit être un dict {nom, description, schema, fonction}.", line));
        };
        let d = d.0.lock().unwrap();
        let nom = d.get("nom").map(|v| v.to_display())
            .ok_or_else(|| FariError::at("ia_agent(): outil sans 'nom'.", line))?;
        let description = d.get("description").map(|v| v.to_display())
            .ok_or_else(|| FariError::at(format!("ia_agent(): outil '{}' sans 'description'.", nom), line))?;
        let schema = match d.get("schema") {
            Some(v) => value_to_json(v.clone()),
            None => return Err(FariError::at(format!("ia_agent(): outil '{}' sans 'schema'.", nom), line)),
        };
        let fonction = match d.get("fonction") {
            Some(Value::Func(f)) => f.clone(),
            _ => return Err(FariError::at(format!("ia_agent(): outil '{}' sans 'fonction' (fonction Fari requise).", nom), line)),
        };
        Ok(ToolSpec { nom, description, schema, fonction })
    }).collect()
}

fn outils_vers_json(outils: &[ToolSpec]) -> Json {
    Json::Array(outils.iter().map(|o| json!({
        "name": o.nom,
        "description": o.description,
        "input_schema": o.schema,
    })).collect())
}

pub fn ia_agent(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let prompt = str_arg(&args, 0, "ia_agent", line)?;
    let outils_val = args.get(1)
        .ok_or_else(|| FariError::at("ia_agent(): 'outils' (liste de dicts) requis.", line))?;
    let outils = parse_outils(outils_val, line)?;
    let opts = lire_options(&args, 2);
    let tools_json = outils_vers_json(&outils);

    let mut messages: Vec<Json> = vec![json!({"role": "user", "content": prompt})];

    for _ in 0..opts.max_iterations {
        let corps = corps_base(&opts, Json::Array(messages.clone()), Some(tools_json.clone()));
        let reponse = appeler_api(&corps, line)?;
        verifier_refus(&reponse, line)?;

        let content = reponse["content"].clone();
        messages.push(json!({"role": "assistant", "content": content}));

        if reponse["stop_reason"].as_str() != Some("tool_use") {
            return Ok(Value::Str(extraire_texte(&reponse)));
        }

        let mut resultats = Vec::new();
        for bloc in content.as_array().cloned().unwrap_or_default() {
            if bloc["type"] != "tool_use" {
                continue;
            }
            let nom_outil = bloc["name"].as_str().unwrap_or_default();
            let outil = outils.iter().find(|o| o.nom == nom_outil)
                .ok_or_else(|| FariError::at(format!("ia_agent(): le modèle a appelé l'outil inconnu '{}'.", nom_outil), line))?;
            let arguments = json_to_value(bloc["input"].clone());
            let resultat = interp.call_user_func(&outil.fonction, vec![arguments], line)?;
            let resultat_json = serde_json::to_string(&value_to_json(resultat)).unwrap_or_default();
            resultats.push(json!({
                "type": "tool_result",
                "tool_use_id": bloc["id"],
                "content": resultat_json,
            }));
        }
        messages.push(json!({"role": "user", "content": resultats}));
    }

    Err(FariError::at(
        format!("ia_agent(): nombre maximal d'itérations atteint ({}) sans réponse finale.", opts.max_iterations),
        line,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{FariDict, FariList};
    use indexmap::IndexMap;
    use std::sync::Mutex;

    fn dict_field(pairs: &[(&str, Value)]) -> Value {
        let mut m = IndexMap::new();
        for (k, v) in pairs { m.insert(k.to_string(), v.clone()); }
        Value::Dict(FariDict(Arc::new(Mutex::new(m))))
    }

    fn dummy_func() -> Value {
        Value::Func(Arc::new(FariFunc {
            name: "f".to_string(),
            params: vec![],
            param_types: vec![],
            defaults: IndexMap::new(),
            body: vec![],
            captured: IndexMap::new(),
        }))
    }

    #[test]
    fn extraire_texte_concatene_les_blocs_texte_et_ignore_thinking() {
        let reponse = json!({
            "content": [
                {"type": "thinking", "thinking": "..."},
                {"type": "text", "text": "Bonjour"},
                {"type": "text", "text": "le monde"}
            ]
        });
        assert_eq!(extraire_texte(&reponse), "Bonjour\nle monde");
    }

    #[test]
    fn verifier_refus_declenche_sur_refusal() {
        let reponse = json!({"stop_reason": "refusal", "stop_details": {"category": "cyber", "explanation": "non."}});
        assert!(verifier_refus(&reponse, 0).is_err());
    }

    #[test]
    fn verifier_refus_ne_declenche_pas_sur_end_turn() {
        let reponse = json!({"stop_reason": "end_turn"});
        assert!(verifier_refus(&reponse, 0).is_ok());
    }

    #[test]
    fn parse_outils_valide() {
        let outils = Value::List(FariList(Arc::new(Mutex::new(vec![
            dict_field(&[
                ("nom", Value::Str("addition".into())),
                ("description", Value::Str("Additionne deux nombres".into())),
                ("schema", dict_field(&[("type", Value::Str("object".into()))])),
                ("fonction", dummy_func()),
            ]),
        ]))));
        let specs = parse_outils(&outils, 0).expect("parsing valide");
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].nom, "addition");
        assert_eq!(specs[0].schema["type"], "object");
    }

    #[test]
    fn parse_outils_sans_nom_erreur() {
        let outils = Value::List(FariList(Arc::new(Mutex::new(vec![
            dict_field(&[("description", Value::Str("x".into()))]),
        ]))));
        assert!(parse_outils(&outils, 0).is_err());
    }

    #[test]
    fn parse_outils_sans_fonction_erreur() {
        let outils = Value::List(FariList(Arc::new(Mutex::new(vec![
            dict_field(&[
                ("nom", Value::Str("x".into())),
                ("description", Value::Str("x".into())),
                ("schema", dict_field(&[("type", Value::Str("object".into()))])),
            ]),
        ]))));
        assert!(parse_outils(&outils, 0).is_err());
    }

    #[test]
    fn parse_outils_sans_schema_erreur() {
        let outils = Value::List(FariList(Arc::new(Mutex::new(vec![
            dict_field(&[
                ("nom", Value::Str("x".into())),
                ("description", Value::Str("x".into())),
                ("fonction", dummy_func()),
            ]),
        ]))));
        assert!(parse_outils(&outils, 0).is_err());
    }

    #[test]
    fn outils_vers_json_produit_input_schema() {
        let outils = vec![ToolSpec {
            nom: "addition".to_string(),
            description: "Additionne".to_string(),
            schema: json!({"type": "object", "properties": {"a": {"type": "integer"}}}),
            fonction: match dummy_func() { Value::Func(f) => f, _ => unreachable!() },
        }];
        let j = outils_vers_json(&outils);
        assert_eq!(j[0]["name"], "addition");
        assert_eq!(j[0]["input_schema"]["type"], "object");
    }
}
