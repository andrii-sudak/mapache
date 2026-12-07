# Comprobar y subir

[English](../checking-and-uploading.md) · Español

Mapache revisa tus ediciones mientras las haces y, antes de subir nada, te
muestra todo lo que vas a enviar. Por defecto, las subidas van al *servidor
de desarrollo* de OSM, un entorno para hacer pruebas, hasta que eliges
openstreetmap.org en Ajustes > Servicios. Ese servidor solo tiene algunos
datos de prueba sueltos. Por eso, si quieres trabajar con los datos reales
de tu zona, cambia antes a openstreetmap.org.

## Problemas

La pestaña Problemas (⚠, a la izquierda) te muestra los problemas que
encuentra en lo que creaste o modificaste, como vías que se cruzan sin
estar unidas, etiquetas obsoletas, posibles erratas, nodos duplicados,
áreas sin cerrar, objetos sin etiquetas o valores que no encajan con su
campo (un id de foto de Panoramax que no lo es).

Haz clic en uno para verlo en el mapa. **Arreglar** lo corrige con una
edición que puedes deshacer. Si un aviso no te sirve, el botón del ojo lo
ignora (con clic derecho, ignoras todos los de ese tipo o desactivas su
comprobación o la regla de su pack). Los errores, en cambio, no se pueden ignorar. En Ajustes >
Validación ves lo que ignoraste y puedes volver a mostrar cada uno.

Cuando un mismo tipo de problema aparece varias veces, se agrupa con su
número y, si viene de un módulo o de un pack, su nombre. El
botón del grupo los selecciona todos.

![La pestaña Problemas con una etiqueta obsoleta y, a su lado, el botón Arreglar](images/issues.jpg)

## Revisar y subir

**Revisar y subir** (el botón de la nube, Ctrl+⇧+U / ⇧⌘U) te muestra los objetos que
creaste, modificaste y borraste, resaltados en el mapa. También ves lo que
opina el validador (si hay errores, no puedes subir) y un comentario
propuesto para el conjunto de cambios. Debajo de **Fuente** te sugiere
las imágenes que tenías visibles mientras editabas (no los mapas hechos
con datos de OSM). Haz clic en una para añadirla. Si prefieres guardar los cambios en
un archivo en vez de subirlos, usa **Exportar .osc**. Un archivo de otro
editor que no dice de qué servidor son sus objetos no se puede subir
hasta que **Comprobarlo con** ese servidor los encuentre allí con las
mismas versiones. Y con **Subir
selección…** (menú Archivo) envías solo los cambios de los objetos que
tienes seleccionados.

En esa lista, y en la pestaña Cambios por subir, pasa el ratón por encima
de un objeto modificado para ver en el mapa qué le cambiaste. Verás cómo
era (en línea discontinua) y los vértices que añadiste (en verde), los que
quitaste (con una ✕ roja) y los que moviste (en naranja, con una línea
desde donde estaban).

