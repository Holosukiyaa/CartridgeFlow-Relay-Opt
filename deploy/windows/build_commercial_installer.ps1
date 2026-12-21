param(
    [switch]$SkipBuild,
    [string]$Version = "1.0.0-beta.1"
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$NativeDir = Join-Path $RepoRoot "native-desktop"
$TargetDir = Join-Path $env:TEMP "cf-relay-native-gpui-target"
$StageDir = Join-Path $NativeDir "dist\windows-release"
$InstOutDir = Join-Path $NativeDir "dist\installer"

if (-not $SkipBuild) {
    Write-Host "[1/4] 编译 Windows --release 双端原生程序..." -ForegroundColor Cyan
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    $env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc"
    $env:CARGO_TARGET_DIR = $TargetDir
    Push-Location $NativeDir
    try {
        cargo build --release --bins -j 1
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release 失败 (exit $LASTEXITCODE)" }
    } finally {
        Pop-Location
    }
}

Write-Host "[2/4] 组装商业交付目录 $StageDir..." -ForegroundColor Cyan
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "icons") | Out-Null
New-Item -ItemType Directory -Force -Path $InstOutDir | Out-Null

$relBinDir = Join-Path $TargetDir "release"
foreach ($bin in @("cf-runtime-native.exe", "cf-author-native.exe")) {
    $p = Join-Path $relBinDir $bin
    if (-not (Test-Path $p)) { throw "未找到编译产物：$p" }
    Copy-Item -Force $p (Join-Path $StageDir $bin)
}
Copy-Item -Force (Join-Path $NativeDir "assets\icons\cf-runtime.ico") (Join-Path $StageDir "icons\cf-runtime.ico")
Copy-Item -Force (Join-Path $NativeDir "assets\icons\cf-author.ico") (Join-Path $StageDir "icons\cf-author.ico")
Copy-Item -Force (Join-Path $PSScriptRoot "installer\Install-CartridgeFlow.ps1") (Join-Path $StageDir "Install-CartridgeFlow.ps1")
Copy-Item -Force (Join-Path $PSScriptRoot "installer\Uninstall-CartridgeFlow.ps1") (Join-Path $StageDir "Uninstall-CartridgeFlow.ps1")

# 生成买家双击即装的引导批处理入口
$batBody = @"
@echo off
chcp 65001 >nul
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Install-CartridgeFlow.ps1" -LaunchAfterInstall
pause
"@
[System.IO.File]::WriteAllText((Join-Path $StageDir "一键安装-CartridgeFlow.bat"), $batBody, [System.Text.Encoding]::UTF8)

Write-Host "[3/4] 打包标准便携安装 ZIP..." -ForegroundColor Cyan
$zipPath = Join-Path $InstOutDir "CartridgeFlow-$Version-Windows-x64.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $zipPath -CompressionLevel Optimal
Write-Host "[OK] 便携安装 ZIP：$zipPath ($([math]::Round((Get-Item $zipPath).Length/1MB, 1)) MB)" -ForegroundColor Green

Write-Host "[4/4] 检查 Inno Setup (ISCC.exe) 生成单文件 Setup EXE..." -ForegroundColor Cyan
$iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $iscc) {
    $iscc = Get-ChildItem "C:\Program Files (x86)\Inno Setup*\ISCC.exe","C:\Program Files\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
}
if ($iscc) {
    $issPath = Join-Path $PSScriptRoot "installer\CartridgeFlow.iss"
    & $iscc $issPath
    if ($LASTEXITCODE -ne 0) { throw "ISCC 编译失败 (exit $LASTEXITCODE)" }
    Write-Host "[OK] 已生成单文件 Windows 安装器：$InstOutDir\CartridgeFlow-Setup-$Version-x64.exe" -ForegroundColor Green
} else {
    Write-Host "[INFO] 未检测到 Inno Setup (ISCC.exe)，已产出完整 CartridgeFlow.iss 脚本与免依赖一键安装 ZIP（安装 Inno Setup 6 后重跑即可生成单文件 Setup EXE）。" -ForegroundColor Yellow
}
