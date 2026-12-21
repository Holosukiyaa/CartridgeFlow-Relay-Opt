<#
.SYNOPSIS
一键拉起 CartridgeFlow 纯 Rust GPUI 原生双端（客户运行台 + 作者设计台）。
#>
param(
    [string]$RuntimeConfig = "",
    [string]$AuthorConfig = "",
    [string]$OpenInstance = "",
    [ValidateSet("both", "runtime", "author")]
    [string]$Mode = "both"
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$hasExplicitRuntimeCfg = $PSBoundParameters.ContainsKey("RuntimeConfig")
$hasExplicitAuthorCfg = $PSBoundParameters.ContainsKey("AuthorConfig")
if (-not $hasExplicitRuntimeCfg) {
    $RuntimeConfig = Join-Path $repoRoot "target\live-runtime\runtime.json"
}
if (-not $hasExplicitAuthorCfg) {
    $AuthorConfig = Join-Path $env:LOCALAPPDATA "Temp\cf-relay-opt-live\author-desk\author.json"
}

$candidates = @(
    (Join-Path $repoRoot "native-desktop\dist\windows"),
    (Join-Path ([IO.Path]::GetTempPath()) "cf-relay-native-gpui-target\release"),
    (Join-Path $repoRoot "native-desktop\target\release"),
    (Join-Path $env:LOCALAPPDATA "CartridgeFlow\bin"),
    (Join-Path $env:LOCALAPPDATA "Programs\CartridgeFlow")
)

function Find-NativeExe([string]$name) {
    foreach ($dir in $candidates) {
        $p = Join-Path $dir $name
        if (Test-Path $p) { return $p }
    }
    throw "未找到原生可执行文件 $name，请先在 native-desktop 目录执行 cargo build --release --bins。"
}

if ($Mode -eq "both" -or $Mode -eq "runtime") {
    $rtExe = Find-NativeExe "cf-runtime-native.exe"
    $rtArgs = @()
    if ($RuntimeConfig -and (Test-Path $RuntimeConfig)) {
        $rtArgs += @("--config", $RuntimeConfig)
    } elseif ($hasExplicitRuntimeCfg) {
        throw "指定的运行台配置文件不存在：$RuntimeConfig"
    } else {
        Write-Host "[INFO] 未检测到默认实盘配置 $RuntimeConfig，将以零参数模式启动并由应用自动初始化 %LOCALAPPDATA%\CartridgeFlow\workspace\。"
    }
    if ($OpenInstance) { $rtArgs += @("--open-instance", $OpenInstance) }
    if ($rtArgs.Count -gt 0) {
        Start-Process -FilePath $rtExe -ArgumentList $rtArgs
    } else {
        Start-Process -FilePath $rtExe
    }
    Write-Host "[OK] 已启动原生客户运行台: $rtExe"
}

if ($Mode -eq "both" -or $Mode -eq "author") {
    $auExe = Find-NativeExe "cf-author-native.exe"
    $auArgs = @()
    if ($AuthorConfig -and (Test-Path $AuthorConfig)) {
        $auArgs += @("--config", $AuthorConfig)
    } elseif ($hasExplicitAuthorCfg) {
        throw "指定的设计台配置文件不存在：$AuthorConfig"
    } else {
        Write-Host "[INFO] 未检测到默认实盘配置 $AuthorConfig，将以零参数模式启动并由应用自动初始化 %LOCALAPPDATA%\CartridgeFlow\workspace\。"
    }
    if ($auArgs.Count -gt 0) {
        Start-Process -FilePath $auExe -ArgumentList $auArgs
    } else {
        Start-Process -FilePath $auExe
    }
    Write-Host "[OK] 已启动原生作者设计台（方案 B）: $auExe"
}
