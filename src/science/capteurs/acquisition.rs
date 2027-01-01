//! Acquisition de mesures au cours du temps : une fonction Fari, des
//! capteurs de l'ordinateur, un port série ou les broches d'une carte,
//! jusqu'à une durée, un nombre de mesures ou une condition, avec la courbe
//! en direct dans une fenêtre. Le résultat est un tableau de mesures.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use indexmap::IndexMap;

use super::appareil::{self, CarteFari, CarteInterne, PortFari, PortInterne};
use super::systeme::Capteur;
use super::valeurs::{self, Champ};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::science::donnees::tableau::{self, Colonne, Tableau};
use crate::science::grandeur::{fmt_nombre, Grandeur};
use crate::science::unite::Unite;
use crate::science::{en_grandeur, err, g_v};
use crate::value::{FariDict, Value, Verrou as _};

/// Valeurs d'une ligne : (nom s'il est donné, valeur).
type Champs = Vec<(Option<String>, Champ)>;

/// D'où viennent les mesures.
pub enum Source {
    /// Fonction appelée à chaque mesure (avec t en secondes si elle a un paramètre).
    Fonction(Value),
    Systeme(Vec<Capteur>),
    Port(Arc<PortFari>),
    Carte { carte: Arc<CarteFari>, broches: Vec<Broche>, brut: bool },
}

#[derive(Clone)]
pub struct Broche {
    pub numero: usize,
    pub nom: String,
    pub analogique: bool,
}

/// Courbe : aucune, en direct dans une fenêtre, ou image écrite à la fin.
pub enum Trace {
    Aucun,
    Fenetre,
    Fichier(String),
}

pub struct Reglages {
    pub periode: f64,
    pub duree: Option<f64>,
    pub nombre: Option<usize>,
    pub arret: Option<Value>,
    pub simule: bool,
    pub noms: Vec<String>,
    pub unites_liste: Vec<Option<Unite>>,
    pub unites_noms: HashMap<String, Unite>,
    pub fichier: Option<String>,
    pub trace: Trace,
    pub fenetre: Option<f64>,
    pub titre: Option<String>,
    pub options_figure: IndexMap<String, Value>,
    pub reference: f64,
    pub incertitude: bool,
    pub pullup: Option<bool>,
}

// ─── Collecte des valeurs ────────────────────────────────────────────────

enum Cellule {
    Vide,
    G(Grandeur),
    T(String),
}

struct EnCours {
    nom: String,
    unite: Option<Unite>,
    cellules: Vec<Cellule>,
}

struct Collecte {
    t: Vec<f64>,
    colonnes: Vec<EnCours>,
    noms: Vec<String>,
    unites_liste: Vec<Option<Unite>>,
    unites_noms: HashMap<String, Unite>,
    /// Nom d'une valeur seule et sans nom (celui de la fonction mesurée).
    nom_seul: String,
    /// Une première ligne de textes donne les noms (`temps,tension`).
    entete_permise: bool,
}

fn entete(nom: &str, u: &Option<Unite>) -> String {
    match u {
        Some(u) if !u.est_vide() => format!("{nom} ({u})"),
        _ => nom.to_string(),
    }
}

