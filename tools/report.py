from pathlib import Path
import csv,statistics as st,json,hashlib,os
os.chdir(Path(__file__).resolve().parents[1])
base=Path('results')
meta=json.loads((base/'environment.json').read_text())
apps={'GTK':'../OpenXplorer-Zero-anterior/openxplorer-native','Prev':'../OpenXplorer-Zero-anterior/openxplorer-zero','Zero':'target/release/openxplorer-zero'}
for app,binary in apps.items():
    assert meta[app]['sha256']==hashlib.sha256(Path(binary).read_bytes()).hexdigest()
rows=list(csv.DictReader((base/'samples.csv').open()))
assert len(rows)==72
text="""# OpenXplorer Zero · resultados locales

Se comparan OpenXplorer GTK 2.0.33, la versión anterior de Zero con el modo de compatibilidad cerrado (Prev) y Zero con Configuración, Este equipo y paneles Wayland. El programa de referencia y el ejecutable previo viven fuera del proyecto y se usan solo durante la comparación.

## Tiempo hasta el listado en milisegundos

Cada cifra es la mediana de seis rondas tras descartar un calentamiento por versión y tamaño. El orden rota y se invierte por pares. Un cambio negativo significa que Zero tarda menos o usa menos memoria que la versión indicada.
"""
for k in ['listing_ms','pss_mib']:
    if k=='pss_mib':text+='\n## Memoria proporcional del proceso en MiB\n'
    text+="""
| Archivos | GTK | Prev | Zero | Zero frente a GTK | Zero frente a Prev |
|---:|---:|---:|---:|---:|---:|
"""
    for n in [100,1000,10000,100000]:
        def metric(a):
            values=[float(r[k]) for r in rows if r['app']==a and int(r['entries'])==n]
            assert len(values)==6
            return st.median(values)
        t,p,z=map(metric,apps)
        text+=f'| {n:,} | {t:.2f} | {p:.2f} | {z:.2f} | {(z/t-1)*100:+.1f} % | {(z/p-1)*100:+.1f} % |\n'
a,p,b=[meta[v]['bytes']/1048576 for v in apps]
text+=f"""
## Tamaño y método

GTK ocupa {a:.2f} MiB, Prev {p:.2f} MiB y Zero {b:.2f} MiB. El tamaño de Prev excluye el ejecutable adicional que necesitaba para los diálogos. Quedan fuera las bibliotecas dinámicas, fuentes, copias de referencia y cachés de compilación.

- Cola exclusiva de Blood con flock, Mutter privado de 1280 × 800 a 60 Hz, D-Bus y perfil temporales, ventanas de 1080 × 620 en tema oscuro, vista de detalles. Archivos .txt vacíos sobre /tmp en caliente con GIO local. GTK usa Cairo. Ningún otro trabajo de esta prueba comparte el turno.
- Se inicia el reloj antes de crear el proceso. Se mide hasta el comienzo del primer dibujo con el listado terminado, antes de presentar la imagen en pantalla. GTK usa el modo de captura y escribe el PNG después de la marca. Zero valida la cantidad de filas. La PSS reparte el coste de las páginas compartidas entre los procesos y se toma cerca de 45 ms después de la marca, durante la actividad de arranque. [Muestras](results/samples.csv) · [Medianas](results/summary.csv) · [Hashes](results/environment.json).
- Se comparan implementaciones con diferente trabajo de metadatos. Zero clasifica por extensión y dibuja solo el área visible. El ensayo no predice el rendimiento en discos fríos, sobre SMB, con miniaturas, con el índice activo o durante transferencias. Las diferencias pequeñas pueden deberse a ruido.

## Desplazamiento de 10 000 archivos

| Aplicación | CPU en 500 ms de reposo | CPU con 30 AvPág | PSS antes de mover |
|---|---:|---:|---:|
"""
scroll=list(csv.DictReader((base/'scroll.csv').open()))
for a in apps:
    def median(k):
        values=[float(r[k]) for r in scroll if r['app']==a]
        assert len(values)>=2
        return st.median(values)
    text+=f"| {a} | {median('idle_cpu_ms_500ms'):.1f} ms | {median('page_down_cpu_ms'):.1f} ms | {median('pss_mib'):.2f} MiB |\n"
text+="""
**CPU no concluyente.** GTK presentó búferes aun en reposo en el compositor virtual. Durante la prueba de desplazamiento su búfer con decoración fue de 1112 × 653 y el de Zero de 1080 × 620. Se mide el proceso completo con trazas de Wayland, incluida tarea de fondo. No se puede deducir el coste aislado del desplazamiento, FPS ni autonomía. [Registro de navegación](results/scroll.csv).

## Comprobaciones

[Auditoría](results/audit.md) · [Uso y límites](README.md) · [Pruebas generales](results/verify.log) · [Sesiones, selección, índice y ZIP](results/extended.log) · [Arrastre](results/drag.log) · [Entre ventanas](results/interop.log) · [Paneles de Zero](results/dialogs.log) · [Navegación y ajustes](results/navigation.log) · [Papelera](results/recycle.log) · [Integración](results/desktop.log) · [Inventario de la original](reference/native/parity/features.toml)

[Original](results/gtk.png) · [Zero oscuro](results/zero.png) · [Claro](results/light.png) · [Iconos](results/grid.png) · [Este equipo](results/computer.png) · [Configuración](results/settings.png) · [Opciones de carpeta](results/folder-options.png) · [Inicio](results/home.png) · [Red](results/network.png) · [Papelera](results/recycle.png)
"""
combined=list(csv.DictReader((base/'combined.csv').open()))
assert len(combined)==3
old,new=[st.median(float(r[k]) for r in combined) for k in ('previous_total','native_total')]
text+=f"""
## Propiedades con un archivo seleccionado

Tres rondas por versión, con una carpeta que contiene un solo archivo, Alt+Intro en Zero y una pausa de 650 ms después de detectar el panel. El banco de pruebas lanza la orden original de Propiedades de Prev con el ejecutable trasladado, porque la ruta compilada ya no existe. Antes se sumaban el proceso de Zero y la segunda ventana de compatibilidad, con una mediana de **{old:.2f} MiB PSS**. Ahora el único proceso usa **{new:.2f} MiB PSS**, un **{100*(1-new/old):.1f} % menos**. Se excluyen servicios de escritorio. [Datos](results/combined.csv).
"""
Path('RESULTADOS.md').write_text(text)
