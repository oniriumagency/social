# 11 - Repositorio, Entorno y CI

## 1. Requisitos de la máquina de desarrollo

El desarrollo principal ocurre en **Windows**. Todo debe funcionar igual en Windows, macOS y Linux.

| Herramienta | Uso |
| :-- | :-- |
| Git | Control de versiones |
| Rust (rustup, canal estable fijado en `rust-toolchain.toml`) | Núcleo, servicios, nodo |
| Destino `wasm32-unknown-unknown` y `wasm-pack` | Núcleo para web |
| Node.js LTS y pnpm (versión fijada en `package.json`) | Web e interfaz |
| Docker Desktop | PostgreSQL y almacenamiento S3 (SeaweedFS) en local |
| Requisitos de Tauri 2 para el sistema (WebView2 y herramientas de compilación de C++ en Windows) | Escritorio |
| `sqlx-cli`, `cargo-deny` | Base de datos y calidad (`pnpm bootstrap` instala `cargo-deny`) |
| `gitleaks` (opcional en local) | Escáner de secretos; CI lo ejecuta siempre |

Limitaciones a tener presentes:

- Compilar para iOS y macOS exige un Mac. Se cubre con CI en macOS hasta que haya uno.
- Las rutas con espacios y los finales de línea de Windows rompen scripts frágiles. Por eso no se usan scripts de shell.

## 2. Estructura del monorepo

```
social/
├── CLAUDE.md                  Reglas para Claude Code
├── ANTIGRAVITY.md             Reglas para Antigravity
├── README.md
├── SECURITY.md
├── .agents/rules/             Carga automática de reglas en Antigravity
├── .claude/                   Permisos y comandos de Claude Code
├── .github/                   CI, plantilla de PR, CODEOWNERS
├── Cargo.toml                 Workspace de Rust
├── package.json               Órdenes únicas del repositorio
├── pnpm-workspace.yaml
├── turbo.json
├── rust-toolchain.toml
├── deny.toml
├── docs/                      Esta documentación
├── spec/
│   ├── schemas/               Esquemas JSON de eventos (generados)
│   ├── vectors/               Vectores dorados
│   ├── methods/               Catálogo de métodos de verificación por país
│   └── openapi/               OpenAPI (generado)
├── crates/
│   ├── social-crypto/         Único punto de acceso a criptografía
│   ├── social-core/           Eventos, validación, llaves
│   ├── social-zones/          Catálogo y resolución de zonas
│   ├── social-media/          Limpieza y comprobación de imágenes
│   ├── social-core-wasm/      Enlaces WASM
│   ├── social-governor/       (F3) Gobernador de recursos
│   ├── social-link/           Canal local entre el administrador y el portero
│   ├── social-net/            Portero: red entre nodos con libp2p. Workspace y deny.toml propios (ADR-031)
│   └── social-storage/        (F3) Fragmentos, cifrado, auditorías
├── services/
│   ├── gateway/               (F1) Pasarela
│   ├── registry/              (F1) Lista pública de verificación, una copia por nodo
│   ├── coordinator/           (F3) Coordinador
│   └── ledger/                (F4) Ledger
├── apps/
│   ├── web/                   (F1) Next.js
│   ├── desktop/               (F1) Tauri + Vite
│   └── merchant/              (F4) Panel y TPV de comercios
├── packages/
│   ├── core/                  Envoltorio TypeScript del núcleo WASM
│   ├── app/                   Pantallas, estado, llamadas a la API, llaves del navegador
│   ├── ui/                    Componentes y sistema de diseño
│   ├── i18n/                  Textos (es, en)
│   └── config/                ESLint, TypeScript, Tailwind compartidos
├── tools/
│   ├── emergency-key/         Llaves de emergencia y de arranque de la lista, sin conexión (ADR-034, ADR-045)
│   ├── zone-pipeline/         Construcción del catálogo de zonas
│   └── xtask/                 Tareas de mantenimiento en Rust
├── data/zones/                Catálogo de zonas construido, con licencia ODbL (ADR-048)
├── third_party/               Copias de bibliotecas ajenas con cambios mínimos (ADR-041)
├── infra/
│   ├── compose/               Docker Compose para desarrollo
│   └── deploy/                Despliegue (F1)
└── scripts/                   Scripts de Node multiplataforma
```

**Reglas de dependencias entre paquetes**

```
apps/*  ─▶ packages/app ─▶ packages/ui
                │
                └────────▶ packages/core ─▶ social-core-wasm ─▶ social-core, social-zones, social-media ─▶ social-crypto
services/* ─▶ social-core, social-zones, social-media ─▶ social-crypto
```

