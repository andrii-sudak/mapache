# Ontologías (módulo)

[English](../../modules/ontologies.md) · Español

> [!NOTE]
> **En fase inicial.** Este módulo funciona, pero todavía le falta
> mucho y puede cambiar. Revisa lo que hace antes de subir los cambios.

Un **pack de ontología** describe tipos de cosas, llamados clases (por
ejemplo, Acera ⊂ Sendero), y lo que debería llevar cada una. Mapache
comprueba los objetos con los packs que actives. Activa el módulo en
Ajustes → Módulos → Ontologías; ahí también gestionas los packs, que
empiezan todos desactivados.

- **Consigue packs** del catálogo (Lo básico del mapeo, la ontología de
  caminos peatonales de OpenSidewalkMap, el
  [OpenSidewalks Schema](https://github.com/OpenSidewalks/OpenSidewalks-Schema)…),
  desde una dirección web o desde un archivo. También puedes crear uno a
  partir de la wiki de OSM o de los preajustes. Si la licencia de un pack no
  es abierta, solo se instala cuando la aceptas.
- **Comprueba un objeto**. El panel **Ontologías** muestra sus clases en
  cada pack y lo que no encaja, con los motivos que da el pack (falta una
  clave, un valor está fuera de rango, un cruce no tiene bordillos…). En
  los objetos que editas, esos avisos también salen en la pestaña
  Problemas, bajo el nombre del pack. Mapache solo propone arreglos cuando
  no hay ninguna duda, y no escribe nada hasta que haces clic.
- **Comprueba un área**. La pestaña **Conformidad** (en el panel
  izquierdo) revisa todos los datos, la vista o la selección. Para cada
  clase, te dice qué proporción encaja y qué claves fallan. Haz clic en un
  número para seleccionar esos objetos.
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
[`ontologies/README.md`](../../../../ontologies/README.md).
