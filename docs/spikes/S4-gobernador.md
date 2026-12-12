# Spike S4 — Gobernador de recursos

**Estado:** en curso. El prototipo está listo y probado en Linux sin entorno gráfico, en un portátil con Windows (sin temperatura ni latencia de extremo a extremo) y, en parte, en un Linux de escritorio (§3.2: temperatura y red medida leídas; sin actividad, batería ni latencias). Falta macOS: no hay equipo Apple disponible, y el responsable decidió en G0 (2026-12-11) medirlo en F3. El spike sigue abierto hasta entonces, y con él la excepción de `mach` en `deny.toml`.

**Pregunta (`12` F0-S4):** ¿se pueden leer de verdad, en cada sistema, la batería, la red medida, la temperatura y la actividad del usuario, con qué latencia y con qué crates?

## 1. Prototipo

`tools/governor-probe` (`pnpm spike:gobernador [segundos] [archivo]`). Lee cada señal una vez por segundo durante 10 minutos por defecto, mide cuánto tarda cada lectura, anota cada cambio y escribe un informe de texto. El informe no lleva nombre del equipo, usuario, direcciones de red ni números de serie (I-4).

| Señal | Windows | macOS | Linux |
| :-- | :-- | :-- | :-- |
| Batería y corriente | `starship-battery` | `starship-battery` | `starship-battery` |
| Red medida | `windows`: `NetworkInformation`, costo de la conexión | No se prueba (ver §3) | `zbus`: propiedad `Metered` de NetworkManager |
| Temperatura | `sysinfo` (sensores, si el sistema los expone) | `sysinfo` y `ProcessInfo.thermalState` (`objc2-foundation`) | `sysinfo` (`/sys/class/thermal` y hwmon) |
| CPU y memoria | `sysinfo` | `sysinfo` | `sysinfo` |
| Disco libre | `sysinfo` | `sysinfo` | `sysinfo` |
| Actividad del usuario | `user-idle` (última entrada, `GetLastInputInfo`) | `objc2-core-graphics`: `CGEventSourceSecondsSinceLastEventType` | `zbus`: `IdleHint` de logind |

Las dependencias de cada sistema van por `cfg` de destino: Linux no compila nada de Windows ni de macOS y no necesita bibliotecas de X11 ni de D-Bus en C. El prototipo compila sin avisos de `clippy` para Linux, Windows (`x86_64-pc-windows-msvc`) y macOS (`aarch64-apple-darwin`).

**Diferencia con el enunciado:** el enunciado pide leer «desde un proceso Tauri». El prototipo es un ejecutable de Rust normal. Las API que usa son las mismas en un proceso Tauri sin sandbox, que es como se distribuirá el nodo de escritorio. La única diferencia real aparece si la app de macOS se distribuye con App Sandbox (Mac App Store): entonces cambian el acceso a IOKit y a los sensores. Se comprobará al empaquetar la app (F1-T23).

## 2. Crates

