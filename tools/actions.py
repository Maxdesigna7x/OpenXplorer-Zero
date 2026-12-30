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
src=cwd/'a.txt'
src.write_text("prueba ñ")
trace=Path.home()/'events'
with trace.open('w') as log,sp.Popen([exe,cwd],env=dict(os.environ,WAYLAND_DEBUG="client"),stderr=log) as p:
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
        def expect(f,label):
            for _ in range(60):
                assert p.poll() is None,trace.read_text()[-800:]
                if f():print('OK',label,flush=True);time.sleep(.15);return
                time.sleep(.05)
            print([s for s in trace.read_text().splitlines() if 'STATE' in s][-18:],flush=True);raise AssertionError((label,list(cwd.rglob('*')),trace.read_text()[-400:]))
        click(315,188)
        send([60]);send([29,30]);send([48]);send([28])
        dest=cwd/'b'
        expect(lambda:dest.exists() and not src.exists(),'F2 · cambiar nombre')
        send([29,44]);send([28])
        expect(src.exists,'Ctrl Z · deshacer')
        send([29,21]);send([28])
        expect(dest.exists,'Ctrl Y · rehacer')
        send([29,42,49]);send([32]);send([28])
        sub=cwd/'d'
        expect(sub.is_dir,'Ctrl Mayús N · crear carpeta')
        click(301,222);send([29,46])
        clip=sp.check_output(['wl-paste','-n','-t','x-special/gnome-copied-files'],timeout=2).decode()
        assert clip.startswith('copy\nfile:///') and clip.endswith('/b'),clip
        send([102]);send([28]);time.sleep(.2);send([29,47])
        expect(lambda:(sub/'b').exists() and (sub/'b').read_text()=='prueba ñ','copiar y pegar UTF-8 en otra carpeta')
        (sub/'b').write_text('anterior')
        send([29,47]);time.sleep(.25);send([1])
        assert (sub/'b').read_text()=='anterior' and len(list(sub.iterdir()))==1
        send([29,47]);time.sleep(.25);send([108]);send([28]);time.sleep(.25)
        assert (sub/'b').read_text()=='anterior' and len(list(sub.iterdir()))==1
        send([29,47]);time.sleep(.25);send([108]);send([108]);send([28]);send([28])
        assert (sub/'b').read_text()=='anterior'
        send([29,47]);time.sleep(.25);send([108]);send([108]);send([28]);send([108]);send([28])
        expect(lambda:(sub/'b').read_text()=='prueba ñ','cancelar, omitir y reemplazar solo con confirmación')
        send([29,47])
        time.sleep(.25);send([28])
        expect(lambda:len(list(sub.iterdir()))==2 and (sub/'b').read_text()=='prueba ñ','conflicto sin sobrescribir')
        send([56,105]);time.sleep(.3);send([107]);send([29,45]);send([102]);send([28]);time.sleep(.2);send([29,47])
        time.sleep(.25);send([28])
        expect(lambda:not dest.exists() and len(list(sub.iterdir()))==3,'cortar y pegar con conflicto')
        send([102]);send([29,42,44]);send([28])
        expect(lambda:(sub/'b.zip').exists(),'Crear ZIP')
        send([107]);send([29,42,18]);send([45]);send([28])
        expect(lambda:(sub/'x'/'b').exists() and (sub/'x'/'b').read_text()=='prueba ñ','Extraer ZIP y comprobar datos')
        send([102]);send([111]);send([1]);assert (sub/'x').exists()
        send([111]);send([28])
        expect(lambda:not (sub/'x').exists() and any((Path.home()/'Trash/files').glob('x*')),'Cancelar y confirmar papelera')
        send([29,38])
        sp.run(['wl-copy','--type','text/plain;charset=utf-8'],text=True,input="trash:///",check=True,timeout=3)
        time.sleep(.25);send([29,47]);send([28]);time.sleep(1);send([28]);send([28])
        expect(lambda:(sub/'x'/'b').exists(),'Papelera · restaurar elemento por GVfs')
        send([29,20]);send([61]);send([15]);send([29,33]);send([48]);send([28]);send([1]);send([61]);send([29,17])
        click(1045,605);click(1027,605);click(1013,113)
        for _ in range(2):send([87]);time.sleep(.25)
        send([29,17]);assert p.wait(4)==0
        print("OK pestañas, paneles, búsqueda, vistas, maximizar y cerrar sin caída")
    finally:
        if p.poll() is None:p.kill();p.wait()
        call(session,name+'.Session','Stop')
