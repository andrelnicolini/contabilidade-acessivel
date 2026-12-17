//! Importa o JSON do "EXPORTAR BACKUP" do app antigo (`index.html`): contas a pagar viram títulos
//! com suas baixas, categorias viram subcontas de 5.1 e fornecedores Pix viram contatos.
//! Tudo numa transação: se uma conta falhar, nada entra.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
};
use contabil::plano::proximo_codigo;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use time::Date;

use crate::auditoria::registrar;
use crate::auth::Usuario;
use crate::cadastros::inserir_conta;
use crate::entidades::exigir_membro;
use crate::erro::{ErroApi, Resultado};
use crate::lancamentos::carregar_plano;
use crate::titulos::{NovaBaixa, NovoTitulo, Tipo, criar_titulos, gravar_baixa};

#[derive(Debug, PartialEq)]
pub struct ContaAntiga {
    pub id: String,
    pub descricao: String,
    pub categoria: String,
    pub vencimento: Date,
    pub bruto: i64,
    pub desconto: i64,
    /// (data, valor pago), em ordem de data
    pub pagamentos: Vec<(Date, i64)>,
}

#[derive(Debug, PartialEq)]
pub struct FornecedorAntigo {
    pub nome: String,
    pub chave_pix: Option<String>,
    pub documento: Option<String>,
}

pub struct Backup {
    pub contas: Vec<ContaAntiga>,
    pub categorias: Vec<String>,
    pub fornecedores: Vec<FornecedorAntigo>,
}

/// O app antigo guardava reais em float: arredondar ao centavo.
fn centavos(v: &Value) -> Option<i64> {
    v.as_f64().map(|f| (f * 100.0).round() as i64)
}

fn dia(texto: &str) -> Option<Date> {
    Date::parse(texto.trim(), time::macros::format_description!("[year]-[month]-[day]")).ok()
}

fn texto(v: &Value) -> &str {
    v.as_str().map(str::trim).unwrap_or_default()
}

pub fn ler_backup(v: &Value) -> Result<Backup, String> {
    let bills = v["bills"].as_array().ok_or("este arquivo não é um backup do app antigo")?;
    let mut contas = Vec::new();
    for (i, b) in bills.iter().enumerate() {
        let desc = texto(&b["desc"]);
        let erro = |motivo: &str| format!("conta {} (\"{desc}\"): {motivo}", i + 1);
        let id = match &b["id"] {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => return Err(erro("sem identificador")),
        };
        if desc.is_empty() {
            return Err(erro("sem descrição"));
        }
        let vencimento = dia(texto(&b["venc"])).ok_or_else(|| erro("vencimento inválido"))?;
        let bruto = centavos(&b["bruto"]).or_else(|| centavos(&b["total"])).ok_or_else(|| erro("sem valor"))?;
        let desconto = if b["desconto"].is_null() { 0 } else { centavos(&b["desconto"]).ok_or_else(|| erro("desconto inválido"))? };
        if bruto <= 0 || desconto < 0 || desconto >= bruto {
            return Err(erro("o valor deve ser positivo e maior que o desconto"));
        }
        let mut pagamentos = Vec::new();
        match b["pays"].as_array().filter(|p| !p.is_empty()) {
            Some(pays) => {
                for p in pays {
                    let data = dia(texto(&p["d"])).ok_or_else(|| erro("pagamento com data inválida"))?;
                    let valor = centavos(&p["v"]).filter(|v| *v > 0).ok_or_else(|| erro("pagamento com valor inválido"))?;
                    pagamentos.push((data, valor));
                }
            }
            // versão antiga do app: só o total pago, sem data; o app antigo usava o vencimento
            None => pagamentos.extend(centavos(&b["paid"]).filter(|v| *v > 0).map(|v| (vencimento, v))),
        }
        pagamentos.sort_by_key(|p| p.0);
        let obs = texto(&b["obs"]);
        contas.push(ContaAntiga {
            id,
            descricao: if obs.is_empty() { desc.to_string() } else { format!("{desc} — {obs}") },
            categoria: Some(texto(&b["cat"])).filter(|c| !c.is_empty()).unwrap_or("Outros").to_string(),
            vencimento,
            bruto,
            desconto,
            pagamentos,
        });
    }
    let lista = |chave: &str| v[chave].as_array().cloned().unwrap_or_default();
    let categorias = lista("categorias").iter().map(texto).filter(|c| !c.is_empty()).map(String::from).collect();
    let fornecedores = lista("fornecedores")
        .iter()
        .filter(|f| !texto(&f["nome"]).is_empty())
        .map(|f| {
            let chave = Some(texto(&f["chave"]).to_string()).filter(|c| !c.is_empty());
            let documento = chave.clone().filter(|_| matches!(texto(&f["chaveTipo"]), "CPF" | "CNPJ"));
            FornecedorAntigo { nome: texto(&f["nome"]).to_string(), chave_pix: chave, documento }
        })
        .collect();
    Ok(Backup { contas, categorias, fornecedores })
}

