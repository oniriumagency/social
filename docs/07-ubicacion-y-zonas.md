# 07 - Ubicación y Zonas

## 1. Requisitos

1. Feeds por seis escalas: barrio, localidad, ciudad, país, continente, global.
2. Las coordenadas no salen del dispositivo, nunca y por ninguna vía.
3. Una publicación no debe permitir identificar ni seguir a su autor por su ubicación.
4. Funciona en ciudades con buena cartografía y en lugares sin ella.

## 2. Catálogo de zonas

El catálogo es un conjunto de datos versionado que construye `tools/zone-pipeline` a partir de datos abiertos. La base es la misma para todo el mundo, Overture Maps, y se descarga sola; el dato oficial de una ciudad se añade donde mejora los barrios, empezando por Bogotá (ADR-048).

| Nivel | Nombre | Fuente | Respaldo |
| :-- | :-- | :-- | :-- |
| 0 | Global | Constante | No aplica |
| 1 | Continente | Tabla fija | No aplica |
| 2 | País | ISO 3166-1 | No aplica |
| 3 | Ciudad | Límites administrativos municipales | Celda H3 de resolución 5 (unos 253 km²) |
| 4 | Localidad | Distritos, comunas o localidades, donde existan | Se omite: el barrio cuelga de la ciudad |
| 5 | Barrio | Límites de barrio, donde sean fiables | Celda H3 de resolución 7 (unos 5,2 km²) |

**Registro de zona**

```json
{ "id": "z_3k9dq7m2x4pa", "level": 5, "parent": "z_8f2m...",
  "names": { "es": "Chapinero Alto" }, "country": "CO",
  "source": "admin" }
```

- `id` es opaco y estable entre versiones: `z_` más 60 bits en base32 del hash del identificador de origen (por ejemplo, el de Overture). `source` solo dice el tipo: `admin` si es un límite real, `h3` si es un sector de respaldo y `fixed` si es una tabla. Cambiar la fuente de una zona cambia su `id`: la fuente de una ciudad se fija antes de abrirla.
- Si una zona se divide o se fusiona, una tabla de alias mantiene válidas las publicaciones antiguas.
- Cada zona guarda su **cobertura**: el conjunto compactado de celdas H3 de resolución 9 (unos 0,1 km²) que la componen. Se calcula una sola vez en el pipeline.
- **Fuentes y licencias.** Overture Maps «divisions» (ODbL 1.0, porque deriva de OpenStreetMap), geoBoundaries (CC BY 4.0) y los nombres de países de Unicode CLDR. El dato oficial de Bogotá, sector catastral y localidad, se publica como CC BY 4.0 en `datosabiertos.bogota.gov.co`. **El catálogo se publica con licencia ODbL** y su índice lleva la atribución de cada fuente, que la app debe mostrar donde enseñe zonas (F1-T19).
- **Consulta legal.** El responsable decidió el 2026-12-28 construir el catálogo sin esperar al abogado. **Nadie entra a la alfa sin esa consulta** (D-12): si basta con esa atribución, si se puede publicar el catálogo derivado y si se puede mezclar ODbL con CC BY 4.0.
- **Añadir una ciudad** es escribir su archivo en `tools/zone-pipeline/cities/`. Cada país tiene una regla en `countries/`, porque la misma escala tiene un tipo distinto en cada uno. Si el número de localidades no es el esperado, la construcción se detiene.

**Por qué H3 no es el catálogo:** la gente piensa en "mi barrio" y "mi ciudad", no en hexágonos. H3 sirve aquí para tres cosas: precomputar coberturas, repartir el catálogo en paquetes y dar un barrio sintético donde no hay datos.

### 2.1 Colombia: cómo se aplican los niveles

El piloto es Colombia, con Bogotá como ciudad por defecto (`15` D-01). Las fuentes son las de ADR-048.

**Resultado del spike S3 (`spikes/S3-zonas.md`, confirmado en G0 el 2026-12-11):**

- **El diseño se mantiene:** tabla de celda H3 r9 a zona, paquetes por celda r3 y barrio sintético de respaldo. La búsqueda en WASM tarda unos 2 µs por punto, y el paquete de Bogotá pesa unos 30 KB con gzip.
- **Ciudad y localidad están completas** con datos abiertos: las 20 localidades cubren el 99,4 % de la ciudad.
- **El barrio no está cubierto** con datos abiertos globales, que solo cubren el 1,7 %. Con el sector catastral oficial, añadido en F1-T06, la cobertura sube al 99,5 % de las celdas. La precisión por defecto en Bogotá sigue siendo la **localidad** (R4).
- En los bordes, el 96,7 % de los puntos resuelve la misma localidad que la geometría; el resto está a menos de una celda del borde.

| Nivel | En Colombia | Fuente |
| :-- | :-- | :-- |
| 2 País | Colombia (`CO`) | ISO 3166-1 |
| 3 Ciudad | **Municipio o distrito.** Bogotá D.C. es una sola ciudad. | Overture Maps (geoBoundaries) |
| 4 Localidad | **Localidad** en Bogotá (Chapinero, Suba, Kennedy). **Comuna o corregimiento** en ciudades como Medellín y Cali. Se omite en los municipios que no tienen esta división. | Overture Maps |
| 5 Barrio | Barrio. En Bogotá, el barrio o sector catastral. | En Bogotá, el sector catastral oficial; en las demás, Overture Maps donde tenga el barrio |

