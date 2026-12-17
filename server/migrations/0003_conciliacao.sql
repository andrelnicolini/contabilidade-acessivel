-- Fase 6: extrato importado, conciliação e migração do app antigo.
-- Valor com sinal: + entrou no banco, − saiu. Uma linha é conciliada quando aponta para o
-- lançamento que movimentou o banco; "ignorada" é decisão do usuário (ex.: linha informativa).
CREATE TABLE extrato_linhas (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    conta_bancaria_id INTEGER NOT NULL REFERENCES contas_bancarias(id),
    data TEXT NOT NULL,
    valor INTEGER NOT NULL CHECK (valor <> 0),
    descricao TEXT NOT NULL,
    -- FITID no OFX; no CSV "data|valor|descrição|nº da repetição": reimportar não duplica
    chave TEXT NOT NULL,
    lancamento_id INTEGER REFERENCES lancamentos(id),
    ignorada INTEGER NOT NULL DEFAULT 0,
    importado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (conta_bancaria_id, chave)
) STRICT;
CREATE INDEX extrato_por_data ON extrato_linhas (conta_bancaria_id, data);
-- um lançamento concilia no máximo uma linha
CREATE UNIQUE INDEX extrato_lancamento_unico ON extrato_linhas (lancamento_id) WHERE lancamento_id IS NOT NULL;

-- Conta do app antigo já importada: reimportar o backup pula estas.
CREATE TABLE migracao_origem (
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    origem_id TEXT NOT NULL,
    titulo_id INTEGER NOT NULL REFERENCES titulos(id),
    PRIMARY KEY (entidade_id, origem_id)
) STRICT;

ALTER TABLE contas_bancarias ADD COLUMN saldo_abertura_lancamento_id INTEGER REFERENCES lancamentos(id);
