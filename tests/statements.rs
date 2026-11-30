//! Instructions que le parser ligne par ligne (avant 2.26) lisait de travers,
//! vérifiées de bout en bout (lecture puis exécution).

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_stmt_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).expect("écriture du fichier temporaire");
    let out = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&path).output().expect("échec du lancement de fari");
    let _ = std::fs::remove_file(&path);
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

#[track_caller]
fn sortie(src: &str, attendu: &[&str]) {
    let out = run(src);
    assert_eq!(out.lines().collect::<Vec<_>>(), attendu, "source :\n{src}");
}

#[track_caller]
fn erreur(src: &str, morceau: &str) {
    let out = run(src);
    assert!(out.contains("Sagrament rompu") && out.contains(morceau), "source :\n{src}\nsortie :\n{out}");
}

#[test]
fn si_sur_une_ligne_puis_altresi_dans_une_fonction() {
    sortie("savir f(n):\n  si n > 0: dist(\"plus\")\n  altresi:\n    dist(\"moins\")\n  ci fine\n  dist(\"fin\")\nci fine\nf(1)\nf(-1)\n",
           &["plus", "fin", "moins", "fin"]);
    sortie("quet n <- 2\nsi n = 1: dist(\"un\")\naltresi si n = 2: dist(\"deux\")\naltresi: dist(\"autre\")\n", &["deux"]);
}

#[test]
fn en_tete_sans_deux_points_avec_un_deux_points_dans_un_texte() {
    sortie("quet d <- {\"a:b\": 2}\nin quant d[\"a:b\"] > 0\n  si d[\"a:b\"] = 2\n    dist(\"deux\")\n  ci fine\n  d[\"a:b\"] -<- 1\nci fine\ndist(\"fin\")\n",
           &["deux", "fin"]);
}

#[test]
fn corps_sur_une_ligne_pour_toutes_les_boucles() {
    sortie("por cadhuna x in [1, 2]: dist(x)\nde i <- 3 jusques a 4: dist(i)\nquet n <- 0\nin quant n < 2: n +<- 1\ndist(n)\n",
           &["1", "2", "3", "4", "2"]);
}

#[test]
fn si_imbrique_en_tete_de_bloc() {
    sortie("quet a <- vrai\nquet b <- faux\nsi a: si b:\n  dist(\"non\")\nci fine\ndist(\"fin\")\n", &["fin"]);
}

#[test]
fn erreur_attrapee_sur_une_ligne() {
    sortie("assaier:\n  lever \"oups\"\nsi damno e: dist(\"attrapé\")\nfinalement: dist(\"enfin\")\nci fine\n", &["attrapé", "enfin"]);
}

#[test]
fn lambda_a_bloc_renvoyee() {
    sortie("savir fabrique(n):\n  returnar savir(x):\n    quet r <- x * n\n    returnar r\n  ci fine\nci fine\nquet f <- fabrique(3)\ndist(f(14))\n", &["42"]);
}

#[test]
fn selon_avec_autrement_sur_une_ligne_apres_un_bloc() {
    sortie("quet x <- 9\nselon x:\n  cas 1:\n    dist(\"un\")\n  autrement: dist(\"autre\")\nci fine\n", &["autre"]);
}

#[test]
fn mots_cles_comme_variables() {
    sortie("pas <- 2\nselon <- 3\ndist(pas + selon)\n", &["5"]);
}

#[test]
fn texte_sur_plusieurs_lignes_entre_parentheses() {
    sortie("dist(\"un\n   deux\",\n  3)\n", &["un deux 3"]);
}

#[test]
fn commande_finissant_par_une_barre() {
    // L'erreur (aucun navigateur) vient de la ligne 1 ; la ligne 2 n'est pas avalée.
    let src = "assaier:\n  visita nimporte:quoi/\nsi damno e:\n  dist(\"ko\")\nci fine\ndist(\"suite\")\n";
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_cmd_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&path)
        .env("FARI_NAVIGATOR_CHROME", "/chemin/inexistant/chrome").output().unwrap();
    let _ = std::fs::remove_file(&path);
    let out = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.lines().last() == Some("suite"), "{out}");
}

#[test]
fn erreurs_expliquees() {
    erreur("quet x: entier <- 5\n", "Syntaxe : quet");
    erreur("f(1) <- 2\n", "Cible d'affectation invalide");
    erreur("archet A(B):\nci fine\n", "inattendu");
    erreur("selon 1:\n  dist 1\nci fine\n", "« cas »");
    erreur("altresi:\n  dist 1\nci fine\n", "sans « si »");
}

#[test]
fn blocs_tres_imbriques_refuses_sans_plantage() {
    erreur(&"si vrai:\n".repeat(5000), "trop profondément imbriquée");
}
