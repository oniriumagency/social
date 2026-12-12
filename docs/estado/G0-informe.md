# Informe de la compuerta G0

> Estado: **aprobado** por el responsable el 2026-12-11 (§6). Lo preparó Claude Code el 2026-12-11 según `docs/13` §9.

## 1. Tareas de F0

| ID | Tarea | Estado | PR |
| :-- | :-- | :-- | :-- |
| F0-T01 | Esqueleto del monorepo | hecha | [#1](https://github.com/oniriumagency/social/pull/1) |
| F0-T02 | Integración continua | hecha | [#2](https://github.com/oniriumagency/social/pull/2) |
| F0-T03 | Plantillas y gobierno | hecha | [#12](https://github.com/oniriumagency/social/pull/12) |
| F0-T04 | Entorno local | hecha | [#4](https://github.com/oniriumagency/social/pull/4) |
| F0-T05 | `social-crypto` | hecha | [#5](https://github.com/oniriumagency/social/pull/5) |
| F0-T06 | `social-core`: envoltura de evento | hecha | [#6](https://github.com/oniriumagency/social/pull/6) |
| F0-T07 | `social-core`: tipos y validación | hecha | [#7](https://github.com/oniriumagency/social/pull/7) |
| F0-T08 | Núcleo en WASM | hecha | [#8](https://github.com/oniriumagency/social/pull/8) |
| F0-T09 | Esquemas y deriva | hecha | [#9](https://github.com/oniriumagency/social/pull/9) |
| F0-T10 | Fuzzing | hecha | [#10](https://github.com/oniriumagency/social/pull/10) |
| F0-T11 | Comprobación de reglas de agentes | hecha | [#3](https://github.com/oniriumagency/social/pull/3) |
| F0-S1 | Spike: prueba de humanidad | parcial, aceptado en G0 | [#26](https://github.com/oniriumagency/social/pull/26) |
| F0-S2 | Spike: red entre nodos | parcial, aceptado en G0 | [#21](https://github.com/oniriumagency/social/pull/21) |
| F0-S3 | Spike: zonas | hecha | [#11](https://github.com/oniriumagency/social/pull/11) |
| F0-S4 | Spike: gobernador | en curso: macOS pasa a F3 | [#23](https://github.com/oniriumagency/social/pull/23), [#24](https://github.com/oniriumagency/social/pull/24) |
| F0-S5 | Spike: llaves | hecha en Windows; el resto, tras el despliegue | [#19](https://github.com/oniriumagency/social/pull/19), [#20](https://github.com/oniriumagency/social/pull/20) |

## 2. Criterios de G0 (`docs/12`)

| Criterio | Estado | Evidencia |
| :-- | :-- | :-- |
| Los cinco informes revisados | **Cumplido.** Los cinco existen y pasaron por la revisión independiente. S1 y S2 son parciales y el responsable los aceptó así. S4 queda abierto solo para macOS, también por decisión suya | `docs/spikes/S1` a `S5`; PR 11, 19 a 21, 23, 24 y 26 |
| ADR confirmados o corregidos | **Cumplido.** El responsable confirmó ADR-001 a ADR-015 el 2026-12-11, con dos notas: ADR-003 queda ligado a D-23 (el proveedor de documento candidato no tiene auditoría pública) y ADR-005 a D-20 (la llave del nodo de libp2p). Las correcciones que trajeron los spikes van en ADR nuevos (022, 023 y 024) | `docs/adr/registro-de-decisiones.md` |
| D-01 a D-04 resueltas | **Cumplido.** Las cuatro están decididas desde el 2026-11-23 y el 2026-11-24 | `docs/15` |
| `05`, `07` y `08` actualizados con los resultados | **Cumplido** | `05` §5.1 (S1); `07` §2.1 (S3); `08` §2.1 (S4) y §3 (S2) |

**Decisiones del responsable en G0 (2026-12-11):** acepta S1 y S2 como parciales; la cédula se prueba después de G0; macOS se mide en F3; confirma ADR-001 a ADR-015; añade D-22 (verificación opcional y contribuyente).

## 3. Hallazgos de seguridad abiertos

- **Excepción de `mach` en `deny.toml`** (RUSTSEC-2020-0168, sin mantenimiento). Solo llega a través de la sonda de S4 y no se compila en ningún destino. Se retira al cerrar S4.
- **Proveedor de prueba de documento sin auditoría pública** (D-23). Además, ninguno de los tres proveedores revisados hace autenticación activa del chip (amenaza AD-11 de `04`).
- **libp2p y la invariante I-8** (D-20): criptografía propia, `ring` y su propia llave de nodo.

Ninguno afecta a F1. Las vulnerabilidades concretas, si las hubiera, no se describen en este archivo público.

## 4. Decisiones pendientes que bloquean la fase siguiente

Ninguna decisión pendiente bloquea el inicio de F1. Lo que sí bloquea tareas concretas de F1:

- **F1-T06 (catálogo de zonas):** falta el dato oficial de IDECA y DANE y la consulta de sus licencias con el abogado, incluida la ODbL del catálogo (`spikes/S3-zonas.md` §6; D-12).
- **F1-T18 (gestión de llaves en el cliente):** D-19 está decidida en su dirección, pero la vía técnica (B o A) sigue abierta hasta probar B en los navegadores (`15` D-19).
- **F1-T27 (preproducción):** D-13, proveedor de infraestructura.
- **G1 (alfa con usuarios reales):** D-09 (política de contenido), D-11 (entidad legal) y D-12 (presupuesto de auditoría y asesoría legal).

Bloquean fases posteriores: D-23 y lo pendiente de S1, antes de F2; D-20 y lo pendiente de S2, antes de F3.

## 5. Riesgos nuevos

1. **Viabilidad del método fuerte** (`docs/12`, bajo la tabla de F0). S1 mostró que el chip del pasaporte colombiano del modelo anterior funciona. Pero el único proveedor candidato no se puede adoptar hoy (ADR-003), y la cifra de pasaportes con chip sigue sin confirmar. Si no se resuelve antes de F2, el nivel 3 se retrasa, y con él los puntos de F4. No se abren los puntos a niveles inferiores para salir del paso.
2. **Barrios de Bogotá.** Los datos abiertos globales cubren el 1,7 %. Sin IDECA, la precisión por defecto es la localidad.
3. **Red entre nodos.** Ninguna biblioteca revisada encaja con I-8 sin coste: libp2p y iroh traen su propia criptografía, y quinn obliga a construir el atravesamiento de NAT. Lo decide D-20 antes de F3.
4. **Más cuentas de nivel 1** con la verificación diferida (D-22): sus límites tienen que funcionar bien desde F1.

## 6. Aprobación del responsable

**Aprobado.** Respuesta del responsable al informe, escrita en el chat del proyecto el 2026-12-11 a las 23:46 (hora de Bogotá): «Aprobado, procedamos». Antes pidió leer el informe, y recibió el enlace y un resumen. F1 empieza con esta aprobación.
