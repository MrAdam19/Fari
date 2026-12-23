//! Tests de l'éditeur de liens Mach-O, sur un socle fabriqué ici (le vrai
//! se construit sur un Mac ; la CI y lance les programmes produits).

use super::*;

const LC_MAIN: u32 = 0x8000_0028;

/// Programme d'essai : appel de fonction (`BL` / `call`), textes (`ADRP` +
/// `ADD` / `lea`).
const PROGRAMME: &str = "savir carre(x):\n    rendre x * x\nci fine\ndist carre(7)\ndist \"fin\"\n";

fn objet(arm64: bool) -> Vec<u8> {
    let ir = crate::compilateur::vers_ir(PROGRAMME, "essai.fari").unwrap().ir;
    let triple = if arm64 { "aarch64-apple-darwin" } else { "x86_64-apple-darwin" };
    fari_gen_cranelift::generer(&ir, triple).unwrap()
}

/// Options du socle d'essai.
#[derive(Clone, Copy)]
struct Options {
    arm64: bool,
    fixups: bool,
    signature: bool,
    /// Position de la section `__text` (place pour les commandes).
    debut_code: u32,
}

const OPTIONS: Options = Options { arm64: true, fixups: true, signature: true, debut_code: 0x800 };

fn commande_segment(nom: &str, adresse: u64, taille: u64, position: u64, taille_fichier: u64, protection: u32, sections: &[(&str, u64, u64, u32, u32)]) -> Vec<u8> {
    let mut c = vec![0u8; TAILLE_SEGMENT + sections.len() * TAILLE_SECTION];
    ecrire_u32(&mut c, 0, LC_SEGMENT_64);
    let longueur = c.len() as u32;
    ecrire_u32(&mut c, 4, longueur);
    c[8..24].copy_from_slice(&octets16(nom));
    ecrire_u64(&mut c, 24, adresse);
    ecrire_u64(&mut c, 32, taille);
    ecrire_u64(&mut c, 40, position);
    ecrire_u64(&mut c, 48, taille_fichier);
    ecrire_u32(&mut c, 56, protection);
    ecrire_u32(&mut c, 60, protection);
    ecrire_u32(&mut c, 64, sections.len() as u32);
    for (k, (sect, adr, t, pos, drapeaux)) in sections.iter().enumerate() {
        let a = TAILLE_SEGMENT + k * TAILLE_SECTION;
        c[a..a + 16].copy_from_slice(&octets16(sect));
        c[a + 16..a + 32].copy_from_slice(&octets16(nom));
        ecrire_u64(&mut c, a + 32, *adr);
        ecrire_u64(&mut c, a + 40, *t);
        ecrire_u32(&mut c, a + 48, *pos);
        ecrire_u32(&mut c, a + 64, *drapeaux);
    }
    c
}

fn commande_donnees(type_: u32, position: u64, taille: u64) -> Vec<u8> {
    let mut c = vec![0u8; 16];
    ecrire_u32(&mut c, 0, type_);
    ecrire_u32(&mut c, 4, 16);
    ecrire_u32(&mut c, 8, position as u32);
    ecrire_u32(&mut c, 12, taille as u32);
    c
}

/// « Chained fixups » d'essai : en-tête, table de 4 segments (celui de
/// `__DATA` a une description), imports vides, noms.
fn chained_fixups() -> Vec<u8> {
    let mut cf = vec![0u8; 88];
    ecrire_u32(&mut cf, 4, 32); // starts_offset
    ecrire_u32(&mut cf, 8, 80); // imports_offset
    ecrire_u32(&mut cf, 12, 80); // symbols_offset
    ecrire_u32(&mut cf, 20, 1); // imports_format
    ecrire_u32(&mut cf, 32, 4); // seg_count
    ecrire_u32(&mut cf, 32 + 4 + 4 * 2, 24); // __DATA → starts_in_segment
    // dyld_chained_starts_in_segment (reconnaissable).
    cf[56..80].copy_from_slice(&[24, 0, 0, 0, 0, 0x40, 6, 0, 0xAA, 0xBB, 0xCC, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0xFF, 0xFF]);
    cf[80..88].copy_from_slice(b"\0_sym\0\0\0");
    cf
}

