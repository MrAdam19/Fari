//! Sucre syntaxique bareword du Navigateur (Fari-Navigator) et ses gardes.
//!
//! Backend CDP (pur Rust, `headless_chrome`). On ne lance PAS de vrai Chromium :
//! `FARI_NAVIGATOR_CHROME` pointe vers un binaire inexistant, si bien qu'une
//! commande bareword correctement parsée en appel échoue au lancement du
//! navigateur — ce qui prouve qu'elle a été reconnue (et non rejetée par le
//! parseur). Les tests de garde vérifient que les mots-clés restent des variables.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run_env(src: &str, chrome: Option<&str>) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_nav_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).expect("écriture du fichier temporaire");
    let mut cmd = Command::new(exe);
    cmd.arg(&path);
    if let Some(c) = chrome {
        cmd.env("FARI_NAVIGATOR_CHROME", c);
    }
    let output = cmd.output().expect("échec du lancement de fari");
    let _ = std::fs::remove_file(&path);
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

fn assert_out(src: &str, needle: &str) {
    let out = run_env(src, None);
    assert!(
        out.contains(needle),
        "attendu « {} »\n--- source ---\n{}\n--- sortie ---\n{}",
        needle, src, out,
    );
}

/// Binaire Chromium inexistant → le lancement échoue immédiatement.
const NO_CHROME: &str = "/nonexistent/fari-chrome-does-not-exist";

fn assert_reconnu(src: &str) {
    let out = run_env(src, Some(NO_CHROME));
    assert!(
        out.contains("Impossible de lancer le navigateur"),
        "la forme bareword aurait dû être parsée en appel navigateur\n--- source ---\n{}\n--- sortie ---\n{}",
        src, out,
    );
}

// ─── Formes bareword reconnues comme appels navigateur ───────────────────────

#[test]
fn bareword_visita_chaine() {
    assert_reconnu("visita \"http://exemple.invalide\"\n");
}

// ─── Complétude : interaction, requêtes, attentes ────────────────────────────

#[test]
fn bareword_survoler() { assert_reconnu("survoler \"#menu\"\n"); }
#[test]
fn bareword_touche() { assert_reconnu("touche \"Enter\"\n"); }
#[test]
fn bareword_taper() { assert_reconnu("taper \"bonjour\"\n"); }
#[test]
fn bareword_cocher() { assert_reconnu("cocher \"#case\"\n"); }
#[test]
fn bareword_soumettre() { assert_reconnu("soumettre \"#form\"\n"); }
#[test]
fn bareword_selectionner_deux_args() { assert_reconnu("selectionner \"#s\" \"opt\"\n"); }
#[test]
fn bareword_atende_texte() { assert_reconnu("atende_texte \"Bienvenue\"\n"); }

