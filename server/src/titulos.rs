//! Contas a pagar e a receber (títulos) e suas baixas. Cada ação gera os
//! lançamentos pelo crate `contabil`; saldo e situação são sempre calculados.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use contabil::eventos::{
    Baixa, Reconhecimento, baixar_pagamento, baixar_recebimento, reconhecer_despesa, reconhecer_receita,
};
use contabil::parcelas::{dividir, somar_meses};
use contabil::{Centavos, ErroContabil, Lancamento, Plano, Taxas, encargos::sugerir};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{SqliteConnection, SqlitePool};
use time::Date;

use crate::auditoria::registrar;
use crate::auth::Usuario;
use crate::entidades::exigir_membro;
use crate::erro::{ErroApi, Resultado, data, hoje, obrigatorio};
use crate::lancamentos::{carregar_lancamento, carregar_plano, gravar_lancamento};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Pagar,
    Receber,
}

impl Tipo {
    pub fn como_texto(self) -> &'static str {
        match self {
            Tipo::Pagar => "pagar",
            Tipo::Receber => "receber",
        }
    }

    fn de_texto(texto: &str) -> Tipo {
        if texto == "pagar" { Tipo::Pagar } else { Tipo::Receber }
    }

    fn reconhecer(self, plano: &Plano, r: &Reconhecimento) -> Result<Lancamento, ErroContabil> {
        match self {
            Tipo::Pagar => reconhecer_despesa(plano, r),
            Tipo::Receber => reconhecer_receita(plano, r),
        }
    }

    fn baixar(self, plano: &Plano, b: &Baixa) -> Result<Lancamento, ErroContabil> {
        match self {
            Tipo::Pagar => baixar_pagamento(plano, b),
            Tipo::Receber => baixar_recebimento(plano, b),
        }
    }
}

/// Título como está no banco, com saldo calculado.
#[derive(sqlx::FromRow)]
pub struct Titulo {
    pub id: i64,
    pub tipo: String,
    pub descricao: String,
    pub contato: Option<String>,
    pub conta_resultado: String,
    pub conta_titulo: String,
    pub centro_custo: String,
    pub competencia: String,
    pub vencimento: String,
    pub valor: i64,
    pub saldo: i64,
    pub baixas_ativas: i64,
    pub cancelado: bool,
    pub parcela: i64,
    pub total_parcelas: i64,
}

/// Saldo = valor − baixas não estornadas. Mesmo SELECT para lista, detalhe e aging.
macro_rules! select_titulos {
    ($resto:literal) => {
        concat!(
            "SELECT t.id, t.tipo, t.descricao, ct.nome AS contato, t.conta_resultado, t.conta_titulo,
                cc.nome AS centro_custo, t.competencia, t.vencimento, t.valor,
                t.valor - COALESCE((SELECT SUM(b.principal) FROM baixas b
                    WHERE b.titulo_id = t.id AND b.estorno_lancamento_id IS NULL), 0) AS saldo,
                (SELECT COUNT(*) FROM baixas b
                    WHERE b.titulo_id = t.id AND b.estorno_lancamento_id IS NULL) AS baixas_ativas,
                t.cancelado, t.parcela, t.total_parcelas
             FROM titulos t JOIN centros_custo cc ON cc.id = t.centro_custo_id
             LEFT JOIN contatos ct ON ct.id = t.contato_id ",
            $resto
        )
    };
}

impl Titulo {
    pub fn tipo(&self) -> Tipo {
        Tipo::de_texto(&self.tipo)
    }

    /// cancelado > pago > parcial > vencido > aberto. Datas AAAA-MM-DD comparam como texto.
    pub fn situacao(&self, hoje: Date) -> &'static str {
        if self.cancelado {
            "cancelado"
        } else if self.saldo <= 0 {
            "pago"
        } else if self.baixas_ativas > 0 {
            "parcial"
        } else if self.vencimento < hoje.to_string() {
            "vencido"
        } else {
            "aberto"
        }
    }

    fn json(&self, hoje: Date) -> Value {
        json!({
            "id": self.id, "tipo": self.tipo, "descricao": self.descricao, "contato": self.contato,
            "conta_resultado": self.conta_resultado, "conta_titulo": self.conta_titulo,
            "centro_custo": self.centro_custo, "competencia": self.competencia,
            "vencimento": self.vencimento, "valor": self.valor, "saldo": self.saldo,
            "situacao": self.situacao(hoje), "parcela": self.parcela, "total_parcelas": self.total_parcelas,
        })
    }
}