1. Solo `social-crypto` importa crates criptográficos. `deny.toml` y una comprobación en CI lo hacen cumplir.
2. Ningún paquete de TypeScript importa una biblioteca criptográfica.
   `social-net` queda fuera del workspace y de esa regla (ADR-031): solo comparte `social-link`, que no tiene dependencias, y ningún paquete depende de él.
3. Los servicios no se importan entre sí. Se comunican por API.
4. `registry` y `ledger` no comparten crates de modelo de datos con `gateway`.
5. `apps/*` no contienen lógica de negocio: solo arranque, enrutado e integración con la plataforma.

## 3. Órdenes únicas

Definidas en el `package.json` raíz. Son las únicas que usan humanos, agentes y CI.

| Orden | Qué hace |
| :-- | :-- |
| `pnpm bootstrap` | Instala dependencias, `cargo-deny`, `wasm-bindgen-cli` (versión fijada) y Chromium para pruebas; compila en `packages/core/src/generated/` los dos módulos WASM, el núcleo y el de alta (ADR-043); prepara ganchos de git. |
| `pnpm dev:infra` | Levanta PostgreSQL y el almacenamiento S3 local (SeaweedFS) con Docker Compose. Acciones: `down`, `reset`, `status`. |
| `pnpm dev` | Arranca la pasarela y la web (`http://localhost:3000`) en modo desarrollo, con las variables de `.env`. Exige `DATABASE_URL` y el esquema al día. Para recorrer la bienvenida hace falta además un nodo con entrada (`docs/runbooks/nodo.md`) y las llaves de su red en las variables `NEXT_PUBLIC_SOCIAL_…`; sin ellas, la web dice que está cerrada. La web sola: `pnpm --filter @social/web dev`. |
| `pnpm dev:desktop` | Arranca la app de escritorio. |
| `pnpm fmt` | Formatea Rust y TypeScript. |
| `pnpm lint` | `cargo clippy` con avisos como errores, y ESLint. |
| `pnpm typecheck` | `cargo check` y `tsc`. |
| `pnpm test` | Pruebas unitarias y de integración de Rust y TypeScript. |
| `pnpm test:vectors` | Vectores dorados en nativo, en WASM sobre Node y en WASM dentro de Chromium (Playwright). También las llaves, el alta, la renovación y la zona de `packages/app` en Chromium, con una passkey y una ubicación simuladas; la de la zona falla si sale una coordenada. Después, la bienvenida entera con un nodo de mentira, los componentes y la web compilada. |
| `pnpm test:e2e` | Playwright. |
| `pnpm db:migrate` | Aplica las migraciones pendientes de `services/gateway/migrations` a la base de `DATABASE_URL` (`social-gateway migrate`). |
| `pnpm db:zones` | Carga en la base de `DATABASE_URL` el catálogo de `data/zones` (`social-gateway zones`), tras comprobar su huella. |
| `pnpm zones:fetch <ciudad>` / `pnpm zones:try <ciudad>` / `pnpm zones:build` | Descarga los límites de una ciudad de Overture Maps a `target/zones`; la construye y enseña el resumen sin escribir nada; reconstruye `data/zones` y su huella. Bogotá necesita además el `SECTOR.geojson` oficial, guardado como `target/zones/bogota.barrios.geojson`. |
| `pnpm db:prepare` | Regenera `services/gateway/.sqlx`, los datos con los que las macros de `sqlx` verifican las consultas al compilar sin base de datos (`SQLX_OFFLINE` en `.cargo/config.toml`). Aplica antes las migraciones a la base de `DATABASE_URL`. `pnpm db:prepare --check` falla si la caché no coincide con el código, y forma parte de `pnpm check:rust`. |
| `pnpm spec:gen` | Regenera `spec/schemas/` (esquemas JSON de la envoltura, de cada tipo y de cada clase de la lista, desde las tablas de `social-core`). También `spec/openapi/gateway.json`, desde las rutas de la pasarela; de ella salen al compilar los tipos de `packages/app`. `pnpm spec:check` comprueba que no hay diferencias y forma parte de `pnpm check`. |
| `pnpm vectors:gen` | Regenera `spec/vectors/` desde `social-core`. Cambiar un vector existente es un cambio de protocolo y exige ADR. |
| `pnpm fuzz` | Fuzzing con cargo-fuzz (nightly fijada en `fuzz/rust-toolchain.toml`, solo en `fuzz/`): `json_parse`, `event_parse`, `event_validate` (bytes crudos) y `event_build` (construye y firma eventos con las llaves de prueba para llegar a papeles, delegaciones y atestación), sembrados con todas las listas de los vectores dorados. Por defecto 60 s por objetivo; `pnpm fuzz <objetivo> <segundos>`. Compila para el triple anfitrión que da `rustc -vV` en `fuzz/`, no para el destino por defecto de cargo-fuzz, que en un binario precompilado puede ser musl. CI lo ejecuta cada noche y conserva el corpus. `pnpm check:fuzz` comprueba que los objetivos compilan con su `Cargo.lock`. |
| `pnpm spike:gobernador` | Sonda del spike S4 (`tools/governor-probe`): lee cada segundo batería, red medida, temperatura, CPU, memoria, disco libre y actividad del usuario, y escribe un informe de texto sin datos que identifiquen el equipo. `pnpm spike:gobernador <segundos> <archivo>`; por defecto 600 s. |
| `pnpm check:rules` | Verifica que `CLAUDE.md` y `ANTIGRAVITY.md` comparten el mismo bloque de reglas. |
| `pnpm check:rust` / `pnpm check:ts` | Formato, lint, tipos y pruebas de un solo lenguaje. Son los trabajos `rust` y `ts` de CI. `check:rust` necesita un PostgreSQL real en `DATABASE_URL` con un rol superusuario (`pnpm dev:infra` en local), porque las pruebas crean bases efímeras y comprueban que la contraseña usa SCRAM. Además aplica las migraciones a esa base. CI usa el PostgreSQL que traen las imágenes de Linux y Windows. |
| `pnpm check:net` | Formato, clippy y pruebas del portero, que tiene su propio `Cargo.lock`. Las pruebas arrancan el programa compilado y conectan varios en la misma máquina. Es el trabajo `net` de CI. |
| `pnpm check:supply` | `cargo-deny` del workspace y del portero, cada uno con su `deny.toml` (licencias, orígenes, crates prohibidos, avisos de RustSec), comparación de `third_party/` con lo publicado y `pnpm audit`. Falla con cualquier vulnerabilidad o crate sin mantenimiento, directo o transitivo (`unmaintained = "all"`); cada excepción en `ignore` de `deny.toml` lleva su justificación en `reason`. |
| `pnpm check:secrets` | gitleaks sobre todo el historial. En local se omite con un aviso si gitleaks no está instalado; en CI es obligatorio. |
| `pnpm check` | **Todo lo anterior que debe pasar antes de un PR:** fmt, lint, typecheck, test, vectors, spec sin cambios, reglas, dependencias y secretos. |

