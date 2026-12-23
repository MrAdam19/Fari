//! Éditeur de liens de `fari compiler` pour macOS (format Mach-O).
//!
//! Comme [`super::lieur`] pour ELF, il insère le code d'un programme
//! (fichier objet Mach-O produit par le générateur de code) dans le socle
//! (la runtime compilée pour macOS, liée à la bibliothèque système
//! `libSystem`, la seule dont un programme macOS puisse dépendre) :
//!
//! 1. les sections du fichier objet sont rangées dans de nouveaux segments,
//!    un par droit d'accès (`__FARI_TX` : lecture et exécution ;
//!    `__FARI_RO` : lecture ; `__FARI_RW` : lecture et écriture), insérés
//!    juste avant `__LINKEDIT`, qui doit rester le dernier : il est décalé
//!    (en mémoire et dans le fichier) et les commandes de chargement qui y
//!    désignent des données sont mises à jour (table des segments des
//!    « chained fixups » comprise) ;
//! 2. les relocations sont appliquées : relatives au compteur ordinal (ou,
//!    sur ARM64, bas d'une adresse dans sa page de 4 Kio), elles ne
//!    dépendent pas de l'adresse de chargement, que macOS choisit au hasard ;
//! 3. l'adresse du point d'entrée, relative à la structure `InfoSocle` du
//!    socle, y est écrite ; l'identifiant (`LC_UUID`) devient propre au
//!    programme ;
//! 4. l'exécutable est signé « ad hoc » (signature sans certificat, comme
//!    celle que pose l'éditeur de liens d'Apple) : sans signature valide,
//!    macOS refuse de lancer un programme ARM64, et celle du socle ne vaut
//!    plus pour le fichier modifié.
//!
//! Processeurs : ARM64 et x86-64. Un socle universel (plusieurs
//! processeurs) est accepté : la partie du bon processeur en est extraite.

use super::lieur::{
    aligner, chercher_info_socle, reloger, verifier_info_socle, EM_AARCH64, R_AARCH64_ADD_ABS_LO12_NC,
    R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_LDST128_ABS_LO12_NC, R_AARCH64_LDST16_ABS_LO12_NC,
    R_AARCH64_LDST32_ABS_LO12_NC, R_AARCH64_LDST64_ABS_LO12_NC, R_AARCH64_LDST8_ABS_LO12_NC,
};
use fari_abi::{InfoSocle, INFO_SOCLE_ENTREE};
use sha2::{Digest, Sha256};

const MH_MAGIC_64: u32 = 0xFEED_FACF;
/// En-tête d'un fichier universel (gros-boutiste).
const FAT_MAGIC: u32 = 0xCAFE_BABE;
const MH_OBJECT: u32 = 1;
const MH_EXECUTE: u32 = 2;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;
const CPU_TYPE_ARM64: u32 = 0x0100_000C;

const TAILLE_EN_TETE: usize = 32;
const TAILLE_SEGMENT: usize = 72;
const TAILLE_SECTION: usize = 80;
const TAILLE_SYMBOLE: usize = 16;
const TAILLE_RELOCATION: usize = 8;

// Commandes de chargement.
const LC_SEGMENT_64: u32 = 0x19;
const LC_SYMTAB: u32 = 0x2;
const LC_DYSYMTAB: u32 = 0xB;
const LC_TWOLEVEL_HINTS: u32 = 0x16;
const LC_UUID: u32 = 0x1B;
const LC_CODE_SIGNATURE: u32 = 0x1D;
const LC_DYLD_INFO: u32 = 0x22;
const LC_ENCRYPTION_INFO_64: u32 = 0x2C;
const LC_NOTE: u32 = 0x31;
const LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;
const LC_DYLD_CHAINED_FIXUPS: u32 = 0x8000_0034;

/// Commandes `linkedit_data_command` : position et taille de données de
/// `__LINKEDIT` (signature, découpage, débuts de fonctions, données dans le
/// code, exigences de signature, indications à l'éditeur de liens, symboles
/// exportés, « chained fixups », informations d'atomes).
const DONNEES_LINKEDIT: &[u32] = &[0x1D, 0x1E, 0x26, 0x29, 0x2B, 0x2E, 0x8000_0033, LC_DYLD_CHAINED_FIXUPS, 0x36];

/// Commandes qui ne désignent aucune position dans `__LINKEDIT` : fils
/// d'exécution, bibliothèques, éditeur de liens dynamique, sous-cadres,
/// identifiant, versions, environnement, options, point d'entrée…
const SANS_POSITION: &[u32] = &[
    0x4, 0x5, 0xC, 0xD, 0xE, 0xF, 0x12, 0x13, 0x14, 0x15, LC_UUID, 0x20, 0x24, 0x25, 0x27, 0x2A, 0x2D, 0x2F, 0x30, 0x32,
    0x8000_0018, 0x8000_001C, 0x8000_001F, 0x8000_0023, 0x8000_0028,
];

// Sections.
const SECTION_TYPE: u32 = 0xFF;
const S_ZEROFILL: u32 = 0x1;
const S_MOD_INIT_FUNC_POINTERS: u32 = 0x9;
const S_MOD_TERM_FUNC_POINTERS: u32 = 0xA;
const S_GB_ZEROFILL: u32 = 0xC;
const S_THREAD_LOCAL_REGULAR: u32 = 0x11;
const S_THREAD_LOCAL_INIT_FUNCTION_POINTERS: u32 = 0x15;
const S_ATTR_PURE_INSTRUCTIONS: u32 = 0x8000_0000;
const S_ATTR_DEBUG: u32 = 0x0200_0000;
const S_ATTR_SOME_INSTRUCTIONS: u32 = 0x400;

// Symboles.
const N_STAB: u8 = 0xE0;
const N_TYPE: u8 = 0x0E;
const N_UNDF: u8 = 0x0;
const N_SECT: u8 = 0xE;

