# 06 - Protocolo y Modelo de Datos

Especificación normativa de la versión 1 del protocolo. Las palabras DEBE, NO DEBE y PUEDE tienen sentido de requisito. La implementación de referencia es `crates/social-core`. Si este documento y el código difieren, se detiene el trabajo y se resuelve con un ADR.

## 1. Convenciones

- Bytes en hexadecimal en minúsculas, sin prefijo.
- Tiempo en segundos Unix (entero).
- Texto en UTF-8, normalizado a NFC por el cliente antes de firmar.
- Números: solo enteros en el rango ±(2⁵³ − 1). Los decimales y `null` están prohibidos en cualquier evento. Un literal con forma de entero fuera de ese rango, aunque no quepa en 64 bits, es `E_JSON_INT_RANGE`; `-0` y todo literal con `.`, `e` o `E` es `E_JSON_FLOAT`.
- Forma en el cable: un evento viaja y se acepta solo en su forma canónica JCS exacta (sin espacios, claves en orden, sin escapes innecesarios ni nada detrás); si no, `E_JSON_NOT_CANONICAL` (D-17, ADR-020).
- JSON: sin claves repetidas en un objeto y como mucho 127 niveles de listas y objetos anidados, contando el objeto exterior (`MAX_DEPTH`); un nivel más es `E_JSON_INVALID`.
- Hash: SHA-256 para identificadores de evento. BLAKE3 para contenido binario.
- Firma: Ed25519 con verificación estricta: se rechazan firmas no canónicas (`s` no reducido, `R` no canónico) y llaves públicas con codificación no canónica, fuera de la curva, de orden pequeño o con componente de torsión (orden mixto). Lo comprueban los vectores de Wycheproof en `crates/social-crypto`.

## 2. Llaves

| Llave | Algoritmo | Uso |
| :-- | :-- | :-- |
| Raíz de cuenta | Ed25519 | Identifica la cuenta. Firma delegaciones, perfil y rotación. |
| Dispositivo | Ed25519 | Firma los eventos del día a día. |
| Registro | Ed25519 | Firma `account.presence`. No da niveles: eso lo hace la lista (§11). Su papel en la recuperación depende de D-21. |
| Testigo | Ed25519 | Confirma entradas de la lista (§11). No puede crear cuentas. |
| Arranque de invitaciones | Ed25519 | Firma las primeras invitaciones de la alfa (§11). |
| Invitación | Ed25519, de un solo uso | La recibe el invitado como código y firma con ella su inscripción (§11). |
| Billetera | Ed25519 | Firma intenciones de canje. |
| Nodo | Ed25519 (identificador de par libp2p) | Identidad en la red de nodos. |

La identidad pública de una cuenta es la llave pública raíz. Para mostrarla se usa Bech32 con prefijo `soc1`.

## 3. Evento

```json
{
  "v": 1,
  "id": "<sha256 hex>",
  "account": "<llave pública raíz, 32 bytes hex>",
  "signer": "<llave pública que firma, 32 bytes hex>",
  "created_at": 1790000000,
  "kind": "post.create",
  "tags": [["t", "vecinos"], ["p", "<llave pública mencionada>"]],
  "content": {
    "text": "Hola barrio #vecinos",
    "lang": "es",
    "zone": { "id": "z_3k9dq7m2x4pa", "mode": "home" }
  },
  "sig": "<firma Ed25519, 64 bytes hex>"
}
```

`tags` contiene solo referencias indexables: `t` (etiqueta, en minúsculas, de 1 a 64 caracteres, sin espacios) y `p` (cuenta mencionada, llave pública en hexadecimal). Cada etiqueta es una lista de exactamente dos cadenas. Máximo 16. Todo lo demás va en `content`.

`kind` son dos o más segmentos `[a-z][a-z0-9_]*` separados por puntos, de 64 bytes como máximo. `created_at` no es negativo. `content` es siempre un objeto. Los campos hexadecimales (`id`, `account`, `signer`, `sig`) tienen la longitud exacta y van en minúsculas.

**Cálculo**

1. `payload = JCS([v, account, signer, created_at, kind, tags, content])`, con JCS según RFC 8785.
2. `id = SHA-256(payload)`.
3. `sig = Ed25519.sign(llave_privada_de_signer, bytes(id))`.

**Validación.** Un receptor DEBE rechazar el evento si falla cualquiera de estos puntos, en este orden:

1. Tamaño total mayor a 16 KiB.
2. JSON fuera del subconjunto de §1 (claves repetidas, decimales, `null`, enteros fuera de rango, más de 127 niveles), bytes que no son la forma canónica del evento, campos desconocidos en la envoltura, esquema de la envoltura o de `kind` inválido, esquema o límites del contenido de un tipo conocido (§4), o `account` o `signer` que no son llaves públicas válidas.
3. `id` distinto del calculado.
4. `sig` inválida para `signer`.
5. `signer` distinto de `account` y sin `device.grant` vigente y no revocado que cubra `kind` en `created_at`.
6. `account` sin nivel en la lista pública en `created_at` (§11.6), salvo en los tipos que firman el registro o un operador, y en `device.grant`, `device.revoke` y `auth.request` de la cuenta de un operador (ADR-060), o con un nivel insuficiente para ese `kind` o ese contenido. Si hay varias entradas vigentes en `created_at`, cuenta la de `valid_from` mayor, aunque su nivel sea menor; si empatan, la de nivel más bajo (D-25, ADR-027).
7. Solo en la ingesta: `created_at` a más de 10 minutos del reloj del servidor.
8. Límites del tipo (§4) o de frecuencia (§8).

Los puntos 1 a 6 son **validación universal**: cliente, pasarela, indexador y nodo los aplican por igual. El punto 7 solo lo aplica quien ingesta. Quien firma aplica antes los puntos 1 a 4 a su propio evento: nunca se firma un evento que un receptor rechazaría (ADR-020).

## 4. Tipos de evento

| `kind` | Firma | Contenido | Notas |
| :-- | :-- | :-- | :-- |
| `account.presence` | Registro | `account`, `challenge`, `passed_at` | Resultado de una verificación adicional superada (`05` §6). |
| `auth.request` | Dispositivo o raíz | `purpose`, `nonce` | Efímero: autentica una petición privada. La pasarela exige la raíz para descartar reportes (ADR-062). No se guarda ni se reenvía. `created_at` a menos de 60 segundos. |
| `account.profile` | Raíz o dispositivo | `name` (≤ 50), `bio` (≤ 300), `avatar` (cid) | Reemplazable: vale el más reciente. |
| `account.rotate` | Raíz antigua, o registro | `new_account`, `effective_at` | Retraso de 72 horas como mínimo, hasta una hora fija (§11): 00, 06, 12 o 18 UTC. |
| `device.grant` | Raíz | `device`, `caps` (lista de `kind`), `expires_at`, `label` | Caducidad máxima de 90 días. |
| `device.revoke` | Raíz | `device` | Efecto inmediato. |
| `post.create` | Dispositivo | `text` (≤ 500 grafemas), `lang`, `zone` {`id`, `mode`}, `media` (≤ 4), `reply_to`, `root`, `quote` | `mode`: `home`, `live`, `remote`. |
| `post.delete` | Dispositivo | `target` | Lápida. Solo el autor. |
| `post.repost` | Dispositivo | `target` | |
| `reaction.set` | Dispositivo | `target`, `value` (`like` o vacío) | Reemplazable por par cuenta-objetivo. |
| `follow.set` | Dispositivo | `target_account`, `value` (booleano) | Reemplazable. |
| `report.create` | Dispositivo | `target`, `reason`, `note` (≤ 500) | No se propaga a otros usuarios. `target` es el `id` de una publicación o la llave de una cuenta; `reason`, un código de ADR-059. |
| `mod.action` | Operador | `target`, `action` (`hide`, `remove`, `suspend`, `block_media`, `restore`), `reason_code` | Público y auditable. Solo obliga a la pasarela que reconoce a ese operador. |

Reglas:

