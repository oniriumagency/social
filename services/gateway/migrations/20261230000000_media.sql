-- F1-T12: imágenes subidas y qué publicaciones las usan (docs/06 §7 y §9, ADR-053).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Compatible hacia atrás: el binario anterior no lee ni escribe estas tablas.

-- Datos de cada imagen; el archivo va en SOCIAL_MEDIA_DIR. No dice quién la subió: la
-- publicación que la usa ya dice de quién es.
CREATE TABLE media (
  cid         text    PRIMARY KEY CHECK (cid ~ '^b3_[a-z2-7]{52}$'),
  type        text    NOT NULL CHECK (type IN ('image/jpeg', 'image/png', 'image/webp')),
  width       integer NOT NULL CHECK (width BETWEEN 1 AND 4096),
  height      integer NOT NULL CHECK (height BETWEEN 1 AND 4096),
  bytes       integer NOT NULL CHECK (bytes BETWEEN 1 AND 5242880),
  -- Última subida. Lo que nadie publique se borra un día después.
  uploaded_at bigint  NOT NULL CHECK (uploaded_at >= 0)
);
CREATE INDEX media_uploaded_idx ON media (uploaded_at);

-- Imágenes de cada publicación, en su orden. Una misma imagen puede estar en varias.
CREATE TABLE post_media (
  post_id  bytea    NOT NULL REFERENCES posts (id),
  position smallint NOT NULL CHECK (position BETWEEN 0 AND 3),
  cid      text     NOT NULL REFERENCES media (cid),
  PRIMARY KEY (post_id, position)
);
CREATE INDEX post_media_cid_idx ON post_media (cid);

-- Hasta aquí las imágenes de una publicación no se comprobaban ni se guardaban. Si ya hay
-- alguna, faltaría aquí: falla en vez de perderla en silencio.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM posts) THEN
    RAISE EXCEPTION 'media: no debe haber publicaciones anteriores';
  END IF;
END
$$;
