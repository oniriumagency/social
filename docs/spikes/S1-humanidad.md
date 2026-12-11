# Spike S1 — Prueba de humanidad (Colombia)

> Estado: **parcial.** Hecha la prueba real con un pasaporte del modelo anterior en un Android, y la primera revisión de proveedores y de Semaphore v4. Faltan la cédula, un pasaporte del modelo 2026, un segundo teléfono, las cifras oficiales, la revisión legal y los métodos sin NFC (§8). G0 decide si acepta este informe parcial.

**Pregunta (`12` F0-S1):** ¿se puede probar en Colombia que una cuenta es de un humano único, sin que el documento salga del teléfono, y con qué proveedor?

**Fuentes.** Las fechas de consulta van entre paréntesis. Lo que viene de una fuente secundaria se marca como tal. Ninguna afirmación de privacidad o de auditoría de un proveedor la hemos comprobado nosotros.

## 1. Prueba real con documentos (punto 6)

El responsable hizo la prueba con su propio pasaporte y anotó los resultados en la guía de G0. No se guardaron datos del documento ni capturas.

| Documento | Teléfono | ReadID Me (lectura del chip y autenticidad) | Tiempo de lectura | Self: generó la prueba | ZKPassport: generó la prueba | Notas |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| Pasaporte colombiano, modelo anterior | Android (OnePlus 10T Pro), NFC | Sí: leyó y validó | unos 3 s | Sí | Sí | ZKPassport tuvo problemas al verificar el rostro; la parte del documento funcionó. |

**Qué demuestra:** el chip del pasaporte colombiano del modelo anterior se lee con un Android corriente, su firma del emisor se valida, y los dos proveedores ZK principales aceptan los certificados de Colombia para ese modelo.

**Qué no demuestra:**

- El modelo 2026, que tiene otro fabricante y puede tener certificados nuevos (`05` §5.1).
- Un segundo teléfono, en especial un iPhone. No hay iPhone disponible.
- La cédula, en ninguno de sus formatos. El responsable la deja para después de G0.
- El tiempo de generación de cada prueba ZK. Solo se anotó el tiempo de lectura del chip con ReadID Me.

## 2. Proveedores de prueba ZK de documento (puntos 1 a 4)

| | ZKPassport | Self | Rarimo |
| :-- | :-- | :-- | :-- |
| Licencia | Apache-2.0 (`@zkpassport/sdk` 0.22.1 en npm, 2026-12-11) | MIT en npm (`@selfxyz/core` 1.2.0-beta.4, 2026-12-11); el repositorio sin licencia declarada según fuente secundaria | MIT (circuitos y contratos, fuente secundaria) |
| Auditoría | No encontramos ninguna publicada | Colaboración con zkSecurity citada en fuente secundaria; no revisada | Halborn publica una página de evaluación de `passport-zk-circuits`, sin fecha ni hallazgos visibles (2026-12-11) |
| Dónde se genera la prueba | En el teléfono (Noir/Barretenberg), con un probador en la nube opcional | El registro pasa por un servidor seguro (TEE) que recibe los datos del pasaporte cifrados; la revelación, en el teléfono | No explícito; el modo ligero delega la comprobación de la firma del emisor en verificadores de Rarimo |
| ¿Verificación en nuestro servidor sin cadena de bloques? (punto 2) | **Sí.** El SDK verifica la prueba en el servidor; también existe un servicio de verificación propio en TypeScript. La verificación en cadena es opcional | No en la ruta abierta: verifica contra un contrato en Celo. La ruta empresarial verifica el proveedor y avisa por webhook | No: el registro vive en su propia cadena |
| ¿Liga datos propios? (punto 3) | Sí: la prueba va atada a `domain` y `scope` | Sí: ámbito de la app en la revelación | Sí: `eventID` |
| Nullifier (punto 4) | Derivado de datos del chip (DG1, eContent, firma del SOD) y limitado al ámbito de la app; el modo `salted` añade un secreto de una función seudoaleatoria oblivia | Registro: hash de los atributos firmados, **global y público**. Revelación: secreto del usuario + ámbito | Hash del pasaporte, **global y guardado en cadena**; nullifier de consulta = secreto del usuario + evento |

Fuentes: documentación de ZKPassport (`docs.zkpassport.id`, 2026-12-11), página del verificador `zkpassport/zkpassport-proof-verifier` (copia del 2026-11-19), registro de npm (2026-12-11), página de Halborn (2026-12-11), y la comparación secundaria `andrevalenm/poh-aggregator`, `research/protocols/zk-passport-and-eid.md` (copia del 2026-11-19).

