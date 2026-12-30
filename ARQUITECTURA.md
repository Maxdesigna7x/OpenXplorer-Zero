# OpenXplorer Zero · auditoría de arquitectura

La lógica compartida vive en [ox-core](reference/native/crates/ox-core/src). La carpeta se llama `reference` por su origen, pero esta copia se mantiene como código de Zero. [Cargo.toml](Cargo.toml) la importa directamente. El proyecto GTK original en `../../OpenXplorer` no se modifica y todavía usa su propia copia. Compartir cambios entre ambos proyectos en el futuro requerirá publicar o enlazar una misma versión de la biblioteca.

## Qué se ha reutilizado

Se comparó la revisión local `92e897a802900fae1c4b4f9734b3e188c2c2fafb` con las fuentes de Zero. Las cifras incluyen pruebas y archivos de organización de módulos.

| Procedencia | Hallazgo | Tratamiento |
|---|---|---|
| ox-core original | 378 de 380 archivos Rust idénticos byte por byte | Se conservan los motores de transferencias, papelera, búsqueda, archivos comprimidos, versiones, integración y seguridad. |
| ox-core original | Dos archivos con diferencias | [lib.rs](reference/native/crates/ox-core/src/lib.rs) exporta browser. [file_manager_bus.rs](reference/native/crates/ox-core/src/integration/file_manager_bus.rs) mantiene DO_NOT_QUEUE para respetar al titular de FileManager1. |
| ox-app original | 12 archivos trasladados a la biblioteca | 5 cotejados estrictamente con `rustfmt` y 7 adaptados a `#![warn(missing_docs)]` con verificación de tipos y lógica en `tools/architecture.py`. |
| ox-app original | 402 archivos con referencias a GTK y ox-core, 151 con GTK directo sin mención a ox-core | Hay que separar las llamadas al núcleo de los controles, señales y dibujo. |
| ox-app original | 61 archivos restantes sin referencia directa detectada a GTK (de los 68 iniciales, 7 ya fueron trasladados) | 41 mencionan ox-core y 20 no. Desglose completo en la sección siguiente. |

El recuento de GTK busca menciones directas de gtk, gdk o adw en código Rust. Incluye pruebas y puede omitir alias, objetos recibidos desde otro módulo o dependencias transitivas. La comprobación de dependencias de Zero utiliza el árbol real de Cargo.

- [Inventario de archivos](results/modulos.csv) con clasificación y destino sugerido para los 1.006 archivos originales (`27` archivos añadidos en `ox-core/src/browser/`).
- [Mapa de 760 comportamientos](results/arquitectura.csv) con estado original, referencias de archivo y línea cuando existe una anotación de paridad y módulos sugeridos por área.
- [Matriz de paridad verificable de Zero](results/paridad-zero.csv) con estado honesto para las 760 funcionalidades de `reference/native/parity/features.toml`, pruebas asociadas y evidencia real en `results/ox_core.log` (1.422 pruebas) y `results/verify.log`.
- [Resumen reproducible](results/architecture.log) y [script de comparación](tools/architecture.py).

## Dónde incorporar cada cambio

La ventana llama a la biblioteca y al motor gráfico por separado. El motor recibe superficies, entradas, tipos MIME y bytes. No decide qué archivos mover ni cómo interpretar un corte. La biblioteca acepta rutas, datos, opciones y callbacks de progreso. No crea ventanas ni necesita una conexión a Wayland. Continúa usando GLib, GIO, SQLite y servicios del sistema.

| Responsabilidad | Implementación en ox-core | Adaptador de Zero |
|---|---|---|
| Copiar, mover, reemplazar, deshacer, papelera, permisos, ZIP y enlaces | [operation](reference/native/crates/ox-core/src/browser/operation.rs) delega en ops, transfer, archive, versions y permissions | [main](src/main.rs) gestiona trabajadores y mensajes. [panels](src/panels.rs) recoge confirmaciones. |
| Listado rápido, orden, filtros, texto y árbol local | [listing](reference/native/crates/ox-core/src/browser/listing.rs) conserva la ruta ligera de Zero | [data](src/data.rs) mantiene el estado de cada panel. [ui](src/ui.rs) asigna iconos y dibuja filas visibles. |
| Búsqueda e índice, vigilancia y archivos virtuales | [catalog](reference/native/crates/ox-core/src/browser/catalog.rs) y los servicios originales search y archive | [library](src/library.rs) gestiona el ciclo de vida y actualiza la vista. |
| Historial, ubicaciones virtuales, red y restauración | [navigation](reference/native/crates/ox-core/src/browser/navigation.rs) y [profile](reference/native/crates/ox-core/src/browser/profile.rs) | [workspace](src/workspace.rs) y [places](src/places.rs) aplican la selección, pestañas y foco. |
| Preferencias, marcadores, vistas y sesiones | [profile](reference/native/crates/ox-core/src/browser/profile.rs) guarda los cambios por campo bajo bloqueo | [settings](src/settings.rs) y [opciones de carpeta](src/panels/folder.rs) gestionan borradores y controles. |
| Portapapeles y arrastre | [exchange](reference/native/crates/ox-core/src/browser/exchange.rs) usa los formatos GNOME, KDE y URI de clipboard | [motor](engine/src/lib.rs) anuncia y recibe formatos. [events](src/events.rs) captura el destino al pegar. |
| Selector de archivos, aplicaciones MIME, adjuntos y acciones | [desktop](reference/native/crates/ox-core/src/browser/desktop.rs) valida y ejecuta | [desktop](src/desktop.rs) atiende las solicitudes de la sesión. |
| Unidades, capacidad, expulsión y credenciales | [devices](reference/native/crates/ox-core/src/browser/devices.rs) y volumes | [computer](src/computer.rs) y [mounts](src/mounts.rs) presentan el estado y los campos. |

