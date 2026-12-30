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
        u.EnumWindows(cb,0)
        if matches:break
        time.sleep(.1)
    else:raise RuntimeError('Expected test dialog not found: '+prefix)
    hwnd=matches[0]
    for _ in range(30):
        controls=children(hwnd)
        ed=[h for h in controls if cls(h)=="Edit" and u.IsWindowVisible(h) and u.IsWindowEnabled(h) and (u.GetDlgCtrlID(h) in (1001,1148) or cls(u.GetParent(h))=="ComboBox")]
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
fixture=root/'.local/real-fixtures/sample.png'
copy=root/'.local'/f'v02-cleaned-{port}.png';report=root/'.local'/f'v02-report-{port}.json'
sha=lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
before=sha(fixture)
proc=subprocess.Popen([str(root/"target/release/beforesend-desktop.exe")],env=env)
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
        page.locator('#choose').click(timeout=5000);dialog(proc,'Select files to inspect',fixture)
        expect(page.locator("#files")).to_have_text("1",timeout=10000)
        assert "sample.png" in page.locator('#results').inner_text()
        assert page.locator('#clean').is_enabled()
        page.locator('#clean').click(timeout=5000);dialog(proc,'Create a new metadata-cleaned copy',copy)
        expect(page.locator("#files")).to_have_text("2",timeout=10000)
        assert copy.is_file() and sha(fixture)==before
        assert 'New copy written and read back' in page.locator('#notice').inner_text()
        assert page.locator('#clean').is_disabled(); assert "ORIGINAL /" in page.locator("#results").inner_text(); assert "Selected blocks removed" in page.locator("#copy-summary").inner_text()
        page.locator('#save').click(timeout=5000);dialog(proc,'Save privacy report',report)
        for i in range(40):
            if report.is_file():break
            time.sleep(.2)
        data=json.loads(report.read_text(encoding='utf8'));assert data['source']['sha256']==before and data['output']['sha256']==sha(copy)
        assert not errs,errs;assert not remote,remote
        # Additional v0.3 case: a partial ZIP with high and review findings.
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
        page.screenshot(path=str(root/'docs'/'preview-share-summary.png'),full_page=True)
        print('Native aggregate export, high + partial UI, no dynamic identifiers, source unchanged passed.')
        print("Native choose + image-copy save + before/after + JSON report save passed on synthetic PNG; source unchanged.")
finally:
    if proc.poll() is None:
        proc.terminate()
        try:proc.wait(timeout=10)
        except subprocess.TimeoutExpired:proc.kill();proc.wait()
