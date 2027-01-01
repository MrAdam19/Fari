//! Port série (USB-série d'une carte Arduino, d'un module GPS, d'un
//! multimètre…) par les appels du système (termios), sans libudev : les
//! ports se trouvent dans `/sys/class/tty`.
//!
//! Linux seulement : ailleurs, [`Port::ouvrir`] le dit et [`ports`] est vide.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

use crate::error::linux_seulement;

/// Vitesses permises (bauds) et leurs constantes termios. Au-delà de 230 400,
/// les constantes n'existent pas sur tous les systèmes.
const VITESSES: &[(u32, libc::speed_t)] = &[
    (300, libc::B300),
    (600, libc::B600),
    (1200, libc::B1200),
    (2400, libc::B2400),
    (4800, libc::B4800),
    (9600, libc::B9600),
    (19200, libc::B19200),
    (38400, libc::B38400),
    (57600, libc::B57600),
    (115200, libc::B115200),
    (230400, libc::B230400),
    #[cfg(target_os = "linux")]
    (460800, libc::B460800),
    #[cfg(target_os = "linux")]
    (500000, libc::B500000),
    #[cfg(target_os = "linux")]
    (921600, libc::B921600),
    #[cfg(target_os = "linux")]
    (1000000, libc::B1000000),
    #[cfg(target_os = "linux")]
    (2000000, libc::B2000000),
];

pub fn vitesses() -> Vec<u32> {
    VITESSES.iter().map(|v| v.0).collect()
}

fn erreur_os(quoi: &str) -> String {
    let e = std::io::Error::last_os_error();
    match e.raw_os_error() {
        Some(libc::EACCES) => format!("{quoi} : accès refusé — ajouter l'utilisateur au groupe « dialout » (sudo usermod -aG dialout $USER, puis se reconnecter)"),
        Some(libc::ENOENT) => format!("{quoi} : ce port n'existe pas (carte débranchée ?)"),
        Some(libc::EBUSY) => format!("{quoi} : port déjà utilisé par un autre programme (moniteur série de l'IDE Arduino ?)"),
        _ => format!("{quoi} : {e}"),
    }
}

/// Port série ouvert, en mode brut (8 bits, sans parité, un bit d'arrêt).
#[derive(Debug)]
pub struct Port {
    fd: OwnedFd,
    pub chemin: String,
    pub vitesse: u32,
    tampon: Vec<u8>,
}

