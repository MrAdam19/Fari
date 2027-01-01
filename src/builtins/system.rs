use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{Value, FariList, FariDict};

fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument requis.", fname), line))
}

// ─── Hash / Crypto ────────────────────────────────────────────────────────────

pub fn sha256(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use sha2::{Sha256, Digest};
    Ok(Value::Str(format!("{:x}", Sha256::digest(octets_arg(&args, 0, "sha256", line)?))))
}

pub fn md5(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use md5::{Md5, Digest};
    Ok(Value::Str(format!("{:x}", Md5::digest(octets_arg(&args, 0, "md5", line)?))))
}

/// `hmac_signer(clef, message)` : HMAC-SHA-256, en hexadécimal.
pub fn hmac_signer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    let clef = octets_arg(&args, 0, "hmac_signer", line)?;
    let message = octets_arg(&args, 1, "hmac_signer", line)?;
    let mut mac = Hmac::<Sha256>::new_from_slice(&clef)
        .map_err(|e| FariError::at(e.to_string(), line))?;
    mac.update(&message);
    Ok(Value::Str(format!("{:x}", mac.finalize().into_bytes())))
}

pub fn base64_encode(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use base64::Engine;
    Ok(Value::Str(base64::engine::general_purpose::STANDARD.encode(octets_arg(&args, 0, "base64_encoder", line)?)))
}

/// `base64_vers_octets(texte)` : les octets exacts, là où `base64_decoder` rend
/// un texte. Les espaces et retours à la ligne sont ignorés.
pub fn base64_vers_octets(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use base64::Engine;
    let [Value::Str(s)] = args.as_slice() else {
        return Err(FariError::at("base64_vers_octets(texte) : un texte est attendu.", line));
    };
    let s: String = s.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(s).map(Value::Bytes)
        .map_err(|_| FariError::at("base64_vers_octets() : ce texte n'est pas du base64.", line))
}

pub fn base64_decode(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use base64::Engine;
    let s = str_arg(&args, 0, "base64_decoder", line)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(s.as_bytes())
        .map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Str(String::from_utf8_lossy(&bytes).to_string()))
}

/// Hasard du système, pas celui de `aleatoire_graine` : un mot de passe ne
/// doit pas être reproductible.
pub fn generer_mdp(args: Vec<Value>, line: usize) -> FariResult<Value> {
    use rand::Rng;
    let len = args.first().and_then(|v| v.to_int()).unwrap_or(16);
    let len = usize::try_from(len)
        .map_err(|_| FariError::at(format!("generer_mot_de_passe(): longueur négative ({len})."), line))?;
    let charset = args.get(1).map(|v| v.to_display())
        .unwrap_or_else(|| "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*".to_string());
    let chars: Vec<char> = charset.chars().collect();
    if chars.is_empty() {
        return Err(FariError::at("generer_mot_de_passe(): jeu de caractères vide.", line));
    }
    let mut rng = rand::thread_rng();
    let pwd: String = (0..len).map(|_| chars[rng.gen_range(0..chars.len())]).collect();
    Ok(Value::Str(pwd))
}

pub fn generer_token(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    use sha2::{Sha256, Digest};
    let len = args.first().and_then(|v| v.to_int()).unwrap_or(32) as usize;
    let random: String = uuid::Uuid::new_v4().to_string();
    let mut h = Sha256::new(); h.update(random.as_bytes());
    let hash = format!("{:x}", h.finalize());
    Ok(Value::Str(hash[..len.min(hash.len())].to_string()))
}