impl Collecte {
    /// Ajoute une ligne ; faux si ce n'en était pas une (vide, en-tête).
    fn ajouter(&mut self, t: f64, champs: Champs) -> FariResult<bool> {
        if champs.is_empty() {
            return Ok(false);
        }
        let textes: Option<Vec<String>> = champs.iter().map(|c| match (&c.0, &c.1) {
            (None, Champ::Texte(s)) => Some(s.clone()),
            _ => None,
        }).collect();
        if let Some(textes) = textes.filter(|_| self.entete_permise) {
            // Une ligne de noms en tête (`temps,tension`) ; la même, répétée
            // plus tard (la carte a redémarré), est passée.
            if self.t.is_empty() && self.noms.is_empty() {
                self.noms = textes;
                return Ok(false);
            }
            if textes == self.noms {
                return Ok(false);
            }
        }
        let n = self.t.len();
        let sans_nom = champs.iter().filter(|c| c.0.is_none()).count();
        let mut k = 0;
        self.t.push(t);
        for (nom, champ) in champs {
            let nom = match nom {
                Some(n) => n,
                None => {
                    let n = if let Some(n) = self.noms.get(k) {
                        n.clone()
                    } else if sans_nom == 1 && self.noms.is_empty() {
                        self.nom_seul.clone()
                    } else {
                        format!("v{}", k + 1)
                    };
                    k += 1;
                    n
                }
            };
            // La colonne t est celle du temps de l'acquisition.
            let nom = if nom == "t" { "t_appareil".to_string() } else { nom };
            let idx = match self.colonnes.iter().position(|c| c.nom == nom) {
                Some(i) => i,
                None => {
                    let mut cellules = Vec::with_capacity(n + 1);
                    cellules.resize_with(n, || Cellule::Vide);
                    self.colonnes.push(EnCours { nom: nom.clone(), unite: None, cellules });
                    self.colonnes.len() - 1
                }
            };
            let imposee = self.unites_noms.get(&nom).cloned().or_else(|| self.unites_liste.get(idx).cloned().flatten());
            let col = &mut self.colonnes[idx];
            if col.cellules.len() > n {
                // Même nom deux fois dans la ligne : la dernière valeur l'emporte.
                col.cellules.pop();
            }
            let cellule = match champ {
                Champ::Texte(s) => Cellule::T(s),
                autre => {
                    let mut g = autre.grandeur().unwrap_or_else(|| Grandeur::nombre(f64::NAN));
                    let sans_dim = g.unite.est_vide();
                    if col.unite.is_none() {
                        col.unite = Some(match (&imposee, sans_dim) {
                            (Some(u), true) => u.clone(),
                            _ => g.unite.clone(),
                        });
                    }
                    let u = col.unite.clone().unwrap_or_default();
                    if sans_dim && !u.est_vide() {
                        // Un nombre seul est dans l'unité de sa colonne.
                        g.unite = u;
                    } else if g.unite != u {
                        g = g.convertir(&u).map_err(|_| err(format!("colonne « {} » : {} ne se convertit pas en {}", col.nom, g.afficher(), u)))?;
                    }
                    Cellule::G(g)
                }
            };
            col.cellules.push(cellule);
        }
        for c in &mut self.colonnes {
            if c.cellules.len() < self.t.len() {
                c.cellules.push(Cellule::Vide);
            }
        }
        Ok(true)
    }

    fn numerique(c: &EnCours) -> bool {
        !c.cellules.iter().any(|x| matches!(x, Cellule::T(_))) || c.cellules.iter().any(|x| matches!(x, Cellule::G(_)))
    }

    fn tableau(&self) -> Tableau {
        let s = crate::science::unite::lire("s").unwrap_or_default();
        let mut colonnes = vec![Colonne::nombres("t", s, self.t.clone(), None)];
        for c in &self.colonnes {
            if !Self::numerique(c) {
                let t = c.cellules.iter().map(|x| if let Cellule::T(s) = x { s.clone() } else { String::new() }).collect();
                colonnes.push(Colonne::textes(&c.nom, t));
                continue;
            }
            let u = c.unite.clone().unwrap_or_default();
            let g: Vec<Grandeur> = c.cellules.iter().map(|x| if let Cellule::G(g) = x { g.clone() } else { Grandeur::new(f64::NAN, u.clone()) }).collect();
            colonnes.push(Colonne::grandeurs(&c.nom, u, &g));
        }
        Tableau { colonnes }
    }

    /// Dernière ligne, pour `arreter_si` : {"t": …, "T": …}.
    fn derniere(&self) -> Value {
        let mut d: IndexMap<String, Value> = IndexMap::new();
        let s = crate::science::unite::lire("s").unwrap_or_default();
        if let Some(t) = self.t.last() {
            d.insert("t".into(), g_v(Grandeur::new(*t, s)));
        }
        for c in &self.colonnes {
            let v = match c.cellules.last() {
                Some(Cellule::G(g)) => g_v(g.clone()),
                Some(Cellule::T(s)) => Value::Str(s.clone()),
                _ => Value::Null,
            };
            d.insert(c.nom.clone(), v);
        }
        Value::Dict(FariDict::nouveau(d))
    }
}

/// Champs d'une valeur rendue par une fonction mesurée.
pub fn champs_de(v: &Value) -> Champs {
    fn un(v: &Value) -> Champ {
        match v {
            Value::Int(n) => Champ::Entier(*n),
            Value::Bool(b) => Champ::Entier(*b as i64),
            Value::Str(s) => Champ::Texte(s.clone()),
            Value::Null => Champ::Reel(f64::NAN),
            autre => match en_grandeur(autre) {
                Some(g) => Champ::Grandeur(g),
                None => match autre.to_number() {
                    Some(x) => Champ::Reel(x),
                    None => Champ::Texte(autre.to_display()),
                },
            },
        }
    }
    match v {
        Value::Null => Vec::new(),
        // Une ligne de texte : lue comme celles d'un port série.
        Value::Str(s) => valeurs::analyser(s),
        Value::List(l) => l.0.verrou().iter().map(|x| (None, un(x))).collect(),
        Value::Dict(d) => d.0.verrou().iter().map(|(k, x)| (Some(k.clone()), un(x))).collect(),
        autre => vec![(None, un(autre))],
    }
}

// ─── Moteur ──────────────────────────────────────────────────────────────

