# 15 - Decisiones Ejecutivas Pendientes

Decisiones que corresponden al responsable humano. Cada una tiene un **valor por defecto** con el que la documentación ya está escrita, para que el trabajo no se bloquee. Cuando se decida, se anota aquí la respuesta y la fecha, y se actualizan los documentos afectados.

| ID | Decisión | Por defecto | Bloquea | Estado |
| :-- | :-- | :-- | :-- | :-- |
| D-01 | País y ciudad del piloto | Colombia. Ciudad: Bogotá | S3 (la ciudad) | **Decidida el 2026-11-24** (país y ciudad) |
| D-02 | Cómo se prueba la humanidad | Varios métodos con niveles de confianza | — | **Decidida el 2026-11-23** |
| D-03 | Modelo económico de los puntos | A: descuento financiado por el comercio | F4-T00 | **Decidida el 2026-11-24** (A; se ratifica con el dictamen de F4-T00) |
| D-04 | Licencias | AGPL-3.0 para servicios, nodo y apps; Apache-2.0 para núcleo, especificación y SDK | F0-T03 | **Decidida el 2026-11-24** |
| D-05 | Edad mínima | 18 años | F2 | Pendiente |
| D-06 | Aceptar que la sanción máxima es temporal | Sí | F2 | Pendiente |
| D-07 | Revelar la nacionalidad en la inscripción | No | F2 | Pendiente |
| D-08 | Tope y precio de cuentas secundarias | 5 cuentas; precio por definir | F2-T15 | Pendiente |
| D-09 | Política de contenido | Mínimo legal más acoso y spam | G1 | Pendiente |
| D-10 | Nombre y marca definitivos | "Social" como nombre en clave | Lanzamiento público | Pendiente |
| D-11 | Entidad legal y jurisdicción | Sin definir. La ley colombiana de datos aplica aunque la entidad esté fuera (`10` §6.1) | G1 con usuarios reales | Pendiente |
| D-12 | Presupuesto para auditorías externas y asesoría legal | Sin definir. El abogado debe ejercer en Colombia. Antes de la alfa debe confirmar la licencia del catálogo de zonas (`07` §2) | G1, G2, G4 | Pendiente |
| D-13 | Proveedor de infraestructura | Contenedores, PostgreSQL gestionado y almacenamiento compatible con S3 sin costo de salida | F1-T27 | Pendiente |
| D-14 | Insignia de nivel visible y filtro por nivel | Visible, con filtro | F2-T10 | Pendiente |
| D-15 | Privilegios por nivel; en particular, si el nivel 2 puede ganar puntos | Solo nivel 3 gana puntos | F2-T10, F4 | Pendiente |
| D-16 | Política de retos: frecuencia, plazos y efecto en el puntaje | Valores de `05` §6.2 | F2-T24 | Pendiente de calibrar |
| D-17 | Exigir que los eventos viajen en su forma canónica exacta | Forma canónica obligatoria | — | **Decidida el 2026-11-24** |
| D-18 | Efecto de una revocación sobre eventos fechados antes de ella | La revocación vale desde su `created_at` (`06` §4) | F3 | Pendiente; propuesta del responsable el 2026-11-24 |
| D-19 | Llaves no extraíbles en web frente a I-8 (sin criptografía en TypeScript), incluida la llave raíz creada en web | La llave de dispositivo web es no extraíble y queda atada al navegador | F1-T18 | **Decidida el 2026-12-11** (dirección; la vía técnica, B o A, queda abierta hasta probar B en navegadores) |
| D-20 | Cómo encaja libp2p (criptografía propia, `ring`, `aws-lc-rs`) con I-8 y `deny.toml` | La sonda de S2 queda fuera del repositorio | F1-T28 | **Decidida el 2026-12-22** (libp2p en un programa aislado, opción D; ADR-031) |
| D-21 | Recuperación social con guardianes cuando se pierde todo | Guardianes de confianza (por ejemplo 2 de 3) | F2 | **Decidida el 2026-12-11** (añadir guardianes; el diseño y el papel del registro se fijan con ADR en F2) |
| D-22 | Verificación opcional al registrarse y cuenta de pago («Contribuyente») | Recordatorios sin premio; contribuyente como rol aparte del nivel, con pago no enlazado | F2 | **Decidida el 2026-12-11** (dirección; privilegios y cobro con ADR antes de implementarlos) |
| D-23 | Proveedor de prueba de documento sin auditoría pública (ZKPassport) frente a ADR-003 | Conseguir o encargar una auditoría pública | F1-T31 | Pendiente; hallazgo del spike S1 |
| D-24 | Cifrado de la conexión con PostgreSQL frente a I-8 (`sqlx` sin TLS) | Ninguna: hoy la pasarela conecta sin cifrar | F1-T27 | Pendiente; hallazgo de la revisión de F1-T02 (ADR-025) |
| D-25 | Qué atestación cuenta cuando dos están vigentes a la vez (solapadas) | La de `valid_from` más reciente | F1-T04 | **Decidida el 2026-12-13** (la más reciente; ADR-027) |
| D-26 | Si el aval puede dar nivel 3, y si el número de avalistas depende del nivel de quien pide | El aval da nivel 2 con 2 avalistas de nivel 3, como en `05` §3 | F1-T32 | Pendiente; propuesta del responsable del 2026-12-16 |
| D-27 | Cómo se mantiene privado a quién sigue cada quien cuando varios nodos compartan eventos | Ninguna: hoy lo protege la única pasarela (ADR-056) | F3 | Pendiente; hallazgo de F1-T10 |

