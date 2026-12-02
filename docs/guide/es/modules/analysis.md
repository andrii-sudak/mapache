# Análisis (módulo)

[English](../../modules/analysis.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo funciona, pero todavía le falta
> mucho y puede cambiar. Revisa lo que hace antes de subir los cambios.

Este módulo mide lo completos que están los datos cargados y su calidad,
para que sepas qué te conviene mapear después. Solo lee los datos, no cambia nada.
Actívalo en Ajustes → Módulos → Análisis y tendrás la pestaña **Análisis**
en el panel izquierdo.

- Con **Analizar** revisas todos los datos, la vista, la selección o lo
  que hay dentro de un área (selecciona un límite, un multipolígono o una
  vía cerrada). El análisis corre en segundo plano mientras editas y
  muestra tres apartados.
  - **Resumen**, con recuentos, errores y advertencias, objetos sin
    etiquetas y la antigüedad de las últimas ediciones.
  - **Problemas**, agrupados por código.
  - **Compleción**, que cuenta, para cada clase de los packs de ontología
    activados, cuántos objetos llevan las claves que deberían.

  Haz clic en cualquier número y se seleccionan sus objetos.
- **En el mapa**, una cuadrícula bajo los datos sombrea cada celda según
  una medida, como objetos, proporción con problemas, claves que faltan, sin
  etiquetas, antigüedad mediana… Cuanto más oscura, más trabajo queda. La
  cuadrícula se actualiza a medida que editas.
- **Huecos de cobertura** busca lugares que probablemente aún no están
  mapeados, para que los revises, como zonas residenciales sin edificios,
  calles sin direcciones o elementos de una capa de referencia abierta que
  no tienen nada cerca en OSM.
- **Exportar** guarda lo que se ha medido en JSON, CSV o GeoJSON.

![La pestaña Análisis después de Analizar, el resumen, los problemas por tipo y la cuadrícula que sombrea el mapa según lo incompleto que está](../images/analysis.jpg)

**Compleción** necesita el módulo Ontologías y un pack con esas
clases. **Lo básico del mapeo**, del catálogo, abarca calles, edificios,
direcciones, tiendas y más. Además, solo añade información, nunca
advertencias.