/// Mesures analogiques d'une carte réelle, regroupées en lignes.
struct Regroupement {
    canaux: Vec<u8>,
    valeurs: Vec<Option<u16>>,
    t: Option<Instant>,
}

impl Regroupement {
    fn pousser(&mut self, inst: Instant, canal: u8, v: u16) -> Option<(Instant, Vec<Option<u16>>)> {
        let k = self.canaux.iter().position(|c| *c == canal)?;
        let mut sortie = None;
        if self.valeurs[k].is_some() {
            // Mesure manquée : la ligne part incomplète.
            sortie = self.t.take().map(|t| (t, std::mem::replace(&mut self.valeurs, vec![None; self.canaux.len()])));
        }
        if self.t.is_none() {
            self.t = Some(inst);
        }
        self.valeurs[k] = Some(v);
        if sortie.is_none() && self.valeurs.iter().all(Option::is_some) {
            sortie = self.t.take().map(|t| (t, std::mem::replace(&mut self.valeurs, vec![None; self.canaux.len()])));
        }
        sortie
    }
}

enum Flux {
    /// Mesures prises par Fari à intervalles réguliers.
    Echantillons,
    Port { rx: mpsc::Receiver<(Instant, Result<String, String>)>, arret: Arc<AtomicBool>, fil: Option<std::thread::JoinHandle<()>> },
    Carte { regroupe: Regroupement, analogiques: Vec<Broche>, numeriques: Vec<Broche> },
}

pub struct Acquisition {
    source: Source,
    r: Reglages,
    flux: Flux,
    debut: Instant,
    k: u64,
    collecte: Collecte,
    pub fini: bool,
    csv: Option<(std::io::BufWriter<std::fs::File>, usize)>,
    /// Avec une fenêtre, le temps simulé avance au rythme réel.
    au_rythme: bool,
    bits: HashMap<usize, u8>,
}

fn nom_de_fonction(v: &Value) -> Option<String> {
    match v {
        Value::Func(f) if !f.name.starts_with('<') && !f.name.is_empty() => Some(f.name.clone()),
        _ => None,
    }
}

impl Acquisition {
    pub fn nouvelle(source: Source, r: Reglages) -> FariResult<Acquisition> {
        if !(r.periode > 0.0 && r.periode.is_finite()) {
            return Err(err("la période doit être positive"));
        }
        let reel = match &source {
            Source::Port(p) => !p.simule(),
            Source::Carte { carte, .. } => !carte.est_simulee(),
            Source::Systeme(_) => true,
            Source::Fonction(_) => false,
        };
        if r.simule && reel {
            return Err(err("le temps simulé (\"temps\": \"simule\") ne vaut que pour une fonction ou un appareil simulé"));
        }
        if r.duree.is_none() && r.nombre.is_none() && r.arret.is_none() && (r.simule || !matches!(r.trace, Trace::Fenetre)) {
            return Err(err("donner une durée (\"duree\": 10 s), un nombre de mesures (\"nombre\": 100) ou une condition (\"arreter_si\") — sinon l'acquisition ne finirait pas"));
        }
        let nom_seul = match &source {
            Source::Fonction(f) => nom_de_fonction(f).unwrap_or_else(|| "v".into()),
            _ => "v".into(),
        };
        let entete_permise = matches!(source, Source::Port(_) | Source::Fonction(_));
        let collecte = Collecte { t: Vec::new(), colonnes: Vec::new(), noms: r.noms.clone(), unites_liste: r.unites_liste.clone(), unites_noms: r.unites_noms.clone(), nom_seul, entete_permise };
        let mut a = Acquisition { source, r, flux: Flux::Echantillons, debut: Instant::now(), k: 0, collecte, fini: false, csv: None, au_rythme: false, bits: HashMap::new() };
        a.demarrer()?;
        Ok(a)
    }

