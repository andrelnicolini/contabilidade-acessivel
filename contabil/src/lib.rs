//! Regras contábeis do app: dinheiro em centavos, plano de contas,
//! lançamento em partidas dobradas que só existe balanceado, encargos
//! por atraso e os eventos de reconhecer e baixar títulos.

pub mod dinheiro;
pub mod encargos;
pub mod eventos;
pub mod lancamento;
pub mod parcelas;
pub mod plano;

pub use dinheiro::Centavos;
pub use encargos::{Encargos, Taxas};
pub use eventos::{Baixa, Reconhecimento};
pub use lancamento::{Lado, Lancamento, Partida};
pub use plano::{Conta, Natureza, Plano, TipoEntidade};

use std::fmt;

/// Tudo o que pode dar errado numa regra contábil, com mensagem pronta para a tela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroContabil {
    ValorInvalido(String),
    PoucasPartidas,
    Desbalanceado { debitos: Centavos, creditos: Centavos },
    ContaInexistente(String),
    ContaSintetica(String),
    CentroCustoObrigatorio(String),
    CentroCustoIndevido(String),
    CodigoInvalido(String),
}

impl fmt::Display for ErroContabil {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ValorInvalido(m) => write!(f, "Valor inválido: {m}"),
            Self::PoucasPartidas => {
                write!(f, "Um lançamento precisa de pelo menos um débito e um crédito")
            }
            Self::Desbalanceado { debitos, creditos } => write!(
                f,
                "Lançamento desbalanceado: débitos somam {debitos} e créditos somam {creditos}"
            ),
            Self::ContaInexistente(c) => write!(f, "A conta {c} não existe no plano de contas"),
            Self::ContaSintetica(c) => write!(
                f,
                "A conta {c} tem subcontas e não recebe lançamentos; use uma das subcontas"
            ),
            Self::CentroCustoObrigatorio(c) => {
                write!(f, "A conta {c} é de receita ou despesa e exige centro de custo")
            }
            Self::CentroCustoIndevido(c) => {
                write!(f, "A conta {c} é patrimonial e não usa centro de custo")
            }
            Self::CodigoInvalido(m) => write!(f, "Código de conta inválido: {m}"),
        }
    }
}

impl std::error::Error for ErroContabil {}
