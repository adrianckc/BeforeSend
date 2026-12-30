"""Native Windows UI integration test restricted to an isolated process and synthetic files."""
import ctypes as C, ctypes.wintypes as W, os, subprocess, socket, time, urllib.request, json, hashlib, zipfile
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
root=Path.cwd()
u=C.WinDLL("user32",use_last_error=True)
CB=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
u.EnumWindows.argtypes=[CB,W.LPARAM];u.EnumChildWindows.argtypes=[W.HWND,CB,W.LPARAM]
u.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
u.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int];u.GetClassNameW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
u.GetParent.argtypes=[W.HWND];u.GetParent.restype=W.HWND
u.GetDlgCtrlID.argtypes=[W.HWND];u.GetDlgCtrlID.restype=C.c_int
u.SendMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];u.SendMessageW.restype=W.LPARAM
u.IsWindowVisible.argtypes=[W.HWND];u.IsWindowEnabled.argtypes=[W.HWND]
def title(hwnd):
    s=C.create_unicode_buffer(256);u.GetWindowTextW(hwnd,s,len(s));return s.value
def cls(hwnd):
    s=C.create_unicode_buffer(128);u.GetClassNameW(hwnd,s,len(s));return s.value
def children(hwnd):
    arr=[]
    @CB
    def cb(h,l):arr.append(h);return True
    u.EnumChildWindows(hwnd,cb,0);return arr
def dialog(proc,prefix,path):
    for _ in range(70):
        matches=[]
        @CB
        def cb(h,l):
            pid=W.DWORD();u.GetWindowThreadProcessId(h,C.byref(pid))
            if pid.value==proc.pid and title(h).startswith(prefix) and u.IsWindowVisible(h):matches.append(h)
            return True
        if not u.EnumDesktopWindows(W.HANDLE(desktop),cb,0):raise C.WinError(C.get_last_error())
        if matches:break
        time.sleep(.1)
    else:raise RuntimeError('Expected test dialog not found: '+prefix)
    hwnd=matches[0]
    for _ in range(30):
        controls=children(hwnd)
        ed=[h for h in controls if cls(h)=="Edit" and u.IsWindowVisible(h) and u.IsWindowEnabled(h) and (u.GetDlgCtrlID(h) in (1001,1148,1152) or cls(u.GetParent(h))=="ComboBox")]
        buttons=[h for h in controls if cls(h)=="Button" and u.GetDlgCtrlID(h)==1 and u.IsWindowVisible(h)]
        if len(ed)==1 and len(buttons)==1:break
        time.sleep(.1)
    else:
        # Class and ID only, no file names or user content.
        raise RuntimeError("Could not find unambiguous file name edit and OK button: "+str([(cls(h),u.GetDlgCtrlID(h)) for h in controls if cls(h) in ("Edit","Button","ComboBox","ComboBoxEx32")]))
    s=C.create_unicode_buffer(str(path))
    u.SendMessageW(ed[0],0x000C,0,C.cast(s,C.c_void_p).value) # WM_SETTEXT to the scoped filename edit
    check=C.create_unicode_buffer(2048)
    u.SendMessageW(ed[0],0x000D,len(check),C.cast(check,C.c_void_p).value)
    if check.value!=str(path):raise RuntimeError("Filename edit write not confirmed.")
    u.SendMessageW(buttons[0],0x00F5,0,0) # BM_CLICK on test dialog's OK
    for _ in range(40):
        if not u.IsWindowVisible(hwnd):return
        time.sleep(.1)
    raise RuntimeError("Native file dialog did not close.")
with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
env=os.environ.copy()
env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"]=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1 --disable-background-networking"
env["WEBVIEW2_USER_DATA_FOLDER"]=str(root/".local"/f"v02-ui-profile-{port}")
import sys
stage=sys.argv[1] if len(sys.argv)>1 else 'rc'
assert stage in ('rc','v07','debug')
# A disposable, explicitly selected hosted Windows runner can use its
# current desktop (some Server images cannot initialize WebView2 on an
# alternate desktop). The user's normal machine always uses a new desktop.
hosted=os.environ.get('GITHUB_ACTIONS')=='true' and os.environ.get('BEFORESEND_CI_DEFAULT_DESKTOP')=='1'
name=None if hosted else f'BeforeSendSmoke{port}'
if hosted:
    k=C.WinDLL('kernel32',use_last_error=True)
    k.GetCurrentThreadId.restype=W.DWORD
    u.GetThreadDesktop.argtypes=[W.DWORD];u.GetThreadDesktop.restype=W.HANDLE
    desktop=u.GetThreadDesktop(k.GetCurrentThreadId())
else:
    u.CreateDesktopW.restype=W.HANDLE
    desktop=u.CreateDesktopW(name,None,None,0,0x1ff,None)
