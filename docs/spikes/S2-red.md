# Spike S2: red entre nodos

> Estado: **parcial.** De los cinco pedidos de `docs/12` (F0-S2) se cumple uno: 100 MB por
> relevo con verificación BLAKE3 por bloques. La tasa de conexión directa **no se midió de forma
> válida** (§4), no hubo dos redes domésticas, no se midió el consumo del relevo y no se revisaron
> las alternativas de transferencia de bloques. El responsable lo aceptó como parcial en G0
> (2026-12-11); lo pendiente (§6) se mide antes de cerrar el diseño de F3.

## 1. Pregunta

Según `docs/12` (F0-S2): dos nodos rust-libp2p en redes domésticas distintas; tasa de éxito de
conexión directa frente a relevo; consumo de un relevo; transferencia de 100 MB con
verificación BLAKE3 por rangos; estado actual de las alternativas de transferencia de bloques
(`docs/08` §3).

## 2. Método

Sonda `sonda-red` (rust-libp2p 0.57.1) con tres modos: relevo (relay v2), nodo que escucha y
nodo que conecta. El nodo que conecta llega al otro por el relevo, intenta la conexión directa
con DCUtR durante 30 s y descarga 100 bloques de 1 MiB de datos sintéticos. Cada bloque se
compara con su hash BLAKE3 de un manifiesto. El informe que escribe no guarda direcciones IP.

**La sonda no entra al repositorio** (decisión del responsable, 2026-11-26): libp2p trae su
propia criptografía, incluido `ring`, que `deny.toml` prohíbe en todo el grafo, y con QUIC
también `aws-lc-rs`. Ver §5.1. Se entrega aparte, con estas huellas SHA-256:

| Archivo | SHA-256 |
| :-- | :-- |
| `sonda-red.exe` (Windows, nodo que conecta) | `b4a32f3f39cd9ad02e2bccebe1eff970387782a77d30bbc1a834451881db74bb` |
| `sonda-red-linux` (estático) | `8b1536e3af1afe1e32ca0148efda0630537d97feb53bf3154288af12845a4808` |

En la torre se usó otro binario, compilado allí desde el código fuente con un cambio de 7 líneas
en el modo relevo (vuelve a declarar la IP pública cuando UPnP informa que perdió el puerto; sin
él, el relevo rechazaba reservas). Ese cambio no está en el código entregado y del binario no se
guardó huella: **no es reproducible**. El protocolo entre nodos no cambió.

El modo relevo sube los límites por circuito a 30 minutos y 1 GiB (los de la biblioteca son
2 minutos y 128 KiB) para que quepan los 100 MB. Cualquier lectura de costo del relevo debe
tenerlo en cuenta.

### 2.1 Montaje (2026-12-09)

| Papel | Equipo | Red |
| :-- | :-- | :-- |
| Relevo | Torre Linux del responsable | Internet de casa; puerto 4001 abierto por UPnP |
| Nodo A (sirve los datos) | La misma torre | Internet de casa |
| Nodo B (descarga) | Portátil Windows 11 del responsable | Datos móviles del celular (operador colombiano) |

Tailscale se desconectó en el portátil durante la prueba: con los dos equipos en esa red
privada, la conexión «directa» iría por su túnel y el resultado sería falso.

**Error de montaje.** Con el relevo en la misma red que el nodo A, el relevo no ve la dirección
pública del nodo A. La sonda la declaró a mano con `Swarm::add_external_address`, pensando que
DCUtR la usaría. No la usa: ese método emite `ExternalAddrConfirmed` (libp2p-swarm 0.48.0), y
libp2p-dcutr 0.15.0 solo toma candidatas de `NewExternalAddrCandidate`. El revisor lo reprodujo:
el nodo A ofreció solo la dirección que vio el relevo. Además los dos nodos llegaron al relevo
por TCP, así que solo se intercambiaron direcciones TCP y **QUIC no se intentó** (`docs/08` §3
lo pone como transporte principal). La sonda no registra las direcciones ofrecidas.

## 3. Resultados

