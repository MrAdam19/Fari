//! Appareils ouverts depuis Fari : port série et carte Arduino (Firmata),
//! réels ou simulés (pour apprendre et vérifier un programme sans matériel).

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::firmata::{self, nom_mode, Etat, ANALOGIQUE, ENTREE, ENTREE_PULLUP, I2C, PWM, SERVO, SORTIE};
use super::serie;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::science::unite::Unite;
use crate::science::{en_grandeur, err};
use crate::value::{Value, Verrou as _};

thread_local! {
    /// Temps d'une acquisition en temps simulé, en secondes.
    static TEMPS_SIMULE: Cell<Option<f64>> = const { Cell::new(None) };
}

pub fn temps_simule() -> Option<f64> {
    TEMPS_SIMULE.with(Cell::get)
}

pub fn poser_temps_simule(t: Option<f64>) {
    TEMPS_SIMULE.with(|c| c.set(t));
}

/// Appelle une fonction de simulation (avec t en secondes si elle prend un
/// paramètre) ; une valeur qui n'est pas une fonction est rendue telle quelle.
pub fn appeler(i: &mut Interpreter, f: &Value, args: Vec<Value>) -> FariResult<Value> {
    match f {
        Value::Func(fd) => {
            let n = fd.params.len().min(args.len());
            i.call_value(f.clone(), args.into_iter().take(n).collect(), 0)
        }
        Value::Instance(_) | Value::Sym(_) => i.call_value(f.clone(), args, 0),
        autre => Ok(autre.clone()),
    }
}

fn ferme(chemin: &str) -> crate::error::FariError {
    err(format!("« {chemin} » est fermé"))
}

// ─── Port série ──────────────────────────────────────────────────────────

pub struct PortFari {
    pub chemin: String,
    pub vitesse: u32,
    pub interne: Mutex<Option<PortInterne>>,
}

pub enum PortInterne {
    Reel(serie::Port),
    Simule(PortSimule),
}

/// Port simulé : une fonction écrit une ligne toutes les `periode` secondes ;
/// sans fonction, ce que le programme écrit revient en lecture (boucle).
pub struct PortSimule {
    pub generateur: Option<Value>,
    pub periode: f64,
    debut: Instant,
    produites: u64,
    pub attente: VecDeque<String>,
    /// Lignes écrites par le programme (vers l'appareil).
    pub recu: Vec<String>,
    partiel: String,
}

impl PortSimule {
    pub fn nouveau(generateur: Option<Value>, periode: f64) -> PortSimule {
        PortSimule { generateur, periode, debut: Instant::now(), produites: 0, attente: VecDeque::new(), recu: Vec::new(), partiel: String::new() }
    }

    pub fn t(&self) -> f64 {
        temps_simule().unwrap_or_else(|| self.debut.elapsed().as_secs_f64())
    }

    /// Instants des lignes dues jusqu'à `t` (la k-ième à k × période).
    pub fn dues(&mut self, t: f64) -> Vec<f64> {
        if self.generateur.is_none() {
            return Vec::new();
        }
        let n = (t / self.periode + 1e-9).floor().max(-1.0) as i64 + 1;
        let n = n.max(0) as u64;
        let v = (self.produites..n).map(|k| k as f64 * self.periode).collect();
        self.produites = self.produites.max(n);
        v
    }

    pub fn prochaine(&self) -> f64 {
        self.produites as f64 * self.periode
    }

    fn ecrire(&mut self, texte: &str) {
        self.partiel.push_str(texte);
        while let Some(k) = self.partiel.find('\n') {
            let l: String = self.partiel.drain(..=k).collect();
            let l = l.trim_end_matches(['\n', '\r']).to_string();
            if self.generateur.is_none() {
                self.attente.push_back(l.clone());
            }
            self.recu.push(l);
        }
    }
}

/// Lignes produites par la fonction d'un port simulé.
pub fn lignes_de(v: &Value) -> Vec<String> {
    match v {
        Value::Null => Vec::new(),
        Value::Str(s) => s.lines().map(str::to_string).collect(),
        Value::List(l) => vec![l.0.verrou().iter().map(Value::to_display).collect::<Vec<_>>().join(";")],
        Value::Dict(d) => vec![d.0.verrou().iter().map(|(k, v)| format!("{k}={}", v.to_display())).collect::<Vec<_>>().join(";")],
        autre => vec![autre.to_display()],
    }
}

