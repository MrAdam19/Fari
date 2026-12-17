//! Mise en mesures : d'un morceau (notes à des instants quelconques) à une
//! écriture musicale (mesures, voix, figures de notes notables, liaisons,
//! nolets). Commun aux partitions dessinées et aux formats ABC, LilyPond
//! et MusicXML.

use num_integer::Integer;
use num_traits::{One, Zero};

use super::accord::Accord;
use super::gamme::Gamme;
use super::hauteur::Hauteur;
use super::morceau::{self, t, Articulation, Evenement, Morceau, Piste, Temps};

/// Figure de note : `base` = 0 ronde, 1 blanche, 2 noire, 3 croche…,
/// -1 brève ; `points` ; nolet (n notes pour m) éventuel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure {
    pub base: i32,
    pub points: u8,
    pub nolet: Option<(u32, u32)>,
}

impl Figure {
    /// Durée écrite (sans le nolet), en noires.
    pub fn duree_ecrite(&self) -> Temps {
        let b = valeur_base(self.base);
        let mut d = b;
        let mut x = b;
        for _ in 0..self.points {
            x /= 2;
            d += x;
        }
        d
    }

    /// Durée réelle, en noires.
    pub fn duree(&self) -> Temps {
        match self.nolet {
            Some((n, m)) => self.duree_ecrite() * t(m as i64, n as i64),
            None => self.duree_ecrite(),
        }
    }

    /// Nom anglais du type (MusicXML) : whole, half, quarter, eighth, 16th…
    pub fn type_anglais(&self) -> &'static str {
        match self.base {
            ..=-2 => "long",
            -1 => "breve",
            0 => "whole",
            1 => "half",
            2 => "quarter",
            3 => "eighth",
            4 => "16th",
            5 => "32nd",
            6 => "64th",
            _ => "128th",
        }
    }

    /// Dénominateur LilyPond / ABC : 1, 2, 4, 8… (brève : 0).
    pub fn denominateur(&self) -> i64 {
        if self.base < 0 { 0 } else { 1 << self.base.min(10) }
    }
}

/// Valeur d'une figure sans point, en noires : ronde 4, blanche 2…
pub fn valeur_base(base: i32) -> Temps {
    if base <= 2 { Temps::from_integer(1 << (2 - base).min(30)) } else { t(1, 1 << (base - 2).min(30)) }
}

/// Figure exacte d'une durée (en noires), si elle existe ; nolets 3:2,
/// 5:4, 6:4, 7:4 et 9:8 compris.
pub fn figure_de(d: Temps) -> Option<Figure> {
    if d <= Temps::zero() {
        return None;
    }
    let simple = |d: Temps| -> Option<(i32, u8)> {
        for base in -1..=8 {
            let b = valeur_base(base);
            let mut x = b;
            let mut s = b;
            for points in 0..=3u8 {
                if s == d {
                    return Some((base, points));
                }
                x /= 2;
                s += x;
            }
        }
        None
    };
    if let Some((base, points)) = simple(d) {
        return Some(Figure { base, points, nolet: None });
    }
    for (n, m) in [(3u32, 2u32), (5, 4), (6, 4), (7, 4), (9, 8), (3, 4)] {
        if let Some((base, points)) = simple(d * t(n as i64, m as i64)) {
            return Some(Figure { base, points, nolet: Some((n, m)) });
        }
    }
    None
}

/// Morceau d'une note (ou d'un silence) dans une mesure.
#[derive(Clone, Debug)]
pub struct Element {
    pub debut: Temps,
    pub duree: Temps,
    pub figure: Figure,
    /// Vide : silence.
    pub notes: Vec<Hauteur>,
    /// Lié au suivant (même note, découpée).
    pub lie: bool,
    /// Suite d'un élément lié.
    pub suite: bool,
    pub articulation: Articulation,
    pub nuance: Option<String>,
    pub parole: Option<String>,
    /// Silence de remplissage (voix secondaire sans rien à jouer).
    pub invisible: bool,
    /// Début (Some(n, m)) / fin d'un groupe de nolet.
    pub nolet_debut: Option<(u32, u32)>,
    pub nolet_fin: bool,
    pub force: f32,
}

