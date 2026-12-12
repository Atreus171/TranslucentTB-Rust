param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\experimental-rust-tap'),
    [switch]$NativeXamlTests
)
$ErrorActionPreference = 'Stop'
$project = Split-Path $PSScriptRoot -Parent
$manifest = Join-Path $project 'explorer-tap-rs\Cargo.toml'
# Isolate the artifact path from any caller-supplied CARGO_TARGET_DIR.
$target = Join-Path $env:LOCALAPPDATA 'Temp\opencode\explorer-tap-rust-target'
$dll = Join-Path $target 'release\explorer_tap_rs.dll'
& cargo fmt --manifest-path $manifest -- --check
if ($LASTEXITCODE -ne 0) { throw 'Rust formatting check failed' }
& cargo clippy --manifest-path $manifest --target-dir $target --all-targets --locked -- -D warnings
if ($LASTEXITCODE -ne 0) { throw 'Rust TAP clippy failed' }
& cargo test --manifest-path $manifest --target-dir $target --locked
if ($LASTEXITCODE -ne 0) { throw 'Rust TAP tests failed' }
& cargo build --manifest-path $manifest --target-dir $target --release --locked
if ($LASTEXITCODE -ne 0) { throw 'Rust TAP compilation failed' }
& cargo run --manifest-path $manifest --target-dir $target --example inspect --locked -- $dll
if ($LASTEXITCODE -ne 0) { throw 'DLL export/class factory inspection failed' }
if ($NativeXamlTests) {
    $previous = $env:RUST_TAP_TEST_DLL
    try {
        $env:RUST_TAP_TEST_DLL = $dll
        & cargo test --manifest-path $manifest --target-dir $target --locked native_xaml_brushes_and_composition_graph -- --ignored --test-threads=1 --nocapture
        if ($LASTEXITCODE -ne 0) { throw 'Native isolated XAML test failed' }
    } finally {
        $env:RUST_TAP_TEST_DLL = $previous
    }
}
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
Copy-Item $dll (Join-Path $OutputDirectory 'ExplorerTAP.Rust.Experimental.dll') -Force
Write-Host "Experimental DLL: $(Join-Path $OutputDirectory 'ExplorerTAP.Rust.Experimental.dll')"
Write-Host 'No application restart, Explorer injection, installation or release upload performed.'
