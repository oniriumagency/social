# Llave de emergencia de la lista pública

Sirve para una sola cosa: nombrar otros testigos cuando se daña o roban el equipo del único testigo (ADR-034). La crea y la guarda el responsable. Nadie más la ve, tampoco un agente.

## Crearla

1. Copia el programa `emergency-key` a un equipo de confianza y **desconéctalo de internet**. Mejor uno sin memoria de intercambio (_swap_) en disco, donde podría quedar un rastro de la llave.
2. Conecta una USB y ejecuta `emergency-key crear <ruta en la USB>/llave.txt`. El programa no muestra la llave en pantalla.
3. Haz una segunda copia: otra USB, o el archivo impreso. No uses un servicio en la nube, ni una impresora con memoria o conectada a la red: si no hay otra, copia a mano los renglones `K1` a `K4`.
4. Comprueba cada copia con `emergency-key comprobar <archivo>`. Las dos deben dar la misma llave pública. Una copia en papel se comprueba escribiéndola en un archivo de texto: basta con los renglones `K1` a `K4`, y si hay un error, dice en cuál.
5. Guarda las copias en dos lugares seguros distintos. No dejes el archivo en el equipo.
6. Entrega solo la **llave pública**, que va en el software.

La llave no lleva contraseña. Quien encuentre una copia puede usarla.

## Usarla

1. En el equipo del testigo nuevo, `social-node key` muestra su llave pública. En el nodo más al día, ejecuta `social-node emergency-request <salida> <esa llave>`. Sale un archivo con la petición.
2. Lleva la petición en una USB a un equipo sin internet.
3. Ejecuta `emergency-key firmar <petición> <archivo de la llave> <salida>`. Antes de escribir `FIRMAR`, comprueba dos cosas:
   - que la llave de emergencia que muestra es la que lleva el software;
   - que el testigo es el que quieres. Su llave tiene que haberte llegado por otro medio, por ejemplo leída por teléfono, y no en la misma USB: quien cambie la petición cambiaría también esa nota.
4. Lleva la salida al mismo nodo y ejecuta `social-node apply-witnesses <archivo firmado>`. Déjalo encendido y conectado: los nodos conectados a él la reciben en unos 10 minutos, aunque no lo tengan configurado, y la pasan a los suyos. Si responde `E_DIGEST_MISMATCH`, la lista cambió desde la petición: repite desde el paso 1.

_Hasta F1-T29 el nodo no tiene sistema de pruebas, y el paso 4 responde `E_PROOF_UNAVAILABLE`._

Si robaron el equipo y el ladrón ya nombró a otros testigos, la petición lleva el número del cambio del ladrón, no el siguiente: se añade al final de `emergency-request`. Lo que se confirmó después de ese cambio deja de valer, y las apps lo reenvían.

## Si la pierdes o te la roban

- **Se pierden todas las copias:** crea otra. Cambiarla pide una versión nueva del software. Mientras tanto, si se daña el testigo no hay forma de nombrar otro.
- **Alguien la copió:** es urgente. Crea otra y publica cuanto antes una versión nueva del software. Hasta entonces, quien la tenga puede poner su propio testigo, pero no inventar cuentas.
