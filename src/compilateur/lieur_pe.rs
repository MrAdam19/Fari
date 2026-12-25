//! Éditeur de liens de `fari compiler` pour Windows (format PE).
//!
//! Comme [`super::lieur`] pour ELF, il insère le code d'un programme
//! (fichier objet COFF produit par le générateur de code) dans le socle
//! (la runtime compilée en `.exe`) :
//!
//! 1. les sections du fichier objet sont rangées dans de nouvelles sections
//!    de l'image, placées après celles du socle, une par droit d'accès
//!    (lecture ; lecture et exécution ; lecture et écriture) ;
//! 2. les relocations sont appliquées : relatives au compteur ordinal
//!    (`REL32`) ou à la base de l'image (`ADDR32NB`), elles ne dépendent pas
//!    de l'adresse de chargement, que Windows choisit au hasard (ASLR) ;
//! 3. les en-têtes de section sont ajoutés (en faisant de la place au besoin
//!    après les en-têtes), la taille de l'image et la somme de contrôle
//!    sont mises à jour ;
//! 4. l'adresse du point d'entrée, relative à la structure `InfoSocle` du
//!    socle, y est écrite.
//!
//! Seuls PE32+ (64 bits) et le processeur x86-64 sont pris en charge.

use super::lieur::{aligner, chercher_info_socle, verifier_info_socle};
use fari_abi::{InfoSocle, INFO_SOCLE_ENTREE, SECTION_SOCLE};

pub(super) const MACHINE_AMD64: u16 = 0x8664;
pub(super) const PE32_PLUS: u16 = 0x20B;

pub(super) const TAILLE_EN_TETE_COFF: usize = 20;
pub(super) const TAILLE_SECTION: usize = 40;
const TAILLE_SYMBOLE: usize = 18;
const TAILLE_RELOCATION: usize = 10;

pub(super) const SCN_CNT_CODE: u32 = 0x20;
pub(super) const SCN_CNT_INITIALIZED_DATA: u32 = 0x40;
pub(super) const SCN_CNT_UNINITIALIZED_DATA: u32 = 0x80;
pub(super) const SCN_LNK_INFO: u32 = 0x200;
pub(super) const SCN_LNK_REMOVE: u32 = 0x800;
const SCN_ALIGN_MASQUE: u32 = 0x00F0_0000;
const SCN_LNK_NRELOC_OVFL: u32 = 0x0100_0000;
pub(super) const SCN_MEM_DISCARDABLE: u32 = 0x0200_0000;
pub(super) const SCN_MEM_EXECUTE: u32 = 0x2000_0000;
pub(super) const SCN_MEM_READ: u32 = 0x4000_0000;
pub(super) const SCN_MEM_WRITE: u32 = 0x8000_0000;

pub(super) const REL_AMD64_ABSOLUTE: u16 = 0;
pub(super) const REL_AMD64_ADDR32NB: u16 = 3;
pub(super) const REL_AMD64_REL32: u16 = 4;
pub(super) const REL_AMD64_REL32_5: u16 = 9;

/// Répertoires de données (dans l'en-tête optionnel) dont le contenu
/// désigne des positions dans le fichier.
const REPERTOIRE_SECURITE: usize = 4;
const REPERTOIRE_DEBOGAGE: usize = 6;

// ─── Lecture ──────────────────────────────────────────────────────────────

/// Fichier lu avec vérification des bornes.
pub(super) struct Octets<'a> {
    o: &'a [u8],
    quoi: &'static str,
}

impl<'a> Octets<'a> {
    pub(super) fn tranche(&self, debut: usize, taille: usize) -> Result<&'a [u8], String> {
        debut
            .checked_add(taille)
            .filter(|f| *f <= self.o.len())
            .map(|f| &self.o[debut..f])
            .ok_or_else(|| format!("{} : fichier tronqué ou abîmé", self.quoi))
    }

    fn u16(&self, a: usize) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.tranche(a, 2)?.try_into().unwrap()))
    }

    fn u32(&self, a: usize) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.tranche(a, 4)?.try_into().unwrap()))
    }
}

pub(super) fn ecrire_u16(o: &mut [u8], a: usize, v: u16) {
    o[a..a + 2].copy_from_slice(&v.to_le_bytes());
}

pub(super) fn ecrire_u32(o: &mut [u8], a: usize, v: u32) {
    o[a..a + 4].copy_from_slice(&v.to_le_bytes());
}