impl Port {
    pub fn ouvrir(chemin: &str, vitesse: u32) -> Result<Port, String> {
        linux_seulement()?;
        let b = VITESSES.iter().find(|v| v.0 == vitesse).map(|v| v.1).ok_or_else(|| {
            format!("vitesse {vitesse} non prise en charge ({})", vitesses().iter().map(u32::to_string).collect::<Vec<_>>().join(", "))
        })?;
        let c = std::ffi::CString::new(chemin).map_err(|_| "chemin invalide".to_string())?;
        // SAFETY : chemin terminé par un zéro ; le descripteur rendu est possédé ici.
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(erreur_os(chemin));
        }
        // SAFETY : fd vient d'être ouvert et n'appartient qu'à nous.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut t = std::mem::MaybeUninit::<libc::termios>::uninit();
        // SAFETY : tcgetattr remplit la structure quand il réussit.
        if unsafe { libc::tcgetattr(fd.as_raw_fd(), t.as_mut_ptr()) } != 0 {
            return Err(format!("{chemin} : ce n'est pas un port série ({})", std::io::Error::last_os_error()));
        }
        // SAFETY : initialisée par tcgetattr.
        let mut t = unsafe { t.assume_init() };
        // SAFETY : structure valide.
        unsafe {
            libc::cfmakeraw(&mut t);
            libc::cfsetispeed(&mut t, b);
            libc::cfsetospeed(&mut t, b);
        }
        t.c_cflag |= libc::CLOCAL | libc::CREAD;
        t.c_cflag &= !(libc::CRTSCTS | libc::CSTOPB | libc::PARENB);
        t.c_cc[libc::VMIN] = 0;
        t.c_cc[libc::VTIME] = 0;
        // SAFETY : fd ouvert, structure valide.
        if unsafe { libc::tcsetattr(fd.as_raw_fd(), libc::TCSANOW, &t) } != 0 {
            return Err(erreur_os(chemin));
        }
        // Ce qui attendait avant l'ouverture n'est pas pour nous.
        // SAFETY : fd ouvert.
        unsafe { libc::tcflush(fd.as_raw_fd(), libc::TCIFLUSH) };
        Ok(Port { fd, chemin: chemin.to_string(), vitesse, tampon: Vec::new() })
    }

    /// Un second descripteur sur le même port (lecture dans un fil).
    pub fn dupliquer(&self) -> Result<Port, String> {
        let fd = self.fd.try_clone().map_err(|e| format!("{} : {e}", self.chemin))?;
        Ok(Port { fd, chemin: self.chemin.clone(), vitesse: self.vitesse, tampon: Vec::new() })
    }

    /// Attend des octets au plus `delai` ; rend ceux lus (vide : rien n'est venu).
    pub fn lire_octets(&mut self, delai: Duration) -> Result<Vec<u8>, String> {
        if !self.tampon.is_empty() {
            return Ok(std::mem::take(&mut self.tampon));
        }
        self.remplir(delai)?;
        Ok(std::mem::take(&mut self.tampon))
    }

    /// Lit ce qui arrive pendant au plus `delai` (ajouté au tampon).
    fn remplir(&mut self, delai: Duration) -> Result<bool, String> {
        let mut p = libc::pollfd { fd: self.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ms = delai.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY : un pollfd valide.
        let n = unsafe { libc::poll(&mut p, 1, ms) };
        if n < 0 {
            let e = std::io::Error::last_os_error();
            return if e.kind() == std::io::ErrorKind::Interrupted { Ok(false) } else { Err(format!("{} : {e}", self.chemin)) };
        }
        if n == 0 {
            return Ok(false);
        }
        if p.revents & (libc::POLLERR | libc::POLLNVAL) != 0 || (p.revents & libc::POLLHUP != 0 && p.revents & libc::POLLIN == 0) {
            return Err(format!("{} : port fermé (carte débranchée ?)", self.chemin));
        }
        let mut buf = [0u8; 4096];
        // SAFETY : tampon de 4096 octets.
        let lu = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
        if lu < 0 {
            let e = std::io::Error::last_os_error();
            return match e.kind() {
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted => Ok(false),
                _ => Err(format!("{} : {e}", self.chemin)),
            };
        }
        if lu == 0 {
            return Err(format!("{} : port fermé (carte débranchée ?)", self.chemin));
        }
        self.tampon.extend_from_slice(&buf[..lu as usize]);
        Ok(true)
    }

    /// Une ligne complète (sans `\r\n`), ou `None` si aucune n'est venue à temps.
    pub fn lire_ligne(&mut self, delai: Duration) -> Result<Option<String>, String> {
        let fin = Instant::now() + delai;
        loop {
            if let Some(k) = self.tampon.iter().position(|b| *b == b'\n') {
                let ligne: Vec<u8> = self.tampon.drain(..=k).collect();
                let texte = String::from_utf8_lossy(&ligne);
                return Ok(Some(texte.trim_end_matches(['\n', '\r']).to_string()));
            }
            let reste = fin.saturating_duration_since(Instant::now());
            if reste.is_zero() {
                if !self.remplir(Duration::ZERO)? {
                    return Ok(None);
                }
                continue;
            }
            self.remplir(reste.min(Duration::from_millis(50)))?;
            if crate::interruption::demandee() {
                return Ok(None);
            }
        }
    }

    /// Lignes déjà arrivées (sans attendre plus que `delai`).
    pub fn lignes_disponibles(&mut self, delai: Duration) -> Result<Vec<String>, String> {
        self.remplir(delai)?;
        while self.remplir(Duration::ZERO)? {}
        let mut v = Vec::new();
        while let Some(k) = self.tampon.iter().position(|b| *b == b'\n') {
            let ligne: Vec<u8> = self.tampon.drain(..=k).collect();
            v.push(String::from_utf8_lossy(&ligne).trim_end_matches(['\n', '\r']).to_string());
        }
        Ok(v)
    }

    pub fn ecrire(&mut self, octets: &[u8]) -> Result<(), String> {
        let mut fait = 0;
        let debut = Instant::now();
        while fait < octets.len() {
            // SAFETY : tranche valide.
            let n = unsafe { libc::write(self.fd.as_raw_fd(), octets[fait..].as_ptr().cast(), octets.len() - fait) };
            if n < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::Interrupted {
                    if debut.elapsed() > Duration::from_secs(5) {
                        return Err(format!("{} : écriture bloquée", self.chemin));
                    }
                    let mut p = libc::pollfd { fd: self.fd.as_raw_fd(), events: libc::POLLOUT, revents: 0 };
                    // SAFETY : un pollfd valide.
                    unsafe { libc::poll(&mut p, 1, 100) };
                    continue;
                }
                return Err(format!("{} : {e}", self.chemin));
            }
            fait += n as usize;
        }
        Ok(())
    }

    /// Jette ce qui attend d'être lu.
    pub fn vider(&mut self) {
        self.tampon.clear();
        // SAFETY : fd ouvert.
        unsafe { libc::tcflush(self.fd.as_raw_fd(), libc::TCIFLUSH) };
    }
}

