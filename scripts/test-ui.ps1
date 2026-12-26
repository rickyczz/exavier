# SPDX-License-Identifier: GPL-3.0-or-later
# A local Playwright installation and Microsoft Edge are required for this
# development check. The app and the Rust tests do not need either tool.
[CmdletBinding()]
param([switch]$Offline, [switch]$Full, [double]$Scale = 1.5)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
Push-Location -LiteralPath $root
$prev = $env:DPR
try {
    [void][IO.Directory]::CreateDirectory($deps)
    $flags = @('--locked')
    if ($Offline) { $flags += '--offline' }
    & cargo build --example defaults @flags
    if ($LASTEXITCODE -ne 0) { throw 'Cannot build the test defaults.' }
    $map = & cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-gnu @flags | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Missing crate metadata.' }
    $dependency = $map.packages | Where-Object { $_.name -eq 'webview2-com-sys' } | Select-Object -First 1
    $examples = Join-Path $map.target_directory 'debug\examples'
    $dll = Join-Path (Split-Path $dependency.manifest_path) 'x64\WebView2Loader.dll'
    Copy-Item -LiteralPath $dll -Destination $examples -Force
    $defaults = & (Join-Path $examples 'defaults.exe')
    if ($LASTEXITCODE -ne 0) { throw 'Failed to read defaults.' }
    [IO.File]::WriteAllText((Join-Path $deps 'defaults.json'), ($defaults -join [Environment]::NewLine),[Text.UTF8Encoding]::new($false))
    $env:DPR = $Scale.ToString([Globalization.CultureInfo]::InvariantCulture)
    $renderOptions = @()
    if ($Full) { $renderOptions += '--full' }
    & node tests\reflow.cjs
    if ($LASTEXITCODE -ne 0) { throw 'Layout checks failed.' }
    & node tests\modules.cjs
    if ($LASTEXITCODE -ne 0) { throw 'Feature combinations failed.' }
    & node tests\interactions.cjs
    if ($LASTEXITCODE -ne 0) { throw 'An interaction test failed.' }
    & node tests\compact.cjs
    if ($LASTEXITCODE -ne 0) { throw 'Compact panel checks failed.' }
    & node tests\render.cjs @renderOptions
    if ($LASTEXITCODE -ne 0) { throw 'Screenshot checks failed.' }
} finally {
    $env:DPR = $prev
    Pop-Location
}