---

## D-01. País y ciudad del piloto — DECIDIDA

**Decisión del responsable (2026-11-24):** el piloto es **Colombia** (ADR-019).

**Ciudad (decidida el 2026-11-24):** **Bogotá**. Es la ciudad del spike S3 y del catálogo de zonas v0.

**Qué implica** (detalle en `05` §5.1, `07` §2.1 y `10` §6):

- **Humanidad:** el pasaporte colombiano lleva chip y es la vía al nivel 3. La cédula, que es el documento que todo adulto tiene, entra por cámara dentro de la app y da nivel 2 como máximo. La mayoría empezará en los niveles 1 y 2.
- **Zonas:** barrio, localidad o comuna, y municipio, con datos del DANE y de los portales de datos abiertos de cada ciudad.
- **Legal:** Ley 1581 de 2012 de protección de datos, con la SIC como autoridad. La SIC cerró Worldcoin en Colombia por recoger biometría a cambio de una compensación; de ahí sale la regla de no premiar nunca la verificación.
- **Comercios:** los importes se manejan en pesos colombianos.

**Lo que sigue abierto y resuelve el spike S1:** cuántos adultos tienen pasaporte con chip; si el proveedor de prueba acepta los certificados del pasaporte colombiano, incluido el modelo de 2026; si la cédula digital tiene algún elemento verificable por terceros; y qué entidades sirven para el método `cuenta`.

## D-02. Cómo se prueba la humanidad — DECIDIDA

**Decisión del responsable (2026-11-23):** muchos dispositivos no tienen NFC, así que debe haber varias alternativas de registro, y un medidor interno de confianza según los métodos que el usuario haya añadido.

**Cómo quedó diseñado** (`05` §3–4, ADR-016):

- Siete métodos con fuerza fuerte, media o baja.
- Tres niveles. El nivel lo decide la fuerza del mejor método o combinación, no la cantidad.
- El medidor es interno; la cuenta solo muestra el nivel.
- Solo el nivel 3 significa humano único y da acceso a puntos.
- El chip se puede leer con un teléfono ajeno o en un punto de inscripción, así que no exige tener NFC propio.

**Consecuencia aceptada:** los niveles 1 y 2 son "humano probable". La promesa pública debe decirlo así.

## D-14. Insignia de nivel

Mostrar el nivel ayuda al lector a calibrar la confianza y motiva a subir de nivel. El riesgo es crear usuarios de primera y de segunda. Alternativa: no mostrarlo y usarlo solo para límites internos y peso en los feeds.

## D-15. Privilegios por nivel

La tabla de `05` §4 es el punto de partida. La pregunta de fondo es si el nivel 2 puede ganar puntos con un tope reducido. Abrirlo amplía la base de nodos remunerados; el riesgo es que las granjas ataquen el método medio más barato.

**En Colombia esta decisión pesa más**, porque el nivel 3 depende del pasaporte y la cédula solo llega al nivel 2. Si S1 muestra que pocos adultos tienen pasaporte con chip, quedarán pocos nodos remunerados. Recomendación: empezar solo con nivel 3, y revisar con la cifra de S1 y con los datos de los puntos de prueba de F3.

## D-03. Modelo económico de los puntos — DECIDIDA

**Decisión del responsable (2026-11-24):** modelo **A**, descuento financiado por el comercio. Cuando haya aliados comerciales, el canje en comercios será la ruta principal.

**Mientras no haya aliados:** la app dice que el nodo gana puntos y muestra el saldo, pero no anuncia al público en qué se pueden canjear. Como mucho se ofrecen ventajas digitales dentro de la propia app (por ejemplo, un emblema) que no le cuesten dinero al proyecto. Nada de esto adelanta fases: los puntos siguen sujetos a las compuertas G2, G3 y G4 y solo los gana el nivel 3 (I-14), y verificarse nunca da ventajas.

