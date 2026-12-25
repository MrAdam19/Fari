//! Éditeur de liens du niveau 4 pour Windows : un programme sans runtime
//! (fichier objet COFF de `fari_gen_cranelift::generer_autonome`) devient
//! un exécutable PE32+ x86-64 qui ne dépend que de kernel32.
//!
//! - Aucun code écrit à la main : le point d'entrée est `fari_demarrage`,
//!   produit par Cranelift, et le programme appelle les fonctions de
//!   kernel32 (`fari_gen_cranelift::KERNEL32`) par les cases de la table des
//!   importations (symboles `__imp_…`). Seules celles que le code désigne
//!   sont importées ; toute autre est refusée.
//! - Aucune adresse absolue : les relocations du fichier objet sont
//!   relatives au compteur ordinal (ou à la base de l'image), appliquées
//!   ici. La table des relocations de base ne contient qu'un bloc sans
//!   correction : elle dit à Windows que l'image peut être chargée
//!   n'importe où (aléa d'adresses), sans rien à y corriger.

use std::collections::BTreeMap;

use super::lieur::aligner;
use super::lieur_pe::{
    ecrire_u16, ecrire_u32, lire_objet, relocations, somme_de_controle, Droits, Section, MACHINE_AMD64, PE32_PLUS, REL_AMD64_ABSOLUTE,
    REL_AMD64_ADDR32NB, REL_AMD64_REL32, REL_AMD64_REL32_5, SCN_CNT_CODE, SCN_CNT_INITIALIZED_DATA, SCN_CNT_UNINITIALIZED_DATA,
    SCN_LNK_INFO, SCN_LNK_REMOVE, SCN_MEM_DISCARDABLE, SCN_MEM_EXECUTE, SCN_MEM_READ, SCN_MEM_WRITE, TAILLE_EN_TETE_COFF,
    TAILLE_SECTION,
};

/// Bibliothèque des fonctions importées.
const KERNEL32: &str = "KERNEL32.dll";

// En-têtes : ceux du socle (`fari-socle.exe`, MinGW), sauf la pile.
/// Adresse de chargement préférée ; Windows en choisit une autre au hasard.
const BASE: u64 = 0x1_4000_0000;
pub(super) const ALIGNEMENT_MEMOIRE: u64 = 0x1000;
pub(super) const ALIGNEMENT_FICHIER: u64 = 0x200;
/// Pile du fil principal, réservée (occupée au fur et à mesure) : le
/// programme tourne dessus, comme sur le fil de 256 Mo du socle.
pub(super) const PILE_RESERVEE: u64 = 256 << 20;
const PILE_ENGAGEE: u64 = 0x1000;
const TAS_RESERVE: u64 = 0x10_0000;
const TAS_ENGAGE: u64 = 0x1000;
/// EXECUTABLE_IMAGE, LINE_NUMS_STRIPPED, LOCAL_SYMS_STRIPPED,
/// LARGE_ADDRESS_AWARE, DEBUG_STRIPPED (pas RELOCS_STRIPPED : l'image peut
/// être déplacée).
const CARACTERISTIQUES: u16 = 0x22e;
/// HIGH_ENTROPY_VA, DYNAMIC_BASE (aléa d'adresses), NX_COMPAT.
pub(super) const DLL_CARACTERISTIQUES: u16 = 0x160;
/// IMAGE_SUBSYSTEM_WINDOWS_CUI : programme de console.
const SOUS_SYSTEME_CONSOLE: u16 = 3;
/// Versions minimales du système et du sous-système : 4.0 et 5.2.
const VERSION_SYSTEME: (u16, u16) = (4, 0);
const VERSION_SOUS_SYSTEME: (u16, u16) = (5, 2);
const TAILLE_OPTIONNEL: usize = 240;
/// Début de l'en-tête PE (pas de programme DOS : rien entre les deux).
const DEBUT_PE: usize = 0x40;
pub(super) const REPERTOIRE_IMPORTATIONS: usize = 1;
pub(super) const REPERTOIRE_RELOCATIONS: usize = 5;
pub(super) const REPERTOIRE_IAT: usize = 12;

