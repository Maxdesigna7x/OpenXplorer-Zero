# OpenXplorer Zero · Progreso Exhaustivo de Paridad

Seguimiento completo de todas las funcionalidades faltantes respecto a **OpenXplorer original (GTK 4)**, organizadas por fases ejecutables. Se excluyen únicamente las pruebas que requieren hardware/servidores externos no presentes en este entorno (SMB/SFTP/WebDAV/NFS reales, teléfonos MTP, discos USB físicos, Samba usershares, KDE Plasma/Zorin Connect), que quedan documentadas al final como *Bloqueadas por entorno*.

---

## Fase 1 — Menú de Configuración completo (8 paneles 1-a-1)
- [x] **1.1** Modelo de preferencias ampliado en `ox_core::browser::profile::Options` (retrocompatible con `options.json`):
  - General: `startup_folder`, `stay_ready`, `external_new_window`, `tab_switches_split`, `full_path_in_title`, `editable_location`
  - Apariencia: `theme_mode` (Sistema/Claro/Oscuro), `desktop_font`, `detail_folder_color`, `compact_density`, `hide_expand_arrows`, `menu_style` (Win 11/Win 10), `strip_position`
  - Archivos y carpetas: `preload_folders`, `relative_dates`, `count_folder_items`, `expandable_folders`, `recycle_replaced`, `paste_images`, `copy_paths_text`, `master_previews`, `skip_large_previews`, `single_click`
  - ZIP y comprimidos: `zip_popup`
  - Confirmaciones: `confirm_delete`, `confirm_empty_trash`, `confirm_run_programs`
  - Búsqueda: `show_filter_bar`, `index_pinned`, `index_frequent`
  - Vista / barra de estado: `show_status_bar`, `perm_octal`, anchos de columnas (`col_date_w`, `col_type_w`, `col_size_w`)
- [x] **1.2** Panel **General** completo: `Carpeta personalizada`, `Mantener preparado`, `Carpetas externas en nueva ventana`, `Tab cambia entre paneles divididos`, `Ruta completa en barra de título`, `Barra editable por defecto`, botones `Nueva ventana` y `Ventanas abiertas`.
- [x] **1.3** Panel **Apariencia** completo: tarjeta `Sistema`, `Usar fuente del escritorio`, `Color de carpetas en Detalles`, grupo `Distribución` (`Vista compacta`, `Ocultar flechas`, `Estilo de menú Win 11/Win 10`, `Posición de botones`, `Restablecer anchos`).
- [x] **1.4** Paneles **Archivos y carpetas**, **ZIP y comprimidos**, **Confirmaciones**, **Búsqueda** (con tarjeta de estado del índice + `Actualizar todo` / `Borrar caché`), **Apps predeterminadas** y **Acerca de** (diagnóstico, versión, ayuda `F1` y atajos `Ctrl+?`).
- [x] **1.5** Comportamiento real conectado en `events.rs`, `ui.rs`, `workspace.rs`, `context_menu.rs` (ej. `Tab` en vista dividida, título de ventana con ruta completa, fechas relativas `Hoy`/`Ayer`, clic simple, barra de estado opcional).

## Fase 2 — Renombrado en línea, renombrado masivo y operaciones (`OPS` / `ARC`)
- [x] **2.1** (`OPS-010`) Renombrado con selección automática del nombre base (sin extensión para archivos, nombre completo para carpetas).
- [x] **2.2** (`OPS-011`) Segundo clic lento sobre el nombre de un elemento ya seleccionado inicia renombrado.
- [x] **2.3** (`OPS-012`) `Tab` / `Shift+Tab` al renombrar confirma y pasa al siguiente/anterior elemento.
- [x] **2.4** (`OPS-050`) Renombrado masivo de varios elementos seleccionados (`nombre (1).ext`, `nombre (2).ext`).
- [x] **2.5** (`OPS-003`) Plantillas de usuario (`~/Templates` / XDG) listadas en el menú `+ Nuevo`.
- [x] **2.6** (`OPS-005`) Crear enlace web / remoto (`.desktop` URL) desde `+ Nuevo`.
- [x] **2.7** (`ARC-024`) Extracción integrada de comprimidos no-ZIP (`.tar`, `.tar.gz`, `.tgz`, `.tar.xz`, `.tar.bz2`, `.7z`).

