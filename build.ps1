$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$previous = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = "$previous --remap-path-prefix=$env:USERPROFILE=/build -Ctarget-feature=+crt-static".Trim()
    cargo build --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    Copy-Item target/x86_64-pc-windows-msvc/release/quendudock.exe ./QuenduDock.exe -Force
    & ./theme.ps1
} finally {
    $env:RUSTFLAGS = $previous
    Pop-Location
}
