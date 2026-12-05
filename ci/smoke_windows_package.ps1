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
$uninstaller = Start-Process -FilePath (Join-Path $directory 'Uninstall.exe') -ArgumentList '/S' -Wait -PassThru
if ($uninstaller.ExitCode -ne 0 -or (Test-Path $installed)) { throw 'Silent uninstall failed' }
if (-not (Test-Path -LiteralPath $keep)) { throw 'Uninstall removed an unrelated file.' }

$bytes = (Get-Item $setup).Length
Write-Output "Windows $Version packaging verified. Installer: $bytes bytes. Silent install: $($clock.Elapsed.TotalSeconds) s."
