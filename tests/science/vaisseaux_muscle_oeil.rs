//! Médecine, lot 17 : vaisseaux, muscle, œil. Exemples publiés (OpenStax,
//! cours HST.542J du MIT, Hill 1938 d'après Seow 2013, Gordon et al. 1966),
//! puis valeurs calculées à part : intégration du profil de vitesse, dérivée
//! de la loi de Laplace, tracé de rayons.

use super::{erreur, lignes, une};

fn valeurs(prepare: &str, appel: &str, champs: &[&str]) -> Vec<String> {
    let lus: Vec<String> = champs.iter().map(|c| format!("dist r[\"{c}\"]")).collect();
    lignes(&format!("{prepare}\nquet r <- {appel}\n{}", lus.join("\n")))
}

fn contient(src: &str, attendus: &[&str]) {
    let e = erreur(&format!("dist {src}"));
    for a in attendus {
        assert!(e.contains(a), "{src} : « {a} » absent de\n{e}");
    }
}

// ─── Écoulement (Poiseuille) ─────────────────────────────────────────────

#[test]
fn ecoulement_exemples_d_openstax() {
    // 12.8 et 12.9 : aiguille de 0.150 mm ; 1.62×10⁴ − 1.066×10³ Pa, Re = 523.
    let aiguille = "ecoulement_vaisseau({\"rayon\": 0.150 mm, \"longueur\": 2.50 cm, \"viscosite\": 1.00 mPa·s, \"debit\": 0.120 cm³/s, \"masse_volumique\": 1025 kg/m³})";
    assert_eq!(valeurs("", aiguille, &["difference_pression", "vitesse_moyenne", "vitesse_max", "reynolds"]), ["113.2 mmHg", "169.8 cm/s", "339.5 cm/s", "522.0"]);
    assert_eq!(une(&format!("({aiguille}[\"difference_pression\"] en kPa).chiffres(4)")), "15.09 kPa");
    // 12.7 : à différence de pression égale, un débit réduit de moitié
    // correspond à un rayon multiplié par 0.841.
    let rayon = |debit: &str| format!("ecoulement_vaisseau({{\"longueur\": 5 cm, \"viscosite\": 3 mPa·s, \"debit\": {debit}, \"difference_pression\": 1 mmHg}})[\"rayon\"]");
    assert_eq!(une(&format!("arrondir({} / {}, 4)", rayon("30 mL/min"), rayon("60 mL/min"))), "0.8409");
}

#[test]
fn ecoulement_dans_une_artere() {
    let champs = ["rayon", "debit", "difference_pression", "resistance", "vitesse_moyenne", "vitesse_max", "cisaillement", "taux_cisaillement"];
    assert_eq!(valeurs("", "ecoulement_vaisseau({\"rayon\": 3 mm, \"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s, \"debit\": 300 mL/min})", &champs), ["3 mm", "300 mL/min", "0.4127 mmHg", "1.376 mmHg·min/L", "17.68 cm/s", "35.37 cm/s", "0.8252 Pa", "235.8 s⁻¹"]);
    // Depuis la pression, et avec un diamètre.
    assert_eq!(valeurs("", "ecoulement_vaisseau({\"diametre\": 4 mm, \"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s, \"difference_pression\": 2 mmHg})", &champs), ["2 mm", "287.2 mL/min", "2 mmHg", "6.964 mmHg·min/L", "38.09 cm/s", "76.18 cm/s", "2.666 Pa", "761.8 s⁻¹"]);
    // Le rayon qui manque.
    assert_eq!(valeurs("", "ecoulement_vaisseau({\"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s, \"debit\": 5 mL/s, \"difference_pression\": 1 mmHg})", &["rayon", "remarques"]), ["2.404 mm", "[]"]);
    // Sans masse volumique, pas de nombre de Reynolds.
    contient("ecoulement_vaisseau({\"rayon\": 3 mm, \"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s, \"debit\": 5 mL/s})[\"reynolds\"]", &["reynolds"]);
}

