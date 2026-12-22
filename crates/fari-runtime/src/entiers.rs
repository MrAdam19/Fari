//! Entiers typés : calcul sur 64 bits, un dépassement est une erreur.
//!
//! Ce sont les règles du sous-ensemble typé de Fari (décision 3A) : là où
//! les deux opérandes sont des entiers typés, `+ - * // % **` et `-a` se
//! calculent sur 64 bits. L'interpréteur les applique avec ces fonctions ; le
//! code compilé les reproduit en instructions machine (sauf `**`, qui appelle
//! [`puissance`]).

/// Opérations entières typées.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Ajouter,
    Soustraire,
    Multiplier,
    DiviserPlancher,
    Modulo,
    Puissance,
}

impl Op {
    pub fn symbole(self) -> &'static str {
        match self {
            Op::Ajouter => "+",
            Op::Soustraire => "-",
            Op::Multiplier => "*",
            Op::DiviserPlancher => "//",
            Op::Modulo => "%",
            Op::Puissance => "**",
        }
    }

    /// Code `fari_abi::operation`.
    pub fn code(self) -> u64 {
        use fari_abi::operation::*;
        match self {
            Op::Ajouter => AJOUTER,
            Op::Soustraire => SOUSTRAIRE,
            Op::Multiplier => MULTIPLIER,
            Op::DiviserPlancher => DIVISER_ENTIER,
            Op::Modulo => MODULO,
            Op::Puissance => PUISSANCE,
        }
    }

    pub fn depuis_code(code: u64) -> Option<Op> {
        use fari_abi::operation::*;
        Some(match code {
            AJOUTER => Op::Ajouter,
            SOUSTRAIRE => Op::Soustraire,
            MULTIPLIER => Op::Multiplier,
            DIVISER_ENTIER => Op::DiviserPlancher,
            MODULO => Op::Modulo,
            PUISSANCE => Op::Puissance,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erreur {
    /// `a op b` ne tient pas dans 64 bits.
    Depassement(Op, i64, i64),
    /// `-a` ne tient pas dans 64 bits.
    DepassementNegation(i64),
    DivisionParZero,
    DivisionEntiereParZero,
    ModuloParZero,
    ExposantNegatif(i64),
}

impl Erreur {
    pub fn message(&self) -> String {
        match self {
            Erreur::Depassement(op, a, b) => format!(
                "Dépassement : {a} {} {b} ne tient pas dans un entier de 64 bits (entier typé).", op.symbole()),
            Erreur::DepassementNegation(a) => format!(
                "Dépassement : -({a}) ne tient pas dans un entier de 64 bits (entier typé)."),
            Erreur::DivisionParZero => "Division par zéro.".to_string(),
            Erreur::DivisionEntiereParZero => "Division entière par zéro.".to_string(),
            Erreur::ModuloParZero => "Modulo par zéro.".to_string(),
            Erreur::ExposantNegatif(b) => format!(
                "Puissance d'entiers typés : l'exposant {b} est négatif (écrire des réels pour un résultat fractionnaire)."),
        }
    }
}

/// `a op b` entre entiers typés.
pub fn operer(op: Op, a: i64, b: i64) -> Result<i64, Erreur> {
    let depasse = || Erreur::Depassement(op, a, b);
    match op {
        Op::Ajouter => a.checked_add(b).ok_or_else(depasse),
        Op::Soustraire => a.checked_sub(b).ok_or_else(depasse),
        Op::Multiplier => a.checked_mul(b).ok_or_else(depasse),
        Op::DiviserPlancher => {
            if b == 0 {
                return Err(Erreur::DivisionEntiereParZero);
            }
            let q = a.checked_div(b).ok_or_else(depasse)?;
            let r = a % b;
            Ok(if r != 0 && (r < 0) != (b < 0) { q - 1 } else { q })
        }
        Op::Modulo => {
            if b == 0 {
                return Err(Erreur::ModuloParZero);
            }
            if b == -1 {
                return Ok(0);
            }
            let r = a % b;
            Ok(if r != 0 && (r < 0) != (b < 0) { r + b } else { r })
        }
        Op::Puissance => puissance(a, b),
    }
}

/// `a ** b` entre entiers typés.
pub fn puissance(a: i64, b: i64) -> Result<i64, Erreur> {
    if b < 0 {
        return Err(Erreur::ExposantNegatif(b));
    }
    match a {
        0 => return Ok(if b == 0 { 1 } else { 0 }),
        1 => return Ok(1),
        -1 => return Ok(if b % 2 == 0 { 1 } else { -1 }),
        _ => {}
    }
    u32::try_from(b).ok().and_then(|e| a.checked_pow(e)).ok_or(Erreur::Depassement(Op::Puissance, a, b))
}

/// `-a` entre entiers typés.
pub fn oppose(a: i64) -> Result<i64, Erreur> {
    a.checked_neg().ok_or(Erreur::DepassementNegation(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plancher() {
        assert_eq!(operer(Op::DiviserPlancher, 7, 2), Ok(3));
        assert_eq!(operer(Op::DiviserPlancher, -7, 2), Ok(-4));
        assert_eq!(operer(Op::DiviserPlancher, 7, -2), Ok(-4));
        assert_eq!(operer(Op::Modulo, -7, 2), Ok(1));
        assert_eq!(operer(Op::Modulo, 7, -2), Ok(-1));
        assert_eq!(operer(Op::Modulo, i64::MIN, -1), Ok(0));
        assert_eq!(operer(Op::DiviserPlancher, i64::MIN, -1), Err(Erreur::Depassement(Op::DiviserPlancher, i64::MIN, -1)));
        assert_eq!(operer(Op::DiviserPlancher, 1, 0), Err(Erreur::DivisionEntiereParZero));
    }

    #[test]
    fn puissances() {
        assert_eq!(puissance(2, 62), Ok(1 << 62));
        assert!(puissance(2, 63).is_err());
        assert_eq!(puissance(-1, i64::MAX), Ok(-1));
        assert_eq!(puissance(0, 0), Ok(1));
        assert_eq!(puissance(5, -1), Err(Erreur::ExposantNegatif(-1)));
        assert_eq!(puissance(3, 1 << 40), Err(Erreur::Depassement(Op::Puissance, 3, 1 << 40)));
    }

    #[test]
    fn depassements() {
        assert_eq!(operer(Op::Ajouter, i64::MAX, 1), Err(Erreur::Depassement(Op::Ajouter, i64::MAX, 1)));
        assert_eq!(oppose(i64::MIN), Err(Erreur::DepassementNegation(i64::MIN)));
        assert_eq!(
            Erreur::Depassement(Op::Multiplier, 3, -4).message(),
            "Dépassement : 3 * -4 ne tient pas dans un entier de 64 bits (entier typé)."
        );
    }
}
