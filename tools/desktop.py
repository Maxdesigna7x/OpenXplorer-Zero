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
from concurrent.futures import ThreadPoolExecutor
def invoke(dest,obj,iface,meth,params):
    return bus.call_sync(dest,obj,iface,meth,params,None,Gio.DBusCallFlags.NONE,5000,None).unpack()
dbus='org.freedesktop.DBus'
portal='org.freedesktop.portal.Desktop'
assert invoke(dbus,'/org/freedesktop/DBus',dbus,'RequestName',GLib.Variant('(su)',(portal,4)))==(1,)
target=cwd/'archivo de prueba.txt'
target.write_text("test")
other=cwd/'docs';other.mkdir()
x=other/'other.txt';x.write_text("other")
trace=Path.home()/'desktop.log'
with trace.open('w') as log,sp.Popen([exe,'--file-manager','--chooser',cwd],stderr=log,env=dict(os.environ,OX_TRACE='1',GIO_USE_VFS='local')) as p, ThreadPoolExecutor(1) as pool:
    try:
        def expect(s):
            for _ in range(80):
                lines=trace.read_text().splitlines()
                if lines and s in lines[-1] and p.poll()==None:return
                time.sleep(.03)
            raise AssertionError((s,p.poll(),trace.read_text()[-600:]))
        time.sleep(.35)
        expect('rows=2')
        def fm(method,args):
            invoke('org.freedesktop.FileManager1','/org/freedesktop/FileManager1','org.freedesktop.FileManager1',method,GLib.Variant('(ass)',([f.as_uri() for f in args],'')))
            time.sleep(.15)
        fm('ShowItems',[target,x]);expect('tabs=2 panes=1 rows=2 selected=1')
        send([29,15]);expect('rows=1 selected=1')
        send([29,15]);expect('rows=2 selected=1')
        print('OK ShowItems · dos carpetas y restauración de selección',flush=True)
        fm('ShowFolders',[other]);expect('rows=1 selected=0')
        fm('ShowItemProperties',[target])
        assert 'panel=Propiedades de archivo' in trace.read_text(),trace.read_text()[-600:]
        send([1]);print('OK ShowFolders y ShowItemProperties',flush=True)
        def ask(i,method,options):
            req=GLib.Variant('(osssa{sv})',(f'/org/freedesktop/portal/desktop/request/1_50/t{i}','org.example.Test','','Prueba',options))
            future=pool.submit(invoke,'io.winspace.OpenXplorerZero','/org/freedesktop/portal/desktop','org.freedesktop.impl.portal.FileChooser',method,req)
            time.sleep(.3)
            if future.done():raise AssertionError(future.result())
            expect('tabs=3')
            return future
        reply=ask(1,'OpenFile',{})
        send([107]);send([29,28])
        result=reply.result(5);assert result[0]==0 and result[1]['uris']==[target.as_uri()],result
        print('OK selector Abrir',flush=True)
        reply=ask(2,'SaveFile',{'current_name':GLib.Variant('s','nuevo.txt')})
        send([29,28]);send([28])
        result=reply.result(5);assert result[0]==0 and result[1]['uris']==[(cwd/'nuevo.txt').as_uri()] and not (cwd/'nuevo.txt').exists(),result
        print('OK selector Guardar sin escribir',flush=True)
        opts=GLib.Variant('a(ssa(ss)s)',[('flag','Prueba',[],'false'),('format','Formato',[('a','A'),('b','B')],'a')])
        reply=ask(4,'OpenFile',{'choices':opts})
        for key in [68,28,108,108,28,1,107]:send([key])
        send([29,28])
        result=reply.result(5)
        assert result[0]==0 and dict(result[1]['choices'])=={'flag':'true','format':'b'},result
        print('OK opciones de casilla y lista del portal',flush=True)
        reply=ask(5,'OpenFile',{'directory':GLib.Variant('b',True)})
        send([29,28])
        result=reply.result(5);assert result[0]==0 and result[1]['uris']==[cwd.as_uri()],result
        print('OK selector de carpeta',flush=True)
        reply=ask(6,'SaveFile',{'current_name':GLib.Variant('s',target.name)})
        send([29,28]);send([28])
        assert not reply.done(), 'se omitió la confirmación'
        send([28])
        result=reply.result(5);assert result[0]==0 and result[1]['uris']==[target.as_uri()] and target.read_text()=='test',result
        print('OK confirmar sobrescritura sin modificar el original',flush=True)
        reply=ask(7,'SaveFiles',{'files':GLib.Variant('aay',[b'uno.txt\x00',b'dos.txt\x00'])})
        send([29,28])
        result=reply.result(5);assert result[0]==0 and result[1]['uris']==[(cwd/x).as_uri() for x in ('uno.txt','dos.txt')],result
        print('OK destinos múltiples sin crear archivos',flush=True)
        reply=ask(3,'OpenFile',{});send([1]);assert reply.result(4)[0]==1
        print('OK cancelar el selector',flush=True)
    finally:
        p.terminate();p.wait(3)
        call(session,name+'.Session','Stop')
