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

    /// Valor digitado no jeito brasileiro: `1.234,56`, `1234,5`, `R$ 12`.
    /// Ponto só como separador de milhar; negativo e mais de 2 casas são recusados.
    pub fn de_texto(texto: &str) -> Option<Centavos> {
        let limpo: String = texto.trim().trim_start_matches("R$").chars().filter(|c| !c.is_whitespace()).collect();
        let (inteiro, fracao) = limpo.split_once(',').unwrap_or((&limpo, ""));
        let digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let grupos: Vec<&str> = inteiro.split('.').collect();
        let milhar_ok = grupos.len() == 1
            || (grupos[0].len() <= 3 && grupos[1..].iter().all(|g| g.len() == 3));
        if !grupos.iter().all(|g| digitos(g)) || !milhar_ok || fracao.len() > 2 || (!fracao.is_empty() && !digitos(fracao)) || limpo.ends_with(',') {
            return None;
        }
        let reais: i64 = grupos.concat().parse().ok()?;
        let centavos: i64 = format!("{fracao:0<2}").parse().ok()?;
        reais.checked_mul(100)?.checked_add(centavos).map(Centavos)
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
    fn de_texto_aceita_formatos_brasileiros() {
        for (texto, esperado) in [("1.234,56", 123_456), ("1234,5", 123_450), ("R$ 12", 1_200), (" 7 ", 700),
            ("0,07", 7), ("1.000.000", 100_000_000), ("R$ 1.030,00", 103_000)] {
            assert_eq!(Centavos::de_texto(texto), Some(Centavos(esperado)), "{texto}");
        }
    }

    #[test]
    fn de_texto_recusa_lixo() {
        for texto in ["", "abc", "1,234", "-5", "1.2.3,4,5", "1234.56", "12,", ",5", "1.23", "99999999999999999999"] {
            assert_eq!(Centavos::de_texto(texto), None, "{texto}");
        }
    }

    #[test]
    fn soma_de_iterador() {
        let total: Centavos = [Centavos(150), Centavos(250), -Centavos(100)].into_iter().sum();
        assert_eq!(total, Centavos(300));
    }
}
