//! Importar extrato (OFX ou CSV) e o backup do app antigo. Só no PC e no navegador: o seletor
//! de arquivos (rfd) não existe no Android.

use super::*;

pub fn ligar(e: &Estado) {
    e.set_pode_importar(cfg!(not(target_os = "android")));
    e.on_abrir_importar(|| {
        daqui();
        preencher_bancos();
        preencher_pagamento(None);
        ui(|e| e.set_importar_resultado("".into()));
        ir("importar");
    });
    e.on_escolher_extrato(escolher_extrato);
    e.on_escolher_backup(escolher_backup);
    e.on_importar_csv(importar_csv);
    e.on_conciliar_importado(|| {
        daqui();
        conciliacao::carregar();
    });
}

/// Lista de bancos que Importar e Conciliação dividem: o banco escolhido numa vale na outra.
pub fn preencher_bancos() {
    let nomes = local(|l| {
        l.bancos_ids = lista(&l.bancos).iter().map(|b| n(&b["id"])).collect();
        lista(&l.bancos).iter().map(|b| s(&b["nome"])).collect::<Vec<_>>()
    });
    ui(|e| {
        let i = e.get_banco_i().clamp(0, (nomes.len() as i32 - 1).max(0));
        e.set_bancos_nomes(textos(nomes));
        e.set_banco_i(i);
    });
}

pub fn banco_escolhido() -> Option<i64> {
    let i = ui(|e| e.get_banco_i());
    let banco = local(|l| l.bancos_ids.get(i as usize).copied());
    if banco.is_none() {
        mostrar_erro("Cadastre antes uma conta bancária em Mais › Contas bancárias.");
    }
    banco
}

#[cfg(not(target_os = "android"))]
fn escolher_arquivo(filtro: &'static str, extensoes: &'static [&'static str], continuar: impl FnOnce(String, String) + 'static) {
    let _ = slint::spawn_local(async move {
        let Some(arquivo) = rfd::AsyncFileDialog::new().add_filter(filtro, extensoes).pick_file().await else { return };
        let nome = arquivo.file_name().to_lowercase();
        continuar(nome, formato::texto_do_arquivo(&arquivo.read().await));
    });
}

#[cfg(target_os = "android")]
fn escolher_arquivo(_: &'static str, _: &'static [&'static str], _: impl FnOnce(String, String) + 'static) {
    mostrar_erro("Importar arquivos só funciona no computador ou no navegador.");
}

fn escolher_extrato() {
    let Some(banco) = banco_escolhido() else { return };
    escolher_arquivo("Extrato do banco (OFX ou CSV)", &["ofx", "csv", "txt"], move |nome, conteudo| {
        if nome.ends_with(".ofx") {
            return enviar_extrato(banco, json!({ "formato": "ofx", "conteudo": conteudo }));
        }
        api::post(&ent("/extrato/previa"), json!({ "conteudo": conteudo }), move |v| {
            local(|l| (l.csv_banco, l.csv_conteudo) = (banco, conteudo));
            mostrar_colunas(&v);
        });
    });
}

/// Prévia das primeiras linhas e um palpite das colunas pelo nome do cabeçalho.
fn mostrar_colunas(previa: &Value) {
    let linhas: Vec<Vec<String>> =
        lista(&previa["linhas"]).iter().map(|l| lista(l).iter().map(s).collect()).collect();
    let primeira = linhas.first().cloned().unwrap_or_default();
    let achar = |nomes: &[&str], padrao: usize| {
        primeira.iter().position(|c| nomes.iter().any(|n| c.to_lowercase().contains(n))).unwrap_or(padrao) as i32
    };
    let (data, descricao, valor) =
        (achar(&["data"], 0), achar(&["hist", "descri", "lança", "memo"], 1), achar(&["valor", "quantia"], 2));
    // cabeçalho é a primeira linha quando ela não começa por uma data (dígito)
    let cabecalho = !primeira.first().is_some_and(|c| c.trim().starts_with(|ch: char| ch.is_ascii_digit()));
    let colunas = primeira.iter().enumerate().map(|(i, c)| format!("{} · {c}", i + 1));
    let exemplo = linhas.iter().map(|l| l.join("  |  "));
    ui(|e| {
        e.set_csv_colunas(textos(colunas));
        e.set_csv_exemplo(textos(exemplo));
        e.set_csv_data_i(data);
        e.set_csv_descricao_i(descricao);
        e.set_csv_valor_i(valor);
        e.set_csv_cabecalho(cabecalho);
    });
    daqui();
    ir("colunas-csv");
}

fn importar_csv() {
    let (data, descricao, valor, cabecalho) =
        ui(|e| (e.get_csv_data_i(), e.get_csv_descricao_i(), e.get_csv_valor_i(), e.get_csv_cabecalho()));
    let (banco, conteudo) = local(|l| (l.csv_banco, l.csv_conteudo.clone()));
    let colunas = json!({ "data": data, "descricao": descricao, "valor": valor, "cabecalho": cabecalho });
    enviar_extrato(banco, json!({ "formato": "csv", "conteudo": conteudo, "colunas": colunas }));
}

fn enviar_extrato(banco: i64, corpo: Value) {
    api::post(&ent(&format!("/contas-bancarias/{banco}/extrato")), corpo, move |v| {
        let periodo = if v["de"].is_null() {
            String::new()
        } else {
            format!(", de {} a {}", formato::data_para_tela(&s(&v["de"])), formato::data_para_tela(&s(&v["ate"])))
        };
        let texto = format!(
            "Extrato importado: {} linhas novas e {} que já estavam no app{periodo}.",
            n(&v["importadas"]),
            n(&v["repetidas"])
        );
        // a conciliação abre no mês da última linha do arquivo
        let mes = s(&v["ate"]).get(..7).map(String::from).unwrap_or_else(formato::mes_atual);
        local(|l| {
            l.conc_mes = mes;
            l.csv_conteudo.clear();
        });
        if ui(|e| e.get_tela().to_string()) == "colunas-csv" {
            voltar();
        }
        ui(|e| {
            e.set_importar_resultado(texto.into());
            e.set_importou_extrato(true);
        });
    });
}

fn escolher_backup() {
    let i = ui(|e| e.get_conta_pagamento_i());
    let conta = local(|l| l.pagamento.get(i as usize).cloned()).unwrap_or_else(|| "1.1.1".into());
    escolher_arquivo("Backup do app antigo (.json)", &["json"], move |_, conteudo| {
        let Ok(backup) = serde_json::from_str::<Value>(&conteudo) else {
            return mostrar_erro("Este arquivo não é um backup do app antigo (o conteúdo não é JSON).");
        };
        api::post(&ent("/importacao-antiga"), json!({ "backup": backup, "conta_pagamento": conta }), |v| {
            let categorias = lista(&v["categorias_criadas"]).iter().map(s).collect::<Vec<_>>();
            let mut texto = format!(
                "Backup importado: {} contas, {} pagamentos e {} fornecedores.",
                n(&v["contas"]),
                n(&v["baixas"]),
                n(&v["contatos"])
            );
            if !categorias.is_empty() {
                texto += &format!(" Categorias novas: {}.", categorias.join(", "));
            }
            if n(&v["puladas"]) > 0 {
                texto += &format!(" {} contas já tinham sido importadas antes e ficaram como estavam.", n(&v["puladas"]));
            }
            recarregar_locais();
            ui(|e| {
                e.set_importar_resultado(texto.into());
                e.set_importou_extrato(false);
            });
        });
    });
}
