//! Cadastros completos (listar, criar, editar, inativar) e edição do título.
//! Nada é apagado: "excluir" é inativar, como na API.

use super::*;

pub fn ligar(e: &Estado) {
    e.on_abrir_cadastros(|tipo| {
        daqui();
        ui(|e| {
            e.set_cad_tipo(tipo);
            e.set_cad_inativos(false);
        });
        carregar();
    });
    e.on_recarregar_cadastros(carregar);
    e.on_editar_cadastro(|item| {
        daqui();
        editar(item);
    });
    e.on_novo_cadastro(|grupo| {
        daqui();
        novo(grupo.into());
    });
    e.on_salvar_cadastro(salvar);
    e.on_alternar_ativo(alternar_ativo);
    e.on_editar_titulo(|| {
        daqui();
        editar_titulo();
    });
    e.on_salvar_titulo(salvar_titulo);
}

fn tipo() -> String {
    ui(|e| e.get_cad_tipo().to_string())
}

pub fn carregar() {
    let (tipo, inativos) = ui(|e| (e.get_cad_tipo().to_string(), e.get_cad_inativos()));
    api::get(&ent(&format!("/{tipo}?inativos={inativos}")), move |v| {
        let itens: Vec<ItemCadastro> = if tipo == "contas" {
            lista(&v).iter().filter(|c| eh_categoria(&s(&c["codigo"]))).map(categoria).collect()
        } else {
            lista(&v).iter().map(|c| item(&tipo, c)).collect()
        };
        local(|l| l.cadastros = v);
        ui(|e| e.set_cad_itens(modelo(itens)));
        ir("cadastros");
    });
}

/// Receitas e despesas; ativo, passivo e patrimônio ficam fora (bancos se cadastram em Contas bancárias).
fn eh_categoria(codigo: &str) -> bool {
    codigo.starts_with('4') || codigo.starts_with('5')
}

fn categoria(c: &Value) -> ItemCadastro {
    let codigo = s(&c["codigo"]);
    let nivel = codigo.matches('.').count() as i32;
    ItemCadastro {
        chave: codigo.as_str().into(),
        nome: s(&c["nome"]).into(),
        detalhe: codigo.as_str().into(),
        ativo: c["ativo"] == true,
        nivel,
        editavel: nivel >= 1, // "Receitas" e "Despesas" são fixos
        grupo: nivel == 1,
    }
}

fn item(tipo: &str, c: &Value) -> ItemCadastro {
    let campos: &[&str] = match tipo {
        "contatos" => &["documento", "telefone", "email", "chave_pix"],
        "contas-bancarias" => &["banco", "agencia", "numero"],
        _ => &[],
    };
    let detalhe: Vec<String> = campos.iter().map(|k| s(&c[*k])).filter(|t| !t.trim().is_empty()).collect();
    ItemCadastro {
        chave: n(&c["id"]).to_string().into(),
        nome: s(&c["nome"]).into(),
        detalhe: detalhe.join(" · ").into(),
        ativo: c["ativo"] == true,
        nivel: 0,
        editavel: true,
        grupo: false,
    }
}

fn editar(item: ItemCadastro) {
    let chave = item.chave.to_string();
    let c = local(|l| {
        l.cad_chave = chave.clone();
        let campo = if tipo() == "contas" { "codigo" } else { "id" };
        lista(&l.cadastros)
            .iter()
            .find(|c| c[campo].to_string().trim_matches('"') == chave)
            .cloned()
            .unwrap_or_default()
    });
    ui(|e| {
        e.set_cad_novo(false);
        e.set_cad_onde("".into());
        e.set_cad_ativo(item.ativo);
        e.set_cad_saldo_abertura(!c["saldo_abertura_lancamento_id"].is_null());
        e.set_cad_campos(Campos {
            nome: s(&c["nome"]).into(),
            documento: s(&c["documento"]).into(),
            email: s(&c["email"]).into(),
            telefone: s(&c["telefone"]).into(),
            pix: s(&c["chave_pix"]).into(),
        });
    });
    ir("cadastro");
}

