"""Requires ../zero-desktop, which holds Blood's exclusive benchmark lock."""
import os,sys,time,subprocess as sp,csv,hashlib,statistics as stats,re,json
from pathlib import Path
os.chdir(Path(__file__).resolve().parents[1])
home=Path.home()
assert home==Path(os.environ['XDG_RUNTIME_DIR']) and home.parent==Path('/tmp') and os.environ['WAYLAND_DISPLAY'].startswith('zero-pair-')
apps={'GTK':Path('../OpenXplorer-Zero-anterior/openxplorer-native'),'Zero':Path('target/release/openxplorer-zero'),'Prev':Path('../OpenXplorer-Zero-anterior/openxplorer-zero')}
sizes=[100,1000,10000,100000]
env=dict(os.environ,OX_NO_UPDATE_CHECK='1',GIO_USE_VFS='local',GIO_USE_VOLUME_MONITOR='unix',GTK_USE_PORTAL='0',OPENXPLORER_THEME='dark',OPENXPLORER_VIEW='details',OPENXPLORER_SIZE='1080x620',OX_TIMING='1')
def micros():return time.monotonic_ns()//1000
def sample(app,n,round_):
    cmd=apps[app]
    png=home/'shot.png'
    png.unlink(missing_ok=True)
    start=micros()
    with sp.Popen([cmd],env=dict(env,OPENXPLORER_START=str(home/str(n)),OPENXPLORER_SNAPSHOT=str(png)),stdout=sp.PIPE,stderr=sp.STDOUT) as p:
        log=[]; samples=[]
        import selectors
        sel=selectors.DefaultSelector()
        sel.register(p.stdout,selectors.EVENT_READ)
        try:
            while p.poll() is None:
                if micros()-start>25000000:raise RuntimeError('timeout')
                if sel.select(.012):
                    log.append(os.read(p.stdout.fileno(),32768))
                if app in ('Zero','Prev') and b'first listing at' in b''.join(log) and 'end' not in locals():
                    end=micros()+95000
                if app in ('Zero','Prev') and 'end' in locals() and micros()>end:break
                try:
                    mem=Path(f'/proc/{p.pid}/smaps_rollup').read_text()
                    pss=int(re.search(r'^Pss:\s+(\d+)',mem,re.M)[1])
                    rss=int(re.search(r'^Rss:\s+(\d+)',mem,re.M)[1])
                    cpu=int(Path(f'/proc/{p.pid}/schedstat').read_text().split()[0])
                    samples.append((micros(),pss,rss,cpu))
                except (OSError,TypeError):pass
        finally:
            sel.close()
            if p.poll() is None:p.terminate()
            log.append(p.communicate(timeout=5)[0])
    text=b''.join(log).decode(errors='replace')
    if app=='GTK':assert p.returncode==0 and png.exists() and 'listing did not finish' not in text,text[-700:]
    else:assert f'Zero rows {n}\n' in text and p.returncode==-15,text[-500:]
    frame,ready=[int(re.search('first '+s+r' at (\d+) us',text)[1]) for s in ('frame','listing')]
    near=min(samples,key=lambda s:abs(s[0]-ready-45000))
    assert abs(near[0]-ready-45000)<30000,(near,ready)
    row=[n,app,round_,(frame-start)/1000,(ready-start)/1000,near[1]/1024,near[2]/1024,(near[0]-ready)/1000]
    print(row,flush=True)
    return row
out=Path('results')
meta={k:dict(bytes=v.stat().st_size,sha256=hashlib.sha256(v.read_bytes()).hexdigest()) for k,v in apps.items()}
meta['system']=os.uname().release
meta['gtk_ref']='92e897a802900fae1c4b4f9734b3e188c2c2fafb'
(out/'environment.json').write_text(json.dumps(meta,indent=2))
fields=['entries','app','round','frame_ms','listing_ms','pss_mib','rss_mib','delay_ms']
rows=[]
with (out/'samples.csv').open('w') as fp:
    writer=csv.writer(fp);writer.writerow(fields)
    for n in sizes:
        root=home/str(n);root.mkdir()
        for i in range(n):(root/f'Project {i:06}.txt').touch()
        for i in range(7):
            order=list(apps)
            offset=((i-1)//2)%3 if i else 0
            order=order[offset:]+order[:offset]
            for app in (order if i%2 else order[::-1]):
                row=sample(app,n,i)
                if i:rows.append(row);writer.writerow(row);fp.flush()
        with (out/'summary.csv').open('w') as f:
            s=csv.writer(f);s.writerow(fields[:2]+fields[3:])
            for count in sizes:
                for a in apps:
                    group=[r for r in rows if r[:2]==[count,a]]
                    if group:s.writerow([count,a]+[round(stats.median(r[j] for r in group),3) for j in range(3,len(fields))])
