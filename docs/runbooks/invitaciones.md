# Llave de arranque y primeras invitaciones

La llave de arranque firma las primeras invitaciones de la alfa, sin límite (ADR-029, ADR-045). La crea y la guarda el responsable. Nadie más la ve, tampoco un agente.

## Crearla

1. Copia el programa `starter-key` a un equipo de confianza y **desconéctalo de internet**.
2. Conecta una USB y ejecuta `starter-key crear <ruta en la USB>/arranque.txt`. El programa no muestra la llave en pantalla.
3. Haz una segunda copia y compruébala con `starter-key comprobar <archivo>`. Las dos deben dar la misma llave pública. A mano bastan los renglones `A1` a `A4`.
4. Guarda las copias en lugares seguros distintos, y no en el mismo que la [llave de emergencia](llave-de-emergencia.md).
5. Entrega solo la **llave pública**, que va en el software.

La llave no lleva contraseña. Quien encuentre una copia puede usarla.

## Invitar

1. Comprueba que el reloj del equipo está bien: las invitaciones vencen a los 7 días de la hora que marque.
2. Ejecuta `starter-key invitar <archivo de la llave> <cuántas> <carpeta nueva>`. Son de 1 a 100 cada vez.
3. Lleva la carpeta `paquetes` al equipo del nodo y ejecuta `social-node import-invites <carpeta>`, con el nodo encendido o apagado. Se puede repetir. Sin los códigos, los paquetes no sirven, y el nodo los borra al vencer.
4. De `codigos.txt`, envía **cada código a una sola persona**, por un canal de confianza: el primero que lo use se queda con la invitación. Da igual si copia minúsculas, espacios o guiones.
5. Borra `codigos.txt` cuando los hayas enviado.

Nadie puede crear su cuenta hasta que haya 20 personas inscritas.

## Si la pierdes o te la roban

- **Se pierden todas las copias:** crea otra. Cambiarla pide una versión nueva del software. Lo ya inscrito sigue valiendo.
- **Alguien la copió:** crea otra y publica cuanto antes una versión nueva. Hasta entonces, quien la tenga puede inscribir personas falsas. Se ven en la lista como invitadas por la llave de arranque.
