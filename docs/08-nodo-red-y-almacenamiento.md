# 08 - Nodo, Red y Almacenamiento

Corresponde a la Fase 3. Nada de este documento se implementa antes de la compuerta G2, salvo los spikes S2 y S4 y la red de la lista pública (§3.1, F1-T28).

## 1. Qué es un nodo

Un proceso que corre dentro de la app de escritorio (Tauri) o como servicio en un servidor. Guarda fragmentos cifrados que le asigna el coordinador, responde auditorías y sirve fragmentos a otros nodos y a clientes de escritorio.

- Un teléfono **no** es nodo. Un navegador **no** es nodo.
- Un nodo tiene su propia identidad (llave de par). No se relaciona con ninguna cuenta social.
- Para cobrar puntos, el nodo se vincula a una billetera con un mensaje firmado por la billetera (F4).

## 2. Gobernador de recursos

`crates/social-governor`. **Es la única puerta por la que el nodo usa disco, CPU y red.** Ningún trabajo en segundo plano arranca sin un permiso del gobernador, y todo trabajo debe poder cancelarse.

### 2.1 Señales por sistema operativo

| Señal | Windows | macOS | Linux |
| :-- | :-- | :-- | :-- |
| Batería y carga | API de energía del sistema, o crate de batería | IOKit, o crate de batería | `/sys/class/power_supply`, o crate de batería |
| Red medida | Costo de conexión de la API de red de Windows | `NWPathMonitor` (`isExpensive`, `isConstrained`) | Propiedad `Metered` de NetworkManager por D-Bus |
| Temperatura | Sin API fiable (confirmado en S4: `sysinfo` no la leyó) | `ProcessInfo.thermalState` | `/sys/class/thermal` |
| Uso de CPU y RAM | `sysinfo` | `sysinfo` | `sysinfo` |
| Disco libre | `sysinfo` | `sysinfo` | `sysinfo` |
| Actividad del usuario | Tiempo desde la última entrada | Tiempo de inactividad del sistema | Depende del entorno gráfico |

**Regla de respaldo:** si una señal no está disponible o es dudosa, el gobernador asume el caso más conservador. Sin dato de red medida, se trata como medida salvo que sea Ethernet. Sin dato de temperatura, se usa la carga de CPU sostenida como aproximación.

**Resultado del spike S4 (`spikes/S4-gobernador.md`, aceptado en G0 el 2026-12-11):**

- **Windows:** se leyeron la batería, la red medida y la actividad, y se detectó un cambio en cada una. La temperatura no está disponible, así que se usa la regla de respaldo.
- **Linux de escritorio:** se leyeron la temperatura y la red medida. La batería y la actividad no se midieron (equipo sin batería, prueba por SSH).
- **Linux sin entorno gráfico:** todas las señales del sistema salen «no disponible» sin errores, y se aplica la regla de respaldo.
- **macOS:** sin medir. Se mide en F3, al construir el nodo de escritorio (decisión del responsable en G0). Hasta entonces aplica la regla de respaldo.
- **Latencia:** la sonda añade como mucho 1 s más la lectura. Nadie ha medido todavía cuánto tarda cada sistema en publicar el cambio.
- **Crates:** `starship-battery`, `sysinfo` y `windows`, con `zbus` en Linux y `objc2` en macOS (`spikes/S4-gobernador.md` §2). La actividad en Windows se leyó con `user-idle`, que no tiene publicaciones desde 2023 y no es candidato para el gobernador: la vía para Windows se decide al implementar `crates/social-governor`.

### 2.2 Estados

```
            condiciones OK durante 60 s
   PAUSADO ─────────────────────────────▶ ACTIVO
      ▲                                     │
      │ violación dura (≤ 5 s)              │ presión (≤ 5 s)
      │                                     ▼
      └──────────── violación dura ───── REDUCIDO
                                            │ sin presión durante 60 s
                                            └──────────▶ ACTIVO
```

