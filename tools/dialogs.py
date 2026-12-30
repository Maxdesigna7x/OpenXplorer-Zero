"""Only against the private test compositor and bus created by zero-desktop."""
import os,time,subprocess as sp,sys
from pathlib import Path
from gi.repository import Gio,GLib
assert os.environ['WAYLAND_DISPLAY'].startswith('zero-pair-') and os.environ['HOME']==os.environ['XDG_RUNTIME_DIR']
bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
name='org.gnome.Mutter.RemoteDesktop'
path='/org/gnome/Mutter/RemoteDesktop'
def call(path,iface,method,args=None):
    return bus.call_sync(name,path,iface,method,args,None,Gio.DBusCallFlags.NONE,3000,None).unpack()
session,=call(path,name,'CreateSession')
if 'info' in sys.argv:
    print(call(session,'org.freedesktop.DBus.Introspectable','Introspect')[0])
    sys.exit()
def send(keys):
    for d,codes in [(True,keys),(False,keys[::-1])]:
        for code in codes:call(session,name+'.Session','NotifyKeyboardKeycode',GLib.Variant('(ub)',(code,d)))
    time.sleep(.09)
call(session,name+'.Session','Start')
send([42]) # Attach the first virtual keyboard before the client opens.
cwd=Path(os.environ['HOME'])/'prueba ñ espacio'
cwd.mkdir()
exe=Path(__file__).parent.resolve().parent/'target/release/openxplorer-zero'
def wait(cond):
    for _ in range(80):
        if cond():return
        time.sleep(.04)
from contextlib import contextmanager
from zipfile import ZipFile
folder=Path.home()/'other'
folder.mkdir()
file=cwd/'alpha.txt'
file.write_text('test')
archive=cwd/'beta.zip'
with ZipFile(archive,'w') as z:z.writestr('nested/alpha.txt','test')
trace=Path.home()/'log'
import stat
from contextlib import contextmanager
root=exe.parents[2]
log=Path.home()/'test.log'
@contextmanager
def opened(key,target=file,snap=False):
    opts=dict(os.environ,OX_TRACE='1',GIO_USE_VFS='local')
    if snap:opts['ZERO_SNAPSHOT']=str(Path.home()/'view.ppm')
    args=['--panel',key] if key else []
    with log.open('w') as f,sp.Popen([exe,*args,'--select',target],env=opts,stderr=f) as p:
        try:
            def check(cond):
                for _ in range(100):
                    if cond():return
                    if p.poll()!=None:break
                    time.sleep(.04)
                raise AssertionError((key,p.poll(),log.read_text()[-620:]))
            def page(name):check(lambda:('tab=' if name=='Configuración' else 'panel=')+name in log.read_text())
            check(lambda:('tab=Configuración' if key=='settings' else 'selected=1') in log.read_text())
            yield page,check
            if snap:
                assert p.wait(4)==0
                sp.run(['ffmpeg','-loglevel','error','-y','-i',Path.home()/'view.ppm',root/'results'/f'{key}.png'],check=True)
            else:
                assert p.poll()==None
                maps=Path(f'/proc/{p.pid}/maps').read_text()
                assert not any(lib in maps for lib in ['libgtk','libgdk-','libadwaita','libwebkit'])
                assert not Path(f'/proc/{p.pid}/task/{p.pid}/children').read_text().strip()
            print('OK',key or 'teclado',flush=True)
        finally:
            if p.poll()==None:p.terminate()
            p.wait(3)
pages={'properties':'Propiedades de','settings':'Configuración','open-with':'Abrir con','previous-versions':'Versiones anteriores','folder-options':'Opciones de carpeta','map-network-location':'Red y unidades','keyboard-shortcuts':'Atajos del teclado','share':'Compartir','search-settings':'Buscar e indexar','add-network-location':'Red y unidades','context-menu':'Acciones','choose-details':'Elegir columnas','about':'OpenXplorer Zero','manage-service-actions':'Acciones de servicio','compress-to':'Comprimir en ZIP','extract-all':'Extraer archivo','permissions':'Permisos y propietario','checksums':'Sumas de verificación'}
for key,title in pages.items():
    with opened(key,archive if key=='extract-all' else file,key in ('settings','properties')) as (page,check):
        page(title)
        if key not in ('settings','properties'):
            send([107]);send([102]);send([1])
with opened(None) as (page,check):
    send([56,28]);page('Propiedades de');send([1])
    send([42,68]);page('Acciones');send([1])
    send([29,51]);page('Configuración');send([1])
    send([59]);page('Atajos del teclado')
with opened('new-link') as (page,check):
    send([28]);link=cwd/('Enlace a '+file.name)
    check(lambda:link.is_symlink() and link.resolve()==file)
with opened('permissions') as (page,check):
    page('Permisos');send([28]);send([7]);send([11]);send([11]);send([28])
    check(lambda:stat.S_IMODE(file.stat().st_mode)==0o600)
with opened('compress-to') as (page,check):
    page('Comprimir');send([107]);send([28]);send([28]);send([28])
    out=cwd/'alpha.txt.zip'
    check(lambda:out.is_file() and 'comprimidos' in log.read_text())
    with ZipFile(out) as z:assert z.read('alpha.txt')==b'test'
with opened('extract-all',archive) as (page,check):
    page('Extraer');send([28]);send([28])
    check(lambda:any(p.read_text()=='test' for p in (cwd/'beta').rglob('alpha.txt')))
with opened('share') as (page,check):
    page('Compartir');send([28])
    assert sp.check_output(['wl-paste','-n'],text=True,timeout=4)==str(file)
with opened('preview-pane') as (page,check):
    import json
    check(lambda:(Path.home()/'openxplorer-zero/view.json').exists())
    assert json.loads((Path.home()/'openxplorer-zero/view.json').read_text())['details']
collection=Path.home()/'copias'
old=collection/'2026-11-12'/file.name
old.parent.mkdir(parents=True)
old.write_text('versión de noviembre')
with opened('sources') as (page,check):
    page('Fuentes de versiones')
    send([28])
    sp.run(['wl-copy','-t','text/plain;charset=utf-8'],input=str(collection),text=True,check=True)
    time.sleep(.15);send([29,47]);send([28])
    check(lambda:(Path.home()/'winspace/snapshot-sources.json').exists())
with opened('previous-versions') as (page,check):
    check(lambda:'panel=Versiones anteriores items=3' in log.read_text())
    send([108]);send([28]);send([28])
    check(lambda:any(f.is_file() and not f.is_symlink() and f.read_bytes()==old.read_bytes() for f in cwd.glob('alpha*.txt')))
    assert file.read_bytes()==b'test' and old.read_text()=='versión de noviembre'
    print('OK restaurar una copia sin sustituir la versión actual',flush=True)
call(session,name+'.Session','Stop')
