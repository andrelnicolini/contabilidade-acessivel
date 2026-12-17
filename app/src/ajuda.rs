//! Textos do botão "?" de cada tela e do glossário. Rascunho para o autor revisar:
//! frases curtas, sem jargão sem explicação.

use super::*;

pub fn ligar(e: &Estado) {
    e.on_abrir_ajuda(|| {
        let tela = ui(|e| e.get_tela().to_string());
        ui(|e| {
            e.set_ajuda_texto(texto(&tela).into());
            e.set_ajuda_aberta(true);
        });
    });
    e.on_abrir_glossario(|| {
        daqui();
        let termos = GLOSSARIO.iter().map(|(nome, texto)| Termo { nome: (*nome).into(), texto: (*texto).into() }).collect();
        ui(|e| {
            e.set_ajuda_aberta(false);
            e.set_glossario(modelo(termos));
        });
        ir("glossario");
    });
}

pub fn texto(tela: &str) -> &'static str {
    match tela {
        "login" => "Entre com seu login e senha. O primeiro usuário pode se cadastrar sozinho; os outros são criados por ele. \
                    Servidor é o endereço do PC que guarda os dados: neste PC, 127.0.0.1:3000; no celular, o IP do PC na \
                    rede ou no Tailscale, como 192.168.0.10:3000.",
        "entidades" => "Entidade é de quem são as contas: você, sua casa ou sua empresa. Cada uma tem a sua contabilidade separada. \
                        \"Criar dados de exemplo\" monta uma entidade com meses de contas inventadas, para ver o app funcionando.",
        "inicio" => "O resumo de hoje. Saldo disponível é o que há em dinheiro e nas contas bancárias. Resultado do mês é o que \
                     entrou menos o que foi gasto no mês, pela data da compra ou do serviço. Toque num número para ver o detalhe.",
        "lista" => "As contas desta aba, da que vence primeiro para a última. Marque a caixa para ver também as já pagas e as \
                    canceladas. Toque numa conta para pagar, editar ou ver o que ela gerou na contabilidade.",
        "detalhe" => "Tudo sobre esta conta. \"O que isso gerou na contabilidade\" lista os lançamentos que ela criou: toque \
                      em um para ver de onde o dinheiro veio e para onde foi.",
        "novo" => "Registre a conta uma vez só. A data da compra ou do serviço (competência) diz em que mês o gasto conta no \
                   resultado; o vencimento diz quando pagar. Parcelada divide o valor; todo mês repete a conta.",
        "baixa" => "Baixa é registrar o pagamento ou o recebimento. Se pagar com atraso, o app sugere juros e multa; você pode \
                    mudar o valor. Pagar menos que o total deixa o resto em aberto.",
        "razonete" => "Cada lançamento tira de uma conta e põe em outra. Débito (esquerda) mostra para onde o dinheiro foi; \
                       crédito (direita), de onde ele veio. Os dois lados sempre somam igual.",
        "mais" => "Cadastros usados nos formulários: fornecedores e clientes, contas bancárias, categorias e centros de custo. \
                   Cadastre uma vez e escolha na lista depois. No computador, também dá para importar o extrato do banco \
                   e conferir com o app (conciliação).",
        "contabilidade" => "Os relatórios da contabilidade: o resultado do mês (DRE), por onde o dinheiro entrou e saiu (fluxo \
                            de caixa), quanto há em cada conta (balancete) e o que está atrasado (vencidos).",
        "balancete" => "Quanto há em cada conta até a data escolhida. Os grupos somam as contas de baixo. Débitos e créditos \
                        sempre fecham iguais: é a prova de que tudo foi lançado dos dois lados.",
        "razao" => "Cada movimento desta conta no período, com o saldo depois de cada um. Toque num movimento para ver o \
                    lançamento completo.",
        "vencidos" => "Contas em aberto separadas por tempo de atraso. Quanto mais atrasada, mais juros e mais urgente. Toque \
                       numa faixa para ver as contas.",
        "dre" => "DRE (demonstração do resultado) mostra se sobrou ou faltou no mês: receitas menos despesas. Conta pela data da \
                  compra ou do serviço, não pela data do pagamento. Use as setas para trocar de mês.",
        "fluxo" => "Fluxo de caixa mostra o dinheiro que entrou e saiu de fato no mês, em dinheiro e nas contas bancárias, \
                    agrupado por categoria. Diferente do DRE, conta pela data do pagamento.",
        "cadastros" => "A lista deste cadastro. Toque num item para mudar o nome ou inativar. Inativar esconde dos formulários \
                        mas guarda o histórico. Marque \"Mostrar inativos\" para vê-los.",
        "cadastro" => "Mude os dados e toque em Salvar. Inativar esconde dos formulários, mas o que já foi lançado continua \
                       igual.",
        "editar-titulo" => "Mudar descrição ou vencimento não mexe na contabilidade. Mudar o valor cria um lançamento de \
                            ajuste pela diferença; o lançamento original fica como está.",
        "glossario" => "Os termos da contabilidade em poucas palavras.",
        "importar" => "Traga o extrato do banco (arquivo OFX ou CSV, baixado no site ou app do banco) para conferir com o que \
                       está no app. O backup do app antigo traz as contas, os pagamentos e os fornecedores de uma vez.",
        "colunas-csv" => "Cada banco monta o CSV de um jeito. Diga em qual coluna está a data, a descrição e o valor; o app \
                          já tentou adivinhar pelos nomes. Valor negativo é dinheiro que saiu.",
        "conciliacao" => "Conciliar é conferir o extrato do banco com o app, linha por linha. Pendente ainda não foi conferida; \
                          toque nela para ligar a um lançamento, pagar uma conta em aberto ou lançar. Quando tudo estiver \
                          conferido, o saldo do app bate com o do banco.",
        "linha-extrato" => "\"Ligar\" usa um lançamento que já está no app. \"Dar baixa\" paga ou recebe uma conta em aberto \
                            com o valor e a data do banco. \"Lançar\" registra direto numa conta, como uma tarifa. \
                            \"Ignorar\" tira a linha da conferência.",
        _ => "Use o \"Voltar\" e as abas para navegar. O glossário explica os termos da contabilidade.",
    }
}

