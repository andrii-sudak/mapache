# El mapa, sus imágenes, estilos y ajustes

[English](../map.md) · Español

El mapa muestra tus datos sobre una imagen de fondo, con el estilo que
prefieras, y con filtros para esconder lo que te estorba.

## Imágenes de fondo

En Capas → Añadir tienes OpenStreetMap Carto, Esri World Imagery e
**Imágenes para esta zona…**, que lista las fotos aéreas y los mapas que
cubren el centro del mapa, empezando por los mejores. Puedes apilar varias
capas de imágenes, cada una con su propia opacidad.

- **Desfase.** Si una imagen no cuadra con los datos, haz clic en su capa
  para moverla. El botón de las personas te muestra los desfases que otros
  mapeadores midieron cerca.
- **Claves.** Mapbox Satellite, Thunderforest, Bing Maps Aerial y Azure Maps
  necesitan tu propia clave, que se pone en Ajustes → Mapa → Claves de
  imágenes.
- **Desde una dirección…** añade imágenes propias (el vuelo de un dron, la
  ortofoto de tu ciudad) a partir de una dirección de teselas o WMS.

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

Vista → Wireframe muestra solo la geometría, sin estilo, y vuelve al estilo
normal. Cuando alejas el mapa, lo más pequeño deja de dibujarse; una nota
abajo a la izquierda te dice qué se ocultó.

![La pestaña Vista, lo que se muestra en el mapa, los iconos por tipo, los niveles y los filtros rápidos](images/map-view-tab.jpg)

## Estilos y ajustes

- **Ajustes** (Ctrl+, / ⌘,). En Ajustes → Interfaz eliges el tema oscuro o claro y el
  idioma (inglés o español). También están los **atajos** (haz clic en uno y
  pulsa las teclas nuevas; con **Atajos como** Mapache o JOSM partes de las
  teclas de JOSM si estás acostumbrado a ellas) y tu cuenta de OSM.
- En Ajustes → Mapa eliges el estilo del mapa (Oscuro, Claro, Wireframe o un
  archivo MapCSS), el fondo con el que se abre la app e **Iconos de puntos**, para
  cambiar o quitar el icono de algunos puntos.
- **Obtener estilos de JOSM…** (Ajustes → Mapa) instala estilos de mapa de
  JOSM encima del estilo principal. En **Capas de estilo** los activas,
  desactivas y ordenas.
