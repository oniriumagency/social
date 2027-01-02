# Estado del Proyecto

**Este archivo es la memoria compartida entre sesiones y herramientas.** Todo agente lo lee al empezar y lo actualiza al elegir, entregar y cerrar una tarea. El detalle de cada tarea está en `docs/12-plan-de-desarrollo.md`.

- **Fase actual:** F1 — Core social (alfa cerrada por invitación). G0 aprobada el 2026-12-11 (`G0-informe.md`).
- **Siguiente compuerta:** G1
- **País del piloto:** Colombia. Ciudad: Bogotá (D-01, confirmada el 2026-11-24)
- **Última actualización:** 2027-01-02 (F1-T22, en revisión)

## Estados

`pendiente` · `en curso` · `en revisión` · `hecha` · `bloqueada`

## Bloqueos actuales

| Qué | Depende de |
| :-- | :-- |
| Spike S5 en Android, Apple, Linux y segundo dispositivo (no bloquea G0) | Un despliegue con HTTPS (decisión del responsable, 2026-11-26; `spikes/S5-llaves.md` §3.3) |
| Spike S2 parcial (aceptado en G0): conexión directa válida, QUIC, consumo del relevo y alternativas de transferencia de bloques (no bloquea F1) | Antes de cerrar el diseño de F3 (`spikes/S2-red.md` §6) |
| Spike S1 parcial (aceptado en G0): cédula, pasaporte 2026, segundo teléfono, cifras, legal, métodos sin NFC y catálogo (no bloquea F1) | Antes de F2 (`spikes/S1-humanidad.md` §8) |
| Abrir la alfa: licencia del catálogo de zonas (ODbL, CC BY 4.0 y su mezcla) | Consulta con el abogado (decisión del responsable, 2026-12-28; D-12, `07` §2) |
| Spike S4: macOS (no bloquea F1); la excepción de `mach` en `deny.toml` sigue hasta cerrarlo | F3 (decisión del responsable en G0) |
| Proveedor de prueba de documento: ZKPassport sin auditoría pública frente a ADR-003 | Decisión del responsable antes de F1-T31 (`15` D-23) |
| F1-T27 (preproducción): cifrado de la conexión con PostgreSQL, y rol de la pasarela con permiso para crear las particiones de `post_zones` | Decisión del responsable antes de F1-T27 (`15` D-24, ADR-025, `06` §9) |
| Trabajo sin tarea en `12`: generar OpenAPI desde el código, y límites y plazos de conexión del servidor de la pasarela (hallado en la revisión de F1-T01) | Asignarlo a una tarea antes de F1-T27 |

## F0 — Cimientos y spikes