#[test]
fn ecoulement_limites_dites() {
    let remarques = |donnees: &str| une(&format!("ecoulement_vaisseau({{{donnees}}})[\"remarques\"]"));
    // Artériole : trop étroite pour que la viscosité du sang soit fixe.
    let r = remarques("\"rayon\": 15 µm, \"longueur\": 1 mm, \"viscosite\": 3.5 mPa·s, \"difference_pression\": 30 mmHg");
    assert!(r.contains("0.5 mm") && r.contains("sang"), "{r}");
    // Aorte : Reynolds 1125, vitesse établie après 182.8 cm, cœur à 1.2 Hz.
    let aorte = "\"rayon\": 12.5 mm, \"longueur\": 40 cm, \"viscosite\": 4 mPa·s, \"debit\": 5 L/min, \"masse_volumique\": 1060 kg/m³, \"frequence\": 1.2 Hz";
    assert_eq!(valeurs("", &format!("ecoulement_vaisseau({{{aorte}}})"), &["reynolds", "longueur_entree", "womersley"]), ["1125", "182.8 cm", "17.67"]);
    let r = remarques(aorte);
    assert!(r.contains("100 s⁻¹") && r.contains("182.8 cm") && r.contains("1.000 mm"), "{r}");
    assert!(!r.contains("turbulent"), "{r}");
    let r = remarques("\"rayon\": 12.5 mm, \"longueur\": 40 cm, \"viscosite\": 3.5 mPa·s, \"debit\": 24 L/min, \"masse_volumique\": 1060 kg/m³");
    assert!(r.contains("turbulent") && r.contains("2000"), "{r}");
    // Cours du MIT, tableau 5 : aorte ascendante de chien, 2 Hz : α = 13.2.
    assert_eq!(une("ecoulement_vaisseau({\"diametre\": 1.5 cm, \"longueur\": 5 cm, \"viscosite\": 4 mPa·s, \"debit\": 35 mL/s, \"masse_volumique\": 1000 kg/m³, \"frequence\": 2 Hz})[\"womersley\"].chiffres(3)"), "13.3");
}

#[test]
fn ecoulement_incertitude() {
    // Débit en r⁴ : 1 % sur le rayon, 4 % sur le débit.
    assert_eq!(une("ecoulement_vaisseau({\"rayon\": 2.00 +/- 0.02 mm, \"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s, \"difference_pression\": 2 mmHg})[\"debit\"]"), "(287 ± 11) mL/min");
}

#[test]
fn ecoulement_refuse() {
    let base = "\"longueur\": 10 cm, \"viscosite\": 3.5 mPa·s";
    contient(&format!("ecoulement_vaisseau({{{base}, \"rayon\": 3 mm}})"), &["deux des trois", "rayon", "debit", "difference_pression"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"rayon\": 3 mm, \"debit\": 5 mL/s, \"difference_pression\": 2 mmHg}})"), &["deux des trois"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"rayon\": 3 mm, \"diametre\": 6 mm, \"debit\": 5 mL/s}})"), &["rayon", "diametre", "l'un ou l'autre"]);
    contient("ecoulement_vaisseau({\"rayon\": 3 mm, \"longueur\": 10 cm, \"debit\": 5 mL/s})", &["« viscosite » manque", "ecoulement_vaisseau({"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"rayon\": 3, \"debit\": 5 mL/s}})"), &["rayon", "unité"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"rayon\": 3 m, \"debit\": 5 mL/s}})"), &["3 mm ?"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"rayon\": 3 mm, \"debit\": 5 mL/s, \"frequence\": 1 Hz}})"), &["frequence", "masse_volumique"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"debit\": 5 mL/s, \"difference_pression\": 0 mmHg}})"), &["rayon", "indéfini"]);
    contient(&format!("ecoulement_vaisseau({{{base}, \"debit\": 0 mL/s, \"difference_pression\": 2 mmHg}})"), &["rayon", "indéfini"]);
    contient("ecoulement_vaisseau(3 mm)", &["données nommées", "ecoulement_vaisseau({"]);
}

// ─── Onde de pouls ───────────────────────────────────────────────────────

#[test]
fn onde_pouls_moens_korteweg() {
    let paroi = "\"module\": 0.5 MPa, \"epaisseur\": 1 mm, \"rayon\": 10 mm";
    assert_eq!(valeurs("", &format!("onde_pouls({{{paroi}}})"), &["vitesse", "distensibilite", "module"]), ["4.880 m/s", "0.04000 kPa⁻¹", "0.5 MPa"]);
    // Paroi tenue dans sa longueur : (1 − ν²) au dénominateur.
    assert_eq!(valeurs("", &format!("onde_pouls({{{paroi}, \"poisson\": 0.5}})"), &["vitesse", "distensibilite"]), ["5.634 m/s", "0.03000 kPa⁻¹"]);
    assert_eq!(une(&format!("onde_pouls({{{paroi}, \"masse_volumique\": 1060 kg/m³}})[\"vitesse\"]")), "4.856 m/s");
    // Cours du MIT, tableau 5 : aorte abdominale de chien, 840 cm/s calculés
    // (avec h/d arrondi : 861).
    assert_eq!(une("onde_pouls({\"module\": 1 MPa, \"epaisseur\": 0.5 mm, \"diametre\": 9 mm, \"masse_volumique\": 1000 kg/m³, \"poisson\": 0.5})[\"vitesse\"]"), "8.607 m/s");
}