- **Esquema estricto.** En el contenido de un tipo conocido no se admiten campos que no estén en la tabla (`E_UNKNOWN_FIELD`): así ningún cliente puede colar datos no previstos, por ejemplo coordenadas (I-2). Los textos van en NFC (`E_TEXT_NOT_NFC`). Formatos: zona `z_` más 12 caracteres base32 de Crockford en minúsculas; `cid` `b3_` más 52 caracteres base32 (RFC 4648) en minúsculas, con los 4 bits sobrantes del último carácter a cero (termina en `a` o `q`), para que cada contenido tenga una sola escritura; `lang` BCP 47; `challenge` es ASCII imprimible (0x20 a 0x7e); `reason`, `reason_code` y `purpose` son códigos `[a-z][a-z0-9_]*` de hasta 32 bytes. `post.create` lleva `reply_to` y `root` juntos o ninguno, y texto o imágenes. `device.grant` lleva de 1 a 32 `caps` sin repetir y un `label` de hasta 50 caracteres; una cap no puede ser un tipo conocido que no firme un dispositivo (los de raíz, registro u operador). Las etiquetas `t` también van en NFC.
- **Límites del tipo** (longitudes, número de imágenes, 90 días de delegación, 72 horas de rotación) se comprueban junto con el esquema y fallan con `E_LIMIT_EXCEEDED`. Que una rotación empiece a una hora fija es parte del formato de `effective_at`: si no, falla con `E_SCHEMA` antes de mirar las 72 horas, también dentro de una entrada `rotate` (§11.3).
- **Orden con varios fallos.** Dentro del esquema del tipo se comprueban los campos en el orden de la tabla (cada uno: presencia, tipo, formato y límite), después los campos desconocidos y al final las reglas entre campos (plazos, `reply_to` con `root`, texto o imágenes). El primer fallo da el código; los vectores incluyen casos de fallo doble.
- **Quién firma (paso 5).** «Raíz» exige `signer == account`; «Dispositivo» exige un dispositivo delegado distinto de la raíz; «Raíz o dispositivo» acepta los dos; «Raíz antigua, o registro» acepta solo la raíz o una llave del registro, nunca un dispositivo; «Registro» y «Operador» exigen `signer == account` y una llave publicada del registro o de un operador, y no necesitan atestación de cuenta. `account.rotate` firmado por el registro es la rotación de recuperación. Un tipo desconocido lo puede firmar la raíz o un dispositivo cuya delegación lo cubra. Solo los papeles «Dispositivo» y «Raíz o dispositivo» consultan delegaciones. La delegación que cuenta es la vigente en `created_at`: la del `device.grant` más reciente anterior o igual a ese instante, de modo que renovar una delegación no invalida los eventos firmados con la anterior. Un `device.revoke` alcanza a todas las delegaciones de ese dispositivo con `created_at` anterior o igual al suyo; una posterior lo autoriza de nuevo. De dos `device.grant` del mismo dispositivo y el mismo segundo vale solo lo común: los tipos que dan los dos y la caducidad más temprana (ADR-052). Errores: `E_SIGNER_ROLE`, `E_DELEGATION_MISSING`, `E_DELEGATION_REVOKED` (evento con `created_at` igual o posterior a la revocación), `E_DELEGATION_EXPIRED`, `E_DELEGATION_SCOPE`.
- **Nivel (paso 6).** `E_ATTESTATION_MISSING` si la cuenta no tiene nivel en `created_at`: el código conserva el nombre que tenía antes de la lista; `E_LEVEL_INSUFFICIENT` si el nivel no alcanza para el contenido (nivel 1: sin imágenes ni avatar, `05` §4).
- **Moderación** (ADR-060). `hide` y `remove` llevan en `target` el `id` de una publicación; `remove` admite también el del `account.profile` vigente. `suspend` lleva la llave de una cuenta. `block_media` lleva los 32 bytes de la huella BLAKE3 de la imagen, los mismos de su `cid`. `restore` deshace `hide`, `suspend` o `block_media`; `remove` no se deshace. Del mismo `target` vale la acción de `created_at` mayor y, si empatan, la de `id` mayor. `reason_code` usa los códigos de los reportes (ADR-059).
- **Operador.** Su cuenta no tiene nivel. Firma `mod.action` con la raíz. Un dispositivo suyo solo puede firmar `auth.request`, para leer lo reportado: nunca una acción ni una publicación. Descartar reportes tampoco: ese `auth.request` lo firma la raíz (ADR-062).
- `account.attest` existió hasta F1-T29 y se retiró (ADR-044). Es un tipo desconocido más: nadie debe sacar de él un nivel.
- Los vectores dorados de `spec/vectors/validation.json` incluyen un caso por cada regla de rechazo.
- Los esquemas JSON de `spec/schemas/` se generan desde la misma tabla que usa la validación (`pnpm spec:gen`); lo que JSON Schema no puede expresar (grafemas, NFC, reglas entre campos) va en las claves `x-max-graphemes`, `x-nfc` y `x-rules`.
- **Reemplazables.** De `account.profile` vale uno por cuenta; de `reaction.set`, uno por cuenta y publicación; de `follow.set`, uno por par de cuentas; de `report.create`, uno por cuenta y cosa reportada. Vale el de `created_at` mayor y, si empatan, el de `id` mayor. La pasarela borra el evento reemplazado, y uno anterior que llega tarde se acepta sin guardarse (ADR-056).
- No hay edición en la versión 1. Corregir es borrar y volver a publicar.
- Un evento de tipo desconocido se guarda y se reenvía si pasa la validación universal, pero no se proyecta.
- Añadir un tipo o un campo exige ADR, actualizar este documento, los esquemas en `spec/` y los vectores dorados.

## 5. Borrado

1. `post.delete` borra una publicación o una republicación de la misma cuenta. Las pasarelas dejan de servirla y eliminan el contenido. Conservan el `id`, la cuenta, el dispositivo, el tipo y la hora, y el `post.delete`, que es la lápida: así el mismo evento no se puede volver a subir.
2. Las respuestas de otras personas se quedan. En el hueco se entrega la lápida, firmada por el autor, para distinguir lo que él borró de lo que una pasarela no enseña (ADR-055).
3. Las imágenes que ninguna otra publicación use dejan de servirse en el acto, y el archivo se borra un día después de subirse, o en la limpieza siguiente si ya pasó. En los nodos se borra su clave de contenido (`08` §5).
4. Borrar una publicación quita sus republicaciones y sus «me gusta». Borrar una republicación la deshace.
5. Los nodos y terceros que cumplan el protocolo DEBEN respetar las lápidas. No se puede garantizar el borrado en copias de terceros que no cumplan; la interfaz lo dice con claridad.

### 5.1. Ocultar y retirar

1. **Ocultar** deja de servir una publicación en los feeds, las conversaciones, las cuentas y por su `id`. Tampoco se sirven sus imágenes, si nadie más las usa. No se le puede responder, reaccionar ni republicar. Su autor la puede borrar.
2. **Retirar** elimina el contenido igual que un borrado (puntos 1, 3 y 4), con el `mod.action` en lugar de la lápida.
3. En el hueco de una conversación se entrega el `mod.action`, con su motivo: se distingue de lo que borró el autor.

## 6. API de la pasarela (v1)

Sin sesiones ni cookies. Toda escritura es un evento firmado. Las lecturas de contenido público no exigen autenticación.

| Método y ruta | Función |
| :-- | :-- |
| `POST /v1/events` | Ingesta de un evento. Idempotente por `id`. |
| `GET /v1/events/{id}` | Un evento. |
| `GET /v1/events/{id}/thread?cursor=` | La conversación de una publicación. |
| `GET /v1/feed?zone={id}&cursor=&limit=` | Feed de una zona, de cualquier nivel. |
| `GET /v1/feed/following?cursor=&limit=` | Lo que publican y republican las cuentas seguidas. Solo para su dueño. |
| `GET /v1/following` | A quién sigue la cuenta. Solo para su dueño. |
| `GET /v1/mine` | Lo que le gusta a la cuenta y lo que ha republicado: lo más reciente, hasta 1000 de cada. Solo para su dueño. |
| `GET /v1/accounts/{pk}` | Perfil, nivel y número de seguidores. Nunca el puntaje ni quiénes la siguen. |
| `POST /v1/accounts/status` | Estado privado de la propia cuenta: tramo de puntaje, retos pendientes, pausa y motivo por categoría. El cuerpo es un evento `auth.request` firmado. |
| `GET /v1/accounts/{pk}/events?cursor=&limit=` | Publicaciones y republicaciones de una cuenta. |
| `GET /v1/accounts/{pk}/devices?cursor=&limit=` | Permisos de los dispositivos de una cuenta. |
| `GET /v1/zones/open` | Todas las zonas en las que se puede publicar (`07` R5). |
| `GET /v1/zones/{id}` | Zona, ancestros e intervalo de actividad. |
| `GET /v1/zones/packs/{catalog}/{celda_h3}.bin` | Paquete de catálogo (estático, por CDN). |
| `PUT /v1/media/{cid}` | Sube una imagen; se revisa antes de guardarla (§7). |
| `GET /v1/media/{cid}` | Una imagen que usa alguna publicación o perfil. |
| `GET /v1/moderation/reports` | Lo reportado sin atender. Solo para operadores. |
| `DELETE /v1/moderation/reports/{target}` | Descarta los reportes sobre algo. Solo para operadores, con la llave raíz. |
| `GET /v1/moderation/actions?cursor=&limit=` | Lo oculto, suspendido y bloqueado ahora. Solo para operadores. |
| `GET /v1/stream` (WebSocket) | Suscripción a zonas e hilos. |
| `GET /v1/info` | Versión de protocolo, llaves del registro, límites, versión de catálogo. |