Si cambiaste 10 objetos o más a la vez (con Buscar y reemplazar en
etiquetas o con una macro), la revisión te lo dice. Es una edición
automatizada, y el [código de
conducta](https://wiki.openstreetmap.org/wiki/Automated_Edits_code_of_conduct)
pide marcar el conjunto de cambios como tal. **Marcar como mecánico**
añade `mechanical=yes` y una etiqueta `description`, donde pones el enlace
a la página de la wiki que la documenta. No se añade nada si no lo pulsas.
Consulta también [Automatización](automation.md).

A veces se corta la conexión y Mapache no puede saber si la subida llegó.
En ese caso, no te deja subir nada más hasta que pulses **Volver a
comprobar el conjunto de cambios**, porque subir a ciegas podría crear los
mismos objetos dos veces.

![Revisar cambios, tres objetos nuevos, ningún problema y el comentario propuesto para el conjunto de cambios](images/review.jpg)

## Cuentas y conjuntos de cambios

Ajustes > Servicios muestra tus cuentas, de cualquier servidor y tantas
como uses (por ejemplo, una para tu mapeo y otra para una importación).
Cada fila dice su servidor (el de desarrollo aparece marcado como
**Pruebas**) y si tiene la sesión iniciada. Para añadir una, elige su
servidor, escribe su nombre de usuario y haz clic en **Añadir cuenta**.
Luego, **Iniciar sesión…** en su fila abre tu navegador, así que tu
contraseña nunca pasa por Mapache. **Cerrar sesión** deja la cuenta en la
lista y ✕ la quita. La cuenta que elijas es la que está en uso: su
servidor es del que se descarga y al que se sube, y antes de cambiar a
openstreetmap.org Mapache te pide que lo confirmes. Si tienes más de una
con la sesión iniciada en un servidor, **Subir como** en Revisar cambios
elige con cuál se sube.

El navegador entra con la cuenta que tenga abierta el sitio. Si no es la
de la fila, Mapache no la guarda y te lo dice. Cierra la sesión en el
sitio (con el enlace junto al aviso) y vuelve a iniciarla.

**Tus conjuntos de cambios** (menú Archivo) muestra tus conjuntos de
cambios recientes. Desde ahí puedes ver su discusión, comentarlos, subir
cambios a uno que siga abierto o cerrarlo.

## Tus propias reglas de validación

En Ajustes > Validación puedes activar y desactivar cada comprobación y
darle otra gravedad (Error, Aviso, Información o Por defecto: la
suya). Las que revisan que los datos sean coherentes (una vía con menos
de dos nodos, una referencia a un objeto borrado, un multipolígono roto,
una relación vacía) siempre están activas. **Reglas de los packs**
enumera las reglas de cada pack activado: puedes desactivar una o darle
otra gravedad. Tus cambios se guardan aparte del pack, así que se
mantienen cuando se actualiza; Ajustes > Packs los cuenta bajo el pack, y
**Descartar** vuelve a lo que dice el pack.

En Ajustes > Packs, en Otros packs, **Obtener las reglas de JOSM**
descarga las comprobaciones de etiquetas de JOSM y las convierte en un
pack en tu equipo, Reglas de JOSM. **Añadir un archivo…** y el campo
de dirección hacen lo mismo con cualquier archivo de reglas en el MapCSS
de JOSM (`.mapcss`): cada uno se vuelve un pack, ya activado. Como todo pack,
revisan lo que editas. La mayoría de las reglas se vuelven reglas
simples; las que necesitan más que una búsqueda (otro objeto, una
expresión) se ejecutan tal como las escribió JOSM, y las notas del pack
las enumeran.

Con **Mis reglas** creas una regla sin escribir MapCSS. Indicas qué
objetos (una búsqueda, como en el cuadro de búsqueda: `highway -surface`),
qué decir de ellos, qué tan grave es y, si quieres, un arreglo
(`surface=asphalt -surface:note`). **Probar con los datos** te muestra lo
que marcaría. En **Mi MapCSS** guardas las reglas que escribes en MapCSS.
Tus reglas forman un pack propio, Mis reglas, que aparece en Ajustes >
Packs, donde puedes desactivarlas todas a la vez.

## Packs

Las comprobaciones también vienen en **packs**: reglas sobre etiquetas y
tipos de cosas con lo que debería llevar cada uno. Ajustes > Packs los
muestra; puedes activar o desactivar cada uno.

- **Packs por defecto**: las comprobaciones propias de Mapache, los
  **Preajustes de iD** (los tipos de objeto que eliges al etiquetar, sus
  campos y las etiquetas obsoletas) y **Mapache para los preajustes de
  iD** (lo que Mapache les añade) los instala y los mantiene al día
  Mapache. Mientras no se descargan, funcionan las copias incluidas en
  Mapache. Puedes desactivarlos, pero no quitarlos. Mapache para los
  preajustes de iD lleva dentro los de iD: con los dos desactivados, el
  editor solo ofrece los preajustes de otros packs.
- **Consigue más** del catálogo, desde una dirección web o desde un
  archivo (**Añadir un archivo…**). Los packs empiezan desactivados; los
  archivos de reglas y de preajustes de JOSM se vuelven packs ya
  activados. Si la licencia de un pack no es abierta, se te pregunta antes
  de instalarlo. Un pack que añades desde un archivo se vuelve a instalar
  cada vez que guardas ese archivo. Las ontologías en OWL + SHACL o JSON
  Schema necesitan el módulo [Ontologías](modules/ontologies.md), que las
  convierte.
- **Cambia uno**: cada pack es una carpeta dentro de la carpeta de
  ajustes de Mapache, `packs/<id>/`. Puedes editar sus
  archivos a mano, y entonces el pack dice **Editado**; **Restaurar** lo
  deja como vino. **Duplicar** crea una copia tuya a la que no llegan las
  actualizaciones, y ocupa el lugar del pack. **Extender** crea un pack
  vacío encima de él, para tus cambios, mientras siguen llegando sus
  actualizaciones.

Cómo escribir un pack: [`packs/README.md`](../../../packs/README.md).
