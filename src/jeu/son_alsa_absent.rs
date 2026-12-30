//! ALSA ailleurs que sous Linux : la sortie et le micro directs parlent au
//! noyau Linux (`son_alsa.rs`). Ici, ouvrir échoue avec un message clair ;
//! le reste du son (PulseAudio s'il y en a un, sinon le silence) ne change pas.

use std::convert::Infallible;

use super::son::Sortie;
use crate::error::pas_disponible;

/// Ne peut pas exister : `ouvrir` échoue toujours.
pub(super) struct Alsa {
    pub(super) nom: String,
    jamais: Infallible,
}

impl Alsa {
    pub(super) fn ouvrir() -> Result<Alsa, String> {
        Err(pas_disponible())
    }
}

impl Sortie for Alsa {
    fn ecrire(&mut self, _bloc: &[f32]) -> Result<(), String> {
        match self.jamais {}
    }
}

/// Ne peut pas exister : `ouvrir` échoue toujours.
pub(crate) struct AlsaCapture {
    pub(crate) nom: String,
    jamais: Infallible,
}

impl AlsaCapture {
    pub(crate) fn ouvrir() -> Result<AlsaCapture, String> {
        Err(pas_disponible())
    }

    pub(crate) fn lire(&mut self, _sortie: &mut Vec<f32>) -> Result<(), String> {
        match self.jamais {}
    }
}
