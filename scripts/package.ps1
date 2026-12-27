# SPDX-License-Identifier: GPL-3.0-or-later
[CmdletBinding()]
param([switch]$Offline, [switch]$SkipBuild, [switch]$Verify, [string]$OutputRoot = 'dist')
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
if ($SkipBuild) { throw 'Packaging requires a fresh locked build. Omit -SkipBuild.' }
$previousTarget = $env:CARGO_TARGET_DIR
$env:CARGO_TARGET_DIR = Join-Path $deps ("package-target-" + [guid]::NewGuid().ToString('N'))
Push-Location -LiteralPath $root
try {
    $flags = @('--locked')
    if ($Offline) { $flags += '--offline' }
    $json = & cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-gnu @flags
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $map = $json | ConvertFrom-Json
    $version = ($map.packages | Where-Object { $_.name -eq 'exavier' }).version
    $release = Join-Path $map.target_directory 'release'
    $dist = Join-Path $OutputRoot $version
    $dist = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($dist)
    if (Test-Path -LiteralPath $dist) { throw 'Version output directory already exists. Use a new version or staging root, never overwrite a published build.' }
    & (Join-Path $PSScriptRoot 'build.ps1') -Offline:$Offline
    $app = Join-Path $dist 'Exavier'
    $product = "Exavier-$version"
    [void][IO.Directory]::CreateDirectory($app)
    [void][IO.Directory]::CreateDirectory($deps)
    $metadataFile = Join-Path $deps 'metadata.json'
    [IO.File]::WriteAllText($metadataFile,($json -join [Environment]::NewLine),[Text.UTF8Encoding]::new($false))
    & node scripts\notices.cjs $metadataFile licenses\Rust-Dependencies.txt
    if ($LASTEXITCODE -ne 0) { throw 'Could not prepare dependency notices.' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    function Write-ExavierArchive {
        param([string]$Destination, [string]$Folder, [string]$Prefix, [string[]]$Files)
        $archive = [IO.Compression.ZipFile]::Open($Destination + '.new-' + $PID, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($rel in $Files) {
                $member = $Prefix + '/' + $rel.Replace('\','/')
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,(Join-Path $Folder $rel),$member,[IO.Compression.CompressionLevel]::Optimal)
            }
        } finally { $archive.Dispose() }
        Move-Item -LiteralPath ($Destination + '.new-' + $PID) -Destination $Destination -Force
    }
    function Get-ExavierSources {
        param([string[]]$Folders)
        foreach ($dir in $Folders) {
            Get-ChildItem -LiteralPath (Join-Path $root $dir) -File -Recurse | Sort-Object FullName | ForEach-Object {
                if ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link in source tree.' }
                $_.FullName.Substring($root.Length + 1)
            }
        }
    }
    $docs = @('LICENSE','README.md','THIRD_PARTY.md','PORT.md') + @(Get-ExavierSources -Folders @('licenses','docs'))
    $binaries = @('Exavier.exe','WebView2Loader.dll')
    foreach ($name in $binaries) {
        Copy-Item -LiteralPath (Join-Path $release $name) -Destination (Join-Path $app $name) -Force
    }
    foreach ($rel in $docs) {
        $out = Join-Path $app $rel
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($out))
        Copy-Item -LiteralPath (Join-Path $root $rel) -Destination $out -Force
    }
    $binaryZip = Join-Path $dist "$product-Windows-x64.zip"
    $sourceZip = Join-Path $dist "$product-Source.zip"
    $sources = @('.gitignore','Cargo.toml','Cargo.lock','build.rs') + $docs + @(Get-ExavierSources -Folders @('src','ui','scripts','tests','examples'))
    Write-ExavierArchive -Destination $binaryZip -Folder $app -Prefix 'Exavier' -Files ($binaries + $docs)
    Write-ExavierArchive -Destination $sourceZip -Folder $root -Prefix "$product-Source" -Files $sources
    $checksums = foreach ($file in @($binaryZip,$sourceZip) + @($binaries | ForEach-Object { Join-Path $app $_ })) {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        $hash + '  ' + $file.Substring($dist.Length + 1).Replace('\','/')
    }
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii -Value $checksums
    $checksums
    if ($Verify) {
        Initialize-ExavierTestLoader -Flags $flags -Target $map.target_directory -Dll (Join-Path $release 'WebView2Loader.dll')
        $check = Join-Path $root "test-output\unpacked-$PID-$([guid]::NewGuid().ToString('N').Substring(0,8))"
        [IO.Compression.ZipFile]::ExtractToDirectory($binaryZip, $check)
        $prev = $env:EXAVIER_TEST_EXE
        try {
            $env:EXAVIER_TEST_EXE = Join-Path $check 'Exavier\Exavier.exe'
            & cargo test --test release @flags -- --ignored --nocapture
            if ($LASTEXITCODE -ne 0) { throw 'Packaged app verification failed.' }
        } finally { $env:EXAVIER_TEST_EXE = $prev }
    }
} finally { $env:CARGO_TARGET_DIR = $previousTarget; Pop-Location }