### Doce módulos recuperados de ox-app

| Fuente en ox-app/src | Destino y efecto |
|---|---|
| typeahead.rs | [typeahead](reference/native/crates/ox-core/src/browser/typeahead.rs) selecciona por prefijo normalizado, admite repetir letras, retroceder y caducar. El lector del prefijo está disponible para la barra de estado. |
| volumes.rs | [volumes](reference/native/crates/ox-core/src/browser/volumes.rs) reconoce unidades, valida direcciones y evita duplicados. La consulta de Discos usa directamente la búsqueda de ejecutables del núcleo. |
| folder_view/shown_name.rs | [shown_name](reference/native/crates/ox-core/src/browser/shown_name.rs) al ocultar extensiones conserva los tipos desconocidos, carpetas y números de versión. |
| thumbnails/network_fs.rs | [network_fs](reference/native/crates/ox-core/src/browser/network_fs.rs) identifica montajes remotos fuera del hilo gráfico. Las vistas previas en red requieren activar la opción correspondiente. |
| integration/terminal.rs | [terminal](reference/native/crates/ox-core/src/browser/terminal.rs) comprueba ubicación, permisos de versiones y terminal configurada antes del lanzamiento. |
| properties/security_model.rs | [security_model](reference/native/crates/ox-core/src/browser/security_model.rs) traduce bits Unix (`rwx`, `setuid`, `setgid`, `sticky`) a resúmenes de acceso legibles para el panel de Permisos y propietario. |
| history.rs | [history](reference/native/crates/ox-core/src/browser/history.rs) modela el historial por pestaña con pasos de búsqueda y posiciones guardadas (`LeftView`). |
| search/source.rs | [search_source](reference/native/crates/ox-core/src/browser/search_source.rs) determina el origen de búsqueda (carpeta actual, caché local o discos locales). |
| properties/drive_facts.rs | [drive_facts](reference/native/crates/ox-core/src/browser/drive_facts.rs) lee etiqueta, sistema de archivos (`NTFS`, `FAT32`, `exFAT`, `ext4`) y tipo de unidad desde udev/sysfs sin montar nada. |
| dialogs/network_protocol.rs | [network_protocol](reference/native/crates/ox-core/src/browser/network_protocol.rs) construye direcciones para SMB, SFTP, FTP, FTPS, WebDAV, WebDAVS y NFS. |
| theme/accent.rs | [accent](reference/native/crates/ox-core/src/browser/accent.rs) aporta colores de acento con contraste WCAG >= 4.5:1 en claro y oscuro. |
| text_size.rs | [text_size](reference/native/crates/ox-core/src/browser/text_size.rs) calcula los niveles y métricas de tamaño de texto accesibles. |

Además, `ox-core/src/browser/` incorpora 5 módulos propios sin dependencia de GTK junto a las 10 fachadas base (`catalog`, `desktop`, `devices`, `exchange`, `listing`, `mod`, `navigation`, `operation`, `profile`, `tests`), sumando **27 archivos** en total:

- [accessibility](reference/native/crates/ox-core/src/browser/accessibility.rs): anuncios AT-SPI2 sobre D-Bus (`org.a11y.Bus` / `org.a11y.atspi.Event.Object.Announcement`) sin GTK.
- [custom_icon](reference/native/crates/ox-core/src/browser/custom_icon.rs): iconos personalizados de carpeta (`metadata::custom-icon`), descubrimiento rápido de aplicaciones para menús contextuales y compresión `.tar.gz` / `.7z`.
- [icon_theme](reference/native/crates/ox-core/src/browser/icon_theme.rs): detección y resolución de temas de iconos Freedesktop (`.png` / `.svg`) sin GTK.
- [pin_order](reference/native/crates/ox-core/src/browser/pin_order.rs): reordenación atómica por arrastre de carpetas ancladas en Acceso rápido.
- [text_edit](reference/native/crates/ox-core/src/browser/text_edit.rs): selección y edición de texto de una línea segura en UTF-8 para barra de dirección y búsqueda.

