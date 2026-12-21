param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\CartridgeFlow",
    [switch]$RemoveUserData
)

$ErrorActionPreference = "SilentlyContinue"
Write-Host "=== 卸载 CartridgeFlow 桌面套件 ===" -ForegroundColor Yellow

Get-Process -Name "cf-runtime-native","cf-author-native" | Stop-Process -Force
Start-Sleep -Milliseconds 350

# 清理快捷方式
$desktop = [Environment]::GetFolderPath("Desktop")
Remove-Item -Force (Join-Path $desktop "CartridgeFlow 客户运行台.lnk")
Remove-Item -Force (Join-Path $desktop "CartridgeFlow 作者设计台.lnk")
Remove-Item -Recurse -Force (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\CartridgeFlow")

# 清理 .cfcard 关联、开机自启与卸载项
Remove-Item -Recurse -Force "HKCU:\Software\Classes\.cfcard"
Remove-Item -Recurse -Force "HKCU:\Software\Classes\CartridgeFlow.CardPackage"
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "CartridgeFlowRuntime"
Remove-Item -Recurse -Force "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CartridgeFlow"

# 删除程序目录（保留 %LOCALAPPDATA%\CartridgeFlow 用户工作区数据，除非显式传入 -RemoveUserData）
if (Test-Path $InstallDir) {
    Remove-Item -Recurse -Force $InstallDir
}
if ($RemoveUserData) {
    $userData = Join-Path $env:LOCALAPPDATA "CartridgeFlow"
    if (Test-Path $userData) {
        Remove-Item -Recurse -Force $userData
    }
}

Write-Host "[OK] CartridgeFlow 已卸载完成（你的卡带与运行记录默认保留在 $env:LOCALAPPDATA\CartridgeFlow）。" -ForegroundColor Green
