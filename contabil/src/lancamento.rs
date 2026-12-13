use serde::{Deserialize, Serialize};
use time::Date;

use crate::{Centavos, ErroContabil, Plano};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lado {
    Debito,
    Credito,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Partida {
    pub conta: String,
    pub lado: Lado,
    pub valor: Centavos,
    pub centro_custo: Option<String>,
}

impl Partida {
    pub fn debito(conta: &str, valor: Centavos) -> Partida {
        Partida { conta: conta.to_string(), lado: Lado::Debito, valor, centro_custo: None }
    }

    pub fn credito(conta: &str, valor: Centavos) -> Partida {
        Partida { conta: conta.to_string(), lado: Lado::Credito, valor, centro_custo: None }
    }

    pub fn com_centro(mut self, centro_custo: &str) -> Partida {
        self.centro_custo = Some(centro_custo.to_string());
        self
    }
}

/// Lançamento em partidas dobradas. Só existe balanceado: o único jeito de
/// criar um é `Lancamento::novo`, que valida tudo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancamento {
    data: Date,
    historico: String,
    partidas: Vec<Partida>,
}

impl Lancamento {
    pub fn novo(
        plano: &Plano,
        data: Date,
        historico: impl Into<String>,
        partidas: Vec<Partida>,
    ) -> Result<Lancamento, ErroContabil> {
        if partidas.len() < 2 {
            return Err(ErroContabil::PoucasPartidas);
        }
        let (mut debitos, mut creditos) = (Centavos::ZERO, Centavos::ZERO);
        for p in &partidas {
            if !p.valor.positivo() {
                return Err(ErroContabil::ValorInvalido(format!(
                    "a partida da conta {} tem valor {}; precisa ser maior que zero",
                    p.conta, p.valor
                )));
            }
            let conta =
                plano.conta(&p.conta).ok_or_else(|| ErroContabil::ContaInexistente(p.conta.clone()))?;
            if !plano.analitica(&conta.codigo) {
                return Err(ErroContabil::ContaSintetica(conta.codigo.clone()));
            }
            let tem_centro = p.centro_custo.as_deref().is_some_and(|c| !c.trim().is_empty());
            match (conta.natureza.de_resultado(), tem_centro) {
                (true, false) => return Err(ErroContabil::CentroCustoObrigatorio(conta.codigo.clone())),
                (false, true) => return Err(ErroContabil::CentroCustoIndevido(conta.codigo.clone())),
                _ => {}
            }
            match p.lado {
                Lado::Debito => debitos += p.valor,
                Lado::Credito => creditos += p.valor,
            }
        }
        if debitos != creditos {
            return Err(ErroContabil::Desbalanceado { debitos, creditos });
        }
        Ok(Lancamento { data, historico: historico.into(), partidas })
    }

    pub fn data(&self) -> Date {
        self.data
    }

    pub fn historico(&self) -> &str {
        &self.historico
    }

    pub fn partidas(&self) -> &[Partida] {
        &self.partidas
    }

    /// Lançamento inverso (débito vira crédito e vice-versa), para corrigir sem apagar.
    pub fn estorno(&self, plano: &Plano, data: Date) -> Result<Lancamento, ErroContabil> {
        let partidas = self
            .partidas
            .iter()
            .map(|p| Partida {
                lado: match p.lado {
                    Lado::Debito => Lado::Credito,
                    Lado::Credito => Lado::Debito,
                },
                ..p.clone()
            })
            .collect();
        Lancamento::novo(plano, data, format!("Estorno: {}", self.historico), partidas)
    }

