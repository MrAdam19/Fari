//! Agents IA — appel du modèle Claude (Anthropic Messages API) depuis un
//! script Fari, en HTTP brut via `crate::web` (pas de SDK officiel Rust, déjà la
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
//!
//! **Tier 3** (`ia_creer_agent`/`ia_envoyer`) : agents persistants (poignée
//! `i64`, même schéma que `Interpreter.tcp_streams`/`db_connections`) dont
//! l'historique de conversation survit entre plusieurs appels. Aucune
//! primitive « multi-agent » séparée : un outil Fari d'un agent A peut
//! appeler `ia_envoyer(agent_b, message)` — la communication inter-agents
//! tombe entièrement de la composition (réentrance normale de
//! l'interpréteur, séquentielle sur un seul thread, comme n'importe quel
//! appel de fonction Fari imbriqué).

use crate::value::Verrou as _;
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
const MODELE_DEFAUT: &str = "claude-opus-5-6";
/// Effort envoyé à `MODELE_DEFAUT` quand le script n'en choisit pas : sans
/// lui, l'API appliquerait `medium` à Claude Opus 5.6.
const EFFORT_DEFAUT: &str = "high";
/// La réflexion compte dans cette limite : 4096 coupait trop facilement une
/// question difficile. Seuls les jetons produits sont facturés.
const MAX_JETONS_DEFAUT: i64 = 16000;
const MAX_ITERATIONS_DEFAUT: i64 = 10;
/// Les réponses LLM peuvent prendre du temps, d'autant plus que
/// `max_jetons` est grand. Ne vaut que pour l'API Anthropic : ActivityPub
/// garde son délai de 8 secondes (`delivery.rs`).
const TIMEOUT: Duration = Duration::from_secs(10 * 60);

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

/// Lit les options communes (`systeme`, `modele`, `max_jetons`, `reflexion`,
/// `effort`, `max_iterations`) depuis un dict Fari optionnel — sans effet de
/// bord ; seule une valeur d'`effort` inconnue est une erreur.
struct Options {
    systeme: Option<String>,
    modele: String,
    max_jetons: i64,
    reflexion: bool,
    /// Valeur d'API (`low` … `max`) ; `None` : défaut du modèle.
    effort: Option<&'static str>,
    max_iterations: i64,
}

/// Niveaux d'effort : nom français (Fari) → valeur de l'API
/// (`output_config.effort`). Les noms de l'API sont aussi acceptés.
const EFFORTS: [(&str, &str); 5] = [
    ("bas", "low"),
    ("moyen", "medium"),
    ("haut", "high"),
    ("tres_haut", "xhigh"),
    ("max", "max"),
];

/// Valeur d'API d'un niveau d'effort écrit en français ou en anglais
/// (casse, accents et espaces tolérés : « Très haut » = `tres_haut`).
fn effort_api(texte: &str) -> Option<&'static str> {
    let t: String = texte.trim().to_lowercase()
        .replace(['é', 'è', 'ê'], "e")
        .replace([' ', '-'], "_");
    EFFORTS.iter().find(|(fr, api)| t == *fr || t == *api).map(|(_, api)| *api)
}

fn lire_options(args: &[Value], idx: usize, line: usize) -> FariResult<Options> {
    let dict = match args.get(idx) {
        Some(Value::Dict(d)) => Some(d.0.verrou().clone()),
        _ => None,
    };
    let get = |cle: &str| dict.as_ref().and_then(|d| d.get(cle).cloned());
    let modele = get("modele").map(|v| v.to_display()).unwrap_or_else(|| MODELE_DEFAUT.to_string());
    let effort = match get("effort") {
        // Modèle par défaut : `EFFORT_DEFAUT` explicitement ; les autres
        // modèles gardent leur propre défaut (certains, comme Claude
        // Haiku 4.5, refusent le paramètre).
        None | Some(Value::Null) => (modele == MODELE_DEFAUT).then_some(EFFORT_DEFAUT),
        Some(v) => {
            let texte = v.to_display();
            Some(effort_api(&texte).ok_or_else(|| FariError::at(format!(
                "option effort : « {} » inconnu (attendu : bas, moyen, haut, tres_haut ou max — ou low, medium, high, xhigh, max).",
                texte
            ), line))?)
        }
    };
    Ok(Options {
        systeme: get("systeme").map(|v| v.to_display()),
        modele,
        max_jetons: match get("max_jetons") { Some(Value::Int(n)) => n, _ => MAX_JETONS_DEFAUT },
        reflexion: matches!(get("reflexion"), Some(v) if v.is_truthy()),
        effort,
        max_iterations: match get("max_iterations") { Some(Value::Int(n)) => n, _ => MAX_ITERATIONS_DEFAUT },
    })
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
        // Claude Opus 5.6 réfléchit toujours : `adaptive` y revient au même
        // que rien, et `disabled` serait refusé (erreur 400).
        corps["thinking"] = json!({"type": "adaptive"});
    }
    if let Some(e) = opts.effort {
        // Profondeur de réflexion et dépense de jetons ; sans l'option, le
        // modèle garde son défaut (`medium` sur Claude Opus 5.6 et 5.5,
        // `high` sur Claude Opus 5).
        corps["output_config"] = json!({"effort": e});
    }
    if let Some(t) = tools {
        corps["tools"] = t;
    }
    corps
}

