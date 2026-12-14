//! DRE, fluxo de caixa, balancete, razão e vencidos (aging): só leitura, a API calcula tudo.

use super::*;

pub fn ligar(e: &Estado) {
    e.on_abrir_balancete(|| {
        daqui();
        ui(|e| e.set_balancete_ate(formato::hoje().into()));
        carregar_balancete();
    });
    e.on_atualizar_balancete(carregar_balancete);
    e.on_abrir_razao(|conta| {
        daqui();
        let hoje = formato::hoje();
        let inicio_do_mes = format!("01{}", &hoje[2..]);
        local(|l| l.razao_conta = conta.into());
        ui(|e| {
            e.set_razao_de(inicio_do_mes.into());
            e.set_razao_ate(hoje.into());
        });
        carregar_razao();
    });
    e.on_atualizar_razao(carregar_razao);
    e.on_ver_movimento(|id| {
        daqui();
        ver_lancamento(id.into());
    });
    e.on_abrir_vencidos(|tipo| {
        daqui();
        ui(|e| {
            e.set_vencidos_tipo(tipo);
            e.set_vencidos_data(formato::hoje().into());
        });
        carregar_vencidos();
    });
    e.on_atualizar_vencidos(carregar_vencidos);
    e.on_abrir_dre(|| {
        daqui();
        abrir_dre(formato::mes_atual());
    });
    e.on_mudar_mes_dre(|n| abrir_dre(local(|l| formato::mes_somar(&l.dre_mes, n))));
    // a conta do DRE abre o razão do mês que está na tela, não o mês de hoje
    e.on_abrir_razao_dre(|conta| {
        daqui();
        let (de, ate) = local(|l| {
            l.razao_conta = conta.into();
            (l.dre_de.clone(), l.dre_ate.clone())
        });
        ui(|e| {
            e.set_razao_de(formato::data_para_tela(&de).into());
            e.set_razao_ate(formato::data_para_tela(&ate).into());
        });
        carregar_razao();
    });
    e.on_abrir_fluxo(|| {
        daqui();
        abrir_fluxo(formato::mes_atual());
    });
    e.on_mudar_mes_fluxo(|n| abrir_fluxo(local(|l| formato::mes_somar(&l.fluxo_mes, n))));
}

pub fn abrir_dre(mes: String) {
    local(|l| l.dre_mes = mes);
    carregar_dre();
}

pub fn carregar_dre() {
    let mes = local(|l| l.dre_mes.clone());
    api::get(&ent(&format!("/dre?mes={mes}")), move |v| {
        let contas: Vec<ContaBalancete> = lista(&v["contas"])
            .iter()
            .map(|c| ContaBalancete {
                codigo: s(&c["codigo"]).into(),
                nome: s(&c["nome"]).into(),
                nivel: n(&c["nivel"]) as i32,
                saldo: formato::reais(n(&c["saldo"])).into(),
                analitica: c["analitica"] == true,
            })
            .collect();
        let resultado = n(&v["resultado"]);
        local(|l| (l.dre_de, l.dre_ate) = (s(&v["de"]), s(&v["ate"])));
        ui(|e| {
            e.set_dre_mes_nome(formato::mes_por_extenso(&mes).into());
            e.set_dre_contas(modelo(contas));
            e.set_dre_receitas(formato::reais(n(&v["receitas"])).into());
            e.set_dre_despesas(formato::reais(n(&v["despesas"])).into());
            e.set_dre_resultado(formato::reais(resultado.abs()).into());
            e.set_dre_sobrou(resultado >= 0);
        });
        ir("dre");
    });
}

pub fn abrir_fluxo(mes: String) {
    local(|l| l.fluxo_mes = mes);
    carregar_fluxo();
}

pub fn carregar_fluxo() {
    let mes = local(|l| l.fluxo_mes.clone());
    api::get(&ent(&format!("/fluxo-caixa?mes={mes}")), move |v| {
        let itens = |chave: &str| -> Vec<ValorNomeado> {
            lista(&v[chave])
                .iter()
                .map(|i| ValorNomeado { nome: s(&i["categoria"]).into(), valor: formato::reais(n(&i["valor"])).into() })
                .collect()
        };
        let (entradas, saidas) = (itens("entradas"), itens("saidas"));
        ui(|e| {
            e.set_fluxo_mes_nome(formato::mes_por_extenso(&mes).into());
            e.set_fluxo_inicial(formato::reais(n(&v["saldo_inicial"])).into());
            e.set_fluxo_entradas(modelo(entradas));
            e.set_fluxo_saidas(modelo(saidas));
            e.set_fluxo_total_entradas(formato::reais(n(&v["total_entradas"])).into());
            e.set_fluxo_total_saidas(formato::reais(n(&v["total_saidas"])).into());
            e.set_fluxo_final(formato::reais(n(&v["saldo_final"])).into());
        });
        ir("fluxo");
    });
}

