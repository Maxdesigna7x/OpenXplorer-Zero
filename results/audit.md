# Auditoría de OpenXplorer Zero sin GTK

Véase también la [auditoría de arquitectura y reutilización](../ARQUITECTURA.md).

## Qué se retiró

El lanzador ejecuta directamente el binario de Rust. La opción histórica `--full` abre el mismo programa. Se retiraron la llamada a la otra interfaz, sus manifiestos y sus artefactos de la carpeta de Zero. Se conservan como referencias independientes en [OpenXplorer-Zero-anterior](../../OpenXplorer-Zero-anterior). La comparación de rendimiento es la única prueba que ejecuta las versiones antiguas.

- [Cargo](crates.txt) y [enlazado dinámico](ldd.txt) sin GTK, GDK, libadwaita ni WebKit. Se comprueban también los mapas de memoria y los procesos hijos del hilo principal al recorrer los diálogos. Se abrió Configuración desde una copia aislada del binario. El programa sigue usando GLib, GIO, SQLite y servicios de escritorio. Los nombres de D-Bus org.gtk.vfs pertenecen a GVfs.
- [Validación general](verify.log) con siete pruebas unitarias de la interfaz y 123 comprobaciones registradas con OK. Varias comprueban pasos del mismo recorrido. Se usaron perfiles desechables, Mutter y D-Bus privados. El gestor y el portal del equipo permanecieron intactos.
- [Diálogos](dialogs.log) y [guion](../tools/dialogs.py). Se comprobó la apertura de 18 destinos, entre ellos la pestaña Configuración, la navegación por teclado y el cierre. Se validaron también el destino de un enlace, el modo 0600, el contenido comprimido y extraído, el texto del portapapeles y la preferencia persistida de vista previa. Abrir un panel no verifica todas sus opciones.
- [Integración](desktop.log). FileManager1 muestra dos selecciones en pestañas independientes, abre carpetas y propiedades. El selector del portal devuelve la URI elegida, propone un nombre sin crear el archivo, devuelve una casilla y una opción de lista y responde a cancelación. Se bloquearon el arrastre y el pegado de archivos durante la selección y se corrigió la aceptación de una ruta escrita con una selección previa.
- [Sesiones y navegación](extended.log), [arrastre interno](drag.log) y [arrastre entre dos procesos](interop.log). Crear, renombrar, deshacer y rehacer, copiar y mover con colisión, papelera con restauración, pestañas, paneles, búsqueda, árbol, índice, ZIP y maximización.
- [Protocolo Wayland](../tools/protocol.py). Socket privado, 20 configuraciones por recorrido con y sin escala fraccionaria, mensajes parciales, liberación tardía de búferes, 40 pings por recorrido, cierre y desconexión. Se simuló la composición de texto y se comprobó el nombre final en disco. Falta validación con un IME real en varios monitores.
- [Comparación visual](visual.log) con las capturas anteriores de Zero a 1080 × 620. El registro incluye el recuento de píxeles distintos en la vista oscura, de iconos y clara. Las fechas y los iconos pueden diferir. Es una comprobación de tres vistas, sin evaluar todos los estados o diálogos. [Propiedades](properties.png) · [Ajustes](settings.png).

## Pruebas de la biblioteca

- [Biblioteca ox-core](ox_core.log). 1.387 pruebas correctas, cero fallos y tres mediciones opcionales del índice omitidas por la propia batería. Se utilizó un perfil temporal y un bus privado. El ensayo de portapapeles usa los módulos de la etiqueta local v2.0.0 de la original, extraídos a una carpeta temporal.

## Recorridos de la interfaz

- [Navegación con teclado y ratón](navigation.log) en Mutter con el [guion de prueba](../tools/navigation.py). Se abre [Configuración](settings.png) por el engranaje y Ctrl+, se recorren las ocho categorías, se busca un ajuste y se cambia el tema de ida y vuelta. Al volver se comprueba que el archivo de origen siga seleccionado.
- [Opciones de carpeta](folder-options.png) desde el menú «…». Se prueban General, Vista y Buscar, descartar un borrador y guardar la búsqueda por contenido mientras otra escritura modifica una preferencia distinta. Se busca texto que no forma parte del nombre del archivo y se recupera la selección al salir.
- [Este equipo](computer.png) se abre en el panel. Se pliegan grupos, se seleccionan los elementos visibles, se abre Documentos, se consultan las propiedades de la raíz y se comprueban Atrás, Adelante, doble clic, clic central y vista dividida. El monitor de volúmenes remotos se desactiva durante esta prueba para independizar el número de unidades de los discos del equipo.
- [Inicio opcional](home.png) y Favoritos, plegado persistente, propiedades del archivo, F5 y Alt+Inicio. [Red](network.png) con dos direcciones ficticias y GIO local, apertura del menú y recorrido del historial. Las pruebas de credenciales usan señales simuladas de GIO. No se solicitó acceso a servidores reales.
- [Papelera](recycle.log) con archivos desechables. Se comprueban historial, filtrado, cambio de pestaña, cancelación, borrado permanente de uno y recuperación del contenido del otro. La prueba de versiones anteriores restaura una copia sin sobrescribir el archivo actual. La de conflictos comprueba la cancelación, omisión, conservación de ambas versiones y sustitución confirmada. El [recorrido ampliado](extended.log) mezcla las tres decisiones en una selección y comprueba el contenido de cada archivo.
- [Historial de ZIP](extended.log). Se entra en una subcarpeta, se retrocede, se avanza y se comprueba que se vuelve al mismo prefijo dentro del archivo. Guardar la sesión, restaurarla en otro proceso y duplicar la pestaña también conserva esa subcarpeta.

- [Índice y recuperación](extended.log). En un perfil desechable se crea un archivo una vez activada la vigilancia, se localiza desde la búsqueda del índice y se elimina la raíz de la base de datos con confirmación. Se verifica que el archivo conserve su contenido y se registra la carpeta de nuevo. En otro caso se borran desde fuera la carpeta mostrada y su padre. El panel vuelve al primer antecesor disponible y avisa.

## Alcance pendiente

En la referencia hay 663 entradas marcadas como realizadas, 28 parciales, 41 pendientes y 28 no aplicables. Estas marcas describen la interfaz de referencia. Las 760 entradas del [inventario](../reference/native/parity/features.toml) pertenecen a la original. Los 87 fallos de la [batería anterior](../../OpenXplorer-Zero-anterior/results/audit.md) correspondían a la interfaz retirada. No se han convertido en pruebas superadas ni permiten deducir la paridad del motor nuevo.

Siguen pendientes la integración AT-SPI para lectores de pantalla, autenticación adicional a usuario, dominio y contraseña, administración completa de dispositivos y fuentes de versiones, sincronización de todas las preferencias heredadas y arrastre externo para mover o enlazar. Las pruebas no validaron servidores reales, dispositivos extraíbles, entrega de correo ni aplicaciones predeterminadas de la sesión real. El perfil aislado registró avisos de FUSE, GVfs y apilamiento de ventanas de Mutter. Se restauró un elemento de la papelera de GVfs en la prueba local. Esto no acredita montajes FUSE.

## Verificaciones complementarias de revisiones anteriores

- [Portal ampliado](desktop-extra.log). Además de repetir los seis recorridos de integración, se probó elegir una carpeta, confirmar la sobrescritura sin que el selector escriba en el archivo y devolver dos destinos con SaveFiles.
