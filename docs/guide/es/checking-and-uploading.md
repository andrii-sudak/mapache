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
áreas sin cerrar u objetos sin etiquetas.

Haz clic en uno para verlo en el mapa. **Arreglar** lo corrige con una
edición que puedes deshacer. Si un aviso no te sirve, el botón del ojo lo
ignora (con clic derecho, ignoras todos los de ese tipo o desactivas su
comprobación). Los errores, en cambio, no se pueden ignorar. En Ajustes >
Validación ves lo que ignoraste y puedes volver a mostrar cada uno.

Cuando un mismo tipo de problema aparece varias veces, se agrupa con su
número y, si viene de un módulo o de un archivo de reglas, su nombre. El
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

**Iniciar sesión** abre tu navegador, así que tu contraseña nunca pasa por
Mapache. En Ajustes > Servicios se guardan tus cuentas de cada servidor. La
que elijas decide de dónde se descarga y adónde se sube, y antes de
cambiar a openstreetmap.org Mapache te pide que lo confirmes.

**Tus conjuntos de cambios** (menú Archivo) muestra tus conjuntos de
cambios recientes. Desde ahí puedes ver su discusión, comentarlos, subir
cambios a uno que siga abierto o cerrarlo.

Un consejo. Si quieres añadir una segunda cuenta del mismo servidor, cierra
antes la sesión del sitio web en tu navegador. Si no, volverá a entrar con
la misma cuenta.

## Tus propias reglas de validación

En Ajustes → Validación puedes activar y desactivar comprobaciones.
También puedes añadir las reglas del comprobador de etiquetas de JOSM, con
**Obtener las reglas de JOSM** o desde un archivo o una dirección web.

Con **Mis reglas** creas una regla sin escribir MapCSS. Solo indicas qué
objetos deben llevar (o no llevar) qué etiquetas. Después, **Probar con los
datos** te muestra lo que marcaría. Las reglas se guardan en MapCSS, así
que también sirven en JOSM.
