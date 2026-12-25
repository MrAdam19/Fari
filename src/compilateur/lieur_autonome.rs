//! Éditeur de liens du niveau 4 : un programme sans runtime (fichier objet
//! de `fari_gen_cranelift::generer_autonome`) devient un exécutable ELF
//! statique indépendant de la position (« static PIE »), pour Linux.
//!
//! - Pas d'interpréteur (`PT_INTERP`), pas de table dynamique
//!   (`PT_DYNAMIC`) : le noyau charge le fichier où il veut et saute à
//!   `_start`. Toutes les relocations du fichier objet sont relatives au
//!   compteur ordinal (les autres sont refusées) : elles sont appliquées
//!   ici, et aucune ne reste à faire au démarrage.
//! - Trois segments chargés au plus (code ; constantes ; données
//!   modifiables), et `PT_GNU_STACK` (pile non exécutable). Dans le fichier,
//!   les segments se suivent sans remplissage ; en mémoire, chacun commence
//!   sur une nouvelle zone de 64 Kio (pages de 4, 16 ou 64 Kio).
//! - Quatre morceaux de code machine, trop simples pour Cranelift (ils
//!   touchent aux registres de la pile ou font un appel système), sont
//!   écrits à la main ci-dessous, avec leur source en assembleur : `_start`,
//!   `fari_appel_systeme`, `fari_sur_pile` et `fari_restaurateur`. Leurs
//!   octets viennent de `llvm-mc --show-encoding` ; le test
//!   `amorces_desassemblees` les relit au désassemblage.
//! - Des en-têtes de section (`.text`, `.rodata`, `.data`) permettent de
//!   lire l'exécutable avec `objdump` ; ils ne servent pas à l'exécution.

use super::lieur::{
    aligner, largeur_relocation, lire_symboles, reloger, Elf, Section, Segment, EM_AARCH64, EM_X86_64, ET_DYN, ET_REL,
    PF_R, PF_W, PF_X, PT_LOAD, SHF_ALLOC, SHF_EXECINSTR, SHF_TLS, SHF_WRITE, SHN_ABS, SHN_LORESERVE, SHN_UNDEF,
    SHT_NOBITS, SHT_PROGBITS, SHT_REL, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, TAILLE_PHDR, TAILLE_SHDR,
};

const PT_GNU_STACK: u32 = 0x6474_e551;
/// Alignement des segments en mémoire : convient aux pages de 4, 16 et
/// 64 Kio (ARM64).
const ALIGNEMENT: u64 = 0x10000;

/// Morceau de code machine écrit à la main, défini sous le nom `nom`.
pub(super) struct Morceau {
    pub(super) nom: &'static str,
    pub(super) octets: &'static [u8],
}

/// Code écrit à la main pour un processeur. `_start` appelle
/// `fari_demarrage` : position de cet appel dans `_start`.
pub(super) struct Amorce {
    pub(super) morceaux: &'static [Morceau],
    appel: usize,
}

