# Check the packaged selector in a temporary profile. Never invoke Install.
param([Parameter(Mandatory=$true)][string]$Installer)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()
$work = Join-Path ([IO.Path]::GetTempPath()) ('VRCQ install test ' + [guid]::NewGuid().ToString('N'))
$exe = Join-Path $work 'VRCQ-Installer.exe'
$process = $null
try {
    [void][IO.Directory]::CreateDirectory($work)
    Copy-Item -LiteralPath $Installer -Destination $exe
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
    if ($version.OriginalFilename -ne 'VRCQ-Installer.exe') { throw 'Invalid version resource' }
    $info = [Diagnostics.ProcessStartInfo]::new($exe)
    $info.WorkingDirectory = $work
    $info.UseShellExecute = $false
    $info.EnvironmentVariables['LOCALAPPDATA'] = $work
    $info.EnvironmentVariables['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--force-renderer-accessibility --disable-background-networking --disable-sync --no-first-run'
    $process = [Diagnostics.Process]::Start($info)
    $until = [DateTime]::UtcNow.AddSeconds(25)
    $button = $null
    do {
        Start-Sleep -Milliseconds 250
        $process.Refresh()
        if ($process.HasExited) { throw "Selector exited early $($process.ExitCode)" }
        if (!$process.MainWindowHandle) { continue }
        $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
        $elements = $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        $button = $elements | Where-Object {
            $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and
            $_.Current.IsEnabled -and $_.Current.Name -match 'v\d+\.\d+\.\d+'
        } | Select-Object -First 1
    } until ($button -or [DateTime]::UtcNow -ge $until)
    $labels = @($elements | ForEach-Object { if ($_.Current.Name) { $_.Current.Name } })
    $labels
    $menus = @($elements | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::ComboBox })
    if (!$button -or $menus.Count -ne 2 -or !($labels -match 'VRChat Inc\.')) {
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
    Write-Output "PASS BOOTH installer $($version.ProductVersion)"
} finally {
    if ($process -and !$process.HasExited) {
        [void]$process.CloseMainWindow()
        if (!$process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    Start-Sleep -Milliseconds 900
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}
