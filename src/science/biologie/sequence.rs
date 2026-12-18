//! Séquences biologiques : ADN, ARN, protéines. Code génétique (tables du
//! NCBI 1, 2, 4 et 11), acides aminés, traduction et cadres de lecture,
//! ORF, motifs (codes IUPAC), enzymes de restriction, température de
//! fusion des amorces, mutations, FASTA.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Adn,
    Arn,
    Proteine,
}

impl Genre {
    pub fn nom(self) -> &'static str {
        match self {
            Genre::Adn => "ADN",
            Genre::Arn => "ARN",
            Genre::Proteine => "protéine",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sequence {
    pub genre: Genre,
    /// Résidus en majuscules (codes IUPAC ; `-` pour un trou d'alignement).
    pub residus: String,
    pub nom: Option<String>,
}

const IUPAC_ADN: &str = "ACGTRYSWKMBDHVN-";
const IUPAC_ARN: &str = "ACGURYSWKMBDHVN-";
const ACIDES: &str = "ACDEFGHIKLMNPQRSTVWYBZXUO*-";

pub fn nettoyer(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && !c.is_ascii_digit()).flat_map(char::to_uppercase).collect()
}

impl Sequence {
    pub fn new(genre: Genre, texte: &str) -> Result<Sequence, String> {
        let residus = nettoyer(texte);
        let permis = match genre {
            Genre::Adn => IUPAC_ADN,
            Genre::Arn => IUPAC_ARN,
            Genre::Proteine => ACIDES,
        };
        if let Some((i, c)) = residus.chars().enumerate().find(|(_, c)| !permis.contains(*c)) {
            let mut e = format!("{} : « {c} » (position {}) n'est pas un code permis", genre.nom(), i + 1);
            if genre == Genre::Adn && c == 'U' {
                e += " (U appartient à l'ARN : arn(…))";
            } else if genre == Genre::Arn && c == 'T' {
                e += " (T appartient à l'ADN : adn(…))";
            }
            return Err(e);
        }
        Ok(Sequence { genre, residus, nom: None })
    }

    /// Devine la nature : ADN, ARN (U sans T) ou protéine.
    pub fn deviner(texte: &str) -> Result<Sequence, String> {
        let r = nettoyer(texte);
        let nucleique = r.chars().all(|c| "ACGTUN-".contains(c));
        if nucleique && !r.is_empty() {
            if r.contains('U') && !r.contains('T') {
                return Sequence::new(Genre::Arn, &r);
            }
            return Sequence::new(Genre::Adn, &r);
        }
        Sequence::new(Genre::Proteine, &r)
    }

    pub fn len(&self) -> usize {
        self.residus.len()
    }

    pub fn is_empty(&self) -> bool {
        self.residus.is_empty()
    }