pub(super) fn lire_u32(o: &[u8], a: usize) -> u32 {
    u32::from_le_bytes(o[a..a + 4].try_into().unwrap())
}

/// En-tête de section (image ou fichier objet).
#[derive(Clone, Debug)]
pub(super) struct Section {
    pub(super) nom: [u8; 8],
    pub(super) taille_virtuelle: u32,
    pub(super) adresse: u32,
    pub(super) taille_brute: u32,
    pub(super) position: u32,
    pub(super) relocations: u32,
    pub(super) nb_relocations: u16,
    pub(super) drapeaux: u32,
}

impl Section {
    fn lire(f: &Octets, a: usize) -> Result<Section, String> {
        let e = f.tranche(a, TAILLE_SECTION)?;
        Ok(Section {
            nom: e[..8].try_into().unwrap(),
            taille_virtuelle: lire_u32(e, 8),
            adresse: lire_u32(e, 12),
            taille_brute: lire_u32(e, 16),
            position: lire_u32(e, 20),
            relocations: lire_u32(e, 24),
            nb_relocations: u16::from_le_bytes([e[32], e[33]]),
            drapeaux: lire_u32(e, 36),
        })
    }

    pub(super) fn octets(&self) -> [u8; TAILLE_SECTION] {
        let mut e = [0u8; TAILLE_SECTION];
        e[..8].copy_from_slice(&self.nom);
        ecrire_u32(&mut e, 8, self.taille_virtuelle);
        ecrire_u32(&mut e, 12, self.adresse);
        ecrire_u32(&mut e, 16, self.taille_brute);
        ecrire_u32(&mut e, 20, self.position);
        ecrire_u32(&mut e, 36, self.drapeaux);
        e
    }

    /// Fin de la section en mémoire (adresse relative à l'image).
    pub(super) fn fin(&self) -> u64 {
        self.adresse as u64 + self.taille_virtuelle.max(self.taille_brute) as u64
    }

    /// Alignement demandé par une section de fichier objet.
    pub(super) fn alignement(&self) -> u64 {
        match (self.drapeaux & SCN_ALIGN_MASQUE) >> 20 {
            0 => 16, // valeur par défaut des fichiers objets
            n => 1 << (n - 1),
        }
    }
}

/// Symbole d'un fichier objet COFF.
pub(super) struct Symbole {
    pub(super) nom: String,
    pub(super) valeur: u32,
    pub(super) section: i16,
}

/// Fichier objet COFF : en-têtes de section et symboles (indexés comme dans
/// le fichier : les enregistrements auxiliaires occupent leur place).
pub(super) struct Objet<'a> {
    pub(super) f: Octets<'a>,
    pub(super) sections: Vec<Section>,
    pub(super) symboles: Vec<Option<Symbole>>,
}

pub(super) fn lire_objet(objet: &[u8]) -> Result<Objet<'_>, String> {
    let f = Octets { o: objet, quoi: "code du programme" };
    let machine = f.u16(0)?;
    if machine != MACHINE_AMD64 {
        return Err(format!("code du programme : processeur COFF n° {machine:#x} non pris en charge (x86-64 seulement)"));
    }
    let nb_sections = f.u16(2)? as usize;
    let (table, nb_symboles) = (f.u32(8)? as usize, f.u32(12)? as usize);
    if f.u16(16)? != 0 {
        return Err("code du programme : fichier objet COFF attendu (en-tête optionnel présent)".into());
    }
    let sections = (0..nb_sections)
        .map(|i| Section::lire(&f, TAILLE_EN_TETE_COFF + i * TAILLE_SECTION))
        .collect::<Result<Vec<_>, _>>()?;
    let chaines = table + nb_symboles * TAILLE_SYMBOLE;
    let chaine = |decalage: usize| -> Result<String, String> {
        let debut = chaines.checked_add(decalage).filter(|d| *d < objet.len()).ok_or("code du programme : nom hors du fichier")?;
        let fin = objet[debut..].iter().position(|o| *o == 0).map(|p| debut + p).unwrap_or(objet.len());
        Ok(String::from_utf8_lossy(&objet[debut..fin]).into_owned())
    };
    let mut symboles = Vec::with_capacity(nb_symboles);
    let mut i = 0;
    while i < nb_symboles {
        let e = f.tranche(table + i * TAILLE_SYMBOLE, TAILLE_SYMBOLE)?;
        let nom = if e[..4] == [0; 4] {
            chaine(lire_u32(e, 4) as usize)?
        } else {
            let fin = e[..8].iter().position(|o| *o == 0).unwrap_or(8);
            String::from_utf8_lossy(&e[..fin]).into_owned()
        };
        let section = i16::from_le_bytes([e[12], e[13]]);
        symboles.push(Some(Symbole { nom, valeur: lire_u32(e, 8), section }));
        let auxiliaires = e[17] as usize;
        symboles.extend((0..auxiliaires).map(|_| None));
        i += 1 + auxiliaires;
    }
    Ok(Objet { f, sections, symboles })
}