// Relocations.
const R_SCATTERED: u32 = 0x8000_0000;
const X86_64_RELOC_UNSIGNED: u32 = 0;
const X86_64_RELOC_SIGNED: u32 = 1;
const X86_64_RELOC_BRANCH: u32 = 2;
const X86_64_RELOC_SUBTRACTOR: u32 = 5;
const X86_64_RELOC_SIGNED_1: u32 = 6;
const X86_64_RELOC_SIGNED_4: u32 = 8;
const ARM64_RELOC_UNSIGNED: u32 = 0;
const ARM64_RELOC_SUBTRACTOR: u32 = 1;
const ARM64_RELOC_BRANCH26: u32 = 2;
const ARM64_RELOC_PAGE21: u32 = 3;
const ARM64_RELOC_PAGEOFF12: u32 = 4;
const ARM64_RELOC_ADDEND: u32 = 10;

// Signature de code (gros-boutiste).
const CSMAGIC_EMBEDDED_SIGNATURE: u32 = 0xFADE_0CC0;
const CSMAGIC_CODEDIRECTORY: u32 = 0xFADE_0C02;
const CSSLOT_CODEDIRECTORY: u32 = 0;
const VERSION_CODEDIRECTORY: u32 = 0x20400;
const CS_ADHOC: u32 = 0x2;
const CS_LINKER_SIGNED: u32 = 0x2_0000;
const CS_HASHTYPE_SHA256: u8 = 2;
const CS_EXECSEG_MAIN_BINARY: u64 = 1;
const TAILLE_ENTETE_SIGNATURE: usize = 20;
const TAILLE_CODEDIRECTORY: usize = 88;
/// Les empreintes de la signature portent sur des pages de 4 Kio.
const PAGE_SIGNATURE: usize = 1 << 12;
/// Nom du programme dans sa signature.
const IDENTIFIANT: &str = "fari-programme";

// ─── Lecture ──────────────────────────────────────────────────────────────

/// Fichier lu avec vérification des bornes (petit-boutiste).
struct Octets<'a> {
    o: &'a [u8],
    quoi: &'static str,
}

impl<'a> Octets<'a> {
    fn tranche(&self, debut: usize, taille: usize) -> Result<&'a [u8], String> {
        debut
            .checked_add(taille)
            .filter(|f| *f <= self.o.len())
            .map(|f| &self.o[debut..f])
            .ok_or_else(|| format!("{} : fichier tronqué ou abîmé", self.quoi))
    }

    fn u32(&self, a: usize) -> Result<u32, String> {
        Ok(lire_u32(self.tranche(a, 4)?, 0))
    }

    fn u64(&self, a: usize) -> Result<u64, String> {
        Ok(lire_u64(self.tranche(a, 8)?, 0))
    }
}

fn lire_u32(o: &[u8], a: usize) -> u32 {
    u32::from_le_bytes(o[a..a + 4].try_into().unwrap())
}

fn lire_u64(o: &[u8], a: usize) -> u64 {
    u64::from_le_bytes(o[a..a + 8].try_into().unwrap())
}

fn ecrire_u32(o: &mut [u8], a: usize, v: u32) {
    o[a..a + 4].copy_from_slice(&v.to_le_bytes());
}

fn ecrire_u64(o: &mut [u8], a: usize, v: u64) {
    o[a..a + 8].copy_from_slice(&v.to_le_bytes());
}

/// Nom sur 16 octets (complété par des zéros).
fn nom16(o: &[u8]) -> String {
    let fin = o.iter().position(|c| *c == 0).unwrap_or(o.len());
    String::from_utf8_lossy(&o[..fin]).into_owned()
}

fn octets16(nom: &str) -> [u8; 16] {
    let mut o = [0u8; 16];
    o[..nom.len()].copy_from_slice(nom.as_bytes());
    o
}

fn nom_processeur(p: u32) -> String {
    match p {
        CPU_TYPE_ARM64 => "ARM64".into(),
        CPU_TYPE_X86_64 => "x86-64".into(),
        autre => format!("le processeur Mach-O n° {autre:#x}"),
    }
}

/// En-tête de section.
#[derive(Clone, Debug)]
struct Section {
    nom: String,
    segment: String,
    adresse: u64,
    taille: u64,
    position: u32,
    /// Alignement (puissance de 2).
    alignement: u32,
    relocations: u32,
    nb_relocations: u32,
    drapeaux: u32,
}

impl Section {
    fn lire(f: &Octets, a: usize) -> Result<Section, String> {
        let e = f.tranche(a, TAILLE_SECTION)?;
        Ok(Section {
            nom: nom16(&e[..16]),
            segment: nom16(&e[16..32]),
            adresse: lire_u64(e, 32),
            taille: lire_u64(e, 40),
            position: lire_u32(e, 48),
            alignement: lire_u32(e, 52),
            relocations: lire_u32(e, 56),
            nb_relocations: lire_u32(e, 60),
            drapeaux: lire_u32(e, 64),
        })
    }

    fn sans_octets(&self) -> bool {
        matches!(self.drapeaux & SECTION_TYPE, S_ZEROFILL | S_GB_ZEROFILL)
    }
}

/// Segment du socle (`LC_SEGMENT_64`).
struct Segment {
    nom: String,
    adresse: u64,
    taille: u64,
    position: u64,
    taille_fichier: u64,
    sections: Vec<Section>,
}

