# El mapa, sus imágenes, estilos y ajustes

[English](../map.md) · Español

El mapa muestra tus datos sobre una imagen de fondo, con el estilo que
prefieras, y con filtros para esconder lo que te estorba.

## Imágenes de fondo

En Capas → Añadir tienes OpenStreetMap Carto, Esri World Imagery e
**Imágenes para esta zona…**, que lista las fotos aéreas y los mapas que
cubren el centro del mapa, empezando por los mejores. Puedes apilar varias
capas de imágenes, cada una con su propia opacidad.

- **Orden.** Pasa el puntero por una capa de imágenes y usa sus flechas
  para subirla o bajarla. Para alternar entre imágenes (una antigua y una
  reciente), **Rotar las capas de imágenes** en la paleta de comandos pasa
  la de arriba debajo de las demás. Con Atajos como JOSM, es la tecla a la
  izquierda del 1.
- **Mapas hechos con datos de OSM** (OpenStreetMap Carto y similares).
  Donde tienes datos descargados se ven atenuados, para que tus datos
  destaquen sobre las mismas calles y nombres. Las fotos aéreas se ven tal
  cual. Si no lo quieres, desactiva **Vista > Atenuar los mapas de OSM bajo
  los datos** (también en la pestaña Vista). En la pestaña Vista,
  **Intensidad** ajusta cuánto se atenúan (de 10 a 90 %).
- **Desfase.** Si una imagen no cuadra con los datos, haz clic en su capa
  para moverla. El botón de las personas te muestra los desfases que otros
  mapeadores midieron cerca.
- **Claves.** Mapbox Satellite, Thunderforest, Bing Maps Aerial y Azure Maps
  necesitan tu propia clave, que se pone en Ajustes > Servicios > Claves
  de imágenes.
- **Desde una dirección…** añade imágenes propias (el vuelo de un dron, la
  ortofoto de tu ciudad) a partir de una dirección de teselas o WMS.
- **Más cerca de lo que llega la imagen.** Donde una capa no tiene
  imagen al zoom en el que estás, se muestra ampliada la del zoom más
  cercano que sí la tiene.

Usa solo imágenes que permitan mapear para OSM.

## Vista y filtros

En la pestaña **Vista** (el icono del ojo, a la izquierda) decides qué se
ve.
- Los filtros ocultan o atenúan lo que coincide con una consulta
  (`building`, `-name`, `modified`).
- Los filtros rápidos muestran solo una cosa (edificios, calles, **Solo
  cambios**, **Solo fixme**…).
- Puedes ocultar niveles (por ejemplo, el metro bajo tierra).
- También activas **Iconos en los puntos**, las flechas de sentido único y
  el sombreado de las zonas que no has descargado.
- Una vía seleccionada muestra con flechas el sentido en que está dibujada,
  que es al que se refieren `forward` y `backward`, también en las calles de
  doble sentido. Las flechas de sentido único dicen por dónde va el tráfico.
- Una vía cerrada seleccionada (un edificio, un área) marca con un
  cuadradito cada esquina de exactamente 90°, como las deja Ortogonalizar
  (con el margen del centímetro al que se guardan las coordenadas). Se
  desactiva en Vista con **Mostrar los ángulos rectos de la vía
  seleccionada**.
- Un punto con dirección (`direction`, `camera:direction`,
  `light:direction`…) muestra hacia dónde mira con un cono bajo su icono, o
  un abanico si es un rango como `0-90`. Una señal de stop con `forward`
  en su vía es para el tráfico que va en el sentido en que está dibujada,
  así que su cono mira hacia ese tráfico, hacia atrás por la vía (con
  `backward`, al revés).
- Para indicar la dirección, el campo del panel tiene una brújula (haz clic
  o arrastra; con Shift va de 45 en 45°) y un botón de mira. Con él haces
  clic en el mapa hacia donde mira el punto, y su cono sigue al puntero.

Vista → Wireframe muestra solo la geometría, sin estilo, y vuelve al estilo
normal. Cuando alejas el mapa, lo más pequeño deja de dibujarse; una nota
abajo a la izquierda te dice qué se ocultó. Los puntos siguen a la vista
donde hay pocos alrededor, para que una zona tranquila no parezca vacía, y
en modo enfocado lo enfocado se ve a cualquier zoom.

![La pestaña Vista, lo que se muestra en el mapa, los iconos por tipo, los niveles y los filtros rápidos](images/map-view-tab.jpg)

## Estilos y ajustes

- **Ajustes** (Ctrl+, / ⌘,). En Ajustes > General eliges el tema oscuro o
  claro y el idioma (con **Ayúdanos a traducir Mapache**, debajo de los
  idiomas, ves cómo traducir Mapache al tuyo), y si quieres ver la etiqueta azul
  que aparece arriba en el mapa y explica qué hacer en cada modo (dibujar,
  el modo edificios, la herramienta de un módulo). En Ajustes > Teclado y ratón eliges
  qué hacen arrastrar y los dos dedos, y cambias los **atajos** (haz clic en
  uno y pulsa las teclas nuevas; con **Atajos como** Mapache o JOSM partes
  de las teclas de JOSM si estás acostumbrado a ellas). Tu cuenta de OSM
  está en Ajustes > Servicios.
- En Ajustes → Mapa eliges el estilo del mapa (Oscuro, Claro, Wireframe o un
  archivo MapCSS), el fondo con el que se abre la app e **Iconos de puntos**, para
  cambiar o quitar el icono de algunos puntos.
- **Obtener estilos de JOSM…** (Ajustes → Mapa) instala estilos de mapa de
  JOSM encima del estilo principal. En **Capas de estilo** los activas,
  desactivas y ordenas.
