//! Instruments échantillonnés : un enregistrement transposé sur tout le
//! clavier, ou une banque SoundFont 2 (.sf2) lue en Rust (zones de touches
//! et de force, boucles, accord, enveloppes de volume, filtre).

use std::sync::Arc;

use super::dsp::{Adsr, Enveloppe, Svf, TypeFiltre, TAUX};

#[derive(Clone, Debug)]
pub struct Zone {
    pub cle_bas: u8,
    pub cle_haut: u8,
    pub vel_bas: u8,
    pub vel_haut: u8,
    pub donnees: Arc<Vec<f32>>,
    pub debut: usize,
    pub fin: usize,
    /// Boucle (début, fin) en indices absolus, et si elle continue après le relâchement.
    pub boucle: Option<(usize, usize, bool)>,
    pub taux: u32,
    /// Note MIDI jouée telle quelle (avec la correction fine en fraction).
    pub racine: f32,
    /// Demi-tons par touche (1 = normal).
    pub suivi: f32,
    pub gain: f32,
    pub amp: Adsr,
    /// Coupure du filtre passe-bas (Hz), 0 : sans filtre.
    pub coupure: f32,
}

#[derive(Clone, Debug)]
pub struct Banque {
    pub nom: String,
    pub zones: Vec<Zone>,
}

impl Banque {
    /// Zones jouées pour une touche et une force (0–127).
    pub fn zones(&self, cle: i32, vel: i32) -> Vec<&Zone> {
        let v: Vec<&Zone> = self.zones.iter().filter(|z| (z.cle_bas as i32..=z.cle_haut as i32).contains(&cle) && (z.vel_bas as i32..=z.vel_haut as i32).contains(&vel)).collect();
        if !v.is_empty() {
            return v;
        }
        // Hors des plages : la zone la plus proche.
        self.zones
            .iter()
            .min_by_key(|z| {
                let d = if cle < z.cle_bas as i32 { z.cle_bas as i32 - cle } else { cle - z.cle_haut as i32 };
                d.max(0)
            })
            .into_iter()
            .collect()
    }
}

/// Banque d'un seul enregistrement (mono, à `taux` Hz) dont la note est `racine`.
pub fn depuis_son(nom: &str, donnees: Vec<f32>, taux: u32, racine: f32, boucle: Option<(usize, usize)>, amp: Adsr) -> Banque {
    let n = donnees.len();
    Banque {
        nom: nom.to_string(),
        zones: vec![Zone {
            cle_bas: 0,
            cle_haut: 127,
            vel_bas: 0,
            vel_haut: 127,
            donnees: Arc::new(donnees),
            debut: 0,
            fin: n,
            boucle: boucle.map(|(a, b)| (a, b, false)),
            taux,
            racine,
            suivi: 1.0,
            gain: 1.0,
            amp,
            coupure: 0.0,
        }],
    }
}

// ─── Voix ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Lecture {
    zone: Zone,
    pos: f64,
    pas: f64,
    env: Enveloppe,
    filtre: Option<Svf>,
    relachee: bool,
}

#[derive(Clone, Debug)]
pub struct VoixEchantillon {
    lectures: Vec<Lecture>,
    gain: f32,
}

impl VoixEchantillon {
    /// `midi` : hauteur jouée (fractionnaire possible).
    pub fn new(b: &Banque, midi: f32, force: f32) -> Self {
        let vel = (force * 127.0).round() as i32;
        let lectures = b
            .zones(midi.round() as i32, vel.clamp(1, 127))
            .into_iter()
            .map(|z| {
                let demi_tons = (midi - z.racine) * z.suivi;
                let pas = 2f64.powf(demi_tons as f64 / 12.0) * z.taux as f64 / TAUX as f64;
                let filtre = (z.coupure > 0.0 && z.coupure < 18_000.0).then(|| {
                    let mut f = Svf::new();
                    f.regler(z.coupure, 0.1);
                    f
                });
                Lecture { zone: z.clone(), pos: z.debut as f64, pas, env: Enveloppe::new(z.amp), filtre, relachee: false }
            })
            .collect();
        VoixEchantillon { lectures, gain: force.powf(1.5) }
    }

    pub fn relacher(&mut self) {
        for l in &mut self.lectures {
            l.env.relacher();
            l.relachee = true;
        }
    }

