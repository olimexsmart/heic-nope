param(
    [Parameter(Mandatory=$true)]
    [ValidateSet("dev", "build")]
    [string]$Command
)

# Set environment variables
$env:VCPKG_ROOT = "$PWD\vcpkg"
$env:VCPKGRS_TRIPLET = "x64-windows-static"
$env:VCPKGRS_DYNAMIC = "0"
$env:RUSTFLAGS = "-C target-feature=+crt-static"

Write-Host "Setting up vcpkg..." -ForegroundColor Cyan

# Bootstrap vcpkg if not already done
if (-not (Test-Path "vcpkg\vcpkg.exe")) {
    Write-Host "Bootstrapping vcpkg..." -ForegroundColor Yellow
    Push-Location vcpkg
    .\bootstrap-vcpkg.bat
    Pop-Location
} else {
    Write-Host "vcpkg already bootstrapped." -ForegroundColor Green
}

# Install libheif if not already installed
if (-not (Test-Path "vcpkg\installed\x64-windows-static\lib\heif.lib")) {
    Write-Host "Installing libheif..." -ForegroundColor Yellow
    Push-Location vcpkg
    .\vcpkg install libheif:x64-windows-static
    Pop-Location
} else {
    Write-Host "libheif already installed." -ForegroundColor Green
}

# Build application
Write-Host "Running npm run tauri $Command..." -ForegroundColor Cyan
npm run tauri $Command