# Trazas GPS, fotos y notas

[English](../traces-photos-notes.md) · Español

Aquí puedes traer lo que recogiste sobre el terreno y lo que otros
mapeadores informaron. Además, puedes guardar todo tu trabajo en un archivo
de sesión. Las fotos y las notas son capas, y las añades desde Capas → Fotos
y notas → +.

## Trazas y fotos

- Los archivos **GPX** se abren como capas de referencia. Con **Convertir en
  datos** (clic derecho en la capa, o en la barra de una línea
  seleccionada) copias sus líneas y puntos a la capa de datos como vías y
  nodos nuevos, ya simplificados y listos para etiquetar. Hazlo solo con
  fuentes cuya licencia permita usarlas en OSM.
- **Tus trazas GPS en OpenStreetMap.** En Capas → Referencia → + → **Tus
  trazas GPS…** ves las trazas que subiste, también las privadas, y con
  **Abrir** pones una en el mapa como capa de referencia. La primera vez,
  Mapache te pide volver a iniciar sesión para poder leer tus trazas.
- **Trazas GPS en la vista.** En ese mismo menú tienes todas las trazas
  públicas de OpenStreetMap que hay en la vista, juntas en una capa de
  referencia. Las que su autor hizo identificables se ven como líneas, y
  el resto como puntos sueltos, porque OSM manda sus puntos desordenados
  para que nadie pueda leer el recorrido de otra persona. Aun así, se ve
  por qué calles camina la gente.
- **Fotos de Panoramax** y **Fotos de Mapillary** (esta necesita un token
  de cliente, que se pone en Ajustes > Servicios) muestran puntos en el mapa. Haz clic en uno para ver
  su foto. Si las fotos de una fuente no cargan, el motivo aparece debajo
  de su capa hasta que carguen. Las fotos de Panoramax vienen de
  api.panoramax.xyz, el catálogo de todos los servidores de Panoramax; si
  tu red lo bloquea, indica otro servidor (como explore.panoramax.fr) en
  Ajustes > Servicios > Fotos a pie de calle.
- **Tus fotos…** muestra los JPEG de una carpeta, cada uno en su posición
  GPS y orientado en la dirección en que se tomó.

![Fotos a pie de calle de Panoramax y notas de OSM como capas sobre los datos, dentro del grupo Fotos y notas](images/photos-notes.jpg)

## Notas OSM

La capa **Notas OSM** muestra las notas de la zona, agrupadas debajo de ella
en **Mis notas**, **Abiertas** y **Resueltas**. Si iniciaste sesión y tienes
el permiso de notas, puedes comentarlas, resolverlas, reabrirlas y crear
notas nuevas. Para crear una, pulsa N o usa el botón de nota de la barra
superior mientras la capa está activa.

## Sesiones

Con **Archivo → Guardar sesión… / Abrir sesión…** (también Ctrl+O / ⌘O) guardas todo
tu trabajo en un solo archivo `.mapache`, como el .joz de JOSM. Ahí van las
capas con sus ediciones, las imágenes, la vista y los paneles abiertos; el
historial de deshacer, en cambio, no se guarda. Si quieres empezar de cero,
usa **Sesión nueva** (menú Archivo).

El **autoguardado** guarda cada minuto las ediciones que aún no guardaste.
Así, si la app se cierra de golpe, te las ofrece de nuevo. Por último, los
archivos `.osc` se abren como ediciones pendientes, listas para subir.

Si sales de Mapache (Ctrl+Q / ⌘Q, cerrando la ventana, desde el Dock o al cerrar
sesión) o empiezas una sesión nueva con ediciones sin guardar ni subir,
primero te pregunta qué hacer. Puedes **Guardar** cada capa en su archivo,
**Guardar sesión…**, **Revisar y subir cambios…** o seguir sin ellas. Si
aun así el sistema cierra Mapache, las ediciones se autoguardan una última
vez y te las ofrece al volver a abrirlo.
