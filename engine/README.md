# Motor gráfico local para Terminal Zero y Sidebar Zero

La base de manejo de superficies, búferes y el rasterizador se adaptaron de las copias locales de Mission Center Zero, en particular de src/window.rs y src/paint.rs. Se conserva su [licencia](COPYING). La instrumentación de comparacion-zero/commit.py deriva de tools/compare.py del mismo proyecto. Las dos aplicaciones tienen su propio Cargo.lock y consumen esta biblioteca por ruta local.

- Conexión Wayland mediante wayland-client de Rust, xdg-shell y superficies ARGB premultiplicadas. Uno o dos búferes memfd mapeados con memmap2. El compositor libera cada búfer antes de volver a pintarlo.
- Contornos de fuentes de ab_glyph y caché acotada de máscaras por glifo, tamaño y peso. Los trazos, curvas de los bordes, iconos, mezcla de colores y composición de la interfaz se programan en Rust. ZERO_FONT admite una fuente local compatible.
- Bucle de eventos poll para Wayland, vencimientos, descriptores de PTY y portapapeles. Las actualizaciones esperan el callback de fotograma del compositor. El protocolo recibe la superficie completa como dañada, aunque Terminal pueda reutilizar las filas del búfer anterior.
- Las dependencias dinámicas del sistema y el controlador de la GPU se mantienen. Los clientes no enlazan ningún toolkit gráfico ni libwayland. La integración de GNOME es opcional y está separada del cliente.

El script zero-build ejecuta las compilaciones y pruebas con el bloqueo global. Está configurado para la caché de Cargo de este equipo, x86-64-v3 y Rust 1.100.1. Los paquetes de Rust nuevos se resolvieron con Cargo durante la preparación inicial. No hay instalación de escritorio.
