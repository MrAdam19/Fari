//! Éditeur de liens de `fari compiler`.
//!
//! Il insère le code d'un programme (fichier objet relogeable ELF produit
//! par le générateur de code) dans le socle (la runtime compilée en
//! exécutable statique) :
//!
//! 1. les sections du fichier objet sont rangées dans de nouveaux segments
//!    chargés (`PT_LOAD`) placés après ceux du socle, un par droit d'accès
//!    (lecture ; lecture et exécution ; lecture et écriture) ;
//! 2. les relocations du fichier objet sont appliquées : elles sont toutes
//!    relatives au compteur ordinal (ou, sur ARM64, prennent le bas d'une
//!    adresse dans sa page de 4 Kio, qui ne dépend pas non plus de l'adresse
//!    de chargement, toujours multiple de la page), donc l'adresse de
//!    chargement du socle n'a pas à être connue (exécutable indépendant de
//!    la position) ;
//! 3. la table des en-têtes de programme, qui doit grandir, est recopiée au
//!    début du premier nouveau segment ;
//! 4. l'adresse du point d'entrée, relative à la structure `InfoSocle` du
//!    socle, y est écrite ;
//! 5. des en-têtes de section sont ajoutés pour les nouvelles sections
//!    (utile pour `objdump`, sans effet à l'exécution).
//!
//! Seul le format ELF 64 bits petit-boutiste est lu. Processeurs : x86-64
//! et ARM64 (aarch64). Pour un socle Windows (format PE), voir
//! [`super::lieur_pe`] ; pour macOS (format Mach-O), [`super::lieur_macho`].

use fari_abi::{InfoSocle, INFO_SOCLE_ENTREE, MAGIQUE_SOCLE, SECTION_SOCLE, VERSION};

pub(super) const ET_REL: u16 = 1;
const ET_EXEC: u16 = 2;
pub(super) const ET_DYN: u16 = 3;
pub(super) const EM_X86_64: u16 = 62;
pub(super) const EM_AARCH64: u16 = 183;

pub(super) const PT_LOAD: u32 = 1;
const PT_PHDR: u32 = 6;
pub(super) const PF_X: u32 = 1;
pub(super) const PF_W: u32 = 2;
pub(super) const PF_R: u32 = 4;

pub(super) const SHT_PROGBITS: u32 = 1;
pub(super) const SHT_SYMTAB: u32 = 2;
pub(super) const SHT_STRTAB: u32 = 3;
pub(super) const SHT_RELA: u32 = 4;
pub(super) const SHT_NOBITS: u32 = 8;
pub(super) const SHT_REL: u32 = 9;
pub(super) const SHF_WRITE: u64 = 1;
pub(super) const SHF_ALLOC: u64 = 2;
pub(super) const SHF_EXECINSTR: u64 = 4;
pub(super) const SHF_TLS: u64 = 0x400;

pub(super) const SHN_UNDEF: u16 = 0;
pub(super) const SHN_LORESERVE: u16 = 0xff00;
pub(super) const SHN_ABS: u16 = 0xfff1;

const R_X86_64_NONE: u32 = 0;
const R_X86_64_PC32: u32 = 2;
pub(super) const R_X86_64_PLT32: u32 = 4;
const R_X86_64_PC64: u32 = 24;

const R_AARCH64_NONE: u32 = 0;
const R_AARCH64_PREL64: u32 = 260;
const R_AARCH64_PREL32: u32 = 261;
const R_AARCH64_ADR_PREL_LO21: u32 = 274;
pub(super) const R_AARCH64_ADR_PREL_PG_HI21: u32 = 275;
pub(super) const R_AARCH64_ADD_ABS_LO12_NC: u32 = 277;
pub(super) const R_AARCH64_LDST8_ABS_LO12_NC: u32 = 278;
const R_AARCH64_JUMP26: u32 = 282;
pub(super) const R_AARCH64_CALL26: u32 = 283;
pub(super) const R_AARCH64_LDST16_ABS_LO12_NC: u32 = 284;
pub(super) const R_AARCH64_LDST32_ABS_LO12_NC: u32 = 285;
pub(super) const R_AARCH64_LDST64_ABS_LO12_NC: u32 = 286;
pub(super) const R_AARCH64_LDST128_ABS_LO12_NC: u32 = 299;

pub(super) const TAILLE_PHDR: usize = 56;
pub(super) const TAILLE_SHDR: usize = 64;

// ─── Lecture ──────────────────────────────────────────────────────────────

