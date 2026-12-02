# Edificios (módulo)

[English](../../modules/buildings.md) · Español

Con este módulo editas las etiquetas 3D de los edificios (Simple 3D
Buildings) viéndolos de lado, los divides en partes y los ves en 3D.
Actívalo en Ajustes → Módulos → Edificios.

## El panel del edificio

Selecciona un edificio (`building=*`) o una parte de edificio
(`building:part=*`) y el panel te lo muestra de perfil, con sus plantas,
su tejado y su altura. Ahí mismo puedes arrastrar su parte de arriba, el
alero y el punto donde empieza. Debajo están sus etiquetas 3D.

- Las plantas (con − y +), la altura y las plantas bajo tierra.
- La forma del tejado, que eliges entre dibujos de todos los `roof:shape`
  documentados, y también las plantas del tejado, su altura o su ángulo, y
  hacia dónde mira o en qué dirección va.
- Dónde empieza una parte (`building:min_level`, `min_height`).
- Los colores y los materiales de las paredes y del tejado.

Si seleccionas varios, el valor que pongas se aplica a todos. Un edificio
muestra la lista de sus partes, y una parte te dice a qué edificio
pertenece.

![Un edificio seleccionado, visto de lado con sus plantas y su altura, y las formas de tejado para elegir](../images/buildings.jpg)

## Partes y ayudas para dibujar

Estas herramientas están en el panel del edificio (y también en Ctrl+K / ⌘K).

- **Dividir en partes**. Haz clic dentro de un edificio para cortarlo en
  dos (con ⇧, lo corta a lo largo de su lado largo). También puedes
  cortarlo dibujando una línea que lo atraviese (**Dividir en partes por
  una línea**).
- **Crear una parte con su contorno**, **Añadir una parte redonda** (una
  torre, por ejemplo), **Unir partes** y **Crear partes con lo que queda**.
- **Altura según sus partes** y **Mismas etiquetas 3D que el primero**.
  Con **Pegar sus etiquetas 3D**, haz clic en otros para darles las del
  seleccionado. **Agrupar en una relación de edificio** sirve para las
  partes que quedan fuera del contorno.
- **Dividir en N casas** corta una manzana en casas iguales que comparten
  paredes.
- **A escuadra con la calle** gira los edificios seleccionados para
  alinearlos con la calle más cercana.

En el modo edificios (B), las dos primeras esquinas se enganchan
a la esquina o a la pared de un edificio vecino y la comparten. Así, una
casa nueva queda pegada a la de al lado.
Para ampliar un edificio (un anexo, una forma en L), pon las dos
esquinas en su pared y mantén pulsado Alt (⌥) en el último clic. Sigue
siendo un solo edificio (si es hacia dentro, se recorta un entrante).
En una pared que comparten dos edificios, se amplía el seleccionado.

## Vista 3D

![Edificios con sus partes y tejados en la vista 3D, junto al Ebro](../images/buildings-3d.jpg)

El cubo de la barra superior (o Ctrl+K / ⌘K → "Vista 3D") abre la
[vista 3D](3d-view.md). Ahí ves los edificios que rodean la selección
como sólidos, con sus tejados y sus partes, en modo **Sombreado**,
**Color** o **Wireframe**. Arrastra para girar, arrastra con el botón
derecho para moverte y usa la rueda para acercar o alejar. Con un clic
seleccionas.

Las comprobaciones avisan de alturas que no cuadran con sus plantas, de
partes que no están dentro de ningún edificio, de formas de tejado mal
escritas y de partes que dejan huecos en 3D.