**Pendiente:** el dictamen legal de F4-T00 ratifica el modelo antes de abrir el canje. El modelo B (el proyecto paga al comercio) solo se reabre con dictamen favorable y ADR.

Ver `09` §7. El modelo A no mueve dinero del proyecto y tiene poco riesgo regulatorio. El modelo B exige fondos y posiblemente licencia.

## D-04. Licencias — DECIDIDA

**Decisión (2026-11-24):** AGPL-3.0-only en servicios, nodo y apps; Apache-2.0 en núcleo, especificación, SDK y herramientas. El reparto por carpeta está en `LICENSE` y cada paquete lo declara con su identificador SPDX. Los datos geográficos conservan su licencia (ODbL para OpenStreetMap, ver `docs/spikes/S3-zonas.md`).

Opciones que se consideraron:


- **AGPL-3.0** en servicios, nodo y apps: quien opere una versión modificada debe publicar sus cambios. Protege frente a forks cerrados.
- **Apache-2.0** en núcleo, especificación y SDK: facilita que terceros implementen el protocolo.
- Alternativa: todo Apache-2.0 o MIT, que maximiza la adopción y permite forks cerrados.

Debe decidirse antes del primer commit público.

## D-05. Edad mínima

18 años simplifica las obligaciones legales y la prueba ZK lo soporta. En Colombia coincide con la mayoría de edad y con la expedición de la cédula de ciudadanía. Bajarla exige análisis legal específico.

## D-06. Sanción máxima temporal

Ver `05` §12. Es consecuencia directa del pilar de privacidad. La alternativa de expulsión permanente exige guardar la relación documento-cuenta, lo que contradice "sin vínculo reversible con la identidad civil".

## D-07. Nacionalidad

No revelarla maximiza la privacidad. Revelarla puede ser obligatorio por sanciones internacionales o útil para limitar el lanzamiento a un país. Depende del dictamen legal.

## D-08. Cuentas secundarias

Tope sugerido de 5. El precio debe ser lo bastante alto para desincentivar la manipulación y lo bastante bajo para marcas y proyectos legítimos.

## D-09. Política de contenido

Qué se retira y con qué proceso. Debe existir antes de admitir invitados reales.

## D-16. Política de retos

Los valores de `05` §6.2 (frecuencias de 7, 30 y 120 días; plazo de 72 horas; +5, −5 y −15 puntos) son puntos de partida razonables, sin datos reales detrás. Se calibran en la beta: si los retos molestan a usuarios legítimos se espacian, y si no frenan a las granjas se intensifican en el tramo bajo.

## D-17. Forma canónica en el cable — DECIDIDA

**Decisión del responsable (2026-11-24):** se exige la forma canónica en el cable. Un evento cuyos bytes no son exactamente su JCS se rechaza con `E_JSON_NOT_CANONICAL` (ADR-020 punto 11, `06` §1 y §3). En sus palabras: tiene más sentido que las aplicaciones de terceros que quieran usar la red se acojan a sus normas.

**Contexto de la decisión.** Hoy un receptor acepta un evento con cualquier espaciado u orden de claves, porque el identificador se calcula sobre la forma canónica. Eso hace que el límite de 16 KiB dependa de cómo se serializó. Opciones: rechazar el evento si sus bytes no son exactamente su JCS (recomendada en la revisión de F0-T06: el límite queda inequívoco y nadie puede alterar el formato de un evento firmado), o medir el límite sobre la forma canónica. Cualquiera de las dos es una regla de protocolo: se añade a ADR-020, `06` §3 y los vectores.

## D-18. Revocación y eventos fechados antes

Hoy una revocación de dispositivo solo afecta a los eventos con `created_at` igual o posterior a ella, y `created_at` lo pone quien firma. El único freno a un evento fechado antes de la revocación es el reloj de la ingesta (paso 7), que nodos, indexadores y clientes no aplican. Hay que decidir antes de F3, cuando los nodos reenvían eventos sin pasar por la pasarela, cómo se trata ese caso (riesgo anotado en `04` §6).

**Ejemplo.** A alguien le roban el teléfono el lunes y revoca ese dispositivo el jueves. El viernes, quien tiene el teléfono firma una publicación y le pone fecha del martes. Como el martes la delegación seguía vigente, un nodo que reciba ese evento lo acepta. La pasarela lo rechaza por el reloj de la ingesta, pero un nodo que lo reenvía en F3 no tiene ese freno.

**Propuesta del responsable (2026-11-24).** Cuando la persona reporta el robo, indica desde cuándo perdió el teléfono (el lunes, en el ejemplo). La app le muestra toda la actividad firmada por ese dispositivo desde esa fecha hasta el reporte, y le deja decidir: borrar todo, borrar algunas publicaciones o conservarlas.

