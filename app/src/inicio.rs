//! Aba Início: os quatro números do resumo; cada um abre o detalhe.

use super::*;

pub fn ligar(e: &Estado) {
    e.on_abrir_indicador(|acao| match acao.as_str() {
        "saldo" => {
            daqui();
            ui(|e| e.set_balancete_ate(formato::hoje().into()));
            contabilidade::carregar_balancete();
        }
        "resultado" => {
            daqui();
            contabilidade::abrir_dre(formato::mes_atual());
        }
        tipo => abrir_aba(tipo.into()), // "pagar" ou "receber": a própria aba
    });
}

fn contas(quantidade: i64) -> String {
    if quantidade == 1 { "1 conta".into() } else { format!("{quantidade} contas") }
}

/// "3 contas, 1 vencida (R$ 150,00)".
fn semana(t: &Value) -> (String, bool) {
    let (quantidade, vencidas) = (n(&t["quantidade"]), n(&t["vencidos_quantidade"]));
    let texto = match (quantidade, vencidas) {
        (0, _) => "Nada vencendo".to_string(),
        (q, 0) => contas(q),
        (q, 1) => format!("{}, 1 vencida ({})", contas(q), formato::reais(n(&t["vencidos_total"]))),
        (q, v) => format!("{}, {v} vencidas ({})", contas(q), formato::reais(n(&t["vencidos_total"]))),
    };
    (texto, vencidas > 0)
}

pub fn carregar() {
    api::get(&ent("/resumo"), |v| {
        let indicador = |titulo: &str, valor: i64, detalhe: String, alerta: bool, acao: &str| Indicador {
            titulo: titulo.into(),
            valor: formato::reais(valor).into(),
            detalhe: detalhe.into(),
            alerta,
            acao: acao.into(),
        };
        let saldo = n(&v["saldo_disponivel"]);
        let resultado = n(&v["resultado_mes"]);
        let mes = formato::mes_por_extenso(&s(&v["mes"]));
        let (pagar, atraso_pagar) = semana(&v["pagar"]);
        let (receber, atraso_receber) = semana(&v["receber"]);
        let resultado_texto = match resultado {
            0 => format!("Nada sobrou nem faltou em {mes}"),
            r if r > 0 => format!("Sobrou em {mes}"),
            _ => format!("Faltou em {mes}"),
        };
        let itens = vec![
            indicador("Saldo disponível", saldo, "Dinheiro e contas bancárias".into(), saldo < 0, "saldo"),
            indicador("A pagar em 7 dias", n(&v["pagar"]["total"]), pagar, atraso_pagar, "pagar"),
            indicador("Resultado do mês", resultado, resultado_texto, resultado < 0, "resultado"),
            indicador("A receber em 7 dias", n(&v["receber"]["total"]), receber, atraso_receber, "receber"),
        ];
        ui(|e| e.set_indicadores(modelo(itens)));
        ir("inicio");
    });
}
