//! Sortie ALSA directe, sans libasound : Fari parle lui-même au pilote de
//! la carte son, par les ioctl du noyau sur `/dev/snd/pcmC<carte>D<n>p`.
//!
//! C'est la sortie de secours, quand il n'y a ni PulseAudio ni PipeWire.
//! Elle prend la première carte libre : une carte déjà tenue par un serveur
//! de son est « occupée ». Le format (f32, s32, s24, s16), le nombre de
//! canaux et la fréquence (48 kHz, sinon la plus proche) s'adaptent à ce
//! que la carte accepte ; le mélange est converti au vol.
//!
//! Structures et numéros : `include/uapi/sound/asound.h` du noyau Linux.

use std::ffi::{c_long, c_ulong, c_void};
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use super::son::{Reech, Sortie, TAUX};

// ─── Structures du noyau ──────────────────────────────────────────────────

// Paramètres matériels : masques 0..=2, intervalles 8..=19.
const ACCES: usize = 0;
const FORMAT: usize = 1;
const CANAUX: usize = 10;
const FREQUENCE: usize = 11;
const PERIODE: usize = 13; // SNDRV_PCM_HW_PARAM_PERIOD_SIZE (en images)
const TAMPON: usize = 17; // SNDRV_PCM_HW_PARAM_BUFFER_SIZE (en images)
const PREMIER_INTERVALLE: usize = 8;

/// SNDRV_PCM_ACCESS_RW_INTERLEAVED : écriture par `write`, canaux entrelacés.
const ACCES_ENTRELACE: u32 = 3;

// Champs de bits `openmin:1, openmax:1, integer:1, empty:1` d'un intervalle :
// le premier champ est le bit de poids faible en petit-boutiste, fort sinon.
#[cfg(target_endian = "little")]
const OUVERT_MIN: u32 = 1;
#[cfg(target_endian = "little")]
const OUVERT_MAX: u32 = 1 << 1;
#[cfg(target_endian = "big")]
const OUVERT_MIN: u32 = 1 << 31;
#[cfg(target_endian = "big")]
const OUVERT_MAX: u32 = 1 << 30;

#[repr(C)]
#[derive(Clone, Copy)]
struct Masque {
    bits: [u32; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Intervalle {
    min: u32,
    max: u32,
    drapeaux: u32,
}

/// `struct snd_pcm_hw_params`.
#[repr(C)]
#[derive(Clone, Copy)]
struct HwParams {
    flags: u32,
    /// 3 masques utilisés, puis 5 réservés.
    masques: [Masque; 8],
    /// 12 intervalles utilisés, puis 9 réservés.
    intervalles: [Intervalle; 21],
    rmask: u32,
    cmask: u32,
    info: u32,
    msbits: u32,
    rate_num: u32,
    rate_den: u32,
    fifo_size: c_ulong,
    reserve: [u8; 64],
}

/// `struct snd_pcm_sw_params`.
#[repr(C)]
#[derive(Clone, Copy)]
struct SwParams {
    tstamp_mode: i32,
    period_step: u32,
    sleep_min: u32,
    avail_min: c_ulong,
    xfer_align: c_ulong,
    start_threshold: c_ulong,
    stop_threshold: c_ulong,
    silence_threshold: c_ulong,
    silence_size: c_ulong,
    boundary: c_ulong,
    proto: u32,
    tstamp_type: u32,
    reserve: [u8; 56],
}

/// `struct snd_xferi` : une écriture d'images entrelacées.
#[repr(C)]
struct Xferi {
    result: c_long,
    buf: *const c_void,
    frames: c_ulong,
}

// Numéros d'ioctl (`_IOC`) : sens, taille, type 'A', numéro.
#[cfg(any(
    target_arch = "powerpc",
    target_arch = "powerpc64",
    target_arch = "mips",
    target_arch = "mips32r6",
    target_arch = "mips64",
    target_arch = "mips64r6",
    target_arch = "sparc",
    target_arch = "sparc64"
))]
mod sens {
    pub const AUCUN: u64 = 1;
    pub const LIT: u64 = 2;
    pub const ECRIT: u64 = 4;
    pub const BITS_TAILLE: u64 = 13;
}
#[cfg(not(any(
    target_arch = "powerpc",
    target_arch = "powerpc64",
    target_arch = "mips",
    target_arch = "mips32r6",
    target_arch = "mips64",
    target_arch = "mips64r6",
    target_arch = "sparc",
    target_arch = "sparc64"
)))]
mod sens {
    pub const AUCUN: u64 = 0;
    pub const ECRIT: u64 = 1;
    pub const LIT: u64 = 2;
    pub const BITS_TAILLE: u64 = 14;
}

