# OpenXplorer Zero · Registro de Paridad Visual y UX

Lista persistente de mejoras visuales y de UX frente a OpenXplorer original.

## Completado en esta ronda (verificado con `./verify` en verde)

- [x] **1. Calidad visual y antialiasing**
  - Sprites SVG rasterizados a mayor resolución en `build.rs` (`160 px` para iconos de color y carpetas, `48 px` para simbólicos).
  - Filtrado bilineal con premultiplied alpha + supersampling 2×2 al reducir en `picture()` (`src/ui.rs`).
  - Bordes redondeados con AA (`Canvas::outline`) y texto centrado en 2 líneas (`Canvas::center_wrap2`) en `engine/src/paint.rs`.
- [x] **2. Miniaturas de video, filmstrip y reproducción en hover**
  - Miniaturas de video activas por defecto en vista de iconos (`mp4`, `mkv`, `avi`, `webm`, `mov`, `m4v`, `ogv`) con `-ss 1` y fallback a `0`.
  - Marco de película (filmstrip con perforaciones laterales) en `add_filmstrip()` (`src/data.rs`).
  - Previsualización animada al pasar el ratón sobre un video (`video_hover_frames()` + ciclo de 6 fotogramas cada 350 ms).
- [x] **3. Iconos personalizados de carpetas**
  - Lectura de `metadata::custom-icon` (GVfs, compartido con OpenXplorer original y Files) y `.directory` (`Icon=`).
- [x] **4. Previsualizaciones dentro de carpetas**
  - Composición automática de carpetas con hasta 2 imágenes/videos asomando entre la tapa trasera y delantera (`compose_folder_preview()`).
- [x] **5. Vista de miniaturas (Grid) y zoom máximo**
  - Rango de zoom ampliado a `-1..=14` (celdas hasta ~288 px, miniaturas hasta ~235 px).
  - Nombres en 2 líneas centradas (`center_wrap2`).
  - Tarjetas seleccionadas con color de acento azul y `corner_radius`.
  - Soporte en vivo de `grid_gap`, `grid_padding`, `corner_radius` y `folder_color`.
- [x] **6. Menú de clic derecho estilo Windows 11 / original**
  - Iconos a la izquierda, atajos alineados a la derecha, separadores por grupo y barra inferior de 5 acciones rápidas (`Cortar`, `Copiar`, `Pegar`, `Renombrar`, `Eliminar`).
- [x] **7. Reordenar pestañas superiores con drag & drop**
  - Reordenado en vivo al arrastrar pestañas en `src/events.rs`.
- [x] **8. Panel lateral redimensionable + árbol de carpetas en línea**
  - Arrastrar borde derecho del lateral (160–380 px) y borde izquierdo del panel de detalles (200–420 px).
  - Árbol de carpetas expandible en línea (`>` junto a `Disco local` y subcarpetas) + píldora azul de selección en el lateral.
- [x] **9. Controles de Apariencia en Configuración**
  - Añadidos `Color de carpetas` (9 colores), `Espaciado de cuadrícula (gap)`, `Relleno de cuadrícula (padding)`, `Radio de esquinas (corner radius)` y `Tamaño del texto` en %.
- [x] **10. Barra de estado inferior**
  - Muestra el peso total de los archivos seleccionados (`1 seleccionado · 18,6 KB`).

- [x] **11. Pantalla visual 1 a 1 de Configuración → Apariencia y persistencia**
  - Barra lateral de Configuración con título + subtítulo (`Tu explorador, a tu manera.`) y `← Volver a archivos` abajo a la izquierda.
  - Tarjetas visuales de Tema (`Claro`, `Oscuro`, `Alto contraste`), slider interactivo de `Tamaño de texto`, selector circular de 9 colores de carpeta, caja `Vista previa en vivo` (`Documentos`, `Fotos`, `Notas`), 3 sliders con botón `Por defecto` (`gap`, `padding`, `corner radius`) y toggle `Selección azul de archivos`.
  - Scroll del panel lateral con el árbol expandido arreglado y persistencia en `options.json` (`grid_gap`, `grid_padding`, `corner_radius`, `folder_color`, `blue_selection`, `side_width`).
  - Ajuste fino de contraste en la píldora azul de selección (`#1e5384` en tema oscuro) tras inspeccionar `results/grid.png`.

- [x] **12. Submenú `Comprimir en ▸`, `Abrir como administrador…`, `.ico`/`.svg`, Tema de iconos y General**
  - Submenú desplegable `Comprimir en ▸` (Archivo ZIP, Archivo TAR, 7-Zip, Opciones adicionales…) y `Abrir como administrador…` en el menú de clic derecho Windows 11.
  - Decodificación de `.ico` (PNG embebido) y `.svg` (`rsvg-convert`) para archivos en el grid e iconos personalizados de carpetas.
  - Modos seleccionables de Previsualización de carpetas (`2 miniaturas`, `Portada única`, `Desactivado`) y tarjetas de Tema de iconos (`Sistema`, `Papirus Dark`, `Numix`, `Flat Remix`) persistidos en `options.json`.
  - Tarjetas radio visuales en **Configuración → General** (`Abrir ventanas nuevas en`: `Este equipo` / `Inicio`).

## Estado
Todos los puntos de la lista visual y funcional solicitada están implementados y verificados con `ox-core` (1.426/1.426) y `./verify` en verde.
