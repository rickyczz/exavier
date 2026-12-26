# SPDX-License-Identifier: GPL-3.0-or-later
[CmdletBinding()]
param([switch]$DebugBuild, [switch]$Offline, [switch]$Test)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
Push-Location -LiteralPath $root
try {
    $flags = @('--locked')
    if ($Offline) { $flags += '--offline' }
    $profile = 'release'
    if ($DebugBuild) { $profile = 'debug' }
    $argsForBuild = @('build','--bin','Exavier') + $flags
    # Rust panic locations can include the build account's full home path.
    # Remap them only for distribution, leaving local debugging paths intact.
    $originalFlags = $env:CARGO_ENCODED_RUSTFLAGS
    try {
        if (!$DebugBuild) {
            $argsForBuild += '--release'
            $rustFlags = @()
            if ($originalFlags) { $rustFlags += $originalFlags -split [char]31 }
            elseif ($env:RUSTFLAGS) { $rustFlags += $env:RUSTFLAGS.Trim() -split '\s+' }
            if ($env:USERPROFILE) { $rustFlags += "--remap-path-prefix=$env:USERPROFILE=/build" }
            if ($env:CARGO_HOME) { $rustFlags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
            $rustFlags += "--remap-path-prefix=$root=/exavier"
            $env:CARGO_ENCODED_RUSTFLAGS = $rustFlags -join [char]31
        }
        & cargo @argsForBuild
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    } finally { $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags }
    $meta = & cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-gnu @flags
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read dependency metadata.' }
    $packages = ($meta | ConvertFrom-Json).packages
    $dependency = $packages | Where-Object { $_.name -eq 'webview2-com-sys' } | Select-Object -First 1
    $dll = Join-Path (Split-Path $dependency.manifest_path) 'x64\WebView2Loader.dll'
    if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5') {
        throw 'Unexpected WebView2Loader.dll. Review its version, hash and redistribution notices.'
    }
    $map = $meta | ConvertFrom-Json
    $bin = Join-Path $map.target_directory $profile
    Copy-Item -LiteralPath $dll -Destination $bin -Force
    $exe = Join-Path $bin 'Exavier.exe'
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing $exe" }
    if ($Test) {
        Initialize-ExavierTestLoader -Flags $flags -Target $map.target_directory -Dll $dll
        & cargo test @flags
        if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
    }
    Write-Output "Built $exe"
} finally { Pop-Location }
