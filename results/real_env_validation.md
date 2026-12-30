# Validación en Entorno Real — OpenXplorer Zero

- **Fecha de ejecución:** 2026-12-29 (`11:06 -0600`)
- **Sistema anfitrión:** Arch Linux (`Linux RandyPC 7.3.9-arch1-1 x86_64`), GNOME en Wayland (`WAYLAND_DISPLAY=wayland-0`, `XDG_CURRENT_DESKTOP=GNOME`)
- **Binario auditado:** `target/release/openxplorer-zero` (11.418.072 bytes / 10,89 MiB)
- **Script reproducible:** `tools/real_env_audit.py` (ejecutado con perfil temporal aislado vía `../zero-desktop`, sin tocar datos reales del usuario ni `/home/randy/Projects/OpenXplorer`)
- **Resultado global:** **PASS** (todas las pruebas ejecutables en este equipo superadas)

---

## 1. Auditoría del Entorno Linux Real (solo lectura / no destructiva)

### 1.1 Temas de iconos
| Origen | Resultado |
|---|---|
| `/usr/share/icons` | `Adwaita`, `AdwaitaLegacy`, `Papirus`, `Papirus-Dark`, `Papirus-Light`, `default`, `hicolor` (+ logos SVG de GNOME) |
| `~/.local/share/icons` | `Papirus-Dark`, `arcmenu`, `hicolor` (+ iconos PNG sueltos de aplicaciones) |
| `gsettings org.gnome.desktop.interface icon-theme` | `'Papirus-Dark'` |
| `~/.config/gtk-3.0/settings.ini` | No existe en este equipo (el tema activo se resuelve vía `gsettings`) |

### 1.2 Herramientas del sistema y versiones
| Herramienta | Estado | Ruta | Versión / Detalle |
|---|---|---|---|
| `ffmpeg` | Disponible | `/usr/bin/ffmpeg` | `ffmpeg version n9.1` |
| `rsvg-convert` | Disponible | `/usr/bin/rsvg-convert` | `rsvg-convert version 2.63.5` |
| `tar` | Disponible | `/usr/bin/tar` | `tar (GNU tar) 1.35` |
| `7z` | Disponible | `/usr/bin/7z` | `7-Zip 26.06 (x64)` |
| `xdg-terminal-exec` | Disponible | `/home/randy/.local/bin/xdg-terminal-exec` | Launcher shell local |
| `xdg-email` | Disponible | `/usr/bin/xdg-email` | `xdg-email 1.2.1` |
| `gvfsd` | Disponible (fuera de `$PATH`) | `/usr/lib/gvfsd` | Backends en `/usr/share/gvfs/mounts`: `admin`, `cdda`, `computer`, `ftp`, `ftpis`, `ftps`, `http`, `localtest`, `network`, `recent`, `sftp`, `trash` |
| `mutter` | Disponible | `/usr/bin/mutter` | `mutter 51.2` |
| `wl-copy` / `wl-paste` | Disponible | `/usr/bin/wl-copy`, `/usr/bin/wl-paste` | `wl-clipboard 2.3.0` |
| `gio` | Disponible | `/usr/bin/gio` | `2.90.2` |
| `orca` | **No instalado** | — | No presente en `$PATH` |

### 1.3 Bus de accesibilidad, D-Bus, Portales y Montajes (`gio mount -l`)
- **D-Bus de sesión:** activo en `unix:path=/run/user/1000/bus`.
- **Bus de accesibilidad (`org.a11y.Bus`):** activo en `unix:path=/run/user/1000/at-spi/bus` (`at-spi-bus-launcher` + `at-spi2-registryd --use-gnome-session` en ejecución).
- **Portales XDG:** activos `org.freedesktop.portal.Desktop`, `org.freedesktop.portal.Documents`, `org.freedesktop.impl.portal.desktop.gnome`, `org.freedesktop.impl.portal.desktop.gtk`, `org.freedesktop.impl.portal.PermissionStore` y `org.freedesktop.FileManager1`. Archivos `.portal` instalados: `gnome-keyring.portal`, `gnome.portal`, `gtk.portal`, `io.winspace.Development.portal`.
- **Dispositivos visibles por `gio mount -l` (sin montar ni desmontar):**
  - `Drive(0): Fanxiang S500Pro 512GB` (`GProxyVolumeMonitorUDisks2`) → `Volume(0): Windows`
  - `Drive(1): WD_BLACK SN770 500GB` (`GProxyVolumeMonitorUDisks2`)
