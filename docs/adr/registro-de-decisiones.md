# Registro de Decisiones de Arquitectura (ADR)

Este archivo es el **único** registro de ADR del proyecto. Cada decisión de arquitectura es una sección numerada, en orden.

**Reglas**

1. Un ADR aceptado solo se cambia con otro ADR que lo sustituya o lo amplíe. El anterior se conserva y se le anota el estado.
2. Un ADR nuevo se añade al final con el número siguiente y la plantilla de abajo. Lo propone un agente o una persona; lo acepta el responsable humano.
3. Si un ADR toca una invariante de `CLAUDE.md` / `ANTIGRAVITY.md` o un punto de `04-modelo-de-amenazas.md`, exige aprobación explícita del responsable humano.
4. En el mismo PR se actualizan los documentos, esquemas y vectores afectados.

**Plantilla**

```
## ADR-NNN. Título corto en forma de decisión

- **Fecha y estado.** AAAA-MM-DD. Propuesta | Aceptada | Sustituida por ADR-XXX | Rechazada. Tarea relacionada: F?-T??.
- **Contexto.** Qué problema hay y qué restricciones aplican. Citar documentos, hallazgos o informes de spike.
- **Decisión.** Qué se hace, en frases claras.
- **Descartado.** Cada alternativa con su motivo.
- **Consecuencias.** Qué mejora, qué empeora, qué riesgo se acepta.
- **Invariantes y amenazas.** Qué invariante o punto de `04` toca, si toca alguno.
```

**Estado.** ADR-001 a ADR-015 salen de la auditoría del 2026-11-23 y el responsable los confirmó en la compuerta G0 el 2026-12-11, con dos notas: ADR-003 queda ligado a D-23 (el proveedor de documento candidato no tiene auditoría pública) y ADR-005 a D-20 (la llave del nodo de libp2p). ADR-016 a ADR-019 son decisiones del responsable del proyecto. ADR-020 y ADR-021 salen de F0-T06 y F0-T07 y los aceptó el responsable el 2026-11-24. ADR-022 y ADR-023 son decisiones del responsable del 2026-12-11 (D-19 y D-21). ADR-024 es una decisión del responsable del 2026-12-11 (D-22). ADR-025 sale de F1-T02 y lo aprobó el responsable el 2026-12-12. ADR-026 sale de F1-T03: el responsable aprobó el plan el 2026-12-12 y acepta al fusionar lo que el PR añadió. ADR-027 es una decisión del responsable del 2026-12-13 (D-25). ADR-028 y ADR-029 son decisiones del responsable del 2026-12-16; ADR-028 sustituye en parte a ADR-012 y amplía ADR-001. ADR-030, ADR-031 y ADR-032 salen de F1-T04: recogen decisiones del responsable del 2026-12-22 y añaden propuestas que cada uno señala; se aceptaron al fusionar su PR el 2026-12-23. ADR-033 sale de F1-T04 y se aceptó al fusionar su PR el 2026-12-26. ADR-034 sale de F1-T28: recoge una decisión del responsable del 2026-12-25 y se aceptó al fusionar su PR el 2026-12-26. ADR-035 sale de F1-T28 y se aceptó al fusionar su PR el 2026-12-26. ADR-036 a ADR-039 salen de F1-T28 y se aceptaron al fusionar sus PR el 2026-12-26. ADR-040 sale de F1-T18: recoge una decisión del responsable del 2026-12-26 y se aceptó al fusionar su PR ese día. ADR-041 sale de F1-T29 y se aceptó al fusionar su PR el 2026-12-26. ADR-042 sale de F1-T29 y se aceptó al fusionar su PR el 2026-12-26. ADR-043 sale de F1-T29 y se aceptó al fusionar su PR el 2026-12-26, con el cambio al punto 10 de ADR-030. ADR-044 sale de F1-T29 y se aceptó al fusionar su PR el 2026-12-26. ADR-045 a ADR-047 salen de F1-T30 y se aceptaron al fusionar sus PR el 2026-12-27. ADR-048 sale de F1-T06: recoge decisiones del responsable del 2026-12-28 y el resto se aceptó al fusionar su PR ese día. Desde ADR-049, el estado va en cada ADR.

| ADR | Decisión |
| :-- | :-- |
| 001 | Descentralización progresiva sobre datos autocertificables |
| 002 | La unicidad humana se ancla en documentos firmados por el emisor (ampliada por 016) |
| 003 | No se escriben circuitos ZK ni criptografía propios |
| 004 | Dos capas de identidad con atestaciones por época |
| 005 | Tres identidades inenlazables: cuenta, billetera y nodo |
| 006 | Catálogo administrativo de zonas, H3 de apoyo, resolución en el dispositivo |
| 007 | Formato de evento propio, JCS, Ed25519 y un solo núcleo en Rust |
| 008 | Copia ancla más réplicas comunitarias |
| 009 | Media cifrada con clave por contenido y servicio de claves |
| 010 | Orden de fases: social, humanidad, nodo, ledger |
| 011 | Licencias: AGPL-3.0 para servicios, nodo y apps; Apache-2.0 para núcleo y SDK |
| 012 | Pasarela como monolito modular; registro y ledger aislados |
| 013 | Emisión de puntos por presupuesto, intransferibles y con vencimiento |
| 014 | El móvil y el navegador son clientes ligeros |
| 015 | Órdenes únicas del repositorio en `package.json` |
| 016 | Varios métodos de verificación con niveles de confianza |
| 017 | Registro adaptativo por dispositivo y país del documento |
| 018 | Puntaje de confianza dinámico, vigilancia por riesgo y verificación adicional |
| 019 | El piloto es Colombia |
| 020 | Precisiones de la envoltura v1 |
| 021 | Reglas de validación por tipo v1 |
| 022 | En web, llave de dispositivo no extraíble y atada al navegador |
| 023 | Recuperación social con guardianes |
| 024 | Verificación diferida con recordatorios sin premio, y contribuyente como rol aparte del nivel |
| 025 | Excepción acotada de criptografía para el cliente de PostgreSQL |
| 026 | Ingesta: bytes exactos, historial de estado y dos códigos de la pasarela |
| 027 | Con atestaciones solapadas cuenta la más reciente |
| 028 | Verificación con pruebas públicas y una lista replicada en los nodos, sin firmante central |
| 029 | Reglas de invitación de la alfa |
| 030 | Protocolo de la lista de verificación: entradas, testigos y puesta al día |
| 031 | libp2p en un programa aislado, con una sola app para el usuario |
| 032 | Inscripción, alta y renovación por Tor, también desde la web |
| 033 | Formato de las entradas de la lista |
| 034 | Llave de emergencia para nombrar testigos |
| 035 | Cómo se hablan el portero y el administrador |
| 036 | Los nodos se identifican en cada conexión, y quien recibe una entrada reúne las firmas |
| 037 | Ponerse al día comparando listas, con lo descargado en espera |
| 038 | La pasarela pregunta el nivel por un canal local |
| 039 | El nodo es un solo programa que dice qué mitad falla |
| 040 | La llave raíz en la web: 24 palabras y una copia cifrada que se abre con passkey |
| 041 | El sistema de pruebas dentro de `social-crypto` |
| 042 | La entrada de la app a la lista está en el nodo y solo escucha en su equipo |
| 043 | La app hace el alta en un módulo aparte y desconfía del nodo |
| 044 | Se retira `account.attest`: el nivel sale solo de la lista |
| 045 | Códigos de invitación, paquete cifrado y llave de arranque |
| 046 | El buzón de las invitaciones, y no dar niveles con la lista atrasada |
| 047 | La app invita, inscribe y espera compañía antes del alta |
| 048 | El catálogo de zonas: base mundial de Overture, licencia ODbL y huella en vez de firma |
| 049 | El diseño de la app: mapa y globos, con cinco colores para escoger |
| 050 | La bienvenida: la zona se busca en el dispositivo y la web sigue cerrada hasta tener Tor |
| 051 | El feed por zona y las zonas que se abren por escalones |
| 052 | Permisos de dispositivo que no dependen del orden de llegada |
| 053 | Las imágenes pasan por la pasarela y se revisan antes de guardarlas |
| 054 | Cómo se lee y se publica en la app |
| 055 | Qué se borra al borrar, y qué se queda |
| 056 | Del perfil, los «me gusta» y los seguidos solo se guarda lo último, y a quién sigue cada quien solo lo ve su dueño |
| 057 | La conversación se lee por fecha, y la app pide lo propio de una vez para no decir qué está leyendo |
| 058 | El perfil enseña el código de la cuenta, el feed de seguidos solo admite a quien se sigue, y volver atrás deja cada pantalla como estaba |
| 059 | A quién se silencia o bloquea se guarda en el navegador; los permisos los quita la llave raíz; y los límites de la zona fija los pone la app |
| 060 | Moderación: quién actúa, qué puede hacer y qué queda a la vista |
| 061 | El panel de moderación y lo que la app explica |
| 062 | Descartar reportes se firma con la llave raíz |
| 063 | Los límites de frecuencia se cuentan en memoria |
| 064 | La web solo ejecuta lo suyo |

---

## ADR-001. Descentralización progresiva sobre datos autocertificables

- **Contexto.** El diseño prometía "descentralización real" pero dependía de un ledger, un registro de nullifiers e índices centrales.
- **Decisión.** Todo dato de usuario es un evento firmado y verificable sin confiar en el operador. Se empieza con operadores del proyecto y cada pieza central tiene una ruta de salida documentada (`02` §3).
- **Consecuencias.** Se puede lanzar pronto. Hay puntos únicos de fallo y censura reconocidos hasta F5. Ningún operador puede falsificar contenido.
- **Descartado.** Red P2P pura desde el inicio: no resuelve índices, unicidad ni durabilidad con nodos domésticos.

## ADR-002. La unicidad humana se ancla en documentos con chip firmados por el emisor

- **Estado.** Ampliada por ADR-016: el chip deja de ser la única vía y pasa a ser el método de mayor fuerza.
- **Contexto.** Biometría local y OCR no prueban unicidad (A-01, A-02).
- **Decisión.** La única fuente de unicidad es la prueba de conocimiento cero sobre el chip NFC de un documento oficial. La biometría del dispositivo solo protege llaves.
- **Consecuencias.** Hace falta un teléfono con NFC para inscribirse. La cobertura depende del país. Resistencia Sybil real.
- **Descartado.** Biometría con base central; grafos de confianza; atestación de dispositivo como prueba de humanidad.

## ADR-003. No se escriben circuitos ZK ni criptografía propios

- **Contexto.** Un circuito de identidad incorrecto es un fallo silencioso y catastrófico.
- **Decisión.** Fases 0 a 4: solo protocolos y estándares existentes (proveedor de prueba de documento, Semaphore v4, RFC 9474). El spike S1 comprueba que cada uno tiene auditoría pública vigente; el que no la tenga no se adopta. Cualquier circuito propio futuro: Noir, ADR y auditoría externa. Se elimina Halo2.
- **Consecuencias.** Dependencia de terceros, aislada tras `HumanityProvider`. Menos riesgo y menos costo.

## ADR-004. Dos capas de identidad con atestaciones por época

- **Contexto.** Vincular el nullifier del documento a la cuenta permite desanonimizar (A-03).
- **Decisión.** Capa 1: el documento inscribe un compromiso en un grupo. Capa 2: la cuenta se crea con una prueba de pertenencia y un nullifier por ámbito y época. Las atestaciones vencen cada 180 días y se renuevan solas.
- **Consecuencias.** El registro no puede relacionar documento y cuenta. Las cuentas huérfanas caducan. La sanción máxima es temporal. Más complejidad en el cliente.
- **Descartado.** Vínculo directo documento-cuenta: más simple, permite expulsión permanente, rompe el pilar 3.

## ADR-005. Tres identidades inenlazables: cuenta, billetera y nodo

- **Contexto.** Un nodo con IP pública que cobra puntos para una cuenta social une todo (A-14).
- **Decisión.** Llaves, servicios y bases de datos separados. La billetera se crea con un ámbito distinto. Ninguna tabla ni registro une dos identidades, salvo nodo-billetera en el coordinador.
- **Consecuencias.** No hay analítica cruzada. Más servicios que operar.

## ADR-006. Catálogo administrativo como fuente de zonas; H3 como apoyo; resolución en el dispositivo

- **Contexto.** H3 no equivale a barrios ni ciudades; resolver en servidor filtra coordenadas; el jitter no protege (A-09, A-10).
- **Decisión.** Catálogo versionado con coberturas H3 precomputadas, repartido en paquetes. La resolución es una búsqueda local. Zona fija por defecto, precisión de localidad, umbral de k-anonimato, sin jitter.
- **Consecuencias.** Hay que construir y mantener un pipeline de datos. Dependencia de licencias de datos abiertos.

## ADR-007. Formato de evento propio, canonicalización JCS, Ed25519 y un solo núcleo en Rust

- **Contexto.** No había protocolo de datos (A-30).
- **Decisión.** Eventos JSON con identificador SHA-256 sobre la forma canónica JCS (RFC 8785) y firma Ed25519 estricta. Una sola implementación en Rust, compilada a WASM para web. Vectores dorados como definición ejecutable.
- **Consecuencias.** Sin divergencia entre lenguajes. La web depende de WASM.
- **Descartado.** Nostr y AT Protocol: el requisito de humanidad anula la interoperabilidad que aportarían. CBOR determinista: más robusto, menos cómodo de depurar; se puede reconsiderar en la versión 2.

## ADR-008. Copia ancla más réplicas comunitarias

- **Contexto.** Nodos domésticos con baja disponibilidad no garantizan durabilidad (A-06).
- **Decisión.** Toda la media tiene copia ancla en almacenamiento de objetos. Las réplicas comunitarias suman. El ancla se retira solo con 90 días de disponibilidad medida, en F5.
- **Consecuencias.** Costo de almacenamiento para el proyecto. Sin pérdida de datos por abandono de nodos.

## ADR-009. Media cifrada con clave por contenido y servicio de claves

- **Contexto.** Hace falta poder borrar y retirar contenido en una red replicada, y proteger legalmente al operador del nodo (A-07).
- **Decisión.** Cada archivo se cifra con su clave. Los nodos solo guardan texto cifrado. Borrar la clave retira el contenido de todas las réplicas.
- **Consecuencias.** El servicio de claves es una pieza central que puede negar acceso. Se acepta a cambio de cumplir borrados. Custodia umbral en F5.

## ADR-010. Orden de fases: social, humanidad, nodo, ledger

- **Contexto.** El plan original repartía puntos antes de tener defensa anti-bots (A-04).
- **Decisión.** F1 alfa por invitación sin puntos; F2 humanidad; F3 nodo con puntos de prueba; F4 ledger y comercios. Ningún punto con valor antes de G2, G3 y la auditoría de G4.
- **Consecuencias.** Los puntos llegan más tarde. No hay ventana para granjas.

## ADR-011. Licencias: AGPL-3.0 para servicios, nodo y apps; Apache-2.0 para núcleo y SDK

- **Estado.** Aceptada el 2026-11-24 (D-04).
- **Decisión.** AGPL-3.0-only para servicios, nodo y apps. Apache-2.0 para núcleo, especificación, SDK y herramientas. El reparto por carpeta vive en `LICENSE`; cada paquete lo declara con su identificador SPDX en `Cargo.toml` o `package.json`.
- **Consecuencias.** Hay que vigilar la compatibilidad de licencias de dependencias y de datos geográficos.

## ADR-012. Pasarela como monolito modular; registro y ledger como servicios aislados

- **Contexto.** Microservicios desde el inicio multiplican la operación; pero registro y ledger exigen aislamiento por seguridad y privacidad.
- **Decisión.** `gateway` agrupa ingesta, feeds, media y moderación en módulos. `registry`, `coordinator` y `ledger` son servicios con base de datos y credenciales propias.
- **Consecuencias.** Operación simple en F1. Fronteras de privacidad reales.

## ADR-013. Emisión de puntos por presupuesto, intransferibles y con vencimiento

- **Contexto.** Puntos sin tope son una deuda ilimitada y un riesgo regulatorio (A-05).
- **Decisión.** Presupuesto diario repartido a prorrata por GB·hora auditados, con tope por humano. Sin transferencias entre usuarios, sin compra, con vencimiento.
- **Consecuencias.** La obligación total es predecible. Menos flexibilidad para el usuario.

## ADR-014. El móvil y el navegador son clientes ligeros

- **Contexto.** Los sistemas móviles suspenden procesos en segundo plano; el navegador no es un par completo (A-17).
- **Decisión.** Solo escritorio y servidor operan nodos.
- **Consecuencias.** Menos nodos potenciales. Expectativas honestas.

## ADR-015. Órdenes únicas del repositorio en `package.json`, sin scripts de shell

- **Contexto.** El desarrollo es en Windows y los agentes necesitan órdenes inequívocas.
- **Decisión.** Toda operación se expone como orden `pnpm` en la raíz. Los scripts auxiliares se escriben en Node o en Rust (`xtask`).
- **Consecuencias.** Mismo comportamiento en los tres sistemas y en CI.

## ADR-016. Varios métodos de verificación con niveles de confianza

- **Fecha y estado.** 2026-11-23. Aceptada (decisión D-02). Amplía ADR-002. Tareas: F0-S1 y F2.
- **Contexto.** ADR-002 exigía el chip NFC de un documento oficial como única vía. Muchos dispositivos no tienen NFC y en varios países el documento de identidad no lleva chip. El responsable pidió alternativas y un medidor interno de confianza según los métodos que el usuario haya añadido.
- **Decisión.**
  1. La prueba de humanidad se compone de **métodos de verificación**, cada uno una implementación de `HumanityProvider` con una fuerza: fuerte, media o baja.
  2. La fuerza depende de **quién respalda el dato** y de cuánto cuesta falsificarlo, no de lo cómodo que sea.
  3. Cada identidad tiene un **nivel de confianza** de 1 a 3, decidido por la combinación más fuerte, nunca por la suma.
  4. Solo el **nivel 3** (un método fuerte) significa humano único.
  5. El medidor es **interno**: el registro conoce los métodos de cada compromiso de identidad; la atestación de la cuenta solo lleva el nivel.
  6. Hay un grupo Semaphore por nivel. Subir de nivel conserva la cuenta, porque el nullifier de ámbito no depende del grupo.
  7. **Billetera, puntos, avales y cuentas secundarias exigen nivel 3.**
  8. La tabla de métodos, fuerzas y privilegios es configuración versionada del registro. Cambiarla exige ADR.
- **Descartado.** Chip como única vía: excluye a quien no tiene NFC ni documento con chip. Puntuación por suma de métodos: una granja acumula métodos baratos. Publicar los métodos de cada cuenta: la combinación es una huella. OCR sin atestación: no resiste a un cliente modificado. Número de teléfono: barato y revela un dato personal. Biometría con base central: contradice el pilar de privacidad. Puntos para todos los niveles: atrae a las granjas hacia el método más barato.
- **Consecuencias.** Cualquier persona puede registrarse por algún camino. La promesa "100% humana" pasa a tener grados: nivel 3 es humano único; niveles 1 y 2 son humano probable, y la comunicación pública debe decirlo así. Una persona puede tener una identidad por cada método distinto, porque métodos diferentes no se pueden comparar sin romper la privacidad. Cada método tiene su suite de ataque y entra en la auditoría de G2. Hay dependencia de Apple y Google en los métodos con atestación; ningún método es obligatorio. Si un país no tiene ningún método fuerte viable, la red abre allí pero los puntos quedan bloqueados.
- **Invariantes y amenazas.** No relaja ninguna invariante. I-1 se aplica a todos los métodos. I-5 se refuerza: la lista de métodos no aparece en atestaciones ni en datos públicos. `04` §5 incorpora el costo de falsificación de cada método.

## ADR-017. Registro adaptativo por dispositivo y país del documento

- **Fecha y estado.** 2026-11-23. Aceptada. Tareas: F0-S1, F2-T23 y F2-T14.
- **Contexto.** Con varios métodos, no todos sirven para todos. Ofrecer un método que el usuario no puede completar lo deja atascado: no se puede pedir leer un chip cuando el documento del país no lo tiene.
- **Decisión.**
  1. El cliente **detecta en local** las capacidades del dispositivo: lectura de chips por NFC, atestación de app, autenticador con verificación de usuario, cámara.
  2. El usuario indica el **país emisor** de su documento. Se sugiere por la zona elegida o la región del dispositivo, nunca por IP.
  3. Un **catálogo de métodos por país**, versionado y firmado en `spec/methods/`, indica qué documentos llevan chip verificable y qué métodos son viables.
  4. El formulario ofrece la **intersección** de catálogo y capacidades, ordenada por nivel alcanzable. Nunca ofrece un método imposible.
  5. Ni las capacidades ni el país elegido salen del dispositivo: el cliente descarga el catálogo completo y filtra en local.
- **Descartado.** Mostrar todos los métodos y dejar que el usuario pruebe: frustra en el paso más delicado. Detectar el país por IP: viola I-4, falla con VPN y confunde ubicación con país emisor. Decidir las opciones en el servidor: el servidor recibiría una huella del dispositivo. Catálogo incrustado en el código: cada cambio exigiría publicar apps nuevas.
- **Consecuencias.** El registro no tiene caminos sin salida. El catálogo es un conjunto de datos vivo, con fuente citada por entrada, validado en CI y revisado en cada compuerta. Un catálogo erróneo bloquea o engaña al usuario; por eso el spike S1 produce la primera versión con pruebas reales.
- **Invariantes y amenazas.** Refuerza I-4 e I-6. El catálogo va firmado: uno falsificado podría empujar a los usuarios hacia el método más débil.

## ADR-018. Puntaje de confianza dinámico, vigilancia por riesgo y verificación adicional

