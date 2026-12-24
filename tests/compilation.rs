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
use std::sync::OnceLock;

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

/// Compile `prog.fari` dans `d` ; rend la sortie de `fari compiler`.
fn compiler(d: &Path) -> Output {
    Command::new(FARI)
        .args(["compiler", "prog.fari", "-o", &exe("prog")])
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .current_dir(d)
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
fn deux_fois(nom: &str, source: &str) -> Execution {
    let d = dossier(nom);
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    let c = compiler(&d);
    assert!(c.status.success(), "[{nom}] compilation refusée :\n{}", texte(&c.stderr));
    exporter(nom, &d, "egal", &interprete);
    if !lancable() {
        return interprete;
    }
    let natif = executer(natif(d.join(exe("prog"))).current_dir(&d));
    assert_eq!(natif, interprete, "[{nom}] le programme compilé diffère de l'interpréteur");
    natif
}

/// Avec `FARI_TEST_EXPORT` : copie l'exécutable et ce qu'il doit produire,
/// pour un essai ailleurs. `genre` : « egal » (sortie, erreurs et code de
/// retour identiques à ceux de l'interpréteur), « pile » (pile épuisée :
/// la sortie, puis le message de Rust et un arrêt anormal) ou « tuyau »
/// (sortie fermée après la première ligne : code 141, aucune erreur).
fn exporter(nom: &str, d: &Path, genre: &str, attendu: &Execution) {
    let Some(dossier) = std::env::var_os("FARI_TEST_EXPORT").filter(|e| !e.is_empty()) else { return };
    let dossier = PathBuf::from(dossier);
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::copy(d.join(exe("prog")), dossier.join(exe(nom))).unwrap();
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

// ─── Programmes refusés ───────────────────────────────────────────────────

#[test]
fn hors_du_sous_ensemble() {
    refuse("liste", "quet l <- [1, 2]\n", "les listes");
    refuse("predefinie", "dist longor(\"abc\")\n", "longor");
    refuse("por_cadhuna", "por cadhuna x in [1]:\n    dist x\nci fine\n", "por cadhuna");
    refuse("fonction_imbriquee", "savir f():\n    savir g():\n        rendre 1\n    ci fine\nci fine\n", "niveau principal");
    refuse("defaut", "savir f(a <- 1):\n    rendre a\nci fine\n", "par défaut");
    refuse("double", "savir f():\n    rendre 1\nci fine\nsavir f():\n    rendre 2\nci fine\n", "déjà définie");
}

#[test]
fn type_parametre_refuse() {
    // Refusé dès la lecture du programme, dans les deux modes, avec le même message.
    let d = dossier("type_parametre");
    std::fs::write(d.join("prog.fari"), "dist 1\nquet l: liste[entier] <- [1]\n").unwrap();
    let message = "Ligne 2 — Le type « liste[entier] » n'est pas encore pris en charge : annotez « liste », sans le type des éléments.";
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
    std::fs::write(d.join("prog.fari"), "dist \"socle venu de la release\"\n").unwrap();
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