/// (data, principal, encargos) por pagamento. O que passa do total vira juros e multa, como no
/// app antigo; pagamento só de encargos (conta já quitada) soma na baixa anterior, porque a baixa
/// exige principal.
pub fn baixas_da_conta(c: &ContaAntiga) -> Vec<(Date, i64, i64)> {
    let total = c.bruto - c.desconto;
    let mut pago = 0;
    let mut baixas: Vec<(Date, i64, i64)> = Vec::new();
    for &(data, valor) in &c.pagamentos {
        let principal = valor.min(total - pago).max(0);
        pago += principal;
        if principal > 0 {
            baixas.push((data, principal, valor - principal));
        } else if let Some(ultima) = baixas.last_mut() {
            ultima.2 += valor;
        }
    }
    baixas
}

/// O app antigo não tem competência: usa o vencimento. Conta paga adiantada tem competência no
/// dia do pagamento, porque a baixa não pode vir antes da competência.
pub fn competencia(c: &ContaAntiga) -> Date {
    c.pagamentos.first().map_or(c.vencimento, |p| p.0.min(c.vencimento))
}

#[derive(Deserialize)]
pub struct Importacao {
    backup: Value,
    conta_pagamento: String,
}

/// Erro de uma conta leva o nome dela, para achar no app antigo.
fn da_conta(c: &ContaAntiga) -> impl Fn(ErroApi) -> ErroApi + '_ {
    move |e| match e {
        ErroApi::Invalido(m) => ErroApi::Invalido(format!("conta \"{}\": {m}", c.descricao)),
        outro => outro,
    }
}