- **Paginación:** por cursor opaco que codifica `(created_at, id)`. Nunca por desplazamiento.
- **Errores:** `{ "error": { "code": "E_SIG_INVALID", "message": "..." } }` con códigos estables enumerados en `social-core` (`ErrorCode`). Envoltura (pasos 1 a 4): `E_EVENT_TOO_LARGE`, `E_JSON_INVALID`, `E_JSON_DUPLICATE_KEY`, `E_JSON_FLOAT`, `E_JSON_NULL`, `E_JSON_INT_RANGE`, `E_JSON_NOT_CANONICAL`, `E_SCHEMA`, `E_UNKNOWN_FIELD`, `E_VERSION_UNSUPPORTED`, `E_PUBKEY_INVALID`, `E_ID_MISMATCH`, `E_SIG_INVALID`. Lista (§11): `E_ENTRY_TOO_LARGE`, `E_ENTRY_WINDOW`, `E_WITNESS_SET_UNKNOWN`, `E_WITNESS_QUORUM`, `E_WITNESS_SET_SUCCESSOR`, `E_CUT_CONTINUITY`, `E_CUT_GROUP`, `E_CUT_TOO_SMALL`, `E_CUT_STALE`. Invitaciones (§11.11): `E_INVITE_CODE`. Lista, reglas que necesitan la lista entera (`social-registry`, `RuleCode`): `E_PROOF_UNAVAILABLE`, `E_PROOF_MISSING`, `E_PROOF_INVALID`, `E_LIST_INCOMPLETE`, `E_CODE_USED`, `E_KEY_INACTIVE`, `E_ROTATION_REJECTED`, `E_RENEWAL_ORDER`, `E_EPOCH_ORDER`, `E_NOT_WITNESS`, `E_CLASS_NOT_ACCEPTED`, `E_WITNESS_SET_RETIRED`, `E_DIGEST_MISMATCH`.
- **Códigos propios de la pasarela** (no son de la validación universal): `E_NOT_FOUND` (404, la ruta no existe, o el evento no está o se borró), `E_METHOD_NOT_ALLOWED` (405), `E_INTERNAL` (500, sin detalle en la respuesta), `E_CLOCK_SKEW` (400, paso 7: `created_at` a más de 10 minutos del reloj) y `E_KIND_NOT_ACCEPTED` (400, `auth.request`, que no se guarda ni se reenvía). Los códigos del núcleo salen con 400, salvo `E_EVENT_TOO_LARGE`, que sale con 413 (confirmado en F1-T03 con todos los vectores dorados por HTTP). Ningún código propio coincide con uno del núcleo, y una prueba lo comprueba. `E_LEVEL_UNAVAILABLE` (503): no se pudo consultar la lista pública (§11.9) y sin ella el evento no tiene nivel suficiente; vale reintentar con el mismo evento. `E_ZONE_UNKNOWN` (400): la zona de la publicación no está en el catálogo de esta pasarela. `E_QUERY_INVALID` (400): faltan parámetros de una consulta o no se entienden; el mensaje no los repite.
- **`POST /v1/events`** (F1-T03). El cuerpo son los bytes canónicos del evento. Se lee como mucho un byte más que el límite; un cuerpo que se corta a medias da `E_JSON_INVALID` (400), no `E_EVENT_TOO_LARGE`. Orden: validación universal (pasos 1 a 6 y límites del tipo), primero solo con las llaves y, si falla en los pasos 5 o 6, otra vez con las delegaciones y atestaciones vigentes en `created_at` (ADR-026); paso 7; tipos efímeros. Responde `201` con `{"id": "..."}` si el evento es nuevo y `200` con el mismo cuerpo si ya estaba. Después, los límites de frecuencia (paso 8, §8): `E_RATE_LIMITED` (429), con `Retry-After`. Las llaves del registro y de los operadores salen de la configuración (`SOCIAL_REGISTRY_KEYS`, `SOCIAL_OPERATOR_KEYS`).
- **Códigos de las imágenes** (F1-T12, §7): `E_AUTH_INVALID` (401, el permiso falta o no es para lo que se pide), `E_MEDIA_FORMAT`, `E_MEDIA_CORRUPT`, `E_MEDIA_TOO_LARGE`, `E_MEDIA_DIMENSIONS` y `E_MEDIA_METADATA` (la imagen no cumple §7), `E_MEDIA_MISMATCH` (400, los bytes no son los de ese `cid`), `E_MEDIA_MISSING` (400, la publicación usa una imagen que no se ha subido) `E_MEDIA_UNAVAILABLE` (503) y `E_MEDIA_BUSY` (503, hay demasiadas subidas a la vez; vale reintentar).
- **`GET /v1/events/{id}`** (F1-T17) devuelve los bytes exactos que se recibieron. Un evento con lápida (§5) ya no se sirve. Tampoco `follow.set`, `reaction.set` ni `report.create`: su `id` se puede adivinar probando fechas, y así cualquiera sabría a quién sigue o qué le gusta a una cuenta.
- **`GET /v1/events/{id}/thread`** (F1-T09) devuelve la conversación entera, se pregunte por la publicación que se pregunte. `path`: el camino desde la primera hasta la pedida, ella incluida; si es largo, la primera y las 6 más cercanas; vacío en las páginas siguientes. `replies`: todas las respuestas, de la más vieja a la más nueva, con el mismo cursor, `limit` y tamaño máximo que el feed. `deleted`: los `post.delete` de lo que falta en esa página, es decir, de la pedida, de la primera o de aquello a lo que alguien responde. De una respuesta borrada ya no se sabe en qué conversación estaba: solo se da su lápida. El camino y las respuestas suman como mucho 256 KiB, y las lápidas, 64 KiB.
- **`posts` y `authors`** (F1-T10) acompañan a las publicaciones del feed, de una conversación, de una cuenta y de los seguidos. `posts`: de cada una, el nivel de la cuenta al publicarla (la app no usa este, sino el que demuestran los comprobantes), las respuestas directas, las cuentas que la republicaron y los «me gusta». `authors`: los `account.profile` firmados de quienes las escribieron, hasta 128 KiB; el que falte se pide aparte. Los contadores no van firmados: son lo que dice la pasarela.
- **`GET /v1/accounts/{pk}`** (F1-T10) devuelve `profile` (el evento firmado, ausente si no hay), `level` (el de ahora, ausente si no tiene; es informativo, la app se guía por `proofs`) y `followers`. Da `E_NOT_FOUND` si la cuenta no tiene nivel ni ha escrito nada, y `E_LEVEL_UNAVAILABLE` si no se pudo consultar la lista. `/events` y `/v1/feed/following` devuelven `events`, sin respuestas; `reposted`, las publicaciones que citan sus republicaciones; `posts`, `authors` y `next`. `/devices` devuelve los `device.grant` y `device.revoke`, para comprobar quién firma por la cuenta (paso 5 de §3).
- **`proofs`** (F1-T22, ADR-065) viene con las publicaciones del feed, de una conversación, de una cuenta y de los seguidos, y en `GET /v1/accounts/{pk}`. Es lo que hace falta para los pasos 5 y 6 de §3 sin creerle a la pasarela: `grants`, los `device.grant` con los que se firmaron esos eventos y los perfiles de sus autores; y `entries`, las entradas `account` y `rotate` de la lista que dan el nivel de esas cuentas en ese instante (§11.6), confirmadas y sin `proof`. Si no se puede consultar la lista, la respuesta es `E_LEVEL_UNAVAILABLE`; una página sin eventos no la necesita.
- **Lecturas privadas** (F1-T10). Llevan `Authorization: Social <evento>`, un `auth.request` del dispositivo firmado hace 60 segundos como mucho. Cada ruta tiene su propio `purpose`: `read_following` para `/v1/following`, `read_following_feed` para `/v1/feed/following` y `read_mine` para `/v1/mine`. Un permiso para una no abre otra. Aquí `nonce` no significa nada, y la app manda ceros. La cuenta es la que firma: no se puede preguntar por otra. `/v1/mine` lo da todo de una vez, sin preguntar por publicaciones concretas, para no decir qué se está leyendo (ADR-057). La etiqueta (`label`) de un `device.grant` es pública: la enseña `/v1/accounts/{pk}/devices`.
- **`E_FOLLOW_LIMIT`** (400): la cuenta ya sigue a 2000. `E_TARGET_UNKNOWN` también se da al reaccionar a lo que no está, y `E_MEDIA_MISSING`, a un perfil con una imagen que no se ha subido.
- **Códigos de respuestas, republicaciones y borrado** (F1-T09): `E_TARGET_UNKNOWN` (400): aquello a lo que se responde, se republica o se borra no está, ya se borró o no es de un tipo que lo admita. `E_ROOT_MISMATCH` (400): `root` no es la primera publicación de la conversación de `reply_to`. `E_NOT_AUTHOR` (403): el `post.delete` es de otra cuenta. `quote` no se comprueba: lo citado puede no estar.
- **Moderación** (F1-T15, ADR-060). Un operador actúa publicando un `mod.action`, y lee con un `auth.request` de un dispositivo suyo, con un `purpose` por ruta: `read_reports` y `read_moderation`. Descartar lleva otro, `dismiss_reports`, firmado por la raíz y con el `target` en `nonce`; firmado por un dispositivo da `E_AUTH_INVALID` (ADR-062). `/v1/moderation/reports` da hasta 50 cosas, primero lo que más personas reportaron: la publicación o la cuenta, el perfil de su autor, cuántas personas, cuántas por motivo, las notas y desde cuándo espera. **Nunca dice quién reportó.** `waiting` es el total. Al actuar sobre algo, al descartarlo o si su autor lo borra, sus reportes se eliminan, también de `events`.
- `thread` da en `moderated` los `mod.action` de los huecos, en los mismos sitios que `deleted`. `GET /v1/accounts/{pk}` da en `suspended` el `mod.action` que la suspende, mientras dura.
- **Códigos de moderación:** `E_ACCOUNT_SUSPENDED` (403): la cuenta está suspendida y no puede publicar, responder, republicar, dar «me gusta», cambiar su perfil ni subir imágenes. Sí puede borrar lo suyo, quitar un «me gusta», seguir, reportar y gestionar sus dispositivos. `E_MEDIA_BLOCKED` (403): la imagen está bloqueada. Actuar sobre lo que no está da `E_TARGET_UNKNOWN`.
- **`GET /v1/info`** devuelve `gateway_version`, `protocol_versions` (las versiones que acepta), `registry_keys` (las de `SOCIAL_REGISTRY_KEYS`; vacía si no hay), `limits` (`max_event_bytes`, `max_tags`) y `catalog_version` (ausente hasta el catálogo v0, F1-T06).
- **`GET /v1/feed`** (F1-T08) devuelve `events`, una lista de textos, y `next`, el cursor de la página siguiente, ausente en la última. Cada texto son los bytes exactos de un evento, para que el cliente compruebe la firma sin volver a serializarlo. Solo trae publicaciones raíz sin borrar, de la más nueva a la más vieja. `limit` va de 1 a 50 (30 por omisión), y una página se corta antes si pasa de 256 KiB. Una zona que no está en el catálogo da `E_NOT_FOUND`.
- **`GET /v1/zones/open`** devuelve `zones`, los identificadores de todas las zonas abiertas. No se puede preguntar por una sola.
- **`GET /v1/zones/{id}`** devuelve `id`, `level`, `names`, `ancestors` (de la más cercana a la global) y `activity`: `under_30`, `from_30_to_100` u `over_100`.
- **No existe ningún endpoint que reciba coordenadas.**
- Una cuenta en pausa recibe `E_STEP_UP_REQUIRED` al publicar, con el identificador del reto pendiente. Puede seguir leyendo.
- La especificación OpenAPI, `spec/openapi/gateway.json`, se genera desde las rutas de la pasarela y se comprueba en CI. Describe los eventos solo como objetos: su forma está en `spec/schemas/`.
- **El cliente (`packages/app`) no se fía de la pasarela.** Los tipos salen de la OpenAPI y cada respuesta se comprueba al llegar. Un evento solo entra en la app por una función que pasa sus bytes exactos por el núcleo (pasos 1 a 4 de §3), y tiene que ser el que se pidió. Los pasos 5 y 6 se comprueban con `proofs`, y el nivel que se enseña sale de ahí (ADR-065). Una firma falsa invalida la respuesta entera; un evento auténtico sin comprobante no se enseña. En el panel de moderación, en `/devices` y en `mod.action` solo se comprueba la firma. Lo consultado se guarda solo en memoria.

