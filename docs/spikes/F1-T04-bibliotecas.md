# Spike de F1-T04: bibliotecas para la verificación

Pruebas hechas el 2026-12-22, fuera del repositorio y con datos sintéticos. Sirven de base a ADR-030, ADR-031 y ADR-032.

## 1. Pruebas de pertenencia

| Opción | Resultado |
| :-- | :-- |
| Semaphore v4, en Rust o TypeScript | Descartada: depende de BN254, que la Ethereum Foundation [pidió tratar como insegura](https://blog.ethereum.org/2026/12/06/bn254-security-warning). No hay ataque publicado |
| Semaphore en otra curva o en Halo2 | Descartada: circuito propio (ADR-003) |
| Credenciales BBS | Descartadas: necesitan un firmante (ADR-028) |
| `semaphore-rs` 0.6.2 de World, con ProveKit | **Elegida para probarla en la alfa** |

`semaphore-rs` no es Semaphore v4: la identidad usa dos secretos y el árbol tiene profundidad 30. Sus pruebas se basan en funciones hash, sin ceremonia inicial. Sigue usando la aritmética de `arkworks` sobre el campo numérico de BN254, pero su solidez no depende de esa curva sino de funciones hash.

| Dónde | Crear una prueba | Comprobarla |
| :-- | :-- | :-- |
| Linux, 4 núcleos | 0,12 a 0,19 s | 0,02 s |
| Chromium | 0,5 a 0,8 s | 0,10 a 0,15 s |
| Chromium con la CPU frenada 4 veces | 2,5 a 2,9 s | 0,4 a 0,5 s |

En todos los casos se rechazó la prueba al cambiar la llave de la cuenta. La prueba ocupa unos 380 KB en JSON y el WASM unos 2 MB comprimido.

- **Auditoría de ProveKit:** [Least Authority, 2026-05-11](https://leastauthority.com/tools-for-humanity-zk-prover-updated-final-audit-report/). 12 hallazgos críticos y 2 altos, resueltos. Queda sin resolver uno medio (S): una prueba admite varias codificaciones.
- **Sin auditoría encontrada:** la unión de Semaphore con ProveKit, publicada el 2026-12-10.
- **No compila a WASM tal como se publica:** hubo que cambiar la carga de los datos del circuito.

## 2. Prueba de documento

El motor de ZKPassport también usa BN254, así que no debe dar nivel 3 mientras no cambie. ProveKit trae circuitos de ejemplo para pasaporte, sin evaluar. Lo decide D-23.

## 3. Tor dentro de la web

Página de prueba con `tor-js` 0.4.4 y una puerta de entrada compilada del commit `48ec7466` de `ethereum/tor-js`, contra la red Tor real, en el wifi de una casa. Una vuelta por equipo.

| Paso | Chrome en Windows | Chrome en Android |
| :-- | :-- | :-- |
| Conectar por primera vez | 4,5 s | 4,0 s |
| Primer mensaje | 2,3 s | 2,3 s |
| Segundo mensaje, por otro circuito | 2,0 s | 1,2 s |
| Volver a conectar | 1,6 s | 2,5 s |
| Mensaje después de volver | 1,9 s | 2,6 s |

Los tres mensajes de cada equipo salieron por Tor.

- **Revisión del código:** no se encontró nada malicioso. La puerta usa Arti oficial. La parte web usa una copia modificada (`voltrevo/arti`); su base es idéntica a los paquetes oficiales y 10 de sus paquetes cambian para funcionar en un navegador. El JavaScript publicado se reprodujo idéntico.
- **Exige HTTPS.** La entrada por defecto del paquete descarga el WASM de terceros, en contra de I-6; hay que usar la que lo sirve desde el propio sitio.

## 4. Sin comprobar

- `semaphore-rs` en un teléfono real, Firefox y Safari, y sus dependencias frente a I-8 y `deny.toml`.
- Tor con datos móviles, Firefox, Safari, iPhone, muchas personas a la vez y mensajes de 380 KB.
- Que el WASM publicado de `tor-js` salga de su código: no se pudo reconstruir en el entorno de trabajo. La versión publicada usa Arti 2.7, anterior a los arreglos de seguridad de la 2.8.
- Las bibliotecas de las que dependen se compararon con avisos conocidos, pero no se leyeron. Hay avisos abiertos que resolver antes de la alfa.
