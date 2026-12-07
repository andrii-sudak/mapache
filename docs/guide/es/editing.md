# Edición

[English](../editing.md) · Español

Mapache no tiene modos. Lo que hagas con el ratón decide si seleccionas,
mueves, dibujas o desplazas el mapa. Al editar, las vías quedan conectadas de
verdad (comparten nodos) y no solo se tocan.

![La ventana principal, una calle seleccionada, las herramientas junto al mapa, sus campos y etiquetas a la derecha y las capas a la izquierda](images/editing.jpg)

## La ventana

- **Panel izquierdo** (Ctrl+B / ⌘B). Pestañas de Capas, Vista, Problemas, Cambios por
  subir e Historial. En **Capas**, las capas de datos, de referencia y de
  imágenes están en una misma lista. El ojo las muestra u oculta, con doble
  clic les cambias el nombre, la X las cierra (el archivo no se borra) y el
  clic derecho ofrece más opciones.
- **Panel derecho** (Ctrl+Alt+B / ⌥⌘B). Las propiedades de lo que tengas
  seleccionado. Ctrl+\\ / ⌘\\ muestra u oculta los dos paneles.
- **Herramientas**. Las que sirven para la selección aparecen en una columna
  arriba a la izquierda del mapa. Al pasar el puntero sobre una (ahí o en el
  menú radial) ves una vista previa del resultado.
- **Paleta de comandos** (Ctrl+K / ⌘K). Busca acciones, preajustes, lugares,
  coordenadas (`19.43, -99.13`), consultas de etiquetas
  (`highway=residential name~mayor`) e identificadores (`w123`, o una
  dirección de openstreetmap.org; si no está cargado, se abre **Descargar
  objetos** con él).

### Consultas de etiquetas

Es el mismo lenguaje en la paleta de comandos, en **Seleccionar por
etiquetas**, en los filtros del mapa, en tus propias reglas y en las
condiciones de un pack. Los términos separados por espacios tienen que
cumplirse todos; ` | ` u `OR` entre ellos separan alternativas.

| Término | Qué encuentra |
| --- | --- |
| `building`, `-name` | tiene la clave / no la tiene |
| `highway=residential`, `highway=*` | ese valor / cualquier valor |
| `highway=footway\|path` | uno de esos valores |
| `name!=Main`, `name~main` | otro valor o ninguno / un valor que lo contiene (sin importar mayúsculas) |
| `surface!=asphalt\|concrete` | ninguno de esos valores, o sin valor |
| `name!~main`, `ref!~/^A/` | ningún valor que lo contenga / que la cumpla (o sin valor) |
| `ref~/^A-?\d+$/`, `ref~/^a/i` | un valor que cumple una expresión regular (`i`: sin importar mayúsculas) |
| `maxspeed>100`, `width<=1.2m`, `\|incline\|>8%` | números comparados en la unidad escrita (sin espacio antes) |
| `type:way`, `closed`, `untagged` | un tipo de objeto / una vía cerrada / sin ninguna etiqueta |
| `only:type,name` | sin más claves que esas |
| `in:way`, `in:relation`, `in:type=route`, `-in:way` | un nodo de una vía / miembro de una relación (de una que cumple eso) / lo contrario |
| `modified`, `new` | editado aquí / creado aquí |

Los valores con espacios van entre comillas (`name="Main Street"`); un
valor entre comillas se toma tal cual (`turn:lanes="left|through"` es un
solo valor). Una expresión regular puede llevar espacios (`name~/  /`
encuentra espacios dobles): termina en una `/` seguida de un espacio o
del final.

## Seleccionar y moverse por el mapa

| Gesto | Qué hace |
| --- | --- |
| Clic / ⇧ + clic | Seleccionar / añadir a la selección |
| Arrastrar un objeto | Moverlo (o mover toda la selección) |
| Arrastrar sobre una zona vacía | Seleccionar con un rectángulo, o mover el mapa (mira abajo) |
| ⇧ + arrastrar / Alt + arrastrar (⌥ en macOS) sobre una zona vacía | Añadir a la selección con un rectángulo / seleccionar con un lazo |
| Arrastrar con el botón derecho o central, Espacio + arrastrar, flechas | Desplazar el mapa |
| Rueda, dos dedos, pellizco | Acercar o alejar donde está el cursor (con dos dedos también puedes mover el mapa, mira abajo) |
| + / − (también =) | Acercar o alejar un nivel en el centro del mapa |
| F / Home / Z | Encuadrar la selección / todos los datos / un rectángulo que dibujas |
| Clic derecho | Menú radial con las herramientas para lo que hay bajo el puntero (el nombre de cada una sale a su lado; se cierra con un clic en otro sitio, al mover el mapa o con Esc) |