    fn demarrer(&mut self) -> FariResult<()> {
        if let Some(f) = &self.r.fichier {
            let fichier = std::fs::File::create(f).map_err(|e| err(format!("« {f} » : {e}")))?;
            self.csv = Some((std::io::BufWriter::new(fichier), 0));
        }
        match &self.source {
            Source::Port(p) => {
                let mut g = p.interne.verrou();
                match g.as_mut() {
                    None => return Err(err(format!("« {} » est fermé", p.chemin))),
                    Some(PortInterne::Reel(port)) => {
                        // Ce qui attendait avant le départ n'en fait pas partie.
                        port.vider();
                        let mut lecteur = port.dupliquer().map_err(err)?;
                        let (tx, rx) = mpsc::channel();
                        let arret = Arc::new(AtomicBool::new(false));
                        let a2 = arret.clone();
                        let fil = std::thread::spawn(move || {
                            while !a2.load(Ordering::SeqCst) {
                                match lecteur.lire_ligne(Duration::from_millis(50)) {
                                    Ok(Some(l)) => {
                                        if tx.send((Instant::now(), Ok(l))).is_err() {
                                            break;
                                        }
                                    }
                                    Ok(None) => {}
                                    Err(e) => {
                                        let _ = tx.send((Instant::now(), Err(e)));
                                        break;
                                    }
                                }
                            }
                        });
                        self.flux = Flux::Port { rx, arret, fil: Some(fil) };
                    }
                    Some(PortInterne::Simule(s)) => {
                        if s.generateur.is_none() {
                            return Err(err("ce port simulé n'envoie rien de lui-même (port_serie(\"simule\", {\"lignes\": f}))"));
                        }
                        s.attente.clear();
                        self.r.periode = s.periode;
                    }
                }
            }
            Source::Carte { carte, broches, .. } => {
                let g = carte.interne.verrou();
                if let Some(CarteInterne::Reelle(c)) = g.as_ref() {
                    let analogiques: Vec<Broche> = broches.iter().filter(|b| b.analogique).cloned().collect();
                    let numeriques: Vec<Broche> = broches.iter().filter(|b| !b.analogique).cloned().collect();
                    for b in &numeriques {
                        c.suivre_numerique(b.numero, self.r.pullup).map_err(err)?;
                    }
                    if !analogiques.is_empty() {
                        let ms = (self.r.periode * 1000.0).round().clamp(1.0, 16383.0) as u32;
                        let nums: Vec<usize> = analogiques.iter().map(|b| b.numero).collect();
                        let canaux: Vec<u8> = {
                            let e = c.etat.verrou();
                            nums.iter().map(|b| e.canal(*b).unwrap_or(127)).collect()
                        };
                        c.demarrer_flux(&nums, ms).map_err(err)?;
                        let n = canaux.len();
                        self.flux = Flux::Carte { regroupe: Regroupement { canaux, valeurs: vec![None; n], t: None }, analogiques, numeriques };
                    }
                }
                let e = match g.as_ref() {
                    Some(CarteInterne::Reelle(c)) => c.etat.verrou().clone(),
                    Some(CarteInterne::Simulee(s)) => s.etat.clone(),
                    None => return Err(err(format!("« {} » est fermée", carte.chemin))),
                };
                for b in broches {
                    self.bits.insert(b.numero, e.resolution(b.numero, super::firmata::ANALOGIQUE).unwrap_or(10));
                }
            }
            _ => {}
        }
        self.debut = Instant::now();
        Ok(())
    }

    fn arreter(&mut self) {
        if let Flux::Port { arret, fil, .. } = &mut self.flux {
            arret.store(true, Ordering::SeqCst);
            if let Some(f) = fil.take() {
                let _ = f.join();
            }
        }
        if let (Flux::Carte { .. }, Source::Carte { carte, .. }) = (&self.flux, &self.source) {
            if let Some(CarteInterne::Reelle(c)) = carte.interne.verrou().as_ref() {
                c.arreter_flux();
            }
        }
        if let Source::Port(p) = &self.source {
            // Port simulé : il reprend au temps présent.
            let _ = p.vider();
        }
    }

    fn tension(&self, broche: usize, brut: u16) -> Grandeur {
        let bits = self.bits.get(&broche).copied().unwrap_or(10);
        let max = ((1u32 << bits) - 1) as f64;
        let q = self.r.reference / max;
        let v = brut as f64 * q;
        if self.r.incertitude {
            // Quantification : un pas de q, loi uniforme.
            Grandeur::mesure(v, q / 12f64.sqrt(), CarteFari::unite_volt())
        } else {
            Grandeur::new(v, CarteFari::unite_volt())
        }
    }