- **Violación dura** (pasa a PAUSADO): batería por debajo del umbral y sin corriente, red medida, temperatura crítica, disco libre por debajo de la reserva, o pausa manual.
- **Presión** (pasa a REDUCIDO): el usuario está usando el equipo de forma intensa, temperatura elevada, o CPU del sistema alta.
- **Reacción:** 5 segundos o menos desde que el sistema operativo informa la señal.
- **Histéresis:** se reanuda solo tras 60 segundos seguidos de condiciones correctas.

### 2.3 Perfiles por defecto

| Parámetro | Portátil | Escritorio o servidor |
| :-- | :-- | :-- |
| Red | Wi-Fi o cable, no medida | Wi-Fi o cable, no medida |
| Energía | Enchufado, o batería mayor al 60% | Continuo |
| Cuota de disco | 2 a 5 GB | 10 a 20 GB |
| Reserva de disco libre | El mayor entre 15% y 10 GB | El mayor entre 10% y 10 GB |
| CPU | Prioridad mínima, tope del 10% | Prioridad baja, tope del 15 al 25% |
| Escritura diaria | 2 GB | 10 GB |
| Ancho de banda | 1 Mbps de subida | 5 Mbps de subida |
| GPU | No se usa | No se usa |

- El usuario acepta el perfil con un clic o ajusta cada valor. Los límites del usuario nunca se superan.
- La cuota efectiva nunca supera lo que deja libre la reserva, aunque el usuario pida más.
- El presupuesto de escritura diaria limita el desgaste de la unidad SSD. La interfaz muestra los GB escritos.
- Los procesos del nodo usan la clase de prioridad más baja que ofrezca cada sistema operativo.

## 3. Red entre nodos

`crates/social-net`, sobre rust-libp2p.

| Función | Protocolo |
| :-- | :-- |
| Transporte | QUIC; TCP con Noise y Yamux como respaldo |
| Descubrimiento | Lista de arranque del coordinador; Kademlia entre nodos |
| NAT | AutoNAT para detectar; relay v2 y DCUtR para atravesar |
| Transferencia | Petición-respuesta con verificación BLAKE3 por rangos |
| Difusión | No se usa hasta F5 |

- El atravesamiento de NAT no siempre funciona. Una parte del tráfico irá por relevos que opera el proyecto, y ese ancho de banda es un costo.
- **Resultado del spike S2 (`spikes/S2-red.md`, aceptado como parcial en G0 el 2026-12-11):**
  - El relevo funcionó con un portátil en datos móviles: 4 de 6 intentos, entre 13 y 36 Mbit/s, y todos los bloques llegaron íntegros.
  - La conexión directa **no se midió de forma válida**, por un error de montaje. QUIC no se probó.
  - La tasa de éxito, el consumo del relevo y las alternativas de transferencia se miden antes de cerrar el diseño de F3 (`spikes/S2-red.md` §6).
  - **UPnP no es fiable:** la regla caducó sin renovarse. El nodo debe comprobar su alcance desde fuera con AutoNAT.
- **libp2p y la invariante I-8:** libp2p trae su propia criptografía (`ring` y, con QUIC, `aws-lc-rs`) y su propia llave de nodo. Por eso vive en un programa aparte, el portero (§3.1, ADR-031).
- **El relevo no da anonimato.** La IP de un nodo es visible para sus pares. Quien no quiera exponerla no debe operar un nodo.
- Todo mensaje entrante tiene tamaño máximo, plazo y límite por par. Un par que envía datos inválidos se penaliza y, si reincide, se bloquea.
- Los navegadores no hablan con los nodos; obtienen la media de la pasarela. Los clientes de escritorio intentan primero con los nodos y recurren a la pasarela.

### 3.1 Portero y administrador (F1)

El nodo son dos programas (ADR-031, ADR-035). El **administrador** comprueba, firma y guarda. El **portero** (`crates/social-net`) conecta con otros nodos y transporta bytes que no interpreta.

