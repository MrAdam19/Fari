//! Chiffrement authentifié : `chiffrer_aes`, `dechiffrer_aes`, et la relecture
//! des données de Fari 2.34.0 et plus ancien (`dechiffrer_aes_ancien`).
//! Empreintes Argon2 des mots de passe (`hacher_mdp` et `verifier_mdp`, dans
//! `system`).
//!
//! AES-256-GCM (bibliothèque `aes-gcm` de RustCrypto, déjà employée pour
//! HTTPS) ; un mot de passe devient une clef par Argon2id (`argon2`, de
//! RustCrypto aussi). Rien n'est réécrit ici : ce module ne fait que ranger les
//! octets et choisir les réglages.
//!
//! # Format 1
//!
//! | Octets | Contenu |
//! |---|---|
//! | 4 | `FARI` |
//! | 1 | format : 1 |
//! | 1 | clef : 1 = 32 octets donnés, 2 = mot de passe (Argon2id v1.3, 19 Mio, 2 passes, 1 fil) |
//! | 1 | contenu : 0 = texte UTF-8, 1 = octets |
//! | 16 | sel d'Argon2id, seulement avec un mot de passe |
//! | 12 | valeur tirée au hasard à chaque chiffrement (« nonce ») |
//! | n | données chiffrées |
//! | 16 | sceau de GCM, qui couvre aussi tout ce qui précède les données |
//!
//! Les réglages d'Argon2id ne sont pas écrits dans les données : des données
//! fabriquées ne peuvent donc pas réclamer des gigaoctets. D'autres réglages
//! seront un autre numéro de clef.

use aes_gcm::aead::{AeadInOut, KeyInit, Nonce, Tag};
use aes_gcm::Aes256Gcm;
use argon2::password_hash::{self, phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};

use crate::error::{FariError, FariResult};
use crate::value::Value;

const MARQUE: &[u8; 4] = b"FARI";
const FORMAT: u8 = 1;
const CLEF_DIRECTE: u8 = 1;
const MOT_DE_PASSE: u8 = 2;
const TEXTE: u8 = 0;
const OCTETS: u8 = 1;
const SEL: usize = 16;
const NONCE: usize = 12;
const SCEAU: usize = 16;

/// Réglages d'Argon2id : mémoire en Kio, passes, fils. Le minimum conseillé
/// par l'OWASP (19 Mio, 2, 1), à ne pas changer sans un nouveau numéro de clef.
const ARGON2_MEMOIRE: u32 = 19 * 1024;
const ARGON2_PASSES: u32 = 2;
const ARGON2_FILS: u32 = 1;

// ─── Clefs ────────────────────────────────────────────────────────────────────

enum Clef {
    Directe([u8; 32]),
    MotDePasse(Vec<u8>),
}

/// 32 octets, ou un texte qui les écrit en base64 (`generer_clef_aes`, avec ou
/// sans le retour à la ligne d'un fichier) : la clef elle-même. Un autre texte
/// ou un entier : un mot de passe.
fn lire_clef(v: &Value, nom: &str, line: usize) -> FariResult<Clef> {
    use base64::Engine;
    let erreur = |m: String| Err(FariError::at(format!("{nom}() : {m}"), line));
    match v {
        Value::Bytes(b) => match <[u8; 32]>::try_from(b.as_slice()) {
            Ok(c) => Ok(Clef::Directe(c)),
            Err(_) => erreur(format!(
                "une clef en octets doit en avoir 32 (ici : {}). Pour un mot de passe, donnez un texte.", b.len())),
        },
        Value::Str(s) if s.is_empty() => erreur("clef vide.".to_string()),
        Value::Str(s) => Ok(base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .map_or_else(|| Clef::MotDePasse(s.as_bytes().to_vec()), Clef::Directe)),
        Value::Int(_) | Value::Grand(_) => Ok(Clef::MotDePasse(v.to_display().into_bytes())),
        autre => erreur(format!("la clef doit être un texte, un entier ou 32 octets (ici : {}).", autre.type_name())),
    }
}

