// Pone el color guardado antes de que se pinte la página. Hace lo mismo que `loadTheme` y
// `applyTheme` de @social/ui; `test/browser-web.mjs` comprueba que coinciden.
(function () {
  try {
    const saved = JSON.parse(localStorage.getItem("social.theme") ?? "null");
    const root = document.documentElement;
    if (/^[a-z]{1,16}$/.test(saved?.palette)) root.dataset.palette = saved.palette;
    if (saved?.mode === "light" || saved?.mode === "dark") root.dataset.mode = saved.mode;
  } catch {
    // Sin nada guardado, o sin permiso para leerlo, valen los colores de fábrica.
  }
})();