/// x86-64 (System V). Assemblé par
/// `llvm-mc -triple=x86_64-linux-gnu --show-encoding`.
pub(super) const AMORCE_X86_64: Amorce = Amorce {
    morceaux: &[
        // Point d'entrée : à l'entrée, %rsp pointe sur argc (aligné sur 16
        // octets) ; on l'aligne quand même, puis on appelle le démarrage, qui
        // ne revient pas.
        //   xorl  %ebp, %ebp              31 ed
        //   andq  $-16, %rsp              48 83 e4 f0
        //   callq fari_demarrage          e8 <rel32>
        //   ud2                           0f 0b
        Morceau { nom: "_start", octets: &[0x31, 0xed, 0x48, 0x83, 0xe4, 0xf0, 0xe8, 0, 0, 0, 0, 0x0f, 0x0b] },
        // fari_appel_systeme(n, a1, …, a6) : numéro dans %rax, arguments
        // dans %rdi, %rsi, %rdx, %r10, %r8, %r9 (le septième paramètre est
        // sur la pile, au-dessus de l'adresse de retour) ; rend %rax.
        //   movq  %rdi, %rax              48 89 f8
        //   movq  %rsi, %rdi              48 89 f7
        //   movq  %rdx, %rsi              48 89 d6
        //   movq  %rcx, %rdx              48 89 ca
        //   movq  %r8, %r10               4d 89 c2
        //   movq  %r9, %r8                4d 89 c8
        //   movq  8(%rsp), %r9            4c 8b 4c 24 08
        //   syscall                       0f 05
        //   retq                          c3
        Morceau {
            nom: "fari_appel_systeme",
            octets: &[
                0x48, 0x89, 0xf8, 0x48, 0x89, 0xf7, 0x48, 0x89, 0xd6, 0x48, 0x89, 0xca, 0x4d, 0x89, 0xc2, 0x4d, 0x89, 0xc8, 0x4c,
                0x8b, 0x4c, 0x24, 0x08, 0x0f, 0x05, 0xc3,
            ],
        },
        // fari_sur_pile(f, haut) : la pile devient celle qui finit en
        // `haut` (alignée sur 16 octets), puis appel de `f`, qui ne revient pas.
        //   movq  %rsi, %rsp              48 89 f4
        //   xorl  %ebp, %ebp              31 ed
        //   callq *%rdi                   ff d7
        //   ud2                           0f 0b
        Morceau { nom: "fari_sur_pile", octets: &[0x48, 0x89, 0xf4, 0x31, 0xed, 0xff, 0xd7, 0x0f, 0x0b] },
        // Retour d'un gestionnaire de signal : rt_sigreturn (15).
        //   movl  $15, %eax               b8 0f 00 00 00
        //   syscall                       0f 05
        Morceau { nom: "fari_restaurateur", octets: &[0xb8, 0x0f, 0x00, 0x00, 0x00, 0x0f, 0x05] },
    ],
    appel: 6,
};

/// ARM64 (AAPCS64). Assemblé par
/// `llvm-mc -triple=aarch64-linux-gnu --show-encoding`.
pub(super) const AMORCE_AARCH64: Amorce = Amorce {
    morceaux: &[
        // Point d'entrée : sp est aligné sur 16 octets ; chaîne des trames
        // terminée (x29 = x30 = 0), puis le démarrage, qui ne revient pas.
        //   mov   x29, xzr                fd 03 1f aa
        //   mov   x30, xzr                fe 03 1f aa
        //   bl    fari_demarrage          94000000 | imm26
        //   brk   #0                      00 00 20 d4
        Morceau {
            nom: "_start",
            octets: &[0xfd, 0x03, 0x1f, 0xaa, 0xfe, 0x03, 0x1f, 0xaa, 0x00, 0x00, 0x00, 0x94, 0x00, 0x00, 0x20, 0xd4],
        },
        // fari_appel_systeme(n, a1, …, a6) : numéro dans x8, arguments dans
        // x0 à x5 ; rend x0.
        //   mov   x8, x0                  e8 03 00 aa
        //   mov   x0, x1                  e0 03 01 aa
        //   mov   x1, x2                  e1 03 02 aa
        //   mov   x2, x3                  e2 03 03 aa
        //   mov   x3, x4                  e3 03 04 aa
        //   mov   x4, x5                  e4 03 05 aa
        //   mov   x5, x6                  e5 03 06 aa
        //   svc   #0                      01 00 00 d4
        //   ret                           c0 03 5f d6
        Morceau {
            nom: "fari_appel_systeme",
            octets: &[
                0xe8, 0x03, 0x00, 0xaa, 0xe0, 0x03, 0x01, 0xaa, 0xe1, 0x03, 0x02, 0xaa, 0xe2, 0x03, 0x03, 0xaa, 0xe3, 0x03, 0x04,
                0xaa, 0xe4, 0x03, 0x05, 0xaa, 0xe5, 0x03, 0x06, 0xaa, 0x01, 0x00, 0x00, 0xd4, 0xc0, 0x03, 0x5f, 0xd6,
            ],
        },
        // fari_sur_pile(f, haut) : nouvelle pile, chaîne des trames
        // terminée, appel de `f`, qui ne revient pas.
        //   mov   sp, x1                  3f 00 00 91
        //   mov   x29, xzr                fd 03 1f aa
        //   mov   x30, xzr                fe 03 1f aa
        //   blr   x0                      00 00 3f d6
        //   brk   #0                      00 00 20 d4
        Morceau {
            nom: "fari_sur_pile",
            octets: &[0x3f, 0x00, 0x00, 0x91, 0xfd, 0x03, 0x1f, 0xaa, 0xfe, 0x03, 0x1f, 0xaa, 0x00, 0x00, 0x3f, 0xd6, 0x00, 0x00, 0x20, 0xd4],
        },
        // Retour d'un gestionnaire de signal : rt_sigreturn (139).
        //   mov   x8, #139                68 11 80 d2
        //   svc   #0                      01 00 00 d4
        Morceau { nom: "fari_restaurateur", octets: &[0x68, 0x11, 0x80, 0xd2, 0x01, 0x00, 0x00, 0xd4] },
    ],
    appel: 8,
};

