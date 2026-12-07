# Carriles (módulo)

[English](../../modules/lanes.md) · Español

Dibuja y etiqueta los carriles de una calle desde un esquema cenital:
número de carriles por sentido, flechas de giro, carriles bus y bici, y
estacionamiento. Actívalo en **Ajustes → Módulos**; al seleccionar una
calle aparecerá el panel **Carriles** en la barra lateral derecha.

![Una calle seleccionada: el panel Carriles con sus carriles por sentido y el mapa dibujándolos uno a uno, con carriles bus y flechas de giro](../images/lanes.jpg)

## En el panel Carriles

El esquema muestra la calle mirando en el sentido en que está dibujada
(el que indican sus flechas en el mapa):

- **Número de carriles**: haz clic en las flechas laterales, arrastra el
  número horizontalmente o haz doble clic para escribirlo. Marca
  **Carril central de giro** para añadir un carril central compartido
  (`lanes:both_ways=1` con `turn:lanes:both_ways=left`, o `right` donde
  se circula por la izquierda). Las calles sin etiquetas de carriles
  muestran **sin indicar** hasta que asignas un número (`0` escribe
  `lanes=0` para una calle sin marcas de carril).
- **Atributos por carril**: **haz clic en un carril** para editar sus
  flechas de giro, marcarlo como carril bus, indicar qué otros vehículos
  pueden usarlo, fijar su anchura o permitir cambios de carril **A la
  izquierda** o **A la derecha**. Haz clic en **Toda la vía** (o de
  nuevo en el carril) para volver a los campos de la calle completa.
- **Línea central y ubicación**: elige la **Línea central** en calles de
  doble sentido y **La vía va por** (`placement`) para alinear la línea
  central con los tramos contiguos.
- **Carriles bici y estacionamiento**: para cada lado, elige ninguno,
  carril bici pintado o carril bici segregado; configura el
  estacionamiento (en carril, en apartadero, a medias en el bordillo o
  sobre el bordillo), la orientación y las restricciones.
- **Cambiar carriles desde aquí**: divide la calle donde haces clic para
  que el tramo siguiente tenga sus propios carriles.
- **Ajustar bordillos a los bordes de la calle**: alinea los nodos
  `barrier=kerb` de los pasos peatonales de la calle con los bordes
  exteriores de los carriles dibujados.

El panel escribe las etiquetas estándar de OSM (`lanes`,
`lanes:forward|backward`, `turn:lanes`, `bus:lanes`,
`cycleway:left|right` y `parking:*`) y lee todas las variantes
habituales.

## Conexiones de carriles

Selecciona el nodo de una intersección donde confluyen calles con
carriles para abrir **Conexiones de carriles**, un diagrama con los
carriles numerados de cada acceso. Haz clic en la calle de entrada,
elige uno de sus carriles y después haz clic en los carriles de salida a
los que conecta; cada clic adicional alterna entre conectado, conectado
con cambio de carril y sin conexión. Esto escribe una relación
`type=connectivity`. Las calles deben terminar en la intersección: pulsa
**Dividir las calles aquí** para dividir cualquier vía que la atraviese.

## En el mapa

- **Dibujo de carriles (`V`)**: **Vista → Calles con sus carriles**
  (activado por defecto) dibuja las calles etiquetadas con su anchura
  real al acercarte, con marcas viales, flechas de giro, carriles bus en
  rojo, carriles bici en verde y geometría de intersecciones. Los
  carriles rectos muestran su flecha antes del final; los de giro la
  repiten aproximadamente cada 50 m (configurable) para ver dónde
  empieza el carril de giro. **Vista → Pasos de cebra** pinta encima los
  pasos peatonales marcados.
- **Líneas de detención**: se dibujan donde los carriles entran en una
  intersección, y en semáforos, señales de stop o ceda el paso mapeados
  antes de ella (discontinua para ceda el paso). Mapache deduce a qué
  sentido de tráfico aplica la señal a partir de `direction` o
  `traffic_signals:direction`; si no existen, usa el sentido único de la
  vía o el sentido hacia una única intersección cercana. Si el sentido
  es ambiguo, no dibuja la línea.
- **Opacidad y atajo rápido**: ajusta **Opacidad** (del 20 al 100 %)
  para ver debajo las marcas de la ortofoto o seleccionar elementos bajo
  los carriles. Pulsa `V` (o ejecuta **Calles con sus carriles:
  mostrar/ocultar** en `Ctrl+K` / `⌘K`; personalizable en **Ajustes →
  Teclado y ratón**) para alternar la capa.

## Comprobaciones del validador

El módulo de carriles comprueba:

- Recuentos incoherentes en `turn:lanes`, `bus:lanes` o etiquetas de
  acceso por carril.
- Sumas de carriles por sentido que no coinciden con `lanes`.
- Valores desconocidos en flechas de giro.
- Claves direccionales usadas en vías de sentido único, o `turn:lanes`
  sin dirección en vías de doble sentido.
- Nodos de bordillo desalineados en pasos peatonales (con corrección de
  un clic para ajustarlos a los bordes de la calle).
- Etiquetas antiguas `parking:lane` (con migración de un clic a
  `parking:*`) y orientación de estacionamiento sin estacionamiento.

## Ajustes

> [!TIP]
> La circulación por la derecha o por la izquierda se detecta
> automáticamente según el país, con prioridad para la etiqueta
> `driving_side` de cada calle. Puedes fijar un lado de circulación
> global en **Ajustes → Módulos → Carriles**.

En **Ajustes → Módulos → Carriles** también puedes configurar:

- **Distancia de detalle** (**Más cerca**, **Normal** o **Más lejos**;
  más lejos muestra más calles con carriles al alejar el mapa, a cambio
  de mayor trabajo de dibujo).
- **Repetición de flechas de giro** (activar/desactivar y distancia, de
  20 a 200 m).
- **Líneas de detención en tramo** junto a semáforos, stop y ceda el
  paso (las líneas de entrada a intersecciones siempre se dibujan).
- **Colores de carriles bus y bici**, para adaptarlos a la señalización
  local.