## 7. Media

1. El cliente **elimina todos los metadatos (EXIF, XMP, IPTC, perfil de color, miniaturas)** sin avisar ni pedir nada, calcula `cid = "b3_" + base32(BLAKE3(bytes))` y sube. Quien elige una foto no ve ningún error porque tenga metadatos. Solo vuelve a comprimirla si hace falta girarla, reducirla, convertirla o ajustar el color.
2. La pasarela comprueba el `cid`, el tipo real, el tamaño, las dimensiones y la ausencia de metadatos, y abre la imagen entera en un proceso aparte, todo **antes de guardarla**. Si algo falla, la rechaza. Es una segunda barrera para otros clientes: no limpia por nadie, porque la ubicación ya habría salido del dispositivo.
3. Límites iniciales: imágenes JPEG, PNG o WebP de hasta 5 MB y 4096 px por lado. Vídeo fuera de la versión 1.
4. **Qué es una imagen limpia:** la que no cambia ni un byte al pasarla por la limpieza de `social-media`, que solo deja las partes del formato necesarias para verla. Cliente y pasarela usan el mismo código.
5. **Permiso de subida.** `PUT /v1/media/{cid}` lleva `Authorization: Social <evento>`, con un `auth.request` firmado por el dispositivo: `purpose` es `media_upload`, `nonce` es el BLAKE3 del archivo en hexadecimal y `created_at` está a 60 segundos del reloj como mucho. Vale solo para esa imagen y exige nivel 2. Se comprueba antes de leer el cuerpo.
6. La respuesta es siempre `204`, esté o no guardada ya la imagen: no dice si otra persona la subió antes. La pasarela no guarda quién sube cada imagen.
7. Una publicación solo puede usar imágenes ya subidas (`E_MEDIA_MISSING`). Una imagen solo se sirve si la usa una publicación sin borrar o el perfil actual de una cuenta, y la que nadie usa se borra un día después de la última subida.
8. En la alfa se guardan en una carpeta de la pasarela, `SOCIAL_MEDIA_DIR` (ADR-053). Sin ella, la pasarela no admite imágenes (`E_MEDIA_UNAVAILABLE`).
9. En F3 la media se cifra y se replica (`08`).

## 8. Límites de frecuencia

Valores iniciales, por cuenta y ajustables por configuración:

| Acción | Límite |
| :-- | :-- |
| Publicaciones, respuestas y republicaciones | 30 por hora, 200 por día |
| Reacciones | 300 por hora |
| Seguimientos | 100 por hora |
| Reportes | 20 por día |
| Cambio de zona fija | 1 cada 7 días (lo cumple la app, ADR-059) |
| Subidas de media | 40 por día |
| Cambios de perfil | 20 por día |
| Permisos de dispositivo | 30 por día los que se dan, y aparte 30 los que se quitan |
| Cambios de llave de la cuenta | 30 por día, aparte de los permisos |

La tabla aplica a los niveles 2 y 3 con puntaje medio o alto; con puntaje bajo, los límites se reducen a la mitad (`05` §6). Las cuentas de **nivel 1** tienen límites reducidos: 5 publicaciones por hora, 20 por día y sin media.

El tramo por puntaje llega con el puntaje (F2). Borrar y moderar no tienen límite.

**Cómo se cuenta (F1-T14, ADR-063).** En la memoria de la pasarela, en ventanas que se deslizan: nada se guarda, y al reiniciarla se empieza de cero. Solo gasta lo que se guarda, salvo en las imágenes, donde gasta toda la que se llega a abrir. Repetir un evento ya guardado sigue dando `200`. Al llegar al tope, `E_RATE_LIMITED` (429) y `Retry-After` con los segundos que faltan. Cada valor se cambia con `SOCIAL_LIMITS`: `posts_hour`, `posts_day`, `posts_hour_level1`, `posts_day_level1`, `reactions_hour`, `follows_hour`, `reports_day`, `uploads_day`, `profiles_day`, `devices_day`, `requests_minute` y `writes_minute`.

