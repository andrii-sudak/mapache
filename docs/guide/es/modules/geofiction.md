# OpenGeofiction (módulo)

[English](../../modules/geofiction.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo funciona, pero todavía le falta mucho y
> puede cambiar. Revisa lo que hace antes de subir cambios.

[OpenGeofiction](https://opengeofiction.net) es un mundo ficticio
compartido que se mapea con el mismo software que OpenStreetMap. Este
módulo permite editarlo desde Mapache. Actívalo en Ajustes > Módulos >
OpenGeofiction. Mientras está desactivado no se ve nada de él.

## Modo OpenGeofiction

Activar el módulo no cambia nada por sí solo, solo deja disponible
OpenGeofiction. Al elegirlo como servidor en uso en Ajustes > Servicios
se activa el **modo OpenGeofiction**. Mapache te lo pregunta antes y te
dice qué cambia:

- Empieza una sesión nueva. Se cierran todas las capas y se vacían el
  portapapeles y el historial. Si tienes cambios sin guardar, Mapache te
  pregunta antes qué hacer con ellos, igual que al salir.
- Las descargas, las subidas, las notas y la búsqueda de lugares van a
  OpenGeofiction.
- Se desactiva lo pensado para lugares reales (lo ves más abajo).
- Solo entran datos de OpenGeofiction. No se abren archivos ni sesiones
  guardados con datos de OpenStreetMap, y se rechazan los enlaces de
  "editar" de otros sitios. Un autoguardado del otro modo se conserva,
  para recuperarlo al volver.

Cada servidor tiene sus propios archivos recientes, descargas recientes
y trabajo por retomar, y la ventana de inicio solo muestra los del
servidor en uso.

Mientras dura, arriba de la ventana se ve "Modo OpenGeofiction", y la
ventana de inicio te dice adónde van tus subidas. Si
vuelves a elegir el servidor de desarrollo u openstreetmap.org en
Ajustes > Servicios, regresas al modo normal, también con una sesión
nueva. Lo mismo pasa si desactivas el módulo mientras usas
OpenGeofiction.

## Cómo se usa

- **Ajustes > Servicios** tiene un recuadro de OpenGeofiction. Inicia
  sesión ahí y elígelo como servidor en uso.
- **Sus mapas**, OpenGeofiction Carto y OpenGeofiction Topo, están entre
  las imágenes mientras usas OpenGeofiction (nunca en OpenStreetMap). Carto es el fondo mientras usas OpenGeofiction, salvo que
  hayas elegido otro para empezar. Mientras lo usas no se muestran
  imágenes de lugares reales. Al cambiar a él se quitan las que tenías
  abiertas, y no se pueden añadir desde el menú, el explorador de
  imágenes ni un enlace. Sus mapas y las imágenes que añadas por su
  dirección sí.
- **Las áreas grandes, los polígonos y las consultas** salen de su propio
  Overpass, nunca del de OpenStreetMap.
- **Los enlaces de "editar"** ("Edit with Remote Control" en
  opengeofiction.net, su wiki y su overpass turbo) cargan datos de
  OpenGeofiction. En el modo normal, uno de esos enlaces te pide antes
  activar el modo OpenGeofiction, y se abre ya dentro de él. En el modo
  OpenGeofiction, un enlace de otro sitio te pide de la misma forma volver
  al modo normal (sigues con el servidor de desarrollo, y los datos del
  enlace llegan de openstreetmap.org en una capa aparte). Con el módulo
  desactivado, un enlace de los sitios de OpenGeofiction solo te dice que
  lo actives. Algunos navegadores no dicen qué sitio envió un enlace. En
  el modo OpenGeofiction se toma como suyo, y en el modo normal, con el
  módulo activo, Mapache te pregunta de qué mapa es.
- La barra de Descargar área solo ofrece OpenGeofiction en su modo, y
  solo los servidores de OpenStreetMap en el modo normal.

## Sus datos y los de OpenStreetMap

> [!IMPORTANT]
> Las normas de OpenGeofiction prohíben copiar en él datos de
> OpenStreetMap, geografía real o empresas y marcas reales, y te pueden
> bloquear por hacerlo. Consulta sus [normas del
> sitio](https://wiki.opengeofiction.net/index.php/OpenGeofiction:Site_policies).

Mapache mantiene separados los dos mapas:

- Una capa pertenece al servidor del que vienen sus datos. No se puede
  subir al otro mapa, ni siquiera lo que hayas dibujado en ella.
- Los objetos copiados de una capa de un mapa no se pueden pegar en una
  capa del otro. Si los pegas en una capa nueva, la capa queda ligada a su
  mapa.
- Si un Overpass está saturado, nunca pasa la consulta al Overpass del
  otro mapa.

Lo que Mapache no puede ver queda en tus manos: el texto que pegas desde
otros programas, los archivos que no dicen de dónde vienen sus datos y las
importaciones. Un archivo `.osm` guardado desde una capa de
OpenGeofiction solo le recuerda su servidor a Mapache. Otro editor, como
JOSM, puede ofrecerte subirlo al servidor que tenga configurado.

## Conviene saber

- En el modo OpenGeofiction, Ajustes oculta lo que es de lugares reales
  (las instancias de Overpass de OpenStreetMap, las claves de imágenes y
  las fotos a pie de calle), y el módulo de Marcas indica que no funciona
  en este mapa.
- Para iniciar sesión, esta versión de Mapache tiene que estar registrada
  como aplicación en OpenGeofiction. Si no lo está, el recuadro lo dice.
- El inicio de sesión de OpenGeofiction no deja que las aplicaciones lean
  tus trazas GPS, así que **Tus trazas GPS…** no funciona ahí.
- Las funciones pensadas para lugares reales se desactivan con los datos
  de OpenGeofiction, y lo dicen donde aparecerían. Son las sugerencias de
  marcas y sus comprobaciones, Wikidata (su campo es texto sin más y sus
  elementos no se comprueban), las fotos a pie de calle, el terreno de la
  vista 3D (el suelo es plano) y las imágenes de la Tierra (Añadir
  imágenes ofrece los mapas de OpenGeofiction y los tuyos). Se circula
  por la derecha, salvo que la calle diga otra cosa o elijas un lado en
  Ajustes > Módulos > Carriles.
- La búsqueda de lugares de OpenGeofiction se actualiza cada semana, así
  que un nombre nuevo puede tardar unos días en aparecer.
