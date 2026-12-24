<#
.SYNOPSIS
  CartridgeFlow-Relay 本机一键热部署 / 同步到香港 VPS 脚本（PowerShell 5.1+）

.EXAMPLE
  .\deploy\linux\sync_vps.ps1 -Status
  .\deploy\linux\sync_vps.ps1 -Ui
  .\deploy\linux\sync_vps.ps1 -Card news-harvester -Note "新增信源与权重调整"
  .\deploy\linux\sync_vps.ps1 -Rollback news-harvester
  .\deploy\linux\sync_vps.ps1 -Backend
  .\deploy\linux\sync_vps.ps1 -All
#>
[CmdletBinding()]
param(
  [switch]$Ui,
  [string]$Card = "",
  [string]$Note = "",
  [switch]$Backend,
  [switch]$All,
  [switch]$Status,
  [string]$Rollback = "",
  [string]$SshHost = "cf-vps"
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$ApplyScriptLocal = Join-Path $PSScriptRoot "vps_apply_update.sh"

if (-not ($Ui -or $Card -or $Backend -or $All -or $Status -or $Rollback)) {
  Write-Host "用法示例：" -ForegroundColor Cyan
  Write-Host "  .\deploy\linux\sync_vps.ps1 -Status                         # 查看线上容器、实例与版本槽"
  Write-Host "  .\deploy\linux\sync_vps.ps1 -Ui                             # 0停机热换 Calm Studio 前端 UI"
  Write-Host "  .\deploy\linux\sync_vps.ps1 -Card news-harvester -Note '...'# 0停机热部署卡带到版本槽"
  Write-Host "  .\deploy\linux\sync_vps.ps1 -Rollback news-harvester        # 一键回滚卡带到上一稳定版"
  Write-Host "  .\deploy\linux\sync_vps.ps1 -Backend                        # 增量重编 Rust 底座并平滑重启"
  Write-Host "  .\deploy\linux\sync_vps.ps1 -All                            # 全量同步（后端 + 前端）"
  exit 0
}

function Invoke-VpsBash {
  param([string]$ScriptText)
  $ScriptText | ssh -o BatchMode=yes $SshHost "tr -d '\r' | bash -s"
  if ($LASTEXITCODE -ne 0) {
    throw "VPS 命令执行失败（exit=$LASTEXITCODE）"
  }
}

function Sync-ApplyHelper {
  $b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($ApplyScriptLocal))
  $b64 | ssh -o BatchMode=yes $SshHost "mkdir -p /srv/cf-relay/bin && tr -d '\r\n' | base64 -d | tr -d '\r' > /srv/cf-relay/bin/vps_apply_update.sh && chmod 0755 /srv/cf-relay/bin/vps_apply_update.sh"
  if ($LASTEXITCODE -ne 0) {
    throw "同步远端部署辅助脚本失败"
  }
}

function Send-TarGzToVps {
  param(
    [string]$PythonPackScript,
    [string]$RemoteCommand
  )
  $b64 = $PythonPackScript | python -
  if ($LASTEXITCODE -ne 0) {
    throw "本地打包失败"
  }
  $b64 | ssh -o BatchMode=yes $SshHost $RemoteCommand
  if ($LASTEXITCODE -ne 0) {
    throw "远端执行失败（exit=$LASTEXITCODE）"
  }
}

Sync-ApplyHelper

if ($Status) {
  Invoke-VpsBash "/srv/cf-relay/bin/vps_apply_update.sh --status"
  exit 0
}

if ($Rollback) {
  Write-Host ">>> 回滚卡带 ${Rollback} 到上一稳定版本槽..." -ForegroundColor Yellow
  Invoke-VpsBash "/usr/local/bin/cf-ctl rollback '$Rollback' && /usr/local/bin/cf-ctl releases '$Rollback'"
  exit 0
}

if ($All) {
  $Backend = $true
  $Ui = $true
}