// ─── Liste des ports ─────────────────────────────────────────────────────

/// Un port série du système et ce que l'on sait de l'appareil branché.
#[derive(Debug, Clone, Default)]
pub struct InfoPort {
    pub chemin: String,
    pub pilote: String,
    pub usb: bool,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub fabricant: String,
    pub produit: String,
    pub numero_serie: String,
}

impl InfoPort {
    /// Carte probablement Arduino (ou compatible : CH340, FTDI, CP210x, RP2040…).
    pub fn arduino(&self) -> bool {
        matches!(self.vid, Some(0x2341 | 0x2a03 | 0x1b4f | 0x239a | 0x2e8a | 0x1a86 | 0x0403 | 0x10c4 | 0x303a))
            || self.produit.to_lowercase().contains("arduino")
            || self.fabricant.to_lowercase().contains("arduino")
    }

    pub fn description(&self) -> String {
        let mut d = match (self.fabricant.is_empty(), self.produit.is_empty()) {
            (false, false) => format!("{} {}", self.fabricant, self.produit),
            (true, false) => self.produit.clone(),
            (false, true) => self.fabricant.clone(),
            (true, true) => String::new(),
        };
        if d.is_empty() {
            d = match self.pilote.as_str() {
                "ch341" | "ch341-uart" => "adaptateur USB-série CH340".into(),
                "ftdi_sio" => "adaptateur USB-série FTDI".into(),
                "cp210x" => "adaptateur USB-série CP210x".into(),
                "cdc_acm" => "appareil USB (CDC ACM)".into(),
                "" => "port série".into(),
                p => format!("port série ({p})"),
            };
        }
        d
    }
}

