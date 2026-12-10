#!/bin/bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

# Check if command argument is provided
if [ $# -eq 0 ]; then
    echo "Usage: ./build-linux.sh [dev|build]"
    exit 1
fi

COMMAND=$1
TARGET="x86_64-unknown-linux-gnu"

# Validate command
if [ "$COMMAND" != "dev" ] && [ "$COMMAND" != "build" ]; then
    echo "Error: Command must be either 'dev' or 'build'"
    exit 1
fi

# Set environment variables
export VCPKG_ROOT="$PWD/vcpkg"
export VCPKGRS_TRIPLET="x64-linux-release"
unset VCPKGRS_DYNAMIC

LIB_DIR="$PWD/vcpkg/installed/x64-linux-release/lib"
INCLUDE_DIR="$PWD/vcpkg/installed/x64-linux-release/include"
PKGCONFIG_DIR="$PWD/vcpkg/installed/x64-linux-release/lib/pkgconfig"
LIB_PATH="$LIB_DIR/libheif.a"
FFMPEG_SOURCE="$PWD/vcpkg/installed/$VCPKGRS_TRIPLET/tools/ffmpeg/ffmpeg"
FFPROBE_SOURCE="$PWD/vcpkg/installed/$VCPKGRS_TRIPLET/tools/ffmpeg/ffprobe"
FFMPEG_TARGET="$PWD/bin/ffmpeg"
FFPROBE_TARGET="$PWD/bin/ffprobe"

# Configure pkg-config to use vcpkg's libraries AND system libraries
# Prepend vcpkg path so it takes priority, but keep system paths
export PKG_CONFIG_PATH="$PKGCONFIG_DIR:${PKG_CONFIG_PATH:-/usr/lib/pkgconfig:/usr/share/pkgconfig:/usr/lib/x86_64-linux-gnu/pkgconfig}"

# Force static linking for libheif
export SYSTEM_DEPS_LIBHEIF_LINK="static"

echo "Building for target: $TARGET"
echo "Using vcpkg triplet: $VCPKGRS_TRIPLET"
echo "Library directory: $LIB_DIR"
echo "Include directory: $INCLUDE_DIR"
echo "PKG_CONFIG_PATH: $PKG_CONFIG_PATH"

# Bootstrap vcpkg if not already done
if [ ! -f "vcpkg/vcpkg" ]; then
    echo "Bootstrapping vcpkg..."
    cd vcpkg
    chmod +x bootstrap-vcpkg.sh
    ./bootstrap-vcpkg.sh
    cd ..
else
    echo "vcpkg already bootstrapped."
fi

# Always reconcile the requested features, including ffprobe on existing setups.
"$VCPKG_ROOT/vcpkg" install "libheif:$VCPKGRS_TRIPLET" "ffmpeg[ffmpeg,ffprobe]:$VCPKGRS_TRIPLET"

if [ ! -f "$FFMPEG_SOURCE" ] || [ ! -f "$FFPROBE_SOURCE" ]; then
    echo "ERROR: ffmpeg binary not found at $FFMPEG_SOURCE"
    exit 1
fi

mkdir -p "$PWD/bin"
cp "$FFMPEG_SOURCE" "$FFMPEG_TARGET"
cp "$FFPROBE_SOURCE" "$FFPROBE_TARGET"
chmod +x "$FFMPEG_TARGET"
chmod +x "$FFPROBE_TARGET"
export HEIC_NOPE_FFMPEG="$FFMPEG_TARGET"
export HEIC_NOPE_FFPROBE="$FFPROBE_TARGET"
echo "Bundled ffmpeg binary: $FFMPEG_TARGET"
echo "Bundled ffprobe binary: $FFPROBE_TARGET"

# Verify static library exists
if [ ! -f "$LIB_PATH" ]; then
    echo "ERROR: Static library not found at $LIB_PATH"
    exit 1
fi

echo "Found static library: $LIB_PATH"

# Missing metadata or private static dependencies must fail the build.
test -f "$PKGCONFIG_DIR/libheif.pc"
pkg-config --modversion libheif
pkg-config --static --libs libheif

# Build the native Rust application and portable release archive.
if [ "$COMMAND" = "build" ]; then
    cargo build --release --locked --target "$TARGET"
    python3 scripts/package.py "$TARGET"
else
    cargo run --locked --target "$TARGET"
fi