#[test]
fn onde_pouls_bramwell_hill_et_inverse() {
    assert_eq!(valeurs("", "onde_pouls({\"distensibilite\": 0.003 mmHg⁻¹})", &["vitesse", "distensibilite"]), ["6.506 m/s", "0.003 mmHg⁻¹"]);
    // Section qui passe de 300 à 330 mm² pour 40 mmHg : la même chose.
    assert_eq!(une("onde_pouls({\"distensibilite\": 30 mm² / 300 mm² / 40 mmHg})[\"vitesse\"]"), "7.127 m/s");
    assert_eq!(valeurs("", "onde_pouls({\"vitesse\": 6 m/s, \"epaisseur\": 1 mm, \"rayon\": 10 mm})", &["vitesse", "distensibilite", "module"]), ["6 m/s", "0.02646 kPa⁻¹", "0.7560 MPa"]);
    // Distance divisée par durée.
    assert_eq!(valeurs("", "onde_pouls({\"vitesse\": 50 cm / 80 ms})", &["vitesse", "distensibilite"]), ["6.25 m/s", "0.02438 kPa⁻¹"]);
    contient("onde_pouls({\"vitesse\": 6 m/s})[\"module\"]", &["module"]);
}

#[test]
fn onde_pouls_refusee() {
    contient("onde_pouls({\"epaisseur\": 1 mm, \"rayon\": 10 mm})", &["un seul", "module", "distensibilite", "vitesse"]);
    contient("onde_pouls({\"vitesse\": 6 m/s, \"distensibilite\": 0.003 mmHg⁻¹})", &["un seul"]);
    contient("onde_pouls({\"module\": 0.5 MPa})", &["« epaisseur » manque"]);
    contient("onde_pouls({\"module\": 0.5 MPa, \"epaisseur\": 1 mm})", &["rayon", "manque"]);
    contient("onde_pouls({\"vitesse\": 6 m/s, \"epaisseur\": 1 mm})", &["rayon", "manque"]);
    contient("onde_pouls({\"vitesse\": 6 m/s, \"poisson\": 0.5})", &["poisson", "epaisseur"]);
    contient("onde_pouls({\"module\": 0.5 MPa, \"epaisseur\": 1 mm, \"rayon\": 10 mm, \"poisson\": 0.7})", &["poisson", "0.5"]);
    contient("onde_pouls({\"module\": 0.5, \"epaisseur\": 1 mm, \"rayon\": 10 mm})", &["module", "unité"]);
}

// ─── Muscle ──────────────────────────────────────────────────────────────

#[test]
fn force_muscle_section_physiologique() {
    let muscle = "\"masse\": 150 g, \"longueur_fibres\": 10 cm, \"angle\": 15°";
    // 22.5 N/cm² : Powell et al., 1984, muscles de cobaye.
    assert_eq!(valeurs("", &format!("force_muscle({{{muscle}, \"tension\": 22.5 N/cm²}})"), &["section", "force", "tension"]), ["13.67 cm²", "307.6 N", "22.5 N/cm²"]);
    // Muscle fixé au formol : 1.112 g/cm³ (Ward et Lieber, 2005), 5 % de moins.
    assert_eq!(une(&format!("force_muscle({{{muscle}, \"masse_volumique\": 1.112 g/cm³}})[\"section\"]")), "13.03 cm²");
    // La tension d'après une force mesurée.
    assert_eq!(valeurs("", &format!("force_muscle({{{muscle}, \"force\": 500 N}})"), &["force", "tension"]), ["500 N", "36.57 N/cm²"]);
    // Fibres droites ; section donnée.
    assert_eq!(une("force_muscle({\"masse\": 100 g, \"longueur_fibres\": 8 cm, \"tension\": 22.5 N/cm²})[\"force\"]"), "265.4 N");
    assert_eq!(valeurs("", "force_muscle({\"section\": 20 cm², \"tension\": 225 kPa})", &["section", "force"]), ["20 cm²", "450.0 N"]);
}