if not desktop: raise C.WinError(C.get_last_error())
exe=Path(os.environ['BEFORESEND_TEST_DESKTOP']).resolve() if 'BEFORESEND_TEST_DESKTOP' in os.environ else root/'target'/('release' if stage=='rc' else 'debug')/'beforesend-desktop.exe'
from PIL import Image
from PIL.PngImagePlugin import PngInfo
out=root/'.local'/f'native-{port}'
out.mkdir()
fixture=out/'demo.png'
meta=PngInfo();meta.add_text('Demo','Synthetic')
Image.new('RGB',(160,120),'teal').save(fixture,pnginfo=meta)
before=fixture.read_bytes()
class Process:
    def __init__(self,args):
        class Startup(C.Structure):
            _fields_=[('cb',W.DWORD),('reserved',W.LPWSTR),('desktop',W.LPWSTR),('rest',C.c_byte*80)]
        class Info(C.Structure):
            _fields_=[('handle',W.HANDLE),('thread',W.HANDLE),('pid',W.DWORD),('tid',W.DWORD)]
        assert C.sizeof(Startup)==104
        os.environ.update(env)
        self.k=C.WinDLL('kernel32',use_last_error=True)
        st=Startup(104,None,name)
        info=Info()
        if not self.k.CreateProcessW(str(exe),C.create_unicode_buffer(subprocess.list2cmdline(args)),None,None,False,0,None,None,C.byref(st),C.byref(info)):
            raise C.WinError(C.get_last_error())
        self.pid=info.pid
        self.handle=W.HANDLE(info.handle)
        self.k.CloseHandle(W.HANDLE(info.thread))
    def poll(self):
        code=W.DWORD()
        self.k.GetExitCodeProcess(self.handle,C.byref(code))
        self.returncode=code.value if code.value!=259 else None
        return self.returncode
    def terminate(self):
        self.k.TerminateProcess(self.handle,1)
    kill=terminate
    def wait(self,timeout):
        assert self.k.WaitForSingleObject(self.handle,timeout*1000)==0