impl Segment {
    fn lire(f: &Octets, a: usize) -> Result<Segment, String> {
        let nb_sections = f.u32(a + 64)? as usize;
        Ok(Segment {
            nom: nom16(f.tranche(a + 8, 16)?),
            adresse: f.u64(a + 24)?,
            taille: f.u64(a + 32)?,
            position: f.u64(a + 40)?,
            taille_fichier: f.u64(a + 48)?,
            sections: (0..nb_sections)
                .map(|k| Section::lire(f, a + TAILLE_SEGMENT + k * TAILLE_SECTION))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// Symbole d'un fichier objet.
struct Symbole {
    nom: String,
    type_: u8,
    section: u8,
    valeur: u64,
}

/// Fichier objet Mach-O : sections (dans l'ordre de leurs numéros, à
/// partir de 1) et symboles.
struct Objet<'a> {
    f: Octets<'a>,
    processeur: u32,
    sections: Vec<Section>,
    symboles: Vec<Symbole>,
}

fn lire_objet(objet: &[u8]) -> Result<Objet<'_>, String> {
    let f = Octets { o: objet, quoi: "code du programme" };
    if f.u32(0)? != MH_MAGIC_64 {
        return Err("code du programme : fichier objet Mach-O 64 bits attendu".into());
    }
    let processeur = f.u32(4)?;
    if !matches!(processeur, CPU_TYPE_ARM64 | CPU_TYPE_X86_64) {
        return Err(format!("code du programme : {} non pris en charge (ARM64 ou x86-64)", nom_processeur(processeur)));
    }
    if f.u32(12)? != MH_OBJECT {
        return Err("code du programme : fichier objet relogeable attendu".into());
    }
    let mut sections = Vec::new();
    let mut table = None;
    let mut a = TAILLE_EN_TETE;
    for _ in 0..f.u32(16)? {
        let (type_, taille) = (f.u32(a)?, f.u32(a + 4)? as usize);
        if taille < 8 {
            return Err("code du programme : commandes de chargement abîmées".into());
        }
        match type_ {
            LC_SEGMENT_64 => sections.extend(Segment::lire(&f, a)?.sections),
            LC_SYMTAB => table = Some((f.u32(a + 8)? as usize, f.u32(a + 12)? as usize, f.u32(a + 16)? as usize, f.u32(a + 20)? as usize)),
            _ => {}
        }
        a += taille;
    }
    let mut symboles = Vec::new();
    if let Some((position, nombre, chaines, taille_chaines)) = table {
        let noms = f.tranche(chaines, taille_chaines)?;
        for k in 0..nombre {
            let e = f.tranche(position + k * TAILLE_SYMBOLE, TAILLE_SYMBOLE)?;
            let debut = (lire_u32(e, 0) as usize).min(noms.len());
            let fin = noms[debut..].iter().position(|c| *c == 0).map_or(noms.len(), |p| debut + p);
            symboles.push(Symbole {
                nom: String::from_utf8_lossy(&noms[debut..fin]).into_owned(),
                type_: e[4],
                section: e[5],
                valeur: lire_u64(e, 8),
            });
        }
    }
    Ok(Objet { f, processeur, sections, symboles })
}

/// Le fichier est-il un exécutable Mach-O (ou universel) ?
pub fn est_macho(o: &[u8]) -> bool {
    o.starts_with(&MH_MAGIC_64.to_le_bytes()) || o.starts_with(&FAT_MAGIC.to_be_bytes())
}

/// Partie du socle pour `processeur` : le socle lui-même, ou sa tranche
/// s'il est universel.
fn tranche_du_processeur(socle: &[u8], processeur: u32) -> Result<&[u8], String> {
    if !socle.starts_with(&FAT_MAGIC.to_be_bytes()) {
        return Ok(socle);
    }
    let be = |a: usize| {
        socle.get(a..a + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap())).ok_or("socle : en-tête universel tronqué")
    };
    for k in 0..be(4)?.min(64) as usize {
        let a = 8 + k * 20;
        if be(a)? == processeur {
            let (debut, taille) = (be(a + 8)? as usize, be(a + 12)? as usize);
            return socle.get(debut..debut + taille).ok_or_else(|| "socle : tranche universelle hors du fichier".into());
        }
    }
    Err(format!("socle universel sans partie pour {}", nom_processeur(processeur)))
}

// ─── Édition des liens ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Droits {
    Execution,
    Lecture,
    Ecriture,
}

impl Droits {
    /// Droits d'une section de fichier objet ; `None` pour une section qui
    /// n'est pas chargée (débogage, informations pour l'éditeur de liens).
    fn de(sec: &Section) -> Result<Option<Droits>, String> {
        let type_ = sec.drapeaux & SECTION_TYPE;
        if sec.taille == 0 || sec.drapeaux & S_ATTR_DEBUG != 0 || sec.segment == "__DWARF" || sec.segment == "__LD" {
            return Ok(None);
        }
        if (S_THREAD_LOCAL_REGULAR..=S_THREAD_LOCAL_INIT_FUNCTION_POINTERS).contains(&type_) {
            return Err("code du programme : variables propres à chaque fil non prises en charge".into());
        }
        if matches!(type_, S_MOD_INIT_FUNC_POINTERS | S_MOD_TERM_FUNC_POINTERS) {
            return Err("code du programme : fonctions d'initialisation non prises en charge".into());
        }
        Ok(Some(if sec.drapeaux & (S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS) != 0 {
            Droits::Execution
        } else if sec.sans_octets() {
            Droits::Ecriture
        } else if sec.segment == "__TEXT" || sec.segment == "__DATA_CONST" || (sec.segment == "__DATA" && sec.nom == "__const") {
            Droits::Lecture
        } else {
            Droits::Ecriture
        }))
    }

    fn segment(self) -> &'static str {
        match self {
            Droits::Execution => "__FARI_TX",
            Droits::Lecture => "__FARI_RO",
            Droits::Ecriture => "__FARI_RW",
        }
    }

    fn section(self) -> &'static str {
        match self {
            Droits::Execution => "__fari_text",
            Droits::Lecture => "__fari_const",
            Droits::Ecriture => "__fari_data",
        }
    }

    /// Protection de la mémoire (`VM_PROT_*`).
    fn protection(self) -> u32 {
        match self {
            Droits::Execution => 1 | 4,
            Droits::Lecture => 1,
            Droits::Ecriture => 1 | 2,
        }
    }

    fn drapeaux(self) -> u32 {
        match self {
            Droits::Execution => S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS,
            _ => 0,
        }
    }
}

/// Section du fichier objet placée dans l'exécutable.
struct Placee {
    indice: usize,
    droits: Droits,
    sans_octets: bool,
    adresse: u64,
    /// Position dans le fichier produit (si elle a des octets).
    position: u64,
    taille: u64,
}

/// Nouveau segment, avant `__LINKEDIT`.
struct Nouveau {
    droits: Droits,
    adresse: u64,
    position: u64,
    /// Fin des octets venus du fichier, puis fin des données mises à zéro.
    fin_octets: u64,
    fin: u64,
    debut_zero: Option<u64>,
    alignement_octets: u32,
    alignement_zero: u32,
    page: u64,
}