#[test]
fn force_muscle_refusee() {
    contient("force_muscle({\"masse\": 150 g})", &["« longueur_fibres » manque", "force_muscle({"]);
    contient("force_muscle({\"tension\": 22.5 N/cm²})", &["section", "masse", "longueur_fibres"]);
    contient("force_muscle({\"section\": 20 cm², \"masse\": 150 g, \"tension\": 22.5 N/cm²})", &["section", "masse", "l'un ou l'autre"]);
    contient("force_muscle({\"section\": 20 cm², \"angle\": 15°, \"tension\": 22.5 N/cm²})", &["angle", "déjà"]);
    contient("force_muscle({\"section\": 20 cm², \"tension\": 22.5 N/cm², \"force\": 10 N})", &["tension", "force", "l'un ou l'autre"]);
    contient("force_muscle({\"section\": 20 cm²})", &["tension", "force"]);
    contient("force_muscle({\"masse\": 150 g, \"longueur_fibres\": 10 cm, \"angle\": 15})", &["15°"]);
    contient("force_muscle({\"masse\": 150 g, \"longueur_fibres\": 10 cm, \"angle\": 90°})", &["angle", "90°"]);
}

#[test]
fn force_vitesse_donnees_de_hill() {
    // Hill, 1938 (d'après Seow, 2013) : (F + 14.35)·(V + 1.03) = 87.6.
    let hill = "{\"force_max\": 70.6985 N, \"a\": 14.35 N, \"b\": 1.03 m/s}";
    assert_eq!(valeurs("", &format!("force_vitesse_muscle({hill}, 1 m/s)"), &["force", "vitesse", "puissance", "vitesse_max", "courbure", "puissance_max", "force_optimale", "vitesse_optimale"]), ["28.80 N", "1 m/s", "28.80 W", "5.075 m/s", "0.202975", "30.41 W", "20.58 N", "1.478 m/s"]);
    // Seow : le maximum de puissance est vers 0.3 de la force maximale.
    assert_eq!(une(&format!("arrondir(force_vitesse_muscle({hill})[\"force_optimale\"] / 70.6985 N, 3)")), "0.291");
}

#[test]
fn force_vitesse_dans_les_deux_sens() {
    let muscle = "{\"force_max\": 1000 N, \"vitesse_max\": 2 m/s, \"courbure\": 0.25}";
    let champs = ["force", "vitesse", "puissance", "remarques"];
    assert_eq!(valeurs("", &format!("force_vitesse_muscle({muscle}, 0.5 m/s)"), &champs), ["375.0 N", "0.5 m/s", "187.5 W", "[]"]);
    assert_eq!(valeurs("", &format!("force_vitesse_muscle({muscle}, 300 N)"), &champs), ["300 N", "0.6364 m/s", "190.9 W", "[]"]);
    assert_eq!(valeurs("", &format!("force_vitesse_muscle({muscle})"), &["puissance_max", "force_optimale", "vitesse_optimale"]), ["191.0 W", "309.0 N", "0.6180 m/s"]);
    // Aux deux bouts : sans bouger, la force maximale ; à vide, la vitesse
    // maximale ; puissance nulle.
    assert_eq!(valeurs("", &format!("force_vitesse_muscle({muscle}, 0 m/s)"), &champs[..3]), ["1000 N", "0 m/s", "0.000 W"]);
    assert_eq!(valeurs("", &format!("force_vitesse_muscle({muscle}, 0 N)"), &champs[..3]), ["0 N", "2.000 m/s", "0.000 W"]);
    // Hors de 5 à 80 % de la force maximale, la formule s'écarte des mesures.
    for (donnee, pourcent) in [("20 N", "2.000 %"), ("900 N", "90.00 %")] {
        let r = une(&format!("force_vitesse_muscle({muscle}, {donnee})[\"remarques\"]"));
        assert!(r.contains(pourcent) && r.contains("80 %"), "{r}");
    }
}

