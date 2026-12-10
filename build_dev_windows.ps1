param(
    [Parameter(Mandatory=$true)]
    [ValidateSet("dev", "build")]
    [string]$Command
)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

# PowerShell does not throw for native command failures by default.
function Invoke-Checked {
    param([string]$Executable, [string[]]$Arguments)
    & $Executable @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Executable failed with exit code $LASTEXITCODE"
    }
}

$env:VCPKG_ROOT = "$PSScriptRoot\vcpkg"
# Build native dependencies once, with optimizations, for both app modes.
$env:VCPKGRS_TRIPLET = "x64-windows-static-release"
Remove-Item Env:VCPKGRS_DYNAMIC -ErrorAction SilentlyContinue
$env:RUSTFLAGS = "$env:RUSTFLAGS -C target-feature=+crt-static".Trim()

if (-not (Test-Path "$env:VCPKG_ROOT\vcpkg.exe")) {
    Invoke-Checked "$env:VCPKG_ROOT\bootstrap-vcpkg.bat" @()
}

# Reconcile features even if an older ffmpeg installation already exists.
Invoke-Checked "$env:VCPKG_ROOT\vcpkg.exe" @(
    'install', 'libheif:x64-windows-static-release', 'ffmpeg[ffmpeg,ffprobe]:x64-windows-static-release'
)

$toolDirectory = "$env:VCPKG_ROOT\installed\x64-windows-static-release\tools\ffmpeg"
$resourceDirectory = "$PSScriptRoot\bin"
New-Item -ItemType Directory -Force -Path $resourceDirectory | Out-Null
foreach ($tool in @('ffmpeg.exe', 'ffprobe.exe')) {
    $source = Join-Path $toolDirectory $tool
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        throw "Required bundled executable is missing: $source"
    }
    Copy-Item -LiteralPath $source -Destination (Join-Path $resourceDirectory $tool) -Force
}

if (-not (Test-Path "$env:VCPKG_ROOT\installed\x64-windows-static-release\lib\heif.lib")) {
    throw 'Required static libheif library is missing'
}

$target = 'x86_64-pc-windows-msvc'
if ($Command -eq 'build') {
    Invoke-Checked 'cargo' @('build', '--release', '--locked', '--target', $target)
    Invoke-Checked 'python' @('scripts/package.py', $target)
} else {
    Invoke-Checked 'cargo' @('run', '--locked', '--target', $target)
}