- **El departamento no es un nivel de feed.** Se guarda como atributo de la ciudad para desambiguar la búsqueda, porque hay municipios con el mismo nombre en departamentos distintos.
- **Las divisiones de planeamiento de Bogotá** (unidades entre la localidad y el barrio) no se usan en la versión 1: la gente no se identifica con ellas.
- **Zonas rurales y veredas:** sin dato fiable de barrio, se usa el barrio sintético por celda H3, que cuelga de su localidad («Suba, sector 3»).
- **El identificador de un sector no oculta el lugar.** Aunque es un hash, cualquiera puede calcular los de todas las celdas y saber cuál es. Publicar en un sector dice dónde está ese sector, igual que publicar en un barrio.
- **Nombres:** el dato oficial de Bogotá viene en mayúsculas, sin tildes ni eñes. Se restauran con una lista de palabras revisable, `tools/zone-pipeline/cities/bogota.words.json`; las demás diferencias de ortografía se dejan como están.
- **Barrios repetidos:** los trozos pegados con el mismo nombre se unen. Si estaban en dos localidades, el barrio unido queda en la que contiene más celdas suyas. Si dos barrios separados de una localidad se llaman igual, el segundo se numera: «Bolivia (2)».
- **Barrios sin celda:** unos 115 barrios de Bogotá son tan pequeños que no contienen el centro de ninguna celda. La ubicación no los sugiere; se pueden elegir a mano.
- El catálogo v0 de F1 cubre Bogotá completa y la escalera país, continente y global. Las demás ciudades se añaden una a una, alineadas con el lanzamiento (`01` §5).

## 3. Reglas de privacidad

| Regla | Detalle |
| :-- | :-- |
| **R1. Resolución local** | La conversión de coordenadas a zona ocurre en el dispositivo. El tipo `Coordinates` de `social-zones` no se puede serializar ni registrar, y solo guarda la celda de resolución 9, no la latitud ni la longitud. |
| **R2. Zona fija por defecto** | En la bienvenida el usuario elige su zona. Puede dar permiso de ubicación una sola vez para recibir una sugerencia, o elegirla a mano. Las publicaciones usan esa zona hasta que la cambie. |
| **R3. Ubicación en vivo opcional** | Apagada por defecto. La zona se calcula al pulsar «Usar donde estoy ahora» y el modo es `live`. Con un margen de error de más de 1 km se pide elegirla por su nombre (ADR-054). |
| **R4. Precisión por defecto** | Localidad; si no existe, ciudad. Barrio es opcional, por publicación o como ajuste. |
| **R5. Umbral de k-anonimato, por escalones** | Global, continente, país y ciudad están siempre abiertos. Una localidad o un barrio se abre cuando la zona que lo contiene llega a `k` cuentas activas de nivel 2 o superior en 30 días. Si la zona elegida no está abierta, el cliente sube al nivel padre, y repite. `k` inicial: 30 (ADR-051). |
| **R6. Sin jitter** | La zona es determinista. No se añade ruido. |
| **R7. Adherencia** | En modo `live`, la zona solo cambia si el usuario se adentra más de una celda de resolución 9 en la zona vecina. Evita que alguien junto a un borde revele su posición alternando zonas. |
| **R8. Sin historial** | El dispositivo no guarda ubicaciones pasadas. El servidor solo conoce la zona de cada publicación. |
| **R9. Media limpia** | Las imágenes salen sin metadatos (`06` §7). |
| **R10. Consultas** | Leer el feed de una zona no exige cuenta y no se asocia a ninguna. |

La actividad de cada zona se publica solo por intervalos ("menos de 30", "30 a 100", "más de 100"), nunca con la cifra exacta, y se cuenta una vez al día. Cuenta quien publicó o respondió desde la zona o desde alguna de dentro, salvo en modo `remote`.

**Límite de R5.** El umbral se mide en la zona que contiene, no en la propia: en un barrio recién abierto puede haber una sola persona de Social. Por eso la precisión por defecto es la localidad (R4) y el barrio se elige a propósito.

## 4. Resolución en el dispositivo

**Paquetes de catálogo**

- El catálogo se reparte en archivos, uno por celda H3 de resolución 3 (unos 12.400 km²).
- Cada paquete contiene el mapa `celda H3 de resolución 9 → zona de barrio` de su área, más los registros de las zonas implicadas y sus ancestros.
- Los paquetes son archivos estáticos, servidos por CDN. **No se firman:** un índice, `manifest.json`, lleva el SHA-256 de cada archivo, y el programa lleva dentro el índice y su SHA-256. Un archivo distinto se rechaza (ADR-048). Cambiar el catálogo pide una versión nueva del programa.
- Descargar un paquete revela al CDN una región del tamaño de un área metropolitana. Es la única fuga, y es deliberadamente gruesa.

**Algoritmo**