/// Fichier ELF 64 bits petit-boutiste, lu avec vérification des bornes.
pub(super) struct Elf<'a> {
    o: &'a [u8],
    quoi: &'static str,
}

impl<'a> Elf<'a> {
    pub(super) fn nouveau(o: &'a [u8], quoi: &'static str) -> Result<Elf<'a>, String> {
        if o.len() < 64 || &o[..4] != b"\x7fELF" {
            return Err(format!("{quoi} : ce n'est pas un fichier ELF"));
        }
        if o[4] != 2 || o[5] != 1 {
            return Err(format!("{quoi} : seul le format ELF 64 bits petit-boutiste est pris en charge"));
        }
        Ok(Elf { o, quoi })
    }

    pub(super) fn octets(&self, debut: u64, taille: u64) -> Result<&'a [u8], String> {
        let fin = debut.checked_add(taille).filter(|f| *f <= self.o.len() as u64);
        match fin {
            Some(fin) => Ok(&self.o[debut as usize..fin as usize]),
            None => Err(format!("{} : fichier tronqué ou abîmé", self.quoi)),
        }
    }

    pub(super) fn u16(&self, a: u64) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.octets(a, 2)?.try_into().unwrap()))
    }

    pub(super) fn u32(&self, a: u64) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.octets(a, 4)?.try_into().unwrap()))
    }

    pub(super) fn u64(&self, a: u64) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.octets(a, 8)?.try_into().unwrap()))
    }

    pub(super) fn type_(&self) -> Result<u16, String> {
        self.u16(16)
    }

    pub(super) fn machine(&self) -> Result<u16, String> {
        self.u16(18)
    }

    fn segments(&self) -> Result<Vec<Segment>, String> {
        let (debut, taille, nombre) = (self.u64(32)?, self.u16(54)? as u64, self.u16(56)? as u64);
        if nombre == 0xffff {
            return Err(format!("{} : trop d'en-têtes de programme", self.quoi));
        }
        if nombre > 0 && taille != TAILLE_PHDR as u64 {
            return Err(format!("{} : en-têtes de programme de taille inattendue", self.quoi));
        }
        (0..nombre)
            .map(|i| {
                let a = debut + i * taille;
                Ok(Segment {
                    type_: self.u32(a)?,
                    drapeaux: self.u32(a + 4)?,
                    decalage: self.u64(a + 8)?,
                    adresse: self.u64(a + 16)?,
                    physique: self.u64(a + 24)?,
                    taille_fichier: self.u64(a + 32)?,
                    taille_memoire: self.u64(a + 40)?,
                    alignement: self.u64(a + 48)?,
                })
            })
            .collect()
    }

    pub(super) fn sections(&self) -> Result<Vec<Section>, String> {
        let (debut, taille, nombre) = (self.u64(40)?, self.u16(58)? as u64, self.u16(60)? as u64);
        if nombre == 0 {
            return Ok(Vec::new());
        }
        if taille != TAILLE_SHDR as u64 {
            return Err(format!("{} : en-têtes de section de taille inattendue", self.quoi));
        }
        (0..nombre)
            .map(|i| {
                let a = debut + i * taille;
                Ok(Section {
                    nom: self.u32(a)?,
                    type_: self.u32(a + 4)?,
                    drapeaux: self.u64(a + 8)?,
                    adresse: self.u64(a + 16)?,
                    decalage: self.u64(a + 24)?,
                    taille: self.u64(a + 32)?,
                    lien: self.u32(a + 40)?,
                    info: self.u32(a + 44)?,
                    alignement: self.u64(a + 48)?,
                    taille_entree: self.u64(a + 56)?,
                })
            })
            .collect()
    }

    pub(super) fn indice_noms_sections(&self) -> Result<usize, String> {
        Ok(self.u16(62)? as usize)
    }

    /// Chaîne terminée par un zéro dans une table de chaînes.
    pub(super) fn chaine(&self, table: &Section, decalage: u32) -> Result<&'a str, String> {
        let t = self.octets(table.decalage, table.taille)?;
        let reste = t.get(decalage as usize..).ok_or_else(|| format!("{} : nom hors de sa table", self.quoi))?;
        let fin = reste.iter().position(|c| *c == 0).unwrap_or(reste.len());
        std::str::from_utf8(&reste[..fin]).map_err(|_| format!("{} : nom illisible", self.quoi))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Segment {
    pub(super) type_: u32,
    pub(super) drapeaux: u32,
    pub(super) decalage: u64,
    pub(super) adresse: u64,
    pub(super) physique: u64,
    pub(super) taille_fichier: u64,
    pub(super) taille_memoire: u64,
    pub(super) alignement: u64,
}