## Clasificación de los 68 archivos sin GTK directo

De los 68 archivos de `ox-app/src` sin referencia directa a GTK detectados en la auditoría inicial:

| Categoría | Cantidad | Detalle |
|---|---|---|
| Trasladados a `ox-core/src/browser/` | 7 | `dialogs/network_protocol.rs`, `history.rs`, `properties/drive_facts.rs`, `properties/security_model.rs`, `search/source.rs`, `text_size.rs`, `theme/accent.rs` (que junto con los 5 iniciales suman 12 módulos portados). |
| Organización de módulos, pruebas GTK/Python o config GTK (No aplicable) | 12 | `lib.rs`, `dialog.rs`, `dialogs.rs`, `folder_view.rs`, `network.rs`, `search.rs`, `config.rs`, `i18n/template_messages.rs`, `search/test_roots.rs`, `test_support/python.rs`, `window/place_menus/tests.rs`, `window/tests.rs`. |
| Cubiertos por `ox-core` o sustituidos por Zero / motor Wayland | 28 | `arguments.rs`, `archive_view.rs`, `archive_view/compress.rs`, `archive_view/extraction.rs`, `locations.rs`, `properties.rs`, `properties/folder_sizes.rs`, `window/file_ops.rs`, `window/file_ops/delete_label.rs`, `window/file_ops/duplicate.rs`, `window/file_ops/names.rs`, `window/file_ops/recycle_bin.rs`, `window/file_ops/unfinished.rs`, `window/folder_pane/view.rs`, `window/listing_state.rs`, `window/session/split.rs`, `window/sidebar/entries.rs`, `window/slow_delay.rs`, `settings_page/confirmations.rs`, `settings_page/pages.rs`, `icons/art.rs`, `icons/composition.rs`, `icons/file_type.rs`, `theme/appearance_button.rs`, `theme/custom.rs`, `theme/fonts.rs`, `window/button_style.rs`, `folder_view/icon_size.rs`. |
| Pendientes con lógica real aún no portada | 21 | **Integridad y operaciones**: `window/file_ops/journal.rs`, `window/file_ops/move_by_copying_dialog.rs`, `window/file_ops/pasted_content.rs`, `window/transfer_panel/rate.rs`. **Búsqueda e índice**: `search/error.rs`, `search/pin_sync.rs`, `search/report.rs`, `search/writes.rs`, `settings_page/indexed_folders/candidates.rs`. **Integración de escritorio**: `integration/host_apps.rs`, `integration/launch_shortcut_service.rs`, `integration/mime_backend.rs`, `integration/shortcut_backend.rs`. **Metadatos y vista**: `media_details/picture.rs`, `media_details/streams.rs`, `folder_view/column_widths.rs`, `folder_view/group_slots.rs`, `window/directory_cache.rs`, `window/disabled_reasons.rs`, `window/file_drag/label.rs`. **Actualizaciones**: `update/state.rs`. |

## Resumen cuantitativo de paridad (`results/paridad-zero.csv`)

Evaluación verificable de las **760 funcionalidades** de `reference/native/parity/features.toml` cruzadas contra `results/ox_core.log` (1.422 pruebas), `results/verify.log` (123 comprobaciones E2E + pruebas unitarias) y el código real en `src/` y `ox-core/src/browser/`.

| Estado en Zero | Cantidad | Porcentaje |
|---|---:|---:|
| Verificado | 302 | 39,7 % |
| Implementado sin verificar | 32 | 4,2 % |
| Parcial | 238 | 31,3 % |
| Pendiente | 111 | 14,6 % |
| Bloqueado por entorno | 41 | 5,4 % |
| No aplicable | 36 | 4,7 % |
| **Total** | **760** | **100,0 %** |

