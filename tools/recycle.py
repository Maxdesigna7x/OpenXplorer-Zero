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
def pointer(method,signature,values):
    call(session,name+'.Session',method,GLib.Variant(signature,values))
    time.sleep(.09)
def move(dx,dy):pointer("NotifyPointerMotionRelative","(dd)",(float(dx),float(dy)))
move(-3000,-3000)
move(640,400)
f=cwd/'uno.txt';g=cwd/'dos.txt'
f.write_text('primero');g.write_text('segundo')
assert Path(os.environ['XDG_DATA_HOME'])==Path.home()
def trash():
    sp.run(['gio','trash',f,g],check=True,timeout=4)
    assert not f.exists() and not g.exists()
trash()
trace=Path.home()/'events'
with trace.open('w') as log,sp.Popen([exe,'trash:///'],env=dict(os.environ,OX_TRACE='1'),stderr=log) as p:
    try:
        def expect(term):
            for _ in range(60):
                lines=[x for x in trace.read_text().splitlines() if x.startswith(('tabs=','panel='))]
                if lines and term in ' '.join(lines[-2:] if term.startswith('panel=') else lines[-1:]) and p.poll()==None:return
                time.sleep(.04)
            raise AssertionError((p.poll(),term,lines[-5:]))
        expect('locations=Some(("trash:///", 2,')
        send([56,105]);expect('locations=None')
        send([56,106]);expect('locations=Some(("trash:///", 2,')
        print('OK historial de Papelera con Atrás y Adelante',flush=True)
        send([29,20]);expect('tabs=2');send([29,15]);expect('locations=Some(("trash:///", 2,')
        send([29,33]);send([22]);send([49]);send([24]);send([28])
        expect('locations=Some(("trash:///", 1,')
        send([1]);expect('locations=Some(("trash:///", 2,')
        print('OK filtrar y recuperar la vista de la papelera',flush=True)
        send([111]);expect('panel=¿Eliminar definitivamente?')
        send([28]);expect('locations=Some(("trash:///", 2,')
        print('OK cambiar de pestaña y cancelar borrado en la papelera',flush=True)
        send([111]);send([108]);send([28]);expect('locations=Some(("trash:///", 1,')
        send([28]);send([28]);expect('locations=Some(("trash:///", 0,')
        assert f.exists()!=g.exists()
        assert (f if f.exists() else g).read_text() in ['primero','segundo']
        print('OK borrar un archivo de prueba y restaurar el otro en el panel',flush=True)
    finally:
        p.terminate();p.wait(4)
call(session,name+'.Session','Stop')