impl Nouveau {
    /// Commande `LC_SEGMENT_64`, avec une section pour les octets et une
    /// pour les données mises à zéro.
    fn commande(&self) -> Vec<u8> {
        let mut sections: Vec<(String, u64, u64, u32, u32, u32)> = Vec::new();
        if self.fin_octets > self.adresse {
            let taille = self.fin_octets - self.adresse;
            sections.push((self.droits.section().into(), self.adresse, taille, self.position as u32, self.alignement_octets, self.droits.drapeaux()));
        }
        if let Some(debut) = self.debut_zero {
            sections.push(("__fari_bss".into(), debut, self.fin - debut, 0, self.alignement_zero, S_ZEROFILL));
        }
        let mut c = vec![0u8; TAILLE_SEGMENT + sections.len() * TAILLE_SECTION];
        ecrire_u32(&mut c, 0, LC_SEGMENT_64);
        let taille = c.len() as u32;
        ecrire_u32(&mut c, 4, taille);
        c[8..24].copy_from_slice(&octets16(self.droits.segment()));
        ecrire_u64(&mut c, 24, self.adresse);
        ecrire_u64(&mut c, 32, aligner(self.fin - self.adresse, self.page));
        ecrire_u64(&mut c, 40, self.position);
        ecrire_u64(&mut c, 48, self.fin_octets - self.adresse);
        ecrire_u32(&mut c, 56, self.droits.protection());
        ecrire_u32(&mut c, 60, self.droits.protection());
        ecrire_u32(&mut c, 64, sections.len() as u32);
        for (k, (nom, adresse, taille, position, alignement, drapeaux)) in sections.into_iter().enumerate() {
            let a = TAILLE_SEGMENT + k * TAILLE_SECTION;
            c[a..a + 16].copy_from_slice(&octets16(&nom));
            c[a + 16..a + 32].copy_from_slice(&octets16(self.droits.segment()));
            ecrire_u64(&mut c, a + 32, adresse);
            ecrire_u64(&mut c, a + 40, taille);
            ecrire_u32(&mut c, a + 48, position);
            ecrire_u32(&mut c, a + 52, alignement);
            ecrire_u32(&mut c, a + 64, drapeaux);
        }
        c
    }
}

