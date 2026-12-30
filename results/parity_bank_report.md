# Banco de Pruebas UX y Paridad — OpenXplorer Zero

**Resultado:** 23/23 pruebas aprobadas

| Área | Prueba | Estado | Detalle |
|------|--------|--------|---------|
| Archivos | Carga inicial de carpeta con iconos custom | PASS | `tabs=1 panes=1 rows=8 selected=0 tree=false locations=None msg= pc=false` |
| Zoom vs Texto | Ctrl+Scroll escala cuadrícula sin cambiar tamaño de texto global | PASS | `view.zoom=4, options.text_size=100` |
| Selección | Rectángulo de selección acotado al panel de archivos (sin crash ni desborde) | PASS | `tabs=1 panes=1 rows=8 selected=1 tree=false locations=None msg= pc=false` |
| Barra de direcciones | Foco Ctrl+L, seleccionar todo Ctrl+A y copiar Ctrl+C | PASS | `OK` |
| Búsqueda | Foco Ctrl+F y cancelación Esc | PASS | `OK` |
| Configuración | Categoría 0 accesible y renderizada con grupos | PASS | `category=0` |
| Configuración | Categoría 1 accesible y renderizada con grupos | PASS | `category=1` |
| Configuración | Categoría 2 accesible y renderizada con grupos | PASS | `category=2` |
| Configuración | Categoría 3 accesible y renderizada con grupos | PASS | `category=3` |
| Configuración | Categoría 4 accesible y renderizada con grupos | PASS | `category=4` |
| Configuración | Categoría 5 accesible y renderizada con grupos | PASS | `category=5` |
| Configuración | Categoría 6 accesible y renderizada con grupos | PASS | `category=6` |
| Configuración | Categoría 7 accesible y renderizada con grupos | PASS | `category=7` |
| Zoom vs Texto | Slider Tamaño de texto modifica options.text_size sin tocar view.zoom | PASS | `options.text_size=170, view.zoom=4` |
| Configuración | Scroll en Apariencia con clipping superior activo | PASS | `OK` |
| Navegación | Volver a archivos desde Configuración | PASS | `OK` |
| Menú contextual | Clic derecho en fondo y cierre con Esc | PASS | `OK` |
| Pestañas | Abrir Ctrl+T y cerrar Ctrl+W | PASS | `OK` |
| Vista dividida | Activar y desactivar F3 | PASS | `OK` |
| Panel lateral | Navegación a Este equipo | PASS | `OK` |
| Accesibilidad | F6 cicla el foco entre Barra de direcciones, Búsqueda y Panel | PASS | `OK` |
| Vistas | Ctrl+KP+ restablece anchos de columnas | PASS | `OK` |
| CLI | Banderas --version y --diagnose | PASS | `OpenXplorer Zero 0.1.0` |