- **Canal.** El administrador arranca el portero y le habla por su entrada y salida estándar. Si el canal se cierra, el portero termina. El formato está en `crates/social-link`: 4 bytes de longitud, 1 de tipo y los campos, con 1 MiB de contenido como máximo.
- **Órdenes:** `Start`, `Dial`, `Request`, `Respond`, `Refuse`, `Disconnect`. **Avisos:** `Ready`, `Listening`, `ListenFailed`, `DialFailed`, `Connected`, `Disconnected`, `Incoming`, `Response`, `Failed`.
- **La red está cerrada hasta `Start`.** Esa orden fija las direcciones y el máximo de conexiones.
- **Entre porteros:** protocolo `/social/node/1`. Un flujo por petición; cada sentido lleva 4 bytes de longitud (sin signo, el byte alto primero) y el contenido. Cada dirección se atiende por QUIC y por TCP (Noise y Yamux) con el mismo puerto; quien llama prueba QUIC y después TCP. `ListenFailed` significa que falló al menos uno de los dos.
- **Topes de entrada:** 4 conexiones por dirección de origen (en IPv6, por red /64), 16 a medio abrir, y las que fije `Start` en total. La llave de transporte es gratis, así que contar solo por llave no frenaría a nadie. La dirección solo vive en memoria mientras dura la conexión (I-4).
- **Las llamadas propias van aparte:** 32 plazas que nadie de fuera puede ocupar, para que el nodo siempre llegue a los testigos. Repetir una llamada en curso o ya conectada no abre otra conexión: gastaría plazas en el otro nodo.
- **Peticiones:** 4 a la vez por nodo en cada sentido (8 flujos por conexión), 30 s cada una, y 64 sin contestar entre todas las que llegan por conexiones ajenas. Cada conexión puede ocupar unos 8 MiB; cuenta para elegir el máximo de `Start`. Una conexión sin uso se cierra a los 10 minutos.
- **La llave de transporte** nace en memoria en cada arranque. No dice quién es el nodo: eso lo comprueba el administrador.
- **IP (I-4).** El portero no escribe registros. Al administrador solo le dice sus propias direcciones y las que él mismo mandó llamar, nunca la de quien se conecta.

**Falta:** bloquear a quien reincide (§3), que también tiene que vivir en el portero porque el administrador no ve la dirección; y relevo y conexión directa entre dos casas. Un nodo sin puerto abierto puede llamar a uno que sí lo tenga, y por esa conexión se piden cosas los dos.

### 3.2 Lo que se dicen dos administradores (F1)

Está en `services/registry` (`node`). Cada mensaje es un byte de tipo y los campos; las entradas viajan en sus bytes canónicos (`06` §11).

| Petición | Contenido | Respuesta |
| :-- | :-- | :-- |
| 1 `Hello` | Llave del nodo (32), `expires_at` (8, el byte alto primero) y firma (64) | 1 `Hello`, con los mismos campos del otro |
| 2 `Sign` | Una entrada sin confirmar | 3 `Signed`: conjunto (8) y firma (64); o 4 `Confirmed`, con la entrada confirmada |
| 3 `Confirmed` | Una entrada confirmada | 2 `Done` |
| 4 `Summary` | Nada | 6 `Summary`: conjunto (8), `id` del cambio (32) y huella de lo confirmado (32) |
| 5 `WitnessSet` | Número (8) | 7 `WitnessSet`, con sus bytes |
| 6 `Ids` | Conjunto límite (8) y último identificador conocido (32) | 8 `Ids`: los siguientes, en orden, hasta 32 000 |
| 7 `Entry` | Identificador (32) y byte desde el que falta (4) | 9 `Part`: tamaño total (4) y hasta 1 MiB |

A las peticiones 5 y 7 se contesta 10 `Missing` si no se tiene. A todas menos `Hello` se puede contestar también 5 `Error`, con un código estable.

