# Edificios (módulo)

[English](../../modules/buildings.md) · Español

Edita las etiquetas 3D de los edificios (*Simple 3D Buildings*) desde un
perfil lateral interactivo, divídelos en partes y previsualízalos en 3D.
Activa el módulo en **Ajustes → Módulos → Edificios**.

En el esquema *Simple 3D Buildings*, el contorno del edificio
(`building=*`) define la huella y la altura total, mientras que las
áreas opcionales `building:part=*` en su interior describen volúmenes
con distinta altura, forma de tejado o material.

## El panel del edificio

Selecciona un edificio (`building=*`) o una parte de edificio
(`building:part=*`) para ver su perfil lateral —plantas, tejado y altura
total— en el panel derecho. Arrastra directamente la parte superior, el
alero o la base en el dibujo, o edita sus etiquetas 3D debajo:

- **Plantas y altura**: plantas sobre rasante (`−` y `+`), altura en
  metros y plantas bajo tierra.
- **Tejado**: elige entre dibujos de cada `roof:shape` documentado, fija
  las plantas, altura o ángulo del tejado y define su orientación o
  dirección.
- **Partes elevadas o voladizos**: indica a qué nivel empieza una parte
  (`building:min_level`, `min_height`).
- **Aspecto**: colores y materiales de fachada y tejado.

Si seleccionas varios edificios o partes, los cambios se aplican a todos.
Un edificio lista sus partes y cada parte enlaza con su edificio.

![Un edificio seleccionado: perfil lateral con sus plantas y altura, y las formas de tejado para elegir](../images/buildings.jpg)

## Partes y herramientas de dibujo

Disponibles en el panel del edificio y en `Ctrl+K` / `⌘K`:

- **Dividir en partes**: haz clic dentro de un edificio para cortarlo en
  dos transversalmente (mantén `Mayús` para cortar en paralelo al lado
  mayor). También puedes dibujar una línea que lo atraviese y usar
  **Dividir en partes por una línea**.
- **Partes de edificio**: **Crear una parte con su contorno** duplica el
  contorno como base `building:part=yes`; **Añadir una parte redonda**
  inserta una torre o columna circular; **Unir partes** combina partes
  contiguas en una sola; **Crear partes con lo que queda** rellena las
  zonas del contorno sin cubrir para que no falte volumen en 3D.
- **Copiar y organizar**: **Altura según sus partes** ajusta la altura y
  plantas del contorno a su parte más alta; **Mismas etiquetas 3D que el
  primero** copia las etiquetas 3D del primer objeto seleccionado en el
  resto; **Pegar sus etiquetas 3D** permite hacer clic en otros
  edificios o partes para copiarles las del seleccionado; **Agrupar en
  una relación de edificio** crea una relación `type=building` cuando
  hay partes fuera del contorno.
- **Dividir en N casas**: divide una manzana de viviendas adosadas en
  casas iguales que comparten medianeras.
- **A escuadra con la calle**: gira los edificios seleccionados para
  alinearlos con la calle más cercana.

> [!TIP]
> En el modo edificios (`B`), las dos primeras esquinas se enganchan a
> la esquina o fachada de un edificio vecino compartiendo sus nodos, de
> modo que las casas contiguas quedan unidas con precisión. Para ampliar
> un edificio existente (un anexo o una planta en L), coloca las dos
> primeras esquinas sobre su muro y mantén `Alt` (`⌥`) en el último
> clic: seguirá siendo un solo edificio (hacia dentro recorta un
> entrante). En una medianera compartida, se amplía el edificio
> seleccionado.

## Vista 3D

![Edificios con sus partes y tejados en la vista 3D, junto al Ebro](../images/buildings-3d.jpg)

Haz clic en el icono del cubo en la barra superior (o ejecuta
`Ctrl+K` / `⌘K` → **Vista 3D**) para abrir la [vista 3D](3d-view.md) con
los edificios alrededor de tu selección en modo **Sombreado**, **Color**
o **Wireframe**. Arrastra para orbitar, arrastra con el botón derecho
para desplazarte, usa la rueda para hacer zoom y haz clic en cualquier
edificio o parte para seleccionarlo.

## Comprobaciones del validador

El módulo de edificios detecta alturas incoherentes con el número de
plantas, áreas `building:part` fuera de cualquier edificio, formas de
tejado mal escritas o desconocidas, colores o materiales no válidos y
partes incompletas que dejan huecos en 3D.
