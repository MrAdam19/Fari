//! `fari compiler` : un programme Fari en exécutable natif autonome.
//!
//! Chaîne : AST annoté (`typage`) → analyse (sous-ensemble compilable,
//! portées) → IR (`fari-ir`) → code machine (`fari-gen-cranelift`) → éditeur
//! de liens ([`lieur`]) qui l'insère dans le socle (la runtime `fari-runtime`
//! compilée en exécutable statique). Voir COMPILATION.md.
//!
//! Niveau 4 : un programme entièrement typé se passe de la runtime, sous
//! Linux. Son IR n'a aucune instruction dynamique, le générateur ajoute ce
//! qu'il faut pour démarrer, écrire et rapporter une erreur, et
//! [`lieur_autonome`] en fait un exécutable de quelques kilo-octets.

pub mod abaisser;
pub mod analyse;
pub mod lieur;
pub mod lieur_autonome;
pub mod lieur_autonome_pe;
pub mod lieur_macho;
pub mod lieur_pe;
pub mod modules;

use std::path::{Path, PathBuf};

const USAGE: &str =
    "Usage : fari compiler programme.fari [-o exécutable] [--ir] [--autonome | --socle [fichier]] [--cible système]";

/// Systèmes pour lesquels on sait produire un exécutable : (nom Fari, triple).
const CIBLES: &[(&str, &str)] = &[
    ("linux-x86_64", "x86_64-unknown-linux-musl"),
    ("linux-aarch64", "aarch64-unknown-linux-musl"),
    ("windows-x86_64", "x86_64-pc-windows-gnu"),
    ("macos-aarch64", "aarch64-apple-darwin"),
    ("macos-x86_64", "x86_64-apple-darwin"),
];

/// Le système qui fait tourner `fari`, s'il fait partie des cibles.
fn cible_hote() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x86_64"),
        ("linux", "aarch64") => Some("linux-aarch64"),
        ("windows", "x86_64") => Some("windows-x86_64"),
        ("macos", "aarch64") => Some("macos-aarch64"),
        ("macos", "x86_64") => Some("macos-x86_64"),
        _ => None,
    }
}

/// Programme compilé : IR, puis exécutable.
pub struct Compile {
    pub ir: fari_ir::Module,
}

/// Compile un source Fari en IR. `fichier` est le nom que citeront les
/// messages d'erreur du programme (comme l'interpréteur).
pub fn vers_ir(source: &str, fichier: &str) -> Result<Compile, String> {
    vers_ir_en(source, fichier, false)?
}

/// Compile un source Fari en IR sans runtime (niveau 4). `Ok(Err(refus))` :
/// le programme demande la runtime ; `refus` nomme sa première
/// construction qui en demande une, et ce qu'il faudrait écrire.
pub fn vers_ir_autonome(source: &str, fichier: &str) -> Result<Result<Compile, String>, String> {
    vers_ir_en(source, fichier, true)
}

fn vers_ir_en(source: &str, fichier: &str, autonome: bool) -> Result<Result<Compile, String>, String> {
    let programme = crate::parser::parse(source).map_err(|e| e.with_file_si_absent(fichier).to_string())?;
    let integre = modules::integrer(programme, fichier).map_err(|e| rapport(&e.fichiers, e.erreur))?;
    let fichiers = integre.fichiers;
    let programme = integre.programme;
    let rapport = |e: analyse::Erreur| rapport(&fichiers, e);
    let a = analyse::analyser(&programme).map_err(rapport)?;
    let ir = if autonome {
        match abaisser::abaisser_autonome(&programme, &a, &fichiers.join("\0")).map_err(rapport)? {
            Ok(ir) => ir,
            Err(refus) => return Ok(Err(rapport_avec(TITRE_REFUS, &fichiers, refus))),
        }
    } else {
        abaisser::abaisser(&programme, &a, &fichiers.join("\0")).map_err(rapport)?
    };
    let incoherence = |e: String| format!("✦ Compilation impossible — [{fichier}] incohérence interne de l'IR : {e}");
    if autonome {
        // Un défaut du niveau 4 ne doit pas empêcher de compiler : refus, et
        // le mode automatique prend le socle (les tests le signalent).
        if let Err(e) = fari_ir::verifier(&ir).and_then(|()| fari_ir::autonome(&ir)) {
            return Ok(Err(format!("{TITRE_REFUS} — [{fichier}] incohérence interne de l'IR : {e}")));
        }
        return Ok(Ok(Compile { ir }));
    }
    fari_ir::verifier(&ir).map_err(incoherence)?;
    Ok(Ok(Compile { ir }))
}

