# Free Open-Source Windows Code Signing (SignPath Foundation)

QuickTransfer's Windows NSIS/MSI installers built by [`.github/workflows/desktop-release.yml`](../.github/workflows/desktop-release.yml) already install cleanly per-user into `%LOCALAPPDATA%\Programs\QuickTransfer` with zero repeated prompts after the first install.

To also eliminate the **very first** Windows SmartScreen `"Unknown Publisher"` prompt for everyone downloading from GitHub Releases, open-source projects can apply for free EV/OV code signing via the [SignPath Foundation](https://signpath.org/).

## Prerequisites
1. Keep the repository public on GitHub under an OSI-approved license (QuickTransfer uses **MIT**).
2. Add a clear privacy/security statement and build instructions (covered in `README.md`).
3. Ensure release artifacts are built reproducibly on GitHub Actions (`.github/workflows/desktop-release.yml`).

## Application Steps
1. Apply at <https://signpath.org/terms/> as an open-source project maintainer.
2. Link the `Crimson-nik/Quick-transfer` GitHub repository in SignPath.
3. Configure a SignPath **Artifact Configuration** matching `QuickTransfer-Windows-Installers` (`*.exe`, `*.msi`).
4. Add repository secrets `SIGNPATH_API_TOKEN` and `SIGNPATH_ORG_ID` in **GitHub → Settings → Secrets and variables → Actions**.
5. Add `signpath/github-action-submit-signing-request@v1` right after `Build desktop bundles` in `.github/workflows/desktop-release.yml` (before uploading to `desktop-latest`).

## Local Dev Signing (Optional)
For signing local `target\release\quicktransfer-desktop.exe` builds without waiting for CI:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\trust-local-build.ps1
```
