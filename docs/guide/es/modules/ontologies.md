# Ontologías (módulo)

[English](../../modules/ontologies.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo ya funciona, pero sigue evolucionando
> y puede cambiar. Revisa lo que hace antes de subir los cambios.

Los packs pueden definir clases de elementos (por ejemplo, `Acera ⊂
Sendero`, lo que significa que toda acera es un tipo concreto de
sendero) y las etiquetas esperadas para cada clase. Mapache comprueba
tus objetos frente a los packs que actives en **Ajustes → Packs**
(consulta [Packs](../checking-and-uploading.md#packs)).

Activar el módulo **Ontologías** en **Ajustes → Módulos** añade las
funciones avanzadas más allá de la validación básica: convertir
ontologías escritas en OWL + SHACL o JSON Schema en packs, inspeccionar
las clases de un objeto, exportar packs, visualizar valoraciones de
accesibilidad y generar packs a partir de la wiki de OSM o de los
preajustes.

## Conseguir y ampliar ontologías

- **Instalar desde el catálogo, una URL o un archivo**: abre **Ajustes →
  Packs** para instalar ontologías del catálogo (como la ontología de
  caminos de OpenSidewalkMap o el
  [esquema OpenSidewalks](https://github.com/OpenSidewalks/OpenSidewalks-Schema)),
  cargar una desde una URL o un archivo local, o generar un pack desde
  los preajustes o desde la wiki de OSM (generarlo desde la wiki
  requiere descargar antes la wiki sin conexión en **Ajustes →
  Etiquetado → Ayuda al etiquetar**). Los packs cuya licencia no es
  abierta piden tu confirmación antes de instalarse.
- **Ampliar un pack existente**: adapta un pack a tu proyecto sin
  copiarlo —un pack de extensión puede añadir clases y endurecer o
  relajar los requisitos de clases existentes sin dejar de recibir
  actualizaciones del pack base—. **Ajustes → Packs** muestra qué pack
  amplía cada extensión; con ambos activados, la base se evalúa dentro
  de la extensión. Cualquier pack añadido desde un archivo local se
  reinstala automáticamente cada vez que lo guardas para ver tus cambios
  al instante. Consulta
  [`packs/README.md` (en inglés)](../../../../packs/README.md) para
  escribir el tuyo.

## Inspeccionar objetos, áreas y accesibilidad

- **Objetos individuales**: el panel **Ontologías** en la barra lateral
  derecha muestra las clases del objeto seleccionado en cada pack activo
  y los requisitos que no cumple (una clave ausente, un valor fuera de
  rango, un paso peatonal sin bordillos, etc.). También señala clases a
  las que casi pertenece y la etiqueta que falta (por ejemplo, una vía
  peatonal sin `footway=sidewalk`). En los objetos que editas, los
  avisos aparecen también en la pestaña **Problemas** bajo el nombre del
  pack. Solo se proponen correcciones automáticas cuando no hay
  ambigüedad, y no se escribe nada hasta que haces clic.
- **Áreas completas**: con el módulo [Análisis](analysis.md) activado,
  su pestaña resume el cumplimiento, la completitud y las claves
  ausentes por clase sobre todos los datos, la vista, la selección o un
  límite. Haz clic en cualquier número para seleccionar esos objetos.
- **Valoraciones de accesibilidad**: los packs con perfiles de
  accesibilidad (como OpenSidewalkMap) valoran vías y puntos para
  peatones, personas en silla de ruedas, peatones ciegos o con baja
  visión y personas mayores o con movilidad reducida en una escala desde
  óptimo hasta intransitable. Elige un perfil en **Vista → Accesibilidad
  para** para colorear las vías y puntos según su nivel (en línea
  discontinua si son intransitables). Las valoraciones son informativas
  y nunca cuentan como problemas del validador.

![Un paso peatonal seleccionado: el panel Ontologías muestra su clase en el pack](../images/ontologies.jpg)

Un pack describe un modelo objetivo, no una norma absoluta de OSM: que
un objeto «no encaje» no significa automáticamente que «esté mal», y que
una vía no tenga valoración no garantiza que sea accesible. Para crear o
ampliar un pack, consulta
[`packs/README.md` (en inglés)](../../../../packs/README.md).
