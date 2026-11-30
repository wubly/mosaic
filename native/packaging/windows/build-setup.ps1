# Builds the Windows installer locally: target\release\Mosaic-<version>-windows-x64-setup.exe
# Same steps as the release workflow. Run from anywhere.
$ErrorActionPreference = 'Stop'
$native = Resolve-Path "$PSScriptRoot\..\.."
Push-Location $native
try {
    $version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
    cargo build --release -p mosaic
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    # Separately, so the installer keeps its own (software-only) iced features.
    cargo build --release -p mosaic-setup
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $out = "target\release\Mosaic-$version-windows-x64-setup.exe"
    .\target\release\mosaic-pack.exe target\release\mosaic-setup.exe target\release\mosaic.exe $out
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}
