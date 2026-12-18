//! Données d'expériences : tableaux de mesures (unités, incertitudes,
//! fichiers CSV), ajustements de modèles pondérés par les incertitudes,
//! statistiques de mesures et traitement de signaux échantillonnés.

pub mod ajustement;
pub mod api;
pub mod signal;
pub mod tableau;

use crate::maths::sym::Sym;
use crate::science::unite::Unite;
use crate::value::Value;
use ajustement::{Modele, Resultat};

/// Forme du modèle d'un ajustement.
#[derive(Debug, Clone)]
pub enum Forme {
    /// Modèle nommé (`"affine"`, `"gauss"`…).
    Nomme,
    /// Fonction Fari `f(x, a, b…)`.
    Fonction(Value),
    /// Expression : variable, puis paramètres dans l'ordre.
    Expression(Sym, Vec<std::sync::Arc<str>>),
}

/// Résultat d'un ajustement, gardé avec ses données (`Valeur::Ajustement`).
#[derive(Debug, Clone)]
pub struct Ajustement {
    pub modele: Modele,
    pub forme: Forme,
    /// Noms des paramètres, unités, et texte de la formule.
    pub noms: Vec<String>,
    pub unites: Vec<Unite>,
    pub formule: String,
    pub res: Resultat,
    /// Composantes des paramètres (racine de Cholesky de la covariance,
    /// sur des mesures nouvelles) : leurs corrélations suivent dans les calculs.
    pub composantes: Vec<Vec<(u64, f64)>>,
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub sx: Option<Vec<f64>>,
    pub sy: Option<Vec<f64>>,
    pub unite_x: Unite,
    pub unite_y: Unite,
    pub nom_x: String,
    pub nom_y: String,
    /// Paramètres affichés = paramètres du modèle × facteur (unités fusionnées).
    pub facteurs: Vec<f64>,
}
