$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    & ./theme.ps1
    Copy-Item target/release/clipdock.exe ./ClipDock.exe -Force
} finally {
    Pop-Location
}
