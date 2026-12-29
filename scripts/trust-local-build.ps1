<#
.SYNOPSIS
  Optional helper to sign your local QuickTransfer Desktop build with a personal
  self-signed code-signing certificate so Windows Explorer stops showing
  "Open File - Security Warning (Unknown Publisher)".

.NOTES
  This script ONLY runs when YOU execute it manually. QuickTransfer never alters
  Windows trust stores or security settings on its own.
  Re-run this script after rebuilding target\release\quicktransfer-desktop.exe.
#>

$ErrorActionPreference = "Stop"
$exe = Join-Path $PSScriptRoot "..\target\release\quicktransfer-desktop.exe"
$exe = (Resolve-Path $exe).Path
$subject = "CN=QuickTransfer Local Dev"

$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $subject } |
    Select-Object -First 1

if (-not $cert) {
    Write-Host "Creating local self-signed code-signing certificate ($subject)..." -ForegroundColor Cyan
    $cert = New-SelfSignedCertificate `
        -Type CodeSigningCert `
        -Subject $subject `
        -CertStoreLocation "Cert:\CurrentUser\My" `
        -NotAfter (Get-Date).AddYears(5)

    $tmpCer = Join-Path $env:TEMP "quicktransfer-local-dev.cer"
    Export-Certificate -Cert $cert -FilePath $tmpCer | Out-Null
    Write-Host "Adding cert to CurrentUser Root & TrustedPublisher stores (Windows may prompt once)..." -ForegroundColor Yellow
    Import-Certificate -FilePath $tmpCer -CertStoreLocation "Cert:\CurrentUser\Root" | Out-Null
    Import-Certificate -FilePath $tmpCer -CertStoreLocation "Cert:\CurrentUser\TrustedPublisher" | Out-Null
    Remove-Item $tmpCer -Force -ErrorAction SilentlyContinue
}

Write-Host "Signing $exe ..." -ForegroundColor Cyan
$sig = Set-AuthenticodeSignature -FilePath $exe -Certificate $cert -HashAlgorithm SHA256
if ($sig.Status -ne "Valid") {
    throw "Signing finished with status: $($sig.Status) ($($sig.StatusMessage))"
}
Write-Host "Done! Signature is Valid. You can launch quicktransfer-desktop.exe directly from File Manager now." -ForegroundColor Green
