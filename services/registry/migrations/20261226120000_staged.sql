-- F1-T28: entradas confirmadas que este nodo ya descargó y todavía no puede guardar, porque
-- les falta algo que citan o porque esperan un cambio de testigos (docs/06 §11.8). Se vacía
-- sola al ponerse al día. No cuenta para niveles ni para firmar.
CREATE TABLE staged (
  id   bytea    PRIMARY KEY CHECK (octet_length(id) = 32),
  set_number bigint NOT NULL CHECK (set_number >= 1),
  at   bigint   NOT NULL, -- hora que declara la entrada: lo que cita es anterior
  step smallint NOT NULL, -- orden dentro de la misma hora
  raw  bytea    NOT NULL CHECK (octet_length(raw) <= 8388608)
);
CREATE INDEX staged_order ON staged (at, step, id);