async fn buscar_titulo(conn: &mut SqliteConnection, entidade: i64, id: i64) -> Resultado<Titulo> {
    sqlx::query_as(select_titulos!("WHERE t.entidade_id = ? AND t.id = ?"))
        .bind(entidade)
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or(ErroApi::NaoEncontrado)
}

/// Títulos não cancelados com saldo, para o aging.
pub async fn titulos_em_aberto(conn: &mut SqliteConnection, entidade: i64, tipo: Tipo) -> Resultado<Vec<Titulo>> {
    let todos: Vec<Titulo> =
        sqlx::query_as(select_titulos!("WHERE t.entidade_id = ? AND t.tipo = ? AND t.cancelado = 0 ORDER BY t.vencimento, t.id"))
            .bind(entidade)
            .bind(tipo.como_texto())
            .fetch_all(conn)
            .await?;
    Ok(todos.into_iter().filter(|t| t.saldo > 0).collect())
}

async fn relacionar(conn: &mut SqliteConnection, titulo: i64, lancamento: i64, motivo: &str) -> Resultado<()> {
    sqlx::query("INSERT OR IGNORE INTO titulos_lancamentos (titulo_id, lancamento_id, motivo) VALUES (?, ?, ?)")
        .bind(titulo)
        .bind(lancamento)
        .bind(motivo)
        .execute(conn)
        .await?;
    Ok(())
}

fn reconhecimento<'a>(t: &'a Titulo, data: Date, descricao: &'a str, valor: Centavos) -> Reconhecimento<'a> {
    Reconhecimento {
        data,
        descricao,
        conta_resultado: &t.conta_resultado,
        conta_titulo: &t.conta_titulo,
        valor_bruto: valor,
        desconto_comercial: Centavos::ZERO,
        centro_custo: &t.centro_custo,
    }
}

// ---------- criar e consultar ----------

#[derive(Deserialize)]
pub struct NovoTitulo {
    pub(crate) tipo: Tipo,
    pub(crate) descricao: String,
    pub(crate) contato_id: Option<i64>,
    pub(crate) conta_resultado: String,
    pub(crate) conta_titulo: Option<String>,
    pub(crate) centro_custo_id: i64,
    pub(crate) competencia: String,
    pub(crate) vencimento: String,
    pub(crate) valor: i64,
    #[serde(default)]
    pub(crate) desconto_comercial: i64,
    pub(crate) parcelas: Option<u32>,
    pub(crate) recorrente_meses: Option<u32>,
}

/// Avulso, parcelado (1 reconhecimento pelo total, N títulos) ou recorrente (N meses, cada um na sua competência).
pub async fn criar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(n): Json<NovoTitulo>,
) -> Resultado<(StatusCode, Json<Value>)> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let criados = criar_titulos(&mut tx, entidade, usuario.id, &n).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(criados)))
}