/// Ce que disent les en-têtes de l'image.
pub(super) struct Image {
    /// Point d'entrée (adresse relative à l'image).
    pub(super) entree: u32,
    pub(super) sections: Vec<Section>,
    /// Répertoires de données : (adresse, taille).
    pub(super) repertoires: [(u32, u32); 16],
}

/// Taille des en-têtes d'une image de `n` sections, alignée.
pub(super) fn taille_en_tetes(n: usize) -> u64 {
    aligner((DEBUT_PE + 4 + TAILLE_EN_TETE_COFF + TAILLE_OPTIONNEL + n * TAILLE_SECTION) as u64, ALIGNEMENT_FICHIER)
}

/// En-têtes DOS, PE, COFF, optionnel (PE32+), et table des sections ; la
/// somme de contrôle (à [`champ_somme`]) reste nulle.
pub(super) fn en_tetes(image: &Image) -> Vec<u8> {
    let n = image.sections.len();
    let taille = taille_en_tetes(n) as usize;
    let mut o = vec![0u8; taille];
    o[..2].copy_from_slice(b"MZ");
    ecrire_u32(&mut o, 0x3C, DEBUT_PE as u32);
    o[DEBUT_PE..DEBUT_PE + 4].copy_from_slice(b"PE\0\0");
    let coff = DEBUT_PE + 4;
    ecrire_u16(&mut o, coff, MACHINE_AMD64);
    ecrire_u16(&mut o, coff + 2, n as u16);
    ecrire_u16(&mut o, coff + 16, TAILLE_OPTIONNEL as u16);
    ecrire_u16(&mut o, coff + 18, CARACTERISTIQUES);
    let opt = coff + TAILLE_EN_TETE_COFF;
    let somme = |drapeau: u32| -> u32 { image.sections.iter().filter(|s| s.drapeaux & drapeau != 0).map(|s| s.taille_brute).sum() };
    ecrire_u16(&mut o, opt, PE32_PLUS);
    ecrire_u32(&mut o, opt + 4, somme(SCN_CNT_CODE));
    ecrire_u32(&mut o, opt + 8, somme(SCN_CNT_INITIALIZED_DATA));
    ecrire_u32(&mut o, opt + 16, image.entree);
    let base_code = image.sections.iter().find(|s| s.drapeaux & SCN_CNT_CODE != 0).map_or(0, |s| s.adresse);
    ecrire_u32(&mut o, opt + 20, base_code);
    o[opt + 24..opt + 32].copy_from_slice(&BASE.to_le_bytes());
    ecrire_u32(&mut o, opt + 32, ALIGNEMENT_MEMOIRE as u32);
    ecrire_u32(&mut o, opt + 36, ALIGNEMENT_FICHIER as u32);
    ecrire_u16(&mut o, opt + 40, VERSION_SYSTEME.0);
    ecrire_u16(&mut o, opt + 42, VERSION_SYSTEME.1);
    ecrire_u16(&mut o, opt + 48, VERSION_SOUS_SYSTEME.0);
    ecrire_u16(&mut o, opt + 50, VERSION_SOUS_SYSTEME.1);
    let fin_image = image.sections.iter().map(Section::fin).max().unwrap_or(0);
    ecrire_u32(&mut o, opt + 56, aligner(fin_image.max(taille as u64), ALIGNEMENT_MEMOIRE) as u32);
    ecrire_u32(&mut o, opt + 60, taille as u32);
    ecrire_u16(&mut o, opt + 68, SOUS_SYSTEME_CONSOLE);
    ecrire_u16(&mut o, opt + 70, DLL_CARACTERISTIQUES);
    for (k, v) in [PILE_RESERVEE, PILE_ENGAGEE, TAS_RESERVE, TAS_ENGAGE].iter().enumerate() {
        o[opt + 72 + 8 * k..opt + 80 + 8 * k].copy_from_slice(&v.to_le_bytes());
    }
    ecrire_u32(&mut o, opt + 108, 16);
    for (i, (adresse, t)) in image.repertoires.iter().enumerate() {
        ecrire_u32(&mut o, opt + 112 + 8 * i, *adresse);
        ecrire_u32(&mut o, opt + 116 + 8 * i, *t);
    }
    let table = opt + TAILLE_OPTIONNEL;
    for (i, sec) in image.sections.iter().enumerate() {
        o[table + i * TAILLE_SECTION..table + (i + 1) * TAILLE_SECTION].copy_from_slice(&sec.octets());
    }
    o
}

