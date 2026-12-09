//! Tests d'intégration des jeux vidéo, sans fenêtre (`FARI_JEU_SANS_FENETRE=1` :
//! rendu logiciel identique à la fenêtre, pas d'écran nécessaire) et son
//! silencieux (`FARI_SON=silencieux`). Les captures sont relues avec
//! `image_charger` / `image_pixel` pour vérifier ce qui est dessiné.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

fn dossier() -> std::path::PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_jeu_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Exécute `src` dans un dossier temporaire ; renvoie (sortie, erreurs, code).
fn run(src: &str) -> (String, String, i32) {
    run_env(src, &[])
}

/// Comme [`run`], avec des variables d'environnement en plus.
fn run_env(src: &str, env: &[(&str, &str)]) -> (String, String, i32) {
    let d = dossier();
    let f = d.join("test.fari");
    std::fs::write(&f, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&f)
        .current_dir(&d)
        .env("FARI_JEU_SANS_FENETRE", "1")
        .env("FARI_SON", "silencieux")
        .env_remove("FARI_JEU_CAPTURE")
        .env_remove("FARI_JEU_IMAGES_MAX")
        .env_remove("FARI_JEU_RENDU")
        .envs(env.iter().copied())
        .output()
        .expect("lancement de fari");
    let _ = std::fs::remove_dir_all(&d);
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn ok(src: &str) -> String {
    let (out, err, code) = run(src);
    assert!(err.is_empty() && code == 0, "erreur (code {code}) :\n{err}\nsortie :\n{out}");
    out
}

#[test]
fn dessin_2d_et_capture() {
    let out = ok(r#"
jeu_ouvrir("t", 100, 80)
in quant jeu_image():
    effacer("noir")
    rectangle(10, 10, 20, 20, "rouge")
    cercle(70, 40, 10, [0, 0, 255])
    ligne(0, 79, 99, 79, "blanc", 3)
    si jeu_image_numero() == 1: jeu_capture("c.png")
    si jeu_image_numero() >= 1: jeu_quitter()
ci fine
quet c <- image_charger("c.png")
dist(image_taille(c))
dist(image_pixel(c, 20, 20))
dist(image_pixel(c, 70, 40))
dist(image_pixel(c, 5, 5))
dist(image_pixel(c, 50, 79))
"#);
    assert_eq!(out, "[100, 80]\n[230, 41, 55, 255]\n[0, 0, 255, 255]\n[0, 0, 0, 255]\n[255, 255, 255, 255]\n");
}

#[test]
fn camera_transformations_et_conversions() {
    let out = ok(r#"
jeu_ouvrir("t", 200, 100)
camera(500, 300, 2)
dist(monde_vers_ecran(500, 300), monde_vers_ecran(510, 300), ecran_vers_monde(100, 50))
camera_aucune()
dist(monde_vers_ecran(10, 20))
jeu_fermer()
"#);
    assert_eq!(out, "[100.0, 50.0] [120.0, 50.0] [500.0, 300.0]\n[10.0, 20.0]\n");
}

#[test]
fn touches_et_souris_simulees() {
    let out = ok(r#"
jeu_ouvrir("t", 100, 100)
quet journal <- []
in quant jeu_image():
    quet n <- jeu_image_numero()
    jeu_simuler_touche("espace", n >= 2 et n <= 4)
    jeu_simuler_souris(30, 40, n == 3)
    si touche_appuyee("espace"): journal.ajouter("appui " + texte(n))
    si touche_relachee("espace"): journal.ajouter("relache " + texte(n))
    si souris_appuyee("gauche"): journal.ajouter("clic " + texte(souris_position()))
    si n >= 6: jeu_quitter()
ci fine
dist(journal)
"#);
    // Une entrée simulée arrive comme une vraie : à l'image suivante.
    assert_eq!(out, "[\"appui 3\", \"clic [30.0, 40.0]\", \"relache 6\"]\n");
}

#[test]
fn geometrie_et_collisions() {
    let out = ok(r#"
dist(collision([0, 0, 10, 10], [5, 5, 10, 10]), collision([0, 0, 10, 10], [10, 0, 5, 5]))
dist(collision({"x": 0, "y": 0, "r": 5}, {"x": 8, "y": 0, "r": 4}))
dist(separation([0, 0, 10, 10], [8, 0, 10, 10]))
dist(vec_longueur([3, 4]), vec_normaliser([0, 5]), arrondir(distance(0, 0, 3, 4), 2))
dist(point_dans([1, 1], [0, 0, 2, 2]), point_dans([3, 1], [0, 0, 2, 2]))
dist(approcher(0, 10, 3), approcher(9, 10, 3), interpoler(0, 10, 0.25))
dist(adoucir("lineaire", 0.5), adoucir("entree_quad", 0.5))
"#);
    assert_eq!(out, "vrai faux\nvrai\n[-2.0, 0.0]\n5.0 [0.0, 1.0] 5.0\nvrai faux\n3.0 10.0 2.5\n0.5 0.25\n");
}

#[test]
fn images_animation_et_decoupe() {
    let out = ok(r#"
jeu_ouvrir("t", 50, 50)
quet planche <- image_creer(4, 2, "noir")
image_definir_pixel(planche, 2, 0, "rouge")
quet cases <- image_decouper(planche, 2, 2)
dist(longueur(cases), image_taille(cases[2]), image_pixel(cases[2], 0, 0))
quet a <- animation(cases, 10)
dist(animation_finie(a))
jeu_fermer()
"#);
    assert_eq!(out, "2 [2, 2] [230, 41, 55, 255]\nfaux\n");
}

#[test]
fn style_declaratif_gravite_sol_et_collisions() {
    let out = ok(r#"
jeu_ouvrir("t", 200, 200)
quet joueur <- objet({"x": 10, "y": 0, "l": 10, "h": 10, "vy": 0, "gravite": 1000, "groupe": "joueur"})
objet({"x": 0, "y": 100, "l": 200, "h": 20, "solide": vrai})
objet({"x": 10, "y": 60, "r": 4, "groupe": "piece"})
quet pieces <- 0
savir ramasser(j, p):
    partout pieces
    pieces +<- 1
    objet_retirer(p)
ci fine
quand_collision("joueur", "piece", ramasser)
in quant jeu_image():
    monde_jouer()
    si jeu_image_numero() >= 90: jeu_quitter()
ci fine
dist(arrondir(joueur["y"], 2), joueur["sur_sol"], pieces, longueur(objets("piece")), longueur(objets()))
"#);
    assert_eq!(out, "90.0 vrai 1 0 2\n");
}

#[test]
fn scenes_empilees_dans_l_ordre() {
    let out = ok(r#"
jeu_ouvrir("t", 100, 100)
quet log <- []
archet Scene:
    savir __init__(soi, nom):
        soi.nom <- nom
    ci fine
    savir entrer(soi):
        log.ajouter("entrer " + soi.nom)
    ci fine
    savir sortir(soi):
        log.ajouter("sortir " + soi.nom)
    ci fine
    savir mettre_a_jour(soi, dt):
        log.ajouter("maj " + soi.nom)
    ci fine
ci fine
scene_changer(nouveau Scene("menu"))
scene_jouer()
scene_changer(nouveau Scene("partie"))
scene_empiler(nouveau Scene("pause"))
scene_jouer()
scene_depiler()
scene_jouer()
dist(log)
dist(scene_courante().nom)
jeu_fermer()
"#);
    assert_eq!(out, "[\"entrer menu\", \"maj menu\", \"sortir menu\", \"entrer partie\", \"entrer pause\", \"maj pause\", \"sortir pause\", \"maj partie\"]\npartie\n");
}

#[test]
fn objets_archets_mis_a_jour_et_dessines() {
    let out = ok(r#"
jeu_ouvrir("t", 60, 60)
archet Carre:
    savir __init__(soi):
        soi.x <- 0
        soi.y <- 20
        soi.l <- 10
        soi.h <- 10
        soi.couleur <- "vert"
    ci fine
    savir mettre_a_jour(soi, dt):
        soi.x <- soi.x + 10
    ci fine
ci fine
quet c <- objet_ajouter(nouveau Carre())
in quant jeu_image():
    effacer("noir")
    monde_jouer()
    si jeu_image_numero() == 3: jeu_capture("o.png")
    si jeu_image_numero() >= 3: jeu_quitter()
ci fine
quet img <- image_charger("o.png")
dist(c.x, image_pixel(img, 35, 25)[2] > 100, image_pixel(img, 5, 25)[2])
"#);
    assert_eq!(out, "30 vrai 0\n");
}

#[test]
fn ecs_systemes_et_destruction() {
    let out = ok(r#"
jeu_ouvrir("t", 100, 100)
de i <- 1 jusques a 3:
    entite({"pos": i * 10, "vit": 1, "vie": i})
ci fine
entite({"pos": 0, "decor": vrai})
savir deplacer(e, dt):
    e["pos"] <- e["pos"] + e["vit"]
ci fine
savir user(e):
    e["vie"] <- e["vie"] - 1
    si e["vie"] <= 0: entite_detruire(e)
ci fine
systeme(["pos", "vit"], deplacer)
systeme("vie", user)
in quant jeu_image():
    systemes_jouer()
    si jeu_image_numero() >= 2: jeu_quitter()
ci fine
dist(longueur(entites()), longueur(requete(["pos"], ["vit"])), mapper(requete("vit"), savir(e): e["pos"]))
"#);
    assert_eq!(out, "2 1 [32]\n");
}

#[test]
fn style_rappels_avec_jeu_lancer() {
    let out = ok(r#"
quet etat <- {"n": 0, "dessins": 0, "charge": faux}
savir charger():
    etat["charge"] <- vrai
ci fine
savir maj(dt):
    etat["n"] <- etat["n"] + 1
    si etat["n"] >= 5: jeu_quitter()
ci fine
savir dessin():
    etat["dessins"] <- etat["dessins"] + 1
    effacer("noir")
ci fine
jeu_lancer("t", 100, 100, {"charger": charger, "mettre_a_jour": maj, "dessiner": dessin})
dist(etat)
"#);
    assert_eq!(out, "{n: 5, dessins: 5, charge: vrai}\n");
}

#[test]
fn rappels_clic_relachement_et_fin() {
    let out = ok(r#"
quet j <- []
savir maj(dt):
    quet n <- jeu_image_numero()
    jeu_simuler_souris(12, 34, n == 2)
    jeu_simuler_touche("a", n == 3)
    si n >= 6: jeu_quitter()
ci fine
savir clic(b, x, y):
    j.ajouter(b + " " + texte(x) + " " + texte(y))
ci fine
savir lache(t):
    j.ajouter("lache " + t)
ci fine
savir fin():
    j.ajouter("fin")
ci fine
jeu_lancer("t", 100, 100, {"mettre_a_jour": maj, "clic": clic, "touche_relachee": lache, "fin": fin})
dist(j)
"#);
    assert_eq!(out, "[\"gauche 12.0 34.0\", \"lache a\", \"fin\"]\n");
    let (_, err, _) = run("savir f(dt): jeu_quitter()\njeu_lancer(\"t\", 10, 10, {\"metre_a_jour\": f})\n");
    assert!(err.contains("rappel « metre_a_jour » inconnu"), "{err}");
}

#[test]
fn son_synthe_sauver_charger_et_voix() {
    let out = ok(r#"
quet s <- son_synthe("saut")
dist(arrondir(son_duree(s), 3))
son_sauver(s, "s.wav")
quet r <- son_charger("s.wav")
dist(arrondir(son_duree(r), 3))
quet m <- son_melodie("do3 mi3 sol3:2", 120)
dist(arrondir(son_duree(m), 3))
quet n <- son_note("la3", 0.25)
dist(arrondir(son_duree(n), 3))
quet v <- son_jouer(r, {"volume": 0.5, "boucle": vrai})
dist(son_en_cours(v))
son_arreter(v)
dist(son_en_cours(v), son_sortie())
"#);
    assert_eq!(out, "0.22\n0.22\n2.0\n0.25\nvrai\nfaux silencieuse (FARI_SON)\n");
}

#[test]
fn manettes_simulees() {
    let out = ok(r#"
jeu_ouvrir("t", 50, 50)
quet j <- []
in quant jeu_image():
    quet n <- jeu_image_numero()
    si n == 2: manette_simuler("a", vrai)
    si n == 3: manette_simuler("a", faux)
    si n == 2: manette_simuler("gauche_x", 1)
    si manette_appuye("a"): j.ajouter("a " + texte(n))
    si manette_relache("croix"): j.ajouter("relache " + texte(n))
    si n >= 4: jeu_quitter()
ci fine
dist(j, manettes(), manette_nom(), manette_stick("gauche"), manette_bouton("a"))
"#);
    assert_eq!(out, "[\"a 2\", \"relache 3\"] [1] Manette simulée [1.0, 0.0] faux\n");
}

#[test]
fn trois_d_profondeur_projection_et_sol() {
    let out = ok(r#"
jeu_ouvrir("t", 120, 80)
ciel("noir")
camera3d([0, 0, 10], [0, 0, 0], {"champ": 40})
dist(monde3d_vers_ecran([0, 0, 0]))
dist(monde3d_vers_ecran([0, 0, 20]))
in quant jeu_image():
    cube([0, 0, -2], 2, "rouge", {"sans_lumiere": vrai})
    cube([0, 0, 0], 1, "bleu", {"sans_lumiere": vrai})
    rectangle(0, 0, 10, 10, [0, 255, 0])
    si jeu_image_numero() == 1: jeu_capture("t.png")
    jeu_quitter()
ci fine
quet img <- image_charger("t.png")
dist(image_pixel(img, 60, 40), image_pixel(img, 60 + 8, 40), image_pixel(img, 2, 2), image_pixel(img, 100, 70))
camera3d([0, 10, 10], [0, 0, 0])
quet p <- ecran_vers_sol(60, 40)
dist(vec_longueur(p) < 0.001)
"#);
    assert_eq!(out, "[60.0, 40.0]\nnul\n[0, 121, 241, 255] [230, 41, 55, 255] [0, 255, 0, 255] [0, 0, 0, 255]\nvrai\n");
}

#[test]
fn trois_d_maillage_cree_et_obj() {
    let out = ok(r#"
ecrire("p.obj", "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n")
quet m <- maillage_charger("p.obj")
dist(m["triangles"], m["min"], m["max"])
quet t <- maillage_creer([[0, 0, 0], [1, 0, 0], [0, 1, 0]], [[1, 2, 3]])
dist(t["triangles"], t["sommets"])
"#);
    assert_eq!(out, "2 [0.0, 0.0, 0.0] [1.0, 1.0, 0.0]\n1 3\n");
}

#[test]
fn interface_bouton_case_curseur() {
    let out = ok(r#"
jeu_ouvrir("t", 300, 200)
quet clics <- 0
quet coche <- faux
quet v <- 0
in quant jeu_image():
    quet n <- jeu_image_numero()
    jeu_simuler_souris(60, 30, n == 2)
    jeu_simuler_touche("tab", n == 5 ou n == 7)
    jeu_simuler_touche("entree", n == 8)
    si ui_bouton("Jouer", 20, 20, 100, 30): clics +<- 1
    coche <- ui_case(coche, "Son", 20, 70)
    v <- ui_curseur(v, 0, 10, 20, 120, 100, {"pas": 1})
    si n >= 10: jeu_quitter()
ci fine
dist(clics, coche, v)
"#);
    assert_eq!(out, "1 vrai 0\n");
}

#[test]
fn erreurs_claires() {
    let (_, err, code) = run("jeu_image()\n");
    assert_ne!(code, 0);
    assert!(err.contains("aucun jeu ouvert"), "{err}");
    let (_, err, _) = run("jeu_ouvrir(\"t\", 10, 10)\ntouche_enfoncee(\"pomme\")\n");
    assert!(err.contains("touche « pomme » inconnue"), "{err}");
    let (_, err, _) = run("son_synthe(\"truc\")\n");
    assert!(err.contains("effet « truc » inconnu"), "{err}");
    let (_, err, _) = run("rectangle(0, 0, 5, 5, \"rouge\")\n");
    assert!(err.contains("rectangle : aucun jeu ouvert"), "{err}");
    let (_, err, _) = run("jeu_ouvrir(\"t\", 10, 10)\ncube(5)\n");
    assert!(err.contains("point [x, y, z] attendu"), "{err}");
    // Un point mal formé est une erreur (et non un blocage : la liste était
    // encore verrouillée quand le message d'erreur la relisait).
    let (_, err, code) = run("rayon_lancer([0, 0], [1, 0], [[5, -1, 2, 2]])\n");
    assert!(code != 0 && err.contains("point [x, y] attendu"), "{err}");
    let (_, err, _) = run("manette_bouton(\"zz\")\n");
    assert!(err.contains("bouton « zz » inconnu"), "{err}");
}

#[test]
fn rendu_choisi_et_option_rendu() {
    // Sans fenêtre, le rendu est toujours « sans_fenetre », quelle que soit l'option.
    let out = ok(r#"
dist(jeu_rendu())
jeu_ouvrir("t", 20, 20, {"rendu": "logiciel"})
dist(jeu_rendu())
jeu_fermer()
jeu_ouvrir("t", 20, 20, {"rendu": "Carte graphique"})
dist(jeu_rendu())
jeu_fermer()
dist(jeu_rendu())
"#);
    assert_eq!(out, "nul\nsans_fenetre\nsans_fenetre\nnul\n");
    let (_, err, code) = run("jeu_ouvrir(\"t\", 10, 10, {\"rendu\": \"magique\"})\n");
    assert!(code != 0 && err.contains("rendu « magique » inconnu"), "{err}");
    let (_, err, code) = run("jeu_ouvrir(\"t\", 10, 10, {\"rendu\": 3})\n");
    assert!(code != 0 && err.contains("l'option rendu attend un texte"), "{err}");
    let (_, err, code) = run_env("jeu_ouvrir(\"t\", 10, 10)\n", &[("FARI_JEU_RENDU", "turbo")]);
    assert!(code != 0 && err.contains("FARI_JEU_RENDU=« turbo » inconnu"), "{err}");
    let (out, err, code) = run_env("jeu_ouvrir(\"t\", 10, 10)\ndist(jeu_rendu())\n", &[("FARI_JEU_RENDU", "processeur")]);
    assert!(code == 0 && err.is_empty() && out == "sans_fenetre\n", "{out}{err}");
}

/// Chaque exemple de `exemples/jeux/` démarre et tourne quelques images sans erreur.
#[test]
fn exemples_de_jeux() {
    let rep = concat!(env!("CARGO_MANIFEST_DIR"), "/exemples/jeux");
    let mut exemples: Vec<_> = std::fs::read_dir(rep).unwrap().filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "fari")).collect();
    exemples.sort();
    assert!(exemples.len() >= 8, "exemples manquants : {exemples:?}");
    for f in exemples {
        let d = dossier();
        let o = Command::new(env!("CARGO_BIN_EXE_fari"))
            .arg(&f)
            .current_dir(&d)
            .env("FARI_JEU_SANS_FENETRE", "1")
            .env("FARI_SON", "silencieux")
            .env("FARI_JEU_IMAGES_MAX", "3")
            .env_remove("FARI_JEU_CAPTURE")
            .output()
            .expect("lancement de fari");
        let _ = std::fs::remove_dir_all(&d);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && err.is_empty(), "{} : {err}", f.display());
    }
}