En Ajustes > Teclado y ratón > Ratón y trackpad eliges qué hace arrastrar sobre una
zona vacía. Puede seleccionar con un rectángulo, que es lo que hace de
entrada, o mover el mapa, como en iD. Si eliges mover el mapa, arrastrar
también lo mueve mientras dibujas una vía, y ⇧ + arrastrar sigue
seleccionando. Los dos dedos en el trackpad también pueden mover el mapa en
lugar de hacer zoom, y entonces haces zoom pellizcando o con Ctrl / ⌘ +
desplazar. La primera vez que haces zoom con dos dedos, Mapache te lo ofrece
abajo en el mapa. Sin datos, o con la capa oculta, arrastrar siempre mueve el
mapa.

Al desplazarte, el mapa se mueve o se acerca en el mismo sentido que el
resto del sistema (en macOS, Ajustes del Sistema > Trackpad > Desplazamiento
natural). **Invertir el sentido en el mapa**, en el mismo lugar, lo cambia
solo para el mapa, ya sea con dos dedos, con la rueda o con Ctrl / ⌘ +
desplazar. Pellizcar no se invierte.

## Dibujar

- **Doble clic** en una zona vacía del mapa empieza una vía; doble clic en el
  extremo de una vía la continúa. Cada clic añade un nodo, que se engancha a
  nodos y vías cercanos. Para terminar, pulsa **Enter** o **Esc**, o haz clic
  en el último nodo; si haces clic en el primero, la vía se cierra.
- Mientras dibujas, **⇧** gira en pasos de 15°, y si **escribes una
  longitud** en metros, el siguiente nodo se coloca a esa distancia. Si tus
  dos últimos nodos están sobre una vía existente, **F** añade el siguiente
  nodo de esa vía (seguir la línea).
- **Arrastra un nodo** sobre otro para fusionarlos, o sobre una vía para
  unirlo a ella. Con **Alt / ⌥** lo colocas donde quieras, sin engancharse; con
  **⇧** se desliza a lo largo de su vía. En una vía seleccionada, arrastra
  el punto central de un tramo para añadir un nodo ahí.
- **Mejorar la forma de una vía** (como Improve Way Accuracy de JOSM, sin
  salir de la selección): con la vía seleccionada, **Alt / ⌥ + clic** sobre
  uno de sus nodos lo quita, y **Ctrl / ⌘ + clic** sobre uno de sus tramos
  añade un nodo ahí. Mientras mantienes la tecla, el mapa te muestra qué
  hará el clic. Si otras vías usan el nodo, solo sale de esta; si tiene
  etiquetas propias (un `source` o un `note` no cuentan) o está en una
  relación, no se quita y el mapa te dice por qué. Algunos escritorios de
  Linux usan Alt + clic para mover ventanas; ahí puedes cambiarlo en los
  ajustes del escritorio.
- **Edificios**. Pulsa B y haz clic en una esquina, en la siguiente y luego
  donde acaba el ancho.

## Trabajar en una zona

- **Descargar área… (D; en macOS ⇧⌘D en el menú).** Arrastra un rectángulo y pulsa
  Enter para descargarlo. En la barra eliges el servidor (el de desarrollo,
  por defecto, u OpenStreetMap) y si quieres **Relaciones completas**. Lo
  descargado se añade a la capa activa sin pisar tus ediciones, y el mapa se
  ve rayado fuera de las zonas descargadas.
- **Descargar con una consulta** (menú Archivo, o Capas → Añadir). Descarga
  solo lo que coincide, por ejemplo `highway=bus_stop` o
  `building -addr:housenumber`, y lo deja seleccionado. También acepta
  Overpass QL: `{{bbox}}` es la zona (y también `{{center}}` y
  `{{geocodeArea:…}}` de overpass-turbo), y la consulta termina en
  `out meta;` para que los objetos se puedan editar. **Contar** dice cuánto
  traería una consulta; **Recientes** y **Guardadas** guardan tus consultas;
  **Actualizar datos** vuelve a ejecutar las consultas de la capa. Si
  Overpass va lento, elige otra instancia en Ajustes > Servicios (**Probar las
  instancias** muestra cuál responde más rápido). Si la instancia que elegiste
  está saturada, Mapache manda la consulta a las demás instancias públicas;
  para que tus consultas vayan solo a la tuya, desmarca ahí **Si está
  saturada, probar las demás instancias públicas**.
