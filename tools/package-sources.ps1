param([Parameter(Mandatory = $true)][string]$OutputFile)
$ErrorActionPreference = 'Stop'
$project = Split-Path $PSScriptRoot -Parent
$stage = Join-Path $env:LOCALAPPDATA ("Temp\opencode\translucent-source-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $stage -Force | Out-Null
try {
    foreach ($name in @('src','assets','tools')) {
        Copy-Item (Join-Path $project $name) $stage -Recurse -Force
    }
    foreach ($name in @('Cargo.toml','Cargo.lock','build.rs','app.manifest','app.rc','build.ps1','README.md','FEATURES.md','CREDITS.md','PERFORMANCE.md','THIRD_PARTY.md','LICENSE.md','settings.example.json')) {
        Copy-Item (Join-Path $project $name) $stage -Force
    }
    $crate = Join-Path $stage 'explorer-tap-rs'
    New-Item -ItemType Directory -Path $crate -Force | Out-Null
    foreach ($name in @('src','examples','Cargo.toml','Cargo.lock','build.rs','host.manifest','README.md')) {
        Copy-Item (Join-Path $project "explorer-tap-rs\$name") $crate -Recurse -Force
    }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $OutputFile -Force
} finally {
    Remove-Item $stage -Recurse -Force
}