- **Quién es cada nodo.** `Hello` firma `SHA-256(JCS(["social/node/v1", llave de transporte en hexadecimal, expires_at]))` con la llave del nodo. La llave de transporte no se envía: es la de esa conexión, así que copiar la firma en otra no sirve. Vale 24 horas, con 10 minutos de margen entre relojes, y se renueva a la mitad.
- **Primero, presentarse.** Se presenta quien llama. Se corta a quien pida otra cosa antes, envíe un mensaje roto, no se presente en 60 s o conteste con una llave distinta de la conocida.
- **Llave de un testigo.** Es la misma con la que firma la lista. Cada uso firma un dominio distinto.
- **Quien contesta a `Hello` espera** a la primera petición del otro antes de pedirle o repartirle nada: hasta entonces no sabe si ya lo reconoce.
- **Entrada nueva.** El nodo que la recibe la pide firmar a los testigos conectados, comprueba cada firma, y con más de dos tercios la guarda y la reparte. Si no llega a ese número contesta `E_WITNESSES_UNAVAILABLE` y vale reintentar con la misma entrada.
- **Turnos.** El administrador hace como mucho 3 peticiones a la vez a un mismo nodo, más `Hello`. Las demás esperan.
- **Reparto.** Todo nodo comprueba lo que recibe (I-9) y, si es nuevo, lo pasa a los demás en el mismo orden.
- **Ponerse al día.** `06` §11.8. Con dos nodos a la vez como mucho y 20 minutos con cada uno. Los cambios de testigos que trae otro nodo cualquiera tienen sus propios dos turnos, y solo los ocupa un cambio nuevo con firmas buenas. Si el reparto pierde algo, llega así. Un testigo debe tener configurados a otros testigos.
- **Cortes.** Los hace el testigo único al pasar cada hora fija, si algo cambió o si el último tiene 12 horas (ADR-043).
- **Estado.** El administrador sabe si el portero vive, si escucha, cuántos nodos hay conectados y si está al día, para que la interfaz diga cuál de los dos falla.
- **IP (I-4).** El administrador no guarda ni escribe ninguna dirección. Las que el operador configura están solo en memoria.

**Falta:** acordar los cortes entre varios testigos.

### 3.3 El programa del nodo (F1)

`social-node` (`services/registry`, ADR-039) enciende las dos mitades y el canal de la pasarela (`06` §11.9). Se usa como dice `docs/runbooks/nodo.md`.

- **Si el portero se cierra,** se vuelve a abrir, con una espera de 1 s que se dobla hasta 60 s. La lista sigue funcionando mientras tanto.
- **Estado.** Deja escrito en su carpeta si la lista responde, si el portero vive y escucha, cuántos nodos hay conectados y si está al día, sin direcciones ni llaves. Se escribe al cambiar y cada 10 s; con más de 30 s sin novedades, el nodo está apagado.
- **Entrada de la app.** Dos operaciones por HTTP, solo desde el mismo equipo (`06` §11.10, ADR-042).
- **Carpeta privada.** Guarda la llave del nodo, el estado y el archivo de niveles. No admite dos nodos a la vez.
- **Llaves de la red.** Van en el software cuando el responsable las cree. Hasta entonces, `SOCIAL_NODE_NETWORK` da un archivo.

## 4. Durabilidad y réplicas

La disponibilidad de un dato con `r` réplicas en nodos que están en línea una fracción `p` del tiempo es `1 − (1 − p)^r`.

| Tipo de nodo | `p` | `r` = 3 | `r` = 10 |
| :-- | :-- | :-- | :-- |
| Portátil doméstico | 0,3 | 65,7% | 97,2% |
| Escritorio encendido de día | 0,6 | 93,6% | 99,99% |
| Servidor | 0,99 | 99,9999% | — |

Conclusión: la red comunitaria sola no garantiza los datos en sus primeras etapas.

**Política**

1. **Copia ancla.** Toda la media tiene siempre una copia operada por el proyecto: en la alfa, una carpeta de la pasarela (ADR-053); después, almacenamiento de objetos. Es la fuente de verdad de durabilidad.
2. **Réplicas comunitarias.** Objetivo de 3 réplicas por fragmento, repartidas en nodos de redes distintas.
3. **Reparación.** Cuando un nodo falla auditorías o desaparece, el coordinador reasigna sus fragmentos desde la copia ancla.
4. **Retirada del ancla.** Solo en F5, y solo si la disponibilidad medida de las réplicas comunitarias supera el objetivo durante 90 días. Entonces se introduce codificación de borrado.