/// `grupo`: código do grupo onde nasce a categoria nova; vazio nos outros cadastros.
fn novo(grupo: String) {
    let onde = local(|l| {
        let nome = lista(&l.cadastros).iter().find(|c| c["codigo"] == grupo.as_str()).map(|c| s(&c["nome"]));
        l.cad_pai = grupo;
        nome.map(|n| format!("Nova categoria em \"{n}\"")).unwrap_or_default()
    });
    ui(|e| {
        e.set_cad_novo(true);
        e.set_cad_onde(onde.into());
        e.set_cad_ativo(true);
        e.set_cad_campos(Campos::default());
    });
    ir("cadastro");
}

fn salvar(c: Campos) {
    let (tipo, novo) = (tipo(), ui(|e| e.get_cad_novo()));
    let nome = c.nome.trim().to_string();
    let contato = tipo == "contatos";
    // na criação campo vazio vai como nulo; na edição vai vazio, para dar para apagar o que havia
    let extra = |t: &SharedString| if novo && t.trim().is_empty() { Value::Null } else { json!(t.trim()) };
    let mut corpo = json!({ "nome": nome });
    if contato {
        corpo["documento"] = extra(&c.documento);
        corpo["email"] = extra(&c.email);
        corpo["telefone"] = extra(&c.telefone);
        corpo["chave_pix"] = extra(&c.pix);
    }
    if !novo {
        let chave = local(|l| l.cad_chave.clone());
        return api::patch(&ent(&format!("/{tipo}/{chave}")), corpo, |_| salvou());
    }
    if tipo != "contas" {
        return api::post(&ent(&format!("/{tipo}")), corpo, |_| salvou());
    }
    // o código vem de todas as contas, inclusive as inativas, para não repetir um que já existe
    api::get(&ent("/contas?inativos=true"), move |todas| {
        let pai = local(|l| l.cad_pai.clone());
        corpo["codigo"] = json!(contabil::plano::proximo_codigo(&pai, lista(&todas).iter().filter_map(|c| c["codigo"].as_str())));
        api::post(&ent("/contas"), corpo, |_| salvou());
    });
}

fn alternar_ativo() {
    let (tipo, ativo) = (tipo(), ui(|e| e.get_cad_ativo()));
    let chave = local(|l| l.cad_chave.clone());
    api::patch(&ent(&format!("/{tipo}/{chave}")), json!({ "ativo": !ativo }), |_| salvou());
}

/// Os seletores dos formulários também mudam; a lista é recarregada ao voltar.
fn salvou() {
    recarregar_locais();
    voltar();
}

// ---------- editar título ----------

fn editar_titulo() {
    let (descricao, vencimento, valor, pago) = local(|l| {
        let t = &l.titulo;
        (
            s(&t["descricao"]),
            formato::data_para_tela(&s(&t["vencimento"])),
            formato::campo(n(&t["valor"])),
            lista(&t["baixas"]).iter().any(|b| b["estornada"] != true),
        )
    });
    ui(|e| {
        e.set_editar_descricao(descricao.into());
        e.set_editar_vencimento(vencimento.into());
        e.set_editar_valor(valor.into());
        e.set_editar_valor_travado(pago);
    });
    ir("editar-titulo");
}

fn salvar_titulo() {
    let (descricao, vencimento, valor) = ui(|e| (e.get_editar_descricao(), e.get_editar_vencimento(), e.get_editar_valor()));
    let Some(vencimento) = data_ou_erro(&vencimento) else { return };
    let Some(valor) = Centavos::de_texto(&valor).filter(|v| v.0 > 0) else {
        return mostrar_erro("Valor inválido. Escreva, por exemplo, 150,00.");
    };
    let (id, antes) = local(|l| (n(&l.titulo["id"]), n(&l.titulo["valor"])));
    let mut corpo = json!({ "descricao": descricao.trim(), "vencimento": vencimento });
    let mudou_valor = valor.0 != antes;
    if mudou_valor {
        corpo["valor"] = json!(valor.0);
    }
    api::patch(&ent(&format!("/titulos/{id}")), corpo, move |_| {
        if !mudou_valor {
            return voltar();
        }
        // mostra o lançamento de ajuste que a mudança de valor gerou
        api::get(&ent(&format!("/titulos/{id}")), |t| {
            let ajuste = lista(&t["lancamentos"]).iter().rev().find(|l| l["motivo"] == "ajuste").map(|l| n(&l["id"]));
            local(|l| l.titulo = t);
            match ajuste {
                Some(lancamento) => ver_lancamento(lancamento),
                None => voltar(),
            }
        });
    });
}
