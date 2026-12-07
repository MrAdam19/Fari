//! Manettes de jeu, lues directement dans le noyau Linux (evdev,
//! `/dev/input/event*`) : aucune bibliothèque à installer. Branchement et
//! débranchement à chaud, sticks avec zone morte, gâchettes analogiques,
//! croix, vibration (moteurs fort et faible).
//!
//! Les noms des boutons suivent la position (disposition Xbox) : `a` en bas,
//! `b` à droite, `x` à gauche, `y` en haut — avec leurs équivalents `sud`,
//! `est`, `ouest`, `nord` et PlayStation `croix`, `rond`, `carre`, `triangle`.
//!
//! Il faut le droit de lire `/dev/input/event*` (groupe `input`, ou session
//! locale avec systemd-logind, le cas habituel). `manette_simuler` crée une
//! manette virtuelle pour essayer un jeu sans manette.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Instant;

use super::{liste, nombre_ou};
use crate::error::{FariError, FariResult};
use crate::value::Value;

pub const NOMS: &[&str] = &[
    "manettes", "manette_connectee", "manette_nom", "manette_bouton", "manette_appuye", "manette_relache",
    "manette_boutons", "manette_axe", "manette_stick", "manette_vibrer", "manette_simuler", "manette_zone_morte",
    "manette_diagnostic",
];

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

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Bouton {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    Select,
    Start,
    Guide,
    L3,
    R3,
    Haut,
    Bas,
    Gauche,
    Droite,
}

const TOUS: [Bouton; 17] = [
    Bouton::A, Bouton::B, Bouton::X, Bouton::Y, Bouton::Lb, Bouton::Rb, Bouton::Lt, Bouton::Rt, Bouton::Select,
    Bouton::Start, Bouton::Guide, Bouton::L3, Bouton::R3, Bouton::Haut, Bouton::Bas, Bouton::Gauche, Bouton::Droite,
];

fn nom_bouton(b: Bouton) -> &'static str {
    match b {
        Bouton::A => "a",
        Bouton::B => "b",
        Bouton::X => "x",
        Bouton::Y => "y",
        Bouton::Lb => "lb",
        Bouton::Rb => "rb",
        Bouton::Lt => "lt",
        Bouton::Rt => "rt",
        Bouton::Select => "select",
        Bouton::Start => "start",
        Bouton::Guide => "guide",
        Bouton::L3 => "l3",
        Bouton::R3 => "r3",
        Bouton::Haut => "haut",
        Bouton::Bas => "bas",
        Bouton::Gauche => "gauche",
        Bouton::Droite => "droite",
    }
}

fn bouton(nom: &str) -> Option<Bouton> {
    Some(match super::couleur::normaliser_nom(nom).as_str() {
        "a" | "sud" | "croix" | "cross" | "south" => Bouton::A,
        "b" | "est" | "rond" | "cercle" | "circle" | "east" => Bouton::B,
        "x" | "ouest" | "carre" | "square" | "west" => Bouton::X,
        "y" | "nord" | "triangle" | "north" => Bouton::Y,
        "lb" | "l1" | "l" | "epaule_gauche" | "bouton_gauche" => Bouton::Lb,
        "rb" | "r1" | "r" | "epaule_droite" | "bouton_droit" => Bouton::Rb,
        "lt" | "l2" | "zl" | "gachette_gauche" => Bouton::Lt,
        "rt" | "r2" | "zr" | "gachette_droite" => Bouton::Rt,
        "select" | "retour" | "back" | "partage" | "share" | "moins" | "vue" | "view" => Bouton::Select,
        "start" | "menu" | "options" | "plus" | "pause" => Bouton::Start,
        "guide" | "accueil" | "home" | "ps" | "xbox" | "mode" => Bouton::Guide,
        "l3" | "stick_gauche" | "clic_gauche" | "thumbl" => Bouton::L3,
        "r3" | "stick_droit" | "clic_droit" | "thumbr" => Bouton::R3,
        "haut" | "croix_haut" | "up" => Bouton::Haut,
        "bas" | "croix_bas" | "down" => Bouton::Bas,
        "gauche" | "croix_gauche" | "left" => Bouton::Gauche,
        "droite" | "croix_droite" | "right" => Bouton::Droite,
        _ => return None,
    })
}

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Axe {
    GaucheX,
    GaucheY,
    DroiteX,
    DroiteY,
    GachetteG,
    GachetteD,
    CroixX,
    CroixY,
}

