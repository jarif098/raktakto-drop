# Cross-compile `raktakto-ffi` shared Rust core into Android JNI libraries (.so)
$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path "$PSScriptRoot\..\.."
$ndkRoot = (Get-ChildItem "$env:LOCALAPPDATA\Android\Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1).FullName
if (-not $ndkRoot) { throw "Android NDK not found under $env:LOCALAPPDATA\Android\Sdk\ndk" }

$toolchainBin = "$ndkRoot\toolchains\llvm\prebuilt\windows-x86_64\bin"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$toolchainBin;$env:PATH"

$targets = @(
    @{ Triple = "aarch64-linux-android"; Abi = "arm64-v8a"; Clang = "aarch64-linux-android26-clang.cmd"; EnvKey = "AARCH64_LINUX_ANDROID" },
    @{ Triple = "x86_64-linux-android";  Abi = "x86_64";    Clang = "x86_64-linux-android26-clang.cmd";  EnvKey = "X86_64_LINUX_ANDROID" }
)

Set-Location $repoRoot
foreach ($t in $targets) {
    $cc = "$toolchainBin\$($t.Clang)"
    $ar = "$toolchainBin\llvm-ar.exe"
    $tripleLower = $t.Triple -replace '-', '_'
    Set-Item -Path "Env:CC_$tripleLower" -Value $cc
    Set-Item -Path "Env:AR_$tripleLower" -Value $ar
    Set-Item -Path "Env:CARGO_TARGET_$($t.EnvKey)_LINKER" -Value $cc
    Set-Item -Path "Env:CARGO_TARGET_$($t.EnvKey)_AR" -Value $ar

    Write-Host "=== Compiling raktakto-ffi for $($t.Triple) ($($t.Abi)) ==="
    cargo build --release -p raktakto-ffi --target $($t.Triple)
    if ($LASTEXITCODE -ne 0) { throw "Cargo Android build failed for $($t.Triple)" }

    $jniDir = "$PSScriptRoot\app\src\main\jniLibs\$($t.Abi)"
    New-Item -ItemType Directory -Force -Path $jniDir | Out-Null
    Copy-Item -Force "$repoRoot\target\$($t.Triple)\release\libraktakto_ffi.so" "$jniDir\libraktakto_ffi.so"
    Write-Host "Copied $jniDir\libraktakto_ffi.so"
}
Write-Host "=== Android JNI libraries ready ==="