impl Element {
    pub fn silence(&self) -> bool {
        self.notes.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct Mesure {
    /// 0 pour une levée, puis 1, 2…
    pub numero: usize,
    pub debut: Temps,
    pub duree: Temps,
    pub signature: (u32, u32),
    /// La signature (chiffrage) change ici (ou c'est la première).
    pub nouvelle_signature: bool,
    pub tempo: Option<f64>,
    pub voix: Vec<Vec<Element>>,
    /// Symboles d'accords : (début, accord).
    pub accords: Vec<(Temps, Accord)>,
    /// Incomplète (levée ou dernière mesure).
    pub incomplete: bool,
}

/// Grille fine des durées notées : 1/480 de noire (nolets jusqu'à 5 et
/// 3 imbriqués, triples croches).
fn arrondir(x: Temps) -> Temps {
    let g = Temps::from_integer(480);
    (x * g).round() / g
}

/// Répartit les notes d'une piste en voix : notes simultanées de même
/// durée = accord ; chevauchement = voix suivante.
pub fn repartir_voix(p: &Piste) -> Vec<Vec<Vec<Evenement>>> {
    let mut voix: Vec<Vec<Vec<Evenement>>> = Vec::new();
    let mut evts: Vec<Evenement> = p.evenements.iter().filter(|e| e.duree > Temps::zero()).cloned().collect();
    for e in &mut evts {
        e.debut = arrondir(e.debut);
        e.duree = arrondir(e.duree).max(t(1, 480));
    }
    evts.sort_by(|a, b| a.voix.cmp(&b.voix).then(a.debut.cmp(&b.debut)).then(b.duree.cmp(&a.duree)).then(a.note.midi().cmp(&b.note.midi())));
    for e in evts {
        let mut place = false;
        for v in voix.iter_mut() {
            let dernier = v.last().expect("groupe");
            let d0 = &dernier[0];
            if d0.voix == e.voix && d0.debut == e.debut && d0.duree == e.duree {
                if !dernier.iter().any(|x| x.note.midi() == e.note.midi()) {
                    v.last_mut().expect("groupe").push(e.clone());
                }
                place = true;
                break;
            }
            if d0.voix == e.voix && d0.fin() <= e.debut {
                v.push(vec![e.clone()]);
                place = true;
                break;
            }
        }
        if !place {
            voix.push(vec![vec![e]]);
        }
    }
    // Voix dans l'ordre : la plus aiguë d'abord.
    voix.sort_by_key(|v| {
        let n = v.iter().map(|g| g.len()).sum::<usize>().max(1);
        -(v.iter().flat_map(|g| g.iter()).map(|e| e.note.midi() as i64).sum::<i64>() / n as i64)
    });
    voix
}

/// Pulsation d'une mesure, en noires : noire en x/4, noire pointée en
/// 6/8, 9/8, 12/8, blanche en x/2, croche en x/8 sinon.
pub fn pulsation(signature: (u32, u32)) -> Temps {
    let (n, d) = signature;
    if d >= 8 && n % 3 == 0 && n > 3 {
        valeur_base(d.trailing_zeros() as i32) * 3
    } else {
        valeur_base(d.max(1).trailing_zeros() as i32)
    }
}

/// Une figure peut-elle s'écrire d'un seul tenant de `x` à `x + d` (positions
/// relatives à la mesure) sans cacher la pulsation ?
fn lisible(x: Temps, d: Temps, f: &Figure, silence: bool, signature: (u32, u32), duree_mesure: Temps) -> bool {
    let p = pulsation(signature);
    let x1 = x + d;
    let sur_temps = |y: Temps| (y % p).is_zero();
    let compose = (p.reduced().numer() % 3) == 0;
    // Moitié de mesure (4/4, 2/2, 12/8…) : à ne pas cacher, sauf en
    // commençant sur un temps.
    let moitie = if (signature.0 == 4 || signature.0 == 12 || signature.0 == 2 && signature.1 == 2) && duree_mesure > Temps::zero() { Some(duree_mesure / 2) } else { None };
    if silence {
        // Silences : jamais pointés en mesure simple, toujours alignés sur
        // leur propre valeur (ou sur la pulsation).
        if f.points > 0 && !(compose && (x % d).is_zero()) {
            return d == duree_mesure && x.is_zero();
        }
        return (x % d).is_zero() || (sur_temps(x) && sur_temps(x1) && d <= p);
    }
    if sur_temps(x) {
        // Une valeur qui commence sur un temps et finit sur un temps (blanche
        // pointée sur le 2e temps comprise), ou qui tient dans le temps.
        return sur_temps(x1) || d <= p;
    }
    // Hors temps : dans le même temps, ou syncope simple (croche-noire-croche)
    // dans la même moitié de mesure.
    let debut_temps = (x / p).floor() * p;
    if x1 <= debut_temps + p {
        return true;
    }
    let syncope = f.points == 0 && d <= p && (x % (d / 2)).is_zero();
    let traverse_moitie = moitie.is_some_and(|m| x < m && x1 > m);
    syncope && !traverse_moitie
}

/// Découpe `[debut, fin[` (dans une mesure commençant à `m0`) en figures
/// notables qui montrent la pulsation (liaisons entre elles).
pub fn decouper_duree(debut: Temps, fin: Temps, m0: Temps, signature: (u32, u32), silence: bool) -> Vec<(Temps, Figure)> {
    let mut v = Vec::new();
    let duree_mesure = morceau::duree_mesure(signature);
    let p = pulsation(signature);
    let mut candidats: Vec<Figure> = Vec::new();
    for base in -1..=8 {
        for points in 0..=2u8 {
            candidats.push(Figure { base, points, nolet: None });
        }
    }
    candidats.sort_by_key(|f| std::cmp::Reverse(f.duree()));
    let mut x = debut;
    while x < fin {
        let rel = x - m0;
        let reste = fin - x;
        // Nolets : position ou durée hors des puissances de deux.
        if !puissance_de_deux(reste) || !puissance_de_deux(rel) {
            if let Some(f) = figure_de(reste).filter(|_| reste <= p || (rel % p).is_zero()) {
                v.push((x, f));
                break;
            }
            // Jusqu'à la prochaine position « ronde » : temps, demi-temps…
            let mut fait = false;
            let mut u = p;
            for _ in 0..6 {
                let b = ((rel / u).floor() + Temps::one()) * u;
                if b - rel <= reste {
                    if let Some(f) = figure_de(b - rel) {
                        v.push((x, f));
                        x += b - rel;
                        fait = true;
                        break;
                    }
                }
                u /= 2;
            }
            if fait {
                continue;
            }
            if let Some(f) = figure_de(reste) {
                v.push((x, f));
                break;
            }
            // Dernier recours : la plus petite valeur.
            let d = reste.min(valeur_base(8));
            v.push((x, figure_de(d).unwrap_or(Figure { base: 8, points: 0, nolet: None })));
            x += d;
            continue;
        }
        let choisi = candidats.iter().find(|f| {
            let d = f.duree();
            d <= reste && lisible(rel, d, f, silence, signature, duree_mesure)
        });
        match choisi {
            Some(f) => {
                v.push((x, *f));
                x += f.duree();
            }
            None => {
                // Rien de lisible : la plus grande valeur qui tient.
                let f = candidats.iter().find(|f| f.duree() <= reste && f.points == 0).copied().unwrap_or(Figure { base: 8, points: 0, nolet: None });
                v.push((x, f));
                x += f.duree();
            }
        }
    }
    v
}

/// Mesures d'une piste.
pub fn mesures(m: &Morceau, piste: usize) -> Vec<Mesure> {
    let Some(p) = m.pistes.get(piste) else { return Vec::new() };
    let fin = arrondir(m.fin()).max(m.anacrouse);
    let barres = m.barres(fin);
    let mut mesures: Vec<Mesure> = Vec::new();
    let mut signature_prec: Option<(u32, u32)> = None;
    for (k, w) in barres.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        if a >= fin && k > 0 {
            break;
        }
        let signature = m.mesure_a(a);
        let tempo = if k == 0 { Some(m.tempo) } else { m.tempos.iter().find(|(x, _)| *x >= a && *x < b).map(|x| x.1) };
        let numero = if m.anacrouse.is_zero() { k + 1 } else { k };
        let complete = morceau::duree_mesure(signature);
        mesures.push(Mesure {
            numero,
            debut: a,
            duree: b - a,
            signature,
            nouvelle_signature: signature_prec != Some(signature),
            tempo,
            voix: Vec::new(),
            accords: p.accords.iter().filter(|(x, _)| *x >= a && *x < b).cloned().collect(),
            incomplete: b - a != complete,
        });
        signature_prec = Some(signature);
    }
    if mesures.is_empty() {
        let s = m.mesure;
        mesures.push(Mesure { numero: 1, debut: Temps::zero(), duree: morceau::duree_mesure(s), signature: s, nouvelle_signature: true, tempo: Some(m.tempo), voix: Vec::new(), accords: Vec::new(), incomplete: false });
    }
    // Dernière mesure : jusqu'à la fin du morceau (complétée par des silences).
    let voix = repartir_voix(p);
    let nb_voix = voix.len().max(1);
    for mes in &mut mesures {
        mes.voix = vec![Vec::new(); nb_voix];
    }
    for (iv, v) in voix.iter().enumerate() {
        // Chaque voix : silences + groupes, découpés aux barres.
        let mut pos = Temps::zero();
        let mut groupes: Vec<Option<&Vec<Evenement>>> = Vec::new();
        let mut bornes: Vec<(Temps, Temps)> = Vec::new();
        for g in v {
            let e0 = &g[0];
            if e0.debut > pos {
                groupes.push(None);
                bornes.push((pos, e0.debut));
            }
            groupes.push(Some(g));
            bornes.push((e0.debut, e0.fin()));
            pos = e0.fin();
        }
        let fin_voix = mesures.last().map(|x| x.debut + x.duree).unwrap_or(fin);
        if pos < fin_voix {
            groupes.push(None);
            bornes.push((pos, fin_voix));
        }
        for (g, (a, b)) in groupes.iter().zip(bornes) {
            for mes in mesures.iter_mut() {
                let (m0, m1) = (mes.debut, mes.debut + mes.duree);
                let (x0, x1) = (a.max(m0), b.min(m1));
                if x1 <= x0 {
                    continue;
                }
                let morceaux = decouper_duree(x0, x1, m0, mes.signature, g.is_none());
                let n = morceaux.len();
                for (k, (x, f)) in morceaux.into_iter().enumerate() {
                    let premier = x == a;
                    let dernier = k + 1 == n && x1 == b;
                    let el = match g {
                        Some(g) => {
                            let e0 = &g[0];
                            let mut art = if premier { e0.articulation } else { Articulation::default() };
                            art.point_orgue = dernier && g.iter().any(|e| e.articulation.point_orgue);
                            Element {
                                debut: x,
                                duree: f.duree(),
                                figure: f,
                                notes: g.iter().map(|e| e.note).collect(),
                                lie: !dernier,
                                suite: !premier,
                                articulation: art,
                                nuance: if premier { g.iter().find_map(|e| e.nuance.clone()) } else { None },
                                parole: if premier { g.iter().find_map(|e| e.parole.clone()) } else { None },
                                invisible: false,
                                nolet_debut: None,
                                nolet_fin: false,
                                force: e0.force,
                            }
                        }
                        None => Element {
                            debut: x,
                            duree: f.duree(),
                            figure: f,
                            notes: Vec::new(),
                            lie: false,
                            suite: false,
                            articulation: Articulation::default(),
                            nuance: None,
                            parole: None,
                            invisible: iv > 0,
                            nolet_debut: None,
                            nolet_fin: false,
                            force: 0.0,
                        },
                    };
                    mes.voix[iv].push(el);
                }
            }
        }
    }
    for mes in &mut mesures {
        for v in &mut mes.voix {
            fusionner_silences(v, mes.debut, mes.signature);
            marquer_nolets(v);
        }
        // Voix secondaires entièrement vides : retirées de la mesure.
        let mut i = 1;
        while i < mes.voix.len() {
            if mes.voix[i].iter().all(|e| e.silence()) {
                for e in &mut mes.voix[i] {
                    e.invisible = true;
                }
            }
            i += 1;
        }
    }
    mesures
}

/// Silences consécutifs fusionnés quand une figure les couvre (deux
/// demi-soupirs → un soupir, mesure vide → pause).
fn fusionner_silences(v: &mut Vec<Element>, m0: Temps, signature: (u32, u32)) {
    let total: Temps = v.iter().map(|e| e.duree).sum();
    if !v.is_empty() && v.iter().all(|e| e.silence()) {
        // Mesure entière de silence : une pause (ronde) centrée.
        let inv = v[0].invisible;
        let f = figure_de(total).filter(|f| f.nolet.is_none()).unwrap_or(Figure { base: 0, points: 0, nolet: None });
        let mut e = v[0].clone();
        e.figure = if total == morceau::duree_mesure(signature) { Figure { base: 0, points: 0, nolet: None } } else { f };
        e.duree = total;
        e.invisible = inv;
        *v = vec![e];
        return;
    }
    let mut i = 0;
    while i + 1 < v.len() {
        if v[i].silence() && v[i + 1].silence() && v[i].figure.nolet.is_none() && v[i + 1].figure.nolet.is_none() {
            let d = v[i].duree + v[i + 1].duree;
            let rel = v[i].debut - m0;
            if let Some(f) = figure_de(d).filter(|f| f.nolet.is_none() && f.points == 0) {
                if (rel % valeur_base(f.base)).is_zero() {
                    v[i].duree = d;
                    v[i].figure = f;
                    v.remove(i + 1);
                    continue;
                }
            }
        }
        i += 1;
    }
}

/// Groupes de nolets : du premier élément en nolet jusqu'au retour sur une
/// position « ronde » (dénominateur puissance de deux).
fn marquer_nolets(v: &mut [Element]) {
    let mut i = 0;
    while i < v.len() {
        if let Some(nm) = v[i].figure.nolet {
            let mut j = i;
            let mut fin = v[i].debut + v[i].duree;
            while j + 1 < v.len() && !puissance_de_deux(fin) && v[j + 1].figure.nolet == Some(nm) {
                j += 1;
                fin = v[j].debut + v[j].duree;
            }
            v[i].nolet_debut = Some(nm);
            v[j].nolet_fin = true;
            i = j + 1;
        } else {
            i += 1;
        }
    }
}

fn puissance_de_deux(x: Temps) -> bool {
    let d = *x.reduced().denom();
    d > 0 && (d & (d - 1)) == 0
}

/// Altérations à écrire, mesure par mesure, compte tenu de l'armure :
/// pour chaque note, `Some(alteration)` s'il faut l'écrire (bécarre = 0).
pub struct Alterations {
    armure: [i8; 7],
    mesure: std::collections::HashMap<(u8, i32), i8>,
}

impl Alterations {
    pub fn new(ton: Option<&Gamme>) -> Self {
        let mut armure = [0i8; 7];
        if let Some(g) = ton {
            for h in g.armure() {
                armure[h.lettre as usize] = h.alteration;
            }
        }
        Alterations { armure, mesure: std::collections::HashMap::new() }
    }

