param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\CartridgeFlow",
    [switch]$NoDesktopShortcuts,
    [switch]$AutoStart,
    [switch]$LaunchAfterInstall
)

$ErrorActionPreference = "Stop"
$AppVersion = "1.0.0-beta.1"
$SrcDir = Split-Path -Parent $MyInvocation.MyCommand.Path

Write-Host "=== CartridgeFlow v$AppVersion Windows 安装程序 ===" -ForegroundColor Cyan

# 1. 停止正在运行的旧实例
Get-Process -Name "cf-runtime-native","cf-author-native" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 350

# 2. 复制程序主体、图标与卸载脚本至 %LOCALAPPDATA%\Programs\CartridgeFlow（天然 Medium 完整性，免 UAC）
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $InstallDir "icons") | Out-Null

foreach ($bin in @("cf-runtime-native.exe", "cf-author-native.exe")) {
    $srcBin = Join-Path $SrcDir $bin
    if (-not (Test-Path $srcBin)) {
        throw "安装包缺少必要文件：$srcBin"
    }
    Copy-Item -Force $srcBin (Join-Path $InstallDir $bin)
}
foreach ($ico in @("cf-runtime.ico", "cf-author.ico")) {
    $srcIco = Join-Path $SrcDir "icons\$ico"
    if (Test-Path $srcIco) {
        Copy-Item -Force $srcIco (Join-Path $InstallDir "icons\$ico")
    }
}
$starterSrc = Join-Path $SrcDir "starter-cards"
if (Test-Path $starterSrc) {
    Copy-Item -Recurse -Force $starterSrc (Join-Path $InstallDir "starter-cards")
}
$uninstSrc = Join-Path $SrcDir "Uninstall-CartridgeFlow.ps1"
if (Test-Path $uninstSrc) {
    Copy-Item -Force $uninstSrc (Join-Path $InstallDir "Uninstall-CartridgeFlow.ps1")
}

$rtExe = Join-Path $InstallDir "cf-runtime-native.exe"
$auExe = Join-Path $InstallDir "cf-author-native.exe"
$rtIco = Join-Path $InstallDir "icons\cf-runtime.ico"
$auIco = Join-Path $InstallDir "icons\cf-author.ico"

# 3. 创建开始菜单与桌面快捷方式
$shell = New-Object -ComObject WScript.Shell
$startMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\CartridgeFlow"
New-Item -ItemType Directory -Force -Path $startMenuDir | Out-Null

function New-AppShortcut([string]$LnkPath, [string]$TargetPath, [string]$IconPath, [string]$Desc) {
    $sc = $shell.CreateShortcut($LnkPath)
    $sc.TargetPath = $TargetPath
    $sc.WorkingDirectory = $InstallDir
    if (Test-Path $IconPath) { $sc.IconLocation = "$IconPath,0" }
    $sc.Description = $Desc
    $sc.Save()
}

New-AppShortcut (Join-Path $startMenuDir "CartridgeFlow 客户运行台.lnk") $rtExe $rtIco "CartridgeFlow 客户运行台（24h 自动值班产线）"
New-AppShortcut (Join-Path $startMenuDir "CartridgeFlow 作者设计台.lnk") $auExe $auIco "CartridgeFlow 作者设计台（可视化编排与企业规范体检）"

if (-not $NoDesktopShortcuts) {
    $desktop = [Environment]::GetFolderPath("Desktop")
    New-AppShortcut (Join-Path $desktop "CartridgeFlow 客户运行台.lnk") $rtExe $rtIco "CartridgeFlow 客户运行台"
    New-AppShortcut (Join-Path $desktop "CartridgeFlow 作者设计台.lnk") $auExe $auIco "CartridgeFlow 作者设计台"
}

# 4. 注册 .cfcard 单文件卡带包双击关联（HKCU，免管理员权限）
New-Item -Path "HKCU:\Software\Classes\.cfcard" -Force | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Classes\.cfcard" -Name "(Default)" -Value "CartridgeFlow.CardPackage"
New-Item -Path "HKCU:\Software\Classes\CartridgeFlow.CardPackage\DefaultIcon" -Force | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Classes\CartridgeFlow.CardPackage" -Name "(Default)" -Value "CartridgeFlow 卡带交付包"
Set-ItemProperty -Path "HKCU:\Software\Classes\CartridgeFlow.CardPackage\DefaultIcon" -Name "(Default)" -Value "$auIco,0"
New-Item -Path "HKCU:\Software\Classes\CartridgeFlow.CardPackage\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Classes\CartridgeFlow.CardPackage\shell\open\command" -Name "(Default)" -Value "`"$rtExe`" --import `"%1`""

# 5. 注册 Windows「应用与功能」标准卸载项
$uninstKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CartridgeFlow"
New-Item -Path $uninstKey -Force | Out-Null
$uninstScript = Join-Path $InstallDir "Uninstall-CartridgeFlow.ps1"
Set-ItemProperty -Path $uninstKey -Name "DisplayName" -Value "CartridgeFlow 桌面套件"
Set-ItemProperty -Path $uninstKey -Name "DisplayVersion" -Value $AppVersion
Set-ItemProperty -Path $uninstKey -Name "Publisher" -Value "CartridgeFlow Studio"
Set-ItemProperty -Path $uninstKey -Name "DisplayIcon" -Value "$rtExe,0"
Set-ItemProperty -Path $uninstKey -Name "InstallLocation" -Value $InstallDir
Set-ItemProperty -Path $uninstKey -Name "UninstallString" -Value "powershell.exe -ExecutionPolicy Bypass -File `"$uninstScript`""
Set-ItemProperty -Path $uninstKey -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $uninstKey -Name "NoRepair" -Value 1 -Type DWord

if ($AutoStart) {
    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "CartridgeFlowRuntime" -Value "`"$rtExe`""
}

Write-Host "[OK] 安装完成！安装目录：$InstallDir" -ForegroundColor Green
Write-Host "[OK] 已创建桌面/开始菜单快捷方式、注册 .cfcard 双击关联及 Windows 标准卸载项。" -ForegroundColor Green

if ($LaunchAfterInstall) {
    Start-Process -FilePath $rtExe
}
