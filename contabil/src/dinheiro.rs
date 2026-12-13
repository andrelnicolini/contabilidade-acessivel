use serde::{Deserialize, Serialize};
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub};

/// Valor em centavos de real. Inteiro para nunca haver erro de arredondamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Centavos(pub i64);

impl Centavos {
    pub const ZERO: Centavos = Centavos(0);

    pub const fn reais(reais: i64) -> Centavos {
        Centavos(reais * 100)
    }

    pub fn positivo(self) -> bool {
        self.0 > 0
    }
}

impl Add for Centavos {
    type Output = Centavos;
    fn add(self, outro: Centavos) -> Centavos {
        Centavos(self.0 + outro.0)
    }
}

impl Sub for Centavos {
    type Output = Centavos;
    fn sub(self, outro: Centavos) -> Centavos {
        Centavos(self.0 - outro.0)
    }
}

impl Neg for Centavos {
    type Output = Centavos;
    fn neg(self) -> Centavos {
        Centavos(-self.0)
    }
}

impl AddAssign for Centavos {
    fn add_assign(&mut self, outro: Centavos) {
        self.0 += outro.0;
    }
}

impl Sum for Centavos {
    fn sum<I: Iterator<Item = Centavos>>(iter: I) -> Centavos {
        iter.fold(Centavos::ZERO, Add::add)
    }
}

/// Formato brasileiro: `R$ 1.234,56` e `-R$ 0,05`.
impl fmt::Display for Centavos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sinal = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let inteiro = (abs / 100).to_string();
        let mut com_milhar = String::with_capacity(inteiro.len() + inteiro.len() / 3);
        for (i, c) in inteiro.chars().enumerate() {
            if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
                com_milhar.push('.');
            }
            com_milhar.push(c);
        }
        write!(f, "{sinal}R$ {com_milhar},{:02}", abs % 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formata_em_reais() {
        assert_eq!(Centavos(123_456).to_string(), "R$ 1.234,56");
        assert_eq!(Centavos(7).to_string(), "R$ 0,07");
        assert_eq!(Centavos::reais(100).to_string(), "R$ 100,00");
    }

    #[test]
    fn formata_negativo_e_milhar() {
        assert_eq!(Centavos(-5).to_string(), "-R$ 0,05");
        assert_eq!(Centavos::reais(1_000_000).to_string(), "R$ 1.000.000,00");
        assert_eq!(Centavos(-123_456_789).to_string(), "-R$ 1.234.567,89");
    }

    #[test]
    fn soma_de_iterador() {
        let total: Centavos = [Centavos(150), Centavos(250), -Centavos(100)].into_iter().sum();
        assert_eq!(total, Centavos(300));
    }
}
