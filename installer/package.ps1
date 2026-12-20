$ErrorActionPreference = "Stop"
$version = (Select-String '^version = "([^"]+)"' Cargo.toml | Select-Object -First 1).Matches[0].Groups[1].Value
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -ne "v$version") { throw 'Tag must match Cargo.toml' }
Expand-Archive dist/Alara-Windows-x64.zip payload
powershell.exe -NoProfile -NonInteractive -File ./installer/test-update.ps1
if ($LASTEXITCODE) {throw "Windows updater test failed"}
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" "/DVersion=$version" installer/Alara.iss
if ($LASTEXITCODE) {throw 'Installer compilation failed'}
$folder = Join-Path $env:RUNNER_TEMP "Alara smoke test"
function Check-Process($file,$arguments) {
    Write-Host "Testing $file $arguments"
    $log = Join-Path $env:RUNNER_TEMP "alara-test-error.log"
    $p = Start-Process -FilePath $file -ArgumentList $arguments -RedirectStandardError $log -PassThru
    if (!$p.WaitForExit(180000)) { $p.Kill(); throw "Timed out running $file $arguments" }
    if ($p.ExitCode) { Get-Content $log; throw "Failed running $file $arguments" }
}
Check-Process "$pwd/dist/Alara-Setup.exe" "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=openwith,explorer /DIR=`"$folder`""
if (!(Test-Path "HKCU:\Software\Classes\Alara.Media\shell\open\command")) { throw 'Open With registration missing' }
if ((Get-ItemPropertyValue 'HKCU:\Software\Alara\Capabilities\FileAssociations' '.mp4') -ne 'Alara.Media') {throw 'Default app registration missing'}
$queueKey = 'HKCU:\Software\Classes\SystemFileAssociations\video\shell\Alara.Queue'
if (!(Test-Path "$queueKey\command")) {throw 'Queue registration missing'}
if (Test-Path "$folder/components") {throw 'Unexpected optional downloads'}
Check-Process "$folder/alara.exe" '--install captions'
if (Test-Path "$folder/components/ggml-tiny.bin") {throw "Tiny should not be installed"}
Check-Process "$folder/alara.exe" '--install torrent'
& "$folder/components/torrent/python.exe" -I -c "import libtorrent"
if ($LASTEXITCODE) {throw 'Torrent package check failed'}
curl.exe -fsSL https://raw.githubusercontent.com/ggml-org/whisper.cpp/v1.9.2/samples/jfk.wav -o sample.wav
& "$folder/ffmpeg.exe" -nostdin -i sample.wav -ac 1 -ar 16000 speech.wav
if ($LASTEXITCODE) {throw 'Audio extraction failed'}
& "$folder/components/whisper/whisper-cli.exe" -m "$folder/components/ggml-base.bin" -f speech.wav -l auto -osrt -ovtt -of result
if ($LASTEXITCODE -or !(Select-String -Path result.srt -Pattern 'country') -or !(Test-Path result.vtt)) {throw 'Transcription failed'}
$dist = "$pwd/dist"
Push-Location $folder
try {
    tar.exe -a -cf "$dist/Alara-AI-Captions.zip" components/whisper components/ggml-base.bin licenses/whisper.cpp.txt licenses/whisper-models.txt
    if ($LASTEXITCODE) { throw 'Captions archive failed' }
    tar.exe -a -cf "$dist/Alara-Torrent-Extension.zip" components/torrent licenses/libtorrent.txt licenses/boost.txt
    if ($LASTEXITCODE) { throw 'Torrent archive failed' }
} finally {Pop-Location}
Check-Process "$folder/unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if (Test-Path "$folder/alara.exe") {throw 'Uninstall failed'}
if (Test-Path "HKCU:\Software\Classes\Alara.Media") {throw 'Registry cleanup failed'}

if (Test-Path $queueKey) {throw 'Explorer cleanup failed'}