    pub fn nouvelle_mesure(&mut self) {
        self.mesure.clear();
    }

    pub fn armure(&self, lettre: u8) -> i8 {
        self.armure[lettre as usize % 7]
    }

    /// L'altération à écrire devant `h` (et la retient pour la mesure).
    pub fn ecrire(&mut self, h: &Hauteur) -> Option<i8> {
        let cle = (h.lettre, h.octave.unwrap_or(4));
        let attendue = self.mesure.get(&cle).copied().unwrap_or(self.armure[h.lettre as usize % 7]);
        if attendue == h.alteration {
            None
        } else {
            self.mesure.insert(cle, h.alteration);
            Some(h.alteration)
        }
    }

    /// Note liée depuis la mesure précédente : l'altération reste valable
    /// sans être réécrite.
    pub fn retenir(&mut self, h: &Hauteur) {
        self.mesure.insert((h.lettre, h.octave.unwrap_or(4)), h.alteration);
    }
}

/// PGCD des durées d'une liste (unité commune pour ABC).
pub fn unite_commune(durees: &[Temps]) -> Temps {
    let mut num = 0i64;
    let mut den = 1i64;
    for d in durees {
        let d = d.reduced();
        den = den.lcm(d.denom());
    }
    for d in durees {
        let x = (*d * Temps::from_integer(den)).to_integer();
        num = num.gcd(&x);
    }
    if num == 0 { Temps::one() } else { t(num, den) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musique::morceau::t_entier;
    use crate::musique::notation;

    fn morceau(texte: &str) -> Morceau {
        let p = notation::lire(texte, &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("p", crate::musique::synthe::instrument::defaut());
        piste.evenements = p.evenements.clone();
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        m
    }

    fn figures(m: &Morceau) -> Vec<Vec<String>> {
        mesures(m, 0)
            .iter()
            .map(|x| {
                x.voix[0]
                    .iter()
                    .map(|e| {
                        let mut s = if e.silence() { "r".to_string() } else { e.notes[0].nom(false) };
                        s.push_str(&format!("{}", e.figure.denominateur()));
                        for _ in 0..e.figure.points {
                            s.push('.');
                        }
                        if let Some((n, _)) = e.figure.nolet {
                            s.push_str(&format!("/{n}"));
                        }
                        if e.lie {
                            s.push('~');
                        }
                        s
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn figures_exactes() {
        assert_eq!(figure_de(t(3, 2)), Some(Figure { base: 2, points: 1, nolet: None }));
        assert_eq!(figure_de(t(1, 3)), Some(Figure { base: 3, points: 0, nolet: Some((3, 2)) }));
        assert_eq!(figure_de(t_entier(4)), Some(Figure { base: 0, points: 0, nolet: None }));
        assert_eq!(figure_de(t(7, 4)), Some(Figure { base: 2, points: 2, nolet: None }));
        assert_eq!(figure_de(t(2, 5)), Some(Figure { base: 3, points: 0, nolet: Some((5, 4)) }));
    }

    #[test]
    fn decoupage_en_mesures() {
        let m = morceau("do:3 ré:2 mi:3 fa:1/2 sol:1 la:5/2");
        assert_eq!(figures(&m), vec![vec!["do32.", "ré34~"], vec!["ré34", "mi32."], vec!["fa38", "sol34", "la38~", "la32"]]);
        let m = morceau("3(do:1/2 ré mi) fa:1 sol:2 |");
        assert_eq!(figures(&m), vec![vec!["do38/3", "ré38/3", "mi38/3", "fa34", "sol32"]]);
        let m = morceau("mesure:6/8 do:3/2 ré:1/2 mi fa | sol:3 |");
        assert_eq!(figures(&m), vec![vec!["do34.", "ré38", "mi38", "fa38"], vec!["sol32."]]);
        let m = morceau("do:1 - - - | - - ré:2 |");
        assert_eq!(figures(&m), vec![vec!["do34", "r4", "r2"], vec!["r2", "ré32"]]);
        let m = morceau("do:1 - - - | - - - - | ré:4 |");
        assert_eq!(figures(&m), vec![vec!["do34", "r4", "r2"], vec!["r1"], vec!["ré31"]]);
        let m = morceau("do:1/2 ré:1 mi:1/2 fa:2 |");
        assert_eq!(figures(&m), vec![vec!["do38", "ré34", "mi38", "fa32"]]);
    }

    #[test]
    fn alterations_dans_la_mesure() {
        let g = crate::musique::gamme::lire("ré majeur").unwrap();
        let mut a = Alterations::new(Some(&g));
        let fad = crate::musique::hauteur::lire("fa#4").unwrap();
        let fa = crate::musique::hauteur::lire("fa4").unwrap();
        assert_eq!(a.ecrire(&fad), None);
        assert_eq!(a.ecrire(&fa), Some(0));
        assert_eq!(a.ecrire(&fa), None);
        assert_eq!(a.ecrire(&fad), Some(1));
        a.nouvelle_mesure();
        assert_eq!(a.ecrire(&fad), None);
    }
}

/// Tête de note d'une percussion sur la portée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeteBatterie {
    Normale,
    Croix,
    CroixCerclee,
    Triangle,
    Losange,
}

/// Position conventionnelle d'une percussion General MIDI sur la portée
/// (lettre 0–6, octave scientifique) et sa tête de note.
pub fn position_batterie(midi: i32) -> (u8, i32, TeteBatterie) {
    use TeteBatterie::*;
    match midi {
        35 | 36 => (3, 4, Normale),          // grosse caisse : fa4
        37 => (0, 5, Croix),                 // bord de caisse
        38 | 40 => (0, 5, Normale),          // caisse claire : do5
        39 => (0, 5, CroixCerclee),          // claquement de mains
        41 => (6, 4, Normale),               // tom basse
        43 => (0, 4, Normale),
        42 => (4, 5, Croix),                 // charleston fermé : sol5
        44 => (2, 4, Croix),                 // charleston au pied : ré4… mi4
        46 => (4, 5, CroixCerclee),          // charleston ouvert
        45 => (1, 5, Normale),               // toms
        47 => (2, 5, Normale),
        48 => (3, 5, Normale),
        50 => (4, 5, Normale),
        49 | 57 => (5, 5, Croix),            // crash : la5
        51 | 59 => (3, 5, Croix),            // ride : fa5
        52 => (6, 5, Croix),
        53 => (3, 5, Losange),
        54 => (5, 5, Triangle),
        55 => (6, 5, Croix),
        56 => (5, 5, Triangle),              // cloche
        60..=66 => (4, 4, Normale),          // bongos, congas, timbales
        81 | 80 => (5, 5, Triangle),
        _ => (1, 5, Croix),
    }
}