- **Descargar objetos** (menú Archivo, o Capas → Añadir). Descarga objetos
  por su id, tal como los pegues: `n123, w45, r6`, `way/45` o direcciones de
  openstreetmap.org, cada uno con su tipo. Antes de descargar te muestra lo
  que entendió, y puede traer las relaciones con sus miembros (y, en
  **Subniveles de las relaciones miembro**, cuántos niveles de relaciones
  miembro llegan también con sus propios miembros, o ∞ para todos: una
  relación de relaciones completa), las vías y
  relaciones que usan esos objetos, y ponerlos en una capa nueva. La ventana
  sigue abierta mientras llegan, con el avance y un botón **Cancelar**; si alguno no llega, te dice cuál y por qué:
  está borrado en el servidor (con su última versión y un botón
  **Historial**) o nunca existió. Los demás se descargan igual y quedan
  seleccionados. Puedes corregir la lista y volver a descargar, o cerrarla.
- **Actualizar datos** / **Actualizar selección** (menú Archivo) traen la
  versión más reciente de lo que no has tocado. **Descargar vías y relaciones
  que lo usan** trae lo que usa la selección; conviene hacerlo antes de
  editar en el borde de la zona descargada.
- **Capas de referencia (Ctrl+⇧+O / ⇧⌘O).** GeoJSON, KML, KMZ o Shapefile. Haz
  clic en un polígono para **Descargar datos de OSM dentro**, o en una línea
  para **Descargar a lo largo**.
- Cada capa solo se puede subir al servidor del que vienen sus datos. Para
  juntar dos capas, haz clic derecho en una y elige **Fusionar con la capa
  activa**.

**Copiar y pegar.** Ctrl+C / ⌘C copia los objetos seleccionados con sus
etiquetas. Ctrl+V / ⌘V los pega como objetos nuevos donde está el puntero, y
Ctrl+Alt+V / ⌥⌘V en su posición original (útil para pasar datos de una capa a
otra). Ctrl+⇧+C / ⇧⌘C copia solo las etiquetas (las que comparten los objetos
seleccionados) y Ctrl+⇧+V / ⇧⌘V las pega sobre la selección; la sección
Etiquetas tiene un botón para cada cosa. Las etiquetas copiadas en otro
programa como líneas `clave=valor` se pegan igual. Al pegar se añaden las
etiquetas y se cambia el valor de una clave que el objeto ya tenga; no se
quita ninguna.

## Herramientas

- **Conectar.** Unir en los cruces (⇧J), Prolongar hasta la siguiente
  vía (X), Recortar sobrante (⇧T), Conectar extremos sueltos, Fusionar
  nodos, Desconectar (G).
- **Formas.** Vía paralela, Simplificar vía, Rotar, Escalar, Reflejar
  horizontal y verticalmente, Crear círculo, Extruir, Distribuir nodos,
  Hacer perpendicular, Duplicar (⇧D).
- **Áreas.** Unir áreas, Dividir área, Crear multipolígono (⇧M), Actualizar
  multipolígono.
- **Otras.** Dividir, combinar, Extraer punto (E) y Purgar (quita objetos de
  la capa sin borrarlos de OSM).
- **Fusionar con…** pasa las etiquetas del objeto seleccionado a otro en el
  que haces clic en el mapa (Esc cancela); ese otro ocupa su lugar en sus
  relaciones y el seleccionado se elimina. Sirve, por ejemplo, para un
  refugio mapeado como punto que luego se dibujó con su contorno. Si la
  fusión hace algo más que añadir etiquetas (valores que cambian, otro tipo,
  problemas nuevos según las reglas de validación activas en su entorno),
  te pregunta antes. Se puede fusionar un punto o una vía, no un nodo de una
  vía ni una relación; el destino puede ser cualquier objeto. Un punto que
  ya está en openstreetmap.org, fusionado con un contorno recién dibujado,
  no se elimina: pasa a ser la esquina del contorno más cercana a él, sin
  sus etiquetas, y así conserva su historial.