/// Socle Mach-O minimal : __PAGEZERO, __TEXT, __DATA (avec `InfoSocle`),
/// __LINKEDIT (fixups, symboles, noms, signature).
fn socle(opt: Options) -> Vec<u8> {
    let page: u64 = if opt.arm64 { 0x4000 } else { 0x1000 };
    let base = 0x1_0000_0000u64;
    let mut linkedit = Vec::new();
    let le = 2 * page;
    let cf = chained_fixups();
    let position_cf = le + linkedit.len() as u64;
    if opt.fixups {
        linkedit.extend_from_slice(&cf);
    }
    let position_symboles = le + linkedit.len() as u64;
    let mut nlist = vec![0u8; 16];
    ecrire_u32(&mut nlist, 0, 1);
    nlist[4] = 0x0F;
    nlist[5] = 1;
    ecrire_u64(&mut nlist, 8, base + opt.debut_code as u64);
    linkedit.extend_from_slice(&nlist);
    let position_noms = le + linkedit.len() as u64;
    linkedit.extend_from_slice(b"\0_main\0\0");
    let position_signature = le + linkedit.len() as u64;
    if opt.signature {
        linkedit.extend_from_slice(&[0xFA, 0xDE, 0x0C, 0xC0]);
        linkedit.resize(linkedit.len() + 60, 0x55);
    }
    let mut commandes = Vec::new();
    commandes.push(commande_segment("__PAGEZERO", 0, base, 0, 0, 0, &[]));
    let cpu_code = if opt.arm64 { 0xD65F_03C0u32 } else { 0xC3 }; // ret
    commandes.push(commande_segment("__TEXT", base, page, 0, page, 5, &[("__text", base + opt.debut_code as u64, 4, opt.debut_code, S_ATTR_PURE_INSTRUCTIONS)]));
    commandes.push(commande_segment("__DATA", base + page, page, page, page, 3, &[("__fari_socle", base + page, 32, page as u32, 0)]));
    commandes.push(commande_segment("__LINKEDIT", base + 2 * page, page, le, linkedit.len() as u64, 1, &[]));
    if opt.fixups {
        commandes.push(commande_donnees(LC_DYLD_CHAINED_FIXUPS, position_cf, cf.len() as u64));
    }
    let mut symtab = vec![0u8; 24];
    ecrire_u32(&mut symtab, 0, LC_SYMTAB);
    ecrire_u32(&mut symtab, 4, 24);
    ecrire_u32(&mut symtab, 8, position_symboles as u32);
    ecrire_u32(&mut symtab, 12, 1);
    ecrire_u32(&mut symtab, 16, position_noms as u32);
    ecrire_u32(&mut symtab, 20, 8);
    commandes.push(symtab);
    let mut u = vec![0u8; 24];
    ecrire_u32(&mut u, 0, LC_UUID);
    ecrire_u32(&mut u, 4, 24);
    u[8..24].copy_from_slice(&[7; 16]);
    commandes.push(u);
    let mut main = vec![0u8; 24];
    ecrire_u32(&mut main, 0, LC_MAIN);
    ecrire_u32(&mut main, 4, 24);
    ecrire_u64(&mut main, 8, opt.debut_code as u64);
    commandes.push(main);
    if opt.signature {
        commandes.push(commande_donnees(LC_CODE_SIGNATURE, position_signature, 64));
    }
    let mut o = vec![0u8; (le as usize) + linkedit.len()];
    ecrire_u32(&mut o, 0, MH_MAGIC_64);
    ecrire_u32(&mut o, 4, if opt.arm64 { CPU_TYPE_ARM64 } else { CPU_TYPE_X86_64 });
    ecrire_u32(&mut o, 12, MH_EXECUTE);
    ecrire_u32(&mut o, 16, commandes.len() as u32);
    let toutes: Vec<u8> = commandes.concat();
    ecrire_u32(&mut o, 20, toutes.len() as u32);
    ecrire_u32(&mut o, 24, 0x0020_0085); // MH_PIE | MH_TWOLEVEL | MH_DYLDLINK | MH_NOUNDEFS
    let fin = (TAILLE_EN_TETE + toutes.len()).min(opt.debut_code as usize);
    o[TAILLE_EN_TETE..fin].copy_from_slice(&toutes[..fin - TAILLE_EN_TETE]);
    o[opt.debut_code as usize..opt.debut_code as usize + 4].copy_from_slice(&cpu_code.to_le_bytes());
    let info = page as usize;
    o[info..info + 16].copy_from_slice(&fari_abi::MAGIQUE_SOCLE);
    o[info + 16..info + 20].copy_from_slice(&fari_abi::VERSION.to_le_bytes());
    o[le as usize..].copy_from_slice(&linkedit);
    o
}

