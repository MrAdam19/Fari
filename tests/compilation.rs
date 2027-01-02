//! `fari compiler` : tests différentiels.
//!
//! Chaque programme est exécuté deux fois : par l'interpréteur
//! (`fari prog.fari`) et compilé en exécutable natif (`fari compiler`) puis
//! lancé. Sortie, erreurs et code de retour doivent être identiques.
//!
//! Le socle (la runtime en exécutable statique) est construit une fois, dans
//! un dossier de compilation à part (la compilation des tests garde le
//! verrou du dossier principal) ; `FARI_SOCLE` peut en donner un tout prêt.
//! Il faut la cible Rust `<processeur>-unknown-linux-musl`.
//!
//! Par défaut, les programmes sont compilés pour cette machine. Pour un
//! autre système : `FARI_TEST_CIBLE=linux-aarch64` (ou `windows-x86_64`,
//! `macos-aarch64`, `macos-x86_64`) et, pour lancer les programmes,
//! `FARI_TEST_LANCEUR=qemu-aarch64` (ou `wine`). Le socle macOS ne se
//! construit que sur un Mac : il faut alors le donner (`FARI_SOCLE`). Avec `FARI_TEST_EXPORT=dossier`, chaque programme compilé du
//! corpus y est copié avec ce que l'interpréteur a produit, pour le
//! vérifier sur un autre système (la CI le fait sur un vrai Windows). Sans
//! lanceur pour un autre système, les programmes sont seulement compilés
//! (et exportés), pas lancés.

#![cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::cell::Cell;
use std::sync::OnceLock;

#[path = "compilation/autonome.rs"]
mod autonome;

const FARI: &str = env!("CARGO_BIN_EXE_fari");

/// Système visé : `FARI_TEST_CIBLE`, sinon celui de cette machine.
fn cible() -> String {
    std::env::var("FARI_TEST_CIBLE").ok().filter(|c| !c.is_empty()).unwrap_or_else(|| format!("linux-{}", std::env::consts::ARCH))
}

/// `--cible …` quand on vise un autre système ; rien sinon (la cible par
/// défaut, cette machine, reste ainsi essayée).
fn option_cible() -> Vec<String> {
    match std::env::var("FARI_TEST_CIBLE") {
        Ok(c) if !c.is_empty() => vec!["--cible".into(), c],
        _ => Vec::new(),
    }
}

/// Triple Rust du socle de la cible.
fn triple() -> &'static str {
    match cible().as_str() {
        "linux-x86_64" => "x86_64-unknown-linux-musl",
        "linux-aarch64" => "aarch64-unknown-linux-musl",
        "windows-x86_64" => "x86_64-pc-windows-gnu",
        "macos-aarch64" => "aarch64-apple-darwin",
        "macos-x86_64" => "x86_64-apple-darwin",
        autre => panic!("FARI_TEST_CIBLE « {autre} » : linux-x86_64, linux-aarch64, windows-x86_64, macos-aarch64 ou macos-x86_64"),
    }
}

/// La cible est-elle Windows ?
fn windows() -> bool {
    cible().starts_with("windows")
}

/// La cible est-elle macOS ?
fn macos() -> bool {
    cible().starts_with("macos")
}

/// Nom de fichier de l'exécutable `nom` pour la cible.
fn exe(nom: &str) -> String {
    if windows() { format!("{nom}.exe") } else { nom.to_string() }
}

/// Peut-on lancer ici les programmes compilés ? Oui pour cette machine ou
/// avec un lanceur (émulateur) ; sinon, ils sont seulement compilés.
fn lancable() -> bool {
    std::env::var_os("FARI_TEST_LANCEUR").is_some_and(|l| !l.is_empty())
        || cible() == format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Commande qui lance le programme compilé `chemin` : directement, ou par
/// l'émulateur `FARI_TEST_LANCEUR`.
fn natif(chemin: impl AsRef<Path>) -> Command {
    match std::env::var_os("FARI_TEST_LANCEUR").filter(|l| !l.is_empty()) {
        Some(lanceur) => {
            let mut c = Command::new(lanceur);
            c.arg(chemin.as_ref());
            c
        }
        None => Command::new(chemin.as_ref()),
    }
}

fn socle() -> &'static Path {
    static SOCLE: OnceLock<PathBuf> = OnceLock::new();
    SOCLE.get_or_init(|| {
        if let Some(p) = std::env::var_os("FARI_SOCLE").filter(|p| !p.is_empty()) {
            return PathBuf::from(p);
        }
        assert!(!macos(), "le socle macOS se construit sur un Mac (cargo build -p fari-runtime --bin fari-socle --profile socle) : donnez-le par FARI_SOCLE");
        let dossier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("socle");
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let triple = triple();
        let mut commande = Command::new(cargo);
        commande
            .args(["build", "--quiet", "-p", "fari-runtime", "--bin", "fari-socle", "--profile", "socle"])
            .args(["--target", triple])
            .env("CARGO_TARGET_DIR", &dossier)
            .current_dir(env!("CARGO_MANIFEST_DIR"));
        // Linux pour un autre processeur : pas besoin de compilateur C,
        // l'éditeur de liens livré avec Rust suffit (le socle est statique).
        // Windows : celui de MinGW (`x86_64-w64-mingw32-gcc`).
        let lieur = format!("CARGO_TARGET_{}_LINKER", triple.to_uppercase().replace('-', "_"));
        if triple.ends_with("linux-musl") && !triple.starts_with(std::env::consts::ARCH) && std::env::var_os(&lieur).is_none() {
            commande.env(&lieur, "rust-lld");
        }
        let statut = commande.status().expect("lancer cargo pour construire le socle");
        assert!(statut.success(), "construction du socle impossible (rustup target add {triple} ? MinGW pour Windows ?)");
        dossier.join(triple).join("socle").join(exe("fari-socle"))
    })
}

/// Dossier vide propre au test.
fn dossier(nom: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("compilation").join(nom);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn texte(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
}

thread_local! {
    /// Contrôle des marques des listes (`FARI_CONTROLE_MARQUES=1`) pour les
    /// programmes du test en cours (voir [`controle_des_marques`]).
    static CONTROLE: Cell<bool> = const { Cell::new(false) };
}

/// Les programmes de ce test (interprétés, compilés et lancés) tournent avec
/// le contrôle des marques : après chaque instruction et chaque erreur
/// attrapée, aucune liste accessible n'attend encore le type de sa place.
fn controle_des_marques() {
    CONTROLE.set(true);
}

fn avec_controle(c: &mut Command) -> &mut Command {
    if CONTROLE.get() {
        c.env("FARI_CONTROLE_MARQUES", "1");
    }
    c
}

/// Compile `prog.fari` dans `d` ; rend la sortie de `fari compiler`.
fn compiler(d: &Path) -> Output {
    avec_controle(Command::new(FARI)
        .args(["compiler", "prog.fari", "-o", &exe("prog")])
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .current_dir(d))
        .output()
        .unwrap()
}

#[derive(Debug, PartialEq)]
struct Execution {
    sortie: String,
    erreurs: String,
    code: Option<i32>,
}

fn executer(commande: &mut Command) -> Execution {
    let o = commande.stdin(Stdio::null()).output().unwrap();
    Execution { sortie: texte(&o.stdout), erreurs: texte(&o.stderr), code: o.status.code() }
}

/// Exécute `source` interprété et compilé ; vérifie que tout est identique.
/// Compilé sans runtime (niveau 4, choisi automatiquement), il l'est aussi
/// avec le socle (`--socle`) : les deux exécutables doivent faire pareil.
fn deux_fois(nom: &str, source: &str) -> Execution {
    let d = dossier(nom);
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let interprete = executer(avec_controle(Command::new(FARI).arg("prog.fari").current_dir(&d)));
    let c = compiler(&d);
    assert!(c.status.success(), "[{nom}] compilation refusée :\n{}", texte(&c.stderr));
    exporter(nom, &d, "egal", &interprete);
    let mut executables = vec![exe("prog")];
    if mode_autonome(&c) {
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "[{nom}] compilation avec le socle refusée :\n{}", texte(&s.stderr));
        assert!(texte(&s.stderr).contains("mode socle"), "[{nom}] {}", texte(&s.stderr));
        executables.push(exe("prog_socle"));
    }
    if !lancable() {
        return interprete;
    }
    for x in executables {
        let natif = executer(avec_controle(natif(d.join(&x)).current_dir(&d)));
        assert_eq!(natif, interprete, "[{nom}] le programme compilé ({x}) diffère de l'interpréteur");
    }
    interprete
}

/// Compile `prog.fari` dans `d` avec `options`, vers `sortie`.
fn compiler_avec(d: &Path, options: &[&str], sortie: &str) -> Output {
    avec_controle(Command::new(FARI)
        .args(["compiler", "prog.fari", "-o", &exe(sortie)])
        .args(options)
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .current_dir(d))
        .output()
        .unwrap()
}

/// Le compilateur a-t-il choisi le niveau 4 (sans runtime) ?
fn mode_autonome(c: &Output) -> bool {
    let e = texte(&c.stderr);
    assert!(e.contains("fari compiler : mode "), "ligne du mode absente : {e}");
    assert!(!e.contains("incohérence interne"), "défaut du niveau 4 : {e}");
    e.contains("fari compiler : mode autonome (niveau 4, sans runtime)")
}

/// Avec `FARI_TEST_EXPORT` : copie l'exécutable et ce qu'il doit produire,
/// pour un essai ailleurs. `genre` : « egal » (sortie, erreurs et code de
/// retour identiques à ceux de l'interpréteur), « pile » (pile épuisée :
/// la sortie, puis le message de Rust et un arrêt anormal) ou « tuyau »
/// (sortie fermée après la première ligne : code 141, aucune erreur).
fn exporter(nom: &str, d: &Path, genre: &str, attendu: &Execution) {
    exporter_exe(nom, d, "prog", genre, attendu);
}

/// Comme [`exporter`], pour l'exécutable `executable` de `d`.
fn exporter_exe(nom: &str, d: &Path, executable: &str, genre: &str, attendu: &Execution) {
    let Some(dossier) = std::env::var_os("FARI_TEST_EXPORT").filter(|e| !e.is_empty()) else { return };
    let dossier = PathBuf::from(dossier);
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::copy(d.join(exe(executable)), dossier.join(exe(nom))).unwrap();
    std::fs::write(dossier.join(format!("{nom}.genre")), genre).unwrap();
    std::fs::write(dossier.join(format!("{nom}.sortie")), &attendu.sortie).unwrap();
    std::fs::write(dossier.join(format!("{nom}.erreurs")), &attendu.erreurs).unwrap();
    let code = attendu.code.map_or("signal".to_string(), |c| c.to_string());
    std::fs::write(dossier.join(format!("{nom}.code")), code).unwrap();
}

/// Comme [`deux_fois`], et la sortie doit être `attendu` (code 0).
fn identique(nom: &str, source: &str, attendu: &str) {
    let r = deux_fois(nom, source);
    assert_eq!(r.sortie, attendu, "[{nom}] sortie inattendue ; erreurs : {}", r.erreurs);
    assert_eq!(r.code, Some(0), "[{nom}] erreurs : {}", r.erreurs);
}

/// Comme [`deux_fois`], et le programme doit échouer avec ce message.
fn erreur(nom: &str, source: &str, sortie: &str, message: &str) {
    let r = deux_fois(nom, source);
    assert_eq!(r.sortie, sortie, "[{nom}]");
    assert_eq!(r.erreurs.trim_end(), message, "[{nom}]");
    assert_eq!(r.code, Some(1), "[{nom}]");
}

/// Exécute avec `entree` sur l'entrée standard.
fn executer_avec_entree(commande: &mut Command, entree: &str) -> Execution {
    use std::io::Write;
    let mut enfant = commande.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    enfant.stdin.take().unwrap().write_all(entree.as_bytes()).unwrap();
    let o = enfant.wait_with_output().unwrap();
    Execution { sortie: texte(&o.stdout), erreurs: texte(&o.stderr), code: o.status.code() }
}

/// Comme [`identique`], avec `entree` sur l'entrée standard des deux
/// programmes. Pas exporté : les essais sur un vrai Windows ou un vrai Mac
/// lancent les programmes sans entrée.
fn identique_avec_entree(nom: &str, source: &str, entree: &str, attendu: &str) {
    let d = dossier(nom);
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let interprete = executer_avec_entree(Command::new(FARI).arg("prog.fari").current_dir(&d), entree);
    assert_eq!((interprete.sortie.as_str(), interprete.code), (attendu, Some(0)), "[{nom}] {}", interprete.erreurs);
    let c = compiler(&d);
    assert!(c.status.success(), "[{nom}] compilation refusée :\n{}", texte(&c.stderr));
    if !lancable() {
        return;
    }
    let natif = executer_avec_entree(natif(d.join(exe("prog"))).current_dir(&d), entree);
    assert_eq!(natif, interprete, "[{nom}] le programme compilé diffère de l'interpréteur");
}

/// Le compilateur doit refuser le programme avec un message contenant `fragment`.
fn refuse(nom: &str, source: &str, fragment: &str) {
    let d = dossier(nom);
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let c = compiler(&d);
    let e = texte(&c.stderr);
    assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé ; erreurs : {e}");
    assert!(e.contains("Compilation impossible") && e.contains(fragment), "[{nom}] message : {e}");
    assert!(!d.join(exe("prog")).exists(), "[{nom}] aucun exécutable ne doit être produit");
}

// ─── Arithmétique ─────────────────────────────────────────────────────────

#[test]
fn entiers() {
    identique("entiers", "dist 1 + 2 * 3\ndist (1 + 2) * 3\ndist 7 - 10\ndist -5 + 2\ndist 2 ** 10\ndist 0 - 0\n",
        "7\n9\n-3\n-3\n1024\n0\n");
}

#[test]
fn divisions() {
    identique("divisions",
        "dist 7 / 2\ndist 8 / 2\ndist 7 // 2\ndist -7 // 2\ndist 7 // -2\ndist 7 % 3\ndist -7 % 3\ndist 7 % -3\ndist 1 / 3\n",
        "3.5\n4.0\n3\n-4\n-4\n1\n2\n-2\n0.3333333333\n");
    erreur("division_par_zero", "dist 1\ndist 1 / 0\ndist 2\n", "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Division par zéro.");
}

#[test]
fn division_par_zero_entiere() {
    deux_fois("zero_plancher", "dist 1 // 0\n");
    deux_fois("zero_modulo", "dist 5 % 0\n");
    deux_fois("zero_reel", "dist 1.5 / 0\n");
}

#[test]
fn grands_entiers() {
    identique("grands",
        "dist 9223372036854775807 + 1\ndist -9223372036854775807 - 10\ndist 3037000500 * 3037000500\ndist 2 ** 200\n\
         dist 123456789012345678901234567890\ndist 123456789012345678901234567890 - 123456789012345678901234567889\n\
         dist (2 ** 64) // 3\ndist (2 ** 64) % 7\ndist -(-9223372036854775807 - 1)\n",
        "9223372036854775808\n-9223372036854775817\n9223372037000250000\n1606938044258990275541962092341162602522202993782792835301376\n\
         123456789012345678901234567890\n1\n6148914691236517205\n2\n9223372036854775808\n");
}

#[test]
fn reels() {
    identique("reels",
        "dist 1.5 + 2\ndist 0.1 + 0.2\ndist 2 * 0.5\ndist 1e300 * 1e300\ndist -1e300 * 1e300\ndist 10 / 4\ndist 2 ** 0.5\n\
         dist 2 ** -1\ndist 1.0\ndist 3.0 * 2\ndist 1e21\ndist 1e-7\ndist 123456789.125\n",
        "3.5\n0.3\n1.0\n∞\n-∞\n2.5\n1.4142135624\n0.5\n1.0\n6.0\n1000000000000000000000.0\n0.0000001\n123456789.125\n");
}

#[test]
fn comparaisons() {
    identique("comparaisons",
        "dist 1 < 2\ndist 2 <= 2\ndist 3 > 4\ndist 1 = 1.0\ndist 1 != 2\ndist \"a\" < \"b\"\ndist \"a\" = \"a\"\n\
         dist 1 = \"1\"\ndist 9223372036854775807 + 1 > 9223372036854775807\ndist 0.1 + 0.2 = 0.3\ndist nul = nul\n\
         dist vrai = 1\ndist 2 ** 70 > 1e20\ndist 2 ** 53 + 1 = 9007199254740992.0\n",
        "vrai\nvrai\nfaux\nvrai\nvrai\nvrai\nvrai\nfaux\nvrai\nfaux\nvrai\nvrai\nvrai\nvrai\n");
    deux_fois("comparaison_impossible", "dist 1\ndist 1 < \"a\"\n");
}

#[test]
fn textes() {
    identique("textes",
        "quet nom <- \"Adam\"\ndist \"Bonjor, \" + nom + \" !\"\ndist \"n = {1 + 2}\"\ndist \"ab\" * 3\ndist 2 * \"ab\"\n\
         dist \"x\" + 1.5\ndist \"x\" + vrai\ndist \"x\" + nul\ndist \"{nom}{nom}\"\ndist \"\"\n",
        "Bonjor, Adam !\nn = 3\nababab\nabab\nx1.5\nxvrai\nxnul\nAdamAdam\n\n");
    deux_fois("texte_moins", "dist \"a\" - 1\n");
}

#[test]
fn affichage_predefini() {
    identique("dist_appel",
        "dist(\"Bonjor\")\ndist(\"a\", 1, 2.5, vrai, nul)\ndist()\ndire(\"x\")\nafficher(1 + 1)\nimprimer(2 ** 70, \"!\")\n\
         ecrire_ecran(\"e\")\nquet r <- dist(\"z\")\ndist r\n",
        "Bonjor\na 1 2.5 vrai nul\n\nx\n2\n1180591620717411303424 !\ne\nz\nnul\n");
    // Une fonction du programme du même nom passe avant la prédéfinie.
    identique("dist_redefini", "savir afficher(x):\n    dist \"<{x}>\"\nci fine\nafficher(3)\n", "<3>\n");
}

#[test]
fn logique() {
    identique("logique",
        "dist vrai et faux\ndist vrai ou faux\ndist non vrai\ndist 0 ou \"\"\ndist 1 et \"a\"\ndist non 0\ndist non \"\"\n\
         dist non nul\ndist 3 si vrai autrement 4\ndist 3 si 0 autrement \"quatre\"\n",
        "faux\nvrai\nfaux\nfaux\nvrai\nvrai\nvrai\nvrai\n3\nquatre\n");
}

#[test]
fn court_circuit() {
    identique("court_circuit",
        "savir cri(x):\n    dist \"cri {x}\"\n    rendre x\nci fine\ndist faux et cri(1)\ndist vrai ou cri(2)\ndist vrai et cri(3)\n\
         dist cri(0) ou cri(4)\n",
        "faux\nvrai\ncri 3\nvrai\ncri 0\ncri 4\nvrai\n");
}

// ─── Variables et blocs ───────────────────────────────────────────────────

#[test]
fn variables_et_portees() {
    identique("portees",
        "quet x <- 1\nsi vrai:\n    quet x <- 2\n    dist x\nci fine\ndist x\nsi vrai:\n    x <- 3\nci fine\ndist x\n\
         si vrai:\n    y <- 5\n    dist y\nci fine\n",
        "2\n1\n3\n5\n");
}

#[test]
fn conditions() {
    identique("conditions",
        "de n <- 1 jusques a 4:\n    si n = 1:\n        dist \"un\"\n    altresi si n = 2:\n        dist \"deux\"\n    altresi:\n        dist \"autre\"\n    ci fine\nci fine\n",
        "un\ndeux\nautre\nautre\n");
}

#[test]
fn boucles_in_quant() {
    identique("in_quant",
        "quet i <- 0\nin quant i < 10:\n    i <- i + 1\n    si i % 2 = 0:\n        avant\n    ci fine\n    si i > 7:\n        cessar\n    ci fine\n    dist i\nci fine\ndist \"fin {i}\"\n",
        "1\n3\n5\n7\nfin 9\n");
}

#[test]
fn boucles_de() {
    identique("de",
        "de i <- 1 jusques a 3:\n    dist i\nci fine\nde i <- 10 jusques a 1 pas -4:\n    dist i\nci fine\n\
         de i <- 5 jusques a 1:\n    dist \"jamais\"\nci fine\nde i <- 1.9 jusques a \"3\":\n    dist i\nci fine\n\
         de i <- vrai jusques a 2:\n    dist i\nci fine\nde i <- 1 jusques a 10:\n    si i = 3:\n        cessar\n    ci fine\n    dist i\nci fine\n\
         de i <- 9223372036854775806 jusques a 9223372036854775807:\n    dist i\nci fine\n\
         de i <- 1 jusques a 3:\n    i <- i * 100\n    dist i\nci fine\n",
        "1\n2\n3\n10\n6\n2\n1\n2\n3\n1\n2\n1\n2\n9223372036854775806\n9223372036854775807\n100\n200\n300\n");
}

#[test]
fn bornes_invalides() {
    erreur("pas_zero", "dist 0\nde i <- 1 jusques a 3 pas 0:\n    dist i\nci fine\n", "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Le pas ne peut pas être zéro.");
    erreur("debut_texte", "de i <- \"a\" jusques a 3:\n    dist i\nci fine\n", "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Début du 'de' doit être un entier.");
    erreur("fin_nul", "de i <- 1 jusques a nul:\n    dist i\nci fine\n", "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Fin du 'de' doit être un entier.");
    erreur("pas_texte", "de i <- 1 jusques a 3 pas \"x\":\n    dist i\nci fine\n", "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Le pas doit être un entier.");
    deux_fois("fin_grande", "de i <- 1 jusques a 2 ** 70:\n    si i > 2:\n        cessar\n    ci fine\n    dist i\nci fine\n");
}

#[test]
fn cessar_hors_boucle() {
    deux_fois("cessar_principal", "dist 1\ncessar\ndist 2\n");
    deux_fois("avant_principal", "dist 1\navant\n");
    identique("cessar_fonction", "savir f():\n    dist \"a\"\n    cessar\n    dist \"b\"\nci fine\ndist f()\n", "a\nnul\n");
}

#[test]
fn rendre_principal() {
    identique("rendre_principal", "dist 1\nsi vrai:\n    rendre\nci fine\ndist 2\n", "1\n");
}

#[test]
fn lever() {
    erreur("lever", "dist \"avant\"\nlever \"Catastrophe !\"\ndist \"après\"\n", "avant\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Catastrophe !");
    deux_fois("lever_nombre", "lever 42\n");
    deux_fois("lever_seul", "lever\n");
}

// ─── Fonctions ────────────────────────────────────────────────────────────

#[test]
fn fonctions() {
    identique("fonctions",
        "savir carre(x):\n    rendre x * x\nci fine\nsavir rien():\n    dist \"rien\"\nci fine\n\
         savir fact(n):\n    si n <= 1:\n        rendre 1\n    ci fine\n    rendre n * fact(n - 1)\nci fine\n\
         dist carre(7)\ndist rien()\ndist fact(25)\ndist carre(1.5)\n",
        "49\nrien\nnul\n15511210043330985984000000\n2.25\n");
}

#[test]
fn erreur_d_operation_dans_une_fonction() {
    erreur("carre_texte", "savir carre(x):\n    rendre x * x\nci fine\ndist carre(\"ab\")\n", "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '*' invalide entre texte et texte");
}

#[test]
fn recursion_profonde() {
    identique("ackermann",
        "savir ack(m, n):\n    si m = 0:\n        rendre n + 1\n    ci fine\n    si n = 0:\n        rendre ack(m - 1, 1)\n    ci fine\n    rendre ack(m - 1, ack(m, n - 1))\nci fine\ndist ack(2, 3)\n",
        "9\n");
}

#[test]
fn copies_du_niveau_principal() {
    // Une fonction voit les variables définies avant elle, telles qu'elles
    // étaient à sa définition (copie, comme dans l'interpréteur).
    identique("copies",
        "quet x <- 1\nsavir f():\n    dist x\n    x <- x + 10\n    dist x\nci fine\nx <- 2\nf()\nf()\ndist x\n",
        "1\n11\n1\n11\n2\n");
}