Si una orden no existe todavía, la tarea que la necesita la crea. No se inventan órdenes alternativas.

## 4. Git y revisiones

- **Rama principal:** `main`, protegida. Nadie empuja directo.
- **Ramas:** `tarea/<ID>-<descripcion-corta>`, por ejemplo `tarea/F1-T08-feed-por-zona`.
- **Commits:** Conventional Commits en español o inglés, con el ID de tarea: `feat(gateway): feed por zona (F1-T08)`.
- **Un PR por tarea.** Si una tarea necesita más de unas 600 líneas de cambio, se divide.
- **Plantilla de PR** con: tarea, qué cambia, cómo se probó, lista de seguridad, documentos actualizados.
- **CODEOWNERS:** las zonas sensibles (`10` §8) exigen aprobación del responsable humano.
- **Fusión:** por squash, con CI en verde y una aprobación humana.
- Prohibido: reescribir historia en `main`, saltarse ganchos, fusionar con CI en rojo.

## 5. Integración continua

GitHub Actions. Matriz en `ubuntu-latest` y `windows-latest`; `macos-latest` para compilar escritorio.

| Trabajo | Contenido |
| :-- | :-- |
| `rust` | fmt, clippy, pruebas con `cargo test`, vectores dorados y deriva de `spec/schemas/` y `spec/openapi/` (`pnpm check:rust`, que incluye `spec:check`) |
| `wasm` | Compilación del núcleo a WASM y vectores en nativo, Node y navegador (`pnpm test:vectors`) |
| `ts` | ESLint, tsc, Vitest |
| `e2e` | Playwright contra pasarela y base de datos efímeras |
| `supply-chain` | `cargo-deny` (incluye los avisos de RustSec que revisa `cargo-audit`) y auditoría de pnpm |
| `secrets` | Escáner de secretos sobre el diff y el historial |
| `rules` | `pnpm check:rules`; límites de arquitectura |
| `privacy` | Prueba de registros limpios y prueba de tráfico sin coordenadas |
| `net` | `pnpm check:net`, en Linux y Windows |
| `fuzz-build` | `pnpm check:fuzz`: los objetivos de `fuzz/` compilan y `fuzz/Cargo.lock` está al día |
| `fuzz` (programado) | Fuzzing nocturno de análisis y validación de eventos, de entradas de la lista y del canal con el portero. Las dependencias de `fuzz/` (`libfuzzer-sys`, con licencia NCSA, y sus dependencias de compilación) quedan fuera de `cargo deny`: son solo de pruebas, no entran en ningún binario distribuido y su grafo no comparte el del workspace |
| `desktop-build` | Compilación de Tauri en los tres sistemas |