## Fase 3 — Vistas de archivos, columnas redimensionables y modos Windows 11 (`VIEW`)
- [x] **3.1** (`VIEW-028`, `VIEW-029`, `VIEW-032`, `VIEW-046`, `VIEW-072`) Columnas configurables en Detalles con persistencia, `Ctrl+KP+` para ajustar todas y `Restablecer anchos`.
- [x] **3.2** (`VIEW-071`) Vistas **Mosaicos (Tiles)** y **Contenido (Content)** estilo Windows 11 en `ox-core` + `ui.rs` + menú `Ver`.
- [x] **3.3** (`VIEW-016`) Etiquetas de ordenación dependientes de la clave (`A → Z`, `Más reciente`, `Más grande`).
- [x] **3.4** (`VIEW-041`) Información contextual y detalles enriquecidos por elemento.
- [x] **3.5** (`VIEW-060`, `VIEW-064`) Acciones `Copiar al otro panel` / `Mover al otro panel` en vista dividida.
- [x] **3.6** (`VIEW-065`, `VIEW-066`) Indicador de rama Git en barra de estado para repositorios y formato octal de permisos.

## Fase 4 — Menú contextual avanzado y acciones del escritorio (`CMD`)
- [x] **4.1** (`CMD-008`) Estilo seleccionable **Windows 10 clásico** (lista completa con iconos y atajos sin barra inferior) vs **Windows 11 compacto**.
- [x] **4.2** (`CMD-020`) Entrada `Pegar` integrada en ambos estilos de menú.
- [x] **4.3** (`CMD-021`) Mantener `Mayús` cambia `Mover a la Papelera` → `Eliminar permanentemente`.
- [x] **4.4** (`CMD-022`) Acciones `Copiar al otro panel` / `Mover al otro panel` en menú contextual cuando hay vista dividida.
- [x] **4.5** (`CMD-028`, `CMD-026`) `Establecer como fondo de pantalla` para imágenes y `Enviar por correo…` (`xdg-email`).

## Fase 5 — Drag & Drop avanzado (`DND` / `OPS-045` / `OPS-046`)
- [x] **5.1** (`DND-011`, `DND-028`) Etiqueta flotante de arrastre indicando acción (`Copiar aquí` / `Mover aquí` / `Crear enlace`) y nº de elementos.
- [x] **5.2** (`DND-017`, `DND-018`, `DND-019`) Modificadores `Ctrl` (Copiar), `Shift` (Mover) y `Alt` / `Ctrl+Shift` (Crear enlace) durante arrastre interno y Wayland.
- [x] **5.3** (`DND-006`, `DND-007`) Supresión de arrastre mientras hay una operación activa y supresión limpia de clics.
- [x] **5.4** (`OPS-045`) Soltar elementos sobre `Papelera` en el panel lateral para enviarlos a la papelera.

## Fase 6 — Barra de direcciones, pestañas, Propiedades, Abrir y Accesibilidad (`NAV` / `TAB` / `PROP` / `OPEN` / `LOOK` / `ACC` / `CLIP` / `UPD`)
- [x] **6.1** (`NAV-030`, `NAV-036`) Autocompletado con `Tab` en barra de direcciones y apertura de URLs `http(s)://` en el navegador predeterminado.
- [x] **6.2** (`OPEN-023`) Panel integrado `Comparar archivos` (diff unificado de 2 archivos seleccionados desde el menú contextual).
- [x] **6.3** (`LOOK-017`) Emblemas visuales en enlaces simbólicos y archivos de solo lectura.
- [x] **6.4** (`ACC-015`, `UPD-010`) Ciclo de foco con `F6` entre barra de direcciones, búsqueda y panel de archivos; banderas CLI `--version` y `--diagnose` / `--check`.

## Fase 7 — Banco E2E ampliado, auditoría y verificación final
- [x] **7.1** Ampliado `tools/parity_bank.py` a **23/23 pruebas E2E** cubriendo Fases 1–6 (reporte en `results/parity_bank_report.md`).
- [x] **7.2** Verificación completa en verde con **0 errores y 0 advertencias**: `cargo build --release`, `cargo test --release` (14/14), `GVFS_DISABLE_FUSE=1 ./verify`, `LC_ALL=C ./tools/test-core` (1,448 passed) y `tools/parity_bank.py` (23/23).

---

## Bloqueado por entorno (requiere hardware/servicios externos)
- Servidores de red reales SMB/CIFS, SFTP/SSH, FTP/FTPS, WebDAV, NFS y Samba usershares (`NET-003..035`, `ARC-007`, `DND-004`).
- Dispositivos físicos USB/MTP/cámaras/discos ópticos e imágenes ISO montadas (`DEV-002..011`, `XFER-021..026`).
- Integraciones de escritorio específicas externas: Zorin Connect, KDE Plasma `Super+E`, cuentas en línea GNOME/GOA (`DEV-013`, `CMD-027`).
- Instantáneas Btrfs/Snapper reales y correo por portal Email de escritorio (`PROP-022..032`, `CMD-037`).
