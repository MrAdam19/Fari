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

/// Le volume vaut aussi pour les fichiers, `son_de` et les morceaux à
/// plusieurs pistes ; sans l'option, rien ne change.
#[test]
fn volume_des_fichiers() {
    let d = dossier();
    let (out, err, ok) = lancer_dans(&d, r#"
quet m <- morceau("tempo:120 do3:1 mi sol do4", "piano")
savir db(x): niveau_son(x)["decibels"]
enregistrer(m, "plein.wav")
enregistrer(m, "un.wav", {"volume": 1})
por cadhuna e in ["wav", "flac", "ogg"]:
    enregistrer(m, "moitie." + e, {"volume": 0.5})
    dist db("moitie." + e) - db("plein.wav")
ci fine
dist db(son_de(m, {"volume": 0.5})) - db("plein.wav")
enregistrer(m, "muet.wav", {"volume": 0})
dist niveau_son("muet.wav")["crete"]
enregistrer(morceau("tempo:120 [do2 sol2 do3 mi sol do4]:2", "saxophone baryton"), "fort.wav", {"volume": 4})
dist niveau_son("fort.wav")["crete"]
quet t <- "tempo:120 do3:1 mi sol do4"
dist db(morceau({"piano": t}, {"volume": 0.5})) - db(morceau({"piano": t}))
dist db(morceau({"piano": {"texte": t, "volume": 1}}, {"volume": 0.5})) - db(morceau({"piano": t}))
"#, &[]);
    assert!(ok, "{err}");
    let v: Vec<f64> = out.lines().map(|l| l.parse().unwrap_or_else(|_| panic!("nombre attendu : {l}"))).collect();
    assert_eq!(v.len(), 8, "{out}");
    for (k, x) in v[..4].iter().enumerate() {
        assert!((-6.4..=-5.6).contains(x), "moitié {k} : {x} dB");
    }
    // Muet (au tramage près), et jamais saturé même quatre fois plus fort.
    assert!(v[4] < 0.001, "{}", v[4]);
    assert!((0.85..=0.901).contains(&v[5]), "{}", v[5]);
    assert!((-6.4..=-5.6).contains(&v[6]), "plusieurs pistes : {} dB", v[6]);
    assert!(v[7].abs() < 0.11, "le volume de la piste l'emporte : {} dB", v[7]);
    assert_eq!(std::fs::read(d.join("plein.wav")).unwrap(), std::fs::read(d.join("un.wav")).unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

/// Une option qui n'existe pas, ou qui ne sert pas à ce format, est refusée
/// au lieu d'être ignorée.
#[test]
fn options_inconnues_refusees() {
    let m = "quet m <- morceau(\"do ré mi\", \"piano\")\n";
    for (src, attendus) in [
        ("jouer(m, {\"volum\": 0.5})", &["jouer : l'option « volum » n'existe pas", "depuis", "Vouliez-vous dire « volume » ?"][..]),
        ("enregistrer(m, \"a.wav\", {\"volum\": 0.5})", &["enregistrer : l'option « volum » n'existe pas", "Vouliez-vous dire « volume » ?"]),
        ("enregistrer(m, \"a.mid\", {\"volume\": 0.5})", &["l'option « volume » ne sert pas pour un fichier .mid (seulement .wav, .flac, .ogg)"]),
        ("enregistrer(m, \"a.flac\", {\"bits\": 24})", &["l'option « bits » ne sert pas pour un fichier .flac (seulement .wav)"]),
        ("enregistrer(m, \"a.png\", {\"titr\": \"x\"})", &["« titr »", "Vouliez-vous dire « titre » ?"]),
        ("enregistrer(m, \"a.xyz\", {\"volume\": 0.5})", &["format « .xyz » inconnu"]),
        ("son_de(m, {\"attendre\": faux})", &["son_de : l'option « attendre »"]),
        ("jouer(m, {\"octave\": 2})", &["jouer : l'option « octave »"]),
        ("morceau(\"do\", {\"tenpo\": 90})", &["morceau : l'option « tenpo »", "Vouliez-vous dire « tempo » ?"]),
        ("morceau({\"flute\": {\"texte\": \"do\", \"volum\": 1}})", &["piste : l'option « volum »"]),
        ("morceau({\"flute\": {\"texte\": \"do\", \"tempo\": 90}})", &["« tempo » se règle sur le morceau entier"]),
        ("morceau(\"do\", {\"style\": \"valse\"})", &["morceau : l'option « style »"]),
        ("accords(\"Do Sol\", {\"stile\": \"valse\"})", &["accords : l'option « stile »", "« style »"]),
        ("batterie(\"rock\", 2, {\"instrument\": \"piano\"})", &["batterie : l'option « instrument »"]),
        ("regler_piste(m, 1, {\"volum\": 1})", &["regler_piste : l'option « volum »"]),
        ("ajouter_piste(m, \"b\", \"do\", {\"tempo\": 90})", &["ajouter_piste : l'option « tempo »"]),
        ("ajouter_note(m, \"do\", 0, 1, {\"fort\": 1})", &["ajouter_note : l'option « fort »"]),
        ("effet(m, \"echo\", {\"tempz\": 0.3})", &["effet « echo » : l'option « tempz »", "« temps »"]),
        ("instrument({\"onde\": \"scie\", \"ataque\": 1})", &["instrument : l'option « ataque »", "« attaque »"]),
        ("instrument({\"oscillateurs\": [{\"ondes\": \"scie\"}]})", &["oscillateur : l'option « ondes »"]),
        ("harmoniser(m, {\"stil\": \"valse\"})", &["harmoniser : l'option « stil »"]),
        ("improviser(\"do majeur\", {\"grain\": 1})", &["improviser : l'option « grain »", "« graine »"]),
        ("humaniser(m, {\"grain\": 1})", &["humaniser : l'option « grain »"]),
        ("partition(m, {\"tempo\": 1})", &["partition : l'option « tempo »"]),
        ("partition_svg(m, {\"fichier\": \"a.svg\"})", &["partition_svg : l'option « fichier »"]),
        ("metronome(90, {\"mesur\": \"3/4\"})", &["metronome : l'option « mesur »", "« mesure »"]),
        ("boucle(\"a\", m, {\"attendre\": vrai})", &["boucle : l'option « attendre »"]),
        ("piano(\"piano\", {\"volum\": 1})", &["piano : l'option « volum »"]),
        ("micro_enregistrer(1, {\"silense\": 1})", &["micro_enregistrer : l'option « silense »"]),
        ("micro_note(1, {\"tempo\": 1})", &["micro_note : l'option « tempo »"]),
        ("accordeur(\"guitare\", {\"diapazon\": 440})", &["accordeur : l'option « diapazon »", "« diapason »"]),
        ("clavier_midi(\"piano\", {\"dure\": 1})", &["clavier_midi : l'option « dure »", "« duree »"]),
        ("transcrire(son_de(m), {\"tenpo\": 1})", &["transcrire : l'option « tenpo »"]),
        ("charger_morceau(\"a.mid\", {\"tempo\": 1})", &["l'option « tempo » ne sert pas pour un fichier .mid (seulement .wav, .flac, .ogg, .mp3)"]),
    ] {
        let e = erreur(&format!("{m}{src}"));
        for a in attendus {
            assert!(e.contains(a), "{src}\n  attendu : {a}\n  obtenu : {e}");
        }
    }
    // Une seule suggestion, lisible, pour une méthode mal écrite.
    let e = erreur(&format!("{m}m.jouerr()"));
    assert!(e.contains("Vouliez-vous dire « .jouer() » ?"), "{e}");
}

/// Les pistes d'une partition se numérotent à partir de 1, comme partout.
#[test]
fn partition_pistes_a_partir_de_un() {
    let m = "quet m <- morceau({\"flute\": \"do4 ré\", \"basse\": \"do2 sol\"})\n";
    let svg = |choix: &str| lignes(&format!("{m}quet s <- partition_svg(m, {{\"pistes\": {choix}, \"noms\": vrai}})\ndist \"flute\" in s\ndist \"basse\" in s"));
    for (choix, attendu) in [("1", ["vrai", "faux"]), ("2", ["faux", "vrai"]), ("[1, 2]", ["vrai", "vrai"]), ("\"basse\"", ["faux", "vrai"])] {
        assert_eq!(svg(choix), attendu, "pistes : {choix}");
    }
    for choix in ["0", "3"] {
        assert!(erreur(&format!("{m}partition_svg(m, {{\"pistes\": {choix}}})")).contains("aucune piste"), "pistes : {choix}");
    }
}

/// Toutes les options, synonymes compris, sont bien acceptées.
#[test]
fn options_connues_acceptees() {
    let d = dossier();
    let (_, err, ok) = lancer_dans(&d, r##"
quet t <- "do3:1 mi"
quet m <- morceau(t, {"instrument": "piano", "octave": 3, "mesure": "4/4", "force": "mf", "volume": 1, "pan": 0.1, "muette": faux, "clé": "sol", "effets": ["echo"], "tempo": 240, "tonalité": "do majeur", "titre": "T", "compositeur": "C", "effets_general": ["reverb"]})
morceau(t, {"son": "piano", "nuance": "p", "panoramique": 0, "muet": faux, "effet": "echo", "bpm": 90, "ton": "do majeur", "auteur": "A", "master": "reverb"})
morceau(m, {"instrument": "flute", "volume": 1, "tempo": 90})
morceau(nul, {"tempo": 90, "titre": "vide"})
morceau({"flute": t, "accords": "Do Sol"}, {"style": "valse", "basse": vrai, "tempo": 240, "volume": 0.5})
morceau({"flute": {"notes": t, "instrument": "violon", "octave": 2, "pan": 0.2, "effets": ["echo"]}, "basse": t}, {"tempo": 240})
accords("Do Sol", {"style": "arpege", "basse": vrai, "instrument": "guitare", "octave": 2, "mesure": "3/4", "tempo": 240, "volume": 0.5})
batterie("rock", 2, {"tempo": 240, "volume": 0.5})
batterie("rock", {"fois": 2})
batterie({"gc": "x...x..."}, {"pas": 1/4, "repetitions": 2})
batterie({"gc": "x...x..."}, {"grille": 1/4})
batterie("gc ch cc ch", {"mesures": 2, "nuance": "f"})
ajouter_piste(m, "b", t, {"instrument": "basse", "octave": 2, "volume": 0.5})
ajouter_piste(m, "c", m, {"instrument": "basse", "pan": 0.5})
ajouter_note(m, "do3", 0, 1, {"force": 0.5, "piste": "b"})
regler_piste(m, "b", {"instrument": "flute", "nom": "x", "volume": 0.5, "pan": 0, "muette": faux, "cle": "fa", "effets": ["echo"]})
harmoniser(m, "do majeur", {"style": "plaque", "instrument": "orgue", "pas": 2})
harmoniser(m, {"ton": "do majeur", "rythme_harmonique": 2})
improviser("do majeur", {"mesures": 2, "mesure": "3/4", "rythme": "simple", "octave": 3, "instrument": "flute", "tempo": 90, "graine": 1})
humaniser(m, {"temps": 0.01, "force": 0.1, "graine": 2})
humaniser(m, {"écart": 0.01})
instrument({"nom": "a", "onde": "scie", "unisson": 3, "etalement": 10, "bruit": 0.1, "attaque": 0.1, "déclin": 0.1, "maintien": 0.5, "relachement": 0.1, "filtre": 900, "type_filtre": "passe_haut", "resonance": 0.2, "ouverture": 1, "suivi_clavier": 0.5, "vibrato": 5, "vitesse_vibrato": 5, "tremolo": 0.1, "vitesse_tremolo": 4, "volume": 1, "octave": 0, "programme": 80, "effets": ["echo"]})
instrument({"modele": "piano", "forme": "carre", "decroissance": 0.1, "sustain": 0.5, "release": 0.1, "coupure": 900, "env_filtre": 1, "suivi": 0.5, "gain": 1, "desaccord": 4})
instrument({"oscillateurs": [{"onde": "scie", "rapport": 1, "désaccord": 4, "niveau": 1}, {"octave": 2, "volume": 0.5}]})
por cadhuna paire in [
    ["reverb", {"taille": 0.5, "amortissement": 0.5, "largeur": 1, "predelai": 0, "melange": 0.2}], ["reverb", {"pièce": 0.5, "amorti": 0.5, "pré-délai": 0, "mix": 0.2}],
    ["echo", {"temps": 0.2, "retour": 0.3, "ping_pong": vrai, "filtre": 4000, "quantite": 0.3}], ["echo", {"noires": 1, "feedback": 0.3, "coupure": 900}], ["echo", {"duree": 0.2, "repetitions": 0.3}],
    ["chorus", {"vitesse": 1, "profondeur": 1, "melange": 0.1}], ["flanger", {"frequence": 1, "profondeur": 1, "retour": 0.1, "melange": 0.1}], ["phaser", {"vitesse": 1, "profondeur": 1, "retour": 0.1, "melange": 0.1}],
    ["saturation", {"gain": 2, "tonalite": 4000, "melange": 0.5}], ["saturation", {"drive": 2, "coupure": 900}], ["compresseur", {"seuil": -10, "rapport": 2, "attaque": 0.1, "relachement": 0.1, "gain": 1}], ["compresseur", {"ratio": 2, "compensation": 1}],
    ["filtre", {"type": "passe_haut", "coupure": 900, "resonance": 0.1, "vitesse": 1, "profondeur": 1}], ["filtre", {"passe_haut": vrai, "frequence": 900}], ["wah", {"coupure": 900, "resonance": 0.1, "vitesse": 1, "profondeur": 1}],
    ["egaliseur", {"graves": 1, "mediums": 1, "aigus": 1}], ["egaliseur", {"basses": 1, "medium": 1}], ["tremolo", {"vitesse": 1, "profondeur": 1}], ["auto_pan", {"frequence": 1, "profondeur": 1}],
    ["bitcrusher", {"bits": 8, "reduction": 2, "melange": 0.5}], ["limiteur", {"seuil": -1}], ["gain", {"db": 1}], ["volume", {"decibels": 1}]
]:
    effet(m, paire[1], paire[2])
ci fine
quet c <- morceau("tempo:960 do3", "piano")
jouer(c, {"instrument": "flute", "tempo": 960, "volume": 0.5, "depuis": 0, "attendre": vrai, "normaliser": faux})
jouer(c, {"position": 0})
jouer("do3", {"son": "flute", "octave": 3, "mesure": "4/4", "nuance": "p", "tempo": 960})
son_de(c, {"instrument": "flute", "tempo": 960, "volume": 0.5, "normaliser": faux})
metronome(1900, 1, {"mesure": "3/4", "volume": 0.5, "attendre": vrai})
dist metronome(90, {"mesure": "3/4", "morceau": vrai})
enregistrer(c, "a.wav", {"bits": 24, "volume": 0.5, "normaliser": faux})
enregistrer(c, "a.ogg", {"qualité": 0.3, "volume": 0.5})
quet p <- {"titre": "T", "compositeur": "C", "pistes": [1], "mesures": [1, 1], "largeur": 800, "echelle": 1, "espacement": 1, "interligne": 8, "piano": faux, "accords": vrai, "paroles": vrai, "nuances": vrai, "numeros": vrai, "noms": vrai, "anglais": vrai, "couleur": "noir", "fond": "blanc", "page": vrai}
enregistrer(c, "a.png", p)
enregistrer(c, "a.svg", {"auteur": "C", "piste": 1, "de": 1, "jusqua": 1, "zoom": 1, "taille": 8, "grille": faux, "notation_anglaise": vrai})
partition_svg(c, p)
partition_svg("do ré", {"instrument": "flute", "octave": 4, "titre": "T"})
partition(c, {"fichier": "b.png", "echelle": 1})
transcrire("a.wav", {"tempo": 120, "instrument": "flute"})
charger_morceau("a.wav", {"tempo": 120})
"##, &[]);
    let _ = std::fs::remove_dir_all(&d);
    assert!(ok, "{err}");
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