/// `hacher_mdp(mdp)` : empreinte Argon2id, sel au hasard.
/// `hacher_mdp(mdp, sel)` : `sel$SHA-256(sel + mdp)`, comme dans toutes les
/// versions publiées jusqu'à la 2.34.0. Trop rapide pour garder des mots de
/// passe ; conservé parce que des programmes recalculent cette empreinte. Un
/// mot de passe en octets y entre tel quel (la 2.34.0 prenait « Octets(8) »).
pub fn hacher_mdp(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.as_slice() {
        [] => Err(FariError::at("hacher_mdp(): argument requis.", line)),
        [mdp] => super::chiffrement::empreinte_argon2(&octets_de(mdp), line).map(Value::Str),
        // Le sel s'écrit dans le résultat, qui est un texte.
        [_, Value::Bytes(_), ..] => Err(FariError::at(
            "hacher_mdp() : le sel doit être un texte, pas des octets. \
             Le plus sûr est de ne pas le choisir : hacher_mdp(mdp) en tire un au hasard.", line)),
        [mdp, sel, ..] => {
            let sel = sel.to_display();
            Ok(Value::Str(format!("{sel}${}", sha256_sale(&sel, &octets_de(mdp)))))
        }
    }
}

/// `verifier_mdp(mdp, empreinte)` : une empreinte Argon2 (celles de
/// `hacher_mdp(mdp)` ou d'un autre programme) ou `sel$SHA-256`. Une empreinte
/// illisible répond `faux`. Le texte « Octets(8) » aussi : il ouvrirait toutes
/// les empreintes que la 2.34.0 a faites de huit octets.
pub fn verifier_mdp(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mdp = octets_arg(&args, 0, "verifier_mdp", line)?;
    let hashed = str_arg(&args, 1, "verifier_mdp", line)?;
    if hashed.starts_with("$argon2") {
        return super::chiffrement::verifier_argon2(&mdp, &hashed, line).map(Value::Bool);
    }
    if std::str::from_utf8(&mdp).is_ok_and(super::chiffrement::est_un_affichage) {
        return Ok(Value::Bool(false));
    }
    // Le dernier « $ » : un sel choisi peut en contenir.
    Ok(Value::Bool(hashed.rsplit_once('$').is_some_and(|(sel, hash)| sha256_sale(sel, &mdp) == hash)))
}

fn sha256_sale(sel: &str, mdp: &[u8]) -> String {
    use sha2::{Sha256, Digest};
    format!("{:x}", Sha256::new().chain_update(sel).chain_update(mdp).finalize())
}

/// [`octets_de`] l'argument `i`, qui est obligatoire.
fn octets_arg<'a>(args: &'a [Value], i: usize, nom: &str, line: usize) -> FariResult<std::borrow::Cow<'a, [u8]>> {
    args.get(i).map(octets_de).ok_or_else(|| FariError::at(format!("{nom}(): argument requis."), line))
}

/// Les octets eux-mêmes, ou ceux du texte que `dist` affiche.
fn octets_de(v: &Value) -> std::borrow::Cow<'_, [u8]> {
    match v {
        Value::Bytes(b) => b.as_slice().into(),
        Value::Str(s) => s.as_bytes().into(),
        v => v.to_display().into_bytes().into(),
    }
}

/// `chiffrer_xor(donnees, clef)` → octets : un « ou exclusif », pour apprendre.
/// Ne protège rien (voir `chiffrement`).
pub fn chiffrer_xor(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let [donnees, clef, ..] = args.as_slice() else {
        return Err(FariError::at("chiffrer_xor(): argument requis.", line));
    };
    let clef = octets_de(clef);
    if clef.is_empty() { return Err(FariError::at("chiffrer_xor(): clé vide.", line)); }
    Ok(Value::Bytes(super::chiffrement::ou_exclusif(&octets_de(donnees), &clef)))
}

pub fn dechiffrer_xor(args: Vec<Value>, line: usize) -> FariResult<Value> {
    chiffrer_xor(args, line)
}

/// Hasard du système (voir `generer_mdp`).
pub fn generer_clef_aes(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let key: Vec<u8> = (0..32).map(|_| rand::random::<u8>()).collect();
    use base64::Engine;
    Ok(Value::Str(base64::engine::general_purpose::STANDARD.encode(&key)))
}

// ─── Dates ────────────────────────────────────────────────────────────────────

