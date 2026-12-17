//! Gammes et modes : notes bien épelées (ré mineur harmonique : do#),
//! armures, relatifs, modes, accords de chaque degré.

use std::fmt;
use std::sync::OnceLock;

use super::accord::Accord;
use super::hauteur::{Hauteur, OCTAVE_DEFAUT};
use super::intervalle::{self, Intervalle};
use super::reglages;

pub struct TypeGamme {
    pub nom: &'static str,
    pub alias: &'static [&'static str],
    pub intervalles: Vec<Intervalle>,
    /// Décalage sur le cycle des quintes vers la gamme majeure de même armure
    /// (mineur : -3, dorien : -2…).
    pub quintes: i32,
}

const CATALOGUE: &[(&str, &[&str], &str, i32)] = &[
    ("majeur", &["majeure", "major", "ionien", "ionian", "maj"], "1 2M 3M 4J 5J 6M 7M", 0),
    ("mineur", &["mineure", "minor", "mineur_naturel", "mineure_naturelle", "eolien", "aeolian", "min", "m"], "1 2M 3m 4J 5J 6m 7m", -3),
    ("mineur harmonique", &["mineure_harmonique", "harmonique", "harmonic_minor"], "1 2M 3m 4J 5J 6m 7M", -3),
    ("mineur mélodique", &["mineure_melodique", "melodique", "melodic_minor", "mineur_jazz"], "1 2M 3m 4J 5J 6M 7M", -3),
    ("dorien", &["dorian"], "1 2M 3m 4J 5J 6M 7m", -2),
    ("phrygien", &["phrygian"], "1 2m 3m 4J 5J 6m 7m", -4),
    ("lydien", &["lydian"], "1 2M 3M 4A 5J 6M 7M", 1),
    ("mixolydien", &["mixolydian"], "1 2M 3M 4J 5J 6M 7m", -1),
    ("locrien", &["locrian"], "1 2m 3m 4J 5d 6m 7m", -5),
    ("pentatonique majeure", &["pentatonique", "pentatonique_majeur", "pentatonic", "major_pentatonic"], "1 2M 3M 5J 6M", 0),
    ("pentatonique mineure", &["pentatonique_mineur", "minor_pentatonic"], "1 3m 4J 5J 7m", -3),
    ("blues", &["blues_mineur", "blues_mineure"], "1 3m 4J 5d 5J 7m", -3),
    ("blues majeur", &["blues_majeure", "major_blues"], "1 2M 3m 3M 5J 6M", 0),
    ("chromatique", &["chromatic"], "1 1A 2M 2A 3M 4J 4A 5J 5A 6M 6A 7M", 0),
    ("par tons", &["tons", "gamme_par_tons", "whole_tone", "hexatonique"], "1 2M 3M 4A 5A 6A", 0),
    ("diminuée ton demi-ton", &["diminuee", "diminuee_ton_demi_ton", "octatonique", "diminished"], "1 2M 3m 4J 5d 6m 6M 7M", -3),
    ("diminuée demi-ton ton", &["diminuee_demi_ton_ton", "dominante_diminuee", "half_whole"], "1 2m 3m 3M 4A 5J 6M 7m", -1),
    ("altérée", &["alteree", "super_locrien", "altered"], "1 2m 3m 4d 5d 6m 7m", -5),
    ("lydien dominant", &["lydien_dominante", "acoustique", "lydian_dominant"], "1 2M 3M 4A 5J 6M 7m", -1),
    ("lydien augmenté", &["lydien_augmente", "lydian_augmented"], "1 2M 3M 4A 5A 6M 7M", 1),
    ("mixolydien b6", &["mixolydien_b6", "hindou", "mixolydian_b6"], "1 2M 3M 4J 5J 6m 7m", -1),
    ("dorien b2", &["dorien_b2", "phrygien_6", "dorian_b2"], "1 2m 3m 4J 5J 6M 7m", -2),
    ("locrien #2", &["locrien_#2", "locrien_2", "demi_diminue", "locrian_#2"], "1 2M 3m 4J 5d 6m 7m", -5),
    ("majeur harmonique", &["majeure_harmonique", "harmonic_major"], "1 2M 3M 4J 5J 6m 7M", 0),
    ("phrygien dominant", &["phrygien_dominante", "espagnole", "flamenco", "phrygian_dominant"], "1 2m 3M 4J 5J 6m 7m", -4),
    ("hongroise mineure", &["hongroise", "tzigane", "gitane", "hungarian_minor"], "1 2M 3m 4A 5J 6m 7M", -3),
    ("double harmonique", &["arabe", "byzantine", "double_harmonic"], "1 2m 3M 4J 5J 6m 7M", 0),
    ("napolitaine majeure", &["napolitaine_majeur", "neapolitan_major"], "1 2m 3m 4J 5J 6M 7M", -3),
    ("napolitaine mineure", &["napolitaine", "napolitaine_mineur", "neapolitan_minor"], "1 2m 3m 4J 5J 6m 7M", -3),
    ("bebop dominante", &["bebop", "bebop_dominant"], "1 2M 3M 4J 5J 6M 7m 7M", -1),
    ("bebop majeure", &["bebop_majeur", "bebop_major"], "1 2M 3M 4J 5J 5A 6M 7M", 0),
    ("persane", &["persian"], "1 2m 3M 4J 5d 6m 7M", 0),
    ("énigmatique", &["enigmatique", "enigmatic"], "1 2m 3M 4A 5A 6A 7M", 0),
    ("hirajoshi", &["japonaise"], "1 2M 3m 5J 6m", -3),
    ("in-sen", &["in_sen", "insen"], "1 2m 4J 5J 7m", -4),
    ("iwato", &[], "1 2m 4J 5d 7m", -5),
    ("kumoi", &[], "1 2M 3m 5J 6M", -2),
    ("égyptienne", &["egyptienne", "egyptian", "suspendue"], "1 2M 4J 5J 7m", -2),
    ("prometheus", &["promethee"], "1 2M 3M 4A 6M 7m", 0),
];