/// Exécutable lu : commandes (type, position) et segments.
struct Lu {
    commandes: Vec<(u32, usize)>,
    segments: Vec<Segment>,
}

fn lire(o: &[u8]) -> Lu {
    let f = Octets { o, quoi: "sortie" };
    let mut commandes = Vec::new();
    let mut segments = Vec::new();
    let mut a = TAILLE_EN_TETE;
    for _ in 0..f.u32(16).unwrap() {
        let type_ = f.u32(a).unwrap();
        if type_ == LC_SEGMENT_64 {
            segments.push(Segment::lire(&f, a).unwrap());
        }
        commandes.push((type_, a));
        a += f.u32(a + 4).unwrap() as usize;
    }
    assert_eq!(a, TAILLE_EN_TETE + f.u32(20).unwrap() as usize);
    Lu { commandes, segments }
}

impl Lu {
    fn commande(&self, type_: u32) -> Option<usize> {
        self.commandes.iter().find(|c| c.0 == type_).map(|c| c.1)
    }
}

/// Adresse (dans l'exécutable) de la section `i` du fichier objet : les
/// sections de chaque droit sont placées dans l'ordre, alignées.
fn adresse_section(sortie: &Lu, objet: &Objet, i: usize) -> u64 {
    let droits = Droits::de(&objet.sections[i]).unwrap().unwrap();
    let segment = sortie.segments.iter().find(|g| g.nom == droits.segment()).unwrap();
    let mut curseur = segment.adresse;
    for (k, autre) in objet.sections.iter().enumerate() {
        if Droits::de(autre).unwrap() != Some(droits) {
            continue;
        }
        curseur = aligner(curseur, 1 << autre.alignement);
        if k == i {
            return curseur;
        }
        curseur += autre.taille;
    }
    unreachable!()
}

/// Adresse (dans l'exécutable) du symbole `n` du fichier objet.
fn adresse_dans(sortie: &Lu, objet: &Objet, n: usize) -> u64 {
    let sym = &objet.symboles[n];
    let i = sym.section as usize - 1;
    adresse_section(sortie, objet, i) + sym.valeur - objet.sections[i].adresse
}

fn position_de(lu: &Lu, adresse: u64) -> usize {
    let g = lu.segments.iter().find(|g| g.adresse <= adresse && adresse < g.adresse + g.taille_fichier).unwrap();
    (g.position + adresse - g.adresse) as usize
}

/// Vérifie la signature : forme, limite, empreinte de chaque page.
fn verifier_signature(o: &[u8], lu: &Lu) {
    let c = lu.commande(LC_CODE_SIGNATURE).expect("LC_CODE_SIGNATURE");
    assert_eq!(lu.commandes.last().unwrap().0, LC_CODE_SIGNATURE, "signature en dernier");
    let (position, taille) = (lire_u32(o, c + 8) as usize, lire_u32(o, c + 12) as usize);
    assert_eq!(position % 16, 0);
    assert_eq!(position + taille, o.len(), "la signature termine le fichier");
    let be = |a: usize| u32::from_be_bytes(o[a..a + 4].try_into().unwrap());
    assert_eq!(be(position), CSMAGIC_EMBEDDED_SIGNATURE);
    assert_eq!(be(position + 4) as usize, taille);
    assert_eq!(be(position + 8), 1);
    let cd = position + be(position + 16) as usize;
    assert_eq!(be(cd), CSMAGIC_CODEDIRECTORY);
    assert_eq!(be(cd + 8), VERSION_CODEDIRECTORY);
    assert_eq!(be(cd + 12), CS_ADHOC | CS_LINKER_SIGNED);
    let pages = be(cd + 28) as usize;
    assert_eq!(be(cd + 32) as usize, position, "fin du code signé");
    assert_eq!(pages, position.div_ceil(4096));
    assert_eq!(o[cd + 36..cd + 40], [32, 2, 0, 12]);
    let ident = cd + be(cd + 20) as usize;
    assert_eq!(&o[ident..ident + IDENTIFIANT.len() + 1], format!("{IDENTIFIANT}\0").as_bytes());
    let empreintes = cd + be(cd + 16) as usize;
    for k in 0..pages {
        let page = &o[k * 4096..((k + 1) * 4096).min(position)];
        assert_eq!(&o[empreintes + 32 * k..empreintes + 32 * (k + 1)], Sha256::digest(page).as_slice(), "page {k}");
    }
    // Segment exécutable principal : __TEXT.
    let texte = lu.segments.iter().find(|g| g.nom == "__TEXT").unwrap();
    assert_eq!(u64::from_be_bytes(o[cd + 64..cd + 72].try_into().unwrap()), texte.position);
    assert_eq!(u64::from_be_bytes(o[cd + 72..cd + 80].try_into().unwrap()), texte.taille_fichier);
}