/// POST vers l'API Messages, avec parsing d'un éventuel corps d'erreur JSON
/// pour un message clair plutôt que l'erreur HTTP brute.
fn appeler_api(corps: &Json, line: usize) -> FariResult<Json> {
    #[cfg(test)]
    if let Some(reponse) = tests::reponse_simulee(corps) {
        return Ok(reponse);
    }
    poster(API_URL, &cle_api(line)?, corps, line)
}

fn poster(url: &str, cle: &str, corps: &Json, line: usize) -> FariResult<Json> {
    let corps_str = serde_json::to_string(corps).map_err(|e| FariError::at(e.to_string(), line))?;
    let requete = crate::web::post(url)
        .header("x-api-key", cle)
        .header("anthropic-version", ANTHROPIC_VERSION)
        .header("Content-Type", "application/json");
    let requete = crate::web::sans_erreur_de_statut(crate::web::delai(requete, TIMEOUT));
    let reponse = requete.send(&corps_str)
        .map_err(|e| FariError::at(format!("appel API Anthropic : {}", e), line))?;
    let statut = reponse.status();
    if statut.is_client_error() || statut.is_server_error() {
        let corps_erreur: Json = crate::web::json(reponse).unwrap_or(Json::Null);
        let message = corps_erreur["error"]["message"].as_str()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("requête refusée par l'API Anthropic (statut {}).", statut.as_u16()));
        return Err(FariError::at(format!("ia_demander/ia_agent : {}", message), line));
    }
    crate::web::json(reponse).map_err(|e| FariError::at(e.to_string(), line))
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

