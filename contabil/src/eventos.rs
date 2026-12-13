//! Os quatro eventos do dia a dia, em regime de competência.

use time::Date;

use crate::plano::{DESCONTOS_CONCEDIDOS, DESCONTOS_OBTIDOS, JUROS_MULTAS_PAGOS, JUROS_RECEBIDOS};
use crate::{Centavos, ErroContabil, Lancamento, Partida, Plano};

/// Reconhecimento de uma despesa ou receita na data de competência.
#[derive(Debug, Clone, Copy)]
pub struct Reconhecimento<'a> {
    pub data: Date,
    pub descricao: &'a str,
    /// Conta de despesa (5.x) ou receita (4.x).
    pub conta_resultado: &'a str,
    /// Conta a pagar (2.x) ou a receber (1.x) do título.
    pub conta_titulo: &'a str,
    pub valor_bruto: Centavos,
    /// Desconto incondicional, da nota: reduz a própria despesa ou receita.
    pub desconto_comercial: Centavos,
    pub centro_custo: &'a str,
}

/// Baixa (total ou parcial) de um título.
#[derive(Debug, Clone, Copy)]
pub struct Baixa<'a> {
    pub data: Date,
    pub descricao: &'a str,
    pub conta_titulo: &'a str,
    pub conta_banco: &'a str,
    /// Quanto da obrigação está sendo quitado agora.
    pub principal: Centavos,
    /// Juros e multa confirmados pelo usuário (veja `encargos::sugerir`).
    pub encargos: Centavos,
    /// Desconto condicional, por pagar ou receber antes: vai para o resultado financeiro.
    pub desconto_financeiro: Centavos,
    pub centro_custo: &'a str,
}

/// D despesa (bruto − desconto comercial) / C conta a pagar.
pub fn reconhecer_despesa(plano: &Plano, r: &Reconhecimento) -> Result<Lancamento, ErroContabil> {
    let valor = valor_liquido(r)?;
    Lancamento::novo(
        plano,
        r.data,
        format!("Despesa: {}", r.descricao),
        vec![
            Partida::debito(r.conta_resultado, valor).com_centro(r.centro_custo),
            Partida::credito(r.conta_titulo, valor),
        ],
    )
}

/// D conta a receber / C receita (bruto − desconto comercial).
pub fn reconhecer_receita(plano: &Plano, r: &Reconhecimento) -> Result<Lancamento, ErroContabil> {
    let valor = valor_liquido(r)?;
    Lancamento::novo(
        plano,
        r.data,
        format!("Receita: {}", r.descricao),
        vec![
            Partida::debito(r.conta_titulo, valor),
            Partida::credito(r.conta_resultado, valor).com_centro(r.centro_custo),
        ],
    )
}

/// D conta a pagar (principal) + D juros e multas / C banco + C descontos obtidos.
pub fn baixar_pagamento(plano: &Plano, b: &Baixa) -> Result<Lancamento, ErroContabil> {
    let banco = valor_no_banco(b)?;
    Lancamento::novo(
        plano,
        b.data,
        format!("Pagamento: {}", b.descricao),
        sem_zeros(vec![
            Partida::debito(b.conta_titulo, b.principal),
            Partida::debito(JUROS_MULTAS_PAGOS, b.encargos).com_centro(b.centro_custo),
            Partida::credito(b.conta_banco, banco),
            Partida::credito(DESCONTOS_OBTIDOS, b.desconto_financeiro).com_centro(b.centro_custo),
        ]),
    )
}

/// D banco + D descontos concedidos / C conta a receber (principal) + C juros recebidos.
pub fn baixar_recebimento(plano: &Plano, b: &Baixa) -> Result<Lancamento, ErroContabil> {
    let banco = valor_no_banco(b)?;
    Lancamento::novo(
        plano,
        b.data,
        format!("Recebimento: {}", b.descricao),
        sem_zeros(vec![
            Partida::debito(b.conta_banco, banco),
            Partida::debito(DESCONTOS_CONCEDIDOS, b.desconto_financeiro).com_centro(b.centro_custo),
            Partida::credito(b.conta_titulo, b.principal),
            Partida::credito(JUROS_RECEBIDOS, b.encargos).com_centro(b.centro_custo),
        ]),
    )
}

