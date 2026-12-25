# Build Raktakto Drop for Windows (Desktop GUI + CLI + Android APK)
$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path "$PSScriptRoot\.."

$mingwBin = (Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Filter "gcc.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1).DirectoryName
if ($mingwBin) { $env:PATH = "$mingwBin;$env:PATH" }
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

Set-Location "$repoRoot\apps\desktop"
npm install
if (Test-Path "node_modules\esbuild\install.js") { node node_modules\esbuild\install.js }
npx tauri build --bundles nsis

Set-Location $repoRoot
cargo build --release -p raktakto-cli
Copy-Item -Force "$repoRoot\target\release\bundle\nsis\Raktakto Drop_0.1.0_x64-setup.exe" "$repoRoot\Raktakto-Drop-Setup.exe"
Write-Host "Windows artifacts built:"
Write-Host "  Setup Installer: $repoRoot\Raktakto-Drop-Setup.exe"
Write-Host "  Portable GUI:    $repoRoot\target\release\raktakto-drop-desktop.exe"
Write-Host "  CLI Daemon:      $repoRoot\target\release\raktakto-cli.exe"