/// Contas já importadas (pelo id antigo) são puladas: dá para importar um backup mais novo.
/// shortcut: conta antiga alterada depois de importada não é atualizada; tratar se o autor precisar.
pub async fn importar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(i): Json<Importacao>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let backup = ler_backup(&i.backup).map_err(ErroApi::Invalido)?;
    let pagamento = i.conta_pagamento.trim();
    if !["1.1.1", "1.1.2"].iter().any(|g| pagamento == *g || pagamento.starts_with(&format!("{g}."))) {
        return Err(ErroApi::Invalido("escolha Dinheiro (1.1.1) ou um banco (1.1.2) para as contas já pagas".into()));
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let geral: i64 =
        sqlx::query_scalar("SELECT id FROM centros_custo WHERE entidade_id = ? AND nome = 'Geral' AND ativo = 1")
            .bind(entidade)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| ErroApi::Invalido("ative o centro de custo Geral para importar".into()))?;

    // categoria antiga → conta de despesa com o mesmo nome, ou subconta nova de 5.1
    let plano = carregar_plano(&mut tx, entidade).await?;
    let despesas: Vec<(String, String)> =
        sqlx::query_as("SELECT codigo, nome FROM contas WHERE entidade_id = ? AND codigo LIKE '5.%' AND ativo = 1 ORDER BY codigo")
            .bind(entidade)
            .fetch_all(&mut *tx)
            .await?;
    let mut mapa: HashMap<String, String> = HashMap::new();
    for (codigo, nome) in despesas.into_iter().filter(|(c, _)| plano.analitica(c)) {
        mapa.entry(nome.trim().to_lowercase()).or_insert(codigo);
    }
    let mut criadas = Vec::new();
    for nome in backup.categorias.iter().chain(backup.contas.iter().map(|c| &c.categoria)) {
        if mapa.contains_key(&nome.to_lowercase()) {
            continue;
        }
        let filhas: Vec<String> = sqlx::query_scalar("SELECT codigo FROM contas WHERE entidade_id = ? AND codigo LIKE '5.1.%'")
            .bind(entidade)
            .fetch_all(&mut *tx)
            .await?;
        let codigo = proximo_codigo("5.1", filhas.iter().map(String::as_str));
        inserir_conta(&mut tx, entidade, &codigo, nome).await?;
        let dados = json!({ "codigo": codigo, "nome": nome });
        registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "contas", &codigo, &dados).await?;
        criadas.push(format!("{codigo} {nome}"));
        mapa.insert(nome.to_lowercase(), codigo);
    }

    let mut contatos = 0;
    for f in &backup.fornecedores {
        let existe: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM contatos WHERE entidade_id = ? AND ativo = 1 AND lower(trim(nome)) = lower(?)",
        )
        .bind(entidade)
        .bind(&f.nome)
        .fetch_optional(&mut *tx)
        .await?;
        if existe.is_some() {
            continue;
        }
        let id = sqlx::query("INSERT INTO contatos (entidade_id, nome, documento, chave_pix) VALUES (?, ?, ?, ?)")
            .bind(entidade)
            .bind(&f.nome)
            .bind(&f.documento)
            .bind(&f.chave_pix)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        let dados = json!({ "id": id, "nome": f.nome, "documento": f.documento, "chave_pix": f.chave_pix });
        registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "contatos", id, &dados).await?;
        contatos += 1;
    }

    let (mut novas, mut baixas, mut puladas) = (0, 0, 0);
    for c in &backup.contas {
        let ja: Option<i64> = sqlx::query_scalar("SELECT 1 FROM migracao_origem WHERE entidade_id = ? AND origem_id = ?")
            .bind(entidade)
            .bind(&c.id)
            .fetch_optional(&mut *tx)
            .await?;
        if ja.is_some() {
            puladas += 1;
            continue;
        }
        let novo = NovoTitulo {
            tipo: Tipo::Pagar,
            descricao: c.descricao.clone(),
            contato_id: None,
            conta_resultado: mapa[&c.categoria.to_lowercase()].clone(),
            conta_titulo: None,
            centro_custo_id: geral,
            competencia: competencia(c).to_string(),
            vencimento: c.vencimento.to_string(),
            valor: c.bruto,
            desconto_comercial: c.desconto,
            parcelas: None,
            recorrente_meses: None,
        };
        let criado = criar_titulos(&mut tx, entidade, usuario.id, &novo).await.map_err(da_conta(c))?;
        let titulo = criado["titulos"][0]["id"].as_i64().ok_or(ErroApi::Interno)?;
        for (data, principal, encargos) in baixas_da_conta(c) {
            let baixa = NovaBaixa {
                data: data.to_string(),
                conta_pagamento: pagamento.to_string(),
                principal: Some(principal),
                encargos: Some(encargos),
                desconto: Some(0),
            };
            gravar_baixa(&mut tx, entidade, usuario.id, titulo, &baixa).await.map_err(da_conta(c))?;
            baixas += 1;
        }
        sqlx::query("INSERT INTO migracao_origem (entidade_id, origem_id, titulo_id) VALUES (?, ?, ?)")
            .bind(entidade)
            .bind(&c.id)
            .bind(titulo)
            .execute(&mut *tx)
            .await?;
        novas += 1;
    }
    let resposta = json!({ "contas": novas, "baixas": baixas, "puladas": puladas, "contatos": contatos,
                           "categorias_criadas": criadas });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "importar", "migracao_origem", entidade, &resposta).await?;
    tx.commit().await?;
    Ok(Json(resposta))
}