/// Insère le fichier objet Mach-O `objet` dans le socle `socle` et rend
/// l'exécutable signé, dont le point d'entrée est le symbole `entree`.
pub fn lier(socle: &[u8], objet: &[u8], entree: &str) -> Result<Vec<u8>, String> {
    let o = lire_objet(objet)?;
    let socle = tranche_du_processeur(socle, o.processeur)?;
    let s = Octets { o: socle, quoi: "socle" };
    if s.u32(0)? != MH_MAGIC_64 {
        return Err("socle : exécutable Mach-O 64 bits attendu".into());
    }
    let processeur = s.u32(4)?;
    if processeur != o.processeur {
        return Err(format!(
            "le socle est pour {}, le code du programme pour {}",
            nom_processeur(processeur),
            nom_processeur(o.processeur)
        ));
    }
    if s.u32(12)? != MH_EXECUTE {
        return Err("socle : ce n'est pas un exécutable".into());
    }
    let arm64 = processeur == CPU_TYPE_ARM64;
    let page: u64 = if arm64 { 0x4000 } else { 0x1000 };

    // Commandes de chargement et segments du socle.
    let (nb_commandes, taille_commandes) = (s.u32(16)? as usize, s.u32(20)? as usize);
    let mut commandes = Vec::with_capacity(nb_commandes);
    let mut segments = Vec::new();
    let mut a = TAILLE_EN_TETE;
    for _ in 0..nb_commandes {
        let (type_, taille) = (s.u32(a)?, s.u32(a + 4)? as usize);
        if taille < 8 || taille % 8 != 0 {
            return Err("socle : commandes de chargement abîmées".into());
        }
        s.tranche(a, taille)?;
        if type_ == LC_SEGMENT_64 {
            segments.push(Segment::lire(&s, a)?);
        }
        commandes.push((type_, a, taille));
        a += taille;
    }
    if a != TAILLE_EN_TETE + taille_commandes {
        return Err("socle : commandes de chargement abîmées".into());
    }
    let (linkedit, autres) = segments.split_last().ok_or("socle : aucun segment")?;
    if linkedit.nom != "__LINKEDIT" {
        return Err("socle : le dernier segment doit être __LINKEDIT".into());
    }
    let (debut_le, fin_le) = (linkedit.position, linkedit.position + linkedit.taille_fichier);
    if autres.iter().any(|g| g.position + g.taille_fichier > debut_le || g.adresse + g.taille > linkedit.adresse) {
        return Err("socle : __LINKEDIT doit suivre tous les autres segments".into());
    }
    if socle.len() as u64 != fin_le {
        return Err("socle : données après __LINKEDIT (il faut un socle neuf)".into());
    }
    if debut_le % page != 0 || linkedit.adresse % page != 0 {
        return Err("socle : __LINKEDIT n'est pas aligné sur une page".into());
    }
    // Place libre après les commandes : jusqu'aux premières données.
    let premieres_donnees = segments
        .iter()
        .flat_map(|g| g.sections.iter())
        .filter(|c| c.position != 0 && c.taille != 0)
        .map(|c| c.position as u64)
        .chain(segments.iter().filter(|g| g.position != 0 && g.taille_fichier != 0).map(|g| g.position))
        .min()
        .unwrap_or(debut_le) as usize;
    let indice_linkedit = segments.len() - 1;

    // Fichier objet : sections à charger, rangées par droits.
    let mut placees = Vec::new();
    for (i, sec) in o.sections.iter().enumerate() {
        if let Some(droits) = Droits::de(sec)? {
            placees.push(Placee { indice: i, droits, sans_octets: sec.sans_octets(), adresse: 0, position: 0, taille: sec.taille });
        }
    }
    placees.sort_by_key(|p| (p.droits, p.sans_octets, p.indice));
    let mut droits_presents: Vec<Droits> = placees.iter().map(|p| p.droits).collect();
    droits_presents.dedup();

    // Disposition : les nouveaux segments prennent la place de __LINKEDIT,
    // qui passe après eux.
    let (mut adresse, mut position) = (linkedit.adresse, debut_le);
    let mut nouveaux = Vec::new();
    for droits in &droits_presents {
        let mut n = Nouveau {
            droits: *droits,
            adresse,
            position,
            fin_octets: adresse,
            fin: adresse,
            debut_zero: None,
            alignement_octets: 0,
            alignement_zero: 0,
            page,
        };
        let mut curseur = adresse;
        for p in placees.iter_mut().filter(|p| p.droits == *droits) {
            let alignement = o.sections[p.indice].alignement.min(14);
            curseur = aligner(curseur, 1 << alignement);
            p.adresse = curseur;
            p.position = position + (curseur - adresse);
            if p.sans_octets {
                n.debut_zero.get_or_insert(curseur);
                n.alignement_zero = n.alignement_zero.max(alignement);
            } else {
                n.alignement_octets = n.alignement_octets.max(alignement);
            }
            curseur += p.taille;
            if !p.sans_octets {
                n.fin_octets = curseur;
            }
        }
        n.fin = curseur;
        position = aligner(position + (n.fin_octets - adresse), page);
        adresse = aligner(curseur, page);
        nouveaux.push(n);
    }
    let (adresse_le, position_le) = (adresse, position);

    // Contenu de __LINKEDIT, sans l'ancienne signature ; la table des
    // segments des « chained fixups » gagne les nouveaux segments.
    let signature = commandes.iter().find(|c| c.0 == LC_CODE_SIGNATURE).map(|c| (s.u32(c.1 + 8).unwrap_or(0) as u64, s.u32(c.1 + 12).unwrap_or(0) as u64));
    let fin_donnees = match signature {
        Some((p, t)) if p >= debut_le && p + t <= fin_le => p,
        Some(_) => return Err("socle : signature hors de __LINKEDIT".into()),
        None => fin_le,
    };
    let mut contenu = socle[debut_le as usize..fin_donnees as usize].to_vec();
    let mut fixups: Option<(u64, u64, u64)> = None;
    if let Some(c) = commandes.iter().find(|c| c.0 == LC_DYLD_CHAINED_FIXUPS) {
        let (p, t) = (s.u32(c.1 + 8)? as u64, s.u32(c.1 + 12)? as u64);
        if p < debut_le || p + t > fin_donnees {
            return Err("socle : « chained fixups » hors de __LINKEDIT".into());
        }
        let ancien = &socle[p as usize..(p + t) as usize];
        let nouveau = agrandir_chained_fixups(ancien, indice_linkedit, nouveaux.len())?;
        let debut = (p - debut_le) as usize;
        contenu.splice(debut..debut + t as usize, nouveau.iter().copied());
        fixups = Some((p, t, nouveau.len() as u64));
    }
    // Nouvelle position d'une donnée de __LINKEDIT (position `p`, taille `t`).
    let deplacer = |p: u64, t: u64| -> Result<u64, String> {
        if p < debut_le {
            return Ok(p);
        }
        if p > fin_le || (t > 0 && p + t > fin_donnees) {
            return Err("socle : données de __LINKEDIT après la signature ou hors du fichier".into());
        }
        let mut n = position_le + (p - debut_le);
        if let Some((debut, ancienne, nouvelle)) = fixups {
            if p != debut && p >= debut + ancienne {
                n = n + nouvelle - ancienne;
            }
        }
        Ok(n)
    };

    // Fichier produit : socle jusqu'à __LINKEDIT, nouveaux segments,
    // __LINKEDIT, place pour la signature.
    let mut sortie = Vec::with_capacity(socle.len() + objet.len() + 2 * page as usize);
    sortie.extend_from_slice(&socle[..debut_le as usize]);
    sortie.resize(position_le as usize, 0);
    for p in placees.iter().filter(|p| !p.sans_octets) {
        let sec = &o.sections[p.indice];
        let octets = o.f.tranche(sec.position as usize, sec.taille as usize)?;
        sortie[p.position as usize..(p.position + p.taille) as usize].copy_from_slice(octets);
    }
    sortie.extend_from_slice(&contenu);
    let position_signature = aligner(sortie.len() as u64, 16) as usize;
    let taille_signature = taille_signature(position_signature);
    let taille_le = (position_signature + taille_signature) as u64 - position_le;
    sortie.resize(position_signature + taille_signature, 0);
    if u32::try_from(sortie.len()).is_err() {
        return Err("exécutable trop gros (4 Gio au plus)".into());
    }

    // Commandes de chargement mises à jour.
    let mut nouvelles = Vec::with_capacity(taille_commandes + 1024);
    let mut nb = 0u32;
    let bouger = |c: &mut [u8], champ: usize, taille: u64| -> Result<(), String> {
        let n = deplacer(lire_u32(c, champ) as u64, taille)?;
        ecrire_u32(c, champ, u32::try_from(n).map_err(|_| "exécutable trop gros")?);
        Ok(())
    };
    for &(type_, debut, taille) in &commandes {
        let mut c = socle[debut..debut + taille].to_vec();
        let champ = |c: &[u8], a: usize| lire_u32(c, a) as u64;
        match type_ {
            LC_CODE_SIGNATURE => continue,
            LC_SEGMENT_64 if nom16(&c[8..24]) == "__LINKEDIT" => {
                for n in &nouveaux {
                    nouvelles.extend_from_slice(&n.commande());
                    nb += 1;
                }
                ecrire_u64(&mut c, 24, adresse_le);
                ecrire_u64(&mut c, 32, aligner(taille_le, page));
                ecrire_u64(&mut c, 40, position_le);
                ecrire_u64(&mut c, 48, taille_le);
            }
            LC_SEGMENT_64 => {}
            LC_SYMTAB => {
                let (symboles, chaines) = (champ(&c, 12) * TAILLE_SYMBOLE as u64, champ(&c, 20));
                bouger(&mut c, 8, symboles)?;
                bouger(&mut c, 16, chaines)?;
            }
            LC_DYSYMTAB => {
                // Table des matières, modules, références, symboles
                // indirects, relocations externes puis locales.
                for (decalage, nombre, taille_entree) in [(32, 36, 8), (40, 44, 56), (48, 52, 4), (56, 60, 4), (64, 68, 8), (72, 76, 8)] {
                    let t = champ(&c, nombre) * taille_entree;
                    bouger(&mut c, decalage, t)?;
                }
            }
            LC_DYLD_INFO | LC_DYLD_INFO_ONLY => {
                for decalage in [8, 16, 24, 32, 40] {
                    let t = champ(&c, decalage + 4);
                    bouger(&mut c, decalage, t)?;
                }
            }
            LC_DYLD_CHAINED_FIXUPS => {
                let t = champ(&c, 12);
                bouger(&mut c, 8, t)?;
                ecrire_u32(&mut c, 12, fixups.map_or(0, |f| f.2) as u32);
            }
            t if DONNEES_LINKEDIT.contains(&t) => {
                let t = champ(&c, 12);
                bouger(&mut c, 8, t)?
            }
            LC_TWOLEVEL_HINTS => {
                let t = champ(&c, 12) * 4;
                bouger(&mut c, 8, t)?
            }
            LC_NOTE => {
                let n = deplacer(lire_u64(&c, 24), lire_u64(&c, 32))?;
                ecrire_u64(&mut c, 24, n);
            }
            LC_ENCRYPTION_INFO_64 if lire_u32(&c, 16) != 0 => return Err("socle chiffré : non pris en charge".into()),
            LC_ENCRYPTION_INFO_64 => {}
            LC_UUID => {
                let nouveau = uuid(&c[8..24], objet);
                c[8..24].copy_from_slice(&nouveau);
            }
            t if SANS_POSITION.contains(&t) => {}
            // Commande inconnue de la forme `linkedit_data_command` : ses
            // données sont dans __LINKEDIT.
            _ if taille == 16 && champ(&c, 8) >= debut_le && champ(&c, 8) + champ(&c, 12) <= fin_donnees => {
                let t = champ(&c, 12);
                bouger(&mut c, 8, t)?
            }
            t => return Err(format!("socle : commande de chargement Mach-O {t:#x} inconnue")),
        }
        nouvelles.extend_from_slice(&c);
        nb += 1;
    }
    let mut c = vec![0u8; 16];
    ecrire_u32(&mut c, 0, LC_CODE_SIGNATURE);
    ecrire_u32(&mut c, 4, 16);
    ecrire_u32(&mut c, 8, position_signature as u32);
    ecrire_u32(&mut c, 12, taille_signature as u32);
    nouvelles.extend_from_slice(&c);
    nb += 1;
    if TAILLE_EN_TETE + nouvelles.len() > premieres_donnees {
        return Err("socle : pas de place pour de nouvelles commandes de chargement \
                    (le socle doit être lié avec -headerpad, comme le fait son build.rs)"
            .into());
    }
    let fin_commandes = TAILLE_EN_TETE + nouvelles.len().max(taille_commandes);
    sortie[TAILLE_EN_TETE..fin_commandes].fill(0);
    sortie[TAILLE_EN_TETE..TAILLE_EN_TETE + nouvelles.len()].copy_from_slice(&nouvelles);
    ecrire_u32(&mut sortie, 16, nb);
    ecrire_u32(&mut sortie, 20, nouvelles.len() as u32);

    // Relocations.
    let adresse_symbole = |n: u32| -> Result<u64, String> {
        let sym = o.symboles.get(n as usize).ok_or("code du programme : symbole inconnu")?;
        if sym.type_ & N_STAB != 0 {
            return Err(format!("code du programme : symbole de débogage « {} » visé", sym.nom));
        }
        match sym.type_ & N_TYPE {
            N_SECT => {
                let k = (sym.section as usize).checked_sub(1).ok_or("code du programme : symbole sans section")?;
                let sec = o.sections.get(k).ok_or("code du programme : symbole dans une section inconnue")?;
                let p = placees
                    .iter()
                    .find(|p| p.indice == k)
                    .ok_or_else(|| format!("code du programme : le symbole « {} » n'est pas chargé", sym.nom))?;
                let dans = sym.valeur.checked_sub(sec.adresse).ok_or("code du programme : symbole hors de sa section")?;
                Ok(p.adresse + dans)
            }
            N_UNDF => Err(format!("code du programme : le symbole « {} » n'est défini nulle part", sym.nom)),
            _ => Err(format!("code du programme : symbole « {} » non pris en charge", sym.nom)),
        }
    };
    for p in &placees {
        let sec = &o.sections[p.indice];
        let mut addende: Option<(u32, i64)> = None;
        let mut soustrait: Option<(u32, u64)> = None;
        for k in 0..sec.nb_relocations as usize {
            let a = sec.relocations as usize + k * TAILLE_RELOCATION;
            let (decalage, info) = (o.f.u32(a)?, o.f.u32(a + 4)?);
            if decalage & R_SCATTERED != 0 {
                return Err("code du programme : relocation « éparpillée » non prise en charge".into());
            }
            let numero = info & 0xFF_FFFF;
            let largeur = 1u64 << ((info >> 25) & 3);
            let externe = (info >> 27) & 1 == 1;
            let type_ = info >> 28;
            if arm64 && type_ == ARM64_RELOC_ADDEND {
                // Addende de la relocation suivante (24 bits signés).
                addende = Some((decalage, ((numero << 8) as i32 >> 8) as i64));
                continue;
            }
            if !externe {
                return Err("code du programme : relocation sans symbole non prise en charge".into());
            }
            if type_ == if arm64 { ARM64_RELOC_SUBTRACTOR } else { X86_64_RELOC_SUBTRACTOR } {
                soustrait = Some((decalage, adresse_symbole(numero)?));
                continue;
            }
            if p.sans_octets || decalage as u64 + largeur > p.taille {
                return Err("code du programme : relocation hors de sa section".into());
            }
            let (ajout, moins) = (addende.take(), soustrait.take());
            if ajout.is_some_and(|(d, _)| d != decalage) || moins.is_some_and(|(d, _)| d != decalage) {
                return Err("code du programme : paire de relocations incohérente".into());
            }
            let ou = (p.position + decalage as u64) as usize;
            let ici = p.adresse + decalage as u64;
            let cible = adresse_symbole(numero)?;
            let champ = &mut sortie[ou..ou + largeur as usize];
            let absolue = (arm64 && type_ == ARM64_RELOC_UNSIGNED) || (!arm64 && type_ == X86_64_RELOC_UNSIGNED);
            if moins.is_some() && !absolue {
                return Err("code du programme : soustraction sans relocation à soustraire".into());
            }
            if ajout.is_some() && !(arm64 && matches!(type_, ARM64_RELOC_BRANCH26 | ARM64_RELOC_PAGE21 | ARM64_RELOC_PAGEOFF12)) {
                return Err("code du programme : addende inattendu".into());
            }
            if absolue {
                // Différence de deux symboles (indépendante de la position),
                // addende dans le champ. Une adresse absolue demanderait que
                // le chargeur la corrige : refusée.
                let Some((_, moins)) = moins else {
                    return Err("code du programme : adresse absolue (le code doit être indépendant de la position)".into());
                };
                let difference = cible.wrapping_sub(moins) as i64;
                match largeur {
                    8 => {
                        let v = difference.wrapping_add(lire_u64(champ, 0) as i64);
                        champ.copy_from_slice(&v.to_le_bytes());
                    }
                    4 => {
                        let v = difference + lire_u32(champ, 0) as i32 as i64;
                        let v = i32::try_from(v).map_err(|_| "code du programme : écart trop grand".to_string())?;
                        champ.copy_from_slice(&v.to_le_bytes());
                    }
                    _ => return Err("code du programme : largeur de relocation non prise en charge".into()),
                }
                continue;
            }
            if largeur != 4 {
                return Err("code du programme : largeur de relocation non prise en charge".into());
            }
            if arm64 {
                let cible = cible.wrapping_add(ajout.map_or(0, |a| a.1) as u64);
                let type_elf = match type_ {
                    ARM64_RELOC_BRANCH26 => R_AARCH64_CALL26,
                    ARM64_RELOC_PAGE21 => R_AARCH64_ADR_PREL_PG_HI21,
                    ARM64_RELOC_PAGEOFF12 => type_pageoff12(lire_u32(champ, 0))?,
                    autre => {
                        return Err(format!(
                            "code du programme : relocation ARM64 de type {autre} non prise en charge \
                             (le code doit être indépendant de la position)"
                        ))
                    }
                };
                reloger(EM_AARCH64, type_elf, champ, ici, cible).map_err(|e| format!("code du programme : {e}"))?;
            } else {
                match type_ {
                    X86_64_RELOC_SIGNED | X86_64_RELOC_BRANCH | X86_64_RELOC_SIGNED_1..=X86_64_RELOC_SIGNED_4 => {
                        // Relatif à la fin du champ ; l'addende (dans le
                        // champ) tient compte des octets qui le suivent.
                        let v = cible as i64 + lire_u32(champ, 0) as i32 as i64 - (ici + 4) as i64;
                        let v = i32::try_from(v).map_err(|_| "code du programme : saut trop lointain".to_string())?;
                        champ.copy_from_slice(&v.to_le_bytes());
                    }
                    autre => {
                        return Err(format!(
                            "code du programme : relocation x86-64 de type {autre} non prise en charge \
                             (le code doit être indépendant de la position)"
                        ))
                    }
                }
            }
        }
        if addende.is_some() || soustrait.is_some() {
            return Err("code du programme : relocation incomplète".into());
        }
    }

    // Point d'entrée, relatif à `InfoSocle`.
    let section_info = autres.iter().flat_map(|g| g.sections.iter()).find(|c| c.nom == "__fari_socle" && c.position != 0);
    let (place_info, adresse_info) = match section_info {
        Some(c) => (c.position as usize, c.adresse),
        None => {
            let p = chercher_info_socle(socle)?;
            let g = autres
                .iter()
                .find(|g| g.position <= p && p + 32 <= g.position + g.taille_fichier)
                .ok_or("socle : structure InfoSocle hors des segments")?;
            (p as usize, g.adresse + (p - g.position))
        }
    };
    verifier_info_socle(sortie.get(place_info..place_info + std::mem::size_of::<InfoSocle>()).unwrap_or(&[]))?;
    let souligne = format!("_{entree}");
    let n = o
        .symboles
        .iter()
        .position(|s| (s.nom == souligne || s.nom == entree) && s.type_ & N_STAB == 0 && s.type_ & N_TYPE == N_SECT)
        .ok_or_else(|| format!("code du programme : point d'entrée « {entree} » absent"))?;
    let relatif = adresse_symbole(n as u32)? as i64 - adresse_info as i64;
    sortie[place_info + INFO_SOCLE_ENTREE..place_info + INFO_SOCLE_ENTREE + 8].copy_from_slice(&relatif.to_le_bytes());

    // Signature, en dernier : elle porte sur tout ce qui la précède.
    let texte = autres.iter().find(|g| g.nom == "__TEXT").map_or((0, 0), |g| (g.position, g.taille_fichier));
    signer(&mut sortie, position_signature, texte);
    Ok(sortie)
}

