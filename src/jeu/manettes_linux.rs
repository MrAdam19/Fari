//! Manettes sous Linux : lecture directe dans le noyau (evdev,
//! `/dev/input/event*`) et vibration. Le reste (noms, zones mortes,
//! manettes simulées, fonctions du langage) est dans `manettes.rs`.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Instant;

use super::{deriver, indice_axe, Axe, Bouton, Etat, Manette, Plage};

// Codes du noyau (linux/input-event-codes.h).
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const EV_FF: u16 = 0x15;
const SYN_DROPPED: u16 = 3;
const BTN_JOYSTICK: u16 = 0x120;
const BTN_GAMEPAD: u16 = 0x130;
const FF_RUMBLE: u16 = 0x50;
const ABS_MAX: usize = 0x3f;
const KEY_MAX: usize = 0x2ff;

fn bouton_de_code(code: u16) -> Option<Bouton> {
    Some(match code {
        0x130 => Bouton::A,      // BTN_SOUTH
        0x131 => Bouton::B,      // BTN_EAST
        0x133 => Bouton::Y,      // BTN_NORTH
        0x134 => Bouton::X,      // BTN_WEST
        0x136 => Bouton::Lb,     // BTN_TL
        0x137 => Bouton::Rb,     // BTN_TR
        0x138 => Bouton::Lt,     // BTN_TL2
        0x139 => Bouton::Rt,     // BTN_TR2
        0x13a => Bouton::Select, // BTN_SELECT
        0x13b => Bouton::Start,  // BTN_START
        0x13c => Bouton::Guide,  // BTN_MODE
        0x13d => Bouton::L3,     // BTN_THUMBL
        0x13e => Bouton::R3,     // BTN_THUMBR
        0x220 => Bouton::Haut,   // BTN_DPAD_UP
        0x221 => Bouton::Bas,
        0x222 => Bouton::Gauche,
        0x223 => Bouton::Droite,
        // Vieilles manettes « joystick » : boutons 1 à 4 → a, b, x, y.
        0x120 => Bouton::A,
        0x121 => Bouton::B,
        0x122 => Bouton::X,
        0x123 => Bouton::Y,
        0x124 => Bouton::Lb,
        0x125 => Bouton::Rb,
        0x126 => Bouton::Lt,
        0x127 => Bouton::Rt,
        0x128 => Bouton::Select,
        0x129 => Bouton::Start,
        _ => return None,
    })
}

fn axe_de_code(code: u16) -> Option<Axe> {
    Some(match code {
        0x00 => Axe::GaucheX,
        0x01 => Axe::GaucheY,
        0x03 => Axe::DroiteX,
        0x04 => Axe::DroiteY,
        0x02 | 0x0a => Axe::GachetteG, // ABS_Z, ABS_BRAKE
        0x05 | 0x09 => Axe::GachetteD, // ABS_RZ, ABS_GAS
        0x10 => Axe::CroixX,           // ABS_HAT0X
        0x11 => Axe::CroixY,
        _ => return None,
    })
}

// ─── ioctl ───────────────────────────────────────────────────────────────

const fn ioc(dir: u64, nr: u64, taille: usize) -> u64 {
    (dir << 30) | ((taille as u64) << 16) | ((b'E' as u64) << 8) | nr
}
const LIRE: u64 = 2;
const ECRIRE: u64 = 1;

fn ioctl_lire(fd: i32, nr: u64, buf: &mut [u8]) -> bool {
    unsafe { libc::ioctl(fd, ioc(LIRE, nr, buf.len()) as _, buf.as_mut_ptr()) >= 0 }
}

fn bit(octets: &[u8], n: usize) -> bool {
    octets.get(n / 8).is_some_and(|o| o & (1 << (n % 8)) != 0)
}

#[repr(C)]
struct FfEffet {
    type_: u16,
    id: i16,
    direction: u16,
    declencheur: [u16; 2],
    replay: [u16; 2],
    #[cfg(target_pointer_width = "64")]
    u: [u64; 4],
    #[cfg(not(target_pointer_width = "64"))]
    u: [u32; 7],
}

