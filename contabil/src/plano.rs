use serde::{Deserialize, Serialize};

use crate::ErroContabil;

/// Contas usadas automaticamente pelos eventos de baixa.
pub const DESCONTOS_OBTIDOS: &str = "4.2.1";
pub const JUROS_RECEBIDOS: &str = "4.2.2";
pub const JUROS_MULTAS_PAGOS: &str = "5.2.1";
pub const DESCONTOS_CONCEDIDOS: &str = "5.2.2";
/// Centro de custo que já vem cadastrado.
pub const CENTRO_CUSTO_PADRAO: &str = "Geral";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Natureza {
    Ativo,
    Passivo,
    PatrimonioLiquido,
    Receita,
    Despesa,
}

impl Natureza {
    /// O primeiro número do código diz o grupo: 1 Ativo ... 5 Despesa.
    pub fn do_codigo(codigo: &str) -> Option<Natureza> {
        match codigo.split('.').next()? {
            "1" => Some(Natureza::Ativo),
            "2" => Some(Natureza::Passivo),
            "3" => Some(Natureza::PatrimonioLiquido),
            "4" => Some(Natureza::Receita),
            "5" => Some(Natureza::Despesa),
            _ => None,
        }
    }

    /// Saldo normal a débito (aumenta com débito).
    pub fn devedora(self) -> bool {
        matches!(self, Natureza::Ativo | Natureza::Despesa)
    }