if ($Backend) {
  Write-Host ">>> [1/Backend] 打包并同步 Rust 底座源码到 VPS 进行增量编译..." -ForegroundColor Cyan
  $escapedRoot = $RepoRoot.Replace('\', '\\')
  $py = @"
import tarfile, io, base64, pathlib
root = pathlib.Path(r"$escapedRoot")
buf = io.BytesIO()
items = ["Cargo.toml", "Cargo.lock", "src", "platform", "studio", "runtime", "schema"]
skip_dirs = {"target", "node_modules", ".git", "__pycache__"}
with tarfile.open(fileobj=buf, mode="w:gz") as tf:
    for item in items:
        p = root / item
        if p.is_file():
            tf.add(p, arcname=item)
        elif p.is_dir():
            for f in sorted(p.rglob("*")):
                if f.is_file() and not any(part in skip_dirs for part in f.parts):
                    tf.add(f, arcname=f.relative_to(root).as_posix())
print(base64.b64encode(buf.getvalue()).decode("ascii"))
"@
  Send-TarGzToVps -PythonPackScript $py -RemoteCommand "set -e; d=/tmp/cf-src-`$`$; mkdir -p `$d; tr -d '\r\n' | base64 -d | tar -xzf - -C `$d; /srv/cf-relay/bin/vps_apply_update.sh --backend `$d; rm -rf `$d"
}

if ($Ui) {
  Write-Host ">>> [UI] 本地构建 Calm Studio 前端（desktop/web）..." -ForegroundColor Cyan
  Push-Location (Join-Path $RepoRoot "desktop\web")
  try {
    npm run build
    if ($LASTEXITCODE -ne 0) { throw "前端构建失败" }
  } finally {
    Pop-Location
  }
  $distPath = (Join-Path $RepoRoot "desktop\web\dist").Replace('\', '\\')
  $py = @"
import tarfile, io, base64, pathlib
dist = pathlib.Path(r"$distPath")
buf = io.BytesIO()
with tarfile.open(fileobj=buf, mode="w:gz") as tf:
    for f in sorted(dist.rglob("*")):
        if f.is_file():
            tf.add(f, arcname=f.relative_to(dist).as_posix())
print(base64.b64encode(buf.getvalue()).decode("ascii"))
"@
  Write-Host ">>> [UI] 0停机热替换到 VPS /srv/cf-relay/web-dist（不重启容器）..." -ForegroundColor Cyan
  Send-TarGzToVps -PythonPackScript $py -RemoteCommand "set -e; d=/tmp/cf-ui-`$`$; mkdir -p `$d; tr -d '\r\n' | base64 -d | tar -xzf - -C `$d; /srv/cf-relay/bin/vps_apply_update.sh --ui `$d; rm -rf `$d"
}

if ($Card) {
  $cardDir = Join-Path $RepoRoot ("examples\packages\" + $Card)
  if (-not (Test-Path (Join-Path $cardDir "card.json"))) {
    throw "未找到卡带目录或缺少 card.json：$cardDir"
  }
  $noteVal = if ($Note) { $Note } else { "local sync_vps hot-deploy ($(Get-Date -Format 'yyyy-MM-dd HH:mm:ss'))" }
  Write-Host ">>> [Card] 0停机热部署卡带 ${Card} -> VPS 版本槽（不重启容器）..." -ForegroundColor Cyan
  $escapedCard = $cardDir.Replace('\', '\\')
  $py = @"
import tarfile, io, base64, pathlib
cdir = pathlib.Path(r"$escapedCard")
buf = io.BytesIO()
skip_dirs = {"__pycache__", ".git", ".venv", "venv", "node_modules", "data", "_releases"}
with tarfile.open(fileobj=buf, mode="w:gz") as tf:
    for f in sorted(cdir.rglob("*")):
        if f.is_file() and not any(part in skip_dirs or part.startswith(".") for part in f.relative_to(cdir).parts):
            tf.add(f, arcname=f.relative_to(cdir).as_posix())
print(base64.b64encode(buf.getvalue()).decode("ascii"))
"@
  $safeNoteB64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($noteVal))
  Send-TarGzToVps -PythonPackScript $py -RemoteCommand "set -e; d=/tmp/cf-card-`$`$; mkdir -p `$d; tr -d '\r\n' | base64 -d | tar -xzf - -C `$d; note=`$(echo '$safeNoteB64' | base64 -d); /srv/cf-relay/bin/vps_apply_update.sh --card '$Card' `$d --note `"`$note`"; rm -rf `$d"
}

Write-Host ">>> 同步完成！公网控制台：https://relay.holosukiya.top/" -ForegroundColor Green
