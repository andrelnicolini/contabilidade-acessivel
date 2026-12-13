-- Fase 3: cadastros, lançamentos e auditoria. Dinheiro sempre em centavos (INTEGER).
CREATE TABLE usuarios (
    id INTEGER PRIMARY KEY,
    login TEXT NOT NULL UNIQUE COLLATE NOCASE,
    nome TEXT NOT NULL,
    senha_hash TEXT NOT NULL,
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;

CREATE TABLE sessoes (
    token TEXT PRIMARY KEY,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    expira_em TEXT NOT NULL
) STRICT;

CREATE TABLE entidades (
    id INTEGER PRIMARY KEY,
    nome TEXT NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('pessoa_fisica', 'empresa')),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;

CREATE TABLE membros (
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    PRIMARY KEY (entidade_id, usuario_id)
) STRICT;

-- A natureza sai do primeiro número do código (contabil::Natureza::do_codigo).
CREATE TABLE contas (
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    codigo TEXT NOT NULL,
    nome TEXT NOT NULL,
    ativo INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (entidade_id, codigo)
) STRICT;

CREATE TABLE centros_custo (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    nome TEXT NOT NULL COLLATE NOCASE,
    ativo INTEGER NOT NULL DEFAULT 1,
    UNIQUE (entidade_id, nome)
) STRICT;

CREATE TABLE contatos (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    nome TEXT NOT NULL,
    documento TEXT,
    email TEXT,
    telefone TEXT,
    chave_pix TEXT,
    ativo INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE contas_bancarias (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    nome TEXT NOT NULL,
    banco TEXT,
    agencia TEXT,
    numero TEXT,
    conta_codigo TEXT NOT NULL,
    ativo INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY (entidade_id, conta_codigo) REFERENCES contas(entidade_id, codigo)
) STRICT;

CREATE TABLE lancamentos (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    data TEXT NOT NULL,
    historico TEXT NOT NULL,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;

CREATE TABLE partidas (
    id INTEGER PRIMARY KEY,
    lancamento_id INTEGER NOT NULL REFERENCES lancamentos(id),
    entidade_id INTEGER NOT NULL,
    conta_codigo TEXT NOT NULL,
    lado TEXT NOT NULL CHECK (lado IN ('D', 'C')),
    valor INTEGER NOT NULL CHECK (valor > 0),
    centro_custo_id INTEGER REFERENCES centros_custo(id),
    FOREIGN KEY (entidade_id, conta_codigo) REFERENCES contas(entidade_id, codigo)
) STRICT;

CREATE TABLE auditoria (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER REFERENCES entidades(id),
    usuario_id INTEGER REFERENCES usuarios(id),
    quando TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    acao TEXT NOT NULL,
    tabela TEXT NOT NULL,
    registro TEXT NOT NULL,
    dados TEXT
) STRICT;

CREATE INDEX partidas_por_conta ON partidas (entidade_id, conta_codigo);
CREATE INDEX auditoria_por_entidade ON auditoria (entidade_id, id);

-- Lançamento e auditoria não mudam depois de gravados: correção é por estorno.
CREATE TRIGGER lancamentos_imutaveis BEFORE UPDATE ON lancamentos
BEGIN SELECT RAISE(ABORT, 'lançamentos não podem ser alterados; faça um estorno'); END;
CREATE TRIGGER lancamentos_sem_exclusao BEFORE DELETE ON lancamentos
BEGIN SELECT RAISE(ABORT, 'lançamentos não podem ser excluídos; faça um estorno'); END;
CREATE TRIGGER partidas_imutaveis BEFORE UPDATE ON partidas
BEGIN SELECT RAISE(ABORT, 'partidas não podem ser alteradas'); END;
CREATE TRIGGER partidas_sem_exclusao BEFORE DELETE ON partidas
BEGIN SELECT RAISE(ABORT, 'partidas não podem ser excluídas'); END;
CREATE TRIGGER auditoria_imutavel BEFORE UPDATE ON auditoria
BEGIN SELECT RAISE(ABORT, 'a auditoria não pode ser alterada'); END;
CREATE TRIGGER auditoria_sem_exclusao BEFORE DELETE ON auditoria
BEGIN SELECT RAISE(ABORT, 'a auditoria não pode ser excluída'); END;

-- Deve estar sempre vazia: débitos = créditos em todo lançamento.
CREATE VIEW lancamentos_desbalanceados AS
SELECT lancamento_id, SUM(CASE lado WHEN 'D' THEN valor ELSE -valor END) AS diferenca
FROM partidas GROUP BY lancamento_id HAVING diferenca <> 0;
