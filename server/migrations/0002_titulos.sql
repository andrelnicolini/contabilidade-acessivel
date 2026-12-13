-- Fase 4A: contas a pagar e a receber (títulos) e suas baixas.
-- Situação e saldo são calculados (nunca gravados): saldo = valor - baixas não estornadas.
CREATE TABLE titulos (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    tipo TEXT NOT NULL CHECK (tipo IN ('pagar', 'receber')),
    contato_id INTEGER REFERENCES contatos(id),
    descricao TEXT NOT NULL,
    conta_resultado TEXT NOT NULL,
    conta_titulo TEXT NOT NULL,
    centro_custo_id INTEGER NOT NULL REFERENCES centros_custo(id),
    competencia TEXT NOT NULL,
    vencimento TEXT NOT NULL,
    valor INTEGER NOT NULL CHECK (valor > 0),
    -- id do primeiro título do parcelamento ou da recorrência ("parcela 3 de 10")
    grupo INTEGER,
    parcela INTEGER NOT NULL DEFAULT 1,
    total_parcelas INTEGER NOT NULL DEFAULT 1,
    cancelado INTEGER NOT NULL DEFAULT 0,
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (entidade_id, conta_resultado) REFERENCES contas(entidade_id, codigo),
    FOREIGN KEY (entidade_id, conta_titulo) REFERENCES contas(entidade_id, codigo)
) STRICT;
CREATE INDEX titulos_por_vencimento ON titulos (entidade_id, tipo, vencimento);

CREATE TABLE baixas (
    id INTEGER PRIMARY KEY,
    titulo_id INTEGER NOT NULL REFERENCES titulos(id),
    data TEXT NOT NULL,
    conta_pagamento TEXT NOT NULL,
    principal INTEGER NOT NULL CHECK (principal > 0),
    encargos INTEGER NOT NULL DEFAULT 0 CHECK (encargos >= 0),
    desconto INTEGER NOT NULL DEFAULT 0 CHECK (desconto >= 0),
    lancamento_id INTEGER NOT NULL REFERENCES lancamentos(id),
    estorno_lancamento_id INTEGER REFERENCES lancamentos(id),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;
CREATE INDEX baixas_por_titulo ON baixas (titulo_id);

-- Tudo o que um título gerou na contabilidade, em ordem: "veja o que isso gerou".
-- Parcelado: o mesmo lançamento de reconhecimento aparece em todas as parcelas.
CREATE TABLE titulos_lancamentos (
    titulo_id INTEGER NOT NULL REFERENCES titulos(id),
    lancamento_id INTEGER NOT NULL REFERENCES lancamentos(id),
    motivo TEXT NOT NULL CHECK (motivo IN ('reconhecimento', 'ajuste', 'cancelamento', 'baixa', 'estorno')),
    PRIMARY KEY (titulo_id, lancamento_id)
) STRICT;
