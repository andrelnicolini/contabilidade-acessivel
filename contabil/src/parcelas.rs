//! Calendário de parcelas e recorrências.

use time::{Date, Month};

use crate::{Centavos, ErroContabil};

/// Divide o total em `n` parcelas iguais; os centavos que sobram vão na primeira.
pub fn dividir(total: Centavos, n: u32) -> Result<Vec<Centavos>, ErroContabil> {
    if n == 0 {
        return Err(ErroContabil::ValorInvalido("o número de parcelas deve ser pelo menos 1".into()));
    }
    if !total.positivo() {
        return Err(ErroContabil::ValorInvalido("o valor da conta deve ser maior que zero".into()));
    }
    let n_i = i64::from(n);
    let parcela = total.0 / n_i;
    if parcela == 0 {
        return Err(ErroContabil::ValorInvalido(format!("{total} não dá para dividir em {n} parcelas")));
    }
    let mut parcelas = vec![Centavos(parcela); n as usize];
    parcelas[0] = Centavos(parcela + total.0 % n_i);
    Ok(parcelas)
}

/// Mesmo dia `meses` depois; se o mês não tem esse dia, usa o último (31/01 + 1 = 28/02).
pub fn somar_meses(data: Date, meses: u32) -> Date {
    let indice = data.year() * 12 + i32::from(u8::from(data.month())) - 1 + meses as i32;
    let ano = indice.div_euclid(12);
    let mes = Month::try_from((indice.rem_euclid(12) + 1) as u8).expect("mês entre 1 e 12");
    let dia = data.day().min(mes.length(ano));
    Date::from_calendar_date(ano, mes, dia).expect("dia limitado ao fim do mês")
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn parcelas_somam_o_total_e_sobra_vai_na_primeira() {
        let p = dividir(Centavos::reais(100), 3).unwrap();
        assert_eq!(p, vec![Centavos(3_334), Centavos(3_333), Centavos(3_333)]);
        assert_eq!(p.iter().copied().sum::<Centavos>(), Centavos::reais(100));
    }

    #[test]
    fn zero_parcelas_ou_valor_pequeno_demais_e_recusado() {
        assert!(dividir(Centavos::reais(100), 0).is_err());
        assert!(dividir(Centavos(2), 3).is_err());
        assert!(dividir(Centavos::ZERO, 1).is_err());
    }

    #[test]
    fn dia_31_vira_fim_do_mes() {
        assert_eq!(somar_meses(date!(2026 - 01 - 31), 1), date!(2026 - 02 - 28));
        assert_eq!(somar_meses(date!(2026 - 01 - 31), 3), date!(2026 - 04 - 30));
    }

    #[test]
    fn fevereiro_bissexto() {
        assert_eq!(somar_meses(date!(2028 - 01 - 31), 1), date!(2028 - 02 - 29));
    }

    #[test]
    fn doze_meses_vira_o_ano() {
        assert_eq!(somar_meses(date!(2026 - 12 - 13), 12), date!(2027 - 12 - 13));
        assert_eq!(somar_meses(date!(2026 - 11 - 05), 2), date!(2027 - 01 - 05));
        assert_eq!(somar_meses(date!(2026 - 11 - 05), 0), date!(2026 - 11 - 05));
    }
}
