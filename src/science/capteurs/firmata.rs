//! Protocole Firmata : piloter une carte Arduino (où tourne le croquis
//! StandardFirmata) sans écrire de code pour elle — modes des broches,
//! sorties numériques, PWM, servomoteurs, entrées numériques et
//! analogiques, bus I2C. Et une carte simulée (disposition d'un Arduino
//! Uno) pour apprendre sans matériel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::serie::Port;
use crate::value::Verrou as _;

const ANALOG_MESSAGE: u8 = 0xE0;
const DIGITAL_MESSAGE: u8 = 0x90;
const REPORT_ANALOG: u8 = 0xC0;
const REPORT_DIGITAL: u8 = 0xD0;
const SET_PIN_MODE: u8 = 0xF4;
const REPORT_VERSION: u8 = 0xF9;
const START_SYSEX: u8 = 0xF0;
const END_SYSEX: u8 = 0xF7;
const ANALOG_MAPPING_QUERY: u8 = 0x69;
const ANALOG_MAPPING_RESPONSE: u8 = 0x6A;
const CAPABILITY_QUERY: u8 = 0x6B;
const CAPABILITY_RESPONSE: u8 = 0x6C;
const EXTENDED_ANALOG: u8 = 0x6F;
const SERVO_CONFIG: u8 = 0x70;
const STRING_DATA: u8 = 0x71;
const I2C_REQUEST: u8 = 0x76;
const I2C_REPLY: u8 = 0x77;
const I2C_CONFIG: u8 = 0x78;
const REPORT_FIRMWARE: u8 = 0x79;
const SAMPLING_INTERVAL: u8 = 0x7A;

pub const ENTREE: u8 = 0;
pub const SORTIE: u8 = 1;
pub const ANALOGIQUE: u8 = 2;
pub const PWM: u8 = 3;
pub const SERVO: u8 = 4;
pub const I2C: u8 = 6;
pub const ENTREE_PULLUP: u8 = 11;

/// Nom français d'un mode de broche.
pub fn nom_mode(m: u8) -> String {
    match m {
        ENTREE => "entree".into(),
        SORTIE => "sortie".into(),
        ANALOGIQUE => "analogique".into(),
        PWM => "pwm".into(),
        SERVO => "servo".into(),
        5 => "decalage".into(),
        I2C => "i2c".into(),
        7 => "onewire".into(),
        8 => "pas_a_pas".into(),
        9 => "encodeur".into(),
        10 => "serie".into(),
        ENTREE_PULLUP => "entree_pullup".into(),
        autre => format!("mode {autre}"),
    }
}

pub fn mode_depuis_nom(n: &str) -> Option<u8> {
    Some(match n {
        "entree" | "input" => ENTREE,
        "sortie" | "output" => SORTIE,
        "analogique" | "analog" => ANALOGIQUE,
        "pwm" => PWM,
        "servo" | "servomoteur" => SERVO,
        "i2c" => I2C,
        "entree_pullup" | "pullup" | "input_pullup" | "entree_tirage" => ENTREE_PULLUP,
        _ => return None,
    })
}

// ─── État de la carte et décodage ────────────────────────────────────────

/// Ce que la carte a fait savoir.
#[derive(Debug, Clone, Default)]
pub struct Etat {
    pub version: Option<(u8, u8)>,
    /// Nom du croquis et sa version.
    pub firmware: Option<(String, u8, u8)>,
    /// Pour chaque broche, ses modes possibles et leur résolution (bits).
    pub capacites: Option<Vec<Vec<(u8, u8)>>>,
    /// Pour chaque broche, son canal analogique (127 : aucun).
    pub carte_analogique: Option<Vec<u8>>,
    /// Dernière valeur de chaque canal analogique.
    pub analogiques: [Option<u16>; 16],
    /// États des entrées numériques, port par port (8 broches chacun).
    pub ports: [u8; 16],
    pub ports_recus: [bool; 16],
    /// Réponses I2C : (adresse, registre, octets).
    pub i2c: Vec<(u16, u16, Vec<u8>)>,
    /// Messages texte envoyés par la carte.
    pub textes: Vec<String>,
    /// Mesures analogiques horodatées, gardées pendant une acquisition.
    pub flux: Option<Vec<(Instant, u8, u16)>>,
    pub erreur: Option<String>,
}

impl Etat {
    pub fn nb_broches(&self) -> usize {
        self.capacites.as_ref().map_or(0, Vec::len)
    }

