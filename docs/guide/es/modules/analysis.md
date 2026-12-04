# Análisis (módulo)

[English](../../modules/analysis.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo funciona, pero todavía le falta
> mucho y puede cambiar. Revisa lo que hace antes de subir los cambios.

Este módulo mide lo completos que están los datos cargados y su calidad,
para que sepas qué te conviene mapear después. Solo lee los datos, no cambia nada.
Actívalo en Ajustes → Módulos → Análisis y tendrás la pestaña **Análisis**
en el panel izquierdo.

- En la lista junto a **Analizar** eliges qué revisar: todos los datos,
  la vista, la selección o lo que hay dentro de un área (selecciona un
  límite, un multipolígono o una vía cerrada). El análisis corre en segundo plano mientras editas y
  muestra tres apartados.
  - **Resumen**, con recuentos, errores y advertencias, objetos sin
    etiquetas y la antigüedad de las últimas ediciones.
  - **Problemas**, agrupados por código. Lo que encuentran los packs
    cuenta en todos los datos, editados o no.
  - **Clases**: para cada clase de los packs de ontología activados, sus
    objetos, los que no encajan en el pack, los que no llevan todas las
    claves que deberían y las claves que fallan. Cada pack se pliega, y
    las clases en las que todo encaja quedan aparte, en una línea
    plegada. Después vienen los
    elementos de calidad y las valoraciones de accesibilidad.

  Haz clic en cualquier número y se seleccionan sus objetos. Después
  puedes recorrerlos uno a uno con anterior y siguiente, arriba de la
  pestaña: cada uno se encuadra y se selecciona, y el panel derecho te
  dice qué le falta.
- **Mapa de calor**, el botón junto a Exportar y Comparar, activa una
  cuadrícula bajo los datos que sombrea cada celda según
  una medida, como objetos, proporción con problemas, claves que faltan,
  proporción que no encaja en su clase, sin etiquetas, antigüedad
  mediana… Cuanto más oscura, más trabajo queda. La
  cuadrícula se actualiza a medida que editas. Donde hay celdas, un clic
  elige una celda y se seleccionan sus objetos (con Mayús+clic se añaden
  a la selección); ahí no puedes elegir los objetos de debajo uno a uno,
  y arrastrar mueve el mapa. Con **Opacidad** decides cuánto se ve el
  mapa debajo. Un pack con valoraciones
  de accesibilidad añade una opción por perfil («Desfavorable o peor:
  Usuario de silla de ruedas»): la proporción de los objetos que ese
  perfil valora con nivel 2 o peor, o que no puede pasar.
- **Huecos de cobertura** busca lugares que probablemente aún no están
  mapeados, para que los revises, como zonas residenciales sin edificios,
  calles sin direcciones, calles con un lado del que no se sabe nada de
  aceras (sin etiqueta de acera ni una acera dibujada a lo largo) o
  elementos de una capa de referencia abierta que no tienen nada cerca en
  OSM. Quedan marcados en el mapa para revisarlos uno a uno; la x los
  quita.
- **Exportar** guarda lo que se ha medido en JSON, CSV o GeoJSON. Objetos
  con sus clases (GeoJSON) guarda cada objeto del que un pack dice algo,
  con sus clases, si encaja, las claves que fallan y su nivel en cada
  perfil, para abrirlo en QGIS o compartirlo con un proyecto.
- **Comparar…** lee una exportación JSON que hiciste antes de la misma zona
  y muestra, encima del resumen, lo que ha cambiado desde entonces: objetos,
  problemas, problemas por tipo y, en cada clase, los que no encajan o están
  incompletos. Vuelve a analizar para ver cuánto ha avanzado tu trabajo; la
  x deja de comparar.

![La pestaña Análisis después de Analizar, el resumen, los problemas por tipo y la cuadrícula que sombrea el mapa según lo incompleto que está](../images/analysis.jpg)

**Compleción** necesita el módulo Ontologías y un pack con esas
clases. **Lo básico del mapeo**, del catálogo, abarca calles, edificios,
direcciones, tiendas y más. Además, solo añade información, nunca
advertencias.
