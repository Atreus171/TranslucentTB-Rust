param(
    [string]$TargetDirectory = "$env:LOCALAPPDATA\Temp\opencode\translucent-release-target",
    [string]$OutputDirectory = (Join-Path $PSScriptRoot 'dist'),
    [ValidateSet('x64', 'arm64')][string]$Architecture = 'x64'
)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if ($env:TRANSLUCENT_EXPERIMENTAL_RUST_TAP -eq '1') {
        throw 'Unset TRANSLUCENT_EXPERIMENTAL_RUST_TAP before building a release'
    }
    $env:CARGO_TARGET_DIR = $TargetDirectory
    $target = if ($Architecture -eq 'arm64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
    $releaseDirectory = Join-Path $TargetDirectory (Join-Path $target 'release')
    $asset = "TranslucentTB-portable-$Architecture.zip"
    $expected = if ($Architecture -eq 'arm64') {
        '1D35F909FAD8D6619E0A42A78E221F92F84E98299AD4C0840293EF0343B12F22'
    } else {
        '7C0007CC1A1A1F6A3124FEE3551FC3653A301D3162AEBA78ED9ECF4CDD16AEA3'
    }
    & (Join-Path $PSScriptRoot 'tools\generate-icon.ps1')
    cargo test --locked -j 1
    if ($LASTEXITCODE -ne 0) { throw 'Falha nos testes' }
    cargo build --release --locked -j 1 --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Falha na compilação' }
    $rustTarget = Join-Path $TargetDirectory 'rust-tap'
    $rustManifest = Join-Path $PSScriptRoot 'explorer-tap-rs\Cargo.toml'
    cargo clippy --manifest-path $rustManifest --target-dir $rustTarget --all-targets --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Rust TAP clippy failed' }
    cargo test --manifest-path $rustManifest --target-dir $rustTarget --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust TAP tests failed' }
    cargo build --manifest-path $rustManifest --target-dir $rustTarget --target $target --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust TAP build failed' }
    $rustDll = Join-Path $rustTarget "$target\release\explorer_tap_rs.dll"
    if ($Architecture -eq 'x64') {
        $previousTestDll = $env:RUST_TAP_TEST_DLL
        try {
            $env:RUST_TAP_TEST_DLL = $rustDll
            cargo test --manifest-path $rustManifest --target-dir $rustTarget --locked native_xaml_brushes_and_composition_graph -- --ignored --test-threads=1
            if ($LASTEXITCODE -ne 0) { throw 'Native isolated XAML test failed' }
        } finally {
            $env:RUST_TAP_TEST_DLL = $previousTestDll
        }
    }
    $cache = Join-Path $env:LOCALAPPDATA "Temp\opencode\ttb-official-2026.4-$Architecture"
    $archive = "$cache.zip"
    if (!(Test-Path $archive)) {
        Invoke-WebRequest "https://github.com/TranslucentTB/TranslucentTB/releases/download/2026.4/$asset" -OutFile $archive
    }
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) { throw 'Checksum do pacote oficial diferente do esperado' }
    Expand-Archive $archive -DestinationPath $cache -Force

    $out = $OutputDirectory
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    Remove-Item (Join-Path $out 'translucent-rs.exe') -Force -ErrorAction SilentlyContinue
    Copy-Item (Join-Path $releaseDirectory 'translucent-rs.exe') (Join-Path $out 'Translucent TB Rust.exe') -Force
    Copy-Item (Join-Path $cache 'ExplorerTAP.dll') $out -Force
    Copy-Item $rustDll (Join-Path $out 'ExplorerTAP.Rust.dll') -Force
    $expectedVersion = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
    if ((Get-Item (Join-Path $out 'Translucent TB Rust.exe')).VersionInfo.FileVersion -ne $expectedVersion) {
        throw 'Packaged executable has an unexpected version'
    }
    Copy-Item 'README.md', 'THIRD_PARTY.md', 'FEATURES.md', 'CREDITS.md', 'PERFORMANCE.md', 'settings.example.json' $out -Force
    Copy-Item 'assets\logo-original.png' (Join-Path $out 'logo.png') -Force
    if (!(Test-Path 'LICENSE.md')) {
        Invoke-WebRequest 'https://raw.githubusercontent.com/TranslucentTB/TranslucentTB/2026.4/LICENSE.md' -OutFile 'LICENSE.md'
    }
    Copy-Item 'LICENSE.md' $out -Force
    & (Join-Path $PSScriptRoot 'tools\package-sources.ps1') -OutputFile (Join-Path $out 'TranslucentRust-source.zip')
    $source = Join-Path $out 'TranslucentTB-2026.4-source.zip'
    if (!(Test-Path $source)) {
        Invoke-WebRequest 'https://codeload.github.com/TranslucentTB/TranslucentTB/zip/refs/tags/2026.4' -OutFile $source
    }
    # No injection in this check: DLL loading, export lookup and COM only.
    $process = Start-Process (Join-Path $out 'Translucent TB Rust.exe') -ArgumentList '--self-check' -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw 'Self-check falhou; consulte %LOCALAPPDATA%\TranslucentRust\diagnostics.log' }
    & (Join-Path $PSScriptRoot 'tools\create-installer.ps1') `
        -PayloadDirectory $out `
        -OutputFile (Join-Path $out 'Translucent TB Rust Setup.exe') `
        -Target $target
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao criar o instalador' }
    Remove-Item (Join-Path $out 'Translucent TB Rust Setup.pdb') -Force -ErrorAction SilentlyContinue
    $portableFiles = @(
        'Translucent TB Rust.exe', 'ExplorerTAP.dll', 'ExplorerTAP.Rust.dll', 'README.md',
        'FEATURES.md', 'CREDITS.md', 'PERFORMANCE.md', 'THIRD_PARTY.md',
        'LICENSE.md', 'settings.example.json', 'logo.png',
        'TranslucentRust-source.zip', 'TranslucentTB-2026.4-source.zip'
    ) | ForEach-Object { Join-Path $out $_ }
    Compress-Archive -Path $portableFiles -DestinationPath (Join-Path $PSScriptRoot "TranslucentRust-Windows10-11-$Architecture.zip") -Force
    Write-Host "Pronto: $out\Translucent TB Rust.exe e instalador portátil"
} finally {
    Pop-Location
}
