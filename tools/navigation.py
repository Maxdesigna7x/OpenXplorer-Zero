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
(Path.home()/'Documents').mkdir(exist_ok=True)
(Path.home()/'Documents'/'demo').touch()
(Path.home()/'Documents'/'demo2').touch()
exe=Path(__file__).parent.resolve().parent/'target/release/openxplorer-zero'
def wait(cond):
    for _ in range(80):
        if cond():return
        time.sleep(.04)
def pointer(method,signature,values):
    call(session,name+'.Session',method,GLib.Variant(signature,values))
    time.sleep(.09)
def move(dx,dy):pointer("NotifyPointerMotionRelative","(dd)",(float(dx),float(dy)))
move(-3000,-3000)
move(640,400)
src=cwd/'a.txt'
src.write_text("prueba ñ")
trace=Path.home()/'events'
with trace.open('w') as log,sp.Popen([exe,'--select',src],env=dict(os.environ,GIO_USE_VFS="local",GVFS_REMOTE_VOLUME_MONITOR_IGNORE="1",WAYLAND_DEBUG="client",OX_TRACE="1"),stderr=log) as p:
    try:
        time.sleep(.5)
        def position():
            lines=[s for s in trace.read_text().splitlines() if 'wl_pointer@' in s and ('.enter,' in s or '.motion,' in s)]
            assert lines,trace.read_text()[-1000:]
            return [float(x) for x in lines[-1].split('(')[-1].rstrip(')').split(',')[-2:]]
        def goto(x,y):
            for _ in range(4):
                a,b=position()
                if abs(a-x)<2 and abs(b-y)<2:return
                move(x-a,y-b)
            assert False,position()
        move(4,2)
        def click(x,y):
            goto(x,y)
            for state in (True,False):pointer('NotifyPointerButton','(ib)',(272,state))
        def expect(*terms):
            for _ in range(50):
                lines=[s for s in trace.read_text().splitlines() if s.startswith(('tabs=','tab=','panel='))]
                if p.poll() is not None:break
                if lines and all(x in ' '.join(lines[-2:] if x.startswith(('tab=','panel=')) else lines[-1:]) for x in terms):return
                time.sleep(.03)
            raise AssertionError((terms,lines[-8:],p.poll()))
        expect('rows=1 selected=1')
        click(953,112)
        expect('tabs=2','tab=Configuración category=0')
        send([29,51]);expect('tabs=2','tab=Configuración')
        for i in range(1,8):
            send([108]);expect('tab=Configuración category='+str(i))
        print('OK engranaje, Ctrl+, y ocho categorías en una pestaña única',flush=True)
        click(92,218);expect('tab=Configuración category=1')
        click(400,210);assert (Path.home()/'openxplorer-zero/light').exists()
        send([29,33]);send([20]);send([18]);send([50]);send([30])
        expect('tab=Configuración category=1 rows=1')
        send([28]);send([28])
        assert not (Path.home()/'openxplorer-zero/light').exists()
        send([1]);click(72,592);expect('tabs=1','rows=1 selected=1')
        print('OK tema, búsqueda y regreso conservando selección',flush=True)
        click(615,111);send([102]);send([28]);expect('panel=Opciones de carpeta')
        opts=Path.home()/'openxplorer-zero/options.json'
        send([28]);send([1]);assert not opts.exists()
        click(615,111);send([28]);send([29,15]);expect('panel=Opciones de carpeta items=11')
        send([29,15]);expect('panel=Opciones de carpeta items=4')
        opts.write_text('{"level":2}')
        send([28]);send([29,28])
        import json
        saved=json.loads(opts.read_text())
        assert saved['search_contents'] and saved['level']==2
        print('OK Aplicar conserva los ajustes que otra ventana guardó durante la edición',flush=True)
        send([29,33]);send([25]);send([19]);send([22]);send([18]);send([48]);send([30]);send([28])
        expect('rows=1 selected=0')
        send([1]);expect('rows=1 selected=1')
        print('OK Opciones de carpeta, General, Vista, Buscar, descartar, aceptar y buscar contenido',flush=True)
        click(93,471);expect('tabs=1','locations=None','pc=true')
        click(320,161);send([29,30]);expect('selected=2')
        send([102]);send([28]);expect('pc=false','rows=2')
        send([56,105]);expect('pc=true')
        click(320,161)
        print('OK Acceso rápido, selección de elementos visibles y apertura de Documentos',flush=True)
        click(320,199);send([29,30]);expect('selected=0')
        click(320,199);send([102]);expect('selected=1')
        send([56,28]);expect('panel=Propiedades de Disco local');send([1])
        print('OK capacidad y propiedades de la unidad',flush=True)
        send([28]);expect('pc=false')
        send([56,105]);expect('pc=true')
        send([56,106]);expect('pc=false')
        send([56,105]);send([56,105]);expect('pc=false','rows=1 selected=1')
        print('OK Este equipo integrado, grupos, unidad, atrás y adelante',flush=True)
        network=opts.with_name("network.json")
        network.write_text('["smb://example.invalid/demo","sftp://server.invalid/"]')
        click(93,535);expect('locations=Some(("network:///", 2,')
        click(700,112);expect("panel=Red y unidades");send([1])
        send([56,105]);expect("locations=None","rows=1 selected=1")
        send([56,106]);expect('locations=Some(("network:///", 2,')
        send([56,105]);network.unlink()
        print("OK Red, ubicaciones guardadas, menú, Atrás y Adelante sin conexión",flush=True)
        click(93,471);click(321,250);click(321,250);expect('pc=false')
        send([56,105]);expect('pc=true')
        goto(321,250)
        for state in (True,False):pointer('NotifyPointerButton','(ib)',(274,state))
        expect('tabs=2','pc=true')
        send([29,15]);expect('tabs=2','pc=false')
        send([29,17]);expect('tabs=1','pc=true')
        send([61]);expect('panes=2','pc=true')
        send([102]);send([28]);expect('pc=false')
        send([15]);expect('pc=true')
        print('OK doble clic, clic central en segundo plano y división de paneles',flush=True)
        opts.with_name("favorites.json").write_text(json.dumps([str(src)]))
        send([29,51]);expect('tab=Configuración category=0')
        click(952,216);assert json.loads(opts.read_text())['home_quick']
        click(72,592)
        send([29,20]);expect('locations=Some(("ox-home:///", 1,')
        send([106]);expect('locations=Some(("ox-home:///favorites", 2,')
        send([57]);expect('locations=Some(("ox-home:///favorites", 1,')
        send([56,28]);expect('panel=Propiedades de a.txt');send([1])
        send([63]);expect('locations=Some(("ox-home:///favorites", 1,')
        send([29,17]);expect('pc=true')
        send([56,102]);expect('locations=Some(("ox-home:///", 0,')
        send([56,105]);expect('locations=None','pc=true')
        print("OK Inicio opcional, plegado, Favoritos, propiedades, F5 y Alt+Inicio",flush=True)
    finally:
        p.terminate();p.wait(4)
call(session,name+'.Session','Stop')