#[test]
fn appels_mal_formes() {
    erreur("trop_d_arguments", "savir f(a):\n    rendre a\nci fine\ndist 1\ndist f(1, 2)\n", "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'f' : trop d'arguments (attendu 1, reçu 2).");
    erreur("argument_manquant", "savir f(a, b):\n    rendre a\nci fine\ndist f(1)\n", "",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — 'f' : paramètre 'b' manquant (attendu 2, reçu 1).");
}

#[test]
fn erreur_dans_une_fonction() {
    deux_fois("erreur_fonction", "savir f(x):\n    dist \"dans f\"\n    rendre x / 0\nci fine\nsavir g():\n    rendre f(1)\nci fine\ndist g()\n");
}

// ─── Sous-ensemble typé ───────────────────────────────────────────────────

#[test]
fn entiers_types() {
    identique("types",
        "savir fib(n: entier) rend entier:\n    si n < 2:\n        rendre n\n    ci fine\n    rendre fib(n - 1) + fib(n - 2)\nci fine\n\
         dist fib(25)\nquet a: entier <- 7\nquet b: entier <- -2\ndist a // b\ndist a % b\ndist a ** 3\ndist -a\ndist a / b\n\
         quet r: reel <- 1.5\ndist r * 2\nquet t: texte <- \"x\"\ndist t + t\nquet v: bool <- vrai\ndist non v\n",
        "75025\n-4\n-1\n343\n-7\n-3.5\n3.0\nxx\nfaux\n");
}

#[test]
fn depassements() {
    let m = "9223372036854775807";
    erreur("depassement_add", &format!("quet a: entier <- {m}\ndist a\ndist a + 1\n"), &format!("{m}\n"),
        &format!("✦ Sagrament rompu — [prog.fari] Ligne 3 — Dépassement : {m} + 1 ne tient pas dans un entier de 64 bits (entier typé)."));
    deux_fois("depassement_mul", "quet a: entier <- 3037000500\ndist a * a\n");
    deux_fois("depassement_neg", "quet a: entier <- -9223372036854775807 - 1\ndist -a\n");
    deux_fois("depassement_pow", "quet a: entier <- 2\ndist a ** 63\n");
    deux_fois("depassement_sub", "quet a: entier <- -9223372036854775807\ndist a - 2\n");
    deux_fois("plancher_min", "quet a: entier <- -9223372036854775807 - 1\ndist a // -1\n");
    deux_fois("entier_zero", "quet a: entier <- 5\ndist a // 0\n");
    deux_fois("entier_mod_zero", "quet a: entier <- 5\ndist a % 0\n");
    deux_fois("puissance_negative", "quet a: entier <- 2\ndist a ** -1\n");
}

#[test]
fn verifications_de_type() {
    deux_fois("variable_typee", "quet n: entier <- 1\nn <- n + 1\ndist n\nn <- \"trois\"\n");
    deux_fois("variable_grand", "quet n: entier <- 2 ** 70\n");
    deux_fois("parametre_type", "savir f(x: entier):\n    rendre x\nci fine\ndist f(1)\ndist f(1.5)\n");
    deux_fois("parametre_nombre", "savir f(x: nombre):\n    rendre x\nci fine\ndist f(1.5)\ndist f(\"a\")\n");
    deux_fois("retour_type", "savir f(x) rend entier:\n    rendre x\nci fine\ndist f(2)\ndist f(\"a\")\n");
    deux_fois("retour_implicite", "savir f() rend entier:\n    dist \"f\"\nci fine\ndist f()\n");
    deux_fois("reel_accepte_entier", "quet r: reel <- 2\ndist r\nr <- 3\ndist r\n");
    deux_fois("texte_type", "quet t: texte <- 1\n");
}

#[test]
fn reels_types() {
    identique("reels_types",
        "quet r: reel <- 1.5\ndist r + 1\ndist r * r\ndist r - 2\ndist r / 4\ndist -r\ndist r < 2\ndist r >= 1.5\n\
         quet z: reel <- 0.0\ndist -z\nquet i: entier <- 3\ndist r + i\ndist i / 2\ndist i < r\n",
        "2.5\n2.25\n-0.5\n0.375\n-1.5\nvrai\nvrai\n-0.0\n4.5\n1.5\nfaux\n");
    deux_fois("reel_par_zero", "quet r: reel <- 1.5\ndist r / 0\n");
    deux_fois("entier_div_zero", "quet a: entier <- 1\nquet b: entier <- 0\ndist a / b\n");
    deux_fois("reel_recoit_entier", "quet r: reel <- 2\n");
    deux_fois("parametre_reel_entier", "savir f(x: reel):\n    rendre x\nci fine\ndist f(2)\n");
}

#[test]
fn nan_et_infinis() {
    // Les comparaisons avec NaN suivent les règles de Fari (`<=` est « non > »).
    let comparaisons = "dist n < 1\ndist n <= 1\ndist n > 1\ndist n >= 1\ndist n = n\ndist n != n\ndist n\ndist g\n";
    deux_fois("nan_type", &format!("quet g: reel <- 1e308 * 10\nquet n: reel <- g - g\n{comparaisons}"));
    deux_fois("nan_dyn", &format!("quet g <- 1e308 * 10\nquet n <- g - g\n{comparaisons}"));
}

#[test]
fn booleens_types() {
    identique("booleens_types",
        "quet v: bool <- vrai\ndist v < faux\ndist faux < v\ndist v <= vrai\ndist v = vrai\ndist v != faux\ndist non v\n\
         dist v et faux\n",
        "faux\nvrai\nvrai\nvrai\nvrai\nfaux\nfaux\n");
    erreur("bool_plus_entier", "quet v: bool <- vrai\ndist v + 1\n", "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre bool et entier");
    deux_fois("bool_recoit_entier", "quet v: bool <- 1\n");
}

#[test]
fn entiers_et_reels_melanges() {
    identique("melanges",
        "quet a: entier <- 9007199254740993\nquet r: reel <- 9007199254740992.0\ndist a = r\ndist a > r\n\
         dist a si faux autrement \"x\"\nquet t: texte <- \"n = {a}\"\ndist t\n",
        "vrai\nfaux\nx\nn = 9007199254740993\n");
}

#[test]
fn conversions_aux_frontieres() {
    // Valeur dynamique vers variable typée, résultat de fonction, copie
    // d'une variable typée du niveau principal (sans type dans la fonction).
    deux_fois("dyn_vers_type", "savir f(x):\n    rendre x\nci fine\nquet n: entier <- f(3)\ndist n\nquet m: entier <- f(\"3\")\n");
    identique("copie_sans_type",
        "quet n: entier <- 5\nsavir f():\n    n <- \"texte\"\n    dist n\nci fine\nf()\ndist n\n", "texte\n5\n");
    deux_fois("texte_param", "savir f(t: texte):\n    rendre t + \"!\"\nci fine\ndist f(\"a\")\ndist f(1)\n");
}

#[test]
fn recursion_tres_profonde() {
    // Pile du programme compilé : bien plus profonde que celle de
    // l'interpréteur ; épuisée, elle donne le même message que lui.
    let d = dossier("recursion_tres_profonde");
    std::fs::write(d.join("prog.fari"),
        "savir f(n):\n    si n = 0:\n        rendre 0\n    ci fine\n    rendre 1 + f(n - 1)\nci fine\ndist f(100000)\ndist f(100000000)\n").unwrap();
    assert!(compiler(&d).status.success());
    exporter("recursion_tres_profonde", &d, "pile", &Execution { sortie: "100000\n".into(), erreurs: String::new(), code: None });
    if !lancable() {
        return;
    }
    let r = executer(&mut natif(d.join(exe("prog"))));
    assert_eq!(r.sortie, "100000\n");
    assert!(r.erreurs.contains("has overflowed its stack"), "{}", r.erreurs);
    if windows() {
        // Windows n'a pas de signaux : arrêt avec l'exception
        // STATUS_STACK_OVERFLOW (0xC00000FD, vérifiée sur un vrai Windows par
        // la CI). Wine ne rend qu'un octet, et pas le même (9).
        assert!(matches!(r.code, Some(c) if c == 0xC000_00FD_u32 as i32 || c == 9), "{:?}", r.code);
    } else {
        assert_eq!(r.code, None, "arrêt par un signal (SIGABRT), comme l'interpréteur");
    }
}

// ─── Sortie ───────────────────────────────────────────────────────────────

#[test]
fn sortie_fermee() {
    let d = dossier("sortie_fermee");
    std::fs::write(d.join("prog.fari"), "de i <- 1 jusques a 1000000:\n    dist i\nci fine\n").unwrap();
    assert!(compiler(&d).status.success());
    exporter("sortie_fermee", &d, "tuyau", &Execution { sortie: "1\n".into(), erreurs: String::new(), code: Some(141) });
    let mut interprete = Command::new(FARI);
    interprete.arg("prog.fari");
    let mut commandes = vec![("interprété", interprete)];
    if lancable() {
        commandes.push(("compilé", natif(d.join(exe("prog")))));
    }
    for (quoi, mut commande) in commandes {
        let mut enfant = commande
            .current_dir(&d)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ligne = String::new();
        BufReader::new(enfant.stdout.take().unwrap()).read_line(&mut ligne).unwrap();
        assert_eq!(ligne, "1\n");
        let o = enfant.wait_with_output().unwrap();
        assert_eq!(o.status.code(), Some(141), "{quoi}");
        assert_eq!(texte(&o.stderr), "", "{quoi}");
    }
}

// ─── Listes ───────────────────────────────────────────────────────────────
// Les listes circulaires et l'imbrication très profonde sont des différences
// voulues (COMPILATION.md) : vérifiées par les tests de fari-runtime.

#[test]
fn listes_litterales_et_lecture() {
    controle_des_marques();
    // Littéraux, affichage, lecture par index (conversions de l'index comprises).
    identique("listes_litterales",
        "dist []\ndist [1, -2, 3.5, \"a\\\"b\", nul, vrai, faux, [], [[1], [2, [3]]]]\ndist [2 ** 70, -(2 ** 70), 0.1 + 0.2, 1e20, 1 / 3]\nquet n: entier <- 7\nquet x: reel <- 2.5\nquet b: bool <- vrai\ndist [n, x, b, n * 2, \"t{n}\"]\nquet l: liste <- [1, \"a\"]\ndist \"l = {l}\"\ndist(\"a\" + [1, \"b\"], [1, \"b\"] + \"a\")\n",
        "[]\n[1, -2, 3.5, \"a\\\"b\", nul, vrai, faux, [], [[1], [2, [3]]]]\n[1180591620717411303424, -1180591620717411303424, 0.3, 100000000000000000000.0, 0.3333333333]\n[7, 2.5, vrai, 14, \"t7\"]\nl = [1, \"a\"]\na[1, \"b\"] [1, \"b\"]a\n");
    identique("indexation_lecture",
        "quet l <- [10, 20, 30]\ndist(l[1], l[3], l[-1], l[-3], l[2.9], l[\"2\"], l[\" 3 \"], l[vrai])\nquet m <- [[1, 2], [3, [4, 5]]]\ndist(m[2][2][1], m[-1][-1][-1], m[1])\nquet i <- 2\ndist(l[i], l[i - 1], l[2 ** 1], [7, 8][2])\n",
        "10 30 30 10 20 20 30 10\n4 5 [1, 2]\n20 10 20 8\n");
}

#[test]
fn listes_index_invalides() {
    controle_des_marques();
    erreur("index_trop_grand",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[4]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index 4 hors bornes.");
    erreur("index_zero",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[0]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index 0 hors bornes.");
    erreur("index_trop_negatif",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[-4]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index -4 hors bornes.");
    erreur("index_texte",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[\"a\"]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index doit être un entier");
    erreur("index_nul",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[nul]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index doit être un entier");
    erreur("index_liste",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[[1]]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index doit être un entier");
    erreur("index_reel_enorme",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[2.5e30]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index 2499999999999999908974073741312.0 hors bornes.");
    erreur("index_grand",
        "quet l <- [1, 2, 3]\ndist l[1]\ndist l[2 ** 70]\ndist 0\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index doit être un entier");
    erreur("non_indexable",
        "quet x <- 5\ndist x[1]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas indexable.");
    erreur("nul_non_indexable",
        "quet x <- nul\ndist x[1]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'noient' n'est pas indexable.");
    erreur("index_dans_une_fonction",
        "savir f(l):\n    rendre l[5]\nci fine\ndist 1\ndist f([1])\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 5 hors bornes.");
}

#[test]
fn listes_ecriture() {
    controle_des_marques();
    // `l[i] <- v` et `l[i] op<- v`.
    identique("indexation_ecriture",
        "quet l <- [1, 2, 3]\nl[1] <- \"a\"\nl[-1] <- [4]\nl[\"2\"] <- 2.5\nl[3][1] <- 9\ndist l\nl[2] +<- 1\nl[1] *<- 3\ndist l\nquet m <- [[0, 0], [0, 0]]\nm[2][1] <- 5\nm[-1][-1] <- m[2][1] * 2\ndist m\n",
        "[\"a\", 2.5, [9]]\n[\"aaa\", 3.5, [9]]\n[[0, 0], [5, 10]]\n");
    erreur("ecriture_trop_grand",
        "quet l <- [1, 2, 3]\nl[4] <- 1\ndist l\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 4 hors bornes (longueur 3).");
    erreur("ecriture_zero",
        "quet l <- [1, 2, 3]\nl[0] <- 1\ndist l\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 0 hors bornes (longueur 3).");
    erreur("ecriture_trop_negatif",
        "quet l <- [1, 2, 3]\nl[-4] <- 1\ndist l\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index -4 hors bornes (longueur 3).");
    erreur("ecriture_texte",
        "quet l <- [1, 2, 3]\nl[\"x\"] <- 1\ndist l\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index doit être un entier");
    erreur("ecriture_reel",
        "quet l <- [1, 2, 3]\nl[3.5e30] <- 1\ndist l\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 3500000000000000210333675290624.0 hors bornes (longueur 3).");
    erreur("ecriture_non_indexable",
        "quet x <- 5\nx[1] <- 2\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas indexable.");
}

#[test]
fn listes_ordre_d_evaluation() {
    controle_des_marques();
    // `l[i] <- v` : la valeur, puis l'index, puis l'objet (comme l'interpréteur).
    identique("ordre_d_evaluation",
        "savir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\nquet l <- [1, 2, 3]\nsuivre(\"objet\", l)[suivre(\"index\", 2)] <- suivre(\"valeur\", 9)\ndist l\ndist suivre(\"lu\", l)[suivre(\"i\", 1)]\ndist [suivre(\"a\", 1), suivre(\"b\", 2)]\ndist suivre(\"o\", l).joindre(suivre(\"sep\", \"-\"))\nsuivre(\"o2\", l)[suivre(\"d\", 1)..suivre(\"f\", 2)] <- suivre(\"v\", [7])\ndist l\ndist suivre(\"t\", l)[suivre(\"d\", 1)..suivre(\"f\", 2) pas suivre(\"p\", 1)]\nsuivre(\"o3\", l)[suivre(\"i3\", 1)] +<- suivre(\"v3\", 100)\ndist l\n",
        "eval valeur\neval index\neval objet\n[1, 9, 3]\neval lu\neval i\n1\neval a\neval b\n[1, 2]\neval o\neval sep\n1-9-3\neval v\neval o2\neval d\neval f\n[7, 3]\neval t\neval d\neval f\neval p\n[7, 3]\neval o3\neval i3\neval v3\neval i3\neval o3\n[107, 3]\n");
    erreur("valeur_avant_l_erreur",
        "savir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\nquet l <- [1]\nsuivre(\"objet\", l)[suivre(\"index\", 5)] <- suivre(\"valeur\", 1)\n",
        "eval valeur\neval index\neval objet\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 6 — Index 5 hors bornes (longueur 1).");
    erreur("tranche_valeur_avant_objet",
        "savir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\nquet l <- [1, 2]\nsuivre(\"objet\", l)[1..2] <- suivre(\"valeur\", 5)\n",
        "eval valeur\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 6 — 'entier' n'est pas itérable.");
}

#[test]
fn listes_tranches() {
    controle_des_marques();
    // Tranches lues et affectées (pas positif, négatif, bornes hors de la liste).
    identique("tranches_lecture",
        "quet l <- [1, 2, 3, 4, 5, 6]\ndist(l[2..4], l[..3], l[4..], l[..], l[-2..], l[..-2], l[0..2], l[4..99], l[5..2])\ndist(l[1..6 pas 2], l[2..6 pas 3], l[1..6 pas -1], l[2..5 pas -2], l[1..6 pas 99], l[nul..2], l[2..nul])\ndist(l[\"2\"..\"4\"], l[1..6 pas \"2\"], l[1..6 pas nul], l[-99..-5], l[2.7..3.9])\nquet v <- []\ndist(v[1..2], v[.. 3], [[1], [2]][1..1])\nquet c <- l[2..3]\nc[1] <- \"copie\"\ndist(c, l)\n",
        "[2, 3, 4] [1, 2, 3] [4, 5, 6] [1, 2, 3, 4, 5, 6] [5, 6] [1, 2, 3, 4, 5] [1, 2] [4, 5, 6] []\n[1, 3, 5] [2, 5] [6, 5, 4, 3, 2, 1] [5, 3] [1] [1, 2] [2, 3, 4, 5, 6]\n[2, 3, 4] [1, 3, 5] [1, 2, 3, 4, 5, 6] [1, 2] [2, 3]\n[] [] [[1]]\n[\"copie\", 3] [1, 2, 3, 4, 5, 6]\n");
    erreur("tranche_pas_zero",
        "quet l <- [1, 2]\ndist l[1]\ndist l[1..2 pas 0]\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Tranche: le pas ne peut pas être zéro.");
    erreur("tranche_non_supportee",
        "quet x <- 5\ndist x[1..2]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' ne supporte pas le slicing [..].");
    erreur("tranche_pas_zero_d_abord",
        "quet x <- 5\ndist x[1..2 pas 0]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Tranche: le pas ne peut pas être zéro.");
    identique("tranches_ecriture",
        "quet l <- [1, 2, 3, 4, 5]\nl[2..3] <- [\"a\", \"b\", \"c\"]\ndist l\nl[1..2] <- []\ndist l\nl[..] <- \"xyz\"\ndist l\nl[4..] <- [8, 9]\ndist l\nl[1..5 pas 2] <- [0, 0, 0]\ndist l\nl[1..5 pas -2] <- [7, 7, 7]\ndist l\nl[9..] <- [1]\ndist l\nl[..1] <- [[1, 2]]\ndist l\nquet m <- [1, 2]\nm[..] <- m\ndist m\nm[2..1] <- [\"insere\"]\ndist m\n",
        "[1, \"a\", \"b\", \"c\", 4, 5]\n[\"b\", \"c\", 4, 5]\n[\"x\", \"y\", \"z\"]\n[\"x\", \"y\", \"z\", 8, 9]\n[0, \"y\", 0, 8, 0]\n[7, \"y\", 7, 8, 7]\n[7, \"y\", 7, 8, 7, 1]\n[[1, 2], \"y\", 7, 8, 7, 1]\n[1, 2]\n[1, \"insere\", 2]\n");
    erreur("tranche_etendue_longueur",
        "quet l <- [1, 2, 3, 4, 5]\nl[1..5 pas 2] <- [1]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Affectation de tranche étendue (pas 2): 3 élément(s) attendu(s), 1 fourni(s).");
    erreur("tranche_valeur_non_iterable",
        "quet l <- [1, 2]\nl[1..2] <- 5\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas itérable.");
    erreur("tranche_ecriture_non_supportee",
        "quet x <- 5\nx[1..2] <- [1]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Affectation de tranche non supportée sur 'entier' (listes et texte sont assignables).");
    erreur("tranche_ecriture_pas_zero",
        "quet l <- [1, 2]\nl[1..2 pas 0] <- [1]\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Tranche: le pas ne peut pas être zéro.");
}

#[test]
fn listes_methodes() {
    controle_des_marques();
    // Toutes les méthodes de liste, puis leurs erreurs.
    identique("methodes_de_liste",
        "quet l <- [3, 1, 2]\nl.ajouter(4)\nl.append([5])\nl.ajouter()\ndist l\nl.inserer(1, 0)\nl.inserer(99, \"fin\")\nl.inserer(-5, \"debut\")\nl.insert(3, \"x\")\nl.inserer()\ndist l\nl.retirer(\"x\")\nl.remove(99)\nl.retirer()\ndist l\ndist(l.pop(), l.depiler(1), l.pop(\"2\"), l)\nl.inverser()\ndist l\ndist(l.longueur(), l.len(), l.contient(3), l.contains([5]), l.index(3), l.trouver(42), l.compter(1))\nquet c <- l.copier()\nc.ajouter(\"c\")\ndist(l, c, l.copy() == l)\nl.etendre([7, 8])\nl.extend(\"non\")\nl.etendre(l)\ndist l\ndist(l.premier(), l.dernier(), l.head(), l.last())\ndist(l.sous_liste(2, 3), l.slice(2), l.sous_liste(), l.sous_liste(-1), l.sous_liste(3, 1), l.sous_liste(2, -1))\ndist(l.joindre(\", \"), l.join(), [1, [2], \"a\", nul, 2.5].joindre(\"|\"), [].joindre(\"-\"), [1, 2].joindre(0))\nquet t <- [3, 1.5, -2, 2 ** 70, 0]\nt.trier()\ndist t\nquet s <- [\"b\", \"a\", \"c\", \"B\"]\ns.sort()\ndist s\nquet n <- [[2, 1], [1, 9], [1, 2], []]\nn.trier()\ndist n\nquet e <- [2, 1.0, 1, 2.0]\ne.trier()\ndist e\ndist([1].ajouter(2), [2, 1].trier(), [1].inverser())\nl.vider()\nl.clear()\ndist(l, l.longueur())\n",
        "[3, 1, 2, 4, [5], nul]\n[nul, \"debut\", 0, \"x\", 3, 1, 2, 4, [5], nul, \"fin\"]\n[\"debut\", 0, 3, 1, 2, 4, [5], nul, \"fin\"]\nfin debut 3 [0, 1, 2, 4, [5], nul]\n[nul, [5], 4, 2, 1, 0]\n6 6 faux vrai -1 -1 1\n[nul, [5], 4, 2, 1, 0] [nul, [5], 4, 2, 1, 0, \"c\"] vrai\n[nul, [5], 4, 2, 1, 0, 7, 8, nul, [5], 4, 2, 1, 0, 7, 8]\nnul 8 nul 8\n[[5], 4] [[5], 4, 2, 1, 0, 7, 8, nul, [5], 4, 2, 1, 0, 7, 8] [nul, [5], 4, 2, 1, 0, 7, 8, nul, [5], 4, 2, 1, 0, 7, 8] [] [] [[5], 4, 2, 1, 0, 7, 8, nul, [5], 4, 2, 1, 0, 7, 8]\nnul, [5], 4, 2, 1, 0, 7, 8, nul, [5], 4, 2, 1, 0, 7, 8 nul[5]421078nul[5]421078 1|[2]|a|nul|2.5  102\n[-2, 0, 1.5, 3, 1180591620717411303424]\n[\"B\", \"a\", \"b\", \"c\"]\n[[], [1, 2], [1, 9], [2, 1]]\n[1.0, 1, 2, 2.0]\nnul nul nul\n[] 0\n");
    erreur("pop_vide",
        "dist 0\ndist [].pop()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — pop(): liste vide.");
    erreur("pop_hors_limites",
        "dist 0\ndist [1].pop(2)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — pop(): indice 2 hors limites (liste de 1 élément(s)).");
    erreur("pop_zero",
        "dist 0\ndist [1, 2].pop(0)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — pop(): indice 0 hors limites (liste de 2 élément(s)).");
    erreur("premier_vide",
        "dist 0\ndist [].premier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — premier(): liste vide.");
    erreur("dernier_vide",
        "dist 0\ndist [].dernier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — dernier(): liste vide.");
    erreur("methode_inconnue",
        "dist 0\ndist [1].foo()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Méthode 'foo' inconnue sur liste.");
    erreur("trier_incomparables",
        "dist 0\nquet l <- [3, \"a\", 1]\nl.trier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Comparaison '<' invalide entre entier et texte");
    erreur("trier_liste_et_entier",
        "dist 0\nquet l <- [[1], 2]\nl.trier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Comparaison '<' invalide entre entier et liste");
    erreur("trier_nul",
        "dist 0\nquet l <- [1, nul]\nl.trier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Comparaison '<' invalide entre noient et entier");
    erreur("methode_sur_entier",
        "quet x <- 5\ndist 0\nx.ajouter(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Méthode '.ajouter()' indisponible sur 'entier'.");
    erreur("methode_sur_nul",
        "quet x <- nul\ndist 0\nx.ajouter(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Méthode '.ajouter()' indisponible sur 'noient'.");
    erreur("methode_sur_bool",
        "quet x <- vrai\ndist 0\nx.ajouter(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Méthode '.ajouter()' indisponible sur 'bool'.");
    erreur("methode_sur_reel",
        "quet x <- 2.5\ndist 0\nx.ajouter(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Méthode '.ajouter()' indisponible sur 'reel'.");
}

#[test]
fn listes_operations() {
    controle_des_marques();
    // +, *, égalité, ordre, vérité ; opérations invalides.
    identique("operations_de_listes",
        "dist([1, 2] + [3], [] + [], [1] * 3, [1, 2] * 0, [1] * -1, [[0]] * 2)\nquet a <- [0] * 3\na[1] <- 5\ndist a\nquet b <- [[0]] * 2\nb[1][1] <- 5\ndist b\ndist([1] == [1], [1] == [1.0], [1] == [vrai], [1] != [2], [] == [], [[1, [2]]] == [[1, [2]]], [1, 2] == [2, 1])\ndist([1] == 1, [1] == \"1\", nul == [], [2 ** 70] == [2 ** 70], [0.1 + 0.2] == [0.3])\ndist([1, 2] < [1, 3], [1] < [1, 0], [2] > [1, 9], [1, 2] <= [1, 2], [1, 2] >= [1, 3], [] < [0], [\"a\"] < [\"b\"], [2 ** 70] > [1.5])\ndist([1, \"a\"] == [1, 2], [1, \"a\"] != [1, 2], [[1], 2] < [[1], 3])\nsi []:\n    dist \"vide vrai\"\naltresi:\n    dist \"vide faux\"\nci fine\nsi [0]:\n    dist \"non vide vrai\"\nci fine\ndist(non [], non [0], [] et 1, [1] ou 2, [] ou [])\n",
        "[1, 2, 3] [] [1, 1, 1] [] [] [[0], [0]]\n[5, 0, 0]\n[[5], [5]]\nvrai vrai vrai vrai vrai vrai faux\nfaux faux faux vrai faux\nvrai vrai vrai vrai faux vrai vrai vrai\nfaux vrai vrai\nvide faux\nnon vide vrai\nvrai faux faux vrai faux\n");
    erreur("op_moins_listes",
        "dist 0\ndist [1] - [1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '-' invalide entre liste et liste");
    erreur("op_fois_reel",
        "dist 0\ndist [1] * 2.0\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '*' invalide entre liste et reel");
    erreur("op_fois_grand",
        "dist 0\ndist [1] * (2 ** 70)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '*' invalide entre liste et entier");
    erreur("op_entier_fois_liste",
        "dist 0\ndist 2 * [1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '*' invalide entre entier et liste");
    erreur("op_plus_entier",
        "dist 0\ndist [1] + 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre liste et entier");
    erreur("op_oppose",
        "dist 0\ndist -[1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Négation impossible sur liste");
    erreur("op_divise",
        "dist 0\ndist [1] / 2\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Division: nombre requis");
    erreur("op_inferieur_entier",
        "dist 0\ndist [1] < 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Comparaison '<' invalide entre liste et entier");
    erreur("op_inferieur_melange",
        "dist 0\ndist [1, \"a\"] < [1, 2]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Comparaison '<' invalide entre texte et entier");
    erreur("op_puissance",
        "dist 0\ndist [1] ** 2\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — **: nombre requis");
    erreur("op_modulo",
        "dist 0\ndist [1] % 2\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — %: nombre requis");
    erreur("op_plus_nul",
        "dist 0\ndist [1] + nul\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre liste et noient");
    erreur("lever_une_liste",
        "dist 0\nlever [1, \"a\"]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — [1, \"a\"]");
}

#[test]
fn listes_partagees_et_annotees() {
    controle_des_marques();
    // Une liste est partagée (variables, paramètres, copies du niveau principal) ;
    // annotation « liste ».
    identique("listes_partagees",
        "quet a <- [1]\nquet b <- a\nb.ajouter(2)\ndist a\nsavir ajoute(l, x):\n    l.ajouter(x)\n    rendre l\nci fine\nquet c <- ajoute(a, 3)\ndist(a, c, a == c)\nquet g <- [0]\nsavir touche():\n    g.ajouter(1)\n    g[1] <- 9\n    rendre g\nci fine\ndist(touche(), g)\nquet h <- g\ng <- [5]\ndist(h, g, touche(), h)\nquet x <- [1, 2]\nquet y <- x.copier()\ny[1] <- 0\ndist(x, y)\n",
        "[1, 2]\n[1, 2, 3] [1, 2, 3] vrai\n[9, 1] [9, 1]\n[9, 1, 1] [5] [9, 1, 1] [9, 1, 1]\n[1, 2] [0, 2]\n");
    identique("listes_annotees",
        "quet l: liste <- [1]\nsavir f(x: liste) rend liste:\n    x.ajouter(2)\n    rendre x\nci fine\ndist(f(l), l)\nl <- [3]\ndist l\nquet q: quelconque <- [1]\ndist q\n",
        "[1, 2] [1, 2]\n[3]\n[1]\n");
    erreur("annotation_liste_entier",
        "dist 0\nquet l: liste <- 5\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'l' : type 'liste' attendu, reçu 'entier' (valeur : 5).");
    erreur("annotation_entier_liste",
        "dist 0\nquet n: entier <- [1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'n' : type 'entier' attendu, reçu 'liste' (valeur : [1]).");
    erreur("annotation_texte_liste",
        "dist 0\nquet t: texte <- [\"a\"]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 't' : type 'texte' attendu, reçu 'liste' (valeur : [\"a\"]).");
    erreur("annotation_parametre_liste",
        "dist 0\nsavir f(x: liste):\n    rendre x\nci fine\ndist f(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'f' : argument 'x' — type 'liste' attendu, reçu 'entier' (valeur : 1).");
    erreur("annotation_retour_liste",
        "dist 0\nsavir g() rend entier:\n    rendre [1]\nci fine\ndist g()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'g' doit rendre 'entier', a rendu 'liste' (valeur : [1]).");
    identique("annotation_reaffectation",
        "dist 0\nquet l: liste <- [1]\nl <- \"a\"\n",
        "0\n");
}

#[test]
fn listes_programmes() {
    controle_des_marques();
    // Programmes complets : boucles, tri fusion récursif.
    identique("listes_et_boucles",
        "quet carres <- []\nde i <- 1 jusques a 5:\n    carres.ajouter(i * i)\nci fine\ndist carres\nquet k <- 1\nquet somme <- 0\nin quant k <= carres.longueur():\n    somme <- somme + carres[k]\n    k <- k + 1\nci fine\ndist somme\nquet grille <- []\nde y <- 1 jusques a 3:\n    quet ligne <- []\n    de x <- 1 jusques a 3:\n        ligne.ajouter(x * y)\n    ci fine\n    grille.ajouter(ligne)\nci fine\ndist(grille, grille[2][3])\nquet grande <- [0] * 20000\nde i <- 1 jusques a 20000:\n    grande[i] <- i\nci fine\nquet s <- 0\nde i <- 1 jusques a 20000:\n    s <- s + grande[i]\nci fine\ndist(s, grande[-1], grande.longueur())\n",
        "[1, 4, 9, 16, 25]\n55\n[[1, 2, 3], [2, 4, 6], [3, 6, 9]] 6\n200010000 20000 20000\n");
    identique("tri_fusion",
        "savir fusion(a, b):\n    quet r <- []\n    quet i <- 1\n    quet j <- 1\n    in quant i <= a.longueur() et j <= b.longueur():\n        si a[i] <= b[j]:\n            r.ajouter(a[i])\n            i <- i + 1\n        altresi:\n            r.ajouter(b[j])\n            j <- j + 1\n        ci fine\n    ci fine\n    r.etendre(a[i..])\n    r.etendre(b[j..])\n    rendre r\nci fine\nsavir tri(l):\n    si l.longueur() <= 1:\n        rendre l\n    ci fine\n    quet m <- l.longueur() // 2\n    rendre fusion(tri(l[..m]), tri(l[m + 1..]))\nci fine\ndist tri([5, 3, 9, 1, 5, 0, -2, 8, 2 ** 65, 1.5])\ndist tri([])\n",
        "[-2, 0, 1, 1.5, 3, 5, 5, 8, 9, 36893488147419103232]\n[]\n");
}

#[test]
fn listes_et_types() {
    controle_des_marques();
    // Listes avec des variables typées, dans des conditions, boucles et fonctions.
    erreur("entier_type_indexe",
        "quet n: entier <- 5\ndist 0\ndist n[1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'entier' n'est pas indexable.");
    erreur("entier_type_ecrit",
        "quet n: entier <- 5\ndist 0\nn[1] <- 2\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'entier' n'est pas indexable.");
    erreur("reel_type_tranche",
        "quet x: reel <- 1.5\ndist 0\ndist x[1..2]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'reel' ne supporte pas le slicing [..].");
    erreur("bool_type_methode",
        "quet b: bool <- vrai\ndist 0\nb.ajouter(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Méthode '.ajouter()' indisponible sur 'bool'.");
    identique("texte_type_tranche_ecrite",
        "quet t: texte <- \"abc\"\nt[1..2] <- \"XY\"\ndist t\nt[3] <- 7\ndist t\n",
        "XYc\nXY7\n");
    identique("liste_dans_boucle_reecrite",
        "quet t <- \"aaaa\"\nde i <- 1 jusques a 4:\n    t[i] <- \"{i}\"\n    dist t\nci fine\nquet l <- []\nquet k <- 0\nin quant k < 3:\n    k <- k + 1\n    l <- l + [k]\n    l[1] <- l[1] * 10\nci fine\ndist l\n",
        "1aaa\n12aa\n123a\n1234\n[1000, 2, 3]\n");
    identique("methode_dans_condition",
        "quet l <- [3]\nin quant l.longueur() < 5:\n    l.ajouter(l.dernier() + 1)\nci fine\ndist l\nsi l.contient(5) et non l.contient(9):\n    dist \"oui\"\nci fine\ndist(l.pop() si l.longueur() > 2 autrement nul)\n",
        "[3, 4, 5, 6, 7]\noui\n7\n");
    identique("fonction_rend_liste",
        "savir paire(a, b) rend liste:\n    rendre [a, b]\nci fine\nsavir somme(l):\n    quet s <- 0\n    de i <- 1 jusques a l.longueur():\n        s <- s + l[i]\n    ci fine\n    rendre s\nci fine\ndist(paire(1, 2), somme(paire(3, 4) + [5]), paire(1, 2)[2], paire(\"a\", \"b\").joindre(\"+\"))\n",
        "[1, 2] 12 2 a+b\n");
    identique("recursion_listes",
        "savir aplatir(l):\n    quet r <- []\n    de i <- 1 jusques a l.longueur():\n        quet x <- l[i]\n        si x = [] ou (x != nul et x == x.copier() si faux autrement faux):\n            r.ajouter(x)\n        altresi:\n            r.ajouter(x)\n        ci fine\n    ci fine\n    rendre r\nci fine\ndist aplatir([1, [2], []])\n",
        "[1, [2], []]\n");
}

// Indexation des textes (même service que les listes).

#[test]
fn textes_indexes() {
    // Textes : lecture par index et par tranche (caractères, pas octets).
    identique("texte_index_lecture",
        "quet t <- \"héllo wörld ✦\"\ndist(t[1], t[2], t[-1], t[-2], t[2.9], t[\"3\"], t[vrai])\ndist(\"abc\"[2], \"x\"[1], \"abc\"[-3])\nquet l <- [\"ab\", \"cd\"]\ndist(l[2][1], l[-1][-1])\n",
        "h é ✦   é l h\nb x a\nc d\n");
    erreur("texte_index_trop_grand",
        "dist 0\ndist \"abc\"[4]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 4 hors bornes.");
    erreur("texte_index_zero",
        "dist 0\ndist \"abc\"[0]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 0 hors bornes.");
    erreur("texte_index_negatif",
        "dist 0\ndist \"abc\"[-4]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index -4 hors bornes.");
    erreur("texte_index_vide",
        "dist 0\ndist \"\"[1]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index 1 hors bornes.");
    erreur("texte_index_texte",
        "dist 0\ndist \"abc\"[\"x\"]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index doit être un entier");
    erreur("texte_index_nul",
        "dist 0\ndist \"abc\"[nul]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index doit être un entier");
    erreur("texte_index_grand",
        "dist 0\ndist \"abc\"[2 ** 70]\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Index doit être un entier");
    identique("texte_tranches",
        "quet t <- \"héllo wörld\"\ndist(t[2..4], t[..3], t[7..], t[..], t[-5..], t[..-7], t[0..2], t[9..99], t[5..2], t[1..11 pas 2], t[1..11 pas -1], t[3..8 pas -2])\ndist(\"\"[1..2], \"abc\"[nul..nul], \"abc\"[\"2\"..3])\n",
        "éll hél wörld héllo wörld wörld héllo hé rld  hlowrd dlröw olléh ö l\n abc bc\n");
    erreur("texte_tranche_pas_zero",
        "dist 0\ndist \"abc\"[1..2 pas 0]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Tranche: le pas ne peut pas être zéro.");
}

#[test]
fn textes_affectes() {
    // Textes : `t[i] <- v` et `t[a..b] <- v` refont le texte et le réaffectent à la cible
    // (variable, ou index d'une liste, réévalué comme dans l'interpréteur).
    identique("texte_ecriture",
        "quet t <- \"héllo\"\nt[1] <- \"H\"\nt[-1] <- \"O!\"\ndist t\nt[2] <- \"\"\ndist t\nt[2] <- 5\ndist t\nt[1] +<- \"x\"\ndist t\nquet l <- [\"abc\", [\"def\"]]\nl[1][2] <- \"Z\"\nl[2][1][3] <- \"F\"\ndist l\nquet u <- t\nu[1] <- \"?\"\ndist(t, u)\n",
        "HéllO!\nHllO!\nH5lO!\nHx5lO!\n[\"aZc\", [\"deF\"]]\nHx5lO! ?x5lO!\n");
    identique("texte_ecriture_tranches",
        "quet t <- \"abcdef\"\nt[2..3] <- \"XYZ\"\ndist t\nt[..] <- \"\"\ndist t\nt <- \"abcdef\"\nt[1..6 pas 2] <- \"135\"\ndist t\nt[1..6 pas -2] <- [\"x\", \"y\", \"z\"]\ndist t\nt[2..1] <- \"--\"\ndist t\nt[9..] <- \"fin\"\ndist t\nt[1..2] <- [1, 2.5]\ndist t\nquet l <- [\"abc\"]\nl[1][2..2] <- \"BB\"\ndist l\n",
        "aXYZdef\n\n1b3d5f\n1z3y5x\n1--z3y5x\n1--z3y5xfin\n12.5-z3y5xfin\n[\"aBBc\"]\n");
    erreur("texte_ecriture_trop_grand",
        "dist 0\nquet t <- \"abc\"\nt[4] <- \"x\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index 4 hors bornes (longueur 3).");
    erreur("texte_ecriture_zero",
        "dist 0\nquet t <- \"abc\"\nt[0] <- \"x\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index 0 hors bornes (longueur 3).");
    erreur("texte_ecriture_index_texte",
        "dist 0\nquet t <- \"abc\"\nt[\"a\"] <- \"x\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index doit être un entier");
    erreur("texte_ecriture_appel",
        "dist 0\nsavir f():\n    rendre \"abc\"\nci fine\nf()[1] <- \"x\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — Affectation dans un texte : cible non réassignable (variable, index ou attribut attendu).");
    erreur("texte_ecriture_litteral",
        "dist 0\n\"abc\"[1] <- \"x\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Affectation dans un texte : cible non réassignable (variable, index ou attribut attendu).");
    erreur("texte_tranche_appel",
        "dist 0\nsavir f():\n    rendre \"abc\"\nci fine\nf()[1..2] <- \"x\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — Affectation de tranche sur texte : cible non réassignable (variable, index ou attribut attendu).");
    erreur("texte_tranche_etendue",
        "dist 0\nquet t <- \"abcdef\"\nt[1..6 pas 2] <- \"xy\"\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Affectation de tranche étendue sur texte (pas 2): 3 caractère(s) attendu(s), 2 fourni(s).");
    erreur("texte_tranche_non_iterable",
        "dist 0\nquet t <- \"abc\"\nt[1..2] <- 5\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'entier' n'est pas itérable.");
    identique("liste_ecriture_appel",
        "dist 0\nsavir f():\n    rendre [1, 2]\nci fine\nf()[1] <- \"x\"\ndist \"ok\"\n",
        "0\nok\n");
    identique("texte_annote_ecriture",
        "dist 0\nquet t: texte <- \"abc\"\nt[1] <- \"X\"\ndist t\n",
        "0\nXbc\n");
    identique("texte_parametre_ecriture",
        "dist 0\nsavir f(t):\n    t[1] <- \"X\"\n    rendre t\nci fine\nquet s <- \"abc\"\ndist(f(s), s)\n",
        "0\nXbc abc\n");
    identique("texte_global_ecriture",
        "dist 0\nquet t <- \"abc\"\nsavir f():\n    t[1] <- \"X\"\n    rendre t\nci fine\ndist(f(), t)\n",
        "0\nXbc abc\n");
    identique("texte_ordre_reaffectation",
        "dist 0\nsavir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\nquet l <- [\"abc\", \"def\"]\nl[suivre(\"i\", 2)][suivre(\"j\", 1)] <- suivre(\"v\", \"X\")\ndist l\n",
        "0\neval v\neval j\neval i\neval i\n[\"abc\", \"Xef\"]\n");
    identique("texte_dans_liste_partagee",
        "quet l <- [\"abc\", \"dé\"]\nquet m <- l\nm[1][1] <- \"X\"\nm[2][-1] +<- \"!\"\nm[2][1..1] <- \"ÿ\"\ndist(l, m, l == m)\n",
        "[\"Xbc\", \"ÿé!\"] [\"Xbc\", \"ÿé!\"] vrai\n");
}

// Appartenance (`in`).

#[test]
fn appartenance() {
    // `x in l`, `x non in l`, `∈`, `∉` : listes (égalité) et textes (texte affiché).
    identique("in_listes",
        "quet l <- [1, \"a\", 2.5, nul, [3], vrai]\ndist(1 in l, 2 in l, \"a\" in l, \"b\" in l, 2.5 in l, nul in l, [3] in l, [4] in l, vrai in l, faux in l)\ndist(1.0 in l, 3 in [3.0], 2 ** 70 in [2 ** 70], 1 in [], [] in [[]], 0 in [faux], 1 in [vrai])\ndist(1 non in l, 9 non in l, 1 ∈ l, 9 ∈ l, 1 ∉ l, 9 ∉ l)\nquet x <- 3\nsi x in [1, 2, 3]:\n    dist \"trouvé\"\nci fine\nsi x non in [1, 2]:\n    dist \"absent\"\nci fine\ndist(non (x in [3]), (x in [3]) = vrai, x in [3] et x in [4], x in [3] ou x in [4])\n",
        "vrai faux vrai faux vrai vrai vrai faux vrai faux\nvrai vrai vrai faux vrai vrai vrai\nfaux vrai vrai faux faux vrai\ntrouvé\nabsent\nfaux vrai faux vrai\n");
    identique("in_textes",
        "quet t <- \"bonjour le monde\"\ndist(\"jour\" in t, \"soir\" in t, \"\" in t, \"\" in \"\", \"b\" in \"\", \"o\" in t, \"monde\" non in t)\ndist(1 in \"a1b\", 12 in \"123\", 2.5 in \"x2.5\", nul in \"nul\", vrai in \"vrai!\", [1] in \"[1]\", [1, \"a\"] in \"[1, \\\"a\\\"]\")\ndist(\"é\" in \"café\", \"ë\" in \"café\", \"✦\" ∈ \"✦ ok\", \"x\" ∉ \"abc\")\n",
        "vrai faux vrai vrai faux vrai faux\nvrai vrai vrai vrai vrai vrai vrai\nvrai faux vrai vrai\n");
    identique("in_ordre_evaluation",
        "savir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\ndist(suivre(\"x\", 1) in suivre(\"l\", [1]))\ndist(suivre(\"y\", 2) non in suivre(\"m\", [1]))\n",
        "eval x\neval l\nvrai\neval y\neval m\nvrai\n");
    identique("in_types",
        "quet n: entier <- 2\nquet r: reel <- 2.0\nquet b: bool <- vrai\nquet s: texte <- \"2\"\ndist(n in [1, 2], r in [2], b in [1], s in [2], s in \"123\", n in \"x2\")\nquet c: bool <- n in [2]\ndist c\nsavir est_voyelle(c: texte) rend bool:\n    rendre c in \"aeiouy\"\nci fine\ndist(est_voyelle(\"a\"), est_voyelle(\"b\"))\n",
        "vrai vrai vrai faux vrai vrai\nvrai\nvrai faux\n");
    identique("in_boucle",
        "quet vus <- []\nquet doublons <- []\nde i <- 1 jusques a 20:\n    quet v <- (i * 7) % 10\n    si v in vus:\n        si v non in doublons:\n            doublons.ajouter(v)\n        ci fine\n    altresi:\n        vus.ajouter(v)\n    ci fine\nci fine\ndist(vus, doublons)\n",
        "[7, 4, 1, 8, 5, 2, 9, 6, 3, 0] [7, 4, 1, 8, 5, 2, 9, 6, 3, 0]\n");
}

#[test]
fn appartenance_erreurs() {
    erreur("in_entier",
        "dist 0\ndist 1 in 5\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'in': 'entier' n'est pas une collection.");
    erreur("in_nul",
        "dist 0\ndist 1 in nul\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'in': 'noient' n'est pas une collection.");
    erreur("in_reel",
        "dist 0\ndist 1 in 2.5\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'in': 'reel' n'est pas une collection.");
    erreur("in_bool",
        "dist 0\ndist 1 in vrai\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'in': 'bool' n'est pas une collection.");
    erreur("non_in_entier",
        "dist 0\ndist 1 non in 5\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'non in': 'entier' n'est pas une collection.");
    erreur("pas_dans_entier",
        "dist 0\ndist 1 ∉ 5\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'non in': 'entier' n'est pas une collection.");
    erreur("dans_grand",
        "dist 0\ndist 1 ∈ 2 ** 70\ndist 1\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'in': 'entier' n'est pas une collection.");
    identique("in_liste_incomparable",
        "dist 0\ndist \"a\" in [1, \"a\"]\ndist 1\n",
        "0\nvrai\n1\n");
}

// ─── Listes typées ────────────────────────────────────────────────────────

/// `instruction` sous `assaier` : son message est affiché (« refus : … »).
fn sous_assaier(instruction: &str) -> String {
    format!("assaier:\n    {instruction}\nsi damno e:\n    dist \"refus : \" + e\nci fine\n")
}

#[test]
fn listes_typees_naissance() {
    controle_des_marques();
    // Une nouvelle liste naît typée à l'endroit annoté ; une liste qui
    // existe déjà ne change pas.
    identique("listes_typees_naissance",
        "quet l: liste[entier] <- [1, 2, 3]\nquet r: liste[reel] <- [1.5, -0.0]\nquet b: liste[bool] <- [vrai, faux]\n\
         quet t: liste[texte] <- [\"a\"]\nquet v: liste[texte] <- []\nv.ajouter(\"x\")\ndist(l, r, b, t, v, type(l))\n\
         quet z: liste[entier] <- [0] * 3\nquet c: liste[entier] <- [x * 2 por cadhuna x in [1, 2]]\nquet a <- [5, 6]\n\
         quet d: liste[entier] <- a + a\nquet e: liste[entier] <- [] + a\nquet f: liste[entier] <- [1] si vrai autrement []\n\
         quet g: liste[entier] <- a[1..1]\nquet h: liste[entier] <- a.copier()\ndist(z, c, d, e, f, g, h)\n\
         a.ajouter(\"a ne change pas\")\ndist a\n\
         quet i: liste[entier] <- intervalle(1, 4)\nquet j: liste[texte] <- \"x,y\".diviser(\",\")\n\
         quet k: liste[texte] <- {\"k\": 1}.cles()\nquet m: liste[entier] <- trier([3, 1])\ndist(i, j, k, m)\n",
        "[1, 2, 3] [1.5, -0.0] [vrai, faux] [\"a\"] [\"x\"] liste\n[0, 0, 0] [2, 4] [5, 6, 5, 6] [5, 6] [1] [5] [5, 6]\n\
         [5, 6, \"a ne change pas\"]\n[1, 2, 3] [\"x\", \"y\"] [\"k\"] [1, 3]\n");
    // Chaque élément vérifié, sans conversion ; une liste sans type qui
    // existe déjà est refusée.
    let mut source = String::new();
    for i in [
        "quet m: liste[entier] <- [1, \"a\"]",
        "quet r: liste[reel] <- [1.5, 2]",
        "quet n: liste[entier] <- [1, 2 ** 70]",
        "quet u: liste[bool] <- [] + [vrai, 1]",
        "quet w: liste[entier] <- [1] + [\"x\"]",
        "quet a <- [1, 2]\n    quet b: liste[entier] <- a",
        "quet t: liste[texte] <- [\"a\"]\n    quet b: liste[entier] <- t",
        "quet c: liste[texte] <- intervalle(1, 2)",
        "quet a <- [1, \"x\"]\n    quet b: liste[entier] <- a.copier()",
        "quet d: liste[texte] <- inverser([\"a\", 2])",
    ] {
        source.push_str(&sous_assaier(i));
    }
    identique("listes_typees_naissance_refus", &source,
        "refus : Variable 'm' : élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a).\n\
         refus : Variable 'r' : élément 2 — type 'reel' attendu, reçu 'entier' (valeur : 2).\n\
         refus : Variable 'n' : élément 2 — entier de 64 bits attendu, reçu un entier trop grand (valeur : 1180591620717411303424).\n\
         refus : Variable 'u' : élément 2 — type 'bool' attendu, reçu 'entier' (valeur : 1).\n\
         refus : Variable 'w' : élément 2 — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         refus : Variable 'b' : type 'liste[entier]' attendu, reçu 'liste' (valeur : [1, 2]).\n\
         refus : Variable 'b' : type 'liste[entier]' attendu, reçu 'liste[texte]' (valeur : [\"a\"]).\n\
         refus : Variable 'c' : élément 1 — type 'texte' attendu, reçu 'entier' (valeur : 1).\n\
         refus : Variable 'b' : élément 2 — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         refus : Variable 'd' : élément 1 — type 'texte' attendu, reçu 'entier' (valeur : 2).\n");
    erreur("listes_typees_naissance_ligne", "dist 0\nquet m: liste[entier] <- [1, \"a\"]\n", "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'm' : élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a).");
}

#[test]
fn listes_typees_modifications() {
    controle_des_marques();
    // Tout ajout est vérifié, par n'importe quel nom ; un ajout refusé
    // laisse la liste intacte.
    let mut source = String::from("quet l: liste[entier] <- [1, 2, 3]\nquet x: liste <- l\n");
    for i in [
        "l.etendre([4, \"x\", 5])",
        "l[1..2] <- [7, \"y\"]",
        "l[1..3 pas 2] <- [7, \"y\"]",
        "l +<- [8, \"z\"]",
        "x +<- [9, \"w\"]",
        "l.ajouter(1.5)",
        "l.inserer(1, \"a\")",
        "l[2] <- vrai",
        "x.etendre([\"a\"])",
        "l[5] <- \"a\"",
        "l <- 5",
        "l <- [\"a\"]",
    ] {
        source.push_str(&sous_assaier(i));
        source.push_str("dist(l, x)\n");
    }
    source.push_str("l.trier()\nl.inverser()\ndist l.pop()\nl.retirer(3)\nl.ajouter(7)\nl[1] <- 0\nl[2..2] <- [8, 9]\nl.etendre([10])\nl +<- [11]\ndist(l, x)\n");
    let intacte = |m: &str| format!("refus : {m}\n[1, 2, 3] [1, 2, 3]\n");
    let attendu = [
        "etendre(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).",
        "Tranche : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : y).",
        "Tranche : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : y).",
        "Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : z).",
        "Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : w).",
        "ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'reel' (valeur : 1.5).",
        "inserer(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).",
        "Index 2 : élément de liste[entier] — type 'entier' attendu, reçu 'bool' (valeur : vrai).",
        "etendre(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).",
        "Index 5 hors bornes (longueur 3).",
        "Variable 'l' : type 'liste[entier]' attendu, reçu 'entier' (valeur : 5).",
        "Variable 'l' : élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).",
    ]
    .map(intacte)
    .concat()
        + "1\n[0, 8, 9, 10, 11] [0, 8, 9, 10]\n";
    identique("listes_typees_modifications", &source, &attendu);
}

#[test]
fn listes_typees_operations() {
    controle_des_marques();
    // +, *, tranche, copier(), sous_liste() d'une liste[T] : une liste[T] ;
    // liste typée + liste sans type, dans les deux ordres : une liste[T].
    let mut source = String::from("quet l: liste[entier] <- [1, 2]\nquet u <- [3, 4]\n");
    for (nom, expr) in [("a", "l + [4]"), ("b", "u + l"), ("c", "l + u"), ("d", "l * 2"), ("e", "l[2..2]"), ("f", "l.copier()"), ("g", "l.sous_liste(1, 1)")] {
        source.push_str(&format!("quet {nom} <- {expr}\ndist {nom}\n"));
        source.push_str(&sous_assaier(&format!("{nom}.ajouter(\"x\")")));
    }
    source.push_str("quet total <- []\ntotal <- total + l\ndist total\n");
    source.push_str(&sous_assaier("total.ajouter(\"trois\")"));
    source.push_str("dist total\n");
    for i in ["dist [\"x\"] + l", "quet t: liste[texte] <- []\n    dist l + t", "quet r: liste[reel] <- [1.5]\n    dist r + l", "dist l + 1"] {
        source.push_str(&sous_assaier(i));
    }
    source.push_str("quet r: liste[reel] <- [1.0, 2.0]\ndist(l = r, l = [1, 2], 2 in l, \"{l}\", u)\n");
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    let mut attendu: String = ["[1, 2, 4]", "[3, 4, 1, 2]", "[1, 2, 3, 4]", "[1, 2, 1, 2]", "[2]", "[1, 2]", "[1]"]
        .map(|v| format!("{v}\n{refus_x}"))
        .concat();
    attendu.push_str("[1, 2]\nrefus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : trois).\n[1, 2]\n\
        refus : Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
        refus : Opération '+' invalide entre liste[entier] et liste[texte]\n\
        refus : Opération '+' invalide entre liste[reel] et liste[entier]\n\
        refus : Opération '+' invalide entre liste et entier\n\
        vrai vrai vrai [1, 2] [3, 4]\n");
    identique("listes_typees_operations", &source, &attendu);
}

#[test]
fn listes_typees_fonctions() {
    controle_des_marques();
    // Paramètres, valeurs par défaut, résultats ; fonctions nommées,
    // anonymes, employées comme valeurs (variable, élément de liste).
    identique("listes_typees_fonctions",
        &("savir f(l: liste[entier]):\n    l.ajouter(9)\n    rendre l\nci fine\ndist(f([1]), f([] + [2]))\n\
         savir d(l: liste[entier] <- []):\n    l.ajouter(1)\n    rendre l\nci fine\ndist(d(), d())\n\
         savir r() rend liste[texte]:\n    rendre diviser(\"un deux\", \" \")\nci fine\nquet m <- r()\nm.ajouter(\"trois\")\ndist m\n\
         quet g <- savir(l: liste[reel]) rend liste[reel]: l + [0.5]\ndist g([1.5])\nquet h <- [g]\ndist h[1]([2.5])\n\
         quet k <- f\ndist k([3])\nsavir garde(l: liste):\n    rendre l\nci fine\nquet p <- garde(f([4]))\n".to_string() + &sous_assaier("p.ajouter(\"x\")") +
         "quet c <- 1\nquet ferme <- savir(l: liste[entier], n: entier <- 2): l * n + [c]\ndist ferme([7])\n"),
        "[1, 9] [2, 9]\n[1] [1]\n[\"un\", \"deux\", \"trois\"]\n[1.5, 0.5]\n[2.5, 0.5]\n[3, 9]\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n[7, 7, 1]\n");
    let mut source = String::from(
        "savir f(l: liste[texte]):\n    rendre l\nci fine\nsavir r() rend liste[entier]:\n    quet v <- [1]\n    rendre v\nci fine\n\
         savir s() rend liste[entier]:\n    rendre [1, 2.5]\nci fine\nsavir d(l: liste[entier] <- [\"x\"]):\n    rendre l\nci fine\n\
         quet g <- savir(l: liste[reel]): l\nquet h <- [g]\nquet k <- f\nquet a <- [1]\n");
    for i in ["f([\"a\", 3])", "f(a)", "r()", "s()", "d()", "g([1])", "h[1]([1.5, 2])", "k([nul])", "g([1.5] + [2])", "k(a)",
              "f([1] si faux autrement [\"b\", 2])"] {
        source.push_str(&sous_assaier(&format!("dist {i}")));
    }
    identique("listes_typees_fonctions_refus", &source,
        "refus : 'f' : argument 'l', élément 2 — type 'texte' attendu, reçu 'entier' (valeur : 3).\n\
         refus : 'f' : argument 'l' — type 'liste[texte]' attendu, reçu 'liste' (valeur : [1]).\n\
         refus : 'r' doit rendre 'liste[entier]', a rendu 'liste' (valeur : [1]).\n\
         refus : 's' doit rendre 'liste[entier]' : élément 2 — type 'entier' attendu, reçu 'reel' (valeur : 2.5).\n\
         refus : 'd' : valeur par défaut de 'l', élément 1 — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         refus : '<lambda>' : argument 'l', élément 1 — type 'reel' attendu, reçu 'entier' (valeur : 1).\n\
         refus : '<lambda>' : argument 'l', élément 2 — type 'reel' attendu, reçu 'entier' (valeur : 2).\n\
         refus : 'f' : argument 'l', élément 1 — type 'texte' attendu, reçu 'noient' (valeur : nul).\n\
         refus : '<lambda>' : argument 'l', élément 2 — type 'reel' attendu, reçu 'entier' (valeur : 2).\n\
         refus : 'f' : argument 'l' — type 'liste[texte]' attendu, reçu 'liste' (valeur : [1]).\n\
         refus : 'f' : argument 'l', élément 2 — type 'texte' attendu, reçu 'entier' (valeur : 2).\n");
    // Variable qui porte le nom d'une prédéfinie créatrice : sa fonction
    // rend une liste qui n'est pas typée après coup.
    deux_fois("listes_typees_variable_creatrice",
        "quet mots <- savir(t): [t]\nquet b: liste[texte] <- mots(\"a\")\n");
    erreur("listes_typees_fonction_ligne", "savir f(l: liste[entier]):\n    rendre l\nci fine\ndist 0\ndist f([\"a\"])\n", "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'f' : argument 'l', élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).");
}

// ─── Listes typées imbriquées ─────────────────────────────────────────────

#[test]
fn listes_imbriquees_naissance() {
    controle_des_marques();
    // Chaque place typée : les listes créées par l'expression, à chaque
    // niveau, naissent du type de leur niveau.
    let ligne_typee = |l: &str| sous_assaier(&format!("{l}.ajouter(\"x\")"));
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[1], [2] + [3], [4] * 2, [x por cadhuna x in [5]], [6, 7][1..1]]\ndist m\n");
    for i in 1..=5 {
        source.push_str(&ligne_typee(&format!("m[{i}]")));
    }
    source.push_str(
        "m <- [[8]]\nsavir f(p: liste[liste[entier]]) rend liste[liste[entier]]:\n    p[1].ajouter(9)\n    rendre p + [[10]]\nci fine\n\
         quet r <- f([[1]])\ndist r\n");
    source.push_str(&ligne_typee("r[1]"));
    source.push_str(&ligne_typee("r[2]"));
    source.push_str(
        "savir d(p: liste[liste[entier]] <- [[0]]):\n    rendre p\nci fine\nquet q <- d()\ndist q\n\
         quet g <- savir(p: liste[liste[entier]]) rend liste[liste[entier]]: p\nquet s <- g([[1], [2]])\ndist s\n");
    source.push_str(&ligne_typee("q[1]"));
    source.push_str(&ligne_typee("s[1]"));
    source.push_str("m.ajouter([1])\nm.inserer(1, [2])\nm.etendre([[3], [4]])\nm[1] <- [5]\nm[2..2] <- [[6]]\ndist m\n");
    for i in 1..=5 {
        source.push_str(&ligne_typee(&format!("m[{i}]")));
    }
    source.push_str("quet c: liste[liste[liste[texte]]] <- [[[\"a\"]], []]\nc[2] <- [[\"b\"] * 2]\ndist(c, type(c), type(c[1]))\n");
    source.push_str(&sous_assaier("c[2][1].ajouter(1)"));
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    let attendu = format!(
        "[[1], [2, 3], [4, 4], [5], [6]]\n{}[[1, 9], [10]]\n{refus_x}{refus_x}[[0]]\n[[1], [2]]\n{refus_x}{refus_x}\
         [[5], [6], [1], [3], [4]]\n{}[[[\"a\"]], [[\"b\", \"b\"]]] liste liste\n\
         refus : ajouter(): élément de liste[texte] — type 'texte' attendu, reçu 'entier' (valeur : 1).\n",
        refus_x.repeat(5),
        refus_x.repeat(5),
    );
    identique("listes_imbriquees_naissance", &source, &attendu);
}

#[test]
fn listes_imbriquees_refus() {
    controle_des_marques();
    // Messages à chemin, ligne existante sans type refusée (et jamais
    // modifiée), modification refusée sans effet à tous les niveaux.
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[1, 2], [3]]\nquet x: liste <- m\nquet r: liste[reel] <- [1.5]\nquet u <- [1]\n\
         quet rr: liste[liste[reel]] <- [[1.5]]\nsavir f(p: liste[liste[entier]]):\n    rendre p\nci fine\n");
    for i in [
        "quet n: liste[liste[entier]] <- [[1], [2.5]]",
        "quet c: liste[liste[liste[entier]]] <- [[[1]], [[2], [3, \"a\"]]]",
        "quet n: liste[liste[entier]] <- [[1], [2 ** 70]]",
        "quet n: liste[liste[entier]] <- [u, [1]]",
        "m.ajouter(r)",
        "m.ajouter(u)",
        "m.ajouter([4, \"x\"])",
        "m.inserer(1, [[1]])",
        "m[1] <- 3",
        "m[1] <- [1, 2.5]",
        "m[1] <- u",
        "m[1..1] <- [[7], [\"y\"]]",
        "m[1..2 pas 2] <- [[7.5]]",
        "m.etendre([[5], [6.5]])",
        "m.etendre([[2], u])",
        "m +<- [[8], [vrai]]",
        "m +<- [u]",
        "x.ajouter([9, \"w\"])",
        "m[1].ajouter(\"z\")",
        "m[1][1] <- \"w\"",
        "m <- [[1], [2], 3]",
        "f(rr)",
        "f([[1], [\"a\"]])",
        "dist m + rr",
        "dist m + [[3.5]]",
        "dist [[\"a\"]] + m",
        "m.ajouter(m)",
        "m[9] <- [[\"a\"]]",
    ] {
        source.push_str(&sous_assaier(i));
        source.push_str("dist(m, u)\n");
    }
    let lignes = [
        "Variable 'n' : élément 2, élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 2.5).",
        "Variable 'c' : élément 2, élément 2, élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a).",
        "Variable 'n' : élément 2, élément 1 — entier de 64 bits attendu, reçu un entier trop grand (valeur : 1180591620717411303424).",
        "Variable 'n' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).",
        "ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste[reel]' (valeur : [1.5]).",
        "ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).",
        "ajouter(): élément de liste[liste[entier]], élément 2 — type 'entier' attendu, reçu 'texte' (valeur : x).",
        "inserer(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'liste' (valeur : [1]).",
        "Index 1 : élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'entier' (valeur : 3).",
        "Index 1 : élément de liste[liste[entier]], élément 2 — type 'entier' attendu, reçu 'reel' (valeur : 2.5).",
        "Index 1 : élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).",
        "Tranche : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'texte' (valeur : y).",
        "Tranche : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 7.5).",
        "etendre(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 6.5).",
        "etendre(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).",
        "Opération '+' : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'bool' (valeur : vrai).",
        "Opération '+' : élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).",
        "ajouter(): élément de liste[liste[entier]], élément 2 — type 'entier' attendu, reçu 'texte' (valeur : w).",
        "ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : z).",
        "Index 1 : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : w).",
        "Variable 'm' : élément 3 — type 'liste[entier]' attendu, reçu 'entier' (valeur : 3).",
        "'f' : argument 'p' — type 'liste[liste[entier]]' attendu, reçu 'liste[liste[reel]]' (valeur : [[1.5]]).",
        "'f' : argument 'p', élément 2, élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).",
        "Opération '+' invalide entre liste[liste[entier]] et liste[liste[reel]]",
        "Opération '+' : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 3.5).",
        "Opération '+' : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).",
        "ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste[liste[entier]]' (valeur : [[1, 2], [3]]).",
        "Index 9 hors bornes (longueur 2).",
    ];
    let attendu: String = lignes.map(|m| format!("refus : {m}\n[[1, 2], [3]] [1]\n")).concat();
    identique("listes_imbriquees_refus", &source, &attendu);
}

#[test]
fn listes_imbriquees_partage_et_copie() {
    controle_des_marques();
    // Le littéral répété partage ses lignes ; copie_profonde les sépare, et
    // convertit à une place typée (sans toucher à l'original) ; `+`,
    // tranche, copier() et `*` partagent les lignes.
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[0] * 2] * 2\nm[1][1] <- 5\nquet u <- [[0] * 2] * 2\nu[1][1] <- 5\ndist(m, u)\n\
         quet v <- [[0] * 2] * 2\nquet c <- copie_profonde(v)\nc[1][1] <- 5\ndist(v, c)\n\
         quet t: liste[liste[entier]] <- [[0] * 2] * 2\nquet d: liste[liste[entier]] <- copie_profonde(t)\nd[1][1] <- 5\ndist(t, d)\n\
         quet w <- [[1, 2], [3]]\nquet k: liste[liste[entier]] <- copie_profonde(w)\nw[1].ajouter(\"w\")\ndist(w, k)\n\
         quet a <- m + []\nquet b <- m[1..2]\nquet e <- m.copier()\nquet g <- m * 1\nm[2].ajouter(9)\ndist(a, b, e, g)\n\
         quet s: liste[entier] <- copie_profonde([1, 2] + [3])\n\
         quet c3: liste[liste[liste[entier]]] <- [[[0] * 2] * 2]\nc3[1][1][1] <- 7\nc3[1] <- [[0] * 2] * 2\nc3[1][2][2] <- 8\ndist(s, c3)\n");
    for i in ["k[1].ajouter(\"x\")", "s.ajouter(1.5)", "quet r: liste[liste[entier]] <- copie_profonde([[1], [\"a\"]])",
              "quet r: liste[liste[entier]] <- w + []", "quet r: liste[liste[entier]] <- w.copier()", "c3[1][1].ajouter(\"x\")"] {
        source.push_str(&sous_assaier(i));
    }
    identique("listes_imbriquees_partage_et_copie", &source,
        "[[5, 0], [5, 0]] [[5, 0], [5, 0]]\n[[0, 0], [0, 0]] [[5, 0], [0, 0]]\n[[0, 0], [0, 0]] [[5, 0], [0, 0]]\n\
         [[1, 2, \"w\"], [3]] [[1, 2], [3]]\n[[5, 0, 9], [5, 0, 9]] [[5, 0, 9], [5, 0, 9]] [[5, 0, 9], [5, 0, 9]] [[5, 0, 9], [5, 0, 9]]\n\
         [1, 2, 3] [[[0, 8], [0, 8]]]\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'reel' (valeur : 1.5).\n\
         refus : Variable 'r' : élément 2, élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).\n\
         refus : Variable 'r' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1, 2, \"w\"]).\n\
         refus : Variable 'r' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1, 2, \"w\"]).\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n");
}

#[test]
fn listes_imbriquees_places_sans_type() {
    controle_des_marques();
    // Une liste reçue par un paramètre « liste » garde son type ; dans une
    // liste sans type, un dictionnaire ou une fonction-valeur sans liste[T],
    // les listes créées restent sans type.
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[0]]\nsavir g(x: liste):\n    x[1] <- [7]\n    x.ajouter([8])\n    x[1..1] <- [[6]]\n    \
         x.ajouter([8.5])\nci fine\n");
    source.push_str(&sous_assaier("g(m)"));
    source.push_str("dist m\n");
    source.push_str(&sous_assaier("m[1].ajouter(\"x\")"));
    source.push_str(&sous_assaier("m[2].ajouter(\"x\")"));
    source.push_str(
        "quet n <- [[1]]\nn[1] <- [2]\nn[1].ajouter(\"x\")\nn[1..1] <- [[3]]\nn[1].ajouter(\"y\")\nn.ajouter([4])\nn[2].ajouter(\"z\")\n\
         quet d <- {\"a\": 1}\nd[\"a\"] <- [[4]]\nd[\"a\"][1].ajouter(\"z\")\n\
         quet h <- savir(x): x\nquet p <- h([[5]])\np[1].ajouter(\"p\")\nquet q <- [[6]] + [[7]]\nq[2].ajouter(\"q\")\n\
         dist(n, d, p, q)\n");
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    identique("listes_imbriquees_places_sans_type", &source, &format!(
        "refus : ajouter(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 8.5).\n\
         [[6], [8]]\n{refus_x}{refus_x}[[3, \"y\"], [4, \"z\"]] {{a: [[4, \"z\"]]}} [[5, \"p\"]] [[6], [7, \"q\"]]\n"));
}

#[test]
fn listes_imbriquees_interruptions() {
    controle_des_marques();
    // Erreur ou lever au milieu d'un littéral imbriqué, attrapés ; fonctions
    // appelées pendant la construction qui gardent leur argument.
    let mut source = String::from("quet m: liste[liste[entier]] <- [[0]]\nsavir boum():\n    lever \"boum\"\nci fine\n");
    for i in ["m <- [[1], [2, 1 // 0]]", "m <- [[1], [boum()]]", "m.ajouter([[1], boum()][1])", "m[1] <- [3, boum()]"] {
        source.push_str(&sous_assaier(i));
    }
    source.push_str(
        "dist m\nquet garde <- []\nsavir garder(x):\n    garde.ajouter(x)\n    rendre x\nci fine\n\
         savir garder_t(x: liste[entier]) rend liste[entier]:\n    garde.ajouter(x)\n    rendre x\nci fine\n\
         quet h <- savir(x): garde.ajouter(x)\nquet k <- savir(x): x\n");
    source.push_str(&sous_assaier("m <- [garder([1]), [2]]"));
    source.push_str("m <- [garder_t([3]), [4]]\n");
    source.push_str(&sous_assaier("m <- [h([5])]"));
    source.push_str(&sous_assaier("m <- [k([6])]"));
    source.push_str("dist(m, garde)\ngarde[1].ajouter(\"sans type\")\n");
    source.push_str(&sous_assaier("garde[2].ajouter(\"x\")"));
    source.push_str("garde[3].ajouter(\"sans type\")\ndist garde\n");
    identique("listes_imbriquees_interruptions", &source,
        "refus : Division entière par zéro.\nrefus : boum\nrefus : boum\nrefus : boum\n[[0]]\n\
         refus : Variable 'm' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         refus : Variable 'm' : élément 1 — type 'liste[entier]' attendu, reçu 'noient' (valeur : nul).\n\
         refus : Variable 'm' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [6]).\n\
         [[3], [4]] [[1], [3], [5]]\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         [[1, \"sans type\"], [3], [5, \"sans type\"]]\n");
}

#[test]
fn listes_imbriquees_controle_eprouve() {
    // Compilé avec le contrôle des marques et lancé sans effacer les marques
    // (« oubli ») : le contrôle arrête le programme (code 70).
    if !lancable() {
        return;
    }
    let d = dossier("listes_imbriquees_controle_eprouve");
    std::fs::write(d.join("prog.fari"), "quet m: liste[liste[entier]] <- [[1]]\nquet u <- [[0]]\nu[1] <- [5]\ndist u\n").unwrap();
    controle_des_marques();
    let c = compiler(&d);
    assert!(c.status.success(), "{}", texte(&c.stderr));
    let oubli = executer(natif(d.join(exe("prog"))).env("FARI_CONTROLE_MARQUES", "oubli").current_dir(&d));
    assert_eq!(oubli.code, Some(70), "{oubli:?}");
    assert!(oubli.erreurs.contains("Contrôle des marques : une liste marquée est accessible par la variable n° 2 (ligne 3)."), "{oubli:?}");
    let normal = executer(natif(d.join(exe("prog"))).env("FARI_CONTROLE_MARQUES", "1").current_dir(&d));
    assert_eq!((normal.sortie.as_str(), normal.code), ("[[5]]\n", Some(0)), "{normal:?}");
}

// ─── Dictionnaires typés ──────────────────────────────────────────────────

/// Les programmes de `tests/dicts_types.rs` que le sous-ensemble compilé
/// couvre : même source, même sortie attendue.
macro_rules! dicts_types {
    ($($test:ident $nom:literal),* $(,)?) => {
        $(#[test]
        fn $test() {
            controle_des_marques();
            identique(
                concat!("dicts_types_", $nom),
                include_str!(concat!("dicts_types/", $nom, ".fari")),
                include_str!(concat!("dicts_types/", $nom, ".txt")),
            );
        })*
    };
}

dicts_types!(
    dicts_types_naissance "naissance",
    dicts_types_fonctions "fonctions",
    dicts_types_cles_et_messages "cles_et_messages",
    dicts_types_refus_sans_effet "refus_sans_effet",
    dicts_types_listes_ajoutees "listes_ajoutees",
    dicts_types_partage_et_copies "partage_et_copies",
    dicts_types_conversion "conversion",
    dicts_types_lecture_et_ordre "lecture_et_ordre",
    dicts_types_interruptions "interruptions",
    dicts_types_arguments "arguments",
    dicts_types_places_sans_type "places_sans_type",
    dicts_types_cycles "cycles",
    dicts_types_boucle_entier "boucle_entier",
    dicts_types_sans_dict_type "sans_dict_type",
);

#[test]
fn dicts_types_erreurs() {
    // Une erreur que rien n'attrape : même message, même ligne, même code.
    controle_des_marques();
    for (i, (source, sortie, message)) in [
        ("quet d: dict[texte, entier] <- {}\ndist 1\nd[\"a\"] <- \"x\"\n", "1\n",
            "Ligne 3 — Clé 'a' : valeur de dict[texte, entier] — type 'entier' attendu, reçu 'texte' (valeur : x)."),
        ("quet t: dict[texte, liste[entier]] <- {\"a\": [1, 2.5]}\n", "",
            "Ligne 1 — Variable 't' : clé 'a', élément 2 — type 'entier' attendu, reçu 'reel' (valeur : 2.5)."),
        ("quet d: dict[texte, reel] <- {}\nd[1] <- 2.5\n", "",
            "Ligne 2 — Clé de dict[texte, reel] — type 'texte' attendu, reçu 'entier' (valeur : 1)."),
        ("de i: entier <- 1 jusques a 2.5:\n    dist i\nci fine\n", "",
            "Ligne 1 — Fin du 'de' — type 'entier' attendu, reçu 'reel' (valeur : 2.5)."),
    ].into_iter().enumerate() {
        erreur(&format!("dicts_types_erreur_{i}"), source, sortie, &format!("✦ Sagrament rompu — [prog.fari] {message}"));
    }
}

#[test]
fn dicts_types_controle_eprouve() {
    // Comme `listes_imbriquees_controle_eprouve`, pour un dictionnaire créé
    // par une expression et rangé dans une variable sans type.
    if !lancable() {
        return;
    }
    let d = dossier("dicts_types_controle_eprouve");
    std::fs::write(d.join("prog.fari"), "quet d: dict[texte, liste[entier]] <- {\"a\": [1]}\nquet u <- {}\nu[\"a\"] <- [5]\ndist u\n").unwrap();
    controle_des_marques();
    let c = compiler(&d);
    assert!(c.status.success(), "{}", texte(&c.stderr));
    let oubli = executer(natif(d.join(exe("prog"))).env("FARI_CONTROLE_MARQUES", "oubli").current_dir(&d));
    assert_eq!(oubli.code, Some(70), "{oubli:?}");
    let normal = executer(natif(d.join(exe("prog"))).env("FARI_CONTROLE_MARQUES", "1").current_dir(&d));
    assert_eq!((normal.sortie.as_str(), normal.code), ("{a: [5]}\n", Some(0)), "{normal:?}");
}

#[test]
fn dicts_types_sans_runtime() {
    // Le niveau 4 compile les dictionnaires typés (voir
    // `autonome/dicts.rs`) ; sans type, refus précis avec « --autonome »,
    // socle en mode automatique. La variable de boucle typée, elle, s'y
    // calcule directement.
    if !macos() {
        let d = dossier("dicts_types_autonome");
        for (source, ligne) in [
            ("quet d: dict <- {\"a\": 1}\ndist d\n", 1),
            ("dist 1\nsavir f(d: dict):\n    dist d\nci fine\nf({})\n", 2),
        ] {
            std::fs::write(d.join("prog.fari"), source).unwrap();
            let c = compiler_avec(&d, &["--autonome"], "prog");
            let e = texte(&c.stderr);
            assert_eq!(c.status.code(), Some(1), "{source}\n{e}");
            assert!(e.contains(&format!("Ligne {ligne} — ")) && e.contains("dict"), "{source}\n{e}");
            assert!(!e.contains("incohérence interne"), "{source}\n{e}");
        }
        let d = dossier("boucle_entier_autonome");
        std::fs::write(d.join("prog.fari"),
            "quet s: entier <- 0\nde i: entier <- 1 jusques a 10 pas 3:\n    s <- s + i * i\n    i <- i + 100\nci fine\ndist s\n").unwrap();
        let c = compiler_avec(&d, &["--autonome"], "prog");
        assert!(c.status.success(), "{}", texte(&c.stderr));
        if lancable() {
            let x = executer(natif(d.join(exe("prog"))).current_dir(&d));
            assert_eq!((x.sortie.as_str(), x.erreurs.as_str(), x.code), ("166\n", "", Some(0)));
        }
    }
    identique("dicts_types_mode_automatique", "quet d: dict[texte, entier] <- {\"a\": 1}\nd[\"b\"] <- 2\ndist d\n", "{a: 1, b: 2}\n");
}

#[test]
fn listes_imbriquees_sans_runtime() {
    // Le niveau 4 compile les listes imbriquées, comme l'interpréteur (une
    // fonction valeur y reste refusée). Il ne vise pas encore macOS
    // (« --autonome » y est refusé d'emblée) : seule cette partie est
    // sautée ; la comparaison de l'interpréteur et du socle tourne partout.
    if !macos() {
        for (nom, source, attendu) in [
            ("imbriquee_variable", "quet m: liste[liste[entier]] <- [[1]]\ndist m[1][1]\n", "1\n"),
            ("imbriquee_parametre", "savir f(m: liste[liste[entier]]) rend entier:\n    rendre longueur(m[1])\nci fine\ndist f([[1]])\n", "1\n"),
            ("imbriquee_defaut", "savir d(p: liste[liste[entier]] <- [[0]]) rend liste[liste[entier]]:\n    rendre p\nci fine\n\
                quet q <- d()\ndist q\n", "[[0]]\n"),
        ] {
            let d = dossier(&format!("listes_{nom}"));
            std::fs::write(d.join("prog.fari"), source).unwrap();
            let c = compiler_avec(&d, &["--autonome"], "prog");
            assert!(c.status.success(), "[{nom}] {}", texte(&c.stderr));
            if lancable() {
                let x = executer(natif(d.join(exe("prog"))).current_dir(&d));
                assert_eq!((x.sortie.as_str(), x.erreurs.as_str(), x.code), (attendu, "", Some(0)), "[{nom}]");
            }
        }
        let d = dossier("listes_imbriquee_lambda");
        std::fs::write(d.join("prog.fari"), "quet g <- savir(p: liste[liste[entier]]) rend liste[liste[entier]]: p\ndist g([[1], [2]])\n").unwrap();
        let c = compiler_avec(&d, &["--autonome"], "prog");
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "{e}");
        assert!(e.contains("les fonctions employées comme valeurs : "), "{e}");
    }
    identique("listes_imbriquees_mode_automatique", "quet m: liste[liste[entier]] <- [[1], [2]]\ndist m[2][1]\n", "2\n");
    identique("listes_imbriquees_mode_automatique_defaut",
        "savir d(p: liste[liste[entier]] <- [[0]]):\n    p[1].ajouter(1)\n    rendre p\nci fine\ndist(d(), d())\n", "[[0, 1]] [[0, 1]]\n");
}

#[test]
fn listes_imbriquees_venues_d_un_module() {
    controle_des_marques();
    // Une matrice typée venue d'un module (querre), quand le programme
    // principal n'écrit aucune liste typée : mêmes naissances et mêmes refus
    // que si le programme écrivait lui-même l'annotation.
    let module = "savir matrice() rend liste[liste[entier]]:\n    rendre [[1, 2], [3]]\nci fine\n\
                  quet modele: liste[liste[entier]] <- [[0]]\n";
    let mut principal = String::from(
        "quet m <- matrice()\nquet u <- [1]\nm.ajouter([4])\nm.inserer(1, [5])\nm.etendre([[6]])\nm[2] <- [7, 8]\nm[3..3] <- [[9]]\n\
         quet s <- m + [[10]]\ndist(m, s)\n");
    for i in 1..=5 {
        principal.push_str(&sous_assaier(&format!("m[{i}].ajouter(\"x\")")));
    }
    principal.push_str(&sous_assaier("s[6].ajouter(\"x\")"));
    for i in ["m.ajouter([1.5])", "m.ajouter(u)", "m[1] <- [2.5]", "m[1..1] <- [[\"y\"]]", "m.etendre([[1], [\"z\"]])"] {
        principal.push_str(&sous_assaier(i));
    }
    principal.push_str("dist m\nsavir g(x: liste):\n    x.ajouter([13])\n    x[1] <- [14]\nci fine\ng(m)\ndist m\n");
    principal.push_str(&sous_assaier("m[1].ajouter(\"x\")"));
    principal.push_str(&sous_assaier("m[6].ajouter(\"x\")"));
    principal.push_str("quet n <- M.matrice()\nn.ajouter([15])\nmodele.ajouter([16])\ndist(n, modele)\n");
    principal.push_str(&sous_assaier("n[3].ajouter(\"x\")"));
    principal.push_str(&sous_assaier("modele[2].ajouter(\"x\")"));
    principal.push_str("quet w <- [[0]]\nw.ajouter([1])\nw[2].ajouter(\"x\")\ndist w\n");
    assert!(!principal.contains("liste["), "le programme principal ne doit écrire aucune liste typée");
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    let attendu = format!(
        "[[5], [7, 8], [9], [4], [6]] [[5], [7, 8], [9], [4], [6], [10]]\n{}\
         refus : ajouter(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 1.5).\n\
         refus : ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         refus : Index 1 : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 2.5).\n\
         refus : Tranche : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'texte' (valeur : y).\n\
         refus : etendre(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'texte' (valeur : z).\n\
         [[5], [7, 8], [9], [4], [6]]\n[[14], [7, 8], [9], [4], [6], [13]]\n{refus_x}{refus_x}\
         [[1, 2], [3], [15]] [[0], [16]]\n{refus_x}{refus_x}[[0], [1, \"x\"]]\n",
        refus_x.repeat(6),
    );
    let nom = "listes_imbriquees_module";
    let r = deux_fois_modules(nom, &[("mat.fari", module), ("prog.fari", &format!("querre \"mat\"\nquerre \"mat\" comme M\n{principal}"))],
        "prog.fari");
    assert_eq!((r.sortie.as_str(), r.erreurs.as_str(), r.code), (attendu.as_str(), "", Some(0)), "[{nom}]");
    // Le niveau 4 compile la matrice du module, rangée dans une variable
    // sans annotation du programme (il ne vise pas encore macOS).
    if !macos() {
        let d = dossier("listes_imbriquees_module_autonome");
        std::fs::write(d.join("mat.fari"), module).unwrap();
        std::fs::write(d.join("prog.fari"), "querre \"mat\"\nquet m <- matrice()\nm[2].ajouter(4)\ndist(m, modele)\n").unwrap();
        let c = compiler_avec(&d, &["--autonome"], "prog_autonome");
        assert!(c.status.success(), "[{nom}] {}", texte(&c.stderr));
        if lancable() {
            let x = executer(natif(d.join(exe("prog_autonome"))).current_dir(&d));
            assert_eq!((x.sortie.as_str(), x.erreurs.as_str(), x.code), ("[[1, 2], [3, 4]] [[0]]\n", "", Some(0)), "[{nom}]");
        }
    }
    // Le même programme d'un seul fichier : même résultat.
    identique("listes_imbriquees_module_un_fichier", &format!("{module}{}", principal.replace("M.matrice", "matrice")), &attendu);
}

#[test]
fn listes_imbriquees_trier_puis_copie_profonde() {
    controle_des_marques();
    // trier (comme inverser, unique…) crée la liste extérieure, mais ses
    // lignes restent celles de l'argument : sans type, elles sont refusées à
    // une place typée. copie_profonde(trier(…)) les fait naître typées.
    let mut source = String::from("quet u <- [[3, 1], [2]]\n");
    source.push_str(&sous_assaier("quet a: liste[liste[entier]] <- trier([[2], [1]])"));
    source.push_str(&sous_assaier("quet b: liste[liste[entier]] <- trier(u)"));
    source.push_str(&sous_assaier("quet g: liste[liste[entier]] <- inverser([[2], [1]])"));
    source.push_str(
        "quet c: liste[liste[entier]] <- copie_profonde(trier([[2], [1]]))\nquet d: liste[liste[entier]] <- copie_profonde(trier(u))\n\
         d[1].ajouter(4)\ndist(c, d, u)\n");
    source.push_str(&sous_assaier("c[1].ajouter(\"x\")"));
    source.push_str(&sous_assaier("d[2].ajouter(\"x\")"));
    // Une matrice déjà typée : trier garde ses lignes typées (partagées).
    source.push_str("quet m: liste[liste[entier]] <- [[5], [4]]\nquet e: liste[liste[entier]] <- trier(m)\ne[1].ajouter(6)\ndist(e, m)\n");
    source.push_str(&sous_assaier("e[2].ajouter(\"x\")"));
    source.push_str("quet f: liste[liste[entier]] <- copie_profonde(inverser(u))\ndist f\n");
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    identique("listes_imbriquees_trier", &source, &format!(
        "refus : Variable 'a' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         refus : Variable 'b' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [2]).\n\
         refus : Variable 'g' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         [[1], [2]] [[2, 4], [3, 1]] [[3, 1], [2]]\n{refus_x}{refus_x}[[4, 6], [5]] [[5], [4, 6]]\n{refus_x}[[2], [3, 1]]\n"));
}

// ─── por cadhuna et compréhensions ────────────────────────────────────────

#[test]
fn por_cadhuna() {
    // `por cadhuna` : listes et textes, éléments pris au départ, variables neuves à chaque tour.
    identique("por_listes",
        "por cadhuna x in [1, \"a\", 2.5, nul, [3]]:\n    dist x\nci fine\nquet total <- 0\npor cadhuna n in [1, 2, 3, 4]:\n    total <- total + n\nci fine\ndist total\npor cadhuna x in []:\n    dist \"jamais\"\nci fine\npor cadhuna c in \"héllo\":\n    dist c\nci fine\npor cadhuna c in \"\":\n    dist \"jamais\"\nci fine\n",
        "1\na\n2.5\nnul\n[3]\n10\nh\né\nl\nl\no\n");
    identique("por_cessar_avant",
        "por cadhuna x in [1, 2, 3, 4, 5, 6]:\n    si x = 2:\n        avant\n    ci fine\n    si x = 5:\n        cessar\n    ci fine\n    dist x\nci fine\ndist \"fin\"\n",
        "1\n3\n4\nfin\n");
    identique("por_copie_au_depart",
        "quet l <- [1, 2, 3]\npor cadhuna x in l:\n    l.ajouter(x * 10)\n    dist(x, l.longueur())\nci fine\ndist l\nquet m <- [1, 2, 3]\npor cadhuna x in m:\n    m.pop()\n    dist x\nci fine\ndist m\nquet t <- \"ab\"\npor cadhuna c in t:\n    t <- t + \"!\"\n    dist c\nci fine\ndist t\n",
        "1 4\n2 5\n3 6\n[1, 2, 3, 10, 20, 30]\n1\n2\n3\n[]\na\nb\nab!!\n");
    identique("por_variable_locale",
        "quet x <- \"dehors\"\npor cadhuna x in [1, 2]:\n    dist x\n    x <- x * 100\n    dist x\nci fine\ndist x\nquet y <- 0\npor cadhuna i in [1, 2, 3]:\n    quet carre <- i * i\n    y <- y + carre\nci fine\ndist y\n",
        "1\n100\n2\n200\ndehors\n14\n");
    identique("por_imbriques",
        "quet paires <- []\npor cadhuna a in [1, 2, 3]:\n    por cadhuna b in \"xy\":\n        paires.ajouter(a * b)\n    ci fine\nci fine\ndist paires\nquet grille <- [[1, 2], [3, 4], [5]]\nquet s <- 0\npor cadhuna ligne in grille:\n    por cadhuna v in ligne:\n        s <- s + v\n    ci fine\nci fine\ndist s\n",
        "[\"x\", \"y\", \"xx\", \"yy\", \"xxx\", \"yyy\"]\n15\n");
    identique("por_plusieurs_variables",
        "por cadhuna a, b in [[1, 2], [3, 4], [5], [6, 7, 8], \"xy\", []]:\n    dist(a, b)\nci fine\npor cadhuna a, b, c in [[1, 2, 3]]:\n    dist(a + b + c)\nci fine\npor cadhuna a, a in [[1, 2]]:\n    dist a\nci fine\n",
        "1 2\n3 4\n5 nul\n6 7\nx y\nnul nul\n6\n2\n");
    identique("por_dans_fonction",
        "savir somme(l):\n    quet s <- 0\n    por cadhuna x in l:\n        s <- s + x\n    ci fine\n    rendre s\nci fine\nsavir premier_pair(l):\n    por cadhuna x in l:\n        si x % 2 = 0:\n            rendre x\n        ci fine\n    ci fine\n    rendre nul\nci fine\nsavir compte(t, c):\n    quet n <- 0\n    por cadhuna x in t:\n        si x = c:\n            n <- n + 1\n        ci fine\n    ci fine\n    rendre n\nci fine\ndist(somme([1, 2, 3]), somme([]), premier_pair([1, 3, 4, 6]), premier_pair([1]), compte(\"banane\", \"a\"))\n",
        "6 0 4 nul 2\n");
    identique("por_recursif",
        "savir total(l, profondeur):\n    quet s <- 0\n    por cadhuna x in l:\n        si profondeur = 0:\n            s <- s + x\n        altresi:\n            s <- s + total(x, profondeur - 1)\n        ci fine\n    ci fine\n    rendre s\nci fine\nsavir permutations(l):\n    si l == []:\n        rendre [[]]\n    ci fine\n    quet r <- []\n    por cadhuna i in [k por cadhuna k in [1, 2, 3, 4, 5, 6] si k <= l.longueur()]:\n        quet reste <- l[..i - 1] + l[i + 1..]\n        por cadhuna p in permutations(reste):\n            r.ajouter([l[i]] + p)\n        ci fine\n    ci fine\n    rendre r\nci fine\ndist(total([[1, 2], [3]], 1), total([[[1], [2, 3]], [[4]]], 2))\ndist permutations([1, 2, 3])\n",
        "6 10\n[[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]]\n");
}

#[test]
fn por_cadhuna_erreurs() {
    erreur("por_entier",
        "dist 0\npor cadhuna x in 5:\n    dist x\nci fine\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas itérable.");
    erreur("por_nul",
        "dist 0\npor cadhuna x in nul:\n    dist x\nci fine\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'noient' n'est pas itérable.");
    erreur("por_reel_fonction",
        "dist 0\nsavir f(v):\n    por cadhuna x in v:\n        dist x\n    ci fine\nci fine\nf([1])\nf(2.5)\n",
        "0\n1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'reel' n'est pas itérable.");
    erreur("por_plusieurs_non_collection",
        "dist 0\npor cadhuna a, b in [[1, 2], 3]:\n    dist(a, b)\nci fine\n",
        "0\n1 2\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — por cadhuna multi-variables : chaque élément doit être une collection.");
    erreur("por_erreur_dans_corps",
        "dist 0\npor cadhuna x in [1, 0]:\n    dist 1 / x\nci fine\n",
        "0\n1.0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Division par zéro.");
    erreur("por_ordre_evaluation",
        "dist 0\nsavir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\npor cadhuna x in suivre(\"l\", [1, 2]):\n    dist x\nci fine\npor cadhuna x in suivre(\"e\", 7):\n    dist x\nci fine\n",
        "0\neval l\n1\n2\neval e\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 9 — 'entier' n'est pas itérable.");
}

#[test]
fn comprehensions() {
    // Compréhensions de liste (`[expr por cadhuna x in l si cond]`).
    // La variable d'une compréhension n'est pas celle de la boucle.
    identique("comprehension_dans_condition",
        "quet l <- [1]\nin quant [l por cadhuna l in [l.longueur()]] != [3]:\n    quet k <- [l por cadhuna l in [1]]\n    l.ajouter(k)\nci fine\ndist l\n",
        "[1, [1], [1]]\n");
    identique("comprehensions",
        "dist [x * 2 por cadhuna x in [1, 2, 3]]\ndist [x por cadhuna x in [1, 2, 3, 4] si x % 2 = 0]\ndist [c + c por cadhuna c in \"abc\"]\ndist [x por cadhuna x in []]\ndist [x por cadhuna x in [1, nul, 0, \"\", \"a\", [], [0]] si x]\ndist [[x, -x] por cadhuna x in [1, 2] si x > 0]\nquet x <- \"dehors\"\ndist [x por cadhuna x in [1]]\ndist x\ndist [[y * x por cadhuna y in [1, 2]] por cadhuna x in [10, 20]]\ndist [x por cadhuna x in [x por cadhuna x in [3, 4]]]\nquet l <- [3, 1, 2]\nl <- [v + 1 por cadhuna v in l]\ndist l\ndist [l.longueur() por cadhuna _ in l]\ndist [n por cadhuna n in [1, 2, 3] si n non in [2]]\ndist [1 / x por cadhuna x in [1, 2, 4]]\nsavir carres(n):\n    rendre [i * i por cadhuna i in [1, 2, 3, 4, 5] si i <= n]\nci fine\ndist(carres(3), carres(0))\nquet toutes <- []\nde i <- 1 jusques a 3:\n    quet r <- [i * j por cadhuna j in [1, 2]]\n    toutes.ajouter(r)\nci fine\ndist toutes\n",
        "[2, 4, 6]\n[2, 4]\n[\"aa\", \"bb\", \"cc\"]\n[]\n[1, \"a\", [0]]\n[[1, -1], [2, -2]]\n[1]\ndehors\n[[10, 20], [20, 40]]\n[3, 4]\n[4, 2, 3]\n[3, 3, 3]\n[1, 3]\n[1.0, 0.5, 0.25]\n[1, 4, 9] []\n[[1, 2], [2, 4], [3, 6]]\n");
    identique("comprehension_ordre",
        "savir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\ndist [suivre(\"expr {x}\", x) por cadhuna x in suivre(\"liste\", [1, 2, 3]) si suivre(\"cond {x}\", x != 2)]\n",
        "eval liste\neval cond 1\neval expr 1\neval cond 2\neval cond 3\neval expr 3\n[1, 3]\n");
    erreur("comprehension_non_iterable",
        "dist 0\ndist [x por cadhuna x in 5]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas itérable.");
    erreur("comprehension_erreur_expr",
        "dist 0\ndist [1 / x por cadhuna x in [1, 0]]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Division par zéro.");
    erreur("comprehension_erreur_cond",
        "dist 0\ndist [x por cadhuna x in [1, \"a\"] si x > 0]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Comparaison '<' invalide entre entier et texte");
    erreur("comprehension_dans_fonction_erreur",
        "dist 0\nsavir f(v):\n    rendre [x por cadhuna x in v]\nci fine\ndist f([1])\ndist f(nul)\n",
        "0\n[1]\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'noient' n'est pas itérable.");
    erreur("comprehension_ligne_multiple",
        "dist 0\nquet l <- [\n    x * 2\n    por cadhuna x in 9\n]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas itérable.");
}

// ─── Dictionnaires ────────────────────────────────────────────────────────
// Les dictionnaires circulaires : tests de fari-runtime.

#[test]
fn dictionnaires() {
    // Dictionnaires : littéraux (clé = texte affiché), lecture, écriture, égalité, vérité, `in`.
    identique("dict_litteraux",
        "dist {}\ndist {\"a\": 1, \"b\": \"x\\\"y\", \"c\": [1, {\"d\": nul}], \"e\": 2.5, \"f\": vrai}\ndist {1: \"un\", 2.5: \"réel\", vrai: \"v\", nul: \"n\", [1, 2]: \"liste\", 2 ** 70: \"grand\"}\ndist {\"a\": 1, \"a\": 2, \"b\": 3}\ndist [{\"x\": 1}, {}]\nquet d: dict <- {\"k\": 1}\ndist \"d = {d}\"\ndist(\"a\" + {\"b\": 1}, {\"b\": 1} + \"a\")\n",
        "{}\n{a: 1, b: \"x\\\"y\", c: [1, {d: nul}], e: 2.5, f: vrai}\n{1: \"un\", 2.5: \"réel\", vrai: \"v\", nul: \"n\", [1, 2]: \"liste\", 1180591620717411303424: \"grand\"}\n{a: 2, b: 3}\n[{x: 1}, {}]\nd = {k: 1}\na{b: 1} {b: 1}a\n");
    identique("dict_lecture_ecriture",
        "quet d <- {\"a\": 1, \"b\": 2}\ndist(d[\"a\"], d[\"b\"])\nd[\"c\"] <- 3\nd[\"a\"] <- 10\ndist d\nd[1] <- \"un\"\ndist(d[\"1\"], d[1], d[1.0 - 0.0] si faux autrement \"-\")\nd[\"a\"] +<- 5\ndist d\nquet n <- {\"l\": [1, 2], \"d\": {\"x\": 0}}\nn[\"l\"][1] <- \"z\"\nn[\"d\"][\"x\"] +<- 1\nn[\"d\"][\"y\"] <- [n[\"l\"][2]]\ndist n\nquet t <- {\"mot\": \"abc\"}\nt[\"mot\"][1] <- \"A\"\ndist t\n",
        "1 2\n{a: 10, b: 2, c: 3}\nun un -\n{a: 15, b: 2, c: 3, 1: \"un\"}\n{l: [\"z\", 2], d: {x: 1, y: [2]}}\n{mot: \"Abc\"}\n");
    identique("dict_egalite_verite",
        "dist({\"a\": 1, \"b\": 2} == {\"b\": 2, \"a\": 1}, {\"a\": 1} == {\"a\": 1.0}, {\"a\": 1} == {\"a\": 2}, {\"a\": 1} == {\"b\": 1})\ndist({} == {}, {\"a\": 1} != {}, {\"a\": [1, {\"b\": 2}]} == {\"a\": [1, {\"b\": 2}]}, {\"a\": 1} == [1], {} == nul)\nquet d <- {\"x\": 1}\ndist(d == d, [d] == [{\"x\": 1}], d in [{\"x\": 1}], [d].index({\"x\": 1}))\nsi {}:\n    dist \"vide vrai\"\naltresi:\n    dist \"vide faux\"\nci fine\ndist(non {}, non {\"a\": 0}, {} ou \"défaut\")\n",
        "vrai vrai faux faux\nvrai vrai vrai faux faux\nvrai vrai vrai 1\nvide faux\nvrai faux vrai\n");
    identique("dict_in",
        "quet d <- {\"a\": 1, \"2\": 2, \"nul\": 3, \"[1]\": 4}\ndist(\"a\" in d, \"b\" in d, 2 in d, 2.0 in d, nul in d, [1] in d, \"a\" non in d, 1 ∈ d)\n",
        "vrai faux vrai faux vrai vrai faux faux\n");
}

#[test]
fn dictionnaires_erreurs() {
    erreur("dict_cle_absente",
        "dist 0\nquet d <- {\"a\": 1}\ndist d[\"b\"]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Clé 'b' introuvable.");
    erreur("dict_cle_entier_absente",
        "dist 0\nquet d <- {\"1.0\": 1}\ndist d[1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Clé '1' introuvable.");
    erreur("dict_tranche",
        "dist 0\nquet d <- {\"a\": 1}\ndist d[1..2]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'dict' ne supporte pas le slicing [..].");
    erreur("dict_tranche_ecriture",
        "dist 0\nquet d <- {\"a\": 1}\nd[1..2] <- [1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Affectation de tranche non supportée sur 'dict' (listes et texte sont assignables).");
    erreur("dict_comparaison",
        "dist 0\ndist {\"a\": 1} < {\"a\": 2}\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Comparaison '<' invalide entre dict et dict");
    erreur("dict_plus",
        "dist 0\ndist {\"a\": 1} + {\"b\": 2}\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre dict et dict");
    erreur("dict_methode_inconnue",
        "dist 0\ndist {}.foo()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Méthode 'foo' inconnue sur dict.");
    erreur("dict_oppose",
        "dist 0\ndist -{\"a\": 1}\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Négation impossible sur dict");
    erreur("dict_annotation",
        "dist 0\nquet d: dict <- [1]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'd' : type 'dict' attendu, reçu 'liste' (valeur : [1]).");
    erreur("dict_annotation_parametre",
        "dist 0\nsavir f(d: dict):\n    rendre d\nci fine\ndist f({})\ndist f(\"x\")\n",
        "0\n{}\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 6 — 'f' : argument 'd' — type 'dict' attendu, reçu 'texte' (valeur : x).");
    erreur("dict_parcours_non_collection",
        "dist 0\npor cadhuna a, b in {\"x\": 1}.valeurs():\n    dist a\nci fine\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — por cadhuna multi-variables : chaque élément doit être une collection.");
    erreur("dict_index_liste",
        "dist 0\nquet l <- [1]\ndist l[{\"a\": 1}]\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Index doit être un entier");
    erreur("dict_trier",
        "dist 0\nquet l <- [{\"a\": 1}, {\"b\": 2}]\nl.trier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Comparaison '<' invalide entre dict et dict");
    erreur("dict_lever",
        "dist 0\nlever {\"erreur\": 1}\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — {erreur: 1}");
}

#[test]
fn dictionnaires_methodes() {
    // Toutes les méthodes de dictionnaire.
    identique("dict_methodes",
        "quet d <- {\"a\": 1, \"b\": 2, \"c\": 3}\ndist(d.cles(), d.keys(), d.valeurs(), d.values(), d.paires(), d.items())\ndist(d.contient(\"a\"), d.contains(\"z\"), d.a_cle(\"b\"), d.longueur(), d.len())\ndist(d.obtenir(\"a\"), d.get(\"z\"), d.obtenir(\"z\", 0), d.get(\"b\", 0))\ndist(d.retirer(\"b\"), d.supprimer(\"z\"), d)\nd.definir(\"b\", 20)\nd.set(\"a\", 10)\nd.definir(\"vide\")\ndist d\nd.mettre_a_jour({\"c\": 30, \"d\": 4})\nd.update({\"e\": 5})\nd.mettre_a_jour(5)\nd.mettre_a_jour(d)\ndist d\nquet c <- d.copier()\nc[\"a\"] <- \"copie\"\ndist(d[\"a\"], c[\"a\"], d.copy() == d)\nquet l <- {\"l\": [1]}\nquet m <- l.copier()\nm[\"l\"].ajouter(2)\ndist l\nd.vider()\nd.clear()\ndist(d, d.longueur())\ndist {\"x\": 1}.contient()\nquet e <- {\"\": 5}\ndist(e.contient(), e.obtenir(), e.retirer(), e)\n",
        "[\"a\", \"b\", \"c\"] [\"a\", \"b\", \"c\"] [1, 2, 3] [1, 2, 3] [[\"a\", 1], [\"b\", 2], [\"c\", 3]] [[\"a\", 1], [\"b\", 2], [\"c\", 3]]\nvrai faux vrai 3 3\n1 nul 0 2\n2 nul {a: 1, c: 3}\n{a: 10, c: 3, b: 20, vide: nul}\n{a: 10, c: 30, b: 20, vide: nul, d: 4, e: 5}\n10 copie vrai\n{l: [1, 2]}\n{} 0\nfaux\nvrai 5 5 {}\n");
}

/// `clefs` et `a_clef`, noms principaux, et leurs anciens noms `cles` et
/// `a_cle` : les mêmes méthodes, avec la runtime.
#[test]
fn dictionnaires_clefs_et_cles() {
    identique("dict_clefs",
        "quet d <- {\"b\": 2, \"a\": 1, 3: nul}\ndist(d.clefs(), d.cles(), d.keys(), d.clefs() = d.cles())\n\
         dist(d.a_clef(\"a\"), d.a_cle(\"a\"), d.a_clef(3), d.a_cle(\"z\"), d.a_clef(\"z\"))\n\
         quet l: liste[texte] <- d.clefs()\nl.ajouter(\"c\")\nquet m: liste[texte] <- d.cles()\nm.ajouter(\"c\")\n\
         dist(l = m, l, d)\npor cadhuna k in d.clefs():\n    d.retirer(k)\nci fine\ndist(d, d.clefs())\n",
        "[\"b\", \"a\", \"3\"] [\"b\", \"a\", \"3\"] [\"b\", \"a\", \"3\"] vrai\nvrai vrai vrai faux faux\n\
         vrai [\"b\", \"a\", \"3\", \"c\"] {b: 2, a: 1, 3: nul}\n{} []\n");
}

/// Les fonctions en « clef » ont les mêmes limites que leurs anciens noms :
/// refusées avec le nom écrit, et une fonction du programme passe avant.
#[test]
fn fonctions_clef_a_la_compilation() {
    for nom in ["config_clefs", "config_cles", "generer_clef_aes", "generer_cle_aes", "clef_depuis_mdp", "cle_depuis_mdp",
                "rsa_generer_clefs", "rsa_generer_cles", "chiffrer_aes", "dechiffrer_aes", "dechiffrer_aes_ancien",
                "base64_vers_octets"] {
        refuse(&format!("predefinie_{nom}"), &format!("dist {nom}(\"a\")\n"), &format!("la fonction prédéfinie « {nom} »"));
    }
    identique("fonction_clef_du_programme",
        "savir config_clefs(x):\n    rendre x + 1\nci fine\nquet clefs <- [1]\nquet clef <- 2\ndist(config_clefs(1), clefs, clef)\n",
        "2 [1] 2\n");
}

#[test]
fn dictionnaires_parcours() {
    // Parcours (clés ; paires avec deux variables), compréhensions de dictionnaire.
    identique("dict_parcours",
        "quet d <- {\"un\": 1, \"deux\": 2, \"trois\": 3}\npor cadhuna k in d:\n    dist(k, d[k])\nci fine\npor cadhuna k, v in d:\n    dist(k, v)\nci fine\npor cadhuna a, b in [{\"x\": 1, \"y\": 2}, {\"z\": 0}]:\n    dist(a, b)\nci fine\nquet modifie <- {\"a\": 1}\npor cadhuna k in modifie:\n    modifie[\"b\"] <- 2\n    dist k\nci fine\ndist modifie\ndist [k + \"!\" por cadhuna k in d]\nquet vide <- {}\npor cadhuna k in vide:\n    dist \"jamais\"\nci fine\n",
        "un 1\ndeux 2\ntrois 3\nun 1\ndeux 2\ntrois 3\nx y\nz nul\na\n{a: 1, b: 2}\n[\"un!\", \"deux!\", \"trois!\"]\n");
    identique("dict_comprehensions",
        "dist {x: x * x por cadhuna x in [1, 2, 3]}\ndist {c: 1 por cadhuna c in \"abca\"}\ndist {x: x por cadhuna x in [1, 2, 3, 4] si x % 2 = 0}\ndist {k: 1 por cadhuna k in []}\nquet d <- {\"a\": 1, \"b\": 2}\ndist {k: d[k] * 10 por cadhuna k in d}\ndist {[x]: x por cadhuna x in [1]}\nquet x <- \"dehors\"\ndist({x: 0 por cadhuna x in [1]}, x)\n",
        "{1: 1, 2: 4, 3: 9}\n{a: 1, b: 1, c: 1}\n{2: 2, 4: 4}\n{}\n{a: 10, b: 20}\n{[1]: 1}\n{1: 0} dehors\n");
    identique("dict_ordre_evaluation",
        "savir suivre(n, v):\n    dist \"eval {n}\"\n    rendre v\nci fine\ndist {suivre(\"k1\", \"a\"): suivre(\"v1\", 1), suivre(\"k2\", \"b\"): suivre(\"v2\", 2)}\ndist {suivre(\"k\", x): suivre(\"v\", x) por cadhuna x in suivre(\"l\", [1, 2]) si suivre(\"c\", x > 1)}\nquet l <- [1]\nsavir ajoute(l):\n    l.ajouter(2)\n    rendre l\nci fine\ndist {l: ajoute(l)}\ndist {x: ajoute(x) por cadhuna x in [[0]]}\nquet d <- {}\nsuivre(\"objet\", d)[suivre(\"cle\", \"k\")] <- suivre(\"valeur\", 1)\ndist d\n",
        "eval k1\neval v1\neval k2\neval v2\n{a: 1, b: 2}\neval l\neval c\neval c\neval k\neval v\n{2: 2}\n{[1]: [1, 2]}\n{[0]: [0, 2]}\neval valeur\neval cle\neval objet\n{k: 1}\n");
    identique("dict_fonctions",
        "savir compter(t):\n    quet c <- {}\n    por cadhuna x in t:\n        si x in c:\n            c[x] <- c[x] + 1\n        altresi:\n            c[x] <- 1\n        ci fine\n    ci fine\n    rendre c\nci fine\ndist compter(\"abracadabra\")\ndist compter([1, 2, 1, \"1\"])\nsavir inverser(d: dict) rend dict:\n    rendre {d[k]: k por cadhuna k in d}\nci fine\ndist inverser({\"a\": 1, \"b\": 2})\nsavir fusion(a, b):\n    quet r <- a.copier()\n    r.mettre_a_jour(b)\n    rendre r\nci fine\ndist fusion({\"x\": 1}, {\"y\": 2, \"x\": 3})\nquet g <- {\"n\": 0}\nsavir incr():\n    g[\"n\"] <- g[\"n\"] + 1\n    rendre g\nci fine\ndist(incr(), incr(), g)\n",
        "{a: 5, b: 2, r: 2, c: 1, d: 1}\n{1: 3, 2: 1}\n{1: \"a\", 2: \"b\"}\n{x: 3, y: 2}\n{n: 2} {n: 2} {n: 2}\n");
}

// ─── Fonctions prédéfinies ────────────────────────────────────────────────

#[test]
fn predefinies_types_et_conversions() {
    // Fonctions prédéfinies : types, texte, longueur, est_*, entier, reel (règles de
    // l'interpréteur, y compris celles des fonctions mathématiques : entier d'un
    // entier sans limite, reel avec un entier sans limite).
    identique("predef_types",
        "dist(type(1), type(2.5), type(2 ** 70), type(\"a\"), type([1]), type({}), type(nul), type(vrai), type())\ndist(type_de(1), type(type(1)))\ndist(texte(1), texte(2.50), texte([1, \"a\"]), texte({\"a\": [nul]}), texte(), texte(nul), texte(vrai), str(3), en_chaine(1e20), chaine(-0.0))\ndist(longueur(\"héllo\"), len([1, 2]), longueur({\"a\": 1}), longueur(\"\"), longueur([]), longueur(texte(12345)))\ndist(est_neant(nul), est_neant(), est_noient(0), est_null(\"\"), est_entier(1), est_entier(2 ** 80), est_entier(1.0), est_entier(\"1\"), est_entier())\ndist(est_reel(1.0), est_reel(1), est_chaine(\"a\"), est_texte(1), est_liste([]), est_liste(\"a\"), est_dict({}), est_dict([]), est_bool(faux), est_bool(0))\ndist(est_nombre(1), est_nombre(2 ** 70), est_nombre(1.5), est_nombre(\"1\"), est_nombre(vrai), est_nombre(nul), est_nombre())\n",
        "entier reel entier texte liste dict noient bool noient\nentier texte\n1 2.5 [1, \"a\"] {a: [nul]} nul nul vrai 3 100000000000000000000.0 -0.0\n5 2 1 0 0 5\nvrai vrai faux faux vrai vrai faux faux faux\nvrai faux vrai faux vrai faux vrai faux vrai faux\nvrai vrai vrai faux faux faux faux\n");
    identique("predef_conversions",
        "dist(entier(3.9), entier(-3.9), entier(\"42\"), entier(\" 7 \"), entier(\"3.7\"), entier(\"1e3\"), entier(vrai), entier(faux))\ndist(entier(2 ** 70), entier(\"123456789012345678901234567890\"), entier(\"1_000\"), entier(\"+5\"), entier(\"-0\"), entier(\" -12_3 \"), entier(-2.0 ** 70))\ndist(int(1), en_nombre(\"12\"), entier(1e30), entier(\"inf\"), entier(\"nan\"))\ndist(reel(3), reel(\"2.5\"), reel(\" 1e2 \"), reel(faux), reel(2.5), float(\"inf\"), reel(\"-inf\"), reel(\"nan\"))\ndist(reel(2 ** 70), reel(1, 2 ** 70), reel(nul, 2 ** 70), reel(\"3\", [2 ** 70]), reel(vrai, 2 ** 70), float(2 ** 70))\nquet x <- entier(\"12\") + 1\nquet y <- reel(\"0.5\") * 2\ndist(x, y, type(x), type(y))\n",
        "3 -3 42 7 3 1000 1 0\n1180591620717411303424 123456789012345678901234567890 1000 5 0 -123 -9223372036854775808\n1 12 9223372036854775807 9223372036854775807 0\n3.0 2.5 100.0 0.0 2.5 ∞ -∞ NaN\n1180591620717411303424.0 1.0 NaN 3.0 1.0 1180591620717411303424.0\n13 1.0 entier reel\n");
}

#[test]
fn predefinies_types_et_conversions_erreurs() {
    erreur("predef_entier_texte",
        "dist 0\ndist entier(\"abc\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — entier(): impossible de convertir 'abc'.");
    erreur("predef_entier_liste",
        "dist 0\ndist entier([1])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — entier(): conversion impossible.");
    erreur("predef_entier_vide",
        "dist 0\ndist entier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — entier(): conversion impossible.");
    erreur("predef_entier_nul",
        "dist 0\ndist int(nul)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — entier(): conversion impossible.");
    erreur("predef_entier_vide_texte",
        "dist 0\ndist entier(\"\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — entier(): impossible de convertir ''.");
    erreur("predef_reel_texte",
        "dist 0\ndist reel(\"x\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — reel(): impossible de convertir 'x'.");
    erreur("predef_reel_liste",
        "dist 0\ndist reel([1])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — reel(): conversion impossible.");
    erreur("predef_reel_vide",
        "dist 0\ndist float()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — reel(): conversion impossible.");
    erreur("predef_reel_grand_liste",
        "dist 0\ndist reel([2 ** 70])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — reel : Nombre attendu, reçu liste.");
    erreur("predef_float_grand_liste",
        "dist 0\ndist float([2 ** 70])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — float : Nombre attendu, reçu liste.");
    erreur("predef_reel_grand_texte",
        "dist 0\ndist reel(\"a\", 2 ** 70)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — reel : Nombre attendu, reçu texte.");
    erreur("predef_reel_grand_dict",
        "dist 0\ndist reel({}, 2 ** 70)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — reel : Nombre attendu, reçu dict.");
    erreur("predef_longueur_entier",
        "dist 0\ndist longueur(5)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — longueur(): 'entier' n'a pas de longueur.");
    erreur("predef_longueur_vide",
        "dist 0\ndist longueur()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — longueur(): argument requis.");
    erreur("predef_len_nul",
        "dist 0\ndist len(nul)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — longueur(): 'noient' n'a pas de longueur.");
}

#[test]
fn predefinies_abs() {
    // abs (exacte, terme à terme sur une liste, `|x|`) et ses erreurs (préfixées du nom
    // appelé, comme les fonctions mathématiques de l'interpréteur).
    identique("predef_abs",
        "dist(abs(-3), abs(3), abs(-2.5), abs(-(2 ** 70)), abs(-9223372036854775807 - 1), abs(vrai), abs(faux))\ndist(abs(\"-4\"), abs(\" 2.5\"), abs([-1, [-2.5, -3]]), absolu(-1), |-7|, |2 - 5.5|, abs(-0.0), abs([]), abs(\"inf\"))\nquet n <- -5\ndist(|n| + 1, abs(n) * 2)\n",
        "3 3 2.5 1180591620717411303424 9223372036854775808 1 0\n4.0 2.5 [1, [2.5, 3]] 1 7 3.5 0.0 [] ∞\n6 10\n");
    erreur("predef_abs_nul",
        "dist 0\ndist abs(nul)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — abs() : nombre attendu, reçu noient.");
    erreur("predef_absolu_nul",
        "dist 0\ndist absolu(nul)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — absolu : abs() : nombre attendu, reçu noient.");
    erreur("predef_abs_vide",
        "dist 0\ndist abs()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — abs : argument 1 manquant (x).");
    erreur("predef_absolu_vide",
        "dist 0\ndist absolu()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — absolu : argument 1 manquant (x).");
    erreur("predef_abs_texte",
        "dist 0\ndist abs(\"x\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — abs() : nombre attendu, reçu texte.");
    erreur("predef_abs_liste_texte",
        "dist 0\ndist abs([1, \"a\"])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — abs() : nombre attendu, reçu texte.");
    erreur("predef_abs_dict",
        "dist 0\ndist |{}|\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — abs() : nombre attendu, reçu dict.");
}

#[test]
fn predefinies_collections() {
    // min, max, somme, trier, inverser.
    identique("predef_min_max_somme",
        "dist(min([3, 1, 2]), max([3, 1, 2]), min(3, 1, 2), max(3, 1, 2), min(5), max(\"abc\"), min([\"b\", \"a\"]), minimum(1, 2.5), maximum([1, 2 ** 70]))\ndist(min([1, \"a\"]), max([1, \"a\"]), min([\"a\", 1]), max([[1], [0, 5]]), min([nul, 1]), max(1, 1.0), min(1.0, 1), max([[1]], [2]))\ndist(somme([1, 2, 3]), somme(1, 2.5), somme([]), somme(), somme([2 ** 62, 2 ** 62]), somme([\"a\", \"b\"]), somme([1], 5), somme(\"x\", 1))\nquet l <- [4, 8]\nquet m <- min(l)\ndist(m, max(l) - m, somme(l) / longueur(l))\n",
        "1 3 1 3 5 abc a 1 1180591620717411303424\na a 1 [1] 1 1.0 1 [2]\n6 3.5 0 0 9223372036854775808 0ab 1 0x1\n4 4 6.0\n");
    erreur("predef_min_vide",
        "dist 0\ndist min([])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — min(): séquence vide.");
    erreur("predef_minimum_vide",
        "dist 0\ndist minimum()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — min(): séquence vide.");
    erreur("predef_max_vide",
        "dist 0\ndist max([])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — max(): séquence vide.");
    erreur("predef_somme_liste",
        "dist 0\ndist somme([1, [2]])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre entier et liste");
    erreur("predef_somme_dict",
        "dist 0\ndist somme({\"a\": 1}, 2)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre entier et dict");
    erreur("predef_somme_bool",
        "dist 0\ndist somme([vrai, vrai])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Opération '+' invalide entre entier et bool");
    identique("predef_trier_inverser",
        "dist(trier([3, 1, 2]), trier([\"b\", \"a\"]), sort([2.5, 1, -3]), trier([]), trier([[2], [1, 5]]), trier([2 ** 70, -1, 0.5]))\nquet l <- [3, 1]\nquet t <- trier(l)\nt.ajouter(0)\ndist(l, t)\ndist(inverser([1, 2, 3]), inverser(\"abc\"), reverse(\"é a\"), inverser([]), inverser(\"\"))\nquet i <- inverser(l)\ni[1] <- 9\ndist(l, i)\n",
        "[1, 2, 3] [\"a\", \"b\"] [-3, 1, 2.5] [] [[1, 5], [2]] [-1, 0.5, 1180591620717411303424]\n[3, 1] [1, 3, 0]\n[3, 2, 1] cba a é [] \n[3, 1] [9, 3]\n");
    erreur("predef_trier_incomparables",
        "dist 0\ndist trier([1, \"a\"])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Comparaison '<' invalide entre texte et entier");
    erreur("predef_trier_texte",
        "dist 0\ndist trier(\"abc\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — trier(): liste requise.");
    erreur("predef_trier_vide",
        "dist 0\ndist trier()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — trier(): argument requis.");
    erreur("predef_inverser_entier",
        "dist 0\ndist inverser(5)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — inverser(): liste ou texte requis.");
    erreur("predef_inverser_vide",
        "dist 0\ndist reverse()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — inverser(): argument requis.");
}

#[test]
fn predefinies_textes() {
    // joindre, diviser, majuscules, minuscules, remplacer, est_lettres et les autres
    // prédicats de texte (calculs de fari-commun, partagés avec l'interpréteur).
    identique("predef_textes",
        "dist(joindre([\"a\", 1, [2]], \"-\"), joindre([]), joindre([\"x\", \"y\"]), joindre([1, 2], 0), joindre([\"a\", \"b\"], nul))\ndist(diviser(\"a b  c\"), diviser(\"a,b,c\", \",\"), diviser(\"abc\", \"\"), diviser(\"a b c\", nul, 1), split(\"a-b-c\", \"-\", 1), diviser(\"abc\", \"\", 2))\ndist(diviser(12345, 3), diviser_motif(\"x;y\", \";\"), diviser(\"  \"), diviser(\"a b c\", nul, 0), diviser(\"a,b\", \",\", -1), diviser(\"a b\", \" \", \"1\"))\ndist(majuscules(\"héllo\"), minuscules(\"ÉTÉ\"), majuscule(12), minuscule([1, \"A\"]), majuscules(\"ß\"), minuscules(nul))\ndist(remplacer(\"aaa\", \"a\", \"b\"), remplacer(\"aaa\", \"a\", \"b\", 2), remplacer(\"ab\", \"\", \"-\"), remplacer(\"ab\", \"\", \"-\", 1), remplacer(123, 2, 9))\ndist(remplacer_motif(\"x\", \"x\", \"y\"), remplacer(\"aaa\", \"a\", \"b\", nul), remplacer(\"aaa\", \"a\", \"b\", -1), remplacer(\"aaa\", \"a\", \"b\", \"1\"))\ndist(est_lettres(\"abc\"), est_lettres(\"ab1\"), est_chiffres(\"123\"), est_chiffres(\"\"), est_alphanumerique(\"a1\"), est_espaces(\" \"), est_majuscules(\"AB1\"))\ndist(est_minuscules(\"ab\"), est_minuscules(\"1\"), est_ascii(\"é\"), est_ascii(\"\"), est_lettres(5), est_chiffres(12), est_majuscules(\"É\"))\n",
        "a-1-[2]  xy 102 anulb\n[\"a\", \"b\", \"c\"] [\"a\", \"b\", \"c\"] [\"a\", \"b\", \"c\"] [\"a\", \"b c\"] [\"a\", \"b-c\"] [\"a\", \"b\", \"c\"]\n[\"12\", \"45\"] [\"x\", \"y\"] [] [\"a b c\"] [\"a,b\"] [\"a\", \"b\"]\nHÉLLO été 12 [1, \"a\"] SS nul\nbbb bba -a-b- -ab 193\ny bbb aaa baa\nvrai faux vrai faux vrai vrai vrai\nvrai faux faux vrai faux vrai vrai\n");
    erreur("predef_joindre_texte",
        "dist 0\ndist joindre(\"abc\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — joindre(): liste requise.");
    erreur("predef_diviser_vide",
        "dist 0\ndist diviser()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — diviser(): argument texte requis.");
    erreur("predef_majuscule_vide",
        "dist 0\ndist majuscule()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — majuscules(): argument texte requis.");
    erreur("predef_minuscules_vide",
        "dist 0\ndist minuscules()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — minuscules(): argument texte requis.");
    erreur("predef_remplacer_deux",
        "dist 0\ndist remplacer(\"a\", \"b\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — remplacer(): argument texte requis.");
    erreur("predef_est_lettres_vide",
        "dist 0\ndist est_lettres()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_lettres(): argument texte requis.");
    erreur("predef_est_ascii_vide",
        "dist 0\ndist est_ascii()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_ascii(): argument texte requis.");
}

#[test]
fn predefinies_intervalle_et_nombres() {
    identique("predef_intervalle",
        "dist(intervalle(5), intervalle(2, 5), intervalle(0, 10, 3), intervalle(5, 0, -2), intervalle(0), intervalle(5, 2), portee(3))\ndist(intervalle(2.9), intervalle(vrai), intervalle(\"3\", 6), intervalle(1, 4, 1, 99), portee(\"4\"), intervalle(-3), intervalle(1, 2, 5))\nquet total <- 0\npor cadhuna i in intervalle(1, 101):\n    total <- total + i\nci fine\ndist total\ndist [x * x por cadhuna x in intervalle(4)]\n",
        "[0, 1, 2, 3, 4] [2, 3, 4] [0, 3, 6, 9] [5, 3, 1] [] [] [0, 1, 2]\n[0, 1] [0] [3, 4, 5] [1, 2, 3] [0, 1, 2, 3] [] [1]\n5050\n[0, 1, 4, 9]\n");
    erreur("predef_intervalle_pas_nul",
        "dist 0\ndist intervalle(1, 5, 0)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — intervalle(): pas ne peut pas être zéro.");
    erreur("predef_intervalle_vide",
        "dist 0\ndist intervalle()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — intervalle(): entier requis.");
    erreur("predef_intervalle_liste",
        "dist 0\ndist intervalle([1])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — intervalle(): entier requis.");
    erreur("predef_intervalle_nul",
        "dist 0\ndist intervalle(1, nul)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — intervalle(): entier requis.");
    erreur("predef_portee_grand",
        "dist 0\ndist portee(2 ** 70)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — intervalle(): entier requis.");
    erreur("predef_portee_texte",
        "dist 0\ndist portee(\"abc\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — intervalle(): entier requis.");
    identique("predef_nombres",
        "dist(est_pair(4), est_pair(-3), est_impair(-3), est_impair(2.5), est_pair(\"6\"), est_pair(vrai), est_impair(0))\ndist(est_positif(1), est_positif(0), est_negatif(-0.5), est_negatif(\"-2\"), est_positif(vrai), est_positif(2 ** 70), est_negatif(-(2 ** 70)))\ndist(est_mersenne(7), est_mersenne(8), est_mersenne(0), est_mersenne(1), est_mersenne(-1), est_mersenne(2 ** 40 - 1))\ndist(est_annee_bissextile(2024), est_annee_bissextile(1900), est_annee_bissextile(2000), est_annee_bissextile(-4), est_annee_bissextile(\"2023\"))\n",
        "vrai faux vrai faux vrai faux faux\nvrai faux vrai vrai vrai vrai vrai\nvrai faux faux vrai faux vrai\nvrai faux vrai vrai faux\n");
    erreur("predef_est_pair_grand",
        "dist 0\ndist est_pair(2 ** 70)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_pair(): entier requis.");
    erreur("predef_est_pair_texte",
        "dist 0\ndist est_pair(\"x\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_pair(): entier requis.");
    erreur("predef_est_impair_vide",
        "dist 0\ndist est_impair()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_impair(): entier requis.");
    erreur("predef_est_positif_texte",
        "dist 0\ndist est_positif(\"x\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_positif(): argument numérique requis.");
    erreur("predef_est_negatif_liste",
        "dist 0\ndist est_negatif([1])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_negatif(): argument numérique requis.");
    erreur("predef_est_mersenne_nul",
        "dist 0\ndist est_mersenne(nul)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_mersenne(): entier requis.");
    erreur("predef_bissextile_vide",
        "dist 0\ndist est_annee_bissextile()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — est_annee_bissextile(): entier requis.");
}

#[test]
fn predefinies_copie_et_programmes() {
    identique("predef_copie_profonde",
        "quet a <- [1, [2, {\"k\": [3]}]]\nquet b <- copie_profonde(a)\nb[2][2][\"k\"].ajouter(4)\ndist(a, b, a == copie_profonde(a), copie_profonde(5), copie_profonde(), clone_profond(\"x\"))\nquet p <- [0]\nquet q <- [p, p]\nquet r <- copie_profonde(q)\nr[1].ajouter(1)\ndist(q, r)\nquet d <- {\"l\": [1], \"m\": {\"n\": [2]}}\nquet c <- copie_profonde(d)\nc[\"m\"][\"n\"][1] <- 9\ndist(d, c)\n",
        "[1, [2, {k: [3]}]] [1, [2, {k: [3, 4]}]] vrai 5 nul x\n[[0], [0]] [[0, 1], [0]]\n{l: [1], m: {n: [2]}} {l: [1], m: {n: [9]}}\n");
    identique("predef_programmes",
        "savir mots_frequents(t):\n    quet c <- {}\n    por cadhuna m in diviser(minuscules(t)):\n        m <- remplacer(remplacer(m, \",\", \"\"), \".\", \"\")\n        si m in c:\n            c[m] <- c[m] + 1\n        altresi:\n            c[m] <- 1\n        ci fine\n    ci fine\n    rendre c\nci fine\nquet f <- mots_frequents(\"Le chat, le chien. Le CHAT dort.\")\ndist f\nquet cles <- trier(f.cles())\ndist joindre(cles, \", \")\ndist [majuscules(k) + \"=\" + texte(f[k]) por cadhuna k in cles si f[k] > 1]\nsavir moyenne(l):\n    si longueur(l) = 0:\n        rendre nul\n    ci fine\n    rendre somme(l) / longueur(l)\nci fine\ndist(moyenne([1, 2, 3, 4]), moyenne([]), moyenne(intervalle(1, 11)))\nsavir premiers(n):\n    rendre [x por cadhuna x in intervalle(2, n) si est_premier_simple(x)]\nci fine\nsavir est_premier_simple(x):\n    por cadhuna d in intervalle(2, x):\n        si d * d > x:\n            rendre vrai\n        ci fine\n        si x % d = 0:\n            rendre faux\n        ci fine\n    ci fine\n    rendre vrai\nci fine\ndist premiers(40)\ndist(max(premiers(100)), min(premiers(100)), longueur(premiers(100)))\n",
        "{le: 3, chat: 2, chien: 1, dort: 1}\nchat, chien, dort, le\n[\"CHAT=2\", \"LE=3\"]\n2.5 nul 5.5\n[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37]\n97 2 25\n");
    identique("predef_redefinie",
        "savir longueur(x):\n    rendre \"ma longueur\"\nci fine\ndist(longueur([1, 2]), len([1, 2]))\n",
        "ma longueur 2\n");
}

#[test]
fn predefinies_inconnues() {
    // Fonction ni du programme ni prédéfinie : l'erreur de l'interpréteur (avec sa
    // suggestion), seulement si l'appel s'exécute, après ses arguments.
    erreur("predef_inconnue",
        "dist 0\ndist longeur(\"abc\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Fonction 'longeur' inconnue.\n  ↳ Vouliez-vous dire « longueur » ?");
    erreur("predef_inconnue_sans_suggestion",
        "dist 0\ndist zzqqxx(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Fonction 'zzqqxx' inconnue.");
    erreur("predef_inconnue_fonction_du_programme",
        "dist 0\nsavir calculer(x):\n    rendre x\nci fine\ndist calculr(2)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — Fonction 'calculr' inconnue.\n  ↳ Vouliez-vous dire « calculer » ?");
    erreur("predef_inconnue_args_evalues",
        "dist 0\nsavir f():\n    dist \"évalué\"\n    rendre 1\nci fine\ndist inconnue_xyz(f())\n",
        "0\névalué\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 6 — Fonction 'inconnue_xyz' inconnue.");
    identique("predef_inconnue_non_executee",
        "si faux:\n    dist fonction_qui_nexiste_pas(1)\nci fine\ndist \"fin\"\n",
        "fin\n");
}

#[test]
fn variable_appelee() {
    // Une variable appelée comme une fonction : l'erreur cite le type de sa
    // valeur (dans une fonction aussi, et pour une variable typée).
    erreur("variable_appelee",
        "quet f <- 5\ndist 0\ndist f(1)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'entier' n'est pas appelable.");
    erreur("variable_appelee_fonction",
        "savir g(s):\n    rendre s(2)\nci fine\ndist 0\ndist g([1])\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'liste' n'est pas appelable.");
    erreur("variable_appelee_typee",
        "quet n: reel <- 2.5\ndist n(1)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'reel' n'est pas appelable.");
    // Une prédéfinie de même nom l'emporte sur la variable.
    identique("variable_masque_predefinie", "quet longueur <- 5\ndist longueur([1, 2])\n", "2\n");
    // Liée ailleurs : l'interpréteur la trouverait ou non selon l'exécution.
    refuse("variable_appelee_ailleurs",
        "savir g():\n    rendre h(1)\nci fine\nsavir k():\n    quet h <- 3\n    rendre g()\nci fine\ndist k()\n",
        "« h » est appelée comme une fonction");
}

#[test]
fn predefinies_entree() {
    // entree / saisir : invite, lignes lues (fin de ligne Windows comprise), fin de
    // l'entrée.
    identique_avec_entree("predef_entree",
        "quet nom <- entree(\"Nom ? \")\nquet age <- entier(saisir())\ndist(\"Bonjour\", nom, age + 1)\nquet l <- entree()\ndist(longueur(l), l)\ndist(entree(\"fin ? \"), longueur(entree()))\n",
        "Ada\n36\n  avec espaces  \r\nderniere",
        "Nom ? Bonjour Ada 37\n16   avec espaces  \nfin ? derniere 0\n");
    identique("predef_entree_fin",
        "quet l <- entree(\"? \")\ndist(longueur(l), type(l), saisir() = \"\")\n",
        "? 0 texte vrai\n");
}

#[test]
fn predefinies_fichiers() {
    // lire / ecrire, encodages compris (calculs de fari-commun).
    identique("predef_fichiers",
        "ecrire(\"f.txt\", \"ligne 1\\nligne 2 é\")\ndist lire(\"f.txt\")\ndist longueur(diviser(lire_fichier(\"f.txt\"), \"\\n\"))\necrire(\"n.txt\", 42)\ndist(lire(\"n.txt\") + \"!\", entier(lire(\"n.txt\")) + 1)\necrire(\"v.txt\")\ndist(longueur(lire(\"v.txt\")))\necrire(\"l1.txt\", \"été €\", \"latin-1\") si faux autrement nul\necrire(\"w.txt\", \"œuvre €\", \"windows-1252\")\ndist(lire(\"w.txt\", \"cp1252\"), longueur(lire(\"w.txt\", \"latin-1\")))\necrire(\"u.txt\", \"é\", \"utf-16\")\ndist(lire(\"u.txt\", \"utf-16\"), lire(\"u.txt\", \"UTF_16\"))\necrire(\"u8.txt\", \"x\", nul)\ndist lire(\"u8.txt\", nul)\n",
        "ligne 1\nligne 2 é\n2\n42! 43\n0\nœuvre € 7\né é\nx\n");
    erreur("predef_ecrire_latin1",
        "dist 0\necrire(\"l.txt\", \"prix : 5 €\", \"latin-1\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — ecrire : « € » (U+20AC) n'existe pas en latin-1.\n  ↳ Vouliez-vous dire « \"utf-8\" sait écrire tous les caractères. » ?");
    erreur("predef_lire_pas_utf8",
        "dist 0\necrire(\"w.txt\", \"été\", \"windows-1252\")\ndist lire(\"w.txt\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — lire 'w.txt' : le fichier n'est pas en UTF-8 (octet 1 invalide).\n  ↳ Vouliez-vous dire « lire(chemin, \"windows-1252\") ou lire(chemin, \"latin-1\") pour un fichier écrit sous Windows ou en latin-1, ou octets_vers_texte(lire_octets(chemin)) pour remplacer les octets invalides par « � ». » ?");
    erreur("predef_lire_pas_utf16",
        "dist 0\necrire(\"w.txt\", \"abc\")\ndist lire(\"w.txt\", \"utf-16\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — lire 'w.txt' : le fichier n'est pas en UTF-16 (octet 3 invalide).");
    erreur("predef_lire_encodage_inconnu",
        "dist 0\ndist lire(\"x.txt\", \"ebcdic\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — lire : encodage « ebcdic » inconnu (\"utf-8\", \"latin-1\", \"windows-1252\", \"utf-16\", \"utf-16le\" ou \"utf-16be\").");
    erreur("predef_ecrire_encodage_entier",
        "dist 0\necrire(\"x.txt\", \"a\", 5)\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — ecrire : l'encodage est un texte (\"utf-8\", \"latin-1\", \"windows-1252\", \"utf-16\", \"utf-16le\" ou \"utf-16be\"), pas entier.");
    erreur("predef_lire_vide",
        "dist 0\ndist lire()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — lire(): argument texte requis.");
    erreur("predef_ecrire_vide",
        "dist 0\necrire()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — ecrire(): argument texte requis.");
}

#[test]
fn predefinies_erreurs_du_systeme() {
    // Fichier absent, dossier absent : le message du système (« No such file
    // or directory (os error 2) ») est le même dans les deux modes, mais
    // dépend du système : pas exporté, et pas comparé sous Windows (Wine ne
    // le dit pas comme Linux, ni comme Windows).
    for (nom, source, debut) in [
        ("lire_absent", "dist 1\ndist lire(\"absent.txt\")\n", "✦ Sagrament rompu — [prog.fari] Ligne 2 — lire 'absent.txt': "),
        ("ecrire_dossier_absent", "ecrire(\"absent/f.txt\", \"x\")\n", "✦ Sagrament rompu — [prog.fari] Ligne 1 — ecrire 'absent/f.txt': "),
    ] {
        let d = dossier(nom);
        std::fs::write(d.join("prog.fari"), source).unwrap();
        let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
        assert!(interprete.erreurs.starts_with(debut) && interprete.code == Some(1), "[{nom}] {interprete:?}");
        assert!(compiler(&d).status.success(), "[{nom}]");
        if !lancable() || cible().starts_with("windows") {
            continue;
        }
        let natif = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(natif, interprete, "[{nom}]");
    }
}

#[test]
fn predefinies_pas_encore_compilees() {
    // Compilé, mais refusé à l'exécution par un message clair, avec la
    // ligne : intervalle musical ou ensemble de nombres (les règles de
    // l'interpréteur pour ces arguments ne sont pas encore dans la runtime).
    for (nom, source) in [
        ("intervalle_musical", "dist 1\ndist intervalle(\"3M\")\n"),
        ("intervalle_notes", "dist 1\ndist intervalle(\"do4\", \"sol4\")\n"),
        ("intervalle_infini", "dist 1\ndist intervalle(0, reel(\"inf\"))\n"),
        ("intervalle_grand", "dist 1\ndist intervalle(0, 2 ** 70)\n"),
        ("intervalle_borne_texte", "dist 1\ndist intervalle(0, 1, \"[]\")\n"),
    ] {
        let d = dossier(nom);
        std::fs::write(d.join("prog.fari"), source).unwrap();
        let i = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
        assert_eq!(i.code, Some(0), "[{nom}] l'interpréteur l'exécute : {}", i.erreurs);
        assert!(compiler(&d).status.success(), "[{nom}]");
        if !lancable() {
            continue;
        }
        let n = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(n.sortie, "1\n", "[{nom}]");
        assert_eq!(n.erreurs.trim_end(), "✦ Sagrament rompu — [prog.fari] Ligne 2 — la fonction « intervalle » avec des textes, ∞ ou des entiers sans limite : pas encore prise en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).", "[{nom}]");
        assert_eq!(n.code, Some(1), "[{nom}]");
    }
}

// ─── Méthodes des textes ──────────────────────────────────────────────────

#[test]
fn methodes_de_texte() {
    // Méthodes propres au texte (calculs de fari-commun, partagés avec l'interpréteur).
    identique("mt_casse_espaces",
        "quet t <- \"  Été à Paris  \"\ndist(t.majuscule(), t.upper(), t.minuscule(), t.lower(), \"ßa\".majuscule())\ndist(\"élan\".capitaliser(), \"\".capitalize(), \"ǆx\".capitaliser(), \"1a\".capitaliser())\ndist(\"[\" + t.supprimer_espaces() + \"]\", \"[\" + t.strip() + \"]\", \"[\" + t.trim() + \"]\")\ndist(\"[\" + t.supprimer_espaces_debut() + \"]\", \"[\" + t.lstrip() + \"]\", \"[\" + t.supprimer_espaces_fin() + \"]\", \"[\" + t.rstrip() + \"]\")\ndist(t.longueur(), t.len(), \"\".longueur(), \"😀é\".longueur())\n",
        "  ÉTÉ À PARIS     ÉTÉ À PARIS     été à paris     été à paris   SSA\nÉlan  Ǆx 1a\n[Été à Paris] [Été à Paris] [Été à Paris]\n[Été à Paris  ] [Été à Paris  ] [  Été à Paris] [  Été à Paris]\n15 15 0 2\n");
    identique("mt_recherche",
        "quet t <- \"abracadabra\"\ndist(t.commence_par(\"abr\"), t.starts_with(\"b\"), t.finit_par(\"bra\"), t.ends_with(\"\"), t.commence_par())\ndist(t.contient(\"cad\"), t.contains(\"z\"), \"a1\".contient(1), t.contient())\ndist(t.trouver(\"c\"), t.find(\"z\"), t.index(\"bra\"), \"éé x\".trouver(\"x\"), t.trouver(\"\"))\ndist(t.compter(\"a\"), t.count(\"bra\"), t.compter(\"\"), \"aaa\".compter(\"aa\"))\n",
        "vrai faux vrai vrai vrai\nvrai faux vrai vrai\n5 -1 2 4 1\n5 2 12 1\n");
    identique("mt_transformations",
        "dist(\"ab\".repeter(3), \"ab\".repeat(0), \"ab\".repeter(-2), \"ab\".repeter(), \"x\".repeter(\"2\"), \"x\".repeter(2.7))\ndist(\"7\".rembourrer(3, \"0\"), \"7\".pad_left(3), \"7\".zfill(3, \"0\"), \"1234\".rembourrer(2, \"0\"), \"é\".rembourrer(4, \"xy\"), \"a\".rembourrer(), \"a\".rembourrer(3, \"\"))\ndist(\"bonjour\".sous_chaine(2, 4), \"bonjour\".substring(4), \"bonjour\".slice(), \"bonjour\".sous_chaine(6, 2), \"bonjour\".sous_chaine(0, 100), \"bonjour\".sous_chaine(-5, 3))\ndist(\"éàü\".sous_chaine(2, 3), \"bonjour\".sous_chaine(3, -1), \"bonjour\".sous_chaine(\"2\", \"3\"))\ndist(\"12\".est_numerique(), \" -3.5 \".is_numeric(), \"1e3\".est_numerique(), \"inf\".est_numerique(), \"NaN\".est_numerique(), \"\".est_numerique(), \"1 2\".est_numerique())\ndist(\"\".est_vide(), \"  \".is_empty(), \"a\".est_vide(), \"abc\".inverser(), \"é😀a\".reverse())\n",
        "ababab   ab xx xx\n007   7 007 1234 xxxé a   a\nonj jour bonjour  bonjour bon\nàü njour on\nvrai vrai vrai faux faux faux faux\nvrai vrai faux cba a😀é\n");
}

#[test]
fn methodes_de_texte_fonctions() {
    // Méthodes qui sont des fonctions prédéfinies (`t.diviser(sep)` = `diviser(t, sep)`), et
    // méthodes enchaînées.
    identique("mt_fonctions",
        "quet t <- \"Le Chat, le chien\"\ndist(t.majuscules(), t.minuscules(), t.remplacer(\"le\", \"un\"), t.replace(\"e\", \"E\", 2), t.remplacer(\"\", \"-\", 3))\ndist(t.diviser(), t.split(\", \"), t.diviser(\", \", 0), t.diviser(\"\", 3), \"a b c\".diviser(nul, 1))\ndist(\"abc\".est_lettres(), \"123\".est_chiffres(), \"a1\".est_alphanumerique(), \" \".est_espaces(), \"AB\".est_majuscules(), \"ab\".est_minuscules(), \"é\".est_ascii())\nquet mots <- [m.majuscule() por cadhuna m in t.minuscule().remplacer(\",\", \"\").diviser()]\ndist mots\nquet c <- 0\npor cadhuna m in \"un deux trois\".split():\n    c <- c + m.longueur()\nci fine\ndist c\n",
        "LE CHAT, LE CHIEN le chat, le chien Le Chat, un chien LE Chat, lE chien -L-e- Chat, le chien\n[\"Le\", \"Chat,\", \"le\", \"chien\"] [\"Le Chat\", \"le chien\"] [\"Le Chat, le chien\"] [\"L\", \"e\", \" \", \"Chat, le chien\"] [\"a\", \"b c\"]\nvrai vrai vrai vrai vrai vrai faux\n[\"LE\", \"CHAT\", \"LE\", \"CHIEN\"]\n11\n");
    identique("mt_chaine",
        "quet t <- \"  Bonjour Le Monde  \"\ndist t.supprimer_espaces().minuscule().remplacer(\" \", \"_\").majuscules()\ndist t.strip().diviser()[2].inverser().capitaliser()\nquet n <- \"42\".rembourrer(5, \"0\")\ndist(n, n.longueur(), entier(n) + 1, n.commence_par(\"000\"))\n",
        "BONJOUR_LE_MONDE\nEL\n00042 5 43 vrai\n");
}

#[test]
fn methodes_de_texte_erreurs() {
    // Méthode inconnue (avec la suggestion de l'interpréteur), argument manquant.
    erreur("mt_inconnue",
        "dist 0\ndist \"a\".majuscle()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Méthode 'majuscle' inconnue sur texte.\n  ↳ Vouliez-vous dire « majuscule » ?");
    erreur("mt_inconnue_sans",
        "dist 0\ndist \"a\".zzqqxx()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Méthode 'zzqqxx' inconnue sur texte.");
    erreur("mt_inconnue_fonction",
        "dist 0\ndist \"a\".dviser(\",\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Méthode 'dviser' inconnue sur texte.\n  ↳ Vouliez-vous dire « diviser » ?");
    erreur("mt_inconnue_ligne",
        "dist 0\nquet t <- \"a\"\nsi vrai:\n    dist t.longeur()\nci fine\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — Méthode 'longeur' inconnue sur texte.\n  ↳ Vouliez-vous dire « longueur » ?");
    erreur("mt_remplacer_manque",
        "dist 0\ndist \"abc\".remplacer(\"a\")\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — remplacer(): argument texte requis.");
    erreur("mt_diviser_nul",
        "dist 0\nquet t <- \"abc\"\ndist(t.diviser(\",\", \"x\"), t.foo())\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Méthode 'foo' inconnue sur texte.");
}

#[test]
fn methodes_pas_encore_compilees() {
    // Compilé (la méthode est choisie à l'exécution), mais refusé à
    // l'exécution par un message clair, avec la ligne : méthode de texte qui
    // est une fonction prédéfinie pas encore compilée, méthode d'un entier
    // sans limite.
    for (nom, source, quoi) in [
        ("methode_titre", "quet t <- \"ab\"\ndist 1\ndist t.titre()\n", "la méthode « .titre() » d'un texte"),
        ("methode_regex", "quet t <- \"a1\"\ndist 1\ndist t.regex_teste(\"[0-9]\")\n", "la méthode « .regex_teste() » d'un texte"),
        ("methode_grand", "quet n <- 2 ** 70\ndist 1\ndist n.est_premier()\n", "la méthode « .est_premier() » d'un entier sans limite"),
    ] {
        let d = dossier(nom);
        std::fs::write(d.join("prog.fari"), source).unwrap();
        let i = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
        assert_eq!(i.code, Some(0), "[{nom}] l'interpréteur l'exécute : {}", i.erreurs);
        assert!(compiler(&d).status.success(), "[{nom}]");
        if !lancable() {
            continue;
        }
        let n = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(n.sortie, "1\n", "[{nom}]");
        let attendu = format!("✦ Sagrament rompu — [prog.fari] Ligne 3 — {quoi} : pas encore prise en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).");
        assert_eq!(n.erreurs.trim_end(), attendu, "[{nom}]");
        assert_eq!(n.code, Some(1), "[{nom}]");
    }
}

// ─── assaier ──────────────────────────────────────────────────────────────

#[test]
fn assaier() {
    // Toute erreur va au premier `si damno`, où `e` est son message (sans
    // ligne ni suggestion) ; `finalement` s'exécute à toute sortie (fin,
    // erreur, `rendre`, `cessar`, `avant`) et ce qui vient de lui l'emporte ;
    // `cessar` hors boucle n'est pas une erreur attrapée.
identique("assaier_simple",
        "assaier:\n    dist 1\n    lever \"oups\"\n    dist 2\nsi damno e:\n    dist(\"attrapé :\", e, type(e))\nci fine\ndist \"suite\"\n",
        "1\nattrapé : oups texte\nsuite\n");
    identique("assaier_messages",
        "assaier:\n    dist(1 / 0)\nsi damno e:\n    dist e\nci fine\nassaier:\n    lever 42\nsi damno e:\n    dist(e, type(e))\nci fine\nassaier:\n    dist longeur([1])\nsi damno e:\n    dist e\nci fine\nassaier:\n    dist \"abc\".majuscul()\nsi damno e:\n    dist e\nci fine\nassaier:\n    dist [1, 2][5]\nsi damno:\n    dist \"sans nom\"\nci fine\n",
        "Division par zéro.\n42 texte\nFonction 'longeur' inconnue.\nMéthode 'majuscul' inconnue sur texte.\nsans nom\n");
    identique("assaier_fonction",
        "savir f(n):\n    si n = 0:\n        lever \"fond\"\n    ci fine\n    rendre f(n - 1)\nci fine\nassaier:\n    dist f(3)\nsi damno e:\n    dist(\"pris\", e)\nci fine\n",
        "pris fond\n");
    erreur("assaier_finalement_erreur",
        "dist 0\nassaier:\n    dist 1\n    dist(1 / 0)\nfinalement:\n    dist \"fin\"\nci fine\ndist \"jamais\"\n",
        "0\n1\nfin\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — Division par zéro.");
    identique("assaier_rendre_finalement",
        "savir f():\n    quet x <- 1\n    assaier:\n        rendre x\n    finalement:\n        x <- 99\n        dist(\"fin\", x)\n    ci fine\nci fine\ndist f()\nsavir g():\n    assaier:\n        lever \"a\"\n    finalement:\n        rendre \"du finalement\"\n    ci fine\nci fine\ndist g()\nsavir h():\n    assaier:\n        rendre 1\n    finalement:\n        rendre 2\n    ci fine\nci fine\ndist h()\n",
        "fin 99\n1\ndu finalement\n2\n");
    identique("assaier_boucles",
        "por cadhuna i in [1, 2, 3, 4]:\n    assaier:\n        si i = 2:\n            avant\n        ci fine\n        si i = 4:\n            cessar\n        ci fine\n        dist(\"corps\", i)\n    finalement:\n        dist(\"fin\", i)\n    ci fine\nci fine\ndist \"après\"\nquet n <- 0\nin quant n < 5:\n    n <- n + 1\n    assaier:\n        dist n\n    finalement:\n        si n = 3:\n            cessar\n        ci fine\n    ci fine\nci fine\ndist(\"n\", n)\n",
        "corps 1\nfin 1\nfin 2\ncorps 3\nfin 3\nfin 4\naprès\n1\n2\n3\nn 3\n");
    identique("assaier_imbriques",
        "assaier:\n    assaier:\n        lever \"dedans\"\n    finalement:\n        dist \"fin intérieure\"\n    ci fine\nsi damno e:\n    dist(\"dehors\", e)\nci fine\nassaier:\n    assaier:\n        lever \"a\"\n    si damno e:\n        dist(\"traité\", e)\n        lever \"b\"\n    finalement:\n        dist \"fin 2\"\n    ci fine\nsi damno e:\n    dist(\"dehors 2\", e)\nci fine\nassaier:\n    assaier:\n        lever \"a\"\n    finalement:\n        lever \"du finalement\"\n    ci fine\nsi damno e:\n    dist(\"dehors 3\", e)\nci fine\n",
        "fin intérieure\ndehors dedans\ntraité a\nfin 2\ndehors 2 b\ndehors 3 du finalement\n");
    identique("assaier_portees",
        "quet e <- 1\nquet t <- 0\nassaier:\n    t <- 5\n    lever \"x\"\nsi damno e:\n    dist e\nci fine\ndist(e, t)\n",
        "x\n1 5\n");
    identique("assaier_types",
        "savir f(x) rend entier:\n    rendre x\nci fine\nassaier:\n    dist f(\"a\")\nsi damno e:\n    dist e\nci fine\nquet k: entier <- 1\nassaier:\n    k <- \"z\"\nsi damno e:\n    dist e\nci fine\ndist k\n",
        "'f' doit rendre 'entier', a rendu 'texte' (valeur : a).\nVariable 'k' : type 'entier' attendu, reçu 'texte' (valeur : z).\n1\n");
    erreur("assaier_cessar_principal",
        "dist 0\nassaier:\n    cessar\nsi damno e:\n    dist \"pris ?\"\nfinalement:\n    dist \"fin\"\nci fine\n",
        "0\nfin\n",
        "✦ Sagrament rompu — [prog.fari] 'cessar' en dehors d'une boucle.");
    identique("assaier_cessar_fonction",
        "savir f():\n    assaier:\n        cessar\n    finalement:\n        dist \"fin f\"\n    ci fine\n    dist \"jamais\"\nci fine\ndist f()\n",
        "fin f\nnul\n");
    identique("assaier_repete",
        "quet total <- 0\nde i <- 1 jusques a 200:\n    assaier:\n        si i % 3 = 0:\n            lever \"trois\"\n        ci fine\n        total <- total + i\n    si damno e:\n        total <- total - 1\n    ci fine\nci fine\ndist total\n",
        "13401\n");
    erreur("assaier_traitement_rendre",
        "savir f():\n    assaier:\n        lever \"a\"\n    si damno e:\n        rendre \"du traitement \" + e\n    finalement:\n        dist \"fin\"\n    ci fine\nci fine\ndist f()\ndist 1\nassaier:\n    dist 2\nfinalement:\n    dist(1 / 0)\nci fine\n",
        "fin\ndu traitement a\n1\n2\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 15 — Division par zéro.");
    identique("assaier_erreur_traitement",
        "assaier:\n    lever \"a\"\nsi damno e:\n    dist e\n    dist(e + 1)\nci fine\n",
        "a\na1\n");
    identique("assaier_finalement_boucle",
        "assaier:\n    assaier:\n        lever \"x\"\n    finalement:\n        por cadhuna i in [1, 2]:\n            assaier:\n                si i = 2:\n                    cessar\n                ci fine\n            finalement:\n                dist(\"in\", i)\n            ci fine\n        ci fine\n        dist \"fin ext\"\n    ci fine\nsi damno e:\n    dist(\"e\", e)\nci fine\n",
        "in 1\nin 2\nfin ext\ne x\n");
    identique("assaier_finalement_avant",
        "savir f():\n    por cadhuna i in [1, 2]:\n        assaier:\n            lever \"a\"\n        finalement:\n            si i = 1:\n                avant\n            ci fine\n            rendre \"r\"\n        ci fine\n    ci fine\nci fine\ndist f()\n",
        "r\n");
}

// ─── Valeurs par défaut ───────────────────────────────────────────────────

#[test]
fn valeurs_par_defaut() {
    // Calculées à chaque appel, dans l'ordre, par la fonction appelée : les
    // paramètres précédents sont liés, une variable du niveau principal est
    // celle copiée à la définition ; une erreur sans ligne prend celle de
    // l'appel.
    identique("defaut_simple",
        "savir saluer(nom, politesse <- \"Bonjour\"):\n    rendre politesse + \", \" + nom\nci fine\ndist saluer(\"Ada\")\ndist saluer(\"Ada\", \"Salut\")\nsavir f(a, b = a * 2, c = b + 1):\n    rendre [a, b, c]\nci fine\ndist(f(1), f(1, 5), f(1, 5, 0))\n",
        "Bonjour, Ada\nSalut, Ada\n[1, 2, 3] [1, 5, 6] [1, 5, 0]\n");
    identique("defaut_chaque_appel",
        "savir ajouter(x, l <- []):\n    l.ajouter(x)\n    rendre l\nci fine\ndist ajouter(1)\ndist ajouter(2)\nquet m <- [9]\ndist ajouter(3, m)\ndist m\n",
        "[1]\n[2]\n[9, 3]\n[9, 3]\n");
    identique("defaut_copie",
        "quet x <- 1\nsavir f(a <- x):\n    rendre a\nci fine\nx <- 2\ndist f()\nquet b <- 7\nsavir g(a <- b, b <- 1):\n    rendre [a, b]\nci fine\ndist g()\ndist g(0)\n",
        "1\n[7, 1]\n[0, 1]\n");
    erreur("defaut_erreur_ligne",
        "savir f(a <- 1 / 0):\n    rendre a\nci fine\ndist f(5)\ndist 1\ndist f()\n",
        "5\n1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 6 — Division par zéro.");
    erreur("defaut_trop",
        "savir f(a, b <- 2):\n    rendre a + b\nci fine\ndist f(1, 2, 3)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — 'f' : trop d'arguments (attendu 2, reçu 3).");
    erreur("defaut_manquant",
        "savir f(a, b <- 2):\n    rendre a + b\nci fine\ndist 0\ndist f()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'f' : paramètre 'a' manquant (attendu 2, reçu 0).");
    erreur("defaut_types",
        "savir f(n: entier <- 3) rend entier:\n    rendre n + 1\nci fine\ndist(f(), f(10))\nsavir g(r: reel <- 1.5, t: texte <- \"x\", b: bool <- vrai, m: entier <- -4):\n    rendre [r, t, b, m]\nci fine\ndist g()\ndist g(2.5, \"y\")\ndist f(\"a\")\n",
        "4 11\n[1.5, \"x\", vrai, -4]\n[2.5, \"y\", vrai, -4]\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 10 — 'f' : argument 'n' — type 'entier' attendu, reçu 'texte' (valeur : a).");
    // Valeur par défaut d'un paramètre annoté : vérifiée comme un argument,
    // à la ligne de l'appel.
    identique("defaut_type_calcul",
        "savir f(n: entier <- 1 + 2, t: texte <- \"a{n}\") rend texte:\n    rendre t * n\nci fine\ndist f()\ndist f(2)\n",
        "a3a3a3\na2a2\n");
    erreur("defaut_type_autre",
        "savir f(n: reel <- 1):\n    rendre n\nci fine\ndist 0\ndist f(2.5)\ndist f()\n",
        "0\n2.5\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 6 — 'f' : valeur par défaut de 'n' — type 'reel' attendu, reçu 'entier' (valeur : 1).");
    erreur("defaut_trop_grand",
        "savir f(n: entier <- 99999999999999999999):\n    rendre n\nci fine\ndist f(1)\ndist f()\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'f' : valeur par défaut de 'n' — entier de 64 bits attendu, reçu un entier trop grand (valeur : 99999999999999999999).");
    erreur("defaut_type_calcule_faux",
        "savir g():\n    rendre \"x\"\nci fine\nsavir f(a, n: entier <- g()):\n    rendre n\nci fine\nassaier:\n    dist f(1)\nsi damno e:\n    dist(\"attrapée :\", e)\nci fine\ndist f(1, 2)\ndist f(1)\n",
        "attrapée : 'f' : valeur par défaut de 'n' — type 'entier' attendu, reçu 'texte' (valeur : x).\n2\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 13 — 'f' : valeur par défaut de 'n' — type 'entier' attendu, reçu 'texte' (valeur : x).");
    identique("defaut_appel",
        "savir cinq():\n    dist \"cinq appelée\"\n    rendre 5\nci fine\nsavir f(a <- cinq()):\n    rendre a\nci fine\ndist f()\ndist f(1)\n",
        "cinq appelée\n5\n1\n");
    identique("defaut_recursion",
        "savir fact(n, acc <- 1):\n    si n <= 1:\n        rendre acc\n    ci fine\n    rendre fact(n - 1, acc * n)\nci fine\ndist fact(20)\ndist fact(25)\n",
        "2432902008176640000\n15511210043330985984000000\n");
    erreur("defaut_parametre",
        "savir f(a, b <- longueur(a)):\n    rendre b\nci fine\ndist f(\"abc\")\ndist f([1])\ndist 0\ndist f(5)\n",
        "3\n1\n0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — longueur(): 'entier' n'a pas de longueur.");
    erreur("defaut_predefinie",
        "savir f(x <- entier(\"abc\")):\n    rendre x\nci fine\ndist 0\ndist f()\n",
        "0\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — entier(): impossible de convertir 'abc'.");
    identique("defaut_texte_interpole",
        "quet n <- 3\nsavir f(t <- \"n vaut {n}\"):\n    rendre t\nci fine\nn <- 4\ndist f()\nsavir g(t: texte <- \"x{n}\"):\n    rendre t\nci fine\ndist g()\n",
        "n vaut 3\nx4\n");
}

// ─── Fonctions numériques ─────────────────────────────────────────────────

/// Fonctions réelles non exactes : le même code (crate `libm`, dans
/// `fari-commun`) dans les deux modes et sur tous les systèmes. `dist`
/// arrondit à 10 décimales ; `bits` montre donc l'exposant et les 53 bits
/// de chaque résultat. Avant, sous Linux, l'interpréteur prenait glibc et
/// les programmes compilés musl : 33 de ces 486 valeurs différaient.
#[test]
fn fonctions_reelles_au_bit_pres() {
    let r = deux_fois("reelles_au_bit_pres",
        "savir bits(r):\n    si r = 0 ou non (r = r) ou abs(r) = ∞:\n        rendre r\n    ci fine\n    quet e <- plancher(log2(abs(r)))\n    rendre [e, entier(r / 2 ** e * 2 ** 52)]\nci fine\nquet xs <- [-1e300, -745.1, -700.5, -20.25, -3.7, -1.0, -0.75, -0.5, -1e-8, -1e-300, 0.0, 1e-310, 1e-8, 0.1, 0.3, 0.5, 0.7, 0.999, 1.0, 1.5, 2.5, 3.7, 10.0, 20.25, 88.7, 300.3, 700.5, 709.7, 1e10, 1e300]\nquet u <- [-1.0, -0.999, -0.75, -0.5, -0.3, -1e-8, 0.0, 1e-8, 0.1, 0.3, 0.5, 0.7, 0.999, 1.0]\nquet p <- [1e-310, 1e-8, 0.1, 0.3, 0.5, 0.7, 0.999, 1.0, 1.5, 2.5, 3.7, 10.0, 20.25, 88.7, 1000.0, 1e10, 1e300]\npor cadhuna x in xs:\n    dist(x, bits(atan(x)), bits(sinh(x)), bits(cosh(x)), bits(tanh(x)), bits(asinh(x)), bits(exp(x)), bits(atan2(x, 0.7)), bits(atan2(-1.5, x)))\nci fine\npor cadhuna x in u:\n    dist(x, bits(asin(x)), bits(acos(x)), bits(atanh(x)))\nci fine\npor cadhuna x in p:\n    dist(x, bits(ln(x)), bits(log(x)), bits(log10(x)), bits(log2(x)), bits(log(x, 3)), bits(log(x, 0.5)), bits(acosh(x + 1)))\n    dist(x, bits(x ** 0.5), bits(x ** 1.7), bits(x ** -2.3), bits(1.0001 ** x), bits(puissance(x, 3.3)), bits(7 ** -x))\nci fine\n");
    assert_eq!((r.erreurs.as_str(), r.code), ("", Some(0)), "[reelles_au_bit_pres]");
    assert_eq!(r.sortie.lines().count(), 78, "[reelles_au_bit_pres]");
    // log10 et log2 exacts sur leurs puissances (`dist` arrondirait
    // 2.9999999999999996 en 3.0 : on compare donc).
    identique("reelles_log_exacts",
        "dist(log(1000.0) = 3, log10(1e300) = 300, log2(1024.0) = 10, log(0.001) = -3, log2(0.125) = -3, log(8.0, 2) = 3, log(100.0, 10.0) = 2)\n",
        "vrai vrai vrai vrai vrai vrai vrai\n");
}

#[test]
fn fonctions_numeriques() {
    // Celles du module de mathématiques de l'interpréteur pour les nombres
    // ordinaires : terme à terme sur une liste, booléens et textes
    // numériques comptés comme des nombres, messages préfixés du nom appelé.
    identique("numeriques_usuelles",
        "dist(sin(0), sin(1), cos(0), tan(0.5), type(sin(0)))\ndist(asin(0.5), acos(0.5), atan(1), sinh(1), cosh(1), tanh(0.5))\ndist(asinh(1), acosh(2), atanh(0.5), exp(1), exp(0), ln(1))\ndist(sinus(1), cosinus(1), tangente(1), arcsin(1), arccos(1), arctan(1), argsh(1), argch(1), argth(0.25))\ndist(sin([0, 1, [2]]), exp(vrai), cos(\"0\"), sin(\" 0.5 \"), type(cos(faux)), cos(2 ** 70))\ndist(exp(710), exp(-750), atan(∞), tanh(-∞), sin(∞), cosh(-800), ln(∞))\ndist(signe(-3), signe(0), signe(2.5), signe(-0.0), signe(10 ** 30), signe(reel(\"nan\")), type(signe(2.5)))\ndist(plancher(2.7), plafond(2.1), plancher(-2.5), floor(9.3e18), ceil(-9.3e18), partie_entiere(7), type(plancher(2.7)), plancher(∞))\n",
        "0.0 0.8414709848 1.0 0.5463024898 reel\n0.5235987756 1.0471975512 0.7853981634 1.1752011936 1.5430806348 0.4621171573\n0.881373587 1.3169578969 0.5493061443 2.7182818285 1.0 0.0\n0.8414709848 0.5403023059 1.5574077247 1.5707963268 0.0 0.7853981634 0.881373587 0.0 0.2554128119\n[0.0, 0.8414709848, [0.9092974268]] 2.7182818285 1.0 0.4794255386 reel 0.0603148492\n∞ 0.0 1.5707963268 -1.0 NaN ∞ ∞\n-1 0 1 0 1 0 entier\n2 3 -3 9300000000000000000 -9300000000000000000 7 entier ∞\n");
    identique("numeriques_logarithmes",
        "dist(log(1000), log(8, 2), log10(10 ** 300), log2(1024), log(100, 10), type(log(1000)))\ndist(log(2), ln(10), log2(10), log(8, 0), log(0), log(1, 1), log(8, 1))\ndist(ln(10 ** 400), log(10 ** 400), log2(2 ** 1000), log(10 ** 30 + 1), logarithme(1e300), log(10 ** 400, 10 ** 200))\ndist(log([10, 100, 1000]), log(vrai), log(\"100\"), log(8, \"2\"))\n",
        "3.0 3.0 300.0 10.0 2.0 reel\n0.3010299957 2.302585093 3.3219280949 -0.0 -∞ NaN ∞\n921.0340371976 400.0 1000.0 30.0 300.0 2.0\n[1.0, 2.0, 3.0] 0.0 2.0 3.0\n");
    identique("numeriques_arrondis",
        "dist(arrondir(2.5), arrondir(3.5), arrondir(-2.5), arrondir(2.567, 2), arrondir(7), type(arrondir(2.5)), arrondir(1234.5, -2))\ndist(round(0.5), arrondir(9.3e18), arrondir(2.5, \"x\"), arrondir(2.5, 1.7), arrondir(∞), arrondir([1.25, 2.5], 1), arrondir(\"2.5\"))\ndist(troncature(-2.7), troncature(1e19), troncature(7), partie_fractionnaire(-2.25), partie_fractionnaire(10 ** 30), partie_fractionnaire(3.75))\ndist(racine(16), racine(2), racine(10 ** 40), sqrt([4, 9]), racine(-0.0), racine(vrai), type(racine(4)))\ndist(atan2(1, 1), atan2(-1, -1), atan2(nul, 1), atan2(\"1\", 0))\n",
        "3 4 -3 2.57 7 entier 1200.0\n1 9300000000000000000 3 2.5 ∞ [1.3, 2.5] 3\n-2 10000000000000000000 7 0.75 0 0.75\n4.0 1.4142135624 100000000000000000000.0 [2.0, 3.0] -0.0 1.0 reel\n0.7853981634 -2.3561944902 NaN 1.5707963268\n");
    identique("numeriques_entiers",
        "dist(pgcd(12, 18), pgcd([12, 18, 24]), pgcd(), pgcd(12.0, 18), gcd(2 ** 100, 6 ** 50), ppcm(4, 6), ppcm([4, 6, 10]), lcm(0, 5), ppcm())\ndist(est_premier(97), est_premier(1), est_premier(2 ** 61 - 1), est_premier(2 ** 89 - 1), est_premier(2 ** 89 + 1), est_premier(-7), est_premier(7.0))\ndist(factorielle(5), factorielle(20), factorielle(25), 5!, (2.5)!, factorielle(0.5), factorielle_math(3), factorielle([3, 4]), type(factorielle(2.0)))\ndist(binomial(5, 2), binomial(50, 25), binomial(-3, 2), binomial(5, 7), binomial(5.0, 2), combinaisons(10, 3), binomial(4.5, 2), binomial(10 ** 20, 2))\n",
        "6 6 0 6 1125899906842624 12 60 0 1\nvrai faux vrai vrai faux faux vrai\n120 2432902008176640000 15511210043330985984000000 120 3.3233509704 0.8862269255 6 [6, 24] reel\n10 126410606437752 6 0 10.0 120 7.875 4999999999999999999950000000000000000000\n");
    identique("numeriques_anciennes",
        "dist(puissance(2, 10), pow(2, 0.5), puissance(\"2\", 3), puissance(2, 100), pow(10 ** 20, 2), type(puissance(2, 10)))\ndist(pi(), e(), clamp(5, 1, 3), clamp(-1, 0, 10), modulo(-7, 3), modulo(7.5, 2), type(modulo(7, 2)))\n",
        "1024.0 1.4142135624 8.0 1267650600228229401496703205376.0 10000000000000000000000000000000000000000 reel\n3.1415926536 2.7182818285 3.0 0.0 2.0 1.5 reel\n");
    identique("numeriques_erreurs",
        "assaier:\n    dist(sin(\"abc\"))\nsi damno e:\n    dist(\"sin('abc') !\", e)\nci fine\nassaier:\n    dist(sin())\nsi damno e:\n    dist(\"sin() !\", e)\nci fine\nassaier:\n    dist(cosinus(nul))\nsi damno e:\n    dist(\"cosinus(nul) !\", e)\nci fine\nassaier:\n    dist(exp({\"a\": 1}))\nsi damno e:\n    dist(\"exp({{'a': 1}}) !\", e)\nci fine\nassaier:\n    dist(ln([1, \"a\"]))\nsi damno e:\n    dist(\"ln([1, 'a']) !\", e)\nci fine\nassaier:\n    dist(log(nul))\nsi damno e:\n    dist(\"log(nul) !\", e)\nci fine\nassaier:\n    dist(log10(nul))\nsi damno e:\n    dist(\"log10(nul) !\", e)\nci fine\nassaier:\n    dist(log(100, nul))\nsi damno e:\n    dist(\"log(100, nul) !\", e)\nci fine\nassaier:\n    dist(log2(\"x\"))\nsi damno e:\n    dist(\"log2('x') !\", e)\nci fine\nassaier:\n    dist(racine(\"x\"))\nsi damno e:\n    dist(\"racine('x') !\", e)\nci fine\nassaier:\n    dist(sqrt(nul))\nsi damno e:\n    dist(\"sqrt(nul) !\", e)\nci fine\nassaier:\n    dist(arrondir(\"x\"))\nsi damno e:\n    dist(\"arrondir('x') !\", e)\nci fine\nassaier:\n    dist(round([1, nul]))\nsi damno e:\n    dist(\"round([1, nul]) !\", e)\nci fine\nassaier:\n    dist(troncature(vrai))\nsi damno e:\n    dist(\"troncature(vrai) !\", e)\nci fine\nassaier:\n    dist(troncature(\"2\"))\nsi damno e:\n    dist(\"troncature('2') !\", e)\nci fine\nassaier:\n    dist(partie_fractionnaire(vrai))\nsi damno e:\n    dist(\"partie_fractionnaire(vrai) !\", e)\nci fine\nassaier:\n    dist(atan2(1))\nsi damno e:\n    dist(\"atan2(1) !\", e)\nci fine\nassaier:\n    dist(atan2(\"a\", 1))\nsi damno e:\n    dist(\"atan2('a', 1) !\", e)\nci fine\nassaier:\n    dist(pgcd(vrai, 2))\nsi damno e:\n    dist(\"pgcd(vrai, 2) !\", e)\nci fine\nassaier:\n    dist(pgcd(\"a\"))\nsi damno e:\n    dist(\"pgcd('a') !\", e)\nci fine\nassaier:\n    dist(ppcm(\"a\", 0))\nsi damno e:\n    dist(\"ppcm('a', 0) !\", e)\nci fine\nassaier:\n    dist(est_premier())\nsi damno e:\n    dist(\"est_premier() !\", e)\nci fine\nassaier:\n    dist(est_premier(\"7\"))\nsi damno e:\n    dist(\"est_premier('7') !\", e)\nci fine\nassaier:\n    dist(factorielle(-3))\nsi damno e:\n    dist(\"factorielle(-3) !\", e)\nci fine\nassaier:\n    dist(factorielle(10 ** 30))\nsi damno e:\n    dist(\"factorielle(10 ** 30) !\", e)\nci fine\nassaier:\n    dist(factorielle(\"x\"))\nsi damno e:\n    dist(\"factorielle('x') !\", e)\nci fine\nassaier:\n    dist(factorielle(-2.0))\nsi damno e:\n    dist(\"factorielle(-2.0) !\", e)\nci fine\nassaier:\n    dist((-3)!)\nsi damno e:\n    dist(\"(-3)! !\", e)\nci fine\nassaier:\n    dist(binomial(5))\nsi damno e:\n    dist(\"binomial(5) !\", e)\nci fine\nassaier:\n    dist(binomial(\"a\", 2.5))\nsi damno e:\n    dist(\"binomial('a', 2.5) !\", e)\nci fine\nassaier:\n    dist(puissance(2))\nsi damno e:\n    dist(\"puissance(2) !\", e)\nci fine\nassaier:\n    dist(pow(\"x\", 1))\nsi damno e:\n    dist(\"pow('x', 1) !\", e)\nci fine\nassaier:\n    dist(puissance(2, 10 ** 30))\nsi damno e:\n    dist(\"puissance(2, 10 ** 30) !\", e)\nci fine\nassaier:\n    dist(puissance(2, [10 ** 20, 1]))\nsi damno e:\n    dist(\"puissance(2, [10 ** 20, 1]) !\", e)\nci fine\nassaier:\n    dist(pow(8))\nsi damno e:\n    dist(\"pow(8) !\", e)\nci fine\nassaier:\n    dist(clamp(\"a\", 1, 2))\nsi damno e:\n    dist(\"clamp('a', 1, 2) !\", e)\nci fine\nassaier:\n    dist(modulo(7, 0))\nsi damno e:\n    dist(\"modulo(7, 0) !\", e)\nci fine\nassaier:\n    dist(modulo(7))\nsi damno e:\n    dist(\"modulo(7) !\", e)\nci fine\n",
        "sin('abc') ! sin() : nombre attendu, reçu texte.\nsin() ! sin : argument 1 manquant (x).\ncosinus(nul) ! cosinus : cos() : nombre attendu, reçu noient.\nexp({'a': 1}) ! exp() : nombre attendu, reçu dict.\nln([1, 'a']) ! ln() : nombre attendu, reçu texte.\nlog(nul) ! log : nombre attendu, reçu noient.\nlog10(nul) ! log10 : log : nombre attendu, reçu noient.\nlog(100, nul) ! log : base invalide\nlog2('x') ! log2 : log : nombre attendu, reçu texte.\nracine('x') ! racine() : nombre attendu, reçu texte.\nsqrt(nul) ! sqrt : racine() : nombre attendu, reçu noient.\narrondir('x') ! arrondir : nombre attendu, reçu texte.\nround([1, nul]) ! round : arrondir : nombre attendu, reçu noient.\ntroncature(vrai) ! troncature : nombre réel attendu.\ntroncature('2') ! troncature : nombre réel attendu.\npartie_fractionnaire(vrai) ! partie_fractionnaire : Opération '-' invalide entre bool et entier.\natan2(1) ! atan2 : argument 2 manquant (x).\natan2('a', 1) ! atan2 : argument 1 : nombre réel attendu (y), reçu texte.\npgcd(vrai, 2) ! argument 1 : entier attendu (pgcd), reçu bool.\npgcd('a') ! argument 1 : entier attendu (pgcd), reçu texte.\nppcm('a', 0) ! argument 1 : entier attendu (ppcm), reçu texte.\nest_premier() ! argument 1 manquant (est_premier(n)).\nest_premier('7') ! argument 1 : entier attendu (est_premier(n)), reçu texte.\nfactorielle(-3) ! factorielle : Factorielle d'un entier négatif.\nfactorielle(10 ** 30) ! factorielle : Factorielle trop grande.\nfactorielle('x') ! factorielle : Factorielle : nombre attendu, reçu texte.\nfactorielle(-2.0) ! factorielle : Factorielle d'un entier négatif.\n(-3)! ! Factorielle d'un entier négatif.\nbinomial(5) ! binomial : argument 2 manquant (k).\nbinomial('a', 2.5) ! binomial : argument 1 : nombre réel attendu (n), reçu texte.\npuissance(2) ! puissance(): argument numérique requis.\npow('x', 1) ! puissance(): argument numérique requis.\npuissance(2, 10 ** 30) ! puissance : Puissance trop grande : le résultat dépasserait 19200000 chiffres.\npuissance(2, [10 ** 20, 1]) ! puissance : Opération '**' invalide entre entier et liste.\npow(8) ! puissance(): argument numérique requis.\nclamp('a', 1, 2) ! clamp(): argument numérique requis.\nmodulo(7, 0) ! modulo(): division par zéro.\nmodulo(7) ! modulo(): argument numérique requis.\n");
    erreur("numerique_erreur_non_attrapee",
        "dist 1\ndist log10(nul)\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — log10 : log : nombre attendu, reçu noient.");
    erreur("numerique_erreur_operateur",
        "dist 1\ndist (-3)!\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Factorielle d'un entier négatif.");
}

#[test]
fn resultats_complexes() {
    // L'interpréteur calcule en nombres complexes ; compilé, le programme
    // s'arrête sur un message clair, avec la ligne.
    for (nom, source, quoi) in [
        ("complexe_racine", "dist 1\ndist racine(-4)\n", "le résultat complexe de « racine » pour -4"),
        ("complexe_sqrt_texte", "dist 1\ndist sqrt(\"-9\")\n", "le résultat complexe de « sqrt » pour \"-9\""),
        ("complexe_ln", "dist 1\ndist ln(-1)\n", "le résultat complexe de « ln » pour -1"),
        ("complexe_ln_infini", "dist 1\ndist ln(-∞)\n", "le résultat complexe de « ln » pour -∞"),
        ("complexe_asin", "dist 1\ndist asin(2)\n", "le résultat complexe de « asin » pour 2"),
        ("complexe_argch", "dist 1\ndist argch(0.5)\n", "le résultat complexe de « argch » pour 0.5"),
        ("complexe_log", "dist 1\ndist log(-8, 2)\n", "le résultat complexe de « log » pour -8"),
        ("complexe_log_grand", "dist 1\ndist log10(-(10 ** 30))\n", "le résultat complexe de « log10 » pour -1000000000000000000000000000000"),
        ("complexe_log_nan", "dist 1\ndist log(reel(\"nan\"))\n", "le résultat complexe de « log » pour NaN"),
        ("complexe_liste", "dist 1\ndist racine([4, -9])\n", "le résultat complexe de « racine » pour -9"),
    ] {
        let d = dossier(nom);
        std::fs::write(d.join("prog.fari"), source).unwrap();
        let i = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
        assert_eq!(i.code, Some(0), "[{nom}] l'interpréteur l'exécute : {}", i.erreurs);
        assert!(compiler(&d).status.success(), "[{nom}]");
        if !lancable() {
            continue;
        }
        let n = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(n.sortie, "1\n", "[{nom}]");
        let attendu = format!("✦ Sagrament rompu — [prog.fari] Ligne 2 — {quoi} : pas encore pris en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).");
        assert_eq!(n.erreurs.trim_end(), attendu, "[{nom}]");
        assert_eq!(n.code, Some(1), "[{nom}]");
    }
}

// ─── Hasard et système ────────────────────────────────────────────────────

#[test]
fn hasard() {
    // Même générateur que l'interpréteur : avec la même graine, la même suite.
    identique("hasard_graine",
        "aleatoire_graine(7)\ndist(aleatoire())\ndist(alea())\ndist(aleatoire_entier(1, 6))\ndist(rand_int(-5, 5))\ndist(aleatoire_entier(-9223372036854775807 - 1, 9223372036854775807))\ndist(aleatoire_entier(\"2\", 9.9))\ndist(melanger([1, 2, 3, 4, 5, 6, 7]))\ndist(shuffle([\"a\", \"b\", \"c\"]))\ndist(aleatoire_permutation([1, [2], \"x\"]))\ndist(choisir([10, 20, 30]))\ndist(choice([\"x\", \"y\"]))\ndist(choisir([1, 2], [5, 1]))\ndist(aleatoire_choix_pondere([\"a\", \"b\", \"c\"], [1, 2, 3]))\ndist(aleatoire_choix_pondere([\"a\", \"b\"], [0, 0]))\ndist(aleatoire_choix_pondere([\"a\", \"b\"], [1, \"x\", 5]))\ndist(aleatoire_choix_pondere([\"a\", \"b\"]))\ndist(aleatoire_echantillon([1, 2, 3, 4, 5], 3))\ndist(aleatoire_echantillon([1, 2, 3]))\ndist(aleatoire_echantillon([1, 2], 9))\ndist(aleatoire_uniforme(5, 10))\ndist(aleatoire_gaussien(100, 15))\ndist(aleatoire_exponentiel(0.5))\ndist(alea_uniforme(2, 3))\ndist(alea_uniforme(0, 1, 3))\ndist(alea_normale(10, 2))\ndist(alea_normale(0, 1, 2))\ndist(alea_exponentielle(2))\ndist(alea_exponentielle(1, 2))\naleatoire_graine(-3)\ndist(aleatoire(), aleatoire_entier(1, 100))\n",
        "0.0553604365\n0.1721158544\n5\n-1\n-670363499373198474\n5\n[7, 3, 4, 1, 5, 2, 6]\n[\"b\", \"a\", \"c\"]\n[\"x\", 1, [2]]\n10\nx\n1\nc\na\nb\nb\n[3, 5, 1]\n[1]\n[1, 2]\n6.4292289303\n123.4419914473\n1.4168658595\n2.8330456527\n[0.3410599151, 0.6174277592, 0.2529945121]\n11.3894809048\n[1.6198789613, 1.2874213492]\n0.2548921019\n[0.1542159392, 0.8699099169]\n0.5107180789 6\n");
    identique("hasard_rejouer",
        "aleatoire_graine(42)\nquet a <- [aleatoire_entier(1, 100) por cadhuna i in intervalle(10)]\naleatoire_graine(42)\nquet b <- [aleatoire_entier(1, 100) por cadhuna i in intervalle(10)]\ndist(a = b, a)\n",
        "vrai [82, 32, 99, 71, 80, 59, 13, 61, 21, 94]\n");
    identique("hasard_sans_graine",
        "quet a <- aleatoire()\ndist(a >= 0 et a < 1)\nquet l <- melanger(intervalle(50))\ndist(trier(l) = intervalle(50))\ndist(type(aleatoire_entier(1, 3)), choisir([7]))\n",
        "vrai\nvrai\nentier 7\n");
    identique("hasard_erreurs",
        "assaier:\n    dist(aleatoire_graine())\nsi damno e:\n    dist(\"aleatoire_graine() !\", e)\nci fine\nassaier:\n    dist(aleatoire_graine(1.5))\nsi damno e:\n    dist(\"aleatoire_graine(1.5) !\", e)\nci fine\nassaier:\n    dist(aleatoire_graine(vrai))\nsi damno e:\n    dist(\"aleatoire_graine(vrai) !\", e)\nci fine\nassaier:\n    dist(aleatoire_graine(10 ** 30))\nsi damno e:\n    dist(\"aleatoire_graine(10 ** 30) !\", e)\nci fine\nassaier:\n    dist(aleatoire_graine(1, 2))\nsi damno e:\n    dist(\"aleatoire_graine(1, 2) !\", e)\nci fine\nassaier:\n    dist(aleatoire_entier(5, 1))\nsi damno e:\n    dist(\"aleatoire_entier(5, 1) !\", e)\nci fine\nassaier:\n    dist(aleatoire_entier(1))\nsi damno e:\n    dist(\"aleatoire_entier(1) !\", e)\nci fine\nassaier:\n    dist(aleatoire_entier(1, 10 ** 30))\nsi damno e:\n    dist(\"aleatoire_entier(1, 10 ** 30) !\", e)\nci fine\nassaier:\n    dist(melanger([]))\nsi damno e:\n    dist(\"melanger([]) !\", e)\nci fine\nassaier:\n    dist(melanger(\"abc\"))\nsi damno e:\n    dist(\"melanger('abc') !\", e)\nci fine\nassaier:\n    dist(melanger())\nsi damno e:\n    dist(\"melanger() !\", e)\nci fine\nassaier:\n    dist(choisir([]))\nsi damno e:\n    dist(\"choisir([]) !\", e)\nci fine\nassaier:\n    dist(choisir(\"abc\"))\nsi damno e:\n    dist(\"choisir('abc') !\", e)\nci fine\nassaier:\n    dist(choisir())\nsi damno e:\n    dist(\"choisir() !\", e)\nci fine\nassaier:\n    dist(aleatoire_choix_pondere([], 3))\nsi damno e:\n    dist(\"aleatoire_choix_pondere([], 3) !\", e)\nci fine\nassaier:\n    dist(aleatoire_choix_pondere(\"ab\", [1]))\nsi damno e:\n    dist(\"aleatoire_choix_pondere('ab', [1]) !\", e)\nci fine\nassaier:\n    dist(aleatoire_choix_pondere([], [1]))\nsi damno e:\n    dist(\"aleatoire_choix_pondere([], [1]) !\", e)\nci fine\nassaier:\n    dist(aleatoire_echantillon(5, 1))\nsi damno e:\n    dist(\"aleatoire_echantillon(5, 1) !\", e)\nci fine\nassaier:\n    dist(aleatoire_echantillon([1], -1))\nsi damno e:\n    dist(\"aleatoire_echantillon([1], -1) !\", e)\nci fine\nassaier:\n    dist(alea_uniforme(0, 1, -1))\nsi damno e:\n    dist(\"alea_uniforme(0, 1, -1) !\", e)\nci fine\nassaier:\n    dist(alea_uniforme(\"x\"))\nsi damno e:\n    dist(\"alea_uniforme('x') !\", e)\nci fine\nassaier:\n    dist(alea_normale(0, 0))\nsi damno e:\n    dist(\"alea_normale(0, 0) !\", e)\nci fine\nassaier:\n    dist(alea_normale(0, 1, 50000001))\nsi damno e:\n    dist(\"alea_normale(0, 1, 50000001) !\", e)\nci fine\nassaier:\n    dist(alea_normale(\"a\"))\nsi damno e:\n    dist(\"alea_normale('a') !\", e)\nci fine\nassaier:\n    dist(alea_exponentielle())\nsi damno e:\n    dist(\"alea_exponentielle() !\", e)\nci fine\nassaier:\n    dist(alea_exponentielle(-1))\nsi damno e:\n    dist(\"alea_exponentielle(-1) !\", e)\nci fine\nassaier:\n    dist(alea_exponentielle(\"x\"))\nsi damno e:\n    dist(\"alea_exponentielle('x') !\", e)\nci fine\n",
        "aleatoire_graine() ! aleatoire_graine(n) : un entier est attendu.\naleatoire_graine(1.5) ! aleatoire_graine(n) : un entier est attendu.\naleatoire_graine(vrai) ! aleatoire_graine(n) : un entier est attendu.\naleatoire_graine(10 ** 30) ! aleatoire_graine(n) : un entier est attendu.\naleatoire_graine(1, 2) ! aleatoire_graine(n) : un entier est attendu.\naleatoire_entier(5, 1) ! aleatoire_entier(): a <= b requis.\naleatoire_entier(1) ! aleatoire_entier(): entiers requis.\naleatoire_entier(1, 10 ** 30) ! aleatoire_entier(): entiers requis.\n[]\nmelanger('abc') ! melanger(): liste requise.\nmelanger() ! melanger(): argument requis.\nchoisir([]) ! choisir(): liste vide.\nchoisir('abc') ! choisir(): liste requise.\nchoisir() ! choisir(): argument requis.\naleatoire_choix_pondere([], 3) ! choisir(): liste vide.\naleatoire_choix_pondere('ab', [1]) ! aleatoire_choix_pondere(): liste requise.\nnul\naleatoire_echantillon(5, 1) ! aleatoire_echantillon(): liste requise.\n[]\nalea_uniforme(0, 1, -1) ! alea_uniforme : nombre de tirages invalide.\nalea_uniforme('x') ! alea_uniforme : argument 1 : nombre réel attendu (nombre), reçu texte.\nalea_normale(0, 0) ! alea_normale : l'écart type σ doit être strictement positif.\nalea_normale(0, 1, 50000001) ! alea_normale : nombre de tirages invalide.\nalea_normale('a') ! alea_normale : argument 1 : nombre réel attendu (nombre), reçu texte.\nalea_exponentielle() ! alea_exponentielle : argument 1 manquant (λ).\nalea_exponentielle(-1) ! alea_exponentielle : λ doit être strictement positif.\nalea_exponentielle('x') ! alea_exponentielle : argument 1 : nombre réel attendu (λ), reçu texte.\n");
}

#[test]
fn systeme() {
    identique("systeme_infos",
        "dist(type(systeme_os()))\ndist(systeme_os() in [\"linux\", \"windows\", \"macos\"])\ndist(type(systeme_machine()))\ndist(systeme_machine() = systeme_processeur())\ndist(fari_version())\ndist(type(timestamp()))\ndist(timestamp() > 1700000000)\ndist(variable_systeme(\"FARI_ESSAI_ABSENTE\"))\ndist(env_definir(\"FARI_ESSAI_DEFINIE\", \"été 1\"))\ndist(env_contient(\"FARI_ESSAI_DEFINIE\"))\ndist(env_contient(\"FARI_ESSAI_ABSENTE\"))\ndist(env_contient())\ndist(variable_systeme())\ndist(type(env_obtenir_tout()))\ndist(env_obtenir_tout()[\"FARI_ESSAI_DEFINIE\"], env_var(\"FARI_ESSAI_DEFINIE\"))\nenv_definir(\"FARI_ESSAI_NOMBRE\", 3.5)\ndist(env_var(\"FARI_ESSAI_NOMBRE\"))\ndist(env_supprimer(\"FARI_ESSAI_DEFINIE\"))\ndist(env_contient(\"FARI_ESSAI_DEFINIE\"), env_var(\"FARI_ESSAI_DEFINIE\"), \"FARI_ESSAI_DEFINIE\" in env_obtenir_tout())\nenv_supprimer(\"FARI_ESSAI_DEFINIE\")\ndist(longueur(arguments()))\ndist(type(args_ligne()[1]))\ndist(attendre(10))\ndist(attendre(-5))\ndist(attendre(\"x\"))\n",
        concat!("texte\nvrai\ntexte\nvrai\n", env!("CARGO_PKG_VERSION"), "\nentier\nvrai\nnul\nnul\nvrai\nfaux\nfaux\nnul\ndict\nété 1 été 1\n3.5\nnul\nfaux nul faux\n1\ntexte\nnul\nnul\nnul\n"));
    // Noms et valeurs que le système refuse : même message partout (la
    // bibliothèque standard paniquerait).
    for (nom, appel, message) in [
        ("env_definir_vide", "env_definir(\"\", \"x\")", "env_definir(): nom de variable invalide (vide, ou avec « = » ou un caractère nul)."),
        ("env_definir_egal", "env_definir(\"A=B\", \"x\")", "env_definir(): nom de variable invalide (vide, ou avec « = » ou un caractère nul)."),
        ("env_definir_sans_cle", "env_definir()", "env_definir(): clé requise."),
        ("env_supprimer_vide", "env_supprimer(\"\")", "env_supprimer(): nom de variable invalide (vide, ou avec « = » ou un caractère nul)."),
        ("env_supprimer_sans_cle", "env_supprimer()", "env_supprimer(): clé requise."),
    ] {
        erreur(nom, &format!("dist 1\n{appel}\ndist 2\n"), "1\n", &format!("✦ Sagrament rompu — [prog.fari] Ligne 2 — {message}"));
    }
    erreur("systeme_erreur",
        "dist 1\nerreur(\"arrêt voulu\")\ndist 2\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — arrêt voulu");
    identique("systeme_erreur_attrapee",
        "assaier:\n    dist(erreur(\"boum\"))\nsi damno e:\n    dist(\"erreur('boum') !\", e)\nci fine\nassaier:\n    dist(lever_erreur(42))\nsi damno e:\n    dist(\"lever_erreur(42) !\", e)\nci fine\nassaier:\n    dist(erreur())\nsi damno e:\n    dist(\"erreur() !\", e)\nci fine\nassaier:\n    dist(erreur([1, \"a\"]))\nsi damno e:\n    dist(\"erreur([1, 'a']) !\", e)\nci fine\n",
        "erreur('boum') ! boum\nlever_erreur(42) ! 42\nerreur() ! \nerreur([1, 'a']) ! [1, \"a\"]\n");
    for (nom, source, sortie, code) in [
        ("sortir_code", "dist 1\nsortir(3)\ndist 2\n", "1\n", 3),
        ("sortir_defaut", "dist 1\nquitter()\ndist 2\n", "1\n", 0),
        ("sortir_borne_haute", "dist 1\nsortir(1000)\n", "1\n", 255),
        ("sortir_borne_basse", "dist 1\nsortir(-4)\n", "1\n", 0),
        ("sortir_texte", "dist 1\nsortir(\"7\")\n", "1\n", 7),
        ("sortir_dans_assaier", "savir f():\n    dist \"dans f\"\n    sortir(5)\nci fine\nassaier:\n    f()\nfinalement:\n    dist \"finalement\"\nci fine\n", "dans f\n", 5),
    ] {
        let r = deux_fois(nom, source);
        assert_eq!((r.sortie.as_str(), r.erreurs.as_str(), r.code), (sortie, "", Some(code)), "[{nom}]");
    }
}

// ─── Noms libres ──────────────────────────────────────────────────────────

#[test]
fn noms_libres() {
    // Un nom défini nulle part : l'erreur de l'interpréteur à l'exécution,
    // avec la même suggestion.
    erreur("nom_libre_suggestion",
        "quet compteur <- 1\ndist(compteur)\ndist(compteu)\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Variable 'compteu' inconnue.\n  ↳ Vouliez-vous dire « compteur » ?");
    erreur("nom_libre_sans_suggestion",
        "dist 1\ndist(xyz)\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'xyz' inconnue.");
    erreur("nom_libre_fonction_proche",
        "savir fonc_a():\n    rendre 1\nci fine\ndist(fonc_b)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — Variable 'fonc_b' inconnue.\n  ↳ Vouliez-vous dire « fonc_a » ?");
    erreur("nom_libre_dans_fonction",
        "quet total <- 5\nsavir f(n):\n    rendre totl + n\nci fine\ndist f(1)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Variable 'totl' inconnue.\n  ↳ Vouliez-vous dire « total » ?");
    erreur("nom_libre_parametre",
        "savir f(longueur_max):\n    rendre longueur_mx\nci fine\ndist f(1)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'longueur_mx' inconnue.\n  ↳ Vouliez-vous dire « longueur_max » ?");
    erreur("nom_libre_bloc_ferme",
        "quet x <- 1\nsi x = 1:\n    quet dedans <- 2\nci fine\ndist(dedan)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — Variable 'dedan' inconnue.");
    erreur("nom_libre_fonction_sans",
        "savir g():\n    dist(zzz)\nci fine\nsavir h():\n    quet compteur <- 2\n    g()\nci fine\nh()\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Variable 'zzz' inconnue.");
    identique("nom_libre_attrape",
        "assaier:\n    dist(inconnue)\nsi damno e:\n    dist(\"pris :\", e)\nci fine\n",
        "pris : Variable 'inconnue' inconnue.\n");
    identique("infini",
        "dist(∞, -∞, infini, ∞ > 10 ** 400, type(∞))\nquet x <- ∞\ndist(x - 1, intervalle(3))\n",
        "∞ -∞ ∞ faux reel\n∞ [0, 1, 2]\n");
    // La suggestion dépendrait de l'appelant (portée dynamique) : refusé.
    refuse("nom_libre_ambigu", "savir g():\n    dist(compteu)\nci fine\nsavir h():\n    quet compteur <- 2\n    g()\nci fine\nh()\n", "dépend des variables de la fonction appelante");
    // Constantes exactes, nombre complexe, fonction employée comme valeur.
    refuse("constante_pi", "dist(pi)\n", "la constante exacte « pi »");
    refuse("constante_e", "dist(2 * e)\n", "la constante exacte « e »");
    refuse("complexe_i", "dist(i)\n", "le nombre complexe « i »");
    refuse("fonction_valeur", "quet f <- sin\n", "la fonction « sin » employée comme valeur");
}

// ─── Fonctions comme valeurs ─────────────────────────────────────────────

#[test]
fn fonctions_valeurs() {
    // Fonction du programme employée comme valeur : un seul objet (`f == f`) ;
    // lambdas, appels de valeurs, noms de prédéfinies portés par des variables.
    identique("fonctions_valeurs",
        "# Noms de prédéfinies portés par des variables ; dist variable ; appels de valeurs\n\
         quet longueur <- savir(x): 99\ndist(longueur([1, 2]))\nlongueur <- 5\ndist(longueur([1, 2]))\n\
         savir f(x):\n    rendre x + 1\nci fine\nquet g <- f\n\
         dist(g(1), f == g, f == f, g == savir(x): x)\nquet h1 <- savir(x): x\nquet h2 <- h1\n\
         dist(h1 == h2, h1 != savir(x): x)\nquet liste_f <- [f, g, h1]\n\
         dist(liste_f, copie_profonde(liste_f) == liste_f, f in liste_f)\nquet d <- {}\nd[\"k\"] <- f\n\
         dist(d[\"k\"](10))\nquet dist2 <- savir(x): x * 2\ndist(dist2(4))\nsavir app(fn: savir, v):\n    rendre fn(v)\n\
         ci fine\ndist(app(f, 1), app(savir(y): y * 3, 2))\nassaier:\n    dist(app(5, 1))\nsi damno m:\n    dist(m)\n\
         ci fine\nsavir rend_f() rend savir:\n    rendre f\nci fine\ndist(rend_f()(41))\n\
         quet q: quelconque <- f\ndist(q(0))\n",
        "99\n2\n2 vrai vrai faux\nvrai vrai\n[<savir>, <savir>, <savir>] vrai vrai\n11\n8\n2 6\n\
         'app' : argument 'fn' — type 'savir' attendu, reçu 'entier' (valeur : 5).\n42\n1\n");
    identique("valeurs_affichage",
        "quet f <- savir(x): x\nsi f: dist(\"vrai\")\n\
         dist([f, 1], {\"a\": f}, \"{f}\", texte(f), type(f))\nquet d <- {}\nd[f] <- 3\ndist(d)\n\
         dist(f == f, f != f, f == 1, copie_profonde(f) == f, f in [f], est_savir(f), est_savir(1))\n",
        "vrai\n[<savir>, 1] {a: <savir>} <savir> <savir> savir\n{<savir>: 3}\n\
         vrai faux faux vrai vrai vrai faux\n");
    erreur("valeurs_erreurs",
        "quet f <- savir(x): x\nsi f: dist(\"vrai\")\n\
         dist([f, 1], {\"a\": f}, \"{f}\", texte(f), type(f))\nquet d <- {}\nd[f] <- 3\ndist(d)\n\
         dist(f == f, f != f, f == 1, copie_profonde(f) == f, f in [f], est_savir(f), est_savir(1))\n\
         assaier:\n    dist(f < f)\nsi damno e:\n    dist(e)\nci fine\nassaier:\n    dist(f + 1)\n\
         si damno e:\n    dist(e)\nci fine\nassaier:\n    dist(longueur(f))\nsi damno e:\n    dist(e)\n\
         ci fine\nassaier:\n    dist(f(1, 2))\nsi damno e:\n    dist(e)\nci fine\nassaier:\n    dist(f())\n\
         si damno e:\n    dist(e)\nci fine\nsavir g(a: entier, b, c <- 5):\n    rendre a + b + c\nci fine\n\
         quet h <- g\nassaier:\n    dist(h(\"x\"))\nsi damno e:\n    dist(e)\nci fine\nassaier:\n    dist(h(1))\n\
         si damno e:\n    dist(e)\nci fine\ndist(h(1, 2), h(1, 2, 3))\ndist(filtrer([1, 2, 3], g))\n",
        "vrai\n[<savir>, 1] {a: <savir>} <savir> <savir> savir\n{<savir>: 3}\n\
         vrai faux faux vrai vrai vrai faux\nComparaison '<' invalide entre savir et savir\n\
         Opération '+' invalide entre savir et entier\nlongueur(): 'savir' n'a pas de longueur.\n\
         '<lambda>' : trop d'arguments (attendu 1, reçu 2).\n\
         '<lambda>' : paramètre 'x' manquant (attendu 1, reçu 0).\n\
         'g' : argument 'a' — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         'g' : paramètre 'b' manquant (attendu 3, reçu 1).\n8 6\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 48 — 'g' : paramètre 'b' manquant (attendu 3, reçu 1).");
}

#[test]
fn fermetures() {
    // Copies des variables visibles à la création (comme l'interpréteur) ;
    // fonctions imbriquées, lambdas à bloc, boucles, compréhensions.
    identique("fermetures",
        "# Fermetures : copies, imbrications, boucles\nquet base <- 10\nquet ajout <- savir(x): x + base\n\
         base <- 20\ndist(ajout(1))\nquet etat <- [0]\nquet inc <- savir():\n    etat[1] <- etat[1] + 1\n    rendre etat[1]\n\
         ci fine\ninc()\ninc()\ndist(etat, inc())\nsavir compteur():\n    quet n <- 0\n    rendre savir():\n        n <- n + 1\n        rendre n\n    ci fine\n\
         ci fine\nquet c <- compteur()\ndist(c(), c(), c())\nquet fs <- []\npor cadhuna i in [1, 2, 3]:\n    fs.ajouter(savir(x): x * i)\n\
         ci fine\ndist(fs[1](10), fs[2](10), fs[3](10))\n\
         quet gs <- [savir(x): x + j por cadhuna j in [100, 200]]\ndist(gs[1](1), gs[2](1))\n\
         savir faiseur(a: entier):\n    quet b: reel <- 1.5\n    savir interne(c, d <- a):\n        rendre a + b + c + d\n    ci fine\n    rendre interne\n\
         ci fine\nquet fi <- faiseur(2)\ndist(fi(1), fi(1, 100), type(fi), fi)\n\
         quet adder <- savir(x): savir(y): x + y\ndist(adder(3)(4))\ndist((savir(x): x * x)(7))\n\
         quet table <- {\"double\": savir(x): x * 2, \"carre\": savir(x): x ** 2}\n\
         dist(table[\"double\"](21), table[\"carre\"](5))\nquet l <- [savir(): \"un\", savir(): \"deux\"]\n\
         dist(l[2]())\nsi vrai:\n    savir dans_bloc(x):\n        rendre x - 1\n    ci fine\n    dist(dans_bloc(10))\n\
         ci fine\nquet t <- savir(x: entier) rend entier: x + 1\ndist(t(1))\nquet sans <- savir():\n    rendre\n\
         ci fine\ndist(sans())\nquet casse <- savir():\n    cessar\nci fine\ndist(casse())\n\
         quet libre <- savir():\n    zz <- 5\n    rendre zz * 2\nci fine\ndist(libre())\n\
         quet def <- savir(x, y <- base * 2): x + y\ndist(def(1), def(1, 1))\n",
        "11\n[3] 3\n1 1 1\n10 20 30\n101 201\n6.5 104.5 savir <savir>\n7\n49\n42 25\ndeux\n9\n2\nnul\nnul\n\
         10\n41 2\n");
    identique("fermetures_portees",
        "quet x <- 1\nquet l <- [1]\nsavir f():\n    rendre [x, l]\nci fine\nx <- 2\nl.ajouter(2)\n\
         dist(f())\nsavir g(n):\n    quet y <- 10\n    quet h <- savir(k): k + y + n\n    rendre h\n\
         ci fine\nquet hh <- g(5)\ndist(hh(1))\ndist(type(hh), hh)\n\
         dist(filtrer([1, 2, 3, 4], savir(v): v % 2 == 0))\ndist(appliquer([1, 2], savir(v): v * 10))\n\
         dist(reduire([1, 2, 3], savir(a, b): a + b))\ndist(reduire([1, 2, 3], savir(a, b): a + b, 100))\n\
         dist(trier([3, 1, 2], savir(v): -v))\ndist(f)\nquet z <- f\ndist(z())\n\
         dist(f == z, f == g, est_savir(f), longueur([f, g]))\n",
        "[1, [1, 2]]\n16\nsavir <savir>\n[2, 4]\n[10, 20]\n6\n106\n[3, 2, 1]\n<savir>\n[1, [1, 2]]\n\
         vrai faux vrai 2\n");
}

#[test]
fn predefinies_fonctionnelles() {
    // Prédéfinies qui rappellent une fonction (`builtins::algo`).
    identique("predefinies_fonctionnelles",
        "# Prédéfinies qui rappellent une fonction\nquet k <- 3\nsavir mul(x):\n    rendre x * k\nci fine\n\
         savir pair(x):\n    rendre x % 2 == 0\nci fine\nsavir fact(n):\n    si n <= 1:\n        rendre 1\n    ci fine\n    rendre n * fact(n - 1)\n\
         ci fine\nquet l <- [5, 2, 8, 1, 9, 4]\n\
         dist(filtrer(l, pair), cartographier(l, mul), mapper(l, fact), appliquer([1, 2], mul), aplat_transformer([3], mul))\n\
         dist(reduire(l, savir(a, b): a + b), reduire(l, savir(a, b): a * b, 1), reduire([], savir(a, b): a, 7))\n\
         dist(partition(l, pair), trier_par(l, savir(x): -x), trier_par(l, savir(x): x, vrai), trier(l, savir(x): x % 3))\n\
         dist(prendre_tant_que(l, savir(x): x > 1), grouper_par(l, pair), grouper_par([\"aa\", \"b\", \"cc\"], savir(t): longueur(t)))\n\
         dist(compter_si(l, pair), tout(l, savir(x): x > 0), tous(l, pair), aucun(l, savir(x): x > 100), certains(l, pair), quelques(l, savir(x): x == 3))\n\
         dist(tout([1, 0]), aucun([0, faux, nul]), certains([0, \"\", 3]), tout([]), aucun([]), certains([]))\n\
         dist(memoiser_auto(fact, 5), appliquer_memo(mul, 2), cache_appeler(pair, 3))\n\
         dist(si_alors(vrai, savir(): \"oui\", savir(): \"non\"), si_alors(0, savir(): \"oui\", savir(): \"non\"), si_alors(vrai, 1, 2))\n\
         dist(repeter_appliquer(savir(x): x * 2, 1, 10), repeter_appliquer(mul, 1), repeter_appliquer(mul, 2, 0))\n\
         dist(est_savir(mul), est_savir(savir(): 1), est_savir(\"mul\"))\nquet mutee <- [1, 2, 3]\n\
         quet ajouteur <- savir(x):\n    mutee.ajouter(x)\n    rendre x\nci fine\n\
         dist(cartographier(mutee, ajouteur), mutee)\ndist(cartographier([1, 2, 3], fact) == [1, 2, 6])\n\
         assaier:\n    dist(grouper_par([\"aa\"], longueur))\nsi damno m:\n    dist(m)\nci fine\n",
        "[2, 8, 4] [15, 6, 24, 3, 27, 12] [120, 2, 40320, 1, 362880, 24] [3, 6] [9]\n29 2880 7\n\
         [[2, 8, 4], [5, 1, 9]] [9, 8, 5, 4, 2, 1] [9, 8, 5, 4, 2, 1] [9, 1, 4, 5, 2, 8]\n\
         [5, 2, 8] {faux: [5, 1, 9], vrai: [2, 8, 4]} {2: [\"aa\", \"cc\"], 1: [\"b\"]}\n\
         3 vrai faux vrai vrai faux\nfaux vrai vrai vrai vrai faux\n120 6 faux\noui non nul\n1024 3 2\n\
         vrai vrai faux\n[1, 2, 3] [1, 2, 3, 1, 2, 3]\nvrai\nVariable 'longueur' inconnue.\n");
    erreur("predefinies_fonctionnelles_erreurs",
        "# Erreurs (messages, lignes)\nsavir deux(a, b):\n    rendre a + b\nci fine\n\
         savir typee(n: entier) rend texte:\n    rendre \"n\" + n\nci fine\nsavir mauvaise() rend entier:\n    rendre \"x\"\n\
         ci fine\nsavir tombe() rend entier:\n    quet r <- 1\nci fine\nquet essais <- [\n    savir(): filtrer(5, deux),\n    savir(): filtrer([1], 5),\n    savir(): cartographier([1], deux),\n    savir(): reduire([], deux),\n    savir(): trier_par([1, \"a\"], savir(x): x),\n    savir(): trier([1, 2], savir(x): [x, \"a\"][x]),\n    savir(): memoiser_auto(5),\n    savir(): memoiser_auto(deux),\n    savir(): repeter_appliquer(5, 1),\n    savir(): composer(deux, deux),\n    savir(): currifier(deux),\n    savir(): cartographier([\"x\"], typee),\n    savir(): cartographier([1], mauvaise),\n    savir(): cartographier([1], tombe),\n    savir(): filtrer([1, 0], savir(x): 1 / x),\n    savir(): deux(1, 2, 3),\n    savir(): [5][1](1),\n    savir(): grouper_par([1], savir(): 1),\n    savir(): prendre_tant_que(\"abc\", deux)\n\
         ]\npor cadhuna e in essais:\n    assaier:\n        dist(e())\n    si damno m:\n        dist(m)\n    ci fine\n\
         ci fine\nquet n <- 5\nassaier:\n    n(1)\nsi damno m:\n    dist(m)\nci fine\n\
         dist(cartographier([1, 2],\n    deux))\n",
        "filtrer(): liste requise.\nfiltrer(): fonction requise.\n\
         'deux' : paramètre 'b' manquant (attendu 2, reçu 1).\nreduire(): liste vide.\n\
         Comparaison '<' invalide entre texte et entier\nComparaison '<' invalide entre texte et entier\n\
         memoiser(): fonction requise.\nmemoiser(): argument requis.\n\
         repeter_appliquer(): fonction requise.\ncomposer(): utilisez des fonctions imbriquées en Fari.\n\
         currifier(): utilisez des closures en Fari.\n\
         'typee' : argument 'n' — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         'mauvaise' : trop d'arguments (attendu 0, reçu 1).\n\
         'tombe' : trop d'arguments (attendu 0, reçu 1).\nDivision par zéro.\n\
         'deux' : trop d'arguments (attendu 2, reçu 3).\n'entier' n'est pas appelable.\n\
         '<lambda>' : trop d'arguments (attendu 0, reçu 1).\nprendre_tant_que(): liste requise.\n\
         'entier' n'est pas appelable.\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 48 — 'deux' : paramètre 'b' manquant (attendu 2, reçu 1).");
}

#[test]
fn fonctions_valeurs_lignes() {
    // Erreurs non rattrapées : celles de l'appel lui-même à la ligne de l'appel,
    // celles du corps à la leur, celles sans ligne à celle de l'instruction.
    erreur("ligne_u01",
        "savir tombe() rend entier:\n    quet r <- 1\nci fine\nquet t <- tombe\ndist([\n    1,\n    t()\n\
         ])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'tombe' doit rendre 'entier', a rendu 'noient' (valeur : nul).");
    erreur("ligne_u02",
        "quet f <- savir(a, b): a\ndist([\n    1,\n    f(1)\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — '<lambda>' : paramètre 'b' manquant (attendu 2, reçu 1).");
    erreur("ligne_u03",
        "dist([\n    cartographier([1],\n        savir(a, b): a)\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — '<lambda>' : paramètre 'b' manquant (attendu 2, reçu 1).");
    erreur("ligne_u04",
        "dist(filtrer([0], savir(x): 1 / x))\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Division par zéro.");
    erreur("ligne_u05",
        "quet f <- savir(x): 1 / x\ndist(1)\ndist(f(0))\n",
        "1\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Division par zéro.");
    erreur("ligne_u06",
        "quet f <- savir(x):\n    dist(\"dans f\")\n    rendre 1 / x\nci fine\ndist(f(0))\n",
        "dans f\n",
        "✦ Sagrament rompu — [prog.fari] Ligne 3 — Division par zéro.");
    erreur("ligne_u07",
        "savir g(n: entier):\n    rendre n\nci fine\nquet h <- g\ndist([\n    1,\n    h(\"x\")\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — 'g' : argument 'n' — type 'entier' attendu, reçu 'texte' (valeur : x).");
    erreur("ligne_u08",
        "quet n <- 5\ndist([\n    1,\n    n(2)\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'entier' n'est pas appelable.");
    erreur("ligne_u09",
        "quet f <- savir(a): a\ndist([\n    1,\n    f(1, 2)\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — '<lambda>' : trop d'arguments (attendu 1, reçu 2).");
    erreur("ligne_u10",
        "quet f <- savir(a, b <- 1 / 0): a\ndist([\n    1,\n    f(1)\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — Division par zéro.");
    erreur("ligne_u11",
        "savir m() rend entier:\n    rendre \"x\"\nci fine\ndist([\n    si_alors(vrai,\n       m, 1)\n])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'm' doit rendre 'entier', a rendu 'texte' (valeur : x).");
    erreur("ligne_u12",
        "savir faire():\n    quet k <- 0\n    rendre savir(x):\n        rendre savir(y):\n            rendre x / k\n        ci fine\n    ci fine\n\
         ci fine\ndist(faire()(1)(2))\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 5 — Division par zéro.");
    erreur("ligne_u13",
        "quet t <- savir() rend entier:\n    quet r <- 1\nci fine\ndist(cartographier([], t), si_alors(\n    vrai, t, 0))\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — '<lambda>' doit rendre 'entier', a rendu 'noient' (valeur : nul).");
    erreur("ligne_u14",
        "dist(trier([2, 1], savir(x): [x, \"a\"][x]))\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Comparaison '<' invalide entre entier et texte");
    erreur("ligne_u15",
        "quet f <- savir(x): x\ndist(f(\n    1,\n    2))\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — '<lambda>' : trop d'arguments (attendu 1, reçu 2).");
    identique("ligne_u16",
        "savir f(a, b):\n    rendre a\nci fine\ndist(reduire([1, 2,\n    3], f, 0, 9))\n",
        "0\n");
    erreur("ligne_u17",
        "quet f <- savir(a: entier, b): a\ndist([1,\n   f(\"x\")])\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — '<lambda>' : argument 'a' — type 'entier' attendu, reçu 'texte' (valeur : x).");
    erreur("ligne_u18",
        "dist(repeter_appliquer(savir(x): x / 0, 1, 2))\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 1 — Division par zéro.");
    erreur("ligne_u19",
        "quet l <- [savir(): 1]\nl[1](3)\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 2 — '<lambda>' : trop d'arguments (attendu 0, reçu 1).");
    erreur("ligne_u20",
        "savir pas_vu(x):\n    rendre x\nci fine\nquet g <- savir(): pas_vu(1, 2)\ndist(g())\n",
        "",
        "✦ Sagrament rompu — [prog.fari] Ligne 4 — 'pas_vu' : trop d'arguments (attendu 1, reçu 2).");
}

#[test]
fn fermetures_acceptees() {
    // Programmes voisins des refus : sans ambiguïté de portée.
    identique("acceptee_a01",
        "quet y <- 1\nsavir g():\n    rendre cartographier([1], savir(x): x + y)\nci fine\ndist(g())\n",
        "[2]\n");
    identique("acceptee_a02",
        "savir g(l):\n    rendre longueur(l)\nci fine\nquet longueur <- 3\ndist(g([1]), longueur)\n",
        "1 3\n");
    identique("acceptee_a03",
        "savir ecrit():\n    cpt <- 1\n    rendre cpt\nci fine\ndist(ecrit())\n",
        "1\n");
    identique("acceptee_a04",
        "quet f <- savir(x):\n    quet t <- x * 2\n    rendre t\nci fine\nquet t <- 9\ndist(f(1), t)\n",
        "2 9\n");
    identique("acceptee_a05",
        "savir externe(n):\n    savir aide(x):\n        rendre x + n\n    ci fine\n    rendre cartographier([1, 2], aide)\n\
         ci fine\ndist(externe(10))\n",
        "[11, 12]\n");
    identique("acceptee_a06",
        "quet x <- 1\nquet f <- savir(): x\nx <- 2\nquet g <- savir(): x\ndist(f(), g())\n",
        "1 2\n");
}

#[test]
fn fermetures_refusees() {
    // Lecture d'un nom invisible à la création : l'interpréteur le
    // chercherait chez l'appelant.
    refuse("fermeture_lecture_ulterieure",
        "quet f <- savir(x): x + plus_tard\nquet plus_tard <- 1\ndist(f(1))\n",
        "« <lambda> » lit « plus_tard »");
    refuse("fermeture_lecture_appelant",
        "quet l <- [1]\nsavir g():\n    rendre cartographier(l, savir(x): x + y)\nci fine\nquet y <- 1\ndist(g())\n",
        "Définissez « y » avant de créer la fonction");
    // Fonction imbriquée, ou lambda d'une variable, qui s'appelle elle-même.
    refuse("fermeture_recursive",
        "savir ext():\n    savir fact(n):\n        si n <= 1:\n            rendre 1\n        ci fine\n        rendre n * fact(n - 1)\n\
         ci fine\n    rendre fact(5)\nci fine\ndist(ext())\n",
        "« fact » s'emploie elle-même");
    refuse("lambda_recursive",
        "quet fact <- savir(n): 1 si n <= 1 autrement n * fact(n - 1)\ndist(fact(4))\n",
        "« fact » s'emploie elle-même");
    // Une fonction lit le paramètre d'une lambda qui l'appelle.
    refuse("lecture_parametre_de_lambda",
        "savir lit():\n    rendre x\nci fine\nquet f <- savir(x): lit()\ndist(f(1))\n",
        "Passez « x » en paramètre");
    // Prédéfinie dont le nom est aussi une variable (qui peut contenir une
    // fonction) d'une fonction appelante possible.
    refuse("predefinie_variable_ailleurs",
        "savir g(l):\n    rendre longueur(l)\nci fine\nquet longueur <- savir(x): 0\ndist(g([1]))\n",
        "« g » appelle « longueur »");
    // Fonction employée comme valeur avant sa définition.
    refuse("valeur_avant_definition",
        "quet h <- plus_loin\nsavir plus_loin():\n    rendre 1\nci fine\n",
        "employée comme valeur avant sa définition");
    // Écriture libre dans une fonction qui appelle une valeur : elle peut
    // être rappelée pendant qu'elle s'exécute.
    refuse("ecriture_libre_reentrante",
        "savir ecrit(f):\n    cpt <- 1\n    rendre f()\nci fine\ndist(ecrit(savir(): 2))\n",
        "quet cpt");
    refuse("fonction_remplace_variable_typee",
        "savir f():\n    quet g: entier <- 1\n    savir g():\n        rendre 2\n    ci fine\n    rendre g\nci fine\ndist(f())\n",
        "remplace une variable typée");
}

#[test]
fn fonctions_valeurs_pas_encore_compilees() {
    // Compilé, mais refusé à l'exécution par un message clair, avec la ligne :
    // série du module de mathématiques, partition musicale, prédéfinie pas
    // encore compilée appelée par une variable qui ne contient pas de fonction.
    let fin = " : pas encore prise en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).";
    for (nom, source, quoi, interpreter) in [
        ("somme_serie", "savir f(n):\n    rendre n\nci fine\ndist 1\ndist somme(f, 1, 3)\n",
         "Ligne 5 — la fonction « somme » d'une fonction (série du module de mathématiques)", true),
        // (L'interpréteur affiche la partition dans une fenêtre.)
        ("partition_musicale", "dist 1\ndist partition(\"do ré\", savir(x): x)\n",
         "Ligne 2 — la fonction « partition » d'un texte (partition musicale)", false),
        ("variable_predefinie_non_compilee", "quet f <- savir(): 1\nquet sha256 <- 5\ndist 1\ndist sha256(\"a\")\n",
         "Ligne 4 — la fonction prédéfinie « sha256 »", true),
    ] {
        let d = dossier(nom);
        std::fs::write(d.join("prog.fari"), source).unwrap();
        if interpreter {
            let i = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
            assert_eq!(i.code, Some(0), "[{nom}] l'interpréteur l'exécute : {}", i.erreurs);
        }
        assert!(compiler(&d).status.success(), "[{nom}]");
        if !lancable() {
            continue;
        }
        let n = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(n.sortie, "1\n", "[{nom}]");
        assert_eq!(n.erreurs.trim_end(), format!("✦ Sagrament rompu — [prog.fari] {quoi}{fin}"), "[{nom}]");
        assert_eq!(n.code, Some(1), "[{nom}]");
    }
    // Une variable de ce nom qui contient une fonction est appelée.
    identique("variable_predefinie_non_compilee_fonction",
        "quet sha256 <- savir(t): \"empreinte de \" + t\ndist sha256(\"a\")\n", "empreinte de a\n");
}

// ─── Modules (querre) ─────────────────────────────────────────────────────

/// Écrit `fichiers` (chemin relatif, source) dans un dossier propre au test,
/// puis exécute `principal` interprété et compilé depuis ce dossier.
fn deux_fois_modules(nom: &str, fichiers: &[(&str, &str)], principal: &str) -> Execution {
    let d = dossier(nom);
    for (chemin, source) in fichiers {
        let f = d.join(chemin);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, source).unwrap();
    }
    let interprete = executer(avec_controle(Command::new(FARI).arg(principal).current_dir(&d)));
    let c = compiler_fichier(&d, principal);
    assert!(c.status.success(), "[{nom}] compilation refusée :\n{}", texte(&c.stderr));
    exporter(nom, &d, "egal", &interprete);
    if !lancable() {
        return interprete;
    }
    let natif = executer(avec_controle(natif(d.join(exe("prog"))).current_dir(&d)));
    assert_eq!(natif, interprete, "[{nom}] le programme compilé diffère de l'interpréteur");
    natif
}

fn compiler_fichier(d: &Path, principal: &str) -> Output {
    avec_controle(Command::new(FARI)
        .args(["compiler", principal, "-o", &exe("prog")])
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .current_dir(d))
        .output()
        .unwrap()
}

fn modules_refuses(nom: &str, fichiers: &[(&str, &str)], principal: &str, fragment: &str) {
    let d = dossier(nom);
    for (chemin, source) in fichiers {
        let f = d.join(chemin);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, source).unwrap();
    }
    let c = compiler_fichier(&d, principal);
    let e = texte(&c.stderr);
    assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé ; erreurs : {e}");
    assert!(e.contains(fragment), "[{nom}] message : {e}");
    assert!(!d.join(exe("prog")).exists(), "[{nom}] aucun exécutable ne doit être produit");
}

const MODULE_M: &str = "dist \"m chargé\"\nquet PI <- 3\nquet compteur <- 0\nsavir incr():\n    compteur <- compteur + 1\n    rendre compteur\nci fine\nsavir pair(n):\n    si n = 0:\n        rendre vrai\n    ci fine\n    rendre impair(n - 1)\nci fine\nsavir impair(n):\n    si n = 0:\n        rendre faux\n    ci fine\n    rendre pair(n - 1)\nci fine\nsavir casse():\n    rendre 1 / 0\nci fine\nquet tard <- \"t\"\nsavir lire_tard():\n    rendre tard\nci fine\nsavir changer_tard(v):\n    tard <- v\n    rendre tard\nci fine\n";

#[test]
fn modules_trois_formes() {
    // Exécuté une seule fois ; `comme` partage le module ; `de` et l'import
    // plat copient ; une fonction de module voit son module (récursion
    // mutuelle par `de`).
    let r = deux_fois_modules("modules_formes", &[("m.fari", MODULE_M), ("prog.fari",
        "querre \"m\" comme M\nquerre \"m\" comme N\nquerre pair, lire_tard de \"m\"\ndist(M.PI, N.PI, pair(10), M.impair(7))\ndist(M.incr(), M.incr(), M.compteur)\nM.PI <- 4\ndist(N.PI, M.PI)\ndist(lire_tard(), M.lire_tard())\nM.tard <- \"u\"\ndist(lire_tard(), N.tard)\ndist(M.changer_tard(\"v\"), N.lire_tard(), N.tard)\nquerre \"m\"\ndist(PI, tard, compteur)\nPI <- 10\ndist(M.PI, PI)\nquet g <- M.pair\ndist g(4)\n")], "prog.fari");
    // Comme une fonction du programme, une fonction de module reçoit une
    // copie des variables définies avant elle (`incr`, `lire_tard`).
    assert_eq!(r.sortie, "m chargé\n3 3 vrai vrai\n1 1 0\n4 4\nt t\nt u\nv t u\n4 u 0\n4 10\nvrai\n", "{}", r.erreurs);
    assert_eq!(r.code, Some(0));
}

#[test]
fn modules_a_cote_du_fichier() {
    // `fari sous/prog.fari` : les modules sont cherchés à côté du fichier
    // qui les importe ; un module voit les siens, pas les variables du
    // programme ; deux fichiers peuvent avoir des noms communs.
    let r = deux_fois_modules("modules_chemins", &[
        ("sous/n.fari", "querre \"outils/aide\" comme A\nquet secret <- 7\nquet total <- 1\nsavir aide():\n    rendre \"aide de n\"\nci fine\nsavir f(x):\n    rendre A.double(x) + secret + total\nci fine\n"),
        ("sous/outils/aide.fari", "quet total <- 100\nsavir double(x):\n    rendre 2 * x + total - 100\nci fine\n"),
        ("sous/prog.fari", "quet secret <- 99\nquet total <- 1000\nsavir aide():\n    rendre \"aide du programme\"\nci fine\nquerre f de \"n\"\nquerre \"n\" comme N\ndist(f(1), secret, total, aide(), N.aide(), N.A.double(3))\n"),
    ], "sous/prog.fari");
    assert_eq!(r.sortie, "10 99 1000 aide du programme aide de n 6\n", "{}", r.erreurs);
}

#[test]
fn modules_erreurs() {
    let fichiers: &[(&str, &str)] = &[("m.fari", MODULE_M), ("prog.fari",
        "querre \"m\" comme M\nassaier:\n    dist M.casse()\nsi damno e:\n    dist(\"attrapée :\", e)\nci fine\nassaier:\n    dist M.inconnu\nsi damno e:\n    dist(\"attrapée :\", e)\nci fine\nassaier:\n    dist M.zzz(1)\nsi damno e:\n    dist(\"attrapée :\", e)\nci fine\nassaier:\n    dist M.incr(5)\nsi damno e:\n    dist(\"attrapée :\", e)\nci fine\nassaier:\n    dist M.pair()\nsi damno e:\n    dist(\"attrapée :\", e)\nci fine\ndist M.casse()\n")];
    let r = deux_fois_modules("modules_erreurs", fichiers, "prog.fari");
    assert_eq!(r.sortie, "m chargé\nattrapée : Division par zéro.\nattrapée : Attribut 'inconnu' introuvable.\nattrapée : Méthode ou attribut 'zzz' introuvable sur 'module'.\nattrapée : 'incr' : trop d'arguments (attendu 0, reçu 1).\nattrapée : 'pair' : paramètre 'n' manquant (attendu 1, reçu 0).\n");
    assert_eq!(r.erreurs.trim_end(), "✦ Sagrament rompu — [m.fari] Ligne 21 — Division par zéro.");
    // Erreur pendant l'exécution du module (au premier `querre`).
    let r = deux_fois_modules("modules_erreur_au_chargement", &[
        ("sous/m.fari", "dist \"début\"\nquet x <- [1, 2]\ndist x[5]\n"),
        ("sous/prog.fari", "dist 0\nquerre \"m\"\ndist 1\n"),
    ], "sous/prog.fari");
    assert_eq!((r.sortie.as_str(), r.erreurs.trim_end()), ("0\ndébut\n", "✦ Sagrament rompu — [sous/m.fari] Ligne 3 — Index 5 hors bornes."));
}

#[test]
fn modules_variables_typees() {
    let r = deux_fois_modules("modules_types", &[
        ("m.fari", "quet n: entier <- 1\nsavir double(x: entier) rend entier:\n    rendre 2 * x\nci fine\nn <- double(n)\ndist n\nn <- \"x\"\n"),
        ("prog.fari", "dist 0\nquerre \"m\" comme M\ndist \"jamais\"\n"),
    ], "prog.fari");
    assert_eq!(r.sortie, "0\n2\n");
    assert!(r.erreurs.starts_with("✦ Sagrament rompu — [m.fari] Ligne 7 — "), "{}", r.erreurs);
    let r = deux_fois_modules("modules_types_parametre", &[
        ("m.fari", "savir double(x: entier) rend entier:\n    rendre 2 * x\nci fine\n"),
        ("prog.fari", "querre \"m\" comme M\ndist M.double(4)\ndist M.double(\"a\")\n"),
    ], "prog.fari");
    assert_eq!((r.sortie.as_str(), r.erreurs.trim_end()), ("8\n", "✦ Sagrament rompu — [prog.fari] Ligne 3 — 'double' : argument 'x' — type 'entier' attendu, reçu 'texte' (valeur : a)."));
}

#[test]
fn modules_refuses_ou_impossibles() {
    let m = ("m.fari", "quet x <- 1\nquet n: entier <- 0\nsavir f():\n    rendre x\nci fine\n");
    modules_refuses("modules_absent", &[("prog.fari", "dist 1\nquerre \"absent\"\n")], "prog.fari",
        "✦ Compilation impossible — [prog.fari] Ligne 2 — 'querre': impossible de lire 'absent.fari'.");
    modules_refuses("modules_circulaires", &[
        ("a.fari", "querre \"b\"\n"), ("b.fari", "dist 1\nquerre \"a\"\n"), ("prog.fari", "querre \"a\"\n"),
    ], "prog.fari", "✦ Compilation impossible — [b.fari] Ligne 2 — 'querre': import circulaire (a.fari → b.fari → a.fari).");
    modules_refuses("modules_syntaxe", &[("m.fari", "dist 1\nsi vrai:\n    dist 2\n"), ("prog.fari", "querre \"m\"\n")], "prog.fari",
        "✦ Compilation impossible — [m.fari] Ligne 2 — bloc sans « ci fine »");
    modules_refuses("modules_dans_un_bloc", &[m, ("prog.fari", "si vrai:\n    querre \"m\"\nci fine\n")], "prog.fari",
        "« querre » dans un bloc ou une fonction");
    modules_refuses("modules_valeur", &[m, ("prog.fari", "querre \"m\" comme M\ndist M\n")], "prog.fari",
        "le module « M » employé comme une valeur");
    modules_refuses("modules_type_affecte", &[m, ("prog.fari", "querre \"m\" comme M\nM.n <- 2\n")], "prog.fari",
        "l'affectation « .n » d'une variable typée de module");
    modules_refuses("modules_selection_absente", &[m, ("prog.fari", "querre y de \"m\"\n")], "prog.fari",
        "'querre': 'y' introuvable dans 'm.fari'.");
    // Variable du module définie après la fonction qui l'emploie : la
    // compilation ne la lui donne pas encore (l'interpréteur, si).
    modules_refuses("modules_variable_tardive", &[("m.fari", "savir f():\n    rendre tard\nci fine\nquet tard <- 1\n"), ("prog.fari", "querre \"m\" comme M\ndist M.f()\n")], "prog.fari",
        "[m.fari] Ligne 2 — « f » lit « tard », variable de son module définie après elle (définissez-la avant la fonction) : pas encore pris en charge");
    modules_refuses("modules_affectation_tardive", &[("m.fari", "savir f():\n    tard <- 2\nci fine\nquet tard <- 1\n"), ("prog.fari", "querre \"m\" comme M\nM.f()\n")], "prog.fari",
        "« f » affecte « tard », variable de son module définie après elle");
    // Le module emploierait une variable du programme, qu'il ne voit pas.
    modules_refuses("modules_variable_du_programme", &[("m.fari", "dist secret\n"), ("prog.fari", "quet secret <- 1\nquerre \"m\"\n")], "prog.fari",
        "« secret » n'est pas défini dans « m.fari » : un module ne voit pas les variables du programme qui le charge.");
}

// ─── Programmes refusés ───────────────────────────────────────────────────

#[test]
fn hors_du_sous_ensemble() {
    refuse("archet", "archet C:\n    savir m(soi):\n        rendre 1\n    ci fine\nci fine\n", "« archet »");
    refuse("attribut", "quet l <- [1]\ndist l.x\n", "l'attribut « .x »");
    refuse("affectation_attribut", "quet l <- [1]\nl.x <- 2\n", "l'affectation à l'attribut « .x »");
    refuse("predefinie", "dist sha256(\"a\")\n", "la fonction prédéfinie « sha256 »");
    refuse("predefinie_maths", "dist arrangements(5, 2)\n", "la fonction prédéfinie « arrangements »");
    refuse("predefinie_symbole", "dist √4\n", "la fonction prédéfinie « √ »");
    refuse("defaut_avant_obligatoire", "savir f(a <- 1, b):\n    rendre a\nci fine\ndist f(1, 2)\n", "sans valeur par défaut, après « a »");
    refuse("double", "savir f():\n    rendre 1\nci fine\nsavir f():\n    rendre 2\nci fine\n", "déjà définie");
}

#[test]
fn type_parametre_refuse() {
    // Refusé dès la lecture du programme, dans les deux modes, avec le même message.
    let d = dossier("type_parametre");
    std::fs::write(d.join("prog.fari"), "dist 1\nquet l: liste[nombre] <- [1]\n").unwrap();
    let message = "Ligne 2 — Le type « liste[nombre] » n'est pas encore pris en charge : annotez « liste », sans le type des éléments.";
    let c = compiler(&d);
    let e = texte(&c.stderr);
    assert_eq!(c.status.code(), Some(1), "{e}");
    assert!(e.contains(message), "{e}");
    assert!(!d.join(exe("prog")).exists());
    let i = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert_eq!(i.sortie, "", "rien n'est exécuté");
    assert!(i.erreurs.contains(message), "{}", i.erreurs);
    assert_eq!(i.code, Some(1));
}

#[test]
fn portee_dynamique_refusee() {
    // L'interpréteur chercherait `y` chez l'appelant : refusé.
    refuse("lecture_libre", "savir f():\n    rendre y\nci fine\nsavir g():\n    quet y <- 1\n    rendre f()\nci fine\ndist g()\n", "Passez « y » en paramètre");
    // Appel avant définition.
    refuse("avant_definition", "dist f()\nsavir f():\n    rendre 1\nci fine\n", "avant sa définition");
    refuse("avant_definition_indirect", "savir g():\n    rendre f()\nci fine\ndist g()\nsavir f():\n    rendre 1\nci fine\n", "avant sa définition");
    // Écriture d'un nom qu'une autre fonction lie.
    refuse("ecriture_libre", "savir f():\n    z <- 1\nci fine\nsavir g():\n    quet z <- 0\n    f()\n    rendre z\nci fine\ndist g()\n", "quet z");
    // Condition de boucle qui lirait une variable du corps.
    refuse("condition", "quet n <- 0\nin quant n < 3:\n    quet n <- 5\nci fine\n", "in quant");
    // Le nom d'une fonction ne sert pas de variable.
    refuse("nom_de_fonction", "savir f():\n    rendre 1\nci fine\nquet f <- 2\n", "nom d'une fonction");
    refuse("variable_por_nom_de_fonction", "savir f():\n    rendre 1\nci fine\npor cadhuna f in [1]:\n    dist f\nci fine\n", "nom d'une fonction");
    refuse("variable_comprehension_nom_de_fonction", "savir f():\n    rendre 1\nci fine\ndist [f por cadhuna f in [1]]\n", "nom d'une fonction");
    // La variable d'un `por cadhuna` ou d'une compréhension est vue (et
    // modifiable) par les fonctions appelées pendant le parcours.
    refuse("ecriture_variable_por", "savir f():\n    x <- 1\n    rendre x\nci fine\npor cadhuna x in [5]:\n    dist f()\nci fine\n", "quet x");
    refuse("ecriture_variable_comprehension", "savir f():\n    x <- 1\n    rendre x\nci fine\ndist [f() + x por cadhuna x in [5]]\n", "quet x");
    refuse("lecture_variable_comprehension", "savir g():\n    rendre x\nci fine\ndist [g() por cadhuna x in [1]]\n", "Passez « x » en paramètre");
    refuse("condition_comprehension", "quet n <- 0\nin quant [n por cadhuna n in [1]] != [n]:\n    quet n <- 5\nci fine\n", "in quant");
}

#[test]
fn ecriture_libre_permise() {
    // Nom lié nulle part ailleurs, fonction non récursive : sans effet visible.
    identique("ecriture_permise", "savir f():\n    w <- 5\n    rendre w * 2\nci fine\ndist f()\n", "10\n");
}

// ─── L'exécutable ─────────────────────────────────────────────────────────

/// Types des en-têtes de programme d'un ELF64.
fn segments(elf: &[u8]) -> Vec<u32> {
    let lire = |o: usize, n: usize| -> u64 { elf[o..o + n].iter().rev().fold(0, |a, b| (a << 8) | *b as u64) };
    let (phoff, phentsize, phnum) = (lire(0x20, 8) as usize, lire(0x36, 2) as usize, lire(0x38, 2) as usize);
    (0..phnum).map(|i| lire(phoff + i * phentsize, 4) as u32).collect()
}

/// DLL importées par un exécutable PE32+, en minuscules.
fn dll_importees(pe: &[u8]) -> Vec<String> {
    let u16_ = |a: usize| u16::from_le_bytes([pe[a], pe[a + 1]]) as usize;
    let u32_ = |a: usize| u32::from_le_bytes(pe[a..a + 4].try_into().unwrap()) as usize;
    let coff = u32_(0x3C) + 4;
    let (nb_sections, opt) = (u16_(coff + 2), coff + 20);
    let sections = opt + u16_(coff + 16);
    let position = |rva: usize| {
        (0..nb_sections)
            .map(|i| sections + i * 40)
            .find(|&s| u32_(s + 12) <= rva && rva < u32_(s + 12) + u32_(s + 16))
            .map(|s| rva - u32_(s + 12) + u32_(s + 20))
            .expect("adresse hors des sections")
    };
    let mut dlls = Vec::new();
    let mut descripteur = position(u32_(opt + 112 + 8));
    while u32_(descripteur + 12) != 0 {
        let nom = position(u32_(descripteur + 12));
        let fin = pe[nom..].iter().position(|o| *o == 0).unwrap();
        dlls.push(String::from_utf8_lossy(&pe[nom..nom + fin]).to_lowercase());
        descripteur += 20;
    }
    dlls
}

/// Bibliothèques dont dépend un exécutable Mach-O (`LC_LOAD_DYLIB` et
/// apparentées), et présence d'une signature (`LC_CODE_SIGNATURE`).
fn bibliotheques_macho(o: &[u8]) -> (Vec<String>, bool) {
    let u32_ = |a: usize| u32::from_le_bytes(o[a..a + 4].try_into().unwrap());
    let (mut bibliotheques, mut signe) = (Vec::new(), false);
    let mut a = 32;
    for _ in 0..u32_(16) {
        let (commande, taille) = (u32_(a), u32_(a + 4) as usize);
        match commande {
            // LC_LOAD_DYLIB, LC_LOAD_WEAK_DYLIB, LC_REEXPORT_DYLIB, LC_LOAD_UPWARD_DYLIB
            0xC | 0x8000_0018 | 0x8000_001F | 0x8000_0023 => {
                let nom = a + u32_(a + 8) as usize;
                let fin = o[nom..a + taille].iter().position(|c| *c == 0).unwrap_or(a + taille - nom);
                bibliotheques.push(String::from_utf8_lossy(&o[nom..nom + fin]).into_owned());
            }
            0x1D => signe = true,
            _ => {}
        }
        a += taille;
    }
    (bibliotheques, signe)
}

/// DLL fournie par Windows lui-même.
fn dll_du_systeme(dll: &str) -> bool {
    const SYSTEME: &[&str] = &[
        "kernel32.dll", "ntdll.dll", "msvcrt.dll", "advapi32.dll", "bcrypt.dll", "bcryptprimitives.dll",
        "userenv.dll", "ws2_32.dll", "shell32.dll", "ole32.dll", "user32.dll", "synchronization.dll",
    ];
    SYSTEME.contains(&dll) || dll.starts_with("api-ms-win-")
}

#[test]
fn executable_autonome() {
    let d = dossier("autonome");
    std::fs::write(d.join("prog.fari"), "savir f(n: entier) rend entier:\n    rendre n * 2\nci fine\ndist \"Bonjor {f(21)}\"\n").unwrap();
    assert!(compiler(&d).status.success());
    let attendu = "Bonjor 42\n";
    if windows() {
        // Pas de conteneur vide pour Windows : on vérifie que l'exécutable
        // n'importe que des DLL du système (pas celles de MinGW).
        let pe = std::fs::read(d.join(exe("prog"))).unwrap();
        assert_eq!(&pe[..2], b"MZ");
        assert!(pe.len() < 4 << 20, "exécutable trop gros ({} octets)", pe.len());
        let dlls = dll_importees(&pe);
        assert!(dlls.iter().any(|d| d == "kernel32.dll"), "{dlls:?}");
        for dll in &dlls {
            assert!(dll_du_systeme(dll), "DLL qui n'est pas celle de Windows : {dll} ({dlls:?})");
        }
        if lancable() {
            let o = natif(d.join(exe("prog"))).output().unwrap();
            assert_eq!(texte(&o.stdout), attendu);
        }
        return;
    }
    if macos() {
        // macOS n'admet pas d'exécutable statique : seule la bibliothèque
        // du système (libSystem) est permise. Lancé sur un Mac par la CI.
        let macho = std::fs::read(d.join("prog")).unwrap();
        assert_eq!(macho[..4], 0xFEED_FACF_u32.to_le_bytes());
        let processeur = u32::from_le_bytes(macho[4..8].try_into().unwrap());
        assert_eq!(processeur, if triple().starts_with("aarch64") { 0x0100_000C } else { 0x0100_0007 }, "processeur de l'exécutable");
        assert!(macho.len() < 4 << 20, "exécutable trop gros ({} octets)", macho.len());
        let (bibliotheques, signe) = bibliotheques_macho(&macho);
        assert!(signe, "exécutable sans signature");
        assert!(bibliotheques.iter().any(|b| b == "/usr/lib/libSystem.B.dylib"), "{bibliotheques:?}");
        for b in &bibliotheques {
            assert!(b.starts_with("/usr/lib/") || b.starts_with("/System/Library/"), "bibliothèque hors du système : {b} ({bibliotheques:?})");
        }
        return;
    }
    let elf = std::fs::read(d.join("prog")).unwrap();
    assert_eq!(&elf[..4], b"\x7fELF");
    let machine = u16::from_le_bytes([elf[18], elf[19]]);
    assert_eq!(machine, if triple().starts_with("aarch64") { 183 } else { 62 }, "processeur de l'exécutable");
    // Ni interpréteur de programmes (ld.so) ni bibliothèque partagée.
    assert!(!segments(&elf).contains(&3), "PT_INTERP présent : l'exécutable n'est pas statique");
    assert!(elf.len() < 4 << 20, "exécutable trop gros ({} octets) : l'interpréteur y serait-il ?", elf.len());
    if !lancable() {
        return;
    }

    // Dans un conteneur vide (racine sans aucun fichier) : bubblewrap, ou
    // Docker « FROM scratch ».
    // Avec un émulateur (lui-même statique), il entre dans le conteneur.
    let lanceur = std::env::var_os("FARI_TEST_LANCEUR").filter(|l| !l.is_empty());
    let mut bwrap = Command::new("bwrap");
    bwrap.args(["--unshare-all", "--tmpfs", "/", "--ro-bind"]).arg(d.join("prog")).arg("/prog");
    if let Some(l) = &lanceur {
        bwrap.arg("--ro-bind").arg(l).arg("/lanceur");
    }
    bwrap.args(["--chdir", "/"]);
    if lanceur.is_some() {
        bwrap.arg("/lanceur");
    }
    let bwrap = bwrap.arg("/prog").output();
    match bwrap {
        Ok(o) if o.status.success() => {
            assert_eq!(texte(&o.stdout), attendu);
            return;
        }
        Ok(o) => eprintln!("bwrap indisponible ici : {}", texte(&o.stderr)),
        Err(e) => eprintln!("bwrap absent : {e}"),
    }
    if lanceur.is_some() {
        eprintln!("programme pour un autre processeur : essai Docker sauté");
        return;
    }
    std::fs::write(d.join("Dockerfile"), "FROM scratch\nCOPY prog /prog\nENTRYPOINT [\"/prog\"]\n").unwrap();
    let image = "fari-test-compilation-scratch";
    match Command::new("docker").args(["build", "-q", "-t", image, "."]).current_dir(&d).output() {
        Ok(o) if o.status.success() => {
            let r = Command::new("docker").args(["run", "--rm", "--network", "none", image]).output().unwrap();
            let _ = Command::new("docker").args(["rmi", "-f", image]).output();
            assert!(r.status.success(), "{}", texte(&r.stderr));
            assert_eq!(texte(&r.stdout), attendu);
        }
        // Sur la CI, l'essai doit avoir lieu.
        _ if std::env::var_os("CI").is_some() => panic!("ni bwrap ni Docker utilisables sur la CI"),
        _ => eprintln!("ni bwrap ni Docker utilisables : essai en conteneur vide sauté"),
    }
}

/// Petit serveur HTTP local : sert `fichiers` (chemin → contenu), 404 pour
/// le reste ; rend son adresse et le compteur des demandes.
fn serveur(fichiers: Vec<(String, Vec<u8>)>) -> (String, std::sync::Arc<std::sync::atomic::AtomicU32>) {
    use std::io::Write;
    use std::sync::atomic::{AtomicU32, Ordering};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = format!("http://{}", ecoute.local_addr().unwrap());
    let demandes = std::sync::Arc::new(AtomicU32::new(0));
    let compte = demandes.clone();
    std::thread::spawn(move || {
        for flux in ecoute.incoming() {
            let Ok(mut flux) = flux else { continue };
            let mut lecteur = BufReader::new(flux.try_clone().unwrap());
            let mut demande = String::new();
            let _ = lecteur.read_line(&mut demande);
            loop {
                let mut l = String::new();
                if lecteur.read_line(&mut l).map(|n| n == 0).unwrap_or(true) || l == "\r\n" {
                    break;
                }
            }
            compte.fetch_add(1, Ordering::SeqCst);
            let chemin = demande.split_whitespace().nth(1).unwrap_or("");
            let (statut, corps) = match fichiers.iter().find(|(c, _)| c == chemin) {
                Some((_, o)) => ("200 OK", o.clone()),
                None => ("404 Not Found", b"introuvable".to_vec()),
            };
            let _ = flux.write_all(format!("HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len()).as_bytes());
            let _ = flux.write_all(&corps);
        }
    });
    (adresse, demandes)
}

#[test]
fn socle_telecharge() {
    use sha2::Digest;
    use std::sync::atomic::Ordering;
    // Un fari hors de l'arbre de compilation : pas de socle à côté de lui.
    let d = dossier("socle_telecharge");
    let fari = d.join("fari");
    if std::fs::hard_link(FARI, &fari).is_err() {
        std::fs::copy(FARI, &fari).unwrap();
    }
    // Un programme qui demande la runtime (une liste) : sinon, compilé sans
    // runtime (niveau 4), il n'aurait pas besoin du socle.
    std::fs::write(d.join("prog.fari"), "quet l <- [\"socle venu de la release\"]\ndist l[1]\n").unwrap();
    let socle_octets = std::fs::read(socle()).unwrap();
    let empreinte: String = sha2::Sha256::digest(&socle_octets).iter().map(|o| format!("{o:02x}")).collect();
    let v = env!("CARGO_PKG_VERSION");
    let cible = cible();
    let nom = format!("fari-socle-{cible}");
    let chemin = format!("/v{v}/{nom}");
    let compiler_avec = |source: &str, cache: &Path, sortie: &str| {
        Command::new(&fari)
            .args(["compiler", "prog.fari", "-o", sortie])
            .args(option_cible())
            .env_remove("FARI_SOCLE")
            .env("FARI_SOCLE_SOURCE", source)
            .env("XDG_CACHE_HOME", cache)
            .current_dir(&d)
            .output()
            .unwrap()
    };

    // Téléchargé une fois (socle + empreinte), puis repris du cache.
    let (source, demandes) = serveur(vec![
        (chemin.clone(), socle_octets.clone()),
        (format!("{chemin}.sha256"), format!("{empreinte}  {nom}\n").into_bytes()),
    ]);
    let cache = d.join("cache");
    let o = compiler_avec(&source, &cache, &exe("prog"));
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert!(texte(&o.stderr).contains("Téléchargement du socle"), "{}", texte(&o.stderr));
    if lancable() {
        assert_eq!(texte(&natif(d.join(exe("prog"))).output().unwrap().stdout), "socle venu de la release\n");
    }
    assert_eq!(std::fs::read(cache.join(format!("fari/socles/{v}/{nom}"))).unwrap(), socle_octets);
    assert_eq!(demandes.load(Ordering::SeqCst), 2);
    let o = compiler_avec(&source, &cache, &exe("prog2"));
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert_eq!(demandes.load(Ordering::SeqCst), 2, "le socle gardé doit servir");

    // Empreinte fausse, version pas publiée, fichier qui n'est pas un socle :
    // rien n'est gardé ni produit.
    let (source, _) = serveur(vec![(chemin.clone(), socle_octets.clone()), (format!("{chemin}.sha256"), b"0000".to_vec())]);
    let o = compiler_avec(&source, &d.join("vide1"), "mauvais");
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("empreinte SHA-256") && texte(&o.stderr).contains("--socle"), "{}", texte(&o.stderr));
    let (source, _) = serveur(vec![]);
    let o = compiler_avec(&source, &d.join("vide2"), "mauvais");
    assert!(texte(&o.stderr).contains(&format!("pas de socle de compilation {v} pour {cible}")), "{}", texte(&o.stderr));
    let faux = b"\x7fELF pas un socle".to_vec();
    let e: String = sha2::Sha256::digest(&faux).iter().map(|o| format!("{o:02x}")).collect();
    let (source, _) = serveur(vec![(chemin.clone(), faux), (format!("{chemin}.sha256"), e.into_bytes())]);
    let o = compiler_avec(&source, &d.join("vide3"), "mauvais");
    assert!(texte(&o.stderr).contains("n'est pas un socle"), "{}", texte(&o.stderr));
    assert!(!d.join("mauvais").exists());
    assert!(!d.join("vide3/fari/socles").join(v).join(&nom).exists());
}

#[test]
fn options_de_la_commande() {
    let d = dossier("options");
    std::fs::write(d.join("prog.fari"), "dist 1 + 1\n").unwrap();
    let ir = Command::new(FARI).args(["compiler", "prog.fari", "--ir"]).current_dir(&d).output().unwrap();
    assert!(ir.status.success());
    assert!(texte(&ir.stdout).contains("principale"), "{}", texte(&ir.stdout));
    let cible = Command::new(FARI).args(["compiler", "prog.fari", "--cible", "plan9-x86_64"]).current_dir(&d).output().unwrap();
    assert_eq!(cible.status.code(), Some(2));
    assert!(texte(&cible.stderr).contains("pas encore prise en charge"));
    let sans_socle = Command::new(FARI).args(["compiler", "prog.fari", "--socle", "inexistant"]).current_dir(&d).output().unwrap();
    assert_eq!(sans_socle.status.code(), Some(1));
    // Sans -o : l'exécutable prend le nom du programme (`.exe` pour Windows).
    let c = Command::new(FARI).args(["compiler", "prog.fari"]).args(option_cible()).env("FARI_SOCLE", socle()).current_dir(&d).output().unwrap();
    assert!(c.status.success(), "{}", texte(&c.stderr));
    assert!(d.join(exe("prog")).is_file());
    if lancable() {
        let o = natif(d.join(exe("prog"))).output().unwrap();
        assert_eq!(texte(&o.stdout), "2\n");
    }
}
