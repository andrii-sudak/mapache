# Análisis (módulo)

[English](../../modules/analysis.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo ya funciona, pero sigue evolucionando
> y puede cambiar.

Mide la calidad y completitud de los datos cargados para descubrir dónde
hace falta más trabajo de mapeo. Es un módulo de solo lectura que nunca
modifica tus datos. Actívalo en **Ajustes → Módulos → Análisis** para
añadir la pestaña **Análisis** al panel izquierdo.

## Ejecutar un análisis

Elige el alcance junto a **Analizar**: todos los datos cargados, la
vista actual, la selección o todo lo contenido en un área seleccionada
(una relación de límite, un multipolígono o una vía cerrada). El
análisis se ejecuta en segundo plano mientras sigues editando y muestra:

- **Resumen**: recuento de objetos, errores y avisos, objetos sin
  etiquetas y antigüedad de las últimas ediciones.
- **Problemas**: avisos del validador y de los packs agrupados por
  código sobre todos los datos cargados (no solo los que editaste).
- **Clases**: para cada clase de los
  [packs de ontología](ontologies.md) activos, muestra el total de
  objetos, los que incumplen reglas del pack, los que carecen de claves
  esperadas y qué claves faltan. Cada pack se pliega y las clases en las
  que todo encaja se agrupan en una línea plegada aparte.
- **Elementos de calidad y valoraciones de accesibilidad**: resúmenes de
  calidad y desgloses de accesibilidad por perfil de usuario (del nivel
  0 óptimo al nivel 4 intransitable).

Hacer clic en cualquier número selecciona esos objetos para recorrerlos
uno a uno con los botones de anterior y siguiente arriba en la pestaña:
cada objeto se encuadra en el mapa mientras el panel derecho muestra qué
le falta.

## Mapa de calor y huecos de cobertura

- **Mapa de calor**: haz clic en el botón junto a **Exportar** y
  **Comparar** para activar una cuadrícula sombreada según la métrica
  elegida (objetos, proporción con problemas, claves ausentes,
  incumplimiento de clase, sin etiquetas, antigüedad mediana…): cuanto
  más oscura es una celda, más trabajo queda. La cuadrícula se actualiza
  en vivo al editar. Un clic selecciona los objetos de esa celda
  (`Mayús` + clic suma otra celda); mientras está activo, arrastrar
  desplaza el mapa. Ajusta **Opacidad** para ver el mapa debajo. Los
  packs con accesibilidad añaden una métrica por perfil (por ejemplo,
  *Desfavorable o peor: Usuario de silla de ruedas*, es decir, la
  proporción valorada con nivel 2 o peor, o intransitable).
- **Huecos de cobertura**: señala lugares que probablemente faltan en
  OSM para revisarlos (nunca se muestran como errores del validador):
  zonas residenciales sin edificios, calles sin direcciones, calles con
  algún lado sin información de acera y elementos de una capa de
  referencia abierta sin equivalente cercano en OSM. Recórrelos en el
  mapa y pulsa `×` para limpiarlos.

## Exportar y comparar

- **Exportar**: guarda los resultados en JSON, CSV o GeoJSON. *Objetos
  con sus clases (GeoJSON)* exporta cada objeto evaluado por los packs
  activos con sus clases, cumplimiento, claves con fallo y valoración
  por perfil, listo para abrir en QGIS o compartir en un proyecto.
- **Comparar…**: carga una exportación JSON anterior de la misma zona y
  muestra sobre el resumen qué ha cambiado desde entonces (recuentos,
  problemas por tipo y cumplimiento o completitud por clase). Vuelve a
  pulsar **Analizar** para ver avanzar tu trabajo; `×` detiene la
  comparación.

![La pestaña Análisis después de Analizar: el resumen, los problemas por tipo y la cuadrícula que sombrea el mapa según su completitud](../images/analysis.jpg)

> [!TIP]
> Las métricas de completitud requieren el módulo
> [Ontologías](ontologies.md) y un pack que defina clases y etiquetas
> esperadas. El pack **Lo básico del mapeo** del catálogo cubre calles,
> edificios, direcciones, comercios, pasos peatonales y paradas de
> autobús, y solo muestra información de completitud, nunca avisos.