| ID | Tarea | Estado | Herramienta | Rama o PR | Fecha |
| :-- | :-- | :-- | :-- | :-- | :-- |
| F0-T01 | Esqueleto del monorepo | hecha | Claude Code | `tarea/F0-T01-esqueleto-monorepo`, [#1](https://github.com/oniriumagency/social/pull/1) | 2026-11-24 |
| F0-T02 | Integración continua | hecha | Claude Code | `tarea/F0-T02-integracion-continua`, [#2](https://github.com/oniriumagency/social/pull/2) | 2026-11-24 |
| F0-T03 | Plantillas y gobierno | hecha | Claude Code | `tarea/F0-T03-plantillas-y-gobierno`, [#12](https://github.com/oniriumagency/social/pull/12) | 2026-11-24 |
| F0-T04 | Entorno local | hecha | Claude Code | `tarea/F0-T04-entorno-local`, [#4](https://github.com/oniriumagency/social/pull/4) | 2026-11-24 |
| F0-T05 | `social-crypto` | hecha | Claude Code | `tarea/F0-T05-social-crypto`, [#5](https://github.com/oniriumagency/social/pull/5) | 2026-11-24 |
| F0-T06 | `social-core`: envoltura de evento | hecha | Claude Code | `tarea/F0-T06-envoltura-evento`, [#6](https://github.com/oniriumagency/social/pull/6) | 2026-11-24 |
| F0-T07 | `social-core`: tipos y validación | hecha | Claude Code | `tarea/F0-T07-tipos-y-validacion`, [#7](https://github.com/oniriumagency/social/pull/7) | 2026-11-24 |
| F0-T08 | Núcleo en WASM | hecha | Claude Code | `tarea/F0-T08-nucleo-wasm`, [#8](https://github.com/oniriumagency/social/pull/8) | 2026-11-24 |
| F0-T09 | Esquemas y deriva | hecha | Claude Code | `tarea/F0-T09-esquemas-y-deriva`, [#9](https://github.com/oniriumagency/social/pull/9) | 2026-11-24 |
| F0-T10 | Fuzzing | hecha | Claude Code | `tarea/F0-T10-fuzzing`, [#10](https://github.com/oniriumagency/social/pull/10) | 2026-11-24 |
| F0-T11 | Comprobación de reglas de agentes | hecha | Claude Code | `tarea/F0-T11-reglas-en-ci`, [#3](https://github.com/oniriumagency/social/pull/3) | 2026-11-24 |
| F0-S1 | Spike: prueba de humanidad (Colombia) | hecha (parcial; aceptado en G0) | Claude Code | [#26](https://github.com/oniriumagency/social/pull/26) | 2026-12-11 |
| F0-S2 | Spike: red entre nodos | hecha (parcial; aceptado en G0) | Claude Code | [#21](https://github.com/oniriumagency/social/pull/21) | 2026-12-10 |
| F0-S3 | Spike: zonas | hecha | Claude Code | `tarea/F0-S3-zonas`, [#11](https://github.com/oniriumagency/social/pull/11) | 2026-11-24 |
| F0-S4 | Spike: gobernador | en curso (Windows hecho; Linux de escritorio parcial; macOS en F3 por decisión de G0; latencia de extremo a extremo sin medir) | Claude Code | [#23](https://github.com/oniriumagency/social/pull/23), [#24](https://github.com/oniriumagency/social/pull/24) | 2026-12-10 |
| F0-S5 | Spike: llaves | hecha (Windows; resto tras despliegue) | Claude Code | [#19](https://github.com/oniriumagency/social/pull/19), [#20](https://github.com/oniriumagency/social/pull/20) | 2026-11-26 |
| G0 | Compuerta | **aprobada el 2026-12-11** | Responsable | [`G0-informe.md`](G0-informe.md) | 2026-12-11 |

**Orden recomendado para empezar:** F0-T01, luego F0-T02 y F0-T04 en paralelo, luego F0-T05 → T06 → T07 → T08. Los spikes S1, S2, S4 y S5 pueden arrancar en cuanto exista F0-T01. S1 es el de mayor riesgo: conviene empezarlo cuanto antes.

## F1 — Core social (alfa cerrada por invitación)

| ID | Tarea | Estado | Herramienta | Rama o PR | Fecha |
| :-- | :-- | :-- | :-- | :-- | :-- |
| F1-T01 | Esqueleto de la pasarela | hecha | Claude Code | PR #28 | 2026-12-12 |
| F1-T02 | Base de datos | hecha | Claude Code | PR #29 | 2026-12-12 |
| F1-T03 | Ingesta | hecha | Claude Code | PR #30 | 2026-12-14 |
| F1-T04 | Protocolo de verificación descentralizada | hecha (el formato de la lista de emisores espera a D-23) | Claude Code | [#32](https://github.com/oniriumagency/social/pull/32), [#33](https://github.com/oniriumagency/social/pull/33), [#34](https://github.com/oniriumagency/social/pull/34) | 2026-12-26 |
| F1-T05 | Delegación de dispositivos | hecha | Claude Code | [#59](https://github.com/oniriumagency/social/pull/59) | 2026-12-30 |
| F1-T06 | Catálogo de zonas v0 | hecha | Claude Code | [#53](https://github.com/oniriumagency/social/pull/53), [#54](https://github.com/oniriumagency/social/pull/54) | 2026-12-29 |
| F1-T07 | `social-zones` | hecha | Claude Code | [#55](https://github.com/oniriumagency/social/pull/55) | 2026-12-29 |
| F1-T08 | Feed por zona | hecha | Claude Code | [#58](https://github.com/oniriumagency/social/pull/58) | 2026-12-30 |
| F1-T09 | Hilos, republicaciones y borrado | hecha | Claude Code | [#63](https://github.com/oniriumagency/social/pull/63) (ADR-055) | 2026-12-30 |
| F1-T10 | Seguimiento, reacciones y perfil | hecha | Claude Code | [#64](https://github.com/oniriumagency/social/pull/64) (ADR-056) | 2026-12-30 |
| F1-T11 | Niveles altos por puntuación | pendiente | | | |
| F1-T12 | Media v0 | hecha | Claude Code | [#60](https://github.com/oniriumagency/social/pull/60) (ADR-053) | 2026-12-30 |
| F1-T13 | Tiempo real | pendiente | | | |
| F1-T14 | Límites de frecuencia | hecha | Claude Code | PR #71 (ADR-063) | 2027-01-02 |
| F1-T15 | Moderación v0 | hecha | Claude Code | PR #68 (ADR-060), PR #69 (ADR-061), PR #70 (ADR-062) | 2027-01-02 |
| F1-T16 | Sistema de diseño | hecha | Claude Code | [#56](https://github.com/oniriumagency/social/pull/56) (ADR-049) | 2026-12-29 |
| F1-T17 | Cliente de API y estado | hecha | Claude Code | [PR 44](https://github.com/oniriumagency/social/pull/44) | 2026-12-26 |
| F1-T18 | Gestión de llaves en el cliente | hecha | Claude Code | [PR 45](https://github.com/oniriumagency/social/pull/45) | 2026-12-26 |
| F1-T19 | Web: bienvenida | hecha. Falta probar la ubicación en Firefox y Safari | Claude Code | [#57](https://github.com/oniriumagency/social/pull/57) (ADR-050) | 2026-12-29 |
| F1-T20 | Web: feed y composición | hecha | Claude Code | [#61](https://github.com/oniriumagency/social/pull/61) | 2026-12-30 |
| F1-T21 | Web: hilo, perfil y social | hecha | Claude Code | PR #65, #66 y #67 (ADR-057 a 059) | 2026-12-31 |
| F1-T22 | Web: endurecimiento | en revisión (parte 1, política de contenido y cabeceras, PR #72; parte 2, permiso y nivel comprobados en la app, PR #73; parte 3, páginas públicas) | Claude Code | `tarea/F1-T22-web-segura` (ADR-064) y `tarea/F1-T22-comprobar-nivel` (ADR-065) y `tarea/F1-T22-paginas-publicas` (ADR-066) | 2027-01-02 |
| F1-T23 | Escritorio: cáscara Tauri | pendiente | | | |
| F1-T24 | Observabilidad | pendiente | | | |
| F1-T25 | Pruebas de extremo a extremo | pendiente | | | |
| F1-T26 | Pruebas de carga | pendiente | | | |
| F1-T28 | Lista pública replicada | hecha. Las altas empiezan con F1-T29 | Claude Code | [#35](https://github.com/oniriumagency/social/pull/35) (ADR-034), [#36](https://github.com/oniriumagency/social/pull/36), [#37](https://github.com/oniriumagency/social/pull/37) (ADR-035), [#38](https://github.com/oniriumagency/social/pull/38) (ADR-036), [#39](https://github.com/oniriumagency/social/pull/39) (ADR-037), [#40](https://github.com/oniriumagency/social/pull/40) (ADR-038), [#41](https://github.com/oniriumagency/social/pull/41), [#42](https://github.com/oniriumagency/social/pull/42) (ADR-039), [#43](https://github.com/oniriumagency/social/pull/43) | 2026-12-26 |
| F1-T29 | Grupos y alta anónima | hecha. Nadie de fuera puede darse de alta hasta F1-T34 | Claude Code | [#46](https://github.com/oniriumagency/social/pull/46) (ADR-041), [#47](https://github.com/oniriumagency/social/pull/47) (ADR-042), [#48](https://github.com/oniriumagency/social/pull/48) (ADR-043), [#49](https://github.com/oniriumagency/social/pull/49) (ADR-044) | 2026-12-26 |
| F1-T30 | Invitaciones anónimas de la alfa | hecha. Las pantallas van en F1-T19 | Claude Code | [#50](https://github.com/oniriumagency/social/pull/50) (ADR-045), [#51](https://github.com/oniriumagency/social/pull/51) (ADR-046), [#52](https://github.com/oniriumagency/social/pull/52) (ADR-047) | 2026-12-27 |
| F1-T31 | Método `chip` | pendiente | | | |
| F1-T32 | Método `aval` | pendiente | | | |
| F1-T27 | Preproducción | pendiente | | | |
| F1-T33 | Revisión de seguridad de F1 | pendiente | | | |
| F1-T34 | Inscripción y alta por Tor | pendiente | | | |

## F2 a F5

Las tablas de estado de cada fase se añaden aquí cuando se aprueba la compuerta anterior.

## Traspasos

Notas de tareas que quedaron a medias. Formato:

```
### F0-T06 — 2026-12-01 — Claude Code
- Hecho:
- Falta:
- Probado:
- Preocupa:
```

### F0 (código) — 2026-11-24 — Claude Code
- Hecho: F0-T01 a T11 y el spike S3 fusionados en `main` (PR #1 a #12 y #14), con revisión independiente de los PR 5 a 10. CI en verde en Linux y Windows. El PR de prueba con fallo intencional (#13) quedó en rojo y se cerró sin fusionar.
- Hecho también (2026-11-24): protección de `main` activada por el responsable con un ruleset (PR obligatorio, 10 checks requeridos, incluido `fuzz-build`, sin bypass, sin force push ni borrado). Con esto se cumple el último criterio de F0-T02.
- Falta: dato oficial de barrios de IDECA y sus licencias para S3 (bloqueado por la red).
- Probado: bootstrap y check desde un clon limpio (T01); `pnpm dev:infra` con Docker real (T04); vectores en nativo, Node y Chromium (T08); fuzzing por objetivo sin fallos (T10).
- Preocupa: los spikes S1, S2, S4 y S5 necesitan dispositivos y redes reales.

### F0-T06 a F0-T10 — 2026-11-24 — Claude Code
- Hecho: revisión independiente de los PR 6 a 10 con todos los hallazgos requeridos corregidos. D-17 decidida: forma canónica obligatoria en el cable (`E_JSON_NOT_CANONICAL`).
- Falta (aplazado, no bloquea): sacar del WASM de producción el ejecutor y los generadores de vectores y las utilidades de prueba de `social_core::vectors` (hallazgo 6 del PR 6, 7 del PR 8); reglas de etiquetas `t` ligadas a la versión de Unicode (hallazgo 5 del PR 6); desempate de dos `device.grant` con el mismo `created_at` y regla escrita de a qué delegación afecta una revocación (para F1, hecho en F1-T05, ADR-052); afinar por papel las afirmaciones de `event_build`. El flujo nocturno `Fuzz` ya se probó de principio a fin (PR #15, run 45484629602).
- Preocupa: D-18 (revocación y eventos fechados antes) sigue abierta antes de F3.

## Historial de compuertas

| Compuerta | Fecha | Resultado | Informe |
| :-- | :-- | :-- | :-- |
| G0 | 2026-12-11 | Aprobada por el responsable. | [`G0-informe.md`](G0-informe.md) |