    pub fn afficher(&self) -> String {
        let s = &self.residus;
        if s.len() > 60 {
            format!("{} {}…{} ({} {})", self.genre.nom(), &s[..30], &s[s.len() - 10..], s.len(), if self.genre == Genre::Proteine { "acides aminés" } else { "nt" })
        } else {
            format!("{} {s}", self.genre.nom())
        }
    }
}

// ─── Complémentarité ─────────────────────────────────────────────────────

pub fn complement_base(c: char, arn: bool) -> char {
    match c {
        'A' => if arn { 'U' } else { 'T' },
        'T' | 'U' => 'A',
        'G' => 'C',
        'C' => 'G',
        'R' => 'Y',
        'Y' => 'R',
        'K' => 'M',
        'M' => 'K',
        'B' => 'V',
        'V' => 'B',
        'D' => 'H',
        'H' => 'D',
        x => x,
    }
}

pub fn complement(s: &Sequence) -> Result<Sequence, String> {
    if s.genre == Genre::Proteine {
        return Err("une protéine n'a pas de brin complémentaire".into());
    }
    let arn = s.genre == Genre::Arn;
    Ok(Sequence { residus: s.residus.chars().map(|c| complement_base(c, arn)).collect(), ..s.clone() })
}

pub fn complement_inverse(s: &Sequence) -> Result<Sequence, String> {
    let c = complement(s)?;
    Ok(Sequence { residus: c.residus.chars().rev().collect(), ..c })
}

/// Transcription du brin codant (T → U) ; `matrice` : le brin donné est
/// le brin transcrit (complément inverse d'abord).
pub fn transcrire(s: &Sequence, matrice: bool) -> Result<Sequence, String> {
    if s.genre != Genre::Adn {
        return Err("seul l'ADN se transcrit".into());
    }
    let codant = if matrice { complement_inverse(s)? } else { s.clone() };
    Ok(Sequence { genre: Genre::Arn, residus: codant.residus.replace('T', "U"), nom: s.nom.clone() })
}

/// Transcription inverse : ARN → ADN complémentaire (ADNc, brin codant).
pub fn retrotranscrire(s: &Sequence) -> Result<Sequence, String> {
    if s.genre != Genre::Arn {
        return Err("seul l'ARN se rétrotranscrit".into());
    }
    Ok(Sequence { genre: Genre::Adn, residus: s.residus.replace('U', "T"), nom: s.nom.clone() })
}

// ─── Code génétique ──────────────────────────────────────────────────────

/// Code standard, codons dans l'ordre TCAG × TCAG × TCAG (comme le NCBI).
const STANDARD: &str = "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG";
const BASES: [char; 4] = ['T', 'C', 'A', 'G'];

pub fn table_code(n: u32) -> Result<String, String> {
    let mut t: Vec<char> = STANDARD.chars().collect();
    let pos = |codon: &str| -> usize {
        codon.chars().fold(0, |acc, c| acc * 4 + BASES.iter().position(|&b| b == c).unwrap_or(0))
    };
    match n {
        1 | 11 => {}
        2 => {
            // Mitochondries des vertébrés
            t[pos("AGA")] = '*';
            t[pos("AGG")] = '*';
            t[pos("ATA")] = 'M';
            t[pos("TGA")] = 'W';
        }
        4 => {
            // Mitochondries des moisissures, mycoplasmes
            t[pos("TGA")] = 'W';
        }
        _ => return Err(format!("table du code génétique {n} inconnue (1 standard, 2 mitochondries des vertébrés, 4 mycoplasmes, 11 bactéries)")),
    }
    Ok(t.into_iter().collect())
}

/// Acide aminé d'un codon (ADN ou ARN) ; `X` s'il est ambigu.
pub fn codon(c: &str, table: &str) -> char {
    let mut idx = 0usize;
    for b in c.chars() {
        let b = if b == 'U' { 'T' } else { b };
        match BASES.iter().position(|&x| x == b) {
            Some(i) => idx = idx * 4 + i,
            None => return 'X',
        }
    }
    table.chars().nth(idx).unwrap_or('X')
}

pub fn codons_debut(n: u32) -> &'static [&'static str] {
    match n {
        2 => &["ATG", "ATA", "ATT", "ATC", "GTG"],
        11 => &["ATG", "GTG", "TTG", "CTG", "ATT", "ATC", "ATA"],
        _ => &["ATG"],
    }
}

/// Traduction depuis le premier nucléotide ; `arret` : s'arrête au premier
/// codon stop (exclu).
pub fn traduire(s: &Sequence, table: u32, arret: bool) -> Result<Sequence, String> {
    if s.genre == Genre::Proteine {
        return Err("une protéine est déjà traduite".into());
    }
    let t = table_code(table)?;
    let r: Vec<char> = s.residus.chars().filter(|c| *c != '-').collect();
    let mut p = String::new();
    for ch in r.chunks(3) {
        if ch.len() < 3 {
            break;
        }
        let aa = codon(&ch.iter().collect::<String>(), &t);
        if arret && aa == '*' {
            break;
        }
        p.push(aa);
    }
    Ok(Sequence { genre: Genre::Proteine, residus: p, nom: s.nom.clone() })
}

pub struct Orf {
    pub debut: usize,
    pub fin: usize,
    /// +1 ou −1.
    pub brin: i8,
    pub cadre: i8,
    pub proteine: String,
}