fn valor_liquido(r: &Reconhecimento) -> Result<Centavos, ErroContabil> {
    if !r.valor_bruto.positivo() {
        return Err(ErroContabil::ValorInvalido("o valor da conta deve ser maior que zero".into()));
    }
    if r.desconto_comercial < Centavos::ZERO || r.desconto_comercial >= r.valor_bruto {
        return Err(ErroContabil::ValorInvalido(
            "o desconto comercial deve ser menor que o valor da conta".into(),
        ));
    }
    Ok(r.valor_bruto - r.desconto_comercial)
}

fn valor_no_banco(b: &Baixa) -> Result<Centavos, ErroContabil> {
    if !b.principal.positivo() {
        return Err(ErroContabil::ValorInvalido("o valor baixado deve ser maior que zero".into()));
    }
    if b.encargos < Centavos::ZERO || b.desconto_financeiro < Centavos::ZERO {
        return Err(ErroContabil::ValorInvalido("juros, multa e desconto não podem ser negativos".into()));
    }
    let bruto = b.principal + b.encargos;
    if b.desconto_financeiro > bruto {
        return Err(ErroContabil::ValorInvalido(
            "o desconto financeiro não pode ser maior que o valor a pagar".into(),
        ));
    }
    Ok(bruto - b.desconto_financeiro)
}