/// Message d'une erreur de compilation, dans le fichier (programme ou
/// module) de sa ligne.
fn rapport(fichiers: &[String], e: analyse::Erreur) -> String {
    rapport_avec("✦ Compilation impossible", fichiers, e)
}

fn rapport_avec(titre: &str, fichiers: &[String], e: analyse::Erreur) -> String {
    let f = fichiers.get(modules::fichier_de(e.ligne)).or(fichiers.first()).map(String::as_str).unwrap_or("");
    let l = modules::ligne_vraie(e.ligne);
    let ligne = if l > 0 { format!("Ligne {l} — ") } else { String::new() };
    format!("{titre} — [{f}] {ligne}{}", modules::sans_marques(&e.message))
}

/// Exécutable sans runtime (niveau 4) : ELF (Linux) ou PE (Windows).
pub fn vers_executable_autonome(ir: &fari_ir::Module, triple: &str) -> Result<Vec<u8>, String> {
    vers_executable_autonome_avec(ir, triple, Instrumentation::Aucune)
}

/// Comme [`vers_executable_autonome`], éventuellement instrumenté (tests).
pub fn vers_executable_autonome_avec(ir: &fari_ir::Module, triple: &str, instrumentation: Instrumentation) -> Result<Vec<u8>, String> {
    let textes = ir.globales.contains(&fari_ir::Type::Texte) || ir.fonctions.iter().any(|f| f.locaux.contains(&fari_ir::Type::Texte));
    let emplacements = if textes { emplacements_de_rust().clone() } else { fari_gen_cranelift::Emplacements::default() };
    let options = fari_gen_cranelift::Options { instrumentation, emplacements };
    let objet = fari_gen_cranelift::generer_autonome_avec(ir, triple, &options)?;
    if triple.contains("-windows") {
        lieur_autonome_pe::lier_autonome_pe(&objet)
    } else {
        lieur_autonome::lier_autonome(&objet)
    }
}

pub use fari_gen_cranelift::Instrumentation;

/// Emplacements, dans la bibliothèque de Rust de ce `fari`, de la panique
/// « capacity overflow » de `str::repeat`, que l'interpréteur et le socle
/// donnent pour une répétition d'une taille impossible : relevés une fois,
/// en la provoquant (sans rien allouer : la taille est refusée avant).
fn emplacements_de_rust() -> &'static fari_gen_cranelift::Emplacements {
    static E: std::sync::OnceLock<fari_gen_cranelift::Emplacements> = std::sync::OnceLock::new();
    E.get_or_init(|| {
        let releve = |f: fn()| -> Option<String> {
            let lieu = std::sync::Arc::new(std::sync::Mutex::new(None));
            let l = lieu.clone();
            let avant = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                if let (Some(p), Ok(mut l)) = (info.location(), l.lock()) {
                    *l = Some(format!("{}:{}:{}", p.file(), p.line(), p.column()));
                }
            }));
            let _ = std::panic::catch_unwind(f);
            std::panic::set_hook(avant);
            lieu.lock().ok().and_then(|l| l.clone())
        };
        let defaut = fari_gen_cranelift::Emplacements::default();
        fari_gen_cranelift::Emplacements {
            // Comme `s.repeat(n.max(0) as usize)` de l'interpréteur : la
            // taille dépasse un mot, puis `isize::MAX`.
            produit: releve(|| drop(std::hint::black_box("abc").repeat(std::hint::black_box(i64::MAX as usize))))
                .unwrap_or(defaut.produit),
            capacite: releve(|| drop(std::hint::black_box("ab").repeat(std::hint::black_box(1usize << 62))))
                .unwrap_or(defaut.capacite),
        }
    })
}

/// Variable d'environnement du mode instrumenté (réservé aux tests ; voir
/// COMPILATION.md) : `1`, `fuite` ou `double`.
pub const VARIABLE_INSTRUMENTE: &str = "FARI_INSTRUMENTE";

