# Spike S2: red entre nodos

> Estado: **medido con una aproximación** (relevo en la misma red que uno de los nodos). Falta la
> revisión de alternativas de transferencia de bloques (§6).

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

En la torre la sonda se compiló desde el código fuente, con un cambio de 7 líneas en el modo
relevo (vuelve a declarar la IP pública cuando UPnP informa que perdió el puerto; sin él, el
relevo rechazaba reservas). El protocolo entre nodos no cambió.

### 2.1 Montaje (2026-12-09)

| Papel | Equipo | Red |
| :-- | :-- | :-- |
| Relevo | Torre Linux del responsable | Internet de casa; puerto 4001 abierto por UPnP |
| Nodo A (sirve los datos) | La misma torre | Internet de casa |
| Nodo B (descarga) | Portátil Windows 11 del responsable | Datos móviles del celular (operador colombiano) |

Tailscale se desconectó en el portátil durante la prueba: con los dos equipos en esa red
privada, la conexión «directa» iría por su túnel y el resultado sería falso.

**Aproximación.** Con el relevo en la misma red que el nodo A, el relevo no ve la dirección
pública del nodo A. Se declaró a mano (IP pública de la casa y el mismo puerto local, como un
NAT que conserva el puerto) para que DCUtR tuviera a qué apuntar. Una medición limpia necesita
un relevo fuera de las dos redes; se hará con los relevos del proyecto en F3.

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

- **Conexión directa: 0 de 3** entre datos móviles y una casa. Con la aproximación de §2.1 el
  número no es definitivo, pero coincide con lo esperado para el NAT de un operador móvil.
- **El relevo es fiable:** 4 de 4 conexiones en menos de medio segundo y 400 de 400 bloques
  íntegros. La verificación BLAKE3 por rangos de 1 MiB funciona tal como la describe `docs/08`.
- **Velocidad variable** (13 a 36 Mbit/s); la corrida solo por relevo fue la más rápida, así
  que el cuello de botella parece la red móvil, no el relevo.
- **Consecuencia para `docs/08` §3:** con un celular en un extremo, el relevo no es un
  respaldo sino la ruta normal. Su ancho de banda es un costo principal que F3 debe planear.
- **Consumo de un relevo: no medido.** El contador de la torre incluye el resto de sus
  servicios. Por cada 100 MB transferidos, el relevo mueve al menos 100 MB de bajada y 100 MB de
  subida; la medida fina queda para F3.

## 5. Hallazgos

### 5.1 libp2p frente a I-8 y `deny.toml`

`libp2p` 0.57 depende, en cualquier combinación de transportes probada, de `ring` (vía `snow`,
de `libp2p-noise`), prohibido en todo el grafo, y arrastra `ed25519-dalek`, `x25519-dalek`, `sha2`,
`hkdf` y otros que la lista de I-8 reserva a `social-crypto`. Con QUIC añade `aws-lc-rs` y
`rustls`. `docs/08` elige libp2p sin decir cómo encaja con I-8. Hay que decidirlo con ADR antes
de F3 (`docs/15`, D-20).

### 5.2 UPnP

El router abrió el puerto 4001 por UPnP, pero la regla caducó a la hora sin renovarse y el log
informó varias veces «se perdió el puerto» aunque la regla seguía activa. El nodo de F3 no
debe fiarse de UPnP: necesita comprobar su alcance desde fuera (AutoNAT) y tratar la pérdida
de la regla.

## 6. Pendiente

- Alternativas de transferencia de bloques (estado actual frente a petición-respuesta propia
  con BLAKE3 por rangos): no revisadas en esta medición.
- Medición limpia de conexión directa con un relevo fuera de las dos redes, y con dos casas
  (no solo casa y móvil): F3.
- Consumo aislado de un relevo: F3.