    /// Broche d'un canal analogique (A0 → 14 sur un Uno).
    pub fn broche_analogique(&self, canal: u8) -> Option<usize> {
        self.carte_analogique.as_ref()?.iter().position(|c| *c == canal)
    }

    pub fn canal(&self, broche: usize) -> Option<u8> {
        self.carte_analogique.as_ref()?.get(broche).copied().filter(|c| *c != 127)
    }

    pub fn modes(&self, broche: usize) -> Vec<u8> {
        self.capacites.as_ref().and_then(|c| c.get(broche)).map(|m| m.iter().map(|x| x.0).collect()).unwrap_or_default()
    }

    pub fn resolution(&self, broche: usize, mode: u8) -> Option<u8> {
        self.capacites.as_ref()?.get(broche)?.iter().find(|x| x.0 == mode).map(|x| x.1)
    }

    /// Nom usuel d'une broche : A0 pour une entrée analogique, sinon son numéro.
    pub fn nom_broche(&self, b: usize) -> String {
        match self.canal(b) {
            Some(c) => format!("A{c}"),
            None => b.to_string(),
        }
    }
}

/// Texte codé en paires d'octets de 7 bits.
fn texte_7_bits(d: &[u8]) -> String {
    let octets: Vec<u8> = d.chunks(2).map(|p| p[0] | (p.get(1).copied().unwrap_or(0) << 7)).collect();
    String::from_utf8_lossy(&octets).trim_end_matches('\0').to_string()
}

/// Décodeur des octets envoyés par la carte.
#[derive(Debug, Default)]
pub struct Decodeur {
    cmd: Option<u8>,
    donnees: Vec<u8>,
    sysex: Option<Vec<u8>>,
}

impl Decodeur {
    pub fn pousser(&mut self, b: u8, e: &mut Etat) {
        if let Some(s) = &mut self.sysex {
            if b == END_SYSEX {
                let s = std::mem::take(s);
                self.sysex = None;
                traiter_sysex(&s, e);
                return;
            }
            if b & 0x80 == 0 {
                s.push(b);
                return;
            }
            // Commande au milieu d'un message système : il est perdu.
            self.sysex = None;
        }
        if b & 0x80 != 0 {
            self.donnees.clear();
            match b {
                START_SYSEX => {
                    self.sysex = Some(Vec::new());
                    self.cmd = None;
                }
                0xE0..=0xEF | 0x90..=0x9F | REPORT_VERSION => self.cmd = Some(b),
                _ => self.cmd = None,
            }
            return;
        }
        let Some(c) = self.cmd else { return };
        self.donnees.push(b);
        if self.donnees.len() < 2 {
            return;
        }
        let (l, m) = (self.donnees[0], self.donnees[1]);
        let v = l as u16 | (m as u16) << 7;
        match c {
            0xE0..=0xEF => {
                e.analogiques[(c & 0x0F) as usize] = Some(v);
                if let Some(f) = &mut e.flux {
                    f.push((Instant::now(), c & 0x0F, v));
                }
            }
            0x90..=0x9F => {
                e.ports[(c & 0x0F) as usize] = (v & 0xFF) as u8;
                e.ports_recus[(c & 0x0F) as usize] = true;
            }
            REPORT_VERSION => e.version = Some((l, m)),
            _ => {}
        }
        self.donnees.clear();
    }
}

fn traiter_sysex(s: &[u8], e: &mut Etat) {
    match s.first().copied() {
        Some(REPORT_FIRMWARE) if s.len() >= 3 => e.firmware = Some((texte_7_bits(&s[3..]), s[1], s[2])),
        Some(CAPABILITY_RESPONSE) => {
            let mut broches = Vec::new();
            let mut courante = Vec::new();
            let mut i = 1;
            while i < s.len() {
                if s[i] == 0x7F {
                    broches.push(std::mem::take(&mut courante));
                    i += 1;
                } else if i + 1 < s.len() {
                    courante.push((s[i], s[i + 1]));
                    i += 2;
                } else {
                    break;
                }
            }
            e.capacites = Some(broches);
        }
        Some(ANALOG_MAPPING_RESPONSE) => e.carte_analogique = Some(s[1..].to_vec()),
        Some(STRING_DATA) => e.textes.push(texte_7_bits(&s[1..])),
        Some(I2C_REPLY) if s.len() >= 5 => {
            let adresse = s[1] as u16 | (s[2] as u16) << 7;
            let registre = s[3] as u16 | (s[4] as u16) << 7;
            let octets = s[5..].chunks(2).map(|p| p[0] | (p.get(1).copied().unwrap_or(0) << 7)).collect();
            e.i2c.push((adresse, registre, octets));
        }
        _ => {}
    }
}

