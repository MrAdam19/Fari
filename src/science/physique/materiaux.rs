//! Propriétés des matériaux courants (valeurs usuelles vers 20–25 °C sous
//! 1 atm, sauf mention).
//!
//! Sources : pages de Wikipédia en anglais « Table of specific heat
//! capacities » (capacités thermiques massiques), « List of thermal
//! conductivities », « Electrical resistivity and conductivity »
//! (résistivités à 20 °C et coefficients de température), « List of
//! refractive indices » (indices à 589 nm), « Speed of sound » (vitesses
//! longitudinales), « Latent heat » et « Enthalpy of vaporization »
//! (chaleurs latentes) ; masses volumiques des éléments : PubChem.

pub struct Materiau {
    pub nom: &'static str,
    pub alias: &'static [&'static str],
    /// kg/m³
    pub masse_volumique: Option<f64>,
    /// J/(kg·K)
    pub capacite_thermique: Option<f64>,
    /// W/(m·K)
    pub conductivite_thermique: Option<f64>,
    /// Ω·m (20 °C)
    pub resistivite: Option<f64>,
    /// Coefficient de température de la résistivité (1/K).
    pub coef_temperature: Option<f64>,
    /// Indice de réfraction (589 nm).
    pub indice: Option<f64>,
    /// Vitesse du son (m/s).
    pub vitesse_son: Option<f64>,
    /// Température de fusion (°C) et chaleur latente de fusion (kJ/kg).
    pub fusion: Option<(f64, Option<f64>)>,
    /// Température d'ébullition (°C) et chaleur latente de vaporisation (kJ/kg).
    pub ebullition: Option<(f64, Option<f64>)>,
}

