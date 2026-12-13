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
}