/// Relocations d'une section de fichier objet : (position, symbole, type).
pub(super) fn relocations(o: &Objet, sec: &Section) -> Result<Vec<(u32, u32, u16)>, String> {
    let mut nombre = sec.nb_relocations as usize;
    let mut debut = sec.relocations as usize;
    if sec.drapeaux & SCN_LNK_NRELOC_OVFL != 0 && nombre == 0xFFFF {
        // Plus de 65 535 relocations : le vrai nombre (compté avec cette
        // première entrée) est dans la première.
        nombre = (o.f.u32(debut)? as usize).checked_sub(1).ok_or("code du programme : relocations abîmées")?;
        debut += TAILLE_RELOCATION;
    }
    (0..nombre)
        .map(|k| {
            let a = debut + k * TAILLE_RELOCATION;
            Ok((o.f.u32(a)?, o.f.u32(a + 4)?, o.f.u16(a + 8)?))
        })
        .collect()
}

// ─── Édition des liens ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Droits {
    Execution,
    Lecture,
    Ecriture,
}

impl Droits {
    pub(super) fn de(drapeaux: u32) -> Droits {
        if drapeaux & SCN_MEM_EXECUTE != 0 {
            Droits::Execution
        } else if drapeaux & SCN_MEM_WRITE != 0 {
            Droits::Ecriture
        } else {
            Droits::Lecture
        }
    }

    fn nom(self) -> [u8; 8] {
        *match self {
            Droits::Execution => b".fari_tx",
            Droits::Lecture => b".fari_ro",
            Droits::Ecriture => b".fari_rw",
        }
    }

    fn drapeaux(self) -> u32 {
        match self {
            Droits::Execution => SCN_CNT_CODE | SCN_MEM_EXECUTE | SCN_MEM_READ,
            Droits::Lecture => SCN_CNT_INITIALIZED_DATA | SCN_MEM_READ,
            Droits::Ecriture => SCN_CNT_INITIALIZED_DATA | SCN_MEM_READ | SCN_MEM_WRITE,
        }
    }
}

/// Section du fichier objet placée dans l'image.
struct Placee {
    indice: usize,
    droits: Droits,
    sans_octets: bool,
    /// Adresse relative à l'image.
    adresse: u64,
    /// Position dans le fichier produit (si elle a des octets).
    position: u64,
    taille: u64,
}