// ─── Messages vers la carte ──────────────────────────────────────────────

fn sept(v: u32) -> [u8; 2] {
    [(v & 0x7F) as u8, ((v >> 7) & 0x7F) as u8]
}

pub fn requete(cmd: u8) -> Vec<u8> {
    vec![START_SYSEX, cmd, END_SYSEX]
}

pub fn regler_mode(broche: usize, mode: u8) -> Vec<u8> {
    vec![SET_PIN_MODE, broche as u8, mode]
}

pub fn ecrire_port(port: usize, masque: u8) -> Vec<u8> {
    vec![DIGITAL_MESSAGE | port as u8, masque & 0x7F, (masque >> 7) & 0x01]
}

pub fn ecrire_analogique(broche: usize, v: u32) -> Vec<u8> {
    if broche < 16 && v < 1 << 14 {
        let [l, m] = sept(v);
        return vec![ANALOG_MESSAGE | broche as u8, l, m];
    }
    let mut o = vec![START_SYSEX, EXTENDED_ANALOG, broche as u8];
    let mut x = v;
    loop {
        o.push((x & 0x7F) as u8);
        x >>= 7;
        if x == 0 {
            break;
        }
    }
    o.push(END_SYSEX);
    o
}

pub fn rapporter_analogique(canal: u8, oui: bool) -> Vec<u8> {
    vec![REPORT_ANALOG | (canal & 0x0F), oui as u8]
}

pub fn rapporter_numerique(port: usize, oui: bool) -> Vec<u8> {
    vec![REPORT_DIGITAL | (port as u8 & 0x0F), oui as u8]
}

pub fn config_servo(broche: usize, min_us: u32, max_us: u32) -> Vec<u8> {
    let ([a, b], [c, d]) = (sept(min_us), sept(max_us));
    vec![START_SYSEX, SERVO_CONFIG, broche as u8, a, b, c, d, END_SYSEX]
}

pub fn intervalle(ms: u32) -> Vec<u8> {
    let [a, b] = sept(ms);
    vec![START_SYSEX, SAMPLING_INTERVAL, a, b, END_SYSEX]
}

pub fn config_i2c(delai_us: u32) -> Vec<u8> {
    let [a, b] = sept(delai_us);
    vec![START_SYSEX, I2C_CONFIG, a, b, END_SYSEX]
}

/// Requête I2C : `lecture` (une fois) ou écriture ; `donnees` : octets
/// à écrire, ou [registre, nombre] à lire.
pub fn requete_i2c(adresse: u16, lecture: bool, donnees: &[u16]) -> Vec<u8> {
    let mut o = vec![START_SYSEX, I2C_REQUEST, (adresse & 0x7F) as u8, if lecture { 1 << 3 } else { 0 }];
    for d in donnees {
        o.extend(sept(*d as u32));
    }
    o.push(END_SYSEX);
    o
}

// ─── Carte réelle ────────────────────────────────────────────────────────

/// Carte reliée par un port série ; un fil lit ce qu'elle envoie.
pub struct Carte {
    pub chemin: String,
    port: Mutex<Port>,
    pub etat: Arc<Mutex<Etat>>,
    arret: Arc<AtomicBool>,
    /// Modes réglés par nous, broche par broche.
    modes: Mutex<Vec<Option<u8>>>,
    /// Valeurs écrites sur les sorties numériques, port par port.
    sorties: Mutex<[u8; 16]>,
    rapports_analogiques: Mutex<[bool; 16]>,
    rapports_numeriques: Mutex<[bool; 16]>,
    i2c_pret: AtomicBool,
    servos: Mutex<Vec<usize>>,
}

impl std::fmt::Debug for Carte {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Carte({})", self.chemin)
    }
}

impl Drop for Carte {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::SeqCst);
    }
}