/// Cria dentro de uma transação já aberta (a migração do app antigo cria vários de uma vez).
pub(crate) async fn criar_titulos(
    tx: &mut SqliteConnection,
    entidade: i64,
    usuario: i64,
    n: &NovoTitulo,
) -> Resultado<Value> {
    let descricao = obrigatorio("descrição", &n.descricao)?;
    let competencia = data("competência", &n.competencia)?;
    let vencimento = data("vencimento", &n.vencimento)?;
    let (grupo, nome_grupo, conta_padrao) = match n.tipo {
        Tipo::Pagar => ("5.", "despesa (5.x)", "2.1.1"),
        Tipo::Receber => ("4.", "receita (4.x)", "1.1.3"),
    };
    let conta_resultado = n.conta_resultado.trim();
    if !conta_resultado.starts_with(grupo) {
        return Err(ErroApi::Invalido(format!("use uma conta de {nome_grupo}; {conta_resultado} não é")));
    }
    let conta_titulo = n.conta_titulo.as_deref().map(str::trim).unwrap_or(conta_padrao);
    let raiz_titulo = if n.tipo == Tipo::Pagar { "2" } else { "1.1.3" };
    if conta_titulo != raiz_titulo && !conta_titulo.starts_with(&format!("{raiz_titulo}.")) {
        return Err(ErroApi::Invalido(format!(
            "a conta do título deve ficar sob {raiz_titulo}; {conta_titulo} não fica"
        )));
    }
    let (ocorrencias, recorrente) = match (n.parcelas, n.recorrente_meses) {
        (Some(_), Some(_)) => return Err(ErroApi::Invalido("escolha parcelas ou recorrência, não os dois".into())),
        (None, Some(m)) if (1..=60).contains(&m) => (m, true),
        (None, Some(_)) => return Err(ErroApi::Invalido("a recorrência vai de 1 a 60 meses".into())),
        (p, None) if (1..=120).contains(&p.unwrap_or(1)) => (p.unwrap_or(1), false),
        (_, None) => return Err(ErroApi::Invalido("o parcelamento vai de 1 a 120 parcelas".into())),
    };

    if let Some(contato) = n.contato_id {
        let existe: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM contatos WHERE entidade_id = ? AND id = ? AND ativo = 1")
                .bind(entidade)
                .bind(contato)
                .fetch_optional(&mut *tx)
                .await?;
        existe.ok_or_else(|| ErroApi::Invalido("escolha um contato ativo desta entidade".into()))?;
    }
    let centro: String =
        sqlx::query_scalar("SELECT nome FROM centros_custo WHERE entidade_id = ? AND id = ? AND ativo = 1")
            .bind(entidade)
            .bind(n.centro_custo_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| ErroApi::Invalido("escolha um centro de custo ativo desta entidade".into()))?;
    let plano = carregar_plano(&mut *tx, entidade).await?;
    let reconhecer = |data: Date, descricao: &str| {
        n.tipo.reconhecer(&plano, &Reconhecimento {
            data,
            descricao,
            conta_resultado,
            conta_titulo,
            valor_bruto: Centavos(n.valor),
            desconto_comercial: Centavos(n.desconto_comercial),
            centro_custo: &centro,
        })
    };

    // (competência, vencimento, valor do título, lançamento de reconhecimento)
    let mut ocorrencias_criadas: Vec<(Date, Date, Centavos, i64)> = Vec::new();
    let mut lancamentos = Vec::new();
    if recorrente {
        for i in 0..ocorrencias {
            let comp = somar_meses(competencia, i);
            let l = reconhecer(comp, &format!("{descricao} ({}/{ocorrencias})", i + 1))?;
            let lid = gravar_lancamento(&mut *tx, entidade, usuario, &l).await?;
            lancamentos.push(lid);
            ocorrencias_criadas.push((comp, somar_meses(vencimento, i), l.total(), lid));
        }
    } else {
        let texto = if ocorrencias > 1 { format!("{descricao} ({ocorrencias}x)") } else { descricao.clone() };
        let l = reconhecer(competencia, &texto)?;
        let lid = gravar_lancamento(&mut *tx, entidade, usuario, &l).await?;
        lancamentos.push(lid);
        for (i, valor) in dividir(l.total(), ocorrencias)?.into_iter().enumerate() {
            ocorrencias_criadas.push((competencia, somar_meses(vencimento, i as u32), valor, lid));
        }
    }

    let mut titulos = Vec::new();
    let mut primeiro: Option<i64> = None;
    for (i, (comp, venc, valor, lid)) in ocorrencias_criadas.into_iter().enumerate() {
        let parcela = i as i64 + 1;
        let id = sqlx::query(
            "INSERT INTO titulos (entidade_id, tipo, contato_id, descricao, conta_resultado, conta_titulo,
               centro_custo_id, competencia, vencimento, valor, grupo, parcela, total_parcelas)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(entidade)
        .bind(n.tipo.como_texto())
        .bind(n.contato_id)
        .bind(&descricao)
        .bind(conta_resultado)
        .bind(conta_titulo)
        .bind(n.centro_custo_id)
        .bind(comp.to_string())
        .bind(venc.to_string())
        .bind(valor.0)
        .bind(primeiro)
        .bind(parcela)
        .bind(i64::from(ocorrencias))
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
        if ocorrencias > 1 && primeiro.is_none() {
            primeiro = Some(id);
            sqlx::query("UPDATE titulos SET grupo = id WHERE id = ?").bind(id).execute(&mut *tx).await?;
        }
        relacionar(&mut *tx, id, lid, "reconhecimento").await?;
        let item = json!({ "id": id, "parcela": parcela, "competencia": comp.to_string(),
                           "vencimento": venc.to_string(), "valor": valor.0 });
        registrar(&mut *tx, Some(entidade), Some(usuario), "criar", "titulos", id, &item).await?;
        titulos.push(item);
    }
    Ok(json!({ "titulos": titulos, "lancamentos": lancamentos }))
}