fn sem_zeros(partidas: Vec<Partida>) -> Vec<Partida> {
    partidas.into_iter().filter(|p| p.valor != Centavos::ZERO).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lado, TipoEntidade};
    use time::macros::date;

    fn plano() -> Plano {
        Plano::modelo(TipoEntidade::Empresa)
    }

    fn resumo(l: &Lancamento) -> Vec<(&str, Lado, i64, Option<&str>)> {
        l.partidas()
            .iter()
            .map(|p| (p.conta.as_str(), p.lado, p.valor.0, p.centro_custo.as_deref()))
            .collect()
    }

    fn despesa(bruto: i64, desconto: i64) -> Reconhecimento<'static> {
        Reconhecimento {
            data: date!(2026 - 01 - 10),
            descricao: "Aluguel de janeiro",
            conta_resultado: "5.1.1",
            conta_titulo: "2.1.1",
            valor_bruto: Centavos::reais(bruto),
            desconto_comercial: Centavos::reais(desconto),
            centro_custo: "Geral",
        }
    }

    fn pagamento(principal: i64, encargos: i64, desconto: i64) -> Baixa<'static> {
        Baixa {
            data: date!(2026 - 01 - 15),
            descricao: "Aluguel de janeiro",
            conta_titulo: "2.1.1",
            conta_banco: "1.1.2",
            principal: Centavos::reais(principal),
            encargos: Centavos::reais(encargos),
            desconto_financeiro: Centavos::reais(desconto),
            centro_custo: "Geral",
        }
    }

    #[test]
    fn despesa_com_desconto_comercial_reconhece_o_liquido() {
        let l = reconhecer_despesa(&plano(), &despesa(1_000, 100)).unwrap();
        assert_eq!(
            resumo(&l),
            [
                ("5.1.1", Lado::Debito, 90_000, Some("Geral")),
                ("2.1.1", Lado::Credito, 90_000, None),
            ]
        );
        assert_eq!(l.historico(), "Despesa: Aluguel de janeiro");
    }

    #[test]
    fn pagamento_simples_debita_fornecedor_e_credita_banco() {
        let l = baixar_pagamento(&plano(), &pagamento(500, 0, 0)).unwrap();
        assert_eq!(
            resumo(&l),
            [("2.1.1", Lado::Debito, 50_000, None), ("1.1.2", Lado::Credito, 50_000, None)]
        );
    }

    #[test]
    fn pagamento_com_juros_vai_para_despesa_financeira() {
        let l = baixar_pagamento(&plano(), &pagamento(1_000, 30, 0)).unwrap();
        assert_eq!(
            resumo(&l),
            [
                ("2.1.1", Lado::Debito, 100_000, None),
                (JUROS_MULTAS_PAGOS, Lado::Debito, 3_000, Some("Geral")),
                ("1.1.2", Lado::Credito, 103_000, None),
            ]
        );
    }

    #[test]
    fn pagamento_com_desconto_financeiro_vai_para_receita_financeira() {
        let l = baixar_pagamento(&plano(), &pagamento(1_000, 0, 20)).unwrap();
        assert_eq!(
            resumo(&l),
            [
                ("2.1.1", Lado::Debito, 100_000, None),
                ("1.1.2", Lado::Credito, 98_000, None),
                (DESCONTOS_OBTIDOS, Lado::Credito, 2_000, Some("Geral")),
            ]
        );
    }

    #[test]
    fn baixa_parcial_em_duas_vezes_quita_o_reconhecido() {
        let p = plano();
        let lancamentos = [
            reconhecer_despesa(&p, &despesa(1_000, 0)).unwrap(),
            baixar_pagamento(&p, &pagamento(400, 0, 0)).unwrap(),
            baixar_pagamento(&p, &pagamento(600, 0, 0)).unwrap(),
        ];
        let saldo_a_pagar: i64 = lancamentos
            .iter()
            .flat_map(|l| l.partidas())
            .filter(|x| x.conta == "2.1.1")
            .map(|x| if x.lado == Lado::Credito { x.valor.0 } else { -x.valor.0 })
            .sum();
        assert_eq!(saldo_a_pagar, 0);
    }

    #[test]
    fn recebimento_com_juros_e_desconto_espelha_o_pagamento() {
        let b = Baixa {
            conta_titulo: "1.1.3",
            descricao: "Serviço de janeiro",
            ..pagamento(1_000, 10, 5)
        };
        let l = baixar_recebimento(&plano(), &b).unwrap();
        assert_eq!(
            resumo(&l),
            [
                ("1.1.2", Lado::Debito, 100_500, None),
                (DESCONTOS_CONCEDIDOS, Lado::Debito, 500, Some("Geral")),
                ("1.1.3", Lado::Credito, 100_000, None),
                (JUROS_RECEBIDOS, Lado::Credito, 1_000, Some("Geral")),
            ]
        );
        assert_eq!(l.historico(), "Recebimento: Serviço de janeiro");
    }

    #[test]
    fn receita_com_desconto_comercial_reconhece_o_liquido() {
        let r = Reconhecimento {
            conta_resultado: "4.1.1",
            conta_titulo: "1.1.3",
            ..despesa(2_000, 200)
        };
        let l = reconhecer_receita(&plano(), &r).unwrap();
        assert_eq!(
            resumo(&l),
            [
                ("1.1.3", Lado::Debito, 180_000, None),
                ("4.1.1", Lado::Credito, 180_000, Some("Geral")),
            ]
        );
    }

    #[test]
    fn desconto_comercial_igual_ao_valor_e_rejeitado() {
        let r = reconhecer_despesa(&plano(), &despesa(1_000, 1_000));
        assert!(matches!(r, Err(ErroContabil::ValorInvalido(_))));
    }

    #[test]
    fn desconto_financeiro_maior_que_o_devido_e_rejeitado() {
        let r = baixar_pagamento(&plano(), &pagamento(100, 0, 101));
        assert!(matches!(r, Err(ErroContabil::ValorInvalido(_))));
    }

    #[test]
    fn baixa_sem_centro_de_custo_com_juros_e_rejeitada() {
        let b = Baixa { centro_custo: "", ..pagamento(100, 5, 0) };
        let r = baixar_pagamento(&plano(), &b);
        assert_eq!(r, Err(ErroContabil::CentroCustoObrigatorio(JUROS_MULTAS_PAGOS.into())));
    }
}