pub(super) fn amorce(machine: u16) -> Option<&'static Amorce> {
    match machine {
        EM_X86_64 => Some(&AMORCE_X86_64),
        EM_AARCH64 => Some(&AMORCE_AARCH64),
        _ => None,
    }
}

/// Genre d'un segment, dans l'ordre du fichier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Genre {
    Code,
    Constantes,
    Donnees,
}

impl Genre {
    fn drapeaux(self) -> u32 {
        match self {
            Genre::Code => PF_R | PF_X,
            Genre::Constantes => PF_R,
            Genre::Donnees => PF_R | PF_W,
        }
    }

    fn nom(self) -> &'static str {
        match self {
            Genre::Code => ".text",
            Genre::Constantes => ".rodata",
            Genre::Donnees => ".data",
        }
    }
}

/// Section du fichier objet placée dans l'exécutable.
struct Placee {
    indice: usize,
    genre: Genre,
    sans_octets: bool,
    adresse: u64,
    decalage: u64,
    taille: u64,
}

/// Exécutable Linux du programme sans runtime `objet`.
pub fn lier_autonome(objet: &[u8]) -> Result<Vec<u8>, String> {
    let o = Elf::nouveau(objet, "code du programme")?;
    if o.type_()? != ET_REL {
        return Err("code du programme : fichier objet relogeable attendu".into());
    }
    let machine = o.machine()?;
    let amorce = amorce(machine).ok_or_else(|| format!("processeur n° {machine} non pris en charge (x86-64 et ARM64 seulement)"))?;
    let sections = o.sections()?;
    let mut placees = Vec::new();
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
        let genre = if sec.drapeaux & SHF_EXECINSTR != 0 {
            Genre::Code
        } else if sec.drapeaux & SHF_WRITE != 0 {
            Genre::Donnees
        } else {
            Genre::Constantes
        };
        placees.push(Placee { indice: i, genre, sans_octets: sec.type_ == SHT_NOBITS, adresse: 0, decalage: 0, taille: sec.taille });
    }
    placees.sort_by_key(|p| (p.genre, p.sans_octets, p.indice));
    let mut genres: Vec<Genre> = placees.iter().map(|p| p.genre).collect();
    genres.dedup();
    if genres.first() != Some(&Genre::Code) {
        genres.insert(0, Genre::Code);
    }
    let nb_en_tetes = genres.len() + 1;

    // Disposition. Le code commence par l'en-tête ELF, les en-têtes de
    // programme, puis le code écrit à la main.
    let mut pos = (64 + nb_en_tetes * TAILLE_PHDR) as u64;
    pos = aligner(pos, 16);
    let mut morceaux = Vec::new();
    for m in amorce.morceaux {
        morceaux.push((m.nom, pos));
        pos += m.octets.len() as u64;
    }
    let mut segments: Vec<Segment> = Vec::new();
    let mut fin_memoire = 0u64;
    for genre in &genres {
        let mut ecart = None;
        let mut debut = (0, 0);
        let mut fin_fichier = pos;
        let mut fin = 0;
        if *genre == Genre::Code {
            ecart = Some(0);
            debut = (0, 0);
        }
        for p in placees.iter_mut().filter(|p| p.genre == *genre) {
            let alignement = sections[p.indice].alignement.max(1);
            if !p.sans_octets {
                pos = aligner(pos, alignement);
            }
            let e = *ecart.get_or_insert_with(|| {
                // En mémoire : une nouvelle zone de 64 Kio, à la même place
                // dans la zone que dans le fichier.
                let adresse = aligner(fin_memoire, ALIGNEMENT) + pos % ALIGNEMENT;
                debut = (pos, adresse);
                adresse - pos
            });
            if p.sans_octets {
                fin = aligner(fin.max(pos + e), alignement);
                p.adresse = fin;
                p.decalage = 0;
                fin += p.taille;
            } else {
                p.decalage = pos;
                p.adresse = pos + e;
                pos += p.taille;
                fin_fichier = pos;
                fin = fin.max(pos + e);
            }
        }
        let fin = fin.max(fin_fichier + ecart.unwrap_or(0));
        segments.push(Segment {
            type_: PT_LOAD,
            drapeaux: genre.drapeaux(),
            decalage: debut.0,
            adresse: debut.1,
            physique: debut.1,
            taille_fichier: fin_fichier - debut.0,
            taille_memoire: fin - debut.1,
            alignement: ALIGNEMENT,
        });
        fin_memoire = fin;
    }
    segments.push(Segment {
        type_: PT_GNU_STACK,
        drapeaux: PF_R | PF_W,
        decalage: 0,
        adresse: 0,
        physique: 0,
        taille_fichier: 0,
        taille_memoire: 0,
        alignement: 16,
    });

    // Contenu.
    let mut sortie = vec![0u8; pos as usize];
    for (m, (_, ou)) in amorce.morceaux.iter().zip(&morceaux) {
        sortie[*ou as usize..*ou as usize + m.octets.len()].copy_from_slice(m.octets);
    }
    for p in placees.iter().filter(|p| !p.sans_octets) {
        let sec = &sections[p.indice];
        sortie[p.decalage as usize..(p.decalage + p.taille) as usize].copy_from_slice(o.octets(sec.decalage, sec.taille)?);
    }

    // Symboles : ceux du fichier objet, et le code écrit à la main.
    let adresse_section = |i: usize| placees.iter().find(|p| p.indice == i).map(|p| (p.adresse, p.decalage));
    let table_symboles = sections.iter().position(|s| s.type_ == SHT_SYMTAB);
    let symboles = match table_symboles {
        Some(i) => lire_symboles(&o, &sections, i)?,
        None => Vec::new(),
    };
    let morceau = |nom: &str| morceaux.iter().find(|(n, _)| *n == nom).map(|(_, a)| *a);
    let adresse_symbole = |n: usize| -> Result<u64, String> {
        let sym = symboles.get(n).ok_or("code du programme : symbole inconnu")?;
        match sym.section {
            SHN_UNDEF => morceau(sym.nom).ok_or_else(|| format!("code du programme : le symbole « {} » n'est défini nulle part", sym.nom)),
            SHN_ABS => Ok(sym.valeur),
            i if i < SHN_LORESERVE => adresse_section(i as usize)
                .map(|(a, _)| a.wrapping_add(sym.valeur))
                .ok_or_else(|| format!("code du programme : le symbole « {} » n'est pas chargé", sym.nom)),
            _ => Err(format!("code du programme : symbole « {} » non pris en charge", sym.nom)),
        }
    };

    // Relocations : toutes relatives au compteur ordinal (`largeur_relocation`
    // refuse les autres), donc rien ne reste à faire au démarrage.
    for sec in &sections {
        if sec.type_ == SHT_REL {
            return Err("code du programme : relocations sans addende non prises en charge".into());
        }
        if sec.type_ != SHT_RELA {
            continue;
        }
        let Some((base, base_fichier)) = adresse_section(sec.info as usize) else {
            continue;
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
            reloger(machine, type_, &mut sortie[ou..ou + largeur as usize], p, s.wrapping_add(addende as u64))
                .map_err(|e| format!("code du programme : {e}"))?;
        }
    }

    // L'appel de `_start` à `fari_demarrage`.
    let demarrage = symboles
        .iter()
        .position(|s| s.nom == fari_gen_cranelift::DEMARRAGE && s.section != SHN_UNDEF)
        .ok_or("code du programme : fari_demarrage absent")?;
    let demarrage = adresse_symbole(demarrage)?;
    let entree = morceau("_start").expect("_start");
    let p = entree + amorce.appel as u64;
    let ou = p as usize;
    if machine == EM_X86_64 {
        // rel32 après l'opcode, relatif à la fin de l'instruction.
        reloger(machine, super::lieur::R_X86_64_PLT32, &mut sortie[ou + 1..ou + 5], p + 1, demarrage.wrapping_sub(4))?;
    } else {
        reloger(machine, super::lieur::R_AARCH64_CALL26, &mut sortie[ou..ou + 4], p, demarrage)?;
    }

    // En-tête ELF et en-têtes de programme.
    let mut en_tete = Vec::with_capacity(64);
    en_tete.extend_from_slice(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0");
    en_tete.extend_from_slice(&ET_DYN.to_le_bytes());
    en_tete.extend_from_slice(&machine.to_le_bytes());
    en_tete.extend_from_slice(&1u32.to_le_bytes());
    en_tete.extend_from_slice(&entree.to_le_bytes());
    en_tete.extend_from_slice(&64u64.to_le_bytes());
    en_tete.extend_from_slice(&0u64.to_le_bytes()); // e_shoff, plus bas
    en_tete.extend_from_slice(&0u32.to_le_bytes());
    en_tete.extend_from_slice(&64u16.to_le_bytes());
    en_tete.extend_from_slice(&(TAILLE_PHDR as u16).to_le_bytes());
    en_tete.extend_from_slice(&(nb_en_tetes as u16).to_le_bytes());
    en_tete.extend_from_slice(&(TAILLE_SHDR as u16).to_le_bytes());
    en_tete.extend_from_slice(&[0; 4]); // e_shnum, e_shstrndx, plus bas
    sortie[..64].copy_from_slice(&en_tete);
    let mut tetes = Vec::new();
    for s in &segments {
        s.ecrire(&mut tetes);
    }
    sortie[64..64 + tetes.len()].copy_from_slice(&tetes);

    sections_pour_objdump(&mut sortie, &genres, &segments, morceaux[0].1);
    Ok(sortie)
}

