//! Analyse : tonalité d'un morceau, choix d'accords (harmonisation), et
//! analyse du son (spectre, hauteur, attaques, tempo, chromagramme,
//! transcription d'une mélodie enregistrée).

use std::f64::consts::PI;

use num_traits::Zero;

use super::accord::Accord;
use super::gamme::{self, Gamme};
use super::hauteur::Hauteur;
use super::morceau::{self, Evenement, Morceau, Piste, Temps};

// ─── Tonalité (Krumhansl–Kessler) ────────────────────────────────────────

const PROFIL_MAJEUR: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const PROFIL_MINEUR: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

fn correlation(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let ma = a.iter().sum::<f64>() / 12.0;
    let mb = b.iter().sum::<f64>() / 12.0;
    let (mut n, mut da, mut db) = (0.0, 0.0, 0.0);
    for i in 0..12 {
        n += (a[i] - ma) * (b[i] - mb);
        da += (a[i] - ma).powi(2);
        db += (b[i] - mb).powi(2);
    }
    if da <= 0.0 || db <= 0.0 { 0.0 } else { n / (da * db).sqrt() }
}

/// Poids de chaque classe de hauteur (durées) dans un morceau.
pub fn histogramme(m: &Morceau) -> [f64; 12] {
    let mut h = [0.0; 12];
    for p in m.pistes.iter().filter(|p| !p.percussion()) {
        for e in &p.evenements {
            h[e.note.classe() as usize] += morceau::reel(e.duree).max(0.05) * (0.5 + e.force as f64);
        }
    }
    h
}

/// Tonalités classées par vraisemblance : (tonique 0–11, mineur, score).
pub fn tonalites_profil(h: &[f64; 12]) -> Vec<(i32, bool, f64)> {
    let mut v = Vec::new();
    for t in 0..12 {
        let mut r = [0.0; 12];
        for i in 0..12 {
            r[i] = h[(i + t) % 12];
        }
        // Profil de Krumhansl, moins la part des notes étrangères à la
        // gamme (les profils seuls hésitent sur les mélodies courtes).
        let total: f64 = r.iter().sum::<f64>().max(1e-12);
        let hors = |gamme: &[usize]| (0..12).filter(|i| !gamme.contains(i)).map(|i| r[i]).sum::<f64>() / total;
        v.push((t as i32, false, correlation(&r, &PROFIL_MAJEUR) - 1.5 * hors(&[0, 2, 4, 5, 7, 9, 11])));
        v.push((t as i32, true, correlation(&r, &PROFIL_MINEUR) - 1.5 * hors(&[0, 2, 3, 5, 7, 8, 10, 11])));
    }
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    v
}

/// Gamme d'une tonique (classe 0–11) : l'orthographe usuelle (sib plutôt que la#).
pub fn gamme_de_classe(t: i32, mineur: bool) -> Gamme {
    // Orthographe qui donne le moins d'altérations à l'armure.
    let mut meilleure: Option<(i32, Gamme)> = None;
    for q in -7..=7 {
        let tonique = gamme::tonique_de_quintes(q, mineur);
        if tonique.classe() == t.rem_euclid(12) {
            let g = Gamme::new(tonique.sans_octave(), gamme::type_par_nom(if mineur { "mineur" } else { "majeur" }).expect("type"));
            if meilleure.as_ref().is_none_or(|(b, _)| q.abs() < b.abs()) {
                meilleure = Some((q, g));
            }
        }
    }
    meilleure.map(|x| x.1).expect("tonalité")
}

pub fn tonalite(m: &Morceau) -> Option<Gamme> {
    let h = histogramme(m);
    if h.iter().sum::<f64>() <= 0.0 {
        return None;
    }
    let mut v = tonalites_profil(&h);
    // La dernière note (la plus grave si plusieurs) et la première
    // désignent souvent la tonique.
    let notes: Vec<&morceau::Evenement> = m.pistes.iter().filter(|p| !p.percussion()).flat_map(|p| p.evenements.iter()).collect();
    let derniere = notes.iter().map(|e| e.debut).max().and_then(|d| notes.iter().filter(|e| e.debut == d).min_by_key(|e| e.note.midi())).map(|e| e.note.classe());
    let premiere = notes.iter().map(|e| e.debut).min().and_then(|d| notes.iter().filter(|e| e.debut == d).min_by_key(|e| e.note.midi())).map(|e| e.note.classe());
    for x in &mut v {
        if derniere == Some(x.0) {
            x.2 += 0.08;
        }
        if premiere == Some(x.0) {
            x.2 += 0.04;
        }
    }
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    let (t, mineur, _) = v[0];
    Some(gamme_de_classe(t, mineur))
}

// ─── Harmonisation ───────────────────────────────────────────────────────

