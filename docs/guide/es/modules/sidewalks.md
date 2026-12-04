# Aceras (módulo)

[English](../../modules/sidewalks.md) · Español

Mapea las aceras y los cruces peatonales de una calle, ya sea con
etiquetas en la propia calle o dibujándolos como vías aparte. El módulo
viene desactivado; para usarlo, actívalo en Ajustes → Módulos.

## Las aceras de una calle

Selecciona una calle y el panel muestra **Aceras**, la calle vista en
corte, con la izquierda y la derecha según el sentido de la vía. Haz clic
en un lado (o en la calzada, para los dos) e indica si tiene acera
(Acera / Ninguna / Dibujada aparte / Desconocido), su pavimento, su
anchura y su estado. Mapache lo guarda en las etiquetas
`sidewalk:both|left|right` de la calle y en sus `:surface`, `:width` y
`:smoothness`.

Si la acera de un lado está dibujada aparte, el panel lista las vías de
acera que corren a lo largo de ese lado; haz clic en una para
seleccionarla. Debajo de cada una aparece lo que encuentran las
comprobaciones de este módulo y, con el módulo
[Ontologías](ontologies.md) activado, lo que los packs activos todavía
esperan de ella (una clave que falta, una acera que no se une a los
cruces…).

**Crear vía de acera** dibuja la acera de un lado como una vía
`footway=sidewalk`, a la **Distancia a la calle** y la **Distancia a los
edificios** que elijas. Al pasar el puntero por el botón, ves en el mapa
cómo quedará. Con **Con cruces sobre las calles** también dibuja cruces
donde la acera se corta; eso sí, el tipo de cada cruce queda para que lo
revises tú.

![Una calle seleccionada, el panel Aceras con la acera de cada lado, y el diagrama de los cruces](../images/sidewalks.jpg)

## Cruces

Selecciona una intersección de calles (o un cruce) y **Cruces** te
muestra sus calles, cada una con su cruce. Elige uno e indica su tipo
(Ninguna / Sin marcar / Marcado / Semáforo), sus marcas, sus bordillos y
si tiene pavimento táctil. Un cruce nuevo se dibuja como una vía
`footway=crossing` que atraviesa la calzada, con nodos `barrier=kerb` en
sus extremos.

## Una acera dibujada aparte

Si la seleccionas, **Acera** te dice a qué distancia está de su calle.
Además, tiene botones para moverla sin perder sus conexiones, **Mover
libremente**, **Paralela a la calle** y **Dividir por fachadas**, que la
corta en un tramo por edificio.

## Muchas calles a la vez

Selecciona varias calles (⇧ + arrastrar un recuadro) y pulsa **Crear
vías de acera**. De una sola vez, dibuja aceras en cada lado que no esté
etiquetado `no`, cruces en las intersecciones y esquinas redondeadas. El
resultado es una red conectada que puedes deshacer en un solo paso. Los
cruces que genera todavía no tienen tipo, así que revísalos.

## Consejos

- En la pestaña Vista, **Colorear aceras por pavimento** pinta las aceras
  y los cruces del color de su pavimento. Los que salen en magenta aún no
  lo tienen mapeado.
- Si tienes activa una capa de fotos, el panel de la calle lista las fotos
  de Mapillary y Panoramax que hay a menos de 20 m. Así puedes revisar las
  aceras a pie de calle.
- Las comprobaciones avisan de los cruces de tipo desconocido o sin
  bordillos, y de las aceras sin `surface`.
- También puedes aprovechar pavimentos sugeridos por otras fuentes, por
  ejemplo un clasificador de IA como Deep Pavements, en forma de puntos
  GeoJSON con una propiedad `surface`. Se cargan como capa de referencia.
  Haz clic en su fila en Capas y esa propiedad se copia a las vías
  cercanas que no la tienen.
