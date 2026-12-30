-- F1-T09: republicaciones y borrado (docs/06 §5 y §9, ADR-055).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Compatible hacia atrás: el binario anterior no borra, y nunca lee el contenido de lo borrado.

-- Borrar elimina el contenido. La fila se queda para que el mismo evento no se pueda volver a
-- subir, con el post.delete que lo borró, que es la lápida que se enseña.
ALTER TABLE events ALTER COLUMN raw DROP NOT NULL;
ALTER TABLE events ADD COLUMN deleted_by bytea REFERENCES events (id);
ALTER TABLE events ADD CONSTRAINT events_deleted_has_no_content
  CHECK ((raw IS NULL) = (deleted_at IS NOT NULL) AND (deleted_by IS NULL OR raw IS NULL));

-- Quién republicó qué. Una cuenta puede haberlo hecho más de una vez: se cuentan cuentas.
CREATE TABLE reposts (
  id         bytea  PRIMARY KEY REFERENCES events (id),
  account    bytea  NOT NULL CHECK (octet_length(account) = 32),
  target     bytea  NOT NULL CHECK (octet_length(target) = 32),
  created_at bigint NOT NULL CHECK (created_at >= 0)
);
CREATE INDEX reposts_target_idx ON reposts (target);
CREATE INDEX reposts_account_idx ON reposts (account, created_at DESC, id);
