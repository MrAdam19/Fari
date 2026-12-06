//! Tests d'intégration des archives zip (`creer_zip`, `lister_zip`,
//! `extraire_zip`). Les archives compressées autrement qu'en deflate
//! (bzip2, xz…) sont fabriquées ici avec la bibliothèque `zip`, puis lues
//! par Fari : tous ces formats sont décodés en Rust, sans bibliothèque C.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Dossier temporaire propre à un test.
fn dossier(nom: &str) -> PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_zip_{}_{}_{}", std::process::id(), id, nom));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(dir: &Path, src: &str) -> (String, String, i32) {
    let f = dir.join("essai.fari");
    std::fs::write(&f, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&f).output().expect("lancement de fari");
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code().unwrap_or(-1),
    )
}

fn binaire() -> Vec<u8> {
    (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect()
}

#[test]
fn creer_lister_extraire() {
    let d = dossier("aller_retour");
    std::fs::write(d.join("a.txt"), "bonjour é ✦\n".repeat(200)).unwrap();
    std::fs::write(d.join("b.bin"), binaire()).unwrap();
    let src = format!(
        "creer_zip(\"{z}\", [\"{a}\", \"{b}\"])\ndist lister_zip(\"{z}\")\nextraire_zip(\"{z}\", \"{o}\")\ndist \"fini\"\n",
        z = d.join("arch.zip").display(),
        a = d.join("a.txt").display(),
        b = d.join("b.bin").display(),
        o = d.join("sortie").display(),
    );
    let (out, err, code) = run(&d, &src);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "[\"a.txt\", \"b.bin\"]\nfini\n");
    assert_eq!(std::fs::read(d.join("sortie/a.txt")).unwrap(), std::fs::read(d.join("a.txt")).unwrap());
    assert_eq!(std::fs::read(d.join("sortie/b.bin")).unwrap(), binaire());
    // L'archive est réellement compressée (deflate).
    let mut archive = zip::ZipArchive::new(std::fs::File::open(d.join("arch.zip")).unwrap()).unwrap();
    let a = archive.by_name("a.txt").unwrap();
    assert_eq!(a.compression(), zip::CompressionMethod::Deflated);
    assert!(a.compressed_size() < a.size() / 4, "{} / {}", a.compressed_size(), a.size());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn formats_decodes_en_rust() {
    let methodes = [
        ("stocke", zip::CompressionMethod::Stored),
        ("deflate", zip::CompressionMethod::Deflated),
        ("bzip2", zip::CompressionMethod::Bzip2),
        ("xz", zip::CompressionMethod::Xz),
    ];
    for (nom, methode) in methodes {
        let d = dossier(nom);
        let chemin = d.join(format!("{nom}.zip"));
        let mut w = zip::ZipWriter::new(std::fs::File::create(&chemin).unwrap());
        let options = zip::write::SimpleFileOptions::default().compression_method(methode);
        w.start_file("texte.txt", options).unwrap();
        w.write_all("Fari, tout en Rust. ".repeat(500).as_bytes()).unwrap();
        w.start_file("dossier/donnees.bin", options).unwrap();
        w.write_all(&binaire()).unwrap();
        w.finish().unwrap();

        let src = format!(
            "dist lister_zip(\"{z}\")\nextraire_zip(\"{z}\", \"{o}\")\n",
            z = chemin.display(),
            o = d.join("sortie").display(),
        );
        let (out, err, code) = run(&d, &src);
        assert_eq!(code, 0, "{nom} : {err}");
        assert_eq!(out, "[\"texte.txt\", \"dossier/donnees.bin\"]\n", "{nom}");
        assert_eq!(std::fs::read_to_string(d.join("sortie/texte.txt")).unwrap(), "Fari, tout en Rust. ".repeat(500), "{nom}");
        assert_eq!(std::fs::read(d.join("sortie/dossier/donnees.bin")).unwrap(), binaire(), "{nom}");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn archive_invalide() {
    let d = dossier("invalide");
    std::fs::write(d.join("faux.zip"), "ceci n'est pas une archive").unwrap();
    let src = format!(
        "assaier:\n    extraire_zip(\"{z}\", \"{o}\")\n    dist \"pas d'erreur\"\nsi damno e:\n    dist \"erreur attrapée\"\nci fine\n",
        z = d.join("faux.zip").display(),
        o = d.join("sortie").display(),
    );
    let (out, err, code) = run(&d, &src);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "erreur attrapée\n");
    let _ = std::fs::remove_dir_all(&d);
}