pub fn maintenant(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let now = chrono::Local::now();
    let mut m = IndexMap::new();
    m.insert("annee".to_string(), Value::Int(now.format("%Y").to_string().parse().unwrap_or(0)));
    m.insert("mois".to_string(), Value::Int(now.format("%m").to_string().parse().unwrap_or(0)));
    m.insert("jour".to_string(), Value::Int(now.format("%d").to_string().parse().unwrap_or(0)));
    m.insert("heure".to_string(), Value::Int(now.format("%H").to_string().parse().unwrap_or(0)));
    m.insert("minute".to_string(), Value::Int(now.format("%M").to_string().parse().unwrap_or(0)));
    m.insert("seconde".to_string(), Value::Int(now.format("%S").to_string().parse().unwrap_or(0)));
    m.insert("texte".to_string(), Value::Str(now.format("%Y-%m-%d %H:%M:%S").to_string()));
    m.insert("date".to_string(), Value::Str(now.format("%Y-%m-%d").to_string()));
    m.insert("heure_texte".to_string(), Value::Str(now.format("%H:%M:%S").to_string()));
    Ok(Value::Dict(FariDict::nouveau(m)))
}

pub fn timestamp(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    Ok(Value::Int(ts as i64))
}

pub fn date_hui(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Str(chrono::Local::now().format("%Y-%m-%d").to_string()))
}

pub fn formater_date(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let fmt = args.first().map(|v| v.to_display()).unwrap_or_else(|| "%Y-%m-%d".to_string());
    Ok(Value::Str(chrono::Local::now().format(&fmt).to_string()))
}

pub fn ajouter_jours(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let date_str = args.first().map(|v| v.to_display()).unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    let days = args.get(1).and_then(|v| v.to_int()).unwrap_or(1);
    if let Ok(d) = chrono::NaiveDate::parse_from_str(&date_str, "%Y-%m-%d") {
        let new_date = d + chrono::Duration::days(days);
        Ok(Value::Str(new_date.format("%Y-%m-%d").to_string()))
    } else {
        let now = chrono::Local::now() + chrono::Duration::days(days);
        Ok(Value::Str(now.format("%Y-%m-%d").to_string()))
    }
}

pub fn difference_jours(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let d1_str = str_arg(&args, 0, "difference_jours", line)?;
    let d2_str = str_arg(&args, 1, "difference_jours", line)?;
    let d1 = chrono::NaiveDate::parse_from_str(&d1_str, "%Y-%m-%d")
        .map_err(|e| FariError::at(format!("difference_jours(): {} — format YYYY-MM-DD.", e), line))?;
    let d2 = chrono::NaiveDate::parse_from_str(&d2_str, "%Y-%m-%d")
        .map_err(|e| FariError::at(format!("difference_jours(): {} — format YYYY-MM-DD.", e), line))?;
    Ok(Value::Int((d2 - d1).num_days()))
}

pub fn jour(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Int(chrono::Local::now().format("%d").to_string().parse().unwrap_or(0)))
}
pub fn mois(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Int(chrono::Local::now().format("%m").to_string().parse().unwrap_or(0)))
}
pub fn annee(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Int(chrono::Local::now().format("%Y").to_string().parse().unwrap_or(0)))
}
pub fn heure_fn(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Str(chrono::Local::now().format("%H:%M:%S").to_string()))
}
pub fn heure_utc(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    Ok(Value::Str(chrono::Utc::now().format("%H:%M:%S").to_string()))
}
pub fn numero_semaine(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    use chrono::Datelike;
    Ok(Value::Int(chrono::Local::now().iso_week().week() as i64))
}
pub fn jour_semaine(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    use chrono::Datelike;
    let days = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"];
    let wd = chrono::Local::now().weekday() as usize;
    Ok(Value::Str(days[wd].to_string()))
}

// ─── Terminal ─────────────────────────────────────────────────────────────────