/// Argon2id v1.3 avec les réglages du format 1.
fn argon2id() -> Result<Argon2<'static>, argon2::Error> {
    let reglages = Params::new(ARGON2_MEMOIRE, ARGON2_PASSES, ARGON2_FILS, Some(32))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, reglages))
}

fn deriver(mdp: &[u8], sel: &[u8]) -> Result<[u8; 32], argon2::Error> {
    let mut clef = [0; 32];
    argon2id()?.hash_password_into(mdp, sel, &mut clef)?;
    Ok(clef)
}

/// Hasard du système d'exploitation, sans passer par `aleatoire_graine`.
fn hasard<const N: usize>(nom: &str, line: usize) -> FariResult<[u8; N]> {
    use rand::RngCore;
    let mut octets = [0; N];
    rand::rngs::OsRng.try_fill_bytes(&mut octets)
        .map_err(|e| FariError::at(format!("{nom}() : le hasard du système n'est pas disponible ({e})."), line))?;
    Ok(octets)
}

// ─── Format 1 ─────────────────────────────────────────────────────────────────

/// `entete` (déjà terminé par le nonce) puis `clair` chiffré puis le sceau.
fn sceller(clef: &[u8; 32], entete: Vec<u8>, clair: &[u8]) -> Result<Vec<u8>, aes_gcm::Error> {
    let n = entete.len();
    let nonce = Nonce::<Aes256Gcm>::try_from(&entete[n - NONCE..]).map_err(|_| aes_gcm::Error)?;
    let mut sortie = entete;
    sortie.reserve_exact(clair.len() + SCEAU);
    sortie.extend_from_slice(clair);
    let (entete, corps) = sortie.split_at_mut(n);
    let sceau = Aes256Gcm::new(clef.into()).encrypt_inout_detached(&nonce, entete, corps.into())?;
    sortie.extend_from_slice(&sceau);
    Ok(sortie)
}

/// L'inverse de [`sceller`] ; `n` est la longueur de l'en-tête. Ne rend rien
/// si un seul octet a changé, en-tête compris.
fn ouvrir(clef: &[u8; 32], donnees: &[u8], n: usize) -> Result<Vec<u8>, aes_gcm::Error> {
    let fin = donnees.len().checked_sub(SCEAU).filter(|f| *f >= n).ok_or(aes_gcm::Error)?;
    let nonce = Nonce::<Aes256Gcm>::try_from(&donnees[n - NONCE..n]).map_err(|_| aes_gcm::Error)?;
    let sceau = Tag::<Aes256Gcm>::try_from(&donnees[fin..]).map_err(|_| aes_gcm::Error)?;
    let mut clair = donnees[n..fin].to_vec();
    Aes256Gcm::new(clef.into()).decrypt_inout_detached(&nonce, &donnees[..n], clair.as_mut_slice().into(), &sceau)?;
    Ok(clair)
}

/// Longueur de l'en-tête de données au format 1, ou `None` si ce n'en sont pas.
fn entete_du_format_1(d: &[u8]) -> Option<usize> {
    let n = match *d.get(5)? {
        CLEF_DIRECTE => 7 + NONCE,
        MOT_DE_PASSE => 7 + SEL + NONCE,
        _ => return None,
    };
    (d.starts_with(MARQUE) && d[4] == FORMAT && matches!(d.get(6), Some(&TEXTE | &OCTETS)) && d.len() >= n + SCEAU)
        .then_some(n)
}

// ─── Fonctions de Fari ────────────────────────────────────────────────────────

fn deux<'a>(args: &'a [Value], nom: &str, line: usize) -> FariResult<(&'a Value, &'a Value)> {
    match args {
        [a, b, ..] => Ok((a, b)),
        _ => Err(FariError::at(format!("{nom}(donnees, clef) : 2 arguments attendus."), line)),
    }
}