    pub fn couper(&mut self) {
        for l in &mut self.lectures {
            l.env.couper(0.01);
        }
    }

    pub fn rendre(&mut self, sortie: &mut [f32]) -> bool {
        for l in &mut self.lectures {
            let d = &l.zone.donnees;
            for s in sortie.iter_mut() {
                if l.env.fini() {
                    break;
                }
                let mut i = l.pos as usize;
                if let Some((a, b, apres)) = l.zone.boucle {
                    if b > a + 1 && (!l.relachee || apres) && l.pos >= b as f64 {
                        l.pos -= (b - a) as f64;
                        i = l.pos as usize;
                    }
                }
                if i + 1 >= l.zone.fin.min(d.len()) {
                    l.env.couper(0.002);
                    l.env.suivant();
                    break;
                }
                let t = (l.pos - i as f64) as f32;
                let mut x = d[i] + (d[i + 1] - d[i]) * t;
                if let Some(f) = &mut l.filtre {
                    x = f.traiter(x, TypeFiltre::PasseBas);
                }
                *s += x * l.env.suivant() * l.zone.gain * self.gain;
                l.pos += l.pas;
            }
        }
        self.lectures.retain(|l| !l.env.fini());
        !self.lectures.is_empty()
    }
}

// ─── SoundFont 2 ──────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Preset {
    pub nom: String,
    pub banque: u16,
    pub programme: u16,
}

struct Sf2 {
    echantillons: Arc<Vec<f32>>,
    presets: Vec<(Preset, u16)>,
    pbag: Vec<(u16, u16)>,
    pgen: Vec<(u16, [u8; 2])>,
    inst: Vec<u16>,
    ibag: Vec<(u16, u16)>,
    igen: Vec<(u16, [u8; 2])>,
    shdr: Vec<Shdr>,
}

#[derive(Clone, Debug)]
struct Shdr {
    debut: u32,
    fin: u32,
    boucle_debut: u32,
    boucle_fin: u32,
    taux: u32,
    hauteur: u8,
    correction: i8,
}

fn u16_le(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_le(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn nom_texte(b: &[u8]) -> String {
    let fin = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..fin]).trim().to_string()
}

/// Sous-morceaux d'un bloc RIFF : (identifiant, données).
fn morceaux(b: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut v = Vec::new();
    let mut i = 0;
    while i + 8 <= b.len() {
        let id = [b[i], b[i + 1], b[i + 2], b[i + 3]];
        let n = u32_le(b, i + 4) as usize;
        let fin = (i + 8 + n).min(b.len());
        v.push((id, &b[i + 8..fin]));
        i = i + 8 + n + (n & 1);
    }
    v
}

fn lire_sf2(octets: &[u8]) -> Result<Sf2, String> {
    if octets.len() < 12 || &octets[0..4] != b"RIFF" || &octets[8..12] != b"sfbk" {
        return Err("ce n'est pas un fichier SoundFont 2 (en-tête RIFF sfbk absent)".into());
    }
    let mut smpl: &[u8] = &[];
    let mut pdta: Vec<([u8; 4], &[u8])> = Vec::new();
    for (id, d) in morceaux(&octets[12..]) {
        if &id == b"LIST" && d.len() >= 4 {
            match &d[0..4] {
                b"sdta" => {
                    for (sid, sd) in morceaux(&d[4..]) {
                        if &sid == b"smpl" {
                            smpl = sd;
                        }
                    }
                }
                b"pdta" => pdta = morceaux(&d[4..]),
                _ => {}
            }
        }
    }
    let bloc = |nom: &[u8; 4]| pdta.iter().find(|(id, _)| id == nom).map(|(_, d)| *d).ok_or_else(|| format!("bloc « {} » absent", String::from_utf8_lossy(nom)));
    let echantillons: Vec<f32> = smpl.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
    let phdr = bloc(b"phdr")?;
    let presets = phdr
        .as_chunks::<38>().0.iter()
        .map(|c| (Preset { nom: nom_texte(&c[0..20]), programme: u16_le(c, 20), banque: u16_le(c, 22) }, u16_le(c, 24)))
        .collect();
    let paires = |b: &[u8]| b.as_chunks::<4>().0.iter().map(|c| (u16_le(c, 0), u16_le(c, 2))).collect::<Vec<_>>();
    let gens = |b: &[u8]| b.as_chunks::<4>().0.iter().map(|c| (u16_le(c, 0), [c[2], c[3]])).collect::<Vec<_>>();
    let inst = bloc(b"inst")?.as_chunks::<22>().0.iter().map(|c| u16_le(c, 20)).collect();
    let shdr = bloc(b"shdr")?
        .as_chunks::<46>().0.iter()
        .map(|c| Shdr {
            debut: u32_le(c, 20),
            fin: u32_le(c, 24),
            boucle_debut: u32_le(c, 28),
            boucle_fin: u32_le(c, 32),
            taux: u32_le(c, 36),
            hauteur: c[40],
            correction: c[41] as i8,
        })
        .collect();
    Ok(Sf2 { echantillons: Arc::new(echantillons), presets, pbag: paires(bloc(b"pbag")?), pgen: gens(bloc(b"pgen")?), inst, ibag: paires(bloc(b"ibag")?), igen: gens(bloc(b"igen")?), shdr })
}