impl Carte {
    /// Ouvre le port, attend le redémarrage de la carte et l'interroge.
    pub fn connecter(chemin: &str, vitesse: u32, attente: Duration) -> Result<Carte, String> {
        let port = Port::ouvrir(chemin, vitesse)?;
        let mut lecteur = port.dupliquer()?;
        let etat = Arc::new(Mutex::new(Etat::default()));
        let arret = Arc::new(AtomicBool::new(false));
        {
            let (etat, arret) = (etat.clone(), arret.clone());
            std::thread::spawn(move || {
                let mut d = Decodeur::default();
                while !arret.load(Ordering::SeqCst) {
                    match lecteur.lire_octets(Duration::from_millis(50)) {
                        Ok(o) => {
                            let mut e = etat.verrou();
                            for b in o {
                                d.pousser(b, &mut e);
                            }
                        }
                        Err(m) => {
                            etat.verrou().erreur = Some(m);
                            break;
                        }
                    }
                }
            });
        }
        let carte = Carte {
            chemin: chemin.to_string(),
            port: Mutex::new(port),
            etat,
            arret,
            modes: Mutex::new(Vec::new()),
            sorties: Mutex::new([0; 16]),
            rapports_analogiques: Mutex::new([false; 16]),
            rapports_numeriques: Mutex::new([false; 16]),
            i2c_pret: AtomicBool::new(false),
            servos: Mutex::new(Vec::new()),
        };
        // Un Uno ou un Nano redémarre à l'ouverture du port.
        std::thread::sleep(attente);
        let debut = Instant::now();
        let mut dernier_envoi: Option<Instant> = None;
        loop {
            if dernier_envoi.is_none_or(|t| t.elapsed() > Duration::from_millis(1000)) {
                for q in [REPORT_FIRMWARE, CAPABILITY_QUERY, ANALOG_MAPPING_QUERY] {
                    carte.envoyer(&requete(q))?;
                }
                dernier_envoi = Some(Instant::now());
            }
            {
                let e = carte.etat.verrou();
                if let Some(m) = &e.erreur {
                    return Err(m.clone());
                }
                if e.capacites.is_some() && e.carte_analogique.is_some() {
                    break;
                }
            }
            if debut.elapsed() > Duration::from_secs(5) || crate::interruption::demandee() {
                return Err(format!("{chemin} : la carte ne répond pas en Firmata — téléverser le croquis StandardFirmata (IDE Arduino : Fichier → Exemples → Firmata → StandardFirmata), vitesse {vitesse} bauds"));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let n = carte.etat.verrou().nb_broches();
        *carte.modes.verrou() = vec![None; n];
        Ok(carte)
    }

    pub fn envoyer(&self, o: &[u8]) -> Result<(), String> {
        if let Some(m) = &self.etat.verrou().erreur {
            return Err(m.clone());
        }
        self.port.verrou().ecrire(o)
    }

    fn attendre<T>(&self, delai: Duration, f: impl Fn(&Etat) -> Option<T>) -> Result<Option<T>, String> {
        let fin = Instant::now() + delai;
        loop {
            {
                let e = self.etat.verrou();
                if let Some(x) = f(&e) {
                    return Ok(Some(x));
                }
                if let Some(m) = &e.erreur {
                    return Err(m.clone());
                }
            }
            if Instant::now() >= fin || crate::interruption::demandee() {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn mode(&self, broche: usize) -> Option<u8> {
        self.modes.verrou().get(broche).copied().flatten()
    }

    /// Règle le mode d'une broche (si la carte le permet).
    pub fn regler_mode(&self, broche: usize, mode: u8) -> Result<(), String> {
        let e = self.etat.verrou().clone();
        if broche >= e.nb_broches() {
            return Err(format!("pas de broche {broche} (la carte en a {})", e.nb_broches()));
        }
        let possibles = e.modes(broche);
        if !possibles.contains(&mode) {
            return Err(format!("la broche {} ne peut pas être en mode « {} » (modes : {})", e.nom_broche(broche), nom_mode(mode), possibles.iter().map(|m| nom_mode(*m)).collect::<Vec<_>>().join(", ")));
        }
        if self.mode(broche) != Some(mode) {
            self.envoyer(&regler_mode(broche, mode))?;
            if let Some(m) = self.modes.verrou().get_mut(broche) {
                *m = Some(mode);
            }
        }
        Ok(())
    }

    pub fn ecrire_numerique(&self, broche: usize, haut: bool) -> Result<(), String> {
        self.regler_mode(broche, SORTIE)?;
        let port = broche / 8;
        let masque = {
            let mut s = self.sorties.verrou();
            if haut {
                s[port] |= 1 << (broche % 8);
            } else {
                s[port] &= !(1 << (broche % 8));
            }
            s[port]
        };
        self.envoyer(&ecrire_port(port, masque))
    }

    /// `pullup` : `None` garde le mode d'entrée déjà réglé.
    pub fn lire_numerique(&self, broche: usize, pullup: Option<bool>) -> Result<bool, String> {
        let port = broche / 8;
        let voulu = match (pullup, self.mode(broche)) {
            (Some(true), _) => ENTREE_PULLUP,
            (None, Some(ENTREE_PULLUP)) => ENTREE_PULLUP,
            _ => ENTREE,
        };
        match self.mode(broche) {
            Some(SORTIE) => return Ok(self.sorties.verrou()[port] & (1 << (broche % 8)) != 0),
            Some(m) if m == voulu => {}
            _ => self.regler_mode(broche, voulu)?,
        }
        let deja = std::mem::replace(&mut self.rapports_numeriques.verrou()[port], true);
        if !deja {
            self.etat.verrou().ports_recus[port] = false;
            self.envoyer(&rapporter_numerique(port, true))?;
        }
        let v = self.attendre(Duration::from_secs(1), |e| e.ports_recus[port].then_some(e.ports[port]))?;
        let v = v.ok_or_else(|| format!("la broche {broche} ne répond pas"))?;
        Ok(v & (1 << (broche % 8)) != 0)
    }

    /// Valeur brute d'une entrée analogique (0…1023 sur 10 bits).
    pub fn lire_analogique(&self, broche: usize) -> Result<u16, String> {
        let canal = self.etat.verrou().canal(broche).ok_or_else(|| format!("la broche {broche} n'est pas une entrée analogique"))?;
        self.regler_mode(broche, ANALOGIQUE)?;
        let deja = std::mem::replace(&mut self.rapports_analogiques.verrou()[canal as usize], true);
        if !deja {
            self.etat.verrou().analogiques[canal as usize] = None;
            self.envoyer(&rapporter_analogique(canal, true))?;
        }
        let v = self.attendre(Duration::from_secs(1), |e| e.analogiques[canal as usize])?;
        v.ok_or_else(|| format!("l'entrée A{canal} ne répond pas"))
    }

    /// Rapport cyclique 0…1 sur une sortie PWM.
    pub fn ecrire_pwm(&self, broche: usize, rapport: f64) -> Result<(), String> {
        self.regler_mode(broche, PWM)?;
        let bits = self.etat.verrou().resolution(broche, PWM).unwrap_or(8);
        let max = (1u32 << bits) - 1;
        self.envoyer(&ecrire_analogique(broche, (rapport.clamp(0.0, 1.0) * max as f64).round() as u32))
    }

    /// Angle d'un servomoteur, en degrés (0…180).
    pub fn servo(&self, broche: usize, angle: f64) -> Result<(), String> {
        let nouveau = !self.servos.verrou().contains(&broche);
        if nouveau {
            self.envoyer(&config_servo(broche, 544, 2400))?;
            self.servos.verrou().push(broche);
        }
        self.regler_mode(broche, SERVO)?;
        self.envoyer(&ecrire_analogique(broche, angle.clamp(0.0, 180.0).round() as u32))
    }

    /// Garde toutes les mesures des entrées analogiques données (broches),
    /// envoyées toutes les `ms` millisecondes.
    pub fn demarrer_flux(&self, broches: &[usize], ms: u32) -> Result<(), String> {
        self.intervalle(ms)?;
        let mut canaux = Vec::new();
        for b in broches {
            let canal = self.etat.verrou().canal(*b).ok_or_else(|| format!("la broche {b} n'est pas une entrée analogique"))?;
            self.regler_mode(*b, ANALOGIQUE)?;
            canaux.push(canal);
        }
        self.etat.verrou().flux = Some(Vec::new());
        for c in canaux {
            if !std::mem::replace(&mut self.rapports_analogiques.verrou()[c as usize], true) {
                self.envoyer(&rapporter_analogique(c, true))?;
            }
        }
        Ok(())
    }

    /// Mesures arrivées depuis le dernier appel.
    pub fn prendre_flux(&self) -> Result<Vec<(Instant, u8, u16)>, String> {
        let mut e = self.etat.verrou();
        if let Some(m) = &e.erreur {
            return Err(m.clone());
        }
        Ok(e.flux.as_mut().map(std::mem::take).unwrap_or_default())
    }

    pub fn arreter_flux(&self) {
        self.etat.verrou().flux = None;
        // Retour à l'intervalle par défaut de StandardFirmata.
        let _ = self.intervalle(19);
    }

    /// États des entrées numériques, port par port (sans attendre).
    pub fn ports_numeriques(&self) -> [u8; 16] {
        self.etat.verrou().ports
    }

    /// Demande les rapports du port d'une broche (entrées numériques).
    pub fn suivre_numerique(&self, broche: usize, pullup: Option<bool>) -> Result<(), String> {
        match (pullup, self.mode(broche)) {
            (Some(true), m) if m != Some(ENTREE_PULLUP) => self.regler_mode(broche, ENTREE_PULLUP)?,
            (Some(false), m) if m != Some(ENTREE) => self.regler_mode(broche, ENTREE)?,
            (None, Some(ENTREE | ENTREE_PULLUP)) => {}
            (None, _) => self.regler_mode(broche, ENTREE)?,
            _ => {}
        }
        let port = broche / 8;
        if !std::mem::replace(&mut self.rapports_numeriques.verrou()[port], true) {
            self.envoyer(&rapporter_numerique(port, true))?;
        }
        Ok(())
    }

    pub fn intervalle(&self, ms: u32) -> Result<(), String> {
        self.envoyer(&intervalle(ms.clamp(1, 16383)))
    }

    fn preparer_i2c(&self) -> Result<(), String> {
        if !self.i2c_pret.swap(true, Ordering::SeqCst) {
            self.envoyer(&config_i2c(0))?;
        }
        Ok(())
    }

    pub fn i2c_ecrire(&self, adresse: u16, octets: &[u8]) -> Result<(), String> {
        self.preparer_i2c()?;
        let d: Vec<u16> = octets.iter().map(|o| *o as u16).collect();
        self.envoyer(&requete_i2c(adresse, false, &d))
    }

    pub fn i2c_lire(&self, adresse: u16, registre: Option<u16>, n: usize) -> Result<Vec<u8>, String> {
        self.preparer_i2c()?;
        self.etat.verrou().i2c.retain(|r| r.0 != adresse);
        let mut d = Vec::new();
        if let Some(r) = registre {
            d.push(r);
        }
        d.push(n as u16);
        self.envoyer(&requete_i2c(adresse, true, &d))?;
        let r = self.attendre(Duration::from_secs(1), |e| e.i2c.iter().find(|r| r.0 == adresse).map(|r| r.2.clone()))?;
        r.ok_or_else(|| format!("aucune réponse I2C de l'adresse 0x{adresse:02X} (câblage, adresse ?)"))
    }
}

// ─── Carte simulée (Arduino Uno) ─────────────────────────────────────────

/// État d'un Arduino Uno : 20 broches, A0…A5 = 14…19, PWM sur 3, 5, 6, 9, 10, 11.
pub fn etat_uno() -> Etat {
    let mut capacites = Vec::new();
    for b in 0..20usize {
        let mut m = vec![(ENTREE, 1), (SORTIE, 1), (ENTREE_PULLUP, 1)];
        if [3, 5, 6, 9, 10, 11].contains(&b) {
            m.push((PWM, 8));
        }
        // StandardFirmata : 12 servomoteurs au plus, sur 2 à 13.
        if (2..=13).contains(&b) {
            m.push((SERVO, 14));
        }
        if b >= 14 {
            m.push((ANALOGIQUE, 10));
        }
        if b == 18 || b == 19 {
            m.push((I2C, 1));
        }
        capacites.push(m);
    }
    Etat {
        version: Some((2, 5)),
        firmware: Some(("Fari (carte simulée)".into(), 2, 5)),
        capacites: Some(capacites),
        carte_analogique: Some((0..20).map(|b| if b >= 14 { b - 14 } else { 127 }).collect()),
        ..Default::default()
    }
}

#[cfg(test)]
/// Réponses d'un StandardFirmata (Uno) codées comme sur le fil.
pub fn reponses_uno() -> Vec<u8> {
    let e = etat_uno();
    let mut o = vec![REPORT_VERSION, 2, 5, START_SYSEX, REPORT_FIRMWARE, 2, 5];
    for c in "StandardFirmata.ino".bytes() {
        o.extend([c & 0x7F, c >> 7]);
    }
    o.push(END_SYSEX);
    o.extend([START_SYSEX, CAPABILITY_RESPONSE]);
    for b in e.capacites.as_ref().unwrap() {
        for (m, r) in b {
            o.extend([*m, *r]);
        }
        o.push(0x7F);
    }
    o.push(END_SYSEX);
    o.extend([START_SYSEX, ANALOG_MAPPING_RESPONSE]);
    o.extend(e.carte_analogique.as_ref().unwrap());
    o.push(END_SYSEX);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use std::io::{Read, Write};

    #[test]
    fn decodage() {
        let mut d = Decodeur::default();
        let mut e = Etat::default();
        for b in reponses_uno() {
            d.pousser(b, &mut e);
        }
        assert_eq!(e.version, Some((2, 5)));
        assert_eq!(e.firmware.as_ref().unwrap().0, "StandardFirmata.ino");
        assert_eq!(e.nb_broches(), 20);
        assert_eq!(e.broche_analogique(0), Some(14));
        assert_eq!(e.resolution(9, PWM), Some(8));
        assert_eq!(e.nom_broche(15), "A1");
        // Valeur analogique 700 sur A2, port 1 = broches 8…15.
        for b in [ANALOG_MESSAGE | 2, (700 & 0x7F) as u8, (700 >> 7) as u8, DIGITAL_MESSAGE | 1, 0x05, 0x01] {
            d.pousser(b, &mut e);
        }
        assert_eq!(e.analogiques[2], Some(700));
        assert_eq!(e.ports[1], 0x85);
        // Réponse I2C : adresse 0x76, registre 0xD0, octet 0x58.
        for b in [START_SYSEX, I2C_REPLY, 0x76, 0, 0x50, 1, 0x58, 0, END_SYSEX] {
            d.pousser(b, &mut e);
        }
        assert_eq!(e.i2c[0], (0x76, 0xD0, vec![0x58]));
        assert_eq!(ecrire_analogique(9, 128), vec![0xE9, 0, 1]);
        assert_eq!(ecrire_analogique(20, 3), vec![START_SYSEX, EXTENDED_ANALOG, 20, 3, END_SYSEX]);
        assert_eq!(ecrire_port(1, 0x85), vec![0x91, 0x05, 0x01]);
    }

    /// Une fausse carte Firmata au bout d'un pseudo-terminal.
    #[cfg(target_os = "linux")]
    #[test]
    fn carte_par_un_pseudo_terminal() {
        let (mut maitre, chemin) = super::super::serie::pseudo_terminal();
        let mut copie = maitre.try_clone().unwrap();
        let recu = Arc::new(Mutex::new(Vec::<u8>::new()));
        let r2 = recu.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 256];
            let mut repondu = false;
            loop {
                let n = match copie.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                r2.lock().unwrap().extend_from_slice(&buf[..n]);
                let tout = r2.lock().unwrap().clone();
                if !repondu && tout.windows(3).any(|w| w == [START_SYSEX, CAPABILITY_QUERY, END_SYSEX]) {
                    copie.write_all(&reponses_uno()).unwrap();
                    repondu = true;
                }
                // Rapport analogique demandé sur A0 : 512.
                if tout.windows(2).any(|w| w == [REPORT_ANALOG, 1]) {
                    copie.write_all(&[ANALOG_MESSAGE, 0, 4]).unwrap();
                }
            }
        });
        let carte = Carte::connecter(&chemin, 57600, Duration::ZERO).unwrap();
        assert_eq!(carte.etat.verrou().firmware.as_ref().unwrap().0, "StandardFirmata.ino");
        carte.ecrire_numerique(13, true).unwrap();
        carte.ecrire_pwm(9, 0.5).unwrap();
        assert_eq!(carte.lire_analogique(14).unwrap(), 512);
        assert!(carte.ecrire_pwm(2, 0.5).unwrap_err().contains("mode « pwm »"));
        std::thread::sleep(Duration::from_millis(100));
        let r = recu.lock().unwrap().clone();
        let contient = |m: &[u8]| r.windows(m.len()).any(|w| w == m);
        assert!(contient(&[SET_PIN_MODE, 13, SORTIE]));
        assert!(contient(&[DIGITAL_MESSAGE | 1, 0x20, 0]));
        assert!(contient(&[SET_PIN_MODE, 9, PWM]));
        assert!(contient(&[ANALOG_MESSAGE | 9, 0, 1]));
        drop(maitre.flush());
    }
}
