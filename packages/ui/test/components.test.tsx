// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  applyTheme,
  Bubble,
  DEFAULT_THEME,
  I18nProvider,
  NavBar,
  Post,
  ScaleSelector,
  TextField,
  ThemePicker,
  type PostContent,
} from "../src/index.ts";

afterEach(cleanup);

const now = Date.UTC(2026, 11, 29, 12);
const post: PostContent = {
  author: { name: "Persona de prueba", level: 2 },
  text: "Hola\n<b>no es HTML</b>",
  lang: "es",
  createdAt: now - 240_000,
  mode: "home",
};
const counts = { replies: 12, reposts: 3, likes: 28 };

describe("publicación", () => {
  it("muestra el texto tal cual, el nivel y el idioma", () => {
    const actions = { onReply: vi.fn(), onRepost: vi.fn(), onLike: vi.fn() };
    const { container } = render(<Post post={post} now={now} counts={counts} actions={actions} />);
    expect(screen.getByText(/<b>no es HTML<\/b>/).getAttribute("lang")).toBe("es");
    expect(container.querySelector("b")).toBeNull();
    expect(screen.getByRole("img", { name: "Nivel 2 de 3" })).toBeTruthy();
    expect(screen.queryByText("Publica desde lejos")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Me gusta, 28" }));
    expect(actions.onLike).toHaveBeenCalledOnce();
    expect(actions.onReply).not.toHaveBeenCalled();
  });

  it("«Más opciones» solo sale cuando se le da qué hacer", () => {
    const base = { onReply: vi.fn(), onRepost: vi.fn(), onLike: vi.fn() };
    const more = { ...base, onMore: vi.fn() };
    const view = render(<Post post={post} now={now} counts={counts} actions={base} />);
    expect(screen.queryByRole("button", { name: "Más opciones" })).toBeNull();
    view.rerender(<Post post={post} now={now} counts={counts} actions={more} />);
    fireEvent.click(screen.getByRole("button", { name: "Más opciones" }));
    expect(more.onMore).toHaveBeenCalledOnce();
  });

  it("el nombre lleva al perfil, y no abre la conversación", () => {
    const author = { ...post.author, href: "#c/1" };
    render(<Post post={{ ...post, author }} now={now} href="#p/1" />);
    const links = screen.getAllByRole("link").map((link) => link.getAttribute("href"));
    expect(links).toEqual(["#c/1", "#p/1"]);
    expect(screen.getByRole("link", { name: "Persona de prueba" })).toBeTruthy();
  });

  it("sin contadores ni nivel, solo se lee", () => {
    const only = { ...post, author: { name: "Cuenta 1" }, text: "", place: "Suba" };
    render(<Post post={only} now={now} media={<img alt="Foto" />} />);
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getAllByRole("img").map((i) => i.getAttribute("alt"))).toEqual(["Foto"]);
    expect(screen.getByText("Suba")).toBeTruthy();
  });

  it("dice con palabras cuándo se publica desde lejos", () => {
    render(<Bubble post={{ ...post, mode: "remote" }} now={now} />);
    expect(screen.getByText("Publica desde lejos")).toBeTruthy();
  });

  it("el enlace abre la conversación, y borrar solo sale si se puede", () => {
    const actions = { onReply: vi.fn(), onRepost: vi.fn(), onLike: vi.fn() };
    const { rerender } = render(
      <Post post={post} now={now} href="#p/1" {...{ counts, actions }} />,
    );
    const link = screen.getByRole("link", { name: /^Abrir la conversación, / });
    expect(link.getAttribute("href")).toBe("#p/1");
    expect(screen.queryByRole("button", { name: "Borrar" })).toBeNull();
    const onRemove = vi.fn();
    rerender(<Bubble post={post} now={now} counts={counts} actions={{ ...actions, onRemove }} />);
    fireEvent.click(screen.getByRole("button", { name: "Borrar" }));
    expect(onRemove).toHaveBeenCalledOnce();
    expect(screen.queryByRole("button", { name: /^Republicar/ })).toBeNull();
  });

  it("cambia de idioma", () => {
    render(
      <I18nProvider locale="en">
        <Bubble post={{ ...post, mode: "remote" }} now={now} />
      </I18nProvider>,
    );
    expect(screen.getByText("Posting from afar")).toBeTruthy();
    expect(screen.getByRole("img", { name: "Level 2 of 3" })).toBeTruthy();
  });
});

describe("controles", () => {
  it("el selector ofrece las seis escalas y avisa de la elegida", () => {
    const onChange = vi.fn();
    render(<ScaleSelector scale="locality" onChange={onChange} />);
    expect(screen.getAllByRole("radio")).toHaveLength(6);
    expect(screen.getByRole<HTMLInputElement>("radio", { name: "Localidad" }).checked).toBe(true);
    fireEvent.click(screen.getByRole("radio", { name: "Global" }));
    expect(onChange).toHaveBeenCalledWith("global");
  });

  it("el selector y la barra solo enseñan lo que hay", () => {
    render(<ScaleSelector scale="city" scales={["city", "global"]} onChange={vi.fn()} />);
    expect(screen.getAllByRole("radio")).toHaveLength(2);
    render(<NavBar hrefs={{ home: "#inicio" }} onPost={vi.fn()} />);
    expect(screen.getAllByRole("link")).toHaveLength(1);
  });

  it("escoger un color conserva el modo, y al revés", () => {
    const onChange = vi.fn();
    render(<ThemePicker theme={{ palette: "maiz", mode: "dark" }} onChange={onChange} />);
    fireEvent.click(screen.getByRole("radio", { name: "Grafito" }));
    expect(onChange).toHaveBeenLastCalledWith({ palette: "grafito", mode: "dark" });
    fireEvent.click(screen.getByRole("radio", { name: "Claro" }));
    expect(onChange).toHaveBeenLastCalledWith({ palette: "maiz", mode: "light" });
  });

  it("aplicar el tema del equipo quita el modo fijo", () => {
    applyTheme({ palette: "mora", mode: "dark" });
    expect(document.documentElement.dataset).toMatchObject({ palette: "mora", mode: "dark" });
    applyTheme(DEFAULT_THEME);
    expect(document.documentElement.dataset["mode"]).toBeUndefined();
  });

  it("el campo se une a su nombre y a su error", () => {
    render(<TextField label="Código" error="No sirve" />);
    const field = screen.getByLabelText("Código");
    const description = field.getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(description)?.textContent).toBe("No sirve");
    expect(field.getAttribute("aria-invalid")).toBe("true");
  });

  it("la barra marca dónde estás", () => {
    const hrefs = { home: "/", search: "/buscar", notifications: "/avisos", profile: "/yo" };
    render(<NavBar current="search" hrefs={hrefs} onPost={vi.fn()} />);
    expect(screen.getByRole("link", { current: "page" }).getAttribute("href")).toBe("/buscar");
  });
});
