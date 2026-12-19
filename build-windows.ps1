# Requires the Rust GNU target and MinGW-w64 GCC on PATH.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $RuntimeDirectory,
    [string] $OutputDirectory = (Join-Path $PSScriptRoot 'dist')
)
$ErrorActionPreference = 'Stop'
$runtime = (Resolve-Path -LiteralPath $RuntimeDirectory).Path
$manifestPath = Join-Path $runtime 'licenses/Windows-runtime.json'
$packages = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$available = @{}
Get-ChildItem -LiteralPath $runtime -File -Filter '*.dll' | ForEach-Object {
    $available[$_.Name.ToLowerInvariant()] = $_.FullName
}
$out = [System.IO.Path]::GetFullPath($OutputDirectory)
$stage = Join-Path $out ('Alara-' + [guid]::NewGuid())
$zip = Join-Path $out 'Alara-Windows-x64.zip'

foreach ($package in $packages) {
    foreach ($dll in $package.dlls) {
        $path = $available[$dll]
        if (!$path) {
            throw "Runtime dependency is missing: $dll"
        }
        $expected = $package.dll_sha256.PSObject.Properties[$dll].Value
        if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $expected) {
            throw "Runtime dependency does not match the pinned package: $dll"
        }
    }
}

Push-Location $PSScriptRoot
try {
    cargo build --locked --release --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed.' }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $exe = Join-Path $metadata.target_directory 'x86_64-pc-windows-gnu/release/alara.exe'

    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -LiteralPath $exe -Destination $stage
    $converter = Join-Path $runtime 'ffmpeg.exe'
    if ((Get-FileHash -LiteralPath $converter -Algorithm SHA256).Hash -ne '075e506169f6577d91e300a55aafbf2dd4cf3a20f0f0b41f4c0f9c949e132a6e') {
        throw 'Expected the FFmpeg executable from the pinned MSYS2 package.'
    }
    Copy-Item -LiteralPath $converter -Destination $stage
    foreach ($package in $packages) {
        foreach ($dll in $package.dlls) {
            Copy-Item -LiteralPath $available[$dll] -Destination $stage
        }
    }
    Copy-Item -LiteralPath 'Stream Torrent.cmd','torrent_player.py' -Destination $stage
    Copy-Item README.md, SHORTCUTS.md, PERFORMANCE.md, THIRD-PARTY.md, LICENSE, LICENSE-GPL-3.0 -Destination $stage
    Copy-Item -LiteralPath 'licenses' -Destination $stage -Recurse
    $brand = Join-Path $stage 'brand'
    New-Item -ItemType Directory -Path $brand | Out-Null
    Copy-Item assets/app-icon.svg, assets/alara.svg, assets/alara.png, assets/alara.ico -Destination $brand
    Copy-Item -LiteralPath (Join-Path $runtime 'licenses/runtime') -Destination (Join-Path $stage 'licenses') -Recurse
    Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $stage 'licenses/Windows-runtime.json') -Force
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal -Force
    Write-Output $zip
} finally {
    Pop-Location
    if (Test-Path -LiteralPath $stage) {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
}