/// `chiffrer_aes(donnees, clef)` → octets. Des octets sont chiffrés tels
/// quels ; toute autre valeur, comme le texte que `dist` affiche.
pub fn chiffrer_aes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    const NOM: &str = "chiffrer_aes";
    let (donnees, clef) = deux(&args, NOM, line)?;
    let clef = lire_clef(clef, NOM, line)?;
    let (contenu, clair) = match donnees {
        Value::Bytes(b) => (OCTETS, std::borrow::Cow::Borrowed(b.as_slice())),
        Value::Str(s) => (TEXTE, s.as_bytes().into()),
        v => (TEXTE, v.to_display().into_bytes().into()),
    };
    let mut entete = MARQUE.to_vec();
    let clef = match clef {
        Clef::Directe(c) => {
            entete.extend([FORMAT, CLEF_DIRECTE, contenu]);
            c
        }
        Clef::MotDePasse(m) => {
            let sel: [u8; SEL] = hasard(NOM, line)?;
            entete.extend([FORMAT, MOT_DE_PASSE, contenu]);
            entete.extend(sel);
            deriver(&m, &sel).map_err(|e| FariError::at(format!("{NOM}() : Argon2id impossible ({e})."), line))?
        }
    };
    entete.extend(hasard::<NONCE>(NOM, line)?);
    sceller(&clef, entete, &clair).map(Value::Bytes)
        .map_err(|_| FariError::at(format!("{NOM}() : données trop longues."), line))
}

/// `dechiffrer_aes(donnees, clef)` → le texte ou les octets donnés à
/// `chiffrer_aes`, ou une erreur si la clef est fausse ou les données changées.
pub fn dechiffrer_aes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    const NOM: &str = "dechiffrer_aes";
    let (donnees, clef) = deux(&args, NOM, line)?;
    let erreur = |m: &str| FariError::at(format!("{NOM}() : {m}"), line);
    let Value::Bytes(d) = donnees else {
        return Err(erreur(if matches!(donnees, Value::Str(_)) {
            "des octets sont attendus, pas un texte. Donnez ce que rend chiffrer_aes, sans passer par \
             octets_vers_texte ; pour le garder dans un texte, utilisez base64_encoder puis base64_vers_octets. \
             Des données chiffrées avec Fari 2.34.0 ou plus ancien se relisent avec dechiffrer_aes_ancien(donnees, clef)."
        } else {
            "des octets sont attendus, ceux que rend chiffrer_aes."
        }));
    };
    if !d.starts_with(MARQUE) {
        return Err(erreur(ANCIEN));
    }
    let Some(n) = entete_du_format_1(d) else {
        return Err(match d.get(4..7) {
            None | Some(&[FORMAT, CLEF_DIRECTE | MOT_DE_PASSE, TEXTE | OCTETS]) =>
                erreur(&format!("données incomplètes ({} octets).", d.len())),
            Some(&[FORMAT, ..]) => erreur(REFUS),
            Some(t) => erreur(&format!(
                "format {} inconnu : ces données viennent d'une version de Fari plus récente, ou sont abîmées.", t[0])),
        });
    };
    let clef = match (lire_clef(clef, NOM, line)?, d[5]) {
        (Clef::Directe(c), CLEF_DIRECTE) => c,
        (Clef::MotDePasse(m), MOT_DE_PASSE) => deriver(&m, &d[7..7 + SEL])
            .map_err(|e| erreur(&format!("Argon2id impossible ({e}).")))?,
        (Clef::MotDePasse(_), _) => return Err(erreur(
            "ces données ont été chiffrées avec une clef de 32 octets (generer_clef_aes), pas avec un mot de passe.")),
        (Clef::Directe(_), _) => return Err(erreur(
            "ces données ont été chiffrées avec un mot de passe, pas avec une clef de 32 octets.")),
    };
    let clair = ouvrir(&clef, d, n).map_err(|_| erreur(REFUS))?;
    if d[6] == OCTETS {
        return Ok(Value::Bytes(clair));
    }
    // Le sceau est bon : ce sont des octets écrits par `chiffrer_aes`.
    String::from_utf8(clair).map(Value::Str).map_err(|_| erreur(REFUS))
}