/// L'accord de la tonalité qui colle le mieux à des notes pondérées.
/// `debut_mesure` : on change plus volontiers d'accord au début d'une mesure.
pub fn meilleur_accord(poids: &[f64; 12], ton: &Gamme, precedent: Option<&Accord>, fin: bool, debut_mesure: bool) -> Accord {
    let mut candidats = ton.accords(3);
    // Mineur : la dominante majeure (sensible haussée), comme en harmonie classique.
    let mineur = ton.intervalles.len() == 7 && ton.intervalles[2].demi_tons == 3 && ton.intervalles[6].demi_tons == 10;
    if mineur {
        if let Some(t) = super::accord::type_par_nom("majeur") {
            candidats[4] = Accord::depuis_type(ton.degre(5), t);
        }
        if let Some(t) = super::accord::type_par_nom("diminue") {
            let sensible = super::intervalle::Intervalle { degres: 6, demi_tons: 11 }.appliquer(&ton.tonique);
            candidats[6] = Accord::depuis_type(sensible, t);
        }
    }
    let total = poids.iter().sum::<f64>().max(1e-9);
    let mut meilleur = candidats[0].clone();
    let mut score_max = f64::MIN;
    for (k, a) in candidats.iter().enumerate() {
        let classes: Vec<i32> = a.notes().iter().map(|h| h.classe()).collect();
        let mut s = 0.0;
        for (c, p) in poids.iter().enumerate() {
            if classes.contains(&(c as i32)) {
                s += p;
            } else {
                s -= p * 0.6;
            }
        }
        // La fondamentale à la mélodie compte un peu plus.
        s += poids[classes[0] as usize] * 0.05;
        // Préférences fonctionnelles : I, V, IV d'abord ; vii° rarement.
        s += match k {
            0 => 0.6,
            4 => 0.5,
            3 => 0.45,
            5 => 0.2,
            1 => 0.15,
            2 => -0.1,
            _ => -0.6,
        } * total * 0.25;
        if fin && k == 0 {
            s += total;
        }
        if let Some(p) = precedent {
            if p.fondamentale.classe() == a.fondamentale.classe() {
                s += if debut_mesure { -0.05 } else { 0.05 } * total;
            }
            // V → IV sonne moins bien que IV → V.
            if p.fondamentale.classe() == ton.degre(5).classe() && k == 3 {
                s -= 0.1 * total;
            }
        }
        if s > score_max {
            score_max = s;
            meilleur = a.clone();
        }
    }
    // Dominante : avec septième en mode majeur comme mineur.
    meilleur
}

/// Accords pour une mélodie, un par `pas` (en noires).
pub fn harmoniser(m: &Morceau, ton: &Gamme, pas: Temps) -> Vec<(Temps, Accord)> {
    let fin = m.fin();
    let mut v: Vec<(Temps, Accord)> = Vec::new();
    let mut t = Temps::zero();
    let notes: Vec<&Evenement> = m.pistes.iter().filter(|p| !p.percussion()).flat_map(|p| p.evenements.iter()).collect();
    while t < fin {
        let mut poids = [0.0; 12];
        for e in &notes {
            let a = e.debut.max(t);
            let b = e.fin().min(t + pas);
            if b > a {
                // Les notes sur le temps comptent davantage.
                let accent = if e.debut == t { 1.5 } else { 1.0 };
                poids[e.note.classe() as usize] += morceau::reel(b - a) * accent;
            }
        }
        let derniere = t + pas >= fin;
        if poids.iter().sum::<f64>() > 0.0 {
            let debut_mesure = (t % morceau::duree_mesure(m.mesure)).is_zero();
            let a = meilleur_accord(&poids, ton, v.last().map(|x| &x.1), derniere, debut_mesure);
            if v.last().is_none_or(|x| x.1 != a) {
                v.push((t, a));
            }
        }
        t += pas;
    }
    v
}

// ─── Son : spectre, hauteur, attaques, tempo ─────────────────────────────

/// FFT en place (taille : puissance de deux).
pub fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (ar, ai) = (re[i + k], im[i + k]);
                let (br, bi) = (re[i + k + len / 2], im[i + k + len / 2]);
                let (tr, ti) = (br * cr - bi * ci, br * ci + bi * cr);
                re[i + k] = ar + tr;
                im[i + k] = ai + ti;
                re[i + k + len / 2] = ar - tr;
                im[i + k + len / 2] = ai - ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

/// Amplitudes du spectre d'une fenêtre (Hann) : `taille / 2` bandes.
pub fn spectre_fenetre(x: &[f32], taille: usize) -> Vec<f64> {
    let n = taille.next_power_of_two();
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    for i in 0..n.min(x.len()) {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1) as f64).cos();
        re[i] = x[i] as f64 * w;
    }
    fft(&mut re, &mut im);
    (0..n / 2).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() * 4.0 / n as f64).collect()
}

/// Affine une fréquence approchée `f0` : pic du spectre (fenêtre longue,
/// interpolation parabolique en échelle logarithmique) à ±1,5 % près.
/// Plus juste que la période seule quand les partiels sont inharmoniques
/// (piano) ou que la note vibre.
pub fn affiner_frequence(x: &[f32], taux: f64, f0: f64) -> f64 {
    let taille = 16384usize.min(x.len().next_power_of_two() / 2).max(2048);
    if x.len() < taille || f0 <= 0.0 {
        return f0;
    }
    // La partie la plus forte du signal.
    let saut = taille / 4;
    let mut meilleur = (0, 0.0);
    let mut i = 0;
    while i + taille <= x.len() {
        let e: f64 = x[i..i + taille].iter().step_by(4).map(|v| (*v as f64).powi(2)).sum();
        if e > meilleur.1 {
            meilleur = (i, e);
        }
        i += saut;
    }
    let sp = spectre_fenetre(&x[meilleur.0..meilleur.0 + taille], taille);
    let n = taille.next_power_of_two();
    let pas = taux / n as f64;
    let (a, b) = (((f0 * 0.985) / pas).floor().max(1.0) as usize, ((f0 * 1.015) / pas).ceil() as usize);
    if b + 1 >= sp.len() || a >= b {
        return f0;
    }
    let k = (a..=b).max_by(|&i, &j| sp[i].total_cmp(&sp[j])).unwrap_or(a);
    if k == a || k == b || sp[k] <= 0.0 {
        return f0;
    }
    let (y0, y1, y2) = (sp[k - 1].max(1e-12).ln(), sp[k].ln(), sp[k + 1].max(1e-12).ln());
    let d = y0 - 2.0 * y1 + y2;
    let delta = if d.abs() > 1e-12 { (0.5 * (y0 - y2) / d).clamp(-0.5, 0.5) } else { 0.0 };
    (k as f64 + delta) * pas
}

