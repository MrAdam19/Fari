//! Sortie PulseAudio / PipeWire en Rust, sans libpulse : Fari parle
//! lui-même le protocole natif de PulseAudio (bibliothèque `pulseaudio`),
//! que PipeWire comprend aussi (pipewire-pulse).
//!
//! Le serveur donne la cadence : il demande des octets (`Request`) au fur
//! et à mesure qu'il joue ; `ecrire` attend ces demandes, comme le faisait
//! `pa_simple_write`. Environ 40 ms d'avance dans le serveur.

use std::io::{BufReader, Cursor, Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use pulseaudio::protocol as pa;

use super::son::{Sortie, TAUX};

/// Délai au-delà duquel le serveur est considéré comme perdu.
const DELAI: Duration = Duration::from_secs(2);
/// Plus gros message accepté (un message normal fait moins de 1 Kio).
const MESSAGE_MAX: u32 = 16 << 20;
/// Taille d'un cookie d'authentification PulseAudio.
const COOKIE: usize = 256;

pub(super) trait Lien: Read + Write + Send {}
impl<T: Read + Write + Send> Lien for T {}

#[derive(Debug, PartialEq)]
enum Adresse {
    Unix(PathBuf),
    Tcp(String),
}

/// Où chercher le serveur, comme libpulse : `PULSE_SERVER` s'il est donné
/// (adresses séparées par des espaces), sinon les prises habituelles.
fn adresses(serveur: Option<&str>, runtime: Option<&str>, xdg: Option<&str>, uid: u32) -> Vec<Adresse> {
    if let Some(s) = serveur.filter(|s| !s.trim().is_empty()) {
        return s
            .split_whitespace()
            .map(|a| {
                // « {machine}adresse » : la machine ne sert qu'à libpulse.
                let a = if a.starts_with('{') { a.split_once('}').map_or(a, |(_, r)| r) } else { a };
                if let Some(chemin) = a.strip_prefix("unix:") {
                    Adresse::Unix(PathBuf::from(chemin))
                } else if a.starts_with('/') {
                    Adresse::Unix(PathBuf::from(a))
                } else {
                    let hote = ["tcp4:", "tcp6:", "tcp:"].iter().find_map(|p| a.strip_prefix(p)).unwrap_or(a);
                    // Port 4713 par défaut (« hote », « [::1] »).
                    let avec_port = if hote.ends_with(']') || !hote.contains(':') { format!("{hote}:4713") } else { hote.to_string() };
                    Adresse::Tcp(avec_port)
                }
            })
            .collect();
    }
    let mut v = Vec::new();
    if let Some(r) = runtime.filter(|r| !r.is_empty()) {
        v.push(Adresse::Unix(PathBuf::from(r).join("native")));
    }
    if let Some(x) = xdg.filter(|x| !x.is_empty()) {
        v.push(Adresse::Unix(PathBuf::from(x).join("pulse/native")));
    }
    let utilisateur = Adresse::Unix(PathBuf::from(format!("/run/user/{uid}/pulse/native")));
    if !v.contains(&utilisateur) {
        v.push(utilisateur);
    }
    // Serveur du système (mode « system-wide »).
    v.push(Adresse::Unix(PathBuf::from("/var/run/pulse/native")));
    v
}

fn connecter(a: &Adresse) -> Result<Box<dyn Lien>, String> {
    match a {
        Adresse::Unix(chemin) => {
            let s = UnixStream::connect(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
            s.set_read_timeout(Some(DELAI)).ok();
            s.set_write_timeout(Some(DELAI)).ok();
            Ok(Box::new(s))
        }
        Adresse::Tcp(hote) => {
            use std::net::ToSocketAddrs;
            let mut derniere = format!("{hote} : adresse introuvable");
            for adr in hote.to_socket_addrs().map_err(|e| format!("{hote} : {e}"))? {
                match TcpStream::connect_timeout(&adr, DELAI) {
                    Ok(s) => {
                        s.set_read_timeout(Some(DELAI)).ok();
                        s.set_write_timeout(Some(DELAI)).ok();
                        s.set_nodelay(true).ok();
                        return Ok(Box::new(s));
                    }
                    Err(e) => derniere = format!("{hote} : {e}"),
                }
            }
            Err(derniere)
        }
    }
}

/// Le cookie d'authentification (PulseAudio le demande ; PipeWire l'ignore).
/// Sans cookie lisible, 256 zéros, comme libpulse.
fn cookie() -> Vec<u8> {
    let maison = std::env::var_os("HOME").map(PathBuf::from);
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| maison.as_ref().map(|m| m.join(".config")));
    let chemins = std::env::var_os("PULSE_COOKIE")
        .map(PathBuf::from)
        .into_iter()
        .chain(config.map(|c| c.join("pulse/cookie")))
        .chain(maison.map(|m| m.join(".pulse-cookie")));
    for c in chemins {
        if let Ok(o) = std::fs::read(&c) {
            if o.len() >= COOKIE {
                return o[..COOKIE].to_vec();
            }
        }
    }
    vec![0; COOKIE]
}

fn erreur(e: pa::ProtocolError) -> String {
    match e {
        pa::ProtocolError::Io(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
            "le serveur ne répond plus".to_string()
        }
        pa::ProtocolError::Io(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => "le serveur a fermé la connexion".to_string(),
        pa::ProtocolError::ServerError(e) => format!("refusé par le serveur ({e:?})"),
        e => e.to_string(),
    }
}

pub(super) struct Pulse {
    lien: BufReader<Box<dyn Lien>>,
    version: u16,
    canal: u32,
    /// Octets que le serveur attend encore.
    demande: usize,
    octets: Vec<u8>,
}

impl Pulse {
    pub(super) fn ouvrir() -> Result<Pulse, String> {
        let liste = adresses(
            std::env::var("PULSE_SERVER").ok().as_deref(),
            std::env::var("PULSE_RUNTIME_PATH").ok().as_deref(),
            std::env::var("XDG_RUNTIME_DIR").ok().as_deref(),
            // SAFETY: getuid ne peut pas échouer.
            unsafe { libc::getuid() },
        );
        let mut erreurs = Vec::new();
        for a in &liste {
            // Une prise absente n'est pas une erreur à signaler.
            if let Adresse::Unix(c) = a {
                if !c.exists() {
                    continue;
                }
            }
            match connecter(a).and_then(|l| Pulse::sur(l, cookie())) {
                Ok(p) => return Ok(p),
                Err(e) => erreurs.push(e),
            }
        }
        if erreurs.is_empty() {
            Err("pas de serveur (aucune prise pulse/native)".into())
        } else {
            Err(erreurs.join(" ; "))
        }
    }

    /// Ouvre le flux de lecture sur une connexion établie.
    pub(super) fn sur(lien: Box<dyn Lien>, cookie: Vec<u8>) -> Result<Pulse, String> {
        let mut lien = BufReader::new(lien);
        let auth = pa::AuthParams { version: pa::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        pa::write_command_message(lien.get_mut(), 0, &pa::Command::Auth(auth), pa::MAX_VERSION).map_err(erreur)?;
        let (_, r) = pa::read_reply_message::<pa::AuthReply>(&mut lien, pa::MAX_VERSION).map_err(erreur)?;
        let version = pa::MAX_VERSION.min(r.version);

        let mut client = pa::Props::new();
        client.set(pa::Prop::ApplicationName, c"Fari");
        client.set(pa::Prop::ApplicationProcessBinary, c"fari");
        pa::write_command_message(lien.get_mut(), 1, &pa::Command::SetClientName(client), version).map_err(erreur)?;
        pa::read_reply_message::<pa::SetClientNameReply>(&mut lien, version).map_err(erreur)?;

        let mut props = pa::Props::new();
        props.set(pa::Prop::MediaName, c"jeu");
        props.set(pa::Prop::MediaRole, c"game");
        // Octets de 40 ms en f32 stéréo.
        let avance = (TAUX as f32 * 0.04) as u32 * 8;
        let params = pa::PlaybackStreamParams {
            sample_spec: pa::SampleSpec { format: pa::SampleFormat::Float32Le, channels: 2, sample_rate: TAUX },
            channel_map: pa::ChannelMap::stereo(),
            buffer_attr: pa::stream::BufferAttr { target_length: avance, ..Default::default() },
            props,
            flags: pa::stream::StreamFlags { adjust_latency: true, ..Default::default() },
            ..Default::default()
        };
        pa::write_command_message(lien.get_mut(), 2, &pa::Command::CreatePlaybackStream(params), version).map_err(erreur)?;
        let (_, flux) = pa::read_reply_message::<pa::CreatePlaybackStreamReply>(&mut lien, version).map_err(erreur)?;
        Ok(Pulse { lien, version, canal: flux.channel, demande: flux.requested_bytes as usize, octets: Vec::new() })
    }

    /// Lit un message du serveur : une demande d'octets compte, le reste
    /// (début de lecture, sous-alimentation, déplacement…) est ignoré.
    fn lire_message(&mut self) -> Result<(), String> {
        let desc = pa::read_descriptor(&mut self.lien).map_err(erreur)?;
        if desc.length > MESSAGE_MAX {
            return Err("message du serveur trop gros".into());
        }
        let mut corps = vec![0u8; desc.length as usize];
        self.lien.read_exact(&mut corps).map_err(|e| erreur(e.into()))?;
        if desc.channel != u32::MAX {
            return Ok(()); // données audio : jamais envoyées à une lecture
        }
        match pa::Command::read_tag_prefixed(&mut Cursor::new(&corps[..]), self.version) {
            Ok((_, pa::Command::Request(r))) if r.channel == self.canal => self.demande += r.length as usize,
            Ok((_, pa::Command::PlaybackStreamKilled(c))) if c == self.canal => return Err("le serveur a fermé le flux".into()),
            Ok((_, pa::Command::Error(e))) => return Err(format!("refusé par le serveur ({e:?})")),
            _ => {}
        }
        Ok(())
    }
}

impl Sortie for Pulse {
    fn ecrire(&mut self, bloc: &[f32]) -> Result<(), String> {
        self.octets.clear();
        for x in bloc {
            self.octets.extend_from_slice(&x.to_le_bytes());
        }
        let mut debut = 0;
        while debut < self.octets.len() {
            // Par images entières (8 octets : gauche et droite en f32).
            let n = (self.octets.len() - debut).min(self.demande) / 8 * 8;
            if n == 0 {
                self.lire_message().map_err(|e| format!("PulseAudio : {e}"))?;
                continue;
            }
            pa::write_memblock(self.lien.get_mut(), self.canal, &self.octets[debut..debut + n], 0)
                .map_err(|e| format!("PulseAudio : {}", erreur(e)))?;
            self.demande -= n;
            debut += n;
        }
        Ok(())
    }
}

// ─── Capture (micro) ──────────────────────────────────────────────────────

/// Flux d'enregistrement : mono, f32, 48 kHz, depuis la source par défaut.
pub(crate) struct PulseCapture {
    lien: BufReader<Box<dyn Lien>>,
    version: u16,
    canal: u32,
}

impl PulseCapture {
    pub(crate) fn ouvrir() -> Result<PulseCapture, String> {
        let liste = adresses(
            std::env::var("PULSE_SERVER").ok().as_deref(),
            std::env::var("PULSE_RUNTIME_PATH").ok().as_deref(),
            std::env::var("XDG_RUNTIME_DIR").ok().as_deref(),
            // SAFETY: getuid ne peut pas échouer.
            unsafe { libc::getuid() },
        );
        let mut erreurs = Vec::new();
        for a in &liste {
            if let Adresse::Unix(c) = a {
                if !c.exists() {
                    continue;
                }
            }
            match connecter(a).and_then(|l| PulseCapture::sur(l, cookie())) {
                Ok(p) => return Ok(p),
                Err(e) => erreurs.push(e),
            }
        }
        if erreurs.is_empty() {
            Err("pas de serveur (aucune prise pulse/native)".into())
        } else {
            Err(erreurs.join(" ; "))
        }
    }

    fn sur(lien: Box<dyn Lien>, cookie: Vec<u8>) -> Result<PulseCapture, String> {
        let mut lien = BufReader::new(lien);
        let auth = pa::AuthParams { version: pa::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        pa::write_command_message(lien.get_mut(), 0, &pa::Command::Auth(auth), pa::MAX_VERSION).map_err(erreur)?;
        let (_, r) = pa::read_reply_message::<pa::AuthReply>(&mut lien, pa::MAX_VERSION).map_err(erreur)?;
        let version = pa::MAX_VERSION.min(r.version);
        let mut client = pa::Props::new();
        client.set(pa::Prop::ApplicationName, c"Fari");
        client.set(pa::Prop::ApplicationProcessBinary, c"fari");
        pa::write_command_message(lien.get_mut(), 1, &pa::Command::SetClientName(client), version).map_err(erreur)?;
        pa::read_reply_message::<pa::SetClientNameReply>(&mut lien, version).map_err(erreur)?;
        let mut props = pa::Props::new();
        props.set(pa::Prop::MediaName, c"micro");
        props.set(pa::Prop::MediaRole, c"music");
        // Fragments de 20 ms : réponse rapide de l'accordeur.
        let fragment = (TAUX as f32 * 0.02) as u32 * 4;
        let params = pa::RecordStreamParams {
            sample_spec: pa::SampleSpec { format: pa::SampleFormat::Float32Le, channels: 1, sample_rate: TAUX },
            channel_map: pa::ChannelMap::mono(),
            buffer_attr: pa::stream::BufferAttr { fragment_size: fragment, ..Default::default() },
            props,
            flags: pa::stream::StreamFlags { adjust_latency: true, ..Default::default() },
            ..Default::default()
        };
        pa::write_command_message(lien.get_mut(), 2, &pa::Command::CreateRecordStream(params), version).map_err(erreur)?;
        let (_, flux) = pa::read_reply_message::<pa::CreateRecordStreamReply>(&mut lien, version).map_err(erreur)?;
        // Les données peuvent tarder (micro qui s'éveille) : délai plus long.
        Ok(PulseCapture { lien, version, canal: flux.channel })
    }

    /// Attend le prochain paquet d'échantillons et l'ajoute à `sortie`.
    pub(crate) fn lire(&mut self, sortie: &mut Vec<f32>) -> Result<(), String> {
        loop {
            let desc = pa::read_descriptor(&mut self.lien).map_err(erreur)?;
            if desc.length > MESSAGE_MAX {
                return Err("message du serveur trop gros".into());
            }
            let mut corps = vec![0u8; desc.length as usize];
            self.lien.read_exact(&mut corps).map_err(|e| erreur(e.into()))?;
            if desc.channel == self.canal {
                sortie.extend(corps.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)));
                return Ok(());
            }
            if desc.channel == u32::MAX {
                match pa::Command::read_tag_prefixed(&mut Cursor::new(&corps[..]), self.version) {
                    Ok((_, pa::Command::RecordStreamKilled(c))) if c == self.canal => return Err("le serveur a fermé le flux du micro".into()),
                    Ok((_, pa::Command::Error(e))) => return Err(format!("refusé par le serveur ({e:?})")),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_du_serveur() {
        let u = |s: &str| Adresse::Unix(PathBuf::from(s));
        assert_eq!(
            adresses(None, None, Some("/run/user/1000"), 1000),
            vec![u("/run/user/1000/pulse/native"), u("/var/run/pulse/native")]
        );
        assert_eq!(
            adresses(None, Some("/tmp/p"), None, 7),
            vec![u("/tmp/p/native"), u("/run/user/7/pulse/native"), u("/var/run/pulse/native")]
        );
        assert_eq!(
            adresses(Some("{abc}unix:/x/native tcp:maison /y tcp6:[::1] hote:99"), None, None, 0),
            vec![
                u("/x/native"),
                Adresse::Tcp("maison:4713".into()),
                u("/y"),
                Adresse::Tcp("[::1]:4713".into()),
                Adresse::Tcp("hote:99".into()),
            ]
        );
    }

    /// Un faux serveur : authentification, flux, puis deux demandes d'octets.
    #[test]
    fn flux_vers_un_faux_serveur() {
        let (client, serveur) = UnixStream::pair().unwrap();
        client.set_read_timeout(Some(DELAI)).unwrap();
        let fil = std::thread::spawn(move || {
            let mut s = BufReader::new(serveur);
            let v = pa::MAX_VERSION;
            let (seq, cmd) = pa::read_command_message(&mut s, v).unwrap();
            let pa::Command::Auth(a) = cmd else { panic!("Auth attendu : {cmd:?}") };
            assert_eq!(a.cookie.len(), COOKIE);
            pa::write_reply_message(s.get_mut(), seq, &pa::AuthReply { version: v, ..Default::default() }, v).unwrap();
            let (seq, cmd) = pa::read_command_message(&mut s, v).unwrap();
            assert!(matches!(cmd, pa::Command::SetClientName(_)));
            pa::write_reply_message(s.get_mut(), seq, &pa::SetClientNameReply { client_id: 3 }, v).unwrap();
            let (seq, cmd) = pa::read_command_message(&mut s, v).unwrap();
            let pa::Command::CreatePlaybackStream(p) = cmd else { panic!("flux attendu : {cmd:?}") };
            assert_eq!(p.sample_spec.format, pa::SampleFormat::Float32Le);
            assert_eq!((p.sample_spec.channels, p.sample_spec.sample_rate), (2, TAUX));
            assert_eq!(p.props.get(pa::Prop::MediaName), Some(&b"jeu\0"[..]));
            let reponse = pa::CreatePlaybackStreamReply { channel: 7, requested_bytes: 16, ..Default::default() };
            pa::write_reply_message(s.get_mut(), seq, &reponse, v).unwrap();
            // Un message inconnu du client, une demande pour un autre flux,
            // puis la bonne demande.
            pa::write_command_message(s.get_mut(), u32::MAX, &pa::Command::Started(7), v).unwrap();
            let autre = pa::Request { channel: 9, length: 1 << 20 };
            pa::write_command_message(s.get_mut(), u32::MAX, &pa::Command::Request(autre), v).unwrap();
            let demande = pa::Request { channel: 7, length: 64 };
            pa::write_command_message(s.get_mut(), u32::MAX, &pa::Command::Request(demande), v).unwrap();
            let mut recu = Vec::new();
            while recu.len() < 32 {
                let d = pa::read_descriptor(&mut s).unwrap();
                assert_eq!(d.channel, 7);
                let mut o = vec![0; d.length as usize];
                s.read_exact(&mut o).unwrap();
                recu.extend(o);
            }
            recu
        });
        let mut p = Pulse::sur(Box::new(client), vec![0; COOKIE]).unwrap();
        // 4 images : 16 octets tout de suite, 16 après la demande.
        let bloc = [0.5f32, -0.5, 0.25, -0.25, 1.0, -1.0, 0.0, 0.125];
        p.ecrire(&bloc).unwrap();
        assert_eq!(p.demande, 64 - 16);
        let recu = fil.join().unwrap();
        let attendu: Vec<u8> = bloc.iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(recu, attendu);
    }
}
