//! Médecine, lot 16 : physique de l'imagerie. Exemples publiés (AIEA,
//! OpenStax), puis valeurs calculées à part : tables du NIST, simulation des
//! équations de Bloch pas à pas.

use super::{erreur, lignes, une};

fn valeurs(prepare: &str, appel: &str, champs: &[&str]) -> Vec<String> {
    let lus: Vec<String> = champs.iter().map(|c| format!("dist r{c}")).collect();
    lignes(&format!("{prepare}\nquet r <- {appel}\n{}", lus.join("\n")))
}

fn contient(src: &str, attendus: &[&str]) {
    let e = erreur(&format!("dist {src}"));
    for a in attendus {
        assert!(e.contains(a), "{src} : « {a} » absent de\n{e}");
    }
}

fn proche(src: &str, attendu: f64, tolerance: f64) {
    let lu = une(src);
    let x: f64 = lu.replace('−', "-").parse().unwrap_or_else(|_| panic!("{src} : « {lu} »"));
    assert!((x - attendu).abs() <= tolerance, "{src} : {x} au lieu de {attendu}");
}

// ─── Rayons X ────────────────────────────────────────────────────────────

#[test]
fn attenuation_des_rayons_x() {
    // Énergies du tableau du NIST : 0.2048 et 0.3148 cm²/g à 60 keV.
    assert_eq!(valeurs("", "attenuation_rayons_x(60 keV, {\"muscle\": 5 cm, \"os\": 1 cm})", &["[\"transmission\"]", "[\"attenuation\"]"]), ["18.64 %", "1.67962"]);
    assert_eq!(valeurs("quet t <- attenuation_rayons_x(60 keV, {\"muscle\": 5 cm, \"os\": 10 mm})", "t[\"couches\"][2]", &["[\"matiere\"]", "[\"epaisseur\"]", "[\"coefficient\"]", "[\"demi_attenuation\"]", "[\"transmission\"]"]), ["os", "10 mm", "0.6044 cm⁻¹", "1.147 cm", "54.64 %"]);
    // 511 keV n'est pas dans le tableau : interpolation (0.09598 d'après XCOM).
    assert_eq!(valeurs("quet t <- attenuation_rayons_x(511 keV, {\"eau\": 10 cm})", "t[\"couches\"][1]", &["[\"coefficient\"]", "[\"transmission\"]"]), ["0.09599 cm⁻¹", "38.29 %"]);
    assert_eq!(une("attenuation_rayons_x(30 keV, {\"graisse\": 2 cm, \"muscle\": 3 cm})[\"transmission\"]"), "16.97 %");
    // Aux deux bouts : 10 keV et 1 MeV.
    assert_eq!(une("attenuation_rayons_x(10 keV, {\"aluminium\": 1 mm})[\"transmission\"]"), "0.08422 %");
    assert_eq!(une("attenuation_rayons_x(1 MeV, {\"os\": 3 cm})[\"transmission\"]"), "68.51 %");
}

#[test]
fn attenuation_masse_volumique_et_coefficient() {
    // Poumon rempli d'air : même composition, moins dense.
    assert_eq!(valeurs("quet t <- attenuation_rayons_x(70 keV, {\"poumon\": {\"epaisseur\": 10 cm, \"masse_volumique\": 0.26 g/cm³}})", "t[\"couches\"][1]", &["[\"coefficient\"]", "[\"transmission\"]"]), ["0.04991 cm⁻¹", "60.71 %"]);
    // Une matière à soi : coefficient par longueur, ou par masse.
    assert_eq!(une("attenuation_rayons_x(60 keV, {\"résine\": {\"epaisseur\": 3 cm, \"coefficient\": 0.2 cm⁻¹}})[\"transmission\"]"), "54.88 %");
    assert_eq!(une("attenuation_rayons_x(60 keV, {\"résine\": {\"epaisseur\": 3 cm, \"coefficient\": 0.2 cm²/g, \"masse_volumique\": 1.1 g/cm³}})[\"transmission\"]"), "51.69 %");
    assert_eq!(une("attenuation_rayons_x(60 keV, {\"eau\": 0 cm})[\"transmission\"]"), "100.0 %");
}