**Por IP** se limita solo en memoria, con un hash con sal que cambia cada minuto, cuando también se olvida lo contado: 3000 peticiones por minuto, y 300 de las que no son de lectura. De una IPv6 cuentan los 64 primeros bits. Nunca se escribe en disco ni se relaciona con una cuenta. `X-Forwarded-For` solo se cree de las direcciones de `SOCIAL_TRUSTED_PROXIES`. Lo que llega desde el propio equipo sin esa cabecera, como lo de Tor, no tiene tope por IP: no se sabe de quién es.

## 9. Modelo de datos de la pasarela

Esquema orientativo. Las migraciones reales viven en `services/gateway/migrations` (F1-T02) y añaden comprobaciones de longitud de identificadores (32 bytes) y de rango. La tabla `challenges` y la columna `accounts.trust_score` llegan con F2-T24, en una migración nueva (I-14).

El esquema de abajo ya incluye los cambios de F1-T03 (ADR-026): `events.raw` es `bytea` con los bytes exactos recibidos, porque `jsonb` reordena claves y espacios y rechaza `\u0000`, que el protocolo admite; `device_grants` guarda el historial, con `granted_at` en la clave, porque cuenta la delegación vigente en `created_at` (§4); y `attestations` guarda el historial de atestaciones, solo con el nivel (I-5). También incluye `posts.level` y su índice por fecha (F1-T08, ADR-051), las tablas `media` y `post_media` (F1-T12, ADR-053), `profiles`, `reactions` y los cambios de `follows` (F1-T10, ADR-056), y `moderation` y `reports` (F1-T15, ADR-060). La tabla `accounts` no se usa. Si dos atestaciones se solapan, cuenta la de `valid_from` mayor (§3, paso 6; ADR-027).

```sql
CREATE TABLE events (
  id          bytea PRIMARY KEY,           -- 32 bytes
  account     bytea NOT NULL,
  signer      bytea NOT NULL,
  kind        text  NOT NULL,
  created_at  bigint NOT NULL,
  received_at timestamptz NOT NULL DEFAULT now(),
  raw         bytea NOT NULL,              -- bytes exactos del evento firmado, máx. 16 KiB
  deleted_at  timestamptz
);
CREATE INDEX events_account_idx ON events (account, created_at DESC, id);

CREATE TABLE accounts (
  account        bytea PRIMARY KEY,
  tier           text NOT NULL,
  level          smallint NOT NULL,     -- 1, 2 o 3
  attested_until bigint NOT NULL,
  status         text NOT NULL DEFAULT 'active',  -- active | paused | suspended
  trust_score    smallint NOT NULL,     -- 0 a 100, interno; nunca se expone a terceros
  profile_event  bytea
);

CREATE TABLE challenges (
  id          uuid PRIMARY KEY,
  account     bytea NOT NULL REFERENCES accounts(account),
  kind        text NOT NULL,             -- presence | method
  reason      text NOT NULL,             -- random | risk
  issued_at   bigint NOT NULL,
  due_at      bigint NOT NULL,
  outcome     text                       -- passed | ignored | failed
);

CREATE TABLE device_grants (             -- historial: una fila por dispositivo y segundo (ADR-052)
  account    bytea NOT NULL,
  device     bytea NOT NULL,
  caps       text[] NOT NULL,
  granted_at bigint NOT NULL,
  expires_at bigint NOT NULL,             -- > granted_at
  revoked_at bigint,
  PRIMARY KEY (account, device, granted_at)
);

CREATE TABLE attestations (              -- sin uso desde F1-T29 (ADR-044); se borra en F1-T27
  account    bytea NOT NULL,
  valid_from bigint NOT NULL,
  expires_at bigint NOT NULL,             -- > valid_from
  level      smallint NOT NULL,           -- 1, 2 o 3
  PRIMARY KEY (account, valid_from)
);

CREATE TABLE posts (
  id         bytea PRIMARY KEY REFERENCES events(id),
  account    bytea NOT NULL,
  zone_id    text NOT NULL,
  zone_mode  text NOT NULL,
  reply_to   bytea,
  root       bytea,
  lang       text,
  created_at bigint NOT NULL,
  level      smallint NOT NULL             -- 1, 2 o 3: el de la cuenta en created_at
);
CREATE INDEX posts_root_idx ON posts (root, created_at, id);
CREATE INDEX posts_account_idx ON posts (account, created_at DESC, id DESC) WHERE root IS NULL;
CREATE INDEX posts_reply_to_idx ON posts (reply_to) WHERE reply_to IS NOT NULL;
CREATE INDEX posts_created_idx ON posts USING brin (created_at);

-- Una fila por cada nivel de la zona: barrio, localidad, ciudad, país, continente y global.
CREATE TABLE post_zones (
  zone_id    text   NOT NULL,
  created_at bigint NOT NULL,
  post_id    bytea  NOT NULL,
  PRIMARY KEY (zone_id, created_at, post_id)
) PARTITION BY RANGE (created_at);         -- particiones mensuales

CREATE TABLE media (                     -- el archivo va en SOCIAL_MEDIA_DIR; no dice quién lo subió
  cid text PRIMARY KEY, type text NOT NULL, width int NOT NULL, height int NOT NULL,
  bytes int NOT NULL, uploaded_at bigint NOT NULL   -- la última subida
);

CREATE TABLE post_media (                -- hasta 4 por publicación, en su orden
  post_id bytea NOT NULL REFERENCES posts(id), position smallint NOT NULL,
  cid text NOT NULL REFERENCES media(cid),
  PRIMARY KEY (post_id, position)
);

CREATE TABLE reposts (                   -- una cuenta puede repetir: se cuentan cuentas
  id bytea PRIMARY KEY REFERENCES events(id), account bytea NOT NULL,
  target bytea NOT NULL, created_at bigint NOT NULL
);
CREATE INDEX reposts_target_idx ON reposts (target);
CREATE INDEX reposts_account_idx ON reposts (account, created_at DESC, id);

CREATE TABLE profiles (                  -- el perfil actual de cada cuenta
  account bytea PRIMARY KEY, event_id bytea NOT NULL UNIQUE REFERENCES events(id),
  avatar text REFERENCES media(cid), created_at bigint NOT NULL
);

CREATE TABLE reactions (                 -- liked es falso si se quitó
  target bytea NOT NULL, account bytea NOT NULL,
  event_id bytea NOT NULL UNIQUE REFERENCES events(id),
  liked boolean NOT NULL, created_at bigint NOT NULL,
  PRIMARY KEY (target, account)
);

CREATE TABLE follows (                   -- following es falso si se dejó de seguir
  follower bytea NOT NULL, followee bytea NOT NULL, since bigint NOT NULL,
  event_id bytea NOT NULL UNIQUE REFERENCES events(id), following boolean NOT NULL,
  PRIMARY KEY (follower, followee)
);
CREATE INDEX follows_followee_idx ON follows (followee) WHERE following;

CREATE TABLE moderation (                -- la última acción sobre cada cosa; lo retirado no está aquí
  target bytea PRIMARY KEY, event_id bytea NOT NULL UNIQUE REFERENCES events(id),
  action text NOT NULL,                  -- hide | suspend | block_media | restore
  cid text,                              -- solo en block_media
  until bigint,                          -- solo en suspend: 180 días desde created_at
  created_at bigint NOT NULL
);

CREATE TABLE reports (                   -- solo lo que espera a un operador
  target bytea NOT NULL, account bytea NOT NULL,
  event_id bytea NOT NULL UNIQUE REFERENCES events(id),
  reason text NOT NULL, created_at bigint NOT NULL,
  PRIMARY KEY (target, account)
);

CREATE TABLE zones (
  id text PRIMARY KEY, level smallint NOT NULL, parent_id text,
  names jsonb NOT NULL, country text, catalog_version int NOT NULL
);

CREATE TABLE zone_stats (
  zone_id text PRIMARY KEY, active_accounts_30d int NOT NULL, updated_at timestamptz NOT NULL
);
```

**Decisiones de rendimiento**

