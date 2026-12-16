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

#[test]
fn querre_mal_forme_signale_la_syntaxe() {
    for src in ["querre a b de \"mod\"", "querre a b", "querre a, de \"mod\""] {
        let sortie = lancer("querre", src);
        assert!(sortie.contains("Syntaxe : querre"), "{src}: {sortie}");
    }
}
