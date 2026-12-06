# Vista 3D (módulo)

[English](../../modules/3d-view.md) · Español

Mira en 3D los datos que tienes alrededor. Así revisas de un vistazo
alturas, tejados, anchuras y puentes. Actívala en Ajustes → Módulos →
Vista 3D y ábrela con Ctrl+K / ⌘K → "Vista 3D". Es la misma ventana que abre el
módulo [Edificios](buildings.md).

![La vista 3D en modo Color, la Basílica del Pilar de Zaragoza con sus torres y cúpulas, las calles de alrededor y el Ebro](../images/3d-view.jpg)

## Qué muestra

La vista muestra los datos de la capa activa alrededor del punto al que
mira, 1 km por defecto. En el menú de distancia, junto a **Capas**, puedes
elegir entre 500 m y 3 km; para ver más lejos hace falta una GPU mejor.
Con el menú **Capas** activas o desactivas Suelo, Agua, Calles, Vías de
tren, Barreras, Edificios (con tejados y partes si el módulo Edificios
está activo), Árboles y Lugares.

- **Imagen en el suelo** pone debajo las imágenes del mapa.
- **Relieve** coloca todo a la altura del terreno. Viene desactivado
  porque necesita descargar datos. En España, **España: MDT del IGN** usa
  el modelo del IGN, más detallado y del terreno desnudo, sin edificios ni
  árboles.
- **Bajo tierra** muestra los túneles y las plantas subterráneas.
- **Mostrar supuestos** pinta de naranja lo que se dibuja con un valor
  habitual porque falta el dato, como la altura de un edificio o de un
  árbol, la anchura de una calle o la capa de un puente. Así ves lo que aún falta
  mapear.

La vista solo lee, así que esos valores habituales nunca se escriben en
tus datos.

## Moverte por la escena

Arrastra para girar la escena y arrastra con el botón derecho (o con ⇧)
para moverla. La rueda acerca o aleja, y F encuadra la selección.

- **Seleccionar** (activado por defecto). Al pasar el puntero por algo ves
  su nombre, y con un clic lo seleccionas.
- **Seguir al mapa** mueve juntos la vista y el mapa 2D: si mueves el
  mapa, la vista va a su centro, y si caminas o mueves la vista, el mapa
  la sigue.
- **Pasear** pone tus ojos a 1,7 m del suelo. Arrastra para mirar
  alrededor y usa W A S D para moverte (con ⇧, más rápido).

Puedes verla en modo **Sombreado**, **Color** o **Wireframe**.

## La ventana y la exportación

El botón de maximizar de su barra de título hace que ocupe toda la
ventana de Mapache. **Ventana propia** la pasa a una ventana aparte, por
ejemplo para llevarla a otra pantalla; ahí tienes además **Pantalla
completa** y **A la ventana principal**.

**Exportar…** guarda lo que muestra la vista en un archivo `.glb` (glTF)
u `.obj`, para abrirlo en programas 3D.
