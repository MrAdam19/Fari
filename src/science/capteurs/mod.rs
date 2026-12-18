//! Capteurs et appareils : ports série (Arduino et autres appareils USB),
//! cartes Arduino pilotées en Firmata, capteurs de l'ordinateur, appareils
//! simulés, acquisition de mesures au cours du temps.

pub mod acquisition;
pub mod api;
pub mod appareil;
pub mod firmata;
pub mod serie;
pub mod systeme;
pub mod valeurs;

impl std::fmt::Debug for appareil::PortFari {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PortFari({})", self.chemin)
    }
}

impl std::fmt::Debug for appareil::CarteFari {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CarteFari({})", self.chemin)
    }
}