pub fn catalogue() -> &'static [TypeGamme] {
    static C: OnceLock<Vec<TypeGamme>> = OnceLock::new();
    C.get_or_init(|| {
        CATALOGUE
            .iter()
            .map(|(nom, alias, ivs, quintes)| TypeGamme {
                nom,
                alias,
                intervalles: ivs.split(' ').map(|s| intervalle::lire(s).expect("intervalle de gamme")).collect(),
                quintes: *quintes,
            })
            .collect()
    })
}

pub fn type_par_nom(nom: &str) -> Option<usize> {
    let n = crate::jeu::couleur::normaliser_nom(nom);
    catalogue().iter().position(|t| crate::jeu::couleur::normaliser_nom(t.nom) == n || t.alias.contains(&n.as_str()) || t.alias.contains(&nom.trim()))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gamme {
    pub tonique: Hauteur,
    /// Indice dans le catalogue ; `None` : gamme faite d'intervalles donnés.
    pub type_: Option<usize>,
    pub intervalles: Vec<Intervalle>,
    pub nom_type: String,
}

/// Quintes de la gamme majeure d'une tonique (do = 0, sol = 1, fa = -1).
pub fn quintes_tonique(h: &Hauteur) -> i32 {
    [0, 2, 4, -1, 1, 3, 5][h.lettre as usize] + 7 * h.alteration as i32
}

impl Gamme {
    pub fn new(tonique: Hauteur, type_: usize) -> Self {
        let t = &catalogue()[type_];
        Gamme { tonique, type_: Some(type_), intervalles: t.intervalles.clone(), nom_type: t.nom.to_string() }
    }

    pub fn depuis_intervalles(tonique: Hauteur, mut intervalles: Vec<Intervalle>) -> Self {
        intervalles.sort_by_key(|i| (i.demi_tons, i.degres));
        intervalles.dedup();
        if intervalles.first() != Some(&Intervalle::UNISSON) {
            intervalles.insert(0, Intervalle::UNISSON);
        }
        match catalogue().iter().position(|t| t.intervalles == intervalles) {
            Some(i) => Gamme::new(tonique, i),
            None => Gamme { tonique, type_: None, intervalles, nom_type: "personnalisée".into() },
        }
    }

    pub fn type_gamme(&self) -> Option<&'static TypeGamme> {
        self.type_.map(|i| &catalogue()[i])
    }

    /// Notes de la gamme (une octave, sans répéter la tonique).
    pub fn notes(&self) -> Vec<Hauteur> {
        self.intervalles.iter().map(|i| i.appliquer(&self.tonique)).collect()
    }

    /// Notes placées sur `octaves` octaves, tonique finale comprise.
    pub fn notes_placees(&self, octaves: i32) -> Vec<Hauteur> {
        let t = self.tonique.placee();
        let mut v = Vec::new();
        for o in 0..octaves.max(1) {
            let base = Intervalle::OCTAVE.fois(o).appliquer(&t);
            v.extend(self.intervalles.iter().map(|i| i.appliquer(&base)));
        }
        v.push(Intervalle::OCTAVE.fois(octaves.max(1)).appliquer(&t));
        v
    }

    /// Degré `n` (1 = tonique ; au-delà du nombre de notes, octave suivante ;
    /// 0 ou négatif : en dessous).
    pub fn degre(&self, n: i32) -> Hauteur {
        let k = self.intervalles.len() as i32;
        let i = n - 1;
        let octave = i.div_euclid(k);
        let iv = self.intervalles[i.rem_euclid(k) as usize].plus(&Intervalle::OCTAVE.fois(octave));
        iv.appliquer(&self.tonique)
    }

    /// Numéro du degré d'une note (classe de hauteur), s'il en fait partie.
    pub fn degre_de(&self, h: &Hauteur) -> Option<i32> {
        self.notes().iter().position(|n| n.classe() == h.classe()).map(|i| i as i32 + 1)
    }

    pub fn contient(&self, h: &Hauteur) -> bool {
        self.degre_de(h).is_some()
    }

    /// Nombre de quintes de l'armure (positif : dièses, négatif : bémols).
    pub fn quintes(&self) -> i32 {
        let decalage = match self.type_gamme() {
            Some(t) => t.quintes,
            None => if self.intervalles.iter().any(|i| i.degres == 2 && i.demi_tons == 3) { -3 } else { 0 },
        };
        quintes_tonique(&self.tonique) + decalage
    }

    /// Altérations de l'armure, dans l'ordre (fa# do# sol#… ou sib mib lab…).
    pub fn armure(&self) -> Vec<Hauteur> {
        armure_quintes(self.quintes())
    }

    pub fn mineure(&self) -> bool {
        self.intervalles.iter().any(|i| i.degres == 2 && i.demi_tons == 3)
            && !self.intervalles.iter().any(|i| i.degres == 2 && i.demi_tons == 4)
    }

    /// Relatif : même armure, mode majeur ↔ mineur.
    pub fn relative(&self) -> Gamme {
        let maj = type_par_nom("majeur").unwrap();
        let min = type_par_nom("mineur").unwrap();
        if self.mineure() {
            Gamme::new(intervalle::lire("3m").unwrap().appliquer(&self.tonique), maj)
        } else {
            Gamme::new(intervalle::lire("6M").unwrap().appliquer(&self.tonique), min)
        }
    }

    /// Homonyme : même tonique, autre mode.
    pub fn homonyme(&self) -> Gamme {
        let maj = type_par_nom("majeur").unwrap();
        let min = type_par_nom("mineur").unwrap();
        Gamme::new(self.tonique, if self.mineure() { maj } else { min })
    }

    /// Mode commençant au degré `k` (1 = la gamme elle-même).
    pub fn mode(&self, k: i32) -> Gamme {
        let n = self.intervalles.len() as i32;
        let k = (k - 1).rem_euclid(n);
        let base = self.intervalles[k as usize];
        let tonique = base.appliquer(&self.tonique);
        let ivs: Vec<Intervalle> = (0..n)
            .map(|j| {
                let i = self.intervalles[((k + j) % n) as usize];
                let i = if k + j >= n { i.plus(&Intervalle::OCTAVE) } else { i };
                Intervalle::new(i.degres - base.degres, i.demi_tons - base.demi_tons)
            })
            .collect();
        Gamme::depuis_intervalles(tonique, ivs)
    }

    /// Accords de chaque degré (tierces superposées dans la gamme) : 3 notes
    /// (triades) ou 4 (accords de septième).
    pub fn accords(&self, nb_notes: usize) -> Vec<Accord> {
        let n = self.intervalles.len() as i32;
        let t = self.tonique.placee();
        let ancre = Gamme { tonique: t, ..self.clone() };
        (1..=n)
            .map(|d| {
                let racine = ancre.degre(d);
                let ivs: Vec<Intervalle> = (0..nb_notes as i32).map(|j| Intervalle::entre(&racine, &ancre.degre(d + 2 * j))).collect();
                let r = if self.tonique.octave.is_none() { racine.sans_octave() } else { racine };
                Accord::depuis_intervalles(r, ivs)
            })
            .collect()
    }

    pub fn transposer(&self, i: &Intervalle) -> Gamme {
        Gamme { tonique: i.appliquer(&self.tonique), ..self.clone() }
    }

    /// Nom : « ré mineur harmonique ».
    pub fn nom(&self) -> String {
        format!("{} {}", self.tonique.nom_classe(reglages::anglais()), self.nom_type)
    }
}

