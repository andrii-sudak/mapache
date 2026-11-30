<p align="center">
  <img src="logo/mapache_logo_round.png" alt="Logo de Mapache, un mapache con anteojos" width="140">
</p>

# Mapache

[English](README.md) · Español

Un editor de OpenStreetMap para escritorio que facilita la edición de OSM,
con especial cuidado en la calidad de los datos y en la experiencia de uso.

**[Descarga Mapache para macOS, Windows y Linux](https://github.com/oxcar/mapache/releases)** · [Guía de usuario](docs/guide/es/README.md)

**Beta**. Mapache ya funciona, pero todavía tiene detalles por pulir. Si
algo falla o se te ocurre una mejora, cuéntamelo en un
[issue](https://github.com/oxcar/mapache/issues).

![Madrid](docs/images/madrid.webp)

![Mapache, un cruce dibujado carril a carril, con las aceras y los carriles de la calle seleccionada](docs/images/mapache.webp)

## Por qué Mapache

- **Un editor moderno y rápido.** Nativo y acelerado por GPU, con tema
  oscuro o claro, en español y en inglés. Con ⌘K encuentras cualquiera de
  los 1700 preajustes de iD, una etiqueta o un comando, y cualquier paso se
  puede deshacer.

  ![El tema claro](docs/images/light.webp)

- **Abre archivos grandes.** Archivos `.osm`, `.osm.bz2` y `.osm.pbf`,
  incluso extractos de países pequeños, y sigue fluido mientras editas.
- **Detecta los errores antes de que lleguen a OSM.** Las comprobaciones
  se hacen mientras editas, y muchas se arreglan con un clic. Antes de
  subir ves cada cambio en el mapa, y los conflictos los resuelves tú.
  Puedes añadir las reglas de JOSM o crear las tuyas sin escribir MapCSS.
- **Mapea los detalles.** Calles carril a carril, aceras y cruces
  peatonales, restricciones de giro, edificios en 3D, horarios de apertura
  como un calendario semanal y rutas de autobús. Cada módulo está
  desactivado hasta que lo activas.
- **Tu ciudad en 3D.** Recorre los datos de OSM sobre el terreno real y
  expórtalos.

  ![La vista 3D, la Basílica del Pilar en Zaragoza, a partir de datos de OpenStreetMap](docs/images/pilar-3d.webp)

  ![La vista 3D, Akihabara, Tokio, a partir de datos de OpenStreetMap](docs/images/tokyo-3d.webp)

- **Te muestra dónde faltan datos.** Sombrea el mapa según lo completos que
  están los datos y te señala los lugares que aún hay que mapear.
- **Puedes probarlo sin miedo.** Empieza en el servidor de desarrollo de
  OSM, y nada llega a openstreetmap.org hasta que cambias.
- **Mapea codo con codo con un agente de IA.** Mapache es un servidor MCP.
  En cuanto le des permiso, un agente de IA ve lo mismo que tú, el mapa,
  tu selección y sus problemas. Pregúntale por qué la ruta de autobús
  seleccionada tiene huecos, qué falla en este cruce o qué tiendas de la
  pantalla no tienen horario, para revisarlas en tu próximo paseo. Si
  edita algo, nunca lo sube. Tú lo revisas todo y decides. [Cómo
  conectar uno](docs/guide/es/automation.md#agentes-de-ia-mcp).
- **Automatízalo todo.** Cada operación es una acción que puedes lanzar
  desde la línea de comandos o desde tus propios scripts. Los enlaces
  «Editar en JOSM» se abren en Mapache.

## Descarga

Descarga Mapache para macOS, Windows o Linux desde la página de
[versiones (Releases)](https://github.com/oxcar/mapache/releases). En [Cómo
empezar](docs/guide/es/getting-started.md) encontrarás los primeros pasos.

## Documentación

- La [guía de usuario](docs/guide/es/README.md) explica cómo empezar,
  editar, los preajustes, el mapa, cómo revisar y subir cambios, los módulos
  y la automatización, e incluye una referencia de todas las acciones y
  herramientas MCP.

## Issues y pull requests

Los issues son bienvenidos, tanto para avisar de errores (con los pasos para
reproducirlos y, si puedes, los datos) como para proponer ideas. No puedo
garantizar que revise los pull requests, así que, antes de ponerte a
trabajar en un cambio, abre un issue y cuenta qué te gustaría hacer, para ver
si encaja con el proyecto ([CONTRIBUTING.md](CONTRIBUTING.md)).

## Licencia

Mapache es software libre. Puedes redistribuirlo y/o modificarlo bajo los
términos de la [Licencia Pública General de GNU](LICENSE), versión 3 o (a tu
elección) cualquier versión posterior. Las tipografías, los iconos, los
preajustes y lo que se descarga de otros servicios tienen sus propias
licencias, que encontrarás en [THIRD_PARTY.md](THIRD_PARTY.md). Datos del mapa ©
colaboradores de OpenStreetMap (ODbL).