/// Spectre moyen d'un signal : (fréquence, amplitude) des pics principaux.
pub fn pics_spectre(x: &[f32], taux: f64, nb: usize) -> Vec<(f64, f64)> {
    let taille = 8192.min(x.len().next_power_of_two()).max(256);
    let mut somme = vec![0.0; taille / 2];
    let mut n = 0;
    let mut i = 0;
    while i + taille <= x.len().max(taille) {
        let s = spectre_fenetre(&x[i.min(x.len())..(i + taille).min(x.len())], taille);
        for (a, b) in somme.iter_mut().zip(s) {
            *a += b;
        }
        n += 1;
        i += taille / 2;
        if i >= x.len() {
            break;
        }
    }
    let somme: Vec<f64> = somme.into_iter().map(|a| a / n.max(1) as f64).collect();
    let mut pics: Vec<(f64, f64)> = Vec::new();
    for k in 2..somme.len() - 1 {
        if somme[k] > somme[k - 1] && somme[k] >= somme[k + 1] {
            // Interpolation parabolique.
            let (a, b, c) = (somme[k - 1], somme[k], somme[k + 1]);
            let d = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12);
            let f = (k as f64 + d) * taux / taille as f64;
            pics.push((f, b));
        }
    }
    pics.sort_by(|a, b| b.1.total_cmp(&a.1));
    pics.truncate(nb);
    pics
}

/// Fonction de différence de YIN : `d[τ] = Σ_{j<w} (x_j − x_{j+τ})²`,
/// τ de 0 à `tau_max`. Directe pour les petites fenêtres, sinon par
/// autocorrélation FFT (O(n log n) au lieu de O(w·τ) : l'accordeur et la
/// transcription restent en temps réel).
pub fn difference_yin(x: &[f32], w: usize, tau_max: usize) -> Vec<f64> {
    let mut d = vec![0.0f64; tau_max + 1];
    if w * tau_max <= 65_536 {
        for (tau, dt) in d.iter_mut().enumerate().skip(1) {
            let mut s = 0.0;
            for j in 0..w {
                let e = (x[j] - x[j + tau]) as f64;
                s += e * e;
            }
            *dt = s;
        }
        return d;
    }
    let n = (w + tau_max).next_power_of_two();
    let (mut ar, mut ai) = (vec![0.0f64; n], vec![0.0f64; n]);
    let (mut br, mut bi) = (vec![0.0f64; n], vec![0.0f64; n]);
    for j in 0..w {
        ar[j] = x[j] as f64;
    }
    for j in 0..w + tau_max {
        br[j] = x[j] as f64;
    }
    fft(&mut ar, &mut ai);
    fft(&mut br, &mut bi);
    // conj(A)·B, puis transformée inverse (par conjugaison) : la partie
    // réelle donne c[τ] = Σ x_j·x_{j+τ}.
    for k in 0..n {
        let (re, im) = (ar[k] * br[k] + ai[k] * bi[k], ar[k] * bi[k] - ai[k] * br[k]);
        ar[k] = re;
        ai[k] = -im;
    }
    fft(&mut ar, &mut ai);
    let mut cumul = vec![0.0f64; w + tau_max + 1];
    for j in 0..w + tau_max {
        cumul[j + 1] = cumul[j] + (x[j] as f64).powi(2);
    }
    let e0 = cumul[w];
    for (tau, dt) in d.iter_mut().enumerate().skip(1) {
        let c = ar[tau] / n as f64;
        *dt = (e0 + cumul[tau + w] - cumul[tau] - 2.0 * c).max(0.0);
    }
    d
}

/// Hauteur fondamentale (algorithme YIN) : (fréquence, clarté 0–1).
pub fn hauteur_yin(x: &[f32], taux: f64, fmin: f64, fmax: f64) -> Option<(f64, f64)> {
    let tau_max = (taux / fmin) as usize;
    let tau_min = (taux / fmax).max(2.0) as usize;
    let w = x.len().saturating_sub(tau_max);
    if w < 64 || tau_max <= tau_min {
        return None;
    }
    let energie: f64 = x[..w].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / w as f64;
    if energie < 1e-7 {
        return None;
    }
    let d = difference_yin(x, w, tau_max);
    // Différence normalisée cumulée.
    let mut cmnd = vec![1.0f64; tau_max + 1];
    let mut cumul = 0.0;
    for tau in 1..=tau_max {
        cumul += d[tau];
        cmnd[tau] = if cumul > 0.0 { d[tau] * tau as f64 / cumul } else { 1.0 };
    }
    let seuil = 0.15;
    let mut tau = None;
    let mut t = tau_min;
    while t < tau_max {
        if cmnd[t] < seuil {
            while t + 1 < tau_max && cmnd[t + 1] < cmnd[t] {
                t += 1;
            }
            tau = Some(t);
            break;
        }
        t += 1;
    }
    let tau = match tau {
        Some(t) => t,
        None => {
            // Pas sous le seuil : le premier creux presque aussi profond que
            // le minimum global (le minimum lui-même tombe souvent sur une
            // sous-harmonique quand d'autres notes résonnent encore).
            let (_, v) = (tau_min..tau_max).map(|t| (t, cmnd[t])).min_by(|a, b| a.1.total_cmp(&b.1))?;
            if v > 0.35 {
                return None;
            }
            (tau_min..tau_max).find(|&t| cmnd[t] <= v + 0.1 && cmnd[t] <= cmnd[t - 1] && cmnd[t] <= cmnd[t + 1])?
        }
    };
    let (a, b, c) = (cmnd[tau - 1], cmnd[tau], cmnd[(tau + 1).min(tau_max)]);
    let den = a - 2.0 * b + c;
    let decal = if den.abs() > 1e-12 { 0.5 * (a - c) / den } else { 0.0 };
    let periode = tau as f64 + decal.clamp(-1.0, 1.0);
    Some((taux / periode, (1.0 - b).clamp(0.0, 1.0)))
}