- **Fecha y estado.** 2026-11-23. Aceptada. Valores numéricos pendientes de calibrar (D-16). Tarea: F2-T24.
- **Contexto.** Los niveles 1 y 2 admiten métodos que una granja puede superar con esfuerzo. El responsable pidió vigilar más de cerca las cuentas de puntaje bajo, pedirles verificación adicional al azar, y que el puntaje suba cuando la superan y baje cuando la fallan o la ignoran.
- **Decisión.**
  1. Se separan dos medidas. El **nivel** (1 a 3) mide la fuerza de los métodos y vive en el registro. El **puntaje** (0 a 100) mide el comportamiento en el tiempo y vive en la pasarela.
  2. El puntaje se mueve dentro de la **banda de su nivel** (topes de 60, 80 y 100) y **nunca cambia el nivel ni concede sus privilegios**.
  3. Un **motor de riesgo** vigila todas las cuentas, con umbrales más sensibles cuanto menor es el puntaje. Solo usa eventos públicos y firmados.
  4. La **verificación adicional** tiene dos formas: reto de presencia (ligero, al azar) y reto de método (fuerte, ante riesgo alto). Llegan en momentos impredecibles y con más frecuencia a los puntajes bajos.
  5. Superar un reto sube el puntaje. Fallarlo lo baja más que ignorarlo. Ignorarlo penaliza una sola vez y deja la cuenta **en pausa reversible**.
  6. Suspender una atestación exige revisión humana y admite apelación.
  7. El puntaje es privado: solo lo ve su dueño, por tramos.
- **Descartado.** Un solo número que mezcle métodos y comportamiento: una granja subiría de nivel superando retos baratos. Que el puntaje dé acceso a puntos o avales: el valor económico debe exigir el método más caro de falsificar. Vigilar con IP y huella del dispositivo: viola las invariantes y construye el perfilado que el proyecto rechaza. Puntaje público: estigmatiza y ayuda a identificar cuentas. Penalizar igual ignorar que fallar: castiga a quien se ausenta. CAPTCHA de terceros: carga servicios externos y es poco accesible. Suspensión automática: los falsos positivos dejarían sin voz a personas legítimas.
- **Consecuencias.** Mantener una granja exige atender cada dispositivo en momentos impredecibles. Las personas reales reciben un toque de vez en cuando, más a menudo en los niveles bajos; es un incentivo para subir de nivel y un costo de experiencia que hay que medir. El motor tendrá falsos positivos: su tasa se publica y se calibra en la beta. Aparece estado privado por cuenta en la pasarela. Las decisiones automatizadas sobre personas entran en el mapa legal antes de G2.
- **Invariantes y amenazas.** I-4 se amplía: el motor de riesgo y el puntaje no se alimentan con IP, huella del dispositivo ni datos de otro servicio. I-5 se mantiene: el reto usa una prueba del mismo ámbito. I-14 se amplía: el puntaje nunca decide el nivel. `04` §6 incorpora la mitigación frente a granjas en niveles bajos.

## ADR-019. El piloto es Colombia

- **Fecha y estado.** 2026-11-24. Aceptada (decisión D-01). Ciudad: Bogotá, confirmada el mismo día. Tareas: F0-S1, F0-S3, F2-T20 y F4-T00.
- **Contexto.** El país piloto condiciona qué métodos de verificación existen, la calidad de los datos de zonas y el marco legal. Datos consultados el 2026-11-24 en fuentes públicas (`05` §5.1, `10` §6): el pasaporte colombiano lleva chip electrónico; no se encontró ninguna fuente que atribuya a la cédula, ni a la amarilla ni a la digital, un chip sin contacto verificable por terceros; y la SIC ordenó el cierre definitivo de Worldcoin en Colombia por tratar datos biométricos a cambio de una compensación económica.
- **Decisión.**
  1. El primer catálogo de métodos (`spec/methods/`), el primer catálogo de zonas y los primeros dictámenes legales son los de Colombia.
  2. En Colombia el método `chip` se apoya en el **pasaporte electrónico**. La cédula entra por `doc-app`, que da nivel 2 como máximo, hasta que el spike S1 demuestre otra cosa.
  3. **Verificarse nunca se premia.** Ningún punto, saldo o ventaja económica se entrega por completar o añadir un método de verificación. Los puntos pagan almacenamiento auditado.
  4. El servicio de autenticación facial de la Registraduría queda descartado: exige enviar el rostro a una base central.
  5. Antes de admitir al primer usuario real existen la política de tratamiento de datos y el canal de consultas y reclamos que exige la Ley 1581 de 2012.
- **Descartado.** Esperar a elegir el país con los datos de S1: retrasa los spikes S1 y S3, que necesitan un país concreto. Dar puntos al nivel 2 para compensar la baja cobertura del pasaporte: sigue siendo la decisión D-15, que se revisa con los datos de S1 y no se abre para salir del paso.
- **Consecuencias.** La mayoría de los primeros usuarios será de nivel 1 o 2, porque el documento que todo adulto tiene es la cédula. El nivel 3, y con él la billetera, los puntos, los avales y el nodo remunerado, depende de cuánta gente tiene pasaporte con chip: S1 debe medirlo. El método `aval` necesita humanos de nivel 3, así que arranca despacio. El precedente de la SIC refuerza el pilar de privacidad y obliga a que el abogado revise el vínculo entre nivel 3 y puntos antes de G2 y G4.
- **Invariantes y amenazas.** No relaja ninguna invariante. I-14 incorpora la regla de no premiar la verificación. `04` §7 incorpora el supuesto regulatorio.

## ADR-020. Precisiones de la envoltura v1

- **Fecha y estado.** 2026-11-24. Aceptada por el responsable el 2026-11-24. Amplía ADR-007. Tareas: F0-T05 y F0-T06.
- **Contexto.** ADR-007 fija el formato (JCS, SHA-256, Ed25519 estricta), pero al implementar `social-core` aparecieron reglas que `docs/06` no decía y que deciden si un evento se acepta o se rechaza. Una regla de validación que no está escrita es una fuente de divergencia entre implementaciones (revisión de los PR de F0-T05 y F0-T06).
- **Decisión.** La envoltura v1 aplica estas reglas, todas en la validación universal (`06` §3) y todas con vectores en `spec/vectors/envelope.json`:
  1. **`kind`:** dos o más segmentos `[a-z][a-z0-9_]*` separados por puntos, 64 bytes como máximo.
  2. **Etiquetas:** solo `t` y `p`, cada una una lista de exactamente dos cadenas, 16 como máximo. `t` tiene de 1 a 64 caracteres, en minúsculas y sin espacios ni caracteres de control. `p` es una llave pública en hexadecimal.
  3. **`created_at`:** entero no negativo dentro de ±(2⁵³ − 1).
  4. **Hexadecimal:** `id`, `account`, `signer` y `sig` en minúsculas y con la longitud exacta.
  5. **JSON estricto:** sin `null`, sin decimales ni exponentes, sin claves repetidas y como mucho 127 niveles de listas y objetos anidados, contando el objeto exterior. La profundidad la fija `social-core` (`MAX_DEPTH`), no el analizador.
  6. **Códigos de los números:** un literal con forma de entero fuera de ±(2⁵³ − 1) es `E_JSON_INT_RANGE`, también si no cabe en 64 bits. `-0` es `E_JSON_FLOAT`, porque no tiene forma canónica como entero. Un literal con `.`, `e` o `E` es `E_JSON_FLOAT`.
  7. **Llaves públicas:** `account`, `signer` y las llaves de firma se rechazan si su codificación no es canónica, si no son un punto de la curva, si son de orden pequeño o si tienen componente de torsión (orden mixto). Es `E_PUBKEY_INVALID`.
  8. **Firma estricta:** se rechazan `s` no reducido y `R` de orden pequeño. Es `E_SIG_INVALID`.
  9. **Códigos estables:** `E_EVENT_TOO_LARGE`, `E_JSON_INVALID`, `E_JSON_DUPLICATE_KEY`, `E_JSON_FLOAT`, `E_JSON_NULL`, `E_JSON_INT_RANGE`, `E_JSON_NOT_CANONICAL`, `E_SCHEMA`, `E_UNKNOWN_FIELD`, `E_VERSION_UNSUPPORTED`, `E_PUBKEY_INVALID`, `E_ID_MISMATCH`, `E_SIG_INVALID`. No se renombran ni se reutilizan.
  10. **Firmar es validar:** quien firma aplica las mismas reglas que quien recibe. `social-core` verifica su propio resultado con la validación universal antes de devolverlo.
  11. **Forma en el cable (D-17, decidida por el responsable el 2026-11-24):** un evento solo es válido si sus bytes son exactamente su forma canónica JCS, sin espacios, con las claves en orden, sin escapes innecesarios y sin nada detrás. Si no, `E_JSON_NOT_CANONICAL`, en el paso 2, después del análisis estricto y antes del esquema de la envoltura. Así el límite de 16 KiB es inequívoco y nadie puede cambiar la forma de un evento firmado; quien guarde o reenvíe eventos (por ejemplo, desde `jsonb`) debe emitir esa forma. Las aplicaciones de terceros que usen la red se ajustan a esta regla.
- **Descartado.** Dejar la profundidad al analizador: cambia con la versión de la biblioteca sin que nadie lo note. Tratar como decimal un entero que no cabe en 64 bits: el código dependería de cómo lo representa el analizador, no del texto. Aceptar llaves de orden mixto: con ellas una firma puede verificar o no según la implementación.
- **Consecuencias.** Las reglas quedan escritas y probadas; otra implementación puede reproducirlas con los vectores. Un evento con más de 127 niveles es inválido aunque otro analizador pudiera leerlo.
- **Invariantes y amenazas.** Refuerza I-9 (validación completa). No relaja ninguna invariante.

## ADR-021. Reglas de validación por tipo v1

- **Fecha y estado.** 2026-11-24. Aceptada por el responsable el 2026-11-24. D-15 y D-18 siguen abiertas: si D-15 cambia los privilegios del nivel 1, cambia la regla de imágenes de este ADR. Amplía ADR-007 y ADR-020. Tarea: F0-T07.
- **Contexto.** `docs/06` §4 da la tabla de tipos, pero al implementar la validación universal hicieron falta reglas que la tabla no fijaba: formatos de cada campo, quién firma cada papel, cómo se consulta una delegación y en qué orden se comprueba todo. Sin ADR, esas reglas serían de facto parte del protocolo sin decisión (revisión del PR de F0-T07). Algunas dependen de los valores por defecto de D-15 (privilegios por nivel).
- **Decisión.**
  1. **Esquema estricto por tipo:** en un tipo conocido no hay campos fuera de la tabla (`E_UNKNOWN_FIELD`); textos y etiquetas `t` en NFC (`E_TEXT_NOT_NFC`); formatos de zona, `cid`, `lang` y códigos según `06` §4. Un `cid` tiene una sola escritura: los bits sobrantes del último carácter son cero.
  2. **Orden:** el esquema y los límites del contenido se comprueban en el paso 2, antes del identificador y la firma, como dice `06` §3.
  3. **Papeles de firma:** cada papel se comprueba por completo. Solo «Dispositivo» y «Raíz o dispositivo» consultan delegaciones; «Raíz», «Raíz antigua, o registro», «Registro» y «Operador» nunca aceptan un dispositivo, tenga la delegación que tenga.
  4. **Delegaciones:** `device.grant` no puede conceder un tipo conocido que un dispositivo no firma. La delegación que cuenta es la vigente en `created_at` (la más reciente con `created_at` anterior o igual); renovarla no invalida los eventos anteriores. La revocación vale desde su `created_at`.
  5. **Nivel:** con los valores por defecto de D-15, el nivel 1 no adjunta imágenes ni avatar (`E_LEVEL_INSUFFICIENT`). Si D-15 cambia, cambia esta regla con sus vectores.
  6. **Orden con varios fallos:** campos en el orden de la tabla de `06` §4 (presencia, tipo, formato y límite), luego campos desconocidos, luego reglas entre campos. El código es el del primer fallo. `challenge` es ASCII imprimible.
  7. **Códigos nuevos:** `E_TEXT_NOT_NFC`, `E_LIMIT_EXCEEDED`, `E_SIGNER_ROLE`, `E_DELEGATION_MISSING`, `E_DELEGATION_REVOKED`, `E_DELEGATION_EXPIRED`, `E_DELEGATION_SCOPE`, `E_ATTESTATION_MISSING`, `E_LEVEL_INSUFFICIENT`. Estables, como los de ADR-020.
- **Descartado.** Confiar en que el almacén nunca guarde delegaciones imposibles: la validación universal no debe depender del almacén de cada participante. Consultar solo la delegación más reciente: renovar invalidaría en silencio eventos ya aceptados.
- **Consecuencias.** Cualquier participante decide igual con los vectores de `spec/vectors/validation.json`. El almacén de delegaciones guarda el historial, no solo la última. La semántica temporal de la revocación queda abierta (D-18).
- **Invariantes y amenazas.** Refuerza I-9. Ligado a `04` §6 (núcleo) y a D-18.

## ADR-022. En web, llave de dispositivo no extraíble y atada al navegador

- **Fecha y estado.** 2026-12-11. Aceptada en su dirección (decisión D-19). La vía técnica la cierra ADR-040, que también matiza el punto 2. Tareas: F1-T18 y F1-T19.
- **Contexto.** `10` §2 y `05` §11 piden llaves no extraíbles en web, y en el navegador eso solo existe como `CryptoKey` de WebCrypto; I-8 prohíbe la criptografía en TypeScript. El spike S5 midió en Windows que Chrome, Edge y Firefox crean, conservan y usan una llave Ed25519 no exportable (`spikes/S5-llaves.md` §3.2). Opciones completas en `15` D-19.
- **Decisión del responsable.**
  1. En web, la llave de dispositivo es no extraíble y queda atada a ese navegador. Cambiar de navegador es un dispositivo nuevo: se crea otra llave y se autoriza con `device.grant` desde otro dispositivo propio (QR), con la passkey sincronizada o con la frase.
  2. La llave raíz se crea en el núcleo WASM, se respalda (frase o copia cifrada) y después no se guarda en el navegador.
- **Vía técnica (abierta).** Recomendada: B, WebCrypto llamado desde `social-crypto` compilado a WASM con `web-sys`; la regla «sin criptografía en TypeScript» y su lint quedan como están. Antes de adoptarla se prueba en Chrome, Edge y Firefox con IndexedDB y se define qué hace un navegador sin Ed25519 en WebCrypto; sus dependencias nuevas en `social-crypto` son zona sensible. Si B no se confirma, A (un módulo mínimo de TypeScript con WebCrypto) cambia I-8 y exige aprobación aparte del responsable con su propio ADR.
- **Descartado.** C (llave extraíble con caducidad corta): un XSS copia la llave. D (la web no firma): F1 dejaría de ser primero web.
- **Consecuencias.** Un usuario solo web necesita la frase o la passkey para autorizar otro navegador, y también para renovar la delegación de su navegador, que caduca a los 90 días como máximo (`06` §4), porque la llave raíz no queda en web. En web firma el navegador, no el crate auditado: la auditoría de G2 debe cubrir esa frontera.
- **Invariantes y amenazas.** Con B no cambia ninguna invariante. Cubre la fila «XSS y robo de llaves» de `04`.

## ADR-023. Recuperación social con guardianes

- **Fecha y estado.** 2026-12-11. Aceptada en su dirección (decisión D-21); el diseño se fija con un ADR de F2 (F2-T12).
- **Contexto.** Hoy, quien pierde dispositivos, passkey y frase solo puede re-inscribirse con el documento y empieza una cuenta nueva sin seguidores ni historial (`05` §11). El responsable preguntó si soporte podría recuperar la cuenta y decidió añadir guardianes. El protocolo vigente ya acepta un `account.rotate` autorizado por el registro con una prueba del usuario y 72 horas de retraso (`06` §4).
- **Decisión del responsable.** La escalera de recuperación añade un paso con guardianes: personas de confianza que el usuario elige (por ejemplo 2 de 3) y que, juntas, le ayudan a recuperar la cuenta.
- **Abierto para el ADR de F2** (detalle en `15` D-21): el mecanismo (partes cifradas de la copia de la llave raíz, con una biblioteca auditada vía `social-crypto`, o rotación firmada por k de n guardianes, que cambia el protocolo); la salvaguarda contra guardianes que se confabulan, que depende del mecanismo; qué pasa con el secreto de identidad; el papel de la firma del registro; y si los guardianes cubren la llave de billetera sin enlazarla con la cuenta (I-5).
- **Invariantes y amenazas.** No cambia ninguna invariante. Añade una amenaza a `04` en F2: guardianes que se confabulan.

## ADR-024. Verificación diferida y rol de contribuyente

- **Fecha y estado.** 2026-12-11. Aceptada en su dirección (decisión D-22). El cobro y los privilegios del contribuyente se fijan con un ADR antes de implementarlos.
- **Contexto.** Pedir el pasaporte al registrarse añade fricción. El responsable propuso que se pueda omitir la verificación, con recordatorios, y añadir una cuenta de pago mensual con funciones extra. Los niveles de `05` §4 ya permiten entrar con nivel 1, pero el plan no preveía recordatorios ni pagos por funciones.
- **Decisión del responsable.**
  1. Al registrarse, verificarse más allá del nivel 1 es opcional y se recuerda de vez en cuando. El recordatorio solo explica lo que se desbloquea y nunca ofrece premios (I-14, `05` §4 regla 7).
  2. **Contribuyente** es un rol aparte del nivel. Pagar no sube el nivel ni el puntaje de confianza. Los privilegios se definen después.
  3. El pago no se relaciona con la cuenta (I-5).
- **Recomendaciones del autor, sin decidir.** Que pagar no quite los límites de publicación, imágenes ni peso en los feeds de una cuenta de nivel bajo, porque esos límites frenan a las granjas; el responsable aplazó esa decisión al ADR de privilegios (2026-12-11). Billetera, puntos y aval quedan fuera por I-14. Que la insignia de contribuyente se distinga de la de nivel. Que el cobro use vales firmados a ciegas como dirección de partida: `05` §9 no sirve tal cual (prueba de nivel 3, tope por humano, pago único).
- **Descartado.** Contribuyente como nivel de confianza: la insignia pasaría a significar «pagó» y no «es humano», y daría a las granjas una forma de comprar confianza.
- **Consecuencias.** Menos fricción al entrar, y una fuente de ingresos que no toca la confianza. Habrá más cuentas de nivel 1, así que los límites de ese nivel tienen que funcionar bien. El cobro mensual con vales necesita una renovación que no enlace los periodos entre sí.
- **Invariantes y amenazas.** I-5 (el pago no se enlaza con la cuenta) e I-14 (verificarse no se premia). En F2 se añade a `04` la amenaza de usar el rol de pago como señal para desanonimizar.

## ADR-025. Excepción acotada de criptografía para el cliente de PostgreSQL

- **Fecha y estado.** 2026-12-12. El responsable aprobó el plan de F1-T02 con «cuatro piezas solo para iniciar sesión» (SHA-256, HMAC, HKDF y MD5). Después, en este PR, se precisó lo siguiente, que el responsable acepta al fusionar: SHA-2 también sirve de suma de control; HKDF no es de inicio de sesión; hay una quinta pieza, el generador ChaCha que llega por `rand`.
- **Contexto.** El plan pide `sqlx` para la base de datos (`12` F1-T02, CLAUDE.md §6). `deny.toml` solo permite estas piezas dentro de `social-crypto` (I-8) y prohíbe MD5 en todo el grafo. El otro cliente de Rust, `tokio-postgres`, trae las mismas piezas. Uso de cada una en `sqlx` 0.9.1:
  - `sqlx-postgres` usa SHA-256 y HMAC para iniciar sesión con SCRAM, y el generador ChaCha de `rand` para el nonce de SCRAM.
  - `sqlx-postgres` usa MD5 para el método antiguo de inicio de sesión de PostgreSQL.
  - `sqlx-postgres` usa HKDF solo para derivar la llave de los candados con nombre (`advisory_lock.rs`), que el proyecto no usa.
  - `sqlx-core` usa SHA-2 como suma de control de las migraciones y para nombrar las bases de prueba.
  - `sqlx-macros-core` usa SHA-2 para nombrar la caché de consultas.
  - Ninguno de los usos de SHA-2 como suma de control o como nombre tiene papel de seguridad.
- **Decisión.**
  - `deny.toml` permite `sha2`, `hmac`, `hkdf` y `md-5` solo como dependencias directas de los crates de `sqlx` que las usan, y `chacha20` solo a través de `rand`.
  - Ningún crate del proyecto las importa, así que I-8 sigue en pie para nuestro código.
  - Para que MD5 no se use nunca, las contraseñas de PostgreSQL se guardan con SCRAM en local (`--auth-host=scram-sha-256` en Docker Compose) y en CI. Una prueba comprueba que el rol usa SCRAM.
- **Lo que esta excepción no cubre: TLS.** `sqlx` se compila sin TLS. Con `sslmode=require`, la pasarela sale con `E_DB_CONNECT`; por defecto se conecta sin cifrar. Las únicas funciones de TLS de `sqlx` traen OpenSSL, `ring` o `aws-lc-rs`, y los tres están prohibidos en todo el grafo. Cifrar la conexión con la base exige otra decisión, abierta como D-24 en `15` y necesaria antes de F1-T27.
- **Descartado.**
  - Pasar la autenticación por `social-crypto`: obligaría a reescribir el protocolo de PostgreSQL.
  - Otro cliente de PostgreSQL: trae lo mismo.
  - Autenticación sin contraseña: no la ofrecen todos los proveedores gestionados.
- **Consecuencias.**
  - La excepción se revisa al actualizar `sqlx`.
  - Los servicios con base de datos de fases futuras (registro, ledger) la heredan si usan `sqlx`.
  - El `Cargo.lock` lista `sha1`, `sqlx-mysql`, `sqlx-sqlite` y `libsqlite3-sys` porque `sqlx-macros-core` los declara como opcionales. No se compilan, y `cargo deny` lo comprueba sobre el grafo real.
- **Invariantes y amenazas.** I-8: la criptografía del proyecto sigue en `social-crypto`. Toca `deny.toml`, que es cadena de suministro y CI (I-15).

## ADR-026. Ingesta: bytes exactos, historial de estado y dos códigos de la pasarela