pub fn couleur_terminal(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let text = args.first().map(|v| v.to_display()).unwrap_or_default();
    let color = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| "blanc".to_string());
    let code = match color.to_lowercase().as_str() {
        "rouge" | "red" => "\x1B[31m",
        "vert" | "green" => "\x1B[32m",
        "jaune" | "yellow" => "\x1B[33m",
        "bleu" | "blue" => "\x1B[34m",
        "magenta" | "violet" => "\x1B[35m",
        "cyan" => "\x1B[36m",
        "blanc" | "white" => "\x1B[37m",
        "gris" | "gray" => "\x1B[90m",
        "rouge_vif" => "\x1B[91m",
        "vert_vif" => "\x1B[92m",
        "jaune_vif" => "\x1B[93m",
        "bleu_vif" => "\x1B[94m",
        _ => "\x1B[37m",
    };
    Ok(Value::Str(format!("{}{}\x1B[0m", code, text)))
}

pub fn terminal_style(style: &str, _line: usize) -> FariResult<Value> {
    let code = match style { "bold" => "\x1B[1m", "underline" => "\x1B[4m", "reverse" => "\x1B[7m", _ => "" };
    Ok(Value::Str(code.to_string()))
}

pub fn terminal_largeur(_line: usize) -> FariResult<Value> {
    use crossterm::terminal::size;
    Ok(Value::Int(size().map(|(w, _)| w as i64).unwrap_or(80)))
}

pub fn terminal_hauteur(_line: usize) -> FariResult<Value> {
    use crossterm::terminal::size;
    Ok(Value::Int(size().map(|(_, h)| h as i64).unwrap_or(24)))
}

pub fn curseur_position(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let row = args.first().and_then(|v| v.to_int()).unwrap_or(1);
    let col = args.get(1).and_then(|v| v.to_int()).unwrap_or(1);
    print!("\x1B[{};{}H", row, col);
    Ok(Value::Null)
}

pub fn terminal_info_systeme(_line: usize) -> FariResult<Value> {
    let mut m = IndexMap::new();
    m.insert("os".to_string(), Value::Str(std::env::consts::OS.to_string()));
    m.insert("arch".to_string(), Value::Str(std::env::consts::ARCH.to_string()));
    Ok(Value::Dict(FariDict::nouveau(m)))
}

// ─── Système ──────────────────────────────────────────────────────────────────

pub fn executer_commande(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let cmd = args.first().map(|v| v.to_display())
        .ok_or_else(|| FariError::at("executer_commande(): commande requise.", line))?;
    let output = std::process::Command::new("sh")
        .arg("-c").arg(&cmd)
        .output()
        .map_err(|e| FariError::at(format!("executer_commande(): {}", e), line))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let mut m = IndexMap::new();
    m.insert("sortie".to_string(), Value::Str(stdout.trim_end().to_string()));
    m.insert("erreur".to_string(), Value::Str(stderr.trim_end().to_string()));
    m.insert("code".to_string(), Value::Int(output.status.code().unwrap_or(-1) as i64));
    m.insert("succes".to_string(), Value::Bool(output.status.success()));
    Ok(Value::Dict(FariDict::nouveau(m)))
}

pub fn lancer_processus(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let cmd = args.first().map(|v| v.to_display())
        .ok_or_else(|| FariError::at("lancer_processus(): commande requise.", line))?;
    std::process::Command::new("sh").arg("-c").arg(&cmd).spawn()
        .map_err(|e| FariError::at(e.to_string(), line))?;
    Ok(Value::Null)
}

pub fn env_var(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let name = args.first().map(|v| v.to_display()).unwrap_or_default();
    Ok(std::env::var(&name).map(Value::Str).unwrap_or(Value::Null))
}

/// Toutes les variables d'environnement. Une variable dont le nom ou la
/// valeur n'est pas en UTF-8 est laissée de côté (`variable_systeme` la rend
/// `nul`), comme dans les programmes compilés.
pub fn env_tout(_line: usize) -> FariResult<Value> {
    let m: IndexMap<String, Value> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, Value::Str(v.into_string().ok()?))))
        .collect();
    Ok(Value::Dict(FariDict::nouveau(m)))
}

