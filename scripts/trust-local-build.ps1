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
}

$inRoot = Get-ChildItem Cert:\CurrentUser\Root | Where-Object { $_.Thumbprint -eq $cert.Thumbprint }
$inPub = Get-ChildItem Cert:\CurrentUser\TrustedPublisher | Where-Object { $_.Thumbprint -eq $cert.Thumbprint }

if (-not $inRoot -or -not $inPub) {
    $tmpCer = Join-Path $PSScriptRoot "quicktransfer-local-dev.cer"
    Export-Certificate -Cert $cert -FilePath $tmpCer | Out-Null
    try {
        if (-not $inRoot) {
            Write-Host "Adding cert to CurrentUser\Root (click 'Yes' on Windows Security prompt once)..." -ForegroundColor Yellow
            Import-Certificate -FilePath $tmpCer -CertStoreLocation "Cert:\CurrentUser\Root" | Out-Null
        }
        if (-not $inPub) {
            Write-Host "Adding cert to CurrentUser\TrustedPublisher..." -ForegroundColor Yellow
            Import-Certificate -FilePath $tmpCer -CertStoreLocation "Cert:\CurrentUser\TrustedPublisher" | Out-Null
        }
    } finally {
        Remove-Item $tmpCer -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "Signing $exe ..." -ForegroundColor Cyan
$sig = Set-AuthenticodeSignature -FilePath $exe -Certificate $cert -HashAlgorithm SHA256
if ($sig.Status -ne "Valid") {
    Write-Host "Current signature status: $($sig.Status) - $($sig.StatusMessage)" -ForegroundColor Red
    throw "Trust the certificate in CurrentUser\Root and re-run this script."
}
Write-Host "Done! Status: $($sig.Status) ($($sig.SignerCertificate.Subject))" -ForegroundColor Green
Write-Host "Note: re-run this script after any fresh 'cargo build --release'." -ForegroundColor DarkGray