#[test]
fn attenuation_incertitude() {
    // 5 ± 0.1 cm de muscle : 34.12 ± 0.73 % ; 60 ± 2 keV : ± 0.58 %.
    assert_eq!(une("attenuation_rayons_x(60 keV, {\"muscle\": 5 +/- 0.1 cm})[\"transmission\"]"), "(34.12 ± 0.73) %");
    assert_eq!(une("attenuation_rayons_x(60 +/- 2 keV, {\"muscle\": 5 cm})[\"transmission\"]"), "(34.12 ± 0.58) %");
}

#[test]
fn attenuation_refusee() {
    contient("attenuation_rayons_x(60 keV, {\"mucle\": 5 cm})", &["mucle", "muscle", "coefficient"]);
    contient("attenuation_rayons_x(5 keV, {\"eau\": 1 cm})", &["l'énergie", "10 keV", "1000 keV"]);
    contient("attenuation_rayons_x(60, {\"eau\": 1 cm})", &["l'énergie", "unité"]);
    contient("attenuation_rayons_x(120 kV, {\"eau\": 1 cm})", &["l'énergie", "keV"]);
    contient("attenuation_rayons_x(60 keV, {})", &["aucune couche"]);
    contient("attenuation_rayons_x(60 keV, 5 cm)", &["attenuation_rayons_x(60 keV, {"]);
    contient("attenuation_rayons_x(60 keV, {\"eau\": 5})", &["eau", "épaisseur", "unité"]);
    contient("attenuation_rayons_x(60 keV, {\"os\": {\"masse_volumique\": 1 g/cm³}})", &["os", "« epaisseur » manque"]);
    contient("attenuation_rayons_x(60 keV, {\"résine\": {\"epaisseur\": 3 cm, \"coefficient\": 0.2 cm⁻¹, \"masse_volumique\": 1.1 g/cm³}})", &["masse_volumique", "par longueur"]);
    contient("attenuation_rayons_x(60 keV, {\"résine\": {\"epaisseur\": 3 cm, \"coefficient\": 0.2 cm²/g}})", &["masse_volumique", "manque"]);
    contient("attenuation_rayons_x(60 keV, {\"eau\": 1 cm, \"Eau\": 2 cm})", &["eau", "deux fois"]);
}

#[test]
fn unites_hounsfield_des_tissus() {
    assert_eq!(une("unites_hounsfield(60 keV, \"os\")"), "1935");
    assert_eq!(une("unites_hounsfield(100 keV, \"os\")"), "1086");
    // Typiquement −90 pour la graisse, −1000 pour l'air (AIEA, tableau 11.1).
    assert_eq!(une("unites_hounsfield(60 keV, \"graisse\")"), "-89.22");
    assert_eq!(une("unites_hounsfield(70 keV, \"air\")"), "-998.9");
    assert_eq!(une("unites_hounsfield(70 keV, \"eau\")"), "0.000");
    assert_eq!(une("unites_hounsfield(70 keV, \"poumon\", {\"masse_volumique\": 0.26 g/cm³})"), "-741.3");
    assert_eq!(une("unites_hounsfield(70 keV, 0.25 cm⁻¹)"), "296.1");
    // L'énergie joue sur les deux coefficients à la fois.
    assert_eq!(une("unites_hounsfield(60 +/- 2 keV, \"os\")"), "1935 ± 97");
    contient("unites_hounsfield(70 keV, \"bois\")", &["bois", "eau, air, tissu_mou"]);
    contient("unites_hounsfield(70 keV, 0.25)", &["coefficient", "cm⁻¹"]);
    contient("unites_hounsfield(70 keV, 0.25 cm⁻¹, {\"masse_volumique\": 1 g/cm³})", &["masse_volumique", "par longueur"]);
    contient("unites_hounsfield(70 keV)", &["unites_hounsfield("]);
}

// ─── IRM ─────────────────────────────────────────────────────────────────

