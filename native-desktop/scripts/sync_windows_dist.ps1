param(
    [string]$TargetReleaseDir = "$env:TEMP\cf-relay-native-gpui-target\release",
    [string]$RepoDistDir = "C:\Users\Holo\WorkSpace\Code\CF-Relay-Opt\native-desktop\dist\windows",
    [string]$UserInstallDir = "$env:LOCALAPPDATA\CartridgeFlow\bin"
)

$ErrorActionPreference = "Stop"

foreach ($name in @("cf-runtime-native.exe", "cf-author-native.exe")) {
    $src = Join-Path $TargetReleaseDir $name
    if (-not (Test-Path $src)) {
        throw "未找到编译产物: $src，请先执行 cargo build --release --bins -j 1"
    }
}

New-Item -ItemType Directory -Force -Path $RepoDistDir | Out-Null
New-Item -ItemType Directory -Force -Path $UserInstallDir | Out-Null

foreach ($name in @("cf-runtime-native.exe", "cf-author-native.exe")) {
    $src = Join-Path $TargetReleaseDir $name
    $dstRepo = Join-Path $RepoDistDir $name
    $dstUser = Join-Path $UserInstallDir $name
    Copy-Item -Force $src $dstRepo
    Copy-Item -Force $src $dstUser
    Unblock-File -Path $dstUser -ErrorAction SilentlyContinue
}

Write-Host "[OK] 已同步至归档目录: $RepoDistDir"
Write-Host "[OK] 已安装至标准 Medium 完整性启动目录: $UserInstallDir"

$repoAcl = (icacls (Join-Path $RepoDistDir "cf-author-native.exe")) -join "`n"
$userAcl = (icacls (Join-Path $UserInstallDir "cf-author-native.exe")) -join "`n"
if ($repoAcl -match "Low Mandatory Level") {
    Write-Host "[WARN] 归档目录 $RepoDistDir 继承了父目录的 Low Mandatory Level 标签，直接双击可能会被 Windows 降权导致 os error 5；日常启动请使用 $UserInstallDir 下的 EXE。"
}
if ($userAcl -match "Low Mandatory Level") {
    Write-Host "[WARN] 启动目录 $UserInstallDir 存在 Low Mandatory Level 标签，请检查目录权限。"
} else {
    Write-Host "[OK] 启动目录完整性正常（未继承 Low Mandatory Level），可直接双击启动。"
}

Get-Item (Join-Path $UserInstallDir "cf-*.exe") | Select-Object Name, Length, LastWriteTime
