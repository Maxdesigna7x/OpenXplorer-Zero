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
@contextmanager
def run(*args):
    with trace.open('w') as out,sp.Popen([exe,*args],env=dict(os.environ,OX_TRACE='1',GIO_USE_VFS='local'),stderr=out) as p:
        def expect(s):
            for _ in range(100):
                lines=[v for v in trace.read_text().splitlines() if v.startswith('panel=' if s.startswith('panel=') else 'tabs=')]
                if lines and s in lines[-1] and p.poll() is None:
                    print('OK',s,flush=True);return
                time.sleep(.05)
            raise AssertionError((s,trace.read_text()[-700:]))
        try:
            time.sleep(.3)
            yield expect
        finally:
            p.terminate();p.wait(5)
second=folder/'report.txt'
second.write_text('test')
with run('--select',file,second) as expect:
    for dest in (file,second,file):
        expect('tabs=2 panes=1 rows='+('2' if dest==file else '1')+' selected=1')
        send([29,46])
        content=sp.check_output(['wl-paste','--type','text/uri-list'],timeout=3,text=True)
        assert Gio.File.new_for_path(str(dest)).get_uri() in content,content
        send([29,15])
    print('OK selección de dos archivos en carpetas diferentes y regreso a la primera pestaña',flush=True)
with run('--split','--select',file,folder/'missing') as expect:
    expect('tabs=1 panes=2 rows=2 selected=1')
    send([29,42,25]);expect('tree=true')
    send([29,42,24]);expect('tabs=2 panes=2 rows=2 selected=1')
    send([29,17]);expect('tabs=1 panes=2')
    send([29,42,20]);expect('tabs=2 panes=2 rows=2 selected=1')
    send([29,42,31]);expect('Sesión guardada')
with run('--restore') as expect:
    expect('tabs=2 panes=2 rows=2 selected=1 tree=true')
    send([29,30]);expect('selected=2')
    send([29,23]);expect('selected=0')
    send([30]);expect('selected=1')
    send([29,42,23]);expect('2 entradas indexadas')
    send([29,42,33]);send([30]);send([38]);send([25]);send([28]);expect('Índice · alp", 1')
    send([1]);send([29,33]);send([30]);send([38]);send([25]);send([28]);expect('rows=1')
    send([29,31]);expect('Búsqueda guardada')
with run('--select',archive) as expect:
    expect('rows=2 selected=1')
    send([28]);expect('beta.zip / ", 1')
    send([28]);expect('beta.zip / nested')
    send([29,42,31]);expect("Sesión guardada")
    send([14]);expect('beta.zip / ", 1')
    send([56,106]);expect('beta.zip / nested')
    send([56,105]);expect('beta.zip / ", 1')
    send([1]);expect('locations=None')
with run('--restore') as expect:
    expect('beta.zip / nested')
    send([29,42,24]);expect("tabs=2")
    expect('beta.zip / nested')
with run('--select',file) as expect:
    expect('rows=2 selected=1')
    send([42,111]);send([1]);assert file.exists()
    send([42,111]);send([28]);expect('rows=1');assert not file.exists() and archive.is_file()
lost=cwd/'lost'/'nested'
lost.mkdir(parents=True)
with run(lost) as expect:
    expect("rows=0")
    lost.rmdir()
    lost.parent.rmdir()
    send([63])
    expect("La ubicación ya no está disponible")
    expect("rows=1")
config=Path.home()/'openxplorer-zero'
config.mkdir(exist_ok=True)
(config/'options.json').write_text('{"watch_index":true}')
with run(cwd) as expect:
    expect("rows=1")
    time.sleep(1.7)
    fresh=cwd/'live.txt'
    fresh.write_text('contenido original')
    time.sleep(3.3)
    send([29,42,33]);send([38]);send([23]);send([47]);send([18]);send([28])
    expect('Índice · live", 1')
with run('--panel','search-settings',cwd) as expect:
    expect('panel=Buscar e indexar items=7')
    send([107]);send([28]);expect('panel=¿Quitar la carpeta del índice?')
    send([108]);send([28]);expect('panel=Buscar e indexar items=5')
    assert fresh.read_text()=='contenido original'
    print('OK retirar del índice sin modificar la carpeta',flush=True)
    send([107]);send([28]);send([28]);expect('2 entradas indexadas')
src, dst = Path.home()/'source', Path.home()/'destination'
src.mkdir()
dst.mkdir()
for f in ('a','b','c','d'):
    (src/f).write_text('incoming')
    if f!='d': (dst/f).write_text('old')
with run('--select', src/'a', dst/'a') as expect:
    expect('tabs=2 panes=1 rows=4 selected=1')
    send([29,30])
    expect('rows=4 selected=4')
    send([29,46])
    send([29,15])
    expect('rows=3 selected=1')
    def review():
        send([29,47])
        expect('panel=Ya existen elementos')
        for _ in range(3): send([108])
        send([28])
        expect('panel=Comparar archivos · 1 de 3')
    review()
    send([28])
    expect('panel=Comparar archivos · 2 de 3')
    send([1])
    assert len(list(dst.iterdir()))==3
    review()
    send([28])
    send([108]);send([28])
    send([108]);send([108]);send([28])
    expect('panel=Confirmar transferencia')
    assert all(f.read_text()=='old' for f in dst.iterdir()) and not (dst/'d').exists()
    send([108]);send([28])
    wait(lambda:len(list(dst.iterdir()))==5)
    assert {f.name:f.read_text() for f in dst.iterdir()}==dict(a='old',b='old',c='incoming',d='incoming',**{'b (2)':'incoming'})
    print('OK decisiones individuales, cancelación sin escrituras y confirmación de reemplazo',flush=True)
call(session,name+'.Session','Stop')