#[test]
fn frequence_de_larmor() {
    // 42.58 MHz/T pour l'hydrogène (AIEA, tableau 14.1).
    assert_eq!(une("frequence_larmor(1 T)"), "42.5775 MHz");
    assert_eq!(une("frequence_larmor(1.5 T)"), "63.8662 MHz");
    assert_eq!(une("frequence_larmor(3 T, {\"noyau\": \"13C\"})"), "32.1252 MHz");
    assert_eq!(une("frequence_larmor(1500 mT, {\"noyau\": \"31P\"})"), "25.8772 MHz");
    // Rapport négatif (3He, 129Xe) : la fréquence reste positive.
    assert_eq!(une("frequence_larmor(3 T, {\"noyau\": \"3He\"})"), "97.3081 MHz");
    assert_eq!(une("frequence_larmor(3 T, {\"noyau\": \"129Xe\"})"), "35.5812 MHz");
    assert_eq!(une("frequence_larmor(3 T, {\"noyau\": \"19F\"})"), "120.233 MHz");
    assert_eq!(une("frequence_larmor(3 T, {\"noyau\": \"23Na\"})"), "33.8086 MHz");
    contient("frequence_larmor(1.5)", &["le champ magnétique", "1.5 T"]);
    contient("frequence_larmor(3 T, {\"noyau\": \"12C\"})", &["noyau", "13C", "1H"]);
}

const BLANCHE: &str = "{\"t1\": 790 ms, \"t2\": 90 ms}";
const GRISE: &str = "{\"t1\": 920 ms, \"t2\": 100 ms}";
const LIQUIDE: &str = "{\"t1\": 4 s, \"t2\": 2 s}";
const GRAISSE: &str = "{\"t1\": 260 ms, \"t2\": 80 ms}";

#[test]
fn signal_irm_echo_de_spin() {
    // T1 et T2 à 1.5 T : AIEA, tableau 14.2. Signaux : simulation de Bloch.
    let t1 = "{\"sequence\": \"echo_de_spin\", \"tr\": 500 ms, \"te\": 15 ms}";
    let t2 = "{\"sequence\": \"écho de spin\", \"tr\": 4 s, \"te\": 100 ms}";
    let s = |tissu: &str, sequence: &str| une(&format!("signal_irm({tissu}, {sequence})[\"signal\"]"));
    assert_eq!([s(BLANCHE, t1), s(GRISE, t1), s(LIQUIDE, t1), s(GRAISSE, t1)], ["0.388387", "0.352691", "0.113337", "0.700769"]);
    assert_eq!([s(BLANCHE, t2), s(GRISE, t2), s(LIQUIDE, t2), s(GRAISSE, t2)], ["0.326839", "0.362589", "0.592488", "0.286505"]);
    // La formule simplifiée des manuels néglige TE devant TR.
    assert_eq!(s(BLANCHE, "{\"tr\": 500 ms, \"te\": 15 ms, \"formule\": \"simple\"}"), "0.396963");
    // Densité de protons, et les deux facteurs.
    assert_eq!(valeurs("", &format!("signal_irm({{\"t1\": 790 ms, \"t2\": 90 ms, \"densite\": 0.7}}, {t1})"), &["[\"signal\"]", "[\"decroissance\"]", "[\"aimantation\"]"]), ["0.271871", "0.846482", "0.458825"]);
}

