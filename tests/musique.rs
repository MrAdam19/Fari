//! Musique : théorie, morceaux, fichiers (MIDI, audio, ABC, LilyPond,
//! MusicXML), partitions, micro et clavier MIDI simulés — de bout en bout,
//! en lançant le binaire `fari` sur de petits programmes.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

fn dossier() -> std::path::PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_musique_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    d
}

/// (sortie, erreurs, succès)
fn lancer_dans(d: &std::path::Path, src: &str, env: &[(&str, &str)]) -> (String, String, bool) {
    let chemin = d.join("essai.fari");
    std::fs::write(&chemin, src).expect("écriture du programme");
    let mut c = Command::new(env!("CARGO_BIN_EXE_fari"));
    c.arg(&chemin).current_dir(d).env("FARI_SON", "silencieux").env("FARI_JEU_SANS_FENETRE", "1").env("FARI_MIDI_ENTREE", "aucun").env("FARI_MICRO", "aucun");
    for (k, v) in env {
        c.env(k, v);
    }
    let sortie = c.output().expect("lancement de fari");
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.success(),
    )
}

/// Lignes affichées ; échoue si le programme échoue.
fn lignes(src: &str) -> Vec<String> {
    let d = dossier();
    let (out, err, ok) = lancer_dans(&d, src, &[]);
    let _ = std::fs::remove_dir_all(&d);
    assert!(ok, "le programme a échoué :\n{src}\n--- erreurs ---\n{err}\n--- sortie ---\n{out}");
    out.lines().map(str::to_string).collect()
}

/// Chaque expression, affichée, donne le texte attendu.
fn verifier(prelude: &str, cas: &[(&str, &str)]) {
    let mut src = String::from(prelude);
    for (expr, _) in cas {
        src.push_str(&format!("\ndist {expr}"));
    }
    let l = lignes(&src);
    assert_eq!(l.len(), cas.len(), "sortie inattendue : {l:?}");
    for ((expr, attendu), obtenu) in cas.iter().zip(&l) {
        assert_eq!(obtenu, attendu, "pour « {expr} »");
    }
}

fn erreur(src: &str) -> String {
    let d = dossier();
    let (out, err, ok) = lancer_dans(&d, src, &[]);
    let _ = std::fs::remove_dir_all(&d);
    assert!(!ok, "le programme aurait dû échouer :\n{src}\n--- sortie ---\n{out}");
    err
}

#[test]
fn theorie() {
    verifier(
        "",
        &[
            ("note(\"la3\")", "la3"),
            ("frequence(\"la3\")", "440.0"),
            ("midi(\"do3\")", "60"),
            ("note(\"mi3\") - note(\"do3\")", "tierce majeure"),
            ("note(\"do3\") + intervalle(\"3M\")", "mi3"),
            ("transposer(\"do3\", \"2M\")", "ré3"),
            ("notes(accord(\"Fa\"))", "[fa, la, do]"),
            ("gamme(\"ré majeur\")", "ré majeur (ré mi fa# sol la si do#)"),
            ("armure(gamme(\"mi majeur\"))", "[fa#, do#, sol#, ré#]"),
            ("identifier_accord([\"do3\", \"mi3\", \"sol3\", \"sib3\"])", "Do7"),
            ("accords_de(gamme(\"do majeur\"))", "[Do, Rém, Mim, Fa, Sol, Lam, Sidim]"),
            ("progression(\"I V vi IV\", \"sol majeur\")", "[Sol, Ré, Mim, Do]"),
            ("chiffrage(accord(\"Sol7\"), gamme(\"do majeur\"))", "V7"),
            ("relative(gamme(\"do majeur\"))", "la mineur (la si do ré mi fa sol)"),
            ("enharmonique(\"do#3\", \"réb3\")", "vrai"),
            ("renverser(accord(\"Do\"), 1)", "Do/Mi"),
            ("est_dans(\"fa#3\", gamme(\"sol majeur\"))", "vrai"),
        ],
    );
}

#[test]
fn morceaux_et_notation() {
    let l = lignes(
        "m <- morceau(\"tempo:100 do3 ré mi do | do ré mi do | mi fa sol:2 |\", \"piano\")\n\
         dist m\ndist m.duree\ndist tonalite(m)\ndist ambitus(m)\ndist transposer(m, \"4J\").notation()\n\
         dist (m * 2).duree\ndist superposer(m, batterie(\"rock\", 3))",
    );
    assert_eq!(
        l,
        vec![
            "morceau (1 piste, 3 mesures, 7.2 s)",
            "7.2",
            "do majeur (do ré mi fa sol la si)",
            "[do3, sol3]",
            "tempo:100",
            "fa3 sol3 la3 fa3 | fa3 sol3 la3 fa3 | la3 sib3 do4:b",
            "14.4",
            "morceau (2 pistes, 3 mesures, 7.2 s)",
        ]
    );
}

