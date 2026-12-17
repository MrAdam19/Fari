//! Fichiers audio : WAV (16, 24 bits ou flottants 32 bits), FLAC et
//! OGG Vorbis, à partir d'échantillons stéréo entrelacés à 48 kHz.

use std::num::{NonZeroU32, NonZeroU8};

use super::synthe::TAUX;

/// Échantillon borné en entier signé de `bits` bits (avec un léger tramage
/// triangulaire en 16 bits, pour les fondus très doux).
fn entier(x: f32, bits: u32, hasard: &mut u32) -> i32 {
    let max = ((1i64 << (bits - 1)) - 1) as f32;
    let tramage = if bits <= 16 {
        let mut tirer = || {
            *hasard ^= *hasard << 13;
            *hasard ^= *hasard >> 17;
            *hasard ^= *hasard << 5;
            (*hasard as f32 / u32::MAX as f32) - 0.5
        };
        tirer() + tirer()
    } else {
        0.0
    };
    (x.clamp(-1.0, 1.0) * max + tramage).round().clamp(-max - 1.0, max) as i32
}

/// Fichier WAV : 16 ou 24 bits entiers, ou 32 bits flottants.
pub fn wav(stereo: &[f32], bits: u16) -> Result<Vec<u8>, String> {
    let (bits, format) = match bits {
        16 | 0 => (16u16, 1u16),
        24 => (24, 1),
        32 => (32, 3),
        b => return Err(format!("WAV en {b} bits : 16, 24 ou 32 (flottants)")),
    };
    let octets_ech = (bits / 8) as u32;
    let donnees = stereo.len() as u32 * octets_ech;
    let mut v = Vec::with_capacity(44 + donnees as usize);
    v.extend(b"RIFF");
    v.extend((36 + donnees).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(format.to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(TAUX.to_le_bytes());
    v.extend((TAUX * 2 * octets_ech).to_le_bytes());
    v.extend((2 * octets_ech as u16).to_le_bytes());
    v.extend(bits.to_le_bytes());
    v.extend(b"data");
    v.extend(donnees.to_le_bytes());
    let mut hasard = 0x2545_F491u32;
    for &x in stereo {
        match bits {
            16 => v.extend((entier(x, 16, &mut hasard) as i16).to_le_bytes()),
            24 => v.extend(&entier(x, 24, &mut hasard).to_le_bytes()[..3]),
            _ => v.extend(x.clamp(-1.0, 1.0).to_le_bytes()),
        }
    }
    Ok(v)
}

pub fn ecrire_wav(chemin: &str, stereo: &[f32], bits: u16) -> Result<(), String> {
    let octets = wav(stereo, bits)?;
    std::fs::write(chemin, octets).map_err(|e| format!("impossible d'écrire « {chemin} » ({e})"))
}

/// Fichier FLAC 16 bits (compression sans perte).
pub fn encoder_flac(stereo: &[f32]) -> Result<Vec<u8>, String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let mut hasard = 0x9E37_79B9u32;
    let mut ech: Vec<i32> = stereo.iter().map(|&x| entier(x, 16, &mut hasard)).collect();
    if ech.is_empty() {
        ech = vec![0, 0];
    }
    let config = flacenc::config::Encoder::default().into_verified().map_err(|e| format!("FLAC : réglages refusés ({e:?})"))?;
    let source = flacenc::source::MemSource::from_samples(&ech, 2, 16, TAUX as usize);
    let flux = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).map_err(|e| format!("FLAC : {e:?}"))?;
    let mut puits = flacenc::bitsink::ByteSink::new();
    flux.write(&mut puits).map_err(|e| format!("FLAC : {e:?}"))?;
    let mut octets = puits.as_slice().to_vec();
    // Blocs de taille fixe : la norme veut la même taille minimale et
    // maximale dans STREAMINFO (le dernier bloc, plus court, ne compte pas) ;
    // flacenc y met la taille du dernier bloc, que symphonia refuse.
    if octets.len() > 12 && &octets[0..4] == b"fLaC" && octets[4] & 0x7F == 0 {
        // Taille maximale (octets 10-11) recopiée dans la minimale (8-9).
        octets[8] = octets[10];
        octets[9] = octets[11];
    }
    Ok(octets)
}

/// Fichier OGG Vorbis ; qualité de 0 (petit) à 1 (le meilleur).
pub fn encoder_ogg(stereo: &[f32], qualite: f32) -> Result<Vec<u8>, String> {
    let taux = NonZeroU32::new(TAUX).expect("taux");
    let canaux = NonZeroU8::new(2).expect("canaux");
    let q = qualite.clamp(-0.1, 1.0);
    let mut enc = vorbis_enc::EncoderBuilder::new(taux, canaux, Vec::new())
        .bitrate_management_strategy(vorbis_enc::BitrateManagementStrategy::QualityVbr { target_quality: q })
        .comment_tag("ENCODER", "Fari")
        .build()
        .map_err(|e| format!("OGG : {e}"))?;
    let n = stereo.len() / 2;
    let mut g = Vec::with_capacity(n);
    let mut d = Vec::with_capacity(n);
    for c in stereo.as_chunks::<2>().0 {
        g.push(c[0].clamp(-1.0, 1.0));
        d.push(c[1].clamp(-1.0, 1.0));
    }
    // Par blocs d'une seconde : la mémoire de l'encodeur reste petite.
    let bloc = TAUX as usize;
    let mut i = 0;
    while i < n {
        let j = (i + bloc).min(n);
        enc.encode_audio_block([&g[i..j], &d[i..j]]).map_err(|e| format!("OGG : {e}"))?;
        i = j;
    }
    enc.finish().map_err(|e| format!("OGG : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn la(secondes: f32) -> Vec<f32> {
        let n = (TAUX as f32 * secondes) as usize;
        (0..n).flat_map(|i| {
            let x = (i as f32 * 440.0 * std::f32::consts::TAU / TAUX as f32).sin() * 0.5;
            [x, x]
        }).collect()
    }

    #[test]
    fn wav_bien_forme() {
        let o = wav(&la(0.1), 16).unwrap();
        assert_eq!(&o[0..4], b"RIFF");
        assert_eq!(o.len(), 44 + 4800 * 4);
        let o = wav(&la(0.1), 24).unwrap();
        assert_eq!(o.len(), 44 + 4800 * 6);
        let o = wav(&la(0.1), 32).unwrap();
        assert_eq!(o.len(), 44 + 4800 * 8);
    }

    #[test]
    fn flac_et_ogg_relus() {
        let x = la(0.5);
        let dossier = std::env::temp_dir().join(format!("fari_audio_{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        for (ext, octets) in [("flac", encoder_flac(&x).unwrap()), ("ogg", encoder_ogg(&x, 0.5).unwrap())] {
            let chemin = dossier.join(format!("essai.{ext}"));
            std::fs::write(&chemin, &octets).unwrap();
            let relu = crate::jeu::son::charger_fichier(chemin.to_str().unwrap()).unwrap();
            // Même durée (à un bloc près) et toujours un la.
            assert!((relu.len() as i64 - x.len() as i64).abs() < 4096, "{ext} : {} au lieu de {}", relu.len(), x.len());
            let mono = super::super::analyse::mono(&relu);
            let (f, _) = super::super::analyse::hauteur_yin(&mono[4800..9600], TAUX as f64, 50.0, 2000.0).unwrap();
            assert!((f - 440.0).abs() < 2.0, "{ext} : {f} Hz");
        }
        let _ = std::fs::remove_dir_all(&dossier);
    }
}