#[test]
fn force_vitesse_refusee() {
    let muscle = "{\"force_max\": 1000 N, \"vitesse_max\": 2 m/s, \"courbure\": 0.25}";
    contient(&format!("force_vitesse_muscle({muscle}, 1200 N)"), &["1200 N", "1000 N", "raccourcit"]);
    contient(&format!("force_vitesse_muscle({muscle}, 2.5 m/s)"), &["2.5 m/s", "2 m/s"]);
    contient(&format!("force_vitesse_muscle({muscle}, 5 cm)"), &["vitesse", "force", "force_vitesse_muscle({"]);
    contient("force_vitesse_muscle({\"force_max\": 1000 N, \"vitesse_max\": 2 m/s}, 1 m/s)", &["« courbure » manque"]);
    contient("force_vitesse_muscle({\"force_max\": 1000 N, \"vitesse_max\": 2 m/s, \"a\": 250 N}, 1 m/s)", &["vitesse_max", "courbure", "a", "b", "l'un ou l'autre"]);
    contient("force_vitesse_muscle({\"vitesse_max\": 2 m/s, \"courbure\": 0.25})", &["« force_max » manque"]);
}

#[test]
fn tension_sarcomere_chevauchement() {
    // Avec ces filaments, le plateau de Gordon et al. (1966) : 2.05 à 2.2 µm.
    let grenouille = "{\"filament_epais\": 1.6 µm, \"filament_fin\": 1.025 µm, \"zone_nue\": 0.15 µm}";
    assert_eq!(valeurs("", &format!("tension_sarcomere(2.4 µm, {grenouille})"), &["tension", "chevauchement", "plateau", "longueur_sans_tension", "indefinis"]), ["86.21 %", "0.6250 µm", "[2.05 µm, 2.2 µm]", "3.65 µm", "[]"]);
    let tension = |s: &str| une(&format!("tension_sarcomere({s}, {grenouille})[\"tension\"]"));
    assert_eq!(["2.05 µm", "2.1 µm", "2.2 µm", "2.8 µm", "3500 nm", "3.65 µm", "3.8 µm"].map(tension), ["100.0 %", "100.0 %", "100.0 %", "58.62 %", "10.34 %", "0.000 %", "0.000 %"]);
    assert_eq!(une("tension_sarcomere(3.2 µm, {\"filament_epais\": 1.6 µm, \"filament_fin\": 1.27 µm, \"zone_nue\": 0.2 µm})[\"tension\"]"), "67.14 %");
    // Plus court que le plateau : les filaments fins se croisent.
    let court = valeurs("", &format!("tension_sarcomere(1.8 µm, {grenouille})"), &["tension", "chevauchement", "indefinis"]);
    assert_eq!(court[..2], ["nul", "nul"]);
    assert!(court[2].contains("2.05 µm") && court[2].contains("se croisent"), "{}", court[2]);
}

#[test]
fn tension_sarcomere_refusee() {
    contient("tension_sarcomere(2.4 µm)", &["filament_epais", "tension_sarcomere(2.4 µm, {"]);
    contient("tension_sarcomere(2.4 µm, {\"filament_epais\": 1.6 µm, \"zone_nue\": 0.15 µm})", &["« filament_fin » manque"]);
    contient("tension_sarcomere(2.4 mm, {\"filament_epais\": 1.6 µm, \"filament_fin\": 1 µm, \"zone_nue\": 0.15 µm})", &["2.4 µm ?"]);
    contient("tension_sarcomere(2.4 µm, {\"filament_epais\": 0.2 µm, \"filament_fin\": 1 µm, \"zone_nue\": 0.2 µm})", &["zone_nue", "filament_epais"]);
}

// ─── Œil ─────────────────────────────────────────────────────────────────

#[test]
fn oeil_reduit_image() {
    // Un objet de 5 mm à 25 cm : un tiers de millimètre sur la rétine.
    assert_eq!(valeurs("", "oeil_reduit(25 cm, {\"taille\": 5 mm})", &["image", "accommodation_requise", "point_eloigne", "longueur", "puissance", "rayon_courbure"]), ["333.3 µm", "4.000 δ", "infini", "22.22 mm", "60 δ", "5.556 mm"]);
    // OpenStax, 26.1 et 26.2 : 1.20 cm à 60 cm donne 0.400 mm ; 4 dioptries de
    // plus à 25 cm. L'image s'y forme à 2.00 cm, sans milieu dans l'œil.
    assert_eq!(valeurs("", "oeil_reduit(60 cm, {\"taille\": 1.20 cm, \"indice\": 1, \"longueur\": 2.00 cm, \"puissance\": 50 δ})", &["image", "rayon_courbure"]), ["400.0 µm", "nul"]);
    assert_eq!(une("oeil_reduit(25 cm, {\"indice\": 1, \"longueur\": 2.00 cm, \"puissance\": 50 δ})[\"accommodation_requise\"]"), "4.000 δ");
    // Cours de l'Arizona : une minute d'angle fait environ 5 µm.
    assert_eq!(une("oeil_reduit(\"infini\", {\"angle\": 1 arcmin})[\"image\"]"), "4.848 µm");
    assert_eq!(une("oeil_reduit(10 cm)[\"accommodation_requise\"]"), "10.00 δ");
    assert_eq!(une("oeil_reduit(\"infini\")[\"accommodation_requise\"]"), "0.000 δ");
}

