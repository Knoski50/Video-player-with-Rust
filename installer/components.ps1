$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$project = 'Knoski50/Video-player-with-Rust'
$kind = $env:ALARA_COMPONENT
if ($kind -eq 'update') {
    $latest = Invoke-RestMethod "https://api.github.com/repos/$project/releases/latest" -TimeoutSec 25
    if ([version]($latest.tag_name.TrimStart('v')) -gt [version]$env:ALARA_VERSION) {
        Write-Output "Alara $($latest.tag_name) is available on GitHub."
    } else { Write-Output 'Alara is up to date.' }
    return
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = $env:ALARA_COMPONENTS
$stage = Join-Path $root ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Force -Path $stage | Out-Null
function Fetch($url,$name,$hash) {
    $file = Join-Path $stage $name
    & "$env:SystemRoot\System32\curl.exe" --fail --location --silent --show-error --proto '=https' --proto-redir '=https' --connect-timeout 20 --max-time 3600 --retry 2 -o $file $url
    if ($LASTEXITCODE) { throw "Download failed for $name" }
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($file)
    try { $actual = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') }
    finally { $stream.Dispose(); $sha.Dispose() }
    if ($actual -ne $hash) { throw "Checksum mismatch for $name" }
}
try {
    if ($kind -eq 'torrent' -and (Test-Path "$root/torrent/python.exe")) {return}
    if ($kind -eq 'torrent') {
        Fetch 'https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip' 'python.zip' '4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3'
        Fetch 'https://files.pythonhosted.org/packages/65/fc/67376d03365c9b9ff62872dd4c73714ad78d28091675f45a6c31cf9a3fe0/libtorrent-2.1.3-cp312-cp312-win_amd64.whl' 'lt.zip' '9cb8cbf4dc96b9570908d3db606bd2d50cd951b9568e7b7c0fb95e13734929e9'
        [System.IO.Compression.ZipFile]::ExtractToDirectory("$stage/python.zip", "$stage/torrent")
        [System.IO.Compression.ZipFile]::ExtractToDirectory("$stage/lt.zip", "$stage/torrent")
        & "$stage/torrent/python.exe" -I -c 'import libtorrent'
        if ($LASTEXITCODE) { throw 'libtorrent could not load. Check the Visual C++ x64 runtime.' }
        Move-Item -LiteralPath "$stage/torrent" -Destination "$root/torrent"
    } else {
        if ($kind -in @('captions','engine','base') -and !(Test-Path "$root/whisper/whisper-cli.exe")) {
            Fetch 'https://github.com/ggml-org/whisper.cpp/releases/download/v1.9.2/whisper-bin-x64.zip' 'engine.zip' '49dcc16de826f20bd53d44f947a1ae49dfa81f86cad67a64d80820cb192d674a'
            [System.IO.Compression.ZipFile]::ExtractToDirectory("$stage/engine.zip", "$stage/unpack")
            Move-Item -LiteralPath "$stage/unpack/Release" -Destination "$root/whisper"
        }
        if ($kind -eq 'captions') { $kind='tiny' }
        $models = @{tiny='be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21';base='60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe';small='1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b';medium='6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208'}
        if ($models.ContainsKey($kind)) {
            $name = "ggml-$kind.bin"
            Fetch "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/$name" $name $models[$kind]
            Move-Item -LiteralPath "$stage/$name" -Destination "$root/$name" -Force
        }
    }
} finally { Remove-Item -LiteralPath $stage -Recurse -Force }