fn axe(nom: &str) -> Option<Axe> {
    Some(match super::couleur::normaliser_nom(nom).as_str() {
        "gauche_x" | "stick_gauche_x" | "lx" => Axe::GaucheX,
        "gauche_y" | "stick_gauche_y" | "ly" => Axe::GaucheY,
        "droite_x" | "droit_x" | "stick_droit_x" | "rx" => Axe::DroiteX,
        "droite_y" | "droit_y" | "stick_droit_y" | "ry" => Axe::DroiteY,
        "gachette_gauche" | "lt" | "l2" | "zl" => Axe::GachetteG,
        "gachette_droite" | "rt" | "r2" | "zr" => Axe::GachetteD,
        "croix_x" | "dpad_x" => Axe::CroixX,
        "croix_y" | "dpad_y" => Axe::CroixY,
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

fn indice_axe(a: Axe) -> usize {
    a as usize
}

#[derive(Clone, Copy, Default)]
struct Plage {
    min: i32,
    max: i32,
}

struct Manette {
    fichier: Option<File>,
    chemin: String,
    nom: String,
    plages: Vec<Option<Plage>>,
    boutons: HashSet<Bouton>,
    /// Boutons tenus par la croix analogique (chapeau) ou les gâchettes.
    derives: HashSet<Bouton>,
    prec: HashSet<Bouton>,
    axes: [f64; 8],
    effet: Option<i16>,
    vibre: bool,
}

impl Manette {
    fn tenus(&self) -> HashSet<Bouton> {
        self.boutons.union(&self.derives).copied().collect()
    }
}

struct Etat {
    manettes: Vec<Option<Manette>>,
    dernier_examen: Option<Instant>,
    zone_morte: f64,
    refus: Option<String>,
}

thread_local! {
    static ETAT: RefCell<Etat> = const { RefCell::new(Etat { manettes: Vec::new(), dernier_examen: None, zone_morte: 0.15, refus: None }) };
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

/// Croix analogique et gâchettes vues aussi comme boutons.
fn deriver(m: &mut Manette) {
    m.derives.clear();
    let a = m.axes;
    let paires = [
        (a[indice_axe(Axe::CroixY)] < -0.5, Bouton::Haut),
        (a[indice_axe(Axe::CroixY)] > 0.5, Bouton::Bas),
        (a[indice_axe(Axe::CroixX)] < -0.5, Bouton::Gauche),
        (a[indice_axe(Axe::CroixX)] > 0.5, Bouton::Droite),
        (a[indice_axe(Axe::GachetteG)] > 0.5, Bouton::Lt),
        (a[indice_axe(Axe::GachetteD)] > 0.5, Bouton::Rt),
    ];
    for (oui, b) in paires {
        if oui {
            m.derives.insert(b);
        }
    }
}

/// Lit tous les événements en attente ; `false` si la manette est débranchée.
fn lire(m: &mut Manette) -> bool {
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

fn examiner(e: &mut Etat) {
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

/// Une fois par image (`jeu_image`) : nouveaux états, branchements.
pub fn mettre_a_jour() {
    ETAT.with(|e| {
        let mut e = e.borrow_mut();
        if e.dernier_examen.is_none_or(|t| t.elapsed().as_secs_f32() > 1.0) {
            examiner(&mut e);
        }
        for place in e.manettes.iter_mut() {
            let Some(m) = place else { continue };
            m.prec = m.tenus();
            if !lire(m) {
                *place = None;
                continue;
            }
            deriver(m);
        }
    });
}

fn premiere_fois(e: &mut Etat) {
    if e.dernier_examen.is_none() {
        examiner(e);
        for m in e.manettes.iter_mut().flatten() {
            lire(m);
            deriver(m);
            m.prec = m.tenus();
        }
    }
}

fn vibrer(m: &mut Manette, fort: f32, faible: f32, duree: f32) -> bool {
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

fn numero(args: &[Value], i: usize) -> usize {
    (nombre_ou(args, i, 1.0).max(1.0) as usize) - 1
}

pub fn appeler(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    ETAT.with(|e| {
        let mut e = e.borrow_mut();
        premiere_fois(&mut e);
        let zm = e.zone_morte;
        let err_bouton = |v: &Value| FariError::at(format!("{nom} : bouton « {} » inconnu — a, b, x, y, lb, rb, lt, rt, select, start, guide, l3, r3, haut, bas, gauche, droite.", v.to_display()), line);
        let err_axe = |v: &Value| FariError::at(format!("{nom} : axe « {} » inconnu — gauche_x, gauche_y, droite_x, droite_y, gachette_gauche, gachette_droite, croix_x, croix_y.", v.to_display()), line);
        match nom {
            "manette_diagnostic" => Ok(match diagnostic_de(&e) {
                Some(t) => Value::Str(t),
                None => Value::Null,
            }),
            "manettes" => Ok(liste(e.manettes.iter().enumerate().filter(|(_, m)| m.is_some()).map(|(i, _)| Value::Int(i as i64 + 1)).collect())),
            "manette_connectee" => Ok(Value::Bool(e.manettes.get(numero(args, 0)).is_some_and(Option::is_some))),
            "manette_nom" => Ok(e.manettes.get(numero(args, 0)).and_then(|m| m.as_ref()).map(|m| Value::Str(m.nom.clone())).unwrap_or(Value::Null)),
            "manette_bouton" | "manette_appuye" | "manette_relache" => {
                let v = args.first().cloned().unwrap_or(Value::Null);
                let b = bouton(&v.to_display()).ok_or_else(|| err_bouton(&v))?;
                let Some(Some(m)) = e.manettes.get(numero(args, 1)) else { return Ok(Value::Bool(false)) };
                let t = m.tenus();
                Ok(Value::Bool(match nom {
                    "manette_bouton" => t.contains(&b),
                    "manette_appuye" => t.contains(&b) && !m.prec.contains(&b),
                    _ => !t.contains(&b) && m.prec.contains(&b),
                }))
            }
            "manette_boutons" => {
                let Some(Some(m)) = e.manettes.get(numero(args, 0)) else { return Ok(liste(vec![])) };
                let t = m.tenus();
                Ok(liste(TOUS.iter().filter(|b| t.contains(b)).map(|b| Value::Str(nom_bouton(*b).into())).collect()))
            }
            "manette_axe" => {
                let v = args.first().cloned().unwrap_or(Value::Null);
                let a = axe(&v.to_display()).ok_or_else(|| err_axe(&v))?;
                let Some(Some(m)) = e.manettes.get(numero(args, 1)) else { return Ok(Value::Float(0.0)) };
                let x = m.axes[indice_axe(a)];
                let x = match a {
                    Axe::GachetteG | Axe::GachetteD | Axe::CroixX | Axe::CroixY => x,
                    _ if x.abs() < zm => 0.0,
                    _ => x.signum() * (x.abs() - zm) / (1.0 - zm),
                };
                Ok(Value::Float(x))
            }
            "manette_stick" => {
                // manette_stick("gauche"|"droite", n) → [x, y], zone morte ronde.
                let cote = super::couleur::normaliser_nom(&args.first().map(Value::to_display).unwrap_or_else(|| "gauche".into()));
                let (ax, ay) = match cote.as_str() {
                    "gauche" | "g" | "left" => (Axe::GaucheX, Axe::GaucheY),
                    "droite" | "droit" | "d" | "right" => (Axe::DroiteX, Axe::DroiteY),
                    "croix" | "dpad" => (Axe::CroixX, Axe::CroixY),
                    _ => return Err(FariError::at(format!("{nom} : « gauche », « droite » ou « croix » attendu."), line)),
                };
                let Some(Some(m)) = e.manettes.get(numero(args, 1)) else { return Ok(liste(vec![Value::Float(0.0), Value::Float(0.0)])) };
                let (x, y) = (m.axes[indice_axe(ax)], m.axes[indice_axe(ay)]);
                let l = (x * x + y * y).sqrt();
                let (x, y) = if ax == Axe::CroixX {
                    (x, y)
                } else if l < zm {
                    (0.0, 0.0)
                } else {
                    let k = ((l - zm) / (1.0 - zm)).min(1.0) / l;
                    (x * k, y * k)
                };
                Ok(liste(vec![Value::Float(x), Value::Float(y)]))
            }
            "manette_zone_morte" => {
                if let Some(z) = args.first().and_then(Value::to_number) {
                    e.zone_morte = z.clamp(0.0, 0.9);
                }
                Ok(Value::Float(e.zone_morte))
            }
            "manette_vibrer" => {
                // manette_vibrer(force=0.5, duree=0.2, n=1, force_faible=force) → vrai si la manette vibre.
                let fort = nombre_ou(args, 0, 0.5) as f32;
                let duree = nombre_ou(args, 1, 0.2) as f32;
                let faible = nombre_ou(args, 3, fort as f64) as f32;
                let Some(Some(m)) = e.manettes.get_mut(numero(args, 2)) else { return Ok(Value::Bool(false)) };
                Ok(Value::Bool(vibrer(m, fort, faible, duree)))
            }
            "manette_simuler" => {
                // manette_simuler(bouton_ou_axe, valeur, n=1) : manette virtuelle (tests, démos).
                let n = numero(args, 2);
                while e.manettes.len() <= n {
                    e.manettes.push(None);
                }
                let m = e.manettes[n].get_or_insert_with(|| Manette {
                    fichier: None, chemin: format!("virtuelle:{}", n + 1), nom: "Manette simulée".into(), plages: Vec::new(),
                    boutons: HashSet::new(), derives: HashSet::new(), prec: HashSet::new(), axes: [0.0; 8], effet: None, vibre: false,
                });
                let quoi = args.first().cloned().unwrap_or(Value::Null);
                let valeur = args.get(1).cloned().unwrap_or(Value::Bool(true));
                if let Some(a) = axe(&quoi.to_display()).filter(|_| valeur.to_number().is_some() && !matches!(valeur, Value::Bool(_))) {
                    m.axes[indice_axe(a)] = valeur.to_number().unwrap_or(0.0).clamp(-1.0, 1.0);
                    deriver(m);
                } else if let Some(b) = bouton(&quoi.to_display()) {
                    if valeur.is_truthy() {
                        m.boutons.insert(b);
                    } else {
                        m.boutons.remove(&b);
                    }
                } else if matches!(quoi, Value::Null) || quoi.to_display() == "debrancher" {
                    e.manettes[n] = None;
                } else {
                    return Err(err_bouton(&quoi));
                }
                Ok(Value::Null)
            }
            _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
        }
    })
}

/// Pourquoi aucune manette n'est lisible (`manette_diagnostic()`), ou rien si
/// au moins une est branchée.
fn diagnostic_de(e: &Etat) -> Option<String> {
    if e.manettes.iter().any(Option::is_some) {
        return None;
    }
    if let Some(r) = &e.refus {
        return Some(r.clone());
    }
    if !std::path::Path::new("/dev/input").is_dir() {
        return Some("/dev/input est absent : ce système ne donne pas accès aux périphériques d'entrée".into());
    }
    Some("aucune manette trouvée dans /dev/input (branchée et allumée ?)".into())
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
    fn noms_et_normalisation() {
        assert_eq!(bouton("Croix"), Some(Bouton::A));
        assert_eq!(bouton("L1"), Some(Bouton::Lb));
        assert_eq!(bouton("gâchette droite"), Some(Bouton::Rt));
        assert_eq!(axe("droite_y"), Some(Axe::DroiteY));
        let p = Plage { min: -32768, max: 32767 };
        assert!((normaliser(Axe::GaucheX, 32767, p) - 1.0).abs() < 1e-4);
        assert!((normaliser(Axe::GaucheX, -32768, p) + 1.0).abs() < 1e-4);
        assert_eq!(normaliser(Axe::GachetteG, 255, Plage { min: 0, max: 255 }), 1.0);
    }
}