| Crate | Versión | Licencia | Última publicación | Descargas recientes | Valoración |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `starship-battery` | 0.12.0 | ISC | 2026-09-27 | 0,5 M | Mantenido (fork del crate `battery`, abandonado). |
| `sysinfo` | 0.40.4 | MIT | 2026-11-16 | 66 M | Muy mantenido. Se usa sin las funciones de GPU, red y usuarios. |
| `windows` | 0.62.2 | MIT o Apache-2.0 | 2025-10-06 | 122 M | Oficial de Microsoft. Las API WinRT se llaman sin `unsafe`. |
| `objc2-foundation` | 0.3.2 | MIT | 2025-10-04 | 63 M | Mantenido. |
| `zbus` | 6.5.0 | MIT | 2026-11-20 | 46 M | Muy mantenido. La versión 6 no tiene API bloqueante; se usa `zbus::block_on`. |
| `objc2-core-graphics` | 0.3.2 | Zlib, Apache-2.0 o MIT | 2025-10-04 | — | Mantenido (mismo proyecto que `objc2-foundation`). Expone la llamada de inactividad de macOS sin `unsafe`. |
| `user-idle` | 0.6.0 | MIT o Apache-2.0 | 2023-10-18 | 0,08 M | **Sin publicaciones desde 2023.** Solo se usa en Windows, donde envuelve `GetLastInputInfo`. En macOS arrastra `IOKit-sys`, `CoreFoundation-sys` y `mach` 0.1.2 y 0.3.2, las dos con el aviso [RUSTSEC-2020-0168](https://rustsec.org/advisories/RUSTSEC-2020-0168) (sin mantenimiento): por eso en macOS se sustituyó por `objc2-core-graphics`. **No es candidato para el gobernador.** |

Desde el 2026-11-26 `deny.toml` usa `unmaintained = "all"` (decisión del responsable): también fallan los crates sin mantenimiento transitivos. `mach` haría fallar el control: aunque `user-idle` solo se declara para Windows, `cargo deny` une las dependencias de todos los destinos y cuenta las de macOS de `user-idle`; limitar `[graph] targets` no lo evita (comprobado). Por eso `deny.toml` lleva una excepción justificada para RUSTSEC-2020-0168, que se retira al cerrar el spike. Para el gobernador real, la inactividad en Windows necesita otra vía: `GetLastInputInfo` del crate `windows` es una función `unsafe`, y el espacio de trabajo prohíbe `unsafe`. Hay que elegir entre un crate envoltorio mantenido o una excepción revisada con ADR; se decide al implementar `crates/social-governor`.

## 3. Resultados

### 3.1 Linux sin entorno gráfico (contenedor de CI)

Ubuntu 24.04, x86_64, 15 s. Sin batería, sin NetworkManager, sin logind y sin sensores de temperatura: las cuatro señales salen «no disponible», sin errores, y el gobernador aplicaría la regla de respaldo (`08` §2.1). CPU, memoria y disco libre se leen bien: lectura mediana de 0,16 ms y 0,57 ms, máxima de 1,84 ms y 0,96 ms.

Este caso es el de un servidor: confirma que la sonda no falla cuando faltan las señales, pero no dice nada de un equipo de escritorio.

### 3.2 Windows, macOS y Linux de escritorio

Windows: medido el 2026-12-09 (sin temperatura; sin latencia de extremo a extremo; solo se probó un sentido de cada cambio). Mac: pendiente, no hay equipo Apple disponible. Linux de escritorio: medición parcial el 2026-12-09 (falta actividad, batería y latencia de detección).

| Equipo | Batería y corriente | Red medida | Temperatura | Actividad | Latencia de detección |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Portátil con Windows | Se lee (600/600); detectó el desenchufe | Se lee (600/600); detectó el cambio a medida | No disponible (600/600) | Se lee (600/600); 6 cambios de reposo y uso | Sin medir de extremo a extremo; la sonda añade como mucho 1 s más la lectura (cota por construcción) |
| Mac | Pendiente: sin equipo | | | | |
| Linux de escritorio (torre) | No hay batería: «no disponible» las 600 veces | Se lee (600/600): «no medida» | Se lee (600/600), mediana 5,9 ms, máx. 8,9 ms | No medida: la sonda corrió por SSH y leyó esa sesión («en uso» 600/600) | Sin cambios que medir |

#### Portátil con Windows (equipo del responsable)

Windows 11 Home, x86_64, en batería al final de la prueba. 600 s. Binario compilado desde `main` el
2026-12-09 (`x86_64-pc-windows-gnu`, SHA-256
`14d9a7f2b9556cac03d10b9386c2dcd3befc0b01326e85f8e8323c077bc55496`).

| Señal | Válidas | No disponible | Errores | Mediana (ms) | Máxima (ms) |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Batería y corriente | 600 | 0 | 0 | 4,09 | 24,98 |
| Red medida | 600 | 0 | 0 | 10,43 | 124,75 |
| Temperatura (sensores) | 0 | 600 | 0 | 9,82 | 105,00 |
| Estado térmico del sistema | 0 | 600 | 0 | 0,00 | 0,00 |
| CPU y memoria | 600 | 0 | 0 | 0,76 | 335,00 |
| Disco libre | 600 | 0 | 0 | 2,43 | 97,22 |
| Actividad del usuario | 600 | 0 | 0 | 0,00 | 0,05 |

Cambios que registró la sonda (segundos desde el inicio):

| s | Cambio |
| :-- | :-- |
| 29,4 | Corriente: llena (con corriente) → descargando (sin corriente) |
| 130,1 | Red medida: no medida → medida |
| 242,2 / 252,2 | Actividad: en uso → en reposo → en uso |
| 326,2 / 385,3 | Actividad: en uso → en reposo → en uso |
| 541,3 / 543,3 | Actividad: en uso → en reposo → en uso |

Lectura:

- **Batería y red medida funcionan en Windows.** La sonda vio el desenchufe y el paso a red medida.
  La red medida se probó marcando a mano como «de uso medido» el wifi de la casa en
  Configuración (el responsable anotó las 11:45 p. m.; la sonda lo vio a los 130 s de empezar, que
  según la hora de escritura del archivo en el portátil, que no figura en el informe, cae hacia las 11:44:40 p. m.: coherente con la hora anotada, sin valor como medida de latencia). No se probó el sentido
  contrario (volver a enchufar, desmarcar la red) ni el punto de acceso del celular.
- **Latencia de detección.** La sonda detecta un cambio como mucho 1 s más la lectura después de
  que Windows lo publica. No se midió por separado cuánto tarda Windows en publicarlo: las horas
  del responsable son a minuto. Con lecturas medianas de 4 y 10 ms, la sonda no es el cuello de
  botella para el límite de 5 s de `08` §2.2.
- **Lecturas lentas ocasionales.** Las máximas llegan a 125 ms (red medida) y 335 ms (CPU y
  memoria) con un equipo en uso y al 77 % de memoria. Siguen muy por debajo de 5 s, pero el
  gobernador no debe leer todo en el mismo hilo que atiende la red.
- **Porcentaje de batería.** Empezó «llena (con corriente)» y terminó en 81 % tras unos nueve minutos sin corriente. Lo más probable es un límite de carga del fabricante; si el gobernador usa el porcentaje, debe tratar «llena» como estado y no como 100 %.
- **Temperatura no disponible**, como anticipaba `08` §2.1: en Windows se usa la regla de respaldo
  (carga de CPU sostenida).
- **Actividad** funciona: reposo tras 60 s sin entrada (umbral de la sonda) y vuelta a «en uso»
  con la primera entrada. Va por `user-idle`, que no sirve para el gobernador real (§2).

#### Linux de escritorio (torre del responsable)

Ubuntu 24.04, kernel 7.0, x86_64, GNOME sobre X11 con inicio de sesión automático, NetworkManager
1.46, conexión por cable, sin batería. 600 s, compilado con Rust 1.97.0 (el del repositorio).

| Señal | Válidas | No disponible | Errores | Mediana (ms) | Máxima (ms) |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Batería y corriente | 0 | 600 | 0 | 0,03 | 0,08 |
| Red medida | 600 | 0 | 0 | 0,82 | 1,18 |
| Temperatura (sensores) | 600 | 0 | 0 | 5,87 | 8,87 |
| Estado térmico del sistema | 0 | 600 | 0 | 0,00 | 0,00 |
| CPU y memoria | 600 | 0 | 0 | 0,08 | 0,44 |
| Disco libre | 600 | 0 | 0 | 0,70 | 1,05 |
| Actividad del usuario | 600 | 0 | 0 | 0,50 | 0,78 |

Lectura:

- **Todas las lecturas por debajo de 10 ms.** El límite de 5 s de `08` §2.2 no depende del costo
  de leer.
- **Batería y estado térmico** salen «no disponible» sin errores, como se espera en un escritorio;
  el gobernador aplicaría la regla de respaldo.
- **Red medida** se lee de NetworkManager. Con cable devuelve «no medida», lo esperado. No se
  probó un cambio (la torre no tiene wifi que alternar).
- **Actividad del usuario: no medida en la sesión gráfica.** La sonda se ejecutó por SSH, así
  que `session/auto` apuntó a la sesión SSH. Para una sesión de terminal, logind calcula el
  reposo con el último acceso a esa terminal y el umbral `IdleActionSec` (30 minutos por
  defecto); la corrida duró 10 minutos desde que se tecleó el comando, así que quedó en «en uso»
  las 600 lecturas, como cabía esperar. La app de escritorio corre dentro de la sesión
  gráfica, así que este resultado no dice si GNOME publica `IdleHint`. Queda una lección para el
  gobernador: si un proceso puede no pertenecer a la sesión gráfica (servicio, arranque sin
  interfaz), no lee el reposo del escritorio sino el de su propia terminal: debe buscar la sesión gráfica
  del asiento en vez de usar la propia. La torre no
  tiene pantalla ni teclado (su sesión gráfica es la de inicio automático, vacía), así que no se
  puede repetir allí: la actividad en un Linux de escritorio usado por una persona queda sin
  medir.
- **No hubo cambios** en los 10 minutos, así que esta corrida no mide latencia de detección.

## 4. Qué se espera y qué queda abierto

- **Latencia.** La sonda detecta un cambio como mucho un intervalo (1 s) más el tiempo de lectura después de que el sistema lo publica. Las lecturas medianas van de menos de 1 ms (Linux) a 10 ms (Windows), con máximas de hasta 335 ms en Windows: la sonda no compromete el límite de 5 s de `08` §2.2. Lo que ninguna prueba real midió todavía es cuánto tarda cada sistema en publicar el cambio; hace falta un cronometraje con marca de tiempo del cambio físico.
- **Temperatura en Windows.** `08` §2.1 ya dice que no hay API fiable, y la prueba lo confirmó: `sysinfo` no la leyó ninguna de las 600 veces. Se usa la regla de respaldo: carga de CPU sostenida.
- **Red medida en macOS.** `NWPathMonitor` necesita los enlaces del framework Network, que este prototipo no incluye. Hasta medirlo, macOS aplica la regla de respaldo: red medida salvo Ethernet.
- **Actividad en Linux.** `IdleHint` de logind solo se activa cuando el escritorio declara el reposo, con su propio retraso. Si resulta poco fiable, el gobernador usa la carga de CPU como en el respaldo.

Cuando lleguen las mediciones reales se completa §3.2, se actualiza la tabla de `08` §2.1 y se cierra el spike.