#[test]
fn signal_irm_inversion() {
    let s = |tissu: &str, ti: &str, champs: &[&str]| valeurs("", &format!("signal_irm({tissu}, {{\"sequence\": \"inversion\", \"tr\": 4 s, \"te\": 15 ms, \"ti\": {ti}}})"), champs);
    let tous = ["[\"signal\"]", "[\"aimantation\"]", "[\"ti_annulation\"]"];
    assert_eq!(s(BLANCHE, "180 ms", &tous), ["-0.496076", "-0.586045", "542.5 ms"]);
    assert_eq!(s(GRISE, "180 ms", &tous), ["-0.543494", "-0.63145", "625.7 ms"]);
    // Le signal de la graisse est presque nul à 180 ms, et nul à 180.218 ms.
    assert_eq!(s(GRAISSE, "180 ms", &tous), ["-0.00069607", "-0.00083962", "180.2 ms"]);
    proche(&format!("signal_irm({GRAISSE}, {{\"sequence\": \"inversion\", \"tr\": 4 s, \"te\": 15 ms, \"ti\": signal_irm({GRAISSE}, {{\"sequence\": \"inversion\", \"tr\": 4 s, \"te\": 15 ms, \"ti\": 180 ms}})[\"ti_annulation\"]}})[\"signal\"] * 1.0"), 0.0, 1e-10);
    assert_eq!(s(BLANCHE, "180 ms", &["[\"remarques\"]"]), ["[]"]);
    // Formule simplifiée : TI = T1·ln(2 / (1 + e^(−TR/T1))).
    assert_eq!(une(&format!("signal_irm({LIQUIDE}, {{\"sequence\": \"inversion\", \"tr\": 4 s, \"te\": 15 ms, \"ti\": 180 ms, \"formule\": \"simple\"}})[\"ti_annulation\"]")), "1520 ms");
}

#[test]
fn signal_irm_annulation_impossible() {
    // Quand TE approche de TR, le temps d'annulation ne tient plus dans TR − TE.
    let s = |tissu: &str, sequence: &str| valeurs("", &format!("signal_irm({tissu}, {{\"sequence\": \"inversion\", {sequence}}})"), &["[\"ti_annulation\"]", "[\"remarques\"]"]);
    let r = s("{\"t1\": 100 ms, \"t2\": 80 ms}", "\"tr\": 200 ms, \"te\": 190 ms, \"ti\": 5 ms");
    assert_eq!(r[0], "24.56 ms");
    assert!(r[1].contains("ne tient pas") && r[1].contains("10 ms"), "{}", r[1]);
    // TR court et T1 long : il tient encore.
    assert_eq!(s(LIQUIDE, "\"tr\": 60 ms, \"te\": 50 ms, \"ti\": 5 ms"), ["5.074 ms", "[]"]);
}

#[test]
fn signal_irm_echo_de_gradient() {
    let s = |tissu: &str| valeurs("", &format!("signal_irm({tissu}, {{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": 15°}})"), &["[\"signal\"]", "[\"aimantation\"]", "[\"angle_ernst\"]"]);
    assert_eq!(s("{\"t1\": 790 ms, \"t2_etoile\": 45 ms}"), ["0.099444", "0.429375", "12.84°"]);
    assert_eq!(s("{\"t1\": 4 s, \"t2\": 2 s, \"t2_etoile\": 1 s}"), ["0.0330257", "0.128241", "5.725°"]);
    // L'angle d'Ernst donne le signal le plus fort.
    let a = |angle: &str| une(&format!("signal_irm({{\"t1\": 260 ms, \"t2_etoile\": 40 ms}}, {{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": {angle}}})[\"signal\"]"));
    let x = |t: String| t.parse::<f64>().unwrap();
    assert!(x(a("22.1863°")) > x(a("22°")) - 1e-9 && x(a("22.1863°")) > x(a("20°")) && x(a("22.1863°")) > x(a("24.5°")));
    // Degrés, radians, et angle calculé.
    assert_eq!(a("15 deg"), a("0.2617993877991494 rad"));
    assert_eq!(a("15 * 1°"), "0.160157");
    // Aux deux bouts, aucun signal.
    assert_eq!([a("0°"), a("180°")], ["0.0", "0.0"]);
}

#[test]
fn signal_irm_incertitude() {
    // d ln S / dT2 = TE/T2² : 0.326839 × 100/8100 × 3 = 0.0121.
    assert_eq!(une("signal_irm({\"t1\": 790 ms, \"t2\": 90 +/- 3 ms}, {\"tr\": 4 s, \"te\": 100 ms})[\"signal\"]"), "0.327 ± 0.012");
}