const REFUS: &str = "mauvaise clef, ou données modifiées ou abîmées. Rien n'a été déchiffré.";
const ANCIEN: &str = "ces octets ne viennent pas du chiffrer_aes actuel. S'ils ont été chiffrés avec Fari 2.34.0 \
    ou plus ancien, relisez-les avec dechiffrer_aes_ancien(donnees, clef), puis chiffrez-les de nouveau avec chiffrer_aes.";

/// `dechiffrer_aes_ancien(donnees, clef)` → le texte donné au `chiffrer_aes`
/// de Fari 2.34.0 ou plus ancien, qui était un « ou exclusif » avec la clef
/// telle que `dist` l'affiche. Sans contrôle possible : une mauvaise clef ne se
/// voit que si le résultat n'est pas un texte.
pub fn dechiffrer_aes_ancien(args: Vec<Value>, line: usize) -> FariResult<Value> {
    const NOM: &str = "dechiffrer_aes_ancien";
    let (donnees, clef) = deux(&args, NOM, line)?;
    let erreur = |m: &str| Err(FariError::at(format!("{NOM}() : {m}"), line));
    let d = match donnees {
        Value::Bytes(b) => b.as_slice(),
        Value::Str(s) => s.as_bytes(),
        _ => return erreur("des octets sont attendus (ou le texte qui en a été fait)."),
    };
    // Gardé en JSON, en base64, dans un texte, ou par `ecrire` avant la 2.31.1, un
    // résultat est devenu ce mot. Le déchiffrer rendrait un texte illisible, sans
    // erreur. De vraies données ne font ces neuf caractères au moins que par un
    // hasard négligeable ; les plus courtes ne sont pas concernées.
    if let Some(mot) = std::str::from_utf8(d).ok().map(str::trim).filter(|m| est_un_affichage(m)) {
        return erreur(&format!(
            "il n'y a ici que le mot « {mot} » : les données chiffrées n'ont pas été enregistrées, elles sont perdues."));
    }
    if matches!(donnees, Value::Str(s) if s.contains('\u{FFFD}')) {
        return erreur(
            "ce texte est abîmé : octets_vers_texte y a remplacé des octets par « � ». \
             Cherchez les données d'origine, dans un fichier écrit avec ecrire_octets ou dans une base.");
    }
    if entete_du_format_1(d).is_some() {
        return erreur("ces données viennent du chiffrer_aes actuel ; relisez-les avec dechiffrer_aes(donnees, clef).");
    }
    let clef = clef.to_display();
    if clef.is_empty() {
        return erreur("clef vide.");
    }
    match String::from_utf8(ou_exclusif(d, clef.as_bytes())) {
        Ok(t) if est_un_affichage(&t) => erreur(&format!(
            "la clef est bonne, mais ces données contiennent seulement « {t} ». Fari 2.34.0 et plus ancien \
             chiffrait l'affichage des octets, pas leur contenu, qui n'est donc pas ici.")),
        Ok(t) => Ok(Value::Str(t)),
        Err(_) => erreur("le résultat n'est pas un texte. Mauvaise clef, \
            ou données qui ne viennent pas du chiffrer_aes de Fari 2.34.0 ou plus ancien."),
    }
}

