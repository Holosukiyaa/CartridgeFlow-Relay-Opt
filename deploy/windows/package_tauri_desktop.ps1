$ErrorActionPreference = 'Stop'

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$DesktopDir = Join-Path $RepoRoot 'desktop'
$ReleaseDir = Join-Path $DesktopDir 'target\release'
$CargoToml = Get-Content (Join-Path $DesktopDir 'Cargo.toml') -Encoding UTF8 -Raw
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw '无法从 desktop/Cargo.toml 读取版本号'
}

$AuthorExe = Join-Path $ReleaseDir 'cf-author.exe'
$RuntimeExe = Join-Path $ReleaseDir 'cf-runtime.exe'
if (-not (Test-Path $AuthorExe) -or -not (Test-Path $RuntimeExe)) {
    throw "缺少 Release 可执行文件，请先编译 cf-author.exe 与 cf-runtime.exe：$ReleaseDir"
}

$PkgBase = Join-Path $RepoRoot 'target\release-pkg'
$StageName = "CartridgeFlow-Desktop-v$Version-windows-x64"
$StageDir = Join-Path $PkgBase $StageName
$ZipPath = Join-Path $PkgBase "$StageName.zip"

if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

Copy-Item $AuthorExe (Join-Path $StageDir 'cf-author.exe')
Copy-Item $RuntimeExe (Join-Path $StageDir 'cf-runtime.exe')

$Guide = @"
CartridgeFlow 桌面主发行版 v$Version（Windows x64 · 便携包）
==========================================================

包含程序：
- cf-author.exe   作者设计台（编辑卡带、单步试跑、导出与部署）
- cf-runtime.exe  客户运行台（管理任务、料仓挑料、模板创建）

首次启动（零配置）：
- 直接双击 cf-author.exe 或 cf-runtime.exe 即可。
- 若未检测到配置文件，程序会自动在以下可写目录创建空白工作区：
  %LOCALAPPDATA%\CartridgeFlow\workspace\author-desk\
  %LOCALAPPDATA%\CartridgeFlow\workspace\runtime-desk\

指定已有工作区：
  cf-author.exe  --config "D:\path\to\author.json"
  cf-runtime.exe --config "D:\path\to\runtime.json"

模型密钥放置位置（请勿写入仓库）：
  %LOCALAPPDATA%\CartridgeFlow\local.env
  或与 exe 同目录的 local.env

系统要求：
- Windows 10/11 x64（依赖系统内置 Microsoft Edge WebView2 Runtime）。
- 执行 Python 卡带时需本机已安装 Python 3.12+。
"@
[System.IO.File]::WriteAllText((Join-Path $StageDir '使用说明.txt'), $Guide, [System.Text.UTF8Encoding]::new($false))

$Sums = Get-ChildItem $StageDir -File | Sort-Object Name | ForEach-Object {
    $hash = (Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLowerInvariant()
    "$hash  $($_.Name)"
}
[System.IO.File]::WriteAllText((Join-Path $StageDir 'SHA256SUMS.txt'), ($Sums -join "`n") + "`n", [System.Text.UTF8Encoding]::new($false))

Compress-Archive -Path (Join-Path $StageDir '*') -DestinationPath $ZipPath -CompressionLevel Optimal
$ZipHash = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash.ToLowerInvariant()
$ZipSizeMb = [Math]::Round((Get-Item $ZipPath).Length / 1MB, 2)
Write-Output "PACKAGED: $ZipPath ($ZipSizeMb MB)"
Write-Output "SHA256:   $ZipHash"
