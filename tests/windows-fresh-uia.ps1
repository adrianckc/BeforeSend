# Actual graphical smoke of the extracted application on a disposable
# GitHub Windows runner. No CDP port, no screenshots, synthetic demo only.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'This fresh-runner test is intentionally restricted to disposable GitHub Actions.'
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$ae = [System.Windows.Automation.AutomationElement]
$search = [System.Windows.Automation.TreeScope]
$exe = (Resolve-Path '.local/fresh-portable/beforesend-desktop.exe').Path
$out = Join-Path (Resolve-Path '.local').Path 'fresh-uia-summary.json'
if (Test-Path -LiteralPath $out) { throw 'Test output already exists' }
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
            if ($null -ne $answer -and $answer -ne $false) { return $answer }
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
    $save = Wait-For {
        $button=Named $window 'Save share summary'
        if ($button -and $button.Current.IsEnabled) {$button}
    } 'enabled share summary'
    Invoke-Element $save
    # Native file-save dialog must belong to the launched application.
    $dialog = Wait-For {
        $pidCond = [System.Windows.Automation.PropertyCondition]::new($ae::ProcessIdProperty,$proc.Id)
        $ae::RootElement.FindAll($search::Children,$pidCond) | Where-Object {
            $_.Current.Name -like 'Save aggregate*'
        } | Select-Object -First 1
    } 'owned native save dialog'
    $edit = Wait-For {
        $cond=[System.Windows.Automation.PropertyCondition]::new($ae::ControlTypeProperty,[System.Windows.Automation.ControlType]::Edit)
        $dialog.FindAll($search::Descendants,$cond) | Where-Object {
            $_.Current.AutomationId -in @('1001','1148','1152') -or $_.Current.Name -like 'File name*'
        } | Select-Object -First 1
    } 'native file name edit'
    $value=$edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $value.SetValue($out)
    if ($value.Current.Value -ne $out) { throw 'File name write not confirmed' }
    $confirm=Wait-For {
        $cond=[System.Windows.Automation.PropertyCondition]::new($ae::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)
        $dialog.FindAll($search::Descendants,$cond) | Where-Object {$_.Current.AutomationId -eq '1' -and $_.Current.IsEnabled} | Select-Object -First 1
    } 'native Save button'
    Invoke-Element $confirm
    Wait-For { if (Test-Path -LiteralPath $out -PathType Leaf) { $true } } 'actual exported synthetic summary' | Out-Null
    $raw = Get-Content -LiteralPath $out -Raw -Encoding UTF8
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