const fn ioc(dir: u64, nr: u64, taille: usize) -> u64 {
    (dir << (16 + sens::BITS_TAILLE)) | ((taille as u64) << 16) | ((b'A' as u64) << 8) | nr
}

const HW_REFINE: u64 = ioc(sens::LIT | sens::ECRIT, 0x10, std::mem::size_of::<HwParams>());
const HW_PARAMS: u64 = ioc(sens::LIT | sens::ECRIT, 0x11, std::mem::size_of::<HwParams>());
const SW_PARAMS: u64 = ioc(sens::LIT | sens::ECRIT, 0x13, std::mem::size_of::<SwParams>());
const PREPARE: u64 = ioc(sens::AUCUN, 0x40, 0);
const RESUME: u64 = ioc(sens::AUCUN, 0x47, 0);
const WRITEI_FRAMES: u64 = ioc(sens::ECRIT, 0x50, std::mem::size_of::<Xferi>());

/// ioctl ; en cas d'échec, le code errno.
fn ioctl<T>(f: &File, requete: u64, arg: *mut T) -> Result<(), i32> {
    // SAFETY: `arg` pointe sur la structure du noyau qui correspond à `requete`
    // (taille comprise dans le numéro), valide pendant l'appel.
    let r = unsafe { libc::ioctl(f.as_raw_fd(), requete as _, arg) };
    if r < 0 {
        Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO))
    } else {
        Ok(())
    }
}

fn texte_errno(e: i32) -> String {
    std::io::Error::from_raw_os_error(e).to_string()
}

impl HwParams {
    /// Tout permis (`snd_pcm_hw_params_any`) : la carte restreint ensuite.
    fn tout() -> Self {
        let vide = Intervalle { min: 0, max: 0, drapeaux: 0 };
        let mut p = HwParams {
            flags: 0,
            masques: [Masque { bits: [0; 8] }; 8],
            intervalles: [vide; 21],
            rmask: !0,
            cmask: 0,
            info: !0,
            msbits: 0,
            rate_num: 0,
            rate_den: 0,
            fifo_size: 0,
            reserve: [0; 64],
        };
        for m in &mut p.masques[..3] {
            m.bits = [!0; 8];
        }
        for i in &mut p.intervalles[..12] {
            *i = Intervalle { min: 0, max: u32::MAX, drapeaux: 0 };
        }
        p
    }

    fn permis(&self, param: usize, valeur: u32) -> bool {
        self.masques[param].bits[(valeur / 32) as usize] & (1 << (valeur % 32)) != 0
    }

    fn seulement(&mut self, param: usize, valeur: u32) {
        self.masques[param].bits = [0; 8];
        self.masques[param].bits[(valeur / 32) as usize] = 1 << (valeur % 32);
    }

    /// Bornes atteignables d'un intervalle (bornes ouvertes exclues).
    fn bornes(&self, param: usize) -> (u32, u32) {
        let i = &self.intervalles[param - PREMIER_INTERVALLE];
        let min = if i.drapeaux & OUVERT_MIN != 0 { i.min.saturating_add(1) } else { i.min };
        let max = if i.drapeaux & OUVERT_MAX != 0 { i.max.saturating_sub(1) } else { i.max };
        (min, max)
    }

    fn borner(&mut self, param: usize, min: u32, max: u32) {
        self.intervalles[param - PREMIER_INTERVALLE] = Intervalle { min, max, drapeaux: 0 };
    }
}

/// Demande à la carte de restreindre `p` à ce qu'elle accepte.
fn affiner(f: &File, p: &mut HwParams) -> Result<(), i32> {
    p.rmask = !0;
    p.cmask = 0;
    ioctl(f, HW_REFINE, p)
}