    /// Une mesure prise par Fari, à l'instant t.
    fn echantillon(&mut self, i: &mut Interpreter, t: f64) -> FariResult<Vec<Champs>> {
        match &self.source {
            Source::Fonction(f) => {
                let v = appareil::appeler(i, f, vec![Value::Float(t)])?;
                Ok(match &v {
                    // Plusieurs lignes de texte : une mesure chacune.
                    Value::Str(s) => s.lines().map(valeurs::analyser).collect(),
                    autre => vec![champs_de(autre)],
                })
            }
            Source::Systeme(cs) => Ok(vec![cs
                .iter()
                .map(|c| {
                    let u = crate::science::unite::lire(c.unite).unwrap_or_default();
                    (Some(c.nom.clone()), Champ::Grandeur(Grandeur::new(c.lire().unwrap_or(f64::NAN), u)))
                })
                .collect()]),
            Source::Port(p) => {
                let f = match p.interne.verrou().as_ref() {
                    Some(PortInterne::Simule(s)) => s.generateur.clone().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                let v = appareil::appeler(i, &f, vec![Value::Float(t)])?;
                Ok(appareil::lignes_de(&v).iter().map(|l| valeurs::analyser(l)).collect())
            }
            Source::Carte { carte, broches, brut } => {
                let (carte, broches, brut) = (carte.clone(), broches.clone(), *brut);
                let mut champs = Vec::new();
                for b in &broches {
                    let c = if b.analogique {
                        let (x, bits) = carte.lire_analogique(i, b.numero)?;
                        self.bits.insert(b.numero, bits);
                        if brut {
                            Champ::Entier(x as i64)
                        } else {
                            Champ::Grandeur(self.tension(b.numero, x))
                        }
                    } else {
                        Champ::Entier(carte.lire_numerique(i, b.numero, self.r.pullup)? as i64)
                    };
                    champs.push((Some(b.nom.clone()), c));
                }
                Ok(vec![champs])
            }
        }
    }

    /// Range une ligne et vérifie les conditions d'arrêt.
    fn enregistrer(&mut self, i: &mut Interpreter, t: f64, champs: Champs) -> FariResult<()> {
        if self.fini {
            return Ok(());
        }
        if !matches!(self.flux, Flux::Echantillons) && self.r.duree.is_some_and(|d| t > d + 1e-9) {
            self.fini = true;
            return Ok(());
        }
        if !self.collecte.ajouter(t, champs)? {
            return Ok(());
        }
        self.ecrire_csv()?;
        // Port ou carte : « nombre » compte les lignes reçues (pour une
        // source échantillonnée, les mesures prises : voir `avancer`).
        if !matches!(self.flux, Flux::Echantillons) && self.r.nombre.is_some_and(|n| self.collecte.t.len() >= n) {
            self.fini = true;
        }
        if let Some(f) = self.r.arret.clone() {
            let d = self.collecte.derniere();
            if appareil::appeler(i, &f, vec![d])?.is_truthy() {
                self.fini = true;
            }
        }
        Ok(())
    }

    /// Ligne du fichier CSV écrit au fil de l'acquisition (rien n'est perdu
    /// si le programme s'arrête en route).
    fn ecrire_csv(&mut self) -> FariResult<()> {
        let Some((w, nb)) = &mut self.csv else { return Ok(()) };
        let quoi = |e: std::io::Error| err(format!("écriture du fichier : {e}"));
        if *nb == 0 {
            let mut e = vec!["t (s)".to_string()];
            e.extend(self.collecte.colonnes.iter().map(|c| entete(&c.nom, &c.unite)));
            writeln!(w, "{}", e.iter().map(|x| csv_champ(x)).collect::<Vec<_>>().join(",")).map_err(quoi)?;
            *nb = self.collecte.colonnes.len();
        }
        let k = self.collecte.t.len() - 1;
        let mut l = vec![fmt_nombre(self.collecte.t[k])];
        for c in self.collecte.colonnes.iter().take(*nb) {
            l.push(match &c.cellules[k] {
                Cellule::G(g) if g.v.is_finite() => fmt_nombre(g.v),
                Cellule::T(s) => csv_champ(s),
                _ => String::new(),
            });
        }
        writeln!(w, "{}", l.join(",")).map_err(quoi)?;
        w.flush().map_err(quoi)
    }

    /// Tout ce qui est dû maintenant (sans attendre).
    pub fn avancer(&mut self, i: &mut Interpreter) -> FariResult<()> {
        crate::interruption::verifier()?;
        match &mut self.flux {
            Flux::Echantillons => loop {
                if self.fini {
                    break;
                }
                // Au nanoseconde près : 3 × 0,1 s vaut 0,3 s.
                let tk = (self.k as f64 * self.r.periode * 1e9).round() / 1e9;
                if self.r.duree.is_some_and(|d| tk > d + 1e-9) {
                    self.fini = true;
                    break;
                }
                if self.k == 0 {
                    // La première mesure fixe l'origine des temps.
                    self.debut = Instant::now();
                }
                let ecoule = if self.k == 0 { 0.0 } else { self.debut.elapsed().as_secs_f64() };
                if (!self.r.simule || self.au_rythme) && tk > ecoule {
                    break;
                }
                let t = if self.r.simule { tk } else { ecoule.max(tk) };
                if self.r.simule {
                    appareil::poser_temps_simule(Some(t));
                }
                let r = self.echantillon(i, t);
                appareil::poser_temps_simule(None);
                self.k += 1;
                for champs in r? {
                    self.enregistrer(i, t, champs)?;
                }
                // Autant de mesures que demandé, même si l'une n'a rien donné.
                if self.r.nombre.is_some_and(|n| self.k as usize >= n) {
                    self.fini = true;
                }
                crate::interruption::verifier()?;
            },
            Flux::Port { rx, .. } => {
                let mut recu = Vec::new();
                while let Ok(m) = rx.try_recv() {
                    recu.push(m);
                }
                for (inst, l) in recu {
                    let l = l.map_err(err)?;
                    let t = inst.saturating_duration_since(self.debut).as_secs_f64();
                    self.enregistrer(i, t, valeurs::analyser(&l))?;
                }
                if self.r.duree.is_some_and(|d| self.debut.elapsed().as_secs_f64() > d) {
                    self.fini = true;
                }
            }
            Flux::Carte { .. } => {
                let mesures = match &self.source {
                    Source::Carte { carte, .. } => match carte.interne.verrou().as_ref() {
                        Some(CarteInterne::Reelle(c)) => c.prendre_flux().map_err(err)?,
                        _ => return Err(err("carte fermée pendant l'acquisition")),
                    },
                    _ => Vec::new(),
                };
                let mut lignes = Vec::new();
                if let Flux::Carte { regroupe, .. } = &mut self.flux {
                    for (inst, canal, v) in mesures {
                        if let Some(l) = regroupe.pousser(inst, canal, v) {
                            lignes.push(l);
                        }
                    }
                }
                for (inst, vals) in lignes {
                    let t = inst.saturating_duration_since(self.debut).as_secs_f64();
                    let champs = self.ligne_carte(&vals)?;
                    self.enregistrer(i, t, champs)?;
                }
                if self.r.duree.is_some_and(|d| self.debut.elapsed().as_secs_f64() > d) {
                    self.fini = true;
                }
            }
        }
        Ok(())
    }

    fn ligne_carte(&self, vals: &[Option<u16>]) -> FariResult<Champs> {
        let (Flux::Carte { analogiques, numeriques, .. }, Source::Carte { carte, brut, .. }) = (&self.flux, &self.source) else { return Ok(Vec::new()) };
        let mut champs = Vec::new();
        for (b, v) in analogiques.iter().zip(vals) {
            let c = match v {
                None => Champ::Reel(f64::NAN),
                Some(x) if *brut => Champ::Entier(*x as i64),
                Some(x) => Champ::Grandeur(self.tension(b.numero, *x)),
            };
            champs.push((Some(b.nom.clone()), c));
        }
        if !numeriques.is_empty() {
            let ports = match carte.interne.verrou().as_ref() {
                Some(CarteInterne::Reelle(c)) => c.ports_numeriques(),
                _ => [0; 16],
            };
            for b in numeriques {
                champs.push((Some(b.nom.clone()), Champ::Entier(((ports[b.numero / 8] >> (b.numero % 8)) & 1) as i64)));
            }
        }
        Ok(champs)
    }

    /// Prochain instant où quelque chose est dû.
    fn attente(&self) -> Duration {
        match self.flux {
            Flux::Echantillons if self.r.simule && !self.au_rythme => Duration::ZERO,
            Flux::Echantillons => {
                let tk = self.k as f64 * self.r.periode;
                Duration::from_secs_f64((tk - self.debut.elapsed().as_secs_f64()).max(0.0))
            }
            _ => Duration::from_millis(5),
        }
    }

    /// Jusqu'au bout, sans fenêtre.
    pub fn executer(&mut self, i: &mut Interpreter) -> FariResult<()> {
        while !self.fini {
            self.avancer(i)?;
            if self.fini {
                break;
            }
            let mut d = self.attente();
            // Dormir par petits bouts pour entendre Ctrl-C.
            while !d.is_zero() {
                crate::interruption::verifier()?;
                let pas = d.min(Duration::from_millis(20));
                std::thread::sleep(pas);
                d = d.saturating_sub(pas);
            }
        }
        Ok(())
    }

    /// Figure des mesures (en direct : la fenêtre glissante seulement).
    pub fn dessiner(&self, finale: bool) -> FariResult<()> {
        let mut o = self.r.options_figure.clone();
        let n = self.collecte.t.len();
        let t_fin = self.collecte.t.last().copied().unwrap_or(0.0);
        let titre = match (&self.r.titre, finale) {
            (Some(t), _) => t.clone(),
            (None, true) => format!("Acquisition : {n} mesure{} en {} s", if n > 1 { "s" } else { "" }, fmt_nombre((t_fin * 1000.0).round() / 1000.0)),
            (None, false) => {
                let mut morceaux = vec![format!("t = {} s", fmt_nombre((t_fin * 10.0).round() / 10.0))];
                for c in self.collecte.colonnes.iter().take(4) {
                    if let Some(Cellule::G(g)) = c.cellules.last() {
                        let mut g = g.clone();
                        g.inc.clear();
                        morceaux.push(format!("{} = {}", c.nom, crate::science::grandeur::avec_unite(&fmt_nombre((g.v * 1e4).round() / 1e4), &g.unite)));
                    }
                }
                morceaux.join("   ")
            }
        };
        o.insert("titre".into(), Value::Str(titre));
        if !finale {
            // Axe des temps stable pendant la mesure.
            let (x0, x1) = match (self.r.fenetre, self.r.duree) {
                (Some(f), _) => {
                    let x0 = (t_fin - f).max(0.0);
                    (x0, x0 + f)
                }
                (None, Some(d)) if d > 0.0 => (0.0, d),
                _ => {
                    let mut x1 = 10.0;
                    while x1 < t_fin {
                        x1 *= 2.0;
                    }
                    (0.0, x1)
                }
            };
            o.insert("xmin".into(), Value::Float(x0));
            o.insert("xmax".into(), Value::Float(x1));
        }
        crate::maths::courbes::nouvelle_figure(&o)?;
        let numeriques: Vec<&EnCours> = self.collecte.colonnes.iter().filter(|c| Collecte::numerique(c)).collect();
        let y = if numeriques.len() == 1 { entete(&numeriques[0].nom, &numeriques[0].unite) } else { String::new() };
        crate::maths::courbes::etiquettes_par_defaut("t (s)", &y);
        let debut = match (finale, self.r.fenetre) {
            (false, Some(f)) => t_fin - f,
            _ => f64::NEG_INFINITY,
        };
        let vide = IndexMap::new();
        for c in &numeriques {
            let pts: Vec<(f64, f64)> = self
                .collecte
                .t
                .iter()
                .zip(&c.cellules)
                .filter(|(t, _)| **t >= debut)
                .filter_map(|(t, x)| if let Cellule::G(g) = x { g.v.is_finite().then_some((*t, g.v)) } else { None })
                .collect();
            let nom = if numeriques.len() > 1 { Some(entete(&c.nom, &c.unite)) } else { None };
            if pts.len() <= 60 {
                crate::maths::courbes::ajouter_points_relies(pts, nom, &vide)?;
            } else {
                crate::maths::courbes::ajouter_ligne(pts, nom, &vide)?;
            }
        }
        Ok(())
    }

    /// Fin : arrêt des fils, fichier complet, tableau.
    pub fn terminer(mut self) -> FariResult<Tableau> {
        self.arreter();
        let t = self.collecte.tableau();
        if let Some((mut w, _)) = self.csv.take() {
            let _ = w.flush();
            drop(w);
            if let Some(f) = &self.r.fichier {
                // Réécrit en entier : toutes les colonnes et les incertitudes.
                std::fs::write(f, tableau::ecrire_csv(&t, ',', false)).map_err(|e| err(format!("« {f} » : {e}")))?;
            }
        }
        Ok(t)
    }

    pub fn lancer(mut self, i: &mut Interpreter) -> FariResult<Tableau> {
        let sans_fenetre = std::env::var("FARI_JEU_SANS_FENETRE").is_ok_and(|v| !v.is_empty() && v != "0");
        let r = match &self.r.trace {
            Trace::Fenetre => {
                // Sans écran (essais), quelques images sont dessinées pour rien.
                self.au_rythme = !sans_fenetre;
                let titre = self.r.titre.clone().unwrap_or_else(|| "Fari — acquisition".into());
                let r = crate::maths::courbes::afficher_direct(i, &titre, &mut |i| {
                    if !self.fini {
                        self.avancer(i)?;
                        self.dessiner(self.fini)?;
                    }
                    Ok(!self.fini)
                });
                match r {
                    Ok(_) if sans_fenetre && !self.fini => self.executer(i),
                    // Fenêtre fermée avant la fin : l'acquisition s'arrête là.
                    Ok(_) => Ok(()),
                    Err(e) if e.message.starts_with("impossible d'ouvrir la fenêtre") && !self.fini => {
                        eprintln!("Pas de fenêtre ({}) : acquisition sans courbe.", e.message);
                        self.au_rythme = false;
                        self.executer(i)
                    }
                    Err(e) => Err(e),
                }
            }
            _ => self.executer(i),
        };
        if let Err(e) = r {
            self.arreter();
            return Err(e);
        }
        if !matches!(self.r.trace, Trace::Aucun) {
            self.dessiner(true)?;
        }
        let chemin = if let Trace::Fichier(f) = &self.r.trace { Some(f.clone()) } else { None };
        let t = self.terminer()?;
        if let Some(f) = chemin {
            crate::maths::courbes::enregistrer_figure_courante(i, &f)?;
        }
        Ok(t)
    }
}

fn csv_champ(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

// Par un pseudo-terminal : les ports série de Fari sont propres à Linux.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::science::capteurs::{firmata, serie};
    use std::io::Read;

    fn reglages(nombre: usize) -> Reglages {
        Reglages {
            periode: 0.01,
            duree: None,
            nombre: Some(nombre),
            arret: None,
            simule: false,
            noms: Vec::new(),
            unites_liste: Vec::new(),
            unites_noms: HashMap::new(),
            fichier: None,
            trace: Trace::Aucun,
            fenetre: None,
            titre: None,
            options_figure: IndexMap::new(),
            reference: 5.0,
            incertitude: true,
            pullup: None,
        }
    }

    /// Un appareil qui envoie un en-tête puis une ligne toutes les 10 ms,
    /// lu par un vrai port série (pseudo-terminal).
    #[test]
    fn port_serie_reel() {
        let (mut maitre, chemin) = serie::pseudo_terminal();
        let port = Arc::new(PortFari { chemin: chemin.clone(), vitesse: 115200, interne: std::sync::Mutex::new(Some(PortInterne::Reel(serie::Port::ouvrir(&chemin, 115200).unwrap()))) });
        // Avant le départ : jeté.
        maitre.write_all(b"vieux,reste\n").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        let mut i = Interpreter::new();
        let acq = Acquisition::nouvelle(Source::Port(port), reglages(4)).unwrap();
        std::thread::spawn(move || {
            maitre.write_all(b"x,y\r\n").unwrap();
            for k in 0..20 {
                std::thread::sleep(Duration::from_millis(10));
                if maitre.write_all(format!("{k},{}\r\n", k * k).as_bytes()).is_err() {
                    break;
                }
            }
        });
        let t = acq.lancer(&mut i).unwrap();
        assert_eq!(t.noms(), ["t", "x", "y"]);
        assert_eq!(t.colonne("x").unwrap().v, [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(t.colonne("y").unwrap().v, [0.0, 1.0, 4.0, 9.0]);
        let ts = &t.colonne("t").unwrap().v;
        assert!(ts.windows(2).all(|w| w[1] > w[0]), "{ts:?}");
    }

    /// Une carte Firmata factice qui envoie A0 et A1 toutes les 10 ms.
    #[test]
    fn carte_firmata_en_flux() {
        let (maitre, chemin) = serie::pseudo_terminal();
        let mut lecture = maitre.try_clone().unwrap();
        let mut ecriture = maitre;
        std::thread::spawn(move || {
            let mut buf = [0u8; 256];
            let mut recu = Vec::new();
            let mut repondu = false;
            let mut k = 0u16;
            loop {
                // Lecture sans blocage : l'appareil parle aussi de lui-même.
                let mut p = libc::pollfd { fd: std::os::fd::AsRawFd::as_raw_fd(&lecture), events: libc::POLLIN, revents: 0 };
                // SAFETY : un pollfd valide.
                if unsafe { libc::poll(&mut p, 1, 10) } > 0 {
                    match lecture.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => recu.extend_from_slice(&buf[..n]),
                    }
                }
                if !repondu && recu.windows(3).any(|w| w == [0xF0, 0x6B, 0xF7]) {
                    ecriture.write_all(&firmata::reponses_uno()).unwrap();
                    repondu = true;
                }
                let a0 = recu.windows(2).any(|w| w == [0xC0, 1]);
                let a1 = recu.windows(2).any(|w| w == [0xC1, 1]);
                if a0 && a1 {
                    // A0 monte de 10 en 10, A1 vaut 1023 (5 V).
                    let v = k * 10;
                    let r = ecriture.write_all(&[0xE0, (v & 0x7F) as u8, (v >> 7) as u8, 0xE1, 0x7F, 0x07]);
                    if r.is_err() {
                        break;
                    }
                    k += 1;
                }
            }
        });
        let carte = Arc::new(CarteFari::nouvelle(&chemin, CarteInterne::Reelle(firmata::Carte::connecter(&chemin, 57600, Duration::ZERO).unwrap())));
        let broches = vec![Broche { numero: 14, nom: "A0".into(), analogique: true }, Broche { numero: 15, nom: "A1".into(), analogique: true }];
        let mut i = Interpreter::new();
        let acq = Acquisition::nouvelle(Source::Carte { carte, broches, brut: false }, reglages(5)).unwrap();
        let t = acq.lancer(&mut i).unwrap();
        assert_eq!(t.noms(), ["t", "A0", "A1"]);
        let a0 = &t.colonne("A0").unwrap().v;
        assert_eq!(a0.len(), 5);
        // Valeurs successives (10 pas de 5/1023 V entre deux lignes).
        assert!(a0.windows(2).all(|w| ((w[1] - w[0]) - 50.0 / 1023.0).abs() < 1e-9), "{a0:?}");
        assert!(t.colonne("A1").unwrap().v.iter().all(|v| (*v - 5.0).abs() < 1e-12));
        let u = t.colonne("A0").unwrap().u().unwrap();
        assert!((u[0] - 5.0 / 1023.0 / 12f64.sqrt()).abs() < 1e-12);
    }
}
