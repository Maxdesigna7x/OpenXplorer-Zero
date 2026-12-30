// SPDX-License-Identifier: AGPL-3.0-only
//! Self-contained Settings UI helpers: continuous slider math/rendering and
//! category parity inventory against the original GTK 4 OpenXplorer settings.

use randy_wayland::paint::{Canvas, Rect};

/// Specification of a continuous slider control in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderSpec {
    /// Logical identifier (e.g. `0` = grid gap, `1` = grid padding, `2` = corner radius, `3` = zoom).
    pub id: u8,
    /// Display title rendered above the track.
    pub title: &'static str,
    /// Current value within `min..=max`.
    pub value: i32,
    /// Minimum inclusive value.
    pub min: i32,
    /// Maximum inclusive value.
    pub max: i32,
    /// Default value restored by the "Por defecto" button.
    pub default_val: i32,
    /// Suffix unit shown next to the numeric readout (e.g. `"px"` or `"%"`).
    pub unit: &'static str,
}

/// Colors needed to paint a slider row on a [`Canvas`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderStyle {
    pub bg: u32,
    pub surface: u32,
    pub line: u32,
    pub fg: u32,
    pub dim: u32,
    pub accent: u32,
}

/// Computed rectangles for a slider row so hit-testing and dragging stay aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderLayout {
    /// Outer rounded card rectangle.
    pub card: Rect,
    /// Visual 6 px track bar.
    pub track: Rect,
    /// Generous pointer hit target covering the track and thumb for continuous dragging.
    pub hit_track: Rect,
    /// "Por defecto" reset button rectangle.
    pub reset_btn: Rect,
}

/// Compute the layout rectangles for a slider row at `(left, y)` with `width`.
pub fn slider_layout(left: i32, y: i32, width: i32) -> SliderLayout {
    let card = Rect(left, y, width, 68);
    let track_w = (width - 220).clamp(140, 240);
    let track = Rect(left + 16, y + 42, track_w, 6);
    let hit_track = Rect(track.0 - 8, y + 26, track.2 + 16, 32);
    let reset_x = (track.0 + track.2 + 84).min(left + width - 108);
    let reset_btn = Rect(reset_x, y + 32, 94, 26);
    SliderLayout {
        card,
        track,
        hit_track,
        reset_btn,
    }
}

/// Map a horizontal pointer position `cursor_x` along `track` to an integer value
/// in `min..=max`, suitable for continuous mouse dragging and direct track clicks.
pub fn slider_value_from_x(track: Rect, cursor_x: i32, min: i32, max: i32) -> i32 {
    if min >= max || track.2 <= 0 {
        return min;
    }
    let rel = (cursor_x - track.0).clamp(0, track.2) as f32;
    let ratio = rel / track.2 as f32;
    let span = (max - min) as f32;
    (min as f32 + ratio * span).round() as i32
}

/// Draw a complete slider card with track fill, thumb, numeric readout, and reset button.
#[allow(dead_code)]
pub fn draw_slider_row(
    c: &mut Canvas<'_>,
    spec: SliderSpec,
    layout: SliderLayout,
    style: SliderStyle,
    dragging: bool,
) {
    let border = if dragging { style.accent } else { style.line };
    c.rounded(layout.card, 10, border);
    c.rounded(layout.card.inset(1), 9, style.surface);
    draw_slider_row_inline(c, spec, layout, style, dragging);
}