impl fmt::Display for Gamme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let notes: Vec<String> = self.notes().iter().map(|h| h.to_string()).collect();
        write!(f, "{} ({})", self.nom(), notes.join(" "))
    }
}

/// Altérations d'une armure de `q` quintes.
pub fn armure_quintes(q: i32) -> Vec<Hauteur> {
    // Ordre des dièses : fa do sol ré la mi si ; des bémols : si mi la ré sol do fa.
    let dieses = [3u8, 0, 4, 1, 5, 2, 6];
    let bemols = [6u8, 2, 5, 1, 4, 0, 3];
    let mut v = Vec::new();
    if q > 0 {
        for k in 0..q {
            let l = dieses[(k % 7) as usize];
            v.push(Hauteur::new(l, 1 + (k / 7) as i8, None));
        }
    } else {
        for k in 0..(-q) {
            let l = bemols[(k % 7) as usize];
            v.push(Hauteur::new(l, -1 - (k / 7) as i8, None));
        }
    }
    v
}

/// Altération de chaque lettre (do … si) sous une armure de `q` quintes.
pub fn alterations_armure(q: i32) -> [i8; 7] {
    let mut a = [0i8; 7];
    for h in armure_quintes(q) {
        a[h.lettre as usize] = h.alteration;
    }
    a
}