#[cfg(test)]
mod testes {
    use super::*;
    use time::macros::date;

    fn conta(bruto: i64, desconto: i64, pagamentos: Vec<(Date, i64)>) -> ContaAntiga {
        ContaAntiga {
            id: "a".into(),
            descricao: "Luz".into(),
            categoria: "Moradia".into(),
            vencimento: date!(2026 - 01 - 20),
            bruto,
            desconto,
            pagamentos,
        }
    }

    #[test]
    fn backup_sem_bills_e_recusado() {
        assert!(ler_backup(&json!({})).is_err());
        let erro = ler_backup(&json!({ "bills": [{ "id": "x", "desc": "Luz", "bruto": 10 }] })).err().unwrap();
        assert!(erro.contains("conta 1 (\"Luz\")"), "{erro}");
    }

    #[test]
    fn backup_le_contas_obs_e_fornecedores() {
        let b = ler_backup(&json!({
            "bills": [{ "id": 7, "desc": "Luz", "bruto": 0.1 + 0.2, "desconto": 0, "total": 0.3, "paid": 0,
                        "venc": "2026-01-20", "cat": "", "obs": "conta da casa",
                        "pays": [{ "v": 0.2, "d": "2026-01-25" }, { "v": 0.1, "d": "2026-01-18" }] }],
            "categorias": ["Cartão", ""],
            "fornecedores": [{ "nome": "Maria", "chaveTipo": "CPF", "chave": "123" },
                             { "nome": "Loja", "chaveTipo": "Email", "chave": "a@b.c" }],
        }))
        .unwrap();
        let c = &b.contas[0];
        assert_eq!((c.id.as_str(), c.descricao.as_str(), c.categoria.as_str(), c.bruto), ("7", "Luz — conta da casa", "Outros", 30));
        assert_eq!(c.pagamentos, vec![(date!(2026 - 01 - 18), 10), (date!(2026 - 01 - 25), 20)]);
        assert_eq!(b.categorias, vec!["Cartão"]);
        assert_eq!(b.fornecedores[0].documento.as_deref(), Some("123"));
        assert_eq!(b.fornecedores[1].documento, None);
    }

    #[test]
    fn pagamento_sem_data_usa_vencimento() {
        let b = ler_backup(&json!({ "bills": [{ "id": "x", "desc": "Luz", "bruto": 100, "paid": 50, "venc": "2026-01-20" }] }));
        assert_eq!(b.unwrap().contas[0].pagamentos, vec![(date!(2026 - 01 - 20), 5_000)]);
    }

    #[test]
    fn baixas_da_conta_separa_juros() {
        let c = conta(10_000, 0, vec![(date!(2026 - 01 - 20), 6_000), (date!(2026 - 02 - 01), 4_500)]);
        assert_eq!(baixas_da_conta(&c), vec![(date!(2026 - 01 - 20), 6_000, 0), (date!(2026 - 02 - 01), 4_000, 500)]);
    }

    #[test]
    fn pagamento_so_de_juros_soma_na_anterior() {
        let c = conta(10_000, 1_000, vec![(date!(2026 - 01 - 20), 9_000), (date!(2026 - 01 - 22), 300)]);
        assert_eq!(baixas_da_conta(&c), vec![(date!(2026 - 01 - 20), 9_000, 300)]);
    }

    #[test]
    fn competencia_e_o_menor_entre_venc_e_pagamento() {
        assert_eq!(competencia(&conta(100, 0, vec![(date!(2026 - 01 - 15), 100)])), date!(2026 - 01 - 15));
        assert_eq!(competencia(&conta(100, 0, vec![(date!(2026 - 01 - 25), 100)])), date!(2026 - 01 - 20));
        assert_eq!(competencia(&conta(100, 0, vec![])), date!(2026 - 01 - 20));
    }
}