#[test]
fn oeil_reduit_tache() {
    let champs = ["defaut", "tache", "angle_tache"];
    // Strasburger et al., 2018 : angle (radians) = pupille × défaut.
    assert_eq!(valeurs("", "oeil_reduit(25 cm, {\"pupille\": 4 mm})", &champs), ["4.000 δ", "266.7 µm", "0.9167°"]);
    assert_eq!(valeurs("", "oeil_reduit(25 cm, {\"pupille\": 4 mm, \"accommodation\": 2.5 δ})", &champs), ["1.500 δ", "100.0 µm", "0.3438°"]);
    assert_eq!(valeurs("", "oeil_reduit(25 cm, {\"pupille\": 4 mm, \"accommodation\": 4 δ})", &champs), ["0.000 δ", "0.000 µm", "0.000°"]);
    // Sans pupille, le défaut seul.
    assert_eq!(une("oeil_reduit(25 cm, {\"accommodation\": 1 δ})[\"defaut\"]"), "3.000 δ");
    // Leur exemple : une demi-dioptrie et 3.34 mm, « environ 0.1° ».
    assert_eq!(une("oeil_reduit(2 m, {\"pupille\": 3.34 mm})[\"angle_tache\"]"), "0.09568°");
}

#[test]
fn oeil_reduit_plus_long_ou_plus_court() {
    // Œil plus long : l'image se forme devant la rétine ; net à 22.5 cm.
    let champs = ["point_eloigne", "accommodation_requise", "defaut", "tache", "image", "indefinis"];
    assert_eq!(valeurs("", "oeil_reduit(20 cm, {\"longueur\": 24 mm, \"pupille\": 3 mm, \"taille\": 1 cm})", &champs), ["22.50 cm", "0.5556 δ", "0.5556 δ", "30.00 µm", "900.0 µm", "[]"]);
    // Plus loin que ce point, accommoder n'y change rien : le défaut est négatif.
    let loin = valeurs("", "oeil_reduit(10 m, {\"longueur\": 24 mm, \"pupille\": 3 mm, \"taille\": 1 m})", &["accommodation_requise", "tache", "image", "remarques"]);
    assert_eq!(loin[..3], ["-4.344 δ", "234.6 µm", "1800 µm"]);
    assert!(loin[3].contains("22.50 cm") && loin[3].contains("accommod"), "{}", loin[3]);
    // Œil plus court : aucun point n'est net sans accommoder.
    let court = valeurs("", "oeil_reduit(1 m, {\"longueur\": 21 mm, \"pupille\": 3 mm})", &["accommodation_requise", "tache", "point_eloigne", "indefinis"]);
    assert_eq!(court[..3], ["4.492 δ", "212.2 µm", "nul"]);
    assert!(court[3].contains("derrière la rétine"), "{}", court[3]);
}

#[test]
fn oeil_reduit_refuse() {
    contient("oeil_reduit()", &["distance", "oeil_reduit(25 cm, {"]);
    contient("oeil_reduit(25)", &["distance", "unité"]);
    contient("oeil_reduit(\"loin\")", &["infini"]);
    contient("oeil_reduit(\"infini\", {\"taille\": 1 m})", &["taille", "angle"]);
    contient("oeil_reduit(25 cm, {\"taille\": 5 mm, \"angle\": 1°})", &["taille", "angle", "l'un ou l'autre"]);
    contient("oeil_reduit(25 cm, {\"puissance\": 60})", &["puissance", "unité"]);
    contient("oeil_reduit(25 cm, {\"longueur\": 24 cm})", &["24 mm ?"]);
    contient("oeil_reduit(25 cm, {\"lunettes\": 2 δ})", &["lunettes", "inconnu"]);
}
