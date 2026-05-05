#!/bin/bash

# Check if command argument is provided
if [ $# -eq 0 ]; then
    echo "Usage: ./build-macos.sh [dev|build] [target]"
    echo "  target: aarch64-apple-darwin (default) or x86_64-apple-darwin"
    exit 1
fi

COMMAND=$1
TARGET=${2:-aarch64-apple-darwin}

# Validate command
if [ "$COMMAND" != "dev" ] && [ "$COMMAND" != "build" ]; then
    echo "Error: Command must be either 'dev' or 'build'"
    exit 1
fi

# Set environment variables
export VCPKG_ROOT="$PWD/vcpkg"

# Set triplet based on target architecture
if [ "$TARGET" = "aarch64-apple-darwin" ]; then
    export VCPKGRS_TRIPLET="arm64-osx-release"
    LIB_DIR="$PWD/vcpkg/installed/arm64-osx-release/lib"
    INCLUDE_DIR="$PWD/vcpkg/installed/arm64-osx-release/include"
    PKGCONFIG_DIR="$PWD/vcpkg/installed/arm64-osx-release/lib/pkgconfig"
    LIB_PATH="$LIB_DIR/libheif.a"
elif [ "$TARGET" = "x86_64-apple-darwin" ]; then
    export VCPKGRS_TRIPLET="x64-osx-release"
    LIB_DIR="$PWD/vcpkg/installed/x64-osx-release/lib"
    INCLUDE_DIR="$PWD/vcpkg/installed/x64-osx-release/include"
    PKGCONFIG_DIR="$PWD/vcpkg/installed/x64-osx-release/lib/pkgconfig"
    LIB_PATH="$LIB_DIR/libheif.a"
else
    echo "Error: Unsupported target '$TARGET'"
    echo "Supported targets: aarch64-apple-darwin, x86_64-apple-darwin"
    exit 1
fi

FFMPEG_SOURCE="$PWD/vcpkg/installed/$VCPKGRS_TRIPLET/tools/ffmpeg/ffmpeg"
FFPROBE_SOURCE="$PWD/vcpkg/installed/$VCPKGRS_TRIPLET/tools/ffmpeg/ffprobe"
FFMPEG_TARGET="$PWD/src-tauri/bin/ffmpeg"
FFPROBE_TARGET="$PWD/src-tauri/bin/ffprobe"

export VCPKGRS_DYNAMIC="0"
export APPLE_SIGNING_IDENTITY="-"

# Configure pkg-config to use vcpkg's libraries ONLY
export PKG_CONFIG_PATH="$PKGCONFIG_DIR"
export PKG_CONFIG_LIBDIR="$PKGCONFIG_DIR"
export PKG_CONFIG_ALLOW_SYSTEM_CFLAGS="1"
export PKG_CONFIG_ALLOW_SYSTEM_LIBS="1"

# Force static linking
export LIBHEIF_STATIC="1"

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

# Install libheif if not already installed
if [ ! -f "$LIB_PATH" ]; then
    echo "Installing libheif:$VCPKGRS_TRIPLET..."
    cd vcpkg
    ./vcpkg install libheif:$VCPKGRS_TRIPLET
    cd ..
else
    echo "libheif already installed."
fi

# Install ffmpeg if not already installed and copy the runtime binary into the app resources
if [ ! -f "$FFMPEG_SOURCE" ]; then
    echo "Installing ffmpeg:$VCPKGRS_TRIPLET..."
    cd vcpkg
    ./vcpkg install "ffmpeg[ffmpeg,ffprobe]:$VCPKGRS_TRIPLET"
    cd ..
else
    echo "ffmpeg already installed."
fi

if [ ! -f "$FFMPEG_SOURCE" ] || [ ! -f "$FFPROBE_SOURCE" ]; then
    echo "ERROR: ffmpeg binaries not found at $FFMPEG_SOURCE and/or $FFPROBE_SOURCE"
    exit 1
fi

mkdir -p "$PWD/src-tauri/bin"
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

# Verify pkg-config can find libheif
if [ -f "$PKGCONFIG_DIR/libheif.pc" ]; then
    echo "Found pkg-config file: $PKGCONFIG_DIR/libheif.pc"
    echo "Testing pkg-config:"
    pkg-config --modversion libheif || echo "Warning: pkg-config test failed"
else
    echo "Warning: pkg-config file not found at $PKGCONFIG_DIR/libheif.pc"
fi

# Clean previous builds to ensure fresh linking
echo "Cleaning previous builds..."
cargo clean --manifest-path src-tauri/Cargo.toml

# Build application
echo "Running npm run tauri $COMMAND with target $TARGET..."
npm run tauri $COMMAND -- --target $TARGET