**Lo que esa pantalla resuelve y lo que no.** Resuelve lo que ya se publicó entre el lunes y el jueves: la persona lo ve y lo borra con `post.delete`. No resuelve el ejemplo del viernes: un evento firmado después del reporte con fecha anterior aparece cuando la persona ya revisó su actividad, y sigue siendo válido para los nodos. Para cerrarlo hace falta, además, una regla del protocolo. Opciones:

- **A. Solo la pantalla de revisión.** Simple, pero deja abierto el caso del viernes.
- **B. Revocación con fecha «desde».** `device.revoke` lleva la fecha que la persona indica al reportar (el lunes). Todo evento de ese dispositivo con `created_at` igual o posterior a esa fecha deja de ser válido, en la pasarela y en cualquier nodo, porque la regla solo depende de datos firmados. Lo que la persona quiera conservar de ese intervalo, la app lo vuelve a publicar desde su teléfono nuevo, marcado como «publicado originalmente el …». Cierra el caso del viernes; el costo es que lo conservado pierde sus respuestas y reacciones, porque cambia su identificador.
- **C. Ventana de llegada.** Se acepta un evento fechado antes de la revocación solo si llega pocas horas después de ella. Sirve en la pasarela, pero un nodo no sabe cuándo llegó un evento a otro nodo, así que no se puede aplicar igual en toda la red.

**Recomendación:** la pantalla de revisión del responsable más la opción B. La pantalla es la forma de decidir qué conservar y la fecha «desde» hace que esa decisión valga en toda la red. Cambia el protocolo (`06` §4, ADR, esquemas y vectores), así que se implementa con su tarea antes de F3, no ahora.

**Por resolver también (revisión de F1-T05).** `device.revoke` exige hoy que la cuenta tenga nivel, como cualquier otro evento (`06` §3, paso 6). Quien pierda el nivel no podría quitarle el permiso a un equipo perdido. Lo mismo pasa con `post.delete` (F1-T09): quien tenga el nivel vencido no puede borrar lo suyo hasta renovarlo. Hay que decidir si quedan exentos; cambiarlo pide ADR.

## D-19. Llaves no extraíbles en web frente a I-8 — DECIDIDA

**Decisión del responsable (2026-12-11):** en web la llave de dispositivo es **no extraíble y queda atada al navegador**. Cambiar de navegador equivale a un dispositivo nuevo: se crea otra llave y se autoriza desde otro dispositivo propio (QR), con la passkey sincronizada o con la frase. La llave raíz se crea, se respalda y después no se guarda en el navegador. La vía técnica (B o A, abajo) no la decidió: queda abierta hasta probar B en navegadores. La recomendación sigue siendo B; A cambia I-8 y exigiría una aprobación aparte (ADR-022).

**Cierre (2026-12-26):** vía B (ADR-040).

**Contexto previo a la decisión:**

`docs/10` §2 y `docs/05` §11 piden que en el navegador la llave sea no extraíble. Eso solo existe como `CryptoKey` de WebCrypto: una llave creada en el núcleo WASM vive en la memoria de la página y un script malicioso podría copiarla. Pero I-8 prohíbe la criptografía en TypeScript. El spike S5 midió que Chrome, Edge y Firefox en Windows crean, conservan y usan una llave Ed25519 de WebCrypto que no se puede exportar (`spikes/S5-llaves.md` §3.2); en otros sistemas no se ha medido. Hay que decidir antes de F1-T18.

**La llave raíz también está en juego.** F1 es primero web: F1-T19 crea la cuenta y la frase de recuperación en el navegador antes de que exista la app de escritorio (F1-T23). Esa llave raíz nace en web y tiene que poder copiarse al menos una vez, para la frase o la copia cifrada. Cada opción debe decir qué pasa con ella.