/// Draw a slider row without an outer card border (for use inside a grouped container card).
pub fn draw_slider_row_inline(
    c: &mut Canvas<'_>,
    spec: SliderSpec,
    layout: SliderLayout,
    style: SliderStyle,
    dragging: bool,
) {
    c.left(
        Rect(layout.card.0 + 16, layout.card.1 + 6, layout.card.2 - 32, 22),
        spec.title,
        113,
        style.fg,
    );

    let clamped = spec.value.clamp(spec.min, spec.max);
    let span = (spec.max - spec.min).max(1) as f32;
    let ratio = ((clamped - spec.min) as f32 / span).clamp(0.0, 1.0);
    let fill = (layout.track.2 as f32 * ratio).round() as i32;

    c.rounded(layout.track, 3, style.line);
    if fill > 0 {
        c.rounded(
            Rect(layout.track.0, layout.track.1, fill, layout.track.3),
            3,
            style.accent,
        );
    }

    // Default tick mark on the track when default_val lies inside min..=max.
    if spec.default_val >= spec.min && spec.default_val <= spec.max {
        let def_ratio = (spec.default_val - spec.min) as f32 / span;
        let def_x = layout.track.0 + (layout.track.2 as f32 * def_ratio).round() as i32;
        c.rect(Rect(def_x, layout.track.1 + layout.track.3 + 2, 1, 4), style.dim);
    }

    // Thumb (slightly larger while actively dragged).
    let thumb_r = if dragging { 8 } else { 7 };
    let thumb_x = layout.track.0 + fill;
    let thumb_y = layout.track.1 + layout.track.3 / 2;
    c.rounded(
        Rect(thumb_x - thumb_r, thumb_y - thumb_r, thumb_r * 2, thumb_r * 2),
        thumb_r,
        style.accent,
    );
    c.rounded(
        Rect(thumb_x - 4, thumb_y - 4, 8, 8),
        4,
        style.bg,
    );

    let readout = if spec.unit.is_empty() {
        format!("{clamped}")
    } else {
        format!("{clamped} {}", spec.unit)
    };
    c.left(
        Rect(layout.track.0 + layout.track.2 + 12, layout.card.1 + 33, 68, 24),
        &readout,
        113,
        style.fg,
    );

    c.rounded(layout.reset_btn, 5, style.line);
    c.rounded(layout.reset_btn.inset(1), 4, style.bg);
    c.center(layout.reset_btn, "Por defecto", 12, style.fg);
}

/// Draw a section heading above a group of settings rows.
pub fn draw_group_header(c: &mut Canvas<'_>, r: Rect, title: &str, fg: u32) {
    c.left(r, title, 114, fg);
}

/// Logical group of settings inside a category (mirroring GTK `SettingsGroup`).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsGroup {
    pub title: &'static str,
    pub items: Vec<&'static str>,
}

/// Parity report for one Settings category comparing OpenXplorer original vs Zero.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryParity {
    pub category_index: usize,
    pub category_name: &'static str,
    pub groups: Vec<SettingsGroup>,
    pub missing_in_zero: Vec<&'static str>,
}

