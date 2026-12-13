param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist-rust-experimental-x64')
)
$ErrorActionPreference = 'Stop'
$project = Split-Path $PSScriptRoot -Parent
$out = [IO.Path]::GetFullPath($OutputDirectory)
$target = Join-Path $env:LOCALAPPDATA 'Temp\opencode\translucent-experimental-controller-target'
$previous = $env:TRANSLUCENT_EXPERIMENTAL_RUST_TAP
$sourceStage = Join-Path $env:LOCALAPPDATA ("Temp\opencode\rust-tap-package-" + [guid]::NewGuid())
try {
    $env:TRANSLUCENT_EXPERIMENTAL_RUST_TAP = '1'
    & cargo clippy --manifest-path (Join-Path $project 'Cargo.toml') --target-dir $target --all-targets --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Controller clippy failed' }
    & cargo test --manifest-path (Join-Path $project 'Cargo.toml') --target-dir $target --locked
    if ($LASTEXITCODE -ne 0) { throw 'Controller tests failed' }
    & cargo build --manifest-path (Join-Path $project 'Cargo.toml') --target-dir $target --target x86_64-pc-windows-msvc --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Controller build failed' }
    & (Join-Path $PSScriptRoot 'build-rust-tap.ps1') -OutputDirectory $out -NativeXamlTests
    Copy-Item (Join-Path $target 'x86_64-pc-windows-msvc\release\translucent-rs.exe') (Join-Path $out 'Translucent TB Rust Experimental.exe') -Force
    Copy-Item (Join-Path $project 'LICENSE.md') $out -Force
    Copy-Item (Join-Path $project 'explorer-tap-rs\README.md') (Join-Path $out 'TECHNICAL.md') -Force
    @'
@echo off
cd /d "%~dp0"
start "" "%~dp0Translucent TB Rust Experimental.exe" --experimental-rust-tap --preview clear
'@ | Set-Content (Join-Path $out 'Testar transparente.cmd') -Encoding ASCII
    @'
@echo off
cd /d "%~dp0"
start "" "%~dp0Translucent TB Rust Experimental.exe" --experimental-rust-tap --preview blur
'@ | Set-Content (Join-Path $out 'Testar blur.cmd') -Encoding ASCII
    @'
@echo off
cd /d "%~dp0"
start "" "%~dp0Translucent TB Rust Experimental.exe" --shutdown
'@ | Set-Content (Join-Path $out 'Fechar aplicativo.cmd') -Encoding ASCII
    @'
Translucent TB Rust 0.3.1 - Rust TAP EXPERIMENTAL - Windows x64

Feche a versao normal do Translucent Rust/TranslucentTB antes de testar.
Extraia TODO o ZIP e execute "Testar transparente.cmd" ou "Testar blur.cmd".
NAO execute como administrador. NAO copie a DLL para Program Files.

O EXE deste pacote usa a DLL Rust experimental mesmo se aberto diretamente.
Alteracoes visuais sao temporarias; esta compilacao nao grava suas preferencias
e nao permite habilitar inicializacao automatica ou instalar atualizacoes.
Nao altera os arquivos da instalacao normal. Usa o mesmo local de diagnostico:
%LOCALAPPDATA%\TranslucentRust\diagnostics.log

Teste nativo em XAML Island isolada passou. A integracao com o Explorer real,
multiplos monitores e reinicio do Explorer ainda precisa de validacao.
Este componente injeta uma DLL no Explorer e pode causar falhas no Shell.
Prefira uma VM ou sessao sem trabalho importante aberto.

Para sair, use o menu da bandeja ou "Fechar aplicativo.cmd" (fecha tambem a
instancia normal, se ela estiver aberta em vez da experimental).
Depois reabra sua versao normal. A DLL experimental fica carregada no Explorer
ate ele terminar: para descarrega-la completamente, encerre a sessao do Windows.

TECHNICAL.md documenta a implementacao e limitacoes.
Codigo-fonte correspondente em source.zip. Licenca GPLv3 em LICENSE.md.
'@ | Set-Content (Join-Path $out 'LEIA-ME.txt') -Encoding UTF8

    New-Item -ItemType Directory -Path $sourceStage -Force | Out-Null
    foreach ($name in @('src','assets','tools')) {
        Copy-Item (Join-Path $project $name) $sourceStage -Recurse -Force
    }
    foreach ($name in @('Cargo.toml','Cargo.lock','build.rs','app.manifest','app.rc','build.ps1','README.md','LICENSE.md','CREDITS.md','THIRD_PARTY.md','settings.example.json')) {
        Copy-Item (Join-Path $project $name) $sourceStage -Force
    }
    $crate = Join-Path $sourceStage 'explorer-tap-rs'
    New-Item -ItemType Directory -Path $crate -Force | Out-Null
    foreach ($name in @('src','examples','Cargo.toml','Cargo.lock','build.rs','host.manifest','README.md')) {
        Copy-Item (Join-Path $project "explorer-tap-rs\$name") $crate -Recurse -Force
    }
    Compress-Archive -Path (Join-Path $sourceStage '*') -DestinationPath (Join-Path $out 'source.zip') -Force
    $process = Start-Process (Join-Path $out 'Translucent TB Rust Experimental.exe') -ArgumentList '--self-check' -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw 'Packaged experimental self-check failed' }
    $zip = Join-Path $project 'TranslucentRust-RustTAP-Experimental-x64.zip'
    Compress-Archive -Path (Join-Path $out '*') -DestinationPath $zip -Force
    Write-Host "Ready: $zip"
    Write-Host 'No installation, production release upload or injection into Explorer was performed.'
} finally {
    $env:TRANSLUCENT_EXPERIMENTAL_RUST_TAP = $previous
    if (Test-Path $sourceStage) { Remove-Item $sourceStage -Recurse -Force }
}
