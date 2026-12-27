-- F1-T30: paquetes cifrados de invitación que esperan a su invitado (docs/06 §11.12). No son
-- parte de la lista: ni se confirman ni se copian a otros nodos.
--
-- No se guarda la hora de llegada: `gone_at` está redondeado a la hora fija siguiente.
CREATE TABLE invite_parcels (
  box     bytea  PRIMARY KEY CHECK (octet_length(box) = 32),
  parcel  bytea  NOT NULL CHECK (octet_length(parcel) = 262184),
  gone_at bigint NOT NULL
);
-- Está cifrado: comprimirlo no ahorra nada.
ALTER TABLE invite_parcels ALTER COLUMN parcel SET STORAGE EXTERNAL;
CREATE INDEX invite_parcels_gone_at ON invite_parcels (gone_at);
