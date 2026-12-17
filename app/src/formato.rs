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

const MESES: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho",
    "julho", "agosto", "setembro", "outubro", "novembro", "dezembro",
];

fn ano_mes(mes: &str) -> Option<(i32, i32)> {
    let (a, m) = mes.split_once('-')?;
    let m: i32 = m.parse().ok()?;
    (1..=12).contains(&m).then_some((a.parse().ok()?, m))
}

/// "2026-01" com −1 → "2025-12"; mês inválido volta como veio.
pub fn mes_somar(mes: &str, n: i32) -> String {
    let Some((a, m)) = ano_mes(mes) else { return mes.to_string() };
    let total = a * 12 + (m - 1) + n;
    format!("{:04}-{:02}", total.div_euclid(12), total.rem_euclid(12) + 1)
}

/// "2026-12" → "dezembro de 2026".
pub fn mes_por_extenso(mes: &str) -> String {
    ano_mes(mes).map(|(a, m)| format!("{} de {a}", MESES[m as usize - 1])).unwrap_or_else(|| mes.to_string())
}

/// Mês de hoje, "AAAA-MM".
pub fn mes_atual() -> String {
    let h = hoje(); // dd/mm/aaaa
    format!("{}-{}", &h[6..10], &h[3..5])
}

/// Bytes do arquivo escolhido → texto. Bancos brasileiros ainda mandam OFX e CSV em Latin-1.
// shortcut: o que não é UTF-8 válido é lido como Latin-1 (Windows-1252 troca só 0x80–0x9F), trocar por encoding_rs se aparecer "€" ou aspas curvas erradas
#[cfg_attr(target_os = "android", allow(dead_code))] // sem seletor de arquivos no Android
pub fn texto_do_arquivo(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(t) => t.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// "-150,00" → -15000: o saldo de abertura pode ser negativo (conta no cheque especial).
pub fn valor_com_sinal(texto: &str) -> Option<i64> {
    let t = texto.trim();
    match t.strip_prefix('-') {
        Some(resto) => Centavos::de_texto(resto).map(|c| -c.0),
        None => Centavos::de_texto(t).map(|c| c.0),
    }
}

/// Endereço digitado no login → `http://host:porta`. Aceita sem `http://`, sem porta (3000) e com `/` no fim.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub fn endereco_servidor(texto: &str) -> Option<String> {
    let t = texto.trim();
    if t.contains(char::is_whitespace) {
        return None;
    }
    let (esquema, resto) = t.split_once("://").unwrap_or(("http", t));
    let resto = resto.trim_end_matches('/');
    if resto.is_empty() {
        return None;
    }
    // porta: ":número" depois do último "]" (IPv6) ou no host comum
    let host = resto.rsplit(']').next().unwrap_or(resto);
    let porta = if host.contains(':') { "" } else { ":3000" };
    Some(format!("{esquema}://{resto}{porta}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endereco_do_servidor() {
        assert_eq!(endereco_servidor("192.168.0.10").as_deref(), Some("http://192.168.0.10:3000"));
        assert_eq!(endereco_servidor(" http://pc.tail1234.ts.net:3000/ ").as_deref(), Some("http://pc.tail1234.ts.net:3000"));
        assert_eq!(endereco_servidor("https://x:8443").as_deref(), Some("https://x:8443"));
        assert_eq!(endereco_servidor("100.64.0.1:3000").as_deref(), Some("http://100.64.0.1:3000"));
        assert_eq!(endereco_servidor(""), None);
        assert_eq!(endereco_servidor("a b"), None);
        assert_eq!(endereco_servidor("http://"), None);
    }

    #[test]
    fn arquivo_em_utf8_com_bom_e_em_latin1() {
        assert_eq!(texto_do_arquivo("\u{feff}Histórico".as_bytes()), "Histórico");
        assert_eq!(texto_do_arquivo(b"Hist\xF3rico"), "Histórico");
    }

    #[test]
    fn valor_negativo() {
        assert_eq!(valor_com_sinal("-1.500,25"), Some(-150_025));
        assert_eq!(valor_com_sinal("20"), Some(2_000));
        assert_eq!(valor_com_sinal("x"), None);
    }

    #[test]
    fn meses() {
        assert_eq!(mes_somar("2026-01", -1), "2025-12");
        assert_eq!(mes_somar("2026-12", 1), "2027-01");
        assert_eq!(mes_somar("2026-05", 0), "2026-05");
        assert_eq!(mes_por_extenso("2026-12"), "dezembro de 2026");
        assert_eq!(mes_por_extenso("2026-03"), "março de 2026");
        assert_eq!(mes_atual().len(), 7);
    }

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
    fn faixas_do_aging() {
        assert_eq!(faixa("31_60"), "31 a 60 dias");
        assert_eq!(faixa("mais_90"), "Mais de 90 dias");
    }
}