impl PortFari {
    pub fn simule(&self) -> bool {
        matches!(*self.interne.verrou(), Some(PortInterne::Simule(_)))
    }

    pub fn ouvert(&self) -> bool {
        self.interne.verrou().is_some()
    }

    /// Fait écrire au port simulé les lignes dues.
    fn generer(&self, i: &mut Interpreter, f: &Value, instants: Vec<f64>) -> FariResult<()> {
        for t in instants {
            let v = appeler(i, f, vec![Value::Float(t)])?;
            if let Some(PortInterne::Simule(s)) = self.interne.verrou().as_mut() {
                s.attente.extend(lignes_de(&v));
            }
        }
        Ok(())
    }

    /// Une ligne, attendue au plus `delai` (`None` : rien n'est venu).
    pub fn lire_ligne(&self, i: &mut Interpreter, delai: Duration) -> FariResult<Option<String>> {
        let fin = Instant::now() + delai;
        loop {
            let (f, dues) = {
                let mut g = self.interne.verrou();
                match g.as_mut() {
                    None => return Err(ferme(&self.chemin)),
                    Some(PortInterne::Reel(p)) => return p.lire_ligne(delai).map_err(err),
                    Some(PortInterne::Simule(s)) => {
                        if let Some(l) = s.attente.pop_front() {
                            return Ok(Some(l));
                        }
                        let t = s.t();
                        let d = s.dues(t);
                        if d.is_empty() {
                            let Some(f) = s.generateur.clone() else { return Ok(None) };
                            if temps_simule().is_some() {
                                return Ok(None);
                            }
                            let attendre = (s.prochaine() - t).max(0.0);
                            let reste = fin.saturating_duration_since(Instant::now()).as_secs_f64();
                            drop(g);
                            if attendre > reste {
                                crate::interruption::dormir((reste * 1000.0) as u64)?;
                                return Ok(None);
                            }
                            crate::interruption::dormir((attendre * 1000.0).ceil() as u64)?;
                            let mut g = self.interne.verrou();
                            let Some(PortInterne::Simule(s)) = g.as_mut() else { continue };
                            let t = s.t();
                            (f, s.dues(t))
                        } else {
                            (s.generateur.clone().unwrap_or(Value::Null), d)
                        }
                    }
                }
            };
            self.generer(i, &f, dues)?;
        }
    }

    /// Lignes déjà arrivées (en attendant au plus `delai` la première).
    pub fn lignes(&self, i: &mut Interpreter, delai: Duration) -> FariResult<Vec<String>> {
        let reel = matches!(*self.interne.verrou(), Some(PortInterne::Reel(_)));
        if reel {
            let mut g = self.interne.verrou();
            let Some(PortInterne::Reel(p)) = g.as_mut() else { return Err(ferme(&self.chemin)) };
            return p.lignes_disponibles(delai).map_err(err);
        }
        let mut v = Vec::new();
        if let Some(l) = self.lire_ligne(i, delai)? {
            v.push(l);
        }
        while let Some(l) = self.lire_ligne(i, Duration::ZERO)? {
            v.push(l);
        }
        Ok(v)
    }

    pub fn ecrire(&self, texte: &str) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            None => Err(ferme(&self.chemin)),
            Some(PortInterne::Reel(p)) => p.ecrire(texte.as_bytes()).map_err(err),
            Some(PortInterne::Simule(s)) => {
                s.ecrire(texte);
                Ok(())
            }
        }
    }

    pub fn vider(&self) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            None => Err(ferme(&self.chemin)),
            Some(PortInterne::Reel(p)) => {
                p.vider();
                Ok(())
            }
            Some(PortInterne::Simule(s)) => {
                s.attente.clear();
                // Les lignes dues jusqu'ici sont perdues, comme sur un vrai port.
                let t = s.t();
                s.dues(t);
                Ok(())
            }
        }
    }

    pub fn fermer(&self) {
        *self.interne.verrou() = None;
    }
}