/// Vérifie chaque relocation du fichier objet dans l'exécutable.
fn verifier_relocations(o: &[u8], lu: &Lu, objet_octets: &[u8]) {
    let objet = lire_objet(objet_octets).unwrap();
    let arm64 = objet.processeur == CPU_TYPE_ARM64;
    let mut vues = 0;
    for (i, sec) in objet.sections.iter().enumerate() {
        for k in 0..sec.nb_relocations as usize {
            let a = sec.relocations as usize + 8 * k;
            let (decalage, info) = (lire_u32(objet_octets, a) as u64, lire_u32(objet_octets, a + 4));
            let (numero, type_) = ((info & 0xFF_FFFF) as usize, info >> 28);
            let ici = adresse_section(lu, &objet, i) + decalage;
            let cible = adresse_dans(lu, &objet, numero);
            let ins = lire_u32(o, position_de(lu, ici));
            if arm64 {
                match type_ {
                    ARM64_RELOC_BRANCH26 => {
                        let imm = ((ins & 0x03FF_FFFF) << 6) as i32 >> 6;
                        assert_eq!(ici.wrapping_add((imm as i64 * 4) as u64), cible, "BL");
                    }
                    ARM64_RELOC_PAGE21 => {
                        let imm = ((((ins >> 5) & 0x7FFFF) << 2 | ((ins >> 29) & 3)) << 11) as i32 >> 11;
                        assert_eq!((ici & !0xFFF).wrapping_add((imm as i64 * 4096) as u64), cible & !0xFFF, "ADRP");
                    }
                    ARM64_RELOC_PAGEOFF12 => assert_eq!((ins >> 10) & 0xFFF, (cible & 0xFFF) as u32, "ADD"),
                    autre => panic!("relocation {autre}"),
                }
            } else {
                assert!(matches!(type_, X86_64_RELOC_SIGNED | X86_64_RELOC_BRANCH), "{type_}");
                assert_eq!((ici + 4).wrapping_add(ins as i32 as i64 as u64), cible, "rel32");
            }
            vues += 1;
        }
    }
    assert!(vues >= 3, "relocations vérifiées : {vues}");
}

