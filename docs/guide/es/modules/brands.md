# Marcas (módulo)

[English](../../modules/brands.md) · Español

Etiqueta marcas, operadores, redes de transporte y banderas de forma
coherente con el [Name Suggestion Index](https://nsi.guide) (NSI).
Activa el módulo en **Ajustes → Módulos** (**Ajustes → Módulos →
Marcas** muestra el estado de la caché y permite actualizar el índice).
La primera vez, Mapache descarga el índice y lo guarda localmente para
usarlo sin conexión, manteniéndolo al día automáticamente.

## Usar el panel Marca

Cuando seleccionas un único objeto de un tipo compatible (un banco, un
supermercado, una cafetería, una gasolinera o una parada de autobús), el
panel **Marca** aparece en la barra lateral derecha:

- **Marca reconocida**: si `name`, `brand`, `operator` o `network`
  coincide con una entrada del NSI para ese tipo de lugar y esa zona, el
  panel muestra la entrada, su elemento de Wikidata y las etiquetas
  exactas que añadiría (`+`) o cambiaría (`~`). Haz clic en **Aplicar
  estas etiquetas** para aplicarlas todas de una vez.
- **Buscar marcas locales**: incluso en un objeto sin nombre (o si
  quieres cambiar de marca), puedes usar el buscador inferior para
  explorar y elegir entre las entradas del NSI correspondientes a ese
  tipo de lugar en tu zona. No se escribe nada hasta que haces clic.

El panel **Marca** permanece oculto cuando tienes varios objetos
seleccionados o cuando editas un mapa ficticio como OpenGeofiction
(donde las marcas del mundo real no aplican).

![Un banco seleccionado: el panel Marca reconoce su marca, con su elemento de Wikidata y otras marcas para elegir](../images/brands.jpg)

## Comprobación del validador

> [!TIP]
> La comprobación **Faltan las etiquetas de la marca** del validador
> detecta lugares cuyo nombre coincide con una entrada del NSI para esa
> zona y tipo, pero a los que les faltan etiquetas clave (como
> `brand:wikidata`). A diferencia de **Aplicar estas etiquetas** (que
> también actualiza valores distintos), la corrección rápida del
> validador solo añade las etiquetas que faltan y deja intactas las
> existentes.
