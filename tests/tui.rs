//! Tests d'intégration de la bibliothèque d'écran plein (`tui_*`), sur un
//! écran virtuel (`tui_ouvrir({"virtuel": vrai, …})`) : le rendu est lu par
//! `tui_contenu()`.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> (String, String, i32) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let f = std::env::temp_dir().join(format!("fari_tui_{}_{}.fari", std::process::id(), id));
    std::fs::write(&f, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&f).output().expect("lancement de fari");
    let _ = std::fs::remove_file(&f);
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code().unwrap_or(-1),
    )
}

/// Ouvre un écran virtuel `l`×`h`, exécute `corps`, affiche le contenu.
fn ecran(l: u32, h: u32, corps: &str) -> String {
    let src = format!(
        "tui_ouvrir({{\"virtuel\": vrai, \"largeur\": {l}, \"hauteur\": {h}}})\n{corps}\ntui_rafraichir()\npor cadhuna ligne in tui_contenu(): dist \"|\" + ligne\n"
    );
    let (out, err, _) = run(&src);
    assert!(err.is_empty(), "{err}");
    out
}

#[test]
fn texte_cadre_et_barre() {
    let out = ecran(20, 5, "tui_cadre(1, 1, 20, 5, \"Fari\", {\"bordure\": \"double\"})\ntui_ecrire(3, 2, \"Salut 日本\", {\"gras\": vrai, \"couleur\": \"#ff0000\"})\ntui_barre(3, 4, 10, 0.5)");
    assert_eq!(out, "|╔═ Fari ═══════════╗\n|║ Salut 日本       ║\n|║                  ║\n|║ █████░░░░░       ║\n|╚══════════════════╝\n");
}

#[test]
fn coupe_aux_bords() {
    let out = ecran(8, 2, "tui_ecrire(5, 1, \"abcdefgh\")\ntui_ecrire(-1, 2, \"xyz\")\ntui_ecrire(1, 9, \"hors\")");
    assert_eq!(out, "|    abcd\n|z\n");
}

#[test]
fn remplir_et_effacer() {
    let out = ecran(6, 3, "tui_remplir(2, 1, 3, 2, \"#\")\ntui_effacer()\ntui_remplir(1, 3, 6, 1, \"-\")");
    assert_eq!(out, "|\n|\n|------\n");
}

#[test]
fn valeurs_rendues() {
    let (out, err, _) = run("dist tui_ouvert()\ndist tui_ouvrir({\"virtuel\": vrai, \"largeur\": 12, \"hauteur\": 3})\ndist tui_taille()\ndist tui_ecrire(1, 1, \"日本x\")\ndist tui_largeur_texte(\"é日\")\ndist tui_ouvert()\ndist tui_touche(10)\ntui_fermer()\ndist tui_ouvert()");
    assert_eq!(out, "faux\n[12, 3]\n[12, 3]\n6\n3\nvrai\nnul\nfaux\n", "{err}");
}

#[test]
fn erreurs() {
    let (_, err, code) = run("tui_ecrire(1, 1, \"x\")");
    assert!(err.contains("l'écran n'est pas ouvert"), "{err}");
    assert_eq!(code, 1);
    let (_, err, _) = run("tui_ouvrir({\"virtuel\": vrai})\ntui_ecrire(1, 1, \"x\", {\"couleur\": \"fuchsia\"})");
    assert!(err.contains("couleur « fuchsia » inconnue"), "{err}");
    let (_, err, _) = run("tui_ouvrir({\"virtuel\": vrai})\ntui_cadre(1, 1, 5, 5, \"\", {\"bordure\": \"zigzag\"})");
    assert!(err.contains("bordure « zigzag » inconnue"), "{err}");
    let (_, err, _) = run("tui_ouvrir({\"virtuel\": vrai})\ntui_ecrire(1, 1, \"x\", {\"clignote\": vrai})");
    assert!(err.contains("style « clignote » inconnu"), "{err}");
    // Sans terminal (sortie redirigée) : erreur claire, pas de terminal cassé.
    let (_, err, _) = run("tui_ouvrir()");
    assert!(err.contains("la sortie n'est pas un terminal"), "{err}");
}