- **A. Excepción acotada a I-8 en TypeScript.** Un único módulo de `packages/core`, mínimo y revisado, crea, guarda y usa con WebCrypto la llave de dispositivo (Ed25519, no extraíble). Todo lo demás sigue en WASM. Llave raíz: se crea en WASM, se respalda (frase o copia) y después no se guarda en el navegador; solo queda la llave de dispositivo. Cambia la invariante y exige ADR, además de una regla para navegadores sin Ed25519 en WebCrypto.
- **B. WebCrypto llamado desde `social-crypto` compilado a WASM.** La revisión del spike hizo un prototipo fuera del repositorio (Rust con `web-sys`, ejecutado en Node 22): crea una llave Ed25519 no extraíble, firma, verifica, y la exportación de la privada se rechaza; la llave privada no entra en la memoria de WASM, Rust solo guarda el asa. La regla «sin criptografía en TypeScript» y su lint quedan como están. A cambio, `social-crypto` gana dependencias (`web-sys`, `js-sys`, `wasm-bindgen-futures`), que es zona sensible, y en web firma el navegador, no el crate auditado: exige ADR. Llave raíz: igual que en A. Falta probarlo en navegadores y con IndexedDB, y la misma regla para navegadores sin Ed25519.
- **C. Sin llave no extraíble en web.** La llave de dispositivo web se crea en WASM con caducidad corta. Cumple I-8 tal cual, pero un fallo de XSS puede copiar la llave y usarla hasta que caduque o se revoque. Llave raíz: igual que la de dispositivo, extraíble mientras viva en la web. Obliga a cambiar `docs/10` §2 punto 3, `docs/05` §11 y la fila «XSS y robo de llaves» de `docs/04`.
- **D. La web no firma.** Firma la app (escritorio o móvil) y la web solo lee o pide la firma por QR. Lo más seguro, pero la web queda muy limitada y F1 ya no podría ser primero web. Llave raíz: nunca existe en web. Obliga a cambiar los mismos documentos que C y el orden de F1.

En A y B, como la llave raíz deja de guardarse en el navegador, también cambian `docs/05` §11 («en web, llave no extraíble») y `docs/10` §2 punto 3, y un usuario solo web necesitará la frase para autorizar otro dispositivo.

**Recomendación:** B si se confirma en navegadores; si no, A. Las dos dan lo que el modelo de amenazas ya da por hecho (`04`, fila «XSS y robo de llaves»). B además deja la criptografía en `social-crypto`, que es el espíritu de I-8. Cualquiera de las dos cambia una invariante o una zona sensible, así que lo decide el responsable con ADR.


## D-20. libp2p frente a I-8 — DECIDIDA

`docs/08` §3 elige rust-libp2p para la red entre nodos. libp2p trae su propia criptografía de transporte: Noise (vía `snow`, que usa `ring`), y con QUIC `rustls` y `aws-lc-rs`, y en su grafo aparecen `ed25519-dalek`, `x25519-dalek`, `sha2` y `hkdf`. La lista de I-8 reserva esos crates a `social-crypto` (`spikes/S2-red.md` §5.1).

**Tamaño del choque.** Política actual del repositorio aplicada a libp2p 0.57.1 (resuelto el 2026-12-09):

| Combinación | `bans` | `advisories` | `licenses` |
| :-- | :-- | :-- | :-- |
| Como la sonda (TCP, Noise, QUIC, UPnP, DNS, relevo) | falla, 16 versiones de crates | falla: `paste` sin mantenimiento | falla: MPL-2.0 (`attohttpc`, vía `libp2p-upnp`) |
| TCP y Noise, sin QUIC ni UPnP | falla, 14 (con `ring`) | falla: `paste` | pasa |
| Solo QUIC | falla, 9 (con `ring` y `aws-lc-rs`) | falla: `paste` | pasa |

Choca, por tanto, con `bans`, con la decisión del 2026-11-26 de frenar todo crate sin mantenimiento y, si se usa UPnP, con la lista de licencias. Quien acepte libp2p hereda el mantenimiento de ese árbol: el `Cargo.lock` de la sonda, del 2026-11-26, ya tiene avisos publicados después.

**Dos puntos que toda opción debe resolver:**

- **Auditoría.** `snow`, la biblioteca de Noise de libp2p, declara no tener auditoría formal. ADR-003 exige auditoría pública vigente a lo que se adopta en identidad; el ADR de D-20 debe decir qué vara aplica a la criptografía de transporte.
- **La llave del nodo.** `libp2p-identity` genera la llave del nodo y firma con ella usando `ed25519-dalek` directamente. Es una de las tres identidades de ADR-005, no solo criptografía de transporte. Cada opción debe decir si esa llave la crea y la guarda `social-crypto`.

**Opciones:**

- **A. Excepción acotada:** `deny.toml` permite esos crates solo como dependencias de los crates de libp2p, con un ADR que fije el alcance en `bans`, `advisories` y `licenses`.
- **B. libp2p sin sus transportes cifrados:** imposible en la práctica; libp2p exige un transporte seguro.
- **C. Otra biblioteca de red** que use solo primitivas de `social-crypto`. Aún no se ha revisado ninguna candidata (pendiente de `spikes/S2-red.md` §6). Reescribiría `docs/08` §3.
- **D. Aislar la red:** el código de red vive en un espacio de trabajo o proceso propio, con su política de dependencias, como ya se hace con `fuzz/`, sin tocar la regla del espacio principal. Los eventos llegan al núcleo como bytes y se validan allí (I-9).

**Alternativas revisadas (2026-12-11):**

