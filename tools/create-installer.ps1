param(
    [Parameter(Mandatory = $true)][string]$PayloadDirectory,
    [Parameter(Mandatory = $true)][string]$OutputFile,
    [Parameter(Mandatory = $true)][string]$Target
)
$ErrorActionPreference = 'Stop'
$stage = Join-Path $env:TEMP ("TranslucentRust-installer-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $stage -Force | Out-Null
try {
    $files = @(
        'Translucent TB Rust.exe', 'ExplorerTAP.dll', 'ExplorerTAP.Rust.dll', 'README.md',
        'FEATURES.md', 'CREDITS.md', 'PERFORMANCE.md', 'THIRD_PARTY.md',
        'LICENSE.md', 'settings.example.json', 'logo.png',
        'TranslucentRust-source.zip', 'TranslucentTB-2026.4-source.zip'
    )
    foreach ($file in $files) {
        Copy-Item (Join-Path $PayloadDirectory $file) $stage -Force
    }
    $package = Join-Path $stage 'payload.zip'
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $package -Force
    $source = Join-Path $stage 'installer.rs'
    $template = Get-Content (Join-Path $PSScriptRoot 'installer-template.rs') -Raw
    $packageLiteral = $package.Replace('\', '\\').Replace('"', '\"')
    $version = (Get-Item (Join-Path $PayloadDirectory 'Translucent TB Rust.exe')).VersionInfo.FileVersion
    $template.Replace('__PACKAGE_PATH__', $packageLiteral).Replace('__APP_VERSION__', $version) | Set-Content $source -Encoding UTF8
    & rustc --edition=2021 --target $Target -C opt-level=z -C strip=symbols -C panic=abort $source -o $OutputFile
    if ($LASTEXITCODE -ne 0 -or !(Test-Path $OutputFile)) {
        throw 'Rust não conseguiu compilar o instalador.'
    }
} finally {
    Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
}
