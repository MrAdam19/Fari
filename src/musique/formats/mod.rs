//! Formats de partition en texte : ABC, LilyPond, MusicXML.

pub mod abc;
pub mod lilypond;
pub mod musicxml;

/// Reprises d'une mesure, pour calculer l'ordre de jeu.
#[derive(Clone, Debug, Default)]
pub struct Reprise {
    /// Début de reprise « |: ».
    pub debut: bool,
    /// Fin de reprise « :| » : nombre de passages (0 : par défaut).
    pub fin: Option<u32>,
    /// Fin alternative qui commence ici : numéros des passages.
    pub volta: Option<Vec<u32>>,
    /// Double barre (fin de section).
    pub double: bool,
}

/// Ordre de jeu des mesures : reprises et fins alternatives.
pub fn ordre_de_jeu(mesures: &[Reprise]) -> Vec<usize> {
    let n = mesures.len();
    // Portée des fins : de la marque à la reprise suivante, la fin suivante,
    // une double barre ou un début de reprise.
    let mut volta: Vec<Option<Vec<u32>>> = vec![None; n];
    let mut courante: Option<Vec<u32>> = None;
    for i in 0..n {
        if mesures[i].debut {
            courante = None;
        }
        if let Some(v) = &mesures[i].volta {
            courante = Some(v.clone());
        }
        volta[i] = courante.clone();
        if mesures[i].fin.is_some() || mesures[i].double {
            courante = None;
        }
    }
    let mut ordre = Vec::new();
    let mut i = 0;
    let mut debut = 0;
    let mut passage = 1u32;
    let mut garde = 0;
    while i < n && garde < 100_000 {
        garde += 1;
        let m = &mesures[i];
        if m.debut && passage == 1 {
            debut = i;
        }
        let saute = volta[i].as_ref().is_some_and(|v| !v.contains(&passage));
        if !saute {
            ordre.push(i);
        }
        if let (Some(fois), false) = (m.fin, saute) {
            // Nombre de passages : la plus grande fin de la section, sinon 2.
            let max_volta = volta[debut..=i].iter().flatten().flat_map(|v| v.iter().copied()).max().unwrap_or(0);
            let total = if fois == 0 { 2.max(max_volta) } else { fois.max(max_volta) };
            if passage < total {
                passage += 1;
                i = debut;
                continue;
            }
        }
        let fin_section = m.double || (m.fin.is_some() && !saute) || (volta[i].is_some() && volta.get(i + 1).is_none_or(|v| v.is_none()));
        if fin_section && passage > 1 && volta.get(i + 1).is_none_or(|v| v.is_none()) {
            passage = 1;
            debut = i + 1;
        }
        i += 1;
    }
    ordre
}
