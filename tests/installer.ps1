# Check the packaged selector in a temporary profile. Never invoke Install.
param([Parameter(Mandatory=$true)][string]$Installer)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()
$work = Join-Path ([IO.Path]::GetTempPath()) ('VRCQ install test ' + [guid]::NewGuid().ToString('N'))
$exe = Join-Path $work 'VRCQ-Installer.exe'
$setup = $null
$process = $null
try {
    [void][IO.Directory]::CreateDirectory($work)
    Copy-Item -LiteralPath $Installer -Destination $exe
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
    if ($version.FileDescription -ne 'VRCQ Setup') { throw 'Invalid version resource' }
    $info = [Diagnostics.ProcessStartInfo]::new($exe)
    $info.WorkingDirectory = $work
    $info.UseShellExecute = $false
    $info.EnvironmentVariables['LOCALAPPDATA'] = $work
    $info.EnvironmentVariables['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--force-renderer-accessibility --disable-background-networking --disable-sync --no-first-run'
    $setup = [Diagnostics.Process]::Start($info)
    $until = [DateTime]::UtcNow.AddSeconds(25)
    $button = $null
    $ready = $false
    do {
        Start-Sleep -Milliseconds 250
        if ($setup.HasExited) { throw "Setup exited early $($setup.ExitCode)" }
        if (!$process) {
            # Existing download links to the full package go through Picker.exe.
            $child = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($setup.Id)" | Select-Object -First 1
            if ($child -and $child.Name -eq 'Picker.exe') {
                $child = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($child.ProcessId)" | Select-Object -First 1
            }
            if (!$child) { continue }
            $process = [Diagnostics.Process]::GetProcessById($child.ProcessId)
        }
        $process.Refresh()
        if (!$process.MainWindowHandle) { continue }
        $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
        $elements = $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        $button = $elements | Where-Object {
            $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and
            $_.Current.IsEnabled -and $_.Current.Name -match 'v\d+\.\d+\.\d+'
        } | Select-Object -First 1
        # The accessibility tree fills in gradually while the page loads.
        $labels = @($elements | ForEach-Object { if ($_.Current.Name) { $_.Current.Name } })
        $menus = @($elements | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::ComboBox })
        $ready = $button -and $menus.Count -eq 2 -and ($labels -match 'VRChat Inc\.')
    } until ($ready -or [DateTime]::UtcNow -ge $until)
    $labels
    if (!$ready) {
        throw 'Expected a version on the install button, language picker and unofficial notice'
    }
    $licenses = $elements | Where-Object {
        $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and
        $_.Current.Name -match '^(License|\u30E9\u30A4\u30BB\u30F3\u30B9):\s*MIT$'
    } | Select-Object -First 1
    if (!$licenses) { throw 'Missing licenses button' }
    $popup = $null
    if ($licenses.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$popup)) {
        $popup.Expand()
    } else {
        $licenses.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    }
    $until = [DateTime]::UtcNow.AddSeconds(8)
    do {
        Start-Sleep -Milliseconds 200
        $document = $window.FindFirst([Windows.Automation.TreeScope]::Descendants,
            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,
                [Windows.Automation.ControlType]::Document))
        $text = $document.GetCurrentPattern([Windows.Automation.TextPattern]::Pattern).DocumentRange.GetText(3000)
    } until ($text -match 'Third-party notices for Windows x64' -or [DateTime]::UtcNow -ge $until)
    if ($text -notmatch 'MIT License' -or $text -notmatch 'Third-party notices for Windows x64') {
        throw 'Expected embedded MIT license and third-party notices'
    }
    # Process.CloseMainWindow can pick the event loop's invisible helper window.
    $window.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Close()
    if (!$process.WaitForExit(5000)) { throw 'The version selector did not close' }
    if (!$setup.WaitForExit(5000)) {
        $setup.Refresh()
        throw "The installer did not exit after closing its window ($($setup.MainWindowTitle))"
    }
    Write-Output "PASS installer $($version.ProductVersion)"
} finally {
    if ($process -and !$process.HasExited) {
        [void]$process.CloseMainWindow()
        if (!$process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    if ($setup -and !$setup.WaitForExit(5000)) { $setup.Kill(); $setup.WaitForExit() }
    # WebView2 releases its profile shortly after the window closes.
    foreach ($attempt in 1..20) {
        Start-Sleep -Milliseconds 400
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
        if (!(Test-Path -LiteralPath $work)) { break }
    }
    if (Test-Path -LiteralPath $work) { Write-Warning "Remove $work" }
}