/// Le mode instrumenté demandé par [`VARIABLE_INSTRUMENTE`], et sa valeur.
fn instrumentation_demandee() -> Result<(Instrumentation, String), String> {
    let v = match std::env::var(VARIABLE_INSTRUMENTE) {
        Ok(v) => v,
        Err(std::env::VarError::NotPresent) => return Ok((Instrumentation::Aucune, String::new())),
        Err(std::env::VarError::NotUnicode(_)) => return Err(format!("fari compiler : {VARIABLE_INSTRUMENTE} n'est pas un texte UTF-8")),
    };
    let i = match v.as_str() {
        "" => Instrumentation::Aucune,
        "1" => Instrumentation::Verifiee,
        "collisions" => Instrumentation::Collisions,
        "fuite" => Instrumentation::FuiteVoulue,
        "double" => Instrumentation::DoubleVoulue,
        autre => return Err(format!("fari compiler : {VARIABLE_INSTRUMENTE}=« {autre} » inconnu (1, collisions, fuite ou double ; réservé aux tests)")),
    };
    Ok((i, v))
}

/// Début du message d'un refus du niveau 4.
const TITRE_REFUS: &str = "✦ Compilation impossible sans runtime";

/// Exécutable complet : le code du programme lié dans le socle.
pub fn vers_executable(ir: &fari_ir::Module, triple: &str, socle: &[u8]) -> Result<Vec<u8>, String> {
    let objet = fari_gen_cranelift::generer(ir, triple)?;
    lieur::lier(socle, &objet, fari_gen_cranelift::SYMBOLE_ENTREE)
}

/// Le socle est-il celui de `cible`, pour le contrat binaire de ce `fari` ?
fn socle_valide(o: &[u8], cible: &str) -> bool {
    if crate::paquet::cible_de(o) != Some(cible) {
        return false;
    }
    let m = &fari_abi::MAGIQUE_SOCLE;
    o.windows(m.len()).position(|w| w == m).and_then(|i| o.get(i + m.len()..i + m.len() + 4))
        .is_some_and(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) == fari_abi::VERSION)
}

/// Le socle de la release de cette version de Fari : pris dans le cache
/// (`~/.cache/fari/socles/<version>/`), sinon téléchargé (empreinte SHA-256
/// vérifiée) puis gardé.
fn socle_telecharge(cible: &str) -> Result<PathBuf, String> {
    let version = env!("CARGO_PKG_VERSION");
    let nom = format!("fari-socle-{cible}");
    let dossier = crate::paquet::cache_fari().ok_or("dossier de cache introuvable")?.join("socles").join(version);
    let chemin = dossier.join(&nom);
    if std::fs::read(&chemin).is_ok_and(|o| socle_valide(&o, cible)) {
        return Ok(chemin);
    }
    // Pour les tests : une autre adresse que les releases de GitHub.
    let source = std::env::var("FARI_SOCLE_SOURCE").unwrap_or_else(|_| "https://github.com/MrAdam19/Fari/releases/download".into());
    let url = format!("{}/v{version}/{nom}", source.trim_end_matches('/'));
    eprintln!("Téléchargement du socle de compilation de Fari {version} pour {cible}…");
    let o = crate::mise_a_jour::telecharger_verifie(&url).map_err(|e| {
        format!("pas de socle de compilation {version} pour {cible} : {e}\n  Sans réseau, ou si cette version n'est pas publiée : \
                 --socle fichier ; depuis les sources de Fari : {}", construire_socle(cible))
    })?;
    if !socle_valide(&o, cible) {
        return Err(format!("« {url} » n'est pas un socle de compilation de Fari {version} pour {cible}"));
    }
    std::fs::create_dir_all(&dossier).map_err(|e| format!("cache {} ({e})", dossier.display()))?;
    let partiel = dossier.join(format!("{nom}.{}.partiel", std::process::id()));
    std::fs::write(&partiel, &o).and_then(|()| std::fs::rename(&partiel, &chemin)).map_err(|e| {
        let _ = std::fs::remove_file(&partiel);
        format!("cache {} ({e})", dossier.display())
    })?;
    Ok(chemin)
}

/// La commande qui construit le socle de `cible` depuis les sources.
fn construire_socle(cible: &str) -> String {
    let triple = CIBLES.iter().find(|(c, _)| *c == cible).map_or("x86_64-unknown-linux-musl", |(_, t)| *t);
    let commande = format!("cargo build -p fari-runtime --bin fari-socle --profile socle --target {triple}");
    if cible.starts_with("macos") {
        format!("{commande} (sur un Mac)")
    } else {
        commande
    }
}