    /// Conta de resultado: entra na DRE e exige centro de custo.
    pub fn de_resultado(self) -> bool {
        matches!(self, Natureza::Receita | Natureza::Despesa)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conta {
    pub codigo: String,
    pub nome: String,
    pub natureza: Natureza,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoEntidade {
    PessoaFisica,
    Empresa,
}

#[derive(Debug, Clone, Default)]
pub struct Plano {
    contas: Vec<Conta>,
}

impl Plano {
    /// Plano enxuto pronto para uso, editável depois.
    pub fn modelo(tipo: TipoEntidade) -> Plano {
        let especificas: &[(&str, &str)] = match tipo {
            TipoEntidade::Empresa => &[
                ("1", "Ativo"),
                ("1.1", "Circulante"),
                ("1.1.1", "Caixa"),
                ("1.1.2", "Bancos"),
                ("1.1.3", "Clientes a receber"),
                ("2", "Passivo"),
                ("2.1", "Circulante"),
                ("2.1.1", "Fornecedores a pagar"),
                ("2.1.2", "Empréstimos e cartões"),
                ("3", "Patrimônio líquido"),
                ("3.1", "Capital"),
                ("3.2", "Resultados acumulados"),
                ("4", "Receitas"),
                ("4.1", "Vendas e serviços"),
                ("4.1.1", "Vendas e serviços"),
                ("5", "Despesas"),
                ("5.1", "Operacionais"),
                ("5.1.1", "Aluguel"),
                ("5.1.2", "Energia, água e internet"),
                ("5.1.3", "Outras despesas operacionais"),
            ],
            TipoEntidade::PessoaFisica => &[
                ("1", "Ativo"),
                ("1.1", "Disponível"),
                ("1.1.1", "Dinheiro"),
                ("1.1.2", "Contas bancárias"),
                ("1.1.3", "Valores a receber"),
                ("2", "Passivo"),
                ("2.1", "Dívidas"),
                ("2.1.1", "Contas a pagar"),
                ("2.1.2", "Cartão e empréstimos"),
                ("3", "Patrimônio"),
                ("3.1", "Patrimônio pessoal"),
                ("3.2", "Resultados acumulados"),
                ("4", "Receitas"),
                ("4.1", "Rendas"),
                ("4.1.1", "Salário e renda"),
                ("5", "Despesas"),
                ("5.1", "Despesas do dia a dia"),
                ("5.1.1", "Moradia"),
                ("5.1.2", "Contas da casa"),
                ("5.1.3", "Saúde"),
                ("5.1.4", "Educação"),
                ("5.1.5", "Transporte"),
                ("5.1.6", "Outros"),
            ],
        };
        let financeiras: &[(&str, &str)] = &[
            ("4.2", "Receitas financeiras"),
            (DESCONTOS_OBTIDOS, "Descontos obtidos"),
            (JUROS_RECEBIDOS, "Juros recebidos"),
            ("5.2", "Despesas financeiras"),
            (JUROS_MULTAS_PAGOS, "Juros e multas pagos"),
            (DESCONTOS_CONCEDIDOS, "Descontos concedidos"),
            ("5.2.3", "Tarifas bancárias"),
        ];
        let mut plano = Plano::default();
        for (codigo, nome) in especificas.iter().chain(financeiras) {
            // dados fixos, cobertos pelo teste modelos_tem_as_contas_dos_eventos
            plano.adicionar(codigo, nome).expect("modelo de plano de contas inválido");
        }
        plano
    }

    /// Inclui uma conta; a natureza vem do grupo e a conta-pai precisa existir.
    pub fn adicionar(&mut self, codigo: &str, nome: &str) -> Result<(), ErroContabil> {
        let codigo = codigo.trim();
        let nome = nome.trim();
        if codigo.is_empty()
            || codigo
                .split('.')
                .any(|s| s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(ErroContabil::CodigoInvalido(format!(
                "\"{codigo}\" deve ter só números separados por ponto"
            )));
        }
        if nome.is_empty() {
            return Err(ErroContabil::CodigoInvalido(format!("a conta {codigo} precisa de um nome")));
        }
        if self.conta(codigo).is_some() {
            return Err(ErroContabil::CodigoInvalido(format!("a conta {codigo} já existe")));
        }
        let natureza = Natureza::do_codigo(codigo).ok_or_else(|| {
            ErroContabil::CodigoInvalido(format!("{codigo} deve começar com um grupo de 1 a 5"))
        })?;
        if let Some((pai, _)) = codigo.rsplit_once('.')
            && self.conta(pai).is_none()
        {
            return Err(ErroContabil::CodigoInvalido(format!("a conta-pai {pai} não existe")));
        }
        self.contas.push(Conta { codigo: codigo.to_string(), nome: nome.to_string(), natureza });
        Ok(())
    }

    pub fn conta(&self, codigo: &str) -> Option<&Conta> {
        self.contas.iter().find(|c| c.codigo == codigo)
    }

    /// Analítica = sem subcontas; só ela recebe lançamentos.
    pub fn analitica(&self, codigo: &str) -> bool {
        let prefixo = format!("{codigo}.");
        !self.contas.iter().any(|c| c.codigo.starts_with(&prefixo))
    }

    pub fn contas(&self) -> &[Conta] {
        &self.contas
    }
}

/// Código da próxima subconta de `pai`: maior filho direto + 1, comparando números ("5.1.10" vem depois de "5.1.9").
pub fn proximo_codigo<'a>(pai: &str, codigos: impl IntoIterator<Item = &'a str>) -> String {
    let prefixo = format!("{pai}.");
    let maior = codigos
        .into_iter()
        .filter_map(|c| c.strip_prefix(&prefixo)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("{pai}.{}", maior + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proximo_codigo_de_subconta() {
        assert_eq!(proximo_codigo("5.2", []), "5.2.1");
        assert_eq!(proximo_codigo("5.1", ["5.1.1", "5.1.2", "5.1.6"]), "5.1.7");
        assert_eq!(proximo_codigo("5.1", ["5.1.9", "5.1.10"]), "5.1.11");
        // neto, outro pai e o próprio pai não contam
        assert_eq!(proximo_codigo("5.1", ["5.1", "5.1.2", "5.1.2.1", "5.2.5", "5.10.9"]), "5.1.3");
    }

    #[test]
    fn modelos_tem_as_contas_dos_eventos() {
        for tipo in [TipoEntidade::Empresa, TipoEntidade::PessoaFisica] {
            let plano = Plano::modelo(tipo);
            for codigo in [
                "1.1.1",
                "1.1.2",
                "1.1.3",
                "2.1.1",
                "4.1.1",
                "5.1.1",
                DESCONTOS_OBTIDOS,
                JUROS_RECEBIDOS,
                JUROS_MULTAS_PAGOS,
                DESCONTOS_CONCEDIDOS,
            ] {
                assert!(plano.conta(codigo).is_some(), "{tipo:?} sem a conta {codigo}");
                assert!(plano.analitica(codigo), "{tipo:?}: {codigo} deveria ser analítica");
            }
        }
    }

    #[test]
    fn natureza_vem_do_grupo() {
        let plano = Plano::modelo(TipoEntidade::Empresa);
        assert_eq!(plano.conta("1.1.2").unwrap().natureza, Natureza::Ativo);
        assert_eq!(plano.conta("2.1.1").unwrap().natureza, Natureza::Passivo);
        assert_eq!(plano.conta("3.1").unwrap().natureza, Natureza::PatrimonioLiquido);
        assert_eq!(plano.conta("4.2.1").unwrap().natureza, Natureza::Receita);
        assert_eq!(plano.conta("5.2.1").unwrap().natureza, Natureza::Despesa);
        assert!(Natureza::Ativo.devedora() && Natureza::Despesa.devedora());
        assert!(!Natureza::Passivo.devedora() && !Natureza::Receita.devedora());
    }

    #[test]
    fn adicionar_exige_pai() {
        let mut plano = Plano::modelo(TipoEntidade::Empresa);
        assert!(matches!(
            plano.adicionar("1.9.1", "Sem pai"),
            Err(ErroContabil::CodigoInvalido(_))
        ));
        assert!(plano.adicionar("6", "Grupo que não existe").is_err());
        assert!(plano.adicionar("1.1.x", "Letra").is_err());
    }

    #[test]
    fn adicionar_rejeita_duplicada() {
        let mut plano = Plano::modelo(TipoEntidade::Empresa);
        assert!(plano.adicionar("1.1.1", "Caixa de novo").is_err());
    }

    #[test]
    fn conta_com_filha_deixa_de_ser_analitica() {
        let mut plano = Plano::modelo(TipoEntidade::Empresa);
        plano.adicionar("1.1.2.001", "Banco do Brasil").unwrap();
        assert!(!plano.analitica("1.1.2"));
        assert!(plano.analitica("1.1.2.001"));
        assert_eq!(plano.conta("1.1.2.001").unwrap().natureza, Natureza::Ativo);
    }

    #[test]
    fn prefixo_nao_confunde_1_1_2_com_1_1_20() {
        let mut plano = Plano::modelo(TipoEntidade::Empresa);
        plano.adicionar("1.1.20", "Aplicações").unwrap();
        assert!(plano.analitica("1.1.2"));
    }
}
