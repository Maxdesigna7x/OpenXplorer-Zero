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
if "info" in sys.argv:
    print(call(session,'org.freedesktop.DBus.Introspectable','Introspect')[0])
    sys.exit()
def send(keys):
    for d,codes in [(True,keys),(False,keys[::-1])]:
        for code in codes:call(session,name+'.Session','NotifyKeyboardKeycode',GLib.Variant('(ub)',(code,d)))
    time.sleep(.09)
call(session,name+'.Session','Start')
send([42]) # Attach the first virtual keyboard before the client opens.
import csv,json,re
root=Path(__file__).resolve().parents[1]
home=Path.home()
assert home.parent==Path('/tmp')
(home/'user').mkdir();(home/'config').mkdir();folder=home/'user'/'Scroll';folder.mkdir()
for i in range(10000):(folder/f'Project {i:06}.txt').touch()
settings=home/'config'/'winspace';settings.mkdir(mode=0o700,exist_ok=True)
apps={'GTK':root/'../OpenXplorer-Zero-anterior/openxplorer-native','Zero':root/'target/release/openxplorer-zero','Prev':root/'../OpenXplorer-Zero-anterior/openxplorer-zero'}
def run(a,r):
    cfg=settings/'settings.json'
    cfg.write_text(json.dumps({'preferences':{'theme':'dark','windowSize':{'width':1080,'height':620,'maximized':False}}}))
    cfg.chmod(0o600)
    log=home/'trace'
    import tempfile
    with tempfile.TemporaryFile() as f,sp.Popen([apps[a],folder],stderr=f,stdout=f,env=dict(os.environ,OX_NO_UPDATE_CHECK='1',WAYLAND_DEBUG='client',HOME=str(home/'user'), XDG_CACHE_HOME=str(home/'cache'),XDG_DATA_HOME=str(home/'data'),XDG_CONFIG_HOME=str(home/'config'))) as p:
        try:
            time.sleep(3)
            def trace():return os.pread(f.fileno(),os.fstat(f.fileno()).st_size,0).decode(errors='replace')
            assert p.poll() is None,trace()[-800:]
            send([102])
            def mem():
                return int(re.search(r'^Pss:\s+(\d+)',Path(f'/proc/{p.pid}/smaps_rollup').read_text(),re.M)[1])/1024
            import ctypes
            cid=ctypes.c_int()
            assert ctypes.CDLL(None).clock_getcpuclockid(p.pid,ctypes.byref(cid))==0
            def cpu():return time.clock_gettime(cid.value)*1000
            m=mem();idle=cpu();time.sleep(.5);idle=cpu()-idle
            before=len(trace());c=cpu()
            for i in range(30):
                for down in [True,False]:call(session,name+'.Session','NotifyKeyboardKeycode',GLib.Variant('(ub)',(109,down)))
                time.sleep(.045)
            time.sleep(.18)
            cost=cpu()-c;data=trace();tail=data[before:]
            frames=len(re.findall(r'wl_surface[@#]\d+\.attach\(wl_buffer',tail))
            size=re.findall(r'create_buffer\(.*?, 0, (\d+), (\d+),',data)
            print(a,r,size[-2:],frames,round(m,2),round(cost,2),flush=True)
            (root/"results"/(a+".debug")).write_text(data[-150000:]);assert frames>=24,tail[-600:]
            return [a,r,m,idle,cost,frames,str(size[-1:])]
        finally:
            if p.poll() is None:p.terminate()
            p.wait(4)
with (root/'results/scroll.csv').open('w') as f:
    writer=csv.writer(f)
    writer.writerow(['app','round','pss_mib','idle_cpu_ms_500ms','page_down_cpu_ms','buffers','dimensions'])
    for i in range(int(os.environ.get('ROUNDS','2'))):
        for app in list(apps)[::1 if i%2==0 else -1]:
            writer.writerow(run(app,i));f.flush()
call(session,name+'.Session','Stop')