/// « Octets(12) », ce que `dist` affiche pour des octets.
pub(super) fn est_un_affichage(s: &str) -> bool {
    s.strip_prefix("Octets(").and_then(|s| s.strip_suffix(')'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Chaque octet de `d` avec celui de `clef` (non vide), qui recommence au
/// début quand elle est finie. N'est pas une protection.
pub(super) fn ou_exclusif(d: &[u8], clef: &[u8]) -> Vec<u8> {
    d.iter().zip(clef.iter().cycle()).map(|(a, b)| a ^ b).collect()
}

// ─── Empreintes de mots de passe ──────────────────────────────────────────────

/// `$argon2id$v=19$m=19456,t=2,p=1$sel$empreinte`, le format habituel (« PHC »),
/// avec un sel neuf.
pub(super) fn empreinte_argon2(mdp: &[u8], line: usize) -> FariResult<String> {
    let sel: [u8; SEL] = hasard("hacher_mdp", line)?;
    let erreur = |e: &dyn std::fmt::Display| FariError::at(format!("hacher_mdp() : Argon2id impossible ({e})."), line);
    argon2id().map_err(|e| erreur(&e))?.hash_password_with_salt(mdp, &sel)
        .map(|e| e.to_string()).map_err(|e| erreur(&e))
}

/// Mémoire acceptée pour vérifier une empreinte venue d'ailleurs, et travail
/// total (mémoire × passes), en Kio. Assez pour les réglages courants (64 Mio
/// et 3 passes de la RFC 9106, 256 Mio et 3 passes de libsodium) ; une empreinte
/// fabriquée coûte au plus quelques secondes et 256 Mio.
const MEMOIRE_MAX: u32 = 256 * 1024;
const TRAVAIL_MAX: u64 = 1024 * 1024;

/// Vérifie une empreinte `$argon2…` avec ses propres réglages. Illisible : faux.
pub(super) fn verifier_argon2(mdp: &[u8], empreinte: &str, line: usize) -> FariResult<bool> {
    let Ok(empreinte) = PasswordHash::new(empreinte) else { return Ok(false) };
    let Ok(reglages) = Params::try_from(&empreinte) else { return Ok(false) };
    if reglages.m_cost() > MEMOIRE_MAX || u64::from(reglages.m_cost()) * u64::from(reglages.t_cost()) > TRAVAIL_MAX {
        return Err(FariError::at(format!(
            "verifier_mdp() : cette empreinte Argon2 demande trop de calcul (mémoire : {} Mio, passes : {}). \
             Limites : {} Mio, et {} Mio pour la mémoire multipliée par les passes.",
            reglages.m_cost().div_ceil(1024), reglages.t_cost(), MEMOIRE_MAX / 1024, TRAVAIL_MAX / 1024), line));
    }
    match Argon2::default().verify_password(mdp, &empreinte) {
        Ok(()) => Ok(true),
        Err(password_hash::Error::OutOfMemory) =>
            Err(FariError::at("verifier_mdp() : pas assez de mémoire pour vérifier cette empreinte Argon2.", line)),
        Err(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    fn clef(s: &str) -> [u8; 32] {
        hex(s).try_into().unwrap()
    }

    /// Cas 13, 14 et 16 de « The Galois/Counter Mode of Operation (GCM) »
    /// (McGrew et Viega), par la bibliothèque telle que Fari l'appelle.
    #[test]
    fn vecteurs_publics_de_gcm() {
        for (k, nonce, clair, aad, attendu) in [
            (&"00".repeat(32), "000000000000000000000000", "", "", "530f8afbc74536b9a963b4f1c4cb738b"),
            (&"00".repeat(32), "000000000000000000000000", "00000000000000000000000000000000", "",
                "cea7403d4d606b6e074ec5d3baf39d18d0d1c8a799996bf0265b98b5d48ab919"),
            (&"feffe9928665731c6d6a8f9467308308".repeat(2), "cafebabefacedbaddecaf888",
                "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
                "feedfacedeadbeeffeedfacedeadbeefabaddad2",
                "522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f66276fc6ece0f4e1768cddf8853bb2d551b"),
        ] {
            let mut corps = hex(clair);
            let sceau = Aes256Gcm::new(&clef(k).into())
                .encrypt_inout_detached(&Nonce::<Aes256Gcm>::try_from(&hex(nonce)[..]).unwrap(), &hex(aad), corps.as_mut_slice().into())
                .unwrap();
            corps.extend_from_slice(&sceau);
            assert_eq!(corps, hex(attendu));
        }
    }

    /// Calculé avec `openssl kdf ARGON2ID` (OpenSSL 3.5).
    #[test]
    fn argon2id_comme_openssl() {
        assert_eq!(deriver("mot de passe é ☀".as_bytes(), &hex("a0a1a2a3a4a5a6a7a8a9aaabacadaeaf")).unwrap(),
            clef("ffe3cb22464582bc8046caaebcbbc58850e823a3243318360a42338dec657f8e"));
    }

    /// Les octets exacts, calculés par OpenSSL et Node : le format ne doit pas
    /// changer sans changer de numéro.
    #[test]
    fn le_format_1_octet_par_octet() {
        let k = clef("deadbeefcafebabe0123456789abcdef00112233445566778899aabbccddeeff");
        for (entete, clair, attendu) in [
            ("46415249010100000102030405060708090a0b", "été à Noël ☀".as_bytes(),
                "0ec7b9e355c26bcb0ca6408dc5e0092651989c62e0be0170d50618be076ead9b922d"),
            ("46415249010101000102030405060708090a0b", &[0, 1, 2, 254, 255][..],
                "cd6fcfde030b9839223184e36b22011d5b0d811fbe"),
        ] {
            let d = sceller(&k, hex(entete), clair).unwrap();
            assert_eq!(d, hex(&format!("{entete}{attendu}")));
            assert_eq!(entete_du_format_1(&d), Some(19));
            assert_eq!(ouvrir(&k, &d, 19).unwrap(), clair);
        }
    }

    /// Un seul bit changé, n'importe où (en-tête, données ou sceau), une fin
    /// coupée ou allongée : toujours une erreur, jamais un résultat.
    #[test]
    fn chaque_bit_est_protege() {
        let k = Value::Bytes(vec![7; 32]);
        for clair in [Value::Str("été à Noël ☀".into()), Value::Bytes(vec![0, 255, 1]), Value::Str(String::new())] {
            let Value::Bytes(d) = chiffrer_aes(vec![clair.clone(), k.clone()], 1).unwrap() else { panic!() };
            assert!(dechiffrer_aes(vec![Value::Bytes(d.clone()), k.clone()], 1).unwrap() == clair);
            for i in 0..d.len() * 8 {
                let mut faux = d.clone();
                faux[i / 8] ^= 1 << (i % 8);
                assert!(dechiffrer_aes(vec![Value::Bytes(faux), k.clone()], 1).is_err(), "bit {i}");
            }
            for n in 0..d.len() {
                assert!(dechiffrer_aes(vec![Value::Bytes(d[..n].to_vec()), k.clone()], 1).is_err(), "{n} octets");
            }
            let mut long = d.clone();
            long.push(0);
            assert!(dechiffrer_aes(vec![Value::Bytes(long), k.clone()], 1).is_err());
        }
    }

    /// Avec un mot de passe, le sel et le nonce sont protégés aussi.
    #[test]
    fn mot_de_passe_entete_protege() {
        let m = Value::Str("mot de passe".into());
        let Value::Bytes(d) = chiffrer_aes(vec![Value::Str("oui".into()), m.clone()], 1).unwrap() else { panic!() };
        assert_eq!((d.len(), &d[..7]), (7 + 16 + 12 + 3 + 16, &b"FARI\x01\x02\x00"[..]));
        for i in [6, 7, 22, 23, 34, 35, 38, d.len() - 1] {
            let mut faux = d.clone();
            faux[i] ^= 1;
            assert_eq!(dechiffrer_aes(vec![Value::Bytes(faux), m.clone()], 1).unwrap_err().message,
                format!("dechiffrer_aes() : {REFUS}"), "octet {i}");
        }
        assert!(dechiffrer_aes(vec![Value::Bytes(d), m], 1).unwrap() == Value::Str("oui".into()));
    }

    /// Sel et nonce sont retirés au hasard à chaque fois.
    #[test]
    fn hasard_neuf_a_chaque_fois() {
        let mut vus = std::collections::HashSet::new();
        for _ in 0..1000 {
            let Value::Bytes(d) = chiffrer_aes(vec![Value::Str("a".into()), Value::Bytes(vec![7; 32])], 1).unwrap() else { panic!() };
            assert!(vus.insert(d[7..19].to_vec()));
        }
        assert_ne!(hasard::<16>("essai", 1).unwrap(), hasard::<16>("essai", 1).unwrap());
    }
}