// ─── Carte Arduino ───────────────────────────────────────────────────────

pub struct CarteFari {
    pub chemin: String,
    pub interne: Mutex<Option<CarteInterne>>,
    debut: Instant,
    /// Sorties écrites : (t en s, broche, mode, valeur).
    pub journal: Mutex<Vec<(f64, usize, u8, f64)>>,
    /// Tension de référence du convertisseur analogique (V).
    pub reference: Mutex<f64>,
}

pub enum CarteInterne {
    Reelle(firmata::Carte),
    Simulee(CarteSimulee),
}

/// Arduino Uno simulé : les entrées suivent des fonctions du temps.
pub struct CarteSimulee {
    pub etat: Etat,
    pub modes: Vec<Option<u8>>,
    /// Dernière valeur écrite : 0/1, rapport cyclique, angle.
    pub sorties: Vec<f64>,
    pub entrees: HashMap<usize, Value>,
    pub i2c: HashMap<u16, Value>,
    pub i2c_ecrits: Vec<(u16, Vec<u8>)>,
}

impl CarteFari {
    pub fn nouvelle(chemin: &str, interne: CarteInterne) -> CarteFari {
        CarteFari { chemin: chemin.to_string(), interne: Mutex::new(Some(interne)), debut: Instant::now(), journal: Mutex::new(Vec::new()), reference: Mutex::new(5.0) }
    }

    pub fn simulee() -> CarteFari {
        let etat = firmata::etat_uno();
        let n = etat.nb_broches();
        CarteFari::nouvelle("simulée", CarteInterne::Simulee(CarteSimulee { etat, modes: vec![None; n], sorties: vec![0.0; n], entrees: HashMap::new(), i2c: HashMap::new(), i2c_ecrits: Vec::new() }))
    }

    pub fn est_simulee(&self) -> bool {
        matches!(*self.interne.verrou(), Some(CarteInterne::Simulee(_)))
    }

    pub fn ouverte(&self) -> bool {
        self.interne.verrou().is_some()
    }

    /// Temps écoulé depuis l'ouverture (ou temps simulé d'une acquisition).
    pub fn t(&self) -> f64 {
        temps_simule().unwrap_or_else(|| self.debut.elapsed().as_secs_f64())
    }

    /// Ce que la carte sait faire (broches, modes, résolutions).
    pub fn etat(&self) -> FariResult<Etat> {
        match self.interne.verrou().as_ref() {
            None => Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => Ok(c.etat.verrou().clone()),
            Some(CarteInterne::Simulee(s)) => Ok(s.etat.clone()),
        }
    }

    pub fn mode(&self, broche: usize) -> Option<u8> {
        match self.interne.verrou().as_ref()? {
            CarteInterne::Reelle(c) => c.mode(broche),
            CarteInterne::Simulee(s) => s.modes.get(broche).copied().flatten(),
        }
    }

    /// Broche désignée par `13`, `"13"`, `"D13"`, `"A0"`.
    pub fn broche(&self, v: &Value) -> FariResult<usize> {
        let e = self.etat()?;
        let n = e.nb_broches();
        let b = match v {
            Value::Int(k) if *k >= 0 => *k as usize,
            Value::Float(x) if x.fract() == 0.0 && *x >= 0.0 => *x as usize,
            Value::Str(s) => {
                let s = s.trim();
                let (a, reste) = match s.strip_prefix(['A', 'a']) {
                    Some(r) => (true, r),
                    None => (false, s.strip_prefix(['D', 'd']).unwrap_or(s)),
                };
                let k: u8 = reste.parse().map_err(|_| err(format!("broche « {s} » inconnue (13, \"D13\", \"A0\"…)")))?;
                if a {
                    e.broche_analogique(k).ok_or_else(|| err(format!("pas d'entrée analogique A{k} sur cette carte")))?
                } else {
                    k as usize
                }
            }
            autre => return Err(err(format!("broche attendue (13, \"A0\"…), reçu {}", autre.to_display()))),
        };
        if b >= n {
            return Err(err(format!("pas de broche {b} (la carte en a {n} : 0 à {})", n.saturating_sub(1))));
        }
        Ok(b)
    }