- Al borrar, en la misma transacción se vacía `events.raw` y se quitan las filas de `posts`, `post_zones`, `post_media`, `reposts` y `reactions`, estas con sus eventos. PostgreSQL conserva la versión anterior en el disco hasta su limpieza automática, y las copias de seguridad, hasta que caducan (F1-T27).
- El evento, su fila en `posts` y las de `post_zones` se guardan en la misma transacción: o está todo o no está nada.
- `zone_stats` lo recalcula la pasarela una vez al día, para todas las zonas a la vez. Con varias pasarelas, cuenta una sola.
- El feed de zona es un recorrido de índice sobre `post_zones`, sin ordenar en memoria. Costo: seis filas por publicación a cambio de lecturas constantes.
- Solo las publicaciones raíz entran en `post_zones`; las respuestas se leen por `root`.
- El feed de seguidos se resuelve en lectura, con 2000 seguidos como mucho. Con un millón de publicaciones, la consulta de una página de 50 con 2000 seguidos tardó entre 35 y 70 ms (F1-T10). Si la medición lo pide, se pasa a reparto en escritura con ADR.
- Los niveles país, continente y global reciben demasiado volumen para un orden cronológico puro. Desde F1-T11 se sirven con una muestra por puntuación simple (reacciones y respuestas con decaimiento temporal), calculada por lotes. La fórmula es pública.
- No hay tabla que guarde IP.
- **Particiones de `post_zones`.** Una por mes UTC, con nombre `post_zones_AAAA_MM` y límites en segundos Unix. Las crea la función `ensure_post_zones_partitions`, que la pasarela llama al arrancar y cada hora: asegura el mes anterior, el actual y los dos siguientes. Es idempotente y segura con varias pasarelas a la vez. Una fila sin partición se rechaza; la ingesta ya limita `created_at` a 10 minutos del reloj. Crear particiones exige que el rol de la pasarela sea dueño de `post_zones`; con solo `SELECT` e `INSERT` no arranca (42501). F1-T27 decide si se documenta así o si la función pasa a `SECURITY DEFINER` con `search_path` fijo.
- **Esquema al arrancar.** La pasarela no aplica migraciones: comprueba que todas las suyas están aplicadas y sin cambios, y si no, no arranca (`E_DB_SCHEMA`). Se aplican con `pnpm db:migrate`. Una migración más nueva que el binario se acepta, porque las migraciones son compatibles hacia atrás.

## 10. Versionado y compatibilidad

- El campo `v` identifica la versión de la envoltura. Un cambio incompatible sube `v` y exige ADR.
- Los clientes anuncian la versión que entienden y las pasarelas publican las que aceptan en `/v1/info`.
- Los vectores dorados en `spec/vectors/` son la definición ejecutable. Todo cambio de protocolo empieza por ellos.

## 11. Lista pública de verificación

Quién puede tener cuenta y con qué nivel sale de una lista pública que replican los nodos, sin firmante central (ADR-028, ADR-030, ADR-033). La implementación de referencia es `social_core::list`. El paso 6 de §3 usa el nivel de §11.6.

### 11.1 Entrada

```json
{
  "v": 1,
  "id": "<sha256 hex>",
  "class": "account",
  "body": { "...": "..." },
  "sigs": ["<firma Ed25519 hex>"],
  "proof": "<bytes de la prueba en hex>",
  "confirmation": { "set": 1, "signatures": [["<testigo>", "<firma>"]] }
}
```

- Viaja en su forma canónica JCS exacta, con las reglas de §1. Máximo 1 MiB, o 8 MiB en un corte (`E_ENTRY_TOO_LARGE`).
- `id = SHA-256(JCS(["social/list/v1", class, body]))`. La prueba, las firmas y la confirmación quedan fuera: una prueba escrita de otra forma sigue siendo la misma entrada.
- `sigs` lleva las firmas de las partes, tantas y en el orden que fija la clase. Salvo que se diga otra cosa, firman los bytes de `id`.
- `proof` solo se admite en `account` y `enroll.invite`. Quien guarda una entrada confirmada PUEDE quitarla (ADR-030, punto 11).
- `confirmation` falta mientras los testigos no han firmado. **Una entrada sin confirmar no da nivel.** `witness_set.emergency` no la lleva nunca.
- **Horas fijas:** los múltiplos de 6 horas (21 600 s) del tiempo Unix.
- **Elemento:** 32 bytes en big-endian, distintos de cero y menores que el orden del campo del sistema de pruebas. Sin esta regla, un mismo código tendría varias escrituras y serviría más de una vez.

### 11.2 Clases

| `class` | Cuerpo | Firmas | Prueba |
| :-- | :-- | :-- | :-- |
| `enroll.invite_root` | `invite_key`, `invite_expires_at`, `code`, `commitment`, `valid_from` | `invite_key`; llave de arranque sobre el permiso | No |
| `enroll.invite` | `proof_system`, `invite_key`, `invite_expires_at`, `period`, `slot`, `cut`, `code`, `commitment`, `valid_from` | `invite_key` | Sí |
| `cut` | `group`, `number`, `as_of`, `prev`, `root`, `commitments` | Ninguna | No |
| `account` | `proof_system`, `account`, `level`, `epoch`, `valid_from`, `level_until`, `valid_until`, `cut`, `code` | `account` | Sí |
| `rotate` | `event`: el evento `account.rotate` completo | La llave nueva | No |
| `rotate.cancel` | `account`, `rotate` (id de la entrada), `at` | `account` | No |
| `witness_set` | `number`, `witnesses`, `confirmed_count`, `confirmed_digest` | Ninguna | No |
| `witness_set.emergency` | Los mismos que `witness_set` | La llave de emergencia | No |

- **Permiso de una invitación:** `SHA-256(JCS(["social/invite/v1", invite_key, invite_expires_at]))`. Es lo que firma la llave de arranque, o lo que queda ligado a la prueba de quien invita, antes de conocer al invitado.
- **`enroll.invite_root`:** `code = SHA-256(JCS(["social/invite/v1", invite_key]))`.
- **`enroll.invite`:** `period` es el número de periodo de 30 días desde la época Unix y `slot` va de 0 a 9. `invite_expires_at` cae entre el inicio del periodo y 7 días después de su fin. La app usa 7 días desde que se crea; los nodos no pueden comprobarlo, porque la lista no sabe cuándo se creó.
- **`cut`:** `group` es `level1`, `level2`, `level3` o `inviters`. `commitments` va en orden creciente y sin repetir; ese es el orden de las hojas del árbol. `prev` falta solo en el número 1.
- **`account`:** los plazos son exactos, no los elige el cliente (`E_ENTRY_WINDOW`): `valid_until` es el menor entre `valid_from` + 100 días y el fin de la época; `level_until`, solo en los niveles 2 y 3, el menor entre `valid_from` + 10 días y `valid_until`. La época `N` va de `N` × 180 días a `(N + 1)` × 180 días de tiempo Unix. Un código de `N` se admite desde 30 días antes de que empiece.
- **`rotate`:** el evento cumple §3 y §4 y lo firma la raíz que se retira. Firmado por el registro se rechaza (`E_SIGNER_ROLE`) hasta D-21. `effective_at` es una hora fija.
- **`rotate.cancel`:** `at` es la última hora fija al llegar a los testigos. Vale si `rotate` es de la misma cuenta y `at` es anterior a su `effective_at`. Cualquier nodo lo comprueba después sin conocer la hora de llegada.
- **`witness_set`:** `number` empieza en 2, porque el conjunto 1 va en el software. Lo confirma el conjunto `number - 1`. `confirmed_digest = SHA-256(JCS(["social/confirmed/v1", ids]))`, con los identificadores confirmados hasta entonces por conjuntos anteriores a `number`, en orden y sin repetir. No cuentan los propios cambios de testigos.
- **`witness_set.emergency`:** nombra testigos nuevos cuando se pierde la llave de los actuales (ADR-034). No admite `confirmation`: vale con la firma de la llave de emergencia, que va en el software junto al conjunto 1. Exige conocer el conjunto `number - 1` (`E_WITNESS_SET_UNKNOWN`) y que ningún conjunto anterior haya tenido 4 testigos o más (`E_WITNESS_SET_SUCCESSOR`).

### 11.3 Qué demuestra la prueba

`proof_system` 1 es `semaphore-rs` con ProveKit. La prueba demuestra, contra la `root` del corte citado, que quien la hizo tiene un compromiso en ese corte, y publica un código que depende solo de su identidad y del ámbito.

| Clase | Grupo del corte | Ámbito | Mensaje |
| :-- | :-- | :-- | :-- |
| `account` | El de su nivel | `social/v1/acct/0/epoch/<epoch>` | `id` de la entrada |
| `enroll.invite` | `inviters` | `social/v1/invite/period/<period>/slot/<slot>` | El permiso de la invitación |

