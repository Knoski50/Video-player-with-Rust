$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/update.ps1"
$testDir = Join-Path $env:RUNNER_TEMP 'Alara update test'
$stage = Join-Path $testDir 'stage'
$target = Join-Path $testDir 'player'
[void][IO.Directory]::CreateDirectory($stage)
[void][IO.Directory]::CreateDirectory("$target/components")
[void][IO.Directory]::CreateDirectory("$target/captions")
Set-Content "$target/components/model.bin" 'keep'
Set-Content "$target/captions/test.srt" 'keep'
Set-Content "$target/alara.exe" 'old'
Copy-Item 'dist/Alara-Windows-x64.zip' "$stage/player.zip"
$digest = 'sha256:' + (Get-FileHash "$stage/player.zip").Hash.ToLowerInvariant()
$blocked = $false
try { Stage-Alara $stage ('sha256:' + ('0' * 64)) } catch { $blocked = $true }
if (!$blocked -or (Test-Path "$stage/new")) {throw 'Digest rejection failed'}
Stage-Alara $stage $digest
Apply-Alara $stage $target
if ((Get-FileHash "$target/alara.exe").Hash -ne (Get-FileHash 'payload/alara.exe').Hash) {throw 'Replacement failed'}
if ((Get-Content "$target/components/model.bin") -ne 'keep' -or (Get-Content "$target/captions/test.srt") -ne 'keep') {throw 'User files changed'}
$retry = Join-Path $testDir 'retry'
[void][IO.Directory]::CreateDirectory("$retry/new")
Set-Content "$retry/new/alara.exe" 'wrong'
Set-Content "$retry/new/z.txt" 'blocked'
[void][IO.Directory]::CreateDirectory("$target/z.txt")
$blocked = $false
try { Apply-Alara $retry $target } catch { $blocked = $true }
if (!$blocked -or (Get-FileHash "$target/alara.exe").Hash -ne (Get-FileHash 'payload/alara.exe').Hash) {throw 'Rollback failed'}
Write-Output 'Alara updater tests passed'
