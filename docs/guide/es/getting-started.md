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
  Aplicaciones. La primera vez, macOS puede negarse a abrirlo porque no viene
  de la App Store. En ese caso, ve a Ajustes del Sistema → Privacidad y seguridad y haz
  clic en **Abrir igualmente** (en versiones anteriores de macOS, haz clic
  derecho en la app y elige Abrir).
- **Windows**. Descomprime `mapache-windows-x86_64.zip` (o la versión
  `-arm64` si tu equipo es ARM) y abre `mapache.exe`. Si Windows SmartScreen
  lo bloquea, haz clic en **Más información → Ejecutar de todas formas**.
- **Linux**. Descomprime `mapache-linux-x86_64.tar.gz` (o la versión `-arm64`
  si tu equipo es ARM) y ejecuta `mapache`.

## Primeros pasos

1. **Abre datos**. Con Archivo → Abrir (⌘O) puedes abrir archivos `.osm`,
   `.osm.bz2` y `.osm.pbf`. También puedes usar **Descargar área… (D)**,
   arrastrar un rectángulo sobre el mapa y pulsar Enter para descargarlo.
2. **Edita**. Selecciona, dibuja y etiqueta (ver [Edición](editing.md) y
   [Preajustes y etiquetas](presets-and-tags.md)).
3. **Revisa y sube tus cambios**. Inicia sesión en Ajustes → Cuenta, revisa
   lo que cambiaste y súbelo (ver [Comprobar y subir](checking-and-uploading.md)).

Mapache empieza conectado al *servidor de desarrollo* de OSM, un entorno de
pruebas que solo tiene datos de ejemplo, así que nada de lo que hagas ahí
llega a OpenStreetMap. Para trabajar con los datos reales de tu zona, elige
openstreetmap.org en Ajustes → Cuenta.
