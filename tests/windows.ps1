# Run on an interactive desktop. Use a temporary profile and never change startup.
param([Parameter(Mandatory=$true)][string]$Archive, [switch]$Loopback, [switch]$Headless)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
if (Get-Process -Name VRCQ -ErrorAction SilentlyContinue) {
    throw 'Close VRCQ before running the isolated release test.'
}
$archivePath = (Resolve-Path -LiteralPath $Archive).ProviderPath
$work = Join-Path ([IO.Path]::GetDirectoryName($archivePath)) ('smoke-' + [guid]::NewGuid().ToString('N'))
$profile = Join-Path $work 'Profile'
$folder = Join-Path $profile 'VRCQ'
$exe = Join-Path $work 'VRCQ.exe'
$process = $null
$peer = $null
function ConvertTo-VrcqOscString([string]$Text) {
    $bytes = [Text.Encoding]::ASCII.GetBytes($Text)
    return [byte[]]($bytes + [byte[]]::new(4 - ($bytes.Length % 4)))
}
function Send-VrcqTestMessage([string]$Address, [string]$Tag, [string]$Argument) {
    [byte[]]$data = (ConvertTo-VrcqOscString $Address) + (ConvertTo-VrcqOscString $Tag)
    if ($Tag -eq ',i') { $data += [BitConverter]::GetBytes([Net.IPAddress]::HostToNetworkOrder([int]$Argument)) }
    elseif ($Argument) { $data += ConvertTo-VrcqOscString $Argument }
    [void]$peer.Send($data, $data.Length, '127.0.0.1', 9001)
}
# A button with a pressed state is a toggle to UI Automation.
function Invoke-VrcqButton($Button) {
    $pattern = $null
    if ($Button.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
        $pattern.Toggle()
    } else {
        $Button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    }
}
function Test-VrcqSampleButton([string]$Name, [int[]]$Values, [switch]$Toggle) {
    Invoke-VrcqButton (Wait-VrcqElement $Name -Button -Toggle:$Toggle)
    Test-VrcqSampleValues $Name $Values
}
function Test-VrcqSampleValues([string]$Name, [int[]]$Values) {
    $from = [Net.IPEndPoint]::new([Net.IPAddress]::Loopback, 0)
    foreach ($value in $Values) {
        $packet = $peer.Receive([ref]$from)
        [byte[]]$expected = (ConvertTo-VrcqOscString '/avatar/parameters/Sample/Action') + (ConvertTo-VrcqOscString ',i') + [BitConverter]::GetBytes([Net.IPAddress]::HostToNetworkOrder($value))
        if ($from.Port -ne 9001 -or [BitConverter]::ToString($packet) -ne [BitConverter]::ToString($expected)) {
            throw "Wrong OSC packet for $Name. Expected $value from port 9001, received $($packet[-1]) from port $($from.Port)."
        }
        Write-Output "PASS $Name Sample/Action=$value"
    }
}
function Start-VrcqTestProcess([string]$Arguments) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $exe
    $info.UseShellExecute = $false
    $info.Arguments = $Arguments
    $info.WorkingDirectory = $work
    $info.EnvironmentVariables['LOCALAPPDATA'] = $profile
    $info.EnvironmentVariables['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--force-renderer-accessibility --disable-background-networking --disable-sync --no-first-run'
    return [Diagnostics.Process]::Start($info)
}
function Test-VrcqMcp {
    (Wait-VrcqElement 'Settings' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    (Wait-VrcqElement 'Advanced' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $toggle = (Wait-VrcqElement 'MCP' -Toggle).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
    $toggle.Toggle()
    $until = [DateTime]::UtcNow.AddSeconds(5)
    while ((Wait-VrcqElement 'MCP' -Toggle).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState -ne 'On') {
        if ([DateTime]::UtcNow -ge $until) { throw 'MCP did not start' }
        Start-Sleep -Milliseconds 100
    }
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $exe
    $info.Arguments = '--mcp-stdio'
    $info.UseShellExecute = $false
    $info.EnvironmentVariables['LOCALAPPDATA'] = $profile
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $conn = [Diagnostics.Process]::Start($info)
    try {
        $conn.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-11-25"}}')
        $conn.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
        $conn.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"tools/list","id":2}')
        Send-VrcqTestMessage '/avatar/parameters/VRMode' ',i' '0'
        $conn.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"tools/call","id":3,"params":{"name":"vrc_look_horizontal","arguments":{"value":0.5,"duration_ms":100}}}')
        foreach ($id in 1..3) {
            $line = $conn.StandardOutput.ReadLineAsync()
            if (!$line.Wait(5000)) { throw 'MCP reply timeout' }
            $reply = $line.Result | ConvertFrom-Json
            if ($reply.id -ne $id -or $reply.error -or $reply.result.isError) { throw "MCP call $id failed" }
            if ($id -eq 2 -and 'vrc_look_up' -notin $reply.result.tools.name) { throw 'Missing Windows look tool' }
        }
        $from = [Net.IPEndPoint]::new([Net.IPAddress]::Loopback, 0)
        foreach ($value in @(0.5,0)) {
            $packet = $peer.Receive([ref]$from)
            $float = [BitConverter]::GetBytes([single]$value)
            [Array]::Reverse($float)
            [byte[]]$expected = (ConvertTo-VrcqOscString '/input/LookHorizontal') + (ConvertTo-VrcqOscString ',f') + $float
            if ([BitConverter]::ToString($packet) -ne [BitConverter]::ToString($expected)) { throw 'Unexpected MCP OSC output' }
        }
    } finally {
        $conn.StandardInput.Close()
        if (!$conn.WaitForExit(5000)) { $conn.Kill() }
        (Wait-VrcqElement 'MCP' -Toggle).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    }
    Write-Output 'PASS authenticated MCP stdio relay, Windows look tools and OSC turn with automatic reset'
}
# These controls need a live connection. Without one the page shows only the connection view.
function Test-VrcqAvatarPage {
    (Wait-VrcqElement 'Controls' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    [void](Wait-VrcqElement 'AFK' -Button)
    [void](Wait-VrcqElement 'Enable Safe Mode' -Button)
    [void](Wait-VrcqElement 'Avatar height')
    [void](Wait-VrcqElement 'Chatbox message')
    [void](Wait-VrcqElement 'Sync typing')
    [void](Wait-VrcqElement 'Send draft' -Button)
    # The input columns start folded.
    $inputs = Wait-VrcqElement 'Axes & eyes' -Button
    $inputs.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    foreach ($name in @('Axes', 'Eyes')) {
        [void](Wait-VrcqElement ($name + ' ' + [char]0xb7 + ' Compass controls') -Button)
    }
    $inputs.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Collapse()
    (Wait-VrcqElement 'VR' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    foreach ($name in @('Hands', 'Trackers')) {
        [void](Wait-VrcqElement ($name + ' ' + [char]0xb7 + ' Compass controls') -Button)
    }
    [void](Wait-VrcqElement 'Parameters')
    (Wait-VrcqElement 'Gimmicks' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Get-VrcqSecurityWindows {
    # Do not load UI Automation providers for other applications on this desktop.
    foreach ($item in Get-Process) {
        if ($item.MainWindowTitle -match 'Windows Security|Firewall|Windows .*\u30bb\u30ad\u30e5\u30ea\u30c6\u30a3|\u30d5\u30a1\u30a4\u30a2\u30a6\u30a9\u30fc\u30eb') {
            $item.MainWindowHandle
        }
    }
}
function Test-VrcqSecurityWindows {
    foreach ($handle in Get-VrcqSecurityWindows) {
        if ($handle -notin $existingWindows) { throw 'A new Windows security window appeared during startup' }
    }
}
function Wait-VrcqElement([string]$Name, [switch]$Button, [switch]$Toggle, [switch]$Menu) {
    $end = [DateTime]::UtcNow.AddSeconds(15)
    $condition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
    if ($Button) {
        $kind = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $condition = [Windows.Automation.AndCondition]::new($condition, $kind)
    }
    if ($Toggle) {
        $kind = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::IsTogglePatternAvailableProperty, $true)
        $condition = [Windows.Automation.AndCondition]::new($condition, $kind)
    }
    if ($Menu) {
        $kind = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::ComboBox)
        $condition = [Windows.Automation.AndCondition]::new($condition, $kind)
    }
    do {
        $process.Refresh()
        if ($process.HasExited) { throw "VRCQ exited with code $($process.ExitCode)" }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
            $element = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
            if ($element) { return $element }
        }
        Start-Sleep -Milliseconds 200
    } while ([DateTime]::UtcNow -lt $end)
    throw "Missing UI element $Name"
}
function Wait-VrcqFrame([bool]$Pinned, [string]$State) {
    $end = [DateTime]::UtcNow.AddSeconds(5)
    do {
        $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
        $pattern = $window.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern)
        if ($pattern.Current.IsTopmost -eq $Pinned -and $pattern.Current.WindowVisualState.ToString() -eq $State) {
            return $pattern
        }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $end)
    throw "Expected window state $State with Always on top = $Pinned"
}
function Test-VrcqTitleBar {
    $pin = Wait-VrcqElement 'Always on top' -Toggle
    $minimize = Wait-VrcqElement 'Minimize' -Button
    if ([Math]::Abs($pin.Current.BoundingRectangle.Right - $minimize.Current.BoundingRectangle.Left) -gt 1) {
        throw 'Expected the pin immediately to the left of Minimize'
    }
    [void](Wait-VrcqFrame $false 'Normal')
    $pin.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    [void](Wait-VrcqFrame $true 'Normal')
    $minimize.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $frame = Wait-VrcqFrame $true 'Minimized'
    $frame.SetWindowVisualState([Windows.Automation.WindowVisualState]::Normal)
    [void](Wait-VrcqFrame $true 'Normal')
    (Wait-VrcqElement 'Always on top' -Toggle).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    [void](Wait-VrcqFrame $false 'Normal')
    Write-Output 'PASS title bar pin, topmost state across minimize and restore, and unpin'
}
try {
    Expand-Archive -LiteralPath $archivePath -DestinationPath $work
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
    if (!$version.FileVersion -or $version.FileVersion -ne $version.ProductVersion) { throw 'Version mismatch' }
    Write-Output "PASS file and product version $($version.ProductVersion)"
    if (Test-Path -LiteralPath (Join-Path $work 'VPM')) {
        throw 'Unity integration is distributed separately'
    }
    if (Test-Path -LiteralPath (Join-Path $work 'Manifests')) { throw 'Product manifests are distributed separately' }
    $presets = Join-Path $work 'Manifests'
    [void](New-Item -ItemType Directory -Path $presets)
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../examples/Basic.vrcq.json') -Destination $presets
    [void](New-Item -ItemType Directory -Path $folder -Force)
    $settings = Join-Path $folder 'settings.json'
    $testConfig = @{locale='en';input=$false;mdns=$true}
    # Exercise the default for loopback and a saved opt-out for the offline test.
    if (!$Loopback) { $testConfig.osc = $false }
    $testConfig.startupHeadless = !$Headless
    $testConfig.unityStartupHeadless = [bool]$Headless
    if ($Loopback) {
        $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
        $listener.Start()
        $testConfig.mcpPort = $listener.LocalEndpoint.Port
        $listener.Stop()
        $peer = [Net.Sockets.UdpClient]::new([Net.IPEndPoint]::new([Net.IPAddress]::Loopback, 0))
        $peer.Client.ReceiveTimeout = 4000
        $testConfig.port = $peer.Client.LocalEndPoint.Port
        $path = '/avatar/parameters/VRCQTestLight'
        $fixture = @{version=1; name='Test'; requires=@('VRCQTestLight')
            controls=@(@{label='Test lamp';kind='toggle';address=$path})}
        $avatarId = 'avtr_00000000-0000-4000-8000-000000000001'
        $avatars = Join-Path $folder 'Avatars'
        [void](New-Item -ItemType Directory -Path $avatars)
        $export = @{version=1;avatar=$avatarId;manifests=@($fixture)}
        $export | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $avatars "$avatarId.json") -Encoding Ascii
        # The desktop example is not part of the release. Supply it as a Unity export.
        $sampleId = 'avtr_00000000-0000-4000-8000-000000000004'
        $sample = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../examples/Sample.vrcq.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        @{version=1;avatar=$sampleId;manifests=@($sample)} | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $avatars "$sampleId.json") -Encoding Ascii
    }
    $testConfig | ConvertTo-Json | Set-Content -LiteralPath $settings -Encoding Ascii
    $existingWindows = @(Get-VrcqSecurityWindows)
    $process = Start-VrcqTestProcess '--unity-linked'
    for ($i=0; $i -lt 4; $i++) {
        Start-Sleep -Milliseconds 600
        Test-VrcqSecurityWindows
    }
    if ($Headless) {
        $process.Refresh()
        if ($process.HasExited -or $process.MainWindowHandle -ne [IntPtr]::Zero -or
            (Test-Path -LiteralPath (Join-Path $folder 'View'))) {
            throw 'Headless launch exited or created a window or WebView2 profile'
        }
        if ($Loopback) {
            $owner = @(Get-NetUDPEndpoint -LocalAddress '127.0.0.1' -LocalPort 9001)
            if ($owner.Count -ne 1 -or $owner[0].OwningProcess -ne $process.Id) {
                throw 'Headless VRCQ does not own the loopback listener'
            }
            Send-VrcqTestMessage '/avatar/change' ',s' $avatarId
        }
        Write-Output 'PASS linked headless startup without a window or WebView2 profile'
    }
    $second = Start-VrcqTestProcess ''
    if (!$second.WaitForExit(5000) -or $second.ExitCode -ne 0) { throw 'Duplicate launch failed' }
    if ($Headless -and $Loopback) { [void](Wait-VrcqElement 'Test lamp') }
    else { [void](Wait-VrcqElement 'Connect to VRChat' -Toggle) }
    Test-VrcqTitleBar
    (Wait-VrcqElement 'Settings' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    (Wait-VrcqElement 'Appearance' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    (Wait-VrcqElement 'Theme' -Menu).GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    (Wait-VrcqElement 'Dark').GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
    foreach ($option in @('Neon', 'Liquid Glass', 'Round')) {
        (Wait-VrcqElement $option -Toggle).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    }
    (Wait-VrcqElement 'General' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    [void](Wait-VrcqElement 'Mouse & key bindings')
    [void](Wait-VrcqElement 'Detect compatible avatars')
    [void](Wait-VrcqElement 'Launch with Unity')
    [void](Wait-VrcqElement 'Launch with VRChat')
    [void](Wait-VrcqElement 'With UI' -Button)
    [void](Wait-VrcqElement 'No UI' -Button)
    (Wait-VrcqElement 'Connect' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    [void](Wait-VrcqElement 'Cloud')
    [void](Wait-VrcqElement 'Hot reload' -Toggle)
    (Wait-VrcqElement 'Settings' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    (Wait-VrcqElement 'Advanced' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    [void](Wait-VrcqElement 'OSC connection')
    [void](Wait-VrcqElement 'Send port')
    [void](Wait-VrcqElement 'Manual registration')
    [void](Wait-VrcqElement 'Monitor')
    (Wait-VrcqElement 'Avatar' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    if (!$Loopback) {
        [void](Wait-VrcqElement 'Connect to VRChat' -Toggle)
        Start-Sleep -Milliseconds 500
        $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
        $afk = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'AFK')
        if ($window.FindFirst([Windows.Automation.TreeScope]::Descendants, $afk)) { throw 'Avatar controls are visible offline' }
        Write-Output 'PASS offline avatar page shows only the connection view'
    }
    (Wait-VrcqElement 'Gimmicks' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    if ($Loopback) {
        $owner = @(Get-NetUDPEndpoint -LocalAddress '127.0.0.1' -LocalPort 9001)
        if ($owner.Count -ne 1 -or $owner[0].OwningProcess -ne $process.Id) {
            throw 'VRCQ does not own the loopback listener'
        }
        $otherUdp = @(Get-NetUDPEndpoint -OwningProcess $process.Id |
            Where-Object { $_.LocalAddress -ne '127.0.0.1' -or $_.LocalPort -eq 5353 })
        $listeners = @(Get-NetTCPConnection -State Listen -OwningProcess $process.Id -ErrorAction SilentlyContinue)
        if ($otherUdp.Count -or $listeners.Count) { throw 'Unexpected network listener' }
        Write-Output 'PASS local OSC only, no multicast or HTTP listener'
        if (!$Headless) { Send-VrcqTestMessage '/avatar/change' ',s' $avatarId }
        [void](Wait-VrcqElement 'Test lamp')
        Test-VrcqAvatarPage
        [void](Wait-VrcqElement 'Test lamp')
        Send-VrcqTestMessage '/avatar/parameters/Basic/Hold' ',F'
        [void](Wait-VrcqElement 'Pick up')
        Invoke-VrcqButton (Wait-VrcqElement 'OFF' -Button)
        $from = [Net.IPEndPoint]::new([Net.IPAddress]::Loopback, 0)
        $packet = $peer.Receive([ref]$from)
        [byte[]]$expected = (ConvertTo-VrcqOscString $path) + (ConvertTo-VrcqOscString ',T')
        if ($from.Port -ne 9001 -or [BitConverter]::ToString($packet) -ne [BitConverter]::ToString($expected)) {
            throw 'Unexpected OSC packet'
        }
        Send-VrcqTestMessage '/avatar/change' ',s' 'avtr_00000000-0000-4000-8000-000000000002'
        [void](Wait-VrcqElement 'No matching controls')
        Write-Output 'PASS automatic Unity export import, Basic activation, button to local OSC receiver, avatar switch'
        Send-VrcqTestMessage '/avatar/change' ',s' $sampleId
        Send-VrcqTestMessage '/avatar/parameters/Sample/On' ',T'
        Send-VrcqTestMessage '/avatar/parameters/Sample/Action' ',i' '0'
        Send-VrcqTestMessage '/avatar/parameters/Sample/Tool' ',i' '2'
        [void](Wait-VrcqElement 'Sample' -Button)
        # Give the embedded document focus before using its toggle, as for a mouse click.
        (Wait-VrcqElement 'Raise' -Button).SetFocus()
        Start-Sleep -Milliseconds 250
        Test-VrcqSampleButton 'Raise' @(2)
        Test-VrcqSampleButton 'Use' @(4,2)
        Test-VrcqSampleButton 'Refill' @(5,2)
        # The heading has the same name as its switch.
        Test-VrcqSampleButton 'Sample' @(0) -Toggle
        Test-VrcqSampleButton 'Sample' @() -Toggle
        Start-Sleep -Milliseconds 250
        Test-VrcqSampleButton 'Use' @(3,1)
        Send-VrcqTestMessage '/avatar/change' ',s' 'avtr_00000000-0000-4000-8000-000000000003'
        [void](Wait-VrcqElement 'No matching controls')
        Test-VrcqSampleValues 'Avatar change releases' @(0)
        Write-Output 'PASS sample modifier, pulses, release and profile switch'
        Test-VrcqMcp
    }
    [void](Wait-VrcqElement 'Connect to VRChat' -Toggle)
    $config = Get-Content -LiteralPath $settings -Raw | ConvertFrom-Json
    if ($config.appearance.theme -ne 'dark' -or $config.appearance.palette -ne 'neon' -or
        $config.appearance.style -ne 'round' -or $config.appearance.effects -ne 'liquid-glass') {
        throw 'Appearance was not saved'
    }
    Write-Output 'PASS appearance saved'
    if ($config.osc -ne $Loopback.IsPresent -or $config.input) { throw 'Unexpected permissions' }
    Test-VrcqSecurityWindows
    Write-Output 'PASS no new Windows security window observed'
    Write-Output 'PASS linked launch, manual reopen, embedded WebView2 and standalone Basic profile'
    if ($Headless) {
        # While minimized, .NET and taskkill may find the hidden event window of Tao first.
        (Wait-VrcqElement 'Minimize' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        [void](Wait-VrcqFrame $false 'Minimized')
        $process.Refresh()
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(5000)) { throw 'Close failed' }
        Write-Output 'PASS close while minimized'
        $process = Start-VrcqTestProcess ''
        (Wait-VrcqElement 'Settings' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        (Wait-VrcqElement 'Appearance' -Button).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        $theme = (Wait-VrcqElement 'Theme' -Menu).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
        if ($theme.Current.Value -ne 'Dark') { throw 'Dark was not restored' }
        foreach ($option in @('Neon', 'Liquid Glass', 'Round')) {
            $choice = (Wait-VrcqElement $option -Toggle).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
            if ($choice.Current.ToggleState -ne [Windows.Automation.ToggleState]::On) { throw "$option was not restored" }
        }
        Write-Output 'PASS manual launch opens a window with headless startup selected'
    }
} finally {
    if ($peer) { $peer.Dispose() }
    if ($process -and !$process.HasExited) {
        [void]$process.CloseMainWindow()
        if (!$process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    # WebView2 can retain its profile lock briefly after the window exits.
    for ($attempt=0; $attempt -lt 12 -and (Test-Path -LiteralPath $work); $attempt++) {
        Start-Sleep -Milliseconds 500
        Remove-Item -LiteralPath $work -Force -Recurse -ErrorAction SilentlyContinue
    }
    if (Test-Path -LiteralPath $work) { Write-Warning 'WebView2 is still using the temporary profile' }
}