/// Type de relocation ELF équivalent à `ARM64_RELOC_PAGEOFF12` pour cette
/// instruction : le bas de l'adresse est divisé par la taille de l'accès
/// (lecture ou écriture), pas pour une addition.
fn type_pageoff12(instruction: u32) -> Result<u32, String> {
    if instruction & 0x1F00_0000 == 0x1100_0000 {
        return Ok(R_AARCH64_ADD_ABS_LO12_NC); // ADD/SUB (immédiat)
    }
    if instruction & 0x3B00_0000 == 0x3900_0000 {
        // LDR/STR (immédiat non signé) : taille dans les bits 30–31 ; 128
        // bits pour un registre vectoriel de « taille » 0 et opc ≥ 2.
        let vecteur_128 = instruction & 0x0480_0000 == 0x0480_0000;
        return Ok(match instruction >> 30 {
            0 if vecteur_128 => R_AARCH64_LDST128_ABS_LO12_NC,
            0 => R_AARCH64_LDST8_ABS_LO12_NC,
            1 => R_AARCH64_LDST16_ABS_LO12_NC,
            2 => R_AARCH64_LDST32_ABS_LO12_NC,
            _ => R_AARCH64_LDST64_ABS_LO12_NC,
        });
    }
    Err(format!("code du programme : instruction {instruction:#010x} inattendue pour PAGEOFF12"))
}

