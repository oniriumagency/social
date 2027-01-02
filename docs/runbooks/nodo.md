# Nodo de la lista pública

`social-node` es un solo programa que enciende las dos mitades del nodo: el **administrador**, que comprueba y guarda la lista, y el **portero** (`social-net`), que habla con otros nodos. Si el portero se cierra, lo vuelve a abrir.

Hasta la Fase 3 solo se enciende a propósito, en testigos y servidores, nunca dentro de la app (ADR-035).

## Preparar

1. Pon `social-node` y `social-net` en la misma carpeta.
2. Crea una base de datos de PostgreSQL solo para la lista, en el mismo equipo. No uses la de la pasarela.
3. Define las variables. `.env.example` las explica:

| Variable | Qué es |
| :-- | :-- |
| `SOCIAL_REGISTRY_DATABASE_URL` | Base de datos de la lista. Obligatoria |
| `SOCIAL_NODE_DIR` | Carpeta privada del nodo, con la ruta completa. Obligatoria. En Unix, el programa no arranca si otros usuarios pueden entrar en ella; en Windows hay que ponerla dentro de la carpeta del usuario |
| `SOCIAL_NODE_LISTEN` | Direcciones en las que escucha. Vacía, si solo llama a otros |
| `SOCIAL_NODE_KNOWN` | Nodos a los que llama: `llave@dirección:puerto`, separados por comas |
| `SOCIAL_NODE_MAX_INCOMING` | Conexiones de otros a la vez. 32 por defecto, 256 como mucho. Cada una puede ocupar unos 8 MiB de memoria: con 256, unos 2 GiB |
| `SOCIAL_NODE_ENTRANCE` | Dirección de este equipo donde atiende a la app, por ejemplo `127.0.0.1:8790`. No admite otras. Vacía, no atiende |
| `SOCIAL_NODE_DOOR` | Ruta del portero, si no está en la misma carpeta |
| `SOCIAL_NODE_NETWORK` | Archivo con las llaves públicas de la red. Obligatoria mientras el programa no traiga las de la alfa |

## Usar

- **Encender:** `social-node`. La primera vez crea la llave del nodo y su base de datos queda al día sola.
- **Ver cómo está:** `social-node status`. Dice si está apagado o cuál de las dos mitades falla, también si no puede borrar las invitaciones vencidas. Termina con error si algo falla.
- **Guardar las primeras invitaciones:** `social-node import-invites <carpeta>` ([invitaciones](invitaciones.md)).
- **Ver la llave pública:** `social-node key`. Es la que se da a los demás.
- **Apagar:** Ctrl+C, o la orden de parar del sistema. Puede pasar meses apagado: al volver compara su lista con la de los demás.

La pasarela del mismo equipo pregunta los niveles con `SOCIAL_REGISTRY_LEVELS=<SOCIAL_NODE_DIR>/levels`. Los dos corren con el mismo usuario.

## La carpeta del nodo

`node-key` es la llave secreta del nodo. En el testigo es también la que firma la lista. No se copia a otro equipo: dos nodos con la misma llave podrían contradecirse. Si el testigo la pierde, se nombra otro con la [llave de emergencia](llave-de-emergencia.md).

## Si falla

| Dice | Qué hacer |
| :-- | :-- |
| La lista: no responde su base de datos | Comprueba que PostgreSQL está encendido. El nodo sigue cuando vuelve |
| El portero: se cerró o no arranca | Se reintenta solo, cada minuto como mucho. Si sigue, comprueba que `social-net` está en su sitio |
| El portero: no puede escuchar | Otro programa usa el puerto, o la dirección no es de este equipo. Corrige y vuelve a encender |
| La pasarela contesta 503 | El nodo está apagado: el archivo de niveles que dejó ya no vale. Enciéndelo |
| `E_ENTRANCE` | Otro programa usa el puerto de `SOCIAL_NODE_ENTRANCE`. Elige otro |
| `E_DB_SCHEMA` | La base de datos es de una versión más nueva del programa. No se puede volver a la anterior: usa la nueva |
| `E_CONFIG` | La variable que nombra falta o está mal |
| `E_FILE` … ya hay un nodo encendido | Hay otro con la misma carpeta |