    /// Soma dos débitos (igual à dos créditos).
    pub fn total(&self) -> Centavos {
        self.partidas.iter().filter(|p| p.lado == Lado::Debito).map(|p| p.valor).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TipoEntidade;
    use time::macros::date;

    fn plano() -> Plano {
        Plano::modelo(TipoEntidade::Empresa)
    }

    fn lancar(partidas: Vec<Partida>) -> Result<Lancamento, ErroContabil> {
        Lancamento::novo(&plano(), date!(2026 - 01 - 10), "Teste", partidas)
    }

    #[test]
    fn lancamento_balanceado_e_aceito() {
        let l = lancar(vec![
            Partida::debito("5.1.1", Centavos::reais(1_000)).com_centro("Geral"),
            Partida::credito("2.1.1", Centavos::reais(1_000)),
        ])
        .unwrap();
        assert_eq!(l.total(), Centavos::reais(1_000));
        assert_eq!(l.historico(), "Teste");
    }

    #[test]
    fn lancamento_desbalanceado_e_rejeitado() {
        let erro = lancar(vec![
            Partida::debito("1.1.2", Centavos::reais(100)),
            Partida::credito("1.1.1", Centavos::reais(90)),
        ])
        .unwrap_err();
        assert_eq!(
            erro,
            ErroContabil::Desbalanceado { debitos: Centavos::reais(100), creditos: Centavos::reais(90) }
        );
    }

    #[test]
    fn uma_partida_so_e_rejeitada() {
        assert_eq!(
            lancar(vec![Partida::debito("1.1.2", Centavos::reais(1))]),
            Err(ErroContabil::PoucasPartidas)
        );
    }

    #[test]
    fn valor_zero_ou_negativo_e_rejeitado() {
        for valor in [Centavos::ZERO, Centavos(-100)] {
            let r = lancar(vec![Partida::debito("1.1.2", valor), Partida::credito("1.1.1", valor)]);
            assert!(matches!(r, Err(ErroContabil::ValorInvalido(_))));
        }
    }

    #[test]
    fn conta_sintetica_nao_recebe_lancamento() {
        let r = lancar(vec![
            Partida::debito("1.1", Centavos::reais(1)),
            Partida::credito("1.1.1", Centavos::reais(1)),
        ]);
        assert_eq!(r, Err(ErroContabil::ContaSintetica("1.1".into())));
    }

    #[test]
    fn despesa_sem_centro_de_custo_e_rejeitada() {
        for sem_centro in [None, Some("  ".to_string())] {
            let mut despesa = Partida::debito("5.1.1", Centavos::reais(1));
            despesa.centro_custo = sem_centro;
            let r = lancar(vec![despesa, Partida::credito("2.1.1", Centavos::reais(1))]);
            assert_eq!(r, Err(ErroContabil::CentroCustoObrigatorio("5.1.1".into())));
        }
    }

    #[test]
    fn banco_com_centro_de_custo_e_rejeitado() {
        let r = lancar(vec![
            Partida::debito("1.1.2", Centavos::reais(1)).com_centro("Geral"),
            Partida::credito("1.1.1", Centavos::reais(1)),
        ]);
        assert_eq!(r, Err(ErroContabil::CentroCustoIndevido("1.1.2".into())));
    }

    #[test]
    fn conta_inexistente_e_rejeitada() {
        let r = lancar(vec![
            Partida::debito("9.9.9", Centavos::reais(1)),
            Partida::credito("1.1.1", Centavos::reais(1)),
        ]);
        assert_eq!(r, Err(ErroContabil::ContaInexistente("9.9.9".into())));
    }

    #[test]
    fn estorno_inverte_lados_e_continua_balanceado() {
        let l = lancar(vec![
            Partida::debito("5.1.1", Centavos::reais(100)).com_centro("Geral"),
            Partida::credito("2.1.1", Centavos::reais(100)),
        ])
        .unwrap();
        let e = l.estorno(&plano(), date!(2026 - 02 - 01)).unwrap();
        assert_eq!(e.historico(), "Estorno: Teste");
        assert_eq!(e.data(), date!(2026 - 02 - 01));
        assert_eq!(e.partidas()[0].lado, Lado::Credito);
        assert_eq!(e.partidas()[0].centro_custo.as_deref(), Some("Geral"));
        assert_eq!(e.partidas()[1].lado, Lado::Debito);
        assert_eq!(e.total(), l.total());
    }
}
