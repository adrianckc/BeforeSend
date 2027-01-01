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
            if pid.value==proc.pid and _==5:print(cls(h),title(h),u.IsWindowVisible(h))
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
stage='rc'
name=f'BeforeSendSmoke{port}'
u.CreateDesktopW.restype=W.HANDLE
desktop=u.CreateDesktopW(name,None,None,0,0x1ff,None)
if not desktop: raise C.WinError(C.get_last_error())
startup=subprocess.STARTUPINFO()
startup.lpDesktop=name
exe=root/'target'/('release' if stage=='rc' else 'debug')/'beforesend-desktop.exe'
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
    def wait(self,timeout):
        assert self.k.WaitForSingleObject(self.handle,timeout*1000)==0

python=Path(os.environ["BEFORESEND_ADVISORY_PYTHON"])
unavailable=Path(os.environ["BEFORESEND_NO_MAGIKA_PYTHON"])
disguised=out/"synthetic-disguised.txt"
disguised.write_bytes(before)
proc=Process([str(exe),'--open',str(disguised)])
try:
    for _ in range(160):
        if proc.poll() is not None:raise RuntimeError(f"desktop exited {proc.returncode}")
        try:urllib.request.urlopen(f"http://127.0.0.1:{port}/json/version",timeout=.3);break
        except OSError:time.sleep(.25)
    else:raise RuntimeError("No WebView2 test endpoint")
    with sync_playwright() as pw:
        browser=pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
        page=next(p for c in browser.contexts for p in c.pages if p.locator('#demo').count())
        errs=[];remote=[];page.on('pageerror',lambda e:errs.append(str(e)));page.on('request',lambda r:remote.append(r.url) if r.url.startswith(('http:','https:')) else None)
        expect(page.locator('#files')).to_have_text('1')
        expect(page.locator('#advisory')).to_be_visible()
        assert page.locator('#type-advice').is_hidden()
        if page.locator('html.dark').count():page.locator('#theme').click()
        original=page.locator('#results').inner_text()
        def export(name):
            dest=out/name
            page.locator('#save-summary').click()
            dialog(proc,'Save aggregate',dest)
            expect(page.locator('#notice')).to_contain_text('Aggregate summary saved')
            return dest.read_bytes()
        original_summary=export("baseline-summary.json")
        def advisory(interpreter):
            page.locator('#advisory').click(timeout=5000)
            dialog(proc,'Select your trusted local Python',interpreter)
            expect(page.locator('#type-advice')).to_be_visible(timeout=30000)
        advisory(python)
        expect(page.locator('#type-advice')).to_contain_text('Possible extension mismatch')
        assert page.locator('#results').inner_text()==original
        assert disguised.read_bytes()==before
        page.screenshot(path=str(root/'.local'/'native-advisory-en.png'))
        assert export('advisory-summary.json')==original_summary
        page.locator('#language').click()
        page.locator('#theme').click()
        expect(page.locator('html')).to_have_attribute('lang','zh-HK')
        expect(page.locator('#type-advice')).to_contain_text('副檔名可能不符')
        session=page.context.new_cdp_session(page)
        session.send('Emulation.setDeviceMetricsOverride',dict(width=760,height=560,deviceScaleFactor=1,mobile=False))
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')
        page.screenshot(path=str(root/'.local'/'native-advisory-zh-dark.png'))
        session.send('Emulation.clearDeviceMetricsOverride')
        page.locator('#theme').click()
        page.locator('#language').click()
        advisory(unavailable)
        expect(page.locator('#type-advice')).to_contain_text('unavailable')
        assert page.locator('#results').inner_text()==original
        page.screenshot(path=str(root/'.local'/'native-advisory-fallback.png'))
        disguised.write_bytes(b'changed synthetic source')
        advisory(python)
        expect(page.locator('#type-advice')).to_contain_text('Source changed')
        assert page.locator('#results').inner_text()==original
        page.locator('#demo').click(timeout=5000)
        expect(page.locator('#files')).to_have_text('3')
        assert page.locator('#type-advice').is_hidden() and page.locator('#advisory').is_hidden()
        assert not errs and not remote,(errs,remote)
        print('PASS: actual Windows WebView2/IPC, trusted interpreter selection, real offline classifier, EN/zh-HK dark/small, unchanged native result and exported summary, missing package fallback, changed source refusal and stale result clearing.')
finally:
    if proc.poll() is None:
        proc.terminate()
        proc.wait(timeout=10)