/// En-têtes de section (une par segment chargé, à partir de `debut_code`
/// pour le code ; `.bss` pour la fin d'un segment sans octets dans le
/// fichier), et leurs noms, à la fin du fichier.
fn sections_pour_objdump(sortie: &mut Vec<u8>, genres: &[Genre], segments: &[Segment], debut_code: u64) {
    let vide = Section { nom: 0, type_: 0, drapeaux: 0, adresse: 0, decalage: 0, taille: 0, lien: 0, info: 0, alignement: 0, taille_entree: 0 };
    let mut noms = vec![0u8];
    let mut sections = vec![vide];
    let mut ajouter = |nom: &str, section: Section| {
        sections.push(Section { nom: noms.len() as u32, ..section });
        noms.extend_from_slice(nom.as_bytes());
        noms.push(0);
    };
    for (g, seg) in genres.iter().zip(segments) {
        let debut = if *g == Genre::Code { debut_code } else { seg.decalage };
        let mut drapeaux = SHF_ALLOC;
        if *g == Genre::Code {
            drapeaux |= SHF_EXECINSTR;
        }
        if *g == Genre::Donnees {
            drapeaux |= SHF_WRITE;
        }
        let ecart = seg.adresse - seg.decalage;
        let fin_fichier = seg.decalage + seg.taille_fichier;
        if fin_fichier > debut {
            ajouter(g.nom(), Section {
                type_: SHT_PROGBITS,
                drapeaux,
                adresse: debut + ecart,
                decalage: debut,
                taille: fin_fichier - debut,
                alignement: 16,
                ..vide
            });
        }
        if seg.taille_memoire > seg.taille_fichier {
            ajouter(".bss", Section {
                type_: SHT_NOBITS,
                drapeaux,
                adresse: seg.adresse + seg.taille_fichier,
                decalage: fin_fichier,
                taille: seg.taille_memoire - seg.taille_fichier,
                alignement: 16,
                ..vide
            });
        }
    }
    let position = sortie.len() as u64;
    ajouter(".shstrtab", Section { type_: SHT_STRTAB, decalage: position, alignement: 1, ..vide });
    let n = sections.len();
    sections[n - 1].taille = noms.len() as u64;
    sortie.extend_from_slice(&noms);
    sortie.resize(aligner(sortie.len() as u64, 8) as usize, 0);
    let table = sortie.len() as u64;
    for s in &sections {
        s.ecrire(sortie);
    }
    sortie[40..48].copy_from_slice(&table.to_le_bytes());
    sortie[60..62].copy_from_slice(&(n as u16).to_le_bytes());
    sortie[62..64].copy_from_slice(&((n - 1) as u16).to_le_bytes());
}