Las encuentras en la columna de herramientas, en el menú radial, en el menú
Herramientas y con Ctrl+K / ⌘K. Las que tienen opciones se aplican al momento con los
últimos valores usados; después puedes cambiarlos en el pequeño panel que
aparece bajo la barra de escala, y la herramienta se rehace al instante.

## Relaciones e historial

- **Relaciones** aparece bajo cada capa de datos, en la pestaña Capas, con las
  relaciones en forma de árbol. Un clic la selecciona, doble clic la encuadra
  y el botón de foco muestra solo esa. Al seleccionar una relación ves sus
  miembros (un clic en uno lo marca en la lista, un clic en su sitio de la
  línea de la izquierda ajusta el mapa a él y doble clic lo selecciona;
  puedes editar los roles,
  reordenarlos o usar **Ordenar
  miembros**), con los huecos marcados en rojo (en naranja si la ruta sigue
  por una vía que no está dividida ahí, y la marca ofrece dividirla). Con
  el puntero en cualquiera de los dos extremos de un hueco, en esa línea, el
  mapa lo dibuja como una línea roja discontinua. Un
  clic en un aviso encima de los miembros lleva a su siguiente marca, en la
  lista y en el mapa.
  **Miembro de** muestra las relaciones de la selección, también con varios
  objetos: cuántos están en cada una, ✕ para sacarlos y + para añadir los
  demás. Debajo, **Añadir a relación** busca una relación (antes de
  escribir te ofrece las cercanas) y le añade los seleccionados que aún no
  están; en una ruta pone las vías donde conectan. Con clic derecho en un miembro, **Ordenar desde
  aquí** deja como están los de arriba y ordena los demás a continuación
  (si una ruta se cruza consigo misma, pon a mano la vía correcta y ordena
  desde la siguiente). **Invertir**, junto a **Ordenar**, pone todos los
  miembros en orden inverso (las paradas de una ruta siguen delante y los
  roles no cambian).
- Para trabajar con varios miembros, haz clic en ellos en la lista (Mayús
  para un tramo, Ctrl / ⌘ para añadir o quitar uno); en el mapa se ven en
  ámbar. Una barra encima de la lista los sube o los baja, los lleva al
  principio o al final, invierte su orden, les pone un rol, acerca el mapa
  a ellos, los selecciona en el mapa o los quita. Con la lista
  en uso, las flechas la recorren (Mayús para ir seleccionando), Alt / ⌥ +
  flechas mueven los miembros seleccionados, Ctrl+Alt / ⌥⌘ + flechas los
  llevan al principio o al final, Supr los quita, Intro edita el rol y Esc
  borra la selección.
- Para cambiar el orden, arrastra un miembro de la lista hasta donde va
  (una línea marca el sitio); si arrastras uno de los seleccionados, se
  mueven todos juntos. Cerca del borde del panel la lista se desplaza; Esc
  cancela.
- Para montar una relación sobre el mapa, activa el botón del puntero en la
  cabecera de Miembros: cada clic en un objeto lo añade y cada clic en un
  miembro lo saca. El miembro nuevo entra detrás del que tengas marcado en
  la lista (y la marca pasa a él, así el siguiente va detrás); si no hay
  ninguno marcado, una vía entra donde conecta con las de la ruta y lo demás
  al final. Retroceso deshace el último clic, Intro o Esc terminan. Las rutas
  tienen su propia forma de hacerlo en el módulo de transporte público
  mientras está activo.
- **Historial** (panel izquierdo, pestaña del reloj). Las ediciones de esta
  sesión. Haz clic en una para volver atrás o adelante hasta ese punto.
  **Historial** (H) muestra todas las versiones del objeto seleccionado en
  openstreetmap.org.
- En la cabecera de las propiedades verás el tipo (**Varios tipos** si
  no coinciden), cuántos objetos hay seleccionados, la longitud, el área
  y el perímetro, o las coordenadas. **Enfocar este objeto**, encima (o
  Vista > Enfocar la selección), deja en el mapa solo la selección para
  trabajar con ella. En modo enfocado, arriba del panel derecho verás
  cuántos objetos están enfocados, con **Seleccionar todo** y **Salir del
  enfoque**.

El validador se explica en [Comprobar y subir](checking-and-uploading.md).
