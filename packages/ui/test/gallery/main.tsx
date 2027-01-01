// Una página con todos los componentes, para probarlos y mirarlos. Los datos son inventados.
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

import {
  applyTheme,
  Bubble,
  Button,
  IconButton,
  loadTheme,
  NavBar,
  Post,
  saveTheme,
  TextField,
  ThemePicker,
  ZoneHeader,
  type Level,
  type PostContent,
  type Scale,
  type Theme,
  type ZoneMode,
} from "../../src/index.ts";
import "../../src/styles.css";

const now = Date.UTC(2026, 11, 29, 12);
const say = (
  name: string,
  level: Level,
  minutes: number,
  text: string,
  mode: ZoneMode = "home",
): PostContent => ({
  author: { name, level },
  createdAt: now - minutes * 60_000,
  text,
  lang: "es",
  mode,
});

const POSTS = [
  say("Marta Rincón", 3, 4, "¿Alguien sabe si ya abrió la ciclovía nocturna?"),
  say("Un nombre larguísimo que no cabe en una sola línea", 2, 18, "x".repeat(120)),
  say("Ana Lucía Mora", 1, 35, "Vuelvo en enero. ¿Qué cafés siguen vivos?", "remote"),
];
const counts = { replies: 12, reposts: 1234, likes: 28 };
const nothing = () => undefined;
const hrefs = { home: "#a", search: "#b", notifications: "#c", profile: "#d" };

function Gallery() {
  const [theme, setTheme] = useState<Theme>(loadTheme);
  const [scale, setScale] = useState<Scale>("locality");
  const [liked, setLiked] = useState(false);
  useEffect(() => {
    applyTheme(theme);
    saveTheme(theme);
  }, [theme]);

  const actions = {
    onReply: nothing,
    onRepost: nothing,
    onLike: () => setLiked(!liked),
    onMore: nothing,
  };
  return (
    <>
      <ZoneHeader zone="Chapinero" scale={scale} onScaleChange={setScale} />
      <main className="mx-auto max-w-150 px-5 py-2">
        {POSTS.map((post) => (
          <Post
            key={post.author.name}
            post={post}
            now={now}
            counts={counts}
            liked={liked}
            actions={actions}
          />
        ))}
        <section aria-label="Conversación" className="flex flex-col gap-2.5 py-6">
          {POSTS.slice(0, 1).map((post) => (
            <Post key="open" post={post} now={now} counts={counts} actions={actions} open />
          ))}
          {POSTS.map((post) => (
            <Bubble key={post.author.name} post={post} now={now} />
          ))}
          <Bubble own post={say("Yo", 1, 0, "Voy saliendo para allá.")} now={now} />
          <form className="flex gap-2.5">
            <TextField label="Responde a Marta" placeholder="Responde a Marta" hideLabel />
            <IconButton icon="send" label="Enviar" accent />
          </form>
        </section>
        <section aria-label="Formulario" className="flex flex-col gap-4 py-6">
          <TextField label="Código" error="Ese código no sirve" />
          <div className="flex flex-wrap gap-2.5">
            <Button>Usar esta</Button>
            <Button kind="secondary">Elegir otra</Button>
            <Button kind="quiet">Ahora no</Button>
          </div>
        </section>
        <ThemePicker theme={theme} onChange={setTheme} />
      </main>
      <NavBar current="home" hrefs={hrefs} onPost={nothing} />
    </>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Gallery />);
