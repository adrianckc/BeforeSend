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
stage='debug'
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


folder=out/'share-synthetic'
folder.mkdir()
(folder/'.env').write_text('password=DEMO_ONLY_PASSWORD_42',encoding='utf-8')
(folder/'demo@example.invalid.txt').write_text('Ordinary synthetic file',encoding='utf-8')
with zipfile.ZipFile(folder/'sample.zip','w') as z:z.writestr('.git/config','synthetic content')
def snapshot():return {f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in folder.iterdir()}
source=snapshot()
cli=root/'target'/'debug'/'beforesend.exe'
for cmd,schema in [('scan-folder','beforesend.folder.v1'),('scan-folder-summary','beforesend.folder-summary.v1')]:
    result=subprocess.run([str(cli),cmd,str(folder)],capture_output=True)
    assert result.returncode==2,(result.returncode,result.stderr)
    d=json.loads(result.stdout)
    assert d['schema']==schema and d['files_inspected']==3,d
    if cmd.endswith('summary'):
        for v in (*source,*source.values(),'DEMO_ONLY_PASSWORD_42',str(folder)):
            assert v not in result.stdout.decode('utf-8'),v
assert source==snapshot()
print('PASS CLI folder scan and path-free summary, source unchanged.')
proc=Process([str(exe),'--open',str(fixture)])
try:
    for _ in range(160):
        if proc.poll() is not None:raise RuntimeError(f"desktop exited {proc.returncode}")
        try:urllib.request.urlopen(f"http://127.0.0.1:{port}/json/version",timeout=.3);break
        except OSError:time.sleep(.25)
    else:raise RuntimeError("No WebView2 test endpoint")
    with sync_playwright() as pw:
        browser=pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
        page=next(p for c in browser.contexts for p in c.pages if p.locator('#demo').count())
        errs=[];remote=[]
        page.on('pageerror',lambda e:errs.append(str(e)))
        page.on('request',lambda r:remote.append(r.url) if r.url.startswith(('http:','https:')) else None)
        page.locator('#choose-folder').click()
        dialog(proc,'Select one local folder for read-only inspection',folder)
        expect(page.locator('#results')).to_contain_text('Folder coverage')
        assert int(page.locator('#high').inner_text())>=1
        assert page.locator('#clean').is_disabled()
        assert page.locator('#advisory').is_hidden() and page.locator('#batch').is_hidden()
        for action,prefix,schema,filename in [
            ('#save-summary','Save aggregate summary (no filenames or hashes)','beforesend.folder-summary.v1','summary.json'),
            ('#save','Save privacy report (contains filenames)','beforesend.folder.v1','detail.json')]:
            path=out/filename
            page.locator(action).click()
            dialog(proc,prefix,path)
            for _ in range(50):
                if path.exists():break
                time.sleep(.1)
            data=path.read_text(encoding='utf-8')
            d=json.loads(data)
            assert d['schema']==schema and d['files_inspected']==3,(schema,d)
            if action=='#save-summary':
                for v in (*source,*source.values(),'DEMO_ONLY_PASSWORD_42',str(folder)):assert v not in data,v
        assert source==snapshot()
        page.screenshot(path=str(out/'folder-en.png'))
        page.locator('#language').click()
        expect(page.locator('html')).to_have_attribute('lang','zh-HK')
        page.screenshot(path=str(out/'folder-zh.png'))
        page.locator('#language').click()
        page.locator('#demo').click()
        expect(page.locator('#files')).to_have_text('3')
        expect(page.locator('#results')).not_to_contain_text('Folder coverage')
        assert not errs and not remote,(errs,remote)
        print('PASS actual native GUI: picker, scan, export detail/aggregate, source unchanged, language switch, demo reset.')
finally:
    if proc.poll() is None:
        proc.terminate()
        proc.wait(timeout=10)
