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
import csv,re,signal
file=cwd/'example.txt'
file.write_text('contenido local')
log=Path.home()/'trace'
def pss(pid):
    return int(re.search(r'^Pss:\s+(\d+)',Path(f'/proc/{pid}/smaps_rollup').read_text(),re.M)[1])/1024
root=exe.parents[2];old=root.parent/'OpenXplorer-Zero-anterior'
env=dict(os.environ,GIO_USE_VFS='local',GTK_USE_PORTAL='0',OX_NO_UPDATE_CHECK='1',OX_TRACE='1')
def run(previous):
    with log.open('w') as out,sp.Popen([old/'openxplorer-zero' if previous else exe,'--select',file],env=env,stderr=out) as p:
        extra=None
        try:
            time.sleep(.45)
            before=pss(p.pid)
            if previous:
                # The old executable's compiled-in path no longer exists. Reproduce its
                # exact child invocation without putting GTK back into the project.
                extra=sp.Popen([old/'compatibility/native/target/release/openxplorer-native','--select','--',file],env=dict(env,OX_ZERO_DIALOG='properties'),stderr=out)
                ready='Zero dialog properties'
            else:
                send([56,28])
                ready='panel=Propiedades de'
            wait(lambda:ready in log.read_text())
            assert ready in log.read_text(),log.read_text()[-500:]
            time.sleep(.65)
            if not previous:
                assert not Path(f'/proc/{p.pid}/task/{p.pid}/children').read_text().strip()
                assert 'libgtk' not in Path(f'/proc/{p.pid}/maps').read_text()
            total=pss(p.pid)+(pss(extra.pid) if extra else 0)
            print('Prev' if previous else 'Zero',before,total,flush=True)
            return before,total
        finally:
            if extra:extra.terminate();extra.wait(5)
            p.terminate();p.wait(3)
with (root/'results/combined.csv').open('w') as f:
    writer=csv.writer(f);writer.writerow(['round','previous_before','previous_total','native_before','native_total'])
    for i in range(3):
        v={flag:run(flag) for flag in ([True,False] if i%2==0 else [False,True])}
        writer.writerow([i,*v[True],*v[False]]);f.flush()
call(session,name+'.Session','Stop')