/// Tonique majeure (ou mineure) d'une armure de `q` quintes.
pub fn tonique_de_quintes(q: i32, mineur: bool) -> Hauteur {
    let q = if mineur { q + 3 } else { q };
    // Lettre : do sol ré la mi si fa# … : quintes successives depuis do.
    let lettres = [0u8, 4, 1, 5, 2, 6, 3];
    let i = q.rem_euclid(7) as usize;
    let lettre = lettres[i];
    let base = [0, 2, 4, -1, 1, 3, 5][lettre as usize];
    let alteration = ((q - base) / 7) as i8;
    Hauteur::new(lettre, alteration, None)
}

/// Lit « ré mineur », « Do majeur », « fa# mineur harmonique », « D dorian »,
/// « Am » (la mineur), « Eb » (mi bémol majeur).
pub fn lire(texte: &str) -> Option<Gamme> {
    let t = texte.trim();
    let (tonique, reste) = super::hauteur::lire_prefixe_sans_octave(t)?;
    let reste = reste.trim().trim_start_matches(['_', '-']).trim();
    let type_ = if reste.is_empty() {
        type_par_nom("majeur")?
    } else {
        type_par_nom(reste)?
    };
    Some(Gamme::new(tonique, type_))
}

pub fn defaut_octave(g: &Gamme) -> Gamme {
    Gamme { tonique: g.tonique.avec_octave(g.tonique.octave.unwrap_or(OCTAVE_DEFAUT)), ..g.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noms(v: &[Hauteur]) -> String {
        v.iter().map(|h| h.nom(false)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn gammes_epelees() {
        assert_eq!(noms(&lire("do majeur").unwrap().notes()), "do ré mi fa sol la si");
        assert_eq!(noms(&lire("ré mineur harmonique").unwrap().notes()), "ré mi fa sol la sib do#");
        assert_eq!(noms(&lire("fa# majeur").unwrap().notes()), "fa# sol# la# si do# ré# mi#");
        assert_eq!(noms(&lire("mib majeur").unwrap().notes()), "mib fa sol lab sib do ré");
        assert_eq!(noms(&lire("la pentatonique mineure").unwrap().notes()), "la do ré mi sol");
        assert_eq!(noms(&lire("D dorian").unwrap().notes()), "ré mi fa sol la si do");
        assert_eq!(noms(&lire("do blues").unwrap().notes()), "do mib fa solb sol sib");
        assert_eq!(lire("Am").unwrap().nom(), "la mineur");
    }

    #[test]
    fn armures() {
        assert_eq!(noms(&lire("ré majeur").unwrap().armure()), "fa# do#");
        assert_eq!(noms(&lire("do mineur").unwrap().armure()), "sib mib lab");
        assert_eq!(lire("la mineur").unwrap().quintes(), 0);
        assert_eq!(lire("ré dorien").unwrap().quintes(), 0);
        assert_eq!(tonique_de_quintes(-2, false).nom(false), "sib");
        assert_eq!(tonique_de_quintes(3, true).nom(false), "fa#");
        assert_eq!(tonique_de_quintes(7, false).nom(false), "do#");
    }

    #[test]
    fn relatifs_et_modes() {
        assert_eq!(lire("do majeur").unwrap().relative().nom(), "la mineur");
        assert_eq!(lire("mi mineur").unwrap().relative().nom(), "sol majeur");
        assert_eq!(lire("do majeur").unwrap().mode(2).nom(), "ré dorien");
        assert_eq!(lire("do majeur").unwrap().mode(5).nom(), "sol mixolydien");
        assert_eq!(lire("la mineur mélodique").unwrap().mode(4).nom(), "ré lydien dominant");
    }

    #[test]
    fn accords_des_degres() {
        let a: Vec<String> = lire("do majeur").unwrap().accords(3).iter().map(|a| a.symbole(false)).collect();
        assert_eq!(a.join(" "), "Do Rém Mim Fa Sol Lam Sidim");
        let a: Vec<String> = lire("do majeur").unwrap().accords(4).iter().map(|a| a.symbole(false)).collect();
        assert_eq!(a.join(" "), "Domaj7 Rém7 Mim7 Famaj7 Sol7 Lam7 Sim7b5");
        let a: Vec<String> = lire("la mineur harmonique").unwrap().accords(3).iter().map(|a| a.symbole(false)).collect();
        assert_eq!(a.join(" "), "Lam Sidim Doaug Rém Mi Fa Sol#dim");
    }
}
