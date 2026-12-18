//! Correctifs issus de la revue : cellules réentrantes et `querre`.
use std::process::Command;

fn lancer(nom: &str, src: &str) -> String {
    let f = std::env::temp_dir().join(format!("fari_revue_{}_{nom}.fari", std::process::id()));
    std::fs::write(&f, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&f).output().unwrap();
    let _ = std::fs::remove_file(&f);
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

#[test]
fn modifier_reentrant_signale_une_erreur() {
    for appel in ["c.lire()", "c.ecrire(2)", "c.modifier(savir(y): y)"] {
        let src = format!("quet c <- partage(1)\nquet f <- savir(x): {appel}\nc.modifier(f)\n");
        let sortie = lancer("cellule", &src);
        assert!(sortie.contains("en cours de modification"), "{appel}: {sortie}");
    }
}

/// Comme `lancer`, mais échoue au lieu de se figer si le programme ne finit pas.
fn lancer_borne(nom: &str, src: &str) -> String {
    use std::time::{Duration, Instant};
    let f = std::env::temp_dir().join(format!("fari_revue_{}_{nom}.fari", std::process::id()));
    std::fs::write(&f, src).unwrap();
    let mut enfant = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&f)
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .spawn().unwrap();
    let debut = Instant::now();
    while enfant.try_wait().unwrap().is_none() {
        if debut.elapsed() > Duration::from_secs(10) {
            let _ = enfant.kill();
            let _ = std::fs::remove_file(&f);
            panic!("programme figé :\n{src}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let o = enfant.wait_with_output().unwrap();
    let _ = std::fs::remove_file(&f);
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

#[test]
fn afficher_la_cellule_dans_sa_modifier_ne_fige_pas() {
    for expr in ["dist(c)", "dist(texte(c))", "dist(texte([c]))"] {
        let src = format!("quet c <- partage(1)\nc.modifier(savir(x): {expr})\ndist(c)\n");
        let sortie = lancer_borne("affiche", &src);
        assert!(sortie.contains("Cellule(<en modification>)"), "{expr}: {sortie}");
        // Après `modifier`, la cellule s'affiche de nouveau normalement.
        assert!(sortie.contains("Cellule(nul)"), "{expr}: {sortie}");
    }
}

#[test]
fn querre_mal_forme_signale_la_syntaxe() {
    for src in ["querre a b de \"mod\"", "querre a b", "querre a, de \"mod\""] {
        let sortie = lancer("querre", src);
        assert!(sortie.contains("Syntaxe : querre"), "{src}: {sortie}");
    }
}

#[test]
fn fil_attendu_dans_modifier_ne_fige_pas() {
    // Le fil lit la cellule pendant que `modifier` l'attend : selon qui se met
    // à attendre en premier, l'erreur vient du fil ou de `attendre_fil`.
    for pause in ["", "    attendre(200)\n"] {
        let src = format!(
            "quet c <- partage(1)\nsavir f(x):\n    quet t <- fil(savir(): c.lire())\n{pause}    rendre attendre_fil(t)\nci fine\n\
             assaier:\n    c.modifier(f)\nsi damno e:\n    dist(\"erreur : \" + texte(e))\nci fine\ndist(c.lire())\n"
        );
        let sortie = lancer_borne("fil_attendu", &src);
        assert!(sortie.contains("interblocage"), "{pause:?}: {sortie}");
        // La cellule est intacte et de nouveau utilisable.
        assert!(sortie.trim_end().ends_with('1'), "{pause:?}: {sortie}");
    }
}

#[test]
fn deux_cellules_croisees_sur_deux_fils_ne_figent_pas() {
    let src = "quet a <- partage(0)\nquet b <- partage(0)\n\
        savir un():\n    a.modifier(savir(x): attendre(200) ou b.lire())\nci fine\n\
        savir deux():\n    b.modifier(savir(x): attendre(200) ou a.lire())\nci fine\n\
        quet fils <- [fil(un), fil(deux)]\n\
        por cadhuna f in fils:\n    assaier:\n        attendre_fil(f)\n        dist(\"fini\")\n    si damno e:\n        dist(texte(e))\n    ci fine\nci fine\n";
    let sortie = lancer_borne("croisees", src);
    assert_eq!(sortie.matches("interblocage").count(), 1, "{sortie}");
    assert_eq!(sortie.matches("fini").count(), 1, "{sortie}");
}

#[test]
fn afficher_depuis_un_fil_attendu_ne_fige_pas() {
    let src = "quet c <- partage(1)\nc.modifier(savir(x): attendre_fil(fil(savir(): texte(c))))\ndist(c)\n";
    let sortie = lancer_borne("affiche_fil", src);
    assert!(sortie.contains("Cellule(<en modification>)"), "{sortie}");
}

/// Même chose quand le fil essaie d'afficher la cellule avant que
/// `modifier()` se mette à l'attendre : l'issue ne dépend pas de l'ordre.
#[test]
fn afficher_depuis_un_fil_parti_le_premier_ne_fige_pas() {
    let src = "quet c <- partage(1)\n\
        savir corps(x):\n    quet f <- fil(savir(): texte(c))\n    attendre(200)\n    returnar attendre_fil(f)\nci fine\n\
        c.modifier(corps)\ndist(c)\n";
    let sortie = lancer_borne("affiche_fil_premier", src);
    assert!(sortie.contains("Cellule(<en modification>)"), "{sortie}");
}
