# powershell -ExecutionPolicy Bypass -File ./dump-data.ps1

$factorioInstallDir = "C:\Program Files\Factorio"
$factorioDataDir = Join-Path $env:APPDATA "Factorio"

$factorioExe = Join-Path $factorioInstallDir "bin\x64\Factorio.exe"
$localOutput = Join-Path $PSScriptRoot "script-output"
$scriptOutput = Join-Path $factorioDataDir "script-output"

# For convenience, recreate a junction to the script output directory if it doesn't exist.
(Get-Item $localOutput).Delete()
New-Item -ItemType Junction -Path $localOutput -Target $scriptOutput | Out-Null

Start-Process `
    -FilePath $factorioExe `
    -ArgumentList "--dump-data" `
    -Wait `
    -NoNewWindow