#[test]
fn signal_irm_refuse() {
    let s = |tissu: &str, sequence: &str, attendus: &[&str]| contient(&format!("signal_irm({tissu}, {sequence})"), attendus);
    s(BLANCHE, "{\"tr\": 500 ms}", &["« te » manque"]);
    s(BLANCHE, "{\"tr\": 15 ms, \"te\": 500 ms}", &["TE", "TR", "plus court"]);
    s(BLANCHE, "{\"tr\": 500 ms, \"te\": 15 ms, \"ti\": 100 ms}", &["« ti »", "inversion"]);
    s(BLANCHE, "{\"tr\": 500 ms, \"te\": 15 ms, \"angle\": 30°}", &["« angle »", "écho de gradient"]);
    s(BLANCHE, "{\"sequence\": \"inversion\", \"tr\": 500 ms, \"te\": 15 ms}", &["« ti » manque", "\"ti\": 180 ms"]);
    s(BLANCHE, "{\"sequence\": \"inversion\", \"tr\": 500 ms, \"te\": 15 ms, \"ti\": 490 ms}", &["TI + TE", "TR"]);
    s(BLANCHE, "{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": 15°}", &["« t2_etoile » manque", "\"angle\": 15°"]);
    s("{\"t1\": 790 ms, \"t2_etoile\": 45 ms}", "{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms}", &["« angle » manque"]);
    s("{\"t1\": 790 ms, \"t2_etoile\": 45 ms}", "{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": 15}", &["15°", "unité"]);
    s("{\"t1\": 790 ms, \"t2_etoile\": 45 ms}", "{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": 200°}", &["0°", "180°"]);
    s("{\"t1\": 790 ms, \"t2_etoile\": 45 ms}", "{\"sequence\": \"echo_de_gradient\", \"tr\": 20 ms, \"te\": 5 ms, \"angle\": 15°, \"formule\": \"simple\"}", &["« formule »", "écho de gradient"]);
    s("{\"t1\": 790 ms, \"t2_etoile\": 45 ms}", "{\"tr\": 500 ms, \"te\": 15 ms}", &["« t2 » manque"]);
    s("{\"t1\": 90 ms, \"t2\": 790 ms}", "{\"tr\": 500 ms, \"te\": 15 ms}", &["T2", "2 × T1"]);
    s("{\"t1\": 790 ms, \"t2\": 40 ms, \"t2_etoile\": 45 ms}", "{\"tr\": 500 ms, \"te\": 15 ms}", &["T2*", "T2"]);
    s("{\"t1\": 790, \"t2\": 90}", "{\"tr\": 500 ms, \"te\": 15 ms}", &["T1", "790 ms", "unité"]);
    s(BLANCHE, "{\"sequence\": \"flair\", \"tr\": 500 ms, \"te\": 15 ms}", &["sequence", "echo_de_spin", "inversion", "echo_de_gradient"]);
}

// ─── Ultrasons ───────────────────────────────────────────────────────────

#[test]
fn echo_des_ultrasons() {
    // OpenStax, College Physics, 17.7 : 0.22 mm à 7 MHz.
    assert_eq!(valeurs("", "echo_ultrasons(7 MHz, 3.85 cm)", &["[\"longueur_onde\"]", "[\"profondeur\"]", "[\"duree\"]", "[\"cadence_max\"]"]), ["0.2200 mm", "3.850 cm", "50.00 µs", "20.00 kHz"]);
    // D'une durée à une profondeur.
    assert_eq!(valeurs("", "echo_ultrasons(5 MHz, 100 µs)", &["[\"profondeur\"]", "[\"cadence_max\"]"]), ["7.700 cm", "10.00 kHz"]);
    // 2 × 0.7 dB/cm/MHz × 5 MHz × 4 cm = 28 dB.
    assert_eq!(valeurs("", "echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": 0.7 dB/cm/MHz})", &["[\"attenuation\"]", "[\"reste\"]"]), ["28.00 dB", "0.1585 %"]);
    // Coefficient à cette fréquence même.
    assert_eq!(une("echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": 2 dB/cm})[\"attenuation\"]"), "16.00 dB");
    // Tissus du tableau 12.1 de l'AIEA.
    assert_eq!(valeurs("", "echo_ultrasons(3.5 MHz, 10 cm, {\"attenuation\": \"foie\"})", &["[\"attenuation\"]"]), ["67.20 dB"]);
    assert_eq!(valeurs("", "echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": \"graisse\", \"celerite\": 1450 m/s})", &["[\"longueur_onde\"]", "[\"duree\"]", "[\"attenuation\"]", "[\"reste\"]"]), ["0.2900 mm", "55.17 µs", "20.80 dB", "0.8318 %"]);
    contient("echo_ultrasons(5 MHz, 4 cm)[\"reste\"]", &["reste"]);
}

