# Restricciones de giro (módulo)

[English](../../modules/turn-restrictions.md) · Español

Este módulo te muestra qué se permite en un cruce y te deja cambiarlo.
Actívalo en Ajustes → Módulos y selecciona un nodo de cruce, es decir, uno
donde se juntan tres calles o más, o uno que ya tiene restricciones. Si
seleccionas una restricción, también ves su cruce.

El panel **Giros** dibuja las calles que rodean el cruce. Primero elige la
calle por la que llega el tráfico (con el tirador redondo de su extremo).
Luego haz clic en un giro para cambiarlo. Cada clic lo pasa de permitido
(verde) a prohibido (rojo, `no_*`), después al único posible (azul,
`only_*`) y otra vez a permitido.
Los giros que ya impiden los sentidos únicos aparecen en gris. Cada vez que
cambias un giro, Mapache escribe la relación de restricción y, si hace
falta, divide una calle que atraviesa el cruce.

![Un cruce seleccionado, el panel Giros con la vía por la que llega el tráfico y sus giros, y una restricción en la lista](../images/turn-restrictions.jpg)

- Las restricciones que solo afectan a algunos vehículos u horas
  (`restriction:hgv`, `restriction:conditional`, `except`) se muestran,
  pero se quedan como están.
- En el mapa, las restricciones aparecen como pequeñas señales en el cruce.
  El anillo rojo indica prohibido; el azul, el único camino posible; el
  naranja, que afecta solo a algunos vehículos u horas.
- El validador te avisa de restricciones rotas, desconocidas o que se
  contradicen.