/// Mono d'un son stéréo entrelacé.
pub fn mono(stereo: &[f32]) -> Vec<f32> {
    stereo.as_chunks::<2>().0.iter().map(|c| 0.5 * (c[0] + c[1])).collect()
}

/// Niveau : (efficace, crête), en amplitude 0–1.
pub fn niveau(x: &[f32]) -> (f64, f64) {
    if x.is_empty() {
        return (0.0, 0.0);
    }
    let rms = (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    let crete = x.iter().fold(0.0f64, |m, v| m.max(v.abs() as f64));
    (rms, crete)
}

/// Enveloppe d'attaques (flux spectral), une valeur par pas de `saut` échantillons.
pub fn flux_spectral(x: &[f32], taille: usize, saut: usize) -> Vec<f64> {
    let mut prec: Vec<f64> = vec![0.0; taille / 2];
    let mut v = Vec::new();
    let mut i = 0;
    while i + taille <= x.len() {
        let s = spectre_fenetre(&x[i..i + taille], taille);
        let s: Vec<f64> = s.into_iter().map(|a| (1.0 + 100.0 * a).ln()).collect();
        let f: f64 = s.iter().zip(&prec).map(|(a, b)| (a - b).max(0.0)).sum();
        v.push(f);
        prec = s;
        i += saut;
    }
    v
}

/// Instants (secondes) des attaques : débuts des notes (une hauteur qui
/// change, une note rejouée) et coups de percussion. Un pic du flux
/// spectral ne compte que si le niveau monte vraiment : le souffle, le
/// trémolo ou le vibrato d'un son tenu ne sont pas des attaques.
pub fn attaques(x: &[f32], taux: f64) -> Vec<f64> {
    let (taille, saut) = (1024usize, 256usize);
    let mut rms = Vec::new();
    let mut i = 0;
    while i + taille <= x.len() {
        rms.push(niveau(&x[i..i + taille]).0);
        i += saut;
    }
    let n = rms.len();
    if n == 0 {
        return Vec::new();
    }
    let pic = rms.iter().copied().fold(0.0, f64::max);
    let plancher = (pic * 0.02).max(0.001);
    let entre = |a: usize, b: usize, f: fn(f64, f64) -> f64, depart: f64| rms[a.min(n)..b.min(n)].iter().copied().fold(depart, f);
    // Coups et notes rejouées : datés au centre de la fenêtre du flux.
    let mut coups: Vec<f64> = Vec::new();
    if rms[0] > plancher.max(pic * 0.05) {
        coups.push(0.0);
    }
    for (t, force) in attaques_forces(x, taux) {
        let k = (t * taux / saut as f64).round() as usize;
        // Trames entièrement avant l'attaque, puis entièrement après.
        let avant = entre(k.saturating_sub(6), k.saturating_sub(1), f64::min, f64::INFINITY);
        let apres = entre(k + 2, k + 11, f64::max, 0.0);
        if apres > plancher && (apres > avant * 1.6 || force >= 3.0 && apres > avant * 1.25) {
            coups.push(t + (taille / 2) as f64 / taux);
        }
    }
    // Débuts des notes tenues (hauteur nette), là où aucun coup n'est déjà
    // daté — pourvu que le son ne soit pas en train de s'éteindre (la
    // hauteur d'une caisse qui glisse en résonnant n'est pas une note).
    let mut v = coups.clone();
    for (d, _, _) in segmenter_notes(x, taux) {
        let k = (d * taux / saut as f64).round() as usize;
        let avant = entre(k.saturating_sub(20), k, f64::max, 0.0);
        let apres = entre(k, k + 20, f64::max, 0.0);
        if !coups.iter().any(|c| (c - d).abs() < 0.08) && apres >= avant * 0.5 {
            v.push(d);
        }
    }
    v.sort_by(f64::total_cmp);
    let mut r: Vec<f64> = Vec::new();
    for t in v {
        if r.last().is_none_or(|p| t - p >= 0.05) {
            r.push(t);
        }
    }
    r
}

/// Attaques avec leur netteté (pic du flux spectral rapporté au seuil
/// local : 1 = tout juste, 3 = très franche). Le flux est daté au début
/// de sa fenêtre de 1024 échantillons.
pub fn attaques_forces(x: &[f32], taux: f64) -> Vec<(f64, f64)> {
    let (taille, saut) = (1024, 256);
    let f = flux_spectral(x, taille, saut);
    if f.len() < 3 {
        return Vec::new();
    }
    let mut v: Vec<(f64, f64)> = Vec::new();
    let moyenne_globale = f.iter().sum::<f64>() / f.len() as f64;
    let mut derniere = -1.0;
    for k in 1..f.len() - 1 {
        let a = k.saturating_sub(8);
        let b = (k + 8).min(f.len());
        let local = f[a..b].iter().sum::<f64>() / (b - a) as f64;
        let seuil = local * 1.5 + moyenne_globale * 0.3;
        if f[k] > f[k - 1] && f[k] >= f[k + 1] && f[k] > seuil {
            let t = (k * saut) as f64 / taux;
            if t - derniere > 0.05 {
                v.push((t, f[k] / seuil.max(1e-12)));
                derniere = t;
            }
        }
    }
    v
}

/// Tempo (noires par minute) par autocorrélation du flux spectral.
pub fn tempo(x: &[f32], taux: f64) -> Option<f64> {
    let (taille, saut) = (1024, 256);
    let f = flux_spectral(x, taille, saut);
    if f.len() < 64 {
        return None;
    }
    let moy = f.iter().sum::<f64>() / f.len() as f64;
    let f: Vec<f64> = f.iter().map(|v| (v - moy).max(0.0)).collect();
    let pas = saut as f64 / taux;
    let mut meilleur = None;
    let mut score_max = 0.0;
    // De 50 à 220 noires par minute, avec une préférence douce autour de 110.
    for bpm10 in 500..=2200 {
        let bpm = bpm10 as f64 / 10.0;
        let lag = 60.0 / bpm / pas;
        let l = lag.round() as usize;
        if l < 2 || l >= f.len() / 2 {
            continue;
        }
        let mut s = 0.0;
        for k in 0..f.len() - 2 * l {
            s += f[k] * (f[k + l] + 0.5 * f[k + 2 * l]);
        }
        s /= (f.len() - 2 * l) as f64;
        let poids = (-((bpm / 110.0).log2()).powi(2) / 0.8).exp();
        let s = s * (0.6 + 0.4 * poids);
        if s > score_max {
            score_max = s;
            meilleur = Some(bpm);
        }
    }
    meilleur.map(|b| (b * 2.0).round() / 2.0)
}

/// Chromagramme : énergie de chaque classe de hauteur (do … si), normalisée.
pub fn chromagramme(x: &[f32], taux: f64) -> [f64; 12] {
    let taille = 4096;
    let mut c = [0.0; 12];
    let mut i = 0;
    while i + taille <= x.len().max(taille) {
        let bout = &x[i.min(x.len())..(i + taille).min(x.len())];
        let s = spectre_fenetre(bout, taille);
        for (k, a) in s.iter().enumerate().skip(1) {
            let f = k as f64 * taux / taille as f64;
            if !(50.0..=5000.0).contains(&f) {
                continue;
            }
            let midi = 69.0 + 12.0 * (f / super::reglages::diapason()).log2();
            c[(midi.round() as i64).rem_euclid(12) as usize] += a * a;
        }
        i += taille / 2;
        if i >= x.len() {
            break;
        }
    }
    let max = c.iter().cloned().fold(0.0, f64::max);
    if max > 0.0 {
        for v in &mut c {
            *v /= max;
        }
    }
    c
}

/// Transcription d'une mélodie (une note à la fois) en morceau.
pub fn transcrire(x: &[f32], taux: f64, tempo_noires: Option<f64>) -> Morceau {
    let notes = segmenter_notes(x, taux);
    let tempo_m = tempo_noires.or_else(|| tempo(x, taux)).unwrap_or(120.0);
    let noire = 60.0 / tempo_m;
    let instr = super::synthe::instrument::defaut();
    let mut p = Piste::new(&instr.nom.clone(), instr);
    // Grille de la double croche ; un silence de moins d'une noire entre
    // deux notes est un relâchement (piano, guitare), pas un soupir.
    let grille = morceau::t(1, 4);
    let q = |s: f64| -> Temps { (morceau::depuis_reel(s / noire) / grille).round() * grille };
    let origine = notes.first().map(|n| n.0).unwrap_or(0.0);
    let debuts: Vec<Temps> = notes.iter().map(|n| q(n.0 - origine)).collect();
    for (i, &(_, f, n)) in notes.iter().enumerate() {
        let a = debuts[i];
        // Deux notes sur la même case : la première cède la place.
        if debuts.get(i + 1).is_some_and(|b| *b <= a) {
            continue;
        }
        let mut b = q(f - origine).max(a + grille);
        if let Some(&suivant) = debuts.get(i + 1) {
            if suivant - b < morceau::t_entier(1) {
                b = suivant;
            }
            b = b.min(suivant);
        }
        p.evenements.push(Evenement::new(a, b - a, Hauteur::depuis_midi_usuel(n), 0.7));
    }
    let mut m = Morceau { tempo: tempo_m, ..Morceau::default() };
    m.pistes.push(p);
    m.tonalite = tonalite(&m);
    // Orthographe selon la tonalité trouvée (sib plutôt que la# en fa majeur).
    if let Some(g) = &m.tonalite {
        let bemols = g.quintes() < 0;
        for e in &mut m.pistes[0].evenements {
            e.note = Hauteur::depuis_midi(e.note.midi(), bemols);
        }
    }
    m
}

/// Notes d'un son monophonique : (début, fin, MIDI), en secondes.
///
/// Trames de 46 ms tous les 10 ms : niveau et hauteur (YIN). Une note
/// commence quand la hauteur change durablement (40 ms) ou, sur la même
/// hauteur, à une attaque nette (le niveau remonte) ; elle finit au
/// silence (30 dB sous le plus fort du son).
pub fn segmenter_notes(x: &[f32], taux: f64) -> Vec<(f64, f64, i32)> {
    let fenetre = (taux * 0.046) as usize;
    let saut = (taux * 0.01) as usize;
    let dt = saut as f64 / taux;
    let mut rms_t: Vec<f64> = Vec::new();
    // Hauteur (en demi-tons MIDI) et clarté de chaque trame.
    let mut brut: Vec<Option<(f64, f64)>> = Vec::new();
    let mut i = 0;
    while i + fenetre <= x.len() {
        let bout = &x[i..i + fenetre];
        let (rms, _) = niveau(bout);
        rms_t.push(rms);
        brut.push(if rms > 0.0003 {
            hauteur_yin(bout, taux, 50.0, 2000.0).filter(|(_, c)| *c > 0.6).map(|(f, c)| (69.0 + 12.0 * (f / super::reglages::diapason()).log2(), c))
        } else {
            None
        });
        i += saut;
    }
    let n = rms_t.len();
    if n == 0 {
        return Vec::new();
    }
    let pic = rms_t.iter().copied().fold(0.0, f64::max);
    let seuil = (pic * 0.03).max(0.003);
    // Sous ce seuil, une trame ne compte que si sa hauteur est très nette :
    // la fin d'une note de guitare ou de piano, encore bien audible.
    let seuil_bas = (pic * 0.004).max(0.0003);
    // Hauteur lissée (médiane de 5 trames sonores), arrondie au demi-ton.
    let mut etiquette: Vec<Option<i32>> = (0..n)
        .map(|k| {
            if rms_t[k] <= seuil_bas || rms_t[k] <= seuil && !brut[k].is_some_and(|(_, c)| c > 0.9) {
                return None;
            }
            let (a, b) = (k.saturating_sub(2), (k + 3).min(n));
            let mut v: Vec<f64> = brut[a..b].iter().flatten().map(|(h, _)| *h).collect();
            if v.len() * 2 <= b - a || brut[k].is_none() && v.len() < 3 {
                return None;
            }
            v.sort_by(f64::total_cmp);
            Some(v[v.len() / 2].round() as i32)
        })
        .collect();
    // Plages d'étiquettes égales : (début, fin exclue, étiquette).
    let plages = |e: &[Option<i32>]| -> Vec<(usize, usize, Option<i32>)> {
        let mut v: Vec<(usize, usize, Option<i32>)> = Vec::new();
        for (k, x) in e.iter().enumerate() {
            match v.last_mut() {
                Some(p) if p.2 == *x => p.1 = k + 1,
                _ => v.push((k, k + 1, *x)),
            }
        }
        v
    };
    // Accrocs de moins de 40 ms (sauts d'octave, transitoires) : rattachés
    // à la note d'avant (ou d'après) ; trous de moins de 50 ms dans une
    // même note : bouchés.
    for _ in 0..3 {
        let p = plages(&etiquette);
        for (j, &(a, b, e)) in p.iter().enumerate() {
            let avant = if j > 0 { p[j - 1].2 } else { None };
            let apres = p.get(j + 1).and_then(|x| x.2);
            // Accroc : moins de 40 ms, ou 60 ms pour une erreur d'octave
            // (sous-harmonique pendant qu'une autre note résonne).
            let octave = |x: Option<i32>| x.zip(e).is_some_and(|(x, e)| matches!((x - e).abs(), 12 | 19 | 24 | 28 | 31 | 36));
            let court = b - a < 4 || b - a < 7 && (octave(avant) || octave(apres));
            // Deux notes liées sonnent ensemble un instant : leur mélange a
            // la période d'un sous-harmonique commun (la3 et do4 : fa1).
            // Cette plage appartient à la note qui commence.
            let harmonique = |x: Option<i32>| x.zip(e).is_some_and(|(x, e)| matches!(x - e, 12 | 19 | 24 | 28 | 31 | 34 | 36 | 38 | 40));
            let fondu = b - a < 20 && harmonique(avant) && harmonique(apres) && avant != apres;
            // Saut d'octave au milieu d'une même note (fin d'une corde pincée).
            let encadre = b - a < 20 && avant == apres && octave(avant);
            let remplacer = match e {
                Some(_) if fondu => apres,
                Some(_) if encadre => avant,
                Some(_) if court => avant.or(apres),
                None if b - a < 5 && avant.is_some() && avant == apres => avant,
                _ => continue,
            };
            if let Some(r) = remplacer {
                for x in &mut etiquette[a..b] {
                    *x = Some(r);
                }
            }
        }
    }
    // Où une même hauteur est rejouée : une attaque suivie d'une remontée
    // du niveau. (Un simple creux ne suffit pas : trémolo, vibrato.)
    let max_de = |a: usize, b: usize| rms_t[a.min(n)..b.min(n)].iter().copied().fold(0.0, f64::max);
    let min_de = |a: usize, b: usize| rms_t[a.min(n)..b.min(n)].iter().copied().fold(f64::INFINITY, f64::min);
    let mut coupe = vec![false; n];
    for (t, force) in attaques_forces(x, taux) {
        // Trame de l'attaque (le flux est daté au début de sa fenêtre).
        let k = ((t + 512.0 / taux) / dt).round() as usize;
        if k >= n || k < 1 {
            continue;
        }
        let creux = min_de(k.saturating_sub(4), k + 2);
        let monte = max_de(k, k + 6);
        if monte > creux * 1.6 || force >= 2.0 && monte > creux * 1.2 {
            coupe[k] = true;
        }
    }
    let mut notes = Vec::new();
    for (a, b, e) in plages(&etiquette) {
        let Some(m) = e else { continue };
        let mut bornes = vec![a];
        for (k, &c) in coupe.iter().enumerate().take(b).skip(a + 1) {
            if c && k >= bornes.last().copied().unwrap_or(a) + 8 && k + 4 < b {
                bornes.push(k);
            }
        }
        bornes.push(b);
        for w in bornes.windows(2) {
            let (debut, mut fin) = (w[0], w[1]);
            let fin_brute = fin as f64 * dt;
            // La queue (relâchement, réverbération) ne compte pas : 12 dB
            // sous le pic pour un son tenu (flûte, archet, voix), 30 dB pour
            // un son qui décroît (piano, guitare).
            let pic_note = max_de(debut, fin);
            if pic_note < pic * 0.05 {
                continue;
            }
            let mut niveaux: Vec<f64> = rms_t[debut..fin].to_vec();
            niveaux.sort_by(f64::total_cmp);
            let tenu = niveaux[niveaux.len() * 2 / 3] > pic_note * 0.5;
            // Son qui s'éteint de lui-même (moins de 15 dB perdus dans ses
            // 100 dernières ms), et non étouffé d'un coup.
            let naturel = !tenu && fin >= debut + 12 && rms_t[fin - 10] < rms_t[fin - 1] * 6.0;
            let queue = if tenu { 0.25 } else { 0.015 };
            while fin > debut + 6 && rms_t[fin - 1] < pic_note * queue {
                fin -= 1;
            }
            if fin - debut < 6 {
                continue;
            }
            // Écho de la même note juste après elle, bien plus faible : de la réverbération.
            if let Some(&(_, _, m_prec, pic_prec, f_prec, _, _)) = notes.last() {
                if m_prec == m && debut as f64 * dt - f_prec < 0.3 && pic_note < pic_prec * 0.3 {
                    continue;
                }
            }
            notes.push((debut as f64 * dt, fin as f64 * dt, m, pic_note, fin_brute, tenu, naturel));
        }
    }
    // Une note qui décroît dure jusqu'à la suivante si elle s'entend encore
    // quand celle-ci commence, ou si elle s'est éteinte d'elle-même juste
    // avant (une corde qu'on laisse sonner).
    for k in 0..notes.len().saturating_sub(1) {
        let suivante = notes[k + 1].0;
        let n = &mut notes[k];
        if !n.5 && n.4 >= suivante - 0.06 {
            n.1 = n.1.max(suivante.min(n.4));
        } else if n.6 && suivante - n.4 < 0.5 {
            n.1 = n.1.max(suivante);
        }
    }
    notes.into_iter().map(|(a, b, m, _, _, _, _)| (a, b, m)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difference_yin_par_fft_egale_la_directe() {
        let x: Vec<f32> = (0..4096).map(|i| (i as f32 * 0.071).sin() * 0.6 + (i as f32 * 0.29).cos() * 0.2 + ((i * 7919 % 101) as f32 / 101.0 - 0.5) * 0.1).collect();
        let (w, tau_max) = (2496, 1600);
        let rapide = difference_yin(&x, w, tau_max);
        for tau in [1usize, 2, 17, 300, 999, 1600] {
            let direct: f64 = (0..w).map(|j| ((x[j] - x[j + tau]) as f64).powi(2)).sum();
            assert!((rapide[tau] - direct).abs() < 1e-6 * direct.max(1.0), "τ={tau} : {} ≠ {direct}", rapide[tau]);
        }
    }

    fn sinus(f: f64, duree: f64) -> Vec<f32> {
        (0..(duree * 48_000.0) as usize).map(|i| (2.0 * PI * f * i as f64 / 48_000.0).sin() as f32 * 0.5).collect()
    }

    #[test]
    fn yin_trouve_la_hauteur() {
        let x = sinus(220.0, 0.1);
        let (f, c) = hauteur_yin(&x, 48_000.0, 50.0, 1000.0).unwrap();
        assert!((f - 220.0).abs() < 1.0, "{f}");
        assert!(c > 0.9);
        let mut x = sinus(330.0, 0.1);
        for (i, v) in sinus(660.0, 0.1).iter().enumerate() {
            x[i] += v * 0.5;
        }
        let (f, _) = hauteur_yin(&x, 48_000.0, 50.0, 1000.0).unwrap();
        assert!((f - 330.0).abs() < 1.5, "{f}");
    }

    #[test]
    fn pics_et_chromagramme() {
        let x = sinus(440.0, 0.5);
        let p = pics_spectre(&x, 48_000.0, 1);
        assert!((p[0].0 - 440.0).abs() < 2.0, "{p:?}");
        let c = chromagramme(&x, 48_000.0);
        assert_eq!(c.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0, 9);
    }

    #[test]
    fn tonalite_d_une_gamme() {
        let p = super::super::notation::lire("ré mi fa sol la sib do# ré la fa ré:2", &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("p", super::super::synthe::instrument::defaut());
        piste.evenements = p.evenements;
        m.pistes.push(piste);
        assert_eq!(tonalite(&m).unwrap().nom(), "ré mineur");
        for (texte, ton) in [("do ré mi fa sol:2 sol:2", "do majeur"), ("sol la si do ré:2 si sol:2", "sol majeur"), ("la si do ré mi:2 do la:2", "la mineur"), ("fa sol la sib do:2 la fa:2", "fa majeur")] {
            let p = super::super::notation::lire(texte, &Default::default()).unwrap();
            let mut m = Morceau::default();
            let mut piste = Piste::new("p", super::super::synthe::instrument::defaut());
            piste.evenements = p.evenements;
            m.pistes.push(piste);
            assert_eq!(tonalite(&m).unwrap().nom(), ton, "{texte}");
        }
    }

    #[test]
    fn harmonisation_au_clair_de_la_lune() {
        let symboles = |texte: &str, ton: &str| -> Vec<String> {
            let p = super::super::notation::lire(texte, &Default::default()).unwrap();
            let mut m = Morceau::default();
            let mut piste = Piste::new("p", super::super::synthe::instrument::defaut());
            piste.evenements = p.evenements;
            m.pistes.push(piste);
            harmoniser(&m, &gamme::lire(ton).unwrap(), morceau::t_entier(2)).iter().map(|(_, a)| a.symbole(false)).collect()
        };
        assert_eq!(symboles("do do do ré | mi:2 ré:2 | do:1 mi ré ré | do:4", "do majeur"), ["Do", "Sol", "Do", "Sol", "Do"]);
        assert_eq!(symboles("la si do ré | mi:2 mi:2 | ré:1 do si sol# | la:4", "la mineur"), ["Lam", "Mi", "Rém", "Mi", "Lam"]);
    }

    #[test]
    fn transcription_simple() {
        let mut x = Vec::new();
        for f in [261.63, 293.66, 329.63, 349.23] {
            x.extend(sinus(f, 0.5));
            x.extend(vec![0.0f32; 2400]);
        }
        let m = transcrire(&x, 48_000.0, Some(120.0));
        let n: Vec<i32> = m.pistes[0].evenements.iter().map(|e| e.note.midi()).collect();
        assert_eq!(n, vec![60, 62, 64, 65]);
    }

    #[test]
    fn transcription_legato_et_notes_repetees() {
        // Noires à 120 : do do (rejouée) mi, puis une blanche sol ; notes
        // qui décroissent comme au piano.
        let mut x = Vec::new();
        for (f, d) in [(261.63, 0.5), (261.63, 0.5), (329.63, 0.5), (392.0, 1.0)] {
            let n = (d * 48_000.0) as usize;
            x.extend((0..n).map(|i| {
                let t = i as f64 / 48_000.0;
                (0.5 * (-t * 3.0).exp() * (2.0 * std::f64::consts::PI * f * t).sin()) as f32
            }));
        }
        let m = transcrire(&x, 48_000.0, Some(120.0));
        let e = &m.pistes[0].evenements;
        let n: Vec<(i32, f64, f64)> = e.iter().map(|e| (e.note.midi(), crate::musique::morceau::reel(e.debut), crate::musique::morceau::reel(e.duree))).collect();
        assert_eq!(n, vec![(60, 0.0, 1.0), (60, 1.0, 1.0), (64, 2.0, 1.0), (67, 3.0, 2.0)], "{n:?}");
    }

    /// Son d'un morceau écrit, joué par un instrument (synthèse de Fari).
    fn rendu(texte: &str, instrument: &str) -> Vec<f32> {
        let p = crate::musique::notation::lire(texte, &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("essai", crate::musique::synthe::instrument::par_nom(instrument).unwrap());
        piste.evenements = p.evenements.clone();
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        mono(&crate::musique::synthe::rendre_tout(&m, true))
    }

    const AIR: &str = "tempo:100 la3:2 do4:1 mi4:1 | sol3:2 sol3:1 la3:1 | si3:1/2 do4 ré mi fa:2 |";

    #[test]
    fn attaques_des_notes_et_des_coups() {
        let proches = |trouve: &[f64], attendu: &[f64], tol: f64| {
            assert_eq!(trouve.len(), attendu.len(), "{trouve:?}");
            for (t, a) in trouve.iter().zip(attendu) {
                assert!((t - a).abs() < tol, "{trouve:?} au lieu de {attendu:?}");
            }
        };
        let notes = [0.0, 1.2, 1.8, 2.4, 3.6, 4.2, 4.8, 5.1, 5.4, 5.7, 6.0];
        for i in ["piano", "guitare", "basse"] {
            proches(&attaques(&rendu(AIR, i), 48_000.0), &notes, 0.03);
        }
        // Son tenu : les deux sol liés sans nouvelle attaque n'en font qu'un.
        let sans_sol = [0.0, 1.2, 1.8, 2.4, 4.2, 4.8, 5.1, 5.4, 5.7, 6.0];
        for i in ["flute", "violon", "trompette"] {
            proches(&attaques(&rendu(AIR, i), 48_000.0), &sans_sol, 0.08);
        }
        // Batterie : un coup toutes les croches (0,3 s à 100 la noire).
        let mut m = Morceau { tempo: 100.0, ..Morceau::default() };
        let mut p = Piste::new("batterie", crate::musique::synthe::instrument::batterie());
        let motifs = [(36, "X.......x.x....."), (38, "....X.......X..."), (42, "x.x.x.x.x.x.x.x.")];
        for (note, motif) in motifs {
            for (k, c) in motif.chars().enumerate() {
                if c != '.' {
                    p.evenements.push(Evenement::new(morceau::t(k as i64, 4), morceau::t(1, 4), Hauteur::depuis_midi(note, false), 0.8));
                }
            }
        }
        p.trier();
        m.pistes.push(p);
        let coups: Vec<f64> = (0..8).map(|k| k as f64 * 0.3).collect();
        proches(&attaques(&mono(&crate::musique::synthe::rendre_tout(&m, true)), 48_000.0), &coups, 0.03);
    }

    #[test]
    fn transcription_des_cordes_qui_s_eteignent() {
        // Guitare et basse : chaque note dure jusqu'à la suivante même
        // quand elle s'est éteinte avant (pas de soupir inventé).
        for i in ["guitare", "basse", "piano"] {
            let m = transcrire(&rendu(AIR, i), 48_000.0, Some(100.0));
            let e = &m.pistes[0].evenements;
            let n: Vec<(i32, f64)> = e.iter().take(10).map(|e| (e.note.midi(), crate::musique::morceau::reel(e.duree))).collect();
            assert_eq!(n, vec![(69, 2.0), (72, 1.0), (76, 1.0), (67, 2.0), (67, 1.0), (69, 1.0), (71, 0.5), (72, 0.5), (74, 0.5), (76, 0.5)], "{i} : {n:?}");
        }
    }
}
