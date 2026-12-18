param(
    [ValidateSet("both", "author", "runtime")]
    [string]$Role = "both",
    [ValidateSet("debug", "release")]
    [string]$Profile = "debug",
    [string]$TargetDir = (Join-Path ([IO.Path]::GetTempPath()) "cf-relay-opt-desktop-target-msvc"),
    [string]$WorkDir = (Join-Path $env:LOCALAPPDATA "CartridgeFlow-Relay\windows-desk"),
    [string]$PythonExe = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$BinDir = Join-Path $TargetDir $Profile

$CoreExe = Join-Path $BinDir "cartridgeflow-relay.exe"
$AuthorExe = Join-Path $BinDir "relay-author.exe"
$RuntimeExe = Join-Path $BinDir "relay-runtime.exe"

if (-not (Test-Path $CoreExe) -or -not (Test-Path $AuthorExe) -or -not (Test-Path $RuntimeExe)) {
    Write-Host "未检测到完整 Windows 二进制，自动调用 build_windows_desks.ps1 编译..." -ForegroundColor Yellow
    & (Join-Path $PSScriptRoot "build_windows_desks.ps1") -Profile $Profile -TargetDir $TargetDir
}

if (-not $PythonExe) {
    $pyCmd = Get-Command python -ErrorAction SilentlyContinue
    if (-not $pyCmd) { throw "未找到 python，请先安装 Python 3.12+ 或通过 -PythonExe 指定路径。" }
    $PythonExe = $pyCmd.Source
}

$CardsDir = Join-Path $WorkDir "cards"
New-Item -ItemType Directory -Force -Path $CardsDir | Out-Null

# 同步仓库中的旗舰卡带到工作目录（仅同步声明的源码，不覆盖运行态数据库）
$Manifest = Get-Content -Raw -Encoding UTF8 (Join-Path $PSScriptRoot "templates\desk_cards.manifest.json") | ConvertFrom-Json
$PackagesRoot = Join-Path $RepoRoot "examples\packages"
$ValidatedCards = @()

foreach ($card in $Manifest.cards) {
    $srcPkg = Join-Path $PackagesRoot $card.id
    $dstPkg = Join-Path $CardsDir $card.id
    if (-not (Test-Path $srcPkg)) { continue }
    New-Item -ItemType Directory -Force -Path $dstPkg | Out-Null

    $pkgManifestPath = Join-Path $srcPkg "manifest.json"
    if (Test-Path $pkgManifestPath) {
        $pm = Get-Content -Raw -Encoding UTF8 $pkgManifestPath | ConvertFrom-Json
        $files = @($pm.files) + @("manifest.json") | Select-Object -Unique
        foreach ($rel in $files) {
            $s = Join-Path $srcPkg $rel
            $d = Join-Path $dstPkg $rel
            if (Test-Path $s) {
                New-Item -ItemType Directory -Force -Path (Split-Path -Parent $d) | Out-Null
                Copy-Item -Force $s $d
            }
        }
    }

    $cardJsonPath = Join-Path $dstPkg "card.json"
    $valRaw = & $CoreExe validate $cardJsonPath
    if ($LASTEXITCODE -ne 0) { throw "卡带校验失败：$($card.id)" }
    $valObj = $valRaw | ConvertFrom-Json
    $card | Add-Member -NotePropertyName "digest" -NotePropertyValue $valObj.digest -Force
    $ValidatedCards += $card
}

# 生成本机 bindings.json
$BindingsPath = Join-Path $WorkDir "bindings.json"
$bindRaw = Get-Content -Raw -Encoding UTF8 (Join-Path $PSScriptRoot "templates\bindings.template.json")
$bindRaw = $bindRaw.Replace("{{PYTHON_EXE}}", ($PythonExe -replace '\\', '\\')).Replace("{{CARDS_DIR}}", ($CardsDir -replace '\\', '\\'))
[IO.File]::WriteAllText($BindingsPath, $bindRaw, (New-Object System.Text.UTF8Encoding($false)))

# 生成 author.json 与 runtime.json
$AuthorCfg = Join-Path $WorkDir "author.json"
$RuntimeCfg = Join-Path $WorkDir "runtime.json"
$DeskObj = @{
    bindings = $BindingsPath
    cards = $ValidatedCards
    runs_root = (Join-Path $WorkDir "runs")
    packages_dir = $CardsDir
}
$DeskJson = $DeskObj | ConvertTo-Json -Depth 16
[IO.File]::WriteAllText($AuthorCfg, $DeskJson, (New-Object System.Text.UTF8Encoding($false)))
[IO.File]::WriteAllText($RuntimeCfg, $DeskJson, (New-Object System.Text.UTF8Encoding($false)))

if ($Role -in @("both", "author")) {
    Write-Host "==> 启动 Windows 作者开发台：$AuthorExe --config $AuthorCfg" -ForegroundColor Green
    Start-Process -FilePath $AuthorExe -ArgumentList @("--config", $AuthorCfg)
}
if ($Role -in @("both", "runtime")) {
    Write-Host "==> 启动 Windows 客户运行台：$RuntimeExe --config $RuntimeCfg" -ForegroundColor Green
    Start-Process -FilePath $RuntimeExe -ArgumentList @("--config", $RuntimeCfg)
}