- **Fecha y estado.** 2026-12-13. Tarea relacionada: F1-T03. Las decisiones 1 y 2 las aprobó el responsable el 2026-12-12 al aprobar el plan de F1-T03. La decisión 3 (los dos códigos nuevos) no estaba en ese plan: se añadió en el PR y el responsable la acepta al fusionarlo.
- **Contexto.** La ingesta (`06` §3 y §6) valida con la validación universal del núcleo y guarda el evento. El esquema de F1-T02 guardaba el evento en `jsonb` y una sola fila de delegación por dispositivo. `jsonb` rechaza el carácter `\u0000`, que el protocolo admite en un texto, y reordena claves y espacios, así que no devuelve los bytes firmados. Con una sola fila de delegación, renovar o revocar cambiaría la validez de eventos ya firmados (`06` §4, «Quién firma»).
- **Decisión.**
  1. `events.raw` pasa a `bytea` con los bytes exactos recibidos (la forma canónica firmada), con un máximo de 16 KiB.
  2. Las delegaciones (`device_grants`) guardan historial: `granted_at` entra en la llave. Las atestaciones viven en su propia tabla (`attestations`) con solo el nivel y su vigencia, nunca los métodos (I-5). La validación usa el estado vigente en `created_at` del evento.
  3. La pasarela tiene dos códigos propios: `E_CLOCK_SKEW` (400) para el paso 7, porque el reloj es una regla de ingesta y no de la validación universal, y `E_KIND_NOT_ACCEPTED` (400) para los tipos válidos que no se guardan ni se reenvían (`auth.request`).
  4. La ingesta valida primero solo con las llaves, sin leer la base. Solo si el fallo es de los pasos 5 o 6 (delegación o atestación) carga el estado del evento y valida otra vez. Más estado nunca convierte en válido un evento que ya falló por otra razón, así que el resultado es el mismo que validar siempre con estado.
- **Descartado.**
  - Guardar `jsonb` y regenerar la forma canónica al servir: depende de que la regeneración sea idéntica y no resuelve el carácter nulo.
  - Guardar solo la última delegación: invalidaría eventos ya aceptados.
  - Usar códigos del núcleo para el reloj y los tipos efímeros: el núcleo los usaría también en nodos y clientes, donde no aplican.
- **Consecuencias.**
  - La migración solo es segura con las tablas vacías y falla si `events` o `device_grants` tienen filas.
  - Qué atestación cuenta cuando dos se solapan no estaba fijado: quedó abierto como D-25 (`15`) y lo resolvió ADR-027.
  - Las proyecciones (F1-T04, F1-T05) llenan estas tablas.
- **Invariantes y amenazas.** I-5 (la atestación guarda solo el nivel) e I-9 (validación completa antes de guardar). Toca una migración (I-15).

## ADR-027. Con atestaciones solapadas cuenta la más reciente

- **Fecha y estado.** 2026-12-13. Aceptada: decisión del responsable sobre D-25 («La más reciente tiene sentido»). El desempate por nivel más bajo y los vectores se aprobaron con el plan el 2026-12-16. Tarea relacionada: bloqueo de F1-T04, hallazgo de la revisión de F1-T03.
- **Contexto.** El paso 6 de la validación universal (`06` §3) pedía «una atestación vigente en `created_at`» sin decir cuál cuenta cuando hay varias, y el resultado cambia: con una de nivel 1 una imagen se rechaza y con una de nivel 2 se acepta. La pasarela elegía la de `valid_from` mayor y el contexto de los vectores (`MemoryContext`) la primera de su lista. Todos los receptores deben elegir igual.
- **Decisión.**
  - Entre las atestaciones vigentes en `created_at`, cuenta la de `valid_from` mayor (la emitida más tarde), aunque su nivel sea menor que el de otra vigente.
  - Si dos tienen el mismo `valid_from`, cuenta la de nivel más bajo, para no dar privilegios de más. En la pasarela no puede pasar, porque `(account, valid_from)` es la llave de `attestations`.
  - `ValidationContext::attestation` lo documenta, `MemoryContext` lo implementa y `validation.json` lo fija con dos cuentas de prueba: una que sube de nivel 1 a 2 y otra que baja de 2 a 1, con la lista en el orden que haría fallar la regla anterior.
- **Descartado.**
  - La de nivel más alto: bajarle el nivel a alguien no tendría efecto hasta que venciera la anterior.
  - Prohibir el solape: obligaría al registro a cerrar la atestación anterior y dejaría sin regla a los receptores que ven las dos.
- **Consecuencias.**
  - Una atestación nueva manda desde su `valid_from`, suba o baje el nivel. Bajar de nivel solo ocurre cuando un método caduca o se retira (`05` §6).
  - F1-T04 puede proyectar `account.attest` sin decisión pendiente.
  - Cambia la validación universal: cambian `06`, el núcleo y los vectores dorados (CLAUDE.md §6).
- **Invariantes y amenazas.** I-9 (todos los receptores validan igual) e I-14 (el nivel lo decide la atestación vigente, no la cantidad). Toca `social-core` y los vectores (I-15).

## ADR-028. Verificación con pruebas públicas y una lista replicada en los nodos, sin firmante central

- **Fecha y estado.** 2026-12-16. Aceptada por el responsable (sus cuatro respuestas al análisis cubren los puntos 1 a 5; el 6 aplica I-5) (análisis «Verificación de cuentas sin servicio central»). Los formatos, los tipos de evento y los detalles de la regla de desempate se fijan en F1-T04 con su propio ADR de protocolo. Sustituye la parte de ADR-012 que hacía del registro un servicio con firmante único, y adelanta a F1 la salida que `02` §3 dejaba para F5.
- **Contexto.** El diseño tenía un registro que firmaba las atestaciones de cuenta (`account.attest`). Quien firma puede fabricar personas, y repartir la firma entre nodos independientes no basta si cada uno puede firmar solo. El responsable pidió que la verificación sea descentralizada desde la alfa, que ningún nodo pueda crear cuentas por su cuenta y que nadie pueda enlazar la cuenta con el documento.
- **Decisión.**
  1. **No hay firmante.** La verificación se hace en el dispositivo y deja una **prueba que cualquier nodo comprueba por sí solo**. La credencial de una cuenta es esa prueba, no una firma del registro.
  2. **Lista pública de solo inserción, replicada en los nodos.** Guarda dos clases de entradas que nunca aparecen juntas (`05` §7 y §8): la inscripción de un método (prueba del método, código del método, compromiso de identidad, nivel) y el alta o renovación de cuenta (prueba de pertenencia con Semaphore v4 contra el grupo de su nivel, código de cuenta, llave de la cuenta). Cada nodo valida cada entrada antes de aceptarla o reenviarla (I-9).
  3. *(Sustituido por ADR-030.)* **Orden de la lista: regla fija de desempate (opción D).** Un alta es provisional durante 24 horas. Si en ese plazo aparece otra entrada con el mismo código, todos los nodos se quedan con la misma por una regla determinista. Pasadas 24 horas es definitiva y cualquier entrada posterior con ese código se rechaza. No hay nodo que ordene.
  4. **Desde la alfa y completo.** Antes de abrir la alfa existen la lista replicada, los grupos y el alta anónima con Semaphore y las invitaciones anónimas (ADR-029). El método `chip` llega dentro de los 60 días de prueba de los invitados, tras resolver D-23. El aval (`05` §3) llega después del `chip`, porque exige avalistas de nivel 3.
  5. **Solo métodos comprobables en público por ahora:** `chip`, `cred` cuando exista, `aval`, invitaciones de la alfa y, si S1 lo valida, `cuenta`. `doc-app` (cédula por cámara), `presencial` y la parte de Android de `dispositivo` dependen de terceros de confianza y se deciden más adelante.
  6. **Separación (I-5).** En cada nodo la lista vive en un servicio y una base de datos propios (`services/registry`), separados de la pasarela. La pasarela consulta el nivel de una cuenta a ese servicio y nunca guarda compromisos ni códigos de método.
- **Descartado.**
  - Registro con firmante único hasta F5 (plan anterior): un punto de confianza que puede fabricar cuentas.
  - Registros federados, cada nodo con su llave: cada operador podría fabricar cuentas.
  - Firma umbral entre operadores: reduce el riesgo pero sigue habiendo firmantes; con pruebas públicas no hacen falta.
  - Un nodo que ordena la lista o consenso entre nodos: el primero da poder de censura a un nodo; el segundo exige al menos 3 o 4 nodos independientes.
  - Anclar la lista en una cadena de bloques pública: comisiones, dependencia externa y riesgo legal.
- **Consecuencias.**
  - Ningún nodo puede crear una cuenta ni subir un nivel sin una prueba válida; un nodo tramposo solo puede dejar de reenviar, y la entrada se envía a otro.
  - Un alta tarda 24 horas en ser definitiva; mientras tanto la cuenta funciona, y se anula si el mismo código gana en otra entrada.
  - Cambia el protocolo: `account.attest` firmado por el registro se sustituye por entradas de la lista. Exige actualizar `05`, `06`, `spec/` y los vectores en F1-T04, con ADR de protocolo.
  - Se adelantan a F1 F2-T03, F2-T04, F2-T05 y F2-T07 (`12`). El registro de transparencia (F2-T16) queda absorbido por la lista.
  - **Límite de privacidad aceptado:** quien tenga los datos del chip, como el Estado emisor, puede calcular el código del método y saber que esa persona está inscrita, pero no cuál es su cuenta.
  - **Riesgo abierto:** un nodo que recibe la inscripción y el alta desde la misma IP y casi a la vez podría relacionarlas. Hasta tener la ruta que oculta la IP (F2-T13) el cliente separa en el tiempo y envía a nodos distintos; F1-T04 decide si F2-T13 también se adelanta.
  - **Riesgo abierto:** la lista de llaves de emisores de pasaporte aceptadas tiene que ser la misma en todos los nodos; F1-T04 fija cómo se distribuye y se firma.
  - **Fuera de alcance, siguen abiertas:** el protocolo actual acepta `account.rotate` firmado por el registro (rotación de recuperación) y `account.presence` firmado por el registro (`06` §3 y §4). Este ADR no las quita ni las sustituye: si se mantienen, se limitan o se reemplazan se decide con el diseño de guardianes (D-21, ADR-023) y con F2-T24. Mientras tanto, la llave que las firma no participa en altas ni niveles.
  - **Lectura de I-5 (la confirma el responsable):** las entradas de inscripción de la lista muestran qué método respalda cada compromiso de identidad. Como el compromiso no se puede relacionar con ninguna cuenta, el dato público de una cuenta sigue llevando solo su nivel.
  - **Transporte entre nodos:** la red entre nodos con libp2p choca con I-8 (D-20). F1-T04 fija el transporte de la replicación en la alfa; si es libp2p, D-20 se decide antes de F1-T28; si no, se usa HTTPS entre los nodos sin criptografía nueva fuera de `social-crypto`.
  - **Por verificar en F1-T04:** que exista una implementación auditada de Semaphore v4 y del verificador del proveedor de `chip` utilizable desde Rust y WASM (I-8 prohíbe la criptografía en TypeScript).
- **Invariantes y amenazas.** I-1 y I-3 (documento y secreto de identidad no salen del dispositivo), I-4 (riesgo de la IP), I-5 (servicio aparte en cada nodo), I-8 (bibliotecas auditadas a través de `social-crypto`) e I-9. Actualiza `02` §2 y §3 y `12`; `04` recibe las amenazas de la lista en F1-T04.

## ADR-029. Reglas de invitación de la alfa

- **Fecha y estado.** 2026-12-16. Decisiones del responsable (documento «Invitaciones y caducidades de la alfa»). Se implementan sobre la arquitectura de ADR-028.
- **Contexto.** La alfa entra por invitación y el plan solo preveía una herramienta de administración. El responsable quiere que la gente también invite, que las reglas de caducidad se prueben desde la alfa y que las cuentas de la alfa no caduquen al terminarla.
- **Decisión.**
  1. **La invitación es un método de fuerza baja solo de la alfa.** Da nivel 1 y lo conserva la cuenta que entró así mientras siga activa (punto 7), también al terminar la alfa.
  2. **Nivel 2 de prueba durante 60 días** desde el canje: durante ese plazo la invitación cuenta como método de fuerza media. Pasado el plazo cuenta el mejor método real; sin él, la cuenta queda en nivel 1 con su historial y sus seguidores.
  3. **Cupo:** cada cuenta puede tener 10 códigos activos cada 30 días. Quién puede invitar durante la alfa lo limita ADR-030, punto 5. Las primeras invitaciones salen de una llave de arranque del proyecto, sin cupo, y se ven en la lista pública como tales.
  4. **Un código sin usar vence a los 7 días** y su plaza vuelve al cupo. Cada código sirve una sola vez, también bajo carrera (ADR-028, regla de desempate).
  5. **Las invitaciones son anónimas:** quien invita demuestra que es miembro y que le queda cupo sin revelar quién es, y nadie puede reconstruir quién invitó a quién.
  6. **Seguir a quien te invitó** es una pregunta en la app, sin marcar por defecto; nunca automático, porque seguir es público.
  7. **Inactividad:** una cuenta que no abre la app en 90 días pierde su atestación de cuenta: no tiene nivel y no puede publicar (paso 6 de `06` §3), aunque conserva su historial y sus seguidores y sigue pudiendo leer como un visitante. La app renueva sola la entrada de la cuenta al abrirse; tras perderla, la cuenta vuelve sola al abrir la app, sin otra invitación (cambiado por ADR-033, punto 6). No es un «nivel 0»: los niveles siguen siendo de 1 a 3.
- **Descartado.**
  - Heredar el nivel de quien invita: cambia lo que vale un método según quién lo da y choca con el diseño del aval. Retirado por el responsable.
  - Cupo de 3 códigos: demasiado bajo para una alfa de 200 personas. Sin cupo: una persona podría fabricar cientos de cuentas con nivel 2 de prueba.
  - Inactividad por no publicar: castigaría a quien solo lee (`05` §6.2, «ausentarse no es fallar»).
  - Seguimiento automático: haría pública la cadena de invitaciones.
- **Consecuencias.**
  - **Encaje con I-14:** no es una excepción. I-14 permite cambiar la fuerza de un método con ADR aprobado, y esto es lo que hace este ADR: la invitación tiene fuerza media durante los 60 días siguientes al canje y fuerza baja después. El nivel sigue saliendo del mejor método; el cupo de 10 acota el riesgo.
  - F2-T17 cambia: las cuentas de la alfa no caducan; quedan en el nivel de su mejor método.
  - Verificarse no se premia: la prueba se da al entrar, no por verificarse.
- **Invariantes y amenazas.** I-14 (fuerza de un método y privilegios de un nivel con ADR) e I-5 (invitaciones anónimas). `04` recibe la amenaza de granjas por cadenas de invitaciones en F1-T04.

## ADR-030. Protocolo de la lista de verificación: entradas, testigos y puesta al día

- **Fecha y estado.** 2026-12-22. Propuesta; se acepta al fusionar este PR. El responsable ya decidió (2026-12-22) la biblioteca para probarla en la alfa, los testigos en lugar de la regla de 24 horas y que un nodo pueda volver tras meses apagado. Los puntos 2, 4, 6 y 10 y la forma concreta del 3 y del 5 son propuestas nuevas. Cambian ADR-029 la inactividad (de 90 días a entre 90 y 100), el final de la prueba (hasta 70 días) y quién puede invitar; el responsable confirmó los tres cambios el 2026-12-23. También confirmó ese día la espera de hasta 24 horas del alta, la biblioteca sin auditoría completa (solo en la alfa), el testigo único, el mínimo de 20 inscritos y la consecuencia de perder todas las llaves. Tarea relacionada: F1-T04. Sustituye el punto 3 de ADR-028 y, solo para la alfa, amplía ADR-003.
- **Contexto.** ADR-028 pedía Semaphore v4 y una regla de desempate de 24 horas. El spike (`spikes/F1-T04-bibliotecas.md`) encontró que Semaphore v4 depende de la curva BN254, que la Ethereum Foundation pidió tratar como insegura el 2026-12-06. Y la regla de 24 horas falla con un nodo que estuvo apagado: al volver no puede saber qué alta llegó primero y puede quedarse con una lista distinta.
- **Decisión.**
  1. **Sistema de pruebas.** `semaphore-rs` de World con ProveKit, siempre a través de `social-crypto` (I-8) y con versión fija. Cada entrada lleva `proof_system`, un número de versión, para poder cambiarlo. Se permite solo en la alfa aunque la unión de Semaphore con ProveKit no tenga auditoría pública: antes de G2 se audita o se cambia, y así consta en el criterio de G2. Los cambios que necesita para compilar a WASM viven fijados y revisados como dependencia de `social-crypto`, no como copia suelta. El aviso sobre BN254 no le afecta del mismo modo: usa el campo numérico de esa curva, pero la solidez de la prueba descansa en funciones hash y no en la dificultad del logaritmo discreto en la curva. Un cambio conserva la cuenta, sus publicaciones y sus seguidores; solo hay que verificarse otra vez si el sistema anterior permitía inventar personas.
  2. **Entradas.** JSON canónico con las reglas de `06` §1. El identificador es SHA-256 del contenido **sin la prueba**, porque la misma prueba se puede escribir de varias formas (hallazgo S de su auditoría). Hay cuatro clases:
     - `enroll`: método, código del método, compromiso de identidad, vigencia y prueba. En la invitación, el código sale de la casilla usada (punto 5).
     - `cut`: número, instante que declara, lista ordenada de los compromisos vigentes de un grupo en ese instante y raíz del árbol. Sus reglas están en el punto 10.
     - `account`: llave de la cuenta, nivel, época, `valid_from`, `level_until`, `valid_until`, corte usado, código de cuenta y prueba de pertenencia. La prueba queda ligada a todos esos campos. El ámbito es el de `05` §8.
     - `rotate`: el evento `account.rotate` firmado por la llave anterior, o su cancelación (punto 3). No lleva prueba.
  3. **Testigos.** Un testigo comprueba la entrada y firma, una sola vez por código, qué entrada vio primero; en los cortes, una sola vez por nivel y número de corte. En `account` el código queda unido a la llave de la cuenta, así que las renovaciones de esa misma cuenta sí se aceptan. Con firmas de **más de dos tercios** de los testigos la entrada queda confirmada y las lleva consigo. Un testigo no puede crear cuentas: sin prueba válida, su firma no vale. Una entrada sin confirmar no da nivel. Un `account.rotate` firmado por la llave anterior se registra en la lista como entrada `rotate`, y así lo conocen los testigos. La llave nueva también firma la entrada y no puede tener entradas previas. Los testigos firman una sola rotación pendiente por llave. Surte efecto a las 72 horas de quedar confirmada, salvo que la llave anterior la cancele, y entonces pasan a la llave nueva **todos** los códigos unidos a la anterior, de cualquier época. Desde ese momento los testigos rechazan toda entrada nueva para la llave retirada. Sin la llave anterior no se puede volver a unir en esa época: la rotación autorizada por recuperación y la reinscripción de un método (`05` §11, paso 4) quedan cerradas en la alfa hasta el diseño de D-21, y los testigos las rechazan. Confirmado por el responsable: quien pierda todas sus llaves en la alfa solo vuelve con una invitación nueva y una cuenta nueva.
  4. **Conjunto de testigos.** El primero va en el software: solo el servidor del responsable. Cada cambio es una versión numerada, firmada por más de dos tercios del conjunto anterior, y fija la huella de todo lo confirmado hasta entonces. Un testigo del conjunto anterior deja de firmar entradas en cuanto firma el cambio; lo que quede a medias lo reenvía la app. Las firmas de una entrada se comprueban con la versión que la confirmó: lo incluido en esa huella sigue valiendo, y una firma de un conjunto retirado que no esté en ella no vale. Con uno, dos o tres testigos no puede faltar ninguno; con cuatro puede faltar uno.
  5. **Invitaciones (ADR-029).** Durante la alfa solo pueden invitar las identidades que entraron con la llave de arranque y las que tengan nivel 2 o 3 por un método real; forman un grupo propio con sus cortes. Quien invita demuestra que pertenece a ese grupo y usa una de sus 10 casillas del periodo de 30 días; la prueba queda ligada a una llave de un solo uso y a una fecha de vencimiento a 7 días. El invitado recibe esa llave como código y firma con ella su compromiso. La lista solo ve la invitación al canjearse, así que un código vencido libera su casilla sin más pasos. Mientras espera, la prueba se guarda cifrada en un nodo hasta 7 días, con una clave derivada del código.
  6. **Vigencias.** Cada renovación es una sola entrada `account` con dos plazos: vale 100 días (`valid_until`) y, si es de nivel 2 o 3, ese nivel dura 10 días (`level_until`); después la misma entrada cuenta como nivel 1. Al abrirse, la app renueva una entrada de nivel 1 si han pasado más de 10 días, y una de nivel 2 o 3 si han pasado más de 5, para no perder el nivel entre dos aperturas cercanas. La cuenta queda inactiva entre 90 y 100 días después de la última apertura. Ningún plazo pasa del fin de su época. **Cambio de época:** en los 30 días finales de la época N, los testigos solo aceptan un código de la época N+1 para la llave vigente de una cuenta que tenga unido un código de la época N; antes de esos 30 días rechazan todo código de N+1; quien se da de alta en esos días usa primero el de la N.
  7. **Nivel de un evento.** El paso 6 de `06` §3 usa la entrada `account` confirmada y vigente en `created_at`, con la regla de ADR-027. Como no hay entradas separadas por nivel, la más reciente siempre dice el nivel correcto. `valid_from` es una hora fija (cada 6 horas) posterior al momento en que los testigos reciben la entrada, como mucho la segunda que venga, y mayor que el de la entrada anterior de la cuenta. No depende del corte, así que se puede renovar aunque el grupo no cambie; no hay empates, y una entrada nunca cambia el nivel de eventos ya publicados. Quien no tenga la lista puede pedir la entrada con sus firmas y comprobarla. `account.attest` deja de existir.
  8. **Volver tras estar apagado.** Un nodo que lleva más de 24 horas sin contacto entra en modo de puesta al día: no recibe altas ni firma como testigo. Pide a varios nodos los cambios de testigos y las entradas que le faltan, comprueba pruebas y firmas, y descarta lo que tenía sin confirmar. Lo confirmado gana. La app reenvía lo que no llegó a confirmarse.
  9. **Emisores de pasaporte.** La lista de emisores aceptados es una versión numerada que firman más de dos tercios de los testigos. Su contenido se decide con D-23.
  10. **Cortes.**
      - Hay uno cada 6 horas por grupo, a horas fijas, solo si cambió algo o si el último tiene 12 horas (ADR-043). Los testigos aceptan el último, tenga la edad que tenga, y los publicados en las 24 horas anteriores.
      - Un corte contiene todos los compromisos del anterior que sigan vigentes, más los nuevos. Solo se sale por vencimiento.
      - Una cuenta solo puede usar un corte con **20 compromisos o más**. La app y los testigos rechazan los menores.
      - Un nodo comprueba que cada compromiso viene de una inscripción confirmada y vigente, que no falta ninguno del corte anterior y que la raíz es correcta. No puede comprobar que los testigos incluyeran todas las nuevas; quien falte lo ve en su app y reenvía.
      - La app descarga el corte entero, así que nunca pregunta por su propio lugar.
      - El alta espera hasta que, contando la propia, haya 5 inscripciones nuevas en el grupo, y después un tiempo al azar. Si no llegan, se envía igual a tiempo para que la cuenta sirva como mucho 24 horas después de la inscripción, salvo que el grupo aún no llegue a 20.
  11. **Quién guarda las pruebas.** Todo nodo comprueba la prueba al recibir una entrada y conserva la entrada con sus firmas. Las pruebas de `enroll` las guardan los testigos y los nodos que ofrezcan espacio; los demás pueden borrarlas. El gobernador manda siempre (I-11): si la lista no cabe en el límite del usuario, el nodo deja de replicarla y consulta a otros.