const fn m(nom: &'static str, alias: &'static [&'static str]) -> Materiau {
    Materiau {
        nom, alias, masse_volumique: None, capacite_thermique: None, conductivite_thermique: None, resistivite: None,
        coef_temperature: None, indice: None, vitesse_son: None, fusion: None, ebullition: None,
    }
}

macro_rules! mat {
    ($nom:expr, [$($a:expr),*] $(, $champ:ident = $v:expr)* $(,)?) => {
        Materiau { $($champ: $v,)* ..m($nom, &[$($a),*]) }
    };
}

pub static MATERIAUX: &[Materiau] = &[
    mat!("eau", ["eau liquide", "water"], masse_volumique = Some(998.0), capacite_thermique = Some(4181.0),
        conductivite_thermique = Some(0.598), indice = Some(1.333), vitesse_son = Some(1481.0),
        fusion = Some((0.0, Some(334.0))), ebullition = Some((100.0, Some(2256.0)))),
    mat!("eau de mer", ["sea water"], masse_volumique = Some(1025.0), resistivite = Some(0.21)),
    mat!("glace", ["ice"], masse_volumique = Some(917.0), capacite_thermique = Some(2050.0),
        conductivite_thermique = Some(2.22), indice = Some(1.31), fusion = Some((0.0, Some(334.0)))),
    mat!("vapeur d'eau", ["vapeur", "steam"], capacite_thermique = Some(2030.0), conductivite_thermique = Some(0.0248)),
    mat!("air", [], masse_volumique = Some(1.204), capacite_thermique = Some(1012.0), conductivite_thermique = Some(0.0262),
        indice = Some(1.000293), vitesse_son = Some(343.0)),
    mat!("aluminium", ["aluminum", "al"], masse_volumique = Some(2700.0), capacite_thermique = Some(897.0),
        conductivite_thermique = Some(237.0), resistivite = Some(2.82e-8), coef_temperature = Some(3.9e-3),
        vitesse_son = Some(6313.0), fusion = Some((660.32, None))),
    mat!("cuivre", ["copper", "cu"], masse_volumique = Some(8960.0), capacite_thermique = Some(385.0),
        conductivite_thermique = Some(401.0), resistivite = Some(1.68e-8), coef_temperature = Some(4.04e-3),
        vitesse_son = Some(4664.0), fusion = Some((1084.62, None))),
    mat!("fer", ["iron", "fe"], masse_volumique = Some(7874.0), capacite_thermique = Some(449.0),
        conductivite_thermique = Some(80.4), resistivite = Some(9.7e-8), coef_temperature = Some(5.0e-3),
        vitesse_son = Some(5120.0), fusion = Some((1538.0, None))),
    mat!("acier", ["steel", "acier au carbone"], masse_volumique = Some(7850.0), capacite_thermique = Some(466.0),
        conductivite_thermique = Some(50.0), resistivite = Some(1.43e-7), vitesse_son = Some(5596.0)),
    mat!("acier inoxydable", ["inox", "stainless steel"], masse_volumique = Some(7900.0), capacite_thermique = Some(500.0),
        conductivite_thermique = Some(16.3), resistivite = Some(6.9e-7), coef_temperature = Some(0.94e-3), vitesse_son = Some(5912.0)),
    mat!("or", ["gold", "au"], masse_volumique = Some(19300.0), capacite_thermique = Some(129.0),
        conductivite_thermique = Some(318.0), resistivite = Some(2.44e-8), coef_temperature = Some(3.4e-3), fusion = Some((1064.18, None))),
    mat!("argent", ["silver", "ag"], masse_volumique = Some(10490.0), capacite_thermique = Some(233.0),
        conductivite_thermique = Some(429.0), resistivite = Some(1.59e-8), coef_temperature = Some(3.8e-3), fusion = Some((961.78, None))),
    mat!("plomb", ["lead", "pb"], masse_volumique = Some(11340.0), capacite_thermique = Some(129.0),
        conductivite_thermique = Some(35.3), resistivite = Some(2.2e-7), coef_temperature = Some(3.9e-3),
        fusion = Some((327.5, Some(23.0))), ebullition = Some((1750.0, Some(871.0)))),
    mat!("étain", ["tin", "sn"], masse_volumique = Some(7265.0), capacite_thermique = Some(227.0),
        conductivite_thermique = Some(66.8), resistivite = Some(1.09e-7), coef_temperature = Some(4.5e-3), fusion = Some((231.93, None))),
    mat!("zinc", ["zn"], masse_volumique = Some(7140.0), conductivite_thermique = Some(116.0), resistivite = Some(5.9e-8),
        coef_temperature = Some(3.7e-3), vitesse_son = Some(3842.0), fusion = Some((419.53, None))),
    mat!("titane", ["titanium", "ti"], masse_volumique = Some(4506.0), capacite_thermique = Some(523.0),
        conductivite_thermique = Some(21.9), resistivite = Some(4.2e-7), coef_temperature = Some(3.8e-3), vitesse_son = Some(6114.0)),
    mat!("tungstène", ["tungsten", "w"], masse_volumique = Some(19250.0), capacite_thermique = Some(134.0),
        conductivite_thermique = Some(173.0), resistivite = Some(5.6e-8), coef_temperature = Some(4.5e-3), vitesse_son = Some(5090.0),
        fusion = Some((3422.0, None))),
    mat!("nickel", ["ni"], masse_volumique = Some(8908.0), conductivite_thermique = Some(90.9), resistivite = Some(6.99e-8),
        coef_temperature = Some(6.0e-3)),
    mat!("platine", ["platinum", "pt"], masse_volumique = Some(21450.0), resistivite = Some(1.06e-7), coef_temperature = Some(3.92e-3)),
    mat!("mercure", ["mercury", "hg"], masse_volumique = Some(13534.0), capacite_thermique = Some(139.5),
        resistivite = Some(9.8e-7), coef_temperature = Some(0.9e-3), fusion = Some((-38.83, None)), ebullition = Some((356.73, None))),
    mat!("laiton", ["brass"], masse_volumique = Some(8520.0), conductivite_thermique = Some(113.0), resistivite = Some(5.99e-8),
        vitesse_son = Some(4457.0)),
    mat!("constantan", [], resistivite = Some(4.9e-7), coef_temperature = Some(8e-6)),
    mat!("nichrome", [], resistivite = Some(1.1e-6)),
    mat!("magnésium", ["magnesium", "mg"], masse_volumique = Some(1738.0), capacite_thermique = Some(1020.0), vitesse_son = Some(5827.0)),
    mat!("verre", ["glass", "verre ordinaire"], masse_volumique = Some(2500.0), capacite_thermique = Some(840.0),
        conductivite_thermique = Some(1.0), indice = Some(1.52)),
    mat!("verre flint", ["flint"], indice = Some(1.61)),
    mat!("silice fondue", ["quartz fondu", "fused silica"], masse_volumique = Some(2203.0), capacite_thermique = Some(703.0),
        indice = Some(1.458), vitesse_son = Some(5512.0)),
    mat!("diamant", ["diamond"], masse_volumique = Some(3510.0), capacite_thermique = Some(509.0),
        conductivite_thermique = Some(2200.0), indice = Some(2.417), vitesse_son = Some(12000.0)),
    mat!("graphite", [], masse_volumique = Some(2260.0), capacite_thermique = Some(710.0)),
    mat!("saphir", ["sapphire"], masse_volumique = Some(3990.0), indice = Some(1.77), vitesse_son = Some(11100.0)),
    mat!("granite", [], masse_volumique = Some(2700.0), capacite_thermique = Some(790.0), conductivite_thermique = Some(2.86)),
    mat!("marbre", ["marble"], masse_volumique = Some(2700.0), conductivite_thermique = Some(2.5)),
    mat!("béton", ["beton", "concrete"], masse_volumique = Some(2400.0), conductivite_thermique = Some(1.04)),
    mat!("brique", ["brick"], masse_volumique = Some(1800.0), conductivite_thermique = Some(0.69)),
    mat!("bois", ["wood", "bois sec"], masse_volumique = Some(600.0), conductivite_thermique = Some(0.12)),
    mat!("polystyrène expansé", ["polystyrene expanse", "eps"], masse_volumique = Some(20.0), conductivite_thermique = Some(0.033)),
    mat!("polyéthylène", ["polyethylene", "pe"], masse_volumique = Some(950.0), capacite_thermique = Some(2302.0),
        conductivite_thermique = Some(0.46)),
    mat!("pmma", ["plexiglas", "verre acrylique"], masse_volumique = Some(1180.0), indice = Some(1.49), vitesse_son = Some(2786.0)),
    mat!("polycarbonate", [], indice = Some(1.60)),
    mat!("caoutchouc", ["rubber"], conductivite_thermique = Some(0.16)),
    mat!("éthanol", ["ethanol", "alcool"], masse_volumique = Some(789.0), capacite_thermique = Some(2440.0), indice = Some(1.361),
        fusion = Some((-114.0, Some(108.0))), ebullition = Some((78.3, Some(855.0)))),
    mat!("méthanol", ["methanol"], masse_volumique = Some(792.0), capacite_thermique = Some(2140.0)),
    mat!("glycérol", ["glycerol", "glycérine"], masse_volumique = Some(1261.0), indice = Some(1.4729)),
    mat!("benzène", ["benzene"], masse_volumique = Some(876.0), indice = Some(1.501)),
    mat!("chlorure de sodium", ["sel", "nacl"], masse_volumique = Some(2165.0), indice = Some(1.544)),
    mat!("dioxyde de carbone", ["co2"], capacite_thermique = Some(839.0), fusion = Some((-78.0, Some(184.0))),
        ebullition = Some((-78.46, Some(574.0)))),
    mat!("diazote", ["azote", "nitrogen", "n2"], capacite_thermique = Some(1040.0), fusion = Some((-210.0, Some(25.7))),
        ebullition = Some((-196.0, Some(200.0)))),
    mat!("dioxygène", ["oxygène", "oxygen", "o2"], capacite_thermique = Some(918.0), fusion = Some((-219.0, Some(13.9))),
        ebullition = Some((-183.0, Some(213.0)))),
    mat!("dihydrogène", ["hydrogène", "hydrogen", "h2"], capacite_thermique = Some(14300.0), fusion = Some((-259.0, Some(58.0))),
        ebullition = Some((-253.0, Some(455.0)))),
    mat!("hélium", ["helium", "he"], capacite_thermique = Some(5193.0), ebullition = Some((-268.93, Some(21.0)))),
    mat!("argon", ["ar"], capacite_thermique = Some(520.3)),
    mat!("ammoniac", ["ammonia", "nh3"], capacite_thermique = Some(4700.0), fusion = Some((-77.74, Some(332.17))),
        ebullition = Some((-33.34, Some(1369.0)))),
    mat!("silicium", ["silicon", "si"], resistivite = Some(2.3e3), fusion = Some((1414.0, Some(1790.0))),
        ebullition = Some((3265.0, Some(12800.0)))),
    mat!("germanium", ["ge"], resistivite = Some(0.46)),
    mat!("tissu humain", ["corps humain", "tissu"], capacite_thermique = Some(3500.0)),
];

pub fn trouver(nom: &str) -> Option<&'static Materiau> {
    let n = crate::science::normaliser_espaces(nom);
    MATERIAUX.iter().find(|m| crate::science::normaliser_espaces(m.nom) == n || m.alias.iter().any(|a| crate::science::normaliser_espaces(a) == n))
}

pub fn proposer(nom: &str) -> Option<String> {
    crate::error::suggest(&crate::science::normaliser_espaces(nom), MATERIAUX.iter().map(|m| m.nom))
}