/// Fixe un paramètre au plus près de `voulu` (comme `snd_pcm_hw_param_set_near`).
fn fixer_pres(f: &File, p: &mut HwParams, param: usize, voulu: u32) -> Result<u32, String> {
    let (min, max) = p.bornes(param);
    if min > max {
        return Err(format!("paramètre {param} impossible"));
    }
    let v = voulu.clamp(min, max);
    // La valeur exacte, sinon la plus proche au-dessus, sinon au-dessous.
    for (bas, haut, prendre_min) in [(v, v, true), (v, max, true), (min, v, false)] {
        let mut q = *p;
        q.borner(param, bas, haut);
        if affiner(f, &mut q).is_err() {
            continue;
        }
        let (a, b) = q.bornes(param);
        let choisi = if prendre_min { a } else { b };
        let mut r = q;
        r.borner(param, choisi, choisi);
        if affiner(f, &mut r).is_ok() {
            *p = r;
            return Ok(choisi);
        }
        *p = q;
        return Ok(choisi);
    }
    Err(format!("aucune valeur acceptée près de {voulu} (paramètre {param})"))
}

// ─── Formats ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    F32,
    S32,
    S24,
    S16,
}

impl Format {
    /// Par ordre de préférence.
    const TOUS: [Format; 4] = [Format::F32, Format::S32, Format::S24, Format::S16];

    /// `SNDRV_PCM_FORMAT_*_LE`.
    fn code(self) -> u32 {
        match self {
            Format::F32 => 14,
            Format::S32 => 10,
            Format::S24 => 6,
            Format::S16 => 2,
        }
    }

    fn octets(self) -> usize {
        if self == Format::S16 { 2 } else { 4 }
    }

    fn nom(self) -> &'static str {
        match self {
            Format::F32 => "f32",
            Format::S32 => "s32",
            Format::S24 => "s24",
            Format::S16 => "s16",
        }
    }

    fn ecrire(self, x: f32, sortie: &mut Vec<u8>) {
        let x = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) };
        match self {
            Format::F32 => sortie.extend_from_slice(&x.to_le_bytes()),
            Format::S32 => sortie.extend_from_slice(&((x as f64 * 2_147_483_647.0).round() as i32).to_le_bytes()),
            // 24 bits utiles dans 32 (octet de poids fort = extension du signe).
            Format::S24 => sortie.extend_from_slice(&((x * 8_388_607.0).round() as i32).to_le_bytes()),
            Format::S16 => sortie.extend_from_slice(&((x * 32_767.0).round() as i16).to_le_bytes()),
        }
    }
}

/// Stéréo entrelacé → `canaux` canaux au format de la carte.
fn convertir(stereo: &[f32], canaux: usize, format: Format, sortie: &mut Vec<u8>) {
    for &[g, d] in stereo.as_chunks::<2>().0 {
        match canaux {
            1 => format.ecrire((g + d) * 0.5, sortie),
            _ => {
                format.ecrire(g, sortie);
                format.ecrire(d, sortie);
                for _ in 2..canaux {
                    format.ecrire(0.0, sortie);
                }
            }
        }
    }
}

// ─── Sortie ───────────────────────────────────────────────────────────────

pub(super) struct Alsa {
    f: File,
    canaux: usize,
    format: Format,
    frequence: u32,
    reech: Option<Reech>,
    stereo: Vec<f32>,
    octets: Vec<u8>,
    pub(super) nom: String,
}

/// Les sorties de lecture `/dev/snd/pcmC<carte>D<n>p`, dans l'ordre.
fn peripheriques() -> Vec<(u32, u32, PathBuf)> {
    let mut v = Vec::new();
    if let Ok(dossier) = std::fs::read_dir("/dev/snd") {
        for e in dossier.flatten() {
            let nom = e.file_name().to_string_lossy().into_owned();
            let Some(reste) = nom.strip_prefix("pcmC").and_then(|r| r.strip_suffix('p')) else { continue };
            let Some((c, d)) = reste.split_once('D') else { continue };
            if let (Ok(c), Ok(d)) = (c.parse(), d.parse()) {
                v.push((c, d, e.path()));
            }
        }
    }
    v.sort();
    v
}