#[test]
fn notation_complete_relue() {
    // Nolets, accords, liaisons, articulations, nuances, voix, reprises.
    let l = lignes(
        "m <- morceau(\"tempo:90 mesure:3/4 tonalite:sol_majeur mf sol3:1 la si | 3(do4:c ré mi) ré:2~ | ré:1 [sol3 si ré4]:2@ |\", \"flute\")\n\
         t <- notation(m)\n\
         dist notation(morceau(t)) == t\n\
         dist m.mesure",
    );
    assert_eq!(l, vec!["vrai", "3/4"]);
}

#[test]
fn fichiers_aller_retour() {
    let d = dossier();
    let src = "m <- morceau(\"tempo:100 titre:Frère_Jacques do3 ré mi do | do ré mi do | mi fa sol:2 |\", \"piano\")\n\
               por cadhuna f in [\"f.mid\", \"f.abc\", \"f.ly\", \"f.musicxml\", \"f.mxl\", \"f.txt\"]:\n\
                   enregistrer(m, f)\n\
                   t <- notation(charger_morceau(f))\n\
                   si t.contient(\"do3 ré3 mi3 do3 | do3 ré3 mi3 do3 | mi3 fa3 sol3:b\"):\n\
                       dist(f + \" ok\")\n\
                   altresi:\n\
                       dist(f + \" \" + t)\n\
                   ci fine\n\
               ci fine\n";
    let (out, err, ok) = lancer_dans(&d, src, &[]);
    assert!(ok, "{err}\n{out}");
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(l, vec!["f.mid ok", "f.abc ok", "f.ly ok", "f.musicxml ok", "f.mxl ok", "f.txt ok"], "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn audio_ecrit_et_analyse() {
    let d = dossier();
    let src = "m <- morceau(\"la3:4\", \"flute\")\n\
               por cadhuna f in [\"la.wav\", \"la.flac\", \"la.ogg\"]:\n\
                   enregistrer(m, f)\n\
                   dist(f + \" \" + texte(hauteur_son(f).midi()))\n\
               ci fine\n";
    let (out, err, ok) = lancer_dans(&d, src, &[]);
    assert!(ok, "{err}\n{out}");
    assert_eq!(out.lines().collect::<Vec<_>>(), vec!["la.wav 69", "la.flac 69", "la.ogg 69"]);
    for f in ["la.wav", "la.flac", "la.ogg"] {
        assert!(std::fs::metadata(d.join(f)).unwrap().len() > 10_000, "{f}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn transcription_d_un_enregistrement() {
    let l = lignes(
        "m <- morceau(\"tempo:100 la3:2 do4:1 mi4:1 | sol3:2 r:2 |\", \"flute\")\n\
         dist notation(transcrire(son_de(m), 100))",
    );
    assert_eq!(l, vec!["tempo:100 tonalite:la_mineur", "la3:b do4:n mi4 | sol3:b"]);
}

#[test]
fn partitions_en_fichiers() {
    let d = dossier();
    let src = "m <- morceau(\"tempo:96 mesure:3/4 mf sol3:1 la si | do4:2 si:1 | 3(la:c si do4) ré:2 | sol3:3@ |\", \"violon\")\n\
               m.titre <- \"Petit air\"\n\
               enregistrer(m, \"air.svg\")\n\
               enregistrer(m, \"air.png\")\n\
               partition(m, {\"fichier\": \"air2.png\", \"largeur\": 900})\n\
               dist partition_svg(m).contient(\"<svg\")\n";
    let (out, err, ok) = lancer_dans(&d, src, &[]);
    assert!(ok, "{err}\n{out}");
    assert_eq!(out.trim(), "vrai");
    let svg = std::fs::read_to_string(d.join("air.svg")).unwrap();
    assert!(svg.starts_with("<?xml") || svg.starts_with("<svg"), "{}", &svg[..80.min(svg.len())]);
    assert!(svg.contains("Petit air"));
    for f in ["air.png", "air2.png"] {
        let o = std::fs::read(d.join(f)).unwrap();
        assert_eq!(&o[..8], b"\x89PNG\r\n\x1a\n", "{f}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn micro_simule_par_un_fichier() {
    let d = dossier();
    let (out, err, ok) = lancer_dans(&d, "enregistrer(morceau(\"tempo:100 la3:2 do4:1 mi4:1 | sol3:2 r:2 |\", \"flute\"), \"m.wav\")", &[]);
    assert!(ok, "{err}{out}");
    let src = "dist micro_info()[\"disponible\"]\n\
               dist micro_note(0.5)\n\
               savir pas(i):\n\
                   si i[\"note\"] != nul:\n\
                       dist i[\"note\"]\n\
                       rendre faux\n\
                   ci fine\n\
               ci fine\n\
               dist micro_suivre(pas, {\"duree\": 2})\n\
               s <- micro_enregistrer(1)\n\
               dist arrondir(analyser_son(s)[\"duree\"], 1)\n";
    let (out, err, ok) = lancer_dans(&d, src, &[("FARI_MICRO", "fichier:m.wav")]);
    assert!(ok, "{err}\n{out}");
    assert_eq!(out.lines().collect::<Vec<_>>(), vec!["vrai", "la3", "la3", "1", "1.0"]);
    // Les notes jouées, une fois chacune, au moment où elles se stabilisent.
    let src = "quet entendues <- []\n\
               savir noter(i):\n\
                   si i[\"nouvelle_note\"]:\n\
                       entendues.ajouter(i[\"note\"])\n\
                   ci fine\n\
               ci fine\n\
               micro_suivre(noter, {\"duree\": 3})\n\
               dist entendues\n";
    let (out, err, ok) = lancer_dans(&d, src, &[("FARI_MICRO", "fichier:m.wav")]);
    assert!(ok, "{err}\n{out}");
    assert_eq!(out.trim(), "[la3, do4, mi4, sol3]");
    let (out, err, ok) = lancer_dans(&d, "dist notation(micro_transcrire(10, {\"tempo\": 100}))", &[("FARI_MICRO", "fichier:m.wav")]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("la3:b do4:n mi4 | sol3:b"), "{out}");
    // Sans micro : une erreur claire.
    let (_, err, ok) = lancer_dans(&d, "micro_note()", &[]);
    assert!(!ok && err.contains("micro_note") && err.contains("micro"), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn clavier_midi_simule_par_un_fichier() {
    let d = dossier();
    // do3 puis mi3 joués, puis relâchés ; pédale enfoncée.
    std::fs::write(d.join("jeu.mid.bin"), [0x90u8, 60, 100, 0x90, 64, 80, 0xB0, 64, 127, 0x80, 60, 0, 64, 0]).unwrap();
    let src = "savir voir(e):\n\
                   si e[\"type\"] == \"controle\":\n\
                       dist(e[\"type\"] + \" \" + texte(e[\"numero\"]))\n\
                   altresi:\n\
                       dist(e[\"type\"] + \" \" + texte(e[\"midi\"]))\n\
                   ci fine\n\
               ci fine\n\
               dist midi_ecouter(voir, {\"duree\": 0.3})\n\
               dist clavier_midi(\"piano\", {\"duree\": 0.3})\n";
    let (out, err, ok) = lancer_dans(&d, src, &[("FARI_MIDI_ENTREE", "fichier:jeu.mid.bin")]);
    assert!(ok, "{err}\n{out}");
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(&l[..6], &["note 60", "note 64", "controle 64", "relache 60", "relache 64", "5"], "{out}");
    assert_eq!(l.len(), 7, "{out}");
    assert!(l[6].starts_with("morceau (1 piste"), "{out}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn effets_par_nom_ou_par_dictionnaire() {
    verifier(
        "quet m <- morceau(\"do3 mi sol do4\", \"piano\")
effet(m, \"reverb\")
effet(m, \"echo\", {\"temps\": 0.3, \"retour\": 0.4})
effet(m, {\"nom\": \"filtre\", \"type\": \"passe_haut\", \"frequence\": 400}, \"piano\")",
        &[("longueur(m.effets)", "2"), ("analyser_son(m)[\"duree\"] > 2", "vrai")],
    );
}

#[test]
fn erreurs_claires() {
    assert!(erreur("morceau(\"do3:1 ré mi fa | sol la | si do4 ré mi |\")").contains("incomplète"));
    assert!(erreur("accordeur(\"kazoo\")").contains("instrument inconnu"));
    assert!(erreur("piano(\"piano\", {\"disposition\": \"dvorak\"})").contains("disposition"));
    assert!(erreur("micro_suivre(3)").contains("fonction attendue"));
    assert!(erreur("midi_ecouter(3)").contains("fonction attendue"));
    assert!(erreur("clavier_midi()").contains("clavier_midi"));
}

/// Chaque exemple de `exemples/musique/` tourne sans erreur (sans fenêtre,
/// sans son ; micro et clavier MIDI simulés par des fichiers).
#[test]
fn exemples_de_musique() {
    let rep = concat!(env!("CARGO_MANIFEST_DIR"), "/exemples/musique");
    let mut exemples: Vec<_> = std::fs::read_dir(rep).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "fari")).collect();
    exemples.sort();
    assert!(exemples.len() >= 8, "exemples manquants : {exemples:?}");
    for f in exemples {
        let d = dossier();
        let (_, _, ok) = lancer_dans(&d, "enregistrer(morceau(\"tempo:100 la3:2 do4:1 mi4:1 | sol3:2 r:2 |\", \"flute\"), \"micro.wav\")", &[]);
        assert!(ok);
        std::fs::write(d.join("clavier.bin"), [0x90u8, 60, 100, 0x80, 60, 0]).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_fari"))
            .arg(&f)
            .current_dir(&d)
            .env("FARI_JEU_SANS_FENETRE", "1")
            .env("FARI_SON", "silencieux")
            .env("FARI_MICRO", "fichier:micro.wav")
            .env("FARI_MIDI_ENTREE", "fichier:clavier.bin")
            .output()
            .expect("lancement de fari");
        let _ = std::fs::remove_dir_all(&d);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && err.is_empty(), "{} : {err}", f.display());
    }
}


/// Chaque exemple de `MUSIQUE.md` tourne, et chaque `# → …` est bien ce
/// que la ligne affiche. (Blocs ``` sans langage ; les blocs ```text ne
/// sont que du texte.)
#[test]
fn reference_musique_md() {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/MUSIQUE.md")).expect("MUSIQUE.md");
    let mut blocs: Vec<Vec<&str>> = Vec::new();
    let mut courant: Option<Vec<&str>> = None;
    let mut dans_texte = false;
    for l in doc.lines() {
        if let Some(langue) = l.strip_prefix("```") {
            match (&mut courant, dans_texte) {
                (Some(_), _) => blocs.push(courant.take().unwrap_or_default()),
                (None, true) => dans_texte = false,
                (None, false) if langue.is_empty() => courant = Some(Vec::new()),
                (None, false) => dans_texte = true,
            }
        } else if let Some(b) = &mut courant {
            b.push(l);
        }
    }
    assert!(blocs.len() >= 30, "{} blocs seulement", blocs.len());
    let d = dossier();
    let (_, err, ok) = lancer_dans(&d, "enregistrer(morceau(\"tempo:100 la3:2 do4:1 mi4:1 | sol3:2 r:2 |\", \"flute\"), \"micro.wav\")", &[]);
    assert!(ok, "{err}");
    std::fs::write(d.join("clavier.bin"), [0x90u8, 60, 100, 0x90, 64, 90, 0x80, 60, 0, 0x80, 64, 0]).unwrap();
    let env = [("FARI_MICRO", "fichier:micro.wav"), ("FARI_MIDI_ENTREE", "fichier:clavier.bin")];
    for (k, bloc) in blocs.iter().enumerate() {
        // Un repère avant chaque ligne vérifiée, pour retrouver ce qu'elle affiche.
        let mut prog = String::new();
        let mut attendus: Vec<(usize, String, String)> = Vec::new();
        for (i, l) in bloc.iter().enumerate() {
            if l.trim_start().starts_with("dist ") {
                let retrait = &l[..l.len() - l.trim_start().len()];
                prog.push_str(&format!("{retrait}dire \"⟦{i}⟧\"\n"));
                if let Some(p) = l.find("# → ") {
                    attendus.push((i, l[..p].trim().to_string(), l[p + "# → ".len()..].to_string()));
                }
            }
            prog.push_str(l);
            prog.push('\n');
        }
        let (out, err, ok) = lancer_dans(&d, &prog, &env);
        assert!(ok, "bloc {k} :\n{}\n{err}", bloc.join("\n"));
        let mut sorties: std::collections::HashMap<usize, Vec<&str>> = std::collections::HashMap::new();
        let mut repere = None;
        for l in out.lines() {
            if let Some(i) = l.strip_prefix('⟦').and_then(|r| r.strip_suffix('⟧')).and_then(|n| n.parse::<usize>().ok()) {
                repere = Some(i);
                sorties.entry(i).or_default();
            } else if let Some(i) = repere {
                sorties.entry(i).or_default().push(l);
            }
        }
        for (i, ligne, attendu) in attendus {
            let obtenu = sorties.get(&i).map(|v| v.iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" / ")).unwrap_or_default();
            assert_eq!(obtenu, attendu, "MUSIQUE.md, bloc {k} : « {ligne} »");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