**Valores exactos de `proof_system` 1** (implementación de referencia: `social_crypto`, característica `membership`):

- `campo(x)` es Keccak-256 de los bytes `x` sin su último byte, leído como entero. El ámbito entra como `campo` de su texto UTF-8 y el mensaje como `campo` de sus 32 bytes.
- El secreto de identidad son 32 bytes: `HKDF-SHA256(secreto de cuenta, sin sal, "social/v1/semaphore-identity")` (ADR-043). La identidad son los dos elementos que `semaphore-rs` deriva de él. El compromiso es `Poseidon(Poseidon(nullifier, trapdoor))` y el código, `Poseidon(campo(ámbito), nullifier)`.
- `root` es la raíz de un árbol binario de Poseidon de profundidad 30, con los compromisos en su orden a partir de la primera hoja y ceros en las demás.
- `proof` son los bytes CBOR de la prueba de ProveKit 1.2.1, unos 200 KB, hecha con los datos del circuito de `third_party/semaphore-rs/assets/30` (ADR-041). Los datos públicos que lleva dentro se ignoran: se comprueba contra los de la entrada. Por eso una misma prueba admite varias escrituras: sus bytes no identifican nada, y el `id` de la entrada no los cubre.

`social-core` solo comprueba la forma y expone este enunciado (`proof_statement`). La prueba y `root` las comprueba cada nodo en `services/registry`, con `social_crypto`.

**Una prueba falsa solo invalida esa copia.** Como el `id` no cubre la prueba, cualquiera puede reenviar una entrada buena con la prueba estropeada. El nodo rechaza la copia (`E_PROOF_INVALID`) sin anotar nada contra el `id`, y un testigo comprueba la prueba cada vez que se le pide una firma, también si ya firmó esa entrada.

### 11.4 Comprobar una entrada

Todo nodo aplica, en este orden: tamaño; JSON canónico; envoltura y clase; campos del cuerpo en el orden de la tabla, campos desconocidos y reglas entre campos; `id`; firmas de las partes; confirmación si la lleva; prueba, si la lleva.

**Confirmación.** Cada testigo firma `SHA-256(JCS(["social/witness/v1", set, id]))`. Los testigos van en orden y sin repetir, todos son del conjunto `set` y todas las firmas son válidas. Hacen falta **más de dos tercios** (`E_WITNESS_QUORUM`).

**Antes de firmar**, un testigo comprueba además:

1. **Prueba presente y válida,** contra un corte confirmado que le sirva: grupo correcto (`E_CUT_GROUP`), 20 compromisos o más (`E_CUT_TOO_SMALL`), y que sea el último o tenga como mucho 24 horas (`E_CUT_STALE`). En `enroll.invite` no cuenta la edad al llegar: el corte es, como mucho, 8 días anterior a `invite_expires_at` (ADR-045).
2. **Hora de llegada** (`E_ENTRY_WINDOW`): `valid_from` es la primera o la segunda hora fija después de llegar; la invitación no ha vencido; `as_of` de un corte y `at` de una cancelación son la última hora fija; en `rotate`, `created_at` está a menos de 10 minutos de su reloj y `effective_at` entre 72 y 96 horas después de llegar.
3. **Un código, un uso.** En `enroll`, un código solo sirve para una entrada, y un compromiso solo se inscribe una vez por método. `enroll.invite_root` y `enroll.invite` cuentan como el mismo método, la invitación: así el nivel 2 de prueba no se alarga. En `account`, el código queda unido a la llave de la cuenta, y cada llave tiene un solo código por época.
4. **Renovación.** `valid_from` es mayor que el de la entrada anterior de esa llave.
5. **Cambio de época.** Un código de la época siguiente solo se admite para una llave vigente que ya tenga unido el código de la actual.
6. **Rotación.** Una sola pendiente por llave. La llave nueva no tiene entradas previas y solo puede sustituir a una llave: no aparece como `new_account` en otra rotación. Si el cambio se cancela, esa llave queda gastada. La llave que se retira debe tener cuenta. Al surtir efecto, todos los códigos pasan a la llave nueva y no se admite nada más de la retirada. `rotate.cancel` cita una rotación de la misma cuenta y vale solo antes de su `effective_at`.
7. **Cortes.** Uno por grupo y número, que siga al anterior: contiene todos sus compromisos vigentes y ninguno sin inscripción vigente (`E_CUT_CONTINUITY`).

**Quién propone.** `cut` y `witness_set` no llevan firma de partes, así que un testigo no los acepta de fuera (`E_CLASS_NOT_ACCEPTED`): los prepara él mismo o los recibe de otro testigo.

**Al recibir una entrada confirmada,** un nodo comprueba también la prueba y, en un corte, la raíz y el punto 7. Las firmas de los testigos no sustituyen a la prueba: sin ella la rechaza (`E_PROOF_MISSING`), salvo en una entrada `account` ya vencida. Si le falta algo que la entrada cita, responde `E_LIST_INCOMPLETE` y vale volver a intentarlo.

**Al aplicar un cambio de testigos,** un nodo necesita los identificadores que fija `confirmed_digest` y tener ya todas esas entradas. Descarta las demás.

**Conjuntos retirados.** Una confirmación de un conjunto que ya tiene sucesor solo vale si la entrada está en el `confirmed_digest` de ese sucesor (ADR-030, punto 4). Lo aplica todo nodo, no solo los testigos.

**Dos cambios de testigos con el mismo número.** Uno de emergencia sustituye a uno normal; entre dos de emergencia queda el de `id` menor. Al sustituirlo, el nodo descarta ese conjunto, los posteriores y todo lo que confirmaron. Vale aunque el sustituido o alguno posterior tenga 4 testigos o más: si no, quien robe el equipo del testigo podría anular la emergencia nombrando cuatro llaves suyas.

**Dos entradas confirmadas que se contradicen.** Solo ocurre si más de dos tercios de los testigos hacen trampa. El nodo conserva las dos, que delatan a quien las firmó. Para lo que se firme después, el código, el compromiso, la llave o el número de corte es de la que tenga el valor menor (el `id` o, en `account`, la llave de la cuenta), así que no depende del orden de llegada.

Los puntos 3 a 6, las reglas de los conjuntos retirados, de los cambios con el mismo número y de las entradas que se contradicen necesitan la lista entera y los aplica el servicio de F1-T28; `check_entry` no los comprueba.

### 11.5 A qué grupos pertenece un compromiso

| Clase | `level1` | `level2` | `inviters` |
| :-- | :-- | :-- | :-- |
| `enroll.invite_root` | Desde `valid_from`, sin fin | 60 días desde `valid_from` | Desde `valid_from`, sin fin |
| `enroll.invite` | Desde `valid_from`, sin fin | 60 días desde `valid_from` | No |

Cada método nuevo añade su clase y su fila con un ADR.

### 11.6 Nivel de una cuenta en un instante

1. Si la llave ya se retiró en ese instante, no tiene nivel.
2. Se toman las entradas `account` confirmadas y vigentes de esa llave y de las llaves a las que sustituye. Si una llave sustituye a más de una, no tiene nivel.
3. Cuenta la de `valid_from` mayor; si empatan, la de nivel más bajo (ADR-027).
4. El nivel es el de la entrada hasta `level_until` y 1 después.

### 11.7 Datos y privacidad

- Cada nodo guarda su copia en una base de datos propia, distinta de la de la pasarela (`services/registry/migrations`), con inscripciones y cuentas en tablas separadas y sin claves que las relacionen (I-5). No guarda la hora de llegada de nada: serviría para emparejarlas. Una cuenta solo cita el corte, nunca su compromiso.
- `valid_from` en horas fijas, los plazos exactos y los cortes completos existen para no dar pistas sobre quién es quién.
- Los vectores dorados son `spec/vectors/list.json` y los esquemas, `spec/schemas/list/`.

### 11.8 Ponerse al día

Un nodo compara su lista con la de otro al conectarse y después cada 10 minutos. Los mensajes están en `08` §3.2. Solo lo hace con los nodos que tiene configurados y con los testigos del conjunto vigente: cualquier otro podría decirle que no le falta nada. De los demás toma únicamente los cambios de testigos (paso 2), que se comprueban solos por sus firmas, y no cuenta como haber comparado su lista. Así un cambio de emergencia llega también a quien tiene de testigo a un ladrón.