#[test]
fn echo_des_ultrasons_refuse() {
    contient("echo_ultrasons(5 MHz, 4)", &["profondeur", "durée", "unité"]);
    contient("echo_ultrasons(5 MHz, 4 kg)", &["profondeur", "durée"]);
    contient("echo_ultrasons(5 kHz, 4 cm)", &["la fréquence", "MHz"]);
    contient("echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": \"os\"})", &["os", "graisse, foie, sang, muscle", "dB/cm"]);
    contient("echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": 0.7 cm⁻¹})", &["dB"]);
    contient("echo_ultrasons(5 MHz, 4 cm, {\"attenuation\": 0.7})", &["dB/cm/MHz"]);
    contient("echo_ultrasons(5 MHz, 4 cm, {\"celerite\": 15 m/s})", &["la célérité", "m/s"]);
}

#[test]
fn reflexion_des_ultrasons() {
    // OpenStax, College Physics, 17.7 : 1.4 % entre la graisse et le muscle.
    let champs = ["[\"reflechi\"]", "[\"transmis\"]", "[\"amplitude\"]"];
    assert_eq!(valeurs("", "reflexion_ultrasons(\"graisse\", \"muscle\")", &champs), ["1.402 %", "98.60 %", "0.118421"]);
    // Dans l'autre sens : même part, amplitude inversée.
    assert_eq!(valeurs("", "reflexion_ultrasons(\"muscle\", \"graisse\")", &champs), ["1.402 %", "98.60 %", "-0.118421"]);
    // De l'air : presque tout revient.
    assert_eq!(valeurs("", "reflexion_ultrasons(\"muscle\", \"air\")", &champs), ["99.90 %", "0.1009 %", "-0.999495"]);
    // Impédances données, ou calculées (masse volumique × célérité).
    assert_eq!(valeurs("", "reflexion_ultrasons(1.7e6 kg/m²/s, 7.8 MPa·s/m)", &["[\"reflechi\"]", "[\"impedances\"]"]), ["41.23 %", "[1700000 kg/(m²·s), 7800000 kg/(m²·s)]"]);
    assert_eq!(une("reflexion_ultrasons(\"eau\", 1000 kg/m³ * 1500 m/s)[\"reflechi\"]"), "0.000 %");
    contient("reflexion_ultrasons(\"muscle\", \"os\")", &["os", "5.7", "7.8"]);
    contient("reflexion_ultrasons(\"muscle\", \"bois\")", &["bois", "air, eau, graisse"]);
    contient("reflexion_ultrasons(\"muscle\", 1540 m/s)", &["l'impédance", "kg/m²/s"]);
    contient("reflexion_ultrasons(\"muscle\")", &["reflexion_ultrasons("]);
}

#[test]
fn doppler_du_sang() {
    // OpenStax, College Physics, 17.7 : 649 Hz pour 20 cm/s à 2.5 MHz.
    assert_eq!(valeurs("", "doppler_sang(2.5 MHz, 20 cm/s)", &["[\"decalage\"]", "[\"vitesse\"]"]), ["649.4 Hz", "20.00 cm/s"]);
    // À 60°, la moitié ; vers la sonde ou en s'éloignant.
    assert_eq!(une("doppler_sang(5 MHz, 60 cm/s, {\"angle\": 60°})[\"decalage\"]"), "1948 Hz");
    assert_eq!(une("doppler_sang(5 MHz, -60 cm/s, {\"angle\": 60°})[\"decalage\"]"), "-1948 Hz");
    assert_eq!(une("doppler_sang(5 MHz, 60 cm/s, {\"angle\": 120 deg})[\"decalage\"]"), "-1948 Hz");
    // D'un décalage à une vitesse.
    assert_eq!(une("doppler_sang(5 MHz, 1.948 kHz, {\"angle\": 60°})[\"vitesse\"]"), "60.00 cm/s");
    // Deux degrés d'erreur sur l'angle, à 60° : 6 % sur la vitesse.
    assert_eq!(une("doppler_sang(5 MHz, 1.948 kHz, {\"angle\": (60 +/- 2) * 1°})[\"vitesse\"]"), "(60.0 ± 3.6) cm/s");
}