/// Insère le fichier objet COFF `objet` dans le socle PE `socle` et rend
/// l'exécutable, dont le point d'entrée est le symbole `entree`.
pub fn lier(socle: &[u8], objet: &[u8], entree: &str) -> Result<Vec<u8>, String> {
    let s = Octets { o: socle, quoi: "socle" };
    let pe = s.u32(0x3C)? as usize;
    if s.tranche(pe, 4)? != b"PE\0\0" {
        return Err("socle : ce n'est pas un exécutable Windows (signature PE absente)".into());
    }
    let coff = pe + 4;
    let machine = s.u16(coff)?;
    if machine != MACHINE_AMD64 {
        return Err(format!("socle : processeur n° {machine:#x} non pris en charge (x86-64 seulement)"));
    }
    let nb_sections = s.u16(coff + 2)? as usize;
    if s.u32(coff + 8)? != 0 {
        return Err("socle : table de symboles COFF présente (le socle doit être dépouillé)".into());
    }
    let taille_optionnel = s.u16(coff + 16)? as usize;
    let opt = coff + TAILLE_EN_TETE_COFF;
    if s.u16(opt)? != PE32_PLUS {
        return Err("socle : seul le format PE32+ (64 bits) est pris en charge".into());
    }
    let (alignement_memoire, alignement_fichier) = (s.u32(opt + 32)? as u64, s.u32(opt + 36)? as u64);
    if !alignement_memoire.is_power_of_two() || !alignement_fichier.is_power_of_two() || alignement_fichier < 512 {
        return Err("socle : alignements des sections invalides".into());
    }
    let taille_en_tetes = s.u32(opt + 60)? as usize;
    let nb_repertoires = (s.u32(opt + 108)? as usize).min(16);
    let repertoire = |i: usize| -> Result<(u32, u32), String> {
        if i >= nb_repertoires {
            return Ok((0, 0));
        }
        Ok((s.u32(opt + 112 + i * 8)?, s.u32(opt + 116 + i * 8)?))
    };
    if repertoire(REPERTOIRE_SECURITE)?.0 != 0 {
        return Err("socle : signé (Authenticode) ; il faut un socle sans signature".into());
    }
    let table_sections = opt + taille_optionnel;
    let sections = (0..nb_sections)
        .map(|i| Section::lire(&s, table_sections + i * TAILLE_SECTION))
        .collect::<Result<Vec<_>, _>>()?;
    let fin_brute = sections.iter().map(|c| c.position as usize + c.taille_brute as usize).max().unwrap_or(taille_en_tetes);
    if socle.len() > fin_brute.max(taille_en_tetes) {
        return Err("socle : données après les sections (signature, archive…) : il faut un socle neuf".into());
    }
    let premiere_adresse = sections.iter().map(|c| c.adresse as usize).min().unwrap_or(0x1000);

    // Fichier objet : sections à charger.
    let o = lire_objet(objet)?;
    let mut placees: Vec<Placee> = Vec::new();
    for (i, sec) in o.sections.iter().enumerate() {
        let taille = sec.taille_brute as u64;
        if sec.drapeaux & (SCN_LNK_REMOVE | SCN_LNK_INFO | SCN_MEM_DISCARDABLE) != 0 || taille == 0 {
            continue;
        }
        let sans_octets = sec.drapeaux & SCN_CNT_UNINITIALIZED_DATA != 0;
        placees.push(Placee { indice: i, droits: Droits::de(sec.drapeaux), sans_octets, adresse: 0, position: 0, taille });
    }
    placees.sort_by_key(|p| (p.droits, p.sans_octets, p.indice));
    let mut droits_presents: Vec<Droits> = placees.iter().map(|p| p.droits).collect();
    droits_presents.dedup();

    // Place pour les nouveaux en-têtes de section : au besoin, les données
    // des sections sont décalées dans le fichier (pas en mémoire).
    let fin_table = table_sections + (nb_sections + droits_presents.len()) * TAILLE_SECTION;
    let nouvelle_taille_en_tetes = aligner(fin_table.max(taille_en_tetes) as u64, alignement_fichier) as usize;
    if nouvelle_taille_en_tetes > premiere_adresse {
        return Err("socle : pas de place pour de nouvelles sections dans les en-têtes".into());
    }
    let decalage = nouvelle_taille_en_tetes - taille_en_tetes;
    let mut sortie = Vec::with_capacity(socle.len() + objet.len() + 4096);
    sortie.extend_from_slice(&socle[..taille_en_tetes]);
    sortie.resize(nouvelle_taille_en_tetes, 0);
    sortie.extend_from_slice(&socle[taille_en_tetes..]);
    let mut sections = sections;
    if decalage > 0 {
        for c in sections.iter_mut().filter(|c| c.position != 0) {
            c.position += decalage as u32;
        }
        // Les entrées du répertoire de débogage désignent des positions.
        let (adresse, taille) = repertoire(REPERTOIRE_DEBOGAGE)?;
        if adresse != 0 {
            let debut = position_de(&sections, adresse as u64).ok_or("socle : répertoire de débogage hors des sections")?;
            for k in 0..taille as usize / 28 {
                let a = debut + k * 28 + 24;
                let p = lire_u32(&sortie, a);
                if p != 0 {
                    ecrire_u32(&mut sortie, a, p + decalage as u32);
                }
            }
        }
    }

    // Disposition des nouvelles sections, après les autres.
    let mut adresse = aligner(sections.iter().map(Section::fin).max().unwrap_or(0), alignement_memoire);
    let mut position = aligner(sortie.len() as u64, alignement_fichier);
    let mut nouvelles = Vec::new();
    for droits in &droits_presents {
        let debut = adresse;
        let mut curseur = adresse;
        let mut fin_octets = adresse;
        for p in placees.iter_mut().filter(|p| p.droits == *droits) {
            curseur = aligner(curseur, o.sections[p.indice].alignement());
            p.adresse = curseur;
            p.position = position + (curseur - debut);
            curseur += p.taille;
            if !p.sans_octets {
                fin_octets = curseur;
            }
        }
        let taille_brute = aligner(fin_octets - debut, alignement_fichier);
        nouvelles.push(Section {
            nom: droits.nom(),
            taille_virtuelle: u32::try_from(curseur - debut).map_err(|_| "code du programme trop gros")?,
            adresse: u32::try_from(debut).map_err(|_| "image trop grosse")?,
            taille_brute: taille_brute as u32,
            position: if taille_brute == 0 { 0 } else { position as u32 },
            relocations: 0,
            nb_relocations: 0,
            drapeaux: droits.drapeaux(),
        });
        position += taille_brute;
        adresse = aligner(curseur, alignement_memoire);
    }

    // Contenu des nouvelles sections.
    sortie.resize(position as usize, 0);
    for p in placees.iter().filter(|p| !p.sans_octets) {
        let sec = &o.sections[p.indice];
        let contenu = o.f.tranche(sec.position as usize, sec.taille_brute as usize)?;
        sortie[p.position as usize..(p.position + p.taille) as usize].copy_from_slice(contenu);
    }

    // Symboles et relocations (adresses relatives à l'image).
    let adresse_section = |i: usize| placees.iter().find(|p| p.indice == i);
    let adresse_symbole = |n: u32| -> Result<u64, String> {
        let sym = o.symboles.get(n as usize).and_then(Option::as_ref).ok_or("code du programme : symbole inconnu")?;
        match sym.section {
            0 => Err(format!("code du programme : le symbole « {} » n'est défini nulle part", sym.nom)),
            i if i > 0 => adresse_section(i as usize - 1)
                .map(|p| p.adresse + sym.valeur as u64)
                .ok_or_else(|| format!("code du programme : le symbole « {} » n'est pas chargé", sym.nom)),
            _ => Err(format!("code du programme : symbole « {} » non pris en charge", sym.nom)),
        }
    };
    for p in &placees {
        let sec = &o.sections[p.indice];
        for (decalage, symbole, type_) in relocations(&o, sec)? {
            if type_ == REL_AMD64_ABSOLUTE {
                continue;
            }
            if p.sans_octets || decalage as u64 + 4 > p.taille {
                return Err("code du programme : relocation hors de sa section".into());
            }
            let ou = (p.position + decalage as u64) as usize;
            let cible = adresse_symbole(symbole)?;
            let addende = lire_u32(&sortie, ou) as i32 as i64;
            let valeur = match type_ {
                REL_AMD64_ADDR32NB => cible as i64 + addende,
                REL_AMD64_REL32..=REL_AMD64_REL32_5 => {
                    // Relatif à la fin du champ, plus 0 à 5 octets.
                    let depuis = p.adresse + decalage as u64 + 4 + (type_ - REL_AMD64_REL32) as u64;
                    cible as i64 + addende - depuis as i64
                }
                autre => {
                    return Err(format!(
                        "code du programme : relocation COFF de type {autre} non prise en charge \
                         (le code doit être indépendant de la position)"
                    ))
                }
            };
            let v = i32::try_from(valeur).map_err(|_| "code du programme : saut trop lointain".to_string())?;
            sortie[ou..ou + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    // Point d'entrée, relatif à `InfoSocle`.
    let place_info = sections
        .iter()
        .find(|c| c.nom.starts_with(&SECTION_SOCLE.as_bytes()[..8]))
        .map(|c| c.position as usize)
        .map_or_else(|| chercher_info_socle(&sortie).map(|p| p as usize), Ok)?;
    verifier_info_socle(sortie.get(place_info..place_info + std::mem::size_of::<InfoSocle>()).unwrap_or(&[]))?;
    let adresse_info = adresse_de(&sections, place_info).ok_or("socle : structure InfoSocle hors des sections")?;
    let n = o
        .symboles
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.nom == entree && s.section > 0))
        .ok_or_else(|| format!("code du programme : point d'entrée « {entree} » absent"))?;
    let relatif = adresse_symbole(n as u32)? as i64 - adresse_info as i64;
    sortie[place_info + INFO_SOCLE_ENTREE..place_info + INFO_SOCLE_ENTREE + 8].copy_from_slice(&relatif.to_le_bytes());

    // En-têtes : sections, tailles, somme de contrôle.
    for (i, c) in sections.iter().chain(&nouvelles).enumerate() {
        let a = table_sections + i * TAILLE_SECTION;
        sortie[a..a + TAILLE_SECTION].copy_from_slice(&c.octets());
        if i < nb_sections {
            // Garder les champs des sections du socle que l'on ne réécrit pas.
            sortie[a + 24..a + 36].copy_from_slice(&socle[a + 24..a + 36]);
        }
    }
    ecrire_u16(&mut sortie, coff + 2, (nb_sections + nouvelles.len()) as u16);
    let fin_image = nouvelles.iter().map(Section::fin).chain(sections.iter().map(Section::fin)).max().unwrap_or(0);
    ecrire_u32(&mut sortie, opt + 56, aligner(fin_image, alignement_memoire) as u32);
    ecrire_u32(&mut sortie, opt + 60, nouvelle_taille_en_tetes as u32);
    let code: u32 = nouvelles.iter().filter(|c| c.drapeaux & SCN_CNT_CODE != 0).map(|c| c.taille_brute).sum();
    let donnees: u32 = nouvelles.iter().filter(|c| c.drapeaux & SCN_CNT_INITIALIZED_DATA != 0).map(|c| c.taille_brute).sum();
    let (taille_code, taille_donnees) = (lire_u32(&sortie, opt + 4), lire_u32(&sortie, opt + 8));
    ecrire_u32(&mut sortie, opt + 4, taille_code.wrapping_add(code));
    ecrire_u32(&mut sortie, opt + 8, taille_donnees.wrapping_add(donnees));
    let somme = somme_de_controle(&sortie, opt + 64);
    ecrire_u32(&mut sortie, opt + 64, somme);
    Ok(sortie)
}

/// Position dans le fichier de l'adresse (relative à l'image) `adresse`.
fn position_de(sections: &[Section], adresse: u64) -> Option<usize> {
    sections
        .iter()
        .find(|c| c.adresse as u64 <= adresse && adresse < c.adresse as u64 + c.taille_brute as u64)
        .map(|c| (c.position as u64 + adresse - c.adresse as u64) as usize)
}

/// Adresse (relative à l'image) de la position `position` du fichier.
fn adresse_de(sections: &[Section], position: usize) -> Option<u64> {
    let position = position as u64;
    sections
        .iter()
        .find(|c| c.position != 0 && c.position as u64 <= position && position < c.position as u64 + c.taille_brute as u64)
        .map(|c| c.adresse as u64 + position - c.position as u64)
}

/// Somme de contrôle d'une image PE (celle de `CheckSumMappedFile`), le
/// champ qui la contient (à `champ`) compté comme nul.
pub(super) fn somme_de_controle(o: &[u8], champ: usize) -> u32 {
    let mut somme: u64 = 0;
    for (i, mot) in o.chunks(2).enumerate() {
        if i * 2 == champ || i * 2 == champ + 2 {
            continue;
        }
        let v = if mot.len() == 2 { u16::from_le_bytes([mot[0], mot[1]]) } else { mot[0] as u16 };
        somme += v as u64;
        somme = (somme & 0xFFFF) + (somme >> 16);
    }
    somme = (somme & 0xFFFF) + (somme >> 16);
    (somme as u32).wrapping_add(o.len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_ce_qui_n_est_pas_pe() {
        let mut faux = vec![0u8; 256];
        faux[..2].copy_from_slice(b"MZ");
        faux[0x3C] = 0x40;
        assert!(lier(&faux, b"", "x").unwrap_err().contains("PE"));
    }

    #[test]
    fn somme_connue() {
        // Somme des mots (champ exclu), repliée sur 16 bits, plus la taille.
        let o = [1u8, 0, 2, 0, 0xFF, 0xFF, 0xFF, 0xFF, 3];
        assert_eq!(somme_de_controle(&o, 4), 1 + 2 + 3 + 9);
        let plein = [0xFFu8; 4];
        assert_eq!(somme_de_controle(&plein, 100), 0xFFFF + 4);
    }

    #[test]
    fn alignement_des_sections_objet() {
        let mut s = Section { nom: [0; 8], taille_virtuelle: 0, adresse: 0, taille_brute: 0, position: 0, relocations: 0, nb_relocations: 0, drapeaux: 0 };
        assert_eq!(s.alignement(), 16);
        s.drapeaux = 0x0050_0000; // IMAGE_SCN_ALIGN_16BYTES
        assert_eq!(s.alignement(), 16);
        s.drapeaux = 0x0040_0000; // IMAGE_SCN_ALIGN_8BYTES
        assert_eq!(s.alignement(), 8);
        s.drapeaux = 0x0010_0000; // IMAGE_SCN_ALIGN_1BYTES
        assert_eq!(s.alignement(), 1);
    }
}
