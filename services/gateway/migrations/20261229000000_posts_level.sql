-- F1-T08: el nivel que tenía la cuenta al publicar (docs/06 §9, ADR-051).
-- Una migración fusionada no se edita: los cambios van en una migración nueva.
-- Compatible hacia atrás: el binario anterior no escribe ni lee posts.

-- Hasta aquí nadie escribía en posts. Si ya hay publicaciones guardadas, faltaría su nivel y
-- no saldrían en ningún feed: falla en vez de perderlas en silencio.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM posts) OR EXISTS (SELECT 1 FROM events WHERE kind = 'post.create') THEN
    RAISE EXCEPTION 'posts_level: no debe haber publicaciones anteriores';
  END IF;
END
$$;

-- Solo el nivel, nunca los métodos (I-5). Sirve para contar la gente activa de nivel 2 o más.
ALTER TABLE posts ADD COLUMN level smallint NOT NULL CHECK (level BETWEEN 1 AND 3);

-- Para contar la gente activa de los últimos 30 días sin recorrer toda la historia. Las filas
-- llegan casi en orden, así que basta un índice BRIN, que apenas ocupa.
CREATE INDEX posts_created_idx ON posts USING brin (created_at);
