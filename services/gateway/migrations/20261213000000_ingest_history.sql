-- F1-T03: lo que la ingesta necesita para validar con historial (docs/06 §3 y §9).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Compatible hacia atrás: el binario de F1-T02 no usa estas tablas ni esta columna.

-- Esta migración convierte columnas y añade una columna obligatoria sin valor por omisión:
-- solo es segura con las tablas vacías, como están tras F1-T02 (nada escribía en ellas).
-- Si alguna tiene filas, falla en vez de convertir datos en silencio.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM events) OR EXISTS (SELECT 1 FROM device_grants) THEN
    RAISE EXCEPTION 'ingest_history: events y device_grants deben estar vacías';
  END IF;
END
$$;

-- El evento se guarda con sus bytes exactos (la forma canónica firmada). jsonb reordena
-- claves y espacios y rechaza el carácter \u0000, que el protocolo admite en un texto.
ALTER TABLE events ALTER COLUMN raw TYPE bytea USING convert_to(raw::text, 'UTF8');
ALTER TABLE events ADD CONSTRAINT events_raw_max_size CHECK (octet_length(raw) <= 16384);

-- Historial de delegaciones: una fila por device.grant. La validación usa la delegación
-- vigente en created_at del evento, no la última (docs/06 §4, «Quién firma»).
-- La tabla está vacía hasta F1-T05, que la proyecta.
ALTER TABLE device_grants ADD COLUMN granted_at bigint NOT NULL CHECK (granted_at >= 0);
ALTER TABLE device_grants DROP CONSTRAINT device_grants_pkey;
ALTER TABLE device_grants ADD PRIMARY KEY (account, device, granted_at);
ALTER TABLE device_grants ADD CONSTRAINT device_grants_window CHECK (expires_at > granted_at);

-- Historial de atestaciones: solo el nivel y su vigencia, nunca los métodos (I-5).
-- La proyecta F1-T04 desde account.attest.
CREATE TABLE attestations (
  account    bytea    NOT NULL CHECK (octet_length(account) = 32),
  valid_from bigint   NOT NULL CHECK (valid_from >= 0),
  expires_at bigint   NOT NULL,
  level      smallint NOT NULL CHECK (level BETWEEN 1 AND 3),
  PRIMARY KEY (account, valid_from),
  CHECK (expires_at > valid_from)
);
