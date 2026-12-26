-- F1-T28: lista pública de verificación (docs/06 §11). Base de datos propia (I-5).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
--
-- Inscripciones y cuentas van en tablas separadas, sin claves que las relacionen (I-5).
-- No se guarda la hora de llegada de nada: serviría para emparejar una inscripción con una
-- cuenta.

-- Una sola fila. Toda escritura la bloquea primero, así que las reglas se comprueban sin
-- carreras.
CREATE TABLE list_lock (
  only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row)
);
INSERT INTO list_lock DEFAULT VALUES;

-- Entradas confirmadas, con sus bytes canónicos. Los cambios de testigos van aparte.
CREATE TABLE entries (
  id         bytea  PRIMARY KEY CHECK (octet_length(id) = 32),
  set_number bigint NOT NULL CHECK (set_number >= 1),
  raw        bytea  NOT NULL CHECK (octet_length(raw) <= 8388608)
);

-- Conjuntos de testigos desde el 2. El 1 va en el software.
CREATE TABLE witness_sets (
  number    bigint  PRIMARY KEY CHECK (number >= 2),
  id        bytea   NOT NULL UNIQUE CHECK (octet_length(id) = 32),
  witnesses bytea[] NOT NULL CHECK (cardinality(witnesses) BETWEEN 1 AND 64),
  raw       bytea   NOT NULL CHECK (octet_length(raw) <= 1048576)
);

CREATE TABLE enrollments (
  entry_id   bytea   PRIMARY KEY REFERENCES entries (id) ON DELETE CASCADE,
  commitment bytea   NOT NULL CHECK (octet_length(commitment) = 32),
  direct     boolean NOT NULL, -- la firmó la llave de arranque: puede invitar
  valid_from bigint  NOT NULL
);
CREATE INDEX enrollments_commitment ON enrollments (commitment);

CREATE TABLE cuts (
  entry_id   bytea  PRIMARY KEY REFERENCES entries (id) ON DELETE CASCADE,
  group_name text   NOT NULL CHECK (group_name IN ('level1', 'level2', 'level3', 'inviters')),
  number     bigint NOT NULL CHECK (number >= 1)
);
CREATE INDEX cuts_latest ON cuts (group_name, number DESC, entry_id);

CREATE TABLE account_entries (
  entry_id    bytea    PRIMARY KEY REFERENCES entries (id) ON DELETE CASCADE,
  account     bytea    NOT NULL CHECK (octet_length(account) = 32),
  level       smallint NOT NULL CHECK (level BETWEEN 1 AND 3),
  valid_from  bigint   NOT NULL,
  level_until bigint,
  valid_until bigint   NOT NULL CHECK (valid_until > valid_from)
);
CREATE INDEX account_entries_account ON account_entries (account, valid_from DESC);

CREATE TABLE rotations (
  entry_id     bytea  PRIMARY KEY REFERENCES entries (id) ON DELETE CASCADE,
  account      bytea  NOT NULL CHECK (octet_length(account) = 32),
  new_account  bytea  NOT NULL CHECK (octet_length(new_account) = 32),
  effective_at bigint NOT NULL
);
CREATE INDEX rotations_account ON rotations (account);
CREATE INDEX rotations_new_account ON rotations (new_account);

CREATE TABLE rotation_cancels (
  entry_id  bytea PRIMARY KEY REFERENCES entries (id) ON DELETE CASCADE,
  rotate_id bytea NOT NULL CHECK (octet_length(rotate_id) = 32)
);
CREATE INDEX rotation_cancels_rotate ON rotation_cancels (rotate_id);

-- Lo que este nodo ya dio por ocupado: códigos, compromisos, llaves y números. Un testigo
-- lo escribe en la misma transacción en la que firma, y por eso nunca firma dos entradas
-- que se contradigan. Se puede rehacer entera desde `entries`.
CREATE TABLE claims (
  slot  bytea PRIMARY KEY,
  value bytea NOT NULL
);
