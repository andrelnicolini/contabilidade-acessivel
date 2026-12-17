//! Conciliação: as linhas do extrato do mês ao lado do que o app já sabe, e o painel de cada linha
//! (ligar a um lançamento, dar baixa numa conta em aberto, lançar numa conta, ignorar ou desfazer).
//! Aqui também fica o saldo de abertura da conta bancária.

use super::*;

pub fn ligar(e: &Estado) {
    e.on_abrir_conciliacao(|| {
        daqui();
        importar::preencher_bancos();
        carregar();
    });
    e.on_mudar_mes_conciliacao(|n| {
        local(|l| l.conc_mes = formato::mes_somar(&mes(l), n));
        carregar();
    });
    e.on_trocar_banco_conciliacao(carregar);
    e.on_abrir_linha(|i| {
        daqui();
        abrir_linha(i as usize);
    });
    e.on_usar_sugestao(|i| {
        let corpo = local(|l| l.conc_sugestoes.get(i as usize).cloned());
        if let Some(corpo) = corpo {
            conciliar(corpo);
        }
    });
    e.on_lancar_linha(lancar);
    e.on_ignorar_linha(|| conciliar(json!({ "ignorar": true })));
    e.on_desfazer_linha(|| {
        let id = local(|l| l.conc_linha_id);
        api::post(&ent(&format!("/extrato/{id}/desfazer")), json!({}), |_| voltar());
    });
    e.on_gravar_saldo_abertura(|d, v| gravar_saldo_abertura(&d, &v));
}

fn mes(l: &mut Local) -> String {
    if l.conc_mes.is_empty() {
        l.conc_mes = formato::mes_atual();
    }
    l.conc_mes.clone()
}

pub fn carregar() {
    let Some(banco) = importar::banco_escolhido() else { return };
    let mes = local(mes);
    api::get(&ent(&format!("/contas-bancarias/{banco}/extrato?mes={mes}")), move |v| {
        let linhas: Vec<LinhaExtrato> = lista(&v["linhas"]).iter().map(linha).collect();
        let ate = formato::data_para_tela(&s(&v["ate"]));
        ui(|e| {
            e.set_conc_mes_nome(formato::mes_por_extenso(&mes).into());
            e.set_conc_saldo_app(formato::reais(n(&v["saldo_app"])).into());
            e.set_conc_saldo_data(ate.into());
            e.set_conc_soma(formato::reais(n(&v["soma_extrato"])).into());
            e.set_conc_linhas(modelo(linhas));
        });
        local(|l| l.conc = v);
        ir("conciliacao");
    });
}

fn linha(l: &Value) -> LinhaExtrato {
    let sugestoes = lista(&l["sugestoes"]["lancamentos"]).len() + lista(&l["sugestoes"]["titulos"]).len();
    LinhaExtrato {
        data: formato::data_para_tela(&s(&l["data"])).into(),
        descricao: s(&l["descricao"]).into(),
        valor: formato::reais(n(&l["valor"])).into(),
        situacao: s(&l["situacao"]).into(),
        sugestoes: sugestoes as i32,
        lancamento: n(&l["lancamento_id"]) as i32,
    }
}

fn abrir_linha(i: usize) {
    let (dados, sugestoes, nomes, conta_i) = local(|l| {
        let dados = l.conc["linhas"][i].clone();
        l.conc_linha_id = n(&dados["id"]);
        let mut corpos = Vec::new();
        let mut sugestoes = Vec::new();
        for x in lista(&dados["sugestoes"]["lancamentos"]) {
            corpos.push(json!({ "lancamento_id": x["id"] }));
            sugestoes.push(Sugestao {
                acao: "Ligar".into(),
                texto: format!("Já lançado: {}", s(&x["historico"])).into(),
                detalhe: format!("{} · {}", formato::data_para_tela(&s(&x["data"])), formato::reais(n(&x["valor"]))).into(),
            });
        }
        for x in lista(&dados["sugestoes"]["titulos"]) {
            corpos.push(json!({ "titulo_id": x["id"] }));
            sugestoes.push(Sugestao {
                acao: "Dar baixa".into(),
                texto: format!("Em aberto: {}", s(&x["descricao"])).into(),
                detalhe: format!(
                    "vence {} · falta {}",
                    formato::data_para_tela(&s(&x["vencimento"])),
                    formato::reais(n(&x["saldo"]))
                )
                .into(),
            });
        }
        l.conc_sugestoes = corpos;
        // lançar: contas analíticas, menos a do próprio banco
        let contas: Vec<&Value> = lista(&l.contas)
            .iter()
            .filter(|c| c["analitica"] == true && c["codigo"] != l.conc["conta"])
            .collect();
        l.conc_contas = contas.iter().map(|c| s(&c["codigo"])).collect();
        let nomes: Vec<String> = contas.iter().map(|c| format!("{} {}", s(&c["codigo"]), s(&c["nome"]))).collect();
        // palpite: saída vai para uma despesa (5), entrada para uma receita (4)
        let grupo = if n(&dados["valor"]) < 0 { "5" } else { "4" };
        let conta_i = l.conc_contas.iter().position(|c| c.starts_with(grupo)).unwrap_or(0);
        (dados, sugestoes, nomes, conta_i)
    });
    ui(|e| {
        e.set_conc_linha(linha(&dados));
        e.set_conc_sugestoes(modelo(sugestoes));
        e.set_conc_contas(textos(nomes));
        e.set_conc_conta_i(conta_i as i32);
        e.set_conc_historico(s(&dados["descricao"]).into());
    });
    ir("linha-extrato");
}

fn conciliar(corpo: Value) {
    let id = local(|l| l.conc_linha_id);
    api::post(&ent(&format!("/extrato/{id}/conciliacao")), corpo, |_| voltar());
}

fn lancar() {
    let (i, historico) = ui(|e| (e.get_conc_conta_i(), e.get_conc_historico().trim().to_string()));
    let Some(conta) = local(|l| l.conc_contas.get(i as usize).cloned()) else {
        return mostrar_erro("Escolha a conta onde lançar.");
    };
    let historico = if historico.is_empty() { Value::Null } else { json!(historico) };
    conciliar(json!({ "conta": conta, "historico": historico }));
}

fn gravar_saldo_abertura(data: &str, valor: &str) {
    let Some(data) = data_ou_erro(data) else { return };
    let Some(valor) = formato::valor_com_sinal(valor).filter(|v| *v != 0) else {
        return mostrar_erro("Valor inválido. Escreva, por exemplo, 1.500,00 (ou -200,00 se a conta estava negativa).");
    };
    let banco = local(|l| l.cad_chave.clone());
    api::post(&ent(&format!("/contas-bancarias/{banco}/saldo-abertura")), json!({ "data": data, "valor": valor }), |v| {
        recarregar_locais();
        ver_lancamento(n(&v["lancamento_id"]));
    });
}