/// Exact structure of the 8 Settings categories in the original GTK 4 OpenXplorer
/// alongside the options currently missing in `src/settings.rs`.
#[allow(dead_code)]
pub fn original_parity_audit() -> Vec<CategoryParity> {
    vec![
        CategoryParity {
            category_index: 0,
            category_name: "General",
            groups: vec![
                SettingsGroup {
                    title: "Inicio",
                    items: vec![
                        "Abrir nuevas ventanas en (Este equipo / Inicio / Carpeta personalizada)",
                        "Abrir Acceso rápido en Inicio",
                        "Reabrir mis pestañas al iniciar OpenXplorer",
                        "Mantener OpenXplorer preparado (30 min en memoria)",
                    ],
                },
                SettingsGroup {
                    title: "Ventanas y pestañas",
                    items: vec![
                        "Nuevas pestañas se abren (Tras la actual / Al final)",
                        "Carpetas de otras apps se abren en una ventana nueva",
                        "Abrir ventanas nuevas en vista dividida",
                        "La tecla Tab cambia entre paneles divididos",
                        "Ventanas abiertas",
                        "Nueva ventana (Ctrl+N)",
                    ],
                },
                SettingsGroup {
                    title: "Barra de direcciones",
                    items: vec![
                        "Mostrar la ruta completa",
                        "Mostrar la ruta completa en la barra de título",
                        "Escribir direcciones en lugar de migas de pan en ventanas nuevas",
                    ],
                },
                SettingsGroup {
                    title: "Arrastrar pestañas y archivos",
                    items: vec![
                        "Mover pestañas entre ventanas",
                        "Arrastrar archivos a otras apps",
                        "Soltar archivos sobre carpetas",
                    ],
                },
            ],
            missing_in_zero: vec![
                "Carpeta personalizada de inicio (campo de ruta + Examinar + Usar actual)",
                "Mantener OpenXplorer preparado en memoria (stay_ready)",
                "Carpetas desde otras apps en nueva ventana (external_folders_in_new_window)",
                "La tecla Tab cambia entre paneles divididos (tab_switches_split_panes)",
                "Mostrar la ruta completa en la barra de título (full_path_in_title)",
                "Barra de direcciones editable en ventanas nuevas (editable_location)",
                "Selector de ventanas abiertas / botón Nueva ventana",
                "Grupo informativo plegado 'Arrastrar pestañas y archivos'",
            ],
        },
        CategoryParity {
            category_index: 1,
            category_name: "Apariencia",
            groups: vec![
                SettingsGroup {
                    title: "Tema",
                    items: vec![
                        "Tema (Sistema / Claro / Oscuro)",
                        "Tamaño de texto (80 % – 200 % con pasos)",
                        "Usar la fuente del escritorio",
                    ],
                },
                SettingsGroup {
                    title: "Iconos y carpetas",
                    items: vec![
                        "Tarjetas de tema de iconos (Sistema / Papirus Dark / Numix / Flat Remix Blue)",
                        "Color de carpetas (muestras circulares + color personalizado)",
                        "Color de carpetas en Detalles (independiente)",
                    ],
                },
                SettingsGroup {
                    title: "Diseño personalizado",
                    items: vec![
                        "Vista previa en vivo de cuadrícula",
                        "Espaciado de cuadrícula (gap, 0–24 px)",
                        "Relleno de cuadrícula (padding, 0–24 px)",
                        "Radio de esquinas (corner radius, 0–24 px)",
                        "Selección azul de archivos",
                    ],
                },
                SettingsGroup {
                    title: "Paletas clara y oscura",
                    items: vec![
                        "12 tokens de color editables (fondo, barra lateral, barra de título, menú, texto, bordes, selección) + Restablecer paleta",
                    ],
                },
                SettingsGroup {
                    title: "Distribución",
                    items: vec![
                        "Vista compacta",
                        "Animar zoom de carpeta / Animar redimensión / Duración (ms)",
                        "Ocultar flechas de expansión en la barra lateral",
                        "Mostrar más elementos en panel de navegación",
                        "Mostrar más elementos en el menú de pestañas",
                        "Estilo del menú contextual (Win 10 clásico / Win 11 compacto)",
                        "Posición de botones en menú contextual (Cerca del puntero / Arriba / Abajo)",
                        "Mayús+F10 abre el menú clásico",
                        "Restablecer anchos de barra lateral y columnas",
                    ],
                },
            ],
            missing_in_zero: vec![
                "Tarjeta de tema 'Sistema' (actualmente solo Claro y Oscuro)",
                "Usar la fuente del escritorio (desktop_font)",
                "Color de carpetas independiente en Detalles (detail_folder_color) y color personalizado",
                "Detección real e iconos reales de temas instalados (Papirus Dark / Numix / Flat Remix Blue)",
                "Paletas personalizables clara/oscura de 12 tokens + Restablecer colores",
                "Vista compacta (compact_density)",
                "Animar zoom de carpeta, animar redimensión de ventana y duración (ms)",
                "Ocultar flechas de expansión en barra lateral (hide_expand_arrows)",
                "Mostrar más elementos en panel lateral y en menú de pestañas",
                "Estilo de menú contextual (Win10/Win11) y posición de botones (strip_position)",
                "Botón Restablecer anchos de barra lateral y columnas",
            ],
        },
        CategoryParity {
            category_index: 2,
            category_name: "Archivos y carpetas",
            groups: vec![
                SettingsGroup {
                    title: "Vistas de carpeta",
                    items: vec![
                        "Recordar la vista de cada carpeta",
                        "Precargar carpetas al pasar el cursor",
                    ],
                },
                SettingsGroup {
                    title: "Detalles",
                    items: vec![
                        "Fechas relativas (Hoy, Ayer)",
                        "Mostrar el número de elementos en carpetas",
                        "Carpetas expandibles en Detalles",
                        "Casillas de selección de elementos",
                        "Mostrar casillas solo al mantener Ctrl",
                        "Calcular tamaños de carpeta + Cómo se calculan los tamaños",
                    ],
                },
                SettingsGroup {
                    title: "Copiar y mover",
                    items: vec!["Al reemplazar un archivo, mover el anterior a la Papelera"],
                },
                SettingsGroup {
                    title: "Portapapeles",
                    items: vec![
                        "Pegar imágenes como archivos nuevos",
                        "Copiar también las rutas como texto",
                    ],
                },
                SettingsGroup {
                    title: "Vistas previas y miniaturas",
                    items: vec![
                        "Mostrar vistas previas (interruptor maestro)",
                        "Imágenes",
                        "Vídeos",
                        "Documentos y otros archivos",
                        "También en carpetas de red",
                        "Omitir archivos muy grandes (> 50 MB)",
                    ],
                },
            ],
            missing_in_zero: vec![
                "Precargar carpetas al pasar el cursor (preload_folders)",
                "Fechas relativas Hoy/Ayer (absolute_dates)",
                "Mostrar número de elementos en carpetas (count_folder_items)",
                "Carpetas expandibles en vista Detalles (expandable_folders)",
                "Subpágina informativa 'Cómo se calculan los tamaños de carpeta'",
                "Al reemplazar un archivo, mover el anterior a la Papelera (recycle_replaced_files)",
                "Pegar imágenes del portapapeles como archivos nuevos (paste_pictures_as_files)",
                "Copiar también las rutas como texto (copy_paths_as_text)",
                "Interruptor maestro 'Mostrar vistas previas', previsualizar documentos y omitir > 50 MB",
            ],
        },
        CategoryParity {
            category_index: 3,
            category_name: "ZIP y comprimidos",
            groups: vec![
                SettingsGroup {
                    title: "Abrir comprimidos",
                    items: vec![
                        "Abrir comprimidos como carpetas (ZIP y TAR)",
                        "Al hacer doble clic en un ZIP (Como carpeta / En ventana emergente)",
                    ],
                },
                SettingsGroup {
                    title: "Archivos ZIP desde otras apps",
                    items: vec!["Abrir archivos ZIP de otras apps con OpenXplorer"],
                },
            ],
            missing_in_zero: vec![
                "Selector 'Al hacer doble clic en un ZIP': Como carpeta vs En ventana emergente (zip_opening)",
                "Asociación directa de archivos ZIP con OpenXplorer integrada en esta pestaña",
            ],
        },
        CategoryParity {
            category_index: 4,
            category_name: "Confirmaciones",
            groups: vec![SettingsGroup {
                title: "Preguntar antes de…",
                items: vec![
                    "Mover elementos a la Papelera",
                    "Eliminar permanentemente",
                    "Vaciar la Papelera",
                    "Cerrar una ventana con varias pestañas",
                    "Ejecutar programas y scripts",
                ],
            }],
            missing_in_zero: vec![
                "Interruptor editable para 'Eliminar permanentemente' (confirm_delete)",
                "Confirmar antes de vaciar la Papelera (confirm_empty_trash)",
                "Preguntar antes de ejecutar programas y scripts (ask_to_run_programs)",
            ],
        },
        CategoryParity {
            category_index: 5,
            category_name: "Búsqueda",
            groups: vec![
                SettingsGroup {
                    title: "Tarjeta de estado",
                    items: vec![
                        "Resumen de carpetas indexadas, nombres, tamaño en disco y última actualización",
                        "Botones Actualizar todo y Borrar caché",
                    ],
                },
                SettingsGroup {
                    title: "Resultados de búsqueda",
                    items: vec!["Mostrar la barra de filtros de búsqueda"],
                },
                SettingsGroup {
                    title: "Búsqueda instantánea",
                    items: vec![
                        "Indexar esta carpeta para búsqueda",
                        "Carpetas indexadas",
                        "Indexar carpetas fijadas automáticamente",
                        "Indexar carpetas abiertas con frecuencia (experimental)",
                        "Vigilar cambios en carpetas locales",
                        "Comprobar carpetas de red y no vigiladas cada (30 s / 1 min / 5 min)",
                    ],
                },
                SettingsGroup {
                    title: "Reglas de indexación",
                    items: vec![
                        "Indexar discos locales nuevos automáticamente",
                        "Patrones de nombre omitidos",
                        "Carpetas omitidas",
                        "Carpetas con tamaño mínimo de archivo y umbral en bytes",
                        "Carpetas exentas + Aplicar reglas de índice",
                    ],
                },
            ],
            missing_in_zero: vec![
                "Tarjeta de estado con conteo real, tamaño en disco, 'Actualizar todo' y 'Borrar caché'",
                "Mostrar la barra de filtros de búsqueda (show_search_filter_bar)",
                "Indexar carpetas fijadas automáticamente (PinIndexing)",
                "Indexar carpetas abiertas con frecuencia (experimental, FrequentIndexing)",
                "Grupo completo 'Reglas de indexación' (descubrimiento de discos, exclusiones y excepciones)",
            ],
        },
        CategoryParity {
            category_index: 6,
            category_name: "Apps predeterminadas",
            groups: vec![
                SettingsGroup {
                    title: "Gestor de archivos predeterminado",
                    items: vec![
                        "Tarjeta de estado + botón Hacer OpenXplorer predeterminado",
                        "Incluir 'Mostrar en carpeta'",
                        "Incluir diálogos Abrir y Guardar",
                        "Incluir archivos ZIP",
                    ],
                },
                SettingsGroup {
                    title: "Rutas y escritorio",
                    items: vec![
                        "Carpetas, Enlaces SMB, Archivos ZIP",
                        "Mostrar en carpeta desde navegadores (Probar / Activar)",
                        "Diálogos Abrir y Guardar de otras apps (Activar / Aplicar ahora)",
                        "Super+E abre OpenXplorer (KDE Plasma)",
                    ],
                },
                SettingsGroup {
                    title: "Deshacer y ayuda",
                    items: vec![
                        "Restaurar gestores previos / Restaurar ZIP / Desactivar diálogos / Desactivar Mostrar en carpeta",
                        "Guía de configuración para Zorin y Brave",
                    ],
                },
            ],
            missing_in_zero: vec![
                "Tarjeta de estado con 'Hacer OpenXplorer predeterminado' y sus 3 opciones",
                "Botones 'Probar' / 'Activar' para Mostrar en carpeta y 'Aplicar ahora' para portales",
                "Interruptor Super+E para KDE Plasma",
                "Acciones de deshacer (restaurar previos) y subpágina de ayuda Zorin/Brave",
            ],
        },
        CategoryParity {
            category_index: 7,
            category_name: "Acerca de",
            groups: vec![
                SettingsGroup {
                    title: "Compilación",
                    items: vec!["Tarjeta de versión y motor + botón Acerca de esta compilación"],
                },
                SettingsGroup {
                    title: "Actualizaciones",
                    items: vec![
                        "Buscar actualizaciones",
                        "Buscar actualizaciones automáticamente",
                        "Instalar actualizaciones automáticamente / sin contraseña",
                        "Mostrar el botón Actualizar en la barra de comandos",
                    ],
                },
                SettingsGroup {
                    title: "Ayuda",
                    items: vec![
                        "Atajos de teclado (Ctrl+?)",
                        "Manual de ayuda (F1)",
                    ],
                },
                SettingsGroup {
                    title: "Licencia y código fuente",
                    items: vec!["Leer información de licencia y código fuente (AGPL-3.0-only)"],
                },
            ],
            missing_in_zero: vec![
                "Tarjeta de compilación con botón 'Acerca de esta compilación'",
                "Sección 'Actualizaciones' (buscar, automático, botón en barra de comandos)",
                "Sección 'Ayuda' (Atajos de teclado y Manual de ayuda offline)",
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_value_maps_and_clamps_continuously() {
        let track = Rect(100, 40, 200, 6);

        assert_eq!(slider_value_from_x(track, 0, 0, 32), 0);
        assert_eq!(slider_value_from_x(track, 100, 0, 32), 0);
        assert_eq!(slider_value_from_x(track, 200, 0, 32), 16);
        assert_eq!(slider_value_from_x(track, 300, 0, 32), 32);
        assert_eq!(slider_value_from_x(track, 500, 0, 32), 32);

        // Negative minimum (e.g. text zoom -2..=10).
        assert_eq!(slider_value_from_x(track, 100, -2, 10), -2);
        assert_eq!(slider_value_from_x(track, 200, -2, 10), 4);
        assert_eq!(slider_value_from_x(track, 300, -2, 10), 10);

        // Degenerate track or bounds.
        assert_eq!(slider_value_from_x(Rect(10, 10, 0, 6), 50, 4, 20), 4);
        assert_eq!(slider_value_from_x(track, 200, 10, 10), 10);
        assert_eq!(slider_value_from_x(track, 200, 20, 10), 20);
    }

    #[test]
    fn slider_layout_keeps_hit_target_and_reset_in_card() {
        let layout = slider_layout(20, 100, 520);
        assert!(layout.hit_track.has(layout.track.0, layout.track.1));
        assert!(layout.hit_track.has(layout.track.0 + layout.track.2 - 1, layout.track.1));
        assert!(layout.reset_btn.0 + layout.reset_btn.2 <= layout.card.0 + layout.card.2);
    }

    #[test]
    fn parity_audit_covers_all_eight_categories() {
        let audit = original_parity_audit();
        assert_eq!(audit.len(), 8);
        for (idx, entry) in audit.iter().enumerate() {
            assert_eq!(entry.category_index, idx);
            assert!(!entry.groups.is_empty());
            assert!(!entry.missing_in_zero.is_empty());
        }
    }
}