pub const GLOSSARIO: &[(&str, &str)] = &[
    ("Ativo", "O que você tem ou tem a receber: dinheiro, saldo no banco, valores que te devem."),
    ("Passivo", "O que você deve: contas a pagar, cartão, empréstimos."),
    ("Patrimônio", "O que é seu de fato: ativo menos passivo."),
    ("Receita", "Dinheiro que você ganhou, como salário ou uma venda, mesmo que ainda não tenha recebido."),
    ("Despesa", "Gasto que diminui o que é seu, como aluguel ou conta de luz, mesmo que ainda não tenha pago."),
    ("Débito", "Lado esquerdo do lançamento: para onde o dinheiro foi. Pagar a luz debita a despesa de luz."),
    ("Crédito", "Lado direito do lançamento: de onde o dinheiro veio. Pagar em dinheiro credita o dinheiro."),
    ("Partida dobrada", "Todo valor sai de uma conta e entra em outra; por isso débitos e créditos sempre somam igual."),
    ("Lançamento", "O registro de um fato, com data, histórico e as contas debitadas e creditadas."),
    ("Razonete", "Desenho em T de uma conta: débitos à esquerda, créditos à direita."),
    ("Razão", "Todos os movimentos de uma conta em ordem de data, com o saldo depois de cada um."),
    ("Balancete", "Lista de contas com o saldo de cada uma numa data; débitos e créditos fecham iguais."),
    ("DRE", "Demonstração do resultado: receitas menos despesas de um período. Mostra se sobrou ou faltou."),
    ("Fluxo de caixa", "O dinheiro que entrou e saiu de fato num período, pela data do pagamento."),
    ("Competência", "A data em que o fato aconteceu (a compra, o serviço), mesmo que o pagamento seja depois."),
    ("Saldo", "O valor de uma conta numa data: o que entrou menos o que saiu, no sentido dela."),
    ("Categoria", "A conta de receita ou de despesa da conta a pagar ou a receber, como Moradia ou Salário."),
    ("Centro de custo", "Para quem ou para o quê foi o gasto, como Casa, Carro ou Loja. Ajuda a separar os gastos."),
    ("Conta sintética", "Um grupo que soma as contas de baixo, como Despesas do dia a dia."),
    ("Conta analítica", "A conta final, que recebe lançamentos, como Moradia."),
    ("Baixa", "Registrar o pagamento ou o recebimento de uma conta."),
    ("Juros e multa", "O que se paga a mais por atrasar. Entram como despesa financeira."),
    ("Desconto", "O que se paga a menos. Desconto por pagar antes entra como receita financeira."),
    ("Estorno", "Desfazer um lançamento com outro igual ao contrário; o original fica no histórico."),
    ("Vencidos (aging)", "Contas em aberto agrupadas por tempo de atraso."),
    ("Extrato", "A lista do banco com cada entrada e saída da conta, com data e valor."),
    ("OFX", "Formato de arquivo de extrato que quase todo banco oferece para baixar; o app lê sem precisar de ajuste."),
    ("Conciliação", "Conferir o extrato do banco com o que foi lançado no app, para achar o que falta ou o que está errado."),
    ("Saldo de abertura", "Quanto havia na conta bancária antes de começar a usar o app. Entra contra o patrimônio."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toda_tela_tem_ajuda() {
        let generico = texto("tela-que-nao-existe");
        for tela in [
            "login", "entidades", "inicio", "lista", "detalhe", "novo", "baixa", "razonete", "mais", "contabilidade",
            "balancete", "razao", "vencidos", "dre", "fluxo", "cadastros", "cadastro", "editar-titulo", "glossario",
            "importar", "colunas-csv", "conciliacao", "linha-extrato",
        ] {
            assert_ne!(texto(tela), generico, "{tela} sem ajuda");
        }
        let mut nomes: Vec<_> = GLOSSARIO.iter().map(|t| t.0).collect();
        nomes.sort();
        nomes.dedup();
        assert_eq!(nomes.len(), GLOSSARIO.len(), "termo repetido no glossário");
    }
}
