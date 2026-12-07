# Cómo empezar

[English](../getting-started.md) · Español

Mapache está en beta. Ya funciona, pero todavía tiene detalles por pulir.
Si algo falla, cuéntamelo en un
[issue](https://github.com/oxcar/mapache/issues). Y no te preocupes al
probarlo, porque al empezar trabaja con el servidor de desarrollo de OSM y
no tocas datos reales.

## Descarga

Descarga Mapache desde la página de
[versiones (Releases)](https://github.com/oxcar/mapache/releases). Elige el
archivo de tu sistema y tu procesador, ya sea macOS (Apple silicon o Intel),
Windows o Linux (x86_64, o arm64 si tu procesador es ARM). Cada descarga
incluye las licencias de todo lo que usa Mapache
(`THIRD-PARTY-LICENSES.txt`; dentro de la app, en Ayuda → Licencias de
terceros).

- **macOS**. Descomprime `Mapache-macos-arm64.zip` (Apple silicon) o
  `Mapache-macos-x86_64.zip` (Intel) y mueve Mapache a la carpeta
  Aplicaciones. La primera vez, macOS puede negarse a
  abrirlo. En ese caso, ve a Ajustes del Sistema → Privacidad y seguridad y haz
  clic en **Abrir igualmente** (en versiones anteriores de macOS, haz clic
  derecho en la app y elige Abrir).
- **Windows**. Descomprime `mapache-windows-x86_64.zip` (o la versión
  `-arm64` si tu equipo es ARM) y abre `mapache.exe`. Si Windows SmartScreen
  lo bloquea, haz clic en **Más información → Ejecutar de todas formas**.
- **Linux**. Descomprime `mapache-linux-x86_64.tar.gz` (o la versión `-arm64`
  si tu equipo es ARM) y ejecuta `mapache`. Necesita glibc 2.35 o posterior,
  es decir, Ubuntu 22.04, Debian 12 o una versión más nueva. En un sistema
  más antiguo, compílalo desde el código fuente.

## Primeros pasos

Al abrir Mapache, la **ventana de inicio** te ofrece por dónde seguir. Si una
sesión se cerró de golpe, ahí están sus ediciones sin guardar para
recuperarlas o descartarlas. Con **Seguir donde lo dejaste** vuelves a abrir
tus archivos y a descargar las mismas zonas, con datos frescos, las
imágenes de fondo y la vista. También tienes tus archivos y sesiones
recientes, tus descargas recientes (un clic las vuelve a descargar y te
lleva a su zona) y un consejo. Cada servidor tiene los suyos. La primera
vez que abres una versión nueva te cuenta las novedades, y te avisa
mientras lo que subes va al servidor de desarrollo (o, en el modo de otro
mapa, adónde va). Se cierra en cuanto empiezas a trabajar. La vuelves a abrir
desde Ayuda > Ventana de inicio, y la desactivas en Ajustes > General > Al
abrir o con su propia casilla. Aun así, si hay ediciones sin guardar para
recuperar, Mapache te las ofrece.

También puede avisarte cuando haya una versión nueva. Viene desactivado, y
lo activas en Ajustes > General > Actualizaciones o con **Avisarme de
versiones nuevas**, arriba en la ventana de inicio. Entonces Mapache le
pregunta a GitHub cada vez que se abre, en la ventana de inicio (y de nuevo
6 horas después, si sigue abierto y abres esa ventana desde el menú Ayuda), y
solo envía su versión. Si hay una más nueva, verás un enlace junto a la
tuya.

1. **Abre datos**. Con Archivo → Abrir (Ctrl+O / ⌘O) puedes abrir archivos `.osm`,
   `.osm.bz2` y `.osm.pbf`. También puedes usar **Descargar área… (D)**,
   arrastrar un rectángulo sobre el mapa y pulsar Enter para descargarlo.
2. **Edita**. Selecciona, dibuja y etiqueta (ver [Edición](editing.md) y
   [Preajustes y etiquetas](presets-and-tags.md)).
3. **Revisa y sube tus cambios**. Añade tu cuenta e inicia sesión en Ajustes >
   Servicios, revisa lo que cambiaste y súbelo (ver
   [Comprobar y subir](checking-and-uploading.md)).

Mapache empieza conectado al *servidor de desarrollo* de OSM, un entorno de
pruebas que solo tiene datos de ejemplo, así que nada de lo que hagas ahí
llega a OpenStreetMap. Para trabajar con los datos reales de tu zona, añade
tu cuenta de openstreetmap.org en Ajustes > Servicios y elígela.

## Cuando algo falla

Los problemas aparecen en la barra de estado, abajo de la ventana, hasta que
otro mensaje los reemplaza. Mapache también los anota en su registro, con la
hora y, si un servidor no respondió, la dirección que pidió y el error tal
como llegó. El icono del extremo izquierdo de la barra de estado abre el
registro en una ventana, con lo más reciente al final, **Copiar** y
**Mostrar en la carpeta** (es `mapache.log`, en la carpeta de ajustes de
Mapache). Las claves y los tokens de las direcciones no se anotan, así que
puedes pegarlo en un reporte de problema.
