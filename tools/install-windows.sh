#!/usr/bin/env bash
# Optional WSL deployment. The shortcut must launch the local GUI executable
# directly, including after WSL shuts down.
set -euo pipefail
cd "$(dirname "$0")/../build/vrcq"
sha256sum --check --status SHA256SUMS
# WSL can be set up without the Windows PATH.
PATH="$PATH:/mnt/c/Windows/System32/WindowsPowerShell/v1.0"
export VRCQ_INSTALL_SOURCE
VRCQ_INSTALL_SOURCE=$(wslpath -w "$PWD")
export WSLENV="VRCQ_INSTALL_SOURCE${WSLENV:+:$WSLENV}"
powershell.exe -NoProfile -NonInteractive -Command '
$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()
$source = $env:VRCQ_INSTALL_SOURCE
$dir = Join-Path ([Environment]::GetFolderPath("LocalApplicationData")) "Programs\VRCQ"
$exe = Join-Path $dir "VRCQ.exe"
$link = Join-Path ([Environment]::GetFolderPath("Programs")) "VRCQ.lnk"
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($link)
if ((Test-Path -LiteralPath $link) -and $shortcut.TargetPath -ne $exe) {
    throw "Another shortcut already uses $link"
}
if ((Test-Path -LiteralPath $exe) -and [Diagnostics.FileVersionInfo]::GetVersionInfo($exe).ProductName -ne "VRCQ") {
    throw "Another app already uses $exe"
}
foreach ($name in "Manifests", "examples\Studio") {
    [void][IO.Directory]::CreateDirectory((Join-Path $dir $name))
}
# Stage on the destination drive. Never stop an open app or partially overwrite it.
$stage = Join-Path $dir ([IO.Path]::GetRandomFileName())
try {
    $build = Join-Path $source "VRCQ.exe"
    [IO.File]::Copy($build, $stage)
    if ((Get-FileHash -LiteralPath $stage).Hash -ne (Get-FileHash -LiteralPath $build).Hash) {
        throw "Incomplete VRCQ copy"
    }
    if ([IO.File]::Exists($exe)) {
        [IO.File]::Replace($stage, $exe, [System.Management.Automation.Language.NullString]::Value)
    } else {
        [IO.File]::Move($stage, $exe)
    }
} finally {
    if ([IO.File]::Exists($stage)) { [IO.File]::Delete($stage) }
}
foreach ($name in "LICENSE.txt", "ThirdPartyNotices.txt") {
    [IO.File]::Copy((Join-Path $source $name), (Join-Path $dir $name), $true)
}
# Versions up to 0.0.12 installed this file.
[IO.File]::Delete((Join-Path $dir "Start.txt"))
# Install only examples listed by the current build. Keep local edits.
foreach ($line in Get-Content -LiteralPath (Join-Path $source "SHA256SUMS")) {
    if ($line -cmatch "^[0-9a-f]{64}  (examples/Studio/[A-Za-z0-9_.-]+\.json)$") {
        $destination = Join-Path $dir $Matches[1]
        if (![IO.File]::Exists($destination)) {
            [IO.File]::Copy((Join-Path $source $Matches[1]), $destination)
        }
    }
}
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $dir
$shortcut.Arguments = ""
$shortcut.IconLocation = "$exe,0"
$shortcut.WindowStyle = 1
$shortcut.Save()
$saved = $shell.CreateShortcut($link)
if ($saved.TargetPath -ne $exe -or $saved.Arguments -or $saved.WorkingDirectory -ne $dir) {
    throw "Invalid shortcut $link"
}
Write-Output "Installed $link -> $exe"
'