/// Générateurs d'une zone : (opérateur → valeur brute).
type Gens = Vec<(u16, [u8; 2])>;

fn gen_i16(g: &Gens, op: u16) -> Option<i16> {
    g.iter().rev().find(|(o, _)| *o == op).map(|(_, v)| i16::from_le_bytes(*v))
}

fn gen_plage(g: &Gens, op: u16) -> Option<(u8, u8)> {
    g.iter().rev().find(|(o, _)| *o == op).map(|(_, v)| (v[0], v[1]))
}

fn zones_de(bags: &[(u16, u16)], gens: &[(u16, [u8; 2])], debut: usize, fin: usize, fin_gens: u16) -> Vec<Gens> {
    (debut..fin)
        .map(|i| {
            let a = bags.get(i).map(|b| b.0).unwrap_or(0) as usize;
            let b = bags.get(i + 1).map(|b| b.0).unwrap_or(fin_gens) as usize;
            gens.get(a..b.min(gens.len())).unwrap_or(&[]).to_vec()
        })
        .collect()
}

fn temps_cents(g: &Gens, op: u16, defaut: f32) -> f32 {
    match gen_i16(g, op) {
        Some(tc) if tc > -12000 => 2f32.powf(tc as f32 / 1200.0),
        Some(_) => 0.0,
        None => defaut,
    }
}

/// Liste des presets (programmes) d'une banque SoundFont.
pub fn presets_sf2(octets: &[u8]) -> Result<Vec<Preset>, String> {
    let sf = lire_sf2(octets)?;
    let n = sf.presets.len().saturating_sub(1);
    Ok(sf.presets[..n].iter().map(|(p, _)| p.clone()).collect())
}