- **Nota GVfs:** en este equipo están instalados los backends `sftp`, `ftp`, `http`, `admin`, `trash`, `recent`, `network`, pero **no** están instalados `gvfs-smb` (`smb.mount`) ni `gvfs-mtp` (`mtp.mount`).

---

## 2. Verificación de Ausencia de Dependencias GTK

| Comprobación | Resultado | Detalle |
|---|---|---|
| `ldd target/release/openxplorer-zero` | **PASS** | 16 bibliotecas enlazadas; 0 coincidencias de `libgtk`, `libgdk`, `libadwaita`, `libwebkit` o `not found` |
| `cargo tree --offline --locked --prefix none -e normal,build` | **PASS** | 0 crates `gtk*`, `gdk*`, `libadwaita*`, `webkit*` |
| `cargo tree --offline --locked -p ox-core --prefix none -e normal,build` | **PASS** | 0 dependencias de interfaz gráfica o Wayland en `ox-core` |
| `/proc/<pid>/maps` en ejecución real (5 ciclos) | **PASS** | 0 bibliotecas GTK/GDK/Adwaita/WebKit cargadas dinámicamente |

---

## 3. Resultados de `tools/real_env_audit.py`

### 3.1 Escenarios de uso real en `../zero-desktop` (Mutter headless 51.2)

| Escenario | Estado | Tiempo | Métricas y verificaciones exactas |
|---|---|---|---|
| **A. Unicode complejo y caracteres especiales** | **PASS** | 1,455 s | 5 entradas creadas (`café_ñ_漢_🚀 #1 %20 ?q "doble" 'simple'.txt`, espacios al inicio/final, cirílico/árabe/japonés, carpeta `carpeta_Ω_🔥_#%?`). `Ctrl+C` generó URI RFC 3986 con codificación `%23`, `%25`, `%3F`, `%27` y UTF-8 decodificable exactamente al path original. Renombrar (`F2` → `renombrado_🎉_#2_%25_?.txt`), Deshacer (`Ctrl+Z`) y Rehacer (`Ctrl+Y`) íntegros en disco. |
| **B. Carpeta grande (5.000 archivos) + facetas recursivas** | **PASS** | 2,806 s | 4.910 entradas directas en raíz + 10 subcarpetas (5.000 archivos totales). Listado inicial: **250,4 ms** (RSS: **18.908 KiB**). Búsquedas recursivas con facetas: `kind:docs` → **45** (504,6 ms), `size:>50` → **50** (504,5 ms), `modified:today` → **20** (504,7 ms), `kind:docs modified:today` → **15** (504,3 ms). RSS tras búsquedas: **21.128 KiB**. |
| **C. Miniaturas, `.ico`, `.svg`, `ffmpeg` y previsualización de carpetas** | **PASS** | 3,709 s | 8 elementos en vista Cuadrícula (`Ctrl+Shift+1`): PNG, JPEG (`ffmpeg`), `.ico` (PNG incrustado), `.svg` (`rsvg-convert`), `.mp4` (`ffmpeg` 2s), carpeta con 2 imágenes (composición de vista previa), carpeta con `.directory` `Icon=` y carpeta con `gio set metadata::custom-icon` (persistido vía `org.gtk.vfs.Metadata`, `rc=0`). Captura `ZERO_SNAPSHOT` generada (2.008.816 bytes), RSS **23.844 KiB**, 0 procesos hijos huérfanos. |
| **D. Operaciones de integridad** | **PASS** | 9,570 s | Duplicar (`Ctrl+D`), crear carpeta (`Ctrl+Shift+N`), renombrar + deshacer + rehacer, conflicto mixto de 4 archivos con revisión individual (Omitir `a.txt`, Conservar ambos `b.txt`/`b (2).txt`, Reemplazar `c.txt` con confirmación, copiar `d.txt`), enlace simbólico (`--panel new-link`), permisos `0600` (`--panel permissions`), compresión y extracción ZIP (`zipfile` verificado), compresión `.tar.gz` (`tarfile` verificado), papelera (`Delete`) y restauración desde `trash:///` vía GVfs. |

### 3.2 Estabilidad en 5 ciclos consecutivos (`GVFS_DISABLE_FUSE=1`)

