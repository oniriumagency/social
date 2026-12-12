# Spike S1 — Prueba de humanidad (Colombia)

> Estado: **parcial.** Hecha la prueba real con un pasaporte del modelo anterior en un Android, y la primera revisión de proveedores y de Semaphore v4. Faltan la cédula, un pasaporte del modelo 2026, un segundo teléfono, las cifras oficiales, la revisión legal y los métodos sin NFC (§8). El responsable lo aceptó como parcial en G0 (2026-12-11); lo pendiente se completa antes de F2. La cédula va después de G0.

**Pregunta (`12` F0-S1):** ¿se puede probar en Colombia que una cuenta es de un humano único, sin que el documento salga del teléfono, y con qué proveedor?

**Fuentes.** Cada sección lista sus fuentes con enlace y fecha de consulta. Lo que viene de la fuente secundaria se marca con [S]. Ninguna afirmación de privacidad o de seguridad de un proveedor la hemos comprobado nosotros.

## 1. Prueba real con documentos (punto 6)

El responsable hizo la prueba con un pasaporte colombiano del modelo anterior y anotó los resultados en la guía de G0. No se guardaron datos del documento ni capturas.

| Documento | Teléfono | ReadID Me (lectura del chip y autenticidad) | Tiempo de lectura | Self: generó la prueba | ZKPassport: generó la prueba | Notas |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| Pasaporte colombiano, modelo anterior | Android (OnePlus 10T Pro), NFC | Sí: leyó y validó | unos 3 s | Sí | Sí | ZKPassport no logró verificar el rostro; la parte del documento funcionó. |

**Qué demuestra:** el chip de **ese** pasaporte se lee con un Android corriente, ReadID Me valida su firma del emisor, y las apps de Self y de ZKPassport aceptan el certificado de firma con que se emitió y generan una prueba.

**Qué no demuestra:**

- Que valgan todos los certificados de firma de Colombia de ese modelo: es un solo pasaporte, es decir, un solo certificado.
- Que una prueba se verifique en un servidor nuestro: la generó la app del proveedor y no se verificó fuera de ella.
- Que se pueda generar dentro de Social (§8, punto 7).
- El modelo 2026, que tiene otro fabricante y puede tener certificados nuevos (`05` §5.1).
- Un segundo teléfono, en especial un iPhone. No hay iPhone disponible.
- La cédula, en ninguno de sus formatos. El responsable la deja para después de G0.
- El tiempo de generación de cada prueba ZK. Solo se anotó el tiempo de lectura del chip con ReadID Me.
- La comparación de rostro, que falló. Es justo la mitigación contra el uso de una copia de los datos del chip (§2.2).

## 2. Proveedores de prueba ZK de documento (puntos 1 a 4)

**Fuentes de esta sección** (fecha de consulta entre paréntesis):