#[derive(Deserialize)]
pub struct FiltroTitulos {
    tipo: Option<Tipo>,
    /// "abertos" (padrão: aberto, vencido e parcial), "todos" ou uma situação.
    situacao: Option<String>,
    de: Option<String>,
    ate: Option<String>,
}

/// Filtra por vencimento. shortcut: LIMIT 500 antes do filtro de situação; paginar quando alguém passar disso.
pub async fn listar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<FiltroTitulos>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let de = f.de.as_deref().map(|d| data("de", d)).transpose()?.map(|d| d.to_string());
    let ate = f.ate.as_deref().map(|d| data("até", d)).transpose()?.map(|d| d.to_string());
    let tipo = f.tipo.map(Tipo::como_texto);
    let linhas: Vec<Titulo> = sqlx::query_as(select_titulos!(
        "WHERE t.entidade_id = ? AND (? IS NULL OR t.tipo = ?)
           AND (? IS NULL OR t.vencimento >= ?) AND (? IS NULL OR t.vencimento <= ?)
         ORDER BY t.vencimento, t.id LIMIT 500"
    ))
    .bind(entidade)
    .bind(tipo)
    .bind(tipo)
    .bind(&de)
    .bind(&de)
    .bind(&ate)
    .bind(&ate)
    .fetch_all(&db)
    .await?;
    let hoje = hoje();
    let filtro = f.situacao.as_deref().unwrap_or("abertos");
    let itens = linhas
        .iter()
        .filter(|t| match (filtro, t.situacao(hoje)) {
            ("todos", _) => true,
            ("abertos", s) => matches!(s, "aberto" | "vencido" | "parcial"),
            (f, s) => f == s,
        })
        .map(|t| t.json(hoje))
        .collect();
    Ok(Json(Value::Array(itens)))
}

type LinhaBaixa = (i64, String, String, i64, i64, i64, i64, Option<i64>);

/// Título, suas baixas e tudo o que ele gerou na contabilidade.
pub async fn detalhar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let mut conn = db.acquire().await?;
    let t = buscar_titulo(&mut conn, entidade, id).await?;
    let baixas: Vec<LinhaBaixa> = sqlx::query_as(
        "SELECT id, data, conta_pagamento, principal, encargos, desconto, lancamento_id, estorno_lancamento_id
         FROM baixas WHERE titulo_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let lancamentos: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT l.id, l.data, l.historico, tl.motivo FROM titulos_lancamentos tl
         JOIN lancamentos l ON l.id = tl.lancamento_id WHERE tl.titulo_id = ? ORDER BY l.id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let mut v = t.json(hoje());
    v["baixas"] = baixas
        .into_iter()
        .map(|(id, data, conta, principal, encargos, desconto, lancamento, estorno)| {
            json!({ "id": id, "data": data, "conta_pagamento": conta, "principal": principal,
                    "encargos": encargos, "desconto": desconto, "lancamento_id": lancamento,
                    "estornada": estorno.is_some(), "estorno_lancamento_id": estorno })
        })
        .collect();
    v["lancamentos"] = lancamentos
        .into_iter()
        .map(|(id, data, historico, motivo)| json!({ "id": id, "data": data, "historico": historico, "motivo": motivo }))
        .collect();
    Ok(Json(v))
}

// ---------- ajustar e cancelar ----------

#[derive(Deserialize, Serialize)]
pub struct Ajuste {
    valor: Option<i64>,
    vencimento: Option<String>,
    descricao: Option<String>,
}