/// Position de la somme de contrôle dans le fichier.
pub(super) fn champ_somme() -> usize {
    DEBUT_PE + 4 + TAILLE_EN_TETE_COFF + 64
}

/// Tables des importations, placées à l'adresse (relative à l'image) `rva` :
/// la table des adresses (IAT, remplie au chargement), les descripteurs
/// (un pour kernel32, puis un nul), la table des noms (ILT), le nom de la
/// bibliothèque, puis chaque fonction (indice 0 et nom).
pub(super) struct Importations {
    pub(super) octets: Vec<u8>,
    /// Table des adresses : (adresse, taille).
    pub(super) iat: (u32, u32),
    /// Descripteurs : (adresse, taille).
    pub(super) descripteurs: (u32, u32),
    /// Adresse de la case de chaque fonction.
    pub(super) cases: BTreeMap<String, u32>,
}

/// Tables des importations de `noms` (fonctions de kernel32), à `rva`
/// (aligné sur 8 octets).
pub(super) fn importations(rva: u32, noms: &[&str]) -> Importations {
    debug_assert_eq!(rva % 8, 0);
    let n = noms.len() as u32;
    let taille_table = (n + 1) * 8;
    let iat = 0u32;
    let descripteurs = iat + taille_table;
    let ilt = descripteurs + 2 * 20;
    let nom_dll = ilt + taille_table;
    let mut fin = nom_dll + KERNEL32.len() as u32 + 1;
    fin += fin % 2;
    let mut entrees = Vec::new();
    for nom in noms {
        entrees.push(fin);
        fin += 2 + nom.len() as u32 + 1;
        fin += fin % 2;
    }
    let mut o = vec![0u8; fin as usize];
    let mut cases = BTreeMap::new();
    for (k, (nom, entree)) in noms.iter().zip(&entrees).enumerate() {
        let k = k as u32;
        // Par nom (bit 63 nul) : l'adresse de l'indice et du nom, dans les
        // deux tables (le chargeur remplace celle de l'IAT par la fonction).
        let v = u64::from(rva + entree).to_le_bytes();
        o[(iat + 8 * k) as usize..][..8].copy_from_slice(&v);
        o[(ilt + 8 * k) as usize..][..8].copy_from_slice(&v);
        let e = *entree as usize + 2;
        o[e..e + nom.len()].copy_from_slice(nom.as_bytes());
        cases.insert(nom.to_string(), rva + iat + 8 * k);
    }
    ecrire_u32(&mut o, descripteurs as usize, rva + ilt);
    ecrire_u32(&mut o, descripteurs as usize + 12, rva + nom_dll);
    ecrire_u32(&mut o, descripteurs as usize + 16, rva + iat);
    o[nom_dll as usize..][..KERNEL32.len()].copy_from_slice(KERNEL32.as_bytes());
    Importations { octets: o, iat: (rva + iat, taille_table), descripteurs: (rva + descripteurs, 2 * 20), cases }
}

/// Bloc de relocations de base sans correction : page de `page`, deux
/// entrées de remplissage (IMAGE_REL_BASED_ABSOLUTE). Sa présence dit au
/// chargeur que l'image peut être déplacée.
pub(super) fn bloc_sans_correction(page: u32) -> [u8; 12] {
    let mut o = [0u8; 12];
    ecrire_u32(&mut o, 0, page);
    ecrire_u32(&mut o, 4, 12);
    o
}

