param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "release",
    [string]$TargetDir = (Join-Path ([IO.Path]::GetTempPath()) "cf-relay-opt-desktop-target-msvc"),
    [switch]$Offline
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$DesktopDir = Join-Path $RepoRoot "desktop"

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:PATH = "$CargoBin;$env:PATH"
}
$env:CARGO_TARGET_DIR = $TargetDir

$CommonArgs = @("+stable-x86_64-pc-windows-msvc", "build", "--locked")
if ($Offline) { $CommonArgs += "--offline" }
if ($Profile -eq "release") { $CommonArgs += "--release" }

Write-Host "==> [1/3] 编译核心引擎 cartridgeflow-relay.exe ($Profile)..." -ForegroundColor Cyan
Push-Location $RepoRoot
try {
    & cargo @CommonArgs
    if ($LASTEXITCODE -ne 0) { throw "核心引擎编译失败" }
} finally {
    Pop-Location
}

Write-Host "==> [2/3] 编译 Windows 作者开发台 relay-author.exe ($Profile)..." -ForegroundColor Cyan
Push-Location $DesktopDir
try {
    $env:TAURI_CONFIG = Get-Content -Raw -Encoding UTF8 (Join-Path $DesktopDir "tauri.author.conf.json")
    & cargo @CommonArgs --features author --bin relay-author
    if ($LASTEXITCODE -ne 0) { throw "作者开发台编译失败" }

    Write-Host "==> [3/3] 编译 Windows 客户运行台 relay-runtime.exe ($Profile)..." -ForegroundColor Cyan
    $env:TAURI_CONFIG = Get-Content -Raw -Encoding UTF8 (Join-Path $DesktopDir "tauri.runtime.conf.json")
    & cargo @CommonArgs --features runtime --bin relay-runtime
    if ($LASTEXITCODE -ne 0) { throw "客户运行台编译失败" }
} finally {
    Pop-Location
}

$OutDir = Join-Path $TargetDir $Profile
Write-Host ""
Write-Host "Windows 运行台三件套编译完成：$OutDir" -ForegroundColor Green
Get-ChildItem $OutDir -Filter "*.exe" | Where-Object { $_.Name -in @("cartridgeflow-relay.exe","relay-author.exe","relay-runtime.exe") } |
    Select-Object Name, @{N="SizeMB";E={[math]::Round($_.Length/1MB,2)}}, LastWriteTime | Format-Table -AutoSize