/// « Chained fixups » (corrections faites par le chargeur) : leur table a
/// une entrée par segment, jusqu'à __LINKEDIT compris ; les nouveaux
/// segments (aucune correction) y sont insérés avant lui. Les données qui
/// suivent la table sont décalées d'autant (arrondi à 8 octets).
fn agrandir_chained_fixups(cf: &[u8], indice_linkedit: usize, nouveaux: usize) -> Result<Vec<u8>, String> {
    let f = Octets { o: cf, quoi: "socle (chained fixups)" };
    let (debuts, imports, symboles) = (f.u32(4)? as usize, f.u32(8)?, f.u32(12)?);
    let nb = f.u32(debuts)? as usize;
    if nb > indice_linkedit + 1 {
        return Err("socle : « chained fixups » pour des segments après __LINKEDIT".into());
    }
    let anciennes = (0..nb).map(|i| f.u32(debuts + 4 + 4 * i)).collect::<Result<Vec<_>, _>>()?;
    let fin_table = debuts + 4 + 4 * nb;
    let nouveau_nb = indice_linkedit + 1 + nouveaux;
    let ajout = aligner(4 * (nouveau_nb - nb) as u64, 8) as u32;
    if anciennes.iter().any(|d| *d != 0 && (*d as usize) < 4 + 4 * nb) {
        return Err("socle : « chained fixups » abîmés".into());
    }
    let mut entrees = vec![0u32; nouveau_nb];
    for (i, d) in anciennes.into_iter().enumerate() {
        let j = if i < indice_linkedit { i } else { i + nouveaux };
        entrees[j] = if d == 0 { 0 } else { d + ajout };
    }
    let mut sortie = cf[..debuts].to_vec();
    for (champ, valeur) in [(8, imports), (12, symboles)] {
        if valeur as usize >= fin_table {
            ecrire_u32(&mut sortie, champ, valeur + ajout);
        }
    }
    sortie.extend_from_slice(&(nouveau_nb as u32).to_le_bytes());
    for e in entrees {
        sortie.extend_from_slice(&e.to_le_bytes());
    }
    sortie.resize(debuts + 4 + 4 * nb + ajout as usize, 0);
    sortie.extend_from_slice(&cf[fin_table..]);
    Ok(sortie)
}

