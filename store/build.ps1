# Run in PowerShell 7 from a Windows Rust MSVC build environment.
[CmdletBinding(DefaultParameterSetName='Preview')]
param(
    [Parameter(Mandatory,ParameterSetName='Submission')][ValidateNotNullOrEmpty()][string]$IdentityName,
    [Parameter(Mandatory,ParameterSetName='Submission')][ValidatePattern('^CN=.+')][string]$Publisher,
    [Parameter(Mandatory,ParameterSetName='Submission')][ValidateNotNullOrEmpty()][string]$PublisherDisplayName,
    [string]$MakeAppx = 'makeappx.exe'
)
$ErrorActionPreference = 'Stop'
Push-Location "$PSScriptRoot/.."
$previous = $env:RUSTFLAGS
try {
    $tool = (Get-Command $MakeAppx -CommandType Application).Source
    $manifest = [xml](Get-Content store/AppxManifest.xml -Raw)
    $package = $manifest.Package
    $kind = 'PREVIEW'
    if ($PSCmdlet.ParameterSetName -eq 'Submission') {
        if ($IdentityName -eq $package.Identity.Name -or $Publisher -eq $package.Identity.Publisher) { throw 'Use your assigned Partner Center identity.' }
        $package.Identity.Name = $IdentityName
        $package.Identity.Publisher = $Publisher
        $package.Properties.PublisherDisplayName = $PublisherDisplayName
        $kind = 'Store'
    }
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $version = $metadata.packages[0].version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Use a stable numeric version.' }
    $package.Identity.Version = "$version.0"
    $env:RUSTFLAGS = "$previous --remap-path-prefix=$env:USERPROFILE=/build -Ctarget-feature=+crt-static".Trim()
    $target = 'x86_64-pc-windows-msvc'
    cargo build --locked --profile store --features store --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Store build failed' }
    $out = New-Item -ItemType Directory -Force -Path "target/msix/$kind"
    $stage = New-Item -ItemType Directory -Path "$out/stage-$([guid]::NewGuid())"
    $assets = New-Item -ItemType Directory -Path "$stage/Assets"
    $exe = "$stage/QuenduDock.exe"
    Copy-Item "$($metadata.target_directory)/$target/store/quendudock.exe" $exe
    & ./theme.ps1 -Executable $exe
    $binary = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
    if (!$binary.Contains('Microsoft Store edition') -or $binary.Contains('api.github.com/repos/andreigmn/QuenduDock')) { throw 'Wrong update channel' }
    Copy-Item LICENSE,Third-party.txt,BRANDING.md,PRIVACY.md $stage
    $manifest.Save("$stage/AppxManifest.xml")
    Add-Type -AssemblyName System.Drawing
    $logo = [Drawing.Image]::FromFile((Resolve-Path assets/badge256.png).Path)
    try {
        foreach ($size in @{Small=44; Medium=150; StoreLogo=50}.GetEnumerator()) {
            $bitmap = [Drawing.Bitmap]::new($logo,[int]$size.Value,[int]$size.Value)
            try { $bitmap.Save("$assets/$($size.Key).png",[Drawing.Imaging.ImageFormat]::Png) }
            finally { $bitmap.Dispose() }
        }
    } finally { $logo.Dispose() }
    $file = "$out/QuenduDock-$version-$kind-x64.msix"
    & $tool pack /o /d $stage.FullName /p $file
    if ($LASTEXITCODE -ne 0) { throw 'MakeAppx failed' }
    Get-FileHash $file
} finally {
    $env:RUSTFLAGS = $previous
    Pop-Location
}