# Use explicit Unicode environment with a regular process launch on the
# disposable CI runner. Local runs retain the isolated desktop process.
# Only localhost CDP is contacted; avoid inherited external proxy settings
# redirecting this URI. No machine/browser policy is changed.
env['NO_PROXY']=','.join(filter(None,[env.get('NO_PROXY',''),'127.0.0.1','localhost']))
env['no_proxy']=','.join(filter(None,[env.get('no_proxy',''),'127.0.0.1','localhost']))
os.environ['NO_PROXY']=env['NO_PROXY'];os.environ['no_proxy']=env['no_proxy']
args=[str(exe),'--open',str(fixture),str(fixture)]
proc=subprocess.Popen(args,env=env,cwd=exe.parent) if hosted else Process(args)
loopback=urllib.request.build_opener(urllib.request.ProxyHandler({}))
try:
    for _ in range(160):
        if proc.poll() is not None:raise RuntimeError(f"desktop exited {proc.returncode}")
        try:loopback.open(f"http://127.0.0.1:{port}/json/version",timeout=.3);break
        except OSError:time.sleep(.25)
    else:
        windows=[]
        @CB
        def diagnose(h,l):
            pid=W.DWORD();u.GetWindowThreadProcessId(h,C.byref(pid))
            if pid.value==proc.pid:
                windows.append((cls(h),title(h), [(cls(ch), title(ch) if cls(ch)=="Static" else "") for ch in children(h)[:25]]))
            return True
        u.EnumDesktopWindows(W.HANDLE(desktop),diagnose,0)
        with socket.socket() as probe:
            probe.settimeout(1)
            listen=probe.connect_ex(("127.0.0.1",port))
        raise RuntimeError("No WebView2 test endpoint; TCP connect result "+str(listen)+"; scoped app windows: "+repr(windows))
    with sync_playwright() as pw:
        browser=pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
        page=next(p for c in browser.contexts for p in c.pages if p.locator('#demo').count())
        errs=[];remote=[];page.on('pageerror',lambda e:errs.append(str(e)));page.on('request',lambda r:remote.append(r.url) if r.url.startswith(('http:','https:')) else None)

        def snap(tag):
            page.screenshot(path=str(root/'.local'/f'{stage}-{tag}.png'))
        expect(page.locator('#files')).to_have_text('2')
        page.locator('#batch').click(timeout=5000)
        dialog(proc,'Choose destination',out)
        expect(page.locator('#files')).to_have_text('3')
        assert (out/'demo.cleaned.png').exists() and fixture.read_bytes()==before
        assert 'collision' in page.locator('#results').inner_text()
        snap('batch')
        page.locator('#save-summary').click()
        totals=out/'batch.json'
        dialog(proc,'Save aggregate',totals)
        expect(page.locator('#notice')).to_contain_text('Aggregate summary saved')
        assert json.loads(totals.read_bytes())['report_count']==3 and b'demo.png' not in totals.read_bytes()
        print('Native batch and aggregate OK')
        page.locator('#demo').click(timeout=5000)
        expect(page.locator('#files')).to_have_text('3')
        expect(page.locator('#results')).to_contain_text('Demo budget')
        if page.locator('html.dark').count(): page.locator('#theme').click()
        snap('demo')
        page.locator('#language').click()
        page.locator('#theme').click()
        expect(page.locator('html')).to_have_attribute('lang','zh-HK')
        assert page.locator('html.dark').count()
        snap('dark')
        session=page.context.new_cdp_session(page)
        session.send('Emulation.setDeviceMetricsOverride',dict(width=760,height=560,deviceScaleFactor=1,mobile=False))
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')
        snap('small')
        session.send('Emulation.clearDeviceMetricsOverride')
        page.locator('#theme').click()
        page.locator('#language').click()
        def choose():
            page.locator('#choose').click()
            dialog(proc,'Select files to inspect',fixture)
            expect(page.locator('#files')).to_have_text('1')
        choose()
        page.locator('#ocr').click()
        expect(page.locator('#results')).to_contain_text('Windows OCR')
        page.locator('#preview').click()
        expect(page.locator('#editor')).to_be_visible()
        for loc,val in zip(page.locator('#coords input').all(),['10','12','20','30']):
            loc.fill(val)
        page.locator('#coords button').click()
        page.locator('#undo').click()
        assert page.locator('#mask').is_disabled()
        page.locator('#coords button').click()
        snap('editor')
        page.locator('#back').click()
        expect(page.locator('#editor')).to_be_hidden()
        page.locator('#preview').click()
        expect(page.locator('#editor')).to_be_visible()
        canvas=page.locator('#canvas')
        bounds=canvas.bounding_box()
        page.mouse.move(bounds['x']+10.25,bounds['y']+12.25)
        page.mouse.down()
        page.mouse.move(bounds['x']+29.75,bounds['y']+41.75,steps=4)
        page.mouse.up()
        expect(page.locator('#regions')).to_contain_text('10,12,20,30')
        page.locator('#mask').click()
        masked=out/'flat.png'
        dialog(proc,'Save new masked',masked)
        expect(page.locator('#files')).to_have_text('2')
        assert fixture.read_bytes()==before
        with Image.open(masked) as result:
            assert result.mode=='RGB' and not result.info
            assert result.crop((10,12,30,42)).getbbox() is None
            assert result.getpixel((9,12))==(0,128,128)
        choose()
        page.locator('#clean').click()
        single=out/'single.png'
        dialog(proc,'Create a new metadata-cleaned copy',single)
        expect(page.locator('#files')).to_have_text('2')
        assert 'ORIGINAL /' in page.locator('#results').inner_text()
        page.locator('#save').click()
        detail=out/'report.json'
        dialog(proc,'Save privacy report',detail)
        expect(page.locator('#notice')).to_contain_text('Detailed report saved')
        record=json.loads(detail.read_bytes())
        assert record['source']['sha256']==hashlib.sha256(before).hexdigest()
        assert record['output']['sha256']==hashlib.sha256(single.read_bytes()).hexdigest()
        page.locator('#save-summary').click()
        aggregate=out/'aggregate.json'
        dialog(proc,'Save aggregate',aggregate)
        expect(page.locator('#notice')).to_contain_text('Aggregate summary saved')
        assert json.loads(aggregate.read_bytes())['report_count']==2 and b'demo.png' not in aggregate.read_bytes()
        sha=lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
        marker='SYNTHETIC_PRIVATE_FILENAME'
        fixture_dir=root/'.local'/f'v03-ui-fixtures-{port}'; fixture_dir.mkdir()
        archive=fixture_dir/f'{marker}.zip'
        with zipfile.ZipFile(archive,'x') as z:
            z.writestr(f'{marker}/contact.txt','demo@example.invalid\npassword=DEMO_NOT_REAL_12345\n')
        archive_before=sha(archive)
        page.locator('#choose').click(timeout=5000);dialog(proc,'Select files to inspect',archive)
        expect(page.locator('#files')).to_have_text('1',timeout=10000)
        expect(page.locator('#high')).to_have_text('1')
        expect(page.locator('#partial')).to_have_text('1')
        assert 'HIGH + PARTIAL' in page.locator('#results').inner_text()
        assert page.locator('#results .level').first.inner_text()=='HIGH'
        assert page.locator('#results details').get_attribute('open') is not None
        aggregate=root/'.local'/f'v03-share-{port}.json'
        page.locator('#save-summary').click(timeout=5000);dialog(proc,'Save aggregate summary',aggregate)
        expect(page.locator('#notice')).to_contain_text('Aggregate summary saved',timeout=10000)
        raw=aggregate.read_text(encoding='utf8');summary=json.loads(raw)
        assert summary['report_count']==1 and summary['reports_with_high_findings']==1 and summary['reports_with_coverage_limits']==1
        assert summary['findings_by_code']=={'possible_email':1,'possible_secret':1},summary
        assert all(value not in raw for value in [marker,archive_before,'demo@example.invalid','DEMO_NOT_REAL_12345','contact.txt'])
        assert sha(archive)==archive_before and not errs and not remote
        print('Single, both exports and high + partial ZIP OK')
        print('Windows OCR action, mask, undo and native save OK')
        assert not errs and not remote,(errs,remote)
        print('Native synthetic demo OK')
finally:
    if proc.poll() is None:
        proc.terminate()
        try:proc.wait(timeout=10)
        except subprocess.TimeoutExpired:proc.kill();proc.wait()