/// Erreur si la réponse est coupée par `max_jetons` (`stop_reason` :
/// `max_tokens`), même quand elle contient déjà un début de texte : rendu
/// tel quel, il passerait pour une réponse complète. `fonction` est celle
/// qui reçoit les options, donc celle où le script peut relever la limite.
fn verifier_coupure(reponse: &Json, opts: &Options, fonction: &str, line: usize) -> FariResult<()> {
    if reponse["stop_reason"].as_str() != Some("max_tokens") {
        return Ok(());
    }
    let ou = match extraire_texte(reponse).trim().chars().count() {
        0 => "avant le moindre texte".to_string(),
        1 => "après un début de texte (1 caractère), qui n'est pas rendu".to_string(),
        n => format!("après un début de texte ({n} caractères), qui n'est pas rendu"),
    };
    Err(FariError::at(
        format!(
            "réponse coupée par max_jetons ({}) {ou}. La réflexion compte dans cette limite. \
             Augmentez max_jetons dans les options de {fonction}.",
            opts.max_jetons,
        ),
        line,
    ))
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
    let opts = lire_options(&args, 1, line)?;
    let messages = json!([{"role": "user", "content": prompt}]);
    let corps = corps_base(&opts, messages, None);
    let reponse = appeler_api(&corps, line)?;
    verifier_refus(&reponse, line)?;
    verifier_coupure(&reponse, &opts, "ia_demander", line)?;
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
    let items = list.0.verrou().clone();
    items.iter().map(|item| {
        let Value::Dict(d) = item else {
            return Err(FariError::at("ia_agent(): chaque outil doit être un dict {nom, description, schema, fonction}.", line));
        };
        let d = d.0.verrou();
        let nom = d.get("nom").map(|v| v.to_display())
            .ok_or_else(|| FariError::at("ia_agent(): outil sans 'nom'.", line))?;
        let description = d.get("description").map(|v| v.to_display())
            .ok_or_else(|| FariError::at(format!("ia_agent(): outil '{}' sans 'description'.", nom), line))?;
        let schema = match d.get("schema") {
            Some(v) => value_to_json(v.clone(), "ia_agent", line)?,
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

/// Boucle agentique commune à `ia_agent` (état éphémère) et aux agents
/// persistants tier 3 (`ia_envoyer`, état conservé entre appels dans
/// `Interpreter.ia_agents`). Mute `messages` en place : l'appelant décide
/// s'il jette l'historique après (tier 2) ou le persiste (tier 3).
/// Traite tous les blocs `tool_use` d'un tour de réponse et produit le
/// contenu du tour `user` (`tool_result`) à ajouter à l'historique.
///
/// **Invariant important** : un `tool_result` est produit pour *chaque*
/// bloc `tool_use`, même en cas d'erreur (`is_error: true`, message de
/// l'erreur Fari comme contenu) — jamais de bloc `tool_use` laissé sans
/// réponse. L'API Anthropic exige un `tool_result` pour chaque `tool_use`
/// du tour précédent ; en laisser un sans réponse rend **toute requête
/// suivante invalide**. Pour un agent persistant (`ia_envoyer`), ça
/// corromprait irrémédiablement son historique — l'agent deviendrait
/// inutilisable même après avoir corrigé le problème côté script.
/// La première erreur rencontrée est retournée à part : l'appelant
/// l'ajoute à l'historique (déjà cohérent) *avant* de la propager.
fn executer_tour_outils(
    interp: &mut Interpreter,
    outils: &[ToolSpec],
    content: &Json,
    line: usize,
) -> (Json, Option<FariError>) {
    let mut resultats = Vec::new();
    let mut premiere_erreur = None;

    for bloc in content.as_array().cloned().unwrap_or_default() {
        if bloc["type"] != "tool_use" {
            continue;
        }
        let nom_outil = bloc["name"].as_str().unwrap_or_default();
        let sortie = match outils.iter().find(|o| o.nom == nom_outil) {
            None => Err(FariError::at(format!("le modèle a appelé l'outil inconnu '{}'.", nom_outil), line)),
            Some(outil) => {
                let arguments = json_to_value(bloc["input"].clone());
                interp.call_user_func(&outil.fonction, vec![arguments], line)
                    .and_then(|r| value_to_json(r, nom_outil, line))
            }
        };
        match sortie {
            Ok(resultat) => {
                let resultat_json = serde_json::to_string(&resultat).unwrap_or_default();
                resultats.push(json!({
                    "type": "tool_result",
                    "tool_use_id": bloc["id"],
                    "content": resultat_json,
                }));
            }
            Err(e) => {
                resultats.push(json!({
                    "type": "tool_result",
                    "tool_use_id": bloc["id"],
                    "content": e.to_string(),
                    "is_error": true,
                }));
                if premiere_erreur.is_none() {
                    premiere_erreur = Some(e);
                }
            }
        }
    }

    (Json::Array(resultats), premiere_erreur)
}

fn executer_boucle(
    interp: &mut Interpreter,
    opts: &Options,
    outils: &[ToolSpec],
    messages: &mut Vec<Json>,
    fonction: &str,
    line: usize,
) -> FariResult<String> {
    let tools_json = outils_vers_json(outils);

    for _ in 0..opts.max_iterations {
        let corps = corps_base(opts, Json::Array(messages.clone()), Some(tools_json.clone()));
        let reponse = appeler_api(&corps, line)?;
        verifier_refus(&reponse, line)?;
        // Avant d'entrer dans l'historique : une réponse coupée peut finir par
        // un `tool_use` incomplet, qui n'aurait jamais de `tool_result`.
        verifier_coupure(&reponse, opts, fonction, line)?;

        let content = reponse["content"].clone();
        messages.push(json!({"role": "assistant", "content": content}));

        if reponse["stop_reason"].as_str() != Some("tool_use") {
            return Ok(extraire_texte(&reponse));
        }

        let (resultats, erreur) = executer_tour_outils(interp, outils, &content, line);
        messages.push(json!({"role": "user", "content": resultats}));
        if let Some(e) = erreur {
            return Err(e);
        }
    }

    Err(FariError::at(
        format!("nombre maximal d'itérations atteint ({}) sans réponse finale.", opts.max_iterations),
        line,
    ))
}

pub fn ia_agent(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let prompt = str_arg(&args, 0, "ia_agent", line)?;
    let outils_val = args.get(1)
        .ok_or_else(|| FariError::at("ia_agent(): 'outils' (liste de dicts) requis.", line))?;
    let outils = parse_outils(outils_val, line)?;
    let opts = lire_options(&args, 2, line)?;
    let mut messages: Vec<Json> = vec![json!({"role": "user", "content": prompt})];
    let texte = executer_boucle(interp, &opts, &outils, &mut messages, "ia_agent", line)?;
    Ok(Value::Str(texte))
}

/// État d'un agent persistant (tier 3) — stocké dans `Interpreter.ia_agents`
/// sous une poignée `i64`, même schéma que `db_connections`/`tcp_streams`.
pub struct EtatAgent {
    opts: Options,
    outils: Vec<ToolSpec>,
    messages: Vec<Json>,
}

fn int_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<i64> {
    match args.get(i) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(FariError::at(format!("{}(): argument {} (poignée entière) requis.", fname, i + 1), line)),
    }
}

pub fn ia_creer_agent(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let systeme = str_arg(&args, 0, "ia_creer_agent", line)?;
    let outils = match args.get(1) {
        Some(v) => parse_outils(v, line)?,
        None => Vec::new(),
    };
    let mut opts = lire_options(&args, 2, line)?;
    opts.systeme = Some(systeme);

    let id = interp.handle_next_id;
    interp.handle_next_id += 1;
    interp.ia_agents.insert(id, EtatAgent { opts, outils, messages: Vec::new() });
    Ok(Value::Int(id))
}

/// Envoie un message à un agent persistant et poursuit sa conversation.
/// L'`EtatAgent` est retiré de la map avant l'appel (puis toujours
/// réinséré, y compris en cas d'erreur) car `executer_boucle` a besoin de
/// `&mut Interpreter` en entier pour rappeler les outils — impossible de
/// garder un emprunt actif sur `interp.ia_agents` pendant ce temps.
pub fn ia_envoyer(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "ia_envoyer", line)?;
    let message = str_arg(&args, 1, "ia_envoyer", line)?;

    let mut etat = interp.ia_agents.remove(&id)
        .ok_or_else(|| FariError::at(format!("ia_envoyer(): poignée d'agent inconnue ({}).", id), line))?;

    etat.messages.push(json!({"role": "user", "content": message}));
    let resultat = executer_boucle(interp, &etat.opts, &etat.outils, &mut etat.messages, "ia_creer_agent", line);
    interp.ia_agents.insert(id, etat);
    resultat.map(Value::Str)
}

pub fn ia_historique(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "ia_historique", line)?;
    let etat = interp.ia_agents.get(&id)
        .ok_or_else(|| FariError::at(format!("ia_historique(): poignée d'agent inconnue ({}).", id), line))?;
    Ok(json_to_value(Json::Array(etat.messages.clone())))
}

pub fn ia_fermer_agent(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "ia_fermer_agent", line)?;
    interp.ia_agents.remove(&id);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{FariDict, FariList};
    use indexmap::IndexMap;

    fn dict_field(pairs: &[(&str, Value)]) -> Value {
        let mut m = IndexMap::new();
        for (k, v) in pairs { m.insert(k.to_string(), v.clone()); }
        Value::Dict(FariDict::nouveau(m))
    }

    /// Fonction Fari factice à un paramètre (corps vide → retourne `nul`),
    /// pour pouvoir l'appeler réellement via `call_user_func` sans
    /// déclencher l'erreur d'arité stricte de Fari (0 params vs 1 argument).
    fn dummy_func() -> Value {
        Value::Func(Arc::new(FariFunc {
            name: "f".to_string(),
            params: vec!["args".to_string()],
            param_types: vec![None],
            defaults: IndexMap::new(),
            body: vec![],
            captured: IndexMap::new(),
            ret_type: None,
            module: None,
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
        let outils = Value::List(FariList::nouvelle(vec![
            dict_field(&[
                ("nom", Value::Str("addition".into())),
                ("description", Value::Str("Additionne deux nombres".into())),
                ("schema", dict_field(&[("type", Value::Str("object".into()))])),
                ("fonction", dummy_func()),
            ]),
        ]));
        let specs = parse_outils(&outils, 0).expect("parsing valide");
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].nom, "addition");
        assert_eq!(specs[0].schema["type"], "object");
    }

    #[test]
    fn parse_outils_sans_nom_erreur() {
        let outils = Value::List(FariList::nouvelle(vec![
            dict_field(&[("description", Value::Str("x".into()))]),
        ]));
        assert!(parse_outils(&outils, 0).is_err());
    }

    #[test]
    fn parse_outils_sans_fonction_erreur() {
        let outils = Value::List(FariList::nouvelle(vec![
            dict_field(&[
                ("nom", Value::Str("x".into())),
                ("description", Value::Str("x".into())),
                ("schema", dict_field(&[("type", Value::Str("object".into()))])),
            ]),
        ]));
        assert!(parse_outils(&outils, 0).is_err());
    }

    #[test]
    fn parse_outils_sans_schema_erreur() {
        let outils = Value::List(FariList::nouvelle(vec![
            dict_field(&[
                ("nom", Value::Str("x".into())),
                ("description", Value::Str("x".into())),
                ("fonction", dummy_func()),
            ]),
        ]));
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

    // ── Option effort ────────────────────────────────────────────────

    #[test]
    fn effort_api_francais_anglais_et_variantes() {
        assert_eq!(effort_api("bas"), Some("low"));
        assert_eq!(effort_api("moyen"), Some("medium"));
        assert_eq!(effort_api("haut"), Some("high"));
        assert_eq!(effort_api("tres_haut"), Some("xhigh"));
        assert_eq!(effort_api("Très haut"), Some("xhigh"));
        assert_eq!(effort_api("très-haut"), Some("xhigh"));
        assert_eq!(effort_api("max"), Some("max"));
        assert_eq!(effort_api(" XHIGH "), Some("xhigh"));
        assert_eq!(effort_api("medium"), Some("medium"));
        assert_eq!(effort_api("moyenne"), None);
        assert_eq!(effort_api(""), None);
    }

    #[test]
    fn lire_options_effort() {
        let opts = lire_options(&[dict_field(&[("effort", Value::Str("haut".into()))])], 0, 1).unwrap();
        assert_eq!(opts.effort, Some("high"));
        // Modèle par défaut sans effort choisi, nommé ou non : `high`.
        let opts = lire_options(&[dict_field(&[("modele", Value::Str(MODELE_DEFAUT.into()))])], 0, 1).unwrap();
        assert_eq!(opts.effort, Some("high"));
        let opts = lire_options(&[dict_field(&[("effort", Value::Null)])], 0, 1).unwrap();
        assert_eq!(opts.effort, Some("high"));
        let opts = lire_options(&[], 0, 1).unwrap();
        assert_eq!(opts.effort, Some("high"));
        // Un autre modèle sans effort choisi : rien n'est envoyé.
        for autre in ["claude-opus-5-5", "claude-opus-5", "claude-haiku-4-5"] {
            let opts = lire_options(&[dict_field(&[("modele", Value::Str(autre.into()))])], 0, 1).unwrap();
            assert_eq!(opts.effort, None, "{autre}");
        }
        // Un effort choisi l'emporte sur `EFFORT_DEFAUT`.
        let opts = lire_options(&[dict_field(&[("effort", Value::Str("bas".into()))])], 0, 1).unwrap();
        assert_eq!(opts.effort, Some("low"));
        let Err(e) = lire_options(&[dict_field(&[("effort", Value::Str("enorme".into()))])], 0, 7) else {
            panic!("un effort inconnu doit être refusé");
        };
        assert!(e.message.contains("enorme") && e.message.contains("tres_haut"), "{}", e.message);
    }

    #[test]
    fn corps_base_ajoute_output_config_seulement_avec_effort() {
        let avec = lire_options(&[dict_field(&[("effort", Value::Str("max".into()))])], 0, 1).unwrap();
        let corps = corps_base(&avec, json!([]), None);
        assert_eq!(corps["output_config"], json!({"effort": "max"}));
        let defaut = lire_options(&[], 0, 1).unwrap();
        assert_eq!(corps_base(&defaut, json!([]), None)["output_config"], json!({"effort": "high"}));
        let sans = lire_options(&[dict_field(&[("modele", Value::Str("claude-haiku-4-5".into()))])], 0, 1).unwrap();
        assert!(corps_base(&sans, json!([]), None).get("output_config").is_none());
    }

    /// Le corps exact envoyé sans option, puis avec `reflexion` : Claude
    /// Opus 5.6 refuse (erreur 400) `thinking` autre qu'`adaptive`, les
    /// réglages d'échantillonnage et un `tool_choice` forcé.
    #[test]
    fn corps_base_modele_par_defaut() {
        let messages = json!([{"role": "user", "content": "Bonjour"}]);
        let defaut = lire_options(&[], 0, 1).unwrap();
        assert_eq!(corps_base(&defaut, messages.clone(), None), json!({
            "model": "claude-opus-5-6",
            "max_tokens": 16000,
            "messages": [{"role": "user", "content": "Bonjour"}],
            "output_config": {"effort": "high"},
        }));
        let reflexion = lire_options(&[dict_field(&[("reflexion", Value::Bool(true))])], 0, 1).unwrap();
        assert_eq!(corps_base(&reflexion, messages, Some(json!([]))), json!({
            "model": "claude-opus-5-6",
            "max_tokens": 16000,
            "messages": [{"role": "user", "content": "Bonjour"}],
            "thinking": {"type": "adaptive"},
            "output_config": {"effort": "high"},
            "tools": [],
        }));
    }

    #[test]
    fn ia_demander_effort_invalide_erreur_avant_tout_appel() {
        // Refusé avant de chercher la clé API ou d'appeler le réseau.
        let r = ia_demander(vec![Value::Str("Bonjour".into()), dict_field(&[("effort", Value::Str("fort".into()))])], 3);
        let Err(e) = r else { panic!("attendu une erreur") };
        assert!(e.message.contains("option effort"), "{}", e.message);
    }

    // ── Tier 3 : agents persistants ──────────────────────────────────

    #[test]
    fn ia_creer_agent_stocke_le_systeme_et_les_options_par_defaut() {
        let mut interp = Interpreter::new();
        let id_val = ia_creer_agent(&mut interp, vec![Value::Str("Tu es un assistant.".into())], 0)
            .expect("création valide");
        let Value::Int(id) = id_val else { panic!("attendu un entier (poignée)") };
        let etat = interp.ia_agents.get(&id).expect("agent stocké");
        assert_eq!(etat.opts.systeme.as_deref(), Some("Tu es un assistant."));
        assert_eq!(etat.opts.modele, MODELE_DEFAUT);
        assert!(etat.outils.is_empty());
        assert!(etat.messages.is_empty());
    }

    #[test]
    fn ia_envoyer_poignee_inconnue_erreur() {
        let mut interp = Interpreter::new();
        let resultat = ia_envoyer(&mut interp, vec![Value::Int(999), Value::Str("salut".into())], 0);
        assert!(resultat.is_err());
    }

    #[test]
    fn ia_historique_retourne_les_messages_stockes() {
        let mut interp = Interpreter::new();
        let id_val = ia_creer_agent(&mut interp, vec![Value::Str("Tu es un assistant.".into())], 0).unwrap();
        let Value::Int(id) = id_val else { unreachable!() };
        interp.ia_agents.get_mut(&id).unwrap().messages.push(json!({"role": "user", "content": "salut"}));
        let historique = ia_historique(&mut interp, vec![Value::Int(id)], 0).expect("historique valide");
        let Value::List(l) = historique else { panic!("attendu une liste") };
        assert_eq!(l.0.verrou().len(), 1);
    }

    #[test]
    fn ia_historique_poignee_inconnue_erreur() {
        let mut interp = Interpreter::new();
        assert!(ia_historique(&mut interp, vec![Value::Int(999)], 0).is_err());
    }

    #[test]
    fn ia_fermer_agent_retire_lentree() {
        let mut interp = Interpreter::new();
        let id_val = ia_creer_agent(&mut interp, vec![Value::Str("Tu es un assistant.".into())], 0).unwrap();
        let Value::Int(id) = id_val else { unreachable!() };
        ia_fermer_agent(&mut interp, vec![Value::Int(id)], 0).unwrap();
        assert!(!interp.ia_agents.contains_key(&id));
    }

    // ── Bug corrigé : un tool_use sans tool_result corrompt l'historique ──

    #[test]
    fn executer_tour_outils_outil_inconnu_produit_quand_meme_un_tool_result() {
        let mut interp = Interpreter::new();
        let content = json!([
            {"type": "tool_use", "id": "toolu_1", "name": "inconnu", "input": {}}
        ]);
        let (resultats, erreur) = executer_tour_outils(&mut interp, &[], &content, 0);
        assert!(erreur.is_some(), "l'outil inconnu doit produire une erreur");
        let arr = resultats.as_array().expect("attendu un tableau");
        assert_eq!(arr.len(), 1, "un tool_result doit être produit même en cas d'erreur");
        assert_eq!(arr[0]["tool_use_id"], "toolu_1");
        assert_eq!(arr[0]["is_error"], true);
    }

    #[test]
    fn executer_tour_outils_succes_produit_tool_result_sans_erreur() {
        let mut interp = Interpreter::new();
        let outils = vec![ToolSpec {
            nom: "f".to_string(),
            description: "".to_string(),
            schema: json!({"type": "object"}),
            fonction: match dummy_func() { Value::Func(f) => f, _ => unreachable!() },
        }];
        let content = json!([
            {"type": "tool_use", "id": "toolu_1", "name": "f", "input": {}}
        ]);
        let (resultats, erreur) = executer_tour_outils(&mut interp, &outils, &content, 0);
        assert!(erreur.is_none());
        let arr = resultats.as_array().expect("attendu un tableau");
        assert_eq!(arr.len(), 1);
        assert!(arr[0].get("is_error").is_none(), "pas de is_error sur un succès");
    }

    /// Un outil qui rend des octets : une erreur claire pour le modèle et pour
    /// le programme, au lieu de « Octets(4) ».
    #[test]
    fn executer_tour_outils_refuse_des_octets() {
        let mut interp = Interpreter::new();
        interp.exec_program(&crate::parser::parse("savir f(x):\n    rendre {\"photo\": octets(\"abcd\")}\nci fine\n").unwrap()).unwrap();
        let Some(Value::Func(fonction)) = interp.env.get("f") else { panic!("f") };
        let outils = vec![ToolSpec { nom: "f".into(), description: String::new(), schema: json!({"type": "object"}), fonction }];
        let (resultats, erreur) = executer_tour_outils(&mut interp, &outils, &appel_outil("f"), 7);
        let erreur = erreur.expect("une erreur");
        assert!(erreur.message.starts_with("f() : des octets ne s'écrivent pas dans un texte (Octets(4), à [\"photo\"])."), "{}", erreur.message);
        assert_eq!(resultats[0]["is_error"], true);
        assert!(resultats[0]["content"].as_str().unwrap().contains("base64_encoder"));
    }

    #[test]
    fn executer_tour_outils_ignore_les_blocs_non_tool_use() {
        let mut interp = Interpreter::new();
        let content = json!([
            {"type": "text", "text": "je vais utiliser un outil"}
        ]);
        let (resultats, erreur) = executer_tour_outils(&mut interp, &[], &content, 0);
        assert!(erreur.is_none());
        assert_eq!(resultats.as_array().unwrap().len(), 0);
    }

    #[test]
    fn executer_tour_outils_plusieurs_blocs_tous_ont_un_resultat_malgre_une_erreur() {
        // Si le premier outil échoue, le second doit quand même recevoir un
        // tool_result — sinon lui aussi resterait sans réponse dans
        // l'historique, avec la même corruption que le bug initial.
        let mut interp = Interpreter::new();
        let outils = vec![ToolSpec {
            nom: "f".to_string(),
            description: "".to_string(),
            schema: json!({"type": "object"}),
            fonction: match dummy_func() { Value::Func(f) => f, _ => unreachable!() },
        }];
        let content = json!([
            {"type": "tool_use", "id": "toolu_1", "name": "inconnu", "input": {}},
            {"type": "tool_use", "id": "toolu_2", "name": "f", "input": {}}
        ]);
        let (resultats, erreur) = executer_tour_outils(&mut interp, &outils, &content, 0);
        assert!(erreur.is_some());
        let arr = resultats.as_array().expect("attendu un tableau");
        assert_eq!(arr.len(), 2, "les deux tool_use doivent recevoir un tool_result");
        assert_eq!(arr[0]["tool_use_id"], "toolu_1");
        assert_eq!(arr[0]["is_error"], true);
        assert_eq!(arr[1]["tool_use_id"], "toolu_2");
        assert!(arr[1].get("is_error").is_none());
    }

    // ── Réponse coupée par max_jetons (réponses simulées, aucun réseau) ──

    #[derive(Default)]
    struct ApiSimulee {
        reponses: std::collections::VecDeque<Json>,
        corps_recus: Vec<Json>,
    }

    thread_local! {
        static API_SIMULEE: std::cell::RefCell<ApiSimulee> = std::cell::RefCell::default();
    }

    /// Remplace l'appel réseau dans les tests (voir `appeler_api`) : rend la
    /// prochaine réponse prévue, et arrête le test s'il n'y en a plus.
    pub(super) fn reponse_simulee(corps: &Json) -> Option<Json> {
        API_SIMULEE.with_borrow_mut(|api| {
            api.corps_recus.push(corps.clone());
            Some(api.reponses.pop_front().expect("appel à l'API sans réponse prévue par le test"))
        })
    }

    fn prevoir(reponses: &[Json]) {
        API_SIMULEE.with_borrow_mut(|api| api.reponses.extend(reponses.iter().cloned()));
    }

    /// Corps des requêtes envoyées depuis le dernier appel de cette fonction.
    fn corps_recus() -> Vec<Json> {
        API_SIMULEE.with_borrow_mut(|api| std::mem::take(&mut api.corps_recus))
    }

    fn reponse(stop_reason: &str, content: Json) -> Json {
        json!({"stop_reason": stop_reason, "content": content})
    }

    fn reflexion_seule() -> Json {
        json!([{"type": "thinking", "thinking": "", "signature": "abc"}])
    }

    fn debut_de_texte() -> Json {
        json!([
            {"type": "thinking", "thinking": "", "signature": "abc"},
            {"type": "text", "text": "Il était"}
        ])
    }

    fn appel_outil(nom: &str) -> Json {
        json!([{"type": "tool_use", "id": "toolu_1", "name": nom, "input": {}}])
    }

    fn outils_un() -> Value {
        Value::List(FariList::nouvelle(vec![dict_field(&[
            ("nom", Value::Str("f".into())),
            ("description", Value::Str("Un outil".into())),
            ("schema", dict_field(&[("type", Value::Str("object".into()))])),
            ("fonction", dummy_func()),
        ])]))
    }

    fn message_erreur(r: FariResult<Value>) -> String {
        match r {
            Ok(v) => panic!("attendu une erreur, reçu « {} »", v.to_display()),
            Err(e) => {
                assert_eq!(e.line, Some(7), "la ligne du script est donnée");
                e.message
            }
        }
    }

    #[test]
    fn ia_demander_reponse_complete_rendue() {
        prevoir(&[reponse("end_turn", debut_de_texte())]);
        let r = ia_demander(vec![Value::Str("Raconte".into())], 7).unwrap();
        assert_eq!(r.to_display(), "Il était");
        assert_eq!(corps_recus().len(), 1);
    }

    #[test]
    fn ia_demander_coupee_avant_tout_texte() {
        prevoir(&[reponse("max_tokens", reflexion_seule())]);
        assert_eq!(
            message_erreur(ia_demander(vec![Value::Str("Raconte".into())], 7)),
            "réponse coupée par max_jetons (16000) avant le moindre texte. La réflexion compte \
             dans cette limite. Augmentez max_jetons dans les options de ia_demander."
        );
    }

    #[test]
    fn ia_demander_coupee_apres_un_debut_de_texte() {
        prevoir(&[reponse("max_tokens", debut_de_texte())]);
        let options = dict_field(&[("max_jetons", Value::Int(150))]);
        assert_eq!(
            message_erreur(ia_demander(vec![Value::Str("Raconte".into()), options], 7)),
            "réponse coupée par max_jetons (150) après un début de texte (8 caractères), qui n'est \
             pas rendu. La réflexion compte dans cette limite. Augmentez max_jetons dans les \
             options de ia_demander."
        );
        assert_eq!(corps_recus()[0]["max_tokens"], 150);
    }

    #[test]
    fn ia_agent_coupe_au_premier_tour() {
        let mut interp = Interpreter::new();
        for (contenu, attendu) in [
            (reflexion_seule(), "avant le moindre texte"),
            (debut_de_texte(), "après un début de texte (8 caractères)"),
        ] {
            prevoir(&[reponse("max_tokens", contenu)]);
            let m = message_erreur(ia_agent(&mut interp, vec![Value::Str("Raconte".into()), outils_un()], 7));
            assert!(m.contains(attendu), "{m}");
            assert!(m.ends_with("Augmentez max_jetons dans les options de ia_agent."), "{m}");
        }
    }

    #[test]
    fn ia_agent_coupe_apres_un_outil() {
        let mut interp = Interpreter::new();
        prevoir(&[reponse("tool_use", appel_outil("f")), reponse("max_tokens", debut_de_texte())]);
        let m = message_erreur(ia_agent(&mut interp, vec![Value::Str("Raconte".into()), outils_un()], 7));
        assert!(m.starts_with("réponse coupée par max_jetons (16000) après un début de texte"), "{m}");
        assert_eq!(corps_recus().len(), 2);
    }

    /// Un appel d'outil coupé peut avoir des arguments incomplets : l'outil
    /// n'est pas lancé (une seconde requête arrêterait le test).
    #[test]
    fn ia_agent_appel_outil_coupe_non_execute() {
        let mut interp = Interpreter::new();
        prevoir(&[reponse("max_tokens", appel_outil("f"))]);
        let m = message_erreur(ia_agent(&mut interp, vec![Value::Str("Raconte".into()), outils_un()], 7));
        assert!(m.contains("avant le moindre texte"), "{m}");
        assert_eq!(corps_recus().len(), 1);
    }

    /// La réponse coupée n'entre pas dans l'historique : un `tool_use` sans
    /// `tool_result` y rendrait toutes les requêtes suivantes invalides.
    #[test]
    fn ia_envoyer_coupe_laisse_un_agent_utilisable() {
        let mut interp = Interpreter::new();
        for contenu in [reflexion_seule(), debut_de_texte(), appel_outil("f")] {
            let agent = ia_creer_agent(&mut interp, vec![Value::Str("Aide.".into()), outils_un()], 7).unwrap();
            prevoir(&[reponse("max_tokens", contenu), reponse("end_turn", debut_de_texte())]);
            let m = message_erreur(ia_envoyer(&mut interp, vec![agent.clone(), Value::Str("Un".into())], 7));
            assert!(m.ends_with("Augmentez max_jetons dans les options de ia_creer_agent."), "{m}");
            let r = ia_envoyer(&mut interp, vec![agent, Value::Str("Deux".into())], 7).unwrap();
            assert_eq!(r.to_display(), "Il était");
            assert_eq!(corps_recus()[1]["messages"], json!([
                {"role": "user", "content": "Un"},
                {"role": "user", "content": "Deux"},
            ]));
        }
    }

    // ── Délai d'un appel (serveur local, aucun accès à Internet) ─────

    /// Serveur local qui lit une requête, attend `attente`, puis répond.
    /// Rend l'adresse et, à la fin, la requête reçue.
    fn serveur_lent(attente: Duration) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/messages", ecoute.local_addr().unwrap());
        let fil = std::thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            let mut recu = Vec::new();
            let mut tampon = [0; 1024];
            // Le corps envoyé par ces tests est le texte « {"essai":1} ».
            while !recu.ends_with(b"{\"essai\":1}") {
                let n = flux.read(&mut tampon).unwrap();
                assert!(n > 0, "requête interrompue");
                recu.extend_from_slice(&tampon[..n]);
            }
            std::thread::sleep(attente);
            let corps = r#"{"stop_reason":"end_turn","content":[{"type":"text","text":"Oui"}]}"#;
            let _ = write!(flux, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len());
            String::from_utf8_lossy(&recu).to_lowercase()
        });
        (url, fil)
    }

    #[test]
    fn poster_envoie_la_cle_et_lit_la_reponse() {
        let (url, fil) = serveur_lent(Duration::ZERO);
        let reponse = poster(&url, "cle-d-essai", &json!({"essai": 1}), 7).unwrap();
        assert_eq!(extraire_texte(&reponse), "Oui");
        let requete = fil.join().unwrap();
        assert!(requete.contains("x-api-key: cle-d-essai"), "{requete}");
        assert!(requete.contains("anthropic-version: 2023-06-01"), "{requete}");
    }

    #[test]
    fn delai_de_dix_minutes() {
        assert_eq!(TIMEOUT, Duration::from_secs(600));
    }

    /// Le délai était de 120 secondes : une réponse plus lente doit arriver.
    #[test]
    #[ignore = "dure plus de deux minutes : cargo test --lib -- --ignored poster_attend"]
    fn poster_attend_une_reponse_de_plus_de_deux_minutes() {
        let (url, _fil) = serveur_lent(Duration::from_secs(125));
        let reponse = poster(&url, "cle-d-essai", &json!({"essai": 1}), 7).unwrap();
        assert_eq!(extraire_texte(&reponse), "Oui");
    }
}
