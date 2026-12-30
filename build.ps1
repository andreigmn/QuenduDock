$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/build"
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    & ./theme.ps1
    Copy-Item target/release/quendudock.exe ./QuenduDock.exe -Force
} finally {
    Pop-Location
}