```
1. coords      ← ubicación del sistema (o ninguna, si la elección es manual)
2. celda_r9    ← h3(coords, 9)          → desde aquí ya no hay coordenadas
3. celda_r3    ← ancestro(celda_r9, 3)  → determina qué paquete descargar
4. zona_barrio ← paquete.buscar(celda_r9)
5. zona        ← subir(zona_barrio, precisión_elegida)
6. mientras zona no esté abierta: zona ← padre(zona)
7. descartar celda_r9 de memoria
```

- El paso 4 es una búsqueda en una tabla, sin geometría. Objetivo: menos de 5 ms en WASM.
- **El módulo WASM pide la ubicación al navegador** y entrega a JavaScript un asa sin nada que leer. Quien la pide la libera al terminar.
- **El programa sabe por el índice si la región tiene paquete.** Si no lo tiene, no pide nada.
- **Paso 6: la app no pregunta por su zona.** Preguntar por la actividad de un barrio diría a la pasarela justo lo que el umbral quiere ocultar. La app pide de una vez todas las zonas abiertas (`GET /v1/zones/open`) y compara en el dispositivo. Una zona que no viene en esa lista está cerrada, y la global siempre vale.
- **Zonas que salen del catálogo.** Dejan de estar abiertas, pero la pasarela sigue aceptando publicaciones en ellas: una app con el catálogo anterior aún las conoce, y sus publicaciones antiguas se siguen leyendo.
- **Adherencia (R7).** La zona anterior se conserva mientras la celda del usuario o alguna de sus seis vecinas sea de ella. Se compara la zona elegida, antes de subir por el umbral. Solo se recuerda esa zona, nunca una ubicación.
- La elección manual no necesita ubicación. La app baja la lista de zonas entera y busca el nombre en el dispositivo: el servidor no sabe qué zona se buscó (ADR-050).
- Si no hay paquete para la región, el barrio es la celda H3 de resolución 7 y la ciudad la de resolución 5, y de ahí se pasa a la global porque no se sabe el país. No tienen nombre. La pasarela no las conoce, así que nunca están abiertas y rechaza lo que se publique en ellas (`E_ZONE_UNKNOWN`): quien esté fuera del catálogo publica en la global o elige una zona a mano.

**Ideas para después, sin decidir** (responsable, 2026-12-28):

- Que la comunidad proponga los barrios que faltan y corrija nombres.
- Un feed «cerca de mí». Un radio alrededor de la ubicación exacta no cabe en I-2 y permitiría triangular a una persona. La alternativa es mostrar el sector H3 de resolución 7 propio y sus vecinos, calculados en el dispositivo. Se valoró en F1-T20 y no se hace por ahora: pide publicar un dato más preciso que la zona (ADR-054).

## 5. La zona es una etiqueta, no una prueba

La red no puede comprobar dónde está nadie. Se asume y se muestra:

- Cada publicación lleva `zone.mode`: `home` (zona fija), `live` (ubicación en vivo) o `remote` (zona elegida a mano para esa publicación).
- Los clientes distinguen visualmente las publicaciones `remote`.
- El cambio de zona fija está limitado a una vez cada 7 días. La primera elección no cuenta. Lo cumple la app, porque la zona fija solo está en el dispositivo (ADR-059).
- Los indexadores PUEDEN dar menos peso a `remote` en los feeds de barrio y localidad.
- Un humano tiene pocas cuentas, así que inundar un barrio ajeno tiene un techo bajo.

## 6. Indexación y consulta

1. La publicación lleva solo la zona hoja.
2. En la ingesta, el indexador recorre los ancestros con el catálogo y escribe una fila por nivel en `post_zones`.
3. `GET /v1/feed?zone=<id>` sirve cualquier nivel con la misma consulta por índice.
4. Barrio, localidad y ciudad se ordenan por tiempo. País, continente y global usarán la muestra por puntuación (`06` §9, F1-T11); hasta entonces, también por tiempo.

## 7. Parámetros

| Parámetro | Valor inicial |
| :-- | :-- |
| `k` de anonimato | 30 cuentas activas de nivel 2 o superior en 30 días, en la zona que contiene |
| Zonas siempre abiertas | De global a ciudad |
| Recuento de actividad | Una vez al día |
| Precisión por defecto | Localidad, o ciudad |
| Resolución H3 de cobertura | 9 |
| Resolución H3 de paquete | 3 |
| Barrio de respaldo | H3 resolución 7 |
| Ciudad de respaldo | H3 resolución 5 |
| Cambio de zona fija | 1 cada 7 días |

## 8. Pruebas obligatorias

1. Ningún tipo que contenga coordenadas implementa serialización (prueba de compilación).
2. Prueba de extremo a extremo que inspecciona todo el tráfico de red de una sesión con ubicación activa y falla si aparece un número con formato de coordenada.
3. Pruebas de propiedades: para cualquier punto, la zona resuelta contiene al punto; subir de nivel siempre devuelve un ancestro.
4. Prueba de borde: un recorrido que oscila sobre un límite no produce más de un cambio de zona.
5. Prueba de k-anonimato con zonas sintéticas poco pobladas.