#[test]
fn doppler_repliement() {
    let champs = ["[\"repliement\"]", "[\"vitesse_limite\"]", "[\"decalage_affiche\"]", "[\"vitesse_affichee\"]"];
    let s = |cadence: &str| valeurs("", &format!("doppler_sang(5 MHz, 60 cm/s, {{\"angle\": 60°, \"cadence\": {cadence}}})"), &champs);
    assert_eq!(s("5 kHz"), ["faux", "77.00 cm/s", "1948 Hz", "60.00 cm/s"]);
    // Trop lente : la vitesse paraît s'inverser.
    assert_eq!(s("3 kHz"), ["vrai", "46.20 cm/s", "-1052 Hz", "-32.40 cm/s"]);
    assert_eq!(s("1.5 kHz"), ["vrai", "23.10 cm/s", "448.1 Hz", "13.80 cm/s"]);
    assert_eq!(valeurs("", "doppler_sang(5 MHz, 2 m/s, {\"angle\": 30°, \"cadence\": 8 kHz})", &champs), ["vrai", "71.13 cm/s", "3247 Hz", "57.74 cm/s"]);
    // AIEA, équation 12.20 : c²/(8·z·f·cos θ), à la cadence la plus rapide.
    assert_eq!(valeurs("", "doppler_sang(5 MHz, 60 cm/s, {\"angle\": 60°, \"profondeur\": 5 cm})", &["[\"cadence_max\"]", "[\"cadence\"]", "[\"vitesse_limite\"]", "[\"remarques\"]"]), ["15.40 kHz", "15.40 kHz", "237.2 cm/s", "[]"]);
    // Plus vite que la profondeur ne le permet.
    let r = valeurs("", "doppler_sang(5 MHz, 60 cm/s, {\"cadence\": 20 kHz, \"profondeur\": 5 cm})", &["[\"cadence\"]", "[\"remarques\"]"]);
    assert_eq!(r[0], "20.00 kHz");
    assert!(r[1].contains("cadence maximale") && r[1].contains("15.4"), "{}", r[1]);
}

#[test]
fn doppler_refuse() {
    // À 90°, aucun décalage : la vitesse ne se calcule pas.
    contient("doppler_sang(5 MHz, 1 kHz, {\"angle\": 90°})", &["90°", "indéfini"]);
    assert_eq!(valeurs("", "doppler_sang(5 MHz, 60 cm/s, {\"angle\": 90°, \"cadence\": 5 kHz})", &["[\"decalage\"]", "[\"repliement\"]", "[\"vitesse_limite\"]", "[\"vitesse_affichee\"]"]), ["0.000 Hz", "faux", "nul", "nul"]);
    assert!(une("doppler_sang(5 MHz, 60 cm/s, {\"angle\": 90°, \"cadence\": 5 kHz})[\"indefinis\"]").contains("90°"));
    contient("doppler_sang(5 MHz, 60)", &["vitesse", "décalage", "unité"]);
    contient("doppler_sang(5 MHz, 60 cm)", &["vitesse", "décalage"]);
    contient("doppler_sang(5 MHz, 60 cm/s, {\"angle\": 60})", &["60°", "unité"]);
    contient("doppler_sang(5 MHz, 60 cm/s, {\"angle\": 60.0})", &["60°", "radians"]);
    contient("doppler_sang(5 MHz, 600 m/s)", &["la vitesse", "cm/s"]);
    contient("doppler_sang(5 MHz)", &["doppler_sang("]);
}