fn verifier_tout(opt: Options) {
    let s = socle(opt);
    let objet_octets = objet(opt.arm64);
    let o = lier(&s, &objet_octets, "fari_entree").unwrap();
    let lu = lire(&o);
    let page = if opt.arm64 { 0x4000 } else { 0x1000 };
    let noms: Vec<&str> = lu.segments.iter().map(|g| g.nom.as_str()).collect();
    assert_eq!(noms, ["__PAGEZERO", "__TEXT", "__DATA", "__FARI_TX", "__FARI_RO", "__LINKEDIT"]);
    for paire in lu.segments.windows(2) {
        assert!(paire[0].adresse + paire[0].taille <= paire[1].adresse, "{} / {}", paire[0].nom, paire[1].nom);
    }
    for g in &lu.segments[3..] {
        assert_eq!(g.adresse % page, 0, "{}", g.nom);
        assert_eq!(g.position % page, 0, "{}", g.nom);
        assert_eq!(g.taille % page, 0, "{}", g.nom);
    }
    let tx = &lu.segments[3];
    assert_eq!(tx.adresse, 0x1_0000_0000 + 2 * page, "à la place de l'ancien __LINKEDIT");
    assert_eq!(tx.sections[0].nom, "__fari_text");
    let le = lu.segments.last().unwrap();
    assert_eq!(le.position + le.taille_fichier, o.len() as u64);
    // Le début du socle (en-tête mis à part) est intact.
    let fin_commandes = TAILLE_EN_TETE + lire_u32(&o, 20) as usize;
    assert!(fin_commandes <= opt.debut_code as usize);
    assert_eq!(o[opt.debut_code as usize..page as usize], s[opt.debut_code as usize..page as usize]);

    // Symboles et noms : déplacés, intacts.
    let symtab = lu.commande(LC_SYMTAB).unwrap();
    let (symboles, noms) = (lire_u32(&o, symtab + 8) as usize, lire_u32(&o, symtab + 16) as usize);
    assert!(symboles as u64 >= le.position);
    assert_eq!(o[symboles + 8..symboles + 16], (0x1_0000_0000u64 + opt.debut_code as u64).to_le_bytes());
    assert_eq!(&o[noms..noms + 8], b"\0_main\0\0");

    // Chained fixups : 3 + 2 nouveaux + __LINKEDIT, description de __DATA
    // et noms décalés ensemble.
    if opt.fixups {
        let c = lu.commande(LC_DYLD_CHAINED_FIXUPS).unwrap();
        let (p, t) = (lire_u32(&o, c + 8) as usize, lire_u32(&o, c + 12) as usize);
        assert_eq!(p as u64, le.position);
        let cf = &o[p..p + t];
        let debuts = lire_u32(cf, 4) as usize;
        assert_eq!(lire_u32(cf, debuts), 6);
        let entrees: Vec<u32> = (0..6).map(|i| lire_u32(cf, debuts + 4 + 4 * i)).collect();
        assert_eq!(entrees[..2], [0, 0]);
        assert_eq!(entrees[3..], [0, 0, 0]);
        let d = debuts + entrees[2] as usize;
        assert_eq!(cf[d..d + 24], chained_fixups()[56..80]);
        let imports = lire_u32(cf, 8) as usize;
        assert_eq!(&cf[imports..imports + 8], b"\0_sym\0\0\0");
        assert_eq!(lire_u32(cf, 12) as usize, imports);
        assert_eq!(symboles, p + t, "les symboles suivent les fixups agrandis");
    }

    // Point d'entrée.
    let objet = lire_objet(&objet_octets).unwrap();
    let entree = objet.symboles.iter().position(|s| s.nom == "_fari_entree").unwrap();
    let info = page as usize; // début de __DATA
    let relatif = i64::from_le_bytes(o[info + INFO_SOCLE_ENTREE..info + INFO_SOCLE_ENTREE + 8].try_into().unwrap());
    assert_eq!((0x1_0000_0000 + page) as i64 + relatif, adresse_dans(&lu, &objet, entree) as i64);

    // Identifiant changé.
    let u = lu.commande(LC_UUID).unwrap();
    assert_ne!(o[u + 8..u + 24], [7; 16]);
    assert_eq!(o[u + 14] >> 4, 3);

    verifier_relocations(&o, &lu, &objet_octets);
    verifier_signature(&o, &lu);
    // Même entrée, même sortie.
    assert_eq!(lier(&s, &objet_octets, "fari_entree").unwrap(), o);
}

#[test]
fn arm64_avec_fixups_et_signature() {
    verifier_tout(OPTIONS);
}

#[test]
fn arm64_sans_fixups_ni_signature() {
    verifier_tout(Options { fixups: false, signature: false, ..OPTIONS });
}

#[test]
fn x86_64() {
    verifier_tout(Options { arm64: false, ..OPTIONS });
    verifier_tout(Options { arm64: false, fixups: false, signature: false, ..OPTIONS });
}