fn lire_sys(chemin: &std::path::Path) -> String {
    std::fs::read_to_string(chemin).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Ports série présents (USB, ACM, cartes à UART), du plus probable au moins.
pub fn ports() -> Vec<InfoPort> {
    let mut v = Vec::new();
    let Ok(rep) = std::fs::read_dir("/sys/class/tty") else { return v };
    for e in rep.flatten() {
        let nom = e.file_name().to_string_lossy().to_string();
        let base = e.path();
        let appareil = base.join("device");
        if !appareil.exists() {
            continue;
        }
        let connu = ["ttyUSB", "ttyACM", "ttyAMA", "ttyTHS", "ttyXRUSB", "rfcomm", "ttyGS", "ttyS"].iter().any(|p| nom.starts_with(p));
        if !connu {
            continue;
        }
        // Les ttyS sans UART réel (type 0) ne sont que des places vides.
        if nom.starts_with("ttyS") && lire_sys(&base.join("type")) == "0" {
            continue;
        }
        let mut info = InfoPort { chemin: format!("/dev/{nom}"), ..Default::default() };
        info.pilote = std::fs::read_link(appareil.join("driver")).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
        // Remonter jusqu'à l'appareil USB (le dossier qui a idVendor).
        if let Ok(mut d) = std::fs::canonicalize(&appareil) {
            for _ in 0..5 {
                if d.join("idVendor").exists() {
                    info.usb = true;
                    info.vid = u16::from_str_radix(&lire_sys(&d.join("idVendor")), 16).ok();
                    info.pid = u16::from_str_radix(&lire_sys(&d.join("idProduct")), 16).ok();
                    info.fabricant = lire_sys(&d.join("manufacturer"));
                    info.produit = lire_sys(&d.join("product"));
                    info.numero_serie = lire_sys(&d.join("serial"));
                    break;
                }
                if !d.pop() {
                    break;
                }
            }
        }
        v.push(info);
    }
    v.sort_by_key(|p| (!p.arduino(), !p.usb, p.chemin.clone()));
    v
}

// ─── Pseudo-terminaux (essais) ───────────────────────────────────────────

/// Paire maître / esclave : le maître joue l'appareil, l'esclave s'ouvre
/// comme un port série. Sous Linux seulement, comme les ports série de Fari.
#[cfg(all(test, target_os = "linux"))]
pub fn pseudo_terminal() -> (std::fs::File, String) {
    // SAFETY : appels POSIX standard ; le descripteur maître est possédé par le File.
    unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0);
        assert_eq!(libc::grantpt(m), 0);
        assert_eq!(libc::unlockpt(m), 0);
        let mut nom = [0 as libc::c_char; 128];
        assert_eq!(libc::ptsname_r(m, nom.as_mut_ptr(), nom.len()), 0);
        let chemin = std::ffi::CStr::from_ptr(nom.as_ptr()).to_string_lossy().to_string();
        // Le maître en mode brut aussi (pas d'écho, pas de traduction de fin de ligne).
        let mut t = std::mem::zeroed::<libc::termios>();
        libc::tcgetattr(m, &mut t);
        libc::cfmakeraw(&mut t);
        libc::tcsetattr(m, libc::TCSANOW, &t);
        (std::fs::File::from_raw_fd(m), chemin)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn lignes_par_un_pseudo_terminal() {
        let (mut maitre, chemin) = pseudo_terminal();
        let mut p = Port::ouvrir(&chemin, 115200).unwrap();
        maitre.write_all(b"T=23.5\r\n12;").unwrap();
        assert_eq!(p.lire_ligne(Duration::from_secs(2)).unwrap().as_deref(), Some("T=23.5"));
        // Ligne incomplète : rien, puis la suite arrive.
        assert_eq!(p.lire_ligne(Duration::from_millis(100)).unwrap(), None);
        maitre.write_all(b"13\n1\n2\n").unwrap();
        assert_eq!(p.lire_ligne(Duration::from_secs(2)).unwrap().as_deref(), Some("12;13"));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(p.lignes_disponibles(Duration::from_millis(100)).unwrap(), ["1", "2"]);
        // Écriture vers l'appareil.
        p.ecrire(b"LED 1\n").unwrap();
        let mut buf = [0u8; 6];
        maitre.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"LED 1\n");
        assert!(Port::ouvrir(&chemin, 1234).unwrap_err().contains("vitesse 1234"));
        assert!(Port::ouvrir("/dev/ttyINEXISTANT", 9600).unwrap_err().contains("n'existe pas"));
    }
}
