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
$ffmpegSource = "$PWD\vcpkg\installed\x64-windows-static\tools\ffmpeg\ffmpeg.exe"
$ffprobeSource = "$PWD\vcpkg\installed\x64-windows-static\tools\ffmpeg\ffprobe.exe"
$ffmpegTargetDir = "$PWD\src-tauri\bin"
$ffmpegTarget = "$ffmpegTargetDir\ffmpeg.exe"
$ffprobeTarget = "$ffmpegTargetDir\ffprobe.exe"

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

# Install ffmpeg and copy the runtime binary into the app resources
if (-not (Test-Path $ffmpegSource)) {
    Write-Host "Installing ffmpeg..." -ForegroundColor Yellow
    Push-Location vcpkg
    .\vcpkg install ffmpeg[ffmpeg,ffprobe]:x64-windows-static
    Pop-Location
} else {
    Write-Host "ffmpeg already installed." -ForegroundColor Green
}

if (-not (Test-Path $ffmpegSource) -or -not (Test-Path $ffprobeSource)) {
    throw "ERROR: ffmpeg binaries not found at $ffmpegSource and/or $ffprobeSource"
}

New-Item -ItemType Directory -Force -Path $ffmpegTargetDir | Out-Null
Copy-Item $ffmpegSource $ffmpegTarget -Force
Copy-Item $ffprobeSource $ffprobeTarget -Force
$env:HEIC_NOPE_FFMPEG = $ffmpegTarget
$env:HEIC_NOPE_FFPROBE = $ffprobeTarget
Write-Host "Bundled ffmpeg binary: $ffmpegTarget" -ForegroundColor Green
Write-Host "Bundled ffprobe binary: $ffprobeTarget" -ForegroundColor Green

# Build application
Write-Host "Running npm run tauri $Command..." -ForegroundColor Cyan
npm run tauri $Command