| Ciclo | Listado (`rows=40`) | Tiempo | VmRSS | FDs abiertos | GTK en `/proc/maps` | Procesos huérfanos nuevos |
|---:|---|---:|---:|---:|---|---:|
| 1 | OK | 30,4 ms | 18.340 KiB | 10 | ninguno | 0 |
| 2 | OK | 30,4 ms | 18.052 KiB | 10 | ninguno | 0 |
| 3 | OK | 30,3 ms | 18.492 KiB | 10 | ninguno | 0 |
| 4 | OK | 30,3 ms | 18.548 KiB | 10 | ninguno | 0 |
| 5 | OK | 30,4 ms | 18.556 KiB | 10 | ninguno | 0 |

- **Estabilidad de memoria:** `VmRSS` osciló entre **18.052 KiB** y **18.556 KiB** (variación neta de +216 KiB entre ciclo 1 y ciclo 5, ~1,1 %), FDs constantes en **10**, y **0** procesos huérfanos (`openxplorer-zero`, `ffmpeg`, `rsvg-convert`) tras cada cierre.

---

## 4. Fallos Reales, Advertencias y Huecos Detectados

1. **Submenú «Comprimir en» y sugerencia TAR (hueco de UX observado):** `ox-core` soporta creación nativa de `.tar`, `.tar.gz`, `.tar.bz2` y `.tar.xz` según la extensión del nombre (validado con `paquete_prueba.tar.gz` en el Escenario D). Sin embargo, en `src/events.rs`, `CompressFormat(fmt)` para formatos distintos de `"zip"` abre `panel("compress-to")`, cuya plantilla por defecto sigue sugiriendo `.zip` en lugar de pre-rellenar `.tar.gz`/`.tar.xz`.
2. **Codificación de comilla simple en URIs (diferencia menor con `Gio.File.get_uri`):** Al copiar un archivo con `'` en el nombre, `openxplorer-zero` codifica `'` como `%27` (válido según RFC 3986 y decodificado correctamente), mientras que `gio` lo deja sin escapar. No causa fallos funcionales en clientes estándar, pero conviene tenerlo presente en pruebas de comparación textual directa.
3. **Advertencia benigna de `gvfsd-trash` al cerrar tras restaurar:** Al finalizar la instancia justo después de restaurar desde `trash:///`, `gvfsd` registró `Error calling org.gtk.vfs.MonitorClient.Changed(): No such interface "org.gtk.vfs.MonitorClient"`. Es una carrera benigna de desconexión D-Bus al terminar el cliente.
4. **Advertencia de limpieza de `.gvfs` en `zero-desktop`:** Al salir del entorno aislado `zero-desktop`, `rm` reportó `no se puede borrar '/tmp/tmp.*/.gvfs': Es un directorio` porque el propio `mutter` dentro de `zero-desktop` activó `gvfsd` sin `GVFS_DISABLE_FUSE=1` heredado en el entorno padre. El paso de `GVFS_DISABLE_FUSE=1` al proceso `openxplorer-zero` sí evitó montajes adicionales del cliente.
5. **Advertencias de Mutter 51.2 headless:** `libmutter-CRITICAL: meta_window_set_stack_position_no_sync: assertion 'window->stack_position >= 0' failed` aparece en el compositor headless sin afectar renderizado ni eventos.

---

## 5. Qué Queda Estrictamente Bloqueado por Entorno / Hardware

Los siguientes escenarios **no** pueden validarse de extremo a extremo en esta máquina sin infraestructura o hardware externo:

- **Servidores de red reales (SMB/CIFS, SFTP, FTP, WebDAV):** No hay servidor NAS/SMB/SFTP de pruebas activo en red local, y además `gvfs-smb` (`smb.mount`) no está instalado en este Arch Linux. Solo se validó la navegación offline de `network:///` y la presencia del backend `sftp.mount`.
- **Dispositivos físicos removibles y teléfonos MTP/PTP:** `gio mount -l` solo reporta los dos NVMe internos (`Fanxiang S500Pro 512GB` con volumen `Windows` y `WD_BLACK SN770 500GB`); no hay pendrive USB desechable, lector óptico ni teléfono MTP conectado, y `gvfs-mtp` no está instalado.
- **Lector de pantalla Orca en sesión gráfica real:** Aunque `org.a11y.Bus` (`at-spi2`) está activo en la sesión GNOME del usuario, `orca` no está instalado en el sistema y no puede auditarse lectura por voz real sobre una ventana interactiva en el escritorio físico.
- **Montaje/formateo destructivo de particiones reales (`UDisks2`):** Por política de seguridad no destructiva, no se montaron, desmontaron ni formatearon volúmenes reales del equipo.
