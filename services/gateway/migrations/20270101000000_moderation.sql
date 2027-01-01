-- F1-T15: reportes y moderación (docs/06 §4 y §9, docs/10 §3, ADR-060).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Compatible hacia atrás: el binario anterior no lee ni escribe estas tablas.

-- Hasta aquí estos eventos se guardaban sin anotar nada más. Si ya hay alguno, faltaría aquí:
-- falla en vez de perderlo en silencio.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM events WHERE kind IN ('report.create', 'mod.action')) THEN
    RAISE EXCEPTION 'moderation: no debe haber reportes ni acciones anteriores';
  END IF;
END
$$;

-- Lo que vale ahora para cada publicación, cuenta o imagen: la última acción. Las anteriores
-- siguen en events. Retirar no está aquí: borra el contenido y deja su evento en deleted_by.
-- restore se queda para que una acción más vieja no vuelva a valer.
CREATE TABLE moderation (
  target     bytea  PRIMARY KEY CHECK (octet_length(target) = 32),
  event_id   bytea  NOT NULL UNIQUE REFERENCES events (id),
  action     text   NOT NULL CHECK (action IN ('hide', 'suspend', 'block_media', 'restore')),
  -- La imagen bloqueada, como la nombran las demás tablas.
  cid        text   CHECK ((cid IS NOT NULL) = (action = 'block_media')),
  -- Hasta cuándo dura una suspensión (excluido).
  until      bigint CHECK ((until IS NOT NULL) = (action = 'suspend')),
  created_at bigint NOT NULL CHECK (created_at >= 0)
);
CREATE INDEX moderation_cid_idx ON moderation (cid) WHERE cid IS NOT NULL;
CREATE INDEX moderation_newest_idx ON moderation (created_at DESC, event_id DESC)
  WHERE action <> 'restore';

-- Reportes sin atender. Cada cuenta cuenta una vez por cada cosa reportada. Al actuar o
-- descartar se borran, también sus eventos: no queda un historial de quién reportó a quién.
CREATE TABLE reports (
  target     bytea  NOT NULL CHECK (octet_length(target) = 32),
  account    bytea  NOT NULL CHECK (octet_length(account) = 32),
  event_id   bytea  NOT NULL UNIQUE REFERENCES events (id),
  reason     text   NOT NULL,
  created_at bigint NOT NULL CHECK (created_at >= 0),
  PRIMARY KEY (target, account)
);