Reglas:

1. CI ejecuta exactamente las mismas órdenes que el desarrollador.
2. Ninguna prueba se marca como omitida para pasar. Una prueba inestable se arregla o se abre una incidencia con responsable.
3. Las acciones de terceros se fijan por hash de commit.
4. Los secretos de CI no están disponibles para PR desde forks.

## 6. Publicación y distribución

| Elemento | Requisito | Fase |
| :-- | :-- | :-- |
| Web | Despliegue desde `main` a preproducción; producción con aprobación manual. | F1 |
| Servicios | Imágenes de contenedor con etiqueta por commit; migraciones compatibles hacia atrás. | F1 |
| Escritorio Windows | **Certificado de firma de código.** Sin él, Windows muestra avisos que frenan la adopción. Tiene costo y días de trámite. | F1 beta, obligatorio en F3 |
| Escritorio macOS | **Cuenta de desarrollador de Apple**, firma y notarización. | F3 |
| Escritorio Linux | AppImage y paquete deb. | F3 |
| Actualizaciones | Firmadas; la app verifica antes de instalar; la llave de firma está fuera de CI. | F3 |
| Móvil | Cuentas de desarrollador y revisión de tiendas. Revisar políticas sobre P2P, recompensas y verificación de identidad antes de construir. | F2 |
| Reproducibilidad | Mejor esfuerzo: versiones fijadas y procedimiento de compilación documentado. | F3 |

## 7. Entornos

| Entorno | Datos | Acceso |
| :-- | :-- | :-- |
| Local | Sintéticos, generados por semilla | Todos |
| CI | Efímeros | Automático |
| Preproducción | Sintéticos | Equipo |
| Producción | Reales | Mínimo, con registro de accesos |

- Los agentes **nunca** reciben credenciales de producción.
- La configuración llega por variables de entorno. `.env.example` documenta cada variable sin valores reales. La pasarela lee `SOCIAL_GATEWAY_BIND`, `SOCIAL_LOG`, `SOCIAL_LOG_FORMAT`, `SOCIAL_SHUTDOWN_GRACE_SECS`, `SOCIAL_DB_MAX_CONNECTIONS`, `SOCIAL_REGISTRY_KEYS` y `SOCIAL_OPERATOR_KEYS` (llaves públicas en hexadecimal separadas por comas, vacías por defecto) y `SOCIAL_REGISTRY_LEVELS` (ruta del archivo privado que escribe el servicio de la lista pública, `06` §11.9; vacía por defecto), `SOCIAL_MEDIA_DIR`, `SOCIAL_LIMITS` y `SOCIAL_TRUSTED_PROXIES` (`06` §8), que tienen valor por defecto, y `DATABASE_URL`, que es obligatoria y conserva el nombre que usan las macros y las pruebas de `sqlx`. Un valor inválido detiene el arranque con `E_CONFIG` sin repetir el valor, y los errores de conexión nunca muestran la URL: de la base solo se toma el código SQLSTATE. En un PostgreSQL de Windows, una contraseña errónea puede llegar como `E_DB_CONNECT` «error de red (ConnectionReset)», porque el servidor cierra antes de que el cliente lea el 28P01.
- El nodo de la lista (`social-node`) lee `SOCIAL_REGISTRY_DATABASE_URL` y las variables `SOCIAL_NODE_*`, descritas en `docs/runbooks/nodo.md`. Tampoco repite valores en sus errores.
- Existe un generador de datos sintéticos para la prueba de carga del feed, con su medición: `cargo run --release -p social-gateway --example feed_load -- seed 10000000` y después `-- measure`. Exige una base migrada, con el catálogo cargado y sin eventos; 10 millones de publicaciones ocupan unos 25 GB.