1. **Resumen.** Conjunto de testigos vigente, `id` de ese cambio y `confirmed_digest` de todo lo confirmado. Si coincide, no hay nada que hacer.
2. **Cambios de testigos,** de uno en uno desde el 2. Se comprueba el cambio, se piden los identificadores que fija, se compara su `confirmed_digest` y solo entonces se descarga lo que falta.
3. **Entradas del conjunto vigente** que falten.
4. **Espera.** Lo descargado se comprueba (forma, `id` y firmas de los testigos) y queda en espera. Después se guarda en el orden de la hora que declara cada entrada, con todas las reglas de §11.4. Lo que aún necesita algo que falta sigue en espera; lo que no es válido se descarta.

- **Un cambio que sustituye a otro ya aplicado** (§11.4) se aplica entero o no se aplica: mientras falte algo, el nodo sigue como estaba.
- **Si se corta la conexión,** la próxima vez sigue donde quedó.
- **Un nodo que no ha comparado su lista en 24 horas** no recibe altas ni firma (`E_NODE_BEHIND`). El testigo único siempre puede: sin él la lista no avanza.

### 11.9 Cómo sabe la pasarela el nivel

La pasarela pregunta al servicio de la lista de su mismo equipo por TCP local, en `127.0.0.1`.

**Archivo privado.** En cada arranque, el servicio elige un puerto libre, crea dos claves al azar y escribe 66 bytes en un archivo que solo puede leer el usuario que corre los dos servicios: puerto (2, el byte alto primero), clave de la pasarela (32) y clave del servicio (32). En Windows lo protegen los permisos de su carpeta. La pasarela lo lee en cada pregunta.

| Paso | Quién | Bytes |
| :-- | :-- | :-- |
| 1 | Pasarela | Su clave (32) |
| 2 | Servicio | Su clave (32), solo si la del paso 1 es correcta; si no, cierra |
| 3 | Pasarela | Llave de la cuenta (32), `created_at` del evento (8, el byte alto primero) y si quiere el comprobante (1: `1` o `0`) |
| 4 | Servicio | Un byte: de 1 a 3 el nivel (§11.6); 0, no le da ninguno; 255, no se pudo saber, también si la lista de este nodo puede estar atrasada |
| 5 | Servicio | Solo si se pidió: cuántas entradas (4, el byte alto primero) y, de cada una, su tamaño (4) y sus bytes |

Los pasos 3 a 5 se repiten en la misma conexión, una vez por pregunta. La pasarela puede enviar los pasos 1 y 3 juntos, y descarta la respuesta si la clave del paso 2 no es la del archivo.

- **Para admitir un evento solo viaja el nivel. Para enseñarlo, también su comprobante** (ADR-065): las entradas `account` y `rotate` que lo deciden (§11.6), sin `proof`. Son públicas y no dicen quién es la persona ni cómo se verificó (I-5): nunca viajan compromisos ni métodos. La pasarela no guarda ni lo uno ni lo otro.
- **«No se pudo saber» no es «no tiene».** Si hace falta la lista y no contesta, o la pasarela no está conectada a ninguna, la pasarela responde `E_LEVEL_UNAVAILABLE` en lugar de rechazar el evento.
- **Con la lista atrasada tampoco se sabe** (ADR-046). El servicio solo contesta el nivel si comparó su lista en las últimas 24 horas (§11.8) o si es el testigo único. Recién encendido, espera a la primera comparación.

### 11.10 Por dónde entra la app

`social-node` atiende a la app por HTTP/1.1 en `SOCIAL_NODE_ENTRANCE` (ADR-042). Solo admite direcciones de su mismo equipo: lo de fuera llega por Tor (ADR-032).

| Método y ruta | Función |
| :-- | :-- |
| `GET /v1/list/cuts/{grupo}` | El último corte confirmado de `level1`, `level2`, `level3` o `inviters`, entero y en sus bytes canónicos. `E_NOT_FOUND` (404) si no hay. |
| `POST /v1/list/entries` | El cuerpo es una entrada sin confirmar. Responde `200` con la entrada confirmada. Repetir la petición devuelve lo mismo. |
| `PUT /v1/invites/{nombre}` y `GET` | Dejar y recoger un paquete de invitación (§11.12). |

- **La app baja el corte entero** y busca en él su compromiso. Pedir solo su parte diría cuál es. Antes de usarlo exige la firma de los testigos, con las llaves que trae la app, que tenga menos de 24 horas y que no sea anterior al último que vio de ese grupo (ADR-043).
- **Errores:** la forma de §6. Con `503` la entrada no tiene culpa y vale repetir la misma: `E_NODE_BEHIND`, `E_WITNESSES_UNAVAILABLE`, `E_LIST_INCOMPLETE`, `E_NOT_WITNESS`, `E_WITNESS_SET_RETIRED`, `E_DB` y `E_DB_CORRUPT`. `E_ENTRY_TOO_LARGE` sale con `413`, `E_METHOD_NOT_ALLOWED` con `405`, `E_INTERNAL` con `500` y los demás códigos de §11.4, con `400`.
- **Topes:** 256 conexiones, 5 minutos cada una, y 4 entradas a la vez; las demás esperan.
- **No se registra ninguna petición.**

### 11.11 Códigos de invitación

Quien invita da al invitado un **código** y deja en un nodo un **paquete** cifrado (ADR-045). El formato es universal, porque lo escribe una app y lo lee otra.

**Código.** 16 bytes al azar y 4 de comprobación, los primeros de `SHA-256("social/v1/invite-check" ‖ secreto)`. Se escriben en base 32 de Crockford (`0-9A-Z` sin I, L, O ni U), en ocho grupos de cuatro separados por guiones. Al leerlo se ignoran espacios, guiones y mayúsculas, O vale 0, e I y L valen 1. Si algo no cuadra, `E_INVITE_CODE`.

De los 16 bytes salen, con `HKDF-SHA256` sin sal y 32 bytes de longitud:

| Etiqueta | Qué es |
| :-- | :-- |
| `social/v1/invite-key` | Semilla Ed25519 de `invite_key`, la llave de un solo uso |
| `social/v1/invite-parcel` | Clave del paquete |
| `social/v1/invite-box` | Nombre del paquete en el nodo |

**Paquete.** XChaCha20-Poly1305 con nonce al azar delante y `social/v1/invite-parcel` como dato asociado. Dentro van siempre 262 144 bytes: longitud de la cabecera (4 bytes, el alto primero), cabecera, longitud de la prueba (4), prueba y ceros hasta el final. Como todos miden lo mismo, el nodo no distingue quién invita. La cabecera es JSON canónico:

| Campo | Cuándo | Qué es |
| :-- | :-- | :-- |
| `v` | Siempre | 1 |
| `expires_at` | Siempre | `invite_expires_at` |
| `from` | Si quien invita quiso | Su cuenta. **No está comprobada:** solo sirve para preguntar si se quiere seguir |
| `grant` | Llave de arranque | Su firma sobre el permiso (§11.2). La prueba va vacía |
| `period`, `slot`, `cut`, `code` | Un miembro | Los de `enroll.invite` |

Los vectores de los códigos están en `spec/vectors/invite.json`.

### 11.12 El buzón de las invitaciones

El nodo guarda los paquetes de §11.11 hasta que vencen (ADR-046). No son parte de la lista: no se confirman ni se copian a otros nodos, así que el invitado lo recoge en el mismo nodo donde se dejó.

| Método y ruta | Función |
| :-- | :-- |
| `PUT /v1/invites/{nombre}` | El cuerpo es el paquete. Responde `204`. Repetir la misma petición da lo mismo. |
| `GET /v1/invites/{nombre}` | Devuelve el paquete (`application/octet-stream`). Recogerlo no lo borra. |

`{nombre}` es el de §11.11, en hexadecimal en minúsculas. No hace falta decir quién se es: solo quien tiene el código puede calcularlo.

- **Errores:** `E_PARCEL_SIZE` (400) si no mide 262 184 bytes; `E_BOX_TAKEN` (409) si ya hay otro distinto con ese nombre, y se conserva el primero; `E_BOXES_FULL` (503) si no caben más; `E_NOT_FOUND` (404) si no está, venció o el nombre no es válido.
- **Vencimiento:** 7 días y 6 horas desde que se dejó, redondeados a la hora fija siguiente (00, 06, 12 o 18 UTC). El margen es por si el reloj de quien invita va adelantado. No se guarda la hora de llegada ni si alguien lo recogió.
- **Tope:** 2 048 paquetes, unos 512 MiB. No cuenta para los que carga el responsable con `social-node import-invites`.
