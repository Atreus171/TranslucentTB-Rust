param(
    [string]$TargetDirectory = "$env:LOCALAPPDATA\Temp\opencode\translucent-release-target",
    [string]$OutputDirectory = (Join-Path $PSScriptRoot 'dist')
)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:CARGO_TARGET_DIR = $TargetDirectory
    & (Join-Path $PSScriptRoot 'tools\generate-icon.ps1')
    cargo test --locked -j 1
    if ($LASTEXITCODE -ne 0) { throw 'Falha nos testes' }
    cargo build --release --locked -j 1
    if ($LASTEXITCODE -ne 0) { throw 'Falha na compilação' }
    $cache = Join-Path $env:LOCALAPPDATA 'Temp\opencode\ttb-official-2026.4'
    $archive = "$cache.zip"
    if (!(Test-Path $archive)) {
        Invoke-WebRequest 'https://github.com/TranslucentTB/TranslucentTB/releases/download/2026.4/TranslucentTB-portable-x64.zip' -OutFile $archive
    }
    $expected = '7C0007CC1A1A1F6A3124FEE3551FC3653A301D3162AEBA78ED9ECF4CDD16AEA3'
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) { throw 'Checksum do pacote oficial diferente do esperado' }
    Expand-Archive $archive -DestinationPath $cache -Force

    $out = $OutputDirectory
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    Remove-Item (Join-Path $out 'translucent-rs.exe') -Force -ErrorAction SilentlyContinue
    Copy-Item (Join-Path $TargetDirectory 'release\translucent-rs.exe') (Join-Path $out 'Translucent TB Rust.exe') -Force
    Copy-Item (Join-Path $cache 'ExplorerTAP.dll') $out -Force
    Copy-Item 'README.md', 'THIRD_PARTY.md', 'FEATURES.md', 'CREDITS.md', 'PERFORMANCE.md', 'settings.example.json' $out -Force
    Copy-Item 'assets\logo-original.png' (Join-Path $out 'logo.png') -Force
    if (!(Test-Path 'LICENSE.md')) {
        Invoke-WebRequest 'https://raw.githubusercontent.com/TranslucentTB/TranslucentTB/2026.4/LICENSE.md' -OutFile 'LICENSE.md'
    }
    Copy-Item 'LICENSE.md' $out -Force
    Compress-Archive -Path 'src', 'assets', 'tools', 'Cargo.toml', 'Cargo.lock', 'build.rs', 'app.manifest', 'app.rc', 'build.ps1', 'README.md', 'THIRD_PARTY.md', 'FEATURES.md', 'CREDITS.md', 'PERFORMANCE.md', 'LICENSE.md', 'settings.example.json' -DestinationPath (Join-Path $out 'TranslucentRust-source.zip') -Force
    $source = Join-Path $out 'TranslucentTB-2026.4-source.zip'
    if (!(Test-Path $source)) {
        Invoke-WebRequest 'https://codeload.github.com/TranslucentTB/TranslucentTB/zip/refs/tags/2026.4' -OutFile $source
    }
    # No injection in this check: DLL loading, export lookup and COM only.
    $process = Start-Process (Join-Path $out 'Translucent TB Rust.exe') -ArgumentList '--self-check' -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw 'Self-check falhou; consulte %LOCALAPPDATA%\TranslucentRust\diagnostics.log' }
    Compress-Archive -Path "$out\*" -DestinationPath 'TranslucentRust-Windows11-x64.zip' -Force
    Write-Host "Pronto: $out\Translucent TB Rust.exe"
} finally {
    Pop-Location
}