- [P1] Documentación de ZKPassport, [docs.zkpassport.id](https://docs.zkpassport.id/getting-started/quick-start) (2026-12-11).
- [P2] Página del verificador de ZKPassport, [zkpassport/zkpassport-proof-verifier](https://github.com/zkpassport/zkpassport-proof-verifier) (versión en caché de la herramienta de consulta, del 2026-11-19).
- [P3] Registro de npm: `@zkpassport/sdk` 0.22.1 y `@selfxyz/core` 1.2.0-beta.4 (2026-12-11).
- [P4] Auditorías de Self por zkSecurity: [enero de 2025](https://reports.zksecurity.xyz/reports/celo-self-audit/) y [junio de 2025](https://reports.zksecurity.xyz/reports/celo-self-audit-2/) (2026-12-11).
- [P5] Página de Halborn sobre [los circuitos de Rarimo](https://www.halborn.com/audits/rarimo/passport-zk-circuits) (2026-12-11).
- [S] **Fuente secundaria:** comparación de un tercero, [`andrevalenm/poh-aggregator`, `research/protocols/zk-passport-and-eid.md`](https://github.com/andrevalenm/poh-aggregator/blob/main/research/protocols/zk-passport-and-eid.md). Leída en la versión en caché del 2026-11-19; el autor fecha sus comprobaciones en julio de 2026. No hemos comprobado nosotros lo que afirma.

### 2.1 Comparación

| | ZKPassport | Self | Rarimo |
| :-- | :-- | :-- | :-- |
| Licencia | Apache-2.0 [P3] | MIT en npm [P3]; repositorio sin licencia declarada [S] | MIT [S] |
| Auditoría pública | **Ninguna encontrada** [S]; tampoco en nuestra búsqueda | **Dos de zkSecurity** [P4]: enero de 2025 (6 hallazgos altos, entre ellos fallos de solidez en circuitos y en la atestación del TEE) y junio de 2025 (3 altos; el informe da dos por corregidos y uno en curso). No revisamos si cubren la versión actual | Halborn publica una evaluación [P5], sin fecha ni hallazgos en el texto de la página; el PDF no se ha leído |
| Dónde se genera la prueba | En el teléfono, con un probador en la nube opcional [S] | El registro pasa por un servidor seguro (TEE) que recibe los datos del pasaporte cifrados; la revelación, en el teléfono [S] | No explícito; el modo ligero delega la comprobación de la firma del emisor en verificadores de Rarimo [S] |
| ¿Verificación en nuestro servidor sin cadena de bloques? (punto 2) | **En parte.** La prueba se verifica en nuestro servidor, pero las raíces de certificados y de circuitos se comprueban contra un registro del proveedor en una cadena de bloques, leído por RPC [P2, P3]. El modo por defecto del SDK (`auto`) puede recurrir al servicio de ZKPassport; solo `local` lo evita [P2]. Para no depender de la cadena habría que replicar ese registro | No en la ruta abierta: verifica contra un contrato en Celo; la ruta empresarial la verifica el proveedor [S] | No: el registro vive en su propia cadena [S] |
| ¿Liga datos propios? (punto 3) | Sí: `domain` y `scope` [P1] | Sí: ámbito de la app [S] | Sí: `eventID` [S] |
| Nullifier (punto 4) | Por defecto, «sin sal»: limitado al ámbito, pero **lo puede recalcular quien tenga los datos completos del chip, incluido el Estado emisor** [S]. El modo con sal lo evita, pero depende de una red de servidores del proveedor (OPRF) de operador incierto [S] | Registro: hash de los atributos firmados, **global y público** [S]. Revelación: secreto del usuario + ámbito [S] | Hash del pasaporte, **global y guardado en cadena**; nullifier de consulta = secreto del usuario + evento [S] |
| Autenticación activa del chip | **No** [S] | **No** [S] | Sí, cuando el documento la trae; si no la trae, esa comprobación se da por superada [S] |
| Quién decide los emisores de confianza | Registro administrado por una sola firma, que se puede pausar [S] | Cualquiera puede añadir certificados; el contrato se puede actualizar [S] | Registro abierto: cualquiera añade un certificado si prueba que está en la lista de la OACI; en el modo ligero se confía en los verificadores de Rarimo [S] |

### 2.2 Riesgos comunes y de ZKPassport

1. **Sin autenticación activa, la prueba no distingue el documento de una copia de los datos de su chip** [S]. Es la amenaza AD-11 de `docs/04`. La mitigación de ZKPassport es la comparación de rostro, que **falló en nuestra prueba** (§1).
2. **El nullifier de todos es por documento, no por persona** [S]. Quien tenga dos pasaportes válidos obtiene dos identidades. Ya está previsto en `05`; S1 lo confirma.
3. **ZKPassport tiene identificadores de prueba («mock»)**, con el código de país `ZKR`, que el integrador debe rechazar [S].
4. **Ni ZKPassport ni Self tienen un camino de revocación documentado**: la prueba de un pasaporte robado vale hasta que vence. Rarimo sí tiene `revoke()` y `reissueIdentity()`, y la reemisión depende de la autenticación activa [S].

### 2.3 Lectura para el proyecto

1. **Ningún proveedor cumple hoy todo lo que pide el proyecto.**
   - **ZKPassport** es el que más se acerca: genera en el teléfono, no publica un identificador global, y verifica en nuestro servidor salvo la consulta al registro. Pero no tiene auditoría pública, su identificador por defecto lo puede recalcular el Estado emisor, y el registro de emisores lo controla una sola firma.
   - **Self** tiene auditorías públicas, pero publica un identificador global y envía los datos del pasaporte a su TEE.
   - **Rarimo** publica un identificador global en su propia cadena.
2. **ADR-003 decide:** «el spike S1 comprueba que cada uno tiene auditoría pública vigente; el que no la tenga no se adopta». Con esa regla, **ZKPassport no se puede adoptar hoy.** Las salidas son esperar o encargar una auditoría pública de sus circuitos, o cambiar la regla con un ADR. Esa decisión es del responsable.

## 3. Semaphore v4 (punto 7)

| Medida | Valor | Fuente |
| :-- | :-- | :-- |
| Generación de prueba en navegador | de 0,17 s (1 miembro) a 0,40 s (2000 miembros) | [Informe de HashCloak sobre Semaphore Noir](https://hashcloak.github.io/semaphore-noir-final-report/benchmarks.html), línea base Circom (MacBook Air M2, 2026-12-11) |
| Generación en Node | de 0,18 s a 0,39 s | Ídem |
| Verificación en Node | unos 9 ms | Ídem |
| Paquetes de JavaScript | `@semaphore-protocol/core` y `proof` 4.14.5, MIT | npm, 2026-12-11 |
| Verificación en Rust | `semaphore-protocol/semaphore-rs` implementa v4 (MIT, crate `semaphore-protocol` 0.1), sin auditoría ni medidas publicadas. El crate `semaphore-rs` de crates.io es otra cosa: la variante de Worldcoin | [GitHub](https://github.com/semaphore-protocol/semaphore-rs) (versión en caché del 2026-10-02) y crates.io (2026-12-11) |

**Escala.** Estas cifras llegan a 2000 miembros (profundidad 11) en un portátil. Los grupos de Social tendrán varios órdenes de magnitud más (profundidad cercana a 20 o más) y la prueba se generará en teléfonos, así que no sirven como estimación para Social.

**Pendiente:** medir nosotros en un teléfono de gama media, en Tauri y en la verificación en Rust. La implementación en Rust es joven; su uso pasa por `social-crypto` (I-8) y exige revisión antes de F2.

## 4. Inventario de documentos de Colombia (punto 5)

- **Pasaporte electrónico.** El modelo anterior funciona (§1). Del modelo 2026 no hay prueba.
- **Cifras.** No hay una cifra oficial de pasaportes electrónicos vigentes. Como referencia de volumen, la Cancillería informó 281.603 trámites de pasaporte en Bogotá y la red CADE entre enero y junio de 2026 ([comunicado del 14 de julio de 2026](https://cancilleria.gov.co/sala-de-prensa/noticias/cancilleria-realizo-mas-de-281000-pasaportes-en-las-oficinas-de-bogota-durante-el-primer-semestre-de-2026)). Hace falta una consulta formal para la cifra nacional.
- **Cédula digital.** Sin prueba ni respuesta de la Registraduría. Sigue vigente lo que dice `05` §5.1.

## 5. Restricciones legales (punto 8)

Sin revisar. Hace falta una opinión legal sobre la lectura del chip del pasaporte y de la cédula por una app privada, dentro del marco de protección de datos (`10` §6). Queda pendiente.

## 6. Métodos sin NFC (punto 9)

Sin revisar en este informe: app Cédula Digital, `doc-app` con Play Integrity y App Attest, y `cuenta` con correos firmados de bancos. Quedan pendientes.

## 7. Catálogo de métodos (punto 10)

No se publica todavía el catálogo de `spec/methods/`. Nada del borrador de `05` §5 queda confirmado. Lo único que se observó es que el chip de un pasaporte del modelo anterior se lee, y que las apps de dos proveedores generan una prueba con él (§1). Para dar `chip`, fuerza fuerte, nivel 3, falta verificar la prueba nosotros y cumplir ADR-003.

## 8. Qué falta y recomendación provisional

**Falta para cerrar S1:**

1. Pasaporte del modelo 2026 (cualquier persona que acepte).
2. Un segundo teléfono, idealmente iPhone.
3. La cédula, en sus dos formatos.
4. Tiempos de la prueba ZK en el teléfono y de Semaphore en Tauri y Rust.
5. Derechos de petición a la Registraduría y a la Cancillería.
6. Revisión legal, métodos sin NFC y catálogo.
7. Comprobar que la prueba se puede **generar** dentro de la app de Social con los circuitos del proveedor, y **verificar** en nuestro servidor. Hoy la genera la app de ZKPassport, y el usuario no debe tener que pasar por la app de un tercero.
8. ADR-003: buscar o encargar una auditoría pública de ZKPassport. Leer el PDF de Halborn sobre Rarimo y comprobar qué versión de Self cubren las auditorías de zkSecurity.
9. Decidir cómo tratar el registro de emisores en cadena: replicarlo o depender de él. Verificar en modo `local` y rechazar los identificadores de prueba.

**Recomendación provisional (no es decisión):** seguir estudiando **ZKPassport** como candidato para `chip`, porque es el que menos choca con los pilares. Con ADR-003 vigente **no se puede adoptar** mientras no tenga una auditoría pública. Antes de F2, el responsable elige entre conseguir esa auditoría o cambiar la regla con un ADR. Self y Rarimo quedan descartados en su forma actual, porque publican un identificador global. El borrador de ADR se escribe cuando S1 cierre.
