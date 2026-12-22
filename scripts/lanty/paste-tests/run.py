"""Live paste tests: real windows, real Lanty, a stubbed transcript."""
import ctypes, ctypes.wintypes as w, threading, subprocess, sys, time, os, json, pathlib, tempfile, shutil
u=ctypes.windll.user32; k=ctypes.windll.kernel32
HERE=pathlib.Path(__file__).parent; EXE=sys.argv[1]; ONLY=sys.argv[2:] 
LOG=pathlib.Path(EXE).parent/'Data'/'logs'/'lanty.log'
EDGE=next(p for p in [r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',r'C:\Program Files\Microsoft\Edge\Application\msedge.exe'] if os.path.exists(p))
TEXT=os.environ.get('LANTY_TEST_TRANSCRIPT','I am using Lanti today')
def title(h):
    b=ctypes.create_unicode_buffer(1024); u.GetWindowTextW(h,b,1024); return b.value
def windows(pred):
    out=[]
    @ctypes.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
    def cb(h,_):
        if u.IsWindowVisible(h) and pred(title(h)): out.append(h)
        return True
    u.EnumWindows(cb,0); return out
def wait(f,t=8):
    e=time.time()+t
    while time.time()<e:
        r=f()
        if r: return r
        time.sleep(.05)
def key(vk,up=False): u.keybd_event(vk,0,2 if up else 0,0)
def front(h):
    for _ in range(20):
        if u.GetForegroundWindow()==h: return True
        fg=u.GetWindowThreadProcessId(u.GetForegroundWindow(),None); me=k.GetCurrentThreadId()
        u.AttachThreadInput(me,fg,True); u.ShowWindow(h,9) if u.IsIconic(h) else 0; u.BringWindowToTop(h); u.SetForegroundWindow(h); u.AttachThreadInput(me,fg,False)
        time.sleep(.1)
    return False
def clip_set(s):
    u.OpenClipboard(0); u.EmptyClipboard(); b=(s+'\0').encode('utf-16le')
    k.GlobalAlloc.restype=ctypes.c_void_p; k.GlobalLock.restype=ctypes.c_void_p; k.GlobalLock.argtypes=[ctypes.c_void_p]; k.GlobalUnlock.argtypes=[ctypes.c_void_p]
    h=k.GlobalAlloc(2,len(b)); p=k.GlobalLock(h); ctypes.memmove(p,b,len(b)); k.GlobalUnlock(h); u.SetClipboardData.argtypes=[w.UINT,ctypes.c_void_p]; u.SetClipboardData(13,h); u.CloseClipboard()
def clip_get():
    for _ in range(20):
        if u.OpenClipboard(0): break
        time.sleep(.05)
    u.GetClipboardData.restype=ctypes.c_void_p; k.GlobalLock.restype=ctypes.c_void_p; k.GlobalLock.argtypes=[ctypes.c_void_p]; k.GlobalUnlock.argtypes=[ctypes.c_void_p]
    h=u.GetClipboardData(13); s=None
    if h: p=k.GlobalLock(h); s=ctypes.wstring_at(p); k.GlobalUnlock(h)
    u.CloseClipboard(); return s
def toggle(): subprocess.run([EXE,'--toggle-transcription'],creationflags=0x08000000)
def logpos(): return LOG.stat().st_size if LOG.exists() else 0
def logsince(p):
    if not LOG.exists(): return ''
    with open(LOG,'rb') as f:
        if LOG.stat().st_size<p: p=0
        f.seek(p); return f.read().decode('utf8','replace')
profile=tempfile.mkdtemp(prefix='lanty-e2e-')
procs=[]
def page(start,then):
    global PAGES; PAGES=globals().get('PAGES',0)+1; tag=str(PAGES)
    url=(HERE/'page.html').as_uri()+f'?start={start}&then={then}&id={tag}'
    procs.append(subprocess.Popen([EDGE,'--user-data-dir='+profile,'--no-first-run','--no-default-browser-check','--window-size=700,700','--app='+url]))
    h=wait(lambda: windows(lambda t:t.startswith(f'E2E|id={tag}|')),20)[0]; front(h)
    # A new Edge profile shows a welcome popup that holds the keyboard focus.
    if not wait(lambda: field(h,'has')=='true',6): raise RuntimeError('the page never got the focus')
    time.sleep(.4); return h
def close(h): u.PostMessageW(h,0x10,0,0); wait(lambda: not u.IsWindow(h),4)
FORM=r'''Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='%s'; $f.Width=400;$f.Height=200; $f.StartPosition='CenterScreen'; if('%s' -eq 'text'){$t=New-Object Windows.Forms.TextBox;$t.Width=300;$f.Controls.Add($t);$t.Add_TextChanged({$f.Text='%s='+$t.Text})}else{$b=New-Object Windows.Forms.Button;$b.Text='ok';$f.Controls.Add($b)}; [void]$f.ShowDialog()'''
def form(name,kind):
    procs.append(subprocess.Popen(['powershell','-NoProfile','-STA','-Command',FORM%(name,kind,name)],creationflags=0x08000000))
    h=wait(lambda: windows(lambda t:t.startswith(name)),20)[0]; front(h); time.sleep(.4); return h
def who(h):
    b=ctypes.create_unicode_buffer(256); u.GetClassNameW(h,b,256); pid=w.DWORD(); u.GetWindowThreadProcessId(h,ctypes.byref(pid))
    ph=k.OpenProcess(0x1000,False,pid.value); n=ctypes.create_unicode_buffer(1024); z=w.DWORD(1024); k.QueryFullProcessImageNameW(ph,0,n,ctypes.byref(z)); k.CloseHandle(ph)
    return os.path.basename(n.value)+':'+b.value
STEALS=[]
def watch(stop,mine):
    last=mine
    while not stop.is_set():
        h=u.GetForegroundWindow()
        if h and h!=last: STEALS.append(who(h)); last=h
        time.sleep(.01)
def finished(p,extra=''):
    return wait(lambda: ('settling' in logsince(p)) and logsince(p),12) or logsince(p)
def dictate(during=lambda:None,before_stop=lambda:None):
    u.SetCursorPos(5,5); clip_set('OLD CLIPBOARD'); p=logpos(); STEALS.clear(); stop=threading.Event(); threading.Thread(target=watch,args=(stop,u.GetForegroundWindow()),daemon=True).start(); toggle(); wait(lambda:'dictation started' in logsince(p),6); time.sleep(.5)
    during(); time.sleep(.5); before_stop(); toggle(); r=finished(p); stop.set(); return r
def f9(): key(0x78); key(0x78,True)
def field(h,n): return dict(x.split('=',1) for x in title(h).split('|')[1:])[n]
def verdict(log): return [l.split('-> ')[-1].split(' in ')[0] for l in log.splitlines() if 'Situation' in l]
def browser(start,then,expect):
    h=page(start,then)
    try:
        log=dictate(f9); time.sleep(.3); f=title(h)
        return field(h,expect)==TEXT,(f,verdict(log),'clip='+str(clip_get()))
    finally: close(h)
def t_unchanged(): return browser('a','a','a')
def t_lost_to_button(): return browser('a','btn','a')
def t_lost_to_page(): return browser('a','body','a')
def t_rich_editor(): return browser('c','btn','c')
def t_user_moved(): return browser('a','b','b')
def t_no_text_box():
    h=page('btn','btn')
    try:
        log=dictate(); time.sleep(.3); c=clip_get()
        return c==TEXT and 'NoTextBox' in str(verdict(log)),(verdict(log),'clip='+str(c))
    finally: close(h)
def t_other_window(minimize=False):
    a=form('E2EA','text'); b=form('E2EB','button')
    try:
        front(a); time.sleep(.3)
        def away():
            front(b)
            if minimize: u.ShowWindow(a,6); front(b)
        log=dictate(away); time.sleep(.3)
        return title(a)=='E2EA='+TEXT,(title(a),verdict(log),'clip='+str(clip_get()))
    finally: close(a); close(b)
def t_minimized(): return t_other_window(True)
def t_alt_held():
    h=page('a','a')
    try:
        # Control: what a plain Ctrl+V does while Alt is still down.
        clip_set('CONTROL'); key(0xA4); key(0x11); key(0x56); key(0x56,True); key(0x11,True); key(0xE8); key(0xE8,True); key(0xA4,True); time.sleep(.4)
        control=field(h,'a')
        log=dictate(before_stop=lambda:key(0xA4)); key(0xA4,True); time.sleep(.3)
        return field(h,'a')==TEXT,('control without the fix pasted: %r'%control,field(h,'a'),[l.split('] ')[-1] for l in log.splitlines() if 'held' in l or 'waited' in l])
    finally: key(0xA4,True); close(h)
LEARNED=pathlib.Path(EXE).parent/'Data'/'learned_words.json'
def press(vk): key(vk); key(vk,True); time.sleep(.3)
def shake():
    x,y=600,500
    for i in range(14):
        u.SetCursorPos(x+(220 if i%2 else -220),y); time.sleep(.035)
    u.SetCursorPos(5,5)
def t_shake_undoes_the_paste():
    h=page('a','a')
    try:
        dictate(); before=wait(lambda: field(h,'a'),3) or ''; time.sleep(.3); shake(); time.sleep(.8)
        return before!='' and field(h,'a')=='',(before,field(h,'a'))
    finally: close(h)
def t_shake_deletes_the_selection():
    h=page('a','a')
    try:
        dictate(); before=wait(lambda: field(h,'a'),3) or ''; press(0x77); shake(); time.sleep(.8); after=field(h,'a')
        return before!='' and after==before.replace('using ',''),(before,after)
    finally: close(h)
def t_small_moves_do_not_undo():
    h=page('a','a')
    try:
        dictate(); before=wait(lambda: field(h,'a'),3) or ''
        for i in range(30): u.SetCursorPos(600+(40 if i%2 else -40),500); time.sleep(.03)
        for i in range(40): u.SetCursorPos(100+i*25,400); time.sleep(.02)
        time.sleep(.5); return before!='' and field(h,'a')==before,(before,field(h,'a'))
    finally: close(h)
def t_learns_a_correction():
    # Needs a fresh start of Lanty: it keeps learned words in memory.
    if LEARNED.exists(): LEARNED.unlink()
    h=page('a','b')
    try:
        dictate(); time.sleep(.5); first=field(h,'a')
        press(0x79); time.sleep(1.2); press(0x78)  # fix the word, then leave the box
        learned=wait(lambda: LEARNED.exists() and 'lanti' in LEARNED.read_text(),6)
    finally: close(h)
    h=page('a','a')
    try:
        dictate(); time.sleep(.5); second=field(h,'a')
    finally: close(h)
    ok=first==TEXT and learned is True and second==TEXT.replace('Lanti','Lanty')
    if not ok: print('   debug', repr(first), repr(TEXT), repr(learned), repr(second))
    return ok,('first: %r'%first,'learned file: %s'%(LEARNED.read_text().replace('\n',' ') if LEARNED.exists() else None),'second: %r'%second)
class LII(ctypes.Structure): _fields_=[('s',w.UINT),('t',w.DWORD)]
def idle():
    l=LII(8,0); u.GetLastInputInfo(ctypes.byref(l)); return (k.GetTickCount()-l.t)/1000
if __name__=='__main__':
    print('user idle for %.0fs'%idle()); ok=True
    old=clip_get(); was=u.GetForegroundWindow(); pt=w.POINT(); u.GetCursorPos(ctypes.byref(pt))
    try:
        # Let Edge get its first-run popups out of the way.
        h=page('a','a'); time.sleep(4); close(h)
        for n,f in list(globals().items()):
            if n.startswith('t_') and (not ONLY or n[2:] in ONLY):
                try: r,info=f()
                except Exception as e: r,info=False,repr(e)
                ok&=r; print('PASS' if r else 'FAIL',n[2:],info,'foreground changes:',STEALS,flush=True)
    finally:
        time.sleep(.5)
        if old is not None: clip_set(old)
        u.SetCursorPos(pt.x,pt.y); front(was)
        for p in procs:
            try: p.wait(3)
            except Exception: p.kill()
        shutil.rmtree(profile,ignore_errors=True)
    sys.exit(not ok)
