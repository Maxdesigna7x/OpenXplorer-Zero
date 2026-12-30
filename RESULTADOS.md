# OpenXplorer Zero · resultados locales

Se comparan OpenXplorer GTK 2.0.33, la versión anterior de Zero con el modo de compatibilidad cerrado (Prev) y Zero con Configuración, Este equipo y paneles Wayland. El programa de referencia y el ejecutable previo viven fuera del proyecto y se usan solo durante la comparación.

## Tiempo hasta el listado en milisegundos

Cada cifra es la mediana de seis rondas tras descartar un calentamiento por versión y tamaño. El orden rota y se invierte por pares. Un cambio negativo significa que Zero tarda menos o usa menos memoria que la versión indicada.

| Archivos | GTK | Prev | Zero | Zero frente a GTK | Zero frente a Prev |
|---:|---:|---:|---:|---:|---:|
| 100 | 233.57 | 2.80 | 2.95 | -98.7 % | +5.2 % |
| 1,000 | 297.06 | 15.32 | 15.56 | -94.8 % | +1.5 % |
| 10,000 | 330.83 | 15.72 | 16.65 | -95.0 % | +6.0 % |
| 100,000 | 641.46 | 105.11 | 103.21 | -83.9 % | -1.8 % |

## Memoria proporcional del proceso en MiB

| Archivos | GTK | Prev | Zero | Zero frente a GTK | Zero frente a Prev |
|---:|---:|---:|---:|---:|---:|
| 100 | 45.70 | 7.57 | 8.97 | -80.4 % | +18.5 % |
| 1,000 | 55.29 | 7.62 | 9.37 | -83.1 % | +23.0 % |
| 10,000 | 74.00 | 8.68 | 9.88 | -86.6 % | +13.8 % |
| 100,000 | 226.88 | 19.40 | 16.94 | -92.5 % | -12.7 % |

## Tamaño y método

GTK ocupa 29.70 MiB, Prev 8.15 MiB y Zero 11.18 MiB. El tamaño de Prev excluye el ejecutable adicional que necesitaba para los diálogos. Quedan fuera las bibliotecas dinámicas, fuentes, copias de referencia y cachés de compilación.

- Cola exclusiva de Blood con flock, Mutter privado de 1280 × 800 a 60 Hz, D-Bus y perfil temporales, ventanas de 1080 × 620 en tema oscuro, vista de detalles. Archivos .txt vacíos sobre /tmp en caliente con GIO local. GTK usa Cairo. Ningún otro trabajo de esta prueba comparte el turno.
- Se inicia el reloj antes de crear el proceso. Se mide hasta el comienzo del primer dibujo con el listado terminado, antes de presentar la imagen en pantalla. GTK usa el modo de captura y escribe el PNG después de la marca. Zero valida la cantidad de filas. La PSS reparte el coste de las páginas compartidas entre los procesos y se toma cerca de 45 ms después de la marca, durante la actividad de arranque. [Muestras](results/samples.csv) · [Medianas](results/summary.csv) · [Hashes](results/environment.json).
- Se comparan implementaciones con diferente trabajo de metadatos. Zero clasifica por extensión y dibuja solo el área visible. El ensayo no predice el rendimiento en discos fríos, sobre SMB, con miniaturas, con el índice activo o durante transferencias. Las diferencias pequeñas pueden deberse a ruido.

## Desplazamiento de 10 000 archivos

| Aplicación | CPU en 500 ms de reposo | CPU con 30 AvPág | PSS antes de mover |
|---|---:|---:|---:|
| GTK | 505.7 ms | 1897.8 ms | 110.15 MiB |
| Prev | 0.0 ms | 23.0 ms | 10.60 MiB |
| Zero | 0.0 ms | 56.2 ms | 12.43 MiB |

**CPU no concluyente.** GTK presentó búferes aun en reposo en el compositor virtual. Durante la prueba de desplazamiento su búfer con decoración fue de 1112 × 653 y el de Zero de 1080 × 620. Se mide el proceso completo con trazas de Wayland, incluida tarea de fondo. No se puede deducir el coste aislado del desplazamiento, FPS ni autonomía. [Registro de navegación](results/scroll.csv).

## Comprobaciones

[Auditoría](results/audit.md) · [Uso y límites](README.md) · [Pruebas generales](results/verify.log) · [Sesiones, selección, índice y ZIP](results/extended.log) · [Arrastre](results/drag.log) · [Entre ventanas](results/interop.log) · [Paneles de Zero](results/dialogs.log) · [Navegación y ajustes](results/navigation.log) · [Papelera](results/recycle.log) · [Integración](results/desktop.log) · [Inventario de la original](reference/native/parity/features.toml)

[Original](results/gtk.png) · [Zero oscuro](results/zero.png) · [Claro](results/light.png) · [Iconos](results/grid.png) · [Este equipo](results/computer.png) · [Configuración](results/settings.png) · [Opciones de carpeta](results/folder-options.png) · [Inicio](results/home.png) · [Red](results/network.png) · [Papelera](results/recycle.png)

## Propiedades con un archivo seleccionado

Tres rondas por versión, con una carpeta que contiene un solo archivo, Alt+Intro en Zero y una pausa de 650 ms después de detectar el panel. El banco de pruebas lanza la orden original de Propiedades de Prev con el ejecutable trasladado, porque la ruta compilada ya no existe. Antes se sumaban el proceso de Zero y la segunda ventana de compatibilidad, con una mediana de **75.53 MiB PSS**. Ahora el único proceso usa **11.39 MiB PSS**, un **84.9 % menos**. Se excluyen servicios de escritorio. [Datos](results/combined.csv).
