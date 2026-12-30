-- F1-T10: perfiles, «me gusta» y seguidos (docs/06 §4 y §9, ADR-056).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Compatible hacia atrás: el binario anterior no lee ni escribe estas tablas.

-- Hasta aquí estos eventos se guardaban sin anotar nada más. Si ya hay alguno, faltaría aquí:
-- falla en vez de perderlo en silencio.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM events WHERE kind IN ('account.profile', 'reaction.set', 'follow.set'))
     OR EXISTS (SELECT 1 FROM follows) THEN
    RAISE EXCEPTION 'profiles: no debe haber perfiles, reacciones ni seguidos anteriores';
  END IF;
END
$$;

-- De lo reemplazable solo se guarda el último evento: el anterior se borra de events. Por eso
-- cada tabla dice cuál es el suyo.

CREATE TABLE profiles (
  account    bytea  PRIMARY KEY CHECK (octet_length(account) = 32),
  event_id   bytea  NOT NULL UNIQUE REFERENCES events (id),
  avatar     text   REFERENCES media (cid),
  created_at bigint NOT NULL CHECK (created_at >= 0)
);
CREATE INDEX profiles_avatar_idx ON profiles (avatar) WHERE avatar IS NOT NULL;

-- liked es falso si se quitó: la fila se queda para no volver a aceptar el evento anterior.
CREATE TABLE reactions (
  target     bytea   NOT NULL CHECK (octet_length(target) = 32),
  account    bytea   NOT NULL CHECK (octet_length(account) = 32),
  event_id   bytea   NOT NULL UNIQUE REFERENCES events (id),
  liked      boolean NOT NULL,
  created_at bigint  NOT NULL CHECK (created_at >= 0),
  PRIMARY KEY (target, account)
);
CREATE INDEX reactions_liked_idx ON reactions (target) WHERE liked;

-- since es el created_at del último follow.set; following es falso si se dejó de seguir.
ALTER TABLE follows ADD COLUMN event_id bytea NOT NULL UNIQUE REFERENCES events (id);
ALTER TABLE follows ADD COLUMN following boolean NOT NULL;
CREATE INDEX follows_followee_idx ON follows (followee) WHERE following;

-- Lo que publica una cuenta, y cuántas respuestas tiene una publicación.
CREATE INDEX posts_account_idx ON posts (account, created_at DESC, id DESC) WHERE root IS NULL;
CREATE INDEX posts_reply_to_idx ON posts (reply_to) WHERE reply_to IS NOT NULL;

-- Los permisos de los dispositivos de una cuenta.
CREATE INDEX events_devices_idx ON events (account, created_at DESC, id DESC)
  WHERE kind IN ('device.grant', 'device.revoke');

-- Borrar una fila de events comprueba que ninguna lápida la cite. Sin este índice, cada cambio
-- de un «me gusta» recorrería la tabla entera.
CREATE INDEX events_deleted_by_idx ON events (deleted_by) WHERE deleted_by IS NOT NULL;
