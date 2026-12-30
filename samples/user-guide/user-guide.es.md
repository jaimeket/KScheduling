# Guía de usuario de KScheduling

**Del guion al plan de rodaje, con *Dracula***

[English](user-guide.md) · Español

![El tablero de Dracula, en Whitby](images-es/04-board-days.png)

Esta guía lleva una película por todo KScheduling: desde el guion hasta los informes que recibe el equipo. Es para
ayudantes de dirección, jefes de producción, coordinadores y cualquiera que esté aprendiendo a hacer un plan de rodaje.
No hace falta haber usado antes un programa de este tipo.

Los capítulos siguen el orden del trabajo. Puedes leerlos como un curso o ir directamente al que necesites.

| | Capítulo | Qué sabrás hacer |
|---|---|---|
| 1 | [Empezar](#1-empezar) | Abrir el ejemplo, orientarte en la ventana y guardar con seguridad |
| 2 | [Traer el guion](#2-traer-el-guion) | Importar un guion, una revisión o una hoja de cálculo |
| 3 | [Desglosar](#3-desglosar) | Anotar lo que necesita cada escena |
| 4 | [Montar el tablero](#4-montar-el-tablero) | Convertir las tiras en días de rodaje |
| 5 | [Diseñar las tiras](#5-diseñar-las-tiras) | Elegir qué muestra una tira, y sus colores |
| 6 | [Ponerle fechas](#6-ponerle-fechas) | Fijar fechas, festivos, traslados y eventos |
| 7 | [Leer el Day-Out-of-Days](#7-leer-el-day-out-of-days) | Ver quién trabaja, espera y viaja |
| 8 | [Cuidar los elementos](#8-cuidar-los-elementos) | Ordenar nombres, números, vínculos e imágenes |
| 9 | [Resolver conflictos y alertas](#9-resolver-conflictos-y-alertas) | Encontrar los choques y quitarlos |
| 10 | [Enviar los informes](#10-enviar-los-informes) | Hacer PDF, Excel y papel para cada departamento |
| 11 | [Trabajar más rápido](#11-trabajar-más-rápido) | Dividir la pantalla, buscar y reemplazar |
| 12 | [A tu gusto](#12-a-tu-gusto) | Tema, idioma y teclado |
| | [Palabras de esta guía](#palabras-de-esta-guía) | |

### La película

*Dracula* es un largometraje adaptado para esta guía a partir de la novela de Bram Stoker. Es lo bastante grande como
para tener problemas de verdad:

| | |
|---|---|
| Guion | 58 escenas, 94 6/8 páginas |
| Unidad principal (*Main Unit*) | 29 días de rodaje, del lunes 5 de abril al martes 18 de mayo de 2027 |
| Segunda unidad (*Second Unit*) | 5 días de rodaje: el barco en el tanque de agua, el lobo, el río y el camino |
| Reparto | 19 personajes, de Jonathan Harker (1) al posadero, *Innkeeper* (19) |
| Lugares | Dos platós, un tanque de agua, Hertfordshire, Whitby, Londres, Surrey, Sussex y Rumanía |
| Para que lo resuelvas tú | 5 conflictos, 3 alertas y una escena sin localización |

La película está en inglés: los nombres, los decorados y las notas que verás en las imágenes son los del archivo. Todo
lo demás, el programa y los informes, está en español.

Los archivos están en la carpeta `samples/dracula` del proyecto:

| Archivo | Qué es |
|---|---|
| `dracula.ksched` | El plan terminado, que se usa en casi todos los capítulos |
| `dracula.fdx` | El guion, en formato Final Draft |
| `dracula-blue.fdx` | La revisión azul del guion |
| `dracula-pickups.csv` | Seis planos de detalle, en una tabla |
| `pictures` | Imágenes para adjuntar a escenas y elementos |

### Cómo leerla

- Las palabras en **negrita** son las que ves en la pantalla. **Archivo > Guardar** es la orden Guardar del menú
  Archivo.
- Los atajos son los del Mac. En Windows y Linux, pulsa Ctrl donde la guía dice Cmd.
- Si KScheduling está en inglés, haz clic en la rueda dentada, arriba a la derecha, y elige **Español** en
  **Language**.
- Hay tres tipos de nota aparte del texto:

> **Pruébalo.** Un ejercicio corto con *Dracula*.

> **Consejo.** Una forma más rápida o más segura.

> **Cuidado.** Algo que te puede sorprender.

---

## 1. Empezar

### La pantalla de inicio

![La pantalla de inicio](images-es/01-home.png)

KScheduling se abre en Inicio. A la izquierda se empieza un plan: uno nuevo, uno desde plantilla, un archivo que ya
tienes, el ejemplo corto *Night Train* o una visita guiada por él. A la derecha están los últimos planes que has usado.
**Ver > Inicio** te trae aquí en cualquier momento.

> **Pruébalo.** Copia la carpeta `samples/dracula` en tu escritorio, para que el original quede como está. Elige
> **Abrir...** y busca `dracula.ksched` en tu copia.

### La ventana

![El tablero, con las barras de encima](images-es/04-board.png)

De arriba abajo:

1. **Los menús y el nombre del plan.** Puede haber varios planes abiertos. Haz clic en el nombre para pasar de uno a otro,
   o pulsa Ctrl+Tab. Un punto y la palabra *modificado* indican que hay cambios sin guardar.
2. **La bandera y el triángulo**, arriba a la derecha. Cuentan las alertas y los conflictos. Al lado están deshacer,
   rehacer y **Preferencias** (la rueda dentada).
3. **Siete pestañas**: Desglose, Tablero, Calendario, Day-Out-of-Days, Elementos, Alertas e Informes. Se abren con Cmd+1 a
   Cmd+7. El botón del extremo derecho divide la pantalla.
4. **Tablero y subtablero.** Lo que elijas aquí vale para todas las pestañas.
5. **Las herramientas de la pestaña** y, debajo, el trabajo.
6. **La línea de abajo**: tiras, páginas y días del subtablero, y qué hizo la última orden.

Todas las pestañas muestran el mismo plan. Mueve una escena en el tablero, y el calendario, el Day-Out-of-Days y los
informes cambian con ella.

> **Consejo.** Todo se puede deshacer, tantos pasos como quieras: Cmd+Z, y Shift+Cmd+Z para rehacer. Prueba sin
> miedo.

### Empezar tu película

![El menú Archivo](images-es/01-file-menu.png)

**Archivo > Nuevo plan** te da un plan vacío con 24 categorías, de Reparto a Música.

**Archivo > Nuevo desde plantilla...** empieza más cerca del trabajo:

![Las cinco plantillas](images-es/01-templates.png)

| Plantilla | Orden | Un día son |
|---|---|---|
| Largometraje | Localización, I/E, momento del día | 4 páginas |
| Serie por episodios | Localización, decorado, momento del día. El episodio está en cada tira | 7 páginas |
| Anuncio o videoclip | Localización, decorado, escena. Tiene categorías de producto, agencia y estilismo | 12 horas |
| Serie vertical | Localización, decorado, día del guion, con muchos episodios cortos | 12 páginas |
| Multicámara | Episodio, escena. Tiene subtableros para el prerrodaje y la noche de grabación | 12 páginas |

El orden y el tamaño del día son solo lo que proponen las ventanas al principio. Cuando una producción ya tiene su forma
de trabajar, consérvala con **Archivo > Guardar como plantilla**: las categorías, los diseños, los colores y los tableros,
sin las escenas.

### Guardar, y no perder el trabajo

- **Guardar** (Cmd+S) escribe un archivo `.ksched`. Las imágenes que adjuntas van dentro, así que basta con enviar un
  solo archivo.
- Mientras trabajas se escribe una **copia de recuperación**, más o menos un segundo después de cada pausa. Si el ordenador se
  apaga, la próxima vez se te ofrece **Recuperar** lo que no se guardó.
- Cada vez que guardas queda además una **copia de seguridad** con su fecha. **Archivo > Restaurar una copia de
  seguridad...** abre una como plan nuevo y no toca tu archivo.
- En **Preferencias** puedes hacer que tu archivo se guarde automáticamente. Al principio está desactivado.

---

## 2. Traer el guion

### Importar las escenas

**Archivo > Importar guion...** lee un guion de Final Draft (`.fdx`) o una exportación de rodaje (`.sex`) de otro
programa.

![Dracula recién importada](images-es/02-imported.png)

Cada encabezado de escena se convierte en una **hoja de desglose**: interior o exterior, decorado, momento del día, número y
páginas. Quien habla pasa al reparto de esa escena. Si el guion llevaba etiquetas de Final Draft, la utilería, los
especialistas, los animales y lo demás llegan también a sus categorías, como aquí.

> **Pruébalo.** Elige **Archivo > Nuevo plan**, luego **Archivo > Importar guion...**, y busca `dracula.fdx`. La línea de
> abajo dice *Se importaron 58 escenas*. Deja abierto este plan: se usa en el capítulo 4.

> **Cuidado.** Un guion dice quién *habla*, no quién *está*. En la escena 14 Harker no dice nada y el Conde duerme; los
> dos aparecen porque el guion estaba etiquetado. Busca en cada escena a quien no habla antes de fiarte del
> Day-Out-of-Days.

Las escenas nuevas aún no están en ningún día de rodaje. Esperan en el **Boneyard**, que está en el menú
**Subtablero**:

![58 tiras en el Boneyard](images-es/02-boneyard.png)

### Importar una revisión

Los guiones cambian cuando ya los has planificado. **Archivo > Importar revisiones...** compara la nueva versión con el
plan, escena por escena según su número, y muestra las diferencias. Hasta aquí no ha cambiado nada.

![Lo que cambian las páginas azules](images-es/02-revisions.png)

- Las escenas **añadidas** irán al Boneyard.
- Las **cambiadas** conservarán su sitio en el tablero, con las páginas, el encabezado o el reparto nuevos.
- Las **eliminadas** quedarán como omitidas. Las puedes recuperar.
- Desmarca una escena, o una de sus líneas, para dejarla como está.
- Los actores que ya no hablan en una escena aparecen en la lista, pero sin marcar. Puede que sigan allí de pie.

Dale a la revisión un nombre, un color de página y una fecha, y pulsa **Aceptar cambios**. Con un solo deshacer vuelve
todo.

> **Pruébalo.** En `dracula.ksched`, importa `dracula-blue.fdx`. La escena del puerto (24) es más larga y ahora sale Lucy.
> La escena 29 pasa de la noche al anochecer. Hay una escena nueva en casa del guarda, *Keeper's Lodge* (34A), y se
> cortan los muelles de Londres (51). Acepta y mira en el Boneyard:

![El Boneyard después de las páginas azules](images-es/02-revised-boneyard.png)

La escena nueva espera un día. La omitida se queda ahí, en gris, y no cuenta para nada. Ahora pulsa Cmd+Z, para que el
resto de la guía coincida con tu pantalla.

> **Cuidado.** Si has dividido una escena en dos días, la revisión actualiza todas las partes, pero las páginas nuevas las
> repartes tú. La ventana te avisa cuando hace falta.

### Importar una tabla

Las listas de la segunda unidad, los recursos y los planos de detalle suelen llegar en una tabla. Guárdala como CSV y usa
**Archivo > Importar tabla (CSV)...**

![Qué es cada columna de la tabla](images-es/02-import-table.png)

KScheduling intenta adivinar qué contiene cada columna y muestra un ejemplo al lado. Corrige las que estén mal y elige
**No importar** para las que no necesites. Dentro de una celda, separa los nombres con comas. `35 x Passengers` es una
cantidad de 35.

> **Cuidado.** Cada fila se convierte en una escena *nueva*, aunque su número ya esté en el plan. Para cambiar escenas que
> ya existen, usa Importar revisiones.

### Archivos para otros programas

**Archivo > Exportar** escribe el desglose o el Day-Out-of-Days como CSV, y el plan como `.sex` (escenas y elementos) o
`.uss` (Universal Schedule: también los tableros, los días y los calendarios). Si algo no cabe en el archivo, la línea de
abajo dice qué ha quedado fuera. **Archivo > Importar Universal Schedule (.uss)...** abre uno de esos archivos como plan
nuevo.

---

## 3. Desglosar

La pestaña **Desglose** (Cmd+1) tiene una hoja por escena. Lo que anotes aquí es lo que leerán todos los departamentos.

![La hoja de la escena 24](images-es/03-breakdown.png)

### Pasar de una escena a otra

Las flechas de arriba a la izquierda van de hoja en hoja. Haz clic en el nombre de la escena para saltar a otra, o en el
botón de la lista para tenerla siempre a la vista:

![La lista de escenas](images-es/03-scene-list.png)

### La cabecera

La parte de arriba tiene 17 campos. Los que más importan para el plan:

| Campo | Se escribe | Sirve para |
|---|---|---|
| **I/E**, **Mom.** | `EXT`, `NIGHT` | El color de la tira. **Mom.** es el momento del día |
| **Decorado** y **Localización** | `WHITBY HARBOUR` y `Whitby, Yorkshire` | El lugar de la historia, y el lugar al que hay que ir |
| **Pág(s)** | `2 3/8` | Cuánto hay que rodar. Una página tiene ocho octavos |
| **Tiempo de rodaje** | `06:00` | Cuánto tardarás ese día |
| **Tiempo en pantalla** | `02:00` | Cuánto durará en la película |
| **Día del guion** | `N38` | El raccord: qué día de la historia, y si es de día o de noche |
| **Unidad** | `Main Unit` | Quién la rueda |
| **Amanecer**, **Atardecer** | `05:40`, `20:25` | La luz natural del día de rodaje |

Decorado, Localización, Unidad y otros campos parecidos recuerdan lo que has escrito. Elige de la lista siempre que puedas:
para un ordenador, `Stage A` y `Stage A, Castle` son dos sitios distintos.

El bloque de color de la derecha es la fecha y el día de rodaje de la escena. Con un doble clic ves la tira en el
tablero.

> **Consejo.** Los colores de las tiras también entienden el español: DÍA, NOCHE, AMANECER o ANOCHECER.

> **Consejo.** Arrastra un campo por su nombre para moverlo, y pon primero los que más usas.

### Añadir elementos

Un **elemento** es cualquier persona o cosa que necesita una escena. Hay dos formas de añadirlo:

- **Añadir rápido** (Cmd+K): escribe un nombre, elige la categoría y pulsa Intro.
- **En el panel de una categoría**: elige de su lista, o escribe un nombre nuevo y pulsa Intro.

![Añadir rápido encuentra lo que ya tienes](images-es/03-quick-add.png)

Mientras escribes, KScheduling muestra los elementos que coinciden y que todavía no están en esta hoja. Úsalos. El mismo
caballo con dos nombres parecerá dos caballos en todos los informes.

> **Pruébalo.** En la escena 24, pulsa Cmd+K y escribe `BLACK`. La película ya tiene *Black Calèche* (la calesa negra) y
> *Black Horses* (los caballos negros). El perro, *Black Dog*, no aparece porque ya está en la escena. Borra el texto
> cuando lo hayas visto.

Pasa el ratón por un elemento para ver el botón que lo quita de la escena. **Ocultar vacías**, a la derecha, deja solo las
categorías en uso. Arrastra un panel por sus puntos para cambiar el orden.

![Solo las categorías en uso](images-es/03-hide-empty.png)

### Cuántos

La casilla pequeña junto a un elemento es su cantidad: 50 vecinos, 6 guardacostas. Déjala vacía si es uno.

La marca de al lado dice que ese número cuenta en el total del día. Si dos escenas del mismo día usan a *las mismas* 50
personas, desmárcala en la segunda. Ese día harán falta 50, no 100. Los totales que dejan algo fuera de esta manera llevan
un `*`.

### Imágenes, y otras cosas de la hoja

**Añadir imagen...**, abajo, adjunta una foto de la localización, un storyboard o un dibujo.

Arriba a la derecha, **Fusionar** une la hoja con la siguiente, y los dos botones de al lado la duplican y la eliminan.
**Nueva hoja** añade una escena que no está en el guion. **Nueva categoría** crea una categoría propia.

---

## 4. Montar el tablero

El plan se hace en la pestaña **Tablero** (Cmd+2). Cada escena es una **tira**. Su color dice dónde y cuándo ocurre:

| | Día | Noche |
|---|---|---|
| **Interior** | Blanco | Azul |
| **Exterior** | Amarillo | Verde |

El amanecer y el anochecer son rosas. Todos los colores se pueden cambiar (capítulo 5).

El orden de las tiras es el orden de rodaje. Un **corte de día** negro cierra cada jornada, con su número, fecha, tiras,
páginas y tiempo estimado.

### Un primer plan en cuatro pasos

Esto es lo que se hace con un guion recién importado.

> **Pruébalo.** Usa el plan que hiciste en el capítulo 2. (En un plan nuevo, el primer subtablero se llama
> *Sub-Board 1*.)

**Paso 1. Saca las tiras del Boneyard.** Elige **Boneyard** en el menú **Subtablero**, pulsa Cmd+A para seleccionarlo todo
y elige **Mover a > Sub-Board 1**.

![Todas las tiras, camino de Sub-Board 1](images-es/04-move-to.png)

**Paso 2. Ordena.** Ve a Sub-Board 1 y pulsa **Ordenar**. Primero por localización y luego por I/E: así queda junto todo lo
que se rueda en un mismo sitio.

![Orden por localización, y luego por interior y exterior](images-es/04-sort.png)

**Paso 3. Haz los días.** Abre la flecha junto a **Nuevo corte de día** y elige **Insertar por octavos de página**. Di cuánto
cabe en un día: cuatro páginas es lo habitual en un largometraje.

![Cuatro páginas al día](images-es/04-auto-days.png)

También puedes llenar los días por tiempo de rodaje o por tiempo en pantalla. Para eso las hojas necesitan tiempos, y un guion no
los trae.

**Paso 4. Lee el resultado.**

![Un primer plan de 32 días](images-es/04-auto-days-done.png)

*Dracula* ocupa ahora 32 días. Es un punto de partida, no un plan: mira el cementerio de Highgate, con una escena de día y otra
de noche juntas. Lo que falta lo decides tú, tira a tira.

> **Cuidado.** **Ordenar** quita los cortes de día, y al insertarlos automáticamente se reemplazan los que hay. Usa las dos
> cosas al principio, antes de colocar los días a mano.

### Mover tiras

| Para | Haz esto |
|---|---|
| Seleccionar | Haz clic en una tira. Con Cmd se añade otra; con Shift, todas las que hay entre las dos |
| Mover | Arrastra. Una línea indica dónde caerán las tiras |
| Mover lejos | **Mover a > Arriba del todo** o **Abajo del todo**, o corta (Cmd+X) y pega (Cmd+V) debajo de la tira seleccionada |
| Pasar a otra unidad | **Mover a** y el nombre del subtablero |
| Sacar del plan | **Mover a > Boneyard** |
| Abrir la hoja | Haz doble clic, o pulsa Intro |

> **Cuidado.** Para desprogramar una escena no uses la tecla Suprimir. Elimina la escena de todos los tableros, con su
> hoja de desglose. KScheduling te avisa antes, y Cmd+Z la devuelve.

Haz clic derecho en una tira para ver todo lo demás que puedes hacer con ella:

![El menú de una tira](images-es/04-context-menu.png)

### Cortes de día y rótulos

**Nuevo corte de día** cierra la jornada debajo de la tira seleccionada. En la flecha de al lado están las formas
automáticas, y también la de quitarlos todos.

![Más formas de hacer los días](images-es/04-day-break-menu.png)

Un **rótulo** (Cmd+B) es una nota entre las tiras: un traslado, una comida, una citación. Haz doble clic en él para
cambiar el texto, el color, el tamaño y la duración. La duración se suma al tiempo estimado del día. En *Dracula*, el
rótulo *NIGHT SHOOT: call 17:00* tiene una hora para la espera hasta que se pone el sol.

Un **rótulo de unidad** (Shift+Cmd+B) marca dónde empieza una unidad dentro de un día, y suma las tiras que tiene
debajo.

### Dividir una escena

Hay escenas que no caben en un día. Haz clic derecho en la tira y elige **Dividir escena...**

![La escena 9 en dos partes](images-es/04-split-scene.png)

Pon nombre a las partes y reparte las páginas. Tienen que sumar las de la escena. Cada parte es una tira propia, con el mismo
reparto y los mismos elementos. El duelo ante la puerta del castillo (escena 57) está dividido así entre el 13 y el 14 de
mayo.

### Omitir una escena

**Marcar como omitida**, en el mismo menú, manda al Boneyard una escena cortada, en gris. Conserva su desglose, pero no
cuenta para nada. **Recuperar escena omitida** la devuelve.

### Unidades: los subtableros

Un **subtablero** es una fila de tiras con sus propios días y su propio calendario. *Dracula* tiene dos: la unidad
principal, *Main Unit*, y la segunda unidad, *Second Unit*.

![Main Unit, Second Unit y el Boneyard](images-es/04-sub-board-menu.png)

En **Ajustes del subtablero** están la fecha de inicio, los días de la semana laboral y los días libres de esa unidad:

![Los ajustes de la unidad principal](images-es/04-sub-board-settings.png)

### Otro plan: los tableros

Un **tablero** es una forma completa de rodar la película. Todas las escenas están en todos los tableros, y lo que haces en
uno no afecta a los demás.

![Dos planes para la misma película](images-es/04-board-menu.png)

¿Y si se rodara primero Whitby, antes de que lleguen los veraneantes? Haz una copia con **Duplicar tablero** y mueve allí
las tiras:

![Plan B: primero Whitby](images-es/04-plan-b.png)

La bandera y el triángulo cuentan ahora para este plan: 1 alerta y 3 conflictos, en lugar de 3 y 5. Ya tienes algo que
comparar cuando te reúnas con producción.

> **Consejo.** Duplica el tablero antes de cualquier cambio grande. Si la idea es mala, elimina la copia.

### Buscar una tira

Cmd+F busca en el subtablero actual, marca lo que encuentra y lo recorre con las flechas.

![Dos tiras en el puerto](images-es/04-find.png)

---

## 5. Diseñar las tiras

El menú **Diseño** elige el aspecto de las tiras. *Dracula* tiene dos diseños. *Locations and Times* añade una línea con la
localización, el día del guion, la secuencia y el tiempo de rodaje:

![El segundo diseño, con tres líneas](images-es/04-layout-locations.png)

**Diseño > Diseñar** abre el Diseñador de tiras.

![El Diseñador de tiras](images-es/05-designer.png)

- Arrastra un campo de la lista de la izquierda a la tira. Arrastra una celda para moverla, o sácala de la tira para
  quitarla.
- Arrastra los bordes para cambiar los anchos y los altos.
- Selecciona una celda para elegir el tamaño de letra, la negrita, el color, la alineación y cuántas filas ocupa.
- La **vista previa** muestra tus propias escenas. Lo que ves aquí es también lo que se imprime.

No solo se diseñan las tiras. En **Tipo** están el corte de día, el día de rodaje y los dos rótulos:

![El corte de día tiene sus propios campos](images-es/05-designer-day-break.png)

### Colores

![Las reglas de los colores](images-es/05-strip-colors.png)

**Colores de las tiras** tiene una lista de reglas. La primera que cumple una escena le da su color, así que pon los casos
especiales por encima de los generales. La última regla, *Cualquiera* y *Cualquiera*, recoge todo lo demás.

> **Consejo.** **Exportar diseño...** guarda un diseño en un archivo para otras películas. Los colores se quedan en el plan,
> o en una plantilla.

---

## 6. Ponerle fechas

El tablero dice *día 17*. El **Calendario** (Cmd+3) dice *martes 27 de abril*.

![Abril de 2027, unidad principal](images-es/06-calendar-april.png)

Cada día de rodaje tiene una barra con su número, escenas, páginas y tiempo estimado. Debajo están las escenas, con los
números del reparto. Escribe arriba la fecha de **Inicio** y todos los días encuentran la suya. Se saltan solos los fines
de semana, los festivos y los días libres.

![Mayo de 2027, con un festivo y el traslado a Rumanía](images-es/06-calendar-may.png)

### Días en que no se rueda

Haz clic derecho en un día:

![El menú de un día](images-es/06-day-menu.png)

| Elige | Cuando | Afecta a |
|---|---|---|
| **Día libre** | Esta unidad descansa | Este subtablero |
| **Festivo de la compañía** | Nadie trabaja. En *Dracula*, el 3 de mayo | Todas las unidades |
| **Traslado de la compañía** | La compañía viaja. En *Dracula*, el 10 y el 11 de mayo | Todas las unidades |
| **Día laborable** | Has cambiado de idea | Lo que hubiera puesto |

> **Cuidado.** En esta versión, un *día de traslado* es solo una marca: los días de rodaje no lo esquivan. Marca ese mismo
> día también como **día libre** en cada subtablero, como hace *Dracula*. Lo más sencillo es hacerlo en **Ajustes del
> subtablero > Días libres**.

Los días de la semana en que trabaja la unidad están en **Acciones > Semana laboral**:

![Acciones: la semana laboral y más](images-es/06-actions.png)

### Mirar un día

Haz clic en un día para ver sus escenas, eventos y problemas. Aquí, dos unidades necesitan a Jonathan Harker el 12 de
mayo:

![12 de mayo: Harker hace falta en dos sitios](images-es/06-day-details.png)

### Eventos

Las pruebas de vestuario, los ensayos, las pruebas de cámara y los vuelos son **eventos**. Haz doble clic en un día, o pulsa
**Añadir evento**.

![Un evento nuevo](images-es/06-add-event.png)

Elige el tipo, las fechas y los elementos a los que afecta. Viaje, Prueba de vestuario y Ensayo salen también en el
Day-Out-of-Days de cada persona y cuentan como días trabajados. Prueba de cámara y Ninguno solo están en el calendario.

### Mover cosas

Arrastra una escena de un día de rodaje a otro, o un evento a cualquier día. El tablero cambia también. En el menú **Ver**
se decide qué muestran los días, y el **Filtro** de la izquierda deja una sola categoría o unos pocos elementos: es útil
cuando solo quieres ver los días de Drácula.

---

## 7. Leer el Day-Out-of-Days

El **Day-Out-of-Days** (Cmd+4), o DOOD, muestra qué días trabaja cada persona. No hay que rellenarlo. Sale del tablero y
del calendario.

![Las primeras semanas del reparto](images-es/07-dood.png)

Los códigos son los que se usan en todo el sector, con sus iniciales en inglés:

| Código | Significado |
|---|---|
| `SW` | Inicio (*start*): el primer día de trabajo |
| `W` | Trabajo (*work*) |
| `H` | Espera (*hold*): un día laborable entre dos días de trabajo, en el que el actor espera |
| `WF` | Fin (*finish*): el último día de trabajo |
| `SWF` | Un solo día: inicio y fin |
| `WD` | El último día antes de una baja (*drop*) |
| `PW` | Reincorporación (*pick-up*): el primer día después de una baja |
| `TR` `FT` `R` | Viaje, prueba de vestuario y ensayo (de tus eventos) |
| `/` | Festivo de la compañía |
| `M` | Traslado de la compañía |

Una pequeña esquina roja es una alerta en esa fecha.

Los totales de la izquierda siempre están a la vista. **Trabajo** incluye los viajes, las pruebas y los ensayos. **Total** es
Trabajo más Espera, y se acerca a lo que se paga. Lucy (4) tiene 6 días de rodaje y una prueba, así que son 7 de trabajo, 4
de espera y 11 en total.

### Esperas y bajas

Un actor que espera suele cobrar. Cuando la espera es larga, puedes darlo de baja y reincorporarlo después.

![Harker causa baja el 23 de abril y se reincorpora el 4 de mayo](images-es/07-dood-later.png)

Jonathan Harker (1) acaba el 23 de abril (`WD`) y vuelve el 4 de mayo (`PW`). Entre las dos fechas hay diez días, que es el
mínimo en este plan, así que nadie le paga por esperar. KScheduling da de baja a cada persona una vez como máximo, en el
primer hueco suficiente.

Pasa el ratón por un nombre y haz clic en el lápiz para cambiar la regla de esa persona en este subtablero:

![Las reglas de la primera novia de Drácula](images-es/07-dood-rules.png)

> **Pruébalo.** Cambia el mínimo de Harker de 10 a 11 días. La baja desaparece, y la semana del 26 de abril se llena de
> esperas. Deshazlo.

> **Cuidado.** El mínimo depende del contrato del actor y del convenio. Diez días es solo el valor con el que empieza un
> plan nuevo. Pregunta antes de contar con una baja.

### Otras vistas

**Categoría**, arriba, hace lo mismo con los animales, los vehículos, los especialistas, o con decorados y localizaciones.
¿Cuánto tiempo hay que contratar al lobo gris? Elige *Animales*.

Las dos flechas intercambian filas y columnas, para leer los días de arriba abajo:

![Lo mismo, día a día](images-es/07-dood-by-day.png)

**Ordenar** coloca las filas por ID del tablero, nombre, días trabajados o primer día. Sin ninguna regla van en el orden de
las escenas.

![Ordenar las filas](images-es/07-dood-sort.png)

**Códigos** cambia las letras, si en tu oficina usáis otras. Los informes las usan también.

![Tus propias letras](images-es/07-dood-codes.png)

---

## 8. Cuidar los elementos

La pestaña **Elementos** (Cmd+5) tiene a todas las personas y todas las cosas de la película, una sola vez. Un nombre que
corriges aquí queda corregido en todas las hojas, tiras e informes.

![El reparto](images-es/08-elements.png)

### Poner orden después de importar

1. **Une los repetidos.** Marca *THE COUNT* y *COUNT DRACULA*, pulsa **Fusionar** y elige cuál se queda. Las escenas, los
   eventos y las alertas del otro pasan a él.
2. **Mueve** lo que esté en una categoría equivocada con **Mover a**.
3. **Numera el reparto.** En **Ordenar**, elige **Mi orden** y arrastra las filas, primero los protagonistas. Luego pulsa
   **Renumerar**.
4. **Bloquea los números** con **Bloquear** cuando ya los tenga el equipo. Un número bloqueado no cambia la próxima vez que
   renumeres.

> **Consejo.** Decorado, Localización y Unidad están al final de las categorías. Fusiona aquí las dos formas de escribir una
> localización, y las tiras se ordenarán bien.

### Un elemento al completo

El lápiz abre un elemento. Lucy Westenra tiene una pestaña para cada cosa que puedes querer saber.

**Detalles**: su nombre y su ID del tablero. *Excluir del tablero* deja un elemento fuera de las tiras y de los conflictos.

![Detalles](images-es/08-element-details.png)

**DOOD**: si puede tener días de espera, con otra regla para un subtablero si hace falta.

![Días de espera](images-es/08-element-dood.png)

**Propiedades**: datos que esta categoría guarda de cada elemento. En *Dracula*, el reparto tiene preparador (*Coach*), prótesis
(*Prosthetics*) y pruebas (*Fittings*).

![Propiedades](images-es/08-element-properties.png)

**Días y fechas**: sus días de rodaje y sus eventos.

![Días de rodaje y eventos](images-es/08-element-days.png)

**Escenas**: dónde aparece y cuándo se rueda.

![Escenas](images-es/08-element-scenes.png)

**Alertas**: los días en que no puede trabajar (capítulo 9).

![Alertas](images-es/08-element-flags.png)

**Imágenes**: imágenes de referencia, con una nota. La que tiene la impresora marcada sale en el informe Detalle de
elemento.

![El anillo con el sello](images-es/08-element-images.png)

**Vínculos**: lo que siempre va detrás. El lobo gris (*Grey Wolf*) nunca trabaja sin su cuidador (*Wolf Wrangler*), así que al
añadir el lobo a una escena se añade también el cuidador.

![El lobo trae a su cuidador](images-es/08-element-links.png)

Marca **Retroactivo** para añadir el elemento vinculado a las escenas que ya tienen el primero.

### Una categoría

El lápiz junto al título de la lista abre la categoría: con qué empiezan los elementos nuevos, cuánto tiene que durar un hueco
para dar una baja, y los nombres de las propiedades.

![Los ajustes del reparto](images-es/08-category.png)

---

## 9. Resolver conflictos y alertas

KScheduling vigila dos tipos de problema.

- Un **conflicto** es la misma persona, cosa o lugar en la misma fecha y en dos unidades.
- Una **alerta** es una fecha que has marcado porque alguien no puede trabajar. Se convierte en un problema cuando una
  escena lo necesita ese día.

La bandera y el triángulo de arriba a la derecha los cuentan. Haz clic en cualquiera de los dos para ver la lista. Haz clic
en una línea de la lista para ir a la tira.

![Los problemas de Dracula](images-es/09-conflicts.png)

El triángulo cuenta todo el tablero. La bandera cuenta el subtablero que estás viendo.

### Añadir alertas

![La pestaña Alertas](images-es/09-red-flags.png)

En la pestaña **Alertas** (Cmd+6), marca los elementos, haz clic en las fechas (con Shift, todas las que hay entre dos),
elige un tipo, escribe el motivo y pulsa **Nueva alerta**. La lista de abajo muestra cuáles son un problema: *Trabaja, día
8*. **Exportar / Imprimir** lleva la lista a un informe.

> **Consejo.** Anota las alertas en cuanto se cierren los contratos, antes de colocar los días. Es más fácil planificar
> alrededor de una fecha que arreglarlo después.

### Ejercicio: deja el tablero limpio

*Dracula* tiene 3 alertas y 5 conflictos. Esta es una forma de resolverlos todos sin añadir ni un día de rodaje. Prueba antes
la tuya.

> **Consejo.** Empieza con **Duplicar tablero**, para poder comparar los dos.

**Las alertas, en la unidad principal (*Main Unit*)**

| Problema | Qué hacer | Por qué funciona |
|---|---|---|
| Quincey Morris llega en avión el 14 de abril, y trabaja en la escena 44 | Mueve la 44 al día 10, con el rótulo del ensayo. Mueve la 26 y la 47 del día 10 al día 8 | Todas son en el plató B, y Quincey ya ha llegado |
| Arthur Holmwood tiene función de teatro el 30 de abril, y trabaja en la escena 41 | Mueve la 41 al día 19, con la escena 38. Mueve la 29 del día 21 al día 20 | Las dos escenas del cementerio de Highgate quedan en un día, primero con luz y luego de noche |
| El conde Drácula tiene un día de prensa el 7 de mayo, y trabaja en la escena 39 | Mueve la 39 al día 22 | La calle de Piccadilly se junta con la casa de Piccadilly |

Mira los tiempos estimados. El día 22 es ahora de 12 horas: es posible, pero díselo a producción.

**Los conflictos, en la segunda unidad (*Second Unit*)**

| Problema | Qué hacer | Por qué funciona |
|---|---|---|
| El lobo gris y su cuidador están el 21 de abril en el zoo y en Hillingham | En el calendario de la segunda unidad, haz del 21 de abril un **día libre** y del 26 de abril un **día laborable** | El zoo se rueda después de los días de descanso del lobo |
| Jonathan Harker hace falta en dos sitios el 12 de mayo | Mueve la 53 al día 5 de la segunda unidad, con la escena 6 | La escena 56, que se queda el 12 de mayo, no tiene reparto |
| Harker y su doble hacen falta en dos sitios el 17 de mayo | Haz del 17 y el 18 de mayo **días libres** de la segunda unidad. Su día 5 pasa a ser el 19 de mayo | La unidad principal ha terminado, y todos están disponibles |

Los contadores muestran ahora 0 y 0. La unidad principal sigue teniendo 29 días y sigue terminando el 18 de mayo.

> **Cuidado.** Que no haya conflictos no significa que no haya problemas. Harker, Arthur y Drácula se quedan ahora en
> Rumanía hasta el 19 de mayo, y nadie ha reservado su vuelo de vuelta. Mira el Day-Out-of-Days después de cada cambio
> como este.

---

## 10. Enviar los informes

La pestaña **Informes** (Cmd+7) muestra las páginas tal como se imprimirán. Elige un informe a la izquierda y, debajo, sus
opciones.

![El Plan de rodaje](images-es/10-shooting.png)

### Qué informe, y para quién

| Informe | A qué responde | Suele ser para |
|---|---|---|
| **Plan de una línea** | ¿Qué rodamos, y en qué orden? | Todo el mundo |
| **Plan de una línea vertical** | ¿Quién está en cada escena, de un vistazo? | Ayudantes de dirección, casting |
| **Plan de rodaje** | ¿Qué necesita cada escena? | Todos los departamentos |
| **Informe Day-Out-of-Days** | ¿Quién trabaja cada día? | Producción, casting, administración |
| **Resumen Day-Out-of-Days** | ¿Cuántos días trabaja cada persona? | Administración, productores |
| **Total diario por categoría** | ¿Cuántos hacen falta de cada cosa al día? | Catering, transporte, vestuario |
| **Informe de desglose** | Todo sobre una escena, o sobre un día | Jefes de departamento |
| **Informe de calendario** | El rodaje, mes a mes | La pared de la oficina |
| **Lista de elementos** | ¿En qué escenas y días hace falta? | Utilería, animales, vehículos |
| **Detalle de elemento** | Todas las escenas de un elemento | Un actor, un proveedor |
| **Informe de conflictos** | ¿Dónde chocan las unidades? | Ayudantes de dirección de las dos unidades |
| **Informe de alertas** | ¿Quién no está disponible, y cuándo? | Ayudantes de dirección, casting |

![Plan de una línea](images-es/10-one-line.png)

![Plan de una línea vertical: el reparto en columnas](images-es/10-vertical.png)

![Informe Day-Out-of-Days](images-es/10-dood.png)

![Resumen Day-Out-of-Days](images-es/10-dood-summary.png)

![Total diario por categoría](images-es/10-daily-total.png)

![Informe de desglose](images-es/10-breakdown.png)

![Informe de calendario](images-es/10-calendar.png)

![Lista de elementos](images-es/10-element-list.png)

![Detalle de elemento](images-es/10-element-detail.png)

![Informe de conflictos](images-es/10-conflicts.png)

![Informe de alertas](images-es/10-red-flags.png)

### Elige qué contiene

- **Subtableros**: marca las dos unidades para tener un solo plan ordenado por fechas.
- **Desde** y **Hasta**: solo la semana que viene, por ejemplo.
- **Categorías**: cuáles aparecen.
- **Filtrar...**: solo las escenas con ciertos elementos. Para el coordinador de especialistas, marca los especialistas.
- **Diseño**: qué diseño de tira se usa.
- **Saltos de página**: continuo, o una página nueva cada día.
- **Papel**, **Tamaño de letra**, **Líneas** y el **Título**.

![Solo las escenas con los elementos elegidos](images-es/10-filter.png)

### Un informe para cada departamento

Prepara un informe una vez y consérvalo. *Dracula* tiene dos: *For Wardrobe and Makeup*, para vestuario y maquillaje, y *For
Stunts and Effects*, para especialistas y efectos.

![Vestuario y maquillaje ven solo lo suyo](images-es/10-wardrobe.png)

**Este informe > Guardar como informe nuevo...** añade tu versión a la lista. Sale siempre del plan, así que está al día
cada vez que lo abres. **Guardar ajustes...** lo escribe en un archivo, para tu próxima película.

![Este informe](images-es/10-this-report.png)

### Cabecera, portada y datos de la producción

**Datos de la producción...** tiene el título, la productora y los nombres de producción, dirección y ayudante de
dirección. **Cabecera** elige qué hay arriba y abajo en cada página, y **Editar...**, al lado, te deja escribir la tuya.
**Portada** añade una primera página con el título y los datos de la producción.

### Exportar e imprimir

**Exportar PDF** hace el archivo que se envía. **Exportar Excel** da una hoja de cálculo; no está disponible en los informes de
calendario y de desglose. En Excel, los totales del DOOD son fórmulas, así que cambian si cambias un código.

**Imprimir** pide la impresora, las copias y las páginas:

![Imprimir](images-es/10-print.png)

---

## 11. Trabajar más rápido

### Dos paneles

El botón a la derecha de las pestañas, o el menú **Ver**, abre un segundo panel. Con el tablero y el calendario uno al lado del
otro, puedes soltar una tira en una fecha:

![El tablero y el calendario](images-es/11-split-calendar.png)

Con dos tableros puedes pasar tiras de una unidad a otra. Elige otro subtablero en el segundo panel y arrastra:

![La unidad principal y la segunda unidad](images-es/11-split-board.png)

En el segundo panel también caben el desglose y las imágenes de una escena.

### Buscar y reemplazar en todas partes

**Ver > Buscar y reemplazar avanzado** busca en todo el plan por cualquier campo o categoría.

![Quince escenas tienen CASTLE en el decorado](images-es/11-find-replace.png)

Añade reglas, y elige si una escena tiene que cumplirlas todas o solo alguna. Las escenas que coinciden se marcan en rojo en el
tablero y aparecen debajo en una lista. Las páginas y el tiempo en pantalla se buscan por intervalo: todas las escenas de
menos de 4/8, por ejemplo.

Para reemplazar, marca la casilla del final de la regla y escribe el texto nuevo. Ves todos los cambios antes de
hacerlos.

> **Cuidado.** Si dejas vacío el texto nuevo, se borra: los textos se vacían y los elementos se quitan de las escenas. La
> lista de cambios muestra qué va a desaparecer.

---

## 12. A tu gusto

La rueda dentada de arriba a la derecha, o Cmd+coma, abre **Preferencias**.

![Preferencias](images-es/12-preferences.png)

- **Tema**: Oscuro, o Gris claro para una oficina con mucha luz.
- **Tamaño de la interfaz** y **Filas compactas**: más grande para leer, o más junto para ver más.
- **Idioma**: español o inglés. Los nombres de tu plan se quedan como los escribiste.
- **La semana empieza el** y **Formato de fecha**.
- **Guardado**: si tu archivo se guarda automáticamente.

![Gris claro](images-es/12-light-grey.png)

![KScheduling en inglés](images-es/12-english.png)

### Teclado

La lista está en **Ayuda > Atajos de teclado**.

![Atajos de teclado](images-es/12-shortcuts.png)

Los que conviene aprender primero:

| Teclas | Qué hacen |
|---|---|
| Cmd+1 a 7 | Ir a una pestaña |
| Cmd+Z, Shift+Cmd+Z | Deshacer, rehacer |
| Cmd+K | Añadir rápido, en el Desglose |
| Cmd+B | Rótulo, en el Tablero |
| Cmd+F | Buscar, en el Tablero |
| Cmd+X, Cmd+V | Mover tiras lejos |
| Ctrl+Tab | El siguiente plan abierto |

---

## Lista de comprobación antes de publicar el plan

- [ ] En el Boneyard solo están las escenas que deben estar. (En *Dracula*, los muelles de Londres aún no tienen
  localización.)
- [ ] La bandera y el triángulo están a 0 en todos los subtableros, o sabes por qué no.
- [ ] Ningún día es más largo de lo que puede trabajar el equipo. Recorre el **Tiempo est.** por todo el tablero.
- [ ] Hay descanso suficiente entre un rodaje nocturno y la siguiente citación.
- [ ] Quienes no hablan y los dobles están en sus hojas.
- [ ] Los festivos, los días libres y los traslados están en el calendario de cada unidad.
- [ ] Has mirado en el Day-Out-of-Days las esperas de las personas más caras.
- [ ] Los números del reparto están bloqueados.
- [ ] Los datos de la producción son correctos, y los informes llevan la fecha correcta.
- [ ] Has guardado, y has enviado los PDF y no el archivo del plan.

---

## Palabras de esta guía

| Palabra | Significado | En inglés |
|---|---|---|
| **Alerta** | Una fecha en la que un elemento no está disponible | Red flag |
| **Baja, reincorporación** | Dejar libre a un actor durante un hueco largo, y volver a llamarlo | Drop, pick-up |
| **Boneyard** | Donde esperan las escenas que no están en un día de rodaje | Boneyard |
| **Categoría** | Un tipo de elemento: Reparto, Utilería, Animales | Category |
| **Conflicto** | Dos unidades necesitan el mismo elemento en la misma fecha | Conflict |
| **Corte de día** | La línea que cierra un día de rodaje | Day break |
| **Día del guion** | El día de la historia, no el del rodaje | Script day |
| **DOOD** | Day-Out-of-Days: quién trabaja cada día | Day-Out-of-Days |
| **Elemento** | Cualquier persona, cosa o lugar del plan | Element |
| **Espera** | Un día en que el actor espera entre días de trabajo | Hold |
| **Hoja de desglose** | La página de una escena, con todo lo que necesita | Breakdown sheet |
| **ID del tablero** | El número de un personaje u otro elemento en tiras e informes | Board ID |
| **Octavo** | La octava parte de una página de guion, la medida habitual de una escena | Eighth |
| **Omitida** | Cortada del guion, conservando su número | Omitted |
| **Rótulo** | Una nota entre las tiras, como un traslado | Banner |
| **Subtablero** | Las tiras y el calendario de una unidad | Sub-Board |
| **Tablero** | Un plan completo para rodar todas las escenas | Board |
| **Tira** | Una escena en el tablero | Strip |

---

*Dracula*, tal como se usa aquí, es una adaptación original escrita para KScheduling a partir de la novela de Bram Stoker
(1897), que es de dominio público. Todos los nombres de empresas, unidades y acuerdos son inventados; los lugares son reales,
y ninguno tiene relación con este proyecto. KScheduling es software libre con licencia MIT.