/// Valor novo gera lançamento complementar pela diferença; vencimento e descrição não mexem na contabilidade.
pub async fn ajustar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
    Json(a): Json<Ajuste>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let vencimento = a.vencimento.as_deref().map(|d| data("vencimento", d)).transpose()?.map(|d| d.to_string());
    let descricao = a.descricao.as_deref().map(|d| obrigatorio("descrição", d)).transpose()?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let t = buscar_titulo(&mut tx, entidade, id).await?;
    if t.cancelado {
        return Err(ErroApi::Invalido("título cancelado não pode ser alterado".into()));
    }
    if let Some(novo) = a.valor.filter(|v| *v != t.valor) {
        if t.baixas_ativas > 0 {
            return Err(ErroApi::Invalido("este título já tem baixa; estorne a baixa antes de mudar o valor".into()));
        }
        if novo <= 0 {
            return Err(ErroApi::Invalido("o valor deve ser maior que zero".into()));
        }
        let plano = carregar_plano(&mut tx, entidade).await?;
        let competencia = data("competência", &t.competencia)?;
        let texto = format!("{} (ajuste de valor)", t.descricao);
        let diferenca = novo - t.valor;
        let mut l = t.tipo().reconhecer(&plano, &reconhecimento(&t, competencia, &texto, Centavos(diferenca.abs())))?;
        if diferenca < 0 {
            l = l.estorno(&plano, competencia)?;
        }
        let lid = gravar_lancamento(&mut tx, entidade, usuario.id, &l).await?;
        relacionar(&mut tx, id, lid, "ajuste").await?;
    }
    sqlx::query(
        "UPDATE titulos SET valor = COALESCE(?, valor), vencimento = COALESCE(?, vencimento),
         descricao = COALESCE(?, descricao) WHERE id = ?",
    )
    .bind(a.valor)
    .bind(vencimento)
    .bind(descricao)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    registrar(&mut tx, Some(entidade), Some(usuario.id), "alterar", "titulos", id, &json!(a)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ComData {
    data: String,
}

/// Lançamento inverso do reconhecimento pelo valor do título. Em parcelado, só esta parcela.
pub async fn cancelar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
    Json(c): Json<ComData>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let dia = data("data", &c.data)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let t = buscar_titulo(&mut tx, entidade, id).await?;
    if t.cancelado {
        return Err(ErroApi::Invalido("este título já está cancelado".into()));
    }
    if t.baixas_ativas > 0 {
        return Err(ErroApi::Invalido("este título tem baixa; estorne a baixa antes de cancelar".into()));
    }
    let plano = carregar_plano(&mut tx, entidade).await?;
    let l = t.tipo().reconhecer(&plano, &reconhecimento(&t, dia, &t.descricao, Centavos(t.valor)))?.estorno(&plano, dia)?;
    let lid = gravar_lancamento(&mut tx, entidade, usuario.id, &l).await?;
    relacionar(&mut tx, id, lid, "cancelamento").await?;
    sqlx::query("UPDATE titulos SET cancelado = 1 WHERE id = ?").bind(id).execute(&mut *tx).await?;
    let dados = json!({ "data": c.data, "lancamento_id": lid });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "cancelar", "titulos", id, &dados).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- baixas ----------

/// O que a tela mostra antes de confirmar a baixa.
pub async fn encargos(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
    Query(c): Query<ComData>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let dia = data("data", &c.data)?;
    let t = buscar_titulo(&mut *db.acquire().await?, entidade, id).await?;
    let vencimento = data("vencimento", &t.vencimento)?;
    let e = sugerir(Centavos(t.saldo), vencimento, dia, Taxas::default());
    Ok(Json(json!({
        "saldo": t.saldo, "multa": e.multa.0, "juros": e.juros.0, "total": e.total().0,
        "dias_atraso": (dia - vencimento).whole_days().max(0),
    })))
}

#[derive(Deserialize)]
pub struct NovaBaixa {
    pub(crate) data: String,
    pub(crate) conta_pagamento: String,
    pub(crate) principal: Option<i64>,
    pub(crate) encargos: Option<i64>,
    pub(crate) desconto: Option<i64>,
}

/// Total ou parcial. Sem `encargos`, usa a sugestão de juros e multa do dia sobre o valor pago.
pub async fn baixar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
    Json(b): Json<NovaBaixa>,
) -> Resultado<(StatusCode, Json<Value>)> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let resposta = gravar_baixa(&mut tx, entidade, usuario.id, id, &b).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(resposta)))
}

