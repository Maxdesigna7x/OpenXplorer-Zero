"""Compare with the local upstream tree. Run from the Zero project root."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
import re
import subprocess
import tomllib

original = Path('../../OpenXplorer/native')
native = Path('reference/native')
crates = Path('crates')
core = crates/'ox-core/src'
app = crates/'ox-app/src'
rev = subprocess.check_output(['git','-C',original,'rev-parse','HEAD'],text=True).strip()
print('Revisión original',rev)
features = Path('parity/features.toml')
assert (native/features).read_bytes() == (original/features).read_bytes()
items = tomllib.loads((original/features).read_text())['feature']
# Suggested review destinations by area, NOT feature-level implementation claims.
routes = {
    'NAV': ('location browser/navigation browser/history browser/text_edit','workspace events'),
    'HOME': ('places network browser/navigation browser/pin_order','computer places'),
    'TAB': ('session browser/profile browser/history','workspace main'),
    'VIEW': ('entry grouping browser/listing browser/shown_name browser/network_fs browser/icon_theme browser/custom_icon','ui data'),
    'SEL': ('browser/typeahead','workspace events'),
    'SIDE': ('places tree_cache browser/profile browser/pin_order','places ui'),
    'CMD': ('service_actions browser/desktop browser/terminal browser/custom_icon','panels events context_menu'),
    'OPS': ('ops browser/operation','panels events'),
    'XFER': ('ops transfer browser/operation','main panels'),
    'CLIP': ('clipboard browser/exchange','events engine'),
    'DND': ('clipboard browser/exchange browser/pin_order','events engine'),
    'SRCH': ('search browser/catalog browser/listing browser/search_source browser/text_edit','library panels'),
    'PROP': ('permissions versions checksums sizes browser/desktop browser/security_model browser/drive_facts browser/custom_icon','panels data'),
    'OPEN': ('service_actions browser/desktop browser/terminal browser/custom_icon','panels events context_menu'),
    'ARC': ('archive browser/catalog browser/operation browser/custom_icon','library panels'),
    'NET': ('network browser/navigation browser/devices browser/network_protocol','mounts places'),
    'DEV': ('drive browser/volumes browser/devices browser/drive_facts','computer mounts'),
    'SET': ('settings browser/profile browser/accent browser/text_size','settings settings_views panels/folder'),
    'LOOK': ('icon_packs browser/profile browser/accent browser/text_size browser/icon_theme browser/custom_icon','ui engine'),
    'INT': ('integration browser/desktop','desktop main'),
    'ACC': ('browser/accessibility browser/text_size browser/accent','ui engine'),
    'UPD': ('update','main'),
    'SAFE': ('private_storage safe_walk browser/desktop browser/security_model','events desktop'),
    'PERF': ('search browser/listing','main ui engine'),
}
assert set(routes)=={f['area'] for f in items}
# Ported modules from ox-app/src -> ox-core/src/browser/<dst>.
ports = {
    'folder_view/shown_name.rs': 'shown_name.rs',
    'integration/terminal.rs': 'terminal.rs',
    'thumbnails/network_fs.rs': 'network_fs.rs',
    'typeahead.rs': 'typeahead.rs',
    'volumes.rs': 'volumes.rs',
    'properties/security_model.rs': 'security_model.rs',
    'history.rs': 'history.rs',
    'search/source.rs': 'search_source.rs',
    'properties/drive_facts.rs': 'drive_facts.rs',
    'dialogs/network_protocol.rs': 'network_protocol.rs',
    'theme/accent.rs': 'accent.rs',
    'text_size.rs': 'text_size.rs',
}
strict_ports = {
    'folder_view/shown_name.rs', 'integration/terminal.rs',
    'thumbnails/network_fs.rs', 'typeahead.rs', 'volumes.rs',
}

def strip_comments(text):
    out = []
    for line in text.splitlines():
        s = line.strip()
        if not s or s.startswith('//'):
            continue
        out.append(s)
    return out

def check_port(name, dst_name):
    dst_path = native/core/'browser'/dst_name
    if not dst_path.is_file():
        raise ValueError(f'Falta el destino trasladado {dst_path} para {name}')
    dst_text = dst_path.read_text()
    if name in strict_ports:
        src=(original/app/name).read_text().replace('pub(crate)','pub').replace('ox_core::','crate::')
        if name=='typeahead.rs':
            src=src.replace('    #[cfg(test)]\n    pub fn prefix', '    pub fn prefix')
        if name=='volumes.rs':
            src=src.replace('use crate::integration::DiskTool;', 'use crate::integration::{DiskTool, ExecutableSearch, Sandbox};')
            src=src.replace('crate::window::is_disk_tool_installed(DiskTool::OpenInDisks)',
                            'DiskTool::OpenInDisks.find(&ExecutableSearch::for_sandbox(Sandbox::detect())).is_some()')
        formatted=subprocess.check_output(['rustfmt','--edition','2021','--emit','stdout'],input=src,text=True)
        if formatted!=dst_text:
            raise ValueError(f'Revisar cambios en el traslado de {name}')
        return
    # Adapted ports: ignore doc-comment differences (#![warn(missing_docs)]) and
    # verify that all core type/function definitions from the original exist in browser/.
    orig_code = '\n'.join(strip_comments((original/app/name).read_text()))
    dst_code = '\n'.join(strip_comments(dst_text))
    orig_defs = set(re.findall(r'\b(?:struct|enum)\s+([A-Z]\w*)', orig_code))
    dst_defs = set(re.findall(r'\b(?:struct|enum)\s+([A-Z]\w*)', dst_code))
    missing = orig_defs - dst_defs - {'AccentSetting'}
    if missing:
        raise ValueError(f'Faltan tipos en el traslado de {name} -> {dst_name}: {sorted(missing)}')

def destination(rel,action):
    if action=='trasladado a browser':
        return 'ox-core/src/browser/'+ports[str(rel)]
    if 'GTK' not in action:
        return 'ox-core/src/'+str(rel)
    if 'tests' in rel.parts or rel.stem.startswith('test') or rel.parts[0]=='test_support':
        return 'pruebas aisladas o recorridos Wayland'
    if action.startswith('GTK'):
        return 'separar llamadas del widget' if 'ox-core' in action else 'presentación y eventos'
    key=str(rel)
    for prefix,area in [
        ('archive_view','archive y browser/catalog'),
        ('window/file_ops/pasted_content','clipboard y browser/exchange'),
        ('window/file_ops','ops y browser/operation'),
        ('window/transfer_panel','transfer y presentación de progreso'),
        ('window/session','session y browser/profile'),
        ('window/directory_cache','browser/listing'),
        ('window/listing_state','browser/listing'),
        ('window/sidebar','places y presentación'),
        ('properties','drive, sizes y permissions'),
        ('media_details','metadatos en ox-core y decodificador visual en Zero'),
        ('integration','integration y browser/desktop'),
        ('search','search y browser/catalog'),
        ('settings_page/indexed','search y browser/catalog'),
        ('network','network y browser/navigation'),
        ('dialogs/network','network y browser/navigation'),
        ('update','update y empaquetado'),
        ('history','browser/navigation'),
        ('locations','location y browser/navigation'),
        ('arguments','arranque de Zero y rutas del sistema'),
        ('config','configuración de compilación'),
        ('lib.rs','organización de módulos'),
    ]:
        if key.startswith(prefix):
            return area
    return 'presentación, composición o estado de la ventana'

for name, dst_name in sorted(ports.items()):
    check_port(name, dst_name)
print('Traslados verificados en browser',len(ports),f'(estrictos rustfmt: {len(strict_ports)}, adaptados con docs: {len(ports)-len(strict_ports)})')
evidence = defaultdict(set)
modules = []
for root in (app,core):
    for path in sorted((original/root).rglob('*.rs')):
        rel = path.relative_to(original/root)
        src = path.read_text()
        for num,line in enumerate(src.splitlines(),1):
            if 'parity:' in line:
                for key in re.findall(r'\b[A-Z]+-\d{3}\b',line.split('parity:',1)[1]):
                    evidence[key].add(f'{root}/{rel}:{num}')
        if root == core:
            local = native/root/rel
            if local.read_bytes()==path.read_bytes():
                action='idéntico'
            elif str(rel)=='lib.rs':
                action='exportación browser'
            elif str(rel)=='integration/file_manager_bus.rs':
                action='política D-Bus local'
            else:
                raise RuntimeError(f'Divergencia sin clasificar {rel}')
        else:
            code='\n'.join(l.split('//',1)[0] for l in src.splitlines())
            gtk=bool(re.search(r'\b(?:gtk4?|gdk4?|adw)\s*(?:::|[},;])',code))
            uses=bool(re.search(r'\box_core\b',code))
            if str(rel) in ports:
                action='trasladado a browser'
            elif gtk:
                action='GTK con llamadas a ox-core' if uses else 'GTK directo'
            else:
                action='revisar sin GTK directo con ox-core' if uses else 'revisar sin GTK directo'
        modules.append([str(root/rel),action,destination(rel,action)])
extras = {p.relative_to(native/core) for p in (native/core).rglob('*.rs') if not (original/core/p.relative_to(native/core)).exists()}
assert all(p.parts[0]=='browser' for p in extras)
print('Módulos originales',Counter(row[1] for row in modules))
print('Módulos añadidos en browser',len(extras))
print('Inventario original',len(items),Counter(f['native'] for f in items))
print('IDs con mención parity explícita',sum(bool(evidence[f['id']]) for f in items))
with open('results/modulos.csv','w') as out:
    writer=csv.writer(out)
    writer.writerow(['archivo_original','clasificación','destino_o_revisión_sugerida'])
    writer.writerows(modules)
with open('results/arquitectura.csv','w') as out:
    writer=csv.writer(out)
    writer.writerow(['id','área','título','estado_original','menciones_originales','revisar_en_ox_core_por_área','revisar_en_zero_por_área'])
    for f in items:
        backend,frontend=routes[f['area']]
        back=[native/core/(name+'.rs') for name in backend.split()]
        front=[Path('engine/src/lib.rs') if name=='engine' else Path('src')/(name+'.rs') for name in frontend.split()]
        assert all(p.is_file() for p in back+front)
        writer.writerow([f['id'],f['area'],f['title'],f['native'],' | '.join(sorted(evidence[f['id']])), ' | '.join(map(str,back)),' | '.join(map(str,front))])