impl Segment {
    pub(super) fn ecrire(&self, sortie: &mut Vec<u8>) {
        sortie.extend_from_slice(&self.type_.to_le_bytes());
        sortie.extend_from_slice(&self.drapeaux.to_le_bytes());
        for v in [self.decalage, self.adresse, self.physique, self.taille_fichier, self.taille_memoire, self.alignement] {
            sortie.extend_from_slice(&v.to_le_bytes());
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Section {
    pub(super) nom: u32,
    pub(super) type_: u32,
    pub(super) drapeaux: u64,
    pub(super) adresse: u64,
    pub(super) decalage: u64,
    pub(super) taille: u64,
    pub(super) lien: u32,
    pub(super) info: u32,
    pub(super) alignement: u64,
    pub(super) taille_entree: u64,
}

impl Section {
    pub(super) fn ecrire(&self, sortie: &mut Vec<u8>) {
        sortie.extend_from_slice(&self.nom.to_le_bytes());
        sortie.extend_from_slice(&self.type_.to_le_bytes());
        for v in [self.drapeaux, self.adresse, self.decalage, self.taille] {
            sortie.extend_from_slice(&v.to_le_bytes());
        }
        sortie.extend_from_slice(&self.lien.to_le_bytes());
        sortie.extend_from_slice(&self.info.to_le_bytes());
        sortie.extend_from_slice(&self.alignement.to_le_bytes());
        sortie.extend_from_slice(&self.taille_entree.to_le_bytes());
    }
}

pub(super) fn aligner(v: u64, a: u64) -> u64 {
    let a = a.max(1);
    v.div_ceil(a) * a
}

// ─── Édition des liens ────────────────────────────────────────────────────

/// Droits d'un nouveau segment.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Droits {
    Lecture,
    Execution,
    Ecriture,
}

impl Droits {
    fn drapeaux(self) -> u32 {
        match self {
            Droits::Lecture => PF_R,
            Droits::Execution => PF_R | PF_X,
            Droits::Ecriture => PF_R | PF_W,
        }
    }

    fn nom(self) -> &'static str {
        match self {
            Droits::Lecture => ".fari.rodata",
            Droits::Execution => ".fari.text",
            Droits::Ecriture => ".fari.data",
        }
    }
}

/// Section du fichier objet placée dans l'exécutable.
struct Placee {
    indice: usize,
    droits: Droits,
    sans_octets: bool,
    /// Adresse dans l'exécutable (relative à l'adresse de chargement).
    adresse: u64,
    /// Position dans le fichier produit.
    decalage: u64,
    taille: u64,
}

/// Insère le fichier objet `objet` dans le socle `socle` et rend
/// l'exécutable, dont le point d'entrée est le symbole `entree`.
pub fn lier(socle: &[u8], objet: &[u8], entree: &str) -> Result<Vec<u8>, String> {
    if socle.starts_with(b"MZ") {
        return super::lieur_pe::lier(socle, objet, entree);
    }
    if super::lieur_macho::est_macho(socle) {
        return super::lieur_macho::lier(socle, objet, entree);
    }
    let s = Elf::nouveau(socle, "socle")?;
    let o = Elf::nouveau(objet, "code du programme")?;
    if !matches!(s.type_()?, ET_EXEC | ET_DYN) {
        return Err("socle : ce n'est pas un exécutable".into());
    }
    if o.type_()? != ET_REL {
        return Err("code du programme : fichier objet relogeable attendu".into());
    }
    if s.machine()? != o.machine()? {
        return Err(format!(
            "le socle (processeur n° {}) et le code (processeur n° {}) ne visent pas le même processeur",
            s.machine()?,
            o.machine()?
        ));
    }
    let machine = o.machine()?;
    if !matches!(machine, EM_X86_64 | EM_AARCH64) {
        return Err(format!("processeur n° {machine} non pris en charge (x86-64 et ARM64 seulement)"));
    }

    // Socle : segments chargés, structure `InfoSocle`.
    let segments = s.segments()?;
    let charges: Vec<&Segment> = segments.iter().filter(|p| p.type_ == PT_LOAD).collect();
    let premier = *charges.first().ok_or("socle : aucun segment chargé")?;
    let page = charges.iter().map(|p| p.alignement).max().unwrap_or(0x1000).max(0x1000);
    if !page.is_power_of_two() {
        return Err("socle : alignement des segments invalide".into());
    }
    // Les anciens noyaux placent la table des en-têtes en mémoire à
    // « adresse − position » du premier segment : on garde ce décalage.
    let ecart = premier.adresse.wrapping_sub(premier.decalage);
    let fin_memoire = charges.iter().map(|p| p.adresse + p.taille_memoire).max().unwrap_or(0);
    let info = trouver_info_socle(&s, &segments)?;

    // Objet : sections chargées, symboles.
    let sections = o.sections()?;
    let mut placees: Vec<Placee> = Vec::new();
    for (i, sec) in sections.iter().enumerate() {
        if sec.drapeaux & SHF_ALLOC == 0 || sec.taille == 0 {
            continue;
        }
        if sec.drapeaux & SHF_TLS != 0 {
            return Err("code du programme : variables locales aux fils non prises en charge".into());
        }
        if !matches!(sec.type_, SHT_PROGBITS | SHT_NOBITS) {
            return Err(format!("code du programme : section de type {} non prise en charge", sec.type_));
        }
        let droits = if sec.drapeaux & SHF_EXECINSTR != 0 {
            Droits::Execution
        } else if sec.drapeaux & SHF_WRITE != 0 {
            Droits::Ecriture
        } else {
            Droits::Lecture
        };
        placees.push(Placee { indice: i, droits, sans_octets: sec.type_ == SHT_NOBITS, adresse: 0, decalage: 0, taille: sec.taille });
    }
    // Dans chaque segment : les sections avec octets, puis les autres.
    placees.sort_by_key(|p| (p.droits, p.sans_octets, p.indice));
    let mut droits_presents: Vec<Droits> = placees.iter().map(|p| p.droits).collect();
    droits_presents.dedup();
    if !droits_presents.contains(&Droits::Lecture) {
        // Le premier nouveau segment porte la table des en-têtes.
        droits_presents.insert(0, Droits::Lecture);
    }
    let nb_en_tetes = segments.len() + droits_presents.len();

    // Disposition : à partir d'une page libre, en mémoire comme dans le fichier.
    let debut = aligner((socle.len() as u64).max(fin_memoire.wrapping_sub(ecart)), page);
    let mut curseur = debut;
    let mut nouveaux: Vec<Segment> = Vec::new();
    let mut bornes_segments = Vec::new();
    for droits in &droits_presents {
        curseur = aligner(curseur, page);
        let debut_segment = curseur;
        if *droits == Droits::Lecture {
            curseur += (nb_en_tetes * TAILLE_PHDR) as u64;
        }
        let mut fin_fichier = curseur;
        for p in placees.iter_mut().filter(|p| p.droits == *droits) {
            curseur = aligner(curseur, sections[p.indice].alignement);
            p.decalage = curseur;
            p.adresse = curseur.wrapping_add(ecart);
            curseur += p.taille;
            if !p.sans_octets {
                fin_fichier = curseur;
            }
        }
        nouveaux.push(Segment {
            type_: PT_LOAD,
            drapeaux: droits.drapeaux(),
            decalage: debut_segment,
            adresse: debut_segment.wrapping_add(ecart),
            physique: debut_segment.wrapping_add(ecart),
            taille_fichier: fin_fichier - debut_segment,
            taille_memoire: curseur - debut_segment,
            alignement: page,
        });
        bornes_segments.push((debut_segment, fin_fichier));
    }

    // Contenu des nouveaux segments.
    let taille_fichier = bornes_segments.last().map(|b| b.1).unwrap_or(debut);
    let mut sortie = socle.to_vec();
    sortie.resize(taille_fichier as usize, 0);
    for p in placees.iter().filter(|p| !p.sans_octets) {
        let sec = &sections[p.indice];
        let contenu = o.octets(sec.decalage, sec.taille)?;
        sortie[p.decalage as usize..(p.decalage + p.taille) as usize].copy_from_slice(contenu);
    }

    // Symboles et relocations.
    let adresse_section = |i: usize| placees.iter().find(|p| p.indice == i).map(|p| (p.adresse, p.decalage));
    let table_symboles = sections.iter().position(|s| s.type_ == SHT_SYMTAB);
    let symboles = match table_symboles {
        Some(i) => lire_symboles(&o, &sections, i)?,
        None => Vec::new(),
    };
    let adresse_symbole = |n: usize| -> Result<u64, String> {
        let sym = symboles.get(n).ok_or("code du programme : symbole inconnu")?;
        match sym.section {
            SHN_UNDEF => Err(format!("code du programme : le symbole « {} » n'est défini nulle part", sym.nom)),
            SHN_ABS => Ok(sym.valeur),
            i if i < SHN_LORESERVE => adresse_section(i as usize)
                .map(|(a, _)| a.wrapping_add(sym.valeur))
                .ok_or_else(|| format!("code du programme : le symbole « {} » n'est pas chargé", sym.nom)),
            _ => Err(format!("code du programme : symbole « {} » non pris en charge", sym.nom)),
        }
    };
    for sec in &sections {
        if sec.type_ == SHT_REL {
            return Err("code du programme : relocations sans addende non prises en charge".into());
        }
        if sec.type_ != SHT_RELA {
            continue;
        }
        let Some((base, base_fichier)) = adresse_section(sec.info as usize) else {
            continue; // section non chargée (informations de débogage…)
        };
        if Some(sec.lien as usize) != table_symboles {
            return Err("code du programme : relocations liées à une autre table de symboles".into());
        }
        let cible = &sections[sec.info as usize];
        for k in 0..sec.taille / 24 {
            let a = sec.decalage + k * 24;
            let (decalage, info, addende) = (o.u64(a)?, o.u64(a + 8)?, o.u64(a + 16)? as i64);
            let (n, type_) = ((info >> 32) as usize, info as u32);
            let Some(largeur) = largeur_relocation(machine, type_)? else {
                continue;
            };
            if decalage.checked_add(largeur).is_none_or(|f| f > cible.taille) {
                return Err("code du programme : relocation hors de sa section".into());
            }
            let p = base.wrapping_add(decalage);
            let s = adresse_symbole(n)?;
            let ou = (base_fichier + decalage) as usize;
            let champ = &mut sortie[ou..ou + largeur as usize];
            reloger(machine, type_, champ, p, s.wrapping_add(addende as u64)).map_err(|e| format!("code du programme : {e}"))?;
        }
    }

    // Point d'entrée, relatif à `InfoSocle`.
    let n = symboles
        .iter()
        .position(|sym| sym.nom == entree && sym.section != SHN_UNDEF)
        .ok_or_else(|| format!("code du programme : point d'entrée « {entree} » absent"))?;
    let adresse_entree = adresse_symbole(n)?;
    let relatif = adresse_entree.wrapping_sub(info.adresse) as i64;
    let ou = (info.decalage + INFO_SOCLE_ENTREE as u64) as usize;
    sortie[ou..ou + 8].copy_from_slice(&relatif.to_le_bytes());

    // Table des en-têtes de programme : au début du premier nouveau segment.
    let table = nouveaux[0].decalage;
    let mut en_tetes = Vec::with_capacity(nb_en_tetes * TAILLE_PHDR);
    let dernier_charge = segments.iter().rposition(|p| p.type_ == PT_LOAD).unwrap();
    for (i, seg) in segments.iter().enumerate() {
        let mut seg = *seg;
        if seg.type_ == PT_PHDR {
            seg.decalage = table;
            seg.adresse = table.wrapping_add(ecart);
            seg.physique = seg.adresse;
            seg.taille_fichier = (nb_en_tetes * TAILLE_PHDR) as u64;
            seg.taille_memoire = seg.taille_fichier;
        }
        seg.ecrire(&mut en_tetes);
        if i == dernier_charge {
            for n in &nouveaux {
                n.ecrire(&mut en_tetes);
            }
        }
    }
    sortie[table as usize..table as usize + en_tetes.len()].copy_from_slice(&en_tetes);
    sortie[32..40].copy_from_slice(&table.to_le_bytes());
    sortie[56..58].copy_from_slice(&(nb_en_tetes as u16).to_le_bytes());

    ajouter_sections(&s, &mut sortie, &droits_presents, &placees)?;
    Ok(sortie)
}

/// Adresse et position de la structure `InfoSocle` du socle.
struct PlaceInfo {
    adresse: u64,
    decalage: u64,
}
/// Taille en octets du champ que modifie la relocation `type_`, ou `None`
/// pour une relocation sans effet.
pub(super) fn largeur_relocation(machine: u16, type_: u32) -> Result<Option<u64>, String> {
    let largeur = match (machine, type_) {
        (EM_X86_64, R_X86_64_NONE) | (EM_AARCH64, R_AARCH64_NONE) => return Ok(None),
        (EM_X86_64, R_X86_64_PC32 | R_X86_64_PLT32) => 4,
        (EM_X86_64, R_X86_64_PC64) | (EM_AARCH64, R_AARCH64_PREL64) => 8,
        (
            EM_AARCH64,
            R_AARCH64_PREL32
            | R_AARCH64_ADR_PREL_LO21
            | R_AARCH64_ADR_PREL_PG_HI21
            | R_AARCH64_ADD_ABS_LO12_NC
            | R_AARCH64_LDST8_ABS_LO12_NC
            | R_AARCH64_LDST16_ABS_LO12_NC
            | R_AARCH64_LDST32_ABS_LO12_NC
            | R_AARCH64_LDST64_ABS_LO12_NC
            | R_AARCH64_LDST128_ABS_LO12_NC
            | R_AARCH64_JUMP26
            | R_AARCH64_CALL26,
        ) => 4,
        (m, autre) => {
            let processeur = if m == EM_AARCH64 { "ARM64" } else { "x86-64" };
            return Err(format!(
                "code du programme : relocation {processeur} de type {autre} non prise en charge \
                 (le code doit être indépendant de la position)"
            ));
        }
    };
    Ok(Some(largeur))
}

/// Applique la relocation `type_` au `champ` (déjà de la bonne taille),
/// situé à l'adresse `p` ; `cible` vaut symbole + addende.
pub(super) fn reloger(machine: u16, type_: u32, champ: &mut [u8], p: u64, cible: u64) -> Result<(), String> {
    let relatif = cible.wrapping_sub(p) as i64;
    let rel32 = |v: i64, quoi: &str| i32::try_from(v).map_err(|_| format!("{quoi} trop lointain"));
    if machine == EM_X86_64 {
        match type_ {
            R_X86_64_PC64 => champ.copy_from_slice(&relatif.to_le_bytes()),
            _ => champ.copy_from_slice(&rel32(relatif, "saut")?.to_le_bytes()),
        }
        return Ok(());
    }
    if type_ == R_AARCH64_PREL64 {
        champ.copy_from_slice(&relatif.to_le_bytes());
        return Ok(());
    }
    if type_ == R_AARCH64_PREL32 {
        champ.copy_from_slice(&rel32(relatif, "renvoi")?.to_le_bytes());
        return Ok(());
    }
    // Les autres modifient un champ d'une instruction (32 bits).
    let instruction = u32::from_le_bytes([champ[0], champ[1], champ[2], champ[3]]);
    let dans = |v: i64, bits: u32| v >= -(1i64 << (bits - 1)) && v < (1i64 << (bits - 1));
    // ADR / ADRP : immédiat de 21 bits coupé en deux (bits 29–30 et 5–23).
    let adr = |v: i64| (instruction & !0x60FF_FFE0) | (((v & 3) as u32) << 29) | ((((v >> 2) & 0x7FFFF) as u32) << 5);
    let nouvelle = match type_ {
        R_AARCH64_ADR_PREL_LO21 => {
            if !dans(relatif, 21) {
                return Err("donnée trop lointaine (ADR)".into());
            }
            adr(relatif)
        }
        R_AARCH64_ADR_PREL_PG_HI21 => {
            // Écart entre la page de la cible et celle de l'instruction.
            let pages = ((cible & !0xFFF) as i64).wrapping_sub((p & !0xFFF) as i64) >> 12;
            if !dans(pages, 21) {
                return Err("donnée trop lointaine (ADRP)".into());
            }
            adr(pages)
        }
        R_AARCH64_JUMP26 | R_AARCH64_CALL26 => {
            if relatif & 3 != 0 || !dans(relatif >> 2, 26) {
                return Err("saut trop lointain".into());
            }
            (instruction & !0x03FF_FFFF) | (((relatif >> 2) as u32) & 0x03FF_FFFF)
        }
        _ => {
            // Bas de l'adresse dans sa page, divisé par la taille de l'accès.
            let decalage = match type_ {
                R_AARCH64_LDST16_ABS_LO12_NC => 1,
                R_AARCH64_LDST32_ABS_LO12_NC => 2,
                R_AARCH64_LDST64_ABS_LO12_NC => 3,
                R_AARCH64_LDST128_ABS_LO12_NC => 4,
                _ => 0, // ADD, LDST8
            };
            let bas = cible & 0xFFF;
            if bas & ((1 << decalage) - 1) != 0 {
                return Err("donnée mal alignée pour son accès".into());
            }
            (instruction & !(0xFFF << 10)) | (((bas >> decalage) as u32) << 10)
        }
    };
    champ.copy_from_slice(&nouvelle.to_le_bytes());
    Ok(())
}

fn trouver_info_socle(s: &Elf, segments: &[Segment]) -> Result<PlaceInfo, String> {
    // Par la section du même nom, sinon par sa signature.
    let sections = s.sections()?;
    let mut decalage = None;
    if let Some(noms) = sections.get(s.indice_noms_sections()?) {
        for sec in &sections {
            if s.chaine(noms, sec.nom)? == SECTION_SOCLE {
                decalage = Some(sec.decalage);
            }
        }
    }
    let decalage = match decalage {
        Some(d) => d,
        None => chercher_info_socle(s.o)?,
    };
    verifier_info_socle(s.octets(decalage, std::mem::size_of::<InfoSocle>() as u64)?)?;
    let seg = segments
        .iter()
        .find(|p| p.type_ == PT_LOAD && p.decalage <= decalage && decalage + 32 <= p.decalage + p.taille_fichier)
        .ok_or("socle : structure InfoSocle hors des segments chargés")?;
    Ok(PlaceInfo { adresse: seg.adresse + (decalage - seg.decalage), decalage })
}

/// Position de la signature de [`InfoSocle`] dans le fichier.
pub(super) fn chercher_info_socle(o: &[u8]) -> Result<u64, String> {
    o.windows(MAGIQUE_SOCLE.len())
        .position(|w| w == MAGIQUE_SOCLE)
        .map(|p| p as u64)
        .ok_or_else(|| "ce fichier n'est pas un socle Fari (structure InfoSocle introuvable)".to_string())
}

/// Vérifie les octets de [`InfoSocle`] : signature, version du contrat,
/// aucun programme déjà inséré.
pub(super) fn verifier_info_socle(octets: &[u8]) -> Result<(), String> {
    if octets.len() < std::mem::size_of::<InfoSocle>() || octets[..16] != MAGIQUE_SOCLE {
        return Err("ce fichier n'est pas un socle Fari (signature absente)".into());
    }
    let version = u32::from_le_bytes(octets[16..20].try_into().unwrap());
    if version != VERSION {
        return Err(format!(
            "socle de version {version}, ce Fari attend la version {VERSION} : prenez le socle livré avec ce Fari"
        ));
    }
    let deja = i64::from_le_bytes(octets[INFO_SOCLE_ENTREE..INFO_SOCLE_ENTREE + 8].try_into().unwrap());
    if deja != 0 {
        return Err("ce socle contient déjà un programme : prenez un socle neuf".into());
    }
    Ok(())
}

pub(super) struct Symbole<'a> {
    pub(super) nom: &'a str,
    pub(super) section: u16,
    pub(super) valeur: u64,
}

