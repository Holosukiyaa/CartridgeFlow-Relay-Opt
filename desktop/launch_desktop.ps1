param(
    [ValidateSet("author", "runtime")]
    [string]$Role = "runtime",
    [ValidateSet("release", "debug")]
    [string]$Profile = "release",
    [string]$DemoDir = (Join-Path ([IO.Path]::GetTempPath()) "cf-relay-desktop-demo")
)

$ErrorActionPreference = "Stop"
$env:PATH = "C:\Users\Holo\.cargo\bin;$env:PATH"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$TargetDir = Join-Path ([IO.Path]::GetTempPath()) "cf-relay-obs-target-msvc"
$env:CARGO_TARGET_DIR = $TargetDir
$CargoProfileArgs = if ($Profile -eq "release") { @("--release") } else { @() }

$CoreExe = Join-Path $TargetDir "$Profile\cartridgeflow-relay.exe"
if (-not (Test-Path $CoreExe)) {
    Write-Host "正在编译核心引擎 ($Profile)..."
    Push-Location $RepoRoot
    cargo +stable-x86_64-pc-windows-msvc build --offline --locked @CargoProfileArgs
    Pop-Location
}

if (-not (Test-Path (Join-Path $DemoDir "$Role.json"))) {
    if (Test-Path $DemoDir) { Remove-Item -Recurse -Force $DemoDir }
    Write-Host "正在一键准备印刷报价演示目录：$DemoDir"
    Push-Location $RepoRoot
    & $CoreExe prepare-demo $DemoDir
    Pop-Location
}

$BinName = if ($Role -eq "author") { "relay-author.exe" } else { "relay-runtime.exe" }
$DesktopExe = Join-Path $TargetDir "$Profile\$BinName"
if (-not (Test-Path $DesktopExe)) {
    Write-Host "正在编译 $BinName ($Profile)..."
    Push-Location $PSScriptRoot
    $env:TAURI_CONFIG = Get-Content -Raw -Encoding UTF8 (Join-Path $PSScriptRoot "tauri.$Role.conf.json")
    cargo +stable-x86_64-pc-windows-msvc build --offline --locked @CargoProfileArgs --features $Role --bin ($BinName -replace '\.exe$','')
    Pop-Location
}

$ConfigFile = Join-Path $DemoDir "$Role.json"
Write-Host "正在启动 $BinName --config $ConfigFile"
& $DesktopExe --config $ConfigFile
