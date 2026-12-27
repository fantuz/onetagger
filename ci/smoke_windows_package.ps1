param(
    [Parameter(Mandatory)] [string] $Dist,
    [Parameter(Mandatory)] [string] $Version
)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP) {
    throw 'The installer smoke test requires a disposable Windows runner.'
}

$portable = Join-Path $Dist 'OneTagger-windows.exe'
$cli = Join-Path $Dist 'OneTagger-windows-cli.exe'
$setup = Join-Path $Dist 'OneTagger-windows-setup.exe'
foreach ($file in @($portable, $cli, $setup)) {
    $peVersion = (Get-Item $file).VersionInfo
    $actual = "$($peVersion.FileMajorPart).$($peVersion.FileMinorPart).$($peVersion.FileBuildPart).$($peVersion.FilePrivatePart)"
    if ($actual -ne "$Version.0") { throw "$file has file version $actual, expected $Version.0" }
}

$cliVersion = & $cli --version
if ($LASTEXITCODE -ne 0 -or $cliVersion -ne "onetagger-cli $Version") {
    throw "Unexpected CLI version output: $cliVersion"
}

$directory = Join-Path $env:RUNNER_TEMP "onetagger installer smoke $PID"
$clock = [Diagnostics.Stopwatch]::StartNew()
$installer = Start-Process -FilePath $setup -ArgumentList '/S', "/D=$directory" -Wait -PassThru
$clock.Stop()
if ($installer.ExitCode -ne 0) { throw "Installer exited with $($installer.ExitCode)" }

$installed = Join-Path $directory 'onetagger.exe'
$portableHash = (Get-FileHash $portable).Hash
if ((Get-FileHash $installed).Hash -ne $portableHash) {
    throw 'Installed desktop executable differs from the portable executable.'
}

$keep = Join-Path $directory 'keep-me.txt'
Set-Content -LiteralPath $keep -Value 'unrelated file'
$lock = [IO.File]::Open($installed, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
try {
    $blocked = Start-Process -FilePath $setup -ArgumentList '/S', "/D=$directory" -Wait -PassThru
    if ($blocked.ExitCode -ne 2) { throw "Expected a blocked overwrite (exit 2), got $($blocked.ExitCode)" }
} finally {
    $lock.Dispose()
}
if ((Get-FileHash $installed).Hash -ne $portableHash) {
    throw 'The blocked upgrade changed the original desktop executable.'
}
$upgrade = Start-Process -FilePath $setup -ArgumentList '/S', "/D=$directory" -Wait -PassThru
if ($upgrade.ExitCode -ne 0 -or (Get-FileHash $installed).Hash -ne $portableHash) {
    throw "Expected a clean upgrade after releasing the lock; Setup exit: $($upgrade.ExitCode)."
}
# Exercise the installed desktop app from the same entry point as users.
# The Playwright Chromium run uses a web server and does not cover this shortcut or WebView2.
$shortcuts = @(
    [Environment]::GetFolderPath('Programs')
    [Environment]::GetFolderPath('CommonPrograms')
) | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'OneTagger\One Tagger.lnk' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -Unique
if (@($shortcuts).Count -ne 1) { throw "Expected exactly one OneTagger Start Menu shortcut; found $(@($shortcuts).Count)." }
$shortcut = @($shortcuts)[0]
$wsh = New-Object -ComObject WScript.Shell
$target = $wsh.CreateShortcut($shortcut).TargetPath
if ($target -ne $installed) { throw "Start Menu shortcut points to '$target' instead of '$installed'." }

function Get-InstalledOneTagger {
    Get-Process -Name 'onetagger' -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $installed }
}

if (Get-InstalledOneTagger) { throw 'Unexpected pre-existing installed OneTagger process.' }
try {
    Start-Process -FilePath $shortcut
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        $windows = @(Get-InstalledOneTagger | Where-Object {
            $_.MainWindowHandle -ne [IntPtr]::Zero -and $_.Responding
        })
        if ($windows.Count -gt 0) { break }
        Start-Sleep -Milliseconds 250
    } while ($deadline.Elapsed.TotalSeconds -lt 45)
    if ($windows.Count -eq 0) { throw 'The Start Menu shortcut did not open a responsive installed window within 45 seconds.' }
    Write-Output "Installed OneTagger opened via Start Menu (PID $($windows[0].Id))."
} finally {
    # The test launched this exact executable from a unique disposable directory.
    foreach ($application in @(Get-InstalledOneTagger)) {
        if ($application.CloseMainWindow() -and $application.WaitForExit(5000)) { continue }
        if (-not $application.HasExited) {
            $application.Kill()
            if (-not $application.WaitForExit(5000)) { throw 'Test app did not stop for uninstall.' }
        }
    }
}

$uninstaller = Start-Process -FilePath (Join-Path $directory 'Uninstall.exe') -ArgumentList '/S' -Wait -PassThru
if ($uninstaller.ExitCode -ne 0 -or (Test-Path $installed)) { throw 'Silent uninstall failed' }
if (Test-Path -LiteralPath $shortcut) { throw 'Uninstall left the Start Menu shortcut.' }
if (-not (Test-Path -LiteralPath $keep)) { throw 'Uninstall removed an unrelated file.' }

$bytes = (Get-Item $setup).Length
Write-Output "Windows $Version packaging verified. Installer: $bytes bytes. Silent install: $($clock.Elapsed.TotalSeconds) s."