pub fn carregar_balancete() {
    let Some(ate) = data_ou_erro(&ui(|e| e.get_balancete_ate())) else { return };
    api::get(&ent(&format!("/balancete?ate={ate}")), |v| {
        let contas: Vec<ContaBalancete> = lista(&v["contas"])
            .iter()
            .map(|c| ContaBalancete {
                codigo: s(&c["codigo"]).into(),
                nome: s(&c["nome"]).into(),
                nivel: n(&c["nivel"]) as i32,
                saldo: formato::reais(n(&c["saldo"])).into(),
                analitica: c["analitica"] == true,
            })
            .collect();
        let (debitos, creditos) = (formato::reais(n(&v["total_debitos"])), formato::reais(n(&v["total_creditos"])));
        ui(|e| {
            e.set_balancete_total(
                if contas.is_empty() { String::new() } else { format!("Débitos {debitos} = Créditos {creditos}") }.into(),
            );
            e.set_balancete_contas(modelo(contas));
        });
        ir("balancete");
    });
}

pub fn carregar_razao() {
    let (de, ate) = ui(|e| (e.get_razao_de(), e.get_razao_ate()));
    let Some(de) = data_ou_erro(&de) else { return };
    let Some(ate) = data_ou_erro(&ate) else { return };
    let conta = local(|l| l.razao_conta.clone());
    api::get(&ent(&format!("/razao?conta={conta}&de={de}&ate={ate}")), |v| {
        let movimentos: Vec<Movimento> = lista(&v["movimentos"])
            .iter()
            .map(|m| {
                let (debito, credito) = (n(&m["debito"]), n(&m["credito"]));
                let valor = if debito > 0 {
                    format!("Débito {}", formato::reais(debito))
                } else {
                    format!("Crédito {}", formato::reais(credito))
                };
                Movimento {
                    data: formato::data_para_tela(&s(&m["data"])).into(),
                    historico: s(&m["historico"]).into(),
                    valor: valor.into(),
                    saldo: formato::reais(n(&m["saldo"])).into(),
                    lancamento: n(&m["lancamento_id"]) as i32,
                }
            })
            .collect();
        ui(|e| {
            e.set_razao_titulo(format!("{} ({})", s(&v["nome"]), s(&v["conta"])).into());
            e.set_razao_anterior(formato::reais(n(&v["saldo_anterior"])).into());
            e.set_razao_final(formato::reais(n(&v["saldo_final"])).into());
            e.set_razao_movimentos(modelo(movimentos));
        });
        ir("razao");
    });
}

pub fn carregar_vencidos() {
    let (tipo, data) = ui(|e| (e.get_vencidos_tipo().to_string(), e.get_vencidos_data()));
    let Some(data) = data_ou_erro(&data) else { return };
    api::get(&ent(&format!("/aging?tipo={tipo}&data={data}")), |v| {
        let faixas: Vec<Faixa> = lista(&v["faixas"])
            .iter()
            .map(|f| {
                let itens: Vec<Titulo> = lista(&f["itens"]).iter().map(item_vencido).collect();
                Faixa {
                    nome: formato::faixa(f["faixa"].as_str().unwrap_or_default()).into(),
                    total: formato::reais(n(&f["total"])).into(),
                    quantidade: itens.len() as i32,
                    itens: modelo(itens),
                }
            })
            .collect();
        ui(|e| {
            e.set_vencidos_faixas(modelo(faixas));
            e.set_vencidos_total(formato::reais(n(&v["total"])).into());
        });
        ir("vencidos");
    });
}

fn item_vencido(t: &Value) -> Titulo {
    let mut detalhe = Vec::new();
    if let Some(c) = t["contato"].as_str() {
        detalhe.push(c.to_string());
    }
    detalhe.push(format!("vence {}", formato::data_para_tela(&s(&t["vencimento"]))));
    match n(&t["dias"]) {
        0 => {}
        1 => detalhe.push("1 dia de atraso".into()),
        dias => detalhe.push(format!("{dias} dias de atraso")),
    }
    Titulo {
        id: n(&t["titulo_id"]) as i32,
        descricao: s(&t["descricao"]).into(),
        detalhe: detalhe.join(" · ").into(),
        saldo: formato::reais(n(&t["saldo"])).into(),
        ..Default::default()
    }
}