#[test]
fn socle_universel() {
    let mut tranches = Vec::new();
    for arm64 in [false, true] {
        tranches.push(socle(Options { arm64, ..OPTIONS }));
    }
    let mut fat = Vec::new();
    fat.extend_from_slice(&FAT_MAGIC.to_be_bytes());
    fat.extend_from_slice(&2u32.to_be_bytes());
    let mut position = 0x4000u32;
    let mut corps = Vec::new();
    for (t, cpu) in tranches.iter().zip([CPU_TYPE_X86_64, CPU_TYPE_ARM64]) {
        for v in [cpu, 0, position, t.len() as u32, 14] {
            fat.extend_from_slice(&v.to_be_bytes());
        }
        corps.push((position as usize, t));
        position = aligner(position as u64 + t.len() as u64, 0x4000) as u32;
    }
    fat.resize(position as usize, 0);
    for (p, t) in corps {
        fat[p..p + t.len()].copy_from_slice(t);
    }
    assert!(est_macho(&fat));
    let objet = objet(true);
    assert_eq!(lier(&fat, &objet, "fari_entree").unwrap(), lier(&tranches[1], &objet, "fari_entree").unwrap());
}

#[test]
fn refus() {
    let o = objet(true);
    let e = |s: &[u8], objet: &[u8]| lier(s, objet, "fari_entree").unwrap_err();
    // Processeurs différents.
    assert!(e(&socle(Options { arm64: false, ..OPTIONS }), &o).contains("ARM64"));
    // Pas de place après les commandes de chargement.
    let serre = socle(Options { debut_code: 0x250, ..OPTIONS });
    assert!(e(&serre, &o).contains("headerpad"), "{}", e(&serre, &o));
    // __LINKEDIT n'est pas le dernier segment.
    let mut s = socle(OPTIONS);
    let lu = lire(&s);
    let (data, linkedit) = (lu.commandes[2].1, lu.commandes[3].1);
    s[data + 8..data + 24].copy_from_slice(&octets16("__LINKEDIT"));
    s[linkedit + 8..linkedit + 24].copy_from_slice(&octets16("__DATA"));
    assert!(e(&s, &o).contains("dernier"));
    // Données après __LINKEDIT.
    let mut long = socle(OPTIONS);
    long.push(0);
    assert!(e(&long, &o).contains("après __LINKEDIT"));
    // Déjà un programme.
    let deja = lier(&socle(OPTIONS), &o, "fari_entree").unwrap();
    assert!(e(&deja, &o).contains("déjà"), "{}", e(&deja, &o));
    // Point d'entrée absent.
    assert!(lier(&socle(OPTIONS), &o, "autre").unwrap_err().contains("autre"));
    // Ce n'est pas un fichier objet Mach-O.
    assert!(e(&socle(OPTIONS), b"\x7fELF").contains("Mach-O"));
}

#[test]
fn pageoff12() {
    for (instruction, attendu) in [
        (0x9100_0021, R_AARCH64_ADD_ABS_LO12_NC), // add x1, x1, #0
        (0x3940_0020, R_AARCH64_LDST8_ABS_LO12_NC), // ldrb w0, [x1]
        (0x7940_0020, R_AARCH64_LDST16_ABS_LO12_NC), // ldrh w0, [x1]
        (0xB940_0020, R_AARCH64_LDST32_ABS_LO12_NC), // ldr w0, [x1]
        (0xB980_0020, R_AARCH64_LDST32_ABS_LO12_NC), // ldrsw x0, [x1]
        (0xF940_0020, R_AARCH64_LDST64_ABS_LO12_NC), // ldr x0, [x1]
        (0xFD00_0020, R_AARCH64_LDST64_ABS_LO12_NC), // str d0, [x1]
        (0x3DC0_0020, R_AARCH64_LDST128_ABS_LO12_NC), // ldr q0, [x1]
        (0x3D40_0020, R_AARCH64_LDST8_ABS_LO12_NC), // ldr b0, [x1]
    ] {
        assert_eq!(type_pageoff12(instruction).unwrap(), attendu, "{instruction:#010x}");
    }
    assert!(type_pageoff12(0xD503_201F).is_err()); // nop
}

#[test]
fn fixups_sans_linkedit_dans_la_table() {
    // Table plus courte que les segments : complétée jusqu'à __LINKEDIT.
    let mut cf = chained_fixups();
    ecrire_u32(&mut cf, 32, 3);
    let n = agrandir_chained_fixups(&cf, 3, 2).unwrap();
    assert_eq!(lire_u32(&n, 32), 6);
    assert_eq!(n.len() % 8, 0);
    assert!(agrandir_chained_fixups(&cf, 1, 2).is_err(), "segments décrits après __LINKEDIT");
}