/// Cadres ouverts de lecture : d'un codon start au premier stop, au moins
/// `min_aa` acides aminés ; positions sur le brin donné (1 = premier nt).
pub fn orfs(s: &Sequence, table: u32, min_aa: usize, deux_brins: bool) -> Result<Vec<Orf>, String> {
    let t = table_code(table)?;
    let debuts = codons_debut(table);
    let adn: String = s.residus.replace('U', "T");
    let n = adn.len();
    let mut res = Vec::new();
    let brins: Vec<(i8, String)> = if deux_brins {
        vec![(1, adn.clone()), (-1, complement_inverse(&Sequence { genre: Genre::Adn, residus: adn.clone(), nom: None })?.residus)]
    } else {
        vec![(1, adn.clone())]
    };
    for (brin, seq) in brins {
        let b: Vec<char> = seq.chars().collect();
        for cadre in 0..3 {
            let mut i = cadre;
            while i + 3 <= b.len() {
                let c: String = b[i..i + 3].iter().collect();
                if debuts.contains(&c.as_str()) {
                    let mut j = i;
                    let mut p = String::new();
                    let mut fini = false;
                    while j + 3 <= b.len() {
                        let aa = codon(&b[j..j + 3].iter().collect::<String>(), &t);
                        if aa == '*' {
                            fini = true;
                            break;
                        }
                        p.push(if j == i { 'M' } else { aa });
                        j += 3;
                    }
                    if fini && p.len() >= min_aa {
                        let (d, f) = (i + 1, j + 3);
                        let (debut, fin) = if brin == 1 { (d, f) } else { (n - f + 1, n - d + 1) };
                        res.push(Orf { debut, fin, brin, cadre: (cadre as i8 + 1) * brin, proteine: p });
                        i = j + 3;
                        continue;
                    }
                }
                i += 3;
            }
        }
    }
    res.sort_by_key(|o| std::cmp::Reverse(o.proteine.len()));
    Ok(res)
}

// ─── Acides aminés ───────────────────────────────────────────────────────

pub struct AcideAmine {
    pub code: char,
    pub abrev: &'static str,
    pub nom: &'static str,
    /// Formule du résidu (acide aminé moins une molécule d'eau).
    pub residu: &'static str,
    /// Échelle d'hydropathie de Kyte et Doolittle (1982).
    pub hydropathie: f64,
    /// pKa de la chaîne latérale (valeurs d'EMBOSS) s'il y en a un.
    pub pka: Option<f64>,
    pub classe: &'static str,
    pub essentiel: bool,
}

#[allow(clippy::too_many_arguments)]
const fn aa(code: char, abrev: &'static str, nom: &'static str, residu: &'static str, hydropathie: f64, pka: Option<f64>, classe: &'static str, essentiel: bool) -> AcideAmine {
    AcideAmine { code, abrev, nom, residu, hydropathie, pka, classe, essentiel }
}

pub static ACIDES_AMINES: &[AcideAmine] = &[
    aa('A', "Ala", "alanine", "C3H5NO", 1.8, None, "apolaire", false),
    aa('R', "Arg", "arginine", "C6H12N4O", -4.5, Some(12.5), "basique", false),
    aa('N', "Asn", "asparagine", "C4H6N2O2", -3.5, None, "polaire", false),
    aa('D', "Asp", "acide aspartique", "C4H5NO3", -3.5, Some(3.9), "acide", false),
    aa('C', "Cys", "cystéine", "C3H5NOS", 2.5, Some(8.5), "polaire", false),
    aa('Q', "Gln", "glutamine", "C5H8N2O2", -3.5, None, "polaire", false),
    aa('E', "Glu", "acide glutamique", "C5H7NO3", -3.5, Some(4.1), "acide", false),
    aa('G', "Gly", "glycine", "C2H3NO", -0.4, None, "apolaire", false),
    aa('H', "His", "histidine", "C6H7N3O", -3.2, Some(6.5), "basique", true),
    aa('I', "Ile", "isoleucine", "C6H11NO", 4.5, None, "apolaire", true),
    aa('L', "Leu", "leucine", "C6H11NO", 3.8, None, "apolaire", true),
    aa('K', "Lys", "lysine", "C6H12N2O", -3.9, Some(10.8), "basique", true),
    aa('M', "Met", "méthionine", "C5H9NOS", 1.9, None, "apolaire", true),
    aa('F', "Phe", "phénylalanine", "C9H9NO", 2.8, None, "apolaire", true),
    aa('P', "Pro", "proline", "C5H7NO", -1.6, None, "apolaire", false),
    aa('S', "Ser", "sérine", "C3H5NO2", -0.8, None, "polaire", false),
    aa('T', "Thr", "thréonine", "C4H7NO2", -0.7, None, "polaire", true),
    aa('W', "Trp", "tryptophane", "C11H10N2O", -0.9, None, "apolaire", true),
    aa('Y', "Tyr", "tyrosine", "C9H9NO2", -1.3, Some(10.1), "polaire", false),
    aa('V', "Val", "valine", "C5H9NO", 4.2, None, "apolaire", true),
    aa('U', "Sec", "sélénocystéine", "C3H5NOSe", 0.0, None, "polaire", false),
    aa('O', "Pyl", "pyrrolysine", "C12H19N3O2", 0.0, None, "basique", false),
];

