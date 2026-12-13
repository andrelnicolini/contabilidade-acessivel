use time::Date;

use crate::Centavos;

/// Taxas em pontos-base: 200 = 2%. Padrão igual ao app atual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taxas {
    pub multa_bp: i64,
    pub juros_mes_bp: i64,
}

impl Default for Taxas {
    fn default() -> Taxas {
        Taxas { multa_bp: 200, juros_mes_bp: 100 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Encargos {
    pub multa: Centavos,
    pub juros: Centavos,
}

impl Encargos {
    pub fn total(&self) -> Centavos {
        self.multa + self.juros
    }
}

/// Sugestão de multa e juros simples pro rata dia (mês de 30 dias).
/// É só sugestão: o valor final é o que o usuário confirma na baixa.
pub fn sugerir(saldo: Centavos, vencimento: Date, pagamento: Date, taxas: Taxas) -> Encargos {
    let dias = (pagamento - vencimento).whole_days();
    if dias <= 0 || !saldo.positivo() {
        return Encargos::default();
    }
    let saldo = i128::from(saldo.0);
    let multa = dividir_arredondando(saldo * i128::from(taxas.multa_bp.max(0)), 10_000);
    let juros = dividir_arredondando(
        saldo * i128::from(taxas.juros_mes_bp.max(0)) * i128::from(dias),
        10_000 * 30,
    );
    Encargos { multa: Centavos(multa), juros: Centavos(juros) }
}

/// Divisão com meio centavo arredondado para cima (valores aqui nunca são negativos).
fn dividir_arredondando(numerador: i128, divisor: i128) -> i64 {
    ((numerador * 2 + divisor) / (divisor * 2)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const VENCIMENTO: Date = date!(2026 - 01 - 10);

    #[test]
    fn sem_atraso_sem_encargos() {
        let e = sugerir(Centavos::reais(1_000), VENCIMENTO, date!(2026 - 01 - 10), Taxas::default());
        assert_eq!(e, Encargos::default());
        let antes = sugerir(Centavos::reais(1_000), VENCIMENTO, date!(2026 - 01 - 05), Taxas::default());
        assert_eq!(antes.total(), Centavos::ZERO);
    }

    #[test]
    fn um_dia_de_atraso() {
        let e = sugerir(Centavos::reais(1_000), VENCIMENTO, date!(2026 - 01 - 11), Taxas::default());
        assert_eq!(e.multa, Centavos::reais(20));
        assert_eq!(e.juros, Centavos(33)); // 1% ao mês ÷ 30 = R$ 0,333...
    }

    #[test]
    fn trinta_dias_e_um_mes_de_juros() {
        let e = sugerir(Centavos::reais(1_000), VENCIMENTO, date!(2026 - 02 - 09), Taxas::default());
        assert_eq!(e.juros, Centavos::reais(10));
        assert_eq!(e.total(), Centavos::reais(30));
    }

    #[test]
    fn um_ano_de_atraso() {
        let e = sugerir(Centavos::reais(1_000), VENCIMENTO, date!(2027 - 01 - 10), Taxas::default());
        assert_eq!(e.juros, Centavos(12_167)); // 365 dias = 12,1666... meses
    }

    #[test]
    fn arredonda_meio_centavo_para_cima() {
        // 2% de R$ 0,25 = 0,5 centavo
        let e = sugerir(Centavos(25), VENCIMENTO, date!(2026 - 01 - 11), Taxas::default());
        assert_eq!(e.multa, Centavos(1));
    }

    #[test]
    fn saldo_zero_ou_taxa_negativa_nao_gera_encargo() {
        let zero = sugerir(Centavos::ZERO, VENCIMENTO, date!(2026 - 03 - 01), Taxas::default());
        assert_eq!(zero.total(), Centavos::ZERO);
        let negativa = Taxas { multa_bp: -200, juros_mes_bp: -100 };
        let e = sugerir(Centavos::reais(1_000), VENCIMENTO, date!(2026 - 03 - 01), negativa);
        assert_eq!(e.total(), Centavos::ZERO);
    }
}
