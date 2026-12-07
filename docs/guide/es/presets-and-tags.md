# Preajustes y etiquetas

[English](../presets-and-tags.md) · Español

Los preajustes le dan a cada tipo de cosa un nombre y un formulario. Así
puedes etiquetar una cafetería o una parada de autobús sin tener que
recordar sus claves. Mapache trae todos los preajustes y campos de iD, como
un pack (**Preajustes de iD**, en Ajustes > Packs).

## Preajustes

Con **Cambiar tipo…**, en las propiedades, ves tus preajustes favoritos
(los que marcaste con la estrella) y los que usaste hace poco. Si escribes,
los busca, y los favoritos salen primero. La estrella junto a un preajuste
lo añade o lo quita de favoritos. Los que no sirven para el tipo de objeto
seleccionado aparecen en gris, para que sepas por qué no puedes elegirlos
(por ejemplo, Edificio no sirve para un punto, solo para un área).

En un nodo de una línea o de un área, también te propone lo habitual ahí,
según los preajustes de iD. En una línea eléctrica, las torres y los postes;
en la pared de una casa, una entrada. Al escribir también salen primero, así
que si escribes `t` en una línea eléctrica, la torre aparece arriba del todo.
Si el nodo une varias vías, van antes los que proponen más de ellas.

Algunos preajustes y campos son solo para ciertos países, como en iD: una
placa azul (Blue Plaque) en Gran Bretaña e Irlanda, la escala CAI de
senderismo en Italia, la forma en que Alemania etiqueta las marcas de los
pasos de peatones. Mapache los ofrece según dónde esté el objeto, con las
fronteras de países que trae. En un mapa de otro mundo (OpenGeofiction) no
hay países, así que pueden salir todos, y si una clave tiene un campo para
todo el mundo y otro para algunos países, sale el de todo el mundo. Los
campos también dependen de la geometría del objeto: la elevación sale en
una cima, no en una ruta de senderismo.

![Búsqueda con Ctrl+K / ⌘K, el preajuste de panadería entre los resultados, y a la derecha los campos de la tienda seleccionada](images/presets-search.jpg)

Los campos te ayudan en los casos más comunes.
- Las listas de sí/no (formas de pago, combustibles…) aparecen como
  etiquetas que activas con «+ Añadir».
- El nombre en otros idiomas se añade con «+ Idioma».
- Los campos de Wikidata buscan en Wikidata y te muestran el elemento por
  su nombre.
- Los campos de fecha tienen un botón «Hoy».
- Los campos con un id de otro servicio (una foto de Panoramax, una cuenta
  de Instagram) llevan un enlace **Abrir**, o te avisan si el valor no
  parece un id válido. Si la clave tiene varios valores
  (`panoramax=a;b`), hay un enlace para cada uno (**Abrir 1**,
  **Abrir 2**), y `panoramax:1`, `panoramax:2`… aparecen debajo del
  campo con el suyo. Si ningún campo muestra la clave, el enlace va bajo
  su fila en la tabla de etiquetas.
- Una web, un correo o un teléfono también tienen su **Abrir**: la web se
  abre en el navegador (`example.com` se abre como `https://example.com`),
  el correo en tu programa de correo y el teléfono en el programa que usa
  tu sistema para llamar. Si una etiqueta tiene dos
  (`phone=+34 600 000 000;+34 911 000 000`), hay un enlace para cada uno.
  Muchas otras claves llevan, bajo su fila en la tabla de etiquetas, un
  enlace a donde se ve su valor (`wikipedia` a su artículo, `mapillary` a
  su foto), como los ponen osm.org y JOSM: esos enlaces vienen de
  tag2link, un pack por defecto en Ajustes > Packs que puedes desactivar.
  Solo se abren direcciones web, correos y teléfonos.

Las secciones del panel (Campos, Etiquetas, Miembro de, Miembros y los
paneles de los módulos) se pliegan con un clic en su título. Para cambiar
su orden, arrastra una por el asa que tiene a la derecha del título; el
orden se guarda.

**Preajustes de JOSM.** Los preajustes vienen de los packs activados en
Ajustes > Packs (los de iD, de entrada), y Ajustes > Etiquetado >
Preajustes los muestra. Para añadir un archivo de preajustes de JOSM
(`.xml`, como los de su wiki), usa **Añadir un archivo…** o el campo de
dirección en Ajustes > Packs, en Otros packs: se convierte en un pack, ya
activado, con sus textos en cada idioma que traiga el archivo. Ahí lo
desactivas o lo quitas, como cualquier pack.

## Etiquetas y la wiki de etiquetas

![La ficha de la wiki de highway=residential, su estado, dónde se usa, cuánto se usa y con qué suele ir](images/tag-wiki.jpg)

- Mientras escribes una clave o un valor, Mapache te sugiere opciones
  sacadas de los datos que tienes abiertos, de taginfo (con cuántas veces se
  usan) y de los preajustes. Ctrl+C / ⌘C y Ctrl+V / ⌘V copian y pegan etiquetas
  como líneas `clave=valor`.
- En la tabla, las etiquetas que añadiste en esta sesión salen en verde y
  los valores que cambiaste, en naranja. Pasa el ratón por encima para ver
  qué había antes.
- Si un objeto tiene etiquetas obsoletas, verás un aviso encima de la tabla
  con el botón **Actualizar etiquetas**.
- El icono del libro en una fila de etiqueta (o junto al nombre de un campo)
  abre la ficha de la wiki de OSM de esa etiqueta, con su descripción, su estado,
  cuánto se usa, en qué tipo de objetos va, qué implica, con qué suele usarse
  y el botón **Abrir en la wiki**. También puedes abrirla con Ctrl+K / ⌘K
  escribiendo, por ejemplo, `highway=residential`.
- En Ajustes > Etiquetado > Ayuda al etiquetar puedes desactivar estas
  consultas en línea (el texto libre, como los nombres, nunca se envía) y
  usar **Descargar la wiki para usarla sin conexión**. Con la wiki descargada,
  la tabla también te avisa de las etiquetas implícitas y te propone en
  **Suele ir con** etiquetas que puedes añadir con un clic.
