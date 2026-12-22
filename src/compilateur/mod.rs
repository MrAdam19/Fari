//! `fari compiler` : un programme Fari en exécutable natif autonome.
//!
//! Chaîne : AST annoté (`typage`) → analyse (sous-ensemble compilable,
//! portées) → IR (`fari-ir`) → code machine (`fari-gen-cranelift`) → éditeur
//! de liens ([`lieur`]) qui l'insère dans le socle (la runtime `fari-runtime`
//! compilée en exécutable statique). Voir COMPILATION.md.

pub mod abaisser;
pub mod analyse;
pub mod lieur;

use std::path::{Path, PathBuf};

const USAGE: &str = "Usage : fari compiler programme.fari [-o exécutable] [--ir] [--socle fichier] [--cible système]";

/// Systèmes pour lesquels on sait produire un exécutable : (nom Fari, triple).
const CIBLES: &[(&str, &str)] = &[("linux-x86_64", "x86_64-unknown-linux-musl")];

/// Le système qui fait tourner `fari`, s'il fait partie des cibles.
fn cible_hote() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x86_64"),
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
    let programme = crate::parser::parse(source).map_err(|e| e.with_file_si_absent(fichier).to_string())?;
    let rapport = |e: analyse::Erreur| {
        let ligne = if e.ligne > 0 { format!("Ligne {} — ", e.ligne) } else { String::new() };
        format!("✦ Compilation impossible — [{fichier}] {ligne}{}", e.message)
    };
    let a = analyse::analyser(&programme).map_err(rapport)?;
    let ir = abaisser::abaisser(&programme, &a, fichier).map_err(rapport)?;
    fari_ir::verifier(&ir).map_err(|e| format!("✦ Compilation impossible — [{fichier}] incohérence interne de l'IR : {e}"))?;
    Ok(Compile { ir })
}

/// Exécutable complet : le code du programme lié dans le socle.
pub fn vers_executable(ir: &fari_ir::Module, triple: &str, socle: &[u8]) -> Result<Vec<u8>, String> {
    let objet = fari_gen_cranelift::generer(ir, triple)?;
    lieur::lier(socle, &objet, fari_gen_cranelift::SYMBOLE_ENTREE)
}

/// Où trouver le socle de `cible` : `--socle`, puis la variable
/// `FARI_SOCLE`, puis à côté de `fari` (`fari-socle-<cible>`), puis dans
/// l'arbre de compilation de Fari.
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
        essais.push(dossier.join("..").join(triple).join("socle").join("fari-socle"));
    }
    essais.into_iter().find(|p| p.is_file()).ok_or_else(|| {
        format!(
            "socle de compilation pour {cible} introuvable : il faut le fichier « fari-socle-{cible} » à côté de fari \
             (ou --socle fichier, ou la variable FARI_SOCLE). Depuis les sources de Fari : \
             cargo build -p fari-runtime --bin fari-socle --profile socle --target x86_64-unknown-linux-musl"
        )
    })
}

/// `fari compiler …` : rend le code de sortie.
pub fn lancer(args: &[String]) -> i32 {
    let mut source = None;
    let mut sortie = None;
    let mut socle = None;
    let mut cible = None;
    let mut ir = false;
    let mut i = 0;
    while i < args.len() {
        let suivant = |i: usize| args.get(i + 1).cloned();
        match args[i].as_str() {
            "-o" | "--sortie" => match suivant(i) {
                Some(v) => { sortie = Some(PathBuf::from(v)); i += 1; }
                None => { eprintln!("fari compiler : -o attend un nom de fichier\n{USAGE}"); return 2; }
            },
            "--socle" => match suivant(i) {
                Some(v) => { socle = Some(PathBuf::from(v)); i += 1; }
                None => { eprintln!("fari compiler : --socle attend un fichier\n{USAGE}"); return 2; }
            },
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
    let compile = match vers_ir(&texte, &source) {
        Ok(c) => c,
        Err(e) => { eprintln!("{e}"); return 1; }
    };
    if ir {
        print!("{}", compile.ir);
        return 0;
    }
    let sortie = sortie.unwrap_or_else(|| {
        let p = Path::new(&source);
        let nom = p.file_stem().map(|s| s.to_os_string()).unwrap_or_else(|| "programme".into());
        p.with_file_name(nom)
    });
    if sortie == Path::new(&source) {
        eprintln!("fari compiler : l'exécutable remplacerait le programme source ; choisissez un autre nom avec -o");
        return 2;
    }
    let socle = match trouver_socle(&cible, socle.as_deref()).and_then(|p| {
        std::fs::read(&p).map_err(|e| format!("impossible de lire le socle « {} » : {e}", p.display()))
    }) {
        Ok(s) => s,
        Err(e) => { eprintln!("fari compiler : {e}"); return 1; }
    };
    let executable = match vers_executable(&compile.ir, triple, &socle) {
        Ok(x) => x,
        Err(e) => { eprintln!("fari compiler : {e}"); return 1; }
    };
    if let Err(e) = ecrire_executable(&sortie, &executable) {
        eprintln!("fari compiler : impossible d'écrire « {} » : {e}", sortie.display());
        return 1;
    }
    0
}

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
