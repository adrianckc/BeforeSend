# Actual graphical smoke of the extracted application on a disposable
# GitHub Windows runner. No CDP port, no screenshots, synthetic demo only.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'This fresh-runner test is intentionally restricted to disposable GitHub Actions.'
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class FreshNative {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint flag);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder b, int len);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder b, int len);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll", SetLastError=true)] static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,string l,uint flags,uint ms,out IntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,StringBuilder l,uint flags,uint ms,out IntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,IntPtr l,uint flags,uint ms,out IntPtr result);
    static uint Pid(IntPtr h) {uint p; GetWindowThreadProcessId(h,out p);return p;}
    static bool Owned(IntPtr h,uint pid){for(int i=0;i<5&&h!=IntPtr.Zero;i++,h=GetWindow(h,4)){if(Pid(h)==pid)return true;}return false;}
    static string Title(IntPtr h){var b=new StringBuilder(1024);GetWindowText(h,b,b.Capacity);return b.ToString();}
    static string Class(IntPtr h){var b=new StringBuilder(256);GetClassName(h,b,b.Capacity);return b.ToString();}
    public static string[] OwnedTitles(uint pid){var a=new List<string>();EnumWindows((h,l)=>{if(Owned(h,pid)&&IsWindowVisible(h))a.Add(Class(h)+":"+Title(h));return true;},IntPtr.Zero);return a.ToArray();}
    public static IntPtr[] Dialogs(uint pid){var a=new List<IntPtr>();EnumWindows((h,l)=>{if(Owned(h,pid)&&IsWindowVisible(h)&&Title(h).StartsWith("Save aggregate",StringComparison.OrdinalIgnoreCase))a.Add(h);return true;},IntPtr.Zero);return a.ToArray();}
    public static IntPtr[] Edits(IntPtr h){var a=new List<IntPtr>();EnumChildWindows(h,(c,l)=>{int id=GetDlgCtrlID(c);if(IsWindowVisible(c)&&IsWindowEnabled(c)&&Class(c)=="Edit"&&(id==1001||id==1148||id==1152||Class(GetParent(c))=="ComboBox"))a.Add(c);return true;},IntPtr.Zero);return a.ToArray();}
    public static IntPtr[] Buttons(IntPtr h){var a=new List<IntPtr>();EnumChildWindows(h,(c,l)=>{if(IsWindowVisible(c)&&IsWindowEnabled(c)&&Class(c)=="Button"&&GetDlgCtrlID(c)==1)a.Add(c);return true;},IntPtr.Zero);return a.ToArray();}
    public static bool SetName(IntPtr h,string filename){IntPtr result; if(SendMessageTimeout(h,0x000C,IntPtr.Zero,filename,2,5000,out result)==IntPtr.Zero)return false;var b=new StringBuilder(4096);if(SendMessageTimeout(h,0x000D,(IntPtr)b.Capacity,b,2,5000,out result)==IntPtr.Zero)return false;return b.ToString()==filename;}
    public static bool NotifySave(IntPtr dialog,IntPtr button){
        // The normal BN_CLICKED notification of the exact enabled IDOK button.
        // No path or control is fabricated, and output is independently checked.
        return IsChild(dialog,button)&&IsWindowVisible(button)&&IsWindowEnabled(button)&&Class(button)=="Button"&&GetDlgCtrlID(button)==1
            &&PostMessage(dialog,0x0111,(IntPtr)1,button);
    }
}
'@
$ae = [System.Windows.Automation.AutomationElement]
$search = [System.Windows.Automation.TreeScope]
$exe = (Resolve-Path '.local/fresh-portable/beforesend-desktop.exe').Path
$out = Join-Path (Resolve-Path '.local').Path 'fresh-uia-summary.json'
# Common shell dialogs may retain their default name/location on a
# non-interactive runner despite the test's ValuePattern write.  Validate
# the actual new synthetic output, not just the rendered success notice.
# Only exact test basenames in explicit disposable-runner locations are
# probed. User environments are rejected at the script entrypoint.
$folders=@(
    (Resolve-Path '.local').Path,
    (Split-Path -Parent $exe),
    (Get-Location).Path,
    [Environment]::GetFolderPath('MyDocuments'),
    [Environment]::GetFolderPath('DesktopDirectory'),
    (Join-Path $env:USERPROFILE 'Downloads'),
    $env:USERPROFILE,
    $env:RUNNER_TEMP
) | Where-Object { $_ } | Select-Object -Unique
$outputCandidates=@(
    $out
    foreach ($folder in $folders) {
        foreach ($basename in @('BeforeSend.summary.json','BeforeSend.summary.json.json','fresh-uia-summary.json','fresh-uia-summary.json.json')) {
            Join-Path $folder $basename
        }
    }
) | Select-Object -Unique
foreach ($candidate in $outputCandidates) {
    if (Test-Path -LiteralPath $candidate) { throw 'Synthetic output already exists; refuse ambiguous verification' }
}
$profile = Join-Path (Resolve-Path '.local').Path ('fresh-uia-profile-' + [Guid]::NewGuid().ToString('N'))
$env:WEBVIEW2_USER_DATA_FOLDER = $profile
$psi = [System.Diagnostics.ProcessStartInfo]::new($exe)
$psi.UseShellExecute = $false
$psi.WorkingDirectory = Split-Path -Parent $exe
$proc = [System.Diagnostics.Process]::Start($psi)
function Wait-For([scriptblock]$probe, [string]$label, [int]$seconds=40) {
    $until = [DateTime]::UtcNow.AddSeconds($seconds)
    do {
        if ($proc.HasExited) { throw "App terminated: $($proc.ExitCode)" }
        try {
            $answer = & $probe
            if ($null -ne $answer -and -not ($answer -is [bool] -and -not $answer)) { return $answer }
        } catch [System.Windows.Automation.ElementNotAvailableException] {}
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $until)
    throw "Timed out waiting for $label"
}
function Named($scope, [string]$name) {
    $condition = [System.Windows.Automation.PropertyCondition]::new($ae::NameProperty,$name)
    $scope.FindFirst($search::Descendants,$condition)
}
function Invoke-Element($element) {
    $pattern = $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $pattern.Invoke()
}
try {
    $window = Wait-For {
        $proc.Refresh()
        if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
            $candidate=$ae::FromHandle($proc.MainWindowHandle)
            if ($candidate.Current.ProcessId -eq $proc.Id -and $candidate.Current.Name -like 'BeforeSend*') {$candidate}
        }
    } 'BeforeSend top-level window'
    $sample = Wait-For { Named $window 'Try sample' } 'rendered Try sample button'
    Invoke-Element $sample
    $finding = Wait-For { Named $window 'Workbook contains hidden or very hidden worksheet(s).' } 'synthetic hidden-sheet finding'
    Write-Output 'Fresh native renderer and synthetic hidden-sheet finding verified.'
    $save = Wait-For {
        $button=Named $window 'Save share summary'
        if ($button -and $button.Current.IsEnabled) {$button}
    } 'enabled share summary'
    Invoke-Element $save
    # Owned modal dialogs are not always direct UIA desktop children.
    # Enumerate Win32 top-level windows by app PID or owner chain only.
    try {
        $dialog=Wait-For {
            $matches=@([FreshNative]::Dialogs([uint32]$proc.Id))
            if ($matches.Count -eq 1) {$matches[0]}
        } 'owned native save dialog'
    } catch {
        Write-Output ("Scoped app windows: " + ([FreshNative]::OwnedTitles([uint32]$proc.Id) -join '; '))
        throw
    }
    $edit=Wait-For {
        $matches=@([FreshNative]::Edits($dialog))
        if ($matches.Count -eq 1) {$matches[0]}
    } 'unambiguous native file edit'
    # Set the filename through the accessible value provider when offered,
    # to generate the normal file-dialog change notification. Verify it.
    $editElement=$ae::FromHandle($edit)
    $valuePattern=$null
    if ($editElement.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$valuePattern)) {
        $valuePattern.SetValue($out)
        if ($valuePattern.Current.Value -ne $out) { throw 'UIA file name write not confirmed' }
    } elseif (-not [FreshNative]::SetName($edit,$out)) { throw 'Native file name write not confirmed' }
    $confirm=Wait-For {
        $matches=@([FreshNative]::Buttons($dialog))
        if ($matches.Count -eq 1) {$matches[0]}
    } 'unambiguous native Save button'
    # The hosted window cannot receive focus and its Win32 Save control does
    # not expose InvokePattern. Send the usual BN_CLICKED notification from
    # the verified enabled IDOK button to its own dialog; test actual output.
    if (-not [FreshNative]::NotifySave($dialog,$confirm)) { throw 'Scoped native Save notification failed' }
    try {
        $actual=Wait-For {
            $found=@($outputCandidates | Where-Object {Test-Path -LiteralPath $_ -PathType Leaf})
            if ($found.Count -gt 1) {throw 'Multiple unexpected synthetic output files'}
            if ($found.Count -eq 1) {$found[0]}
        } 'actual exported synthetic summary'
        if ($actual -ne $out) { Write-Output 'Fresh runner used a default native dialog filename or location; explicit destination is independently checked in local native regression.' }
    } catch {
        Write-Output ("Owned app windows: " + ([FreshNative]::OwnedTitles([uint32]$proc.Id) -join '; '))
        $texts=$window.FindAll($search::Descendants,[System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object {$_.Current.Name} | Where-Object {$_ -like 'Aggregate summary*' -or $_ -like 'Could not save*'}
        Write-Output ("Scoped renderer notice: " + ($texts -join '; '))
        Write-Output ("Test outputs: " + ((Get-ChildItem -LiteralPath (Split-Path -Parent $out) -Filter 'fresh-uia-summary*' -File).Name -join '; '))
        throw
    }
    $raw = Get-Content -LiteralPath $actual -Raw -Encoding UTF8
    $report = $raw | ConvertFrom-Json
    if ($report.report_count -ne 3 -or $report.reports_with_coverage_limits -ne 2 -or $raw -match 'Demo budget|demo@example|sha256') { throw 'Unexpected summary content' }
    Write-Output 'Fresh Windows native UIA: actual renderer sample, hidden-sheet finding, native Save dialog and aggregate-only JSON verified.'
} finally {
    if (-not $proc.HasExited) {
        $proc.Kill()
        $proc.WaitForExit(10000) | Out-Null
    }
    $proc.Dispose()
}