/// Charge un preset d'une banque SoundFont : par nom (partie du nom) ou
/// par (banque, programme).
pub fn charger_sf2(octets: &[u8], nom: Option<&str>, numero: Option<(u16, u16)>) -> Result<(Banque, bool, u8), String> {
    let sf = lire_sf2(octets)?;
    let n = sf.presets.len().saturating_sub(1);
    let choix = match (nom, numero) {
        (_, Some((banque, prog))) => (0..n).find(|&i| sf.presets[i].0.banque == banque && sf.presets[i].0.programme == prog),
        (Some(nom), None) => {
            let bas = crate::jeu::couleur::normaliser_nom(nom);
            (0..n)
                .find(|&i| crate::jeu::couleur::normaliser_nom(&sf.presets[i].0.nom) == bas)
                .or_else(|| (0..n).find(|&i| crate::jeu::couleur::normaliser_nom(&sf.presets[i].0.nom).contains(&bas)))
                .or_else(|| super::instrument::par_nom(nom).and_then(|instr| (0..n).find(|&i| sf.presets[i].0.banque == 0 && sf.presets[i].0.programme == instr.programme as u16)))
        }
        (None, None) => (0..n).min_by_key(|&i| (sf.presets[i].0.banque, sf.presets[i].0.programme)),
    };
    let i = choix.ok_or_else(|| {
        let noms: Vec<String> = sf.presets[..n].iter().take(12).map(|(p, _)| p.nom.clone()).collect();
        format!("preset introuvable dans la banque (par exemple : {})", noms.join(", "))
    })?;
    let (preset, bag0) = &sf.presets[i];
    let bag1 = sf.presets[i + 1].1;
    let pzones = zones_de(&sf.pbag, &sf.pgen, *bag0 as usize, bag1 as usize, sf.pgen.len() as u16);
    let mut pglobal: Gens = Vec::new();
    let mut zones = Vec::new();
    for pz in &pzones {
        let Some(inst_i) = gen_i16(pz, 41).map(|x| x as u16 as usize) else {
            pglobal = pz.clone();
            continue;
        };
        let pz: Gens = pglobal.iter().chain(pz.iter()).cloned().collect();
        let i0 = *sf.inst.get(inst_i).ok_or("instrument hors limites")? as usize;
        let i1 = *sf.inst.get(inst_i + 1).unwrap_or(&(sf.ibag.len() as u16)) as usize;
        let izones = zones_de(&sf.ibag, &sf.igen, i0, i1, sf.igen.len() as u16);
        let mut iglobal: Gens = Vec::new();
        for iz in &izones {
            let Some(s_i) = gen_i16(iz, 53).map(|x| x as u16 as usize) else {
                iglobal = iz.clone();
                continue;
            };
            let g: Gens = iglobal.iter().chain(iz.iter()).cloned().collect();
            let Some(sh) = sf.shdr.get(s_i) else { continue };
            let off = |fin: u16, gros: u16| gen_i16(&g, fin).unwrap_or(0) as i64 + 32768 * gen_i16(&g, gros).unwrap_or(0) as i64;
            let debut = (sh.debut as i64 + off(0, 4)).max(0) as usize;
            let fin = (sh.fin as i64 + off(1, 12)).max(0) as usize;
            let bd = (sh.boucle_debut as i64 + off(2, 45)).max(0) as usize;
            let bf = (sh.boucle_fin as i64 + off(3, 50)).max(0) as usize;
            let mode = gen_i16(&g, 54).unwrap_or(0);
            let racine = gen_i16(&g, 58).filter(|r| *r >= 0).unwrap_or(sh.hauteur as i16) as f32;
            let accord = gen_i16(&g, 51).unwrap_or(0) as f32 + gen_i16(&pz, 51).unwrap_or(0) as f32 + (gen_i16(&g, 52).unwrap_or(0) as f32 + gen_i16(&pz, 52).unwrap_or(0) as f32 + sh.correction as f32) / 100.0;
            let attenuation = (gen_i16(&g, 48).unwrap_or(0) as f32 + gen_i16(&pz, 48).unwrap_or(0) as f32).max(0.0) / 10.0;
            let (kb, kh) = gen_plage(&g, 43).unwrap_or((0, 127));
            let (pkb, pkh) = gen_plage(&pz, 43).unwrap_or((0, 127));
            let (vb, vh) = gen_plage(&g, 44).unwrap_or((0, 127));
            let (pvb, pvh) = gen_plage(&pz, 44).unwrap_or((0, 127));
            let maintien_cb = gen_i16(&g, 37).unwrap_or(0).clamp(0, 1440) as f32;
            let coupure_cents = gen_i16(&g, 8).unwrap_or(13500) as f32;
            zones.push(Zone {
                cle_bas: kb.max(pkb),
                cle_haut: kh.min(pkh),
                vel_bas: vb.max(pvb),
                vel_haut: vh.min(pvh),
                donnees: sf.echantillons.clone(),
                debut,
                fin: fin.min(sf.echantillons.len()),
                boucle: if mode == 1 || mode == 3 { Some((bd, bf, mode == 1)) } else { None },
                taux: sh.taux.max(1),
                racine: racine - accord,
                suivi: gen_i16(&g, 56).unwrap_or(100) as f32 / 100.0,
                gain: 10f32.powf(-attenuation / 20.0) * 0.7,
                amp: Adsr::new(
                    temps_cents(&g, 34, 0.001).max(0.001) + temps_cents(&g, 33, 0.0),
                    temps_cents(&g, 36, 0.001).max(0.001),
                    10f32.powf(-maintien_cb / 200.0),
                    temps_cents(&g, 38, 0.001).max(0.01),
                ),
                coupure: if coupure_cents >= 13500.0 { 0.0 } else { 8.176 * 2f32.powf(coupure_cents / 1200.0) },
            });
        }
    }
    if zones.is_empty() {
        return Err(format!("le preset « {} » ne contient aucun échantillon", preset.nom));
    }
    let percussion = preset.banque == 128;
    Ok((Banque { nom: preset.nom.clone(), zones }, percussion, preset.programme.min(127) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Petite banque SF2 fabriquée en mémoire : un sinus de 100 Hz en boucle.
    fn sf2_minimal() -> Vec<u8> {
        fn morceau(id: &[u8; 4], d: &[u8]) -> Vec<u8> {
            let mut v = id.to_vec();
            v.extend_from_slice(&(d.len() as u32).to_le_bytes());
            v.extend_from_slice(d);
            if d.len() % 2 == 1 {
                v.push(0);
            }
            v
        }
        fn liste(t: &[u8; 4], contenu: &[u8]) -> Vec<u8> {
            let mut d = t.to_vec();
            d.extend_from_slice(contenu);
            morceau(b"LIST", &d)
        }
        let n = 480usize;
        let mut smpl = Vec::new();
        for i in 0..n + 46 {
            let x = ((i % n) as f32 / n as f32 * std::f32::consts::TAU).sin();
            smpl.extend_from_slice(&((x * 20000.0) as i16).to_le_bytes());
        }
        let nom = |s: &str| {
            let mut b = s.as_bytes().to_vec();
            b.resize(20, 0);
            b
        };
        let mut phdr = Vec::new();
        for (s, bag) in [("Sinus", 0u16), ("EOP", 1)] {
            phdr.extend(nom(s));
            phdr.extend_from_slice(&0u16.to_le_bytes());
            phdr.extend_from_slice(&0u16.to_le_bytes());
            phdr.extend_from_slice(&bag.to_le_bytes());
            phdr.extend_from_slice(&[0u8; 12]);
        }
        let pbag: Vec<u8> = [0u16, 0, 1, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        let pgen: Vec<u8> = [41u16, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        let mut inst = nom("Sinus");
        inst.extend_from_slice(&0u16.to_le_bytes());
        inst.extend(nom("EOI"));
        inst.extend_from_slice(&1u16.to_le_bytes());
        let ibag: Vec<u8> = [0u16, 0, 2, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        let igen: Vec<u8> = [54u16, 1, 53, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        let mut shdr = nom("Sinus");
        for x in [0u32, n as u32 + 40, 0, n as u32, 48_000] {
            shdr.extend_from_slice(&x.to_le_bytes());
        }
        shdr.extend_from_slice(&[43u8, 0, 0, 0, 1, 0]);
        shdr.extend(nom("EOS"));
        shdr.extend_from_slice(&[0u8; 26]);
        let mut pdta = Vec::new();
        for (id, d) in [(b"phdr", &phdr), (b"pbag", &pbag), (b"pmod", &vec![0u8; 10]), (b"pgen", &pgen), (b"inst", &inst), (b"ibag", &ibag), (b"imod", &vec![0u8; 10]), (b"igen", &igen), (b"shdr", &shdr)] {
            pdta.extend(morceau(id, d));
        }
        let mut corps = b"sfbk".to_vec();
        corps.extend(liste(b"INFO", &morceau(b"ifil", &[2, 0, 1, 0])));
        corps.extend(liste(b"sdta", &morceau(b"smpl", &smpl)));
        corps.extend(liste(b"pdta", &pdta));
        morceau(b"RIFF", &corps)
    }

    #[test]
    fn sf2_lu_et_joue() {
        let b = sf2_minimal();
        let p = presets_sf2(&b).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].nom, "Sinus");
        let (banque, perc, _) = charger_sf2(&b, Some("sinus"), None).unwrap();
        assert!(!perc);
        assert_eq!(banque.zones.len(), 1);
        assert!(banque.zones[0].boucle.is_some());
        // Racine 43 (sol1, 100 Hz) ; jouée une octave plus haut : 200 Hz.
        let mut v = VoixEchantillon::new(&banque, 55.0, 1.0);
        let mut buf = vec![0.0f32; 48_000];
        assert!(v.rendre(&mut buf));
        let passages = buf[1000..].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((passages as i32 - 196).abs() <= 2, "{passages} passages par zéro");
    }
}