/// Ouvre un périphérique s'il ressemble à une manette (boutons de manette + axes).
fn ouvrir(chemin: &str) -> Result<Option<Manette>, std::io::Error> {
    let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(chemin)
        .or_else(|_| std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(chemin))?;
    let fd = f.as_raw_fd();
    let mut types = [0u8; 4];
    if !ioctl_lire(fd, 0x20, &mut types) || !bit(&types, EV_KEY as usize) || !bit(&types, EV_ABS as usize) {
        return Ok(None);
    }
    let mut touches = [0u8; KEY_MAX / 8 + 1];
    ioctl_lire(fd, 0x20 + EV_KEY as u64, &mut touches);
    if !bit(&touches, BTN_GAMEPAD as usize) && !bit(&touches, BTN_JOYSTICK as usize) {
        return Ok(None);
    }
    let mut nom = [0u8; 128];
    let nom = if ioctl_lire(fd, 0x06, &mut nom) {
        String::from_utf8_lossy(nom.split(|b| *b == 0).next().unwrap_or(&[])).trim().to_string()
    } else {
        String::from("Manette")
    };
    let mut abs = [0u8; ABS_MAX / 8 + 1];
    ioctl_lire(fd, 0x20 + EV_ABS as u64, &mut abs);
    let mut plages = vec![None; ABS_MAX + 1];
    let mut axes = [0.0f64; 8];
    let mut m = Manette { fichier: None, chemin: chemin.to_string(), nom, plages: Vec::new(), boutons: HashSet::new(), derives: HashSet::new(), prec: HashSet::new(), axes: [0.0; 8], effet: None, vibre: false };
    for (code, plage) in plages.iter_mut().enumerate() {
        if !bit(&abs, code) {
            continue;
        }
        // struct input_absinfo : value, minimum, maximum, fuzz, flat, resolution (6 × i32).
        let mut info = [0u8; 24];
        if ioctl_lire(fd, 0x40 + code as u64, &mut info) {
            let i = |k: usize| i32::from_ne_bytes(info[4 * k..4 * k + 4].try_into().unwrap());
            *plage = Some(Plage { min: i(1), max: i(2) });
            if let Some(a) = axe_de_code(code as u16) {
                axes[indice_axe(a)] = normaliser(a, i(0), Plage { min: i(1), max: i(2) });
            }
        }
    }
    // Boutons déjà enfoncés au branchement.
    let mut etat = [0u8; KEY_MAX / 8 + 1];
    if ioctl_lire(fd, 0x18, &mut etat) {
        for code in 0..=KEY_MAX {
            if bit(&etat, code) {
                if let Some(b) = bouton_de_code(code as u16) {
                    m.boutons.insert(b);
                }
            }
        }
    }
    m.plages = plages;
    m.axes = axes;
    m.fichier = Some(f);
    deriver(&mut m);
    Ok(Some(m))
}

fn normaliser(a: Axe, v: i32, p: Plage) -> f64 {
    let etendue = (p.max - p.min) as f64;
    if etendue <= 0.0 {
        return 0.0;
    }
    let t = (v - p.min) as f64 / etendue;
    match a {
        Axe::GachetteG | Axe::GachetteD => t.clamp(0.0, 1.0),
        _ => (t * 2.0 - 1.0).clamp(-1.0, 1.0),
    }
}