/// Section du fichier objet placée dans l'image.
struct Placee {
    indice: usize,
    droits: Droits,
    sans_octets: bool,
    /// Adresse relative à l'image ; position dans le fichier produit.
    adresse: u64,
    position: u64,
    taille: u64,
}

/// Exécutable Windows (PE32+, x86-64) du programme sans runtime `objet`
/// (fichier objet COFF).
pub fn lier_autonome_pe(objet: &[u8]) -> Result<Vec<u8>, String> {
    let o = lire_objet(objet)?;
    let mut placees = Vec::new();
    for (i, sec) in o.sections.iter().enumerate() {
        let taille = sec.taille_brute as u64;
        if sec.drapeaux & (SCN_LNK_REMOVE | SCN_LNK_INFO | SCN_MEM_DISCARDABLE) != 0 || taille == 0 {
            continue;
        }
        let sans_octets = sec.drapeaux & SCN_CNT_UNINITIALIZED_DATA != 0;
        placees.push(Placee { indice: i, droits: Droits::de(sec.drapeaux), sans_octets, adresse: 0, position: 0, taille });
    }
    placees.sort_by_key(|p| (p.droits, p.sans_octets, p.indice));

    // Fonctions importées : celles que désigne une relocation.
    let mut importees = Vec::new();
    for p in &placees {
        for (_, n, _) in relocations(&o, &o.sections[p.indice])? {
            let Some(sym) = o.symboles.get(n as usize).and_then(Option::as_ref) else { continue };
            if sym.section != 0 {
                continue;
            }
            let Some(nom) = sym.nom.strip_prefix(fari_gen_cranelift::PREFIXE_IMPORTATION) else {
                return Err(format!("code du programme : le symbole « {} » n'est défini nulle part", sym.nom));
            };
            if !fari_gen_cranelift::KERNEL32.contains(&nom) {
                return Err(format!("code du programme : importation de « {nom} » refusée (kernel32 seulement : {})", fari_gen_cranelift::KERNEL32.join(", ")));
            }
            if !importees.contains(&nom) {
                importees.push(nom);
            }
        }
    }
    importees.sort_by_key(|n| fari_gen_cranelift::KERNEL32.iter().position(|k| k == n));

    // Disposition : `.text`, `.rdata` (constantes, importations, bloc de
    // relocations), `.data` (s'il y a des données modifiables).
    let mut genres = vec![Droits::Execution, Droits::Lecture];
    if placees.iter().any(|p| p.droits == Droits::Ecriture) {
        genres.push(Droits::Ecriture);
    }
    let tetes = taille_en_tetes(genres.len());
    let mut adresse = aligner(tetes, ALIGNEMENT_MEMOIRE);
    let mut position = tetes;
    let mut sections = Vec::new();
    let mut tables = None;
    let mut bloc = 0u64;
    for genre in &genres {
        let debut = adresse;
        let mut curseur = adresse;
        let mut fin_octets = adresse;
        for p in placees.iter_mut().filter(|p| p.droits == *genre) {
            curseur = aligner(curseur, o.sections[p.indice].alignement());
            p.adresse = curseur;
            p.position = position + (curseur - debut);
            curseur += p.taille;
            if !p.sans_octets {
                fin_octets = curseur;
            }
        }
        if *genre == Droits::Lecture {
            curseur = aligner(curseur, 8);
            let t = importations(u32::try_from(curseur).map_err(|_| "image trop grosse")?, &importees);
            curseur += t.octets.len() as u64;
            tables = Some((position + (t.iat.0 as u64 - debut), t));
            curseur = aligner(curseur, 4);
            bloc = curseur;
            curseur += 12;
            fin_octets = curseur;
        }
        let taille_brute = aligner(fin_octets - debut, ALIGNEMENT_FICHIER);
        let (nom, drapeaux) = match genre {
            Droits::Execution => (*b".text\0\0\0", SCN_CNT_CODE | SCN_MEM_EXECUTE | SCN_MEM_READ),
            Droits::Lecture => (*b".rdata\0\0", SCN_CNT_INITIALIZED_DATA | SCN_MEM_READ),
            Droits::Ecriture => (*b".data\0\0\0", SCN_CNT_INITIALIZED_DATA | SCN_MEM_READ | SCN_MEM_WRITE),
        };
        sections.push(Section {
            nom,
            taille_virtuelle: u32::try_from(curseur - debut).map_err(|_| "code du programme trop gros")?,
            adresse: u32::try_from(debut).map_err(|_| "image trop grosse")?,
            taille_brute: taille_brute as u32,
            position: if taille_brute == 0 { 0 } else { position as u32 },
            relocations: 0,
            nb_relocations: 0,
            drapeaux,
        });
        position += taille_brute;
        adresse = aligner(curseur, ALIGNEMENT_MEMOIRE);
    }
    let (position_tables, tables) = tables.expect("section .rdata");

    // Contenu.
    let mut sortie = vec![0u8; position as usize];
    for p in placees.iter().filter(|p| !p.sans_octets) {
        let sec = &o.sections[p.indice];
        sortie[p.position as usize..(p.position + p.taille) as usize].copy_from_slice(o.f.tranche(sec.position as usize, sec.taille_brute as usize)?);
    }
    sortie[position_tables as usize..position_tables as usize + tables.octets.len()].copy_from_slice(&tables.octets);
    let rdata = &sections[1];
    let position_bloc = (rdata.position as u64 + bloc - rdata.adresse as u64) as usize;
    sortie[position_bloc..position_bloc + 12].copy_from_slice(&bloc_sans_correction(sections[0].adresse));

    // Relocations, toutes relatives : rien ne reste à corriger au chargement.
    let adresse_symbole = |n: u32| -> Result<u64, String> {
        let sym = o.symboles.get(n as usize).and_then(Option::as_ref).ok_or("code du programme : symbole inconnu")?;
        match sym.section {
            0 => sym
                .nom
                .strip_prefix(fari_gen_cranelift::PREFIXE_IMPORTATION)
                .and_then(|nom| tables.cases.get(nom))
                .map(|a| *a as u64)
                .ok_or_else(|| format!("code du programme : le symbole « {} » n'est défini nulle part", sym.nom)),
            i if i > 0 => placees
                .iter()
                .find(|p| p.indice == i as usize - 1)
                .map(|p| p.adresse + sym.valeur as u64)
                .ok_or_else(|| format!("code du programme : le symbole « {} » n'est pas chargé", sym.nom)),
            _ => Err(format!("code du programme : symbole « {} » non pris en charge", sym.nom)),
        }
    };
    for p in &placees {
        for (decalage, symbole, type_) in relocations(&o, &o.sections[p.indice])? {
            if type_ == REL_AMD64_ABSOLUTE {
                continue;
            }
            if p.sans_octets || decalage as u64 + 4 > p.taille {
                return Err("code du programme : relocation hors de sa section".into());
            }
            let ou = (p.position + decalage as u64) as usize;
            let cible = adresse_symbole(symbole)?;
            let addende = i32::from_le_bytes(sortie[ou..ou + 4].try_into().unwrap()) as i64;
            let valeur = match type_ {
                REL_AMD64_ADDR32NB => cible as i64 + addende,
                REL_AMD64_REL32..=REL_AMD64_REL32_5 => {
                    let depuis = p.adresse + decalage as u64 + 4 + (type_ - REL_AMD64_REL32) as u64;
                    cible as i64 + addende - depuis as i64
                }
                autre => {
                    return Err(format!(
                        "code du programme : relocation COFF de type {autre} refusée (adresse absolue : le code doit être \
                         indépendant de la position)"
                    ))
                }
            };
            let v = i32::try_from(valeur).map_err(|_| "code du programme : saut trop lointain".to_string())?;
            sortie[ou..ou + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    // Point d'entrée, en-têtes, somme de contrôle.
    let n = o
        .symboles
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.nom == fari_gen_cranelift::DEMARRAGE && s.section > 0))
        .ok_or("code du programme : fari_demarrage absent")?;
    let entree = u32::try_from(adresse_symbole(n as u32)?).map_err(|_| "image trop grosse")?;
    let mut repertoires = [(0u32, 0u32); 16];
    repertoires[REPERTOIRE_IMPORTATIONS] = tables.descripteurs;
    repertoires[REPERTOIRE_IAT] = tables.iat;
    repertoires[REPERTOIRE_RELOCATIONS] = (bloc as u32, 12);
    let tetes = en_tetes(&Image { entree, sections, repertoires });
    sortie[..tetes.len()].copy_from_slice(&tetes);
    let somme = somme_de_controle(&sortie, champ_somme());
    ecrire_u32(&mut sortie, champ_somme(), somme);
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIB: &str = "savir fib(n: entier) rend entier:\n    si n < 2:\n        rendre n\n    ci fine\n    rendre fib(n - 1) + fib(n - 2)\nci fine\ndist(fib(27))\n";

    fn fib_pour_windows() -> Vec<u8> {
        let ir = crate::compilateur::vers_ir_autonome(FIB, "fib.fari").unwrap().unwrap().ir;
        crate::compilateur::vers_executable_autonome(&ir, "x86_64-pc-windows-gnu").unwrap()
    }

    fn u16_a(o: &[u8], a: usize) -> u16 {
        u16::from_le_bytes([o[a], o[a + 1]])
    }

    #[test]
    fn executable_windows_sans_runtime() {
        let exe = fib_pour_windows();
        let pe = u32_a(&exe, 0x3C) as usize;
        assert_eq!(&exe[..2], b"MZ");
        assert_eq!(&exe[pe..pe + 4], b"PE\0\0");
        let coff = pe + 4;
        assert_eq!(u16_a(&exe, coff), MACHINE_AMD64);
        assert_eq!(u16_a(&exe, coff + 18), CARACTERISTIQUES);
        let opt = coff + TAILLE_EN_TETE_COFF;
        assert_eq!(u16_a(&exe, opt), PE32_PLUS);
        assert_eq!(u64_a(&exe, opt as u32 + 24), BASE);
        assert_eq!(u16_a(&exe, opt + 68), SOUS_SYSTEME_CONSOLE);
        assert_eq!(u16_a(&exe, opt + 70), DLL_CARACTERISTIQUES);
        assert_eq!(u64_a(&exe, opt as u32 + 72), PILE_RESERVEE);
        assert_eq!(u32_a(&exe, champ_somme() as u32), somme_de_controle(&exe, champ_somme()));
        let repertoire = |i: usize| (u32_a(&exe, (opt + 112 + 8 * i) as u32), u32_a(&exe, (opt + 116 + 8 * i) as u32));
        // Sections : aucune à la fois modifiable et exécutable.
        let n = u16_a(&exe, coff + 2) as usize;
        let table = opt + TAILLE_OPTIONNEL;
        let mut sections = Vec::new();
        for i in 0..n {
            let s = table + i * TAILLE_SECTION;
            let (adresse, taille_brute, position, drapeaux) = (u32_a(&exe, s as u32 + 12), u32_a(&exe, s as u32 + 16), u32_a(&exe, s as u32 + 20), u32_a(&exe, s as u32 + 36));
            assert!(drapeaux & SCN_MEM_WRITE == 0 || drapeaux & SCN_MEM_EXECUTE == 0, "section {i} modifiable et exécutable");
            sections.push((adresse, taille_brute, position));
        }
        let fichier = |rva: u32| -> usize {
            let (a, _, p) = sections.iter().find(|(a, t, _)| rva >= *a && rva < a + t).expect("adresse hors des sections");
            (rva - a + p) as usize
        };
        // Importations : kernel32 seulement, exactement les fonctions du
        // soutien.
        let (descripteurs, _) = repertoire(REPERTOIRE_IMPORTATIONS);
        let d = fichier(descripteurs);
        let nom = fichier(u32_a(&exe, d as u32 + 12));
        assert_eq!(&exe[nom..nom + 13], b"KERNEL32.dll\0");
        assert!(exe[d + 20..d + 40].iter().all(|x| *x == 0), "une seule bibliothèque");
        let ilt = fichier(u32_a(&exe, d as u32));
        let mut importees = Vec::new();
        for k in 0.. {
            let e = u64_a(&exe, (ilt + 8 * k) as u32);
            if e == 0 {
                break;
            }
            let f = fichier(e as u32) + 2;
            let fin = exe[f..].iter().position(|x| *x == 0).unwrap();
            importees.push(String::from_utf8(exe[f..f + fin].to_vec()).unwrap());
        }
        // Sans texte, pas d'allocateur : ni VirtualAlloc ni VirtualFree.
        let attendues: Vec<&str> = fari_gen_cranelift::KERNEL32.iter().copied().filter(|n| !fari_gen_cranelift::KERNEL32_TEXTES.contains(n)).collect();
        assert_eq!(importees, attendues);
        assert_eq!(repertoire(REPERTOIRE_IAT).0, u32_a(&exe, d as u32 + 16));
        // Relocations de base : un bloc sans aucune correction.
        let (bloc, taille) = repertoire(REPERTOIRE_RELOCATIONS);
        assert_eq!(taille, 12);
        let b = fichier(bloc);
        assert_eq!(u32_a(&exe, b as u32 + 4), 12);
        assert_eq!(&exe[b + 8..b + 12], &[0, 0, 0, 0]);
        // Point d'entrée dans le code.
        let entree = u32_a(&exe, (opt + 16) as u32);
        let (code, taille_code, _) = sections[0];
        assert!(entree >= code && entree < code + taille_code, "point d'entrée hors de .text");
    }

    fn u32_a(o: &[u8], a: u32) -> u32 {
        u32::from_le_bytes(o[a as usize..a as usize + 4].try_into().unwrap())
    }

    fn u64_a(o: &[u8], a: u32) -> u64 {
        u64::from_le_bytes(o[a as usize..a as usize + 8].try_into().unwrap())
    }

    #[test]
    fn tables_des_importations() {
        let rva = 0x2000;
        let t = importations(rva, &["ExitProcess", "WriteFile"]);
        let o = &t.octets;
        let local = |a: u32| a - rva;
        // IAT : deux cases puis une nulle.
        assert_eq!(t.iat, (rva, 24));
        assert_eq!(t.cases["ExitProcess"], rva);
        assert_eq!(t.cases["WriteFile"], rva + 8);
        assert_eq!(u64_a(o, 16), 0);
        // Descripteur de kernel32, puis un descripteur nul.
        let d = local(t.descripteurs.0);
        assert_eq!(t.descripteurs.1, 40);
        let (ilt, nom, iat) = (u32_a(o, d), u32_a(o, d + 12), u32_a(o, d + 16));
        assert_eq!(iat, rva);
        assert_eq!(&o[local(nom) as usize..local(nom) as usize + 13], b"KERNEL32.dll\0");
        assert!(o[d as usize + 20..d as usize + 40].iter().all(|x| *x == 0));
        // Chaque case désigne, dans l'ILT comme dans l'IAT, l'indice (0) et
        // le nom de sa fonction ; l'ILT finit aussi par une case nulle.
        for (k, f) in ["ExitProcess", "WriteFile"].iter().enumerate() {
            let k = k as u32;
            let entree = u64_a(o, local(ilt) + 8 * k);
            assert_eq!(entree, u64_a(o, 8 * k));
            let e = local(entree as u32) as usize;
            assert_eq!(&o[e..e + 2], &[0, 0]);
            assert_eq!(&o[e + 2..e + 2 + f.len() + 1], format!("{f}\0").as_bytes());
            assert_eq!(e % 2, 0);
        }
        assert_eq!(u64_a(o, local(ilt) + 16), 0);
    }
}