**Lectura para el proyecto:**

1. **ZKPassport es el único que cumple a la vez los tres pilares.** La prueba se hace en el teléfono, se verifica en nuestro servidor sin cadena de bloques y su identificador queda limitado al ámbito. Le falta una auditoría publicada: es el riesgo principal.
2. **Self y Rarimo publican un identificador global del pasaporte.** Cualquiera que tenga los datos del chip puede comprobar si ese pasaporte se registró. Self además envía los datos del pasaporte, cifrados, a su servidor. Los dos chocan con el pilar 3 e I-1 en su forma actual.
3. **El nullifier de todos es por documento, no por persona.** Quien tenga dos pasaportes válidos (por ejemplo, de dos países) obtiene dos identidades. Esto ya está previsto como riesgo aceptado en `05`; S1 lo confirma.

## 3. Semaphore v4 (punto 7)

| Medida | Valor | Fuente |
| :-- | :-- | :-- |
| Generación de prueba en navegador | de 0,17 s (1 miembro) a 0,40 s (2000 miembros) | Informe de HashCloak sobre Semaphore Noir, línea base Circom (MacBook Air M2, 2026-12-11) |
| Generación en Node | de 0,18 s a 0,39 s | Ídem |
| Verificación en Node | unos 9 ms | Ídem |
| Paquetes de JavaScript | `@semaphore-protocol/core` y `proof` 4.14.5, MIT | npm, 2026-12-11 |
| Verificación en Rust | `semaphore-protocol/semaphore-rs` implementa v4 (MIT, crate `semaphore-protocol` 0.1), sin auditoría ni medidas publicadas. El crate `semaphore-rs` de crates.io es otra cosa: la variante de Worldcoin | GitHub (copia del 2026-10-02) y crates.io (2026-12-11) |

**Pendiente:** medir nosotros en un teléfono de gama media, en Tauri y en la verificación en Rust. La implementación en Rust es joven; su uso pasa por `social-crypto` (I-8) y exige revisión antes de F2.

## 4. Inventario de documentos de Colombia (punto 5)

- **Pasaporte electrónico.** El modelo anterior funciona (§1). Del modelo 2026 no hay prueba.
- **Cifras.** No hay una cifra oficial de pasaportes electrónicos vigentes. Como referencia de volumen, la Cancillería informó 281.603 trámites de pasaporte en Bogotá y la red CADE entre enero y junio de 2026 (comunicado del 14 de julio de 2026). Hace falta una consulta formal para la cifra nacional.
- **Cédula digital.** Sin prueba ni respuesta de la Registraduría. Sigue vigente lo que dice `05` §5.1.

## 5. Restricciones legales (punto 8)

Sin revisar. Hace falta una opinión legal sobre la lectura del chip del pasaporte y de la cédula por una app privada, dentro del marco de protección de datos (`10` §6). Queda pendiente.

## 6. Métodos sin NFC (punto 9)

Sin revisar en este informe: app Cédula Digital, `doc-app` con Play Integrity y App Attest, y `cuenta` con correos firmados de bancos. Quedan pendientes.

## 7. Catálogo de métodos (punto 10)

No se publica todavía el catálogo de `spec/methods/`. Lo único confirmado es que el pasaporte del modelo anterior sirve para `chip`, fuerza fuerte, nivel 3, con ZKPassport. El resto del borrador de `05` §5 sigue sin confirmar.

## 8. Qué falta y recomendación provisional

**Falta para cerrar S1:**

1. Pasaporte del modelo 2026 (cualquier persona que acepte).
2. Un segundo teléfono, idealmente iPhone.
3. La cédula, en sus dos formatos.
4. Tiempos de la prueba ZK en el teléfono y de Semaphore en Tauri y Rust.
5. Derechos de petición a la Registraduría y a la Cancillería.
6. Revisión legal, métodos sin NFC y catálogo.
7. Comprobar que los circuitos de ZKPassport se pueden integrar dentro de la app de Social. Hoy su SDK abre la app de ZKPassport para generar la prueba, y la verificación debe ocurrir en Social, sin enviar al usuario a una app de terceros.

**Recomendación provisional (no es decisión):** tomar **ZKPassport** como candidato principal para `chip`, condicionado a encontrar o encargar una auditoría de sus circuitos antes de F2, y descartar en su forma actual las rutas que publican un identificador global (Self, Rarimo). El borrador de ADR se escribe cuando S1 cierre.