fn verbe_reconnu(src: &str) {
    let out = run_env(src, Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn element_existe_est_un_verbe() { verbe_reconnu("element_existe(\"#x\")\n"); }
#[test]
fn compter_elements_est_un_verbe() { verbe_reconnu("compter_elements(\"a\")\n"); }
#[test]
fn visible_est_un_verbe() { verbe_reconnu("visible(\"#x\")\n"); }
#[test]
fn valeur_est_un_verbe() { verbe_reconnu("valeur(\"#champ\")\n"); }
#[test]
fn html_est_un_verbe() { verbe_reconnu("html(\"#x\")\n"); }
#[test]
fn attribut_est_un_verbe() { verbe_reconnu("attribut(\"#x\", \"href\")\n"); }
#[test]
fn attributs_est_un_verbe() { verbe_reconnu("attributs(\"#x\")\n"); }
#[test]
fn textes_est_un_verbe() { verbe_reconnu("textes(\".item\")\n"); }
#[test]
fn recharger_est_un_verbe() { verbe_reconnu("recharger()\n"); }
#[test]
fn retour_est_un_verbe() { verbe_reconnu("retour()\n"); }
#[test]
fn focaliser_est_un_verbe() { verbe_reconnu("focaliser(\"#champ\")\n"); }
#[test]
fn atende_url_est_un_verbe() { verbe_reconnu("atende_url(\"/page\")\n"); }
#[test]
fn dialogue_est_un_verbe() { verbe_reconnu("dialogue(\"accepter\")\n"); }

#[test]
fn bareword_atende_mot_nu() {
    assert_reconnu("atende cargament\n");
}

#[test]
fn bareword_lit_mot_nu() {
    assert_reconnu("lit titre\n");
}

#[test]
fn bareword_clic_selecteur() {
    assert_reconnu("clic \"#bouton\"\n");
}

#[test]
fn bareword_escriu_deux_arguments() {
    assert_reconnu("escriu \"#champ\" \"un texte avec espaces\"\n");
}

#[test]
fn bareword_captura_chemin() {
    assert_reconnu("captura \"page.png\"\n");
}

// Verbes d'onglets (forme fonction) : bien enregistrés (tentent un lancement).

#[test]
fn onglet_nouveau_est_un_verbe() {
    let out = run_env("onglet_nouveau(\"x\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn onglets_est_un_verbe() {
    let out = run_env("onglets()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn bareword_depausa_deux_arguments() {
    assert_reconnu("depausa \"#f\" \"/tmp/x\"\n");
}

#[test]
fn executa_est_un_verbe() {
    let out = run_env("executa(\"1 + 1\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn requetes_est_un_verbe() {
    let out = run_env("requetes()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn reseau_ecouter_est_un_verbe() {
    let out = run_env("reseau_ecouter()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn cookies_est_un_verbe() {
    let out = run_env("cookies()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn stockage_est_un_verbe() {
    let out = run_env("stockage(\"k\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn desfila_est_un_verbe() {
    let out = run_env("desfila(0, 0)\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn reponse_ecouter_est_un_verbe() {
    let out = run_env("reponse_ecouter()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn reponses_est_un_verbe() {
    let out = run_env("reponses()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn bareword_pdf_chemin() {
    assert_reconnu("pdf \"sortie.pdf\"\n");
}

#[test]
fn bareword_glisser_deux_selecteurs() {
    assert_reconnu("glisser \"#source\" \"#cible\"\n");
}

#[test]
fn bareword_permetre_mot_nu() {
    // Nom valide → passe la validation, tente de lancer le navigateur.
    assert_reconnu("permetre geolocalisation\n");
}

#[test]
fn geolocaliser_est_un_verbe() {
    let out = run_env("geolocaliser(48.85, 2.35)\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn cadres_est_un_verbe() {
    let out = run_env("cadres()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn cadre_executa_est_un_verbe() {
    let out = run_env("cadre_executa(\"#f\", \"1 + 1\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn cadre_lit_est_un_verbe() {
    let out = run_env("cadre_lit(\"#f\", \"#x\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn bareword_bloquer_motif() {
    assert_reconnu("bloquer \"pub.js\"\n");
}

#[test]
fn bareword_rediriger_deux_arguments() {
    assert_reconnu("rediriger \"ancien\" \"nouveau\"\n");
}

#[test]
fn bareword_substituer_deux_arguments() {
    assert_reconnu("substituer \"api\" \"{}\"\n");
}

#[test]
fn atende_cadre_est_un_verbe() {
    let out = run_env("atende_cadre(\"#f\", \"#x\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn pdf_dict_options_est_reconnu() {
    // Dict d'options → verbe reconnu, tente le lancement (validation format OK).
    let out = run_env("pdf(\"x.pdf\", {\"format\": \"A4\", \"paysage\": vrai})\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn pdf_entete_pied_est_reconnu() {
    let out = run_env("pdf(\"x.pdf\", {\"entete\": \"<b>t</b>\", \"pied\": \"<i>p</i>\"})\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn cadre_visita_est_un_verbe() {
    let out = run_env("cadre_visita(\"#f\", \"http://x.invalide\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn emuler_est_un_verbe() {
    let out = run_env("emuler(375, 812, vrai)\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn emuler_reinit_est_un_verbe() {
    let out = run_env("emuler_reinit()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn har_est_un_verbe() {
    let out = run_env("har(\"trafic.har\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn emuler_preset_nomme_est_reconnu() {
    let out = run_env("emuler(\"iPhone 15\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn enregistrer_est_un_verbe() {
    let out = run_env("enregistrer(\"/tmp/frames_fari\", 500)\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn anime_est_un_verbe() {
    let out = run_env("anime(\"/tmp/session_fari.png\", 500)\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn bareword_authentifier_deux_arguments() {
    assert_reconnu("authentifier \"admin\" \"secret\"\n");
}

#[test]
fn emuler_preset_pro_max_est_reconnu() {
    let out = run_env("emuler(\"iPhone 15 Pro Max\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn emuler_preset_paysage_est_reconnu() {
    let out = run_env("emuler(\"iPad paysage\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

// `video` ne lance pas de navigateur : il opère sur des fichiers.
#[test]
fn video_dossier_vide_erreur() {
    let out = run_env("video(\"/nonexistent_fari_frames_xyz\", \"/tmp/x.avi\")\n", None);
    assert!(out.contains("lecture du dossier") || out.contains("aucune image"), "{}", out);
}

// `diff` opère sur des fichiers PNG (pas de navigateur).
#[test]
fn diff_fichier_absent_erreur() {
    let out = run_env("diff(\"/nonexistent_fari_a.png\", \"/nonexistent_fari_b.png\")\n", None);
    assert!(out.contains("lecture de"), "{}", out);
}

#[test]
fn diff_options_dict_parse() {
    // Le 3e argument dict (tolerance/ignorer) est accepté ; échoue à la lecture.
    let out = run_env(
        "diff(\"/nope_a.png\", \"/nope_b.png\", {\"tolerance\": 10, \"ignorer\": [[0, 0, 5, 5]]})\n", None);
    assert!(out.contains("lecture de"), "{}", out);
}

#[test]
fn curseur_est_un_verbe() {
    let out = run_env("curseur(100, 200)\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn curseur_cacher_est_un_verbe() {
    let out = run_env("curseur_cacher()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn curseur_trajet_est_un_verbe() {
    let out = run_env("curseur_trajet([[0, 0], [100, 100]], \"/tmp/fari_trajet\")\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn curseur_trajet_scenarise_est_reconnu() {
    // Étapes dict avec pause/clic.
    let out = run_env(
        "curseur_trajet([{\"point\": [0, 0]}, {\"point\": [50, 50], \"pause\": 3, \"clic\": vrai}], \"/tmp/fari_sc\")\n",
        Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn dom_surligner_est_un_verbe() {
    let out = run_env("dom_surligner([\"0:body\"])\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn dom_instantane_est_un_verbe() {
    let out = run_env("dom_instantane()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

#[test]
fn dom_fantomes_est_un_verbe() {
    let out = run_env("dom_fantomes([{\"cle\": \"1:p\", \"x\": 0, \"y\": 0, \"l\": 5, \"h\": 5}])\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

// `rapport` opère sur des fichiers PNG (pas de navigateur).
#[test]
fn rapport_fichier_absent_erreur() {
    let out = run_env("rapport(\"/tmp/r.html\", \"/nope_a.png\", \"/nope_b.png\")\n", None);
    assert!(out.contains("lecture de"), "{}", out);
}

#[test]
fn dom_structure_est_un_verbe() {
    let out = run_env("dom_structure()\n", Some(NO_CHROME));
    assert!(out.contains("Impossible de lancer le navigateur"), "{}", out);
}

// `montage` et `dom_diff` opèrent sans navigateur.
#[test]
fn montage_dossier_absent_erreur() {
    let out = run_env("montage(\"/tmp/x.avi\", [\"/nonexistent_fari_montage\"])\n", None);
    assert!(out.contains("lecture du dossier"), "{}", out);
}

#[test]
fn dom_diff_detecte_ajout() {
    // dom_diff est une opération pure : b a un élément de plus que a.
    let out = run_env("dist dom_diff([\"0:div\"], [\"0:div\", \"1:p#x\"])\n", None);
    assert!(out.contains("1:p#x") && out.contains("ajouts"), "{}", out);
}

// ─── Validation d'arguments (avant tout lancement de Chromium) ────────────────

#[test]
fn permetre_permission_inconnue() {
    // La validation du nom précède le lancement : pas besoin de Chromium.
    let out = run_env("permetre \"téléportation\"\n", Some(NO_CHROME));
    assert!(out.contains("permission inconnue"), "{}", out);
}

#[test]
fn geolocaliser_sans_argument() {
    let out = run_env("geolocaliser()\n", Some(NO_CHROME));
    assert!(out.contains("latitude requise"), "{}", out);
}

#[test]
fn pdf_format_inconnu() {
    // La validation du format précède le lancement : pas besoin de Chromium.
    let out = run_env("pdf(\"x.pdf\", {\"format\": \"Z9\"})\n", Some(NO_CHROME));
    assert!(out.contains("format papier inconnu"), "{}", out);
}

#[test]
fn emuler_sans_argument() {
    let out = run_env("emuler()\n", Some(NO_CHROME));
    assert!(out.contains("largeur requise"), "{}", out);
}

#[test]
fn emuler_appareil_inconnu() {
    // La validation du preset précède le lancement : pas besoin de Chromium.
    let out = run_env("emuler(\"Nokia 3310\")\n", Some(NO_CHROME));
    assert!(out.contains("appareil inconnu"), "{}", out);
}

// ─── Gardes : les mots-clés restent des identifiants valides ─────────────────

#[test]
fn garde_declaration_variable() {
    // `quet lit <- 5` est une déclaration, pas une commande.
    assert_out("quet lit <- 5\ndist lit\n", "5");
}

#[test]
fn garde_dans_expression() {
    assert_out("quet clic <- 10\ndist clic + 2\n", "12");
}

#[test]
fn garde_reassignation_sans_quet() {
    // `visita <- 9` (avec flèche) est une affectation, pas une commande.
    assert_out("quet visita <- 1\nvisita <- 9\ndist visita\n", "9");
}

#[test]
fn garde_operateur_apres_mot_cle() {
    // `lit + 5` (opérateur juste après) reste une expression, pas une commande.
    assert_out("quet lit <- 2\ndist lit + 5\n", "7");
}
