//! Conversões entre o que a tela mostra (dd/mm/aaaa, "1.234,56") e o que a API usa.

use contabil::Centavos;
use time::macros::format_description;

const TELA: &[time::format_description::BorrowedFormatItem<'static>] = format_description!("[day]/[month]/[year]");
const API: &[time::format_description::BorrowedFormatItem<'static>] = format_description!("[year]-[month]-[day]");

/// "19/02/2026" → "2026-02-19"; `None` se a data não existe.
pub fn data_para_api(texto: &str) -> Option<String> {
    time::Date::parse(texto.trim(), TELA).ok()?.format(API).ok()
}

/// "2026-02-19" → "19/02/2026"; devolve o texto como veio se não for data.
pub fn data_para_tela(texto: &str) -> String {
    time::Date::parse(texto, API).ok().and_then(|d| d.format(TELA).ok()).unwrap_or_else(|| texto.to_string())
}

/// shortcut: fuso fixo de Brasília (UTC-3), igual ao servidor; trocar se houver usuário em outro fuso.
pub fn hoje() -> String {
    let brasilia = time::UtcOffset::from_hms(-3, 0, 0).expect("fuso válido");
    time::OffsetDateTime::now_utc().to_offset(brasilia).date().format(TELA).unwrap_or_default()
}

/// Valor da API em centavos → "R$ 1.234,56".
pub fn reais(centavos: i64) -> String {
    Centavos(centavos).to_string()
}

/// Valor para preencher um campo editável: "1.234,56", sem "R$".
pub fn campo(centavos: i64) -> String {
    reais(centavos).trim_start_matches("R$ ").to_string()
}

/// Campo de valor da tela → centavos. Vazio vale zero (juros e desconto são opcionais).
pub fn valor(texto: &str) -> Option<i64> {
    if texto.trim().is_empty() { Some(0) } else { Centavos::de_texto(texto).map(|c| c.0) }
}

pub fn situacao(s: &str) -> &'static str {
    match s {
        "aberto" => "Em aberto",
        "vencido" => "Vencido",
        "parcial" => "Pago em parte",
        "pago" => "Pago",
        "cancelado" => "Cancelado",
        _ => "",
    }
}

/// Código da próxima subconta de `pai`: maior filho direto + 1, comparando números ("5.1.10" vem depois de "5.1.9").
pub fn proximo_codigo<'a>(pai: &str, codigos: impl IntoIterator<Item = &'a str>) -> String {
    let prefixo = format!("{pai}.");
    let maior = codigos
        .into_iter()
        .filter_map(|c| c.strip_prefix(&prefixo)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("{pai}.{}", maior + 1)
}

/// Faixa do aging da API → texto da tela.
pub fn faixa(chave: &str) -> &'static str {
    match chave {
        "a_vencer" => "A vencer",
        "1_30" => "1 a 30 dias",
        "31_60" => "31 a 60 dias",
        "61_90" => "61 a 90 dias",
        "mais_90" => "Mais de 90 dias",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_ida_e_volta() {
        assert_eq!(data_para_api("19/02/2026").as_deref(), Some("2026-02-19"));
        assert_eq!(data_para_tela("2026-02-19"), "19/02/2026");
    }

    #[test]
    fn data_invalida_e_none() {
        assert_eq!(data_para_api("30/02/2026"), None);
        assert_eq!(data_para_api("2026-02-19"), None);
        assert_eq!(data_para_api(""), None);
    }

    #[test]
    fn valores_de_campo() {
        assert_eq!(campo(103_000), "1.030,00");
        assert_eq!(valor(""), Some(0));
        assert_eq!(valor("30,5"), Some(3_050));
        assert_eq!(valor("abc"), None);
    }

    #[test]
    fn proximo_codigo_de_subconta() {
        assert_eq!(proximo_codigo("5.2", []), "5.2.1");
        assert_eq!(proximo_codigo("5.1", ["5.1.1", "5.1.2", "5.1.6"]), "5.1.7");
        assert_eq!(proximo_codigo("5.1", ["5.1.9", "5.1.10"]), "5.1.11");
        // neto, outro pai e o próprio pai não contam
        assert_eq!(proximo_codigo("5.1", ["5.1", "5.1.2", "5.1.2.1", "5.2.5", "5.10.9"]), "5.1.3");
    }

    #[test]
    fn faixas_do_aging() {
        assert_eq!(faixa("31_60"), "31 a 60 dias");
        assert_eq!(faixa("mais_90"), "Mais de 90 dias");
    }
}