- **iroh 1.7.** Hace lo mismo que libp2p: conexión directa, relevo y atravesamiento de NAT. Exige `ring` (vía `noq-proto`), crea su propia llave de nodo y no encontramos auditoría pública. No resuelve el choque.
- **quinn 0.11 con rustls 0.23, sin proveedor criptográfico por defecto.** No arrastra `ring` ni `aws-lc-rs`, y rustls admite un proveedor criptográfico propio que `social-crypto` podría implementar (zona sensible). Cumple I-8, pero no trae atravesamiento de NAT ni relevo: habría que construirlos en F3.

Siguen abiertas A, C (con quinn: las reglas intactas, más trabajo en F3) y D. El responsable pidió no elegir todavía (2026-12-11).

**Decisión (2026-12-22):** la opción D para la alfa. El programa de red va aparte y el usuario ve una sola app. Ver ADR-031.

## D-21. Recuperación social con guardianes — DECIDIDA

**Decisión del responsable (2026-12-11):** se añade a la escalera de recuperación (`05` §11) un paso con **guardianes**: personas de confianza que el usuario elige (por ejemplo 2 de 3) y que, juntas, le ayudan a recuperar la cuenta cuando perdió todos sus dispositivos, la passkey y la frase. La decisión vino de la pregunta del responsable sobre si soporte podría recuperar una cuenta.

**Qué queda por diseñar (ADR en F2, antes de la tarea de recuperación):**

- **Mecanismo.** Dos vías: (a) los guardianes guardan partes cifradas de la copia de la llave raíz (reparto de secreto con una biblioteca auditada, vía `social-crypto`); (b) los guardianes firman una rotación de la llave raíz (`account.rotate`) que el protocolo acepta con k de n firmas. La (b) cambia el protocolo: ADR, `06`, esquemas y vectores.
- **Abuso.** Que los guardianes no puedan quedarse con la cuenta. Con (b) cabe el retraso de 72 horas cancelable por la llave antigua y el aviso a los dispositivos; con (a) los guardianes reconstruyen la llave y no hay evento que retrasar, así que hace falta otra salvaguarda.
- **Secreto de identidad.** Los guardianes devuelven la llave raíz, no el secreto de identidad, y `05` §8 lo exige para renovar cada época. Hay que decidir si también se respalda con los guardianes o si la recuperación termina en re-inscripción; de eso depende conservar seguidores e historial.
- **Papel del registro.** Hoy el protocolo acepta un `account.rotate` autorizado por el registro con una prueba del usuario (`06` §4, `05` §11). Hay que decidir si eso se mantiene, se limita o se quita; quitarlo es un cambio de protocolo.
- **Billetera.** La llave de billetera se recupera «igual que la llave raíz» (`05` §11): decidir si los guardianes la cubren, sin enlazar cuenta y billetera (I-5); se resuelve en F4 a más tardar.
- **Privacidad.** Quién es guardián de quién no debe publicarse ni enlazar cuentas con billeteras o nodos (I-5).
- **Requisitos del guardián.** Nivel mínimo, cuántos, cómo se cambian.

## D-22. Verificación opcional y contribuyente — DECIDIDA

**Decisión del responsable (2026-12-11):** para reducir la fricción, la verificación más allá del nivel 1 se puede omitir al registrarse y se recuerda de vez en cuando. Se añade una cuenta de pago mensual, «Contribuyente» (el nombre puede cambiar), con privilegios por definir. Tras la recomendación del coordinador, el contribuyente queda como **rol aparte del nivel**: pagar nunca sube la confianza, y el pago no se relaciona con la cuenta (`05` §4.1, ADR-024).

**Qué queda por definir (ADR antes de implementarlo):**

- Los privilegios, incluido si pagar puede quitar límites de una cuenta de nivel bajo (publicación, imágenes, peso en los feeds); billetera, puntos y aval quedan fuera por I-14. El responsable lo aplazó a este ADR (2026-12-11). La recomendación del autor es que no, porque esos límites frenan a las granjas.
- El precio.
- El cobro mensual sin enlazar los periodos entre sí. Los vales firmados a ciegas son la dirección de partida.
- Cobrar en la web sin cargar nada de terceros (I-6), y el pago en tiendas de apps, que pueden exigir su propio sistema.
- La marca pública de contribuyente, que es un cambio de protocolo (`06`, `spec/` y vectores).
- La frecuencia de los recordatorios y la revisión legal de su texto (`10` §6.1).
- El aspecto de la insignia.
- Añadir esta vía de ingresos a `01` §5.

## D-23. ZKPassport sin auditoría pública frente a ADR-003

El spike S1 (`spikes/S1-humanidad.md` §2) concluye que ZKPassport es el proveedor que menos choca con los pilares, pero no tiene auditoría pública. ADR-003 dice que lo que no la tenga no se adopta. Self tiene auditorías, pero publica un identificador global del pasaporte y envía los datos a su TEE.