pub fn env_definir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    for v in args.iter().take(2) { super::io::refuser_octets(v, "env_definir", line)?; }
    let key = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("env_definir(): clé requise.", line))?;
    let val = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    fari_commun::environnement::verifier("env_definir", &key, Some(&val)).map_err(|m| FariError::at(m, line))?;
    std::env::set_var(&key, &val);
    Ok(Value::Null)
}
pub fn env_supprimer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let key = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("env_supprimer(): clé requise.", line))?;
    fari_commun::environnement::verifier("env_supprimer", &key, None).map_err(|m| FariError::at(m, line))?;
    std::env::remove_var(&key);
    Ok(Value::Null)
}
pub fn env_contient(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let key = args.first().map(|v| v.to_display()).unwrap_or_default();
    Ok(Value::Bool(std::env::var(&key).is_ok()))
}
pub fn env_charger_dotenv(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let path = args.first().map(|v| v.to_display()).unwrap_or_else(|| ".env".to_string());
    if let Ok(content) = std::fs::read_to_string(crate::paquet::chemin(&path).as_ref()) {
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() { continue; }
            if let Some(eq) = line.find('=') {
                let key = line[..eq].trim();
                let val = line[eq+1..].trim().trim_matches('"').trim_matches('\'');
                std::env::set_var(key, val);
            }
        }
    }
    Ok(Value::Null)
}

pub fn nom_hote_local(_line: usize) -> FariResult<Value> {
    Ok(Value::Str(hostname::get().map(|h| h.to_string_lossy().to_string()).unwrap_or_else(|_| "localhost".to_string())))
}

pub fn ip_locale(_line: usize) -> FariResult<Value> {
    Ok(Value::Str("127.0.0.1".to_string()))
}

pub fn ping_hote(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let host = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("ping_hote(): hôte requis.", line))?;
    let result = std::process::Command::new("ping").arg("-c").arg("1").arg("-W").arg("1").arg(&host).output();
    Ok(Value::Bool(result.map(|o| o.status.success()).unwrap_or(false)))
}

pub fn dns_resoudre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let host = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("dns_resoudre(): hôte requis.", line))?;
    use std::net::ToSocketAddrs;
    let addrs: Vec<Value> = format!("{}:80", host).to_socket_addrs()
        .map(|iter| iter.map(|a| Value::Str(a.ip().to_string())).collect())
        .unwrap_or_default();
    Ok(Value::List(FariList::nouvelle(addrs)))
}

pub fn memoire_info(_name: &str, _line: usize) -> FariResult<Value> {
    Ok(Value::Null) // Platform-specific, not easily portable
}

pub fn mesurer_temps(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let func = match args.first() { Some(Value::Func(f)) => f.clone(), _ => return Err(FariError::at("mesurer_temps(): fonction requise.", line)) };
    let func_args: Vec<Value> = args.into_iter().skip(1).collect();
    let start = std::time::Instant::now();
    let result = interp.call_user_func(&func, func_args, line)?;
    let elapsed = start.elapsed().as_secs_f64();
    let mut m = IndexMap::new();
    m.insert("resultat".to_string(), result);
    m.insert("duree".to_string(), Value::Float(elapsed));
    m.insert("ms".to_string(), Value::Float(elapsed * 1000.0));
    Ok(Value::Dict(FariDict::nouveau(m)))
}

pub fn ouvrir_navigateur(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let url = args.first().map(|v| v.to_display()).unwrap_or_default();
    let cmd = if cfg!(target_os = "macos") { "open" } else if cfg!(target_os = "windows") { "start" } else { "xdg-open" };
    let _ = std::process::Command::new(cmd).arg(&url).spawn();
    Ok(Value::Null)
}

// ─── Assertions ───────────────────────────────────────────────────────────────

use std::sync::atomic::{AtomicUsize, Ordering};
static TESTS_OK: AtomicUsize = AtomicUsize::new(0);
static TESTS_ECHEC: AtomicUsize = AtomicUsize::new(0);

pub fn asserter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if !args.first().cloned().unwrap_or(Value::Null).is_truthy() {
        let msg = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| "Assertion échouée.".to_string());
        return Err(FariError::at(msg, line));
    }
    Ok(Value::Null)
}