- **Descartado.**
  - Semaphore v4, con cualquier implementación: depende de BN254.
  - Pasar Semaphore a otra curva: exige un circuito propio (ADR-003).
  - Credenciales BBS: necesitan un firmante (ADR-028).
  - Desempate a las 24 horas: no funciona con nodos apagados.
  - Consenso completo entre nodos: no hace falta ordenar todas las entradas, solo impedir dos con el mismo código.
- **Consecuencias.**
  - Un alta se confirma en cuanto responden los testigos, no en 24 horas.
  - **Riesgo aceptado en la alfa:** con un solo testigo, si ese equipo se apaga no hay altas ni renovaciones, y puede retrasarlas o rechazarlas. No puede inventar cuentas.
  - Más de dos tercios de testigos tramposos pueden dejar que una persona real repita su código. Quedan dos firmas contradictorias que los delatan.
  - Quien envíe a la vez dos entradas distintas con el mismo código puede bloquear su propio código. La app siempre reenvía la misma.
  - **La prueba de 60 días puede durar hasta 10 días más,** porque la entrada de nivel 2 ya emitida sigue valiendo hasta vencer. Acortarlo obligaría a mostrar una fecha que ayudaría a relacionar inscripción y cuenta.
  - **Sin cuentas dobles en el cambio de época.** Toda cuenta viva en la época N gasta un código de esa época, y cada identidad solo tiene uno. Quien intente usar su código de la época N+1 con otra llave debe esperar a que empiece esa época, cuando la cuenta anterior ya venció. No revela nada nuevo: los dos códigos van con la misma llave de cuenta, que ya es pública.
  - **Cadenas de invitaciones.** Un invitado directo tramposo puede fabricar unas 10 cuentas por periodo, pero esas cuentas no pueden invitar, así que no crecen en cadena.
  - **Protección real cuando entra poca gente.** Lo que esconde un alta es cuántas inscripciones nuevas hubo cerca, no solo el tamaño del corte. Si en 24 horas solo se inscribe una persona, quien reconozca su inscripción (quien la invitó o, con `chip`, el emisor del documento) puede suponer cuál es su cuenta. El plazo máximo acepta ese riesgo para no dejar a nadie esperando sin fin; la app lo avisa y permite esperar más.
  - **Arranque lento.** Nadie puede crear una cuenta hasta que haya 20 inscritos, ni invitar hasta que haya 20 en el grupo que invita, ni usar el nivel 3 hasta que 20 personas lo tengan. El mínimo no protege de quien fabrique inscripciones para rellenar un grupo.
  - Quien invita puede reconocer en la lista la inscripción de su invitado, pero no su cuenta.
  - Los periodos de 30 días son iguales para todos: en el cambio de periodo se pueden dar hasta 20 invitaciones seguidas.
  - Cada prueba ocupa unos 380 KB en JSON. Los nodos pueden borrar las pruebas de entradas `account` vencidas y conservar sus firmas; las de `enroll` siguen el punto 11.
  - Si se pierde la llave del único testigo no hay altas ni cambios de testigos. ADR-034 decide cómo se recupera el sistema.
- **Invariantes y amenazas.** I-1, I-3, I-5, I-8, I-9 e I-14 se mantienen. `04`, `05` §7 y §8, `06`, `spec/` y los vectores cambian en el PR siguiente de F1-T04, una vez aceptado este ADR. La mención a Semaphore v4 en CLAUDE.md §1 y ANTIGRAVITY.md solo se cambia si el responsable lo pide.

## ADR-031. libp2p en un programa aislado, con una sola app para el usuario

- **Fecha y estado.** 2026-12-22. Decidida por el responsable para la alfa (D-20, opción D). La forma de guardar la llave y la política de dependencias son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T04.
- **Contexto.** libp2p trae su propia criptografía y choca con I-8 y `deny.toml` (`15` D-20). El responsable quiere que la comunicación entre nodos sea la definitiva desde la alfa.
- **Decisión.**
  1. El nodo tiene dos programas: el **portero** (red, con libp2p) y el **administrador** (comprueba y guarda). El portero vive en un espacio de trabajo propio, con su `Cargo.lock` y su política de dependencias, como `fuzz/`. La regla del espacio principal no cambia.
  2. El portero solo transporta bytes. No abre bases de datos ni decide si algo es válido: todo lo comprueba el administrador (I-9).
  3. La llave del nodo la crea y la guarda `social-crypto` en el administrador, y con ella autoriza una llave de transporte del portero que caduca. El portero nunca ve la llave del nodo.
  4. Los dos se hablan por un canal local, con un formato propio y documentado que no menciona libp2p, para poder cambiar la red sin tocar el administrador. El portero corre con los permisos mínimos y el administrador trata lo que llega por ese canal como dato hostil: su lector se prueba con fuzzing.
  5. Para el usuario es una sola app: un instalador, una versión, un icono y una pantalla de estado que dice cuál falla. Se abren y se cierran juntos.
  6. Vara para la criptografía de transporte: se acepta sin auditoría formal de `snow` porque lo que protege ya va firmado y se comprueba después. No se envían secretos por ese canal.
- **Descartado.** Las opciones A, B y C de D-20, con los motivos que recoge `15`. Usar HTTPS en la alfa y cambiar después: el responsable no quiere rehacer la comunicación. Construir ahora una red propia: es mucho trabajo sin necesidad probada.
- **Consecuencias.** Un fallo del portero deja al nodo aislado, pero no permite inventar cuentas. Hay que mantener un segundo árbol de dependencias y ampliar CI para revisarlo (zona sensible, con su propia aprobación). Falta medir la conexión directa entre casas y el comportamiento con cientos de nodos (`spikes/S2-red.md` §6).
- **Invariantes y amenazas.** I-8 se mantiene en el espacio principal y se acota en el del portero. I-4: las IP de otros nodos solo viven en memoria. I-9 e I-11 no cambian.

## ADR-032. Inscripción, alta y renovación por Tor, también desde la web

- **Fecha y estado.** 2026-12-22. El responsable aprobó probar Tor en la web y que entrara en la alfa si funcionaba; la prueba salió bien en un computador y un teléfono (`spikes/F1-T04-bibliotecas.md` §3). La excepción a I-8 va más allá de la de ADR-025, porque es criptografía cargada por el cliente web; el responsable la aprobó expresamente el 2026-12-23. Tarea relacionada: F1-T04. Adelanta F2-T13 a F1-T34.
- **Contexto.** Quien vea llegar la inscripción y el alta desde la misma casa y casi a la vez puede relacionarlas. Un relevo propio no sirve: quien tenga dos nodos junta las dos mitades. Social debe funcionar como web en cualquier dispositivo.
- **Decisión.**
  1. Inscripción, alta, renovación, y guardar y recoger una invitación viajan por Tor: con `tor-js` (Arti compilado a WASM) en la web y con Arti en la app de escritorio.
  2. **Excepción acotada a I-8:** ese módulo usa su propia criptografía solo como transporte. No recibe el secreto de identidad ni las llaves; solo ve el mensaje ya preparado por el núcleo.
  3. Lo compilamos nosotros desde código revisado, de forma reproducible, con versión fija y Arti 2.8 o posterior, y se sirve desde Social, sin descargas de terceros (I-6).
  4. **Relleno, espera y grupos son obligatorios:** cada app envía al abrirse un mensaje de relleno igual por fuera a uno real; el alta espera un tiempo al azar tras la inscripción; los nodos publican por grupos y sin hora exacta.
  5. Si Tor falla, la app avisa y reintenta. Nunca envía por la vía normal sin decirlo.
  6. En la alfa, la puerta de entrada a Tor la maneja alguien distinto del dueño del nodo que recibe la inscripción. La web se conecta a ella, pero no carga de ella código ni recursos. El responsable aceptó esa conexión el 2026-12-23 (I-6).
- **Descartado.** Extensión del navegador: Chrome no las admite en el teléfono. Solo la app de escritorio: deja fuera la web. Relevo HTTP Oblivious de una empresa: queda como plan B.
- **Consecuencias.** La descarga añade unos 2 MB al crear la cuenta. La primera conexión tardó unos 4 segundos en la prueba. Quien vigile a la vez la puerta y el nodo todavía puede comparar horarios, con más acierto cuanta menos gente haya. Falta probar datos móviles, Firefox, Safari, iPhone y el envío de una prueba completa. No se encontró auditoría pública de `tor-js`.
- **Invariantes y amenazas.** I-4 e I-5 (reduce el riesgo abierto de ADR-028), I-6 e I-8 (excepción acotada).

## ADR-033. Formato de las entradas de la lista

- **Fecha y estado.** 2026-12-26. El responsable aprobó el plan el 2026-12-25; este ADR se acepta al fusionar su PR. Tarea relacionada: F1-T04. Precisa ADR-030, sin cambiar sus decisiones, salvo el punto 6, que cambia el punto 7 de ADR-029 y que el responsable confirmó el 2026-12-25.
- **Contexto.** ADR-030 fija qué contiene cada entrada, pero no sus bytes. Al escribir el formato aparecieron huecos que dos nodos podrían resolver de forma distinta.
- **Decisión.** El formato es el de `06` §11. Lo que añade a ADR-030:
  1. **La llave de la cuenta firma su entrada, y cada llave tiene un solo código por época.** Sin esto, cualquier miembro podría publicar una entrada de nivel 1 para la cuenta de otro y, por ser la más reciente, bajarle el nivel.
  2. **Una sola escritura por código y compromiso.** Deben ser menores que el orden del campo y distintos de cero. Sin esto, un código serviría más de una vez.
  3. **Plazos exactos.** `valid_until` y `level_until` se calculan; no los elige el cliente, que así no se distingue de los demás.
  4. **Las 72 horas de una rotación cuentan desde que llega a los testigos,** no desde la fecha que escribe quien la firma. Quien robe la llave no puede acortar el plazo para cancelar.
  5. **Una clase por método de inscripción** (`enroll.invite_root`, `enroll.invite`), para que añadir un método no cambie los existentes. El conjunto de testigos también es una entrada (`witness_set`).
  6. **Una cuenta inactiva vuelve al abrir la app.** ADR-029 pedía una invitación nueva. La lista es anónima y no sabe qué inscripción es de esa cuenta, así que la inscripción sigue valiendo y no se podría exigir de verdad.
  7. **El vencimiento a 7 días de una invitación anónima lo pone la app.** Los nodos solo comprueban que no pase de 7 días después del periodo: la lista no sabe cuándo se creó. No permite dar más invitaciones. (ADR-045 añade otro límite: el corte con que se hizo.)
  8. **Una cancelación lleva su hora y las rotaciones surten efecto en horas fijas.** Así todos los nodos saben si llegó a tiempo, y una cancelación tardía no deshace un cambio ya hecho. Desde F1-T28 lo exige también el evento `account.rotate` (`06` §4): si no, la pasarela aceptaría un cambio que la lista rechaza.
- **Descartado.** Un campo `method` dentro de una sola clase `enroll`: cada método tiene campos distintos. Quitar ya `account.attest`: la pasarela se quedaría sin niveles hasta F1-T28.
- **Consecuencias.** Códigos de error nuevos, esquemas en `spec/schemas/list/` y vectores en `spec/vectors/list.json`. Un corte de 8 MiB admite unos 120 000 compromisos: basta para la alfa, pero algún día habrá que partirlo, con otro ADR. La lista de emisores (ADR-030, punto 9) no tiene formato todavía: depende de D-23. La prueba y la raíz de los cortes no se comprueban hasta F1-T29, y hasta entonces ningún servicio acepta entradas.
- **Invariantes y amenazas.** I-5, I-8 e I-9. `04` §4 a §7 recoge las amenazas.

## ADR-034. Llave de emergencia para nombrar testigos

- **Fecha y estado.** 2026-12-26. El responsable decidió el 2026-12-25 que haya una llave de emergencia aparte. Ese mismo día confirmó el punto 3, que sustituye a lo que había aprobado antes (que se apagara sola con cuatro testigos). Los puntos 4 y 5 son propuestas y se aceptan al fusionar. Tarea relacionada: F1-T28. Completa el punto 4 de ADR-030.
- **Contexto.** En la alfa hay un solo testigo. Si pierde su llave, nadie confirma altas ni renovaciones, y tampoco se puede nombrar otro, porque el cambio lo firma el conjunto anterior.
- **Decisión.**
  1. **Una llave aparte,** que el responsable crea y guarda fuera de línea. Su parte pública va en el software, junto al primer conjunto de testigos.
  2. **Solo nombra testigos,** con una clase propia, `witness_set.emergency`. No confirma inscripciones, cuentas ni cortes.
  3. **Se retira con una versión nueva,** no sola. Cuando haya cuatro testigos en equipos y manos distintos, la red aguanta perder uno: se publica una versión que parte de ese conjunto y ya no trae la llave, y el responsable la destruye. Si la apagara el número de testigos, quien robe el equipo del único testigo la anularía nombrando cuatro llaves suyas.
  4. **Gana a un cambio normal con el mismo número.** Si el equipo del testigo no se dañó, sino que lo robaron, el ladrón también puede firmar un cambio. Gana aunque el sustituido, o alguno posterior, tenga cuatro testigos o más. Entre dos de emergencia queda el de identificador menor, para que todos los nodos elijan el mismo.
  5. **Solo sirve sobre un conjunto pequeño.** No puede nombrar el conjunto que sigue a uno de cuatro testigos o más: `check_entry` rechaza la entrada si algún conjunto anterior a su número los tuvo. Es una barrera más, no lo que la retira: la llave todavía puede sustituir un conjunto anterior.
- **Descartado.** Una copia de la llave del testigo: dos equipos con ella podrían contradecirse, y quien robe la copia firma como testigo. No guardar nada: obligaría a instalar otra versión en todos los nodos para recuperarse.
- **Consecuencias.**
  - Hasta que se retire, quien tenga esa llave decide quién confirma, y puede deshacer lo confirmado después del conjunto que sustituya. No puede inventar cuentas: cada una necesita su prueba.
  - Si la roban antes, la carrera entre el ladrón y el dueño no tiene ganador claro: cualquiera de los dos puede buscar un identificador menor. Se resuelve con una versión nueva del software.
  - Lo confirmado que no conozca quien haga el cambio de emergencia deja de valer, y la app lo reenvía. Conviene hacerlo desde el nodo más al día.
  - Cambiar la llave de emergencia pide una versión nueva del software.
  - La herramienta es `tools/emergency-key`, sin conexiones de red: crea la llave, comprueba una copia y firma la petición que prepara un nodo. Los pasos están en `docs/runbooks/llave-de-emergencia.md`.
  - **No lleva contraseña** (decisión del responsable, 2026-12-26): olvidarla la inutilizaría justo cuando hace falta. A cambio, quien encuentre una copia puede usarla.
- **Invariantes y amenazas.** I-3: la llave nunca toca un nodo ni el repositorio. I-8 e I-9 no cambian. `04` recoge el robo de cada llave.

## ADR-035. Cómo se hablan el portero y el administrador

- **Fecha y estado.** 2026-12-26. El responsable aprobó el 2026-12-25 el punto 5: las dependencias, sus excepciones y los trabajos de CI. El 2026-12-26 aceptó expresamente la excepción a I-11, con el alcance que se indica abajo. El resto son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T28. Concreta ADR-031.
- **Contexto.** ADR-031 separa la red (portero) de lo que comprueba y guarda (administrador), pero deja abierto el canal, la llave de transporte y la política de dependencias.
- **Decisión.**
  1. **Canal por la entrada y la salida estándar.** El administrador arranca el portero como proceso hijo. No hay puerto local que otro programa pueda usar, ni contraseña que guardar, y al cerrarse uno se cierra el otro. Funciona igual en Linux y en Windows.
  2. **Formato binario propio y mínimo** en `social-link`, sin dependencias. Lo usan los dos programas. Se prueba con fuzzing.
  3. **Llave de transporte nueva en cada arranque,** solo en memoria. No es la llave del nodo ni la identifica. El administrador la autorizará con la llave del nodo por un plazo (ADR-031, punto 3).
  4. **El portero no decide nada.** No reintenta, no elige con quién hablar ni guarda direcciones. Solo aplica topes (`08` §3.1), entre ellos uno por dirección de origen, que solo él puede contar porque el administrador no la ve.
  5. **Dependencias.** `libp2p` 0.57.1 con QUIC, TCP, Noise, Yamux, petición-respuesta y ping. En `crates/social-net/deny.toml` se admiten `ring`, `aws-lc-rs` y `paste` (sin mantenimiento, solo al compilar en Linux). El `deny.toml` de la raíz no cambia.
- **I-11 y el gobernador.** I-11 pide permiso del gobernador de recursos para usar la red, y el gobernador llega en F3. **Excepción decidida por el responsable:** hasta F3 el portero solo corre donde un operador lo enciende a propósito (testigos y servidores de la alfa), nunca dentro de la app de los usuarios, y con el máximo de conexiones que fija `Start`. El gobernador se conectará en esa orden, sin cambiar el portero.
- **Descartado.** Un puerto local: obliga a autenticar a quien se conecta. Un socket de Unix o una tubería con nombre: dos códigos distintos según el sistema. JSON en el canal: los contenidos son bytes y habría que convertirlos.
- **Consecuencias.**
  - El portero hereda los permisos del usuario. Quitarle el acceso al disco y al resto del sistema depende de cada sistema operativo y queda pendiente; ADR-031 pide permisos mínimos.
  - Un cambio incompatible entre porteros pide otro nombre de protocolo.
  - Hay que actualizar dos `Cargo.lock`, y las 200 piezas de libp2p no se han leído una por una.
- **Invariantes y amenazas.** I-4 e I-9 se mantienen: el portero no escribe registros ni dice quién llama, y todo lo que transporta lo comprueba el administrador. I-8 queda acotada en el portero (ADR-031).

## ADR-036. Los nodos se identifican en cada conexión, y quien recibe una entrada reúne las firmas

- **Fecha y estado.** 2026-12-26. Propuesta; se acepta al fusionar este PR. Tarea relacionada: F1-T28. Concreta ADR-030 y ADR-031.
- **Contexto.** ADR-035 deja al portero sin saber quién es cada nodo. Falta decir cómo se reconocen los administradores, quién junta las firmas de los testigos y cómo llega una entrada a todos.
- **Decisión.**
  1. **Autorización por conexión.** La llave del nodo firma la llave de transporte de esa conexión por 24 horas (`08` §3.2). El portero nunca ve la llave del nodo.
  2. **La llave de un testigo es la llave de su nodo.** Así, al conectarse, se sabe que ese nodo es testigo sin otra lista. Cada uso firma un dominio distinto.
  3. **Reúne las firmas el nodo que recibe la entrada,** y comprueba cada una antes de unirlas. No hay un nodo coordinador.
  4. **Cualquier nodo identificado puede pedir firmas y repartir entradas.** Identificarse no da confianza: la entrada vale por sus pruebas y sus firmas (I-9).
  5. **Los cortes los hace solo el testigo único.** Con varios, si cada uno firma el suyo se gasta el número sin confirmar ninguno. El acuerdo entre testigos se diseña antes de nombrar el segundo.
- **Descartado.** Usar la llave del nodo como llave de transporte: el portero tendría que verla. Una lista cerrada de nodos admitidos: alguien tendría que administrarla.
- **Consecuencias.**
  - El testigo ve qué nodo le envía cada entrada. No dice de quién es la cuenta, y quien la crea llega a ese nodo por Tor (ADR-032).
  - `services/registry` depende directamente de `tokio` en producción. Antes solo lo usaba en las pruebas, y ya lo traía `sqlx`.
  - PostgreSQL conserva el orden en que se escribió cada fila (`xmin`), aunque no haya una columna de hora. Quien lea la base de datos de un nodo podría acercar una inscripción a una cuenta por ese orden. Lo limitan las horas fijas y la espera de `06` §11.4.
  - Si más de dos tercios de los testigos firman dos entradas contradictorias, decide ADR-037.
- **Invariantes y amenazas.** I-4: no se guarda ninguna dirección. I-8: las firmas pasan por `social-crypto`. I-9 e I-11 siguen como en ADR-035.

## ADR-037. Ponerse al día comparando listas, con lo descargado en espera

- **Fecha y estado.** 2026-12-26. Propuesta; se acepta al fusionar este PR. El responsable pidió el 2026-12-22 que un nodo pueda volver tras meses apagado sin causar conflictos. Tarea relacionada: F1-T28. Concreta el punto 8 de ADR-030.
- **Contexto.** ADR-030 dice qué debe pasar al volver, pero no cómo. Las entradas se citan entre sí, y la lista no guarda la hora de llegada de nada para no ayudar a emparejar una inscripción con una cuenta.
- **Decisión.**
  1. **Comparar huellas y pedir lo que falta** (`06` §11.8). Es el mismo camino para un nodo nuevo, uno que vuelve y uno que perdió un mensaje.
  2. **El orden sale de la propia entrada.** Todo lo que una entrada cita es de una hora fija anterior a la que ella declara. Quien descarga ordena por esa hora; quien envía no tiene que saber ni revelar ningún orden.
  3. **Tabla de espera (`staged`).** Lo descargado se guarda aparte hasta que se puede usar. Así una ausencia larga no depende de una sola conexión ni de la memoria, y un cambio de testigos que sustituye a otro se aplica de una vez.
  4. **Contradicciones.** Lo confirmado y lo que solo firmó este testigo se anotan aparte, y entre dos entradas confirmadas manda el valor menor.
  5. **Sin comparar en 24 horas, no se reciben altas ni se firma,** salvo el testigo único. Solo cuentan los nodos configurados y los testigos vigentes.