/// Lit tous les événements en attente ; `false` si la manette est débranchée.
pub(super) fn lire(m: &mut Manette) -> bool {
    let Some(f) = &mut m.fichier else { return true };
    let taille = std::mem::size_of::<libc::input_event>();
    let mut buf = vec![0u8; taille * 64];
    loop {
        match f.read(&mut buf) {
            Ok(0) => return false,
            Ok(n) => {
                for ev in buf[..n].chunks_exact(taille) {
                    let e: libc::input_event = unsafe { std::ptr::read_unaligned(ev.as_ptr().cast()) };
                    match e.type_ {
                        EV_KEY => {
                            if let Some(b) = bouton_de_code(e.code) {
                                if e.value != 0 {
                                    m.boutons.insert(b);
                                } else {
                                    m.boutons.remove(&b);
                                }
                            }
                        }
                        EV_ABS => {
                            if let (Some(a), Some(Some(p))) = (axe_de_code(e.code), m.plages.get(e.code as usize)) {
                                m.axes[indice_axe(a)] = normaliser(a, e.value, *p);
                            }
                        }
                        EV_SYN if e.code == SYN_DROPPED => {}
                        _ => {}
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return true,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }
}

pub(super) fn examiner(e: &mut Etat) {
    e.dernier_examen = Some(Instant::now());
    let Ok(dossier) = std::fs::read_dir("/dev/input") else { return };
    let mut chemins: Vec<String> = dossier.filter_map(|d| d.ok())
        .map(|d| d.path().to_string_lossy().into_owned())
        .filter(|p| p.rsplit('/').next().is_some_and(|n| n.starts_with("event")))
        .collect();
    chemins.sort_by_key(|p| p.trim_start_matches("/dev/input/event").parse::<u32>().unwrap_or(u32::MAX));
    for c in chemins {
        if e.manettes.iter().flatten().any(|m| m.chemin == c) {
            continue;
        }
        match ouvrir(&c) {
            Ok(Some(m)) => {
                let place = e.manettes.iter().position(Option::is_none);
                match place {
                    Some(i) => e.manettes[i] = Some(m),
                    None => e.manettes.push(Some(m)),
                }
            }
            Ok(None) => {}
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                e.refus.get_or_insert_with(|| format!("accès refusé à {c} (ajoutez-vous au groupe « input »)"));
            }
            Err(_) => {}
        }
    }
}

pub(super) fn vibrer(m: &mut Manette, fort: f32, faible: f32, duree: f32) -> bool {
    let Some(f) = &mut m.fichier else { return false };
    let fd = f.as_raw_fd();
    let mut effet = FfEffet {
        type_: FF_RUMBLE,
        id: m.effet.unwrap_or(-1),
        direction: 0,
        declencheur: [0, 0],
        replay: [(duree * 1000.0).clamp(0.0, 65535.0) as u16, 0],
        #[cfg(target_pointer_width = "64")]
        u: [0; 4],
        #[cfg(not(target_pointer_width = "64"))]
        u: [0; 7],
    };
    // Union ff_rumble_effect : strong_magnitude, weak_magnitude (u16).
    let fort = (fort.clamp(0.0, 1.0) * 65535.0) as u16;
    let faible = (faible.clamp(0.0, 1.0) * 65535.0) as u16;
    unsafe {
        let p = std::ptr::addr_of_mut!(effet.u).cast::<u16>();
        *p = fort;
        *p.add(1) = faible;
    }
    let r = unsafe { libc::ioctl(fd, ioc(ECRIRE, 0x80, std::mem::size_of::<FfEffet>()) as _, &mut effet) };
    if r < 0 {
        return false;
    }
    m.effet = Some(effet.id);
    let mut ev: libc::input_event = unsafe { std::mem::zeroed() };
    ev.type_ = EV_FF;
    ev.code = effet.id as u16;
    ev.value = 1;
    let octets = unsafe { std::slice::from_raw_parts(std::ptr::addr_of!(ev).cast::<u8>(), std::mem::size_of::<libc::input_event>()) };
    let ok = f.write_all(octets).is_ok();
    m.vibre = ok;
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailles_du_noyau() {
        assert_eq!(std::mem::size_of::<libc::input_event>(), if cfg!(target_pointer_width = "64") { 24 } else { 16 });
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<FfEffet>(), 48);
        // EVIOCSFF = _IOW('E', 0x80, struct ff_effect) = 0x40304580 en 64 bits.
        #[cfg(target_pointer_width = "64")]
        assert_eq!(ioc(ECRIRE, 0x80, 48), 0x4030_4580);
        // EVIOCGNAME(128) = 0x80804506.
        assert_eq!(ioc(LIRE, 0x06, 128), 0x8080_4506);
    }

    #[test]
    fn normalisation() {
        let p = Plage { min: -32768, max: 32767 };
        assert!((normaliser(Axe::GaucheX, 32767, p) - 1.0).abs() < 1e-4);
        assert!((normaliser(Axe::GaucheX, -32768, p) + 1.0).abs() < 1e-4);
        assert_eq!(normaliser(Axe::GachetteG, 255, Plage { min: 0, max: 255 }), 1.0);
    }
}