pub fn assaier_vrai(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if args.first().cloned().unwrap_or(Value::Null).is_truthy() {
        TESTS_OK.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Bool(true))
    } else {
        TESTS_ECHEC.fetch_add(1, Ordering::Relaxed);
        eprintln!("✗ assaier_vrai échoué à la ligne {}", line);
        Ok(Value::Bool(false))
    }
}
pub fn assaier_faux(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if !args.first().cloned().unwrap_or(Value::Null).is_truthy() {
        TESTS_OK.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Bool(true))
    } else {
        TESTS_ECHEC.fetch_add(1, Ordering::Relaxed);
        eprintln!("✗ assaier_faux échoué à la ligne {}", line);
        Ok(Value::Bool(false))
    }
}
pub fn assaier_egal(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = args.first().cloned().unwrap_or(Value::Null);
    let b = args.get(1).cloned().unwrap_or(Value::Null);
    if a.compare_eq(&b) {
        TESTS_OK.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Bool(true))
    } else {
        TESTS_ECHEC.fetch_add(1, Ordering::Relaxed);
        eprintln!("✗ assaier_egal échoué à la ligne {} : {:?} ≠ {:?}", line, a.to_display(), b.to_display());
        Ok(Value::Bool(false))
    }
}
pub fn assaier_proche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = args.first().and_then(|v| v.to_number()).unwrap_or(0.0);
    let b = args.get(1).and_then(|v| v.to_number()).unwrap_or(0.0);
    let tol = args.get(2).and_then(|v| v.to_number()).unwrap_or(1e-9);
    if (a - b).abs() <= tol {
        TESTS_OK.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Bool(true))
    } else {
        TESTS_ECHEC.fetch_add(1, Ordering::Relaxed);
        eprintln!("✗ assaier_proche échoué à la ligne {} : |{} - {}| = {} > {}", line, a, b, (a-b).abs(), tol);
        Ok(Value::Bool(false))
    }
}
pub fn rapport_tests(name: &str, _line: usize) -> FariResult<Value> {
    if name == "reinitialiser_tests" {
        TESTS_OK.store(0, Ordering::Relaxed);
        TESTS_ECHEC.store(0, Ordering::Relaxed);
        return Ok(Value::Null);
    }
    let ok = TESTS_OK.load(Ordering::Relaxed);
    let echec = TESTS_ECHEC.load(Ordering::Relaxed);
    println!("╔══════════════════════════════╗");
    println!("║ Rapport de tests             ║");
    println!("║ ✓ Réussis  : {:>3}            ║", ok);
    println!("║ ✗ Échoués  : {:>3}            ║", echec);
    println!("║ Total      : {:>3}            ║", ok + echec);
    println!("╚══════════════════════════════╝");
    let mut m = IndexMap::new();
    m.insert("reussis".to_string(), Value::Int(ok as i64));
    m.insert("echoues".to_string(), Value::Int(echec as i64));
    m.insert("total".to_string(), Value::Int((ok + echec) as i64));
    Ok(Value::Dict(FariDict::nouveau(m)))
}

// ─── Héritage / Introspection ──────────────────────────────────────────────────

pub fn est_instance(interp: &Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let obj = args.first().ok_or_else(|| FariError::at("est_instance(): objet requis.", line))?;
    if let Value::Instance(inst) = obj {
        // If no class name given, just check it's an instance
        let target = match args.get(1) {
            Some(v) => v.to_display(),
            None => return Ok(Value::Bool(true)),
        };
        // Walk inheritance chain
        let mut current = inst.class_name.clone();
        loop {
            if current == target { return Ok(Value::Bool(true)); }
            match interp.env.classes.get(&current).and_then(|d| d.parent.clone()) {
                Some(parent) => current = parent,
                None => return Ok(Value::Bool(false)),
            }
        }
    } else {
        Ok(Value::Bool(false))
    }
}

pub fn heriter(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let child = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("heriter(): nom enfant requis.", line))?;
    let parent = args.get(1).map(|v| v.to_display()).ok_or_else(|| FariError::at("heriter(): nom parent requis.", line))?;
    if let Some(def) = interp.env.classes.get_mut(&child) {
        def.parent = Some(parent);
    } else {
        return Err(FariError::at(format!("heriter(): archet '{}' inconnu.", child), line));
    }
    Ok(Value::Null)
}

