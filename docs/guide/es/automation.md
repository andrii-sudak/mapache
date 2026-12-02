# Automatización

[English](../automation.md) · Español

> [!IMPORTANT]
> **Con la automatización es fácil hacer cambios grandes, y OpenStreetMap
> tiene reglas para ellos.** Cambiar muchos objetos a la vez (con una
> macro, un programa o un agente de IA) es una edición automatizada, y la
> comunidad espera que se acuerde antes. Las ediciones automatizadas
> hechas sin cuidado son difíciles de deshacer y se tratan como
> vandalismo. Antes de subir cambios así, ten en cuenta lo siguiente.
>
> - Sigue el [código de conducta de ediciones
>   automatizadas](https://wiki.openstreetmap.org/wiki/ES:Automated_Edits_code_of_conduct).
>   Documenta en la wiki lo que piensas hacer, coméntalo con la comunidad
>   a la que afecta (el [foro de OSM](https://community.openstreetmap.org)
>   y los canales de tu país o tu ciudad) y espera a que haya acuerdo.
> - Si los datos vienen de otra fuente, también se aplican las [guías de
>   importación](https://wiki.openstreetmap.org/wiki/ES:Import/Guidelines),
>   y su licencia tiene que ser compatible con la de OpenStreetMap.
> - Revisa cada cambio antes de subirlo. Eres responsable de lo que
>   subes, sin importar quién hizo la edición, aunque haya sido un agente
>   de IA.
>
> Las correcciones que revisas una a una son mapeo normal. Si tienes
> dudas, pregunta antes. Consulta también las [buenas
> prácticas](https://wiki.openstreetmap.org/wiki/ES:Good_practice).

Todo lo que hace la interfaz es una acción, y esas mismas acciones
funcionan también sin ventana, desde un agente de IA, desde la línea de
comandos o desde un programa tuyo. Para verlas todas, usa
`mapache-cli actions`. Ninguna sube nada nunca. Eso solo lo haces tú,
desde la app.

`mapache-cli` viene con Mapache. En Linux y en Windows está junto a
`mapache`, y en macOS está dentro de la app, en
`/Applications/Mapache.app/Contents/MacOS/mapache-cli`. Usa su ruta
completa o añade su carpeta a tu `PATH`.

## Agentes de IA (MCP)

`mapache-cli mcp` es un servidor de [Model Context Protocol](https://modelcontextprotocol.io),
así que cualquier cliente MCP puede trabajar con Mapache. En Ajustes >
Automatización (también en Automatización > Agentes de IA…), dentro de
**Conectar un cliente MCP**, tienes lo que va en la configuración del
cliente, con la ruta completa de `mapache-cli` en tu equipo y el acceso
que elijas. Está en JSON y también como comando y argumentos, para los
clientes que los piden así. Cópialo en la configuración del cliente y
reinícialo. El JSON se ve así.

```json
{"mcpServers": {"mapache": {"command": "mapache-cli", "args": ["mcp", "--allow", "files"]}}}
```

Ahí mismo puedes hacer varias cosas.

- Activar o desactivar los agentes. Si están desactivados, al agente que
  se conecte se le dice, y también dónde activarlos.
- Elegir qué pueden hacer además de trabajar con los datos abiertos, como
  abrir y guardar archivos o usar la red. Si un agente necesita algo que
  no le diste, Mapache te lo pregunta en ese momento.
- Elegir si Mapache te pregunta antes de dejar entrar a cada uno. Cuando
  pregunta, puedes pedirle que no vuelva a preguntar por ese cliente.
- Ver los agentes conectados, cada uno con **Desconectar** (también
  aparecen en la barra de estado), y, en **Actividad reciente**, lo que
  hicieron hace poco.

Si Mapache está abierto, el agente trabaja con los datos que tienes
abiertos. Verás sus ediciones en el mapa a medida que las hace, y en
Historial aparecen marcadas como suyas. En Cambios por subir, lo de cada
agente va en un grupo aparte, debajo de lo tuyo, con **Deshacer sus
cambios**. Un icono de persona señala lo que cambiaron los dos, y la
revisión te avisa de que un agente hizo parte de los cambios. Si Mapache
está cerrado, el agente trabaja en una sesión propia.

Todo lo que puede hacer un agente, y todas las acciones, está en
[Acciones y herramientas MCP](actions-and-mcp.md).

## Listas de acciones

`mapache-cli do` ejecuta una lista de acciones, una tras otra. Esta guarda
en GeoJSON las tiendas que no tienen horario, para revisarlas en tu
próximo paseo.

```sh
mapache-cli do file.open '{"path":"city.osm.pbf"}' \
               selection.query '{"query":"shop -opening_hours"}' \
               data.export_geojson '{"path":"to-visit.geojson"}'
```

La app también guarda listas así, como macros. Automatización → Guardar
pasos como macro… muestra lo que hiciste en la sesión y guarda los pasos
que marques. Abrir y guardar archivos y las descargas quedan fuera salvo
que los marques, para que la macro trabaje con lo que esté abierto donde
se ejecute. Automatización → Ejecutar macro… te muestra qué hace una macro y
si abre archivos o usa la red antes de ejecutarlo, y después cómo fue.
Sus ediciones son un solo paso que puedes deshacer. Si una macro cambia
10 objetos o más, te recuerda que es una edición automatizada, y la
revisión antes de subir te ofrece marcar así el conjunto de cambios
([Comprobar y subir](checking-and-uploading.md)).

## Para programadores (serve)

`mapache-cli serve` lee una acción por cada línea de stdin y responde con
una línea en stdout. Entre una línea y otra, la sesión se mantiene. A
diferencia de una lista, tu programa ve cada respuesta antes de decidir el
siguiente paso. Para solo leer datos de OSM, Python ya tiene sus librerías
(pyosmium, osmnx). `serve` sirve para usar lo que sabe Mapache, como su
validador (con tus reglas), sus herramientas de edición, los preajustes y
las marcas o los módulos. Este ejemplo guarda en un CSV cada problema que
encuentra el validador, con el arreglo que Mapache propone para cada uno.

```python
import csv, json, subprocess
p = subprocess.Popen(["mapache-cli", "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(action, **params):
    p.stdin.write(json.dumps({"action": action, "params": params}) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["ok"]
call("file.open", path="city.osm")
with open("issues.csv", "w", newline="") as f:
    out = csv.writer(f)
    out.writerow(["severity", "message", "objects", "fix"])
    for i in call("data.validate", scope="all"):
        fix = i["fix"]["label"] if i["fix"] else ""
        out.writerow([i["severity"], i["message"], " ".join(i["ids"]), fix])
```

Si lo maneja un programa que no escribiste tú, dale solo el acceso que
necesite, por ejemplo con `--allow files,network` o `--allow none`.

## Comandos de mapache-cli

| Comando | Qué hace |
| --- | --- |
| `mapache-cli actions [palabras]` | Lista las acciones (las que tienen esas palabras en su id, nombre o categoría), con sus parámetros y el acceso que necesitan |
| `mapache-cli describe <acción>` | Una acción completa, con lo que hace, sus parámetros y a qué accede |
| `mapache-cli do <acción> [json] …` | Ejecuta acciones en orden |
| `mapache-cli macro <archivo.json>` | Ejecuta una macro guardada desde la app (una lista de acciones) |
| `mapache-cli serve [--allow …]` | Una acción por línea, para tus programas |
| `mapache-cli mcp [--allow …]` | El servidor MCP para agentes de IA |
| `mapache-cli login`, `logout`, `whoami` | Tus cuentas de OSM, las mismas que usa la app |
| `mapache-cli stats <archivo>…` | Mide cuánto tardan en cargar los archivos |

Si ejecutas `mapache-cli` sin ningún comando, te muestra esta lista.

## Si algo no funciona

- **El agente dice que los agentes de IA están desactivados.** Actívalos
  en Ajustes > Automatización.
- **El agente trabaja pero no ves nada en el mapa.** Mapache no estaba
  abierto cuando empezó, así que trabaja en una sesión propia. Abre
  Mapache y su siguiente llamada irá a la app.
- **Dice «Los agentes de IA se conectan a la otra ventana de Mapache».**
  Solo una ventana atiende a los agentes, la primera que abriste. Cierra
  la otra o usa esa.
- **Una llamada necesita archivos o la red.** Mapache te lo pregunta en
  ese momento. Para que no te pregunte más, márcalos en Ajustes >
  Automatización.
- **macOS no deja ejecutar `mapache-cli` desde la Terminal.** Igual que
  con la app la primera vez, permítelo en Ajustes del Sistema →
  Privacidad y seguridad.
- **El enlace Guía de automatización no abre.** Lleva a la página del
  proyecto en GitHub, y esta página es esa misma guía.