pub fn acide_amine(c: char) -> Option<&'static AcideAmine> {
    ACIDES_AMINES.iter().find(|a| a.code == c)
}

pub fn trouver_acide_amine(t: &str) -> Option<&'static AcideAmine> {
    let n = crate::science::normaliser_espaces(t);
    ACIDES_AMINES.iter().find(|a| {
        (t.len() == 1 && a.code.to_string() == t.to_uppercase()) || a.abrev.eq_ignore_ascii_case(t) || crate::science::normaliser_espaces(a.nom) == n
    })
}

/// pKa des extrémités (EMBOSS).
pub const PKA_N_TERM: f64 = 8.6;
pub const PKA_C_TERM: f64 = 3.6;

/// Charge nette d'une protéine à un pH donné.
pub fn charge(p: &str, ph: f64) -> f64 {
    let positif = |pka: f64| 1.0 / (1.0 + 10f64.powf(ph - pka));
    let negatif = |pka: f64| -1.0 / (1.0 + 10f64.powf(pka - ph));
    let mut q = positif(PKA_N_TERM) + negatif(PKA_C_TERM);
    for c in p.chars() {
        if let Some(a) = acide_amine(c) {
            if let Some(pka) = a.pka {
                q += match a.classe {
                    "basique" => positif(pka),
                    _ => negatif(pka),
                };
            }
        }
    }
    q
}

