# Llave de emergencia de la lista pública

Sirve para una sola cosa: nombrar otros testigos cuando se daña o roban el equipo del único testigo (ADR-034). La crea y la guarda el responsable. Nadie más la ve, tampoco un agente.

## Crearla

1. Copia el programa `emergency-key` a un equipo de confianza y **desconéctalo de internet**.
2. Conecta una USB y ejecuta `emergency-key crear <ruta en la USB>/llave.txt`. El programa no muestra la llave en pantalla.
3. Haz una segunda copia: otra USB, o el archivo impreso. No uses una impresora de oficina ni un servicio en la nube.
4. Comprueba cada copia con `emergency-key comprobar <archivo>`. Las dos deben dar la misma llave pública. Una copia en papel se comprueba escribiéndola en un archivo de texto: basta con los renglones `K1` a `K4`, y si hay un error, dice en cuál.
5. Guarda las copias en dos lugares seguros distintos. No dejes el archivo en el equipo.
6. Entrega solo la **llave pública**, que va en el software.

La llave no lleva contraseña. Quien encuentre una copia puede usarla.

## Usarla

1. En el nodo más al día, pide el cambio con la llave pública del testigo nuevo. Sale un archivo con la petición. _El programa del nodo que lo hace todavía no existe; la función es `Registry::emergency_request`._
2. Lleva la petición en una USB a un equipo sin internet.
3. Ejecuta `emergency-key firmar <petición> <archivo de la llave> <salida>`. Comprueba que los testigos que muestra son los que quieres y escribe `FIRMAR`.
4. Lleva la salida al nodo. Desde ahí llega a los demás.

Si robaron el equipo y el ladrón ya nombró a otros testigos, la petición lleva el número del cambio del ladrón, no el siguiente. Lo que se confirmó después de ese cambio deja de valer, y las apps lo reenvían.

## Si la pierdes o te la roban

- **Se pierden todas las copias:** crea otra. Cambiarla pide una versión nueva del software. Mientras tanto, si se daña el testigo no hay forma de nombrar otro.
- **Alguien la copió:** es urgente. Crea otra y publica cuanto antes una versión nueva del software. Hasta entonces, quien la tenga puede poner su propio testigo, pero no inventar cuentas.
