// Reglas comunes de ESLint para todo el TypeScript y JavaScript del repositorio.
// CLAUDE.md §6: modo estricto, sin `any`, sin criptografía en TypeScript (I-8).
import js from "@eslint/js";
import tseslint from "typescript-eslint";

/** Bibliotecas criptográficas prohibidas en TypeScript: la criptografía pasa por el núcleo WASM. */
const CRYPTO_LIBS = [
  "crypto",
  "node:crypto",
  "tweetnacl",
  "tweetnacl-util",
  "libsodium-wrappers",
  "libsodium-wrappers-sumo",
  "elliptic",
  "crypto-js",
  "jose",
  "@noble/*",
  "@scure/*",
  "@stablelib/*",
  "node-forge",
  "bcryptjs",
];

/** Atributos cuyo valor lee una persona. */
const TEXT_ATTRIBUTES =
  "JSXAttribute[name.name=/^(aria-(label|description|placeholder|roledescription|valuetext)|title|alt|placeholder|label|error)$/]";
const TEXT_MESSAGE = "Texto fijo en un componente: ponlo en @social/i18n, en español e inglés.";
const LITERALS = ":matches(Literal[value=/\\p{L}/u], TemplateLiteral)";
/** Lo que puede haber entre el JSX y el texto: `{a ? "Sí" : "No"}`, `{a && "Sí"}`, `{"Hola " + a}`. */
const BRANCH = ":matches(ConditionalExpression, LogicalExpression, BinaryExpression[operator='+'])";
/** Hasta tres, uno dentro de otro. */
const PATHS = [
  "",
  `${BRANCH} > `,
  `${BRANCH} > ${BRANCH} > `,
  `${BRANCH} > ${BRANCH} > ${BRANCH} > `,
];

/**
 * Ningún texto fijo en componentes (docs/12, F1-T16). No ve el texto que llega en una constante,
 * en una llamada o en una propiedad propia con otro nombre: eso queda a la revisión.
 */
const NO_FIXED_TEXT = [
  "JSXText[value=/\\p{L}/u]",
  `${TEXT_ATTRIBUTES} > ${LITERALS}`,
  ...PATHS.flatMap((path) => [
    `:matches(JSXElement, JSXFragment) > JSXExpressionContainer > ${path}${LITERALS}`,
    `${TEXT_ATTRIBUTES} > JSXExpressionContainer > ${path}${LITERALS}`,
  ]),
].map((selector) => ({ selector, message: TEXT_MESSAGE }));

export default [
  js.configs.recommended,
  ...tseslint.configs.strict,
  {
    rules: {
      "@typescript-eslint/no-explicit-any": "error",
      "no-console": ["error", { allow: ["warn", "error"] }],
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            {
              group: CRYPTO_LIBS,
              message:
                "Criptografía prohibida en TypeScript (I-8): usa @social/core (núcleo WASM).",
            },
          ],
        },
      ],
      "no-restricted-globals": [
        "error",
        {
          name: "crypto",
          message: "Criptografía prohibida en TypeScript (I-8): usa @social/core.",
        },
      ],
    },
  },
  {
    files: ["**/*.tsx"],
    ignores: ["**/test/**"],
    rules: { "no-restricted-syntax": ["error", ...NO_FIXED_TEXT] },
  },
  {
    // Los scripts de Node del repositorio informan por consola a propósito.
    files: ["scripts/**/*.mjs", ".githooks/*"],
    rules: { "no-console": "off" },
  },
];