/// Baixa dentro de uma transação já aberta (conciliação e migração reusam).
pub(crate) async fn gravar_baixa(
    tx: &mut SqliteConnection,
    entidade: i64,
    usuario: i64,
    id: i64,
    b: &NovaBaixa,
) -> Resultado<Value> {
    let dia = data("data", &b.data)?;
    let conta = b.conta_pagamento.trim();
    if !["1.1.1", "1.1.2"].iter().any(|g| conta == *g || conta.starts_with(&format!("{g}."))) {
        return Err(ErroApi::Invalido(format!("pague ou receba por dinheiro (1.1.1) ou banco (1.1.2); {conta} não é")));
    }
    let t = buscar_titulo(&mut *tx, entidade, id).await?;
    if t.cancelado {
        return Err(ErroApi::Invalido("este título está cancelado".into()));
    }
    if t.saldo <= 0 {
        return Err(ErroApi::Invalido("este título já está pago".into()));
    }
    let principal = b.principal.unwrap_or(t.saldo);
    if principal <= 0 || principal > t.saldo {
        return Err(ErroApi::Invalido(format!(
            "o valor da baixa deve ser maior que zero e no máximo o saldo de {}",
            Centavos(t.saldo)
        )));
    }
    if dia < data("competência", &t.competencia)? {
        return Err(ErroApi::Invalido("a data da baixa não pode ser antes da competência".into()));
    }
    let vencimento = data("vencimento", &t.vencimento)?;
    let encargos = b.encargos.unwrap_or_else(|| sugerir(Centavos(principal), vencimento, dia, Taxas::default()).total().0);
    let desconto = b.desconto.unwrap_or(0);
    if encargos < 0 || desconto < 0 || desconto > principal {
        return Err(ErroApi::Invalido("juros e desconto não podem ser negativos, e o desconto não passa do valor".into()));
    }
    let plano = carregar_plano(&mut *tx, entidade).await?;
    let l = t.tipo().baixar(&plano, &Baixa {
        data: dia,
        descricao: &t.descricao,
        conta_titulo: &t.conta_titulo,
        conta_banco: conta,
        principal: Centavos(principal),
        encargos: Centavos(encargos),
        desconto_financeiro: Centavos(desconto),
        centro_custo: &t.centro_custo,
    })?;
    let lid = gravar_lancamento(&mut *tx, entidade, usuario, &l).await?;
    let baixa = sqlx::query(
        "INSERT INTO baixas (titulo_id, data, conta_pagamento, principal, encargos, desconto, lancamento_id)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(dia.to_string())
    .bind(conta)
    .bind(principal)
    .bind(encargos)
    .bind(desconto)
    .bind(lid)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    relacionar(&mut *tx, id, lid, "baixa").await?;
    let resposta = json!({ "id": baixa, "titulo_id": id, "lancamento_id": lid, "principal": principal,
                           "encargos": encargos, "desconto": desconto, "saldo_restante": t.saldo - principal });
    registrar(&mut *tx, Some(entidade), Some(usuario), "criar", "baixas", baixa, &resposta).await?;
    Ok(resposta)
}

/// Lançamento inverso da baixa; o título volta a ter saldo.
pub async fn estornar_baixa(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, baixa)): Path<(i64, i64)>,
    Json(c): Json<ComData>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let dia = data("data", &c.data)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let (lancamento, estorno, titulo): (i64, Option<i64>, i64) = sqlx::query_as(
        "SELECT b.lancamento_id, b.estorno_lancamento_id, b.titulo_id FROM baixas b
         JOIN titulos t ON t.id = b.titulo_id WHERE t.entidade_id = ? AND b.id = ?",
    )
    .bind(entidade)
    .bind(baixa)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ErroApi::NaoEncontrado)?;
    if estorno.is_some() {
        return Err(ErroApi::Invalido("esta baixa já foi estornada".into()));
    }
    let plano = carregar_plano(&mut tx, entidade).await?;
    let l = carregar_lancamento(&mut tx, &plano, entidade, lancamento).await?.estorno(&plano, dia)?;
    let lid = gravar_lancamento(&mut tx, entidade, usuario.id, &l).await?;
    sqlx::query("UPDATE baixas SET estorno_lancamento_id = ? WHERE id = ?")
        .bind(lid)
        .bind(baixa)
        .execute(&mut *tx)
        .await?;
    relacionar(&mut tx, titulo, lid, "estorno").await?;
    let t = buscar_titulo(&mut tx, entidade, titulo).await?;
    let resposta = json!({ "lancamento_id": lid, "titulo_id": titulo, "saldo": t.saldo });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "estornar", "baixas", baixa, &resposta).await?;
    tx.commit().await?;
    Ok(Json(resposta))
}