/// Identifiant propre au programme : empreinte de celui du socle et du code
/// du programme, aux bits de version d'un UUID dérivé d'un nom (comme
/// l'éditeur de liens d'Apple).
fn uuid(socle: &[u8], objet: &[u8]) -> [u8; 16] {
    let mut h = Sha256::new();
    h.update(socle);
    h.update(objet);
    let mut u: [u8; 16] = h.finalize()[..16].try_into().unwrap();
    u[6] = (u[6] & 0x0F) | 0x30;
    u[8] = (u[8] & 0x3F) | 0x80;
    u
}

/// Taille de la signature d'un fichier de `limite` octets (signés).
fn taille_signature(limite: usize) -> usize {
    TAILLE_ENTETE_SIGNATURE + TAILLE_CODEDIRECTORY + IDENTIFIANT.len() + 1 + 32 * limite.div_ceil(PAGE_SIGNATURE)
}

/// Signature ad hoc : un « CodeDirectory » (empreinte SHA-256 de chaque
/// page de 4 Kio de tout ce qui précède la signature), dans un
/// « SuperBlob », sans certificat, écrit à `position`. `texte` : position
/// et taille du segment `__TEXT`.
fn signer(sortie: &mut [u8], position: usize, texte: (u64, u64)) {
    let pages = position.div_ceil(PAGE_SIGNATURE);
    let position_empreintes = TAILLE_CODEDIRECTORY + IDENTIFIANT.len() + 1;
    let taille_cd = position_empreintes + 32 * pages;
    let mut b: Vec<u8> = Vec::with_capacity(TAILLE_ENTETE_SIGNATURE + taille_cd);
    let u32be = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_be_bytes());
    let u64be = |b: &mut Vec<u8>, v: u64| b.extend_from_slice(&v.to_be_bytes());
    u32be(&mut b, CSMAGIC_EMBEDDED_SIGNATURE);
    u32be(&mut b, (TAILLE_ENTETE_SIGNATURE + taille_cd) as u32);
    u32be(&mut b, 1);
    u32be(&mut b, CSSLOT_CODEDIRECTORY);
    u32be(&mut b, TAILLE_ENTETE_SIGNATURE as u32);
    u32be(&mut b, CSMAGIC_CODEDIRECTORY);
    u32be(&mut b, taille_cd as u32);
    u32be(&mut b, VERSION_CODEDIRECTORY);
    u32be(&mut b, CS_ADHOC | CS_LINKER_SIGNED);
    u32be(&mut b, position_empreintes as u32);
    u32be(&mut b, TAILLE_CODEDIRECTORY as u32); // identifiant
    u32be(&mut b, 0); // emplacements spéciaux
    u32be(&mut b, pages as u32);
    u32be(&mut b, position as u32); // fin du code signé
    b.extend_from_slice(&[32, CS_HASHTYPE_SHA256, 0, 12]); // taille d'empreinte, type, plateforme, page (2^12)
    for _ in 0..4 {
        u32be(&mut b, 0); // réservé, dispersion, équipe, réservé
    }
    u64be(&mut b, 0); // fin du code sur 64 bits (inutile ici)
    u64be(&mut b, texte.0);
    u64be(&mut b, texte.1);
    u64be(&mut b, CS_EXECSEG_MAIN_BINARY);
    debug_assert_eq!(b.len(), TAILLE_ENTETE_SIGNATURE + TAILLE_CODEDIRECTORY);
    b.extend_from_slice(IDENTIFIANT.as_bytes());
    b.push(0);
    for page in sortie[..position].chunks(PAGE_SIGNATURE) {
        b.extend_from_slice(&Sha256::digest(page));
    }
    sortie[position..position + b.len()].copy_from_slice(&b);
}

#[cfg(test)]
mod tests;