- **Descartado.** Guardar un número de orden por nodo: revela el orden de llegada, y cada nodo tendría uno distinto. Volver primero al conjunto anterior y descargar después: mientras tanto valdría otra vez la llave de un testigo robado.
- **Consecuencias.**
  - Un nodo configurado o un testigo puede mentir en el resumen u ocultar entradas. Lo que oculte llega de otro; lo que invente no pasa las firmas.
  - La comparación lee todos los identificadores: 32 bytes por entrada cada 10 minutos y por nodo. Con cientos de miles de entradas habrá que comparar por partes.
  - Lo que está en espera ocupa disco hasta que llegue lo que falta. Solo entra lo que ya firmaron los testigos.
- **Invariantes y amenazas.** I-5: `staged` no relaciona inscripciones con cuentas. I-9: nada en espera cuenta para niveles ni para firmar.

## ADR-038. La pasarela pregunta el nivel por un canal local

- **Fecha y estado.** 2026-12-26. Propuesta; se acepta al fusionar este PR. Tarea relacionada: F1-T28. Concreta el punto 6 de ADR-028.
- **Contexto.** La lista y la pasarela son servicios con bases de datos separadas (I-5), y los servicios no se importan entre sí. La pasarela necesita el nivel de una cuenta en el instante de cada evento.
- **Decisión.**
  1. **Una pregunta y un byte de respuesta** por TCP local (`06` §11.9), sin dependencias nuevas.
  2. **Cada lado demuestra que puede leer un archivo privado,** con dos claves al azar que cambian en cada arranque. Son contraseñas de un solo uso, no un protocolo criptográfico propio (I-8); el azar y la comparación salen de `social-crypto`.
  3. **La pasarela no guarda el nivel.** Un cambio en la lista cuenta desde la siguiente pregunta.
  4. **La lista manda sobre `account.attest`,** que hasta F1-T29 sigue valiendo solo para las llaves que la lista no conoce. (Retirado en ADR-044.)
  5. **Si la lista no contesta,** la pasarela pide reintentar (503) en lugar de rechazar.
- **Descartado.** Un puerto fijo sin claves: cualquier programa del equipo, de cualquier usuario, podría ocuparlo con el servicio apagado y dar nivel 3 a quien quisiera. Una sola clave que diga la pasarela: quien ocupe el puerto la oye y puede contestar igual. Un socket de archivo: no sirve igual en Windows. Leer la base de datos de la lista: rompe I-5. HTTP: añade un servidor y un cliente a dos servicios para un solo byte. Copiar los niveles a la pasarela: hay que mantenerlos iguales tras cada cambio de testigos.
- **Consecuencias.**
  - Quien ocupe el puerto con el servicio apagado oye la clave de la pasarela, pero no puede contestar: la del servicio solo la tuvo el proceso que ya terminó, y el siguiente arranque crea otras.
  - No protege de un programa que corra con el mismo usuario que los servicios ni de un administrador del equipo: pueden leer el archivo. En Windows, la carpeta debe ser privada de ese usuario.
  - Los dos servicios corren con el mismo usuario del sistema.
  - Cada evento con firma válida cuesta una pregunta local más.
  - Lo pone en marcha el programa del nodo (ADR-039).
- **Invariantes y amenazas.** I-4 e I-5: no viaja ni se guarda ninguna IP, compromiso, código ni método.

## ADR-039. El nodo es un solo programa que dice qué mitad falla

- **Fecha y estado.** 2026-12-26. El responsable pidió que las dos mitades del nodo se vean y arranquen como una sola, y aprobó el plan ese día. Los detalles son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T28.
- **Decisión.**
  1. **Un ejecutable, `social-node`,** en `services/registry`. Arranca el portero como proceso hijo (ADR-035), lo vuelve a abrir si se cierra y atiende a la pasarela (ADR-038).
  2. **El estado va en un archivo** de la carpeta privada del nodo, y `social-node status` lo lee. No hay otro puerto que proteger, y la interfaz que venga después puede leer el mismo archivo.
  3. **La base de datos se pone al día al arrancar.** Es de un solo nodo, y quien lo enciende no tiene por qué saber qué es una migración.
  4. **La llave del nodo se crea sola la primera vez** y se guarda sin contraseña en la carpeta privada, para que el nodo vuelva solo tras un corte de luz. En Unix el programa no arranca si otro usuario puede entrar en esa carpeta.
  5. **Los cambios de testigos de emergencia se hacen con el mismo programa,** sobre la base de datos, con el nodo encendido o apagado.
  6. **Cualquier nodo puede llevar un cambio de testigos a otro,** aunque no sea de referencia. Las firmas lo comprueban, y no deja al otro al día. Matiza el punto de ADR-037 sobre con quién se compara la lista: sin esto, quien tuviera de testigo a un ladrón no se enteraría del cambio de emergencia.
- **Descartado.** Un puerto local para el estado: otro canal que autenticar. Pedir contraseña al arrancar: el nodo no volvería solo.
- **Consecuencias.**
  - Quien entre en el equipo con el mismo usuario puede leer la llave del nodo. Si es el testigo, puede firmar por él: es el caso que cubre ADR-034.
  - En Windows el programa no comprueba los permisos de la carpeta. Lo pide el manual.
  - Mientras no estén las llaves de la alfa, hay que dar un archivo con las de la red. Quien use otro archivo está en otra red, no engaña a esta.
  - No hay instalador ni arranque automático con el sistema: van con el despliegue (F1-T27).
- **Invariantes y amenazas.** I-3: la llave del nodo no sale de su carpeta. I-4 e I-10: ni la pantalla ni el estado llevan direcciones, y los errores no repiten la configuración. I-11: solo se enciende a propósito (ADR-035).

## ADR-040. La llave raíz en la web: 24 palabras y una copia cifrada que se abre con passkey

- **Fecha y estado.** 2026-12-26. El responsable aprobó el plan ese día y eligió cómo se abre la llave raíz (punto 3). Los detalles son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T18. Cierra la vía técnica de ADR-022 y los puntos abiertos 1, 2, 3 y 6 del spike S5 (§6.1).
- **Contexto.** ADR-022 dice que la llave raíz no se guarda en el navegador. ADR-030 y ADR-033 dicen que la app renueva la cuenta sola al abrirse, y esa renovación la firma la raíz. Las dos cosas a la vez no se pueden cumplir. Además faltaba decidir qué codifica la frase y quién llama a WebCrypto.
- **Decisión.**
  1. **Un secreto por cuenta, de 32 bytes al azar.** Las 24 palabras (BIP-39, listas en español e inglés) son ese secreto, no una contraseña. No se usa la derivación de semilla de BIP-39.
  2. **La raíz se deriva de él:** `HKDF-SHA256(secreto, sin sal, "social/v1/account-root/0")` es su semilla Ed25519. El secreto de identidad sale del mismo secreto con otra etiqueta (ADR-043), así que la frase basta para todo. Si la raíz se rotara sin perder la frase, el número final permite otra.
  3. **Decisión del responsable: el navegador guarda el secreto cifrado y se abre con huella, rostro o PIN.** La clave sale de la extensión PRF de una passkey, `HKDF-SHA256(salida PRF, sin sal, "social/v1/account-seal")`, y cifra con XChaCha20-Poly1305 atada a la cuenta. Matiza el punto 2 de ADR-022: en el navegador queda una copia que no se abre sin la persona, y la raíz solo está en memoria mientras firma. Publicar no pide nada; renovar pide un toque, como mucho cada 5 o 10 días.
  4. **Sin PRF, la frase.** Quien no tenga passkey compatible escribe las 24 palabras para renovar. Que una passkey sirve se comprueba abriéndola una vez al crearla, no por lo que anuncia.
  5. **La llave de dispositivo es de WebCrypto, no exportable, y se usa desde `social-crypto` compilado a WASM** (vía B de D-19). El núcleo comprueba cada firma del navegador antes de darla por buena. No cambia I-8.
  6. **Un navegador sin Ed25519 en WebCrypto solo lee** (`E_CRYPTO_WEB_KEY_UNSUPPORTED`). No se crea una llave copiable en su lugar.
  7. **La cuenta no se guarda hasta que la persona demuestra que copió su frase.**
- **Descartado.**
  - Renovar sin pedir nada, con la raíz abierta en el navegador: un XSS se llevaría la cuenta entera en cualquier momento. El responsable lo descartó.
  - Que la renovación la firme el dispositivo: cambia el protocolo, y quien robe una sesión mantendría viva la cuenta.
  - Derivar el secreto de la passkey, como proponía S5: quien no tenga passkey, o use dos gestores, seguiría otro camino, y una passkey nueva daría otra cuenta.
  - Una sola etiqueta para todo, o guardar la frase cifrada: derivar por propósito permite añadir usos sin tocar lo guardado.
- **Dependencias nuevas en `social-crypto`,** aprobadas con el plan: `bip39` 3.0.0 (que trae `bitcoin_hashes` y `hex-conservative`) y, solo al compilar para la web, `web-sys`, `js-sys`, `wasm-bindgen` y `wasm-bindgen-futures`. De `bip39` se leyó lo que se usa. Ni ella ni `bitcoin_hashes` abren archivos o conexiones. `deny.toml` impide que otro crate las use.
- **Consecuencias.**
  - **Quien consiga las 24 palabras tiene la cuenta.** No hay forma de anularlas hasta que exista la recuperación con guardianes (D-21).
  - **Entrar en otro navegador pide las 24 palabras,** también con una passkey sincronizada: la copia cifrada no sale del navegador donde se creó. Que la passkey baste en otro equipo, como prevé ADR-022, necesita guardar esa copia en algún sitio sin enlazarla con la cuenta. Queda pendiente, igual que autorizar con QR desde otro dispositivo. Se aparta del punto 1 de ADR-022; el responsable lo confirmó expresamente el 2026-12-26: por ahora, solo las palabras. Las otras dos formas van en F2-T12.
  - Borrar los datos del navegador borra la copia y la llave. Se vuelve con la frase.
  - La passkey queda atada al dominio de la web. Cambiar de dominio obliga a usar la frase una vez.
  - En la web firma el navegador, no el crate auditado: la auditoría de G2 debe cubrir esa frontera.
  - **Un XSS puede quedarse con la cuenta entera si la persona acepta un toque.** No tiene que esperar a una renovación: puede pedir él mismo la huella o el PIN, con la misma ventana del navegador, y si la persona acepta obtiene el secreto. Sin ese toque solo puede firmar como el dispositivo mientras la página esté abierta: no puede llevarse la llave de dispositivo ni abrir la copia. Lo que lo evita es la CSP estricta y que no haya código de terceros (`10` §2).
  - **Probado por el responsable en Windows el 2026-12-26,** con este código y los navegadores reales: Chrome 159 y Edge 159 completan crear, firmar, renovar y no dejarse copiar. Edge no anuncia PRF al crear, pero sí da el secreto. Faltan Firefox, Android y Apple.
  - **Una passkey guardada en Bitwarden no sirve:** su extensión se pone delante de la del navegador y no entrega el secreto (`E_CRYPTO_PASSKEY_UNSUPPORTED`). Si la persona elige su equipo, funciona. La pantalla debe avisarlo y dejar reintentar (F1-T19).
- **Invariantes y amenazas.** I-3: el secreto sale del núcleo una sola vez, como frase para su dueño. I-8 sin cambios. `04`, fila «XSS y robo de llaves».

## ADR-041. El sistema de pruebas dentro de `social-crypto`

- **Fecha y estado.** 2026-12-26. El responsable aprobó el plan ese día, con las dependencias, sus excepciones y la copia de la biblioteca. También eligió ese día usar ya ProveKit 1.2.1, aunque obligue a cambiar más código ajeno. Los demás detalles son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T29. Aplica el punto 1 de ADR-030.
- **Contexto.** ADR-030 eligió `semaphore-rs` con ProveKit para la alfa. Trae unos 300 paquetes, entre ellos criptografía que `deny.toml` prohíbe fuera de `social-crypto`, y tal como se publica no compila para la web.
- **Decisión.**
  1. **Entra por `social-crypto`, con la característica `membership`,** apagada por defecto. Solo la activan el servicio de la lista y el módulo de alta de la web. Ni la pasarela ni el portero llevan esos paquetes.
  2. **Una copia en `third_party/semaphore-rs`,** la 0.6.2 publicada con cinco archivos cambiados:
     - `Cargo.toml` pide ProveKit 1.2.1 en vez de la 1.0.3, y añade las tres dependencias que necesita la web, que el grafo ya tenía.
     - `assets/30/semaphore.pkp` y `semaphore.pkv`, los datos del circuito, generados de nuevo para esa versión. El circuito (`noir/semaphore`) es el publicado.
     - `src/provekit/circuit.rs` lee en la web esos datos sin comprimir, y `build.rs` los descomprime al compilar.

     No se copian los datos de árboles de otra profundidad. Los comentarios y el `README` de la copia siguen nombrando la versión anterior: no se tocan, para cambiar lo mínimo.
  3. **Otra copia, `provekit-whir` 0.3.0,** en la que solo cambia `Cargo.toml`: deja de pedir la versión en ensamblador de SHA-256 (`sha2-asm`), que no compila con el compilador de Windows. El cálculo es el mismo, en Rust o con las instrucciones del procesador.
  4. **`pnpm check:supply` compara las dos copias con lo publicado:** cargo descarga cada paquete y comprueba su suma, y `scripts/check-third-party.mjs` compara el resto byte a byte y fija el contenido de los archivos cambiados.
  5. **La interfaz son cuatro operaciones:** compromiso, código, crear prueba y comprobar prueba, más la raíz de un corte. Los valores exactos están en `06` §11.3.
  6. **Una prueba que haga fallar a la biblioteca es una prueba falsa.** La comprobación recoge sus pánicos: un mensaje de la red no debe tumbar un nodo. No cubre la falta de memoria ni el desbordamiento de pila, que busca el objetivo de fuzzing, ni la web, donde un pánico aborta el módulo. Hoy la web solo crea pruebas.
- **Descartado.**
  - Usar ProveKit sin `semaphore-rs`: obligaría a escribir nosotros la preparación de la prueba (I-8).
  - Un crate aparte: rompe la regla de un solo acceso a criptografía.
  - ProveKit 1.0.3, la que fija la última `semaphore-rs` publicada (0.6.2): le faltan los arreglos de seguridad de la 1.2.
