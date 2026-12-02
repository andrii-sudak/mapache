# Transporte público (módulo)

[English](../../modules/public-transport.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo funciona, pero todavía le falta
> mucho y puede cambiar. Revisa lo que hace antes de subir los cambios.

Este módulo sirve para las rutas de autobús con el esquema PTv2
(`public_transport:version=2`). Actívalo en Ajustes → Módulos → Transporte
público. Sus herramientas están en Herramientas → Transporte público, y sus
paneles aparecen cuando seleccionas una ruta, una línea o un área de
parada.

- **Nueva ruta** (también en el menú radial de una parada) crea una ruta
  PTv2. Primero te pide, en un pequeño formulario, el vehículo, el número
  (`ref`), la red, el operador y el color, y luego abre **Editar en el
  mapa**.
- **Editar en el mapa**. Haz clic en las paradas o andenes en orden, y la
  ruta se traza entre ellos por calles por las que puede circular el
  vehículo. Si quieres que pase por otra calle, haz clic en esa calle, junto
  a la ruta. La tecla de borrar (⌫) deshace el último clic, y Enter o Esc terminan.
- Al seleccionar una ruta ves un resumen que te dice si las vías están conectadas, si
  las paradas van en orden, si los roles son correctos y si se respetan los
  sentidos únicos. También ves sus **Paradas** y **Vías**, y en el mapa
  aparecen flechas, las paradas numeradas y los huecos en rojo.
- **Rellenar huecos** cierra los huecos por el camino más corto que puede
  usar el vehículo. **Invertir** le da la vuelta a la ruta. **Ordenar
  miembros** y **Corregir roles de la ruta** ponen en orden sus miembros.
- Una **línea** (`type=route_master`) muestra sus rutas y si concuerdan
  entre sí. **Crear línea** crea una a partir de una ruta, y **Crear ruta
  de vuelta** copia una ruta en sentido contrario y la añade a la línea.
- Un **área de parada** muestra sus paradas, sus andenes y las rutas que
  paran ahí.

![Una ruta de autobús seleccionada, sus paradas numeradas en el mapa, y sus comprobaciones y paradas en el panel](../images/public-transport.jpg)

El validador te avisa de huecos, paradas fuera de orden, roles
incorrectos, vías por las que no pueden pasar los autobuses y etiquetas que
faltan. Las rutas PTv1, en cambio, se quedan como están.