/// Nom lisible de la sortie, d'après `/proc/asound` (« VirtIO PCM 0 »…).
fn nom_carte(carte: u32, appareil: u32) -> Option<String> {
    let info = std::fs::read_to_string(format!("/proc/asound/card{carte}/pcm{appareil}p/info")).ok()?;
    info.lines().find_map(|l| l.strip_prefix("name: ")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl Alsa {
    pub(super) fn ouvrir() -> Result<Alsa, String> {
        let sorties = peripheriques();
        if sorties.is_empty() {
            return Err("aucune carte son (/dev/snd)".into());
        }
        let mut erreurs = Vec::new();
        for (carte, appareil, chemin) in sorties {
            match Alsa::ouvrir_sur(&chemin) {
                Ok(mut a) => {
                    let detail = format!("{} Hz, {} canaux, {}", a.frequence, a.canaux, a.format.nom());
                    a.nom = match nom_carte(carte, appareil) {
                        Some(n) => format!("ALSA hw:{carte},{appareil} ({n}, {detail})"),
                        None => format!("ALSA hw:{carte},{appareil} ({detail})"),
                    };
                    return Ok(a);
                }
                Err(e) => erreurs.push(format!("hw:{carte},{appareil} {e}")),
            }
        }
        Err(erreurs.join(", "))
    }

    fn ouvrir_sur(chemin: &std::path::Path) -> Result<Alsa, String> {
        // Non bloquant : une carte occupée répond tout de suite au lieu
        // d'attendre ; les écritures attendent ensuite avec poll().
        let f = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(chemin)
            .map_err(|e| match e.raw_os_error() {
                Some(libc::EBUSY) => "occupée par un autre programme".to_string(),
                Some(libc::EACCES) | Some(libc::EPERM) => "accès refusé (groupe audio ?)".to_string(),
                _ => e.to_string(),
            })?;

        let mut p = HwParams::tout();
        affiner(&f, &mut p).map_err(|e| format!("paramètres refusés ({})", texte_errno(e)))?;
        if !p.permis(ACCES, ACCES_ENTRELACE) {
            return Err("écriture entrelacée non prise en charge".into());
        }
        p.seulement(ACCES, ACCES_ENTRELACE);
        let format = Format::TOUS
            .into_iter()
            .find(|fm| p.permis(FORMAT, fm.code()))
            .ok_or("aucun format d'échantillons connu (f32, s32, s24, s16)")?;
        p.seulement(FORMAT, format.code());
        affiner(&f, &mut p).map_err(|e| format!("format refusé ({})", texte_errno(e)))?;

        let canaux = fixer_pres(&f, &mut p, CANAUX, 2)?.max(1) as usize;
        let frequence = fixer_pres(&f, &mut p, FREQUENCE, TAUX)?;
        if frequence == 0 {
            return Err("fréquence nulle".into());
        }
        // ~50 ms de tampon en périodes de ~10 ms (comme snd_pcm_set_params).
        fixer_pres(&f, &mut p, TAMPON, frequence / 20)?;
        let (_, tampon_max) = p.bornes(TAMPON);
        fixer_pres(&f, &mut p, PERIODE, (tampon_max / 4).max(1).min(frequence / 100).max(1))?;

        ioctl(&f, HW_PARAMS, &mut p).map_err(|e| format!("réglage refusé ({})", texte_errno(e)))?;
        let tampon = p.bornes(TAMPON).0 as c_ulong;
        let periode = p.bornes(PERIODE).0.max(1) as c_ulong;

        let mut sw = SwParams {
            tstamp_mode: 0,
            period_step: 1,
            sleep_min: 0,
            avail_min: periode,
            xfer_align: 1,
            // Démarre quand le tampon est plein ; s'arrête s'il se vide.
            start_threshold: (tampon / periode).max(1) * periode,
            stop_threshold: tampon,
            silence_threshold: 0,
            silence_size: 0,
            boundary: 0,
            proto: 0,
            tstamp_type: 0,
            reserve: [0; 56],
        };
        ioctl(&f, SW_PARAMS, &mut sw).map_err(|e| format!("réglage logiciel refusé ({})", texte_errno(e)))?;
        ioctl(&f, PREPARE, std::ptr::null_mut::<c_void>()).map_err(|e| format!("préparation refusée ({})", texte_errno(e)))?;

        Ok(Alsa {
            f,
            canaux,
            format,
            frequence,
            reech: (frequence != TAUX).then(|| Reech::entre(TAUX, frequence)),
            stereo: Vec::new(),
            octets: Vec::new(),
            nom: String::from("ALSA"),
        })
    }

    /// Attend que la carte ait de la place (1 s au plus).
    fn attendre(&self) -> Result<(), String> {
        let mut pfd = libc::pollfd { fd: self.f.as_raw_fd(), events: libc::POLLOUT, revents: 0 };
        // SAFETY: un seul pollfd valide.
        let r = unsafe { libc::poll(&mut pfd, 1, 1000) };
        if r == 0 {
            return Err("ALSA : la carte ne répond plus".into());
        }
        if r < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return Err(format!("ALSA : {}", std::io::Error::last_os_error()));
        }
        Ok(())
    }

    /// Après une veille du système : reprend, sinon repart à zéro.
    fn reprendre(&self) -> Result<(), String> {
        for _ in 0..50 {
            match ioctl(&self.f, RESUME, std::ptr::null_mut::<c_void>()) {
                Ok(()) => return Ok(()),
                Err(libc::EAGAIN) => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(_) => break,
            }
        }
        self.preparer()
    }

    fn preparer(&self) -> Result<(), String> {
        ioctl(&self.f, PREPARE, std::ptr::null_mut::<c_void>()).map_err(|e| format!("ALSA : {}", texte_errno(e)))
    }
}

impl Sortie for Alsa {
    fn ecrire(&mut self, bloc: &[f32]) -> Result<(), String> {
        let stereo: &[f32] = match &mut self.reech {
            Some(r) => {
                self.stereo.clear();
                r.traiter(bloc, &mut self.stereo);
                &self.stereo
            }
            None => bloc,
        };
        self.octets.clear();
        convertir(stereo, self.canaux, self.format, &mut self.octets);
        let taille_image = self.canaux * self.format.octets();
        let images = self.octets.len() / taille_image;
        let mut fait = 0;
        while fait < images {
            let mut x = Xferi {
                result: 0,
                buf: self.octets[fait * taille_image..].as_ptr().cast(),
                frames: (images - fait) as c_ulong,
            };
            match ioctl(&self.f, WRITEI_FRAMES, &mut x) {
                Ok(()) if x.result > 0 => fait += x.result as usize,
                Ok(()) | Err(libc::EAGAIN) => self.attendre()?,
                Err(libc::EINTR) => {}
                // Sous-alimentation (le jeu a gelé) : on repart.
                Err(libc::EPIPE) | Err(libc::EBADFD) => self.preparer()?,
                Err(libc::ESTRPIPE) => self.reprendre()?,
                Err(e) => return Err(format!("ALSA : écriture refusée ({})", texte_errno(e))),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Valeurs relevées dans asound.h / strace sur x86_64 et aarch64.
    #[cfg(all(target_pointer_width = "64", any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64")))]
    #[test]
    fn structures_et_ioctl_du_noyau() {
        assert_eq!(std::mem::size_of::<HwParams>(), 608);
        assert_eq!(std::mem::size_of::<SwParams>(), 136);
        assert_eq!(std::mem::size_of::<Xferi>(), 24);
        assert_eq!(HW_REFINE, 0xc260_4110);
        assert_eq!(HW_PARAMS, 0xc260_4111);
        assert_eq!(SW_PARAMS, 0xc088_4113);
        assert_eq!(PREPARE, 0x4140);
        assert_eq!(RESUME, 0x4147);
        assert_eq!(WRITEI_FRAMES, 0x4018_4150);
    }

    #[test]
    fn masques_et_intervalles() {
        let mut p = HwParams::tout();
        assert!(p.permis(FORMAT, 14) && p.permis(FORMAT, 2));
        p.seulement(FORMAT, 14);
        assert!(p.permis(FORMAT, 14) && !p.permis(FORMAT, 2));
        assert_eq!(p.bornes(CANAUX), (0, u32::MAX));
        p.intervalles[FREQUENCE - PREMIER_INTERVALLE] = Intervalle { min: 44_099, max: 48_001, drapeaux: OUVERT_MIN | OUVERT_MAX };
        assert_eq!(p.bornes(FREQUENCE), (44_100, 48_000));
    }

    #[test]
    fn conversion_des_echantillons() {
        let mut o = Vec::new();
        Format::S16.ecrire(1.0, &mut o);
        Format::S16.ecrire(-1.0, &mut o);
        Format::S16.ecrire(2.0, &mut o);
        assert_eq!(o, [0xff, 0x7f, 0x01, 0x80, 0xff, 0x7f]);
        o.clear();
        Format::S24.ecrire(1.0, &mut o);
        assert_eq!(o, 8_388_607i32.to_le_bytes());
        o.clear();
        Format::F32.ecrire(0.5, &mut o);
        assert_eq!(o, 0.5f32.to_le_bytes());
        // Mono : moyenne ; 4 canaux : gauche, droite, puis silence.
        o.clear();
        convertir(&[1.0, 0.0], 1, Format::F32, &mut o);
        assert_eq!(o, 0.5f32.to_le_bytes());
        o.clear();
        convertir(&[0.25, -0.25], 4, Format::S16, &mut o);
        assert_eq!(o.len(), 8);
        assert_eq!(&o[4..], &[0, 0, 0, 0]);
    }
}