    pub fn regler_mode(&self, broche: usize, mode: u8) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            None => Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => c.regler_mode(broche, mode).map_err(err),
            Some(CarteInterne::Simulee(s)) => {
                let possibles = s.etat.modes(broche);
                if !possibles.contains(&mode) {
                    return Err(err(format!(
                        "la broche {} ne peut pas être en mode « {} » (modes : {})",
                        s.etat.nom_broche(broche),
                        nom_mode(mode),
                        possibles.iter().map(|m| nom_mode(*m)).collect::<Vec<_>>().join(", ")
                    )));
                }
                s.modes[broche] = Some(mode);
                Ok(())
            }
        }
    }

    fn noter(&self, broche: usize, mode: u8, v: f64) {
        let t = self.t();
        self.journal.verrou().push((t, broche, mode, v));
    }

    pub fn ecrire_numerique(&self, broche: usize, haut: bool) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            None => return Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => c.ecrire_numerique(broche, haut).map_err(err)?,
            Some(CarteInterne::Simulee(s)) => {
                if !s.etat.modes(broche).contains(&SORTIE) {
                    return Err(err(format!("la broche {} ne peut pas être une sortie", s.etat.nom_broche(broche))));
                }
                s.modes[broche] = Some(SORTIE);
                s.sorties[broche] = haut as u8 as f64;
            }
        }
        self.noter(broche, SORTIE, haut as u8 as f64);
        Ok(())
    }

    /// Entrée simulée d'une broche, évaluée maintenant (`None` : aucune).
    fn entree_simulee(&self, i: &mut Interpreter, broche: usize) -> FariResult<Option<Value>> {
        let f = match self.interne.verrou().as_ref() {
            Some(CarteInterne::Simulee(s)) => s.entrees.get(&broche).cloned(),
            _ => None,
        };
        let Some(f) = f else { return Ok(None) };
        let t = self.t();
        appeler(i, &f, vec![Value::Float(t)]).map(Some)
    }

    /// Tension (V) d'une valeur simulée : nombre en volts ou grandeur.
    fn en_volts(v: &Value) -> FariResult<f64> {
        if let Some(x) = v.to_number() {
            return Ok(x);
        }
        if let Some(g) = en_grandeur(v) {
            let volt = crate::science::unite::lire("V").map_err(err)?;
            return g.convertir(&volt).map(|g| g.v).map_err(|_| err(format!("tension attendue pour une entrée analogique simulée, reçu {}", g.afficher())));
        }
        Err(err(format!("tension attendue pour une entrée simulée, reçu {}", v.to_display())))
    }

    pub fn lire_numerique(&self, i: &mut Interpreter, broche: usize, pullup: Option<bool>) -> FariResult<bool> {
        let simulee = {
            let mut g = self.interne.verrou();
            match g.as_mut() {
                None => return Err(ferme(&self.chemin)),
                Some(CarteInterne::Reelle(c)) => return c.lire_numerique(broche, pullup).map_err(err),
                Some(CarteInterne::Simulee(s)) => {
                    if s.modes[broche] == Some(SORTIE) {
                        return Ok(s.sorties[broche] != 0.0);
                    }
                    let voulu = match (pullup, s.modes[broche]) {
                        (Some(true), _) | (None, Some(ENTREE_PULLUP)) => ENTREE_PULLUP,
                        _ => ENTREE,
                    };
                    s.modes[broche] = Some(voulu);
                    voulu == ENTREE_PULLUP
                }
            }
        };
        let reference = *self.reference.verrou();
        Ok(match self.entree_simulee(i, broche)? {
            // Sans rien de branché : niveau haut avec la résistance de tirage.
            None => simulee,
            Some(Value::Bool(b)) => b,
            Some(v @ Value::Science(_)) => Self::en_volts(&v)? >= reference / 2.0,
            Some(v) => v.is_truthy(),
        })
    }

    /// Valeur brute d'une entrée analogique et la résolution (bits).
    pub fn lire_analogique(&self, i: &mut Interpreter, broche: usize) -> FariResult<(u16, u8)> {
        let bits = {
            let mut g = self.interne.verrou();
            match g.as_mut() {
                None => return Err(ferme(&self.chemin)),
                Some(CarteInterne::Reelle(c)) => {
                    let v = c.lire_analogique(broche).map_err(err)?;
                    let bits = c.etat.verrou().resolution(broche, ANALOGIQUE).unwrap_or(10);
                    return Ok((v, bits));
                }
                Some(CarteInterne::Simulee(s)) => {
                    if s.etat.canal(broche).is_none() {
                        return Err(err(format!("la broche {broche} n'est pas une entrée analogique")));
                    }
                    s.modes[broche] = Some(ANALOGIQUE);
                    s.etat.resolution(broche, ANALOGIQUE).unwrap_or(10)
                }
            }
        };
        let max = ((1u32 << bits) - 1) as f64;
        let reference = *self.reference.verrou();
        let volts = match self.entree_simulee(i, broche)? {
            None => 0.0,
            Some(v) => Self::en_volts(&v)?,
        };
        Ok(((volts / reference * max).round().clamp(0.0, max) as u16, bits))
    }

    /// `n` mesures successives d'une entrée analogique (une par période de
    /// la carte réelle, ~19 ms par défaut).
    pub fn echantillons(&self, i: &mut Interpreter, broche: usize, n: usize) -> FariResult<(Vec<u16>, u8)> {
        let reelle = matches!(*self.interne.verrou(), Some(CarteInterne::Reelle(_)));
        if !reelle || n <= 1 {
            let mut v = Vec::with_capacity(n);
            let mut bits = 10;
            for _ in 0..n.max(1) {
                let (x, b) = self.lire_analogique(i, broche)?;
                v.push(x);
                bits = b;
            }
            return Ok((v, bits));
        }
        let g = self.interne.verrou();
        let Some(CarteInterne::Reelle(c)) = g.as_ref() else { return Err(ferme(&self.chemin)) };
        let canal = c.etat.verrou().canal(broche).ok_or_else(|| err(format!("la broche {broche} n'est pas une entrée analogique")))?;
        let bits = c.etat.verrou().resolution(broche, ANALOGIQUE).unwrap_or(10);
        c.demarrer_flux(&[broche], 19).map_err(err)?;
        let mut v = Vec::new();
        let fin = Instant::now() + Duration::from_millis(100 + 40 * n as u64);
        while v.len() < n {
            for (_, k, x) in c.prendre_flux().map_err(err)? {
                if k == canal && v.len() < n {
                    v.push(x);
                }
            }
            if Instant::now() > fin {
                break;
            }
            crate::interruption::verifier()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        c.arreter_flux();
        if v.is_empty() {
            return Err(err(format!("l'entrée A{canal} ne répond pas")));
        }
        Ok((v, bits))
    }

    pub fn ecrire_pwm(&self, broche: usize, rapport: f64) -> FariResult<()> {
        let rapport = rapport.clamp(0.0, 1.0);
        match self.interne.verrou().as_mut() {
            None => return Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => c.ecrire_pwm(broche, rapport).map_err(err)?,
            Some(CarteInterne::Simulee(s)) => {
                if !s.etat.modes(broche).contains(&PWM) {
                    return Err(err(format!("la broche {} n'a pas de PWM (broches PWM : 3, 5, 6, 9, 10, 11)", s.etat.nom_broche(broche))));
                }
                s.modes[broche] = Some(PWM);
                s.sorties[broche] = rapport;
            }
        }
        self.noter(broche, PWM, rapport);
        Ok(())
    }

    pub fn servo(&self, broche: usize, angle: f64) -> FariResult<()> {
        let angle = angle.clamp(0.0, 180.0);
        match self.interne.verrou().as_mut() {
            None => return Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => c.servo(broche, angle).map_err(err)?,
            Some(CarteInterne::Simulee(s)) => {
                if !s.etat.modes(broche).contains(&SERVO) {
                    return Err(err(format!("la broche {} ne peut pas commander un servomoteur", s.etat.nom_broche(broche))));
                }
                s.modes[broche] = Some(SERVO);
                s.sorties[broche] = angle.round();
            }
        }
        self.noter(broche, SERVO, angle.round());
        Ok(())
    }

    pub fn intervalle(&self, ms: u32) -> FariResult<()> {
        match self.interne.verrou().as_ref() {
            None => Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => c.intervalle(ms).map_err(err),
            Some(CarteInterne::Simulee(_)) => Ok(()),
        }
    }

    pub fn i2c_ecrire(&self, adresse: u16, octets: &[u8]) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            None => Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => c.i2c_ecrire(adresse, octets).map_err(err),
            Some(CarteInterne::Simulee(s)) => {
                s.i2c_ecrits.push((adresse, octets.to_vec()));
                Ok(())
            }
        }
    }

    pub fn i2c_lire(&self, i: &mut Interpreter, adresse: u16, registre: Option<u16>, n: usize) -> FariResult<Vec<u8>> {
        let f = match self.interne.verrou().as_ref() {
            None => return Err(ferme(&self.chemin)),
            Some(CarteInterne::Reelle(c)) => return c.i2c_lire(adresse, registre, n).map_err(err),
            Some(CarteInterne::Simulee(s)) => s.i2c.get(&adresse).cloned(),
        };
        let f = f.ok_or_else(|| err(format!("aucun appareil I2C à l'adresse 0x{adresse:02X} (carte simulée : simuler_i2c(carte, adresse, f))")))?;
        let r = appeler(i, &f, vec![registre.map_or(Value::Null, |r| Value::Int(r as i64)), Value::Int(n as i64)])?;
        let octets: Vec<u8> = match &r {
            Value::List(l) => l.0.verrou().iter().map(|v| v.to_number().map(|x| x as i64 as u8).ok_or_else(|| err("i2c simulé : liste d'octets attendue"))).collect::<FariResult<_>>()?,
            v => vec![v.to_number().ok_or_else(|| err("i2c simulé : liste d'octets attendue"))? as i64 as u8],
        };
        Ok(octets.into_iter().take(n).collect())
    }

    /// Branche une entrée simulée (fonction du temps, ou valeur fixe).
    pub fn simuler(&self, broche: usize, f: Value) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            Some(CarteInterne::Simulee(s)) => {
                s.entrees.insert(broche, f);
                Ok(())
            }
            Some(CarteInterne::Reelle(_)) => Err(err("simuler : seulement sur une carte simulée (arduino(\"simulee\"))")),
            None => Err(ferme(&self.chemin)),
        }
    }

    pub fn simuler_i2c(&self, adresse: u16, f: Value) -> FariResult<()> {
        match self.interne.verrou().as_mut() {
            Some(CarteInterne::Simulee(s)) => {
                s.i2c.insert(adresse, f);
                Ok(())
            }
            Some(CarteInterne::Reelle(_)) => Err(err("simuler_i2c : seulement sur une carte simulée (arduino(\"simulee\"))")),
            None => Err(ferme(&self.chemin)),
        }
    }

    /// Valeur courante d'une sortie (0/1, rapport cyclique, angle).
    pub fn sortie(&self, broche: usize) -> Option<f64> {
        if let Some(CarteInterne::Simulee(s)) = self.interne.verrou().as_ref() {
            return s.modes[broche].filter(|m| [SORTIE, PWM, SERVO].contains(m)).map(|_| s.sorties[broche]);
        }
        self.journal.verrou().iter().rev().find(|e| e.1 == broche).map(|e| e.3)
    }

    pub fn fermer(&self) {
        *self.interne.verrou() = None;
    }

    pub fn unite_volt() -> Unite {
        crate::science::unite::lire("V").unwrap_or_default()
    }
}

/// Modes qui font d'une broche une sortie.
pub fn est_sortie(m: u8) -> bool {
    [SORTIE, PWM, SERVO].contains(&m)
}

pub fn est_entree(m: u8) -> bool {
    [ENTREE, ENTREE_PULLUP, ANALOGIQUE, I2C].contains(&m)
}