pub fn inspecter(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    match args.first() {
        Some(v) => {
            println!("Type: {}", v.type_name());
            println!("Repr: {}", v.to_repr());
            Ok(v.clone())
        }
        None => {
            let mut m = IndexMap::new();
            m.insert("variables".to_string(), Value::Int(interp.env.scope_len() as i64));
            m.insert("archets".to_string(), Value::Int(interp.env.classes.len() as i64));
            Ok(Value::Dict(FariDict::nouveau(m)))
        }
    }
}

pub fn inspecter_archet(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let name = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("inspecter_archet(): nom requis.", line))?;
    if let Some(def) = interp.env.classes.get(&name) {
        let methods: Vec<Value> = def.methods.iter().map(|m| Value::Str(m.name.clone())).collect();
        let mut map = IndexMap::new();
        map.insert("nom".to_string(), Value::Str(name));
        map.insert("methodes".to_string(), Value::List(FariList::nouvelle(methods)));
        if let Some(p) = &def.parent { map.insert("parent".to_string(), Value::Str(p.clone())); }
        Ok(Value::Dict(FariDict::nouveau(map)))
    } else { Err(FariError::at(format!("inspecter_archet(): '{}' inconnu.", name), line)) }
}

pub fn inspecter_savir(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let name = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("inspecter_savir(): nom requis.", line))?;
    if let Some(Value::Func(f)) = interp.env.get(&name) {
        let params: Vec<Value> = f.params.iter().map(|p| Value::Str(p.clone())).collect();
        let mut m = IndexMap::new();
        m.insert("nom".to_string(), Value::Str(name));
        m.insert("params".to_string(), Value::List(FariList::nouvelle(params)));
        Ok(Value::Dict(FariDict::nouveau(m)))
    } else { Err(FariError::at(format!("inspecter_savir(): '{}' inconnu.", name), line)) }
}

pub fn lister_archets(interp: &mut Interpreter, _line: usize) -> FariResult<Value> {
    let names: Vec<Value> = interp.env.classes.keys().cloned().map(Value::Str).collect();
    Ok(Value::List(FariList::nouvelle(names)))
}

pub fn lister_savirs(interp: &mut Interpreter, _line: usize) -> FariResult<Value> {
    let names: Vec<Value> = interp.env.all_vars().into_iter()
        .filter(|(_, v)| matches!(v, Value::Func(_)))
        .map(|(k, _)| Value::Str(k)).collect();
    Ok(Value::List(FariList::nouvelle(names)))
}

pub fn variables_disponibles(interp: &mut Interpreter, _line: usize) -> FariResult<Value> {
    let vars: IndexMap<String, Value> = interp.env.all_vars();
    let m: IndexMap<String, Value> = vars.into_iter().map(|(k, v)| (k, Value::Str(v.type_name().to_string()))).collect();
    Ok(Value::Dict(FariDict::nouveau(m)))
}

// ─── Variables globales ───────────────────────────────────────────────────────

pub fn global_definir(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let key = args.first().map(|v| v.to_display()).ok_or_else(|| FariError::at("global_definir(): clé requise.", line))?;
    let val = args.into_iter().nth(1).unwrap_or(Value::Null);
    interp.env.set_global(&key, val);
    Ok(Value::Null)
}
pub fn global_obtenir(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let key = args.first().map(|v| v.to_display()).unwrap_or_default();
    Ok(interp.env.get_global(&key).unwrap_or(Value::Null))
}
pub fn global_supprimer(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let key = args.first().map(|v| v.to_display()).unwrap_or_default();
    interp.env.remove_global(&key);
    Ok(Value::Null)
}
pub fn global_lister(interp: &mut Interpreter, _line: usize) -> FariResult<Value> {
    let keys: Vec<Value> = interp.env.list_globals().into_iter().map(Value::Str).collect();
    Ok(Value::List(FariList::nouvelle(keys)))
}