| # | Modo | Conexión por relevo | Directa (DCUtR) | Transferencia (104,9 MB) | BLAKE3 |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1 | Directa si se puede | 0,3 s | No (sin respuesta en 30 s) | 47,2 s · 17,8 Mbit/s | 100/100 |
| 2 | Directa si se puede | 0,2 s | No | 62,5 s · 13,4 Mbit/s | 100/100 |
| 3 | Directa si se puede | 0,4 s | No | 24,9 s · 33,6 Mbit/s | 100/100 |
| 4 | Solo relevo | 0,2 s | — | 23,3 s · 35,9 Mbit/s | 100/100 |

En el contenedor (relevo y dos nodos en la misma máquina) los dos modos transfieren y verifican
los 100 MB; solo demuestra que la sonda funciona.

## 4. Lectura

- **Conexión directa: sin dato válido.** Las 3 corridas con DCUtR fallaron, pero por el error
  de §2.1 el nodo B intentó una dirección que no era la pública de A, sobre TCP. El 0 de 3 no
  mide el atravesamiento de NAT ni dice nada de QUIC.
- **Relevo: 4 de 6 intentos ese día.** Los dos primeros no llegaron al relevo porque el router
  había cerrado el puerto UPnP (§5.2). Las 4 corridas que llegaron conectaron en menos de medio
  segundo. Son cuatro corridas en diez minutos, con un operador y un router, y el relevo
  compartía máquina con el nodo A: solo un tramo cruzó internet (con un relevo del proyecto
  cruzan dos).
- **Integridad:** 400 de 400 bloques coincidieron con el manifiesto de su propio emisor. La sonda
  usa una lista plana de 100 hashes que pide al mismo par que sirve los datos, sin ligarla a
  ningún identificador, y no hubo ninguna corrida con un bloque alterado. No valida el diseño de
  `docs/08` §5, que deja abierta la elección entre el árbol de BLAKE3 y un manifiesto propio.
- **Velocidad:** 13 a 36 Mbit/s. Las cuatro transferencias fueron por el relevo; no se midió
  ningún enlace por separado, así que no se puede decir dónde está el cuello de botella.
- **Qué caso se midió:** según `docs/08` §2.2 un nodo en red medida pasa a PAUSADO, así que un
  equipo con datos del celular no opera como nodo. Lo medido se parece más a un cliente de
  escritorio, cuyo respaldo según `docs/08` §3 es la pasarela.
- **Consumo de un relevo: no medido.** El contador de la torre incluye el resto de sus
  servicios. Por cada 100 MB transferidos, el relevo mueve al menos 100 MB de bajada y 100 MB de
  subida.

## 5. Hallazgos

### 5.1 libp2p frente a I-8 y `deny.toml`

`libp2p` 0.57 depende, en cualquier combinación de transportes probada, de `ring` (vía `snow`,
de `libp2p-noise`), prohibido en todo el grafo, y arrastra `ed25519-dalek`, `x25519-dalek`, `sha2`,
`hkdf` y otros que la lista de I-8 reserva a `social-crypto`. Con QUIC añade `aws-lc-rs` y
`rustls`. El choque no es solo con `bans`: también con `unmaintained = "all"` (`paste`) y, si se
usa UPnP, con la lista de licencias (MPL-2.0). La llave del nodo la genera y usa
`libp2p-identity`. `docs/08` elige libp2p sin decir cómo encaja con I-8. Hay que decidirlo con
ADR antes de F3 (`docs/15`, D-20).

### 5.2 UPnP

El router abrió el puerto 4001 por UPnP, pero la regla caducó a la hora sin renovarse y el log
informó varias veces «se perdió el puerto» aunque la regla seguía activa. El nodo de F3 no
debe fiarse de UPnP: necesita comprobar su alcance desde fuera (AutoNAT) y tratar la pérdida
de la regla.

## 6. Pendiente

- **Conexión directa:** repetir con, como mínimo, un relevo fuera de las dos redes (o
  candidatas emitidas como `ToSwarm::NewExternalAddrCandidate` por `identify` o por un comportamiento propio de la sonda; `add_external_address` no sirve), llegada al relevo también
  por QUIC, registro en los dos nodos de las direcciones ofrecidas, y dos redes domésticas.
- **Consumo aislado de un relevo.**
- **Alternativas de transferencia de bloques** (estado actual frente a petición-respuesta propia
  con BLAKE3 por rangos): trabajo de escritorio, no necesita equipos.
- **Cuándo:** antes de cerrar el diseño de F3. El responsable aceptó S2 como parcial en G0 (2026-12-11).
