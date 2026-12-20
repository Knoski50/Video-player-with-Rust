$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Stage-Alara($stage,$digest) {
    $zip = Join-Path $stage 'player.zip'
    if ($digest -notmatch '^sha256:[0-9a-f]{64}$' -or
        ('sha256:' + (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash) -ne $digest) {
        throw 'Update verification failed. Your installation is unchanged.'
    }
    $payload = Join-Path $stage 'new'
    [IO.Compression.ZipFile]::ExtractToDirectory($zip,$payload)
    if (!(Test-Path -LiteralPath (Join-Path $payload 'alara.exe') -PathType Leaf)) {
        throw 'Incomplete Alara update.'
    }
}
function Apply-Alara($stage,$root) {
    $payload = Join-Path $stage 'new'
    $backup = Join-Path $stage 'old'
    $changed = New-Object System.Collections.Stack
    try {
        foreach ($file in Get-ChildItem -LiteralPath $payload -Recurse -File) {
            $relative = $file.FullName.Substring($payload.Length + 1)
            if ($relative -match '^(components|captions|exports|recordings|settings.json)(\\|$)') {throw 'Unexpected package contents.'}
            $target = Join-Path $root $relative
            $old = Join-Path $backup $relative
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
            if ([IO.File]::Exists($target)) {
                [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($old))
                [IO.File]::Move($target,$old)
                $changed.Push($relative)
                [IO.File]::Move($file.FullName,$target)
            } else {
                [IO.File]::Move($file.FullName,$target)
                $changed.Push($relative)
            }
        }
    } catch {
        foreach ($relative in $changed) {
            $target = Join-Path $root $relative
            $old = Join-Path $backup $relative
            [IO.File]::Delete($target)
            if ([IO.File]::Exists($old)) {[IO.File]::Move($old,$target)}
        }
        throw
    }
}

function Update-Alara {
    $project = 'Knoski50/Video-player-with-Rust'
    $release = Invoke-RestMethod ('https://api.github.com/repos/'+$project+'/releases/latest') -TimeoutSec 30
    $tag = $release.tag_name
    if ($tag -cne $env:ALARA_TARGET -or $tag -notmatch '^v\d+\.\d+\.\d+$' -or
        [version]$tag.Substring(1) -le [version]$env:ALARA_VERSION) {throw 'Release changed. Check for updates again.'}
    $asset = $release.assets | Where-Object name -eq 'Alara-Windows-x64.zip'
    $url = 'https://github.com/'+$project+'/releases/download/'+$tag+'/Alara-Windows-x64.zip'
    if ($asset.browser_download_url -cne $url) {throw 'Release package unavailable.'}
    $root = $env:ALARA_HOME
    $stage = Join-Path $root ('.alara-'+[guid]::NewGuid())
    $player = Get-Process -Id $env:ALARA_PID
    [void][IO.Directory]::CreateDirectory($stage)
    try {
        $curl = Join-Path $env:SystemRoot 'System32\curl.exe'
        & $curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 --max-time 600 -o (Join-Path $stage 'player.zip') $url
        if ($LASTEXITCODE) {throw 'Download failed. Check connectivity and free space.'}
        Stage-Alara $stage $asset.digest
        [Console]::WriteLine('READY')
        if (!$player.WaitForExit(120000)) {throw 'Alara is still running.'}
    } catch {
        Remove-Item -LiteralPath $stage -Force -Recurse -ErrorAction SilentlyContinue
        throw
    }
    try {
        Apply-Alara $stage $root
        Remove-Item -LiteralPath $stage -Force -Recurse -ErrorAction SilentlyContinue
    } catch {
        Add-Type -AssemblyName System.Windows.Forms
        [void][Windows.Forms.MessageBox]::Show(('Update failed. Close other Alara windows and try again. Backup folder: '+$stage),'Alara')
    }
    Remove-Item Env:ALARA_TARGET,Env:ALARA_PID,Env:ALARA_HOME
    Start-Process -FilePath (Join-Path $root 'alara.exe') -WorkingDirectory $root
}