| Categoría | Total | Verificado | Impl. sin verif. | Parcial | Pendiente | Bloqueado | No aplicable |
|---|---:|---:|---:|---:|---:|---:|---:|
| ACC | 16 | 4 | 3 | 6 | 2 | 0 | 1 |
| ARC | 26 | 20 | 2 | 2 | 1 | 1 | 0 |
| CLIP | 16 | 9 | 4 | 1 | 2 | 0 | 0 |
| CMD | 39 | 14 | 5 | 8 | 11 | 1 | 0 |
| DEV | 15 | 3 | 2 | 1 | 1 | 8 | 0 |
| DND | 29 | 6 | 1 | 0 | 19 | 1 | 2 |
| HOME | 16 | 12 | 0 | 0 | 0 | 1 | 3 |
| INT | 35 | 6 | 0 | 24 | 2 | 2 | 1 |
| LOOK | 28 | 6 | 1 | 19 | 2 | 0 | 0 |
| NAV | 43 | 15 | 1 | 22 | 4 | 0 | 1 |
| NET | 35 | 7 | 0 | 10 | 4 | 13 | 1 |
| OPEN | 26 | 8 | 2 | 7 | 6 | 3 | 0 |
| OPS | 50 | 28 | 2 | 10 | 9 | 0 | 1 |
| PERF | 8 | 7 | 0 | 0 | 1 | 0 | 0 |
| PROP | 38 | 14 | 4 | 9 | 5 | 4 | 2 |
| SAFE | 22 | 15 | 1 | 0 | 0 | 1 | 5 |
| SEL | 37 | 17 | 1 | 16 | 3 | 0 | 0 |
| SET | 19 | 18 | 0 | 1 | 0 | 0 | 0 |
| SIDE | 34 | 8 | 0 | 23 | 2 | 0 | 1 |
| SRCH | 46 | 33 | 0 | 12 | 1 | 0 | 0 |
| TAB | 60 | 13 | 0 | 42 | 4 | 0 | 1 |
| UPD | 22 | 2 | 0 | 1 | 8 | 0 | 11 |
| VIEW | 72 | 17 | 3 | 23 | 23 | 0 | 6 |
| XFER | 28 | 20 | 0 | 1 | 1 | 6 | 0 |

### Ejemplo de separación al pegar

1. Wayland comunica el tipo MIME y el contenido. El núcleo descarta texto plano como lista de archivos y evita pegar solo una parte de una selección inválida. Un corte se interpreta como movimiento si coincide con el último contenido de corte conservado por Zero. La coincidencia de bytes no autentica el proceso emisor.
2. El trabajador pide a `Job::prepare` el plan recursivo de `scan_name_conflicts`. Una carpeta combinada puede contener conflictos distintos.
3. Zero permite responder por lote o por archivo. En «Decidir por archivo» se comparan las rutas, tamaños y fechas. Esc cancela y la confirmación final empieza en «Cancelar».
4. `Job::run` aplica las decisiones mediante el motor original y devuelve un informe y, cuando corresponde, un registro para deshacer. Zero espera a la confirmación antes de iniciar la copia de los elementos libres. La interfaz GTK puede adelantarlos mientras espera respuestas. Una operación que ya empezó puede dejar trabajo parcial si se cancela.

## Pendientes y límites

- Prioridad alta para reutilización adicional. Revisar el historial enriquecido de búsquedas de history.rs, el diario de window/file_ops/journal.rs, las operaciones interrumpidas y los modelos de seguridad de properties. Hay lógica de coordinación, lectura de propiedades y selección de comandos en panels.rs, places.rs y events.rs. Los adaptadores de GIO todavía intervienen en el bucle de la ventana. El procesamiento gráfico de miniaturas y vídeo sigue en data.rs.
- La configuración de Zero se mantiene separada en openxplorer-zero. No se ha convertido todo el esquema de preferencias de GTK. Las colecciones de versiones conservan la ubicación winspace. La línea de comandos de Zero procesa rutas del sistema con OsString y opciones propias.
- Quedan diferencias de accesibilidad AT-SPI, personalización, autenticación avanzada, gestión de unidades y arrastre externo para mover o enlazar. No se probaron montajes remotos reales, expulsiones físicas, correo ni cambios de aplicaciones de la sesión del usuario.

## Cómo verificarlo

Desde esta carpeta, con la copia original disponible y la caché local de Cargo, ejecutar en orden

```sh
python3 tools/architecture.py >results/architecture.log
./tools/test-core >results/ox_core.log 2>&1
./verify >results/verify.log 2>&1
flock --close ../.bench.lock python3 tools/visual_check.py >results/visual.log
./measure >results/measurement.log 2>&1
```

La biblioteca se prueba sin pantalla, con perfil y bus temporales. [dependencies](tools/dependencies) comprueba el árbol de compilación del núcleo y del ejecutable, y el enlazado dinámico. Los recorridos de [extended.py](tools/extended.py) incluyen decisiones individuales reales sobre archivos desechables en un compositor privado. Las pruebas y mediciones usan la cola compartida. [Resultados de rendimiento](RESULTADOS.md) identifica las versiones de comparación. Prev es la versión híbrida histórica, no una compilación de justo antes de esta auditoría.