pub(super) fn lire_symboles<'a>(o: &Elf<'a>, sections: &[Section], i: usize) -> Result<Vec<Symbole<'a>>, String> {
    let table = &sections[i];
    let noms = sections.get(table.lien as usize).filter(|s| s.type_ == SHT_STRTAB).ok_or("code du programme : noms des symboles absents")?;
    (0..table.taille / 24)
        .map(|k| {
            let a = table.decalage + k * 24;
            Ok(Symbole { nom: o.chaine(noms, o.u32(a)?)?, section: o.u16(a + 6)?, valeur: o.u64(a + 8)? })
        })
        .collect()
}

/// Ajoute les en-têtes des nouvelles sections (et leurs noms) à la fin du
/// fichier. Sans en-têtes de section dans le socle, rien n'est ajouté.
fn ajouter_sections(s: &Elf, sortie: &mut Vec<u8>, droits: &[Droits], placees: &[Placee]) -> Result<(), String> {
    let mut sections = s.sections()?;
    let indice_noms = s.indice_noms_sections()?;
    if sections.is_empty() || indice_noms >= sections.len() {
        return Ok(());
    }
    let noms = sections[indice_noms];
    let mut table_noms = s.octets(noms.decalage, noms.taille)?.to_vec();
    for d in droits {
        let contenu: Vec<&Placee> = placees.iter().filter(|p| p.droits == *d).collect();
        let (debut, fin) = match (contenu.first(), contenu.last()) {
            (Some(a), Some(b)) => (a, b.decalage + b.taille),
            _ => continue, // segment ne portant que la table des en-têtes
        };
        let nom = table_noms.len() as u32;
        table_noms.extend_from_slice(d.nom().as_bytes());
        table_noms.push(0);
        let sans_octets = contenu.iter().all(|p| p.sans_octets);
        let mut drapeaux = SHF_ALLOC;
        if *d == Droits::Execution {
            drapeaux |= SHF_EXECINSTR;
        }
        if *d == Droits::Ecriture {
            drapeaux |= SHF_WRITE;
        }
        sections.push(Section {
            nom,
            type_: if sans_octets { SHT_NOBITS } else { SHT_PROGBITS },
            drapeaux,
            adresse: debut.adresse,
            decalage: debut.decalage,
            taille: fin - debut.decalage,
            lien: 0,
            info: 0,
            alignement: 16,
            taille_entree: 0,
        });
    }
    if sections.len() >= SHN_LORESERVE as usize {
        return Ok(());
    }
    let position_noms = sortie.len() as u64;
    sortie.extend_from_slice(&table_noms);
    sections[indice_noms].decalage = position_noms;
    sections[indice_noms].taille = table_noms.len() as u64;
    sortie.resize(aligner(sortie.len() as u64, 8) as usize, 0);
    let position_table = sortie.len() as u64;
    for sec in &sections {
        sec.ecrire(sortie);
    }
    sortie[40..48].copy_from_slice(&position_table.to_le_bytes());
    sortie[60..62].copy_from_slice(&(sections.len() as u16).to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_ce_qui_n_est_pas_elf() {
        assert!(lier(b"pas un elf", b"", "x").unwrap_err().contains("ELF"));
    }

    #[test]
    fn alignements() {
        assert_eq!(aligner(0, 0x1000), 0);
        assert_eq!(aligner(1, 0x1000), 0x1000);
        assert_eq!(aligner(0x1000, 0x1000), 0x1000);
        assert_eq!(aligner(7, 0), 7);
    }

    /// Instruction `instruction` après la relocation `type_` (ARM64).
    fn arm(type_: u32, instruction: u32, p: u64, cible: u64) -> Result<u32, String> {
        let mut champ = instruction.to_le_bytes();
        reloger(EM_AARCH64, type_, &mut champ, p, cible)?;
        Ok(u32::from_le_bytes(champ))
    }

    #[test]
    fn relocations_arm64() {
        // adrp x0 : écart de pages +35, puis −35.
        assert_eq!(arm(R_AARCH64_ADR_PREL_PG_HI21, 0x9000_0000, 0x10_0010, 0x12_3456), Ok(0xF000_0100));
        assert_eq!(arm(R_AARCH64_ADR_PREL_PG_HI21, 0x9000_0000, 0x12_3000, 0x10_0000), Ok(0xB0FF_FEE0));
        assert!(arm(R_AARCH64_ADR_PREL_PG_HI21, 0x9000_0000, 0, 1 << 33).unwrap_err().contains("lointaine"));
        // adr x0 : +8.
        assert_eq!(arm(R_AARCH64_ADR_PREL_LO21, 0x1000_0000, 0x1000, 0x1008), Ok(0x1000_0040));
        // add x0, x0, #:lo12: ; ldr x0, [x0, #:lo12:] (alignement vérifié).
        assert_eq!(arm(R_AARCH64_ADD_ABS_LO12_NC, 0x9100_0000, 0, 0x12_3456), Ok(0x9111_5800));
        assert_eq!(arm(R_AARCH64_LDST64_ABS_LO12_NC, 0xF940_0000, 0, 0x12_3458), Ok(0xF942_2C00));
        assert!(arm(R_AARCH64_LDST64_ABS_LO12_NC, 0xF940_0000, 0, 0x12_3456).unwrap_err().contains("aligné"));
        // bl : en avant, « bl .-4 », trop loin.
        assert_eq!(arm(R_AARCH64_CALL26, 0x9400_0000, 0x1000, 0x2000), Ok(0x9400_0400));
        assert_eq!(arm(R_AARCH64_CALL26, 0x9400_0000, 0x1000, 0x0FFC), Ok(0x97FF_FFFF));
        assert_eq!(arm(R_AARCH64_JUMP26, 0x1400_0000, 0x1000, 0x1004), Ok(0x1400_0001));
        assert!(arm(R_AARCH64_CALL26, 0x9400_0000, 0, 1 << 27).unwrap_err().contains("lointain"));
        // Données relatives.
        let mut champ = [0u8; 4];
        reloger(EM_AARCH64, R_AARCH64_PREL32, &mut champ, 0x1008, 0x1000).unwrap();
        assert_eq!(i32::from_le_bytes(champ), -8);
    }

    #[test]
    fn relocations_refusees() {
        // Adresse absolue : il faudrait connaître l'adresse de chargement.
        assert!(largeur_relocation(EM_AARCH64, 257).unwrap_err().contains("ARM64 de type 257"));
        assert!(largeur_relocation(EM_X86_64, 1).unwrap_err().contains("x86-64 de type 1"));
        assert_eq!(largeur_relocation(EM_AARCH64, R_AARCH64_NONE), Ok(None));
        assert_eq!(largeur_relocation(EM_X86_64, R_X86_64_PC64), Ok(Some(8)));
    }
}
