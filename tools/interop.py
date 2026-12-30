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
dst=Path.home()/'destino';dst.mkdir()
trace=Path.home()/'events'
import json
cfg=Path.home()/'openxplorer-zero'
cfg.mkdir()
(cfg/'session.json').write_text(json.dumps({'tabs':[{'paths':[str(cwd)]}],'size':[640,400]}))
with trace.open("w") as log,sp.Popen([exe,dst],stderr=log,env=dict(os.environ,WAYLAND_DEBUG='client')) as receiver:
    time.sleep(.5)
    p=sp.Popen([exe,'--restore'],env=dict(os.environ,WAYLAND_DEBUG="client"),stderr=log)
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
                assert receiver.poll() is None,trace.read_text()[-800:]
                if f():print('OK',label,flush=True);time.sleep(.15);return
                time.sleep(.05)
            print([s for s in trace.read_text().splitlines() if 'STATE' in s][-18:],flush=True);raise AssertionError((label,list(cwd.rglob('*')),trace.read_text()[-400:]))
        def drag():
            goto(310,188)
            pointer('NotifyPointerButton','(ib)',(272,True))
            pointer('NotifyKeyboardKeycode','(ub)',(56,True))
            move(30,2)
            pointer('NotifyKeyboardKeycode','(ub)',(56,False))
            move(420,100)
            move(12,4)
            pointer('NotifyPointerButton','(ib)',(272,False))
            time.sleep(.3)
            assert receiver.poll() is None,trace.read_text()[-800:]
            assert '.finish(' in trace.read_text(),[v for v in trace.read_text().splitlines() if 'wl_data_' in v][-18:]
        drag()
        p.terminate();p.wait(4)
        time.sleep(.45)
        send([28])
        expect(lambda:(dst/src.name).exists() and (dst/src.name).read_text()==src.read_text(),'DnD Wayland · copiar entre procesos')
    finally:
        if p.poll() is None:p.kill();p.wait()
        if receiver.poll() is None:receiver.terminate();receiver.wait(3)
        call(session,name+'.Session','Stop')
