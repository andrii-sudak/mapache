# Carriles (módulo)

[English](../../modules/lanes.md) · Español

Dibuja y etiqueta los carriles de una calle tal como los ves desde arriba, con
cuántos hay en cada sentido, sus flechas de giro, los carriles bus y bici,
y el estacionamiento. Actívalo en Ajustes → Módulos. Después, al
seleccionar una calle, el panel de propiedades muestra **Carriles**.

![Una calle seleccionada, el panel Carriles con sus carriles en cada sentido, y el mapa dibujándolos uno a uno, con carriles bus y flechas de giro](../images/lanes.jpg)

## En el panel Carriles

El panel dibuja la calle vista en el sentido de la vía, el que marcan sus
flechas en el mapa.

- Para indicar cuántos carriles hay en cada sentido, haz clic en las
  flechas a los lados del número, arrástralo hacia los lados o haz doble
  clic para escribirlo. Una casilla añade un carril central de giro
  (`lanes:both_ways=1` y `turn:lanes:both_ways=left`, o `right` donde se
  circula por la izquierda). Si la calle no tiene etiquetas de carriles,
  verás **sin indicar** hasta que le pongas un número (0 es `lanes=0`,
  una calle sin carriles marcados).
- **Haz clic en un carril** para darle flechas de giro, convertirlo en
  carril bus, indicar quién más puede usarlo o fijar su anchura. También
  puedes indicar si se puede salir de él para cambiar de carril (**A la
  izquierda** o **A la derecha**). Con **Toda la vía**, o con un segundo
  clic, vuelves a los campos de la calle entera.
- **Línea central**, en las calles de doble sentido, y **La vía va por**,
  que indica en qué parte de la calle está dibujada la vía (`placement`).
- **Carriles bici y estacionamiento** de cada lado. La bici puede no tener
  nada, tener un carril o una ciclovía separada. El estacionamiento puede
  estar en un carril, en una bahía o en la acera; además, indicas cómo se
  colocan los vehículos y qué restricciones tiene.
- **Cambiar carriles desde aquí** corta la calle donde haces clic. Así, el
  tramo siguiente puede tener sus propios carriles.
- **Ajustar bordillos a los bordes** lleva los bordillos de los cruces
  peatonales de la calle a los bordes de la calzada tal como está dibujada.

El módulo escribe `lanes`, `lanes:forward|backward`, `turn:lanes`,
`bus:lanes`, `cycleway:left|right` y las claves de estacionamiento. Al
leer, entiende todas las formas habituales de etiquetarlos.

## Conexiones de carriles

Si seleccionas el nodo de una intersección donde se juntan calles con
carriles, el panel muestra **Conexiones de carriles**, un dibujo de la
intersección con los carriles de cada calle numerados. Haz clic primero en
la calle por la que llegas, luego en uno de sus carriles y después en los
carriles a los que lleva. Cada clic más en un carril va pasando por
conectado, conectado con cambio de carril y no conectado. Con eso, Mapache
escribe una relación `type=connectivity`.

Las calles tienen que terminar en la intersección. Si alguna la atraviesa,
**Dividir las calles aquí** la divide en ese punto.

## En el mapa

Vista → Calles con sus carriles (activado por defecto) dibuja, cuando te
acercas, las calles que tienen los carriles etiquetados. Las verás tan
anchas como sus carriles, con sus marcas viales y sus flechas de giro, los
carriles bus en rojo, los carriles bici en verde y bien encajadas en sus
intersecciones. Un carril que sigue recto lleva su flecha antes del final
de la calle, y uno que gira la repite cada 50 m más o menos a lo largo de
ella (puedes cambiar la distancia en los ajustes), para que veas dónde
empieza el carril de giro. Vista → Pasos de
cebra pinta encima los pasos de peatones marcados. Las líneas de detención van donde los carriles entran en una
intersección, y también en un semáforo, un stop o un ceda el paso
mapeados en la calle antes de ella (discontinua si es ceda el paso). Cruzan
los carriles del tráfico al que se aplican, según su `direction` o
`traffic_signals:direction`. Si no lo dice, en una calle de sentido único
se usa su sentido, y en una de doble sentido el que va hacia una
intersección cercana por un solo lado. Si no se puede saber, no se dibuja. Debajo, **Opacidad** (de 20 a 100 %) deja ver las marcas de la
imagen a través de los carriles, para alinearlos con ellas o para hacer
clic en una calle que queda debajo. La tecla V los muestra y los oculta
(también **Calles con sus carriles: mostrar/ocultar** en la paleta de
comandos, Ctrl+K / ⌘K; puedes cambiar la tecla en Ajustes > Teclado y
ratón).

Según el país, se circula por la derecha o por la izquierda. Si
una calle tiene su propia etiqueta `driving_side`, manda esa. Además, en
Ajustes → Módulos → Carriles puedes fijar un mismo lado para todas partes.

En Ajustes > Módulos > Carriles también decides cómo se dibujan. Puedes
elegir desde qué distancia salen (**Más cerca**, **Normal** o **Más
lejos**, que muestra más calles con sus carriles pero tarda más en
dibujarlas) y si un carril que gira repite su flecha a lo largo de la
calle, y cada cuánto (de 20 a 200 m). También si se dibujan las líneas de detención en los semáforos,
stops y ceda el paso a lo largo de una calle (las de los carriles que
entran en una intersección salen siempre), y los colores de los carriles
bus y bici, para que se parezcan a los de donde mapeas.
