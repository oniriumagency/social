-- F1-T02: esquema inicial de la pasarela (docs/06 §9).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Ninguna tabla guarda una IP (I-4). La tabla de retos y el puntaje de confianza
-- llegan con F2-T24 (I-14).

-- Eventos aceptados, completos y firmados.
CREATE TABLE events (
  id          bytea       PRIMARY KEY CHECK (octet_length(id) = 32),
  account     bytea       NOT NULL CHECK (octet_length(account) = 32),
  signer      bytea       NOT NULL CHECK (octet_length(signer) = 32),
  kind        text        NOT NULL,
  created_at  bigint      NOT NULL CHECK (created_at >= 0),
  received_at timestamptz NOT NULL DEFAULT now(),
  raw         jsonb       NOT NULL,
  deleted_at  timestamptz
);
CREATE INDEX events_account_idx ON events (account, created_at DESC, id);

-- Estado de cada cuenta, proyectado desde sus eventos.
CREATE TABLE accounts (
  account        bytea    PRIMARY KEY CHECK (octet_length(account) = 32),
  tier           text     NOT NULL,
  level          smallint NOT NULL CHECK (level BETWEEN 1 AND 3),
  attested_until bigint   NOT NULL,
  status         text     NOT NULL DEFAULT 'active'
                          CHECK (status IN ('active', 'paused', 'suspended')),
  profile_event  bytea    CHECK (octet_length(profile_event) = 32)
);

-- Delegaciones de dispositivo (device.grant y device.revoke).
CREATE TABLE device_grants (
  account    bytea  NOT NULL CHECK (octet_length(account) = 32),
  device     bytea  NOT NULL CHECK (octet_length(device) = 32),
  caps       text[] NOT NULL,
  expires_at bigint NOT NULL,
  revoked_at bigint,
  PRIMARY KEY (account, device)
);

-- Publicaciones: una fila por evento post.create.
CREATE TABLE posts (
  id         bytea  PRIMARY KEY REFERENCES events (id),
  account    bytea  NOT NULL CHECK (octet_length(account) = 32),
  zone_id    text   NOT NULL,
  zone_mode  text   NOT NULL,
  reply_to   bytea  CHECK (octet_length(reply_to) = 32),
  root       bytea  CHECK (octet_length(root) = 32),
  lang       text,
  created_at bigint NOT NULL CHECK (created_at >= 0)
);
CREATE INDEX posts_root_idx ON posts (root, created_at, id);

-- Feed por zona: una fila por cada nivel de la zona de una publicación raíz.
-- Particiones mensuales por created_at (segundos Unix, meses en UTC). Las crea
-- ensure_post_zones_partitions, que la pasarela llama al arrancar y cada hora.
CREATE TABLE post_zones (
  zone_id    text   NOT NULL,
  created_at bigint NOT NULL,
  post_id    bytea  NOT NULL CHECK (octet_length(post_id) = 32),
  PRIMARY KEY (zone_id, created_at, post_id)
) PARTITION BY RANGE (created_at);

CREATE TABLE follows (
  follower bytea  NOT NULL CHECK (octet_length(follower) = 32),
  followee bytea  NOT NULL CHECK (octet_length(followee) = 32),
  since    bigint NOT NULL,
  PRIMARY KEY (follower, followee)
);

-- Catálogo de zonas (lo carga F1-T06).
CREATE TABLE zones (
  id              text     PRIMARY KEY,
  level           smallint NOT NULL,
  parent_id       text,
  names           jsonb    NOT NULL,
  country         text,
  catalog_version integer  NOT NULL
);

CREATE TABLE zone_stats (
  zone_id             text        PRIMARY KEY,
  active_accounts_30d integer     NOT NULL CHECK (active_accounts_30d >= 0),
  updated_at          timestamptz NOT NULL
);

-- Crea la partición mensual de post_zones que empieza en month_start, si no existe.
-- month_start debe ser el primer segundo de un mes en UTC. Devuelve true si la creó.
CREATE FUNCTION ensure_post_zones_partition(month_start bigint) RETURNS boolean
LANGUAGE plpgsql AS $$
DECLARE
  start_utc  timestamp;
  next_start bigint;
  part_name  text;
BEGIN
  IF month_start IS NULL OR month_start < 0 THEN
    RAISE EXCEPTION 'month_start must be a non-negative Unix time' USING ERRCODE = '22023';
  END IF;
  start_utc := to_timestamp(month_start) AT TIME ZONE 'UTC';
  IF start_utc <> date_trunc('month', start_utc) THEN
    RAISE EXCEPTION 'month_start must be the first second of a UTC month' USING ERRCODE = '22023';
  END IF;
  next_start := extract(epoch FROM (start_utc + interval '1 month') AT TIME ZONE 'UTC')::bigint;
  part_name := 'post_zones_' || to_char(start_utc, 'YYYY_MM');

  -- Varias pasarelas pueden llamarla a la vez: se serializan con un candado de transacción.
  PERFORM pg_advisory_xact_lock(hashtext('post_zones_partitions'));
  IF to_regclass(quote_ident(part_name)) IS NOT NULL THEN
    RETURN false;
  END IF;
  EXECUTE format(
    'CREATE TABLE %I PARTITION OF post_zones FOR VALUES FROM (%s) TO (%s)',
    part_name, month_start, next_start
  );
  RETURN true;
END
$$;

-- Asegura las particiones desde el mes anterior a at_time hasta months_ahead meses después.
-- El mes anterior cubre los eventos que llegan con created_at de justo antes del cambio de mes.
-- Devuelve cuántas particiones creó.
CREATE FUNCTION ensure_post_zones_partitions(at_time bigint, months_ahead integer) RETURNS integer
LANGUAGE plpgsql AS $$
DECLARE
  first_month timestamp;
  created     integer := 0;
  i           integer;
BEGIN
  IF at_time IS NULL OR at_time < 0 THEN
    RAISE EXCEPTION 'at_time must be a non-negative Unix time' USING ERRCODE = '22023';
  END IF;
  IF months_ahead IS NULL OR months_ahead < 0 OR months_ahead > 24 THEN
    RAISE EXCEPTION 'months_ahead must be between 0 and 24' USING ERRCODE = '22023';
  END IF;
  first_month := date_trunc('month', to_timestamp(at_time) AT TIME ZONE 'UTC') - interval '1 month';
  IF first_month < timestamp '1970-01-01' THEN
    first_month := timestamp '1970-01-01';
  END IF;
  FOR i IN 0 .. months_ahead + 1 LOOP
    IF ensure_post_zones_partition(
         extract(epoch FROM (first_month + make_interval(months => i)) AT TIME ZONE 'UTC')::bigint
       ) THEN
      created := created + 1;
    END IF;
  END LOOP;
  RETURN created;
END
$$;