/// Où trouver le socle de `cible` : `--socle`, puis la variable
/// `FARI_SOCLE`, puis à côté de `fari` (`fari-socle-<cible>`), puis dans
/// l'arbre de compilation de Fari, enfin dans la release de cette version
/// (téléchargé une fois).
fn trouver_socle(cible: &str, donne: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = donne {
        return Ok(p.to_path_buf());
    }
    if let Some(p) = std::env::var_os("FARI_SOCLE").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(p));
    }
    let mut essais = Vec::new();
    if let Some(dossier) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        essais.push(dossier.join(format!("fari-socle-{cible}")));
        let triple = CIBLES.iter().find(|(c, _)| *c == cible).map(|(_, t)| *t).unwrap_or_default();
        // `target/debug/fari` → `target/<triple>/socle/fari-socle`.
        let nom = if cible.starts_with("windows") { "fari-socle.exe" } else { "fari-socle" };
        essais.push(dossier.join("..").join(triple).join("socle").join(nom));
    }
    match essais.into_iter().find(|p| p.is_file()) {
        Some(p) => Ok(p),
        None => socle_telecharge(cible),
    }
}

/// `fari compiler …` : rend le code de sortie.
pub fn lancer(args: &[String]) -> i32 {
    let mut source = None;
    let mut sortie = None;
    let mut socle = None;
    let mut cible = None;
    let mut ir = false;
    let mut autonome = false;
    let mut force_socle = false;
    let mut i = 0;
    while i < args.len() {
        let suivant = |i: usize| args.get(i + 1).cloned();
        match args[i].as_str() {
            "-o" | "--sortie" => match suivant(i) {
                Some(v) => { sortie = Some(PathBuf::from(v)); i += 1; }
                None => { eprintln!("fari compiler : -o attend un nom de fichier\n{USAGE}"); return 2; }
            },
            // `--socle` force la runtime ; suivi d'un fichier, c'est le socle à prendre.
            "--socle" => {
                force_socle = true;
                if let Some(v) = suivant(i).filter(|v| !v.starts_with('-') && !v.ends_with(".fari")) {
                    socle = Some(PathBuf::from(v));
                    i += 1;
                }
            }
            "--autonome" => autonome = true,
            "--cible" => match suivant(i) {
                Some(v) => { cible = Some(v); i += 1; }
                None => { eprintln!("fari compiler : --cible attend un système\n{USAGE}"); return 2; }
            },
            "--ir" => ir = true,
            "-h" | "--help" | "--aide" => { println!("{USAGE}"); return 0; }
            a if a.starts_with('-') && a.len() > 1 => { eprintln!("fari compiler : option inconnue « {a} »\n{USAGE}"); return 2; }
            a if source.is_none() => source = Some(a.to_string()),
            a => { eprintln!("fari compiler : un seul programme à la fois (« {a} » en trop)\n{USAGE}"); return 2; }
        }
        i += 1;
    }
    let Some(source) = source else {
        eprintln!("{USAGE}");
        return 2;
    };
    let (instrumentation, valeur) = match instrumentation_demandee() {
        Ok(i) => i,
        Err(e) => { eprintln!("{e}"); return 2; }
    };
    // La ligne du mode signale le mode instrumenté (sans effet sur le socle).
    let mode_autonome = if instrumentation.active() {
        format!("{MODE_AUTONOME}, instrumenté ({VARIABLE_INSTRUMENTE}={valeur}, pour les tests)")
    } else {
        MODE_AUTONOME.to_string()
    };
    let sans_effet = if instrumentation.active() { format!(" ; {VARIABLE_INSTRUMENTE} sans effet (niveau 4 seulement)") } else { String::new() };
    if autonome && force_socle {
        eprintln!("fari compiler : --autonome (sans runtime) et --socle (avec la runtime) s'excluent\n{USAGE}");
        return 2;
    }
    let cible = match cible.or_else(|| cible_hote().map(String::from)) {
        Some(c) => c,
        None => {
            eprintln!("fari compiler : ce système n'est pas encore une cible ; précisez --cible ({})",
                CIBLES.iter().map(|(c, _)| *c).collect::<Vec<_>>().join(", "));
            return 2;
        }
    };
    let Some(&(_, triple)) = CIBLES.iter().find(|(c, _)| *c == cible) else {
        eprintln!("fari compiler : cible « {cible} » pas encore prise en charge (prises en charge : {})",
            CIBLES.iter().map(|(c, _)| *c).collect::<Vec<_>>().join(", "));
        return 2;
    };
    let texte = match std::fs::read_to_string(&source) {
        Ok(t) => t,
        Err(e) => { eprintln!("✦ Sagrament rompu — impossible de lire '{source}': {e}"); return 1; }
    };
    // Le niveau 4 : Linux et Windows x86-64 ; pas encore macOS.
    let linux = cible.starts_with("linux-");
    let windows = cible == "windows-x86_64";
    if autonome && !linux && !windows {
        eprintln!("fari compiler : --autonome (niveau 4, sans runtime) ne vise pas encore macOS (cible « {cible} »)");
        return 2;
    }
    let sortie = sortie.unwrap_or_else(|| {
        let p = Path::new(&source);
        let mut nom = p.file_stem().map(|s| s.to_os_string()).unwrap_or_else(|| "programme".into());
        if cible.starts_with("windows") {
            nom.push(".exe");
        }
        p.with_file_name(nom)
    });
    if !ir && sortie == Path::new(&source) {
        eprintln!("fari compiler : l'exécutable remplacerait le programme source ; choisissez un autre nom avec -o");
        return 2;
    }
    let ecrire = |octets: &[u8]| match ecrire_executable(&sortie, octets) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("fari compiler : impossible d'écrire « {} » : {e}", sortie.display());
            1
        }
    };

    // Mode automatique : sans runtime si tout le programme le permet (Linux,
    // Windows) ; sinon le socle, avec la raison.
    let mut raison = if force_socle { "demandé par --socle" } else { "le niveau 4 ne vise pas encore macOS" }.to_string();
    if (linux || windows) && !force_socle {
        match vers_ir_autonome(&texte, &source) {
            Err(e) => { eprintln!("{e}"); return 1; }
            Ok(Ok(compile)) => {
                if ir {
                    eprintln!("{mode_autonome}");
                    print!("{}", compile.ir);
                    return 0;
                }
                match vers_executable_autonome_avec(&compile.ir, triple, instrumentation) {
                    Ok(x) => {
                        eprintln!("{mode_autonome}");
                        return ecrire(&x);
                    }
                    Err(e) if autonome => { eprintln!("fari compiler : {e}"); return 1; }
                    Err(e) => raison = format!("génération sans runtime impossible : {e}"),
                }
            }
            Ok(Err(refus)) if autonome => { eprintln!("{refus}"); return 1; }
            Ok(Err(refus)) => {
                let r = refus.strip_prefix(TITRE_REFUS).map(|r| r.trim_start_matches(" — ")).unwrap_or(&refus);
                // Une seule ligne, suggestion « ↳ … » comprise.
                let r = r.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
                raison = format!("sans runtime impossible : {r}");
            }
        }
    }
    let compile = match vers_ir(&texte, &source) {
        Ok(c) => c,
        Err(e) => { eprintln!("{e}"); return 1; }
    };
    eprintln!("{MODE_SOCLE} — {raison}{sans_effet}");
    if ir {
        print!("{}", compile.ir);
        return 0;
    }
    let socle = match trouver_socle(&cible, socle.as_deref()).and_then(|p| {
        std::fs::read(&p).map_err(|e| format!("impossible de lire le socle « {} » : {e}", p.display()))
    }) {
        Ok(s) => s,
        Err(e) => { eprintln!("fari compiler : {e}"); return 1; }
    };
    match vers_executable(&compile.ir, triple, &socle) {
        Ok(x) => ecrire(&x),
        Err(e) => { eprintln!("fari compiler : {e}"); 1 }
    }
}

/// Ligne annonçant le mode retenu (sur la sortie d'erreur).
pub const MODE_AUTONOME: &str = "fari compiler : mode autonome (niveau 4, sans runtime)";
pub const MODE_SOCLE: &str = "fari compiler : mode socle (runtime incluse)";

/// Écrit l'exécutable (fichier temporaire puis renommage : un exécutable en
/// cours d'utilisation n'est pas abîmé).
fn ecrire_executable(chemin: &Path, octets: &[u8]) -> std::io::Result<()> {
    let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temporaire = chemin.with_file_name(format!(".{nom}.fari-tmp"));
    std::fs::write(&temporaire, octets)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temporaire, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&temporaire, chemin).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporaire);
    })
}
