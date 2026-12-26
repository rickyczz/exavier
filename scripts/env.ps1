$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$deps = Join-Path $root '.build'
if (Test-Path -LiteralPath "$deps\cargo\bin\cargo.exe") {
    $env:RUSTUP_HOME = "$deps\rustup"
    $env:CARGO_HOME = "$deps\cargo"
    $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
}
$llvm = Get-ChildItem -Path "$deps\llvm-mingw-*-ucrt-x86_64" -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
if ($llvm) {
    $env:PATH = "$($llvm.FullName)\bin;$env:PATH"
    $env:CC_x86_64_pc_windows_gnu = 'x86_64-w64-mingw32-clang'
    $env:AR_x86_64_pc_windows_gnu = 'llvm-ar'
}
if ($llvm -and $env:CARGO_HOME) {
    $support = Join-Path $deps 'support'
    if (!(Test-Path -LiteralPath "$support\libgcc.a")) {
        $sys = rustc --print sysroot
        [void][IO.Directory]::CreateDirectory($support)
        Copy-Item -Path "$sys\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained\libgcc*.a" $support
    }
    $env:CARGO_ENCODED_RUSTFLAGS = @('-C','link-self-contained=no','-L',"native=$support",'-C','linker=x86_64-w64-mingw32-clang') -join [char]31
    $loader = Get-ChildItem -Path "$env:CARGO_HOME\registry\src\*\webview2-com-sys-0.39.1\x64\WebView2Loader.dll" | Select-Object -First 1
    if ($loader) { $env:PATH = "$($loader.DirectoryName);$env:PATH" }
}

# The Windows test runner can strip Cargo registry paths from PATH. Query
# Cargo for its test binaries to support both old and new target layouts.
function Initialize-ExavierTestLoader {
    param([string[]]$Flags, [string]$Target, [string]$Dll)
    if ((Get-FileHash -LiteralPath $Dll -Algorithm SHA256).Hash -ne '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5') {
        throw 'Unexpected WebView2Loader.dll for tests.'
    }
    $artifacts = & cargo test @Flags --no-run --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { throw 'Could not compile test binaries.' }
    $prefix = [IO.Path]::GetFullPath($Target).TrimEnd('\') + '\'
    foreach ($line in $artifacts) {
        $artifact = $line | ConvertFrom-Json
        if ($artifact.reason -ne 'compiler-artifact' -or !$artifact.profile.test -or !$artifact.executable) { continue }
        $file = Get-Item -LiteralPath $artifact.executable
        if (!$file.FullName.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
            ($file.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Unexpected test folder.' }
        Copy-Item -LiteralPath $Dll -Destination $file.DirectoryName -Force
    }
}