## 5. Formato de almacenamiento y cifrado

1. **Clave de contenido.** Cada archivo recibe una clave aleatoria de 256 bits.
2. **Cifrado.** XChaCha20-Poly1305 por bloques de 256 KiB, con el número de bloque autenticado.
3. **Direccionamiento.** El texto cifrado se identifica por su hash BLAKE3. La estructura en árbol de BLAKE3 permite probar un bloque sin tener el archivo entero.
4. **Servicio de claves.** Guarda `cid → clave`. Entrega la clave a cualquier lector mientras el contenido sea público y esté vigente.
5. **Borrado y retirada.** Borrar la clave inutiliza todas las réplicas en todos los nodos a la vez. Los nodos eliminan los fragmentos en su siguiente limpieza.

Consecuencias:

- El operador de un nodo no puede leer lo que guarda, lo que reduce su exposición legal.
- El servicio de claves es una pieza central que puede negar el acceso. Es una concesión consciente para poder cumplir con borrados y retiradas legales. Su descentralización (custodia umbral) es trabajo de F5.

La elección exacta entre el árbol nativo de BLAKE3 y un manifiesto propio se decide en la primera tarea de F3 con un ADR.

## 6. Auditorías de almacenamiento y crédito

**Qué cuenta:** solo los fragmentos que el coordinador asignó a ese nodo. Un nodo no puede declarar datos por su cuenta.

**Desafío**

1. El coordinador elige un nodo, un fragmento asignado y un bloque al azar, y envía un reto con un valor aleatorio.
2. El nodo responde con el bloque y su prueba de pertenencia.
3. El plazo es de 10 segundos más la latencia medida de ese nodo.
4. El coordinador verifica contra el hash conocido.

**Reglas**

- Los desafíos llegan en momentos impredecibles, varias veces al día por nodo.
- Un nodo PAUSADO por el gobernador responde "en pausa". No se penaliza, pero ese tiempo no genera crédito.
- Tres fallos seguidos: se reasignan sus fragmentos y se anula el crédito de la ventana.
- El crédito se mide en **GB·hora auditados**. Es la única entrada del cálculo de puntos (`09` §3).
- No se premia el tráfico servido: es trivial descargarse a uno mismo.
- No se premia el tiempo encendido autodeclarado.

**Ataques conocidos y respuesta**

| Ataque | Respuesta |
| :-- | :-- |
| Un operador con muchos nodos falsos | El tope de puntos es por billetera, y hay una billetera por humano. |
| Guardar una sola copia y responder desde varios nodos | Asignación por coordinador a redes distintas; plazo corto; tope por humano. |
| Pedir el bloque a otro nodo al recibir el reto | Plazo ajustado a la latencia. Riesgo residual aceptado en F3 y F4. |
| Colusión con el coordinador | El coordinador es del proyecto. Registro auditable de asignaciones y auditorías. |

## 7. Seguridad del nodo

1. El nodo no ejecuta código recibido de la red. Nunca.
2. Escribe solo dentro de su directorio de datos.
3. Las actualizaciones van firmadas y la app verifica la firma antes de instalar.
4. Los binarios se firman con certificados de código en Windows y macOS (`11` §6).
5. El nodo se puede pausar y desinstalar por completo con una sola acción, y al desinstalar se borra todo lo que almacenó.
6. La interfaz muestra en todo momento: estado del gobernador, GB almacenados, GB escritos hoy, ancho de banda usado y motivo de la última pausa.

## 8. Fuera de alcance hasta F5

- Cómputo distribuido y GPU.
- Difusión de eventos por gossip.
- Réplica del archivo de eventos de texto en nodos.
- Codificación de borrado.