- **Por qué ProveKit 1.2.1** (revisado el 2026-12-26 en el código y el historial públicos de [ProveKit](https://github.com/worldfnd/provekit) y [WHIR](https://github.com/worldfnd/whir)). La 1.2 trae arreglos de seguridad. No encontramos ninguno que alcanzara a nuestro circuito con la 1.0.3, pero **es una lectura nuestra, no una auditoría**, y es mejor no depender de ella:
  - [Aviso #517](https://github.com/worldfnd/provekit/issues/517): con cero datos públicos, la constante 1 quedaba sin ligar. Lo arregla el cambio #524 (commit `890bbf98`), incluido desde la 1.2.0. Nuestro circuito tiene cuatro datos públicos.
  - WHIR 0.3 liga las afirmaciones al historial de la prueba antes de sortear los retos ([#305](https://github.com/worldfnd/whir/pull/305)); la 0.2 se lo dejaba a quien la llama.
  - El compilador se saltaba el primer dato público en uno de sus controles, que en el nuestro es la raíz.
- **Cómo se generaron los datos del circuito.** Con las bibliotecas publicadas del compilador de Noir 1.0.0 (`provekit_nargo` y `provekit_noirc_driver`) y `provekit-r1cs-compiler` 1.2.1, sobre `noir/semaphore` sin cambios y `poseidon` v0.4.0 (commit `e105cdd5`), con los avisos tratados como errores. Dos ejecuciones dan los mismos bytes. Los pasos para repetirlo están en `docs/runbooks/datos-del-circuito.md`. En la llave, los cuatro datos públicos ocupan las posiciones 1 a 4 en el orden del circuito y todos aparecen en las restricciones. La seguridad configurada es de 128 bits.
- **Excepciones en `deny.toml`.** Los paquetes de ProveKit y arkworks figuran como envoltorios de las bibliotecas criptográficas que usan. Tres avisos de paquetes sin mantenimiento, sin fallo conocido: `derivative` y `paste` solo generan código al compilar, y `atomic-polyfill` no se compila en nuestros destinos.
- **Consecuencias.**
  - **No se leyó el código de esos 300 paquetes.** El control automático no encuentra vulnerabilidades conocidas ni licencias incompatibles. Sigue en pie la condición de ADR-030: se audita o se cambia antes de G2.
  - **La copia es más nuestra que antes:** nadie más publica `semaphore-rs` con ProveKit 1.2.1. Cuando World la publique, se vuelve a la suya. Si cambian los datos del circuito, cambian qué pruebas se aceptan: en la alfa exigiría una versión nueva de todos los nodos.
  - La biblioteca no borra de memoria sus copias del secreto de identidad al crear una prueba.
  - El circuito acepta el mensaje o su opuesto en el campo. No afecta: el mensaje sale de un hash y su opuesto no corresponde a ninguna entrada.
  - En Chromium, crear una prueba tarda 0,25 a 0,4 s y comprobarla 0,1 s; con la CPU frenada 4 veces, 1,2 s y 0,3 s. El módulo ocupa 1,9 MB comprimido y la prueba, unos 200 KB.
- **Invariantes y amenazas.** I-3 e I-8. `04`, filas del registro y del alta.

## ADR-042. La entrada de la app a la lista está en el nodo y solo escucha en su equipo

- **Fecha y estado.** 2026-12-26. El responsable aprobó ese día el plan, con una entrada por internet para las altas, y después la dependencia `axum`. Los demás detalles son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T29.
- **Contexto.** La app tiene que bajar un corte para hacer su prueba y entregar el alta. Quien reciba esa petición no debe poder unirla con la persona (I-4, I-5), y ADR-032 decide que viaje por Tor.
- **Decisión.**
  1. **La atiende `social-node`, no la pasarela.** La pasarela ve la publicación de cada cuenta y su dirección; si recibiera también el alta, podría unirlas.
  2. **Solo escucha en el mismo equipo.** El programa no arranca con otra dirección. Desde fuera se llega por el servicio de Tor del nodo (F1-T34), así que no hay forma de abrirla por error a la red sin cifrar ni de ver direcciones de personas. Hasta F1-T34, nadie de fuera puede darse de alta.
  3. **Dos operaciones** (`06` §11.10): bajar un corte entero y entregar una entrada. Son las mismas comprobaciones que entre nodos: no hay un camino más corto.
  4. **Topes para todos por igual,** porque por Tor no se distingue a quien abusa: número de conexiones, duración de cada una y entradas a la vez. La prueba se comprueba antes de poner el candado de la lista, para que las falsas retrasen lo menos posible a las buenas.
- **Dependencia nueva en `services/registry`:** `axum` 0.8, la misma que usa la pasarela, sin JSON ni trazas.
- **Descartado.**
  - Añadir las rutas a la pasarela: por el punto 1, y porque los servicios no se importan entre sí.
  - Escribir HTTP a mano: es más fácil equivocarse al leer lo que llega de fuera.
  - Dejar elegir cualquier dirección y advertirlo en el manual.
- **Consecuencias.**
  - Quien quiera puede ocupar las 256 conexiones y retrasar las altas. Los límites del servicio de Tor van en F1-T34.
  - El nodo reparte cada entrada en cuanto la confirma. Publicar por grupos y sin hora exacta (ADR-032, punto 4) también es de F1-T34.
  - La descripción de estas dos rutas no está en OpenAPI: el cuerpo son entradas de la lista, que ya tienen sus esquemas en `spec/schemas/list/`.
- **Invariantes y amenazas.** I-4, I-5 e I-9. `04`, filas del registro y del alta.

## ADR-043. La app hace el alta en un módulo aparte y desconfía del nodo

- **Fecha y estado.** 2026-12-26. El responsable aprobó el 2026-12-26 el plan: la app crea y renueva la cuenta con las 24 palabras o la huella, y descarga unos 2 MB solo cuando hace falta. Los demás detalles son propuestas y se aceptan al fusionar este PR. Tarea relacionada: F1-T29.
- **Contexto.** La prueba anónima se hace en el dispositivo con un secreto que no puede salir de él (I-3). El sistema de pruebas multiplica por seis lo que hay que descargar, y el nodo que atiende a la app puede ser de cualquiera.
- **Decisión.**
  1. **El secreto de identidad sale del secreto de la cuenta:** `HKDF-SHA256(secreto, sin sal, "social/v1/semaphore-identity")`. Las 24 palabras bastan para recuperarlo. Cambiar la etiqueta dejaría a todos fuera de la lista: la fija `membership.json`.
  2. **Un segundo módulo WASM, con el núcleo entero y el sistema de pruebas,** que se descarga solo para el alta y la renovación. El secreto se abre dentro de él. Si el módulo llevara solo las pruebas, el secreto tendría que pasar por JavaScript de uno a otro.
  3. **La app exige la firma de los testigos en el corte antes de hacer la prueba.** Un nodo malicioso podría inventar uno con la persona y 19 compromisos falsos, y sabría de quién es la cuenta. También exige los 20 compromisos, comprueba su propia prueba, y comprueba que la respuesta es su misma entrada, confirmada.
  4. **La app solo usa cortes recientes:** de menos de 24 horas y no anteriores al último que vio de ese grupo. Lo comprueba en los tres antes de mirar en cuál está la persona. Si no, el nodo podría elegir un corte viejo a su conveniencia para saber más de quien pregunta.
  5. **El testigo repite el corte cada 12 horas aunque nadie se inscriba.** Cambia el punto 10 de ADR-030, que solo lo hacía si había cambios: en días tranquilos, la app no tendría uno reciente y no podría renovar.
  6. **Las llaves de los testigos van en la app,** como un dato que se le pasa al arrancar. Preguntárselas al nodo no protegería de él.
  7. **Se baja cada corte entero, el de los tres niveles,** y se usa el más alto en el que esté la persona. Pedir uno solo diría su nivel.
  8. **Dos pasos.** Primero se descarga todo y después, al pulsar un botón, se pide la huella: algunos navegadores solo la muestran tras un clic. Ese mismo toque renueva el permiso del dispositivo.
  9. **La entrada se guarda antes de enviarla.** Si se corta la conexión, se repite la misma, sin otra huella y sin riesgo de dos altas. Si la lista la rechaza, se borra.
  10. **Empieza a valer en la siguiente hora fija que esté a más de 10 minutos,** para que dé tiempo a que llegue. Se pasa al código del ciclo siguiente solo en los 30 días finales y si la cuenta ya tenía el del actual, como piden los testigos (`06` §11.4).
- **Descartado.**
  - Un solo módulo con todo: 2 MB más para quien solo entra a leer.
  - Hacer la prueba en un hilo aparte del navegador: la huella solo se puede pedir desde la página, así que el secreto tendría que viajar entre los dos.
  - Que el nodo diga si la persona está en la lista: tendría que preguntarle por ella.
- **Consecuencias.**
  - **La página no responde mientras hace la prueba,** de medio segundo a unos 3 segundos. La pantalla debe avisarlo antes (F1-T19).
  - **Nombrar otro conjunto de testigos exige una versión nueva de la app:** solo conoce el primero. Hay que resolverlo antes de nombrar un segundo testigo.
  - **Todavía no espera a que haya 5 inscripciones nuevas ni un tiempo al azar** (`05` §8, paso 3). Lo primero lo añade ADR-047; lo segundo va con Tor en F1-T34. Sin eso, un alta inmediata tras inscribirse se podría adivinar: nadie de fuera puede darse de alta hasta entonces.
  - La app aún no llega a un nodo desde fuera: la entrada solo escucha en su equipo (ADR-042).
  - En un navegador nuevo, la app no sabe en qué ciclo está la cuenta y usa el actual. Como mucho, renueva una vez más.
  - La edad del corte se mide con el reloj del equipo. Si va muy adelantado, la app rechaza cortes buenos: la pantalla debe decirlo (F1-T19).
  - **Riesgo que queda:** dentro de esas 24 horas, el nodo aún puede elegir entre pocos cortes. Quien se acaba de inscribir es quien menos protegido está; lo reduce la espera a 5 inscripciones de F1-T30. Un navegador nuevo no recuerda el último corte visto.
  - Si el único testigo se para más de 12 horas, la app no puede renovar hasta que vuelva. Tampoco podría sin este cambio: hace falta su firma.
  - Los cortes repetidos ocupan: dos al día por grupo, unos 65 bytes por persona en cada uno. En la alfa es poco; hay que revisarlo cuando la lista crezca.
- **Invariantes y amenazas.** I-3, I-8 e I-9. `04`, filas del registro y del alta.

## ADR-044. Se retira `account.attest`: el nivel sale solo de la lista

- **Fecha y estado.** 2026-12-26. El responsable aprobó el 2026-12-26 el plan de F1-T29, cuya última parte es retirar el sistema viejo de niveles. Los detalles son propuestas y se aceptan al fusionar este PR. Completa ADR-028 y el punto 4 de ADR-038.
- **Contexto.** `account.attest` era un evento con el que el registro daba nivel a una cuenta: quien tuviera esa llave podía fabricar personas. Se conservó mientras la lista no podía admitir cuentas. Ya puede (ADR-042, ADR-043).
- **Decisión.**
  1. **Deja de ser un tipo del protocolo.** Pasa a ser un tipo desconocido, sin efecto: ningún evento da nivel.
  2. **La pasarela solo pregunta a la lista.** Sin conexión con ella no rechaza a nadie para siempre: pide reintentar (`E_LEVEL_UNAVAILABLE`).
  3. **La lista contesta lo mismo a una llave que no conoce y a una sin nivel.** La diferencia solo servía para la transición.
  4. **`E_ATTESTATION_MISSING` conserva su nombre:** los códigos son estables (ADR-020).
  5. **La tabla `attestations` se queda vacía y sin uso.** Borrarla ahora rompería la versión anterior de la pasarela, y las migraciones deben ser compatibles hacia atrás. Se borra en F1-T27, junto con las columnas de `accounts` que guardaban el nivel.
- **Consecuencias.**
  - Una pasarela sin nodo no acepta publicaciones, tampoco en desarrollo.
  - El registro solo conserva `account.presence` y la rotación de recuperación, que siguen abiertas con D-21.
- **Invariantes y amenazas.** I-5 e I-9. Desaparece la amenaza de que alguien robe la llave del registro para inventar niveles.

## ADR-045. Códigos de invitación, paquete cifrado y llave de arranque

- **Fecha y estado.** 2026-12-27. El responsable aprobó ese día el plan de F1-T30, con el nombre de quien invita dentro del paquete solo si esa persona quiere. Los puntos 1, 2, 4 y 5 son propuestas y se aceptan al fusionar. Tarea relacionada: F1-T30. Completa ADR-029 y el punto 5 de ADR-030.
- **Contexto.** ADR-030 decía que el invitado recibe una llave de un solo uso y que la prueba espera cifrada en un nodo, sin fijar el formato. Al escribirlo apareció una contradicción: una invitación dura 7 días (ADR-029), pero `06` §11.4 pedía que el corte de su prueba fuera el último o tuviera menos de 24 horas. Como hay cortes nuevos cada 12 horas (ADR-043), habría dejado de servir más o menos al día siguiente.
- **Decisión.**
  1. **Un código corto del que sale todo** (`06` §11.11). Son 128 bits, en 32 caracteres que se pueden dictar, con comprobación para notar un error al copiar. El nombre del paquete, la clave que lo abre y la llave que firma se derivan por separado.
  2. **Todos los paquetes miden lo mismo,** también los de la llave de arranque, que no llevan prueba.
  3. **El nombre de quien invita va sin firmar.** Con una firma, el invitado podría demostrar a otros quién lo invitó. A cambio, un invitador puede poner la cuenta de otra persona: la app lo presenta como lo que dice quien invita, y solo pregunta si se quiere seguir.
  4. **El corte de una invitación se mide contra su vencimiento,** no contra la hora en que se usa: como mucho 8 días antes, los 7 de la invitación y las 24 horas de un corte. No depende del reloj, y pone un límite que antes solo ponía la app.
  5. **La llave de arranque es del responsable** y se maneja como la de emergencia: la crea con `starter-key`, sin contraseña, y su parte pública va en el software. Se escribe con otra letra y otra comprobación, para que no se use una por otra.
- **Descartado.** Meter la firma de la llave de arranque en el propio código: mediría unos 190 caracteres y habría dos clases de código. Alargar a 7 días la edad de todos los cortes: una cuenta podría usar uno viejo sin necesidad.
- **Consecuencias.**
  - **Quien robe la llave de arranque invita sin límite.** Se ve en la lista, porque esas inscripciones tienen clase propia, y cada una cuesta poco. Se corta con una versión nueva del software que lleve otra llave. Conviene guardarla fuera del equipo y usarla poco.
  - Quien tenga el código puede usarlo antes que el invitado: se envía por un canal de confianza.
  - Quien dejó de poder invitar puede tener invitaciones en circulación hasta 8 días.
  - Repetir una casilla da dos invitaciones con el mismo código en la lista, y solo vale la primera que se use. La app recuerda cuáles usó; al volver con la frase en otro navegador no lo sabe.
- **Invariantes y amenazas.** I-3: el código y las llaves no salen en pantalla, registros ni errores de las herramientas. I-5: el nodo no puede abrir el paquete ni unir su nombre con la inscripción; sí puede sospechar por la hora, y por eso ambas cosas van por Tor (F1-T34). `04` recoge el robo de la llave de arranque.

## ADR-046. El buzón de las invitaciones, y no dar niveles con la lista atrasada

- **Fecha y estado.** 2026-12-27. El responsable aprobó ese día que el nodo guarde el paquete cifrado hasta 7 días, en una tabla nueva. Los detalles son propuestas y se aceptan al fusionar. Tarea relacionada: F1-T30. Completa ADR-045, ADR-042 y ADR-039.
- **Contexto.** El invitado y quien invita no están conectados a la vez, así que el paquete tiene que esperar en un sitio. El nodo no sabe quién lo deja, y no debe saberlo. Aparte, la revisión del PR 49 vio que un nodo que se está poniendo al día contestaba niveles con una lista a la que podía faltarle algo.
- **Decisión.**
  1. **Dos rutas en la entrada de la app** (`06` §11.12): dejar y recoger. Van fuera de la lista y de su candado, y funcionan aunque el portero esté cerrado.
  2. **El primero que llega se queda con el nombre,** y recoger no borra. Si se corta la conexión, los dos lados pueden repetir. El nodo tampoco apunta que se recogió.
  3. **Vence a los 7 días y 6 horas, redondeado a la hora fija siguiente.** Las 6 horas son por si el reloj de quien invita va adelantado. Guardar la hora exacta diría cuándo se invitó.
  4. **Tope de 2 048 paquetes.** Al llenarse se rechazan los nuevos, sin borrar los que esperan. Los que carga el responsable desde la carpeta de `starter-key` no cuentan: siempre puede invitar.
  5. **Con la lista atrasada, el servicio de niveles contesta «no se pudo saber»** (`06` §11.9), salvo en el testigo único. Es la misma condición con la que un nodo recibe altas o firma (ADR-030, punto 8).
- **Descartado.** Copiar los paquetes a todos los nodos: cada uno vería a qué hora se deja y se recoge cada invitación, y ocuparía disco en todos. Pedir una prueba anónima para dejar un paquete: evitaría que cualquiera llene el buzón, pero añade otra clase de prueba al protocolo. Se puede sumar después sin cambiar el paquete.
- **Consecuencias.**
  - **Cualquiera que llegue a la entrada puede llenar el buzón** y dejar a los miembros sin poder invitar unos 7 días. No pierde nadie las invitaciones que ya esperan. Hoy la entrada solo escucha en el propio equipo; hay que volver a mirarlo en F1-T34, antes de abrirla por Tor.
  - Si el nodo que guarda una invitación se apaga, el invitado tiene que esperar a que vuelva. Con varios nodos, la app tendrá que decir al invitado en cuál está.
  - Un nodo que lleva un día sin comparar su lista deja de admitir los eventos que necesitan un nivel, en lugar de decidir con datos viejos.
- **Invariantes y amenazas.** I-4: no se ve ni se guarda ninguna dirección. I-5: la tabla no se relaciona con ninguna otra. `04` recoge el buzón lleno.

## ADR-047. La app invita, inscribe y espera compañía antes del alta

- **Fecha y estado.** 2026-12-27. El responsable aprobó ese día que la app invite y reciba, y que espere a que se inscriban otras personas antes de crear la cuenta, como mucho un día. Los detalles son propuestas y se aceptan al fusionar. Tarea relacionada: F1-T30. Completa ADR-043, ADR-045 y ADR-046.
- **Contexto.** Si alguien se inscribe y enseguida aparece una cuenta nueva, se adivina de quién es, aunque la prueba sea anónima. `05` §8 pide esperar a 5 inscripciones nuevas, contando la propia, y no decía cómo saberlo desde un navegador que no se fía del nodo.
- **Decisión.**
  1. **La app guarda el corte de nivel 2 que había al inscribirse** y cuenta los compromisos del último que no están en aquel. Ambos llevan la firma de los testigos. Solo cuenta un corte de la hora fija en que ya entra la persona, así que ella está entre los cinco. Si el nodo dice que no había corte, o da uno de más de 12 horas antes de la última hora fija, la app no puede saber quién es nuevo y espera hasta el final.
  2. **El límite es la última hora de envío con la que la cuenta aún sirve a las 24 horas.** Según a qué hora se inscriba la persona, llega entre 12 y 18 horas después. A partir de ahí no espera a nadie más.
  3. **La espera la decide el núcleo,** no la interfaz, y sus casos están en `membership.json`.
  4. **La inscripción se guarda antes de enviarla,** como el alta (ADR-043, punto 9): si se corta la conexión se repite la misma. La app comprueba que la respuesta es esa entrada, confirmada.
  5. **La llave pública de arranque va en la app,** como las de los testigos.
  6. **La casilla se elige al azar entre las libres.** Su número se publica al usarla: en orden, diría cuántas invitaciones lleva esa persona. También hace poco probable repetir una gastada en otro navegador.
  7. **El navegador recuerda sus invitaciones y sus códigos hasta que vencen,** para poder enseñarlos otra vez. Si el nodo rechaza un paquete, se devuelve la casilla.
  8. **Antes de invitar, la app comprueba el corte de quienes invitan** igual que los del alta: reciente y no anterior al último visto.
- **Descartado.** Guardar el compromiso propio para buscarlo en los cortes: uniría para siempre, en el navegador, la inscripción y la cuenta. Hacer sola el alta al terminar la espera: habría que tener abierto el secreto de la cuenta.
- **Consecuencias.**
  - **La persona tiene que volver a la app** para terminar, y poner otra vez la huella. La pantalla debe decir cuándo (F1-T19).
  - **Con poca gente la espera protege poco:** pasado el límite, la cuenta se crea aunque nadie más haya llegado. Conviene repartir las primeras invitaciones a varias personas a la vez.
  - Quien controle varias inscripciones nuevas puede hacer que la espera termine antes. El nodo que atiende a la app aún puede elegir entre los cortes de esas 12 horas: la app no ve los que no le enseña.
  - En otro navegador, la app no sabe que la persona se acaba de inscribir y no espera.
  - Los códigos sin usar están en el navegador sin cifrar. Quien pueda leer ese almacenamiento puede gastarlos, pero no llega a la cuenta.
- **Invariantes y amenazas.** I-3: los secretos no salen del módulo WASM; el código de invitación está hecho para darse a otra persona. I-5: el nodo no aprende quién invita ni qué cuenta sale de cada inscripción. I-9: no se usa nada del nodo sin la firma de los testigos, salvo el paquete, que solo abre su código.

## ADR-048. El catálogo de zonas: base mundial de Overture, licencia ODbL y huella en vez de firma

- **Fecha y estado.** 2026-12-28. El responsable decidió ese día usar un mapa mundial automático como base, con barrios oficiales en Bogotá; empezar sin esperar al abogado, con la consulta como requisito de la alfa; y llevar la huella del catálogo en la app en vez de una llave de firma. Los demás puntos son propuestas y se aceptan al fusionar. Tarea relacionada: F1-T06. Cambia `07` §2 y §4.
- **Contexto.** `07` pedía datos oficiales ciudad por ciudad, buscados a mano, y eso no crece a otras ciudades ni países. También pedía paquetes firmados, y no hay ninguna llave para firmarlos.
- **Decisión.**
  1. **Base mundial.** Las divisiones de Overture Maps, en una versión fijada por ciudad. `pnpm zones:fetch` lee solo el trozo de cada ciudad.
  2. **Una regla por país** dice qué tipo de Overture es ciudad, localidad o barrio. Una ciudad es un archivo con su recuadro y su número de localidades; si salen más o menos, la construcción falla.
  3. **Dato oficial encima, donde haga falta.** En Bogotá, el sector catastral, porque Overture casi no tiene sus barrios. El archivo se descarga a mano, porque el portal rechaza la conexión desde la nube, y la construcción comprueba su SHA-256.
  4. **Sin barrio no hay hueco.** La celda H3 de resolución 7 hace de barrio y cuelga de su localidad.
  5. **Escalera completa.** El catálogo lleva todos los países de ISO 3166-1, Kosovo y los siete continentes, con nombres en español e inglés de Unicode CLDR.
  6. **Huella en vez de firma.** `manifest.json` lleva el SHA-256 de cada archivo, y `social-zones` lleva compilado el SHA-256 del índice. El cliente y la pasarela rechazan cualquier otro.
  7. **Licencia.** `data/zones/` se publica con ODbL 1.0, y el índice lleva la atribución de cada fuente. El código no cambia de licencia.
  8. **La pasarela carga la lista de zonas** con `pnpm db:zones`. Repetirlo no cambia nada, un catálogo más viejo se rechaza y las zonas retiradas se conservan.
- **Descartado.** Solo datos oficiales: trabajo manual en cada ciudad. Firmar los paquetes: otra llave que guardar, y quien la robara podría repartir mapas falsos. Descargar en Rust: el TLS traería `ring` o `aws-lc-rs`, prohibidos en `deny.toml`; se hace en Node con `hyparquet`.
- **Consecuencias.**
  - Cambiar el catálogo pide una versión nueva de los programas. En la web ocurre al recargar.
  - Los `id` de los barrios de Bogotá salen del código catastral. Cambiar de fuente los cambiaría, así que queda fijada antes de abrir la alfa.
  - Los barrios dependen de la ciudad: casi completos en Madrid o Buenos Aires, muy pocos en Medellín o Lima. Donde faltan queda la localidad.
  - Queda sin confirmar por un abogado la mezcla de ODbL con CC BY 4.0.
- **Invariantes y amenazas.** I-2: resolver la zona sigue siendo local; el paquete que se descarga solo revela una región. I-6: los paquetes los sirve Social, no Overture. I-8: el SHA-256 sale de `social-crypto`.

## ADR-049. El diseño de la app: mapa y globos, con cinco colores para escoger

- **Fecha y estado.** 2026-12-29. El responsable eligió ese día el estilo entre varios dibujos: una lista limpia con el mapa de hexágonos arriba, y las conversaciones en globos. También decidió que cada persona escoja su color entre cuatro, más uno en escala de grises. Los demás puntos son propuestas y se aceptan al fusionar. Tarea relacionada: F1-T16.
- **Contexto.** La web y el escritorio comparten las pantallas (`11` §2), y los clientes no cargan nada de terceros (I-6).
- **Decisión.**
  1. **Cinco colores:** Maíz, Cerros, Cielo, Mora y Grafito, cada uno de día y de noche. Maíz es el de fábrica. Están en `packages/ui/src/palettes.css`, con los mismos doce tonos cada uno, y una prueba calcula el contraste del texto (AA).
  2. **El color y el modo se guardan en el dispositivo** y no se publican. Sin escoger modo, manda el del equipo.
  3. **El color del globo dice si se habla desde la zona o desde lejos** (`07` §5), y siempre lo dicen también unas palabras.
  4. **El mapa de la cabecera es un adorno.** El dibujo es siempre el mismo y no depende de la ubicación.
  5. **La letra es Familjen Grotesk** (licencia OFL 1.1), servida por la propia app.
  6. **Los componentes no llevan texto fijo.** Lo piden a `packages/i18n`, y una regla de ESLint rechaza lo demás. El tipo de los textos en inglés obliga a tener las mismas claves que en español.
  7. **React y Tailwind CSS 4**, como dice `03`. Los controles son los del navegador (`button`, `input`, `a`), sin biblioteca de componentes.
- **Descartado.** Un solo color para todos. Globos también en la lista del inicio: caben menos publicaciones.
- **Consecuencias.**
  - Los colores usan `light-dark()` de CSS, que pide navegadores de 2024 en adelante.
  - `LevelBadge` muestra el nivel, pero si se enseña al público sigue abierto (`15` D-14).
  - Al publicar la app hay que incluir el aviso de la licencia de la letra.
- **Invariantes y amenazas.** I-2: ni la cabecera ni los componentes reciben coordenadas. I-5: la insignia solo recibe el nivel. I-6: una prueba en Chromium falla si la página pide algo a otro servidor.

## ADR-050. La bienvenida: la zona se busca en el dispositivo y la web sigue cerrada hasta tener Tor

- **Fecha y estado.** 2026-12-29. Propuesta; se acepta al fusionar. Tarea relacionada: F1-T19.
- **Contexto.** La bienvenida une lo que ya había: invitación (ADR-045 a 047), llaves (ADR-040), alta (ADR-043) y zonas (ADR-048). La comparten la web y el escritorio. El `07` §4 decía que elegir la zona a mano usa `GET /v1/zones/search`.
- **Decisión.**
  1. **Las pantallas están en `packages/app/src/welcome/`.** `apps/web` solo arranca, dice con qué red habla y sirve archivos.
  2. **La zona se busca por nombre en el dispositivo.** La app baja la lista entera, la comprueba con la huella del catálogo y busca ahí. Preguntar por un nombre diría al servidor qué zona le interesa a cada persona.
  3. **La web sirve ella misma los archivos del catálogo,** copiados de `data/zones` al compilar.
  4. **La pantalla sale de lo guardado.** Desde que la cuenta está protegida, se puede cerrar la página y seguir después. Antes no hay nada guardado, y se empieza de nuevo.
  5. **Las 24 palabras se comprueban** pidiendo cuatro al azar. No pasan por el estado de React ni se guardan: se escriben en la página y se borran al salir de la pantalla (I-3).
  6. **La zona elegida se guarda en el dispositivo.** No se publica hasta que la persona publica algo.
  7. **La web está cerrada fuera de `localhost`.** Inscribirse sin Tor diría desde dónde (ADR-032), y Tor en la web es F1-T34. Mientras tanto, solo en desarrollo, la web da paso a la entrada del nodo del mismo equipo y no escucha en la red.
  8. **Las llaves públicas de la red se fijan al compilar,** con variables `NEXT_PUBLIC_…`. Pedirlas a un servidor no protegería de él.
  9. **El color guardado lo pone `theme.js` antes de pintar.** Es un archivo y no un script en línea, por la CSP de `10`.
  10. **Next.js 16 sin telemetría, sin optimizador de imágenes** (no se instala `sharp`) y sin escribir instrucciones para agentes.
- **Descartado.** `GET /v1/zones/search` desde la app. Una ruta de la web que haga de intermediaria con el nodo en producción: vería la dirección de quien se inscribe (I-4).
- **Consecuencias.**
  - La lista de zonas pesa unos cientos de KB, que se bajan una vez al elegir.
  - La web incluye en `licenses.txt` la licencia de la letra (ADR-049) y la del mapa.
  - Preguntar si se quiere seguir a quien invitó queda para F1-T21, cuando se pueda seguir. Publicar la autorización del navegador en la pasarela queda para F1-T20, con la primera publicación.
  - Las cabeceras de la web segura son F1-T22.
  - Las palabras pasan por textos de JavaScript, que no se pueden borrar de la memoria: duran hasta que el navegador la recicla.
- **Invariantes y amenazas.** I-2, I-3 e I-6: la prueba en Chromium falla si sale una coordenada, una palabra o una petición a otro servidor. I-4: puntos 2 y 7.

## ADR-051. El feed por zona y las zonas que se abren por escalones

- **Fecha y estado.** 2026-12-30. El responsable decidió el punto 1 y aprobó el plan con su migración el 2026-12-29. Los demás puntos se aceptaron al fusionar (PR 58). Tarea relacionada: F1-T08.
- **Contexto.** Con la regla R5 de `07`, una zona solo valía si ella misma tenía 30 personas activas. Pero una zona solo suma personas cuando alguien publica en ella, y la app no dejaba publicar en una zona sin 30. Ningún barrio, localidad ni ciudad se habría abierto nunca: todo habría ido a la global.
- **Decisión.**
  1. **Las zonas se abren por escalones.** Global, continente, país y ciudad están siempre abiertos. Una localidad se abre con 30 personas activas en su ciudad, y un barrio con 30 en su localidad. Se vuelven a cerrar si la cifra baja.
  2. **Quién cuenta:** las cuentas de nivel 2 o más que publicaron o respondieron en los últimos 30 días desde la zona o desde alguna de dentro. No cuentan las publicaciones en modo `remote`: quien habla de un barrio desde lejos no esconde a quien vive en él.
  3. **El nivel se guarda con cada publicación** (`posts.level`), tal como lo dio la lista al recibirla. Es solo el nivel (I-5).
  4. **Se cuenta una vez al día** y se publica por intervalos. Contar al momento dejaría ver cuándo llega cada persona. La cifra exacta queda en la base (`zone_stats`): la ve quien opera la pasarela, que de todos modos tiene las publicaciones.
  5. **La app pide todas las zonas abiertas de una vez,** en `GET /v1/zones/open`.
  6. **Una publicación en una zona que no está en el catálogo se rechaza** (`E_ZONE_UNKNOWN`). Guardada, no saldría en ningún feed.
  7. **El feed entrega cada evento como texto,** con sus bytes exactos. Dentro del JSON, el cliente tendría que volver a serializarlo para comprobar la firma, y eso es lógica de protocolo fuera del núcleo.
  8. **No se construye `GET /v1/zones/search`.** La app busca en el dispositivo (ADR-050), y preguntar por un nombre diría qué zona interesa.
- **Descartado.** Todo abierto desde el inicio: la primera persona de cada barrio quedaría señalada. Solo ciudad: se pierde lo local. Que la pasarela rechace lo publicado en una zona cerrada: la lista cambia cada día y rechazaría a quien la bajó ayer.
- **Consecuencias.**
  - En una localidad o un barrio recién abiertos puede haber una sola persona de Social. Lo compensa en parte que la app use la localidad si nadie elige el barrio (`07` R4).
  - 30 cuentas de nivel 2 coordinadas pueden abrir una zona antes de tiempo, y una pasarela tramposa puede decir que está abierta. El daño es el mismo que el del punto anterior.
  - País, continente y global van por orden de fecha hasta F1-T11.
  - Medido con 10 millones de publicaciones inventadas, de un año y medio millón de cuentas (25 GB): una página de 50 por HTTP, con 8 lectores a la vez, tarda 12 ms en el p95 y 73 ms como mucho; contar la gente activa de todas las zonas, 6,6 s. Fue en un contenedor de 4 núcleos con PostgreSQL 16 en el mismo equipo. El objetivo de `14` §5 es 150 ms.
  - Nadie puede publicar todavía por esta vía: falta guardar las autorizaciones de dispositivo (F1-T05).
- **Invariantes y amenazas.** I-2: solo viajan identificadores de zona. I-4: la consulta no lleva cuenta y no se registra. I-5: punto 3. I-9: el cliente comprueba la firma de cada evento del feed.

## ADR-052. Permisos de dispositivo que no dependen del orden de llegada

- **Fecha y estado.** 2026-12-30. Aceptada al fusionar (PR 59). Tarea relacionada: F1-T05.
- **Contexto.** ADR-021 dice qué delegación cuenta en cada instante, pero no a qué delegaciones alcanza una revocación, ni qué pasa si dos `device.grant` del mismo dispositivo llevan el mismo segundo. Tampoco qué hace un almacén cuando la revocación llega antes que el permiso. Si cada participante lo resolviera a su manera, el mismo evento valdría en unos y en otros no.
- **Decisión.**
  1. **Una revocación alcanza a todos los permisos de ese dispositivo fechados hasta ese segundo, incluido.** Si coinciden permiso y revocación, gana la revocación. Un permiso posterior autoriza de nuevo el dispositivo.
  2. **De dos permisos del mismo segundo vale solo lo común:** los tipos que dan los dos y la caducidad más temprana.
  3. **El orden de llegada no cambia el resultado.** Un permiso que llega después de una revocación que lo alcanza nace revocado.
  4. **En la pasarela, el evento y su efecto se guardan juntos o no se guardan,** y los cambios de una misma cuenta van uno detrás de otro.
- **Descartado.** Que gane el último en llegar: depende de la red. Que gane el identificador menor: obliga a guardar un dato más para un caso que la app no produce. Rechazar el segundo permiso: también depende del orden.
- **Consecuencias.**
  - No cambia el formato de ningún evento ni la validación del núcleo, que recibe el historial ya resuelto. Cuando los nodos guarden delegaciones (F3), aplican estas mismas reglas.
  - La revocación no alcanza lo firmado con fecha anterior. En la pasarela, el reloj de la ingesta deja un margen de 10 minutos: durante ese tiempo, quien tenga el dispositivo aún puede publicar con fecha anterior. La solución completa es D-18, antes de F3.
  - Dar o quitar un permiso exige que la cuenta tenga nivel (`06` §3, paso 6), igual que publicar. El límite de cuántos permisos acepta cada cuenta llega con F1-T14.
- **Invariantes y amenazas.** I-5: solo cuentas y llaves públicas. I-9: el permiso pasa la validación completa antes de guardarse, y solo lo firma la raíz.

## ADR-053. Las imágenes pasan por la pasarela y se revisan antes de guardarlas

- **Fecha y estado.** 2026-12-30. El responsable aprobó ese día el plan, con su migración, la biblioteca `image` y guardar las imágenes en una carpeta. El resto se aceptó al fusionar (PR 60). Precisa ADR-008. Tarea relacionada: F1-T12.
- **Contexto.** `06` §7 preveía una URL prefirmada: el cliente subía la imagen al almacenamiento y la pasarela la revisaba después. Una foto con ubicación, enviada por otro cliente, llegaba a quedar en el disco. Además, hablar con un almacenamiento S3 exige firmas HMAC y TLS nuevos en la pasarela. El responsable pidió que nadie vea un error porque su foto lleve metadatos.
- **Decisión.**
  1. **La app limpia la foto en el dispositivo, sin avisar.** Quitar los metadatos no cambia la imagen. Solo se vuelve a comprimir si hay que girarla, reducirla, convertirla o ajustar el color.
  2. **La pasarela no limpia: comprueba y rechaza.** Si limpiara ella, la ubicación ya habría salido del dispositivo (I-2, I-7).
  3. **Una imagen está limpia si limpiarla no cambia ni un byte.** `social-media` recorre el archivo y solo deja pasar las partes de una lista. Lo desconocido no pasa. El mismo código corre en la app y en la pasarela.
  4. **La imagen se sube por la pasarela,** que la revisa entera antes de escribirla en el disco.
  5. **El permiso de subida es un `auth.request`** con el BLAKE3 del archivo en `nonce`. No cambia el protocolo, y un permiso visto por otro no sirve para otra imagen.
  6. **La imagen se abre en un proceso aparte,** sin variables de entorno, con límite de tiempo y de memoria. Una imagen dañada a propósito no tumba la pasarela.
  7. **Las imágenes se guardan en una carpeta,** con el `cid` como nombre. Pasar a un almacenamiento de objetos no cambia la API ni las publicaciones.
  8. **No se guarda quién subió cada imagen,** y la respuesta no dice si ya estaba. Solo se sirve la que usa una publicación, y las sueltas se borran al día.
- **Descartado.** Fiarse de que el navegador recodifique: Safari escribe EXIF al exportar. Que la pasarela recodifique: gasta más y pierde calidad, y el `cid` que firmó la persona dejaría de valer. Lista de metadatos prohibidos: se escapa el que no se conozca.
- **Consecuencias.**
  - `image` 0.25.10, solo con JPEG, PNG y WebP, trae 10 paquetes más. Se leyó su código antes de incluirla: no usan red, procesos ni variables de entorno, y no ejecutan nada al compilar. `unsafe` aparece sobre todo en instrucciones vectoriales; es otra razón para el punto 6.
  - El proceso aparte corre con el mismo usuario que la pasarela: contiene fallos y consumo, no es una jaula. El límite de memoria es el de la biblioteca, no uno del sistema. Aislarlo más es de F1-T27.
  - La pasarela atiende 32 subidas a la vez; a las demás les pide reintentar (`E_MEDIA_BUSY`) sin leer el archivo.
  - Se garantiza que no hay metadatos, así que nadie publica su ubicación sin querer. No se garantiza que otro cliente no esconda datos a propósito dentro de la imagen.
  - Las copias de seguridad de la carpeta son cosa nuestra (F1-T27). Con más de una pasarela hará falta almacenamiento compartido.
  - Un navegador que altera a propósito lo que se lee del lienzo no puede girar, reducir ni convertir fotos. En ese caso la app lo dice; las que solo hay que limpiar funcionan igual.
  - Las animaciones no se admiten: un GIF queda como imagen fija.
  - Faltan el límite de 40 al día (F1-T14), el bloqueo por hash (F1-T15), borrar la imagen con su publicación (F1-T09) y contar las de los perfiles (F1-T10).
  - La migración no se aplica si ya hay publicaciones, porque no sabría qué imágenes usan. Todavía no hay ninguna.
- **Invariantes y amenazas.** I-2 e I-7: puntos 1 a 4; una prueba en Chromium falla si la ubicación sale. I-4: la subida no registra la cuenta ni la dirección. I-9: la app comprueba que lo que baja corresponde a su `cid`.

## ADR-054. Cómo se lee y se publica en la app

- **Fecha y estado.** 2026-12-30. Aceptada al fusionar (PR 61). Aplica ADR-049, 050 y 051. Tarea relacionada: F1-T20.
- **Contexto.** `07` §3 dice qué zonas se pueden publicar y con qué precisión, pero no qué ve la persona. La API del feed aún no da nombres ni niveles (F1-T10).
- **Decisión.**
  1. **El feed se abre en la primera zona abierta** desde la fija hacia arriba. En una zona cerrada no habría nada que leer. El selector solo enseña las escalas que tiene esa zona, y se puede leer cualquier otra buscándola por su nombre.
  2. **Se publica en la localidad, o en la primera zona abierta por encima.** El barrio se elige en cada publicación. Si se sube por falta de gente, la pantalla dice por qué.
  3. **El modo sale de cómo se eligió la zona.** `home`: la fija, las que la contienen y, si la fija es una ciudad o algo menor, las de dentro. `live`: «Usar donde estoy ahora». `remote`: cualquier otra; se avisa antes de publicar.
  4. **La ubicación en vivo pide un margen de error de 1 km como mucho.** Con uno mayor, la zona podría ser otra y se pide elegirla por su nombre. Lo comprueba el núcleo; el margen tampoco llega a JavaScript.
  5. **Una respuesta perdida no duplica la publicación.** La app guarda el evento firmado y reenvía el mismo durante 8 minutos. Antes de la primera publicación de cada sesión envía el permiso del navegador.
  6. **La app no se fía del feed.** Comprueba la firma, la forma del contenido y que la zona esté dentro de la pedida; lo que no cumple no se enseña.
  7. **Mientras no haya perfiles, cada autor sale como «Cuenta» y los 8 primeros caracteres de su llave,** sin insignia de nivel. Los contadores y las acciones llegan con F1-T21.
- **Descartado.** El feed «cerca de mí» con sectores H3 (`07` §4): las publicaciones llevan la zona con nombre, no el sector, así que habría que publicar un dato nuevo y más preciso. Las escalas ya dan lo cercano. Guardar los borradores en el navegador: quedarían a la vista de quien use el equipo; se conservan solo mientras la página está abierta.
- **Consecuencias.**
  - Dos cuentas pueden compartir los 8 primeros caracteres si alguien los busca a propósito. No sirven para saber quién es quién; para eso hace falta el perfil (F1-T10).
  - Las fotos no llevan descripción: el protocolo no tiene dónde ponerla. Un lector de pantalla solo dice «Foto 1 de 2». Cambiarlo pide otro ADR.
  - La CSP de F1-T22 tiene que admitir `blob:` en `img-src`.
  - Faltan pantallas para cambiar la zona fija y para quitar el permiso a un navegador (F1-T21).
- **Invariantes y amenazas.** I-2: una prueba en Chromium falla si sale una coordenada. I-7: la app solo sube lo que devuelve `prepareImage`. I-9: punto 6.

## ADR-055. Qué se borra al borrar, y qué se queda

- **Fecha y estado.** 2026-12-30. El responsable aprobó ese día el plan con su migración, y que las respuestas de otras personas se queden. El resto se aceptó al fusionar el PR #63. Tarea relacionada: F1-T09.
- **Contexto.** `06` §5 decía que se elimina el contenido y queda una lápida, pero no qué pasa con las respuestas, las republicaciones y las imágenes, ni qué ve quien abre la conversación.
- **Decisión.**
  1. **Se elimina el contenido, no se esconde.** Quedan la fila del evento, vacía, y el `post.delete`. Sin esa fila, cualquiera con una copia podría volver a subirlo.
  2. **Las respuestas de otras personas se quedan.** Cada quien decide sobre lo suyo.
  3. **En el hueco se entrega el `post.delete` firmado.** La app comprueba la firma, y que sea de la misma cuenta si la publicación también le llegó; si no le llegó, que lo borrara su autor solo lo comprueba la pasarela. Si falta algo y no hay lápida, la pasarela no lo está enseñando, y la app no debe decir que se borró.
  4. **La conversación se entrega entera y en orden de fecha,** no solo lo que cuelga de la publicación pedida. Si se borra una respuesta intermedia, las que la seguían no se pierden.
  5. **No se responde, republica ni borra lo que no está.** `root` tiene que ser el principio de la conversación de `reply_to`; si no, una respuesta podría colarse en una conversación ajena.
  6. **Borrar una publicación quita sus republicaciones.** Una republicación se deshace borrándola, y no se puede republicar otra republicación. El `post.repost` de algo ya borrado se sigue sirviendo por su `id`, pero solo dice qué `id` se republicó, no su contenido.
- **Descartado.** Ocultar toda la conversación al borrar la primera publicación: quien publica podría hacer desaparecer lo que otros le contestaron. Guardar un `post.delete` que llega antes que su publicación: con una sola pasarela no ocurre; con varias (F5) habrá que hacerlo.
- **Consecuencias.**
  - La migración permite `events.raw` vacío solo en lo borrado, y crea `reposts`.
  - Quedan la cuenta, el dispositivo y la hora de lo borrado, no lo que decía ni su zona.
  - Borrar exige que la cuenta tenga nivel (`06` §3, paso 6). Quien lo tenga vencido tiene que renovarlo antes; cambiarlo afecta al núcleo y se anota junto a D-18.
  - Faltan las pantallas y el aviso de que una copia ajena no se puede borrar (F1-T21), los límites por cuenta (F1-T14) y el plazo de las copias de seguridad (F1-T27).
- **Invariantes y amenazas.** I-5: solo cuentas y llaves públicas. I-9: el borrado pasa la validación completa y solo vale si es de la misma cuenta.

## ADR-056. Qué se guarda y qué se enseña de perfiles, «me gusta» y seguidos

- **Fecha y estado.** 2026-12-30. El responsable aprobó ese día el plan con su migración, y que a quién sigue cada quien solo lo vea esa persona. El resto se aceptó al fusionar el PR #64. ADR-057 cambia cómo se pide lo que le gusta a cada cuenta. Tarea relacionada: F1-T10.
- **Contexto.** `06` §4 dice que estos eventos son reemplazables, pero no qué pasa con el anterior ni con los empates. Y `06` §6 dejaba pedir el feed de seguidos de cualquier cuenta: con eso cualquiera averiguaba a quién sigue, que dice mucho de una persona.
- **Decisión.**
  1. **Solo se guarda el último evento.** El anterior se borra: no queda un historial de nombres ni de gustos. Si dos son del mismo segundo, vale el de `id` mayor, y así el resultado no depende del orden de llegada.
  2. **Dejar de seguir o quitar un «me gusta» deja una marca,** para que el evento anterior no se pueda volver a subir.
  3. **A quién sigue una cuenta y qué le gusta solo se le entrega a ella,** con un permiso firmado de 60 segundos. Los demás ven cuántos, no quiénes. Esos eventos tampoco se sirven por su `id`.
  4. **Los nombres se pueden repetir.** La app tiene que enseñar también el código de la cuenta en el perfil.
  5. **Cada página trae los perfiles firmados de sus autores y los contadores,** para que la app no tenga que pedirlos uno a uno, lo que además diría qué está leyendo.
  6. **2000 seguidos como mucho.** El feed de seguidos se calcula al leerlo.
  7. **La pasarela entrega los permisos de los dispositivos de una cuenta,** para que la app pueda comprobar quién firma por ella.
- **Descartado.** Listas públicas de seguidos y seguidores: abrirlas después es fácil, y volver a esconderlas no. Guardar el historial de perfiles. Exigir nombres únicos: pide un registro central. Quitar las filas al dejar de seguir: el evento viejo volvería a valer.
- **Consecuencias.**
  - Protege frente a otras personas, no frente a quien opera la pasarela, que guarda esos eventos. Cuando varios nodos compartan eventos (F3) hay que rediseñarlo: `15` D-27.
  - Los contadores son lo que dice la pasarela. No se pueden comprobar.
  - Los contadores no distinguen niveles: una cuenta de nivel 1 suma igual.
  - Borrar una publicación con 100.000 «me gusta» tarda unos 6 segundos, porque también se borran sus eventos.
  - La tabla `accounts` de F1-T02 sigue sin uso y se borra en F1-T27.
  - Faltan las pantallas (F1-T21) y los límites por cuenta (F1-T14).
- **Invariantes y amenazas.** I-5: solo cuentas y llaves públicas. I-9: el permiso de lectura pasa la validación completa.

## ADR-057. Cómo se lee y se responde una conversación en la app

- **Fecha y estado.** 2026-12-30. Se aceptó al fusionar el PR #65. El responsable eligió la tarea y hacerla por partes; que las respuestas de otros se queden ya estaba decidido (ADR-055). Tarea relacionada: F1-T21, parte 1.
- **Contexto.** Para marcar lo que ya le gusta a alguien, la app tenía que preguntar por las publicaciones que estaba viendo, y así la pasarela sabía qué lee. Y hacían falta reglas para enseñar una conversación con huecos, y para que la app no se fíe de lo que recibe.
- **Decisión.**
  1. **Lo propio se pide una vez, al abrir, y entero.** `GET /v1/mine` sustituye a `GET /v1/likes?ids=`. Cada lectura privada tiene su propio permiso.
  2. **La conversación se ordena por fecha,** con la primera publicación arriba. Cada respuesta dice a quién contesta si no es a la primera.
  3. **La app comprueba cada publicación, perfil y lápida,** y descarta lo que sea de otra conversación. «Su autor borró esta publicación» solo sale si hay lápida; si no, dice que no se pudo cargar.
  4. **Se responde desde la zona de siempre:** localidad, o ciudad donde no haya. Las fotos de las respuestas se ven, pero todavía no se pueden adjuntar.
  5. **«Me gusta» y republicar se ven al instante,** y se deshacen con un aviso si la pasarela no los acepta. Dos cambios seguidos llevan horas distintas, para que gane el último.
  6. **Borrar pregunta antes,** y avisa de que las copias de otros no se pueden borrar.
  7. **La lista sigue donde estaba** al volver de una conversación.
- **Descartado.** Preguntar por cada publicación: cuenta qué se lee. Sangrar las respuestas por niveles: no cabe en un teléfono.
- **Consecuencias.**
  - De quien tenga más de 1000 «me gusta» o republicaciones, los más viejos no salen marcados.
  - La app no puede comprobar que quien firma una lápida sea el autor de lo borrado, porque lo borrado ya no está: eso lo comprueba la pasarela.
  - La app comprueba la firma de cada evento, pero todavía no que el dispositivo tuviera permiso de la cuenta ni que su nivel sea el que dice la pasarela. Queda para F1-T22.
  - Quedan para las partes siguientes de F1-T21 el perfil, seguir, silenciar, bloquear, reportar, cambiar la zona y quitar el permiso a un navegador.
- **Invariantes y amenazas.** I-6: las fotos salen de la pasarela propia. I-8: la app solo pide firmas al núcleo. I-9: nada recibido se enseña sin comprobar su firma y su forma.

## ADR-058. Cómo se ve un perfil y se sigue a alguien en la app

- **Fecha y estado.** 2026-12-30. Se aceptó al fusionar el PR #66. Que a quién sigue cada quien solo lo vea esa persona ya lo decidió el responsable (ADR-056). Tarea relacionada: F1-T21, parte 2.
- **Contexto.** El servidor ya guarda perfiles y seguidos (ADR-056). Faltaba decidir cómo se distinguen dos personas con el mismo nombre, qué se comprueba de lo que llega y cómo se vuelve de una pantalla a otra.
- **Decisión.**
  1. **Todo perfil enseña el código de la cuenta:** el principio a la vista, y entero al tocarlo, con la explicación de que el nombre se puede repetir y el código no.
  2. **Se llega a un perfil tocando el nombre** de quien publica. Se ven su foto, su descripción, su nivel, cuántos la siguen, y lo que publica y republica. No se ve a cuántos sigue, porque eso no se publica.
  3. **La app pide a quién se sigue una vez, al abrir.** Seguir se ve al instante y se deshace con un aviso si la pasarela no lo acepta.
  4. **No se fía de lo que llega.** En la página de una cuenta, todo lo firma esa cuenta. En el feed de seguidos se descarta lo de quien no se sigue. De una republicación solo se enseña la publicación que cita, con su propia firma.
  5. **El perfil se guarda entero,** y antes de cambiarlo se lee el de ahora: si no, se borraría lo que se escribió en otro navegador. El nuevo siempre lleva una hora posterior.
  6. **La foto de perfil se recorta** a un cuadrado de 512 píxeles como mucho en el dispositivo, sin metadatos (I-7). Pide nivel 2, como toda imagen.
  7. **Volver atrás deja la pantalla como estaba:** misma lista, misma altura y mismo foco. Tocar un enlace la carga de nuevo.
- **Descartado.** Nombres únicos: obligan a que alguien los reparta, y con varios nodos no habría quién. Buscar a la gente por nombre: es otra tarea.
- **Consecuencias.**
  - Si no se puede leer a quién se sigue, el feed de seguidos enseña lo que diga la pasarela.
  - El nivel y el número de seguidores no van firmados: los dice la pasarela. Comprobar el nivel y el permiso del dispositivo sigue siendo de F1-T22.
  - Una cuenta que aún no está activa puede leer, pero no seguir ni ponerse nombre.
  - Quedan para la parte 3 de F1-T21 silenciar, bloquear, reportar, cambiar la zona, quitar el permiso a un navegador y preguntar si se quiere seguir a quien invitó.
- **Invariantes y amenazas.** I-6: las fotos salen de la pasarela propia. I-7: la foto se limpia antes de salir. I-8: la app solo pide firmas al núcleo. I-9: nada recibido se enseña sin comprobar su firma y su forma.

## ADR-059. Silenciar, bloquear, reportar y cuidar la cuenta desde la app

- **Fecha y estado.** 2026-12-31. Se aceptó al fusionar el PR #67. El responsable decidió ese día que a quién se silencia o bloquea se guarda solo en el navegador. Tarea relacionada: F1-T21, parte 3.
- **Contexto.** `10` §3 pide silenciar y bloquear «en local y sincronizado entre sus dispositivos» ya en F1. No hay un evento para eso, y uno público diría a todos a quién bloquea cada quien. Una copia que el servidor no pueda leer pide diseñar su cifrado, cambiar el protocolo y añadir una tabla. Tampoco estaban escritos los motivos de `report.create`, ni quién hace cumplir el límite de la zona fija.
- **Decisión.**
  1. **La lista de silenciados y bloqueados se queda en el navegador.** El servidor no la recibe. La copia cifrada entre dispositivos pasa a F2-T12, con la entrada desde otro equipo.
  2. **Silenciar** quita a una cuenta de las listas, también cuando otra persona la republica. Se la sigue viendo en su perfil y en las conversaciones que se abren.
  3. **Bloquear** la quita de todas partes y deja de seguirla. En una conversación queda un aviso en el hueco, y no se puede responder a lo suyo. La cuenta bloqueada no recibe aviso. Lo publicado es público: podrá leerlo y responder, y los demás verán lo que responda. La app lo dice antes de bloquear.
  4. **Reportar** firma un `report.create`. `target` es el `id` de la publicación o la llave de la cuenta. `reason` es un código: `spam`, `scam`, `impersonation`, `harassment`, `violence`, `private_info`, `sexual`, `minors` u `other`. La lista es provisional hasta la política de contenido (D-09).
  5. **La primera zona fija no cuenta como cambio.** Después, una vez cada 7 días. Lo cumple la app: la zona fija solo está en el dispositivo, y mandársela al servidor para vigilar el límite revelaría más de lo que protege.
  6. **Quitar el permiso a un navegador** pide la llave raíz: passkey o 24 palabras. La app solo enseña permisos firmados por la propia cuenta, y no ofrece quitar el del navegador en uso.
  7. **Quien invitó se recuerda solo hasta contestar** si se le quiere seguir. Se enseña el código de su cuenta y se avisa de que no está comprobado. No se pide su perfil, porque eso diría a la pasarela quién invitó a quién.
- **Descartado.** Guardar los bloqueos en el servidor sin cifrar: quien lo maneje sabría a quién bloquea cada quien. Impedir que la cuenta bloqueada responda: exigiría hacer público el bloqueo.
- **Consecuencias.**
  - En otro navegador, o si se borran sus datos, hay que silenciar y bloquear de nuevo.
  - La lista está sin cifrar en `localStorage`: la puede ver quien use el mismo navegador.
  - «Deshacer» un bloqueo no vuelve a seguir a la cuenta.
  - Quien siga a quien le invitó justo después de crear la cuenta sí se lo deja ver a la pasarela. Es su elección.
  - Una pasarela puede esconder un dispositivo de la lista, y la app no lo nota.
  - Los reportes se guardan, pero la cola para revisarlos es F1-T15, y el límite de 20 al día, F1-T14. Las dos van antes de la alfa.
- **Invariantes y amenazas.** I-3: la frase se usa para firmar y no se guarda. I-5: la app no manda a la pasarela quién invitó. I-8: la app solo pide firmas al núcleo. I-9: los permisos recibidos se comprueban antes de enseñarse.

## ADR-060. Moderación: quién actúa, qué puede hacer y qué queda a la vista

- **Fecha y estado.** 2027-01-01. El responsable aprobó ese día el plan, con la migración y el cambio de protocolo, y decidió que lo ya publicado por una cuenta suspendida sigue a la vista. Aceptada al fusionar el PR #68. Tarea relacionada: F1-T15, parte 1.
- **Contexto.** La gente ya puede reportar (ADR-059), pero nadie podía leer los reportes ni actuar. `mod.action` tenía ocultar, retirar y suspender, sin forma de deshacer ni de bloquear una imagen. Un operador no tiene nivel, así que ningún dispositivo suyo podía pedir una lectura privada. Y `05` §12 decía que sancionar revoca la atestación, cosa que nadie puede hacer desde que la lista no tiene firmante (ADR-028).
- **Decisión.**
  1. **Modera una llave aparte.** Cada operador tiene una cuenta que no es la suya personal, sin nivel, en `SOCIAL_OPERATOR_KEYS`. Cada acción la firma la raíz, con passkey o con las 24 palabras. Un dispositivo solo sirve para leer la cola.
  2. **Dos acciones nuevas:** `restore` deshace, y `block_media` bloquea una imagen por su huella exacta. Para que el operador pueda leer, `device.grant`, `device.revoke` y `auth.request` de su cuenta no exigen nivel. Nada más: no puede publicar.
  3. **Ocultar** se puede deshacer. **Retirar** elimina el contenido y no se deshace; vale también para un perfil ofensivo.
  4. **Suspender** impide decir algo nuevo durante 180 días, o hasta que se levante. Lo ya publicado sigue a la vista. La cuenta puede borrar lo suyo, seguir, reportar y gestionar sus dispositivos.
  5. **Queda a la vista.** En el hueco va el `mod.action` firmado con su motivo, y en la cuenta suspendida, el suyo.
  6. **No se dice quién reportó,** ni al operador. Los reportes se eliminan al actuar, al descartarlos o si el autor borra lo suyo. Descartar no es público.
  7. **Vale en esta pasarela.** Otra puede no reconocer a este operador. Nadie quita un nivel de la lista.
- **Descartado.** Ocultar todo lo de una cuenta suspendida: el responsable prefirió retirar lo malo una por una. Que un dispositivo firme acciones: bastaría robar una sesión para borrar contenido. Reconocer imágenes parecidas: exige otra biblioteca y acuerdos para usar las listas oficiales.
- **Consecuencias.**
  - Una nota escrita por quien reporta puede delatarlo. La app no lo puede evitar.
  - El operador no ve las imágenes de lo que ya ocultó o bloqueó: dejan de servirse para todos.
  - Una imagen bloqueada que alguna publicación usa se queda en el disco, sin servirse. Cuánto tiempo depende de la consulta al abogado (`10` §3).
  - Quien maneja la base de datos sí puede ver quién reportó mientras el reporte espera.
  - Si roban la llave de un operador, se quita de `SOCIAL_OPERATOR_KEYS` y se reinicia la pasarela. Lo que retiró no vuelve.
  - Quedan fuera las apelaciones (F2-T19), el límite de reportes (F1-T14) y el panel (parte 2). La política de contenido (D-09) tiene que estar antes de G1.
- **Invariantes y amenazas.** I-4 e I-5: la cuenta del operador no se relaciona con la personal en ninguna tabla. I-8: firmar sigue en el núcleo. I-9: cada acción se valida entera, como todo evento. I-12: no aplica. AD-3: es la respuesta a un usuario abusivo verificado.

## ADR-061. El panel de moderación y lo que la app explica

- **Fecha y estado.** 2027-01-01. Aceptada al fusionar el PR #69. Tarea relacionada: F1-T15, parte 2. Desarrolla el plan que aprobó el responsable (ADR-060).
- **Contexto.** El servidor ya admite moderar, pero no había dónde hacerlo, y la app dejaba un hueco sin explicación donde faltaba una publicación.
- **Decisión.**
  1. **El panel va en `/moderar`,** en la misma web, sin enlaces desde la app y fuera de los buscadores. La dirección no es un secreto: lo que protege es la llave.
  2. **Sus llaves se guardan aparte** (`social-moderation`) de las de la cuenta personal. La app nunca mezcla las dos, ni las relaciona en ninguna petición.
  3. **Quien crea la cuenta copia su código** y se lo da a quien administra el servidor, que lo añade a `SOCIAL_OPERATOR_KEYS`. El panel lo explica mientras el servidor no la reconozca.
  4. **Cada decisión se confirma** con passkey o con las 24 palabras, y antes dice qué pasa y si se puede deshacer. El motivo se elige siempre, y se avisa de que es público.
  5. **La app explica lo que falta:** «Oculta por moderación» o «Retirada por moderación», con el motivo, en el hueco; y la suspensión, en el perfil de la cuenta y en la propia. Solo si el `mod.action` está bien firmado por una llave principal y habla de eso. Una publicación que sí llega no se tapa.
  6. **Ocultar y reportar a la vez ya no deja un reporte suelto:** ocultar toma la misma fila que miran los reportes, las respuestas y las republicaciones.
- **Descartado.** Una aplicación separada para moderar: otra cosa que instalar y mantener, con las mismas piezas. Enseñar en la app la llave de quien moderó: el evento es público, pero señalarla invita a perseguir a alguien.
- **Consecuencias.**
  - La app comprueba quién firmó la acción, no que el servidor lo reconozca como operador: eso solo lo sabe el servidor.
  - Usar la cuenta personal y la de moderación en el mismo navegador, o desde la misma conexión, deja ver a quien maneja la red que van juntas, aunque ninguna petición las relacione. Conviene otro navegador, y entrar por Tor cuando exista F1-T34.
  - El panel enseña la publicación reportada, no la conversación que la rodea, y no dice su zona.
  - No hay botón para quitar la cuenta de moderación de un navegador. Para anular un navegador perdido, se quita su llave de `SOCIAL_OPERATOR_KEYS`.
  - En el gestor de claves del equipo, la clave de acceso de la cuenta personal y la de moderación salen con el mismo nombre.
- **Invariantes y amenazas.** I-3: la frase se borra al firmar y no sale del equipo. I-5: nada relaciona la cuenta personal con la de moderación. I-6: nada de terceros. I-8: la firma sigue en el núcleo. I-9: cada evento de la cola se valida, y tiene que ser del que se dice.

## ADR-062. Descartar reportes se firma con la llave raíz

- **Fecha y estado.** 2027-01-01. El responsable aprobó ese día el cambio de protocolo. Aceptada al fusionar el PR #70. Tarea relacionada: F1-T15, parte 3. Completa ADR-060.
- **Contexto.** El plan de moderación dice que cada decisión pide huella, PIN o las 24 palabras. Descartar borra reportes y no es público, así que no se publica un evento: se pide con un `auth.request`, que solo podía firmar un dispositivo.
- **Decisión.**
  1. **`auth.request` lo puede firmar también la raíz.** Las demás reglas no cambian: dura 60 segundos, no se guarda ni se reenvía, y quien no es operador sigue necesitando nivel.
  2. **`DELETE /v1/moderation/reports/{target}` exige la raíz.** El permiso lleva en `nonce` lo que descarta, así que no sirve para otra cosa.
  3. **Leer sigue bastando con el dispositivo,** para no pedir la huella al mirar la cola.
- **Descartado.** Un evento público de descarte: diría que alguien fue reportado sin razón. Un tipo nuevo de evento solo para esto: más protocolo para lo mismo.
- **Consecuencias.** Un permiso de raíz vale también donde basta un dispositivo: la raíz ya puede más que él. Dentro de sus 60 segundos el permiso se puede repetir, y solo volvería a descartar los reportes sobre lo mismo.
- **Invariantes y amenazas.** I-3: la frase se borra al firmar. I-8: la firma sigue en el núcleo. I-9: el permiso se valida entero, como todo evento.

## ADR-063. Los límites de frecuencia se cuentan en memoria

- **Fecha y estado.** 2027-01-02. Se aceptó al fusionar el PR #71. Tarea relacionada: F1-T14.
- **Contexto.** `06` §8 fija cuántas veces puede hacer cada cuenta cada cosa, y que por IP solo se cuenta en memoria. Faltaba decidir dónde se cuentan las cuentas, qué gasta y qué pasa detrás de un intermediario o de Tor.
- **Decisión.**
  1. **Las cuentas también se cuentan en memoria,** en ventanas que se deslizan. Una tabla guardaría cuándo hizo cada quien cada cosa, también lo que después borró o lo que no se enseña, como los «me gusta» y a quién sigue.
  2. **Solo gasta lo que se guarda.** Se cuenta antes de guardar y se devuelve si se rechaza: dos a la vez no pasan del tope. Si la base de datos falla a medias no se devuelve, porque no se sabe si quedó guardado. Las imágenes gastan en cuanto se abren, valgan o no, porque abrirlas es lo que cuesta.
  3. **Republicar gasta como publicar,** porque llega a los mismos feeds. Se añaden topes para el perfil (20 al día) y para los permisos de dispositivo (30 al día). Quitar un permiso y cambiar la llave de la cuenta se cuentan cada uno aparte: dar permisos nunca puede impedirlos.
  4. **Borrar y moderar no tienen tope.** Cada cosa se borra una vez, y moderar no puede esperar.
  5. **El tope por IP es alto** (3000 peticiones por minuto, 300 de escritura): los operadores móviles ponen a mucha gente detrás de la misma dirección. La sal y lo contado cambian cada minuto, más de lo que pedía `06` §8 (cada hora).
  6. **`X-Forwarded-For` solo se cree de los intermediarios configurados,** y cuenta la última dirección que no es de uno de ellos. Si se creyera siempre, cualquiera podría saltarse el tope o gastárselo a otra persona.
  7. **Lo que llega desde el propio equipo sin esa cabecera no tiene tope por IP.** Por ahí entra Tor, y un tope común dejaría que una persona bloqueara a todas.
- **Descartado.** Contar los eventos ya guardados en `events`: lo reemplazado y los reportes atendidos ya no están, y la fecha la pone quien firma. Un intermediario externo que limite: no conoce las cuentas.
- **Consecuencias.**
  - Al reiniciar la pasarela, las cuentas empiezan de cero. Quien abusa no puede provocarlo.
  - Con varias pasarelas, cada una cuenta lo suyo. Hoy solo hay una; se revisa antes de F3.
  - Si el intermediario no está en `SOCIAL_TRUSTED_PROXIES` y no corre en el mismo equipo, todo su tráfico cuenta como de una sola dirección. F1-T27 lo configura.
  - Por Tor solo protegen los topes por cuenta. Lo que llega sin cuenta válida se revisa en F1-T34.
  - La reducción por puntaje bajo llega con el puntaje (F2).
- **Invariantes y amenazas.** I-4: la dirección solo está en memoria, como huella con sal durante un minuto, en un sitio aparte de las cuentas; una prueba busca la dirección en las trazas y en todas las tablas. I-8: la sal y la huella salen de `social-crypto`. A-41: un humano verificado también puede hacer spam.

## ADR-064. La web solo ejecuta lo suyo

- **Fecha y estado.** 2027-01-02. Se aceptó al fusionar el PR #72. Tarea relacionada: F1-T22, parte 1.
- **Contexto.** `10` §2 pide una política de contenido (CSP) estricta y cabeceras de aislamiento. Next mete scripts en línea en cada página, distintos en cada una, y una política sin `unsafe-inline` los rechaza si no se identifican. Un script colado puede firmar mientras la página esté abierta (ADR-040).
- **Decisión.**
  1. **Cada respuesta lleva un valor al azar y solo se ejecutan los scripts que lo traen** (`nonce`, con `strict-dynamic`). Lo pone `apps/web/proxy.ts`; si falla, la página no se sirve.
  2. **El valor sale del núcleo WASM** (`pageNonce`), no de `crypto` en TypeScript (I-8). La web ya necesita el núcleo en el servidor para comprobar lo que enseñen las páginas públicas.
  3. **Todo lo demás está cerrado:** conexiones, letras y estilos solo del propio dominio; imágenes, también `blob:`; ni marcos, ni formularios, ni `<base>`. De `eval` solo se permite compilar WASM.
  4. **Tipos de confianza** (`require-trusted-types-for`): en los navegadores que los tienen, ningún texto se convierte en HTML o en código. Solo puede hacerlo la regla de Next que carga sus propios archivos.
  5. **Las demás cabeceras van en todas las respuestas,** también en los archivos: HSTS, `nosniff`, sin `Referer`, aislamiento de origen cruzado y permisos del navegador reducidos a ubicación y passkeys.
  6. **En desarrollo** se permiten `eval` y los estilos en línea, porque Next los necesita.
- **Descartado.** Huellas de cada script calculadas al compilar: hay que rehacerlas a mano con cada página y no sirven para las que se generan al pedirlas. `unsafe-inline`: anula la protección.
- **Consecuencias.**
  - Las páginas se generan en cada petición y no se pueden guardar en una caché intermedia. Son pequeñas.
  - La regla de Next (`nextjs`) deja pasar lo que le den: protege del texto de otras personas, no de una dependencia maliciosa.
  - HSTS no incluye los subdominios ni la lista de precarga: se decide con el dominio, en F1-T27.
  - Quien sirve la web puede cambiarla entera. Eso no lo arregla ninguna cabecera; sí la app de escritorio (F1-T23).
- **Invariantes y amenazas.** I-6: una prueba intenta cargar y enviar a otro servidor y comprueba que nada llega. I-8: la aleatoriedad sale del núcleo.

## ADR-065. La app comprueba el permiso y el nivel con lo que trae cada página

- **Fecha y estado.** 2027-01-02. El responsable aprobó ese día el plan. Se aceptó al fusionar el PR #73. Tarea relacionada: F1-T22, parte 2. Completa ADR-057 y ADR-058.
- **Contexto.** La app comprobaba la firma de cada evento, pero le creía a la pasarela que ese dispositivo tenía permiso de la cuenta y qué nivel tenía la persona. I-9 pide que el cliente no confíe en el servidor.
- **Decisión.**
  1. **Cada página trae los comprobantes** (`proofs`): los `device.grant` que usaron los firmantes y las entradas de la lista pública que dan el nivel, con la firma de los testigos.
  2. **Las entradas van sin la prueba de pertenencia,** que pesa unos 400 KB cada una. El identificador no la cubre, así que las firmas siguen valiendo. La prueba ya la revisaron los testigos, que es en quien confía la app.
  3. **La validación es la misma que la de la pasarela** (`social_core::Evidence`), y la hace el núcleo WASM. El nivel que se enseña sale de ahí, no del que dice la pasarela.
  4. **Lo que no se demuestra no se enseña,** y el resto de la página sigue. Una firma falsa, en cambio, invalida la respuesta entera: no puede ser un descuido.
  5. **La pasarela pide los comprobantes al servicio de la lista en cada página** y no los guarda. Si el servicio no contesta, responde `E_LEVEL_UNAVAILABLE`: la página parecería vacía.
- **Descartado.** Que la app consulte cada cuenta por separado: más peticiones, y dicen de quién se está leyendo. Mandar la entrada completa: 20 MB por página. Guardar las entradas en la base de la pasarela: otra copia de la lista que mantener al día.
- **Consecuencias.**
  - Los comprobantes demuestran lo que afirman, no que no falte algo. Una pasarela deshonesta puede callarse que un permiso se quitó o que una llave se cambió, o mandar una entrada anterior que siga vigente.
  - Mientras haya un solo testigo, y lo lleve quien lleva el servidor, la protección es pequeña. Crece con cada testigo de otra persona.
  - La app solo conoce el primer grupo de testigos: cambiarlo exige actualizarla.
  - Sin la lista, tampoco se puede leer. Antes solo no se podía publicar.
  - El panel de moderación, `/v1/events/{id}` y las acciones de moderación siguen comprobando solo la firma.
- **Invariantes y amenazas.** I-5: la entrada lleva el corte y el código de la cuenta, que ya son públicos en la lista; no lleva compromisos ni métodos. I-8: todo lo comprueba el núcleo. I-9: cumple en la app lo que ya cumplía la pasarela.

## ADR-066. Páginas públicas que arma el servidor

- **Fecha y estado.** 2027-01-02. Propuesta; se acepta al fusionar. Tarea relacionada: F1-T22, parte 3.
- **Contexto.** `01` dice que leer es libre, y el plan pide páginas públicas armadas en el servidor. Hasta ahora, sin cuenta solo se veía la bienvenida.
- **Decisión.**
  1. **`/p/{id}` enseña una conversación y `/u/{cuenta}`, un perfil con lo que publica.** Son de solo lectura y funcionan sin JavaScript. Un botón abre lo mismo en la app.
  2. **El servidor de la web comprueba lo mismo que la app** (ADR-065), con el mismo cliente y el mismo núcleo. Lo que no se demuestra no sale.
  3. **Las fotos pasan por `/foto/{cid}`,** que las compara con su identificador antes de entregarlas. El navegador las guarda cinco minutos, para que lo borrado deje de verse pronto.
  4. **Fuera de los buscadores** (`noindex`): sus copias seguirían ahí después de borrar. Se puede cambiar más adelante.
  5. **La app copia el enlace** de una conversación o de un perfil.
  6. **El servidor pasa a la pasarela la dirección de quien pide** (`X-Forwarded-For`), para que leer por aquí tenga el mismo límite de frecuencia (ADR-063). Solo lo hace con `SOCIAL_WEB_BEHIND_PROXY=true`, es decir, con un intermediario propio delante: sin él, la dirección la inventaría quien pide. No la guarda ni la escribe.
- **Descartado.** Una versión de la app que funcione sin cuenta: descarga todo para leer un enlace y no sirve sin JavaScript. Enseñar los feeds de zona sin cuenta: no hace falta para compartir un enlace; se decide después de la alfa.
- **Consecuencias.**
  - Quien lee así confía en el servidor de la web: el navegador no comprueba nada. Para no confiar, está la app.
  - El límite por dirección solo funciona si la pasarela tiene el equipo de la web en `SOCIAL_TRUSTED_PROXIES`, y si delante de la web hay un intermediario que escriba bien la cabecera. Mientras tanto, las páginas públicas no tienen tope por dirección. F1-T27 configura los dos.
  - Hasta F1-T34 solo abren en el mismo equipo, como el resto de la web.
- **Invariantes y amenazas.** I-4: la dirección solo pasa en memoria. I-6 y ADR-064: misma política de contenido. I-9: nada se enseña sin comprobar.
