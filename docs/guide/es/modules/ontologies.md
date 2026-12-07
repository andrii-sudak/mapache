# Ontologías (módulo)

[English](../../modules/ontologies.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo funciona, pero todavía le falta
> mucho y puede cambiar. Revisa lo que hace antes de subir los cambios.

Un pack puede describir tipos de cosas, llamados clases (por ejemplo,
Acera ⊂ Sendero), y lo que debería llevar cada una. Mapache comprueba los
objetos con los packs que actives en Ajustes > Packs (consulta
[Packs](../checking-and-uploading.md#packs)). Este módulo, que se activa
en Ajustes > Módulos, añade lo que va más allá de comprobar: convierte en
packs las ontologías escritas en OWL + SHACL o JSON Schema, muestra las
clases de un objeto, exporta packs, califica la accesibilidad y crea packs
a partir de la wiki de OSM o de los preajustes.

- **Consigue ontologías** del catálogo de Ajustes > Packs (la ontología de
  caminos peatonales de OpenSidewalkMap, el
  [OpenSidewalks Schema](https://github.com/OpenSidewalks/OpenSidewalks-Schema)…),
  desde una dirección web o desde un archivo. También puedes crear uno a
  partir de la wiki de OSM o de los preajustes. Si la licencia de un pack no
  es abierta, solo se instala cuando la aceptas.
- **Amplía un pack** para un proyecto tuyo. Un pack puede extender otro
  (añadirle clases, pedirle más o menos a una clase) sin copiarlo, y sigue
  recibiendo sus actualizaciones. Ajustes muestra qué extiende cada pack;
  si los dos están activos, la base se comprueba dentro de la extensión.
  Cómo escribir uno: [`packs/README.md`](../../../../packs/README.md).
  Un pack que añades desde un archivo se vuelve a instalar cada vez que
  guardas ese archivo, así que ves cada cambio mientras lo escribes.
- **Comprueba un objeto**. El panel **Ontologías** muestra sus clases en
  cada pack y lo que no encaja, con los motivos que da el pack (falta una
  clave, un valor está fuera de rango, un cruce no tiene bordillos…).
  También nombra las clases a las que el objeto casi pertenece y la
  etiqueta que le falta para cada una (una vía peatonal sin
  `footway=sidewalk` no es una acera). En los objetos que editas, esos
  avisos también salen en la pestaña
  Problemas, bajo el nombre del pack. Mapache solo propone arreglos cuando
  no hay ninguna duda, y no escribe nada hasta que haces clic.
- **Comprueba un área**. Con el módulo [Análisis](analysis.md) activado,
  su pestaña mide todos los datos, la vista, la selección o lo que hay
  dentro de un límite. Para cada clase, te dice qué objetos no encajan,
  a cuáles les faltan claves y qué claves fallan. Haz clic en un número
  para seleccionar esos objetos.
- **Valoraciones de accesibilidad**. El pack de OpenSidewalkMap valora los
  objetos para un peatón, para una persona en silla de ruedas, para un
  peatón ciego o con baja visión y para una persona mayor o con movilidad
  reducida. Si eliges un perfil en Vista → "Accesibilidad para", las vías
  y los puntos se colorean según su nivel. Las valoraciones nunca cuentan
  como problemas.

![Un cruce seleccionado, el panel Ontologías muestra su clase en el pack](../images/ontologies.jpg)

Un pack es un modelo al que ajustarse. Por eso, que algo «no encaje» no
quiere decir que «esté mal». Y que una vía no tenga valoración tampoco
prueba que esté bien. Si quieres escribir un pack, consulta
[`packs/README.md`](../../../../packs/README.md).
