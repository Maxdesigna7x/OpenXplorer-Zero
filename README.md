# OpenXplorer Zero (experimental)

> [!WARNING]
> Esta edición experimental para Linux y Wayland no sustituye a **[OpenXplorer](https://github.com/Maxdesigna7x/OpenXplorer)**, la versión que se mantiene para uso diario.

Puedes ejecutar ambas versiones en paralelo. El lanzador de escritorio y la instalación original se mantienen intactos. **Las operaciones sobre archivos son reales.** Para experimentar con cambios, usa una carpeta de prueba.

![OpenXplorer Zero en modo oscuro con la carpeta Documentos en vista de detalles](results/zero.png)

Desde Blood puedes abrir tu inicio o indicar una carpeta.

```bash
./OpenXplorer-Zero/run
./OpenXplorer-Zero/run /tmp
./OpenXplorer-Zero/run --split /tmp /usr
./OpenXplorer-Zero/run --select /etc/hosts
./OpenXplorer-Zero/run --restore
./OpenXplorer-Zero/run ox:pc
./OpenXplorer-Zero/run --settings
./OpenXplorer-Zero/run --panel folder-options /tmp
```

El modo normal y `--full` usan el mismo ejecutable de Wayland. El segundo se conserva como alias. Para abrir las preferencias usa `./OpenXplorer-Zero/run --settings`. Para abrir las propiedades directamente puedes usar `./OpenXplorer-Zero/run --panel properties --select /etc/hosts`. Las operaciones normales de apertura y correo lanzan las aplicaciones que tenga configuradas el escritorio.

## Navegación y preferencias

- **Inicio** abre tu carpeta personal de forma predeterminada. En Configuración → General puedes activar «Abrir Acceso rápido en Inicio». Alt+Inicio, Ctrl+T y la dirección `home:` muestran entonces los anclajes y las secciones Recientes y Favoritos. Las flechas izquierda y derecha alternan entre secciones y Espacio pliega los anclajes. El menú contextual permite añadir y quitar favoritos.
- **Este equipo** se abre dentro del panel actual. También acepta `pc:`, `ox:pc`, `computer:///`, «Este equipo» y «This PC» en la barra de dirección. Un clic selecciona una unidad. Doble clic o Intro la abre. El clic central en una carpeta local la abre en una pestaña en segundo plano. Alt+Intro muestra la capacidad. F5 actualiza. Acceso rápido reúne las carpetas habituales y las ancladas. Se abre plegado la primera vez. Los grupos recuerdan su estado. Al desmontar o expulsar se solicita confirmación y se evita forzar la desconexión.
- **Configuración** se abre con el engranaje, Ctrl+, o el menú «…». Siempre se reutiliza la misma pestaña. Ctrl+F busca opciones por palabras en cualquier orden, las flechas cambian la categoría, Tab pasa a los ajustes e Intro aplica un cambio. «Volver a archivos» recupera la pestaña de origen. Cambiar la aplicación predeterminada de un tipo afecta al escritorio y exige confirmación.
- **Opciones de carpeta** está en «…». Ctrl+Tab recorre General, Vista y Buscar. Aplicar guarda el borrador, Ctrl+Intro lo guarda y cierra, y Esc descarta lo que todavía no se ha aplicado. Borrar historial y aplicar una vista a todas las carpetas tienen confirmación propia. La búsqueda por contenido usa el lector de ox-core para archivos de texto locales de hasta 16 MiB. La búsqueda por nombres sigue siendo la predeterminada.
- **Papelera, Red, Recientes, archivos comprimidos y resultados del índice** se muestran dentro del panel de archivos. Ctrl+F filtra la lista. Esc quita el filtro o cierra la vista. La papelera permite restaurar, eliminar o vaciar desde «…». Las eliminaciones dentro de la papelera son permanentes.
- **Red** admite la dirección `network:` y muestra las ubicaciones guardadas y conectadas mientras GVfs busca los servidores anunciados. Puedes introducir una dirección sin credenciales en Conectar a servidor. F5 actualiza la lista. Alt+← y Alt+→ también recorren las ubicaciones virtuales y el interior de los ZIP.
- **Versiones anteriores** permite asociar una colección directa o de Snapper a una carpeta. Está disponible en Configuración → Archivos y carpetas → Versiones anteriores. La restauración conserva el original. La configuración de estas fuentes usa el directorio de winspace que comparte ox-core con la original.

[Este equipo](results/computer.png) · [Configuración](results/settings.png) · [Opciones de carpeta](results/folder-options.png) · [Papelera](results/recycle.png) · [Red](results/network.png) · [Inicio](results/home.png)

## Uso

| Acción | Teclas o gesto |
|---|---|
| Dirección, búsqueda recursiva por nombre | Ctrl+L, Ctrl+F, escribir y pulsar Intro |
| Historial, subir, actualizar | Alt+←, Alt+→, Alt+↑, F5 |
| Nueva pestaña, cambiar, cerrar | Ctrl+T, Ctrl+Tab, Ctrl+W |
| Nueva ventana, dividir, cambiar de panel | Ctrl+N, F3, Tab |
| Abrir carpeta en otra pestaña | Clic central |
| Crear carpeta o documento | Ctrl+Mayús+N o menú Nuevo |
| Renombrar uno o varios | F2 |
| Selección múltiple | Ctrl o Mayús con clic, Ctrl+A |
| Copiar, cortar y pegar | Ctrl+C, Ctrl+X, Ctrl+V |
| Duplicar, papelera | Ctrl+D, Supr y confirmar |
| Deshacer y rehacer | Ctrl+Z, Ctrl+Y y confirmar |
| Comprimir, extraer | Menú contextual, Ctrl+Mayús+Z y Ctrl+Mayús+E |
| Ver ocultos, detalles, zoom | Ctrl+H, espacio, Ctrl+rueda |
| Ordenar y cambiar sentido | Clic repetido en la cabecera |
| Mostrar iconos, vista compacta o detalles | Menú Ver |
| Recuperar un elemento de la papelera | Papelera en el lateral o Ctrl+L, trash:///, Intro. Elige y confirma |
| Atajos, acciones del elemento | F1, Mayús+F10 |
| Reabrir o duplicar pestaña | Ctrl+Mayús+T, Ctrl+Mayús+O |
| Mover pestaña | Arrastrar su título o Ctrl+Mayús+RePág / AvPág |
| Historial y apertura en otra pestaña | Flecha desplegable, clic central en el destino |
| Guardar sesión, activar restauración automática | Ctrl+Mayús+S, clic derecho en pestaña |
| Árbol de carpetas | Ctrl+Mayús+P o Ver |
| Invertir, seleccionar por iniciales o por área | Ctrl+I, escribir sin abrir búsqueda o arrastrar desde el fondo |
| Copiar mediante Wayland | Arrastrar hasta el borde o mantener Alt al mover el ratón después de pulsar |
| Indexar carpeta o detener | Ctrl+Mayús+I |
| Consultar índice local | Ctrl+Mayús+F, introducir consulta y confirmar |
| Guardar búsqueda recursiva | Ctrl+S después de buscar. Menú … para recuperarla |
| Explorar ZIP, subir nivel, salir | Intro, Retroceso, Esc |
| Propiedades, preferencias avanzadas | Alt+Intro, Ctrl+, |
| Eliminar sin pasar por papelera | Mayús+Supr y confirmar. Es irreversible |

La barra lateral admite desplazamiento. La rueda sobre ella permite alcanzar Papelera en ventanas bajas. El botón de consola abre xdg-terminal-exec en la carpeta activa. El icono de compartir abre el panel Compartir de Zero. Copiar ruta está en el menú contextual. El menú de ajustes permite cambiar de tema. El de opciones permite anclar la carpeta actual. El tema y los anclajes de Zero se guardan en el directorio de configuración openxplorer-zero.

**Comportamiento de seguridad.** Cuando hay nombres repetidos al copiar o mover, se puede conservar ambas versiones, omitir las coincidencias o reemplazar y combinar con confirmación adicional. Puedes responder para todo el lote o elegir «Decidir por archivo…» para comparar rutas, fechas y tamaños. Esc cancela antes de aplicar los cambios. El movimiento entre sistemas de archivos puede rechazarse. Arrastrar internamente copia. Al pegar un corte que Zero no reconoce como propio se copia. En carpetas, Supr usa la papelera. La confirmación viene activada y se puede configurar. Las transferencias se pueden pausar o cancelar desde la barra inferior. Las operaciones respetan la protección de versiones anteriores de ox-core. El historial de deshacer vive en la sesión.

## Implementación y límites

La [auditoría de arquitectura](ARQUITECTURA.md) documenta el reparto entre el [núcleo de Rust](reference/native/crates/ox-core/src/browser), la ventana y el motor Wayland. Incluye el [mapa de comportamientos](results/arquitectura.csv), la [matriz de paridad verificable de Zero](results/paridad-zero.csv) (760 funcionalidades) y el [inventario de módulos](results/modulos.csv). Las vistas previas de archivos en montajes de red están desactivadas de forma predeterminada y se pueden activar en Configuración.

- Interfaz Rust en [src](src), xdg-shell y búferes compartidos Wayland en [engine](engine). Rasterización propia en CPU, glifos con ab_glyph e iconos de OpenXplorer preparados con resvg al compilar. Sin GTK ni WebView en el ejecutable Zero. El motor usa el teclado de kbvm y un bucle poll. Un canal y un socket despiertan la interfaz al recibir listados, progreso y miniaturas.
- El listado local usa Rust, metadatos básicos, clasificación por extensión, orden natural, búsqueda sin seguir enlaces de directorio y dibujo de las filas visibles. Comprueba el cambio de fecha del directorio cada dos segundos. Usa F5 para cambios en el contenido de los archivos. Las miniaturas se decodifican en segundo plano para PNG, JPEG, GIF y WebP, con límites de memoria y resolución.
- [ox-core](reference/native/crates/ox-core) aporta formatos, transferencias, historial, papelera y archivos comprimidos. Usa GIO y GLib del sistema. GVfs proporciona ubicaciones virtuales. La UI de Zero tiene dependencias de sistema y el proyecto no es autocontenido en Rust puro.
- Se guardan vistas por carpeta, orden, ocultos, casillas, visibilidad de columnas, detalles, árbol y zoom. Los cambios en options.json se combinan por campo y se vuelven a leer cada dos segundos junto con el tema. El archivo de sesión guarda hasta 256 selecciones por panel y al restaurarlo se abren como máximo 64 pestañas. Se conservan 24 pestañas cerradas en memoria. El guardado incluye el panel de Este equipo, Inicio, Favoritos, Papelera, Recientes, la vista de Red y la subcarpeta de un archivo comprimido local. Se omiten direcciones remotas arbitrarias para evitar reconexiones al iniciar. El índice se guarda bajo la caché de Zero. En Configuración → Búsqueda puedes añadir una carpeta por ruta, quitarla del índice sin modificarla y activar actualizaciones automáticas mientras Zero está abierto. La vigilancia está desactivada de inicio. El intervalo para ubicaciones de red se puede ajustar a 30, 60 o 300 segundos. Zero no añade discos al índice por su cuenta. El panel de detalles limita el texto a 4 KiB y las imágenes de vídeo opcionales a un fotograma generado por FFmpeg. Las previsualizaciones de texto y vídeo no siguen enlaces simbólicos al comprobar el archivo.
- Los [paneles propios](src/panels.rs) se pintan en la misma superficie. Incluyen propiedades, permisos y propietario, comprobación de sumas, versiones anteriores, abrir con, compartir, red, preferencias, acciones de servicio, búsqueda y archivos comprimidos. En los paneles se navega con flechas, Tab, Inicio, Fin, RePág y AvPág. Intro activa la opción y Esc regresa. La pestaña Configuración tiene ocho categorías y una búsqueda global. Las preferencias que guardaba el antiguo auxiliar se conservan aparte y no se importan automáticamente.
- El motor admite escala entera y fraccionaria. En el segundo caso se dibuja a la escala entera superior y se ajusta el resultado con el compositor. Esto puede aumentar la memoria de los búferes en pantallas HiDPI. La composición de texto usa el protocolo text-input-v3 sin enviar el contenido del campo.
- Las opciones `--file-manager` y `--chooser` activan servicios de sesión voluntarios. La primera solicita org.freedesktop.FileManager1 sin reemplazar al titular. La segunda ofrece el selector bajo io.winspace.OpenXplorerZero. No instala ni configura un portal. En el selector, Ctrl+Intro acepta, Esc cancela y F10 abre las opciones que proporciona el solicitante.
- **Límites.** Falta equivalencia completa en accesibilidad con AT-SPI, personalización avanzada y movimiento o enlace al arrastrar entre aplicaciones. El inicio de sesión de GIO admite usuario, dominio y contraseña sin guardar. Quedan por validar servidores y dispositivos físicos y los flujos de autenticación adicionales. La interfaz de Zero está en español. El [inventario histórico](reference/native/parity/features.toml) describe la original. Las comprobaciones de Zero están [documentadas por recorrido](results/audit.md).
- Fuente de referencia local en la revisión 92e897a802900fae1c4b4f9734b3e188c2c2fafb. Copia de ox-core ampliada localmente y sus recursos con el miembro ox-app excluido del espacio de trabajo. Véanse [AGPL](reference/LICENSE), [avisos](reference/NOTICE), [terceros](reference/THIRD_PARTY_NOTICES.md) y [licencia del motor](engine/COPYING).

## Validación

Ejecuta los scripts desde esta carpeta. Requieren la caché de Cargo de este equipo, las dependencias nativas de ox-core, Python con PyGObject, Mutter, D-Bus, GVfs, wl-clipboard y ffmpeg. Usan la cola de Blood. Las sesiones virtuales crean un perfil y una carpeta de trabajo desechables.

```bash
./verify
./measure
```

[Pruebas de uso](results/verify.log) · [Mediciones](RESULTADOS.md) · [Vista oscura](results/zero.png) · [Vista clara](results/light.png) · [Iconos](results/grid.png)

`./build` genera el ejecutable de lanzamiento con Cargo en modo offline. `./verify` compila y verifica Zero sin necesitar el antiguo programa. `./measure` compara los tres ejecutables y necesita las referencias conservadas en [la carpeta anterior](../OpenXplorer-Zero-anterior). La aplicación actual puede abrirse sin esa carpeta. Los scripts comparten el bloqueo de Blood. [Auditoría](results/audit.md) · [Dependencias enlazadas](results/ldd.txt) · [Árbol de Cargo](results/crates.txt).

Para probar la biblioteca por separado, ejecuta `./tools/test-core`. Utiliza la etiqueta local v2.0.0 de `../../OpenXplorer` y un perfil temporal. La comparación visual con las tres capturas anteriores requiere Pillow y se puede repetir con `flock --close ../.bench.lock python3 tools/visual_check.py`.