El spike de F1-T04 (`spikes/F1-T04-bibliotecas.md` §2) añade que el motor de ZKPassport usa la curva BN254. No debe dar nivel 3 mientras no cambie, aunque se audite.

**Opciones:** (A) esperar a que ZKPassport publique una auditoría; (B) encargarla nosotros (presupuesto, D-12); (C) cambiar ADR-003 con un nuevo ADR, con el riesgo que eso supone; (D) otro proveedor que aparezca. Lo decide el responsable antes de F2.

## D-24. Cifrado de la conexión con PostgreSQL frente a I-8

La pasarela habla con PostgreSQL sin TLS (ADR-025). Las funciones de TLS de `sqlx` 0.9 traen OpenSSL (`tls-native-tls` en Linux) o `rustls` con `ring` o `aws-lc-rs`, y los tres están prohibidos en todo el grafo por `deny.toml`. Hoy no hay producción, así que no hay riesgo presente, pero F1-T27 (preproducción) lo necesita resuelto.

**Opciones:** (A) permitir `rustls` con un proveedor concreto como otra excepción acotada, con ADR; (B) `rustls` con un proveedor de criptografía que pase por `social-crypto`, si existe uno auditado (relacionado con D-20); (C) una topología en la que el tráfico no salga de una red privada o de un túnel cifrado gestionado por la plataforma, sin TLS en el proceso; (D) PostgreSQL en la misma máquina, por socket local. Lo decide el responsable antes de F1-T27.

## D-25. Atestaciones solapadas — DECIDIDA

**Decisión del responsable (2026-12-13):** cuenta la más reciente, es decir, la de `valid_from` mayor, aunque baje el nivel. Si dos empiezan en el mismo instante, cuenta la de nivel más bajo. Queda en `06` §3 (paso 6), en el núcleo y en los vectores dorados (ADR-027). Lo que sigue es el contexto con el que se decidió.

Una cuenta puede tener dos atestaciones vigentes al mismo tiempo: por ejemplo, una de nivel 1 que aún no vence y otra de nivel 2 emitida después. La validación universal (`docs/06` §3, paso 6) pide «una atestación vigente en `created_at`», pero no dice cuál cuenta si hay varias, y eso cambia el resultado: con la de nivel 1 una imagen se rechaza (`E_LEVEL_INSUFFICIENT`) y con la de nivel 2 se acepta. Todos los receptores (pasarela, nodos, clientes) deben elegir igual, así que es una regla del protocolo: exige ADR, `docs/06`, el núcleo y un vector dorado.

Hoy la pasarela usa la de `valid_from` más reciente (F1-T03), y la prueba `overlapping_attestations_use_the_most_recent_for_now` lo fija **de forma provisional**. El contexto de los vectores (`MemoryContext`) toma la primera de su lista, que no es una regla.

**Opciones:** (A) la de `valid_from` más reciente: la última emitida manda, aunque baje el nivel; (B) la de nivel más alto entre las vigentes; (C) prohibir el solape: una atestación nueva cierra la anterior y el registro no emite solapes. La decide el responsable antes de F1-T04, que proyecta `account.attest`.

---

## D-26. Fuerza del aval

El responsable propuso el 2026-12-16 que el aval pueda llevar al nivel 3 (cédula más aval, o 5 a 10 avalistas para quien no tiene otro método), porque hay personas sin pasaporte ni cédula, y que el número de avalistas dependa del nivel de quien pide (10 para quien no tiene ningún método, 5 para nivel 1, 2 para nivel 2).

- **Choque con el diseño.** El nivel 3 significa humano único y da acceso a puntos (`CLAUDE.md` §1). Un aval no garantiza unicidad: tres avales distintos pueden respaldar a la misma persona con tres identidades. Y el nivel lo decide la fuerza del mejor método, nunca la cantidad (I-14): más avalistas no hacen el método más fuerte.
- **Opciones.** A: el aval da nivel 2, con 2 avalistas de nivel 3 (diseño actual). B: el aval da nivel 3 bajo condiciones fuertes; exige cambiar el significado del nivel 3 y la invariante I-14 con ADR. C: un camino aparte para quien no tiene documento, con privilegios propios y sin puntos.
- **Recomendación.** A para la alfa; estudiar C con el diseño del aval.
- **Bloquea:** F1-T32.

## D-27. Seguidos y «me gusta» privados con varios nodos

`follow.set` y `reaction.set` son eventos firmados como los demás. Con una sola pasarela basta con que no los enseñe (ADR-056). Cuando los nodos compartan eventos (F3), cualquiera que tenga un nodo podría leerlos. Hay que decidir antes si no se replican, si viajan cifrados para su dueño o si pasan a ser públicos, y avisarlo a las personas si cambia. Cambiar el evento exige ADR.

