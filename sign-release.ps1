# Run after build.ps1 on the Windows account that holds the release key.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $version = (Get-Content Cargo.toml | Select-String '^version\s*=\s*"([0-9.]+(?:-beta\.[0-9]+)?)"').Matches.Groups[1].Value
    if (!$version) { throw "Invalid release version" }
    $key = [Security.Cryptography.CngKey]::Open('QuenduDock-Release-v1')
    $public = [Convert]::ToHexString($key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob))
    if ($public -ne (Get-Content update-key.txt -Raw).Trim()) { throw 'Unexpected release key' }
    $signer = [Security.Cryptography.ECDsaCng]::new($key)
    $hash = (Get-FileHash QuenduDock.exe -Algorithm SHA256).Hash
    $payload = "QuenduDock-win64 $version $hash"
    $sig = $signer.SignData([Text.Encoding]::ASCII.GetBytes($payload),[Security.Cryptography.HashAlgorithmName]::SHA256)
    ($payload + [char]10 + [Convert]::ToHexString($sig)) | Set-Content QuenduDock.update -Encoding ascii -NoNewline
} finally {
    if ($signer) { $signer.Dispose() }
    if ($key) { $key.Dispose() }
    Pop-Location
}