/// Point isoélectrique : pH où la charge s'annule (dichotomie).
pub fn point_isoelectrique(p: &str) -> f64 {
    let (mut lo, mut hi) = (0.0, 14.0);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if charge(p, mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// GRAVY : moyenne de l'hydropathie de Kyte et Doolittle.
pub fn gravy(p: &str) -> f64 {
    let v: Vec<f64> = p.chars().filter_map(acide_amine).map(|a| a.hydropathie).collect();
    if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
}

pub fn profil_hydropathie(p: &str, fenetre: usize) -> Vec<f64> {
    let v: Vec<f64> = p.chars().filter_map(acide_amine).map(|a| a.hydropathie).collect();
    if fenetre == 0 || v.len() < fenetre {
        return Vec::new();
    }
    v.windows(fenetre).map(|w| w.iter().sum::<f64>() / fenetre as f64).collect()
}

/// Coefficient d'extinction molaire à 280 nm (Pace et al., 1995) :
/// (cystéines réduites, cystines).
pub fn extinction(p: &str) -> (f64, f64) {
    let n = |c: char| p.chars().filter(|x| *x == c).count() as f64;
    let base = 5500.0 * n('W') + 1490.0 * n('Y');
    (base, base + 125.0 * (n('C') / 2.0).floor())
}

// ─── Formules chimiques des polymères ────────────────────────────────────

/// Formule chimique d'une séquence (chaîne linéaire, extrémités libres :
/// 5'-OH et 3'-OH pour un acide nucléique, sans phosphate en 5').
pub fn formule(s: &Sequence) -> Result<String, String> {
    let mut atomes: std::collections::BTreeMap<&str, i64> = Default::default();
    let mut ajouter = |f: &str, k: i64| -> Result<(), String> {
        let x = crate::science::chimie::formule::lire(f)?;
        for (a, n) in x.atomes {
            let sym = crate::science::chimie::element::par_z(a.0 as u32).map_or("?", |e| e.sym);
            *atomes.entry(sym).or_insert(0) += n * k;
        }
        Ok(())
    };
    let r: String = s.residus.chars().filter(|c| *c != '-').collect();
    if r.is_empty() {
        return Err("séquence vide".into());
    }
    match s.genre {
        Genre::Proteine => {
            for c in r.chars() {
                let a = acide_amine(c).ok_or_else(|| format!("acide aminé « {c} » sans formule (ambigu)"))?;
                ajouter(a.residu, 1)?;
            }
            ajouter("H2O", 1)?;
        }
        Genre::Adn | Genre::Arn => {
            for c in r.chars() {
                let f = match (s.genre, c) {
                    (Genre::Adn, 'A') => "C10H12N5O5P",
                    (Genre::Adn, 'C') => "C9H12N3O6P",
                    (Genre::Adn, 'G') => "C10H12N5O6P",
                    (Genre::Adn, 'T') => "C10H13N2O7P",
                    (Genre::Arn, 'A') => "C10H12N5O6P",
                    (Genre::Arn, 'C') => "C9H12N3O7P",
                    (Genre::Arn, 'G') => "C10H12N5O7P",
                    (Genre::Arn, 'U') => "C9H11N2O8P",
                    _ => return Err(format!("base « {c} » sans formule (ambiguë)")),
                };
                ajouter(f, 1)?;
            }
            // 5'-OH : un phosphate de moins (−HPO3), plus les extrémités (+H2O).
            ajouter("HPO3", -1)?;
            ajouter("H2O", 1)?;
        }
    }
    // Ordre de Hill
    let mut cles: Vec<&&str> = atomes.keys().collect();
    cles.sort_by_key(|s| (match **s { "C" => 0, "H" => 1, _ => 2 }, s.to_string()));
    Ok(cles.iter().filter(|k| atomes[**k] != 0).map(|k| if atomes[*k] == 1 { k.to_string() } else { format!("{k}{}", atomes[*k]) }).collect())
}

// ─── Motifs, restriction ─────────────────────────────────────────────────

/// Le nucléotide `b` correspond-il au code IUPAC `m` ?
pub fn correspond(m: char, b: char) -> bool {
    let b = if b == 'U' { 'T' } else { b };
    let m = if m == 'U' { 'T' } else { m };
    match m {
        'N' => true,
        'R' => "AG".contains(b),
        'Y' => "CT".contains(b),
        'S' => "GC".contains(b),
        'W' => "AT".contains(b),
        'K' => "GT".contains(b),
        'M' => "AC".contains(b),
        'B' => "CGT".contains(b),
        'D' => "AGT".contains(b),
        'H' => "ACT".contains(b),
        'V' => "ACG".contains(b),
        x => x == b,
    }
}

/// Positions (1 = première) où commence le motif ; codes IUPAC pour les
/// acides nucléiques, `X` pour n'importe quel acide aminé.
pub fn chercher(s: &Sequence, motif: &str) -> Vec<usize> {
    let m: Vec<char> = nettoyer(motif).chars().collect();
    let r: Vec<char> = s.residus.chars().collect();
    if m.is_empty() || m.len() > r.len() {
        return Vec::new();
    }
    (0..=r.len() - m.len()).filter(|&i| {
        m.iter().zip(&r[i..]).all(|(&a, &b)| if s.genre == Genre::Proteine { a == 'X' || a == b } else { correspond(a, b) })
    }).map(|i| i + 1).collect()
}

/// Enzymes de restriction : (nom, site, position de coupure sur le brin
/// 5'→3', comptée depuis le début du site). REBASE.
pub static ENZYMES: &[(&str, &str, usize)] = &[
    ("AluI", "AGCT", 2), ("ApaI", "GGGCCC", 5), ("AvrII", "CCTAGG", 1), ("BamHI", "GGATCC", 1), ("BglII", "AGATCT", 1),
    ("ClaI", "ATCGAT", 2), ("EcoRI", "GAATTC", 1), ("EcoRV", "GATATC", 3), ("HaeIII", "GGCC", 2), ("HindIII", "AAGCTT", 1),
    ("HpaI", "GTTAAC", 3), ("KpnI", "GGTACC", 5), ("MboI", "GATC", 0), ("MluI", "ACGCGT", 1), ("MspI", "CCGG", 1),
    ("NcoI", "CCATGG", 1), ("NdeI", "CATATG", 2), ("NheI", "GCTAGC", 1), ("NotI", "GCGGCCGC", 2), ("NsiI", "ATGCAT", 5),
    ("PstI", "CTGCAG", 5), ("PvuII", "CAGCTG", 3), ("SacI", "GAGCTC", 5), ("SalI", "GTCGAC", 1), ("Sau3AI", "GATC", 0),
    ("ScaI", "AGTACT", 3), ("SmaI", "CCCGGG", 3), ("SpeI", "ACTAGT", 1), ("SphI", "GCATGC", 5), ("TaqI", "TCGA", 1),
    ("XbaI", "TCTAGA", 1), ("XhoI", "CTCGAG", 1),
];

pub fn enzyme(nom: &str) -> Option<&'static (&'static str, &'static str, usize)> {
    ENZYMES.iter().find(|e| e.0.eq_ignore_ascii_case(nom))
}

/// Positions de coupure (après le nucléotide n°…) d'une liste d'enzymes,
/// triées.
pub fn coupures(s: &Sequence, enzymes: &[&(&str, &str, usize)]) -> Vec<(usize, &'static str)> {
    let mut v: Vec<(usize, &'static str)> = Vec::new();
    for e in enzymes {
        let nom: &'static str = ENZYMES.iter().find(|x| x.0 == e.0).map_or("?", |x| x.0);
        for p in chercher(s, e.1) {
            v.push((p - 1 + e.2, nom));
        }
    }
    v.sort();
    v.dedup();
    v
}

// ─── Température de fusion ───────────────────────────────────────────────

/// Paramètres des plus proches voisins (SantaLucia, 1998, PNAS 95:1460) :
/// ΔH (kcal/mol), ΔS (cal/(K·mol)) pour chaque doublet 5'→3'.
fn voisins(d: &str) -> Option<(f64, f64)> {
    Some(match d {
        "AA" | "TT" => (-7.9, -22.2),
        "AT" => (-7.2, -20.4),
        "TA" => (-7.2, -21.3),
        "CA" | "TG" => (-8.5, -22.7),
        "GT" | "AC" => (-8.4, -22.4),
        "CT" | "AG" => (-7.8, -21.0),
        "GA" | "TC" => (-8.2, -22.2),
        "CG" => (-10.6, -27.2),
        "GC" => (-9.8, -24.4),
        "GG" | "CC" => (-8.0, -19.9),
        _ => return None,
    })
}

/// Température de fusion (°C) d'une amorce par les plus proches voisins,
/// avec la correction de sel de SantaLucia ; `na` en mol/L, `c` (amorce)
/// en mol/L.
pub fn tm_voisins(s: &str, na: f64, c: f64) -> Result<f64, String> {
    let r: Vec<char> = s.chars().map(|c| if c == 'U' { 'T' } else { c }).collect();
    if r.len() < 2 {
        return Err("au moins deux nucléotides".into());
    }
    let (mut dh, mut ds) = (0.0, 0.0);
    for w in r.windows(2) {
        let d: String = w.iter().collect();
        let (h, s_) = voisins(&d).ok_or_else(|| format!("doublet « {d} » ambigu : Tm impossible"))?;
        dh += h;
        ds += s_;
    }
    for b in [r[0], r[r.len() - 1]] {
        if b == 'G' || b == 'C' {
            dh += 0.1;
            ds += -2.8;
        } else {
            dh += 2.3;
            ds += 4.1;
        }
    }
    let rev: String = complement_inverse(&Sequence { genre: Genre::Adn, residus: r.iter().collect(), nom: None })?.residus;
    let auto = rev == r.iter().collect::<String>();
    if auto {
        ds += -1.4;
    }
    ds += 0.368 * (r.len() as f64 - 1.0) * na.ln();
    let x = if auto { 1.0 } else { 4.0 };
    let r_gaz = 1.987_204_258_640_83;
    Ok(dh * 1000.0 / (ds + r_gaz * (c / x).ln()) - 273.15)
}

/// Règle de Wallace : 2 °C par A ou T, 4 °C par G ou C (amorces courtes).
pub fn tm_wallace(s: &str) -> f64 {
    s.chars().map(|c| match c {
        'G' | 'C' => 4.0,
        'A' | 'T' | 'U' => 2.0,
        _ => 0.0,
    }).sum()
}

// ─── Mutations ───────────────────────────────────────────────────────────

pub fn est_transition(a: char, b: char) -> bool {
    let pur = |c: char| c == 'A' || c == 'G';
    pur(a) == pur(b)
}

// ─── FASTA ───────────────────────────────────────────────────────────────

pub fn lire_fasta(t: &str) -> Result<Vec<Sequence>, String> {
    let mut v = Vec::new();
    let mut nom: Option<String> = None;
    let mut corps = String::new();
    let mut fin = |nom: &mut Option<String>, corps: &mut String| -> Result<(), String> {
        if nom.is_some() || !corps.is_empty() {
            let mut s = Sequence::deviner(corps)?;
            s.nom = nom.take();
            v.push(s);
            corps.clear();
        }
        Ok(())
    };
    for l in t.lines() {
        let l = l.trim();
        if let Some(n) = l.strip_prefix('>') {
            fin(&mut nom, &mut corps)?;
            nom = Some(n.trim().to_string());
        } else if !l.starts_with(';') {
            corps.push_str(l);
        }
    }
    fin(&mut nom, &mut corps)?;
    Ok(v)
}

pub fn ecrire_fasta(seqs: &[Sequence]) -> String {
    let mut s = String::new();
    for (i, q) in seqs.iter().enumerate() {
        s.push('>');
        s.push_str(q.nom.as_deref().unwrap_or(&format!("sequence_{}", i + 1)));
        s.push('\n');
        let r: Vec<char> = q.residus.chars().collect();
        for l in r.chunks(60) {
            s.extend(l);
            s.push('\n');
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adn(s: &str) -> Sequence {
        Sequence::new(Genre::Adn, s).unwrap()
    }

    #[test]
    fn bases() {
        assert_eq!(complement_inverse(&adn("ATGCGT")).unwrap().residus, "ACGCAT");
        assert_eq!(transcrire(&adn("ATGCGT"), false).unwrap().residus, "AUGCGU");
        assert_eq!(transcrire(&adn("ACGCAT"), true).unwrap().residus, "AUGCGU");
        assert_eq!(traduire(&adn("ATGGCCATTGTAATGGGCCGCTGAAAGGGTGCCCGATAG"), 1, false).unwrap().residus, "MAIVMGR*KGAR*");
        assert_eq!(traduire(&adn("ATGGCCATTGTAATGGGCCGCTGAAAGGGTGCCCGATAG"), 1, true).unwrap().residus, "MAIVMGR");
        assert_eq!(traduire(&adn("ATGAGATGA"), 2, false).unwrap().residus, "M*W");
        assert!(Sequence::new(Genre::Adn, "AUG").is_err());
        assert_eq!(Sequence::deviner("augc").unwrap().genre, Genre::Arn);
        assert_eq!(Sequence::deviner("MKV").unwrap().genre, Genre::Proteine);
    }

    #[test]
    fn orf_et_motifs() {
        let s = adn("CCATGAAATTTTAGCC");
        let o = orfs(&s, 1, 1, true).unwrap();
        assert_eq!((o[0].debut, o[0].fin, o[0].proteine.as_str()), (3, 14, "MKF"));
        assert_eq!(chercher(&adn("GAATTCAAGAATTC"), "GAATTC"), vec![1, 9]);
        assert_eq!(chercher(&adn("ACGTACGT"), "RCG"), vec![1, 5]);
        let ec = enzyme("ecori").unwrap();
        assert_eq!(coupures(&adn("AAGAATTCAA"), &[ec]), vec![(3, "EcoRI")]);
    }

    #[test]
    fn proteines() {
        // Insuline humaine, chaîne B : 7,4 avec les pKa d'EMBOSS (charge
        // calculée à la main : +3,16 et −3,15 à pH 7,4).
        let b = "FVNQHLCGSHLVEALYLVCGERGFFYTPKT";
        assert!((point_isoelectrique(b) - 7.42).abs() < 0.02, "{}", point_isoelectrique(b));
        assert!((gravy("AAAA") - 1.8).abs() < 1e-12);
        assert_eq!(extinction("WYC").0, 6990.0);
        let f = formule(&Sequence::new(Genre::Proteine, "GG").unwrap()).unwrap();
        assert_eq!(f, "C4H8N2O3");
        let f = formule(&adn("A")).unwrap();
        // Désoxyadénosine : C10H13N5O3
        assert_eq!(f, "C10H13N5O3");
    }

    #[test]
    fn fusion() {
        // Amorce de 20 nt, 50 % GC : vers 52–57 °C (Na+ 50 mM, 250 nM).
        let t = tm_voisins("AGCGTACGTAGCTAGCTAGC", 0.05, 250e-9).unwrap();
        assert!((50.0..65.0).contains(&t), "{t}");
        assert_eq!(tm_wallace("ATGC"), 12.0);
    }

    #[test]
    fn fasta() {
        let v = lire_fasta(">a premier\nACGT\nACGT\n>b\nMKV\n").unwrap();
        assert_eq!((v.len(), v[0].nom.as_deref(), v[0].residus.as_str(), v[1].genre), (2, Some("a premier"), "ACGTACGT", Genre::Proteine));
        assert_eq!(ecrire_fasta(&v[..1]), ">a premier\nACGTACGT\n");
    }
}