## Registro de decisiones tomadas

| Fecha | ID | Decisión | Documentos actualizados |
| :-- | :-- | :-- | :-- |
| 2026-11-23 | D-02 | Varios métodos de verificación con niveles de confianza. Solo el nivel 3 significa humano único. | `01`, `02`, `03`, `04`, `05`, `06`, `07`, `09`, `12`, `14`, `16`, ADR-016, `CLAUDE.md`, `ANTIGRAVITY.md` |
| 2026-11-23 | — | El registro se adapta al dispositivo y al país del documento: nunca ofrece un método imposible. | `05` §5, `12`, `14`, ADR-017 |
| 2026-11-23 | — | Puntaje de confianza dinámico: sube al superar verificaciones, baja al fallarlas o ignorarlas. Las cuentas de puntaje bajo se vigilan más y reciben más verificaciones al azar. | `05` §6, `06`, `10`, `12`, `14`, ADR-018 |
| 2026-11-24 | D-01 | El piloto es Colombia. Ciudad por defecto: Bogotá, pendiente de confirmar. Verificarse nunca se premia. | `00`, `01`, `04`, `05` §5.1, `07` §2.1, `09`, `10` §6, `12`, `14`, `16`, ADR-019, `CLAUDE.md`, `ANTIGRAVITY.md` |
| 2026-11-24 | D-01 | Ciudad piloto confirmada: Bogotá. | `01`, `12`, `15`, ADR-019, `PROGRESO.md` |
| 2026-11-24 | D-04 | AGPL-3.0-only para servicios, nodo y apps; Apache-2.0 para núcleo, especificación, SDK y herramientas. | `03`, `15`, ADR-011, `LICENSE`, `README.md`, `PROGRESO.md` |
| 2026-11-24 | D-03 | Modelo A: descuento financiado por el comercio. Sin aliados, solo se muestra el saldo y ventajas digitales sin costo dentro de la app; se ratifica con el dictamen de F4-T00. | `09` §7, `15`, `PROGRESO.md` |
| 2026-11-24 | D-17 | Los eventos solo son válidos en su forma canónica JCS exacta (`E_JSON_NOT_CANONICAL`). | `06` §1 y §3, `15`, ADR-020, `spec/vectors/envelope.json`, `PROGRESO.md` |
| 2026-11-26 | — | El control de dependencias de Rust falla con cualquier crate sin mantenimiento, directo o transitivo (`unmaintained = "all"`). Cada excepción lleva su justificación escrita; la de `mach` (RUSTSEC-2020-0168) se retira al cerrar el spike S4. | `deny.toml`, `11`, `spikes/S4` |
| 2026-12-11 | D-19 | En web la llave de dispositivo es no extraíble y queda atada al navegador; cambiar de navegador es un dispositivo nuevo. La vía técnica queda abierta. | `05` §11, `10` §2, `15`, ADR-022 |
| 2026-12-11 | D-21 | Añadir recuperación social con guardianes (por ejemplo 2 de 3). Diseño con ADR en F2. | `05` §11, `12`, `15`, ADR-023 |
| 2026-12-11 | G0 | El responsable confirma ADR-001 a ADR-015; acepta como parciales los spikes S1 y S2; la cédula se prueba después de G0; macOS del gobernador se mide en F3. | `05` §5.1, `07` §2.1, `08` §2.1 y §3, ADR, `PROGRESO.md` |
| 2026-12-11 | D-22 | Verificación opcional al registrarse, con recordatorios sin premio; «Contribuyente» como rol de pago aparte del nivel, con pago no enlazado a la cuenta. | `05` §4.1, `15`, ADR-024 |
| 2026-12-13 | D-25 | Con dos atestaciones vigentes a la vez cuenta la de `valid_from` mayor; si empatan, la de nivel más bajo. | `06` §3 y §9, `15`, ADR-027, `spec/vectors/validation.json` |
| 2026-12-16 | Verificación | Verificación con pruebas públicas y lista replicada en los nodos, sin firmante; regla fija de desempate con 24 horas; completa desde la alfa; los métodos que no se comprueban en público, después. | `02`, `12`, `15`, ADR-028 |
| 2026-12-16 | Invitaciones | Invitación anónima como método de la alfa: nivel 1 permanente, nivel 2 de prueba 60 días, 10 códigos cada 30 días, código vence a 7 días, seguir a quien invitó como pregunta, inactividad a 90 días sin abrir la app; sin herencia de nivel; las cuentas de la alfa no caducan. | `12`, ADR-029 |
| 2026-12-22 | D-20 | libp2p en un programa aislado del núcleo, con una sola app para el usuario. | `15`, `12`, ADR-031 |
